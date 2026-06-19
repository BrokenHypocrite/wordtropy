//! Candidate filtering by re-running compute_pattern (improvement B).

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pattern::compute_pattern;
    use crate::words::Word;

    fn w(s: &str) -> Word {
        Word::parse(s).unwrap()
    }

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
