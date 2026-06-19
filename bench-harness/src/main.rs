//! Headless benchmark: simulate every answer as the secret and report aggregate metrics.
use clap::Parser;
use rayon::prelude::*;
use wordtropy_engine::entropy::entropy_of_guess;
use wordtropy_engine::solver::{initial_candidates, play, CandidatePool};
use wordtropy_engine::words::{load_answers, load_guesses, Word};

#[derive(Parser)]
struct Args {
    /// Candidate pool: "paper" (12,972) or "answers" (2,315).
    #[arg(long, default_value = "paper")]
    pool: String,
    /// Max guesses before a game is counted as a loss.
    #[arg(long, default_value_t = 6)]
    max_guesses: usize,
}

struct Summary {
    total: usize,
    wins: usize,
    sum_win_guesses: usize,
    histogram: [usize; 8], // index 1..=6 wins; index 7 = loss bucket
}

fn run(pool: CandidatePool, max_guesses: usize) -> Summary {
    let guesses = load_guesses().expect("guesses");
    let answers = load_answers().expect("answers");
    let seed = initial_candidates(pool, &guesses, &answers);
    // Opener is fixed (same starting candidate set for every secret); compute once.
    let opener = best_opener(&seed);

    let results: Vec<_> = answers
        .par_iter()
        .map(|secret| play(secret, &opener, seed.clone(), max_guesses))
        .collect();

    let mut s = Summary {
        total: results.len(),
        wins: 0,
        sum_win_guesses: 0,
        histogram: [0; 8],
    };
    for r in &results {
        if r.solved {
            s.wins += 1;
            s.sum_win_guesses += r.guesses;
            s.histogram[r.guesses.min(6)] += 1;
        } else {
            s.histogram[7] += 1;
        }
    }
    s
}

/// Highest-entropy opener over the seed pool (computed once, parallel).
fn best_opener(seed: &[Word]) -> Word {
    seed.par_iter()
        .map(|g| (entropy_of_guess(g, seed), *g))
        .reduce(
            || (f64::NEG_INFINITY, seed[0]),
            |a, b| {
                if b.0 > a.0 || (b.0 == a.0 && b.1 < a.1) {
                    b
                } else {
                    a
                }
            },
        )
        .1
}

fn main() {
    let args = Args::parse();
    let pool = match args.pool.as_str() {
        "answers" => CandidatePool::AnswerSet,
        _ => CandidatePool::PaperFaithful,
    };
    let opener = {
        let guesses = load_guesses().expect("guesses");
        let answers = load_answers().expect("answers");
        best_opener(&initial_candidates(pool, &guesses, &answers))
    };
    let s = run(pool, args.max_guesses);
    let avg = s.sum_win_guesses as f64 / s.wins.max(1) as f64;
    println!("pool={:?} opener={} max_guesses={}", pool, opener.as_str(), args.max_guesses);
    println!(
        "solve_rate = {:.2}% ({}/{})",
        100.0 * s.wins as f64 / s.total as f64,
        s.wins,
        s.total
    );
    println!("avg_guesses (wins) = {:.4}", avg);
    println!("histogram (guesses -> count):");
    for n in 1..=6 {
        println!("  {} -> {}", n, s.histogram[n]);
    }
    println!("  X -> {} (losses)", s.histogram[7]);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn answers_pool_solves_a_known_secret() {
        let guesses = load_guesses().unwrap();
        let answers = load_answers().unwrap();
        let seed = initial_candidates(CandidatePool::AnswerSet, &guesses, &answers);
        let opener = best_opener(&seed);
        let r = play(&Word::parse("plant").unwrap(), &opener, seed, 6);
        assert!(r.solved);
    }
}
