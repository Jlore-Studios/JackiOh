//! R4447000 (#4447): a finalist's line replayed on another determinization meets a step that world does
//! not offer when its own earlier step drew a card that is another card there (each world shuffles the
//! seat's library) or rolled otherwise (each has its own seed). `replay_line` reports that cut, `decide`
//! counts it in `SearchStats.replaysCut`, and with `AI_SEARCH.replay_fill_steps` above 0 the replay plays
//! that world's turn on greedily (`ReplayFill`) instead of ending it at the cut. R7236000 (#7236): a step
//! the world does offer but the counter cannot pay the surcharge of leaves the replay unscored (`None`).

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, act, ai_options, budget_counter, det, ids, js};

const STOCKPILE: &str = "core-005";
const VANILLA: &str = "core-008";
const ZEPHRYS: &str = "core-097";

/// The fill the tests replay with: `AI_SEARCH.replay_fill_steps` at its shipped 3 (R4697000).
const FILL: ReplayFill = ReplayFill {
    steps: 3,
    width: AI_BUDGET.branching,
};

/// The AI's turn 5 at 3 crystals, Stockpile and `extra` in hand, an enemy 4/4.
fn draw_turn(extra: &[&str]) -> GameState {
    jackioh_cards::register_all();
    let mut hand = vec![STOCKPILE];
    hand.extend_from_slice(extra);
    scenario(json!({
        "seed": "replay-fill",
        "active": "p1",
        "turn": 5,
        "p1": {
            "hand": hand,
            "mana": 3,
            "library": ["core-011", "core-003", "core-015", "core-001", "core-008", "core-025"],
        },
        "p2": { "field": ["core-008"], "library": ["core-008", "core-011"], "health": 20 },
    }))
    .state()
    .clone()
}

fn play_instance(state: &GameState, id: &str) -> ActionBody {
    candidate_actions(state, AI, Prices::NONE)
        .into_iter()
        .find(|action| matches!(action, ActionBody::Play { instance_id, .. } if instance_id == id))
        .unwrap_or_else(|| panic!("{id} is not a candidate"))
}

/// `draw_turn(extra)` determinized twice (worlds A and B, each its own library order), and the line
/// [Stockpile, the first card it drew on A that B did not draw] found on A.
fn cut_scene(extra: &[&str]) -> (Vec<ActionBody>, GameState, GameState) {
    let public = redact(&draw_turn(extra), AI);
    let mut rng = create_rng("replay-fill-worlds-3", 0);
    let a = det(&public, AI, &mut rng);
    let b = det(&public, AI, &mut rng);
    let stockpile_id = a.players[AI]
        .hand
        .iter()
        .find(|card| card.def_id == STOCKPILE)
        .map(|card| card.id.clone())
        .unwrap_or_else(|| panic!("Stockpile is not in hand"));
    let stockpile = play_instance(&a, &stockpile_id);
    let before = ids(&a.players[AI].hand);
    let drawn = act(&a, AI, &stockpile);
    let candidates = candidate_actions(&drawn, AI, Prices::NONE);
    let offered_on_b = candidate_set(&act(&b, AI, &stockpile), AI);
    let play_drawn = ids(&drawn.players[AI].hand)
        .into_iter()
        .filter(|id| !before.contains(id))
        .find_map(|id| {
            candidates
                .iter()
                .find(|action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == id))
                .filter(|action| !offered_on_b.contains(action))
                .cloned()
        })
        .unwrap_or_else(|| panic!("B offers every card Stockpile drew on A"));
    (vec![stockpile, play_drawn], a, b)
}

fn replayed(world: &GameState, line: &[ActionBody], fill: ReplayFill) -> (LineReplay, usize) {
    let counter = budget_counter();
    let replay = replay_line(world, AI, line, &counter, None, Prices::NONE, fill)
        .unwrap_or_else(|| panic!("the counter ran out"));
    (replay, counter.used())
}

/// R4447000, R4697000: the shipped decision on `draw_turn(&[VANILLA])`: its action, line and nodes.
#[test]
fn r4447000_a_pinned_decision_keeps_its_action_line_and_nodes() {
    let decision = with_pool_shift(0, || {
        decide(
            &draw_turn(&[VANILLA]),
            AI,
            &mut ai_options("replay-fill-decide", AI_BUDGET),
        )
    })
    .unwrap_or_else(|| panic!("the AI has no decision"));
    let pinned = (
        action_key(&decision.action),
        decision.line.iter().map(action_key).collect::<Vec<_>>(),
        decision.stats.nodes,
    );
    // Fill at 3 (R4697000): Stockpile, the 1-drop it drew on determinization 0, then the 4/4. Nodes: 178
    // since R4806000, 183 since R4797000, 184 since R5460000 (the root plays the castable Stockpile once
    // on the sandbox to see whether it makes the hand's Vanilla a Starship Piece).
    let stockpile = r#"{"instanceId":"c1","type":"play"}"#;
    let line = [
        stockpile,
        r#"{"instanceId":"c5","type":"play","zone":{"lane":1,"row":"units"}}"#,
        r#"{"instanceId":"c2","type":"play","zone":{"lane":3,"row":"units"}}"#,
        r#"{"instanceId":"c5","type":"switchPosition"}"#,
        r#"{"type":"endTurn"}"#,
    ];
    assert_eq!(
        pinned,
        (
            stockpile.to_string(),
            line.iter().map(|key| key.to_string()).collect(),
            184
        )
    );
}

/// R4447000: the decision counts the finalist replays its other worlds cut: a finalist playing a card
/// Stockpile drew on determinization 0 meets a step other worlds do not offer.
#[test]
fn r4447000_a_decision_counts_the_finalist_replays_its_worlds_cut() {
    let decision = decide(
        &draw_turn(&[VANILLA]),
        AI,
        &mut ai_options("replay-fill-decide", AI_BUDGET),
    )
    .unwrap_or_else(|| panic!("the AI has no decision"));
    let stats = &decision.stats;
    assert_eq!(stats.worlds_scored, AI_BUDGET.determinizations);
    assert!(stats.replays_cut >= 1, "{stats:?}");
    assert!(
        stats.replays_cut <= AI_BUDGET.finalists * (AI_BUDGET.determinizations - 1),
        "{stats:?}"
    );
    assert_eq!(stats.replays_cut, 4);
    assert_eq!(js(stats)["replaysCut"], json!(stats.replays_cut));
}

/// R4447000: a line that plays a card it drew is cut on a world that drew other cards, fill on or off,
/// not on the world it was found on.
#[test]
fn r4447000_a_line_that_plays_a_card_it_drew_is_cut_on_a_world_that_drew_another() {
    let (line, a, b) = cut_scene(&[VANILLA]);
    let (off, _) = replayed(&b, &line, ReplayFill::OFF);
    let (on, _) = replayed(&b, &line, FILL);
    assert!(off.cut);
    assert!(on.cut);
    assert!(!replayed(&a, &line, ReplayFill::OFF).0.cut);
    assert!(!replayed(&a, &line, FILL).0.cut);
}

/// R4447000: off, the cut replay ends its turn after the draw with two crystals unspent; on, it plays on
/// and spends one, so it is scored by what the turn gives.
#[test]
fn r4447000_with_the_fill_on_a_cut_replay_plays_a_card_after_the_draw() {
    let (line, _, b) = cut_scene(&[VANILLA]);
    let (off, _) = replayed(&b, &line, ReplayFill::OFF);
    let (on, _) = replayed(&b, &line, FILL);
    assert_eq!(off.closed.players[AI].turn_log.unspent_at_end, Some(2));
    let unspent = on.closed.players[AI].turn_log.unspent_at_end;
    assert!(unspent.is_some_and(|left| left < 2), "{unspent:?} unspent");
    assert!(
        on.closed.players[AI].hand.len() < off.closed.players[AI].hand.len(),
        "the fill played no card"
    );
    assert_ne!(on.score, off.score);
}

/// R4447000: the fill spends at most its ceiling of nodes past the cut replay's, even with a card in hand
/// whose Play costs more than the slice: that step is refused like any unaffordable one.
#[test]
fn r4447000_a_fill_never_spends_more_than_its_ceiling_of_nodes() {
    assert_eq!(FILL.ceiling(), 21);
    assert_eq!(ReplayFill::OFF.ceiling(), 0);
    assert!(AI_SEARCH.expensive_def_nodes as usize > FILL.ceiling());
    let (line, _, b) = cut_scene(&[ZEPHRYS]);
    let after = act(&b, AI, &line[0]);
    let zephrys = after.players[AI]
        .hand
        .iter()
        .find(|card| card.def_id == ZEPHRYS)
        .map(|card| card.id.clone())
        .unwrap_or_else(|| panic!("Zephrys is not in hand"));
    let tried: Vec<ActionBody> = candidate_actions(&after, AI, Prices::NONE)
        .into_iter()
        .filter(|action| !matches!(action, ActionBody::EndTurn))
        .take(FILL.width)
        .collect();
    assert!(
        tried
            .iter()
            .any(|action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == zephrys)),
        "the fill does not try Zephrys: {tried:?}"
    );
    let (_, off_used) = replayed(&b, &line, ReplayFill::OFF);
    let (_, on_used) = replayed(&b, &line, FILL);
    assert!(on_used > off_used, "{on_used} against {off_used}");
    assert!(
        on_used - off_used <= FILL.ceiling(),
        "{on_used} against {off_used}"
    );
}

/// R4447000: a counter that runs out mid-fill ends the replay with no score, as anywhere in a replay.
#[test]
fn r4447000_a_counter_that_runs_out_mid_fill_ends_the_replay_as_before() {
    let (line, _, b) = cut_scene(&[VANILLA]);
    let (_, n) = replayed(&b, &line, ReplayFill::OFF);
    let short = create_node_counter(n - 1, None);
    assert_eq!(
        replay_line(&b, AI, &line, &short, None, Prices::NONE, ReplayFill::OFF),
        None
    );
    let exact = create_node_counter(n, None);
    assert_eq!(replay_line(&b, AI, &line, &exact, None, Prices::NONE, FILL), None);
    assert!(replayed(&b, &line, FILL).1 > n);
}

// R7236000 (#7236): a finalist's replay that cannot pay a step's surcharge leaves that world unscored

const MY_PAWN: &str = "core-096";

/// The id of the AI's first card of `def_id` in hand.
fn held(state: &GameState, def_id: &str) -> String {
    state.players[AI]
        .hand
        .iter()
        .find(|card| card.def_id == def_id)
        .map(|card| card.id.clone())
        .unwrap_or_else(|| panic!("{def_id} is not in hand"))
}

/// Replays `line` on a counter of `nodes`, which must refuse its first step's `surcharge`; the guards
/// fail if the surcharge was retuned or the step is not offered (`budget_counter()` replays it whole).
fn short_of_surcharge(world: &GameState, line: &[ActionBody], surcharge: i32) {
    let surcharge = usize::try_from(surcharge).unwrap_or_else(|_| panic!("a negative surcharge"));
    assert_eq!(surcharge_nodes(world, AI, &line[0]), surcharge);
    let (whole, _) = replayed(world, line, ReplayFill::OFF);
    assert!(!whole.cut, "the world does not offer the line's first step");
    for fill in [ReplayFill::OFF, FILL] {
        let short = create_node_counter(surcharge, None);
        assert_eq!(
            replay_line(world, AI, line, &short, None, Prices::NONE, fill),
            None,
            "a replay short of the surcharge was scored"
        );
        assert!(
            short.used() < short.limit(),
            "the refusal drained the counter: {} of {}",
            short.used(),
            short.limit()
        );
    }
}

/// R7236000: a line opening with Zephrys's play, on a counter short of `expensive_def_nodes`, is left
/// unscored (`None`), not scored as the turn that held Zephrys and did nothing.
#[test]
fn r7236000_a_replay_short_of_zephryss_surcharge_is_left_unscored() {
    let world = draw_turn(&[ZEPHRYS]);
    let line = vec![play_instance(&world, &held(&world, ZEPHRYS))];
    short_of_surcharge(&world, &line, AI_SEARCH.expensive_def_nodes);
}

/// R7236000: a lethal attack into an armed My Pawn, on a counter short of `ai_turn_trap_nodes`, is left
/// unscored. The scene is not determinized: a world resamples the face-down backrow (R762).
#[test]
fn r7236000_a_replay_short_of_my_pawns_surcharge_is_left_unscored() {
    jackioh_cards::register_all();
    let world = scenario(json!({
        "seed": "replay-fill-my-pawn",
        "active": "p1",
        "turn": 5,
        "p1": { "field": [VANILLA], "library": ["core-011", "core-003"] },
        "p2": { "backrow": [MY_PAWN], "health": 4, "library": ["core-008", "core-011"] },
    }))
    .state()
    .clone();
    let attack = candidate_actions(&world, AI, Prices::NONE)
        .into_iter()
        .find(|action| {
            matches!(action, ActionBody::Attack { target_id, .. } if *target_id == format!("hero-{}", HUMAN.as_str()))
        })
        .unwrap_or_else(|| panic!("the 4/4 has no attack on the face"));
    short_of_surcharge(&world, &[attack], AI_SEARCH.ai_turn_trap_nodes);
}

/// R7236000: a step the engine itself refuses on that world (here The Coin's script panics, which
/// `simulate` catches) still ends the line where it stopped, scored: The Coin is still in hand.
#[test]
fn r7236000_an_engine_refusal_still_ends_the_replay_scored() {
    jackioh_cards::register_all();
    let world = scenario(json!({
        "seed": "replay-fill-coin",
        "active": "p1",
        "turn": 5,
        "p1": { "hand": [COIN_DEF_ID, "core-011"], "mana": 1, "library": ["core-011", "core-003"] },
        "p2": { "library": ["core-008", "core-011"] },
    }))
    .state()
    .clone();
    super::sim_panics::install_panicking_coin();
    let coin = held(&world, COIN_DEF_ID);
    let line = vec![play_instance(&world, &coin)];
    assert_eq!(surcharge_nodes(&world, AI, &line[0]), 0);
    let (replay, _) = replayed(&world, &line, ReplayFill::OFF);
    assert!(!replay.cut, "the world does not offer The Coin's play");
    assert!(
        replay.closed.players[AI].hand.iter().any(|card| card.id == coin),
        "the refused Coin left the hand"
    );
}
