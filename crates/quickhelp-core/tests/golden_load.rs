//! Golden and behavior tests for loading and saving the database file.

use std::fs;
use std::path::{Path, PathBuf};

use quickhelp_core::categories::CommandDatabase;
use quickhelp_core::model::DEFAULT_CATEGORY;
use quickhelp_core::storage::{CommandStore, StorageError};
use quickhelp_core::{Command, Kind};
use serde_json::Value;

const GOLDEN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../golden");

fn golden(name: &str) -> PathBuf {
    Path::new(GOLDEN).join(name)
}

fn read_json(path: &Path) -> Value {
    let text = fs::read_to_string(path).expect("read fixture");
    serde_json::from_str(&text).expect("parse fixture")
}

fn empty_text() -> &'static str {
    "{\n  \"categories\": [\n    \"Uncategorized\"\n  ],\n  \"commands\": []\n}\n"
}

#[test]
fn golden_load_cases() {
    let cases = read_json(&golden("load_cases.json"));
    let cases = cases["cases"].as_array().expect("cases array");
    assert_eq!(cases.len(), 16, "golden case count");

    let dir = tempfile::tempdir().expect("temp dir");

    for (index, case) in cases.iter().enumerate() {
        let name = case["name"].as_str().expect("case name");
        let path = dir.path().join(format!("case-{index}.json"));
        let input = match case.get("input_text").and_then(Value::as_str) {
            Some(text) => text.to_string(),
            None => serde_json::to_string(&case["input"]).expect("serialize input"),
        };
        fs::write(&path, &input).expect("write case file");

        let store = CommandStore::new(&path);
        let is_error = case["error"].as_bool().expect("error flag");

        if is_error {
            let before = fs::read(&path).expect("read before");
            assert!(store.load().is_err(), "case {name}: expected a load error");
            assert_eq!(
                fs::read(&path).expect("read after"),
                before,
                "case {name}: error case must not modify the file"
            );
            continue;
        }

        let database = store
            .load()
            .unwrap_or_else(|error| panic!("case {name}: {error}"));

        let expected_categories: Vec<String> = case["categories"]
            .as_array()
            .expect("categories")
            .iter()
            .map(|name| name.as_str().expect("category name").to_string())
            .collect();
        assert_eq!(
            database.categories, expected_categories,
            "case {name}: categories"
        );

        store
            .save(&database)
            .unwrap_or_else(|error| panic!("case {name}: save: {error}"));

        let saved = fs::read_to_string(&path).expect("read saved");
        assert_eq!(
            saved,
            case["saved_text"].as_str().expect("saved_text"),
            "case {name}: saved text"
        );
    }
}

#[test]
fn load_or_create_creates_missing_file_and_parents() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("nested/deeper/commands.json");

    let database = CommandStore::new(&path)
        .load_or_create()
        .expect("create database");

    assert_eq!(database.categories, vec![DEFAULT_CATEGORY.to_string()]);
    assert!(database.commands.is_empty());
    assert_eq!(
        fs::read_to_string(&path).expect("read created"),
        empty_text()
    );
}

#[test]
fn load_or_create_leaves_an_invalid_existing_file_untouched() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("commands.json");
    fs::write(&path, "{not json").expect("write invalid file");
    let before = fs::read(&path).expect("read before");

    let result = CommandStore::new(&path).load_or_create();

    assert!(result.is_err());
    assert_eq!(fs::read(&path).expect("read after"), before);
}

#[test]
fn concurrent_load_or_create_never_replaces_the_file() {
    use std::sync::{Arc, Barrier};

    const THREADS: usize = 8;

    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("commands.json");
    let barrier = Arc::new(Barrier::new(THREADS));
    let mut handles = Vec::new();

    for _ in 0..THREADS {
        let path = path.clone();
        let barrier = Arc::clone(&barrier);
        handles.push(std::thread::spawn(move || {
            barrier.wait();
            CommandStore::new(&path).load_or_create()
        }));
    }

    for handle in handles {
        let database = handle
            .join()
            .expect("thread")
            .unwrap_or_else(|error| panic!("load_or_create lost the race: {error}"));
        assert_eq!(database.categories, vec![DEFAULT_CATEGORY.to_string()]);
        assert!(database.commands.is_empty());
    }

    assert_eq!(
        fs::read_to_string(&path).expect("read created"),
        empty_text()
    );
}

#[test]
fn save_creates_parent_directories() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("a/b/c/commands.json");

    CommandStore::new(&path)
        .save(&CommandDatabase::empty())
        .expect("save");

    assert_eq!(fs::read_to_string(&path).expect("read saved"), empty_text());
}

#[test]
fn save_new_creates_a_missing_file_and_parent_directories() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("nested/commands.json");

    CommandStore::new(&path)
        .save_new(&CommandDatabase::empty())
        .expect("create new database");

    assert_eq!(
        fs::read_to_string(path).expect("read created"),
        empty_text()
    );
}

#[test]
fn save_new_refuses_to_replace_an_existing_file() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("commands.json");
    fs::write(&path, "keep this data").expect("write original");
    let before = fs::read(&path).expect("read original");

    let error = CommandStore::new(&path)
        .save_new(&CommandDatabase::empty())
        .expect_err("save_new must reject an existing target");

    assert!(matches!(
        error,
        StorageError::Write { ref source, .. }
            if source.kind() == std::io::ErrorKind::AlreadyExists
    ));
    assert_eq!(fs::read(&path).expect("read after failed create"), before);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn save_does_not_mutate_the_callers_database() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("commands.json");
    let database = CommandDatabase {
        categories: vec!["  Git  ".to_string()],
        commands: vec![Command {
            category: "git".to_string(),
            ..Command::default()
        }],
    };
    let snapshot = database.clone();

    CommandStore::new(&path).save(&database).expect("save");

    assert_eq!(database, snapshot);

    let reloaded = CommandStore::new(&path).load().expect("reload");
    assert_eq!(reloaded.categories, vec!["Git", DEFAULT_CATEGORY]);
    assert_eq!(reloaded.commands[0].category, "Git");
}

#[test]
fn write_failure_keeps_the_target_and_removes_the_temp_file() {
    let dir = tempfile::tempdir().expect("temp dir");
    let target = dir.path().join("commands.json");
    fs::create_dir(&target).expect("target directory");

    let error = CommandStore::new(&target)
        .save(&CommandDatabase::empty())
        .expect_err("saving over a directory must fail");

    assert!(matches!(error, StorageError::Write { .. }));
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
    assert_eq!(entries, vec![std::ffi::OsString::from("commands.json")]);
}

#[cfg(unix)]
#[test]
fn save_preserves_existing_permission_bits() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("commands.json");
    fs::write(&path, "old").expect("write file");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).expect("set mode");

    CommandStore::new(&path)
        .save(&CommandDatabase::empty())
        .expect("save");

    let mode = fs::metadata(&path).expect("metadata").permissions().mode() & 0o777;
    assert_eq!(mode, 0o640);
}

#[cfg(unix)]
#[test]
fn save_uses_a_regular_default_mode_for_new_files() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("commands.json");

    CommandStore::new(&path)
        .save(&CommandDatabase::empty())
        .expect("save");

    let mode = fs::metadata(&path).expect("metadata").permissions().mode() & 0o777;
    assert_eq!(mode, 0o644);
}

#[test]
fn sample_round_trip_matches_the_loaded_fixture() {
    let dir = tempfile::tempdir().expect("temp dir");
    let target = dir.path().join("commands.json");

    let database = CommandStore::new(golden("sample_commands.json"))
        .load()
        .expect("load sample");
    assert_eq!(database.commands.len(), 23);

    CommandStore::new(&target)
        .save(&database)
        .expect("save sample");

    let reloaded = CommandStore::new(&target).load().expect("reload sample");
    let expected = read_json(&golden("sample_loaded.json"));

    let mut root = serde_json::Map::new();
    root.insert(
        "categories".to_string(),
        Value::Array(
            reloaded
                .categories
                .iter()
                .cloned()
                .map(Value::String)
                .collect(),
        ),
    );
    root.insert(
        "commands".to_string(),
        Value::Array(reloaded.commands.iter().map(Command::to_value).collect()),
    );

    assert_eq!(
        serde_json::to_string(&Value::Object(root)).expect("serialize reloaded"),
        serde_json::to_string(&expected).expect("serialize expected")
    );
}

#[test]
fn entries_keep_their_kind_and_keywords_after_a_round_trip() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("commands.json");
    let database = CommandDatabase {
        categories: vec![DEFAULT_CATEGORY.to_string()],
        commands: vec![Command {
            title: "Docs".to_string(),
            category: DEFAULT_CATEGORY.to_string(),
            command: "https://example.com".to_string(),
            kind: Kind::Url,
            keywords: vec!["web".to_string()],
            ..Command::default()
        }],
    };

    let store = CommandStore::new(&path);
    store.save(&database).expect("save");
    let reloaded = store.load().expect("reload");

    assert_eq!(reloaded.commands[0].kind, Kind::Url);
    assert_eq!(reloaded.commands[0].keywords, vec!["web"]);
    assert_eq!(reloaded.commands[0].command, "https://example.com");
}
