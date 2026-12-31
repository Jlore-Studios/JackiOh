//! The AI's static reads of a hit's riders through §4.4 step 7 (#5229, R5229000): a hit that leaves the
//! hero life adds as much Burn as it dealt (S+ #114 Reign's and S+ #151 Volcanic Rounds' "Damage Burns.",
//! R4783001, R9131007), which ticks at the end of the hero's own turn
//! (R7203000), so the face threat adds none of it (R7203005). Each board is also played through the engine.

use jackioh_ai::*;
use jackioh_engine::hero_burn_of;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, register_cards};

const REIGN: &str = "stinkyscapeplus-114";
const VOLCANIC: &str = "stinkyscapeplus-151";
const VANILLA: &str = "core-008";

/// AI_EVAL with the damage riders read off: a hit adds no counter (as before #5229).
const OFF: EvalWeights = EvalWeights {
    damage_rider_read: false,
    ..AI_EVAL
};

/// p1 (the AI, main phase) and p2 as given, each with plain cards to draw and no turn that ends by
/// itself.
fn board(seed: &str, p1: Value, p2: Value) -> Scenario {
    register_cards();
    let mut p1 = p1;
    let mut p2 = p2;
    for side in [&mut p1, &mut p2] {
        side["library"] = json!([VANILLA; 6].to_vec());
    }
    let mut s = scenario(json!({ "seed": seed, "p1": p1, "p2": p2 }));
    for player in [AI, HUMAN] {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s
}

/// The AI's Reign, a 10/6 Windfury (Ranged, Cleave, Armor 4 since #10343), against the enemy as given:
/// the scenario and the Reign's id.
fn reign_into(seed: &str, enemy: Value) -> (Scenario, String) {
    let s = board(seed, json!({ "field": [REIGN] }), enemy);
    let reign = s.unit(AI, 1).expect("the Reign stands in lane 1").id;
    (s, reign)
}

/// R5229000, R7203005: Reign's two swings at a hero on 30 deal 20 and leave Burn 20: `face_threat` reads 20,
/// `ready_gap` no lethal. The engine's tick ends the game a turn later.
#[test]
fn r5229000_r7203005_reign_swinging_twice_at_a_hero_on_30_reads_20() {
    let (mut s, reign) = reign_into("r5229000-reign", json!({ "health": 30 }));
    assert_eq!(face_threat(s.state(), AI), 20);
    assert_eq!(face_threat_with(s.state(), AI, &OFF), 20);
    assert_eq!(face_threat_with(s.state(), AI, &GREEDY_EVAL), 20);
    assert!(ready_gap(s.state(), AI) > 0.0, "{}", ready_gap(s.state(), AI));

    s.attack(reign.as_str(), "hero");
    s.attack(reign.as_str(), "hero");
    s.expect_health(HUMAN, 10);
    assert_eq!(hero_burn_of(s.state(), HUMAN), 20);
    s.end_turn();
    s.expect_health(HUMAN, 10);
    assert!(s.state().result.is_none());
    s.end_turn();
    let result = s.state().result.expect("the Burn's tick ends the game");
    assert_eq!(result.winner, Winner::P1);
}

/// R5229000, R7203005: the tick pierces a hero's Armor 3 (R7203000); the read is the 20 the swings deal,
/// on a hero at 12 too. Reign is granted Pierce here (#5382 took its own).
#[test]
fn r5229000_r7203005_the_tick_pierces_armor_and_a_lethal_hit_leaves_no_burn() {
    let (mut s, reign) = reign_into("r5229000-armor", json!({ "health": 30, "armor": 3 }));
    s.card_mut(reign.as_str()).granted_keywords.push(Keyword::Pierce);
    assert_eq!(face_threat(s.state(), AI), 20);
    assert_eq!(face_threat_with(s.state(), AI, &OFF), 20);
    s.attack(reign.as_str(), "hero");
    s.attack(reign.as_str(), "hero");
    s.expect_health(HUMAN, 10);
    s.end_turn().end_turn();
    let result = s.state().result.expect("the piercing tick ends the game");
    assert_eq!(result.winner, Winner::P1);

    let (s, _) = reign_into("r5229000-lethal", json!({ "health": 12 }));
    assert_eq!(face_threat(s.state(), AI), 20);
}

/// R5229000, R4783001, R7203005: a 6/2 Volcanic Rounds' hit Burns the 6 it dealt; its threat reads 6.
#[test]
fn r5229000_r7203005_a_damage_dealt_also_burns_hit_counts_what_it_dealt() {
    let mut s = board(
        "r5229000-volcanic",
        json!({ "field": [{ "def": VOLCANIC, "statsOverride": { "attack": 6, "health": 2 } }] }),
        json!({ "health": 30 }),
    );
    let rounds = s.unit(AI, 1).expect("the Rounds stands in lane 1").id;
    assert_eq!(face_threat(s.state(), AI), 6);
    assert_eq!(face_threat_with(s.state(), AI, &OFF), 6);
    assert_eq!(face_threat_with(s.state(), AI, &GREEDY_EVAL), 6);
    s.attack(rounds.as_str(), "hero");
    s.expect_health(HUMAN, 24);
    s.end_turn();
    s.expect_health(HUMAN, 24);
    s.end_turn();
    s.expect_health(HUMAN, 18);
}
