//! Dormant (SPEC §6.1, R1839000–R1839003), Stinkyscape's Hearthstone-style status (`StaticFlags.slumber`): a
//! Dormant Unit only fills its zone (not in `zones::active_units_of`, not `zones::acts_on_field`,
//! `restrictions::unaffected_by`, auras and triggers off) until its countdown ends or `effects::awaken`.
//!
//! Named "slumber", since "dormant" means beneath a Stack pile (`zones::dormant_units_of`; §3.2, R13).
//!
//! `CardInstance.slumber` is absent elsewhere, so other games hash as before (D14); a status, cleared off the
//! field (R78). Awakening is for good (`CardInstance.awakened`, R3039000).

use crate::script::EngineSink;
use crate::state::{CardInstance, Exertion, GameState, Slumber, find_instance, find_instance_mut};
use crate::wire::{GameEvent, PlayerId, ZoneName};

/// R1839000: Dormant now (only ever on the field).
pub fn is_slumbering(card: &CardInstance) -> bool {
    card.slumber.is_some() && card.zone.z() == ZoneName::Field
}

/// R1839001: turns left on the countdown; `None` if not Dormant or awaiting an effect.
pub fn slumber_turns_of(card: &CardInstance) -> Option<i32> {
    card.slumber.and_then(|slumber| slumber.turns)
}

/// The declared number tuning the countdown (`StaticFlags.slumber.turns`, R3556000).
pub const DORMANT_PARAM: &str = "dormant";

/// R1839000, R1839001: a Unit (in a unit zone or on a backrow zone, R1081000, R446) or face-up Field Spell
/// (R3556000) arriving from off the field with Dormant text enters Dormant for its `dormant`-tuned countdown
/// (R386; 0 is none). Not field-to-field, face-down (R1487000), or once awakened (R3039000).
pub fn start_slumber_on_field(state: &GameState, card: &mut CardInstance, from_off_field: bool) {
    if !from_off_field || card.slumber.is_some() {
        return;
    }
    card.slumber = slumber_on_entry(state, card);
}

/// R1839000: the Dormant status `card` would enter the field with, face-up; `None` if it would enter awake. A
/// hand card may be asked too (R10176000).
pub fn slumber_on_entry(state: &GameState, card: &CardInstance) -> Option<Slumber> {
    if card.set_as.is_some() || card.awakened == Some(true) {
        return None;
    }
    let text = crate::scripts::flags_of(state, card).slumber.clone()?;
    let turns = text
        .turns
        .map(|turns| crate::params::declared_or(state, card, DORMANT_PARAM, turns));
    if turns.is_some_and(|turns| turns <= 0) {
        return None;
    }
    Some(Slumber { turns })
}

/// R1839002: the Activate ability kept while Dormant (`StaticFlags.slumber.wakesBy`).
pub fn wakes_by_of(state: &GameState, card: &CardInstance) -> Option<String> {
    crate::scripts::flags_of(state, card)
        .slumber
        .as_ref()
        .and_then(|text| text.wakes_by.clone())
}

/// R1839002: a Dormant card acting only to awaken; `subsystems::activate` allows only that ability.
pub fn acts_to_awaken(state: &GameState, card: &CardInstance) -> bool {
    is_slumbering(card)
        && !crate::zones::is_buried(state, card)
        // R1852003: a Dormant Starship keeps its launch, the engine's ability.
        && (wakes_by_of(state, card).is_some() || crate::starship::is_dormant_starship(card))
}

/// R1839002: awaken: sick this turn (R2259000) with a fresh exertion (R5984000), `awakened`, never
/// Dormant again (R3039000). False if not Dormant or beneath a Stack pile (R1839003).
pub fn awaken_card(sink: &mut EngineSink<'_>, instance_id: &str) -> bool {
    let Some(card) = find_instance(sink.state, instance_id) else {
        return false;
    };
    if !is_slumbering(card) || crate::zones::is_buried(sink.state, card) {
        return false;
    }
    let turn = sink.state.turn;
    let Some(live) = find_instance_mut(sink.state, instance_id) else {
        return false;
    };
    live.slumber = None;
    // R3039000: never Dormant again, however it returns.
    live.awakened = Some(true);
    // R2259000, §4.1: sickness is "entered this turn" (`combat::is_sick`), restarted by awakening.
    live.summoned_turn = Some(turn);
    // R5984000: a fresh exertion too, as an entry's: nothing spent before it slept carries over.
    live.exertion = Exertion::default();
    let event = GameEvent::Awakened {
        player: live.controller,
        instance_id: live.id.clone(),
        def_id: live.def_id.clone(),
    };
    sink.events.push(event);
    // R1852003: a Starship's awakening is its launch.
    crate::starship::launch(sink, instance_id);
    true
}

/// R1839001: at `player`'s turn start, after Brittle (§2.2, R62), their Dormant zone tops count down,
/// awakening at 0: Units, then backrow (R3556000). Not beneath a Stack pile (R1839003).
pub fn awaken_at_turn_start(sink: &mut EngineSink<'_>, player: PlayerId) {
    let counting: Vec<String> =
        crate::zones::acting_on(sink.state, player, crate::zones::StandingAt::AmongUnits)
            .into_iter()
            .filter(|card| card.controller == player && slumber_turns_of(card).is_some())
            .map(|card| card.id.clone())
            .collect();
    for id in counting {
        let Some(live) = find_instance_mut(sink.state, &id) else {
            continue;
        };
        let Some(turns) = slumber_turns_of(live) else {
            continue;
        };
        if turns > 1 {
            live.slumber = Some(Slumber {
                turns: Some(turns - 1),
            });
            continue;
        }
        awaken_card(sink, &id);
    }
}

/// §6.2 "When this awakens" (R1839002): only its own `awakened`, registered as any trigger, in R68's order.
pub fn when_this_awakens(
    id: impl Into<String>,
    run: impl Fn(&mut crate::script::EffectContext<'_>, &GameEvent) -> Vec<crate::script::Effect>
    + Send
    + Sync
    + 'static,
) -> crate::script::TriggerDef {
    crate::script::TriggerDef::new(id, &[crate::wire::GameEventType::Awakened], run).with_when(
        |ctx, event| {
            matches!(
                event,
                GameEvent::Awakened { instance_id, .. }
                    if ctx.self_.as_ref().is_some_and(|this| &this.id == instance_id)
            )
        },
    )
}
