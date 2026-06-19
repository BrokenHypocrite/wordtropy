//! Expected-guesses scoring objective + prior-aware tiebreak.

use crate::pattern::{compute_pattern, ALL_GREEN, NUM_PATTERNS};
use crate::words::Word;
use std::collections::HashMap;

/// Tuning for the expected-guesses estimator.
pub struct ScoreConfig {
    pub lambda: f64,
}

impl Default for ScoreConfig {
    fn default() -> Self {
        ScoreConfig { lambda: 0.5 }
    }
}

/// Estimated additional guesses to resolve a bucket of `n` candidates after this guess.
fn future(n: u32, lambda: f64) -> f64 {
    1.0 + lambda * (n as f64).log2()
}

/// Expected total guesses if we play `guess` now and then finish (lower is better).
///
/// `score = 1 + Σ_{bucket s ≠ all-green} P[s] · future(n_s)`, where `P[s]` is the bucket's
/// weight fraction. The all-green bucket (secret == guess) contributes 0, rewarding guesses
/// that could win immediately. `weights` aligns to `candidates`.
pub fn expected_guesses(
    guess: &Word,
    candidates: &[Word],
    weights: &[f64],
    cfg: &ScoreConfig,
) -> f64 {
    let mut wmass = [0f64; NUM_PATTERNS];
    let mut counts = [0u32; NUM_PATTERNS];
    let mut total = 0.0;
    for (c, &wt) in candidates.iter().zip(weights.iter()) {
        let s = compute_pattern(guess, c).0 as usize;
        wmass[s] += wt;
        counts[s] += 1;
        total += wt;
    }
    if total <= 0.0 {
        return 1.0;
    }
    let green = ALL_GREEN.0 as usize;
    let mut acc = 1.0;
    for s in 0..NUM_PATTERNS {
        if counts[s] == 0 || s == green {
            continue;
        }
        acc += (wmass[s] / total) * future(counts[s], cfg.lambda);
    }
    acc
}

/// Lowest-expected-guesses word from `guess_pool`; ties broken by higher candidate weight,
/// then alphabetical. `weights` aligns to `candidates`.
pub fn best_guess_scored(
    guess_pool: &[Word],
    candidates: &[Word],
    weights: &[f64],
    cfg: &ScoreConfig,
) -> Option<Word> {
    let wmap: HashMap<Word, f64> = candidates
        .iter()
        .copied()
        .zip(weights.iter().copied())
        .collect();
    const EPS: f64 = 1e-12;
    guess_pool
        .iter()
        .map(|g| {
            let score = expected_guesses(g, candidates, weights, cfg);
            let weight = wmap.get(g).copied().unwrap_or(0.0);
            (score, weight, *g)
        })
        .reduce(|a, b| {
            if b.0 < a.0 - EPS {
                b
            } else if (b.0 - a.0).abs() <= EPS {
                if b.1 > a.1 + EPS {
                    b
                } else if (b.1 - a.1).abs() <= EPS && b.2 < a.2 {
                    b
                } else {
                    a
                }
            } else {
                a
            }
        })
        .map(|(_, _, w)| w)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::words::Word;

    fn w(s: &str) -> Word {
        Word::parse(s).unwrap()
    }

    #[test]
    fn expected_guesses_singleton_is_one() {
        let s = expected_guesses(&w("plant"), &[w("plant")], &[1.0], &ScoreConfig::default());
        assert!((s - 1.0).abs() < 1e-12, "score={}", s);
    }

    #[test]
    fn winning_now_beats_pure_split() {
        let cands = [w("crane"), w("slate")];
        let weights = [1.0, 1.0];
        let cfg = ScoreConfig::default();
        let can_win = expected_guesses(&w("crane"), &cands, &weights, &cfg); // candidate
        let cannot = expected_guesses(&w("mould"), &cands, &weights, &cfg); // non-candidate
        assert!(can_win < cannot, "can_win={} cannot={}", can_win, cannot);
    }

    #[test]
    fn expected_guesses_monotonic_in_lambda() {
        let cands = [w("aaaaa"), w("aaaab"), w("aaaac")];
        let weights = [1.0, 1.0, 1.0];
        let low = expected_guesses(&w("zzzzz"), &cands, &weights, &ScoreConfig { lambda: 0.5 });
        let high = expected_guesses(&w("zzzzz"), &cands, &weights, &ScoreConfig { lambda: 1.0 });
        assert!(high > low, "low={} high={}", low, high);
    }

    #[test]
    fn best_guess_scored_breaks_ties_alphabetically() {
        // Neither pool word is a candidate; both split [plant] into one bucket -> equal score.
        let bg = best_guess_scored(
            &[w("crane"), w("brane")],
            &[w("plant")],
            &[1.0],
            &ScoreConfig::default(),
        )
        .unwrap();
        assert_eq!(bg, w("brane"));
    }

    #[test]
    fn best_guess_scored_picks_lowest_score() {
        // crane is a candidate (can win now) -> lower score than non-candidate mould.
        let bg = best_guess_scored(
            &[w("mould"), w("crane")],
            &[w("crane"), w("slate")],
            &[1.0, 1.0],
            &ScoreConfig::default(),
        )
        .unwrap();
        assert_eq!(bg, w("crane"));
    }
}
