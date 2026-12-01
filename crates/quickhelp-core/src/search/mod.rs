//! Search engine: parsing, scoring, ranking, grouping and highlight spans.

pub mod fuzzy;
pub mod groups;
pub mod query;
pub mod score;
pub mod spans;

use crate::model::Command;
use score::{literal_score, regex_score};

pub use fuzzy::ratio;
pub use groups::ranked_groups;
pub use query::{parse_query, tokenize, Query};
pub use score::{match_score, word_score};
pub use spans::spans;

/// Ranks command indices for `query` (SPEC 7.5).
///
/// An empty query returns every index in stored order. Otherwise entries with a
/// positive score are sorted by score descending, ties by original index.
pub fn search_commands(commands: &[Command], query: &Query) -> Vec<usize> {
    if query.is_empty() {
        return (0..commands.len()).collect();
    }
    rank(commands.len(), |index| {
        commands
            .get(index)
            .map_or(0.0, |command| match_score(command, query))
    })
}

/// Precomputed lowercase fields for fast literal scoring (SPEC 7.7).
///
/// Build the index once per database load and rebuild it after every edit.
/// Literal queries score the stored fields; regex queries still read the
/// original text, so they are scored through the naive path.
#[derive(Debug, Clone)]
pub struct SearchIndex {
    entries: Vec<IndexedEntry>,
}

#[derive(Debug, Clone)]
struct IndexedEntry {
    title: String,
    category: String,
    description: String,
    command: String,
    notes: String,
    keywords: Vec<String>,
}

impl SearchIndex {
    /// Builds the index for `commands`.
    pub fn new(commands: &[Command]) -> Self {
        let entries = commands
            .iter()
            .map(|command| {
                let fields = command.search_fields();
                IndexedEntry {
                    title: fields.title.to_lowercase(),
                    category: fields.category.to_lowercase(),
                    description: fields.description.to_lowercase(),
                    command: fields.command.to_lowercase(),
                    notes: fields.notes.to_lowercase(),
                    keywords: fields
                        .keywords
                        .iter()
                        .map(|keyword| keyword.to_lowercase())
                        .collect(),
                }
            })
            .collect();
        Self { entries }
    }

    /// Number of indexed entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` when the index holds no entries.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Scores the entry at `index` like [`match_score`].
    ///
    /// `commands` must be the slice this index was built from. A mismatched
    /// length falls back to the naive path instead of panicking.
    pub fn match_score(&self, commands: &[Command], index: usize, query: &Query) -> f64 {
        if query.is_empty() {
            return 0.0;
        }
        let Some(command) = commands.get(index) else {
            return 0.0;
        };
        match (&query.pattern, self.entries.get(index)) {
            (Some(pattern), _) => regex_score(command.search_fields(), pattern, query),
            (None, Some(entry)) => entry.literal_score(query),
            (None, None) => match_score(command, query),
        }
    }

    /// Ranks entries like [`search_commands`], using the precomputed fields.
    ///
    /// `commands` must be the slice this index was built from.
    pub fn search(&self, commands: &[Command], query: &Query) -> Vec<usize> {
        if query.is_empty() {
            return (0..commands.len()).collect();
        }
        rank(commands.len(), |index| {
            self.match_score(commands, index, query)
        })
    }
}

impl IndexedEntry {
    fn literal_score(&self, query: &Query) -> f64 {
        literal_score(
            &self.title,
            &self.category,
            &self.description,
            &self.command,
            &self.notes,
            &self.keywords,
            query,
        )
    }
}

/// Ranks `0..len` by score, keeping only positive scores.
fn rank(len: usize, mut score: impl FnMut(usize) -> f64) -> Vec<usize> {
    let mut ranked: Vec<(f64, usize)> = (0..len)
        .map(|index| (score(index), index))
        .filter(|(value, _)| *value > 0.0)
        .collect();
    ranked.sort_by(|left, right| {
        right
            .0
            .total_cmp(&left.0)
            .then_with(|| left.1.cmp(&right.1))
    });
    ranked.into_iter().map(|(_, index)| index).collect()
}
