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

The two corpora are blended by percentile rank; a word missing from one source uses the other.

## Past answers (for recency-weighted priors)

| File | Rows | Source |
|---|---|---|
| `past-answers.csv` | 1,827 (`date,word`) | **NYT official Wordle API**: `https://www.nytimes.com/svc/wordle/v2/YYYY-MM-DD.json` (`solution` field), fetched per day 2021-06-19 → 2026-06-19. Authoritative. |

The real played daily history (100% coverage, capped at today). Some words have been reused, so
the recency logic tracks each word's most-recent use. The app refreshes this from the same NYT
API on launch, appending new dates; it is a living, swappable asset.

## Licensing

- **Code**: MIT (see the repository `LICENSE`).
- `freq_subs.tsv`: derived from OpenSubtitles frequencies (hermitdave/FrequencyWords),
  licensed **CC-BY-SA-4.0**; this file remains under CC-BY-SA-4.0 with attribution.
- `freq_google.tsv`: from 3Blue1Brown's `freq_map.json` (MIT) and Google Books Ngram (open).
- `answers.txt`, `guesses.txt`, `answers_current.txt`: the original Wordle word lists, widely
  mirrored; plain word lists carry little to no copyright.
- `past-answers.csv`: factual date-to-word records from the public NYT Wordle API; facts are not
  copyrightable.

Wordle is a game by The New York Times; this project is not affiliated with NYT. Word lists are
swappable by design. Not legal advice.

## NYT drift note

NYT curates the answer set and abandoned the fixed original daily order post-2022, so the live
answer pool differs from this original 2,315. These files reproduce the paper; for live play
use the engine's "full-list-as-answers" safety toggle.
