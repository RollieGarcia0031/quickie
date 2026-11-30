//! Search engine: query parsing first, scoring and spans in later modules.

pub mod query;

pub use query::{parse_query, tokenize, Query};
