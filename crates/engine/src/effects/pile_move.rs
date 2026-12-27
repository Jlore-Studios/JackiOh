//! R9663035 (VG+ Smoke): "Move this to the bottom of its Stack, or back to the top". The way back is held by the
//! card then on top (`raise_from_pile_decl`); both ways spend the moved card's uses.

use serde::{Deserialize, Serialize};

use crate::script::{ActivationDecl, ActivationUses, ConditionContext, Effect, Hook, hook};
use crate::state::{CardInstance, GameState, find_instance};
use crate::subsystems::activate::{abilities_of, ability_uses_this_turn, mark_use, uses_allowed_now};
use crate::zones::{beneath_at, card_at, carried_at, move_in_pile, slot_of};

pub const PILE_MOVE_ABILITY: &str = "pileMove";
pub const RAISE_FROM_PILE_ABILITY: &str = "raiseFromPile";

const PILE_MOVE_LABEL: &str = "Move this to the bottom of its Stack";
const RAISE_LABEL: &str = "Bring the Smoke under this back to the top";

fn tops_a_pile(state: &GameState, card: &CardInstance) -> bool {
    slot_of(state, card).is_some_and(|slot| {
        card_at(state, slot).is_some_and(|top| top.id == card.id)
            && carried_at(state, slot).is_none()
            && !beneath_at(state, slot).is_empty()
    })
}

pub fn pile_move_decl(uses: i32) -> ActivationDecl {
    ActivationDecl {
        id: PILE_MOVE_ABILITY.to_string(),
        label: PILE_MOVE_LABEL.to_string(),
        uses: ActivationUses::Count(uses),
        cost: None,
        targets: Vec::new(),
        modes: Vec::new(),
        can_activate: Some(crate::script::condition_hook(|ctx: ConditionContext<'_>| {
            tops_a_pile(ctx.state, ctx.self_)
        })),
        has: None,
        run: hook(|ctx| {
            let Some(id) = ctx.self_.as_ref().map(|card| card.id.clone()) else {
                return Vec::new();
            };
            vec![move_within_pile(MoveWithinPileArgs {
                instance_id: id,
                to_top: false,
            })]
        }),
    }
}

/// From the top down, each with whether it may move now.
fn movers_under(state: &GameState, card: &CardInstance) -> Vec<(String, bool)> {
    if !tops_a_pile(state, card) {
        return Vec::new();
    }
    let Some(slot) = slot_of(state, card) else {
        return Vec::new();
    };
    beneath_at(state, slot)
        .iter()
        .filter_map(|under| {
            let decl = abilities_of(state, under)
                .into_iter()
                .find(|decl| decl.id == PILE_MOVE_ABILITY)?;
            let left = ability_uses_this_turn(state, under, &decl.id) < uses_allowed_now(state, under, &decl);
            Some((under.id.clone(), left))
        })
        .collect()
}

fn raised_by(state: &GameState, card: &CardInstance) -> Option<String> {
    movers_under(state, card)
        .into_iter()
        .find(|(_, left)| *left)
        .map(|(id, _)| id)
}

pub fn raise_from_pile_decl(state: &GameState, card: &CardInstance) -> Option<ActivationDecl> {
    if movers_under(state, card).is_empty() {
        return None;
    }
    Some(ActivationDecl {
        id: RAISE_FROM_PILE_ABILITY.to_string(),
        label: RAISE_LABEL.to_string(),
        // Bounded by the uses of the card it raises.
        uses: ActivationUses::Unlimited,
        cost: None,
        targets: Vec::new(),
        modes: Vec::new(),
        can_activate: Some(crate::script::condition_hook(|ctx: ConditionContext<'_>| {
            raised_by(ctx.state, ctx.self_).is_some()
        })),
        has: None,
        run: raise_from_pile_step(),
    })
}

/// The engine's step for its hook (`work::script_step_for`).
pub fn raise_from_pile_step() -> Hook {
    hook(|ctx| {
        let above = ctx
            .self_
            .as_ref()
            .and_then(|card| find_instance(ctx.state, &card.id));
        let Some(id) = above.and_then(|above| raised_by(ctx.state, above)) else {
            return Vec::new();
        };
        vec![move_within_pile(MoveWithinPileArgs {
            instance_id: id,
            to_top: true,
        })]
    })
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct MoveWithinPileArgs {
    pub instance_id: String,
    /// To the top, a use of the card's own Activate; else to the bottom.
    pub to_top: bool,
}

/// It never leaves the field, so no arrival or exit is met.
pub fn move_within_pile(args: MoveWithinPileArgs) -> Effect {
    Effect::new("moveWithinPile", move |ctx| {
        if move_in_pile(ctx.state, &args.instance_id, args.to_top) && args.to_top {
            mark_use(ctx.state, &args.instance_id, PILE_MOVE_ABILITY);
        }
    })
}
