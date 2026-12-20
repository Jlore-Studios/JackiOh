//! R8352003: a puzzle's views hide nothing; a normal game's are unchanged.

use jackioh_engine::puzzle::{PuzzleStop, build_puzzle_game};
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::catalog::{spell_def, vanilla_catalog};

const TRAP: &str = "pv-trap";

fn setup() {
    let mut defs = vanilla_catalog(40, 1);
    let trap = spell_def(900, json!({ "id": TRAP, "name": "Probe Trap", "type": "Trap" }));
    defs.insert(trap.id.clone(), trap);
    register_catalog(defs);
}

fn board() -> Value {
    json!({
        "p1": { "hand": ["fx-1"], "field": ["fx-2"], "library": ["fx-3", "fx-4"] },
        "p2": {
            "hand": ["fx-5", "fx-6"],
            "field": ["fx-7"],
            "backrow": [{ "def": TRAP, "faceUp": false }],
            "library": ["fx-8", "fx-9"],
        },
    })
}

/// FNV-1a 64 over a view's JSON.
fn fnv(text: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

fn side(view: &PlayerView, player: PlayerId) -> &SideView {
    if view.you.player == player {
        &view.you
    } else {
        &view.opponent
    }
}

#[test]
fn r8352003_a_puzzle_reveals_hand_backrow_and_libraries_in_order() {
    setup();
    let mut given = board();
    if let Some(fields) = given.as_object_mut() {
        fields.insert("seed".to_string(), json!("r8352003"));
        fields.insert("turn".to_string(), json!(9));
        fields.insert("active".to_string(), json!("p1"));
    }
    let position: GamePosition = json_as(given);
    let state = build_puzzle_game(&position, PuzzleStop::AfterSubmit).expect("builds");
    let view = view_for(&state, P1);
    let enemy = side(&view, P2);
    let HandView::Cards(hand) = &enemy.hand else {
        panic!("the opponent's hand is shown: {:?}", enemy.hand);
    };
    let hand: Vec<&str> = hand.iter().map(|card| card.def_id.as_str()).collect();
    assert_eq!(hand, ["fx-5", "fx-6"]);
    let trap = enemy.backrow.iter().flatten().next().expect("the trap");
    let BackrowView::Public(trap) = trap else {
        panic!("the trap shows face up: {trap:?}");
    };
    assert_eq!(trap.def_id, TRAP);
    for (player, ids) in [(P1, ["fx-3", "fx-4"]), (P2, ["fx-8", "fx-9"])] {
        let library: Vec<&str> = side(&view, player)
            .library
            .as_ref()
            .expect("the library is shown")
            .iter()
            .map(|card| card.def_id.as_str())
            .collect();
        assert_eq!(library, ids, "{player:?}");
    }
    let other = view_for(&state, P2);
    assert!(matches!(side(&other, P1).hand, HandView::Cards(_)));
}

#[test]
fn r8352003_a_normal_game_reveals_nothing_new() {
    setup();
    let s = Scenario::new(&json_as(board()));
    let view = s.view(P1);
    let enemy = side(&view, P2);
    assert!(matches!(enemy.hand, HandView::Count { count: 2 }));
    assert!(matches!(
        enemy.backrow.iter().flatten().next(),
        Some(BackrowView::FaceDown(_))
    ));
    assert!(enemy.library.is_none() && side(&view, P1).library.is_none());
    // Each view as it was at a6bbce006, before puzzles.
    for (seat, hash, len) in [
        (P1, 0xf42a_f796_53d0_a219_u64, 1686),
        (P2, 0xad17_8e72_f202_6aa3, 1898),
    ] {
        let text = serde_json::to_string(&s.view(seat)).expect("serializes");
        assert_eq!((fnv(&text), text.len()), (hash, len), "{seat:?}");
    }
}
