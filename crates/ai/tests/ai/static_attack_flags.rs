//! Scorch's swings and Toxopid's Ignores Taunt in the AI's threat (#3909). A unit that can only attack the
//! Unit across from it (S+ #37 Scorch, `attacksOnlyAcross`) may attack no hero (R3550001,
//! `attack_restriction`), so `face_threat` counts none of its swings (one a turn since #3951) and
//! `wall_switches` offers no wall against them. An attacker that Ignores Taunt (S+ #121 Toxopid) skips §4.2
//! step 3 (R3560007), so no Taunt binds it, Defense Position's included. No card prints it since #4783
//! (R4783021), so Toxopid's tests run under the script kept for those replays (R767000). A Unit given Ignores
//! Taunt (R5865963: VG #23 Bonesaw, #80.3 Mechanic Break) is bound by none either, and a Taunt an Ivory Tower
//! carries binds no attacker (R446) (#9241). Stand-ins: Mr. Vanilla 4/4, Core #25 7/7 Armor 7, Midrange Menace
//! 9/9 Taunt.

use jackioh_ai::*;
use jackioh_engine::testkit::*;
use jackioh_engine::zones::is_carried;
use jackioh_engine::{AttackTarget, IGNORES_TAUNT_KEY, can_attack, find_instance_mut, unit_has};

use super::support::{AI, HUMAN, act, close, register_cards, unit};

const SCORCH: &str = "stinkyscapeplus-037";
const TOXOPID: &str = "stinkyscapeplus-121";
const VANILLA: &str = "core-008";
const BIG: &str = "core-025";
const MENACE: &str = "core-019";
const TOWER: &str = "classicplus-033"; // Ivory Tower: carries the Unit played onto it while its play resolves
const ASSISTANT: &str = "classicplus-t-ai-01"; // Helpful Assistant: Taunt, Cry: Discover a card from your deck

/// AI_EVAL with the two flags read off (as before #3909), the Taunt walk's old order (R3937000) and the
/// damage riders unread (R5229000).
const OFF: EvalWeights = EvalWeights {
    static_attack_flags_read: false,
    best_attack_order_past_taunts: false,
    damage_rider_read: false,
    ..AI_EVAL
};

fn duel(ai: Value, enemy: Value) -> GameState {
    register_cards();
    scenario(json!({ "seed": "ai-static-flags", "p1": ai, "p2": enemy }))
        .state()
        .clone()
}

fn ignoring_taunt<T>(run: impl FnOnce() -> T) -> T {
    register_cards();
    let kept: &'static jackioh_engine::ShippedCatalog =
        Box::leak(Box::new(jackioh_engine::ShippedCatalog::new(
            "kept",
            jackioh_cards::CATALOG.clone(),
            jackioh_engine::prelude::IndexMap::from([(
                TOXOPID.to_string(),
                jackioh_cards::scripts::stinkyscape_plus::c121_toxopid::script_v0_6_13h(),
            )]),
        )));
    jackioh_engine::with_shipped(Some(kept), run)
}

fn wall(state: &GameState) -> ActionBody {
    ActionBody::SwitchPosition {
        instance_id: unit(state, AI, BIG).id.clone(),
    }
}

fn walls(state: &GameState) -> Vec<ActionBody> {
    wall_switches(state, AI, &candidate_actions(state, AI, Prices::NONE))
}

/// A lone Scorch, with nothing across from it, reaches no hero on either side: its swing of 1 (Radiant 2)
/// counts none, where the old reading and the greedy yardstick count it.
#[test]
fn scorch_swings_at_no_hero_so_it_adds_no_face_threat() {
    for (radiant, before) in [(false, 1), (true, 2)] {
        let scorch = json!({ "field": [{ "def": SCORCH, "lane": 3, "radiant": radiant }] });

        let s = duel(json!({}), scorch.clone());
        assert_eq!(face_threat(&s, HUMAN), 0, "radiant {radiant}");
        assert_eq!(face_threat_with(&s, HUMAN, &OFF), before, "radiant {radiant}");
        assert_eq!(
            face_threat_with(&s, HUMAN, &GREEDY_EVAL),
            before,
            "radiant {radiant}"
        );

        let s = duel(scorch, json!({}));
        assert_eq!(face_threat(&s, AI), 0, "radiant {radiant}");
        assert_eq!(face_threat_with(&s, AI, &OFF), before, "radiant {radiant}");
    }
}

#[test]
fn scorch_costs_the_rest_of_the_board_nothing() {
    let s = duel(
        json!({}),
        json!({ "field": [{ "def": SCORCH, "lane": 3 }, { "def": VANILLA, "lane": 1 }] }),
    );
    assert_eq!(face_threat(&s, HUMAN), 4);
    assert_eq!(face_threat_with(&s, HUMAN, &OFF), 5);
    assert_eq!(face_threat_with(&s, HUMAN, &GREEDY_EVAL), 5);
}

/// At 1 life a lone Scorch read as a face hit looked lethal and the 7/7's Taunt would have walled it; read as
/// the engine applies it, nothing threatens and no wall is called for.
#[test]
fn a_lone_scorch_calls_for_no_wall() {
    let s = duel(
        json!({ "health": 1, "field": [{ "def": BIG, "lane": 3 }] }),
        json!({ "field": [{ "def": SCORCH, "lane": 3 }] }),
    );
    assert_eq!(face_threat(&s, HUMAN), 0);
    assert_eq!(face_threat_with(&s, HUMAN, &OFF), 1);
    assert!(walls(&s).is_empty(), "{:?}", walls(&s));
    assert_eq!(face_threat_with(&act(&s, AI, wall(&s)), HUMAN, &OFF), 0);

    let c = duel(
        json!({ "health": 4, "field": [{ "def": BIG, "lane": 1 }] }),
        json!({ "field": [{ "def": VANILLA, "lane": 1 }, { "def": SCORCH, "lane": 3 }] }),
    );
    assert_eq!(face_threat(&c, HUMAN), 4);
    assert_eq!(walls(&c), vec![wall(&c)]);
}

#[test]
fn toxopid_walks_past_a_defense_position_unit() {
    ignoring_taunt(|| {
        for (radiant, attack) in [(false, 10), (true, 20)] {
            let s = duel(
                json!({ "field": [{ "def": VANILLA, "lane": 3, "position": "DEF" }] }),
                json!({ "field": [{ "def": TOXOPID, "lane": 3, "radiant": radiant }] }),
            );
            assert_eq!(face_threat(&s, HUMAN), attack, "radiant {radiant}");
            assert_eq!(face_threat_with(&s, HUMAN, &OFF), 0, "radiant {radiant}");
            assert_eq!(face_threat_with(&s, HUMAN, &GREEDY_EVAL), 0, "radiant {radiant}");
        }

        let s = duel(
            json!({ "field": [{ "def": MENACE, "lane": 1 }] }),
            json!({ "field": [{ "def": TOXOPID, "lane": 3 }] }),
        );
        assert_eq!(face_threat(&s, HUMAN), 10);
        assert_eq!(face_threat_with(&s, HUMAN, &OFF), 0);
    });
}

/// Only the Taunt-ignorer walks past: the Taunt still binds every other attacker.
#[test]
fn a_taunt_still_walls_every_other_attacker() {
    ignoring_taunt(|| {
        let s = duel(
            json!({ "field": [{ "def": MENACE, "lane": 1 }] }),
            json!({ "field": [{ "def": TOXOPID, "lane": 3 }, { "def": VANILLA, "lane": 1 }] }),
        );
        assert_eq!(face_threat(&s, HUMAN), 10);
        assert_eq!(face_threat_with(&s, HUMAN, &OFF), 0);

        let s = duel(
            json!({ "field": [{ "def": MENACE, "lane": 1 }] }),
            json!({ "field": [{ "def": VANILLA, "lane": 1 }] }),
        );
        assert_eq!(face_threat(&s, HUMAN), 0);
        assert_eq!(face_threat_with(&s, HUMAN, &OFF), 0);
    });
}

/// At 10 life against a Toxopid, the 7/7's switch to Defense Position walls nothing, so it is not offered.
#[test]
fn a_toxopid_makes_a_defense_switch_pointless() {
    ignoring_taunt(|| {
        let s = duel(
            json!({ "health": 10, "field": [{ "def": BIG, "lane": 1 }] }),
            json!({ "field": [{ "def": TOXOPID, "lane": 3 }] }),
        );
        assert_eq!(face_threat(&s, HUMAN), 10);
        assert!(walls(&s).is_empty(), "{:?}", walls(&s));

        let walled = act(&s, AI, wall(&s));
        assert_eq!(face_threat(&walled, HUMAN), 10);
        assert_eq!(face_threat_with(&walled, HUMAN, &OFF), 0);
    });
}

/// The evaluation drops the lethal threat an enemy Scorch would pose the AI, and the pressure its own would
/// put.
#[test]
fn the_evaluation_drops_the_lethal_threat_and_pressure_these_flags_wall_off() {
    let s = duel(
        json!({ "health": 1 }),
        json!({ "field": [{ "def": SCORCH, "lane": 3 }] }),
    );
    close(
        evaluate(&s, AI, NextSwing::Enemy, &AI_EVAL) - evaluate(&s, AI, NextSwing::Enemy, &OFF),
        AI_EVAL.lethal_threat,
    );

    let s = duel(
        json!({ "field": [{ "def": SCORCH, "lane": 3 }] }),
        json!({ "health": 1 }),
    );
    close(
        evaluate(&s, AI, NextSwing::Enemy, &OFF) - evaluate(&s, AI, NextSwing::Enemy, &AI_EVAL),
        AI_EVAL.lethal_pressure,
    );
}

/// The lethal solver's gap reads Ignores Taunt too: the AI's Toxopid lands 10 past the Menace, leaving 5 of
/// 15.
#[test]
fn the_lethal_gap_reads_ignores_taunt_too() {
    ignoring_taunt(|| {
        let s = duel(
            json!({ "field": [{ "def": TOXOPID, "lane": 3 }] }),
            json!({ "health": 15, "field": [{ "def": MENACE, "lane": 1 }] }),
        );
        let toxopid = unit(&s, AI, TOXOPID);
        let attacks = [(toxopid, 10, true)];
        assert_eq!(damage_past_taunts_with(&s, HUMAN, &attacks, &AI_EVAL), 10);
        assert_eq!(damage_past_taunts_with(&s, HUMAN, &attacks, &OFF), 0);
        assert_eq!(damage_past_taunts(&s, HUMAN, &attacks), 10);
        close(ready_gap(&s, AI), 5.0);
    });
}

fn sized(def: &str, lane: i32, attack: i32, health: i32) -> Value {
    json!({ "def": def, "lane": lane, "statsOverride": { "attack": attack, "health": health } })
}

/// `seat`'s Vanilla with `IGNORES_TAUNT_KEY` set to `value` in its memory.
fn marked(mut state: GameState, seat: PlayerId, value: bool) -> GameState {
    let id = unit(&state, seat, VANILLA).id.clone();
    find_instance_mut(&mut state, &id)
        .expect("the Vanilla")
        .memory
        .insert(IGNORES_TAUNT_KEY.to_string(), json!(value));
    state
}

/// A 9-attack Unit given Ignores Taunt hits the 8-life hero past its 1/10 Taunt, as the engine lets it, so
/// the AI's own lethal reads.
#[test]
fn r5865963_a_unit_given_ignores_taunt_hits_past_the_taunt() {
    let s = marked(
        duel(
            json!({ "field": [sized(VANILLA, 3, 9, 9)] }),
            json!({ "health": 8, "field": [sized(MENACE, 1, 1, 10)] }),
        ),
        AI,
        true,
    );
    let attacker = unit(&s, AI, VANILLA);
    assert!(can_attack(&s, attacker, &AttackTarget::Hero { player: HUMAN }));

    let attacks = [(attacker, 9, true)];
    assert_eq!(damage_past_taunts_with(&s, HUMAN, &attacks, &AI_EVAL), 9);
    assert_eq!(damage_past_taunts_with(&s, HUMAN, &attacks, &OFF), 0);
    assert_eq!(damage_past_taunts_with(&s, HUMAN, &attacks, &GREEDY_EVAL), 0);
    let gap = ready_gap(&s, AI);
    assert!(gap <= 0.0, "{gap}");
}

#[test]
fn r5865963_an_enemy_given_ignores_taunt_threatens_the_face_past_a_taunt() {
    let s = marked(
        duel(
            json!({ "health": 8, "field": [sized(MENACE, 1, 1, 10)] }),
            json!({ "field": [sized(VANILLA, 3, 9, 9)] }),
        ),
        HUMAN,
        true,
    );
    assert_eq!(face_threat(&s, HUMAN), 9);
    assert_eq!(face_threat_with(&s, HUMAN, &OFF), 0);
    assert_eq!(face_threat_with(&s, HUMAN, &GREEDY_EVAL), 0);
}

/// The Taunt still binds the unmarked 7/7 beside it, and the Vanilla itself when the mark is absent or false.
#[test]
fn r5865963_only_the_marked_unit_walks_past() {
    let s = duel(
        json!({ "field": [sized(MENACE, 1, 1, 10)] }),
        json!({ "field": [{ "def": VANILLA, "lane": 3 }, { "def": BIG, "lane": 4 }] }),
    );
    assert_eq!(face_threat(&s, HUMAN), 0);
    assert_eq!(face_threat(&marked(s.clone(), HUMAN, false), HUMAN), 0);

    let given = marked(s, HUMAN, true);
    assert_eq!(face_threat(&given, HUMAN), 4);
    assert_eq!(face_threat_with(&given, HUMAN, &OFF), 0);
}

/// While its Cry's Discover is open, the Helpful Assistant stands on the Ivory Tower: its Taunt binds nobody,
/// and one in a unit zone still does (in Defense Position: in Attack Position the Tower's Flying would lift it
/// out of the Vanilla's reach).
#[test]
fn r446_a_carried_taunt_binds_no_attacker_in_the_walk() {
    register_cards();
    for (field, dealt) in [
        (json!([]), 5),
        (json!([{ "def": MENACE, "lane": 1, "position": "DEF" }]), 0),
    ] {
        let mut game = scenario(json!({
            "seed": "ai-carried-taunt",
            "p1": {
                "health": 6,
                "hand": [ASSISTANT],
                "field": field,
                "backrow": [{ "def": TOWER, "lane": 2 }],
                "library": [MENACE, BIG, SCORCH],
                "mana": 8,
            },
            "p2": { "field": [sized(VANILLA, 3, 5, 5)] },
        }));
        game.play(ASSISTANT, json!({ "zone": 2, "row": "backrow" }));
        let s = game.state();
        assert!(s.pending.is_some(), "the Discover is open");
        let rider = game.card(ASSISTANT);
        assert!(is_carried(s, rider));
        assert!(unit_has(s, rider, KeywordKind::Taunt));

        let attacker = unit(s, HUMAN, VANILLA);
        assert_eq!(
            can_attack(s, attacker, &AttackTarget::Hero { player: AI }),
            dealt > 0
        );
        let attacks = [(attacker, 5, true)];
        assert_eq!(damage_past_taunts_with(s, AI, &attacks, &AI_EVAL), dealt);
        assert_eq!(damage_past_taunts_with(s, AI, &attacks, &OFF), 0);
        assert_eq!(damage_past_taunts_with(s, AI, &attacks, &GREEDY_EVAL), 0);
    }
}

/// With neither card on the field, the flag changes no number, on either side.
#[test]
fn without_these_cards_the_threat_is_unchanged() {
    for (ai, enemy) in [
        (
            json!({ "field": [{ "def": BIG, "lane": 3 }] }),
            json!({ "field": [{ "def": VANILLA, "lane": 2 }, { "def": VANILLA, "lane": 3 }] }),
        ),
        (
            json!({ "field": [{ "def": BIG, "lane": 1, "position": "DEF" }] }),
            json!({ "field": [{ "def": VANILLA, "lane": 1 }] }),
        ),
        (
            json!({ "field": [{ "def": MENACE, "lane": 1 }] }),
            json!({ "field": [{ "def": BIG, "lane": 5 }, { "def": VANILLA, "lane": 4 }] }),
        ),
    ] {
        let s = duel(ai.clone(), enemy.clone());
        for seat in [AI, HUMAN] {
            assert_eq!(
                face_threat(&s, seat),
                face_threat_with(&s, seat, &OFF),
                "{seat:?}: {ai} vs {enemy}"
            );
        }
    }
}

/// The greedy yardstick stays frozen: GREEDY_EVAL leaves the flag off.
#[test]
fn greedy_eval_keeps_the_old_reading() {
    const { assert!(AI_EVAL.static_attack_flags_read) };
    const { assert!(!GREEDY_EVAL.static_attack_flags_read) };
}
