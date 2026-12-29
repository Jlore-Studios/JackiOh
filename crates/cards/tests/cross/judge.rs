//! §10.7's judge with the real cards (#9991): the AI's own evaluation decides (R9991000), what it decided stays
//! with the action (R9991001), and Pareto's bar is close to the best (R9991002).

use jackioh_engine::duos::*;
use jackioh_engine::subsystems::scorer::concealed_copy;
use jackioh_engine::subsystems::{judge_play, optimal_play_ids, recorded, recorded_duos};
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;
use jackioh_engine::wire::DuosSeat::A1;
use jackioh_engine::wire::JudgeVerdict;

const ZEPHRYS: &str = "core-097";
const PARETO: &str = "meditative-071";
const OFFLOADING: &str = "meditativeplus-018";
const TRUE_STRIKE: &str = "core-044";
const SCOUT_MINE: &str = "vainglorious-115";
const HIT_JOB: &str = "core-016";
const VANILLA: &str = "core-008";
const FILLER: &str = "core-005";
/// What another judge would have offered.
const OTHERS: [&str; 3] = ["core-001", "core-002", "core-003"];

fn board(p1: Value, p2: Value) -> GameState {
    jackioh_cards::register_all();
    scenario(json!({ "seed": "cross-judge", "p1": p1, "p2": p2 })).state().clone()
}

fn play_of(state: &GameState, player: PlayerId, def_id: &str) -> Action {
    let body = legal_actions(state, player)
        .into_iter()
        .find(|body| {
            matches!(body, ActionBody::Play { instance_id, .. }
                if find_instance(state, instance_id).is_some_and(|card| card.def_id == def_id))
        })
        .expect("a legal play");
    Action::new(body, player, format!("play-{def_id}"))
}

/// Applied, and as its log keeps it.
fn taken(state: &GameState, action: Action) -> (GameState, Action) {
    let result = reduce(state, &action);
    assert!(result.error.is_none(), "{:?}", result.error);
    let action = recorded(action, &result.state);
    (result.state, action)
}

fn offered(state: &GameState) -> Vec<String> {
    let pending = serde_json::to_value(state.pending.as_ref().expect("the Discover is open")).expect("json");
    let text = pending.to_string();
    let mut ids: Vec<String> = Vec::new();
    for def in jackioh_cards::CATALOG.values() {
        if text.contains(&format!("\"{}\"", def.id)) && def.id != ZEPHRYS {
            ids.push(def.id.clone());
        }
    }
    ids
}

fn sorted(mut ids: Vec<String>) -> Vec<String> {
    ids.sort();
    ids
}

/// The log a game leaves when its judge decided otherwise than this build's.
fn judged_otherwise(mut action: Action) -> Action {
    action.judged = vec![JudgeVerdict::Cards { ids: OTHERS.map(String::from).to_vec() }];
    action
}

#[test]
fn r9991001_a_game_judged_otherwise_folds_to_the_state_it_reached() {
    let start = board(json!({ "hand": [ZEPHRYS], "mana": 5 }), json!({ "field": [VANILLA] }));
    let action = play_of(&start, P1, ZEPHRYS);

    let (now, kept) = taken(&start, action.clone());
    let [JudgeVerdict::Cards { ids }] = kept.judged.as_slice() else {
        panic!("one ranking is kept: {:?}", kept.judged);
    };
    assert_eq!(sorted(offered(&now)), sorted(ids.clone()));

    // An older build's judge offered three other cards; this build's fold offers those.
    let (then, again) = taken(&start, judged_otherwise(action.clone()));
    assert_eq!(sorted(offered(&then)), sorted(OTHERS.map(String::from).to_vec()));
    assert_ne!(hash_state(&then), hash_state(&now), "PREMISE: the judges differ");
    let folded = reduce(&start, &again).state;
    assert_eq!(hash_state(&folded), hash_state(&then));

    // Kept through the log's JSON, and absent where the judge decided nothing.
    let text = serde_json::to_string(&again).expect("json");
    assert_eq!(serde_json::from_str::<Action>(&text).expect("an action"), again);
    let plain = serde_json::to_string(&action).expect("json");
    assert!(!plain.contains("judged"), "{plain}");
}

#[test]
fn r9991001_a_log_from_before_verdicts_were_kept_is_judged_afresh() {
    let start = board(json!({ "hand": [ZEPHRYS], "mana": 5 }), json!({ "field": [VANILLA] }));
    let action = play_of(&start, P1, ZEPHRYS);
    let (now, _) = taken(&start, action.clone());

    // A verdict of another kind, or one naming no card, answers nothing.
    for judged in [
        vec![JudgeVerdict::Optimal { optimal: true }],
        vec![JudgeVerdict::Cards { ids: vec!["no-such-card".to_string()] }],
    ] {
        let odd = Action { judged, ..action.clone() };
        assert_eq!(hash_state(&reduce(&start, &odd).state), hash_state(&now));
    }
}

#[test]
fn r9991001_the_autopilots_turn_is_kept_action_by_action() {
    let start = board(
        json!({ "hand": [OFFLOADING, VANILLA, VANILLA], "library": [FILLER, FILLER, FILLER], "mana": 9 }),
        json!({ "library": [FILLER, FILLER] }),
    );
    let (now, kept) = taken(&start, play_of(&start, P1, OFFLOADING));
    let steps = kept.judged.iter().filter(|verdict| matches!(verdict, JudgeVerdict::Piloted { .. })).count();
    assert!(steps >= 2, "{:?}", kept.judged);
    assert_eq!(now.active, P2, "it ended the turn");

    // A judge that would have ended the turn at once.
    let idle =
        Action { judged: vec![JudgeVerdict::Piloted { body: Some(Box::new(ActionBody::EndTurn)) }], ..kept };
    let ended = reduce(&start, &idle).state;
    assert_eq!(ended.active, P2);
    assert!(ended.players[P1].hand.len() > now.players[P1].hand.len(), "nothing more was played");
}

/// Another build's search, which passed over the attack this one makes: the fold plays that build's turn.
#[test]
fn r9991001_a_turn_piloted_by_another_search_folds_to_its_recorded_state() {
    let start = board(
        json!({ "hand": [OFFLOADING, VANILLA], "field": [VANILLA], "library": [FILLER, FILLER, FILLER], "mana": 9 }),
        json!({ "hand": [FILLER], "library": [FILLER, FILLER] }),
    );
    let action = play_of(&start, P1, OFFLOADING);
    let (now, _) = taken(&start, action.clone());

    let play = play_of(&start, P1, VANILLA).body;
    let piloted = |body: &ActionBody| JudgeVerdict::Piloted { body: Some(Box::new(body.clone())) };
    let otherwise = Action { judged: vec![piloted(&play), piloted(&ActionBody::EndTurn)], ..action };
    let (then, kept) = taken(&start, otherwise.clone());
    assert_eq!(kept.judged, otherwise.judged, "each verdict was read back and none was asked again");
    assert_eq!(then.active, P2);
    assert_eq!(then.players[P2].hero.health, start.players[P2].hero.health, "it never attacked");
    assert_ne!(hash_state(&then), hash_state(&now), "PREMISE: this build's search plays another turn");
    let logged: Action =
        serde_json::from_str(&serde_json::to_string(&kept).expect("json")).expect("an action");
    assert_eq!(hash_state(&reduce(&start, &logged).state), hash_state(&then));
}

#[test]
fn r9991001_a_search_and_a_view_leave_the_log_nothing() {
    let start =
        board(json!({ "hand": [ZEPHRYS, VANILLA], "mana": 5 }), json!({ "field": [{ "def": PARETO }] }));
    let _ = view_for(&start, P1);
    let _ = optimal_play_ids(&start, P1);
    let (_, kept) = taken(&start, play_of(&start, P1, VANILLA));
    assert!(matches!(kept.judged.as_slice(), [JudgeVerdict::Optimal { .. }]), "{:?}", kept.judged);
}

#[test]
fn r9991001_a_duos_action_keeps_its_duels_verdicts() {
    jackioh_cards::register_all();
    let deck: Vec<String> = (1..=25).map(|n| format!("core-{n:03}")).filter(|id| id != "core-021").collect();
    let deck: Vec<String> = deck.into_iter().chain(["core-026".to_string()]).collect();
    let decks = DuosDecks { a1: deck.clone(), a2: deck.clone(), b1: deck.clone(), b2: deck };
    let mut state = duos_scenario("cross-judge-duos", decks, None);
    let duel = &mut state.duels[A1.duel()];
    let card = new_instance(duel, ZEPHRYS, P1, Zone::Hand { player: P1 });
    duel.players[P1].hand = vec![card];
    duel.players[P1].mana.current = 5;
    let body = play_of(&state.duels[A1.duel()], P1, ZEPHRYS).body;
    let action = DuosAction {
        seat: A1,
        nonce: "duos-zephrys".to_string(),
        body: DuosActionBody::Duel { body },
        judged: Vec::new(),
    };
    let result = duos_reduce(&state, &action);
    assert!(result.error.is_none(), "{:?}", result.error);
    let kept = recorded_duos(action.clone(), &result.state);
    assert!(matches!(kept.judged.as_slice(), [JudgeVerdict::Cards { ids }] if ids.len() == 3));

    let otherwise =
        DuosAction { judged: vec![JudgeVerdict::Cards { ids: OTHERS.map(String::from).to_vec() }], ..action };
    let then = duos_reduce(&state, &otherwise).state;
    assert_eq!(sorted(offered(&then.duels[A1.duel()])), sorted(OTHERS.map(String::from).to_vec()));
}

/// Issue #9991: the old scorer gave a spell that kills one of two enemy Units less than a body with no text.
#[test]
fn r9991002_killing_one_enemy_unit_of_two_is_optimal_over_a_vanilla_body() {
    let state = board(
        json!({ "hand": [HIT_JOB, VANILLA], "mana": 3 }),
        json!({ "field": ["stand-in (3) 7/7", "stand-in (1) 2/2"] }),
    );
    let of = |def_id: &str| {
        let hand = &state.players[P1].hand;
        hand.iter().find(|card| card.def_id == def_id).expect("held").id.clone()
    };
    assert!(judge_play(&state, P1, &of(HIT_JOB)));
    assert!(!judge_play(&state, P1, &of(VANILLA)));
    assert_eq!(optimal_play_ids(&state, P1), vec![of(HIT_JOB)]);
}

/// A play a little under the best is optimal too: the judge's own ties are no finer than its points.
#[test]
fn r9991002_a_play_close_to_the_best_is_optimal() {
    let state = board(json!({ "hand": [VANILLA, VANILLA, TRUE_STRIKE], "mana": 1 }), json!({}));
    let ids: Vec<String> = state.players[P1].hand.iter().map(|card| card.id.clone()).collect();
    assert!(judge_play(&state, P1, &ids[0]) && judge_play(&state, P1, &ids[1]));
}

/// A try's step once judged the scouted hand again, and each card there its own, so one play took minutes.
#[test]
fn r9991000_a_scout_judges_after_an_action_and_never_inside_a_try() {
    let start = board(
        json!({ "hand": [VANILLA], "mana": 5, "backrow": [{ "def": SCOUT_MINE, "faceUp": false }] }),
        json!({ "hand": [VANILLA, TRUE_STRIKE], "mana": 5 }),
    );
    let (_, kept) = taken(&start, play_of(&start, P1, VANILLA));
    assert!(matches!(kept.judged.as_slice(), [JudgeVerdict::Scouted { .. }]), "{:?}", kept.judged);
    let within = concealed_copy(&start, P1);
    let (_, kept) = taken(&within, play_of(&within, P1, VANILLA));
    assert!(kept.judged.is_empty(), "{:?}", kept.judged);
}
