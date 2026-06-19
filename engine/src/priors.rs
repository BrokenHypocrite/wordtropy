//! Frequency-weighted priors: blend two corpora by percentile rank, map to a sigmoid weight.

use crate::words::Word;
use std::collections::HashMap;

/// Sigmoid parameters mapping a blended percentile rank to a prior weight.
pub struct PriorConfig {
    pub center: f64,
    pub steepness: f64,
}

impl Default for PriorConfig {
    fn default() -> Self {
        PriorConfig {
            center: 0.5,
            steepness: 10.0,
        }
    }
}

/// Per-word blended percentile rank in [0,1], with a sigmoid weighting on demand.
pub struct Priors {
    ranks: HashMap<Word, f64>,
    cfg: PriorConfig,
}

/// Parse a `word\tvalue` TSV into percentile ranks in [0,1] (ascending by value).
fn percentile_ranks(tsv: &str) -> HashMap<Word, f64> {
    let mut entries: Vec<(Word, f64)> = tsv
        .lines()
        .filter_map(|line| {
            let mut it = line.split('\t');
            let w = Word::parse(it.next()?.trim()).ok()?;
            let v: f64 = it.next()?.trim().parse().ok()?;
            Some((w, v))
        })
        .collect();
    entries.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
    let n = entries.len();
    let mut out = HashMap::with_capacity(n);
    for (i, (w, _)) in entries.into_iter().enumerate() {
        let r = if n > 1 { i as f64 / (n - 1) as f64 } else { 0.5 };
        out.insert(w, r);
    }
    out
}

fn sigmoid(x: f64) -> f64 {
    1.0 / (1.0 + (-x).exp())
}

impl Priors {
    /// Blend two `word\tvalue` TSVs: average the percentile ranks of whichever sources contain
    /// each word (words in neither keep no entry → rank 0.0 at lookup).
    pub fn from_blended(google: &str, subs: &str, cfg: PriorConfig) -> Priors {
        let g = percentile_ranks(google);
        let s = percentile_ranks(subs);
        let mut ranks: HashMap<Word, f64> = HashMap::new();
        let mut keys: Vec<Word> = g.keys().copied().collect();
        keys.extend(s.keys().copied());
        keys.sort();
        keys.dedup();
        for w in keys {
            let mut sum = 0.0;
            let mut count = 0.0;
            if let Some(&r) = g.get(&w) {
                sum += r;
                count += 1.0;
            }
            if let Some(&r) = s.get(&w) {
                sum += r;
                count += 1.0;
            }
            ranks.insert(w, if count > 0.0 { sum / count } else { 0.0 });
        }
        Priors { ranks, cfg }
    }

    /// Default priors from the vendored Google Books + OpenSubtitles tables.
    pub fn load_default() -> Priors {
        Priors::from_blended(
            include_str!("../assets/freq_google.tsv"),
            include_str!("../assets/freq_subs.tsv"),
            PriorConfig::default(),
        )
    }

    /// Blended percentile rank in [0,1]; 0.0 for unknown words.
    pub fn rank(&self, w: &Word) -> f64 {
        self.ranks.get(w).copied().unwrap_or(0.0)
    }

    /// Prior weight = sigmoid over the blended rank.
    pub fn weight(&self, w: &Word) -> f64 {
        sigmoid(self.cfg.steepness * (self.rank(w) - self.cfg.center))
    }

    /// Prior weights aligned to the input order.
    pub fn weights_for(&self, words: &[Word]) -> Vec<f64> {
        words.iter().map(|w| self.weight(w)).collect()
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
    fn blend_averages_available_sources() {
        let google = "alpha\t1\nbravo\t2\ncrane\t3";
        let subs = "bravo\t10\ndelta\t20";
        let p = Priors::from_blended(google, subs, PriorConfig::default());
        // google: alpha=0.0, bravo=0.5, crane=1.0 ; subs: bravo=0.0, delta=1.0
        assert!((p.rank(&w("alpha")) - 0.0).abs() < 1e-9);
        assert!((p.rank(&w("bravo")) - 0.25).abs() < 1e-9); // avg(0.5, 0.0)
        assert!((p.rank(&w("crane")) - 1.0).abs() < 1e-9);
        assert!((p.rank(&w("delta")) - 1.0).abs() < 1e-9);
        assert!((p.rank(&w("eagle")) - 0.0).abs() < 1e-9); // in neither
    }

    #[test]
    fn higher_frequency_yields_higher_weight() {
        let p = Priors::load_default();
        assert!(p.weight(&w("about")) > p.weight(&w("aalii")));
        assert!(p.weight(&w("their")) > p.weight(&w("zhomo")));
    }

    #[test]
    fn weights_for_aligns_with_input_order() {
        let p = Priors::load_default();
        let ws = p.weights_for(&[w("about"), w("aalii")]);
        assert_eq!(ws.len(), 2);
        assert!(ws[0] > ws[1]);
    }
}
