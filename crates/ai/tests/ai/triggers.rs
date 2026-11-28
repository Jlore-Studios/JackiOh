//! A unit's text that answers an event in the AI's evaluation (R5247000): the decision's root stages, on a
//! sandbox copy, one of each event a unit's triggers name of those it can stage (a probe Unit summoned on
//! either side, one destroyed on either side, a Unit and a Spell cast by the unit's opponent, a hit on the
//! unit itself), each beside the same event with the unit as its hookless twin (`trigger_prices`), for every
//! unit acting on either field and every Unit in the seat's own hand, placed first; `unit_worth` adds
//! `AI_EVAL.trigger` of the sum, the seat's units and the enemy's alike. A face-down or enemy hand card is
//! never probed and hidden cards change no decision (R185), a trigger on any other event prices nothing,
//! and a zero weight, the frozen baseline's, reads no price.
//!
//! The cards: Distributed Mind, (3) 3/5, "Once per turn, when another friendly Unit dies, draw a card."; Hive
//! Overseer, (3) 2/8 Taunt, "Whenever a friendly Unit dies, summon a Drone."; Knife Juggler, (1) 3/2 Pierce,
//! "After you summon a Unit, deal 1 damage to a random enemy."; Rampaging Rhino, (2) 5/9 Rush, Windfury,
//! "Whenever this takes damage, discard a random card."; Jlockwork Machine, (3) 10/10 Rush, "Whenever your
//! opponent plays a card, exile the top card of your deck."; The Maestro, (4) 4/4, "When you spend mana,
//! place 1 Plague Counter on this." and an Activate; Plagiarism Bot, (2) 3/3, "Once per turn, when your
//! opponent plays a Spell, add a copy of it to your hand."; A Wee Whelp, (1) 2/1, "Evolves after this
//! destroys a Unit. / Evolve: Gain +8/+8."; the (1) Traps Sheepish and My Pawn; and Mr. Vanilla, a (1) 4/4
//! with no text (`plain`).
//!
//! Below them, the two scenes issue #5247 asked for hold `AI_EVAL.trigger` at its untuned 0.5: at 0, the
//! weight `main` played at, the AI's one attacker kills a vanilla 4/6 over a Distributed Mind, and its Hive
//! Overseer trades into a 4/4 where its plain 5/4 would; at 0.5 it kills the engine and keeps its own.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, ai_options, close, decision_prices_at, register_cards, unit};

const MIND: &str = "infiniteassault-084";
const OVERSEER: &str = "infiniteassault-092";
const JUGGLER: &str = "traininggrounds-018";
const RHINO: &str = "meditative-002";
const JLOCKWORK: &str = "meditative-003";
const MAESTRO: &str = "meditative-069";
const PLAGIARISM: &str = "infiniteassault-181";
const WHELP: &str = "stinkyscapeplus-101";
const VANILLA: &str = "core-008";
const SHEEPISH: &str = "core-041";
const MY_PAWN: &str = "core-096";
const LIBRARY: &[&str] = &[VANILLA, VANILLA, VANILLA, VANILLA];

/// The AI's turn with the AI's side `p1` and the human's `p2`, each with `LIBRARY` added.
fn board(seed: &str, mut p1: Value, mut p2: Value) -> GameState {
    register_cards();
    p1["library"] = json!(LIBRARY);
    p2["library"] = json!(LIBRARY);
    scenario(json!({ "seed": seed, "p1": p1, "p2": p2 }))
        .state()
        .clone()
}

/// A Mr. Vanilla set to `attack`/`health`: a body with no text and no keyword, the size of the unit a
/// test weighs it against.
fn plain(attack: i32, health: i32) -> Value {
    json!({ "def": VANILLA, "statsOverride": { "attack": attack, "health": health } })
}

/// The AI's trigger prices on `state` and the nodes their probes spent.
fn priced(state: &GameState) -> (Vec<TriggerPrice>, usize) {
    let counter = create_node_counter(AI_BUDGET.nodes, None);
    let prices = trigger_prices(state, AI, &counter);
    (prices, counter.used())
}

/// `triggers` as a decision passes them, with no other price.
fn prices_of(triggers: Vec<TriggerPrice>) -> Prices {
    Prices {
        triggers,
        ..Prices::default()
    }
}

/// `state` with each of `player`'s units holding Taunt, so every attack on that side must meet one.
fn taunting(mut state: GameState, player: PlayerId) -> GameState {
    let ids: Vec<String> = active_units_of(&state, player)
        .iter()
        .map(|card| card.id.clone())
        .collect();
    for id in ids {
        find_instance_mut(&mut state, &id)
            .expect("a unit on the field")
            .granted_keywords
            .push(Keyword::Taunt);
    }
    state
}

/// The price of `controller`'s `def_id`, which must be priced.
fn price_of(prices: &[TriggerPrice], def_id: &str, controller: PlayerId) -> f64 {
    prices
        .iter()
        .find(|entry| entry.def_id == def_id && entry.controller == controller)
        .map(|entry| entry.price)
        .unwrap_or_else(|| panic!("{controller}'s {def_id}'s triggers are priced: {prices:?}"))
}

#[test]
fn r5247000_engine_units_price_above_their_twins() {
    // The Mind draws, the Overseer summons a Drone, the Juggler hits the enemy hero and Plagiarism Bot copies
    // the human's Spell into its controller's hand.
    for engine in [MIND, OVERSEER, JUGGLER, PLAGIARISM] {
        let state = board("ai-trigger-engines", json!({ "field": [engine] }), json!({}));
        let card = unit(&state, AI, engine);
        let (prices, used) = priced(&state);
        let price = price_of(&prices, engine, AI);
        assert!(price > 0.0, "{engine}: what its text answers counts: {price}");
        assert!(
            (1..=AI_TRIGGER_PROBE_NODES).contains(&used),
            "{engine}: {used} nodes"
        );
        let unpriced = unit_worth(&state, card, &AI_EVAL, Prices::NONE);
        let worth = unit_worth(&state, card, &AI_EVAL, &prices_of(prices));
        close(worth - unpriced, AI_EVAL.trigger * price);
    }
}

#[test]
fn r5247000_drawbacks_price_below_their_twins() {
    for (drawback, p1) in [
        // The Rhino's hit discards its controller's one hand card.
        (RHINO, json!({ "field": [RHINO], "hand": [VANILLA] })),
        // The Machine exiles the top of its controller's deck at each of the human's plays.
        (JLOCKWORK, json!({ "field": [JLOCKWORK] })),
    ] {
        let state = board("ai-trigger-drawbacks", p1, json!({}));
        let card = unit(&state, AI, drawback);
        let (prices, _) = priced(&state);
        let price = price_of(&prices, drawback, AI);
        assert!(price < 0.0, "{drawback}: its text is a debt: {price}");
        let unpriced = unit_worth(&state, card, &AI_EVAL, Prices::NONE);
        let worth = unit_worth(&state, card, &AI_EVAL, &prices_of(prices));
        assert!(worth < unpriced, "{drawback}: {worth} against {unpriced}");
    }
}

#[test]
fn r5247000_a_vanilla_copy_prices_as_its_twin() {
    // A Vanilla card runs no text (§6.3): it is its own twin, so nothing is staged for it.
    let mut state = board(
        "ai-trigger-vanilla",
        json!({ "field": [MIND, VANILLA] }),
        json!({}),
    );
    let mind = unit(&state, AI, MIND).id.clone();
    find_instance_mut(&mut state, &mind).expect("the Mind").vanilla = true;
    let (prices, used) = priced(&state);
    assert_eq!((prices.clone(), used), (vec![], 0));
    let card = unit(&state, AI, MIND);
    assert_eq!(
        unit_worth(&state, card, &AI_EVAL, &prices_of(prices)),
        unit_worth(&state, card, &AI_EVAL, Prices::NONE)
    );
}

#[test]
fn r5247000_the_ai_kills_the_engine_it_used_to_leave() {
    // Both of the human's units hold Taunt, so the AI's one attacker must kill one of them: a vanilla 4/6,
    // which `unit_worth` values above the Mind, or the Mind, which draws its controller a card at each of
    // its other units' deaths. At `AI_EVAL.trigger` 0, `main`'s play, it kills the 4/6 on both seeds.
    for (seed, field) in [
        ("ai-trigger-engine", json!([MIND, plain(4, 6)])),
        ("ai-trigger-engine-flipped", json!([plain(4, 6), MIND])),
    ] {
        let state = taunting(
            board(seed, json!({ "field": [plain(7, 7)] }), json!({ "field": field })),
            HUMAN,
        );
        let (mind, body) = (unit(&state, HUMAN, MIND), unit(&state, HUMAN, VANILLA));
        assert!(
            unit_worth(&state, body, &AI_EVAL, Prices::NONE)
                > unit_worth(&state, mind, &AI_EVAL, Prices::NONE),
            "{seed}: the 4/6 is the bigger body"
        );
        let triggers = decision_prices_at(&state, AI).triggers;
        assert!(price_of(&triggers, MIND, HUMAN) > 0.0, "{seed}: {triggers:?}");
        let mind = mind.id.clone();
        let attacker = unit(&state, AI, VANILLA).id.clone();
        for budget in [AI_GATE_BUDGET, AI_BUDGET] {
            let turn = play_ai_turn(&state, AI, &mut ai_options(seed, budget));
            let target = turn.actions.iter().find_map(|action| match &action.body {
                ActionBody::Attack {
                    attacker_id,
                    target_id,
                } if *attacker_id == attacker => Some(target_id.clone()),
                _ => None,
            });
            assert_eq!(
                target.as_deref(),
                Some(mind.as_str()),
                "{seed} at {budget:?}: {:?}",
                turn.actions
            );
        }
    }
}

#[test]
fn r5247000_the_ai_keeps_its_hive_overseer_when_another_attack_trades() {
    // The human's 4/4 holds Taunt, so one of the AI's two attackers trades with it before the other may
    // reach the hero: a plain 5/4, which `unit_worth` values above the Overseer, or the Overseer, whose
    // text summons a Drone at each friendly death. At `AI_EVAL.trigger` 0, `main`'s play, the Overseer
    // trades on both seeds and the 5/4 goes on.
    let overseer = json!({ "def": OVERSEER, "statsOverride": { "attack": 4, "health": 3 } });
    for (seed, field) in [
        ("ai-trigger-overseer", json!([overseer.clone(), plain(5, 4)])),
        (
            "ai-trigger-overseer-flipped",
            json!([plain(5, 4), overseer.clone()]),
        ),
    ] {
        let state = taunting(
            board(seed, json!({ "field": field }), json!({ "field": [plain(4, 4)] })),
            HUMAN,
        );
        let (own, body) = (unit(&state, AI, OVERSEER), unit(&state, AI, VANILLA));
        assert!(
            unit_worth(&state, body, &AI_EVAL, Prices::NONE)
                > unit_worth(&state, own, &AI_EVAL, Prices::NONE),
            "{seed}: the 5/4 is the bigger body"
        );
        let triggers = decision_prices_at(&state, AI).triggers;
        assert!(price_of(&triggers, OVERSEER, AI) > 0.0, "{seed}: {triggers:?}");
        let (own, foe) = (own.id.clone(), unit(&state, HUMAN, VANILLA).id.clone());
        for budget in [AI_GATE_BUDGET, AI_BUDGET] {
            let turn = play_ai_turn(&state, AI, &mut ai_options(seed, budget));
            let on_field = |id: &str| {
                find_instance(&turn.state, id).is_some_and(|card| card.zone.z() == ZoneName::Field)
            };
            assert!(
                !on_field(&foe),
                "{seed} at {budget:?}: the 4/4 is traded: {:?}",
                turn.actions
            );
            assert!(
                on_field(&own),
                "{seed} at {budget:?}: the Overseer stays: {:?}",
                turn.actions
            );
        }
    }
}

#[test]
fn r5247000_r185_hidden_cards_are_never_probed() {
    let a = board(
        "ai-trigger-r185",
        json!({ "field": [plain(7, 7)] }),
        json!({ "hand": [VANILLA], "backrow": [SHEEPISH], "field": [MIND, plain(3, 5)] }),
    );
    let mut b = a.clone();
    b.players[HUMAN].hand[0].def_id = OVERSEER.to_string();
    b.players[HUMAN]
        .backrow
        .iter_mut()
        .flatten()
        .next()
        .expect("the enemy's Trap is set")
        .def_id = MY_PAWN.to_string();
    // The probe world as `decide` builds it: the seat's view, determinized on the probe seed.
    let probe_of = |state: &GameState| {
        let public = redact(state, AI);
        let ground = det_ground(&public, AI);
        determinize_on(
            &public,
            AI,
            &mut Rng::new(AI_SEARCH.probe_seed, 0),
            DeterminizeOptions::default(),
            &ground,
        )
    };
    let (on_a, on_b) = (priced(&probe_of(&a)), priced(&probe_of(&b)));
    assert!(price_of(&on_a.0, MIND, HUMAN) > 0.0, "{on_a:?}");
    assert_eq!(
        on_a, on_b,
        "the enemy's hand card and face-down Trap change no price and no node"
    );
    let decide_on = |state: &GameState| {
        decide(state, AI, &mut AiOptions::new(create_rng("ai-trigger-r185", 0))).expect("the AI acts")
    };
    let (on_a, on_b) = (decide_on(&a), decide_on(&b));
    assert_eq!(on_a.action, on_b.action);
    assert_eq!(on_a.line, on_b.line);
}

#[test]
fn r5247000_an_event_the_probe_cannot_stage_prices_nothing() {
    // The Maestro answers its controller's spent mana, which the probe does not stage.
    let state = board(
        "ai-trigger-unstaged",
        json!({ "field": [MAESTRO] }),
        json!({ "field": [MAESTRO] }),
    );
    assert_eq!(priced(&state), (vec![], 0));
}

#[test]
fn r5247000_a_card_that_can_still_evolve_is_left_to_its_evolution() {
    // The Whelp's "Evolves after this destroys a Unit" is a trigger on a death, the Event road R4648000
    // prices: the trigger probe stages nothing for it.
    let state = board(
        "ai-trigger-evolve",
        json!({ "field": [WHELP] }),
        json!({ "field": [WHELP] }),
    );
    assert_eq!(priced(&state), (vec![], 0));
}

#[test]
fn r5247000_a_hit_that_would_kill_the_unit_is_not_staged() {
    // On 1 health the Rhino's hit would kill it, and its twin's death would price its Death.
    let state = board(
        "ai-trigger-lethal-hit",
        json!({
            "field": [{ "def": RHINO, "statsOverride": { "attack": 5, "health": 1 } }],
            "hand": [VANILLA],
        }),
        json!({}),
    );
    assert_eq!(priced(&state), (vec![], 0));
}

#[test]
fn r5247000_a_zero_weight_reads_no_price() {
    const ZERO: EvalWeights = EvalWeights {
        trigger: 0.0,
        ..AI_EVAL
    };
    assert_eq!(GREEDY_EVAL.trigger, 0.0);
    let state = board(
        "ai-trigger-zero",
        json!({ "field": [MIND] }),
        json!({ "field": [OVERSEER] }),
    );
    let (prices, _) = priced(&state);
    assert!(
        price_of(&prices, MIND, AI) > 0.0 && price_of(&prices, OVERSEER, HUMAN) > 0.0,
        "{prices:?}"
    );
    let prices = prices_of(prices);
    let (mind, overseer) = (unit(&state, AI, MIND), unit(&state, HUMAN, OVERSEER));
    for w in [&ZERO, &GREEDY_EVAL] {
        assert_eq!(
            evaluate_priced(&state, AI, NextSwing::Enemy, w, &prices),
            evaluate_priced(&state, AI, NextSwing::Enemy, w, Prices::NONE)
        );
        for card in [mind, overseer] {
            assert_eq!(
                unit_worth(&state, card, w, &prices),
                unit_worth(&state, card, w, Prices::NONE)
            );
            assert_eq!(
                kill_worth(&state, card, w, &prices),
                kill_worth(&state, card, w, Prices::NONE)
            );
        }
    }
}

#[test]
fn r5247000_an_own_hand_unit_is_priced_as_it_would_arrive() {
    // Placed first (R923001), the Rhino's hit discards a card of the hand it came from.
    let state = board("ai-trigger-hand", json!({ "hand": [RHINO, VANILLA] }), json!({}));
    let (prices, used) = priced(&state);
    assert!(price_of(&prices, RHINO, AI) < 0.0, "{prices:?}");
    assert!(
        (3..=AI_TRIGGER_PROBE_NODES).contains(&used),
        "a spawn and two hits: {used}"
    );
}

#[test]
fn r5247000_the_probes_stay_within_their_cap_and_the_decision_within_its_budget() {
    let field = json!([MIND, OVERSEER, JUGGLER, RHINO, JLOCKWORK]);
    let state = board(
        "ai-trigger-budget",
        json!({ "field": field, "hand": [VANILLA] }),
        json!({ "field": field, "hand": [VANILLA] }),
    );
    let (prices, used) = priced(&state);
    assert!(!prices.is_empty(), "{prices:?}");
    assert!(used <= AI_TRIGGER_PROBE_NODES, "{used}");
    let decision = decide(
        &state,
        AI,
        &mut AiOptions::new(create_rng("ai-trigger-budget", 0)),
    )
    .expect("the AI acts");
    assert!(decision.stats.nodes <= AI_BUDGET.nodes, "{:?}", decision.stats);
}
