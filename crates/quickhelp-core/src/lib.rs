//! UI-free core logic for Quick Help Center.

#![forbid(unsafe_code)]

pub mod categories;
pub mod model;
pub mod search;
pub mod settings;
pub mod storage;

pub use categories::{CategoryError, CommandDatabase};
pub use model::{Command, Kind, ModelError};
pub use search::{parse_query, tokenize, Query};
pub use settings::{
    legacy_candidate, resolve_data_file, Settings, SettingsError, SettingsLoad, Source,
    SETTINGS_VERSION,
};
pub use storage::{CommandStore, StorageError};
