//! Loading and atomic saving of the `commands.json` database.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};
use tempfile::NamedTempFile;
use thiserror::Error;

use crate::categories::{merge_categories, CommandDatabase};
use crate::model::Command;

/// Failures while reading or writing the database file.
#[derive(Debug, Error)]
pub enum StorageError {
    /// The file could not be read as UTF-8 text.
    #[error("Could not read \"{}\": {source}", path.display())]
    Read {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    /// The file is not valid JSON.
    #[error("\"{}\" is not valid JSON: {source}", path.display())]
    Parse {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
    /// The file is JSON but does not have the database shape.
    #[error("\"{}\" is not a Quick Help database: {detail}", path.display())]
    Shape { path: PathBuf, detail: String },
    /// The file could not be written.
    #[error("Could not write \"{}\": {source}", path.display())]
    Write {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}

/// The database file on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandStore {
    path: PathBuf,
}

impl CommandStore {
    /// A store for the file at `path`; nothing is read or written yet.
    pub fn new(path: impl AsRef<Path>) -> Self {
        Self {
            path: path.as_ref().to_path_buf(),
        }
    }

    /// The file this store reads and writes.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Reads and validates the database file.
    ///
    /// Never writes to the file, so a malformed file stays byte-identical.
    pub fn load(&self) -> Result<CommandDatabase, StorageError> {
        let text = fs::read_to_string(&self.path).map_err(|source| StorageError::Read {
            path: self.path.clone(),
            source,
        })?;
        self.parse(&text)
    }

    /// Loads the database, creating an empty one when the file is missing.
    ///
    /// An existing file that fails to load is returned as an error and left
    /// untouched. Creation never replaces a file that appeared meanwhile; if
    /// another process wins that race, its file is loaded instead.
    pub fn load_or_create(&self) -> Result<CommandDatabase, StorageError> {
        match self.load() {
            Ok(database) => Ok(database),
            Err(StorageError::Read { source, .. }) if source.kind() == io::ErrorKind::NotFound => {
                let database = CommandDatabase::empty();
                let text = self.serialize(&database)?;
                match write_atomic_new(&self.path, text.as_bytes()) {
                    Ok(()) => Ok(database),
                    Err(source) if source.kind() == io::ErrorKind::AlreadyExists => {
                        // Another process created the file first. Never replace
                        // it: report whatever it actually contains.
                        self.load()
                    }
                    Err(source) => Err(StorageError::Write {
                        path: self.path.clone(),
                        source,
                    }),
                }
            }
            Err(error) => Err(error),
        }
    }

    /// Writes the database atomically, normalizing the registry first.
    ///
    /// The caller's database is not modified. On failure the original file is
    /// untouched and the temporary file is removed.
    pub fn save(&self, database: &CommandDatabase) -> Result<(), StorageError> {
        let text = self.serialize(database)?;
        write_atomic(&self.path, text.as_bytes()).map_err(|source| StorageError::Write {
            path: self.path.clone(),
            source,
        })
    }

    /// Atomically creates the database file without replacing an existing path.
    ///
    /// Returns a write error if a file appears at the target before the atomic
    /// creation completes. The caller's database is not modified.
    pub fn save_new(&self, database: &CommandDatabase) -> Result<(), StorageError> {
        let text = self.serialize(database)?;
        write_atomic_new(&self.path, text.as_bytes()).map_err(|source| StorageError::Write {
            path: self.path.clone(),
            source,
        })
    }

    /// Serializes the database exactly as it is written to disk.
    ///
    /// Normalizes a clone, so the caller's database stays unchanged.
    fn serialize(&self, database: &CommandDatabase) -> Result<String, StorageError> {
        let mut commands = database.commands.clone();
        let categories = merge_categories(&database.categories, &mut commands);

        let mut root = Map::new();
        root.insert(
            "categories".to_string(),
            Value::Array(categories.into_iter().map(Value::String).collect()),
        );
        root.insert(
            "commands".to_string(),
            Value::Array(commands.iter().map(Command::to_value).collect()),
        );

        let mut text = serde_json::to_string_pretty(&Value::Object(root)).map_err(|source| {
            StorageError::Write {
                path: self.path.clone(),
                source: io::Error::other(source),
            }
        })?;
        text.push('\n');
        Ok(text)
    }

    fn parse(&self, text: &str) -> Result<CommandDatabase, StorageError> {
        let root: Value = serde_json::from_str(text).map_err(|source| StorageError::Parse {
            path: self.path.clone(),
            source,
        })?;

        let Value::Object(object) = root else {
            return Err(self.shape("the top level must be a JSON object"));
        };

        let entries = match object.get("commands") {
            Some(Value::Array(entries)) => entries,
            Some(_) => return Err(self.shape("\"commands\" must be a list of entries")),
            None => return Err(self.shape("\"commands\" is missing")),
        };

        let stored_categories = match object.get("categories") {
            None => Vec::new(),
            Some(Value::Array(names)) => {
                let mut stored = Vec::with_capacity(names.len());
                for name in names {
                    match name {
                        Value::String(name) => stored.push(name.clone()),
                        _ => return Err(self.shape("\"categories\" must be a list of names")),
                    }
                }
                stored
            }
            Some(_) => return Err(self.shape("\"categories\" must be a list of names")),
        };

        let mut commands = Vec::with_capacity(entries.len());
        for (index, entry) in entries.iter().enumerate() {
            let command = Command::from_value(entry)
                .map_err(|_| self.shape(&format!("entry {} is not an object", index + 1)))?;
            commands.push(command);
        }

        let categories = merge_categories(&stored_categories, &mut commands);
        Ok(CommandDatabase {
            categories,
            commands,
        })
    }

    fn shape(&self, detail: &str) -> StorageError {
        StorageError::Shape {
            path: self.path.clone(),
            detail: detail.to_string(),
        }
    }
}

/// Writes `bytes` to `path` via a temporary file in the same directory.
///
/// Copies the existing file's permission bits, uses `0o644` for new files on
/// Unix, and removes the temporary file when anything fails.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    write_temp(path, bytes, true)
}

/// Like [`write_atomic`], but fails with [`io::ErrorKind::AlreadyExists`]
/// instead of replacing a file that is already at `path`.
fn write_atomic_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    write_temp(path, bytes, false)
}

fn write_temp(path: &Path, bytes: &[u8], overwrite: bool) -> io::Result<()> {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;

    let mut temp = NamedTempFile::new_in(parent)?;
    {
        let file = temp.as_file_mut();
        file.write_all(bytes)?;
        file.flush()?;
        file.sync_all()?;
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        let mode = fs::metadata(path)
            .map(|metadata| metadata.permissions().mode() & 0o7777)
            .unwrap_or(0o644);
        temp.as_file()
            .set_permissions(fs::Permissions::from_mode(mode))?;
    }

    if overwrite {
        temp.persist(path).map_err(|error| error.error)?;
    } else {
        temp.persist_noclobber(path).map_err(|error| error.error)?;
    }
    Ok(())
}
