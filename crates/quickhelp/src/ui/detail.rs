//! Detail pane for the selected entry.

use eframe::egui::{self, RichText};

use quickhelp_core::{Command, Query};

use crate::app::Action;
use crate::ui::{theme, widgets};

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
                    ui.heading(RichText::new(&cmd.title).color(theme::palette().text_strong));
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        widgets::chip(ui, &cmd.category);
                        widgets::kind_badge(
                            ui,
                            cmd.kind.is_url(),
                            if cmd.kind.is_url() {
                                "Web Link"
                            } else {
                                "CLI Command"
                            },
                        );
                        for kw in &cmd.keywords {
                            widgets::chip(ui, &format!("#{kw}"));
                        }
                    });
                    ui.add_space(10.0);
                    ui.horizontal_wrapped(|ui| {
                        let copy_enabled = !cmd.command.is_empty();
                        let copy_response = if copied_feedback && copy_enabled {
                            widgets::success_button(ui, true, "Copied!")
                        } else {
                            widgets::accent_button(ui, copy_enabled, "Copy Command")
                        };
                        if copy_response.clicked() {
                            actions.push(Action::CopySelected);
                        }
                        if cmd.kind.is_url() && ui.button("Open in Browser").clicked() {
                            actions.push(Action::OpenSelected);
                        }
                    });
                    ui.add_space(12.0);
                    ui.label(RichText::new("Description").strong().color(theme::palette().text_strong));
                    ui.add(
                        egui::Label::new(RichText::new(&cmd.description).color(theme::palette().text_primary))
                            .wrap()
                            .selectable(true),
                    );
                    ui.add_space(12.0);
                    ui.label(
                        RichText::new("Command / Snippet")
                            .strong()
                            .color(theme::palette().text_strong),
                    );
                    let mut cmd_text = cmd.command.clone();
                    ui.add(
                        egui::TextEdit::multiline(&mut cmd_text)
                            .font(egui::TextStyle::Monospace)
                            .text_color(theme::palette().text_strong)
                            .background_color(theme::palette().surface_code)
                            .desired_rows(4)
                            .desired_width(f32::INFINITY)
                            .interactive(false),
                    );
                    if !cmd.notes.trim().is_empty() {
                        ui.add_space(12.0);
                        theme::card_frame(ui.style()).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                RichText::new("Notes & Tips")
                                    .strong()
                                    .color(theme::palette().text_strong),
                            );
                            ui.add_space(4.0);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&cmd.notes).color(theme::palette().text_primary),
                                )
                                .wrap()
                                .selectable(true),
                            );
                        });
                    }
                }
                None => {
                    if searching {
                        ui.heading(RichText::new("No matching commands").color(theme::palette().text_strong));
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new("Try another keyword, tool name, or category.")
                                .color(theme::palette().text_secondary),
                        );
                    } else {
                        ui.heading(RichText::new("Quick Help Center").color(theme::palette().text_strong));
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(
                                "Browse categories on the left or search above to quickly copy commands, scripts, and tool reference links.",
                            )
                            .color(theme::palette().text_primary),
                        );
                        ui.add_space(14.0);
                        theme::card_frame(ui.style()).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                RichText::new("Keyboard Shortcuts")
                                    .strong()
                                    .color(theme::palette().text_strong),
                            );
                            ui.add_space(8.0);
                            egui::Grid::new("welcome_shortcuts")
                                .num_columns(2)
                                .spacing([12.0, 6.0])
                                .show(ui, |ui| {
                                    for (key, desc) in [
                                        ("↑ / ↓", "Navigate items in list"),
                                        ("Enter", "Copy selected command to clipboard"),
                                        ("Alt + ←", "Go back to the category list"),
                                        ("Ctrl + F", "Focus search bar"),
                                        ("Esc", "Clear search / Close window"),
                                        ("Ctrl + ,", "Open Configure"),
                                    ] {
                                        widgets::chip(ui, key);
                                        ui.label(RichText::new(desc).color(theme::palette().text_primary));
                                        ui.end_row();
                                    }
                                });
                        });
                    }
                }
            }
        });
    actions
}
