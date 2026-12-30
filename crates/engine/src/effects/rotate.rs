//! Rotate as a verb (SPEC §6.3, §3.1, §3.2; R14, R88, R831000; §8.3 #52).
//!
//! A wrapper of `subsystems/rotation.rs`, which holds the topology (R13, R12, R14, R88, R4, R11,
//! R831000; #52's radiant face), since `rotate_rings` mutates the board, which a script may not
//! (CLAUDE.md rule 5).
//! §3.1 reads left and right from the rotating player's seat.

use serde::{Deserialize, Serialize};

use crate::script::{ActivationDecl, ActivationUses, Effect};
use crate::state::{CardInstance, GameState};
use crate::subsystems::rotation::{RotationArgs, rotate_rings};
use crate::wire::{GameEvent, RotationDirection, Row};

use super::targets::{PlayerSpec, player_of};

/// `rotate`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct RotateArgs {
    pub direction: RotationDirection,
    /// Whose seat left and right are read from (§3.1); default the controller.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub perspective: Option<PlayerSpec>,
    /// #52's radiant bounce; default the running face (§5.2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
}

/// §6.3 Rotate: every field card steps around its ring in the declared direction (R81: a play choice). An
/// empty board still emits `rotated` (§10.10).
pub fn rotate(args: RotateArgs) -> Effect {
    Effect::new("rotate", move |ctx| {
        let rotation = RotationArgs {
            direction: args.direction,
            perspective: player_of(ctx, args.perspective.unwrap_or(PlayerSpec::SelfSide)),
            radiant: Some(args.radiant.unwrap_or(ctx.radiant)),
        };
        let _ = rotate_rings(ctx, &rotation);
    })
}

/// R5865992: the memory key marking a card Iron Mandate gave "Activate: Rotate this pile and gain Charge".
pub const PILE_ROTOR_KEY: &str = "pileRotor";
/// R5865992: that Activate's id.
pub const ROTATE_PILE_ABILITY: &str = "rotatePile";
pub const ROTOR_BARS_HERO_KEY: &str = "pileRotorBarsHero";
pub const NO_HERO_ATTACK_TURN_KEY: &str = "noHeroAttackTurn";

/// `stackOnto`'s argument: the friendly Unit whose pile the running card tops.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct StackOntoArgs {
    pub target: super::targets::TargetSpec,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bars_hero: Option<bool>,
}

/// R5865991 (VG #69 Iron Mandate): the running Unit, alone in its unit zone, tops a friendly top Unit's pile
/// in another, moving as a pile moves (no arrival, R638); every card of the pile is then marked a rotor
/// (R5865992). A GIGA, wide, carried or Dormant Unit on either side stays.
pub fn stack_onto(args: StackOntoArgs) -> Effect {
    Effect::new("stackOnto", move |ctx| {
        let base = super::targets::instance_of(ctx, &args.target);
        let Some(to) = top_pile(ctx, base, None) else {
            return;
        };
        if let Some(pile) = crate::zones::pile_at_mut(ctx.state, to) {
            for card in pile.iter_mut() {
                card.memory
                    .insert(PILE_ROTOR_KEY.to_string(), serde_json::Value::Bool(true));
                if args.bars_hero == Some(true) {
                    card.memory
                        .insert(ROTOR_BARS_HERO_KEY.to_string(), serde_json::Value::Bool(true));
                }
            }
        }
    })
}

/// The running Unit, alone in its unit zone, moves onto `base`'s pile: on top, or at `side` of the Units
/// acting there (R10343022). Where it went, or `None` when it stays.
fn top_pile(
    ctx: &mut crate::script::EffectContext<'_>,
    base: Option<CardInstance>,
    side: Option<crate::zones::PairSide>,
) -> Option<crate::zones::ZoneSlot> {
    use crate::zones::{
        PlaceOnFieldOptions, RemoveFromFieldOptions, card_at, place_in_pair, place_standing_on_field,
        remove_from_field, slot_of, zone_contents,
    };
    let (this, base) = (ctx.live_self().cloned()?, base?);
    let (from, to) = (slot_of(ctx.state, &this)?, slot_of(ctx.state, &base)?);
    let fixed = |card: &CardInstance| {
        crate::giga::size_of(card) != crate::giga::Size::One
            || crate::zones::is_carried(ctx.state, card)
            || crate::slumber::is_slumbering(card)
    };
    let stays = from == to
        || from.row != Row::Units
        || to.row != Row::Units
        || base.controller != this.controller
        || zone_contents(ctx.state, from).len() != 1
        || card_at(ctx.state, to).is_none_or(|top| top.id != base.id)
        || fixed(&this)
        || fixed(&base);
    if stays {
        return None;
    }
    remove_from_field(
        ctx.state,
        &this,
        RemoveFromFieldOptions {
            with_pile: Some(true),
        },
    );
    let options = PlaceOnFieldOptions { stack: Some(true) };
    let landed = match side {
        Some(side) => place_in_pair(ctx.state, &mut this.clone(), to, side),
        None => place_standing_on_field(ctx.state, &mut this.clone(), to, options),
    };
    if !landed {
        place_standing_on_field(
            ctx.state,
            &mut this.clone(),
            from,
            PlaceOnFieldOptions { stack: None },
        );
        return None;
    }
    ctx.events.push(GameEvent::UnitMoved {
        instance_id: this.id.clone(),
        player: from.player,
        row: from.row,
        from_lane: from.lane,
        to_lane: to.lane,
    });
    Some(to)
}

/// `twoManWith`'s argument: the friendly Unit the running Unit pairs with, and the side it stands at.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct TwoManWithArgs {
    pub target: super::targets::TargetSpec,
    pub side: crate::zones::PairSide,
}

/// R10343022: the verb Two-Man: the running Unit moves to the friendly Unit's zone, no arrival (R638), and
/// stands at `side` of it. The Units `stack_onto` leaves where they are stay here too.
pub fn two_man_with(args: TwoManWithArgs) -> Effect {
    Effect::new("twoManWith", move |ctx| {
        let base = super::targets::instance_of(ctx, &args.target);
        let _ = top_pile(ctx, base, Some(args.side));
    })
}

/// R5865992: the running card's pile turns once, its top to the bottom; `rotatePileDecl` adds the Charge.
pub fn rotate_pile() -> Effect {
    Effect::new("rotatePile", move |ctx| {
        let id = ctx.self_.as_ref().map(|card| card.id.clone()).unwrap_or_default();
        let Some(this) = crate::state::find_instance(ctx.state, &id).cloned() else {
            return;
        };
        let Some(slot) = crate::zones::slot_of(ctx.state, &this) else {
            return;
        };
        if slot.row != Row::Units {
            return;
        }
        if let Some(pile) = crate::zones::pile_at_mut(ctx.state, slot)
            && pile.len() > 1
            && pile[0].id == this.id
        {
            pile.rotate_left(1);
            // R5865938: the card it uncovers is sick (R1829000).
            let top = pile[0].id.clone();
            crate::zones::stamp_uncovered(ctx.state, &top);
        }
    })
}

/// R5865992: a rotor on top of a pile of two or more has "Activate: Rotate this pile and gain Charge", once a
/// turn: the next card tops the pile with Charge.
pub fn rotate_pile_decl(state: &GameState, card: &CardInstance) -> Option<ActivationDecl> {
    if !card.memory.contains_key(PILE_ROTOR_KEY) {
        return None;
    }
    let slot = crate::zones::slot_of(state, card)?;
    if slot.row != Row::Units || crate::zones::zone_contents(state, slot).len() < 2 {
        return None;
    }
    Some(ActivationDecl {
        id: ROTATE_PILE_ABILITY.to_string(),
        label: "Rotate this pile and gain Charge".to_string(),
        uses: ActivationUses::Count(1),
        cost: None,
        targets: Vec::new(),
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: rotate_pile_step(),
    })
}

/// R5865992: the rotor Activate's list, the engine's step for its hook (`work::script_step_for`).
pub fn rotate_pile_step() -> crate::script::Hook {
    crate::script::hook(|ctx| {
        let id = ctx.self_.as_ref().map(|card| card.id.clone()).unwrap_or_default();
        let Some(this) = crate::state::find_instance(ctx.state, &id) else {
            return Vec::new();
        };
        let next = crate::zones::slot_of(ctx.state, this)
            .map(|slot| crate::zones::zone_contents(ctx.state, slot))
            .and_then(|pile| pile.get(1).map(|card| card.id.clone()));
        let bars_hero = this.memory.contains_key(ROTOR_BARS_HERO_KEY);
        let mut effects = vec![rotate_pile()];
        if let Some(next) = next {
            effects.push(super::buff::grant_keyword(super::buff::GrantKeywordArgs {
                target: serde_json::from_value(serde_json::json!({ "of": "instance", "instanceId": next }))
                    .expect("an instance target"),
                keyword: crate::wire::Keyword::Charge,
            }));
            if bars_hero {
                effects.push(bar_hero_this_turn(next));
            }
        }
        effects
    })
}

fn bar_hero_this_turn(id: String) -> Effect {
    Effect::new("barHeroThisTurn", move |ctx| {
        let turn = ctx.state.turn;
        if let Some(live) = crate::state::find_instance_mut(ctx.state, &id) {
            live.memory
                .insert(NO_HERO_ATTACK_TURN_KEY.to_string(), serde_json::Value::from(turn));
        }
    })
}
