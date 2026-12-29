//! R8352000: positions (§17.1): each refusal, ready units, mana and cursor, a JSON round trip.

use jackioh_engine::position::{build_position, check_bounds};
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::catalog::{spell_def, vanilla_catalog};

const TRAP: &str = "pp-trap";

fn setup() {
    let mut defs = vanilla_catalog(2 * DECK_SIZE, 1);
    let trap = spell_def(
        950,
        json!({ "id": TRAP, "name": "Position Trap", "type": "Trap" }),
    );
    defs.insert(trap.id.clone(), trap);
    register_catalog(defs);
}

fn position(value: Value) -> GamePosition {
    let mut base = json!({ "seed": "r8352000", "turn": 9, "active": "p1" });
    if let (Some(base), Some(extra)) = (base.as_object_mut(), value.as_object()) {
        for (key, field) in extra {
            base.insert(key.clone(), field.clone());
        }
    }
    json_as(base)
}

fn refused(value: Value, text: &str) {
    setup();
    match build_position(&position(value)) {
        Ok(_) => panic!("the position built; expected a refusal naming {text:?}"),
        Err(why) => assert!(why.contains(text), "{why:?} names no {text:?}"),
    }
}

#[test]
fn r8352000_refuses_an_unknown_card() {
    refused(
        json!({ "p1": { "hand": ["core-999"] } }),
        "no catalog card matches \"core-999\"",
    );
    refused(
        json!({ "p2": { "field": ["core-999"] } }),
        "no catalog card matches \"core-999\"",
    );
}

#[test]
fn r8352000_refuses_a_lane_out_of_range() {
    refused(
        json!({ "p1": { "field": [{ "def": "fx-1", "lane": 6 }] } }),
        "lane 6 is out of range",
    );
    refused(
        json!({ "p1": { "field": [{ "def": "fx-1", "lane": 0 }] } }),
        "lane 0 is out of range",
    );
}

#[test]
fn r8352000_refuses_a_taken_zone() {
    refused(
        json!({ "p1": { "field": [{ "def": "fx-1", "lane": 2 }, { "def": "fx-2", "lane": 2 }] } }),
        "two cards were given lane 2",
    );
    refused(
        json!({ "p1": { "field": ["fx-1", "fx-2", "fx-3", "fx-4", "fx-5", "fx-6"] } }),
        "the row holds 5 zones",
    );
}

#[test]
fn r8352000_refuses_a_hand_over_the_cap() {
    let hand: Vec<String> = (1..=HAND_CAP + 1).map(|i| format!("fx-{i}")).collect();
    refused(json!({ "p2": { "hand": hand } }), "more than HAND_CAP");
    setup();
    let full: Vec<String> = (1..=HAND_CAP).map(|i| format!("fx-{i}")).collect();
    let state = build_position(&position(json!({ "p2": { "hand": full } }))).expect("a full hand builds");
    assert_eq!(state.players[P2].hand.len() as i32, HAND_CAP);
}

#[test]
fn r8352000_refuses_health_outside_its_bounds() {
    refused(json!({ "p1": { "health": 0 } }), "outside 1 to 99");
    refused(
        json!({ "p2": { "health": PUZZLE_HEALTH_MAX + 1 } }),
        "outside 1 to 99",
    );
    setup();
    let state = build_position(&position(json!({ "p1": { "health": PUZZLE_HEALTH_MAX } }))).expect("builds");
    assert_eq!(state.players[P1].hero.health, PUZZLE_HEALTH_MAX);
}

#[test]
fn r8352000_refuses_mana_past_its_max() {
    refused(
        json!({ "p1": { "mana": PUZZLE_MANA_MAX + 1 } }),
        "outside 0 to 10",
    );
    refused(json!({ "p1": { "mana": -1 } }), "outside 0 to 10");
}

#[test]
fn r8352000_refuses_a_turn_at_the_cap() {
    refused(json!({ "turn": TURN_CAP_PLAYER_TURNS }), "turn 60 is outside");
    refused(json!({ "turn": 0 }), "turn 0 is outside");
    assert!(check_bounds(&position(json!({ "turn": TURN_CAP_PLAYER_TURNS - 1 }))).is_ok());
}

#[test]
fn r8352000_field_units_are_ready_unless_sick() {
    setup();
    let state = build_position(&position(json!({
        "p1": { "field": ["fx-1", { "def": "fx-2", "sick": true }, { "def": "fx-3", "attacked": true }] },
    })))
    .expect("builds");
    let at = |lane: i32| {
        card_at(
            &state,
            ZoneSlot {
                player: P1,
                row: Row::Units,
                lane,
            },
        )
        .expect("a unit")
        .clone()
    };
    let attacks = |lane: i32| {
        let id = at(lane).id;
        legal_actions(&state, P1)
            .into_iter()
            .any(|body| matches!(&body, ActionBody::Attack { attacker_id, .. } if *attacker_id == id))
    };
    assert!(attacks(1), "an entry without `sick` is ready");
    assert!(!attacks(2), "a sick entry waits");
    assert!(!attacks(3), "an entry that attacked waits");
    assert_eq!(at(2).summoned_turn, Some(state.turn));
    assert!(at(3).exertion.attacked);
}

#[test]
fn r8352000_the_cursor_and_mana_are_as_given() {
    setup();
    let state = build_position(&position(json!({
        "rngCursor": 17,
        "p1": { "mana": PUZZLE_MANA_MAX },
        "p2": { "mana": 0, "armor": 3 },
    })))
    .expect("builds");
    assert_eq!(state.rng_cursor, 17);
    const { assert!(PUZZLE_MANA_MAX > MAX_MANA) };
    assert_eq!(state.players[P1].mana.current, PUZZLE_MANA_MAX);
    assert_eq!(state.players[P2].mana.current, 0);
    assert_eq!(state.players[P2].hero.armor, 3);
    assert_eq!((state.turn, state.active, state.phase), (9, P1, Phase::Main));
    let plain = build_position(&position(json!({}))).expect("builds");
    let again = build_position(&position(json!({}))).expect("builds");
    assert_eq!(plain.rng_cursor, again.rng_cursor);
    assert_eq!(hash_state(&plain), hash_state(&again));
}

#[test]
fn r8352000_a_position_round_trips_through_json() {
    setup();
    let given = position(json!({
        "rngCursor": 4,
        "p1": {
            "hand": ["fx-1", { "defId": "fx-2", "radiant": true, "costMod": -1 }],
            "field": [{ "def": "fx-3", "lane": 4, "position": "DEF", "damage": 1, "statsOverride": { "attack": 5, "health": 6 } }],
            "library": ["fx-4", "fx-5"],
            "graveyard": ["fx-6"],
            "health": 12,
            "armor": 2,
            "mana": 7,
        },
        "p2": { "backrow": [{ "def": TRAP, "faceUp": false }], "library": ["fx-7"] },
    }));
    let text = serde_json::to_string(&given).expect("serializes");
    let back: GamePosition = serde_json::from_str(&text).expect("parses");
    assert_eq!(back, given);
    assert!(!text.contains("null"), "{text}");
    let stray: Result<GamePosition, _> =
        serde_json::from_value(json!({ "seed": "s", "turn": 9, "active": "p1", "p1": { "units": [] } }));
    assert!(stray.is_err());
    let state = build_position(&back).expect("builds");
    let library: Vec<&str> = state.players[P1]
        .library
        .iter()
        .map(|card| card.def_id.as_str())
        .collect();
    assert_eq!(library, ["fx-4", "fx-5"]);
    let unit = card_at(
        &state,
        ZoneSlot {
            player: P1,
            row: Row::Units,
            lane: 4,
        },
    )
    .expect("lane 4");
    assert_eq!((unit.position, unit.damage), (Some(Position::Def), 1));
}

/// R9983000 (§3.2): the zones a side lists start Locked, a card standing in one or not, and no Unit is played there.
#[test]
fn r9983000_a_position_starts_with_the_zones_it_locks() {
    setup();
    let state = build_position(&position(json!({
        "p1": { "field": [{ "def": "fx-1", "lane": 2 }], "hand": ["fx-2"], "mana": 5, "lockedUnits": [1, 2] },
        "p2": { "lockedBackrow": [5] },
    })))
    .expect("the position builds");
    let locked: Vec<(PlayerId, Row, i32)> = [P1, P2]
        .into_iter()
        .flat_map(|player| [Row::Units, Row::Backrow].map(|row| (player, row)))
        .flat_map(|(player, row)| (1..=5).map(move |lane| (player, row, lane)))
        .filter(|&(player, row, lane)| is_locked(&state, ZoneSlot { player, row, lane }))
        .collect();
    assert_eq!(
        locked,
        [(P1, Row::Units, 1), (P1, Row::Units, 2), (P2, Row::Backrow, 5)]
    );
    assert!(
        state.players[P1].units[1].is_some(),
        "a card stands in a Locked zone"
    );
    let held = state.players[P1].hand[0].id.clone();
    let plays: Vec<i32> = legal_actions(&state, P1)
        .into_iter()
        .filter_map(|action| match action {
            ActionBody::Play {
                instance_id,
                zone: Some(zone),
                ..
            } if instance_id == held => Some(zone.lane),
            _ => None,
        })
        .collect();
    assert_eq!(plays, [3, 4, 5]);
}

#[test]
fn r9983000_refuses_a_zone_no_side_has() {
    refused(json!({ "p1": { "lockedUnits": [6] } }), "no units zone 6 to lock");
    refused(
        json!({ "p2": { "lockedBackrow": [0] } }),
        "no backrow zone 0 to lock",
    );
}
