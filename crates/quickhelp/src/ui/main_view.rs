//! Minimal main view shell. Full behavior is implemented in T10/T11.

use eframe::egui;

use quickhelp_core::CommandDatabase;

use crate::app::Action;

/// State for the main view.
#[derive(Default)]
pub struct MainViewState {
    pub search: String,
}

/// Draws the main view. Returns actions to be applied by the app.
pub fn show(
    ui: &mut egui::Ui,
    db: &CommandDatabase,
    state: &mut MainViewState,
    settings_notice: Option<&str>,
) -> Vec<Action> {
    let mut actions = Vec::new();

    let escape = ui.input(|i| i.key_pressed(egui::Key::Escape));
    if escape {
        if state.search.is_empty() {
            actions.push(Action::Quit);
        } else {
            state.search.clear();
        }
    }

    egui::Panel::bottom("status_bar").show(ui, |ui| {
        ui.horizontal(|ui| {
            let categories = db.categories.len();
            let entries = db.commands.len();
            let mut status = format!("{categories} categories · {entries} entries");
            if let Some(notice) = settings_notice {
                if !notice.trim().is_empty() {
                    status = notice.to_string();
                }
            }
            ui.label(status);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label("Enter Copy   ↑↓ Browse   Ctrl+F Search   Esc Close");
            });
        });
    });

    egui::CentralPanel::default().show(ui, |ui| {
        ui.heading("Quick Help Center");
        ui.add_space(8.0);
        let response = ui.add(
            egui::TextEdit::singleline(&mut state.search)
                .hint_text("Search titles, tags, commands…  re:regex  tag:name")
                .desired_width(f32::INFINITY),
        );
        if ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::F)) {
            response.request_focus();
        }
        ui.add_space(12.0);
        ui.separator();
        ui.add_space(12.0);
        if db.commands.is_empty() && db.categories.len() <= 1 {
            ui.label("No entries yet. Press Ctrl+, to configure.");
        } else {
            ui.label(format!("{} categories available.", db.categories.len()));
        }
    });

    actions
}
