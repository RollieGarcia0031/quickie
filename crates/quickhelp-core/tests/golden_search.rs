//! Golden fixtures and unit tests for query parsing, scoring, ranking and groups.
//!
//! Span tests live in `golden_spans.rs`.

use std::fs;
use std::path::{Path, PathBuf};

use quickhelp_core::model::Command;
use quickhelp_core::search::{
    match_score, parse_query, ranked_groups, search_commands, spans, tokenize, SearchIndex,
};
use serde_json::{json, Value};

const GOLDEN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../golden");

fn golden(name: &str) -> PathBuf {
    Path::new(GOLDEN).join(name)
}

fn sample_commands() -> Vec<Command> {
    let loaded = fs::read_to_string(golden("sample_loaded.json")).expect("read loaded");
    let loaded: Value = serde_json::from_str(&loaded).expect("parse loaded");
    let commands: Vec<Command> = loaded["commands"]
        .as_array()
        .expect("commands array")
        .iter()
        .map(|entry| Command::from_value(entry).expect("command entry"))
        .collect();
    assert_eq!(commands.len(), 23, "sample entry count");
    commands
}

fn sample_categories() -> Vec<String> {
    let loaded = fs::read_to_string(golden("sample_loaded.json")).expect("read loaded");
    let loaded: Value = serde_json::from_str(&loaded).expect("parse loaded");
    loaded["categories"]
        .as_array()
        .expect("categories array")
        .iter()
        .map(|entry| entry.as_str().expect("category").to_string())
        .collect()
}

fn golden_cases() -> Value {
    let text = fs::read_to_string(golden("search_cases.json")).expect("read golden");
    let root: Value = serde_json::from_str(&text).expect("parse golden");
    assert_eq!(
        root["cases"].as_array().expect("cases array").len(),
        90,
        "golden case count"
    );
    root
}

fn command(title: &str, category: &str) -> Command {
    Command::from_value(&json!({ "title": title, "category": category })).expect("command")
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
    let root = golden_cases();
    let cases = root["cases"].as_array().expect("cases array");
    let commands = sample_commands();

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
fn golden_orders_and_groups() {
    let root = golden_cases();
    let cases = root["cases"].as_array().expect("cases array");
    let commands = sample_commands();
    let categories = sample_categories();

    for case in cases {
        let raw = case["query"].as_str().expect("query");
        let query = parse_query(raw);

        let ranked = search_commands(&commands, &query);
        let expected_order: Vec<usize> = case["results"]
            .as_array()
            .expect("results")
            .iter()
            .map(|result| result["index"].as_u64().expect("index") as usize)
            .collect();
        assert_eq!(ranked, expected_order, "order for {raw:?}");

        let grouped = ranked_groups(&commands, &ranked, &categories);
        let expected_groups: Vec<(String, Vec<usize>)> = case["groups"]
            .as_array()
            .expect("groups")
            .iter()
            .map(|group| {
                let pair = group.as_array().expect("group pair");
                let name = pair[0].as_str().expect("group name").to_string();
                let indices = pair[1]
                    .as_array()
                    .expect("group indices")
                    .iter()
                    .map(|index| index.as_u64().expect("group index") as usize)
                    .collect();
                (name, indices)
            })
            .collect();
        assert_eq!(grouped, expected_groups, "groups for {raw:?}");
    }
}

#[test]
fn search_index_matches_the_naive_path() {
    let root = golden_cases();
    let cases = root["cases"].as_array().expect("cases array");
    let commands = sample_commands();
    let index = SearchIndex::new(&commands);
    assert_eq!(index.len(), commands.len());
    assert!(!index.is_empty());

    for case in cases {
        let raw = case["query"].as_str().expect("query");
        let query = parse_query(raw);

        let naive = search_commands(&commands, &query);
        assert_eq!(
            index.search(&commands, &query),
            naive,
            "index order for {raw:?}"
        );

        for (entry, command) in commands.iter().enumerate() {
            let expected = match_score(command, &query);
            let got = index.match_score(&commands, entry, &query);
            assert!(
                (got - expected).abs() <= 1e-12,
                "index score for {raw:?} at {entry}: got {got}, expected {expected}"
            );
        }
    }
}

#[test]
fn search_and_spans_survive_arbitrary_unicode() {
    let commands = sample_commands();
    let index = SearchIndex::new(&commands);
    const CHARS: &[char] = &[
        'a', 'Z', '0', ' ', '"', '\'', ':', '/', '\\', '(', ')', '?', '.', '*', '[', ']', '{', '}',
        '|', '^', '$', '+', '-', 'é', 'ß', 'İ', '🔥', '\u{301}', '\n', '\t', '中', '\u{0}',
    ];
    const TEXTS: &[&str] = &[
        "",
        "Merge video and audio",
        "Café 🔥 résumé",
        "line\none\ttwo",
        "ababab",
    ];

    struct Rng(u64);

    impl Rng {
        fn next(&mut self) -> usize {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (self.0 >> 33) as usize
        }

        fn text(&mut self, max_len: usize) -> String {
            let len = self.next() % (max_len + 1);
            (0..len).map(|_| CHARS[self.next() % CHARS.len()]).collect()
        }
    }

    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    for _ in 0..400 {
        let raw = rng.text(24);
        let query = parse_query(&raw);

        let naive = search_commands(&commands, &query);
        assert_eq!(
            index.search(&commands, &query),
            naive,
            "index order for {raw:?}"
        );

        let random_text = rng.text(40);
        for text in TEXTS
            .iter()
            .copied()
            .chain(std::iter::once(random_text.as_str()))
        {
            let mut previous_end = 0;
            for (start, end) in spans(text, &query) {
                assert!(start < end, "empty span for {raw:?} in {text:?}");
                assert!(
                    text.is_char_boundary(start) && text.is_char_boundary(end),
                    "byte boundary for {raw:?} in {text:?}"
                );
                assert!(
                    start >= previous_end,
                    "overlapping spans for {raw:?} in {text:?}"
                );
                previous_end = end;
            }
        }
    }
}

#[test]
fn ranked_groups_order_by_best_rank() {
    let commands = vec![
        command("one", "Beta"),
        command("two", "Alpha"),
        command("three", "Beta"),
        command("four", "Gamma"),
    ];
    let groups = ranked_groups(
        &commands,
        &[1, 0, 2],
        &["Alpha".to_string(), "Beta".to_string(), "Gamma".to_string()],
    );
    assert_eq!(
        groups,
        vec![
            ("Alpha".to_string(), vec![1]),
            ("Beta".to_string(), vec![0, 2]),
        ]
    );
}

#[test]
fn ranked_groups_append_unknown_categories() {
    let commands = vec![command("one", "Zeta"), command("two", "Alpha")];
    let groups = ranked_groups(&commands, &[0, 1], &["Alpha".to_string()]);
    assert_eq!(
        groups,
        vec![
            ("Zeta".to_string(), vec![0]),
            ("Alpha".to_string(), vec![1]),
        ]
    );
}

#[test]
fn ranked_groups_reuse_the_registry_spelling() {
    let commands = vec![command("one", "alpha")];
    let groups = ranked_groups(&commands, &[0], &["Alpha".to_string()]);
    assert_eq!(groups, vec![("Alpha".to_string(), vec![0])]);
}

#[test]
fn ranked_groups_ignore_out_of_range_indices() {
    let commands = vec![command("one", "Alpha")];
    let groups = ranked_groups(&commands, &[7, 0], &["Alpha".to_string()]);
    assert_eq!(groups, vec![("Alpha".to_string(), vec![0])]);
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
