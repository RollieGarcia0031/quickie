//! Unit tests for the category registry rules.

use quickhelp_core::categories::{
    add_category, category_key, commands_in, count_commands, delete_category, find_name,
    merge_categories, move_category, next_selection_after_delete, rename_category, same_category,
    swap_within_category, validate_new_name, CategoryError, CommandDatabase,
};
use quickhelp_core::model::DEFAULT_CATEGORY;
use quickhelp_core::{commit_entry, Command, CommandStore, EntryDraft, Kind};

fn names(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| item.to_string()).collect()
}

fn entry(category: &str) -> Command {
    Command {
        category: category.to_string(),
        ..Command::default()
    }
}

fn spellings(commands: &[Command]) -> Vec<&str> {
    commands
        .iter()
        .map(|command| command.category.as_str())
        .collect()
}

#[test]
fn find_name_ignores_case_and_whitespace() {
    let categories = names(&["My Cat", "Git"]);

    assert_eq!(find_name(&categories, "  my\tcat "), Some("My Cat"));
    assert_eq!(find_name(&categories, "GIT"), Some("Git"));
    assert_eq!(find_name(&categories, "nope"), None);
    assert_eq!(find_name(&[], "anything"), None);
}

#[test]
fn category_keys_and_same_category() {
    assert_eq!(category_key("  My   Cat "), "my cat");
    assert!(same_category("MY CAT", "my  cat"));
    assert!(!same_category("cat", "cats"));
}

#[test]
fn validate_new_name_messages_and_normalization() {
    let categories = names(&["Git", "Web"]);

    assert_eq!(
        validate_new_name("   ", &categories, None),
        Err(CategoryError::EmptyName)
    );
    assert_eq!(
        validate_new_name("git", &categories, None),
        Err(CategoryError::Duplicate("Git".to_string()))
    );
    assert_eq!(
        validate_new_name("  New   Name ", &categories, None).as_deref(),
        Ok("New Name")
    );
}

#[test]
fn validate_new_name_allows_case_only_rename_of_the_current_entry() {
    let categories = names(&["Git", "Web"]);

    assert_eq!(
        validate_new_name("GIT", &categories, Some("Git")).as_deref(),
        Ok("GIT")
    );
    assert_eq!(
        validate_new_name("web", &categories, Some("Git")),
        Err(CategoryError::Duplicate("Web".to_string()))
    );
}

#[test]
fn error_messages_are_exact() {
    assert_eq!(
        CategoryError::EmptyName.to_string(),
        "Category name cannot be empty."
    );
    assert_eq!(
        CategoryError::Duplicate("Git".to_string()).to_string(),
        "Category \"Git\" already exists."
    );
    assert_eq!(
        CategoryError::NotFound("Nope".to_string()).to_string(),
        "Category \"Nope\" does not exist."
    );
    assert_eq!(
        CategoryError::CannotDelete(DEFAULT_CATEGORY.to_string()).to_string(),
        "\"Uncategorized\" cannot be deleted."
    );
}

#[test]
fn add_category_appends_normalized_name_and_rejects_duplicates() {
    let mut categories = names(&["Git"]);

    assert_eq!(
        add_category(&mut categories, "  Web  ").as_deref(),
        Ok("Web")
    );
    assert_eq!(categories, names(&["Git", "Web"]));

    assert_eq!(
        add_category(&mut categories, "WEB"),
        Err(CategoryError::Duplicate("Web".to_string()))
    );
    assert_eq!(categories, names(&["Git", "Web"]));
}

#[test]
fn merge_categories_backfills_and_rewrites_registry_spelling() {
    let stored = names(&["B", "A"]);
    let mut commands = vec![entry("a"), entry("b")];

    let merged = merge_categories(&stored, &mut commands);

    assert_eq!(merged, names(&["B", "A", "Uncategorized"]));
    assert_eq!(spellings(&commands), vec!["A", "B"]);
}

#[test]
fn merge_categories_dedupes_normalizes_and_drops_blanks() {
    let stored = names(&[" Git ", "git", "", "   ", "Web", "GIT"]);
    let mut commands = Vec::new();

    let merged = merge_categories(&stored, &mut commands);

    assert_eq!(merged, names(&["Git", "Web", "Uncategorized"]));
}

#[test]
fn merge_categories_appends_categories_used_only_by_entries() {
    let stored = names(&["Zed"]);
    let mut commands = vec![entry("alpha"), entry("Zed"), entry("alpha"), entry("")];

    let merged = merge_categories(&stored, &mut commands);

    assert_eq!(merged, names(&["Zed", "alpha", "Uncategorized"]));
    assert_eq!(
        spellings(&commands),
        vec!["alpha", "Zed", "alpha", "Uncategorized"]
    );
}

#[test]
fn merge_categories_keeps_uncategorized_in_place() {
    let stored = names(&["uncategorized", "One"]);
    let mut commands = vec![entry("")];

    let merged = merge_categories(&stored, &mut commands);

    assert_eq!(merged, names(&["uncategorized", "One"]));
    assert_eq!(spellings(&commands), vec!["uncategorized"]);
}

#[test]
fn merge_categories_appends_missing_fallback_after_blank_entries() {
    let stored = names(&["A"]);
    let mut commands = vec![entry(""), entry("Video")];

    let merged = merge_categories(&stored, &mut commands);

    assert_eq!(merged, names(&["A", "Video", DEFAULT_CATEGORY]));
    assert_eq!(spellings(&commands), vec![DEFAULT_CATEGORY, "Video"]);
}

#[test]
fn merge_categories_defers_explicit_uncategorized_entries_too() {
    let stored = names(&[]);
    let mut commands = vec![entry("uncategorized"), entry("Video")];

    let merged = merge_categories(&stored, &mut commands);

    assert_eq!(merged, names(&["Video", DEFAULT_CATEGORY]));
    assert_eq!(spellings(&commands), vec![DEFAULT_CATEGORY, "Video"]);
}

#[test]
fn merge_categories_keeps_existing_fallback_position_and_spelling() {
    let stored = names(&["uncategorized", "One"]);
    let mut commands = vec![entry(""), entry("Two")];

    let merged = merge_categories(&stored, &mut commands);

    assert_eq!(merged, names(&["uncategorized", "One", "Two"]));
    assert_eq!(spellings(&commands), vec!["uncategorized", "Two"]);
}

#[test]
fn commands_in_and_count_use_the_comparison_key() {
    let commands = vec![
        entry("Git"),
        entry("Web"),
        entry("git "),
        entry(DEFAULT_CATEGORY),
    ];

    assert_eq!(commands_in(&commands, " GIT"), vec![0, 2]);
    assert_eq!(commands_in(&commands, "web"), vec![1]);
    assert_eq!(commands_in(&commands, "missing"), Vec::<usize>::new());
    assert_eq!(count_commands(&commands, "git"), 2);
    assert_eq!(count_commands(&commands, "missing"), 0);
}

#[test]
fn delete_category_moves_entries_and_returns_the_fallback_spelling() {
    let mut categories = names(&["Git", "Web", DEFAULT_CATEGORY]);
    let mut commands = vec![entry("git"), entry("Web"), entry("Git")];

    let fallback = delete_category(&mut categories, &mut commands, "GIT", DEFAULT_CATEGORY);

    assert_eq!(fallback.as_deref(), Ok(DEFAULT_CATEGORY));
    assert_eq!(categories, names(&["Web", DEFAULT_CATEGORY]));
    assert_eq!(
        spellings(&commands),
        vec![DEFAULT_CATEGORY, "Web", DEFAULT_CATEGORY]
    );
}

#[test]
fn delete_category_appends_the_fallback_when_missing() {
    let mut categories = names(&["Git", "Web"]);
    let mut commands = vec![entry("Git")];

    let fallback = delete_category(&mut categories, &mut commands, "Git", DEFAULT_CATEGORY);

    assert_eq!(fallback.as_deref(), Ok(DEFAULT_CATEGORY));
    assert_eq!(categories, names(&["Web", DEFAULT_CATEGORY]));
    assert_eq!(spellings(&commands), vec![DEFAULT_CATEGORY]);
}

#[test]
fn delete_category_keeps_the_existing_fallback_spelling() {
    let mut categories = names(&["Git", "uncategorized"]);
    let mut commands = vec![entry("Git"), entry("Uncategorized")];

    let fallback = delete_category(&mut categories, &mut commands, "Git", DEFAULT_CATEGORY);

    assert_eq!(fallback.as_deref(), Ok("uncategorized"));
    assert_eq!(categories, names(&["uncategorized"]));
    // Only entries of the removed category move; entries already in the
    // fallback keep their spelling until the next merge/normalize pass.
    assert_eq!(spellings(&commands), vec!["uncategorized", "Uncategorized"]);
}

#[test]
fn delete_category_errors_for_unknown_and_fallback_names() {
    let mut categories = names(&["Git", DEFAULT_CATEGORY]);
    let mut commands = vec![entry("Git"), entry(DEFAULT_CATEGORY)];
    let original_categories = categories.clone();
    let original_commands = commands.clone();

    assert_eq!(
        delete_category(&mut categories, &mut commands, "Nope", DEFAULT_CATEGORY),
        Err(CategoryError::NotFound("Nope".to_string()))
    );
    assert_eq!(
        delete_category(
            &mut categories,
            &mut commands,
            "UNCATEGORIZED",
            DEFAULT_CATEGORY
        ),
        Err(CategoryError::CannotDelete(DEFAULT_CATEGORY.to_string()))
    );

    assert_eq!(categories, original_categories);
    assert_eq!(commands, original_commands);
}

#[test]
fn move_category_swaps_neighbors_and_reports_out_of_range() {
    let mut categories = names(&["A", "B", "C"]);

    assert!(move_category(&mut categories, "B", -1));
    assert_eq!(categories, names(&["B", "A", "C"]));

    assert!(move_category(&mut categories, "b", 1));
    assert_eq!(categories, names(&["A", "B", "C"]));

    assert!(!move_category(&mut categories, "A", -1));
    assert!(!move_category(&mut categories, "C", 1));
    assert!(!move_category(&mut categories, "Nope", 1));
    assert_eq!(categories, names(&["A", "B", "C"]));
}

#[test]
fn move_category_swaps_with_the_visible_neighbor() {
    let mut categories = names(&["A", "B", "C"]);

    assert!(move_category(&mut categories, "A", 1));

    assert_eq!(categories, names(&["B", "A", "C"]));
}

#[test]
fn move_category_rejects_overflowing_deltas() {
    let mut categories = names(&["A", "B", "C"]);

    assert!(!move_category(&mut categories, "B", isize::MAX));
    assert!(!move_category(&mut categories, "B", isize::MIN));
    assert_eq!(categories, names(&["A", "B", "C"]));

    // Valid adjacent swaps still work after the rejected deltas.
    assert!(move_category(&mut categories, "B", 1));
    assert_eq!(categories, names(&["A", "C", "B"]));
}

#[test]
fn rename_category_replaces_in_place_and_repoints_entries() {
    let mut categories = names(&["Git", "Web"]);
    let mut commands = vec![entry("git"), entry("Web")];

    let renamed = rename_category(
        &mut categories,
        &mut commands,
        "GIT",
        "  Version   Control ",
    );

    assert_eq!(renamed.as_deref(), Ok("Version Control"));
    assert_eq!(categories, names(&["Version Control", "Web"]));
    assert_eq!(spellings(&commands), vec!["Version Control", "Web"]);
}

#[test]
fn rename_category_allows_case_only_renames() {
    let mut categories = names(&["Git", "Web"]);
    let mut commands = vec![entry("Git")];

    let renamed = rename_category(&mut categories, &mut commands, "git", "GIT");

    assert_eq!(renamed.as_deref(), Ok("GIT"));
    assert_eq!(categories, names(&["GIT", "Web"]));
    assert_eq!(spellings(&commands), vec!["GIT"]);
}

#[test]
fn rename_category_errors_leave_the_database_unchanged() {
    let mut categories = names(&["Git", "Web"]);
    let mut commands = vec![entry("Git"), entry("Web")];
    let original_categories = categories.clone();
    let original_commands = commands.clone();

    assert_eq!(
        rename_category(&mut categories, &mut commands, "Nope", "X"),
        Err(CategoryError::NotFound("Nope".to_string()))
    );
    assert_eq!(
        rename_category(&mut categories, &mut commands, "Git", "web"),
        Err(CategoryError::Duplicate("Web".to_string()))
    );

    assert_eq!(categories, original_categories);
    assert_eq!(commands, original_commands);
}

#[test]
fn command_database_defaults_to_the_empty_database() {
    let database = CommandDatabase::default();

    assert_eq!(database.categories, names(&[DEFAULT_CATEGORY]));
    assert!(database.commands.is_empty());
}

#[test]
fn command_database_normalize_repairs_registry_and_entries() {
    let mut database = CommandDatabase {
        categories: names(&[" b ", "A"]),
        commands: vec![entry("a"), entry("")],
    };

    database.normalize();

    assert_eq!(database.categories, names(&["b", "A", DEFAULT_CATEGORY]));
    assert_eq!(spellings(&database.commands), vec!["A", DEFAULT_CATEGORY]);
}

fn titled(category: &str, title: &str) -> Command {
    Command {
        category: category.to_string(),
        title: title.to_string(),
        ..Command::default()
    }
}

fn titles_in<'a>(commands: &'a [Command], category: &str) -> Vec<&'a str> {
    commands
        .iter()
        .filter(|command| same_category(&command.category, category))
        .map(|command| command.title.as_str())
        .collect()
}

#[test]
fn swap_within_category_reorders_only_its_entries() {
    let mut commands = vec![
        titled("Video", "A"),
        titled("Git", "G1"),
        titled("Video", "B"),
        titled("Video", "C"),
        titled("Git", "G2"),
    ];

    assert!(swap_within_category(&mut commands, "VIDEO", 0, 2));

    let all: Vec<&str> = commands.iter().map(|c| c.title.as_str()).collect();
    assert_eq!(all, vec!["B", "G1", "A", "C", "G2"]);
    assert_eq!(titles_in(&commands, "Video"), vec!["B", "A", "C"]);
    assert_eq!(titles_in(&commands, "Git"), vec!["G1", "G2"]);
}

#[test]
fn swap_within_category_rejects_invalid_positions() {
    let mut commands = vec![
        titled("Video", "A"),
        titled("Git", "G1"),
        titled("Video", "B"),
    ];

    assert!(!swap_within_category(&mut commands, "Video", 0, 0));
    assert!(!swap_within_category(&mut commands, "Video", 0, 99));
    assert!(!swap_within_category(&mut commands, "Video", 99, 0));
    assert!(!swap_within_category(&mut commands, "Video", 0, 1));
    assert!(!swap_within_category(&mut commands, "Nope", 0, 2));
    assert_eq!(titles_in(&commands, "Video"), vec!["A", "B"]);
}

#[test]
fn next_selection_after_delete_keeps_index_or_falls_back() {
    assert_eq!(next_selection_after_delete(2, 0), Some(0));
    assert_eq!(next_selection_after_delete(2, 1), Some(1));
    assert_eq!(next_selection_after_delete(2, 2), Some(1));
    assert_eq!(next_selection_after_delete(0, 0), None);
}

#[test]
fn edited_entry_with_unknown_keys_survives_save_and_load() {
    let dir = tempfile::tempdir().unwrap();
    let store = CommandStore::new(dir.path().join("commands.json"));

    let mut command = Command {
        category: " Web ".to_string(),
        title: "Old".to_string(),
        description: " old description ".to_string(),
        command: " old command ".to_string(),
        notes: " old notes ".to_string(),
        kind: Kind::Command,
        keywords: vec!["one".to_string()],
        steps: Vec::new(),
        extra: serde_json::Map::from_iter([(
            "x_custom".to_string(),
            serde_json::json!({"keep": true}),
        )]),
    };
    let draft = EntryDraft {
        title: "   ".to_string(),
        description: " new description ".to_string(),
        command: " https://example.com ".to_string(),
        notes: " new notes ".to_string(),
        keywords: "a, A, b,,".to_string(),
        kind: Kind::Url,
        steps: Vec::new(),
    };

    commit_entry(&mut command, &draft);
    assert_eq!(command.title, "Untitled");
    assert_eq!(command.category, "Web");
    assert_eq!(command.keywords, vec!["a", "b"]);

    let database = CommandDatabase {
        categories: names(&["Web", DEFAULT_CATEGORY]),
        commands: vec![command],
    };
    store.save(&database).unwrap();

    let loaded = store.load().unwrap();
    let reloaded = &loaded.commands[0];
    assert_eq!(reloaded.title, "Untitled");
    assert_eq!(reloaded.category, "Web");
    assert_eq!(reloaded.description, "new description");
    assert_eq!(reloaded.command, "https://example.com");
    assert_eq!(reloaded.notes, "new notes");
    assert_eq!(reloaded.keywords, vec!["a", "b"]);
    assert_eq!(reloaded.kind, Kind::Url);
    assert_eq!(
        reloaded.extra.get("x_custom"),
        Some(&serde_json::json!({"keep": true}))
    );
}
