//! Wordtropy engine: headless Wordle entropy solver core.

pub mod words;
pub mod pattern;
pub mod filter;
pub mod entropy;
pub mod matrix;
pub mod priors;
pub mod recency;
pub mod scoring;
pub mod explore;
pub mod solver;

#[cfg(test)]
mod smoke {
    #[test]
    fn workspace_builds() {
        assert_eq!(2 + 2, 4);
    }
}
