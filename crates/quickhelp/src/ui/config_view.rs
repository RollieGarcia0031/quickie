//! Configure view: clone-based editing of categories, commands, and settings.

use eframe::egui;

use quickhelp_core::categories::{
    add_category, count_commands, delete_category, move_category, validate_new_name,
};
use quickhelp_core::model::DEFAULT_CATEGORY;
use quickhelp_core::CommandDatabase;

use crate::app::Action;

/// Which configure page is active.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Page {
    Categories,
    Commands { category: String },
    Settings,
}

/// Modal/dialog state inside configure.
#[derive(Debug, Clone)]
enum Modal {
    AddCategory { name: String, error: Option<String> },
    AddCategoryError { message: String },
    DeleteCategory { name: String, count: usize },
    DiscardChanges,
    SaveError { message: String },
}

/// Clone-based configure state. Nothing touches disk until Save.
#[derive(Debug, Clone)]
pub struct ConfigState {
    pub original: CommandDatabase,
    pub db: CommandDatabase,
    pub page: Page,
    pub selected_category: Option<String>,
    modal: Option<Modal>,
    scroll_selected_into_view: bool,
}

impl ConfigState {
    pub fn new(db: CommandDatabase) -> Self {
        let selected_category = db.categories.first().cloned();
        Self {
            original: db.clone(),
            db,
            page: Page::Categories,
            selected_category,
            modal: None,
            scroll_selected_into_view: true,
        }
    }

    pub fn is_dirty(&self) -> bool {
        self.db != self.original
    }

    fn selected_index(&self) -> Option<usize> {
        let selected = self.selected_category.as_deref()?;
        self.db
            .categories
            .iter()
            .position(|c| c.eq_ignore_ascii_case(selected))
    }

    fn ensure_selection(&mut self) {
        if let Some(idx) = self.selected_index() {
            self.selected_category = self.db.categories.get(idx).cloned();
            return;
        }
        self.selected_category = self.db.categories.first().cloned();
    }
}

/// Actions emitted by configure view.
#[derive(Debug)]
pub enum ConfigAction {
    Close,
}

/// Draw configure view. Returns app actions.
pub fn show(ui: &mut egui::Ui, state: &mut ConfigState) -> (Vec<Action>, Option<ConfigAction>) {
    let mut actions = Vec::new();
    let mut config_action = None;

    // Esc behavior
    let escape = ui.input(|i| i.key_pressed(egui::Key::Escape));
    if escape && state.modal.is_none() {
        match &state.page {
            Page::Categories => {
                if !state.is_dirty() {
                    config_action = Some(ConfigAction::Close);
                }
            }
            Page::Commands { .. } | Page::Settings => {
                state.page = Page::Categories;
            }
        }
    }

    egui::Panel::top("config_header").show(ui, |ui| {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let back_label = match &state.page {
                Page::Categories => "‹ Back",
                Page::Commands { .. } => "‹ Categories",
                Page::Settings => "‹ Back",
            };
            if ui.button(back_label).clicked() {
                match &state.page {
                    Page::Categories => {
                        if state.is_dirty() {
                            state.modal = Some(Modal::DiscardChanges);
                        } else {
                            config_action = Some(ConfigAction::Close);
                        }
                    }
                    Page::Commands { .. } | Page::Settings => {
                        state.page = Page::Categories;
                    }
                }
            }
            ui.separator();
            match &state.page {
                Page::Categories => {
                    ui.label("Categories");
                }
                Page::Commands { category } => {
                    ui.label(format!("Categories › Commands in {category}"));
                }
                Page::Settings => {
                    ui.label("Settings");
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Settings").clicked() {
                    state.page = Page::Settings;
                }
            });
        });
        ui.add_space(4.0);
    });

    egui::Panel::bottom("config_footer").show(ui, |ui| {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui.button("Cancel").clicked() {
                if state.is_dirty() {
                    state.modal = Some(Modal::DiscardChanges);
                } else {
                    config_action = Some(ConfigAction::Close);
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let save_enabled = state.modal.is_none();
                if ui
                    .add_enabled(save_enabled, egui::Button::new("Save Changes"))
                    .clicked()
                {
                    actions.push(Action::SaveConfig);
                }
            });
        });
        ui.add_space(6.0);
    });

    egui::CentralPanel::default().show(ui, |ui| match &state.page {
        Page::Categories => show_categories(ui, state),
        Page::Commands { category } => {
            ui.heading(format!("Commands in {category}"));
            ui.label("Commands page will be implemented in T13.");
        }
        Page::Settings => {
            ui.heading("Settings");
            ui.label("Settings page will be implemented in T14.");
        }
    });

    draw_modal(ui, state, &mut config_action);

    (actions, config_action)
}

fn show_categories(ui: &mut egui::Ui, state: &mut ConfigState) {
    ui.heading("Command Categories");
    ui.label("Select a category to view and edit its commands, or add a new category.");
    ui.add_space(8.0);

    if ui.button("+ Add Category").clicked() {
        state.modal = Some(Modal::AddCategory {
            name: String::new(),
            error: None,
        });
    }
    ui.add_space(8.0);

    let mut move_up = None;
    let mut move_down = None;
    let mut open_category = None;
    let mut delete_category_name = None;
    let selected_idx = state.selected_index();

    egui::Panel::bottom("config_cat_controls").show(ui, |ui| {
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let has_sel = state.selected_index().is_some();
            let at_top = state.selected_index() == Some(0);
            let at_bottom = state
                .selected_index()
                .is_some_and(|i| i + 1 == state.db.categories.len());
            if ui
                .add_enabled(has_sel && !at_top, egui::Button::new("Up"))
                .clicked()
            {
                if let Some(name) = state.selected_category.clone() {
                    move_up = Some(name);
                }
            }
            if ui
                .add_enabled(has_sel && !at_bottom, egui::Button::new("Down"))
                .clicked()
            {
                if let Some(name) = state.selected_category.clone() {
                    move_down = Some(name);
                }
            }
        });
    });

    egui::CentralPanel::default()
        .frame(egui::Frame::NONE)
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("config_categories")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for idx in 0..state.db.categories.len() {
                        let name = state.db.categories[idx].clone();
                        let count = count_commands(&state.db.commands, &name);
                        let is_selected = selected_idx == Some(idx);
                        let is_uncat = name.eq_ignore_ascii_case(DEFAULT_CATEGORY);

                        let frame = egui::Frame::new()
                            .fill(if is_selected {
                                ui.visuals().selection.bg_fill
                            } else {
                                egui::Color32::TRANSPARENT
                            })
                            .inner_margin(egui::Margin::symmetric(8, 6));
                        let resp = frame
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    let label = format!("📁 {name}");
                                    let row_resp = ui.add(
                                        egui::Label::new(egui::RichText::new(label).strong())
                                            .sense(egui::Sense::click()),
                                    );
                                    ui.label(format!(
                                        "{count} command{}",
                                        if count == 1 { "" } else { "s" }
                                    ));
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui
                                                .add_enabled(!is_uncat, egui::Button::new("Delete"))
                                                .clicked()
                                            {
                                                delete_category_name = Some(name.clone());
                                            }
                                            ui.label("›");
                                        },
                                    );
                                    row_resp
                                })
                                .inner
                            })
                            .inner;

                        if resp.clicked() {
                            state.selected_category = Some(name.clone());
                        }
                        if resp.double_clicked() {
                            state.selected_category = Some(name.clone());
                            open_category = Some(name.clone());
                        }
                        if is_selected && state.scroll_selected_into_view {
                            resp.scroll_to_me(Some(egui::Align::Center));
                        }
                    }
                });
        });

    let moved = move_up.is_some() || move_down.is_some();
    if let Some(name) = move_up {
        if move_category(&mut state.db.categories, &name, -1) {
            state.selected_category = Some(name);
        }
    }
    if let Some(name) = move_down {
        if move_category(&mut state.db.categories, &name, 1) {
            state.selected_category = Some(name);
        }
    }
    state.scroll_selected_into_view = moved;
    if let Some(name) = delete_category_name {
        let count = count_commands(&state.db.commands, &name);
        state.modal = Some(Modal::DeleteCategory { name, count });
    }
    if let Some(name) = open_category {
        state.page = Page::Commands { category: name };
    }
}

#[allow(deprecated)]
fn modal_id(name: &str) -> egui::Id {
    egui::Id::new(name)
}

fn draw_modal(
    ui: &mut egui::Ui,
    state: &mut ConfigState,
    config_action: &mut Option<ConfigAction>,
) {
    let Some(modal) = state.modal.clone() else {
        return;
    };
    match modal {
        Modal::AddCategory { mut name, error } => {
            let mut ok = false;
            let mut cancel = false;
            let resp = egui::Modal::new(modal_id("modal_add_category")).show(ui.ctx(), |ui| {
                ui.heading("New category");
                ui.label("Category name:");
                let resp = ui.text_edit_singleline(&mut name);
                if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    ok = true;
                }
                if let Some(err) = &error {
                    ui.colored_label(ui.visuals().error_fg_color, err);
                }
                ui.horizontal(|ui| {
                    if ui.button("OK").clicked() {
                        ok = true;
                    }
                    if ui.button("Cancel").clicked() {
                        cancel = true;
                    }
                });
            });
            if resp.should_close() || cancel {
                state.modal = None;
            } else if ok {
                match validate_new_name(&name, &state.db.categories, None) {
                    Ok(normalized) => {
                        if let Err(err) = add_category(&mut state.db.categories, &normalized) {
                            state.modal = Some(Modal::AddCategoryError {
                                message: err.to_string(),
                            });
                        } else {
                            state.selected_category = Some(normalized.clone());
                            state.page = Page::Commands {
                                category: normalized,
                            };
                            state.modal = None;
                        }
                    }
                    Err(err) => {
                        state.modal = Some(Modal::AddCategory {
                            name,
                            error: Some(err.to_string()),
                        });
                    }
                }
            } else {
                state.modal = Some(Modal::AddCategory { name, error });
            }
        }
        Modal::AddCategoryError { message } => {
            let resp =
                egui::Modal::new(modal_id("modal_add_category_error")).show(ui.ctx(), |ui| {
                    ui.heading("Could not create category");
                    ui.label(&message);
                    if ui.button("OK").clicked() {
                        ui.close();
                    }
                });
            if resp.should_close() {
                state.modal = None;
            }
        }
        Modal::DeleteCategory { name, count } => {
            let mut confirm = false;
            let mut cancel = false;
            let resp = egui::Modal::new(modal_id("modal_delete_category")).show(ui.ctx(), |ui| {
                ui.heading(format!("Delete category \"{name}\"?"));
                if count == 0 {
                    ui.label("It has no commands.");
                } else {
                    ui.label(format!(
                        "Its {count} command{} will move to Uncategorized.",
                        if count == 1 { "" } else { "s" }
                    ));
                }
                ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() {
                        cancel = true;
                    }
                    if ui.button("Delete").clicked() {
                        confirm = true;
                    }
                });
            });
            if resp.should_close() || cancel {
                state.modal = None;
            } else if confirm {
                let _ = delete_category(
                    &mut state.db.categories,
                    &mut state.db.commands,
                    &name,
                    DEFAULT_CATEGORY,
                );
                state.ensure_selection();
                state.modal = None;
            }
        }
        Modal::DiscardChanges => {
            let mut discard = false;
            let mut cancel = false;
            let resp = egui::Modal::new(modal_id("modal_discard_changes")).show(ui.ctx(), |ui| {
                ui.heading("Discard your changes?");
                ui.label("Your unsaved changes will be lost.");
                ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() {
                        cancel = true;
                    }
                    if ui.button("Discard").clicked() {
                        discard = true;
                    }
                });
            });
            if resp.should_close() || cancel {
                state.modal = None;
            } else if discard {
                state.modal = None;
                *config_action = Some(ConfigAction::Close);
            }
        }
        Modal::SaveError { message } => {
            let resp = egui::Modal::new(modal_id("modal_save_error")).show(ui.ctx(), |ui| {
                ui.heading("Could not save");
                ui.label(&message);
                if ui.button("OK").clicked() {
                    ui.close();
                }
            });
            if resp.should_close() {
                state.modal = None;
            }
        }
    }
}

impl ConfigState {
    pub fn set_save_error(&mut self, message: String) {
        self.modal = Some(Modal::SaveError { message });
    }
}
