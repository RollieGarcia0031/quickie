//! Theme and color helpers.

use eframe::egui;

/// Applies the light or dark theme following the OS preference, defaulting to light.
pub fn apply(ctx: &egui::Context) {
    let visuals = match ctx.system_theme() {
        Some(egui::Theme::Dark) => egui::Visuals::dark(),
        _ => egui::Visuals::light(),
    };
    ctx.set_visuals(visuals);
}
