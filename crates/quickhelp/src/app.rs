//! Application state and action dispatch.

use std::path::{Path, PathBuf};
use std::time::Instant;

use eframe::egui;
use quickhelp_core::{
    CategoryTypeaheadMode, CommandDatabase, CommandStore, SearchIndex, Settings, SettingsLoad,
    Source, ThemeMode,
};

use crate::ui::{config_view, error_view, main_view, settings_view};

/// Actions emitted by UI code and applied after drawing.
#[derive(Debug)]
pub enum Action {
    RetryLoad,
    ChooseAnotherFile,
    OpenDataFolder,
    Quit,
    AdoptionUseExisting(PathBuf),
    AdoptionStartFresh,
    CopyCommand(usize),
    CopyCommandStep(String),
    CopySelected,
    OpenSelected,
    CategoryOpened(String),
    OpenConfigure,
    SaveConfig,
    SettingsReload,
    SettingsReveal,
    SettingsResetDefaultOverride,
    SettingsTheme(ThemeMode),
    SettingsRememberLastCategory(bool),
    SettingsPreventWindowManagerTiling(bool),
    SettingsCategoryTypeaheadMode(CategoryTypeaheadMode),
    SettingsChangePath {
        path: PathBuf,
        choice: settings_view::PathChoice,
        reset_default: bool,
        database: CommandDatabase,
    },
}

/// Filesystem paths resolved before creating the application window.
pub struct AppPaths {
    pub settings: PathBuf,
    pub default_data: PathBuf,
    pub data: PathBuf,
}

/// Builds a fresh overview without restoring the remembered category.
/// Used after Configure saves/closes so the overview starts unselected.
fn fresh_overview_state(
    db: &CommandDatabase,
    index: &SearchIndex,
    status: Option<String>,
) -> main_view::MainViewState {
    let mut state = main_view::MainViewState::default();
    state.rebuild(db, index);
    state.status_override = status;
    state
}

/// Builds a fresh overview, restoring the remembered category when enabled.
/// Used on launch and when the database is reloaded externally.
fn fresh_main_state(
    db: &CommandDatabase,
    index: &SearchIndex,
    settings: &Settings,
    status: Option<String>,
) -> main_view::MainViewState {
    let mut state = main_view::MainViewState::default();
    state.rebuild(db, index);
    if settings.remember_last_category {
        if let Some(name) = settings.last_category.as_deref() {
            if let Some(actual) = db
                .categories
                .iter()
                .find(|category| category.eq_ignore_ascii_case(name))
            {
                state.select_overview_category(actual);
            }
        }
    }
    state.status_override = status;
    state
}

/// Startup/load mode.
enum Mode {
    Adoption {
        legacy_path: PathBuf,
        default_path: PathBuf,
    },
    Main(Box<main_view::MainViewState>),
    Config(Box<config_view::ConfigState>),
    Error {
        message: String,
    },
}

/// Shared application state.
pub struct App {
    settings_path: PathBuf,
    settings: Settings,
    settings_notice: Option<String>,
    default_data_path: PathBuf,
    data_path: PathBuf,
    data_source: Source,
    env_data_override: bool,
    store: CommandStore,
    db: CommandDatabase,
    search_index: SearchIndex,
    mode: Mode,
    copied_at: Option<Instant>,
    copied_text: Option<String>,
    pending_actions: Vec<Action>,
    /// Pending last_category that hasn't been persisted yet.
    /// Used to track retry state when settings save fails.
    pending_last_category: Option<String>,
}

impl App {
    pub fn new(
        paths: AppPaths,
        settings_load: SettingsLoad,
        data_source: Source,
        env_data_override: bool,
        adoption_legacy: Option<PathBuf>,
    ) -> Self {
        let AppPaths {
            settings: settings_path,
            default_data: default_data_path,
            data: data_path,
        } = paths;
        let store = CommandStore::new(&data_path);
        let mut app = Self {
            settings_path,
            settings: settings_load.settings,
            settings_notice: settings_load.notice,
            default_data_path,
            data_path: data_path.clone(),
            data_source,
            env_data_override,
            store,
            db: CommandDatabase::empty(),
            search_index: SearchIndex::new(&[]),
            mode: Mode::Main(Box::default()),
            copied_at: None,
            copied_text: None,
            pending_actions: Vec::new(),
            pending_last_category: None,
        };

        if let Some(legacy_path) = adoption_legacy {
            app.mode = Mode::Adoption {
                legacy_path,
                default_path: data_path,
            };
        } else {
            app.load_database();
        }

        app
    }

    fn load_database(&mut self) {
        self.store = CommandStore::new(&self.data_path);
        match self.store.load_or_create() {
            Ok(db) => {
                self.search_index = SearchIndex::new(&db.commands);
                self.db = db;
                self.mode = Mode::Main(Box::new(fresh_main_state(
                    &self.db,
                    &self.search_index,
                    &self.settings,
                    None,
                )));
            }
            Err(err) => {
                self.mode = Mode::Error {
                    message: err.to_string(),
                };
            }
        }
    }

    fn apply_action(&mut self, action: Action, ctx: &egui::Context) {
        match action {
            Action::Quit => {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Action::RetryLoad => {
                // If a previous path change failed to persist settings, retry saving
                // the selected path before loading it instead of falling back.
                if !self.env_data_override
                    && matches!(self.data_source, Source::Settings)
                    && self.settings.commands_path.as_deref()
                        != Some(&self.data_path.to_string_lossy())
                {
                    self.settings.commands_path =
                        Some(self.data_path.to_string_lossy().into_owned());
                }
                if !self.env_data_override && matches!(self.data_source, Source::Settings) {
                    if let Err(err) = self.settings.save(&self.settings_path) {
                        self.mode = Mode::Error {
                            message: err.to_string(),
                        };
                        return;
                    }
                }
                self.load_database();
            }
            Action::OpenDataFolder => {
                if let Some(parent) = self.data_path.parent() {
                    let _ = open::that(parent);
                }
            }
            Action::ChooseAnotherFile => {
                if self.env_data_override {
                    return;
                }
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("JSON", &["json"])
                    .set_title("Choose commands file")
                    .pick_file()
                {
                    self.settings.commands_path = Some(path.to_string_lossy().into_owned());
                    self.data_path = path;
                    self.data_source = Source::Settings;
                    if let Err(err) = self.settings.save(&self.settings_path) {
                        self.mode = Mode::Error {
                            message: err.to_string(),
                        };
                        return;
                    }
                    self.load_database();
                }
            }
            Action::AdoptionUseExisting(path) => {
                self.settings.commands_path = Some(path.to_string_lossy().into_owned());
                if let Err(err) = self.settings.save(&self.settings_path) {
                    self.mode = Mode::Error {
                        message: err.to_string(),
                    };
                    return;
                }
                self.data_path = path;
                self.data_source = Source::Settings;
                self.load_database();
            }
            Action::CopyCommand(index) => {
                self.copy_command(index, ctx);
            }
            Action::CopyCommandStep(text) => {
                self.copy_text(text, ctx);
            }
            Action::CopySelected => {
                if let Mode::Main(state) = &self.mode {
                    if let Some(index) = state.selected_entry_index() {
                        self.copy_command(index, ctx);
                    }
                }
            }
            Action::OpenSelected => {
                if let Mode::Main(state) = &self.mode {
                    if let Some(index) = state.selected_entry_index() {
                        self.open_command(index);
                    }
                }
            }
            Action::CategoryOpened(name) => {
                self.remember_opened_category(name);
            }
            Action::OpenConfigure => {
                let mut settings = settings_view::SettingsViewState::new(
                    self.data_path.clone(),
                    self.default_data_path.clone(),
                    self.data_source,
                    self.env_data_override,
                    self.settings_notice.clone(),
                );
                settings.set_theme(self.settings.theme);
                settings.set_remember_last_category(self.settings.remember_last_category);
                settings.set_category_typeahead_mode(self.settings.category_typeahead_mode);
                self.mode = Mode::Config(Box::new(config_view::ConfigState::with_settings(
                    self.db.clone(),
                    settings,
                )));
            }
            Action::SaveConfig => {
                self.save_config();
            }
            Action::SettingsReload => self.reload_settings_data(),
            Action::SettingsResetDefaultOverride => self.reset_default_override(),
            Action::SettingsTheme(theme) => {
                self.set_theme(theme);
            }
            Action::SettingsRememberLastCategory(enabled) => {
                self.set_remember_last_category(enabled);
            }
            Action::SettingsPreventWindowManagerTiling(enabled) => {
                self.set_prevent_window_manager_tiling(enabled);
            }
            Action::SettingsCategoryTypeaheadMode(mode) => {
                self.set_category_typeahead_mode(mode);
            }
            Action::SettingsReveal => {
                if let Some(parent) = self.data_path.parent() {
                    let _ = open::that_detached(parent);
                }
            }
            Action::SettingsChangePath {
                path,
                choice,
                reset_default,
                database,
            } => self.change_settings_path(path, choice, reset_default, &database),
            Action::AdoptionStartFresh => {
                self.data_path = self.default_data_path();
                self.data_source = Source::Default;
                // Persist settings so the one-time adoption dialog does not recur.
                if let Err(err) = self.settings.save(&self.settings_path) {
                    self.mode = Mode::Error {
                        message: err.to_string(),
                    };
                    return;
                }
                self.store = CommandStore::new(&self.data_path);
                match self.store.load_or_create() {
                    Ok(db) => {
                        self.search_index = SearchIndex::new(&db.commands);
                        self.db = db;
                        self.mode = Mode::Main(Box::new(fresh_main_state(
                            &self.db,
                            &self.search_index,
                            &self.settings,
                            None,
                        )));
                    }
                    Err(err) => {
                        self.mode = Mode::Error {
                            message: err.to_string(),
                        };
                    }
                }
            }
        }
    }

    fn default_data_path(&self) -> PathBuf {
        // When adoption chooses "start fresh", we use the resolved default path
        // that was passed in; data_path during adoption is that default.
        match &self.mode {
            Mode::Adoption { default_path, .. } => default_path.clone(),
            _ => self.data_path.clone(),
        }
    }

    fn copy_command(&mut self, index: usize, ctx: &egui::Context) {
        let Some(cmd) = self.db.commands.get(index) else {
            return;
        };
        if cmd.kind.is_process() {
            // For process entries, copy all command steps joined by newlines
            let command_steps: Vec<String> = cmd
                .steps
                .iter()
                .filter(|s| s.kind == quickhelp_core::StepKind::Command)
                .map(|s| s.text.clone())
                .collect();
            let text = command_steps.join("\n");
            if text.is_empty() {
                return;
            }
            self.copy_text(text, ctx);
        } else {
            if cmd.command.is_empty() {
                return;
            }
            let text = cmd.command.clone();
            self.copy_text(text, ctx);
        }
    }

    fn copy_text(&mut self, text: String, ctx: &egui::Context) {
        let arboard_result = crate::clipboard::set_text(&text);
        // Always keep egui's window-backed clipboard path as a fallback.
        ctx.copy_text(text.clone());
        self.copied_text = Some(text);
        self.copied_at = Some(Instant::now());
        if let Mode::Main(state) = &mut self.mode {
            state.status_override = Some(match arboard_result {
                Ok(()) => "Copied to clipboard".to_string(),
                Err(_) => "Copied to clipboard".to_string(),
            });
        }
    }

    fn open_command(&mut self, index: usize) {
        let Some(cmd) = self.db.commands.get(index) else {
            return;
        };
        if cmd.command.trim().is_empty() {
            if let Mode::Main(state) = &mut self.mode {
                state.status_override = Some("Unsupported link: empty".to_string());
            }
            return;
        }
        let target = match crate::links::normalize(&cmd.command) {
            Ok(target) => target,
            Err(scheme_or_reason) => {
                if let Mode::Main(state) = &mut self.mode {
                    if scheme_or_reason == "empty" {
                        state.status_override = Some("Unsupported link: empty".to_string());
                    } else {
                        state.status_override =
                            Some(format!("Unsupported link: {scheme_or_reason}"));
                    }
                }
                return;
            }
        };
        match open::that_detached(&target) {
            Ok(()) => {}
            Err(err) => {
                if let Mode::Main(state) = &mut self.mode {
                    state.status_override = Some(format!("Could not open link: {err}"));
                }
            }
        }
    }

    fn save_config(&mut self) {
        let Mode::Config(state) = &mut self.mode else {
            return;
        };
        state.commit_editor();
        let mut db = state.db.clone();
        db.normalize();
        match self.store.save(&db) {
            Ok(()) => {
                self.search_index = SearchIndex::new(&db.commands);
                self.db = db;
                self.clear_stale_last_category();
                self.mode = Mode::Main(Box::new(fresh_overview_state(
                    &self.db,
                    &self.search_index,
                    Some("Saved changes".to_string()),
                )));
            }
            Err(err) => {
                state.set_save_error(err.to_string());
            }
        }
    }

    fn reload_settings_data(&mut self) {
        match self.store.load_or_create() {
            Ok(database) => {
                self.search_index = SearchIndex::new(&database.commands);
                self.db = database.clone();
                if let Mode::Config(state) = &mut self.mode {
                    state.replace_database(database);
                }
            }
            Err(error) => self.set_settings_error(error.to_string()),
        }
    }

    fn reset_default_override(&mut self) {
        if self.env_data_override || self.data_path != self.default_data_path {
            return;
        }

        let mut next_settings = self.settings.clone();
        next_settings.commands_path = None;
        if let Err(error) = next_settings.save(&self.settings_path) {
            self.set_settings_error(error.to_string());
            return;
        }

        self.settings = next_settings;
        self.settings_notice = None;
        self.data_source = Source::Default;
        let path = self.data_path.clone();
        if let Mode::Config(state) = &mut self.mode {
            state.update_settings_location(path, Source::Default);
        }
    }

    fn change_settings_path(
        &mut self,
        path: PathBuf,
        choice: settings_view::PathChoice,
        reset_default: bool,
        database: &CommandDatabase,
    ) {
        if self.env_data_override {
            return;
        }

        let old_path = self.data_path.clone();
        let next_store = CommandStore::new(&path);
        let next_database = match choice {
            settings_view::PathChoice::UseExisting => next_store.load(),
            settings_view::PathChoice::StartEmpty => next_store.load_or_create(),
            settings_view::PathChoice::Move | settings_view::PathChoice::Copy => next_store
                .save_new(database)
                .and_then(|()| next_store.load()),
            settings_view::PathChoice::Overwrite => {
                next_store.save(database).and_then(|()| next_store.load())
            }
        };
        let next_database = match next_database {
            Ok(database) => database,
            Err(error) => {
                if matches!(
                    &error,
                    quickhelp_core::StorageError::Write { source, .. }
                        if source.kind() == std::io::ErrorKind::AlreadyExists
                ) {
                    if let Mode::Config(state) = &mut self.mode {
                        state.request_settings_existing_choice(path, reset_default);
                    }
                    return;
                }
                self.set_settings_error(error.to_string());
                return;
            }
        };

        let use_default = reset_default && path == self.default_data_path;
        let mut next_settings = self.settings.clone();
        next_settings.commands_path = if use_default {
            None
        } else {
            Some(path.to_string_lossy().into_owned())
        };
        if let Err(error) = next_settings.save(&self.settings_path) {
            self.set_settings_error(error.to_string());
            return;
        }

        let mut move_notice = None;
        if choice == settings_view::PathChoice::Move && old_path != path && old_path.is_file() {
            if let Err(error) = std::fs::remove_file(&old_path) {
                move_notice = Some(format!(
                    "Location changed, but the old file could not be removed: {error}"
                ));
            }
        }

        self.settings = next_settings;
        self.settings_notice = None;
        self.data_path = path;
        self.data_source = if use_default {
            Source::Default
        } else {
            Source::Settings
        };
        self.store = next_store;
        self.db = next_database;
        self.search_index = SearchIndex::new(&self.db.commands);
        let status = move_notice.or_else(|| Some("Database location updated".to_string()));
        self.mode = Mode::Main(Box::new(fresh_main_state(
            &self.db,
            &self.search_index,
            &self.settings,
            status,
        )));
    }

    fn set_settings_error(&mut self, message: String) {
        if let Mode::Config(state) = &mut self.mode {
            state.set_settings_error(message);
        }
    }

    /// Stores the category the user just opened, when cross-launch remembering
    /// is enabled. The write is skipped only when the category is already
    /// persisted. Failed writes remain retryable via pending_last_category.
    fn remember_opened_category(&mut self, name: String) {
        if !self.settings.remember_last_category {
            return;
        }
        // Only skip if the category is already confirmed persisted (no pending).
        if self.pending_last_category.is_none()
            && self.settings.last_category.as_deref() == Some(name.as_str())
        {
            return;
        }
        let mut next = self.settings.clone();
        next.last_category = Some(name.clone());
        match next.save(&self.settings_path) {
            Ok(()) => {
                self.settings = next;
                self.pending_last_category = None;
                self.settings_notice = None;
            }
            Err(err) => {
                self.pending_last_category = Some(name);
                self.settings_notice = Some(err.to_string());
            }
        }
    }

    /// Persists the selected appearance and applies it on the next frame.
    /// A failed write leaves the previous theme active and reports the error.
    fn set_theme(&mut self, theme: ThemeMode) {
        if self.settings.theme == theme {
            return;
        }
        let mut next = self.settings.clone();
        next.theme = theme;
        match next.save(&self.settings_path) {
            Ok(()) => {
                self.settings = next;
                self.settings_notice = None;
            }
            Err(err) => {
                self.set_settings_error(err.to_string());
                if let Mode::Config(state) = &mut self.mode {
                    state.set_settings_theme(self.settings.theme);
                }
            }
        }
    }

    /// Enables or disables cross-launch category remembering. Disabling also
    /// forgets the stored category.
    fn set_remember_last_category(&mut self, enabled: bool) {
        if self.settings.remember_last_category == enabled
            && (enabled || self.settings.last_category.is_none())
        {
            return;
        }
        let mut next = self.settings.clone();
        next.remember_last_category = enabled;
        if !enabled {
            next.last_category = None;
        }
        match next.save(&self.settings_path) {
            Ok(()) => {
                self.settings = next;
                self.settings_notice = None;
            }
            Err(err) => {
                self.set_settings_error(err.to_string());
                if let Mode::Config(state) = &mut self.mode {
                    state.set_settings_remember(self.settings.remember_last_category);
                }
            }
        }
    }

    /// Enables or disables preventing window manager tiling. The change is
    /// persisted immediately and takes effect on next launch (window creation
    /// uses the setting from settings.json).
    fn set_prevent_window_manager_tiling(&mut self, enabled: bool) {
        if self.settings.prevent_window_manager_tiling == enabled {
            return;
        }
        let mut next = self.settings.clone();
        next.prevent_window_manager_tiling = enabled;
        match next.save(&self.settings_path) {
            Ok(()) => {
                self.settings = next;
                self.settings_notice = None;
            }
            Err(err) => {
                self.set_settings_error(err.to_string());
                if let Mode::Config(state) = &mut self.mode {
                    state.set_settings_prevent_window_manager_tiling(
                        self.settings.prevent_window_manager_tiling,
                    );
                }
            }
        }
    }

    /// Sets the category typeahead mode for the Configure screen. The change is
    /// persisted immediately.
    fn set_category_typeahead_mode(&mut self, mode: CategoryTypeaheadMode) {
        if self.settings.category_typeahead_mode == mode {
            return;
        }
        let mut next = self.settings.clone();
        next.category_typeahead_mode = mode;
        match next.save(&self.settings_path) {
            Ok(()) => {
                self.settings = next;
                self.settings_notice = None;
            }
            Err(err) => {
                self.set_settings_error(err.to_string());
                if let Mode::Config(state) = &mut self.mode {
                    state.set_settings_category_typeahead_mode(
                        self.settings.category_typeahead_mode,
                    );
                }
            }
        }
    }

    /// Drops a remembered category that no longer exists after Configure saved.
    /// Checks both pending and persisted categories independently.
    /// On failure, the stale category remains tracked for retry.
    fn clear_stale_last_category(&mut self) {
        if !self.settings.remember_last_category {
            return;
        }
        let mut stale_name = None;

        // Check pending category independently
        if let Some(pending) = self.pending_last_category.as_deref() {
            if !self
                .db
                .categories
                .iter()
                .any(|category| category.eq_ignore_ascii_case(pending))
            {
                stale_name = Some(pending.to_string());
            }
        }

        // Check persisted category independently (even if pending exists)
        if stale_name.is_none() {
            if let Some(persisted) = self.settings.last_category.as_deref() {
                if !self
                    .db
                    .categories
                    .iter()
                    .any(|category| category.eq_ignore_ascii_case(persisted))
                {
                    stale_name = Some(persisted.to_string());
                }
            }
        }

        let Some(name) = stale_name else {
            return;
        };
        let mut next = self.settings.clone();
        next.last_category = None;
        match next.save(&self.settings_path) {
            Ok(()) => {
                self.settings = next;
                self.pending_last_category = None;
                self.settings_notice = None;
            }
            Err(err) => {
                self.pending_last_category = Some(name);
                self.settings_notice = Some(err.to_string());
            }
        }
    }

    fn show_adoption(&mut self, ui: &mut egui::Ui, legacy_path: &Path) {
        let mut use_existing = false;
        let mut start_fresh = false;
        egui::CentralPanel::default()
            .frame(crate::ui::theme::canvas_frame(ui.style()))
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(70.0);
                    ui.set_max_width(620.0);
                    crate::ui::theme::card_frame(ui.style()).show(ui, |ui| {
                        ui.heading(
                            egui::RichText::new("Existing commands file found")
                                .color(crate::ui::theme::palette().text_strong),
                        );
                        ui.add_space(10.0);
                        ui.label(
                            egui::RichText::new(format!(
                                "A commands.json file was found at:\n{}",
                                legacy_path.display()
                            ))
                            .color(crate::ui::theme::palette().text_primary),
                        );
                        ui.add_space(18.0);
                        ui.horizontal(|ui| {
                            if crate::ui::widgets::accent_button(ui, true, "Use the existing file")
                                .clicked()
                            {
                                use_existing = true;
                            }
                            if ui.button("Start fresh").clicked() {
                                start_fresh = true;
                            }
                        });
                    });
                });
            });
        if use_existing {
            self.pending_actions
                .push(Action::AdoptionUseExisting(legacy_path.to_path_buf()));
        }
        if start_fresh {
            self.pending_actions.push(Action::AdoptionStartFresh);
        }
    }

    fn copied_feedback_active(&self) -> bool {
        self.copied_at
            .is_some_and(|t| t.elapsed() < std::time::Duration::from_millis(1500))
    }

    fn maybe_spawn_linux_clipboard_holder(&mut self) {
        #[cfg(target_os = "linux")]
        {
            if let Some(text) = self.copied_text.clone() {
                let _ = crate::clipboard::spawn_hold_child(&text);
            }
        }
    }
}

impl eframe::App for App {
    #[cfg(feature = "glow")]
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.maybe_spawn_linux_clipboard_holder();
    }

    #[cfg(not(feature = "glow"))]
    fn on_exit(&mut self) {
        self.maybe_spawn_linux_clipboard_holder();
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        crate::ui::theme::apply(&ctx, self.settings.theme);
        if self.copied_feedback_active() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }

        let mut actions = Vec::new();
        match &mut self.mode {
            Mode::Adoption { legacy_path, .. } => {
                let path = legacy_path.clone();
                self.show_adoption(ui, &path);
            }
            Mode::Error { message } => {
                let msg = message.clone();
                actions.extend(error_view::show(ui, &msg));
            }
            Mode::Config(state) => {
                let (cfg_actions, cfg_result) = config_view::show(ui, state);
                actions.extend(cfg_actions);
                if let Some(result) = cfg_result {
                    match result {
                        config_view::ConfigAction::Close => {
                            let main = fresh_overview_state(&self.db, &self.search_index, None);
                            self.mode = Mode::Main(Box::new(main));
                        }
                    }
                }
            }
            Mode::Main(state) => {
                let copied_feedback = self
                    .copied_at
                    .is_some_and(|t| t.elapsed() < std::time::Duration::from_millis(1500));
                actions.extend(main_view::show(
                    ui,
                    &self.db,
                    &self.search_index,
                    state,
                    self.settings_notice.as_deref(),
                    copied_feedback,
                ));
            }
        }

        actions.append(&mut self.pending_actions);
        for action in actions {
            self.apply_action(action, &ctx);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use quickhelp_core::Command;

    use super::*;

    struct ScratchDir(PathBuf);

    impl ScratchDir {
        fn new() -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let path = std::env::temp_dir().join(format!(
                "quickhelp-settings-{}-{}",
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

    fn database(title: &str) -> CommandDatabase {
        CommandDatabase {
            categories: vec!["Web".to_string(), "Uncategorized".to_string()],
            commands: vec![Command {
                category: "Web".to_string(),
                title: title.to_string(),
                command: "https://example.com".to_string(),
                kind: quickhelp_core::Kind::Url,
                ..Command::default()
            }],
        }
    }

    fn app_with_database(dir: &ScratchDir, title: &str) -> (App, PathBuf, PathBuf) {
        let old_path = dir.path("old/commands.json");
        let old_store = CommandStore::new(&old_path);
        old_store.save(&database(title)).expect("initial database");
        let default_path = dir.path("default/commands.json");
        let settings_path = dir.path("config/settings.json");
        let app = App::new(
            AppPaths {
                settings: settings_path,
                default_data: default_path.clone(),
                data: old_path.clone(),
            },
            SettingsLoad {
                settings: Settings::default(),
                notice: None,
            },
            Source::Settings,
            false,
            None,
        );
        (app, old_path, default_path)
    }

    fn app_with_settings(dir: &ScratchDir, title: &str, settings: Settings) -> (App, PathBuf) {
        let data_path = dir.path("data/commands.json");
        CommandStore::new(&data_path)
            .save(&database(title))
            .expect("initial database");
        let settings_path = dir.path("config/settings.json");
        settings.save(&settings_path).expect("settings");
        let app = App::new(
            AppPaths {
                settings: settings_path.clone(),
                default_data: dir.path("default/commands.json"),
                data: data_path,
            },
            SettingsLoad {
                settings,
                notice: None,
            },
            Source::Settings,
            false,
            None,
        );
        (app, settings_path)
    }

    fn selected_category(state: &main_view::MainViewState) -> Option<String> {
        let selected = state.selected?;
        match state.rows.get(selected) {
            Some(main_view::Row::Category { name, .. }) => Some(name.clone()),
            _ => None,
        }
    }

    #[test]
    fn moving_database_saves_new_file_persists_path_then_removes_old_file() {
        let dir = ScratchDir::new();
        let (mut app, old_path, _) = app_with_database(&dir, "Move me");
        let new_path = dir.path("new/commands.json");
        let database = app.db.clone();

        app.change_settings_path(
            new_path.clone(),
            settings_view::PathChoice::Move,
            false,
            &database,
        );

        assert!(!old_path.exists());
        assert_eq!(CommandStore::new(&new_path).load().unwrap(), database);
        assert_eq!(app.data_path, new_path);
        assert_eq!(
            app.settings.commands_path.as_deref(),
            Some(app.data_path.to_str().unwrap())
        );
        assert_eq!(app.data_source, Source::Settings);
    }

    #[test]
    fn copy_keeps_old_file_and_switches_to_a_copy() {
        let dir = ScratchDir::new();
        let (mut app, old_path, _) = app_with_database(&dir, "Copy me");
        let new_path = dir.path("copy/commands.json");
        let database = app.db.clone();

        app.change_settings_path(
            new_path.clone(),
            settings_view::PathChoice::Copy,
            false,
            &database,
        );

        assert!(old_path.is_file());
        assert_eq!(CommandStore::new(&new_path).load().unwrap(), database);
        assert_eq!(app.data_path, new_path);
    }

    #[test]
    fn moving_after_the_source_disappears_keeps_the_in_memory_database() {
        let dir = ScratchDir::new();
        let (mut app, old_path, _) = app_with_database(&dir, "Memory survives");
        std::fs::remove_file(&old_path).unwrap();
        let new_path = dir.path("recovered/commands.json");
        let database = app.db.clone();

        app.change_settings_path(
            new_path.clone(),
            settings_view::PathChoice::Move,
            false,
            &database,
        );

        assert_eq!(CommandStore::new(&new_path).load().unwrap(), database);
        let Mode::Main(state) = app.mode else {
            panic!("successful path change should return to the main view");
        };
        let state = *state;
        assert_eq!(
            state.status_override.as_deref(),
            Some("Database location updated")
        );
    }

    #[test]
    fn existing_file_is_loaded_without_overwrite_when_chosen() {
        let dir = ScratchDir::new();
        let (mut app, old_path, _) = app_with_database(&dir, "Current");
        let existing_path = dir.path("existing/commands.json");
        CommandStore::new(&existing_path)
            .save(&database("Use this file"))
            .unwrap();
        let existing_before = std::fs::read(&existing_path).unwrap();
        let current = app.db.clone();

        app.change_settings_path(
            existing_path.clone(),
            settings_view::PathChoice::UseExisting,
            false,
            &current,
        );

        assert_eq!(app.data_path, existing_path);
        assert_eq!(app.db.commands[0].title, "Use this file");
        assert_eq!(std::fs::read(existing_path).unwrap(), existing_before);
        assert!(old_path.is_file());
    }

    #[test]
    fn explicit_overwrite_replaces_existing_database_with_configured_data() {
        let dir = ScratchDir::new();
        let (mut app, _, _) = app_with_database(&dir, "Current data");
        let existing_path = dir.path("existing/commands.json");
        CommandStore::new(&existing_path)
            .save(&database("Previous target"))
            .unwrap();
        let current = app.db.clone();

        app.change_settings_path(
            existing_path.clone(),
            settings_view::PathChoice::Overwrite,
            false,
            &current,
        );

        assert_eq!(app.data_path, existing_path);
        assert_eq!(app.db.commands[0].title, "Current data");
    }

    #[test]
    fn move_refuses_a_target_that_appears_after_the_user_selected_it() {
        let dir = ScratchDir::new();
        let (mut app, old_path, default_path) = app_with_database(&dir, "Current data");
        let existing_path = dir.path("target/commands.json");
        CommandStore::new(&existing_path)
            .save(&database("Keep existing target"))
            .unwrap();
        let existing_before = std::fs::read(&existing_path).unwrap();
        let current = app.db.clone();
        let settings_view = settings_view::SettingsViewState::new(
            old_path,
            default_path,
            Source::Settings,
            false,
            None,
        );
        app.mode = Mode::Config(Box::new(config_view::ConfigState::with_settings(
            current.clone(),
            settings_view,
        )));

        app.change_settings_path(
            existing_path.clone(),
            settings_view::PathChoice::Move,
            false,
            &current,
        );

        assert_eq!(std::fs::read(&existing_path).unwrap(), existing_before);
        let Mode::Config(state) = &app.mode else {
            panic!("a target conflict should keep Configure open");
        };
        assert!(state.has_settings_existing_choice());
    }

    #[test]
    fn resetting_to_default_clears_the_saved_override() {
        let dir = ScratchDir::new();
        let (mut app, _, default_path) = app_with_database(&dir, "Current");
        let database = app.db.clone();

        app.change_settings_path(
            default_path.clone(),
            settings_view::PathChoice::StartEmpty,
            true,
            &database,
        );

        assert_eq!(app.data_path, default_path);
        assert_eq!(app.data_source, Source::Default);
        assert_eq!(app.settings.commands_path, None);
        assert!(CommandStore::new(&default_path)
            .load()
            .unwrap()
            .commands
            .is_empty());
    }

    #[test]
    fn equal_default_path_reset_only_updates_metadata_and_preserves_config_edits() {
        let dir = ScratchDir::new();
        let default_path = dir.path("default/commands.json");
        let original_database = database("Original");
        CommandStore::new(&default_path)
            .save(&original_database)
            .unwrap();
        let settings_path = dir.path("config/settings.json");
        let settings = Settings {
            commands_path: Some(default_path.to_string_lossy().into_owned()),
            ..Settings::default()
        };
        settings.save(&settings_path).unwrap();

        let mut app = App::new(
            AppPaths {
                settings: settings_path.clone(),
                default_data: default_path.clone(),
                data: default_path.clone(),
            },
            SettingsLoad {
                settings,
                notice: None,
            },
            Source::Settings,
            false,
            None,
        );
        let settings_view = settings_view::SettingsViewState::new(
            default_path.clone(),
            default_path.clone(),
            Source::Settings,
            false,
            None,
        );
        let mut config = config_view::ConfigState::with_settings(app.db.clone(), settings_view);
        config.page = config_view::Page::Settings;
        config.db.commands[0].title = "Unsaved Configure edit".to_string();
        assert!(config.is_dirty());
        app.mode = Mode::Config(Box::new(config));

        let on_disk_database = database("Changed on disk while Configure is open");
        CommandStore::new(&default_path)
            .save(&on_disk_database)
            .unwrap();

        app.reset_default_override();

        assert_eq!(app.settings.commands_path, None);
        assert_eq!(app.data_source, Source::Default);
        assert_eq!(app.data_path, default_path);
        assert_eq!(Settings::load(&settings_path).settings.commands_path, None);
        assert_eq!(
            CommandStore::new(&default_path).load().unwrap(),
            on_disk_database
        );
        let Mode::Config(config) = &app.mode else {
            panic!("metadata-only reset must leave Configure open");
        };
        assert_eq!(config.page, config_view::Page::Settings);
        assert_eq!(config.db.commands[0].title, "Unsaved Configure edit");
        assert_eq!(config.original.commands[0].title, "Original");
        assert!(config.is_dirty());
        assert_eq!(config.settings_source(), Source::Default);
    }

    #[test]
    fn failed_existing_file_load_does_not_switch_locations() {
        let dir = ScratchDir::new();
        let (mut app, old_path, _) = app_with_database(&dir, "Keep current");
        let bad_path = dir.path("bad/commands.json");
        std::fs::create_dir_all(bad_path.parent().unwrap()).unwrap();
        std::fs::write(&bad_path, "not json").unwrap();
        let current = app.db.clone();

        app.change_settings_path(
            bad_path,
            settings_view::PathChoice::UseExisting,
            false,
            &current,
        );

        assert_eq!(app.data_path, old_path);
        assert_eq!(app.db.commands[0].title, "Keep current");
    }

    #[test]
    fn settings_save_error_keeps_the_old_path_and_file() {
        let dir = ScratchDir::new();
        let (mut app, old_path, _) = app_with_database(&dir, "Keep current");
        let blocking_file = dir.path("not-a-directory");
        std::fs::write(&blocking_file, "block").unwrap();
        app.settings_path = blocking_file.join("settings.json");
        let new_path = dir.path("new/commands.json");
        let current = app.db.clone();

        app.change_settings_path(
            new_path.clone(),
            settings_view::PathChoice::Copy,
            false,
            &current,
        );

        assert_eq!(app.data_path, old_path);
        assert!(old_path.is_file());
        assert!(CommandStore::new(&new_path).load().is_ok());
    }

    #[test]
    fn changing_theme_persists_it_immediately() {
        let dir = ScratchDir::new();
        let (mut app, settings_path) = app_with_settings(&dir, "Web entry", Settings::default());

        app.set_theme(ThemeMode::Light);

        assert_eq!(app.settings.theme, ThemeMode::Light);
        assert_eq!(
            Settings::load(&settings_path).settings.theme,
            ThemeMode::Light
        );
    }

    #[test]
    fn theme_write_failure_keeps_the_previous_mode() {
        let dir = ScratchDir::new();
        let (mut app, _) = app_with_settings(&dir, "Web entry", Settings::default());
        let blocking_file = dir.path("not-a-directory");
        std::fs::write(&blocking_file, "block").unwrap();
        app.settings_path = blocking_file.join("settings.json");

        app.set_theme(ThemeMode::Light);

        assert_eq!(app.settings.theme, ThemeMode::Dark);
    }

    #[test]
    fn remembered_category_is_selected_on_launch() {
        let dir = ScratchDir::new();
        let settings = Settings {
            remember_last_category: true,
            last_category: Some("Web".to_string()),
            ..Settings::default()
        };
        let (app, _) = app_with_settings(&dir, "Web entry", settings);

        let Mode::Main(state) = &app.mode else {
            panic!("the database should load into the main view");
        };
        assert_eq!(selected_category(state).as_deref(), Some("Web"));
    }

    #[test]
    fn remembered_category_uses_the_registry_spelling() {
        let dir = ScratchDir::new();
        let settings = Settings {
            remember_last_category: true,
            last_category: Some("web".to_string()),
            ..Settings::default()
        };
        let (app, _) = app_with_settings(&dir, "Web entry", settings);

        let Mode::Main(state) = &app.mode else {
            panic!("the database should load into the main view");
        };
        assert_eq!(selected_category(state).as_deref(), Some("Web"));
    }

    #[test]
    fn remembered_category_is_ignored_when_disabled() {
        let dir = ScratchDir::new();
        let settings = Settings {
            remember_last_category: false,
            last_category: Some("Web".to_string()),
            ..Settings::default()
        };
        let (app, _) = app_with_settings(&dir, "Web entry", settings);

        let Mode::Main(state) = &app.mode else {
            panic!("the database should load into the main view");
        };
        assert!(state.selected.is_none());
    }

    #[test]
    fn missing_remembered_category_leaves_the_overview_unselected() {
        let dir = ScratchDir::new();
        let settings = Settings {
            remember_last_category: true,
            last_category: Some("Removed".to_string()),
            ..Settings::default()
        };
        let (app, _) = app_with_settings(&dir, "Web entry", settings);

        let Mode::Main(state) = &app.mode else {
            panic!("the database should load into the main view");
        };
        assert!(state.selected.is_none());
    }

    #[test]
    fn opening_a_category_persists_it_when_remembering() {
        let dir = ScratchDir::new();
        let settings = Settings {
            remember_last_category: true,
            ..Settings::default()
        };
        let (mut app, settings_path) = app_with_settings(&dir, "Web entry", settings);

        app.remember_opened_category("Web".to_string());

        let stored = Settings::load(&settings_path);
        assert!(stored.settings.remember_last_category);
        assert_eq!(stored.settings.last_category.as_deref(), Some("Web"));
    }

    #[test]
    fn opening_a_category_does_not_write_settings_when_remembering_is_off() {
        let dir = ScratchDir::new();
        let (mut app, settings_path) = app_with_settings(&dir, "Web entry", Settings::default());
        std::fs::remove_file(&settings_path).unwrap();

        app.remember_opened_category("Web".to_string());

        assert!(!settings_path.exists());
        assert_eq!(app.settings.last_category, None);
    }

    #[test]
    fn disabling_remembering_forgets_the_stored_category() {
        let dir = ScratchDir::new();
        let settings = Settings {
            remember_last_category: true,
            last_category: Some("Web".to_string()),
            ..Settings::default()
        };
        let (mut app, settings_path) = app_with_settings(&dir, "Web entry", settings);

        app.set_remember_last_category(false);

        let stored = Settings::load(&settings_path);
        assert!(!stored.settings.remember_last_category);
        assert_eq!(stored.settings.last_category, None);
    }

    #[test]
    fn enabling_remembering_is_persisted_on_its_own() {
        let dir = ScratchDir::new();
        let (mut app, settings_path) = app_with_settings(&dir, "Web entry", Settings::default());

        app.set_remember_last_category(true);

        let stored = Settings::load(&settings_path);
        assert!(stored.settings.remember_last_category);
        assert_eq!(stored.settings.last_category, None);
    }

    #[test]
    fn a_deleted_remembered_category_is_cleared_after_saving_configure() {
        let dir = ScratchDir::new();
        let settings = Settings {
            remember_last_category: true,
            last_category: Some("Removed".to_string()),
            ..Settings::default()
        };
        let (mut app, settings_path) = app_with_settings(&dir, "Web entry", settings);

        app.clear_stale_last_category();

        let stored = Settings::load(&settings_path);
        assert_eq!(stored.settings.last_category, None);
    }

    #[test]
    fn category_typeahead_mode_is_initialized_in_configure_view() {
        // Regression test for: CategoryTypeaheadMode setting was not being
        // applied to the SettingsViewState when opening Configure, so the UI
        // always showed "Off" even when "Filter" or "Highlight" was saved.
        let dir = ScratchDir::new();

        // Test Filter mode
        let settings_filter = Settings {
            category_typeahead_mode: CategoryTypeaheadMode::Filter,
            ..Settings::default()
        };
        let (mut app, _) = app_with_settings(&dir, "Web entry", settings_filter);

        // Open Configure
        app.apply_action(Action::OpenConfigure, &eframe::egui::Context::default());

        // Verify the SettingsViewState has the correct mode
        let Mode::Config(config_state) = &app.mode else {
            panic!("expected Config mode");
        };
        assert_eq!(
            config_state.settings_category_typeahead_mode(),
            CategoryTypeaheadMode::Filter,
            "Configure view should initialize with saved Filter mode"
        );

        // Test Highlight mode
        let dir2 = ScratchDir::new();
        let settings_highlight = Settings {
            category_typeahead_mode: CategoryTypeaheadMode::Highlight,
            ..Settings::default()
        };
        let (mut app2, _) = app_with_settings(&dir2, "Web entry", settings_highlight);

        app2.apply_action(Action::OpenConfigure, &eframe::egui::Context::default());

        let Mode::Config(config_state2) = &app2.mode else {
            panic!("expected Config mode");
        };
        assert_eq!(
            config_state2.settings_category_typeahead_mode(),
            CategoryTypeaheadMode::Highlight,
            "Configure view should initialize with saved Highlight mode"
        );

        // Test Filter mode (default)
        let dir3 = ScratchDir::new();
        let (mut app3, _) = app_with_settings(&dir3, "Web entry", Settings::default());

        app3.apply_action(Action::OpenConfigure, &eframe::egui::Context::default());

        let Mode::Config(config_state3) = &app3.mode else {
            panic!("expected Config mode");
        };
        assert_eq!(
            config_state3.settings_category_typeahead_mode(),
            CategoryTypeaheadMode::Filter,
            "Configure view should initialize with default Filter mode"
        );
    }
}
