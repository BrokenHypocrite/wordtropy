//! Greedy entropy solver and single-game simulation.

use crate::entropy::entropy_of_guess;
use crate::explore::{guess_pool, ExploreConfig};
use crate::filter::{filter_candidates, matches};
use crate::pattern::{compute_pattern, Pattern, ALL_GREEN};
use crate::priors::Priors;
use crate::scoring::{best_guess_scored, ScoreConfig};
use crate::words::Word;

/// Solver objective: the M1 paper baseline, or the weighted expected-guesses objective.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum EngineMode {
    GreedyEntropy,
    WeightedTiebreak,
}

/// Bits of information actually realized by observing pattern probability `p`.
pub fn realized_bits(p_observed: f64) -> f64 {
    if p_observed <= 0.0 {
        0.0
    } else {
        -p_observed.log2()
    }
}

/// Retain pool words consistent with every prior (guess, pattern) in `history` (hard mode).
pub fn hard_mode_filter(pool: &[Word], history: &[(Word, Pattern)]) -> Vec<Word> {
    pool.iter()
        .copied()
        .filter(|w| history.iter().all(|(g, p)| matches(g, *p, w)))
        .collect()
}

/// Full configuration for a weighted/greedy game.
pub struct PlayConfig {
    pub mode: EngineMode,
    pub hard_mode: bool,
    pub pool: CandidatePool,
    pub explore: ExploreConfig,
    pub score: ScoreConfig,
}

impl Default for PlayConfig {
    fn default() -> Self {
        PlayConfig {
            mode: EngineMode::WeightedTiebreak,
            hard_mode: false,
            pool: CandidatePool::AnswerSet,
            explore: ExploreConfig::default(),
            score: ScoreConfig::default(),
        }
    }
}

/// Simulate a game under `cfg`. GreedyEntropy reproduces `play`; WeightedTiebreak uses prior
/// weights, the expected-guesses objective, and exploratory guessing (hard mode optional).
pub fn play_with(
    secret: &Word,
    opener: &Word,
    guesses: &[Word],
    answers: &[Word],
    priors: &Priors,
    cfg: &PlayConfig,
    max_guesses: usize,
) -> GameResult {
    if cfg.mode == EngineMode::GreedyEntropy {
        let cands = initial_candidates(cfg.pool, guesses, answers);
        return play(secret, opener, cands, max_guesses);
    }
    let mut path = Vec::new();
    let mut candidates = initial_candidates(cfg.pool, guesses, answers);
    let mut history: Vec<(Word, Pattern)> = Vec::new();
    let mut guess = *opener;
    for turn in 1..=max_guesses {
        path.push(guess);
        let observed = compute_pattern(&guess, secret);
        history.push((guess, observed));
        if observed == ALL_GREEN {
            return GameResult {
                guesses: turn,
                solved: true,
                path,
            };
        }
        candidates = filter_candidates(&candidates, &guess, observed);
        let source_owned: Option<Vec<Word>> = if cfg.hard_mode {
            Some(hard_mode_filter(guesses, &history))
        } else {
            None
        };
        let source: &[Word] = source_owned.as_deref().unwrap_or(guesses);
        let pool = guess_pool(&candidates, source, &cfg.explore);
        let weights = priors.weights_for(&candidates);
        match best_guess_scored(&pool, &candidates, &weights, &cfg.score) {
            Some(next) => guess = next,
            None => break,
        }
    }
    GameResult {
        guesses: max_guesses,
        solved: false,
        path,
    }
}

/// Which word pool seeds the candidate set at game start.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum CandidatePool {
    /// Full ~12,972-word list (reproduces the paper).
    PaperFaithful,
    /// ~2,315-word answer list (improved default).
    AnswerSet,
}

/// Outcome of one simulated game.
pub struct GameResult {
    pub guesses: usize,
    pub solved: bool,
    pub path: Vec<Word>,
}

/// Highest-entropy guess among `candidates`; ties broken by alphabetical Word order.
pub fn best_guess(candidates: &[Word]) -> Option<Word> {
    candidates
        .iter()
        .map(|g| (entropy_of_guess(g, candidates), *g))
        .reduce(|a, b| {
            if b.0 > a.0 || (b.0 == a.0 && b.1 < a.1) {
                b
            } else {
                a
            }
        })
        .map(|(_, w)| w)
}

/// Seed the candidate set per the chosen pool.
pub fn initial_candidates(pool: CandidatePool, guesses: &[Word], answers: &[Word]) -> Vec<Word> {
    match pool {
        CandidatePool::PaperFaithful => guesses.to_vec(),
        CandidatePool::AnswerSet => answers.to_vec(),
    }
}

/// Simulate a full game: fixed opener, then greedy best-guess over remaining candidates.
pub fn play(secret: &Word, opener: &Word, candidates: Vec<Word>, max_guesses: usize) -> GameResult {
    let mut path = Vec::new();
    let mut remaining = candidates;
    let mut guess = *opener;
    for turn in 1..=max_guesses {
        path.push(guess);
        let observed = compute_pattern(&guess, secret);
        if observed == ALL_GREEN {
            return GameResult {
                guesses: turn,
                solved: true,
                path,
            };
        }
        remaining = filter_candidates(&remaining, &guess, observed);
        match best_guess(&remaining) {
            Some(next) => guess = next,
            None => break,
        }
    }
    GameResult {
        guesses: max_guesses,
        solved: false,
        path,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::words::Word;

    fn w(s: &str) -> Word {
        Word::parse(s).unwrap()
    }

    #[test]
    fn best_guess_breaks_ties_alphabetically() {
        let cands = vec![w("crane"), w("brane")];
        let bg = best_guess(&cands).unwrap();
        assert_eq!(bg, w("brane"));
    }

    #[test]
    fn play_solves_when_secret_in_candidates() {
        let opener = w("tares");
        let secret = w("plant");
        let cands = vec![w("plant"), w("crane"), w("tares"), w("blant")];
        let r = play(&secret, &opener, cands, 6);
        assert!(r.solved);
        assert!(r.guesses <= 6);
        assert_eq!(*r.path.last().unwrap(), secret);
    }

    #[test]
    fn play_counts_one_guess_when_opener_is_secret() {
        let r = play(&w("tares"), &w("tares"), vec![w("tares")], 6);
        assert!(r.solved);
        assert_eq!(r.guesses, 1);
    }

    #[test]
    fn realized_bits_examples() {
        assert!((realized_bits(0.5) - 1.0).abs() < 1e-12);
        assert!((realized_bits(0.25) - 2.0).abs() < 1e-12);
        assert_eq!(realized_bits(0.0), 0.0);
    }

    #[test]
    fn hard_mode_filter_respects_history() {
        let pool = vec![w("plant"), w("crane"), w("slate")];
        let observed = compute_pattern(&w("crane"), &w("plant"));
        let filtered = hard_mode_filter(&pool, &[(w("crane"), observed)]);
        assert_eq!(filtered, vec![w("plant")]);
    }

    fn small_lists() -> (Vec<Word>, Vec<Word>) {
        let v = vec![
            w("plant"),
            w("crane"),
            w("slate"),
            w("point"),
            w("brick"),
            w("grace"),
            w("trace"),
            w("adieu"),
        ];
        (v.clone(), v)
    }

    #[test]
    fn weighted_play_solves_known_secret() {
        let (guesses, answers) = small_lists();
        let priors = crate::priors::Priors::load_default();
        let cfg = PlayConfig {
            pool: CandidatePool::AnswerSet,
            ..Default::default()
        };
        let r = play_with(&w("plant"), &w("trace"), &guesses, &answers, &priors, &cfg, 6);
        assert!(r.solved);
        assert_eq!(*r.path.last().unwrap(), w("plant"));
    }

    #[test]
    fn greedy_mode_matches_m1_play() {
        let (guesses, answers) = small_lists();
        let priors = crate::priors::Priors::load_default();
        let cfg = PlayConfig {
            mode: EngineMode::GreedyEntropy,
            pool: CandidatePool::AnswerSet,
            ..Default::default()
        };
        let r1 = play_with(&w("point"), &w("trace"), &guesses, &answers, &priors, &cfg, 6);
        let r2 = play(
            &w("point"),
            &w("trace"),
            initial_candidates(CandidatePool::AnswerSet, &guesses, &answers),
            6,
        );
        assert_eq!(r1.solved, r2.solved);
        assert_eq!(r1.guesses, r2.guesses);
    }
}
