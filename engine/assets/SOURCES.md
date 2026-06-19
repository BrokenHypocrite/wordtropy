# Word list sources

Original (pre-NYT) Wordle word lists, retrieved 2026-06-19.

| File | Words | Source |
|---|---|---|
| `answers.txt` | 2,315 | cfreshman gist `a03ef2cba789d8cf00c08f767e0fad7b` (`wordle-answers-alphabetical.txt`) |
| `guesses.txt` | 12,972 | union of `answers.txt` + cfreshman gist `cdcdf777450c5b5301e439061d29694c` (`wordle-allowed-guesses.txt`, 10,657 non-answer guesses) |

Processing: stripped carriage returns, lowercased, filtered to `^[a-z]{5}$`, deduplicated,
sorted alphabetically. Verified: answers = 2,315; allowed = 10,657; union = 12,972; zero
overlap between the two source files; every answer present in the guess list.

## Licensing

These are the original Wordle word lists, extracted from the pre-NYT game source and widely
mirrored. NYT now owns Wordle. Bundled here for a **personal, non-public project** with the
user's explicit acceptance (see design doc §12.4, §13). Not legal advice. If this project is
ever distributed publicly, revisit list provenance. Lists are swappable by design.

## NYT drift note

NYT curates the answer set and abandoned the fixed original daily order post-2022, so the live
answer pool differs from this original 2,315. These files reproduce the paper; for live play
use the engine's "full-list-as-answers" safety toggle (design §5.1).
