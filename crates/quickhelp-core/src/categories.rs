//! Category registry rules and the in-memory database.

use crate::model::{normalize_name, Command, DEFAULT_CATEGORY};
use thiserror::Error;

/// Failures of the category rules.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CategoryError {
    /// The proposed name was empty after whitespace normalization.
    #[error("Category name cannot be empty.")]
    EmptyName,
    /// Another category already uses the same comparison key.
    #[error("Category \"{0}\" already exists.")]
    Duplicate(String),
    /// No registry entry matches the requested name.
    #[error("Category \"{0}\" does not exist.")]
    NotFound(String),
    /// The fallback category cannot be removed.
    #[error("\"{0}\" cannot be deleted.")]
    CannotDelete(String),
}

/// The database: an ordered category registry plus entries in display order.
#[derive(Debug, Clone, PartialEq)]
pub struct CommandDatabase {
    /// Ordered registry; always contains `"Uncategorized"` after normalization.
    pub categories: Vec<String>,
    /// Entries; order is the display order inside each category.
    pub commands: Vec<Command>,
}

impl Default for CommandDatabase {
    fn default() -> Self {
        Self::empty()
    }
}

impl CommandDatabase {
    /// An empty database whose registry contains only `"Uncategorized"`.
    pub fn empty() -> Self {
        Self {
            categories: vec![DEFAULT_CATEGORY.to_string()],
            commands: Vec::new(),
        }
    }

    /// Normalizes the registry and rewrites entry categories to its spelling.
    pub fn normalize(&mut self) {
        self.categories = merge_categories(&self.categories, &mut self.commands);
    }
}

/// The comparison key of a category name: normalized and lowercased.
pub fn category_key(name: &str) -> String {
    normalize_name(name).to_lowercase()
}

/// Returns `true` when both names describe the same category.
pub fn same_category(left: &str, right: &str) -> bool {
    category_key(left) == category_key(right)
}

/// The first registry spelling that matches `name`, ignoring case and extra whitespace.
pub fn find_name<'a>(categories: &'a [String], name: &str) -> Option<&'a str> {
    let key = category_key(name);
    categories
        .iter()
        .find(|category| category_key(category) == key)
        .map(String::as_str)
}

/// Checks a proposed category name and returns its normalized spelling.
///
/// A name that already exists is accepted when `current` uses the same key,
/// which allows case-only renames.
pub fn validate_new_name(
    name: &str,
    categories: &[String],
    current: Option<&str>,
) -> Result<String, CategoryError> {
    let normalized = normalize_name(name);
    if normalized.is_empty() {
        return Err(CategoryError::EmptyName);
    }

    if let Some(existing) = find_name(categories, &normalized) {
        let is_same_entry = current.is_some_and(|current| same_category(current, existing));
        if !is_same_entry {
            return Err(CategoryError::Duplicate(existing.to_string()));
        }
    }

    Ok(normalized)
}

/// Validates `name`, appends it to the registry, and returns its normalized spelling.
pub fn add_category(categories: &mut Vec<String>, name: &str) -> Result<String, CategoryError> {
    let normalized = validate_new_name(name, categories, None)?;
    categories.push(normalized.clone());
    Ok(normalized)
}

/// Builds the canonical registry from stored names and the entries.
///
/// Stored names are normalized and deduplicated (first spelling wins). Categories
/// used only by entries are appended in entry order, and every entry is rewritten
/// to the registry spelling. A missing `"Uncategorized"` is always appended last,
/// even when an entry with a blank category appears before other new categories.
pub fn merge_categories(stored: &[String], commands: &mut [Command]) -> Vec<String> {
    let mut merged: Vec<String> = Vec::new();

    for name in stored {
        let normalized = normalize_name(name);
        if normalized.is_empty() {
            continue;
        }
        if find_name(&merged, &normalized).is_none() {
            merged.push(normalized);
        }
    }

    for command in commands.iter_mut() {
        let normalized = normalize_name(&command.category);
        let normalized = if normalized.is_empty() {
            DEFAULT_CATEGORY.to_string()
        } else {
            normalized
        };

        // Defer the fallback so a blank-category entry cannot pull it into the
        // middle; it is appended after every other category below.
        if same_category(&normalized, DEFAULT_CATEGORY) {
            command.category = find_name(&merged, DEFAULT_CATEGORY)
                .map(str::to_string)
                .unwrap_or_else(|| DEFAULT_CATEGORY.to_string());
            continue;
        }

        let existing = find_name(&merged, &normalized).map(str::to_string);
        let spelling = match existing {
            Some(spelling) => spelling,
            None => {
                merged.push(normalized.clone());
                normalized
            }
        };
        command.category = spelling;
    }

    if find_name(&merged, DEFAULT_CATEGORY).is_none() {
        merged.push(DEFAULT_CATEGORY.to_string());
    }

    merged
}

/// Indices of the entries in `category`, in stored order.
pub fn commands_in(commands: &[Command], category: &str) -> Vec<usize> {
    let key = category_key(category);
    commands
        .iter()
        .enumerate()
        .filter(|(_, command)| category_key(&command.category) == key)
        .map(|(index, _)| index)
        .collect()
}

/// Swaps two entries of the same category inside the global command vector.
///
/// Display order inside a category follows the global order of its entries, so
/// swapping two of its entries keeps every other category's relative order.
/// Returns `false` for out-of-range indices, equal indices, or entries that do
/// not belong to `category`.
pub fn swap_within_category(
    commands: &mut [Command],
    category: &str,
    first: usize,
    second: usize,
) -> bool {
    if first == second {
        return false;
    }
    let (Some(a), Some(b)) = (commands.get(first), commands.get(second)) else {
        return false;
    };
    if !same_category(&a.category, category) || !same_category(&b.category, category) {
        return false;
    }

    commands.swap(first, second);
    true
}

/// The visible selection after deleting one row.
///
/// Keeps the same visible index, clamps to the previous row when the deleted
/// row was last, and returns `None` when the category is now empty.
pub fn next_selection_after_delete(len_after: usize, deleted_index: usize) -> Option<usize> {
    if len_after == 0 {
        None
    } else {
        Some(deleted_index.min(len_after - 1))
    }
}

/// Number of entries in `category`.
pub fn count_commands(commands: &[Command], category: &str) -> usize {
    let key = category_key(category);
    commands
        .iter()
        .filter(|command| category_key(&command.category) == key)
        .count()
}

/// Deletes a category, moving its entries to `fallback`.
///
/// Returns the fallback's registry spelling. The fallback itself cannot be deleted.
pub fn delete_category(
    categories: &mut Vec<String>,
    commands: &mut [Command],
    name: &str,
    fallback: &str,
) -> Result<String, CategoryError> {
    let found = find_name(categories, name).map(str::to_string);
    let Some(found) = found else {
        return Err(CategoryError::NotFound(name.to_string()));
    };

    if same_category(&found, fallback) {
        return Err(CategoryError::CannotDelete(fallback.to_string()));
    }

    if let Some(index) = categories
        .iter()
        .position(|category| category_key(category) == category_key(&found))
    {
        categories.remove(index);
    }

    let fallback_spelling = match find_name(categories, fallback).map(str::to_string) {
        Some(spelling) => spelling,
        None => {
            let normalized = normalize_name(fallback);
            let normalized = if normalized.is_empty() {
                DEFAULT_CATEGORY.to_string()
            } else {
                normalized
            };
            categories.push(normalized.clone());
            normalized
        }
    };

    let deleted_key = category_key(&found);
    for command in commands.iter_mut() {
        if category_key(&command.category) == deleted_key {
            command.category = fallback_spelling.clone();
        }
    }

    Ok(fallback_spelling)
}

/// Swaps a category with the neighbor `delta` positions away.
///
/// Returns `false` when the category is unknown or the target is out of range.
pub fn move_category(categories: &mut [String], name: &str, delta: isize) -> bool {
    let Some(index) = categories
        .iter()
        .position(|category| same_category(category, name))
    else {
        return false;
    };

    let Ok(index_isize) = isize::try_from(index) else {
        return false;
    };
    let Some(target) = index_isize.checked_add(delta) else {
        return false;
    };
    let Ok(target) = usize::try_from(target) else {
        return false;
    };
    if target >= categories.len() {
        return false;
    }

    categories.swap(index, target);
    true
}

/// Renames a category in place, re-pointing its entries, and returns the new spelling.
pub fn rename_category(
    categories: &mut [String],
    commands: &mut [Command],
    old: &str,
    new: &str,
) -> Result<String, CategoryError> {
    let found = find_name(categories, old).map(str::to_string);
    let Some(found) = found else {
        return Err(CategoryError::NotFound(old.to_string()));
    };

    let normalized = validate_new_name(new, categories, Some(&found))?;

    if let Some(slot) = categories
        .iter_mut()
        .find(|category| same_category(category, &found))
    {
        *slot = normalized.clone();
    }

    let old_key = category_key(&found);
    for command in commands.iter_mut() {
        if category_key(&command.category) == old_key {
            command.category = normalized.clone();
        }
    }

    Ok(normalized)
}
