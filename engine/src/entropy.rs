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
}
