//! Help ▸ About: the framework's hosted About dialog over the app's info and the baked credits.

use craft::behavior::IconId;
use craft::ui::patterns::form_dialogs::{AboutInfo, AboutLink, AboutTab, HostedAbout};

use crate::OpenPDFApp;

fn info() -> AboutInfo {
    let info = AboutInfo::new(
        "OpenPDF",
        tl!("A clean-room, open-source PDF application written in Rust. Based on PdfCraft by the ArtCraft Team and the PdfCraft contributors. MIT OR Apache-2.0."),
        openpdf_engine::build_info::version(),
    )
    .built_with("Rendering: hayro (bootstrap) · UI: egui · Icons: Lucide (ISC) · Fonts: Inter, JetBrains Mono, Dancing Script (OFL)");
    info.links(openpdf_engine::links::LINKS.iter().map(|link| {
        // The dialog shares a single row among these links. Name each destination in its own right.
        let label = match link.command {
            "help.discord" => "Discord",
            "help.app_page" => "PdfCraft",
            "help.github" => "GitHub",
            "help.website" => "ArtCraft",
            _ => tl!(link.label),
        };
        AboutLink::new(label.to_owned(), link.url).icon(IconId::new(link.icon))
    }))
}

impl OpenPDFApp {
    /// Opens the About window on `tab` (Help ▸ About, `help.about`).
    pub(crate) fn open_about(&mut self, tab: AboutTab) {
        crate::dialogs::host::open(self, HostedAbout::new(info(), crate::credits_data::credits()).tab(tab));
    }

    /// Opens the link the user activated in the About window, the way the `help.*` link commands do.
    pub(crate) fn about_pass(&mut self, _ctx: &egui::Context) {
        let Some(url) = self.dialogs.get_mut::<HostedAbout>().and_then(HostedAbout::take_link) else {
            return;
        };
        self.open_url(&url);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn about_community_links_keep_their_icons_and_destinations() {
        let info = super::info();
        assert_eq!(info.links.len(), openpdf_engine::links::LINKS.len());
        for (shown, expected) in info.links.iter().zip(openpdf_engine::links::LINKS) {
            assert_eq!(shown.url, expected.url);
            assert_eq!(shown.icon, Some(craft::behavior::IconId::new(expected.icon)));
        }
    }
}
