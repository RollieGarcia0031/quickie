//! Main view: search, category navigation, results, detail pane.

use eframe::egui::{self, FontId, Key, Margin, RichText};

use quickhelp_core::categories::{commands_in, count_commands};
use quickhelp_core::{parse_query, ranked_groups, CommandDatabase, Query, SearchIndex, StepKind};

use crate::app::Action;
use crate::ui::{detail, theme, widgets};

/// A row in the results list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Row {
    CategoryHeader { name: String, count: usize },
    Category { name: String, count: usize },
    Back,
    Entry { index: usize },
    Empty { query: String },
}

impl Row {
    pub fn selectable(&self) -> bool {
        matches!(self, Row::Category { .. } | Row::Back | Row::Entry { .. })
    }
}

/// Main view state.
pub struct MainViewState {
    pub search_text: String,
    pub active_category: Option<String>,
    pub rows: Vec<Row>,
    pub selected: Option<usize>,
    pub parsed_query: Query,
    pub focus_search: bool,
    pub status_override: Option<String>,
    /// Set when the selection changed in a way that should be brought into view
    /// (keyboard navigation or a rebuilt list). Consumed by the next draw so the
    /// results list stays freely scrollable while a row is selected.
    pub scroll_selected_into_view: bool,
}

impl Default for MainViewState {
    fn default() -> Self {
        Self {
            search_text: String::new(),
            active_category: None,
            rows: Vec::new(),
            selected: None,
            parsed_query: parse_query(""),
            focus_search: true,
            status_override: None,
            scroll_selected_into_view: false,
        }
    }
}

/// Actions produced by the main view, applied by the app after drawing.
#[derive(Debug, Clone)]
pub enum MainAction {
    ActivateRow(usize),
    MoveSelection(isize),
    FocusSearch,
    ClearSearch,
    Quit,
}

impl MainViewState {
    pub fn rebuild(&mut self, db: &CommandDatabase, index: &SearchIndex) {
        let query = parse_query(&self.search_text);
        self.parsed_query = query.clone();
        self.rows.clear();

        if !query.is_empty() {
            let ranked = index.search(&db.commands, &query);
            if ranked.is_empty() {
                self.rows.push(Row::Empty {
                    query: self.search_text.trim().to_string(),
                });
                self.selected = None;
            } else {
                let groups = ranked_groups(&db.commands, &ranked, &db.categories);
                for (name, indices) in groups {
                    self.rows.push(Row::CategoryHeader {
                        name: name.clone(),
                        count: indices.len(),
                    });
                    for idx in indices {
                        self.rows.push(Row::Entry { index: idx });
                    }
                }
                self.selected = self.first_selectable();
            }
        } else if let Some(cat) = &self.active_category {
            let count = count_commands(&db.commands, cat);
            self.rows.push(Row::Back);
            self.rows.push(Row::CategoryHeader {
                name: cat.clone(),
                count,
            });
            for idx in commands_in(&db.commands, cat) {
                self.rows.push(Row::Entry { index: idx });
            }
            self.selected = self.first_entry_row();
            // if no entries, leave selection on back? back is selectable
            if self.selected.is_none() {
                self.selected = self.first_selectable();
            }
        } else {
            for cat in &db.categories {
                let count = count_commands(&db.commands, cat);
                self.rows.push(Row::Category {
                    name: cat.clone(),
                    count,
                });
            }
            self.selected = None;
        }

        // clear transient status on rebuild as SPEC 9.6 says message statuses stay until next rebuild
        self.status_override = None;
        // A rebuilt list should start at its selection instead of keeping the
        // previous list's scroll offset.
        self.scroll_selected_into_view = true;
    }

    fn first_selectable(&self) -> Option<usize> {
        self.rows.iter().position(|r| r.selectable())
    }

    fn first_entry_row(&self) -> Option<usize> {
        self.rows
            .iter()
            .position(|r| matches!(r, Row::Entry { .. }))
    }

    pub fn move_selection(&mut self, delta: isize) {
        let selectable: Vec<usize> = self
            .rows
            .iter()
            .enumerate()
            .filter_map(|(i, r)| r.selectable().then_some(i))
            .collect();
        if selectable.is_empty() {
            self.selected = None;
            return;
        }
        let current_pos = self
            .selected
            .and_then(|s| selectable.iter().position(|i| *i == s));
        let next_pos = match current_pos {
            Some(pos) => {
                let len = selectable.len() as isize;
                let mut n = pos as isize + delta;
                if n < 0 {
                    n = 0;
                }
                if n >= len {
                    n = len - 1;
                }
                n as usize
            }
            None => {
                if delta > 0 {
                    0
                } else {
                    selectable.len() - 1
                }
            }
        };
        self.selected = Some(selectable[next_pos]);
        self.scroll_selected_into_view = true;
    }

    /// True when the list is showing one category's entries.
    pub fn in_category_mode(&self) -> bool {
        self.active_category.is_some() && self.parsed_query.is_empty()
    }

    /// Leaves the open category and returns to the overview. Returns `false`
    /// (leaving the state untouched) when not in Category mode.
    ///
    /// The category that was left stays selected on the overview so `Enter`
    /// reopens it.
    pub fn go_back(&mut self, db: &CommandDatabase, index: &SearchIndex) -> bool {
        if !self.in_category_mode() {
            return false;
        }
        let leaving = self.active_category.take();
        self.rebuild(db, index);
        if let Some(name) = leaving {
            self.select_overview_category(&name);
        }
        true
    }

    /// Selects the overview row for `name` when it exists.
    ///
    /// Returns `false` without changing the selection when the list is not the
    /// overview or the category is no longer in the registry.
    pub fn select_overview_category(&mut self, name: &str) -> bool {
        if self.active_category.is_some() {
            return false;
        }
        let row = self.rows.iter().position(
            |row| matches!(row, Row::Category { name: row_name, .. } if row_name.as_str() == name),
        );
        match row {
            Some(row) => {
                self.selected = Some(row);
                self.scroll_selected_into_view = true;
                true
            }
            None => false,
        }
    }

    pub fn selected_entry_index(&self) -> Option<usize> {
        let sel = self.selected?;
        match self.rows.get(sel) {
            Some(Row::Entry { index }) => Some(*index),
            _ => None,
        }
    }
}

pub fn show(
    ui: &mut egui::Ui,
    db: &CommandDatabase,
    index: &SearchIndex,
    state: &mut MainViewState,
    settings_notice: Option<&str>,
    copied_feedback: bool,
) -> Vec<Action> {
    let mut main_actions: Vec<MainAction> = Vec::new();
    let mut actions: Vec<Action> = Vec::new();

    // keyboard input
    let (up, down, enter, escape, ctrl_f, ctrl_comma) = ui.input(|i| {
        (
            i.key_pressed(Key::ArrowUp),
            i.key_pressed(Key::ArrowDown),
            i.key_pressed(Key::Enter),
            i.key_pressed(Key::Escape),
            i.modifiers.command && i.key_pressed(Key::F),
            i.modifiers.command && i.key_pressed(Key::Comma),
        )
    });

    // Alt+Left (Option+Left on macOS) mirrors the Back row, like a browser.
    // Consume the key only when it is used, so the search field keeps its
    // normal word-jump behavior everywhere else.
    let alt_left = state.in_category_mode()
        && ui.input_mut(|i| i.consume_key(egui::Modifiers::ALT, Key::ArrowLeft));
    if alt_left {
        state.go_back(db, index);
    }

    if ctrl_f {
        main_actions.push(MainAction::FocusSearch);
    }
    if ctrl_comma {
        actions.push(Action::OpenConfigure);
    }
    if up {
        main_actions.push(MainAction::MoveSelection(-1));
    }
    if down {
        main_actions.push(MainAction::MoveSelection(1));
    }
    if escape {
        if !state.search_text.is_empty() {
            main_actions.push(MainAction::ClearSearch);
        } else {
            main_actions.push(MainAction::Quit);
        }
    }
    if enter {
        if let Some(sel) = state.selected {
            main_actions.push(MainAction::ActivateRow(sel));
        }
    }

    // apply main actions that affect state before drawing? We'll collect and apply after, but selection move/clear affects drawing.
    // Better: apply internal actions now to local state copy? Simpler to mutate state via actions after gathering UI actions?
    // We'll handle internal state changes by applying to state directly in a deferred pass here.
    // pre-apply keyboard state changes to have consistent frame
    for ma in &main_actions {
        match ma {
            MainAction::MoveSelection(delta) => state.move_selection(*delta),
            MainAction::FocusSearch => state.focus_search = true,
            MainAction::ClearSearch => {
                state.search_text.clear();
                state.rebuild(db, index);
            }
            MainAction::Quit => actions.push(Action::Quit),
            MainAction::ActivateRow(row) => {
                if let Some(row_data) = state.rows.get(*row).cloned() {
                    match row_data {
                        Row::Category { name, .. } => {
                            state.active_category = Some(name.clone());
                            state.search_text.clear();
                            state.rebuild(db, index);
                            actions.push(Action::CategoryOpened(name));
                        }
                        Row::Back => {
                            state.go_back(db, index);
                        }
                        Row::Entry { index: entry_idx } => {
                            if let Some(cmd) = db.commands.get(entry_idx) {
                                let is_url_empty =
                                    cmd.kind.is_url() && cmd.command.trim().is_empty();
                                if is_url_empty {
                                    actions.push(Action::OpenSelected);
                                } else if cmd.kind.is_process() {
                                    // For process entries, copy all command steps
                                    let command_steps: Vec<String> = cmd
                                        .steps
                                        .iter()
                                        .filter(|s| s.kind == StepKind::Command)
                                        .map(|s| s.text.clone())
                                        .collect();
                                    if !command_steps.is_empty() {
                                        actions.push(Action::CopyCommand(entry_idx));
                                    }
                                } else if !cmd.command.is_empty() {
                                    actions.push(Action::CopyCommand(entry_idx));
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    // status bar
    egui::Panel::bottom("status_bar")
        .frame(theme::bar_frame(ui.style()))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let status = status_text(db, state, settings_notice);
                let status_color = if copied_feedback && state.status_override.is_some() {
                    theme::palette().text_strong
                } else if state.status_override.is_none()
                    && state.search_text.trim().is_empty()
                    && state.parsed_query.is_empty()
                    && state.active_category.is_none()
                    && settings_notice.is_some_and(|n| !n.trim().is_empty())
                {
                    theme::palette().warn_fg
                } else {
                    theme::palette().text_primary
                };
                ui.label(RichText::new(status).color(status_color));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(
                            "Enter Copy   ↑↓ Browse   Alt+← Back   Ctrl+F Search   Esc Close",
                        )
                        .small()
                        .color(theme::palette().text_secondary),
                    );
                });
            });
        });

    // top area
    egui::Panel::top("top_bar")
        .frame(theme::bar_frame(ui.style()))
        .show(ui, |ui| {
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                ui.heading(RichText::new("Quick Help Center").color(theme::palette().text_strong));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Configure").clicked() {
                        actions.push(Action::OpenConfigure);
                    }
                });
            });
            ui.add_space(6.0);
            let response = ui.add(
                egui::TextEdit::singleline(&mut state.search_text)
                    .hint_text("Search titles, tags, commands…  re:regex  tag:name")
                    .desired_width(f32::INFINITY),
            );
            let response = response.on_hover_text(
                "All words must match. Use \"quoted phrases\", re:pattern (or /pattern/i) for regex, and tag:name to filter by tag.",
            );
            if state.focus_search {
                response.request_focus();
                state.focus_search = false;
            }
            if response.changed() {
                state.rebuild(db, index);
            }
            ui.add_space(2.0);
        });

    // main content
    let selected_entry = state
        .selected_entry_index()
        .and_then(|i| db.commands.get(i));

    egui::CentralPanel::default()
        .frame(theme::canvas_frame(ui.style()))
        .show(ui, |ui| {
            let total = ui.available_width();
            let left_width = (total * 0.45).clamp(320.0, 460.0);
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(left_width, ui.available_height()),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        if let Some(action) = draw_results(ui, db, index, state) {
                            actions.push(action);
                        }
                    },
                );
                ui.separator();
                ui.allocate_ui_with_layout(
                    egui::vec2(ui.available_width(), ui.available_height()),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        let detail_actions = detail::show(
                            ui,
                            selected_entry,
                            &state.parsed_query,
                            &state.search_text,
                            copied_feedback,
                        );
                        actions.extend(detail_actions);
                    },
                );
            });
        });

    actions
}

fn draw_results(
    ui: &mut egui::Ui,
    db: &CommandDatabase,
    index: &SearchIndex,
    state: &mut MainViewState,
) -> Option<Action> {
    // Only chase the selection when it actually moved; otherwise the list must
    // stay freely scrollable while a row remains selected.
    let scroll_to_selection = std::mem::take(&mut state.scroll_selected_into_view);
    let mut opened_category = None;
    egui::ScrollArea::vertical()
        .id_salt("results_list")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let mut clicked: Option<usize> = None;
            let mut activate: Option<usize> = None;
            for row_idx in 0..state.rows.len() {
                let row = state.rows[row_idx].clone();
                let is_selected = state.selected == Some(row_idx);
                match row {
                    Row::CategoryHeader { name, count } => {
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(&name)
                                    .strong()
                                    .color(theme::palette().text_strong),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    widgets::count_pill(ui, &format!("{count}"), false);
                                },
                            );
                        });
                        ui.separator();
                    }
                    Row::Category { name, count } => {
                        let count_label =
                            format!("{count} item{}", if count == 1 { "" } else { "s" });
                        let resp = widgets::interactive_row(
                            ui,
                            ui.make_persistent_id(("selectable_row", row_idx)),
                            Margin::symmetric(12, 9),
                            is_selected,
                            is_selected && scroll_to_selection,
                            |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(&name)
                                            .strong()
                                            .color(theme::palette().text_strong),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            widgets::count_pill(ui, &count_label, is_selected);
                                        },
                                    );
                                });
                            },
                        );
                        if resp.clicked() {
                            clicked = Some(row_idx);
                            activate = Some(row_idx);
                        }
                    }
                    Row::Back => {
                        let text_color = if is_selected {
                            theme::palette().text_strong
                        } else {
                            theme::palette().text_secondary
                        };
                        let resp = widgets::interactive_row(
                            ui,
                            ui.make_persistent_id(("selectable_row", row_idx)),
                            Margin::symmetric(12, 9),
                            is_selected,
                            is_selected && scroll_to_selection,
                            |ui| {
                                ui.label(RichText::new("‹ All categories").color(text_color));
                            },
                        );
                        if resp.clicked() {
                            clicked = Some(row_idx);
                            activate = Some(row_idx);
                        }
                    }
                    Row::Entry { index } => {
                        if let Some(cmd) = db.commands.get(index) {
                            let resp = entry_row(
                                ui,
                                row_idx,
                                cmd,
                                is_selected,
                                &state.parsed_query,
                                !state.search_text.trim().is_empty(),
                                is_selected && scroll_to_selection,
                            );
                            if resp.clicked() {
                                clicked = Some(row_idx);
                            }
                            if resp.double_clicked() {
                                clicked = Some(row_idx);
                                activate = Some(row_idx);
                            }
                        }
                    }
                    Row::Empty { query } => {
                        ui.add_space(10.0);
                        theme::card_frame(ui.style()).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                RichText::new(format!("No commands found for '{query}'"))
                                    .strong()
                                    .color(theme::palette().text_strong),
                            );
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new("Press Esc to clear search, or browse categories.")
                                    .color(theme::palette().text_secondary),
                            );
                        });
                    }
                }
            }

            if let Some(row_idx) = clicked {
                state.selected = Some(row_idx);
                state.status_override = None;
            }
            if let Some(row_idx) = activate {
                match state.rows.get(row_idx).cloned() {
                    Some(Row::Category { name, .. }) => {
                        state.active_category = Some(name.clone());
                        state.search_text.clear();
                        state.rebuild(db, index);
                        opened_category = Some(name);
                    }
                    Some(Row::Back) => {
                        state.go_back(db, index);
                    }
                    Some(Row::Entry { .. }) => {
                        // single click selects only; Enter/copy handled by keyboard/action
                    }
                    _ => {}
                }
            }
        });

    opened_category.map(Action::CategoryOpened)
}

fn entry_row(
    ui: &mut egui::Ui,
    row_idx: usize,
    cmd: &quickhelp_core::Command,
    selected: bool,
    query: &Query,
    searching: bool,
    scroll_into_view: bool,
) -> egui::Response {
    let secondary_color = if selected {
        theme::palette().text_selected_secondary
    } else {
        theme::palette().text_secondary
    };
    // For process entries, use the first command step as snippet
    let snippet = if cmd.kind.is_process() {
        widgets::process_snippet(&cmd.steps)
    } else {
        widgets::snippet(&cmd.command)
    };
    widgets::interactive_row(
        ui,
        ui.make_persistent_id(("entry_click", row_idx)),
        Margin::symmetric(12, 9),
        selected,
        scroll_into_view,
        |ui| {
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    let title_color = theme::palette().text_strong;
                    if searching && !query.is_empty() {
                        let job = widgets::highlighted_job(
                            &cmd.title,
                            query,
                            title_color,
                            FontId::proportional(14.0),
                            true,
                        );
                        ui.label(job);
                    } else {
                        ui.label(RichText::new(&cmd.title).strong().color(title_color));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        widgets::kind_badge(ui, cmd.kind);
                    });
                });
                if !snippet.is_empty() {
                    if searching && !query.is_empty() {
                        let job = widgets::highlighted_job(
                            &snippet,
                            query,
                            secondary_color,
                            FontId::monospace(11.5),
                            true,
                        );
                        ui.label(job);
                    } else {
                        ui.label(RichText::new(snippet).monospace().color(secondary_color));
                    }
                }
                if !cmd.description.is_empty() {
                    if searching && !query.is_empty() {
                        let job = widgets::highlighted_job(
                            &cmd.description,
                            query,
                            secondary_color,
                            FontId::proportional(12.0),
                            true,
                        );
                        ui.label(job);
                    } else {
                        ui.label(RichText::new(&cmd.description).color(secondary_color));
                    }
                }
            });
        },
    )
}

fn status_text(
    db: &CommandDatabase,
    state: &MainViewState,
    settings_notice: Option<&str>,
) -> String {
    if let Some(msg) = &state.status_override {
        return msg.clone();
    }
    if !state.search_text.trim().is_empty() || !state.parsed_query.is_empty() {
        let match_count = state
            .rows
            .iter()
            .filter(|r| matches!(r, Row::Entry { .. }))
            .count();
        if match_count == 0 {
            return format!("0 matches for '{}'", state.search_text.trim());
        }
        return format!(
            "{match_count} matching of {} total entries",
            db.commands.len()
        );
    }
    if let Some(cat) = &state.active_category {
        let n = count_commands(&db.commands, cat);
        return format!("{n} entries in {cat}");
    }
    if let Some(notice) = settings_notice {
        if !notice.trim().is_empty() {
            return notice.to_string();
        }
    }
    format!(
        "{} categories · {} entries",
        db.categories.len(),
        db.commands.len()
    )
}

#[cfg(test)]
mod tests {
    use quickhelp_core::Command;

    use super::*;

    fn database(count: usize) -> CommandDatabase {
        let commands = (0..count)
            .map(|i| Command {
                category: "Web".to_string(),
                title: format!("Entry {i}"),
                command: format!("echo {i}"),
                ..Command::default()
            })
            .collect();
        CommandDatabase {
            categories: vec!["Web".to_string()],
            commands,
        }
    }

    #[test]
    fn scrolling_is_only_requested_when_the_selection_changes() {
        let db = database(5);
        let index = SearchIndex::new(&db.commands);
        let mut state = MainViewState::default();

        state.rebuild(&db, &index);
        // A fresh list asks for its selection to be brought into view once.
        assert!(std::mem::take(&mut state.scroll_selected_into_view));
        // A redraw that does not change the selection leaves the list alone.
        assert!(!state.scroll_selected_into_view);

        // Keyboard navigation is what re-requests the scroll.
        state.move_selection(1);
        assert!(state.scroll_selected_into_view);
    }

    #[test]
    fn go_back_returns_from_a_category_to_the_overview() {
        let db = database(3);
        let index = SearchIndex::new(&db.commands);
        let mut state = MainViewState {
            active_category: Some("Web".to_string()),
            ..Default::default()
        };
        state.rebuild(&db, &index);

        assert!(state.in_category_mode());
        assert!(matches!(state.rows.first(), Some(Row::Back)));

        assert!(state.go_back(&db, &index));
        assert!(state.active_category.is_none());
        assert!(!state.in_category_mode());
        assert!(matches!(state.rows.first(), Some(Row::Category { .. })));
        let selected = state.selected.expect("the left category stays selected");
        assert_eq!(
            state.rows.get(selected),
            Some(&Row::Category {
                name: "Web".to_string(),
                count: 3
            })
        );
    }

    #[test]
    fn go_back_selects_the_right_category_among_many() {
        let db = CommandDatabase {
            categories: vec!["Video".to_string(), "Git".to_string(), "Web".to_string()],
            commands: Vec::new(),
        };
        let index = SearchIndex::new(&db.commands);
        let mut state = MainViewState {
            active_category: Some("Git".to_string()),
            ..Default::default()
        };
        state.rebuild(&db, &index);

        assert!(state.go_back(&db, &index));

        let selected = state.selected.expect("the left category stays selected");
        assert_eq!(
            state.rows.get(selected),
            Some(&Row::Category {
                name: "Git".to_string(),
                count: 0
            })
        );
    }

    #[test]
    fn go_back_keeps_no_selection_when_the_category_disappeared() {
        let db = database(3);
        let index = SearchIndex::new(&db.commands);
        let mut state = MainViewState {
            active_category: Some("Removed".to_string()),
            ..Default::default()
        };
        state.rebuild(&db, &index);

        assert!(state.go_back(&db, &index));
        assert!(state.active_category.is_none());
        assert!(state.selected.is_none());
    }

    #[test]
    fn select_overview_category_is_a_no_op_outside_the_overview() {
        let db = database(3);
        let index = SearchIndex::new(&db.commands);
        let mut state = MainViewState {
            active_category: Some("Web".to_string()),
            ..Default::default()
        };
        state.rebuild(&db, &index);

        assert!(!state.select_overview_category("Web"));
    }

    #[test]
    fn go_back_is_a_no_op_outside_category_mode() {
        let db = database(3);
        let index = SearchIndex::new(&db.commands);
        let mut state = MainViewState::default();
        state.rebuild(&db, &index);
        let overview_rows = state.rows.clone();

        // Overview: there is nothing to go back to.
        assert!(!state.go_back(&db, &index));
        assert_eq!(state.rows, overview_rows);

        // Search mode: ignored even when a category is still remembered.
        state.active_category = Some("Web".to_string());
        state.search_text = "Entry".to_string();
        state.rebuild(&db, &index);
        let search_rows = state.rows.clone();

        assert!(!state.in_category_mode());
        assert!(!state.go_back(&db, &index));
        assert_eq!(state.rows, search_rows);
        assert_eq!(state.active_category.as_deref(), Some("Web"));
    }
}
