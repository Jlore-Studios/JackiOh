//! The engine's only randomness (§10.7, §9.3); (seed, cursor), kept in GameState, reproduces a sequence
//! anywhere. Per SURFACE §6.3, bit for bit for the golden traces: xmur3 of the seed's UTF-16 units seeds
//! mulberry32; draw `n` is mulberry32 at `(seed_int, n)`, wrapping mod 2^32.

/// xmur3: seeds mulberry32 from the string.
fn seed_to_int(seed: &str) -> u32 {
    let units: Vec<u16> = seed.encode_utf16().collect();
    // JS `seed.length` counts UTF-16 code units.
    let mut h: u32 = 1_779_033_703_u32 ^ (units.len() as u32);
    for unit in units {
        h = (h ^ u32::from(unit)).wrapping_mul(3_432_918_353);
        h = h.rotate_left(13);
    }
    h = (h ^ (h >> 16)).wrapping_mul(2_246_822_507);
    h = (h ^ (h >> 13)).wrapping_mul(3_266_489_909);
    h ^ (h >> 16)
}

/// mulberry32 at step `n`.
fn value_at(seed_int: u32, n: u32) -> f64 {
    let mut a: u32 = seed_int.wrapping_add(n.wrapping_mul(0x6d2b_79f5));
    a = (a ^ (a >> 15)).wrapping_mul(a | 1);
    a ^= a.wrapping_add((a ^ (a >> 7)).wrapping_mul(a | 61));
    f64::from(a ^ (a >> 14)) / 4_294_967_296.0
}

/// R8190000: a rare roll off a side stream of the match's `seed`, `stream` and `key` naming it, so it draws
/// nothing from the match rng and moves no cursor; it hits on its draw's top value, as `Rng::rare` does.
pub fn rare_side_roll(seed: &str, stream: &str, key: &str, odds: i32) -> bool {
    Rng::new(&format!("{seed}{stream}:{key}"), 0).rare(odds)
}

/// Only seed and cursor: a clone forks; `Rng::new(seed, rng.cursor())` resumes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rng {
    seed_int: u32,
    cursor: u32,
}

impl Rng {
    pub fn new(seed: &str, cursor: u32) -> Rng {
        Rng {
            seed_int: seed_to_int(seed),
            cursor,
        }
    }

    /// Draws taken, stored in state to resume.
    pub fn cursor(&self) -> u32 {
        self.cursor
    }

    /// A float in [0, 1).
    #[expect(
        clippy::should_implement_trait,
        reason = "TS's name (SURFACE §6.3); an Rng is not an Iterator"
    )]
    pub fn next(&mut self) -> f64 {
        let value = value_at(self.seed_int, self.cursor);
        self.cursor += 1;
        value
    }

    /// An integer in [0, n); `n <= 0` is 0 and draws nothing.
    pub fn int(&mut self, n: i32) -> i32 {
        if n <= 0 {
            return 0;
        }
        (self.next() * f64::from(n)).floor() as i32 % n
    }

    /// R8190000: true once in `odds` (one draw of `int`), on its top value `odds - 1`, so the low
    /// draws a seed's first cursors often give leave a rare roll alone.
    pub fn rare(&mut self, odds: i32) -> bool {
        odds > 0 && self.int(odds) == odds - 1
    }

    /// Uniform; an empty list is `None`, no draw.
    pub fn pick<'a, T>(&mut self, list: &'a [T]) -> Option<&'a T> {
        if list.is_empty() {
            return None;
        }
        let at = self.int(list.len() as i32);
        list.get(at as usize)
    }

    /// Fisher-Yates.
    pub fn shuffle<T: Clone>(&mut self, list: &[T]) -> Vec<T> {
        let mut out = list.to_vec();
        for i in (1..out.len()).rev() {
            let j = self.int(i as i32 + 1) as usize;
            out.swap(i, j);
        }
        out
    }

    pub fn coin(&mut self) -> bool {
        self.next() < 0.5
    }

    pub fn chance(&mut self, p: f64) -> bool {
        self.next() < p
    }

    /// Lucky X (§6.1): X extra rolls, keeping the best per `better` (`roll` gets the generator); R5236020:
    /// below 0, |X| extra keeping the worst.
    pub fn lucky<T: Clone + PartialEq>(
        &mut self,
        x: i32,
        mut roll: impl FnMut(&mut Rng) -> T,
        better: impl Fn(T, T) -> T,
    ) -> T {
        let mut kept = roll(self);
        for _ in 0..x.unsigned_abs() {
            let next = roll(self);
            kept = if x > 0 {
                better(kept, next)
            } else if better(kept.clone(), next.clone()) == kept {
                next
            } else {
                kept
            };
        }
        kept
    }

    /// R5865306 (VG #82): one outcome of a percentage roll, `weights` listed worst first; Lucky X rolls X more
    /// and keeps the best (the latest listed), Unlucky the worst (R5236020). All weights 0: the first.
    pub fn lucky_outcome(&mut self, weights: &[i32], x: i32) -> usize {
        let total: i32 = weights.iter().map(|weight| (*weight).max(0)).sum();
        if total <= 0 {
            return 0;
        }
        let roll = |rng: &mut Rng| -> usize {
            let mut left = rng.next() * f64::from(total);
            for (index, weight) in weights.iter().enumerate() {
                let weight = f64::from((*weight).max(0));
                if left < weight {
                    return index;
                }
                left -= weight;
            }
            weights.len() - 1
        };
        self.lucky(x, roll, |a, b| a.max(b))
    }

    /// R1440: Lucky X flips X more coins, keeping any heads (§6.1); R5236020: below 0, |X| more, keeping any
    /// tails.
    pub fn lucky_coin(&mut self, x: i32) -> bool {
        self.lucky(x, |rng| rng.coin(), |a, b| a || b)
    }
}

/// `Rng::new` by its SURFACE §4.2 name.
pub fn create_rng(seed: &str, cursor: u32) -> Rng {
    Rng::new(seed, cursor)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SURFACE §6.3 (V3): two seeds' first ten draws, as exact `f64`s.
    #[test]
    fn first_ten_draws_match_typescript() {
        let golden = [
            0.6569062923081219,
            0.9212453747168183,
            0.48674044315703213,
            0.8353869873099029,
            0.1645236941985786,
            0.9309415211901069,
            0.44464601506479084,
            0.746172602288425,
            0.2840092333499342,
            0.3314517338294536,
        ];
        let fuzz = [
            0.14485335885547101,
            0.2014636874664575,
            0.7321288040839136,
            0.5006692679598927,
            0.01700649783015251,
            0.9128239972051233,
            0.10607194644398987,
            0.1391449123620987,
            0.9416085947304964,
            0.5141714666970074,
        ];
        let mut a = Rng::new("golden", 0);
        for expected in golden {
            assert_eq!(a.next(), expected);
        }
        assert_eq!(a.cursor(), 10);
        let mut b = Rng::new("jackioh-fuzz-1", 0);
        for expected in fuzz {
            assert_eq!(b.next(), expected);
        }
    }

    /// Resuming at a cursor continues the sequence.
    #[test]
    fn a_cursor_resumes_the_sequence() {
        let mut from_start = Rng::new("golden", 0);
        for _ in 0..4 {
            from_start.next();
        }
        let mut resumed = Rng::new("golden", 4);
        assert_eq!(resumed.next(), from_start.next());
    }

    /// `int(0)` draws nothing, so five ints end at cursor 4.
    #[test]
    fn int_and_shuffle_match_typescript() {
        let mut q = Rng::new("golden", 0);
        let ints = [q.int(10), q.int(7), q.int(1), q.int(0), q.int(100)];
        assert_eq!(ints, [6, 6, 0, 0, 83]);
        assert_eq!(q.cursor(), 4);
        let mut w = Rng::new("jackioh-fuzz-1", 5);
        assert_eq!(w.shuffle(&[1, 2, 3, 4, 5, 6, 7, 8]), vec![2, 6, 4, 3, 5, 7, 1, 8]);
        assert_eq!(w.cursor(), 12);
    }

    /// A UTF-16 seed: the emoji is two units.
    #[test]
    fn seeds_hash_utf16_code_units() {
        let mut u = Rng::new("x\u{e9}\u{2665}\u{1f600}", 0);
        assert_eq!([u.next(), u.next()], [0.4544040390755981, 0.2282192155253142]);
    }

    #[test]
    fn empty_pick_draws_nothing_and_lucky_rolls_one_plus_x() {
        let mut r = Rng::new("golden", 0);
        let empty: [i32; 0] = [];
        assert_eq!(r.pick(&empty), None);
        assert_eq!(r.cursor(), 0);
        let best = r.lucky(2, |g| g.int(100), |a, b| a.max(b));
        assert_eq!(r.cursor(), 3);
        assert_eq!(best, 92);
    }

    /// R1440: no Lucky, one draw. R5236020: at -1, two flips, tails if either is.
    #[test]
    fn r1440_lucky_coin_with_no_lucky_is_one_draw_exactly_as_coin() {
        for cursor in 0..10 {
            let mut plain = Rng::new("golden", cursor);
            let mut lucky = Rng::new("golden", cursor);
            assert_eq!(lucky.lucky_coin(0), plain.clone().coin());
            assert_eq!(lucky.cursor(), cursor + 1);
            let mut pair = plain.clone();
            let first = pair.coin();
            let both_heads = first && pair.coin();
            let mut unlucky = Rng::new("golden", cursor);
            assert_eq!(unlucky.lucky_coin(-1), both_heads);
            assert_eq!(unlucky.cursor(), cursor + 2);
            plain.coin();
            assert_eq!(plain.cursor(), cursor + 1);
        }
    }

    /// R1440: "golden" lands tails, tails, heads (0.66, 0.92, 0.49); each flip takes 1 + X draws.
    #[test]
    fn r1440_lucky_coin_keeps_heads_if_any_of_its_1_plus_x_coins_lands_heads() {
        let mut first = Rng::new("golden", 0);
        assert!(!first.lucky_coin(1));
        assert_eq!(first.cursor(), 2);
        let mut second = Rng::new("golden", 1);
        assert!(second.lucky_coin(1));
        assert_eq!(second.cursor(), 3);
        let mut third = Rng::new("golden", 0);
        assert!(third.lucky_coin(2));
        assert_eq!(third.cursor(), 3);
    }
}
