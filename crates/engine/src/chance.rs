//! R8856000: a script's own roll of named outcomes, told to the game record alone.

use crate::config::{ROLL_EXPECTED_SCALE, ROLL_SPLIT_MAX_SIDES};
use crate::script::{Effect, EffectContext, EngineSink};
use crate::state::CardInstance;
use crate::wire::{ChanceOutcome, GameEvent, PlayerId};

pub const CHANCE_HIT_KEY: &str = "hit";
pub const CHANCE_MISS_KEY: &str = "miss";
const COIN_CHANCE: f64 = 0.5;

/// One roll, its outcomes worst first.
#[derive(Clone, Debug)]
pub struct ChanceRoll {
    /// Which of the card's rolls it is, when it makes several.
    roll: Option<&'static str>,
    landed: String,
    outcomes: Vec<ChanceOutcome>,
}

/// The chance each of `weights`, worst first, is the one kept of 1 + |`lucky`| draws (§6.1, R5236020).
fn kept_chances(weights: &[f64], lucky: i32) -> Vec<f64> {
    let whole: f64 = weights.iter().sum();
    if whole <= 0.0 {
        return vec![0.0; weights.len()];
    }
    let draws = lucky.saturating_abs().saturating_add(1);
    let mut below = 0.0;
    weights
        .iter()
        .map(|weight| {
            let (from, to) = (below / whole, (below + weight) / whole);
            below += weight;
            if lucky < 0 {
                (1.0 - from).powi(draws) - (1.0 - to).powi(draws)
            } else {
                to.powi(draws) - from.powi(draws)
            }
        })
        .collect()
}

impl ChanceRoll {
    /// `outcomes`: `(key, words, weight)`, worst first when luck rolls it again.
    pub fn new(landed: impl ToString, lucky: i32, outcomes: Vec<(String, String, f64)>) -> ChanceRoll {
        let weights: Vec<f64> = outcomes.iter().map(|(_, _, weight)| *weight).collect();
        let odds = kept_chances(&weights, lucky);
        ChanceRoll {
            roll: None,
            landed: landed.to_string(),
            outcomes: outcomes
                .into_iter()
                .zip(odds)
                .map(|((key, label, _), odds)| ChanceOutcome {
                    key,
                    label,
                    odds: (odds * ROLL_EXPECTED_SCALE as f64).round() as i32,
                })
                .collect(),
        }
    }

    /// A roll at `chance` that lands or misses.
    pub fn of(hit: bool, chance: f64, lucky: i32, on: &str, off: &str) -> ChanceRoll {
        let chance = chance.clamp(0.0, 1.0);
        let landed = if hit { CHANCE_HIT_KEY } else { CHANCE_MISS_KEY };
        let outcomes = vec![
            (CHANCE_MISS_KEY.to_string(), off.to_string(), 1.0 - chance),
            (CHANCE_HIT_KEY.to_string(), on.to_string(), chance),
        ];
        ChanceRoll::new(landed, lucky, outcomes)
    }

    /// `of` for a flip no roll marker shows.
    pub fn coin(heads: bool, lucky: i32, on: &str, off: &str) -> ChanceRoll {
        ChanceRoll::of(heads, COIN_CHANCE, lucky, on, off)
    }

    /// A number drawn, `(number, weight)`, fewest first when the most is best.
    pub fn number(
        landed: i32,
        lucky: i32,
        weights: impl IntoIterator<Item = (i32, f64)>,
        words: impl Fn(i32) -> String,
    ) -> ChanceRoll {
        let outcomes = weights
            .into_iter()
            .map(|(number, weight)| (number.to_string(), words(number), weight))
            .collect();
        ChanceRoll::new(landed, lucky, outcomes)
    }

    /// `number`, each of `from` to `to` as likely.
    pub fn range(landed: i32, lucky: i32, from: i32, to: i32, words: impl Fn(i32) -> String) -> ChanceRoll {
        ChanceRoll::number(landed, lucky, (from..=to).map(|number| (number, 1.0)), words)
    }

    pub fn named(mut self, roll: &'static str) -> ChanceRoll {
        self.roll = Some(roll);
        self
    }
}

/// Tells the game record of `card`'s roll, landed or missed. A roll of one outcome, or of more than
/// `ROLL_SPLIT_MAX_SIDES`, is told to nothing (R8850002).
pub(crate) fn tell_chance(
    sink: &mut EngineSink<'_>,
    player: PlayerId,
    card: &CardInstance,
    rolled: ChanceRoll,
) {
    if sink.dry_running || !(2..=ROLL_SPLIT_MAX_SIDES as usize).contains(&rolled.outcomes.len()) {
        return;
    }
    let event = GameEvent::OutcomeRolled {
        player,
        instance_id: card.id.clone(),
        def_id: card.def_id.clone(),
        roll: rolled.roll.map(str::to_string),
        landed: rolled.landed,
        outcomes: rolled.outcomes,
    };
    crate::heroic::push_cue(sink, event);
}

/// `tell_chance` of the running card, from an effect that rolls as it applies.
pub(crate) fn tell_own_chance(ctx: &mut EffectContext<'_>, rolled: ChanceRoll) {
    if let Some(card) = ctx.live_self().cloned() {
        tell_chance(&mut ctx.sink, ctx.controller, &card, rolled);
    }
}

/// `tell_chance` of a roll a hook made, first in its list, so a paused list rebuilds alike (R113).
pub fn report_chance(rolled: ChanceRoll) -> Effect {
    Effect::new("reportChance", move |ctx| tell_own_chance(ctx, rolled.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(odds: Vec<f64>, expected: &[f64]) {
        assert_eq!(odds.len(), expected.len());
        for (at, wanted) in odds.iter().zip(expected) {
            assert!((at - wanted).abs() < 1e-9, "{odds:?}");
        }
    }

    #[test]
    fn r8856000_the_kept_draw_s_odds_follow_luck_both_ways() {
        near(kept_chances(&[7.0, 3.0], 0), &[0.7, 0.3]);
        near(kept_chances(&[7.0, 3.0], 1), &[0.49, 0.51]);
        near(kept_chances(&[7.0, 3.0], -1), &[0.91, 0.09]);
        near(
            kept_chances(&[1.0, 1.0, 1.0], 1),
            &[1.0 / 9.0, 3.0 / 9.0, 5.0 / 9.0],
        );
        near(kept_chances(&[0.0, 0.0], 0), &[0.0, 0.0]);
    }
}
