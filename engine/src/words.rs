//! Word representation: [u8;5] packing, letter counts, list parsing.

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

/// FNV-1a hash of a word list (order-sensitive), for keying the pattern-matrix cache.
pub fn list_hash(words: &[Word]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for w in words {
        for b in w.bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
    }
    h ^= words.len() as u64;
    h.wrapping_mul(0x100000001b3)
}

/// The original Wordle valid-guess list (~12,972 words), embedded at build time.
pub fn load_guesses() -> Result<Vec<Word>, WordError> {
    parse_list(include_str!("../assets/guesses.txt"))
}

/// The original Wordle answer list (~2,315 words), embedded at build time. Reproduces the paper.
pub fn load_answers() -> Result<Vec<Word>, WordError> {
    parse_list(include_str!("../assets/answers.txt"))
}

/// The curated current answer pool for live play: original answers ∪ all real NYT answers
/// (every entry is also a valid guess). Use this so live candidate filtering does not exclude
/// words NYT promoted to answers after launch.
pub fn load_answers_current() -> Result<Vec<Word>, WordError> {
    parse_list(include_str!("../assets/answers_current.txt"))
}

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

    #[test]
    fn current_answers_cover_nyt_additions_and_are_valid_guesses() {
        use std::collections::HashSet;
        let guesses: HashSet<_> = load_guesses().unwrap().into_iter().collect();
        let original: HashSet<_> = load_answers().unwrap().into_iter().collect();
        let current = load_answers_current().unwrap();
        assert!(current.len() > original.len(), "current={}", current.len());
        // every current answer is a valid guess
        for a in &current {
            assert!(guesses.contains(a), "current answer {} not a valid guess", a.as_str());
        }
        // emoji is a real NYT answer that was NOT in the original pool
        let emoji = Word::parse("emoji").unwrap();
        assert!(!original.contains(&emoji));
        assert!(current.contains(&emoji));
    }
}
