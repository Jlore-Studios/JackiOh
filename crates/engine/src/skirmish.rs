//! A skirmish: Battlegrounds' automatic combat between two boards, run a step at a time by a host
//! (`jackioh_run::battlegrounds::combat` picks who attacks whom) through the game's own combat, traps, triggers
//! and state check. `GameState.skirmish` marks one; without it a game plays and hashes as before.
//!
//! What the mark changes: no hero can die and nothing ends the game (`state::hero_floor_of`,
//! `win_conditions::win_check`, `game_over::end_game`), nothing draws or fatigues (`draw::draw_blocked`), a Unit
//! that enters mid-combat is not summoning sick (`combat::is_sick`), Flying, Evasive and "Can't be attacked" mean
//! attacked last (`restrictions::nothing_in_reach`, R9249022), and every prompt, either seat's, is answered from
//! the match rng as an off-turn one is (R5710000). The whole combat is one turn, numbered
//! `SKIRMISH_TURN`, so "this turn" lasts it and "once per turn" is once in it; its cleanup and end of turn
//! never run.

use serde::{Deserialize, Serialize};

use crate::catalog::PoolHold;
use crate::combat::{AttackTarget, attack_target_of, attack_targets, declare_attack};
use crate::config::{SKIRMISH_HISTORY, SKIRMISH_TURN};
use crate::loop_cap;
use crate::position::{GamePosition, build_position};
use crate::rng::Rng;
use crate::script::EngineSink;
use crate::state::{
    AppliedAction, CardInstance, EngineError, Exertion, GameState, find_instance, find_instance_mut,
};
use crate::triggers::{SettleOptions, settle};
use crate::wire::{ActionType, GameEvent, PLAYER_IDS, PlayerId, Row};
use crate::zones::{active_units_of, is_carried, slot_of};

/// `GameState.skirmish`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct Skirmish {
    /// The steps taken, for their nonces.
    pub steps: u32,
}

pub fn is_skirmish(state: &GameState) -> bool {
    state.skirmish.is_some()
}

/// `position` as a skirmish not yet begun: its turn is `SKIRMISH_TURN` whatever it says, and neither side has
/// mana, which no combat spends or refreshes.
pub fn build_skirmish(position: &GamePosition) -> Result<GameState, String> {
    let mut position = position.clone();
    position.turn = SKIRMISH_TURN;
    position.p1.mana = Some(0);
    position.p2.mana = Some(0);
    let mut state = build_position(&position)?;
    state.skirmish = Some(Skirmish::default());
    for player in PLAYER_IDS {
        state.players[player].turns_started = SKIRMISH_TURN;
        state.players[player].auto_end_turn = Some(false);
    }
    Ok(state)
}

/// The Units of `player` that fight, by lane, the unit row before the backrow in a lane (R1081000): not a
/// Dormant one (R1839000) nor one a carrier holds (R446), which can neither attack nor be attacked. A side with
/// none has lost.
pub fn fighters_of(state: &GameState, player: PlayerId) -> Vec<&CardInstance> {
    let mut units: Vec<&CardInstance> = active_units_of(state, player)
        .into_iter()
        .filter(|unit| !is_carried(state, unit))
        .collect();
    units.sort_by_key(|unit| slot_of(state, unit).map(|slot| (slot.lane, slot.row != Row::Units)));
    units
}

/// The enemy Units `attacker_id` may attack now (§4.2 steps 1 to 3: Taunt, position, restrictions, attacks
/// left), by instance id; never a hero, which no skirmish attack names.
pub fn unit_targets(state: &GameState, attacker_id: &str) -> Vec<String> {
    let Some(attacker) = find_instance(state, attacker_id) else {
        return Vec::new();
    };
    attack_targets(state, attacker)
        .into_iter()
        .filter_map(|target| match target {
            AttackTarget::Unit { instance } => Some(instance.id),
            AttackTarget::Hero { .. } => None,
        })
        .collect()
}

/// One step as `reduce` takes an action: run, settle (§10.3), answer every prompt (R5710000) and record the
/// events. A refused step changes nothing (`run` refuses before it writes, as `declare_attack` does).
fn step(
    state: &mut GameState,
    player: PlayerId,
    kind: ActionType,
    run: impl FnOnce(&mut EngineSink<'_>) -> Result<(), EngineError>,
) -> Result<(), EngineError> {
    let Some(skirmish) = state.skirmish else {
        return Err(EngineError::new("not a skirmish"));
    };
    if state.pending.is_some() {
        return Err(EngineError::new("a prompt is open: answer it first"));
    }
    crate::scripts::sync_fused_scripts(state);
    state.active = player;
    let mut events: Vec<GameEvent> = Vec::new();
    let mut rng = Rng::new(&state.seed, state.rng_cursor);
    let causes = crate::catalog::holding(PoolHold::of(state), || -> Result<_, EngineError> {
        let mut sink = EngineSink::new(state, &mut events, &mut rng);
        loop_cap::begin_interaction(&mut sink, Some((player, kind)));
        run(&mut sink)?;
        settle(&mut sink, SettleOptions::default());
        crate::reduce::answer_off_turn(&mut sink);
        loop_cap::end_interaction(&sink);
        Ok(crate::causes::take(&mut sink))
    })?;
    state.rng_cursor = rng.cursor();
    // A Glitch's reset (R676) would deal a new match; a combat has none.
    state.reset_owed = None;
    state.skirmish = Some(Skirmish {
        steps: skirmish.steps + 1,
    });
    state.applied.push(AppliedAction {
        nonce: format!("skirmish:{}", skirmish.steps),
        events,
        causes,
    });
    let excess = state.applied.len().saturating_sub(SKIRMISH_HISTORY);
    state.applied.drain(0..excess);
    Ok(())
}

/// `player`'s start of combat: the stages of its start of turn (§2.2, R62) but the refresh and the draw.
pub fn start_side(state: &mut GameState, player: PlayerId) -> Result<(), EngineError> {
    step(state, player, ActionType::EndTurn, |sink| {
        crate::turn::start_skirmish_side(sink, player);
        Ok(())
    })
}

/// `attacker_id`'s turn to attack has come: its attacks are unspent again (R636).
pub fn refresh_attacks(state: &mut GameState, attacker_id: &str) {
    if let Some(unit) = find_instance_mut(state, attacker_id) {
        unit.exertion = Exertion {
            attacked: false,
            switched: false,
            attacks: None,
        };
    }
}

/// A Frozen Unit loses its turn to attack and thaws by it (R1174000's "loses its next attack", with no cleanup
/// to thaw at). False when it is not Frozen, or for good (R1848000).
pub fn thaw(state: &mut GameState, unit_id: &str) -> bool {
    let Some(player) = find_instance(state, unit_id)
        .filter(|unit| unit.frozen.is_some() && !crate::freeze::frozen_forever(unit))
        .map(|unit| unit.controller)
    else {
        return false;
    };
    step(state, player, ActionType::Attack, |sink| {
        crate::freeze::unfreeze(sink, unit_id);
        Ok(())
    })
    .is_ok()
}

/// `attacker_id` declares its attack on `target_id` (one of `unit_targets`) on its side's behalf: the whole of
/// §4.2, trap window included, then §10.3's loop.
pub fn attack(state: &mut GameState, attacker_id: &str, target_id: &str) -> Result<(), EngineError> {
    let Some(attacker) = find_instance(state, attacker_id).cloned() else {
        return Err(EngineError::new(format!("no unit {attacker_id}")));
    };
    let Some(target) = attack_target_of(state, target_id) else {
        return Err(EngineError::new(format!("no target {target_id}")));
    };
    step(state, attacker.controller, ActionType::Attack, |sink| {
        declare_attack(sink, &attacker, &target)
    })
}
