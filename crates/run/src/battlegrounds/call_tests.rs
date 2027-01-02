//! `bg_call`: what it adds to the functions it answers with.

use super::call::{BgAnswer, BgCall, bg_call};
use super::testing::{Lobby, botted, entry};
use super::{
    BgAction, BgPhase, BgPuzzle, BgPuzzleCard, BgPuzzleGoal, BgPuzzlePosition, BgPuzzleSide, BgState, BgStep,
    bg_all_ready, bg_puzzle_seeds,
};
use crate::config::BG_LANES;
use jackioh_engine::PlayerId;

fn bots(lobby: &Lobby, salt: &str) -> BgState {
    let call = BgCall::Bots {
        state: Box::new(lobby.state.clone()),
        salt: salt.into(),
    };
    match bg_call(call, &lobby.content) {
        BgAnswer::State { state } => *state,
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_bots_call_stops_before_the_phase_ends() {
    let mut lobby = botted("call", 4);
    lobby.state = bots(&lobby, "heroes");
    assert_eq!(lobby.state.phase, BgPhase::Hero);
    assert!(bg_all_ready(&lobby.state));
    lobby.end();
    // A person's seat is left alone, and holds the phase open.
    lobby.seat_mut(0).bot = None;
    lobby.state = bots(&lobby, "shop");
    assert_eq!((lobby.state.phase, lobby.state.round), (BgPhase::Shop, 1));
    assert_eq!(lobby.seat(0).counts.actions, 0);
    assert!(lobby.state.seats[1..].iter().all(|seat| seat.ready) && !lobby.seat(0).ready);
}

#[test]
fn the_bots_call_salts_each_entry_apart() {
    let mut lobby = botted("salts", 4);
    lobby.end();
    // Rich enough to refresh once they have bought all they take.
    for seat in &mut lobby.state.seats {
        seat.gold = 40;
    }
    let once = bots(&lobby, "one");
    assert_eq!(once, bots(&lobby, "one"));
    // What it draws moves with the salt: a bot's refresh deals another shop.
    assert!((0..10).any(|salt| bots(&lobby, &salt.to_string()).seats != once.seats));
}

#[test]
fn a_refused_step_is_an_answer() {
    let lobby = Lobby::new("refused", 2);
    let call = BgCall::Step {
        state: Box::new(lobby.state.clone()),
        entry: entry(
            9,
            BgStep::Act {
                seat: 0,
                action: BgAction::Buy { uid: 9999 },
            },
        ),
    };
    let refusal = "That card is not in your shop.".to_string();
    assert_eq!(bg_call(call, &lobby.content), BgAnswer::Refused { refusal });
}

#[test]
fn a_seat_is_told_of_its_own_fight_and_can_play_it_again() {
    let mut lobby = Lobby::new("fight", 3);
    lobby.field_strong(0);
    lobby.end();
    let fight_of = |seat| {
        let call = BgCall::Fight {
            state: Box::new(lobby.state.clone()),
            seat,
        };
        match bg_call(call, &lobby.content) {
            BgAnswer::Fight { fight } => fight.map(|fight| *fight),
            other => panic!("{other:?}"),
        }
    };
    for seat in 0..3 {
        let fight = fight_of(seat).expect("each of three fights");
        // The one a ghost stands in for is not in that fight.
        let pair = lobby
            .state
            .fights
            .iter()
            .map(|fight| fight.pair)
            .find(|pair| pair.a == seat || (pair.b == seat && !pair.ghost))
            .expect("its pair");
        let (side, foe) = if pair.a == seat {
            (PlayerId::P1, pair.b)
        } else {
            (PlayerId::P2, pair.a)
        };
        assert_eq!(
            (fight.side, fight.foe.seat, fight.foe.ghost),
            (side, foe, pair.ghost)
        );
        let call = BgCall::ReplayCombat {
            input: Box::new(fight.input.clone()),
            seat: PlayerId::P1,
        };
        let BgAnswer::Replay { replay } = bg_call(call, &lobby.content) else {
            panic!("no replay");
        };
        assert_eq!(replay.result, fight.result);
    }
    assert_eq!(fight_of(3), None);
}

#[test]
fn a_lobby_that_has_fought_crosses_by_json() {
    let mut lobby = botted("json", 4);
    lobby.end();
    lobby.state = bots(&lobby, "shop");
    lobby.end();
    assert_eq!(lobby.state.phase, BgPhase::Combat);
    let call = BgCall::View {
        state: Box::new(lobby.state.clone()),
        seat: 0,
    };
    let text = serde_json::to_string(&call).expect("a call in JSON");
    assert_eq!(
        serde_json::from_str::<BgCall>(&text).expect("the same call"),
        call
    );
}

#[test]
fn the_puzzle_calls_answer() {
    let content = Lobby::new("puzzle", 2).content;
    let BgAnswer::PuzzleVersion { version } = bg_call(BgCall::PuzzleVersion, &content) else {
        panic!("no version");
    };
    let side = |id: &str| {
        let mut board = vec![None; BG_LANES];
        board[0] = Some(BgPuzzleCard {
            id: id.into(),
            ..BgPuzzleCard::default()
        });
        BgPuzzleSide {
            tier: 2,
            health: 1,
            hero: "bg-hero-mr-vanilla".into(),
            board,
            backrow: vec![None; BG_LANES],
            ..BgPuzzleSide::default()
        }
    };
    let puzzle = Box::new(BgPuzzle {
        version,
        position: BgPuzzlePosition {
            round: 1,
            solver: side("bg-krul"),
            enemy: side("bg-a-wee-whelp"),
            ..BgPuzzlePosition::default()
        },
        goal: BgPuzzleGoal::Win,
        seeds: bg_puzzle_seeds("call"),
    });
    let log = vec![BgAction::Move { uid: 1, lane: 3 }];
    // Through JSON, as the browser's call comes.
    let through = |call: BgCall| {
        let text = serde_json::to_string(&call).expect("a call in JSON");
        bg_call(serde_json::from_str(&text).expect("the same call"), &content)
    };
    let BgAnswer::State { state } = through(BgCall::PuzzleTurn {
        puzzle: puzzle.clone(),
        log: log.clone(),
    }) else {
        panic!("no turn");
    };
    assert!(state.seats[0].board[2].is_some());
    let BgAnswer::PuzzleVerdict { verdict } = through(BgCall::PuzzleVerdict {
        puzzle: puzzle.clone(),
        log: log.clone(),
    }) else {
        panic!("no verdict");
    };
    assert!(verdict.solved);
    let BgAnswer::PuzzleTable { table } = through(BgCall::PuzzleTable {
        puzzle: puzzle.clone(),
        log: log.clone(),
    }) else {
        panic!("no table");
    };
    assert!(table.view.own.board[2].is_some() && table.enemy.board[0].is_some());
    let BgAnswer::State { state } = through(BgCall::PuzzleFight {
        puzzle: puzzle.clone(),
        log,
        seed: verdict.watch.seed.clone(),
    }) else {
        panic!("no fight");
    };
    assert_eq!(state.fights[0].input, verdict.watch);
    let refused = through(BgCall::PuzzleVerdict {
        puzzle,
        log: vec![BgAction::Concede],
    });
    let refusal = "action 0: That is no move in a puzzle.".to_string();
    assert_eq!(refused, BgAnswer::Refused { refusal });
}
