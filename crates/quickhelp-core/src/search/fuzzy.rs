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

/// Finds the longest common contiguous block inside both ranges.
///
/// A rolling DP row stores the block length ending at each `j`, so every
/// `(i, j)` pair costs constant time instead of rescanning the matching
/// suffix. Ties keep the earliest start in `a`, then the earliest in `b`,
/// matching the reference's scan order exactly.
fn longest_block(
    a: &[char],
    b: &[char],
    alo: usize,
    ahi: usize,
    blo: usize,
    bhi: usize,
) -> (usize, usize, usize) {
    let mut best = (alo, blo, 0);
    if alo >= ahi || blo >= bhi {
        return best;
    }

    let width = bhi - blo;
    let mut previous = vec![0usize; width];
    let mut current = vec![0usize; width];
    for (i_offset, &a_char) in a[alo..ahi].iter().enumerate() {
        let i = alo + i_offset;
        for (j_offset, &b_char) in b[blo..bhi].iter().enumerate() {
            let len = if a_char == b_char {
                let left = if j_offset > 0 {
                    previous[j_offset - 1]
                } else {
                    0
                };
                left + 1
            } else {
                0
            };
            current[j_offset] = len;
            // `>` keeps the first cell in scan order, which is also the
            // earliest block start for a fixed length.
            if len > best.2 {
                best = (i + 1 - len, blo + j_offset + 1 - len, len);
            }
        }
        std::mem::swap(&mut previous, &mut current);
    }
    best
}
