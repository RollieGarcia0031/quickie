//! Ratcliff/Obershelp string similarity (SPEC 7.3).

use std::ops::Range;

/// Minimum [`ratio`] for a fuzzy word match.
pub const FUZZ_MIN_RATIO: f64 = 0.82;
/// Minimum needle length before fuzzy matching runs.
pub const FUZZ_MIN_LEN: usize = 4;

/// Width of the stack buffers for the rolling DP row.
///
/// Word-sized inputs fit; longer slices fall back to heap buffers.
const STACK_WIDTH: usize = 64;

/// Returns the Ratcliff/Obershelp similarity of `a` and `b`, in `0.0..=1.0`.
///
/// This mirrors `difflib.SequenceMatcher(None, a, b).ratio()`: both empty
/// strings are fully similar, and ties between equally long blocks keep the
/// earliest position in `a`, then the earliest in `b`. ASCII inputs compare
/// bytes directly, so fuzzy matching does not allocate character vectors for
/// every candidate word.
pub fn ratio(a: &str, b: &str) -> f64 {
    if a.is_ascii() && b.is_ascii() {
        return ratio_slices(a.as_bytes(), b.as_bytes());
    }
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    ratio_slices(&a, &b)
}

fn ratio_slices<T: PartialEq>(a: &[T], b: &[T]) -> f64 {
    if a.is_empty() && b.is_empty() {
        return 1.0;
    }
    let matched = matched(a, b, 0, a.len(), 0, b.len());
    (2.0 * matched as f64) / (a.len() + b.len()) as f64
}

fn matched<T: PartialEq>(
    a: &[T],
    b: &[T],
    alo: usize,
    ahi: usize,
    blo: usize,
    bhi: usize,
) -> usize {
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
fn longest_block<T: PartialEq>(
    a: &[T],
    b: &[T],
    alo: usize,
    ahi: usize,
    blo: usize,
    bhi: usize,
) -> (usize, usize, usize) {
    if alo >= ahi || blo >= bhi {
        return (alo, blo, 0);
    }

    let width = bhi - blo;
    if width <= STACK_WIDTH {
        let mut previous = [0usize; STACK_WIDTH];
        let mut current = [0usize; STACK_WIDTH];
        longest_block_with(
            a,
            b,
            alo..ahi,
            blo..bhi,
            &mut previous[..width],
            &mut current[..width],
        )
    } else {
        let mut previous = vec![0usize; width];
        let mut current = vec![0usize; width];
        longest_block_with(a, b, alo..ahi, blo..bhi, &mut previous, &mut current)
    }
}

fn longest_block_with<T: PartialEq>(
    a: &[T],
    b: &[T],
    a_range: Range<usize>,
    b_range: Range<usize>,
    previous: &mut [usize],
    current: &mut [usize],
) -> (usize, usize, usize) {
    let mut previous = previous;
    let mut current = current;
    let mut best = (a_range.start, b_range.start, 0);
    let b_slice = &b[b_range.clone()];
    for (i_offset, a_item) in a[a_range.clone()].iter().enumerate() {
        let i = a_range.start + i_offset;
        for (j_offset, b_item) in b_slice.iter().enumerate() {
            let len = if a_item == b_item {
                if j_offset > 0 {
                    previous[j_offset - 1] + 1
                } else {
                    1
                }
            } else {
                0
            };
            current[j_offset] = len;
            // `>` keeps the first cell in scan order, which is also the
            // earliest block start for a fixed length.
            if len > best.2 {
                best = (i + 1 - len, b_range.start + j_offset + 1 - len, len);
            }
        }
        std::mem::swap(&mut previous, &mut current);
    }
    best
}
