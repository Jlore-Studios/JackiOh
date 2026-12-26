//! Cleave in the AI's own combat reads (R63): a bound Cleave attacker splashes its attack onto the
//! defender's live neighbouring Taunts, so a killed neighbour stops binding the remaining attackers
//! (`damage_past_taunts`); and the opponent's reply prices the splash, ranking a double kill above a single
//! kill and a kill-plus-pop above a bare kill (`trade_value`).
//!
//! The cards: Nurse Cleaver 3/6 Cleave, Zoomerbin Oomen 1/2, Paul Allen's Ghost 5/6 Divine Shield, Jay Fungus
//! 3/6 Taunt, Midrange Menace 9/9 Taunt, Voidwalker 8/3 (R7203003), Tempo Timmy 3/3 (the non-Cleave
//! control); for a GIGA wall (R4257000), the Jlockeed Large Language Model token 2/5 GIGA Taunt, Thorium Wall
//! 0/8 Taunt and the CN Golem token 10/10 Poisonous Cleave Pierce. The shield is the Ghost, not Jilliax, whose Taunt would bind
//! every reply attack to itself and whose direct hit pops the shield without Cleave.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, act, on_field, register_cards};

const LIBRARY: &[&str] = &["core-008", "core-011", "core-008", "core-011"];

fn board(setup: Value) -> GameState {
    register_cards();
    scenario(setup).state().clone()
}

fn grant(state: &mut GameState, player: PlayerId, def_id: &str, keyword: Keyword) {
    let id = active_units_of(state, player)
        .into_iter()
        .find(|unit| unit.def_id == def_id)
        .map(|unit| unit.id.clone())
        .expect("the unit stands on the field");
    find_instance_mut(state, &id)
        .expect("the unit")
        .granted_keywords
        .push(keyword);
}

mod threat {
    use super::*;

    /// Two Jay Fungi (3/6 Taunt) in lanes 1-2; p2's Voidwalker (6) and Menace (9).
    fn wall() -> GameState {
        board(json!({
            "seed": "ai-cleave-threat",
            "p1": { "field": ["classicplus-049", "classicplus-049"] },
            "p2": { "field": ["classic-050", "core-019"] },
        }))
    }

    #[test]
    fn cleave_kill_of_a_neighbour_taunt_frees_the_remaining_attackers() {
        let mut state = wall();
        grant(&mut state, HUMAN, "classic-050", Keyword::Cleave);
        // The 6-attack cleaver kills the first Taunt and splashes the second dead, freeing Menace's 9.
        assert_eq!(face_threat(&state, HUMAN), 9);
    }

    #[test]
    fn without_cleave_the_same_board_threatens_nothing() {
        assert_eq!(face_threat(&wall(), HUMAN), 0);
    }

    #[test]
    fn r2179005_a_cleave_splash_on_anime_armor_is_capped_and_it_still_binds() {
        // The Cleave Voidwalker's 8 destroys the Taunt Oomen (1/2) and splashes the Taunt Anime Armor (3/3),
        // whose own guard caps the splash at 1, so it stands to take Menace's 9 (capped at 1 too).
        let mut state = board(json!({
            "seed": "ai-cleave-anime-armor",
            "p1": { "field": [{ "def": "core-067", "lane": 1 }, { "def": "classicplus-011", "lane": 2 }] },
            "p2": { "field": ["classic-050", "core-019"] },
        }));
        grant(&mut state, AI, "core-067", Keyword::Taunt);
        grant(&mut state, AI, "classicplus-011", Keyword::Taunt);
        grant(&mut state, HUMAN, "classic-050", Keyword::Cleave);
        assert_eq!(face_threat(&state, HUMAN), 0);
    }

    /// p1 at 6 life behind the Jlockeed Large Language Model token (2/5 GIGA Taunt) in lanes 1-2 and Thorium
    /// Wall (S+ #65, 0/10 Taunt) in lane 3; p2's CN Golem token (10/10, Poisonous, Cleave, Pierce) and
    /// Voidwalker (8, R7203003).
    fn giga_wall() -> GameState {
        board(json!({
            "seed": "ai-cleave-giga-wall",
            "p1": {
                "health": 6,
                "field": [
                    { "def": "stinkyscapeplus-t-ai-04", "lane": 1 },
                    { "def": "stinkyscapeplus-065", "lane": 3 },
                ],
            },
            "p2": { "field": ["meditative-095-1", "classic-050"] },
        }))
    }

    #[test]
    fn r4257000_r7203003_face_threat_counts_the_splash_through_a_giga_wall() {
        // The Golem goes in first at the GIGA: its splash meets the Wall beside the GIGA's second lane and
        // its Poisonous hit destroys both, so Voidwalker's 8 goes face. The one-lane splash never reaches
        // the Wall, and Voidwalker breaking the GIGA first leaves the Golem on the Wall.
        let state = giga_wall();
        assert_eq!(face_threat(&state, HUMAN), 8);
        let one_lane = EvalWeights {
            giga_cleave_read: false,
            ..AI_EVAL
        };
        assert_eq!(face_threat_with(&state, HUMAN, &one_lane), 0);
        assert_eq!(face_threat_with(&state, HUMAN, &GREEDY_EVAL), 0);
    }
}

mod reply_cleave {
    use super::*;

    /// Oomens in lanes 1, 2 and 4, each at 1 health, lane 3 empty: a Cleave into lane 1 or 2 kills two, and
    /// only that double kill beats the face.
    fn oomen_field() -> Value {
        json!([
            { "def": "core-067", "lane": 1, "damage": 1 },
            { "def": "core-067", "lane": 2, "damage": 1 },
            { "def": "core-067", "lane": 4, "damage": 1 },
        ])
    }

    /// An Oomen in lane 1, the Ghost (Divine Shield) in lane 2, a Plague Crawler (2/2) in lane 4: the
    /// Crawler's lone kill beats the Oomen's, but the Oomen beside the Ghost is a kill plus a pop.
    fn ghost_field() -> Value {
        json!([
            { "def": "core-067", "lane": 1 },
            { "def": "classic-089", "lane": 2 },
            { "def": "classic-053", "lane": 4 },
        ])
    }

    /// The AI's turn 9 with `field` against p2's `attacker`, ended: p2's turn 10, for `simulate_reply`.
    fn handed_over(field: Value, armor: i32, attacker: &str) -> GameState {
        let state = board(json!({
            "seed": "ai-cleave-reply",
            "active": "p1",
            "turn": 9,
            "p1": { "field": field, "armor": armor, "library": LIBRARY },
            "p2": { "field": [attacker], "library": LIBRARY },
        }));
        let ended = act(&state, AI, &ActionBody::EndTurn);
        assert_eq!(ended.active, HUMAN);
        ended
    }

    fn reply(state: &GameState) -> GameState {
        simulate_reply(
            state,
            AI,
            &create_node_counter(20, None),
            &hidden_card_ids(state, AI),
            Prices::NONE,
        )
        .expect("a reply")
    }

    fn dead_oomens(state: &GameState) -> usize {
        state.players[AI]
            .graveyard
            .iter()
            .filter(|card| card.def_id == "core-067")
            .count()
    }

    fn unit_in_lane(state: &GameState, player: PlayerId, lane: i32, def_id: &str) -> bool {
        active_units_of(state, player)
            .iter()
            .any(|unit| unit.def_id == def_id && slot_of(state, unit).is_some_and(|slot| slot.lane == lane))
    }

    #[test]
    fn reply_spends_a_cleave_attack_on_the_double_kill() {
        let after = reply(&handed_over(oomen_field(), 0, "classic-073"));
        // The lane-1/-2 double kill outranks the face, which outranks a lone kill.
        assert_eq!(dead_oomens(&after), 2);
        assert!(unit_in_lane(&after, AI, 4, "core-067"));
        assert_eq!(after.players[AI].hero.health, 30);
        assert!(on_field(&after, HUMAN, "classic-073"));
    }

    #[test]
    fn reply_without_cleave_kills_exactly_one() {
        // Armor 2 puts the face below the lone kill, as in the shield boards.
        let after = reply(&handed_over(oomen_field(), 2, "core-011"));
        assert_eq!(dead_oomens(&after), 1);
    }

    #[test]
    fn reply_pops_a_neighbour_shield_rather_than_a_bare_kill() {
        let after = reply(&handed_over(ghost_field(), 2, "classic-073"));
        // Kill plus pop outranks the bare lane-4 kill and the armored face.
        assert_eq!(dead_oomens(&after), 1);
        assert!(unit_in_lane(&after, AI, 4, "classic-053"));
        let ghost = active_units_of(&after, AI)
            .into_iter()
            .find(|unit| unit.def_id == "classic-089")
            .expect("the Ghost stands");
        assert!(!has_keyword(
            &unit_view(&after, ghost).keywords,
            KeywordKind::DivineShield
        ));
        assert!(on_field(&after, HUMAN, "classic-073"));
    }

    #[test]
    fn reply_without_cleave_leaves_the_shield_up() {
        let after = reply(&handed_over(ghost_field(), 2, "core-011"));
        // The bare Crawler kill outranks the Oomen's, the pop and the armored face.
        assert_eq!(dead_oomens(&after), 0);
        assert!(unit_in_lane(&after, AI, 1, "core-067"));
        let ghost = active_units_of(&after, AI)
            .into_iter()
            .find(|unit| unit.def_id == "classic-089")
            .expect("the Ghost stands");
        assert!(has_keyword(
            &unit_view(&after, ghost).keywords,
            KeywordKind::DivineShield
        ));
    }
}

/// #6714: the AI's own Cleave: Nurse Cleaver 2/4, Path of Exile (TG #26), Blast Compound (S+ #44) +2 Attack,
/// Joy! (FvH #8) for 1 turn (Radiant 2).
mod own_cleave {
    use super::*;

    const CLEAVER: &str = "classic-073";
    const PATH: &str = "traininggrounds-026";
    const COMPOUND: &str = "stinkyscapeplus-044";
    const JOY: &str = "felinorsvshumans-008";
    /// The most actions one AI turn of these boards takes.
    const TURN_ACTIONS: usize = 12;

    /// Path of Exile's cost: a crystal more would play what it draws.
    const PATH_MANA: i32 = 4;

    /// The AI's turn 9 on `PATH_MANA`: `hand`, its `own` field against the human's `enemy` field.
    fn scene(seed: &str, hand: Value, own: Value, enemy: Value) -> GameState {
        board(json!({
            "seed": seed,
            "p1": { "hand": hand, "mana": PATH_MANA, "field": own, "library": LIBRARY },
            "p2": { "hand": ["core-008"], "field": enemy, "library": LIBRARY },
        }))
    }

    /// `def` in each of `lanes`.
    fn row(def: &str, lanes: &[i32]) -> Vec<Value> {
        lanes
            .iter()
            .map(|lane| json!({ "def": def, "lane": lane }))
            .collect()
    }

    /// The id of `player`'s unit standing in `lane`.
    fn in_lane(state: &GameState, player: PlayerId, lane: i32) -> String {
        active_units_of(state, player)
            .into_iter()
            .find(|unit| slot_of(state, unit).is_some_and(|slot| slot.lane == lane))
            .map(|unit| unit.id.clone())
            .expect("a unit in the lane")
    }

    fn hand_id(state: &GameState, def_id: &str) -> String {
        state.players[AI]
            .hand
            .iter()
            .find(|card| card.def_id == def_id)
            .map(|card| card.id.clone())
            .expect("the card in hand")
    }

    /// The AI's whole turn on `state`, one decision per action as a game plays it.
    fn ai_turn(state: &GameState, seed: &str) -> (GameState, Vec<ActionBody>) {
        let mut options = AiOptions::new(create_rng(seed, 0));
        let mut current = state.clone();
        let mut actions = Vec::new();
        while current.active == AI && current.result.is_none() && actions.len() < TURN_ACTIONS {
            let decision = decide(&current, AI, &mut options).expect("the AI decides");
            current = act(&current, AI, &decision.action);
            actions.push(decision.action);
        }
        (current, actions)
    }

    /// The first attack of `actions` by `attacker`, its target.
    fn first_attack_by<'a>(actions: &'a [ActionBody], attacker: &str) -> Option<&'a str> {
        actions.iter().find_map(|action| match action {
            ActionBody::Attack {
                attacker_id,
                target_id,
            } if attacker_id == attacker => Some(target_id.as_str()),
            _ => None,
        })
    }

    /// The first target of the first play of `card` in `actions`.
    fn aimed_at<'a>(actions: &'a [ActionBody], card: &str) -> Option<Option<&'a str>> {
        actions.iter().find_map(|action| match action {
            ActionBody::Play {
                instance_id, targets, ..
            } if instance_id == card => Some(targets.as_deref().and_then(|picks| match picks.first() {
                Some(Selection::Instance { instance_id }) => Some(instance_id.as_str()),
                _ => None,
            })),
            _ => None,
        })
    }

    mod attacks {
        use super::*;

        #[test]
        fn cleaver_attacks_the_middle_of_a_row_first() {
            // A 3/3 kill in lane 3 first would leave lanes 2 and 4 apart.
            let seed = "ai-cleave-row-order";
            let state = scene(
                seed,
                json!([]),
                json!([{ "def": CLEAVER, "lane": 1 }, { "def": "stand-in (3) 3/3", "lane": 5 }]),
                json!(row("stand-in (2) 1/2", &[2, 3, 4])),
            );
            let cleaver = in_lane(&state, AI, 1);
            let middle = in_lane(&state, HUMAN, 3);
            let (after, actions) = ai_turn(&state, seed);
            assert_eq!(
                actions
                    .iter()
                    .find(|action| matches!(action, ActionBody::Attack { .. })),
                Some(&ActionBody::Attack {
                    attacker_id: cleaver,
                    target_id: middle,
                }),
                "the Cleaver into the middle first: {actions:?}"
            );
            assert!(
                active_units_of(&after, HUMAN).is_empty(),
                "all three destroyed: {actions:?}"
            );
        }

        #[test]
        fn a_lone_cleaver_picks_the_middle_of_a_row() {
            let seed = "ai-cleave-row-middle";
            let state = scene(
                seed,
                json!([]),
                json!([CLEAVER]),
                json!(row("stand-in (2) 1/2", &[2, 3, 4])),
            );
            let cleaver = in_lane(&state, AI, 1);
            let middle = in_lane(&state, HUMAN, 3);
            let (after, actions) = ai_turn(&state, seed);
            assert_eq!(
                first_attack_by(&actions, &cleaver),
                Some(middle.as_str()),
                "{actions:?}"
            );
            assert!(active_units_of(&after, HUMAN).is_empty());
        }

        #[test]
        fn a_lone_cleaver_picks_the_middle_to_unshield_a_neighbour() {
            // Lane 3 or lane 4 destroys both 1/2s; only lane 3 also pops the shield.
            let seed = "ai-cleave-row-shield";
            let mut enemy = vec![json!({ "def": "stand-in (2) 1/5 Divine Shield", "lane": 2 })];
            enemy.extend(row("stand-in (2) 1/2", &[3, 4]));
            let state = scene(seed, json!([]), json!([CLEAVER]), json!(enemy));
            let cleaver = in_lane(&state, AI, 1);
            let middle = in_lane(&state, HUMAN, 3);
            let shielded = in_lane(&state, HUMAN, 2);
            let (after, actions) = ai_turn(&state, seed);
            assert_eq!(
                first_attack_by(&actions, &cleaver),
                Some(middle.as_str()),
                "{actions:?}"
            );
            let shield = find_instance(&after, &shielded).expect("the shielded unit stands");
            assert!(!has_keyword(
                &unit_view(&after, shield).keywords,
                KeywordKind::DivineShield
            ));
        }
    }

    mod spell {
        use super::*;

        /// Radiant Path of Exile against 2/2s in lanes 3-5 and a lone 5/5 in lane 1.
        fn cluster(seed: &str) -> GameState {
            let mut enemy = vec![json!({ "def": "stand-in (5) 5/5", "lane": 1 })];
            enemy.extend(row("stand-in (2) 2/2", &[3, 4, 5]));
            scene(
                seed,
                json!([{ "def": PATH, "radiant": true }]),
                json!([]),
                json!(enemy),
            )
        }

        #[test]
        fn radiant_path_of_exile_aims_at_the_middle_of_a_cluster() {
            let seed = "ai-cleave-path-cluster";
            let state = cluster(seed);
            let path = hand_id(&state, PATH);
            let middle = in_lane(&state, HUMAN, 4);
            let (after, actions) = ai_turn(&state, seed);
            assert_eq!(
                aimed_at(&actions, &path),
                Some(Some(middle.as_str())),
                "{actions:?}"
            );
            assert_eq!(active_units_of(&after, HUMAN).len(), 1, "lanes 3-5 exiled");
        }

        #[test]
        fn radiant_path_of_exile_never_aims_at_its_own_row() {
            let seed = "ai-cleave-path-own-row";
            let state = scene(
                seed,
                json!([{ "def": PATH, "radiant": true }]),
                json!(row("stand-in (2) 2/2", &[2, 3, 4])),
                json!([{ "def": "stand-in (3) 3/3", "lane": 1 }]),
            );
            let path = hand_id(&state, PATH);
            let enemy = in_lane(&state, HUMAN, 1);
            let (after, actions) = ai_turn(&state, seed);
            if let Some(aim) = aimed_at(&actions, &path) {
                assert_eq!(aim, Some(enemy.as_str()), "{actions:?}");
            }
            assert_eq!(active_units_of(&after, AI).len(), 3, "its own row stands");
        }

        #[test]
        fn r6714002_a_cleave_spells_widest_pick_leads_its_variants() {
            let state = cluster("ai-cleave-path-order");
            let path = hand_id(&state, PATH);
            let actions = candidate_actions(&state, AI, Prices::NONE);
            let middle = in_lane(&state, HUMAN, 4);
            assert_eq!(
                aimed_at(&actions, &path),
                Some(Some(middle.as_str())),
                "{actions:?}"
            );
        }
    }

    mod granted {
        use super::*;

        /// `card` in hand; its own `own` Units against 1/4s in lanes 1-3 and a lone 1/4 in lane 5.
        fn row_and_lone(seed: &str, card: Value, own: Value) -> GameState {
            scene(
                seed,
                json!([card]),
                own,
                json!(row("stand-in (2) 1/4", &[1, 2, 3, 5])),
            )
        }

        /// Whether the decided line (and the AI's turn) puts `card` on `unit`.
        fn gives_to(state: &GameState, seed: &str, card: &str, unit: &str) {
            let id = hand_id(state, card);
            let decision =
                decide(state, AI, &mut AiOptions::new(create_rng(seed, 0))).expect("the AI decides");
            assert_eq!(
                aimed_at(&decision.line, &id),
                Some(Some(unit)),
                "{:?}",
                decision.line
            );
            let (after, actions) = ai_turn(state, seed);
            assert_eq!(aimed_at(&actions, &id), Some(Some(unit)), "{actions:?}");
            assert_eq!(
                active_units_of(&after, HUMAN).len(),
                1,
                "the row destroyed: {actions:?}"
            );
        }

        #[test]
        fn r6714001_blast_compound_goes_on_the_unit_that_cleaves_a_row() {
            let seed = "ai-cleave-compound";
            let state = row_and_lone(
                seed,
                json!(COMPOUND),
                json!([{ "def": "stand-in (1) 2/3", "lane": 2 }, { "def": "stand-in (1) 1/8", "lane": 5 }]),
            );
            let unit = in_lane(&state, AI, 2);
            gives_to(&state, seed, COMPOUND, &unit);
        }

        #[test]
        fn r6714001_joy_goes_on_the_unit_that_cleaves_a_row() {
            let seed = "ai-cleave-joy";
            let state = row_and_lone(
                seed,
                json!(JOY),
                json!([{ "def": "stand-in (1) 4/2", "lane": 2 }, { "def": "stand-in (1) 3/9", "lane": 5 }]),
            );
            let unit = in_lane(&state, AI, 2);
            gives_to(&state, seed, JOY, &unit);
        }

        #[test]
        fn joy_is_not_cast_against_spread_units() {
            // At full life, no Armor to pierce: Joy! buys nothing.
            let seed = "ai-cleave-joy-spread";
            let state = scene(
                seed,
                json!([JOY]),
                json!([{ "def": "stand-in (1) 3/3", "lane": 2 }]),
                json!(row("stand-in (2) 1/4", &[1, 3, 5])),
            );
            let joy = hand_id(&state, JOY);
            let (_, actions) = ai_turn(&state, seed);
            assert_eq!(aimed_at(&actions, &joy), None, "{actions:?}");
        }
    }

    mod price {
        use super::*;

        const OFF: EvalWeights = EvalWeights {
            cleave_board_read: false,
            ..AI_EVAL
        };

        /// `state` after the AI casts Joy! (Radiant when `radiant`) on its unit in lane 1.
        fn joyful(radiant: bool) -> GameState {
            let state = scene(
                "ai-cleave-joy-lapse",
                json!([{ "def": JOY, "radiant": radiant }]),
                json!([{ "def": "stand-in (1) 3/3", "lane": 1 }]),
                json!(row("stand-in (2) 1/4", &[2, 3, 4])),
            );
            let joy = hand_id(&state, JOY);
            let unit = in_lane(&state, AI, 1);
            let pick = Selection::Instance { instance_id: unit };
            let cast = legal_actions(&state, AI)
                .into_iter()
                .find(|action| {
                    matches!(action, ActionBody::Play { instance_id, targets: Some(targets), .. }
                        if *instance_id == joy && targets.first() == Some(&pick))
                })
                .expect("Joy! on its unit is legal");
            act(&state, AI, &cast)
        }

        fn worth(state: &GameState, w: &EvalWeights) -> f64 {
            unit_worth(
                state,
                find_instance(state, &in_lane(state, AI, 1)).expect("the unit"),
                w,
                Prices::NONE,
            )
        }

        #[test]
        fn r6714000_a_lapsing_cleave_is_priced_at_nothing() {
            // Radiant Joy!'s Cleave holds to the next swing, meeting two neighbours from lane 3.
            let (base, radiant) = (joyful(false), joyful(true));
            let gap = worth(&radiant, &AI_EVAL) - worth(&base, &AI_EVAL);
            let priced = AI_EVAL.keyword.cleave * (AI_CLEAVE_BASE_SHARE + 2.0 * AI_CLEAVE_NEIGHBOUR_SHARE);
            assert!((gap - priced).abs() < 1e-9, "{gap} against {priced}");
            assert_eq!(worth(&radiant, &OFF), worth(&base, &OFF));
        }

        /// The side not `cleaver`'s holds three 2/5s in `lanes`; `cleaver`'s holds a Nurse Cleaver alone.
        fn three(lanes: &[i32], cleaver: PlayerId) -> GameState {
            let units = json!(row("stand-in (1) 2/5", lanes));
            let lone = json!([{ "def": CLEAVER, "lane": 3 }]);
            let (own, enemy) = if cleaver == AI {
                (lone, units)
            } else {
                (units, lone)
            };
            board(json!({
                "seed": "ai-cleave-price",
                "p1": { "field": own, "library": LIBRARY },
                "p2": { "field": enemy, "library": LIBRARY },
            }))
        }

        #[test]
        fn r6714000_an_enemy_cleaver_prices_units_side_by_side_below_spread() {
            let (packed, spread) = (three(&[1, 2, 3], HUMAN), three(&[1, 3, 5], HUMAN));
            let score = |state: &GameState, w: &EvalWeights| evaluate(state, AI, NextSwing::Enemy, w);
            assert!(
                score(&packed, &AI_EVAL) < score(&spread, &AI_EVAL),
                "{} against {}",
                score(&packed, &AI_EVAL),
                score(&spread, &AI_EVAL)
            );
            assert_eq!(score(&packed, &OFF), score(&spread, &OFF));
        }

        #[test]
        fn r6714000_the_ais_cleaver_prices_a_packed_row_above_a_spread_one() {
            let (packed, spread) = (three(&[1, 2, 3], AI), three(&[1, 3, 5], AI));
            let score = |state: &GameState, w: &EvalWeights| evaluate(state, AI, NextSwing::Enemy, w);
            assert!(
                score(&packed, &AI_EVAL) > score(&spread, &AI_EVAL),
                "{} against {}",
                score(&packed, &AI_EVAL),
                score(&spread, &AI_EVAL)
            );
            assert_eq!(score(&packed, &OFF), score(&spread, &OFF));
        }
    }
}
