//! Shuffle, opening draw, Quickdraw, mulligan, The Coin, start-of-game effects (SPEC §2.1, R9, R43, R244).
//!
//! Cast-on-draw cards sit out the deal until after the mulligans (R635, R748). Mulligan answers are sealed
//! until both are in, so their order never matters (R265, R266). SURFACE §6.6: `work.rs` calls
//! `run_owed_setup`.

use indexmap::IndexSet;
use serde::Serialize;
use serde_json::{Value, json};

use crate::catalog::find_def;
use crate::config::{COIN_DEF_ID, MIN_OPENING_HAND, MULLIGAN_ORDER, OPENING_COINS, OPENING_DRAW};
use crate::draw::{add_to_hand, cast_dealt_card, casts_on_draw, draw};
use crate::own_library::show_to_owner;
use crate::prompts::run_start_of_game;
use crate::script::EngineSink;
use crate::scripts::flags_of;
use crate::state::{
    CardInstance, EngineError, GameState, MulliganSeat, PendingChoice, PromptOption, WorkItem, find_instance,
    find_instance_mut, handicap_of, new_instance,
};
use crate::state_check::state_check;
use crate::turn::{clear_return_flags, start_turn};
use crate::wire::{GameEvent, PLAYER_IDS, PerPlayer, Phase, PlayerId, PromptKind, Selection, Zone};
use crate::work::{engine_resume, owe, paused};
use crate::zones::{LibraryPosition, MoveToZoneOptions, OffFieldZone, move_to_zone};

fn seat_of(player: PlayerId) -> usize {
    player.seat()
}

/// §2.1, R2368000: the seat's opening-draw table entry.
pub fn opening_draw_for(player: PlayerId) -> i32 {
    OPENING_DRAW
        .get(seat_of(player))
        .or(OPENING_DRAW.last())
        .copied()
        .unwrap_or_default()
}

/// §2.1, R182: table entry plus handicap cards, less `fewerOpeningCards` (R3582000), at least
/// MIN_OPENING_HAND; Quickdraw counts within it.
pub fn opening_hand_size(state: &GameState, player: PlayerId) -> i32 {
    let handicap = handicap_of(&state.players[player]);
    (opening_draw_for(player) + handicap.extra_opening_cards)
        .saturating_sub(handicap.fewer_opening_cards.unwrap_or(0))
        .max(MIN_OPENING_HAND)
}

fn mulligan_prompt(sink: &EngineSink, player: PlayerId) -> PendingChoice {
    let hand = &sink.state.players[player].hand;
    let mut data = indexmap::IndexMap::new();
    data.insert("player".to_string(), json!(player));
    PendingChoice {
        id: format!("q{}", sink.state.next_id),
        player_id: player,
        kind: PromptKind::Mulligan,
        prompt: "Choose the cards to keep; the rest are returned and redrawn".to_string(),
        options: hand
            .iter()
            .map(|card| PromptOption {
                key: card.id.clone(),
                label: card.def_id.clone(),
                selection: Selection::Instance {
                    instance_id: card.id.clone(),
                },
                cost: None,
                radiant: None,
            })
            .collect(),
        min: 0,
        max: hand.len() as i32,
        budget: None,
        craft_mode: None,
        craft_offer: None,
        streak: None,
        resume: engine_resume("mulligan", "mulligan", data),
    }
}

/// §2.1 step 3, R265: both prompts, in seat order, once nothing waits (not `state.pending`, §10.1's one
/// prompt).
fn open_mulligans(sink: &mut EngineSink) {
    if sink.state.pending.is_some() || sink.state.mulligan.is_some() {
        return;
    }
    let mut open: Vec<MulliganSeat> = Vec::with_capacity(PLAYER_IDS.len());
    for player in PLAYER_IDS {
        let prompt = mulligan_prompt(sink, player);
        sink.state.next_id += 1;
        sink.events.push(GameEvent::PromptOpened {
            player,
            choice_id: Some(prompt.id.clone()),
            kind: Some(PromptKind::Mulligan),
        });
        open.push(MulliganSeat { prompt, keep: None });
    }
    let p2 = open.pop().expect("a mulligan seat for p2");
    let p1 = open.pop().expect("a mulligan seat for p1");
    sink.state.mulligan = Some(PerPlayer::new(p1, p2));
    sink.state.phase = Phase::Mulligan;
}

/// R265: seats yet to answer an open mulligan.
pub fn mulligan_owed(state: &GameState) -> Vec<PlayerId> {
    let Some(open) = state.mulligan.as_ref() else {
        return Vec::new();
    };
    PLAYER_IDS
        .into_iter()
        .filter(|&player| open[player].keep.is_none())
        .collect()
}

/// R265: this seat's unanswered mulligan prompt.
pub fn mulligan_prompt_for(state: &GameState, player: PlayerId) -> Option<&PendingChoice> {
    let seat = &state.mulligan.as_ref()?[player];
    if seat.keep.is_some() {
        return None;
    }
    Some(&seat.prompt)
}

/// R265, R266: why the answer is refused (SURFACE §4.4.9), for the reducer and `legal_actions`.
pub fn why_mulligan_refused(state: &GameState, player: PlayerId, keep: &[String]) -> Result<(), EngineError> {
    if state.pending.is_some() || state.mulligan.is_none() {
        return Err(EngineError::new("no mulligan is open"));
    }
    let Some(prompt) = mulligan_prompt_for(state, player) else {
        return Err(EngineError::new("you have already answered your mulligan"));
    };
    let offered: IndexSet<&str> = prompt.options.iter().map(|option| option.key.as_str()).collect();
    for id in keep {
        if !offered.contains(id.as_str()) {
            return Err(EngineError::new(format!("{id} is not in your hand")));
        }
    }
    Ok(())
}

/// R113: setup's owed rest; only a start-of-game arrival clause (R151) asks, as the opening draw and R9's
/// replacements arrive (R224; no dealt card is cast, R635, R748), resumed by the answer's drain (R122,
/// §10.1).
pub const SETUP_WORK: &str = "@setup";

/// Owed parts of setup, each with the seats after it: deal, Quickdraw, mulligan end (R265).
const DEAL_STEP: &str = "deal";
const QUICKDRAW_STEP: &str = "quickdraw";
const MULLIGAN_STEP: &str = "mulligan";
const START_OF_GAME_STEP: &str = "startOfGame";
const SUSPENDED_STEP: &str = "suspended";

/// R748: marks a cast-on-draw card dealt uncast, in memory no view carries (§9.1), so it adds nothing to its
/// `drawn` (R225).
const SUSPENDED_CAST_KEY: &str = "@suspendedCast";

/// §2.1: deal, then open both mulligans (R265).
pub fn begin_setup(sink: &mut EngineSink) {
    deal_from(sink, 0);
}

fn is_quickdraw(state: &GameState, card: &CardInstance) -> bool {
    flags_of(state, card).quickdraw == Some(true)
}

/// R635: setup's drawable count, set-aside cards excluded, so it never casts by drawing nor fatigues (R3).
fn drawable_count(state: &GameState, player: PlayerId) -> i32 {
    state.players[player]
        .library
        .iter()
        .filter(|card| !casts_on_draw(state, card))
        .count() as i32
}

/// §2.1 steps 1 and 2 from `seat` on, then the mulligans (R265).
///
/// R225, R640: each Quickdraw card replaces one of the last opening draws (§2.1, §6.2), arriving as that draw
/// (R55's counter), so nothing public (#100's price, events, counts while a clause asks, R224, hand size,
/// §9.1) reveals one. R635: cast-on-draw cards wait just above them, out of reach.
fn deal_from(sink: &mut EngineSink, seat: usize) {
    for (at, &player) in PLAYER_IDS.iter().enumerate().skip(seat) {
        let size = opening_hand_size(sink.state, player);
        let shuffled = sink.rng.shuffle(&sink.state.players[player].library);
        let shuffled = ordered(sink.state, player, shuffled);
        let (quickdraw, set_aside, drawable) = {
            let state: &GameState = &*sink.state;
            let quickdraw: Vec<CardInstance> = shuffled
                .iter()
                .filter(|card| is_quickdraw(state, card))
                .take(size.max(0) as usize)
                .cloned()
                .collect();
            let dealt: IndexSet<&str> = quickdraw.iter().map(|card| card.id.as_str()).collect();
            let rest: Vec<&CardInstance> = shuffled
                .iter()
                .filter(|card| !dealt.contains(card.id.as_str()))
                .collect();
            let set_aside: Vec<CardInstance> = rest
                .iter()
                .filter(|card| casts_on_draw(state, card))
                .map(|card| (*card).clone())
                .collect();
            let drawable: Vec<CardInstance> = rest
                .iter()
                .filter(|card| !casts_on_draw(state, card))
                .map(|card| (*card).clone())
                .collect();
            (quickdraw, set_aside, drawable)
        };
        let quickdraw_count = quickdraw.len() as i32;
        let drawable_len = drawable.len() as i32;
        // R3558006: bottom starters below every other dealt card, in shuffle order.
        let mut library: Vec<CardInstance> = Vec::with_capacity(drawable.len());
        let mut bottom: Vec<CardInstance> = Vec::new();
        for card in drawable {
            let state: &GameState = &*sink.state;
            if flags_of(state, &card).starts_at_bottom == Some(true) {
                bottom.push(card);
            } else {
                library.push(card);
            }
        }
        library.extend(bottom);
        library.extend(set_aside);
        library.extend(quickdraw);
        sink.state.players[player].library = library;

        // R748: set-aside cards fill the rest, uncast.
        let others = 0_i32.max((size - quickdraw_count).min(drawable_len));
        deal_suspended(sink, player, size - quickdraw_count - others);
        draw(sink, player, others);
        // R158: an arrival clause asks; the rest waits.
        if paused(sink) {
            if sink.state.result.is_none() {
                owe_setup(sink, json!({ "step": QUICKDRAW_STEP, "seat": at }));
            }
            return;
        }
        deal_quickdraw(sink, player);
    }

    open_mulligans(sink);
}

/// R6063501: the seat's top cards first, in order, and its bottom cards last.
fn ordered(state: &GameState, player: PlayerId, mut shuffled: Vec<CardInstance>) -> Vec<CardInstance> {
    let Some(order) = &state.players[player].deck_order else {
        return shuffled;
    };
    let mut take = |id: &String| {
        let at = shuffled.iter().position(|card| &card.def_id == id)?;
        Some(shuffled.remove(at))
    };
    let top: Vec<CardInstance> = order.top.iter().filter_map(&mut take).collect();
    let bottom: Vec<CardInstance> = order.bottom.iter().filter_map(&mut take).collect();
    top.into_iter().chain(shuffled).chain(bottom).collect()
}

/// R225, R640: the Quickdraw cards at the library's bottom, read off it so the owed step (R113) names none in
/// `state.work` (R185).
fn dealt_quickdraw(state: &GameState, player: PlayerId) -> Vec<CardInstance> {
    let library = &state.players[player].library;
    let size = opening_hand_size(state, player);
    let mut dealt: Vec<CardInstance> = Vec::new();
    for card in library.iter().rev() {
        if (dealt.len() as i32) >= size {
            break;
        }
        if !is_quickdraw(state, card) {
            break;
        }
        dealt.insert(0, card.clone());
    }
    dealt
}

/// R225: arrives as a draw, counted and reported.
fn deal_as_draw(sink: &mut EngineSink, player: PlayerId, mut card: CardInstance) {
    move_to_zone(
        sink.state,
        &mut card,
        OffFieldZone::Hand,
        MoveToZoneOptions::default(),
    );
    sink.state.counters.drawn += 1;
    sink.events.push(GameEvent::Drawn {
        player,
        instance_id: card.id.clone(),
        def_id: card.def_id.clone(),
        turn_draw: None,
        emptied: None,
    });
    sink.events.push(GameEvent::AddedToHand {
        player,
        instance_id: card.id.clone(),
        def_id: card.def_id.clone(),
        creator: None,
    });
}

/// R225: each Quickdraw card as the draw it replaces.
fn deal_quickdraw(sink: &mut EngineSink, player: PlayerId) {
    for card in dealt_quickdraw(sink.state, player) {
        deal_as_draw(sink, player, card);
    }
}

/// R748: `count` set-aside cards (no Quickdraw, R635), dealt uncast as draws (R225), marked to cast at start.
fn deal_suspended(sink: &mut EngineSink, player: PlayerId, count: i32) {
    if count <= 0 {
        return;
    }
    let waiting: Vec<CardInstance> = {
        let state: &GameState = &*sink.state;
        state.players[player]
            .library
            .iter()
            .filter(|card| casts_on_draw(state, card) && !is_quickdraw(state, card))
            .take(count as usize)
            .cloned()
            .collect()
    };
    for card in waiting {
        let instance_id = card.id.clone();
        deal_as_draw(sink, player, card);
        if let Some(live) = find_instance_mut(sink.state, &instance_id) {
            live.memory
                .insert(SUSPENDED_CAST_KEY.to_string(), Value::Bool(true));
        }
    }
}

/// R265, R266: sealed until both answers are in; the second resolves both.
pub fn answer_mulligan(sink: &mut EngineSink, player: PlayerId, keep: &[String]) {
    let Some(open) = sink.state.mulligan.as_mut() else {
        return;
    };
    let seat = &mut open[player];
    if seat.keep.is_some() {
        return;
    }
    // A set in the prompt's order (R221): two spellings, one state.
    let chosen: IndexSet<&str> = keep.iter().map(String::as_str).collect();
    let kept: Vec<String> = seat
        .prompt
        .options
        .iter()
        .map(|option| option.key.clone())
        .filter(|key| chosen.contains(key.as_str()))
        .collect();
    seat.keep = Some(kept);
    let choice_id = seat.prompt.id.clone();
    // §10.6: answering is public, what was kept is not (R266, §9.1).
    sink.events.push(GameEvent::PromptAnswered {
        player,
        choice_id: Some(choice_id),
    });
    if !mulligan_owed(sink.state).is_empty() {
        return;
    }
    resolve_mulligans(sink);
}

/// R267: offered, unkept cards still in hand when the seat resolves; one the other seat's resolution added
/// was never offered.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
struct SealedMulligan {
    player: PlayerId,
    offered: Vec<String>,
    keep: Vec<String>,
}

/// R265: resolve in seat order.
fn resolve_mulligans(sink: &mut EngineSink) {
    let Some(open) = sink.state.mulligan.as_ref() else {
        return;
    };
    let sealed: Vec<SealedMulligan> = PLAYER_IDS
        .into_iter()
        .map(|player| {
            let offered: Vec<String> = open[player]
                .prompt
                .options
                .iter()
                .map(|option| option.key.clone())
                .collect();
            let keep = open[player].keep.clone().unwrap_or_else(|| offered.clone());
            SealedMulligan {
                player,
                offered,
                keep,
            }
        })
        .collect();
    sink.state.mulligan = None;
    resolve_from(sink, &sealed);
}

// R9: the one `MULLIGAN_ORDER` this file plays.
const _: () = assert!(
    matches!(MULLIGAN_ORDER.as_bytes(), b"draw-then-shuffle"),
    "R9: setup.rs draws the mulligan's replacements, then shuffles the returned cards back"
);

/// R9: draw replacements, then shuffle the returned back ("without replacement"); seat by seat, then the
/// game.
fn resolve_from(sink: &mut EngineSink, sealed: &[SealedMulligan]) {
    let Some((next, rest)) = sealed.split_first() else {
        finish_setup(sink);
        return;
    };
    let offered: IndexSet<&str> = next.offered.iter().map(String::as_str).collect();
    let kept: IndexSet<&str> = next.keep.iter().map(String::as_str).collect();
    let returned: Vec<CardInstance> = sink.state.players[next.player]
        .hand
        .iter()
        .filter(|card| offered.contains(card.id.as_str()) && !kept.contains(card.id.as_str()))
        .cloned()
        .collect();

    for card in &returned {
        let hand = &mut sink.state.players[next.player].hand;
        if let Some(at) = hand.iter().position(|c| c.id == card.id) {
            hand.remove(at);
        }
    }

    // R635, R748: set-aside cards fill what the library cannot, uncast, never fatigue.
    let returned_count = returned.len() as i32;
    let others = returned_count.min(drawable_count(sink.state, next.player));
    deal_suspended(sink, next.player, returned_count - others);
    draw(sink, next.player, others);
    // R224: an arrival clause asks; the rest waits in the owed item with the returned cards, in no pile.
    if paused(sink) {
        if sink.state.result.is_none() {
            owe_setup(
                sink,
                json!({
                    "step": MULLIGAN_STEP,
                    "player": next.player,
                    "returned": returned,
                    "rest": rest,
                }),
            );
        }
        return;
    }

    finish_mulligan(sink, next.player, &returned, rest);
}

/// R9's shuffle-back, then the next seat or the game.
fn finish_mulligan(
    sink: &mut EngineSink,
    player: PlayerId,
    returned: &[CardInstance],
    rest: &[SealedMulligan],
) {
    for card in returned {
        let mut card = card.clone();
        // R748: a returned uncast card is set aside again (R635).
        card.memory.shift_remove(SUSPENDED_CAST_KEY);
        let position = sink.rng.int(sink.state.players[player].library.len() as i32 + 1);
        move_to_zone(
            sink.state,
            &mut card,
            OffFieldZone::Library,
            MoveToZoneOptions {
                position: Some(LibraryPosition::At(position)),
                ..MoveToZoneOptions::default()
            },
        );
        // R311: its owner knows what went back.
        if let Some(live) = find_instance_mut(sink.state, &card.id) {
            show_to_owner(live);
        }
        sink.events.push(GameEvent::ShuffledIn {
            player,
            instance_id: card.id.clone(),
            def_id: card.def_id.clone(),
            position,
            creator: None,
        });
    }

    if !sink.state.mulliganed.contains(&player) {
        sink.state.mulliganed.push(player);
    }
    resolve_from(sink, rest);
}

/// R224, §9.1: returned cards awaiting shuffle-back, in no pile; §10.8 treats them as library cards nobody
/// reads (§3).
pub fn returned_awaiting_shuffle(state: &GameState) -> Vec<String> {
    state
        .work
        .iter()
        .flat_map(|item| {
            if item.resume.hook != SETUP_WORK || item.resume.step != MULLIGAN_STEP {
                return Vec::new();
            }
            let Some(owed) = item.resume.data.get("owed").and_then(Value::as_object) else {
                return Vec::new();
            };
            let Some(returned) = owed.get("returned").and_then(Value::as_array) else {
                return Vec::new();
            };
            returned
                .iter()
                .filter_map(|card| card.as_object()?.get("id")?.as_str().map(str::to_string))
                .collect()
        })
        .collect()
}

fn owe_setup(sink: &mut EngineSink, owed: Value) {
    let step = owed
        .get("step")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let mut data = indexmap::IndexMap::new();
    data.insert("owed".to_string(), owed);
    owe(sink, engine_resume(SETUP_WORK, &step, data));
}

/// `work.rs`'s `SETUP_WORK` handler (R113, R122).
pub fn run_owed_setup(sink: &mut EngineSink, item: &WorkItem) {
    let Some(owed) = item.resume.data.get("owed").and_then(Value::as_object) else {
        return;
    };
    let step = owed.get("step").and_then(Value::as_str);
    let seat = owed.get("seat").and_then(Value::as_u64).map(|seat| seat as usize);
    if step == Some(DEAL_STEP)
        && let Some(seat) = seat
    {
        deal_from(sink, seat);
        return;
    }
    if step == Some(QUICKDRAW_STEP)
        && let Some(seat) = seat
    {
        if let Some(&player) = PLAYER_IDS.get(seat) {
            deal_quickdraw(sink, player);
        }
        deal_from(sink, seat + 1);
        return;
    }
    let player = owed
        .get("player")
        .and_then(Value::as_str)
        .and_then(|text| text.parse::<PlayerId>().ok());
    if step == Some(MULLIGAN_STEP)
        && let Some(player) = player
    {
        let returned: Vec<CardInstance> = owed
            .get("returned")
            .and_then(Value::as_array)
            .map(|cards| {
                cards
                    .iter()
                    .filter_map(|card| serde_json::from_value::<CardInstance>(card.clone()).ok())
                    .collect()
            })
            .unwrap_or_default();
        let rest = sealed_in(owed.get("rest"));
        finish_mulligan(sink, player, &returned, &rest);
        return;
    }
    if step == Some(START_OF_GAME_STEP) {
        let ids: Vec<String> = owed
            .get("ids")
            .and_then(Value::as_array)
            .map(|ids| {
                ids.iter()
                    .filter_map(|id| id.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        start_of_game_from(sink, &ids);
        return;
    }
    if step == Some(SUSPENDED_STEP) {
        resume_suspended(sink);
    }
}

/// Seats still to resolve, from the owed item (R113).
fn sealed_in(raw: Option<&Value>) -> Vec<SealedMulligan> {
    let Some(entries) = raw.and_then(Value::as_array) else {
        return Vec::new();
    };
    let ids = |value: Option<&Value>| -> Vec<String> {
        value
            .and_then(Value::as_array)
            .map(|ids| {
                ids.iter()
                    .filter_map(|id| id.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default()
    };
    entries
        .iter()
        .filter_map(|entry| {
            let seat = entry.as_object()?;
            let player = seat.get("player")?.as_str()?.parse::<PlayerId>().ok()?;
            Some(SealedMulligan {
                player,
                offered: ids(seat.get("offered")),
                keep: ids(seat.get("keep")),
            })
        })
        .collect()
}

/// §2.1 step 3's close, R244: `opening_coins_of` each, after the mulligans so a Coin is never returned,
/// redrawn or shuffled in (R9). An add to hand (§6.3), not a draw (§2.4, R4, R55), with no rng draw, so the
/// fold is exact (§9.3, R187). None without The Coin in the catalog.
pub fn deal_coins(sink: &mut EngineSink) {
    if sink.state.result.is_some() {
        return;
    }
    if find_def(Some(&*sink.state), COIN_DEF_ID).is_none() {
        return;
    }
    for player in PLAYER_IDS {
        let count = opening_coins_of(sink.state, player);
        for _dealt in 0..count {
            let mut coin = new_instance(&mut *sink.state, COIN_DEF_ID, player, Zone::Hand { player });
            add_to_hand(sink, &mut coin);
        }
    }
}

/// R244, R6063002: the handicap's `openingCoins`, else the seat's OPENING_COINS entry.
pub fn opening_coins_of(state: &GameState, player: PlayerId) -> i32 {
    handicap_of(&state.players[player])
        .opening_coins
        .unwrap_or_else(|| OPENING_COINS.get(seat_of(player)).copied().unwrap_or(0))
}

/// R635: cast-on-draw cards go back one by one at uniform random places, unreported, lest the count leak
/// (§9.1, R97).
fn shuffle_in_set_aside(sink: &mut EngineSink) {
    for player in PLAYER_IDS {
        let waiting: Vec<CardInstance> = {
            let state: &GameState = &*sink.state;
            state.players[player]
                .library
                .iter()
                .filter(|card| casts_on_draw(state, card))
                .cloned()
                .collect()
        };
        if waiting.is_empty() {
            continue;
        }
        let out: IndexSet<String> = waiting.iter().map(|card| card.id.clone()).collect();
        let side = &mut sink.state.players[player];
        side.library.retain(|card| !out.contains(&card.id));
        for card in waiting {
            let at = sink.rng.int(side.library.len() as i32 + 1) as usize;
            side.library.insert(at, card);
        }
    }
}

/// R3558006: after each setup shuffle, bottom starters sink back below the rest (a stable partition).
fn sink_bottom_starters(sink: &mut EngineSink) {
    for player in PLAYER_IDS {
        let mut top: Vec<CardInstance> = Vec::new();
        let mut bottom: Vec<CardInstance> = Vec::new();
        for card in sink.state.players[player].library.iter().cloned() {
            let state: &GameState = &*sink.state;
            if flags_of(state, &card).starts_at_bottom == Some(true) {
                bottom.push(card);
            } else {
                top.push(card);
            }
        }
        top.extend(bottom);
        sink.state.players[player].library = top;
    }
}

/// R635's shuffle-in, R244's Coin, start-of-game effects, R748's casts, then turn 1 (§2.1, R10). R6063204:
/// both seats' artifacts' start-of-game clauses run first, Player 1's then Player 2's, each in zone order.
pub fn finish_setup(sink: &mut EngineSink) {
    shuffle_in_set_aside(sink);
    sink_bottom_starters(sink);
    deal_coins(sink);
    let artifacts: Vec<String> = PLAYER_IDS
        .into_iter()
        .flat_map(|player| {
            crate::artifacts::artifacts_of(sink.state, player)
                .iter()
                .map(|card| card.id.clone())
                .collect::<Vec<String>>()
        })
        .collect();
    let cards: Vec<String> = artifacts
        .into_iter()
        .chain(PLAYER_IDS.into_iter().flat_map(|player| {
            let side = &sink.state.players[player];
            side.hand
                .iter()
                .chain(side.library.iter())
                .map(|card| card.id.clone())
                .collect::<Vec<String>>()
        }))
        .collect();
    start_of_game_from(sink, &cards);
}

/// §2.1 step 4 from `ids` on, then R748's casts and turn 1; an asking clause owes them behind its tail (R113,
/// R117).
fn start_of_game_from(sink: &mut EngineSink, ids: &[String]) {
    for at in 0..ids.len() {
        let Some(card) = find_instance(sink.state, &ids[at]).cloned() else {
            continue;
        };
        // R6063205: an artifact an earlier clause disabled runs nothing.
        if crate::artifacts::is_disabled(&card) {
            continue;
        }
        let player = match card.zone {
            Zone::Hand { player } | Zone::Library { player } => player,
            _ => card.owner,
        };
        run_start_of_game(sink, &card, player);
        if paused(sink) {
            if sink.state.result.is_none() {
                owe_setup(
                    sink,
                    json!({ "step": START_OF_GAME_STEP, "ids": ids[at + 1..].to_vec() }),
                );
            }
            return;
        }
    }
    cast_suspended(sink);
}

/// R748: the next card waiting to be cast, Player 1's hand first.
fn next_suspended(state: &GameState) -> Option<CardInstance> {
    for player in PLAYER_IDS {
        let card = state.players[player]
            .hand
            .iter()
            .find(|card| card.memory.get(SUSPENDED_CAST_KEY) == Some(&Value::Bool(true)));
        if let Some(card) = card {
            return Some(card.clone());
        }
    }
    None
}

/// R748: cast each card a hand took uncast as its draw would have, a state check after each (R59); a Unit
/// with no open zone stays (R459). An asking cast owes the rest and turn 1 (R113, R224).
///
/// Setup is turn 0 (BUILD M1-T1, §2.1 step 5): a Spell's §10.5 step 7 return ends before turn 1 as cleanup
/// would (R155); `start_turn` empties the logs cleanup reads, so setup clears it first.
fn cast_suspended(sink: &mut EngineSink) {
    while let Some(mut card) = next_suspended(sink.state) {
        card.memory.shift_remove(SUSPENDED_CAST_KEY);
        if let Some(live) = find_instance_mut(sink.state, &card.id) {
            live.memory.shift_remove(SUSPENDED_CAST_KEY);
        }
        cast_dealt_card(sink, &card);
        if paused(sink) {
            if sink.state.result.is_none() {
                owe_setup(sink, json!({ "step": SUSPENDED_STEP }));
            }
            return;
        }
    }
    clear_return_flags(sink.state);
    start_turn(sink, PLAYER_IDS[0]);
}

/// R748: an asking cast resolved: state check (R59), then go on.
fn resume_suspended(sink: &mut EngineSink) {
    state_check(sink);
    if paused(sink) {
        if sink.state.result.is_none() {
            owe_setup(sink, json!({ "step": SUSPENDED_STEP }));
        }
        return;
    }
    cast_suspended(sink);
}

/// A fresh `def_id` in a hand, at setup.
pub fn create_in_hand(sink: &mut EngineSink, player: PlayerId, def_id: &str) -> CardInstance {
    let card = new_instance(&mut *sink.state, def_id, player, Zone::Hand { player });
    sink.state.players[player].hand.push(card.clone());
    card
}
