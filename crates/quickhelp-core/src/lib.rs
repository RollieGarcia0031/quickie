//! UI-free core logic for Quick Help Center.

#![forbid(unsafe_code)]

pub mod categories;
pub mod model;
pub mod storage;

pub use categories::{CategoryError, CommandDatabase};
pub use model::{Command, Kind, ModelError};
pub use storage::{CommandStore, StorageError};
