#![cfg(target_os = "linux")]
//! The logger must reach disk while the real desktop app is running, before it can be closed.
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

struct Running(Child);
impl Drop for Running {
    fn drop(&mut self) {
        if self.0.try_wait().ok().flatten().is_none() {
            let _ = self.0.kill();
        }
        let _ = self.0.wait();
    }
}

#[test]
fn startup_breadcrumbs_reach_the_portable_log_before_quit() {
    use std::os::unix::fs::PermissionsExt;
    let xvfb = Command::new("Xvfb").args(["-displayfd", "1", "-screen", "0", "1024x768x24", "-nolisten", "tcp"]).stdout(Stdio::piped()).spawn();
    let mut display = match xvfb {
        Ok(p) => Running(p),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && std::env::var_os("CI").is_none() => {
            eprintln!("Xvfb is needed to exercise desktop startup");
            return;
        }
        Err(e) => panic!("start Xvfb: {e}"),
    };
    let mut number = String::new();
    BufReader::new(display.0.stdout.take().unwrap()).read_line(&mut number).unwrap();
    assert!(!number.trim().is_empty(), "Xvfb did not open a display");

    let root = std::env::temp_dir().join(format!("openpdf-startup-log-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o700)).unwrap();
    let exe = root.join("openpdf");
    let bin = env!("CARGO_BIN_EXE_openpdf");
    if std::fs::hard_link(bin, &exe).is_err() {
        std::fs::copy(bin, &exe).unwrap();
    }
    std::fs::write(root.join("portable.txt"), []).unwrap();
    let control = root.join("control.json");
    let mut app = Running(
        Command::new(exe)
            .args(["--new-window", "--control"])
            .arg(&control)
            .env("HOME", &root)
            .env("XDG_RUNTIME_DIR", &root)
            .env("XDG_CONFIG_HOME", &root)
            .env("XDG_DATA_HOME", &root)
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("OPENPDF_CONFIG_DIR")
            .env("DISPLAY", format!(":{}", number.trim()))
            .env("OPENPDF_RENDERER", "gl")
            .env("RUST_LOG", "info")
            .env("LIBGL_ALWAYS_SOFTWARE", "1")
            .spawn()
            .unwrap(),
    );
    let deadline = Instant::now() + Duration::from_secs(60);
    let log = root.join("OpenPDFData/logs/openpdf.log");
    let (mut socket, token) = loop {
        if log.exists()
            && std::fs::read_to_string(&log).unwrap_or_default().contains("first UI pass finished")
            && let Ok(bytes) = std::fs::read(&control)
            && let Ok(info) = serde_json::from_slice::<serde_json::Value>(&bytes)
            && let Some(port) = info["port"].as_u64().and_then(|p| u16::try_from(p).ok())
            && let Some(token) = info["token"].as_str()
            && let Ok(socket) = TcpStream::connect(("127.0.0.1", port))
        {
            break (socket, token.to_owned());
        }
        assert!(app.0.try_wait().unwrap().is_none(), "OpenPDF exited during startup");
        assert!(Instant::now() < deadline, "startup log: {:?}", std::fs::read_to_string(&log));
        std::thread::sleep(Duration::from_millis(100));
    };
    let log = std::fs::read_to_string(log).unwrap();
    let mut rest = log.as_str();
    for stage in [
        "claiming application instance",
        "reading startup preferences",
        "initializing OpenGL",
        "renderer ready, installing fonts and runtime",
        "initializing application and recovery",
        "applying preferences",
        "restoring session and opening requested documents",
        "entering UI event loop",
        "first UI pass finished",
    ] {
        rest = rest.split_once(stage).unwrap_or_else(|| panic!("missing or misordered stage {stage}: {log}")).1;
    }
    socket.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    let mut read = BufReader::new(socket.try_clone().unwrap());
    for (method, params) in [("auth", serde_json::json!({"token":token})), ("ui.quit", serde_json::json!({}))] {
        writeln!(socket, "{}", serde_json::json!({"id":1,"method":method,"params":params})).unwrap();
        let mut reply = String::new();
        read.read_line(&mut reply).unwrap();
        assert_eq!(serde_json::from_str::<serde_json::Value>(&reply).unwrap()["ok"], true);
    }
    while app.0.try_wait().unwrap().is_none() {
        assert!(Instant::now() < deadline, "OpenPDF did not quit");
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(app.0.wait().unwrap().success());
    std::fs::remove_dir_all(root).unwrap();
}
