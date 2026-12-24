//! §17.5, R8354002: the rating model, in integers.

use serde::{Deserialize, Serialize};

use super::Tier;
use crate::config::{
    PUZZLE_BAND_EASY, PUZZLE_BAND_EXTREME, PUZZLE_BAND_HARD, PUZZLE_BAND_MEDIUM, PUZZLE_RATING_PER_ACTION,
    PUZZLE_RATING_PER_DISTRACTOR, PUZZLE_RATING_PER_EXTRA_SOLUTION, PUZZLE_RATING_PER_NICHE,
    PUZZLE_RATING_PER_ORDER_PERCENT, PUZZLE_RATING_PER_TREE_DOUBLING,
};

/// R8354002: what the rating reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RatingFeatures {
    pub solution_actions: u32,
    pub tree_states: u64,
    pub distractors: u32,
    pub niche_cards: u32,
    pub order_share_percent: u32,
    pub solutions: u32,
}

/// R8354002: a tier's band, lowest and highest; the Hall of Fame's is Extreme's (R8365000).
pub fn band(tier: Tier) -> (i32, i32) {
    match tier {
        Tier::Easy => PUZZLE_BAND_EASY,
        Tier::Medium => PUZZLE_BAND_MEDIUM,
        Tier::Hard => PUZZLE_BAND_HARD,
        Tier::HallOfFame => PUZZLE_BAND_EXTREME,
    }
}

/// R8354002: the rating, clamped into the tier's band.
pub fn rate(features: &RatingFeatures, tier: Tier) -> i32 {
    let (low, high) = band(tier);
    let doublings = features.tree_states.max(1).ilog2();
    let raw = i64::from(low)
        + i64::from(PUZZLE_RATING_PER_ACTION) * i64::from(features.solution_actions)
        + i64::from(PUZZLE_RATING_PER_TREE_DOUBLING) * i64::from(doublings)
        + i64::from(PUZZLE_RATING_PER_DISTRACTOR) * i64::from(features.distractors)
        + i64::from(PUZZLE_RATING_PER_NICHE) * i64::from(features.niche_cards)
        - i64::from(PUZZLE_RATING_PER_ORDER_PERCENT) * i64::from(features.order_share_percent)
        - i64::from(PUZZLE_RATING_PER_EXTRA_SOLUTION) * i64::from(features.solutions.saturating_sub(1));
    raw.clamp(i64::from(low), i64::from(high)) as i32
}
