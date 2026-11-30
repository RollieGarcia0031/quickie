//! Query tokenization and parsing (SPEC 7.1).

use regex::{Regex, RegexBuilder};

const SIZE_LIMIT: usize = 1 << 20;
const DFA_SIZE_LIMIT: usize = 1 << 22;

/// A parsed search query.
#[derive(Debug, Clone)]
pub struct Query {
    /// The query text exactly as typed.
    pub raw: String,
    /// Literal words that must all match.
    pub tokens: Vec<String>,
    /// Lowercased `tag:` filters.
    pub tags: Vec<String>,
    /// Compiled regex for `re:` and `/…/flags` queries.
    pub pattern: Option<Regex>,
    /// Applied regex flags in `i`, `m`, `s`, `x` order (informational).
    pub regex_flags: String,
}

impl Query {
    /// Returns `true` when nothing constrains the search.
    pub fn is_empty(&self) -> bool {
        self.tokens.is_empty() && self.tags.is_empty() && self.pattern.is_none()
    }
}

/// Splits `text` into tokens on whitespace, honoring single or double quotes.
///
/// A quote only opens when the current token is empty or ends with `:`, so an
/// apostrophe inside a word stays literal. An unclosed quote is harmless: the
/// rest of the text becomes one token.
pub fn tokenize(text: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;

    for ch in text.chars() {
        if ch == '"' || ch == '\'' {
            let starts = current.is_empty() || current.ends_with(':');
            if quote == Some(ch) {
                quote = None;
            } else if quote.is_none() && starts {
                quote = Some(ch);
            } else {
                current.push(ch);
            }
        } else if ch.is_whitespace() && quote.is_none() {
            if !current.is_empty() {
                tokens.push(std::mem::take(&mut current));
            }
        } else {
            current.push(ch);
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

/// Parses `raw` into words, tags and an optional regex (SPEC 7.1).
///
/// Never panics: malformed regexes, unknown flags and unclosed quotes all fall
/// back to literal search terms.
pub fn parse_query(raw: &str) -> Query {
    let mut tags = Vec::new();
    let mut words = Vec::new();

    for token in tokenize(raw) {
        match tag_of(&token) {
            Some(tag) => {
                if !tag.is_empty() {
                    tags.push(tag);
                }
            }
            None => words.push(token),
        }
    }

    let mut query = Query {
        raw: raw.to_string(),
        tokens: Vec::new(),
        tags,
        pattern: None,
        regex_flags: String::new(),
    };

    if words.is_empty() {
        return query;
    }

    let joined = words.join(" ");
    let mut pattern_text = "";
    let mut flags_text = "";
    let mut slash = false;

    if starts_with_re(&joined) {
        pattern_text = joined[3..].trim();
    } else if let Some(last) = slash_split(&joined) {
        pattern_text = &joined[1..last];
        flags_text = &joined[last + 1..];
        slash = true;
    }

    if !pattern_text.is_empty() || !flags_text.is_empty() {
        if let Some((regex, flags)) = build_regex(pattern_text, flags_text) {
            query.pattern = Some(regex);
            query.regex_flags = flags;
            return query;
        }
        // Malformed pattern or unknown flag: search for the literal text.
        let fallback = if slash { joined.as_str() } else { pattern_text };
        query.tokens = tokenize(fallback);
        return query;
    }

    if starts_with_re(&joined) {
        // A bare `re:` has no pattern and no words.
        return query;
    }

    query.tokens = words;
    query
}

/// Returns the trimmed, lowercased tag of a `tag:` token, if it has one.
///
/// A token that is exactly `tag:` is a normal word, matching the reference.
fn tag_of(token: &str) -> Option<String> {
    let mut chars = token.chars();
    let prefix: String = chars.by_ref().take(4).collect();
    if prefix.to_lowercase() != "tag:" {
        return None;
    }
    let rest: String = chars.collect();
    if rest.is_empty() {
        return None;
    }
    Some(rest.trim().to_lowercase())
}

fn starts_with_re(joined: &str) -> bool {
    joined.chars().take(3).collect::<String>().to_lowercase() == "re:"
}

/// Returns the byte index of the slash that starts the flags, when `joined`
/// uses `/pattern/flags` syntax.
fn slash_split(joined: &str) -> Option<usize> {
    if !joined.starts_with('/') {
        return None;
    }
    let last = joined.rfind('/')?;
    if last == 0 {
        return None;
    }
    joined[last + 1..]
        .chars()
        .all(|ch| ch.is_ascii_lowercase())
        .then_some(last)
}

fn build_regex(pattern_text: &str, flags_text: &str) -> Option<(Regex, String)> {
    let flags = Flags::parse(flags_text)?;
    let mut builder = RegexBuilder::new(pattern_text);
    builder
        .case_insensitive(flags.case_insensitive)
        .multi_line(flags.multi_line)
        .dot_matches_new_line(flags.dot_matches_new_line)
        .ignore_whitespace(flags.ignore_whitespace)
        .size_limit(SIZE_LIMIT)
        .dfa_size_limit(DFA_SIZE_LIMIT);
    let regex = builder.build().ok()?;
    Some((regex, flags.label()))
}

#[derive(Debug, Default, Clone, Copy)]
struct Flags {
    case_insensitive: bool,
    multi_line: bool,
    dot_matches_new_line: bool,
    ignore_whitespace: bool,
}

impl Flags {
    /// Parses slash-query flags, or `None` when one is unknown.
    fn parse(text: &str) -> Option<Self> {
        let mut flags = Self::default();
        for ch in text.to_lowercase().chars() {
            match ch {
                'i' => flags.case_insensitive = true,
                'm' => flags.multi_line = true,
                's' => flags.dot_matches_new_line = true,
                'x' => flags.ignore_whitespace = true,
                _ => return None,
            }
        }
        Some(flags)
    }

    /// The applied flags in the fixture's `i`, `m`, `s`, `x` order.
    fn label(self) -> String {
        let mut label = String::new();
        if self.case_insensitive {
            label.push('i');
        }
        if self.multi_line {
            label.push('m');
        }
        if self.dot_matches_new_line {
            label.push('s');
        }
        if self.ignore_whitespace {
            label.push('x');
        }
        label
    }
}
