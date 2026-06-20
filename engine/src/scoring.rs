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

/// Expected guesses from a precomputed matrix row; `weights` aligns to `cand_cols`.
pub fn expected_guesses_from_row(
    row: &[u8],
    cand_cols: &[usize],
    weights: &[f64],
    cfg: &ScoreConfig,
) -> f64 {
    let mut wmass = [0f64; NUM_PATTERNS];
    let mut counts = [0u32; NUM_PATTERNS];
    let mut total = 0.0;
    for (i, &c) in cand_cols.iter().enumerate() {
        let s = row[c] as usize;
        wmass[s] += weights[i];
        counts[s] += 1;
        total += weights[i];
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

/// Two-step (depth-2) expected guesses: play `guess` now, then for each resulting color bucket
/// pick the best follow-up among the remaining candidates and use its one-ply estimate. More
/// accurate than the one-ply objective but costlier, so it is used only to refine a shortlist.
pub fn expected_guesses_2ply(
    guess: &Word,
    candidates: &[Word],
    weights: &[f64],
    cfg: &ScoreConfig,
) -> f64 {
    let mut buckets: HashMap<u8, Vec<usize>> = HashMap::new();
    let mut total = 0.0;
    for (i, c) in candidates.iter().enumerate() {
        buckets.entry(compute_pattern(guess, c).0).or_default().push(i);
        total += weights[i];
    }
    if total <= 0.0 {
        return 1.0;
    }
    let green = ALL_GREEN.0;
    let mut acc = 1.0;
    for (pat, idxs) in &buckets {
        if *pat == green {
            continue;
        }
        let w_s: f64 = idxs.iter().map(|&i| weights[i]).sum();
        let sub: Vec<Word> = idxs.iter().map(|&i| candidates[i]).collect();
        let subw: Vec<f64> = idxs.iter().map(|&i| weights[i]).collect();
        let best = sub
            .iter()
            .map(|g2| expected_guesses(g2, &sub, &subw, cfg))
            .fold(f64::INFINITY, f64::min);
        acc += (w_s / total) * best;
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
    fn two_step_beats_one_step_when_bucket_is_resolvable() {
        // xxxxx lumps all four into one bucket; depth-2 sees a follow-up (crane) splits them into
        // singletons, so the true cost is lower than the one-ply estimate.
        let cands = [w("crane"), w("slate"), w("point"), w("mirth")];
        let weights = [1.0, 1.0, 1.0, 1.0];
        let cfg = ScoreConfig::default();
        let one = expected_guesses(&w("xxxxx"), &cands, &weights, &cfg);
        let two = expected_guesses_2ply(&w("xxxxx"), &cands, &weights, &cfg);
        assert!(two < one, "two={} one={}", two, one);
    }

    #[test]
    fn two_step_singleton_is_one() {
        let s = expected_guesses_2ply(&w("plant"), &[w("plant")], &[1.0], &ScoreConfig::default());
        assert!((s - 1.0).abs() < 1e-9, "score={}", s);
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
