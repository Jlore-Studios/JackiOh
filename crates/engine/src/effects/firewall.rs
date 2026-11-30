//! Firewall doctrine verbs and their board facts (IA #148, #152, #157, #168; R4591000–R4591004): a set Attack
//! this turn, a timed "can't attack or be attacked", an attacker cap, damage-immune Units. Each verb is an
//! effect (CLAUDE.md rule 5) with its read helper beside it, the one definition every layer reads.

use serde::{Deserialize, Serialize};

use crate::effects::targets::{PlayerSpec, TargetSpec, instance_of, player_of};
use crate::modifiers::add_modifier;
use crate::script::{Effect, EffectContext};
use crate::state::{
    CardInstance, ContainedUntil, EngineError, GameState, ModifierKind, TurnAttack, find_instance_mut,
};
use crate::wire::PlayerId;
use crate::wire::opponent_of;
use crate::zones::{StandingAt, acting_on, active_units_of};

/// `setAttackThisTurn`'s argument (R4591000).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SetAttackThisTurnArgs {
    pub target: TargetSpec,
    pub attack: i32,
}

/// R4591000 (IA #148): `target`'s Unit has `attack` Attack this turn, read after every Attack layer
/// (`layers::compute_layers_on`) so it beats buffs and aura sets; Health untouched. Skips the Immune to
/// Spells (`instance_of`), and since R5113000 the Immutable: it changes stats, not status.
pub fn set_attack_this_turn(args: SetAttackThisTurnArgs) -> Effect {
    Effect::new("setAttackThisTurn", move |ctx| {
        set_attack_this_turn_on(ctx, &args.target, args.attack);
    })
}

/// `set_attack_this_turn`'s body.
fn set_attack_this_turn_on(ctx: &mut EffectContext<'_>, target: &TargetSpec, attack: i32) {
    let Some(unit) = instance_of(ctx, target) else {
        return;
    };
    if (!crate::zones::in_units_row_or_standing(ctx.state, &unit)
        && !crate::zones::is_carried(ctx.state, &unit))
        || crate::restrictions::immutable_keeps_off(ctx, &unit)
    {
        return;
    }
    let turn = ctx.state.turn;
    if let Some(live) = find_instance_mut(ctx.state, &unit.id) {
        live.attack_this_turn = Some(TurnAttack { turn, attack });
    }
}

/// R4591000: the set Attack, `Some` only during the set's turn, so it leaves with the turn and with the Unit
/// (R78).
pub fn attack_set_this_turn(state: &GameState, unit: &CardInstance) -> Option<i32> {
    unit.attack_this_turn
        .filter(|set| set.turn == state.turn)
        .map(|set| set.attack)
}

/// `containUntilNextTurn`'s argument (R4591001).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ContainArgs {
    pub target: TargetSpec,
}

/// R4591001 (IA #157): `target`'s Unit can't attack or be attacked until its caster's next turn
/// (`is_contained`), declared or forced (E35). Immune to Spells skips it (`instance_of`); Immutable does not:
/// status is not text.
pub fn contain_until_next_turn(args: ContainArgs) -> Effect {
    Effect::new("containUntilNextTurn", move |ctx| {
        let Some(unit) = instance_of(ctx, &args.target) else {
            return;
        };
        if !crate::zones::in_units_row_or_standing(ctx.state, &unit)
            && !crate::zones::is_carried(ctx.state, &unit)
        {
            return;
        }
        // The caster's next turn is one turn on from another's, two from their own, stamped as a freeze's
        // thaw (R49).
        let cleanups = if ctx.state.active == ctx.controller { 2 } else { 1 };
        let until_turn = ctx.state.turn + cleanups;
        if let Some(live) = find_instance_mut(ctx.state, &unit.id) {
            live.contained = Some(ContainedUntil { until_turn });
        }
    })
}

/// R4591001: whether `unit` is Contained: stamped, its caster's next turn not yet begun.
pub fn is_contained(state: &GameState, unit: &CardInstance) -> bool {
    unit.contained.is_some_and(|held| state.turn < held.until_turn)
}

/// `makeUnitsImmune`'s argument (R4591004).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct MakeUnitsImmuneArgs {
    /// Whose Units, relative to the controller. Default "self".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
}

/// R4591004 (IA #168): this player's Units are damage-immune until their next turn, by R757's Armor Up
/// expiry: made on their turn, through the opponent's next; on the opponent's, to its cleanup.
pub fn make_units_immune(args: MakeUnitsImmuneArgs) -> Effect {
    Effect::new("makeUnitsImmune", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let expiry = super::player_mods::armor_up_expiry(ctx.state, player);
        add_modifier(ctx, player, expiry, ModifierKind::UnitsImmune);
    })
}

/// R4591004: whether `unit` takes no damage: on the field under its controller's `UnitsImmune`, later summons
/// included.
pub fn units_immune_now(state: &GameState, unit: &CardInstance) -> bool {
    crate::zones::acts_on_field(state, unit)
        && state.players[unit.controller].mods.iter().any(|modifier| {
            matches!(modifier.kind, ModifierKind::UnitsImmune)
                && crate::mana::modifier_is_live(state, modifier)
        })
}

/// R4591002 (IA #152): the fewest Units `player`'s opponent may attack with this turn, the least
/// `opponent_attack_limit` acting on that side, or `None`. Face-down texts sleep (R1487000); Dormant ones are
/// off (R1839000).
pub fn attack_limit_against(state: &GameState, player: PlayerId) -> Option<i32> {
    let enemy = opponent_of(player);
    acting_on(state, enemy, StandingAt::AmongUnits)
        .into_iter()
        .filter(|card| !crate::preview::lasting_text_off(state, card))
        .filter_map(|card| crate::scripts::flags_of(state, card).opponent_attack_limit)
        .min()
}

/// R4591002: who attacked this turn under a limit: the log's `attackers` (kept after they leave) plus
/// `player`'s Units whose exertion says so, deduplicated.
pub fn attackers_this_turn(state: &GameState, player: PlayerId) -> Vec<String> {
    let mut attackers: Vec<String> = state.players[player]
        .turn_log
        .attackers
        .clone()
        .unwrap_or_default();
    for unit in active_units_of(state, player) {
        if unit.exertion.attacked && !attackers.contains(&unit.id) {
            attackers.push(unit.id.clone());
        }
    }
    attackers
}

/// R4591002: the attack limit's refusal, shared by `legal_actions`, the reducer and the view.
pub const ATTACK_LIMIT_REFUSAL: &str = "no more of your Units may attack this turn";

/// R4591002: whether `attacker` may still attack under its side's limit (`Ok` early with none). Only declared
/// attacks are refused; a counted Unit may attack again (Windfury).
pub fn attack_limit_refusal(state: &GameState, attacker: &CardInstance) -> Result<(), EngineError> {
    let Some(limit) = attack_limit_against(state, attacker.controller) else {
        return Ok(());
    };
    let attackers = attackers_this_turn(state, attacker.controller);
    if attackers.contains(&attacker.id) {
        return Ok(());
    }
    if attackers.len() as i32 >= limit {
        return Err(EngineError::new(ATTACK_LIMIT_REFUSAL));
    }
    Ok(())
}

/// R4591002: count `attacker` toward its side's limit, only while one acts, so a limitless game never writes
/// the log (D14).
pub fn note_limited_attacker(state: &mut GameState, attacker: &CardInstance) {
    if attack_limit_against(state, attacker.controller).is_none() {
        return;
    }
    let log = &mut state.players[attacker.controller].turn_log;
    let attackers = log.attackers.get_or_insert_with(Vec::new);
    if !attackers.contains(&attacker.id) {
        attackers.push(attacker.id.clone());
    }
}
