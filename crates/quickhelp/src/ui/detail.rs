//! Detail pane for the selected entry.

use eframe::egui::{self, RichText};

use quickhelp_core::{Command, Query, StepKind};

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
                        // Process entries show steps directly; a kind badge would
                        // just repeat what the step list already conveys.
                        if !cmd.kind.is_process() {
                            widgets::kind_badge(ui, cmd.kind);
                        }
                        for kw in &cmd.keywords {
                            widgets::chip(ui, &format!("#{kw}"));
                        }
                    });
                    ui.add_space(10.0);

                    if cmd.kind.is_process() {
                        // Process entry: show steps with per-step copy
                        show_process_detail(ui, cmd, &mut actions);
                    } else {
                        // Regular entry (Command, Url, Prompt)
                        show_regular_detail(ui, cmd, copied_feedback, &mut actions);
                    }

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

fn show_regular_detail(
    ui: &mut egui::Ui,
    cmd: &Command,
    copied_feedback: bool,
    actions: &mut Vec<Action>,
) {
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
    ui.label(
        RichText::new("Description")
            .strong()
            .color(theme::palette().text_strong),
    );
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
}

fn show_process_detail(ui: &mut egui::Ui, cmd: &Command, actions: &mut Vec<Action>) {
    // Check if there are any command steps
    let has_command_steps = cmd.steps.iter().any(|s| s.kind == StepKind::Command);

    ui.horizontal_wrapped(|ui| {
        let copy_all_response = if has_command_steps {
            widgets::accent_button(ui, true, "Copy All Commands")
        } else {
            widgets::accent_button(ui, false, "Copy All Commands")
        };
        if copy_all_response.clicked() {
            actions.push(Action::CopySelected);
        }
    });
    ui.add_space(12.0);
    ui.label(
        RichText::new("Description")
            .strong()
            .color(theme::palette().text_strong),
    );
    ui.add(
        egui::Label::new(RichText::new(&cmd.description).color(theme::palette().text_primary))
            .wrap()
            .selectable(true),
    );
    ui.add_space(12.0);
    ui.label(
        RichText::new("Steps")
            .strong()
            .color(theme::palette().text_strong),
    );
    ui.add_space(4.0);

    for (i, step) in cmd.steps.iter().enumerate() {
        theme::card_frame(ui.style()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                // Step number
                ui.label(
                    RichText::new(format!("{}.", i + 1))
                        .strong()
                        .color(theme::palette().text_strong)
                        .monospace(),
                );
                ui.vertical(|ui| {
                    // Step content. Commands get the monospace code surface so
                    // they read as something you can run; text stays plain.
                    let mut step_text = step.text.clone();
                    ui.add(
                        egui::TextEdit::multiline(&mut step_text)
                            .font(if step.kind == StepKind::Command {
                                egui::TextStyle::Monospace
                            } else {
                                egui::TextStyle::Body
                            })
                            .text_color(theme::palette().text_primary)
                            .background_color(if step.kind == StepKind::Command {
                                theme::palette().surface_code
                            } else {
                                theme::palette().surface_card
                            })
                            .desired_rows(if step.kind == StepKind::Command { 3 } else { 2 })
                            .desired_width(f32::INFINITY)
                            .interactive(false),
                    );
                    // Copy button for command steps only; text steps have
                    // nothing to run.
                    if step.kind == StepKind::Command && !step.text.trim().is_empty() {
                        ui.add_space(4.0);
                        if ui.button("Copy").clicked() {
                            actions.push(Action::CopyCommandStep(step.text.clone()));
                        }
                    }
                });
            });
        });
        ui.add_space(8.0);
    }
}
