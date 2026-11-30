//! Word and entry scoring (SPEC 7.3 and 7.4).

use crate::model::Command;
use crate::search::fuzzy::{ratio, FUZZ_MIN_LEN, FUZZ_MIN_RATIO};
use crate::search::query::Query;

/// Weight for a hit in the title.
pub const TITLE_WEIGHT: f64 = 100.0;
/// Weight for a hit in a keyword.
pub const TAGS_WEIGHT: f64 = 70.0;
/// Weight for a hit in the category.
pub const CATEGORY_WEIGHT: f64 = 45.0;
/// Weight for a hit in the description.
pub const DESCRIPTION_WEIGHT: f64 = 30.0;
/// Weight for a hit in the command text.
pub const COMMAND_WEIGHT: f64 = 20.0;
/// Weight for a hit in the notes.
pub const NOTES_WEIGHT: f64 = 10.0;
/// Score added when a regex matches only the joined haystack.
pub const CROSS_FIELD_REGEX_BASELINE: f64 = NOTES_WEIGHT * 0.25;

const TAG_FILTER_BONUS: f64 = 10.0;

/// Scores `needle` against one field (SPEC 7.3).
///
/// Empty inputs score 0; exact, word-start, substring and (optionally) fuzzy
/// matches return fixed fractions of `weight`.
pub fn word_score(text: &str, needle: &str, weight: f64, fuzzy: bool) -> f64 {
    let hay = text.to_lowercase();
    let word = needle.to_lowercase();
    if hay.is_empty() || word.is_empty() {
        return 0.0;
    }
    if hay == word {
        return weight;
    }
    if word_start_hit(&hay, &word) {
        return weight * 0.8;
    }
    if hay.contains(&word) {
        return weight * 0.45;
    }
    if fuzzy && word.chars().count() >= FUZZ_MIN_LEN {
        for candidate in words_of(&hay) {
            if candidate.chars().count() < FUZZ_MIN_LEN - 1 {
                continue;
            }
            if ratio(&word, candidate) >= FUZZ_MIN_RATIO {
                return weight * 0.22;
            }
        }
    }
    0.0
}

/// Scores one command against a parsed query (SPEC 7.4); 0 means no match.
pub fn match_score(command: &Command, query: &Query) -> f64 {
    if query.is_empty() {
        return 0.0;
    }

    let fields = command.search_fields();
    let mut total = 0.0;

    if let Some(pattern) = &query.pattern {
        let tags = fields.tags();
        let mut field_total = 0.0;
        let mut title_matched = false;
        for (matched, weight, is_title) in [
            (pattern.is_match(fields.title), TITLE_WEIGHT, true),
            (pattern.is_match(&tags), TAGS_WEIGHT, false),
            (pattern.is_match(fields.category), CATEGORY_WEIGHT, false),
            (
                pattern.is_match(fields.description),
                DESCRIPTION_WEIGHT,
                false,
            ),
            (pattern.is_match(fields.command), COMMAND_WEIGHT, false),
            (pattern.is_match(fields.notes), NOTES_WEIGHT, false),
        ] {
            if matched {
                field_total += weight * 0.6;
                title_matched |= is_title;
            }
        }

        let haystack = format!(
            "{} {} {} {} {} {}",
            fields.title, fields.category, fields.description, fields.command, fields.notes, tags
        );
        if field_total == 0.0 && !pattern.is_match(&haystack) {
            return 0.0;
        }
        if field_total > 0.0 {
            total += field_total;
            if title_matched {
                total += TITLE_WEIGHT * 0.2;
            }
        } else {
            total += CROSS_FIELD_REGEX_BASELINE;
        }
    }

    for token in &query.tokens {
        let mut best = word_score(fields.title, token, TITLE_WEIGHT, true);
        for keyword in fields.keywords {
            best = best.max(word_score(keyword, token, TAGS_WEIGHT, true));
        }
        best = best.max(word_score(fields.category, token, CATEGORY_WEIGHT, false));
        best = best.max(word_score(
            fields.description,
            token,
            DESCRIPTION_WEIGHT,
            false,
        ));
        best = best.max(word_score(fields.command, token, COMMAND_WEIGHT, false));
        best = best.max(word_score(fields.notes, token, NOTES_WEIGHT, false));
        if best <= 0.0 {
            return 0.0;
        }
        total += best;
    }

    if query.tokens.len() > 1 {
        let phrase = query.tokens.join(" ").to_lowercase();
        if fields.title.to_lowercase().contains(&phrase) {
            total += TITLE_WEIGHT * 0.3;
        } else if fields
            .keywords
            .iter()
            .any(|keyword| keyword.to_lowercase().contains(&phrase))
        {
            total += TAGS_WEIGHT * 0.3;
        }
    }

    for tag in &query.tags {
        if !fields
            .keywords
            .iter()
            .any(|keyword| word_score(keyword, tag, 1.0, true) > 0.0)
        {
            return 0.0;
        }
        total += TAG_FILTER_BONUS;
    }

    total
}

/// Returns `true` when `word` occurs at the start of `hay` or after a
/// non-word character. Overlapping occurrences are scanned one char at a time.
fn word_start_hit(hay: &str, word: &str) -> bool {
    let mut start = 0;
    while start <= hay.len() {
        let Some(offset) = hay[start..].find(word) else {
            return false;
        };
        let index = start + offset;
        if index == 0 {
            return true;
        }
        if hay[..index]
            .chars()
            .next_back()
            .is_some_and(|ch| !is_word(ch))
        {
            return true;
        }
        let Some(ch) = hay[index..].chars().next() else {
            return false;
        };
        start = index + ch.len_utf8();
    }
    false
}

fn is_word(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

/// Maximal runs of word characters in `text`, in order.
fn words_of(text: &str) -> impl Iterator<Item = &str> {
    text.split(|ch: char| !is_word(ch))
        .filter(|word| !word.is_empty())
}
