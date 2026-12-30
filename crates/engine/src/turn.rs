//! The turn loop of SPEC §2.2 in R62's order, cleanup, the turn cap and game ends (§2.5, R79, R389). Hooks
//! queue in R68's order; the end-of-turn trap window is R100's. A turn starts: refresh → Woozy decay
//! (R3548000) → Brittle tick (B3.3), Dormant countdowns (R1839001), quests' waits (R1854004), Burn and Toxic
//! ticks (R3540001) → animate (B3.1) → delayed effects, rest-of-game ones too (B5 E28, R458) → start-of-turn
//! triggers → draw. Cleanup sends animated cards home last, after the Warhero growth (R3548002).
//!
//! A question can pause any part (§9.3, §10.6): the rest of R62's order parks on `state.work` for the
//! `run_owed_*` handlers (SURFACE §6.6; R113, R117, R122). Each stage settles before the next (§10.3), so the
//! draw's events (a Cast on draw is a whole play, R58) reach the traps and the trigger queue.

use indexmap::{IndexMap, IndexSet};
use serde_json::Value;

use crate::config::{DRAW_OFFER_BLOCK_TURNS, DRAW_OFFERS_PER_TURN, DRAWS_PER_TURN, TURN_CAP_PLAYER_TURNS};
use crate::game_over::end_game;
use crate::resolve::HookName;
use crate::script::EngineSink;
use crate::state::{
    DelayedEffect, Exertion, GameState, ModifierKind, Resume, TurnLog, WorkItem, find_instance_mut,
    handicap_of, takes_turn_draws,
};
use crate::wire::{GameEvent, GameOverReason, PLAYER_IDS, Phase, PlayerId, Winner, opponent_of};
use crate::work::engine_resume;

/// R846: the badge id of owed extra turns, shown while any is owed (R169).
pub const EXTRA_TURN_MODIFIER_ID: &str = "extraTurns";

/// R62's delayed stage: a delayed effect's step (one `effects::delay::run_engine_delayed` declined) or a
/// rest-of-game effect (R458), re-entered as `controller`. R5189000: each is its own run, marked `delayed`;
/// a rest-of-game effect's marker names only its definition, withheld where only a hidden card holds it
/// (`hook_marks::mark_cardless_hook`). The engine's own delayed kinds never come here, so are never marked.
pub(crate) fn run_resume_for(sink: &mut EngineSink, resume: &Resume, controller: PlayerId) {
    let _ = crate::prompts::run_resume(
        sink,
        resume,
        crate::prompts::ResumeOptions {
            controller: Some(controller),
            mark: Some(crate::wire::HookKind::Delayed),
            ..Default::default()
        },
    );
}

/// The creation mark at which every entry is due: no game's seq reaches `u32::MAX`.
const DUE_ALL: u32 = u32::MAX;

/// §2.2's two delayed-effect points, in R68's creation order; an entry is dropped before it runs, so never
/// fires twice. R126: it re-enters through `prompts::run_resume`. R127: one whose instance is gone still
/// resolves by its def id (§10.6, R76); skipping it is the silent loss R113 forbids. A prompt stops the run
/// (§9.3), the entries still due staying in `state.delayed` for the caller to park.
fn run_delayed(sink: &mut EngineSink, phase: Phase, player: PlayerId, due_before: u32) {
    // R62, R68: only entries existing as the stage begins are due; `due_before` marks them across a pause
    // (R113).
    for entry in due_entries(&*sink.state, phase, player, due_before) {
        if crate::work::paused(sink) {
            return;
        }
        if !run_due_entry(sink, player, &entry) {
            continue;
        }
        // R59: the check runs after the whole effect; one that asked owes it to the step that resumes (R174).
        if crate::work::paused(sink) {
            return;
        }
        if !check_after_delayed(sink) {
            return;
        }
    }
}

/// One entry of R62's delayed stage: a delayed effect, or a player's rest-of-game effect (B5 E28, R458), both
/// ordered by creation `seq` (R68).
struct DueEntry {
    seq: u32,
    what: Due,
}

enum Due {
    Delayed(Box<DelayedEffect>),
    /// The `startOfTurnEffect` modifier's id, found again on the player as it runs.
    Recurring {
        id: String,
    },
}

fn due_entries(state: &GameState, phase: Phase, player: PlayerId, due_before: u32) -> Vec<DueEntry> {
    let mut entries: Vec<DueEntry> = crate::modifiers::due_delayed(state, phase, player)
        .into_iter()
        .filter(|due| due.seq < due_before)
        .map(|due| DueEntry {
            seq: due.seq,
            what: Due::Delayed(Box::new(due)),
        })
        .collect();
    // Rest-of-game effects not yet run this turn: at its start, or its end if `atEnd` (R1861002).
    let mut recurring: Vec<(u32, String)> = state.players[player]
        .mods
        .iter()
        .filter_map(|held| match &held.kind {
            ModifierKind::StartOfTurnEffect {
                seq,
                ran_turn,
                at_end,
                ..
            } if *ran_turn != Some(state.turn) && (*at_end == Some(true)) == (phase == Phase::End) => {
                Some((*seq, held.id.clone()))
            }
            _ => None,
        })
        .collect();
    recurring.sort_by_key(|a| a.0);
    entries.extend(
        recurring
            .into_iter()
            .filter(|(seq, _)| *seq < due_before)
            .map(|(seq, id)| DueEntry {
                seq,
                what: Due::Recurring { id },
            }),
    );
    // A stable sort (SURFACE §4.4.1).
    entries.sort_by_key(|a| a.seq);
    entries
}

/// Run one due entry; false once no longer due. A rest-of-game effect stays, marking the turn it ran
/// (`ranTurn`).
fn run_due_entry(sink: &mut EngineSink, player: PlayerId, entry: &DueEntry) -> bool {
    match &entry.what {
        Due::Delayed(effect) => {
            // R174: an earlier entry may end a later, so run one only while `state.delayed` holds it (R1140).
            let Some(live) = sink.state.delayed.iter().find(|due| due.id == effect.id).cloned() else {
                return false;
            };
            sink.state.delayed.retain(|due| due.id != effect.id);
            // R1181000, R169: a countdown's badge goes as its entry resolves.
            if crate::modifiers::has_countdown(&live) {
                sink.events.push(GameEvent::ModifierChanged {
                    player: live.owner,
                    modifier_id: live.id.clone(),
                    added: false,
                });
            }
            // B5 E27: the engine's own delayed kinds run as verbs; others re-enter their card's step (R126).
            if !crate::effects::delay::run_engine_delayed(sink, &live) {
                run_resume_for(sink, &crate::effects::delay::due_resume(&live), live.owner);
            }
            true
        }
        Due::Recurring { id } => {
            let turn = sink.state.turn;
            let Some(held) = sink.state.players[player]
                .mods
                .iter_mut()
                .find(|held| held.id == *id)
            else {
                return false;
            };
            let ModifierKind::StartOfTurnEffect { resume, ran_turn, .. } = &mut held.kind else {
                return false;
            };
            if *ran_turn == Some(turn) {
                return false;
            }
            *ran_turn = Some(turn);
            let resume = resume.clone();
            // R127, R458: re-entered by its def id with no instance.
            run_resume_for(sink, &resume, player);
            true
        }
    }
}

/// §10.3 after one whole delayed effect: traps, then the state check (R59), while its events wake traps
/// (§4.5); other triggers wait behind every due delayed effect (R68). False if a question paused the stage or
/// the game ended.
fn check_after_delayed(sink: &mut EngineSink) -> bool {
    loop {
        crate::triggers::dispatch_pending(sink);
        if crate::work::paused(sink) {
            return false;
        }
        let emitted = sink.events.len();
        crate::state_check::state_check(sink);
        if crate::work::paused(sink) {
            return false;
        }
        if sink.events.len() == emitted {
            return true;
        }
    }
}

/// The owed `delayed` step: what paused is done, so its traps and check come first (§10.3, R59) and its kills
/// die before the next effect (R174). False as `check_after_delayed`.
fn check_before_delayed(sink: &mut EngineSink) -> bool {
    check_after_delayed(sink)
}

/// Exertion and the once-per-turn flags reset at the controller's own turn start (§4.1).
pub(crate) fn reset_exertion(sink: &mut EngineSink, player: PlayerId) {
    let side = &mut sink.state.players[player];
    for card in side.units.iter_mut().flatten().flatten() {
        card.exertion = Exertion {
            attacked: false,
            switched: false,
            attacks: None,
        };
    }
    // R446: carried Units too, which switch like any unit.
    for card in side.carried.iter_mut().flatten().flatten() {
        card.exertion = Exertion {
            attacked: false,
            switched: false,
            attacks: None,
        };
    }
    // R1081000: and Units standing in its backrow.
    let standing: Vec<String> = crate::zones::standing_units_of(sink.state, player)
        .into_iter()
        .map(|card| card.id.clone())
        .collect();
    for card in sink.state.players[player].backrow.iter_mut().flatten() {
        if standing.contains(&card.id) {
            card.exertion = Exertion {
                attacked: false,
                switched: false,
                attacks: None,
            };
        }
    }
}

// Start of turn (§2.2, R62, R113, R117)

/// R113: a paused start of turn's `resume.hook`; no `Script` can hold the name.
pub const START_OF_TURN_WORK: &str = "@startOfTurn";

/// Which part of R62's opening is owed: `brittle`/`animate` their stage's settle (§10.3) and all after;
/// `delayed` the effects still due; `settle` their settle, the triggers and the draw; `triggers` the queue's
/// rest and the draw; `main` only the phase.
const START_BRITTLE_STEP: &str = "brittle";
const START_ANIMATE_STEP: &str = "animate";
const START_DELAYED_STEP: &str = "delayed";
const START_SETTLE_STEP: &str = "settle";
const START_TRIGGERS_STEP: &str = "triggers";
const START_MAIN_STEP: &str = "main";

/// Park the rest of the start of a turn (R113), as `owe_end_of_turn` does an end.
fn owe_start_of_turn(sink: &mut EngineSink, player: PlayerId, step: &str, due_before: Option<u32>) {
    crate::work::owe(
        sink,
        boundary_resume(START_OF_TURN_WORK, player, step, due_before),
    );
}

/// A parked boundary's record: whose turn, and for a delayed stage the mark it began at.
fn boundary_resume(hook: &str, player: PlayerId, step: &str, due_before: Option<u32>) -> Resume {
    let mut data: IndexMap<String, Value> = IndexMap::new();
    data.insert("player".to_string(), Value::String(player.as_str().to_string()));
    if let Some(due_before) = due_before {
        // Every entry due is stored as `null`, as the hashed state holds it.
        let mark = if due_before == DUE_ALL {
            Value::Null
        } else {
            Value::from(due_before)
        };
        data.insert("dueBefore".to_string(), mark);
    }
    engine_resume(hook, step, data)
}

/// The mark a parked delayed stage began at; a record without one owes every entry due (R68).
fn due_before_of(data: &IndexMap<String, Value>) -> u32 {
    // A seq is a whole number, so `seq < mark` is `seq < ceil(mark)` for any number the record holds.
    match data.get("dueBefore").and_then(Value::as_f64) {
        Some(mark) => mark.ceil().clamp(0.0, f64::from(DUE_ALL)) as u32,
        None => DUE_ALL,
    }
}

/// Start a turn (§2.2, R62) stage by stage; a pausing stage parks the rest (R113, R117, R122), so the draw
/// never lands in an open prompt.
pub fn start_turn(sink: &mut EngineSink, player: PlayerId) {
    begin_turn(sink, player, false);
}

/// R845: one turn's start, extra or not; an extra turn is a whole §2.2 turn.
fn begin_turn(sink: &mut EngineSink, player: PlayerId, extra: bool) {
    // R5432000: what a turn's start pushes is the game's, in the fuzz monitor's run record.
    let frame = crate::causes::open_game(sink, crate::causes::Step::Root);
    #[cfg(feature = "testkit")]
    let run_from = crate::testkit::seams::open_span(sink);
    begin_turn_now(sink, player, extra);
    #[cfg(feature = "testkit")]
    crate::testkit::seams::close_game_span(sink, run_from, crate::testkit::seams::GameStep::Turn);
    crate::causes::close(sink, frame);
}

/// R62's stages from the Brittle tick on, for a skirmish.
pub(crate) fn start_skirmish_side(sink: &mut EngineSink, player: PlayerId) {
    let frame = crate::causes::open_game(sink, crate::causes::Step::Root);
    sink.state.phase = Phase::Start;
    let turn = sink.state.turn;
    sink.events.push(GameEvent::TurnStarted {
        player,
        turn,
        extra: None,
    });
    let due_before = sink.state.next_seq;
    start_of_turn_brittle(sink, player, due_before);
    crate::causes::close(sink, frame);
}

fn begin_turn_now(sink: &mut EngineSink, player: PlayerId, extra: bool) {
    sink.state.active = player;
    sink.state.turn += 1;
    sink.state.phase = Phase::Start;
    // R5865202: the damaged-on-turn record opens once the game holds a card reading it.
    crate::items::open_damage_turns(sink.state);
    // R419, R62: the field as the turn begins, before anything happens.
    crate::subsystems::board_history::record_board_snapshot(sink.state);
    // R7186000: a Float the cleanup wrote before the game kept it outlives the reset below.
    let unkept = &sink.state.players[player];
    if unkept.last_float.is_none()
        && unkept.turn_log.unspent_at_end.is_some()
        && crate::recursion_log::fvh_kept(sink.state)
    {
        let side = &mut sink.state.players[player];
        side.last_float = side.turn_log.unspent_at_end;
    }
    {
        let side = &mut sink.state.players[player];
        let crystals_before = crate::mana::mana_crystal_count(side).min(crate::mana::mana_cap_of(side));
        side.turns_started += 1;
        // R8566015: a stopped growth takes back the crystal the turn's start gave.
        if crate::mana::mana_growth_stopped(side) {
            let grown =
                crate::mana::mana_crystal_count(side).min(crate::mana::mana_cap_of(side)) - crystals_before;
            side.mana.perm_mod -= grown.max(0);
        }
        side.turn_log = TurnLog {
            played_ids: Vec::new(),
            cards_played: 0,
            ..TurnLog::default()
        };
    }
    // "This turn" is this turn for both players (§6.2 Combo), so the other's casts in it count from zero
    // (R40, R70); `unspentAtEnd` (§2.2 cleanup) stays.
    {
        let other = &mut sink.state.players[opponent_of(player)];
        other.turn_log = TurnLog {
            played_ids: Vec::new(),
            cards_played: 0,
            unspent_at_end: other.turn_log.unspent_at_end,
            ..TurnLog::default()
        };
    }
    // R152's backstop: clears a lockout cleanup did not end.
    sink.state.players[player].ai_turn = false;
    reset_exertion(sink, player);

    let turn = sink.state.turn;
    sink.events.push(GameEvent::TurnStarted {
        player,
        turn,
        extra: extra.then_some(true),
    });
    // R1844000: an autopilot aura takes the turn as it begins, so the start's prompts are its too.
    crate::subsystems::autopilot::engage_aura(sink, player);
    // R2250002, R1853002: an open Marketplace rolls offers and quotes prices.
    crate::marketplace::marketplace_turn_start(sink, player);
    // MD-B2, R941: the aura, and R4440052's "+N mana per turn", are read off the field before the refresh.
    let natural = crate::mana::natural_mana_on(sink.state);
    let bonus = crate::mana::mana_per_turn_of(sink.state, player);
    let side = &mut sink.state.players[player];
    let rider = side.mana.next_turn_mod;
    if side.resource_mana.is_some() {
        // §19.2: Jlore Jlards has no refresh.
        crate::jlards::turn::start_mana(side, natural, bonus);
    } else {
        crate::mana::refresh_mana_with_bonus(side, natural, bonus);
    }
    let lost_spent = crate::mana::spend_lost_refresh(side);
    sink.events.push(crate::mana::mana_event(player, side));
    // R169: the refresh spends the rider (§6.3 Mana), and its badge goes with it.
    if rider != 0 {
        sink.events.push(GameEvent::ModifierChanged {
            player,
            modifier_id: crate::mana::NEXT_REFRESH_MODIFIER_ID.to_string(),
            added: false,
        });
    }
    // R844: a spent loss's badge goes with it.
    if lost_spent {
        sink.events.push(GameEvent::ModifierChanged {
            player,
            modifier_id: crate::mana::LOST_REFRESH_MODIFIER_ID.to_string(),
            added: false,
        });
    }

    // R3548000: the Woozy decay, before the stages below.
    crate::woozy::decay_at_turn_start(sink, player);
    // R62: the delayed effects due are those existing as the turn begins, so the mark is taken here.
    let due_before = sink.state.next_seq;
    start_of_turn_brittle(sink, player, due_before);
}

/// R62, B3.3 (R385): the first stage after the refresh: the Brittle tick, a count at 0 crumbling its card.
fn start_of_turn_brittle(sink: &mut EngineSink, player: PlayerId, due_before: u32) {
    #[cfg(feature = "testkit")]
    let double = crate::testkit::seams::brittle_tick_double();
    #[cfg(not(feature = "testkit"))]
    let double: Option<fn(&mut EngineSink, PlayerId)> = None;
    match double {
        Some(double) => double(sink, player),
        None => crate::brittle::brittle_tick(sink, player),
    }
    // R1839001: then Dormant cards count down, in this stage so their events settle with the tick's.
    crate::slumber::awaken_at_turn_start(sink, player);
    // R3539004: then each shipyard fuses in a random Starship Piece.
    crate::starship::yard_at_turn_start(sink, player);
    // R1854004: then quests waiting to hear back count the turn.
    crate::subsystems::quests::hear_back_at_turn_start(sink, player);
    // R3540001: then Toxic ticks, settled with the stage (Burn at the turn's end, R4154000).
    crate::afflictions::tick_at_turn_start(sink, player);
    // R5865213: then the attack hits set aside for this turn.
    crate::items::deal_delayed_hits(sink, player);
    // R3554001: then the Black Hole draws `player`'s permanents one lane toward it.
    crate::geometry::pull_at_turn_start(sink, player);
    after_start_stage(sink, player, START_BRITTLE_STEP, due_before);
}

/// R62, B3.1 (R383): "Animated on your turn" cards step into their unit zones, after the Brittle tick.
fn start_of_turn_animate(sink: &mut EngineSink, player: PlayerId, due_before: u32) {
    #[cfg(feature = "testkit")]
    let double = crate::testkit::seams::animate_at_turn_start_double();
    #[cfg(not(feature = "testkit"))]
    let double: Option<fn(&mut EngineSink, PlayerId)> = None;
    match double {
        Some(double) => double(sink, player),
        None => crate::animated::animate_at_turn_start(sink, player),
    }
    after_start_stage(sink, player, START_ANIMATE_STEP, due_before);
}

/// §10.3 after a start-of-turn stage: its events resolve, with §4.5's check, before the next; a stage that
/// asked parked its remainder, and this settle and later stages are owed behind it (R113, R117).
fn after_start_stage(sink: &mut EngineSink, player: PlayerId, step: &str, due_before: u32) {
    if sink.state.result.is_some() {
        return;
    }
    if sink.state.pending.is_none() {
        crate::triggers::settle(sink, crate::triggers::SettleOptions::default());
    }
    if sink.state.result.is_some() {
        return;
    }
    if sink.state.pending.is_some() {
        owe_start_of_turn(sink, player, step, Some(due_before));
        return;
    }
    if step == START_BRITTLE_STEP {
        start_of_turn_animate(sink, player, due_before);
    } else {
        start_of_turn_delayed(sink, player, due_before);
    }
}

/// R62's first stage: the start-of-turn delayed effects, in creation order.
fn start_of_turn_delayed(sink: &mut EngineSink, player: PlayerId, due_before: u32) {
    run_delayed(sink, Phase::Start, player, due_before);
    if sink.state.result.is_some() {
        return;
    }
    if sink.state.pending.is_some() {
        // The entries still due stay in `state.delayed` for the same step (R68's order).
        owe_start_of_turn(sink, player, START_DELAYED_STEP, Some(due_before));
        return;
    }

    start_of_turn_settle(sink, player);
}

/// §10.3 between R62's delayed effects and triggers (§6.2, R68): what the effects wake resolves first, not
/// behind every start-of-turn hook.
fn start_of_turn_settle(sink: &mut EngineSink, player: PlayerId) {
    crate::triggers::settle(sink, crate::triggers::SettleOptions::default());
    if sink.state.result.is_some() {
        return;
    }
    if sink.state.pending.is_some() {
        owe_start_of_turn(sink, player, START_SETTLE_STEP, None);
        return;
    }

    start_of_turn_triggers(sink, player);
}

/// R62's start-of-turn triggers, from R68's four zones; queued so one that prompts keeps the rest in state.
fn start_of_turn_triggers(sink: &mut EngineSink, player: PlayerId) {
    let _ = crate::triggers::queue_hooks_in_trigger_order(sink, HookName::StartOfTurn, Some(player));
    // R68: then the opponent's cards, which answer a turn not theirs.
    let _ = crate::triggers::queue_hooks_in_trigger_order(
        sink,
        HookName::StartOfOpponentTurn,
        Some(opponent_of(player)),
    );
    crate::triggers::settle(sink, crate::triggers::SettleOptions::default());
    if sink.state.result.is_some() {
        return;
    }
    if sink.state.pending.is_some() {
        // The queue is not empty: owe its rest, then the draw.
        owe_start_of_turn(sink, player, START_TRIGGERS_STEP, None);
        return;
    }

    start_of_turn_draw(sink, player);
}

/// R62's last stage: the draw, then main. The `settle` is §10.3's: a Cast on draw (§2.4) is a whole play
/// (R58) whose events must reach the traps; `reduce` settles only after an action. R183: one "draw N" with
/// the handicap's extras, each with its cast-on-draw chain (R58), fatigue (R3) and R158's pause handling, so
/// a prompt parks the rest ahead of `main` (R113). R3582000: a turn `drawEvery` skips draws none.
fn start_of_turn_draw(sink: &mut EngineSink, player: PlayerId) {
    // R3582000: no draw, fatigue (R3) or cast on draw (R58); the check and settle still run.
    let side = &sink.state.players[player];
    // §19.1: in Jlore Jlards the hand was drawn as their last turn ended.
    let count = if crate::jlards::is_jlards(sink.state) {
        0
    } else if takes_turn_draws(side) {
        DRAWS_PER_TURN + handicap_of(side).extra_draws_per_turn
    } else {
        0
    };
    let _ = crate::draw::draw(sink, player, count);
    crate::jlards::reward::pay_owed(sink, player);
    // R59: after the whole draw; a cast-on-draw card still asking owes the check to its chain (§2.4, R158).
    if !crate::work::paused(sink) {
        crate::state_check::state_check(sink);
    }
    crate::triggers::settle(sink, crate::triggers::SettleOptions::default());
    if sink.state.result.is_some() {
        return;
    }
    if sink.state.pending.is_some() {
        // A trap or cast-on-draw card asked: the turn still owes its opening.
        owe_start_of_turn(sink, player, START_MAIN_STEP, None);
        return;
    }

    sink.state.phase = Phase::Main;
}

/// `work.rs`'s handler for a parked start of turn (R113). The `triggers` step settles the queue itself, as
/// work drains ahead of it: the remainder must finish the queue, not jump it.
pub fn run_owed_start_of_turn(sink: &mut EngineSink, item: &WorkItem) {
    let Some(player) = turn_player_of(&item.resume.data) else {
        return;
    };
    let step = item.resume.step.as_str();

    if step == START_BRITTLE_STEP || step == START_ANIMATE_STEP {
        after_start_stage(sink, player, step, due_before_of(&item.resume.data));
        return;
    }

    if step == START_DELAYED_STEP {
        let due_before = due_before_of(&item.resume.data);
        if !check_before_delayed(sink) {
            if sink.state.result.is_none() {
                owe_start_of_turn(sink, player, START_DELAYED_STEP, Some(due_before));
            }
            return;
        }
        start_of_turn_delayed(sink, player, due_before);
        return;
    }

    if step == START_SETTLE_STEP {
        start_of_turn_settle(sink, player);
        return;
    }

    if step == START_TRIGGERS_STEP {
        crate::triggers::settle(sink, crate::triggers::SettleOptions::default());
        if sink.state.result.is_some() {
            return;
        }
        if sink.state.pending.is_some() {
            owe_start_of_turn(sink, player, START_TRIGGERS_STEP, None);
            return;
        }
        start_of_turn_draw(sink, player);
        return;
    }

    if sink.state.result.is_none() {
        sink.state.phase = Phase::Main;
    }
}

/// Cleanup (§2.2) clears §5.1's `returnToHandAtEndOfTurn` (R155), which §10.5 step 7 set and R68's
/// end-of-turn queue acted on; left set, the card would return every later turn (R153). R152: §8 #96's
/// lockout ends with its turn; `start_turn` is the backstop.
pub fn clear_return_flags(state: &mut GameState) {
    // Both turn logs: a Spell cast on the other's turn is over too (§6.2, R155). A cast on draw logs no play
    // (R2179002), so flagged graveyard cards are cleared too; all left are this turn's.
    for player in PLAYER_IDS {
        let mut ids: IndexSet<String> = state.players[player]
            .turn_log
            .played_ids
            .iter()
            .cloned()
            .collect();
        ids.extend(
            state.players[player]
                .graveyard
                .iter()
                .filter(|card| card.return_to_hand_at_end_of_turn == Some(true))
                .map(|card| card.id.clone()),
        );
        for id in ids {
            if let Some(card) = find_instance_mut(state, &id)
                && card.return_to_hand_at_end_of_turn == Some(true)
            {
                card.return_to_hand_at_end_of_turn = None;
                // R429, R766: the price noted for the return ends with it.
                crate::resolve::forget_return_price(card);
            }
        }
    }
}

fn cleanup(sink: &mut EngineSink, player: PlayerId) {
    crate::modifiers::expire_modifiers(sink, player);
    // R1174000: then Frozen Units whose thaw is due thaw.
    crate::freeze::thaw_at_cleanup(sink, player);
    // R3548002: then the Warhero Tokens' game-wide worth grows, once any has been minted.
    crate::warhero::grow_at_cleanup(sink);
    // R5237002: kept only in a game holding a Felinors vs Humans card (R7186000: or once kept), so no other
    // game's hash moves.
    let keeps_float = crate::recursion_log::fvh_kept(sink.state);
    let side = &mut sink.state.players[player];
    side.turn_log.unspent_at_end = Some(side.mana.current);
    // R5237002: and the Float `query::float_last_turn` reads through their next turn, never reset.
    if keeps_float {
        side.last_float = Some(side.mana.current);
    }
    let handed_over = side.ai_turn;
    if handed_over {
        crate::traps::end_handed_over_turn(sink);
    }
    sink.state.players[player].ai_turn = false;
    // R1183002: the autopilot played this turn and ends with it.
    sink.state.players[player].autopilot = None;
    // R1844001: so does the Pareto hint.
    sink.state.players[player].pareto_hint = None;
    clear_return_flags(sink.state);
    // R637: a Temporary card still in `player`'s hand is discarded now, after every end-of-turn step.
    crate::temporary::discard_temporary_cards(sink, player);
    crate::bind::count_down_binds(sink, player);
    // §2.2, B3.1 rule 4 (R383): last, animated cards go home to the backrow, so their end-of-turn text ran as
    // Units. A test may stand in.
    #[cfg(feature = "testkit")]
    let double = crate::testkit::seams::return_at_cleanup_double();
    #[cfg(not(feature = "testkit"))]
    let double: Option<fn(&mut EngineSink, PlayerId)> = None;
    match double {
        Some(double) => double(sink, player),
        None => crate::animated::return_at_cleanup(sink, player),
    }
}

// End of turn (§2.2, R62, R113, R117)

/// R113: a paused end of turn's `resume.hook`; no `Script` can hold the name.
pub const END_OF_TURN_WORK: &str = "@endOfTurn";

/// Which part of R62's order is owed: `triggers` the queue, before `turnEnded`; `window` its settle (§10.3)
/// and the rest; `delayed` the effects still due; `cleanup` their settle, cleanup and the rest; `next`
/// cleanup's settle (animated cards return last, B3.1), the cap and the next turn.
const END_TRIGGERS_STEP: &str = "triggers";
const END_WINDOW_STEP: &str = "window";
const END_DELAYED_STEP: &str = "delayed";
const END_CLEANUP_STEP: &str = "cleanup";
const END_NEXT_STEP: &str = "next";
/// Jlore Jlards' last step (§19.1): the new hand's draw is owed ahead of it, and its settle, the cap and the next
/// turn are owed by it.
const END_HAND_STEP: &str = "hand";

/// Whose turn a parked boundary is, read defensively: it came through JSON (§10.1).
fn turn_player_of(data: &IndexMap<String, Value>) -> Option<PlayerId> {
    let player = data.get("player").and_then(Value::as_str);
    PLAYER_IDS.into_iter().find(|id| Some(id.as_str()) == player)
}

/// Park the rest of the end of turn (R113) at `state.workCursor`, behind the pausing scope's own remainder,
/// keeping R62's order. R117: owe as you pause, never in advance, so an inner `settle` cannot take or re-run
/// it (§10.5, R1).
fn owe_end_of_turn(sink: &mut EngineSink, player: PlayerId, step: &str, due_before: Option<u32>) {
    crate::work::owe(sink, boundary_resume(END_OF_TURN_WORK, player, step, due_before));
}

/// End the active player's turn and start the next, unless the cap ends the game (§2.5, R2), in R62's order:
/// triggers, trap window, delayed effects, cleanup, cap. A pausing stage owes the rest, so cleanup never
/// closes the log before its last traps.
pub fn end_turn(sink: &mut EngineSink) {
    // R5432000: what a turn's end pushes is the game's, in the fuzz monitor's run record.
    let frame = crate::causes::open_game(sink, crate::causes::Step::Root);
    #[cfg(feature = "testkit")]
    let run_from = crate::testkit::seams::open_span(sink);
    end_turn_now(sink);
    #[cfg(feature = "testkit")]
    crate::testkit::seams::close_game_span(sink, run_from, crate::testkit::seams::GameStep::Turn);
    crate::causes::close(sink, frame);
}

fn end_turn_now(sink: &mut EngineSink) {
    let player = sink.state.active;
    sink.state.phase = Phase::End;

    // R7771003: "Unranked rk0"'s "End of turn: Destroy this", collected with the end-of-turn hooks' settle.
    crate::ranks::destroy_unranked_at_end_of_turn(sink, player);
    // R7770010, R7770011: the lane sigils pulse and they and the bulwarks count a turn down.
    crate::effects::lanes::pulse_at_turn_end(sink);
    // R68: hand and graveyard holders too (§5.1's return spells).
    let _ = crate::triggers::queue_hooks_in_trigger_order(sink, HookName::EndOfTurn, Some(player));
    // R7770001: then the other side's "End of EITHER player's turn".
    let _ = crate::triggers::queue_each_turn_hooks(sink, player);
    crate::triggers::settle(sink, crate::triggers::SettleOptions::default());
    if sink.state.result.is_some() {
        return;
    }
    if sink.state.pending.is_some() {
        // The queue is not empty: owe the whole rest of R62's order.
        owe_end_of_turn(sink, player, END_TRIGGERS_STEP, None);
        return;
    }

    end_of_turn_after_triggers(sink, player);
}

/// R62 from `turnEnded` on, sent before the window as its traps read it (`unspentMana`). R100: the window is
/// the one place a `turnEnded` trap fires; other triggers on it queue as usual.
fn end_of_turn_after_triggers(sink: &mut EngineSink, player: PlayerId) {
    let ended = GameEvent::TurnEnded {
        player,
        turn: sink.state.turn,
        unspent_mana: crate::query::unspent_mana_of(&*sink.state, player),
    };
    sink.events.push(ended.clone());

    // §2.2's trap window: a prompt pauses it (§9.3), parking its unreached traps; the later steps park behind
    // them.
    let _ = crate::traps::run_trap_window(sink, &ended);
    if sink.state.result.is_some() {
        return;
    }
    if sink.state.pending.is_some() {
        owe_end_of_turn(sink, player, END_WINDOW_STEP, None);
        return;
    }

    end_of_turn_window_settle(sink, player);
}

/// §10.3 after the window: what its traps wake resolves before R62's delayed effects, not behind the next
/// turn's hooks; a trigger finishing the opponent wins now (§4.5 step 2).
fn end_of_turn_window_settle(sink: &mut EngineSink, player: PlayerId) {
    crate::triggers::settle(sink, crate::triggers::SettleOptions::default());
    if sink.state.result.is_some() {
        return;
    }
    if sink.state.pending.is_some() {
        owe_end_of_turn(sink, player, END_WINDOW_STEP, None);
        return;
    }

    let due_before = sink.state.next_seq;
    end_of_turn_after_window(sink, player, due_before);
}

/// R62's tail: the end-of-turn delayed effects, then (`end_of_turn_delayed_settle`) the rest.
fn end_of_turn_after_window(sink: &mut EngineSink, player: PlayerId, due_before: u32) {
    run_delayed(sink, Phase::End, player, due_before);
    if sink.state.result.is_some() {
        return;
    }
    if sink.state.pending.is_some() {
        // The entries still due stay in `state.delayed` for the same step (R68's order).
        owe_end_of_turn(sink, player, END_DELAYED_STEP, Some(due_before));
        return;
    }

    // R7767006: then their max mana upkeep (VG #190's Payday Loan).
    crate::mana::pay_max_mana_upkeep(sink, player);
    // R4154000, R7203000: then the active player's Burn ticks once and goes, then the delayed settle.
    crate::afflictions::tick_burn_at_turn_end(sink, player);
    // R4440050: then an end-of-turn Black Hole pulls, as one does at the start (R3554001).
    crate::geometry::pull_at_turn_end(sink, player);
    end_of_turn_delayed_settle(sink, player);
}

/// §10.3 after the delayed effects, as after the window; then cleanup, the turn cap, the next turn.
fn end_of_turn_delayed_settle(sink: &mut EngineSink, player: PlayerId) {
    crate::triggers::settle(sink, crate::triggers::SettleOptions::default());
    if sink.state.result.is_some() {
        return;
    }
    if sink.state.pending.is_some() {
        owe_end_of_turn(sink, player, END_CLEANUP_STEP, None);
        return;
    }

    cleanup(sink, player);
    end_of_turn_cleanup_settle(sink, player);
}

/// R846: spend one owed extra turn of the player whose turn ended; true if one was. `None` at 0 keeps it out
/// of the hash until one is owed.
fn take_owed_extra_turn(sink: &mut EngineSink, player: PlayerId) -> bool {
    let owed = sink.state.players[player].extra_turns.unwrap_or(0);
    if owed <= 0 {
        return false;
    }
    let left = owed - 1;
    sink.state.players[player].extra_turns = if left == 0 { None } else { Some(left) };
    if left == 0 {
        sink.events.push(GameEvent::ModifierChanged {
            player,
            modifier_id: EXTRA_TURN_MODIFIER_ID.to_string(),
            added: false,
        });
    }
    true
}

/// §10.3 after cleanup: its events (My Pawn reaching the graveyard, R152) resolve before the turn cap and the
/// next turn (R62).
fn end_of_turn_cleanup_settle(sink: &mut EngineSink, player: PlayerId) {
    crate::triggers::settle(sink, crate::triggers::SettleOptions::default());
    if sink.state.result.is_some() {
        return;
    }
    if sink.state.pending.is_some() {
        owe_end_of_turn(sink, player, END_NEXT_STEP, None);
        return;
    }

    // R155: a return Spell cast while cleanup's events were answered was flagged after cleanup; clear it
    // while this turn's logs name it, or it returns at its caster's next turn end.
    clear_return_flags(sink.state);

    if crate::jlards::is_jlards(sink.state) {
        crate::jlards::turn::play_out_hand(sink, player);
        // R59: after the whole draw, as at a duel's turn start; one that asked owes it to its chain (R158).
        if !crate::work::paused(sink) {
            crate::state_check::state_check(sink);
        }
        end_of_turn_hand_settle(sink, player);
        return;
    }

    end_of_turn_next(sink, player);
}

/// §19.1: what the new hand's casts woke resolves before the next turn (§10.3).
fn end_of_turn_hand_settle(sink: &mut EngineSink, player: PlayerId) {
    crate::triggers::settle(sink, crate::triggers::SettleOptions::default());
    if sink.state.result.is_some() {
        return;
    }
    if sink.state.pending.is_some() {
        owe_end_of_turn(sink, player, END_HAND_STEP, None);
        return;
    }
    // R155: a Spell cast on that draw never returns to a hand.
    clear_return_flags(sink.state);
    end_of_turn_next(sink, player);
}

/// The end of a turn past every step of it: the puzzle's stop, the turn cap, the next turn.
fn end_of_turn_next(sink: &mut EngineSink, player: PlayerId) {
    // R8352001: a puzzle game stops here, past every end-of-turn step and before the next start of turn; it
    // reads no turn cap and takes no owed extra turn.
    if crate::puzzle::is_puzzle(sink.state) {
        if crate::puzzle::stops_after_turn_of(sink.state, player) {
            end_game(sink, Winner::Draw, GameOverReason::PuzzleSubmitted);
            return;
        }
        start_turn(sink, opponent_of(player));
        return;
    }

    if sink.state.turn >= TURN_CAP_PLAYER_TURNS {
        // §19.5: the one with more Valor wins.
        let leader = crate::jlards::glory::valor_leader(sink.state);
        if leader != Winner::Draw {
            end_game(sink, leader, GameOverReason::Valor);
            return;
        }
        end_game(sink, Winner::Draw, GameOverReason::TurnCap);
        return;
    }

    // R846: an owed extra turn starts the same player's turn again, counting toward the cap above.
    if take_owed_extra_turn(sink, player) {
        begin_turn(sink, player, true);
        return;
    }

    start_turn(sink, opponent_of(player));
}

/// `work.rs`'s handler for a parked end of turn (R113). The `triggers` step settles the queue itself, as at
/// the start (R62); the item is off the queue, so that `settle` cannot re-run it.
pub fn run_owed_end_of_turn(sink: &mut EngineSink, item: &WorkItem) {
    let Some(player) = turn_player_of(&item.resume.data) else {
        return;
    };
    let step = item.resume.step.as_str();

    if step == END_TRIGGERS_STEP {
        crate::triggers::settle(sink, crate::triggers::SettleOptions::default());
        if sink.state.result.is_some() {
            return;
        }
        if sink.state.pending.is_some() {
            owe_end_of_turn(sink, player, END_TRIGGERS_STEP, None);
            return;
        }
        end_of_turn_after_triggers(sink, player);
        return;
    }

    if step == END_WINDOW_STEP {
        end_of_turn_window_settle(sink, player);
        return;
    }

    if step == END_CLEANUP_STEP {
        end_of_turn_delayed_settle(sink, player);
        return;
    }

    if step == END_NEXT_STEP {
        end_of_turn_cleanup_settle(sink, player);
        return;
    }

    if step == END_HAND_STEP {
        end_of_turn_hand_settle(sink, player);
        return;
    }

    // `delayed`: a delayed effect asked, and the answer has finished it.
    let due_before = due_before_of(&item.resume.data);
    if !check_before_delayed(sink) {
        if sink.state.result.is_none() {
            owe_end_of_turn(sink, player, END_DELAYED_STEP, Some(due_before));
        }
        return;
    }
    end_of_turn_after_window(sink, player, due_before);
}

pub fn concede(sink: &mut EngineSink, player: PlayerId) {
    end_game(sink, opponent_of(player), GameOverReason::Concede);
}

// R36: `DrawOfferState` keeps no count, so one offer a turn; more needs a count on the state.
const _: () = assert!(
    DRAW_OFFERS_PER_TURN == 1,
    "R36: turn.rs's can_offer_draw plays one draw offer a turn"
);

/// R36: only the active player offers, once per turn, and a declined offer blocks 3 of their turns.
pub fn can_offer_draw(state: &GameState, player: PlayerId) -> bool {
    if state.active != player || state.phase != Phase::Main {
        return false;
    }
    let offer = &state.players[player].draw_offer;
    let offered_this_turn = offer.offered_turn == Some(state.turn);
    if i32::from(offered_this_turn) >= DRAW_OFFERS_PER_TURN {
        return false;
    }
    let blocked_until = offer.blocked_until.unwrap_or(0);
    state.players[player].turns_started >= blocked_until
}

pub fn offer_draw(sink: &mut EngineSink, player: PlayerId) {
    sink.state.players[player].draw_offer.offered_turn = Some(sink.state.turn);
    sink.events.push(GameEvent::DrawOffered { player });
}

/// R36: has `player` an unanswered offer from the active opponent this turn? `legal_actions` and the reducer
/// both ask. R269: an offer lapses with its turn, blocking nothing.
pub fn has_standing_draw_offer(state: &GameState, player: PlayerId) -> bool {
    let offering = opponent_of(player);
    state.active == offering && state.players[offering].draw_offer.offered_turn == Some(state.turn)
}

/// R269: the player whose draw offer stands, or `None`; public, so `view_for` shows both seats.
pub fn standing_draw_offer(state: &GameState) -> Option<PlayerId> {
    // R216: no offer stands once the game is over.
    if state.result.is_some() {
        return None;
    }
    if has_standing_draw_offer(state, opponent_of(state.active)) {
        Some(state.active)
    } else {
        None
    }
}

pub fn answer_draw(sink: &mut EngineSink, player: PlayerId, accept: bool) {
    sink.events.push(GameEvent::DrawAnswered { player, accept });
    let offering = opponent_of(player);
    // §2.5, R36: answered once; the per-turn limit needs no record, as a decline blocks this turn and an
    // accept ends the game.
    sink.state.players[offering].draw_offer.offered_turn = None;
    if accept {
        end_game(sink, Winner::Draw, GameOverReason::DrawAccepted);
        return;
    }
    // R36: the next DRAW_OFFER_BLOCK_TURNS turns of theirs are blocked, counting from the next one.
    let side = &mut sink.state.players[offering];
    side.draw_offer.blocked_until = Some(side.turns_started + DRAW_OFFER_BLOCK_TURNS + 1);
}
