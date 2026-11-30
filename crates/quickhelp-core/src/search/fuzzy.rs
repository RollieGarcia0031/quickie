//! Ratcliff/Obershelp string similarity (SPEC 7.3).

/// Minimum [`ratio`] for a fuzzy word match.
pub const FUZZ_MIN_RATIO: f64 = 0.82;
/// Minimum needle length before fuzzy matching runs.
pub const FUZZ_MIN_LEN: usize = 4;

/// Returns the Ratcliff/Obershelp similarity of `a` and `b`, in `0.0..=1.0`.
///
/// This mirrors `difflib.SequenceMatcher(None, a, b).ratio()`: both empty
/// strings are fully similar, and ties between equally long blocks keep the
/// earliest position in `a`, then the earliest in `b`.
pub fn ratio(a: &str, b: &str) -> f64 {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    if a.is_empty() && b.is_empty() {
        return 1.0;
    }
    let matched = matched(&a, &b, 0, a.len(), 0, b.len());
    (2.0 * matched as f64) / (a.len() + b.len()) as f64
}

fn matched(a: &[char], b: &[char], alo: usize, ahi: usize, blo: usize, bhi: usize) -> usize {
    let (i, j, k) = longest_block(a, b, alo, ahi, blo, bhi);
    if k == 0 {
        return 0;
    }
    let mut total = k;
    if alo < i && blo < j {
        total += matched(a, b, alo, i, blo, j);
    }
    if i + k < ahi && j + k < bhi {
        total += matched(a, b, i + k, ahi, j + k, bhi);
    }
    total
}

fn longest_block(
    a: &[char],
    b: &[char],
    alo: usize,
    ahi: usize,
    blo: usize,
    bhi: usize,
) -> (usize, usize, usize) {
    let mut best = (alo, blo, 0);
    for i in alo..ahi {
        for j in blo..bhi {
            let mut k = 0;
            while i + k < ahi && j + k < bhi && a[i + k] == b[j + k] {
                k += 1;
            }
            if k > best.2 {
                best = (i, j, k);
            }
        }
    }
    best
}
