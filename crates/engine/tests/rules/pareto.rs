//! ME-PARETO (docs/meditative-set.md M5, MD-D28–MD-D30): the engine's judge of "the AI optimal move" (R1125)
//! and the Cane's attack (R1126).
//!
//! R1125: while a `StaticFlags.judges_plays` card acts, each opponent play is scored against their other
//! playable cards from their concealed view on the pre-play state. Top score (ties too) is optimal; only
//! plays are judged, with a judge, of a card theirs to play. The verdict is stored on the play, follows a
//! face-down Trap to its fresh id (R227), never reaches a view (§10.8), and the same play twice folds
//! identically.
//!
//! R7774010, R8566011: a set Scout's reveals equal a full judging's, unjudged with no playable card unseen.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

use jackioh_engine::revealed_hand::{is_marked, remark};
use jackioh_engine::subsystems::pareto::{scouted_ids, scouting};
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::combat_judge::{cheap, combat_judge_game, dear, judge, scout, snare};
use crate::rules::fixtures::harness::{
    act, act_ok, back_slot, both, hand_ids, in_hand, put_at, set_library, sink_for, slot, unit_slot,
};

/// P2 to play at turn 4 with 10 mana and the judge watching from P1's backrow.
fn watched(seed: &str) -> GameState {
    let mut state = combat_judge_game(seed, None);
    state.turn = 4;
    state.active = P2;
    state.phase = Phase::Main;
    state.players[P2].mana.current = 10;
    put_at(&mut state, &judge.id, slot(P1, Row::Backrow, 1));
    state
}

fn play_body(state: &GameState, player: PlayerId, instance_id: &str) -> ActionBody {
    plays_in(state, player, instance_id)
        .into_iter()
        .next()
        .unwrap_or_else(|| panic!("no play for {instance_id}"))
}

fn play(state: &GameState, player: PlayerId, instance_id: &str, nonce: &str) -> ReduceResult {
    let body = play_body(state, player, instance_id);
    jackioh_engine::reduce::reduce(state, &Action::new(body, player, nonce.to_string()))
}

#[test]
fn r1125_top_score_optimal_ties_count() {
    let mut state = watched("r1125-top");
    let cheap_card = in_hand(&mut state, &cheap.id, P2, 1).into_iter().next().unwrap();
    let dear_card = in_hand(&mut state, &dear.id, P2, 1).into_iter().next().unwrap();
    // The 5/5 is worth far more than the 1/1: only it is optimal (R9991000).
    assert!(jackioh_engine::subsystems::pareto::judge_play(
        &state,
        P2,
        &dear_card.id
    ));
    assert!(!jackioh_engine::subsystems::pareto::judge_play(
        &state,
        P2,
        &cheap_card.id
    ));

    // Two identical bodies tie at the top: both optimal.
    let mut state = watched("r1125-tie");
    let first = in_hand(&mut state, &cheap.id, P2, 1).into_iter().next().unwrap();
    let second = in_hand(&mut state, &cheap.id, P2, 1).into_iter().next().unwrap();
    assert!(jackioh_engine::subsystems::pareto::judge_play(
        &state, P2, &first.id
    ));
    assert!(jackioh_engine::subsystems::pareto::judge_play(
        &state, P2, &second.id
    ));
}

#[test]
fn r1125_concealed_pre_play_view() {
    let mut state = watched("r1125-concealed");
    in_hand(&mut state, &cheap.id, P1, 1);
    let cheap_card = in_hand(&mut state, &cheap.id, P2, 1).into_iter().next().unwrap();
    let dear_card = in_hand(&mut state, &dear.id, P2, 1).into_iter().next().unwrap();

    // The judge's copy hides what P2 cannot see and keeps what they own.
    let base = jackioh_engine::subsystems::scorer::dry_run_base(&state, P2).expect("P2 can play now");
    assert!(
        base.players[P1]
            .hand
            .iter()
            .all(|card| card.def_id == "zephyrs:hidden-card"),
        "P1's hand is concealed from the copy"
    );
    assert!(base.players[P2].hand.iter().any(|card| card.id == cheap_card.id));
    assert!(base.players[P2].hand.iter().any(|card| card.id == dear_card.id));

    // Stored on the play from the pre-play state: this card, this turn, not optimal.
    let out = play(&state, P2, &cheap_card.id, "n1");
    assert!(out.error.is_none());
    assert_eq!(
        out.state.play_judgement,
        Some(PlayJudgement {
            instance_id: cheap_card.id.clone(),
            optimal: false,
            turn: 4,
        })
    );
    let view = serde_json::to_value(view_for(&out.state, P1)).expect("serializes");
    assert!(view.get("playJudgement").is_none());
}

#[test]
fn r1125_casts_and_unwatched_store_nothing() {
    // No judge on the board, no verdict.
    let mut state = combat_judge_game("r1125-unwatched", None);
    state.turn = 4;
    state.active = P2;
    state.phase = Phase::Main;
    state.players[P2].mana.current = 10;
    let cheap_card = in_hand(&mut state, &cheap.id, P2, 1).into_iter().next().unwrap();
    let out = play(&state, P2, &cheap_card.id, "n1");
    assert!(out.error.is_none());
    assert_eq!(out.state.play_judgement, None);

    // A judge watches, but an attack is no play.
    let mut state = watched("r1125-attack");
    let attacker = put_at(&mut state, &cheap.id, slot(P2, Row::Units, 1));
    let out = jackioh_engine::reduce::reduce(
        &state,
        &Action::new(
            ActionBody::Attack {
                attacker_id: attacker.id.clone(),
                target_id: "hero-p1".to_string(),
            },
            P2,
            "n2".to_string(),
        ),
    );
    assert!(out.error.is_none());
    assert_eq!(out.state.play_judgement, None);
}

#[test]
fn r1125_face_down_trap_keeps_judgement() {
    let mut state = watched("r1125-trap");
    let snare_card = in_hand(&mut state, &snare.id, P2, 1).into_iter().next().unwrap();
    let out = play(&state, P2, &snare_card.id, "n1");
    assert!(out.error.is_none());
    // R227 gave the face-down Trap a fresh id; the judgement followed.
    let judgement = out.state.play_judgement.as_ref().expect("a verdict was stored");
    assert_ne!(judgement.instance_id, snare_card.id);
    assert_eq!(judgement.turn, 4);
    let played: Vec<&GameEvent> = out
        .events
        .iter()
        .filter(|event| matches!(event, GameEvent::CardPlayed { .. }))
        .collect();
    assert_eq!(played.len(), 1);
    let GameEvent::CardPlayed {
        instance_id,
        former_id,
        ..
    } = played[0]
    else {
        panic!("a cardPlayed was collected")
    };
    assert_eq!(instance_id, &judgement.instance_id);
    assert_eq!(former_id.as_ref(), Some(&snare_card.id));
}

#[test]
fn r1125_replay_fold_matches_hash() {
    let mut state = watched("r1125-replay");
    // The dear body stays the better alternative: the cheap play is judged both times.
    in_hand(&mut state, &dear.id, P2, 1);
    let cheap_card = in_hand(&mut state, &cheap.id, P2, 1).into_iter().next().unwrap();
    let first = play(&state, P2, &cheap_card.id, "n1");
    // The second from a log's fold of the state: through JSON, another nonce.
    let restored: GameState =
        serde_json::from_value(serde_json::to_value(&state).expect("serializes")).expect("parses");
    let second = play(&restored, P2, &cheap_card.id, "n2");
    assert!(first.error.is_none());
    assert!(second.error.is_none());
    assert_eq!(
        first.state.play_judgement.as_ref().map(|judged| judged.optimal),
        Some(false),
        "the cheap play was judged"
    );
    // The nonce log is bookkeeping (`hash_state` leaves it out); the rest is the same game.
    assert_eq!(hash_state(&first.state), hash_state(&second.state));
    assert_eq!(
        serde_json::to_value(&first.events).expect("serializes"),
        serde_json::to_value(&second.events).expect("serializes")
    );
}

/// `active` to play, a Scout set for P1, P2 at `mana` of 6, two attackers a side.
fn scouted(seed: &str, active: PlayerId, mana: i32) -> GameState {
    let mut state = combat_judge_game(seed, None);
    state.turn = 4;
    state.active = active;
    state.phase = Phase::Main;
    for player in [P1, P2] {
        state.players[player].auto_end_turn = Some(false);
        for lane in [1, 2] {
            put_at(&mut state, &cheap.id, unit_slot(player, lane));
        }
    }
    state.players[P2].mana.current = mana;
    state.players[P2].mana.max = 6;
    put_at(&mut state, &scout.id, back_slot(P1, 1));
    assert!(scouting(&state, P1), "the Scout stands face-down");
    state
}

fn from(player_id: PlayerId, body: ActionBody) -> ActionInput {
    ActionInput { body, player_id }
}

fn one(state: &mut GameState, def_id: &str) -> String {
    in_hand(state, def_id, P2, 1).remove(0).id
}

/// An attack on the enemy hero: no play, so nothing is judged up front.
fn swing(state: &GameState, lane: i32) -> GameState {
    let player = state.active;
    let attacker = card_at(state, unit_slot(player, lane)).expect("an attacker");
    let body = ActionBody::Attack {
        attacker_id: attacker.id.clone(),
        target_id: format!("hero-{}", opponent_of(player)),
    };
    act(state, from(player, body))
}

/// P2's marked hand cards, in hand order.
fn marked(state: &GameState) -> Vec<String> {
    let mut ids = hand_ids(state, P2);
    ids.retain(|id| is_marked(state, P2, id));
    ids
}

/// P2's playable hand cards, off turn as R8566011 has it.
fn playable(state: &GameState) -> Vec<String> {
    let mut theirs = state.clone();
    if theirs.active != P2 {
        theirs.active = P2;
        theirs.players[P2].mana.current = theirs.players[P2].mana.max;
    }
    let mut ids = hand_ids(state, P2);
    ids.retain(|id| !plays_in(&theirs, P2, id).is_empty());
    ids
}

#[test]
fn r7774010_r8566011_reveals_match_a_full_judging_after_every_action() {
    let mut state = scouted("r7774010-parity", P1, 6);
    for (player, defs) in [
        (
            P1,
            [&dear.id, &cheap.id, &dear.id, &snare.id, &dear.id, &cheap.id],
        ),
        (
            P2,
            [&cheap.id, &dear.id, &snare.id, &cheap.id, &dear.id, &dear.id],
        ),
    ] {
        set_library(&mut state, player, &defs);
    }
    for def_id in [&cheap.id, &snare.id, &dear.id, &cheap.id] {
        one(&mut state, def_id);
    }
    in_hand(&mut state, &dear.id, P1, 2);

    // Actions that left nothing to reveal, and ones that revealed, on P1's and P2's turns.
    let mut nothing_left = [0, 0];
    let mut newly_marked = [0, 0];
    for _ in 0..8 {
        let player = state.active;
        for kind in [
            ActionType::Attack,
            ActionType::Play,
            ActionType::SwitchPosition,
            ActionType::EndTurn,
        ] {
            let Some(body) = jackioh_engine::reduce::legal_actions(&state, player)
                .into_iter()
                .find(|body| body.action_type() == kind)
            else {
                continue;
            };
            let before = marked(&state);
            state = act_ok(&state, from(player, body)).state;
            assert!(
                state.pending.is_none() && state.result.is_none(),
                "the game goes on"
            );

            let judged = scouted_ids(&state, P1);
            let mut expected = hand_ids(&state, P2);
            expected.retain(|id| before.contains(id) || judged.contains(id));
            assert_eq!(marked(&state), expected, "turn {}, after {kind}", state.turn);

            let seat = usize::from(state.active == P2);
            let playable = playable(&state);
            if !playable.is_empty() && playable.iter().all(|id| before.contains(id)) {
                nothing_left[seat] += 1;
            }
            if expected.iter().any(|id| !before.contains(id)) {
                newly_marked[seat] += 1;
            }
        }
        assert_ne!(state.active, player, "the turn ended");
    }
    assert!(scouting(&state, P1), "the Scout stayed set");
    assert!(nothing_left.iter().all(|&count| count > 0), "{nothing_left:?}");
    assert!(newly_marked.iter().all(|&count| count > 0), "{newly_marked:?}");
}

#[test]
fn r7774010_an_unseen_playable_card_is_judged_and_revealed_when_best() {
    // The 5/5 is worth more than the 1/1 (R9991000).
    for active in [P2, P1] {
        let mut state = scouted("r7774010-unseen-best", active, 6);
        let worse = one(&mut state, &cheap.id);
        let best = one(&mut state, &dear.id);
        remark(&mut state, P2, &worse);
        assert_eq!(marked(&state), vec![worse.clone()]);
        assert_eq!(marked(&swing(&state, 1)), vec![worse, best], "{active}'s turn");

        // The unseen one worse: it stays hidden.
        let mut state = scouted("r7774010-unseen-worse", active, 6);
        one(&mut state, &cheap.id);
        let best = one(&mut state, &dear.id);
        remark(&mut state, P2, &best);
        assert_eq!(marked(&swing(&state, 1)), vec![best], "{active}'s turn");
    }
}

#[test]
fn r8566011_an_unseen_card_is_judged_at_full_mana_on_the_scouts_turn() {
    let mut state = scouted("r8566011-full-mana", P1, 0);
    let big = one(&mut state, &dear.id);
    let mut theirs = state.clone();
    theirs.active = P2;
    assert!(
        marked(&swing(&theirs, 1)).is_empty(),
        "spent out on their own turn"
    );
    assert_eq!(marked(&swing(&state, 1)), vec![big]);
}

#[test]
fn r7774010_a_drawn_card_and_a_returned_card_are_revealed_again() {
    let mut state = scouted("r7774010-again", P1, 6);
    let held = one(&mut state, &dear.id);
    remark(&mut state, P2, &held);
    let drawn = set_library(&mut state, P2, &[&cheap.id, &dear.id]).remove(0).id;
    let mut state = act(&state, from(P1, ActionBody::EndTurn));
    assert_eq!(state.active, P2);
    assert_eq!(
        marked(&state),
        vec![held.clone(), drawn.clone()],
        "the draw is revealed"
    );

    let mut card = find_instance(&state, &drawn).cloned().expect("in hand");
    jackioh_engine::zones::remove_from_any_zone(&mut state, &mut card);
    assert_eq!(marked(&state), vec![held.clone()]);
    jackioh_engine::draw::add_to_hand(&mut sink_for(&mut state), &mut card);
    assert_eq!(hand_ids(&state, P2), vec![held.clone(), drawn.clone()]);
    assert_eq!(marked(&state), vec![held.clone()], "back unseen");
    assert_eq!(marked(&swing(&state, 1)), vec![held, drawn], "revealed again");
}

#[test]
fn r7774010_a_hand_with_nothing_left_to_reveal_is_not_judged() {
    for active in [P2, P1] {
        let mut state = scouted("r7774010-unjudged", active, 6);
        // `cheap` with a Cry that counts its trial plays.
        let trials = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&trials);
        let mut scripts = registered_scripts().clone();
        scripts.insert(
            cheap.id.clone(),
            both(Script {
                cry: Some(hook(move |ctx| {
                    if ctx.sink.dry_running {
                        counter.fetch_add(1, SeqCst);
                    }
                    Vec::new()
                })),
                ..Script::default()
            }),
        );
        register_scripts(scripts);
        let counted = one(&mut state, &cheap.id);
        // `dear` is out of reach at full mana.
        let mana = &mut state.players[P2].mana;
        (mana.current, mana.max) = (3, 3);
        one(&mut state, &dear.id);

        let state = swing(&state, 1);
        assert_eq!(marked(&state), vec![counted.clone()]);
        assert!(
            trials.swap(0, SeqCst) > 0,
            "unseen, it is tried on {active}'s turn"
        );

        let state = swing(&state, 2);
        assert_eq!(marked(&state), vec![counted]);
        assert_eq!(
            trials.load(SeqCst),
            0,
            "seen, nothing is tried on {active}'s turn"
        );
    }
}
