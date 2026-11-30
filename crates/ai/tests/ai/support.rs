//! Helpers shared by the AI tests (https://github.com/Jlore-Studios/JackiOh/blob/636d34b9a749d069264b438f761b82c9238e2bd7/docs/polish/3-ai.md §Tests). Not a test file itself. A test that
//! builds a `scenario` itself calls `register_cards` first; real mid-game states come from
//! `create_game`/`begin_game` plus §10.7's random policy.
//!
//! Scenario ids start at `c1`, and `redact` also hides a card in the seat's OWN library whose id was
//! minted for the opponent's opening deck (R73); `create_game` mints p1's deck first, so a scenario seen
//! from p2 would read its own low-numbered library cards as p1's. Every scenario-based AI test therefore
//! puts the AI in p1's seat and keeps the scenario under 20 instances; p2's states come from real games.
//!
//! `det`, `ai_options`, `js`, `unit` and `ids` are here so no test file copies them (#1826, #2930;
//! crates/tools/tests/acceptance.rs refuses a copy).

use std::borrow::Borrow;
use std::cell::Cell;

use jackioh_ai::{
    AI_BUDGET, AI_GATE_BUDGET, AiOptions, AiTurnResult, DeterminizeOptions, Prices, SearchBudget, action_key,
    create_node_counter, decision_prices, det_ground, determinize, play_ai_turn, probe_world, redact,
};
use jackioh_engine::testkit::{
    Action, ActionBody, ActionType, ActivationDecl, ActivationUses, CardDef, CardInstance, CardScripts,
    CatalogQueryArgs, CreateGameOptions, DECK_SIZE, GameState, PLAYER_IDS, Phase, PlayerId, Rng, Script,
    TargetDecl, Value, active_units_of, begin_game, create_game, create_rng, effects, hook, json, json_as,
    legal_actions, opponent_of, query, reduce, register_catalog_as, register_scripts, seat_to_act,
    subsystems,
};

pub use jackioh_engine::testkit::scenario;

/// The cards' ids, in order (#2930).
pub fn ids(cards: &[CardInstance]) -> Vec<String> {
    cards.iter().map(|card| card.id.clone()).collect()
}

/// The prices a decision of `seat`'s at `state` passes its search: `decision_prices` on the probe world
/// of the state redacted for the seat, on a counter that leaves every probe its own cap.
pub fn decision_prices_at(state: &GameState, seat: PlayerId) -> Prices {
    let public = redact(state, seat);
    let probe = probe_world(&public, seat, &det_ground(&public, seat));
    decision_prices(&probe, seat, &create_node_counter(AI_BUDGET.nodes, None))
}

/// `determinize` with the default options.
pub fn det(public: &GameState, seat: PlayerId, rng: &mut Rng) -> GameState {
    determinize(public, seat, rng, DeterminizeOptions::default())
}

/// The AI's options: a stream from `seed` and `budget`, no clock.
pub fn ai_options(seed: &str, budget: SearchBudget) -> AiOptions<'static> {
    AiOptions::with_budget(create_rng(seed, 0), budget)
}

/// A value as its JSON, for comparisons that pin the wire shape rather than a Rust type's name.
pub fn js<T: serde::Serialize>(value: T) -> Value {
    serde_json::to_value(value).expect("serializable")
}

/// The real catalog and card scripts, once per process.
pub fn register_cards() {
    jackioh_cards::register_all();
}

/// R4515000: a full row of five Units, each pinned to its lane: four copies of `unit` (a def id or a
/// scenario entry) in lanes 1 to 4 and `fifth` in lane 5.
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

/// R4515000: a test-only 0/6 Unit token with two Activates, as a launched Starship or a fused card
/// carries them: "ping" deals 1 damage to an enemy Unit, "snipe" 7, each once a turn.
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

/// One of `TWO_GUNS`' Activates, as Cannon mk4 declares its own: `amount` damage to a declared enemy Unit.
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

/// `TWO_GUNS` on top of the real catalog and scripts, for this thread: a token, so no deck, pool or
/// determinization deals it.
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

/// The AI's seat in every scenario-built test (see the header).
pub const AI: PlayerId = PlayerId::P1;
/// The human's seat in every scenario-built test.
pub const HUMAN: PlayerId = PlayerId::P2;
/// The budget a test decides at when it plays whole games only to collect their states, not to
/// judge how well the AI plays: `AI_GATE_BUDGET`'s search at about a quarter of its nodes and one
/// determinization. The numbers of `crates/tools/src/arena.rs`'s `TEST_BUDGET`, which this crate
/// cannot reach (the tools crate builds on it).
pub const TEST_BUDGET: SearchBudget = SearchBudget {
    nodes: 150,
    lethal_nodes: 40,
    determinizations: 1,
    ..AI_GATE_BUDGET
};

// Card lookups

/// Every non-token id of every set, sorted: the pool AI decks and determinizations draw from (R380).
pub fn ai_pool() -> Vec<String> {
    register_cards();
    let mut ids: Vec<String> = query(&CatalogQueryArgs::default())
        .iter()
        .map(|def| def.id.clone())
        .collect();
    ids.sort();
    ids
}

/// Every Trap and Field Trap id of every set: the only defs a face-down sample may take.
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

/// Every def a face-down backrow sample may take: the trap pool and every card that prints Cloaked
/// (R783009), Stinkyscape's #103 Vxyl and #123 Gokugains among them (#1884).
pub fn face_down_pool() -> Vec<String> {
    let mut ids = trap_pool();
    ids.extend(jackioh_engine::alt_play::printed_cloaked_def_ids());
    ids.sort();
    ids.dedup();
    ids
}

/// Every instance in every zone of both players, Stack piles included.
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

/// Whether `player`'s unit zones hold a card of this def (a Stack pile included).
pub fn on_field(state: &GameState, player: PlayerId, def_id: &str) -> bool {
    state.players[player]
        .units
        .iter()
        .any(|pile| pile.iter().flatten().any(|card| card.def_id == def_id))
}

/// `player`'s unit of `def_id` on the field.
pub fn unit<'a>(state: &'a GameState, player: PlayerId, def_id: &str) -> &'a CardInstance {
    active_units_of(state, player)
        .into_iter()
        .find(|unit| unit.def_id == def_id)
        .expect("the unit is on the field")
}

/// `a` and `b` as equal, to the evaluation's rounding.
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

/// Whether `action` is one of `legal_actions(state, seat)`, compared by `action_key`.
pub fn is_legal(state: &GameState, seat: PlayerId, action: impl Borrow<ActionBody>) -> bool {
    let key = action_key(action.borrow());
    legal_actions(state, seat)
        .iter()
        .any(|legal| action_key(legal) == key)
}

thread_local! {
    /// One count per test thread, so every default nonce is fresh.
    static NONCE_COUNTER: Cell<u32> = const { Cell::new(0) };
}

/// One action through `reduce`, panicking with the engine's refusal.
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

// Puzzles (P1–P14)

pub struct PuzzleRun {
    /// The scenario's state before the AI moved.
    pub start: GameState,
    /// `play_ai_turn`'s whole result.
    pub turn: AiTurnResult,
    /// The state after the AI's turn.
    pub end: GameState,
}

/// The puzzle runner: a turn-9 scenario with the AI as p1, then one AI turn at `AI_BUDGET` (the
/// budget the browser plays at). `setup`'s keys win over the defaults.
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

/// A readable trace of a turn's decisions, for failure messages.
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

/// P8–P10's scripted reply: `attacker` attacks with everything it has (the enemy hero first) and
/// answers any prompt with its first legal answer. It stops once its starting turn is over: R82
/// auto-ends a turn with nothing left to do, so the defender's empty turn can end in the same
/// action and give the attacker a later turn's main phase (B18).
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

/// Two distinct-card decks from one seeded shuffle (the fuzz suite's construction), of Core cards so
/// that the fixed deals the tests were written against stay the same.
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

/// A freshly dealt game: `begin_game` done, p1's mulligan open.
pub fn dealt_game(seed: &str) -> GameState {
    register_cards();
    begin_game(&create_game(&CreateGameOptions {
        seed: seed.to_string(),
        decks: random_decks(seed),
        ..CreateGameOptions::default()
    }))
    .state
}

/// A game played by §10.7's random policy (`subsystems::choose_action`), returning the state after
/// every `every`-th action (the dealt state first). Stops at the result or at `max_actions`.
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
