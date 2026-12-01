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

/// Literal port of the reference's quadratic block scan, kept as a regression
/// oracle for the rolling-row implementation.
fn naive_ratio(a: &str, b: &str) -> f64 {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    if a.is_empty() && b.is_empty() {
        return 1.0;
    }
    let matched = naive_matched(&a, &b, 0, a.len(), 0, b.len());
    (2.0 * matched as f64) / (a.len() + b.len()) as f64
}

fn naive_matched(a: &[char], b: &[char], alo: usize, ahi: usize, blo: usize, bhi: usize) -> usize {
    let (i, j, k) = naive_block(a, b, alo, ahi, blo, bhi);
    if k == 0 {
        return 0;
    }
    let mut total = k;
    if alo < i && blo < j {
        total += naive_matched(a, b, alo, i, blo, j);
    }
    if i + k < ahi && j + k < bhi {
        total += naive_matched(a, b, i + k, ahi, j + k, bhi);
    }
    total
}

fn naive_block(
    a: &[char],
    b: &[char],
    alo: usize,
    ahi: usize,
    blo: usize,
    bhi: usize,
) -> (usize, usize, usize) {
    let mut best = (alo, blo, 0);
    for i in alo..ahi {
        for j in blo..bhi {
            let mut k = 0;
            while i + k < ahi && j + k < bhi && a[i + k] == b[j + k] {
                k += 1;
            }
            if k > best.2 {
                best = (i, j, k);
            }
        }
    }
    best
}

#[test]
fn ratio_keeps_the_earliest_longest_block_on_ties() {
    assert_eq!(ratio("abab", "baba"), 0.75);
    assert_eq!(ratio("baby", "abab"), 0.75);
    assert_eq!(ratio("ab", "ba"), 0.5);
}

#[test]
fn ratio_matches_the_naive_reference_on_short_strings() {
    struct Rng(u64);

    impl Rng {
        fn next(&mut self) -> usize {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (self.0 >> 33) as usize
        }

        fn word(&mut self, max_len: usize) -> String {
            let len = self.next() % (max_len + 1);
            (0..len).map(|_| ['a', 'b', 'c'][self.next() % 3]).collect()
        }
    }

    let mut rng = Rng(0x2545_f491_4f6c_dd1d);
    for _ in 0..500 {
        let a = rng.word(10);
        let b = rng.word(10);
        assert_eq!(ratio(&a, &b), naive_ratio(&a, &b), "{a:?} vs {b:?}");
    }
}
