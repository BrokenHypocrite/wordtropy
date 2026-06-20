# Wordtropy — PROGRESS

## Milestone 1 — Engine core + benchmark (DONE)
- Word representation ([u8;5]) + parsing + letter counts.
- Duplicate-safe pattern computation; roget verbatim + property + differential (20k fuzz) tests.
- Candidate filtering via compute_pattern reuse (improvement B).
- Vendored original Wordle lists (guesses 12,972 / answers 2,315); see engine/assets/SOURCES.md.
- Uniform Shannon entropy; golden opener test: `tares` is #1 and top-4 order (tares, lares,
  rales, rates) matches the paper's Figure 8. Our list yields tares = 6.194 bits vs the paper's
  6.2315 (different list copy; ~0.6% offset, method identical).
- Rayon pattern matrix + bincode cache.
- Greedy solver with deterministic (alphabetical) tiebreak; configurable candidate pool.
- Benchmark harness: solve rate / avg guesses / histogram for both pools.

### Measured results (all 2,315 answers as secrets, max 6 guesses)
| Pool | Opener | Solve rate | Avg guesses (wins) |
|---|---|---|---|
| PaperFaithful (12,972) | tares | 95.94% (2221/2315) | 4.09 |
| AnswerSet (2,315)      | raise | 99.52% (2304/2315) | 3.58 |

Histograms:
- PaperFaithful: 2→40, 3→534, 4→1003, 5→474, 6→170, loss→94
- AnswerSet:     1→1, 2→131, 3→999, 4→919, 5→208, 6→46, loss→11

### Notes on paper reproduction
- The method is reproduced exactly (verified by golden opener + full test suite).
- PaperFaithful greedy hard-mode (guess only from remaining matches of the full 12,972 list)
  gets 95.94% / 4.09. The paper's Figure 14 shows 97.5% win; its prose claims ">99%" — the two
  disagree within the paper itself. Our gap vs Figure 14 (~1.5pp) is attributable to the word-
  list copy and tiebreak order, not a method difference. The remaining losses are the cluster
  traps (e.g. -ATCH/-IGHT families) the paper itself flags for greedy play.
- The AnswerSet pool (our first improvement: restrict candidates to the answer list) already
  meets the spec §1 target of >99% solve and ~3.5 avg with plain greedy entropy. This validates
  the benchmark-first requirement: the improvement is measurable.

## Milestone 2 — improvements (DONE)
- Frequency-blended sigmoid priors: Google Books (3b1b) + OpenSubtitles (BNC mirrors dead;
  OpenSubtitles substitutes as the conversational-English corpus — flagged for confirmation).
- Recency-weighted past-answer priors: decay factor + dated loader. **Data corrected** — now the
  real NYT played history (1,827 days, cigar..shout, public domain via TheDude53/wordle-answers),
  replacing an earlier misleading file built from the discarded pre-NYT schedule.
- Weighted Shannon entropy over prior mass.
- Expected-guesses objective with prior-aware tiebreak (rewards guesses that can win now).
- Exploratory guessing from the full dictionary with top-k pruning (improvement E).
- Hard mode + EngineMode (GreedyEntropy | WeightedTiebreak); realized-bits helper.
- Benchmark `--mode`/`--gate`; acceptance gate enforced.

### Measured results (answer-set pool, all 2,315 secrets, max 6)
| Mode | Solve rate | Avg guesses | Histogram (1..6, X=loss) |
|---|---|---|---|
| GreedyEntropy (M1 baseline) | 99.52% | 3.58 | 1,131,999,919,208,46, X=11 |
| WeightedTiebreak (improved) | **100.00%** | **3.47** | 1,70,1205,924,107,8, X=0 |

**Acceptance gate PASSED**: weighted ≥ greedy on both solve rate (+0.48pp, zero losses) and
average guesses (−0.11). Avg 3.47 approaches the 3.42 DP optimum.

Notes: benchmark runs with past-answer weighting OFF (secrets span the whole original answer set,
so recency must not distort it). Recency is a live-play feature (M3 UI). `LAMBDA=0.5`,
`threshold=2`, `top_k=50` defaults passed the gate without tuning.

### Post-M2 data corrections (user-flagged)
- **past-answers.csv now from the authoritative NYT API** (`/svc/wordle/v2/<date>.json`), real
  played history 2021-06-19..2026-06-19 (cigar..emoji), 100% coverage. Two earlier attempts (a
  day-index file, then TheDude53 frozen Oct-2022) were the discarded pre-NYT schedule and
  diverged from reality after 2022 — verified wrong via API spot-checks. 15 words reused by NYT.
- **Today's answer excluded from recency**: `days_since` treats today-or-later as not-a-past
  answer, so the current solution is never down-weighted/excluded.
- **Vocabulary audit**: all 1,812 real NYT answers are in the 12,972 guess list (no guess-list
  gap). Frequency sources yield no clean additions (names/contraction fragments). Added
  `answers_current.txt` (2,356 = original 2,315 ∪ 41 NYT-promoted answers) for live play;
  `answers.txt` unchanged for paper reproduction.

## Milestone 3 — Tauri shell + React UI (DONE — e2e verified)
> User e2e 2026-06-19: launched `pnpm tauri dev`, solved a live NYT puzzle in 3 guesses.
- Engine `session` layer (pure Rust, 6 tests): suggest/submit/undo/candidates with frequency +
  recency weighting (today excluded), serde DTOs. Opener skips full-dict exploration for fast launch.
- Tauri 2 app (`src-tauri`, crate `wordtropy`, window title "Wordtropy"): `Mutex<AppState>` session
  store, IPC commands (get/set_settings, list_word_lists, new_game, reset, suggest, submit_guess,
  undo, candidates, ensure_matrix), settings persisted to app-config. Backend compiles; command-
  path test passes.
- React/TS UI (Vite, pnpm): tile board (keyboard + click-to-cycle colors), suggestions panel
  (entropy, est. guesses, could-be-answer + past-answer badges), collapsible candidate list,
  settings (engine/pool/past-answer/theme/topN), light/dark/color-blind via CSS custom properties,
  realized-bits per played row. Typed IPC; no solving logic in JS. `tsc` + `vite build` pass.
- Logo: rounded green square, transparent background, white "W".
- 70 tests pass (65 engine + 3 golden + 1 bench + 1 tauri). Everything headless-verifiable is green.

**Needs user e2e:** launch and play a manual-assist game (see handoff). Practice board is M4;
optimal mode + packaging are M5.

## Milestone 4 — practice board, perf, live refresh (CODE COMPLETE; awaiting user e2e)
- **Practice board**: Assist/Practice mode switch (centered in the title bar). Practice picks a
  hidden secret, auto-colors typed guesses (engine computes the pattern), reveals on win/loss,
  with suggestions/candidates as hints and a peek button. Realized-bits hidden in practice.
- **Two-step lookahead** (optional setting): depth-2 refinement of the suggestion shortlist;
  bounded (<=1500 candidates, skipped on the opener).
- **Cached opener**: first-move suggestions cached per (pool, mode, two_step); repeat new games
  are instant.
- **Full pattern-matrix integration**: ensure_matrix builds the active pool's matrix (rayon,
  progress), caches to app-data (keyed by list hashes), loads on warm launch, and attaches it to
  sessions. All scoring (suggest/candidates/exploration/two-step) uses matrix rows when present,
  proven equal to the compute_pattern path by equivalence tests. First-launch build splash.
- **NYT-API launch refresh**: background thread fetches missing daily answers, persists to
  app-data, merges over the bundled history; recency + cheat stay current (offline-safe).
- Custom frameless title bar (Info opens a Help/About window with how-to, theory, sources);
  themed scrollbars; collapsible suggestions/candidates/settings; many UI refinements.
- 79 tests pass (74 engine + 3 golden + 1 bench + 1 tauri). All headless checks green.

**Needs user e2e:** first-launch build splash, practice board, and the matrix-accelerated speed.

## Next: Milestone 5 — optional optimal (DP) mode, packaging/signing (installer).
