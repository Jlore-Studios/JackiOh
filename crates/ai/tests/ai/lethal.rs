//! The lethal solver's two walks (lethal.rs, SPEC §9.9): a depth-first walk for AI_SEARCH.lethalQuickNodes
//! nodes, then a best-first walk by `ready_gap`. The board below defeats the first walk alone in 150 nodes.

use indexmap::IndexSet;
use jackioh_ai::{
    AI_BUDGET, AI_EVAL, AI_GATE, AI_SEARCH, DecisionReason, DeterminizeOptions, LineStatus, MatchHooks,
    Matchup, NextSwing, NodeCounter, Prices, action_key, candidate_actions, create_node_counter,
    damage_past_taunts, determinize, evaluate, face_threat, find_lethal, find_lethal_with_quick_nodes,
    game_config, line_status, play_match, ready_gap, redact, search_signature, simulate,
};
use jackioh_engine::testkit::{
    ActionBody, ActionType, AttackTarget, CardInstance, DuosLife, GameState, IndexMap, PLAYER_IDS, PlayerId,
    Row, Selection, Value, Winner, ZoneChoice, attacks_per_turn, create_rng, find_instance,
    find_instance_mut, json, json_as, legal_actions, opponent_of, seat_to_act, unit_view, why_cannot_attack,
};

use super::support::{
    AI, HUMAN, TEST_BUDGET, budget_counter, every_card, random_policy_states, register_cards, run_puzzle,
    scenario, trace,
};

/// p1 (the AI), 4 crystals, holds a Radiant Lava Golem and two cheap spells; p2 is at 10 behind two Taunts.
/// The Golem tributes both Taunts and one smaller unit, then the 7/7 and the other hit the face for 10.
/// Radiant, because the base face paid with opposing units is summoned for the opponent (R360).
fn wide() -> Value {
    json!({
        "p1": { "hand": [{ "def": "core-055", "radiant": true }, "core-035", "core-031"], "mana": 4, "field": ["core-025", "core-008", "core-011"] },
        "p2": { "field": ["core-019", "core-055"], "health": 10 },
    })
}

fn wide_board() -> GameState {
    register_cards();
    let mut options = json!({ "seed": "lethal-wide", "active": AI, "turn": 9 });
    if let (Some(base), Value::Object(extra)) = (options.as_object_mut(), wide()) {
        for (key, value) in extra {
            base.insert(key, value);
        }
    }
    scenario(options).state().clone()
}

fn mine(state: &GameState, player: PlayerId, def_id: &str) -> CardInstance {
    let found: Vec<&CardInstance> = every_card(state)
        .into_iter()
        .filter(|card| card.def_id == def_id && card.controller == player)
        .collect();
    assert!(found.len() == 1, "{player} controls {} {def_id}", found.len());
    found[0].clone()
}

fn worlds(state: &GameState, seed: &str, count: usize) -> Vec<GameState> {
    let mut rng = create_rng(seed, 0);
    let public = redact(state, AI);
    (0..count)
        .map(|_| determinize(&public, AI, &mut rng, DeterminizeOptions::default()))
        .collect()
}

/// The engine's refusal of an attack only its Taunt wall stops (§4.2 step 3).
const TAUNT_WALL: &str = "a Taunt unit must be attacked first";

/// The reference ready_gap must agree with: the attackers are the units `legal_actions` lists an attack
/// for; the hero is asked of the engine (`hero_ineligible_attacks`, #1823). R4792000: an attack whose target
/// a Mayor draws is listed as "random", and counts only when the hero is all it may draw.
fn ready_gap_by_legal_actions(state: &GameState, seat: PlayerId) -> f64 {
    if let Some(result) = state.result {
        return if result.winner == Winner::from(seat) {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        };
    }
    let mut ready: IndexSet<String> = IndexSet::new();
    for action in legal_actions(state, seat) {
        if let ActionBody::Attack {
            attacker_id,
            target_id,
        } = action
        {
            let drawn_elsewhere = target_id == jackioh_engine::config::RANDOM_ATTACK_TARGET
                && find_instance(state, &attacker_id).is_some_and(|unit| {
                    jackioh_engine::attack_targets(state, unit)
                        .iter()
                        .any(|target| !matches!(target, AttackTarget::Hero { .. }))
                });
            if !drawn_elsewhere {
                ready.insert(attacker_id);
            }
        }
    }
    let opp = opponent_of(seat);
    let hero = AttackTarget::Hero { player: opp };
    let mut attacks: Vec<(&CardInstance, i32, bool)> = Vec::new();
    for id in &ready {
        let Some(unit) = find_instance(state, id) else {
            continue;
        };
        let attack = unit_view(state, unit).attack;
        if attack > 0 {
            let may_hit_hero = match why_cannot_attack(state, unit, &hero) {
                Ok(()) => true,
                Err(refused) => refused.message == TAUNT_WALL,
            };
            // R636: once per attack left this turn.
            let spent = unit.exertion.attacks.unwrap_or(i32::from(unit.exertion.attacked));
            // R8389002: a Flail unit's attack on a hero is its last, so one at most lands there.
            let ends_on_hero = unit.attack_ramp.and_then(|ramp| ramp.ends_on_hero) == Some(true);
            for made in spent..attacks_per_turn(state, unit) {
                attacks.push((unit, attack, may_hit_hero && (made == spent || !ends_on_hero)));
            }
        }
    }
    f64::from(state.players[opp].hero.health - damage_past_taunts(state, opp, &attacks))
}

/// p1 (the AI) holds Silence (0 mana, "Vanilla a Unit.") beside a 4-mana 7/7 and Mr. Vanilla 4/4; p2
/// stands behind Midrange Menace, a 9/9 Taunt, at 10 health.
fn silence_board() -> Value {
    json!({
        "p1": { "hand": ["classicplus-009"], "field": ["core-025", "core-008"], "library": ["core-008", "core-011"] },
        "p2": { "field": ["core-019"], "health": 10, "library": ["core-008", "core-011"] },
    })
}

/// `legal_actions` by `action_key`, each play's lane blanked (`search_signature` ignores it), sorted.
/// `legal_actions` lists the field's Activates lane by lane, and `search_signature` signs a Dormant card
/// without its lane (R4808000), so two merged children can list one set of moves in another order. Sorted,
/// not deduplicated: one play into two lanes shows twice once its lane is blanked.
fn moves_but_lanes(state: &GameState, seat: PlayerId) -> Vec<String> {
    let mut keys: Vec<String> = legal_actions(state, seat)
        .into_iter()
        .map(|mut action| {
            if let ActionBody::Play { zone: Some(zone), .. } = &mut action {
                zone.lane = -1;
            }
            action_key(&action)
        })
        .collect();
    keys.sort();
    keys
}

fn play_out(state: &GameState, line: &[ActionBody]) -> GameState {
    let per_action = 1 + AI_SEARCH.max_auto_answers as usize * AI_SEARCH.max_auto_answer_options as usize;
    let counter = create_node_counter(line.len() * per_action, None);
    let mut current = state.clone();
    for action in line {
        match simulate(&current, AI, action, &counter, Prices::NONE) {
            Some(Ok(next)) => current = next,
            _ => panic!(
                "the line was refused at {}",
                serde_json::to_string(action).unwrap()
            ),
        }
    }
    current
}

mod the_lethal_solvers_walks {
    use super::*;

    #[test]
    fn ready_gap_is_the_enemy_heros_health_less_what_the_attacks_left_deal_it_past_its_taunts() {
        let state = wide_board();
        assert_eq!(ready_gap(&state, AI), 10.0);

        let golem = mine(&state, AI, "core-055");
        let menace = mine(&state, HUMAN, "core-019");
        let enemy_golem = mine(&state, HUMAN, "core-055");
        let vanilla = mine(&state, AI, "core-008");
        let cleared = play_out(
            &state,
            &[ActionBody::Play {
                instance_id: golem.id.clone(),
                zone: Some(ZoneChoice {
                    row: Row::Units,
                    lane: 4,
                    player: None,
                    place: None,
                }),
                x: None,
                embiggen: None,
                equip: None,
                tributes: Some(vec![
                    vanilla.id.clone(),
                    menace.id.clone(),
                    enemy_golem.id.clone(),
                ]),
                targets: None,
                modes: None,
                plague: None,
                face_down: None,
            }],
        );
        assert_eq!(ready_gap(&cleared, AI), 0.0);
    }

    #[test]
    #[ignore = "daily: four walks and two AI games; ready_gap_agrees_with_legal_actions_over_one_random_walk checks one walk per pull request"]
    fn ready_gap_counts_exactly_the_units_legal_actions_lists_an_attack_for_from_either_seat() {
        let mut states: Vec<GameState> = vec![wide_board()];
        states.extend(random_policy_states("lethal-ready-gap", 3, 600));
        states.extend(random_policy_states("lethal-ready-gap-2", 5, 600));
        states.extend(random_policy_states("lethal-ready-gap-3", 3, 600));
        states.extend(random_policy_states("lethal-ready-gap-4", 3, 600));
        for game_index in [1, 2] {
            let mut config = game_config(Matchup::AiVsGreedy, game_index, TEST_BUDGET, AI_GATE.seed_series);
            config.max_actions = Some(150);
            let mut played: Vec<GameState> = Vec::new();
            {
                let mut hooks = MatchHooks {
                    after_action: Some(Box::new(
                        |before: &GameState, _after: &GameState, _seat: PlayerId, _action: &ActionBody| {
                            played.push(before.clone());
                        },
                    )),
                    ..MatchHooks::default()
                };
                play_match(&config, &mut hooks);
            }
            states.extend(played);
        }
        assert!(ready_gap_agrees_on(&states) > 20);
    }

    #[test]
    fn ready_gap_agrees_with_legal_actions_over_one_random_walk() {
        let mut states: Vec<GameState> = vec![wide_board()];
        states.extend(random_policy_states("lethal-ready-gap", 3, 600));
        assert!(ready_gap_agrees_on(&states) > 0);
    }

    #[test]
    fn r8389002_r8389001_ready_gap_agrees_with_legal_actions_on_a_flail_and_a_barred_unit() {
        register_cards();
        let board = |theirs: Value| {
            let s = scenario(json!({
                "seed": "lethal-flail", "active": AI, "turn": 9,
                "p1": { "field": ["stand-in (1) 5/5"] },
                "p2": { "field": theirs, "health": 12 },
            }));
            (s.unit_at(AI, 1).id, s.state().clone())
        };
        let mut states: Vec<GameState> = Vec::new();
        for theirs in [json!([]), json!(["stand-in (1) 0/5 Taunt"])] {
            let (id, mut state) = board(theirs);
            find_instance_mut(&mut state, &id).expect("the 5/5").attack_ramp = Some(json_as(
                json!({ "attacks": 3, "percent": 15, "endsOnHero": true }),
            ));
            assert_eq!(ready_gap(&state, AI), 7.0);
            states.push(state);
        }
        let (id, mut barred) = board(json!(["stand-in (1) 0/5"]));
        let turn = barred.turn;
        find_instance_mut(&mut barred, &id)
            .expect("the 5/5")
            .memory
            .insert(
                jackioh_engine::effects::NO_HERO_ATTACK_TURN_KEY.to_string(),
                json!(turn),
            );
        assert_eq!(ready_gap(&barred, AI), 12.0);
        states.push(barred);
        assert_eq!(ready_gap_agrees_on(&states), 2);
    }

    /// Holds `ready_gap` to the reference on each state from both seats; how many had an attack to count.
    fn ready_gap_agrees_on(states: &[GameState]) -> usize {
        let mut with_attackers = 0;
        for state in states {
            for seat in PLAYER_IDS {
                let expected = ready_gap_by_legal_actions(state, seat);
                assert_eq!(ready_gap(state, seat), expected, "turn {}, {seat}", state.turn);
                let opp = opponent_of(seat);
                if state.result.is_none() && expected < f64::from(state.players[opp].hero.health) {
                    with_attackers += 1;
                }
            }
        }
        with_attackers
    }

    #[test]
    fn finds_the_golems_tribute_lethal_on_a_wide_hand_within_the_allowance_and_it_wins_on_every_world() {
        let dets = worlds(&wide_board(), "lethal-wide", 2);
        let counter = budget_counter();
        let line = find_lethal(&dets, AI, &counter, AI_BUDGET.lethal_nodes, Prices::NONE);
        assert!(line.is_some());
        assert!(counter.used() <= AI_BUDGET.lethal_nodes);
        assert!(counter.used() > AI_SEARCH.lethal_quick_nodes as usize);

        let line = line.unwrap_or_default();
        let first = line.first();
        assert_eq!(first.map(ActionBody::action_type), Some(ActionType::Play));
        let state = wide_board();
        let enemy_taunts = [
            mine(&state, HUMAN, "core-019").id,
            mine(&state, HUMAN, "core-055").id,
        ];
        let tributes: Vec<String> = match first {
            Some(ActionBody::Play { tributes, .. }) => tributes.clone().unwrap_or_default(),
            _ => vec![],
        };
        for taunt in &enemy_taunts {
            assert!(tributes.contains(taunt), "{tributes:?} lacks {taunt}");
        }
        for det in &dets {
            assert_eq!(
                play_out(det, &line)
                    .result
                    .and_then(|result| result.winner.player()),
                Some(AI)
            );
        }
    }

    #[test]
    fn the_depth_first_walk_alone_does_not_find_it_within_the_same_allowance() {
        // At the whole allowance this is the solver without the best-first walk.
        let dets = worlds(&wide_board(), "lethal-wide", 2);
        let counter = budget_counter();
        assert!(
            find_lethal_with_quick_nodes(
                &dets,
                AI,
                &counter,
                AI_BUDGET.lethal_nodes,
                AI_BUDGET.lethal_nodes,
                Prices::NONE,
            )
            .is_none()
        );
        assert_eq!(counter.used(), AI_BUDGET.lethal_nodes);
    }

    #[test]
    fn stops_after_the_depth_first_walk_when_that_walk_searched_the_whole_tree() {
        register_cards();
        let s = scenario(json!({
            "seed": "lethal-small",
            "active": AI,
            "turn": 9,
            "p1": { "hand": ["core-008"], "field": ["core-011"], "mana": 3, "library": ["core-008", "core-011"] },
            "p2": { "field": ["core-008"], "library": ["core-008", "core-011"], "health": 20 },
        }));
        let counter = budget_counter();
        assert!(
            find_lethal(
                &worlds(s.state(), "lethal-small", 2),
                AI,
                &counter,
                AI_BUDGET.lethal_nodes,
                Prices::NONE,
            )
            .is_none()
        );
        assert!(counter.used() > 0);
        assert!(counter.used() < AI_SEARCH.lethal_quick_nodes as usize);
    }

    /// R4807000: the AI holds only #97 Zephrys, an `AI_SEARCH.expensive_def_ids` card whose play costs more
    /// than the depth-first slice, against a hero at 3: only the best-first walk proves the lethal.
    #[test]
    fn r4807000_a_step_the_quick_slice_cannot_pay_for_leaves_the_rest_of_the_allowance_to_the_second_walk() {
        register_cards();
        let state = scenario(json!({
            "seed": "audit-zephrys", "active": AI, "turn": 9,
            "p1": { "hand": ["core-097"], "library": ["core-008", "core-008"] },
            "p2": { "health": 3, "library": ["core-008", "core-008"] },
        }))
        .state()
        .clone();
        let limit = AI_BUDGET.lethal_nodes;

        let counter = create_node_counter(limit, None);
        let second_walk =
            find_lethal_with_quick_nodes(std::slice::from_ref(&state), AI, &counter, limit, 0, Prices::NONE);
        assert!(second_walk.is_some(), "the best-first walk proves it");
        assert!(counter.used() < limit);

        let counter = create_node_counter(limit, None);
        let found = find_lethal(std::slice::from_ref(&state), AI, &counter, limit, Prices::NONE);
        let Some(line) = found else {
            panic!("find_lethal gave up after {} of {limit} nodes", counter.used())
        };
        assert!(
            counter.used() > AI_SEARCH.lethal_quick_nodes as usize,
            "the second walk ran"
        );
        assert!(counter.used() <= limit);
        let zephrys = mine(&state, AI, "core-097").id;
        assert!(
            matches!(line.first(), Some(ActionBody::Play { instance_id, .. }) if *instance_id == zephrys),
            "the line starts with the Zephrys play"
        );

        let replay = create_node_counter(limit, None);
        let mut current = state.clone();
        for action in &line {
            match simulate(&current, AI, action, &replay, Prices::NONE) {
                Some(Ok(next)) => current = next,
                _ => panic!("the line was refused at {}", action_key(action)),
            }
        }
        assert_eq!(current.result.and_then(|result| result.winner.player()), Some(AI));
    }

    fn in_defense_at_4(def_id: &str) -> GameState {
        register_cards();
        scenario(json!({
            "seed": "lethal-deft",
            "active": AI,
            "turn": 9,
            "p1": { "field": [{ "def": def_id, "position": "DEF" }], "library": ["core-008", "core-011"] },
            "p2": { "health": 4, "library": ["core-008", "core-011"] },
        }))
        .state()
        .clone()
    }

    #[test]
    fn switches_a_deft_unit_out_of_defense_position_and_attacks_the_hero_for_lethal() {
        // R49: Deft Duelist's switch to Attack spends only its switch, so its 4 reaches the hero.
        let state = in_defense_at_4("core-045");
        let duelist = mine(&state, AI, "core-045");
        let dets = worlds(&state, "lethal-deft", 2);
        let line = find_lethal(&dets, AI, &budget_counter(), AI_BUDGET.lethal_nodes, Prices::NONE);
        let expected = vec![
            ActionBody::SwitchPosition {
                instance_id: duelist.id.clone(),
            },
            ActionBody::Attack {
                attacker_id: duelist.id.clone(),
                target_id: format!("hero-{HUMAN}"),
            },
        ];
        assert_eq!(line, Some(expected.clone()));
        for det in &dets {
            assert_eq!(
                play_out(det, &expected)
                    .result
                    .and_then(|result| result.winner.player()),
                Some(AI)
            );
        }
    }

    #[test]
    fn finds_no_lethal_for_a_unit_in_defense_position_without_deft() {
        let state = in_defense_at_4("core-008");
        let dets = worlds(&state, "lethal-deft", 2);
        assert!(find_lethal(&dets, AI, &budget_counter(), AI_BUDGET.lethal_nodes, Prices::NONE,).is_none());
    }

    #[test]
    fn a_whole_ai_turn_on_the_wide_board_kills_the_hero_lethal_from_the_first_decision() {
        let run = run_puzzle("lethal-wide", wide());
        assert_eq!(
            run.end.result.and_then(|result| result.winner.player()),
            Some(AI),
            "{}",
            trace(&run.turn)
        );
        assert_eq!(
            run.turn.decisions.first().map(|decision| decision.reason),
            Some(DecisionReason::Lethal),
            "{}",
            trace(&run.turn)
        );
    }
}

mod the_positions_the_search_merges {
    use super::*;

    #[test]
    fn silencing_the_enemy_taunt_is_not_the_position_silencing_an_own_unit_reaches_and_the_solver_finds_its_lethal()
     {
        register_cards();
        let mut options = json!({ "seed": "lethal-silence", "active": AI, "turn": 9 });
        if let (Some(base), Value::Object(extra)) = (options.as_object_mut(), silence_board()) {
            for (key, value) in extra {
                base.insert(key, value);
            }
        }
        let state = scenario(options).state().clone();

        let silence = mine(&state, AI, "classicplus-009");
        let silencing = |target: &CardInstance| -> ActionBody {
            json_as::<ActionBody>(json!({
                "type": "play",
                "instanceId": silence.id,
                "targets": [{ "pick": "instance", "instanceId": target.id }],
            }))
        };
        let on_taunt = silencing(&mine(&state, HUMAN, "core-019"));
        let on_own = silencing(&mine(&state, AI, "core-025"));
        assert_ne!(
            search_signature(&play_out(&state, std::slice::from_ref(&on_taunt)), AI),
            search_signature(&play_out(&state, &[on_own]), AI)
        );

        let dets = worlds(&state, "lethal-silence", 2);
        let counter = budget_counter();
        let line = find_lethal(&dets, AI, &counter, AI_BUDGET.lethal_nodes, Prices::NONE).unwrap_or_default();
        assert_eq!(line.first().map(action_key), Some(action_key(&on_taunt)));
        for det in &dets {
            assert_eq!(
                play_out(det, &line)
                    .result
                    .and_then(|result| result.winner.player()),
                Some(AI)
            );
        }
    }

    #[test]
    #[ignore = "daily: eight walks; one_walks_children_with_one_signature_score_the_same_and_offer_the_same_moves checks one per pull request"]
    fn two_one_step_children_with_one_signature_score_the_same_and_offer_the_same_moves() {
        let merged = merged_children_agree(1..=8, 2);
        assert!(merged > 200, "{merged} merges");
    }

    #[test]
    fn one_walks_children_with_one_signature_score_the_same_and_offer_the_same_moves() {
        let merged = merged_children_agree(1..=1, 8);
        assert!(merged > 0, "the walk merges no children");
    }

    /// Holds the children one signature merges to one score and one set of moves, over the states of each
    /// walk `signature-{k}`, one in `every`; how many it compared.
    fn merged_children_agree(walks: std::ops::RangeInclusive<usize>, every: usize) -> usize {
        register_cards();
        let mut merged = 0;
        for k in walks {
            for state in random_policy_states(&format!("signature-{k}"), every, 600) {
                let Some(seat) = seat_to_act(&state) else {
                    continue;
                };
                let counter = create_node_counter(1_000_000, None);
                let mut groups: IndexMap<String, Vec<GameState>> = IndexMap::new();
                for action in candidate_actions(&state, seat, Prices::NONE) {
                    let Some(Ok(child)) = simulate(&state, seat, &action, &counter, Prices::NONE) else {
                        continue;
                    };
                    if line_status(&child, seat, state.turn) != LineStatus::Open {
                        continue;
                    }
                    groups
                        .entry(search_signature(&child, seat))
                        .or_default()
                        .push(child);
                }
                for children in groups.values() {
                    let first = &children[0];
                    for other in &children[1..] {
                        merged += 1;
                        assert_eq!(
                            evaluate(first, seat, NextSwing::Enemy, &AI_EVAL),
                            evaluate(other, seat, NextSwing::Enemy, &AI_EVAL),
                            "turn {}, {seat}",
                            state.turn
                        );
                        assert_eq!(
                            moves_but_lanes(first, seat),
                            moves_but_lanes(other, seat),
                            "turn {}, {seat}",
                            state.turn
                        );
                    }
                }
            }
        }
        merged
    }

    #[test]
    fn ready_gap_counts_a_windfury_unit_once_per_attack_it_has_left() {
        register_cards();
        let fresh = scenario(json!({
            "seed": "lethal-windfury",
            "active": AI,
            "turn": 9,
            "p1": { "field": ["meditative-091-1"] },
            "p2": { "health": 20, "library": ["core-008", "core-011"] },
        }))
        .state()
        .clone();
        assert_eq!(ready_gap(&fresh, AI), 10.0);

        let prime = mine(&fresh, AI, "meditative-091-1");
        let swing = ActionBody::Attack {
            attacker_id: prime.id.clone(),
            target_id: format!("hero-{HUMAN}"),
        };
        let once = play_out(&fresh, std::slice::from_ref(&swing));
        assert_eq!(once.players[HUMAN].hero.health, 15);
        assert_eq!(ready_gap(&once, AI), 10.0);
        assert_eq!(ready_gap(&once, AI), ready_gap_by_legal_actions(&once, AI));

        let twice = play_out(&fresh, &[swing.clone(), swing]);
        assert_eq!(twice.players[HUMAN].hero.health, 10);
        assert_eq!(ready_gap(&twice, AI), 10.0);
    }
}

mod duos_life_r964000 {
    use super::*;

    fn with_pool(state: &GameState, spent: bool) -> GameState {
        let mut out = state.clone();
        out.players[HUMAN].duos = Some(DuosLife {
            pool: 20,
            pool_cap: 20,
            spent,
            own_start: None,
        });
        out
    }

    #[test]
    fn r964000_ready_gap_measures_against_own_hp_and_the_pool_in_a_duos_duel() {
        register_cards();
        let state = scenario(json!({
            "seed": "lethal-duos",
            "active": AI,
            "turn": 9,
            "p1": { "field": ["core-025", "core-008", "core-011"] },
            "p2": { "health": 20 },
        }))
        .state()
        .clone();
        assert_eq!(ready_gap(&state, AI), 6.0, "a 1v1 hero at 20");
        assert_eq!(
            ready_gap(&with_pool(&state, false), AI),
            26.0,
            "20 own HP and a 20 pool"
        );
        assert_eq!(ready_gap(&with_pool(&state, true), AI), 6.0);
    }
}

/// R1965000: C #90 In Too Deep's reward L lets the AI play cards from its graveyard (R454), so a (0) Spell
/// there can be replayed; `decide` would replay it without end, so the best-first walk plays the line
/// trimmed to what it needs (`trim_lethal`).
mod free_replays_r1965000 {
    use super::*;
    use std::cell::Cell;

    use jackioh_ai::{AiOptions, AiTurnResult, decide, play_ai_turn, trim_lethal};
    use jackioh_engine::testkit::{Action, Scenario, is_play_of, reduce, subsystems};

    const IN_TOO_DEEP: &str = "classic-090";
    const LAST_HURRAH: &str = "classic-037";
    const SMALL_TIME_RECRUITS: &str = "meditative-062";
    const COIN: &str = "core-t-coin";
    /// Meditative+ #1.1 Base Camp, a (0) Spell token: two Coins.
    const BASE_CAMP: &str = "meditativeplus-001-1";
    /// Meditative+ #17 Dogpile, (1): 2 damage to an enemy, and casts another Dogpile at it.
    const DOGPILE: &str = "meditativeplus-017";
    const SPECIESIST: &str = "stand-in (2) 4/1 R8/2";
    const SEVEN_SEVEN: &str = "core-025";
    const FELINOR_TOKEN: &str = "core-t-felinor";
    const STOCKPILE: &str = "core-005";

    fn hold_reward_l(s: &mut Scenario) {
        let itd = s.card(IN_TOO_DEEP).id.clone();
        find_instance_mut(s.state_mut(), &itd)
            .expect("In Too Deep in the backrow")
            .memory
            .insert(
                subsystems::QUEST_MEMORY_KEY.to_string(),
                json!({ "active": [], "progress": {}, "done": ["9"], "auras": ["L"], "waiting": [] }),
            );
    }

    fn board(graveyard: &[&str]) -> GameState {
        register_cards();
        let mut s = scenario(json!({
            "seed": "r1965000",
            "active": AI,
            "turn": 9,
            "p1": {
                "field": [SEVEN_SEVEN, SPECIESIST],
                "backrow": [IN_TOO_DEEP],
                "graveyard": graveyard,
                "hand": [],
                "library": [],
            },
            "p2": {
                "health": 6,
                "field": [{ "def": FELINOR_TOKEN, "position": "DEF" }],
                "hand": [STOCKPILE],
                "library": [STOCKPILE, STOCKPILE, STOCKPILE, STOCKPILE],
            },
        }));
        hold_reward_l(&mut s);
        s.state().clone()
    }

    fn ai_turn(start: &GameState) -> AiTurnResult {
        let mut ai = AiOptions::with_budget(create_rng("r1965000", 0), AI_BUDGET);
        play_ai_turn(start, AI, &mut ai)
    }

    fn plays_made(turn: &AiTurnResult, id: &str) -> usize {
        turn.actions
            .iter()
            .filter(|action| is_play_of(&action.body, id))
            .count()
    }

    fn winner(turn: &AiTurnResult) -> Option<PlayerId> {
        turn.state
            .result
            .as_ref()
            .and_then(|result| result.winner.player())
    }

    fn worlds(state: &GameState, seed: &str) -> Vec<GameState> {
        let public = redact(state, AI);
        let mut rng = create_rng(seed, 0);
        (0..AI_BUDGET.determinizations)
            .map(|_| determinize(&public, AI, &mut rng, DeterminizeOptions::default()))
            .collect()
    }

    fn wins_without_replaying(graveyard: &[&str]) {
        let start = board(graveyard);
        let turn = ai_turn(&start);
        assert_eq!(winner(&turn), Some(AI), "{}", trace(&turn));
        for def in graveyard {
            let id = mine(&start, AI, def).id;
            assert!(
                legal_actions(&start, AI).iter().any(
                    |action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == id)
                ),
                "{def} is offered from the graveyard"
            );
            assert_eq!(plays_made(&turn, &id), 0, "{def}: {}", trace(&turn));
        }
    }

    #[test]
    fn r1965000_free_spells_that_change_nothing_are_not_played_before_the_lethal() {
        wins_without_replaying(&[LAST_HURRAH, SMALL_TIME_RECRUITS]);
    }

    #[test]
    fn r1965000_a_coin_the_lethal_does_not_need_is_not_played_before_it() {
        wins_without_replaying(&[COIN]);
    }

    #[test]
    fn r1965000_a_coin_and_the_two_spells_are_not_played_before_the_lethal() {
        wins_without_replaying(&[COIN, LAST_HURRAH, SMALL_TIME_RECRUITS]);
    }

    #[test]
    fn r1965000_trim_lethal_cuts_the_replays_the_walk_proved_the_lethal_behind() {
        let start = board(&[COIN]);
        let dets = worlds(&start, "r1965000-trim");
        let counter = budget_counter();
        let found = find_lethal(&dets, AI, &counter, AI_BUDGET.lethal_nodes, Prices::NONE).expect("a lethal");
        let coin = mine(&start, AI, COIN).id;
        assert!(
            matches!(found.first(), Some(ActionBody::Play { instance_id, .. }) if *instance_id == coin),
            "the walk opens with the Coin: {found:?}"
        );
        let trimmed =
            trim_lethal(&dets, AI, found, &counter, Prices::NONE).expect("the trim fits the budget");
        let speciesist = mine(&start, AI, SPECIESIST).id;
        let seven = mine(&start, AI, SEVEN_SEVEN).id;
        let token = mine(&start, HUMAN, FELINOR_TOKEN).id;
        assert_eq!(
            trimmed,
            vec![
                ActionBody::Attack {
                    attacker_id: speciesist,
                    target_id: token
                },
                ActionBody::Attack {
                    attacker_id: seven,
                    target_id: format!("hero-{HUMAN}")
                },
            ]
        );
        assert!(counter.used() <= AI_BUDGET.nodes, "{} nodes", counter.used());
    }

    #[test]
    fn r1965000_trim_lethal_drops_a_free_play_between_two_steps_the_lethal_needs() {
        let start = board(&[COIN]);
        let dets = worlds(&start, "r1965000-trim");
        let coin = mine(&start, AI, COIN).id;
        let replay = legal_actions(&start, AI)
            .into_iter()
            .find(|action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == coin))
            .expect("the Coin is offered from the graveyard");
        let clear = ActionBody::Attack {
            attacker_id: mine(&start, AI, SPECIESIST).id,
            target_id: mine(&start, HUMAN, FELINOR_TOKEN).id,
        };
        let hit = ActionBody::Attack {
            attacker_id: mine(&start, AI, SEVEN_SEVEN).id,
            target_id: format!("hero-{HUMAN}"),
        };
        let counter = budget_counter();
        assert_eq!(
            trim_lethal(
                &dets,
                AI,
                vec![clear.clone(), replay, hit.clone()],
                &counter,
                Prices::NONE
            ),
            Some(vec![clear, hit])
        );
    }

    const CLOCKED_DECISIONS: usize = 30;

    /// A clock that stops a decision inside the trim leaves no proved lethal.
    #[test]
    fn r1965000_a_clock_that_stops_the_trim_plays_no_coin_and_the_turn_ends() {
        let start = board(&[COIN]);
        let coin = mine(&start, AI, COIN).id;
        let unhurried = decide(
            &start,
            AI,
            &mut AiOptions::with_budget(create_rng("r1965000", 0), AI_BUDGET),
        )
        .expect("the AI acts")
        .stats
        .nodes;
        for stop_after in 0..=unhurried {
            let mut state = start.clone();
            let mut rng = create_rng("r1965000", 0);
            for n in 0..CLOCKED_DECISIONS {
                let polls = Cell::new(0usize);
                let stop = || {
                    polls.set(polls.get() + 1);
                    polls.get() > stop_after
                };
                let mut ai = AiOptions {
                    rng,
                    budget: AI_BUDGET,
                    should_stop: Some(&stop),
                    wrap_up: None,
                };
                let decision = decide(&state, AI, &mut ai).expect("the AI acts");
                rng = ai.rng;
                assert!(
                    !matches!(&decision.action, ActionBody::Play { instance_id, .. } if *instance_id == coin),
                    "stopped after {stop_after} polls, decision {n} plays the Coin"
                );
                let next = reduce(&state, &Action::new(decision.action, AI, format!("t{n}")));
                assert_eq!(next.error, None, "stopped after {stop_after} polls, decision {n}");
                state = next.state;
                if state.result.is_some() || state.active != AI {
                    break;
                }
            }
            assert!(
                state.result.is_some() || state.active != AI,
                "stopped after {stop_after} polls, the turn did not end"
            );
        }
    }

    /// A replay the lethal needs is kept: Base Camp adds two Coins, one pays for a Dogpile, which casts the
    /// other at the enemy hero for 4.
    #[test]
    fn r1965000_a_replay_the_lethal_needs_is_found_and_kept() {
        register_cards();
        let mut s = scenario(json!({
            "seed": "r1965000-base-camp",
            "active": AI,
            "turn": 9,
            "p1": {
                "mana": 0,
                "backrow": [IN_TOO_DEEP],
                "graveyard": [BASE_CAMP],
                "hand": [DOGPILE, DOGPILE],
                "library": [],
            },
            "p2": {
                "health": 4,
                "hand": [STOCKPILE],
                "library": [STOCKPILE, STOCKPILE, STOCKPILE, STOCKPILE],
            },
        }));
        hold_reward_l(&mut s);
        let camp = s.card(BASE_CAMP).id.clone();
        let log = &mut s.state_mut().players[AI].turn_log;
        log.played_ids.push(camp.clone());
        log.cards_played += 1;
        let start = s.state().clone();

        let dets = worlds(&start, "r1965000-base-camp");
        let counter = budget_counter();
        let found = find_lethal(&dets, AI, &counter, AI_BUDGET.lethal_nodes, Prices::NONE).expect("a lethal");
        assert!(
            matches!(found.first(), Some(ActionBody::Play { instance_id, .. }) if *instance_id == camp),
            "{found:?}"
        );
        assert_eq!(
            trim_lethal(&dets, AI, found.clone(), &counter, Prices::NONE),
            Some(found)
        );

        let turn = ai_turn(&start);
        assert_eq!(winner(&turn), Some(AI), "{}", trace(&turn));
        assert_eq!(plays_made(&turn, &camp), 1, "{}", trace(&turn));
    }
}

mod hero_ineligible_attacks {
    use super::*;

    fn board(seed: &str, field: Value, enemy: Value) -> GameState {
        register_cards();
        scenario(json!({
            "seed": seed,
            "active": AI,
            "turn": 9,
            "p1": { "field": field, "library": ["core-008", "core-011"] },
            "p2": { "field": enemy, "health": 10, "library": ["core-008", "core-011"] },
        }))
        .state()
        .clone()
    }

    fn fresh(state: &GameState, def_id: &str) -> GameState {
        let mut out = state.clone();
        let id = mine(&out, AI, def_id).id;
        let turn = out.turn;
        find_instance_mut(&mut out, &id).expect("the unit").summoned_turn = Some(turn);
        out
    }

    #[test]
    fn a_fresh_rush_unit_with_a_unit_to_attack_leaves_the_gap_at_the_heros_health() {
        let ready = board("lethal-fresh-rush", json!(["classic-076"]), json!(["core-008"]));
        assert_eq!(ready_gap(&ready, AI), 6.0);
        // §6.1: Rush on its summon turn.
        let sick = fresh(&ready, "classic-076");
        assert_eq!(ready_gap(&sick, AI), 10.0);
        assert_eq!(ready_gap_by_legal_actions(&sick, AI), 10.0);
        assert_eq!(face_threat(&sick, AI), 4);
    }

    #[test]
    fn a_fresh_charge_unit_still_counts_at_the_hero() {
        let state = fresh(
            &board("lethal-fresh-charge", json!(["core-045"]), json!(["core-008"])),
            "core-045",
        );
        assert_eq!(ready_gap(&state, AI), 6.0);
    }

    #[test]
    fn a_fresh_rush_unit_still_binds_a_taunt_and_frees_a_ready_attacker_for_the_face() {
        let ready = board(
            "lethal-fresh-taunt",
            json!(["core-032", "core-011"]),
            json!(["classicplus-026"]),
        );
        let sick = fresh(&ready, "core-032");
        assert_eq!(ready_gap(&sick, AI), 7.0);
        assert_eq!(ready_gap_by_legal_actions(&sick, AI), 7.0);
        // R3937000: the smallest attacker that destroys Tommy Tempo (Timmy's 3) goes first; Panther's 7 face.
        assert_eq!(face_threat(&sick, AI), 7);
    }
}

/// R4806000: a lethal standing only in the second lane the solver tries a play in (SPEC §9.9): Core #45
/// Deft Duelist (4/3 Charge) in hand, the enemy hero at 4. `candidate_actions` offers the play in two
/// lanes, the losing one first; both reach one `search_signature`.
mod lane_placements {
    use super::*;
    use jackioh_ai::lethal_hint;

    const DUELIST: &str = "core-045";
    /// Core #1 Big D-fender, a 0/7.
    const WALL: &str = "core-001";
    const MENACE: &str = "core-019";
    /// S #157 The Gauntlet: the middle three lanes' Units attack only each other (R1849005).
    const GAUNTLET: &str = "stinkyscape-157";
    /// R3554003: the lane the slash voids; 1-2 are the Left half, 4-5 the Right.
    const SLASH_LANE: i32 = 3;

    /// The Taunt in the enemy's lane 2 walls the Left half; the Duelist's lanes are 2 and 4.
    fn slashed_board() -> GameState {
        register_cards();
        let mut s = scenario(json!({
            "seed": "r4806000-lanes", "active": AI, "turn": 9,
            "p1": { "hand": [DUELIST], "field": [{ "def": WALL, "lane": 1 }], "library": ["core-008", "core-008"] },
            "p2": { "field": [{ "def": MENACE, "lane": 2 }], "health": 4, "library": ["core-008", "core-008"] },
        }));
        s.state_mut().slashed_lane = Some(SLASH_LANE);
        s.state().clone()
    }

    fn gauntlet_board() -> GameState {
        register_cards();
        scenario(json!({
            "seed": "r4806000-lanes", "active": AI, "turn": 9,
            "p1": {
                "hand": [DUELIST],
                "backrow": [GAUNTLET],
                "field": [{ "def": WALL, "lane": 1 }, { "def": WALL, "lane": 2 }, { "def": WALL, "lane": 3 }],
                "library": ["core-008", "core-008"],
            },
            "p2": { "health": 4, "library": ["core-008", "core-008"] },
        }))
        .state()
        .clone()
    }

    fn duelist_plays(state: &GameState) -> Vec<(i32, ActionBody)> {
        let duelist = mine(state, AI, DUELIST).id;
        candidate_actions(state, AI, Prices::NONE)
            .into_iter()
            .filter_map(|action| match &action {
                ActionBody::Play {
                    instance_id,
                    zone: Some(zone),
                    ..
                } if *instance_id == duelist => Some((zone.lane, action.clone())),
                _ => None,
            })
            .collect()
    }

    /// Offered in `losing` then `winning`; `losing` leaves no hero attack, `winning` and the attack win.
    fn finds_the_lethal_in_the_second_lane(state: &GameState, losing: i32, winning: i32) {
        let plays = duelist_plays(state);
        assert_eq!(
            plays.iter().map(|(lane, _)| *lane).collect::<Vec<_>>(),
            vec![losing, winning]
        );
        let at_hero = ActionBody::Attack {
            attacker_id: mine(state, AI, DUELIST).id,
            target_id: format!("hero-{HUMAN}"),
        };
        let walled = play_out(state, std::slice::from_ref(&plays[0].1));
        assert!(
            !legal_actions(&walled, AI).contains(&at_hero),
            "lane {losing} may hit the hero"
        );
        let line = vec![plays[1].1.clone(), at_hero];
        assert_eq!(
            play_out(state, &line)
                .result
                .and_then(|result| result.winner.player()),
            Some(AI)
        );

        let counter = create_node_counter(AI_BUDGET.lethal_nodes, None);
        assert_eq!(
            find_lethal(
                std::slice::from_ref(state),
                AI,
                &counter,
                AI_BUDGET.lethal_nodes,
                Prices::NONE
            ),
            Some(line)
        );
        assert!(lethal_hint(state, AI, None));
    }

    #[test]
    fn r4806000_across_the_slash_the_solver_finds_the_lethal_in_the_second_lane_a_play_is_tried_in() {
        finds_the_lethal_in_the_second_lane(&slashed_board(), 2, 4);
    }

    #[test]
    fn r4806000_outside_the_gauntlet_the_solver_finds_the_lethal_in_the_second_lane_a_play_is_tried_in() {
        finds_the_lethal_in_the_second_lane(&gauntlet_board(), 4, 5);
    }
}

/// R8786000 (#8786): IA #157 Containment Field takes the Taunt off the hero, and only the Taunt.
mod containment {
    use super::*;
    use jackioh_ai::lethal_hint;

    const FIELD: &str = "infiniteassault-157";
    const ATTACKER: &str = "core-008";
    const BIGGER: &str = "core-025";
    const MENACE: &str = "core-019";

    /// A ready 4/4 and the Field with 2 mana, against 4 health behind `lanes` of the 7/7 and the Taunt.
    fn walled(lanes: (i32, i32)) -> GameState {
        register_cards();
        scenario(json!({
            "seed": "r8786000-containment", "active": AI, "turn": 9,
            "p1": { "hand": [FIELD], "field": [ATTACKER], "mana": 2, "library": ["core-008", "core-008"] },
            "p2": {
                "field": [{ "def": BIGGER, "lane": lanes.0 }, { "def": MENACE, "lane": lanes.1 }],
                "health": 4,
                "library": ["core-008", "core-008"],
            },
        }))
        .state()
        .clone()
    }

    #[test]
    fn r8786000_the_solver_contains_the_taunt_behind_a_bigger_unit() {
        for lanes in [(1, 3), (3, 1)] {
            let state = walled(lanes);
            let menace = mine(&state, HUMAN, MENACE).id;
            let counter = create_node_counter(AI_BUDGET.lethal_nodes, None);
            let line = find_lethal(
                std::slice::from_ref(&state),
                AI,
                &counter,
                AI_BUDGET.lethal_nodes,
                Prices::NONE,
            )
            .unwrap_or_else(|| panic!("{lanes:?}: no lethal after {} nodes", counter.used()));
            assert!(
                line.iter().any(
                    |action| matches!(action, ActionBody::Play { targets: Some(targets), .. }
                    if targets.iter().any(|picked| matches!(picked,
                        Selection::Instance { instance_id } if *instance_id == menace)))
                ),
                "{lanes:?}: {line:?}"
            );
            assert_eq!(
                play_out(&state, &line)
                    .result
                    .and_then(|result| result.winner.player()),
                Some(AI)
            );
            assert!(lethal_hint(&state, AI, None), "{lanes:?}");
        }
    }
}

/// R8786000 (#8828): S #157 The Gauntlet's attack ban shows in no Unit's view, so silencing it and silencing
/// the Field Spell beside it differ only in which backrow card is Vanilla.
mod silenced_backrow {
    use super::*;
    use jackioh_ai::lethal_hint;

    const SILENCE: &str = "classicplus-009";
    const GAUNTLET: &str = "stinkyscape-157";
    const BAUBLE: &str = "classicplus-061";

    /// A ready 4/4 inside The Gauntlet and a Radiant Silence, against 4 health and `backrow`.
    fn trapped(backrow: [&str; 2]) -> GameState {
        register_cards();
        scenario(json!({
            "seed": "r8786000-gauntlet", "active": AI, "turn": 9,
            "p1": {
                "hand": [{ "def": SILENCE, "radiant": true }],
                "field": [{ "def": "core-008", "lane": 3 }],
                "library": ["core-008", "core-008"],
            },
            "p2": { "backrow": backrow, "health": 4, "library": ["core-008", "core-008"] },
        }))
        .state()
        .clone()
    }

    #[test]
    fn r8786000_the_solver_silences_the_gauntlet_beside_another_field_spell() {
        for backrow in [[BAUBLE, GAUNTLET], [GAUNTLET, BAUBLE]] {
            let state = trapped(backrow);
            let gauntlet = mine(&state, HUMAN, GAUNTLET).id;
            let counter = create_node_counter(AI_BUDGET.lethal_nodes, None);
            let line = find_lethal(
                std::slice::from_ref(&state),
                AI,
                &counter,
                AI_BUDGET.lethal_nodes,
                Prices::NONE,
            )
            .unwrap_or_else(|| panic!("{backrow:?}: no lethal after {} nodes", counter.used()));
            assert!(
                line.iter().any(
                    |action| matches!(action, ActionBody::Play { targets: Some(targets), .. }
                    if targets.iter().any(|picked| matches!(picked,
                        Selection::Instance { instance_id } if *instance_id == gauntlet)))
                ),
                "{backrow:?}: {line:?}"
            );
            assert_eq!(
                play_out(&state, &line)
                    .result
                    .and_then(|result| result.winner.player()),
                Some(AI)
            );
            assert!(lethal_hint(&state, AI, None), "{backrow:?}");
        }
    }
}
