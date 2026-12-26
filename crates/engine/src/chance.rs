//! R8856000: a script's own roll of named outcomes, told to the game record alone.

use crate::config::{PERCENT, ROLL_EXPECTED_SCALE, ROLL_SPLIT_MAX_SIDES};
use crate::script::{Effect, EffectContext, EngineSink};
use crate::state::CardInstance;
use crate::unlucky::note_failed_roll;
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

    /// `number` of a count that starts at the least and flips a coin for each one more up to the most.
    pub fn flips(landed: i32, lucky: i32, ends: (i32, i32), words: impl Fn(i32) -> String) -> ChanceRoll {
        let (from, to) = (ends.0.min(ends.1), ends.0.max(ends.1));
        let mut weights = vec![1.0];
        for _ in from..to {
            let mut next = vec![0.0; weights.len() + 1];
            for (heads, weight) in weights.iter().enumerate() {
                next[heads] += weight;
                next[heads + 1] += weight;
            }
            weights = next;
        }
        ChanceRoll::number(landed, lucky, (from..=to).zip(weights), words)
    }

    /// A percentage `roll` against `parts` in turn, `rest` past them all.
    pub fn percents<const N: usize>(roll: i32, parts: [(&str, i32); N], rest: &str) -> ChanceRoll {
        let mut landed = None;
        let mut past = 0;
        let mut outcomes = Vec::new();
        for (words, percent) in parts {
            past += percent;
            if landed.is_none() && roll < past {
                landed = Some(words);
            }
            outcomes.push((words.to_string(), words.to_string(), f64::from(percent.max(0))));
        }
        let left = f64::from((PERCENT - past).max(0));
        outcomes.push((rest.to_string(), rest.to_string(), left));
        ChanceRoll::new(landed.unwrap_or(rest), 0, outcomes)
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

/// `effects` after the report of the roll that chose them, if one was made.
pub fn report_then(rolled: impl Into<Option<ChanceRoll>>, effects: Vec<Effect>) -> Vec<Effect> {
    rolled
        .into()
        .map(report_chance)
        .into_iter()
        .chain(effects)
        .collect()
}

/// `report_then` of an `of` roll: `effects` if it hit, a failed roll (R8907000) if not.
pub fn report_hit(rolled: ChanceRoll, effects: Vec<Effect>) -> Vec<Effect> {
    let hit = rolled.landed == CHANCE_HIT_KEY;
    report_then(rolled, if hit { effects } else { vec![note_failed_roll()] })
}

/// A flip between two counts, luck keeping the higher: the count, and the roll to report.
pub fn flip_counts(ctx: &mut EffectContext<'_>, lucky: i32, sides: [(i32, &str); 2]) -> (i32, ChanceRoll) {
    let count = |heads: bool| sides[usize::from(!heads)].0;
    let better = |a, b| if count(b) > count(a) { b } else { a };
    let heads = ctx.rng.lucky(lucky, |rng| rng.coin(), better);
    let mut outcomes = [true, false].map(|side| (side, sides[usize::from(!side)].1));
    outcomes.sort_by_key(|(side, _)| count(*side));
    let outcomes = outcomes.map(|(side, words)| (side.to_string(), words.to_string(), 1.0));
    (count(heads), ChanceRoll::new(heads, lucky, outcomes.to_vec()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shares(rolled: &ChanceRoll) -> Vec<f64> {
        let odds = rolled.outcomes.iter().map(|outcome| outcome.odds);
        odds.map(|odds| f64::from(odds) / ROLL_EXPECTED_SCALE as f64)
            .collect()
    }

    fn near(odds: Vec<f64>, expected: &[f64]) {
        assert_eq!(odds.len(), expected.len());
        for (at, wanted) in odds.iter().zip(expected) {
            assert!((at - wanted).abs() < 1e-9, "{odds:?}");
        }
    }

    #[test]
    fn r8856000_a_percentage_roll_lands_on_the_part_it_falls_in() {
        for (roll, landed) in [(0, "A"), (9, "A"), (10, "B"), (29, "B"), (30, "C"), (99, "C")] {
            let rolled = ChanceRoll::percents(roll, [("A", 10), ("B", 20)], "C");
            assert_eq!(rolled.landed, landed, "{roll}");
            near(shares(&rolled), &[0.1, 0.2, 0.7]);
        }
    }

    #[test]
    fn r8856000_a_count_of_flips_is_binomial_whichever_end_is_first() {
        for ends in [(1, 3), (3, 1)] {
            let rolled = ChanceRoll::flips(2, 0, ends, |count| count.to_string());
            near(shares(&rolled), &[0.25, 0.5, 0.25]);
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
