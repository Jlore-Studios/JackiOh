//! The AI's static reads of a hit's riders through §4.4 step 7 (#5229, R5229000): a hit that leaves the
//! hero life adds the Burn its source states (S+ #114 Reign's "Damage also Burns 4", S+ #151 Volcanic
//! Rounds' "Damage dealt also Burns", R3540002, R4783001). Since #7203 that Burn ticks, piercing, at the end
//! of the hero's own turn (R7203000), so the Taunt walk adds none of it to the face threat (R7203005). Each
//! board is also played through the engine.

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

/// The AI's Reign, a 12/8 Windfury (Ranged, Cleave, Armor 5 since #5382), against the enemy as given:
/// the scenario and the Reign's id.
fn reign_into(seed: &str, enemy: Value) -> (Scenario, String) {
    let s = board(seed, json!({ "field": [REIGN] }), enemy);
    let reign = s.unit(AI, 1).expect("the Reign stands in lane 1").id;
    (s, reign)
}

/// R5229000, R7203005: Reign's two swings at a hero on 30 deal 24 and leave Burn 8, which ticks only at the
/// end of the hero's own turn (R7203000), so `face_threat` reads the 24 the swings deal, riders read or not,
/// and `ready_gap` no lethal. The engine plays it so: the tick, piercing, ends the game a turn later.
#[test]
fn r5229000_r7203005_reign_swinging_twice_at_a_hero_on_30_reads_24() {
    let (mut s, reign) = reign_into("r5229000-reign", json!({ "health": 30 }));
    assert_eq!(face_threat(s.state(), AI), 24);
    assert_eq!(face_threat_with(s.state(), AI, &OFF), 24);
    assert_eq!(face_threat_with(s.state(), AI, &GREEDY_EVAL), 24);
    assert!(ready_gap(s.state(), AI) > 0.0, "{}", ready_gap(s.state(), AI));

    s.attack(reign.as_str(), "hero");
    s.attack(reign.as_str(), "hero");
    s.expect_health(HUMAN, 6);
    assert_eq!(hero_burn_of(s.state(), HUMAN), 8);
    s.end_turn();
    s.expect_health(HUMAN, 6);
    assert!(s.state().result.is_none());
    s.end_turn();
    let result = s.state().result.expect("the Burn's tick ends the game");
    assert_eq!(result.winner, Winner::P1);
}

/// R5229000, R7203005: the tick pierces (R7203000), so a hero's Armor 3 takes none of the Burn 8 the two
/// swings leave: the read is still the 24 they deal, and the tick at the end of the hero's turn takes the
/// last 6. On a hero at 12 the first swing is lethal alone and the read is the same 24. Reign is granted
/// Pierce here (#5382 took its own), so its swings deal 24 through the Armor.
#[test]
fn r5229000_r7203005_the_tick_pierces_armor_and_a_lethal_hit_leaves_no_burn() {
    let (mut s, reign) = reign_into("r5229000-armor", json!({ "health": 30, "armor": 3 }));
    s.card_mut(reign.as_str()).granted_keywords.push(Keyword::Pierce);
    assert_eq!(face_threat(s.state(), AI), 24);
    assert_eq!(face_threat_with(s.state(), AI, &OFF), 24);
    s.attack(reign.as_str(), "hero");
    s.attack(reign.as_str(), "hero");
    s.expect_health(HUMAN, 6);
    s.end_turn().end_turn();
    let result = s.state().result.expect("the piercing tick ends the game");
    assert_eq!(result.winner, Winner::P1);

    let (s, _) = reign_into("r5229000-lethal", json!({ "health": 12 }));
    assert_eq!(face_threat(s.state(), AI), 24);
}

/// R5229000, R4783001, R7203005: a 6/2 Volcanic Rounds' hit on a hero Burns the 6 it dealt, ticking at the
/// end of the hero's turn, so its threat reads the 6; the engine leaves the hero at 30 less 6, then less 12.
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
