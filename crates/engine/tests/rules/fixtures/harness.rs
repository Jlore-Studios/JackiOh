//! Helpers shared by the engine tests. `setup_catalog` registers through the testkit's thread-local override,
//! for the calling test's thread only (docs/v0.3.0/SURFACE.md §8); `put` returns an owned copy (change a card
//! through `find_instance_mut`).
//!
//! The rules tests take these helpers from here: crates/scans/tests/acceptance.rs refuses a copy, a local
//! `static NONCE`, a local struct of just `events` and `rng`, or a card lookup of their own (#3827, #5501). A
//! file calling one `run` or `playing` imports it under that name.

use std::borrow::Borrow;
use std::cell::Cell;
use std::sync::LazyLock;

use jackioh_engine::effects::{TuneDirection, tune_once};
use jackioh_engine::subsystems::call_to_chaos::ChaosEffectDef;
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;
use serde::Serialize;

use super::catalog::{vanilla_catalog, vanilla_deck};
use super::combat::{COMBAT_SCRIPTS, combat_catalog};
use super::scripts::{FIXTURE_SCRIPTS, fixture_catalog};

static SETUP_CATALOG: LazyLock<CardDefs> =
    LazyLock::new(|| combat_catalog(fixture_catalog(vanilla_catalog(2 * DECK_SIZE, 1))));

static SETUP_SCRIPTS: LazyLock<IndexMap<String, CardScripts>> = LazyLock::new(|| {
    let mut merged = FIXTURE_SCRIPTS.clone();
    merged.extend(COMBAT_SCRIPTS.clone());
    merged
});

/// The fixture catalog and scripts every engine test starts from, built once and shared (#8780). A test that
/// changes a card registers its own clone of `registered_catalog()`.
pub fn setup_catalog() {
    // R9991000: the fixtures' cards are judged by the AI's judge, as every game's are.
    jackioh_ai::register_judge();
    register_shared_cards(&SETUP_CATALOG, &SETUP_SCRIPTS);
}

/// A game in setup; `None` deals the vanilla decks `fx-1`…`fx-20` and `fx-21`…`fx-40`.
pub fn new_game(seed: &str, decks: Option<(Vec<String>, Vec<String>)>) -> GameState {
    setup_catalog();
    create_game(&CreateGameOptions {
        seed: seed.to_string(),
        decks: decks.unwrap_or_else(|| (vanilla_deck(DECK_SIZE, 1), vanilla_deck(DECK_SIZE, 21))),
        ..CreateGameOptions::default()
    })
}

/// A sink with rng at the state's cursor, as reduce's; its events and rng are leaked, so it borrows only the
/// state (to read events, take a `Bench`).
pub fn sink_for(state: &mut GameState) -> EngineSink<'_> {
    let rng: &mut Rng = Box::leak(Box::new(Rng::new(&state.seed, state.rng_cursor)));
    let events: &mut Vec<GameEvent> = Box::leak(Box::default());
    EngineSink::new(state, events, rng)
}

/// A sink's events and rng, seeded as reduce's; the state stays the test's, lent to one engine call at a time
/// so the test reads both between calls.
pub struct Bench {
    pub events: Vec<GameEvent>,
    pub rng: Rng,
}

impl Bench {
    pub fn new(state: &GameState) -> Bench {
        Bench {
            events: Vec::new(),
            rng: Rng::new(&state.seed, state.rng_cursor),
        }
    }

    pub fn sink<'a>(&'a mut self, state: &'a mut GameState) -> EngineSink<'a> {
        EngineSink::new(state, &mut self.events, &mut self.rng)
    }

    pub fn run<T>(&mut self, state: &mut GameState, call: impl FnOnce(&mut EngineSink<'_>) -> T) -> T {
        call(&mut self.sink(state))
    }
}

pub fn slot(player: PlayerId, row: Row, lane: i32) -> ZoneSlot {
    ZoneSlot { player, row, lane }
}

/// A new `def_id` of the slot's player, placed in it; `options` is `json!({})` or `json!({ "radiant": true
/// })`.
pub fn put(state: &mut GameState, def_id: &str, at: ZoneSlot, options: Value) -> CardInstance {
    let player = at.player;
    let mut card = new_instance(state, def_id, player, Zone::Hand { player });
    if options.get("radiant").and_then(Value::as_bool) == Some(true) {
        card.radiant = true;
    }
    // R1081000: a Flexible Unit (Flying has it, R3543000) put in the backrow stands, as if played.
    let stands = at.row == Row::Backrow && is_flexible(state, &card);
    let options = PlaceOnFieldOptions::default();
    let placed = if stands {
        place_standing_on_field(state, &mut card, at, options)
    } else {
        place_on_field(state, &mut card, at, options)
    };
    if !placed {
        panic!("could not place {def_id} in {} {}", at.row, at.lane);
    }
    find_instance(state, &card.id).cloned().unwrap_or(card)
}

pub fn unit_slot(player: PlayerId, lane: i32) -> ZoneSlot {
    slot(player, Row::Units, lane)
}

pub fn back_slot(player: PlayerId, lane: i32) -> ZoneSlot {
    slot(player, Row::Backrow, lane)
}

/// `put` with default options.
pub fn put_at(state: &mut GameState, def_id: &str, at: ZoneSlot) -> CardInstance {
    put(state, def_id, at, Value::Null)
}

pub fn in_hand(state: &mut GameState, def_id: &str, player: PlayerId, count: i32) -> Vec<CardInstance> {
    (0..count)
        .map(|_| {
            let card = new_instance(state, def_id, player, Zone::Hand { player });
            state.players[player].hand.push(card.clone());
            card
        })
        .collect()
}

/// Sets the player's library, top first, as their own deck: known to them (R311), dealt, not Created (R943),
/// like the testkit scenario's.
pub fn set_library(
    state: &mut GameState,
    player: PlayerId,
    def_ids: &[impl AsRef<str>],
) -> Vec<CardInstance> {
    let mut cards: Vec<CardInstance> = def_ids
        .iter()
        .map(|def_id| new_dealt_instance(state, def_id.as_ref(), player, Zone::Library { player }))
        .collect();
    for card in cards.iter_mut() {
        show_to_owner(card);
    }
    state.players[player].library = cards.clone();
    cards
}

/// `type_` is a `GameEventType` or its string (`"damage"`).
pub fn events_of_type(events: &[GameEvent], type_: impl ToString) -> Vec<GameEvent> {
    let wanted = type_.to_string();
    events
        .iter()
        .filter(|event| event.event_type().as_str() == wanted)
        .cloned()
        .collect()
}

pub fn events_json(events: &[GameEvent], kind: impl ToString) -> Vec<Value> {
    events_of_type(events, kind).into_iter().map(json_of).collect()
}

pub fn ids_of<C: Borrow<CardInstance>>(cards: &[C]) -> Vec<String> {
    cards.iter().map(|card| card.borrow().id.clone()).collect()
}

/// The ids of `cards`, owned or borrowed, in order (#2930).
pub fn ids<C: Borrow<CardInstance>>(cards: impl IntoIterator<Item = C>) -> Vec<String> {
    cards.into_iter().map(|card| card.borrow().id.clone()).collect()
}

pub fn types_of(events: &[GameEvent]) -> Vec<GameEventType> {
    events.iter().map(GameEvent::event_type).collect()
}

pub fn hand_ids(state: &GameState, player: PlayerId) -> Vec<String> {
    ids_of(&state.players[player].hand)
}

pub fn both(script: Script) -> CardScripts {
    CardScripts {
        base: script.clone(),
        radiant: script,
    }
}

/// `extra`'s keys over `base`'s (the cards crate's `merged`); anything but two objects keeps `base`.
pub fn spread(mut base: Value, extra: Value) -> Value {
    if let (Some(into), Value::Object(from)) = (base.as_object_mut(), extra) {
        for (key, value) in from {
            into.insert(key, value);
        }
    }
    base
}

thread_local! {
    /// The rules tests' one nonce counter: libtest gives each test a thread, so its nonces run `act-1`,
    /// `act-2`, … every run.
    static NONCE: Cell<u32> = const { Cell::new(0) };
}

/// The calling test's next nonce, so `reduce`'s dedupe (§9.3) never replays an earlier result.
pub fn next_nonce() -> String {
    NONCE.with(|count| {
        count.set(count.get() + 1);
        format!("act-{}", count.get())
    })
}

/// `body` (an `ActionInput` or its JSON, `playerId` included) as an action with the next nonce, replacing any
/// it carries.
pub fn next_action(body: impl Serialize) -> Action {
    json_as::<ActionInput>(json_of(body)).with_nonce(next_nonce())
}

/// An `ActionInput` from its JSON object (SURFACE §8; #2930).
pub fn input(body: Value) -> ActionInput {
    json_as(body)
}

pub fn act_result(state: &GameState, body: impl Serialize) -> ReduceResult {
    reduce(state, &next_action(body))
}

pub fn act_ok(state: &GameState, body: impl Serialize) -> ReduceResult {
    let action = next_action(body);
    accepted(&action, reduce(state, &action))
}

pub fn act(state: &GameState, body: impl Serialize) -> GameState {
    act_ok(state, body).state
}

/// `act_ok`, logging the action to `log` for a replaying test (§9.2).
pub fn act_logged(state: &GameState, body: impl Serialize, log: &mut Vec<Action>) -> ReduceResult {
    let action = next_action(body);
    let result = accepted(&action, reduce(state, &action));
    log.push(action);
    result
}

/// `act` with a given nonce, so two copies of a state sent one action stay equal, `applied` and all.
pub fn act_with_nonce(state: &GameState, body: impl Serialize, nonce: &str) -> GameState {
    let action = json_as::<ActionInput>(json_of(body)).with_nonce(nonce);
    accepted(&action, reduce(state, &action)).state
}

fn accepted(action: &Action, result: ReduceResult) -> ReduceResult {
    if let Some(error) = &result.error {
        panic!("{} refused: {error}", action.action_type());
    }
    result
}

/// The card as it stands in `state`, by id or a copy.
pub fn live(state: &GameState, card: impl Into<CardRef>) -> CardInstance {
    let id = ref_id(card.into());
    find_instance(state, &id)
        .cloned()
        .unwrap_or_else(|| panic!("no card {id} in the state"))
}

/// The card in `state`, by id or a copy, to change in place.
pub fn live_mut(state: &mut GameState, card: impl Into<CardRef>) -> &mut CardInstance {
    let id = ref_id(card.into());
    find_instance_mut(state, &id).unwrap_or_else(|| panic!("no card {id} in the state"))
}

fn ref_id(card: CardRef) -> String {
    match card {
        CardRef::Text(id) | CardRef::Instance { id, .. } => id,
    }
}

/// One effect applied as `controller`'s, no card or settle, rng cursor written back; its events.
pub fn run_effect(state: &mut GameState, effect: Effect, controller: PlayerId) -> Vec<GameEvent> {
    let (mut events, mut rng) = events_and_rng(state);
    {
        let mut sink = EngineSink::new(state, &mut events, &mut rng);
        let mut ctx = make_context(
            &mut sink,
            None,
            HookOptions {
                controller: Some(controller),
                ..Default::default()
            },
        );
        (effect.apply)(&mut ctx);
    }
    state.rng_cursor = rng.cursor();
    events
}

/// `run_effect` as p1's.
pub fn run_as_p1(state: &mut GameState, effect: Effect) -> Vec<GameEvent> {
    run_effect(state, effect, P1)
}

/// Hook options with `player` controlling (#2930).
pub fn by(player: PlayerId) -> HookOptions {
    HookOptions {
        controller: Some(player),
        ..Default::default()
    }
}

/// `run_effect` under `options`, not a controller.
pub fn run_with_options(state: &mut GameState, effect: Effect, options: HookOptions) -> Vec<GameEvent> {
    let (mut events, mut rng) = events_and_rng(state);
    {
        let mut sink = EngineSink::new(state, &mut events, &mut rng);
        let mut ctx = make_context(&mut sink, None, options);
        (effect.apply)(&mut ctx);
    }
    state.rng_cursor = rng.cursor();
    events
}

/// One effect on a sink over `state`, rng cursor written back; its events.
pub fn run_with_targets(
    state: &mut GameState,
    effect: Effect,
    self_: Option<&CardInstance>,
    targets: Vec<Selection>,
    controller: PlayerId,
) -> Vec<GameEvent> {
    let (mut events, mut rng) = events_and_rng(state);
    {
        let mut sink = EngineSink::new(state, &mut events, &mut rng);
        let mut ctx = make_context(
            &mut sink,
            self_,
            HookOptions {
                controller: Some(controller),
                targets: Some(targets),
                ..Default::default()
            },
        );
        (effect.apply)(&mut ctx);
    }
    state.rng_cursor = rng.cursor();
    events
}

/// One effect for p1, settled as a resolving card's.
pub fn apply_now(state: &mut GameState, effect: Effect) {
    let (mut events, mut rng) = events_and_rng(state);
    {
        let mut sink = EngineSink::new(state, &mut events, &mut rng);
        {
            let mut ctx = make_context(
                &mut sink,
                None,
                HookOptions {
                    controller: Some(P1),
                    ..Default::default()
                },
            );
            (effect.apply)(&mut ctx);
        }
        settle(&mut sink, SettleOptions::default());
    }
    state.rng_cursor = rng.cursor();
}

/// Runs `f` on a sink over `state`; what it emitted.
pub fn run_on_sink<R>(
    state: &mut GameState,
    f: impl FnOnce(&mut EngineSink<'_>) -> R,
) -> (R, Vec<GameEvent>) {
    let mut sink = sink_for(state);
    let out = f(&mut sink);
    let events = sink.events.clone();
    (out, events)
}

/// Both hands kept, in p1's first main phase.
pub fn past_the_mulligans(seed: &str) -> GameState {
    let mut state = begin_game(&new_game(seed, None)).state;
    for player in [P1, P2] {
        let keep: Vec<String> = state.players[player]
            .hand
            .iter()
            .map(|card| card.id.clone())
            .collect();
        state = act(
            &state,
            json_as::<ActionInput>(json!({ "type": "mulligan", "keep": keep, "playerId": player })),
        );
    }
    state
}

#[derive(Clone, Debug)]
pub struct RandomGame {
    pub state: GameState,
    pub log: Vec<Action>,
    pub decks: (Vec<String>, Vec<String>),
}

/// A full §10.7 random-policy game: uniform over legal actions, ending the turn when it is the only one or at
/// AI_END_TURN_PROBABILITY; hero death or the turn cap ends it, never a concede or draw (M1 gate).
pub fn play_random_game(seed: &str, deck_pair: Option<(Vec<String>, Vec<String>)>) -> RandomGame {
    let decks = deck_pair.unwrap_or_else(|| (vanilla_deck(DECK_SIZE, 1), vanilla_deck(DECK_SIZE, 21)));
    let state = begin_game(&new_game(seed, Some(decks.clone()))).state;
    play_random_game_from(state, seed, decks)
}

/// `play_random_game` from a begun game with its own catalog (`new_game` would register over it).
pub fn play_random_game_from(
    mut state: GameState,
    seed: &str,
    decks: (Vec<String>, Vec<String>),
) -> RandomGame {
    let mut policy = Rng::new(&format!("policy-{seed}"), 0);
    let mut log: Vec<Action> = Vec::new();

    let mut step = 0;
    while state.result.is_none() {
        if step > 4000 {
            panic!("game {seed} did not finish");
        }
        let player = seat_to_act(&state).unwrap_or(state.active);
        let actions: Vec<ActionBody> = legal_actions(&state, player)
            .into_iter()
            .filter(|action| {
                !matches!(
                    action.action_type(),
                    ActionType::Concede | ActionType::OfferDraw | ActionType::AnswerDraw
                )
            })
            .collect();
        if actions.is_empty() {
            panic!("no legal action for {player} in game {seed}");
        }

        let others: Vec<&ActionBody> = actions
            .iter()
            .filter(|action| action.action_type() != ActionType::EndTurn)
            .collect();
        let end_turn = actions
            .iter()
            .find(|action| action.action_type() == ActionType::EndTurn);
        // Drawn only when ending the turn is offered beside other actions.
        let take_end = others.is_empty() || (end_turn.is_some() && policy.chance(AI_END_TURN_PROBABILITY));
        let chosen: ActionBody = if take_end {
            match end_turn {
                Some(end) => end.clone(),
                None => others[policy.int(others.len() as i32) as usize].clone(),
            }
        } else {
            others[policy.int(others.len() as i32) as usize].clone()
        };

        let action = Action::new(chosen, player, format!("a{}", log.len()));
        let result = reduce(&state, &action);
        if let Some(error) = &result.error {
            panic!("{} rejected in {seed}: {error}", action.action_type());
        }
        log.push(action);
        state = result.state;
        step += 1;
    }

    RandomGame { state, log, decks }
}

pub fn json_of(value: impl serde::Serialize) -> serde_json::Value {
    serde_json::to_value(value).expect("serializes")
}

/// Through JSON and back, as a paused state crosses a socket or store (§10.1).
pub fn round_trip<T: serde::Serialize + serde::de::DeserializeOwned>(value: &T) -> T {
    serde_json::from_value(json_of(value)).expect("parses back")
}

/// Every key `expected` names matches, recursively; arrays by element and length; the rest by equality.
pub fn matches_object(actual: &serde_json::Value, expected: &serde_json::Value) -> bool {
    use serde_json::Value;
    match (actual, expected) {
        (Value::Object(actual), Value::Object(expected)) => expected
            .iter()
            .all(|(key, value)| actual.get(key).is_some_and(|found| matches_object(found, value))),
        (Value::Array(actual), Value::Array(expected)) => {
            actual.len() == expected.len() && actual.iter().zip(expected).all(|(a, e)| matches_object(a, e))
        }
        _ => actual == expected,
    }
}

pub fn id_at(s: &Scenario, player: PlayerId, lane: i32) -> String {
    s.unit(player, lane)
        .unwrap_or_else(|| panic!("no unit at {player:?}'s lane {lane}"))
        .id
}

pub fn pluck<T: serde::Serialize>(events: &T, key: &str) -> Vec<Value> {
    match serde_json::to_value(events).expect("events serialize") {
        Value::Array(items) => items
            .into_iter()
            .map(|item| item.get(key).cloned().unwrap_or(Value::Null))
            .collect(),
        other => panic!("expected a list of events, got {other}"),
    }
}

pub fn with_sink<R>(state: &mut GameState, run: impl FnOnce(&mut EngineSink) -> R) -> R {
    let (mut events, mut rng) = events_and_rng(state);
    let mut sink = EngineSink::new(state, &mut events, &mut rng);
    run(&mut sink)
}

/// `body` reduced with the player and a fresh nonce; panics on refusal.
pub fn reduce_ok(state: &GameState, player_id: PlayerId, body: Value) -> ReduceResult {
    let mut body = body;
    body["playerId"] = json!(player_id);
    body["nonce"] = json!(next_nonce());
    let result = reduce(state, &json_as::<Action>(body));
    if let Some(error) = &result.error {
        panic!("{error}");
    }
    result
}

/// Apply, drain prompts, run the state check to its game-end point.
pub fn run_settled(state: &mut GameState, effects: &[Effect], controller: PlayerId) {
    let (mut events, mut rng) = events_and_rng(state);
    {
        let mut sink = EngineSink::new(state, &mut events, &mut rng);
        {
            let mut ctx = make_context(
                &mut sink,
                None,
                HookOptions {
                    controller: Some(controller),
                    ..Default::default()
                },
            );
            apply_effects(effects, &mut ctx);
        }
        settle(&mut sink, SettleOptions::default());
    }
    state.rng_cursor = rng.cursor();
}

pub fn instance_ids(events: impl Serialize) -> Vec<String> {
    json_of(events)
        .as_array()
        .map(|list| {
            list.iter()
                .map(|event| event["instanceId"].as_str().unwrap_or_default().to_string())
                .collect()
        })
        .unwrap_or_default()
}

pub fn hero_health(state: &GameState, player: PlayerId) -> i32 {
    state.players[player].hero.health
}

pub fn selection_ids(selections: &[Selection]) -> Vec<String> {
    selections
        .iter()
        .filter_map(|selection| match selection {
            Selection::Instance { instance_id } => Some(instance_id.clone()),
            _ => None,
        })
        .collect()
}

/// Puts `def_id` in `player`'s hand and plays it, `extra` merged into the action.
pub fn play(state: &mut GameState, player: PlayerId, def_id: &str, extra: Value) -> ReduceResult {
    let card = in_hand(state, def_id, player, 1)
        .into_iter()
        .next()
        .expect("a card to play");
    let mut body = json!({ "type": "play", "instanceId": card.id, "playerId": player });
    if let (Some(body), Some(extra)) = (body.as_object_mut(), extra.as_object()) {
        for (key, value) in extra {
            body.insert(key.clone(), value.clone());
        }
    }
    act_ok(state, body)
}

/// p1's main phase, turn 4: nothing `put` is summoning sick (§4.1).
pub fn board(seed: &str) -> GameState {
    let mut state = new_game(seed, None);
    state.turn = 4;
    state.active = P1;
    state.phase = Phase::Main;
    state
}

pub fn panics_with(run: impl FnOnce(), text: &str) {
    let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(run));
    let payload = caught.expect_err("expected a panic");
    let message = payload
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| payload.downcast_ref::<&str>().map(|text| text.to_string()))
        .unwrap_or_default();
    assert!(
        message.contains(text),
        "panic message {message:?} does not contain {text:?}"
    );
}

/// §10.8: the viewer's own hand travels in full.
pub fn own_hand(view: &PlayerView) -> Vec<CardView> {
    match &view.you.hand {
        HandView::Cards(cards) => cards.clone(),
        HandView::Count { .. } => panic!("the viewer's own hand must travel in full (§10.8)"),
    }
}

/// Sets it face-down by Cloaked in this backrow lane: the set card.
pub fn cloak(state: &mut GameState, id: &str, lane: i32) -> CardInstance {
    *state = act(
        state,
        json!({
            "type": "play",
            "instanceId": id,
            "zone": { "row": "backrow", "lane": lane },
            "faceDown": "cloaked",
            "playerId": "p1",
        }),
    );
    must(
        state.players.p1.backrow[(lane - 1) as usize].clone(),
        "the set card in its backrow zone",
    )
}

/// One Buff or Nerf on `id`, drawn at the cursor.
pub fn tune(s: &mut Scenario, id: &str, direction: TuneDirection) {
    let card = s.card(id).clone();
    let state = s.state_mut();
    let (mut events, mut rng) = events_and_rng(state);
    {
        let mut sink = EngineSink::new(state, &mut events, &mut rng);
        let mut ctx = make_context(&mut sink, None, HookOptions::default());
        tune_once(&mut ctx, &card, direction, true);
    }
    state.rng_cursor = rng.cursor();
}

/// `put` refuses an occupied zone; §3.2's Stack pile needs the `stack` flag.
pub fn stack_on(state: &mut GameState, def_id: &str, at: ZoneSlot) -> CardInstance {
    let mut card = state::new_instance(state, def_id, at.player, Zone::Hand { player: at.player });
    let placed = zones::place_on_field(
        state,
        &mut card,
        at,
        zones::PlaceOnFieldOptions { stack: Some(true) },
    );
    assert!(placed, "could not stack {def_id} on {} {}", at.row, at.lane);
    live(state, &card.id)
}

pub fn put_radiant(state: &mut GameState, def_id: &str, at: ZoneSlot) -> CardInstance {
    let player = at.player;
    let mut card = new_instance(state, def_id, player, Zone::Hand { player });
    card.radiant = true;
    let id = card.id.clone();
    assert!(
        place_on_field(state, &mut card, at, Default::default()),
        "could not place {def_id}"
    );
    find_instance(state, &id).cloned().expect("the placed card")
}

pub fn apply(
    bench: &mut Bench,
    state: &mut GameState,
    me: Option<&CardInstance>,
    options: HookOptions,
    effects: Vec<Effect>,
) {
    let me = me.map(|card| {
        find_instance(state, &card.id)
            .cloned()
            .unwrap_or_else(|| card.clone())
    });
    let mut sink = bench.sink(state);
    let mut ctx = make_context(&mut sink, me.as_ref(), options);
    apply_effects(&effects, &mut ctx);
}

pub fn attack_targets_offered(s: &Scenario, attacker: &str) -> Vec<String> {
    let player = s.card(attacker).controller;
    legal_actions(s.state(), player)
        .into_iter()
        .filter_map(|action| match action {
            ActionBody::Attack {
                attacker_id,
                target_id,
            } if attacker_id == attacker => Some(target_id),
            _ => None,
        })
        .collect()
}

pub fn field_of(events: &[GameEvent], kind: GameEventType, field: &str) -> Vec<Value> {
    events_of_type(events, kind)
        .iter()
        .map(|event| json_of(event)[field].clone())
        .collect()
}

pub fn expect_match(actual: impl Serialize, expected: Value) {
    let actual = json_of(actual);
    assert!(
        matches_object(&actual, &expected),
        "{actual} does not match {expected}"
    );
}

pub fn mode_options(options: &[&str]) -> Vec<PromptOption> {
    options
        .iter()
        .map(|option| PromptOption {
            key: format!("mode:{option}"),
            label: option.to_string(),
            selection: Selection::Mode {
                option: option.to_string(),
            },
            cost: None,
            radiant: None,
        })
        .collect()
}

pub fn labels_of<D: std::borrow::Borrow<ChaosEffectDef>>(effects: &[D]) -> Vec<String> {
    effects
        .iter()
        .map(|effect| effect.borrow().label.to_string())
        .collect()
}

pub fn table(cards: Vec<(&str, i32, i32)>) -> WinRateTable {
    WinRateTable {
        patch: "v0.3.X".to_string(),
        source: WinRateSource::Provisional,
        cards: cards
            .into_iter()
            .map(|(id, wins, games)| WinRateRow {
                id: id.to_string(),
                wins,
                games,
            })
            .collect(),
    }
}

/// -1 when absent.
pub fn index_of(types: &[GameEventType], kind: GameEventType) -> i64 {
    types
        .iter()
        .position(|each| *each == kind)
        .map(|at| at as i64)
        .unwrap_or(-1)
}

pub fn play_action(instance_id: &str, targets: Option<&[Selection]>, modes: Option<&[String]>) -> PlayAction {
    let mut body = json!({ "type": "play", "instanceId": instance_id });
    if let Some(targets) = targets {
        body["targets"] = json!(targets);
    }
    if let Some(modes) = modes {
        body["modes"] = json!(modes);
    }
    json_as(body)
}
