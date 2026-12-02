//! Detail pane for the selected entry.

use eframe::egui;

use quickhelp_core::{Command, Query};

use crate::app::Action;

/// Draws the detail pane. Returns actions.
pub fn show(
    ui: &mut egui::Ui,
    selected: Option<&Command>,
    query: &Query,
    raw_search: &str,
    copied_feedback: bool,
) -> Vec<Action> {
    let mut actions = Vec::new();
    let searching = !raw_search.trim().is_empty() || !query.is_empty();

    egui::ScrollArea::vertical()
        .id_salt("detail_pane")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            match selected {
                Some(cmd) => {
                    ui.heading(&cmd.title);
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(egui::RichText::new(&cmd.category).weak());
                        ui.label(if cmd.kind.is_url() {
                            "Web Link"
                        } else {
                            "CLI Command"
                        });
                        for kw in &cmd.keywords {
                            ui.label(egui::RichText::new(format!("#{kw}")).small().weak());
                        }
                    });
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        let copy_enabled = !cmd.command.is_empty();
                        let copy_label = if copied_feedback && copy_enabled {
                            "Copied!"
                        } else {
                            "Copy Command"
                        };
                        if ui
                            .add_enabled(copy_enabled, egui::Button::new(copy_label))
                            .clicked()
                        {
                            actions.push(Action::CopySelected);
                        }
                        if cmd.kind.is_url() && ui.button("Open in Browser").clicked() {
                            actions.push(Action::OpenSelected);
                        }
                    });
                    ui.add_space(10.0);
                    ui.label(egui::RichText::new("Description").strong());
                    ui.add(egui::Label::new(&cmd.description).wrap().selectable(true));
                    ui.add_space(10.0);
                    ui.label(egui::RichText::new("Command / Snippet").strong());
                    let mut cmd_text = cmd.command.clone();
                    ui.add(
                        egui::TextEdit::multiline(&mut cmd_text)
                            .font(egui::TextStyle::Monospace)
                            .desired_rows(4)
                            .desired_width(f32::INFINITY)
                            .interactive(false),
                    );
                    if !cmd.notes.trim().is_empty() {
                        ui.add_space(10.0);
                        egui::Frame::group(ui.style()).show(ui, |ui| {
                            ui.label(egui::RichText::new("Notes & Tips").strong());
                            ui.add(egui::Label::new(&cmd.notes).wrap().selectable(true));
                        });
                    }
                }
                None => {
                    if searching {
                        ui.heading("No matching commands");
                        ui.add_space(8.0);
                        ui.label("Try another keyword, tool name, or category.");
                    } else {
                        ui.heading("Quick Help Center");
                        ui.add_space(8.0);
                        ui.label(
                            "Browse categories on the left or search above to quickly copy commands, scripts, and tool reference links.\n\nKeyboard Shortcuts:\n • ↑ / ↓ : Navigate items in list\n • Enter : Copy selected command to clipboard\n • Alt + ← : Go back to the category list\n • Ctrl + F : Focus search bar\n • Esc : Clear search / Close window\n • Ctrl + , : Open Configure",
                        );
                    }
                }
            }
        });
    actions
}
