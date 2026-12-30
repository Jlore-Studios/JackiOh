//! R4595003: a simulated step pays one more node for every `AI_SEARCH.events_per_node` events it emitted
//! past `AI_SEARCH.free_events`. Behind a Suppressive Aura a summoned 1/1 Drone dies at once, Hive
//! Overseer summons another, and the loop runs to the engine's cap: one Play, thousands of events (the
//! sweep's `sweep:easy:infiniteassault-029:6`, turn 18). R9665002: and for a long chain of casts.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, act, budget_counter, register_cards, scenario};

const DRONE: &str = "infiniteassault-004-1";
const OVERSEER: &str = "infiniteassault-092";
const SUPPRESSIVE: &str = "core-046";
const DECK: [&str; 3] = ["core-008", "core-011", "core-020"];

/// The loop's board: the AI's Hive Overseer behind the enemy's Suppressive Aura, a Drone in hand.
fn looping() -> (GameState, ActionBody) {
    register_cards();
    let s = scenario(json!({
        "seed": "r4595003", "active": AI, "turn": 9,
        "p1": { "hand": [DRONE], "field": [OVERSEER], "mana": 3, "library": DECK },
        "p2": { "field": [SUPPRESSIVE], "library": DECK },
    }));
    let id = s.card(DRONE).id.clone();
    let play = legal_actions(s.state(), AI)
        .into_iter()
        .find(|action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == id))
        .expect("the Drone can be played");
    (s.state().clone(), play)
}

/// R5679003: a step run to the loop cap pays a few hundred ordinary steps' worth, as it costs on the clock.
#[test]
fn r5679003_a_decisions_budget_pays_for_a_handful_of_steps_run_to_the_loop_cap() {
    const MOST_CAPPED_STEPS: usize = 10;
    let (state, play) = looping();
    let stepped = reduce_unpiloted(&state, &Action::new(play, AI, "loop".to_string()));
    assert!(stepped.error.is_none());
    assert!(
        stepped
            .events
            .iter()
            .any(|event| matches!(event, GameEvent::LoopCapped { .. })),
        "PREMISE: the loop runs to the engine's cap"
    );
    let paid = 1 + event_surcharge_nodes(&stepped);
    assert!(
        AI_BUDGET.nodes / paid <= MOST_CAPPED_STEPS,
        "a capped step pays {paid} nodes: the budget runs {} of them",
        AI_BUDGET.nodes / paid
    );
}

#[test]
fn r4595003_a_step_that_runs_a_summon_loop_pays_a_node_per_events_per_node_events() {
    let (state, play) = looping();
    let state = &state;
    let stepped = reduce_unpiloted(state, &Action::new(play.clone(), AI, "loop".to_string()));
    assert!(stepped.error.is_none());
    let per = AI_SEARCH.events_per_node as usize;
    let free = AI_SEARCH.free_events as usize;
    assert!(
        stepped.events.len() >= free + 10 * per,
        "PREMISE: the loop runs long: {} events",
        stepped.events.len()
    );
    assert_eq!(
        event_surcharge_nodes(&stepped),
        (stepped.events.len() - free) / per
    );

    let counter = budget_counter();
    simulate(state, AI, &play, &counter, Prices::NONE)
        .expect("the counter gives the step a node")
        .expect("the step is accepted");
    assert_eq!(
        counter.used(),
        1 + (stepped.events.len() - free) / per,
        "the step's node and its events'"
    );
}

const INTERCEPTOR: &str = "stinkyscape-t-drone-interceptor";

/// R8038000: the loop on a board where every summon also wakes five Drone Interceptors' arrival triggers
/// (S T-drone-interceptor), as on the sweep's `sweep:easy:stinkyscape-150:6` (turn 16): the AI's Hive
/// Overseer beside its own Suppressive Aura, a Drone in hand, the enemy's backrow full of Interceptors.
fn crowded_looping() -> (GameState, ActionBody) {
    register_cards();
    let s = scenario(json!({
        "seed": "r8038000", "active": AI, "turn": 9,
        "p1": { "hand": [DRONE], "field": [OVERSEER, SUPPRESSIVE], "mana": 3, "library": DECK },
        "p2": { "backrow": [INTERCEPTOR, INTERCEPTOR, INTERCEPTOR, INTERCEPTOR, INTERCEPTOR], "library": DECK },
    }));
    let id = s.card(DRONE).id.clone();
    let play = legal_actions(s.state(), AI)
        .into_iter()
        .find(|action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == id))
        .expect("the Drone can be played");
    (s.state().clone(), play)
}

/// R8038000: a step the engine's loop cap stopped counts at least `RESOLUTION_EVENT_CAP` events, however
/// few it reached the cap on: here under `free_events`, where it paid its one node alone.
#[test]
fn r8038000_a_step_the_loop_cap_stopped_pays_as_one_that_emitted_the_caps_events() {
    const MOST_CAPPED_STEPS: usize = 10;
    let (state, play) = crowded_looping();
    let state = &state;
    let stepped = reduce_unpiloted(state, &Action::new(play.clone(), AI, "loop".to_string()));
    assert!(stepped.error.is_none());
    assert!(
        stepped
            .events
            .iter()
            .any(|event| matches!(event, GameEvent::LoopCapped { .. })),
        "PREMISE: the loop runs to the engine's cap"
    );
    let free = AI_SEARCH.free_events as usize;
    let per = AI_SEARCH.events_per_node as usize;
    assert!(
        stepped.events.len() < free && stepped.events.len() >= 100 * per,
        "PREMISE: the cap trips short of `free_events`: {} events",
        stepped.events.len()
    );
    let paid = 1 + (RESOLUTION_EVENT_CAP - free) / per;
    assert_eq!(1 + event_surcharge_nodes(&stepped), paid);
    assert!(
        AI_BUDGET.nodes / paid <= MOST_CAPPED_STEPS,
        "a capped step pays {paid} nodes: the budget runs {} of them",
        AI_BUDGET.nodes / paid
    );

    let counter = budget_counter();
    simulate(state, AI, &play, &counter, Prices::NONE)
        .expect("the counter gives the step a node")
        .expect("the step is accepted");
    assert_eq!(counter.used(), paid, "the step's node and its events'");
}

/// R8038000: a step under `free_events` the cap did not stop still pays its one node.
#[test]
fn r8038000_an_uncapped_step_under_free_events_still_pays_one_node() {
    register_cards();
    let s = scenario(json!({
        "seed": "r8038000", "active": AI, "turn": 9,
        "p1": { "hand": [DRONE], "field": [OVERSEER], "mana": 3, "library": DECK },
        "p2": { "backrow": [INTERCEPTOR, INTERCEPTOR, INTERCEPTOR, INTERCEPTOR, INTERCEPTOR], "library": DECK },
    }));
    let id = s.card(DRONE).id.clone();
    let play = legal_actions(s.state(), AI)
        .into_iter()
        .find(|action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == id))
        .expect("the Drone can be played");
    let stepped = reduce_unpiloted(s.state(), &Action::new(play.clone(), AI, "plain".to_string()));
    assert!(stepped.error.is_none());
    assert!(
        !stepped
            .events
            .iter()
            .any(|event| matches!(event, GameEvent::LoopCapped { .. })),
        "PREMISE: no Aura, so the Drone lives and nothing loops"
    );
    assert_eq!(event_surcharge_nodes(&stepped), 0);

    let counter = budget_counter();
    simulate(s.state(), AI, &play, &counter, Prices::NONE)
        .expect("the counter gives the step a node")
        .expect("the step is accepted");
    assert_eq!(counter.used(), 1, "one node, as before");
}

/// C+ #47 Jogg's Box: "Cast 10 random Spells. End the turn."
const JOGGS_BOX: &str = "classicplus-047";

/// R9665002: a step that casts a chain pays for the casts past `free_casts`; on one node each, a decision's
/// budget ran a thousand such chains.
#[test]
fn r9665002_a_step_that_casts_a_chain_pays_a_node_per_casts_per_node_past_the_free_ones() {
    const CASTS: usize = 10;
    let state = craft_on(json!(JOGGS_BOX), MAX_MANA);
    let (free, per) = (AI_SEARCH.free_casts as usize, AI_SEARCH.casts_per_node as usize);
    let (stepped, announced, used) = charged(&state, &play_of(&state, JOGGS_BOX), "box");
    let casts = stepped
        .events
        .iter()
        .filter(|event| matches!(event, GameEvent::CardAnnounced { .. }))
        .count();
    assert!(casts > CASTS, "PREMISE: the Box and its ten: {casts}");
    assert!(stepped.events.len() <= AI_SEARCH.free_events as usize);
    assert_eq!(event_surcharge_nodes(&stepped), (casts - free) / per);
    assert_eq!(used, 1 + announced + (casts - free) / per);

    let (plain, _, one) = charged(&state, &play_of(&state, VANILLA), "plain");
    assert_eq!((event_surcharge_nodes(&plain), one), (0, 1));
}

/// R8127000: FvH #34 Half-True Craft a Card ("Discover 2 cards. Fuse them and add the result to your hand. It
/// costs (0)"), each of whose Discovers draws from the whole catalog, and FvH #179 Plagiarized: Rerun, which
/// casts it again at random.
const HALF_TRUE: &str = "felinorsvshumans-034";
const RERUN: &str = "felinorsvshumans-179";
const CRAFT_A_CARD: &str = "core-099"; // Discover 2 Units, from a Unit query
const EARS: &str = "meditative-067"; // Sentient Cat Ears: Equip
const VANILLA: &str = "core-008";

/// R5224002's board: `card` beside a Menace and a 4/4, `mana` crystals.
fn craft_on(card: Value, mana: i32) -> GameState {
    register_cards();
    scenario(json!({
        "seed": "r8127000", "active": AI, "turn": 9,
        "p1": { "hand": [card, "core-019", VANILLA], "mana": mana, "library": DECK },
        "p2": { "hand": ["core-011"], "library": DECK },
    }))
    .state()
    .clone()
}

/// The first legal Play of the AI's hand card of `def_id`.
fn play_of(state: &GameState, def_id: &str) -> ActionBody {
    let id = state.players[AI]
        .hand
        .iter()
        .find(|card| card.def_id == def_id)
        .unwrap_or_else(|| panic!("{def_id} in hand"))
        .id
        .clone();
    legal_actions(state, AI)
        .into_iter()
        .find(|action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == id))
        .unwrap_or_else(|| panic!("{def_id} can be played"))
}

/// The open prompt's first answer in `action_key` order.
fn first_answer(state: &GameState) -> ActionBody {
    let mut answers: Vec<ActionBody> = legal_actions(state, AI)
        .into_iter()
        .filter(|action| matches!(action, ActionBody::Answer { .. }))
        .collect();
    answers.sort_by_key(action_key);
    answers.into_iter().next().expect("an answer")
}

fn discover_open(state: &GameState) -> bool {
    state
        .pending
        .as_ref()
        .is_some_and(|pending| pending.kind == PromptKind::Discover && pending.player_id == AI)
}

/// `action` at `state`, stepped under `nonce`: the step, its `announced_surcharge_nodes` and the nodes
/// `simulate` took for it on a whole budget. Chain on the step's state: each fresh counter's `simulate`
/// names its step alike, which the engine would read as the same action again.
fn charged(state: &GameState, action: &ActionBody, nonce: &str) -> (ReduceResult, usize, usize) {
    let stepped = reduce_unpiloted(state, &Action::new(action.clone(), AI, nonce.to_string()));
    assert!(stepped.error.is_none(), "{nonce}: {:?}", stepped.error);
    let announced = announced_surcharge_nodes(state, action, &stepped);
    let counter = budget_counter();
    simulate(state, AI, action, &counter, Prices::NONE)
        .expect("the counter gives the step a node")
        .expect("the step is accepted");
    (stepped, announced, counter.used())
}

/// R8127000: each step that opens one of Half-True Craft a Card's Discovers, its play and each answer but the
/// last, on both faces, pays `catalog_discover_nodes` beyond its one, about what it costs the clock; the
/// last answer, which fuses the picks, pays its one. On the old accounting each paid one node, so a decision's
/// budget ran a thousand of them.
#[test]
fn r8127000_each_discover_of_half_true_craft_a_card_pays_about_the_steps_it_costs() {
    const MOST_CATALOG_DISCOVERS: usize = 160;
    let per = AI_SEARCH.catalog_discover_nodes as usize;
    let paid = 1 + per;
    assert!(
        AI_BUDGET.nodes / paid <= MOST_CATALOG_DISCOVERS,
        "a Discover-opening step pays {paid} nodes: the budget runs {} of them",
        AI_BUDGET.nodes / paid
    );
    for (radiant, discovers) in [(false, 2), (true, 3)] {
        let state = craft_on(json!({ "def": HALF_TRUE, "radiant": radiant }), MAX_MANA);
        let held = state.players[AI].hand.len();
        let mut current = state.clone();
        let mut action = play_of(&state, HALF_TRUE);
        for step in 0..=discovers {
            let opens = step < discovers;
            let (stepped, announced, used) =
                charged(&current, &action, &format!("r8127000:{radiant}:{step}"));
            assert_eq!(
                discover_open(&stepped.state),
                opens,
                "PREMISE: radiant {radiant}, step {step} opens a Discover only before the last answer"
            );
            let charge = if opens { per } else { 0 };
            assert_eq!(announced, charge, "radiant {radiant}, step {step}");
            assert_eq!(
                used,
                1 + charge,
                "radiant {radiant}, step {step}: its node and its Discover's"
            );
            current = stepped.state;
            if opens {
                action = first_answer(&current);
            }
        }
        assert_eq!(
            current.players[AI].hand.len(),
            held,
            "PREMISE: radiant {radiant}: the craft left the hand and its fused card came in"
        );
    }
}

/// R8127000: Plagiarized: Rerun cast after Half-True Craft a Card casts it again, its Discovers answered at
/// random inside the step, so the step pays `catalog_cast_discovers` of them for the recast.
#[test]
fn r8127000_a_step_that_recasts_half_true_craft_a_card_pays_for_its_discovers() {
    register_cards();
    let s = scenario(json!({
        "seed": "r8127000-rerun", "active": AI, "turn": 9,
        "p1": { "hand": [HALF_TRUE, RERUN, VANILLA], "mana": 10, "library": DECK },
        "p2": { "hand": ["core-011"], "library": DECK },
    }));
    let mut state = act(s.state(), AI, play_of(s.state(), HALF_TRUE));
    while discover_open(&state) {
        let answer = first_answer(&state);
        state = act(&state, AI, answer);
    }
    let rerun = play_of(&state, RERUN);
    let (stepped, announced, used) = charged(&state, &rerun, "r8127000:rerun");
    let recasts = stepped
        .events
        .iter()
        .filter(|event| matches!(event, GameEvent::CardAnnounced { def_id, .. } if def_id == HALF_TRUE))
        .count();
    assert_eq!(
        recasts, 1,
        "PREMISE: Rerun casts the craft, the one Spell played before it, again"
    );
    let charge = AI_SEARCH.catalog_cast_discovers as usize * AI_SEARCH.catalog_discover_nodes as usize;
    assert!(charge > 0);
    assert_eq!(announced, charge);
    assert_eq!(used, 1 + charge + event_surcharge_nodes(&stepped));
}

/// R8127000: an unlisted card's Discover (Core #99 Craft a Card, from a Unit query) and an Equip play, which
/// fuses its card into the host (a `fused` event), pay one node each, as before.
#[test]
fn r8127000_an_unlisted_discover_and_an_equip_play_pay_as_before() {
    let state = craft_on(json!(CRAFT_A_CARD), MAX_MANA);
    let play = play_of(&state, CRAFT_A_CARD);
    let (stepped, announced, used) = charged(&state, &play, "r8127000:craft");
    assert!(
        discover_open(&stepped.state),
        "PREMISE: Craft a Card opens a Discover"
    );
    assert_eq!((announced, used), (0, 1));
    let next = stepped.state;
    let answer = first_answer(&next);
    let (stepped, announced, used) = charged(&next, &answer, "r8127000:craft-answer");
    assert!(
        discover_open(&stepped.state),
        "PREMISE: its answer opens the second"
    );
    assert_eq!((announced, used), (0, 1));

    register_cards();
    let s = scenario(json!({
        "seed": "r8127000-equip", "active": AI, "turn": 9,
        "p1": { "hand": [EARS], "field": [VANILLA], "mana": 10, "library": DECK },
        "p2": { "hand": ["core-011"], "library": DECK },
    }));
    let ears = s.card(EARS).id.clone();
    let equip = legal_actions(s.state(), AI)
        .into_iter()
        .find(|action| {
            matches!(action, ActionBody::Play { instance_id, equip: Some(true), .. } if *instance_id == ears)
        })
        .expect("the Ears can be equipped");
    let (stepped, announced, used) = charged(s.state(), &equip, "r8127000:equip");
    assert!(
        stepped
            .events
            .iter()
            .any(|event| matches!(event, GameEvent::Fused { .. })),
        "PREMISE: the Equip play fuses"
    );
    assert_eq!((announced, used), (0, 1));
}

/// R8127000, R4799000: the post-step charge lets the step stand, so the greedy baseline's and skill miss's
/// one-ply probe, on its counter sized for the step alone, still steps Half-True Craft a Card's play and
/// Plagiarized: Rerun's recast of it.
#[test]
fn r8127000_the_one_ply_probe_still_steps_half_true_craft_a_card() {
    let state = craft_on(json!(HALF_TRUE), MAX_MANA);
    let next = one_ply_step(&state, AI, &play_of(&state, HALF_TRUE), &create_tally_counter())
        .expect("the probe's counter gives the step a node")
        .expect("the step is accepted");
    assert!(discover_open(&next), "its first Discover open");
}

/// R8417000: C+ #27 Zephrys Zealotism and Core #97 Zephrys rank every shipped card as they resolve; the
/// Zealotism's playable-first deal (R7407000) then tries each ranked card for a play.
const ZEALOTISM: &str = "classicplus-027";
const ZEPHYRS: &str = "core-097";
const MENACE: &str = "core-019";

/// R8417000: the most Zealotism plays a decision's budget affords (each some 0.1 s on the yardstick).
const MOST_ZEALOTISM_PLAYS: usize = 6;

/// `card` beside a Menace and a vanilla in the AI's hand, `mana` crystals.
fn scorer_on(card: &str, mana: i32, slashed: bool) -> GameState {
    register_cards();
    let mut s = scenario(json!({
        "seed": "r8417000", "active": AI, "turn": 9,
        "p1": { "hand": [card, MENACE, VANILLA], "mana": mana, "library": DECK },
        "p2": { "hand": ["core-011"], "library": DECK },
    }));
    if slashed {
        s.state_mut().slashed_lane = Some(SLASH_LANE);
    }
    s.state().clone()
}

/// R8417000: a Play of the Zealotism pays its playable-first deal on top of its ranking, up front.
#[test]
fn r8417000_a_play_of_zephrys_zealotism_pays_its_playable_first_charge() {
    let state = scorer_on(ZEALOTISM, MAX_MANA, false);
    let play = play_of(&state, ZEALOTISM);
    let up_front = AI_SEARCH.expensive_def_nodes as usize + AI_SEARCH.playable_first_nodes as usize;
    const { assert!(AI_SEARCH.playable_first_nodes > 0) };
    assert_eq!(surcharge_nodes(&state, AI, &play), up_front);
    let (stepped, announced, used) = charged(&state, &play, "r8417000:zealotism");
    assert_eq!(announced, 0, "nothing after the step: the play paid");
    assert_eq!(used, 1 + up_front + event_surcharge_nodes(&stepped));
    assert!(
        AI_BUDGET.nodes / (1 + up_front) <= MOST_ZEALOTISM_PLAYS,
        "the budget runs {} Zealotism plays",
        AI_BUDGET.nodes / (1 + up_front)
    );
}

/// R8417000: a Play of Zephyrs, which deals nothing playable-first, and an ordinary play beside the Zealotism
/// pay as before.
#[test]
fn r8417000_a_play_of_zephyrs_pays_as_before() {
    let state = scorer_on(ZEPHYRS, 1, false);
    let play = play_of(&state, ZEPHYRS);
    let expensive = AI_SEARCH.expensive_def_nodes as usize;
    assert_eq!(surcharge_nodes(&state, AI, &play), expensive);
    let (stepped, announced, used) = charged(&state, &play, "r8417000:zephyrs");
    assert_eq!(announced, 0);
    assert_eq!(used, 1 + expensive + event_surcharge_nodes(&stepped));

    let state = scorer_on(ZEALOTISM, MAX_MANA, false);
    let menace = play_of(&state, MENACE);
    assert_eq!(surcharge_nodes(&state, AI, &menace), 0);
    let (_, announced, used) = charged(&state, &menace, "r8417000:menace");
    assert_eq!((announced, used), (0, 1));
}

/// The lane a slash voided (R3554002), so a Spell's play asks which half it casts on (R3554004) before it
/// resolves.
const SLASH_LANE: i32 = 1;

/// R8417001: on a slashed field Zephyrs' play opens the half prompt and its Discover waits for the answer,
/// which ranks every shipped card as it opens the Discover: the answer pays the ranking once it has run. The
/// play still pays its up-front charge; the Discover's answer ranks nothing and pays its one node.
#[test]
fn r8417001_an_answer_that_opens_a_zephyrs_discover_pays_the_expensive_charge() {
    let expensive = AI_SEARCH.expensive_def_nodes as usize;
    let state = scorer_on(ZEPHYRS, 1, true);
    let play = play_of(&state, ZEPHYRS);
    let (played, announced, used) = charged(&state, &play, "r8417001:play");
    assert!(
        played
            .state
            .pending
            .as_ref()
            .is_some_and(|pending| pending.kind == PromptKind::Mode),
        "PREMISE: the play asks for its half first"
    );
    assert_eq!((announced, used), (0, 1 + expensive), "the play pays up front");

    let half = first_answer(&played.state);
    let (opened, announced, used) = charged(&played.state, &half, "r8417001:half");
    assert!(
        discover_open(&opened.state),
        "PREMISE: the half's answer opens the Discover"
    );
    assert_eq!(announced, expensive, "the ranking the answer ran");
    assert_eq!(used, 1 + expensive);

    let pick = first_answer(&opened.state);
    let (closed, announced, used) = charged(&opened.state, &pick, "r8417001:pick");
    assert!(!discover_open(&closed.state), "PREMISE: nothing is left open");
    assert_eq!((announced, used), (0, 1), "the pick ranks nothing");
}

/// R8417001: on an open field Zephyrs' play opens its Discover in the step it pays up front for: no second
/// charge after it.
#[test]
fn r8417001_a_played_zephyrs_pays_up_front_only_once() {
    let expensive = AI_SEARCH.expensive_def_nodes as usize;
    let state = scorer_on(ZEPHYRS, 1, false);
    let play = play_of(&state, ZEPHYRS);
    let (played, announced, used) = charged(&state, &play, "r8417001:open");
    assert!(
        discover_open(&played.state),
        "PREMISE: the play opens the Discover"
    );
    assert_eq!((announced, used), (0, 1 + expensive));
}

/// R8417001: an answer that opens a Discover no listed card ranks (Core #99 Craft a Card's second) pays one
/// node, as before.
#[test]
fn r8417001_an_answer_opening_an_unlisted_discover_pays_one_node() {
    let state = craft_on(json!(CRAFT_A_CARD), MAX_MANA);
    let played = act(&state, AI, play_of(&state, CRAFT_A_CARD));
    assert!(discover_open(&played), "PREMISE: Craft a Card opens a Discover");
    let answer = first_answer(&played);
    let (stepped, announced, used) = charged(&played, &answer, "r8417001:craft");
    assert!(
        discover_open(&stepped.state),
        "PREMISE: its answer opens the second"
    );
    assert_eq!((announced, used), (0, 1));
}

/// R8417002: S #147.2 Wardrum Blob, whose Start of turn ranks every shipped card (R5679000), and Core #58
/// Rush Token Farm, an ordinary Start of turn (a summon).
const BLOB: &str = "stinkyscape-147-2";
const FARM: &str = "core-058";

/// The AI's turn, `backrow` face-up in its backrow, a hand and crystals for the Blob's cast to read.
fn turn_card_board(backrow: &str) -> GameState {
    register_cards();
    scenario(json!({
        "seed": "r8417002", "active": AI, "turn": 9,
        "p1": { "hand": [MENACE, VANILLA], "backrow": [{ "def": backrow, "faceUp": true }], "mana": 5, "library": DECK },
        "p2": { "hand": ["core-011"], "field": [VANILLA], "library": DECK },
    }))
    .state()
    .clone()
}

/// `def_id`'s own turn-hook price among `prices`, if it has one.
fn own_hook_price(prices: &[TurnHookPrice], def_id: &str) -> Option<TurnHookPrice> {
    prices
        .iter()
        .find(|entry| entry.def_id == def_id && entry.controller == AI)
        .cloned()
}

/// R8417002: a decision's turn-hook probe fires the Blob's Start of turn once, which prices it; no stay firing
/// fires it again, and a second probe on the same decision's counter leaves it unfired and takes no node for
/// it. A fresh decision prices it again, alike.
#[test]
fn r8417002_the_probes_fire_a_wardrum_blobs_start_of_turn_at_most_once() {
    let world = turn_card_board(BLOB);
    let counter = budget_counter();
    let first = turn_hook_prices(&world, AI, &counter);
    let spent = counter.used();
    let priced = own_hook_price(&first, BLOB).expect("the first probe prices the Blob");
    assert!(
        priced.later.is_empty(),
        "no stay firing ranks it again: {:?}",
        priced.later
    );
    let again = turn_hook_prices(&world, AI, &counter);
    assert_eq!(
        own_hook_price(&again, BLOB),
        None,
        "the second probe leaves it unfired"
    );
    assert!(
        counter.used() - spent < spent,
        "the second probe took {} nodes, the first {spent}",
        counter.used() - spent
    );
    let fresh = budget_counter();
    let repriced =
        own_hook_price(&turn_hook_prices(&world, AI, &fresh), BLOB).expect("a fresh decision prices it");
    assert_eq!(repriced.price, priced.price);
    assert_eq!(fresh.used(), spent);
}

/// R8417002: an ordinary Start of turn is priced by every probe that reaches it, its stay firings included.
#[test]
fn r8417002_an_ordinary_start_of_turn_card_is_priced_as_before() {
    let world = turn_card_board(FARM);
    let counter = budget_counter();
    let first = own_hook_price(&turn_hook_prices(&world, AI, &counter), FARM).expect("the farm is priced");
    let spent = counter.used();
    let again = own_hook_price(&turn_hook_prices(&world, AI, &counter), FARM).expect("and again");
    assert_eq!(
        (again.price, again.later.clone()),
        (first.price, first.later.clone())
    );
    assert_eq!(counter.used(), 2 * spent, "each probe takes the same nodes");
}

/// VG #114 Scout Trap: face-down, it judges its opponent's plays after every action (R8566011).
const SCOUT: &str = "vainglorious-114";
/// An attack that kills nothing, so the step leaves its main phase open.
const ATTACKER: &str = "core-011";

/// The AI's main phase with an attacker out and `holder`'s Scout Trap set, or face-up.
fn scouted(holder: PlayerId, face_up: bool) -> GameState {
    register_cards();
    let trap = json!([{ "def": SCOUT, "faceUp": face_up }]);
    let mut spec = json!({
        "seed": "r8000001", "active": AI, "turn": 9,
        "p1": { "hand": [MENACE, VANILLA], "field": [ATTACKER], "mana": 5, "library": DECK },
        "p2": { "hand": [MENACE, VANILLA, ATTACKER], "health": 30, "library": DECK },
    });
    spec[holder.to_string()]["backrow"] = trap;
    let mut s = scenario(spec);
    s.state_mut().players[AI].auto_end_turn = Some(false);
    s.state().clone()
}

/// R8000001: a step that is no Play, an attack, pays `judged_card_nodes` for each card in the hand a set
/// Scout judges once it has settled: the opponent's when the AI holds the Scout, the AI's when they do.
#[test]
fn r8000001_a_step_a_scout_judges_after_pays_for_each_card_in_the_judged_hand() {
    let per = AI_SEARCH.judged_card_nodes as usize;
    for holder in [AI, opponent_of(AI)] {
        let state = scouted(holder, false);
        let attack = legal_actions(&state, AI)
            .into_iter()
            .find(|action| matches!(action, ActionBody::Attack { .. }))
            .expect("the AI can attack");
        assert_eq!(surcharge_nodes(&state, AI, &attack), 0, "nothing up front");
        let (stepped, announced, used) = charged(&state, &attack, "r8000001:attack");
        assert_eq!(announced, 0);
        assert!(
            subsystems::scouting(&stepped.state, holder) && stepped.state.phase == Phase::Main,
            "PREMISE: the Scout still stands in an open main phase"
        );
        let judged = stepped.state.players[opponent_of(holder)].hand.len();
        assert!(judged > 0, "PREMISE: there is a hand to judge");
        assert_eq!(
            scouted_surcharge_nodes(&stepped),
            per * judged,
            "{holder}'s Scout"
        );
        assert_eq!(used, 1 + per * judged, "{holder}'s Scout");
    }
}

/// R8000001: a Scout already face-up judges nothing, so the same attack pays its one node.
#[test]
fn r8000001_a_face_up_scout_charges_nothing() {
    let state = scouted(AI, true);
    let attack = legal_actions(&state, AI)
        .into_iter()
        .find(|action| matches!(action, ActionBody::Attack { .. }))
        .expect("the AI can attack");
    let (stepped, _, used) = charged(&state, &attack, "r8000001:face-up");
    assert_eq!((scouted_surcharge_nodes(&stepped), used), (0, 1));
}

/// R9185000: a wide board under a Scout Mine (VG #115), where every step pays for the enemy's four cards: at
/// the least nodes a fat state gets, the probes leave the search enough to close a line.
#[test]
fn r9185000_probes_under_a_scout_leave_the_search_its_share() {
    register_cards();
    let mut s = scenario(json!({
        "seed": "r9185000", "active": AI, "turn": 16,
        "p1": {
            "hand": ["stinkyscapeplus-106", "core-051", "classicplus-001", "classic-072", "meditative-038",
                "stinkyscapeplusplus-019"],
            "field": [{ "def": "vainglorious-188", "lane": 1 }, { "def": "meditative-087", "lane": 3 }],
            "backrow": ["stinkyscape-131", "vainglorious-059", "vainglorious-115"],
            "mana": 7,
        },
        "p2": {
            "hand": ["vainglorious-114", "vainglorious-006", "traininggrounds-011", "vainglorious-023"],
            "field": [{ "def": "traininggrounds-004", "lane": 2 }, { "def": "traininggrounds-022", "lane": 3 },
                { "def": "stinkyscapeplus-112", "lane": 5, "radiant": true }],
            "backrow": ["vainglorious-120", "core-014", "vainglorious-027", "traininggrounds-020"],
        },
    }));
    s.state_mut().players[AI].auto_end_turn = Some(false);
    let budget = SearchBudget {
        nodes: AI_SEARCH.fat_min_nodes as usize,
        lethal_nodes: AI_SEARCH.fat_min_lethal as usize,
        determinizations: 1,
        ..AI_BUDGET
    };
    let decision = decide(
        s.state(),
        AI,
        &mut AiOptions::with_budget(create_rng("r9185000", 0), budget),
    )
    .expect("the AI acts");
    assert_ne!(decision.reason, DecisionReason::Fallback, "{:?}", decision.stats);
    assert!(decision.stats.lines > 0, "{:?}", decision.stats);
}
