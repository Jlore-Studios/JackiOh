//! Candidate moves and the search's contract (https://github.com/Jlore-Studios/JackiOh/blob/636d34b9a749d069264b438f761b82c9238e2bd7/docs/polish/3-ai.md B14, B15).
//!
//! B14: `candidateActions` is `legalActions` minus concede, offerDraw, answerDraw (R84) and the mulligan;
//! plays differing only in lane collapse to the lowest lane per placement (the midlane lane when it has
//! one, R2203001), at most `AI_SEARCH.zone_variants` (#1014; the root keeps all, #1635); endTurn last.
//! B15: `decide` is pure in (state, seat, rng seed, budget), never exceeds the budget, always returns a
//! legal action, even when the clock says stop at the first poll.

use std::cell::Cell;

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, act, ai_options, budget_counter, dealt_game, is_legal, js, trace};

const SKIPPED: &[ActionType] = &[
    ActionType::Concede,
    ActionType::OfferDraw,
    ActionType::AnswerDraw,
    ActionType::Mulligan,
];

fn body(literal: Value) -> ActionBody {
    json_as(literal)
}

fn mid_game() -> GameState {
    jackioh_cards::register_all();
    scenario(json!({
        "seed": "search-mid",
        "p1": { "hand": ["core-008", "core-035"], "field": ["core-011"], "library": ["core-020", "core-053"] },
        "p2": {
            "hand": ["core-005", "core-016"],
            "field": ["core-008"],
            "backrow": [{ "def": "core-041", "faceUp": false }],
            "library": ["core-019", "core-047"],
            "health": 20,
        },
    }))
    .state()
    .clone()
}

fn without_zone(action: &ActionBody) -> String {
    match action {
        ActionBody::Play { .. } => {
            let mut rest = action.clone();
            if let ActionBody::Play { zone, .. } = &mut rest {
                *zone = None;
            }
            action_key(&rest)
        }
        _ => action_key(action),
    }
}

fn lane_of(action: &ActionBody) -> Option<i32> {
    match action {
        ActionBody::Play { zone: Some(zone), .. } => Some(zone.lane),
        _ => None,
    }
}

/// One zone as B14's placement reads it: `|` past the board's edge, else the card a lane read meets there
/// (a covering GIGA included, `-` none, R4799001), a carried Unit, cards beneath, `L` Locked.
fn zone_reading(state: &GameState, slot: ZoneSlot) -> String {
    if slot.lane < 1 || slot.lane > row_size(slot.row) {
        return "|".to_string();
    }
    format!(
        "{}{}:{}{}",
        occupant_at(state, slot).map_or("-", |card| card.id.as_str()),
        carried_at(state, slot).map_or(String::new(), |unit| format!("+{}", unit.id)),
        beneath_at(state, slot).len(),
        if is_locked(state, slot) { "L" } else { "" },
    )
}

/// B14's placement of a play into `zone`: the slashed half its lane is on (R4799001), the zones
/// beside it, then the lane's four zones.
fn placement(state: &GameState, seat: PlayerId, zone: &ZoneChoice) -> String {
    let other_row = if zone.row == Row::Units {
        Row::Backrow
    } else {
        Row::Units
    };
    let enemy = seat.opponent();
    let zones = [
        (seat, zone.row, zone.lane - 1),
        (seat, zone.row, zone.lane + 1),
        (seat, zone.row, zone.lane),
        (seat, other_row, zone.lane),
        (enemy, Row::Units, zone.lane),
        (enemy, Row::Backrow, zone.lane),
    ]
    .into_iter()
    .map(|(player, row, lane)| zone_reading(state, ZoneSlot { player, row, lane }))
    .collect::<Vec<_>>()
    .join("/");
    format!("{:?}/{zones}", half_of_lane(state, zone.lane))
}

fn offered_lanes(state: &GameState, def_id: &str) -> Vec<i32> {
    lanes_of(state, def_id, &candidate_actions(state, AI, Prices::NONE))
}

fn root_offered_lanes(state: &GameState, def_id: &str) -> Vec<i32> {
    lanes_of(state, def_id, &root_candidate_actions(state, AI, Prices::NONE))
}

fn lanes_of(state: &GameState, def_id: &str, actions: &[ActionBody]) -> Vec<i32> {
    let id = hand_id(state, def_id);
    let mut lanes: Vec<i32> = actions
        .iter()
        .filter_map(|action| match action {
            ActionBody::Play {
                instance_id,
                zone: Some(zone),
                ..
            } if *instance_id == id => Some(zone.lane),
            _ => None,
        })
        .collect();
    lanes.sort();
    lanes
}

fn hand_id(state: &GameState, def_id: &str) -> String {
    state.players[AI]
        .hand
        .iter()
        .find(|card| card.def_id == def_id)
        .map(|card| card.id.clone())
        .expect("the card is in the AI's hand")
}

fn is_play(action: &ActionBody) -> bool {
    matches!(action, ActionBody::Play { .. })
}

fn crowded_row() -> GameState {
    jackioh_cards::register_all();
    scenario(json!({
        "seed": "search-crowded-row",
        "p1": { "hand": ["core-008"] },
        "p2": { "field": ["core-011", "core-011", "core-011", "core-011", "core-011"] },
    }))
    .state()
    .clone()
}

mod candidate_actions_b14 {
    use super::*;

    #[test]
    fn b14_action_key_is_canonical_key_order_does_not_matter_and_different_actions_differ() {
        assert_eq!(
            action_key(&body(
                json!({ "type": "attack", "attackerId": "c1", "targetId": "hero-p2" })
            )),
            action_key(&body(
                json!({ "targetId": "hero-p2", "attackerId": "c1", "type": "attack" })
            )),
        );
        assert_ne!(
            action_key(&body(
                json!({ "type": "attack", "attackerId": "c1", "targetId": "hero-p2" })
            )),
            action_key(&body(
                json!({ "type": "attack", "attackerId": "c1", "targetId": "c9" })
            )),
        );
        assert_ne!(
            action_key(&body(
                json!({ "type": "play", "instanceId": "c1", "zone": { "row": "units", "lane": 2 } })
            )),
            action_key(&body(
                json!({ "type": "play", "instanceId": "c1", "zone": { "row": "units", "lane": 3 } })
            )),
        );
    }

    #[test]
    fn b14_is_legal_actions_minus_concede_offer_draw_answer_draw_and_mulligan_zones_collapsed_end_turn_last()
    {
        let state = mid_game();
        let legal = legal_actions(&state, AI);
        let candidates = candidate_actions(&state, AI, Prices::NONE);
        let legal_keys: IndexSet<String> = legal.iter().map(action_key).collect();

        for action in &candidates {
            assert!(legal_keys.contains(&action_key(action)), "{}", action_key(action));
            assert!(!SKIPPED.contains(&action.action_type()));
        }
        let candidate_keys: IndexSet<String> = candidates.iter().map(action_key).collect();
        assert_eq!(candidate_keys.len(), candidates.len());

        for action in &legal {
            if is_play(action) || SKIPPED.contains(&action.action_type()) {
                continue;
            }
            assert!(
                candidate_keys.contains(&action_key(action)),
                "{}",
                action_key(action)
            );
        }

        let cap = AI_SEARCH.zone_variants as usize;
        let mut groups: IndexMap<String, Vec<ActionBody>> = IndexMap::new();
        for action in &legal {
            if !is_play(action) {
                continue;
            }
            groups
                .entry(without_zone(action))
                .or_default()
                .push(action.clone());
        }
        assert!(
            groups.values().any(|group| group.len() > 2),
            "some play is offered in 3+ lanes"
        );
        for (key, group) in &groups {
            let offered: Vec<&ActionBody> = candidates
                .iter()
                .filter(|action| is_play(action) && without_zone(action) == *key)
                .collect();
            if group.iter().all(|action| lane_of(action).is_none()) {
                let offered_keys: Vec<String> = offered.iter().map(|action| action_key(action)).collect();
                let group_keys: Vec<String> = group.iter().map(action_key).collect();
                assert_eq!(offered_keys, group_keys, "{key}");
                continue;
            }
            let mut placements: IndexSet<String> = IndexSet::new();
            let mut expected: Vec<Option<i32>> = Vec::new();
            for action in group {
                let ActionBody::Play { zone: Some(zone), .. } = action else {
                    continue;
                };
                if placements.len() < cap && placements.insert(placement(&state, AI, zone)) {
                    expected.push(Some(zone.lane));
                }
            }
            expected.sort_by_key(|lane| lane.unwrap_or(0));
            let mut offered_lanes: Vec<Option<i32>> = offered.iter().map(|action| lane_of(action)).collect();
            offered_lanes.sort_by_key(|lane| lane.unwrap_or(0));
            assert_eq!(offered_lanes, expected, "{key}");
        }

        assert_eq!(
            candidates
                .iter()
                .filter(|action| **action == ActionBody::EndTurn)
                .count(),
            1
        );
        assert_eq!(candidates.last(), Some(&ActionBody::EndTurn));
    }

    #[test]
    fn b14_a_play_with_one_free_lane_keeps_that_lane_and_one_with_two_free_lanes_keeps_both() {
        jackioh_cards::register_all();
        let one = scenario(json!({
            "seed": "search-one-lane",
            "p1": { "hand": ["core-008"], "field": ["core-011", "core-020", "core-019", "core-025"] },
            "p2": { "hand": ["core-005"] },
        }))
        .state()
        .clone();
        let one_lanes: Vec<Option<i32>> = candidate_actions(&one, AI, Prices::NONE)
            .iter()
            .filter(|action| is_play(action))
            .map(lane_of)
            .collect();
        assert_eq!(one_lanes, vec![Some(5)]);

        let two = scenario(json!({
            "seed": "search-two-lanes",
            "p1": { "hand": ["core-008"], "field": ["core-011", "core-020", "core-019"] },
            "p2": { "hand": ["core-005"] },
        }))
        .state()
        .clone();
        let mut two_lanes: Vec<Option<i32>> = candidate_actions(&two, AI, Prices::NONE)
            .iter()
            .filter(|action| is_play(action))
            .map(lane_of)
            .collect();
        two_lanes.sort_by_key(|lane| lane.unwrap_or(0));
        assert_eq!(two_lanes, vec![Some(4), Some(5)]);
    }

    #[test]
    fn b14_a_play_keeps_one_lane_of_each_placement_every_one_at_the_root_none_past_the_cap_deeper() {
        jackioh_cards::register_all();
        let cap = AI_SEARCH.zone_variants as usize;
        let empty = scenario(json!({
            "seed": "search-empty-row",
            "p1": { "hand": ["core-008"] },
            "p2": { "hand": ["core-005"] },
        }))
        .state()
        .clone();
        let mut expected: Vec<i32> = [1, 3, 5].into_iter().take(cap).collect();
        expected.sort();
        assert_eq!(offered_lanes(&empty, "core-008"), expected);
        assert_eq!(root_offered_lanes(&empty, "core-008"), vec![1, 3, 5]);

        let crowded = crowded_row();
        let deeper = (1..=5).take(cap).collect::<Vec<i32>>();
        assert_eq!(offered_lanes(&crowded, "core-008"), deeper);
        assert_eq!(root_offered_lanes(&crowded, "core-008"), vec![1, 2, 3, 4, 5]);
        let root = root_expansion(&crowded, AI, AI_BUDGET.root_branching, Prices::NONE);
        assert_eq!(lanes_of(&crowded, "core-008", &root), vec![1, 2, 3, 4, 5]);
        let deeper_expansion = expansion(&crowded, AI, AI_BUDGET.branching, Prices::NONE);
        assert_eq!(lanes_of(&crowded, "core-008", &deeper_expansion), deeper);
    }

    /// B14: a face-down card behind lane 3 only makes lane 3 its own placement.
    #[test]
    fn b14_a_placement_reads_the_seats_other_zone_and_keeps_its_lowest_lane_outside_the_midlane() {
        jackioh_cards::register_all();
        let state = scenario(json!({
            "seed": "search-other-row",
            "p1": { "hand": ["core-008"], "backrow": [{ "def": "core-041", "lane": 3 }] },
            "p2": { "hand": ["core-005"] },
        }))
        .state()
        .clone();
        assert_eq!(midlane_lanes_of(&state, AI), vec![3]);
        let zone = |lane: i32| ZoneChoice {
            row: Row::Units,
            lane,
            player: None,
        };
        assert_ne!(placement(&state, AI, &zone(2)), placement(&state, AI, &zone(3)));
        assert_eq!(placement(&state, AI, &zone(2)), placement(&state, AI, &zone(4)));
        assert_eq!(root_offered_lanes(&state, "core-008"), vec![1, 2, 3, 5]);
    }

    /// R1086: an Equip play lands on its host, so Sentient Cat Ears (M #67) goes onto each of three Mr.
    /// Vanillas.
    #[test]
    fn r1086_an_equip_play_onto_each_host_is_kept_past_the_zone_cap() {
        jackioh_cards::register_all();
        let state = scenario(json!({
            "seed": "search-equip-hosts",
            "p1": { "hand": ["meditative-067"], "field": ["core-008", "core-008", "core-008"] },
            "p2": { "hand": ["core-005"] },
        }))
        .state()
        .clone();
        let ears = hand_id(&state, "meditative-067");
        let equips: Vec<i32> = candidate_actions(&state, AI, Prices::NONE)
            .iter()
            .filter_map(|action| match action {
                ActionBody::Play {
                    instance_id,
                    zone: Some(zone),
                    equip: Some(true),
                    ..
                } if *instance_id == ears => Some(zone.lane),
                _ => None,
            })
            .collect();
        assert!(equips.len() > AI_SEARCH.zone_variants as usize);
        let mut hosts = equips.clone();
        hosts.sort();
        assert_eq!(hosts, vec![1, 2, 3]);
    }

    /// #1635: the lethal solver, the reply (`candidate_actions_in`) and a line's later actions
    /// (`candidate_set`) keep the lowest AI_SEARCH.zone_variants.
    #[test]
    fn the_lethal_solver_and_the_reply_keep_zone_variants_lanes_and_only_the_root_keeps_every_one() {
        let crowded = crowded_row();
        let capped = (1..=5)
            .take(AI_SEARCH.zone_variants as usize)
            .collect::<Vec<i32>>();
        assert_eq!(
            lanes_of(
                &crowded,
                "core-008",
                &candidate_actions(&crowded, AI, Prices::NONE)
            ),
            capped
        );
        assert_eq!(
            lanes_of(
                &crowded,
                "core-008",
                &candidate_actions_in(&crowded, AI, legal_actions(&crowded, AI), Prices::NONE)
            ),
            capped
        );
        assert_eq!(
            lanes_of(&crowded, "core-008", &candidate_set(&crowded, AI)),
            capped
        );
        assert_eq!(
            lanes_of(
                &crowded,
                "core-008",
                &root_candidate_actions(&crowded, AI, Prices::NONE)
            ),
            vec![1, 2, 3, 4, 5]
        );
        assert_eq!(
            lanes_of(&crowded, "core-008", &root_candidate_set(&crowded, AI)),
            vec![1, 2, 3, 4, 5]
        );
    }

    #[test]
    fn b14_an_attack_on_the_enemy_hero_leads_plays_come_before_position_switches_and_end_turn_trails() {
        let state = mid_game();
        let candidates = candidate_actions(&state, AI, Prices::NONE);
        let first = candidates.first();
        assert_eq!(first.map(|action| action.action_type()), Some(ActionType::Attack));
        let target = match first {
            Some(ActionBody::Attack { target_id, .. }) => Some(target_id.as_str()),
            _ => None,
        };
        assert_eq!(target, Some("hero-p2"));

        let last_play = candidates
            .iter()
            .enumerate()
            .filter(|(_, action)| is_play(action))
            .map(|(at, _)| at)
            .max();
        let first_switch = candidates
            .iter()
            .position(|action| matches!(action, ActionBody::SwitchPosition { .. }));
        if let Some(first_switch) = first_switch {
            assert!(last_play.is_none_or(|last_play| first_switch > last_play));
        }
        assert_eq!(
            candidates
                .iter()
                .position(|action| *action == ActionBody::EndTurn),
            Some(candidates.len() - 1)
        );
    }

    /// R1759000: with every position switch past a level's `branching` moves, the cut keeps the first
    /// `AI_SEARCH.position_switches` of the stand-downs beside endTurn, and keeps none twice where the
    /// width holds them all.
    #[test]
    fn r1759000_position_switches_survive_truncation_up_to_named_constant() {
        jackioh_cards::register_all();
        let state = scenario(json!({
            "seed": "search-switches-survive",
            "p1": { "field": ["core-008", "core-008", "core-008"], "hand": ["core-003", "core-004", "core-011"], "mana": 5 },
            "p2": { "field": ["core-030"] },
        }))
        .state()
        .clone();
        let candidates = candidate_actions(&state, AI, Prices::NONE);
        let width = AI_BUDGET.branching;
        let stand_downs: Vec<ActionBody> = candidates
            .iter()
            .filter(|action| stands_down(&state, action))
            .cloned()
            .collect();
        assert_eq!(stand_downs.len(), 3);
        assert!(
            candidates
                .iter()
                .position(|action| stands_down(&state, action))
                .is_some_and(|first| first > width)
        );
        let kept = AI_SEARCH.position_switches as usize;
        assert!(0 < kept && kept < stand_downs.len());

        let expanded = expansion(&state, AI, width, Prices::NONE);
        assert_eq!(expanded.len(), width + kept + 1, "{expanded:?}");
        assert_eq!(expanded[..width], candidates[..width]);
        assert_eq!(expanded[width..width + kept], stand_downs[..kept]);
        assert_eq!(expanded.last(), Some(&ActionBody::EndTurn));

        assert_eq!(expansion(&state, AI, candidates.len(), Prices::NONE), candidates);
    }

    #[test]
    fn r1759000_the_kept_stand_downs_are_the_first_the_cut_left_out() {
        jackioh_cards::register_all();
        let state = scenario(json!({
            "seed": "search-switches-left-out",
            "p1": { "field": ["core-008", "core-008", "core-008"], "hand": ["core-003", "core-004", "core-011"], "mana": 5 },
            "p2": { "field": ["core-030"] },
        }))
        .state()
        .clone();
        let candidates = candidate_actions(&state, AI, Prices::NONE);
        let stand_downs: Vec<ActionBody> = candidates
            .iter()
            .filter(|action| stands_down(&state, action))
            .cloned()
            .collect();
        let first = candidates
            .iter()
            .position(|action| stands_down(&state, action))
            .expect("a stand-down");
        let width = first + 1;
        let kept = AI_SEARCH.position_switches as usize;
        assert!(stand_downs.len() > kept);
        let expanded = expansion(&state, AI, width, Prices::NONE);
        assert_eq!(expanded[..width], candidates[..width]);
        assert_eq!(expanded[width..width + kept], stand_downs[1..1 + kept]);
        assert_eq!(expanded.len(), width + kept + 1, "{expanded:?}");
    }

    #[test]
    fn r1759000_a_unit_no_enemy_would_beat_is_not_stood_down() {
        jackioh_cards::register_all();
        let state = scenario(json!({
            "seed": "search-switch-unthreatened",
            "p1": { "field": ["core-008", "core-008", "core-008"], "hand": ["core-003", "core-004", "core-011"], "mana": 5 },
            "p2": { "field": ["core-008"] },
        }))
        .state()
        .clone();
        let candidates = candidate_actions(&state, AI, Prices::NONE);
        let width = AI_BUDGET.branching;
        assert!(
            candidates
                .iter()
                .any(|action| matches!(action, ActionBody::SwitchPosition { .. }))
        );
        assert!(!candidates.iter().any(|action| stands_down(&state, action)));
        let expanded = expansion(&state, AI, width, Prices::NONE);
        assert_eq!(expanded.len(), width + 1, "{expanded:?}");
    }

    #[test]
    fn r1759000_a_switch_back_to_attack_is_cut_with_the_rest() {
        jackioh_cards::register_all();
        let defending = json!({ "def": "core-008", "position": "DEF" });
        let state = scenario(json!({
            "seed": "search-switch-back-cut",
            "p1": { "field": [defending, defending, defending], "hand": ["core-003", "core-004", "core-011", "core-015"], "mana": 5 },
            "p2": { "field": ["core-030"] },
        }))
        .state()
        .clone();
        let candidates = candidate_actions(&state, AI, Prices::NONE);
        let width = AI_BUDGET.branching;
        let switches = |actions: &[ActionBody]| {
            actions
                .iter()
                .filter(|action| matches!(action, ActionBody::SwitchPosition { .. }))
                .count()
        };
        assert_eq!(switches(&candidates), 3);
        assert!(!candidates.iter().any(|action| stands_down(&state, action)));
        assert!(
            candidates
                .iter()
                .position(|action| matches!(action, ActionBody::SwitchPosition { .. }))
                .is_some_and(|first| first > width)
        );
        let expanded = expansion(&state, AI, width, Prices::NONE);
        assert_eq!(switches(&expanded), 0, "{expanded:?}");
        assert_eq!(expanded.len(), width + 1);
    }

    /// R2021000: whether switching p1's Vanilla (4/4, Attack) to Defense is a stand-down facing
    /// `archivist` (a 4/5) once `change` has changed the board.
    fn stands_down_facing(archivist: Value, change: impl FnOnce(&mut GameState, &str, &str)) -> bool {
        jackioh_cards::register_all();
        let mut state = scenario(json!({
            "seed": "search-stand-down-ready",
            "p1": { "field": ["core-008"] },
            "p2": { "field": [archivist] },
        }))
        .state()
        .clone();
        let vanilla = active_units_of(&state, AI)[0].id.clone();
        let enemy = active_units_of(&state, HUMAN)[0].id.clone();
        change(&mut state, &vanilla, &enemy);
        stands_down(&state, &ActionBody::SwitchPosition { instance_id: vanilla })
    }

    fn live<'a>(state: &'a mut GameState, id: &str) -> &'a mut CardInstance {
        find_instance_mut(state, id).expect("the unit is on the field")
    }

    #[test]
    fn r2021000_a_ready_enemy_that_beats_the_unit_stands_it_down() {
        assert!(stands_down_facing(json!("core-030"), |_, _, _| {}));
    }

    #[test]
    fn r2021000_an_enemy_in_defense_position_does_not_stand_it_down() {
        let defending = json!({ "def": "core-030", "position": "DEF" });
        assert!(!stands_down_facing(defending, |_, _, _| {}));
    }

    /// R2021000, R49: with Deft it switches to Attack and still attacks that turn.
    #[test]
    fn r2021000_an_enemy_with_deft_in_defense_position_stands_it_down() {
        let defending = json!({ "def": "core-030", "position": "DEF" });
        assert!(stands_down_facing(defending, |state, _, enemy| {
            live(state, enemy).granted_keywords.push(Keyword::Deft);
        }));
    }

    /// R2021000, R1174000: a Frozen unit of the player not on turn stays Frozen through its next turn.
    #[test]
    fn r2021000_an_enemy_frozen_through_its_next_turn_does_not_stand_it_down() {
        assert!(!stands_down_facing(json!("core-030"), |state, _, enemy| {
            let turn = state.turn;
            live(state, enemy).frozen = Some(turn);
        }));
    }

    #[test]
    fn r2021000_an_enemy_that_cannot_attack_does_not_stand_it_down() {
        assert!(!stands_down_facing(json!("core-030"), |state, _, enemy| {
            live(state, enemy).granted_keywords.push(Keyword::CantAttack);
        }));
    }

    /// R2021000, R1839000: a Dormant enemy neither attacks nor is attacked.
    #[test]
    fn r2021000_a_dormant_enemy_does_not_stand_it_down() {
        assert!(!stands_down_facing(json!("core-030"), |state, _, enemy| {
            live(state, enemy).slumber = Some(Slumber { turns: Some(2) });
        }));
    }

    /// R2021000, R783002: a Flying unit in Attack is attacked only by Flying or Ranged units.
    #[test]
    fn r2021000_a_flying_unit_is_stood_down_only_against_a_flying_or_ranged_enemy() {
        let fly =
            |state: &mut GameState, unit: &str| live(state, unit).granted_keywords.push(Keyword::Flying);
        assert!(!stands_down_facing(json!("core-030"), |state, unit, _| fly(
            state, unit
        )));
        for reach in [Keyword::Flying, Keyword::Ranged] {
            assert!(
                stands_down_facing(json!("core-030"), |state, unit, enemy| {
                    fly(state, unit);
                    live(state, enemy).granted_keywords.push(reach.clone());
                }),
                "{reach:?}"
            );
        }
    }

    #[test]
    fn b14_a_seat_answering_its_own_prompt_gets_exactly_the_prompts_answers_and_no_end_turn() {
        jackioh_cards::register_all();
        let mut s = scenario(json!({
            "seed": "search-prompt",
            "p1": { "hand": ["core-072"], "graveyard": ["core-044", "core-008", "core-005"], "library": ["core-011"] },
            "p2": { "hand": ["core-005"] },
        }));
        s.play("core-072", json!({}));
        let state = s.state().clone();
        assert_eq!(state.pending.as_ref().map(|pending| pending.player_id), Some(AI));

        let candidates = candidate_actions(&state, AI, Prices::NONE);
        // R211 offers concede beside the answers; the AI never takes it (R84, R188).
        let answers: Vec<ActionBody> = legal_actions(&state, AI)
            .into_iter()
            .filter(|action| *action != ActionBody::Concede)
            .collect();
        let mut candidate_keys: Vec<String> = candidates.iter().map(action_key).collect();
        candidate_keys.sort();
        let mut answer_keys: Vec<String> = answers.iter().map(action_key).collect();
        answer_keys.sort();
        assert_eq!(candidate_keys, answer_keys);
        assert!(
            candidates
                .iter()
                .all(|action| matches!(action, ActionBody::Answer { .. }))
        );
        assert_eq!(candidates.len(), 3);
    }

    #[test]
    fn b14_during_the_mulligan_there_is_no_candidate_since_the_mulligan_is_not_searched() {
        let state = dealt_game("search-mulligan");
        assert_eq!(
            mulligan_prompt_for(&state, AI).map(|prompt| prompt.kind),
            Some(PromptKind::Mulligan)
        );
        assert!(!legal_actions(&state, AI).is_empty());
        assert_eq!(
            candidate_actions(&state, AI, Prices::NONE),
            Vec::<ActionBody>::new()
        );
    }

    #[test]
    fn b14_a_seat_facing_an_opponents_draw_offer_on_the_opponents_turn_has_no_candidate() {
        jackioh_cards::register_all();
        let s = scenario(json!({
            "seed": "search-offer",
            "active": "p2",
            "turn": 10,
            "p1": { "hand": ["core-008"] },
            "p2": { "hand": ["core-011"] },
        }));
        let offered = act(s.state(), PlayerId::P2, &ActionBody::OfferDraw);
        assert!(
            legal_actions(&offered, AI)
                .iter()
                .any(|action| matches!(action, ActionBody::AnswerDraw { .. }))
        );
        assert_eq!(
            candidate_actions(&offered, AI, Prices::NONE),
            Vec::<ActionBody>::new()
        );
    }

    #[test]
    fn b14_a_finished_game_has_no_candidate_for_either_seat() {
        jackioh_cards::register_all();
        let mut s = scenario(json!({
            "seed": "search-over",
            "p1": { "field": ["core-011"], "hand": ["core-008"] },
            "p2": { "health": 3, "hand": ["core-005"] },
        }));
        s.attack("core-011", "hero");
        assert!(s.state().result.is_some());
        assert_eq!(
            candidate_actions(s.state(), AI, Prices::NONE),
            Vec::<ActionBody>::new()
        );
        assert_eq!(
            candidate_actions(s.state(), PlayerId::P2, Prices::NONE),
            Vec::<ActionBody>::new()
        );
    }

    #[test]
    fn b14_on_the_opponents_turn_with_nothing_to_answer_there_is_no_candidate() {
        jackioh_cards::register_all();
        let state = scenario(
            json!({ "seed": "search-idle", "active": "p2", "turn": 10, "p1": { "hand": ["core-008"] } }),
        )
        .state()
        .clone();
        assert_eq!(
            candidate_actions(&state, AI, Prices::NONE),
            Vec::<ActionBody>::new()
        );
    }

    #[test]
    fn r1282_a_wide_tribute_s_plays_are_cut_to_the_tribute_sets_cap_and_stay_legal() {
        jackioh_cards::register_all();
        // Tribute 5 of 10 units: 252 sets, past the cap of 120.
        let s = scenario(json!({
            "preview": ["Meditative"],
            "p1": {
                "field": [
                    { "def": "core-011", "lane": 1 },
                    { "def": "core-011", "lane": 2 },
                    { "def": "core-011", "lane": 3 },
                    { "def": "core-011", "lane": 4 },
                    { "def": "core-011", "lane": 5 },
                ],
                "hand": ["meditative-097-4"],
                "mana": 10,
            },
            "p2": {
                "field": [
                    { "def": "core-011", "lane": 1 },
                    { "def": "core-011", "lane": 2 },
                    { "def": "core-011", "lane": 3 },
                    { "def": "core-011", "lane": 4 },
                    { "def": "core-011", "lane": 5 },
                ],
            }
        }));
        let state = s.state();
        let legal = legal_actions(state, AI);
        let candidates = candidate_actions(state, AI, Prices::NONE);

        let church_id = &state.players.p1.hand[0].id;
        let mut candidate_tribute_sets = std::collections::BTreeSet::new();
        for action in &candidates {
            if let ActionBody::Play {
                instance_id,
                tributes: Some(t),
                ..
            } = action
                && instance_id == church_id
            {
                let mut sorted = t.clone();
                sorted.sort();
                candidate_tribute_sets.insert(sorted);
            }
        }

        assert_eq!(candidate_tribute_sets.len(), 120);

        let legal_keys: IndexSet<String> = legal.iter().map(action_key).collect();
        for action in &candidates {
            assert!(legal_keys.contains(&action_key(action)), "{}", action_key(action));
        }
    }

    /// R1282: A shipped tribute card keeps every tribute set
    #[test]
    fn r1282_a_shipped_tribute_keeps_every_set() {
        jackioh_cards::register_all();
        let s = scenario(json!({
            "p1": {
                "field": [
                    { "def": "core-011", "lane": 1 },
                    { "def": "core-011", "lane": 2 },
                    { "def": "core-011", "lane": 3 },
                ],
                "hand": ["classic-080"],
                "mana": 10,
            },
            "p2": {}
        }));
        let state = s.state();
        let legal = legal_actions(state, AI);
        let candidates = candidate_actions(state, AI, Prices::NONE);

        let boom_id = &state.players.p1.hand[0].id;
        let mut legal_tribute_sets = std::collections::BTreeSet::new();
        for action in &legal {
            if let ActionBody::Play {
                instance_id,
                tributes: Some(t),
                ..
            } = action
                && instance_id == boom_id
            {
                let mut sorted = t.clone();
                sorted.sort();
                legal_tribute_sets.insert(sorted);
            }
        }

        let mut candidate_tribute_sets = std::collections::BTreeSet::new();
        for action in &candidates {
            if let ActionBody::Play {
                instance_id,
                tributes: Some(t),
                ..
            } = action
                && instance_id == boom_id
            {
                let mut sorted = t.clone();
                sorted.sort();
                candidate_tribute_sets.insert(sorted);
            }
        }

        assert_eq!(candidate_tribute_sets, legal_tribute_sets);
        assert!(!candidate_tribute_sets.is_empty());
    }
}

/// R2976000: while the opponent's board threatens lethal, the cut keeps the switches to Defense
/// that lower that threat, stand-downs or not.
mod wall_switches_2976 {
    use super::*;

    const BIG: &str = "core-025";
    const VANILLA: &str = "core-008";
    const FIVE_CHEAP: [&str; 5] = ["core-003", "core-008", "core-011", "core-015", "core-008"];

    /// p1 at `health`: the 7/7 in Attack, five cheap Units in hand, against three 4/4s.
    fn facing_three_4_4s(health: i32) -> GameState {
        jackioh_cards::register_all();
        scenario(json!({
            "seed": "search-wall-switch",
            "p1": { "health": health, "field": [BIG], "hand": FIVE_CHEAP, "mana": 5 },
            "p2": { "field": [VANILLA, VANILLA, VANILLA] },
        }))
        .state()
        .clone()
    }

    fn switch_of(state: &GameState, def_id: &str, position: Position) -> ActionBody {
        let unit = active_units_of(state, AI)
            .into_iter()
            .find(|unit| unit.def_id == def_id && unit_view(state, unit).position == position)
            .expect("the unit stands");
        ActionBody::SwitchPosition {
            instance_id: unit.id.clone(),
        }
    }

    /// R2976000: at 7 life against three 4/4s (12 damage) the 7/7's switch would wall every attacker yet
    /// is no stand-down: it is kept once, before endTurn.
    #[test]
    fn r2976000_the_switch_that_stops_lethal_is_kept_past_the_cut_at_every_level() {
        let state = facing_three_4_4s(7);
        let wall = switch_of(&state, BIG, Position::Atk);
        assert_eq!(face_threat(&state, HUMAN), 12);
        assert_eq!(effective_life(&state, AI), 7);
        assert!(!stands_down(&state, &wall));

        let root_width = AI_BUDGET.root_branching;
        let width = AI_BUDGET.branching;
        let root_candidates = root_candidate_actions(&state, AI, Prices::NONE);
        let candidates = candidate_actions(&state, AI, Prices::NONE);
        assert!(
            root_candidates
                .iter()
                .position(|action| *action == wall)
                .is_some_and(|at| at >= root_width),
            "{root_candidates:?}"
        );
        assert!(
            candidates
                .iter()
                .position(|action| *action == wall)
                .is_some_and(|at| at >= width),
            "{candidates:?}"
        );

        for (expanded, at) in [
            (root_expansion(&state, AI, root_width, Prices::NONE), root_width),
            (expansion(&state, AI, width, Prices::NONE), width),
        ] {
            let walls = expanded.iter().filter(|action| **action == wall).count();
            assert_eq!(walls, 1, "{expanded:?}");
            assert_eq!(expanded.len(), at + 2, "{expanded:?}");
            assert_eq!(expanded.last(), Some(&ActionBody::EndTurn), "{expanded:?}");
        }

        let root = root_expansion(&state, AI, root_width, Prices::NONE);
        assert_eq!(root[..root_width], root_candidates[..root_width]);
        assert_eq!(root[root_width], wall);
    }

    #[test]
    fn r2976000_off_lethal_the_cut_drops_the_switch_as_before() {
        let state = facing_three_4_4s(13);
        assert!(face_threat(&state, HUMAN) < effective_life(&state, AI));
        let root_width = AI_BUDGET.root_branching;
        let root_candidates = root_candidate_actions(&state, AI, Prices::NONE);
        assert!(wall_switches(&state, AI, &root_candidates).is_empty());

        let wall = switch_of(&state, BIG, Position::Atk);
        let root = root_expansion(&state, AI, root_width, Prices::NONE);
        assert!(!root.contains(&wall), "{root:?}");
        assert_eq!(root.len(), root_width + 1, "{root:?}");
    }

    fn loss_of_one(seat: PlayerId) -> Prices {
        Prices {
            pool_loss: Some((seat, 1)),
            ..Prices::default()
        }
    }

    /// R4188000: at 13 life a pool's coming loss of 1 in the other duel makes the 12 lethal, so the
    /// switch is kept; a loss for the other seat walls nothing.
    #[test]
    fn r4188000_the_wall_switches_read_the_life_less_the_pools_coming_loss() {
        let state = facing_three_4_4s(13);
        let root_width = AI_BUDGET.root_branching;
        let root_candidates = root_candidate_actions(&state, AI, Prices::NONE);
        let wall = switch_of(&state, BIG, Position::Atk);
        assert!(wall_switches(&state, AI, &root_candidates).is_empty());
        assert_eq!(
            wall_switches_priced(&state, AI, &root_candidates, &loss_of_one(AI)),
            vec![wall.clone()]
        );
        assert!(wall_switches_priced(&state, AI, &root_candidates, &loss_of_one(HUMAN)).is_empty());

        let root = root_expansion(&state, AI, root_width, &loss_of_one(AI));
        assert_eq!(root[root_width], wall, "{root:?}");
    }

    #[test]
    fn r2976000_only_switches_that_lower_the_threat_count_the_least_threat_left_first() {
        jackioh_cards::register_all();
        let state = scenario(json!({
            "seed": "search-wall-switch-ranked",
            "p1": { "health": 7, "field": [VANILLA, BIG, { "def": VANILLA, "position": "DEF" }] },
            "p2": { "field": [BIG, BIG, BIG, BIG] },
        }))
        .state()
        .clone();
        assert_eq!(face_threat(&state, HUMAN), 21);
        let candidates = candidate_actions(&state, AI, Prices::NONE);
        assert!(candidates.contains(&switch_of(&state, VANILLA, Position::Def)));
        assert_eq!(
            wall_switches(&state, AI, &candidates),
            vec![
                switch_of(&state, BIG, Position::Atk),
                switch_of(&state, VANILLA, Position::Atk),
            ]
        );
    }

    #[test]
    fn r2976000_at_most_the_position_switches_constant_are_kept_in_candidate_order() {
        jackioh_cards::register_all();
        let state = scenario(json!({
            "seed": "search-wall-switch-capped",
            "p1": { "health": 7, "field": [BIG, BIG, BIG] },
            "p2": { "field": [VANILLA, VANILLA, VANILLA] },
        }))
        .state()
        .clone();
        let candidates = candidate_actions(&state, AI, Prices::NONE);
        let switches: Vec<ActionBody> = candidates
            .iter()
            .filter(|action| matches!(action, ActionBody::SwitchPosition { .. }))
            .cloned()
            .collect();
        let walls = wall_switches(&state, AI, &candidates);
        assert_eq!(walls, switches);
        assert_eq!(walls.len(), 3);
        let kept = AI_SEARCH.position_switches as usize;
        assert!(0 < kept && kept < walls.len());
        assert!(!walls.iter().any(|wall| stands_down(&state, wall)));

        let expanded = expansion(&state, AI, 1, Prices::NONE);
        assert_eq!(expanded.len(), 1 + kept + 1, "{expanded:?}");
        assert_eq!(expanded[..1], candidates[..1]);
        assert_eq!(expanded[1..1 + kept], walls[..kept]);
        assert_eq!(expanded.last(), Some(&ActionBody::EndTurn));
    }

    /// R3937000: at 6 life against two 3/4s and a 4/4 the 4 kills the Defense guard and both 3s go face
    /// for 6, lethal, where smallest first counts 4: the other Vanilla's switch is offered as a wall.
    #[test]
    fn r3937000_a_lone_breaker_makes_the_threat_lethal_so_the_second_guard_is_offered() {
        jackioh_cards::register_all();
        let three = json!({ "def": VANILLA, "statsOverride": { "attack": 3, "health": 4 } });
        let state = scenario(json!({
            "seed": "search-wall-switch-breaker",
            "p1": { "health": 6, "field": [{ "def": VANILLA, "position": "DEF", "damage": 1 }, VANILLA] },
            "p2": { "field": [three.clone(), three, VANILLA] },
        }))
        .state()
        .clone();
        assert_eq!(face_threat(&state, HUMAN), 6);
        assert_eq!(face_threat_with(&state, HUMAN, &GREEDY_EVAL), 4);
        assert_eq!(effective_life(&state, AI), 6);
        assert_eq!(
            wall_switches(&state, AI, &candidate_actions(&state, AI, Prices::NONE)),
            vec![switch_of(&state, VANILLA, Position::Atk)]
        );
    }
}

mod lanes_that_play_differently {
    use super::*;

    const LIBRARY: &[&str] = &["core-008", "core-011", "core-008", "core-011"];

    #[test]
    fn lane_eater_is_tried_opposite_the_enemy_taunt_and_decide_plays_it_there() {
        jackioh_cards::register_all();
        let state = scenario(json!({
            "seed": "search-lane-eater",
            "p1": {
                "hand": ["classic-071"],
                "field": [{ "def": "core-011", "lane": 2 }, { "def": "core-011", "lane": 4 }],
                "library": LIBRARY,
            },
            "p2": { "field": [{ "def": "core-019", "lane": 3 }], "library": LIBRARY },
        }))
        .state()
        .clone();
        assert!(offered_lanes(&state, "classic-071").contains(&3));

        let eater = hand_id(&state, "classic-071");
        let decision =
            decide(&state, AI, &mut ai_options("search-lane-eater", AI_BUDGET)).expect("a decision");
        assert!(
            matches!(
                &decision.action,
                ActionBody::Play { instance_id, zone: Some(zone), .. }
                    if *instance_id == eater && zone.lane == 3
            ),
            "{}",
            action_key(&decision.action)
        );
    }

    #[test]
    fn golly_bob_howdy_is_tried_between_its_own_units_and_the_turn_sheeps_neither() {
        jackioh_cards::register_all();
        let state = scenario(json!({
            "seed": "search-golly",
            "p1": {
                "hand": ["meditative-023"],
                "field": [{ "def": "core-008", "lane": 1 }, { "def": "core-008", "lane": 5 }],
                "library": LIBRARY,
            },
            "p2": { "library": LIBRARY },
        }))
        .state()
        .clone();
        assert!(offered_lanes(&state, "meditative-023").contains(&3));

        let turn = play_ai_turn(&state, AI, &mut ai_options("search-golly", AI_BUDGET));
        assert_eq!(
            active_units_of(&turn.state, AI)
                .iter()
                .filter(|unit| unit.def_id == "core-008")
                .count(),
            2
        );
    }

    #[test]
    fn mushroom_power_is_tried_in_the_lane_between_the_two_units_it_buffs() {
        jackioh_cards::register_all();
        let state = scenario(json!({
            "seed": "search-mushroom",
            "p1": {
                "hand": ["classicplus-020"],
                "field": [{ "def": "core-008", "lane": 2 }, { "def": "core-008", "lane": 4 }],
                "library": LIBRARY,
            },
            "p2": { "library": LIBRARY },
        }))
        .state()
        .clone();
        assert!(offered_lanes(&state, "classicplus-020").contains(&3));
    }

    fn lane_eater_board() -> GameState {
        jackioh_cards::register_all();
        scenario(json!({
            "seed": "search-lane-eater-4",
            "p1": { "hand": ["classic-071"], "mana": 3, "library": LIBRARY },
            "p2": { "field": [{ "def": "core-019", "lane": 4 }], "library": LIBRARY },
        }))
        .state()
        .clone()
    }

    /// #1635: Lane Eater against that Taunt: capped candidates stop short of lane 4 (R2203001).
    #[test]
    fn lane_eater_is_tried_opposite_a_taunt_past_the_first_two_placements_and_decide_plays_it_there() {
        let state = lane_eater_board();
        let placements = vec![1, 3, 4, 5];
        let cap = AI_SEARCH.zone_variants as usize;
        assert_eq!(
            offered_lanes(&state, "classic-071"),
            placements[..cap.min(placements.len())]
        );
        assert_eq!(root_offered_lanes(&state, "classic-071"), placements);

        let eater = hand_id(&state, "classic-071");
        let decision =
            decide(&state, AI, &mut ai_options("search-lane-eater-4", AI_BUDGET)).expect("a decision");
        assert!(
            matches!(
                &decision.action,
                ActionBody::Play { instance_id, zone: Some(zone), .. }
                    if *instance_id == eater && zone.lane == 4
            ),
            "{}",
            action_key(&decision.action)
        );
    }

    #[test]
    fn replay_line_replays_a_first_action_only_the_root_offers() {
        let state = lane_eater_board();
        let play = root_candidate_actions(&state, AI, Prices::NONE)
            .into_iter()
            .find(|action| lane_of(action) == Some(4))
            .expect("the root offers lane 4");
        let counter = budget_counter();
        let played = replay_line(&state, AI, &[play], &counter, None, Prices::NONE, ReplayFill::OFF)
            .map(|replay| replay.score)
            .expect("in budget");
        let passed = replay_line(&state, AI, &[], &counter, None, Prices::NONE, ReplayFill::OFF)
            .map(|replay| replay.score)
            .expect("in budget");
        assert!(played > passed, "{played} > {passed}");
    }

    #[test]
    fn mushroom_power_is_tried_between_its_units_in_lanes_3_and_5_at_the_root() {
        jackioh_cards::register_all();
        let state = scenario(json!({
            "seed": "search-mushroom-4",
            "p1": {
                "hand": ["classicplus-020"],
                "field": [{ "def": "core-008", "lane": 3 }, { "def": "core-008", "lane": 5 }],
                "library": LIBRARY,
            },
            "p2": { "library": LIBRARY },
        }))
        .state()
        .clone();
        assert!(!offered_lanes(&state, "classicplus-020").contains(&4));
        assert_eq!(root_offered_lanes(&state, "classicplus-020"), vec![1, 2, 4]);
    }

    const VANILLA: &str = "core-008";

    /// An AI Vanilla in lane 1 and one in hand, the enemy's Radiant Nurse Cleaver (6/12 Cleave) opposite
    /// lane 1: only lane 2 is beside the unit, where the Cleave kills both.
    fn cleaver_board() -> GameState {
        jackioh_cards::register_all();
        scenario(json!({
            "seed": "search-cleaver-lanes",
            "p1": { "hand": [VANILLA], "field": [{ "def": VANILLA, "lane": 1 }], "library": LIBRARY },
            "p2": { "field": [{ "def": "classic-073", "radiant": true, "lane": 1 }], "library": LIBRARY },
        }))
        .state()
        .clone()
    }

    /// #1797: two orders are one position for the lethal solver (`search_signature`) and the beam
    /// (`unit_lanes`); another lane is the solver's same position, the beam's another.
    #[test]
    fn two_orders_of_two_plays_into_the_same_lanes_are_one_position_and_another_lane_is_another() {
        jackioh_cards::register_all();
        let state = scenario(json!({
            "seed": "search-two-orders",
            "p1": { "hand": [VANILLA, VANILLA], "library": LIBRARY },
            "p2": { "library": LIBRARY },
        }))
        .state()
        .clone();
        let first = state.players[AI].hand[0].id.clone();
        let second = state.players[AI].hand[1].id.clone();
        let play = |id: &str, lane: i32| {
            body(json!({ "type": "play", "instanceId": id, "zone": { "row": "units", "lane": lane } }))
        };
        let (a1, b2, b3) = (play(&first, 1), play(&second, 2), play(&second, 3));

        let one = act(&act(&state, AI, &a1), AI, &b2);
        let other = act(&act(&state, AI, &b2), AI, &a1);
        let apart = act(&act(&state, AI, &a1), AI, &b3);
        assert_eq!(search_signature(&one, AI), search_signature(&other, AI));
        assert_eq!(unit_lanes(&one), unit_lanes(&other));
        assert_eq!(search_signature(&one, AI), search_signature(&apart, AI));
        assert_ne!(unit_lanes(&one), unit_lanes(&apart));
    }

    /// #1797: beside an enemy Cleaver.
    #[test]
    fn the_beam_plays_a_vanilla_away_from_its_neighbour_and_opens_with_at_most_zone_variants_of_its_lanes() {
        let state = cleaver_board();
        let placements = vec![2, 3, 5];
        assert_eq!(root_offered_lanes(&state, VANILLA), placements);

        let lines = beam_search(&state, AI, &budget_counter(), AI_BUDGET, Prices::NONE);
        let keys = lines
            .iter()
            .map(|line| line.actions.iter().map(action_key).collect::<Vec<_>>().join(" "))
            .collect::<Vec<_>>()
            .join(" | ");
        assert!(
            lines.iter().any(|line| lanes_of(&state, VANILLA, &line.actions)
                .iter()
                .any(|lane| *lane >= 3)),
            "{keys}"
        );
        let opening: Vec<i32> = lines
            .iter()
            .flat_map(|line| lanes_of(&state, VANILLA, line.actions.get(..1).unwrap_or_default()))
            .collect();
        for lane in &placements[AI_SEARCH.zone_variants as usize..] {
            assert!(!opening.contains(lane), "lane {lane}: {keys}");
        }
    }

    /// #1797: a tie goes to the line the beam keeps (R2203001); the same one depth deep.
    #[test]
    fn a_lane_variant_is_closed_only_beside_a_line_the_beam_keeps_and_ranks_below_it() {
        jackioh_cards::register_all();
        let state = scenario(json!({
            "seed": "search-lane-variants-kept",
            "p1": { "hand": ["core-019", VANILLA], "mana": 3, "library": LIBRARY },
            "p2": { "library": LIBRARY },
        }))
        .state()
        .clone();
        let narrow = SearchBudget {
            beam_width: 1,
            ..AI_BUDGET
        };
        for budget in [
            narrow,
            SearchBudget {
                max_depth: 1,
                ..narrow
            },
        ] {
            let lines = beam_search(
                &state,
                AI,
                &create_node_counter(budget.nodes, None),
                budget,
                Prices::NONE,
            );
            let keys = lines
                .iter()
                .map(|line| line.actions.iter().map(action_key).collect::<Vec<_>>().join(" "))
                .collect::<Vec<_>>()
                .join(" | ");
            let menace_openings: Vec<i32> = lines
                .iter()
                .flat_map(|line| lanes_of(&state, "core-019", line.actions.get(..1).unwrap_or_default()))
                .collect();
            assert_eq!(menace_openings.first(), Some(&1), "{keys}");
            assert!(menace_openings.contains(&3), "{keys}");
            assert!(
                lines
                    .iter()
                    .all(|line| lanes_of(&state, VANILLA, &line.actions).is_empty()),
                "{keys}"
            );
        }
    }

    #[test]
    fn decide_plays_a_vanilla_where_the_enemy_cleaver_cannot_splash_it_from_its_neighbour() {
        let state = cleaver_board();
        let vanilla = hand_id(&state, VANILLA);
        let neighbour = active_units_of(&state, AI)[0].id.clone();

        let turn = play_ai_turn(&state, AI, &mut ai_options("search-cleaver-lanes", AI_BUDGET));
        let lane = |id: &str| {
            find_instance(&turn.state, id)
                .and_then(|card| slot_of(&turn.state, card))
                .map(|slot| slot.lane)
        };
        assert_eq!(lane(&neighbour), Some(1), "{}", trace(&turn));
        assert!(lane(&vanilla).is_some_and(|lane| lane >= 3), "{}", trace(&turn));
    }

    const MANA_WELL: &str = "core-006";
    const TOTEM: &str = "traininggrounds-021";
    const SHEEPISH: &str = "core-041";
    const MY_PAWN: &str = "core-096";

    fn opening_lanes(state: &GameState, def_id: &str, lines: &[Line]) -> Vec<i32> {
        let mut lanes: Vec<i32> = lines
            .iter()
            .flat_map(|line| lanes_of(state, def_id, line.actions.get(..1).unwrap_or_default()))
            .collect();
        lanes.sort();
        lanes.dedup();
        lanes
    }

    fn line_keys(lines: &[Line]) -> String {
        lines
            .iter()
            .map(|line| line.actions.iter().map(action_key).collect::<Vec<_>>().join(" "))
            .collect::<Vec<_>>()
            .join(" | ")
    }

    /// An AI Vanilla in lane 2 (Defense: no added attack), another in hand.
    fn standing_vanilla_board() -> GameState {
        jackioh_cards::register_all();
        scenario(json!({
            "seed": "search-r4132000-sides",
            "p1": {
                "hand": [VANILLA],
                "field": [{ "def": VANILLA, "lane": 2, "position": "DEF" }],
                "library": LIBRARY,
            },
            "p2": { "library": LIBRARY },
        }))
        .state()
        .clone()
    }

    /// R4132000: Mana Well in three indistinguishable backrow lanes takes one beam line (at most
    /// `AI_SEARCH.zone_variants`): a vanilla line keeps its place.
    #[test]
    fn r4132000_a_field_spells_backrow_lanes_take_one_beam_line_and_leave_room_for_another_play() {
        jackioh_cards::register_all();
        let state = scenario(json!({
            "seed": "search-r4132000-backrow",
            "p1": { "hand": [MANA_WELL, VANILLA], "library": LIBRARY },
            "p2": { "library": LIBRARY },
        }))
        .state()
        .clone();
        let cap = AI_SEARCH.zone_variants as usize;
        assert!(root_offered_lanes(&state, MANA_WELL).len() > cap);

        let lines = beam_search(&state, AI, &budget_counter(), AI_BUDGET, Prices::NONE);
        let keys = line_keys(&lines);
        assert!(opening_lanes(&state, MANA_WELL, &lines).len() <= cap, "{keys}");
        assert!(!opening_lanes(&state, VANILLA, &lines).is_empty(), "{keys}");
    }

    /// R4132000: a vanilla left or right of the standing unit is one play.
    #[test]
    fn r4132000_a_unit_either_side_of_a_standing_unit_opens_at_most_zone_variants_lines_of_the_beam() {
        let state = standing_vanilla_board();
        let lanes = root_offered_lanes(&state, VANILLA);
        assert!(
            lanes.contains(&1) && lanes.iter().filter(|lane| **lane > 2).count() >= 2,
            "{lanes:?}"
        );

        let lines = beam_search(&state, AI, &budget_counter(), AI_BUDGET, Prices::NONE);
        assert!(
            opening_lanes(&state, VANILLA, &lines).len() <= AI_SEARCH.zone_variants as usize,
            "{}",
            line_keys(&lines)
        );
    }

    #[test]
    fn r4132000_a_unit_left_or_right_of_a_standing_unit_signs_alike_without_its_lanes() {
        let state = standing_vanilla_board();
        let vanilla = hand_id(&state, VANILLA);
        let into = |lane: i32| {
            act(
                &state,
                AI,
                body(
                    json!({ "type": "play", "instanceId": vanilla, "zone": { "row": "units", "lane": lane } }),
                ),
            )
        };
        let (left, right) = (into(1), into(3));
        assert_ne!(search_signature(&left, AI), search_signature(&right, AI));
        assert_ne!(unit_lanes(&left), unit_lanes(&right));
        assert_eq!(lane_free_signature(&left, AI), lane_free_signature(&right, AI));
    }

    /// R4132000: the lane-free signature still splits what a lane does not explain (different backrow
    /// cards, face-down vs face-up, a damaged unit, an aura-buffed unit) and signs alike what a lane does
    /// (one backrow card in two lanes, a unit either side of its aura).
    #[test]
    fn r4132000_the_lane_free_signature_keeps_what_a_lane_does_not_explain() {
        jackioh_cards::register_all();
        let board = |p1: Value| {
            scenario(json!({ "seed": "search-r4132000-apart", "p1": p1, "p2": { "library": LIBRARY } }))
                .state()
                .clone()
        };
        let vanilla_attack = |p1: Value| {
            let state = board(p1);
            let vanilla = active_units_of(&state, AI)
                .into_iter()
                .find(|unit| unit.def_id == VANILLA)
                .expect("the vanilla stands");
            unit_view(&state, vanilla).attack
        };
        let beside_totem = json!({ "field": [{ "def": TOTEM, "lane": 2 }, { "def": VANILLA, "lane": 3 }] });
        let away_from_totem =
            json!({ "field": [{ "def": TOTEM, "lane": 2 }, { "def": VANILLA, "lane": 5 }] });
        assert!(vanilla_attack(beside_totem.clone()) > vanilla_attack(away_from_totem.clone()));

        let apart = [
            (
                json!({ "backrow": [{ "def": SHEEPISH, "lane": 2 }] }),
                json!({ "backrow": [{ "def": MY_PAWN, "lane": 2 }] }),
            ),
            (
                json!({ "backrow": [{ "def": MANA_WELL, "lane": 2, "faceUp": false }] }),
                json!({ "backrow": [{ "def": MANA_WELL, "lane": 2, "faceUp": true }] }),
            ),
            (
                json!({ "field": [{ "def": VANILLA, "lane": 2 }] }),
                json!({ "field": [{ "def": VANILLA, "lane": 2, "damage": 2 }] }),
            ),
            (beside_totem, away_from_totem),
        ];
        for (one, other) in apart {
            assert_ne!(
                lane_free_signature(&board(one.clone()), AI),
                lane_free_signature(&board(other.clone()), AI),
                "{one} / {other}"
            );
        }

        let alike = [
            (
                json!({ "backrow": [{ "def": SHEEPISH, "lane": 2 }] }),
                json!({ "backrow": [{ "def": SHEEPISH, "lane": 3 }] }),
            ),
            (
                json!({ "backrow": [{ "def": SHEEPISH, "lane": 2 }, { "def": MY_PAWN, "lane": 4 }] }),
                json!({ "backrow": [{ "def": SHEEPISH, "lane": 4 }, { "def": MY_PAWN, "lane": 2 }] }),
            ),
            (
                json!({ "field": [{ "def": TOTEM, "lane": 2 }, { "def": VANILLA, "lane": 1 }] }),
                json!({ "field": [{ "def": TOTEM, "lane": 2 }, { "def": VANILLA, "lane": 3 }] }),
            ),
        ];
        for (one, other) in alike {
            let (one_state, other_state) = (board(one.clone()), board(other.clone()));
            assert_ne!(
                search_signature(&one_state, AI),
                search_signature(&other_state, AI),
                "{one} / {other}"
            );
            assert_eq!(
                lane_free_signature(&one_state, AI),
                lane_free_signature(&other_state, AI),
                "{one} / {other}"
            );
        }
    }
}

mod decides_determinism_and_budget_b15 {
    use super::*;

    fn same_inputs_same_decision(budget: SearchBudget) {
        let state = mid_game();
        let before = hash_state(&state);
        let first = decide(&state, AI, &mut ai_options("search-b15", budget));
        let second = decide(&state, AI, &mut ai_options("search-b15", budget));

        assert!(first.is_some());
        assert_eq!(second, first);
        let decision = first.expect("a decision");
        assert!(decision.stats.nodes <= budget.nodes);
        assert!(decision.stats.nodes > 0);
        assert!(is_legal(&state, AI, &decision.action));
        assert!(!decision.line.is_empty());
        assert_eq!(action_key(&decision.line[0]), action_key(&decision.action));
        assert_eq!(hash_state(&state), before);
    }

    #[test]
    fn b15_at_ai_gate_budget_the_same_state_seat_rng_seed_and_budget_give_a_deep_equal_legal_in_budget_decision()
     {
        same_inputs_same_decision(AI_GATE_BUDGET);
    }

    #[test]
    fn b15_at_ai_budget_the_same_state_seat_rng_seed_and_budget_give_a_deep_equal_legal_in_budget_decision() {
        same_inputs_same_decision(AI_BUDGET);
    }

    /// SURFACE §9: `AiOptions.budget` defaults to AI_BUDGET.
    #[test]
    fn b15_omitting_the_budget_is_ai_budget() {
        let state = mid_game();
        let implicit = decide(
            &state,
            AI,
            &mut AiOptions {
                rng: create_rng("search-default", 0),
                budget: AI_BUDGET,
                should_stop: None,
                wrap_up: None,
            },
        );
        let explicit = decide(&state, AI, &mut ai_options("search-default", AI_BUDGET));
        assert_eq!(implicit, explicit);
    }

    #[test]
    fn b15_a_clock_that_says_stop_at_the_first_poll_still_gives_a_legal_action_stopped_by_the_clock_with_no_node_spent()
     {
        let state = mid_game();
        let polls = Cell::new(0);
        let stop = || {
            polls.set(polls.get() + 1);
            true
        };
        let decision = decide(
            &state,
            AI,
            &mut AiOptions {
                rng: create_rng("search-clock", 0),
                budget: AI_GATE_BUDGET,
                should_stop: Some(&stop),
                wrap_up: None,
            },
        );
        assert!(decision.is_some());
        assert!(polls.get() > 0);
        let decision = decision.expect("a decision");
        assert_eq!(js(decision.stats.stopped_by), json!("clock"));
        assert_eq!(decision.stats.nodes, 0);
        assert!(is_legal(&state, AI, &decision.action));
    }

    #[test]
    fn b15_a_clock_that_stops_after_n_polls_caps_the_nodes_at_n() {
        let state = mid_game();
        let limit = 25;
        let polls = Cell::new(0);
        let stop = || {
            polls.set(polls.get() + 1);
            polls.get() > limit
        };
        let decision = decide(
            &state,
            AI,
            &mut AiOptions {
                rng: create_rng("search-clock-n", 0),
                budget: AI_BUDGET,
                should_stop: Some(&stop),
                wrap_up: None,
            },
        )
        .expect("a decision");
        assert_eq!(js(decision.stats.stopped_by), json!("clock"));
        assert!(decision.stats.nodes <= limit);
        assert!(is_legal(&state, AI, &decision.action));
    }

    #[test]
    fn b15_a_budget_of_zero_nodes_falls_back_to_end_turn_stopped_by_the_budget() {
        let state = mid_game();
        let empty = SearchBudget {
            nodes: 0,
            lethal_nodes: 0,
            ..AI_GATE_BUDGET
        };
        let decision = decide(&state, AI, &mut ai_options("search-empty", empty)).expect("a decision");
        assert_eq!(decision.reason, DecisionReason::Fallback);
        assert_eq!(decision.action, ActionBody::EndTurn);
        assert_eq!(decision.stats.nodes, 0);
        assert_eq!(js(decision.stats.stopped_by), json!("budget"));
    }

    #[test]
    fn b15_the_smallest_search_one_world_a_beam_of_one_one_step_deep_still_gives_a_legal_in_budget_decision()
    {
        let state = mid_game();
        let tiny = SearchBudget {
            nodes: 12,
            lethal_nodes: 2,
            determinizations: 1,
            beam_width: 1,
            root_branching: 1,
            branching: 1,
            max_depth: 1,
            finalists: 1,
        };
        let decision = decide(&state, AI, &mut ai_options("search-tiny", tiny));
        assert!(decision.is_some());
        let decision = decision.expect("a decision");
        assert!(decision.stats.nodes <= tiny.nodes);
        assert!(is_legal(&state, AI, &decision.action));
    }

    #[test]
    fn b15_with_no_lethal_budget_the_solver_finds_nothing_yet_a_lethal_board_still_gets_a_legal_decision() {
        jackioh_cards::register_all();
        let state = scenario(json!({
            "seed": "search-no-lethal",
            "p1": { "field": ["core-011", "core-008"] },
            "p2": { "health": 6 },
        }))
        .state()
        .clone();
        let budget = SearchBudget {
            lethal_nodes: 0,
            ..AI_GATE_BUDGET
        };
        let decision = decide(&state, AI, &mut ai_options("search-no-lethal", budget)).expect("a decision");
        assert_ne!(decision.reason, DecisionReason::Lethal);
        assert!(decision.stats.nodes <= budget.nodes);
        assert!(is_legal(&state, AI, &decision.action));
    }

    #[test]
    fn b15_decide_never_throws_on_a_state_whose_hidden_cards_it_cannot_know_across_many_rng_seeds() {
        let state = mid_game();
        for k in 0..6 {
            let decision = decide(
                &state,
                AI,
                &mut ai_options(&format!("search-many:{k}"), AI_GATE_BUDGET),
            );
            assert!(decision.is_some(), "seed {k}");
            let decision = decision.expect("a decision");
            assert!(is_legal(&state, AI, &decision.action), "seed {k}");
            assert!(decision.stats.nodes <= AI_GATE_BUDGET.nodes, "seed {k}");
        }
    }

    #[test]
    fn b15_the_node_counter_grants_exactly_its_limit_then_reports_the_budget() {
        let counter = create_node_counter(3, None);
        assert_eq!(
            [counter.take(), counter.take(), counter.take()],
            [true, true, true]
        );
        assert!(!counter.take());
        assert_eq!(counter.used(), 3);
        assert_eq!(counter.limit(), 3);
        assert_eq!(js(counter.stopped_by()), json!("budget"));

        let none = create_node_counter(0, None);
        assert!(!none.take());
        assert_eq!(none.used(), 0);
    }

    #[test]
    fn b15_the_node_counter_polls_the_clock_before_each_node_and_reports_it() {
        let polls = Cell::new(0);
        let stop = || {
            polls.set(polls.get() + 1);
            polls.get() > 2
        };
        let counter = create_node_counter(10, Some(&stop));
        assert!(counter.take());
        assert!(counter.take());
        assert!(!counter.take());
        assert_eq!(counter.used(), 2);
        assert_eq!(js(counter.stopped_by()), json!("clock"));
    }
}

/// R3498000: a host's wrap-up stops the beam alone, so a decision its clock cuts short still scores its
/// finalists after the reply on every sampled world; a hard stop at the same poll scores neither.
mod r3498000_wrap_up {
    use super::*;

    fn budget() -> SearchBudget {
        SearchBudget {
            lethal_nodes: 0,
            ..AI_BUDGET
        }
    }

    fn base() -> Decision {
        decide(&mid_game(), AI, &mut ai_options("r3498000", budget())).expect("a decision")
    }

    /// The decision under a fake clock counting the hard stop's polls.
    fn clocked(wrap_at: Option<usize>, stop_at: usize) -> Decision {
        let polls = Cell::new(0usize);
        let should_stop = || {
            polls.set(polls.get() + 1);
            polls.get() > stop_at
        };
        let wrap_up = || wrap_at.is_some_and(|at| polls.get() >= at);
        let mut options = AiOptions {
            rng: create_rng("r3498000", 0),
            budget: budget(),
            should_stop: Some(&should_stop),
            wrap_up: wrap_at.map(|_| &wrap_up as &dyn Fn() -> bool),
        };
        decide(&mid_game(), AI, &mut options).expect("a decision")
    }

    fn halfway() -> usize {
        let nodes = base().stats.nodes;
        assert!(
            nodes / 2 > AI_BUDGET.root_branching + 1,
            "PREMISE: the search spends more than its root ({nodes})"
        );
        nodes / 2
    }

    #[test]
    fn r3498000_a_wrap_up_at_poll_n_scores_the_reply_on_every_world_where_a_hard_stop_at_n_scores_neither() {
        let state = mid_game();
        let worlds = budget().determinizations;
        let plain = base();
        assert_eq!(plain.reason, DecisionReason::Search);
        assert!(plain.stats.replied > 0, "{:?}", plain.stats);
        assert_eq!(plain.stats.worlds_scored, worlds);
        assert!(!plain.fell_short());
        let n = halfway();

        let stopped = clocked(None, n);
        assert_eq!(stopped.reason, DecisionReason::Search);
        assert_eq!(js(stopped.stats.stopped_by), json!("clock"));
        assert_eq!(stopped.stats.nodes, n);
        assert_eq!(stopped.stats.replied, 0, "{:?}", stopped.stats);
        assert_eq!(stopped.stats.worlds_scored, 1);
        assert!(stopped.fell_short());
        assert!(is_legal(&state, AI, &stopped.action));

        let wrapped = clocked(Some(n), n + AI_BUDGET.nodes);
        assert_eq!(wrapped.reason, DecisionReason::Search);
        assert_eq!(js(wrapped.stats.stopped_by), json!("clock"));
        assert!(wrapped.stats.nodes > n, "{:?}", wrapped.stats);
        assert!(wrapped.stats.nodes <= budget().nodes);
        assert!(wrapped.stats.replied > 0, "{:?}", wrapped.stats);
        assert_eq!(wrapped.stats.worlds_scored, worlds);
        assert!(!wrapped.fell_short());
        assert!(is_legal(&state, AI, &wrapped.action));
    }

    #[test]
    fn r3498000_the_hard_stop_still_ends_the_reply_after_a_wrap_up() {
        let n = halfway();
        let decision = clocked(Some(n), n);
        assert_eq!(js(decision.stats.stopped_by), json!("clock"));
        assert!(decision.stats.nodes <= n, "{:?}", decision.stats);
        assert_eq!(decision.stats.replied, 0, "{:?}", decision.stats);
        assert_eq!(decision.stats.worlds_scored, 1);
        assert!(decision.fell_short());
        assert!(is_legal(&mid_game(), AI, &decision.action));
    }

    #[test]
    fn r3498000_a_wrap_up_that_never_fires_decides_as_no_clock_does() {
        let never = || false;
        let decision = decide(
            &mid_game(),
            AI,
            &mut AiOptions {
                rng: create_rng("r3498000", 0),
                budget: budget(),
                should_stop: Some(&never),
                wrap_up: Some(&never),
            },
        );
        assert_eq!(decision, Some(base()));
    }

    #[test]
    fn r3498000_a_wrap_up_at_the_first_poll_still_plays_a_searched_move() {
        let state = mid_game();
        let polls = Cell::new(0usize);
        let at_once = || {
            polls.set(polls.get() + 1);
            true
        };
        let decision = decide(
            &state,
            AI,
            &mut AiOptions {
                rng: create_rng("r3498000", 0),
                budget: budget(),
                should_stop: None,
                wrap_up: Some(&at_once),
            },
        )
        .expect("a decision");
        assert!(polls.get() > 0);
        assert_eq!(decision.reason, DecisionReason::Search);
        assert_eq!(js(decision.stats.stopped_by), json!("clock"));
        assert!(decision.stats.lines > 0, "{:?}", decision.stats);
        assert_eq!(decision.stats.worlds_scored, budget().determinizations);
        assert!(!decision.fell_short());
        assert!(is_legal(&state, AI, &decision.action));
    }

    #[test]
    fn r3498000_a_wrap_up_counter_refuses_past_its_floor_until_it_closes_and_leaves_its_parent_running() {
        let root = create_node_counter(100, None);
        let fired = || true;
        let beam = create_wrap_up_counter(&root, 50, Some(&fired));
        assert_eq!(
            [beam.take(), beam.take(), beam.take(), beam.take(), beam.take()],
            [true; 5]
        );
        beam.end_root();
        assert!(!beam.take());
        assert_eq!(beam.stopped_by(), StoppedBy::Clock);
        assert!(root.take());
        assert_eq!(root.stopped_by(), StoppedBy::Exhausted);

        beam.end_exploring();
        assert!(beam.take());
        assert_eq!(root.used(), 7);

        let plain = create_wrap_up_counter(&root, 1, None);
        assert!(plain.take());
        assert!(!plain.take());
        plain.end_root();
        plain.end_exploring();
        assert!(!plain.take());
        assert_eq!(plain.stopped_by(), StoppedBy::Budget);
    }

    /// #97 Zephrys: (1) Spell; `simulate` surcharges its Play `AI_SEARCH.expensive_def_nodes`.
    const ZEPHRYS: &str = "core-097";

    fn one_card(def: &str) -> GameState {
        jackioh_cards::register_all();
        scenario(json!({
            "seed": "r4801000", "active": AI, "turn": 9,
            "p1": { "hand": [def], "mana": 3, "library": ["core-008", "core-011", "core-020"] },
            "p2": { "hand": ["core-011"], "field": ["core-008"], "library": ["core-008", "core-011", "core-020"] },
        }))
        .state()
        .clone()
    }

    fn wrapped(state: &GameState, wrap_up: Option<&dyn Fn() -> bool>) -> Decision {
        decide(
            state,
            AI,
            &mut AiOptions {
                rng: create_rng("r4801000", 0),
                budget: AI_BUDGET,
                should_stop: None,
                wrap_up,
            },
        )
        .expect("a decision")
    }

    fn zephrys_root(state: &GameState) -> Vec<ActionBody> {
        root_expansion(state, AI, AI_BUDGET.root_branching, Prices::NONE)
    }

    /// R4604014: the beam's slice lets the moves at its root draw on the parent however many nodes they
    /// cost, and binds once the root is tried; the parent's own limit still stops it, and a plain slice
    /// (`create_wrap_up_counter`'s) binds at once.
    #[test]
    fn r4604014_the_beam_s_slice_binds_once_its_root_is_tried_and_the_parent_s_limit_always() {
        let root = create_node_counter(10, None);
        let beam = create_beam_counter(&root, 2, None);
        for _ in 0..5 {
            assert!(beam.take(), "the root takes past its slice of 2");
        }
        assert_eq!(beam.limit(), 10, "the root reads the parent's limit");
        beam.end_root();
        assert!(!beam.take(), "past its slice once the root is tried");
        assert!(root.take(), "the parent runs on");

        let root = create_node_counter(10, None);
        let plain = create_wrap_up_counter(&root, 2, None);
        assert!(plain.take() && plain.take());
        assert!(!plain.take(), "a plain slice binds before its root is tried");

        let small = create_node_counter(3, None);
        let beam = create_beam_counter(&small, 2, None);
        assert!(beam.take() && beam.take() && beam.take());
        assert!(!beam.take(), "the parent's limit stops the root");
    }

    #[test]
    fn r4801000_a_wrap_up_counter_is_first_polled_once_the_root_is_tried_and_the_hard_stop_still_is() {
        let root = create_node_counter(100, None);
        let polls = Cell::new(0usize);
        let fired = || {
            polls.set(polls.get() + 1);
            true
        };
        let beam = create_wrap_up_counter(&root, 50, Some(&fired));
        for _ in 0..AI_BUDGET.root_branching + 2 {
            assert!(beam.take());
        }
        assert_eq!(polls.get(), 0, "the wrap-up is not polled inside the root");
        assert_eq!(beam.stopped_by(), StoppedBy::Exhausted);

        beam.end_root();
        assert!(!beam.take());
        assert_eq!(polls.get(), 1);
        assert_eq!(beam.stopped_by(), StoppedBy::Clock);
        assert!(root.take(), "the parent runs on");

        let stops = Cell::new(0usize);
        let should_stop = || {
            stops.set(stops.get() + 1);
            stops.get() > 2
        };
        let clocked = create_node_counter(100, Some(&should_stop));
        let slice = create_wrap_up_counter(&clocked, 50, Some(&fired));
        assert_eq!([slice.take(), slice.take(), slice.take()], [true, true, false]);
        assert_eq!(clocked.stopped_by(), StoppedBy::Clock);
        assert_eq!(slice.stopped_by(), StoppedBy::Clock);
    }

    #[test]
    fn r4801000_a_wrap_up_fired_before_the_beam_still_leaves_a_line_when_the_first_root_move_is_surcharged() {
        let fired = || true;
        let never = || false;
        assert!(
            wrapped(&one_card("core-008"), Some(&fired)).stats.lines > 0,
            "PREMISE: an ordinary root is expanded under a fired wrap-up"
        );
        let state = one_card(ZEPHRYS);
        let moves = zephrys_root(&state);
        assert!(
            surcharge_nodes(&state, AI, &moves[0]) > AI_BUDGET.root_branching + 1,
            "PREMISE: the first root move costs more than the old floor: {}",
            action_key(&moves[0])
        );
        let unclocked = wrapped(&state, None);
        assert_eq!(
            unclocked.reason,
            DecisionReason::Search,
            "PREMISE: with no clock the root is searched"
        );
        assert_eq!(wrapped(&state, Some(&never)), unclocked);

        let d = wrapped(&state, Some(&fired));
        assert!(
            d.stats.lines > 0,
            "the beam was left no line: {:?} {} after {} nodes, stopped by {:?} (no clock: {})",
            d.reason,
            action_key(&d.action),
            d.stats.nodes,
            d.stats.stopped_by,
            action_key(&unclocked.action)
        );
        assert_ne!(d.reason, DecisionReason::Fallback);
        assert_eq!(js(d.stats.stopped_by), json!("clock"));
        assert!(is_legal(&state, AI, &d.action));
    }

    #[test]
    fn r4801000_a_wrap_up_fired_before_the_beam_still_tries_every_root_move_its_end_turn_last() {
        let state = one_card(ZEPHRYS);
        let moves = zephrys_root(&state);
        assert_eq!(moves.last(), Some(&ActionBody::EndTurn), "PREMISE");
        let cost: usize = moves.iter().map(|m| 1 + surcharge_nodes(&state, AI, m)).sum();
        assert!(
            cost > AI_BUDGET.root_branching + 1,
            "PREMISE: the root costs more than the old floor ({cost})"
        );

        let fired = || true;
        let root = budget_counter();
        let beam = create_wrap_up_counter(&root, AI_BUDGET.nodes, Some(&fired));
        let lines = beam_search(&state, AI, &beam, AI_BUDGET, Prices::NONE);
        let firsts: Vec<String> = lines.iter().map(|line| action_key(&line.actions[0])).collect();
        for action in &moves {
            assert!(
                firsts.contains(&action_key(action)),
                "{} untried: {firsts:?}",
                action_key(action)
            );
        }
        assert!(
            lines.iter().any(|line| line.actions == [ActionBody::EndTurn]),
            "{firsts:?}"
        );
        assert_eq!(
            lines.len(),
            moves.len(),
            "the beam explored no further than its root: {firsts:?}"
        );
        assert_eq!(beam.stopped_by(), StoppedBy::Clock);
    }
}

mod enemy_targets_first {
    use super::*;

    /// Burn (C #36) beside two Tempo Timmys and a Vanilla in Defense: `legal_actions` offers Burn's
    /// own-side targets first (`play_choices::sides_for`).
    fn burn_board() -> GameState {
        jackioh_cards::register_all();
        scenario(json!({
            "seed": "candidates-enemy-first",
            "p1": { "hand": ["classic-036"], "field": ["core-011", "core-011", { "def": "core-008", "position": "DEF" }] },
            "p2": { "field": ["core-025"] },
        }))
        .state()
        .clone()
    }

    fn aimed_at_the_enemy(state: &GameState, action: &ActionBody) -> bool {
        let first = match action {
            ActionBody::Play { targets, .. } => targets.as_deref().and_then(|targets| targets.first()),
            _ => None,
        };
        match first {
            Some(Selection::Hero { player }) => *player != AI,
            Some(Selection::Instance { instance_id }) => {
                find_instance(state, instance_id).is_some_and(|card| card.controller != AI)
            }
            _ => false,
        }
    }

    fn play_keys(actions: &[ActionBody], instance_id: &str) -> Vec<String> {
        actions
            .iter()
            .filter(|action| is_play_of(action, instance_id))
            .map(action_key)
            .collect()
    }

    /// #1062: so every beam step tries a Burn at the enemy.
    #[test]
    fn a_burn_at_the_enemy_is_within_branching_beside_three_own_units_and_two_face_attacks() {
        let state = burn_board();
        let candidates = candidate_actions(&state, AI, Prices::NONE);
        let first_at_enemy = candidates
            .iter()
            .position(|action| aimed_at_the_enemy(&state, action));
        assert!(
            first_at_enemy.is_some_and(|at| at < AI_BUDGET.branching),
            "{first_at_enemy:?} in {:?}",
            candidates.iter().map(action_key).collect::<Vec<_>>()
        );
    }

    #[test]
    fn a_sources_variants_alternate_enemy_first_with_the_enemy_hero_first() {
        let state = burn_board();
        let burn = hand_id(&state, "classic-036");
        let legal = play_keys(&legal_actions(&state, AI), &burn);
        assert_eq!(legal.len(), 6, "{legal:?}");
        let expected: Vec<String> = [5, 0, 4, 1, 2, 3].iter().map(|&at| legal[at].clone()).collect();
        assert_eq!(
            play_keys(&candidate_actions(&state, AI, Prices::NONE), &burn),
            expected
        );
    }

    #[test]
    fn a_source_aimed_only_at_its_own_side_and_one_aimed_at_nothing_keep_legal_actions_order() {
        jackioh_cards::register_all();
        let state = scenario(json!({
            "seed": "candidates-enemy-first",
            "p1": {
                "hand": ["classic-036", "classicplus-065-4", "core-008"],
                "mana": 2,
                "field": ["core-011", "core-011", { "def": "core-008", "position": "DEF" }],
            },
            "p2": { "field": ["core-025"] },
        }))
        .state()
        .clone();
        let legal = legal_actions(&state, AI);
        let candidates = candidate_actions(&state, AI, Prices::NONE);
        for def_id in ["classicplus-065-4", "core-008"] {
            let id = hand_id(&state, def_id);
            let kept = play_keys(&candidates, &id);
            let offered: Vec<String> = play_keys(&legal, &id)
                .into_iter()
                .filter(|key| kept.contains(key))
                .collect();
            assert!(offered.len() > 1, "{def_id}: {offered:?}");
            assert_eq!(kept, offered, "{def_id}");
        }
    }
}

mod own_prompt_lookahead {
    use super::*;

    const CRAFT: &str = "core-099";

    fn eval(state: &GameState) -> f64 {
        evaluate(state, AI, NextSwing::Enemy, &AI_EVAL)
    }

    /// Craft a Card beside four 1-cost Spells doing nothing here (Magic Jammed, Ancient Acquisition, Divine
    /// Favor, Rewind), at 4 crystals: at its first Discover the cast reads as a spent 4-cost card.
    fn craft_turn() -> GameState {
        jackioh_cards::register_all();
        scenario(json!({
            "seed": "search-own-prompt",
            "p1": {
                "hand": [CRAFT, "core-036", "classic-034", "classic-046", "classic-054"],
                "library": ["core-053", "core-011", "core-008"],
            },
            "p2": { "hand": ["core-005"], "library": ["core-053", "core-011"] },
        }))
        .state()
        .clone()
    }

    fn craft_play(state: &GameState) -> ActionBody {
        let craft = hand_id(state, CRAFT);
        candidate_actions(state, AI, Prices::NONE)
            .into_iter()
            .find(|action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == craft))
            .unwrap_or_else(|| panic!("Craft a Card is not a candidate"))
    }

    fn at_first_discover() -> GameState {
        let start = craft_turn();
        let state = act(&start, AI, craft_play(&start));
        assert_eq!(state.pending.as_ref().map(|pending| pending.player_id), Some(AI));
        state
    }

    #[test]
    fn craft_a_cards_best_line_casts_it_answers_both_discovers_and_plays_the_fused_unit() {
        let state = craft_turn();
        let craft = hand_id(&state, CRAFT);
        let others: IndexSet<String> = candidate_actions(&state, AI, Prices::NONE)
            .iter()
            .filter_map(|action| match action {
                ActionBody::Play { instance_id, .. } if *instance_id != craft => Some(instance_id.clone()),
                _ => None,
            })
            .collect();
        assert!(others.len() >= AI_BUDGET.beam_width, "{others:?}");

        let counter = budget_counter();
        let lines = beam_search(&state, AI, &counter, AI_BUDGET, Prices::NONE);
        let best = lines.first().unwrap_or_else(|| panic!("the beam found no line"));
        let keys: Vec<String> = best.actions.iter().map(action_key).collect();
        assert!(best.actions.len() >= 4, "{keys:?}");
        assert!(
            matches!(&best.actions[0], ActionBody::Play { instance_id, .. } if *instance_id == craft),
            "{keys:?}"
        );
        assert!(matches!(best.actions[1], ActionBody::Answer { .. }), "{keys:?}");
        assert!(matches!(best.actions[2], ActionBody::Answer { .. }), "{keys:?}");
        let ActionBody::Play {
            instance_id: fused, ..
        } = &best.actions[3]
        else {
            panic!("the fused Unit is not played: {keys:?}");
        };
        assert!(
            state.players[AI].hand.iter().all(|card| card.id != *fused),
            "{keys:?}"
        );
        assert!(
            active_units_of(&best.end, AI)
                .iter()
                .any(|unit| unit.id == *fused && best.end.transient_defs.contains_key(&unit.def_id)),
            "{keys:?}"
        );
    }

    /// #1112: at Craft a Card's first Discover, one node per answer.
    #[test]
    fn a_child_at_its_own_prompt_scores_at_least_the_best_state_its_first_answers_reach() {
        let state = at_first_discover();
        let answers: Vec<ActionBody> = legal_actions(&state, AI)
            .into_iter()
            .filter(|answer| *answer != ActionBody::Concede)
            .take(AI_SEARCH.max_auto_answer_options as usize)
            .collect();
        assert!(answers.len() > 1, "{answers:?}");
        let best_first = answers
            .iter()
            .map(|answer| eval(&act(&state, AI, answer)))
            .fold(f64::NEG_INFINITY, f64::max);

        let counter = budget_counter();
        let score = own_prompt_score(&state, AI, &counter, Prices::NONE)
            .unwrap_or_else(|| panic!("no lookahead score"));
        assert!(score >= best_first, "{score} < {best_first}");
        assert!(score > eval(&state), "{score} <= {}", eval(&state));
        assert_eq!(counter.used(), 2 * answers.len());
    }

    #[test]
    fn a_child_with_no_prompt_of_the_seats_own_gets_no_lookahead_and_spends_no_node() {
        let counter = budget_counter();
        assert_eq!(own_prompt_score(&craft_turn(), AI, &counter, Prices::NONE), None);
        assert_eq!(
            own_prompt_score(&at_first_discover(), AI.opponent(), &counter, Prices::NONE),
            None
        );
        assert_eq!(counter.used(), 0);
    }

    #[test]
    fn a_lookahead_the_counter_refuses_gives_no_score() {
        let counter = create_node_counter(1, None);
        assert_eq!(
            own_prompt_score(&at_first_discover(), AI, &counter, Prices::NONE),
            None
        );
        assert_eq!(counter.used(), 1);
    }
}

mod make_radiant_targets_1143 {
    use super::*;

    /// Glowy Jelly Bean (#26): 3 mana, make a hand card Radiant and Buff it (#6510), declared at play (R81).
    const BEAN: &str = "core-026";
    const LAR: &str = "classicplus-076";
    const BIG: &str = "core-025";

    /// #1143: at 3 crystals the 4-cost 7/7 cannot be played: the turn is the Bean (7/7 to 14/14 Reborn)
    /// or Brother Lar, whom a tie would pick. The Trades stay spent, as when the Bean was Tradable
    /// (#4665 to #6510).
    #[test]
    fn glowy_jelly_bean_is_cast_on_the_hand_unit_whose_radiant_face_adds_most() {
        jackioh_cards::register_all();
        let library = ["core-008", "core-011", "core-008", "core-011"];
        let mut state = scenario(json!({
            "seed": "search-bean-uplift",
            "p1": { "hand": [BEAN, LAR, BIG], "mana": 3, "library": library },
            "p2": { "library": library },
        }))
        .state()
        .clone();
        state.players.p1.trades = Some(jackioh_engine::state::DrawCount {
            turn: state.turn,
            count: jackioh_engine::config::TRADES_PER_TURN,
        });
        let bean = hand_id(&state, BEAN);
        let big = hand_id(&state, BIG);

        let decision =
            decide(&state, AI, &mut ai_options("search-bean-uplift", AI_BUDGET)).expect("a decision");
        assert!(
            matches!(
                &decision.action,
                ActionBody::Play { instance_id, targets: Some(targets), .. }
                    if *instance_id == bean
                        && *targets == vec![Selection::Instance { instance_id: big.clone() }]
            ),
            "{}",
            action_key(&decision.action)
        );
    }
}

mod rescored_own_prompts_1636 {
    use super::*;

    /// Jewelosco Scarab (#7): (1) 1/1, "Cry: Discover a 2-cost card".
    const SCARAB: &str = "core-007";
    const BIG: &str = "core-025";

    fn scarab_turn(seed: &str, mana: i32) -> GameState {
        jackioh_cards::register_all();
        let library = ["core-008", "core-011", "core-008", "core-011"];
        scenario(json!({
            "seed": seed,
            "p1": { "hand": [SCARAB, BIG], "mana": mana, "library": library },
            "p2": { "hand": ["core-005"], "library": library },
        }))
        .state()
        .clone()
    }

    fn play_of(state: &GameState, def_id: &str) -> ActionBody {
        let id = hand_id(state, def_id);
        candidate_actions(state, AI, Prices::NONE)
            .into_iter()
            .find(|action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == id))
            .unwrap_or_else(|| panic!("{def_id} is not a candidate"))
    }

    fn answers(state: &GameState) -> Vec<ActionBody> {
        legal_actions(state, AI)
            .into_iter()
            .filter(|action| *action != ActionBody::Concede)
            .collect()
    }

    fn rescore(world: &GameState, line: &[ActionBody], counter: &dyn NodeCounter) -> Option<f64> {
        replay_line(
            world,
            AI,
            line,
            counter,
            Some(&hidden_card_ids(world, AI)),
            Prices::NONE,
            ReplayFill::OFF,
        )
        .map(|replay| replay.score)
    }

    fn at_prompt_of(world: &GameState, play: &ActionBody) -> GameState {
        let Some(Ok(at_prompt)) = simulate(world, AI, play, &budget_counter(), Prices::NONE) else {
            panic!("the Scarab was refused");
        };
        at_prompt
    }

    /// #848: a second world searched for, not pinned: the first seed from `search-rescore-b` whose
    /// Discover does not offer `answer`.
    fn world_without(play: &ActionBody, answer: &ActionBody) -> GameState {
        let seed = seed_where("search-rescore-b", |seed| {
            !answers(&at_prompt_of(&scarab_turn(seed, 1), play)).contains(answer)
        });
        scarab_turn(&seed, 1)
    }

    /// #1636: the line [Scarab, its answer] on such a world ends its turn and is scored after the reply.
    #[test]
    fn a_discover_answer_another_world_does_not_offer_is_answered_there_and_the_line_replied_to() {
        let found_on = scarab_turn("search-rescore-a", 1);
        let play = play_of(&found_on, SCARAB);
        let answer = answers(&act(&found_on, AI, &play))
            .into_iter()
            .next()
            .unwrap_or_else(|| panic!("the Discover is not open"));
        let line = [play.clone(), answer.clone()];

        let world = world_without(&play, &answer);
        let at_prompt = at_prompt_of(&world, &play);
        assert_eq!(
            at_prompt.pending.as_ref().map(|pending| pending.player_id),
            Some(AI)
        );
        let offered = answers(&at_prompt);
        assert!(
            !offered.contains(&answer),
            "{answer:?} is offered on this world too"
        );

        let counter = budget_counter();
        let score = rescore(&world, &line, &counter).unwrap_or_else(|| panic!("the counter ran out"));
        assert_ne!(
            score,
            evaluate_priced(&at_prompt, AI, NextSwing::Enemy, &AI_EVAL, Prices::NONE)
        );
        assert!(counter.used() > 2 + offered.len(), "{} nodes", counter.used());
        let answered: Vec<f64> = offered
            .iter()
            .filter_map(|own| rescore(&world, &[play.clone(), own.clone()], &budget_counter()))
            .collect();
        assert!(answered.contains(&score), "{score} is none of {answered:?}");
    }

    /// R4447000: the line [Scarab, its answer]: the other world's own Discover is answered there, so the
    /// fill, on or off, changes nothing.
    #[test]
    fn r4447000_an_own_prompt_answer_another_world_does_not_offer_is_not_a_cut() {
        let found_on = scarab_turn("search-rescore-a", 1);
        let play = play_of(&found_on, SCARAB);
        let answer = answers(&act(&found_on, AI, &play))
            .into_iter()
            .next()
            .unwrap_or_else(|| panic!("the Discover is not open"));
        let world = world_without(&play, &answer);
        let line = [play, answer];
        let replay = |fill: ReplayFill| {
            let counter = budget_counter();
            replay_line(&world, AI, &line, &counter, None, Prices::NONE, fill)
                .unwrap_or_else(|| panic!("the counter ran out"))
        };
        let off = replay(ReplayFill::OFF);
        let on = replay(ReplayFill {
            steps: 3,
            width: AI_BUDGET.branching,
        });
        assert!(!off.cut);
        assert!(!on.cut);
        assert_eq!(on, off);
    }

    #[test]
    fn a_line_cut_at_a_refused_play_with_no_prompt_open_scores_as_before() {
        let world = scarab_turn("search-rescore-b", 1);
        let big = play_of(&scarab_turn("search-rescore-b", 4), BIG);
        assert!(
            !is_legal(&world, AI, &big),
            "the 4-cost play is legal at one crystal"
        );
        assert_eq!(world.pending, None);

        let cut_counter = budget_counter();
        let cut = rescore(&world, &[big, play_of(&world, SCARAB)], &cut_counter);
        let stopped_counter = budget_counter();
        let stopped = rescore(&world, &[], &stopped_counter);
        assert!(cut.is_some());
        assert_eq!(cut, stopped);
        assert_eq!(cut_counter.used(), stopped_counter.used());
    }
}

mod ways_of_being_played {
    use super::*;

    /// On a 10-card hand at AI_BUDGET.root_branching: Buff Billy at x == mana, an Embiggened play and a
    /// Cloaked card's face-down set (#1778).
    #[test]
    fn buff_billy_embiggen_and_cloaked_set_survive_root_expansion() {
        jackioh_cards::register_all();
        let state = scenario(json!({
            "seed": "ways-root-wide",
            "p1": {
                "hand": [
                    "classicplus-069", // Buff Billy (X cost)
                    "core-084",        // Going Long (Embiggen 4 vs base 2)
                    "classic-006",     // Cloaked Toe Cracker (Cloaked unit, cost 2)
                    "core-008",
                    "core-011",
                    "core-017",
                    "core-005",
                    "core-020",
                    "core-025",
                    "core-035"
                ],
                "mana": 6,
                "library": ["core-008", "core-011"],
            },
            "p2": {
                "hand": ["core-005"],
                "library": ["core-008", "core-011"],
            }
        }))
        .state()
        .clone();

        let expanded = root_expansion(&state, AI, AI_BUDGET.root_branching, Prices::NONE);

        let billy_id = hand_id(&state, "classicplus-069");
        let going_long_id = hand_id(&state, "core-084");
        let toe_cracker_id = hand_id(&state, "classic-006");

        let has_billy_max_x = expanded.iter().any(|action| {
            matches!(action, ActionBody::Play { instance_id, x: Some(6), .. } if *instance_id == billy_id)
        });
        assert!(
            has_billy_max_x,
            "root_expansion must hold Buff Billy at x == mana (6)"
        );

        let has_embiggened = expanded.iter().any(|action| {
            matches!(action, ActionBody::Play { instance_id, embiggen: Some(true), .. } if *instance_id == going_long_id)
        });
        assert!(
            has_embiggened,
            "root_expansion must hold an Embiggened play of Going Long"
        );

        let has_face_down = expanded.iter().any(|action| {
            matches!(action, ActionBody::Play { instance_id, face_down: Some(_), .. } if *instance_id == toe_cracker_id)
        });
        assert!(
            has_face_down,
            "root_expansion must hold a Cloaked card's face-down set"
        );
    }

    #[test]
    fn decide_with_six_mana_and_buff_billy_spends_all_six() {
        jackioh_cards::register_all();
        let table = |rest: &[&str]| {
            let hand: Vec<&str> = ["classicplus-069"].iter().chain(rest).copied().collect();
            scenario(json!({
                "seed": "ways-billy-decide",
                "p1": { "hand": hand, "mana": 6, "library": ["core-008", "core-011"] },
                "p2": { "hand": ["core-005"], "library": ["core-008", "core-011"] },
            }))
            .state()
            .clone()
        };
        // Big D-fender, Pointmaster and Archivist, 2-cost Units.
        let state = table(&["core-001", "core-020", "core-030"]);

        let billy_id = hand_id(&state, "classicplus-069");
        let root = root_expansion(&state, AI, AI_BUDGET.root_branching, Prices::NONE);
        assert!(
            root.iter().any(|action| {
                matches!(action, ActionBody::Play { instance_id, x: Some(4), .. } if *instance_id == billy_id)
            }),
            "the root must also try Billy at X=4, which leaves 2 mana for a 2-drop"
        );

        // Billy's printed 2/2 comes at any X (R10343009), so 4 on him and 2 on a second body beat 6 on him.
        let mut options = ai_options("billy-decide-seed", AI_BUDGET);
        let decision = decide(&state, AI, &mut options).expect("a decision is reached");
        assert!(
            matches!(&decision.action, ActionBody::Play { instance_id, x: Some(4), .. } if *instance_id == billy_id),
            "Billy at X=4 leaves 2 mana for a 2-drop, got: {:?}",
            decision.action
        );
        let plays = decision
            .line
            .iter()
            .filter(|action| matches!(action, ActionBody::Play { .. }));
        assert_eq!(plays.count(), 2, "Billy, then a 2-drop: {:?}", decision.line);

        let alone = table(&[]);
        let billy_id = hand_id(&alone, "classicplus-069");
        let decision = decide(&alone, AI, &mut options).expect("a decision is reached");
        assert!(
            matches!(&decision.action, ActionBody::Play { instance_id, x: Some(6), .. } if *instance_id == billy_id),
            "with nothing else to buy, Billy takes all six, got: {:?}",
            decision.action
        );
    }

    #[test]
    fn tribute_sets_prefer_cheaper_units() {
        jackioh_cards::register_all();
        // legal_actions lists the lane-1 3-cost unit's set first: only the sort puts the cheap set first.
        let state = scenario(json!({
            "seed": "ways-tribute-prefer",
            "p1": {
                "hand": ["core-066"],
                "field": [
                    { "def": "core-013", "lane": 1 },
                    { "def": "core-003", "lane": 2 }
                ],
                "mana": 4,
                "library": ["core-008", "core-011"],
            },
            "p2": {
                "hand": ["core-005"],
                "library": ["core-008", "core-011"],
            }
        }))
        .state()
        .clone();

        let rock_id = hand_id(&state, "core-066");
        let unit_1cost_id = state.players[AI]
            .units
            .iter()
            .flatten()
            .flatten()
            .find(|c| c.def_id == "core-003")
            .map(|c| c.id.clone())
            .unwrap();
        let unit_3cost_id = state.players[AI]
            .units
            .iter()
            .flatten()
            .flatten()
            .find(|c| c.def_id == "core-013")
            .map(|c| c.id.clone())
            .unwrap();

        let first_tributing = |actions: &[ActionBody], unit_id: &String| {
            actions.iter().position(|a| {
                matches!(a, ActionBody::Play { instance_id, tributes: Some(t), .. }
                    if *instance_id == rock_id && t.contains(unit_id))
            })
        };
        let listed = legal_actions(&state, AI);
        let listed_dear = first_tributing(&listed, &unit_3cost_id).expect("a set tributing the 3-cost unit");
        let listed_cheap = first_tributing(&listed, &unit_1cost_id).expect("a set tributing the 1-cost unit");
        assert!(
            listed_dear < listed_cheap,
            "legal_actions lists the lane-1 (dearer) unit's set first, so the order below is the sort's"
        );

        let candidates = candidate_actions(&state, AI, Prices::NONE);
        let rock_plays: Vec<&ActionBody> = candidates
            .iter()
            .filter(|a| matches!(a, ActionBody::Play { instance_id, .. } if *instance_id == rock_id))
            .collect();

        assert!(!rock_plays.is_empty(), "Rock should have candidate plays");

        let first_tributes_cheap = rock_plays.iter().position(|a| match a {
            ActionBody::Play {
                tributes: Some(t), ..
            } => t.contains(&unit_1cost_id),
            _ => false,
        });
        let first_tributes_expensive = rock_plays.iter().position(|a| match a {
            ActionBody::Play {
                tributes: Some(t), ..
            } => t.contains(&unit_3cost_id),
            _ => false,
        });

        assert!(
            first_tributes_cheap.is_some() && first_tributes_expensive.is_some(),
            "both tribute combinations should be present in candidate plays"
        );
        assert!(
            first_tributes_cheap.unwrap() < first_tributes_expensive.unwrap(),
            "tributing cheaper unit (index {:?}) must come before tributing expensive unit (index {:?})",
            first_tributes_cheap,
            first_tributes_expensive
        );
    }
}

/// R1829000: a card a Stack pile uncovers keeps its id and is summoning sick again, so the search
/// signature tells apart positions differing only in a unit's sickness.
#[test]
fn r1829000_two_positions_that_differ_only_in_summoning_sickness_sign_apart() {
    super::support::register_cards();
    let state = scenario(json!({
        "seed": "ai-sick",
        "p1": { "hand": ["core-011"], "field": ["core-008"], "library": ["core-008", "core-011"] },
        "p2": { "hand": ["core-011"], "field": ["core-011"], "library": ["core-008", "core-011"] },
    }))
    .state()
    .clone();
    let unit = active_units_of(&state, AI)[0].id.clone();
    assert!(
        !is_sick(&state, active_units_of(&state, AI)[0]),
        "the board's unit is ready"
    );
    let mut sick = state.clone();
    let turn = sick.turn;
    find_instance_mut(&mut sick, &unit)
        .expect("the unit")
        .summoned_turn = Some(turn);
    assert!(is_sick(&sick, active_units_of(&sick, AI)[0]));
    assert_ne!(search_signature(&state, AI), search_signature(&sick, AI));
    let mut earlier = state.clone();
    find_instance_mut(&mut earlier, &unit)
        .expect("the unit")
        .summoned_turn = Some(turn - 1);
    assert_eq!(search_signature(&state, AI), search_signature(&earlier, AI));
}

/// R4799001: a placement reads a zone a GIGA covers as the GIGA (`occupant_at`, R3546001) and the half of
/// a slashed board its lane is on (R3554003), so a lane that plays differently is tried. The GIGA is the
/// Jlockeed Large Language Model token (S+ #T-AI-4), a 2/5 GIGA Taunt.
mod placements_beside_a_giga_or_a_slash {
    use super::*;

    const VANILLA: &str = "core-008";
    const GIGA_WALL: &str = "stinkyscapeplus-t-ai-04";
    const SLASH_LANE: i32 = 3;

    /// The lanes the root tries the AI's Vanilla in against `field`.
    fn root_lanes(field: Value, slashed: bool) -> Vec<i32> {
        jackioh_cards::register_all();
        let mut s = scenario(json!({
            "seed": "search-r4799001",
            "p1": { "hand": [VANILLA] },
            "p2": { "field": field },
        }));
        if slashed {
            s.state_mut().slashed_lane = Some(SLASH_LANE);
        }
        let state = s.state().clone();
        lanes_of(&state, VANILLA, &root_candidate_set(&state, AI))
    }

    #[test]
    fn r4799001_the_lane_beside_an_enemy_giga_is_a_placement_of_its_own() {
        // Lane 4, the only inner lane not facing the GIGA, must be tried.
        let lanes = root_lanes(json!([{ "def": GIGA_WALL, "lane": 2 }]), false);
        assert_eq!(
            lanes,
            vec![1, 3, 4, 5],
            "lanes 2 and 3 face the GIGA, the midlane kept"
        );
    }

    #[test]
    fn r4799001_each_half_of_a_slashed_board_is_a_placement_of_its_own() {
        // Lanes 2 and 4, each beside the void, attack different halves.
        assert_eq!(root_lanes(json!([]), true), vec![1, 2, 4, 5]);
    }

    #[test]
    fn r4799001_a_board_with_no_giga_and_no_slash_keeps_its_placements() {
        // The inner lanes, alike, are one placement, its midlane lane kept (R2203001).
        assert_eq!(root_lanes(json!([]), false), vec![1, 3, 5]);
    }
}

/// R9739000: a Spell cast for nothing is no line of the beam's.
mod idle_casts_9739 {
    use super::*;

    const BEAN: &str = "core-026";
    const HIT_JOB: &str = "core-016";
    const VANILLA: &str = "core-008";
    const LAR: &str = "classicplus-076";
    const TWISTED: &str = "core-068";
    const EDWIN: &str = "stinkyscapeplus-162";
    const ECHO: &str = "classic-057";
    const AUCTIONEER: &str = "classic-038";
    const PSY_OP: &str = "stinkyscapeplusplus-012";
    const KETHSPIRACY: &str = "felinorsvshumans-114";
    const BLACK_HOLE: &str = "stinkyscapeplus-077";
    const INITIATE: &str = "felinorsvshumans-054";
    const BREEDING: &str = "core-042";
    const CULTIVATION: &str = "stinkyscapeplus-104";
    /// Infinite Assault #113: replays from the log of plays.
    const RERUN: &str = "infiniteassault-113";
    /// A (4) Unit no scene's mana but the walk's pays for.
    const BIG: &str = "core-025";
    const SEEDS: usize = 3;

    fn scene(hand: Value, mana: i32, field: Value, enemy: Value) -> GameState {
        jackioh_cards::register_all();
        scenario(json!({
            "seed": "r9739000", "active": "p1", "turn": 9,
            "p1": { "hand": hand, "mana": mana, "field": field, "library": [BIG, BIG, BIG] },
            "p2": { "hand": [], "field": enemy, "library": [BIG, BIG, BIG] },
        }))
        .state()
        .clone()
    }

    fn decisions(state: &GameState) -> Vec<ActionBody> {
        (0..SEEDS)
            .map(|seed| {
                let mut options = ai_options(&format!("r9739000-{seed}"), AI_BUDGET);
                let decision = decide(state, AI, &mut options).expect("a decision");
                assert_ne!(decision.reason, DecisionReason::Fallback);
                assert_eq!(decision.stats.sim_panics, 0);
                decision.action
            })
            .collect()
    }

    fn plays(action: &ActionBody, id: &str) -> bool {
        matches!(action, ActionBody::Play { instance_id, .. } if instance_id == id)
    }

    /// The first legal play of `def`, the state it leads to and the one it is compared with.
    fn cast(state: &GameState, def: &str) -> (ActionBody, GameState, GameState) {
        let id = hand_id(state, def);
        let action = legal_actions(state, AI)
            .into_iter()
            .find(|action| plays(action, &id))
            .unwrap_or_else(|| panic!("{def} is castable"));
        let next = act(state, AI, &action);
        let reference = if next.turn == state.turn {
            state.clone()
        } else {
            act(state, AI, ActionBody::EndTurn)
        };
        (action, next, reference)
    }

    fn idle(state: &GameState, def: &str) -> bool {
        let (action, next, reference) = cast(state, def);
        idle_cast(&reference, &next, AI, &action)
    }

    fn ends_the_turn(state: &GameState, def: &str) -> bool {
        cast(state, def).1.turn != state.turn
    }

    fn beam_holds(state: &GameState, def: &str) -> bool {
        let id = hand_id(state, def);
        beam_search(state, AI, &budget_counter(), AI_BUDGET, Prices::NONE)
            .iter()
            .any(|line| line.actions.first().is_some_and(|action| plays(action, &id)))
    }

    fn assert_dropped(state: &GameState, def: &str) {
        assert!(idle(state, def), "{def} does nothing");
        assert!(!beam_holds(state, def), "{def} opens no line");
    }

    fn assert_kept(state: &GameState, def: &str) {
        assert!(!idle(state, def), "{def} does something");
        assert!(beam_holds(state, def), "{def} opens a line");
    }

    #[test]
    fn r9739000_a_lone_jelly_bean_is_kept_at_3_and_at_5_mana() {
        for mana in [3, 5] {
            let state = scene(json!([BEAN]), mana, json!([]), json!([]));
            assert!(ends_the_turn(&state, BEAN));
            assert_dropped(&state, BEAN);
            assert_eq!(decisions(&state), vec![ActionBody::EndTurn; SEEDS], "{mana} mana");
        }
    }

    #[test]
    fn r9739000_a_jelly_bean_is_kept_once_the_hand_is_played_out() {
        let start = scene(json!([BEAN, LAR, TWISTED]), 7, json!([]), json!([]));
        let bean = hand_id(&start, BEAN);
        for seed in 0..SEEDS {
            let mut state = start.clone();
            for step in 0..20 {
                if state.turn != start.turn {
                    break;
                }
                let mut options = ai_options(&format!("r9739000-{seed}-{step}"), AI_BUDGET);
                let action = decide(&state, AI, &mut options).expect("a decision").action;
                assert!(
                    !plays(&action, &bean) || state.players[AI].hand.len() > 1,
                    "seed {seed}: the Bean is cast on an empty hand"
                );
                state = act(&state, AI, &action);
            }
            assert_ne!(state.turn, start.turn, "seed {seed}: the turn ends");
        }
    }

    #[test]
    fn r9739000_hit_job_waits_for_a_unit() {
        let empty = scene(json!([HIT_JOB]), 3, json!([]), json!([]));
        assert_dropped(&empty, HIT_JOB);
        assert_eq!(decisions(&empty), vec![ActionBody::EndTurn; SEEDS]);

        let faced = scene(json!([HIT_JOB]), 3, json!([]), json!([BIG]));
        let id = hand_id(&faced, HIT_JOB);
        for action in decisions(&faced) {
            assert!(plays(&action, &id), "{}", action_key(&action));
        }
    }

    #[test]
    fn r9739000_a_cast_that_leaves_the_turn_open_is_dropped() {
        let state = scene(json!([BEAN]), 3, json!([VANILLA]), json!([]));
        assert!(!ends_the_turn(&state, BEAN), "the Unit can still act");
        assert_dropped(&state, BEAN);
    }

    #[test]
    fn r9739000_silent_effects_are_no_idle_cast() {
        // Each with the turn ended by the cast, then open.
        assert!(ends_the_turn(
            &scene(json!([PSY_OP]), 1, json!([]), json!([BIG])),
            PSY_OP
        ));
        for (def, mana, field, enemy) in [
            (PSY_OP, 1, json!([]), json!([BIG])),
            (PSY_OP, 1, json!([VANILLA]), json!([BIG])),
            (KETHSPIRACY, 1, json!([VANILLA]), json!([])),
            (BLACK_HOLE, 5, json!([]), json!([])),
            (BLACK_HOLE, 5, json!([VANILLA]), json!([])),
        ] {
            assert_kept(&scene(json!([def]), mana, field, enemy), def);
        }
    }

    #[test]
    fn r9739000_the_coin_and_an_answered_spell_are_kept() {
        assert_kept(
            &scene(json!(["core-t-coin", BIG]), 3, json!([]), json!([])),
            "core-t-coin",
        );
        assert_kept(&scene(json!([BEAN]), 3, json!([INITIATE]), json!([])), BEAN);
    }

    #[test]
    fn r9739000_a_count_another_card_reads_keeps_the_cast() {
        assert_kept(&scene(json!([HIT_JOB, EDWIN]), 4, json!([]), json!([])), HIT_JOB);
        assert_kept(&scene(json!([HIT_JOB, ECHO]), 4, json!([]), json!([])), HIT_JOB);
        // The same turn with a card in hand that reads nothing.
        assert_dropped(
            &scene(json!([HIT_JOB, VANILLA]), 4, json!([]), json!([])),
            HIT_JOB,
        );

        let with_backrow = |backrow: Value| {
            jackioh_cards::register_all();
            scenario(json!({
                "seed": "r9739000", "active": "p1", "turn": 9,
                "p1": { "hand": [HIT_JOB, VANILLA], "mana": 4, "backrow": backrow, "library": [BIG, BIG] },
                "p2": { "hand": [], "library": [BIG, BIG] },
            }))
            .state()
            .clone()
        };
        assert_kept(
            &with_backrow(json!([{ "def": AUCTIONEER, "faceUp": false }])),
            HIT_JOB,
        );
        assert_dropped(&with_backrow(json!([])), HIT_JOB);
    }

    /// The engine logs plays while any card anywhere reads the log (R4589000), so a sampled world whose enemy
    /// was dealt one logs the cast too: only a reader of the seat's own, or on a field, keeps it.
    #[test]
    fn r9739000_a_reader_of_the_play_log_keeps_the_cast_only_where_it_is_known() {
        let with = |own: Value, enemy: Value| {
            jackioh_cards::register_all();
            scenario(json!({
                "seed": "r9739000", "active": "p1", "turn": 9,
                "p1": { "hand": [HIT_JOB], "mana": 3, "library": own },
                "p2": { "hand": [], "library": enemy },
            }))
            .state()
            .clone()
        };
        let own = with(json!([RERUN, BIG]), json!([BIG, BIG]));
        assert!(cast(&own, HIT_JOB).1.players[AI].recursion.is_some());
        assert_kept(&own, HIT_JOB);
        let enemy = with(json!([BIG, BIG]), json!([BIG, RERUN]));
        assert!(cast(&enemy, HIT_JOB).1.players[AI].recursion.is_some());
        assert_dropped(&enemy, HIT_JOB);
    }

    #[test]
    fn r9739000_a_roll_a_return_and_a_full_hand_keep_the_cast() {
        // Breeding rolls for each card left in the deck, whether or not a roll hits (R5455000).
        assert_kept(&scene(json!([BREEDING]), 2, json!([]), json!([])), BREEDING);
        assert_kept(&scene(json!([CULTIVATION]), 1, json!([]), json!([])), CULTIVATION);

        let hand_of = |others: i32| {
            let mut hand = vec![HIT_JOB];
            hand.extend((0..others).map(|_| BIG));
            scene(json!(hand), 3, json!([]), json!([]))
        };
        assert_kept(&hand_of(HAND_CAP - 1), HIT_JOB);
        assert_dropped(&hand_of(HAND_CAP - 2), HIT_JOB);
    }

    /// Whether `after` is `before` but for the paid cast of `id`, read off the serialized states with a list
    /// of its own.
    fn nothing_changed(before: &GameState, after: &GameState, id: &str) -> bool {
        let read = |state: &GameState| {
            let mut value = js(state);
            for key in ["applied", "nextId", "nextSeq", "lastSpell"] {
                value[key] = Value::Null;
            }
            value["counters"]["played"] = Value::Null;
            for player in ["p1", "p2"] {
                value["players"][player]["recursion"] = Value::Null;
            }
            let side = &mut value["players"]["p1"];
            for key in ["turnLog", "gameLog"] {
                side[key] = Value::Null;
            }
            side["mana"]["current"] = Value::Null;
            for pile in ["hand", "graveyard"] {
                side[pile]
                    .as_array_mut()
                    .expect("a pile")
                    .retain(|card| card["id"] != id || card["returnToHandAtEndOfTurn"] == true);
            }
            value
        };
        after.players[AI].graveyard.iter().any(|card| card.id == id)
            && after.players[AI].mana.current < before.players[AI].mana.current
            && read(before) == read(after)
    }

    #[test]
    fn r9739000_no_spell_is_cast_for_nothing_on_an_empty_board() {
        jackioh_cards::register_all();
        let (mut walked, mut cast, mut wasted) = (0, 0, Vec::new());
        for def in jackioh_cards::CATALOG.values() {
            if def.type_ != CardType::Spell || def.is_token() {
                continue;
            }
            let mut state = scene(json!([def.id]), 10, json!([]), json!([]));
            let id = hand_id(&state, &def.id);
            let cost = play_cost(&state, &state.players[AI].hand[0]);
            state.players[AI].mana.current = cost.max(1);
            walked += 1;
            let decision =
                decide(&state, AI, &mut ai_options("r9739000-walk", AI_BUDGET)).expect("a decision");
            if !plays(&decision.action, &id) {
                continue;
            }
            cast += 1;
            state.players[AI].auto_end_turn = Some(false);
            if nothing_changed(&state, &act(&state, AI, &decision.action), &id) {
                wasted.push(format!("{} {} ({cost})", def.id, def.name));
            }
        }
        assert!(wasted.is_empty(), "cast for nothing: {wasted:#?}");
        assert!(walked > 400 && cast > 50, "{walked} walked, {cast} cast");
    }

    #[test]
    fn r9739000_the_check_spends_no_node() {
        for field in [json!([]), json!([VANILLA])] {
            let state = scene(json!([BEAN]), 3, field, json!([]));
            let budget = SearchBudget {
                max_depth: 1,
                ..AI_BUDGET
            };
            let moves = root_expansion(&state, AI, budget.root_branching, Prices::NONE);
            assert!(moves.iter().any(|action| plays(action, &hand_id(&state, BEAN))));
            // Each move steps once, and each line left open closes with an End turn.
            let open = moves
                .iter()
                .filter(|action| act(&state, AI, *action).turn == state.turn)
                .filter(|action| !plays(action, &hand_id(&state, BEAN)))
                .count();
            let counter = budget_counter();
            beam_search(&state, AI, &counter, budget, Prices::NONE);
            assert!(
                counter.used() <= moves.len() + open,
                "{} nodes for {} moves, {open} left open",
                counter.used(),
                moves.len()
            );
        }
    }
}
