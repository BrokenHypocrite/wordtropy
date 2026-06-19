//! Feedback pattern computation: two-pass, base-3 u8 encoding (0..=242).

use crate::words::Word;

/// Per-position feedback color.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Tile {
    Gray = 0,
    Yellow = 1,
    Green = 2,
}

/// A full 5-position feedback pattern, base-3 encoded in 0..=242.
#[derive(Copy, Clone, PartialEq, Eq, Hash, Debug)]
pub struct Pattern(pub u8);

/// Total number of distinct patterns (3^5).
pub const NUM_PATTERNS: usize = 243;

/// The pattern where every tile is green.
pub const ALL_GREEN: Pattern = Pattern(242);

impl Pattern {
    /// Encode 5 tiles base-3 (position 0 least significant).
    pub fn from_tiles(tiles: [Tile; 5]) -> Pattern {
        let mut v = 0u8;
        let mut place = 1u8;
        for t in tiles {
            v += (t as u8) * place;
            place = place.wrapping_mul(3);
        }
        Pattern(v)
    }

    /// Decode this pattern back into 5 tiles.
    pub fn tiles(&self) -> [Tile; 5] {
        let mut v = self.0;
        let mut out = [Tile::Gray; 5];
        for slot in out.iter_mut() {
            *slot = match v % 3 {
                0 => Tile::Gray,
                1 => Tile::Yellow,
                _ => Tile::Green,
            };
            v /= 3;
        }
        out
    }
}

/// Compute Wordle feedback for `guess` against `answer` (two-pass, duplicate-safe).
pub fn compute_pattern(guess: &Word, answer: &Word) -> Pattern {
    let g = guess.bytes();
    let a = answer.bytes();
    let mut tiles = [Tile::Gray; 5];
    let mut counts = answer.letter_counts();

    // Pass 1: greens consume the letter budget.
    for i in 0..5 {
        if g[i] == a[i] {
            tiles[i] = Tile::Green;
            counts[(g[i] - b'a') as usize] -= 1;
        }
    }
    // Pass 2: yellows only while budget remains.
    for i in 0..5 {
        if tiles[i] == Tile::Gray {
            let li = (g[i] - b'a') as usize;
            if counts[li] > 0 {
                tiles[i] = Tile::Yellow;
                counts[li] -= 1;
            }
        }
    }
    Pattern::from_tiles(tiles)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::words::Word;
    use Tile::*;

    fn w(s: &str) -> Word {
        Word::parse(s).unwrap()
    }

    /// Naive independent reference for the differential test (not the impl under test).
    fn reference(guess: &Word, answer: &Word) -> [Tile; 5] {
        let g = guess.bytes();
        let a = answer.bytes();
        let mut out = [Gray; 5];
        let mut used = [false; 5];
        for i in 0..5 {
            if g[i] == a[i] {
                out[i] = Green;
                used[i] = true;
            }
        }
        for i in 0..5 {
            if out[i] == Green {
                continue;
            }
            for j in 0..5 {
                if !used[j] && a[j] == g[i] {
                    out[i] = Yellow;
                    used[j] = true;
                    break;
                }
            }
        }
        out
    }

    // --- roget's cases, ported verbatim (color scenarios) ---
    #[test]
    fn all_green() {
        assert_eq!(
            compute_pattern(&w("abcde"), &w("abcde")).tiles(),
            [Green, Green, Green, Green, Green]
        );
    }
    #[test]
    fn all_gray() {
        assert_eq!(
            compute_pattern(&w("abcde"), &w("fghij")).tiles(),
            [Gray, Gray, Gray, Gray, Gray]
        );
    }
    #[test]
    fn all_yellow() {
        assert_eq!(
            compute_pattern(&w("abcde"), &w("eabcd")).tiles(),
            [Yellow, Yellow, Yellow, Yellow, Yellow]
        );
    }
    #[test]
    fn repeat_green() {
        assert_eq!(
            compute_pattern(&w("aabbb"), &w("aaccc")).tiles(),
            [Green, Green, Gray, Gray, Gray]
        );
    }
    #[test]
    fn repeat_yellow() {
        assert_eq!(
            compute_pattern(&w("aabbb"), &w("ccaac")).tiles(),
            [Yellow, Yellow, Gray, Gray, Gray]
        );
    }
    #[test]
    fn repeat_some_green() {
        assert_eq!(
            compute_pattern(&w("aabbb"), &w("caacc")).tiles(),
            [Yellow, Green, Gray, Gray, Gray]
        );
    }

    // --- classic duplicate-letter bug: guess has two of a letter, answer has one ---
    #[test]
    fn dup_in_guess_single_in_answer() {
        // speed vs abide: only one 'e' present (pos2 yellow), second 'e' gray; d yellow.
        assert_eq!(
            compute_pattern(&w("speed"), &w("abide")).tiles(),
            [Gray, Gray, Yellow, Gray, Yellow]
        );
    }

    #[test]
    fn paper_example_slate_plant() {
        // Paper §1: secret "plant", guess "slate" -> gray green green yellow gray.
        assert_eq!(
            compute_pattern(&w("slate"), &w("plant")).tiles(),
            [Gray, Green, Green, Yellow, Gray]
        );
    }

    // --- encoding ---
    #[test]
    fn encoding_bounds() {
        assert_eq!(Pattern::from_tiles([Gray; 5]).0, 0);
        assert_eq!(Pattern::from_tiles([Green; 5]).0, 242);
        assert_eq!(ALL_GREEN.0, 242);
    }

    #[test]
    fn encode_decode_roundtrip_all_243() {
        for v in 0u8..=242 {
            let p = Pattern(v);
            assert_eq!(Pattern::from_tiles(p.tiles()).0, v);
        }
    }

    // --- property: guessing the answer is all green ---
    #[test]
    fn guess_equals_answer_is_all_green() {
        for s in ["tares", "steel", "abide", "fluff", "queue"] {
            assert_eq!(compute_pattern(&w(s), &w(s)), ALL_GREEN);
        }
    }

    // --- property: green+yellow for a letter never exceeds its count in the answer ---
    #[test]
    fn no_letter_overcounted() {
        let pairs = [
            ("speed", "abide"),
            ("aabbb", "caacc"),
            ("eerie", "there"),
            ("fluff", "offer"),
        ];
        for (g, a) in pairs {
            let gw = w(g);
            let aw = w(a);
            let tiles = compute_pattern(&gw, &aw).tiles();
            let acounts = aw.letter_counts();
            let mut marked = [0u8; 26];
            for i in 0..5 {
                if tiles[i] != Gray {
                    let li = (gw.bytes()[i] - b'a') as usize;
                    marked[li] += 1;
                }
            }
            for li in 0..26 {
                assert!(
                    marked[li] <= acounts[li],
                    "letter {} overcounted for {}/{}",
                    li,
                    g,
                    a
                );
            }
        }
    }

    // --- differential: deterministic pseudo-random pairs vs the naive reference ---
    #[test]
    fn differential_against_reference() {
        let mut seed: u64 = 0x9E3779B97F4A7C15;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let mut rand_word = || {
            let mut b = [0u8; 5];
            for i in 0..5 {
                b[i] = b'a' + (next() % 26) as u8;
            }
            Word::parse(&b.iter().map(|&x| x as char).collect::<String>()).unwrap()
        };
        for _ in 0..20_000 {
            let g = rand_word();
            let a = rand_word();
            assert_eq!(
                compute_pattern(&g, &a).tiles(),
                reference(&g, &a),
                "mismatch g={} a={}",
                g.as_str(),
                a.as_str()
            );
        }
    }
}
