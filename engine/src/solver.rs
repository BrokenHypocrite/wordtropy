//! Greedy entropy solver and single-game simulation.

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
            if b.0 > a.0 || (b.0 == a.0 && b.1 < a.1) {
                b
            } else {
                a
            }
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
            return GameResult {
                guesses: turn,
                solved: true,
                path,
            };
        }
        remaining = filter_candidates(&remaining, &guess, observed);
        match best_guess(&remaining) {
            Some(next) => guess = next,
            None => break,
        }
    }
    GameResult {
        guesses: max_guesses,
        solved: false,
        path,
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
    fn best_guess_breaks_ties_alphabetically() {
        let cands = vec![w("crane"), w("brane")];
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
