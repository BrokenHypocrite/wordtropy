# Wordtropy Milestone 4 — Practice Board, Matrix Cache, Opener, Live Refresh

> Execute task-by-task with TDD where the engine is involved. Headless-verifiable parts gated by
> the agent; the practice board and splash need a quick user e2e at the end.

**Goal:** Add the in-app practice board, make suggestions fast and startup instant (pattern-matrix
cache + cached opener), and keep recency/cheat data current via a launch-time NYT-API refresh.

**Scope (confirmed):** practice board; pattern matrix built + cached to app-data and used by the
session hot paths; opener cached per (pool, mode); NYT-API past-answers refresh on launch.
Out of scope: advanced settings, installer/signing, optimal mode, two-step lookahead.

## Global Constraints
- Inherits all prior constraints. No emojis or em dashes in UI text.
- Engine stays pure Rust and unit-tested. Matrix-accelerated paths must equal the compute_pattern
  paths (assert in tests).
- Network at runtime only for the NYT refresh, on a background thread; never block the UI.
- Writable data (matrix cache, refreshed past-answers) lives in app-data, not the bundle.

---

### Task 1: Matrix-backed session hot paths (engine)

**Files:** `engine/src/session.rs`, `engine/src/matrix.rs` (add row accessor).

- Add `PatternMatrix::row(&self, g: usize) -> &[u8]`.
- Session gains an optional `MatrixCtx { matrix: PatternMatrix, guess_index: HashMap<Word,usize>,
  answer_index: HashMap<Word,usize> }`, built over guesses x current answer pool.
- Candidate scoring (`suggest`, `candidates`, internal entropy/expected-guesses) uses the matrix
  when present: bucket candidate answer-indices via `matrix.row(guess_index[g])[answer_index[c]]`,
  else fall back to compute_pattern. Behavior identical.
- `Session::new` builds the matrix; `with_lists` stays matrix-free (tests) unless given one.

**Tests:** matrix path equals compute_pattern path for suggest/candidates on small lists; existing
session tests still pass.

- [ ] TDD -> commit `feat(engine): matrix-accelerated session scoring`.

---

### Task 2: Startup matrix build + app-data cache + progress splash (app)

**Files:** `src-tauri/src/state.rs`, `commands.rs`, `lib.rs`; `src/components/Splash.tsx`, `App.tsx`,
`api.ts`, `theme.css`.

- `ensure_matrix` actually builds the matrix for the active pool (rayon, `build_with_progress`),
  caches to `app_data/matrix-<guess_hash>-<answer_hash>.bin`, loads from cache when present, and
  emits `matrix-progress` (0..100). The session reuses the cached matrix.
- Frontend shows a Splash overlay bound to `matrix-progress` until ready, then starts the game.

**Tests:** matrix save/load already covered; a state test that build+cache returns a usable matrix.

- [ ] Implement -> `cargo test`, `pnpm build` -> commit `feat(app): first-launch matrix build + cache + splash`.

---

### Task 3: Cached opener (app)

**Files:** `src-tauri/src/state.rs`, `commands.rs`.

- Cache the computed opener per `(pool, mode)` in `AppState` so repeat new games are instant; the
  first computation uses the matrix (fast). Suggest already skips exploration on the empty board.

- [ ] Implement -> commit `feat(app): cache opener per pool/mode for instant new games`.

---

### Task 4: Practice board (engine + app)

**Files:** `engine/src/session.rs` (optional secret), `commands.rs`, `lib.rs`, `api.ts`, `types.ts`,
`src/components/*`, `App.tsx`, `theme.css`.

- Engine: `Session` gains `Option<Word> secret`; `new_practice(cfg, secret)` sets it;
  `practice_guess(&mut self, guess) -> GameView` computes the real pattern via compute_pattern and
  submits (so suggestions/candidates work as hints). `reveal()` returns the secret.
- Command `new_practice(today)` picks a random secret from the answer pool (seeded by system time)
  and `practice_guess(session, guess)`.
- UI: a mode switch (Assist | Practice). In Practice, the board auto-colors as you type guesses,
  a "New word" button starts a fresh secret, hints (suggestions/candidates) are available, and the
  secret is revealed on win/loss.

**Tests:** practice_guess auto-colors and solves when the secret is guessed; reveal returns it.

- [ ] TDD -> commit `feat: in-app practice board with auto-scored guesses`.

---

### Task 5: Launch-time NYT-API past-answers refresh (app)

**Files:** `src-tauri/Cargo.toml` (add `ureq`), `commands.rs`/new `refresh.rs`, `lib.rs`,
`engine/src/recency.rs` (merge helper), `state.rs`, `api.ts`, `App.tsx`.

- Engine: `PastAnswers::parse` already dedups; add `PastAnswers::from_parts(&[&str])` to merge the
  bundled CSV with an app-data overrides CSV (later dates win).
- App: on launch, a background thread fetches `https://www.nytimes.com/svc/wordle/v2/<date>.json`
  for each date from the last-known date through today, appends `date,word` to
  `app_data/past-answers-updates.csv` (best-effort; offline is fine), then emits
  `past-answers-updated`. Sessions load bundled + app-data overrides. The frontend re-news the game
  on that event so recency + cheat reflect the latest answers.

**Tests:** `from_parts` merges and the later date wins; offline refresh is a no-op that doesn't crash.

- [ ] Implement -> `cargo test`, `pnpm build` -> commit `feat(app): refresh past answers from NYT API on launch`.

---

### Task 6: PROGRESS + milestone commit + e2e handoff
- [ ] Update `PROGRESS.md` Milestone 4; commit; hand the practice-board + splash e2e to the user.

## Self-Review
Covers spec §4 (practice board), §5.4 (matrix cache used), §5.9 (precomputed opener / instant
startup), and the data-freshness gap. Optimal mode (§5.10), installer/signing (§10), advanced
settings, and two-step lookahead are deferred by agreement.
