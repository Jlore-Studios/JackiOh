//! Trap matching and immediate resolution (SPEC §5.1, §10.3, §2.2's end-of-turn window; BUILD M3-T2). Traps
//! are responses, checked before other triggers, and resolve to completion, prompts and forced attacks
//! included, before the answered action continues (§10.3); the end-of-turn window is the scheduled exception
//! (R62).
//!
//! The module matches (`traps_watching`, R68 order), fires (`fire_traps_for`, `run_trap_window`), consumes
//! (`consume_trap`; a Field Trap stays face-up, R33) and owes the rest of a window (`TRAP_WINDOW_WORK`), a
//! firing (`TRAP_FIRING_WORK`) or the immediate path (`triggers.rs`'s `OWED_TO_TRAPS`; §9.3, R113). The
//! *when* is the caller's: `triggers.rs` offers each fresh event before any ordinary trigger, `turn.rs` runs
//! the window (R100), and R17's two moments (R61's `permanent`) are §10.5's. `work.rs` calls
//! `run_owed_firing` and `run_owed_window` (SURFACE §6.6).

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::config::PERCENT;
use crate::script::{EngineSink, TriggerDef};
use crate::state::{
    CardInstance, GameState, Resume, WorkItem, active_first, find_instance, find_instance_mut,
};
use crate::stays::LaterMoves;
use crate::wire::{GameEvent, GameEventType, PlayerId, Row, ZoneName};
use crate::work::engine_resume;

/// A trap trigger. R99: a trap fires when its `on` matches the event **and** its `when` admits it. R61: `run`
/// returning `[]` is "fired, consumed, did nothing", so a condition that must leave the trap armed belongs in
/// `when`.
pub type TrapTrigger = TriggerDef;

/// One trap and the triggers of its own script that this event woke.
#[derive(Clone, Debug)]
pub struct TrapMatch {
    pub trap: CardInstance,
    pub triggers: Vec<TrapTrigger>,
}

/// What a dispatch did: the traps that fired, and whether a prompt paused the rest (§10.3).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TrapDispatch {
    /// Instance ids, in resolution order.
    pub fired: Vec<String>,
    /// A prompt (or game over) stopped the dispatch early.
    pub paused: bool,
}

/// A dispatch as the module reads it: `owed` names the traps a pause kept from the event (a trap whose `when`
/// declined has seen it).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct TrapRun {
    fired: Vec<String>,
    paused: bool,
    owed: Vec<String>,
}

/// R212: whom each offered trap answers for: its controller when the event happened, kept across a pause, so
/// a trap stolen meanwhile (R70, R62) answers for its holder then (R52).
pub type TrapControllers = IndexMap<String, PlayerId>;

/// An immediate dispatch as `triggers.rs` parks it: the traps still owed the event (R68 order, fixed at
/// start), whom each answers for, and its starting stays (R174).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImmediateDispatch {
    pub fired: Vec<String>,
    pub owed: Vec<String>,
    pub controllers: TrapControllers,
    pub mark: u32,
}

/// R113: the `resume.hook` a paused end-of-turn window parks under, no `Script`'s name (`work::run_work_item`
/// panics on an unknown hook).
pub const TRAP_WINDOW_WORK: &str = "@trapWindow";

/// The window's one step, for readers of `state.work`.
const TRAP_WINDOW_STEP: &str = "window";

/// A parked window: the event it delivers, and who has not seen it.
#[derive(Clone, Debug, PartialEq)]
pub struct OwedWindow {
    pub event: GameEvent,
    /// The traps still to be offered the event, in R68 order.
    pub owed: Vec<String>,
    /// R212: whom each answers for: its controller when the window opened.
    pub controllers: Option<TrapControllers>,
    /// R174: the field's departures when the window opened (`stays::exit_mark`).
    pub mark: Option<u32>,
}

/// R100: the events the end-of-turn window owns, withheld from the immediate check so Bread and Butter and
/// Intern Stimmy fire once per turn end, on both sides; R62's order needs this to be the whole list.
pub const TRAP_WINDOW_EVENTS: &[GameEventType] = &[GameEventType::TurnEnded];

pub fn is_trap_window_event(event: &GameEvent) -> bool {
    TRAP_WINDOW_EVENTS.contains(&event.event_type())
}

/// §5.1: a Field Trap is a Trap that stays after firing; both are "a Trap" (R61). Read off the running face
/// (B2.7): an animated Field Trap is a Unit where it stands (R383) yet fires as a trap.
pub fn is_trap_type(state: &GameState, instance: &CardInstance) -> bool {
    let face = crate::animated::face_type_of(state, instance);
    face == crate::wire::CardType::Trap || face == crate::wire::CardType::FieldTrap
}

pub fn is_field_trap(state: &GameState, instance: &CardInstance) -> bool {
    crate::animated::face_type_of(state, instance) == crate::wire::CardType::FieldTrap
}

fn is_on_field(instance: &CardInstance) -> bool {
    instance.zone.z() == ZoneName::Field
}

/// §3.2, R447: a trap acts only atop its zone; one a Stack card buried since its match never fires.
fn acts_as_trap(state: &GameState, instance: &CardInstance) -> bool {
    is_on_field(instance) && crate::zones::acts_on_field(state, instance)
}

/// Every trap on the field in R68 order: active player's first; per side unit lanes 1–5, then backrow lanes
/// 1–5. An animated Field Trap (R383, B3.1 rule 3) fires from its unit zone; a dormant one never fires (§3.2,
/// R447).
pub fn traps_in_order(state: &GameState) -> Vec<CardInstance> {
    let sides = active_first(state);
    let mut out: Vec<CardInstance> = Vec::new();
    for player in sides {
        for slot in crate::zones::slots_of(player, Row::Units) {
            if let Some(card) = crate::zones::card_at(state, slot)
                && crate::animated::is_animated(state, card)
                && is_trap_type(state, card)
            {
                out.push(card.clone());
            }
        }
        for slot in crate::zones::slots_of(player, Row::Backrow) {
            if let Some(card) = crate::zones::card_at(state, slot)
                && is_trap_type(state, card)
            {
                out.push(card.clone());
            }
        }
    }
    out
}

fn trap_triggers_of(state: &GameState, trap: &CardInstance) -> Vec<TrapTrigger> {
    // R783006, R1040, R1044: a set card reveals by its Reveal alone, not its printed triggers.
    if trap.set_as.is_some() {
        return crate::alt_play::reveal_triggers(trap);
    }
    crate::scripts::script_of(state, trap).triggers.clone()
}

/// R119: the events that say a card arrived. No trap is offered the `cardPlayed`, `summoned` or
/// `cardResolved` naming itself (§10.5 step 4), or one watching R17's moments would answer its own arrival.
const ARRIVAL_EVENTS: &[GameEventType] = &[
    GameEventType::CardPlayed,
    GameEventType::Summoned,
    GameEventType::CardResolved,
];

/// The arrival events' `instanceId`.
fn arrival_id(event: &GameEvent) -> Option<&str> {
    match event {
        GameEvent::CardPlayed { instance_id, .. }
        | GameEvent::Summoned { instance_id, .. }
        | GameEvent::CardResolved { instance_id, .. } => Some(instance_id.as_str()),
        _ => None,
    }
}

fn is_own_arrival(trap: &CardInstance, event: &GameEvent) -> bool {
    if !ARRIVAL_EVENTS.contains(&event.event_type()) {
        return false;
    }
    if arrival_id(event) == Some(trap.id.as_str()) {
        return true;
    }
    // R119: nor the play during which it arrived.
    arrived_during_play(event).contains(&trap.id)
}

/// R119: the arrivals a play's `cardPlayed`, `summoned` or `cardResolved` names, which do not answer it.
pub fn arrived_during_play(event: &GameEvent) -> &[String] {
    match event {
        GameEvent::CardPlayed { arrived_during, .. }
        | GameEvent::Summoned { arrived_during, .. }
        | GameEvent::CardResolved { arrived_during, .. } => arrived_during.as_deref().unwrap_or(&[]),
        _ => &[],
    }
}

/// The traps this event woke, by each trigger's event type; `when` runs at firing. `cardResolved` (R17)
/// matches only on the immediate path (R100 keeps the two disjoint).
pub fn traps_watching(state: &GameState, event: &GameEvent) -> Vec<TrapMatch> {
    let wakes = event.event_type();
    traps_in_order(state)
        .into_iter()
        .filter_map(|trap| {
            if is_own_arrival(&trap, event) {
                return None;
            }
            if is_spent(state, &trap) {
                return None;
            }
            let triggers: Vec<TrapTrigger> = trap_triggers_of(state, &trap)
                .into_iter()
                .filter(|trigger| trigger.on.contains(&wakes))
                .collect();
            if triggers.is_empty() {
                None
            } else {
                Some(TrapMatch { trap, triggers })
            }
        })
        .collect()
}

/// §5.1: a Trap fires, then goes to the graveyard; only a Field Trap fires again. A Trap is face-down until
/// it fires (R33), so a face-up backrow one is mid-firing (#96's AI turn) and answers nothing.
pub fn is_spent(state: &GameState, trap: &CardInstance) -> bool {
    trap.face_up == Some(true) && !is_field_trap(state, trap)
}

/// §3.2: a backrow card goes to its owner's graveyard when its effect ends, bar a Field Trap, face-up from
/// then on (R33). R61: a fired trap is consumed whatever it did.
pub fn consume_trap(sink: &mut EngineSink<'_>, instance: &CardInstance) {
    let mut card = crate::zones::live_or(sink.state, instance);
    card.face_up = Some(true);
    if let Some(live) = find_instance_mut(sink.state, &instance.id) {
        live.face_up = Some(true);
    }
    // R783006: a Field Spell set by its Cloaked has revealed in place as itself.
    if card.set_as.is_some()
        && crate::faces::card_type_of_face(sink.state, &card.def_id, card.radiant)
            == crate::wire::CardType::FieldSpell
    {
        if let Some(live) = find_instance_mut(sink.state, &instance.id) {
            live.set_as = None;
        }
        return;
    }
    if is_field_trap(sink.state, &card) {
        return;
    }
    // ME-ALTPLAY, R1041: a revealed set Unit is a Unit and stays on the field.
    if crate::animated::face_type_of(sink.state, &card) == crate::wire::CardType::Unit {
        return;
    }
    // R383 (B3.1 rules 2 and 4): firing animates an Animated Trap or, with no unit zone open, leaves it
    // face-up and spent.
    if crate::animated::is_animated(sink.state, &card)
        || crate::animated::animated_kind_of(sink.state, &card).is_some()
    {
        return;
    }

    // B5 E5: its graveyard, or a replacement's zone (Classic #50's exile).
    let result = crate::zones::move_to_zone(
        sink.state,
        &mut card,
        crate::zones::OffFieldZone::Graveyard,
        Default::default(),
    );
    let landed = find_instance(sink.state, &card.id).cloned().unwrap_or(card);
    crate::zones::report_graveyard_landing(sink, &landed, result);
}

/// R152, §3.2, §5.1: #96 My Pawn's effect is the rest of the turn it handed the AI, so the Trap goes to the
/// graveyard at that turn's cleanup, not inside the next turn (#37 must find it). One its AI turn moved off
/// the field is left.
pub fn end_handed_over_turn(sink: &mut EngineSink<'_>) {
    for trap in traps_in_order(sink.state) {
        if is_spent(sink.state, &trap) {
            consume_trap(sink, &trap);
        }
    }
}

/// Fire one trap: emit `trapFired`, run the woken triggers and the state check, consume it (R17, R61). False
/// when no `when` admitted the event, leaving it armed and face-down (R99).
pub fn fire_trap(
    sink: &mut EngineSink<'_>,
    trap_match: &TrapMatch,
    event: &GameEvent,
    controller: Option<PlayerId>,
) -> bool {
    // R3925000: at the loop cap card text is off, so no trap fires.
    if crate::loop_cap::capped(sink) {
        return false;
    }
    let trap = &trap_match.trap;
    let controller = controller.unwrap_or(trap.controller);
    let armed: Vec<String> = {
        let mut ctx = crate::resolve::make_context(
            sink,
            Some(trap),
            crate::resolve::HookOptions {
                controller: Some(controller),
                ..Default::default()
            },
        );
        trap_match
            .triggers
            .iter()
            .filter(|trigger| trigger.when.as_ref().is_none_or(|when| when(&mut ctx, event)))
            .map(|trigger| trigger.id.clone())
            .collect()
    };
    if armed.is_empty() {
        return false;
    }
    // R1849009: a chance-to-reveal trap rolls once per admitted firing; a miss is a declining `when` (R99).
    if !chance_admits(sink, trap, controller) {
        return false;
    }

    // R154: the zone is read first: consuming a Trap leaves no slot to report.
    let at = crate::zones::slot_of(sink.state, trap);
    // `controller` is the trap's seat (R154); its identity follows R97 on both seats (R2734000). A trap
    // stolen since the event is face-down on its new side, so the flip is announced there. R4586007: the
    // attacker, for Infinite Assault's Figment, named only in a game holding one (`recursion_log::kept`), so
    // no other game's events, views or traces move (D14).
    let attacker_id = match event {
        GameEvent::AttackDeclared { attacker_id, .. } if crate::recursion_log::kept(sink.state) => {
            Some(attacker_id.clone())
        }
        _ => None,
    };
    // R2657001: a face-up Field Trap firing again reveals nothing (`again`).
    sink.events.push(GameEvent::TrapFired {
        instance_id: trap.id.clone(),
        def_id: trap.def_id.clone(),
        controller: trap.controller,
        row: at.map_or(Row::Backrow, |slot| slot.row),
        lane: at.map_or(0, |slot| slot.lane),
        again: fires_again(sink.state, trap),
        attacker_id,
    });

    // §5.1: face-up from now (R33), out of every dispatch its own effects start.
    if let Some(live) = find_instance_mut(sink.state, &trap.id) {
        live.face_up = Some(true);
    }
    // R783011: a Crater Trap Locks its backrow zone before its effects.
    crate::crater::lock_on_firing(sink, trap, at);
    run_armed_triggers(
        sink,
        TrapFiring {
            trap_id: trap.id.clone(),
            // R212, R52: everything the trap does is the player's it answered for.
            controller,
            triggers: armed,
            at: 0,
            event: event.clone(),
        },
    );
    true
}

/// R2657001: `Some(true)` when a face-up Field Trap fires again; `None` for a reveal (`trapFired.again`).
pub fn fires_again(state: &GameState, trap: &CardInstance) -> Option<bool> {
    let live = find_instance(state, &trap.id).unwrap_or(trap);
    (live.face_up == Some(true) && is_field_trap(state, live)).then_some(true)
}

/// R1849009 (Stinkyscape #174, #22): a face-down trap printing a chance fires only when the match rng rolls
/// under its `chance` (out of `PERCENT`), Luck and Lucky rolling again, any hit enough (R987, R1440). Other
/// firings (a face-up Field Trap, a set card revealing, R783006) never move the rng.
fn chance_admits(sink: &mut EngineSink<'_>, trap: &CardInstance, controller: PlayerId) -> bool {
    if trap.face_up == Some(true) || trap.set_as.is_some() {
        return true;
    }
    let Some(printed) = crate::scripts::flags_of(sink.state, trap).reveal_chance else {
        return true;
    };
    let percent = crate::params::declared_or(sink.state, trap, "chance", printed).clamp(0, PERCENT);
    let chance = f64::from(percent) / f64::from(PERCENT);
    // R5236020: net luck, which an Unlucky may take below 0 (the worst roll kept).
    let lucky = crate::query::lucky_on(sink.state, trap) + crate::query::luck_of(sink.state, controller);
    if lucky == 0 {
        sink.rng.chance(chance)
    } else {
        sink.rng.lucky(lucky, |rng| rng.chance(chance), |a, b| a || b)
    }
}

/// The rest of one trap's firing: its triggers from `at` on, then its end (§10.3), parked as JSON on
/// `state.work` (`TRAP_FIRING_WORK`, R113).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
struct TrapFiring {
    trap_id: String,
    controller: PlayerId,
    triggers: Vec<String>,
    at: usize,
    event: GameEvent,
}

/// R113: the `resume.hook` of a prompt-interrupted trap firing. A trap resolves to completion (§10.3), so
/// `prompts::apply_resumable` parks the effects after an asking one (`work::script_step_for`) and this item
/// behind them owes the rest.
pub const TRAP_FIRING_WORK: &str = "@trapFiring";

/// One firing's armed triggers from `firing.at`, "you" being the trap's controller (R52), then its end. Stops
/// at a pause, owing the rest (R117: at the pause, never before).
fn run_armed_triggers(sink: &mut EngineSink<'_>, firing: TrapFiring) {
    for at in firing.at..firing.triggers.len() {
        if sink.state.result.is_some() {
            return;
        }
        let Some(trap) = find_instance(sink.state, &firing.trap_id).cloned() else {
            continue;
        };
        let Some(trigger) = trap_triggers_of(sink.state, &trap)
            .into_iter()
            .find(|def| def.id == firing.triggers[at])
        else {
            continue;
        };
        let mut data: IndexMap<String, Value> = IndexMap::new();
        data.insert(
            crate::work::EVENT_KEY.to_string(),
            serde_json::to_value(&firing.event).expect("an event is plain JSON (§10.1)"),
        );
        let before = sink.state.pending.clone();
        let plan = crate::work::WorkPlan::new(
            Resume {
                def_id: trap.def_id.clone(),
                hook: trigger.id.clone(),
                step: String::new(),
                radiant: trap.radiant,
                instance_id: Some(trap.id.clone()),
                data: data.clone(),
            },
            firing.controller,
        );
        {
            let mut ctx = crate::resolve::make_context(
                sink,
                Some(&trap),
                crate::resolve::HookOptions {
                    controller: Some(firing.controller),
                    data: Some(data),
                    ..Default::default()
                },
            );
            let effects = (trigger.run)(&mut ctx, &firing.event);
            crate::prompts::apply_resumable(&mut ctx, &plan, effects, None);
        }
        if sink.state.result.is_some() {
            return;
        }
        if sink.state.pending.is_some() && sink.state.pending != before {
            owe_firing(
                sink,
                TrapFiring {
                    at: at + 1,
                    ..firing.clone()
                },
            );
            return;
        }
    }
    end_firing(sink, &firing.trap_id);
}

/// The end of a firing: the trap consumed and the state check run (§3.2, §10.3); nothing once its effect
/// ended the game (R216).
///
/// The trap is found again by id (#96's AI turn replaces every instance) and consumed only on the field: one
/// its own effects moved (§6.3) stays, and one whose turn-long effect ended went at cleanup (R152).
fn end_firing(sink: &mut EngineSink<'_>, trap_id: &str) {
    if sink.state.result.is_some() {
        return;
    }
    if let Some(live) = find_instance(sink.state, trap_id).cloned()
        && is_on_field(&live)
    {
        consume_trap(sink, &live);
    }
    crate::state_check::state_check(sink);
}

fn owe_firing(sink: &mut EngineSink<'_>, firing: TrapFiring) {
    let mut data: IndexMap<String, Value> = IndexMap::new();
    data.insert(
        "firing".to_string(),
        serde_json::to_value(&firing).expect("a trap firing is plain JSON (§10.1)"),
    );
    let resume = engine_resume(TRAP_FIRING_WORK, "firing", data);
    crate::work::owe(sink, resume);
}

/// `work.rs`'s arm for a prompt-interrupted firing, resumed where it stopped (R113). Read defensively from
/// JSON: an object as `owe_firing` wrote it, every field typed, or no firing.
pub fn run_owed_firing(sink: &mut EngineSink<'_>, item: &WorkItem) {
    let Some(raw) = item.resume.data.get("firing").filter(|raw| raw.is_object()) else {
        return;
    };
    let Ok(firing) = serde_json::from_value::<TrapFiring>(raw.clone()) else {
        return;
    };
    run_armed_triggers(sink, firing);
}

/// §4.2 step 4, §6.3 "Cancel an attack": a declaration's window answers it only while it stands. Once a trap
/// canceled it (R44), the window closed (#96), or an earlier trap removed or stole the attacker or target
/// (R220), a second My Pawn stays armed (R99). A forced attack opens no window (R121).
fn declaration_stands(state: &GameState, event: &GameEvent) -> bool {
    let GameEvent::AttackDeclared {
        attacker_id,
        target_id,
        forced,
        ..
    } = event
    else {
        return true;
    };
    if *forced {
        return true;
    }
    let Some(open) = &state.declared_attack else {
        return false;
    };
    !open.cancelled
        && open.attacker_id == *attacker_id
        && open.target_id == *target_id
        && crate::combat::declared_attack_stands(state, open)
}

/// The match found again by id: an earlier trap may have replaced every instance (#96), moved this one or
/// flipped it; one off the field or spent never fires (R61, §5.1).
fn live_match(state: &GameState, trap_match: &TrapMatch, event: &GameEvent) -> Option<TrapMatch> {
    let trap = find_instance(state, &trap_match.trap.id)?.clone();
    if !acts_as_trap(state, &trap) || !is_trap_type(state, &trap) {
        return None;
    }
    if is_spent(state, &trap) || is_own_arrival(&trap, event) {
        return None;
    }
    let wakes = event.event_type();
    let triggers: Vec<TrapTrigger> = trap_triggers_of(state, &trap)
        .into_iter()
        .filter(|trigger| trigger.on.contains(&wakes))
        .collect();
    if triggers.is_empty() {
        None
    } else {
        Some(TrapMatch { trap, triggers })
    }
}

/// R174, R61: the event as a later trap in the same dispatch meets it: an earlier trap that took a
/// `cardResolved`'s `permanent` off the field leaves the next a play no longer in play (R83). `dispatch_mark`
/// is the field's departures as the dispatch began; a play's event carries its own (`stays::event_mark`,
/// R212).
pub fn standing_event(sink: &EngineSink<'_>, event: &GameEvent, dispatch_mark: u32) -> Option<GameEvent> {
    let state: &GameState = &*sink.state;
    // B5 E1, R448: an announce is answered only while its play is counterable; once Countered, a later trap
    // stays set (R99) rather than fire at nothing (R61).
    if let GameEvent::CardAnnounced { instance_id, .. } = event {
        return if crate::announce::is_announce_live(state, instance_id) {
            Some(event.clone())
        } else {
            None
        };
    }
    // R212: the event's own stay; a late dispatch must not move its mark forward.
    let mark = dispatch_mark.min(crate::stays::event_mark(event).unwrap_or(dispatch_mark));
    match event {
        GameEvent::CardPlayed { instance_id, .. } | GameEvent::Summoned { instance_id, .. } => {
            // Likewise step 4's pair (#41, R17): a card an earlier trap took off the field, or a Reborn body
            // (R83), meets no later trap (R61).
            if crate::stays::left_field_after(state, mark, instance_id) {
                None
            } else {
                Some(event.clone())
            }
        }
        GameEvent::CardResolved {
            instance_id,
            permanent: true,
            ..
        } => {
            let stays = find_instance(state, instance_id).is_some_and(is_on_field)
                && !crate::stays::left_field_after(state, mark, instance_id);
            if stays {
                return Some(event.clone());
            }
            let mut gone = event.clone();
            if let GameEvent::CardResolved { permanent, .. } = &mut gone {
                *permanent = false;
            }
            Some(gone)
        }
        _ => Some(event.clone()),
    }
}

fn dispatch(
    sink: &mut EngineSink<'_>,
    event: &GameEvent,
    matches: &[TrapMatch],
    mark: u32,
    controllers: &TrapControllers,
) -> TrapRun {
    let mut fired: Vec<String> = Vec::new();
    for (index, trap_match) in matches.iter().enumerate() {
        // §9.3: a prompt is state; the traps from here on are owed the event (R113).
        if crate::work::paused(sink) {
            return TrapRun {
                fired,
                paused: true,
                owed: matches[index..].iter().map(|rest| rest.trap.id.clone()).collect(),
            };
        }
        // A trap the previous one removed never fires (R61); an attack a trap called off is offered to
        // nothing more (§6.3).
        if !declaration_stands(sink.state, event) {
            continue;
        }
        let Some(live) = live_match(sink.state, trap_match, event) else {
            continue;
        };
        // R174, R212: a trap that left the field and returned since the dispatch began missed the event.
        if crate::stays::left_field_after(sink.state, mark, &live.trap.id) {
            continue;
        }
        let Some(met) = standing_event(sink, event, mark) else {
            continue;
        };
        let controller = controllers
            .get(&live.trap.id)
            .copied()
            .unwrap_or(live.trap.controller);
        if fire_trap(sink, &live, &met, Some(controller)) {
            fired.push(live.trap.id.clone());
        }
    }
    TrapRun {
        fired,
        paused: crate::work::paused(sink),
        owed: Vec::new(),
    }
}

/// R212: whom each trap answers for, read as a dispatch begins, before any fires.
fn controllers_of(matches: &[TrapMatch], later: Option<&LaterMoves>) -> TrapControllers {
    let mut out: TrapControllers = IndexMap::new();
    for trap_match in matches {
        let before = later.and_then(|moves| moves.controller_before.get(&trap_match.trap.id).copied());
        out.insert(
            trap_match.trap.id.clone(),
            before.unwrap_or(trap_match.trap.controller),
        );
    }
    out
}

/// §10.3: offer one event to the traps as the resolution loop dispatches it. R212: they answer as the board
/// stood then, per the events owed behind it (`later`): a trap fielded since is not offered it, and one that
/// changed sides answers for its holder then. A prompt returns the rest owed, in order (R68, R113). `later`
/// takes the sink to hold no borrow across the dispatch.
pub fn offer_event_to_traps(
    sink: &mut EngineSink<'_>,
    event: &GameEvent,
    later: &dyn Fn(&EngineSink<'_>) -> LaterMoves,
) -> ImmediateDispatch {
    if is_trap_window_event(event) {
        return ImmediateDispatch::default();
    }
    let watching = traps_watching(sink.state, event);
    if watching.is_empty() {
        return ImmediateDispatch::default();
    }
    let mark = crate::stays::exit_mark(sink.state);
    let moves = later(sink);
    let matches: Vec<TrapMatch> = watching
        .into_iter()
        .filter(|trap_match| !moves.moved.contains(&trap_match.trap.id))
        .collect();
    let controllers = controllers_of(&matches, Some(&moves));
    if crate::work::paused(sink) {
        return ImmediateDispatch {
            fired: Vec::new(),
            owed: matches
                .iter()
                .map(|trap_match| trap_match.trap.id.clone())
                .collect(),
            controllers,
            mark,
        };
    }
    let run = dispatch(sink, event, &matches, mark, &controllers);
    ImmediateDispatch {
        fired: run.fired,
        owed: run.owed,
        controllers,
        mark,
    }
}

/// Finish an immediate dispatch a prompt interrupted: the traps it still owed, in its order (R113; a fresh
/// scan would reorder a moved trap), each for its player (R212), meeting the board as it stands (R174); one
/// that declined is not offered it again (R99).
pub fn resume_event_to_traps(
    sink: &mut EngineSink<'_>,
    event: &GameEvent,
    owed: &[String],
    mark: u32,
    controllers: &TrapControllers,
) -> ImmediateDispatch {
    let matches: Vec<TrapMatch> = owed
        .iter()
        .filter_map(|id| {
            let trap = find_instance(sink.state, id)?.clone();
            live_match(
                sink.state,
                &TrapMatch {
                    trap,
                    triggers: Vec::new(),
                },
                event,
            )
        })
        .collect();
    let run = dispatch(sink, event, &matches, mark, controllers);
    ImmediateDispatch {
        fired: run.fired,
        owed: run.owed,
        controllers: controllers.clone(),
        mark,
    }
}

/// §10.3: offer a fresh event to the traps before any ordinary trigger queues. The whole trap resolves here,
/// forced attacks included (R53); its owner's prompt stops the dispatch (BUILD M3-T2). R62's window events
/// wait for `run_trap_window`.
pub fn fire_traps_for(sink: &mut EngineSink<'_>, event: &GameEvent) -> TrapDispatch {
    if is_trap_window_event(event) {
        return TrapDispatch {
            fired: Vec::new(),
            paused: false,
        };
    }
    if crate::work::paused(sink) {
        return TrapDispatch {
            fired: Vec::new(),
            paused: true,
        };
    }
    // `triggers.rs` parks the rest of an immediate dispatch before the trigger queue, a trap being a
    // response; with nothing owed behind it, the event meets the board it happened on.
    let matches = traps_watching(sink.state, event);
    let mark = crate::stays::exit_mark(sink.state);
    let controllers = controllers_of(&matches, None);
    let run = dispatch(sink, event, &matches, mark, &controllers);
    TrapDispatch {
        fired: run.fired,
        paused: run.paused,
    }
}

// The end-of-turn window, and the remainder it owes (§2.2, R62, R100, R113)

/// A parked window's event, read back defensively from JSON (§10.1).
fn window_event_of(data: &IndexMap<String, Value>) -> Option<GameEvent> {
    let captured = data.get("event")?;
    if !captured.is_object() {
        return None;
    }
    if !captured.get("type").is_some_and(Value::is_string) {
        return None;
    }
    serde_json::from_value::<GameEvent>(captured.clone()).ok()
}

fn owed_traps_of(data: &IndexMap<String, Value>) -> Vec<String> {
    match data.get("owed").and_then(Value::as_array) {
        Some(owed) => owed
            .iter()
            .filter_map(|id| id.as_str().map(str::to_string))
            .collect(),
        None => Vec::new(),
    }
}

/// R212: a parked dispatch's `controllers`, read defensively from JSON.
pub fn trap_controllers_of(raw: Option<&Value>) -> TrapControllers {
    let mut out: TrapControllers = IndexMap::new();
    let Some(Value::Object(entries)) = raw else {
        return out;
    };
    for (id, player) in entries {
        match player.as_str() {
            Some("p1") => {
                out.insert(id.clone(), PlayerId::P1);
            }
            Some("p2") => {
                out.insert(id.clone(), PlayerId::P2);
            }
            _ => {}
        }
    }
    out
}

/// What a `TRAP_WINDOW_WORK` item owes; `None` for any other item.
pub fn owed_window_of(resume: &Resume) -> Option<OwedWindow> {
    if resume.hook != TRAP_WINDOW_WORK {
        return None;
    }
    let event = window_event_of(&resume.data)?;
    let mark = resume
        .data
        .get("mark")
        .and_then(Value::as_u64)
        .and_then(|mark| u32::try_from(mark).ok());
    Some(OwedWindow {
        event,
        owed: owed_traps_of(&resume.data),
        controllers: Some(trap_controllers_of(resume.data.get("controllers"))),
        mark,
    })
}

/// Park the rest of the window (R113) at `state.work_cursor`: behind anything a trap's own effects parked,
/// ahead of everything else still owed. R117: called as the window pauses, never earlier, so a `settle`
/// inside a trap's effects cannot take the window's own traps.
fn owe_window(
    sink: &mut EngineSink<'_>,
    event: &GameEvent,
    owed: &[String],
    controllers: &TrapControllers,
    mark: u32,
) {
    if owed.is_empty() {
        return;
    }
    let mut kept: IndexMap<String, Value> = IndexMap::new();
    for id in owed {
        if let Some(player) = controllers.get(id) {
            kept.insert(id.clone(), Value::String(player.as_str().to_string()));
        }
    }
    let mut data: IndexMap<String, Value> = IndexMap::new();
    data.insert(
        "event".to_string(),
        serde_json::to_value(event).expect("an event is plain JSON (§10.1)"),
    );
    data.insert(
        "owed".to_string(),
        Value::Array(owed.iter().map(|id| Value::String(id.clone())).collect()),
    );
    data.insert(
        "controllers".to_string(),
        Value::Object(kept.into_iter().collect()),
    );
    data.insert("mark".to_string(), Value::from(mark));
    let resume = engine_resume(TRAP_WINDOW_WORK, TRAP_WINDOW_STEP, data);
    // R177: the remainder exists only when an owed trap watches the event, which for a face-down one only its
    // controller knows (R33), so it takes no number.
    crate::work::owe_unnumbered(sink, resume, None);
}

/// §2.2, R62: the end-of-turn trap window, after the end-of-turn triggers and before the delayed effects,
/// both sides in R68 order (ending player's first), each token its controller's (R52). A prompt stops the
/// window, the traps yet to see the event owed in state (not a fired Field Trap, R100).
pub fn run_trap_window(sink: &mut EngineSink<'_>, event: &GameEvent) -> TrapDispatch {
    if sink.state.result.is_some() {
        return TrapDispatch {
            fired: Vec::new(),
            paused: true,
        };
    }
    let matches = traps_watching(sink.state, event);
    // R212: each trap answers for its controller now, even if an earlier trap of the window steals it.
    let controllers = controllers_of(&matches, None);
    let mark = crate::stays::exit_mark(sink.state);

    // A prompt already open means the window delivered nothing: every matched trap is owed the event, or the
    // window is lost.
    if sink.state.pending.is_some() {
        let owed: Vec<String> = matches
            .iter()
            .map(|trap_match| trap_match.trap.id.clone())
            .collect();
        owe_window(sink, event, &owed, &controllers, mark);
        return TrapDispatch {
            fired: Vec::new(),
            paused: true,
        };
    }

    let run = dispatch(sink, event, &matches, mark, &controllers);
    if sink.state.result.is_none() {
        owe_window(sink, event, &run.owed, &controllers, mark);
    }
    TrapDispatch {
        fired: run.fired,
        paused: run.paused,
    }
}

/// Finish a window a prompt interrupted. The owed list keeps a fired Field Trap from firing twice (§5.1, R33,
/// R100); the board is re-read only to drop a trap that left the field (R61).
fn resume_window(sink: &mut EngineSink<'_>, parked: OwedWindow) {
    let OwedWindow {
        event,
        owed,
        controllers,
        mark,
    } = parked;
    let watching = traps_watching(sink.state, &event);
    // The owed list's order, not a fresh scan's: R68's sides follow `state.active`; the window's was fixed at
    // opening (R62).
    let matches: Vec<TrapMatch> = owed
        .iter()
        .filter_map(|id| {
            watching
                .iter()
                .find(|candidate| candidate.trap.id == *id)
                .cloned()
        })
        .collect();
    let controllers = controllers.unwrap_or_default();
    let mark = mark.unwrap_or_else(|| crate::stays::exit_mark(sink.state));
    let run = dispatch(sink, &event, &matches, mark, &controllers);
    if sink.state.result.is_none() {
        owe_window(sink, &event, &run.owed, &controllers, mark);
    }
}

/// `work.rs`'s arm for a parked window (`"@trapWindow"`), continued where it stopped (R113).
pub fn run_owed_window(sink: &mut EngineSink<'_>, item: &WorkItem) {
    let Some(parked) = owed_window_of(&item.resume) else {
        return;
    };
    resume_window(sink, parked);
}
