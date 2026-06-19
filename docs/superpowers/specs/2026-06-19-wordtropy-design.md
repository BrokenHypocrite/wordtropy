# Wordtropy — Design Document

**Date:** 2026-06-19
**Status:** Awaiting user review
**Source spec:** `wordle-solver-spec.md` (authoritative)
**Background:** Aladaileh, Stephens, Alqaisi, Wu (2026), *Solving Wordle Using Information Theory*, NEJCS 8(1) Art. 6

Wordtropy is a Windows Wordle solver: a pure-Rust entropy/solving engine behind a Tauri 2
desktop shell with a React + TypeScript UI. It implements the paper's Shannon-entropy
method **and** the improvements beyond it (frequency-weighted priors, expected-guesses
scoring/tiebreak, exploratory guessing from the full dictionary, two-step lookahead, and an
optional precomputed exact-optimal mode). The crate, binary, and window title are all named
*Wordtropy*.

---

## 1. Goals & success criteria

- Suggest the next best guess at every step, with a friendly tile-based UI, and always show
  *why* (entropy, remaining candidates, est. guesses-to-go, realized vs. expected bits).
- Beat the paper's baseline: target **>99% solve rate** and **~3.5 average guesses** on the
  answer set; the optional optimal mode targets **≤5 max / ~3.42 average**.
- Single-click Windows installer; instant warm startup via cached matrix + precomputed opener.

**Acceptance gates (measured by the headless harness):**
- Weighted+tiebreak mode ≥ greedy on *both* solve rate and average guesses.
- Optimal mode hits ≤5 max / ~3.42 average.
- Golden first-guess: paper-faithful mode reproduces `tares` = 6.2315 (and the Figure 8 top-10
  ordering) for the original list.

## 2. Key reproduction insight (candidate-pool configurability)

The paper computes the letter-state probability `P[s]` over the **full 12,972-word list**
(Eq. 3 denominator is 12,972; Known Limitations confirms it "always takes the total 12,972
words as the basis for any calculation"). To reproduce Figure 8 exactly (`tares` = 6.231549,
`lares` = 6.211607, …) the candidate/probability pool must be that full list. The
standard/stronger approach (3Blue1Brown; what trends toward ~3.5 avg) buckets the **2,315
answer set** instead.

**Decision:** the candidate pool is an explicit engine parameter:
- `PaperFaithful` — pool = full guess list (~12,972). Reproduces the paper's golden numbers.
- `AnswerSet` — pool = answer list (~2,315). The default for the improved engine.

This makes "reproduce the paper" and "improve on the paper" two configurations of one engine,
and lets the benchmark quantify the answer-set restriction as its own win.

Memory note: `PaperFaithful` implies a working matrix up to 12,972×12,972 ≈ 168 MB. We avoid
materializing that by computing patterns on the fly (rayon, roget-style) for that pool, while
the `AnswerSet` pool uses the cached 12,972×2,315 ≈ 30 MB matrix.

## 3. Stack

| Layer | Choice |
|---|---|
| Desktop shell | Tauri 2.x |
| Core engine | Rust, standalone library crate (`engine/`) |
| UI | React + TypeScript (Vite) |
| Parallelism | `rayon` |
| Serialization / cache | `serde`, `bincode`, optional `memmap2` |
| Bench/CLI | `clap`, `criterion` |

The engine has **no Tauri dependency** so it is unit-tested and benchmarked headlessly.

## 4. Architecture

```
React/TS frontend  ──invoke──►  Tauri commands (#[tauri::command])  ──►  engine (Rust lib)
        ▲                                                                    │
        └───────────────── events (matrix-progress, results) ◄──────────────┘
```

- **Frontend** holds UI state (tiles, history, settings) and calls Tauri commands. No solving
  logic in JS.
- **Engine** is a pure-Rust library crate wrapping all solving logic.
- **bench-harness** is a separate headless binary linking the engine directly (no Tauri).
- **Assets** (word lists, frequency data, precomputed opener) ship in the bundle; a writable
  app-data dir holds the pattern-matrix cache and user settings.

### 4.1 Repository layout

```
wordtropy/
├─ engine/                    # pure Rust lib crate
│  ├─ src/
│  │  ├─ lib.rs               # public API surface
│  │  ├─ words.rs             # [u8;5] packing, letter-count tables, list loading
│  │  ├─ pattern.rs           # compute_pattern (two-pass), base-3 encode/decode
│  │  ├─ matrix.rs            # rayon pattern-matrix build + bincode cache (keyed by hashes)
│  │  ├─ filter.rs            # candidate filtering via re-run compute_pattern (improvement B)
│  │  ├─ entropy.rs           # weighted/unweighted entropy over a candidate pool
│  │  ├─ priors.rs            # frequency blend (Ngram + BNC) → sigmoid prior
│  │  ├─ scoring.rs           # expected-guesses objective + deterministic tiebreak (C)
│  │  ├─ explore.rs           # full-dictionary exploratory scoring + B&B pruning (E)
│  │  ├─ lookahead.rs         # two-step lookahead (M2+/M4)
│  │  ├─ optimal.rs           # precomputed decision-tree mode (M5)
│  │  └─ session.rs           # game state, submit/undo, suggest orchestration
│  ├─ benches/                # criterion: compute_pattern, suggest hot paths
│  ├─ tests/                  # roget pattern cases + property/differential tests
│  └─ assets/                 # guesses.txt, answers.txt, freq data, past-answers.txt
├─ bench-harness/             # headless bin: all secrets × engine modes → metrics
├─ src-tauri/                 # M3+ : commands wrapping engine, events, settings persistence
├─ src/                       # M3+ : React/TS UI
└─ docs/superpowers/specs/    # this document
```

Files are kept under ~300 lines; the module split above is the primary extraction strategy.

## 5. Engine design

### 5.1 Word lists

- **Guess list** (`guesses`): all valid 5-letter guesses (~12,972 original).
- **Answer list** (`answers`): candidate secret words (~2,315 original). Filtered as feedback
  arrives.
- Lists are **swappable** (configurable path/id). We ship only the original list for now.
- A `past-answers.csv` (date,word) ships to drive **recency-weighted past-answer priors**
  (§5.6.1). Carries dates (not just words) so penalties can decay with age. It is a **living,
  swappable/updatable asset** covering Wordle #1 (2021-06-19) onward, including the entire NYT
  era; the NYT-takeover date (~2022-02) is marked in the data.
- **"Full-list-as-answers" safety toggle** — for solving current/curated NYT puzzles where the
  answer pool has drifted from the original 2,315, allow the answer pool to be the full guess
  list so the solver never wrongly excludes the true secret.

> **NYT note:** NYT curates answers and abandoned the fixed original order post-2022, so the
> live answer set is fuzzy. Original lists reproduce the paper; the safety toggle covers live
> play. We do not bundle a separate curated list at this time.

### 5.2 Word representation

Pack each word as `[u8; 5]` (ASCII), per roget, for cache-friendly comparison. Precompute a
per-word 26-entry letter-count table to drive the duplicate-letter logic.

### 5.3 Pattern computation (get this exactly right)

Per position: gray (0), yellow (1), green (2). Encode the 5-position pattern base-3 → `0..=242`
in a `u8`. **Two-pass** algorithm:

```
fn compute_pattern(guess, answer) -> u8:
    result = [Gray; 5]
    counts = letter_counts(answer)
    for i in 0..5:                      # Pass 1: greens consume budget
        if guess[i] == answer[i]:
            result[i] = Green; counts[guess[i]] -= 1
    for i in 0..5:                      # Pass 2: yellows only if budget remains
        if result[i] == Gray and counts[guess[i]] > 0:
            result[i] = Yellow; counts[guess[i]] -= 1
    return encode_base3(result)
```

**Testing (improvements A & B):**
- Port roget's pattern test cases **verbatim** (all-green, all-gray, all-yellow, repeat-green,
  repeated-letter edge cases).
- **Property tests:** `compute_pattern(g, g)` is all-green; total green+yellow for any letter
  never exceeds that letter's count in the answer; encode/decode round-trips for all 0..=242.
- **Differential test:** fuzz random guess/answer pairs against an independent naive reference
  implementation.
- Candidate filtering (`filter.rs`) keeps `c` iff `compute_pattern(guess, c) == observed`,
  reusing the same routine rather than re-deriving constraints (removes a second dup-letter bug
  surface).

### 5.4 Pattern matrix + caching

- Precompute `pattern[guess][answer] : u8` over `guesses × answers` (~30 MB for the answer-set
  pool). Build with `rayon` (parallel over guesses), emitting progress for the UI splash.
- Cache to app-data via `bincode`, keyed by `(guess_list_hash, answer_list_hash)` so changing
  lists rebuilds correctly. `memmap2` optional for fast warm load.
- `PaperFaithful` pool computes patterns on the fly (no 168 MB materialization).

### 5.5 Entropy (paper baseline)

For guess `g` over candidate pool `C`, bucket by `pattern[g][c]`, form distribution `P[s]`,
then `H(g) = -Σ_s P[s] log2 P[s]`; pick the max. Reproduces the paper under `PaperFaithful`.

### 5.6 Frequency-weighted priors (improvement)

- Load **both** Google Books Ngram-derived and BNC/Kilgarriff frequencies.
- **Blend:** normalize each source to a percentile rank independently; average the available
  sources per word (a word present in only one source uses that source; words in neither get a
  low-frequency floor).
- Map blended rank → prior via a **sigmoid** (center + steepness exposed as advanced settings),
  3b1b-style: common words get most of the mass, obscure words near-zero.
- Priors feed (1) **weighted entropy** — `P[s]` = normalized summed prior mass of the bucket —
  and (2) the scoring objective below.
- Licenses for both datasets verified before vendoring; recorded in `engine/assets/LICENSES.md`.

### 5.6.1 Recency-weighted past-answer priors (improvement)

NYT has not repeated an answer to date and actively avoids reuse, so a recently used word is
very unlikely to be today's secret — but "never repeats" is an unproven bet, and old archive
puzzles reuse old answers. So rather than a hard exclude, apply a **recency-decayed
multiplicative penalty** to each word's prior:

```
prior(word)        = freq_prior(word) × recency_factor(word)      # then normalized
recency_factor(d)  = floor + (1 - floor) · (1 - exp(-d / τ))
```

- `d` = days since the word was last an answer (from `past-answers.csv`); never used → factor = 1.
- Very recent (`d` small) → factor ≈ `floor` (heavily suppressed). Long ago (`d → ∞`) →
  factor → 1 (no penalty), so old answers can resurface if frequency/entropy still rate them
  highly.
- `τ` (decay constant, default ≈ 365 days) and `floor` (default near 0) are advanced settings.

This is a multiplicative factor on the existing prior (§5.6), composing cleanly with the
frequency blend, and is **disabled in `PaperFaithful` mode** (the paper never excludes past
answers). Setting `pastAnswerMode = HardExclude` collapses the factor to 0 for any used word;
`Off` collapses it to 1.

**Setting:** `pastAnswerMode = Off | RecencyWeighted (default for live play) | HardExclude`.

### 5.7 Guess-selection objective (improvement)

Minimize approximate **expected remaining guesses**:

```
score(g) = p_answer(g) * 1
         + (1 - p_answer(g)) * (1 + expected_guesses_after(g))
```

- `p_answer(g)` = prior probability `g` is the secret (0 if `g` isn't a candidate).
- `expected_guesses_after(g)` estimated from post-guess entropy (more entropy now → fewer
  guesses later); a 3b1b-style estimator, calibrated against the benchmark.
- **Deterministic tiebreak (improvement C):** ties broken by higher prior, then alphabetical,
  for reproducible benchmark numbers run-to-run.
- Net effect: among near-equal-entropy guesses, prefer one that *could* win outright — fixes
  the slate/stale/steal/least cluster trap the paper flags.

### 5.8 Exploratory guesses from the full dictionary (improvement)

When `|C|` is above a threshold, score **all `guesses`**, not just remaining candidates — a
non-candidate word often splits the remaining set better. Below the threshold, bias toward
candidates so the solver can win outright. **Improvement E:** branch-and-bound / top-k pruning
over the 12,972 guesses to hold the `<100 ms` target. Threshold exposed as a setting.

### 5.9 Two-step lookahead (improvement)

For the first guess (and optionally the second), evaluate expected score one ply deeper. The
opener is fixed, so **precompute it offline and hardcode/cache it** (instant first suggestion).
Deeper lookahead gated behind a setting (the expensive path). [M2 estimator; M4 opener
precompute.]

### 5.10 Optional exact/optimal mode [M5]

Ship a precomputed **decision tree** (Bertsimas–Paskov DP) guaranteeing ≤5 guesses, ~3.42 avg.
Selectable engine mode.

### 5.11 Engine modes & hard mode

`EngineMode = GreedyEntropy | WeightedTiebreak | Optimal`. Hard-mode toggle (off by default)
restricts guesses to words consistent with all revealed feedback.

### 5.12 Realized vs. expected bits (improvement D)

After each guess, report **actual bits gained** (`-log2(P[observed_pattern])`) alongside the
expected entropy — matching the paper's own output ("Actual Bits: …") for interpretability.

## 6. Tauri command API (M3+)

```ts
get_settings(): Settings
set_settings(s: Settings): void
list_word_lists(): WordListInfo[]
new_game(opts: { hardMode: boolean; engine: EngineMode; listId: string }): SessionId
reset(session: SessionId): void
suggest(session: SessionId, topN: number): Suggestion[]
//   Suggestion = { word, entropy, expGuesses, isCandidate, prior, pastAnswer? }
//   pastAnswer = { lastUsed: ISODate; daysAgo: number; recencyFactor: number } | null
submit_guess(session: SessionId, guess: string, pattern: Tile[5]): GameState
undo(session: SessionId): GameState
candidates(session: SessionId, limit: number): { total: number; words: WeightedWord[] }
//   WeightedWord = { word, prior, pastAnswer? }   // same pastAnswer shape as above
ensure_matrix(listId: string): void   // emits "matrix-progress" events
```

`Tile = "gray" | "yellow" | "green"`. Long ops (`ensure_matrix`, deep lookahead) run on a
background thread and emit progress; never block the UI thread.

## 7. Frontend / UX (M3+)

- **Tile board:** 6×5 grid; click a tile to cycle gray→yellow→green; type letters or accept a
  suggestion; Enter submits a row.
- **Suggestions panel:** top-N with entropy, remaining-candidate count, est. guesses-to-go, a
  badge if the word could be the answer, and realized-vs-expected bits after submission.
- **Past-answer indicator:** any word that was a previous answer shows a badge (e.g. a small
  clock/history icon) in both the suggestions panel and the candidate list, with a tooltip
  giving the date last used and how long ago ("used 142 days ago — 2026-01-28"). Intensity/
  color reflects recency (recent = strong, faded as it ages) so the down-weighting is visible
  at a glance. Hidden when `pastAnswerMode = Off`; under `HardExclude` such words don't appear
  as candidates at all (but can still show in suggestions as exploratory guesses, badged).
- **Candidate list:** collapsible, shows the shrinking set + prior weights + count + the
  past-answer badge.
- **Controls:** Undo, Reset, "I played a different word" (free-type guess + pattern), copy
  result.
- **Settings:** engine mode, hard mode, word list, past-answer mode
  (Off/RecencyWeighted/HardExclude) + decay τ and floor (advanced), exploratory threshold,
  prior sigmoid (advanced), theme.
- **Theming:** light/dark + color-blind palette.
- **First launch:** matrix-build progress splash; warm launches instant via cache + hardcoded
  opener.

## 8. Performance targets

- Cold first launch (matrix build): a few seconds, with progress.
- Warm launch: <1 s; first suggestion instant (precomputed opener).
- `suggest` after each guess: <100 ms typical.

## 9. Testing & validation

- **Unit:** pattern computation incl. all duplicate-letter edges (roget verbatim + property +
  differential); candidate filtering; encode/decode round-trips.
- **Benchmark harness (headless):** run all answers as secrets per engine mode; report solve
  rate, average guesses, and the guess-count histogram (reproduce Figures 13–14).
- **Acceptance gates** as in §1; checked by the harness and (later) in CI.
- **Golden first guesses** asserted per list/mode.

## 10. Build & packaging [M5]

Tauri bundler → Windows `.msi` (WiX) and/or `.exe` (NSIS); single-file installer, no runtime
deps. Word lists + frequency data + precomputed opener embedded; matrix cache builds into
app-data on first run. Code-signing optional but recommended (SmartScreen).

## 11. Milestones

1. **Engine core (headless paper reproduction + benchmark — HARD GATE, no UI):** lists +
   `[u8;5]` packing; `compute_pattern` + roget/property/differential tests; candidate filter
   (B); pattern matrix + bincode cache; greedy entropy + deterministic tiebreak (C);
   configurable candidate pool (§2); **benchmark harness** → solve rate / avg / histogram;
   golden `tares` = 6.2315 test; reproduce the paper's >99% solve + average.
2. **Improvements:** frequency priors (Ngram+BNC blend), recency-weighted past-answer priors
   (§5.6.1), expected-guesses objective + tiebreak,
   exploratory guessing + B&B pruning (E), hard mode, realized-bits reporting (D); harness
   acceptance gates (weighted+tiebreak ≥ greedy on both metrics).
3. **Tauri shell + React UI:** tile board, suggestions, candidates, settings, theming;
   manual-assist flow end to end.
4. **Practice board** + opener precompute (lookahead) + instant startup.
5. **Optimal mode** (precomputed decision tree), color-blind palette, packaging/signing.

Commit at each milestone boundary with a short PROGRESS note; check in with the user before
advancing.

## 12. Resolved decisions

1. **Interaction model:** manual-assist + in-app practice board. No browser-extension auto-read.
2. **Optimal/DP mode:** in scope, built last (Milestone 5).
3. **Frequency data:** Google Books Ngram-derived **and** BNC/Kilgarriff, blended (averaged
   percentile ranks). Licenses verified before vendoring.
4. **Word-list provenance:** bundle the original Wordle lists (personal project, likely not
   public); lists swappable by design; ship only the original set for now; add a
   "full-list-as-answers" safety toggle for live/curated puzzles.
   Past answers handled via **recency-weighted priors** (§5.6.1), not a binary exclude:
   `pastAnswerMode = Off | RecencyWeighted (default live) | HardExclude`; ships an updatable
   `past-answers.csv` (date,word) from Wordle #1 onward.
5. **Extra improvements adopted:** A (property/differential pattern tests), B (filter via
   re-run `compute_pattern`), C (deterministic tiebreak), D (realized-vs-expected bits in UI),
   E (branch-and-bound pruning for exploratory scoring).

## 13. Licensing to verify before vendoring (tracked, M2)

- Google Books Ngram-derived frequency data — redistribution terms.
- BNC / Kilgarriff frequency list — redistribution terms.
- Reference projects (roget MIT/Apache; neofight78 MIT/Apache; rs-wordle-solver — check) used
  for *inspiration*; no code vendored without license confirmation.
- Original Wordle word lists — user accepts bundling for this personal, non-public project.
- Past-answers dataset (date,word) — community-sourced, informal/no formal license; factual
  data but compilation is community-maintained. Acceptable for this personal project; flagged.
  Living dataset — shipped as an updatable asset.

## 14. References

- Aladaileh, Stephens, Alqaisi, Wu (2026). *Solving Wordle Using Information Theory*, NEJCS 8(1) Art. 6.
- Bertsimas & Paskov (2022). *An exact and interpretable solution to Wordle.*
- `jonhoo/roget`; `rs-wordle-solver`; `neofight78/wordle-solver`; `strohs/wordle-solver-rust`.
- 3Blue1Brown, *Solving Wordle using information theory*.
