//! The trigger registry, queue and resolution loop of SPEC §10.3, in R68's order (BUILD M3-T2):
//!
//! 1. The registry, by hook and zone (R153): `handTriggers` in a hand, `graveyardTriggers` (B5 E26) and
//!    §5.1's end-of-turn return (R68), `deckTriggers` in a library (R464); nothing in exile, resolving or
//!    dormant (§3.2, R13).
//! 2. Both queues live in state, outliving the sink across a prompt (§9.3); a trigger runs off its captured
//!    event after R78's reset, bar Death (R89). R68's order: active side first, then unit lanes, backrow,
//!    hand, library (R464: by creation), graveyard. Traps fire on dispatch, never queued (§10.3, R100). Owed
//!    work parks on `state.work`, drained first (R113).
//! 3. `settle`: collect, run owed work, dispatch one event, state check, apply one trigger, until all is
//!    empty and no prompt is open. R59 by construction: no check inside one effect or event batch.
//!
//! A prompt stops the loop with all owed in state; `answer` runs `prompts::answer_prompt` then `settle`
//! (§9.3, §10.6). `prompts.rs` matches the `"@triggerCry"` key (B5 E13, R122, SURFACE
//! §6.6). Events are told apart by position in one `Frontier` (SURFACE §3).

use indexmap::{IndexMap, IndexSet};
use serde_json::{Value, json};

use crate::config::{BACKROW_ZONES, CAST_ON_DRAW_CHAIN_CAP, LIBRARY_CAP, UNIT_ZONES};
use crate::resolve::HookName;
use crate::script::{EngineSink, Script, TriggerDef};
use crate::state::{
    CardInstance, DispatchItem, GameState, QueuedTrigger, Resume, active_first, find_instance,
};
use crate::stays::LaterMoves;
use crate::texts::Feature;
use crate::traps::{
    ImmediateDispatch, arrived_during_play, is_trap_type, is_trap_window_event, offer_event_to_traps,
    resume_event_to_traps, trap_controllers_of,
};
use crate::wire::{
    ActionType, GameEvent, GameEventType, HookKind, KeywordKind, PLAYER_IDS, PlayerId, Row, Zone, ZoneName,
};
use crate::work::engine_resume;

/// The zones a card can hold a trigger from (§10.3; `library`: B5 E26, R464).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TriggerZone {
    Field,
    Backrow,
    Hand,
    Library,
    Graveyard,
}

impl TriggerZone {
    /// The literal a queue entry's data carries.
    pub fn as_str(self) -> &'static str {
        match self {
            TriggerZone::Field => "field",
            TriggerZone::Backrow => "backrow",
            TriggerZone::Hand => "hand",
            TriggerZone::Library => "library",
            TriggerZone::Graveyard => "graveyard",
        }
    }
}

/// One card that can answer, with the triggers its current zone registers.
#[derive(Clone)]
pub struct TriggerHolder {
    pub card: CardInstance,
    /// Its side: a stolen trap answers for its new controller (R33).
    pub controller: PlayerId,
    pub zone: TriggerZone,
    /// A backrow Trap or Field Trap: fired by `traps.rs`, never queued (§10.3).
    pub is_trap: bool,
    /// The event triggers this zone registers.
    pub triggers: Vec<TriggerDef>,
    /// The running face, for the hook registry (§5.2).
    pub script: crate::scripts::ScriptRef,
}

/// Every hook a script can register, in the registry's key order (BUILD M3-T2).
pub const TRIGGER_HOOKS: &[HookName] = &[
    HookName::Cry,
    HookName::Death,
    HookName::StartOfGame,
    HookName::StartOfTurn,
    HookName::StartOfOpponentTurn,
    HookName::EndOfTurn,
    HookName::Activate,
    HookName::OnPlayHook,
];

/// The `hook` of an event owed to the traps, the one entry that is no card's trigger.
pub const OWED_TO_TRAPS: &str = "@traps";

/// MD-B22, R946: a lane watcher's entry `hook` (Meditative #98, Radiant face).
pub const LANE_WATCH: &str = "@laneWatch";

/// R1863000: a play watcher's entry `hook` (Stinkyscape #44).
pub const PLAY_WATCH: &str = "@playWatch";

/// R1882004: a death watcher's entry `hook` (Stinkyscape #150, entry 8).
pub const DEATH_WATCH: &str = "@deathWatch";
/// R7783003.
pub const DISENCHANT_WATCH: &str = "@disenchantWatch";

/// R3570004: a launch watcher's entry `hook` (Stinkyscape+ #142, entry 8).
pub const LAUNCH_WATCH: &str = "@launchWatch";

pub const CRIT_WATCH: &str = "@critWatch";

/// R5237000: a summon watcher's entry `hook` (FvH #4).
pub const SUMMON_WATCH: &str = "@summonWatch";

/// R3536000, R3536003: the `hook` of each queued Evolve-text run past the inline one, so a prompt pauses the
/// queue.
pub const EVOLVE_RUN: &str = "@evolve";

/// How many passes `settle` makes before the board is stuck (§10.3); each resolves something, so this holds
/// every trigger one action can set off (R58): #95 draws up to LIBRARY_CAP cards, each casting up to
/// CAST_ON_DRAW_CHAIN_CAP, each a play (R70) every permanent on either side may answer (#33 Unstable Clone
/// Machine).
pub const SETTLE_PASS_CAP: usize =
    (LIBRARY_CAP * CAST_ON_DRAW_CHAIN_CAP * (UNIT_ZONES + BACKROW_ZONES)) as usize * PLAYER_IDS.len();

// R3925000: the loop cap trips before `SETTLE_PASS_CAP`'s panic.
const _: () = assert!(crate::config::RESOLUTION_EVENT_CAP < SETTLE_PASS_CAP);

// 1. The registry.

/// A Trap or Field Trap by its face (B2.7), not `faces::card_type_of`: an animated one in a unit zone still
/// fires as a trap (R383).
fn is_trap_card(state: &GameState, card: &CardInstance) -> bool {
    is_trap_type(state, card)
}

/// §10.3: which list a card's zone registers (B5 E26).
fn registered_triggers(script: &Script, zone: TriggerZone) -> &[TriggerDef] {
    match zone {
        TriggerZone::Hand => &script.hand_triggers,
        TriggerZone::Library => &script.deck_triggers,
        TriggerZone::Graveyard => &script.graveyard_triggers,
        TriggerZone::Field | TriggerZone::Backrow => &script.triggers,
    }
}

/// R153: a graveyard card answers only §5.1's end-of-turn return.
const GRAVEYARD_HOOK: HookName = HookName::EndOfTurn;

/// §5.1, R68: an "End of turn: add this back to your hand" spell answers from the graveyard only the turn it
/// was played; R155's flag (§10.5 step 7) is the gate, as a turn log cannot tell it from a dead Unit's hook.
/// Nothing else there registers (R153).
fn flagged_for_return(card: &CardInstance) -> bool {
    card.return_to_hand_at_end_of_turn == Some(true)
}

/// R153: whether a holder's zone registers this hook (field and backrow all, hand none, graveyard the
/// end-of-turn return); others have no holder (§3.2, R13).
fn zone_registers_hook(_state: &GameState, holder: &TriggerHolder, hook: HookName) -> bool {
    zone_registers_hook_in(holder.zone, &holder.card, hook)
}

/// R1020, R2226000: fused trap text never fires in a unit zone: queued, it would answer every event its
/// `when` admits (R2271000), unarmed and unspent.
fn is_fused_trap_text_in_unit_zone(
    state: &GameState,
    card: &CardInstance,
    zone: TriggerZone,
    trigger: &TriggerDef,
) -> bool {
    zone == TriggerZone::Field
        && crate::subsystems::fuse::is_trap_ingredient_trigger(
            state,
            crate::subsystems::unit_text::text_def_of(card).0,
            &trigger.id,
        )
        && !is_trap_card(state, card)
}

/// `zone_registers_hook` for a card in `zone`, before its holder is built.
fn zone_registers_hook_in(zone: TriggerZone, card: &CardInstance, hook: HookName) -> bool {
    if zone == TriggerZone::Hand || zone == TriggerZone::Library {
        return false;
    }
    if zone == TriggerZone::Graveyard {
        return hook == GRAVEYARD_HOOK && flagged_for_return(card);
    }
    true
}

fn holder_of(
    state: &GameState,
    card: &CardInstance,
    zone: TriggerZone,
    controller: PlayerId,
) -> TriggerHolder {
    let script = crate::scripts::script_of(state, card);
    // R383: an animated Field Trap in a unit zone is a trap too, never queued.
    let is_trap = (zone == TriggerZone::Backrow || zone == TriggerZone::Field) && is_trap_card(state, card);
    // R671: enchantments may grant a hand card an unprinted hand trigger.
    let triggers: Vec<TriggerDef> = if zone == TriggerZone::Hand {
        crate::hand_growth::with_hand_growth(
            state,
            card,
            crate::book_swap::granted_hand_triggers(card, registered_triggers(&script, zone)),
        )
    } else {
        registered_triggers(&script, zone)
            .iter()
            .filter(|trigger| !is_fused_trap_text_in_unit_zone(state, card, zone, trigger))
            .cloned()
            .collect()
    };
    TriggerHolder {
        card: card.clone(),
        controller,
        zone,
        is_trap,
        triggers,
        script,
    }
}

/// `c17` → 17, an instance's place in creation order; anything else sorts last.
fn creation_number(id: &str) -> i64 {
    match id.strip_prefix('c') {
        Some(digits) if !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()) => {
            digits.parse::<i64>().unwrap_or(i64::MAX)
        }
        _ => i64::MAX,
    }
}

/// Oldest first: library order is hidden, and a walk must read alike in every seat's view (§9.1, R223).
fn sort_in_creation_order(cards: &mut Vec<&CardInstance>) {
    // Stable (SURFACE §4.4.1).
    cards.sort_by(|a, b| {
        creation_number(&a.id)
            .cmp(&creation_number(&b.id))
            .then_with(|| a.id.cmp(&b.id))
    });
}

/// The cards of `player`'s library that `keep` takes, oldest first.
pub(crate) fn library_in_creation_order(
    state: &GameState,
    player: PlayerId,
    keep: impl Fn(&CardInstance) -> bool,
) -> Vec<&CardInstance> {
    let mut cards: Vec<&CardInstance> = state.players[player]
        .library
        .iter()
        .filter(|card| keep(card))
        .collect();
    sort_in_creation_order(&mut cards);
    cards
}

/// B5 E26, R464: a library's `deckTriggers` holders, in creation order, never the library's order, hidden
/// from both players (§9.1, R223).
fn library_holders(state: &GameState, player: PlayerId) -> Vec<&CardInstance> {
    if !state.may_have(Feature::deck_triggers) {
        return Vec::new();
    }
    let mut cards: Vec<&CardInstance> = state.players[player]
        .library
        .iter()
        .filter(|card| crate::scripts::declares(state, card, Feature::deck_triggers))
        .collect();
    sort_in_creation_order(&mut cards);
    cards
}

/// One side's trigger holders and zones, in R68's within-a-side order.
fn holder_sites(state: &GameState, player: PlayerId) -> Vec<(&CardInstance, TriggerZone)> {
    let side = &state.players[player];
    let mut out = field_sites(state, player);
    for card in &side.hand {
        out.push((card, TriggerZone::Hand));
    }
    for card in library_holders(state, player) {
        out.push((card, TriggerZone::Library));
    }
    for card in &side.graveyard {
        out.push((card, TriggerZone::Graveyard));
    }
    out
}

/// `holder_sites`' first part: the units, then the backrow, each with its Two-Man rears last (R10343020).
fn field_sites(state: &GameState, player: PlayerId) -> Vec<(&CardInstance, TriggerZone)> {
    let mut out: Vec<(&CardInstance, TriggerZone)> = Vec::new();
    for card in crate::zones::acting_units_of(state, player) {
        out.push((card, TriggerZone::Field));
    }
    for card in crate::zones::backrow_and_lying_of(state, player)
        .into_iter()
        .chain(crate::zones::rear_cards_of(state, player))
    {
        // R1081000: a backrow Unit is already a holder above. R3556000: a Dormant Field Spell's triggers are
        // off (R1839000).
        if !crate::zones::is_standing_unit(state, card) && !crate::slumber::is_slumbering(card) {
            out.push((card, TriggerZone::Backrow));
        }
    }
    out
}

/// `cards_in_trigger_order` filtered by `keep`, building only the holders kept.
fn holders_where(state: &GameState, keep: impl Fn(&CardInstance, TriggerZone) -> bool) -> Vec<TriggerHolder> {
    let mut out: Vec<TriggerHolder> = Vec::new();
    for player in active_first(state) {
        for (card, zone) in holder_sites(state, player) {
            if keep(card, zone) {
                out.push(holder_of(state, card, zone, player));
            }
        }
    }
    out
}

/// Whether a hand card may answer by more than its text prints.
fn granted_in_hand(state: &GameState, card: &CardInstance) -> bool {
    crate::effects::transform::book_swap_source_of(card).is_some()
        || crate::trace::grants_trace(card)
        || crate::scripts::declares(state, card, Feature::hand_growth)
}

/// Whether `triggers_on_event` finds any, without building the holder.
fn registers_trigger_on(
    state: &GameState,
    card: &CardInstance,
    zone: TriggerZone,
    event_type: GameEventType,
) -> bool {
    if !crate::scripts::prints_answer(state, card, zone, event_type)
        && !(zone == TriggerZone::Hand && granted_in_hand(state, card))
    {
        return false;
    }
    let script = crate::scripts::script_of(state, card);
    let printed = registered_triggers(&script, zone);
    let wakes = |def: &TriggerDef| {
        def.on.contains(&event_type) && !is_fused_trap_text_in_unit_zone(state, card, zone, def)
    };
    if zone == TriggerZone::Hand {
        crate::hand_growth::with_hand_growth(
            state,
            card,
            crate::book_swap::granted_hand_triggers(card, printed),
        )
        .iter()
        .any(wakes)
    } else {
        printed.iter().any(wakes)
    }
}

/// Every holder with a trigger on `event_type`, traps included, in R68's order.
pub fn holders_answering(state: &GameState, event_type: GameEventType) -> Vec<TriggerHolder> {
    let mut out: Vec<TriggerHolder> = Vec::new();
    let [on_field, in_library, in_graveyard] =
        [TriggerZone::Field, TriggerZone::Library, TriggerZone::Graveyard]
            .map(|zone| state.may_answer(zone, event_type));
    for player in active_first(state) {
        let side = &state.players[player];
        let mut offer = |card: &CardInstance, zone: TriggerZone| {
            if registers_trigger_on(state, card, zone, event_type) {
                out.push(holder_of(state, card, zone, player));
            }
        };
        if on_field {
            for (card, zone) in field_sites(state, player) {
                offer(card, zone);
            }
        }
        for card in &side.hand {
            offer(card, TriggerZone::Hand);
        }
        if in_library {
            for card in library_holders(state, player) {
                offer(card, TriggerZone::Library);
            }
        }
        if in_graveyard {
            for card in &side.graveyard {
                offer(card, TriggerZone::Graveyard);
            }
        }
    }
    out
}

/// The field's holders `keep` accepts, in R68's order, copying no other card.
pub fn field_holders_where(state: &GameState, keep: impl Fn(&CardInstance) -> bool) -> Vec<TriggerHolder> {
    let mut out: Vec<TriggerHolder> = Vec::new();
    for player in active_first(state) {
        for card in crate::zones::acting_units_of(state, player) {
            if keep(card) {
                out.push(holder_of(state, card, TriggerZone::Field, player));
            }
        }
        for card in crate::zones::slots_of(player, Row::Backrow)
            .into_iter()
            .filter_map(|slot| crate::zones::card_at(state, slot))
            .chain(crate::zones::rear_cards_of(state, player))
        {
            // R3556000: a Dormant Field Spell's triggers are off (R1839000).
            if !crate::zones::is_standing_unit(state, card)
                && !crate::slumber::is_slumbering(card)
                && keep(card)
            {
                out.push(holder_of(state, card, TriggerZone::Backrow, player));
            }
        }
    }
    out
}

/// Every card that could answer, in R68's order, unfiltered.
pub fn cards_in_trigger_order(state: &GameState) -> Vec<TriggerHolder> {
    holders_where(state, |_, _| true)
}

/// The holder a card is now; `None` in exile, resolving, or dormant under a Stack (§3.2, R13). A library card
/// holds deck triggers (B5 E26).
pub fn trigger_holder_for(state: &GameState, card: &CardInstance) -> Option<TriggerHolder> {
    match card.zone {
        Zone::Hand { player } => Some(holder_of(state, card, TriggerZone::Hand, player)),
        Zone::Library { player } => Some(holder_of(state, card, TriggerZone::Library, player)),
        Zone::Graveyard { player } => Some(holder_of(state, card, TriggerZone::Graveyard, player)),
        // R1839000: a Dormant card registers nothing; it answers its own `awakened` once awake.
        Zone::Field { .. } if crate::slumber::is_slumbering(card) => None,
        Zone::Field { player, row, .. } => {
            // B5 E21: a card dormant under a backrow pile registers nothing (§3.2, R13, R447); a carried Unit
            // is a unit on the field (R446).
            if row == Row::Backrow && crate::zones::is_carried(state, card) {
                return Some(holder_of(state, card, TriggerZone::Field, player));
            }
            if row == Row::Backrow {
                return if crate::zones::is_buried(state, card) {
                    None
                } else {
                    Some(holder_of(state, card, TriggerZone::Backrow, player))
                };
            }
            if crate::zones::is_buried(state, card) {
                return None;
            }
            Some(holder_of(state, card, TriggerZone::Field, player))
        }
        _ => None,
    }
}

/// The holder's triggers that wake on this event type.
pub fn triggers_on_event(holder: &TriggerHolder, event_type: GameEventType) -> Vec<TriggerDef> {
    holder
        .triggers
        .iter()
        .filter(|def| def.on.contains(&event_type))
        .cloned()
        .collect()
}

/// The registry by hook, in R68's order: every card whose zone answers (R153, R68). `only`: one controller,
/// as turn hooks fire on their controller's turn (§6.2).
pub fn trigger_holders_with_hook(
    state: &GameState,
    hook: HookName,
    only: Option<PlayerId>,
) -> Vec<TriggerHolder> {
    let carries = |card: &CardInstance, zone: TriggerZone| {
        zone_registers_hook_in(zone, card, hook)
            && (crate::scripts::script_of(state, card)
                .hook_named(hook.as_str())
                .is_some()
                // R5237006: or a granted End of turn on a field card.
                || granted_end_of_turn(hook, zone, card))
    };
    match only {
        None => holders_where(state, carries),
        Some(player) => holder_sites(state, player)
            .into_iter()
            .filter(|&(card, zone)| carries(card, zone))
            .map(|(card, zone)| holder_of(state, card, zone, player))
            .collect(),
    }
}

/// R5237006 (FvH #79): whether `card` runs a granted End of turn (that hook, on the field, an EndOfTurn
/// grant).
fn granted_end_of_turn(hook: HookName, zone: TriggerZone, card: &CardInstance) -> bool {
    hook == HookName::EndOfTurn
        && matches!(zone, TriggerZone::Field | TriggerZone::Backrow)
        && crate::grants::has_end_of_turn_grant(card)
}

// 2. The queue.

/// A queued entry's resume `step`, unread: entries re-enter by trigger id or hook name.
const TRIGGER_STEP: &str = "trigger";

/// `state.next_seq` numbers queue entries, modifiers, delayed effects and parked work: one deterministic
/// counter, R68's creation order. R177: a hidden card's entry (B5 E26, R464) borrows it unmoved, lest both
/// seats read (R169) what a hand holds (R11).
fn next_entry_id(state: &mut GameState, hidden: bool, prefix: &str) -> (String, u32) {
    let seq = state.next_seq;
    if hidden {
        return (format!("{prefix}{seq}.{}", state.trigger_queue.len()), seq);
    }
    state.next_seq += 1;
    (format!("t{seq}"), seq)
}

/// The event a queue entry captured; `None` for a hook entry.
pub fn event_of_queued(entry: &QueuedTrigger) -> Option<GameEvent> {
    let captured = entry.resume.data.get("event")?;
    if !captured.is_object() {
        return None;
    }
    if !captured.get("type").is_some_and(Value::is_string) {
        return None;
    }
    serde_json::from_value::<GameEvent>(captured.clone()).ok()
}

fn owed_traps_of(entry: &QueuedTrigger) -> Vec<String> {
    match entry.resume.data.get("owed").and_then(Value::as_array) {
        Some(owed) => owed
            .iter()
            .filter_map(|id| id.as_str().map(str::to_string))
            .collect(),
        None => Vec::new(),
    }
}

/// The field's departures (`stays::exit_mark`) when an owed entry's dispatch began.
fn owed_mark_of(state: &GameState, entry: &QueuedTrigger) -> u32 {
    entry
        .resume
        .data
        .get("exitsFrom")
        .and_then(Value::as_u64)
        .and_then(|mark| u32::try_from(mark).ok())
        .unwrap_or_else(|| crate::stays::exit_mark(state))
}

fn player_value(player: PlayerId) -> Value {
    Value::String(player.as_str().to_string())
}

/// Append a card's trigger behind everything queued (R68). R174, R212: the entry carries its event's stays,
/// so a card since killed or Reborn (R59) leaves it nothing to land on (R83); board reads date from its run's
/// start.
pub fn queue_trigger(
    sink: &mut EngineSink<'_>,
    holder: &TriggerHolder,
    def: &TriggerDef,
    event: &GameEvent,
) -> QueuedTrigger {
    let hidden = holder.zone == TriggerZone::Hand || holder.zone == TriggerZone::Library;
    let (id, seq) = next_entry_id(sink.state, hidden, "h");
    // A `RunMarks { eventStay }`, as JSON.
    let stay = crate::stays::event_stay_of(sink.state, event);
    let marks =
        json!({ "eventStay": serde_json::to_value(&stay).expect("an event stay is plain JSON (§10.1)") });
    let mut data: IndexMap<String, Value> = IndexMap::new();
    data.insert(
        "event".to_string(),
        serde_json::to_value(event).expect("an event is plain JSON (§10.1)"),
    );
    data.insert(
        "zone".to_string(),
        Value::String(holder.zone.as_str().to_string()),
    );
    data.insert("controller".to_string(), player_value(holder.controller));
    // R1864003: `traded` names no card (R1838001), so its trigger gets the card the Trade decked, which only
    // the queue holds.
    if matches!(event, GameEvent::Traded { .. })
        && let Some(traded) = crate::trade::traded_card_after(sink.state)
    {
        data.insert(crate::trade::TRADED_ID_KEY.to_string(), Value::String(traded));
    }
    data.insert(crate::work::RUN_MARKS_KEY.to_string(), marks);
    // R8517000: the latest event, until the dispatch names the one that queued it.
    crate::causes::note_trigger(sink, seq, None);
    let entry = QueuedTrigger {
        id,
        seq,
        instance_id: holder.card.id.clone(),
        hook: def.id.clone(),
        resume: Resume {
            // R1850000: a copier's trigger is the copied text's, re-entered under that definition.
            def_id: crate::subsystems::unit_text::text_def_of(&holder.card)
                .0
                .to_string(),
            hook: def.id.clone(),
            step: TRIGGER_STEP.to_string(),
            radiant: crate::subsystems::unit_text::text_def_of(&holder.card).1,
            instance_id: Some(holder.card.id.clone()),
            data,
        },
    };
    sink.state.trigger_queue.push(entry.clone());
    entry
}

/// Append a card's hook. §6.2, R62: turn hooks resolve in queue order, a state check between each (R59).
/// R177: a face-down trap's hook (Classic #65) is hidden too.
pub fn queue_hook(sink: &mut EngineSink<'_>, holder: &TriggerHolder, hook: HookName) -> QueuedTrigger {
    let hidden =
        holder.zone == TriggerZone::Backrow && crate::preview::is_face_down(sink.state, &holder.card);
    let (id, seq) = next_entry_id(sink.state, hidden, "h");
    let mut data: IndexMap<String, Value> = IndexMap::new();
    data.insert(
        "zone".to_string(),
        Value::String(holder.zone.as_str().to_string()),
    );
    data.insert("controller".to_string(), player_value(holder.controller));
    // R8517000
    crate::causes::note_trigger(sink, seq, None);
    let entry = QueuedTrigger {
        id,
        seq,
        instance_id: holder.card.id.clone(),
        hook: hook.as_str().to_string(),
        resume: Resume {
            def_id: crate::subsystems::unit_text::text_def_of(&holder.card)
                .0
                .to_string(),
            hook: hook.as_str().to_string(),
            step: TRIGGER_STEP.to_string(),
            radiant: crate::subsystems::unit_text::text_def_of(&holder.card).1,
            instance_id: Some(holder.card.id.clone()),
            data,
        },
    };
    sink.state.trigger_queue.push(entry.clone());
    entry
}

/// R3558007: a queued deck cast's hook (`castFromDeckWhen`), hidden like a library card (R177, §9.1).
pub const DECK_CAST: &str = "@deckCast";

/// R3558007: queue one deck cast of `card`, answered for its owner (R453).
pub fn queue_deck_cast(sink: &mut EngineSink<'_>, card: &CardInstance) {
    let (id, seq) = next_entry_id(sink.state, true, "h");
    let mut data: IndexMap<String, Value> = IndexMap::new();
    data.insert("controller".to_string(), player_value(card.owner));
    let (def_id, radiant) = crate::subsystems::unit_text::text_def_of(card);
    sink.state.trigger_queue.push(QueuedTrigger {
        id,
        seq,
        instance_id: card.id.clone(),
        hook: DECK_CAST.to_string(),
        resume: Resume {
            def_id: def_id.to_string(),
            hook: DECK_CAST.to_string(),
            step: TRIGGER_STEP.to_string(),
            radiant,
            instance_id: Some(card.id.clone()),
            data,
        },
    });
}

/// R5865010: queue a Cast on Discard behind everything queued (R68).
pub fn queue_discard_cast(sink: &mut EngineSink<'_>, card: &CardInstance) -> QueuedTrigger {
    let (id, seq) = next_entry_id(sink.state, false, "t");
    let mut data: IndexMap<String, Value> = IndexMap::new();
    data.insert("controller".to_string(), player_value(card.owner));
    let (def_id, radiant) = crate::subsystems::unit_text::text_def_of(card);
    let hook = crate::discard_cast::DISCARD_CAST.to_string();
    let entry = QueuedTrigger {
        id,
        seq,
        instance_id: card.id.clone(),
        hook: hook.clone(),
        resume: Resume {
            def_id: def_id.to_string(),
            hook,
            step: TRIGGER_STEP.to_string(),
            radiant,
            instance_id: Some(card.id.clone()),
            data,
        },
    };
    sink.state.trigger_queue.push(entry.clone());
    entry
}

/// R5865313: queue a delayed effect brought forward to now (`hasten::HASTENED`), behind what is queued.
pub fn queue_hastened(sink: &mut EngineSink<'_>, delayed: &crate::state::DelayedEffect) {
    let (id, seq) = next_entry_id(sink.state, false, "t");
    let mut data: IndexMap<String, Value> = IndexMap::new();
    data.insert(
        crate::hasten::DELAYED_ID_KEY.to_string(),
        Value::String(delayed.id.clone()),
    );
    let hook = crate::hasten::HASTENED.to_string();
    sink.state.trigger_queue.push(QueuedTrigger {
        id,
        seq,
        instance_id: delayed.resume.instance_id.clone().unwrap_or_default(),
        hook: hook.clone(),
        resume: Resume {
            hook,
            step: TRIGGER_STEP.to_string(),
            data,
            ..delayed.resume.clone()
        },
    });
}

/// R3536000, R3536003: queue one more run of an evolved card's Evolve text, from its text face now.
pub fn queue_evolve_run(sink: &mut EngineSink<'_>, card: &CardInstance) {
    let (id, seq) = next_entry_id(sink.state, false, "e");
    let mut data: IndexMap<String, Value> = IndexMap::new();
    data.insert("controller".to_string(), player_value(card.controller));
    let (def_id, radiant) = crate::subsystems::unit_text::text_def_of(card);
    sink.state.trigger_queue.push(QueuedTrigger {
        id,
        seq,
        instance_id: card.id.clone(),
        hook: EVOLVE_RUN.to_string(),
        resume: Resume {
            def_id: def_id.to_string(),
            hook: EVOLVE_RUN.to_string(),
            step: TRIGGER_STEP.to_string(),
            radiant,
            instance_id: Some(card.id.clone()),
            data,
        },
    });
}

/// R3536000: run a queued Evolve-text run on the card now, if still evolved on the field or in a graveyard
/// (R3536001's Temporary discard); else it fizzles.
fn run_evolve_entry(sink: &mut EngineSink<'_>, entry: &QueuedTrigger) {
    let Some(card) = find_instance(sink.state, &entry.instance_id).cloned() else {
        return;
    };
    if card.evolved != Some(true) {
        return;
    }
    if !crate::zones::acts_on_field(sink.state, &card) && card.zone.z() != ZoneName::Graveyard {
        return;
    }
    crate::prompts::run_evolve(sink, &card, card.controller);
}

/// Queue one hook across the board in R68's order (§6.2, R62) for the caller's `settle`.
///
/// R820, R821 (Meditative #9): a turn-hook multiplier runs a player's own turn hooks 1 + N times (N read at
/// queueing, each copy re-read as it pops, R153), never C #62's opponent's-turn start, delayed effects or the
/// trap window (R62).
pub fn queue_hooks_in_trigger_order(
    sink: &mut EngineSink<'_>,
    hook: HookName,
    only: Option<PlayerId>,
) -> Vec<QueuedTrigger> {
    let copies = match (hook, only) {
        (HookName::StartOfTurn | HookName::EndOfTurn, Some(player)) => {
            1 + crate::multipliers::extra_runs(sink.state, player, crate::multipliers::Multiplied::TurnHooks)
                .max(0) as usize
        }
        _ => 1,
    };
    let holders = trigger_holders_with_hook(sink.state, hook, only);
    let mut queued: Vec<QueuedTrigger> = Vec::new();
    for holder in &holders {
        for _ in 0..copies {
            queued.push(queue_hook(sink, holder, hook));
        }
    }
    queued
}

/// R7770001 (VG #149, #189): at the end of `player`'s turn, after their own End of turn hooks, queue the End
/// of turn of each card on another side's field or backrow whose text runs it at the end of either player's
/// turn (`StaticFlags.end_of_each_turn`), in R68's order, once each: "your End of turn effects trigger twice"
/// (`Multiplied::TurnHooks`) reads its own player's turn only.
pub fn queue_each_turn_hooks(sink: &mut EngineSink<'_>, player: PlayerId) -> Vec<QueuedTrigger> {
    let hook = HookName::EndOfTurn;
    let holders: Vec<TriggerHolder> = PLAYER_IDS
        .into_iter()
        .filter(|&other| other != player)
        .flat_map(|other| {
            holder_sites(sink.state, other)
                .into_iter()
                .filter(|&(card, zone)| {
                    matches!(zone, TriggerZone::Field | TriggerZone::Backrow)
                        && crate::scripts::flags_of(sink.state, card).end_of_each_turn == Some(true)
                        && zone_registers_hook_in(zone, card, hook)
                        && crate::scripts::script_of(sink.state, card)
                            .hook_named(hook.as_str())
                            .is_some()
                })
                .map(|(card, zone)| holder_of(sink.state, card, zone, other))
                .collect::<Vec<_>>()
        })
        .collect();
    holders
        .iter()
        .map(|holder| queue_hook(sink, holder, hook))
        .collect()
}

/// The `hook` of an entry queueing a player's next round of end-of-turn hooks (R824). No trigger id starts
/// with `@`.
pub const TURN_HOOKS_ROUND: &str = "@turnHooksRound";

/// Where a round entry keeps how many rounds remain after the one it queues.
const ROUNDS_LEFT_KEY: &str = "roundsLeft";

/// R824 (Meditative #12): "trigger your End of turn effects" `rounds` times: each round queues `player`'s
/// end-of-turn hooks as §2.2 would (R68, R821), nothing else (R62). Each round's entry in R68's queue queues
/// the next as it pops; waiting for an empty queue would hang a forced attack's playout.
pub fn queue_turn_hook_rounds(sink: &mut EngineSink<'_>, player: PlayerId, rounds: i32) {
    if rounds <= 0 {
        return;
    }
    queue_hooks_in_trigger_order(sink, HookName::EndOfTurn, Some(player));
    if rounds == 1 {
        return;
    }
    let (id, seq) = next_entry_id(sink.state, false, "t");
    let mut data: IndexMap<String, Value> = IndexMap::new();
    data.insert("controller".to_string(), player_value(player));
    data.insert(ROUNDS_LEFT_KEY.to_string(), Value::from(rounds - 1));
    sink.state.trigger_queue.push(QueuedTrigger {
        id,
        seq,
        instance_id: String::new(),
        hook: TURN_HOOKS_ROUND.to_string(),
        resume: engine_resume(TURN_HOOKS_ROUND, TRIGGER_STEP, data),
    });
}

/// A round entry popping (R824): queue its player's next round.
fn run_turn_hooks_round(sink: &mut EngineSink<'_>, entry: &QueuedTrigger) {
    let queued_for = entry.resume.data.get("controller").and_then(Value::as_str);
    let Some(player) = PLAYER_IDS
        .into_iter()
        .find(|player| Some(player.as_str()) == queued_for)
    else {
        return;
    };
    let rounds = entry
        .resume
        .data
        .get(ROUNDS_LEFT_KEY)
        .and_then(Value::as_i64)
        .map_or(0, |rounds| rounds.clamp(0, i64::from(i32::MAX)) as i32);
    queue_turn_hook_rounds(sink, player, rounds);
}

/// Queue one hook across the board and resolve it, in R68's order (§6.2, R62, R59).
pub fn run_hooks_in_trigger_order(sink: &mut SettleSink<'_>, hook: HookName, only: Option<PlayerId>) {
    queue_hooks_in_trigger_order(sink, hook, only);
    settle(sink, SettleOptions::default());
}

/// Park an event the traps have not finished: `owed` names those yet to see it, so a resume neither re-fires
/// one nor wakes a Field Trap twice (§5.1). It precedes queued card triggers: a trap is a response (§10.3).
fn owed_to_traps(
    sink: &mut EngineSink<'_>,
    event: &GameEvent,
    run: &ImmediateDispatch,
) -> Option<QueuedTrigger> {
    if run.owed.is_empty() {
        return None;
    }
    let mut controllers: serde_json::Map<String, Value> = serde_json::Map::new();
    for id in &run.owed {
        if let Some(player) = run.controllers.get(id) {
            controllers.insert(id.clone(), player_value(*player));
        }
    }
    // R177: face-down traps only their controller reads (R33) decide this entry, so it takes no modifier-id
    // number.
    let (id, seq) = next_entry_id(sink.state, true, "o");
    let mut data: IndexMap<String, Value> = IndexMap::new();
    data.insert(
        "event".to_string(),
        serde_json::to_value(event).expect("an event is plain JSON (§10.1)"),
    );
    data.insert(
        "owed".to_string(),
        Value::Array(run.owed.iter().map(|id| Value::String(id.clone())).collect()),
    );
    data.insert("exitsFrom".to_string(), Value::from(run.mark));
    data.insert("controllers".to_string(), Value::Object(controllers));
    let entry = QueuedTrigger {
        id,
        seq,
        instance_id: String::new(),
        hook: OWED_TO_TRAPS.to_string(),
        resume: engine_resume(OWED_TO_TRAPS, TRIGGER_STEP, data),
    };
    let queue = &mut sink.state.trigger_queue;
    match queue.iter().position(|queued| queued.hook != OWED_TO_TRAPS) {
        None => queue.push(entry.clone()),
        Some(at) => queue.insert(at, entry.clone()),
    }
    Some(entry)
}

/// §10.3 step C: the traps see the event first, firing to completion; a prompt for a trap's owner stops the
/// dispatch (BUILD M3-T2), the rest parking in order, a decliner having looked (R99). `turnEnded` is R62's
/// `traps::run_trap_window`'s.
fn offer_to_traps(sink: &mut EngineSink<'_>, event: &GameEvent, at: Option<usize>) -> Option<QueuedTrigger> {
    if is_trap_window_event(event) {
        return None;
    }
    // R212: the board as the event found it, read off the later events.
    let run = offer_event_to_traps(sink, event, &|seen: &EngineSink<'_>| {
        crate::stays::moves_in(&events_after_dispatched(seen, at), Some(&*seen.state))
    });
    if sink.state.result.is_some() {
        return None;
    }
    sink.state.pending.as_ref()?;
    owed_to_traps(sink, event, &run)
}

/// Finish a prompt-interrupted trap dispatch, parking again on another prompt; each trap meets the board as
/// it now stands (R174, R61).
fn run_owed_traps(sink: &mut EngineSink<'_>, event: &GameEvent, entry: &QueuedTrigger) {
    let owed = owed_traps_of(entry);
    let mark = owed_mark_of(sink.state, entry);
    let controllers = trap_controllers_of(entry.resume.data.get("controllers"));
    let run = resume_event_to_traps(sink, event, &owed, mark, &controllers);
    if sink.state.result.is_some() || sink.state.pending.is_none() {
        return;
    }
    owed_to_traps(sink, event, &run);
}

/// R212: the events after the one dispatched: an earlier action's owed items (§9.3), then this action's list
/// after `at`, in emission order (R70, R44, R168). An owed item is this action's when it collected it or a
/// nested `reduce` dispatched it.
fn events_after_dispatched(sink: &EngineSink<'_>, at: Option<usize>) -> Vec<GameEvent> {
    let list: &[GameEvent] = &sink.events[..];
    let frontier = sink.frontier.get();
    let listed = |item: &DispatchItem| -> bool {
        if frontier
            .positions
            .get(&item.seq)
            .is_some_and(|&position| position < list.len())
        {
            return true;
        }
        frontier.elsewhere.iter().any(|&position| {
            list.get(position)
                .is_some_and(|listed| listed.as_rules_read() == item.event)
        })
    };
    let mut out: Vec<GameEvent> = sink
        .state
        .dispatch
        .iter()
        .filter(|item| !listed(item))
        .map(|item| item.event.clone())
        .collect();
    let from = at.map_or(0, |at| at + 1).min(list.len());
    out.extend(list[from..].iter().cloned());
    out
}

/// Offer one event to the traps, then queue the other triggers it wakes in R68's order (§10.3 steps C, D);
/// queueing never pauses, so the frontier may flush whenever a prompt opens.
///
/// R212: the event meets the board as it stood then (§4.5): a card moved since is on a stay that missed it
/// (R174; §8 #89) and answers for its controller then.
pub fn dispatch_event(sink: &mut EngineSink<'_>, event: &GameEvent) -> Vec<QueuedTrigger> {
    let at = sink
        .events
        .iter()
        .position(|listed| listed == event || listed.as_rules_read() == *event);
    dispatch_event_at(sink, &event.as_rules_read(), at)
}

/// R8517000: each entry the event queues answers it (`causes::note_trigger`).
fn dispatch_event_at(sink: &mut EngineSink<'_>, event: &GameEvent, at: Option<usize>) -> Vec<QueuedTrigger> {
    let queued: IndexSet<u32> = sink.state.trigger_queue.iter().map(|entry| entry.seq).collect();
    let woken = dispatch_event_now(sink, event, at);
    let fresh: Vec<u32> = sink
        .state
        .trigger_queue
        .iter()
        .map(|entry| entry.seq)
        .filter(|seq| !queued.contains(seq))
        .collect();
    for seq in fresh {
        crate::causes::note_trigger(sink, seq, at);
    }
    woken
}

fn dispatch_event_now(sink: &mut EngineSink<'_>, event: &GameEvent, at: Option<usize>) -> Vec<QueuedTrigger> {
    // R63: a hit of 0 is a report, answered by nothing; R1361: so is a `damageAbsorbed`, an absorbed fatigue
    // draw's included (R240, R1362).
    if let GameEvent::Damage { amount, .. } = event
        && *amount <= 0
    {
        return Vec::new();
    }
    // R2179002: a cast on draw is no play: nothing answers its `cardPlayed`, but its other events are
    // answered.
    if matches!(
        event,
        GameEvent::CardPlayed {
            on_draw: Some(true),
            ..
        }
    ) {
        return Vec::new();
    }
    // B5 E33, R404: quests count events in loop order before anything answers, so a quest opened later misses
    // this one.
    crate::subsystems::quests::observe_quest_event(sink, event, &|seen: &EngineSink<'_>| {
        events_after_dispatched(seen, at)
    });
    // R9686002: before the traps, which count it.
    crate::play_rules::note_summoned(sink.state, event);
    let mut queued: Vec<QueuedTrigger> = Vec::new();
    if let Some(owed) = offer_to_traps(sink, event, at) {
        queued.push(owed);
    }

    let wakes = event.event_type();
    let mut later: Option<LaterMoves> = None;
    let mut uncovered: Option<Vec<String>> = None;
    // R2396000: a killer answering this kill even once gone, unless it answers below.
    let gone_killer = take_kill_snapshot(sink.state, event);
    let mut killer_answered = false;
    for holder in holders_answering(sink.state, wakes) {
        // §10.3: the traps already had this event.
        if holder.is_trap {
            continue;
        }
        let defs = triggers_on_event(&holder, wakes);
        if defs.is_empty() {
            continue;
        }
        let moves = later.get_or_insert_with(|| {
            crate::stays::moves_in(&events_after_dispatched(&*sink, at), Some(&*sink.state))
        });
        // R862: a card the event sent toward a graveyard is on the stay that move began.
        if moves.moved.contains(&holder.card.id)
            && !crate::stays::stands_where_it_landed(
                event,
                &events_after_dispatched(&*sink, at),
                &holder.card.id,
                Some(&*sink.state),
            )
        {
            continue;
        }
        // §3.2, R153: nor does the card this removal uncovered in its Stack pile.
        let uncovered = uncovered.get_or_insert_with(|| crate::stays::uncovered_by(&*sink.state, event));
        if uncovered.contains(&holder.card.id) {
            continue;
        }
        // R119: a permanent arriving during the play does not answer it.
        if arrived_during_play(event).contains(&holder.card.id) {
            continue;
        }
        let controller = moves
            .controller_before
            .get(&holder.card.id)
            .copied()
            .unwrap_or(holder.controller);
        let holder = TriggerHolder { controller, ..holder };
        // R2396000: the killer still on the field answers its kill itself, once.
        if gone_killer
            .as_ref()
            .is_some_and(|killer| killer.id == holder.card.id)
            && defs.iter().any(|def| def.even_if_gone)
        {
            killer_answered = true;
        }
        for def in &defs {
            queued.push(queue_trigger(sink, &holder, def, event));
        }
    }
    // R2396000: a killer gone from the field answers after the board's holders, once.
    if let Some(killer) = gone_killer.filter(|_| !killer_answered) {
        queued.extend(offer_to_gone_killer(sink, &killer, event));
    }
    // MD-B22, R946: Showdown's watchers answer before anything notes the removals.
    queued.extend(offer_to_lane_watches(sink, event));
    // R1863000: and the play watchers', a resolved play's first of each card they name.
    queued.extend(offer_to_play_watches(sink, event));
    // R1882004: and the death watchers', a death of a card printing their tag.
    queued.extend(offer_to_death_watches(sink, event));
    // R3570004: and the launch watchers', their holder's own Starship launch.
    queued.extend(offer_to_launch_watches(sink, event));
    queued.extend(offer_to_disenchant_watches(sink, event));
    queued.extend(offer_to_crit_watches(sink, event, at));
    // R5237000: and the summon watchers', each card their owner puts onto the field.
    queued.extend(offer_to_summon_watches(sink, event));
    queued.extend(crate::discard_cast::offer_discard_cast(sink, event));
    // R212: this event's removal, if any, is answered (`stays::note_reported`).
    crate::stays::note_reported(sink.state, event);
    queued
}

/// MD-B22, R946: offer one event to every live lane watcher: a permanent's `cardResolved` in its owner's
/// zones in its lane, or a `summoned` there no play made. One `LANE_WATCH` entry per match, R68's order.
fn offer_to_lane_watches(sink: &mut EngineSink<'_>, event: &GameEvent) -> Vec<QueuedTrigger> {
    // The owner, id and lanes of the card the event puts into a lane, if any.
    let placed: Option<(PlayerId, String, Vec<i32>)> = match event {
        GameEvent::CardResolved {
            permanent,
            player,
            instance_id,
            ..
        } if *permanent => {
            let Some(card) = find_instance(sink.state, instance_id) else {
                return Vec::new();
            };
            match card.zone {
                // R3546001: a GIGA answers its watchers in both its lanes.
                Zone::Field { player: at, .. } if at == *player => {
                    Some((*player, instance_id.clone(), crate::giga::lanes_of(card)))
                }
                _ => None,
            }
        }
        GameEvent::Summoned {
            player,
            instance_id,
            exits_from: None,
            ..
        } => {
            let lanes = find_instance(sink.state, instance_id)
                .map(crate::giga::lanes_of)
                .unwrap_or_default();
            Some((*player, instance_id.clone(), lanes))
        }
        _ => None,
    };
    let Some((player, instance_id, lanes)) = placed else {
        return Vec::new();
    };
    let mut queued: Vec<QueuedTrigger> = Vec::new();
    let order: [PlayerId; 2] = if sink.state.active == PLAYER_IDS[0] {
        PLAYER_IDS
    } else {
        [PLAYER_IDS[1], PLAYER_IDS[0]]
    };
    for owner in order {
        if owner != player {
            continue;
        }
        let watches: Vec<(String, i32, Resume)> = sink.state.players[owner]
            .mods
            .iter()
            .filter_map(|modifier| match &modifier.kind {
                crate::state::ModifierKind::LaneWatch {
                    lane: watched,
                    resume,
                    ..
                } if modifier.expiry
                    == crate::state::ModifierExpiry::ThisTurn {
                        turn: sink.state.turn,
                    } =>
                {
                    Some((modifier.id.clone(), *watched, resume.clone()))
                }
                _ => None,
            })
            .collect();
        for (id, watched, resume) in watches {
            if !lanes.contains(&watched) {
                continue;
            }
            let (entry_id, seq) = next_entry_id(sink.state, false, "w");
            let mut data = resume.data.clone();
            data.insert("instanceId".to_string(), Value::String(instance_id.clone()));
            data.insert("watcher".to_string(), Value::String(owner.as_str().to_string()));
            let entry = QueuedTrigger {
                id: entry_id,
                seq,
                instance_id: id,
                hook: LANE_WATCH.to_string(),
                resume: Resume { data, ..resume },
            };
            sink.state.trigger_queue.push(entry.clone());
            queued.push(entry);
        }
    }
    queued
}

/// R5237000: offer one event to the summon watchers of the player whose card it fields, any lane
/// (`unitsOnly`: Units alone); one `SUMMON_WATCH` entry each, watch order.
fn offer_to_summon_watches(sink: &mut EngineSink<'_>, event: &GameEvent) -> Vec<QueuedTrigger> {
    let placed: Option<(PlayerId, String)> = match event {
        GameEvent::CardResolved {
            permanent,
            player,
            instance_id,
            ..
        } if *permanent => match find_instance(sink.state, instance_id).map(|card| &card.zone) {
            Some(Zone::Field { player: at, .. }) if at == player => Some((*player, instance_id.clone())),
            _ => None,
        },
        GameEvent::Summoned {
            player,
            instance_id,
            exits_from: None,
            ..
        } => Some((*player, instance_id.clone())),
        _ => None,
    };
    let Some((player, instance_id)) = placed else {
        return Vec::new();
    };
    let is_unit = {
        let state: &GameState = sink.state;
        find_instance(state, &instance_id)
            .is_some_and(|card| crate::faces::card_type_of(state, card) == crate::wire::CardType::Unit)
    };
    let answers: Vec<(String, Resume)> = sink.state.players[player]
        .mods
        .iter()
        .filter_map(|modifier| match &modifier.kind {
            crate::state::ModifierKind::SummonWatch {
                resume, units_only, ..
            } if is_unit || *units_only != Some(true) => Some((modifier.id.clone(), resume.clone())),
            _ => None,
        })
        .collect();
    let mut queued: Vec<QueuedTrigger> = Vec::new();
    for (id, resume) in answers {
        let (entry_id, seq) = next_entry_id(sink.state, false, "w");
        let mut data = resume.data.clone();
        data.insert("instanceId".to_string(), Value::String(instance_id.clone()));
        data.insert("watcher".to_string(), Value::String(player.as_str().to_string()));
        let entry = QueuedTrigger {
            id: entry_id,
            seq,
            instance_id: id,
            hook: SUMMON_WATCH.to_string(),
            resume: Resume { data, ..resume },
        };
        sink.state.trigger_queue.push(entry.clone());
        queued.push(entry);
    }
    queued
}

/// R1863000: offer one event to its player's play watchers: a match on its owner's `cardResolved` of a
/// definition it names strikes that off (once per card); one `PLAY_WATCH` entry each, watch order.
/// R9455000: matched and answered (`defId`) by the card it is.
fn offer_to_play_watches(sink: &mut EngineSink<'_>, event: &GameEvent) -> Vec<QueuedTrigger> {
    let GameEvent::CardResolved {
        player,
        def_id,
        instance_id,
        ..
    } = event
    else {
        return Vec::new();
    };
    let played = crate::catalog::identity_of(def_id);
    let mut answers: Vec<(String, Resume)> = Vec::new();
    for modifier in &mut sink.state.players[*player].mods {
        if let crate::state::ModifierKind::PlayWatch { def_ids, resume, .. } = &mut modifier.kind
            && let Some(at) = def_ids.iter().position(|watched| watched == played)
        {
            def_ids.remove(at);
            answers.push((modifier.id.clone(), resume.clone()));
        }
    }
    let mut queued: Vec<QueuedTrigger> = Vec::new();
    for (id, resume) in answers {
        let (entry_id, seq) = next_entry_id(sink.state, false, "w");
        let mut data = resume.data.clone();
        data.insert("defId".to_string(), Value::String(played.to_string()));
        data.insert("instanceId".to_string(), Value::String(instance_id.clone()));
        data.insert("watcher".to_string(), Value::String(player.as_str().to_string()));
        let entry = QueuedTrigger {
            id: entry_id,
            seq,
            instance_id: id,
            hook: PLAY_WATCH.to_string(),
            resume: Resume { data, ..resume },
        };
        sink.state.trigger_queue.push(entry.clone());
        queued.push(entry);
    }
    queued
}

/// R1882004: offer one event to every death watcher: a `destroyed` of a card printing its tag, for its
/// controller as it died (R172); one `DEATH_WATCH` entry each, R68's order.
fn offer_to_death_watches(sink: &mut EngineSink<'_>, event: &GameEvent) -> Vec<QueuedTrigger> {
    let GameEvent::Destroyed {
        instance_id,
        def_id,
        controller,
        ..
    } = event
    else {
        return Vec::new();
    };
    let Some(tags) = crate::catalog::find_def(Some(&*sink.state), def_id).map(|def| def.tags.clone()) else {
        return Vec::new();
    };
    let order: [PlayerId; 2] = if sink.state.active == PLAYER_IDS[0] {
        [PLAYER_IDS[0], PLAYER_IDS[1]]
    } else {
        [PLAYER_IDS[1], PLAYER_IDS[0]]
    };
    let mut answers: Vec<(String, Resume)> = Vec::new();
    for holder in order {
        for modifier in &sink.state.players[holder].mods {
            // R5700057: a watcher marked `own` answers only its holder's cards.
            if let crate::state::ModifierKind::DeathWatch { tag, resume, .. } = &modifier.kind
                && tags.contains(tag)
                && (holder == *controller
                    || resume.data.get(crate::subsystems::CHAOS_DEATH_WATCH_OWN_KEY)
                        != Some(&Value::Bool(true)))
            {
                answers.push((modifier.id.clone(), resume.clone()));
            }
        }
    }
    let mut queued: Vec<QueuedTrigger> = Vec::new();
    for (id, resume) in answers {
        let (entry_id, seq) = next_entry_id(sink.state, false, "w");
        let mut data = resume.data.clone();
        data.insert("instanceId".to_string(), Value::String(instance_id.clone()));
        data.insert(
            "watcher".to_string(),
            Value::String(controller.as_str().to_string()),
        );
        // R5238009: only where asked, as the queue is hashed (R767000). R9455000: the card it is.
        if let Some(asked) = data.get_mut(crate::effects::delay::DEATH_WATCH_DEF_KEY) {
            *asked = Value::String(crate::catalog::identity_of(def_id).to_string());
        }
        let entry = QueuedTrigger {
            id: entry_id,
            seq,
            instance_id: id,
            hook: DEATH_WATCH.to_string(),
            resume: Resume { data, ..resume },
        };
        sink.state.trigger_queue.push(entry.clone());
        queued.push(entry);
    }
    queued
}

/// R7783003: one `DISENCHANT_WATCH` entry per watch on its holder's own `disenchanted`.
fn offer_to_disenchant_watches(sink: &mut EngineSink<'_>, event: &GameEvent) -> Vec<QueuedTrigger> {
    let GameEvent::Disenchanted {
        player,
        instance_id,
        def_id,
        ..
    } = event
    else {
        return Vec::new();
    };
    let mut answers: Vec<(String, Resume)> = Vec::new();
    for modifier in &sink.state.players[*player].mods {
        if let crate::state::ModifierKind::DisenchantWatch { resume, .. } = &modifier.kind {
            answers.push((modifier.id.clone(), resume.clone()));
        }
    }
    let mut queued: Vec<QueuedTrigger> = Vec::new();
    for (id, resume) in answers {
        let (entry_id, seq) = next_entry_id(sink.state, false, "w");
        let mut data = resume.data.clone();
        data.insert("instanceId".to_string(), Value::String(instance_id.clone()));
        data.insert("defId".to_string(), Value::String(def_id.clone()));
        data.insert("watcher".to_string(), Value::String(player.as_str().to_string()));
        let entry = QueuedTrigger {
            id: entry_id,
            seq,
            instance_id: id,
            hook: DISENCHANT_WATCH.to_string(),
            resume: Resume { data, ..resume },
        };
        sink.state.trigger_queue.push(entry.clone());
        queued.push(entry);
    }
    queued
}

/// R7782009: crit watchers answer a crit their holder's card dealt; `crit` read off the logged event (R5865000).
fn offer_to_crit_watches(
    sink: &mut EngineSink<'_>,
    event: &GameEvent,
    at: Option<usize>,
) -> Vec<QueuedTrigger> {
    let GameEvent::Damage {
        source_id: Some(source),
        ..
    } = event
    else {
        return Vec::new();
    };
    let logged = at.and_then(|index| sink.events.get(index));
    let critical = matches!(logged, Some(GameEvent::Damage { crit: Some(true), .. }))
        && logged.is_some_and(|logged| logged.as_rules_read() == *event);
    if !critical {
        return Vec::new();
    }
    let Some(holder) = crate::state::find_instance(sink.state, source).map(|card| card.controller) else {
        return Vec::new();
    };
    let now = sink.state.turn;
    let mut answers: Vec<(String, Resume)> = Vec::new();
    for modifier in &mut sink.state.players[holder].mods {
        if let crate::state::ModifierKind::CritWatch {
            resume,
            turn,
            answered,
            ..
        } = &mut modifier.kind
        {
            let so_far = if *turn == Some(now) {
                answered.unwrap_or(0)
            } else {
                0
            };
            if so_far >= crate::config::CRIT_WATCH_ANSWERS_PER_TURN {
                continue;
            }
            *turn = Some(now);
            *answered = Some(so_far + 1);
            answers.push((modifier.id.clone(), resume.clone()));
        }
    }
    let mut queued: Vec<QueuedTrigger> = Vec::new();
    for (id, resume) in answers {
        let (entry_id, seq) = next_entry_id(sink.state, false, "w");
        let mut data = resume.data.clone();
        data.insert("sourceId".to_string(), Value::String(source.clone()));
        data.insert("watcher".to_string(), Value::String(holder.as_str().to_string()));
        let entry = QueuedTrigger {
            id: entry_id,
            seq,
            instance_id: id,
            hook: CRIT_WATCH.to_string(),
            resume: Resume { data, ..resume },
        };
        sink.state.trigger_queue.push(entry.clone());
        queued.push(entry);
    }
    queued
}

/// R3570004: offer one event to the launch watchers: one `LAUNCH_WATCH` entry per watch on its holder's own
/// `starshipLaunched`, watch order.
fn offer_to_launch_watches(sink: &mut EngineSink<'_>, event: &GameEvent) -> Vec<QueuedTrigger> {
    let GameEvent::StarshipLaunched {
        player, instance_id, ..
    } = event
    else {
        return Vec::new();
    };
    let mut answers: Vec<(String, Resume)> = Vec::new();
    for modifier in &sink.state.players[*player].mods {
        if let crate::state::ModifierKind::LaunchWatch { resume, .. } = &modifier.kind {
            answers.push((modifier.id.clone(), resume.clone()));
        }
    }
    let mut queued: Vec<QueuedTrigger> = Vec::new();
    for (id, resume) in answers {
        let (entry_id, seq) = next_entry_id(sink.state, false, "w");
        let mut data = resume.data.clone();
        data.insert("instanceId".to_string(), Value::String(instance_id.clone()));
        data.insert("watcher".to_string(), Value::String(player.as_str().to_string()));
        let entry = QueuedTrigger {
            id: entry_id,
            seq,
            instance_id: id,
            hook: LAUNCH_WATCH.to_string(),
            resume: Resume { data, ..resume },
        };
        sink.state.trigger_queue.push(entry.clone());
        queued.push(entry);
    }
    queued
}

/// R2396000: whether this card answers "Whenever this destroys a Unit" even once gone (an `even_if_gone`
/// field `destroyed` trigger, Meditative #95.1).
pub fn answers_kills_when_gone(state: &GameState, card: &CardInstance) -> bool {
    crate::scripts::script_of(state, card)
        .triggers
        .iter()
        .any(|def| def.even_if_gone && def.on.contains(&GameEventType::Destroyed))
}

/// R2396000: take the killer `state_check::collect` kept for this `destroyed` off the state.
fn take_kill_snapshot(state: &mut GameState, event: &GameEvent) -> Option<CardInstance> {
    let GameEvent::Destroyed {
        instance_id,
        killer_id,
        ..
    } = event
    else {
        return None;
    };
    let snapshots = state.kill_snapshots.as_mut()?;
    let killer = snapshots.shift_remove(instance_id);
    if snapshots.is_empty() {
        state.kill_snapshots = None;
    }
    killer.filter(|killer| killer_id.as_deref() == Some(killer.id.as_str()))
}

/// R2396000: "Whenever this destroys a Unit" from a killer off the field (or a Reborn body not it, R174): its
/// `even_if_gone` triggers queue as its kill snapshot (as a Death hook, R89), for its controller then (R212).
fn offer_to_gone_killer(
    sink: &mut EngineSink<'_>,
    killer: &CardInstance,
    event: &GameEvent,
) -> Vec<QueuedTrigger> {
    let holder = holder_of(sink.state, killer, TriggerZone::Field, killer.controller);
    let snapshot = serde_json::to_value(killer).expect("an instance is plain JSON (§10.1)");
    let mut queued: Vec<QueuedTrigger> = Vec::new();
    for def in triggers_on_event(&holder, event.event_type()) {
        if !def.even_if_gone {
            continue;
        }
        let mut entry = queue_trigger(sink, &holder, &def, event);
        entry
            .resume
            .data
            .insert(crate::prompts::SELF_KEY.to_string(), snapshot.clone());
        if let Some(pushed) = sink.state.trigger_queue.last_mut() {
            pushed.resume.data = entry.resume.data.clone();
        }
        queued.push(entry);
    }
    queued
}

// 3. The loop.

/// Apply one queued entry whole (§10.3 step A), its card found again: a trigger its zone no longer registers
/// fizzles (R78, R89).
pub fn run_queued_trigger(sink: &mut EngineSink<'_>, entry: &QueuedTrigger) {
    // R3925000: card text is off at the loop cap.
    if crate::loop_cap::capped(sink) {
        return;
    }
    let event = event_of_queued(entry);
    if entry.hook == OWED_TO_TRAPS {
        if let Some(event) = event {
            run_owed_traps(sink, &event, entry);
        }
        return;
    }
    if entry.hook == TURN_HOOKS_ROUND {
        run_turn_hooks_round(sink, entry);
        return;
    }
    // R3536000: a queued extra run of an Evolve text.
    if entry.hook == EVOLVE_RUN {
        run_evolve_entry(sink, entry);
        return;
    }
    // R3558007: a queued deck cast.
    if entry.hook == DECK_CAST {
        crate::deck_cast::run_deck_cast(sink, entry);
        return;
    }
    // R5865313: a delayed effect brought forward.
    if entry.hook == crate::hasten::HASTENED {
        crate::hasten::run_hastened(sink, entry);
        return;
    }
    // R5865010: a queued Cast on Discard.
    if entry.hook == crate::discard_cast::DISCARD_CAST {
        crate::discard_cast::run_discard_cast(sink, entry);
        return;
    }
    // MD-B22, R946: a watcher's answer runs its stored resume as its owner (lane, R1863000's play, R5237000's
    // summon), the dead card's controller (R1882004), the launcher (R3570004) or the disenchanter (R7783003).
    if entry.hook == LANE_WATCH
        || entry.hook == PLAY_WATCH
        || entry.hook == DEATH_WATCH
        || entry.hook == DISENCHANT_WATCH
        || entry.hook == LAUNCH_WATCH
        || entry.hook == CRIT_WATCH
        || entry.hook == DISENCHANT_WATCH
        || entry.hook == SUMMON_WATCH
    {
        let watcher = entry.resume.data.get("watcher").and_then(Value::as_str);
        let owner = PLAYER_IDS
            .into_iter()
            .find(|player| Some(player.as_str()) == watcher)
            .unwrap_or(PLAYER_IDS[0]);
        crate::prompts::run_resume(
            sink,
            &entry.resume,
            crate::prompts::ResumeOptions {
                controller: Some(owner),
                parent: crate::causes::trigger_parent(sink, entry.seq),
                ..Default::default()
            },
        );
        return;
    }

    // R2396000: a gone killer's entry runs as its snapshot; every other finds its card again.
    let (card, holder) = if let Some(snapshot) = crate::prompts::self_snapshot_of(&entry.resume.data) {
        let holder = holder_of(sink.state, &snapshot, TriggerZone::Field, snapshot.controller);
        (snapshot, holder)
    } else {
        let Some(card) = find_instance(sink.state, &entry.instance_id).cloned() else {
            return;
        };
        let Some(holder) = trigger_holder_for(sink.state, &card) else {
            return;
        };
        (card, holder)
    };

    let Some(event) = event else {
        // A hook entry: §6.2's turn triggers, in R68's order.
        let Some(hook) = TRIGGER_HOOKS
            .iter()
            .copied()
            .find(|name| name.as_str() == entry.hook)
        else {
            return;
        };
        // R5237006: a granted End of turn runs on a card whose own text has none.
        if holder.script.hook_named(hook.as_str()).is_none() && !granted_end_of_turn(hook, holder.zone, &card)
        {
            return;
        }
        // R153, re-read: a card now in a hand or graveyard no longer registers it.
        if !zone_registers_hook(sink.state, &holder, hook) {
            return;
        }
        // §6.2: a turn hook is its controller's, on their turn: a card that changed sides meanwhile fizzles.
        if let Some(queued_for) = entry.resume.data.get("controller").and_then(Value::as_str)
            && holder.controller.as_str() != queued_for
        {
            return;
        }
        crate::prompts::run_hook_resumable(
            sink,
            &card,
            hook.as_str(),
            crate::prompts::HookResumableOptions {
                controller: Some(holder.controller),
                parent: crate::causes::trigger_parent(sink, entry.seq),
                ..Default::default()
            },
        );
        return;
    };

    let Some(def) = queued_trigger_def(&holder, entry) else {
        return;
    };
    if !def.on.contains(&event.event_type()) {
        return;
    }
    // B5 E1, R448: a response to an announce whose play a Counter canceled, or step 4 moved, fizzles.
    if let GameEvent::CardAnnounced { instance_id, .. } = &event
        && !crate::announce::is_announce_live(sink.state, instance_id)
    {
        return;
    }
    // R212: an event trigger answers for its card's controller at the event.
    let queued_for = entry.resume.data.get("controller").and_then(Value::as_str);
    let controller = PLAYER_IDS
        .into_iter()
        .find(|player| Some(player.as_str()) == queued_for)
        .unwrap_or(holder.controller);
    // R174, R212: the event's cards are judged from the captured stays; the run begins now.
    let event_stay = crate::work::run_marks_of(&entry.resume.data).and_then(|marks| marks.event_stay);
    // Resumable: a prompt stops the list; `work::script_step_for` re-enters the tail by trigger id (R113),
    // the answer to `resume` (§6.3). §5.2: the tail is rebuilt from the face worn now.
    let (text_def_id, text_radiant) = crate::subsystems::unit_text::text_def_of(&card);
    let plan = crate::work::WorkPlan::new(
        Resume {
            hook: def.id.clone(),
            def_id: text_def_id.to_string(),
            radiant: text_radiant,
            ..entry.resume.clone()
        },
        controller,
    );
    let mut ctx = crate::resolve::make_context(
        sink,
        Some(&card),
        crate::resolve::HookOptions {
            controller: Some(controller),
            data: Some(crate::work::card_data(&entry.resume.data)),
            // R8517000
            parent: crate::causes::trigger_parent(sink, entry.seq),
            ..Default::default()
        },
    );
    if event_stay.is_some() {
        ctx.event_stay = event_stay;
    }
    // R99, R2271000: a trigger's printed condition holds wherever it runs; the traps check a trap's (R383),
    // this every other's, once. Declining spends nothing (R61).
    if def.when.as_ref().is_some_and(|when| !when(&mut ctx, &event)) {
        return;
    }
    // R2783000: the trigger's marker precedes its effects; the run's window (R136) follows.
    crate::hook_marks::mark_hook(&mut ctx.sink, &card, controller, HookKind::Whenever);
    ctx.events_from = ctx.sink.events.len();
    let effects = (def.run)(&mut ctx, &event);
    crate::prompts::apply_resumable(&mut ctx, &plan, effects, None);
}

/// The trigger an entry names, on the card now. A Fuse keeps instance (R77) and text (R102) but namespaces
/// trigger ids: an older entry finds its old namespace (R212).
fn queued_trigger_def(holder: &TriggerHolder, entry: &QueuedTrigger) -> Option<TriggerDef> {
    if let Some(exact) = holder
        .triggers
        .iter()
        .find(|candidate| candidate.id == entry.hook)
    {
        return Some(exact.clone());
    }
    let namespaced = format!("{}:{}", entry.resume.def_id, entry.hook);
    holder
        .triggers
        .iter()
        .find(|candidate| candidate.id == namespaced)
        .cloned()
}

/// §10.3 steps B to D without G: events so far reach the traps and the triggers they wake queue, but nothing
/// pops and only `OWED_TO_TRAPS` drains. Between two whole effects of a stage (R62, R59, R68) and in a cast's
/// §10.5 step 4 (R70).
pub fn dispatch_pending(sink: &mut SettleSink<'_>) {
    for pass in 0..SETTLE_PASS_CAP {
        // R3925000: at the loop cap nothing more is offered.
        if crate::loop_cap::halted(sink, pass) {
            crate::loop_cap::offer_nothing(sink);
            return;
        }
        dispatch_new_events(sink);
        if sink.state.pending.is_some() || sink.state.result.is_some() {
            return;
        }
        // Only an unfinished trap dispatch at the queue's head holds the frontier back; the rest waits for
        // the stage's loop.
        match sink.state.trigger_queue.first() {
            Some(head) if head.hook == OWED_TO_TRAPS => {}
            _ => return,
        }
        let head = sink.state.trigger_queue.remove(0);
        run_queued_trigger(sink, &head);
    }
    panic!("the trap dispatch did not settle in {SETTLE_PASS_CAP} passes (§10.3)");
}

/// The loop's sink. What is owed is the frontier in state (a paused action handed `state.dispatch` every
/// event), so the answer finishes it (§9.3, §10.1, R122).
pub type SettleSink<'a> = EngineSink<'a>;

/// Which events the frontier took, by list position (R212), and its cast-on-draw casts (R2067000); dies with
/// the sink.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Frontier {
    /// Every event below this is in `state.dispatch` or delivered otherwise, once; any sink over the list may
    /// take it (§10.5 step 4).
    pub collected: usize,
    /// Positions delivered otherwise, never collected (§10.3): the AI turn's (each `reduce` settles its own,
    /// R168) and a player's `attackDeclared` (§4.2 step 4's window).
    pub elsewhere: IndexSet<usize>,
    /// Each event's list position, by dispatch item `seq`.
    pub positions: IndexMap<u32, usize>,
    /// R2067000: cast-on-draw casts over every chain, held to `CAST_ON_DRAW_ACTION_CAP`.
    pub cast_on_draw_casts: i32,
    /// R3558007: deck casts this action has queued, held to `DECK_CAST_ACTION_CAP`.
    pub deck_casts: i32,
    /// R5865010: Cast on Discard casts this action.
    pub discard_casts: i32,
    /// R2783001: the keyword behind a Unit's coming death (Poisonous or First Strike, first kept), the
    /// check's `destroyed` `via`; a client cue, not game state, boxed as it is empty outside combat.
    pub death_via: Box<IndexMap<String, KeywordKind>>,
    /// R3925000: where the resolving interaction began; later events count against `RESOLUTION_EVENT_CAP`.
    pub interaction_from: usize,
    /// R5762001: where the resolving interaction's events begin, unmoved by R5189000's uncounted markers.
    pub interaction_start: usize,
    /// R3925000: the interaction's seat and kind, for `loopCapped`; `None` for the setup and a Glitch's reset
    /// (R676).
    pub interaction: Option<(PlayerId, ActionType)>,
    /// R3925000: the interaction hit the loop cap: nothing more offered, text off until the next.
    pub capped: bool,
    /// R8517000: the causes so far, boxed as `death_via` is.
    pub causes: Box<crate::causes::Causes>,
    /// R10440000: the action's steps, while someone watches.
    pub trail: Option<Box<crate::trail::Recorder>>,
}

/// A sink's `Frontier`: its own in an action's first sink, else the parent's, so every loop shares one.
#[derive(Debug)]
pub enum FrontierSlot<'a> {
    Own(Frontier),
    Shared(&'a mut Frontier),
}

impl Default for FrontierSlot<'_> {
    fn default() -> Self {
        FrontierSlot::Own(Frontier::default())
    }
}

impl FrontierSlot<'_> {
    pub fn get(&self) -> &Frontier {
        match self {
            FrontierSlot::Own(frontier) => frontier,
            FrontierSlot::Shared(frontier) => frontier,
        }
    }

    pub fn get_mut(&mut self) -> &mut Frontier {
        match self {
            FrontierSlot::Own(frontier) => frontier,
            FrontierSlot::Shared(frontier) => frontier,
        }
    }
}

/// How far into the action's list the frontier has taken events.
pub fn dispatched(sink: &EngineSink<'_>) -> usize {
    sink.frontier.get().collected
}

/// The frontier counts the events below `at` as taken (`combat.rs`'s `withhold_from_frontier`).
pub fn set_dispatched(sink: &mut EngineSink<'_>, at: usize) {
    sink.frontier.get_mut().collected = at;
}

/// R1361: the `damageAbsorbed` at `at` is answered by nothing, so never taken nor numbered by
/// `state.next_seq` (R68), keeping recorded replays' final hash (R768).
pub fn withhold_report(sink: &mut EngineSink<'_>, at: usize) {
    sink.frontier.get_mut().elsewhere.insert(at);
}

/// R1362: an absorbed fatigue draw's report at `at` keeps its place in R68's order, rejoining the frontier as
/// R240's `damage` of 0.
pub fn order_report(sink: &mut EngineSink<'_>, at: usize) {
    sink.frontier.get_mut().elsewhere.shift_remove(&at);
}

/// Mark events a nested `reduce` already dispatched: the list's tail, where both callers pushed them, else
/// the latest unmarked equal entry.
pub fn mark_dispatched(sink: &mut EngineSink<'_>, events: &[GameEvent]) {
    let len = sink.events.len();
    let count = events.len();
    if count <= len && &sink.events[len - count..] == events {
        let frontier = sink.frontier.get_mut();
        for at in len - count..len {
            frontier.elsewhere.insert(at);
        }
        return;
    }
    for event in events {
        let found = (0..len)
            .rev()
            .find(|&at| sink.events[at] == *event && !sink.frontier.get().elsewhere.contains(&at));
        if let Some(at) = found {
            sink.frontier.get_mut().elsewhere.insert(at);
        }
    }
}

/// §10.1: events join the frontier in emission order, id and `seq` from `state.next_seq` (R68), so a replay
/// builds the same one.
fn collect_events(sink: &mut SettleSink<'_>) {
    // R437: a mark whose effect stopped waiting goes, saying so, before the frontier moves; R750: a scope's
    // delayed destroy marks its Units now. R216: neither after `gameOver`.
    if sink.state.result.is_none() {
        crate::effects::delay::refresh_scope_marks(sink);
        crate::marks::sweep_marks(sink);
    }
    let len = sink.events.len();
    let from = sink.frontier.get().collected;
    for at in from..len {
        sink.frontier.get_mut().collected = at + 1;
        if sink.frontier.get().elsewhere.contains(&at) {
            continue;
        }
        let seq = sink.state.next_seq;
        sink.state.next_seq += 1;
        sink.frontier.get_mut().positions.insert(seq, at);
        // R1360: the frontier holds the rules' read, without the client's `absorbed`.
        let event = sink.events[at].as_rules_read();
        sink.state.dispatch.push(DispatchItem {
            id: format!("e{seq}"),
            seq,
            event,
        });
    }
}

/// Whether an event's trap dispatch is unfinished, holding the frontier (§10.3).
fn traps_still_owed(state: &GameState) -> bool {
    state
        .trigger_queue
        .iter()
        .any(|entry| entry.hook == OWED_TO_TRAPS)
}

/// Turn the frontier into trap firings and queue entries (§10.3 steps B, C, D), oldest first, each off
/// `state.dispatch` as offered. Stops on a prompt, game over, or a waiting `OWED_TO_TRAPS`: traps see events
/// in emission order.
fn dispatch_new_events(sink: &mut SettleSink<'_>) {
    // R3925000: a capped interaction offers nothing, else a trap answering its own events would loop here,
    // never reaching the loop's top.
    if crate::loop_cap::halted(sink, 0) {
        crate::loop_cap::offer_nothing(sink);
        return;
    }
    // Collect first, unconditionally, so a pause leaves nothing owed on the sink (§9.3).
    collect_events(sink);
    while !sink.state.dispatch.is_empty() {
        if sink.state.pending.is_some() || sink.state.result.is_some() {
            return;
        }
        if crate::loop_cap::halted(sink, 0) {
            crate::loop_cap::offer_nothing(sink);
            return;
        }
        if traps_still_owed(sink.state) {
            return;
        }
        // R58: a cast-on-draw `drawn` waits in place until its cast resolves; later events go on.
        let state: &GameState = &*sink.state;
        let Some(at) = state
            .dispatch
            .iter()
            .position(|item| !crate::draw_complete::held_back(state, &item.event))
        else {
            return;
        };
        let next = sink.state.dispatch.remove(at);
        let position = sink.frontier.get().positions.get(&next.seq).copied();
        dispatch_event_at(sink, &next.event, position);
        collect_events(sink);
    }
}

/// The resolution loop of §10.3, after any action or answer and in §2.2's windows. Re-entrant, even on a
/// fresh sink mid-dispatch: the frontier copies no event twice; `state.dispatch` holds the rest.
pub fn settle(sink: &mut SettleSink<'_>, options: SettleOptions) {
    settle_queue(sink, options);
    // R7599000: a hand revealed whole stays seen card by card.
    crate::revealed_hand::mark_revealed_hands(sink.state);
}

fn settle_queue(sink: &mut SettleSink<'_>, options: SettleOptions) {
    // §4.5: the check follows a resolution; held, it waits for owed work or a queued trigger (a trap checks
    // itself, `traps::fire_trap`).
    let mut check_due = options.hold_check != Some(true);
    for pass in 0..SETTLE_PASS_CAP {
        // R3925000: at the loop cap the rest is dropped; what is owed drains with its text off.
        if crate::loop_cap::halted(sink, pass) {
            crate::loop_cap::settle_capped(sink);
            return;
        }
        // First, so a pause below leaves nothing owed on the sink (§9.3).
        dispatch_new_events(sink);
        if sink.state.result.is_some() {
            return;
        }
        // Awaiting an answer: the queue keeps its place; `answer` settles again.
        if sink.state.pending.is_some() {
            return;
        }

        // A sequence a prompt interrupted in the running trigger finishes before the queue moves (§10.6).
        if !sink.state.work.is_empty() {
            let parked = sink.state.work.len();
            crate::work::drain_work(sink);
            check_due = true;
            if sink.state.work.len() < parked {
                continue;
            }
        }

        if check_due {
            let emitted = sink.events.len();
            crate::state_check::state_check(sink);
            crate::trail::note(sink, crate::trail::Moment::Effect);
            if sink.state.result.is_some() {
                return;
            }
            // Deaths, Reborn and Death triggers spoke: dispatch before anything pops.
            if sink.events.len() > emitted {
                continue;
            }
        }

        if sink.state.trigger_queue.is_empty() {
            return;
        }
        let next = sink.state.trigger_queue.remove(0);
        run_queued_trigger(sink, &next);
        crate::trail::note(sink, crate::trail::Moment::Effect);
        check_due = true;
    }
    panic!("the resolution loop did not settle in {SETTLE_PASS_CAP} passes (§10.3)");
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SettleOptions {
    /// §10.5 step 4's loop: a trap answering the play fires before the Cry (R17). Nothing has resolved, so
    /// §4.5's check waits: a card arriving at 0 health still resolves its Cry before the check after step 6;
    /// only a trap taking the card loses it (R118).
    pub hold_check: Option<bool>,
}
