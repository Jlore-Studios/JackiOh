//! R4595003: a simulated step pays one more node for every `AI_SEARCH.events_per_node` events it emitted
//! past `AI_SEARCH.free_events`. Behind a Suppressive Aura a summoned 1/1 Drone dies at once, Hive
//! Overseer summons another, and the loop runs to the engine's cap: one Play, thousands of events (the
//! sweep's `sweep:easy:infiniteassault-029:6`, turn 18).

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
        let state = craft_on(json!({ "def": HALF_TRUE, "radiant": radiant }), 4);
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
    let state = craft_on(json!(CRAFT_A_CARD), 4);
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
    let state = craft_on(json!(HALF_TRUE), 4);
    let next = one_ply_step(&state, AI, &play_of(&state, HALF_TRUE), &create_tally_counter())
        .expect("the probe's counter gives the step a node")
        .expect("the step is accepted");
    assert!(discover_open(&next), "its first Discover open");
}

/// R8417000: C+ #27 Zephrys Zealotism and Core #97 Zephrys each rank every shipped card as they resolve; Core #79
/// Twinspell gives the next Spell Echo, which runs its Cry again after the first Discover's answer.
const ZEALOTISM: &str = "classicplus-027";
const ZEPHYRS: &str = "core-097";
const TWINSPELL: &str = "core-079";
const MENACE: &str = "core-019";

/// R8417000: the most scorer runs a decision affords (some 0.2 s each).
const MOST_SCORER_RUNS: usize = 6;

fn scorer_on(card: &str, mana: i32) -> GameState {
    register_cards();
    scenario(json!({
        "seed": "r8417000", "active": AI, "turn": 9,
        "p1": { "hand": [card, MENACE, VANILLA], "mana": mana, "library": DECK },
        "p2": { "hand": ["core-011"], "library": DECK },
    }))
    .state()
    .clone()
}

/// R8417000: a Play of either card pays `expensive_def_nodes` up front, so a decision affords at most six.
#[test]
fn r8417000_a_play_of_a_card_that_ranks_every_shipped_card_pays_for_at_most_six_runs_a_decision() {
    for (card, mana) in [(ZEALOTISM, 4), (ZEPHYRS, 1)] {
        let state = scorer_on(card, mana);
        let play = play_of(&state, card);
        let paid = 1 + AI_SEARCH.expensive_def_nodes as usize;
        assert_eq!(surcharge_nodes(&state, AI, &play), paid - 1, "{card}'s play");
        let (_, _, used) = charged(&state, &play, "r8417000");
        assert_eq!(used, paid, "{card}: one node and the ranking's");
        assert!(
            AI_BUDGET.nodes / paid <= MOST_SCORER_RUNS,
            "{card}: {} runs in {} nodes",
            AI_BUDGET.nodes / paid,
            AI_BUDGET.nodes
        );
    }
}

/// R8417000: an ordinary play beside either card pays its one node.
#[test]
fn r8417000_an_ordinary_play_beside_a_ranking_card_still_pays_one_node() {
    let state = scorer_on(ZEALOTISM, 4);
    let play = play_of(&state, MENACE);
    let (stepped, announced, used) = charged(&state, &play, "r8417000-menace");
    assert_eq!(surcharge_nodes(&state, AI, &play), 0);
    assert_eq!((announced, used), (0, 1), "{:?}", stepped.events.len());
}

fn echoed_zephyrs() -> GameState {
    register_cards();
    let mut s = scenario(json!({
        "seed": "r8417000-echo", "active": AI, "turn": 9,
        "p1": { "hand": [ZEPHYRS], "backrow": [TWINSPELL], "mana": 6, "library": DECK },
        "p2": { "hand": ["core-011"], "library": DECK },
    }));
    s.activate(TWINSPELL, json!({}));
    s.state().clone()
}

/// R8417000: the Echo's second Discover opens as the first is answered, so that answer pays the ranking once it
/// has run; the last answer opens nothing and pays its one node.
#[test]
fn r8417000_an_answer_that_opens_a_zephyrs_discover_pays_its_ranking() {
    let expensive = AI_SEARCH.expensive_def_nodes as usize;
    let state = echoed_zephyrs();
    let play = play_of(&state, ZEPHYRS);
    let (played, announced, used) = charged(&state, &play, "r8417000-play");
    assert!(
        discover_open(&played.state),
        "PREMISE: the play opens the first Discover"
    );
    assert_eq!(
        (announced, used),
        (0, 1 + expensive),
        "the play pays up front, once"
    );

    let first = first_answer(&played.state);
    let (second, announced, used) = charged(&played.state, &first, "r8417000-first");
    assert!(
        discover_open(&second.state),
        "PREMISE: the Echo opens a second Discover as the first is answered"
    );
    assert_eq!(
        announced, expensive,
        "the answer's ranking, which no play paid for"
    );
    assert_eq!(used, 1 + expensive);

    let last = first_answer(&second.state);
    let (closed, announced, used) = charged(&second.state, &last, "r8417000-last");
    assert!(!discover_open(&closed.state), "PREMISE: nothing is left open");
    assert_eq!((announced, used), (0, 1), "the last answer ranks nothing");
}

/// R8417001: S #147.2 Wardrum Blob, and a Mana Well whose Start of turn is cheap.
const BLOB: &str = "stinkyscape-147-2";
const MANA_WELL: &str = "core-006";

/// R8417001: the AI's turn, a Wardrum Blob face-up in `blob_side`'s backrow (a Mana Well in the AI's own).
fn under_blob(blob_side: &str) -> GameState {
    register_cards();
    let blob = json!({ "def": BLOB, "faceUp": true });
    let (own, enemy) = match blob_side {
        "p1" => (json!([MANA_WELL, blob]), json!([])),
        _ => (json!([MANA_WELL]), json!([blob])),
    };
    scenario(json!({
        "seed": "r8417001", "active": AI, "turn": 9,
        "p1": { "hand": [MENACE, VANILLA], "mana": 4, "backrow": own, "library": DECK },
        "p2": { "hand": ["core-011"], "backrow": enemy, "library": DECK },
    }))
    .state()
    .clone()
}

/// R8417001: the turn-hook probes fire a Mana Well's Start of turn and leave a Blob's alone.
#[test]
fn r8417001_a_turn_hook_probe_does_not_fire_a_wardrum_blobs_start_of_turn() {
    let state = under_blob("p1");
    let counter = budget_counter();
    let prices = turn_hook_prices(&state, AI, &counter);
    assert!(
        prices.iter().any(|entry| entry.def_id == MANA_WELL),
        "an ordinary turn hook is still probed: {prices:?}"
    );
    assert!(
        !prices.iter().any(|entry| entry.def_id == BLOB),
        "the Blob's firing would rank every card for one node: {prices:?}"
    );
    assert!(
        counter.used() < AI_SEARCH.expensive_def_nodes as usize,
        "the probes' own nodes: {}",
        counter.used()
    );
}

/// R8417001: an End turn into a Blob's turn is refused a counter that cannot pay its ranking.
#[test]
fn r8417001_an_end_turn_into_a_wardrum_blob_is_refused_a_counter_that_cannot_pay_its_ranking() {
    let expensive = AI_SEARCH.expensive_def_nodes as usize;
    let state = under_blob("p2");
    let end = ActionBody::EndTurn;
    assert_eq!(turn_scorer_forecast(&state, AI, &end), expensive);
    assert_eq!(turn_scorer_forecast(&state, AI, &play_of(&state, MENACE)), 0);

    let short = create_node_counter(expensive, None);
    assert!(
        matches!(simulate(&state, AI, &end, &short, Prices::NONE), Some(Err(_))),
        "the slice holds {expensive} nodes, the step's own and the ranking's make {}",
        expensive + 1
    );
    assert_eq!(short.used(), 1, "the refusal takes the step's node alone");

    let enough = create_node_counter(expensive + 1, None);
    assert!(matches!(
        simulate(&state, AI, &end, &enough, Prices::NONE),
        Some(Ok(_))
    ));
    assert_eq!(enough.used(), expensive + 1, "the step's node and the ranking's");
}

/// R8417001: an End turn that starts no Blob's turn pays its one node.
#[test]
fn r8417001_an_end_turn_that_starts_no_blobs_turn_pays_its_one_node() {
    for (state, why) in [
        (
            under_blob("p1"),
            "the AI's own Blob starts no turn of the enemy's",
        ),
        (scorer_on(ZEALOTISM, 4), "no Blob on either side"),
    ] {
        let end = ActionBody::EndTurn;
        assert_eq!(turn_scorer_forecast(&state, AI, &end), 0, "{why}");
        let counter = create_node_counter(1, None);
        assert!(
            matches!(simulate(&state, AI, &end, &counter, Prices::NONE), Some(Ok(_))),
            "{why}: one node pays the step"
        );
        assert_eq!(counter.used(), 1, "{why}");
    }
}

/// R8417001: the AI's Punish (an Activate) and a Wardrum Blob in `blob_side`'s backrow (none for `""`).
fn punish_beside_blob(blob_side: &str) -> GameState {
    register_cards();
    let blob = json!({ "def": BLOB, "faceUp": true });
    let (own, enemy) = match blob_side {
        "p1" => (json!(["classic-020", blob]), json!([])),
        "p2" => (json!(["classic-020"]), json!([blob])),
        _ => (json!(["classic-020"]), json!([])),
    };
    scenario(json!({
        "seed": "r8417001-activate", "active": AI, "turn": 9,
        "p1": { "hand": [VANILLA], "mana": 4, "backrow": own, "library": DECK },
        "p2": { "field": ["core-020"], "hand": ["core-011"], "backrow": enemy, "library": DECK },
    }))
    .state()
    .clone()
}

/// R8417001: the activation probes' turn ends are refused where they start a Blob's turn, and price nothing
/// there: an enemy Blob drops every Activate price, the AI's own the seat's alone.
#[test]
fn r8417001_the_activation_probes_price_nothing_across_a_turn_start_that_ranks_every_card() {
    let priced = |side: &str| {
        let counter = budget_counter();
        let prices = activation_prices(&punish_beside_blob(side), AI, &counter);
        prices.iter().filter(|entry| entry.controller == AI).count()
    };
    assert!(priced("") > 0, "PREMISE: Punish is priced with no Blob");
    assert_eq!(
        priced("p2"),
        0,
        "the enemy's Blob starts the turn the first probe ends into"
    );
    assert_eq!(
        priced("p1"),
        0,
        "the AI's own Blob starts the turn the seat's use is priced at"
    );
}

/// R8417001: a line replayed on a counter that cannot pay an End turn's ranking is left unscored, as a spent
/// counter leaves it, not scored as an open turn.
#[test]
fn r8417001_a_line_whose_closing_end_turn_cannot_pay_a_ranking_is_left_unscored() {
    let state = under_blob("p2");
    let expensive = AI_SEARCH.expensive_def_nodes as usize;
    let replay = |nodes: usize| {
        let counter = create_node_counter(nodes, None);
        replay_line(&state, AI, &[], &counter, None, Prices::NONE, ReplayFill::OFF)
    };
    assert!(
        replay(expensive).is_none(),
        "the End turn is refused, so the world is left out"
    );
    assert!(replay(expensive + 1).is_some(), "paid, the line is scored");
}
