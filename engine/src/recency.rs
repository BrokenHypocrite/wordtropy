//! Dated past-answers + recency decay factor.

use crate::words::Word;
use std::collections::HashMap;

/// Days since the Unix epoch (1970-01-01) for a civil date (Howard Hinnant's algorithm).
pub fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = y - (m <= 2) as i64;
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400; // [0, 399]
    let m = m as i64;
    let d = d as i64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1; // [0, 365]
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy; // [0, 146096]
    era * 146097 + doe - 719468
}

/// Civil date (year, month, day) for a day-number since 1970-01-01 (inverse of days_from_civil).
pub fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as i64; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365; // [0, 399]
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32; // [1, 31]
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32; // [1, 12]
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Recency configuration for past-answer down-weighting.
pub struct RecencyConfig {
    pub tau: f64,
    pub floor: f64,
    pub today: i64,
}

impl Default for RecencyConfig {
    fn default() -> Self {
        RecencyConfig {
            tau: 365.0,
            floor: 0.02,
            today: days_from_civil(2026, 6, 19),
        }
    }
}

/// Map of words to the day-number they were last an answer, plus a date→word index.
pub struct PastAnswers {
    used: HashMap<Word, i64>,
    by_day: HashMap<i64, Word>,
}

impl PastAnswers {
    /// Parse a `date,word` CSV (ISO dates, header skipped).
    pub fn parse(csv: &str) -> PastAnswers {
        let mut used = HashMap::new();
        let mut by_day = HashMap::new();
        for line in csv.lines() {
            if line.starts_with("date,") || line.trim().is_empty() {
                continue;
            }
            let mut it = line.split(',');
            let (Some(date), Some(word)) = (it.next(), it.next()) else {
                continue;
            };
            let parts: Vec<&str> = date.trim().split('-').collect();
            if parts.len() != 3 {
                continue;
            }
            let (Ok(y), Ok(m), Ok(d)) = (
                parts[0].parse::<i64>(),
                parts[1].parse::<u32>(),
                parts[2].parse::<u32>(),
            ) else {
                continue;
            };
            if let Ok(w) = Word::parse(word.trim()) {
                // Keep the most recent use if a word ever repeats.
                let day = days_from_civil(y, m, d);
                let entry = used.entry(w).or_insert(day);
                *entry = (*entry).max(day);
                by_day.insert(day, w);
            }
        }
        PastAnswers { used, by_day }
    }

    /// The answer for a given day-number, if known (date→word).
    pub fn word_on(&self, day: i64) -> Option<Word> {
        self.by_day.get(&day).copied()
    }

    /// Default past-answers from the vendored CSV.
    pub fn load_default() -> PastAnswers {
        PastAnswers::parse(include_str!("../assets/past-answers.csv"))
    }

    /// Bundled past-answers merged with an `extra` CSV (e.g. live updates fetched from the NYT
    /// API). Later dates win, so the extra refreshes/extends the bundled history.
    pub fn load_default_with_extra(extra: &str) -> PastAnswers {
        let bundled = include_str!("../assets/past-answers.csv");
        let mut combined = String::with_capacity(bundled.len() + extra.len() + 1);
        combined.push_str(bundled);
        combined.push('\n');
        combined.push_str(extra);
        PastAnswers::parse(&combined)
    }

    /// The most recent day-number present, if any (used to decide what to fetch on refresh).
    pub fn latest_day(&self) -> Option<i64> {
        self.by_day.keys().copied().max()
    }

    /// All words that have ever been an answer (sorted, unique). Used to keep the answer pools
    /// in sync with NYT additions.
    pub fn answer_words(&self) -> Vec<Word> {
        let mut v: Vec<Word> = self.used.keys().copied().collect();
        v.sort();
        v
    }

    /// Days since `w` was last used as of `today`; `None` if never used, or last used today or
    /// later. Today's answer is the *current* puzzle, not a spent past answer, so it must not be
    /// penalized or excluded — only strictly-past uses count.
    pub fn days_since(&self, w: &Word, today: i64) -> Option<i64> {
        let used = *self.used.get(w)?;
        let d = today - used;
        if d <= 0 {
            None
        } else {
            Some(d)
        }
    }
}

/// Recency factor in [floor, 1]: recent use → ≈floor, long-ago/never → →1.0.
pub fn recency_factor(days_since: Option<i64>, tau: f64, floor: f64) -> f64 {
    match days_since {
        None => 1.0,
        Some(d) => {
            let d = d.max(0) as f64;
            floor + (1.0 - floor) * (1.0 - (-d / tau).exp())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::words::Word;

    fn w(s: &str) -> Word {
        Word::parse(s).unwrap()
    }

    #[test]
    fn civil_from_days_round_trips() {
        for (y, m, d) in [(1970, 1, 1), (2021, 6, 19), (2026, 6, 19), (2099, 12, 31)] {
            let z = days_from_civil(y, m, d);
            assert_eq!(civil_from_days(z), (y, m, d));
        }
    }

    #[test]
    fn days_from_civil_known_epochs() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_from_civil(2021, 6, 19), 18797);
        assert_eq!(days_from_civil(2026, 6, 19), 20623);
        assert_eq!(days_from_civil(2021, 6, 20) - days_from_civil(2021, 6, 19), 1);
    }

    #[test]
    fn recency_factor_bounds_and_monotonicity() {
        assert_eq!(recency_factor(None, 365.0, 0.02), 1.0);
        let at_zero = recency_factor(Some(0), 365.0, 0.02);
        assert!((at_zero - 0.02).abs() < 1e-9);
        let near = recency_factor(Some(30), 365.0, 0.02);
        let far = recency_factor(Some(1000), 365.0, 0.02);
        assert!(near < far);
        assert!(far < 1.0);
        assert!(recency_factor(Some(100_000), 365.0, 0.02) > 0.999);
    }

    #[test]
    fn parses_dated_csv_and_handles_future() {
        let csv = "date,word\n2021-06-19,cigar\n2099-01-01,zzzzz\n";
        let pa = PastAnswers::parse(csv);
        let today = days_from_civil(2026, 6, 19);
        assert_eq!(pa.days_since(&w("cigar"), today), Some(today - 18797));
        assert_eq!(pa.days_since(&w("zzzzz"), today), None); // future use
        assert_eq!(pa.days_since(&w("never"), today), None); // never used
    }

    #[test]
    fn extra_merges_and_extends_latest_day() {
        let pa = PastAnswers::load_default_with_extra("2099-01-02,zzzaz\n");
        assert_eq!(pa.latest_day(), Some(days_from_civil(2099, 1, 2)));
        assert_eq!(pa.word_on(days_from_civil(2099, 1, 2)), Some(w("zzzaz")));
        // bundled history is still present
        assert_eq!(pa.word_on(days_from_civil(2026, 6, 19)), Some(w("emoji")));
    }

    #[test]
    fn word_on_reverse_lookup() {
        let pa = PastAnswers::parse("date,word\n2026-06-19,emoji\n2021-06-19,cigar\n");
        assert_eq!(pa.word_on(days_from_civil(2026, 6, 19)), Some(w("emoji")));
        assert_eq!(pa.word_on(days_from_civil(2021, 6, 19)), Some(w("cigar")));
        assert_eq!(pa.word_on(days_from_civil(2030, 1, 1)), None);
    }

    #[test]
    fn todays_answer_is_not_a_past_answer() {
        // A word used exactly today must not be penalized (it IS today's solution).
        let csv = "date,word\n2026-06-19,emoji\n";
        let pa = PastAnswers::parse(csv);
        let today = days_from_civil(2026, 6, 19);
        assert_eq!(pa.days_since(&w("emoji"), today), None);
        assert_eq!(recency_factor(pa.days_since(&w("emoji"), today), 365.0, 0.02), 1.0);
    }

    #[test]
    fn default_history_is_real_nyt_sequence() {
        let pa = PastAnswers::load_default();
        let today = days_from_civil(2026, 6, 19);
        // EMOJI is the real answer on 2026-06-19 (today) -> not a past answer -> None.
        assert_eq!(pa.days_since(&w("emoji"), today), None);
        // The day before, a genuinely past answer exists and is penalized.
        let yesterday = days_from_civil(2026, 6, 18);
        // CIGAR was reused (2021-06-19 and 2026-02-02); we track the most recent past use.
        let cigar = pa.days_since(&w("cigar"), yesterday).expect("cigar was used");
        assert_eq!(cigar, yesterday - days_from_civil(2026, 2, 2));
        // A non-word never appears.
        assert_eq!(pa.days_since(&w("zzzzz"), today), None);
    }
}
