//! Shannon entropy of a guess over a candidate pool (paper baseline, uniform weights).

use crate::pattern::{compute_pattern, NUM_PATTERNS};
use crate::words::Word;

/// Shannon entropy (bits) from a histogram of candidates over the 243 patterns.
pub fn entropy_from_counts(counts: &[u32; NUM_PATTERNS], total: u32) -> f64 {
    if total == 0 {
        return 0.0;
    }
    let total_f = total as f64;
    let mut h = 0.0;
    for &c in counts.iter() {
        if c > 0 {
            let p = c as f64 / total_f;
            h -= p * p.log2();
        }
    }
    h
}

/// Expected information (bits) of playing `guess` against a uniform candidate pool.
pub fn entropy_of_guess(guess: &Word, candidates: &[Word]) -> f64 {
    let mut counts = [0u32; NUM_PATTERNS];
    for c in candidates {
        counts[compute_pattern(guess, c).0 as usize] += 1;
    }
    entropy_from_counts(&counts, candidates.len() as u32)
}

/// Uniform entropy from a precomputed matrix row: `row[col]` is the pattern of the guess against
/// the answer at that column. `cand_cols` are the columns of the current candidates.
pub fn entropy_from_row(row: &[u8], cand_cols: &[usize]) -> f64 {
    let mut counts = [0u32; NUM_PATTERNS];
    for &c in cand_cols {
        counts[row[c] as usize] += 1;
    }
    entropy_from_counts(&counts, cand_cols.len() as u32)
}

/// Weighted entropy from a matrix row; `weights` aligns to `cand_cols`.
pub fn weighted_entropy_from_row(row: &[u8], cand_cols: &[usize], weights: &[f64]) -> f64 {
    let mut mass = [0f64; NUM_PATTERNS];
    let mut total = 0.0;
    for (i, &c) in cand_cols.iter().enumerate() {
        mass[row[c] as usize] += weights[i];
        total += weights[i];
    }
    if total <= 0.0 {
        return 0.0;
    }
    let mut h = 0.0;
    for &m in mass.iter() {
        if m > 0.0 {
            let p = m / total;
            h -= p * p.log2();
        }
    }
    h
}

/// Expected information (bits) of `guess` where each candidate carries a prior weight; `P[s]`
/// is the normalized summed weight of the candidates in bucket `s`. `weights` aligns to
/// `candidates`.
pub fn weighted_entropy_of_guess(guess: &Word, candidates: &[Word], weights: &[f64]) -> f64 {
    let mut mass = [0f64; NUM_PATTERNS];
    let mut total = 0.0;
    for (c, &wgt) in candidates.iter().zip(weights.iter()) {
        mass[compute_pattern(guess, c).0 as usize] += wgt;
        total += wgt;
    }
    if total <= 0.0 {
        return 0.0;
    }
    let mut h = 0.0;
    for &m in mass.iter() {
        if m > 0.0 {
            let p = m / total;
            h -= p * p.log2();
        }
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::words::Word;

    fn w(s: &str) -> Word {
        Word::parse(s).unwrap()
    }

    #[test]
    fn entropy_of_single_candidate_is_zero() {
        assert_eq!(entropy_of_guess(&w("crane"), &[w("plant")]), 0.0);
    }

    #[test]
    fn two_candidates_split_evenly_is_one_bit() {
        let cands = [w("plant"), w("crane")];
        let h = entropy_of_guess(&w("plant"), &cands);
        assert!((h - 1.0).abs() < 1e-9, "h={}", h);
    }

    #[test]
    fn entropy_from_counts_uniform_four_buckets_is_two_bits() {
        let mut counts = [0u32; crate::pattern::NUM_PATTERNS];
        counts[0] = 1;
        counts[1] = 1;
        counts[2] = 1;
        counts[3] = 1;
        let h = entropy_from_counts(&counts, 4);
        assert!((h - 2.0).abs() < 1e-9, "h={}", h);
    }

    #[test]
    fn uniform_weights_match_unweighted() {
        let cands = [w("plant"), w("crane"), w("steel")];
        let weights = [1.0, 1.0, 1.0];
        let g = w("trace");
        assert!(
            (weighted_entropy_of_guess(&g, &cands, &weights) - entropy_of_guess(&g, &cands)).abs()
                < 1e-9
        );
    }

    #[test]
    fn weighting_shifts_distribution() {
        // plant vs plant -> all-green bucket; plant vs crane -> a different bucket.
        let cands = [w("plant"), w("crane")];
        let weights = [3.0, 1.0]; // P = [0.75, 0.25] -> H = 0.8112781
        let h = weighted_entropy_of_guess(&w("plant"), &cands, &weights);
        assert!((h - 0.8112781).abs() < 1e-6, "h={}", h);
    }

    #[test]
    fn zero_total_weight_is_zero() {
        let cands = [w("plant"), w("crane")];
        assert_eq!(weighted_entropy_of_guess(&w("plant"), &cands, &[0.0, 0.0]), 0.0);
    }
}
