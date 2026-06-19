# Wordtropy Milestone 3 — Tauri Shell + React UI Implementation Plan

> Execute task-by-task. Engine logic is done (M1/M2); this milestone is the desktop shell,
> the IPC surface, and the manual-assist UI. Headless-verifiable parts (Rust `cargo build`,
> `cargo test`, `tsc`, `vite build`) are gated by the agent; the live window click-through is
> the user's e2e step.

**Goal:** A working Wordtropy desktop app: a 6×5 tile board the user mirrors their real Wordle
into, a suggestions panel with the weighted engine's picks (entropy, remaining count, est.
guesses-to-go, could-be-answer badge, realized-vs-expected bits, past-answer indicator), a
collapsible candidate list, settings, and light/dark theming — manual-assist flow end to end.

**Architecture:** Add a stateful `session` layer to the engine (pure Rust, testable) that holds
game state and exposes suggest/submit/undo/candidates over the M1/M2 primitives. `src-tauri`
wraps sessions in Tauri commands with a `Mutex<SessionStore>` managed state and emits progress
events. The React/TS frontend (Vite) holds only UI state and calls commands; no solving logic
in JS.

**Tech Stack:** Tauri 2.x, Rust, React 18 + TypeScript + Vite, pnpm. CSS custom properties for
theming (no JS color constants, no inline styles).

## Global Constraints

- Inherits M1/M2 constraints. Crate `wordtropy` (the app), window title **"Wordtropy"**.
- pnpm only (never npm/yarn). CSS custom properties for theme; no inline styles.
- No solving logic in JS — all via Tauri commands.
- Engine `session` module is pure Rust, unit-tested without Tauri.
- Live play defaults (per user): answer pool = `answers_current`; `EngineMode::WeightedTiebreak`;
  `pastAnswerMode = RecencyWeighted`; past-answer visual indicator with 3 modes
  (Off/RecencyWeighted/HardExclude).
- Long ops (`ensure_matrix`) run off the UI thread and emit `matrix-progress`.

## File structure

- Create `engine/src/session.rs` — `Session` state machine + `Suggestion`/`WeightedWord`/
  `GameView` DTOs (serde).
- Create `src-tauri/` — `Cargo.toml`, `tauri.conf.json`, `build.rs`, `src/main.rs`,
  `src/commands.rs`, `src/state.rs`, `icons/`.
- Create frontend: `package.json`, `vite.config.ts`, `tsconfig.json`, `index.html`,
  `src/main.tsx`, `src/App.tsx`, `src/api.ts`, `src/types.ts`, components under `src/components/`
  (`TileBoard.tsx`, `SuggestionsPanel.tsx`, `CandidateList.tsx`, `Controls.tsx`,
  `SettingsPanel.tsx`), `src/theme.css`.
- Modify root `Cargo.toml` workspace members to include `src-tauri`.

---

### Task 1: Engine session layer (`engine/src/session.rs`)

Pure-Rust stateful wrapper, fully unit-tested before any Tauri code.

**Interfaces — Produces:**
- `pub struct SessionConfig { pub mode: EngineMode, pub hard_mode: bool, pub pool: PoolChoice,
  pub past_answer_mode: PastAnswerMode, pub today: i64 }`
- `pub enum PoolChoice { Original, Current, FullList }` (answers.txt / answers_current.txt /
  full guess list as answers)
- `pub enum PastAnswerMode { Off, RecencyWeighted, HardExclude }`
- `pub struct Session { … }` holding guesses, base candidates, priors, past-answers, history,
  current candidates.
- `pub fn Session::new(cfg) -> Session`
- `pub fn Session::suggest(&self, top_n) -> Vec<Suggestion>`
- `pub fn Session::submit(&mut self, guess: Word, observed: Pattern) -> GameView`
- `pub fn Session::undo(&mut self) -> GameView`
- `pub fn Session::candidates(&self, limit) -> CandidatesView`
- `pub fn Session::view(&self) -> GameView`
- DTOs `Suggestion { word, entropy, exp_guesses, is_candidate, prior, past_answer: Option<PastAnswerInfo> }`,
  `PastAnswerInfo { last_used_iso, days_ago, recency_factor }`, `WeightedWord`,
  `GameView { rows, solved, remaining }`, `CandidatesView { total, words }` — all `serde::Serialize`.

**Weighting:** per-candidate weight = `priors.weight(c) * recency_factor(days_since(c, today))`
when `RecencyWeighted`; in `HardExclude`, drop candidates with a strictly-past use (today's stays
— see recency fix); in `Off`, weight = `priors.weight(c)`. Suggestions use
`scoring::best`-style ranking via `expected_guesses`; `suggest` returns the top-N by score with
their entropy and `past_answer` info.

**Tests:** new→suggest returns opener-ish; submit filters candidates and records a row; undo
restores prior state; HardExclude removes a past answer but keeps today's; suggestion carries
past_answer info for a known recent word; suggest top-1 solves trivial end states.

- [ ] TDD cycle → commit `feat(engine): stateful session layer with weighting + DTOs`.

---

### Task 2: Tauri scaffold + state + commands (`src-tauri/`)

- Scaffold Tauri 2 app (`cargo` crate `wordtropy`), `tauri.conf.json` window title "Wordtropy",
  identifier `dev.wordtropy.app`, frontendDist `../dist`, devUrl Vite.
- `state.rs`: `SessionStore { map: HashMap<SessionId, Session> }` behind `Mutex`, managed state.
- `commands.rs`: `get_settings`, `set_settings`, `list_word_lists`, `new_game`, `reset`,
  `suggest`, `submit_guess`, `undo`, `candidates`, `ensure_matrix` (spawns a thread, emits
  `matrix-progress`). `Tile = "gray"|"yellow"|"green"` (de)serialized to `Pattern`.
- Settings persisted to app-data JSON.

**Verification (headless):** `cargo build -p wordtropy` compiles (pulls Tauri 2 + WebView2
bindings); a `#[cfg(test)]` test exercises new_game→submit_guess→suggest through the command
layer with a temp store.

- [ ] Implement → `cargo build -p wordtropy` + `cargo test -p wordtropy` → commit
  `feat(tauri): app scaffold, session store, IPC commands`.

---

### Task 3: Frontend scaffold + API/types (`package.json`, Vite, `src/api.ts`)

- `pnpm` Vite React-TS app. `src/types.ts` mirrors the Rust DTOs. `src/api.ts` wraps
  `@tauri-apps/api` `invoke`/`listen` with typed functions.
- `theme.css` with CSS custom properties (light/dark + color-blind palette vars).

**Verification:** `pnpm install`, `pnpm typecheck` (`tsc --noEmit`), `pnpm build` (vite) succeed.

- [ ] Implement → typecheck + build → commit `feat(ui): frontend scaffold, typed IPC client, theme tokens`.

---

### Task 4: Tile board + manual-assist input (`TileBoard.tsx`, `Controls.tsx`)

- 6×5 grid; click a tile to cycle gray→yellow→green; type letters / accept a suggestion; Enter
  submits a row (calls `submit_guess`). Undo/Reset/"I played a different word" controls.

**Verification:** `pnpm build`; a Vitest component test for the tile cycle + row-submit
reducer (pure UI logic) if practical, else manual e2e.

- [ ] Implement → build → commit `feat(ui): tile board + manual-assist controls`.

---

### Task 5: Suggestions panel + candidate list (`SuggestionsPanel.tsx`, `CandidateList.tsx`)

- Suggestions: top-N rows with entropy, remaining-candidate count, est. guesses-to-go, a
  could-be-answer badge, realized-vs-expected bits after submit, and the **past-answer
  indicator** (clock icon + tooltip "used N days ago — DATE", intensity by recency). One-click
  fills the row.
- Candidate list: collapsible, count, prior weights, past-answer badges.

**Verification:** `pnpm build`; visual states covered by the user's e2e.

- [ ] Implement → build → commit `feat(ui): suggestions panel + candidate list with indicators`.

---

### Task 6: Settings + theming + wire end-to-end (`SettingsPanel.tsx`, `App.tsx`)

- Settings: engine mode, hard mode, answer pool (Original/Current/Full), past-answer mode
  (Off/RecencyWeighted/HardExclude), exploratory threshold, prior sigmoid (advanced), theme
  (light/dark/color-blind). Persist via `set_settings`.
- `App.tsx` composes the layout; first-launch matrix progress via `matrix-progress` listener.

**Verification:** `cargo build`, `pnpm build` green. **User e2e:** launch via
`pnpm tauri dev`, play a manual-assist game end to end, exercise settings/theme.

- [ ] Implement → builds green → commit `feat(ui): settings, theming, end-to-end wiring`.

---

### Task 7: PROGRESS + milestone commit + e2e handoff

- [ ] Update `PROGRESS.md` Milestone 3.
- [ ] Commit `docs: milestone 3 complete — Tauri UI manual-assist flow`.
- [ ] Provide the user the exact `pnpm` commands to launch and the e2e checklist; wait for sign-off.

## Self-Review

Covers spec §4 (manual-assist), §6 (IPC), §7 (UX incl. past-answer indicator, realized bits),
plus the user's live-play defaults (current pool, recency default, 3-mode indicator). Practice
board (§4 secondary) is M4; optimal mode/packaging are M5. Risk: Tauri build needs WebView2
(present on Win11) and network for crates/npm — verified incrementally; surfaced to user if a
step can't run in this environment.
