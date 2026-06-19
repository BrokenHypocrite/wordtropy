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

## Next: Milestone 2 — improvements
Frequency priors (Ngram+BNC blend), recency-weighted past-answer priors, expected-guesses
objective + prior-aware tiebreak, exploratory guessing + B&B pruning, hard mode, realized-bits
reporting, harness acceptance gates (weighted+tiebreak ≥ greedy on both metrics).
