//! The cheapest or highest-Attack Unit of a side (SPEC §6.3, R4588001; Infinite Assault #86, #94). A tie is
//! picked here by match rng, since a hook may not move `rngCursor` (state).

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::resolve::lazy_part;
use crate::script::{Effect, EffectPart};
use crate::state::{CardInstance, GameState};
use crate::wire::PlayerId;
use crate::zones::active_units_of;

use super::each::ForEachCardEach;
use super::targets::{PlayerSpec, player_of};

/// `forExtremeUnit`'s pick: cheapest or highest Attack.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum UnitExtreme {
    Cheapest,
    HighestAttack,
    /// R10742014: no extreme: every Unit ties, so one is picked at random.
    Any,
}

/// R4588001: the tied best Units on `player`'s side (R13), by current cost (R396) or shown Attack.
pub fn extreme_units_of(state: &GameState, player: PlayerId, extreme: UnitExtreme) -> Vec<CardInstance> {
    let scored: Vec<(i32, CardInstance)> = active_units_of(state, player)
        .into_iter()
        .map(|unit| {
            let score = match extreme {
                UnitExtreme::Cheapest => -crate::mana::cost_now(state, unit),
                UnitExtreme::HighestAttack => crate::layers::unit_view(state, unit).attack,
                UnitExtreme::Any => 0,
            };
            (score, unit.clone())
        })
        .collect();
    let Some(best) = scored.iter().map(|(score, _)| *score).max() else {
        return Vec::new();
    };
    scored
        .into_iter()
        .filter(|(score, _)| *score == best)
        .map(|(_, unit)| unit)
        .collect()
}

/// `forExtremeUnit`'s argument.
#[derive(Clone)]
pub struct ForExtremeUnitArgs {
    pub extreme: UnitExtreme,
    pub player: Option<PlayerSpec>,
    pub each: ForEachCardEach,
}

/// R4588001: `each(id)` for that Unit, read once (`resolve::lazy_part`), a tie picked by rng and memoed so a
/// pause resumes over it (R113).
pub fn for_extreme_unit(args: ForExtremeUnitArgs) -> Effect {
    lazy_part("forExtremeUnit", move |ctx, memo| {
        let picked: Option<String> = match memo {
            Some(Value::String(id)) => Some(id.clone()),
            Some(_) => None,
            None => {
                let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
                let tied = extreme_units_of(ctx.state, player, args.extreme);
                if tied.len() == 1 {
                    tied.first().map(|unit| unit.id.clone())
                } else if tied.is_empty() {
                    None
                } else {
                    ctx.rng.pick(&tied).map(|unit| unit.id.clone())
                }
            }
        };
        EffectPart {
            effects: picked.iter().map(|id| (args.each)(id)).collect(),
            memo: Some(json!(picked)),
        }
    })
}
