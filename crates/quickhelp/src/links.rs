//! URL normalization and scheme allow-list (SPEC 11.3).

/// Normalizes and validates a link target for opening.
///
/// Trims whitespace. If no scheme is present (`://` absent and not `mailto:`),
/// prefixes `https://`. Only `http`, `https`, `mailto`, and `ftp` are allowed.
///
/// Returns `Ok(normalized_url)` or `Err(unsupported_scheme_or_reason)`.
pub fn normalize(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("empty".to_string());
    }

    let lower = trimmed.to_ascii_lowercase();
    let has_authority_scheme = trimmed.contains("://");
    let is_mailto = lower.starts_with("mailto:");
    let has_other_scheme = trimmed
        .split_once(':')
        .map(|(prefix, _)| {
            let mut chars = prefix.chars();
            match chars.next() {
                Some(c) if c.is_ascii_alphabetic() => {
                    chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
                }
                _ => false,
            }
        })
        .unwrap_or(false)
        && !has_authority_scheme;

    let candidate = if has_authority_scheme || is_mailto || has_other_scheme {
        trimmed.to_string()
    } else {
        format!("https://{trimmed}")
    };

    let scheme = if let Some(pos) = candidate.find("://") {
        candidate[..pos].to_ascii_lowercase()
    } else if candidate.to_ascii_lowercase().starts_with("mailto:") {
        "mailto".to_string()
    } else if let Some((prefix, _)) = candidate.split_once(':') {
        prefix.to_ascii_lowercase()
    } else {
        return Err("missing".to_string());
    };

    match scheme.as_str() {
        "http" | "https" | "mailto" | "ftp" => Ok(candidate),
        _ => Err(scheme),
    }
}

#[cfg(test)]
mod tests {
    use super::normalize;

    #[test]
    fn adds_https_when_missing_scheme() {
        assert_eq!(normalize("example.com").unwrap(), "https://example.com");
    }

    #[test]
    fn rejects_javascript_scheme() {
        assert!(normalize("javascript:alert(1)").is_err());
    }

    #[test]
    fn rejects_file_scheme() {
        assert!(normalize("file:///etc/passwd").is_err());
    }

    #[test]
    fn allows_mailto() {
        assert_eq!(normalize("mailto:a@b.c").unwrap(), "mailto:a@b.c");
    }

    #[test]
    fn rejects_empty() {
        assert!(normalize("  ").is_err());
    }
}
