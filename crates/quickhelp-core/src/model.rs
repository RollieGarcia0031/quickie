//! Data model for one command entry, and the tolerant JSON conversions around it.

use std::collections::HashSet;

use serde_json::{Map, Value};

/// Category used when an entry has no category.
pub const DEFAULT_CATEGORY: &str = "Uncategorized";
/// Title used when an entry has no title.
pub const DEFAULT_TITLE: &str = "Untitled";

/// Keys that describe an entry. Any other key is kept in [`Command::extra`].
const KNOWN_KEYS: [&str; 9] = [
    "category",
    "title",
    "description",
    "command",
    "notes",
    "kind",
    "keywords",
    "tags",
    "steps",
];

/// Whether an entry holds a shell command, a web link, an AI prompt, or a multi-step process.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Kind {
    /// A shell command or snippet.
    #[default]
    Command,
    /// A web link, stored in [`Command::command`].
    Url,
    /// An AI system prompt, stored in [`Command::command`].
    Prompt,
    /// A multi-step process, stored in [`Command::steps`].
    Process,
}

impl Kind {
    /// Returns `true` for [`Kind::Url`].
    pub fn is_url(self) -> bool {
        matches!(self, Kind::Url)
    }

    /// Returns `true` for [`Kind::Prompt`].
    pub fn is_prompt(self) -> bool {
        matches!(self, Kind::Prompt)
    }

    /// Returns `true` for [`Kind::Process`].
    pub fn is_process(self) -> bool {
        matches!(self, Kind::Process)
    }

    /// The text stored under the `kind` key; `"command"` is the default and is not written.
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Command => "command",
            Kind::Url => "url",
            Kind::Prompt => "prompt",
            Kind::Process => "process",
        }
    }
}

/// The type of a single step in a process.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum StepKind {
    /// A shell command step.
    #[default]
    Command,
    /// A text/instruction step.
    Text,
}

impl StepKind {
    /// The text stored under the `kind` key for a step.
    pub fn as_str(self) -> &'static str {
        match self {
            StepKind::Command => "command",
            StepKind::Text => "text",
        }
    }
}

/// A single step in a multi-step process.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Step {
    /// The kind of this step (command or text).
    pub kind: StepKind,
    /// The text content of this step.
    pub text: String,
}

impl Step {
    /// Creates a new command step.
    pub fn command(text: String) -> Self {
        Self {
            kind: StepKind::Command,
            text,
        }
    }

    /// Creates a new text step.
    pub fn text(text: String) -> Self {
        Self {
            kind: StepKind::Text,
            text,
        }
    }
}

/// One entry of the database.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Command {
    /// Never empty after normalization; defaults to `"Untitled"`.
    pub title: String,
    /// Never empty after normalization; defaults to `"Uncategorized"`.
    pub category: String,
    pub description: String,
    /// Shell command, or the URL for [`Kind::Url`] entries, or the prompt for [`Kind::Prompt`] entries.
    /// For [`Kind::Process`] entries this is unused and should be empty.
    pub command: String,
    pub notes: String,
    pub kind: Kind,
    pub keywords: Vec<String>,
    /// Steps for a multi-step process entry.
    pub steps: Vec<Step>,
    /// Unknown keys, in the order they appeared in the file, values untouched.
    pub extra: Map<String, Value>,
}

/// Failure while reading one entry.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ModelError {
    /// The value was not a JSON object, so it cannot describe an entry.
    #[error("Entry is not an object")]
    NotAnObject,
}

/// Collapses all whitespace runs to single spaces and trims the ends.
///
/// This is the comparison-friendly spelling used for category names.
pub fn normalize_name(name: &str) -> String {
    name.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The six text fields that search looks at, borrowed from the entry.
///
/// `tags` is not stored as one string, so [`SearchFields::tags`] joins the
/// keywords only when a caller needs the combined haystack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchFields<'a> {
    pub title: &'a str,
    pub category: &'a str,
    pub description: &'a str,
    /// For regular entries this is a reference to `Command::command`.
    /// For process entries this is an owned String containing joined command steps.
    pub command: Cow<'a, str>,
    pub notes: &'a str,
    pub keywords: &'a [String],
}

impl SearchFields<'_> {
    /// Keywords joined with single spaces, as used by the search haystack.
    pub fn tags(&self) -> String {
        self.keywords.join(" ")
    }
}

use std::borrow::Cow;

/// Raw editor buffers for one entry, before normalization.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryDraft {
    pub title: String,
    pub description: String,
    pub command: String,
    pub notes: String,
    /// Keywords exactly as typed: one comma-separated line.
    pub keywords: String,
    pub kind: Kind,
    /// Steps for a process entry.
    pub steps: Vec<Step>,
}

impl EntryDraft {
    /// Builds editor buffers from a stored entry.
    pub fn from_command(command: &Command) -> Self {
        Self {
            title: command.title.clone(),
            description: command.description.clone(),
            command: command.command.clone(),
            notes: command.notes.clone(),
            keywords: command.keywords.join(", "),
            kind: command.kind,
            steps: command.steps.clone(),
        }
    }
}

/// Applies editor buffers to `entry` using the normalization rules of SPEC 10.6.
///
/// Only the editable fields change; unknown keys in [`Command::extra`] survive.
pub fn commit_entry(entry: &mut Command, draft: &EntryDraft) {
    let title = draft.title.trim();
    entry.title = if title.is_empty() {
        DEFAULT_TITLE.to_string()
    } else {
        title.to_string()
    };

    entry.description = draft.description.trim().to_string();
    entry.command = draft.command.trim().to_string();
    entry.notes = draft.notes.trim().to_string();

    let category = normalize_name(&entry.category);
    entry.category = if category.is_empty() {
        DEFAULT_CATEGORY.to_string()
    } else {
        category
    };

    entry.kind = draft.kind;
    entry.keywords = parse_keywords(&draft.keywords);

    // Normalize steps: trim each, drop empty.
    entry.steps = draft
        .steps
        .iter()
        .map(|s| {
            let trimmed = s.text.trim().to_string();
            Step {
                kind: s.kind,
                text: trimmed,
            }
        })
        .filter(|s| !s.text.is_empty())
        .collect();
}

/// Splits a comma-separated keyword buffer, dropping empties and case duplicates.
fn parse_keywords(buffer: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    for candidate in buffer.split(',') {
        let item = candidate.trim();
        if item.is_empty() {
            continue;
        }
        if seen.insert(item.to_lowercase()) {
            out.push(item.to_string());
        }
    }

    out
}

impl Command {
    /// Builds an entry from a JSON value, applying the tolerant coercions of the file format.
    ///
    /// Returns [`ModelError::NotAnObject`] when the value is not a JSON object.
    pub fn from_value(value: &Value) -> Result<Self, ModelError> {
        let Value::Object(object) = value else {
            return Err(ModelError::NotAnObject);
        };

        let title = {
            let text = as_text(object.get("title"), DEFAULT_TITLE);
            let trimmed = text.trim();
            if trimmed.is_empty() {
                DEFAULT_TITLE.to_string()
            } else {
                trimmed.to_string()
            }
        };

        let category = {
            let normalized = normalize_name(&as_text(object.get("category"), ""));
            if normalized.is_empty() {
                DEFAULT_CATEGORY.to_string()
            } else {
                normalized
            }
        };

        let kind_text = as_text(object.get("kind"), "command").trim().to_lowercase();
        let mut kind = if kind_text == "url" {
            Kind::Url
        } else if kind_text == "prompt" {
            Kind::Prompt
        } else if kind_text == "process" {
            Kind::Process
        } else {
            Kind::Command
        };

        let keywords = merge_keywords(object.get("keywords"), object.get("tags"));

        // Load steps array
        let steps = load_steps(object.get("steps"));

        // If no explicit kind but steps exist, infer Process
        if kind_text == "command" && !steps.is_empty() {
            kind = Kind::Process;
        }

        let extra = object
            .iter()
            .filter(|(key, _)| !KNOWN_KEYS.contains(&key.as_str()))
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();

        Ok(Self {
            title,
            category,
            description: as_text(object.get("description"), ""),
            command: as_text(object.get("command"), ""),
            notes: as_text(object.get("notes"), ""),
            kind,
            keywords,
            steps,
            extra,
        })
    }

    /// Converts an entry back to JSON in the fixed key order used for byte-exact saves.
    pub fn to_value(&self) -> Value {
        let mut out = Map::new();

        let category = normalize_name(&self.category);
        let category = if category.is_empty() {
            DEFAULT_CATEGORY.to_string()
        } else {
            category
        };
        out.insert("category".to_string(), Value::String(category));

        let title = if self.title.is_empty() {
            DEFAULT_TITLE.to_string()
        } else {
            self.title.clone()
        };
        out.insert("title".to_string(), Value::String(title));

        out.insert(
            "description".to_string(),
            Value::String(self.description.clone()),
        );
        out.insert("command".to_string(), Value::String(self.command.clone()));
        out.insert("notes".to_string(), Value::String(self.notes.clone()));

        if self.kind.is_url() || self.kind.is_prompt() || self.kind.is_process() {
            out.insert(
                "kind".to_string(),
                Value::String(self.kind.as_str().to_string()),
            );
        }

        if !self.keywords.is_empty() {
            out.insert(
                "keywords".to_string(),
                Value::Array(self.keywords.iter().cloned().map(Value::String).collect()),
            );
        }

        if !self.steps.is_empty() {
            out.insert(
                "steps".to_string(),
                Value::Array(
                    self.steps
                        .iter()
                        .map(|step| {
                            let mut obj = Map::new();
                            obj.insert(
                                "kind".to_string(),
                                Value::String(step.kind.as_str().to_string()),
                            );
                            obj.insert("text".to_string(), Value::String(step.text.clone()));
                            Value::Object(obj)
                        })
                        .collect(),
                ),
            );
        }

        for (key, value) in &self.extra {
            if !out.contains_key(key) {
                out.insert(key.clone(), value.clone());
            }
        }

        Value::Object(out)
    }

    /// The fields search looks at, in the order of the ranking weights.
    pub fn search_fields(&self) -> SearchFields<'_> {
        // For process entries, fold step text into the command field for searching
        let command: Cow<'_, str> = if self.kind.is_process() {
            let joined = self
                .steps
                .iter()
                .filter(|s| s.kind == StepKind::Command)
                .map(|s| s.text.as_str())
                .collect::<Vec<_>>()
                .join("\n");
            Cow::Owned(joined)
        } else {
            Cow::Borrowed(&self.command)
        };

        SearchFields {
            title: &self.title,
            category: &self.category,
            description: &self.description,
            command,
            notes: &self.notes,
            keywords: &self.keywords,
        }
    }
}

/// Loads steps from a JSON value with tolerant coercions.
fn load_steps(value: Option<&Value>) -> Vec<Step> {
    let Some(value) = value else {
        return Vec::new();
    };

    match value {
        Value::Array(items) => items.iter().filter_map(load_step).collect(),
        // Non-array value: treat as a single command step
        _ => load_step(value).into_iter().collect(),
    }
}

/// Loads a single step from a JSON value.
fn load_step(value: &Value) -> Option<Step> {
    match value {
        Value::String(text) => {
            let trimmed = text.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(Step::command(trimmed.to_string()))
            }
        }
        Value::Object(obj) => {
            let kind_text = as_text(obj.get("kind"), "command").trim().to_lowercase();
            let kind = if kind_text == "text" {
                StepKind::Text
            } else {
                StepKind::Command
            };
            let text = as_text(obj.get("text"), "").trim().to_string();
            if text.is_empty() {
                None
            } else {
                Some(Step { kind, text })
            }
        }
        // Other types (number, bool, etc.): coerce to text and treat as command
        _ => {
            let text = as_text(Some(value), "").trim().to_string();
            if text.is_empty() {
                None
            } else {
                Some(Step::command(text))
            }
        }
    }
}

/// Converts one JSON value to text, using `default` for missing or null values.
///
/// Numbers and booleans use their JSON spelling; arrays and objects become compact JSON.
fn as_text(value: Option<&Value>, default: &str) -> String {
    match value {
        None | Some(Value::Null) => default.to_string(),
        Some(Value::String(text)) => text.clone(),
        Some(Value::Bool(flag)) => flag.to_string(),
        Some(Value::Number(number)) => number.to_string(),
        Some(value @ (Value::Array(_) | Value::Object(_))) => {
            serde_json::to_string(value).unwrap_or_default()
        }
    }
}

/// Merges legacy `tags` and `keywords` sources, deduplicating case-insensitively.
fn merge_keywords(keywords: Option<&Value>, tags: Option<&Value>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    for source in [keywords, tags].into_iter().flatten() {
        let candidates = match source {
            Value::String(text) => text.split(',').map(str::to_string).collect::<Vec<_>>(),
            Value::Array(items) => items
                .iter()
                .map(|item| as_text(Some(item), ""))
                .collect::<Vec<_>>(),
            _ => continue,
        };

        for candidate in candidates {
            let item = candidate.trim();
            if item.is_empty() {
                continue;
            }
            let key = item.to_lowercase();
            if seen.insert(key) {
                out.push(item.to_string());
            }
        }
    }

    out
}
