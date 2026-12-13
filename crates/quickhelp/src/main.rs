#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod clipboard;
mod instance;
mod links;
mod ui;

use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use quickhelp_core::{legacy_candidate, resolve_data_file, Settings, Source};

use app::{App, AppPaths};
use instance::InstanceLock;

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if crate::clipboard::is_hold_child_mode(&args) {
        std::process::exit(crate::clipboard::run_hold_child());
    }

    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let env_data = std::env::var("QUICK_HELP_DATA").ok();
    let env_lock = std::env::var("QUICK_HELP_LOCK").ok();

    let lock_path = instance::lock_path(env_lock.as_deref(), &cwd);
    let _lock = match instance::acquire(&lock_path) {
        InstanceLock::AlreadyRunning => return Ok(()),
        InstanceLock::Acquired(file) => Some(file),
        InstanceLock::Unavailable => None,
    };

    let project_dirs = ProjectDirs::from("", "", "quick-help");
    let (config_dir, data_dir, home_dir) = resolve_dirs(project_dirs.as_ref());

    let settings_path = config_dir.join("settings.json");
    let settings_load = Settings::load(&settings_path);

    let (default_data_path, _) = resolve_data_file(
        None,
        &Settings::default(),
        &config_dir,
        &data_dir,
        &home_dir,
        &cwd,
    );
    let (data_path, data_source) = resolve_data_file(
        env_data.as_deref(),
        &settings_load.settings,
        &config_dir,
        &data_dir,
        &home_dir,
        &cwd,
    );
    let env_data_override = matches!(data_source, Source::Environment);

    let adoption_legacy = if data_source == Source::Default {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf));
        exe_dir.and_then(|dir| legacy_candidate(&dir, &default_data_path, settings_path.exists()))
    } else {
        None
    };

    // Apply window behavior setting: when prevent_window_manager_tiling is true (default),
    // make the window non-resizable and set X11 window type to Dialog to prevent tiling WMs
    // from managing it. This matches SPEC M1 (not resizable) and works around cortile.
    let prevent_tiling = settings_load.settings.prevent_window_manager_tiling;
    let viewport_builder = eframe::egui::ViewportBuilder::default()
        .with_inner_size([900.0, 590.0])
        .with_min_inner_size([600.0, 400.0])
        .with_title("Quick Help Center");
    let viewport_builder = if prevent_tiling {
        viewport_builder
            .with_resizable(false)
            .with_window_type(eframe::egui::viewport::X11WindowType::Dialog)
    } else {
        viewport_builder.with_resizable(true)
    };
    let options = eframe::NativeOptions {
        viewport: viewport_builder,
        centered: true,
        ..Default::default()
    };

    eframe::run_native(
        "Quick Help Center",
        options,
        Box::new(move |_cc| {
            Ok(Box::new(App::new(
                AppPaths {
                    settings: settings_path,
                    default_data: default_data_path,
                    data: data_path,
                },
                settings_load,
                data_source,
                env_data_override,
                adoption_legacy,
            )))
        }),
    )
}

fn resolve_dirs(project_dirs: Option<&ProjectDirs>) -> (PathBuf, PathBuf, PathBuf) {
    let home_dir = directories::BaseDirs::new()
        .map(|b| b.home_dir().to_path_buf())
        .or_else(|| std::env::var_os("HOME").map(PathBuf::from))
        .or_else(|| std::env::var_os("USERPROFILE").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."));

    if let Some(dirs) = project_dirs {
        (
            dirs.config_dir().to_path_buf(),
            dirs.data_dir().to_path_buf(),
            home_dir,
        )
    } else {
        (
            home_dir.join(".config").join("quick-help"),
            home_dir.join(".local").join("share").join("quick-help"),
            home_dir,
        )
    }
}
