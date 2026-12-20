//! A unit its own Brittle tick destroys before it can attack (#3793, R3793000): the tick runs at the start
//! of its controller's turn, before that turn's attacks, so `face_threat` counts none of its attacks and
//! neither `wall_switches` nor `stands_down` offers a switch on its account. The cards: Mr. Vanilla, a 4/4;
//! Core #25, a 4-mana 7/7 with Armor 7; Core #66 The Rock, a 10/10 Indestructible; Core #89 Corpse Eater.
//!
//! #6742: Psy Op's symmetric Brittle, which the 2026-12-08 sweep's pass 1 saw Hard never cast; the scenes show
//! Hard casting it wherever its evaluation scores the cast above holding the card.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, act, ai_options, close, in_graveyard, on_field, register_cards, unit};

const VANILLA: &str = "core-008";
const BIG: &str = "core-025";
const ROCK: &str = "core-066";
const EATER: &str = "core-089";

const LIBRARY: &[&str] = &["core-008", "core-011", "core-008", "core-011"];

const OFF: EvalWeights = EvalWeights {
    brittle_crumbles_before_swing: false,
    ..AI_EVAL
};

fn side(health: i32, field: Value) -> Value {
    json!({ "health": health, "field": field, "library": LIBRARY })
}

fn board(p1: Value, p2: Value) -> GameState {
    register_cards();
    scenario(json!({ "seed": "ai-brittle", "p1": p1, "p2": p2 }))
        .state()
        .clone()
}

fn lane(def: &str) -> Value {
    json!({ "def": def, "lane": 3 })
}

/// Give each of `player`'s units a Brittle count of `count`, started on turn `since`.
fn crumbling(state: &mut GameState, player: PlayerId, count: i32, since: i32) {
    let ids: Vec<String> = active_units_of(state, player)
        .into_iter()
        .map(|unit| unit.id.clone())
        .collect();
    for id in ids {
        find_instance_mut(state, &id).expect("the unit").brittle = Some(BrittleCounter {
            count,
            since,
            printed: None,
        });
    }
}

/// The AI at 7 life with the 7/7 in lane 3, against a 4/4 in each of lanes 2 to 4: a lethal threat of 12,
/// which the 7/7's Taunt in Defense Position walls.
fn lethal() -> GameState {
    board(
        side(7, json!([lane(BIG)])),
        side(
            30,
            json!([{ "def": VANILLA, "lane": 2 }, lane(VANILLA), { "def": VANILLA, "lane": 4 }]),
        ),
    )
}

fn duel(theirs: &str) -> GameState {
    board(side(30, json!([lane(VANILLA)])), side(30, json!([lane(theirs)])))
}

fn stand_down(state: &GameState) -> ActionBody {
    ActionBody::SwitchPosition {
        instance_id: unit(state, AI, VANILLA).id.clone(),
    }
}

fn own() -> GameState {
    board(side(30, json!([lane(VANILLA)])), side(4, json!([])))
}

fn wall(state: &GameState) -> ActionBody {
    ActionBody::SwitchPosition {
        instance_id: unit(state, AI, BIG).id.clone(),
    }
}

fn walls(state: &GameState) -> Vec<ActionBody> {
    wall_switches(state, AI, &candidate_actions(state, AI, Prices::NONE))
}

/// Started on turn 8, a Brittle 1 count first ticks at the human's start of turn 10, before its attacks: the
/// three 4/4s threaten nothing, so there is no lethal to wall.
#[test]
fn r3793000_a_unit_whose_brittle_tick_falls_before_its_next_swing_adds_nothing_to_the_face_threat() {
    let mut s = lethal();
    assert_eq!(face_threat(&s, HUMAN), 12);
    assert_eq!(walls(&s), vec![wall(&s)]);

    crumbling(&mut s, HUMAN, 1, 8);
    assert_eq!(face_threat(&s, HUMAN), 0);
    assert_eq!(face_threat_with(&s, HUMAN, &OFF), 12);
    assert!(walls(&s).is_empty(), "{:?}", walls(&s));
    // R6828000: 12 against 7.
    close(
        evaluate(&s, AI, NextSwing::Enemy, &AI_EVAL) - evaluate(&s, AI, NextSwing::Enemy, &OFF),
        AI_EVAL.lethal_threat + 5.0 * AI_EVAL.overkill_per_damage,
    );
}

/// The 7/7 would kill the AI's 4/4 and survive, so the 4/4 stands down, until the 7/7 crumbles first.
#[test]
fn r3793000_a_crumbling_enemy_unit_stands_nothing_down() {
    let mut s = duel(BIG);
    assert!(stands_down(&s, &stand_down(&s)));

    crumbling(&mut s, HUMAN, 1, 8);
    assert!(!stands_down(&s, &stand_down(&s)));
}

/// A count started on turn 9 first ticks at turn 11, after the human's turn 10; a count of 2 only drops to 1.
#[test]
fn r3793000_a_unit_whose_tick_is_not_yet_due_or_leaves_it_standing_still_counts() {
    let mut s = lethal();
    crumbling(&mut s, HUMAN, 1, 9);
    assert_eq!(face_threat(&s, HUMAN), 12);
    assert_eq!(walls(&s), vec![wall(&s)]);

    let mut s = lethal();
    crumbling(&mut s, HUMAN, 2, 8);
    assert_eq!(face_threat(&s, HUMAN), 12);

    let mut s = duel(BIG);
    crumbling(&mut s, HUMAN, 1, 9);
    assert!(stands_down(&s, &stand_down(&s)));
}

/// R46: Indestructible ignores the crumble's destroy, so The Rock still swings.
#[test]
fn r3793000_an_indestructible_unit_still_counts() {
    let mut s = duel(ROCK);
    crumbling(&mut s, HUMAN, 1, 8);
    assert_eq!(face_threat(&s, HUMAN), 10);
    assert!(stands_down(&s, &stand_down(&s)));
}

/// The AI's own 4/4, its count started on turn 9, ticks at its start of turn 11 and crumbles before it can
/// swing at the enemy's 4 life.
#[test]
fn r3793000_the_ais_own_crumbling_unit_adds_no_lethal_pressure() {
    let mut s = own();
    crumbling(&mut s, AI, 1, 9);
    assert_eq!(face_threat(&s, AI), 0);
    assert_eq!(face_threat_with(&s, AI, &OFF), 4);
    close(
        evaluate(&s, AI, NextSwing::Enemy, &OFF) - evaluate(&s, AI, NextSwing::Enemy, &AI_EVAL),
        AI_EVAL.lethal_pressure,
    );
}

/// Read as the start of a side's turn (`NextSwing::Seat` with the seat on turn, or the enemy on turn), the
/// side on turn swings this turn; the other side's next start is still to come.
#[test]
fn r3793000_a_side_that_swings_first_on_its_own_turn_swings_before_its_next_tick() {
    let mut s = own();
    crumbling(&mut s, AI, 1, 9);
    close(
        evaluate(&s, AI, NextSwing::Seat, &AI_EVAL),
        evaluate(&s, AI, NextSwing::Seat, &OFF),
    );

    // (b) The enemy's 4/4s still crumble at its start of turn 10, so the threat goes too.
    let mut s = lethal();
    crumbling(&mut s, HUMAN, 1, 8);
    close(
        evaluate(&s, AI, NextSwing::Seat, &AI_EVAL) - evaluate(&s, AI, NextSwing::Seat, &OFF),
        AI_EVAL.answerable_threat * (AI_EVAL.lethal_threat + 5.0 * AI_EVAL.overkill_per_damage),
    );

    // (c) The human on turn 10, count started on turn 9: its tick is due at turn 12. Read at the end of its
    // turn its 4/4s crumble first; read with the enemy swinging next, they swing now.
    let mut s = lethal();
    s.turn = 10;
    s.active = HUMAN;
    crumbling(&mut s, HUMAN, 1, 9);
    assert_eq!(face_threat(&s, HUMAN), 0);
    close(
        evaluate(&s, AI, NextSwing::Enemy, &AI_EVAL),
        evaluate(&s, AI, NextSwing::Enemy, &OFF),
    );
}

/// Core #89 grown to 8/8 and set on the human's field on turn 9 starts its printed Brittle 1 then: it first
/// ticks at turn 11, so it swings on turn 10 at the AI's 8 life. Started on turn 8, it crumbles at turn 10.
#[test]
fn r3793000_a_grown_corpse_eater_no_longer_reads_as_lethal() {
    let mut s = board(
        side(8, json!([])),
        side(
            30,
            json!([{ "def": EATER, "lane": 3, "statsOverride": { "attack": 8, "health": 8 } }]),
        ),
    );
    assert_eq!(active_brittle_count(unit(&s, HUMAN, EATER)), Some(1));
    assert_eq!(face_threat(&s, HUMAN), 8);

    let id = unit(&s, HUMAN, EATER).id.clone();
    let eater = find_instance_mut(&mut s, &id).expect("the Corpse Eater");
    eater.brittle = eater
        .brittle
        .map(|brittle| BrittleCounter { since: 8, ..brittle });
    assert_eq!(face_threat(&s, HUMAN), 0);
    assert_eq!(face_threat_with(&s, HUMAN, &OFF), 8);
    close(
        evaluate(&s, AI, NextSwing::Enemy, &AI_EVAL) - evaluate(&s, AI, NextSwing::Enemy, &OFF),
        AI_EVAL.lethal_threat,
    );
}

/// The greedy yardstick stays frozen: GREEDY_EVAL leaves the flag off and still counts a crumbling unit, and
/// scores it as without the counts (its `brittle_discount` is 0).
#[test]
fn r3793000_greedy_eval_keeps_counting_a_crumbling_unit() {
    const { assert!(AI_EVAL.brittle_crumbles_before_swing) };
    const { assert!(!GREEDY_EVAL.brittle_crumbles_before_swing) };
    let plain = lethal();
    let mut crumbled = lethal();
    crumbling(&mut crumbled, HUMAN, 1, 8);
    assert_eq!(face_threat_with(&crumbled, HUMAN, &GREEDY_EVAL), 12);
    close(
        evaluate(&plain, AI, NextSwing::Enemy, &GREEDY_EVAL),
        evaluate(&crumbled, AI, NextSwing::Enemy, &GREEDY_EVAL),
    );
}

/// R846: an extra turn owed to the AI starts as its turn ends, as turn 10, so a count started on turn 9 is
/// not due; one started on turn 8 is due and crumbles the 4/4.
#[test]
fn r3793000_an_owed_extra_turn_is_the_controllers_next_start() {
    let mut s = own();
    crumbling(&mut s, AI, 1, 9);
    s.players[AI].extra_turns = Some(1);
    assert_eq!(face_threat(&s, AI), 4);
    let next = act(&s, AI, &ActionBody::EndTurn);
    assert_eq!((next.turn, next.active), (10, AI));
    assert!(on_field(&next, AI, VANILLA));

    let mut s = own();
    crumbling(&mut s, AI, 1, 8);
    s.players[AI].extra_turns = Some(1);
    assert_eq!(face_threat(&s, AI), 0);
    let next = act(&s, AI, &ActionBody::EndTurn);
    assert_eq!((next.turn, next.active), (10, AI));
    assert!(in_graveyard(&next, AI, VANILLA));
}

#[test]
fn r3793000_the_engines_own_tick_agrees_with_the_read() {
    let mut s = own();
    crumbling(&mut s, AI, 1, 9);
    assert_eq!(face_threat(&s, AI), 0);
    let human_turn = act(&s, AI, &ActionBody::EndTurn);
    assert!(on_field(&human_turn, AI, VANILLA));
    let next = act(&human_turn, HUMAN, &ActionBody::EndTurn);
    assert_eq!((next.turn, next.active), (11, AI));
    assert!(in_graveyard(&next, AI, VANILLA));

    // The human's: started on turn 9 it lives through its start of turn 10, started on turn 8 it does not.
    let quiet = || board(side(30, json!([])), side(30, json!([lane(VANILLA)])));
    let mut s = quiet();
    crumbling(&mut s, HUMAN, 1, 9);
    assert_eq!(face_threat(&s, HUMAN), 4);
    assert!(on_field(&act(&s, AI, &ActionBody::EndTurn), HUMAN, VANILLA));

    let mut s = quiet();
    crumbling(&mut s, HUMAN, 1, 8);
    assert_eq!(face_threat(&s, HUMAN), 0);
    assert!(in_graveyard(&act(&s, AI, &ActionBody::EndTurn), HUMAN, VANILLA));
}

/// #6742: Stinkyscape++ #12 Psy Op, (1 embiggen 2) Spell: "Give every Unit Brittle 3 (Radiant: 2); embiggened,
/// only enemy Units". Hard scores the cast on the state after it, where `brittle_share` takes the same share
/// off a unit on either side, so the own side's weakening nets against the enemy's: Hard casts the base face
/// when the enemy's board is the bigger and holds it when its own is (training/history/screen-6742-psy-op.md).
const PSY_OP: &str = "stinkyscapeplusplus-012";
const PSY_OP_MANA: i32 = 1;
const PSY_OP_EMBIGGENED_MANA: i32 = 2;
/// Stand-in 2/2, a smaller unit than Mr. Vanilla.
const SMALL: &str = "stand-in (2) 2/2";
const PSY_OP_SEEDS: [&str; 4] = ["r6742-a", "r6742-b", "r6742-c", "r6742-d"];

/// Psy Op the AI's only hand card at `mana`, its own units summoned this turn so it has no attack to make.
fn psy_op_scene(radiant: bool, mana: i32, own: Value, theirs: Value) -> GameState {
    register_cards();
    let mut s = scenario(json!({
        "seed": "ai-psy-op",
        "p1": { "hand": [{ "def": PSY_OP, "radiant": radiant }], "field": own, "library": LIBRARY, "mana": mana },
        "p2": { "hand": [VANILLA], "field": theirs, "library": LIBRARY },
    }))
    .state()
    .clone();
    let turn = s.turn;
    let ids: Vec<String> = active_units_of(&s, AI)
        .into_iter()
        .map(|unit| unit.id.clone())
        .collect();
    for id in ids {
        find_instance_mut(&mut s, &id).expect("the unit").summoned_turn = Some(turn);
    }
    s
}

fn three_vanillas() -> Value {
    json!([{ "def": VANILLA, "lane": 2 }, lane(VANILLA), { "def": VANILLA, "lane": 4 }])
}

fn psy_op_id(state: &GameState) -> String {
    state.players[AI]
        .hand
        .iter()
        .find(|card| card.def_id == PSY_OP)
        .expect("Psy Op in hand")
        .id
        .clone()
}

fn cast_psy_op(state: &GameState, embiggen: bool) -> GameState {
    let mut body = json!({ "type": "play", "instanceId": psy_op_id(state) });
    if embiggen {
        body["embiggen"] = json!(true);
    }
    act(state, AI, json_as::<ActionBody>(body))
}

fn score(state: &GameState) -> f64 {
    evaluate(state, AI, NextSwing::Enemy, &AI_EVAL)
}

/// The face Hard cast Psy Op on in each of its turns at both budgets, `E` embiggened, `B` base, `-` held.
fn hard_casts(state: &GameState) -> String {
    let id = psy_op_id(state);
    let mut casts = String::new();
    for budget in [AI_GATE_BUDGET, AI_BUDGET] {
        for seed in PSY_OP_SEEDS {
            let turn = play_ai_turn(state, AI, &mut ai_options(seed, budget));
            casts.push(
                turn.decisions
                    .iter()
                    .find_map(|decision| match &decision.action {
                        ActionBody::Play {
                            instance_id,
                            embiggen,
                            ..
                        } if *instance_id == id => Some(if *embiggen == Some(true) { 'E' } else { 'B' }),
                        _ => None,
                    })
                    .unwrap_or('-'),
            );
        }
    }
    casts
}

/// On mirrored boards a count above `BRITTLE_TICK` takes as much off the enemy as off the AI: the cast scores
/// exactly the hand card spent, never the own side's weakening as a cost of its own. Since Stinkyscape++
/// Balance Changes VI (#8341) the Radiant face gives Brittle 1, which crumbles the AI's own unit before its
/// next attacks (R3793000), so that face's cast scores below the card spent.
#[test]
fn psy_ops_own_side_weakening_nets_against_the_enemys() {
    for radiant in [false, true] {
        let s = psy_op_scene(
            radiant,
            PSY_OP_MANA,
            json!([lane(VANILLA)]),
            json!([lane(VANILLA)]),
        );
        let cast = cast_psy_op(&s, false);
        assert_eq!(
            active_brittle_count(unit(&cast, AI, VANILLA)),
            active_brittle_count(unit(&cast, HUMAN, VANILLA))
        );
        let count = active_brittle_count(unit(&cast, AI, VANILLA)).expect("Brittle");
        let mut spent = s.clone();
        spent.players[AI].hand.retain(|card| card.def_id != PSY_OP);
        if count > jackioh_engine::BRITTLE_TICK {
            close(score(&cast), score(&spent));
        } else {
            assert!(score(&cast) < score(&spent), "radiant {radiant}");
        }
    }
}

/// Three 4/4s against the AI's 2/2: the base face takes more off the enemy, Hard's evaluation scores the
/// cast above holding the card, and Hard casts it at 1 mana on every seed at both budgets.
#[test]
fn hard_casts_psy_op_when_the_enemy_board_outweighs_its_own() {
    for radiant in [false, true] {
        let s = psy_op_scene(radiant, PSY_OP_MANA, json!([lane(SMALL)]), three_vanillas());
        assert!(score(&cast_psy_op(&s, false)) > score(&s), "radiant {radiant}");
        assert_eq!(hard_casts(&s), "BBBBBBBB", "radiant {radiant}");
    }
}

/// The AI's three 4/4s against a 2/2: the base face costs the AI more than the enemy, its evaluation scores
/// the cast below holding the card, and Hard holds it at 1 mana.
#[test]
fn hard_holds_psy_op_when_its_own_board_outweighs_the_enemys() {
    for radiant in [false, true] {
        let s = psy_op_scene(radiant, PSY_OP_MANA, three_vanillas(), json!([lane(SMALL)]));
        assert!(score(&cast_psy_op(&s, false)) < score(&s), "radiant {radiant}");
        assert_eq!(hard_casts(&s), "--------", "radiant {radiant}");
    }
}

/// With the embiggened face's 2 mana, the mirrored board that holds the base face takes the enemy-only one:
/// it scores above holding the card, and Hard casts it embiggened.
#[test]
fn hard_pays_for_the_embiggened_psy_op_where_it_holds_the_base_face() {
    for radiant in [false, true] {
        let s = psy_op_scene(
            radiant,
            PSY_OP_EMBIGGENED_MANA,
            json!([lane(VANILLA)]),
            json!([lane(VANILLA)]),
        );
        assert!(score(&cast_psy_op(&s, false)) < score(&s), "radiant {radiant}");
        assert!(score(&cast_psy_op(&s, true)) > score(&s), "radiant {radiant}");
        assert_eq!(hard_casts(&s), "EEEEEEEE", "radiant {radiant}");
    }
}
