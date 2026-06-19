//! Headless benchmark: simulate every answer as the secret and report aggregate metrics.
use clap::Parser;
use rayon::prelude::*;
use wordtropy_engine::entropy::entropy_of_guess;
use wordtropy_engine::priors::Priors;
use wordtropy_engine::solver::{
    initial_candidates, play_with, CandidatePool, EngineMode, PlayConfig,
};
use wordtropy_engine::words::{load_answers, load_guesses, Word};

#[derive(Parser)]
struct Args {
    /// Candidate pool: "paper" (12,972) or "answers" (2,315).
    #[arg(long, default_value = "answers")]
    pool: String,
    /// Engine mode: "greedy" or "weighted".
    #[arg(long, default_value = "weighted")]
    mode: String,
    /// Max guesses before a game is counted as a loss.
    #[arg(long, default_value_t = 6)]
    max_guesses: usize,
    /// Run both modes on the answer pool and assert weighted >= greedy (acceptance gate).
    #[arg(long, default_value_t = false)]
    gate: bool,
}

struct Summary {
    total: usize,
    wins: usize,
    sum_win_guesses: usize,
    histogram: [usize; 8], // index 1..=6 wins; index 7 = loss bucket
}

impl Summary {
    fn solve_rate(&self) -> f64 {
        100.0 * self.wins as f64 / self.total.max(1) as f64
    }
    fn avg(&self) -> f64 {
        self.sum_win_guesses as f64 / self.wins.max(1) as f64
    }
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

fn run(pool: CandidatePool, mode: EngineMode, max_guesses: usize) -> (Word, Summary) {
    let guesses = load_guesses().expect("guesses");
    let answers = load_answers().expect("answers");
    let priors = Priors::load_default();
    let seed = initial_candidates(pool, &guesses, &answers);
    let opener = best_opener(&seed);
    let cfg = PlayConfig {
        mode,
        pool,
        ..Default::default()
    };

    let results: Vec<_> = answers
        .par_iter()
        .map(|secret| play_with(secret, &opener, &guesses, &answers, &priors, &cfg, max_guesses))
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
    (opener, s)
}

fn report(label: &str, opener: &Word, s: &Summary) {
    println!("[{}] opener={}", label, opener.as_str());
    println!(
        "  solve_rate = {:.2}% ({}/{})   avg_guesses (wins) = {:.4}",
        s.solve_rate(),
        s.wins,
        s.total,
        s.avg()
    );
    print!("  histogram: ");
    for n in 1..=6 {
        print!("{}:{} ", n, s.histogram[n]);
    }
    println!("X:{}", s.histogram[7]);
}

fn main() {
    let args = Args::parse();

    if args.gate {
        let (g_open, greedy) = run(CandidatePool::AnswerSet, EngineMode::GreedyEntropy, args.max_guesses);
        let (w_open, weighted) =
            run(CandidatePool::AnswerSet, EngineMode::WeightedTiebreak, args.max_guesses);
        report("greedy", &g_open, &greedy);
        report("weighted", &w_open, &weighted);
        let eps = 1e-9;
        let solve_ok = weighted.solve_rate() >= greedy.solve_rate() - eps;
        let avg_ok = weighted.avg() <= greedy.avg() + eps;
        println!(
            "GATE: solve_rate {} ({:.2}% vs {:.2}%) | avg {} ({:.4} vs {:.4})",
            if solve_ok { "PASS" } else { "FAIL" },
            weighted.solve_rate(),
            greedy.solve_rate(),
            if avg_ok { "PASS" } else { "FAIL" },
            weighted.avg(),
            greedy.avg()
        );
        if solve_ok && avg_ok {
            println!("ACCEPTANCE GATE PASSED");
        } else {
            eprintln!("ACCEPTANCE GATE FAILED");
            std::process::exit(1);
        }
        return;
    }

    let pool = match args.pool.as_str() {
        "answers" => CandidatePool::AnswerSet,
        _ => CandidatePool::PaperFaithful,
    };
    let mode = match args.mode.as_str() {
        "greedy" => EngineMode::GreedyEntropy,
        _ => EngineMode::WeightedTiebreak,
    };
    let (opener, s) = run(pool, mode, args.max_guesses);
    report(&format!("{:?}/{:?}", pool, mode), &opener, &s);
}

#[cfg(test)]
mod tests {
    use super::*;
    use wordtropy_engine::solver::play_with;

    #[test]
    fn weighted_mode_runs_small() {
        let guesses = load_guesses().unwrap();
        let answers = load_answers().unwrap();
        let priors = Priors::load_default();
        let seed = initial_candidates(CandidatePool::AnswerSet, &guesses, &answers);
        let opener = best_opener(&seed);
        let cfg = PlayConfig {
            mode: EngineMode::WeightedTiebreak,
            pool: CandidatePool::AnswerSet,
            ..Default::default()
        };
        let r = play_with(
            &Word::parse("plant").unwrap(),
            &opener,
            &guesses,
            &answers,
            &priors,
            &cfg,
            6,
        );
        assert!(r.solved);
    }
}
