//! #9021: an own play watch (R1863000) priced at the cards its chain still brings (R9021000).

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, register_cards};

const THEORY_I: &str = "stinkyscape-044";
const THEORY_II: &str = "stinkyscapeplus-132";
const THEORY_III: &str = "stinkyscapeplus-133";
const SONGBIRD: &str = "vainglorious-124";
const VIOLA: &str = "vainglorious-054";
const VANILLA: &str = "core-008";
/// Prem Panther (2).
const RIVAL: &str = "core-032";
const LIBRARY: &[&str] = &[VANILLA, VANILLA, VANILLA, VANILLA, VANILLA, VANILLA];

const CORES: [&str; 10] = [
    "stinkyscape-027",
    "stinkyscape-028",
    "stinkyscape-029",
    "stinkyscape-030",
    "stinkyscape-031",
    "stinkyscape-032",
    "stinkyscape-033",
    "stinkyscape-034",
    "stinkyscape-035",
    "stinkyscape-036",
];
const ALPHA: [&str; 5] = [
    "stinkyscapeplus-110",
    "stinkyscapeplus-111",
    "stinkyscapeplus-112",
    "stinkyscapeplus-113",
    "stinkyscapeplus-114",
];
const BETA: [&str; 5] = [
    "stinkyscapeplus-115",
    "stinkyscapeplus-116",
    "stinkyscapeplus-117",
    "stinkyscapeplus-118",
    "stinkyscapeplus-119",
];
const ZETA: [&str; 5] = [
    "stinkyscapeplus-133-1",
    "stinkyscapeplus-133-2",
    "stinkyscapeplus-133-3",
    "stinkyscapeplus-133-4",
    "stinkyscapeplus-133-5",
];

const UNREAD: EvalWeights = EvalWeights {
    lasting_player_mods_read: false,
    ..AI_EVAL
};

fn scene(seed: &str, p1: Value) -> Scenario {
    register_cards();
    let mut p1 = p1;
    p1["library"] = json!(LIBRARY);
    let mut s = scenario(json!({
        "seed": seed,
        "active": "p1",
        "turn": 7,
        "p1": p1,
        "p2": { "hand": [VANILLA], "library": LIBRARY },
    }));
    for player in [PlayerId::P1, PlayerId::P2] {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s
}

/// `def_id` cast from hand with the mana for its whole chain.
fn cast(def_id: &str, radiant: bool, opts: Value) -> Scenario {
    let mut s = scene(
        "r9021000",
        json!({ "hand": [{ "def": def_id, "radiant": radiant }, VANILLA], "mana": 40 }),
    );
    s.play(def_id, opts);
    s
}

/// What the read adds to `seat`'s score when its decision expects `turns` more turns.
fn read_adds(state: &GameState, seat: PlayerId, turns: i32) -> f64 {
    let prices = Prices {
        stay_turns: Some(turns),
        ..Prices::default()
    };
    evaluate_priced(state, seat, NextSwing::Enemy, &AI_EVAL, &prices)
        - evaluate_priced(state, seat, NextSwing::Enemy, &UNREAD, &prices)
}

fn price(def_id: &str) -> f64 {
    let cost = f64::from(query_cost(&jackioh_cards::card_def(def_id)));
    AI_EVAL.hand_card + AI_EVAL.hand_per_cost * cost.min(AI_EVAL.hand_cost_cap)
}

/// The first of `to_come` whole, each later one at `stay_turn_share` of the one before.
fn chain(to_come: &[&str]) -> f64 {
    to_come.iter().rev().fold(0.0, |later, def_id| {
        price(def_id) + AI_EVAL.stay_turn_share * later
    })
}

fn close(got: f64, want: f64, what: &str) {
    assert!((got - want).abs() < 1e-9, "{what}: {got}, want {want}");
}

fn holds(state: &GameState, def_id: &str) -> bool {
    state.players[AI].hand.iter().any(|card| card.def_id == def_id)
}

/// Plays the rung `at`, with the Tributes it asks.
fn climb(s: &mut Scenario, rungs: &[&str], at: usize) {
    let tributes: Vec<String> = active_units_of(s.state(), AI)
        .iter()
        .map(|unit| unit.id.clone())
        .take(at.saturating_sub(2))
        .collect();
    s.play(rungs[at], json!({ "tributes": tributes }));
}

#[test]
fn r9021000_a_held_chain_is_worth_its_cards_to_come() {
    for radiant in [false, true] {
        let s = cast(THEORY_III, radiant, json!({}));
        let adds = read_adds(s.state(), AI, 5);
        assert!(adds > 0.0);
        close(adds, chain(&ZETA[1..]), "Great Paperclip Theory III");
    }
    for (mode, rungs) in [("α", ALPHA), ("β", BETA)] {
        let s = cast(THEORY_II, true, json!({ "modes": [mode] }));
        close(read_adds(s.state(), AI, 5), chain(&rungs[1..]), mode);
    }
    let s = cast(THEORY_II, false, json!({}));
    let rungs = if holds(s.state(), ALPHA[0]) { ALPHA } else { BETA };
    close(
        read_adds(s.state(), AI, 5),
        chain(&rungs[1..]),
        "the coin's ladder",
    );
    let s = cast(THEORY_I, false, json!({}));
    close(
        read_adds(s.state(), AI, 20),
        chain(&CORES[1..]),
        "every Drone Core",
    );
    close(
        read_adds(s.state(), AI, 5),
        chain(&CORES[1..6]),
        "five turns of Drone Cores",
    );
}

#[test]
fn r9021000_the_table_names_the_card_each_ladder_ends_on() {
    let ladders = [
        (THEORY_II, json!({ "modes": ["α"] }), ALPHA),
        (THEORY_II, json!({ "modes": ["β"] }), BETA),
        (THEORY_III, json!({}), ZETA),
    ];
    for ((def_id, opts, rungs), entry) in ladders.into_iter().zip(AI_CHAIN_LAST_CARDS) {
        assert_eq!(entry, (rungs[3], rungs[4]));
        let mut s = cast(def_id, true, opts);
        for at in 0..4 {
            assert!(!holds(s.state(), entry.1), "{} comes last", entry.1);
            climb(&mut s, &rungs, at);
        }
        assert!(holds(s.state(), entry.1), "{} adds {}", entry.0, entry.1);
    }
    assert!(AI_CHAIN_LAST_CARDS.iter().all(|(before, _)| *before != CORES[9]));
}

#[test]
fn r9021000_the_last_listed_card_still_has_one_to_come() {
    let mut s = cast(THEORY_III, false, json!({}));
    for at in 0..3 {
        climb(&mut s, &ZETA, at);
    }
    close(read_adds(s.state(), AI, 5), price(ZETA[4]), "Sceptumbra held");
    climb(&mut s, &ZETA, 3);
    assert!(holds(s.state(), ZETA[4]));
    close(read_adds(s.state(), AI, 5), 0.0, "Reignclipse held");
}

#[test]
fn r9021000_no_chain_card_in_hand_adds_nothing() {
    for def_id in [THEORY_I, THEORY_II, THEORY_III] {
        let mut s = cast(def_id, false, json!({}));
        assert!(read_adds(s.state(), AI, 5) > 0.0, "{def_id}");
        let hand = &mut s.state_mut().players[AI].hand;
        hand.retain(|card| card.def_id == VANILLA);
        close(read_adds(s.state(), AI, 5), 0.0, def_id);
    }
}

#[test]
fn r9021000_cards_before_the_held_one_do_not_count() {
    let mut s = cast(THEORY_I, false, json!({}));
    for card in &mut s.state_mut().players[AI].hand {
        if card.def_id == CORES[0] {
            card.def_id = CORES[4].to_string();
        }
    }
    close(
        read_adds(s.state(), AI, 20),
        chain(&CORES[5..]),
        "Drone Core VI onward",
    );
}

#[test]
fn r9021000_the_value_falls_as_the_chain_is_played_and_with_one_turn_left() {
    let mut s = cast(THEORY_III, false, json!({}));
    close(read_adds(s.state(), AI, 1), price(ZETA[1]), "one turn left");
    let mut before = read_adds(s.state(), AI, 5);
    assert!(read_adds(s.state(), AI, 1) < before);
    for (at, rung) in ZETA.iter().enumerate().take(4) {
        climb(&mut s, &ZETA, at);
        let after = read_adds(s.state(), AI, 5);
        assert!(after < before, "{rung} played: {after}, was {before}");
        before = after;
    }
}

#[test]
fn r9021000_songbirds_watch_adds_nothing() {
    for radiant in [false, true] {
        let mut s = cast(SONGBIRD, radiant, json!({}));
        s.answer(pick::mode("discord"));
        let state = s.state();
        assert!(holds(state, VIOLA));
        assert!(state.players[AI].mods.iter().any(
            |held| matches!(&held.kind, ModifierKind::PlayWatch { def_ids, .. } if def_ids == &[VIOLA])
        ));
        close(read_adds(state, AI, 5), 0.0, "Songbird's watch");
    }
}

#[test]
fn r9021000_an_opponents_watch_adds_nothing() {
    let mut s = cast(THEORY_III, false, json!({}));
    close(read_adds(s.state(), HUMAN, 5), 0.0, "a hidden Daglare");
    let ids = s.state().players[AI]
        .hand
        .iter()
        .map(|card| card.id.clone())
        .collect();
    s.state_mut().players[AI].revealed_hand_cards = Some(ids);
    close(read_adds(s.state(), HUMAN, 5), 0.0, "a revealed Daglare");
}

#[test]
fn r9021000_the_greedy_baseline_reads_none() {
    const { assert!(!GREEDY_EVAL.lasting_player_mods_read) };
    let s = cast(THEORY_III, false, json!({}));
    let mut bare = s.state().clone();
    bare.players[AI].mods.clear();
    let score = |state: &GameState| evaluate(state, AI, NextSwing::Enemy, &GREEDY_EVAL);
    close(score(s.state()), score(&bare), "the greedy baseline");
}

/// Without the watch's price Hard plays the Panther here and keeps the Theory.
#[test]
fn r9021000_hard_plays_great_paperclip_theory_iii_on_a_quiet_board() {
    let seed = "r9021000-quiet";
    let s = scene(seed, json!({ "hand": [THEORY_III, RIVAL], "mana": 4 }));
    let id = s.state().players[AI].hand[0].id.clone();
    for cursor in 0..3 {
        let line = decide(s.state(), AI, &mut AiOptions::new(create_rng(seed, cursor)))
            .expect("the AI acts")
            .line;
        assert!(
            line.iter().any(|action| is_play_of(action, &id)),
            "cursor {cursor}: {line:?}"
        );
    }
}
