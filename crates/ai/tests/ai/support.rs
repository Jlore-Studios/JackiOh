//! Helpers shared by the AI tests (https://github.com/Jlore-Studios/JackiOh/blob/636d34b9a749d069264b438f761b82c9238e2bd7/docs/polish/3-ai.md §Tests). Not a test file itself. A test that
//! builds a `scenario` itself calls `register_cards` first; real mid-game states come from
//! `create_game`/`begin_game` plus §10.7's random policy.
//!
//! Scenario ids start at `c1`, and `redact` also hides a card in the seat's OWN library whose id was minted
//! for the opponent's opening deck (R73); `create_game` mints p1's deck first, so a scenario seen from p2
//! would read its own library cards as p1's. Scenario-based AI tests therefore put the AI in p1's seat and
//! keep the scenario under 20 instances; p2's states come from real games. `det`, `ai_options`, `js`, `unit`
//! and `ids` live here so no test file copies them (#1826, #2930; crates/scans/tests/acceptance.rs refuses a
//! copy).

use std::borrow::Borrow;
use std::cell::Cell;

use jackioh_ai::{
    AI_BUDGET, AI_GATE_BUDGET, AiOptions, AiTurnResult, CountingNodeCounter, DeterminizeOptions, MatchConfig,
    MatchRecord, Prices, SearchBudget, SeatController, action_key, create_node_counter, decision_prices,
    det_ground, determinize, play_ai_turn, probe_world, redact,
};
use jackioh_engine::testkit::{
    Action, ActionBody, ActionType, ActivationDecl, ActivationUses, CardDef, CardInstance, CardScripts,
    CatalogQueryArgs, CreateGameOptions, DECK_SIZE, GameState, PLAYER_IDS, Phase, PlayerId, Rng, Script,
    TargetDecl, Value, active_units_of, begin_game, create_game, create_rng, effects, hook, json, json_as,
    legal_actions, opponent_of, query, reduce, register_catalog_as, register_scripts, seat_to_act,
    subsystems,
};

pub use jackioh_engine::testkit::scenario;

pub fn ids(cards: &[CardInstance]) -> Vec<String> {
    cards.iter().map(|card| card.id.clone()).collect()
}

/// The prices a decision of `seat`'s at `state` passes its search: `decision_prices` on the probe world of
/// the redacted state, with a counter that leaves every probe its own cap.
pub fn decision_prices_at(state: &GameState, seat: PlayerId) -> Prices {
    let public = redact(state, seat);
    let probe = probe_world(&public, seat, &det_ground(&public, seat));
    decision_prices(&probe, seat, &budget_counter())
}

/// A node counter with the shipped AI's whole budget.
pub fn budget_counter() -> CountingNodeCounter<'static> {
    create_node_counter(AI_BUDGET.nodes, None)
}

pub fn det(public: &GameState, seat: PlayerId, rng: &mut Rng) -> GameState {
    determinize(public, seat, rng, DeterminizeOptions::default())
}

pub fn ai_options(seed: &str, budget: SearchBudget) -> AiOptions<'static> {
    AiOptions::with_budget(create_rng(seed, 0), budget)
}

pub fn js<T: serde::Serialize>(value: T) -> Value {
    serde_json::to_value(value).expect("serializable")
}

pub fn register_cards() {
    jackioh_cards::register_all();
}

/// R767000, R7619000: the last shipped version whose cards evolved, before issue #7619 took Evolve off them.
pub const LAST_EVOLVE_VERSION: &str = "v0.8.5l";

/// R7619000: the `KEPT_SCRIPTS` key of the scripts issue #7619 replaced.
const EVOLVE_KEPT_KEY: &str = "fragment:remove-evolve-and-the-swarm-tag";

/// R4648000, R7619000: runs `run` on today's catalog with the cards issue #7619 changed as they were in
/// `LAST_EVOLVE_VERSION` (their definitions and kept scripts), so the AI's Evolve price, kept for a game of
/// that version, still meets cards that evolve.
pub fn with_evolve_cards<T>(run: impl FnOnce() -> T) -> T {
    register_cards();
    let old =
        jackioh_cards::catalog_defs_at(LAST_EVOLVE_VERSION).expect("the last Evolve version is carried");
    let mut defs = jackioh_cards::CATALOG.clone();
    let mut scripts = indexmap::IndexMap::new();
    for (id, key, kept) in jackioh_cards::KEPT_SCRIPTS {
        if *key == EVOLVE_KEPT_KEY {
            if let Some(def) = old.get(*id) {
                defs.insert((*id).to_string(), def.clone());
            }
            scripts.insert((*id).to_string(), kept());
        }
    }
    let shipped: &'static jackioh_engine::ShippedCatalog = Box::leak(Box::new(
        jackioh_engine::ShippedCatalog::new("before-7619", defs, scripts),
    ));
    jackioh_engine::with_shipped(Some(shipped), run)
}

/// R4515000: a full row of five Units pinned to their lanes: four copies of `unit` in 1 to 4, `fifth` in 5.
pub fn row(unit: Value, fifth: &str) -> Value {
    let unit = if unit.is_string() {
        json!({ "def": unit })
    } else {
        unit
    };
    let mut row: Vec<Value> = (1..=4)
        .map(|lane| {
            let mut copy = unit.clone();
            copy["lane"] = json!(lane);
            copy
        })
        .collect();
    row.push(json!({ "def": fifth, "lane": 5 }));
    Value::Array(row)
}

/// R4515000: a test-only 0/6 Unit token with two Activates, as a launched Starship or fused card carries
/// them: "ping" deals 1 damage to an enemy Unit, "snipe" 7, each once a turn.
pub const TWO_GUNS: &str = "ai-test-two-guns";

fn two_guns_def() -> CardDef {
    let face = json!({
        "attack": 0,
        "health": 6,
        "keywords": [],
        "text": "Activate: Deal 1 damage to an enemy Unit.\nActivate: Deal 7 damage to an enemy Unit.",
    });
    json_as(json!({
        "id": TWO_GUNS,
        "index": "ai-test-two-guns-1",
        "name": "Two Guns (AI test)",
        "set": "Core",
        "type": "Unit",
        "tags": [],
        "rarity": "Token",
        "token": true,
        "cost": 2,
        "base": face,
        "radiant": face,
    }))
}

fn gun(id: &str, amount: i32) -> ActivationDecl {
    ActivationDecl {
        id: id.to_string(),
        label: format!("Deal {amount} damage to an enemy Unit"),
        uses: ActivationUses::Count(1),
        cost: None,
        targets: vec![TargetDecl::target(
            1,
            1,
            json!({ "side": "enemy", "of": ["unit"] }),
        )],
        modes: vec![],
        can_activate: None,
        has: None,
        run: hook(move |_ctx| {
            vec![effects::damage(json_as(
                json!({ "to": { "of": "chosen" }, "amount": amount }),
            ))]
        }),
    }
}

pub fn install_two_guns() {
    register_cards();
    let mut catalog = (*jackioh_cards::CATALOG).clone();
    catalog.insert(TWO_GUNS.to_string(), two_guns_def());
    register_catalog_as(catalog, jackioh_cards::catalog_version());
    let script = Script {
        activations: vec![gun("ping", 1), gun("snipe", 7)],
        ..Script::default()
    };
    let mut scripts = jackioh_cards::scripts_of();
    scripts.insert(
        TWO_GUNS.to_string(),
        CardScripts {
            base: script.clone(),
            radiant: script,
        },
    );
    register_scripts(scripts);
}

pub const AI: PlayerId = PlayerId::P1;
pub const HUMAN: PlayerId = PlayerId::P2;
/// The budget for tests that play whole games only to collect their states: `AI_GATE_BUDGET` at about a
/// quarter of its nodes and one determinization (`crates/tools/src/arena.rs`'s `TEST_BUDGET`, out of reach).
pub const TEST_BUDGET: SearchBudget = SearchBudget {
    nodes: 150,
    lethal_nodes: 40,
    determinizations: 1,
    ..AI_GATE_BUDGET
};

// Card lookups

/// The pool AI decks and determinizations draw from (R380).
pub fn ai_pool() -> Vec<String> {
    register_cards();
    let mut ids: Vec<String> = query(&CatalogQueryArgs::default())
        .iter()
        .map(|def| def.id.clone())
        .collect();
    ids.sort();
    ids
}

pub fn trap_pool() -> Vec<String> {
    register_cards();
    let mut ids: Vec<String> = query(&json_as::<CatalogQueryArgs>(
        json!({ "type": ["Trap", "Field Trap"] }),
    ))
    .iter()
    .map(|def| def.id.clone())
    .collect();
    ids.sort();
    ids
}

/// Every def a face-down backrow sample may take: the trap pool and every card that prints Cloaked (R783009,
/// #1884).
pub fn face_down_pool() -> Vec<String> {
    let mut ids = trap_pool();
    ids.extend(jackioh_engine::alt_play::printed_cloaked_def_ids());
    ids.sort();
    ids.dedup();
    ids
}

pub fn every_card(state: &GameState) -> Vec<&CardInstance> {
    PLAYER_IDS
        .into_iter()
        .flat_map(move |player| {
            let side = &state.players[player];
            side.hand
                .iter()
                .chain(side.library.iter())
                .chain(side.graveyard.iter())
                .chain(side.exile.iter())
                .chain(side.resolving.iter())
                .chain(side.units.iter().flatten().flatten())
                .chain(side.backrow.iter().flatten())
        })
        .collect()
}

pub fn card_by_id<'a>(state: &'a GameState, id: &str) -> Option<&'a CardInstance> {
    every_card(state).into_iter().find(|card| card.id == id)
}

pub fn on_field(state: &GameState, player: PlayerId, def_id: &str) -> bool {
    state.players[player]
        .units
        .iter()
        .any(|pile| pile.iter().flatten().any(|card| card.def_id == def_id))
}

pub fn unit<'a>(state: &'a GameState, player: PlayerId, def_id: &str) -> &'a CardInstance {
    active_units_of(state, player)
        .into_iter()
        .find(|unit| unit.def_id == def_id)
        .expect("the unit is on the field")
}

pub fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} vs {b}");
}

pub fn in_graveyard(state: &GameState, player: PlayerId, def_id: &str) -> bool {
    state.players[player]
        .graveyard
        .iter()
        .any(|card| card.def_id == def_id)
}

// Actions

pub fn is_legal(state: &GameState, seat: PlayerId, action: impl Borrow<ActionBody>) -> bool {
    let key = action_key(action.borrow());
    legal_actions(state, seat)
        .iter()
        .any(|legal| action_key(legal) == key)
}

thread_local! {
    static NONCE_COUNTER: Cell<u32> = const { Cell::new(0) };
}

pub fn act(state: &GameState, player_id: PlayerId, body: impl Borrow<ActionBody>) -> GameState {
    let count = NONCE_COUNTER.with(|counter| {
        counter.set(counter.get() + 1);
        counter.get()
    });
    act_with_nonce(state, player_id, body, &format!("support-{count}"))
}

pub fn act_with_nonce(
    state: &GameState,
    player_id: PlayerId,
    body: impl Borrow<ActionBody>,
    nonce: &str,
) -> GameState {
    let body: &ActionBody = body.borrow();
    let result = reduce(state, &Action::new(body.clone(), player_id, nonce));
    if let Some(error) = result.error {
        panic!("{} for {} refused: {}", body.action_type(), player_id, error);
    }
    result.state
}

pub fn clone(state: &GameState) -> GameState {
    state.clone()
}

/// R188 (B21): the AI's seat in gate game `n`'s log never concedes, offers a draw or accepts one.
pub fn assert_no_draw_play(config: &MatchConfig, record: &MatchRecord, n: i32) {
    let subject = [PlayerId::P1, PlayerId::P2]
        .into_iter()
        .find(|&seat| matches!(config.controllers[seat], SeatController::Ai { .. }))
        .expect("gameConfig seated no AI");
    let ai_actions: Vec<&Action> = record
        .log
        .iter()
        .filter(|action| action.player_id == subject)
        .collect();
    assert!(!ai_actions.is_empty(), "game {n}");
    for action in ai_actions {
        assert_ne!(action.action_type(), ActionType::Concede, "game {n}");
        assert_ne!(action.action_type(), ActionType::OfferDraw, "game {n}");
        if let ActionBody::AnswerDraw { accept } = action.body {
            assert!(!accept, "game {n}");
        }
    }
}

// Puzzles (P1–P14)

pub struct PuzzleRun {
    pub start: GameState,
    pub turn: AiTurnResult,
    pub end: GameState,
}

/// The puzzle runner: a turn-9 scenario with the AI as p1, then one AI turn at `AI_BUDGET`; `setup`'s keys
/// win.
pub fn run_puzzle(name: &str, setup: Value) -> PuzzleRun {
    run_puzzle_with(name, setup, AI_BUDGET)
}

pub fn run_puzzle_with(name: &str, setup: Value, budget: SearchBudget) -> PuzzleRun {
    register_cards();
    let mut options = json!({ "seed": format!("puzzle-{name}"), "active": AI, "turn": 9 });
    if let (Some(base), Value::Object(extra)) = (options.as_object_mut(), setup) {
        for (key, value) in extra {
            base.insert(key, value);
        }
    }
    let s = scenario(options);
    let start = s.state().clone();
    let mut ai = AiOptions::with_budget(create_rng(&format!("puzzle:{name}"), 0), budget);
    let turn = play_ai_turn(&start, AI, &mut ai);
    let end = turn.state.clone();
    PuzzleRun { start, turn, end }
}

pub fn trace(turn: &AiTurnResult) -> String {
    turn.decisions
        .iter()
        .map(|decision| {
            format!(
                "{}:{}",
                decision.reason,
                serde_json::to_string(&decision.action).unwrap_or_default()
            )
        })
        .collect::<Vec<_>>()
        .join(" | ")
}

/// P8–P10's scripted reply: `attacker` attacks with everything (the enemy hero first) and answers any prompt
/// with its first legal answer. It stops once its starting turn is over (R82 auto-ends an empty turn, B18).
pub fn all_out_attack(start: &GameState, attacker: PlayerId) -> GameState {
    let mut state = start.clone();
    let hero_target = format!("hero-{}", opponent_of(attacker));
    for step in 0..200 {
        if state.result.is_some() {
            return state;
        }
        if state.turn != start.turn {
            return state;
        }
        if let Some(pending) = &state.pending {
            let holder = pending.player_id;
            let Some(answer) = legal_actions(&state, holder).into_iter().next() else {
                return state;
            };
            state = act_with_nonce(&state, holder, answer, &format!("all-out-{step}"));
            continue;
        }
        if state.active != attacker || state.phase != Phase::Main {
            return state;
        }
        let attacks: Vec<ActionBody> = legal_actions(&state, attacker)
            .into_iter()
            .filter(|action| action.action_type() == ActionType::Attack)
            .collect();
        let pick = attacks
            .iter()
            .find(
                |action| matches!(action, ActionBody::Attack { target_id, .. } if *target_id == hero_target),
            )
            .or_else(|| attacks.first())
            .cloned();
        let Some(pick) = pick else {
            return state;
        };
        state = act_with_nonce(&state, attacker, pick, &format!("all-out-{step}"));
    }
    panic!("the scripted all-out attack did not finish in 200 steps");
}

// Real games

/// Two distinct-card decks from one seeded shuffle (the fuzz suite's construction), of Core cards.
pub fn random_decks(seed: &str) -> (Vec<String>, Vec<String>) {
    random_decks_sized(seed, (DECK_SIZE, DECK_SIZE))
}

pub fn random_decks_sized(seed: &str, sizes: (i32, i32)) -> (Vec<String>, Vec<String>) {
    register_cards();
    let mut core: Vec<String> = query(&json_as::<CatalogQueryArgs>(json!({ "set": "Core" })))
        .iter()
        .map(|def| def.id.clone())
        .collect();
    core.sort();
    let shuffled = create_rng(&format!("ai-test-decks:{seed}"), 0).shuffle(&core);
    let first = sizes.0 as usize;
    let second = sizes.1 as usize;
    (
        shuffled[..first].to_vec(),
        shuffled[first..first + second].to_vec(),
    )
}

pub fn dealt_game(seed: &str) -> GameState {
    register_cards();
    begin_game(&create_game(&CreateGameOptions {
        seed: seed.to_string(),
        decks: random_decks(seed),
        ..CreateGameOptions::default()
    }))
    .state
}

/// A game played by §10.7's random policy (`subsystems::choose_action`): the state after every `every`-th
/// action (the dealt state first), until the result or `max_actions`.
pub fn random_policy_states(seed: &str, every: usize, max_actions: usize) -> Vec<GameState> {
    let mut state = dealt_game(seed);
    let mut policy = create_rng(&format!("ai-test-policy:{seed}"), 0);
    let mut states: Vec<GameState> = vec![state.clone()];
    let mut n = 0;
    while state.result.is_none() && n < max_actions {
        let player = seat_to_act(&state).expect("a live game has a seat to act");
        let Some(chosen) = subsystems::choose_action(&state, player, &mut policy) else {
            break;
        };
        let kind = chosen.action_type();
        let result = reduce(&state, &Action::new(chosen, player, format!("rp-{n}")));
        if let Some(error) = result.error {
            panic!("{seed}: {kind} refused: {error}");
        }
        state = result.state;
        if (n + 1) % every == 0 {
            states.push(state.clone());
        }
        n += 1;
    }
    states
}

// Cards a line changes (R9740000)

/// `state` after `seat` plays its first `def_id` in hand onto one of its Units (R1086), the only one it can.
pub fn equipped(state: &GameState, seat: PlayerId, def_id: &str) -> GameState {
    let item = state.players[seat]
        .hand
        .iter()
        .find(|card| card.def_id == def_id)
        .expect("the Equip card is in hand")
        .id
        .clone();
    let play = legal_actions(state, seat)
        .into_iter()
        .find(|action| {
            matches!(action, ActionBody::Play { instance_id, equip: Some(true), .. } if *instance_id == item)
        })
        .expect("an Equip play");
    act(state, seat, &play)
}

/// `state` after the engine fuses card `added` into field card `kept` (R77), which keeps its instance.
pub fn fused_into(state: &GameState, kept: &str, added: &str) -> GameState {
    let card = |id: &str| card_by_id(state, id).expect("the card").clone();
    let args = subsystems::fuse::FuseArgs {
        ingredients: vec![card(added)],
        target: Some(card(kept)),
        ..Default::default()
    };
    let mut after = state.clone();
    let mut events = Vec::new();
    let mut rng = Rng::new(&state.seed, state.rng_cursor);
    subsystems::fuse::fuse(
        &mut jackioh_engine::EngineSink::new(&mut after, &mut events, &mut rng),
        args,
    )
    .expect("the fusion happens");
    after
}

/// `state` with card `id` changed by `edit`.
pub fn edited(state: &GameState, id: &str, edit: impl FnOnce(&mut CardInstance)) -> GameState {
    let mut after = state.clone();
    edit(jackioh_engine::find_instance_mut(&mut after, id).expect("the card"));
    after
}
