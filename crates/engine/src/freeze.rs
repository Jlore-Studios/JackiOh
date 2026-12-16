//! Frozen (SPEC §6.1, §6.3 Freeze, R1174000): a Frozen Unit loses its next attack or switch, thawing at the
//! end of the turn it could have made one. `CardInstance.frozen` (the thaw turn) is read only here and by
//! `combat::has_exertion_in`, so `legal_actions`, the refusals, `canAct` and the AI's lethal solver agree
//! (§4.1); an effect's switch spends no exertion (R20), a forced attack its attack (R7167000), so a Unit Frozen
//! after one on its own turn keeps the freeze through its next (R7167001).
//!
//! The thaw is stamped as the freeze lands (`thaw_turn`, §4.1, R49, R636) and read at its controller's
//! cleanups only, so an extra turn (R845) moves nothing; a change of control (R171) restamps it. Freezes and
//! thaws are R437's `marked` (`FROZEN_MARK`), no new event; R78's reset clears it silently. R1848000
//! (Stinkyscape #2 Absolute Zero): `FROZEN_FOREVER`, a turn no cleanup reaches.

use crate::combat::{ExertionKind, exertion_unspent};
use crate::config::{FROZEN_FOREVER, FROZEN_MARK};
use crate::script::EngineSink;
use crate::state::{CardInstance, GameState, find_instance, find_instance_mut};
use crate::wire::{GameEvent, Phase, PlayerId};

/// R1174000: an exertion left this turn, frozen or not: an attack, a switch, Deft's other half (R49),
/// Windfury's second attack (R636), a summoning-sick switch (§4.1); the opportunity, not legality.
fn exertion_left(state: &GameState, unit: &CardInstance) -> bool {
    exertion_unspent(state, unit, ExertionKind::Attack) || exertion_unspent(state, unit, ExertionKind::Switch)
}

/// R1174000: the turn whose (controller's) cleanup thaws a freeze landing now: this one in the controller's
/// Start or Main with an exertion left, else their next.
pub fn thaw_turn(state: &GameState, unit: &CardInstance) -> i32 {
    let own_turn = state.active == unit.controller && matches!(state.phase, Phase::Start | Phase::Main);
    if own_turn && exertion_left(state, unit) {
        state.turn
    } else {
        state.turn + 1
    }
}

fn frozen_event(instance_id: &str, added: bool) -> GameEvent {
    GameEvent::Marked {
        instance_id: instance_id.to_string(),
        mark: FROZEN_MARK.mark.to_string(),
        color: FROZEN_MARK.color.to_string(),
        added,
    }
}

/// §6.3 Freeze: at `thaw_turn`, keeping the later thaw. The caller checked it is a field Unit (never a hero).
pub fn freeze_unit(sink: &mut EngineSink<'_>, instance_id: &str) {
    freeze_stamped(sink, instance_id, false);
}

/// R1848000 (Stinkyscape #2 Absolute Zero): thaw `FROZEN_FOREVER`, which no cleanup reaches nor later freeze
/// lowers; the same `marked` "frozen".
pub fn freeze_unit_forever(sink: &mut EngineSink<'_>, instance_id: &str) {
    freeze_stamped(sink, instance_id, true);
}

/// R7759003: whether the game counts Freezes and Vanillas of enemy cards: once one is counted, or while a
/// card in it reads the count (`StaticFlags.counts_subdued`, either face).
pub fn counts_subdued(state: &GameState) -> bool {
    state.players.p1.subdued.is_some()
        || state.players.p2.subdued.is_some()
        || crate::state::every_instance(state).any(|card| {
            let scripts = crate::scripts::scripts_ref(state, &card.def_id);
            [&scripts.base, &scripts.radiant]
                .into_iter()
                .any(|script| script.flags().counts_subdued == Some(true))
        })
}

/// R7759003: the Freezes and Vanillas `player`'s effects have put on enemy cards this game.
pub fn subdued_count(state: &GameState, player: PlayerId) -> i32 {
    state.players[player].subdued.unwrap_or(0)
}

/// R7759003: `actor`'s effect Froze or Vanilla'd `card`; one more for `actor` when it is an enemy's.
pub fn note_subdued(state: &mut GameState, actor: PlayerId, card: &CardInstance) {
    if card.controller == actor || !counts_subdued(state) {
        return;
    }
    state.players[actor].subdued = Some(subdued_count(state, actor) + 1);
}

/// R1848000: only leaving the field or a Vanilla ends it.
pub fn frozen_forever(unit: &CardInstance) -> bool {
    unit.frozen == Some(FROZEN_FOREVER)
}

fn freeze_stamped(sink: &mut EngineSink<'_>, instance_id: &str, forever: bool) {
    let Some(unit) = find_instance(sink.state, instance_id) else {
        return;
    };
    let thaw = if forever {
        FROZEN_FOREVER
    } else {
        thaw_turn(sink.state, unit)
    };
    let Some(live) = find_instance_mut(sink.state, instance_id) else {
        return;
    };
    live.frozen = Some(live.frozen.map_or(thaw, |was| was.max(thaw)));
    sink.events.push(frozen_event(instance_id, true));
}

/// R1174000: unfreeze a Unit staying on the field (a Vanilla), with its `marked` thaw.
pub fn unfreeze(sink: &mut EngineSink<'_>, instance_id: &str) {
    let Some(live) = find_instance_mut(sink.state, instance_id) else {
        return;
    };
    if live.frozen.take().is_some() {
        sink.events.push(frozen_event(instance_id, false));
    }
}

/// R1174000, R171: restamped for the new controller as if frozen now (`combat::enter_new_side`, exertion
/// fresh).
pub fn restamp(state: &mut GameState, instance_id: &str) {
    let Some(unit) = find_instance(state, instance_id) else {
        return;
    };
    // R1848000: forever stays forever.
    if unit.frozen.is_none() || frozen_forever(unit) {
        return;
    }
    let thaw = thaw_turn(state, unit);
    if let Some(live) = find_instance_mut(state, instance_id) {
        live.frozen = Some(thaw);
    }
}

/// §2.2 cleanup, beside `modifiers::expire_modifiers`: thaw `player`'s due field Units in lane order, one
/// dormant under a Stack included. R6202000: never a Dormant card (§6.1), which makes no attack or switch to
/// miss, so its freeze waits, as `active_units_of` already left a Dormant zone top's.
pub fn thaw_at_cleanup(sink: &mut EngineSink<'_>, player: PlayerId) {
    let turn = sink.state.turn;
    let thawing: Vec<String> = crate::zones::active_units_of(sink.state, player)
        .into_iter()
        .chain(crate::zones::dormant_units_of(sink.state, player))
        .filter(|unit| unit.controller == player && unit.frozen.is_some_and(|thaw| thaw <= turn))
        .filter(|unit| !crate::slumber::is_slumbering(unit))
        .map(|unit| unit.id.clone())
        .collect();
    for id in thawing {
        unfreeze(sink, &id);
    }
}

/// R1174000: Frozen through its controller's next turn (not thawing at this cleanup); read by the AI's
/// `face_threat_with` and `unit_worth`.
pub fn frozen_next_turn(state: &GameState, unit: &CardInstance) -> bool {
    match unit.frozen {
        None => false,
        Some(thaw) => !(state.active == unit.controller && thaw <= state.turn),
    }
}
