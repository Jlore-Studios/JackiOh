//! Vainglorious wave 2's Humans and Catalysts of #66 to #84 (#7986, `training/history/sweep-2026-12-19.md`):
//! VG #68 Angry Alex, banned for R7985001's panic (R7986000), #80 Yile (R7986001), #73 Baptiste (R7986002) and
//! #79 Arch Astrologist (R7986003), each played by its text with no reading of its own. A tier is the seat's
//! handicap (§9.9), so "Easy" and "Hard" name the sweep's flag; the search is the same.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, ai_options, is_legal, register_cards, scenario};

const ANGRY_ALEX: &str = "vainglorious-068";
const BAPTISTE: &str = "vainglorious-073";
const ARCH_ASTROLOGIST: &str = "vainglorious-079";
const YILE: &str = "vainglorious-080";
/// VG #80.3 Mechanic Break mk1: its effect is printed under `effect` as Yile's Cry makes it (R5865304).
const MECHANIC_BREAK: &str = "vainglorious-080-3";
/// VG #103 Crystal Hoarder, whose aura counts its controller's Spell Damage, a face-down card's among them.
const CRYSTAL_HOARDER: &str = "vainglorious-103";
/// Core #41 Sheepish, a Trap: set face-down in the enemy's backrow.
const SHEEPISH: &str = "core-041";
/// Core #8 Mr. Vanilla.
const VANILLA: &str = "core-008";

fn library() -> Value {
    json!([VANILLA, VANILLA, VANILLA, VANILLA, VANILLA, VANILLA])
}

fn board(seed: &str, p1: Value, p2: Value) -> GameState {
    register_cards();
    let (mut p1, mut p2) = (p1, p2);
    p1["library"] = library();
    p2["library"] = library();
    scenario(json!({ "seed": seed, "p1": p1, "p2": p2 }))
        .state()
        .clone()
}

fn decide_at(state: &GameState, seed: &str) -> Decision {
    decide(state, AI, &mut AiOptions::new(create_rng(seed, 0))).expect("the AI acts")
}

fn id_in_hand(state: &GameState, def_id: &str) -> String {
    state.players[AI]
        .hand
        .iter()
        .find(|card| card.def_id == def_id)
        .map(|card| card.id.clone())
        .expect("the card is in the AI's hand")
}

fn unit_id(state: &GameState, player: PlayerId, def_id: &str) -> String {
    state.players[player]
        .units
        .iter()
        .flatten()
        .flat_map(|pile| pile.iter())
        .find(|card| card.def_id == def_id)
        .map(|card| card.id.clone())
        .expect("the unit stands")
}

/// Whether `decision` plays hand card `id` first.
fn plays(decision: &Decision, id: &str) -> bool {
    matches!(&decision.action, ActionBody::Play { instance_id, .. } if instance_id == id)
}

/// R7986000, R7985001: the record banned VG #68 for `ai:hidden` search panics; facing a Crystal Hoarder beside
/// a face-down Trap, Easy plays it with no panic.
#[test]
fn r7986000_easy_plays_angry_alex_facing_a_hoarder_and_a_hidden_card_with_no_panic() {
    let seed = "ai-vg-angry-alex-hidden";
    let state = board(
        seed,
        json!({ "hand": [ANGRY_ALEX], "mana": 1 }),
        json!({ "hand": [VANILLA], "field": [{ "def": CRYSTAL_HOARDER, "lane": 3 }], "backrow": [SHEEPISH] }),
    );
    let alex = id_in_hand(&state, ANGRY_ALEX);
    let decision = decide_at(&state, seed);
    assert_eq!(decision.first_sim_panic, None);
    assert_eq!(decision.stats.sim_panics, 0);
    assert!(is_legal(&state, AI, &decision.action));
    assert!(plays(&decision, &alex), "{:?}", decision.action);
}

/// R7986002: with a Unit its potion finishes, Hard plays Baptiste from its hand.
#[test]
fn r7986002_hard_plays_baptiste_from_its_hand() {
    let seed = "ai-vg-baptiste-hand";
    let state = board(
        seed,
        json!({ "hand": [BAPTISTE], "mana": 3 }),
        json!({ "hand": [VANILLA], "field": [{ "def": "stand-in (2) 2/4", "lane": 3 }] }),
    );
    let baptiste = id_in_hand(&state, BAPTISTE);
    let decision = decide_at(&state, seed);
    assert!(is_legal(&state, AI, &decision.action));
    assert!(plays(&decision, &baptiste), "{:?}", decision.action);
}

/// R7986002: Baptiste standing, Hard spends its Activate on the enemy Unit its potion, raised by its Spell
/// Damage, finishes.
#[test]
fn r7986002_hard_activates_baptiste_at_the_unit_its_potion_finishes() {
    let seed = "ai-vg-baptiste-activate";
    let state = board(
        seed,
        json!({ "field": [{ "def": BAPTISTE, "lane": 1 }], "mana": 0 }),
        json!({ "hand": [VANILLA], "field": [{ "def": "stand-in (4) 5/4", "lane": 3 }] }),
    );
    let baptiste = unit_id(&state, AI, BAPTISTE);
    let threat = unit_id(&state, HUMAN, "stand-in (4) 5/4");
    let turn = play_ai_turn(&state, AI, &mut AiOptions::new(create_rng(seed, 0)));
    let aimed = turn.actions.iter().find_map(|action| match &action.body {
        ActionBody::Activate {
            instance_id, targets, ..
        } if *instance_id == baptiste => Some(targets.clone()),
        _ => None,
    });
    assert_eq!(
        aimed,
        Some(Some(vec![Selection::Instance { instance_id: threat }])),
        "{:?}",
        turn.actions
    );
}

/// R7986003: the record's pass 1 never saw Easy play the Radiant VG #79; on an open board, it plays it.
#[test]
fn r7986003_easy_plays_a_radiant_arch_astrologist_on_an_open_board() {
    let seed = "ai-vg-arch-astrologist";
    let state = board(
        seed,
        json!({ "hand": [{ "def": ARCH_ASTROLOGIST, "radiant": true }, "stand-in (1) 2/2"], "mana": 1 }),
        json!({ "hand": [VANILLA] }),
    );
    let astrologist = id_in_hand(&state, ARCH_ASTROLOGIST);
    let decision = decide_at(&state, seed);
    assert!(is_legal(&state, AI, &decision.action));
    assert!(plays(&decision, &astrologist), "{:?}", decision.action);
}

/// R7986001: at the sweep's budget, Hard plays Yile on an open board within the budget's nodes.
#[test]
fn r7986001_hard_plays_yile_within_the_sweeps_budget() {
    let seed = "ai-vg-yile";
    let state = board(
        seed,
        json!({ "hand": [YILE, VANILLA], "mana": 2 }),
        json!({ "hand": [VANILLA] }),
    );
    let yile = id_in_hand(&state, YILE);
    let decision = decide(&state, AI, &mut ai_options(seed, AI_GATE_BUDGET)).expect("the AI acts");
    assert!(
        decision.stats.nodes <= AI_GATE_BUDGET.nodes,
        "{:?}",
        decision.stats
    );
    assert_eq!(decision.stats.sim_panics, 0);
    assert!(plays(&decision, &yile), "{:?}", decision.action);
}

/// R7986001: with the Mechanic Break mk1 Yile adds in hand, stamped with each of its four effects, Hard's
/// decision at the sweep's budget scores its finalists on every world and catches no panic.
#[test]
fn r7986001_hard_decides_with_each_stamped_mechanic_break_within_the_sweeps_budget() {
    for effect in 0..4 {
        let seed = format!("ai-vg-mechanic-break-{effect}");
        let mut state = board(
            &seed,
            json!({ "hand": [MECHANIC_BREAK, VANILLA], "field": [{ "def": VANILLA, "lane": 1 }], "mana": 1 }),
            json!({ "hand": [VANILLA], "field": [{ "def": "stand-in (2) 2/3 Taunt", "lane": 3 }] }),
        );
        let card = state.players[AI]
            .hand
            .iter_mut()
            .find(|card| card.def_id == MECHANIC_BREAK)
            .expect("the Break is in hand");
        card.stamped = Some([("effect".to_string(), effect)].into_iter().collect());
        let decision = decide(&state, AI, &mut ai_options(&seed, AI_GATE_BUDGET)).expect("the AI acts");
        assert!(is_legal(&state, AI, &decision.action), "effect {effect}");
        assert_eq!(decision.stats.sim_panics, 0, "effect {effect}");
        assert!(
            decision.stats.nodes <= AI_GATE_BUDGET.nodes,
            "effect {effect}: {:?}",
            decision.stats
        );
        assert!(!decision.fell_short(), "effect {effect}: {:?}", decision.stats);
    }
}
