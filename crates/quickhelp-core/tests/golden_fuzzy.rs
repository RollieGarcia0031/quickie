//! Golden and unit tests for the fuzzy ratio and word scoring.

use std::fs;
use std::path::{Path, PathBuf};

use quickhelp_core::search::fuzzy::ratio;
use quickhelp_core::search::score::word_score;
use serde_json::Value;

const GOLDEN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../golden");

fn golden(name: &str) -> PathBuf {
    Path::new(GOLDEN).join(name)
}

#[test]
fn golden_ratio_cases() {
    let text = fs::read_to_string(golden("fuzzy_cases.json")).expect("read golden");
    let root: Value = serde_json::from_str(&text).expect("parse golden");
    let cases = root["cases"].as_array().expect("cases array");
    assert_eq!(cases.len(), 30, "golden case count");

    for case in cases {
        let a = case["a"].as_str().expect("a");
        let b = case["b"].as_str().expect("b");
        let expected = case["ratio"].as_f64().expect("ratio");
        let got = ratio(a, b);
        assert!(
            (got - expected).abs() <= 1e-9,
            "ratio({a:?}, {b:?}) = {got}, expected {expected}"
        );
    }
}

#[test]
fn ratio_handles_empty_and_reversed_inputs() {
    assert_eq!(ratio("", ""), 1.0);
    assert_eq!(ratio("a", ""), 0.0);
    assert_eq!(ratio("", "a"), 0.0);
    assert_eq!(ratio("abc", "abc"), 1.0);
    assert_eq!(ratio("abcd", "dcba"), 0.25);
}

#[test]
fn ratio_counts_characters_not_bytes() {
    assert_eq!(ratio("héllo", "héllo"), 1.0);
    assert!((ratio("héllo", "hello") - 0.8).abs() <= 1e-9);
}

#[test]
fn word_score_uses_the_reference_weights() {
    assert_eq!(word_score("Merge video", "merge", 100.0, false), 80.0);
    assert_eq!(word_score("merge", "merge", 100.0, false), 100.0);
    assert_eq!(word_score("remerge", "merge", 100.0, false), 45.0);
}

#[test]
fn word_score_fuzzy_matches_only_when_enabled() {
    assert!((word_score("ffmpeg", "ffmpge", 100.0, true) - 22.0).abs() <= 1e-9);
    assert_eq!(word_score("ffmpeg", "ffmpge", 100.0, false), 0.0);
    // Short needles never go fuzzy.
    assert_eq!(word_score("cab", "ba", 100.0, true), 0.0);
}

#[test]
fn word_start_requires_a_word_boundary() {
    assert_eq!(word_score("merge video", "merge", 100.0, false), 80.0);
    assert_eq!(word_score("re-merge", "merge", 100.0, false), 80.0);
    assert_eq!(word_score("remerge", "merge", 100.0, false), 45.0);
    // `_` counts as a word character, so it does not start a new word.
    assert_eq!(word_score("x_merge", "merge", 100.0, false), 45.0);
    assert_eq!(word_score("xmerge", "merge", 100.0, false), 45.0);
}
