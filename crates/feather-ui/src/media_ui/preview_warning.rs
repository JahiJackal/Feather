use crate::theme::ThemePalette;
use egui::{RichText, Ui};

pub(super) const RELEASES: &str = "https://github.com/JahiJackal/Feather/releases";

#[cfg(target_os = "windows")]
const HELP: &str = "Download the Windows ZIP from GitHub Releases. Extract all files together so feather-ffmpeg.exe is next to feather.exe, then restart Feather.";

#[cfg(not(target_os = "windows"))]
const HELP: &str =
    "Install FFmpeg on your system and restart Feather. Only the Windows ZIP includes FFmpeg.";

pub(super) fn show(ui: &mut Ui, palette: &ThemePalette) -> bool {
    ui.horizontal_wrapped(|ui| {
        let warning = ui
            .small_button(RichText::new("( ! )").strong().color(palette.warning))
            .on_hover_text(HELP);
        ui.label(
            RichText::new("Video preview unavailable. FFmpeg is missing.")
                .small()
                .color(palette.text_muted),
        );
        let label = if cfg!(target_os = "windows") {
            "Download Windows ZIP from GitHub Releases"
        } else {
            "Feather releases"
        };
        let link = ui.link(RichText::new(label).small()).on_hover_text(HELP);
        warning.clicked() || link.clicked()
    })
    .inner
}
