//! Application state and action dispatch.

use std::path::{Path, PathBuf};
use std::time::Instant;

use eframe::egui;
use quickhelp_core::{CommandDatabase, CommandStore, SearchIndex, Settings, SettingsLoad, Source};

use crate::ui::{config_view, error_view, main_view};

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
    CopySelected,
    OpenSelected,
    OpenConfigure,
    SaveConfig,
}

/// Startup/load mode.
enum Mode {
    Adoption {
        legacy_path: PathBuf,
        default_path: PathBuf,
    },
    Main(main_view::MainViewState),
    Config(config_view::ConfigState),
    Error {
        message: String,
    },
}

/// Shared application state.
pub struct App {
    started: Instant,
    settings_path: PathBuf,
    settings: Settings,
    settings_notice: Option<String>,
    data_path: PathBuf,
    data_source: Source,
    env_data_override: bool,
    store: CommandStore,
    db: CommandDatabase,
    search_index: SearchIndex,
    mode: Mode,
    exit_after_first_frame: bool,
    first_paint_confirmed: bool,
    window_level_applied: bool,
    copied_at: Option<Instant>,
    copied_text: Option<String>,
    pending_actions: Vec<Action>,
}

impl App {
    pub fn new(
        started: Instant,
        settings_path: PathBuf,
        settings_load: SettingsLoad,
        data_path: PathBuf,
        data_source: Source,
        env_data_override: bool,
        adoption_legacy: Option<PathBuf>,
    ) -> Self {
        let store = CommandStore::new(&data_path);
        let mut app = Self {
            started,
            settings_path,
            settings: settings_load.settings,
            settings_notice: settings_load.notice,
            data_path: data_path.clone(),
            data_source,
            env_data_override,
            store,
            db: CommandDatabase::empty(),
            search_index: SearchIndex::new(&[]),
            mode: Mode::Main(main_view::MainViewState::default()),
            exit_after_first_frame: std::env::var("QUICK_HELP_EXIT_AFTER_FIRST_FRAME")
                .map(|v| v == "1")
                .unwrap_or(false),
            first_paint_confirmed: false,
            window_level_applied: false,
            copied_at: None,
            copied_text: None,
            pending_actions: Vec::new(),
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
                let mut state = main_view::MainViewState::default();
                state.rebuild(&self.db, &self.search_index);
                self.mode = Mode::Main(state);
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
            Action::OpenConfigure => {
                self.mode = Mode::Config(config_view::ConfigState::new(self.db.clone()));
            }
            Action::SaveConfig => {
                self.save_config();
            }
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
                        let mut state = main_view::MainViewState::default();
                        state.rebuild(&self.db, &self.search_index);
                        self.mode = Mode::Main(state);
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
        if cmd.command.is_empty() {
            return;
        }
        let text = cmd.command.clone();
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
                let mut main = main_view::MainViewState::default();
                main.rebuild(&self.db, &self.search_index);
                main.status_override = Some("Saved changes".to_string());
                self.mode = Mode::Main(main);
            }
            Err(err) => {
                state.set_save_error(err.to_string());
            }
        }
    }

    fn show_adoption(&mut self, ui: &mut egui::Ui, legacy_path: &Path) {
        let mut use_existing = false;
        let mut start_fresh = false;
        egui::CentralPanel::default().show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(80.0);
                ui.heading("Existing commands file found");
                ui.add_space(12.0);
                ui.label(format!(
                    "A commands.json file was found at:\n{}",
                    legacy_path.display()
                ));
                ui.add_space(20.0);
                ui.horizontal(|ui| {
                    if ui.button("Use the existing file").clicked() {
                        use_existing = true;
                    }
                    if ui.button("Start fresh").clicked() {
                        start_fresh = true;
                    }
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

    fn handle_first_frame(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if !self.window_level_applied {
            self.window_level_applied = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
                egui::viewport::WindowLevel::AlwaysOnTop,
            ));
        }

        if self.exit_after_first_frame {
            if frame.info().cpu_usage.is_none() {
                ctx.request_repaint();
            } else if !self.first_paint_confirmed {
                self.first_paint_confirmed = true;
                eprintln!(
                    "first_frame_ms={}",
                    self.started.elapsed().as_secs_f64() * 1000.0
                );
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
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

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        crate::ui::theme::apply(&ctx);
        self.handle_first_frame(&ctx, frame);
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
                            let mut main = main_view::MainViewState::default();
                            main.rebuild(&self.db, &self.search_index);
                            self.mode = Mode::Main(main);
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
