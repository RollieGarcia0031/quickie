//! UI-free core logic for Quick Help Center.

#![forbid(unsafe_code)]

pub mod categories;
pub mod model;
pub mod search;
pub mod settings;
pub mod storage;

pub use categories::{CategoryError, CommandDatabase};
pub use model::{commit_entry, Command, EntryDraft, Kind, ModelError, Step, StepKind};
pub use search::{
    match_score, parse_query, ranked_groups, ratio, search_commands, spans, tokenize, word_score,
    Query, SearchIndex,
};
pub use settings::{
    legacy_candidate, resolve_data_file, CategoryTypeaheadMode, Settings, SettingsError,
    SettingsLoad, Source, ThemeMode, SETTINGS_VERSION,
};
pub use storage::{CommandStore, StorageError};
