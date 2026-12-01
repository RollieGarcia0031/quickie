//! Golden fixtures and unit tests for query parsing (SPEC 7.1).
//!
//! Scoring and span tests are added by T7 and T8.

use std::fs;
use std::path::{Path, PathBuf};

use quickhelp_core::model::Command;
use quickhelp_core::search::score::match_score;
use quickhelp_core::search::{parse_query, tokenize};
use serde_json::Value;

const GOLDEN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../golden");

fn golden(name: &str) -> PathBuf {
    Path::new(GOLDEN).join(name)
}

fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .expect("array")
        .iter()
        .map(|entry| entry.as_str().expect("string").to_string())
        .collect()
}

#[test]
fn golden_parse_cases() {
    let text = fs::read_to_string(golden("search_cases.json")).expect("read golden");
    let root: Value = serde_json::from_str(&text).expect("parse golden");
    let cases = root["cases"].as_array().expect("cases array");
    assert_eq!(cases.len(), 90, "golden case count");

    for case in cases {
        let raw = case["query"].as_str().expect("query");
        let parsed = &case["parsed"];
        let query = parse_query(raw);

        assert_eq!(query.raw, raw, "raw for {raw:?}");
        assert_eq!(
            query.tokens,
            strings(&parsed["tokens"]),
            "tokens for {raw:?}"
        );
        assert_eq!(query.tags, strings(&parsed["tags"]), "tags for {raw:?}");
        assert_eq!(
            query.pattern.as_ref().map(|regex| regex.as_str()),
            parsed["pattern"].as_str(),
            "pattern for {raw:?}"
        );
        assert_eq!(
            query.is_empty(),
            parsed["empty"].as_bool().expect("empty flag"),
            "empty for {raw:?}"
        );

        // `regex_flags` is informational except for slash queries; Python also
        // reports inline flags for `re:(?i)…`, which Rust does not expose.
        if raw.starts_with('/') && parsed["pattern"].as_str().is_some() {
            assert_eq!(
                query.regex_flags,
                parsed["regex_flags"].as_str().expect("regex flags"),
                "regex flags for {raw:?}"
            );
        }
    }
}

#[test]
fn golden_match_scores() {
    let text = fs::read_to_string(golden("search_cases.json")).expect("read golden");
    let root: Value = serde_json::from_str(&text).expect("parse golden");
    let cases = root["cases"].as_array().expect("cases array");
    assert_eq!(cases.len(), 90, "golden case count");

    let loaded = fs::read_to_string(golden("sample_loaded.json")).expect("read loaded");
    let loaded: Value = serde_json::from_str(&loaded).expect("parse loaded");
    let commands: Vec<Command> = loaded["commands"]
        .as_array()
        .expect("commands array")
        .iter()
        .map(|entry| Command::from_value(entry).expect("command entry"))
        .collect();
    assert_eq!(commands.len(), 23, "sample entry count");

    for case in cases {
        let raw = case["query"].as_str().expect("query");
        let query = parse_query(raw);
        for result in case["results"].as_array().expect("results") {
            let index = result["index"].as_u64().expect("index") as usize;
            let expected = result["score"].as_f64().expect("score");
            let got = match_score(&commands[index], &query);
            assert!(
                (got - expected).abs() <= 1e-3,
                "score for {raw:?} at index {index}: got {got}, expected {expected}"
            );
        }
    }
}

#[test]
fn tokenize_keeps_apostrophes_inside_words() {
    assert_eq!(tokenize("don't stop"), vec!["don't", "stop"]);
}

#[test]
fn tokenize_honors_quotes() {
    assert_eq!(
        tokenize("\"quoted phrase\" tail"),
        vec!["quoted phrase", "tail"]
    );
    assert_eq!(tokenize("tag:\"audio files\""), vec!["tag:audio files"]);
    // A quote only opens at the start of a token or right after a colon.
    assert_eq!(tokenize("mid\"quote"), vec!["mid\"quote"]);
}

#[test]
fn unclosed_quotes_do_not_panic() {
    assert_eq!(tokenize("\"unclosed quote"), vec!["unclosed quote"]);
    assert_eq!(
        parse_query("\"unclosed quote").tokens,
        vec!["unclosed quote"]
    );
}

#[test]
fn tag_prefixes_are_detected() {
    let query = parse_query("tag:\"audio files\"");
    assert_eq!(query.tags, vec!["audio files"]);
    assert!(query.tokens.is_empty());

    let query = parse_query("TAG:Docker");
    assert_eq!(query.tags, vec!["docker"]);
    assert!(query.tokens.is_empty());
}

#[test]
fn tag_prefix_needs_more_than_the_prefix() {
    let query = parse_query("tag:");
    assert!(query.tags.is_empty());
    assert_eq!(query.tokens, vec!["tag:"]);
}

#[test]
fn empty_quoted_tag_is_discarded_entirely() {
    let query = parse_query("tag:\"   \"");
    assert!(query.tags.is_empty());
    assert!(query.tokens.is_empty());
    assert!(query.is_empty());
}

#[test]
fn re_queries_compile_and_clear_the_words() {
    let query = parse_query("re:GIT");
    let regex = query.pattern.as_ref().expect("pattern");
    assert_eq!(regex.as_str(), "GIT");
    assert!(query.tokens.is_empty());
    assert!(!query.is_empty());
}

#[test]
fn uppercase_slash_flags_are_literal() {
    let query = parse_query("/foo/I");
    assert!(query.pattern.is_none());
    assert_eq!(query.tokens, vec!["/foo/I"]);
}

#[test]
fn unknown_slash_flags_fall_back_to_the_literal_token() {
    let query = parse_query("/foo/z");
    assert!(query.pattern.is_none());
    assert_eq!(query.tokens, vec!["/foo/z"]);
}

#[test]
fn uncompilable_regexes_fall_back_to_literal() {
    let query = parse_query("re:(");
    assert!(query.pattern.is_none());
    assert_eq!(query.tokens, vec!["("]);

    // Rust's regex has no lookaround, so this is a compile error too.
    let query = parse_query("re:(?=x)");
    assert!(query.pattern.is_none());
    assert_eq!(query.tokens, vec!["(?=x)"]);
}

#[test]
fn fallback_keeps_tags() {
    let query = parse_query("tag:git /foo/z");
    assert_eq!(query.tags, vec!["git"]);
    assert!(query.pattern.is_none());
    assert_eq!(query.tokens, vec!["/foo/z"]);
}

#[test]
fn slash_flags_reach_the_compiled_pattern() {
    let query = parse_query("/GIT/i");
    let regex = query.pattern.as_ref().expect("pattern");
    assert_eq!(regex.as_str(), "GIT");
    assert!(regex.is_match("git"));
    assert_eq!(query.regex_flags, "i");

    let query = parse_query("/a.b/s");
    assert!(query.pattern.as_ref().expect("pattern").is_match("a\nb"));
    assert_eq!(query.regex_flags, "s");

    let query = parse_query("/^Git$/m");
    assert!(query
        .pattern
        .as_ref()
        .expect("pattern")
        .is_match("x\nGit\ny"));
    assert_eq!(query.regex_flags, "m");

    let query = parse_query("/ f f m p e g /x");
    assert!(query.pattern.as_ref().expect("pattern").is_match("ffmpeg"));
    assert_eq!(query.regex_flags, "x");
}

#[test]
fn combined_slash_flags_are_reported_in_order() {
    let query = parse_query("/abc/im");
    assert_eq!(query.regex_flags, "im");
    assert!(query.pattern.as_ref().expect("pattern").is_match("ABC"));
}

#[test]
fn bare_re_prefix_keeps_only_tags() {
    let query = parse_query("re: tag:git");
    assert_eq!(query.tags, vec!["git"]);
    assert!(query.tokens.is_empty());
    assert!(query.pattern.is_none());
    assert!(!query.is_empty());

    let query = parse_query("re:");
    assert!(query.tokens.is_empty());
    assert!(query.tags.is_empty());
    assert!(query.is_empty());
}

#[test]
fn empty_queries_are_empty() {
    assert!(parse_query("").is_empty());
    assert!(parse_query("   \t").is_empty());
}
