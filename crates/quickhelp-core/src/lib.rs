//! UI-free core logic for Quick Help Center.

#![forbid(unsafe_code)]

pub mod categories;
pub mod model;

pub use categories::{CategoryError, CommandDatabase};
pub use model::{Command, Kind, ModelError};
