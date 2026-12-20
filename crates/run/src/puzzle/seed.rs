//! R8354004: the puzzles' seeds: the day's puzzle of a tier, and the k-th puzzle of a Puzzle Rush run.

use super::Tier;
use crate::assault::check_day;
use crate::config::{PUZZLE_DAY_SEED_PREFIX, PUZZLE_RUSH_SEED_PREFIX};

/// R8354004: a tier's name in a seed.
pub fn tier_name(tier: Tier) -> Option<&'static str> {
    match tier {
        Tier::Easy => Some("easy"),
        Tier::Medium => Some("medium"),
        Tier::Hard => Some("hard"),
        Tier::HallOfFame => None,
    }
}

/// R8354004: `puzzle-YYYY-MM-DD-<tier>`, refusing bad dates as §16.1 does, and the Hall of Fame.
pub fn puzzle_day_seed(date: &str, tier: Tier) -> Result<String, String> {
    check_day(date)?;
    let name = tier_name(tier).ok_or_else(|| "the Hall of Fame has no day's puzzle".to_string())?;
    Ok(format!("{PUZZLE_DAY_SEED_PREFIX}{date}-{name}"))
}

/// R8354004: `puzzle-rush-<run>-<k>`.
pub fn puzzle_rush_seed(run: &str, k: u32) -> String {
    format!("{PUZZLE_RUSH_SEED_PREFIX}{run}-{k}")
}
