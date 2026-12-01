//! Error view shown when the database cannot be loaded.

use eframe::egui;

use crate::app::Action;

/// Draws the database load error view and returns actions.
pub fn show(ui: &mut egui::Ui, message: &str) -> Vec<Action> {
    let mut actions = Vec::new();
    egui::CentralPanel::default().show(ui, |ui| {
        ui.vertical_centered(|ui| {
            ui.add_space(60.0);
            ui.heading("Could not load your commands");
            ui.add_space(16.0);
            ui.label(
                egui::RichText::new(message)
                    .color(ui.visuals().warn_fg_color)
                    .size(14.0),
            );
            ui.add_space(24.0);
            ui.horizontal_wrapped(|ui| {
                if ui.button("Retry").clicked() {
                    actions.push(Action::RetryLoad);
                }
                if ui.button("Choose another file…").clicked() {
                    actions.push(Action::ChooseAnotherFile);
                }
                if ui.button("Open folder").clicked() {
                    actions.push(Action::OpenDataFolder);
                }
                if ui.button("Quit").clicked() {
                    actions.push(Action::Quit);
                }
            });
        });
    });
    actions
}
