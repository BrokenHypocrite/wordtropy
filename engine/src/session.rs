//! Stateful game session: wraps the M1/M2 primitives into a suggest/submit/undo API with
//! frequency + recency weighting, plus serde DTOs for the Tauri/UI layer.

use crate::entropy::{entropy_of_guess, weighted_entropy_of_guess};
use crate::explore::{guess_pool, ExploreConfig};
use crate::filter::filter_candidates;
use crate::pattern::{compute_pattern, Pattern, Tile, ALL_GREEN, NUM_PATTERNS};
use crate::priors::Priors;
use crate::recency::{recency_factor, PastAnswers};
use crate::scoring::{expected_guesses, expected_guesses_2ply, ScoreConfig};
use crate::solver::EngineMode;
use crate::words::{load_answers, load_answers_current, load_guesses, Word};
use serde::Serialize;

const RECENCY_TAU: f64 = 365.0;
const RECENCY_FLOOR: f64 = 0.02;

/// Which answer pool seeds candidates.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum PoolChoice {
    /// Original 2,315 (reproduces the paper).
    Original,
    /// Curated current pool (original ∪ real NYT answers).
    Current,
    /// Treat the full guess list as possible answers (safety; never excludes a real answer).
    FullList,
}

/// How past answers affect candidate weighting.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum PastAnswerMode {
    Off,
    RecencyWeighted,
    HardExclude,
}

/// Session configuration.
#[derive(Copy, Clone, Debug)]
pub struct SessionConfig {
    pub mode: EngineMode,
    pub hard_mode: bool,
    pub pool: PoolChoice,
    pub past_answer_mode: PastAnswerMode,
    /// Refine the top suggestions with depth-2 lookahead (slower, more accurate).
    pub two_step: bool,
    /// Today as a day-number (see recency::days_from_civil).
    pub today: i64,
}

/// Past-answer metadata attached to a suggested/candidate word.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PastAnswerInfo {
    pub days_ago: i64,
    pub recency_factor: f64,
}

/// One ranked suggestion for the UI.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    pub word: String,
    pub entropy: f64,
    pub exp_guesses: f64,
    pub is_candidate: bool,
    pub prior: f64,
    pub past_answer: Option<PastAnswerInfo>,
}

/// A candidate word with its likelihood weight, frequency prior, and expected information.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeightedWord {
    pub word: String,
    /// Likelihood = frequency prior × recency factor (normalized for display by the UI).
    pub weight: f64,
    /// Frequency-only prior (sigmoid over blended corpus rank).
    pub prior: f64,
    /// Expected information (bits) if this word is guessed now; `None` when the candidate set is
    /// too large to score cheaply (the full-list safety pool before any feedback).
    pub entropy: Option<f64>,
    pub past_answer: Option<PastAnswerInfo>,
}

/// One played row.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RowView {
    pub word: String,
    pub tiles: Vec<String>,
    pub realized_bits: f64,
}

/// Snapshot of game state for the UI.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameView {
    pub rows: Vec<RowView>,
    pub solved: bool,
    pub remaining: usize,
}

/// Collapsible candidate-list view.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CandidatesView {
    pub total: usize,
    pub words: Vec<WeightedWord>,
}

/// A running game.
pub struct Session {
    guesses: Vec<Word>,
    base: Vec<Word>,
    priors: Priors,
    past: PastAnswers,
    cfg: SessionConfig,
    history: Vec<(Word, Pattern)>,
    realized: Vec<f64>,
    candidates: Vec<Word>,
    /// Set in practice mode: the hidden secret the player is trying to guess.
    secret: Option<Word>,
}

fn tile_name(t: Tile) -> String {
    match t {
        Tile::Gray => "gray",
        Tile::Yellow => "yellow",
        Tile::Green => "green",
    }
    .to_string()
}

impl Session {
    /// Build a session from the bundled lists per `cfg.pool`. `extra_past` is an optional CSV of
    /// live past-answer updates (empty string for none) merged over the bundled history.
    pub fn new(cfg: SessionConfig, extra_past: &str) -> Result<Session, crate::words::WordError> {
        let guesses = load_guesses()?;
        let base = match cfg.pool {
            PoolChoice::Original => load_answers()?,
            PoolChoice::Current => load_answers_current()?,
            PoolChoice::FullList => guesses.clone(),
        };
        Ok(Session::with_lists(
            guesses,
            base,
            Priors::load_default(),
            PastAnswers::load_default_with_extra(extra_past),
            cfg,
        ))
    }

    /// Build a session from explicit lists (used by tests).
    pub fn with_lists(
        guesses: Vec<Word>,
        base: Vec<Word>,
        priors: Priors,
        past: PastAnswers,
        cfg: SessionConfig,
    ) -> Session {
        let mut s = Session {
            guesses,
            base,
            priors,
            past,
            cfg,
            history: Vec::new(),
            realized: Vec::new(),
            candidates: Vec::new(),
            secret: None,
        };
        s.recompute();
        s
    }

    /// Build a practice session with a random secret from the answer pool (`seed` chooses it).
    pub fn new_practice(
        cfg: SessionConfig,
        seed: u64,
        extra_past: &str,
    ) -> Result<Session, crate::words::WordError> {
        let mut s = Session::new(cfg, extra_past)?;
        if !s.base.is_empty() {
            s.secret = Some(s.base[(seed as usize) % s.base.len()]);
        }
        Ok(s)
    }

    /// Set the secret (test/builder helper).
    pub fn with_secret(mut self, secret: Word) -> Session {
        self.secret = Some(secret);
        self
    }

    /// True before any guess has been played.
    pub fn is_fresh(&self) -> bool {
        self.history.is_empty()
    }

    /// Play a guess in practice mode: the feedback is computed from the hidden secret.
    pub fn practice_guess(&mut self, guess: Word) -> GameView {
        match self.secret {
            Some(secret) => {
                let observed = compute_pattern(&guess, &secret);
                self.submit(guess, observed)
            }
            None => self.view(),
        }
    }

    /// Reveal the practice secret, if any.
    pub fn reveal(&self) -> Option<String> {
        self.secret.map(|w| w.as_str())
    }

    fn past_info(&self, w: &Word) -> Option<PastAnswerInfo> {
        self.past.days_since(w, self.cfg.today).map(|d| PastAnswerInfo {
            days_ago: d,
            recency_factor: recency_factor(Some(d), RECENCY_TAU, RECENCY_FLOOR),
        })
    }

    fn weight_of(&self, w: &Word) -> f64 {
        let base = self.priors.weight(w);
        match self.cfg.past_answer_mode {
            PastAnswerMode::RecencyWeighted => {
                base * recency_factor(self.past.days_since(w, self.cfg.today), RECENCY_TAU, RECENCY_FLOOR)
            }
            _ => base, // HardExclude removes such words from candidates entirely
        }
    }

    fn candidate_weights(&self) -> Vec<f64> {
        self.candidates.iter().map(|c| self.weight_of(c)).collect()
    }

    /// Re-derive the candidate set from the base pool, full history, and HardExclude.
    fn recompute(&mut self) {
        let mut c = self.base.clone();
        for (g, p) in &self.history {
            c = filter_candidates(&c, g, *p);
        }
        if self.cfg.past_answer_mode == PastAnswerMode::HardExclude {
            let today = self.cfg.today;
            // Keep never-used and today's-or-later words; drop strictly-past answers.
            c.retain(|w| self.past.days_since(w, today).is_none());
        }
        self.candidates = c;
    }

    /// Top-N suggestions ranked by the active engine mode.
    pub fn suggest(&self, top_n: usize) -> Vec<Suggestion> {
        if self.candidates.is_empty() {
            return Vec::new();
        }
        let weights = self.candidate_weights();
        let cand_set: std::collections::HashSet<Word> = self.candidates.iter().copied().collect();

        // Build the pool to score. Exploration over the full dictionary only helps once we
        // have feedback to split; for the opener (no history) the candidate pool is both
        // sufficient and far cheaper, keeping launch responsive.
        let explore = self.cfg.mode == EngineMode::WeightedTiebreak && !self.history.is_empty();
        let pool: Vec<Word> = if explore {
            guess_pool(&self.candidates, &self.guesses, &ExploreConfig::default()).into_owned()
        } else {
            self.candidates.clone()
        };

        let score_cfg = ScoreConfig::default();
        let mut scored: Vec<Suggestion> = pool
            .iter()
            .map(|g| {
                let entropy = match self.cfg.mode {
                    EngineMode::GreedyEntropy => entropy_of_guess(g, &self.candidates),
                    EngineMode::WeightedTiebreak => {
                        weighted_entropy_of_guess(g, &self.candidates, &weights)
                    }
                };
                let exp_guesses = expected_guesses(g, &self.candidates, &weights, &score_cfg);
                Suggestion {
                    word: g.as_str(),
                    entropy,
                    exp_guesses,
                    is_candidate: cand_set.contains(g),
                    prior: self.priors.weight(g),
                    past_answer: self.past_info(g),
                }
            })
            .collect();

        // GreedyEntropy: rank by entropy desc. Weighted: by expected guesses asc. Tiebreak alpha.
        match self.cfg.mode {
            EngineMode::GreedyEntropy => scored.sort_by(|a, b| {
                b.entropy
                    .partial_cmp(&a.entropy)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then(a.word.cmp(&b.word))
            }),
            EngineMode::WeightedTiebreak => scored.sort_by(|a, b| {
                a.exp_guesses
                    .partial_cmp(&b.exp_guesses)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then(b.prior.partial_cmp(&a.prior).unwrap_or(std::cmp::Ordering::Equal))
                    .then(a.word.cmp(&b.word))
            }),
        }

        // Optional depth-2 refinement of the shortlist (gated by setting; bounded for speed).
        const TWO_STEP_CAP: usize = 1500;
        if self.cfg.two_step
            && self.cfg.mode == EngineMode::WeightedTiebreak
            && !self.history.is_empty()
            && self.candidates.len() <= TWO_STEP_CAP
        {
            let k = top_n.max(15).min(scored.len());
            for s in scored.iter_mut().take(k) {
                if let Ok(g) = Word::parse(&s.word) {
                    s.exp_guesses = expected_guesses_2ply(&g, &self.candidates, &weights, &score_cfg);
                }
            }
            scored[..k].sort_by(|a, b| {
                a.exp_guesses
                    .partial_cmp(&b.exp_guesses)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then(b.prior.partial_cmp(&a.prior).unwrap_or(std::cmp::Ordering::Equal))
                    .then(a.word.cmp(&b.word))
            });
        }

        scored.truncate(top_n);
        scored
    }

    /// Realized information (bits) of a guess against the candidate set before it was played.
    fn realized_bits_for(&self, guess: &Word, observed: Pattern, before: &[Word]) -> f64 {
        if before.is_empty() {
            return 0.0;
        }
        let mut counts = [0u32; NUM_PATTERNS];
        for c in before {
            counts[compute_pattern(guess, c).0 as usize] += 1;
        }
        let matching = counts[observed.0 as usize] as f64;
        if matching <= 0.0 {
            0.0
        } else {
            -(matching / before.len() as f64).log2()
        }
    }

    /// Play a guess with its observed pattern; updates state and returns the new view.
    pub fn submit(&mut self, guess: Word, observed: Pattern) -> GameView {
        let bits = self.realized_bits_for(&guess, observed, &self.candidates);
        self.history.push((guess, observed));
        self.realized.push(bits);
        self.recompute();
        self.view()
    }

    /// Undo the last guess.
    pub fn undo(&mut self) -> GameView {
        self.history.pop();
        self.realized.pop();
        self.recompute();
        self.view()
    }

    /// Current game view.
    pub fn view(&self) -> GameView {
        let rows = self
            .history
            .iter()
            .zip(self.realized.iter())
            .map(|((g, p), &bits)| RowView {
                word: g.as_str(),
                tiles: p.tiles().iter().map(|&t| tile_name(t)).collect(),
                realized_bits: bits,
            })
            .collect();
        let solved = self.history.last().map(|(_, p)| *p == ALL_GREEN).unwrap_or(false);
        GameView {
            rows,
            solved,
            remaining: self.candidates.len(),
        }
    }

    /// Candidate list (most-likely first by weight), each with likelihood, frequency, and
    /// expected information. Entropy is skipped above `ENTROPY_CAP` candidates to stay fast.
    pub fn candidates(&self, limit: usize) -> CandidatesView {
        const ENTROPY_CAP: usize = 5000;
        let weights = self.candidate_weights();
        let compute_entropy = self.candidates.len() <= ENTROPY_CAP;
        let mut items: Vec<(Word, f64, f64, Option<f64>)> = self
            .candidates
            .iter()
            .map(|c| {
                let entropy = if compute_entropy {
                    Some(weighted_entropy_of_guess(c, &self.candidates, &weights))
                } else {
                    None
                };
                (*c, self.weight_of(c), self.priors.weight(c), entropy)
            })
            .collect();
        items.sort_by(|a, b| {
            b.1.partial_cmp(&a.1)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.0.cmp(&b.0))
        });
        let words = items
            .iter()
            .take(limit)
            .map(|(w, weight, prior, entropy)| WeightedWord {
                word: w.as_str(),
                weight: *weight,
                prior: *prior,
                entropy: *entropy,
                past_answer: self.past_info(w),
            })
            .collect();
        CandidatesView {
            total: self.candidates.len(),
            words,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pattern::Pattern;
    use crate::recency::days_from_civil;
    use crate::words::Word;

    fn w(s: &str) -> Word {
        Word::parse(s).unwrap()
    }

    fn test_cfg(mode: EngineMode, pam: PastAnswerMode) -> SessionConfig {
        SessionConfig {
            mode,
            hard_mode: false,
            pool: PoolChoice::Original,
            past_answer_mode: pam,
            two_step: false,
            today: days_from_civil(2026, 6, 19),
        }
    }

    fn small_session(pam: PastAnswerMode) -> Session {
        let list = vec![
            w("plant"),
            w("crane"),
            w("slate"),
            w("point"),
            w("brick"),
            w("grace"),
            w("trace"),
        ];
        let past = PastAnswers::parse("date,word\n2026-06-10,crane\n"); // crane used 9 days ago
        Session::with_lists(
            list.clone(),
            list,
            Priors::load_default(),
            past,
            test_cfg(EngineMode::WeightedTiebreak, pam),
        )
    }

    #[test]
    fn submit_filters_and_records_row() {
        let mut s = small_session(PastAnswerMode::Off);
        let observed = compute_pattern(&w("trace"), &w("plant"));
        let view = s.submit(w("trace"), observed);
        assert_eq!(view.rows.len(), 1);
        assert_eq!(view.rows[0].word, "trace");
        assert!(view.remaining < 7);
        // every remaining candidate is consistent with the feedback
        for ww in &s.candidates {
            assert_eq!(compute_pattern(&w("trace"), ww), observed);
        }
    }

    #[test]
    fn undo_restores_previous_state() {
        let mut s = small_session(PastAnswerMode::Off);
        let before = s.view().remaining;
        let observed = compute_pattern(&w("trace"), &w("plant"));
        s.submit(w("trace"), observed);
        let after = s.undo();
        assert_eq!(after.rows.len(), 0);
        assert_eq!(after.remaining, before);
    }

    #[test]
    fn suggest_returns_ranked_nonempty() {
        let s = small_session(PastAnswerMode::Off);
        let sugg = s.suggest(3);
        assert!(!sugg.is_empty());
        assert!(sugg.len() <= 3);
        // weighted mode ranks by expected guesses ascending
        for pair in sugg.windows(2) {
            assert!(pair[0].exp_guesses <= pair[1].exp_guesses + 1e-9);
        }
    }

    #[test]
    fn hard_exclude_drops_past_answer_but_recency_keeps_it() {
        // crane was used 9 days ago.
        let excl = small_session(PastAnswerMode::HardExclude);
        assert!(!excl.candidates.contains(&w("crane")), "HardExclude should drop crane");
        let rec = small_session(PastAnswerMode::RecencyWeighted);
        assert!(rec.candidates.contains(&w("crane")), "RecencyWeighted keeps crane");
        // ...but down-weights it heavily vs an unused word.
        assert!(rec.weight_of(&w("crane")) < rec.weight_of(&w("plant")));
    }

    #[test]
    fn suggestion_carries_past_answer_info() {
        let s = small_session(PastAnswerMode::RecencyWeighted);
        let sugg = s.suggest(7);
        let crane = sugg.iter().find(|x| x.word == "crane");
        assert!(crane.is_some());
        let info = crane.unwrap().past_answer.as_ref().expect("crane is a past answer");
        assert_eq!(info.days_ago, days_from_civil(2026, 6, 19) - days_from_civil(2026, 6, 10));
    }

    #[test]
    fn solved_when_all_green_submitted() {
        let mut s = small_session(PastAnswerMode::Off);
        let view = s.submit(w("plant"), Pattern(242));
        assert!(view.solved);
    }

    #[test]
    fn practice_auto_scores_guess() {
        let mut s = small_session(PastAnswerMode::Off).with_secret(w("plant"));
        let view = s.practice_guess(w("trace"));
        assert_eq!(view.rows.len(), 1);
        // The engine computed the colors itself (matches plant as the secret).
        let expected = compute_pattern(&w("trace"), &w("plant")).tiles();
        let tiles: Vec<String> = expected.iter().map(|&t| tile_name(t)).collect();
        assert_eq!(view.rows[0].tiles, tiles);
        assert!(!view.solved);
    }

    #[test]
    fn practice_solves_and_reveals() {
        let mut s = small_session(PastAnswerMode::Off).with_secret(w("plant"));
        assert_eq!(s.reveal().as_deref(), Some("plant"));
        let view = s.practice_guess(w("plant"));
        assert!(view.solved);
    }
}
