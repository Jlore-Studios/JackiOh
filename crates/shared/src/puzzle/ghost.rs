//! The simulated opponent of a rated Rush battle (SPEC §17.11, R8359000): what it does and when, worked out in
//! full from the battle's seed, its rating and the battle's puzzles, and the name it plays under; and the battle
//! rating's Glicko-2 update (R8359004).

use jackioh_engine::Rng;
use jackioh_run::puzzle::Tier;
use serde::{Deserialize, Serialize};

use crate::bots::names::draw_username;
use crate::bots::signals::standard_normal;
use crate::config::{
    BOT_DEFAULT_USERNAME_SHARE, GHOST_MEDIAN_MS_EASY, GHOST_MEDIAN_MS_HARD, GHOST_MEDIAN_MS_MEDIUM,
    GHOST_MIN_MS, GHOST_SOLVE_SCALE, GHOST_TIME_SCALE, GHOST_TIME_SIGMA,
};
use crate::ranked::glicko2::{Glicko, RatedGame, START_GLICKO, Score, rate_game_scored};

/// One of the battle's puzzles as it was rated when the battle was made.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GhostPuzzle {
    pub tier: Tier,
    pub rating: f64,
}

/// One answer: how long after the battle's start it falls, and whether it solved or was a strike.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct GhostAnswer {
    pub ms: i64,
    pub solved: bool,
}

fn median_ms(tier: Tier) -> f64 {
    match tier {
        Tier::Easy => GHOST_MEDIAN_MS_EASY,
        Tier::Medium => GHOST_MEDIAN_MS_MEDIUM,
        Tier::Hard | Tier::HallOfFame => GHOST_MEDIAN_MS_HARD,
    }
}

/// R8359000: how likely a ghost of `rating` solves a puzzle rated `puzzle`.
pub fn ghost_solve_chance(rating: f64, puzzle: f64) -> f64 {
    1.0 / (1.0 + 10f64.powf((puzzle - rating) / GHOST_SOLVE_SCALE))
}

/// R8359000: the ghost's answers in order, up to `duration_ms` or its `strikes`-th strike. A miss takes the time
/// a solve would.
pub fn ghost_timeline(
    seed: &str,
    rating: f64,
    puzzles: &[GhostPuzzle],
    duration_ms: i64,
    strikes: usize,
) -> Vec<GhostAnswer> {
    let mut rng = Rng::new(&format!("{seed}:ghost"), 0);
    let mut answers = Vec::new();
    let mut ms = 0i64;
    let mut missed = 0;
    for puzzle in puzzles {
        if missed >= strikes {
            break;
        }
        let solved = rng.next() < ghost_solve_chance(rating, puzzle.rating);
        let noise = (GHOST_TIME_SIGMA * standard_normal(&mut rng)).exp();
        let slower = 10f64.powf((puzzle.rating - rating) / GHOST_TIME_SCALE);
        let took = (median_ms(puzzle.tier) * slower * noise)
            .max(GHOST_MIN_MS)
            .round();
        // A float past i64's range saturates.
        ms = ms.saturating_add(took as i64);
        if ms > duration_ms {
            break;
        }
        missed += usize::from(!solved);
        answers.push(GhostAnswer { ms, solved });
    }
    answers
}

/// R8359000: the name a ladder bot would draw (R1454), or none for the default one, as often as a bot keeps it.
pub fn ghost_name(seed: &str, accepts: &mut dyn FnMut(&str) -> Option<String>) -> Option<String> {
    let mut rng = Rng::new(&format!("{seed}:ghost-name"), 0);
    if rng.chance(BOT_DEFAULT_USERNAME_SHARE) {
        return None;
    }
    draw_username(&mut rng, accepts)
}

/// R8359004: what a ghost of `rating` counts as in the update: as uncertain as a new player.
pub fn ghost_glicko(rating: f64) -> Glicko {
    Glicko {
        rating,
        ..START_GLICKO
    }
}

/// R8359004: one rated battle, `score_a` 1 for a win of `a`, 0.5 for a draw, 0 for a loss; each side moves
/// against the other's rating from before it.
pub fn rate_battle(a: &Glicko, b: &Glicko, score_a: Score) -> RatedGame {
    rate_game_scored(a, b, score_a, 1.0 - score_a)
}
