//! The Meditative+ set (issue #1173) meets the AI (issue #1186): its health price (R1180004), declared
//! modes (R1185004) and two prices (R1181001, R1181002) need nothing new, since `legal_actions` lists
//! every play. Supply Drop's countdown is a payoff and a threat past the reply (#1995), and several at once
//! each count by their own wait (R8980000).

use std::cell::Cell;

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, act, budget_counter, is_legal, register_cards, scenario};

const WONDROUS_WAND: &str = "meditativeplus-003";
const SUPPLY_DROP: &str = "meditativeplus-004";
const BLOODBLOOM: &str = "meditativeplus-006";
const GARDEN: &str = "meditativeplus-022";
const BOB: &str = "meditativeplus-024";
/// Core #35 Lunar Eclipse: (1) Spell, "Deal 3 damage" to a target.
const ECLIPSE: &str = "core-035";
/// Core #8 Mr. Vanilla, the filler.
const VANILLA: &str = "core-008";
/// Bob's declared modes (R81).
const BOB_MODES: [&str; 4] = ["freeze", "take", "discover", "copies"];
const TAKE: &str = "take";

fn library() -> Value {
    json!([VANILLA, VANILLA, VANILLA, VANILLA, VANILLA, VANILLA])
}

fn decide_at(state: &GameState, seed: &str) -> Decision {
    decide(state, AI, &mut AiOptions::new(create_rng(seed, 0))).expect("the AI acts")
}

fn in_hand(state: &GameState, def_id: &str) -> String {
    state.players[AI]
        .hand
        .iter()
        .find(|card| card.def_id == def_id)
        .map(|card| card.id.clone())
        .expect("the card is in the AI's hand")
}

fn priced_plays(state: &GameState, card: &str) -> Vec<(Vec<String>, Option<bool>)> {
    let mut plays: Vec<(Vec<String>, Option<bool>)> = candidate_actions(state, AI, Prices::NONE)
        .into_iter()
        .filter_map(|action| match action {
            ActionBody::Play {
                instance_id,
                modes,
                embiggen,
                ..
            } if instance_id == card => Some((modes.unwrap_or_default(), embiggen)),
            _ => None,
        })
        .collect();
    plays.sort();
    plays.dedup();
    plays
}

fn priced(mode: Option<&str>, embiggen: Option<bool>) -> (Vec<String>, Option<bool>) {
    (
        mode.map(|mode| vec![mode.to_string()]).unwrap_or_default(),
        embiggen,
    )
}

/// The AI holds Bloodbloom and Lunar Eclipse with no mana, at `health`, against a hero at `enemy_health`.
fn priced_in_health(seed: &str, health: i32, enemy_health: i32) -> (GameState, String) {
    register_cards();
    let mut s = scenario(json!({
        "seed": seed,
        "p1": { "hand": [BLOODBLOOM, ECLIPSE], "mana": 0, "health": health, "library": library() },
        "p2": { "hand": [VANILLA], "health": enemy_health, "library": library() },
    }));
    s.play(BLOODBLOOM, json!({}));
    let state = s.state().clone();
    let eclipse = in_hand(&state, ECLIPSE);
    assert_eq!(state.players[AI].mana.current, 0);
    assert!(
        legal_actions(&state, AI)
            .iter()
            .any(|action| is_play_of(action, &eclipse)),
        "only the health affords the Eclipse"
    );
    (state, eclipse)
}

#[test]
fn r1180004_the_ai_pays_health_for_a_lethal_spell_with_no_mana_left() {
    let (state, eclipse) = priced_in_health("ai-health-price-lethal", 30, 3);
    let decision = decide_at(&state, "ai-health-price-lethal");
    assert!(is_legal(&state, AI, &decision.action));
    assert!(
        matches!(
            &decision.action,
            ActionBody::Play { instance_id, targets: Some(targets), .. }
                if *instance_id == eclipse && targets.as_slice() == [Selection::Hero { player: HUMAN }]
        ),
        "the Eclipse at the enemy hero: {:?}",
        decision.action
    );
    let after = act(&state, AI, &decision.action);
    assert_eq!(after.players[AI].hero.health, 27, "3 times its cost, in health");
    assert_eq!(after.players[AI].mana.current, 0);
    assert_eq!(after.result.map(|result| result.winner), Some(Winner::P1));
}

#[test]
fn r1180004_the_ai_never_pays_its_last_health_for_a_spell() {
    let (state, eclipse) = priced_in_health("ai-health-price-last", 3, 30);
    let decision = decide_at(&state, "ai-health-price-last");
    assert!(is_legal(&state, AI, &decision.action));
    assert!(
        !is_play_of(&decision.action, &eclipse),
        "the Eclipse would pay the AI's last 3 health: {:?}",
        decision.action
    );
}

fn bob_game(seed: &str, radiant: bool, enemy_field: Value) -> Scenario {
    register_cards();
    scenario(json!({
        "seed": seed,
        "p1": { "hand": [{ "def": BOB, "radiant": radiant }, VANILLA], "library": library() },
        "p2": { "hand": [VANILLA], "field": enemy_field, "library": library() },
    }))
}

fn bob_plays(state: &GameState) -> Vec<(Vec<String>, Vec<Selection>)> {
    let bob = in_hand(state, BOB);
    candidate_actions(state, AI, Prices::NONE)
        .into_iter()
        .filter_map(|action| match action {
            ActionBody::Play {
                instance_id,
                modes,
                targets,
                ..
            } if instance_id == bob => Some((modes.unwrap_or_default(), targets.unwrap_or_default())),
            _ => None,
        })
        .collect()
}

#[test]
fn r1185004_the_ai_weighs_bobs_four_modes_as_four_plays_the_take_with_its_target() {
    let s = bob_game("ai-bob-modes", false, json!([{ "def": VANILLA, "lane": 2 }]));
    let enemy = s.unit(HUMAN, 2).expect("the enemy Unit").id;
    let state = s.state().clone();
    let plays = bob_plays(&state);
    for mode in BOB_MODES {
        assert!(
            plays.iter().any(|(modes, _)| *modes == [mode]),
            "{mode}: {plays:?}"
        );
    }
    let take = [Selection::Instance { instance_id: enemy }];
    assert!(
        plays
            .iter()
            .all(|(modes, targets)| (*modes == [TAKE]) == (*targets == take)),
        "the take, and it alone, declares the enemy Unit: {plays:?}"
    );
    let decision = decide_at(&state, "ai-bob-modes");
    assert!(is_legal(&state, AI, &decision.action));
}

#[test]
fn r1185004_with_no_enemy_unit_the_ai_is_offered_no_take() {
    let s = bob_game("ai-bob-no-take", false, json!([]));
    let state = s.state().clone();
    let plays = bob_plays(&state);
    for mode in BOB_MODES.into_iter().filter(|mode| *mode != TAKE) {
        assert!(
            plays.iter().any(|(modes, _)| *modes == [mode]),
            "{mode}: {plays:?}"
        );
    }
    // R703: the take's target is needed, so with nothing to take it is no play.
    assert!(plays.iter().all(|(modes, _)| *modes != [TAKE]), "{plays:?}");
    let decision = decide_at(&state, "ai-bob-no-take");
    assert!(is_legal(&state, AI, &decision.action));
}

#[test]
fn r1185004_the_ai_answers_the_radiant_bobs_discover_mid_list() {
    let mut s = bob_game("ai-bob-radiant", true, json!([{ "def": VANILLA, "lane": 1 }]));
    let enemy = s.unit(HUMAN, 1).expect("the enemy Unit").id;
    s.play(
        BOB,
        json!({ "zone": 1, "targets": [{ "pick": "instance", "instanceId": enemy }] }),
    );
    let state = s.state().clone();
    // Freeze and take done, the Discover asks; the draw and copies wait behind it (R113).
    let pending = state.pending.clone().expect("the Discover is open");
    assert_eq!(pending.player_id, AI);
    assert!(state.players[AI].hand.iter().any(|card| card.id == enemy));
    let decision = decide_at(&state, "ai-bob-radiant");
    assert!(is_legal(&state, AI, &decision.action));
    let ActionBody::Answer { selection, .. } = &decision.action else {
        panic!("the AI answers the Discover: {:?}", decision.action);
    };
    let [Selection::Mode { option: pick }] = selection.as_slice() else {
        panic!("a Discover pick: {selection:?}");
    };
    let after = act(&state, AI, &decision.action);
    assert!(after.pending.is_none());
    let hand = &after.players[AI].hand;
    assert!(
        hand.iter().any(|card| card.def_id == *pick && card.radiant),
        "the pick, Radiant"
    );
    assert_eq!(
        hand.len() as i32,
        hand_cap_of(&after, AI),
        "the list resumed: the draw and its copies"
    );
}

fn supply_drop_game(seed: &str, mana: i32) -> GameState {
    register_cards();
    scenario(json!({
        "seed": seed,
        "p1": { "hand": [SUPPLY_DROP, VANILLA], "mana": mana, "library": library() },
        "p2": { "hand": [VANILLA], "field": [{ "def": VANILLA, "lane": 1 }], "library": library() },
    }))
    .state()
    .clone()
}

#[test]
fn r1181001_the_ai_weighs_both_supply_drop_modes_at_each_price_it_can_pay() {
    for (mana, embiggens) in [
        (5, vec![Some(false), Some(true)]),
        (4, vec![Some(false), Some(true)]),
        // (2), Embiggened (3) since #8341.
        (3, vec![Some(false), Some(true)]),
        (2, vec![Some(false)]),
    ] {
        let seed = format!("ai-supply-drop-{mana}");
        let state = supply_drop_game(&seed, mana);
        let drop = in_hand(&state, SUPPLY_DROP);
        let expected: Vec<(Vec<String>, Option<bool>)> = ["combat", "supplies"]
            .into_iter()
            .flat_map(|mode| {
                embiggens
                    .iter()
                    .map(move |embiggen| priced(Some(mode), *embiggen))
            })
            .collect();
        assert_eq!(priced_plays(&state, &drop), expected, "at {mana} mana");
        let decision = decide_at(&state, &seed);
        assert!(is_legal(&state, AI, &decision.action), "at {mana} mana");
    }
}

/// The AI holds Wondrous Wand (1, Embiggened 3), a filler and `mana`, a Garden (Radiant: `radiant`).
fn garden_game(seed: &str, radiant: bool, mana: i32) -> GameState {
    register_cards();
    scenario(json!({
        "seed": seed,
        "p1": {
            "hand": [WONDROUS_WAND, VANILLA],
            "backrow": [{ "def": GARDEN, "lane": 1, "radiant": radiant }],
            "mana": mana,
            "library": library(),
        },
        "p2": { "hand": [VANILLA], "library": library() },
    }))
    .state()
    .clone()
}

#[test]
fn r1181002_the_ai_is_offered_the_gardens_dearer_choice_only_when_it_can_pay_the_premium() {
    for (radiant, dearer) in [(false, 3), (true, 2)] {
        for mana in [dearer, dearer - 1] {
            let seed = format!("ai-garden-{radiant}-{mana}");
            let state = garden_game(&seed, radiant, mana);
            let wand = in_hand(&state, WONDROUS_WAND);
            let mut expected = vec![priced(None, Some(false))];
            if mana >= dearer {
                expected.push(priced(None, Some(true)));
            }
            assert_eq!(
                priced_plays(&state, &wand),
                expected,
                "Radiant Garden {radiant}, {mana} mana"
            );
            let decision = decide_at(&state, &seed);
            assert!(
                is_legal(&state, AI, &decision.action),
                "Radiant Garden {radiant}, {mana} mana"
            );
            if mana < dearer {
                continue;
            }
            let dearer_play = candidate_actions(&state, AI, Prices::NONE)
                .into_iter()
                .find(|action| {
                    matches!(action, ActionBody::Play { instance_id, embiggen: Some(true), .. } if *instance_id == wand)
                })
                .expect("the dearer choice is a candidate");
            let result = reduce(&state, &Action::new(dearer_play, AI, "ai-garden-dearer"));
            assert_eq!(result.error, None);
            let paid = result.events.iter().find_map(|event| match event {
                GameEvent::CardPlayed { cost_paid, .. } => Some(*cost_paid),
                _ => None,
            });
            assert_eq!(paid, Some(dearer), "the normal price plus the premium");
            // Radiant and Embiggened, the Wand draws 2 since #8341; 4 before
            // (#2179).
            assert_eq!(result.state.players[AI].hand.len(), 3, "played Radiant");
        }
    }
}

const CURVATURE: &str = "core-077";

#[test]
fn the_ai_casts_supply_drop_in_combat_mode_against_three_3_health_units() {
    register_cards();
    let state = scenario(json!({
        "seed": "ai-supply-drop-combat",
        "p1": { "hand": [SUPPLY_DROP], "mana": 2, "library": library() },
        "p2": {
            "hand": [VANILLA],
            "field": [
                { "def": CURVATURE, "lane": 1 },
                { "def": CURVATURE, "lane": 2 },
                { "def": CURVATURE, "lane": 3 },
            ],
            "library": library(),
        },
    }))
    .state()
    .clone();
    let drop = in_hand(&state, SUPPLY_DROP);
    let decision = decide_at(&state, "ai-supply-drop-combat");
    assert!(
        matches!(&decision.action, ActionBody::Play { instance_id, modes: Some(modes), .. }
            if *instance_id == drop && *modes == ["combat"]),
        "{:?}",
        decision.action
    );
}

fn supply_drop_beside_two_vanillas() -> GameState {
    register_cards();
    scenario(json!({
        "seed": "ai-supply-drop-combat",
        "p1": { "hand": [SUPPLY_DROP, VANILLA, VANILLA], "mana": 2, "library": library() },
        "p2": {
            "hand": [VANILLA],
            "field": [
                { "def": CURVATURE, "lane": 1 },
                { "def": CURVATURE, "lane": 2 },
                { "def": CURVATURE, "lane": 3 },
            ],
            "library": library(),
        },
    }))
    .state()
    .clone()
}

/// Supply Drop beside two castable Vanillas: their plays outscore the cast on the static score and fill
/// every place the reply scores, so the countdown keeps a place of its own (R3696000). R4132000: a place
/// goes to a Vanilla in Defense Position, which the reply scores above the cast. R4159000: the hand eval
/// alone scores a Vanilla's line above the cast's too.
#[test]
fn r3696000_r4159000_beside_two_castable_vanillas_the_hand_eval_plays_a_vanilla_first() {
    let state = supply_drop_beside_two_vanillas();
    let decision = decide_at(&state, "ai-supply-drop-combat");
    assert!(decision.stats.replied > SHORTLIST, "{:?}", decision.stats);
    let ActionBody::Play { instance_id, .. } = &decision.action else {
        panic!("{:?}", decision.action);
    };
    let played = state.players[AI]
        .hand
        .iter()
        .find(|card| card.id == *instance_id)
        .map(|card| card.def_id.as_str());
    assert_eq!(played, Some(VANILLA), "{:?}", decision.action);
}

const SHORTLIST: usize = AI_BUDGET.finalists * AI_SEARCH.lines_per_action as usize;

/// R3696000: on every budget from one too tight to reply to the Supply Drop line to one that spares it,
/// a decision that replies to it still scores its finalists on every sampled world. R4697000: the fill's
/// slice keeps 126 more nodes back: the line is first replied to at 295 nodes (165 with no fill), and the
/// sweep reaches 330.
#[test]
fn r3696000_on_a_tight_budget_the_supply_drop_line_costs_no_world_its_score() {
    let state = supply_drop_beside_two_vanillas();
    let decisions: Vec<Decision> = (60..=330)
        .step_by(5)
        .map(|nodes| {
            decide(
                &state,
                AI,
                &mut AiOptions::with_budget(
                    create_rng("ai-supply-drop-combat", 0),
                    SearchBudget { nodes, ..AI_BUDGET },
                ),
            )
            .expect("the AI acts")
        })
        .collect();
    for decision in &decisions {
        assert!(
            decision.stats.replied <= SHORTLIST || decision.stats.worlds_scored == AI_BUDGET.determinizations,
            "{:?}",
            decision.stats
        );
    }
    assert!(
        decisions
            .iter()
            .any(|decision| decision.stats.replied > SHORTLIST),
        "PREMISE: some budget replies to the Supply Drop line"
    );
    assert!(
        decisions.iter().any(|decision| {
            decision.stats.replied == SHORTLIST
                && decision.stats.worlds_scored == AI_BUDGET.determinizations
                && decision.stats.stopped_by == StoppedBy::Budget
        }),
        "PREMISE: some budget scores every world only by leaving the Supply Drop line out"
    );
}

/// R3696000, R3498000: past the host's wrap-up the Supply Drop line is not replied to, while the
/// shortlist and every other world still are. R4801000: the beam polls the wrap-up before each node once
/// it has tried its root, so the wrap-up here answers false to every poll but the last.
#[test]
fn r3696000_past_the_wrap_up_the_supply_drop_line_is_not_replied_to() {
    let state = supply_drop_beside_two_vanillas();
    let plain = decide(
        &state,
        AI,
        &mut AiOptions::with_budget(create_rng("ai-supply-drop-combat", 0), AI_BUDGET),
    )
    .expect("the AI acts");
    assert_eq!(
        plain.stats.replied,
        SHORTLIST + 1,
        "PREMISE: with no clock the Supply Drop line is replied to: {:?}",
        plain.stats
    );
    assert_eq!(plain.stats.stopped_by, StoppedBy::Exhausted);

    let polls = Cell::new(0usize);
    let wrapped_at = |fires_from: usize| {
        polls.set(0);
        let wrap_up = || {
            polls.set(polls.get() + 1);
            polls.get() >= fires_from
        };
        decide(
            &state,
            AI,
            &mut AiOptions {
                rng: create_rng("ai-supply-drop-combat", 0),
                budget: AI_BUDGET,
                should_stop: None,
                wrap_up: Some(&wrap_up),
            },
        )
        .expect("the AI acts")
    };
    assert_eq!(
        wrapped_at(usize::MAX),
        plain,
        "PREMISE: a wrap-up that never fires decides as no clock does"
    );
    let unfired_polls = polls.get();
    assert!(
        unfired_polls > 0,
        "PREMISE: the search polls before the Supply Drop line"
    );

    let wrapped = wrapped_at(unfired_polls);
    assert_eq!(polls.get(), unfired_polls);
    assert_eq!(wrapped.stats.lines, plain.stats.lines, "one beam");
    assert_eq!(wrapped.stats.replied, SHORTLIST, "{:?}", wrapped.stats);
    assert_eq!(wrapped.stats.worlds_scored, AI_BUDGET.determinizations);
    assert_eq!(wrapped.stats.stopped_by, StoppedBy::Clock);
}

/// The AI's turn after p2 cast Supply Drop in Combat mode, the AI's Curvature on its field (`on_field`) or
/// in hand. `left` is the countdown's badge count; `None` drops the entry.
fn facing_a_countdown(seed: &str, left: Option<i32>, on_field: bool) -> GameState {
    register_cards();
    let mut p1 = json!({ "library": library() });
    if on_field {
        p1["field"] = json!([{ "def": CURVATURE, "lane": 2 }]);
    } else {
        p1["hand"] = json!([CURVATURE]);
    }
    let mut s = scenario(json!({
        "seed": seed,
        "active": "p2",
        "p1": p1,
        "p2": { "hand": [SUPPLY_DROP], "mana": 2, "library": library() },
    }));
    s.play(SUPPLY_DROP, json!({ "modes": ["combat"] }));
    let mut state = s.state().clone();
    assert_eq!(state.active, AI);
    let started = state.players[HUMAN].turns_started;
    match left {
        Some(left) => {
            let entry = state
                .delayed
                .iter_mut()
                .find(|entry| has_countdown(entry))
                .expect("p2's countdown");
            entry.due_own_turn = Some(started + left);
        }
        None => state.delayed.clear(),
    }
    state
}

fn scored_after_ending(state: &GameState) -> f64 {
    let ended = act(state, AI, &ActionBody::EndTurn);
    let counter = budget_counter();
    reply_score(
        &ended,
        AI,
        state.turn,
        &counter,
        &hidden_card_ids(&ended, AI),
        Prices::NONE,
    )
    .expect("a score")
}

/// Due in 1, the blast lands as the AI ends its turn; due in 2, past the reply, and counts in full.
#[test]
fn an_enemy_countdown_scores_a_3_health_unit_on_the_field_below_one_held() {
    let field = scored_after_ending(&facing_a_countdown("ai-countdown-threat", None, true));
    let hand = scored_after_ending(&facing_a_countdown("ai-countdown-threat", None, false));
    assert!(
        field > hand,
        "with no countdown the unit is worth more on the field: {field} {hand}"
    );
    for left in [1, 2] {
        let field = scored_after_ending(&facing_a_countdown("ai-countdown-threat", Some(left), true));
        let hand = scored_after_ending(&facing_a_countdown("ai-countdown-threat", Some(left), false));
        assert!(field < hand, "due in {left}: {field} {hand}");
    }
}

#[test]
fn the_ais_own_countdown_is_blended_in_at_its_share_per_turn_it_still_waits() {
    register_cards();
    let mut s = scenario(json!({
        "seed": "ai-countdown-payoff",
        "p1": { "hand": [SUPPLY_DROP], "mana": 2, "library": library() },
        "p2": {
            "hand": [VANILLA],
            "field": [{ "def": CURVATURE, "lane": 1 }, { "def": CURVATURE, "lane": 2 }],
            "library": library(),
        },
    }));
    let turn = s.state().turn;
    s.play(SUPPLY_DROP, json!({ "modes": ["combat"] }));
    let ended = s.state().clone();
    assert_eq!(
        ended.active, HUMAN,
        "with nothing left to do, the cast ends the AI's turn"
    );
    let score = |end: &GameState| {
        reply_score(
            end,
            AI,
            turn,
            &budget_counter(),
            &hidden_card_ids(end, AI),
            Prices::NONE,
        )
        .expect("a score")
    };
    // Unarmed: no countdown. Fired: due at the AI's next turn start, inside the reply. Cast "in 3 turns",
    // it waits past the next, so it counts at the share once.
    let mut unarmed = ended.clone();
    unarmed.delayed.clear();
    let mut fired = ended.clone();
    let next_start = fired.players[AI].turns_started + 1;
    let entry = fired
        .delayed
        .iter_mut()
        .find(|entry| has_countdown(entry))
        .expect("the countdown");
    entry.at = DelayedAt {
        phase: Phase::Start,
        player: AI,
    };
    entry.due_own_turn = Some(next_start);
    let (first, second) = (score(&unarmed), score(&fired));
    assert!(second > first, "the blast is a payoff: {second} {first}");
    let blended = first + AI_REPLY.countdown_share * (second - first);
    assert!(
        (score(&ended) - blended).abs() < 1e-9,
        "{} {blended}",
        score(&ended)
    );
}

/// FvH #151 and #144, Units whose countdowns destroy every enemy Unit and deal 20 to the enemy hero.
const LOGIC_BOMB: &str = "felinorsvshumans-151";
const DOOMSDAY_CLOCK: &str = "felinorsvshumans-144";
/// FvH #196: its controller wins the game when its countdown ends.
const SINGULARITY: &str = "felinorsvshumans-196";
/// S++ #42: five countdowns, one at the start of each of the caster's next five turns.
const DANGEROUS_VARIANT: &str = "felinorsvshumans-101";
const FIVE_YEAR_PLAN: &str = "stinkyscapeplusplus-042";

/// `reply_score` of `end`, a line of the AI's that passed the turn just before this one.
fn passed_score(end: &GameState, counter: &dyn NodeCounter) -> Option<f64> {
    reply_score(
        end,
        AI,
        end.turn - 1,
        counter,
        &hidden_card_ids(end, AI),
        Prices::NONE,
    )
}

/// The one countdown of `player`'s whose badge holds `label`.
fn countdown_of<'a>(state: &'a mut GameState, player: PlayerId, label: &str) -> &'a mut DelayedEffect {
    state
        .delayed
        .iter_mut()
        .find(|entry| {
            has_countdown(entry)
                && entry.at.player == player
                && entry.label.as_deref().is_some_and(|text| text.contains(label))
        })
        .expect("the countdown")
}

/// The AI's turn after p2 played a Logic Bomb and a Doomsday Clock, the AI's Curvature on its field
/// (`on_field`) or in hand. `bomb` and `clock` are the badges' counts; `None` drops that countdown.
fn facing_bomb_and_clock(bomb: Option<i32>, clock: Option<i32>, on_field: bool) -> GameState {
    register_cards();
    let mut p1 = json!({ "library": library() });
    if on_field {
        p1["field"] = json!([{ "def": CURVATURE, "lane": 4 }]);
    } else {
        p1["hand"] = json!([CURVATURE]);
    }
    let mut s = scenario(json!({
        "seed": "ai-r8980000-bomb",
        "active": "p2",
        "p1": p1,
        "p2": { "hand": [LOGIC_BOMB, DOOMSDAY_CLOCK], "mana": 3, "library": library() },
    }));
    s.state_mut().players[HUMAN].auto_end_turn = Some(false);
    s.play(LOGIC_BOMB, json!({ "zone": 1 }));
    s.play(DOOMSDAY_CLOCK, json!({ "zone": 2 }));
    s.end_turn();
    let mut state = s.state().clone();
    assert_eq!(state.active, AI);
    let started = state.players[HUMAN].turns_started;
    for (label, left) in [("Logic Bomb", bomb), ("Doomsday Clock", clock)] {
        let entry = countdown_of(&mut state, HUMAN, label);
        match left {
            Some(left) => entry.due_own_turn = Some(started + left),
            None => {
                let id = entry.id.clone();
                state.delayed.retain(|entry| entry.id != id);
            }
        }
    }
    state
}

#[test]
fn r8980000_a_bomb_due_in_2_holds_a_unit_back_whatever_slower_clock_ticks() {
    let scores = |bomb, clock| {
        [true, false].map(|on_field| scored_after_ending(&facing_bomb_and_clock(bomb, clock, on_field)))
    };
    let [field, hand] = scores(None, None);
    assert!(field > hand, "PREMISE: no countdown: {field} {hand}");
    for clock in [None, Some(3), Some(4), Some(5)] {
        let [field, hand] = scores(Some(2), clock);
        assert!(field < hand, "the clock due in {clock:?}: {field} {hand}");
    }
}

/// The AI's turn just passed, a Singularity on each side, `first`'s played first. `ours` and `theirs` are
/// the badges' counts as the AI's turn stood: due in 1, theirs would come as that turn ended and the AI's
/// comes inside the reply.
fn singularity_race(first: PlayerId, ours: i32, theirs: i32) -> GameState {
    register_cards();
    let side = json!({ "hand": [SINGULARITY], "mana": 10, "library": library() });
    let mut s = scenario(json!({
        "seed": "ai-r8980000-race",
        "active": first,
        "p1": side,
        "p2": side,
    }));
    for player in PLAYER_IDS {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    for _ in PLAYER_IDS {
        s.play(SINGULARITY, json!({ "zone": 1 }));
        s.end_turn();
    }
    if first == AI {
        s.end_turn();
    }
    let mut state = s.state().clone();
    assert_eq!(state.active, HUMAN);
    let started = PLAYER_IDS.map(|player| (player, state.players[player].turns_started));
    for (player, started) in started {
        // The human's turn has started since the counts were read.
        let due = if player == AI {
            started + ours
        } else {
            started - 1 + theirs
        };
        countdown_of(&mut state, player, "Singularity").due_own_turn = Some(due);
    }
    let seq = |player| countdown_of(&mut state.clone(), player, "Singularity").seq;
    assert_eq!(seq(AI) < seq(HUMAN), first == AI, "PREMISE: the order of play");
    state
}

fn race_score(state: &GameState) -> f64 {
    passed_score(state, &budget_counter()).expect("a score")
}

#[test]
fn r8980000_the_singularity_due_first_decides_the_race_whoever_played_first() {
    for first in PLAYER_IDS {
        let won = race_score(&singularity_race(first, 2, 4));
        assert!(won > 0.0, "ours in 2, theirs in 4, {first:?} first: {won}");
        let lost = race_score(&singularity_race(first, 4, 2));
        assert!(lost < 0.0, "ours in 4, theirs in 2, {first:?} first: {lost}");
    }
}

#[test]
fn r8980000_a_clock_due_inside_the_reply_stays_ahead_of_an_older_slower_one() {
    let race = singularity_race(HUMAN, 1, 3);
    let mut alone = race.clone();
    alone.delayed.retain(|entry| entry.at.player == AI);
    let won = race_score(&alone);
    assert!(won > 0.0, "PREMISE: ours wins inside the reply: {won}");
    let raced = race_score(&race);
    assert!((raced - won).abs() < 1e-9, "{raced} {won}");
}

/// After the reply the opponent's turn start comes before the AI's.
#[test]
fn r8980000_on_equal_waits_the_opponents_clock_goes_first() {
    for left in [2, 3] {
        let score = race_score(&singularity_race(AI, left, left));
        assert!(score < 0.0, "both due in {left}: {score}");
    }
}

/// The AI's turn just passed with 5 Year Plan cast, against an empty board and hand, where a reply is one
/// node.
fn five_year_plan_cast() -> GameState {
    register_cards();
    let mut s = scenario(json!({
        "seed": "ai-r8980000-plan",
        "p1": { "hand": [FIVE_YEAR_PLAN], "mana": 1, "library": library() },
        "p2": { "library": library() },
    }));
    s.play(FIVE_YEAR_PLAN, json!({}));
    let state = s.state().clone();
    assert_eq!(state.active, HUMAN, "the cast ends the AI's turn");
    let started = state.players[AI].turns_started;
    let dues: Vec<i32> = state
        .delayed
        .iter()
        .filter(|entry| has_countdown(entry))
        .filter_map(|entry| entry.due_own_turn)
        .collect();
    let years: Vec<i32> = (1..=5).map(|year| started + year).collect();
    assert_eq!(
        dues, years,
        "Year 1 comes in the reply, the rest wait 0 to 3 turns"
    );
    state
}

#[test]
fn r8980000_5_year_plan_counts_each_year_at_its_own_share_up_to_the_cap() {
    assert_eq!(AI_REPLY.countdown_groups, 3, "Years 4 and 5 share the last");
    let ended = five_year_plan_cast();
    let next_start = ended.players[AI].turns_started + 1;
    // The first `years` due at the AI's next turn start, the later ones dropped.
    let through = |years: i32| {
        let mut copy = ended.clone();
        copy.delayed
            .retain(|entry| entry.due_own_turn.is_some_and(|due| due < next_start + years));
        for entry in &mut copy.delayed {
            entry.due_own_turn = Some(next_start);
        }
        race_score(&copy)
    };
    let mut expected = through(1);
    for (years, before, wait) in [(2, 1, 0), (3, 2, 1), (5, 3, 3)] {
        let gain = through(years) - through(before);
        assert!(
            gain.abs() > 1e-9,
            "PREMISE: through Year {years} is worth something"
        );
        expected += AI_REPLY.countdown_share.powi(wait) * gain;
    }
    let score = race_score(&ended);
    assert!((score - expected).abs() < 1e-9, "{score} {expected}");
}

#[test]
fn r8980000_the_extra_replies_stop_at_the_cap() {
    let ended = five_year_plan_cast();
    let counter = budget_counter();
    passed_score(&ended, &counter).expect("a score");
    assert_eq!(
        counter.used(),
        1 + AI_REPLY.countdown_groups,
        "four waits, one node a reply"
    );
}

/// R4809000: a score never depends on how much of the budget was left.
#[test]
fn r8980000_a_cut_among_the_extra_replies_cuts_the_score() {
    let ended = five_year_plan_cast();
    let enough = 1 + AI_REPLY.countdown_groups;
    assert!(passed_score(&ended, &create_node_counter(enough, None)).is_some());
    for nodes in 0..enough {
        let cut = passed_score(&ended, &create_node_counter(nodes, None));
        assert_eq!(cut, None, "{nodes} nodes");
    }
}

/// R9457000: each reply a countdown adds stops at the AI's own start-of-turn prompt too, and is read with it
/// answered: no countdown's gain is then the gap between an answered state and an unanswered one.
#[test]
fn r9457000_each_countdowns_reply_is_scored_with_the_seats_prompt_answered() {
    register_cards();
    let mut s = scenario(json!({
        "seed": "ai-r9457000-plan",
        "p1": { "hand": [FIVE_YEAR_PLAN], "field": [DANGEROUS_VARIANT], "mana": 1, "library": library() },
        "p2": { "library": library() },
    }));
    s.play(FIVE_YEAR_PLAN, json!({}));
    if s.state().active == AI {
        s.end_turn();
    }
    let ended = s.state().clone();
    let counter = budget_counter();
    passed_score(&ended, &counter).expect("a score");
    let replies = 1 + AI_REPLY.countdown_groups;
    let mut plain = ended.clone();
    plain.delayed.clear();
    let one = budget_counter();
    passed_score(&plain, &one).expect("a score");
    assert!(one.used() > 1, "PREMISE: its one reply answers the prompt");
    assert_eq!(
        counter.used(),
        replies * one.used(),
        "every reply answers the prompt"
    );
}
