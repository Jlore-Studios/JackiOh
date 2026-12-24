//! R4592000 (IA, Scraper): copies of cards a player played face-up this game, to the controller's hand.

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::effects::cast::{CastHow, CopiedCard, cast_copy};
use crate::effects::stamp::copied_x;
use crate::effects::targets::{PlayerSpec, player_of};
use crate::prelude::json_as;
use crate::recursion_log::{FaceUpPlay, last_plays, plays_last_turn};
use crate::script::Effect;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct AddPlayCopiesArgs {
    pub of: PlayerSpec,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_turn: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copies: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_mod: Option<i32>,
}

pub fn add_play_copies(args: AddPlayCopiesArgs) -> Effect {
    Effect::new("addPlayCopies", move |ctx| {
        let whose = player_of(ctx, args.of);
        let picked: Vec<FaceUpPlay> = if args.last_turn == Some(true) {
            let plays = plays_last_turn(ctx.sink.state, whose);
            if plays.is_empty() {
                Vec::new()
            } else if plays.len() == 1 {
                plays
            } else {
                match ctx.rng.pick(&plays).cloned() {
                    Some(play) => vec![play],
                    None => Vec::new(),
                }
            }
        } else {
            let count = args.last.unwrap_or(1).max(0) as usize;
            last_plays(ctx.sink.state, whose, count)
        };

        let copies = args.copies.unwrap_or(1).max(0);
        for pick in &picked {
            for _ in 0..copies {
                let mut payload = json!({
                    "defId": pick.def_id,
                    "radiant": pick.radiant,
                });
                if let Some(cost_mod) = args.cost_mod {
                    payload["costMod"] = json!(cost_mod);
                }
                if pick.chinese == Some(true) {
                    payload["chinese"] = json!(true);
                }
                if let Some(numbers) = &pick.stamped {
                    payload["copiedStamp"] = json!(numbers);
                }
                let effect = crate::effects::add_to_hand::add_to_hand(json_as(payload));
                (effect.apply)(ctx);
            }
        }
    })
}

/// R5865309 (VG #81.4 Mimicked The Hollow): what a copy of the last Spell or Unit `player` played costs, its
/// printed cost (X as its stamped cost, R8973000, else 0; an Embiggen card its normal price) less `discount`,
/// never below 0; `None` with none.
pub fn last_played_copy_price(
    state: &crate::state::GameState,
    player: crate::wire::PlayerId,
    discount: i32,
) -> Option<i32> {
    let play = crate::recursion_log::last_spell_or_unit_played(state, player)?;
    let printed = match crate::catalog::def_of(Some(state), &play.def_id).cost {
        crate::wire::CardCost::Fixed(cost) => cost,
        crate::wire::CardCost::X => copied_x(state, &play.def_id, play.stamped.as_ref()).unwrap_or(0),
        crate::wire::CardCost::Embiggen { base, .. } => base,
    };
    Some((printed - discount).max(0))
}

/// `castLastPlayed`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct CastLastPlayedArgs {
    /// Taken off the copy's printed cost (#81.4's 2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub discount: Option<i32>,
    /// The copy costs nothing (#81.4 Radiant).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub free: Option<bool>,
}

/// R5865309: "Play a copy of the last Spell or Unit you played (for (2) less)": the controller pays the price
/// (`last_played_copy_price`) and casts a new copy on that play's face, choosing as a play would (R70); with no
/// such play, or mana short of the price, nothing happens.
pub fn cast_last_played(args: CastLastPlayedArgs) -> Effect {
    Effect::new("castLastPlayed", move |ctx| {
        let player = ctx.controller;
        let Some(play) = crate::recursion_log::last_spell_or_unit_played(ctx.sink.state, player) else {
            return;
        };
        let price = if args.free == Some(true) {
            0
        } else {
            last_played_copy_price(ctx.sink.state, player, args.discount.unwrap_or(0)).unwrap_or(0)
        };
        if !crate::credit::can_pay(ctx.sink.state, player, price) {
            return;
        }
        crate::credit::pay_mana(ctx.sink.state, player, price);
        let copy = CopiedCard::of_play(&play);
        let cast = cast_copy(CastHow::default(), move |_| Some(copy.clone()));
        (cast.apply)(ctx);
    })
}
