//! The AI's board evaluation (SPEC §9.9 "Evaluation"; https://github.com/Jlore-Studios/JackiOh/blob/636d34b9a749d069264b438f761b82c9238e2bd7/docs/polish/3-ai.md B13).
//!
//! The weights in AI_EVAL are tuning defaults, so nothing here pins a number `evaluate` returns; what is
//! pinned is the ordering: a won game over an unfinished one over a lost one; more own health, a bigger own
//! board, a smaller enemy board each strictly better; a Taunt blocker that absorbs a lethal board better
//! than none. `face_threat` is pinned exactly where its surface text fixes the arithmetic.

use jackioh_ai::{
    AI_BOUND_TURN_DISCOUNT, AI_EVAL, GREEDY_EVAL, HIDDEN_DEF_ID, NextSwing, Prices, evaluate, face_threat,
    face_threat_with, redact, unit_worth,
};
use jackioh_engine::testkit::{
    AI_DIFFICULTY, CardInstance, CardType, GameOverReason, GameResult, GameState, HERO_HEALTH, Keyword,
    Phase, PlayerId, Value, Winner, json, registered_catalog,
};

use jackioh_engine::wire::Enchantment;

use super::support::{AI, HUMAN, clone, register_cards, scenario};

fn board(opts: Value) -> GameState {
    register_cards();
    let mut options = json!({ "seed": "evaluate" });
    if let (Some(base), Value::Object(extra)) = (options.as_object_mut(), opts) {
        for (key, value) in extra {
            base.insert(key, value);
        }
    }
    scenario(options).state().clone()
}

fn eval(state: &GameState, seat: PlayerId) -> f64 {
    evaluate(state, seat, NextSwing::Enemy, &AI_EVAL)
}

fn with_health(state: &GameState, player: PlayerId, health: i32) -> GameState {
    let mut out = clone(state);
    out.players[player].hero.health = health;
    out
}

fn finished(state: &GameState, winner: Winner) -> GameState {
    let mut out = clone(state);
    out.result = Some(GameResult {
        winner,
        reason: if winner == Winner::Draw {
            GameOverReason::TurnCap
        } else {
            GameOverReason::HeroDeath
        },
    });
    out.phase = Phase::Over;
    out
}

fn assert_close(received: f64, expected: f64, digits: i32) {
    assert!(
        (expected - received).abs() < 10f64.powi(-digits) / 2.0,
        "{received} is not close to {expected}"
    );
}

/// A deck no seat's turn draws run out within the evaluation's horizon (R9738000), a Hard seat's 8 included.
const LONG_DECK: [&str; 12] = ["core-008"; 12];

fn base() -> Value {
    json!({
        "p1": { "hand": ["core-008"], "field": ["core-011"], "library": LONG_DECK },
        "p2": { "hand": ["core-005"], "field": ["core-008"], "library": LONG_DECK },
    })
}

mod evaluate_b13 {
    use super::*;

    #[test]
    fn b13_a_won_game_scores_above_any_unfinished_one_and_a_lost_game_below_any() {
        let best = board(json!({
            "p1": { "field": ["core-019", "core-025", "core-020", "core-011", "core-008"], "hand": ["core-044"], "health": HERO_HEALTH },
            "p2": { "health": 1 },
        }));
        let worst = board(json!({
            "p1": { "health": 1 },
            "p2": { "field": ["core-019", "core-025", "core-020", "core-011", "core-008"], "hand": ["core-044", "core-035"] },
        }));
        let middle = board(base());

        for unfinished in [&best, &worst, &middle] {
            assert!(eval(&finished(unfinished, Winner::P1), AI) > eval(&best, AI));
            assert!(eval(&finished(unfinished, Winner::P2), AI) < eval(&worst, AI));
        }
        assert!(eval(&best, AI) > eval(&worst, AI));
    }

    #[test]
    fn b13_a_drawn_game_scores_ai_eval_drawn_between_any_win_and_any_loss() {
        let base = board(base());
        let drawn = eval(&finished(&base, Winner::Draw), AI);
        assert_eq!(drawn, AI_EVAL.drawn);
        assert!(drawn < eval(&finished(&base, Winner::P1), AI));
        assert!(drawn > eval(&finished(&base, Winner::P2), AI));
    }

    #[test]
    fn b13_a_win_the_engine_really_reached_scores_above_the_state_before_it_from_the_winners_side_only() {
        register_cards();
        let mut s = scenario(json!({
            "seed": "evaluate-kill",
            "p1": { "field": ["core-011"], "hand": ["core-008"] },
            "p2": { "health": 3, "hand": ["core-005"] },
        }));
        let before = s.state().clone();
        s.attack("core-011", "hero");
        let after = s.state().clone();

        assert_eq!(after.result.map(|result| result.winner), Some(Winner::P1));
        assert!(eval(&after, AI) > eval(&before, AI));
        assert!(eval(&after, PlayerId::P2) < eval(&before, PlayerId::P2));
    }

    #[test]
    fn b13_more_own_hero_health_strictly_raises_the_score_at_every_health_from_1_to_30() {
        let base = board(base());
        for health in 1..HERO_HEALTH {
            let lower = eval(&with_health(&base, AI, health), AI);
            let higher = eval(&with_health(&base, AI, health + 1), AI);
            assert!(higher > lower, "{} over {health}", health + 1);
        }
    }

    #[test]
    fn b13_less_enemy_hero_health_raises_the_score() {
        let base = board(base());
        assert!(
            eval(&with_health(&base, PlayerId::P2, 10), AI) > eval(&with_health(&base, PlayerId::P2, 20), AI)
        );
    }

    #[test]
    fn b13_a_bigger_own_board_strictly_raises_the_score() {
        let p2 = base()["p2"].clone();
        let empty = board(json!({ "p1": {}, "p2": p2 }));
        let one = board(json!({ "p1": { "field": ["core-011"] }, "p2": p2 }));
        let two = board(json!({ "p1": { "field": ["core-011", "core-020"] }, "p2": p2 }));
        assert!(eval(&one, AI) > eval(&empty, AI));
        assert!(eval(&two, AI) > eval(&one, AI));
    }

    #[test]
    fn b13_a_smaller_enemy_board_strictly_raises_the_score() {
        let p1 = base()["p1"].clone();
        let two = board(json!({ "p1": p1, "p2": { "field": ["core-008", "core-020"] } }));
        let one = board(json!({ "p1": p1, "p2": { "field": ["core-008"] } }));
        let none = board(json!({ "p1": p1, "p2": {} }));
        assert!(eval(&one, AI) > eval(&two, AI));
        assert!(eval(&none, AI) > eval(&one, AI));
    }

    #[test]
    fn b13_each_unseen_card_in_the_enemys_hand_lowers_the_score() {
        let p1 = base()["p1"].clone();
        let none = board(json!({ "p1": p1, "p2": { "field": ["core-008"] } }));
        let one = board(json!({ "p1": p1, "p2": { "field": ["core-008"], "hand": ["core-005"] } }));
        let three = board(
            json!({ "p1": p1, "p2": { "field": ["core-008"], "hand": ["core-005", "core-044", "core-035"] } }),
        );
        assert!(eval(&one, AI) < eval(&none, AI));
        assert!(eval(&three, AI) < eval(&one, AI));
    }

    #[test]
    fn b13_a_lethal_enemy_board_scores_lower_than_the_same_board_plus_our_taunt_blocker_that_absorbs_it() {
        let enemy = json!({ "field": ["core-011", "core-020"] });
        let exposed = board(json!({ "p1": { "health": 5 }, "p2": enemy }));
        let blocked = board(json!({ "p1": { "health": 5, "field": ["core-019"] }, "p2": enemy }));

        assert!(face_threat(&exposed, PlayerId::P2) >= 5);
        assert!(face_threat(&blocked, PlayerId::P2) < 5);
        assert!(eval(&blocked, AI) > eval(&exposed, AI));
    }

    #[test]
    fn r180_b13_evaluate_reads_no_handicap_so_every_tier_scores_a_state_alike() {
        let base = board(base());
        let mut hard = clone(&base);
        hard.players.p1.handicap = Some(AI_DIFFICULTY.hard);
        let mut medium = clone(&base);
        medium.players.p2.handicap = Some(AI_DIFFICULTY.medium);
        assert_eq!(eval(&hard, AI), eval(&base, AI));
        assert_eq!(eval(&medium, AI), eval(&base, AI));
    }

    #[test]
    fn b13_evaluate_is_pure_it_neither_mutates_the_state_nor_varies_between_calls() {
        let base = board(base());
        let before = serde_json::to_string(&base).unwrap();
        let first = eval(&base, AI);
        assert_eq!(eval(&base, AI), first);
        assert_eq!(serde_json::to_string(&base).unwrap(), before);
    }
}

mod evaluate_the_strength_passs_terms {
    use super::*;

    #[test]
    fn every_point_of_damage_on_the_enemy_hero_is_worth_at_least_ai_eval_enemy_health() {
        let state = board(base());
        for health in [30, 20, 10, 2] {
            let gain = eval(&with_health(&state, PlayerId::P2, health - 1), AI)
                - eval(&with_health(&state, PlayerId::P2, health), AI);
            assert!(gain >= AI_EVAL.enemy_health, "from {health}");
        }
    }

    #[test]
    fn scored_where_the_seat_moves_first_the_enemys_threat_counts_only_its_answerable_share() {
        let state = board(json!({ "p1": {}, "p2": { "field": ["core-008"] } }));
        assert_eq!(face_threat(&state, PlayerId::P2), 4);
        assert_eq!(face_threat(&state, AI), 0);
        let threat = AI_EVAL.threat_per_damage * 4.0;
        assert_close(
            evaluate(&state, AI, NextSwing::Seat, &AI_EVAL)
                - evaluate(&state, AI, NextSwing::Enemy, &AI_EVAL),
            (1.0 - AI_EVAL.answerable_threat) * threat,
            10,
        );
    }

    #[test]
    fn defense_positions_taunt_and_armor_add_no_worth_of_their_own_the_unit_loses_only_its_attack_share() {
        let attack = board(json!({ "p1": { "field": ["core-008"] } }));
        let defense = board(json!({ "p1": { "field": [{ "def": "core-008", "position": "DEF" }] } }));
        let unit_in = |state: &GameState| -> Option<CardInstance> {
            state.players[AI].units[0]
                .as_ref()
                .and_then(|pile| pile.first())
                .cloned()
        };
        let (Some(atk), Some(def)) = (unit_in(&attack), unit_in(&defense)) else {
            panic!("Mr. Vanilla is not on p1's field");
        };
        let lost = (1.0 - AI_EVAL.defense_attack_share) * AI_EVAL.attack * 4.0;
        let kept = AI_EVAL.position_grants * (AI_EVAL.keyword.taunt + AI_EVAL.armor_point);
        assert_close(
            unit_worth(&attack, &atk, &AI_EVAL, Prices::NONE)
                - unit_worth(&defense, &def, &AI_EVAL, Prices::NONE),
            lost - kept,
            10,
        );
    }

    fn first_unit(state: &GameState) -> CardInstance {
        state.players[AI].units[0]
            .as_ref()
            .and_then(|pile| pile.first())
            .cloned()
            .expect("a unit stands on p1's field")
    }

    #[test]
    fn printed_taunt_unit_in_defense_position_keeps_its_inherent_taunt() {
        let attack = board(json!({ "p1": { "field": ["core-019"] } }));
        let defense = board(json!({ "p1": { "field": [{ "def": "core-019", "position": "DEF" }] } }));
        let (atk, def) = (first_unit(&attack), first_unit(&defense));
        let lost = (1.0 - AI_EVAL.defense_attack_share) * AI_EVAL.attack * 9.0;
        let kept = AI_EVAL.position_grants * AI_EVAL.armor_point;
        assert_close(
            unit_worth(&attack, &atk, &AI_EVAL, Prices::NONE)
                - unit_worth(&defense, &def, &AI_EVAL, Prices::NONE),
            lost - kept,
            10,
        );
        let mut vanilla = def.clone();
        vanilla.vanilla = true;
        let diff = unit_worth(&defense, &def, &AI_EVAL, Prices::NONE)
            - unit_worth(&defense, &vanilla, &AI_EVAL, Prices::NONE);
        assert_close(diff, (1.0 - AI_EVAL.position_grants) * AI_EVAL.keyword.taunt, 10);
        assert!(diff > 0.0);
    }

    #[test]
    fn defense_position_grants_scale_with_position_grants_weight() {
        let vanilla_def = board(json!({ "p1": { "field": [{ "def": "core-008", "position": "DEF" }] } }));
        let taunt_def = board(json!({ "p1": { "field": [{ "def": "core-019", "position": "DEF" }] } }));
        let (v_unit, t_unit) = (first_unit(&vanilla_def), first_unit(&taunt_def));
        for share in [0.0, 0.25, 0.5, 0.75, 1.0] {
            let mut w = AI_EVAL;
            w.position_grants = share;
            let body =
                w.health * 4.0 + w.armor_point + w.attack * 4.0 * w.defense_attack_share + w.keyword.taunt;
            assert_close(
                unit_worth(&vanilla_def, &v_unit, &w, Prices::NONE),
                body - (1.0 - share) * (w.keyword.taunt + w.armor_point),
                10,
            );
            let body =
                w.health * 9.0 + w.armor_point + w.attack * 9.0 * w.defense_attack_share + w.keyword.taunt;
            assert_close(
                unit_worth(&taunt_def, &t_unit, &w, Prices::NONE),
                body - (1.0 - share) * w.armor_point,
                10,
            );
        }
    }

    #[test]
    fn greedy_eval_still_discounts_a_taunt_units_own_taunt_in_defense_position() {
        let defense = board(json!({ "p1": { "field": [{ "def": "core-019", "position": "DEF" }] } }));
        let unit = first_unit(&defense);
        let w = GREEDY_EVAL;
        let body = w.health * 9.0 + w.armor_point + w.attack * 9.0 * w.defense_attack_share + w.keyword.taunt;
        assert_close(
            unit_worth(&defense, &unit, &w, Prices::NONE),
            body - (1.0 - w.position_grants) * (w.keyword.taunt + w.armor_point),
            10,
        );
    }

    #[test]
    fn granted_taunt_unit_in_defense_position_keeps_its_granted_taunt() {
        let defense = board(json!({ "p1": { "field": [{ "def": "core-008", "position": "DEF" }] } }));
        let plain = first_unit(&defense);
        let mut granted = plain.clone();
        granted.granted_keywords.push(Keyword::Taunt);
        let diff = unit_worth(&defense, &granted, &AI_EVAL, Prices::NONE)
            - unit_worth(&defense, &plain, &AI_EVAL, Prices::NONE);
        assert_close(diff, (1.0 - AI_EVAL.position_grants) * AI_EVAL.keyword.taunt, 10);
        assert!(diff > 0.0);
    }

    fn duelist() -> ((GameState, CardInstance), (GameState, CardInstance)) {
        let attack = board(json!({ "p1": { "field": ["core-045"] } }));
        let defense = board(json!({ "p1": { "field": [{ "def": "core-045", "position": "DEF" }] } }));
        let (atk, def) = (first_unit(&attack), first_unit(&defense));
        ((attack, atk), (defense, def))
    }

    fn enemy_duelist_in_defense() -> GameState {
        board(json!({ "p1": {}, "p2": { "field": [{ "def": "core-045", "position": "DEF" }] } }))
    }

    #[test]
    fn a_deft_unit_in_defense_position_keeps_its_whole_attack_and_differs_only_by_the_position_grants() {
        let ((attack, atk), (defense, def)) = duelist();
        assert_close(
            unit_worth(&defense, &def, &AI_EVAL, Prices::NONE)
                - unit_worth(&attack, &atk, &AI_EVAL, Prices::NONE),
            AI_EVAL.position_grants * (AI_EVAL.keyword.taunt + AI_EVAL.armor_point),
            10,
        );
    }

    #[test]
    fn greedy_eval_still_reads_a_deft_unit_in_defense_position_as_one_that_cannot_attack() {
        let ((attack, atk), (defense, def)) = duelist();
        let w = GREEDY_EVAL;
        assert_close(
            unit_worth(&attack, &atk, &w, Prices::NONE) - unit_worth(&defense, &def, &w, Prices::NONE),
            (1.0 - w.defense_attack_share) * w.attack * 4.0
                - w.position_grants * (w.keyword.taunt + w.armor_point),
            10,
        );
        let state = enemy_duelist_in_defense();
        assert_eq!(face_threat_with(&state, PlayerId::P2, &w), 0);
        assert_eq!(face_threat_with(&state, PlayerId::P2, &AI_EVAL), 4);
    }

    #[test]
    fn deft_defense_attacks_moves_the_score_by_the_threat_and_the_attack_share_it_counts() {
        let state = enemy_duelist_in_defense();
        let mut off = AI_EVAL;
        off.deft_defense_attacks = false;
        assert_close(
            evaluate(&state, AI, NextSwing::Enemy, &off) - evaluate(&state, AI, NextSwing::Enemy, &AI_EVAL),
            AI_EVAL.threat_per_damage * 4.0 + (1.0 - AI_EVAL.defense_attack_share) * AI_EVAL.attack * 4.0,
            10,
        );
    }
}

mod face_threat_b13 {
    use super::*;

    fn enemy() -> Value {
        json!(["core-011", "core-025"])
    }

    #[test]
    fn b13_sums_the_enemys_attackers_into_our_face_when_nothing_blocks() {
        assert_eq!(
            face_threat(
                &board(json!({ "p1": {}, "p2": { "field": enemy() } })),
                PlayerId::P2
            ),
            10
        );
        assert_eq!(
            face_threat(&board(json!({ "p1": {}, "p2": {} })), PlayerId::P2),
            0
        );
    }

    /// The 3 wears the Armor to 1 (R5183000), so the 7 meets 1: 1 + 6 = 7, as the engine deals.
    /// `GREEDY_EVAL`, reading no wear, sets each against the whole 2: 6 (R5228000).
    #[test]
    fn b13_hero_armor_is_subtracted_from_each_hit_not_from_the_total() {
        let state = board(json!({ "p1": { "armor": 2 }, "p2": { "field": enemy() } }));
        assert_eq!(face_threat(&state, PlayerId::P2), 7);
        assert_eq!(face_threat_with(&state, PlayerId::P2, &GREEDY_EVAL), 6);
    }

    #[test]
    fn b13_a_unit_in_defense_position_is_not_an_attacker() {
        let state = board(
            json!({ "p1": {}, "p2": { "field": ["core-011", { "def": "core-020", "position": "DEF" }] } }),
        );
        assert_eq!(face_threat(&state, PlayerId::P2), 3);
    }

    #[test]
    fn a_deft_unit_in_defense_position_is_an_attacker_and_one_without_deft_is_not() {
        // R49: Deft Duelist (4 attack) switches to Attack and still swings; Mr. Vanilla (4) cannot.
        let deft = board(json!({ "p1": {}, "p2": { "field": [{ "def": "core-045", "position": "DEF" }] } }));
        assert_eq!(face_threat(&deft, PlayerId::P2), 4);
        let vanilla =
            board(json!({ "p1": {}, "p2": { "field": [{ "def": "core-008", "position": "DEF" }] } }));
        assert_eq!(face_threat(&vanilla, PlayerId::P2), 0);
    }

    #[test]
    fn b13_a_big_taunt_soaks_up_every_attacker_that_its_health_covers_smallest_first() {
        assert_eq!(
            face_threat(
                &board(json!({ "p1": { "field": ["core-019"] }, "p2": { "field": enemy() } })),
                PlayerId::P2
            ),
            0
        );
    }

    #[test]
    fn b13_a_small_taunt_with_divine_shield_soaks_the_smallest_attacker_plus_one_more_and_the_rest_get_through()
     {
        let state = board(
            json!({ "p1": { "field": ["core-056"] }, "p2": { "field": ["core-011", "core-008", "core-025"] } }),
        );
        assert_eq!(face_threat(&state, PlayerId::P2), 7);
    }

    #[test]
    fn b13_attack_is_read_through_the_layers_a_0_attack_unit_threatens_nothing_and_its_aura_drains_the_rest()
    {
        // #65.1 Spikey Pillow (0/2, "your units have −2 attack") beside Tempo Timmy (3): only 1 gets through.
        let state = board(json!({ "p1": {}, "p2": { "field": ["core-065-1", "core-011"] } }));
        assert_eq!(face_threat(&state, PlayerId::P2), 1);
        assert_eq!(
            face_threat(
                &board(json!({ "p1": {}, "p2": { "field": ["core-065-1"] } })),
                PlayerId::P2
            ),
            0
        );
    }

    #[test]
    fn b13_the_anti_oneshot_cap_applies_to_each_hit_not_to_the_total() {
        // #73 Anti-oneshot Armor caps each hit on p1's hero at 4 (#2657): 7 becomes 4.
        let state = board(json!({ "p1": { "backrow": ["core-073"] }, "p2": { "field": enemy() } }));
        assert_eq!(face_threat(&state, PlayerId::P2), 7);
    }

    #[test]
    fn b13_a_windfury_unit_threatens_each_of_its_two_attacks() {
        // R636: Windfurious Prime (5 attack, Windfury) swings twice, so against 9 health it is lethal.
        let state = board(json!({ "p1": { "health": 9 }, "p2": { "field": ["meditative-091-1"] } }));
        assert_eq!(face_threat(&state, PlayerId::P2), 10);
    }

    #[test]
    fn b13_our_own_boards_threat_is_read_the_same_way_in_the_other_direction() {
        let state = board(json!({ "p1": { "field": enemy() }, "p2": {} }));
        assert_eq!(face_threat(&state, AI), 10);
        assert_eq!(face_threat(&state, PlayerId::P2), 0);
    }
}

mod r1224_r1225_credit_line {
    use super::*;

    const JLARNA: &str = "meditative-089";

    fn indebted(base: &GameState, owed: Vec<i32>) -> GameState {
        let mut out = clone(base);
        out.players[AI].owed_instalments = if owed.is_empty() { None } else { Some(owed) };
        out
    }

    #[test]
    fn r1224_owed_instalments_lower_the_score() {
        let plain = board(base());
        let owed = indebted(&plain, vec![1, 1]);
        assert!(eval(&owed, AI) < eval(&plain, AI));
        let expected = AI_EVAL.owed_mana * 2.0;
        assert_close(eval(&plain, AI) - eval(&owed, AI), expected, 9);
    }

    #[test]
    fn r1225_an_unused_base_jlarna_is_worth_nothing_on_its_turn() {
        let bare = board(json!({ "active": "p1", "p1": {}, "p2": {} }));
        let mut held = board(json!({
            "active": "p1",
            "p1": { "backrow": [JLARNA] },
            "p2": {},
        }));
        assert_eq!(held.players[AI].turn_log.mana_borrowed, None);
        assert_eq!(eval(&held, AI), eval(&bare, AI));
        held.players[AI].turn_log.mana_borrowed = Some(1);
        assert!(eval(&held, AI) > eval(&bare, AI));
    }

    #[test]
    fn r1225_a_redacted_face_down_card_lapses_nothing_on_its_controllers_turn() {
        // Core #41 Sheepish face-down: R185's redaction leaves a placeholder with no text, so no credit line.
        let state = board(json!({ "active": "p1", "p1": { "backrow": ["core-041"] }, "p2": {} }));
        let seen = redact(&state, HUMAN);
        let placeholder = seen.players[AI].backrow[0]
            .as_ref()
            .expect("the face-down card stays in its zone");
        assert_eq!(placeholder.def_id, HIDDEN_DEF_ID);
        assert_eq!(jackioh_engine::credit_lapsing(&seen, AI), Vec::<String>::new());
        assert!(eval(&seen, HUMAN).is_finite());
    }
}

mod duos_life_r964000 {
    use super::*;
    use jackioh_ai::{EvalWeights, evaluate_priced, starting_life};
    use jackioh_engine::testkit::{DUOS_OWN_HEALTH, DUOS_POOL_HEALTH, DuosLife};

    const PROBE: f64 = 1000.0;
    const CLOSING_TURN: i32 = 20;

    /// `state` with `player` a Duos seat at `own` HP, pool `pool`/`cap`; spent, it reads the pool (§13.4).
    fn in_duos(state: &GameState, player: PlayerId, own: i32, pool: i32, cap: i32, spent: bool) -> GameState {
        let mut out = clone(state);
        out.players[player].hero.health = if spent { pool } else { own };
        out.players[player].duos = Some(DuosLife {
            pool,
            pool_cap: cap,
            spent,
            own_start: None,
        });
        out
    }

    fn counts(state: &GameState, probe: fn(&mut EvalWeights)) -> bool {
        let mut probed = AI_EVAL;
        probe(&mut probed);
        evaluate(state, AI, NextSwing::Enemy, &probed) != eval(state, AI)
    }

    fn lethal_threat(state: &GameState) -> bool {
        counts(state, |w| w.lethal_threat += PROBE)
    }

    fn lethal_pressure(state: &GameState) -> bool {
        counts(state, |w| w.lethal_pressure += PROBE)
    }

    fn closing(state: &GameState) -> bool {
        counts(state, |w| w.closing_weight += PROBE)
    }

    fn board_of_25() -> Value {
        json!({ "field": ["core-025", "core-025", "core-025", "core-008"] })
    }

    #[test]
    fn r964000_an_unspent_seat_at_20_own_hp_and_a_20_pool_is_not_under_lethal_threat_from_25() {
        let state = board(json!({ "p2": board_of_25() }));
        assert_eq!(face_threat(&state, HUMAN), 25);
        assert!(
            !lethal_threat(&in_duos(&state, AI, 20, 20, 20, false)),
            "20 + 20 is 40"
        );
        assert!(!lethal_threat(&state), "a 1v1 hero at {HERO_HEALTH}");
        assert!(
            lethal_threat(&in_duos(&state, AI, 5, 20, 20, false)),
            "5 + 20 is 25"
        );
        assert!(
            lethal_threat(&in_duos(&state, AI, 20, 20, 20, true)),
            "spent: the pool alone"
        );
        assert!(lethal_threat(&with_health(&state, AI, 20)), "a 1v1 hero at 20");
    }

    #[test]
    fn r964000_lethal_pressure_counts_the_enemy_teams_pool() {
        let state = board(json!({ "p1": board_of_25() }));
        assert_eq!(face_threat(&state, AI), 25);
        assert!(!lethal_pressure(&in_duos(&state, HUMAN, 20, 20, 20, false)));
        assert!(lethal_pressure(&in_duos(&state, HUMAN, 20, 20, 20, true)));
        assert!(lethal_pressure(&with_health(&state, HUMAN, 20)));
    }

    #[test]
    fn r964000_closing_reads_no_damage_on_a_duos_opponent_at_its_starting_life() {
        let state = board(json!({ "turn": CLOSING_TURN }));
        assert!(!closing(&state), "a 1v1 hero at {HERO_HEALTH}");
        assert!(!closing(&in_duos(&state, HUMAN, DUOS_OWN_HEALTH, 20, 20, false)));
        assert!(closing(&in_duos(&state, HUMAN, DUOS_OWN_HEALTH, 15, 20, false)));
        assert!(closing(&with_health(&state, HUMAN, 20)));
    }

    #[test]
    fn r964000_more_pool_is_strictly_better_for_the_seat_and_strictly_worse_on_the_enemy() {
        let state = board(base());
        for pool in 1..DUOS_POOL_HEALTH {
            let (less, more) = (pool, pool + 1);
            assert!(
                eval(&in_duos(&state, AI, 20, more, 20, false), AI)
                    > eval(&in_duos(&state, AI, 20, less, 20, false), AI),
                "own pool {more} over {less}"
            );
            assert!(
                eval(&in_duos(&state, HUMAN, 20, more, 20, false), AI)
                    < eval(&in_duos(&state, HUMAN, 20, less, 20, false), AI),
                "enemy pool {more} under {less}"
            );
        }
    }

    #[test]
    fn r964000_starting_life_is_hero_health_in_1v1_and_own_hp_plus_the_pool_cap_in_duos() {
        let state = board(base());
        assert_eq!(starting_life(&state, AI), HERO_HEALTH);
        let duos = in_duos(&state, AI, 20, 7, 30, false);
        assert_eq!(starting_life(&duos, AI), DUOS_OWN_HEALTH + 30);
        assert_eq!(starting_life(&duos, HUMAN), HERO_HEALTH);
    }

    /// R4188000: prices carrying a pool's coming loss of 1, read for `seat`.
    fn loss_of_one(seat: PlayerId) -> Prices {
        Prices {
            pool_loss: Some((seat, 1)),
            ..Prices::default()
        }
    }

    fn lethal_threat_priced(state: &GameState, prices: &Prices) -> bool {
        let mut probed = AI_EVAL;
        probed.lethal_threat += PROBE;
        evaluate_priced(state, AI, NextSwing::Enemy, &probed, prices)
            != evaluate_priced(state, AI, NextSwing::Enemy, &AI_EVAL, prices)
    }

    #[test]
    fn r4188000_the_threat_term_reads_the_seats_life_less_the_pools_coming_loss() {
        let state = in_duos(&board(json!({ "p2": board_of_25() })), AI, 6, 20, 20, false);
        assert_eq!(face_threat(&state, HUMAN), 25);
        assert!(
            lethal_threat_priced(&state, &loss_of_one(AI)),
            "6 + 20 less 1 is 25"
        );
        assert!(!lethal_threat_priced(&state, Prices::NONE), "6 + 20 is 26");
        assert!(
            !lethal_threat_priced(&state, &loss_of_one(HUMAN)),
            "a loss read for the other seat is not the AI's"
        );
        let score = |state: &GameState, prices: &Prices| {
            evaluate_priced(state, AI, NextSwing::Enemy, &AI_EVAL, prices)
        };
        assert_eq!(score(&state, &loss_of_one(HUMAN)), score(&state, Prices::NONE));
        let calm = in_duos(&board(base()), AI, 6, 20, 20, false);
        assert_eq!(
            score(&calm, &loss_of_one(AI)),
            score(&calm, Prices::NONE),
            "short of lethal the loss moves nothing: the threat is per point of damage"
        );
    }
}

mod banked_state_1086 {
    use super::*;

    use jackioh_ai::EvalWeights;
    use jackioh_engine::config::CALL_TO_CHAOS_RADIANT_EFFECTS;
    use jackioh_engine::testkit::{JADE_ASCEND_AT, JADE_BEAUTY_AT, Scenario, active_units_of, card_metrics};

    const JADE: &str = "meditative-039-2"; // (0) Spell token: add 1 to your Jade Counter, gain 1 mana
    const BEAUTY: &str = "meditative-039-5"; // the 20/20 the counter's fifth step summons (R962)
    const KPOP: &str = "core-050"; // (2) Unit 1/1, Cry: Allure an enemy permanent (R437's mark)
    const FULLSEND: &str = "core-078"; // (4) Spell: end of turn, exile your hand (an unmarked delayed effect)
    const RIFT: &str = "meditative-019-1"; // (0) Spell token: take an extra turn after this one (R846)
    const VANILLA: &str = "core-008";
    const PUNISH: &str = "classic-020"; // Field Spell: Activate, a Unit is destroyed at your next turn's start
    const DOOM: &str = "destroy a Unit at the start of your next turn";
    const ROCK: &str = "core-066"; // Unit 10/10 Indestructible

    fn at_jade(state: &GameState, jade: i32) -> GameState {
        let mut out = clone(state);
        out.players[AI].jade = if jade == 0 { None } else { Some(jade) };
        out
    }

    fn jade_board() -> Scenario {
        register_cards();
        scenario(json!({
            "seed": "evaluate-banked",
            "p1": { "hand": [JADE, VANILLA] },
            "p2": { "hand": [VANILLA], "field": [VANILLA] },
        }))
    }

    fn jade_play_gain(from: i32) -> (f64, GameState) {
        let mut s = jade_board();
        s.state_mut().players[AI].jade = if from == 0 { None } else { Some(from) };
        let before = s.state().clone();
        s.play(JADE, json!({}));
        let after = s.state().clone();
        (eval(&after, AI) - eval(&before, AI), after)
    }

    #[test]
    fn r962_each_jade_step_toward_the_summon_raises_the_score_and_four_are_worth_more_than_a_card() {
        let plain = jade_board().state().clone();
        let mut last = eval(&plain, AI);
        for jade in 1..JADE_BEAUTY_AT {
            let now = eval(&at_jade(&plain, jade), AI);
            assert!(now > last, "jade {jade}: {now} is not above {last}");
            last = now;
        }
        let banked = eval(&at_jade(&plain, JADE_BEAUTY_AT - 1), AI) - eval(&plain, AI);
        assert_close(banked, f64::from(JADE_BEAUTY_AT - 1) * AI_EVAL.jade_step, 9);
        assert!(
            banked > AI_EVAL.hand_card,
            "four steps {banked} are not worth more than a card"
        );
        let mut theirs = clone(&plain);
        theirs.players[HUMAN].jade = Some(JADE_BEAUTY_AT - 1);
        assert!(eval(&theirs, AI) < eval(&plain, AI));
    }

    #[test]
    fn r962_the_jade_that_crosses_the_threshold_is_the_sharpest_step_the_counter_takes() {
        let (crossing, after) = jade_play_gain(JADE_BEAUTY_AT - 1);
        assert!(
            active_units_of(&after, AI)
                .iter()
                .any(|unit| unit.def_id == BEAUTY),
            "setup: the fifth step should summon a Jade Beauty"
        );
        for from in 0..JADE_BEAUTY_AT - 1 {
            let (step, _) = jade_play_gain(from);
            assert!(
                crossing > step,
                "{from} -> {}: {step} is not below the crossing's {crossing}",
                from + 1
            );
        }
    }

    #[test]
    fn r962_past_the_summon_the_steps_count_toward_the_ascension_and_none_past_it() {
        let plain = jade_board().state().clone();
        let five = eval(&at_jade(&plain, JADE_BEAUTY_AT), AI);
        assert_close(eval(&plain, AI), five, 9);
        assert_close(
            eval(&at_jade(&plain, JADE_ASCEND_AT - 1), AI) - five,
            f64::from(JADE_ASCEND_AT - 1 - JADE_BEAUTY_AT) * AI_EVAL.jade_step,
            9,
        );
        assert_close(eval(&at_jade(&plain, JADE_ASCEND_AT), AI), eval(&plain, AI), 9);
        assert_close(
            eval(&at_jade(&plain, JADE_ASCEND_AT + 2), AI),
            eval(&plain, AI),
            9,
        );
    }

    #[test]
    fn r437_a_k_pop_fanatics_pending_allure_banks_a_share_of_the_marked_unit() {
        register_cards();
        let mut s = scenario(json!({
            "seed": "evaluate-banked",
            "p1": { "hand": [KPOP, VANILLA] },
            "p2": { "hand": [VANILLA], "field": [{ "def": VANILLA, "lane": 2 }] },
        }));
        let prey = s.unit(HUMAN, 2).expect("setup: p2 should hold the 4/4 in lane 2");
        s.play(
            KPOP,
            json!({ "targets": [{ "pick": "instance", "instanceId": prey.id }] }),
        );
        let armed = s.state().clone();
        assert_eq!(armed.delayed.len(), 1, "setup: the Allure should wait");
        assert!(
            armed
                .marks
                .as_ref()
                .is_some_and(|marks| marks.iter().any(|mark| mark.instance_id == prey.id))
        );
        let mut bare = clone(&armed);
        bare.delayed.clear();
        bare.marks = None;

        assert!(eval(&armed, AI) > eval(&bare, AI));
        let live = s.unit(HUMAN, 2).expect("the 4/4 is still p2's until the steal");
        assert_close(
            eval(&armed, AI) - eval(&bare, AI),
            AI_EVAL.allured_share * unit_worth(&armed, &live, &AI_EVAL, Prices::NONE),
            9,
        );
        assert!(eval(&armed, HUMAN) < eval(&bare, HUMAN));
    }

    /// The Power to Punish's delayed destroy aimed at p2's `def` in lane 2: armed, same without it, marked
    /// unit.
    fn punished(def: &str) -> (GameState, GameState, CardInstance) {
        register_cards();
        let mut s = scenario(json!({
            "seed": "evaluate-banked",
            "p1": { "hand": [VANILLA], "backrow": [PUNISH] },
            "p2": { "hand": [VANILLA], "field": [{ "def": def, "lane": 2 }] },
        }));
        let prey = s
            .unit(HUMAN, 2)
            .expect("setup: p2 should hold the unit in lane 2");
        s.activate(
            PUNISH,
            json!({ "modes": [DOOM], "targets": [{ "pick": "instance", "instanceId": prey.id }] }),
        );
        let armed = s.state().clone();
        assert!(
            armed
                .marks
                .as_ref()
                .is_some_and(|marks| marks.iter().any(|mark| mark.instance_id == prey.id)),
            "setup: the doomed unit should wear the red mark"
        );
        let mut bare = clone(&armed);
        bare.delayed.clear();
        bare.marks = None;
        let live = s
            .unit(HUMAN, 2)
            .expect("the unit is still on the field until the destroy");
        (armed, bare, live)
    }

    #[test]
    fn r437_the_power_to_punishs_pending_destroy_banks_a_share_of_the_marked_unit() {
        let (armed, bare, live) = punished(VANILLA);
        assert_close(
            eval(&armed, AI) - eval(&bare, AI),
            AI_EVAL.marked_share * unit_worth(&armed, &live, &AI_EVAL, Prices::NONE),
            9,
        );
        assert!(eval(&armed, HUMAN) < eval(&bare, HUMAN));
    }

    #[test]
    fn r46_a_pending_destroy_marked_on_an_indestructible_unit_banks_nothing() {
        let (armed, bare, _) = punished(ROCK);
        assert_eq!(eval(&armed, AI), eval(&bare, AI));
        assert_eq!(eval(&armed, HUMAN), eval(&bare, HUMAN));
    }

    #[test]
    fn r437_a_delayed_effect_that_marks_nothing_adds_nothing() {
        register_cards();
        let mut s = scenario(json!({
            "seed": "evaluate-banked",
            "p1": { "hand": [FULLSEND, VANILLA] },
            "p2": { "hand": [VANILLA] },
        }));
        s.play(FULLSEND, json!({}));
        let armed = s.state().clone();
        assert!(
            !armed.delayed.is_empty(),
            "setup: /fullsend's exile should wait for the end of turn"
        );
        let mut bare = clone(&armed);
        bare.delayed.clear();
        assert_eq!(eval(&armed, AI), eval(&bare, AI));
    }

    #[test]
    fn r846_an_extra_turn_in_the_bank_is_worth_ai_eval_extra_turn() {
        register_cards();
        let mut s = scenario(json!({
            "seed": "evaluate-banked",
            "p1": { "hand": [RIFT, VANILLA] },
            "p2": { "hand": [VANILLA] },
        }));
        s.play(RIFT, json!({}));
        let owed = s.state().clone();
        assert_eq!(
            owed.players[AI].extra_turns,
            Some(1),
            "setup: the Rift should owe a turn"
        );
        let mut none = clone(&owed);
        none.players[AI].extra_turns = None;
        assert_close(eval(&owed, AI) - eval(&none, AI), AI_EVAL.extra_turn, 9);
        assert!(eval(&owed, HUMAN) < eval(&none, HUMAN));
    }

    /// #1886: S #4.3 Event Horizon and S #4.1 Farewell, (4) Terminus Spells Olivian Expanse offers.
    const EVENT_HORIZON: &str = "stinkyscape-004-3";
    const FAREWELL: &str = "stinkyscape-004-1";
    const LAST_WORD: &str = "stinkyscape-004-4";

    #[test]
    fn r846_a_card_that_owes_an_extra_turn_counts_its_share_in_hand() {
        let turn = board(json!({ "p1": { "hand": [EVENT_HORIZON] }, "p2": { "hand": [VANILLA] } }));
        let plain = board(json!({ "p1": { "hand": [FAREWELL] }, "p2": { "hand": [VANILLA] } }));
        assert_close(
            eval(&turn, AI) - eval(&plain, AI),
            AI_EVAL.extra_turn_in_hand * AI_EVAL.extra_turn,
            9,
        );
        let theirs = board(json!({ "p1": { "hand": [VANILLA] }, "p2": { "hand": [EVENT_HORIZON] } }));
        let ours = board(json!({ "p1": { "hand": [VANILLA] }, "p2": { "hand": [FAREWELL] } }));
        assert_eq!(eval(&theirs, AI), eval(&ours, AI));
    }

    #[test]
    fn r846_every_card_priced_as_an_extra_turn_owes_one_when_cast() {
        register_cards();
        let cards = card_metrics().extra_turn_cards;
        assert!(
            !cards.is_empty(),
            "setup: the build finds the cards that owe an extra turn"
        );
        for &card in cards {
            let def = registered_catalog()[card].clone();
            let mut s = scenario(json!({
                "seed": "evaluate-extra-turn-cards",
                "p1": { "mana": 10, "hand": [card, VANILLA] },
                "p2": { "hand": [VANILLA] },
            }));
            if def.type_ == CardType::Trap {
                continue;
            }
            s.play(card, json!({}));
            assert!(
                s.state().players[AI].extra_turns.unwrap_or(0) >= 1,
                "{card}: priced as an extra turn, but its cast owes none"
            );
        }
    }

    /// #3116: the hand price reads the build's list (`jackioh_engine::is_extra_turn_card`), a Trap on its
    /// reveal (S #4.4 Last Word) included; any other card counts none.
    #[test]
    fn r846_every_card_the_build_finds_owing_an_extra_turn_counts_its_share_in_hand() {
        register_cards();
        let unpriced = EvalWeights {
            extra_turn_in_hand: 0.0,
            ..AI_EVAL
        };
        let share = |card: &str| {
            let s = board(json!({ "p1": { "hand": [card] }, "p2": { "hand": [VANILLA] } }));
            eval(&s, AI) - evaluate(&s, AI, NextSwing::Enemy, &unpriced)
        };
        let cards = card_metrics().extra_turn_cards;
        for card in [RIFT, EVENT_HORIZON, LAST_WORD] {
            assert!(cards.contains(&card), "{card}: its script owes an extra turn");
        }
        for &card in cards {
            assert_close(share(card), AI_EVAL.extra_turn_in_hand * AI_EVAL.extra_turn, 9);
        }
        for card in [VANILLA, FAREWELL] {
            assert_eq!(share(card), 0.0, "{card}: owes no extra turn");
        }
    }

    /// R9157000: fused into, it still owes its turn; fused into another card, that card is no extra-turn card.
    #[test]
    fn r9157000_an_extra_turn_card_with_a_card_fused_in_counts_its_share_in_hand() {
        register_cards();
        let unpriced = EvalWeights {
            extra_turn_in_hand: 0.0,
            ..AI_EVAL
        };
        let share = |card: &str, food: &str| {
            let mut s = scenario(json!({
                "seed": "evaluate-fused-turn",
                "p1": { "hand": [card] },
                "p2": { "hand": [VANILLA] },
            }));
            assert_ne!(s.fuse_in(card, food).def_id, card);
            eval(s.state(), AI) - evaluate(s.state(), AI, NextSwing::Enemy, &unpriced)
        };
        assert_close(
            share(EVENT_HORIZON, FAREWELL),
            AI_EVAL.extra_turn_in_hand * AI_EVAL.extra_turn,
            9,
        );
        assert_eq!(share(FAREWELL, EVENT_HORIZON), 0.0);
    }

    #[test]
    fn banked_anomaly_misses_are_worth_ai_eval_anomaly_miss_each_on_the_own_side_only() {
        let plain = board(json!({ "p1": { "hand": [VANILLA] }, "p2": { "hand": [VANILLA] } }));
        let mut banked = clone(&plain);
        banked.players[AI].anomaly_misses = Some(3);
        assert_close(
            eval(&banked, AI) - eval(&plain, AI),
            3.0 * AI_EVAL.anomaly_miss,
            9,
        );
        let mut theirs = clone(&plain);
        theirs.players[HUMAN].anomaly_misses = Some(3);
        assert_eq!(eval(&theirs, AI), eval(&plain, AI));
        let greedy = |state: &GameState| evaluate(state, AI, NextSwing::Enemy, &GREEDY_EVAL);
        assert_eq!(greedy(&banked), greedy(&plain));
        let turn = board(json!({ "p1": { "hand": [EVENT_HORIZON] }, "p2": { "hand": [VANILLA] } }));
        let farewell = board(json!({ "p1": { "hand": [FAREWELL] }, "p2": { "hand": [VANILLA] } }));
        assert_eq!(greedy(&turn), greedy(&farewell));
    }

    /// #1886: Core #95 Call to Chaos (4), whose Radiant face rolls three effects (R423); Core #78 /fullsend.
    const CHAOS: &str = "core-095";

    #[test]
    fn a_radiant_call_to_chaos_in_hand_counts_its_extra_effects_at_the_base_faces_price() {
        let radiant = |card: &str| {
            board(
                json!({ "p1": { "hand": [{ "def": card, "radiant": true }] }, "p2": { "hand": [VANILLA] } }),
            )
        };
        let base = |card: &str| board(json!({ "p1": { "hand": [card] }, "p2": { "hand": [VANILLA] } }));
        let extra = AI_EVAL.radiant_chaos_effect
            * f64::from(CALL_TO_CHAOS_RADIANT_EFFECTS - 1)
            * AI_EVAL.hand_per_cost
            * 5.0;
        assert!(
            extra > AI_EVAL.radiant_in_hand,
            "setup: the reading should beat the flat price"
        );
        assert_close(eval(&radiant(CHAOS), AI) - eval(&base(CHAOS), AI), extra, 9);
        assert_close(
            eval(&radiant(FULLSEND), AI) - eval(&base(FULLSEND), AI),
            AI_EVAL.radiant_in_hand,
            9,
        );
        let greedy = |state: &GameState| evaluate(state, AI, NextSwing::Enemy, &GREEDY_EVAL);
        assert_close(
            greedy(&radiant(CHAOS)) - greedy(&base(CHAOS)),
            GREEDY_EVAL.radiant_in_hand,
            9,
        );
    }

    #[test]
    fn r637_a_temporary_hand_card_is_worth_less_than_the_same_card_kept() {
        let kept = board(json!({ "p1": { "hand": [VANILLA] }, "p2": { "hand": [VANILLA] } }));
        let empty = board(json!({ "p1": {}, "p2": { "hand": [VANILLA] } }));
        let mut temporary = clone(&kept);
        temporary.players[AI].hand[0]
            .granted_keywords
            .push(Keyword::TEMPORARY);
        assert!(eval(&temporary, AI) < eval(&kept, AI));
        assert_close(
            eval(&kept, AI) - eval(&temporary, AI),
            AI_EVAL.temporary_discount * (eval(&kept, AI) - eval(&empty, AI)),
            9,
        );
        let mut theirs = clone(&kept);
        theirs.players[HUMAN].hand[0]
            .granted_keywords
            .push(Keyword::TEMPORARY);
        assert_eq!(eval(&theirs, AI), eval(&kept, AI));
    }

    #[test]
    fn r9686000_a_bound_hand_card_is_worth_less_for_each_turn_left() {
        let free = board(json!({ "p1": { "hand": [VANILLA] }, "p2": { "hand": [VANILLA] } }));
        let empty = board(json!({ "p1": {}, "p2": { "hand": [VANILLA] } }));
        let whole = eval(&free, AI) - eval(&empty, AI);
        for turns in 1..=2 {
            let mut bound = clone(&free);
            bound.players[AI].hand[0].enchantments = Some(vec![Enchantment::Bind { turns }]);
            assert_close(
                eval(&free, AI) - eval(&bound, AI),
                AI_BOUND_TURN_DISCOUNT * f64::from(turns) * whole,
                9,
            );
        }
    }

    #[test]
    fn greedy_eval_gives_every_banked_term_nothing() {
        let greedy = |state: &GameState| evaluate(state, AI, NextSwing::Enemy, &GREEDY_EVAL);
        let plain = jade_board().state().clone();
        assert_eq!(greedy(&at_jade(&plain, JADE_BEAUTY_AT - 1)), greedy(&plain));
        let mut owed = clone(&plain);
        owed.players[AI].extra_turns = Some(1);
        assert_eq!(greedy(&owed), greedy(&plain));
        let mut temporary = clone(&plain);
        temporary.players[AI].hand[1]
            .granted_keywords
            .push(Keyword::TEMPORARY);
        assert_eq!(greedy(&temporary), greedy(&plain));
    }
}

mod hand_faces_1143 {
    use super::*;

    use jackioh_engine::testkit::AttackHealth;

    const BIG: &str = "core-025"; // (4) Unit 7/7 Armor 7, Radiant 14/14 Armor 7, Reborn
    const LAR: &str = "classicplus-076"; // (1) Unit 1/1, Radiant 2/2: Brother Lar
    const VANILLA: &str = "core-008";
    const STOCKPILE: &str = "core-005"; // (1) Spell on both faces

    fn hands() -> GameState {
        board(json!({ "p1": { "hand": [BIG, LAR, STOCKPILE] }, "p2": { "hand": [BIG, LAR, STOCKPILE] } }))
    }

    /// `state` with `player`'s hand card at `index` made Radiant (R74).
    fn radiant(state: &GameState, player: PlayerId, index: usize) -> GameState {
        let mut out = clone(state);
        out.players[player].hand[index].radiant = true;
        out
    }

    fn buffed(state: &GameState, player: PlayerId, index: usize, buffs: AttackHealth) -> GameState {
        let mut out = clone(state);
        out.players[player].hand[index].buffs = buffs;
        out
    }

    #[test]
    fn a_radiant_hand_unit_outscores_itself_un_radiant_by_more_the_more_its_radiant_face_adds() {
        let plain = hands();
        let gain = |index: usize| eval(&radiant(&plain, AI, index), AI) - eval(&plain, AI);
        let (big, lar, spell) = (gain(0), gain(1), gain(2));
        assert!(
            lar > AI_EVAL.radiant_in_hand,
            "Brother Lar's 2/2 {lar} is not above the flat bonus"
        );
        assert!(big > lar, "the 14/14's {big} is not above Brother Lar's {lar}");
        assert_close(
            big,
            AI_EVAL.radiant_in_hand
                + AI_EVAL.radiant_face_share
                    * (7.0 * AI_EVAL.attack + 7.0 * AI_EVAL.health + AI_EVAL.keyword.reborn),
            9,
        );
        assert_close(spell, AI_EVAL.radiant_in_hand, 9);
    }

    #[test]
    fn a_buffed_hand_unit_outscores_itself_unbuffed_by_its_buffs_worth_at_the_share() {
        let plain = board(json!({ "p1": { "hand": [VANILLA] }, "p2": { "hand": [VANILLA] } }));
        let buffs = AttackHealth { attack: 2, health: 1 };
        let gain = eval(&buffed(&plain, AI, 0, buffs), AI) - eval(&plain, AI);
        assert!(gain > 0.0, "a +2/+1 hand unit gains {gain}");
        assert_close(
            gain,
            AI_EVAL.radiant_face_share * (2.0 * AI_EVAL.attack + AI_EVAL.health),
            9,
        );
    }

    #[test]
    fn the_enemys_hidden_hand_scores_the_same_whatever_its_radiant_flags_or_buffs() {
        let plain = hands();
        let buffs = AttackHealth { attack: 2, health: 1 };
        assert_eq!(eval(&radiant(&plain, HUMAN, 0), AI), eval(&plain, AI));
        assert_eq!(eval(&radiant(&plain, HUMAN, 1), AI), eval(&plain, AI));
        assert_eq!(eval(&buffed(&plain, HUMAN, 0, buffs), AI), eval(&plain, AI));
    }

    #[test]
    fn greedy_eval_reads_no_hand_face_a_radiant_hand_unit_keeps_only_the_flat_bonus() {
        let greedy = |state: &GameState| evaluate(state, AI, NextSwing::Enemy, &GREEDY_EVAL);
        let plain = hands();
        let buffs = AttackHealth { attack: 2, health: 1 };
        assert_close(
            greedy(&radiant(&plain, AI, 0)) - greedy(&plain),
            GREEDY_EVAL.radiant_in_hand,
            9,
        );
        assert_eq!(greedy(&buffed(&plain, AI, 0, buffs)), greedy(&plain));
    }
}

mod r844_coming_refreshes_1224 {
    use super::*;
    use jackioh_ai::coming_mana;

    /// `state` with `player`'s next `turns` refreshes lost (R844).
    fn losing(state: &GameState, player: PlayerId, turns: i32) -> GameState {
        let mut out = clone(state);
        let side = &mut out.players[player];
        side.lost_refresh_through = Some(side.turns_started + turns);
        out
    }

    /// `state` with `player`'s next-turn rider at `rider` (§2.3).
    fn riding(state: &GameState, player: PlayerId, rider: i32) -> GameState {
        let mut out = clone(state);
        out.players[player].mana.next_turn_mod = rider;
        out
    }

    fn crystals(state: &GameState, player: PlayerId) -> f64 {
        f64::from(state.players[player].mana.max)
    }

    #[test]
    fn r844_each_refresh_still_to_lose_costs_its_side_lost_refresh_per_crystal_it_would_have_given() {
        let plain = board(base());
        for turns in [1, 2] {
            let lost = losing(&plain, AI, turns);
            let price = AI_EVAL.lost_refresh * f64::from(turns) * crystals(&plain, AI);
            assert!(
                eval(&lost, AI) < eval(&plain, AI),
                "{turns} lost refreshes cost nothing"
            );
            assert_close(eval(&plain, AI) - eval(&lost, AI), price, 9);
            assert_close(eval(&lost, HUMAN) - eval(&plain, HUMAN), price, 9);

            let theirs = losing(&plain, HUMAN, turns);
            let theirs_price = AI_EVAL.lost_refresh * f64::from(turns) * crystals(&plain, HUMAN);
            assert_close(eval(&theirs, AI) - eval(&plain, AI), theirs_price, 9);
            assert_close(eval(&plain, HUMAN) - eval(&theirs, HUMAN), theirs_price, 9);
        }
    }

    #[test]
    fn r844_a_refresh_already_lost_this_turn_is_not_priced_again() {
        let plain = board(base());
        assert_eq!(eval(&losing(&plain, AI, 0), AI), eval(&plain, AI));
    }

    #[test]
    fn r844_a_lost_refresh_takes_the_next_turn_rider_with_it() {
        let plain = board(base());
        let both = riding(&losing(&plain, AI, 1), AI, 2);
        assert_close(
            eval(&plain, AI) - eval(&both, AI),
            AI_EVAL.lost_refresh * (crystals(&plain, AI) + 2.0),
            9,
        );
    }

    #[test]
    fn r844_a_lost_refresh_is_priced_from_the_states_crystals_alike_at_every_tier() {
        let plain = board(base());
        let lost = losing(&plain, AI, 1);
        let mut hard = clone(&lost);
        hard.players[AI].handicap = Some(AI_DIFFICULTY.hard);
        assert_eq!(eval(&hard, AI), eval(&lost, AI));
    }

    #[test]
    fn a_next_turn_rider_moves_its_sides_score_by_next_turn_mana_per_crystal() {
        let plain = board(base());
        for rider in [2, -1] {
            let worth = AI_EVAL.next_turn_mana * f64::from(rider);
            let mine = riding(&plain, AI, rider);
            let theirs = riding(&plain, HUMAN, rider);
            assert_close(eval(&mine, AI) - eval(&plain, AI), worth, 9);
            assert_close(eval(&mine, HUMAN) - eval(&plain, HUMAN), -worth, 9);
            assert_close(eval(&theirs, AI) - eval(&plain, AI), -worth, 9);
            assert_close(eval(&theirs, HUMAN) - eval(&plain, HUMAN), worth, 9);
        }
        assert!(eval(&riding(&plain, AI, 2), AI) > eval(&plain, AI));
        assert!(eval(&riding(&plain, AI, -1), AI) < eval(&plain, AI));
    }

    #[test]
    fn a_next_turn_rider_below_the_crystals_counts_only_down_to_a_refresh_of_0() {
        let plain = board(base());
        assert_close(
            eval(&plain, AI) - eval(&riding(&plain, AI, -10), AI),
            AI_EVAL.next_turn_mana * crystals(&plain, AI),
            9,
        );
    }

    #[test]
    fn r844_coming_mana_is_the_seats_coming_refreshes_less_the_enemys() {
        let plain = board(base());
        assert_eq!(coming_mana(&plain, AI, &AI_EVAL), 0.0);
        let lost = losing(&plain, AI, 1);
        assert_close(
            coming_mana(&lost, AI, &AI_EVAL),
            -AI_EVAL.lost_refresh * crystals(&plain, AI),
            9,
        );
        assert_close(
            coming_mana(&lost, HUMAN, &AI_EVAL),
            AI_EVAL.lost_refresh * crystals(&plain, AI),
            9,
        );
        let hindered = riding(&plain, HUMAN, -1);
        assert_close(coming_mana(&hindered, AI, &AI_EVAL), AI_EVAL.next_turn_mana, 9);
        assert_eq!(coming_mana(&lost, AI, &GREEDY_EVAL), 0.0);
        assert_eq!(coming_mana(&hindered, AI, &GREEDY_EVAL), 0.0);
    }

    #[test]
    fn greedy_eval_prices_no_coming_refresh_and_no_rider() {
        let greedy = |state: &GameState| evaluate(state, AI, NextSwing::Enemy, &GREEDY_EVAL);
        let plain = board(base());
        for changed in [
            losing(&plain, AI, 1),
            losing(&plain, HUMAN, 2),
            riding(&plain, AI, 2),
            riding(&plain, HUMAN, -1),
            riding(&losing(&plain, AI, 1), AI, 2),
        ] {
            assert_eq!(greedy(&changed), greedy(&plain));
        }
    }
}

mod dormant_cards_1506 {
    use super::*;
    use jackioh_ai::{EvalWeights, redact};

    /// The dormant terms on whatever AI_EVAL holds (R3695001): the tests pin the term, not its tuning.
    const DORMANT: EvalWeights = EvalWeights {
        dormant_share: 0.5,
        dormant_card: 1.0,
        ..AI_EVAL
    };

    const ROCK: &str = "core-066"; // Unit 10/10 Indestructible
    const VANILLA: &str = "core-008";
    const TIMMY: &str = "core-011"; // Unit 3/3 Rush, First Strike: every unit pile's top here
    const SHEEPISH: &str = "core-041";
    const PAWN: &str = "core-096";
    const WELL: &str = "core-006"; // Field Spell: every backrow pile's top here

    fn scored(state: &GameState, w: &EvalWeights) -> f64 {
        evaluate(state, AI, NextSwing::Enemy, w)
    }

    fn cut(state: &GameState, player: PlayerId, keep: usize) -> GameState {
        let mut out = clone(state);
        if let Some(pile) = out.players[player].units[0].as_mut() {
            pile.truncate(keep);
        }
        out
    }

    fn bare(state: &GameState) -> GameState {
        let mut out = clone(state);
        for player in [AI, HUMAN] {
            for pile in out.players[player].units.iter_mut().flatten() {
                pile.truncate(1);
            }
            out.players[player].backrow_piles = None;
        }
        out
    }

    #[test]
    fn each_card_dormant_under_an_own_unit_pile_adds_its_share_of_its_unit_worth() {
        let three = board(json!({
            "p1": { "field": [ROCK, { "def": VANILLA, "stack": true }, { "def": TIMMY, "stack": true }] },
            "p2": { "field": [VANILLA] },
        }));
        let two = cut(&three, AI, 2);
        let one = cut(&three, AI, 1);
        let pile = three.players[AI].units[0].clone().unwrap_or_default();
        assert_eq!(pile.len(), 3, "setup: a three-deep pile in lane 1");
        assert!(scored(&three, &DORMANT) > scored(&two, &DORMANT));
        assert!(scored(&two, &DORMANT) > scored(&one, &DORMANT));
        assert_close(
            scored(&two, &DORMANT) - scored(&one, &DORMANT),
            DORMANT.dormant_share * unit_worth(&two, &pile[1], &DORMANT, Prices::NONE),
            9,
        );
        assert_close(
            scored(&three, &DORMANT) - scored(&two, &DORMANT),
            DORMANT.dormant_share * unit_worth(&three, &pile[2], &DORMANT, Prices::NONE),
            9,
        );
    }

    #[test]
    fn the_enemys_dormant_units_count_dormant_card_each_whatever_they_are() {
        let vanilla = board(json!({
            "p1": { "field": [VANILLA] },
            "p2": { "field": [VANILLA, { "def": TIMMY, "stack": true }] },
        }));
        let rock = board(json!({
            "p1": { "field": [VANILLA] },
            "p2": { "field": [ROCK, { "def": TIMMY, "stack": true }] },
        }));
        assert_close(
            scored(&bare(&vanilla), &DORMANT) - scored(&vanilla, &DORMANT),
            DORMANT.dormant_card,
            9,
        );
        assert_eq!(scored(&rock, &DORMANT), scored(&vanilla, &DORMANT));
    }

    #[test]
    fn a_card_dormant_under_a_backrow_pile_counts_dormant_card_on_either_side_whatever_it_is() {
        let own = board(json!({
            "p1": { "backrow": [SHEEPISH, { "def": WELL, "stack": true }] },
            "p2": { "field": [VANILLA] },
        }));
        assert_close(
            scored(&own, &DORMANT) - scored(&bare(&own), &DORMANT),
            DORMANT.dormant_card,
            9,
        );
        let sheepish = board(json!({
            "p1": { "field": [VANILLA] },
            "p2": { "backrow": [SHEEPISH, { "def": WELL, "stack": true }] },
        }));
        let pawn = board(json!({
            "p1": { "field": [VANILLA] },
            "p2": { "backrow": [PAWN, { "def": WELL, "stack": true }] },
        }));
        assert_close(
            scored(&bare(&sheepish), &DORMANT) - scored(&sheepish, &DORMANT),
            DORMANT.dormant_card,
            9,
        );
        assert_eq!(scored(&pawn, &DORMANT), scored(&sheepish, &DORMANT));
        // R447: the seat's view holds a placeholder beneath and scores alike.
        assert_eq!(
            scored(&redact(&sheepish, AI), &DORMANT),
            scored(&sheepish, &DORMANT)
        );
    }

    #[test]
    fn greedy_eval_counts_no_dormant_card() {
        let piled = board(json!({
            "p1": {
                "field": [VANILLA, { "def": TIMMY, "stack": true }],
                "backrow": [SHEEPISH, { "def": WELL, "stack": true }],
            },
            "p2": {
                "field": [VANILLA, { "def": TIMMY, "stack": true }],
                "backrow": [PAWN, { "def": WELL, "stack": true }],
            },
        }));
        assert_eq!(scored(&piled, &GREEDY_EVAL), scored(&bare(&piled), &GREEDY_EVAL));
    }
}

mod windfury_1602 {
    use super::*;
    use jackioh_ai::{EvalWeights, KeywordWeights};
    use jackioh_engine::testkit::KeywordKind;

    /// #1602's Windfury weight at its start, whatever AI_EVAL holds.
    const PRICED: EvalWeights = EvalWeights {
        keyword: KeywordWeights {
            windfury: 1.0,
            ..AI_EVAL.keyword
        },
        ..AI_EVAL
    };

    const UNPRICED: EvalWeights = EvalWeights {
        keyword: KeywordWeights {
            windfury: 0.0,
            ..AI_EVAL.keyword
        },
        ..AI_EVAL
    };

    const VANILLA: &str = "core-008";
    const PRIME: &str = "meditative-091-1"; // Windfurious Prime: 5/10 Rush, Windfury

    fn scored(state: &GameState, w: &EvalWeights) -> f64 {
        evaluate(state, AI, NextSwing::Enemy, w)
    }

    fn even() -> GameState {
        board(json!({ "p1": { "field": [VANILLA] }, "p2": { "field": [VANILLA] } }))
    }

    fn windfurious(state: &GameState, player: PlayerId) -> GameState {
        let mut out = clone(state);
        if let Some(unit) = out.players[player].units[0]
            .as_mut()
            .and_then(|pile| pile.first_mut())
        {
            unit.granted_keywords.push(Keyword::Windfury);
        }
        out
    }

    fn lane_one(state: &GameState, player: PlayerId) -> CardInstance {
        state.players[player].units[0]
            .as_ref()
            .and_then(|pile| pile.first())
            .cloned()
            .expect("setup: a unit in lane 1")
    }

    #[test]
    fn a_windfury_unit_is_worth_the_windfury_weight_more_and_the_table_names_it() {
        assert_eq!(
            PRICED.keyword.of(KeywordKind::Windfury),
            Some(PRICED.keyword.windfury)
        );
        let state = even();
        let own = windfurious(&state, AI);
        let enemy = windfurious(&state, HUMAN);
        assert_close(
            unit_worth(&own, &lane_one(&own, AI), &PRICED, Prices::NONE)
                - unit_worth(&state, &lane_one(&state, AI), &PRICED, Prices::NONE),
            PRICED.keyword.windfury,
            9,
        );
        assert!(scored(&own, &PRICED) > scored(&state, &PRICED));
        assert!(scored(&enemy, &PRICED) < scored(&state, &PRICED));
        assert_close(
            scored(&own, &PRICED) - scored(&own, &UNPRICED),
            PRICED.keyword.windfury,
            9,
        );
        assert_close(
            scored(&enemy, &UNPRICED) - scored(&enemy, &PRICED),
            PRICED.keyword.windfury,
            9,
        );
        let prime = board(json!({ "p1": { "field": [PRIME] }, "p2": { "field": [VANILLA] } }));
        assert_close(
            unit_worth(&prime, &lane_one(&prime, AI), &PRICED, Prices::NONE)
                - unit_worth(&prime, &lane_one(&prime, AI), &UNPRICED, Prices::NONE),
            PRICED.keyword.windfury,
            9,
        );
    }

    #[test]
    fn greedy_eval_prices_no_windfury() {
        let state = even();
        let own = windfurious(&state, AI);
        assert_eq!(
            unit_worth(&own, &lane_one(&own, AI), &GREEDY_EVAL, Prices::NONE),
            unit_worth(&state, &lane_one(&state, AI), &GREEDY_EVAL, Prices::NONE)
        );
    }
}

mod banked_modifiers_1722 {
    use super::*;
    use jackioh_ai::{EvalWeights, redact};
    use jackioh_engine::effects::DELAYED_DISCARD_HAND_HOOK;
    use jackioh_engine::testkit::{AltWinCondition, ModifierExpiry, ModifierKind, PlayerModifier};

    const CONTRACT: &str = "classicplus-052"; // (2) Spell: rest of the game, a Jlockeed card each start of your turn
    const HURRAH: &str = "classic-037"; // Last Hurrah (to v0.6.6h: Radiant discarded at your next turn end)
    const VANILLA: &str = "core-008";
    const FILLER: &str = "core-005";

    /// `state` with `kind` held by `player` for the rest of the game (R458).
    fn holding(state: &GameState, player: PlayerId, kind: ModifierKind) -> GameState {
        let mut out = clone(state);
        let id = format!("m1722-{}", out.players[player].mods.len());
        out.players[player].mods.push(PlayerModifier {
            id,
            expiry: ModifierExpiry::Never,
            kind,
        });
        out
    }

    fn alt_win(condition: AltWinCondition, threshold: i32) -> ModifierKind {
        ModifierKind::AltWin { condition, threshold }
    }

    /// R7054000: the cliff off, for the smooth term's exact values.
    const NO_CLIFF: EvalWeights = EvalWeights {
        alt_win_in_reach: 0.0,
        ..AI_EVAL
    };

    fn smooth(state: &GameState, seat: PlayerId) -> f64 {
        evaluate(state, seat, NextSwing::Enemy, &NO_CLIFF)
    }

    fn even() -> GameState {
        board(json!({ "p1": { "field": [VANILLA] }, "p2": { "field": [VANILLA] } }))
    }

    fn contracted() -> (GameState, GameState) {
        register_cards();
        let mut s = scenario(json!({
            "seed": "evaluate-1722",
            "p1": { "hand": [CONTRACT, VANILLA] },
            "p2": { "hand": [VANILLA] },
        }));
        s.play(CONTRACT, json!({}));
        let armed = s.state().clone();
        let held = |m: &PlayerModifier| matches!(m.kind, ModifierKind::StartOfTurnEffect { .. });
        assert_eq!(
            armed.players[AI].mods.iter().filter(|m| held(m)).count(),
            1,
            "setup: the contract should bank one start-of-turn effect"
        );
        let mut bare = clone(&armed);
        bare.players[AI].mods.retain(|m| !held(m));
        (armed, bare)
    }

    /// The AI's state with Last Hurrah's delayed discard waiting, the same without it, and with the hand
    /// emptied; the v0.6.6h script and `discard` play the discard (R767000).
    fn hurrahed() -> (GameState, GameState, GameState) {
        register_cards();
        let mut defs = jackioh_cards::CATALOG.clone();
        if let Some(def) = defs.get_mut(HURRAH) {
            def.params = Some(vec![jackioh_engine::prelude::json_as(json!({
                "key": "discard", "base": 4, "radiant": 4, "better": "down", "step": 1, "min": 1,
            }))]);
        }
        let kept: &'static jackioh_engine::ShippedCatalog =
            Box::leak(Box::new(jackioh_engine::ShippedCatalog::new(
                "kept",
                defs,
                jackioh_engine::prelude::IndexMap::from([(
                    HURRAH.to_string(),
                    jackioh_cards::scripts::classic::c037_last_hurrah::script_v0_6_6h(),
                )]),
            )));
        let armed = jackioh_engine::with_shipped(Some(kept), || {
            let mut s = scenario(json!({
                "seed": "evaluate-1722",
                "p1": { "hand": [{ "def": HURRAH, "radiant": true }, VANILLA], "library": [] },
                "p2": { "hand": [VANILLA] },
            }));
            s.play(HURRAH, json!({}));
            s.state().clone()
        });
        assert!(
            armed
                .delayed
                .iter()
                .any(|entry| entry.owner == AI && entry.resume.hook == DELAYED_DISCARD_HAND_HOOK),
            "setup: the discard should wait"
        );
        assert_eq!(
            armed.delayed.len(),
            1,
            "setup: it should be the only delayed entry"
        );
        assert_eq!(
            armed.players[AI].hand.len(),
            1,
            "setup: the vanilla is left in hand"
        );
        let mut bare = clone(&armed);
        bare.delayed.clear();
        let mut empty = clone(&bare);
        empty.players[AI].hand.clear();
        (armed, bare, empty)
    }

    #[test]
    fn a_held_start_of_turn_effect_outscores_the_same_state_without_it_and_counts_against_its_enemy() {
        let (armed, bare) = contracted();
        assert!(eval(&armed, AI) > eval(&bare, AI));
        assert_close(
            eval(&armed, AI) - eval(&bare, AI),
            AI_EVAL.start_of_turn_effect,
            9,
        );
        assert!(eval(&armed, HUMAN) < eval(&bare, HUMAN));
        let mut twice = clone(&armed);
        let mut copy = twice.players[AI]
            .mods
            .iter()
            .find(|m| matches!(m.kind, ModifierKind::StartOfTurnEffect { .. }))
            .expect("setup: the effect is held")
            .clone();
        copy.id = "m1722-copy".to_string();
        twice.players[AI].mods.push(copy);
        assert_close(
            eval(&twice, AI) - eval(&bare, AI),
            2.0 * AI_EVAL.start_of_turn_effect,
            9,
        );
    }

    #[test]
    fn an_enemy_alternative_win_near_its_threshold_reads_as_danger_and_more_the_nearer_it_is() {
        let plain = even();
        let far = holding(&plain, HUMAN, alt_win(AltWinCondition::Health, 100));
        let near = holding(&plain, HUMAN, alt_win(AltWinCondition::Health, 32));
        assert!(eval(&near, AI) < eval(&far, AI));
        assert!(eval(&far, AI) < eval(&plain, AI));
        // R7054000: 2 short is in reach.
        assert_close(
            smooth(&plain, AI) - smooth(&near, AI),
            AI_EVAL.alt_win * (f64::from(HERO_HEALTH) / 32.0).powi(2),
            9,
        );
        assert!(eval(&near, HUMAN) > eval(&far, HUMAN));
        assert!(eval(&far, HUMAN) > eval(&plain, HUMAN));
        // The seat's own view reads it alike: the condition is public (R169, R185).
        assert_eq!(eval(&redact(&near, AI), AI), eval(&near, AI));
    }

    #[test]
    fn an_own_alternative_win_counts_the_square_of_its_progress() {
        let plain = even();
        let half = holding(&plain, AI, alt_win(AltWinCondition::Health, 60));
        assert_close(eval(&half, AI) - eval(&plain, AI), 0.25 * AI_EVAL.alt_win, 9);
    }

    #[test]
    fn each_alternative_win_reads_its_own_measure_and_the_board_win_its_lesser_total() {
        // R848: the graveyard's count.
        let grave = board(json!({
            "p1": { "field": [VANILLA] },
            "p2": { "field": [VANILLA], "graveyard": [FILLER, FILLER, FILLER] },
        }));
        let held = holding(&grave, HUMAN, alt_win(AltWinCondition::Graveyard, 4));
        assert_close(eval(&grave, AI) - eval(&held, AI), 0.5625 * AI_EVAL.alt_win, 9);
        // R849: a 4/4 with 2 damage is 4 attack and 2 health, and the lesser of the two counts.
        let hurt = board(json!({
            "p1": { "field": [VANILLA] },
            "p2": { "field": [{ "def": VANILLA, "damage": 2 }] },
        }));
        let held = holding(&hurt, HUMAN, alt_win(AltWinCondition::Board, 8));
        // R7054000: 6 short is in reach.
        assert_close(smooth(&hurt, AI) - smooth(&held, AI), 0.0625 * AI_EVAL.alt_win, 9);
    }

    #[test]
    fn the_closest_of_several_alternative_wins_counts_alone() {
        let plain = even();
        let near = holding(&plain, HUMAN, alt_win(AltWinCondition::Health, 32));
        let both = holding(&near, HUMAN, alt_win(AltWinCondition::Health, 100));
        assert_eq!(eval(&both, AI), eval(&near, AI));
    }

    #[test]
    fn a_waiting_discard_of_a_hand_discounts_that_hand_on_both_sides() {
        let (armed, bare, empty) = hurrahed();
        assert!(eval(&armed, AI) < eval(&bare, AI));
        assert_close(
            eval(&bare, AI) - eval(&armed, AI),
            AI_EVAL.doomed_hand_discount * (eval(&bare, AI) - eval(&empty, AI)),
            9,
        );
        assert!(eval(&armed, HUMAN) > eval(&bare, HUMAN));
        assert_close(
            eval(&armed, HUMAN) - eval(&bare, HUMAN),
            AI_EVAL.doomed_hand_discount * (eval(&empty, HUMAN) - eval(&bare, HUMAN)),
            9,
        );
    }

    #[test]
    fn a_temporary_card_the_discard_also_takes_loses_one_discount_not_both() {
        const SPLIT: EvalWeights = EvalWeights {
            temporary_discount: 0.5,
            doomed_hand_discount: 0.25,
            ..AI_EVAL
        };
        let (mut armed, mut bare, _) = hurrahed();
        for state in [&mut armed, &mut bare] {
            state.players[AI].hand[0]
                .granted_keywords
                .push(Keyword::TEMPORARY);
        }
        // Temporary's share (0.5) is the smaller, so the discard adds nothing past it (R637).
        assert_eq!(
            evaluate(&armed, AI, NextSwing::Enemy, &SPLIT),
            evaluate(&bare, AI, NextSwing::Enemy, &SPLIT)
        );
    }

    #[test]
    fn greedy_eval_gives_the_modifier_terms_and_the_doomed_hand_nothing() {
        let scored = |state: &GameState| evaluate(state, AI, NextSwing::Enemy, &GREEDY_EVAL);
        let plain = even();
        let near = holding(&plain, HUMAN, alt_win(AltWinCondition::Health, 32));
        assert_eq!(scored(&near), scored(&plain));
        // R7054000: the cliff is off too.
        let board_near = holding(&plain, HUMAN, alt_win(AltWinCondition::Board, 10));
        assert!(
            eval(&board_near, AI) < smooth(&board_near, AI),
            "setup: the board win is in reach"
        );
        assert_eq!(scored(&board_near), scored(&plain));
        let own = holding(&plain, AI, alt_win(AltWinCondition::Health, 32));
        assert_eq!(
            evaluate(&own, HUMAN, NextSwing::Enemy, &GREEDY_EVAL),
            evaluate(&plain, HUMAN, NextSwing::Enemy, &GREEDY_EVAL)
        );
        let (armed, bare) = contracted();
        assert_eq!(scored(&armed), scored(&bare));
        let (armed, bare, _) = hurrahed();
        assert_eq!(scored(&armed), scored(&bare));
    }
}

/// R7054000: an enemy alternative win within its next turn's reach reads as a lethal threat. Both seats are
/// at the cap; each edge is built from `AI_EVAL`'s reach.
mod r7054000_alt_win_reach {
    use super::*;
    use jackioh_ai::{EvalWeights, redact};
    use jackioh_engine::testkit::{AltWinCondition, MAX_MANA, ModifierExpiry, ModifierKind, PlayerModifier};

    const VANILLA: &str = "core-008"; // Mr. Vanilla
    const FILLER: &str = "core-005"; // Stockpile

    const CLIFF_ONLY: EvalWeights = EvalWeights {
        alt_win: 0.0,
        ..AI_EVAL
    };
    const NO_CLIFF: EvalWeights = EvalWeights {
        alt_win_in_reach: 0.0,
        ..AI_EVAL
    };

    fn holding(state: &GameState, player: PlayerId, condition: AltWinCondition, threshold: i32) -> GameState {
        let mut out = clone(state);
        let id = format!("m7054-{}", out.players[player].mods.len());
        out.players[player].mods.push(PlayerModifier {
            id,
            expiry: ModifierExpiry::Never,
            kind: ModifierKind::AltWin { condition, threshold },
        });
        out
    }

    /// `board` on p1's turn by which both seats have started `MAX_MANA` turns.
    fn capped(mut sides: Value) -> GameState {
        sides["turn"] = json!(2 * MAX_MANA + 1);
        let state = board(sides);
        for player in [AI, HUMAN] {
            assert_eq!(
                state.players[player].mana.max, MAX_MANA,
                "setup: {player:?} is at the cap"
            );
        }
        state
    }

    fn crystals() -> f64 {
        f64::from(MAX_MANA)
    }

    fn edge(reach: f64) -> i32 {
        reach.floor() as i32
    }

    fn cliff(state: &GameState, seat: PlayerId, next: NextSwing) -> f64 {
        evaluate(state, seat, next, &NO_CLIFF) - evaluate(state, seat, next, &AI_EVAL)
    }

    fn board_edge_drop(next: NextSwing) -> f64 {
        // R849: 8 attack, 6 health.
        let state = capped(json!({
            "p1": { "field": [VANILLA] },
            "p2": { "field": [VANILLA, { "def": VANILLA, "damage": 2 }] },
        }));
        let at = 6 + edge(AI_EVAL.alt_win_reach_board * crystals());
        let within = holding(&state, HUMAN, AltWinCondition::Board, at);
        let past = holding(&state, HUMAN, AltWinCondition::Board, at + 1);
        evaluate(&past, AI, next, &CLIFF_ONLY) - evaluate(&within, AI, next, &CLIFF_ONLY)
    }

    #[test]
    fn r7054000_a_board_win_at_its_reach_reads_as_lethal_and_one_point_past_it_does_not() {
        assert_close(board_edge_drop(NextSwing::Enemy), AI_EVAL.alt_win_in_reach, 9);
        assert_close(
            board_edge_drop(NextSwing::Seat),
            AI_EVAL.answerable_threat * AI_EVAL.alt_win_in_reach,
            9,
        );
    }

    #[test]
    fn r7054000_a_health_win_at_its_reach_reads_as_lethal_and_one_point_past_it_does_not() {
        let state = capped(json!({ "p1": { "field": [VANILLA] }, "p2": { "field": [VANILLA] } }));
        let at = HERO_HEALTH + edge(AI_EVAL.alt_win_reach_health * crystals());
        let within = holding(&state, HUMAN, AltWinCondition::Health, at);
        let past = holding(&state, HUMAN, AltWinCondition::Health, at + 1);
        for (next, share) in [
            (NextSwing::Enemy, 1.0),
            (NextSwing::Seat, AI_EVAL.answerable_threat),
        ] {
            assert_close(
                evaluate(&past, AI, next, &CLIFF_ONLY) - evaluate(&within, AI, next, &CLIFF_ONLY),
                share * AI_EVAL.alt_win_in_reach,
                9,
            );
            assert_close(cliff(&past, AI, next), 0.0, 9);
        }
        // A health win already met is the engine's to end (`win_check`): no shortfall, no cliff.
        let met = holding(&state, HUMAN, AltWinCondition::Health, HERO_HEALTH);
        assert_close(cliff(&met, AI, NextSwing::Enemy), 0.0, 9);
    }

    #[test]
    fn r7054000_a_graveyard_win_reaches_no_further_than_the_enemy_hand() {
        let full_hand = capped(json!({
            "p1": { "field": [VANILLA] },
            "p2": { "field": [VANILLA], "graveyard": [FILLER, FILLER, FILLER], "hand": [FILLER, FILLER, FILLER, FILLER, FILLER, FILLER] },
        }));
        let at = 3 + edge(AI_EVAL.alt_win_reach_cards * crystals());
        assert!(
            f64::from(at - 3) < 6.0,
            "setup: the crystals bind, not the six-card hand"
        );
        let within = holding(&full_hand, HUMAN, AltWinCondition::Graveyard, at);
        let past = holding(&full_hand, HUMAN, AltWinCondition::Graveyard, at + 1);
        assert_close(
            evaluate(&past, AI, NextSwing::Enemy, &CLIFF_ONLY)
                - evaluate(&within, AI, NextSwing::Enemy, &CLIFF_ONLY),
            AI_EVAL.alt_win_in_reach,
            9,
        );
        // With one card in hand, two short is out of reach whatever the crystals bring; one short is in it.
        let one_card = capped(json!({
            "p1": { "field": [VANILLA] },
            "p2": { "field": [VANILLA], "graveyard": [FILLER, FILLER, FILLER], "hand": [FILLER] },
        }));
        let lavish = EvalWeights {
            alt_win_reach_cards: 100.0,
            ..AI_EVAL
        };
        let two_short = holding(&one_card, HUMAN, AltWinCondition::Graveyard, 5);
        let one_short = holding(&one_card, HUMAN, AltWinCondition::Graveyard, 4);
        for w in [&AI_EVAL, &lavish] {
            let score = |state: &GameState, w: &EvalWeights| evaluate(state, AI, NextSwing::Enemy, w);
            let off = |state: &GameState| {
                evaluate(
                    state,
                    AI,
                    NextSwing::Enemy,
                    &EvalWeights {
                        alt_win_in_reach: 0.0,
                        ..*w
                    },
                )
            };
            assert_close(off(&two_short) - score(&two_short, w), 0.0, 9);
            assert_close(
                off(&one_short) - score(&one_short, w),
                AI_EVAL.alt_win_in_reach,
                9,
            );
        }
    }

    #[test]
    fn r7054000_the_reach_reads_only_what_redact_keeps() {
        let state = capped(json!({
            "p1": { "field": [VANILLA], "hand": [FILLER] },
            "p2": { "field": [VANILLA], "graveyard": [FILLER, FILLER], "hand": [VANILLA, FILLER, FILLER] },
        }));
        let held = holding(&state, HUMAN, AltWinCondition::Graveyard, 4);
        assert_close(cliff(&held, AI, NextSwing::Enemy), AI_EVAL.alt_win_in_reach, 9);
        let seen = redact(&held, AI);
        assert!(
            seen.players[HUMAN]
                .hand
                .iter()
                .all(|card| card.def_id == HIDDEN_DEF_ID),
            "setup: redact hides the enemy hand"
        );
        assert_eq!(eval(&seen, AI), eval(&held, AI));
        let board_win = holding(&state, HUMAN, AltWinCondition::Board, 10);
        assert_close(
            cliff(&board_win, AI, NextSwing::Enemy),
            AI_EVAL.alt_win_in_reach,
            9,
        );
        assert_eq!(eval(&redact(&board_win, AI), AI), eval(&board_win, AI));
    }

    #[test]
    fn r7054000_an_own_alternative_win_sets_no_cliff_for_its_holder() {
        let state = capped(json!({ "p1": { "field": [VANILLA] }, "p2": { "field": [VANILLA] } }));
        let own = holding(&state, AI, AltWinCondition::Health, HERO_HEALTH + 2);
        for next in [NextSwing::Enemy, NextSwing::Seat] {
            assert_close(cliff(&own, AI, next), 0.0, 9);
        }
        assert_close(cliff(&own, HUMAN, NextSwing::Enemy), AI_EVAL.alt_win_in_reach, 9);
    }

    #[test]
    fn r7054000_several_wins_in_reach_count_one_cliff() {
        let state = capped(json!({ "p1": { "field": [VANILLA] }, "p2": { "field": [VANILLA] } }));
        let health = holding(&state, HUMAN, AltWinCondition::Health, HERO_HEALTH + 2);
        let both = holding(&health, HUMAN, AltWinCondition::Board, 6);
        assert_close(cliff(&health, AI, NextSwing::Enemy), AI_EVAL.alt_win_in_reach, 9);
        assert_close(cliff(&both, AI, NextSwing::Enemy), AI_EVAL.alt_win_in_reach, 9);
    }
}

mod r2490000_backrow_unit_priced_once {
    use super::*;
    use jackioh_ai::EvalWeights;
    use jackioh_engine::testkit::{
        FIRST_GRADE, PlaceOnFieldOptions, Row, ZoneSlot, animated_with_stats, find_instance,
        find_instance_mut, is_standing_unit, place_standing_on_field, remove_from_any_zone,
    };

    const STRATOS: &str = "stinkyscape-068"; // (1) 3/3 Flying, no Cry
    const VANILLA: &str = "core-008";
    const TIMMY: &str = "core-011";
    const SHIP: &str = "stinkyscape-t-dormant-starship";

    fn scored(state: &GameState, w: &EvalWeights) -> f64 {
        evaluate(state, AI, NextSwing::Enemy, w)
    }

    fn stratos(player: PlayerId, backrow: bool) -> GameState {
        register_cards();
        let mut setup = json!({
            "seed": "ai-r2490000-stratos",
            "p1": { "hand": [VANILLA] },
            "p2": { "hand": [VANILLA] },
        });
        if player == AI {
            setup["active"] = json!("p1");
            setup["p1"]["hand"] = json!([STRATOS, VANILLA]);
            setup["p2"]["hand"] = json!([TIMMY]);
        } else {
            setup["active"] = json!("p2");
            setup["p2"]["hand"] = json!([STRATOS, VANILLA]);
            setup["p1"]["hand"] = json!([TIMMY]);
        }
        let mut s = scenario(setup);
        let mut play = json!({ "zone": 1 });
        if backrow {
            play["row"] = json!("backrow");
        }
        s.play(STRATOS, play);
        let state = s.state().clone();
        if backrow {
            let stood = state.players[player].backrow[0]
                .as_ref()
                .expect("Stratos stands in backrow lane 1");
            assert!(
                is_standing_unit(&state, stood),
                "a backrow Stratos is a standing Unit"
            );
        }
        state
    }

    /// The AI's Dormant Starship awaiting launch, in backrow lane 1: the setup cannot place a Unit there, so
    /// it is set in the unit row and moved (the override stands in for fused stats).
    fn starship_in_backrow() -> GameState {
        let mut state = board(json!({
            "seed": "ai-r2490000-starship",
            "p1": {
                "hand": [VANILLA],
                "field": [{ "def": SHIP, "slumber": {}, "statsOverride": { "attack": 2, "health": 3 } }],
            },
            "p2": { "hand": [VANILLA], "field": [TIMMY] },
        }));
        let id = state.players[AI].units[0]
            .as_ref()
            .expect("the ship starts in unit lane 1")[0]
            .id
            .clone();
        let mut card = find_instance(&state, &id).expect("the ship").clone();
        remove_from_any_zone(&mut state, &mut card);
        assert!(
            place_standing_on_field(
                &mut state,
                &mut card,
                ZoneSlot {
                    player: AI,
                    row: Row::Backrow,
                    lane: 1,
                },
                PlaceOnFieldOptions { stack: None },
            ),
            "the ship stands in backrow lane 1"
        );
        let stood = find_instance(&state, &id).expect("the ship after the move");
        assert!(
            is_standing_unit(&state, stood),
            "a backrow Starship is a standing Unit"
        );
        assert!(
            stood
                .slumber
                .as_ref()
                .is_some_and(|slumber| slumber.turns.is_none()),
            "it still waits on its launch"
        );
        state
    }

    const FIELD_SPELL_3: &str = "stand-in (3) Field Spell";

    fn graded_backrow() -> GameState {
        let mut state = board(json!({
            "seed": "ai-r2490000-backrow",
            "active": "p2",
            "p1": {
                "hand": [VANILLA],
                "field": [VANILLA],
                "backrow": [{ "def": FIELD_SPELL_3, "faceUp": true }, { "def": "core-093", "faceUp": true }],
            },
            "p2": {
                "hand": [VANILLA],
                "field": [TIMMY],
                "backrow": [{ "def": "core-041", "faceUp": false }],
            },
        }));
        let id = state.players[AI].backrow[1]
            .as_ref()
            .expect("Combo-Index in lane 2")
            .id
            .clone();
        find_instance_mut(&mut state, &id)
            .expect("Combo-Index")
            .counters
            .grade = Some(3);
        state
    }

    fn without_backrow(state: &GameState, player: PlayerId, lane: usize) -> GameState {
        let mut out = clone(state);
        out.players[player].backrow[lane - 1] = None;
        out
    }

    #[test]
    fn r2490000_a_backrow_stratos_scores_what_a_unit_row_stratos_scores() {
        for player in [AI, HUMAN] {
            let front = stratos(player, false);
            let back = stratos(player, true);
            assert_eq!(scored(&front, &AI_EVAL), scored(&back, &AI_EVAL));
            assert_eq!(
                evaluate(&front, HUMAN, NextSwing::Enemy, &AI_EVAL),
                evaluate(&back, HUMAN, NextSwing::Enemy, &AI_EVAL),
            );
        }
    }

    #[test]
    fn r2490000_a_dormant_starship_in_the_backrow_counts_its_slumber_price_alone() {
        let state = starship_in_backrow();
        let id = state.players[AI].backrow[0]
            .as_ref()
            .expect("the ship")
            .id
            .clone();
        let ship = find_instance(&state, &id).expect("the ship");
        let mut awake = ship.clone();
        awake.slumber = None;
        let worth = unit_worth(&state, &awake, &AI_EVAL, Prices::NONE);
        let mut emptied = clone(&state);
        emptied.players[AI].backrow[0] = None;
        assert_close(
            scored(&state, &AI_EVAL) - scored(&emptied, &AI_EVAL),
            AI_EVAL.slumber_waiting_share * worth,
            9,
        );
    }

    #[test]
    fn r2490000_traps_field_spells_and_grade_counters_keep_their_backrow_price() {
        const OFF: EvalWeights = EvalWeights {
            standing_unit_priced_once: false,
            ..AI_EVAL
        };
        let full = graded_backrow();
        assert_eq!(scored(&full, &AI_EVAL), scored(&full, &OFF));
        assert_close(
            scored(&without_backrow(&full, HUMAN, 1), &AI_EVAL) - scored(&full, &AI_EVAL),
            AI_EVAL.enemy_face_down,
            9,
        );
        assert_close(
            scored(&full, &AI_EVAL) - scored(&without_backrow(&full, AI, 1), &AI_EVAL),
            AI_EVAL.backrow_base + AI_EVAL.backrow_per_cost * 3.0,
            9,
        );
        assert_close(
            scored(&full, &AI_EVAL) - scored(&without_backrow(&full, AI, 2), &AI_EVAL),
            AI_EVAL.backrow_base
                + AI_EVAL.backrow_per_cost * 4.0
                + AI_EVAL.grade_counter * f64::from(3 - FIRST_GRADE),
            9,
        );
    }

    #[test]
    fn r2490000_greedy_eval_and_a_closed_switch_keep_the_backrow_price() {
        const OFF: EvalWeights = EvalWeights {
            standing_unit_priced_once: false,
            ..AI_EVAL
        };
        for w in [&GREEDY_EVAL, &OFF] {
            let extra = w.backrow_base + w.backrow_per_cost * 1.0;
            assert_close(
                scored(&stratos(AI, true), w) - scored(&stratos(AI, false), w),
                extra,
                9,
            );
            assert_close(
                scored(&stratos(HUMAN, false), w) - scored(&stratos(HUMAN, true), w),
                extra,
                9,
            );
        }
    }

    fn animate_own_stratos(state: &mut GameState) {
        let id = if state.players[AI].backrow[0].is_some() {
            state.players[AI].backrow[0]
                .as_ref()
                .expect("the standing Stratos")
                .id
                .clone()
        } else {
            state.players[AI].units[0].as_ref().expect("the unit-row Stratos")[0]
                .id
                .clone()
        };
        find_instance_mut(state, &id)
            .expect("our Stratos")
            .granted_keywords
            .push(Keyword::Animated);
    }

    #[test]
    fn r2490000_an_animated_standing_unit_counts_its_unit_price_alone() {
        let mut front = stratos(AI, false);
        let mut back = stratos(AI, true);
        animate_own_stratos(&mut front);
        animate_own_stratos(&mut back);
        let id = back.players[AI].backrow[0]
            .as_ref()
            .expect("the standing Stratos")
            .id
            .clone();
        let card = find_instance(&back, &id).expect("the standing Stratos");
        assert!(
            animated_with_stats(&back, card).is_some(),
            "Animated with stats: the triple-count premise"
        );
        assert_eq!(scored(&back, &AI_EVAL), scored(&front, &AI_EVAL));
    }
}

/// R3822000: the Burn and Toxic still to come on a unit or a hero (§6.3, R3540001), priced by the ticks they
/// will deal over `AI_AFFLICTION_TICKS` ticks, a Burn on the first alone (it hits once at the end of the
/// turn, R4154000). Mr. Vanilla (4/4) and Reno (4/6) have no keyword, so every tick lands whole.
mod r3822000_burn_and_toxic {
    use super::*;
    use jackioh_ai::{AI_AFFLICTION_TICKS, EvalWeights, kill_worth};
    use jackioh_engine::testkit::{BrittleCounter, Scenario, active_units_of};

    const VANILLA: &str = "core-008";
    const RENO: &str = "core-053";

    fn worth(state: &GameState, card: &CardInstance) -> f64 {
        unit_worth(state, card, &AI_EVAL, Prices::NONE)
    }

    fn countered(card: &CardInstance, burn: i32, toxic: i32) -> CardInstance {
        let mut out = card.clone();
        out.counters.burn = (burn > 0).then_some(burn);
        out.counters.toxic = (toxic > 0).then_some(toxic);
        out
    }

    /// R7203001: `card` with its Attack lowered by `burn` and no counter.
    fn lowered(card: &CardInstance, burn: i32) -> CardInstance {
        let mut out = card.clone();
        out.buffs.attack -= burn;
        out
    }

    fn hero_countered(state: &GameState, player: PlayerId, burn: i32, toxic: i32) -> GameState {
        let mut out = clone(state);
        out.players[player].hero_burn = (burn > 0).then_some(burn);
        out.players[player].hero_toxic = (toxic > 0).then_some(toxic);
        out
    }

    fn hv(life: i32) -> f64 {
        AI_EVAL.hero_health * (f64::from(life) * f64::from(HERO_HEALTH)).sqrt()
    }

    fn own_unit(field: Value) -> (GameState, CardInstance) {
        let state = board(json!({ "p1": { "field": [field] } }));
        let card = active_units_of(&state, AI)[0].clone();
        (state, card)
    }

    const OFF: EvalWeights = EvalWeights {
        unit_affliction: 0.0,
        unit_doomed: 0.0,
        hero_affliction: 0.0,
        ..AI_EVAL
    };

    #[test]
    fn r3822000_burn_or_toxic_on_an_enemy_unit_raises_the_seats_eval_and_on_its_own_unit_lowers_it() {
        let vanilla = json!({ "def": VANILLA });
        let base = eval(
            &board(json!({ "p1": { "field": [vanilla] }, "p2": { "field": [vanilla] } })),
            AI,
        );
        for counters in [
            json!({ "burn": 2 }),
            json!({ "toxic": 1 }),
            json!({ "burn": 4 }),
            json!({ "toxic": 4 }),
        ] {
            let afflicted = json!({ "def": VANILLA, "counters": counters });
            let enemy = board(json!({ "p1": { "field": [vanilla] }, "p2": { "field": [afflicted] } }));
            let own = board(json!({ "p1": { "field": [afflicted] }, "p2": { "field": [vanilla] } }));
            assert!(eval(&enemy, AI) > base, "{counters} on the enemy's unit");
            assert!(eval(&own, AI) < base, "{counters} on the own unit");
        }
    }

    #[test]
    fn r3822000_a_unit_its_next_tick_kills_is_worth_less_than_the_same_unit_without_the_counter() {
        let (state, plain) = own_unit(json!({ "def": VANILLA }));
        let (a, d, hp) = (AI_EVAL.unit_affliction, AI_EVAL.unit_doomed, AI_EVAL.health);
        let p = worth(&state, &plain);
        assert_close(
            worth(&state, &countered(&plain, 4, 0)),
            (worth(&state, &lowered(&plain, 4)) - a * hp * 4.0) * (1.0 - d),
            9,
        );
        assert_close(
            worth(&state, &countered(&plain, 0, 2)),
            (p - a * hp * 4.0) * (1.0 - d / 2.0),
            9,
        );
        assert_close(
            worth(&state, &countered(&plain, 0, 1)),
            (p - a * hp * 4.0) * (1.0 - d / 4.0),
            9,
        );
        assert_close(
            worth(&state, &countered(&plain, 2, 0)),
            worth(&state, &lowered(&plain, 2)) - a * hp * 2.0,
            9,
        );
        let doomed = worth(&state, &countered(&plain, 4, 0));
        let scorched = worth(&state, &countered(&plain, 2, 0));
        assert!(doomed < scorched && scorched < p, "{doomed} < {scorched} < {p}");
        assert!(
            kill_worth(&state, &countered(&plain, 4, 0), &AI_EVAL, Prices::NONE)
                < kill_worth(&state, &plain, &AI_EVAL, Prices::NONE)
        );
    }

    #[test]
    fn r3822000_more_health_is_never_worth_less_and_more_counters_never_more() {
        for (burn, toxic) in [(0, 1), (4, 0)] {
            let mut last = f64::INFINITY;
            for damage in 0..=5 {
                let (state, reno) = own_unit(json!({ "def": RENO, "damage": damage }));
                let now = worth(&state, &countered(&reno, burn, toxic));
                assert!(
                    now < last,
                    "Burn {burn}, Toxic {toxic}: at {damage} damage {now}, one less {last}"
                );
                last = now;
            }
        }
        let (state, reno) = own_unit(json!({ "def": RENO }));
        let plain = worth(&state, &reno);
        let mut last = plain;
        for toxic in 1..=6 {
            let now = worth(&state, &countered(&reno, 0, toxic));
            assert!(now <= last, "Toxic {toxic}: {now}, one less {last}");
            last = now;
        }
        assert!(last < plain, "Toxic 6 took nothing off {plain}");
    }

    #[test]
    fn r3822000_divine_shield_armor_and_indestructible_meet_the_ticks_as_r3540001_says() {
        let (state, plain) = own_unit(json!({ "def": VANILLA }));
        let (a, d, hp) = (AI_EVAL.unit_affliction, AI_EVAL.unit_doomed, AI_EVAL.health);
        let granted = |keyword: Keyword| {
            let mut out = plain.clone();
            out.granted_keywords.push(keyword);
            out
        };

        let shielded = granted(Keyword::DivineShield);
        let s = worth(&state, &shielded);
        let ds = AI_EVAL.keyword.divine_shield;
        let burning = worth(&state, &countered(&shielded, 4, 0));
        assert_close(burning - worth(&state, &lowered(&shielded, 4)), -a * ds, 9);
        assert!(burning < s, "{burning}: losing the shield cost nothing off {s}");
        // Toxic 2's first hit takes the shield too (Toxic never passes it): then 2 and 2, dead at the third.
        assert_close(
            worth(&state, &countered(&shielded, 0, 2)),
            (s - a * (ds + hp * 4.0)) * (1.0 - d / 3.0),
            9,
        );

        // R7203000: a Burn's tick pierces Armor as Toxic's does.
        let armored = granted(Keyword::Armor { n: 3 });
        let s = worth(&state, &armored);
        assert_close(
            worth(&state, &countered(&armored, 3, 0)),
            worth(&state, &lowered(&armored, 3)) - a * hp * 3.0,
            9,
        );
        assert_close(
            worth(&state, &countered(&armored, 4, 0)),
            (worth(&state, &lowered(&armored, 4)) - a * hp * 4.0) * (1.0 - d),
            9,
        );
        assert_close(
            worth(&state, &countered(&armored, 0, 1)),
            (s - a * hp * 4.0) * (1.0 - d / 4.0),
            9,
        );

        let indestructible = granted(Keyword::Indestructible);
        assert_eq!(
            worth(&state, &countered(&indestructible, 10, 6)),
            worth(&state, &lowered(&indestructible, 10))
        );
    }

    #[test]
    fn r3822000_the_earlier_of_burns_end_and_brittles_counts() {
        let (state, plain) = own_unit(json!({ "def": VANILLA }));
        let mut brittle = plain.clone();
        brittle.brittle = Some(BrittleCounter {
            count: 2,
            since: 0,
            printed: None,
        });
        let (a, d) = (AI_EVAL.unit_affliction, AI_EVAL.unit_doomed);
        let share = (1.0 - AI_EVAL.brittle_discount / 2.0).min(1.0 - d);
        let burning = worth(&state, &countered(&brittle, 4, 0));
        assert_close(
            burning,
            (worth(&state, &lowered(&plain, 4)) - a * AI_EVAL.health * 4.0) * share,
            9,
        );
        let crumbling = worth(&state, &brittle);
        assert!(
            burning < crumbling,
            "{burning}: the Burn took nothing off {crumbling}"
        );
    }

    /// The board the engine ticks: p2's Mr. Vanilla carrying `counters`, the AI on turn (R82).
    fn ticking(seed: &str, field: Value) -> Scenario {
        register_cards();
        let library = [VANILLA; 6];
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "library": library },
            "p2": { "field": field, "library": library },
        }));
        for player in [AI, HUMAN] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    #[test]
    fn r3822000_a_unit_keeps_the_share_of_the_turn_start_the_engine_kills_it_at() {
        let (a, d) = (AI_EVAL.unit_affliction, AI_EVAL.unit_doomed);
        for counters in [
            json!({ "burn": 4 }),
            json!({ "toxic": 2 }),
            json!({ "toxic": 1 }),
            json!({ "burn": 5, "toxic": 1 }),
        ] {
            let mut s = ticking(
                "r3822000-ticks",
                json!([{ "def": VANILLA, "counters": counters }]),
            );
            let vanilla = active_units_of(s.state(), HUMAN)[0].clone();
            let predicted = worth(s.state(), &vanilla);
            let burn = vanilla.counters.burn.unwrap_or(0);
            let p = worth(s.state(), &lowered(&countered(&vanilla, 0, 0), burn));
            // R7203000: the human's Burn ticks at the end of the human's turn, its Toxic at the start.
            let mut died_at = None;
            for n in 1..=AI_AFFLICTION_TICKS {
                s.end_turn();
                s.end_turn();
                if active_units_of(s.state(), HUMAN).is_empty() {
                    died_at = Some(n);
                    break;
                }
            }
            let n = died_at.unwrap_or_else(|| panic!("{counters}: the Vanilla outlived the horizon"));
            assert!(predicted < p, "{counters}: {predicted} against {p}");
            assert_close(
                predicted,
                (p - a * AI_EVAL.health * 4.0) * (1.0 - d / f64::from(n)),
                9,
            );
        }
    }

    #[test]
    fn r3822000_a_hero_loses_what_the_engines_ticks_take() {
        let mut s = ticking("r3822000-hero-ticks", json!([]));
        {
            let hero = &mut s.state_mut().players[HUMAN];
            hero.hero.armor = 2;
            hero.hero_burn = Some(5);
            hero.hero_toxic = Some(1);
        }
        let life = s.state().players[HUMAN].hero.health;
        let gain = eval(s.state(), AI) - eval(&hero_countered(s.state(), HUMAN, 0, 0), AI);
        for _ in 1..=AI_AFFLICTION_TICKS {
            s.end_turn();
            s.end_turn();
        }
        let taken = life - s.state().players[HUMAN].hero.health;
        assert!(
            taken > 0 && gain > 0.0,
            "the ticks took {taken}, priced at {gain}"
        );
        let h = AI_EVAL.hero_affliction;
        assert_close(
            gain,
            h * (hv(life) - hv(life - taken) + AI_EVAL.enemy_health * f64::from(taken)),
            9,
        );
    }

    #[test]
    fn r3822000_a_heros_burn_or_toxic_lowers_its_owners_side_and_raises_the_other() {
        let state = board(base());
        let base = eval(&state, AI);
        for (burn, toxic) in [(4, 0), (0, 2)] {
            assert!(eval(&hero_countered(&state, HUMAN, burn, toxic), AI) > base);
            assert!(eval(&hero_countered(&state, AI, burn, toxic), AI) < base);
        }
    }

    #[test]
    fn r3822000_a_hero_loses_the_curves_share_of_the_life_its_ticks_take() {
        let h = AI_EVAL.hero_affliction;
        let state = board(base());
        let base = eval(&state, AI);
        let own = base - eval(&hero_countered(&state, AI, 0, 3), AI);
        assert_close(own, h * (hv(30) - hv(18)), 9);
        assert!(own > 0.0, "the own hero's Toxic cost {own}");
        let enemy = eval(&hero_countered(&state, HUMAN, 0, 3), AI) - base;
        assert_close(enemy, h * (hv(30) - hv(18) + AI_EVAL.enemy_health * 12.0), 9);

        let mut armored = clone(&state);
        armored.players[AI].hero.armor = 3;
        let armored_base = eval(&armored, AI);
        // R7203000: a Burn's tick pierces the hero's Armor too.
        assert!(eval(&hero_countered(&armored, AI, 3, 0), AI) < armored_base);
        assert_close(
            armored_base - eval(&hero_countered(&armored, AI, 0, 3), AI),
            own,
            9,
        );

        let low = with_health(&state, AI, 3);
        let dying = eval(&hero_countered(&low, AI, 0, 5), AI);
        assert_close(eval(&low, AI) - dying, h * (hv(3) - hv(1)), 9);
        assert!(dying < eval(&low, AI) && dying > -AI_EVAL.win / 2.0, "{dying}");
    }

    #[test]
    fn r3822000_a_heros_toxic_weighs_more_than_an_equal_burn_over_the_horizon() {
        let state = board(base());
        for n in [2, 3, 5] {
            assert!(
                eval(&hero_countered(&state, AI, 0, n), AI) < eval(&hero_countered(&state, AI, n, 0), AI),
                "own {n}"
            );
            assert!(
                eval(&hero_countered(&state, HUMAN, 0, n), AI)
                    > eval(&hero_countered(&state, HUMAN, n, 0), AI),
                "enemy {n}"
            );
        }
    }

    /// R4065000: the face threat reads counters behind its own flag: none with the weights at 0 and it off.
    const UNREAD: EvalWeights = EvalWeights {
        affliction_kills_before_swing: false,
        ..OFF
    };

    #[test]
    fn r3822000_greedy_eval_and_zero_weights_read_no_counter() {
        assert_eq!(GREEDY_EVAL.unit_affliction, 0.0);
        assert_eq!(GREEDY_EVAL.unit_doomed, 0.0);
        assert_eq!(GREEDY_EVAL.hero_affliction, 0.0);
        let vanilla = json!({ "def": VANILLA });
        let afflicted = json!({ "def": VANILLA, "counters": { "burn": 4, "toxic": 2 } });
        // R7203001: the Burn 4 has each a 0/4, which every read sees.
        let zero = json!({ "def": VANILLA, "statsOverride": { "attack": 0, "health": 4 } });
        let plain = board(json!({ "p1": { "field": [vanilla] }, "p2": { "field": [vanilla] } }));
        let lowered = board(json!({ "p1": { "field": [zero] }, "p2": { "field": [zero] } }));
        let units = board(json!({ "p1": { "field": [afflicted] }, "p2": { "field": [afflicted] } }));
        let heroes = hero_countered(&hero_countered(&plain, AI, 4, 2), HUMAN, 5, 3);
        for w in [&UNREAD, &GREEDY_EVAL] {
            let scored = |state: &GameState| evaluate(state, AI, NextSwing::Enemy, w);
            assert_eq!(scored(&units), scored(&lowered));
            assert_eq!(scored(&heroes), scored(&plain));
        }
    }

    #[test]
    fn r3822000_the_redacted_view_prices_the_counters_alike() {
        let vanilla = json!({ "def": VANILLA });
        let afflicted = json!({ "def": VANILLA, "counters": { "burn": 4 } });
        let plain = board(json!({ "p1": { "field": [vanilla] }, "p2": { "field": [vanilla] } }));
        let units = board(json!({ "p1": { "field": [vanilla] }, "p2": { "field": [afflicted] } }));
        let heroes = hero_countered(&plain, HUMAN, 0, 2);
        for afflicted in [&units, &heroes] {
            let seen = eval(&redact(afflicted, AI), AI) - eval(&redact(&plain, AI), AI);
            let true_gain = eval(afflicted, AI) - eval(&plain, AI);
            assert!(true_gain != 0.0);
            assert_close(seen, true_gain, 9);
        }
    }
}

/// R9738000: the fatigue (§2.4) a deck running out is about to deal its owner's hero over
/// `AI_AFFLICTION_TICKS` turn starts, counted with its Burn and Toxic.
mod r9738000_coming_fatigue {
    use super::*;
    use jackioh_ai::AI_AFFLICTION_TICKS;
    use jackioh_engine::state::PlayerModifier;
    use jackioh_engine::testkit::{HUMAN_HANDICAP, Handicap, Scenario};
    use jackioh_engine::{ModifierExpiry, ModifierKind, Slumber};

    const VANILLA: &str = "core-008";
    const INFINITE_RESERVES: &str = "core-075";
    const WAR_HERO: &str = "stinkyscapeplus-030";
    /// "Your opponent can draw at most 1 card each turn."
    const PALANTIR: &str = "classic-004";
    const FORCE_PROJECTOR: &str = "stinkyscapeplus-042";

    fn hv(life: i32) -> f64 {
        AI_EVAL.hero_health * (f64::from(life) * f64::from(HERO_HEALTH)).sqrt()
    }

    /// What `eval` gives the AI for `taken` life the human's hero, at `life`, is about to lose.
    fn worth_of(life: i32, taken: i32) -> f64 {
        AI_EVAL.hero_affliction * (hv(life) - hv(life - taken) + AI_EVAL.enemy_health * f64::from(taken))
    }

    /// The human's deck of `deck` cards and `backrow`, against an AI whose deck lasts; no turn ends by itself.
    fn emptying(deck: usize, backrow: Value, ours: Value) -> Scenario {
        register_cards();
        let mut s = scenario(json!({
            "seed": "r9738000",
            "p1": { "library": LONG_DECK, "backrow": ours },
            "p2": { "library": vec![VANILLA; deck], "backrow": backrow },
        }));
        for player in [AI, HUMAN] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    fn with_fatigue(state: &GameState, player: PlayerId, count: i32) -> GameState {
        let mut out = clone(state);
        out.players[player].fatigue_count = count;
        out
    }

    /// `state` with the human immune to fatigue (R4353020), which prices at nothing of its own.
    fn immune(state: &GameState) -> GameState {
        let mut out = clone(state);
        out.players[HUMAN].mods.push(PlayerModifier {
            id: "immune".to_string(),
            expiry: ModifierExpiry::Never,
            kind: ModifierKind::FatigueImmune,
        });
        out
    }

    #[test]
    fn r9738000_a_higher_fatigue_count_on_an_empty_deck_scores_worse_until_the_life_cap() {
        let state = board(json!({ "p1": {}, "p2": {} }));
        for player in [AI, HUMAN] {
            let state = with_health(&state, player, 20);
            let score = |count: i32| {
                let score = eval(&with_fatigue(&state, player, count), AI);
                if player == AI { score } else { -score }
            };
            // Four draws at a count of n deal 4n + 10: 10, 14 and 18 of the 19 life they may take.
            assert!(score(0) > score(1) && score(1) > score(2) && score(2) > score(3));
            assert_eq!(score(3), score(6));
        }
    }

    #[test]
    fn r9738000_a_deck_that_outlasts_the_coming_draws_scores_as_before() {
        let hard = Some(AI_DIFFICULTY.hard);
        for (handicap, lasts) in [(None, 4), (hard, 8)] {
            for player in [AI, HUMAN] {
                let differs = |deck: usize| {
                    let library = vec![VANILLA; deck];
                    let mut state =
                        board(json!({ "p1": { "library": library }, "p2": { "library": library } }));
                    state.players[player].handicap = handicap;
                    eval(&with_fatigue(&state, player, 0), AI) != eval(&with_fatigue(&state, player, 6), AI)
                };
                assert!(!differs(lasts), "{lasts} cards last");
                assert!(differs(lasts - 1), "{} cards do not", lasts - 1);
            }
        }
    }

    #[test]
    fn r9738000_the_predicted_fatigue_is_what_the_engine_deals() {
        let hard = AI_DIFFICULTY.hard;
        let sparse = Handicap {
            draw_every: Some(2),
            ..HUMAN_HANDICAP
        };
        let none = || json!([]);
        // The label, the scene, its handicap, Armor, Toxic, fatigue count, and the life the four turns take.
        let cases = [
            ("plain", emptying(0, none(), none()), None, 0, 0, 0, 10),
            ("counted", emptying(0, none(), none()), None, 0, 0, 2, 18),
            // 1 - 3, 2 - 2, 3 - 1, then 4 whole (R5183000).
            ("Armor that wears", emptying(0, none(), none()), None, 3, 0, 0, 6),
            ("a deck of 2", emptying(2, none(), none()), None, 0, 0, 0, 3),
            // Each turn's Toxic 4 and fatigue meet one pool of 5: 0, 1, 2 and 3 pass.
            (
                "Toxic and a pool",
                emptying(0, json!([FORCE_PROJECTOR]), none()),
                None,
                0,
                4,
                0,
                6,
            ),
            // Two draws a turn off 5 cards: the sixth to the eighth hurt.
            ("a Hard seat", emptying(5, none(), none()), Some(hard), 0, 0, 0, 6),
            (
                "every other turn",
                emptying(0, none(), none()),
                Some(sparse),
                0,
                0,
                0,
                3,
            ),
            (
                "a draw limit",
                emptying(0, none(), json!([PALANTIR])),
                Some(hard),
                0,
                0,
                0,
                10,
            ),
            // The first draw of a turn is a Token while the deck holds its card: turn 1's second takes it.
            (
                "S+ #30",
                emptying(1, json!([WAR_HERO]), none()),
                Some(hard),
                0,
                0,
                0,
                21,
            ),
            (
                "S+ #30 at one draw",
                emptying(1, json!([WAR_HERO]), none()),
                None,
                0,
                0,
                0,
                0,
            ),
        ];
        for (label, mut s, handicap, armor, toxic, count, expected) in cases {
            {
                let side = &mut s.state_mut().players[HUMAN];
                side.handicap = handicap;
                side.hero.armor = armor;
                side.hero_toxic = (toxic > 0).then_some(toxic);
                side.fatigue_count = count;
            }
            let life = s.state().players[HUMAN].hero.health;
            let mut spared = immune(s.state());
            spared.players[HUMAN].hero_toxic = None;
            let gain = eval(s.state(), AI) - eval(&spared, AI);
            for _ in 1..=AI_AFFLICTION_TICKS {
                s.end_turn();
                s.end_turn();
            }
            let taken = life - s.state().players[HUMAN].hero.health;
            assert_eq!(taken, expected, "{label}: the engine's");
            assert_close(gain, worth_of(life, taken), 9);
        }
    }

    #[test]
    fn r9738000_an_immune_player_and_infinite_reserves_are_charged_nothing() {
        let reads_fatigue = |state: &GameState| {
            eval(&with_fatigue(state, HUMAN, 0), AI) != eval(&with_fatigue(state, HUMAN, 6), AI)
        };
        let bare = emptying(0, json!([]), json!([]));
        assert!(reads_fatigue(bare.state()));
        assert!(!reads_fatigue(&immune(bare.state())));
        let reserves = emptying(0, json!([INFINITE_RESERVES]), json!([]));
        assert!(!reads_fatigue(reserves.state()));
        // R1839000: a Dormant card's text sleeps, so its controller's empty draws still hurt.
        let mut dormant = clone(reserves.state());
        let card = dormant.players[HUMAN].backrow[0].as_mut().expect("the Reserves");
        card.slumber = Some(Slumber { turns: Some(9) });
        assert!(reads_fatigue(&dormant));
    }

    #[test]
    fn r9738000_greedy_eval_reads_no_fatigue() {
        let state = board(json!({ "p1": {}, "p2": {} }));
        let scored = |state: &GameState| evaluate(state, AI, NextSwing::Enemy, &GREEDY_EVAL);
        for player in [AI, HUMAN] {
            assert_eq!(scored(&with_fatigue(&state, player, 6)), scored(&state));
        }
    }
}

/// R9517000: a pending steal (an Allure) banks `allured_share` of its Unit when the stealing side has room for
/// it, and `marked_share`, a destroy's, when it has none (R4205000).
mod pending_steals_9517 {
    use super::*;

    use jackioh_engine::testkit::{PlaceOnFieldOptions, Row, Scenario, ZoneSlot, find_instance, lock_zone};
    use jackioh_engine::{
        find_instance_mut, is_standing_unit, place_standing_on_field, remove_from_any_zone,
    };

    const KPOP: &str = "core-050"; // Unit 1/1, Cry: Allure an enemy permanent
    const PUNISH: &str = "classic-020"; // Field Spell: Activate, a Unit is destroyed at your next turn's start
    const DOOM: &str = "destroy a Unit at the start of your next turn";
    const VANILLA: &str = "core-008"; // 4/4
    const ROCK: &str = "core-066"; // 10/10 Indestructible
    const FIELD_SPELL: &str = "stand-in (2) Field Spell";
    const BIG: &str = "stand-in (0) 7/7";

    /// p1 with K-Pop Fanatics in hand, `field` and `backrow` on its side, against `theirs` in lanes 1 up.
    fn setup(field: Value, backrow: Value, theirs: &[&str]) -> Scenario {
        register_cards();
        let theirs: Vec<Value> = theirs
            .iter()
            .enumerate()
            .map(|(index, def)| json!({ "def": def, "lane": index + 1 }))
            .collect();
        scenario(json!({
            "seed": "pending-steals",
            "p1": { "hand": [KPOP, KPOP, VANILLA], "field": field, "backrow": backrow, "mana": 10 },
            "p2": { "hand": [VANILLA], "field": theirs },
        }))
    }

    fn vanillas(lanes: &[i32]) -> Value {
        lanes
            .iter()
            .map(|lane| json!({ "def": VANILLA, "lane": lane }))
            .collect()
    }

    fn allure(s: &mut Scenario, zone: i32, target: &str) {
        s.play(
            KPOP,
            json!({ "zone": zone, "targets": [{ "pick": "instance", "instanceId": target }] }),
        );
    }

    fn doom(s: &mut Scenario, target: &str) {
        s.activate(
            PUNISH,
            json!({ "modes": [DOOM], "targets": [{ "pick": "instance", "instanceId": target }] }),
        );
    }

    fn theirs(s: &Scenario, lane: i32) -> String {
        s.unit(HUMAN, lane).expect("setup: p2's Unit").id
    }

    fn without_marks(state: &GameState) -> GameState {
        let mut bare = clone(state);
        bare.delayed.clear();
        bare.marks = None;
        bare
    }

    /// What the marks on `state` add to the AI's score.
    fn banked(state: &GameState) -> f64 {
        eval(state, AI) - eval(&without_marks(state), AI)
    }

    fn worth(state: &GameState, id: &str) -> f64 {
        let unit = find_instance(state, id).expect("the marked Unit is on the field");
        unit_worth(state, unit, &AI_EVAL, Prices::NONE)
    }

    fn assert_banks(state: &GameState, share: f64, id: &str) {
        assert_close(banked(state), share * worth(state, id), 9);
    }

    #[test]
    fn r9517000_an_allure_on_the_seats_own_unit_costs_it_the_same_share() {
        register_cards();
        let mut s = scenario(json!({
            "seed": "pending-steals",
            "active": "p2",
            "p1": { "hand": [VANILLA], "field": [VANILLA] },
            "p2": { "hand": [KPOP, VANILLA], "mana": 10 },
        }));
        let own = s.unit_at(AI, 1).id;
        allure(&mut s, 1, &own);
        assert_banks(s.state(), -AI_EVAL.allured_share, &own);
    }

    #[test]
    fn r9517000_an_allure_with_no_room_counts_as_a_destroy() {
        for def in [VANILLA, ROCK] {
            let mut s = setup(vanillas(&[2, 3, 4, 5]), json!([]), &[def]);
            let prey = theirs(&s, 1);
            allure(&mut s, 1, &prey);
            assert_banks(s.state(), AI_EVAL.marked_share, &prey);
        }
    }

    #[test]
    fn r9517000_an_empty_locked_zone_is_room_for_a_steal() {
        let mut s = setup(vanillas(&[2, 3, 4]), json!([]), &[VANILLA]);
        let prey = theirs(&s, 1);
        allure(&mut s, 1, &prey);
        let mut state = s.state().clone();
        lock_zone(
            &mut state,
            ZoneSlot {
                player: AI,
                row: Row::Units,
                lane: 5,
            },
        );
        assert_banks(&state, AI_EVAL.allured_share, &prey);
    }

    #[test]
    fn r9517000_steals_past_the_open_zones_count_as_destroys() {
        for first in [1, 2] {
            let mut s = setup(vanillas(&[3, 4]), json!([]), &[VANILLA, BIG]);
            let (taken, killed) = (theirs(&s, first), theirs(&s, 3 - first));
            allure(&mut s, 1, &taken);
            allure(&mut s, 2, &killed);
            let state = s.state();
            assert_close(
                banked(state),
                AI_EVAL.allured_share * worth(state, &taken) + AI_EVAL.marked_share * worth(state, &killed),
                9,
            );
        }
    }

    #[test]
    fn r9517000_a_giga_or_wide_unit_needs_its_whole_span() {
        // The free lanes beside K-Pop Fanatic in lane 1, and whether a GIGA (2 lanes) and a wide Unit (3) fit.
        for (held, giga_fits, wide_fits) in [
            (vec![3, 5], false, false),
            (vec![4, 5], true, false),
            (vec![5], true, true),
        ] {
            for (wide, fits) in [(false, giga_fits), (true, wide_fits)] {
                let mut s = setup(vanillas(&held), json!([]), &[VANILLA]);
                let prey = theirs(&s, 1);
                allure(&mut s, 1, &prey);
                let mut state = s.state().clone();
                let unit = find_instance_mut(&mut state, &prey).expect("the marked Unit");
                if wide {
                    unit.wide = Some(true);
                } else {
                    unit.giga = Some(true);
                }
                let share = if fits {
                    AI_EVAL.allured_share
                } else {
                    AI_EVAL.marked_share
                };
                assert_banks(&state, share, &prey);
            }
        }
    }

    #[test]
    fn r9517000_a_unit_standing_in_the_backrow_needs_a_backrow_zone() {
        let full_backrow: Value = (1..=5)
            .map(|lane| json!({ "def": FIELD_SPELL, "lane": lane }))
            .collect();
        for (field, backrow, share) in [
            (vanillas(&[2, 3, 4, 5]), json!([]), AI_EVAL.allured_share),
            (vanillas(&[]), full_backrow, AI_EVAL.marked_share),
        ] {
            let mut s = setup(field, backrow, &[VANILLA]);
            let prey = theirs(&s, 1);
            allure(&mut s, 1, &prey);
            let mut state = s.state().clone();
            let mut unit = find_instance(&state, &prey).expect("the marked Unit").clone();
            remove_from_any_zone(&mut state, &mut unit);
            let slot = ZoneSlot {
                player: HUMAN,
                row: Row::Backrow,
                lane: 1,
            };
            assert!(place_standing_on_field(
                &mut state,
                &mut unit,
                slot,
                PlaceOnFieldOptions { stack: None }
            ));
            let stood = find_instance(&state, &prey).expect("the Unit after the move");
            assert!(is_standing_unit(&state, stood), "setup: it stands in the backrow");
            assert_banks(&state, share, &prey);
        }
    }

    #[test]
    fn r9517000_a_unit_also_marked_for_a_destroy_counts_once_as_a_destroy() {
        // An Indestructible one ignores the destroy (R46), so its Allure counts.
        for (def, share) in [(VANILLA, AI_EVAL.marked_share), (ROCK, AI_EVAL.allured_share)] {
            for doomed_first in [true, false] {
                let mut s = setup(json!([]), json!([PUNISH]), &[def]);
                let prey = theirs(&s, 1);
                if doomed_first {
                    doom(&mut s, &prey);
                    allure(&mut s, 1, &prey);
                } else {
                    allure(&mut s, 1, &prey);
                    doom(&mut s, &prey);
                }
                assert_eq!(
                    s.state().marks.as_ref().map(Vec::len),
                    Some(2),
                    "setup: both marks wait"
                );
                assert_banks(s.state(), share, &prey);
            }
        }
    }

    #[test]
    fn r9517000_the_greedy_eval_reads_no_mark() {
        let mut s = setup(json!([]), json!([]), &[VANILLA]);
        let prey = theirs(&s, 1);
        allure(&mut s, 1, &prey);
        let greedy = |state: &GameState| evaluate(state, AI, NextSwing::Enemy, &GREEDY_EVAL);
        assert_eq!(greedy(s.state()), greedy(&without_marks(s.state())));
    }
}
