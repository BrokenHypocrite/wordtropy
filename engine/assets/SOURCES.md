# Data sources

All assets retrieved 2026-06-19.

## Word lists (original, pre-NYT)

| File | Words | Source |
|---|---|---|
| `answers.txt` | 2,315 | cfreshman gist `a03ef2cba789d8cf00c08f767e0fad7b` (`wordle-answers-alphabetical.txt`) |
| `guesses.txt` | 12,972 | union of `answers.txt` + cfreshman gist `cdcdf777450c5b5301e439061d29694c` (`wordle-allowed-guesses.txt`, 10,657 non-answer guesses) |

Processing: stripped carriage returns, lowercased, filtered to `^[a-z]{5}$`, deduplicated,
sorted alphabetically. Verified: answers = 2,315; allowed = 10,657; union = 12,972; zero
overlap between the two source files; every answer present in the guess list.

## Frequency data (for weighted priors)

| File | Words | Source / license |
|---|---|---|
| `freq_google.tsv` | 12,972 | Google Books Ngram-derived relative frequencies, via 3Blue1Brown's `freq_map.json` (3b1b/videos `_2022/wordle/data`). |
| `freq_subs.tsv` | 10,196 | OpenSubtitles 2018 EN word counts (hermitdave/FrequencyWords, CC-BY-SA-4.0), filtered to our 5-letter words. |

**BNC substitution note:** the design (§12.3) chose Google Books **+** BNC. All BNC/Kilgarriff
mirrors are dead (kilgarriff.co.uk is gone). OpenSubtitles substitutes as the second,
conversational-English corpus — which actually aligns better with the paper's "words used more
frequently in conversational English" future-work framing. 2,776 Wordle words absent from
OpenSubtitles fall back to the Google source / floor. Flagged for user confirmation.

## Past answers (for recency-weighted priors)

| File | Rows | Source / license |
|---|---|---|
| `past-answers.csv` | 1,827 (`date,word`) | **Actual NYT daily answers** 2021-06-19 → 2026-06-19, from TheDude53/wordle-answers (UNLICENSE / public domain), assembled from its `YYYY/MM/DD` files. |

This is the **real played history** (cigar … shout), 100% daily coverage, capped at today. It
replaces an earlier, incorrect file built from the *original pre-NYT schedule* — NYT reordered,
skipped, and removed words after the 2022 takeover, so the original day-index → date mapping did
not match what was actually played and would have misled recency weighting. This is a **living,
swappable, updatable** asset; refresh it to extend coverage past 2026-06-19.

## Licensing

These are the original Wordle word lists, extracted from the pre-NYT game source and widely
mirrored. NYT now owns Wordle. Bundled here for a **personal, non-public project** with the
user's explicit acceptance (see design doc §12.4, §13). Not legal advice. If this project is
ever distributed publicly, revisit list provenance. Lists are swappable by design.

## NYT drift note

NYT curates the answer set and abandoned the fixed original daily order post-2022, so the live
answer pool differs from this original 2,315. These files reproduce the paper; for live play
use the engine's "full-list-as-answers" safety toggle (design §5.1).
