//! R4595002: a child whose step made the seat's other hand cards cheaper (Infinite Assault #72 Overclock to
//! Infinity's "Your cards cost (0) this turn") is played on beside the beam's best, so the plays the discount
//! pays for are searched, though a play that adds a unit outranks it a step in. R7036000: so is a child that
//! played a listed Unit whose Cry or Aura cheapened them, R8152000: or KY's Patented Log 2 Utility's Aura.

use jackioh_ai::*;
use jackioh_engine::catalog::identity_of;
use jackioh_engine::testkit::*;

use super::support::{AI, act, budget_counter, ids, register_cards, scenario, trace};

const OVERCLOCK: &str = "infiniteassault-072";
const MENACE: &str = "core-019"; // (3) Unit 9/9 Taunt
const VANILLA: &str = "core-008"; // (1) Unit 4/4
const COIN: &str = "core-t-coin";
const DECK: [&str; 3] = ["core-008", "core-011", "core-020"];

#[test]
fn r4595002_a_beam_one_line_wide_still_plays_on_from_a_discount() {
    register_cards();
    let s = scenario(json!({
        "seed": "r4595002", "active": AI, "turn": 9,
        "p1": { "hand": [{ "def": OVERCLOCK, "radiant": true }, MENACE, VANILLA], "mana": 4, "library": DECK },
        "p2": { "hand": ["core-011"], "library": DECK },
    }));
    let state = s.state();
    let overclock = s.card(OVERCLOCK).id.clone();
    let narrow = SearchBudget {
        beam_width: 1,
        ..AI_BUDGET
    };
    let lines = beam_search(state, AI, &budget_counter(), narrow, Prices::NONE);
    let opens_with_overclock = |line: &Line| matches!(line.actions.first(), Some(ActionBody::Play { instance_id, .. }) if *instance_id == overclock);
    let from_overclock: Vec<&Line> = lines.iter().filter(|line| opens_with_overclock(line)).collect();
    assert!(
        from_overclock.iter().any(|line| line.actions.len() >= 3),
        "a line plays the Menace and the 4/4 for (0) after the Overclock: {:?}",
        lines
            .iter()
            .map(|line| line.actions.iter().map(action_key).collect::<Vec<_>>())
            .collect::<Vec<_>>()
    );
}

/// R5224002: FvH #34 Half-True Craft a Card ("Discover 2 cards. Fuse them and add the result to your hand. It
/// costs (0)"): its worth is the fused card's play, after two Discovers, so a play that adds a unit outranks
/// it a step in, as Overclock's does.
const HALF_TRUE: &str = "felinorsvshumans-034";

mod half_true_craft_a_card_is_a_discount_r5224002 {
    use super::*;

    fn craft_beside_units() -> Scenario {
        register_cards();
        scenario(json!({
            "seed": "r5224002", "active": AI, "turn": 9,
            "p1": { "hand": [HALF_TRUE, MENACE, VANILLA], "mana": MAX_MANA, "library": DECK },
            "p2": { "hand": ["core-011"], "library": DECK },
        }))
    }

    #[test]
    fn r5224002_a_beam_one_line_wide_still_plays_on_from_half_true_craft_a_card_past_its_discovers() {
        let s = craft_beside_units();
        let state = s.state();
        let craft = s.card(HALF_TRUE).id.clone();
        let held = ids(&state.players[AI].hand);
        let narrow = SearchBudget {
            beam_width: 1,
            ..AI_BUDGET
        };
        let lines = beam_search(state, AI, &budget_counter(), narrow, Prices::NONE);
        let keys = || {
            lines
                .iter()
                .map(|line| line.actions.iter().map(action_key).collect::<Vec<_>>())
                .collect::<Vec<_>>()
        };
        let plays_the_fused_card = |line: &Line| {
            matches!(line.actions.first(), Some(ActionBody::Play { instance_id, .. }) if *instance_id == craft)
                && line.actions.iter().skip(1).any(
                    |action| matches!(action, ActionBody::Play { instance_id, .. } if !held.contains(instance_id)),
                )
        };
        assert!(lines.iter().any(plays_the_fused_card), "{:?}", keys());
    }
}

/// R5419001, R5419002, R5419003: Half-True Craft a Card's line, each pick of its Discovers searched, left
/// steps to play what it makes; an answer that hands over its fused card is read at the better of holding and
/// playing.
mod each_pick_of_half_true_craft_a_card_is_searched_r5419001 {
    use super::*;

    fn craft_on(seed: &str) -> Scenario {
        register_cards();
        scenario(json!({
            "seed": seed, "active": AI, "turn": 9,
            "p1": { "hand": [HALF_TRUE, MENACE, VANILLA], "mana": MAX_MANA, "library": DECK },
            "p2": { "hand": ["core-011"], "library": DECK },
        }))
    }

    fn answers(state: &GameState) -> Vec<ActionBody> {
        let mut answers: Vec<ActionBody> = legal_actions(state, AI)
            .into_iter()
            .filter(|action| matches!(action, ActionBody::Answer { .. }))
            .collect();
        answers.sort_by_key(action_key);
        answers
    }

    fn added<'a>(before: &GameState, next: &'a GameState) -> &'a CardInstance {
        let held = ids(&before.players[AI].hand);
        next.players[AI]
            .hand
            .iter()
            .find(|card| !held.contains(&card.id))
            .expect("the fused card")
    }

    #[test]
    fn r5419001_a_beam_one_line_wide_tries_every_pick_of_half_true_craft_a_cards_first_discover() {
        let s = craft_on("r5224002");
        tries_every_first_pick(s.state(), &s.card(HALF_TRUE).id);
    }

    #[test]
    fn r9157000_every_pick_of_a_half_true_craft_a_card_with_a_card_fused_in_is_tried() {
        let mut s = craft_on("r5224002");
        let craft = s.fuse_in(HALF_TRUE, COIN);
        let asked = act(s.state(), AI, cast_of(&craft.id));
        let prompt = asked.pending.as_ref().expect("its first Discover");
        assert_eq!(
            prompt.resume.def_id, craft.def_id,
            "the prompt carries the fused id"
        );
        assert_ne!(craft.def_id, HALF_TRUE);
        assert_eq!(identity_of(&prompt.resume.def_id), HALF_TRUE);
        tries_every_first_pick(s.state(), &craft.id);
    }

    fn cast_of(craft: &str) -> ActionBody {
        json_as(json!({ "type": "play", "instanceId": craft }))
    }

    /// A beam one line wide searches past each answer of the first Discover of `craft`.
    fn tries_every_first_pick(state: &GameState, craft: &str) {
        let offered: IndexSet<String> = answers(&act(state, AI, cast_of(craft)))
            .iter()
            .map(action_key)
            .collect();
        assert_eq!(offered.len(), 3, "its first Discover offers three");
        let narrow = SearchBudget {
            beam_width: 1,
            ..AI_BUDGET
        };
        let lines = beam_search(state, AI, &budget_counter(), narrow, Prices::NONE);
        let tried: IndexSet<String> = lines
            .iter()
            .filter(|line| {
                matches!(line.actions.first(), Some(ActionBody::Play { instance_id, .. }) if instance_id == craft)
            })
            .filter_map(|line| match (line.actions.get(1), line.actions.get(2)) {
                (Some(first @ ActionBody::Answer { .. }), Some(ActionBody::Answer { .. })) => {
                    Some(action_key(first))
                }
                _ => None,
            })
            .collect();
        assert_eq!(
            tried,
            offered,
            "{:?}",
            lines
                .iter()
                .map(|line| line.actions.iter().map(action_key).collect::<Vec<_>>())
                .collect::<Vec<_>>()
        );
    }

    /// R5419003: on its Radiant face at a `max_depth` of 4, the cast and its three answers fill the line, so
    /// only steps the depth does not count leave it the fused card's play.
    #[test]
    fn r5419003_a_radiant_half_true_craft_a_cards_answers_leave_its_line_the_play_of_its_fused_card() {
        register_cards();
        let s = scenario(json!({
            "seed": "r5224002", "active": AI, "turn": 9,
            "p1": { "hand": [{ "def": HALF_TRUE, "radiant": true }, MENACE, VANILLA], "mana": MAX_MANA, "library": DECK },
            "p2": { "hand": ["core-011"], "library": DECK },
        }));
        let state = s.state();
        let craft = s.card(HALF_TRUE).id.clone();
        let held = ids(&state.players[AI].hand);
        let short = SearchBudget {
            max_depth: 4,
            ..AI_BUDGET
        };
        let lines = beam_search(state, AI, &budget_counter(), short, Prices::NONE);
        let plays_the_fused_card = |line: &Line| {
            matches!(line.actions.first(), Some(ActionBody::Play { instance_id, .. }) if *instance_id == craft)
                && line.actions.iter().skip(1).any(
                    |action| matches!(action, ActionBody::Play { instance_id, .. } if !held.contains(instance_id)),
                )
        };
        assert!(
            lines.iter().any(plays_the_fused_card),
            "{:?}",
            lines
                .iter()
                .map(|line| line.actions.iter().map(action_key).collect::<Vec<_>>())
                .collect::<Vec<_>>()
        );
    }

    /// An answer of Discover 2, what holding its fused card scores, and the better of that and playing it.
    type Scored = (ActionBody, f64, f64);

    /// Discover 2 on `seed` of the Craft a Card with `food` fused in, each answer scored as `best_auto_answer`
    /// scores it, or `None` if not three answers each fusing a card below its printed cost with a play.
    fn discover_2_on(seed: &str, food: Option<&str>) -> Option<(GameState, Vec<Scored>)> {
        let mut s = craft_on(seed);
        let craft = match food {
            Some(food) => s.fuse_in(HALF_TRUE, food).id,
            None => s.card(HALF_TRUE).id.clone(),
        };
        let cast = act(s.state(), AI, cast_of(&craft));
        let first = answers(&cast).into_iter().next()?;
        let second = act(&cast, AI, first);
        let mut scored = Vec::new();
        for answer in answers(&second) {
            let next = act(&second, AI, &answer);
            let held = evaluate(&next, AI, NextSwing::Seat, &AI_EVAL);
            let card = added(&second, &next);
            if play_cost(&next, card) >= printed_cost(&next, card) {
                return None;
            }
            let play = candidate_actions(&next, AI, Prices::NONE).into_iter().find(
                |action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == card.id),
            )?;
            let after = act(&next, AI, play);
            let played = if after
                .pending
                .as_ref()
                .is_some_and(|pending| pending.player_id == AI)
            {
                held
            } else {
                evaluate(&after, AI, NextSwing::Seat, &AI_EVAL)
            };
            scored.push((answer, held, held.max(played)));
        }
        (scored.len() == 3).then_some((second, scored))
    }

    /// The first of the highest by `pick`, as `best_auto_answer` keeps it.
    fn best_by(scored: &[Scored], pick: fn(&Scored) -> f64) -> ActionBody {
        scored
            .iter()
            .fold(None::<&Scored>, |best, entry| match best {
                Some(kept) if pick(entry) <= pick(kept) => Some(kept),
                _ => Some(entry),
            })
            .map(|entry| entry.0.clone())
            .expect("an answer")
    }

    /// #848: searched, not pinned, since the pool probe's rotation (R380) moves every Discover.
    #[test]
    fn r5419002_an_auto_answer_takes_the_discover_whose_fused_card_plays_best() {
        takes_the_discover_that_plays_best(None);
    }

    #[test]
    fn r9157000_an_auto_answer_plays_a_fused_half_true_craft_a_cards_card() {
        takes_the_discover_that_plays_best(Some(COIN));
    }

    fn takes_the_discover_that_plays_best(food: Option<&str>) {
        let seed = seed_where("r5419002", |seed| {
            discover_2_on(seed, food).is_some_and(|(_, scored)| {
                action_key(&best_by(&scored, |entry| entry.1))
                    != action_key(&best_by(&scored, |entry| entry.2))
            })
        });
        let (second, scored) = discover_2_on(&seed, food).expect("the searched deal");
        let best = best_by(&scored, |entry| entry.2);
        let expected = self_def_ids(Some(&second), &added(&second, &act(&second, AI, &best)).def_id);
        let (reached, _) =
            own_prompt_answered(&second, AI, &budget_counter(), Prices::NONE).expect("its Discover answered");
        let fused = added(&second, &reached);
        assert_eq!(
            self_def_ids(Some(&reached), &fused.def_id),
            expected,
            "{seed}: {scored:?}"
        );
    }
}

/// R5419001, R5419003: the room past the beam's width and the free steps go to the answers of a listed card's
/// own prompts alone. Core #99 Craft a Card is not listed: cast for (0) after Overclock to Infinity, its
/// Discovers' answers are steps of a discount line like any other.
mod answers_of_a_card_not_listed_r5419001 {
    use super::*;

    const CRAFT: &str = "core-099";

    fn overclock_beside_craft() -> Scenario {
        register_cards();
        scenario(json!({
            "seed": "r5419001", "active": AI, "turn": 9,
            "p1": { "hand": [{ "def": OVERCLOCK, "radiant": true }, CRAFT], "mana": 4, "library": DECK },
            "p2": { "hand": ["core-011"], "library": DECK },
        }))
    }

    fn crafts_after_overclock(line: &Line, overclock: &str, craft: &str) -> bool {
        matches!(line.actions.first(), Some(ActionBody::Play { instance_id, .. }) if instance_id == overclock)
            && matches!(line.actions.get(1), Some(ActionBody::Play { instance_id, .. }) if instance_id == craft)
    }

    fn keys(lines: &[Line]) -> Vec<Vec<String>> {
        lines
            .iter()
            .map(|line| line.actions.iter().map(action_key).collect())
            .collect()
    }

    #[test]
    fn r5419001_a_discount_line_keeps_no_room_past_the_width_for_the_answers_of_a_card_not_listed() {
        let s = overclock_beside_craft();
        let state = s.state();
        let overclock = s.card(OVERCLOCK).id.clone();
        let craft = s.card(CRAFT).id.clone();
        let discounted = act(
            state,
            AI,
            json_as::<ActionBody>(json!({ "type": "play", "instanceId": overclock })),
        );
        let cast = act(
            &discounted,
            AI,
            json_as::<ActionBody>(json!({ "type": "play", "instanceId": craft })),
        );
        let offered = legal_actions(&cast, AI)
            .into_iter()
            .filter(|action| matches!(action, ActionBody::Answer { .. }))
            .count();
        assert_eq!(offered, 3, "its first Discover offers three");
        let narrow = SearchBudget {
            beam_width: 1,
            ..AI_BUDGET
        };
        let lines = beam_search(state, AI, &budget_counter(), narrow, Prices::NONE);
        let tried: IndexSet<String> = lines
            .iter()
            .filter(|line| crafts_after_overclock(line, &overclock, &craft))
            .filter_map(|line| match (line.actions.get(2), line.actions.get(3)) {
                (Some(first @ ActionBody::Answer { .. }), Some(ActionBody::Answer { .. })) => {
                    Some(action_key(first))
                }
                _ => None,
            })
            .collect();
        let kept = narrow.beam_width + AI_SEARCH.discount_lines as usize;
        assert!(
            !tried.is_empty() && tried.len() <= kept,
            "{tried:?} of {offered}: {:?}",
            keys(&lines)
        );
    }

    #[test]
    fn r5419003_a_discount_lines_answers_of_a_card_not_listed_take_no_free_step() {
        let s = overclock_beside_craft();
        let state = s.state();
        let overclock = s.card(OVERCLOCK).id.clone();
        let craft = s.card(CRAFT).id.clone();
        let short = SearchBudget {
            max_depth: 3,
            ..AI_BUDGET
        };
        let lines = beam_search(state, AI, &budget_counter(), short, Prices::NONE);
        assert!(
            lines
                .iter()
                .any(|line| crafts_after_overclock(line, &overclock, &craft)
                    && matches!(line.actions.get(2), Some(ActionBody::Answer { .. }))),
            "a line answers Craft a Card's first Discover after the Overclock: {:?}",
            keys(&lines)
        );
        assert!(
            lines.iter().all(|line| line.actions.len() <= short.max_depth),
            "every line stops at max_depth: {:?}",
            keys(&lines)
        );
    }
}

/// R5679001: the beam keeps a Miner's line (S++ #13, #16) until its use and the Resource it brings are tried.
mod a_miner_is_kept_for_its_use_r5679001 {
    use super::*;

    const PRECISION: &str = "stinkyscapeplusplus-013";
    const STRIP: &str = "stinkyscapeplusplus-016";

    /// A one-line beam's lines at 4 crystals, and whether one plays `miner`, then a Resource its use brought;
    /// `food` is fused into `miner` first.
    fn plays_on_from(miner: &str, food: Option<&str>) -> (bool, Vec<Vec<String>>) {
        register_cards();
        let mut s = scenario(json!({
            "seed": "r5679001", "active": AI, "turn": 9,
            "p1": { "hand": [miner, MENACE, VANILLA], "mana": 4, "library": DECK },
            "p2": { "hand": ["core-011"], "library": DECK },
        }));
        let played = match food {
            Some(food) => s.fuse_in(miner, food).id,
            None => s.card(miner).id.clone(),
        };
        let state = s.state();
        let held = ids(&state.players[AI].hand);
        let narrow = SearchBudget {
            beam_width: 1,
            ..AI_BUDGET
        };
        let lines = beam_search(state, AI, &budget_counter(), narrow, Prices::NONE);
        let uses_its_pick = lines.iter().any(|line| {
            matches!(line.actions.first(), Some(ActionBody::Play { instance_id, .. }) if *instance_id == played)
                && line.actions.iter().skip(1).any(
                    |action| matches!(action, ActionBody::Play { instance_id, .. } if !held.contains(instance_id)),
                )
        });
        let keys = lines
            .iter()
            .map(|line| line.actions.iter().map(action_key).collect::<Vec<_>>())
            .collect();
        (uses_its_pick, keys)
    }

    #[test]
    fn r5679001_a_beam_one_line_wide_plays_a_precision_miners_pick_past_its_discover() {
        let (uses_its_pick, keys) = plays_on_from(PRECISION, None);
        assert!(uses_its_pick, "{keys:?}");
    }

    #[test]
    fn r9157000_a_beam_one_line_wide_plays_a_precision_miners_pick_with_a_card_fused_in() {
        let (uses_its_pick, keys) = plays_on_from(PRECISION, Some(COIN));
        assert!(uses_its_pick, "{keys:?}");
    }

    #[test]
    fn r5679001_a_beam_one_line_wide_plays_a_resource_a_strip_miner_gained() {
        let (uses_its_pick, keys) = plays_on_from(STRIP, None);
        assert!(uses_its_pick, "{keys:?}");
    }
}

/// R6340000: the beam keeps a Mineral Launcher's line (S++ #5) until its use is tried.
mod a_mineral_launcher_is_kept_for_its_use_r6340000 {
    use super::*;

    const LAUNCHER: &str = "stinkyscapeplusplus-005";

    fn board(hand: Value, mana: i32) -> Scenario {
        register_cards();
        scenario(json!({
            "seed": "r6340000", "active": AI, "turn": 9,
            "p1": { "hand": hand, "mana": mana, "library": DECK, "field": [VANILLA, VANILLA] },
            "p2": { "hand": ["core-011"], "library": DECK, "field": [VANILLA] },
        }))
    }

    /// A one-line beam's lines, and whether one plays the Launcher, `food` fused into it, and then uses it.
    fn plays_and_uses(hand: Value, food: Option<&str>) -> (bool, Vec<Vec<String>>) {
        let mut s = board(hand, 4);
        let launcher = match food {
            Some(food) => s.fuse_in(LAUNCHER, food).id,
            None => s.card(LAUNCHER).id.clone(),
        };
        let narrow = SearchBudget {
            beam_width: 1,
            ..AI_BUDGET
        };
        let lines = beam_search(s.state(), AI, &budget_counter(), narrow, Prices::NONE);
        let uses = lines.iter().any(|line| {
            matches!(line.actions.first(), Some(ActionBody::Play { instance_id, .. }) if *instance_id == launcher)
                && line.actions.iter().skip(1).any(
                    |action| matches!(action, ActionBody::Activate { instance_id, .. } if *instance_id == launcher),
                )
        });
        let keys = lines
            .iter()
            .map(|line| line.actions.iter().map(action_key).collect::<Vec<_>>())
            .collect();
        (uses, keys)
    }

    #[test]
    fn r6340000_the_ai_plays_a_mineral_launcher_and_uses_it_the_turn_it_lands() {
        let s = board(json!([LAUNCHER, MENACE]), 2);
        let launcher = s.card(LAUNCHER).id.clone();
        for cursor in 0..4 {
            let turn = play_ai_turn(
                s.state(),
                AI,
                &mut AiOptions::with_budget(create_rng("r6340000", cursor), AI_BUDGET),
            );
            let did = |want_play: bool| {
                turn.decisions.iter().any(|decision| match &decision.action {
                    ActionBody::Play { instance_id, .. } => want_play && *instance_id == launcher,
                    ActionBody::Activate { instance_id, .. } => !want_play && *instance_id == launcher,
                    _ => false,
                })
            };
            assert!(
                did(true) && did(false),
                "cursor {cursor}: the AI plays the Launcher and fires it: {}",
                trace(&turn)
            );
        }
    }

    #[test]
    fn r6340000_a_beam_one_line_wide_plays_a_mineral_launcher_and_uses_it() {
        let (uses, keys) = plays_and_uses(json!([LAUNCHER, MENACE, VANILLA]), None);
        assert!(uses, "{keys:?}");
    }

    #[test]
    fn r9157000_a_beam_one_line_wide_uses_a_mineral_launcher_with_a_card_fused_in() {
        let (uses, keys) = plays_and_uses(json!([LAUNCHER, MENACE, VANILLA]), Some(COIN));
        assert!(uses, "{keys:?}");
    }
}

/// R6402000: the beam keeps a resource Miner's line (S++ #15, #17, #18) until its use and the Resource it
/// brings are tried, as R5679001's does for #13 and #16.
mod a_resource_miner_is_kept_for_its_use_r6402000 {
    use super::*;

    const STRIP_MK4: &str = "stinkyscapeplusplus-015";
    const ICE_MK4: &str = "stinkyscapeplusplus-017";
    const ICE_MK5: &str = "stinkyscapeplusplus-018";

    /// A one-line beam's lines at 4 crystals beside the Menace and the 4/4, and whether one plays `miner`
    /// (on its Radiant face when `radiant`), then a Resource its use brought;
    /// `food` is fused into `miner` first.
    fn plays_on_from(miner: &str, radiant: bool) -> (bool, Vec<Vec<String>>) {
        register_cards();
        let s = scenario(json!({
            "seed": "r6402000", "active": AI, "turn": 9,
            "p1": { "hand": [{ "def": miner, "radiant": radiant }, MENACE, VANILLA], "mana": 4, "library": DECK },
            "p2": { "hand": ["core-011"], "library": DECK },
        }));
        let state = s.state();
        let played = s.card(miner).id.clone();
        let held = ids(&state.players[AI].hand);
        let narrow = SearchBudget {
            beam_width: 1,
            ..AI_BUDGET
        };
        let lines = beam_search(state, AI, &budget_counter(), narrow, Prices::NONE);
        let uses_its_gain = lines.iter().any(|line| {
            matches!(line.actions.first(), Some(ActionBody::Play { instance_id, .. }) if *instance_id == played)
                && line.actions.iter().skip(1).any(
                    |action| matches!(action, ActionBody::Play { instance_id, .. } if !held.contains(instance_id)),
                )
        });
        let keys = lines
            .iter()
            .map(|line| line.actions.iter().map(action_key).collect::<Vec<_>>())
            .collect();
        (uses_its_gain, keys)
    }

    #[test]
    fn r6402000_a_beam_one_line_wide_plays_a_resource_a_strip_miner_mk4_gained() {
        let (uses_its_gain, keys) = plays_on_from(STRIP_MK4, false);
        assert!(uses_its_gain, "{keys:?}");
    }

    #[test]
    fn r6402000_a_beam_one_line_wide_plays_a_resource_an_ice_miner_mk4_gained() {
        let (uses_its_gain, keys) = plays_on_from(ICE_MK4, false);
        assert!(uses_its_gain, "{keys:?}");
    }

    #[test]
    fn r6402000_a_beam_one_line_wide_plays_a_resource_an_ice_miner_mk5_gained() {
        let (uses_its_gain, keys) = plays_on_from(ICE_MK5, false);
        assert!(uses_its_gain, "{keys:?}");
    }

    #[test]
    fn r6402000_a_beam_one_line_wide_plays_a_resource_a_radiant_ice_miner_mk5_gained() {
        let (uses_its_gain, keys) = plays_on_from(ICE_MK5, true);
        assert!(uses_its_gain, "{keys:?}");
    }
}

/// R6420000: the beam keeps a Starpiece Assembler's line (S++ #1, #2) until its use is tried.
mod a_starpiece_assembler_is_kept_for_its_use_r6420000 {
    use super::*;

    const MK3: &str = "stinkyscapeplusplus-001";
    const MK4: &str = "stinkyscapeplusplus-002";
    /// (1) 1/1: most (1) pieces kill it, and placed on the field its Cry does not fire.
    const GARY: &str = "core-004";

    /// A one-line beam's lines at 4 crystals against a 1/1, and whether one plays the Assembler `def` on
    /// the face `radiant` and then uses it. The seat has no unit of its own to kill the 1/1 first and leave
    /// the Activate no target.
    fn plays_and_uses(def: &str, radiant: bool) -> (bool, Vec<Vec<String>>) {
        register_cards();
        let s = scenario(json!({
            "seed": "r6420000", "active": AI, "turn": 9,
            "p1": { "hand": [{ "def": def, "radiant": radiant }, MENACE, VANILLA], "mana": 4, "library": DECK },
            "p2": { "hand": ["core-011"], "library": DECK, "field": [GARY] },
        }));
        let played = s.card(def).id.clone();
        assert_eq!(s.card(def).radiant, radiant);
        let narrow = SearchBudget {
            beam_width: 1,
            ..AI_BUDGET
        };
        let lines = beam_search(s.state(), AI, &budget_counter(), narrow, Prices::NONE);
        let uses = lines.iter().any(|line| {
            matches!(line.actions.first(), Some(ActionBody::Play { instance_id, .. }) if *instance_id == played)
                && line.actions.iter().skip(1).any(
                    |action| matches!(action, ActionBody::Activate { instance_id, .. } if *instance_id == played),
                )
        });
        let keys = lines
            .iter()
            .map(|line| line.actions.iter().map(action_key).collect::<Vec<_>>())
            .collect();
        (uses, keys)
    }

    #[test]
    fn r6420000_a_beam_one_line_wide_plays_a_starpiece_assembler_mk3_and_uses_it() {
        let (uses, keys) = plays_and_uses(MK3, false);
        assert!(uses, "{keys:?}");
    }

    #[test]
    fn r6420000_a_beam_one_line_wide_plays_a_radiant_starpiece_assembler_mk3_and_uses_it() {
        let (uses, keys) = plays_and_uses(MK3, true);
        assert!(uses, "{keys:?}");
    }

    #[test]
    fn r6420000_a_beam_one_line_wide_plays_a_starpiece_assembler_mk4_and_uses_it() {
        let (uses, keys) = plays_and_uses(MK4, false);
        assert!(uses, "{keys:?}");
    }
}

/// R6495000: the beam keeps a Laser Drill's (S+ #53) and an Above Sky Hangar's (S++ #36) line until its use
/// is tried.
mod a_laser_drill_and_an_above_sky_hangar_are_kept_for_their_use_r6495000 {
    use super::*;

    /// (5) GIGA Field Spell: "Activate: Add three random Minerals (that cost (0)) or Resources to your hand".
    const LASER_DRILL: &str = "stinkyscapeplus-053";
    /// (5) 1/6: "Activate: summon a Radi and trigger its Cry".
    const HANGAR: &str = "stinkyscapeplusplus-036";

    /// A one-line beam's lines at 5 crystals, and whether one plays `def` on the face `radiant` and then uses
    /// it. The seat's rows are empty: a Unit of its own could block every four-zone fit of the GIGA Drill,
    /// and the Hangar's use needs an open unit zone for the Radi (R5966000).
    fn plays_and_uses(def: &str, radiant: bool) -> (bool, Vec<Vec<String>>) {
        register_cards();
        let s = scenario(json!({
            "seed": "r6495000", "active": AI, "turn": 9,
            "p1": { "hand": [{ "def": def, "radiant": radiant }, MENACE, VANILLA], "mana": MAX_MANA, "library": DECK },
            "p2": { "hand": ["core-011"], "library": DECK },
        }));
        let played = s.card(def).id.clone();
        assert_eq!(s.card(def).radiant, radiant);
        let narrow = SearchBudget {
            beam_width: 1,
            ..AI_BUDGET
        };
        let lines = beam_search(s.state(), AI, &budget_counter(), narrow, Prices::NONE);
        let uses = lines.iter().any(|line| {
            matches!(line.actions.first(), Some(ActionBody::Play { instance_id, .. }) if *instance_id == played)
                && line.actions.iter().skip(1).any(
                    |action| matches!(action, ActionBody::Activate { instance_id, .. } if *instance_id == played),
                )
        });
        let keys = lines
            .iter()
            .map(|line| line.actions.iter().map(action_key).collect::<Vec<_>>())
            .collect();
        (uses, keys)
    }

    #[test]
    fn r6495000_a_beam_one_line_wide_plays_a_laser_drill_and_uses_it() {
        let (uses, keys) = plays_and_uses(LASER_DRILL, false);
        assert!(uses, "{keys:?}");
    }

    #[test]
    fn r6495000_a_beam_one_line_wide_plays_a_radiant_laser_drill_and_uses_it() {
        let (uses, keys) = plays_and_uses(LASER_DRILL, true);
        assert!(uses, "{keys:?}");
    }

    #[test]
    fn r6495000_a_beam_one_line_wide_plays_an_above_sky_hangar_and_uses_it() {
        let (uses, keys) = plays_and_uses(HANGAR, false);
        assert!(uses, "{keys:?}");
    }

    #[test]
    fn r6495000_a_beam_one_line_wide_plays_a_radiant_above_sky_hangar_and_uses_it() {
        let (uses, keys) = plays_and_uses(HANGAR, true);
        assert!(uses, "{keys:?}");
    }
}

/// R7036000: a Unit whose Cry or Aura cheapens the seat's held cards (C #2, C #6, IA #18, #58, #187, #237,
/// FvH #153, #156) is a discount card, so its line is kept past the width until the card it cheapened is
/// played, though a play that adds a bigger unit outranks it a step in. Each scene affords the Menace or the
/// Unit and the cheapened card, never the Menace or the cheapened card at its full price after the Unit.
mod a_discount_unit_is_kept_for_what_it_cheapened_r7036000 {
    use super::*;

    const TRICKSTER: &str = "classic-002"; // (1) 2/1, Cry: your next Trap costs (2) less
    const CRACKER: &str = "classic-006"; // (2) 3/6 Cloaked, Aura: your Traps cost (2) less
    const ENGINEER: &str = "infiniteassault-018"; // (2) 2/4, Aura: your Created cards cost (1) less, not below (1)
    const PLAGIARIZED_ENGINEER: &str = "felinorsvshumans-156"; // (1) 2/4, the same Aura
    const CORE: &str = "infiniteassault-058"; // (2) 1/5, Aura: your Spells cost (1) less
    const PLAGIARIZED_CORE: &str = "felinorsvshumans-153"; // (2) 1/5, the same Aura
    const FINE_TUNER: &str = "infiniteassault-187"; // (2) 3/4, Aura: your cards from the opponent's deck cost (1) less
    const RUNAWAY: &str = "infiniteassault-237"; // (4) 10/10 Charge, Aura: your cards cost (1) less
    const FUSER: &str = "core-085"; // (3) Trap
    const TWINS: &str = "core-012"; // (2) Unit 3/4, Cry: summon a copy of this
    const PIERCER: &str = "core-070"; // (2) Spell, Pierce, deal 2 damage and more

    /// The AI holds `granter`, the Menace and `payoff` at `mana` crystals.
    fn holding(granter: &str, payoff: Value, mana: i32) -> Scenario {
        register_cards();
        scenario(json!({
            "seed": "r7036000", "active": AI, "turn": 9,
            "p1": { "hand": [granter, MENACE, payoff], "mana": mana, "library": DECK },
            "p2": { "hand": ["core-011"], "library": DECK },
        }))
    }

    /// The held card at `index` of the AI's hand.
    pub(super) fn held(s: &Scenario, index: usize) -> String {
        s.state().players[AI].hand[index].id.clone()
    }

    /// Whether a one-line beam keeps a line that opens with the face-up play of the AI's first hand card and
    /// plays `payoff` later, and every line's keys.
    pub(super) fn plays_on_to(s: &Scenario, payoff: &str) -> (bool, Vec<Vec<String>>) {
        let granter = held(s, 0);
        let narrow = SearchBudget {
            beam_width: 1,
            ..AI_BUDGET
        };
        let lines = beam_search(s.state(), AI, &budget_counter(), narrow, Prices::NONE);
        let kept =
            lines.iter().any(|line| {
                matches!(
                    line.actions.first(),
                    Some(ActionBody::Play { instance_id, face_down: None, .. }) if *instance_id == granter
                ) && line.actions.iter().skip(1).any(
                    |action| matches!(action, ActionBody::Play { instance_id, .. } if instance_id == payoff),
                )
            });
        let keys = lines
            .iter()
            .map(|line| line.actions.iter().map(action_key).collect::<Vec<_>>())
            .collect();
        (kept, keys)
    }

    /// The granter and a (3) Trap at 3 crystals: the Trap at (1) after it.
    fn sets_the_trap_after(granter: &str) -> (bool, Vec<Vec<String>>) {
        let s = holding(granter, json!(FUSER), 3);
        plays_on_to(&s, &held(&s, 2))
    }

    /// The granter and a Created (2) Unit at 3 crystals: the Unit at (1) after it.
    fn plays_the_created_card_after(granter: &str) -> (bool, Vec<Vec<String>>) {
        let s = holding(granter, json!({ "def": TWINS, "created": true }), 3);
        plays_on_to(&s, &held(&s, 2))
    }

    /// The granter and a (2) Spell at 3 crystals: the Spell at (1) after it.
    fn casts_the_spell_after(granter: &str) -> (bool, Vec<Vec<String>>) {
        let s = holding(granter, json!(PIERCER), 3);
        plays_on_to(&s, &held(&s, 2))
    }

    #[test]
    fn r7036000_a_beam_one_line_wide_sets_a_trap_the_tricksters_cry_cheapened() {
        let (kept, keys) = sets_the_trap_after(TRICKSTER);
        assert!(kept, "{keys:?}");
    }

    #[test]
    fn r7036000_a_beam_one_line_wide_sets_a_trap_a_face_up_cloaked_toe_cracker_cheapened() {
        let (kept, keys) = sets_the_trap_after(CRACKER);
        assert!(kept, "{keys:?}");
    }

    #[test]
    fn r7036000_a_beam_one_line_wide_plays_a_created_card_a_prompt_engineer_cheapened() {
        let (kept, keys) = plays_the_created_card_after(ENGINEER);
        assert!(kept, "{keys:?}");
    }

    #[test]
    fn r7036000_a_beam_one_line_wide_plays_a_created_card_a_plagiarized_prompt_engineer_cheapened() {
        let (kept, keys) = plays_the_created_card_after(PLAGIARIZED_ENGINEER);
        assert!(kept, "{keys:?}");
    }

    #[test]
    fn r7036000_a_beam_one_line_wide_casts_a_spell_an_overclocked_core_cheapened() {
        let (kept, keys) = casts_the_spell_after(CORE);
        assert!(kept, "{keys:?}");
    }

    #[test]
    fn r7036000_a_beam_one_line_wide_casts_a_spell_a_plagiarized_overclocked_core_cheapened() {
        let (kept, keys) = casts_the_spell_after(PLAGIARIZED_CORE);
        assert!(kept, "{keys:?}");
    }

    #[test]
    fn r7036000_a_beam_one_line_wide_plays_a_stolen_card_a_fine_tuner_cheapened() {
        let mut s = holding(FINE_TUNER, json!(TWINS), 3);
        // A stolen card started in the opponent's deck (R4592002).
        let stolen = &mut s.state_mut().players[AI].hand[2];
        stolen.created = None;
        stolen.started_in = Some(PlayerId::P2);
        let (kept, keys) = plays_on_to(&s, &held(&s, 2));
        assert!(kept, "{keys:?}");
    }

    /// A 10/10 Charge outranks the Menace a step in, so the Radiant Menace (18/18) stands beside it: at 4
    /// crystals, the Runaway then the 4/4 at (0).
    #[test]
    fn r7036000_a_beam_one_line_wide_plays_a_card_a_thermal_runaway_cheapened() {
        register_cards();
        let s = scenario(json!({
            "seed": "r7036000", "active": AI, "turn": 9,
            "p1": { "hand": [RUNAWAY, { "def": MENACE, "radiant": true }, VANILLA], "mana": 4, "library": DECK },
            "p2": { "hand": ["core-011"], "library": DECK },
        }));
        let (kept, keys) = plays_on_to(&s, &held(&s, 2));
        assert!(kept, "{keys:?}");
    }
}

/// R8152000: FvH #92 KY's Patented Log 2 Utility, a (2) Field Spell whose Aura counts costs as their binary
/// digits (base: every card's, and every card's Attack and Health; Radiant: its controller's costs only).
mod a_log_2_utility_is_kept_for_what_it_cheapened_r8152000 {
    use super::a_discount_unit_is_kept_for_what_it_cheapened_r7036000::{held, plays_on_to};
    use super::*;

    const UTILITY: &str = "felinorsvshumans-092";

    /// The Utility on `radiant`'s face, the Menace and the 4/4 at 4 crystals: the Menace at (2) after it.
    fn plays_the_menace_after(radiant: bool) -> (bool, Vec<Vec<String>>) {
        register_cards();
        let s = scenario(json!({
            "seed": "r8152000", "active": AI, "turn": 9,
            "p1": { "hand": [{ "def": UTILITY, "radiant": radiant }, MENACE, VANILLA], "mana": 4, "library": DECK },
            "p2": { "hand": ["core-011"], "library": DECK },
        }));
        plays_on_to(&s, &held(&s, 1))
    }

    #[test]
    fn r8152000_a_beam_one_line_wide_plays_the_menace_a_log_2_utility_cheapened() {
        let (kept, keys) = plays_the_menace_after(false);
        assert!(kept, "{keys:?}");
    }

    #[test]
    fn r8152000_a_beam_one_line_wide_plays_the_menace_a_radiant_log_2_utility_cheapened() {
        let (kept, keys) = plays_the_menace_after(true);
        assert!(kept, "{keys:?}");
    }

    /// Base face beside its own Radiant Menace (18/18, 5/5 under it) and a (4) 7/7 at 5 crystals: the Utility
    /// then the 7/7 at (3) shrinks both, so the AI plays the 7/7 alone.
    #[test]
    fn r8152000_the_ai_keeps_a_log_2_utility_that_would_shrink_its_own_board() {
        register_cards();
        let s = scenario(json!({
            "seed": "r8152000", "active": AI, "turn": 9,
            "p1": {
                "hand": [UTILITY, "stand-in (4) 7/7"], "mana": 5, "library": DECK,
                "field": [{ "def": MENACE, "radiant": true, "lane": 1 }],
            },
            "p2": { "hand": ["core-011"], "library": DECK },
        }));
        let utility = held(&s, 0);
        for cursor in 0..3 {
            let mut options = AiOptions::with_budget(create_rng("r8152000-decide", cursor), AI_BUDGET);
            let decision = decide(s.state(), AI, &mut options).expect("a decision");
            let keys: Vec<String> = decision.line.iter().map(action_key).collect();
            assert!(
                !decision.line.iter().any(
                    |action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == utility)
                ),
                "{keys:?}"
            );
        }
    }
}

/// R8001000: VG #108's line is kept until its Rush is spent.
mod war_treads_is_kept_for_its_use_r8001000 {
    use super::*;

    const WAR_TREADS: &str = "vainglorious-108";
    const FRAIL: &str = "stand-in (3) 9/4";

    /// Whether a one-line beam plays, uses and then attacks; and its lines.
    fn plays_uses_and_attacks(radiant: bool) -> (bool, Vec<Vec<String>>) {
        register_cards();
        let s = scenario(json!({
            "seed": "r8001000", "active": AI, "turn": 9,
            "p1": { "hand": [{ "def": WAR_TREADS, "radiant": radiant }, MENACE, VANILLA], "mana": 4, "library": DECK },
            "p2": { "hand": ["core-011"], "library": DECK, "field": [FRAIL] },
        }));
        let treads = s.card(WAR_TREADS).id.clone();
        assert_eq!(s.card(WAR_TREADS).radiant, radiant);
        let narrow = SearchBudget {
            beam_width: 1,
            ..AI_BUDGET
        };
        let lines = beam_search(s.state(), AI, &budget_counter(), narrow, Prices::NONE);
        let uses = lines.iter().any(|line| {
            let played = line.actions.iter().position(
                |action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == treads),
            );
            let used = line.actions.iter().position(
                |action| matches!(action, ActionBody::Activate { instance_id, .. } if *instance_id == treads),
            );
            let attacked = line
                .actions
                .iter()
                .rposition(|action| matches!(action, ActionBody::Attack { .. }));
            played.is_some() && played < used && used < attacked
        });
        let keys = lines
            .iter()
            .map(|line| line.actions.iter().map(action_key).collect::<Vec<_>>())
            .collect();
        (uses, keys)
    }

    #[test]
    fn r8001000_a_beam_one_line_wide_plays_war_treads_and_uses_it() {
        let (uses, keys) = plays_uses_and_attacks(false);
        assert!(uses, "{keys:?}");
    }

    #[test]
    fn r8001000_a_beam_one_line_wide_plays_a_radiant_war_treads_and_uses_it() {
        let (uses, keys) = plays_uses_and_attacks(true);
        assert!(uses, "{keys:?}");
    }
}
