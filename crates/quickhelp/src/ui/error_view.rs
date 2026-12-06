//! Error view shown when the database cannot be loaded.

use eframe::egui::{self, RichText};

use crate::app::Action;
use crate::ui::{theme, widgets};

/// Draws the database load error view and returns actions.
pub fn show(ui: &mut egui::Ui, message: &str) -> Vec<Action> {
    let mut actions = Vec::new();
    egui::CentralPanel::default()
        .frame(theme::canvas_frame(ui.style()))
        .show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(60.0);
                ui.set_max_width(640.0);
                theme::card_frame(ui.style()).show(ui, |ui| {
                    ui.heading(
                        RichText::new("Could not load your commands")
                            .color(theme::palette().text_strong),
                    );
                    ui.add_space(12.0);
                    ui.label(
                        RichText::new(message)
                            .color(theme::palette().warn_fg)
                            .size(14.0),
                    );
                    ui.add_space(20.0);
                    ui.horizontal_wrapped(|ui| {
                        if widgets::accent_button(ui, true, "Retry").clicked() {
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
        });
    actions
}
