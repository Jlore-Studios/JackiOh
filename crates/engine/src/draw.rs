//! Drawing, fatigue, the hand cap, cast-on-draw chains and the library cap (SPEC §2.4, R3, R4, R58, R80),
//! R151's arrival hook, and draw loops resuming across a prompt (§9.3, §10.6, R113, R117, R122). B5: draw
//! counts (E4), draw limits (E3), `castOnDraw` (E39), a cast-on-draw Unit with no zone (R457, R459).
//!
//! A moved card passes as `&mut CardInstance` or by value; later writes go through `find_instance_mut`.

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::config::{CAST_ON_DRAW_ACTION_CAP, CAST_ON_DRAW_CHAIN_CAP, FATIGUE_DAMAGE, SETUP_TURN};
use crate::query::HandSide;
use crate::script::{DrawLimit, DrawLimitPlayer, EngineSink, HookArgs};
use crate::state::{
    CardInstance, DrawCount, GameState, Resume, WorkItem, find_instance_mut, json_count, new_instance,
};
use crate::wire::{
    CardType, Enchantment, GameEvent, LibraryOverflowOutcome, PLAYER_IDS, PlayerId, Row, SetName, Zone,
    is_player_id, opponent_of,
};
use crate::work::engine_resume;

/// R151: a start-of-game hook also runs when its card arrives in a hand or library (§2.1 step 4, R43), or a
/// later copy (R78) would cost 0 for ever; a rerun is safe. Not in `zones::move_to_zone`: it needs the sink's
/// rng, which a fresh `Rng` would repeat.
pub(crate) fn run_arrival_hooks(sink: &mut EngineSink, instance: &CardInstance) {
    // §9.3, R113: a question pauses the clause's rest on `state.work`; a draw loop around it owes its own.
    let whole = crate::prompts::run_start_of_game(sink, instance, instance.owner);
    // MD-B18, R925: a hand arrival then runs "When this enters your hand", after R151's clause.
    if whole
        && let Some(live) = crate::state::find_instance(sink.state, &instance.id).cloned()
        && matches!(live.zone, Zone::Hand { .. })
    {
        crate::prompts::run_enters_hand(sink, &live, live.owner);
    }
}

/// #75: turns an empty-library draw into a Rush Token card.
fn infinite_reserves_source(sink: &EngineSink, player: PlayerId) -> Option<CardInstance> {
    for slot in crate::zones::slots_of(player, Row::Backrow) {
        // R1487000: a face-down card's text sleeps.
        if let Some(card) = crate::zones::card_at(sink.state, slot)
            && !crate::preview::lasting_text_off(sink.state, card)
            && crate::scripts::script_of(sink.state, card)
                .flags()
                .infinite_reserves
                == Some(true)
        {
            return Some(card.clone());
        }
    }
    None
}

/// R4353020 (S+ #79): `player` takes no fatigue damage (`fatigueImmune`, for good).
pub fn fatigue_immune(state: &GameState, player: PlayerId) -> bool {
    state.players[player]
        .mods
        .iter()
        .any(|modifier| matches!(modifier.kind, crate::state::ModifierKind::FatigueImmune))
}

/// R3553002 (S+ #30): turns its controller's first draw each turn into a Warhero Token.
fn warhero_draws_source(sink: &EngineSink, player: PlayerId) -> Option<CardInstance> {
    for slot in crate::zones::slots_of(player, Row::Backrow) {
        // R1487000: a face-down card's text sleeps.
        if let Some(card) = crate::zones::card_at(sink.state, slot)
            && !crate::preview::lasting_text_off(sink.state, card)
            && crate::scripts::script_of(sink.state, card).flags().warhero_draws == Some(true)
        {
            return Some(card.clone());
        }
    }
    None
}

/// Where `add_to_hand` put a card.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub enum AddToHandOutcome {
    Hand,
    Burned,
}

/// §2.4, R4: a card entering a full hand (`query::room_in`, R1143) burns; unit tokens vanish (R11). Every
/// card reaching a hand comes here, so callers read the outcome.
pub fn add_to_hand(sink: &mut EngineSink, instance: &mut CardInstance) -> AddToHandOutcome {
    add_to_hand_at(sink, instance, None)
}

/// R8190000: `instance` may become `rare`, off its side stream; a catalog without `rare` rolls nothing.
fn swap_for_rare(sink: &mut EngineSink, instance: &mut CardInstance, rare: &str, stream: &str, odds: i32) {
    if crate::catalog::find_def(Some(&*sink.state), rare).is_none() {
        return;
    }
    let key = format!("{}:{}", instance.id, sink.rng.cursor());
    if crate::rng::rare_side_roll(&sink.state.seed, stream, &key, odds) {
        instance.def_id = rare.to_string();
        crate::texts::note_text(sink.state, rare);
    }
}

/// The rare swaps of a card reaching a hand undrawn.
fn roll_rare_swaps(sink: &mut EngineSink, instance: &mut CardInstance) {
    use crate::config::{
        DRONE_CORE_XXX_DEF_ID, DRONE_CORE_XXX_ODDS_DENOMINATOR, DRONE_CORE_XXX_STREAM, WARHERO_TAG_DEF_ID,
        WARHERO_TAG_ODDS_DENOMINATOR, WARHERO_TAG_STREAM, WARHERO_TOKEN_DEF_ID,
    };
    if matches!(instance.zone, Zone::Library { .. }) {
        return;
    }
    // R8190005: never one with a card fused into it (R9455000): the swap would lose it.
    if instance.def_id == WARHERO_TOKEN_DEF_ID {
        swap_for_rare(
            sink,
            instance,
            WARHERO_TAG_DEF_ID,
            WARHERO_TAG_STREAM,
            WARHERO_TAG_ODDS_DENOMINATOR,
        );
    }
    // R8566018: nor Drone Core XXX itself, a card fused into it or not (R9455000).
    if !crate::catalog::is_card(&instance.def_id, DRONE_CORE_XXX_DEF_ID)
        && crate::catalog::find_def(Some(&*sink.state), &instance.def_id)
            .is_some_and(|def| def.tags.contains(&crate::wire::Tag::DroneCore))
    {
        swap_for_rare(
            sink,
            instance,
            DRONE_CORE_XXX_DEF_ID,
            DRONE_CORE_XXX_STREAM,
            DRONE_CORE_XXX_ODDS_DENOMINATOR,
        );
    }
}

/// R3558000: `add_to_hand` at a named end; absent is the right end (§3).
pub fn add_to_hand_at(
    sink: &mut EngineSink,
    instance: &mut CardInstance,
    at: Option<HandSide>,
) -> AddToHandOutcome {
    let full = crate::query::room_in(sink.state, instance.owner, crate::zones::OffFieldZone::Hand) == 0;
    if full {
        // R5355000: the face it burned with, read before the move.
        let radiant = instance.radiant.then_some(true);
        let landed = crate::zones::move_to_zone(
            sink.state,
            instance,
            crate::zones::OffFieldZone::Graveyard,
            Default::default(),
        );
        sink.events.push(GameEvent::Burned {
            instance_id: instance.id.clone(),
            def_id: instance.def_id.clone(),
            owner: instance.owner,
            radiant,
        });
        // B5 E5: where it landed; a unit token nowhere (R11).
        crate::zones::report_graveyard_landing(sink, instance, landed);
        return AddToHandOutcome::Burned;
    }
    roll_rare_swaps(sink, instance);
    crate::zones::move_to_zone(
        sink.state,
        instance,
        crate::zones::OffFieldZone::Hand,
        crate::zones::MoveToZoneOptions {
            hand_left: (at == Some(HandSide::Left)).then_some(true),
            ..Default::default()
        },
    );
    sink.events.push(GameEvent::AddedToHand {
        player: instance.owner,
        instance_id: instance.id.clone(),
        def_id: instance.def_id.clone(),
        creator: None,
    });
    // R151: a start-of-game clause runs on arrival.
    run_arrival_hooks(sink, instance);
    AddToHandOutcome::Hand
}

/// Where `shuffle_into_library` put a card.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub enum ShuffleInOutcome {
    Library,
    Dropped,
}

/// R316: the `libraryOverflow` report for `instance`.
fn library_overflow(
    instance: &CardInstance,
    outcome: LibraryOverflowOutcome,
    copy_of: Option<&str>,
) -> GameEvent {
    GameEvent::LibraryOverflow {
        player: instance.owner,
        instance_id: instance.id.clone(),
        def_id: instance.def_id.clone(),
        outcome,
        radiant: if instance.radiant { Some(true) } else { None },
        // R316: a never-made copy is judged by the card it copies, maybe face-down.
        copy_of: if outcome == LibraryOverflowOutcome::NotCreated {
            copy_of.map(str::to_string)
        } else {
            None
        },
    }
}

/// R80: at LIBRARY_CAP (`query::room_in`) no copy is made and an existing card goes to its owner's graveyard
/// (a unit token ceases, R11, as it does entering any library, R4821000); one already there stays, with no
/// second `enteredGraveyard` (C #30's).
///
/// R316: `libraryOverflow` reports the refusal (§10.3); `copy_of` keeps a face-down trap's copy as secret as
/// the trap.
pub fn shuffle_into_library(
    sink: &mut EngineSink,
    instance: &mut CardInstance,
    existing: bool,
    copy_of: Option<&str>,
) -> ShuffleInOutcome {
    into_library(sink, instance, existing, copy_of, Placement::Random)
}

/// R2657003: a Traded card goes in below the top (one rng draw), so the next draw cannot bring it back; into
/// an empty deck it is the only card.
pub fn shuffle_into_library_below_top(
    sink: &mut EngineSink,
    instance: &mut CardInstance,
) -> ShuffleInOutcome {
    into_library(sink, instance, true, None, Placement::BelowTop)
}

/// A random slot, a named end (ME-DECK-BOTTOM), or a random slot under the top (R2657003).
#[derive(Clone, Copy)]
enum Placement {
    Random,
    End(crate::ownership::LibraryEnd),
    BelowTop,
}

/// A fresh card put at a named end of its owner's library (Meditative #49, ME-DECK-BOTTOM), no rng drawn.
pub fn put_into_library(
    sink: &mut EngineSink,
    instance: &mut CardInstance,
    existing: bool,
    copy_of: Option<&str>,
    end: crate::ownership::LibraryEnd,
) -> ShuffleInOutcome {
    into_library(sink, instance, existing, copy_of, Placement::End(end))
}

fn into_library(
    sink: &mut EngineSink,
    instance: &mut CardInstance,
    existing: bool,
    copy_of: Option<&str>,
    end: Placement,
) -> ShuffleInOutcome {
    let library_len = sink.state.players[instance.owner].library.len() as i32;
    if crate::query::room_in(sink.state, instance.owner, crate::zones::OffFieldZone::Library) == 0 {
        if !existing {
            sink.events.push(library_overflow(
                instance,
                LibraryOverflowOutcome::NotCreated,
                copy_of,
            ));
            return ShuffleInOutcome::Dropped;
        }
        let owner = instance.owner;
        let in_own_graveyard = crate::state::find_instance(sink.state, &instance.id)
            .is_some_and(|live| matches!(live.zone, Zone::Graveyard { player } if player == owner));
        if in_own_graveyard {
            sink.events.push(library_overflow(
                instance,
                LibraryOverflowOutcome::Graveyard,
                copy_of,
            ));
            return ShuffleInOutcome::Dropped;
        }
        if crate::zones::is_unit_token(sink.state, instance) {
            crate::zones::move_to_zone(
                sink.state,
                instance,
                crate::zones::OffFieldZone::Exile,
                Default::default(),
            );
            sink.events.push(library_overflow(
                instance,
                LibraryOverflowOutcome::Ceased,
                copy_of,
            ));
            return ShuffleInOutcome::Dropped;
        }
        let landed = crate::zones::move_to_zone(
            sink.state,
            instance,
            crate::zones::OffFieldZone::Graveyard,
            Default::default(),
        );
        sink.events.push(library_overflow(
            instance,
            LibraryOverflowOutcome::Graveyard,
            copy_of,
        ));
        crate::zones::report_graveyard_landing(sink, instance, landed);
        return ShuffleInOutcome::Dropped;
    }
    // ME-DECK-BOTTOM: a named end draws no rng (R80's cap still applies, above).
    let position = match end {
        Placement::Random => sink.rng.int(library_len + 1),
        Placement::End(crate::ownership::LibraryEnd::Top) => 0,
        Placement::End(crate::ownership::LibraryEnd::Bottom) => library_len,
        // R2657003: under the top card, or the top of an empty deck.
        Placement::BelowTop if library_len == 0 => 0,
        Placement::BelowTop => 1 + sink.rng.int(library_len),
    };
    let moved = crate::zones::move_to_zone(
        sink.state,
        instance,
        crate::zones::OffFieldZone::Library,
        crate::zones::MoveToZoneOptions {
            position: Some(crate::zones::LibraryPosition::At(position)),
            ..Default::default()
        },
    );
    // R11, R4821000: a unit token ceased on the way in: reported as a full library would, no `shuffledIn`
    // (R1838001), no roll. The slot was still drawn, keeping later rng draws in place.
    if moved == crate::zones::MoveResult::Vanished {
        sink.events.push(library_overflow(
            instance,
            LibraryOverflowOutcome::Ceased,
            copy_of,
        ));
        return ShuffleInOutcome::Dropped;
    }
    // R311: the owner watched the card resolve, so a shuffle-in is open to them; the slot is not (R97).
    if let Some(live) = find_instance_mut(sink.state, &instance.id) {
        crate::own_library::show_to_owner(live);
    }
    crate::own_library::show_to_owner(instance);
    sink.events.push(GameEvent::ShuffledIn {
        player: instance.owner,
        instance_id: instance.id.clone(),
        def_id: instance.def_id.clone(),
        position,
        creator: None,
    });
    // R151: R43 names a library too, so a card shuffled back rolls.
    run_arrival_hooks(sink, instance);
    ShuffleInOutcome::Library
}

/// `Limited`: a draw limit stopped it (B5 E3, R457); nothing happened.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub enum DrawOutcome {
    Drawn,
    Cast,
    Burned,
    Fatigue,
    Token,
    Limited,
    /// Jlore Jlards (§19.1): no card in the library or the graveyard, so nothing happened.
    Nothing,
}

// Draw limits, draw counts and cast on draw (B5 E3, E4, E39)

/// B5 E4, R457: the draws `player` made this turn, fatigue ones included, limited ones not (§2.2); setup's
/// (§2.1) count toward nothing.
pub fn draws_this_turn(state: &GameState, player: PlayerId) -> i32 {
    match state.players[player].draws {
        Some(draws) if draws.turn == state.turn => draws.count,
        _ => 0,
    }
}

/// Count a draw; its number this turn for `drawn`. None in setup: R225's opening Quickdraw has its own event,
/// and numbers would reveal it (§9.1, R97).
fn count_draw(state: &mut GameState, player: PlayerId) -> Option<i32> {
    if state.turn == SETUP_TURN {
        return None;
    }
    let count = draws_this_turn(state, player) + 1;
    state.players[player].draws = Some(DrawCount {
        turn: state.turn,
        count,
    });
    Some(count)
}

/// The cards whose static text is in force on `player`'s side, a backrow Unit included (R1081000, R1824000):
/// the auras' source (§10.4 layer 5). Vanilla cards (§6.3) and face-down ones (R1487000) have none.
fn text_on_field(state: &GameState, player: PlayerId) -> Vec<&CardInstance> {
    crate::zones::acting_on(state, player, crate::zones::StandingAt::AmongUnits)
        .into_iter()
        // R1487000: a face-down card's text sleeps.
        .filter(|card| !crate::preview::lasting_text_off(state, card))
        .collect()
}

fn limit_binds(limit: &DrawLimit, controller: PlayerId, player: PlayerId) -> bool {
    player_binds(limit.player, controller, player)
}

/// Whether `who`, read relative to a card's controller, names `player`.
fn player_binds(who: DrawLimitPlayer, controller: PlayerId, player: PlayerId) -> bool {
    if who == DrawLimitPlayer::Both {
        return true;
    }
    if who == DrawLimitPlayer::SelfSide {
        player == controller
    } else {
        player == opponent_of(controller)
    }
}

/// B5 E3, R457: `player`'s draw limit per turn, or `None`; the lowest `Script.draw_limit` holds.
pub fn draw_limit_of(state: &GameState, player: PlayerId) -> Option<i32> {
    let mut lowest: Option<i32> = None;
    for side in PLAYER_IDS {
        for card in text_on_field(state, side) {
            let script = crate::scripts::script_of(state, card);
            let Some(hook) = script.draw_limit.as_ref() else {
                continue;
            };
            for limit in hook(HookArgs {
                state,
                self_: card,
                radiant: card.radiant,
            }) {
                if !limit_binds(&limit, card.controller, player) {
                    continue;
                }
                let count = limit.count.max(0);
                lowest = Some(match lowest {
                    None => count,
                    Some(low) => low.min(count),
                });
            }
        }
    }
    lowest
}

/// R800: whether `player`'s hand is guarded from an effect's discard (`Script.discard_guard`, off their
/// turn). A discard paid as a price (R384, R450) never asks.
pub fn discard_guarded(state: &GameState, player: PlayerId) -> bool {
    if state.active == player {
        return false;
    }
    PLAYER_IDS.into_iter().any(|side| {
        text_on_field(state, side).into_iter().any(|card| {
            let script = crate::scripts::script_of(state, card);
            script.discard_guard.as_ref().is_some_and(|hook| {
                hook(HookArgs {
                    state,
                    self_: card,
                    radiant: card.radiant,
                })
                .into_iter()
                .any(|who| player_binds(who, card.controller, player))
            })
        })
    })
}

/// B5 E3, R457: whether `player` has used up their draw limit this turn. A stopped draw only reports
/// `drawLimited` (public); every draw asks, one from the opponent's deck (E16) too.
pub fn draw_blocked(sink: &mut EngineSink, player: PlayerId) -> bool {
    // R9249020: no draw and no fatigue, unreported.
    if crate::skirmish::is_skirmish(sink.state) {
        return true;
    }
    // §19.1: the next turn's hand is dealt whole.
    if crate::jlards::turn::deals_hand(sink.state, player) {
        return false;
    }
    let Some(limit) = draw_limit_of(sink.state, player) else {
        return false;
    };
    if draws_this_turn(sink.state, player) < limit {
        return false;
    }
    sink.events.push(GameEvent::DrawLimited { player });
    true
}

/// Whether the card carries the `castOnDraw` enchantment.
fn enchanted_cast_on_draw(card: &CardInstance) -> bool {
    card.enchantments
        .iter()
        .flatten()
        .any(|entry| matches!(entry, Enchantment::CastOnDraw))
}

/// §2.4, R58, B5 E39: whether the drawn card casts itself: printed, enchanted, or as the last Spell's text
/// (B5 E14, R547).
pub fn casts_on_draw(state: &GameState, card: &CardInstance) -> bool {
    crate::scripts::script_of(state, card).flags().cast_on_draw == Some(true)
        || enchanted_cast_on_draw(card)
        || crate::subsystems::copied_text::copied_casts_on_draw(state, card)
}

/// R459 (Classic+ #26): a cast-on-draw Unit goes free into the leftmost open unit zone (R64, R70), or uncast
/// to the hand, as past R58's cap. Other cards are cast wherever (§10.5, R138). R5966000: a GIGA's fit.
pub(crate) fn room_to_cast(state: &GameState, player: PlayerId, card: &CardInstance) -> bool {
    if crate::faces::card_type_of(state, card) != CardType::Unit {
        return true;
    }
    crate::giga::open_anchor(state, player, card, Row::Units).is_some()
}

// Drawing across a prompt (§9.3, §10.6, R113, R117, R122)

/// §2.4's two loops can pause on a prompt: the chain in `complete_draw` (a cast is a whole play, R70) and the
/// "draw N" loop in `draw` (each draw its own chain, R58). Choices are state (§9.3), so each gates on
/// `work::paused` and parks its debt (R113, R122): `DRAW_CHAIN_WORK` one draw at `chain`, so R58's cap bounds
/// a split chain; `DRAW_COUNT_WORK` `count` draws. R117: parked at the pause, so a loop inside (a cast's Cry)
/// cannot take or re-run them, and the chain finishes first (R113). A paused draw replays exactly (§10.1); an
/// ended game (R3) parks nothing.
pub const DRAW_CHAIN_WORK: &str = "@drawChain";

const DRAW_CHAIN_STEP: &str = "chain";

/// R58: one more draw continuing a chain, at its count; `owns` when its own draw began the chain (R217), so
/// this item closes `state.cast_chain`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub struct OwedDrawChain {
    pub player: PlayerId,
    pub chain: i32,
    pub owns: bool,
}

/// A draw's place in a cast-on-draw chain: casts so far, and whether it closes the chain (R217).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub struct ChainLink {
    pub chain: i32,
    pub owns: bool,
}

/// A repeat's link, or a bare count (tests).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ChainLinkOrCount {
    Link(ChainLink),
    Count(i32),
}

impl From<ChainLink> for ChainLinkOrCount {
    fn from(link: ChainLink) -> ChainLinkOrCount {
        ChainLinkOrCount::Link(link)
    }
}

impl From<i32> for ChainLinkOrCount {
    fn from(count: i32) -> ChainLinkOrCount {
        ChainLinkOrCount::Count(count)
    }
}

/// R217: a draw by one of a running chain's casts continues its count, so R58's cap bounds all one draw sets
/// off; otherwise a chain starts at 0.
fn link_for(state: &GameState, link: Option<ChainLinkOrCount>) -> ChainLink {
    if let Some(ChainLinkOrCount::Link(link)) = link {
        return ChainLink {
            chain: state.cast_chain.unwrap_or(link.chain),
            owns: link.owns,
        };
    }
    // A bare count starts its own chain there, unless a running one takes over.
    let given = match link {
        Some(ChainLinkOrCount::Count(count)) => count,
        _ => 0,
    };
    ChainLink {
        chain: state.cast_chain.unwrap_or(given),
        owns: state.cast_chain.is_none(),
    }
}

/// The chain's first draw finished it, or the game ended: nothing runs.
fn close_chain(state: &mut GameState, link: &ChainLink) {
    if link.owns {
        state.cast_chain = None;
    }
}

pub const DRAW_COUNT_WORK: &str = "@drawCount";

const DRAW_COUNT_STEP: &str = "draws";

/// §2.4: whole draws a "draw N" owes, each its own chain.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub struct OwedDrawCount {
    pub player: PlayerId,
    pub count: i32,
}

/// Prompt ids (`q<n>`) are never reused, so a new id is a new prompt.
fn pending_id(state: &GameState) -> Option<String> {
    state.pending.as_ref().map(|pending| pending.id.clone())
}

/// Whether a draw loop must park the rest: `work::paused`, but only for its own pause (R117), since §2.1's
/// mulligan draws run under an open prompt (R9). A game's end stops all.
fn stopped(sink: &EngineSink, before: &Option<String>) -> bool {
    if !crate::work::paused(sink) {
        return false;
    }
    if sink.state.result.is_some() {
        return true;
    }
    pending_id(sink.state) != *before
}

/// Back through JSON (§10.1), so nothing is assumed.
fn player_of(data: &IndexMap<String, Value>) -> Option<PlayerId> {
    is_player_id(data.get("player"))
}

/// The payload of a `DRAW_CHAIN_WORK` item, or `None`.
pub fn owed_draw_chain_of(resume: &Resume) -> Option<OwedDrawChain> {
    if resume.hook != DRAW_CHAIN_WORK {
        return None;
    }
    let player = player_of(&resume.data)?;
    // An item parked before R217 has no `owns`; it was its own draw's.
    let owns = resume.data.get("owns") != Some(&Value::Bool(false));
    Some(OwedDrawChain {
        player,
        chain: json_count(resume.data.get("chain")),
        owns,
    })
}

/// The payload of a `DRAW_COUNT_WORK` item, or `None`.
pub fn owed_draw_count_of(resume: &Resume) -> Option<OwedDrawCount> {
    if resume.hook != DRAW_COUNT_WORK {
        return None;
    }
    let player = player_of(&resume.data)?;
    Some(OwedDrawCount {
        player,
        count: json_count(resume.data.get("count")),
    })
}

/// Park the rest of a chain (R113) at `state.work_cursor`: behind the pausing cast's own (its Cry tail, §10.5
/// steps 6 and 7), ahead of the rest.
fn owe_chain(sink: &mut EngineSink, player: PlayerId, link: &ChainLink) {
    let mut data: IndexMap<String, Value> = IndexMap::new();
    data.insert("player".to_string(), Value::String(player.as_str().to_string()));
    data.insert(
        "chain".to_string(),
        Value::from(sink.state.cast_chain.unwrap_or(link.chain)),
    );
    data.insert("owns".to_string(), Value::Bool(link.owns));
    let resume = engine_resume(DRAW_CHAIN_WORK, DRAW_CHAIN_STEP, data);
    crate::work::owe(sink, resume);
}

/// Stop a chain: owed to the answer, or closed for an ended game.
fn stop_chain(sink: &mut EngineSink, player: PlayerId, link: &ChainLink) {
    if sink.state.result.is_none() {
        owe_chain(sink, player, link);
    } else {
        close_chain(sink.state, link);
    }
}

/// Park a "draw N"'s unmade draws (R113), behind the chain that interrupted it.
fn owe_draws(sink: &mut EngineSink, player: PlayerId, count: i32) {
    if count <= 0 {
        return;
    }
    let mut data: IndexMap<String, Value> = IndexMap::new();
    data.insert("player".to_string(), Value::String(player.as_str().to_string()));
    data.insert("count".to_string(), Value::from(count));
    let resume = engine_resume(DRAW_COUNT_WORK, DRAW_COUNT_STEP, data);
    crate::work::owe(sink, resume);
}

/// §2.4's draw once the card has left the library: counter, `drawn`, R58's chain, R4's cap; `draw_one` and
/// `draw_from_library` (#30, #94) end here (§6.3 Draw). Splice first, or a cast-on-draw script sees itself in
/// the library.
pub fn complete_draw(
    sink: &mut EngineSink,
    player: PlayerId,
    mut card: CardInstance,
    link: Option<ChainLinkOrCount>,
) -> DrawOutcome {
    sink.state.counters.drawn += 1;
    // B5 E4, R457: the draw's number rides the event, for "the 2nd card they draw" traps (Classic #9).
    let counted = count_draw(sink.state, player);
    // B5 E33: the draw emptying the drawer's own library (Classic #90's quest 9); not the other's (E16).
    let emptied = matches!(card.zone, Zone::Library { player: owner } if owner == player)
        && sink.state.players[player].library.is_empty();
    sink.events.push(GameEvent::Drawn {
        player,
        instance_id: card.id.clone(),
        def_id: card.def_id.clone(),
        turn_draw: counted,
        emptied: if emptied { Some(true) } else { None },
    });

    let at = link_for(sink.state, link);
    // R2533000: a tutorial-only seat's other cards are drawn uncast.
    if casts_on_draw(sink.state, &card)
        && !crate::state::barred_from_play(sink.state, player, &card)
        && at.chain < CAST_ON_DRAW_CHAIN_CAP
        && sink.frontier.get().cast_on_draw_casts < CAST_ON_DRAW_ACTION_CAP
        && room_to_cast(sink.state, player, &card)
    {
        // R58, R217: counted before the cast, so its draws continue from here.
        sink.state.cast_chain = Some(at.chain + 1);
        // R2067000: and against the action's cap.
        sink.frontier.get_mut().cast_on_draw_casts += 1;
        card.zone = Zone::Resolving { player };
        // R58: the draw completes, and `drawn` is answered, once this cast resolves.
        crate::draw_complete::hold_draw(sink.state, &card.id);
        let before = pending_id(sink.state);
        let mut data: IndexMap<String, Value> = IndexMap::new();
        data.insert(
            crate::draw_complete::CAST_ON_DRAW_KEY.to_string(),
            Value::String(card.id.clone()),
        );
        crate::resolve::cast_card(
            sink,
            &card,
            crate::resolve::CastOptions {
                data: Some(data),
                ..Default::default()
            },
        );

        // §9.3, R122: the cast asked, so the repeat is the answer's: one draw owed at the chain's count,
        // bounded by R58's cap (R113, R117).
        if stopped(sink, &before) {
            stop_chain(sink, player, &at);
            return DrawOutcome::Cast;
        }

        continue_chain(sink, player, at.owns, &before);
        return DrawOutcome::Cast;
    }

    // R3548001: a Woozy counter's stamp, laid before the card reaches the hand.
    card.woozy = crate::woozy::stamp_for(sink.state, player);
    if add_to_hand(sink, &mut card) == AddToHandOutcome::Burned {
        DrawOutcome::Burned
    } else {
        DrawOutcome::Drawn
    }
}

/// R748: a cast-on-draw card dealt uncast in setup is cast at game start, held as a draw (R58); no repeat, no
/// chain (R217). False if it no longer casts on draw or has no zone (R459). The state check follows (R59)
/// unless the cast asked.
pub fn cast_dealt_card(sink: &mut EngineSink, card: &CardInstance) -> bool {
    let Zone::Hand { player } = card.zone else {
        return false;
    };
    if !casts_on_draw(sink.state, card)
        || !room_to_cast(sink.state, player, card)
        // R2533000: nor one dealt to it.
        || crate::state::barred_from_play(sink.state, player, card)
    {
        return false;
    }
    let hand = &mut sink.state.players[player].hand;
    let Some(at) = hand.iter().position(|held| held.id == card.id) else {
        return false;
    };
    let mut taken = hand.remove(at);
    crate::bind::unbind(&mut taken);
    taken.zone = Zone::Resolving { player };
    // R7599000: it left the hand.
    crate::revealed_hand::forget_revealed(sink.state, &taken.id);
    crate::draw_complete::hold_draw(sink.state, &taken.id);
    let before = pending_id(sink.state);
    let mut data: IndexMap<String, Value> = IndexMap::new();
    data.insert(
        crate::draw_complete::CAST_ON_DRAW_KEY.to_string(),
        Value::String(taken.id.clone()),
    );
    crate::resolve::cast_card(
        sink,
        &taken,
        crate::resolve::CastOptions {
            data: Some(data),
            ..Default::default()
        },
    );
    if !stopped(sink, &before) {
        crate::state_check::state_check(sink);
    }
    true
}

/// §2.4's repeat, after a cast resolved whole (§10.5, R70). §4.5, R59: the state check first, so a dead hero
/// ends the game and an asking Death hook stops the chain. The count is the state's: the cast may have
/// extended the chain (R217).
fn continue_chain(sink: &mut EngineSink, player: PlayerId, owns: bool, before: &Option<String>) {
    let link = ChainLink {
        chain: sink.state.cast_chain.unwrap_or(0),
        owns,
    };
    crate::state_check::state_check(sink);
    if stopped(sink, before) {
        stop_chain(sink, player, &link);
        return;
    }
    // §19.1: in Jlore Jlards the card cast took its place among those drawn: no draw in its stead.
    if crate::jlards::is_jlards(sink.state) {
        close_chain(sink.state, &link);
        return;
    }
    let chain = sink.state.cast_chain.unwrap_or(link.chain);
    draw_one(
        sink,
        player,
        Some(ChainLinkOrCount::Link(ChainLink { chain, owns })),
    );
    // A pause further down parked its own `owns` repeat, which closes it.
    if !stopped(sink, before) || sink.state.result.is_some() {
        close_chain(sink.state, &link);
    }
}

/// One draw (§2.4): a cast-on-draw card resolves and the draw repeats, up to CAST_ON_DRAW_CHAIN_CAP casts
/// (R58). `link` is a repeat's chain; a fresh draw passes none (R217).
pub fn draw_one(sink: &mut EngineSink, player: PlayerId, link: Option<ChainLinkOrCount>) -> DrawOutcome {
    // B5 E3, R457: a draw past the limit does not happen.
    if draw_blocked(sink, player) {
        return DrawOutcome::Limited;
    }

    // §19.1: an empty library takes the graveyard back.
    let mode = crate::jlards::is_jlards(sink.state);
    if mode && sink.state.players[player].library.is_empty() {
        crate::jlards::turn::recycle_library(sink, player);
    }

    // R3553002 (S+ #30): the turn's first draw is a Warhero Token card, the library untouched; not in setup
    // (SETUP_TURN), and an empty library still fatigues.
    if draws_this_turn(sink.state, player) == 0
        && sink.state.turn != SETUP_TURN
        && !sink.state.players[player].library.is_empty()
        && let Some(source) = warhero_draws_source(sink, player)
        && let Some(token_def_id) =
            crate::catalog::def_id_by_index(SetName::StinkyscapePlus, "T-warhero-token")
    {
        let mut token = new_instance(sink.state, &token_def_id, player, Zone::Hand { player });
        token.radiant = source.radiant;
        crate::generators::record_generator_of(sink.state, &source, &token);
        sink.state.counters.drawn += 1;
        let counted = count_draw(sink.state, player);
        sink.events.push(GameEvent::Drawn {
            player,
            instance_id: token.id.clone(),
            def_id: token.def_id.clone(),
            turn_draw: counted,
            emptied: None,
        });
        add_to_hand(sink, &mut token);
        return DrawOutcome::Token;
    }

    if sink.state.players[player].library.is_empty() {
        if let Some(source) = infinite_reserves_source(sink, player) {
            let token_def_id = crate::catalog::def_id_by_index(SetName::Core, "T-rush");
            if let Some(token_def_id) = token_def_id {
                let mut token = new_instance(sink.state, &token_def_id, player, Zone::Hand { player });
                crate::generators::record_generator_of(sink.state, &source, &token);
                sink.state.counters.drawn += 1;
                let counted = count_draw(sink.state, player);
                sink.events.push(GameEvent::Drawn {
                    player,
                    instance_id: token.id.clone(),
                    def_id: token.def_id.clone(),
                    turn_draw: counted,
                    emptied: None,
                });
                add_to_hand(sink, &mut token);
                return DrawOutcome::Token;
            }
        }
        // §19.1: and there is no fatigue.
        if mode {
            return DrawOutcome::Nothing;
        }
        // No `drawn`: the damage is what happened (§2.4, R3). R315: `fatigue` shows the empty library before
        // the hit (R1362).
        sink.state.players[player].fatigue_count += 1;
        let fatigue_count = sink.state.players[player].fatigue_count;
        // R457: a fatigue draw counts toward a limit.
        count_draw(sink.state, player);
        let amount = FATIGUE_DAMAGE(fatigue_count);
        sink.events.push(GameEvent::Fatigue {
            player,
            count: fatigue_count,
            amount,
        });
        // R4353020: an immune player takes no hit or report; the draw still counted, announced with its
        // nominal hit (R1256000).
        if fatigue_immune(sink.state, player) {
            return DrawOutcome::Fatigue;
        }
        // R240, R1362: a fatigue hit the Armor takes whole (§4.4 step 2) still happened (§10.3):
        // `damageAbsorbed` from no source (R1361), no instance (R63), where R240's `damage` of 0 stood in
        // R68's order.
        let before = sink.events.len();
        // R5928000: the hit is no card's in the fuzz monitor's run record, though a Spell's draw dealt it.
        // R8517000: a step of the game in the action's causes, where the draw hangs.
        let frame = crate::causes::open_game(sink, crate::causes::Step::Fatigue);
        #[cfg(feature = "testkit")]
        let run_from = crate::testkit::seams::open_span(sink);
        let dealt = crate::damage::deal_damage(
            sink,
            crate::damage::DamageArgs {
                source: None,
                target: crate::damage::DamageTarget::Hero { player },
                amount,
                flags: None,
            },
        );
        #[cfg(feature = "testkit")]
        crate::testkit::seams::close_source_span(sink, run_from, None);
        crate::causes::close(sink, frame);
        // The hit's report is its last event (`damage::land_hit`) but the `armorWorn` after it (R5183000).
        let at = (before..sink.events.len())
            .rev()
            .find(|at| !matches!(sink.events.get(*at), Some(GameEvent::ArmorWorn { .. })));
        if dealt <= 0
            && sink.state.result.is_none()
            && let Some(at) = at
            && matches!(sink.events.get(at), Some(GameEvent::DamageAbsorbed { .. }))
        {
            crate::triggers::order_report(sink, at);
        }
        return DrawOutcome::Fatigue;
    }

    let card = sink.state.players[player].library.remove(0);
    complete_draw(sink, player, card, link)
}

/// §2.4: "Draw N is N separate draws, each with its own chain" (R58). A pause owes the rest (R113, R122);
/// this returns the draws made now.
pub fn draw(sink: &mut EngineSink, player: PlayerId, count: i32) -> Vec<DrawOutcome> {
    let before = pending_id(sink.state);
    let mut out: Vec<DrawOutcome> = Vec::new();
    let mut i = 0;
    while i < count {
        // R216: a game ended by a draw ends the draws.
        if sink.state.result.is_some() {
            return out;
        }
        out.push(draw_one(sink, player, None));
        if !stopped(sink, &before) {
            i += 1;
            continue;
        }
        // R117: parked at the pause, behind the chain's remainder, which finishes first.
        if sink.state.result.is_none() {
            owe_draws(sink, player, count - i - 1);
        }
        return out;
    }
    out
}

/// `work.rs`'s handler for `DRAW_CHAIN_WORK`: the same chain at the same count, after the paused cast's owed
/// state check (R113).
pub fn run_owed_draw_chain(sink: &mut EngineSink, item: &WorkItem) {
    let Some(owed) = owed_draw_chain_of(&item.resume) else {
        return;
    };
    // The state holds the count while a chain runs; a pre-R217 item kept its own.
    if sink.state.cast_chain.is_none() && owed.owns {
        sink.state.cast_chain = Some(owed.chain);
    }
    let before = pending_id(sink.state);
    continue_chain(sink, owed.player, owed.owns, &before);
}

/// `work.rs`'s handler for `DRAW_COUNT_WORK`.
pub fn run_owed_draw_count(sink: &mut EngineSink, item: &WorkItem) {
    let Some(owed) = owed_draw_count_of(&item.resume) else {
        return;
    };
    draw(sink, owed.player, owed.count);
}

// `work.rs`'s dispatcher names both handlers (SURFACE §6.6), never a test, which would hide unwired
// production (R113).
