//! Highlight spans for search results (SPEC 7.6).

use regex::RegexBuilder;

use crate::search::query::Query;

/// Returns merged highlight spans for `text`, in **byte** offsets.
///
/// Regex queries use their compiled pattern; literal queries match every token
/// case-insensitively. Overlapping or touching spans are merged. Both ends are
/// always on character boundaries, so callers may slice `text` with them.
pub fn spans(text: &str, query: &Query) -> Vec<(usize, usize)> {
    if text.is_empty() {
        return Vec::new();
    }

    let mut ranges = Vec::new();
    if let Some(pattern) = &query.pattern {
        for found in pattern.find_iter(text) {
            if found.end() > found.start() {
                ranges.push((found.start(), found.end()));
            }
        }
    } else {
        for token in query.tokens.iter().filter(|token| !token.is_empty()) {
            let Ok(pattern) = RegexBuilder::new(&regex::escape(token))
                .case_insensitive(true)
                .build()
            else {
                continue;
            };
            for found in pattern.find_iter(text) {
                if found.end() > found.start() {
                    ranges.push((found.start(), found.end()));
                }
            }
        }
    }

    ranges.sort_unstable();
    let mut merged: Vec<(usize, usize)> = Vec::new();
    for (start, end) in ranges {
        match merged.last_mut() {
            Some(last) if start <= last.1 => last.1 = last.1.max(end),
            _ => merged.push((start, end)),
        }
    }
    merged
}
