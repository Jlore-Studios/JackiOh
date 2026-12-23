//! R4589000–R4589001: the recursion log on `fixtures::trigger_multipliers` scripts;
//! `infiniteassault-097` in a library turns it on.

use jackioh_engine::recursion_log::{
    DeathRecord, RecursionLog, deaths_since_last_turn, deaths_this_game, deaths_this_turn, played_this_game,
};
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use super::fixtures::trigger_multipliers::{BOLT, DIER, PAWN, register};

/// p1's board: a vanilla unit and stocked library a side, so no turn auto-ends (§2.5) or draw
/// fatigues; `p1` and `p2` add entries.
fn game(p1: Value, p2: Value) -> Scenario {
    register();
    let mut sides = json!({
        "p1": { "field": [{ "def": PAWN, "lane": 5 }], "library": [PAWN, PAWN, PAWN] },
        "p2": { "field": [{ "def": PAWN, "lane": 5 }], "library": [PAWN, PAWN, PAWN] },
    });
    for (seat, extra) in [("p1", p1), ("p2", p2)] {
        if let Value::Object(entries) = extra {
            for (key, value) in entries {
                let side = sides[seat].as_object_mut().expect("a side is an object");
                match (side.get_mut(&key), value) {
                    (Some(Value::Array(list)), Value::Array(more)) => list.extend(more),
                    (_, value) => {
                        side.insert(key, value);
                    }
                }
            }
        }
    }
    scenario(sides)
}

fn instance(card: &CardInstance) -> Value {
    json!({ "pick": "instance", "instanceId": card.id })
}

const RETRY_BOT: &str = "infiniteassault-097";

#[test]
fn r4589000_plays_and_unit_deaths_are_logged() {
    let mut s = game(
        json!({ "field": [{ "def": DIER }], "hand": [BOLT], "library": [RETRY_BOT] }),
        json!({}),
    );
    let dier = s.unit(P1, 1).expect("p1's dier");
    assert!(
        s.state().players[P1].recursion.is_none(),
        "no log before the first play"
    );
    s.play(BOLT, json!({ "targets": [instance(&dier)] }));
    let log = s.state().players[P1].recursion.clone().expect("the log is kept");
    assert_eq!(
        log.played
            .iter()
            .map(|record| record.def_id.clone())
            .collect::<Vec<_>>(),
        vec![BOLT.to_string()],
        "the face-up play is logged"
    );
    assert_eq!(
        log.deaths
            .iter()
            .map(|death| death.def_id.clone())
            .collect::<Vec<_>>(),
        vec![DIER.to_string()],
        "the Unit that died under p1 is logged"
    );
    assert!(!log.deaths[0].radiant, "it died on its base face");
    // The first write opens both logs.
    let other = s.state().players[P2]
        .recursion
        .clone()
        .expect("p2's log opens too");
    assert!(other.played.is_empty() && other.deaths.is_empty());
    // The reads match the log.
    assert_eq!(played_this_game(s.state(), P1).len(), 1);
    assert_eq!(deaths_this_game(s.state(), P1).len(), 1);
    assert_eq!(deaths_this_turn(s.state(), P1).len(), 1);
    assert!(played_this_game(s.state(), P2).is_empty());
}

#[test]
fn r4589000_a_game_without_an_infinite_assault_card_logs_nothing() {
    let mut s = game(json!({ "hand": [BOLT] }), json!({}));
    s.play(
        BOLT,
        json!({ "targets": [json!({ "pick": "hero", "player": "p2" })] }),
    );
    assert!(s.state().players[P1].recursion.is_none());
    assert!(s.state().players[P2].recursion.is_none());
    assert!(deaths_this_game(s.state(), P1).is_empty());
}

#[test]
fn r4589000_a_trap_set_face_down_is_not_logged() {
    let mut s = game(
        json!({ "hand": [BOLT, "classic-014"], "library": [RETRY_BOT] }),
        json!({}),
    );
    s.play(
        BOLT,
        json!({ "targets": [json!({ "pick": "hero", "player": "p2" })] }),
    );
    s.play("classic-014", json!({ "zone": 1 }));
    let played = played_this_game(s.state(), P1);
    assert_eq!(
        played
            .iter()
            .map(|record| record.def_id.clone())
            .collect::<Vec<_>>(),
        vec![BOLT.to_string()],
        "the face-down set is no face-up play (R451)"
    );
}

#[test]
fn r4589001_since_last_turn_reads_this_turn_and_the_one_before() {
    let mut s = game(
        json!({ "field": [{ "def": DIER }], "hand": [BOLT], "library": [RETRY_BOT] }),
        json!({ "field": [{ "def": DIER }], "hand": [BOLT], "library": [PAWN] }),
    );
    let mine = s.unit(P1, 1).expect("p1's dier");
    s.play(BOLT, json!({ "targets": [instance(&mine)] }));
    s.end_turn();
    let theirs = s.unit(P2, 1).expect("p2's dier");
    s.play(BOLT, json!({ "targets": [instance(&theirs)] }));
    // p2's turn: p1's death was last turn, p2's this turn.
    assert!(deaths_this_turn(s.state(), P1).is_empty());
    assert_eq!(deaths_since_last_turn(s.state(), P1).len(), 1);
    assert_eq!(deaths_this_turn(s.state(), P2).len(), 1);
    assert_eq!(deaths_since_last_turn(s.state(), P2).len(), 1);
    s.end_turn();
    // A turn on, p1's death predates "since your last turn"; p2's was last turn.
    assert!(deaths_this_turn(s.state(), P1).is_empty());
    assert!(deaths_since_last_turn(s.state(), P1).is_empty());
    assert!(deaths_this_turn(s.state(), P2).is_empty());
    assert_eq!(deaths_since_last_turn(s.state(), P2).len(), 1);
}

#[test]
fn r8817000_a_death_record_keeps_the_token_s_face() {
    let x = AttackHealth { attack: 6, health: 6 };
    let mut s = game(
        json!({
            "field": [{ "def": "core-t-rush", "statsOverride": x }, { "def": DIER }],
            "hand": [BOLT, BOLT],
            "library": [RETRY_BOT],
        }),
        json!({}),
    );
    for lane in [1, 2] {
        let unit = s.unit(P1, lane).expect("a Unit of p1's");
        s.card_mut(&unit).damage = s.stats(&unit).max_health - 1;
        s.play(BOLT, json!({ "targets": [instance(&unit)] }));
    }
    let faces: Vec<_> = deaths_this_game(s.state(), P1)
        .iter()
        .map(|death| death.token_face.and_then(|face| face.stats_override))
        .collect();
    assert_eq!(
        faces,
        vec![Some(x), None],
        "the token's, and none for a card of its own size"
    );
}

#[test]
fn r8817000_the_hash_leaves_out_a_reported_face() {
    use jackioh_engine::replay::hash_state;
    use jackioh_engine::testkit::golden::hashed_state_text;
    use jackioh_engine::zones::TokenFace;

    let face = Some(TokenFace {
        stats_override: Some(AttackHealth { attack: 6, health: 6 }),
        armor_override: None,
    });
    let s = game(json!({}), json!({}));
    let holding = |token_face: Option<TokenFace>, waits: bool| {
        let mut state = s.state().clone();
        if waits {
            state.dispatch.push(DispatchItem {
                id: "e1".into(),
                seq: 1,
                event: GameEvent::Destroyed {
                    instance_id: "c9".into(),
                    def_id: "core-t-bread".into(),
                    owner: P1,
                    controller: P1,
                    attack: 6,
                    max_health: 6,
                    killer_id: None,
                    radiant: None,
                    animated: None,
                    died_as: None,
                    token_face,
                    via: None,
                },
            });
        } else {
            state.players[P1].recursion = Some(RecursionLog {
                deaths: vec![DeathRecord {
                    def_id: "core-t-bread".into(),
                    radiant: false,
                    turn: 1,
                    token_face,
                }],
                ..RecursionLog::default()
            });
        }
        state
    };
    for waits in [false, true] {
        let (with, bare) = (holding(face, waits), holding(None, waits));
        assert_ne!(json!(with), json!(bare), "the state holds it");
        assert_eq!(hash_state(&with), hash_state(&bare), "waits: {waits}");
        assert_eq!(hashed_state_text(&with), hashed_state_text(&bare));
    }
}
