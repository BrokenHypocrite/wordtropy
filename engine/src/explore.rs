//! Exploratory guess pool selection with top-k pruning.

use crate::entropy::entropy_of_guess;
use crate::words::Word;
use std::borrow::Cow;
use std::collections::HashSet;

/// Controls when to explore the full dictionary and how aggressively to prune it.
pub struct ExploreConfig {
    pub threshold: usize,
    pub top_k: usize,
}

impl Default for ExploreConfig {
    fn default() -> Self {
        ExploreConfig {
            threshold: 2,
            top_k: 50,
        }
    }
}

/// Choose the guess pool for the current step.
///
/// When `|candidates| <= threshold`, return the candidate set (so we can win outright). When
/// larger, return a top-`K` prune of `full_guesses` (ranked by uniform entropy over the
/// candidates) unioned with the candidates, so a strong non-candidate splitter can be played
/// while every possible answer remains reachable.
pub fn guess_pool<'a>(
    candidates: &'a [Word],
    full_guesses: &[Word],
    cfg: &ExploreConfig,
) -> Cow<'a, [Word]> {
    if candidates.len() <= cfg.threshold {
        return Cow::Borrowed(candidates);
    }
    let mut scored: Vec<(f64, Word)> = full_guesses
        .iter()
        .map(|g| (entropy_of_guess(g, candidates), *g))
        .collect();
    scored.sort_by(|a, b| {
        b.0.partial_cmp(&a.0)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.1.cmp(&b.1))
    });
    let mut pool: Vec<Word> = scored.into_iter().take(cfg.top_k).map(|(_, w)| w).collect();
    let present: HashSet<Word> = pool.iter().copied().collect();
    for c in candidates {
        if !present.contains(c) {
            pool.push(*c);
        }
    }
    Cow::Owned(pool)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::words::Word;
    use std::collections::HashSet;

    fn w(s: &str) -> Word {
        Word::parse(s).unwrap()
    }

    #[test]
    fn small_candidate_set_uses_candidates() {
        let cands = [w("crane"), w("slate")];
        let full = [w("trace"), w("adieu")];
        let pool = guess_pool(&cands, &full, &ExploreConfig::default());
        assert_eq!(&*pool, &cands);
    }

    #[test]
    fn large_candidate_set_prunes_full_dict() {
        let cands = [w("crane"), w("slate"), w("point"), w("brick")];
        let full = [
            w("trace"),
            w("adieu"),
            w("soare"),
            w("roate"),
            w("clamp"),
            w("doubt"),
            w("nymph"),
            w("vozhd"),
        ];
        let cfg = ExploreConfig {
            threshold: 2,
            top_k: 3,
        };
        let pool = guess_pool(&cands, &full, &cfg);
        // top_k pruned words, plus any candidates not already present.
        assert!(pool.len() >= cfg.top_k);
        assert!(pool.len() <= cfg.top_k + cands.len());
        let universe: HashSet<Word> = full.iter().chain(cands.iter()).copied().collect();
        for p in pool.iter() {
            assert!(universe.contains(p));
        }
    }

    #[test]
    fn pruned_pool_contains_candidates() {
        let cands = [w("crane"), w("slate"), w("point"), w("brick")];
        let full = [w("trace"), w("adieu"), w("soare"), w("roate")];
        let cfg = ExploreConfig {
            threshold: 2,
            top_k: 2,
        };
        let pool = guess_pool(&cands, &full, &cfg);
        let set: HashSet<Word> = pool.iter().copied().collect();
        for c in &cands {
            assert!(set.contains(c), "candidate {} missing from pool", c.as_str());
        }
    }
}
