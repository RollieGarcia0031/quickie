//! Search engine: parsing, fuzzy similarity and scoring.

pub mod fuzzy;
pub mod query;
pub mod score;

pub use fuzzy::ratio;
pub use query::{parse_query, tokenize, Query};
pub use score::{match_score, word_score};
