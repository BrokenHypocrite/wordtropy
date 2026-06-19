# Wordle Solver — Technical Spec

A standalone, user-friendly Wordle solver for Windows. Rust core (entropy + solving engine) behind a Tauri 2 desktop shell, with a React + TypeScript UI. Implements the entropy method from Aladaileh et al. (2026), *Solving Wordle Using Information Theory*, **plus the improvements beyond the paper** (frequency-weighted priors, exploratory guessing, smart tiebreaking, lookahead, and an optional exact-optimal mode).

---

## 1. Goals

- Suggest the next best guess at every step, with a friendly tile-based UI.
- Beat the paper's baseline: aim for **>99% solve rate** and **~3.5 average guesses** on the answer set (the paper's greedy method gets >99% solve but a worse average; optimal DP is ~3.42).
- Stay interpretable: always show *why* a guess is suggested (entropy, remaining candidates, est. guesses-to-go).
- Single-click Windows installer; instant startup (precomputed opener).

## 2. Stack

| Layer | Choice |
|---|---|
| Desktop shell | Tauri 2.x |
| Core engine | Rust (in `src-tauri`) |
| UI | React + TypeScript (Vite) |
| Parallelism | `rayon` |
| Serialization / cache | `serde`, `bincode`, optional `memmap2` |
| CLI mode (optional) | `clap` |

**Reference projects** (for inspiration, not hard dependencies unless noted):
- `jonhoo/roget` — Rust, 3b1b-inspired; byte-packed words, Ngram frequency dictionary, fast pattern computation. Best reference for the engine and performance. (MIT/Apache)
- `rs-wordle-solver` (crates.io) — published library with multiple algorithms, score caching, hard-mode support, original + "improved" word lists. Optionally pull in as a dependency to bootstrap, or mine for algorithm structure. (Check license before vendoring.)
- `neofight78/wordle-solver` — frequency-sorted (BNC), hard mode, "human" non-obscure guesses, benchmark binary. (MIT/Apache)
- `strohs/wordle-solver-rust` — closest to our manual-assist UX (c/m/w pattern input).
- Web UIs to copy layout from: any Reactle-style board for the tile grid; the WordleSolver Chrome-extension overlay for the suggestions panel.

## 3. Architecture

```
React/TS frontend  ──invoke──►  Tauri commands (#[tauri::command])  ──►  Rust solver engine
        ▲                                                                      │
        └───────────────── events (progress, results) ◄───────────────────────┘
```

- **Frontend** holds UI state (tiles, history, settings) and calls Tauri commands. No solving logic in JS.
- **Engine** is a pure-Rust library crate (`engine/`) wrapped by the Tauri app, so it can be unit-tested and benchmarked headlessly.
- **Assets** (word lists, frequency data, precomputed caches) ship in the bundle; a writable app-data dir holds the pattern-matrix cache and user settings.

## 4. Interaction model

**Primary — Manual assist.** User plays Wordle wherever they like and mirrors the colors into our tile board; app suggests the next guess. Works for the real NYT puzzle, archives, clones, anything.

**Secondary — In-app practice board.** Our own Wordle implementation (random or specific secret word) so the user can play and get hints in one window. Doubles as a manual test/QA surface.

> **Decision to confirm:** if you actually want to read the *live NYT board automatically*, a Tauri app is the wrong shape — that wants a browser extension or an injected webview (with ToS/anti-bot caveats). Easiest clean path is manual-assist + practice board as above. Flag if you want me to spec the extension route instead.

## 5. Solver engine

### 5.1 Word lists

- **Guess list** (`guesses`): all valid 5-letter guesses (~12,972 original Wordle list).
- **Answer/solution list** (`answers`): candidate secret words (~2,315 original list). Engine filters this set as feedback arrives.
- Let the user choose the active lists in settings:
  - *Original Wordle* (pre-NYT) — matches the paper.
  - *Current/curated* — NYT-era answers; note answers get retired daily.
  - *"Common only"* — frequency-thresholded, fewer obscure words.
- **Auto-exclude past answers** option (the paper notes it never does this). Ship a `past-answers.txt`; updateable.

### 5.2 Word representation

Pack each word as `[u8; 5]` (ASCII), per roget, for cache-friendly comparison. Precompute per-word letter-count tables for the duplicate-letter logic.

### 5.3 Feedback / pattern computation (get this exactly right)

Each position is gray (0), yellow (1), or green (2). Encode a full pattern as base-3 → `0..=242`, fits in a `u8`. **Two-pass algorithm to handle duplicate letters correctly** (the classic bug):

```
fn compute_pattern(guess, answer) -> u8:
    result = [Gray; 5]
    counts = letter_counts(answer)
    # Pass 1: greens, consuming letter budget
    for i in 0..5:
        if guess[i] == answer[i]:
            result[i] = Green
            counts[guess[i]] -= 1
    # Pass 2: yellows, only if budget remains
    for i in 0..5:
        if result[i] == Gray and counts[guess[i]] > 0:
            result[i] = Yellow
            counts[guess[i]] -= 1
    return encode_base3(result)
```

Copy roget's test cases (all-green, all-gray, all-yellow, repeat-green, etc.) verbatim into the test suite.

### 5.4 Pattern matrix + caching

- Precompute `pattern[guess][answer] : u8` over `guesses × answers`. ~12,972 × 2,315 ≈ 30M entries ≈ **30 MB** — fine to compute once and cache to app-data (bincode, optionally mmap).
- Build with `rayon` (parallel over guesses), emit progress events to the frontend (first-launch splash/progress bar).
- Cache keyed by `(guess_list_hash, answer_list_hash)` so changing lists rebuilds correctly.

### 5.5 Entropy (paper baseline)

For a guess `g` against the current candidate set `C`, bucket candidates by `pattern[g][c]`, get the distribution `P[s]`, then:

```
H(g) = -Σ_s P[s] log2 P[s]
```

Pick the max. This alone reproduces the paper.

### 5.6 Improvement — frequency-weighted priors (the "future work")

Instead of uniform candidate probability, weight each candidate by how likely it is to be a real answer:

- Load word frequencies (Google Books Ngram or BNC/Kilgarriff list).
- Map frequency → prior via a **sigmoid over frequency rank** (3b1b's approach): common words get most of the mass, rare/obscure words get near-zero. Expose the sigmoid's center/steepness as advanced settings.
- Use priors in two places:
  1. **Weighted entropy** — `P[s]` becomes the summed prior mass of candidates in bucket `s` (normalized).
  2. **Tiebreak / objective** below.

### 5.7 Improvement — guess selection objective

Don't pick on raw entropy alone. Approximate **expected remaining guesses** and minimize it:

```
score(g) = p_answer(g) * 1
         + (1 - p_answer(g)) * (1 + expected_guesses_after(g))
```

- `p_answer(g)` = prior probability that `g` itself is the secret (0 if `g` isn't a candidate).
- `expected_guesses_after(g)` estimated from the post-guess entropy (more entropy now → fewer guesses later). A simple, well-behaved estimator from 3b1b works; calibrate against the benchmark.
- Net effect: among near-equal-entropy guesses, prefer one that **could be the answer** (chance to just win), which directly fixes the slate/stale/steal/least cluster trap the paper flags.

### 5.8 Improvement — exploratory guesses from the full dictionary

The paper only guesses still-matching candidates (effectively hard mode). Allow scoring **all `guesses`**, not just remaining candidates, when `|C|` is above a threshold — a non-candidate word often splits the remaining set better (e.g. knowing `_ATER`, a word like ELCHI kills EATER/LATER/CATER/HATER at once). Below the threshold (few candidates left), bias toward candidates so you can win outright.

### 5.9 Improvement — two-step lookahead (opener + early game)

For the first guess (and optionally the second), evaluate the expected score *after* the opponent's response is resolved one more ply. The opener is fixed, so **precompute it offline and hardcode/cache it** (instant startup). Gate deeper lookahead behind a setting since it's the expensive path.

### 5.10 Improvement — optional exact/optimal mode

Ship a precomputed **decision tree** (Bertsimas–Paskov style DP, paper ref [8]) that guarantees ≤6 (really ≤5) guesses with ~3.42 average. Selectable as an engine mode: "Greedy entropy" / "Weighted + tiebreak" / "Optimal (precomputed tree)".

### 5.11 Hard mode toggle

When on, restrict guesses to words consistent with all revealed feedback (required green positions, contained yellows, excluded grays). Off by default.

## 6. Tauri command API (IPC surface)

```ts
// settings & lists
get_settings(): Settings
set_settings(s: Settings): void
list_word_lists(): WordListInfo[]

// session lifecycle
new_game(opts: { hardMode: boolean; engine: EngineMode; listId: string }): SessionId
reset(session: SessionId): void

// core loop
suggest(session: SessionId, topN: number): Suggestion[]   // [{word, entropy, expGuesses, isCandidate}]
submit_guess(session: SessionId, guess: string, pattern: Tile[5]): GameState
undo(session: SessionId): GameState
candidates(session: SessionId, limit: number): { total: number; words: WeightedWord[] }

// precompute
ensure_matrix(listId: string): void   // emits "matrix-progress" events
```

- `Tile = "gray" | "yellow" | "green"`.
- Long operations (`ensure_matrix`, deep lookahead) run on a background thread and emit progress events; never block the UI thread.

## 7. Frontend / UX

- **Tile board**: 6×5 grid mirroring real Wordle. Click a tile to cycle gray → yellow → green. Type letters or accept the suggested word. Enter submits a row.
- **Suggestions panel**: top-N words, each with entropy, remaining-candidate count, est. guesses-to-go, and a badge if the word could be the answer. One-click to fill the row with a suggestion.
- **Candidate list**: collapsible, shows the shrinking set (and prior weights), with a count ("402 possible").
- **Controls**: Undo, Reset, "I played a different word" (free-type any guess + its pattern), copy result.
- **Settings**: engine mode, hard mode, word list, auto-exclude past answers, exploratory-guess threshold, prior sigmoid (advanced), theme.
- **Theming**: light/dark, color-blind palette option (the green/yellow distinction matters here).
- **First launch**: progress splash while the pattern matrix builds; subsequent launches are instant via cache + hardcoded opener.
- Layout references: Reactle-style board for the grid; the Chrome-extension overlay for the suggestions/explanation panel.

## 8. Performance targets

- Cold first launch (matrix build): a few seconds, with progress.
- Warm launch: <1s; first suggestion instant (precomputed).
- `suggest` after each guess: <100 ms typical (parallel entropy over the active set).

## 9. Testing & validation

- **Unit**: pattern computation incl. all duplicate-letter edge cases (port roget's tests); candidate filtering; encode/decode round-trips.
- **Engine benchmark harness** (headless, like neofight78's bench bin): run all answers as secrets for each engine mode; report solve rate, average guesses, and the guess-count histogram (reproduce the paper's Figures 13–14).
- **Acceptance gates**: weighted+tiebreak mode ≥ greedy on both solve rate and average; optimal mode hits ≤5 max / ~3.42 avg.
- **Golden first guesses**: assert the precomputed opener matches the offline computation per list.

## 10. Build & packaging

- Tauri bundler → Windows `.msi` (WiX) and/or `.exe` (NSIS). Single-file installer, no runtime deps.
- Embed word lists + frequency data + precomputed opener in the bundle; matrix cache builds into app-data on first run.
- Code-signing optional but recommended to avoid SmartScreen warnings.

## 11. Milestones

1. **Engine core**: lists, packing, correct pattern computation + tests, matrix build/cache, greedy entropy. (Reproduces the paper headlessly.)
2. **Improvements**: frequency priors, scoring objective + tiebreak, exploratory guessing, hard mode, benchmark harness + acceptance gates.
3. **Tauri shell + React UI**: tile board, suggestions, candidates, settings, theming; manual-assist flow end to end.
4. **Practice board** + opener precompute + instant startup.
5. **Optimal mode** (precomputed decision tree), color-blind palette, packaging/signing.

## 12. Open decisions to confirm

1. **Interaction model** — manual-assist + practice board (assumed), or also a browser-extension auto-read path?
2. **Include the optimal/DP mode** in v1, or defer to a later milestone?
3. **Frequency data source** — Google Ngram vs BNC; confirm redistribution license for whichever we bundle.
4. **Word-list provenance** — original Wordle lists are extracted from game source and widely mirrored, but NYT now owns Wordle; confirm you're comfortable bundling them (not legal advice — just flagging).

## 13. References

- Aladaileh, Stephens, Alqaisi, Wu (2026). *Solving Wordle Using Information Theory*, NEJCS 8(1), Art. 6.
- Bertsimas & Paskov (2022). *An exact and interpretable solution to Wordle.* (optimal-mode basis)
- `jonhoo/roget`; `rs-wordle-solver` (crates.io/docs.rs); `neofight78/wordle-solver`; `strohs/wordle-solver-rust`.
- 3Blue1Brown, *Solving Wordle using information theory* (frequency prior + lookahead reference).
