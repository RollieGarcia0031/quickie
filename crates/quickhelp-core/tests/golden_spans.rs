//! Golden and unit tests for highlight spans (SPEC 7.6).

use std::fs;
use std::path::{Path, PathBuf};

use quickhelp_core::search::{parse_query, spans};
use serde_json::Value;

const GOLDEN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../golden");

fn golden(name: &str) -> PathBuf {
    Path::new(GOLDEN).join(name)
}

fn char_offset(text: &str, byte: usize) -> usize {
    text[..byte].chars().count()
}

#[test]
fn golden_span_cases() {
    let text = fs::read_to_string(golden("span_cases.json")).expect("read golden");
    let root: Value = serde_json::from_str(&text).expect("parse golden");
    let cases = root["cases"].as_array().expect("cases array");
    assert_eq!(cases.len(), 20, "golden case count");

    for case in cases {
        let text = case["text"].as_str().expect("text");
        let raw = case["query"].as_str().expect("query");
        let expected: Vec<(usize, usize)> = case["spans"]
            .as_array()
            .expect("spans")
            .iter()
            .map(|span| {
                let pair = span.as_array().expect("span pair");
                (
                    pair[0].as_u64().expect("start") as usize,
                    pair[1].as_u64().expect("end") as usize,
                )
            })
            .collect();

        let got: Vec<(usize, usize)> = spans(text, &parse_query(raw))
            .into_iter()
            .map(|(start, end)| {
                assert!(text.is_char_boundary(start), "start boundary in {text:?}");
                assert!(text.is_char_boundary(end), "end boundary in {text:?}");
                (char_offset(text, start), char_offset(text, end))
            })
            .collect();
        assert_eq!(got, expected, "spans for {raw:?} in {text:?}");
    }
}

#[test]
fn spans_merge_touching_and_overlapping_matches() {
    assert_eq!(spans("aaaa", &parse_query("aa")), vec![(0, 4)]);
    assert_eq!(spans("abc abc", &parse_query("b")), vec![(1, 2), (5, 6)]);
}

#[test]
fn spans_ignore_empty_matches_and_tags() {
    assert_eq!(spans("hello", &parse_query("re:^")), Vec::new());
    assert_eq!(spans("one two", &parse_query("tag:one")), Vec::new());
    assert_eq!(spans("one two", &parse_query("one tag:two")), vec![(0, 3)]);
    assert_eq!(spans("", &parse_query("one")), Vec::new());
}

#[test]
fn spans_are_byte_offsets() {
    // `é` is two bytes, so the golden's char offsets (0, 4) become (0, 5).
    assert_eq!(spans("Café wifi", &parse_query("café")), vec![(0, 5)]);
    assert_eq!(
        spans("résumé résumé", &parse_query("résumé")),
        vec![(0, 8), (9, 17)]
    );
}
