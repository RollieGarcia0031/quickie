//! Tolerant `settings.json` handling and the commands-file resolution order.

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};
use thiserror::Error;

use crate::storage::write_atomic;

/// Settings schema version written to new files.
pub const SETTINGS_VERSION: u64 = 1;

/// The app colour theme stored in `settings.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeMode {
    /// The dark, high-contrast theme used by default.
    #[default]
    Dark,
    /// The light theme.
    Light,
}

/// How the category list responds to typing in Overview mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CategoryTypeaheadMode {
    /// Typing does nothing in the category list (default).
    #[default]
    Off,
    /// Show only categories matching the typed prefix.
    Filter,
    /// Show all categories, highlight the best match.
    Highlight,
}

impl CategoryTypeaheadMode {
    /// The value written to `settings.json`.
    pub fn as_str(self) -> &'static str {
        match self {
            CategoryTypeaheadMode::Off => "off",
            CategoryTypeaheadMode::Filter => "filter",
            CategoryTypeaheadMode::Highlight => "highlight",
        }
    }
}

impl fmt::Display for CategoryTypeaheadMode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl std::str::FromStr for CategoryTypeaheadMode {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "off" => Ok(CategoryTypeaheadMode::Off),
            "filter" => Ok(CategoryTypeaheadMode::Filter),
            "highlight" => Ok(CategoryTypeaheadMode::Highlight),
            _ => Err(format!("unknown category_typeahead_mode: {s}")),
        }
    }
}

impl ThemeMode {
    /// The value written to `settings.json`.
    pub fn as_str(self) -> &'static str {
        match self {
            ThemeMode::Dark => "dark",
            ThemeMode::Light => "light",
        }
    }
}

impl fmt::Display for ThemeMode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// User preferences stored in `settings.json`.
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// Schema version; unknown or missing values fall back to [`SETTINGS_VERSION`].
    pub version: u64,
    /// Configured database path, verbatim (not expanded).
    pub commands_path: Option<String>,
    /// Colour theme; absent or unrecognised values fall back to [`ThemeMode::Dark`].
    pub theme: ThemeMode,
    /// Whether the last viewed category should be selected again on launch.
    pub remember_last_category: bool,
    /// The registry spelling of the last category opened, when remembering.
    pub last_category: Option<String>,
    /// Prevent window manager from tiling/resizing the window (X11: sets _NET_WM_WINDOW_TYPE=Dialog).
    /// Defaults to true for better UX on tiling window managers.
    pub prevent_window_manager_tiling: bool,
    /// How the category list responds to typing in Overview mode.
    pub category_typeahead_mode: CategoryTypeaheadMode,
    /// Keys this version does not know about, kept in input order.
    pub extra: Map<String, Value>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: SETTINGS_VERSION,
            commands_path: None,
            theme: ThemeMode::Dark,
            remember_last_category: false,
            last_category: None,
            prevent_window_manager_tiling: true,
            category_typeahead_mode: CategoryTypeaheadMode::Off,
            extra: Map::new(),
        }
    }
}

impl Settings {
    /// Reads the settings file, falling back to defaults when it is missing or invalid.
    ///
    /// The file is never written or deleted. A missing file is silent; an
    /// unreadable or malformed file reports a notice for the status bar.
    pub fn load(path: &Path) -> SettingsLoad {
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return SettingsLoad {
                    settings: Settings::default(),
                    notice: None,
                };
            }
            Err(error) => {
                return SettingsLoad {
                    settings: Settings::default(),
                    notice: Some(format!("Could not read \"{}\": {error}", path.display())),
                };
            }
        };

        match parse(&text) {
            Ok(settings) => SettingsLoad {
                settings,
                notice: None,
            },
            Err(detail) => SettingsLoad {
                settings: Settings::default(),
                notice: Some(format!(
                    "\"{}\" is not valid Quick Help settings: {detail}",
                    path.display()
                )),
            },
        }
    }

    /// Writes the settings atomically, preserving unknown keys.
    ///
    /// The output always starts with `version` and `commands_path` (as `null`
    /// when unset). `theme` is written only for the non-default light theme,
    /// `remember_last_category` and `last_category` only when set, followed by
    /// the preserved extra keys in their stored order.
    pub fn save(&self, path: &Path) -> Result<(), SettingsError> {
        let mut root = Map::new();
        root.insert("version".to_string(), Value::from(self.version));
        root.insert(
            "commands_path".to_string(),
            match &self.commands_path {
                Some(value) => Value::String(value.clone()),
                None => Value::Null,
            },
        );
        if self.theme != ThemeMode::Dark {
            root.insert(
                "theme".to_string(),
                Value::String(self.theme.as_str().to_string()),
            );
        }
        if self.remember_last_category {
            root.insert("remember_last_category".to_string(), Value::Bool(true));
        }
        if let Some(category) = &self.last_category {
            root.insert("last_category".to_string(), Value::String(category.clone()));
        }
        // Default is true, so write only when explicitly disabled
        if !self.prevent_window_manager_tiling {
            root.insert(
                "prevent_window_manager_tiling".to_string(),
                Value::Bool(false),
            );
        }
        // Default is Off, so write only when not default
        if self.category_typeahead_mode != CategoryTypeaheadMode::Off {
            root.insert(
                "category_typeahead_mode".to_string(),
                Value::String(self.category_typeahead_mode.as_str().to_string()),
            );
        }
        for (key, value) in &self.extra {
            if matches!(
                key.as_str(),
                "version"
                    | "commands_path"
                    | "theme"
                    | "remember_last_category"
                    | "last_category"
                    | "prevent_window_manager_tiling"
                    | "category_typeahead_mode"
            ) {
                continue;
            }
            root.insert(key.clone(), value.clone());
        }

        let mut text = serde_json::to_string_pretty(&Value::Object(root)).map_err(|source| {
            SettingsError::Write {
                path: path.to_path_buf(),
                source: io::Error::other(source),
            }
        })?;
        text.push('\n');

        write_atomic(path, text.as_bytes()).map_err(|source| SettingsError::Write {
            path: path.to_path_buf(),
            source,
        })
    }
}

/// The outcome of [`Settings::load`].
#[derive(Debug, Clone, PartialEq)]
pub struct SettingsLoad {
    /// Parsed settings, or the defaults when loading failed.
    pub settings: Settings,
    /// A short status-bar message when the file could not be used.
    pub notice: Option<String>,
}

/// Failures while writing the settings file.
#[derive(Debug, Error)]
pub enum SettingsError {
    /// The file could not be written.
    #[error("Could not write \"{}\": {source}", path.display())]
    Write {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}

/// Where the resolved commands-file path came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// The `QUICK_HELP_DATA` environment variable.
    Environment,
    /// The `commands_path` key in `settings.json`.
    Settings,
    /// The platform default data directory.
    Default,
}

impl Source {
    /// The label shown on the Settings page.
    pub fn label(self) -> &'static str {
        match self {
            Source::Environment => "environment override",
            Source::Settings => "settings",
            Source::Default => "default",
        }
    }
}

impl fmt::Display for Source {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.label())
    }
}

/// Resolves the commands file per SPEC 6.3: environment, then settings, then default.
///
/// A non-blank environment value wins and is resolved against `cwd`; a settings
/// value is resolved against `config_dir` (the directory holding
/// `settings.json`). `~` and `~/…` expand to `home_dir`. Blank values are
/// ignored rather than treated as paths.
pub fn resolve_data_file(
    env_value: Option<&str>,
    settings: &Settings,
    config_dir: &Path,
    data_dir: &Path,
    home_dir: &Path,
    cwd: &Path,
) -> (PathBuf, Source) {
    if let Some(value) = env_value {
        if !value.trim().is_empty() {
            let path = resolve_relative(expand_home(value, home_dir), cwd);
            return (path, Source::Environment);
        }
    }

    if let Some(value) = settings.commands_path.as_deref() {
        if !value.trim().is_empty() {
            let path = resolve_relative(expand_home(value, home_dir), config_dir);
            return (path, Source::Settings);
        }
    }

    (data_dir.join("commands.json"), Source::Default)
}

/// Returns `commands.json` next to the executable when a legacy install should
/// be offered (SPEC 6.5).
///
/// All three conditions must hold: no settings file, no default database, and a
/// database file in `exe_dir`.
pub fn legacy_candidate(
    exe_dir: &Path,
    default_path: &Path,
    settings_exists: bool,
) -> Option<PathBuf> {
    if settings_exists || default_path.exists() {
        return None;
    }
    let candidate = exe_dir.join("commands.json");
    candidate.is_file().then_some(candidate)
}

fn parse(text: &str) -> Result<Settings, String> {
    let root: Value = serde_json::from_str(text).map_err(|error| error.to_string())?;
    let Value::Object(object) = root else {
        return Err("the top level must be a JSON object".to_string());
    };

    let version = match object.get("version") {
        None | Some(Value::Null) => SETTINGS_VERSION,
        Some(value) => value.as_u64().unwrap_or(SETTINGS_VERSION),
    };

    let commands_path = match object.get("commands_path") {
        None | Some(Value::Null) => None,
        Some(Value::String(value)) if value.trim().is_empty() => None,
        Some(Value::String(value)) => Some(value.clone()),
        Some(_) => return Err("\"commands_path\" must be a string or null".to_string()),
    };

    // The theme is cosmetic, so an unrecognised value is tolerated and falls
    // back to the default rather than invalidating the whole settings file.
    let theme = match object.get("theme") {
        Some(Value::String(value)) if value.trim().eq_ignore_ascii_case("light") => {
            ThemeMode::Light
        }
        _ => ThemeMode::Dark,
    };

    let remember_last_category = match object.get("remember_last_category") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(value)) => *value,
        Some(_) => return Err("\"remember_last_category\" must be a boolean".to_string()),
    };

    let last_category = match object.get("last_category") {
        None | Some(Value::Null) => None,
        Some(Value::String(value)) if value.trim().is_empty() => None,
        Some(Value::String(value)) => Some(value.clone()),
        Some(_) => return Err("\"last_category\" must be a string or null".to_string()),
    };

    let prevent_window_manager_tiling = match object.get("prevent_window_manager_tiling") {
        None | Some(Value::Null) => true,
        Some(Value::Bool(value)) => *value,
        Some(_) => return Err("\"prevent_window_manager_tiling\" must be a boolean".to_string()),
    };

    let category_typeahead_mode = match object.get("category_typeahead_mode") {
        None | Some(Value::Null) => CategoryTypeaheadMode::Off,
        Some(Value::String(value)) => value.parse().unwrap_or(CategoryTypeaheadMode::Off),
        Some(_) => return Err("\"category_typeahead_mode\" must be a string or null".to_string()),
    };

    let mut extra = Map::new();
    for (key, value) in object {
        if matches!(
            key.as_str(),
            "version"
                | "commands_path"
                | "theme"
                | "remember_last_category"
                | "last_category"
                | "prevent_window_manager_tiling"
                | "category_typeahead_mode"
        ) {
            continue;
        }
        extra.insert(key, value);
    }

    Ok(Settings {
        version,
        commands_path,
        theme,
        remember_last_category,
        last_category,
        prevent_window_manager_tiling,
        category_typeahead_mode,
        extra,
    })
}

fn expand_home(value: &str, home_dir: &Path) -> PathBuf {
    if value == "~" {
        return home_dir.to_path_buf();
    }
    if let Some(rest) = value
        .strip_prefix("~/")
        .or_else(|| value.strip_prefix("~\\"))
    {
        // Drop extra leading separators so `~//x` cannot become an absolute
        // path that escapes the home directory when joined.
        let rest = rest.trim_start_matches(['/', '\\']);
        return home_dir.join(rest);
    }
    PathBuf::from(value)
}

fn resolve_relative(path: PathBuf, base: &Path) -> PathBuf {
    if path.is_absolute() {
        path
    } else {
        base.join(path)
    }
}
