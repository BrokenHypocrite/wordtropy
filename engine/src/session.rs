//! Stateful game session: wraps the M1/M2 primitives into a suggest/submit/undo API with
//! frequency + recency weighting, plus serde DTOs for the Tauri/UI layer.

use crate::entropy::{
    entropy_from_row, entropy_of_guess, weighted_entropy_from_row, weighted_entropy_of_guess,
};
use crate::explore::{guess_pool, ExploreConfig};
use crate::filter::filter_candidates;
use crate::matrix::PatternMatrix;
use crate::pattern::{compute_pattern, Pattern, Tile, ALL_GREEN, NUM_PATTERNS};
use crate::priors::Priors;
use crate::recency::{recency_factor, PastAnswers};
use crate::scoring::{expected_guesses, expected_guesses_2ply, expected_guesses_from_row, ScoreConfig};
use crate::solver::{hard_mode_filter, EngineMode};
use crate::words::{load_answers, load_answers_current, load_guesses, Word};
use serde::Serialize;
use std::collections::HashMap;
use std::collections::HashSet;
use std::sync::Arc;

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
    /// True when the answer pool dead-ended and the engine widened to the full guess list.
    pub widened: bool,
}

/// Collapsible candidate-list view.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CandidatesView {
    pub total: usize,
    pub words: Vec<WeightedWord>,
}

/// Append words from `extra` not already in `list` (in `extra`'s order).
fn append_missing(list: &mut Vec<Word>, extra: &[Word]) {
    let present: HashSet<Word> = list.iter().copied().collect();
    for &w in extra {
        if !present.contains(&w) {
            list.push(w);
        }
    }
}

/// Build the (guess list, answer pool) for a pool choice, augmented with all NYT answers from the
/// merged history (`extra_past` = live updates CSV). This keeps the Full and Curated pools (and
/// the guess list used for exploration/widening) inclusive of any words NYT has used up to today,
/// including new ones not in the original lists. Original stays pure for paper reproduction.
pub fn pool_lists(
    pool: PoolChoice,
    extra_past: &str,
) -> Result<(Vec<Word>, Vec<Word>), crate::words::WordError> {
    let nyt = PastAnswers::load_default_with_extra(extra_past).answer_words();
    let mut guesses = load_guesses()?;
    append_missing(&mut guesses, &nyt);
    let base = match pool {
        PoolChoice::Original => load_answers()?,
        PoolChoice::Current => {
            let mut a = load_answers_current()?;
            append_missing(&mut a, &nyt);
            a
        }
        PoolChoice::FullList => guesses.clone(),
    };
    Ok((guesses, base))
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
    /// Optional precomputed pattern matrix (guesses x base) accelerating scoring.
    matrix: Option<Arc<PatternMatrix>>,
    guess_index: HashMap<Word, usize>,
    answer_index: HashMap<Word, usize>,
    cand_cols: Vec<usize>,
    /// True when the chosen pool dead-ended and we widened to the full guess list.
    widened: bool,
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
        let (guesses, base) = pool_lists(cfg.pool, extra_past)?;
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
            matrix: None,
            guess_index: HashMap::new(),
            answer_index: HashMap::new(),
            cand_cols: Vec::new(),
            widened: false,
        };
        s.recompute();
        s
    }

    /// Attach a precomputed pattern matrix (guesses x base). Ignored if dimensions do not match
    /// this session's lists. After attaching, all scoring uses fast row lookups.
    pub fn attach_matrix(&mut self, matrix: Arc<PatternMatrix>) {
        if matrix.guesses() != self.guesses.len() || matrix.answers() != self.base.len() {
            return;
        }
        self.guess_index = self.guesses.iter().enumerate().map(|(i, &w)| (w, i)).collect();
        self.answer_index = self.base.iter().enumerate().map(|(i, &w)| (w, i)).collect();
        self.matrix = Some(matrix);
        self.recompute_cols();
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

    fn filter_from(&self, source: &[Word]) -> Vec<Word> {
        let mut c = source.to_vec();
        for (g, p) in &self.history {
            c = filter_candidates(&c, g, *p);
        }
        if self.cfg.past_answer_mode == PastAnswerMode::HardExclude {
            let today = self.cfg.today;
            c.retain(|w| self.past.days_since(w, today).is_none());
        }
        c
    }

    /// Re-derive the candidate set from the base pool. If the chosen pool dead-ends (the answer
    /// is not in it), widen to the full valid-guess list so the app can always solve. The widen
    /// is offline-safe (bundled list) and only triggers when the narrow pool cannot contain the
    /// answer.
    fn recompute(&mut self) {
        let mut c = self.filter_from(&self.base);
        self.widened = false;
        if c.is_empty() && !self.history.is_empty() {
            c = self.filter_from(&self.guesses);
            self.widened = true;
        }
        self.candidates = c;
        self.recompute_cols();
    }

    /// Refresh candidate column indices into the matrix. Cleared when widened (widened candidates
    /// may not be in the matrix's answer columns, so scoring falls back to compute_pattern).
    fn recompute_cols(&mut self) {
        if self.matrix.is_some() && !self.widened {
            self.cand_cols = self
                .candidates
                .iter()
                .filter_map(|c| self.answer_index.get(c).copied())
                .collect();
        } else {
            self.cand_cols.clear();
        }
    }

    fn use_matrix(&self) -> bool {
        self.matrix.is_some() && !self.widened
    }

    fn make_suggestion(&self, g: Word, entropy: f64, exp_guesses: f64, cand_set: &HashSet<Word>) -> Suggestion {
        Suggestion {
            word: g.as_str(),
            entropy,
            exp_guesses,
            is_candidate: cand_set.contains(&g),
            prior: self.priors.weight(&g),
            past_answer: self.past_info(&g),
        }
    }

    /// Guess row indices to score during exploration (matrix path): a top-k entropy prune of the
    /// `source` guess list unioned with the candidates, mirroring explore::guess_pool.
    fn explore_rows(&self, m: &PatternMatrix, source: &[Word]) -> Vec<usize> {
        let cfg = ExploreConfig::default();
        if self.candidates.len() <= cfg.threshold {
            return self.candidates.iter().map(|c| self.guess_index[c]).collect();
        }
        let mut scored: Vec<(f64, usize)> = source
            .iter()
            .map(|w| {
                let gr = self.guess_index[w];
                (entropy_from_row(m.row(gr), &self.cand_cols), gr)
            })
            .collect();
        scored.sort_by(|a, b| {
            b.0.partial_cmp(&a.0)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(self.guesses[a.1].cmp(&self.guesses[b.1]))
        });
        let mut rows: Vec<usize> = scored.into_iter().take(cfg.top_k).map(|(_, gr)| gr).collect();
        let present: HashSet<usize> = rows.iter().copied().collect();
        for c in &self.candidates {
            let r = self.guess_index[c];
            if !present.contains(&r) {
                rows.push(r);
            }
        }
        rows
    }

    /// Build the unsorted suggestion list (matrix-accelerated when a matrix is attached).
    fn score_pool(
        &self,
        weights: &[f64],
        cand_set: &HashSet<Word>,
        cfg: &ScoreConfig,
        explore: bool,
    ) -> Vec<Suggestion> {
        // In hard mode you may only guess words consistent with all revealed feedback, so the
        // exploration pool is restricted; otherwise it is the full guess list.
        let hard = if self.cfg.hard_mode {
            Some(hard_mode_filter(&self.guesses, &self.history))
        } else {
            None
        };
        let source: &[Word] = hard.as_deref().unwrap_or(&self.guesses);
        match self.matrix.as_ref().filter(|_| self.use_matrix()) {
            Some(m) => {
                let rows: Vec<usize> = if explore {
                    self.explore_rows(m, source)
                } else {
                    self.candidates.iter().map(|c| self.guess_index[c]).collect()
                };
                rows.iter()
                    .map(|&gr| {
                        let row = m.row(gr);
                        let g = self.guesses[gr];
                        let entropy = match self.cfg.mode {
                            EngineMode::GreedyEntropy => entropy_from_row(row, &self.cand_cols),
                            EngineMode::WeightedTiebreak => {
                                weighted_entropy_from_row(row, &self.cand_cols, weights)
                            }
                        };
                        let exp = expected_guesses_from_row(row, &self.cand_cols, weights, cfg);
                        self.make_suggestion(g, entropy, exp, cand_set)
                    })
                    .collect()
            }
            None => {
                let pool: Vec<Word> = if explore {
                    guess_pool(&self.candidates, source, &ExploreConfig::default()).into_owned()
                } else {
                    self.candidates.clone()
                };
                pool.iter()
                    .map(|g| {
                        let entropy = match self.cfg.mode {
                            EngineMode::GreedyEntropy => entropy_of_guess(g, &self.candidates),
                            EngineMode::WeightedTiebreak => {
                                weighted_entropy_of_guess(g, &self.candidates, weights)
                            }
                        };
                        let exp = expected_guesses(g, &self.candidates, weights, cfg);
                        self.make_suggestion(*g, entropy, exp, cand_set)
                    })
                    .collect()
            }
        }
    }

    /// Depth-2 score for a guess, matrix-accelerated when available.
    fn two_step_score(&self, g: &Word, weights: &[f64], cfg: &ScoreConfig) -> f64 {
        match self.matrix.as_ref().filter(|_| self.use_matrix()) {
            Some(m) => match self.guess_index.get(g) {
                Some(&g_row) => {
                    let row = m.row(g_row);
                    let mut buckets: HashMap<u8, Vec<usize>> = HashMap::new();
                    let mut total = 0.0;
                    for (i, &col) in self.cand_cols.iter().enumerate() {
                        buckets.entry(row[col]).or_default().push(i);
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
                        let sub_cols: Vec<usize> = idxs.iter().map(|&i| self.cand_cols[i]).collect();
                        let sub_w: Vec<f64> = idxs.iter().map(|&i| weights[i]).collect();
                        let best = idxs
                            .iter()
                            .map(|&i| {
                                let fr = self.guess_index[&self.candidates[i]];
                                expected_guesses_from_row(m.row(fr), &sub_cols, &sub_w, cfg)
                            })
                            .fold(f64::INFINITY, f64::min);
                        acc += (w_s / total) * best;
                    }
                    acc
                }
                None => expected_guesses_2ply(g, &self.candidates, weights, cfg),
            },
            None => expected_guesses_2ply(g, &self.candidates, weights, cfg),
        }
    }

    /// Top-N suggestions ranked by the active engine mode.
    pub fn suggest(&self, top_n: usize) -> Vec<Suggestion> {
        if self.candidates.is_empty() {
            return Vec::new();
        }
        let weights = self.candidate_weights();
        let cand_set: HashSet<Word> = self.candidates.iter().copied().collect();
        let score_cfg = ScoreConfig::default();

        // Explore the full dictionary only once there is feedback to split; the opener uses the
        // candidate pool (cheaper, and the matrix path makes it fast either way).
        let explore = self.cfg.mode == EngineMode::WeightedTiebreak && !self.history.is_empty();
        let mut scored = self.score_pool(&weights, &cand_set, &score_cfg, explore);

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
                    s.exp_guesses = self.two_step_score(&g, &weights, &score_cfg);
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
            widened: self.widened,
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
                let entropy = if !compute_entropy {
                    None
                } else if let Some(m) = self.matrix.as_ref().filter(|_| self.use_matrix()) {
                    Some(weighted_entropy_from_row(
                        m.row(self.guess_index[c]),
                        &self.cand_cols,
                        &weights,
                    ))
                } else {
                    Some(weighted_entropy_of_guess(c, &self.candidates, &weights))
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
    fn widens_to_full_list_when_pool_dead_ends() {
        // Base pool does NOT contain the secret "frown"; the full guess list does.
        let base = vec![w("plant"), w("crane"), w("slate")];
        let guesses = vec![w("plant"), w("crane"), w("slate"), w("frown"), w("brown")];
        let mut s = Session::with_lists(
            guesses,
            base,
            Priors::load_default(),
            PastAnswers::parse("date,word\n"),
            test_cfg(EngineMode::WeightedTiebreak, PastAnswerMode::Off),
        );
        // Play a guess scored against the secret "frown".
        let view = s.submit(w("plant"), compute_pattern(&w("plant"), &w("frown")));
        assert!(view.widened, "should widen when base pool cannot contain the answer");
        assert!(view.remaining > 0, "widened pool should have candidates");
        // The real answer is now reachable and suggestible.
        let sugg = s.suggest(5);
        assert!(sugg.iter().any(|x| x.word == "frown"));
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

    fn equiv_lists() -> Vec<Word> {
        vec![
            w("plant"), w("crane"), w("slate"), w("point"), w("brick"), w("grace"),
            w("trace"), w("adieu"), w("mirth"), w("frown"),
        ]
    }

    fn matrix_and_plain(cfg: SessionConfig) -> (Session, Session) {
        let list = equiv_lists();
        let mk = || {
            Session::with_lists(
                list.clone(),
                list.clone(),
                Priors::load_default(),
                PastAnswers::parse("date,word\n"),
                cfg,
            )
        };
        let plain = mk();
        let mut mat = mk();
        mat.attach_matrix(Arc::new(PatternMatrix::build(&list, &list)));
        (mat, plain)
    }

    fn assert_suggestions_match(a: &[Suggestion], b: &[Suggestion]) {
        assert_eq!(a.len(), b.len());
        for (x, y) in a.iter().zip(b.iter()) {
            assert_eq!(x.word, y.word, "word order differs");
            assert!((x.entropy - y.entropy).abs() < 1e-9, "entropy {} vs {}", x.entropy, y.entropy);
            assert!((x.exp_guesses - y.exp_guesses).abs() < 1e-9, "exp {} vs {}", x.exp_guesses, y.exp_guesses);
            assert_eq!(x.is_candidate, y.is_candidate);
        }
    }

    #[test]
    fn matrix_path_matches_compute_pattern_weighted() {
        let (mut mat, mut plain) = matrix_and_plain(test_cfg(EngineMode::WeightedTiebreak, PastAnswerMode::Off));
        let obs = compute_pattern(&w("trace"), &w("plant"));
        mat.submit(w("trace"), obs);
        plain.submit(w("trace"), obs);
        assert_suggestions_match(&mat.suggest(8), &plain.suggest(8));
        let cm = mat.candidates(50);
        let cp = plain.candidates(50);
        assert_eq!(cm.words.len(), cp.words.len());
        for (x, y) in cm.words.iter().zip(cp.words.iter()) {
            assert_eq!(x.word, y.word);
            match (x.entropy, y.entropy) {
                (Some(ex), Some(ey)) => assert!((ex - ey).abs() < 1e-9),
                (None, None) => {}
                _ => panic!("entropy presence differs"),
            }
        }
    }

    #[test]
    fn matrix_path_matches_greedy_and_two_step() {
        let (mut mat, mut plain) = matrix_and_plain(test_cfg(EngineMode::GreedyEntropy, PastAnswerMode::Off));
        let obs = compute_pattern(&w("trace"), &w("crane"));
        mat.submit(w("trace"), obs);
        plain.submit(w("trace"), obs);
        assert_suggestions_match(&mat.suggest(8), &plain.suggest(8));

        let mut cfg = test_cfg(EngineMode::WeightedTiebreak, PastAnswerMode::Off);
        cfg.two_step = true;
        let (mut mat2, mut plain2) = matrix_and_plain(cfg);
        mat2.submit(w("adieu"), compute_pattern(&w("adieu"), &w("point")));
        plain2.submit(w("adieu"), compute_pattern(&w("adieu"), &w("point")));
        assert_suggestions_match(&mat2.suggest(8), &plain2.suggest(8));
    }

    #[test]
    fn hard_mode_restricts_suggestions_to_consistent_words() {
        let list = vec![
            w("plant"), w("crane"), w("slate"), w("point"), w("brick"), w("grace"),
            w("trace"), w("adieu"), w("mirth"), w("frown"), w("shine"), w("about"),
        ];
        let mut cfg = test_cfg(EngineMode::WeightedTiebreak, PastAnswerMode::Off);
        cfg.hard_mode = true;
        let mut s = Session::with_lists(
            list.clone(),
            list.clone(),
            Priors::load_default(),
            PastAnswers::parse("date,word\n"),
            cfg,
        );
        let obs = compute_pattern(&w("trace"), &w("plant"));
        s.submit(w("trace"), obs);
        for sug in s.suggest(12) {
            let g = Word::parse(&sug.word).unwrap();
            assert_eq!(
                compute_pattern(&w("trace"), &g),
                obs,
                "hard mode suggested an inconsistent word: {}",
                sug.word
            );
        }
    }

    #[test]
    fn practice_solves_and_reveals() {
        let mut s = small_session(PastAnswerMode::Off).with_secret(w("plant"));
        assert_eq!(s.reveal().as_deref(), Some("plant"));
        let view = s.practice_guess(w("plant"));
        assert!(view.solved);
    }
}
