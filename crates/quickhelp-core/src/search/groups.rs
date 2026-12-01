//! Grouping ranked search results by category (SPEC 7.8).

use std::collections::hash_map::Entry;
use std::collections::HashMap;

use crate::categories::category_key;
use crate::model::Command;

/// Groups ranked `indices` by category, best-ranked group first (SPEC 7.8).
///
/// `registry` seeds the group order. A category used only by an entry is
/// appended when first seen and keeps the entry's spelling. Groups keep the
/// ranked order inside them, and out-of-range indices are ignored.
pub fn ranked_groups(
    commands: &[Command],
    indices: &[usize],
    registry: &[String],
) -> Vec<(String, Vec<usize>)> {
    struct Group {
        name: String,
        indices: Vec<usize>,
    }

    let mut order: Vec<String> = Vec::new();
    let mut groups: HashMap<String, Group> = HashMap::new();

    for category in registry {
        let key = category_key(category);
        match groups.entry(key.clone()) {
            Entry::Occupied(mut entry) => {
                entry.insert(Group {
                    name: category.clone(),
                    indices: Vec::new(),
                });
            }
            Entry::Vacant(entry) => {
                order.push(key);
                entry.insert(Group {
                    name: category.clone(),
                    indices: Vec::new(),
                });
            }
        }
    }

    for &index in indices {
        let Some(command) = commands.get(index) else {
            continue;
        };
        let key = category_key(&command.category);
        groups
            .entry(key.clone())
            .or_insert_with(|| {
                order.push(key);
                Group {
                    name: command.category.clone(),
                    indices: Vec::new(),
                }
            })
            .indices
            .push(index);
    }

    let mut best_rank: HashMap<String, usize> = HashMap::new();
    for (rank, &index) in indices.iter().enumerate() {
        if let Some(command) = commands.get(index) {
            best_rank
                .entry(category_key(&command.category))
                .or_insert(rank);
        }
    }

    let mut live: Vec<&String> = order
        .iter()
        .filter(|key| {
            groups
                .get(*key)
                .is_some_and(|group| !group.indices.is_empty())
        })
        .collect();
    live.sort_by_key(|key| best_rank.get(*key).copied().unwrap_or(indices.len()));

    live.into_iter()
        .filter_map(|key| {
            groups
                .get(key)
                .map(|group| (group.name.clone(), group.indices.clone()))
        })
        .collect()
}
