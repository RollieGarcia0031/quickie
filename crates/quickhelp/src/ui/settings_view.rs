//! Configure controls for choosing and reloading the commands database.

use std::path::PathBuf;

use eframe::egui::{self, RichText};
use quickhelp_core::{CategoryTypeaheadMode, Source, ThemeMode};

use crate::ui::{theme, widgets};

/// The user's choice for a commands-file path transition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathChoice {
    Move,
    Copy,
    StartEmpty,
    UseExisting,
    Overwrite,
}

/// A settings operation requested by the view.
#[derive(Debug)]
pub enum SettingsAction {
    Reload,
    Reveal,
    ResetDefaultOverride,
    SetTheme(ThemeMode),
    SetRememberLastCategory(bool),
    SetPreventWindowManagerTiling(bool),
    SetCategoryTypeaheadMode(CategoryTypeaheadMode),
    ChangePath {
        path: PathBuf,
        choice: PathChoice,
        reset_default: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DialogKind {
    MoveOrCopy,
    ExistingFile,
}

/// Current path information and pending confirmation state for Configure.
#[derive(Debug, Clone)]
pub struct SettingsViewState {
    path: PathBuf,
    default_path: PathBuf,
    source: Source,
    env_override: bool,
    theme: ThemeMode,
    remember_last_category: bool,
    prevent_window_manager_tiling: bool,
    category_typeahead_mode: CategoryTypeaheadMode,
    dialog: Option<(PathBuf, DialogKind, bool)>,
    error: Option<String>,
}

impl SettingsViewState {
    /// Creates a settings page state from the paths resolved at startup.
    pub fn new(
        path: PathBuf,
        default_path: PathBuf,
        source: Source,
        env_override: bool,
        notice: Option<String>,
    ) -> Self {
        Self {
            path,
            default_path,
            source,
            env_override,
            theme: ThemeMode::Dark,
            remember_last_category: false,
            prevent_window_manager_tiling: true,
            category_typeahead_mode: CategoryTypeaheadMode::Filter,
            dialog: None,
            error: notice,
        }
    }

    /// Updates the appearance selection without writing to disk.
    pub fn set_theme(&mut self, theme: ThemeMode) {
        self.theme = theme;
    }

    /// The currently selected appearance.
    #[cfg(test)]
    pub(crate) fn theme(&self) -> ThemeMode {
        self.theme
    }

    /// Updates the cross-launch remembering checkbox without touching disk.
    pub fn set_remember_last_category(&mut self, enabled: bool) {
        self.remember_last_category = enabled;
    }

    /// Whether cross-launch category remembering is currently checked.
    #[cfg(test)]
    pub(crate) fn remember_last_category(&self) -> bool {
        self.remember_last_category
    }

    /// Updates the prevent window manager tiling checkbox without touching disk.
    pub fn set_prevent_window_manager_tiling(&mut self, enabled: bool) {
        self.prevent_window_manager_tiling = enabled;
    }

    /// Whether prevent window manager tiling is currently checked.
    #[cfg(test)]
    #[expect(dead_code)]
    pub(crate) fn prevent_window_manager_tiling(&self) -> bool {
        self.prevent_window_manager_tiling
    }

    /// Updates the category typeahead mode without touching disk.
    pub fn set_category_typeahead_mode(&mut self, mode: CategoryTypeaheadMode) {
        self.category_typeahead_mode = mode;
    }

    /// The current category typeahead mode.
    pub fn category_typeahead_mode(&self) -> CategoryTypeaheadMode {
        self.category_typeahead_mode
    }

    /// Shows an operation error without leaving the Settings page.
    pub fn set_error(&mut self, error: String) {
        self.error = Some(error);
    }

    /// Clears the current operation error.
    pub fn clear_error(&mut self) {
        self.error = None;
    }

    /// Updates path metadata without changing the Configure database contents.
    pub fn update_location(&mut self, path: PathBuf, source: Source) {
        self.path = path;
        self.source = source;
        self.error = None;
        self.dialog = None;
    }

    /// Reopens the explicit existing-file choices after a create-only write race.
    pub fn request_existing_choice(&mut self, path: PathBuf, reset_default: bool) {
        self.error = None;
        self.dialog = Some((path, DialogKind::ExistingFile, reset_default));
    }

    #[cfg(test)]
    pub(crate) fn has_existing_file_choice(&self) -> bool {
        matches!(self.dialog.as_ref(), Some((_, DialogKind::ExistingFile, _)))
    }

    #[cfg(test)]
    pub(crate) fn source(&self) -> Source {
        self.source
    }
}

/// Draws the Settings page and returns requested application operations.
pub fn show(ui: &mut egui::Ui, state: &mut SettingsViewState) -> Vec<SettingsAction> {
    let mut actions = Vec::new();
    egui::ScrollArea::vertical()
        .id_salt("settings_page_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            show_sections(ui, state, &mut actions);
        });
    draw_dialog(ui, state, &mut actions);
    actions
}

fn show_sections(
    ui: &mut egui::Ui,
    state: &mut SettingsViewState,
    actions: &mut Vec<SettingsAction>,
) {
    ui.heading(RichText::new("Database Location").color(theme::palette().text_strong));
    ui.add_space(8.0);

    theme::card_frame(ui.style()).show(ui, |ui| {
        ui.set_width(ui.available_width());
        egui::Grid::new("settings_path_details")
            .num_columns(2)
            .spacing([14.0, 8.0])
            .show(ui, |ui| {
                ui.label(
                    RichText::new("Current file")
                        .strong()
                        .color(theme::palette().text_strong),
                );
                ui.add(
                    egui::Label::new(
                        RichText::new(state.path.display().to_string())
                            .color(theme::palette().text_primary),
                    )
                    .wrap(),
                );
                ui.end_row();

                ui.label(
                    RichText::new("Source")
                        .strong()
                        .color(theme::palette().text_strong),
                );
                ui.label(RichText::new(state.source.label()).color(theme::palette().text_primary));
                ui.end_row();

                ui.label(
                    RichText::new("File status")
                        .strong()
                        .color(theme::palette().text_strong),
                );
                let (status_text, status_color) = if state.path.is_file() {
                    ("File exists", theme::palette().badge_cli_text)
                } else {
                    ("File does not exist", theme::palette().warn_fg)
                };
                ui.label(RichText::new(status_text).color(status_color));
                ui.end_row();
            });
    });

    ui.add_space(12.0);
    if state.env_override {
        ui.label(
            egui::RichText::new(
                "QUICK_HELP_DATA is set. The database location is controlled by the environment and cannot be changed here.",
            )
            .weak(),
        );
    }
    if let Some(error) = &state.error {
        ui.add_space(8.0);
        ui.colored_label(ui.visuals().warn_fg_color, error);
    }

    ui.add_space(8.0);
    ui.add_enabled_ui(!state.env_override, |ui| {
        ui.horizontal_wrapped(|ui| {
            if ui.button("Choose location…").clicked() {
                let mut dialog = rfd::FileDialog::new()
                    .add_filter("JSON", &["json"])
                    .set_title("Choose commands.json location")
                    .set_file_name("commands.json");
                if let Some(parent) = state.path.parent() {
                    dialog = dialog.set_directory(parent);
                }
                if let Some(path) = dialog.save_file() {
                    select_path(state, path, false, actions);
                }
            }
            if ui.button("Reveal in file manager").clicked() {
                actions.push(SettingsAction::Reveal);
            }
            if ui.button("Reset to default").clicked() {
                select_path(state, state.default_path.clone(), true, actions);
            }
            if ui.button("Reload from disk").clicked() {
                state.clear_error();
                actions.push(SettingsAction::Reload);
            }
        });
    });

    ui.add_space(12.0);
    ui.heading(RichText::new("Appearance").color(theme::palette().text_strong));
    ui.add_space(6.0);
    theme::card_frame(ui.style()).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let mut selected = state.theme;
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Theme")
                    .strong()
                    .color(theme::palette().text_strong),
            );
            ui.radio_value(&mut selected, ThemeMode::Dark, "Dark");
            ui.radio_value(&mut selected, ThemeMode::Light, "Light");
        });
        if selected != state.theme {
            state.theme = selected;
            actions.push(SettingsAction::SetTheme(selected));
        }
    });

    ui.add_space(12.0);
    ui.heading(RichText::new("Startup").color(theme::palette().text_strong));
    ui.add_space(8.0);
    theme::card_frame(ui.style()).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let mut remember = state.remember_last_category;
        if ui
            .checkbox(
                &mut remember,
                "Remember the last viewed category between launches",
            )
            .changed()
        {
            state.remember_last_category = remember;
            actions.push(SettingsAction::SetRememberLastCategory(remember));
        }
        ui.add_space(4.0);
        ui.label(
            RichText::new(
                "Within a session, going back from a category always keeps it selected. \
                 Turn this on to select that category when Quick Help starts again.",
            )
            .small()
            .color(theme::palette().text_secondary),
        );
    });

    ui.add_space(12.0);
    ui.heading(RichText::new("Configure Screen").color(theme::palette().text_strong));
    ui.add_space(8.0);
    theme::card_frame(ui.style()).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(
            RichText::new("Category list type-ahead behavior")
                .strong()
                .color(theme::palette().text_strong),
        );
        ui.add_space(4.0);
        ui.label(
            RichText::new("When typing in the category list on the Configure screen:")
                .small()
                .color(theme::palette().text_secondary),
        );
        ui.add_space(8.0);
        let mut mode = state.category_typeahead_mode;
        ui.radio_value(
            &mut mode,
            CategoryTypeaheadMode::Filter,
            "Filter matching categories (default)",
        );
        ui.radio_value(&mut mode, CategoryTypeaheadMode::Off, "Do nothing");
        ui.radio_value(
            &mut mode,
            CategoryTypeaheadMode::Highlight,
            "Highlight best match, show all",
        );
        if mode != state.category_typeahead_mode {
            state.category_typeahead_mode = mode;
            actions.push(SettingsAction::SetCategoryTypeaheadMode(mode));
        }
        ui.add_space(4.0);
        ui.label(
            RichText::new(
                "Matching checks prefixes and text anywhere in the name, then allows close typos. \
                 Press Esc, arrows, or wait 800ms to clear the typed pattern.",
            )
            .small()
            .color(theme::palette().text_secondary),
        );
    });

    ui.add_space(12.0);
    ui.heading(RichText::new("Window Behavior").color(theme::palette().text_strong));
    ui.add_space(8.0);
    theme::card_frame(ui.style()).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let mut prevent_tiling = state.prevent_window_manager_tiling;
        if ui
            .checkbox(
                &mut prevent_tiling,
                "Prevent window manager from tiling/resizing this window",
            )
            .changed()
        {
            state.prevent_window_manager_tiling = prevent_tiling;
            actions.push(SettingsAction::SetPreventWindowManagerTiling(
                prevent_tiling,
            ));
        }
        ui.add_space(4.0);
        ui.label(
            RichText::new(
                "When enabled (default), the window is not resizable and tells X11 window managers \
                 (like cortile, i3, sway) to treat it as a dialog — preventing automatic tiling. \
                 Requires restart to take effect.",
            )
            .small()
            .color(theme::palette().text_secondary),
        );
    });
}

fn select_path(
    state: &mut SettingsViewState,
    path: PathBuf,
    reset_default: bool,
    actions: &mut Vec<SettingsAction>,
) {
    if path == state.path {
        if reset_default && state.source == Source::Settings {
            actions.push(SettingsAction::ResetDefaultOverride);
        }
        return;
    }

    if path.exists() {
        state.dialog = Some((path, DialogKind::ExistingFile, reset_default));
    } else {
        state.dialog = Some((path, DialogKind::MoveOrCopy, reset_default));
    }
}

#[allow(deprecated)]
fn draw_dialog(
    ui: &mut egui::Ui,
    state: &mut SettingsViewState,
    actions: &mut Vec<SettingsAction>,
) {
    let Some((path, kind, reset_default)) = state.dialog.clone() else {
        return;
    };
    let mut choice = None;
    let mut cancel = false;
    let id = match kind {
        DialogKind::MoveOrCopy => "settings_move_copy",
        DialogKind::ExistingFile => "settings_existing_file",
    };
    let response = egui::Modal::new(egui::Id::new(id)).show(ui.ctx(), |ui| match kind {
        DialogKind::MoveOrCopy => {
            ui.heading("Move your commands file?");
            ui.label(format!(
                "Choose how to use the new location:\n{}",
                path.display()
            ));
            ui.horizontal(|ui| {
                if widgets::accent_button(ui, true, "Move").clicked() {
                    choice = Some(PathChoice::Move);
                }
                if ui.button("Copy").clicked() {
                    choice = Some(PathChoice::Copy);
                }
                if ui.button("Use new location (start empty)").clicked() {
                    choice = Some(PathChoice::StartEmpty);
                }
                if ui.button("Cancel").clicked() {
                    cancel = true;
                }
            });
            if choice.is_none() && !cancel && ui.input(|input| input.key_pressed(egui::Key::Enter))
            {
                choice = Some(PathChoice::Move);
            }
        }
        DialogKind::ExistingFile => {
            ui.heading("That file already exists");
            ui.label(format!("{}", path.display()));
            ui.horizontal(|ui| {
                if widgets::accent_button(ui, true, "Use that file").clicked() {
                    choice = Some(PathChoice::UseExisting);
                }
                if widgets::danger_button(ui, true, "Overwrite it with the current data").clicked()
                {
                    choice = Some(PathChoice::Overwrite);
                }
                if ui.button("Cancel").clicked() {
                    cancel = true;
                }
            });
            if choice.is_none() && !cancel && ui.input(|input| input.key_pressed(egui::Key::Enter))
            {
                choice = Some(PathChoice::UseExisting);
            }
        }
    });

    if response.should_close() || cancel {
        state.dialog = None;
    } else if let Some(choice) = choice {
        state.dialog = None;
        actions.push(SettingsAction::ChangePath {
            path,
            choice,
            reset_default,
        });
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    struct ScratchDir(PathBuf);

    impl ScratchDir {
        fn new() -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let path = std::env::temp_dir().join(format!(
                "quickhelp-settings-view-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            std::fs::create_dir_all(&path).expect("scratch directory");
            Self(path)
        }

        fn path(&self, name: &str) -> PathBuf {
            self.0.join(name)
        }
    }

    impl Drop for ScratchDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn category_typeahead_defaults_to_filter() {
        let state = SettingsViewState::new(
            PathBuf::from("current.json"),
            PathBuf::from("default.json"),
            Source::Default,
            false,
            None,
        );

        assert_eq!(
            state.category_typeahead_mode(),
            CategoryTypeaheadMode::Filter
        );
    }

    #[test]
    fn theme_defaults_to_dark_and_can_be_updated() {
        let mut state = SettingsViewState::new(
            PathBuf::from("current.json"),
            PathBuf::from("default.json"),
            Source::Default,
            false,
            None,
        );

        assert_eq!(state.theme(), ThemeMode::Dark);
        state.set_theme(ThemeMode::Light);
        assert_eq!(state.theme(), ThemeMode::Light);
        state.set_theme(ThemeMode::Dark);
        assert_eq!(state.theme(), ThemeMode::Dark);
    }

    #[test]
    fn remember_flag_defaults_off_and_can_be_updated() {
        let mut state = SettingsViewState::new(
            PathBuf::from("current.json"),
            PathBuf::from("default.json"),
            Source::Default,
            false,
            None,
        );

        assert!(!state.remember_last_category());
        state.set_remember_last_category(true);
        assert!(state.remember_last_category());
        state.set_remember_last_category(false);
        assert!(!state.remember_last_category());
    }

    #[test]
    fn existing_source_and_missing_target_requires_move_copy_choice() {
        let dir = ScratchDir::new();
        let current = dir.path("current.json");
        std::fs::write(&current, "{}").unwrap();
        let mut state = SettingsViewState::new(
            current,
            dir.path("default.json"),
            Source::Settings,
            false,
            None,
        );
        let mut actions = Vec::new();

        select_path(&mut state, dir.path("new.json"), false, &mut actions);

        assert!(matches!(
            state.dialog,
            Some((_, DialogKind::MoveOrCopy, false))
        ));
        assert!(actions.is_empty());
    }

    #[test]
    fn existing_target_requires_explicit_use_or_overwrite_choice() {
        let dir = ScratchDir::new();
        let target = dir.path("target.json");
        std::fs::write(&target, "{}").unwrap();
        let mut state = SettingsViewState::new(
            dir.path("current.json"),
            dir.path("default.json"),
            Source::Default,
            false,
            None,
        );
        let mut actions = Vec::new();

        select_path(&mut state, target, false, &mut actions);

        assert!(matches!(
            state.dialog,
            Some((_, DialogKind::ExistingFile, false))
        ));
        assert!(actions.is_empty());
    }

    #[test]
    fn missing_source_and_target_still_requires_an_explicit_choice() {
        let dir = ScratchDir::new();
        let mut state = SettingsViewState::new(
            dir.path("current.json"),
            dir.path("default.json"),
            Source::Default,
            false,
            None,
        );
        let target = dir.path("new.json");
        let mut actions = Vec::new();

        select_path(&mut state, target.clone(), false, &mut actions);

        assert!(matches!(
            state.dialog,
            Some((path, DialogKind::MoveOrCopy, false)) if path == target
        ));
        assert!(actions.is_empty());
    }

    #[test]
    fn resetting_an_equal_settings_path_requests_only_a_metadata_reset() {
        let dir = ScratchDir::new();
        let path = dir.path("commands.json");
        std::fs::write(&path, "current data").unwrap();
        let mut state =
            SettingsViewState::new(path.clone(), path.clone(), Source::Settings, false, None);
        let mut actions = Vec::new();

        select_path(&mut state, path, true, &mut actions);

        assert!(state.dialog.is_none());
        assert!(matches!(
            actions.as_slice(),
            [SettingsAction::ResetDefaultOverride]
        ));
    }
}
