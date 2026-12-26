//! R9318000, #9318: the AI's Taunt walk gives a hit that would kill the hero by itself to a guard (§4.4 step
//! 4a, R1204), and an Indestructible Taunt (R5865966) takes nothing. Each read is held to `best_line`, the most
//! any order of legal attacks deals through `reduce`.
//!
//! Unan is a 3/13 with Armor 1; the Shield Layer a 12/12 with Armor 4 whose Taunt binds Flying attackers only.

use jackioh_ai::*;
use jackioh_engine::layers::TAUNT_WORKS_KEY;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, act, budget_counter, close, register_cards, unit};

/// The walk with the guards unread.
const OFF: EvalWeights = EvalWeights {
    lethal_guard_read: false,
    ..AI_EVAL
};

const VANILLA: &str = "core-008";
const UNAN: &str = "meditative-092";
const SHIELD_LAYER: &str = "stinkyscape-t-shield-layer";
const PROPAGATION_LAYER: &str = "stinkyscape-t-propagation-layer";
const THE_ROCK: &str = "core-066";
/// The first 5 damage its side takes each turn is nullified.
const PROJECTOR: &str = "stinkyscapeplus-042";
const FINAL_GAMBIT: &str = "classic-052";
const TEN: &str = "stand-in (4) 10/10";
const NINE_FLYING: &str = "stand-in (4) 9/9 Flying";

fn board(p1: Value, p2: Value) -> GameState {
    register_cards();
    let (mut p1, mut p2) = (p1, p2);
    p1["library"] = json!([VANILLA, VANILLA]);
    p2["library"] = json!([VANILLA, VANILLA]);
    let mut state = scenario(json!({
        "seed": "ai-lethal-guards",
        "active": "p1",
        "turn": 9,
        "p1": p1,
        "p2": p2,
    }))
    .state()
    .clone();
    for player in [AI, HUMAN] {
        state.players[player].auto_end_turn = Some(false);
    }
    state
}

fn defending(health: i32, field: Value, attackers: &[&str]) -> GameState {
    board(json!({ "health": health, "field": field }), attacking(attackers))
}

fn attacking(attackers: &[&str]) -> Value {
    json!({ "field": attackers })
}

/// The most `attacker`'s attacks deal the other hero from here on, in any legal order, capped at its life.
fn best_from(state: &GameState, attacker: PlayerId) -> i32 {
    let victim = attacker.opponent();
    let life = state.players[victim].hero.health;
    if state.result.is_some() {
        return 0;
    }
    assert!(state.pending.is_none(), "an attack asks nothing here");
    let mut best = 0;
    for action in legal_actions(state, attacker) {
        if action.action_type() != ActionType::Attack || best >= life {
            continue;
        }
        let next = act(state, attacker, action);
        let lost = life - next.players[victim].hero.health;
        best = best.max((lost + best_from(&next, attacker)).min(life));
    }
    best
}

/// The most the human's attacks deal the AI's hero once the AI passes, capped at its life.
fn best_line(state: &GameState) -> i32 {
    best_from(&act(state, AI, ActionBody::EndTurn), HUMAN)
}

/// `face_threat` reads what the engine's best line deals, `dealt` (a kill reads at least the life).
fn reads(state: &GameState, dealt: i32) {
    let threat = face_threat(state, HUMAN);
    assert_eq!(best_line(state), dealt, "the engine's best line");
    assert_eq!(
        threat.min(effective_life(state, AI)),
        dealt,
        "face_threat {threat}"
    );
}

fn no_longer_lethal(state: &GameState) {
    let gained =
        evaluate(state, AI, NextSwing::Enemy, &AI_EVAL) - evaluate(state, AI, NextSwing::Enemy, &OFF);
    assert!(gained >= AI_EVAL.lethal_threat, "{gained}");
}

/// The Rock as Mechanic Break mk3 leaves it (R5865966).
fn with_wall(mut state: GameState) -> GameState {
    let id = unit(&state, AI, THE_ROCK).id.clone();
    let Some(wall) = find_instance_mut(&mut state, &id) else {
        panic!("The Rock is on the field")
    };
    wall.position = Some(Position::Def);
    wall.memory.insert(TAUNT_WORKS_KEY.to_string(), Value::Bool(true));
    assert!(unit_has(&state, unit(&state, AI, THE_ROCK), KeywordKind::Taunt));
    state
}

/// The 10/10 and the 9/9 deal Unan 9 and 8 of its 13, so both are caught.
#[test]
fn r9318000_unan_takes_the_lethal_hits_at_4_and_at_9_life() {
    for life in [4, 9] {
        let s = defending(life, json!([UNAN]), &[TEN, NINE_FLYING]);
        reads(&s, 0);
        no_longer_lethal(&s);
    }
}

/// The Shield Layer's Taunt takes the Flying 9/9 (5 past Armor 4) and its guard the 10/10 (6). Under another
/// layer of its pile it does neither (R1842001).
#[test]
fn r9318000_the_shield_layer_takes_them_at_4_and_at_9_life() {
    for life in [4, 9] {
        let s = defending(life, json!([SHIELD_LAYER]), &[TEN, NINE_FLYING]);
        reads(&s, 0);
        no_longer_lethal(&s);

        let buried = json!([
            { "def": SHIELD_LAYER, "lane": 1 },
            { "def": PROPAGATION_LAYER, "stack": true },
        ]);
        reads(&defending(life, buried, &[TEN, NINE_FLYING]), life);
    }
}

#[test]
fn r9318000_hits_too_small_to_be_lethal_alone_land() {
    let s = defending(20, json!([UNAN]), &["stand-in (3) 6/6", "stand-in (2) 5/5"]);
    reads(&s, 11);
    assert_eq!(face_threat(&s, HUMAN), 11);
}

/// Unan takes 9 and 8, which destroys it, and the third hit kills.
#[test]
fn r9318000_hits_after_the_guard_falls_land() {
    let attackers = [TEN, NINE_FLYING, "stand-in (5) 11/11"];
    reads(&defending(9, json!([UNAN]), &attackers), 9);
    reads(&defending(9, json!([UNAN]), &attackers[..2]), 0);
}

/// Unan at 2 health: the 3/3 breaks it (2 past Armor 1) and the 10/10 then kills the hero, where at the hero
/// first the 3 lands and Unan takes the 10. Its smallest lone breaker is found past a smaller attacker too.
#[test]
fn r9318000_a_weak_guard_is_broken_first() {
    let weak = json!([{ "def": UNAN, "damage": 11 }]);
    reads(&defending(10, weak.clone(), &["stand-in (1) 3/3", TEN]), 10);
    reads(
        &defending(10, weak, &["stand-in (1) 2/2", "stand-in (1) 3/3", TEN]),
        10,
    );
}

/// Unan at 7: the 2 and the 7 break it (1 and 6 past Armor 1) and the 5 kept back kills, which neither the
/// smallest attackers first nor a lone breaker finds.
#[test]
fn r9318000_the_smallest_killing_blow_is_kept_for_after_the_guard() {
    let s = defending(
        3,
        json!([{ "def": UNAN, "damage": 6 }]),
        &["stand-in (1) 2/9", "stand-in (2) 5/9", "stand-in (3) 7/9"],
    );
    reads(&s, 3);
}

/// The 8 lands first and leaves 2, so Unan takes the 4: 8, where smallest first it is 4.
#[test]
fn r9318000_the_largest_first_order_counts_when_it_deals_more() {
    let s = defending(10, json!([UNAN]), &["stand-in (2) 4/4", "stand-in (3) 8/8"]);
    reads(&s, 8);
}

/// A 20/20 would kill the first Unan, so the second takes it, falls, and the first takes the next (R1204):
/// two such hits land nothing and a third kills. A guard that lives takes a hit the weaker one would not.
#[test]
fn r9318000_a_second_guard_catches_what_kills_the_first() {
    let twenties = ["stand-in (6) 20/20", "stand-in (7) 20/20", "stand-in (8) 20/20"];
    reads(&defending(4, json!([UNAN, UNAN]), &twenties[..2]), 0);
    reads(&defending(4, json!([UNAN, UNAN]), &twenties), 4);

    let weak_first = json!([{ "def": UNAN, "damage": 11 }, SHIELD_LAYER]);
    reads(&defending(4, weak_first, &[TEN]), 0);
}

/// Behind Armor 3 at 6, the 9 (6 past the Armor) goes to Unan and the 5 still meets Armor 3: 2, not the 3 of
/// a worn Armor. Behind the Force Projector at 4, the 10 (5 past the pool) goes to Unan with the pool's 5
/// spent there, so the 3 lands.
#[test]
fn r9318000_a_redirected_hit_wears_no_hero_armor_and_spends_the_pool_at_the_guard() {
    let armored = board(
        json!({ "health": 6, "armor": 3, "field": [UNAN] }),
        attacking(&["stand-in (2) 5/5", "stand-in (4) 9/9"]),
    );
    reads(&armored, 2);

    let pooled = board(
        json!({ "health": 4, "field": [UNAN], "backrow": [{ "def": PROJECTOR, "faceUp": true }] }),
        attacking(&["stand-in (1) 3/3", TEN]),
    );
    reads(&pooled, 3);
}

/// The 20/20 Trample deals Unan 19 and the 6 past its 13 lands on the hero, Unan having caught that hit
/// already (R1204).
#[test]
fn r9318000_a_trample_hit_sends_its_excess_past_the_guard() {
    reads(&defending(6, json!([UNAN]), &["stand-in (6) 20/20 Trample"]), 6);
    reads(&defending(7, json!([UNAN]), &["stand-in (6) 20/20 Trample"]), 6);
}

/// A Flying Trample attacker fells the Shield Layer (12 through Armor 4) and the excess would kill the hero.
/// The layer stands until the attack is over, so the excess meets it once more: none of it stays there but
/// its Armor comes off again, and what is left lands. A 20's 4 is gone, a 25's 9 is 5.
#[test]
fn r9318000_a_felled_guard_stops_only_its_armor_of_its_own_excess() {
    reads(
        &defending(4, json!([SHIELD_LAYER]), &["stand-in (6) 20/20 Flying, Trample"]),
        0,
    );
    reads(
        &defending(7, json!([SHIELD_LAYER]), &["stand-in (7) 25/25 Flying, Trample"]),
        5,
    );
}

/// The Rock stops the 10/10, the 9/9 and the 8/8, Trample or not. Beside a 0/11 Taunt, the
/// larger body, the 8/8 and the Trample 14/14 go at that one first and send 11 past it.
#[test]
fn r9318000_the_rock_with_its_taunt_working_stops_ground_attackers() {
    let rock = json!(THE_ROCK);
    for keyword in ["", " Trample"] {
        let attackers = [
            format!("stand-in (4) 10/10{keyword}"),
            format!("stand-in (4) 9/9{keyword}"),
            format!("stand-in (3) 8/8{keyword}"),
        ];
        let attackers: Vec<&str> = attackers.iter().map(String::as_str).collect();
        reads(&with_wall(defending(12, json!([rock]), &attackers)), 0);
    }
    let beside = json!([rock, "stand-in (3) 0/11 Taunt"]);
    let s = with_wall(defending(
        12,
        beside,
        &["stand-in (5) 14/14 Trample", "stand-in (3) 8/8"],
    ));
    reads(&s, 11);
}

/// The AI attacks the human at 4 behind Unan: no lethal until Unan is down to what a 3/3 breaks, and that one
/// the solver proves.
#[test]
fn r9318000_ready_gap_reads_no_lethal_through_a_guard() {
    let attackers = attacking(&["stand-in (1) 3/3", TEN]);
    let at = |damage: i32| {
        board(
            attackers.clone(),
            json!({ "health": 4, "field": [{ "def": UNAN, "damage": damage }] }),
        )
    };
    let guarded = at(0);
    let dealt = best_from(&guarded, AI);
    assert_eq!(dealt, 3);
    close(ready_gap(&guarded, AI), f64::from(4 - dealt));

    let weak = at(11);
    assert_eq!(best_from(&weak, AI), 4);
    assert!(ready_gap(&weak, AI) <= 0.0, "{}", ready_gap(&weak, AI));
    let line = find_lethal(
        std::slice::from_ref(&weak),
        AI,
        &budget_counter(),
        AI_BUDGET.lethal_nodes,
        Prices::NONE,
    );
    assert!(line.is_some(), "the solver proves the lethal through the guard");
}

/// A Final Gambit, which moves a lethal hit too, reads as an Income Tax does.
#[test]
fn r9318000_a_face_down_final_gambit_changes_nothing() {
    const INCOME_TAX: &str = "classic-009";
    let on_ai = |trap: &str| {
        let s = board(
            json!({ "health": 4, "backrow": [trap] }),
            attacking(&[TEN, NINE_FLYING]),
        );
        face_threat(&s, HUMAN)
    };
    assert_eq!(on_ai(FINAL_GAMBIT), 19);
    assert_eq!(on_ai(INCOME_TAX), 19);
    let on_human = |trap: &str| {
        let s = board(
            attacking(&[TEN, NINE_FLYING]),
            json!({ "health": 4, "backrow": [trap] }),
        );
        (face_threat(&s, AI), ready_gap(&s, AI))
    };
    assert_eq!(on_human(FINAL_GAMBIT), (19, -15.0));
    assert_eq!(on_human(INCOME_TAX), (19, -15.0));
}

#[test]
fn r9318000_the_flag_is_on_in_ai_eval_and_off_in_greedy_eval() {
    const { assert!(AI_EVAL.lethal_guard_read) };
    const { assert!(!GREEDY_EVAL.lethal_guard_read) };
    let unan = defending(4, json!([UNAN]), &[TEN, NINE_FLYING]);
    let shield = defending(4, json!([SHIELD_LAYER]), &[TEN, NINE_FLYING]);
    let rock = with_wall(defending(
        12,
        json!([THE_ROCK]),
        &[TEN, "stand-in (4) 9/9", "stand-in (3) 8/8"],
    ));
    for (state, off, greedy) in [(&unan, 19, 19), (&shield, 10, 10), (&rock, 10, 10)] {
        assert_eq!(face_threat_with(state, HUMAN, &OFF), off);
        assert_eq!(face_threat_with(state, HUMAN, &GREEDY_EVAL), greedy);
        assert_eq!(face_threat(state, HUMAN), 0);
    }
}

#[test]
fn r9318000_a_kill_past_one_guard_reads_as_the_engines_best_line() {
    const ATTACKS: [i32; 4] = [2, 5, 9, 14];
    let mut kills = 0;
    let mut saves = 0;
    for damage in [0, 6, 11] {
        for life in [3, 8, 13] {
            for (i, a) in ATTACKS.into_iter().enumerate() {
                for b in ATTACKS.into_iter().skip(i) {
                    let bodies = [
                        format!("stand-in (1) {a}/9"),
                        format!("stand-in (2) {b}/9"),
                        "stand-in (3) 7/9".to_string(),
                    ];
                    let attackers: Vec<&str> = bodies.iter().map(String::as_str).collect();
                    let s = defending(life, json!([{ "def": UNAN, "damage": damage }]), &attackers);
                    let dies = best_line(&s) >= life;
                    assert_eq!(
                        face_threat(&s, HUMAN) >= life,
                        dies,
                        "{attackers:?} at {life}, Unan down {damage}"
                    );
                    if dies {
                        kills += 1;
                    } else {
                        saves += 1;
                    }
                }
            }
        }
    }
    assert!(kills > 0 && saves > 0, "{kills} kills, {saves} saves");
}
