//! The opponent's reply (https://github.com/Jlore-Studios/JackiOh/blob/636d34b9a749d069264b438f761b82c9238e2bd7/docs/polish/3-ai.md "The opponent's reply", SPEC §9.9): after a line hands the
//! opponent the turn, it swings by a fixed trading rule and ends its turn, every step a real `reduce`
//! costing one node; the line is scored at the seat's next decision. Boards are `scenario()`s with the AI
//! as p1 on turn 9, ended through the reducer so `simulateReply` plays p2's turn 10. #1036's tests also
//! show the opponent using the Activates it can see, never a face-down one.

use jackioh_ai::*;
use jackioh_engine::config::{AI_DIFFICULTY, AI_TUTORIAL, DIFFICULTIES};
use jackioh_engine::testkit::*;

use super::support::{
    AI, HUMAN, TWO_GUNS, act, all_out_attack, in_graveyard, install_two_guns, is_legal, on_field, row,
    run_puzzle, trace,
};

const TURN: i32 = 9;
const LIBRARY: &[&str] = &["core-008", "core-011", "core-008", "core-011"];
/// C #20 The Power to Punish: "Activate: Choose one: Deal {damage} damage; …", once per turn.
const PUNISH: &str = "classic-020";
/// #98 Heroic Power, whose power is an `activate` (R752).
const HEROIC: &str = "core-098";
const CRACKER: &str = "classic-006";
const BARKER: &str = "classicplus-013";
const GREASER: &str = "meditative-100";
/// FvH #101 Dangerous Variant: its Start of turn is a Discover.
const DANGEROUS_VARIANT: &str = "felinorsvshumans-101";

fn spread(base: Value, over: Option<&Value>) -> Value {
    let mut out = base;
    if let (Some(target), Some(Value::Object(extra))) = (out.as_object_mut(), over) {
        for (key, value) in extra {
            target.insert(key.clone(), value.clone());
        }
    }
    out
}

fn body(literal: Value) -> ActionBody {
    json_as(literal)
}

fn handed_over(setup: Value) -> GameState {
    jackioh_cards::register_all();
    let mut options = spread(
        json!({ "seed": "reply", "active": "p1", "turn": TURN }),
        Some(&setup),
    );
    options["p1"] = spread(json!({ "library": LIBRARY }), setup.get("p1"));
    options["p2"] = spread(json!({ "library": LIBRARY }), setup.get("p2"));
    let s = scenario(options);
    let ended = act(s.state(), AI, &ActionBody::EndTurn);
    assert_eq!(ended.active, HUMAN);
    assert_eq!(ended.turn, TURN + 1);
    ended
}

mod simulate_reply {
    use super::*;

    #[test]
    fn b41_swings_an_unblocked_unit_at_the_open_face_ends_the_turn_and_stops_at_the_seats_next_main_phase() {
        let state = handed_over(json!({ "p2": { "field": ["core-008"] } }));
        let counter = create_node_counter(20, None);
        let after = simulate_reply(&state, AI, &counter, &hidden_card_ids(&state, AI), Prices::NONE);
        assert!(after.is_some());
        let reply = after.expect("a reply");
        assert!(reply.result.is_none());
        assert_eq!(reply.active, AI);
        assert_eq!(reply.turn, TURN + 2);
        assert_eq!(reply.phase, Phase::Main);
        assert!(reply.pending.is_none());
        assert_eq!(reply.players[AI].hero.health, 26);
        assert_eq!(counter.used(), 2);
    }

    #[test]
    fn b41_takes_lethal_when_the_face_is_in_reach() {
        let state = handed_over(json!({ "p1": { "health": 4 }, "p2": { "field": ["core-008"] } }));
        let reply = simulate_reply(
            &state,
            AI,
            &create_node_counter(20, None),
            &hidden_card_ids(&state, AI),
            Prices::NONE,
        )
        .expect("a reply");
        assert_eq!(
            reply.result.map(|result| result.winner),
            Some(Winner::from(HUMAN))
        );
    }

    #[test]
    fn b41_does_not_throw_a_unit_into_a_defense_position_wall_it_cannot_hurt_and_ends_its_turn_instead() {
        let state = handed_over(json!({
            "p1": { "field": [{ "def": "core-025", "position": "DEF" }] },
            "p2": { "field": ["core-008"] },
        }));
        let counter = create_node_counter(20, None);
        let reply = simulate_reply(&state, AI, &counter, &hidden_card_ids(&state, AI), Prices::NONE)
            .expect("a reply");
        assert!(on_field(&reply, HUMAN, "core-008"));
        assert_eq!(reply.players[AI].hero.health, 30);
        assert_eq!(reply.active, AI);
        assert_eq!(counter.used(), 2);
    }

    fn duelist_of(state: &GameState) -> CardInstance {
        active_units_of(state, HUMAN)
            .into_iter()
            .find(|unit| unit.def_id == "core-045")
            .cloned()
            .expect("Deft Duelist is on p2's field")
    }

    #[test]
    fn switches_a_deft_unit_out_of_defense_position_and_swings_it_at_the_open_face() {
        let state = handed_over(json!({ "p2": { "field": [{ "def": "core-045", "position": "DEF" }] } }));
        let counter = create_node_counter(20, None);
        let reply = simulate_reply(&state, AI, &counter, &hidden_card_ids(&state, AI), Prices::NONE)
            .expect("a reply");
        assert_eq!(reply.players[AI].hero.health, 26);
        assert_eq!(unit_view(&reply, &duelist_of(&reply)).position, Position::Atk);
        assert_eq!(reply.active, AI);
        assert_eq!(counter.used(), 3);
    }

    #[test]
    fn keeps_a_deft_unit_in_defense_position_when_no_attack_after_the_switch_is_its_own() {
        let state = handed_over(json!({
            "p1": { "field": [{ "def": "core-025", "position": "DEF" }] },
            "p2": { "field": [{ "def": "core-045", "position": "DEF" }] },
        }));
        let counter = create_node_counter(20, None);
        let reply = simulate_reply(&state, AI, &counter, &hidden_card_ids(&state, AI), Prices::NONE)
            .expect("a reply");
        assert_eq!(unit_view(&reply, &duelist_of(&reply)).position, Position::Def);
        assert_eq!(reply.players[AI].hero.health, 30);
        assert_eq!(counter.used(), 2);
    }

    #[test]
    fn b41_trades_into_a_unit_worth_more_than_the_face_damage_it_gives_up() {
        let state = handed_over(json!({ "p1": { "field": ["core-020"] }, "p2": { "field": ["core-019"] } }));
        let reply = simulate_reply(
            &state,
            AI,
            &create_node_counter(20, None),
            &hidden_card_ids(&state, AI),
            Prices::NONE,
        )
        .expect("a reply");
        assert!(in_graveyard(&reply, AI, "core-020"));
        assert_eq!(reply.players[AI].hero.health, 30);
    }

    #[test]
    fn kills_a_vanilla_4_4_rather_than_a_reborn_5_5_that_comes_straight_back() {
        // Professor Curvature's Radiant 6/6 kills either and survives. Mommy Barker's Radiant 4/2 Reborn,
        // buffed to 5/5, returns at its printed 4/2 on 1 health (§4.5 step 4): its kill removes less.
        let mut state = handed_over(json!({
            "p1": { "field": [{ "def": BARKER, "radiant": true }, "core-008"] },
            "p2": { "field": [{ "def": "core-077", "radiant": true }] },
        }));
        let barker = active_units_of(&state, AI)
            .into_iter()
            .find(|unit| unit.def_id == BARKER)
            .map(|unit| unit.id.clone())
            .expect("Mommy Barker is on p1's field");
        let unit = find_instance_mut(&mut state, &barker).expect("Mommy Barker");
        unit.buffs = AttackHealth { attack: 1, health: 3 };
        let view = unit_view(&state, find_instance(&state, &barker).expect("Mommy Barker"));
        assert_eq!((view.attack, view.health), (5, 5));

        let reply = simulate_reply(
            &state,
            AI,
            &create_node_counter(20, None),
            &hidden_card_ids(&state, AI),
            Prices::NONE,
        )
        .expect("a reply");
        assert!(in_graveyard(&reply, AI, "core-008"));
        let barker = find_instance(&reply, &barker).expect("Mommy Barker");
        assert!(
            unit_has(&reply, barker, KeywordKind::Reborn),
            "its Reborn is unspent"
        );
        assert_eq!(reply.players[AI].hero.health, 30);
    }

    #[test]
    fn stops_at_the_seats_own_start_of_turn_prompt_which_is_where_its_next_decision_begins() {
        let state = handed_over(json!({ "p1": { "backrow": ["core-065"] } }));
        let reply = simulate_reply(
            &state,
            AI,
            &create_node_counter(20, None),
            &hidden_card_ids(&state, AI),
            Prices::NONE,
        )
        .expect("a reply");
        assert_eq!(reply.active, AI);
        assert_eq!(reply.turn, TURN + 2);
        assert_eq!(reply.pending.as_ref().map(|pending| pending.player_id), Some(AI));
    }

    #[test]
    fn replays_the_units_the_seats_own_flood_bounced_into_the_opponents_hand_and_nothing_it_held_unseen() {
        jackioh_cards::register_all();
        let s = scenario(json!({
            "seed": "reply-flood",
            "active": "p1",
            "turn": TURN,
            "p1": { "hand": ["core-017"], "mana": 4, "library": LIBRARY },
            "p2": { "field": ["core-019"], "hand": ["core-008"], "library": LIBRARY },
        }));
        let hidden = hidden_card_ids(s.state(), AI);
        let menace = s.unit(HUMAN, 1).map(|card| card.id.clone()).unwrap_or_default();
        assert!(!hidden.contains(&menace));

        // Flood bounces Midrange Menace; p1 has nothing left to do, so R82 ends its turn (p2's turn 10).
        let flood = s.hand(AI).first().map(|card| card.id.clone()).unwrap_or_default();
        let ended = act(
            s.state(),
            AI,
            body(json!({ "type": "play", "instanceId": flood })),
        );
        assert_eq!(ended.active, HUMAN);
        assert_eq!(ended.turn, TURN + 1);
        assert!(ended.players[HUMAN].hand.iter().any(|card| card.id == menace));

        let reply = simulate_reply(&ended, AI, &create_node_counter(40, None), &hidden, Prices::NONE)
            .expect("a reply");
        assert!(on_field(&reply, HUMAN, "core-019"));
        assert!(!on_field(&reply, HUMAN, "core-008"));

        let blind = simulate_reply(
            &ended,
            AI,
            &create_node_counter(40, None),
            &hidden_card_ids(&ended, AI),
            Prices::NONE,
        )
        .expect("a reply");
        assert!(!on_field(&blind, HUMAN, "core-019"));
        assert!(!on_field(&blind, HUMAN, "core-008"));
    }

    #[test]
    fn returns_null_without_a_node_to_spend() {
        let state = handed_over(json!({ "p2": { "field": ["core-008"] } }));
        assert!(
            simulate_reply(
                &state,
                AI,
                &create_node_counter(0, None),
                &hidden_card_ids(&state, AI),
                Prices::NONE,
            )
            .is_none()
        );
    }
}

mod reply_score {
    use super::*;

    #[test]
    fn scores_a_passed_line_at_the_seats_next_decision_where_it_swings_first_less_its_unspent_crystals() {
        jackioh_cards::register_all();
        let s = scenario(json!({
            "seed": "reply-score",
            "active": "p1",
            "turn": TURN,
            "p1": { "mana": 2, "library": LIBRARY },
            "p2": { "field": ["core-008"], "library": LIBRARY },
        }));
        let ended = act(s.state(), AI, &ActionBody::EndTurn);
        assert_eq!(line_status(&ended, AI, TURN), LineStatus::Passed);
        assert_eq!(ended.players[AI].turn_log.unspent_at_end, Some(2));

        let after = simulate_reply(
            &ended,
            AI,
            &create_node_counter(20, None),
            &hidden_card_ids(&ended, AI),
            Prices::NONE,
        )
        .expect("a reply");
        let counter = create_node_counter(20, None);
        let score = reply_score(
            &ended,
            AI,
            TURN,
            &counter,
            &hidden_card_ids(&ended, AI),
            Prices::NONE,
        );
        assert_eq!(
            score,
            Some(
                evaluate_priced(&after, AI, NextSwing::Seat, &AI_EVAL, Prices::NONE)
                    - AI_EVAL.unspent_mana * 2.0
            )
        );
        assert_eq!(counter.used(), 2);
        assert_eq!(after.players[AI].hero.health, 26);
    }

    /// R4159000, R1010002, R1012001, R1012002, R1012003, R3479000: a replied finalist is scored by
    /// the hand eval alone at every tier, the tutorial opponent's included.
    #[test]
    fn r4159000_r1010002_r1012001_r1012002_r1012003_r3479000_a_finalist_is_scored_by_the_hand_eval_alone() {
        jackioh_cards::register_all();
        let tiers = [None, Some(AI_TUTORIAL)].into_iter().chain(
            DIFFICULTIES
                .iter()
                .map(|difficulty| Some(AI_DIFFICULTY[*difficulty])),
        );
        for handicap in tiers {
            let s = scenario(json!({
                "seed": "reply-hand-eval",
                "active": "p1",
                "turn": TURN,
                "p1": { "mana": 2, "library": LIBRARY },
                "p2": { "field": ["core-008"], "library": LIBRARY },
            }));
            let mut state = s.state().clone();
            state.players[AI].handicap = handicap;
            let ended = act(&state, AI, &ActionBody::EndTurn);
            assert_eq!(line_status(&ended, AI, TURN), LineStatus::Passed, "{handicap:?}");
            let unspent = ended.players[AI].turn_log.unspent_at_end.unwrap_or(0);
            let hidden = hidden_card_ids(&ended, AI);
            let after = simulate_reply(&ended, AI, &create_node_counter(20, None), &hidden, Prices::NONE)
                .expect("a reply");
            let next = if after.active == AI {
                NextSwing::Seat
            } else {
                NextSwing::Enemy
            };
            let hand = evaluate_priced(&after, AI, next, &AI_EVAL, Prices::NONE)
                + coming_mana(&ended, AI, &AI_EVAL)
                - coming_mana(&after, AI, &AI_EVAL)
                - AI_EVAL.unspent_mana * f64::from(unspent)
                + float_credit(&ended, AI, unspent, &AI_EVAL);
            let score = reply_score(
                &ended,
                AI,
                TURN,
                &create_node_counter(20, None),
                &hidden,
                Prices::NONE,
            );
            assert_eq!(score, Some(hand), "{handicap:?}");
        }
    }

    #[test]
    fn keeps_the_static_score_of_a_line_that_ended_the_game_with_no_node_spent() {
        jackioh_cards::register_all();
        let s = scenario(json!({
            "seed": "reply-over",
            "active": "p1",
            "turn": TURN,
            "p1": { "field": ["core-008"] },
            "p2": { "health": 3 },
        }));
        let attacker = s.unit(AI, 1).map(|card| card.id.clone()).unwrap_or_default();
        let won = act(
            s.state(),
            AI,
            &ActionBody::Attack {
                attacker_id: attacker,
                target_id: format!("hero-{HUMAN}"),
            },
        );
        assert_eq!(
            won.result.as_ref().map(|result| result.winner),
            Some(Winner::from(AI))
        );
        let counter = create_node_counter(20, None);
        assert_eq!(
            reply_score(&won, AI, TURN, &counter, &hidden_card_ids(&won, AI), Prices::NONE),
            Some(static_score(&won, AI, TURN, Prices::NONE))
        );
        assert_eq!(counter.used(), 0);
    }

    #[test]
    fn is_null_when_the_counter_runs_out_during_the_reply() {
        let state = handed_over(json!({ "p2": { "field": ["core-008"] } }));
        assert!(
            reply_score(
                &state,
                AI,
                TURN,
                &create_node_counter(1, None),
                &hidden_card_ids(&state, AI),
                Prices::NONE,
            )
            .is_none()
        );
    }
}

mod own_start_of_turn_prompt_r9457000 {
    use super::*;

    /// The AI's turn just passed with a Dangerous Variant out, and what its reply alone costs and reaches.
    fn passed() -> (GameState, GameState, usize) {
        let ended = handed_over(json!({ "p1": { "field": [DANGEROUS_VARIANT] } }));
        let counter = create_node_counter(40, None);
        let asked = simulate_reply(&ended, AI, &counter, &hidden_card_ids(&ended, AI), Prices::NONE)
            .expect("a reply");
        assert_eq!(asked.pending.as_ref().map(|pending| pending.player_id), Some(AI));
        (ended, asked, counter.used())
    }

    fn scored(ended: &GameState, nodes: usize) -> (Option<f64>, usize) {
        let counter = create_node_counter(nodes, None);
        let hidden = hidden_card_ids(ended, AI);
        let score = reply_score(ended, AI, TURN, &counter, &hidden, Prices::NONE);
        (score, counter.used())
    }

    /// `reply_score`'s reading of a reply that reached `after`.
    fn read_at(ended: &GameState, after: &GameState) -> f64 {
        let unspent = ended.players[AI].turn_log.unspent_at_end.unwrap_or(0);
        evaluate_priced(after, AI, NextSwing::Seat, &AI_EVAL, Prices::NONE) + coming_mana(ended, AI, &AI_EVAL)
            - coming_mana(after, AI, &AI_EVAL)
            - AI_EVAL.unspent_mana * f64::from(unspent)
            + float_credit(ended, AI, unspent, &AI_EVAL)
    }

    #[test]
    fn r9457000_a_reply_ending_on_the_seats_start_of_turn_prompt_is_scored_answered() {
        let (ended, asked, _) = passed();
        let (answered, _) =
            own_prompt_answered(&asked, AI, &create_node_counter(40, None), Prices::NONE).expect("answered");
        assert!(answered.pending.is_none());
        assert_eq!((answered.active, answered.phase), (AI, Phase::Main));
        assert!(!on_field(&answered, AI, DANGEROUS_VARIANT), "it transformed");

        let (score, _) = scored(&ended, 40);
        assert_eq!(score, Some(read_at(&ended, &answered)));
        assert!(score > Some(read_at(&ended, &asked)), "{score:?}");
    }

    #[test]
    fn r9457000_a_counter_spent_on_that_answer_cuts_the_reply() {
        let (ended, _, replied) = passed();
        let (score, spent) = scored(&ended, 40);
        assert!(score.is_some());
        assert!(spent > replied + 1, "an answer a node: {spent} after {replied}");
        for nodes in replied..spent {
            assert_eq!(scored(&ended, nodes).0, None, "{nodes} of {spent} nodes");
        }
        assert_eq!(scored(&ended, spent), (score, spent));
    }
}

mod duos_life_r964000 {
    use super::*;

    fn with_pool(state: &GameState, spent: bool) -> GameState {
        let mut out = state.clone();
        out.players[AI].duos = Some(DuosLife {
            pool: 20,
            pool_cap: 20,
            spent,
            own_start: None,
        });
        out
    }

    #[test]
    fn r964000_a_20_damage_face_hit_is_no_win_against_an_unspent_duos_seat() {
        let state = handed_over(json!({ "p1": { "health": 20 } }));
        assert_eq!(reply_face_value(&state, AI, 20), AI_EVAL.win, "a 1v1 hero at 20");

        let unspent = with_pool(&state, false);
        let chip = reply_face_value(&unspent, AI, 20);
        assert_eq!(chip, AI_REPLY.face_per_damage * 20.0, "20 own HP and a 20 pool");
        assert!(chip < AI_EVAL.win);
        assert_eq!(reply_face_value(&unspent, AI, 40), AI_EVAL.win, "all 40 of it");

        assert_eq!(reply_face_value(&with_pool(&state, true), AI, 20), AI_EVAL.win);
    }
}

mod visible_activations {
    use super::*;

    /// What `reply_score` gives a passed line the opponent's reply wins: its loss less the unspent crystals.
    fn loss_score(state: &GameState) -> Option<f64> {
        let unspent = state.players[AI].turn_log.unspent_at_end.unwrap_or(0);
        Some(-AI_EVAL.win + f64::from(TURN + 1) - AI_EVAL.unspent_mana * f64::from(unspent))
    }

    fn winner(state: &GameState) -> Option<Winner> {
        state.result.map(|result| result.winner)
    }

    /// p2 sets a Cloaked Toe Cracker face-down on turn 8; both seats end their turns: its Reveal is on
    /// offer on p2's turn 10 (R783006).
    fn cracker_set() -> GameState {
        jackioh_cards::register_all();
        let s = scenario(json!({
            "seed": "reply-unseen",
            "active": "p2",
            "turn": TURN - 1,
            "p1": { "hand": ["core-008"], "library": LIBRARY },
            "p2": { "hand": [CRACKER, "core-008"], "library": LIBRARY },
        }));
        let cracker = s
            .hand(HUMAN)
            .into_iter()
            .find(|card| card.def_id == CRACKER)
            .map(|card| card.id)
            .expect("the Toe Cracker");
        let set = act(
            s.state(),
            HUMAN,
            ActionBody::Play {
                instance_id: cracker,
                zone: Some(ZoneChoice {
                    row: Row::Backrow,
                    lane: 1,
                    player: None,
                    place: None,
                }),
                x: None,
                embiggen: None,
                equip: None,
                tributes: None,
                targets: None,
                modes: None,
                plague: None,
                face_down: Some(RevealAt::Cloaked),
            },
        );
        let handed = act(&set, HUMAN, &ActionBody::EndTurn);
        assert_eq!(handed.active, AI);
        let back = act(&handed, AI, &ActionBody::EndTurn);
        assert_eq!(back.active, HUMAN);
        assert_eq!(back.turn, TURN + 1);
        back
    }

    fn reveal_offered(state: &GameState, id: &str) -> bool {
        legal_actions(state, HUMAN).iter().any(|action| {
            matches!(action, ActionBody::Activate { instance_id, ability, .. }
                if instance_id.as_str() == id && ability.as_deref() == Some(alt_play::CLOAKED_REVEAL))
        })
    }

    #[test]
    fn a_face_up_power_to_punish_is_lethal_on_the_seat_at_2_health_and_the_line_scores_as_that_loss() {
        let state = handed_over(json!({ "p1": { "health": 2 }, "p2": { "backrow": [PUNISH] } }));
        let reply = simulate_reply(
            &state,
            AI,
            &create_node_counter(20, None),
            &hidden_card_ids(&state, AI),
            Prices::NONE,
        )
        .expect("a reply");
        assert_eq!(reply.turn, TURN + 1);
        assert_eq!(winner(&reply), Some(Winner::from(HUMAN)));

        assert_eq!(line_status(&state, AI, TURN), LineStatus::Passed);
        let score = reply_score(
            &state,
            AI,
            TURN,
            &create_node_counter(20, None),
            &hidden_card_ids(&state, AI),
            Prices::NONE,
        );
        assert_eq!(score, loss_score(&state));
    }

    #[test]
    fn a_heroic_power_that_rolled_ping_is_lethal_on_the_seat_at_1_health_through_its_listed_activate() {
        let mut state = handed_over(json!({ "p1": { "health": 1 }, "p2": { "backrow": [HEROIC] } }));
        let id = state.players[HUMAN]
            .backrow
            .iter()
            .flatten()
            .find(|card| card.def_id == HEROIC)
            .map(|card| card.id.clone())
            .expect("the Heroic Power");
        find_instance_mut(&mut state, &id)
            .expect("the Heroic Power")
            .memory
            .insert(subsystems::POWER_KEY.to_string(), json!("ping"));
        assert!(is_legal(
            &state,
            HUMAN,
            ActionBody::Activate {
                instance_id: id,
                ability: Some("ping".into()),
                targets: Some(vec![Selection::Hero { player: AI }]),
                modes: None,
                tributes: None,
            }
        ));

        let reply = simulate_reply(
            &state,
            AI,
            &create_node_counter(20, None),
            &hidden_card_ids(&state, AI),
            Prices::NONE,
        )
        .expect("a reply");
        assert_eq!(winner(&reply), Some(Winner::from(HUMAN)));
        let score = reply_score(
            &state,
            AI,
            TURN,
            &create_node_counter(20, None),
            &hidden_card_ids(&state, AI),
            Prices::NONE,
        );
        assert_eq!(score, loss_score(&state));
    }

    #[test]
    fn tries_the_activation_aimed_at_the_seats_hero_first_so_a_busy_board_never_hides_the_lethal() {
        let state = handed_over(json!({
            "p1": { "health": 2, "field": ["core-008", "core-008", "core-008", "core-008"] },
            "p2": { "backrow": [PUNISH] },
        }));
        let at_hero = legal_actions(&state, HUMAN)
            .iter()
            .filter(|action| matches!(action, ActionBody::Activate { .. }))
            .position(|action| {
                matches!(action, ActionBody::Activate { targets: Some(targets), .. }
                    if targets.contains(&Selection::Hero { player: AI }))
            })
            .expect("Punish's hit on p1's hero");
        assert!(at_hero >= AI_REPLY.visible_activations as usize);

        let reply = simulate_reply(
            &state,
            AI,
            &create_node_counter(20, None),
            &hidden_card_ids(&state, AI),
            Prices::NONE,
        )
        .expect("a reply");
        assert_eq!(winner(&reply), Some(Winner::from(HUMAN)));
    }

    const VANILLA: &str = "core-008";
    const CANNON_V3: &str = "stinkyscape-052";
    /// S #60 Cannon mk5: "Activate: Deal 8 damage to an enemy Unit."
    const CANNON_V5: &str = "stinkyscape-060";

    fn replied(state: &GameState) -> GameState {
        simulate_reply(
            state,
            AI,
            &create_node_counter(60, None),
            &hidden_card_ids(state, AI),
            Prices::NONE,
        )
        .expect("a reply")
    }

    /// R4515000: the reply tries the Cannon's best target first, so the Greaser in lane 5 is in its reach.
    #[test]
    fn r4515000_a_cannon_v5_facing_five_units_destroys_the_most_valuable_in_lane_5() {
        let state = handed_over(json!({
            "p1": { "field": row(json!(VANILLA), GREASER) },
            "p2": { "field": [CANNON_V5] },
        }));
        let reply = replied(&state);
        assert!(
            in_graveyard(&reply, AI, GREASER),
            "{:?}",
            reply.players[AI].graveyard
        );
    }

    #[test]
    fn r4515000_of_two_cannons_the_reply_fires_the_second_at_the_lane_5_unit() {
        let state = handed_over(json!({
            "p1": { "field": row(json!({ "def": VANILLA, "statsOverride": { "attack": 3, "health": 6 } }), GREASER) },
            "p2": { "field": [{ "def": CANNON_V3, "lane": 1 }, { "def": CANNON_V5, "lane": 2 }] },
        }));
        let reply = replied(&state);
        assert!(
            in_graveyard(&reply, AI, GREASER),
            "{:?}",
            reply.players[AI].graveyard
        );
    }

    #[test]
    fn r4515000_a_card_with_two_activates_has_both_tried_in_the_reply() {
        install_two_guns();
        let state = handed_over(json!({
            "p1": { "field": row(json!(VANILLA), GREASER) },
            "p2": { "field": [TWO_GUNS] },
        }));
        let abilities: Vec<Option<String>> = legal_actions(&state, HUMAN)
            .into_iter()
            .filter_map(|action| match action {
                ActionBody::Activate { ability, .. } => Some(ability),
                _ => None,
            })
            .collect();
        for gun in ["ping", "snipe"] {
            assert!(abilities.contains(&Some(gun.to_string())), "{gun}: {abilities:?}");
        }
        let reply = replied(&state);
        assert!(
            in_graveyard(&reply, AI, GREASER),
            "{:?}",
            reply.players[AI].graveyard
        );
    }

    #[test]
    fn never_reveals_a_card_set_face_down_that_the_seat_cannot_see() {
        let state = cracker_set();
        let set = state.players[HUMAN].backrow[0]
            .as_ref()
            .expect("the set Toe Cracker");
        assert!(set.set_as.is_some());
        assert!(reveal_offered(&state, &set.id));

        let reply = simulate_reply(
            &state,
            AI,
            &create_node_counter(40, None),
            &hidden_card_ids(&state, AI),
            Prices::NONE,
        )
        .expect("a reply");
        let still = reply.players[HUMAN].backrow[0].as_ref().expect("still set");
        assert_eq!(still.id, set.id);
        assert!(still.set_as.is_some());
        assert!(!on_field(&reply, HUMAN, CRACKER));
        assert_eq!(reply.players[AI].hero.health, state.players[AI].hero.health);
    }

    #[test]
    fn never_reveals_a_card_a_determinization_filled_in_face_down() {
        let state = cracker_set();
        let public = redact(&state, AI);
        let mut checked = 0;
        for n in 0..300 {
            let world = determinize(
                &public,
                AI,
                &mut create_rng(&format!("reply-unseen-{n}"), 0),
                DeterminizeOptions::default(),
            );
            let Some(set) = world.players[HUMAN].backrow[0].as_ref() else {
                continue;
            };
            if set.set_as.map(|set_as| set_as.reveal) != Some(RevealAt::Cloaked) {
                continue;
            }
            assert!(reveal_offered(&world, &set.id));
            let reply = simulate_reply(
                &world,
                AI,
                &create_node_counter(40, None),
                &hidden_card_ids(&world, AI),
                Prices::NONE,
            )
            .expect("a reply");
            let still = reply.players[HUMAN].backrow[0].as_ref().expect("still set");
            assert_eq!(still.id, set.id);
            assert!(still.set_as.is_some());
            assert_eq!(reply.players[AI].hero.health, world.players[AI].hero.health);
            checked += 1;
            if checked == 3 {
                break;
            }
        }
        assert!(checked > 0, "no world filled the set card in as a Cloaked set");
    }

    #[test]
    fn decide_heals_rather_than_pass_at_2_health_into_a_face_up_power_to_punish() {
        jackioh_cards::register_all();
        let s = scenario(json!({
            "seed": "reply-decide-heal",
            "active": "p1",
            "turn": TURN,
            "p1": { "health": 2, "mana": 2, "hand": ["core-005", "core-008"], "library": LIBRARY },
            "p2": { "backrow": [PUNISH], "hand": ["core-005"], "library": LIBRARY },
        }));
        let stockpile = s
            .hand(AI)
            .into_iter()
            .find(|card| card.def_id == "core-005")
            .map(|card| card.id)
            .expect("the Stockpile");
        let decision = decide(
            s.state(),
            AI,
            &mut AiOptions::new(create_rng("reply-decide-heal", 0)),
        )
        .expect("a decision");
        assert!(
            matches!(&decision.action, ActionBody::Play { instance_id, .. } if *instance_id == stockpile),
            "{:?}",
            decision.action
        );
    }

    #[test]
    fn decide_exiles_a_face_up_power_to_punish_rather_than_play_a_bigger_body_and_pass_into_it() {
        jackioh_cards::register_all();
        let s = scenario(json!({
            "seed": "reply-decide-exile",
            "active": "p1",
            "turn": TURN,
            "p1": { "health": 2, "hand": ["core-034", "core-025"], "library": LIBRARY },
            "p2": { "backrow": [PUNISH], "hand": ["core-005"], "library": LIBRARY },
        }));
        let collateral = s
            .hand(AI)
            .into_iter()
            .find(|card| card.def_id == "core-034")
            .map(|card| card.id)
            .expect("the Collateral Damage");
        let punish = s.backrow(HUMAN, 1).map(|card| card.id).expect("the Punish");
        let decision = decide(
            s.state(),
            AI,
            &mut AiOptions::new(create_rng("reply-decide-exile", 0)),
        )
        .expect("a decision");
        assert!(
            matches!(&decision.action, ActionBody::Play { instance_id, targets: Some(targets), .. }
                if *instance_id == collateral
                    && targets.contains(&Selection::Instance { instance_id: punish.clone() })),
            "{:?}",
            decision.action
        );
    }
}

mod open_lethal_1634 {
    use super::*;

    #[test]
    fn r5027000_takes_a_lethal_that_needs_both_attacks_over_a_kill_worth_more_than_one_hit() {
        let state = handed_over(json!({
            "p1": { "health": 8, "field": ["core-008"] },
            "p2": { "field": ["core-025", "core-025"] },
        }));
        let hidden = hidden_card_ids(&state, AI);

        let counter = create_node_counter(20, None);
        let reply = simulate_reply(&state, AI, &counter, &hidden, Prices::NONE).expect("a reply");
        assert_eq!(
            reply.result.map(|result| result.winner),
            Some(Winner::from(HUMAN))
        );
        assert!(on_field(&reply, AI, "core-008"));
        assert_eq!(counter.used(), 2);
    }

    #[test]
    fn r5027000_a_reply_short_of_lethal_plays_one_hit_at_a_time() {
        let state = handed_over(json!({
            "p1": { "health": 20, "field": ["core-008"] },
            "p2": { "field": ["core-025", "core-025"] },
        }));
        assert!(ready_gap(&state, HUMAN) > 0.0);
        let hidden = hidden_card_ids(&state, AI);
        let reply = simulate_reply(&state, AI, &create_node_counter(20, None), &hidden, Prices::NONE)
            .expect("a reply");
        assert!(reply.result.is_none());
        assert!(in_graveyard(&reply, AI, "core-008"));
        assert_eq!(reply.players[AI].hero.health, 13);
    }

    /// R5027000: at 8 health against two 4-mana 7/7s (lethal only together) the AI puts Vanilla in
    /// Defense, whose Taunt takes one swing, and survives the swing back.
    #[test]
    fn r5027000_decide_blocks_one_of_two_attackers_that_are_lethal_only_together() {
        let run = run_puzzle(
            "open-lethal-1634",
            json!({
                "p1": { "health": 8, "field": ["core-008"], "library": LIBRARY },
                "p2": { "health": 12, "field": ["core-025", "core-025"], "library": LIBRARY },
            }),
        );
        assert!(run.end.result.is_none(), "{}", trace(&run.turn));
        let after = all_out_attack(&run.end, HUMAN);
        let survives = after.result.as_ref().map(|result| result.winner) != Some(Winner::from(HUMAN));
        assert!(survives, "{}", trace(&run.turn));
    }
}

mod defense_switch_1696 {
    use super::*;

    fn unit_of(state: &GameState, def_id: &str) -> CardInstance {
        active_units_of(state, HUMAN)
            .into_iter()
            .find(|unit| unit.def_id == def_id)
            .cloned()
            .expect("the unit is on p2's field")
    }

    /// What p2's own evaluation gains by switching `def_id` to Defense or back to Attack (R4433000), the
    /// seat swinging next: the reply's trial switch.
    fn switch_gain(state: &GameState, def_id: &str) -> f64 {
        let switch = ActionBody::SwitchPosition {
            instance_id: unit_of(state, def_id).id,
        };
        assert!(is_legal(state, HUMAN, switch.clone()));
        let switched = act(state, HUMAN, &switch);
        evaluate(&switched, HUMAN, NextSwing::Enemy, &AI_EVAL)
            - evaluate(state, HUMAN, NextSwing::Enemy, &AI_EVAL)
    }

    /// #1696: Vanilla's one attack is into the seat's Defense wall (worth nothing) and the seat's 7/7 would
    /// finish p2 at 7; Defense's Taunt takes that swing.
    #[test]
    fn switches_a_unit_with_no_attack_worth_making_to_defense_when_its_evaluation_prefers_it() {
        let state = handed_over(json!({
            "p1": { "field": [{ "def": "core-025", "position": "DEF" }, "core-025"] },
            "p2": { "health": 7, "field": ["core-008"] },
        }));
        assert!(switch_gain(&state, "core-008") > 0.0);

        let counter = create_node_counter(20, None);
        let reply = simulate_reply(&state, AI, &counter, &hidden_card_ids(&state, AI), Prices::NONE)
            .expect("a reply");
        assert_eq!(
            unit_view(&reply, &unit_of(&reply, "core-008")).position,
            Position::Def
        );
        assert_eq!(reply.players[HUMAN].hero.health, 7);
        assert_eq!(reply.active, AI);
        assert_eq!(counter.used(), 2);
    }

    /// #1696: the seat's only unit is a Defense wall: no swing to stop, so the trial switch is dropped.
    #[test]
    fn keeps_a_unit_with_no_attack_worth_making_in_attack_when_its_evaluation_prefers_that() {
        let state = handed_over(json!({
            "p1": { "field": [{ "def": "core-025", "position": "DEF" }] },
            "p2": { "field": ["core-008"] },
        }));
        assert!(switch_gain(&state, "core-008") < 0.0);

        let counter = create_node_counter(20, None);
        let reply = simulate_reply(&state, AI, &counter, &hidden_card_ids(&state, AI), Prices::NONE)
            .expect("a reply");
        assert_eq!(
            unit_view(&reply, &unit_of(&reply, "core-008")).position,
            Position::Atk
        );
        assert_eq!(reply.active, AI);
        assert_eq!(counter.used(), 2);
    }

    /// #1696, R49: Deft Duelist hits the open face, then its Taunt in Defense takes the swing of the seat's
    /// 7/7 that would finish p2 at 7.
    #[test]
    fn a_deft_unit_that_attacked_switches_to_defense_with_the_switch_it_has_left() {
        let state = handed_over(json!({
            "p1": { "field": ["core-025"] },
            "p2": { "health": 7, "field": ["core-045"] },
        }));
        let counter = create_node_counter(20, None);
        let reply = simulate_reply(&state, AI, &counter, &hidden_card_ids(&state, AI), Prices::NONE)
            .expect("a reply");
        assert_eq!(reply.players[AI].hero.health, 26);
        assert_eq!(
            unit_view(&reply, &unit_of(&reply, "core-045")).position,
            Position::Def
        );
        assert_eq!(counter.used(), 3);
    }

    fn replied(state: &GameState) -> (GameState, usize) {
        let counter = create_node_counter(20, None);
        let reply =
            simulate_reply(state, AI, &counter, &hidden_card_ids(state, AI), Prices::NONE).expect("a reply");
        (reply, counter.used())
    }

    /// R4187000: the seat's 7/7 would finish p2 at 7. Vanilla could hit the face for 4, but in Defense its
    /// Taunt takes the swing: p2 walls and the seat's hero stays at 30.
    #[test]
    fn r4187000_a_plain_unit_walls_instead_of_swinging_at_the_face_when_the_seat_threatens_lethal() {
        let state = handed_over(json!({
            "p1": { "field": ["core-025"] },
            "p2": { "health": 7, "field": ["core-008"] },
        }));
        let (reply, used) = replied(&state);
        assert_eq!(
            unit_view(&reply, &unit_of(&reply, "core-008")).position,
            Position::Def
        );
        assert_eq!(reply.players[AI].hero.health, 30);
        assert_eq!(reply.players[HUMAN].hero.health, 7);
        assert_eq!(reply.active, AI);
        assert_eq!(used, 3);
    }

    #[test]
    fn r4187000_a_winning_attack_is_still_taken_when_the_seat_threatens_lethal() {
        let state = handed_over(json!({
            "p1": { "health": 4, "field": ["core-025"] },
            "p2": { "health": 7, "field": ["core-008"] },
        }));
        let (reply, used) = replied(&state);
        assert_eq!(
            reply.result.map(|result| result.winner),
            Some(Winner::from(HUMAN))
        );
        assert_eq!(used, 1);
    }

    #[test]
    fn r4187000_attacks_that_win_together_are_taken_before_any_wall() {
        let state = handed_over(json!({
            "p1": { "health": 8, "field": ["core-025"] },
            "p2": { "health": 7, "field": ["core-008", "core-008"] },
        }));
        assert!(ready_gap(&state, HUMAN) <= 0.0);
        assert!(!wall_switches(&state, HUMAN, &legal_actions(&state, HUMAN)).is_empty());
        let (reply, used) = replied(&state);
        assert_eq!(
            reply.result.map(|result| result.winner),
            Some(Winner::from(HUMAN))
        );
        assert_eq!(used, 2);
    }

    #[test]
    fn r4187000_off_lethal_the_reply_and_its_nodes_are_unchanged() {
        let state = handed_over(json!({
            "p1": { "field": ["core-025"] },
            "p2": { "health": 8, "field": ["core-008"] },
        }));
        assert!(wall_switches(&state, HUMAN, &legal_actions(&state, HUMAN)).is_empty());
        let (reply, used) = replied(&state);
        assert_eq!(
            unit_view(&reply, &unit_of(&reply, "core-008")).position,
            Position::Atk
        );
        assert_eq!(reply.players[AI].hero.health, 26);
        assert_eq!(used, 2);
    }

    /// R4187000: the seat's 3/2 would finish p2 at 3 and Vanilla could wall it, but killing it ends the
    /// threat and keeps Vanilla in Attack (p2's evaluation prefers it), tried with the wall one node more.
    #[test]
    fn r4187000_an_attack_its_evaluation_prefers_goes_before_the_wall() {
        let state = handed_over(json!({
            "p1": { "field": [{ "def": "core-008", "statsOverride": { "attack": 3, "health": 2 } }] },
            "p2": { "health": 3, "field": ["core-008"] },
        }));
        assert!(!wall_switches(&state, HUMAN, &legal_actions(&state, HUMAN)).is_empty());
        let (reply, used) = replied(&state);
        assert!(active_units_of(&reply, AI).is_empty());
        assert_eq!(
            unit_view(&reply, &unit_of(&reply, "core-008")).position,
            Position::Atk
        );
        assert_eq!(reply.players[AI].hero.health, 30);
        assert_eq!(used, 3);
    }

    /// R4187000: a line ending on the first test's board is scored after a reply that walls, so it no
    /// longer reads as lethal on board; a reply that swung at the face left it (`AI_EVAL.lethal_on_board`).
    #[test]
    fn r4187000_the_board_a_line_is_scored_on_after_the_reply_carries_no_lethal_on_board() {
        let end = handed_over(json!({
            "p1": { "field": ["core-025"] },
            "p2": { "health": 7, "field": ["core-008"] },
        }));
        let mut flat = AI_EVAL;
        flat.lethal_on_board = 0.0;
        let carried = |state: &GameState| {
            evaluate(state, AI, NextSwing::Seat, &AI_EVAL) - evaluate(state, AI, NextSwing::Seat, &flat)
        };
        let hidden = hidden_card_ids(&end, AI);

        let (after, _) = replied(&end);
        assert_eq!(after.active, AI);
        assert!(face_threat(&after, AI) < effective_life(&after, HUMAN));
        assert!(carried(&after).abs() < 1e-9);
        assert!(
            reply_score(
                &end,
                AI,
                TURN,
                &create_node_counter(20, None),
                &hidden,
                Prices::NONE
            )
            .is_some()
        );

        let swung = act(
            &end,
            HUMAN,
            &ActionBody::Attack {
                attacker_id: unit_of(&end, "core-008").id,
                target_id: "hero-p1".into(),
            },
        );
        let unwalled = act(&swung, HUMAN, &ActionBody::EndTurn);
        assert_eq!(unwalled.active, AI);
        assert!(face_threat(&unwalled, AI) >= effective_life(&unwalled, HUMAN));
        assert!((carried(&unwalled) - AI_EVAL.lethal_on_board).abs() < 1e-9);
    }

    /// R4433000: the seat's board is empty, so nothing punishes p2's Greaser for leaving Defense: it
    /// switches to Attack and ends its turn (the switch spent its exertion; one node each).
    #[test]
    fn r4433000_switches_a_unit_without_deft_back_to_attack_when_nothing_is_worth_making() {
        let state = handed_over(json!({ "p2": { "field": [{ "def": GREASER, "position": "DEF" }] } }));
        assert!(switch_gain(&state, GREASER) > 0.0);
        let (reply, used) = replied(&state);
        assert_eq!(
            unit_view(&reply, &unit_of(&reply, GREASER)).position,
            Position::Atk
        );
        assert_eq!(reply.players[AI].hero.health, 30);
        assert_eq!(reply.active, AI);
        assert_eq!(used, 2);
    }

    #[test]
    fn r4433000_leaves_the_unit_in_defense_while_its_taunt_holds_back_the_seats_lethal() {
        let state = handed_over(json!({
            "p1": { "field": [GREASER] },
            "p2": { "health": 7, "field": [{ "def": GREASER, "position": "DEF" }] },
        }));
        assert!(switch_gain(&state, GREASER) < 0.0);
        let (reply, used) = replied(&state);
        assert_eq!(
            unit_view(&reply, &unit_of(&reply, GREASER)).position,
            Position::Def
        );
        assert_eq!(reply.players[AI].hero.health, 30);
        assert_eq!(reply.players[HUMAN].hero.health, 7);
        assert_eq!(reply.active, AI);
        assert_eq!(used, 2);
    }

    #[test]
    fn r4433000_decide_keeps_its_taunt_blocker_against_a_defense_unit_that_will_switch_back() {
        let run = run_puzzle(
            "r4433000-keeps",
            json!({
                "p1": { "health": 7, "field": [{ "def": "core-008", "position": "DEF" }], "library": LIBRARY },
                "p2": { "field": [{ "def": GREASER, "position": "DEF" }], "library": LIBRARY },
            }),
        );
        assert!(run.end.result.is_none(), "{}", trace(&run.turn));
        let vanilla = active_units_of(&run.end, AI)
            .into_iter()
            .find(|unit| unit.def_id == "core-008")
            .cloned()
            .expect("Mr. Vanilla is on p1's field");
        assert_eq!(
            unit_view(&run.end, &vanilla).position,
            Position::Def,
            "{}",
            trace(&run.turn)
        );
    }
}

/// R4810000: the reply's step caps. `ARMORY`'s free Activate ♾️ gains its controller's hero 1 Armor, which
/// the opponent's evaluation always prefers to standing still, so it takes every step it is let.
mod step_caps_r4810000 {
    use jackioh_engine::config::HERO_HEALTH;

    use super::*;

    const ARMORY: &str = "ai-test-armory";
    const VANILLA: &str = "core-008";
    /// S #66 Miner mk5: "Activate 5: Gain a random Stinkyscape Resource" (R1872000).
    const MINER: &str = "stinkyscape-066";
    const WINDFURY: &str = "stand-in (1) 1/1 Windfury";

    fn armory_def() -> CardDef {
        let face = json!({ "keywords": [], "text": "Activate ♾️: Gain 1 Armor." });
        json_as(json!({
            "id": ARMORY, "index": "ai-test-armory-1", "name": "Armory (AI test)", "set": "Core",
            "type": "Field Spell", "tags": [], "rarity": "Token", "token": true, "cost": 1,
            "base": face, "radiant": face,
        }))
    }

    /// `ARMORY` on top of the real catalog and scripts, for this thread, as `install_two_guns` does.
    fn install_armory() {
        jackioh_cards::register_all();
        let mut catalog = (*jackioh_cards::CATALOG).clone();
        catalog.insert(ARMORY.to_string(), armory_def());
        register_catalog_as(catalog, jackioh_cards::catalog_version());
        let script = Script {
            activations: vec![ActivationDecl {
                id: "armor".to_string(),
                label: "Gain 1 Armor".to_string(),
                uses: ActivationUses::Unlimited,
                cost: None,
                targets: vec![],
                modes: vec![],
                can_activate: None,
                has: None,
                run: hook(|_ctx| vec![effects::gain_hero_armor(json_as(json!({ "amount": 1 })))]),
            }],
            ..Script::default()
        };
        let mut scripts = jackioh_cards::scripts_of();
        scripts.insert(
            ARMORY.to_string(),
            CardScripts {
                base: script.clone(),
                radiant: script,
            },
        );
        register_scripts(scripts);
    }

    fn replied(state: &GameState) -> (GameState, usize) {
        let counter = create_node_counter(600, None);
        let reply =
            simulate_reply(state, AI, &counter, &hidden_card_ids(state, AI), Prices::NONE).expect("a reply");
        (reply, counter.used())
    }

    #[test]
    fn r4810000_a_free_activate_takes_at_most_play_steps_so_the_lethal_attacks_still_come() {
        install_armory();
        let state = handed_over(json!({
            "p1": { "health": 12 },
            "p2": { "field": [VANILLA, VANILLA, VANILLA], "backrow": [ARMORY] },
        }));
        let (reply, used) = replied(&state);
        assert_eq!(
            reply.result.map(|result| result.winner),
            Some(Winner::from(HUMAN))
        );
        assert_eq!(reply.players[HUMAN].hero.armor, AI_REPLY.play_steps);
        assert_eq!(
            used,
            (AI_REPLY.play_steps + 3) as usize,
            "six Armor uses and three attacks"
        );
    }

    #[test]
    fn r4810000_a_reply_whose_steps_run_out_still_ends_the_opponents_turn() {
        install_armory();
        let state = handed_over(json!({
            "p2": { "field": [WINDFURY, WINDFURY, WINDFURY, WINDFURY, WINDFURY], "backrow": [ARMORY] },
        }));
        let (reply, used) = replied(&state);
        assert!(reply.result.is_none());
        assert_eq!(
            (reply.active, reply.turn, reply.phase),
            (AI, TURN + 2, Phase::Main)
        );
        assert!(reply.pending.is_none());
        assert_eq!(reply.players[HUMAN].hero.armor, AI_REPLY.play_steps);
        assert_eq!(
            reply.players[AI].hero.health,
            HERO_HEALTH - (AI_REPLY.max_steps - AI_REPLY.play_steps),
            "one point for each step the Armor uses left"
        );
        assert_eq!(
            used,
            (AI_REPLY.max_steps + 1) as usize,
            "the twelve steps and the endTurn"
        );
    }

    #[test]
    fn r4810000_beside_a_miner_v5_the_reply_still_makes_its_lethal_attacks() {
        for field in [
            json!([VANILLA, VANILLA, VANILLA]),
            json!([VANILLA, VANILLA, VANILLA, MINER]),
        ] {
            let state = handed_over(json!({
                "seed": "audit-reply-miner-7",
                "p1": { "health": 12 },
                "p2": { "field": field },
            }));
            let (reply, _) = replied(&state);
            assert_eq!(
                reply.result.map(|result| result.winner),
                Some(Winner::from(HUMAN)),
                "{field}: active {:?}, turn {}, the AI at {}",
                reply.active,
                reply.turn,
                reply.players[AI].hero.health
            );
        }
    }
}

/// R4809000: a reply step whose surcharge the node counter cannot pay cuts the reply (`simulate_reply`
/// answers `None`, as for a spent counter) rather than being skipped, which reads as a passing opponent.
/// R4809001: the My Pawn surcharge is charged only for an attack the trap would answer, one its own
/// projection calls lethal (`subsystems::is_lethal`).
mod surcharge_r4809000 {
    use indexmap::IndexSet;

    use super::super::support::unit;
    use super::*;

    const MY_PAWN: &str = "core-096";
    const VANILLA: &str = "core-008";
    /// #67 Zoomerbin Oomen, a 1/2, set in Defense (Taunt, §4.1).
    const OOMEN: &str = "core-067";
    const MUNCHER: &str = "classicplus-064";
    const ZEPHRYS: &str = "core-097";
    /// M #71 Pareto Optimality, the Field Spell whose controller judges the other side's plays.
    const PARETO: &str = "meditative-071";
    /// Nodes the reply's steps fit in, but not a 40- or 100-node surcharge.
    const SHORT: usize = 30;
    const ROOMY: usize = 400;

    fn reply(state: &GameState, nodes: usize, hidden: &IndexSet<String>) -> Option<GameState> {
        simulate_reply(state, AI, &create_node_counter(nodes, None), hidden, Prices::NONE)
    }

    fn unseen_reply(state: &GameState, nodes: usize) -> Option<GameState> {
        reply(state, nodes, &hidden_card_ids(state, AI))
    }

    fn attack_on(state: &GameState, attacker: &str, target_id: String) -> ActionBody {
        ActionBody::Attack {
            attacker_id: unit(state, HUMAN, attacker).id.clone(),
            target_id,
        }
    }

    fn at_face(state: &GameState, attacker: &str) -> ActionBody {
        attack_on(state, attacker, format!("hero-{}", AI.as_str()))
    }

    fn at_unit(state: &GameState, attacker: &str, target: &str) -> ActionBody {
        let target_id = unit(state, AI, target).id.clone();
        attack_on(state, attacker, target_id)
    }

    fn trap_nodes() -> usize {
        AI_SEARCH.ai_turn_trap_nodes as usize
    }

    #[test]
    fn r4809000_a_reply_short_of_an_attacks_surcharge_is_cut_not_played_as_a_passed_turn() {
        let state = handed_over(json!({
            "p1": { "health": 4, "backrow": [MY_PAWN] },
            "p2": { "field": [VANILLA] },
        }));
        assert_eq!(
            surcharge_nodes(&state, HUMAN, &at_face(&state, VANILLA)),
            trap_nodes()
        );
        assert!(
            unseen_reply(&state, SHORT).is_none(),
            "a reply cut by the counter came back whole"
        );
        assert!(unseen_reply(&state, ROOMY).is_some());
    }

    /// The id of p2's first `def_id` in hand.
    fn held(state: &GameState, def_id: &str) -> String {
        state.players[HUMAN]
            .hand
            .iter()
            .find(|card| card.def_id == def_id)
            .map(|card| card.id.clone())
            .unwrap_or_else(|| panic!("{def_id} is in p2's hand"))
    }

    /// p2's legal Play of `id`.
    fn play_of(state: &GameState, id: &str) -> ActionBody {
        legal_actions(state, HUMAN)
            .into_iter()
            .find(|action| matches!(action, ActionBody::Play { instance_id, .. } if instance_id == id))
            .unwrap_or_else(|| panic!("p2 may play {id}"))
    }

    /// `hidden_card_ids` less `id`: the hand card the seat has seen.
    fn seen(state: &GameState, id: &str) -> IndexSet<String> {
        let mut seen = hidden_card_ids(state, AI);
        assert!(seen.shift_remove(id));
        seen
    }

    #[test]
    fn r4809000_a_known_play_whose_surcharge_the_counter_cannot_pay_cuts_the_reply() {
        // Pareto Optimality (#1240) charges each play `judged_card_nodes` a card in p2's hand.
        let state = handed_over(json!({
            "p1": { "backrow": [{ "def": PARETO, "faceUp": true }] },
            "p2": { "hand": vec![OOMEN; 10] },
        }));
        let id = held(&state, OOMEN);
        let play = play_of(&state, &id);
        let surcharge = surcharge_nodes(&state, HUMAN, &play);
        assert_eq!(
            surcharge,
            AI_SEARCH.judged_card_nodes as usize * state.players[HUMAN].hand.len()
        );
        assert!(surcharge >= SHORT, "{surcharge}");
        assert!(
            reply(&state, SHORT, &hidden_card_ids(&state, AI)).is_some(),
            "an unseen card is never tried"
        );
        assert!(
            reply(&state, SHORT, &seen(&state, &id)).is_none(),
            "a reply too short for the known play came back as one that held it back"
        );
    }

    /// R5679002: a known Zephrys is held back as an unseen card is: never cast, never cut for.
    #[test]
    fn r5679002_a_reply_holds_a_known_zephrys_back_and_never_casts_it() {
        let state = handed_over(json!({ "p2": { "hand": [ZEPHRYS] } }));
        let id = held(&state, ZEPHRYS);
        let play = play_of(&state, &id);
        assert!(ranks_every_card(&state, &play));
        assert_eq!(
            surcharge_nodes(&state, HUMAN, &play),
            AI_SEARCH.expensive_def_nodes as usize
        );
        let seen = seen(&state, &id);
        for nodes in [SHORT, ROOMY] {
            let replied = reply(&state, nodes, &seen)
                .unwrap_or_else(|| panic!("a {nodes}-node reply was cut for a play it never tries"));
            assert!(
                replied.players[HUMAN].hand.iter().any(|card| card.id == id),
                "the {nodes}-node reply cast the known Zephrys"
            );
        }
    }

    #[test]
    fn r4809001_an_attack_pays_the_my_pawn_surcharge_only_when_the_trap_would_answer_it() {
        let open = |health: i32, backrow: Value| {
            handed_over(json!({
                "p1": { "health": health, "backrow": backrow },
                "p2": { "field": [VANILLA] },
            }))
        };
        let lethal = open(4, json!([MY_PAWN]));
        assert_eq!(
            surcharge_nodes(&lethal, HUMAN, &at_face(&lethal, VANILLA)),
            trap_nodes()
        );
        let unarmed = open(4, json!([]));
        assert_eq!(surcharge_nodes(&unarmed, HUMAN, &at_face(&unarmed, VANILLA)), 0);
        let poke = open(30, json!([MY_PAWN]));
        assert_eq!(surcharge_nodes(&poke, HUMAN, &at_face(&poke, VANILLA)), 0);

        let guarded = handed_over(json!({
            "p1": {
                "health": 4,
                "backrow": [MY_PAWN],
                "field": [{ "def": OOMEN, "position": "DEF" }],
            },
            "p2": { "field": [VANILLA, MUNCHER] },
        }));
        assert_eq!(
            surcharge_nodes(&guarded, HUMAN, &at_unit(&guarded, VANILLA, OOMEN)),
            0,
            "My Pawn answers nothing about an attack on a Defense Position Unit"
        );
        assert_eq!(
            surcharge_nodes(&guarded, HUMAN, &at_unit(&guarded, MUNCHER, OOMEN)),
            trap_nodes(),
            "a Trample excess lethal to the hero is the trap's to answer (R44, R176)"
        );
    }

    #[test]
    fn r4809001_behind_my_pawn_a_short_reply_still_makes_an_attack_the_trap_cannot_answer() {
        let board = |backrow: Value| {
            handed_over(json!({
                "p1": {
                    "health": 4,
                    "field": [{ "def": OOMEN, "position": "DEF" }],
                    "backrow": backrow,
                },
                "p2": { "field": [VANILLA] },
            }))
        };
        for backrow in [json!([MY_PAWN]), json!([])] {
            let state = board(backrow.clone());
            let short = unseen_reply(&state, SHORT).expect("a reply");
            assert!(
                !on_field(&short, AI, OOMEN),
                "with backrow {backrow}, the 4/4 kills the 1/2: active {:?}, turn {}",
                short.active,
                short.turn
            );
        }
    }
}
