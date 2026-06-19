# Wordtropy Milestone 1 — Engine Core + Benchmark Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build the standalone Rust engine crate that reproduces the paper's greedy-entropy
Wordle solver headlessly, with a benchmark harness reporting solve rate, average guesses, and
the guess-count histogram — proving the baseline before any UI exists.

**Architecture:** A pure-Rust library crate `engine/` (no Tauri) with focused modules:
word representation, pattern computation, candidate filtering, frequency-free entropy, pattern
matrix + cache, and a greedy solver. A separate `bench-harness/` binary links the engine and
simulates all answers as secrets. Correctness-critical code (pattern computation) is locked
down with roget's verbatim cases plus property and differential tests.

**Tech Stack:** Rust 1.94, Cargo workspace, `rayon` (parallel matrix/opener), `serde` + `bincode`
(cache), `clap` (harness CLI). No Tauri, no frontend in this milestone.

## Global Constraints

- Crate/binary/window naming: the engine crate is `wordtropy-engine`; the project is *Wordtropy*.
- Word representation: pack each word as `[u8; 5]` ASCII; precompute per-word 26-entry letter
  counts (spec §5.2).
- Pattern encoding: gray=0, yellow=1, green=2; full pattern base-3 in a `u8`, range `0..=242`
  (243 patterns) (spec §5.3).
- Pattern algorithm: two-pass — greens consume letter budget first, then yellows only if budget
  remains (spec §5.3). Port roget's pattern test cases verbatim (spec §9, engineering rules).
- Candidate filtering reuses `compute_pattern` (improvement B): keep `c` iff
  `compute_pattern(guess, c) == observed`.
- Deterministic tiebreak (improvement C): equal-entropy guesses broken by alphabetical order in
  M1 (prior-aware tiebreak arrives in M2). Benchmark numbers must be reproducible run-to-run.
- Candidate pool is configurable (design §2): `PaperFaithful` (pool = full ~12,972 guess list,
  reproduces the paper's `tares` = 6.2315 and Figure 8) vs `AnswerSet` (pool = ~2,315 answers).
- Files kept under ~300 lines; split by responsibility.
- No `unwrap()`/`expect()` in library code paths that can fail at runtime; use `Result`. Tests
  may unwrap.
- Every public function gets a doc comment.
- Commit at the milestone boundary with a short PROGRESS note (user rule).

---

### Task 1: Cargo workspace + engine crate scaffold

**Files:**
- Create: `Cargo.toml` (workspace root)
- Create: `engine/Cargo.toml`
- Create: `engine/src/lib.rs`
- Create: `rust-toolchain.toml`

**Interfaces:**
- Produces: workspace with member `engine` exposing crate `wordtropy_engine`; modules declared
  (empty for now) so later tasks add to them.

- [ ] **Step 1: Write the workspace manifest**

`Cargo.toml`:
```toml
[workspace]
resolver = "2"
members = ["engine", "bench-harness"]

[workspace.package]
edition = "2021"
rust-version = "1.94"

[workspace.dependencies]
rayon = "1.10"
serde = { version = "1", features = ["derive"] }
bincode = "1.3"
clap = { version = "4", features = ["derive"] }
```

`engine/Cargo.toml`:
```toml
[package]
name = "wordtropy-engine"
version = "0.1.0"
edition.workspace = true
rust-version.workspace = true

[lib]
name = "wordtropy_engine"

[dependencies]
rayon.workspace = true
serde.workspace = true
bincode.workspace = true
```

`rust-toolchain.toml`:
```toml
[toolchain]
channel = "1.94.0"
```

- [ ] **Step 2: Write a smoke test in `engine/src/lib.rs`**

```rust
//! Wordtropy engine: headless Wordle entropy solver core.

pub mod words;
pub mod pattern;
pub mod filter;
pub mod entropy;
pub mod matrix;
pub mod solver;

#[cfg(test)]
mod smoke {
    #[test]
    fn workspace_builds() {
        assert_eq!(2 + 2, 4);
    }
}
```

Create empty module files so it compiles: `engine/src/words.rs`, `pattern.rs`, `filter.rs`,
`entropy.rs`, `matrix.rs`, `solver.rs` each containing only a doc comment line (e.g.
`//! Word representation.`). `bench-harness` is added in Task 9; until then, temporarily set
workspace `members = ["engine"]` and restore in Task 9.

- [ ] **Step 3: Build and run the smoke test**

Run: `cargo test -p wordtropy-engine smoke`
Expected: PASS (1 test).

- [ ] **Step 4: Commit**

```bash
git add Cargo.toml engine rust-toolchain.toml
git commit -m "chore: scaffold wordtropy engine workspace"
```

---

### Task 2: Word representation + parsing (`words.rs`)

**Files:**
- Modify: `engine/src/words.rs`

**Interfaces:**
- Produces:
  - `pub struct Word([u8; 5])` (newtype) with `Copy, Clone, PartialEq, Eq, Hash, PartialOrd, Ord`.
  - `pub fn Word::parse(s: &str) -> Result<Word, WordError>` — lowercases, validates 5 ASCII a–z.
  - `pub fn Word::as_str(&self) -> String`
  - `pub fn Word::letter_counts(&self) -> [u8; 26]`
  - `pub fn Word::bytes(&self) -> [u8; 5]`
  - `pub enum WordError { WrongLength(usize), NonAlpha(char) }` (derive `Debug, PartialEq`)
  - `pub fn parse_list(text: &str) -> Result<Vec<Word>, WordError>` — one word per line, skips
    blank/whitespace-only lines.

- [ ] **Step 1: Write failing tests**

```rust
//! Word representation: [u8;5] packing, letter counts, list parsing.

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_valid_word_lowercases() {
        let w = Word::parse("TARES").unwrap();
        assert_eq!(w.as_str(), "tares");
        assert_eq!(w.bytes(), [b't', b'a', b'r', b'e', b's']);
    }

    #[test]
    fn parse_rejects_wrong_length() {
        assert_eq!(Word::parse("abcd"), Err(WordError::WrongLength(4)));
        assert_eq!(Word::parse("abcdef"), Err(WordError::WrongLength(6)));
    }

    #[test]
    fn parse_rejects_non_alpha() {
        assert_eq!(Word::parse("ab1de"), Err(WordError::NonAlpha('1')));
    }

    #[test]
    fn letter_counts_handles_duplicates() {
        let counts = Word::parse("steel").unwrap().letter_counts();
        assert_eq!(counts[(b'e' - b'a') as usize], 2);
        assert_eq!(counts[(b's' - b'a') as usize], 1);
        assert_eq!(counts[(b'z' - b'a') as usize], 0);
    }

    #[test]
    fn parse_list_skips_blank_lines() {
        let list = parse_list("tares\n\nlares\n  \nrales\n").unwrap();
        assert_eq!(list.len(), 3);
        assert_eq!(list[1].as_str(), "lares");
    }

    #[test]
    fn words_sort_alphabetically() {
        let mut v = vec![Word::parse("zzzzz").unwrap(), Word::parse("aaaaa").unwrap()];
        v.sort();
        assert_eq!(v[0].as_str(), "aaaaa");
    }
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test -p wordtropy-engine words`
Expected: FAIL (compile error — `Word` not defined).

- [ ] **Step 3: Implement**

```rust
/// A 5-letter word packed as lowercase ASCII bytes.
#[derive(Copy, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Word([u8; 5]);

/// Errors produced when parsing a candidate word string.
#[derive(Debug, PartialEq, Eq)]
pub enum WordError {
    WrongLength(usize),
    NonAlpha(char),
}

impl Word {
    /// Parse a 5-letter ASCII word, lowercasing input; errors on bad length/chars.
    pub fn parse(s: &str) -> Result<Word, WordError> {
        let s = s.trim();
        let chars: Vec<char> = s.chars().collect();
        if chars.len() != 5 {
            return Err(WordError::WrongLength(chars.len()));
        }
        let mut bytes = [0u8; 5];
        for (i, c) in chars.iter().enumerate() {
            let lc = c.to_ascii_lowercase();
            if !lc.is_ascii_lowercase() {
                return Err(WordError::NonAlpha(*c));
            }
            bytes[i] = lc as u8;
        }
        Ok(Word(bytes))
    }

    /// Raw lowercase ASCII bytes.
    pub fn bytes(&self) -> [u8; 5] {
        self.0
    }

    /// The word as a `String`.
    pub fn as_str(&self) -> String {
        self.0.iter().map(|&b| b as char).collect()
    }

    /// Count of each letter a–z in this word.
    pub fn letter_counts(&self) -> [u8; 26] {
        let mut counts = [0u8; 26];
        for &b in &self.0 {
            counts[(b - b'a') as usize] += 1;
        }
        counts
    }
}

/// Parse a newline-delimited word list, skipping blank/whitespace-only lines.
pub fn parse_list(text: &str) -> Result<Vec<Word>, WordError> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(Word::parse)
        .collect()
}
```

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test -p wordtropy-engine words`
Expected: PASS (6 tests).

- [ ] **Step 5: Commit**

```bash
git add engine/src/words.rs
git commit -m "feat(engine): word representation, parsing, letter counts"
```

---

### Task 3: Pattern computation + correctness tests (`pattern.rs`) — CRITICAL

**Files:**
- Modify: `engine/src/pattern.rs`

**Interfaces:**
- Consumes: `crate::words::Word`.
- Produces:
  - `pub enum Tile { Gray = 0, Yellow = 1, Green = 2 }` (derive `Copy, Clone, PartialEq, Eq, Debug`)
  - `pub struct Pattern(pub u8)` (derive `Copy, Clone, PartialEq, Eq, Hash, Debug`)
  - `pub const NUM_PATTERNS: usize = 243;`
  - `pub const ALL_GREEN: Pattern = Pattern(242);`
  - `pub fn Pattern::from_tiles(tiles: [Tile; 5]) -> Pattern`
  - `pub fn Pattern::tiles(&self) -> [Tile; 5]`
  - `pub fn compute_pattern(guess: &Word, answer: &Word) -> Pattern`

Encoding: value = Σ tile[i] · 3^i for i in 0..5 (position 0 least significant). All-gray = 0,
all-green = 242.

- [ ] **Step 1: Write failing tests (roget verbatim + property + differential)**

```rust
//! Feedback pattern computation: two-pass, base-3 u8 encoding (0..=242).

#[cfg(test)]
mod tests {
    use super::*;
    use crate::words::Word;
    use Tile::*;

    fn w(s: &str) -> Word { Word::parse(s).unwrap() }

    /// Naive independent reference for the differential test (not the impl under test).
    fn reference(guess: &Word, answer: &Word) -> [Tile; 5] {
        let g = guess.bytes();
        let a = answer.bytes();
        let mut out = [Gray; 5];
        let mut used = [false; 5];
        for i in 0..5 {
            if g[i] == a[i] { out[i] = Green; used[i] = true; }
        }
        for i in 0..5 {
            if out[i] == Green { continue; }
            for j in 0..5 {
                if !used[j] && a[j] == g[i] {
                    out[i] = Yellow; used[j] = true; break;
                }
            }
        }
        out
    }

    // --- roget's cases, ported verbatim (color scenarios) ---
    #[test] fn all_green()  { assert_eq!(compute_pattern(&w("abcde"), &w("abcde")).tiles(), [Green, Green, Green, Green, Green]); }
    #[test] fn all_gray()   { assert_eq!(compute_pattern(&w("abcde"), &w("fghij")).tiles(), [Gray, Gray, Gray, Gray, Gray]); }
    #[test] fn all_yellow() { assert_eq!(compute_pattern(&w("abcde"), &w("eabcd")).tiles(), [Yellow, Yellow, Yellow, Yellow, Yellow]); }
    #[test] fn repeat_green()      { assert_eq!(compute_pattern(&w("aabbb"), &w("aaccc")).tiles(), [Green, Green, Gray, Gray, Gray]); }
    #[test] fn repeat_yellow()     { assert_eq!(compute_pattern(&w("aabbb"), &w("ccaac")).tiles(), [Yellow, Yellow, Gray, Gray, Gray]); }
    #[test] fn repeat_some_green() { assert_eq!(compute_pattern(&w("aabbb"), &w("caacc")).tiles(), [Gray, Green, Gray, Gray, Gray]); }

    // --- classic duplicate-letter bug: guess has two of a letter, answer has one ---
    #[test]
    fn dup_in_guess_single_in_answer() {
        // speed vs abide: only one 'e' present (pos2 yellow), second 'e' gray; d yellow.
        assert_eq!(compute_pattern(&w("speed"), &w("abide")).tiles(), [Gray, Gray, Yellow, Gray, Yellow]);
    }

    #[test]
    fn paper_example_slate_plant() {
        // Paper §1: secret "plant", guess "slate" -> gray green green yellow gray.
        assert_eq!(compute_pattern(&w("slate"), &w("plant")).tiles(), [Gray, Green, Green, Yellow, Gray]);
    }

    // --- encoding ---
    #[test]
    fn encoding_bounds() {
        assert_eq!(Pattern::from_tiles([Gray; 5]).0, 0);
        assert_eq!(Pattern::from_tiles([Green; 5]).0, 242);
        assert_eq!(ALL_GREEN.0, 242);
    }

    #[test]
    fn encode_decode_roundtrip_all_243() {
        for v in 0u8..=242 {
            let p = Pattern(v);
            assert_eq!(Pattern::from_tiles(p.tiles()).0, v);
        }
    }

    // --- property: guessing the answer is all green ---
    #[test]
    fn guess_equals_answer_is_all_green() {
        for s in ["tares", "steel", "abide", "fluff", "queue"] {
            assert_eq!(compute_pattern(&w(s), &w(s)), ALL_GREEN);
        }
    }

    // --- property: green+yellow for a letter never exceeds its count in the answer ---
    #[test]
    fn no_letter_overcounted() {
        let pairs = [("speed","abide"), ("aabbb","caacc"), ("eerie","there"), ("fluff","offer")];
        for (g, a) in pairs {
            let gw = w(g); let aw = w(a);
            let tiles = compute_pattern(&gw, &aw).tiles();
            let acounts = aw.letter_counts();
            let mut marked = [0u8; 26];
            for i in 0..5 {
                if tiles[i] != Gray {
                    let li = (gw.bytes()[i] - b'a') as usize;
                    marked[li] += 1;
                }
            }
            for li in 0..26 { assert!(marked[li] <= acounts[li], "letter {} overcounted for {}/{}", li, g, a); }
        }
    }

    // --- differential: deterministic pseudo-random pairs vs the naive reference ---
    #[test]
    fn differential_against_reference() {
        let mut seed: u64 = 0x9E3779B97F4A7C15;
        let mut next = || { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; seed };
        let mut rand_word = || {
            let mut b = [0u8; 5];
            for i in 0..5 { b[i] = b'a' + (next() % 26) as u8; }
            Word::parse(&b.iter().map(|&x| x as char).collect::<String>()).unwrap()
        };
        for _ in 0..20_000 {
            let g = rand_word(); let a = rand_word();
            assert_eq!(compute_pattern(&g, &a).tiles(), reference(&g, &a), "mismatch g={} a={}", g.as_str(), a.as_str());
        }
    }
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test -p wordtropy-engine pattern`
Expected: FAIL (compile error — `compute_pattern`/`Pattern`/`Tile` not defined).

- [ ] **Step 3: Implement**

```rust
use crate::words::Word;

/// Per-position feedback color.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Tile {
    Gray = 0,
    Yellow = 1,
    Green = 2,
}

/// A full 5-position feedback pattern, base-3 encoded in 0..=242.
#[derive(Copy, Clone, PartialEq, Eq, Hash, Debug)]
pub struct Pattern(pub u8);

/// Total number of distinct patterns (3^5).
pub const NUM_PATTERNS: usize = 243;

/// The pattern where every tile is green.
pub const ALL_GREEN: Pattern = Pattern(242);

impl Pattern {
    /// Encode 5 tiles base-3 (position 0 least significant).
    pub fn from_tiles(tiles: [Tile; 5]) -> Pattern {
        let mut v = 0u8;
        let mut place = 1u8;
        for t in tiles {
            v += (t as u8) * place;
            place = place.wrapping_mul(3);
        }
        Pattern(v)
    }

    /// Decode this pattern back into 5 tiles.
    pub fn tiles(&self) -> [Tile; 5] {
        let mut v = self.0;
        let mut out = [Tile::Gray; 5];
        for slot in out.iter_mut() {
            *slot = match v % 3 {
                0 => Tile::Gray,
                1 => Tile::Yellow,
                _ => Tile::Green,
            };
            v /= 3;
        }
        out
    }
}

/// Compute Wordle feedback for `guess` against `answer` (two-pass, duplicate-safe).
pub fn compute_pattern(guess: &Word, answer: &Word) -> Pattern {
    let g = guess.bytes();
    let a = answer.bytes();
    let mut tiles = [Tile::Gray; 5];
    let mut counts = answer.letter_counts();

    // Pass 1: greens consume the letter budget.
    for i in 0..5 {
        if g[i] == a[i] {
            tiles[i] = Tile::Green;
            counts[(g[i] - b'a') as usize] -= 1;
        }
    }
    // Pass 2: yellows only while budget remains.
    for i in 0..5 {
        if tiles[i] == Tile::Gray {
            let li = (g[i] - b'a') as usize;
            if counts[li] > 0 {
                tiles[i] = Tile::Yellow;
                counts[li] -= 1;
            }
        }
    }
    Pattern::from_tiles(tiles)
}
```

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test -p wordtropy-engine pattern`
Expected: PASS (all pattern tests, including 20,000 differential iterations).

- [ ] **Step 5: Commit**

```bash
git add engine/src/pattern.rs
git commit -m "feat(engine): duplicate-safe pattern computation with roget+property+differential tests"
```

---

### Task 4: Candidate filtering (`filter.rs`)

**Files:**
- Modify: `engine/src/filter.rs`

**Interfaces:**
- Consumes: `Word`, `Pattern`, `compute_pattern`.
- Produces:
  - `pub fn matches(guess: &Word, observed: Pattern, candidate: &Word) -> bool`
  - `pub fn filter_candidates(candidates: &[Word], guess: &Word, observed: Pattern) -> Vec<Word>`

- [ ] **Step 1: Write failing tests**

```rust
//! Candidate filtering by re-running compute_pattern (improvement B).

#[cfg(test)]
mod tests {
    use super::*;
    use crate::words::Word;
    use crate::pattern::compute_pattern;

    fn w(s: &str) -> Word { Word::parse(s).unwrap() }

    #[test]
    fn matches_is_consistent_with_compute_pattern() {
        let guess = w("tares");
        let answer = w("plant");
        let observed = compute_pattern(&guess, &answer);
        assert!(matches(&guess, observed, &answer));
    }

    #[test]
    fn filter_keeps_only_consistent_words() {
        let candidates = vec![w("plant"), w("tares"), w("crane"), w("blant")];
        let guess = w("tares");
        let observed = compute_pattern(&guess, &w("plant"));
        let kept = filter_candidates(&candidates, &guess, observed);
        // Every kept word must reproduce the observed pattern.
        for c in &kept {
            assert_eq!(compute_pattern(&guess, c), observed);
        }
        assert!(kept.contains(&w("plant")));
        assert!(!kept.contains(&w("tares"))); // tares vs plant != all-green
    }

    #[test]
    fn filtering_to_all_green_leaves_only_the_secret() {
        let candidates = vec![w("plant"), w("crane")];
        let guess = w("plant");
        let observed = compute_pattern(&guess, &w("plant"));
        let kept = filter_candidates(&candidates, &guess, observed);
        assert_eq!(kept, vec![w("plant")]);
    }
}
```

- [ ] **Step 2: Run to verify failure**

Run: `cargo test -p wordtropy-engine filter`
Expected: FAIL (compile error).

- [ ] **Step 3: Implement**

```rust
use crate::pattern::{compute_pattern, Pattern};
use crate::words::Word;

/// True iff `candidate` would produce `observed` when `guess` is played against it.
pub fn matches(guess: &Word, observed: Pattern, candidate: &Word) -> bool {
    compute_pattern(guess, candidate) == observed
}

/// Retain only candidates consistent with the observed feedback for `guess`.
pub fn filter_candidates(candidates: &[Word], guess: &Word, observed: Pattern) -> Vec<Word> {
    candidates
        .iter()
        .copied()
        .filter(|c| matches(guess, observed, c))
        .collect()
}
```

- [ ] **Step 4: Run to verify pass**

Run: `cargo test -p wordtropy-engine filter`
Expected: PASS (3 tests).

- [ ] **Step 5: Commit**

```bash
git add engine/src/filter.rs
git commit -m "feat(engine): candidate filtering via compute_pattern reuse"
```

---

### Task 5: Vendor word lists + loader

**Files:**
- Create: `engine/assets/guesses.txt` (~12,972 words, original Wordle valid-guess list)
- Create: `engine/assets/answers.txt` (~2,315 words, original Wordle answer list)
- Create: `engine/assets/SOURCES.md`
- Modify: `engine/src/words.rs` (add list loaders)

**Interfaces:**
- Produces:
  - `pub fn load_guesses() -> Result<Vec<Word>, WordError>` (embeds `assets/guesses.txt` via
    `include_str!`)
  - `pub fn load_answers() -> Result<Vec<Word>, WordError>`

**Note for executor (data sourcing):** Obtain the original lists from a stable mirror of the
roget reference project or equivalent (e.g. roget's `dictionary`/word files, or the widely
mirrored `wordle-La.txt` guesses + `wordle-Ta.txt` answers). Verify counts: guesses ≈ 12,972,
answers ≈ 2,315, and that every answer is also present in the guesses list. Record the exact
source URL + retrieval date + license note in `SOURCES.md`. If network is unavailable in the
execution environment, pause and ask the user to drop the two files into `engine/assets/`.

- [ ] **Step 1: Place the asset files and write the loader tests**

Add to `engine/src/words.rs` tests module:
```rust
    #[test]
    fn loads_official_lists_with_expected_counts() {
        let guesses = load_guesses().unwrap();
        let answers = load_answers().unwrap();
        assert!((12900..=13100).contains(&guesses.len()), "guesses={}", guesses.len());
        assert!((2300..=2320).contains(&answers.len()), "answers={}", answers.len());
    }

    #[test]
    fn every_answer_is_a_valid_guess() {
        use std::collections::HashSet;
        let guesses: HashSet<_> = load_guesses().unwrap().into_iter().collect();
        for a in load_answers().unwrap() {
            assert!(guesses.contains(&a), "answer {} not in guess list", a.as_str());
        }
    }

    #[test]
    fn tares_is_a_known_guess() {
        let guesses = load_guesses().unwrap();
        assert!(guesses.contains(&Word::parse("tares").unwrap()));
    }
```

- [ ] **Step 2: Run to verify failure**

Run: `cargo test -p wordtropy-engine words::tests::loads_official_lists_with_expected_counts`
Expected: FAIL (loaders not defined; or asset files missing).

- [ ] **Step 3: Implement the loaders**

```rust
/// The original Wordle valid-guess list (~12,972 words), embedded at build time.
pub fn load_guesses() -> Result<Vec<Word>, WordError> {
    parse_list(include_str!("../assets/guesses.txt"))
}

/// The original Wordle answer list (~2,315 words), embedded at build time.
pub fn load_answers() -> Result<Vec<Word>, WordError> {
    parse_list(include_str!("../assets/answers.txt"))
}
```

- [ ] **Step 4: Run to verify pass**

Run: `cargo test -p wordtropy-engine words`
Expected: PASS (loader tests included).

- [ ] **Step 5: Commit**

```bash
git add engine/assets engine/src/words.rs
git commit -m "feat(engine): vendor original Wordle word lists + loaders"
```

---

### Task 6: Entropy over a candidate pool + golden `tares` reproduction (`entropy.rs`)

**Files:**
- Modify: `engine/src/entropy.rs`
- Create: `engine/tests/golden_paper.rs` (integration test, needs vendored assets)

**Interfaces:**
- Consumes: `Word`, `compute_pattern`, `NUM_PATTERNS`.
- Produces:
  - `pub fn entropy_of_guess(guess: &Word, candidates: &[Word]) -> f64` — uniform-weight Shannon
    entropy by bucketing candidates with `compute_pattern`; uses convention `0·log2(0)=0`.
  - `pub fn entropy_from_counts(counts: &[u32; NUM_PATTERNS], total: u32) -> f64`

- [ ] **Step 1: Write failing unit tests (hand-computable) + golden integration test**

In `engine/src/entropy.rs`:
```rust
//! Shannon entropy of a guess over a candidate pool (paper baseline, uniform weights).

#[cfg(test)]
mod tests {
    use super::*;
    use crate::words::Word;

    fn w(s: &str) -> Word { Word::parse(s).unwrap() }

    #[test]
    fn entropy_of_single_candidate_is_zero() {
        assert_eq!(entropy_of_guess(&w("crane"), &[w("plant")]), 0.0);
    }

    #[test]
    fn two_candidates_split_evenly_is_one_bit() {
        // guess "zzzzz" vs answers that differ -> each lands in its own bucket: 2 buckets, p=0.5 each => 1 bit.
        let cands = [w("plant"), w("crane")];
        let h = entropy_of_guess(&w("plant"), &cands);
        assert!((h - 1.0).abs() < 1e-9, "h={}", h);
    }

    #[test]
    fn entropy_from_counts_uniform_four_buckets_is_two_bits() {
        let mut counts = [0u32; crate::pattern::NUM_PATTERNS];
        counts[0] = 1; counts[1] = 1; counts[2] = 1; counts[3] = 1;
        let h = entropy_from_counts(&counts, 4);
        assert!((h - 2.0).abs() < 1e-9, "h={}", h);
    }
}
```

In `engine/tests/golden_paper.rs`:
```rust
//! Reproduces the paper's headline numbers from the vendored original lists.
use wordtropy_engine::words::{load_guesses, Word};
use wordtropy_engine::entropy::entropy_of_guess;

#[test]
fn tares_entropy_matches_paper_figure_8() {
    // PaperFaithful pool = the full ~12,972-word list (paper Eq. 3 denominator).
    let pool = load_guesses().unwrap();
    let tares = Word::parse("tares").unwrap();
    let h = entropy_of_guess(&tares, &pool);
    assert!((h - 6.2315).abs() < 1e-3, "tares entropy = {}, expected ~6.2315", h);
}

#[test]
fn tares_is_top_or_near_top_opener() {
    let pool = load_guesses().unwrap();
    let mut scored: Vec<(f64, String)> = pool
        .iter()
        .map(|g| (entropy_of_guess(g, &pool), g.as_str()))
        .collect();
    scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
    let top5: Vec<&str> = scored.iter().take(5).map(|(_, s)| s.as_str()).collect();
    assert!(top5.contains(&"tares"), "top5={:?}", top5);
}
```

- [ ] **Step 2: Run to verify failure**

Run: `cargo test -p wordtropy-engine entropy` then `cargo test -p wordtropy-engine --test golden_paper`
Expected: FAIL (functions not defined).

- [ ] **Step 3: Implement**

```rust
use crate::pattern::{compute_pattern, NUM_PATTERNS};
use crate::words::Word;

/// Shannon entropy (bits) from a histogram of candidates over the 243 patterns.
pub fn entropy_from_counts(counts: &[u32; NUM_PATTERNS], total: u32) -> f64 {
    if total == 0 {
        return 0.0;
    }
    let total_f = total as f64;
    let mut h = 0.0;
    for &c in counts.iter() {
        if c > 0 {
            let p = c as f64 / total_f;
            h -= p * p.log2();
        }
    }
    h
}

/// Expected information (bits) of playing `guess` against a uniform candidate pool.
pub fn entropy_of_guess(guess: &Word, candidates: &[Word]) -> f64 {
    let mut counts = [0u32; NUM_PATTERNS];
    for c in candidates {
        counts[compute_pattern(guess, c).0 as usize] += 1;
    }
    entropy_from_counts(&counts, candidates.len() as u32)
}
```

Note: the golden test is slow (~12,972² pattern computes ≈ 168M); run with `--release` if
needed: `cargo test -p wordtropy-engine --release --test golden_paper`.

- [ ] **Step 4: Run to verify pass**

Run: `cargo test -p wordtropy-engine entropy` and
`cargo test -p wordtropy-engine --release --test golden_paper`
Expected: PASS; `tares` entropy within 1e-3 of 6.2315.

- [ ] **Step 5: Commit**

```bash
git add engine/src/entropy.rs engine/tests/golden_paper.rs
git commit -m "feat(engine): uniform Shannon entropy + golden tares=6.2315 reproduction"
```

---

### Task 7: Pattern matrix build + bincode cache (`matrix.rs`)

**Files:**
- Modify: `engine/src/matrix.rs`

**Interfaces:**
- Consumes: `Word`, `compute_pattern`, `rayon`, `serde`, `bincode`.
- Produces:
  - `pub struct PatternMatrix { guesses: usize, answers: usize, data: Vec<u8> }`
    (derive `serde::Serialize, serde::Deserialize`)
  - `pub fn PatternMatrix::build(guesses: &[Word], answers: &[Word]) -> PatternMatrix` (rayon)
  - `pub fn PatternMatrix::build_with_progress(guesses, answers, on_row: impl Fn(usize) + Sync) -> PatternMatrix`
  - `pub fn PatternMatrix::pattern(&self, g: usize, a: usize) -> Pattern`
  - `pub fn PatternMatrix::save(&self, path: &std::path::Path) -> std::io::Result<()>`
  - `pub fn PatternMatrix::load(path: &std::path::Path) -> std::io::Result<PatternMatrix>`

- [ ] **Step 1: Write failing tests**

```rust
//! Precomputed pattern[guess][answer] matrix with rayon build + bincode cache.

#[cfg(test)]
mod tests {
    use super::*;
    use crate::words::Word;
    use crate::pattern::compute_pattern;

    fn w(s: &str) -> Word { Word::parse(s).unwrap() }

    #[test]
    fn matrix_entries_match_compute_pattern() {
        let guesses = vec![w("tares"), w("plant"), w("crane")];
        let answers = vec![w("plant"), w("crane"), w("steel")];
        let m = PatternMatrix::build(&guesses, &answers);
        for (gi, g) in guesses.iter().enumerate() {
            for (ai, a) in answers.iter().enumerate() {
                assert_eq!(m.pattern(gi, ai), compute_pattern(g, a));
            }
        }
    }

    #[test]
    fn progress_callback_fires_per_guess() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let guesses = vec![w("tares"), w("plant")];
        let answers = vec![w("crane")];
        let n = AtomicUsize::new(0);
        let _ = PatternMatrix::build_with_progress(&guesses, &answers, |_| { n.fetch_add(1, Ordering::Relaxed); });
        assert_eq!(n.load(Ordering::Relaxed), guesses.len());
    }

    #[test]
    fn save_load_roundtrip() {
        let m = PatternMatrix::build(&[w("tares")], &[w("plant"), w("crane")]);
        let dir = std::env::temp_dir();
        let path = dir.join("wordtropy_test_matrix.bin");
        m.save(&path).unwrap();
        let loaded = PatternMatrix::load(&path).unwrap();
        assert_eq!(loaded.pattern(0, 0), m.pattern(0, 0));
        assert_eq!(loaded.pattern(0, 1), m.pattern(0, 1));
        let _ = std::fs::remove_file(&path);
    }
}
```

- [ ] **Step 2: Run to verify failure**

Run: `cargo test -p wordtropy-engine matrix`
Expected: FAIL (compile error).

- [ ] **Step 3: Implement**

```rust
use crate::pattern::{compute_pattern, Pattern};
use crate::words::Word;
use rayon::prelude::*;
use std::path::Path;

/// Row-major pattern lookup table: `data[g * answers + a]`.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct PatternMatrix {
    guesses: usize,
    answers: usize,
    data: Vec<u8>,
}

impl PatternMatrix {
    /// Build the full guess×answer pattern table in parallel over guesses.
    pub fn build(guesses: &[Word], answers: &[Word]) -> PatternMatrix {
        PatternMatrix::build_with_progress(guesses, answers, |_| {})
    }

    /// Build with a per-guess progress callback (invoked once per completed guess row).
    pub fn build_with_progress(
        guesses: &[Word],
        answers: &[Word],
        on_row: impl Fn(usize) + Sync,
    ) -> PatternMatrix {
        let cols = answers.len();
        let mut data = vec![0u8; guesses.len() * cols];
        data.par_chunks_mut(cols)
            .enumerate()
            .for_each(|(gi, row)| {
                let g = &guesses[gi];
                for (ai, a) in answers.iter().enumerate() {
                    row[ai] = compute_pattern(g, a).0;
                }
                on_row(gi);
            });
        PatternMatrix { guesses: guesses.len(), answers: cols, data }
    }

    /// Pattern for guess index `g` against answer index `a`.
    pub fn pattern(&self, g: usize, a: usize) -> Pattern {
        Pattern(self.data[g * self.answers + a])
    }

    /// Serialize to disk via bincode.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let bytes = bincode::serialize(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
        std::fs::write(path, bytes)
    }

    /// Load a bincode-serialized matrix from disk.
    pub fn load(path: &Path) -> std::io::Result<PatternMatrix> {
        let bytes = std::fs::read(path)?;
        bincode::deserialize(&bytes)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))
    }
}
```

- [ ] **Step 4: Run to verify pass**

Run: `cargo test -p wordtropy-engine matrix`
Expected: PASS (3 tests).

- [ ] **Step 5: Commit**

```bash
git add engine/src/matrix.rs
git commit -m "feat(engine): rayon pattern matrix with progress + bincode cache"
```

---

### Task 8: Greedy solver + game simulation (`solver.rs`)

**Files:**
- Modify: `engine/src/solver.rs`

**Interfaces:**
- Consumes: `Word`, `Pattern`, `ALL_GREEN`, `compute_pattern`, `filter_candidates`,
  `entropy_of_guess`.
- Produces:
  - `pub enum CandidatePool { PaperFaithful, AnswerSet }`
  - `pub fn best_guess(candidates: &[Word]) -> Option<Word>` — max entropy over `candidates`,
    tiebreak alphabetical (lowest `Word` order); `None` if empty.
  - `pub fn initial_candidates(pool: CandidatePool, guesses: &[Word], answers: &[Word]) -> Vec<Word>`
  - `pub fn play(secret: &Word, opener: &Word, candidates: Vec<Word>, max_guesses: usize) -> GameResult`
  - `pub struct GameResult { pub guesses: usize, pub solved: bool, pub path: Vec<Word> }`

Semantics (greedy, paper-style hard mode): play `opener`, filter, then repeatedly play
`best_guess` of remaining candidates and filter, until all-green or `max_guesses` exhausted.

- [ ] **Step 1: Write failing tests**

```rust
//! Greedy entropy solver and single-game simulation.

#[cfg(test)]
mod tests {
    use super::*;
    use crate::words::Word;

    fn w(s: &str) -> Word { Word::parse(s).unwrap() }

    #[test]
    fn best_guess_breaks_ties_alphabetically() {
        // Two identical-entropy singletons; expect the alphabetically smaller word.
        let cands = vec![w("crane"), w("brane")];
        // With these two candidates, any guess that separates them yields 1 bit; the
        // best_guess among candidates is deterministic and alphabetical on ties.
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
}
```

- [ ] **Step 2: Run to verify failure**

Run: `cargo test -p wordtropy-engine solver`
Expected: FAIL (compile error).

- [ ] **Step 3: Implement**

```rust
use crate::entropy::entropy_of_guess;
use crate::filter::filter_candidates;
use crate::pattern::{compute_pattern, ALL_GREEN};
use crate::words::Word;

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
            if b.0 > a.0 || (b.0 == a.0 && b.1 < a.1) { b } else { a }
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
            return GameResult { guesses: turn, solved: true, path };
        }
        remaining = filter_candidates(&remaining, &guess, observed);
        match best_guess(&remaining) {
            Some(next) => guess = next,
            None => break,
        }
    }
    GameResult { guesses: max_guesses, solved: false, path }
}
```

- [ ] **Step 4: Run to verify pass**

Run: `cargo test -p wordtropy-engine solver`
Expected: PASS (3 tests).

- [ ] **Step 5: Commit**

```bash
git add engine/src/solver.rs
git commit -m "feat(engine): greedy entropy solver with deterministic tiebreak + game sim"
```

---

### Task 9: Benchmark harness binary

**Files:**
- Create: `bench-harness/Cargo.toml`
- Create: `bench-harness/src/main.rs`
- Modify: `Cargo.toml` (restore `members = ["engine", "bench-harness"]`)

**Interfaces:**
- Consumes: `wordtropy_engine::{words, solver, entropy, pattern}`.
- Produces: a CLI that, for a chosen `CandidatePool`, simulates every answer as the secret and
  prints solve rate, average guesses (over wins), and the guess-count histogram (1..=7, where 7
  = fail bucket, matching the paper's Figures 13–14).

- [ ] **Step 1: Write the harness with a self-check test**

`bench-harness/Cargo.toml`:
```toml
[package]
name = "wordtropy-bench"
version = "0.1.0"
edition.workspace = true

[[bin]]
name = "wordtropy-bench"
path = "src/main.rs"

[dependencies]
wordtropy-engine = { path = "../engine" }
clap.workspace = true
rayon.workspace = true
```

`bench-harness/src/main.rs`:
```rust
//! Headless benchmark: simulate every answer as the secret and report aggregate metrics.
use clap::Parser;
use rayon::prelude::*;
use wordtropy_engine::entropy::entropy_of_guess;
use wordtropy_engine::solver::{initial_candidates, play, CandidatePool};
use wordtropy_engine::words::{load_answers, load_guesses, Word};

#[derive(Parser)]
struct Args {
    /// Candidate pool: "paper" (12,972) or "answers" (2,315).
    #[arg(long, default_value = "paper")]
    pool: String,
    /// Max guesses before a game is counted as a loss.
    #[arg(long, default_value_t = 6)]
    max_guesses: usize,
}

struct Summary {
    total: usize,
    wins: usize,
    sum_win_guesses: usize,
    histogram: [usize; 8], // index 1..=6 wins; index 7 = loss bucket
}

fn run(pool: CandidatePool, max_guesses: usize) -> Summary {
    let guesses = load_guesses().expect("guesses");
    let answers = load_answers().expect("answers");
    let seed = initial_candidates(pool, &guesses, &answers);
    // Opener is fixed (same starting candidate set for every secret); compute once.
    let opener = best_opener(&seed);

    let results: Vec<_> = answers
        .par_iter()
        .map(|secret| play(secret, &opener, seed.clone(), max_guesses))
        .collect();

    let mut s = Summary { total: results.len(), wins: 0, sum_win_guesses: 0, histogram: [0; 8] };
    for r in &results {
        if r.solved {
            s.wins += 1;
            s.sum_win_guesses += r.guesses;
            s.histogram[r.guesses.min(6)] += 1;
        } else {
            s.histogram[7] += 1;
        }
    }
    s
}

/// Highest-entropy opener over the seed pool (computed once, parallel).
fn best_opener(seed: &[Word]) -> Word {
    seed.par_iter()
        .map(|g| (entropy_of_guess(g, seed), *g))
        .reduce(|| (f64::NEG_INFINITY, seed[0]),
                |a, b| if b.0 > a.0 || (b.0 == a.0 && b.1 < a.1) { b } else { a })
        .1
}

fn main() {
    let args = Args::parse();
    let pool = match args.pool.as_str() {
        "answers" => CandidatePool::AnswerSet,
        _ => CandidatePool::PaperFaithful,
    };
    let s = run(pool, args.max_guesses);
    let avg = s.sum_win_guesses as f64 / s.wins.max(1) as f64;
    println!("pool={:?} max_guesses={}", pool, args.max_guesses);
    println!("solve_rate = {:.2}% ({}/{})", 100.0 * s.wins as f64 / s.total as f64, s.wins, s.total);
    println!("avg_guesses (wins) = {:.4}", avg);
    println!("histogram (guesses -> count):");
    for n in 1..=6 { println!("  {} -> {}", n, s.histogram[n]); }
    println!("  X -> {} (losses)", s.histogram[7]);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn answers_pool_solves_a_known_secret() {
        // Sanity: with the answer-set pool, a quick run on a tiny secret list solves.
        let guesses = load_guesses().unwrap();
        let answers = load_answers().unwrap();
        let seed = initial_candidates(CandidatePool::AnswerSet, &guesses, &answers);
        let opener = best_opener(&seed);
        let r = play(&Word::parse("plant").unwrap(), &opener, seed, 6);
        assert!(r.solved);
    }
}
```

- [ ] **Step 2: Build and run the self-check test**

Run: `cargo test -p wordtropy-bench --release`
Expected: PASS.

- [ ] **Step 3: Run the full benchmark (both pools)**

Run:
```bash
cargo run -p wordtropy-bench --release -- --pool paper
cargo run -p wordtropy-bench --release -- --pool answers
```
Expected: `paper` pool reproduces the paper — solve rate > 99%; print the average and
histogram. `answers` pool should show a *better* average (this previews the M2 improvement).
Record both outputs.

- [ ] **Step 4: Verify the acceptance gate for M1**

The paper-faithful run must show **solve rate > 99%** and an average in the paper's ballpark
(~4 guesses for greedy paper-faithful; the answer-set pool should be lower). If solve rate is
materially below 99%, stop and debug (most likely a pattern or filtering bug) before proceeding.

- [ ] **Step 5: Commit**

```bash
git add bench-harness Cargo.toml
git commit -m "feat(bench): headless benchmark harness reproducing paper metrics"
```

---

### Task 10: Milestone-1 PROGRESS note + boundary commit

**Files:**
- Create: `PROGRESS.md`

- [ ] **Step 1: Write the PROGRESS note**

`PROGRESS.md`:
```markdown
# Wordtropy — PROGRESS

## Milestone 1 — Engine core + benchmark (DONE)
- Word representation ([u8;5]) + parsing + letter counts.
- Duplicate-safe pattern computation; roget verbatim + property + differential tests.
- Candidate filtering via compute_pattern reuse.
- Vendored original Wordle lists (guesses ~12,972 / answers ~2,315); see engine/assets/SOURCES.md.
- Uniform Shannon entropy; golden test: tares = 6.2315 (paper Figure 8).
- Rayon pattern matrix + bincode cache.
- Greedy solver with deterministic (alphabetical) tiebreak; configurable candidate pool.
- Benchmark harness: solve rate / avg guesses / histogram for both pools.

### Measured results (fill in from Task 9 run)
- PaperFaithful: solve_rate = __%, avg_guesses = __
- AnswerSet:     solve_rate = __%, avg_guesses = __

## Next: Milestone 2 — improvements (frequency priors, recency weighting, expected-guesses
## objective + tiebreak, exploratory guessing + pruning, hard mode, realized-bits, acceptance gates).
```

(Replace the `__` placeholders with the actual numbers from the Task 9 benchmark run.)

- [ ] **Step 2: Commit the milestone boundary**

```bash
git add PROGRESS.md
git commit -m "docs: milestone 1 complete — engine core + benchmark PROGRESS note"
```

- [ ] **Step 3: Check in with the user** before starting Milestone 2.

---

## Self-Review (completed by planner)

**Spec coverage (M1 scope):** word lists §5.1 → T5; representation §5.2 → T2; pattern §5.3 →
T3; matrix+cache §5.4 → T7; entropy §5.5 → T6; deterministic tiebreak (improvement C) → T8;
candidate-pool configurability (design §2) → T8; property/differential tests (improvement A/B)
→ T3/T4; benchmark + golden numbers §9 → T6/T9. Out of M1 scope by design: frequency priors,
recency weighting, expected-guesses objective, exploratory guessing, hard mode, lookahead,
optimal mode, Tauri/UI (Milestones 2–5).

**Placeholder scan:** the only intentional fill-ins are the measured benchmark numbers in
PROGRESS.md (T10) and the data-sourcing note in T5 (cannot hardcode 12,972 words into the plan).
No "TBD"/"add error handling"/"similar to Task N" placeholders remain.

**Type consistency:** `Word`, `Pattern`, `Tile`, `compute_pattern`, `entropy_of_guess`,
`filter_candidates`, `PatternMatrix`, `CandidatePool`, `best_guess`, `play`, `GameResult`,
`initial_candidates` are defined once and used with matching signatures across tasks.
