//! Precomputed pattern[guess][answer] matrix with rayon build + bincode cache.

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
        data.par_chunks_mut(cols.max(1))
            .enumerate()
            .for_each(|(gi, row)| {
                let g = &guesses[gi];
                for (ai, a) in answers.iter().enumerate() {
                    row[ai] = compute_pattern(g, a).0;
                }
                on_row(gi);
            });
        PatternMatrix {
            guesses: guesses.len(),
            answers: cols,
            data,
        }
    }

    /// Number of guess rows.
    pub fn guesses(&self) -> usize {
        self.guesses
    }

    /// Number of answer columns.
    pub fn answers(&self) -> usize {
        self.answers
    }

    /// Pattern for guess index `g` against answer index `a`.
    pub fn pattern(&self, g: usize, a: usize) -> Pattern {
        Pattern(self.data[g * self.answers + a])
    }

    /// The raw pattern row for guess index `g` (one byte per answer column).
    pub fn row(&self, g: usize) -> &[u8] {
        let start = g * self.answers;
        &self.data[start..start + self.answers]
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pattern::compute_pattern;
    use crate::words::Word;

    fn w(s: &str) -> Word {
        Word::parse(s).unwrap()
    }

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
        let _ = PatternMatrix::build_with_progress(&guesses, &answers, |_| {
            n.fetch_add(1, Ordering::Relaxed);
        });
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
