//! Behavior tests for settings loading, saving and data-path resolution.

use std::fs;
use std::path::PathBuf;

use quickhelp_core::settings::{
    legacy_candidate, resolve_data_file, CategoryTypeaheadMode, Settings, SettingsError, Source,
    ThemeMode, SETTINGS_VERSION,
};
use serde_json::{json, Map};

fn dirs() -> (PathBuf, PathBuf, PathBuf, PathBuf) {
    (
        PathBuf::from("/config/quick-help"),
        PathBuf::from("/data/quick-help"),
        PathBuf::from("/home/me"),
        PathBuf::from("/work"),
    )
}

fn pinned(path: &str) -> Settings {
    Settings {
        commands_path: Some(path.to_string()),
        ..Settings::default()
    }
}

#[test]
fn env_beats_settings_beats_default() {
    let (config, data, home, cwd) = dirs();

    let (path, source) = resolve_data_file(
        Some("from-env.json"),
        &pinned("from-settings.json"),
        &config,
        &data,
        &home,
        &cwd,
    );
    assert_eq!(path, cwd.join("from-env.json"));
    assert_eq!(source, Source::Environment);

    let (path, source) = resolve_data_file(
        None,
        &pinned("from-settings.json"),
        &config,
        &data,
        &home,
        &cwd,
    );
    assert_eq!(path, config.join("from-settings.json"));
    assert_eq!(source, Source::Settings);

    let (path, source) = resolve_data_file(None, &Settings::default(), &config, &data, &home, &cwd);
    assert_eq!(path, data.join("commands.json"));
    assert_eq!(source, Source::Default);
}

#[test]
fn blank_environment_values_are_ignored() {
    let (config, data, home, cwd) = dirs();

    for value in ["", " ", "\t\n"] {
        let (path, source) = resolve_data_file(
            Some(value),
            &pinned("from-settings.json"),
            &config,
            &data,
            &home,
            &cwd,
        );
        assert_eq!(
            path,
            config.join("from-settings.json"),
            "value {value:?} should fall through to settings"
        );
        assert_eq!(source, Source::Settings);
    }
}

#[test]
fn tilde_expands_to_the_home_directory() {
    let (config, data, home, cwd) = dirs();

    let (path, _) = resolve_data_file(
        Some("~/x.json"),
        &Settings::default(),
        &config,
        &data,
        &home,
        &cwd,
    );
    assert_eq!(path, home.join("x.json"));

    let (path, _) = resolve_data_file(
        None,
        &pinned("~/Dropbox/commands.json"),
        &config,
        &data,
        &home,
        &cwd,
    );
    assert_eq!(path, home.join("Dropbox/commands.json"));

    let (path, _) = resolve_data_file(None, &pinned("~"), &config, &data, &home, &cwd);
    assert_eq!(path, home);
}

#[test]
fn repeated_separators_after_tilde_stay_inside_home() {
    let (config, data, home, cwd) = dirs();

    let (path, source) = resolve_data_file(
        None,
        &pinned("~//commands.json"),
        &config,
        &data,
        &home,
        &cwd,
    );
    assert_eq!(path, home.join("commands.json"));
    assert_eq!(source, Source::Settings);

    let (path, _) = resolve_data_file(None, &pinned("~//"), &config, &data, &home, &cwd);
    assert_eq!(path, home);
}

#[test]
fn other_user_tilde_prefixes_stay_literal() {
    let (config, data, home, cwd) = dirs();

    let (path, _) = resolve_data_file(
        None,
        &pinned("~someone/commands.json"),
        &config,
        &data,
        &home,
        &cwd,
    );
    assert_eq!(path, config.join("~someone/commands.json"));
}

#[test]
fn absolute_paths_are_not_joined_to_a_base() {
    let (config, data, home, cwd) = dirs();
    let absolute = if cfg!(windows) {
        PathBuf::from("C:\\quick\\commands.json")
    } else {
        PathBuf::from("/opt/quick/commands.json")
    };

    let (path, source) = resolve_data_file(
        None,
        &pinned(&absolute.to_string_lossy()),
        &config,
        &data,
        &home,
        &cwd,
    );
    assert_eq!(path, absolute);
    assert_eq!(source, Source::Settings);
}

#[test]
fn source_labels_match_the_spec() {
    assert_eq!(Source::Environment.label(), "environment override");
    assert_eq!(Source::Settings.label(), "settings");
    assert_eq!(Source::Default.label(), "default");
    assert_eq!(Source::Environment.to_string(), "environment override");
}

#[test]
fn load_missing_file_returns_defaults_silently() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("settings.json");

    let loaded = Settings::load(&path);

    assert_eq!(loaded.settings, Settings::default());
    assert_eq!(loaded.notice, None);
}

#[test]
fn invalid_json_returns_defaults_with_a_notice_and_keeps_the_file() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("settings.json");
    fs::write(&path, "{not json").expect("write invalid settings");
    let before = fs::read(&path).expect("read before");

    let loaded = Settings::load(&path);

    assert_eq!(loaded.settings, Settings::default());
    let notice = loaded.notice.expect("notice");
    assert!(
        notice.contains(&path.to_string_lossy().to_string()),
        "notice should name the file: {notice}"
    );
    assert_eq!(fs::read(&path).expect("read after"), before);
}

#[test]
fn non_object_root_returns_defaults_with_a_notice() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("settings.json");
    fs::write(&path, "[1, 2, 3]").expect("write settings");

    let loaded = Settings::load(&path);

    assert_eq!(loaded.settings, Settings::default());
    assert!(loaded
        .notice
        .expect("notice")
        .contains("top level must be a JSON object"));
}

#[test]
fn wrong_typed_commands_path_returns_defaults_with_a_notice() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("settings.json");
    fs::write(&path, r#"{"commands_path": 5, "keep": true}"#).expect("write settings");

    let loaded = Settings::load(&path);

    assert_eq!(loaded.settings, Settings::default());
    assert!(loaded
        .notice
        .expect("notice")
        .contains("\"commands_path\" must be a string or null"));
}

#[test]
fn load_is_tolerant_of_an_unexpected_version() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("settings.json");
    fs::write(&path, r#"{"version": "two", "commands_path": null}"#).expect("write settings");

    let loaded = Settings::load(&path);

    assert_eq!(loaded.notice, None);
    assert_eq!(loaded.settings.version, SETTINGS_VERSION);
    assert_eq!(loaded.settings.commands_path, None);
}

#[test]
fn category_typeahead_defaults_to_filter_for_older_settings_files() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("settings.json");
    fs::write(&path, r#"{"version": 1, "commands_path": null}"#).expect("write settings");

    let loaded = Settings::load(&path);

    assert_eq!(
        Settings::default().category_typeahead_mode,
        CategoryTypeaheadMode::Filter
    );
    assert_eq!(loaded.notice, None);
    assert_eq!(
        loaded.settings.category_typeahead_mode,
        CategoryTypeaheadMode::Filter
    );
}

#[test]
fn category_typeahead_default_is_omitted_and_alternatives_round_trip() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("settings.json");

    Settings::default().save(&path).expect("save default");
    assert!(!fs::read_to_string(&path)
        .expect("read default")
        .contains("category_typeahead_mode"));

    for mode in [CategoryTypeaheadMode::Off, CategoryTypeaheadMode::Highlight] {
        let settings = Settings {
            category_typeahead_mode: mode,
            ..Settings::default()
        };
        settings.save(&path).expect("save mode");
        let loaded = Settings::load(&path);

        assert_eq!(loaded.notice, None);
        assert_eq!(loaded.settings.category_typeahead_mode, mode);
        assert!(fs::read_to_string(&path)
            .expect("read saved mode")
            .contains(&format!(
                r#""category_typeahead_mode": "{}""#,
                mode.as_str()
            )));
    }
}

#[test]
fn load_reads_paths_and_preserves_unknown_keys() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("settings.json");
    fs::write(
        &path,
        r#"{"commands_path": "~/Dropbox/commands.json", "window_width": 900, "theme": "dark"}"#,
    )
    .expect("write settings");

    let loaded = Settings::load(&path);

    assert_eq!(loaded.notice, None);
    assert_eq!(
        loaded.settings.commands_path.as_deref(),
        Some("~/Dropbox/commands.json")
    );
    assert_eq!(loaded.settings.version, SETTINGS_VERSION);
    assert_eq!(loaded.settings.theme, ThemeMode::Dark);
    assert_eq!(loaded.settings.extra["window_width"], json!(900));
    assert!(!loaded.settings.extra.contains_key("theme"));
    let keys: Vec<&str> = loaded.settings.extra.keys().map(String::as_str).collect();
    assert_eq!(keys, vec!["window_width"]);
}

#[test]
fn blank_commands_path_is_treated_as_unset() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("settings.json");
    fs::write(&path, r#"{"commands_path": "   "}"#).expect("write settings");

    let loaded = Settings::load(&path);

    assert_eq!(loaded.notice, None);
    assert_eq!(loaded.settings.commands_path, None);
}

#[test]
fn save_writes_defaults_exactly() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("settings.json");

    Settings::default().save(&path).expect("save");

    assert_eq!(
        fs::read_to_string(&path).expect("read saved"),
        "{\n  \"version\": 1,\n  \"commands_path\": null\n}\n"
    );
}

#[test]
fn theme_defaults_to_dark_and_is_omitted_from_the_default_file() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("settings.json");

    assert_eq!(Settings::default().theme, ThemeMode::Dark);
    Settings::default().save(&path).expect("save");

    assert!(!fs::read_to_string(&path)
        .expect("read saved")
        .contains("theme"));
}

#[test]
fn light_theme_is_loaded_and_saved() {
    let dir = tempfile::tempdir().expect("temp dir");
    let source = dir.path().join("settings.json");
    let target = dir.path().join("copy.json");
    fs::write(&source, r#"{"theme": "light"}"#).expect("write settings");

    let loaded = Settings::load(&source);
    assert_eq!(loaded.notice, None);
    assert_eq!(loaded.settings.theme, ThemeMode::Light);

    loaded.settings.save(&target).expect("save copy");
    assert_eq!(
        fs::read_to_string(&target).expect("read saved"),
        "{\n  \"version\": 1,\n  \"commands_path\": null,\n  \"theme\": \"light\"\n}\n"
    );
    assert_eq!(Settings::load(&target).settings.theme, ThemeMode::Light);
}

#[test]
fn theme_values_are_tolerant_and_fall_back_to_dark() {
    let dir = tempfile::tempdir().expect("temp dir");

    for text in [
        r#"{"theme": "neon"}"#,
        r#"{"theme": 5}"#,
        r#"{"theme": null}"#,
        r#"{"theme": ""}"#,
    ] {
        let path = dir.path().join("settings.json");
        fs::write(&path, text).expect("write settings");
        let loaded = Settings::load(&path);
        assert_eq!(loaded.notice, None, "input {text} should be tolerated");
        assert_eq!(loaded.settings.theme, ThemeMode::Dark, "input {text}");
        assert!(!loaded.settings.extra.contains_key("theme"));
    }
}

#[test]
fn save_writes_theme_before_remember_keys() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("settings.json");
    let settings = Settings {
        theme: ThemeMode::Light,
        remember_last_category: true,
        last_category: Some("Web".to_string()),
        ..Settings::default()
    };

    settings.save(&path).expect("save");

    assert_eq!(
        fs::read_to_string(&path).expect("read saved"),
        "{\n  \"version\": 1,\n  \"commands_path\": null,\n  \"theme\": \"light\",\n  \"remember_last_category\": true,\n  \"last_category\": \"Web\"\n}\n"
    );
}

#[test]
fn save_preserves_extra_key_order() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("settings.json");

    let mut extra = Map::new();
    extra.insert("alpha".to_string(), json!(1));
    extra.insert("zeta".to_string(), json!(true));
    let settings = Settings {
        version: 1,
        commands_path: Some("~/Dropbox/commands.json".to_string()),
        extra,
        ..Settings::default()
    };

    settings.save(&path).expect("save");

    assert_eq!(
        fs::read_to_string(&path).expect("read saved"),
        "{\n  \"version\": 1,\n  \"commands_path\": \"~/Dropbox/commands.json\",\n  \"alpha\": 1,\n  \"zeta\": true\n}\n"
    );
}

#[test]
fn save_writes_remember_keys_when_set() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("settings.json");
    let settings = Settings {
        remember_last_category: true,
        last_category: Some("Git".to_string()),
        ..Settings::default()
    };

    settings.save(&path).expect("save");

    assert_eq!(
        fs::read_to_string(&path).expect("read saved"),
        "{\n  \"version\": 1,\n  \"commands_path\": null,\n  \"remember_last_category\": true,\n  \"last_category\": \"Git\"\n}\n"
    );
}

#[test]
fn load_reads_remember_settings() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("settings.json");
    fs::write(
        &path,
        r#"{"remember_last_category": true, "last_category": "Video", "theme": "dark"}"#,
    )
    .expect("write settings");

    let loaded = Settings::load(&path);

    assert_eq!(loaded.notice, None);
    assert!(loaded.settings.remember_last_category);
    assert_eq!(loaded.settings.last_category.as_deref(), Some("Video"));
    assert!(!loaded.settings.extra.contains_key("theme"));
    assert!(!loaded.settings.extra.contains_key("remember_last_category"));
    assert!(!loaded.settings.extra.contains_key("last_category"));
}

#[test]
fn blank_last_category_is_treated_as_unset() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("settings.json");
    fs::write(
        &path,
        r#"{"remember_last_category": true, "last_category": "   "}"#,
    )
    .expect("write settings");

    let loaded = Settings::load(&path);

    assert_eq!(loaded.notice, None);
    assert!(loaded.settings.remember_last_category);
    assert_eq!(loaded.settings.last_category, None);
}

#[test]
fn wrong_typed_remember_settings_return_defaults_with_a_notice() {
    let dir = tempfile::tempdir().expect("temp dir");
    let flag_path = dir.path().join("flag.json");
    fs::write(
        &flag_path,
        r#"{"remember_last_category": "yes", "last_category": "Git"}"#,
    )
    .expect("write settings");

    let loaded = Settings::load(&flag_path);
    assert_eq!(loaded.settings, Settings::default());
    assert!(loaded
        .notice
        .expect("notice")
        .contains("\"remember_last_category\" must be a boolean"));

    let category_path = dir.path().join("category.json");
    fs::write(
        &category_path,
        r#"{"remember_last_category": true, "last_category": 5}"#,
    )
    .expect("write settings");

    let loaded = Settings::load(&category_path);
    assert_eq!(loaded.settings, Settings::default());
    assert!(loaded
        .notice
        .expect("notice")
        .contains("\"last_category\" must be a string or null"));
}

#[test]
fn remember_settings_round_trip() {
    let dir = tempfile::tempdir().expect("temp dir");
    let source = dir.path().join("settings.json");
    let target = dir.path().join("copy.json");
    let settings = Settings {
        theme: ThemeMode::Light,
        remember_last_category: true,
        last_category: Some("System".to_string()),
        extra: {
            let mut extra = Map::new();
            extra.insert("custom_setting".to_string(), json!("kept"));
            extra
        },
        ..Settings::default()
    };

    settings.save(&source).expect("save source");
    let loaded = Settings::load(&source);
    loaded.settings.save(&target).expect("save copy");
    let reloaded = Settings::load(&target);

    assert_eq!(reloaded.notice, None);
    assert_eq!(reloaded.settings, loaded.settings);
    assert!(reloaded.settings.remember_last_category);
    assert_eq!(reloaded.settings.last_category.as_deref(), Some("System"));
}

#[test]
fn save_skips_extra_keys_that_duplicate_known_fields() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("settings.json");

    let mut extra = Map::new();
    extra.insert("version".to_string(), json!(99));
    extra.insert("commands_path".to_string(), json!("shadowed"));
    extra.insert("theme".to_string(), json!("light"));
    extra.insert("remember_last_category".to_string(), json!(true));
    extra.insert("last_category".to_string(), json!("Ghost"));
    let settings = Settings {
        extra,
        ..Settings::default()
    };

    settings.save(&path).expect("save");
    let saved = fs::read_to_string(&path).expect("read saved");

    assert_eq!(
        saved,
        "{\n  \"version\": 1,\n  \"commands_path\": null\n}\n"
    );

    let reloaded = Settings::load(&path);
    assert_eq!(reloaded.settings.version, 1);
    assert_eq!(reloaded.settings.commands_path, None);
    assert_eq!(reloaded.settings.theme, ThemeMode::Dark);
    assert!(!reloaded.settings.remember_last_category);
    assert_eq!(reloaded.settings.last_category, None);
}

#[test]
fn save_creates_parent_directories() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("nested/deeper/settings.json");

    Settings::default().save(&path).expect("save");

    assert!(path.is_file());
}

#[test]
fn save_round_trips_settings_and_extras() {
    let dir = tempfile::tempdir().expect("temp dir");
    let source = dir.path().join("settings.json");
    let target = dir.path().join("copy.json");
    fs::write(
        &source,
        r#"{"version": 1, "commands_path": "/tmp/db.json", "recent": ["a", "b"], "flag": false}"#,
    )
    .expect("write settings");

    let loaded = Settings::load(&source);
    loaded.settings.save(&target).expect("save copy");
    let reloaded = Settings::load(&target);

    assert_eq!(reloaded.notice, None);
    assert_eq!(reloaded.settings, loaded.settings);
}

#[test]
fn write_failure_is_reported_and_leaves_no_temp_files() {
    let dir = tempfile::tempdir().expect("temp dir");
    let target = dir.path().join("settings.json");
    fs::create_dir(&target).expect("target directory");

    let error = Settings::default()
        .save(&target)
        .expect_err("saving over a directory must fail");

    assert!(matches!(error, SettingsError::Write { .. }));
    assert!(
        error
            .to_string()
            .contains(&target.to_string_lossy().to_string()),
        "error should mention the path: {error}"
    );
    assert!(target.is_dir(), "target must be untouched");

    let entries: Vec<_> = fs::read_dir(dir.path())
        .expect("read dir")
        .map(|entry| entry.expect("entry").file_name())
        .collect();
    assert_eq!(entries, vec![std::ffi::OsString::from("settings.json")]);
}

#[test]
fn legacy_candidate_requires_all_three_conditions() {
    let dir = tempfile::tempdir().expect("temp dir");
    let exe_dir = dir.path().join("app");
    fs::create_dir(&exe_dir).expect("exe dir");
    let legacy = exe_dir.join("commands.json");
    fs::write(&legacy, "{}").expect("write legacy file");
    let default_path = dir.path().join("data/commands.json");

    assert_eq!(
        legacy_candidate(&exe_dir, &default_path, false),
        Some(legacy.clone())
    );

    assert_eq!(legacy_candidate(&exe_dir, &default_path, true), None);

    fs::create_dir_all(default_path.parent().expect("parent")).expect("data dir");
    fs::write(&default_path, "{}").expect("write default file");
    assert_eq!(legacy_candidate(&exe_dir, &default_path, false), None);
}

#[test]
fn legacy_candidate_needs_a_file_next_to_the_executable() {
    let dir = tempfile::tempdir().expect("temp dir");
    let exe_dir = dir.path().join("app");
    fs::create_dir(&exe_dir).expect("exe dir");
    let default_path = dir.path().join("data/commands.json");

    assert_eq!(legacy_candidate(&exe_dir, &default_path, false), None);
}

#[test]
fn legacy_candidate_rejects_a_directory_named_commands_json() {
    let dir = tempfile::tempdir().expect("temp dir");
    let exe_dir = dir.path().join("app");
    fs::create_dir_all(exe_dir.join("commands.json")).expect("candidate directory");
    let default_path = dir.path().join("data/commands.json");

    assert_eq!(legacy_candidate(&exe_dir, &default_path, false), None);
}

#[cfg(unix)]
#[test]
fn legacy_candidate_accepts_a_symlink_to_a_file() {
    let dir = tempfile::tempdir().expect("temp dir");
    let exe_dir = dir.path().join("app");
    fs::create_dir(&exe_dir).expect("exe dir");
    let real = dir.path().join("elsewhere.json");
    fs::write(&real, "{}").expect("write real file");
    std::os::unix::fs::symlink(&real, exe_dir.join("commands.json")).expect("symlink");
    let default_path = dir.path().join("data/commands.json");

    assert_eq!(
        legacy_candidate(&exe_dir, &default_path, false),
        Some(exe_dir.join("commands.json"))
    );
}
