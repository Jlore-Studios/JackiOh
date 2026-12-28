//! Frozen (SPEC §6.1, §6.3 Freeze, R1174000): a Frozen Unit loses its next attack or switch. `CardInstance.frozen`
//! (the thaw turn) is read only here and by `combat::has_exertion_in` (§4.1); R20, R7167000, R7167001.
//! The thaw is stamped as the freeze lands (`thaw_turn`, R49, R636) and read at its controller's cleanups only
//! (R845, R171). Freezes and thaws are R437's `marked`; R78's reset clears it. R1848000: `FROZEN_FOREVER`.
//! R9243000: `CardInstance.frozen_turns` is the length of a freeze of more than one turn.

use crate::combat::{ExertionKind, exertion_unspent};
use crate::config::{FROZEN_FOREVER, FROZEN_MARK, TURNS_PER_ROUND};
use crate::script::EngineSink;
use crate::state::{CardInstance, GameState, find_instance, find_instance_mut};
use crate::wire::{GameEvent, Phase, PlayerId, Row};

/// R1174000: an exertion left this turn, frozen or not (R49, R636, §4.1): the opportunity, not legality.
fn exertion_left(state: &GameState, unit: &CardInstance) -> bool {
    exertion_unspent(state, unit, ExertionKind::Attack) || exertion_unspent(state, unit, ExertionKind::Switch)
}

/// R1174000: the turn whose (controller's) cleanup thaws a freeze landing now: this one in the controller's
/// Start or Main with an exertion left, else their next.
pub fn thaw_turn(state: &GameState, unit: &CardInstance) -> i32 {
    // R9131001: a backrow card has no exertion to lose; it stays Frozen through its controller's next turn.
    if acts_in_backrow(state, unit) {
        return state.turn + 1;
    }
    let own_turn = state.active == unit.controller && matches!(state.phase, Phase::Start | Phase::Main);
    if own_turn && exertion_left(state, unit) {
        state.turn
    } else {
        state.turn + 1
    }
}

/// R9131001: a card acting in its backrow zone that is no Unit standing there (R1081000), or a Flexible Field
/// Spell lying on a unit zone (R10014000).
pub fn acts_in_backrow(state: &GameState, card: &CardInstance) -> bool {
    let lies = || {
        crate::zones::lies_on_unit_zone(state, card)
            && crate::layers::prints_flexible_itself(crate::catalog::def_of(Some(state), &card.def_id))
    };
    (crate::zones::slot_of(state, card).is_some_and(|slot| slot.row == Row::Backrow) || lies())
        && crate::zones::acts_on_field(state, card)
        && !crate::zones::in_units_row_or_standing(state, card)
}

/// R8341003, R9243000: the thaw of a freeze of `turns` turns landing now, `TURNS_PER_ROUND` a turn past the
/// first.
fn thaw_after(state: &GameState, unit: &CardInstance, turns: i32) -> i32 {
    thaw_turn(state, unit) + TURNS_PER_ROUND * (turns.max(1) - 1)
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
/// Returns whether the Freeze landed, a Unit already Frozen included: a refused one (R7781000) counts nothing
/// (R7759003).
#[must_use]
pub fn freeze_unit(sink: &mut EngineSink<'_>, instance_id: &str) -> bool {
    freeze_stamped(sink, instance_id, false)
}

/// R1848000: thaw `FROZEN_FOREVER`, which no cleanup reaches nor later freeze lowers.
/// Returns whether it landed, as `freeze_unit`.
#[must_use]
pub fn freeze_unit_forever(sink: &mut EngineSink<'_>, instance_id: &str) -> bool {
    freeze_stamped(sink, instance_id, true)
}

/// R8341003: "Freeze for N turns": through `turns` of its controller's cleanups (`TURNS_PER_ROUND` apart),
/// the later thaw kept; 1 is §6.3's Freeze. Returns whether it landed, as `freeze_unit`.
#[must_use]
pub fn freeze_unit_for(sink: &mut EngineSink<'_>, instance_id: &str, turns: i32) -> bool {
    let Some(unit) = find_instance(sink.state, instance_id) else {
        return false;
    };
    if cant_be_frozen(sink.state, unit) {
        return false;
    }
    let thaw = thaw_after(sink.state, unit, turns);
    stamp(sink, instance_id, thaw, (turns > 1).then_some(turns))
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

/// R7781000: "Can't be Frozen", read through its text.
pub fn cant_be_frozen(state: &GameState, unit: &CardInstance) -> bool {
    crate::scripts::flags_of(state, unit).cant_be_frozen == Some(true)
}

fn freeze_stamped(sink: &mut EngineSink<'_>, instance_id: &str, forever: bool) -> bool {
    let Some(unit) = find_instance(sink.state, instance_id) else {
        return false;
    };
    if cant_be_frozen(sink.state, unit) {
        return false;
    }
    let thaw = if forever {
        FROZEN_FOREVER
    } else {
        thaw_turn(sink.state, unit)
    };
    stamp(sink, instance_id, thaw, None)
}

/// The later thaw is kept with its own length (`turns`, `None` for one turn or forever); of two alike, the
/// longer (R9243000).
fn stamp(sink: &mut EngineSink<'_>, instance_id: &str, thaw: i32, turns: Option<i32>) -> bool {
    let Some(live) = find_instance_mut(sink.state, instance_id) else {
        return false;
    };
    let (kept, length) = live
        .frozen
        .map_or((thaw, turns), |was| (was, live.frozen_turns).max((thaw, turns)));
    live.frozen = Some(kept);
    live.frozen_turns = length;
    sink.events.push(frozen_event(instance_id, true));
    true
}

/// R1174000: unfreeze a Unit staying on the field (a Vanilla), with its `marked` thaw.
pub fn unfreeze(sink: &mut EngineSink<'_>, instance_id: &str) {
    let Some(live) = find_instance_mut(sink.state, instance_id) else {
        return;
    };
    live.frozen_turns = None;
    if live.frozen.take().is_some() {
        sink.events.push(frozen_event(instance_id, false));
    }
}

/// R1174000, R171: restamped for the new controller as if frozen now (`combat::enter_new_side`, exertion
/// fresh), a freeze of several turns at its full length (R9243000).
pub fn restamp(state: &mut GameState, instance_id: &str) {
    let Some(unit) = find_instance(state, instance_id) else {
        return;
    };
    // R1848000: forever stays forever.
    if unit.frozen.is_none() || frozen_forever(unit) {
        return;
    }
    let thaw = thaw_after(state, unit, unit.frozen_turns.unwrap_or(1));
    if let Some(live) = find_instance_mut(state, instance_id) {
        live.frozen = Some(thaw);
    }
}

/// §2.2 cleanup: thaw `player`'s due field Units in lane order, one under a Stack included; R6202000: never a
/// Dormant card, whose freeze waits; then the backrow's Frozen cards (R9131001).
pub fn thaw_at_cleanup(sink: &mut EngineSink<'_>, player: PlayerId) {
    let turn = sink.state.turn;
    let thawing: Vec<String> = crate::zones::active_units_of(sink.state, player)
        .into_iter()
        .chain(crate::zones::dormant_units_of(sink.state, player))
        .filter(|unit| unit.controller == player && unit.frozen.is_some_and(|thaw| thaw <= turn))
        .filter(|unit| !crate::slumber::is_slumbering(unit))
        .map(|unit| unit.id.clone())
        .chain(
            crate::zones::backrow_and_lying_of(sink.state, player)
                .into_iter()
                .filter(|card| card.frozen.is_some_and(|thaw| thaw <= turn))
                .filter(|card| acts_in_backrow(sink.state, card))
                .map(|card| card.id.clone()),
        )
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
