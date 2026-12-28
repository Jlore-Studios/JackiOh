//! Unit statuses an effect sets (docs/classic-sets.md B5 E35): Berserk, "may attack again", Frozen (§6.3
//! Freeze, R1174000), and Dormant's start (R3557002, over a scope R5681000) and end (§6.3 Awaken, R1839002).
//! Not text, so a Vanilla keeps Berserk (but loses Frozen, R1174000); R78's reset clears them. Classic+
//! #19.5's forced attacks are its card's (`forced_attack_own_hero`, `is_berserk` in `restrictions.rs`).

use serde::{Deserialize, Serialize};

use crate::config::BERSERK_MARK;
use crate::restrictions::can_go_berserk;
use crate::script::Effect;
use crate::state::{CardInstance, Exertion, GameState, Slumber, find_instance_mut};
use crate::wire::{CardType, GameEvent, TargetAim};

use super::targets::{BoardScope, TargetSpec, cards_in_scope_aimed, instance_of};

/// `goBerserk`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct GoBerserkArgs {
    pub target: TargetSpec,
}

/// B5 E35 (Classic+ #19.2): unless already Berserk, off the field or `neverBerserk`; R437's mark announces
/// it.
pub fn go_berserk(args: GoBerserkArgs) -> Effect {
    Effect::new("goBerserk", move |ctx| {
        let Some(unit) = instance_of(ctx, &args.target) else {
            return;
        };
        if !can_go_berserk(ctx.state, &unit) {
            return;
        }
        if let Some(live) = find_instance_mut(ctx.state, &unit.id) {
            live.berserk = Some(true);
        }
        ctx.events.push(GameEvent::Marked {
            instance_id: unit.id.clone(),
            mark: BERSERK_MARK.mark.to_string(),
            color: BERSERK_MARK.color.to_string(),
            added: true,
        });
    })
}

/// `mayAttackAgain`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct MayAttackAgainArgs {
    pub target: TargetSpec,
    /// R2521002 (Stinkyscape #94 Tmack Trav): the exertion alone, as every refresh since R2657004. Only ever
    /// `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep_sick: Option<bool>,
    /// R767000: sickness lifted, as before R2657004, for kept scripts (Classic+ #73.1's v0.5.9f). Only ever
    /// `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lift_sick: Option<bool>,
}

/// B5 E35 (Classic+ #73.1 Classic Golem): one attack given back (R9659000) and the switch (§4.1), granting no
/// barred attack.
/// R2657004: sickness lasts the entry turn, so Rush hits only a Unit (§6.1), never the hero (R2521002, Tmack
/// Trav).
pub fn may_attack_again(args: MayAttackAgainArgs) -> Effect {
    Effect::new("mayAttackAgain", move |ctx| {
        let Some(unit) = instance_of(ctx, &args.target) else {
            return;
        };
        // R1081000: a Unit standing in the backrow attacks too.
        if !crate::zones::in_units_row_or_standing(ctx.state, &unit) {
            return;
        }
        // "It may attack again": the fuzz monitor reads a card's own refresh off its kills (R1869002).
        #[cfg(feature = "testkit")]
        if !matches!(args.target, TargetSpec::SelfCard) {
            crate::testkit::seams::record_refresh(ctx, &unit.id);
        }
        let turn = ctx.state.turn;
        let allowance = crate::combat::attacks_per_turn(ctx.state, &unit);
        if let Some(live) = find_instance_mut(ctx.state, &unit.id) {
            // R767000: a game from before R9659000 got the whole turn's back.
            live.exertion = if crate::catalog::refreshes_every_attack() {
                Exertion {
                    attacked: false,
                    switched: false,
                    attacks: None,
                }
            } else {
                one_attack_back(&live.exertion, allowance)
            };
            // §4.1: sickness (`combat::is_sick`) outlasts a refresh (R2657004), save in kept scripts
            // (R767000).
            if args.lift_sick == Some(true)
                && args.keep_sick != Some(true)
                && live.summoned_turn == Some(turn)
            {
                live.summoned_turn = None;
            }
        }
    })
}

/// R9659000: `spent` with one attack given back, counted from no more than `allowance` (a lost Windfury's
/// second attack owes nothing), and the switch.
fn one_attack_back(spent: &Exertion, allowance: i32) -> Exertion {
    let made = crate::combat::attacks_made(spent).min(allowance);
    let left_spent = (made - 1).max(0);
    Exertion {
        attacked: left_spent > 0,
        switched: false,
        attacks: (left_spent > 1).then_some(left_spent),
    }
}

/// `freeze`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct FreezeArgs {
    pub target: TargetSpec,
    /// R1848000 (Stinkyscape #2 Absolute Zero): never thaws. Only ever `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forever: Option<bool>,
    /// R9131001 (VG #115 Scout Mine): reaches a backrow card that is no Unit too. Only ever `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backrow: Option<bool>,
}

/// R1174000: a Unit in a unit zone, standing in the backrow (R1081000) or carried (R446).
fn freezable(state: &crate::state::GameState, card: &crate::state::CardInstance) -> bool {
    crate::zones::in_units_row_or_standing(state, card) || crate::zones::is_carried(state, card)
}

/// §6.3 Freeze (R1174000): loses its next attack or switch. Spell immunity passes it (`instance_of`);
/// Immutable does not (not text). R1848000: `forever`.
pub fn freeze(args: FreezeArgs) -> Effect {
    Effect::new("freeze", move |ctx| {
        let Some(unit) = instance_of(ctx, &args.target) else {
            return;
        };
        let in_backrow = args.backrow == Some(true) && crate::freeze::acts_in_backrow(ctx.state, &unit);
        if !in_backrow && !freezable(ctx.state, &unit) {
            return;
        }
        let landed = if args.forever == Some(true) {
            crate::freeze::freeze_unit_forever(&mut ctx.sink, &unit.id)
        } else {
            crate::freeze::freeze_unit(&mut ctx.sink, &unit.id)
        };
        if landed {
            crate::freeze::note_subdued(&mut *ctx.sink.state, ctx.controller, &unit);
        }
    })
}

/// §6.3 Freeze over a scope (R1174000; M+ #24 Bob), a harmful walk (R940).
pub fn freeze_all(args: BoardScope) -> Effect {
    Effect::new("freezeAll", move |ctx| {
        for unit in cards_in_scope_aimed(ctx, &args, TargetAim::Harm) {
            if freezable(ctx.state, &unit) && crate::freeze::freeze_unit(&mut ctx.sink, &unit.id) {
                crate::freeze::note_subdued(&mut *ctx.sink.state, ctx.controller, &unit);
            }
        }
    })
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct FreezeAllForArgs {
    #[serde(flatten)]
    pub scope: BoardScope,
    /// R8341003: of each Unit's controller's turns.
    pub turns: i32,
}

/// R8341003: `freeze_all` for `turns` turns.
pub fn freeze_all_for(args: FreezeAllForArgs) -> Effect {
    Effect::new("freezeAllFor", move |ctx| {
        for unit in cards_in_scope_aimed(ctx, &args.scope, TargetAim::Harm) {
            if freezable(ctx.state, &unit)
                && crate::freeze::freeze_unit_for(&mut ctx.sink, &unit.id, args.turns)
            {
                crate::freeze::note_subdued(&mut *ctx.sink.state, ctx.controller, &unit);
            }
        }
    })
}

/// `awaken`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct AwakenArgs {
    pub target: TargetSpec,
}

/// §6.3 Awaken (R1839002): the one verb reaching a Dormant card, so it skips `instance_of` (R1839000); not
/// beneath a Stack pile (R1839003).
pub fn awaken(args: AwakenArgs) -> Effect {
    Effect::new("awaken", move |ctx| {
        let id = match &args.target {
            TargetSpec::SelfCard => ctx.live_self().map(|card| card.id.clone()),
            TargetSpec::Instance { instance_id } => Some(instance_id.clone()),
            TargetSpec::Chosen { index } => match ctx.targets.get(index.unwrap_or(0)) {
                Some(crate::wire::Selection::Instance { instance_id }) => Some(instance_id.clone()),
                _ => None,
            },
            TargetSpec::SelfHero | TargetSpec::EnemyHero => None,
        };
        if let Some(id) = id {
            crate::slumber::awaken_card(&mut ctx.sink, &id);
        }
    })
}

/// `dormantTarget`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct DormantTargetArgs {
    pub target: TargetSpec,
    /// "Dormant for N turns" (R1839001): awakens at its controller's Nth turn start.
    pub turns: i32,
}

/// R3557002 (Stinkyscape+ #51 Chains Bind Me): the Unit (unit zone, or standing in the backrow, R1081000)
/// turns Dormant now for `turns` of its controller's turns (R1839001), unreachable until it awakens
/// (R1839000). Passed by: already Dormant (`instance_of`, R1839000), beneath a pile (R1839003), a countdown
/// below 1 (R1839001), off the field (R129). R3039000's mark bars only a printed Dormant.
pub fn dormant_target(args: DormantTargetArgs) -> Effect {
    Effect::new("dormantTarget", move |ctx| {
        if args.turns <= 0 {
            return;
        }
        let Some(unit) = instance_of(ctx, &args.target) else {
            return;
        };
        if !crate::zones::in_units_row_or_standing(ctx.state, &unit) || !may_fall_dormant(ctx.state, &unit) {
            return;
        }
        fall_dormant(ctx.state, &unit.id, args.turns);
    })
}

/// R1839000, R1839003.
fn may_fall_dormant(state: &GameState, card: &CardInstance) -> bool {
    !crate::zones::is_buried(state, card) && !crate::slumber::is_slumbering(card)
}

/// R1839001.
fn fall_dormant(state: &mut GameState, id: &str, turns: i32) {
    if let Some(live) = find_instance_mut(state, id) {
        live.slumber = Some(Slumber { turns: Some(turns) });
    }
}

/// `dormantAll`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct DormantAllArgs {
    #[serde(flatten)]
    pub scope: BoardScope,
    pub turns: i32,
}

/// R5681000: a non-Unit neither set (R783004) nor an armed Trap, revealed or not (R638).
fn face_up_non_unit(state: &GameState, card: &CardInstance) -> bool {
    let card_type = crate::faces::card_type_of(state, card);
    card_type != CardType::Unit
        && card.set_as.is_none()
        && (!crate::catalog::TRAP_TYPES.contains(&card_type) || card.face_up == Some(true))
}

/// R5681000: `dormant_target` (R3557002) for every Unit in scope and every face-up non-Unit permanent
/// (R3556000), a harmful walk (R940).
pub fn dormant_all(args: DormantAllArgs) -> Effect {
    Effect::new("dormantAll", move |ctx| {
        if args.turns <= 0 {
            return;
        }
        for card in cards_in_scope_aimed(ctx, &args.scope, TargetAim::Harm) {
            let sleeps = crate::zones::in_units_row_or_standing(ctx.state, &card)
                || (!crate::zones::is_carried(ctx.state, &card) && face_up_non_unit(ctx.state, &card));
            if sleeps && may_fall_dormant(ctx.state, &card) {
                fall_dormant(ctx.state, &card.id, args.turns);
            }
        }
    })
}
