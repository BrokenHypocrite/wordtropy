# Wordtropy Milestone 2 — Improvements Implementation Plan

> **For agentic workers:** Execute task-by-task with TDD (test → fail → implement → pass →
> commit). Steps use checkbox (`- [ ]`) tracking.

**Goal:** Add the beyond-the-paper improvements to the engine — frequency-weighted priors,
recency-weighted past-answer priors, weighted entropy, an expected-guesses scoring objective
with prior-aware tiebreak, exploratory full-dictionary guessing with pruning, hard mode, and
realized-bits reporting — then prove via the benchmark that the improved mode is **≥ greedy on
both solve rate and average guesses** (acceptance gate).

**Architecture:** New engine modules `priors.rs` (frequency blend + sigmoid), `recency.rs`
(dated past-answers + decay), `scoring.rs` (expected-guesses objective), `explore.rs` (guess
pool selection + pruning); extend `entropy.rs` (weighted), `solver.rs` (EngineMode, hard mode,
realized bits), and the benchmark (modes + gates). Priors are multiplicative weights per word;
the solver consumes a `&[f64]` weight slice aligned to the candidate set.

**Tech Stack:** Rust 1.94, existing deps; no new crates (custom date arithmetic, no `chrono`).

## Global Constraints

- Inherits all M1 global constraints.
- Frequency blend (design §5.6): normalize each source to a percentile rank in [0,1]
  independently; average available sources per word; words in neither source get a small floor
  rank (`MISSING_RANK = 0.0`). Map blended rank → prior via logistic sigmoid
  `1 / (1 + exp(-STEEPNESS*(rank - CENTER)))`, defaults `CENTER=0.5`, `STEEPNESS=10.0`.
- Recency factor (design §5.6.1): `floor + (1-floor)*(1 - exp(-d/τ))`, `d` = days since last
  used (None or d<0 → factor 1.0), defaults `τ=365.0`, `floor=0.02`. Disabled in PaperFaithful;
  benchmark runs with past-answers OFF (secrets include "past" answers).
- Frequency data sources (design §12.3, with deviation noted): Google Books Ngram (3b1b
  `freq_map.json`) + **OpenSubtitles 2018 EN** (hermitdave FrequencyWords) as the
  conversational-English source substituting for BNC (BNC mirrors are dead; OpenSubtitles aligns
  with the paper's "conversational English" future-work framing). Recorded in SOURCES.md.
- EngineMode: `GreedyEntropy` (M1 baseline) | `WeightedTiebreak` (this milestone). `Optimal` is
  M5.
- Acceptance gate: `WeightedTiebreak` ≥ `GreedyEntropy` on solve rate AND average guesses over
  the answer set.

## File structure

- Create `engine/src/priors.rs` — frequency tables, percentile-rank blend, sigmoid → weights.
- Create `engine/src/recency.rs` — civil-date arithmetic, past-answers loader, recency factor.
- Modify `engine/src/entropy.rs` — add `weighted_entropy_of_guess`.
- Create `engine/src/scoring.rs` — `expected_guesses` objective + `best_guess_scored`.
- Create `engine/src/explore.rs` — guess-pool selection (candidates vs full dict) + top-k prune.
- Modify `engine/src/solver.rs` — `EngineMode`, hard-mode filter, weighted play, realized bits.
- Modify `engine/src/lib.rs` — declare new modules.
- Modify `engine/assets/SOURCES.md` — frequency + past-answer provenance/licensing.
- Modify `bench-harness/src/main.rs` — `--mode`, run both modes, print + assert the gate.

---

### Task 1: Frequency priors (`priors.rs`) + assets

**Files:** Create `engine/src/priors.rs`; add `pub mod priors;` to `lib.rs`; assets
`freq_google.tsv`, `freq_subs.tsv` already vendored.

**Interfaces — Produces:**
- `pub struct Priors { weights: std::collections::HashMap<Word, f64> }`
- `pub fn Priors::from_blended(google: &str, subs: &str, cfg: PriorConfig) -> Priors`
- `pub fn Priors::load_default() -> Priors` (embeds the two TSVs via `include_str!`)
- `pub fn Priors::weight(&self, w: &Word) -> f64` (sigmoid prior; words unknown → sigmoid(0))
- `pub fn Priors::weights_for(&self, words: &[Word]) -> Vec<f64>`
- `pub struct PriorConfig { pub center: f64, pub steepness: f64 }` with `Default`
  (center 0.5, steepness 10.0)

**Blend algorithm:** parse each TSV (`word\tvalue`), rank words within each source by value
ascending → percentile in [0,1] (rank i of n → i/(n-1)); for each Wordle word average the
percentiles of the sources that contain it (floor 0.0 if in neither); store blended rank, and
compute `weight = sigmoid(steepness*(rank-center))` on demand.

**Tests (in `priors.rs`):**
- `blend_averages_available_sources`: tiny synthetic TSVs; a word in both sources gets the mean
  of its two percentiles; a word in one source uses that one; a missing word → weight ≈
  sigmoid(steepness*(0-center)) (small but >0).
- `higher_frequency_yields_higher_weight`: among real words, "their"/"about" weight >
  "aalii"/"zymic" weight (load_default).
- `weights_for_aligns_with_input_order`.

- [ ] Write tests → run (fail) → implement → run (pass) → commit
  `feat(engine): frequency-blended sigmoid priors (Google Books + OpenSubtitles)`.

---

### Task 2: Recency-weighted past answers (`recency.rs`)

**Files:** Create `engine/src/recency.rs`; add `pub mod recency;`; asset `past-answers.csv`
already vendored.

**Interfaces — Produces:**
- `pub fn days_from_civil(y: i64, m: u32, d: u32) -> i64` (Hinnant's algorithm; days since
  1970-01-01)
- `pub struct PastAnswers { used: std::collections::HashMap<Word, i64> }` (value = day number)
- `pub fn PastAnswers::load_default() -> PastAnswers` (`include_str!("../assets/past-answers.csv")`,
  parse `date,word`, skip header)
- `pub fn PastAnswers::parse(csv: &str) -> PastAnswers`
- `pub fn PastAnswers::days_since(&self, w: &Word, today: i64) -> Option<i64>`
  (`None` if never used or used in the future relative to `today`)
- `pub fn recency_factor(days_since: Option<i64>, tau: f64, floor: f64) -> f64`
- `pub struct RecencyConfig { pub tau: f64, pub floor: f64, pub today: i64 }`

**Tests:**
- `days_from_civil_known_epochs`: 1970-01-01 → 0; 2021-06-19 → 18797; ordering monotonic.
- `recency_factor_bounds`: `None` → 1.0; `Some(0)` → ≈floor; large `d` → →1.0; monotonic
  increasing in d.
- `days_since_future_use_is_none`: a word dated after `today` returns None.
- `parses_dated_csv`: synthetic CSV; lookups correct.

- [ ] TDD cycle → commit `feat(engine): dated past-answers + recency decay factor`.

---

### Task 3: Weighted entropy (`entropy.rs`)

**Interfaces — Produces:**
- `pub fn weighted_entropy_of_guess(guess: &Word, candidates: &[Word], weights: &[f64]) -> f64`
  — `P[s]` = (summed weight in bucket s) / (total weight); convention `0·log2 0 = 0`.

**Tests:**
- `uniform_weights_match_unweighted`: with all-equal weights, equals `entropy_of_guess`.
- `weighting_shifts_distribution`: a hand-built 2-candidate case where unequal weights change
  the entropy from 1.0 to the expected value (e.g. weights [3,1] → H = 0.811).
- `zero_total_weight_is_zero`.

- [ ] TDD cycle → commit `feat(engine): weighted Shannon entropy over prior mass`.

---

### Task 4: Expected-guesses objective + prior-aware tiebreak (`scoring.rs`)

**Files:** Create `engine/src/scoring.rs`; add `pub mod scoring;`.

**Objective (design §5.7), MINIMIZE:** play g now, then finish.
`score(g) = 1 + Σ_{buckets s ≠ ALL_GREEN} P[s] * future(n_s)`
where `P[s]` = weight fraction of bucket s, `n_s` = candidate count in s, and
`future(n) = 1 + LAMBDA * log2(n)` for `n ≥ 1` (so `future(1)=1`). The ALL_GREEN bucket
(secret == g) contributes 0, naturally rewarding guesses that could win now. `LAMBDA` default
`0.5`, tunable; calibrate on the benchmark to ensure the gate passes.

**Interfaces — Produces:**
- `pub struct ScoreConfig { pub lambda: f64 }` (Default lambda 0.5)
- `pub fn expected_guesses(guess: &Word, candidates: &[Word], weights: &[f64], cfg: ScoreConfig) -> f64`
- `pub fn best_guess_scored(guess_pool: &[Word], candidates: &[Word], weights: &[f64], cfg: ScoreConfig) -> Option<Word>`
  — min score; tiebreak: higher candidate weight, then alphabetical. (`weights` aligned to
  `candidates`; pool words not in candidates get `p_answer = 0`.)

**Tests:**
- `expected_guesses_singleton_is_one`: one candidate → playing it scores 1.0.
- `winning_now_beats_pure_split`: given two guesses with equal split but one is itself a
  candidate (can win now), the candidate scores lower (better).
- `best_guess_scored_tiebreak_prefers_higher_weight`.
- `expected_guesses_monotonic_in_lambda` (sanity).

- [ ] TDD cycle → commit `feat(engine): expected-guesses objective with prior-aware tiebreak`.

---

### Task 5: Exploratory guess pool + pruning (`explore.rs`)

**Files:** Create `engine/src/explore.rs`; add `pub mod explore;`.

**Behavior (design §5.8, improvement E):** when `|candidates| > THRESHOLD`, the guess pool is
the full guess list (exploratory: a non-candidate may split better); otherwise the candidate
set (so we can win outright). Prune the full pool to the top-K by cheap uniform entropy before
the expensive weighted scoring (branch-and-bound style top-k).

**Interfaces — Produces:**
- `pub struct ExploreConfig { pub threshold: usize, pub top_k: usize }` (Default threshold 2,
  top_k 50)
- `pub fn guess_pool<'a>(candidates: &'a [Word], full_guesses: &'a [Word], cfg: ExploreConfig) -> std::borrow::Cow<'a, [Word]>`
  — returns candidates when small, else a top-K prune (by `entropy_of_guess` over candidates) of
  `full_guesses` unioned with `candidates` (so winning words remain reachable).

**Tests:**
- `small_candidate_set_uses_candidates`: `|C| <= threshold` → pool == candidates.
- `large_candidate_set_prunes_full_dict`: `|C| > threshold` → pool length == top_k (+ any
  candidates not already included) and is a subset of full∪candidates.
- `pruned_pool_contains_candidates`: every candidate remains in the pool (can still win).

- [ ] TDD cycle → commit `feat(engine): exploratory guess pool with top-k pruning`.

---

### Task 6: EngineMode, hard mode, weighted play, realized bits (`solver.rs`)

**Interfaces — Produces:**
- `pub enum EngineMode { GreedyEntropy, WeightedTiebreak }`
- `pub fn realized_bits(p_observed: f64) -> f64` (= `-log2(p)`; `p<=0 → 0`)
- `pub fn hard_mode_filter(pool: &[Word], history: &[(Word, Pattern)]) -> Vec<Word>`
  — retain pool words consistent with all prior (guess, pattern) feedback (reuses
  `filter::matches`).
- `pub struct PlayConfig { pub mode: EngineMode, pub hard_mode: bool, pub pool: CandidatePool,
  pub explore: ExploreConfig, pub score: ScoreConfig }`
- `pub fn play_with(secret, opener, guesses, answers, priors: &Priors, cfg: PlayConfig, max_guesses) -> GameResult`
  — GreedyEntropy reproduces M1 `play`; WeightedTiebreak uses `guess_pool` + `best_guess_scored`
  with prior weights; hard mode restricts the guess pool to feedback-consistent words.

**Tests:**
- `realized_bits_examples`: `p=0.5 → 1.0`; `p=0.25 → 2.0`; `p=0 → 0`.
- `hard_mode_filter_respects_history`: after a (guess,pattern), pool reduced to consistent words.
- `weighted_play_solves_known_secret`: `play_with` WeightedTiebreak solves a small case.
- `greedy_mode_matches_m1_play`: `play_with` GreedyEntropy on a case equals M1 `play`.

- [ ] TDD cycle → commit `feat(engine): engine modes, hard mode, weighted play, realized bits`.

---

### Task 7: Benchmark modes + acceptance gate

**Files:** Modify `bench-harness/src/main.rs`.

**Behavior:** add `--mode greedy|weighted` and `--pool`; for `weighted`, load default priors
(past-answers OFF), use `play_with`. Add a `--gate` flag (or a combined run) that runs both
modes on the answer-set pool and asserts WeightedTiebreak ≥ GreedyEntropy on solve rate and
average; exit non-zero if violated. Print per-mode summary + histogram.

**Tests (in harness):**
- `weighted_mode_runs_small`: smoke that weighted play returns solved on a known secret.

- [ ] Implement → `cargo test -p wordtropy-bench --release` → run:
  - `cargo run -q -p wordtropy-bench --release -- --pool answers --mode greedy`
  - `cargo run -q -p wordtropy-bench --release -- --pool answers --mode weighted`
  - `cargo run -q -p wordtropy-bench --release -- --gate`
  Calibrate `LAMBDA`/`threshold`/`top_k` if the gate fails. Record numbers.
- [ ] Commit `feat(bench): engine-mode benchmark + acceptance gate`.

---

### Task 8: SOURCES.md + PROGRESS update + milestone commit

- [ ] Update `engine/assets/SOURCES.md` with frequency + past-answer provenance, the BNC→
  OpenSubtitles substitution, and licensing notes.
- [ ] Update `PROGRESS.md` Milestone 2 section with measured greedy-vs-weighted results and the
  gate outcome.
- [ ] Commit `docs: milestone 2 complete — improvements + acceptance gate`.
- [ ] Check in with the user before Milestone 3 (UI).

---

## Self-Review

**Spec coverage:** §5.6 priors → T1; §5.6.1 recency → T2; §5.5 weighted entropy → T3; §5.7
objective+tiebreak → T4; §5.8 exploratory + improvement E pruning → T5; §5.11 hard mode +
EngineMode → T6; §5.12 realized bits → T6; §9 acceptance gate → T7. Lookahead (§5.9) and
optimal (§5.10) are M4/M5 by design.

**Deviation flagged:** BNC unavailable → OpenSubtitles substituted as the conversational-English
source (recorded; user to confirm at M2 boundary).

**Calibration note:** `LAMBDA`, `threshold`, `top_k` are tunable; the acceptance gate (T7) is
the objective check that the improved mode beats greedy. If defaults miss, tune and re-run.
