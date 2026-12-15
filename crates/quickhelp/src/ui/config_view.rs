//! Configure view: clone-based editing of categories, commands, and settings.

use std::collections::HashSet;

use eframe::egui::{self, Margin, RichText};

use quickhelp_core::categories::{
    add_category, commands_in, count_commands, delete_category, move_category,
    next_selection_after_delete, rename_category, swap_within_category, validate_new_name,
};
use quickhelp_core::model::{DEFAULT_CATEGORY, DEFAULT_TITLE};
use quickhelp_core::search::ratio;
use quickhelp_core::{
    commit_entry, CategoryTypeaheadMode, Command, CommandDatabase, EntryDraft, Kind, Source, Step,
    StepKind, ThemeMode,
};

use crate::app::Action;
use crate::ui::{settings_view, theme, widgets};

/// Which configure page is active.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Page {
    Categories,
    Commands { category: String },
    Editor { category: String, index: usize },
    Settings,
}

/// Editor string buffers, committed when the editor is left.
#[derive(Debug, Clone)]
struct EditorState {
    draft: EntryDraft,
    focus_title: bool,
}

/// Modal/dialog state inside configure.
#[derive(Debug, Clone)]
enum Modal {
    AddCategory {
        name: String,
        error: Option<String>,
    },
    AddCategoryError {
        message: String,
    },
    DeleteCategory {
        name: String,
        count: usize,
    },
    DeleteCommand {
        title: String,
        category: String,
        index: usize,
        visible_index: usize,
    },
    DiscardChanges,
    SaveError {
        message: String,
    },
    RenameCategory {
        old_name: String,
        new_name: String,
        error: Option<String>,
    },
}

/// Clone-based configure state. Nothing touches disk until Save.
#[derive(Debug, Clone)]
pub struct ConfigState {
    pub original: CommandDatabase,
    pub db: CommandDatabase,
    pub page: Page,
    pub selected_category: Option<String>,
    pub selected_command: Option<usize>,
    modal: Option<Modal>,
    editor: Option<EditorState>,
    settings: settings_view::SettingsViewState,
    scroll_selected_into_view: bool,
    /// Buffer for type-ahead category selection on the Categories page.
    typeahead_buffer: String,
    /// Last frame time when a character was added to the typeahead buffer.
    typeahead_last_input: Option<f64>,
}

impl ConfigState {
    #[cfg(test)]
    pub fn new(db: CommandDatabase) -> Self {
        Self::with_settings(
            db,
            settings_view::SettingsViewState::new(
                std::path::PathBuf::new(),
                std::path::PathBuf::new(),
                Source::Default,
                false,
                None,
            ),
        )
    }

    /// Creates Configure state with the resolved database-location details.
    pub fn with_settings(db: CommandDatabase, settings: settings_view::SettingsViewState) -> Self {
        let selected_category = db.categories.first().cloned();
        Self {
            original: db.clone(),
            db,
            page: Page::Categories,
            selected_category,
            selected_command: None,
            modal: None,
            editor: None,
            settings,
            scroll_selected_into_view: true,
            typeahead_buffer: String::new(),
            typeahead_last_input: None,
        }
    }

    pub fn is_dirty(&self) -> bool {
        let mut current = self.db.clone();
        if let (Page::Editor { index, .. }, Some(editor)) = (&self.page, &self.editor) {
            if let Some(entry) = current.commands.get_mut(*index) {
                commit_entry(entry, &editor.draft);
            }
        }
        current != self.original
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

    fn open_commands(&mut self, category: String) {
        self.selected_command = commands_in(&self.db.commands, &category).first().copied();
        self.page = Page::Commands { category };
        self.scroll_selected_into_view = true;
        self.typeahead_buffer.clear();
        self.typeahead_last_input = None;
    }

    fn open_editor(&mut self, category: String, index: usize, select_all: bool) {
        let Some(command) = self.db.commands.get(index) else {
            return;
        };
        self.editor = Some(EditorState {
            draft: EntryDraft::from_command(command),
            focus_title: select_all,
        });
        self.selected_command = Some(index);
        self.page = Page::Editor { category, index };
        self.typeahead_buffer.clear();
        self.typeahead_last_input = None;
    }

    /// Commits the active editor buffers into the cloned database.
    pub fn commit_editor(&mut self) {
        let index = match &self.page {
            Page::Editor { index, .. } => *index,
            _ => return,
        };
        let Some(draft) = self.editor.as_ref().map(|editor| editor.draft.clone()) else {
            return;
        };
        if let Some(entry) = self.db.commands.get_mut(index) {
            commit_entry(entry, &draft);
        }
    }

    fn leave_editor(&mut self) {
        let Page::Editor { category, .. } = self.page.clone() else {
            return;
        };
        self.commit_editor();
        self.editor = None;
        self.page = Page::Commands { category };
    }

    fn add_command(&mut self, category: &str) {
        let index = self.db.commands.len();
        self.db.commands.push(Command {
            category: category.to_string(),
            title: "New command".to_string(),
            ..Command::default()
        });
        self.open_editor(category.to_string(), index, true);
    }

    fn delete_command(&mut self, category: &str, index: usize, visible_index: usize) {
        if index >= self.db.commands.len() {
            return;
        }
        self.db.commands.remove(index);
        let visible = commands_in(&self.db.commands, category);
        self.selected_command = next_selection_after_delete(visible.len(), visible_index)
            .and_then(|position| visible.get(position).copied());
        self.scroll_selected_into_view = true;
    }
    /// Move category selection up by one.
    fn move_category_selection_up(&mut self) {
        if let Some(idx) = self.selected_index() {
            if idx > 0 {
                self.selected_category = self.db.categories.get(idx - 1).cloned();
                self.scroll_selected_into_view = true;
            }
        } else if !self.db.categories.is_empty() {
            self.selected_category = self.db.categories.last().cloned();
            self.scroll_selected_into_view = true;
        }
    }

    /// Move category selection down by one.
    fn move_category_selection_down(&mut self) {
        if let Some(idx) = self.selected_index() {
            if idx + 1 < self.db.categories.len() {
                self.selected_category = self.db.categories.get(idx + 1).cloned();
                self.scroll_selected_into_view = true;
            }
        } else if !self.db.categories.is_empty() {
            self.selected_category = self.db.categories.first().cloned();
            self.scroll_selected_into_view = true;
        }
    }

    /// Move command selection up by one within the current category.
    fn move_command_selection_up(&mut self) {
        if let Page::Commands { category } = &self.page.clone() {
            let visible = commands_in(&self.db.commands, category);
            if visible.is_empty() {
                return;
            }
            let current_pos = self
                .selected_command
                .and_then(|selected| visible.iter().position(|&index| index == selected));
            let next_pos = match current_pos {
                Some(pos) if pos > 0 => pos - 1,
                Some(_) => 0,
                None => visible.len() - 1,
            };
            self.selected_command = visible.get(next_pos).copied();
            self.scroll_selected_into_view = true;
        }
    }

    /// Move command selection down by one within the current category.
    fn move_command_selection_down(&mut self) {
        if let Page::Commands { category } = &self.page.clone() {
            let visible = commands_in(&self.db.commands, category);
            if visible.is_empty() {
                return;
            }
            let current_pos = self
                .selected_command
                .and_then(|selected| visible.iter().position(|&index| index == selected));
            let next_pos = match current_pos {
                Some(pos) if pos + 1 < visible.len() => pos + 1,
                Some(_) => visible.len() - 1,
                None => 0,
            };
            self.selected_command = visible.get(next_pos).copied();
            self.scroll_selected_into_view = true;
        }
    }

    /// Handle Alt+Left (go back) in configure view.
    /// Returns true if the navigation was handled.
    fn handle_alt_left(&mut self) -> bool {
        match &self.page {
            Page::Commands { .. } | Page::Editor { .. } | Page::Settings => {
                // If in editor, commit first
                if matches!(self.page, Page::Editor { .. }) {
                    self.leave_editor();
                }
                self.page = Page::Categories;
                true
            }
            Page::Categories => false,
        }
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

    // Keyboard input
    let (up, down, enter, alt_left, ctrl_comma) = ui.input_mut(|i| {
        (
            i.key_pressed(egui::Key::ArrowUp),
            i.key_pressed(egui::Key::ArrowDown),
            i.key_pressed(egui::Key::Enter),
            state.modal.is_none() && i.consume_key(egui::Modifiers::ALT, egui::Key::ArrowLeft),
            state.modal.is_none() && i.consume_key(egui::Modifiers::CTRL, egui::Key::Comma),
        )
    });

    // Ctrl+, saves and closes configure
    if ctrl_comma {
        state.commit_editor();
        actions.push(Action::SaveConfig);
        config_action = Some(ConfigAction::Close);
    }

    if up && state.modal.is_none() {
        match &state.page {
            Page::Categories => state.move_category_selection_up(),
            Page::Commands { .. } => state.move_command_selection_up(),
            Page::Editor { .. } | Page::Settings => {}
        }
    }
    if down && state.modal.is_none() {
        match &state.page {
            Page::Categories => state.move_category_selection_down(),
            Page::Commands { .. } => state.move_command_selection_down(),
            Page::Editor { .. } | Page::Settings => {}
        }
    }
    if enter && state.modal.is_none() {
        match &state.page {
            Page::Categories => {
                if let Some(idx) = state.selected_index() {
                    if let Some(name) = state.db.categories.get(idx).cloned() {
                        state.open_commands(name);
                    }
                }
            }
            Page::Commands { category } => {
                if let Some(index) = state.selected_command {
                    state.open_editor(category.clone(), index, false);
                }
            }
            Page::Editor { .. } | Page::Settings => {}
        }
    }
    if alt_left {
        state.handle_alt_left();
    }

    // Esc behavior
    let escape = ui.input(|i| i.key_pressed(egui::Key::Escape));
    if escape && state.modal.is_none() {
        match state.page.clone() {
            Page::Categories => {
                if !state.is_dirty() {
                    config_action = Some(ConfigAction::Close);
                }
            }
            Page::Editor { .. } => state.leave_editor(),
            Page::Commands { .. } | Page::Settings => {
                state.page = Page::Categories;
            }
        }
    }

    // Type-ahead category selection on Categories page
    let typeahead_mode = state.settings.category_typeahead_mode();
    if matches!(state.page, Page::Categories)
        && state.modal.is_none()
        && typeahead_mode != CategoryTypeaheadMode::Off
    {
        let events = ui.input(|i| i.raw.events.clone());
        let backspace = ui.input(|i| i.key_pressed(egui::Key::Backspace));
        let changed = edit_typeahead_buffer(&mut state.typeahead_buffer, &events, backspace);
        if changed {
            state.typeahead_last_input = Some(ui.input(|i| i.time));
            if !state.typeahead_buffer.is_empty() {
                let matches = find_category_matches(&state.db.categories, &state.typeahead_buffer);
                state.selected_category = matches
                    .first()
                    .map(|matched| state.db.categories[matched.index].clone());
                state.scroll_selected_into_view = state.selected_category.is_some();
            }
        }

        // Clear typeahead buffer on navigation keys or timeout
        let current_time = ui.input(|i| i.time);
        let should_clear = up
            || down
            || enter
            || escape
            || alt_left
            || state
                .typeahead_last_input
                .is_some_and(|last| current_time - last > 0.8);
        if should_clear && !state.typeahead_buffer.is_empty() {
            state.typeahead_buffer.clear();
            state.typeahead_last_input = None;
        }
    }

    egui::Panel::top("config_header")
        .frame(theme::bar_frame(ui.style()))
        .show(ui, |ui| {
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                let back_label = match &state.page {
                    Page::Categories => "‹ Back",
                    Page::Commands { .. } => "‹ Categories",
                    Page::Editor { .. } => "‹ Commands",
                    Page::Settings => "‹ Back",
                };
                if ui.button(back_label).clicked() {
                    match state.page.clone() {
                        Page::Categories => {
                            if state.is_dirty() {
                                state.modal = Some(Modal::DiscardChanges);
                            } else {
                                config_action = Some(ConfigAction::Close);
                            }
                        }
                        Page::Editor { .. } => state.leave_editor(),
                        Page::Commands { .. } | Page::Settings => {
                            state.page = Page::Categories;
                        }
                    }
                }
                ui.separator();
                match &state.page {
                    Page::Categories => {
                        ui.label(
                            RichText::new("Categories")
                                .strong()
                                .color(theme::palette().text_strong),
                        );
                        let typeahead_mode = state.settings.category_typeahead_mode();
                        if typeahead_mode != CategoryTypeaheadMode::Off
                            && !state.typeahead_buffer.is_empty()
                        {
                            ui.add_space(8.0);
                            let mode_label = match typeahead_mode {
                                CategoryTypeaheadMode::Filter => "Filter",
                                CategoryTypeaheadMode::Highlight => "Highlight",
                                _ => "",
                            };
                            ui.label(
                                RichText::new(format!(
                                    "{}: {}",
                                    mode_label, state.typeahead_buffer
                                ))
                                .color(theme::palette().text_secondary)
                                .monospace()
                                .size(12.0),
                            );
                        }
                    }
                    Page::Commands { category } => {
                        ui.label(
                            RichText::new(format!("Categories › Commands in {category}"))
                                .strong()
                                .color(theme::palette().text_strong),
                        );
                    }
                    Page::Editor { .. } => {
                        ui.label(
                            RichText::new(format!(
                                "Commands › Configure · {}",
                                editor_title(state)
                            ))
                            .strong()
                            .color(theme::palette().text_strong),
                        );
                    }
                    Page::Settings => {
                        ui.label(
                            RichText::new("Settings")
                                .strong()
                                .color(theme::palette().text_strong),
                        );
                    }
                }
                // Only show the Settings button when not already on the Settings page
                if !matches!(state.page, Page::Settings) {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Settings").clicked() {
                            state.commit_editor();
                            state.page = Page::Settings;
                        }
                    });
                }
            });
            ui.add_space(2.0);
        });

    egui::Panel::bottom("config_footer")
        .frame(theme::bar_frame(ui.style()))
        .show(ui, |ui| {
            ui.add_space(4.0);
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
                    if widgets::accent_button(ui, save_enabled, "Save Changes").clicked() {
                        state.commit_editor();
                        actions.push(Action::SaveConfig);
                    }
                });
            });
            ui.add_space(4.0);
        });

    if let Page::Commands { category } = state.page.clone() {
        egui::Panel::bottom("config_cmd_controls")
            .frame(theme::bar_frame(ui.style()))
            .show(ui, |ui| {
                show_command_controls(ui, state, &category);
            });
    }

    let page = state.page.clone();
    egui::CentralPanel::default()
        .frame(theme::canvas_frame(ui.style()))
        .show(ui, |ui| match page {
            Page::Categories => show_categories(ui, state),
            Page::Commands { category } => show_commands(ui, state, &category),
            Page::Editor { category, index } => show_editor(ui, state, &category, index),
            Page::Settings => actions.extend(
                settings_view::show(ui, &mut state.settings)
                    .into_iter()
                    .map(|action| match action {
                        settings_view::SettingsAction::Reload => Action::SettingsReload,
                        settings_view::SettingsAction::Reveal => Action::SettingsReveal,
                        settings_view::SettingsAction::ResetDefaultOverride => {
                            Action::SettingsResetDefaultOverride
                        }
                        settings_view::SettingsAction::SetTheme(theme) => {
                            Action::SettingsTheme(theme)
                        }
                        settings_view::SettingsAction::SetRememberLastCategory(enabled) => {
                            Action::SettingsRememberLastCategory(enabled)
                        }
                        settings_view::SettingsAction::SetPreventWindowManagerTiling(enabled) => {
                            Action::SettingsPreventWindowManagerTiling(enabled)
                        }
                        settings_view::SettingsAction::SetCategoryTypeaheadMode(mode) => {
                            Action::SettingsCategoryTypeaheadMode(mode)
                        }
                        settings_view::SettingsAction::ChangePath {
                            path,
                            choice,
                            reset_default,
                        } => Action::SettingsChangePath {
                            path,
                            choice,
                            reset_default,
                            database: state.db.clone(),
                        },
                    }),
            ),
        });

    draw_modal(ui, state, &mut config_action);

    (actions, config_action)
}

fn show_categories(ui: &mut egui::Ui, state: &mut ConfigState) {
    ui.heading(RichText::new("Command Categories").color(theme::palette().text_strong));
    ui.label(
        RichText::new("Select a category to view and edit its commands, or add a new category.")
            .color(theme::palette().text_secondary),
    );
    ui.add_space(8.0);

    if widgets::accent_button(ui, true, "+ Add Category").clicked() {
        state.modal = Some(Modal::AddCategory {
            name: String::new(),
            error: None,
        });
    }
    ui.add_space(8.0);

    // Keep result rows in registry order so reordering controls remain intuitive.
    let typeahead_mode = state.settings.category_typeahead_mode();
    let typeahead_buffer = state.typeahead_buffer.clone();
    let typeahead_matches = if !typeahead_buffer.is_empty() {
        find_category_matches(&state.db.categories, &typeahead_buffer)
    } else {
        Vec::new()
    };
    let best_match = typeahead_matches.first().map(|matched| matched.index);
    let matched_indices: HashSet<usize> = typeahead_matches
        .iter()
        .map(|matched| matched.index)
        .collect();

    let mut move_up = None;
    let mut move_down = None;
    let mut delete_category = None;
    let mut rename_category = None;
    let mut open_category = None;
    let selected_idx = state.selected_index();

    egui::Panel::bottom("config_cat_controls")
        .frame(theme::bar_frame(ui.style()))
        .show(ui, |ui| {
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                let has_sel = state.selected_index().is_some();
                let at_top = state.selected_index() == Some(0);
                let at_bottom = state
                    .selected_index()
                    .is_some_and(|i| i + 1 == state.db.categories.len());
                let is_uncat = state
                    .selected_category
                    .as_deref()
                    .is_some_and(|s| s.eq_ignore_ascii_case(DEFAULT_CATEGORY));
                if ui
                    .add_enabled(has_sel && !at_top, egui::Button::new("▲"))
                    .clicked()
                {
                    if let Some(name) = state.selected_category.clone() {
                        move_up = Some(name);
                    }
                }
                if ui
                    .add_enabled(has_sel && !at_bottom, egui::Button::new("▼"))
                    .clicked()
                {
                    if let Some(name) = state.selected_category.clone() {
                        move_down = Some(name);
                    }
                }
                ui.add_space(16.0);
                if widgets::danger_button(ui, has_sel && !is_uncat, "Delete").clicked() {
                    delete_category = state.selected_category.clone();
                }
                ui.add_space(8.0);
                if ui
                    .add_enabled(
                        has_sel && !is_uncat,
                        egui::Button::new(RichText::new("✏").size(14.0))
                            .min_size(egui::vec2(28.0, 28.0)),
                    )
                    .on_hover_text("Rename category")
                    .clicked()
                {
                    rename_category = state.selected_category.clone();
                }
            });
            ui.add_space(2.0);
        });

    egui::ScrollArea::vertical()
        .id_salt("config_categories")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(8.0); // top margin

            // Filter while preserving the stored category order.
            let categories_to_show: Vec<(usize, String)> = match typeahead_mode {
                CategoryTypeaheadMode::Filter if !typeahead_buffer.is_empty() => state
                    .db
                    .categories
                    .iter()
                    .enumerate()
                    .filter(|(index, _)| matched_indices.contains(index))
                    .map(|(index, name)| (index, name.clone()))
                    .collect(),
                CategoryTypeaheadMode::Highlight | CategoryTypeaheadMode::Off => state
                    .db
                    .categories
                    .iter()
                    .enumerate()
                    .map(|(i, n)| (i, n.clone()))
                    .collect(),
                CategoryTypeaheadMode::Filter => state
                    .db
                    .categories
                    .iter()
                    .enumerate()
                    .map(|(index, name)| (index, name.clone()))
                    .collect(),
            };

            if typeahead_mode == CategoryTypeaheadMode::Filter
                && !typeahead_buffer.is_empty()
                && typeahead_matches.is_empty()
            {
                ui.label(
                    RichText::new("No categories match this search.")
                        .color(theme::palette().text_secondary),
                );
            }

            for (idx, name) in categories_to_show {
                let count = count_commands(&state.db.commands, &name);
                let is_selected = selected_idx == Some(idx);
                let is_highlighted = typeahead_mode == CategoryTypeaheadMode::Highlight
                    && best_match == Some(idx)
                    && !typeahead_buffer.is_empty();
                let _is_uncat = name.eq_ignore_ascii_case(DEFAULT_CATEGORY);

                let count_label = format!("{count} command{}", if count == 1 { "" } else { "s" });
                let resp = widgets::interactive_row(
                    ui,
                    ui.make_persistent_id(("config_cat_row", idx)),
                    Margin::symmetric(12, 9),
                    is_selected || is_highlighted,
                    (is_selected || is_highlighted) && state.scroll_selected_into_view,
                    |ui| {
                        ui.horizontal(|ui| {
                            let name_style = if is_highlighted {
                                RichText::new(&name)
                                    .strong()
                                    .color(theme::palette().accent_text)
                            } else {
                                RichText::new(&name)
                                    .strong()
                                    .color(theme::palette().text_strong)
                            };
                            ui.label(name_style);
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.add_space(8.0);
                                    ui.label(RichText::new("›").color(
                                        if is_selected || is_highlighted {
                                            theme::palette().text_strong
                                        } else {
                                            theme::palette().text_secondary
                                        },
                                    ));
                                    widgets::count_pill(
                                        ui,
                                        &count_label,
                                        is_selected || is_highlighted,
                                    );
                                },
                            );
                        });
                    },
                );
                if resp.clicked() {
                    state.selected_category = Some(name.clone());
                    // Clear typeahead on explicit click
                    state.typeahead_buffer.clear();
                    state.typeahead_last_input = None;
                }
                if resp.double_clicked() {
                    state.selected_category = Some(name.clone());
                    open_category = Some(name.clone());
                    state.typeahead_buffer.clear();
                    state.typeahead_last_input = None;
                }
            }
            ui.add_space(8.0); // bottom margin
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
    if let Some(name) = delete_category {
        let count = count_commands(&state.db.commands, &name);
        state.modal = Some(Modal::DeleteCategory { name, count });
    }
    if let Some(name) = rename_category {
        state.modal = Some(Modal::RenameCategory {
            old_name: name.clone(),
            new_name: name,
            error: None,
        });
    }
    if let Some(name) = open_category {
        state.open_commands(name);
    }
}

#[allow(deprecated)]
fn modal_id(name: &str) -> egui::Id {
    egui::Id::new(name)
}

fn editor_title(state: &ConfigState) -> String {
    state
        .editor
        .as_ref()
        .map(|editor| {
            let title = editor.draft.title.trim();
            if title.is_empty() {
                DEFAULT_TITLE.to_string()
            } else {
                title.to_string()
            }
        })
        .unwrap_or_else(|| DEFAULT_TITLE.to_string())
}

fn show_commands(ui: &mut egui::Ui, state: &mut ConfigState, category: &str) {
    let count = count_commands(&state.db.commands, category);
    ui.horizontal(|ui| {
        ui.heading(
            RichText::new(format!("Commands in {category}")).color(theme::palette().text_strong),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            widgets::count_pill(
                ui,
                &format!("{count} command{}", if count == 1 { "" } else { "s" }),
                false,
            );
        });
    });
    ui.add_space(8.0);

    let visible = commands_in(&state.db.commands, category);
    let selected_command = state.selected_command;
    let selected_pos =
        selected_command.and_then(|selected| visible.iter().position(|&index| index == selected));

    let mut clicked_selection = None;
    let mut double_clicked = None;

    egui::ScrollArea::vertical()
        .id_salt("config_commands")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if visible.is_empty() {
                theme::card_frame(ui.style()).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new("No commands in this category yet")
                            .strong()
                            .color(theme::palette().text_strong),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("Click '+ Add' below to create your first command.")
                            .color(theme::palette().text_secondary),
                    );
                });
                return;
            }

            for (pos, &index) in visible.iter().enumerate() {
                let Some(command) = state.db.commands.get(index) else {
                    continue;
                };
                let is_selected = selected_pos == Some(pos);
                let secondary_color = if is_selected {
                    theme::palette().text_selected_secondary
                } else {
                    theme::palette().text_secondary
                };
                let resp = widgets::interactive_row(
                    ui,
                    ui.make_persistent_id(("config_command_row", index)),
                    Margin::symmetric(10, 8),
                    is_selected,
                    is_selected && state.scroll_selected_into_view,
                    |ui| {
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(&command.title)
                                        .strong()
                                        .color(theme::palette().text_strong),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        widgets::kind_badge(ui, command.kind);
                                    },
                                );
                            });
                            let snippet = widgets::first_line(&command.command);
                            if !snippet.is_empty() {
                                ui.label(RichText::new(snippet).monospace().color(secondary_color));
                            }
                            if !command.description.is_empty() {
                                ui.label(
                                    RichText::new(&command.description).color(secondary_color),
                                );
                            }
                        });
                    },
                );

                if resp.clicked() {
                    clicked_selection = Some(index);
                }
                if resp.double_clicked() {
                    clicked_selection = Some(index);
                    double_clicked = Some(index);
                }
            }
        });

    if let Some(index) = double_clicked {
        state.open_editor(category.to_string(), index, false);
        return;
    }
    if let Some(index) = clicked_selection {
        state.selected_command = Some(index);
    }
    state.scroll_selected_into_view = false;
}

fn show_command_controls(ui: &mut egui::Ui, state: &mut ConfigState, category: &str) {
    let visible = commands_in(&state.db.commands, category);
    let selected_command = state.selected_command;
    let selected_pos =
        selected_command.and_then(|selected| visible.iter().position(|&index| index == selected));

    let mut add = false;
    let mut configure = None;
    let mut move_up = None;
    let mut move_down = None;
    let mut delete = None;

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if widgets::accent_button(ui, true, "+ Add").clicked() {
            add = true;
        }
        if ui
            .add_enabled(selected_pos.is_some(), egui::Button::new("Configure"))
            .clicked()
        {
            configure = selected_command;
        }
        if ui
            .add_enabled(
                selected_pos.is_some_and(|pos| pos > 0),
                egui::Button::new("▲"),
            )
            .clicked()
        {
            move_up = selected_command;
        }
        if ui
            .add_enabled(
                selected_pos.is_some_and(|pos| pos + 1 < visible.len()),
                egui::Button::new("▼"),
            )
            .clicked()
        {
            move_down = selected_command;
        }
        if widgets::danger_button(ui, selected_pos.is_some(), "Delete").clicked() {
            if let (Some(index), Some(pos)) = (selected_command, selected_pos) {
                delete = Some((index, pos));
            }
        }
    });
    ui.add_space(4.0);
    ui.label(
        RichText::new("Tip: Double-click any command to configure its details.")
            .small()
            .color(theme::palette().text_secondary),
    );
    ui.add_space(2.0);

    if add {
        state.add_command(category);
        return;
    }
    if let Some(index) = configure {
        state.open_editor(category.to_string(), index, false);
        return;
    }

    let mut moved = false;
    if let Some(index) = move_up {
        if let Some(pos) = selected_pos {
            if pos > 0 {
                let target = visible[pos - 1];
                if swap_within_category(&mut state.db.commands, category, index, target) {
                    state.selected_command = Some(target);
                    moved = true;
                }
            }
        }
    }
    if let Some(index) = move_down {
        if let Some(pos) = selected_pos {
            if let Some(&target) = visible.get(pos + 1) {
                if swap_within_category(&mut state.db.commands, category, index, target) {
                    state.selected_command = Some(target);
                    moved = true;
                }
            }
        }
    }

    if let Some((index, visible_index)) = delete {
        if let Some(command) = state.db.commands.get(index) {
            state.modal = Some(Modal::DeleteCommand {
                title: command.title.clone(),
                category: category.to_string(),
                index,
                visible_index,
            });
        }
    }

    state.scroll_selected_into_view |= moved;
}

fn show_editor(ui: &mut egui::Ui, state: &mut ConfigState, category: &str, index: usize) {
    let _ = index;
    if state.editor.is_none() {
        state.page = Page::Commands {
            category: category.to_string(),
        };
        return;
    }
    let Some(editor) = state.editor.as_mut() else {
        return;
    };

    egui::ScrollArea::vertical()
        .id_salt("config_editor")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            theme::card_frame(ui.style()).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("General Information")
                        .strong()
                        .color(theme::palette().text_strong),
                );
                ui.add_space(6.0);

                ui.horizontal(|ui| {
                    ui.label("Category:");
                    ui.label(
                        RichText::new(category)
                            .strong()
                            .color(theme::palette().text_strong),
                    );
                    widgets::chip(ui, "fixed");
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label("Type:");
                    egui::ComboBox::from_id_salt("editor_kind")
                        .selected_text(kind_label(editor.draft.kind))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut editor.draft.kind,
                                Kind::Command,
                                "Shell Command",
                            );
                            ui.selectable_value(
                                &mut editor.draft.kind,
                                Kind::Url,
                                "Web Link (URL)",
                            );
                            ui.selectable_value(&mut editor.draft.kind, Kind::Prompt, "AI Prompt");
                            ui.selectable_value(
                                &mut editor.draft.kind,
                                Kind::Process,
                                "Process (multi-step)",
                            );
                        });
                });
                ui.add_space(6.0);

                ui.label("Title");
                let mut title_output = egui::TextEdit::singleline(&mut editor.draft.title)
                    .hint_text("e.g. Convert MP4 to GIF")
                    .desired_width(f32::INFINITY)
                    .show(ui);
                if editor.focus_title {
                    let title_id = title_output.response.id;
                    title_output.response.request_focus();
                    title_output.state.cursor.set_char_range(Some(
                        egui::text::CCursorRange::select_all_str(&editor.draft.title),
                    ));
                    title_output.state.store(ui.ctx(), title_id);
                    editor.focus_title = false;
                }
                ui.add_space(6.0);

                ui.label("Description");
                ui.add(
                    egui::TextEdit::multiline(&mut editor.draft.description)
                        .desired_width(f32::INFINITY)
                        .desired_rows(3),
                );
            });

            ui.add_space(8.0);

            if editor.draft.kind.is_process() {
                show_steps_editor(ui, editor);
            } else {
                theme::card_frame(ui.style()).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new("Command / Action")
                            .strong()
                            .color(theme::palette().text_strong),
                    );
                    ui.add_space(6.0);
                    ui.label("Command / URL");
                    ui.add(
                        egui::TextEdit::multiline(&mut editor.draft.command)
                            .code_editor()
                            .text_color(theme::palette().text_strong)
                            .background_color(theme::palette().surface_code)
                            .lock_focus(false)
                            .desired_width(f32::INFINITY)
                            .desired_rows(4),
                    );
                });
            }

            ui.add_space(8.0);

            theme::card_frame(ui.style()).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("Tags & Notes")
                        .strong()
                        .color(theme::palette().text_strong),
                );
                ui.add_space(6.0);
                ui.label("Tags / Keywords");
                ui.add(
                    egui::TextEdit::singleline(&mut editor.draft.keywords)
                        .hint_text("comma separated")
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(6.0);
                ui.label("Notes");
                ui.add(
                    egui::TextEdit::multiline(&mut editor.draft.notes)
                        .desired_width(f32::INFINITY)
                        .desired_rows(4),
                );
            });
        });
}

fn show_steps_editor(ui: &mut egui::Ui, editor: &mut EditorState) {
    theme::card_frame(ui.style()).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(
            RichText::new("Steps")
                .strong()
                .color(theme::palette().text_strong),
        );
        ui.add_space(6.0);
        ui.label(
            RichText::new("Each step can be a command to run or a text instruction.")
                .small()
                .color(theme::palette().text_secondary),
        );
        ui.add_space(8.0);

        // We need to collect actions since we can't mutate while iterating
        let mut to_remove: Option<usize> = None;
        let mut to_move_up: Option<usize> = None;
        let mut to_move_down: Option<usize> = None;

        let steps_len = editor.draft.steps.len();
        for (i, step) in editor.draft.steps.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                // Step number
                ui.label(
                    RichText::new(format!("{}.", i + 1))
                        .strong()
                        .color(theme::palette().text_strong)
                        .monospace(),
                );
                // Kind selector
                egui::ComboBox::from_id_salt(format!("step_kind_{}", i))
                    .selected_text(step_kind_label(step.kind))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut step.kind, StepKind::Command, "Command");
                        ui.selectable_value(&mut step.kind, StepKind::Text, "Text");
                    });
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.add_space(24.0); // indent
                ui.vertical(|ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut step.text)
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
                            .hint_text(if step.kind == StepKind::Command {
                                "e.g. git commit -m \"msg\""
                            } else {
                                "e.g. Check that tests pass before pushing"
                            })
                            .desired_width(f32::INFINITY)
                            .desired_rows(if step.kind == StepKind::Command { 3 } else { 2 }),
                    );
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.add_space(24.0);
                        if widgets::danger_button(ui, true, "Remove").clicked() {
                            to_remove = Some(i);
                        }
                        if i > 0 && ui.button("▲ Up").clicked() {
                            to_move_up = Some(i);
                        }
                        if i + 1 < steps_len && ui.button("▼ Down").clicked() {
                            to_move_down = Some(i);
                        }
                    });
                });
            });
            ui.add_space(12.0);
        }

        // Apply mutations after the loop
        if let Some(i) = to_remove {
            editor.draft.steps.remove(i);
        }
        if let Some(i) = to_move_up {
            if i > 0 {
                editor.draft.steps.swap(i, i - 1);
            }
        }
        if let Some(i) = to_move_down {
            if i + 1 < editor.draft.steps.len() {
                editor.draft.steps.swap(i, i + 1);
            }
        }

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.add_space(24.0);
            if widgets::accent_button(ui, true, "+ Add step").clicked() {
                editor.draft.steps.push(Step::command(String::new()));
            }
        });
    });
}

fn step_kind_label(kind: StepKind) -> &'static str {
    match kind {
        StepKind::Command => "Command",
        StepKind::Text => "Text",
    }
}

fn kind_label(kind: Kind) -> &'static str {
    match kind {
        Kind::Url => "Web Link (URL)",
        Kind::Prompt => "AI Prompt",
        Kind::Process => "Process (multi-step)",
        _ => "Shell Command",
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct CategoryMatch {
    index: usize,
    tier: u8,
    similarity: f64,
}

fn find_category_matches(categories: &[String], query: &str) -> Vec<CategoryMatch> {
    const FUZZY_MIN_QUERY_CHARS: usize = 4;
    const FUZZY_MIN_RATIO: f64 = 0.72;

    let needle = query.to_lowercase();
    if needle.is_empty() {
        return Vec::new();
    }

    let mut matches = Vec::new();
    for (index, category) in categories.iter().enumerate() {
        let normalized = category.to_lowercase();
        let matched = if normalized.starts_with(&needle) {
            Some((0, 1.0))
        } else if normalized.contains(&needle) {
            Some((1, 1.0))
        } else if needle.chars().count() >= FUZZY_MIN_QUERY_CHARS {
            let similarity = normalized
                .split_whitespace()
                .map(|word| ratio(&needle, word))
                .chain(std::iter::once(ratio(&needle, &normalized)))
                .fold(0.0, f64::max);
            (similarity >= FUZZY_MIN_RATIO).then_some((2, similarity))
        } else {
            None
        };

        if let Some((tier, similarity)) = matched {
            matches.push(CategoryMatch {
                index,
                tier,
                similarity,
            });
        }
    }

    matches.sort_by(|left, right| {
        left.tier
            .cmp(&right.tier)
            .then_with(|| {
                if left.tier == 2 {
                    right.similarity.total_cmp(&left.similarity)
                } else {
                    std::cmp::Ordering::Equal
                }
            })
            .then_with(|| left.index.cmp(&right.index))
    });
    matches
}

fn edit_typeahead_buffer(buffer: &mut String, events: &[egui::Event], backspace: bool) -> bool {
    let mut changed = false;
    for event in events {
        if let egui::Event::Text(text) = event {
            for character in text.chars().filter(|character| !character.is_control()) {
                buffer.push(character);
                changed = true;
            }
        }
    }
    if backspace {
        changed |= buffer.pop().is_some();
    }
    changed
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
                ui.text_edit_singleline(&mut name);
                let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                if enter {
                    ok = true;
                }
                if let Some(err) = &error {
                    ui.colored_label(ui.visuals().error_fg_color, err);
                }
                ui.horizontal(|ui| {
                    if widgets::accent_button(ui, true, "OK").clicked() {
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
                            state.open_commands(normalized);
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
            if resp.should_close() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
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
                    if widgets::danger_button(ui, true, "Delete").clicked() {
                        confirm = true;
                    }
                });
            });
            if resp.should_close() || cancel || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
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
        Modal::RenameCategory {
            old_name,
            mut new_name,
            error,
        } => {
            let mut ok = false;
            let mut cancel = false;
            let resp = egui::Modal::new(modal_id("modal_rename_category")).show(ui.ctx(), |ui| {
                ui.heading(format!("Rename category \"{old_name}\""));
                ui.label("New name:");
                ui.text_edit_singleline(&mut new_name);
                let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                if enter {
                    ok = true;
                }
                if let Some(err) = &error {
                    ui.colored_label(ui.visuals().error_fg_color, err);
                }
                ui.horizontal(|ui| {
                    if widgets::accent_button(ui, true, "OK").clicked() {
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
                match validate_new_name(&new_name, &state.db.categories, Some(&old_name)) {
                    Ok(normalized) => {
                        match rename_category(
                            &mut state.db.categories,
                            &mut state.db.commands,
                            &old_name,
                            &normalized,
                        ) {
                            Ok(new_spelling) => {
                                // Update selected_category if it was the renamed one
                                if state.selected_category.as_deref() == Some(&old_name) {
                                    state.selected_category = Some(new_spelling.clone());
                                }
                                state.modal = None;
                            }
                            Err(err) => {
                                state.modal = Some(Modal::RenameCategory {
                                    old_name,
                                    new_name,
                                    error: Some(err.to_string()),
                                });
                            }
                        }
                    }
                    Err(err) => {
                        state.modal = Some(Modal::RenameCategory {
                            old_name,
                            new_name,
                            error: Some(err.to_string()),
                        });
                    }
                }
            } else {
                state.modal = Some(Modal::RenameCategory {
                    old_name,
                    new_name,
                    error,
                });
            }
        }
        Modal::DeleteCommand {
            title,
            category,
            index,
            visible_index,
        } => {
            let mut confirm = false;
            let mut cancel = false;
            let resp = egui::Modal::new(modal_id("modal_delete_command")).show(ui.ctx(), |ui| {
                ui.heading(format!("Delete command \"{title}\"?"));
                ui.label(format!("It will be removed from {category}."));
                ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() {
                        cancel = true;
                    }
                    if widgets::danger_button(ui, true, "Delete").clicked() {
                        confirm = true;
                    }
                });
            });
            if resp.should_close() || cancel || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                state.modal = None;
            } else if confirm {
                state.delete_command(&category, index, visible_index);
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
                    if widgets::danger_button(ui, true, "Discard").clicked() {
                        discard = true;
                    }
                });
            });
            if resp.should_close() || cancel || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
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
            if resp.should_close() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                state.modal = None;
            }
        }
    }
}

impl ConfigState {
    pub fn set_save_error(&mut self, message: String) {
        self.modal = Some(Modal::SaveError { message });
    }

    pub fn set_settings_error(&mut self, message: String) {
        self.settings.set_error(message);
    }

    pub fn set_settings_remember(&mut self, enabled: bool) {
        self.settings.set_remember_last_category(enabled);
    }

    pub fn set_settings_prevent_window_manager_tiling(&mut self, enabled: bool) {
        self.settings.set_prevent_window_manager_tiling(enabled);
    }

    pub fn set_settings_category_typeahead_mode(&mut self, mode: CategoryTypeaheadMode) {
        self.settings.set_category_typeahead_mode(mode);
    }

    pub fn set_settings_theme(&mut self, theme: ThemeMode) {
        self.settings.set_theme(theme);
    }

    pub fn update_settings_location(&mut self, path: std::path::PathBuf, source: Source) {
        self.settings.update_location(path, source);
    }

    pub fn request_settings_existing_choice(
        &mut self,
        path: std::path::PathBuf,
        reset_default: bool,
    ) {
        self.settings.request_existing_choice(path, reset_default);
    }

    pub fn replace_database(&mut self, database: CommandDatabase) {
        self.db = database.clone();
        self.original = database;
        self.ensure_selection();
        self.settings.clear_error();
    }

    #[cfg(test)]
    pub(crate) fn has_settings_existing_choice(&self) -> bool {
        self.settings.has_existing_file_choice()
    }

    #[cfg(test)]
    pub(crate) fn settings_source(&self) -> Source {
        self.settings.source()
    }

    #[cfg(test)]
    pub(crate) fn settings_category_typeahead_mode(&self) -> CategoryTypeaheadMode {
        self.settings.category_typeahead_mode()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn command(category: &str, title: &str) -> Command {
        Command {
            category: category.to_string(),
            title: title.to_string(),
            ..Command::default()
        }
    }

    fn state() -> ConfigState {
        let db = CommandDatabase {
            categories: vec!["Video".to_string(), "Web".to_string()],
            commands: vec![
                command("Video", "First"),
                command("Web", "Link"),
                command("Video", "Second"),
            ],
        };
        ConfigState::new(db)
    }

    #[test]
    fn category_matches_include_prefix_substring_and_fuzzy_results_in_priority_order() {
        let categories = vec![
            "Video Tools".to_string(),
            "Tools for Video".to_string(),
            "Videography".to_string(),
            "Other".to_string(),
        ];

        let matches = find_category_matches(&categories, "video");

        assert_eq!(
            matches
                .iter()
                .map(|matched| matched.index)
                .collect::<Vec<_>>(),
            vec![0, 2, 1]
        );
        assert_eq!(matches[0].tier, 0);
        assert_eq!(matches[1].tier, 0);
        assert_eq!(matches[2].tier, 1);

        let fuzzy = find_category_matches(&categories, "videx");
        assert_eq!(fuzzy.first().map(|matched| matched.index), Some(0));
        assert_eq!(fuzzy.first().map(|matched| matched.tier), Some(2));
    }

    #[test]
    fn category_matching_is_unicode_aware_and_keeps_stable_ties() {
        let categories = vec![
            "Éditeurs".to_string(),
            "Édition".to_string(),
            "Other".to_string(),
        ];

        let matches = find_category_matches(&categories, "éD");

        assert_eq!(
            matches
                .iter()
                .map(|matched| matched.index)
                .collect::<Vec<_>>(),
            vec![0, 1]
        );
    }

    #[test]
    fn typeahead_input_accepts_unicode_and_backspace_removes_one_character() {
        let mut buffer = String::new();
        assert!(edit_typeahead_buffer(
            &mut buffer,
            &[egui::Event::Text("É🦀".to_string())],
            false
        ));
        assert_eq!(buffer, "É🦀");

        assert!(edit_typeahead_buffer(&mut buffer, &[], true));
        assert_eq!(buffer, "É");
    }

    #[test]
    fn add_command_opens_a_selected_editor_on_a_new_entry() {
        let mut state = state();
        state.open_commands("Video".to_string());
        state.add_command("Video");

        assert!(matches!(state.page, Page::Editor { .. }));
        assert_eq!(state.selected_command, Some(3));
        let editor = state.editor.as_ref().expect("editor");
        assert_eq!(editor.draft.title, "New command");
        assert!(editor.focus_title);
        assert_eq!(state.db.commands[3].category, "Video");
    }

    #[test]
    fn committing_the_editor_normalizes_the_draft() {
        let mut state = state();
        state.open_editor("Video".to_string(), 0, false);
        let editor = state.editor.as_mut().expect("editor");
        editor.draft.title = "   ".to_string();
        editor.draft.keywords = "a, A, b,,".to_string();
        editor.draft.command = "  https://example.com  ".to_string();
        editor.draft.kind = Kind::Url;

        state.commit_editor();

        let entry = &state.db.commands[0];
        assert_eq!(entry.title, "Untitled");
        assert_eq!(entry.keywords, vec!["a", "b"]);
        assert_eq!(entry.command, "https://example.com");
        assert_eq!(entry.kind, Kind::Url);
    }

    #[test]
    fn leaving_the_editor_returns_to_commands_and_keeps_the_changes() {
        let mut state = state();
        state.open_editor("Video".to_string(), 0, false);
        state.editor.as_mut().expect("editor").draft.title = " Renamed ".to_string();

        state.leave_editor();

        assert_eq!(
            state.page,
            Page::Commands {
                category: "Video".to_string()
            }
        );
        assert_eq!(state.db.commands[0].title, "Renamed");
        assert!(state.editor.is_none());
    }

    #[test]
    fn deleting_a_command_selects_the_previous_entry_or_nothing() {
        let mut state = state();
        state.open_commands("Video".to_string());
        let visible = commands_in(&state.db.commands, "Video");
        assert_eq!(visible.len(), 2);

        state.delete_command("Video", visible[1], 1);
        assert_eq!(state.selected_command, Some(0));

        let visible = commands_in(&state.db.commands, "Video");
        assert_eq!(visible.len(), 1);
        state.delete_command("Video", visible[0], 0);
        assert_eq!(state.selected_command, None);
        assert!(commands_in(&state.db.commands, "Video").is_empty());
    }

    #[test]
    fn commit_editor_ignores_stale_buffers_outside_the_editor_page() {
        let mut state = state();
        state.open_editor("Video".to_string(), 0, false);
        state.editor.as_mut().expect("editor").draft.title = "Discarded".to_string();
        state.page = Page::Commands {
            category: "Video".to_string(),
        };

        state.commit_editor();

        assert_eq!(state.db.commands[0].title, "First");
    }

    #[test]
    fn dirty_state_includes_uncommitted_editor_buffers() {
        let mut state = state();
        state.open_editor("Video".to_string(), 0, false);
        assert!(!state.is_dirty());

        state.editor.as_mut().expect("editor").draft.title = "Changed".to_string();

        assert!(state.is_dirty());
    }
}
