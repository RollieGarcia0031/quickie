//! Golden and edge-case tests for the entry model.

use quickhelp_core::model::{
    commit_entry, normalize_name, Command, EntryDraft, Kind, ModelError, DEFAULT_CATEGORY,
};
use serde_json::{json, Value};

const MODEL_CASES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../golden/model_cases.json");

fn golden_cases() -> Value {
    let text = std::fs::read_to_string(MODEL_CASES).expect("read golden/model_cases.json");
    serde_json::from_str(&text).expect("parse golden/model_cases.json")
}

fn from_value(value: &Value) -> Command {
    Command::from_value(value).expect("entry should load")
}

#[test]
fn golden_model_cases_round_trip_with_identical_key_order() {
    let root = golden_cases();
    let cases = root["cases"].as_array().expect("cases array");
    assert!(!cases.is_empty(), "golden cases must not be empty");

    for (index, case) in cases.iter().enumerate() {
        let command = Command::from_value(&case["input"])
            .unwrap_or_else(|error| panic!("case {index}: unexpected error: {error}"));
        let got = command.to_value();
        let expected = &case["output"];

        let got_text = serde_json::to_string(&got).expect("serialize got");
        let expected_text = serde_json::to_string(expected).expect("serialize expected");
        assert_eq!(got_text, expected_text, "case {index}: serialized value");

        let got_keys: Vec<&String> = got.as_object().expect("object").keys().collect();
        let expected_keys: Vec<&String> = expected.as_object().expect("object").keys().collect();
        assert_eq!(got_keys, expected_keys, "case {index}: key order");
    }
}

#[test]
fn booleans_become_lowercase_text() {
    let command = from_value(&json!({ "command": true, "description": false }));
    assert_eq!(command.command, "true");
    assert_eq!(command.description, "false");
}

#[test]
fn nested_values_become_compact_json_text() {
    let command = from_value(&json!({
        "command": { "a": 1, "b": [2, 3] },
        "notes": [1, "two"],
    }));
    assert_eq!(command.command, r#"{"a":1,"b":[2,3]}"#);
    assert_eq!(command.notes, r#"[1,"two"]"#);
}

#[test]
fn tags_are_merged_into_keywords_and_never_kept_in_extra() {
    let command = from_value(&json!({
        "title": "x",
        "tags": "one, TWO",
        "keywords": ["two", " three "],
    }));

    assert_eq!(command.keywords, vec!["two", "three", "one"]);
    assert!(!command.extra.contains_key("tags"));
    assert!(!command.extra.contains_key("keywords"));

    let value = command.to_value();
    assert!(value.get("tags").is_none(), "tags must not be written back");
    assert_eq!(value["keywords"], json!(["two", "three", "one"]));
}

#[test]
fn non_object_entries_are_errors() {
    assert_eq!(
        Command::from_value(&json!("nope")),
        Err(ModelError::NotAnObject)
    );
    assert_eq!(
        Command::from_value(&json!([1, 2])),
        Err(ModelError::NotAnObject)
    );
    assert_eq!(
        Command::from_value(&Value::Null),
        Err(ModelError::NotAnObject)
    );
}

#[test]
fn extra_keys_keep_their_input_order() {
    let command = from_value(&json!({ "zeta": 1, "title": "x", "alpha": 2 }));
    let keys: Vec<&String> = command.extra.keys().collect();
    assert_eq!(keys, vec!["zeta", "alpha"]);

    let keys: Vec<String> = command
        .to_value()
        .as_object()
        .expect("object")
        .keys()
        .cloned()
        .collect();
    assert_eq!(
        keys,
        vec![
            "category",
            "title",
            "description",
            "command",
            "notes",
            "zeta",
            "alpha"
        ]
    );
}

#[test]
fn extra_keys_never_override_known_keys() {
    let mut command = Command {
        title: "Real".to_string(),
        ..Command::default()
    };
    command
        .extra
        .insert("title".to_string(), Value::String("Shadow".to_string()));

    let value = command.to_value();
    assert_eq!(value["title"], "Real");
    let keys: Vec<&String> = value.as_object().expect("object").keys().collect();
    assert_eq!(keys.iter().filter(|key| key.as_str() == "title").count(), 1);
}

#[test]
fn round_trip_is_stable() {
    let first = from_value(&json!({
        "title": "  a  ",
        "category": " some   cat ",
        "kind": "URL",
        "keywords": "a, A, b",
        "keep": { "nested": true },
    }));
    let second = from_value(&first.to_value());
    assert_eq!(first, second);
    assert_eq!(first.to_value(), second.to_value());
}

#[test]
fn defaults_and_normalization() {
    let command = from_value(&json!({ "title": "   ", "category": "  " }));
    assert_eq!(command.title, "Untitled");
    assert_eq!(command.category, DEFAULT_CATEGORY);
    assert_eq!(command.kind, Kind::Command);

    assert_eq!(normalize_name("  a \t b\n c "), "a b c");
    assert_eq!(normalize_name(""), "");
}

#[test]
fn search_fields_expose_the_six_search_texts() {
    let command = from_value(&json!({
        "title": "T",
        "category": "C",
        "description": "D",
        "command": "cmd",
        "notes": "N",
        "keywords": ["one", "two"],
    }));
    let fields = command.search_fields();
    assert_eq!(fields.title, "T");
    assert_eq!(fields.category, "C");
    assert_eq!(fields.description, "D");
    assert_eq!(fields.command, "cmd");
    assert_eq!(fields.notes, "N");
    assert_eq!(fields.tags(), "one two");
}

#[test]
fn editor_commit_normalizes_title_and_keywords() {
    let mut command = Command {
        category: " Web ".to_string(),
        extra: [("x_custom".to_string(), json!("keep"))]
            .into_iter()
            .collect(),
        ..Command::default()
    };
    let draft = EntryDraft {
        title: "   ".to_string(),
        description: "  description  ".to_string(),
        command: "  command  ".to_string(),
        notes: "  notes  ".to_string(),
        keywords: "a, A, b,,".to_string(),
        kind: Kind::Url,
        steps: Vec::new(),
    };

    commit_entry(&mut command, &draft);

    assert_eq!(command.title, "Untitled");
    assert_eq!(command.description, "description");
    assert_eq!(command.command, "command");
    assert_eq!(command.notes, "notes");
    assert_eq!(command.keywords, vec!["a", "b"]);
    assert_eq!(command.kind, Kind::Url);
    assert_eq!(command.category, "Web");
    assert_eq!(command.extra.get("x_custom"), Some(&json!("keep")));
}

#[test]
fn editor_commit_keeps_explicit_titles_and_defaults_empty_category() {
    let mut command = Command::default();
    let draft = EntryDraft {
        title: "  My command  ".to_string(),
        description: String::new(),
        command: String::new(),
        notes: String::new(),
        keywords: String::new(),
        kind: Kind::Command,
        steps: Vec::new(),
    };

    commit_entry(&mut command, &draft);

    assert_eq!(command.title, "My command");
    assert_eq!(command.category, DEFAULT_CATEGORY);
    assert!(command.keywords.is_empty());
    assert_eq!(command.kind, Kind::Command);
}
