//! A unit the first tick of its own Burn and Toxic destroys before it can attack (R4065000): a Burn on
//! the side on turn (R7203005), a Toxic at its controller's turn start (R3540001). So `face_threat` counts
//! none of its attacks, and
//! neither `wall_switches` nor `stands_down` offers a switch on its account; each board is then stepped
//! through the engine, which destroys exactly the units the read leaves out. The cards: Mr. Vanilla, a 4/4;
//! Core #30 Archivist set to a 3/3; Core #25, a 4-mana 7/7 with Armor 7; Classic+ #6 Wrong-House Attacker
//! (Radiant: a 2/2 with Rush, Lifesteal, Poisonous and Reborn). The last two tests price the Burn or Toxic
//! still to come (R3822000).

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, close, in_graveyard, on_field, register_cards};

const VANILLA: &str = "core-008";
const ARCHIVIST: &str = "core-030";
const BIG: &str = "core-025";
const ATTACKER: &str = "classicplus-006";
/// S+ #42 Force Projector, a Field Spell: the first 5 damage its side would take each turn is nullified.
const PROJECTOR: &str = "stinkyscapeplus-042";

const LIBRARY: &[&str] = &["core-008", "core-011", "core-008", "core-011"];

const OFF: EvalWeights = EvalWeights {
    affliction_kills_before_swing: false,
    ..AI_EVAL
};

const FULL: EvalWeights = EvalWeights {
    unit_affliction: 1.0,
    ..AI_EVAL
};

const UNPRICED: EvalWeights = EvalWeights {
    unit_affliction: 0.0,
    ..AI_EVAL
};

fn side(health: i32, field: Value) -> Value {
    json!({ "health": health, "field": field, "library": LIBRARY })
}

/// A scenario from `options`, on turn 9, the AI on turn unless `options` says otherwise.
fn at(mut options: Value) -> Scenario {
    register_cards();
    options["seed"] = json!("ai-affliction-threat");
    scenario(options)
}

fn game(p1: Value, p2: Value) -> Scenario {
    at(json!({ "p1": p1, "p2": p2 }))
}

fn walled() -> Value {
    side(7, json!([{ "def": BIG, "lane": 3 }]))
}

fn burning(counters: Value) -> Value {
    side(
        30,
        json!([
            { "def": VANILLA, "lane": 2, "counters": counters },
            { "def": ARCHIVIST, "lane": 4, "statsOverride": { "attack": 3, "health": 3 } },
        ]),
    )
}

/// The AI at 7 life with the 7/7 in lane 3, against the 4/4 carrying `counters` and the 3/3: a lethal threat
/// of 7, which the 7/7's Taunt in Defense Position walls, while the 4/4 still swings.
fn lethal(counters: Value) -> Scenario {
    game(walled(), burning(counters))
}

fn theirs(s: &Scenario, lane: i32) -> CardInstance {
    s.unit_at(HUMAN, lane)
}

fn wall(state: &GameState) -> ActionBody {
    let big = active_units_of(state, AI)
        .into_iter()
        .find(|card| card.def_id == BIG)
        .expect("the 7/7");
    ActionBody::SwitchPosition {
        instance_id: big.id.clone(),
    }
}

fn walls(state: &GameState) -> Vec<ActionBody> {
    wall_switches(state, AI, &candidate_actions(state, AI, Prices::NONE))
}

fn lone(entry: Value) -> Scenario {
    game(side(30, json!([])), side(30, json!([entry])))
}

fn worth(s: &Scenario, w: &EvalWeights) -> f64 {
    unit_worth(s.state(), &theirs(s, 3), w, Prices::NONE)
}

fn score(s: &Scenario, w: &EvalWeights) -> f64 {
    evaluate(s.state(), AI, NextSwing::Enemy, w)
}

/// Toxic 3 leaves the 4/4 at 1 health, so it still swings and the 7/7 walls; Toxic 5 destroys it at the
/// start of the human's turn 10 (R3540001), so only the 3/3's 3 can come and there is no lethal to wall.
#[test]
fn r4065000_a_unit_its_own_toxic_destroys_first_adds_nothing_to_the_face_threat() {
    let mut s = lethal(json!({ "toxic": 3 }));
    assert_eq!(face_threat(s.state(), HUMAN), 7);
    assert_eq!(walls(s.state()), vec![wall(s.state())]);
    s.end_turn();
    assert_eq!(s.stats(theirs(&s, 2)).health, 1);

    let mut s = lethal(json!({ "toxic": 5 }));
    assert_eq!(face_threat(s.state(), HUMAN), 3);
    assert_eq!(face_threat_with(s.state(), HUMAN, &OFF), 7);
    assert!(walls(s.state()).is_empty(), "{:?}", walls(s.state()));
    close(
        evaluate(s.state(), AI, NextSwing::Enemy, &AI_EVAL) - evaluate(s.state(), AI, NextSwing::Enemy, &OFF),
        AI_EVAL.lethal_threat - 3.0 * AI_EVAL.threat_per_damage,
    );
    s.end_turn();
    assert!(in_graveyard(s.state(), HUMAN, VANILLA));
    s.attack(ARCHIVIST, "hero").expect_health(AI, 4);
}

/// R7203005, R7203001: the human's 4/4 on Burn 3 swings as a 1/4 before it ticks: 4, no lethal to wall.
#[test]
fn r7203005_a_burn_on_the_enemy_waits_past_its_swing_and_lowers_it() {
    let mut s = lethal(json!({ "burn": 3 }));
    assert_eq!(face_threat(s.state(), HUMAN), 4);
    assert_eq!(face_threat_with(s.state(), HUMAN, &OFF), 4);
    assert!(walls(s.state()).is_empty(), "{:?}", walls(s.state()));
    s.end_turn();
    let burned = theirs(&s, 2);
    assert_eq!((s.stats(&burned).attack, s.stats(&burned).health), (1, 4));
    s.end_turn();
    assert_eq!((s.stats(&burned).attack, s.stats(&burned).health), (4, 1));
}

/// R7203000: Burn 4 pierces a 4/4's Armor 2 as Toxic 4 does.
#[test]
fn r4065000_r7203005_armor_meets_neither_burn_nor_toxic() {
    let mut s = lethal(json!({ "burn": 4 }));
    s.card_mut(theirs(&s, 2))
        .granted_keywords
        .push(Keyword::Armor { n: 2 });
    assert_eq!(face_threat(s.state(), HUMAN), 3);
    s.end_turn();
    assert!(on_field(s.state(), HUMAN, VANILLA));
    s.end_turn();
    assert!(in_graveyard(s.state(), HUMAN, VANILLA));

    let mut s = lethal(json!({ "toxic": 4 }));
    s.card_mut(theirs(&s, 2))
        .granted_keywords
        .push(Keyword::Armor { n: 2 });
    assert_eq!(face_threat(s.state(), HUMAN), 3);
    assert_eq!(face_threat_with(s.state(), HUMAN, &OFF), 7);
    s.end_turn();
    assert!(in_graveyard(s.state(), HUMAN, VANILLA));
}

/// R4064000: the human's refilled Force Projector soaks the Toxic 5, so the 4/4 swings and counts; with the
/// pool read off it is left out.
#[test]
fn r4065000_a_unit_its_damage_pool_keeps_standing_still_counts() {
    const NO_POOL: EvalWeights = EvalWeights {
        pool_and_conversion_read: false,
        ..AI_EVAL
    };
    let mut guarded = burning(json!({ "toxic": 5 }));
    guarded["backrow"] = json!([{ "def": PROJECTOR, "faceUp": true }]);
    let mut s = game(walled(), guarded);
    assert_eq!(face_threat(s.state(), HUMAN), 7);
    assert_eq!(face_threat_with(s.state(), HUMAN, &NO_POOL), 3);
    s.end_turn();
    assert_eq!(s.stats(theirs(&s, 2)).health, 4);
}

/// An unspent Divine Shield takes the Toxic's hit and Indestructible takes none, so the 4/4 still swings.
#[test]
fn r4065000_a_shielded_or_indestructible_unit_still_counts() {
    for keyword in [Keyword::DivineShield, Keyword::Indestructible] {
        let mut s = lethal(json!({ "toxic": 5 }));
        s.card_mut(theirs(&s, 2)).granted_keywords.push(keyword.clone());
        assert_eq!(face_threat(s.state(), HUMAN), 7, "{keyword:?}");
        s.end_turn();
        assert!(on_field(s.state(), HUMAN, VANILLA), "{keyword:?}");
    }
}

/// R7203005: on the side on turn the Burn ticks first: the AI's shielded 9/4 on Burn 5 and Toxic 4 falls to
/// the Toxic; on Burn alone, at this turn's end.
#[test]
fn r7203005_on_the_side_on_turn_the_burn_ticks_first() {
    let own = |counters: Value| {
        game(
            side(
                30,
                json!([{ "def": VANILLA, "lane": 3, "statsOverride": { "attack": 9, "health": 4 }, "counters": counters }]),
            ),
            side(30, json!([])),
        )
    };
    let mut s = own(json!({ "burn": 5, "toxic": 4 }));
    s.card_mut(s.unit_at(AI, 3).id.as_str())
        .granted_keywords
        .push(Keyword::DivineShield);
    assert_eq!(s.stats(s.unit_at(AI, 3).id.as_str()).attack, 4);
    assert_eq!(face_threat(s.state(), AI), 0);
    assert_eq!(face_threat_with(s.state(), AI, &OFF), 4);
    s.end_turn();
    assert!(on_field(s.state(), AI, VANILLA), "the shield took the Burn");
    s.end_turn();
    assert!(in_graveyard(s.state(), AI, VANILLA), "the Toxic destroyed it");

    let mut s = own(json!({ "burn": 5 }));
    assert_eq!(face_threat(s.state(), AI), 0);
    s.end_turn();
    assert!(in_graveyard(s.state(), AI, VANILLA));
}

#[test]
fn r4065000_the_side_on_turn_swings_before_its_tick() {
    // (a) The AI's own 9/4 on Burn 5 against a hero at 4: read at the end of its turn it burns first
    // (R7203005), no lethal pressure; read swinging first it is lethal.
    let mut s = game(
        side(
            30,
            json!([{ "def": VANILLA, "lane": 3, "statsOverride": { "attack": 9, "health": 4 }, "counters": { "burn": 5 } }]),
        ),
        side(4, json!([])),
    );
    assert_eq!(face_threat(s.state(), AI), 0);
    assert_eq!(face_threat_with(s.state(), AI, &OFF), 4);
    close(
        evaluate(s.state(), AI, NextSwing::Seat, &AI_EVAL),
        evaluate(s.state(), AI, NextSwing::Seat, &OFF),
    );
    close(
        evaluate(s.state(), AI, NextSwing::Enemy, &OFF) - evaluate(s.state(), AI, NextSwing::Enemy, &AI_EVAL),
        AI_EVAL.lethal_pressure,
    );
    s.attack(VANILLA, "hero");
    assert!(s.state().result.is_some());

    // (b) The human on turn 10: read swinging first, its 4/4 swings before its Toxic ticks at its next turn
    // start (R3540001).
    let mut s =
        at(json!({ "turn": 10, "active": "p2", "p1": walled(), "p2": burning(json!({ "toxic": 5 })) }));
    assert_eq!(face_threat(s.state(), HUMAN), 3);
    close(
        evaluate(s.state(), AI, NextSwing::Enemy, &AI_EVAL),
        evaluate(s.state(), AI, NextSwing::Enemy, &OFF),
    );
    s.attack(VANILLA, "hero").expect_health(AI, 3);
}

/// R83: the Reborn body of a 4/4 its Toxic destroys at its controller's turn start comes back summoning
/// sick (no Rush or Charge), so it cannot attack that turn.
#[test]
fn r4065000_an_unspent_reborn_its_toxic_spends_does_not_bring_the_swing_back() {
    let mut s = game(
        side(30, json!([])),
        side(
            30,
            json!([{ "def": VANILLA, "lane": 3, "counters": { "toxic": 5 } }]),
        ),
    );
    s.card_mut(theirs(&s, 3)).granted_keywords.push(Keyword::Reborn);
    assert_eq!(face_threat(s.state(), HUMAN), 0);
    assert_eq!(face_threat_with(s.state(), HUMAN, &OFF), 4);
    s.end_turn();
    assert_eq!(s.state().active, HUMAN);
    let body = theirs(&s, 3);
    assert_eq!((body.def_id.as_str(), s.stats(&body).health), (VANILLA, 1));
    assert!(s.attacks_of(&body).is_empty(), "{:?}", s.attacks_of(&body));
}

/// R4154000, R7203005: the human's Reborn 4/4 its Burn destroys on its turn 10 is back unsick for its next
/// turn, and the face threat counts its 4.
#[test]
fn r4154000_r7203005_a_reborn_body_its_burn_brings_back_swings_on_its_controllers_turn() {
    let mut s = at(json!({
        "turn": 10,
        "active": "p2",
        "p1": side(30, json!([])),
        "p2": side(30, json!([{ "def": VANILLA, "lane": 3, "counters": { "burn": 5 } }])),
    }));
    s.card_mut(theirs(&s, 3)).granted_keywords.push(Keyword::Reborn);
    assert_eq!(face_threat(s.state(), HUMAN), 4);
    assert_eq!(face_threat_with(s.state(), HUMAN, &OFF), 0);
    s.end_turn();
    s.end_turn();
    assert_eq!(s.state().active, HUMAN);
    let body = theirs(&s, 3);
    assert_eq!((body.def_id.as_str(), s.stats(&body).health), (VANILLA, 1));
    let hero = format!("hero-{}", AI.as_str());
    assert!(
        s.attacks_of(&body)
            .iter()
            .any(|attack| matches!(attack, ActionBody::Attack { target_id, .. } if *target_id == hero)),
        "{:?}",
        s.attacks_of(&body)
    );
}

/// R83: a Reborn body with Rush may attack a Unit on the turn it comes back, never the hero: a Radiant
/// Wrong-House Attacker its Toxic destroys at its controller's turn start adds nothing to the face threat.
#[test]
fn r4065000_a_reborn_body_with_rush_attacks_only_a_unit() {
    let mut s = game(
        side(30, json!([{ "def": VANILLA, "lane": 3 }])),
        side(
            30,
            json!([{ "def": ATTACKER, "radiant": true, "lane": 2, "counters": { "toxic": 5 } }]),
        ),
    );
    assert_eq!(face_threat(s.state(), HUMAN), 0);
    assert_eq!(face_threat_with(s.state(), HUMAN, &OFF), 2);
    s.end_turn();
    assert_eq!(s.state().active, HUMAN);
    let vanilla = s.unit_at(AI, 3).id;
    let attacks = s.attacks_of(ATTACKER);
    let target = |id: &str| {
        attacks
            .iter()
            .any(|attack| matches!(attack, ActionBody::Attack { target_id, .. } if target_id == id))
    };
    assert!(target(&vanilla), "{attacks:?}");
    assert!(!target(&format!("hero-{}", AI.as_str())), "{attacks:?}");
}

/// The AI's 3/3 against a 4/4 in lane 3: the 4/4 would kill it and survive, so it stands down with Toxic 3 on
/// the 4/4, but not with Toxic 5, which destroys the 4/4 first, nor with Burn 3, a 1/4 through its swing
/// (R7203001).
#[test]
fn r4065000_a_burning_enemy_stands_nothing_down() {
    let duel = |counters: Value| {
        game(
            side(
                30,
                json!([{ "def": ARCHIVIST, "lane": 3, "statsOverride": { "attack": 3, "health": 3 } }]),
            ),
            side(30, json!([{ "def": VANILLA, "lane": 3, "counters": counters }])),
        )
    };
    let stand_down = |s: &Scenario| ActionBody::SwitchPosition {
        instance_id: s.unit_at(AI, 3).id,
    };
    for counters in [json!({}), json!({ "toxic": 3 })] {
        let s = duel(counters.clone());
        assert!(stands_down(s.state(), &stand_down(&s)), "{counters}");
    }
    let s = duel(json!({ "burn": 3 }));
    assert!(!stands_down(s.state(), &stand_down(&s)));
    let mut s = duel(json!({ "toxic": 5 }));
    assert!(!stands_down(s.state(), &stand_down(&s)));
    s.end_turn();
    assert!(in_graveyard(s.state(), HUMAN, VANILLA));
}

/// The greedy yardstick stays frozen: GREEDY_EVAL leaves the flag off and scores the poisoned 4/4 as without
/// the Toxic (its affliction weights are 0). With no Burn or Toxic, AI_EVAL reads as with the flag off.
#[test]
fn r4065000_greedy_eval_and_boards_without_counters_read_as_before() {
    const { assert!(AI_EVAL.affliction_kills_before_swing) };
    const { assert!(!GREEDY_EVAL.affliction_kills_before_swing) };
    let plain = lethal(json!({}));
    let burned = lethal(json!({ "toxic": 5 }));
    assert_eq!(face_threat_with(burned.state(), HUMAN, &GREEDY_EVAL), 7);
    close(
        evaluate(plain.state(), AI, NextSwing::Enemy, &GREEDY_EVAL),
        evaluate(burned.state(), AI, NextSwing::Enemy, &GREEDY_EVAL),
    );

    assert_eq!(face_threat(plain.state(), HUMAN), 7);
    assert_eq!(face_threat_with(plain.state(), HUMAN, &OFF), 7);
    for next in [NextSwing::Enemy, NextSwing::Seat] {
        close(
            evaluate(plain.state(), AI, next, &AI_EVAL),
            evaluate(plain.state(), AI, next, &OFF),
        );
    }
}

/// R3822000: a point of damage a Burn will deal counts `AI_EVAL.unit_affliction` of a point dealt now:
/// Mr. Vanilla on Burn 2, a 2/4 till it ticks (R7203001), is worth, and its board scores, as a 2/4 with 1
/// damage.
#[test]
fn a_burn_still_to_come_counts_half_a_point_of_damage_dealt_now() {
    let burning = lone(json!({ "def": VANILLA, "lane": 3, "counters": { "burn": 2 } }));
    let hit = |damage: i32| {
        lone(
            json!({ "def": VANILLA, "lane": 3, "statsOverride": { "attack": 2, "health": 4 }, "damage": damage }),
        )
    };
    close(worth(&burning, &AI_EVAL), worth(&hit(1), &AI_EVAL));
    close(score(&burning, &AI_EVAL), score(&hit(1), &AI_EVAL));
    close(worth(&burning, &FULL), worth(&hit(2), &FULL));
    close(worth(&burning, &UNPRICED), worth(&hit(0), &UNPRICED));
}

/// Toxic pierces Armor and never fades (R3540001), so Core #25 (7/7, Armor 7) on Toxic 1 takes 4 over
/// `AI_AFFLICTION_TICKS` turn starts and lives: worth, and scored, as the 7/7 with 2 damage.
#[test]
fn a_toxic_through_armor_counts_half_of_each_tick_to_come() {
    const { assert!(AI_AFFLICTION_TICKS == 4) };
    let poisoned = lone(json!({ "def": BIG, "lane": 3, "counters": { "toxic": 1 } }));
    let hit = |damage: i32| lone(json!({ "def": BIG, "lane": 3, "damage": damage }));
    close(worth(&poisoned, &AI_EVAL), worth(&hit(2), &AI_EVAL));
    close(score(&poisoned, &AI_EVAL), score(&hit(2), &AI_EVAL));
    close(worth(&poisoned, &FULL), worth(&hit(4), &FULL));
}
