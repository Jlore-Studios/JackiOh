//! Crit X (E1, R5865000 to R5865003) in the AI. R5865500: the static damage reads (`face_threat`, the Taunt
//! walk, `ready_gap`, the move order's trades and the reply's blows) count a sure crit's double and Pierce and
//! no chance crit, and a unit's worth prices every crit's expected extra damage (`KeywordWeights::crit`, at
//! the live odds: Bad Luck Protection and luck). R5865501: the lethal solver proves a line that a chance crit
//! could swing only when it also wins on reseeded copies of each world (`AI_CRIT_LETHAL_RESEEDS`).
//!
//! Each board grants Crit to a vanilla body, as `pierce.rs` grants Pierce. The cards: Mr. Vanilla 4/4 (Core
//! #8), Zoomerbin Oomen 1/2 (Core #67).

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, ai_options, budget_counter, close, register_cards};

const VANILLA: &str = "core-008";
const OOMEN: &str = "core-067";
const LIBRARY: &[&str] = &["core-008", "core-011", "core-008", "core-011"];

fn board(setup: Value) -> GameState {
    register_cards();
    scenario(setup).state().clone()
}

fn unit_id(state: &GameState, player: PlayerId, def_id: &str) -> String {
    active_units_of(state, player)
        .into_iter()
        .find(|unit| unit.def_id == def_id)
        .map(|unit| unit.id.clone())
        .expect("the unit stands on the field")
}

fn grant(state: &mut GameState, player: PlayerId, def_id: &str, keyword: Keyword) {
    let id = unit_id(state, player, def_id);
    find_instance_mut(state, &id)
        .expect("the unit")
        .granted_keywords
        .push(keyword);
}

fn crit(n: i32) -> Keyword {
    Keyword::Crit { n }
}

mod r5865500_static_reads {
    use super::*;

    /// The enemy's Vanilla 4/4 swings at the AI's face: 8 on a sure crit, by Crit 100 or by a count of misses
    /// that leaves its Crit 50 sure (R5865001); 4 on a chance crit, which counts none.
    #[test]
    fn r5865500_face_threat_doubles_a_sure_crit_and_counts_no_chance_crit() {
        for (n, spent, threat) in [(0, None, 4), (100, None, 8), (50, None, 4), (50, Some(50), 8)] {
            let mut state = board(json!({
                "seed": "ai-crit-face",
                "p2": { "field": [VANILLA] },
            }));
            if n > 0 {
                grant(&mut state, HUMAN, VANILLA, crit(n));
            }
            let id = unit_id(&state, HUMAN, VANILLA);
            find_instance_mut(&mut state, &id).expect("the unit").crit_spent = spent;
            assert_eq!(face_threat(&state, HUMAN), threat, "Crit {n}, spent {spent:?}");
        }
    }

    /// The Oomen's 1 meets the AI's Armor 2: nothing, unless a sure crit doubles it to 2 and pierces.
    #[test]
    fn r5865500_a_sure_crit_pierces_the_heros_armor_in_the_threat() {
        for (n, threat) in [(0, 0), (50, 0), (100, 2)] {
            let mut state = board(json!({
                "seed": "ai-crit-armor",
                "p1": { "armor": 2 },
                "p2": { "field": [OOMEN] },
            }));
            if n > 0 {
                grant(&mut state, HUMAN, OOMEN, crit(n));
            }
            assert_eq!(face_threat(&state, HUMAN), threat, "Crit {n}");
        }
    }

    #[test]
    fn r5865500_ready_gap_counts_a_sure_crit_and_no_chance_crit() {
        for (n, gap) in [(0, 4.0), (50, 4.0), (100, 0.0)] {
            let mut state = board(json!({
                "seed": "ai-crit-gap",
                "p1": { "field": [VANILLA] },
                "p2": { "health": 8 },
            }));
            if n > 0 {
                grant(&mut state, AI, VANILLA, crit(n));
            }
            assert_eq!(ready_gap(&state, AI), gap, "Crit {n}");
        }
    }

    /// The odds: Crit over the bottom its misses left, each net luck point a draw more (R5865003).
    #[test]
    fn r5865500_the_odds_read_bad_luck_protection_and_luck() {
        let mut state = board(json!({
            "seed": "ai-crit-odds",
            "p1": { "field": [VANILLA] },
        }));
        let id = unit_id(&state, AI, VANILLA);
        let odds = |state: &GameState| crit_odds(state, find_instance(state, &id).expect("the unit"));
        assert_eq!(odds(&state), 0.0);
        grant(&mut state, AI, VANILLA, crit(25));
        close(odds(&state), 0.25);
        find_instance_mut(&mut state, &id).expect("the unit").crit_spent = Some(50);
        close(odds(&state), 0.5);
        grant(&mut state, AI, VANILLA, Keyword::Lucky { n: 1 });
        close(odds(&state), 0.75);
        grant(&mut state, AI, VANILLA, Keyword::Unlucky { n: 2 });
        close(odds(&state), 0.25);
        find_instance_mut(&mut state, &id).expect("the unit").crit_spent = Some(75);
        assert!(sure_crit(&state, find_instance(&state, &id).expect("the unit")));
        close(odds(&state), 1.0);
    }

    /// A unit's worth gains its crit's expected extra damage at Attack's weight; the frozen baseline none.
    #[test]
    fn r5865500_a_units_worth_prices_its_crits_expected_extra_damage() {
        let plain = board(json!({ "seed": "ai-crit-worth", "p1": { "field": [VANILLA] } }));
        let worth = |state: &GameState, w: &EvalWeights| {
            let unit = find_instance(state, &unit_id(state, AI, VANILLA)).expect("the unit");
            unit_worth(state, unit, w, Prices::NONE)
        };
        for (n, odds) in [(50, 0.5), (100, 1.0), (300, 1.0)] {
            let mut state = plain.clone();
            grant(&mut state, AI, VANILLA, crit(n));
            close(
                worth(&state, &AI_EVAL) - worth(&plain, &AI_EVAL),
                AI_EVAL.keyword.crit * AI_EVAL.attack * 4.0 * odds,
            );
            close(worth(&state, &GREEDY_EVAL), worth(&plain, &GREEDY_EVAL));
        }
        const { assert!(AI_EVAL.keyword.crit > 0.0) };
        assert_eq!(AI_EVAL.keyword.of(KeywordKind::Crit), Some(AI_EVAL.keyword.crit));
    }

    /// The AI's Vanilla 4/4 into an enemy 1/8: a kill it survives only on a sure crit, a good trade ahead of
    /// the hand's play; a chance crit's chip waits behind it.
    #[test]
    fn r5865500_a_sure_crit_kill_is_a_good_trade_ahead_of_the_plays() {
        for (n, ahead) in [(100, true), (50, false)] {
            let mut state = board(json!({
                "seed": "ai-crit-order",
                "p1": { "hand": [VANILLA], "field": [VANILLA] },
                "p2": { "field": [{ "def": OOMEN, "statsOverride": { "attack": 1, "health": 8 } }] },
            }));
            grant(&mut state, AI, VANILLA, crit(n));
            let target = active_units_of(&state, HUMAN)[0].id.clone();
            let actions = candidate_actions(&state, AI, Prices::NONE);
            let attack = actions
                .iter()
                .position(
                    |action| matches!(action, ActionBody::Attack { target_id, .. } if *target_id == target),
                )
                .expect("the attack on the enemy unit is a candidate");
            let play = actions
                .iter()
                .position(|action| matches!(action, ActionBody::Play { .. }))
                .expect("the hand card's play is a candidate");
            assert_eq!(
                attack < play,
                ahead,
                "Crit {n}: the attack at {attack}, the play at {play}"
            );
        }
    }
}

mod r5865501_lethal {
    use super::*;

    /// The AI's Vanilla 4/4 against a hero at 8 with nothing to wall it.
    fn swing_for_eight(n: i32) -> GameState {
        let mut state = board(json!({
            "seed": "ai-crit-lethal",
            "p1": { "field": [VANILLA], "library": LIBRARY },
            "p2": { "health": 8, "library": LIBRARY },
        }));
        grant(&mut state, AI, VANILLA, crit(n));
        state
    }

    fn worlds(state: &GameState, seed: &str) -> Vec<GameState> {
        let public = redact(state, AI);
        let mut rng = create_rng(seed, 0);
        (0..AI_BUDGET.determinizations)
            .map(|_| determinize(&public, AI, &mut rng, DeterminizeOptions::default()))
            .collect()
    }

    fn face_swing(state: &GameState) -> ActionBody {
        legal_actions(state, AI)
            .into_iter()
            .find(|action| matches!(action, ActionBody::Attack { target_id, .. } if target_id.starts_with("hero")))
            .expect("the swing at the hero is legal")
    }

    fn wins(world: &GameState) -> bool {
        let next = simulate(world, AI, &face_swing(world), &budget_counter(), Prices::NONE);
        matches!(next, Some(Ok(next)) if next.result.is_some_and(|result| result.winner.player() == Some(AI)))
    }

    #[test]
    fn r5865501_a_sure_crit_lethal_is_found_and_played() {
        let state = swing_for_eight(100);
        let dets = worlds(&state, "ai-crit-sure");
        let line = find_lethal(&dets, AI, &budget_counter(), AI_BUDGET.lethal_nodes, Prices::NONE);
        assert_eq!(line, Some(vec![face_swing(&state)]));
        let decision = decide(&state, AI, &mut ai_options("ai-crit-sure", AI_BUDGET)).expect("a decision");
        assert_eq!(decision.reason, DecisionReason::Lethal);
        assert_eq!(decision.action, face_swing(&state));
    }

    /// Worlds on each of which the Crit 50 swing crits and wins: the walk finds it on the first, yet the
    /// reseeded copies refuse it, so no chance crit is proved lethal.
    #[test]
    fn r5865501_a_chance_crit_that_won_on_every_world_is_no_proved_lethal() {
        let state = swing_for_eight(50);
        let lucky = (0..200)
            .map(|at| worlds(&state, &format!("ai-crit-chance-{at}")))
            .find(|dets| dets.iter().all(wins))
            .expect("some worlds all crit within 200 tries (one in eight each)");
        assert!(chance_crits_in_play(&lucky[0]));
        let line = find_lethal(
            &lucky,
            AI,
            &budget_counter(),
            AI_BUDGET.lethal_nodes,
            Prices::NONE,
        );
        assert_eq!(line, None);
    }

    /// Without a chance crit in play, no world is reseeded: the plain swing at a hero at 4 is proved.
    #[test]
    fn r5865501_a_lethal_with_no_chance_crit_is_proved_as_before() {
        let mut state = swing_for_eight(0);
        state.players[HUMAN].hero.health = 4;
        let dets = worlds(&state, "ai-crit-plain");
        assert!(!chance_crits_in_play(&dets[0]));
        let line = find_lethal(&dets, AI, &budget_counter(), AI_BUDGET.lethal_nodes, Prices::NONE);
        assert_eq!(line, Some(vec![face_swing(&state)]));
    }
}
