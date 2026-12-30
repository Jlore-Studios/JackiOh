//! Vainglorious engine I's play rules (#7772, E31 and E32; R7772004, R7772005) on `vg-play-` fixtures, each
//! called the way its card (VG #195 Black Hands, #196 Certified Throwcon) will call it.

use jackioh_engine::play_rules::{PlayReplacement, pit_first_two_units, units_played_this_turn};
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::harness::{both, live, setup_catalog};

const WALL: &str = "vg-play-wall";
const BRUTE: &str = "vg-play-brute";
const SPARK: &str = "vg-play-spark";
const PLOT: &str = "vg-play-plot";
const HANDS: &str = "vg-play-hands";
const RED_HANDS: &str = "vg-play-red-hands";
const THROW: &str = "vg-play-throw";
const BRIGHT_THROW: &str = "vg-play-bright-throw";
const MAY_THROW: &str = "vg-play-may-throw";
const SCOUT: &str = "vg-play-scout";

const HEALTH: i32 = 20;
const BRUTE_ATTACK: i32 = 8;
const WALL_ATTACK: i32 = 1;

fn def(index: u32, id: &str, type_: &str, stats: (i32, i32)) -> CardDef {
    let face = if type_ == "Unit" {
        json!({ "attack": stats.0, "health": stats.1, "keywords": [], "text": id })
    } else {
        json!({ "keywords": [], "text": id })
    };
    json_as(json!({
        "id": id,
        "index": index.to_string(),
        "name": format!("{id} (play rules fixture)"),
        "set": "Core",
        "type": type_,
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": 0,
        "base": face.clone(),
        "radiant": face,
    }))
}

fn register() {
    setup_catalog();
    let mut catalog: CardDefs = registered_catalog().clone();
    for card in [
        def(7772101, WALL, "Unit", (WALL_ATTACK, HEALTH)),
        def(7772102, BRUTE, "Unit", (BRUTE_ATTACK, HEALTH)),
        def(7772103, SPARK, "Spell", (0, 0)),
        def(7772104, PLOT, "Field Spell", (0, 0)),
        def(7772105, HANDS, "Field Trap", (0, 0)),
        def(7772106, RED_HANDS, "Field Trap", (0, 0)),
        def(7772107, THROW, "Field Spell", (0, 0)),
        def(7772108, SCOUT, "Trap", (0, 0)),
        def(7772109, BRIGHT_THROW, "Field Spell", (0, 0)),
        def(7772110, MAY_THROW, "Field Spell", (0, 0)),
    ] {
        catalog.insert(card.id.clone(), card);
    }
    register_catalog(catalog);
    let mut scripts: IndexMap<String, CardScripts> = registered_scripts().clone();
    scripts.insert(
        HANDS.into(),
        both(Script {
            triggers: vec![pit_first_two_units(Vec::new())],
            ..Script::default()
        }),
    );
    // VG #195's Radiant face: both are given Fragile first.
    scripts.insert(
        RED_HANDS.into(),
        both(Script {
            triggers: vec![pit_first_two_units(vec![Keyword::Fragile])],
            ..Script::default()
        }),
    );
    scripts.insert(
        THROW.into(),
        both(Script {
            static_flags: Some(json_as(json!({
                "replacesPlays": {
                    "defId": SCOUT,
                    "types": ["Unit", "Field Spell"],
                    "keywords": [{ "kind": "Stack" }, { "kind": "Flexible" }],
                }
            }))),
            ..Script::default()
        }),
    );
    // VG #196's Radiant face: the card it makes is Radiant.
    let bright: PlayReplacement = json_as(json!({ "defId": SCOUT, "types": ["Unit"], "radiant": true }));
    scripts.insert(
        BRIGHT_THROW.into(),
        both(Script {
            static_flags: Some(StaticFlags {
                replaces_plays: Some(bright),
                ..StaticFlags::default()
            }),
            ..Script::default()
        }),
    );
    // VG #196 since #10232: its player's choice (R10232002).
    let offered: PlayReplacement = json_as(json!({
        "defId": SCOUT,
        "types": ["Unit", "Field Spell"],
        "keywords": [{ "kind": "Stack" }, { "kind": "Flexible" }],
        "optional": true,
    }));
    scripts.insert(
        MAY_THROW.into(),
        both(Script {
            static_flags: Some(StaticFlags {
                replaces_plays: Some(offered),
                ..StaticFlags::default()
            }),
            ..Script::default()
        }),
    );
    register_scripts(scripts);
}

/// `active`'s main phase: p1 holds `p1_backrow`, the active player `hand`.
fn board(seed: &str, active: &str, p1_backrow: Value, hand: Value) -> Scenario {
    register();
    let (p1_hand, p2_hand) = if active == "p1" {
        (hand, json!([]))
    } else {
        (json!([]), hand)
    };
    let mut s = scenario(json!({
        "seed": seed,
        "active": active,
        "p1": { "field": [], "backrow": p1_backrow, "hand": p1_hand, "library": [WALL, WALL, WALL, WALL] },
        "p2": { "field": [], "hand": p2_hand, "library": [WALL, WALL, WALL, WALL] },
    }));
    for player in [P1, P2] {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s
}

fn hand_card(s: &Scenario, player: PlayerId, def_id: &str) -> String {
    s.hand(player)
        .into_iter()
        .find(|card| card.def_id == def_id)
        .map(|card| card.id)
        .unwrap_or_else(|| panic!("{player} holds no {def_id}"))
}

fn damage_on(s: &Scenario, player: PlayerId, lane: i32) -> i32 {
    s.unit_at(player, lane).damage
}

mod r7772004_black_hands_pits_the_first_two_units_a_player_plays_each_turn {
    use super::*;

    #[test]
    fn r7772004_the_second_unit_played_reveals_it_and_attacks_the_first() {
        let mut s = board("r7772004-a", "p2", json!([HANDS]), json!([WALL, BRUTE]));
        let hands = s.backrow(P1, 1).expect("Black Hands is set").id;
        assert_ne!(live(s.state(), &hands).face_up, Some(true));
        let wall = hand_card(&s, P2, WALL);
        s.play(wall.as_str(), json!({ "zone": 1 }));
        assert_eq!(damage_on(&s, P2, 1), 0);
        assert_ne!(live(s.state(), &hands).face_up, Some(true));
        let brute = hand_card(&s, P2, BRUTE);
        s.play(brute.as_str(), json!({ "zone": 2 }));
        assert_eq!(units_played_this_turn(s.state(), P2).len(), 2);
        assert_eq!(damage_on(&s, P2, 1), BRUTE_ATTACK);
        assert_eq!(damage_on(&s, P2, 2), WALL_ATTACK);
        // A Field Trap: it stays, face-up.
        let hands = live(s.state(), &hands);
        assert_eq!(hands.zone.z(), ZoneName::Field);
        assert_eq!(hands.face_up, Some(true));
    }

    #[test]
    fn r7772004_face_up_it_pits_the_first_two_again_each_turn_and_never_a_third_or_its_own_sides() {
        let mut s = board(
            "r7772004-b",
            "p2",
            json!([{ "def": HANDS, "faceUp": true }]),
            json!([WALL, BRUTE, BRUTE]),
        );
        let wall = hand_card(&s, P2, WALL);
        s.play(wall.as_str(), json!({ "zone": 1 }));
        let brutes: Vec<String> = s
            .hand(P2)
            .into_iter()
            .filter(|card| card.def_id == BRUTE)
            .map(|card| card.id)
            .collect();
        s.play(brutes[0].as_str(), json!({ "zone": 2 }));
        assert_eq!(damage_on(&s, P2, 1), BRUTE_ATTACK);
        s.play(brutes[1].as_str(), json!({ "zone": 3 }));
        assert_eq!(damage_on(&s, P2, 1), BRUTE_ATTACK);
        assert_eq!(damage_on(&s, P2, 3), 0);
        // Its own side's plays are not pitted.
        let mut mine = board(
            "r7772004-c",
            "p1",
            json!([{ "def": HANDS, "faceUp": true }]),
            json!([WALL, BRUTE]),
        );
        let wall = hand_card(&mine, P1, WALL);
        mine.play(wall.as_str(), json!({ "zone": 1 }));
        let brute = hand_card(&mine, P1, BRUTE);
        mine.play(brute.as_str(), json!({ "zone": 2 }));
        assert_eq!(damage_on(&mine, P1, 1), 0);
    }

    #[test]
    fn r7772004_its_radiant_face_gives_both_fragile_first_so_the_blows_destroy_both() {
        let mut s = board("r7772004-d", "p2", json!([RED_HANDS]), json!([WALL, BRUTE]));
        let wall = hand_card(&s, P2, WALL);
        s.play(wall.as_str(), json!({ "zone": 1 }));
        let brute = hand_card(&s, P2, BRUTE);
        s.play(brute.as_str(), json!({ "zone": 2 }));
        assert_eq!(live(s.state(), &wall).zone.z(), ZoneName::Graveyard);
        assert_eq!(live(s.state(), &brute).zone.z(), ZoneName::Graveyard);
    }
}

mod r7772005_an_aura_replaces_its_controllers_plays_by_a_given_card {
    use super::*;

    #[test]
    fn r7772005_a_unit_or_field_spell_played_becomes_the_given_card_with_its_keywords() {
        let mut s = board("r7772005-a", "p1", json!([THROW]), json!([WALL, PLOT, SPARK]));
        let wall = hand_card(&s, P1, WALL);
        s.play(wall.as_str(), json!({ "zone": 1 }));
        assert!(s.unit(P1, 1).is_none());
        let scouts: Vec<CardInstance> = (1..=5)
            .filter_map(|lane| s.backrow(P1, lane))
            .filter(|card| card.def_id == SCOUT)
            .collect();
        assert_eq!(scouts.len(), 1);
        let scout = &scouts[0];
        assert!(scout.granted_keywords.contains(&Keyword::Stack));
        assert!(scout.granted_keywords.contains(&Keyword::Flexible));
        assert!(!scout.radiant);
        let plot = hand_card(&s, P1, PLOT);
        s.play(plot.as_str(), json!({ "zone": 4 }));
        let scouts = (1..=5)
            .filter_map(|lane| s.backrow(P1, lane))
            .filter(|card| card.def_id == SCOUT)
            .count();
        assert_eq!(scouts, 2);
        // A Spell is not reached.
        let spark = hand_card(&s, P1, SPARK);
        s.play(spark.as_str(), json!({}));
        assert_eq!(live(s.state(), &spark).zone.z(), ZoneName::Graveyard);
    }

    #[test]
    fn r7772005_the_opponents_plays_are_not_replaced_and_a_radiant_aura_makes_it_radiant() {
        let mut s = board("r7772005-b", "p2", json!([THROW]), json!([WALL]));
        let wall = hand_card(&s, P2, WALL);
        s.play(wall.as_str(), json!({ "zone": 1 }));
        assert_eq!(s.unit_at(P2, 1).def_id, WALL);
        let mut s = board("r7772005-c", "p1", json!([BRIGHT_THROW]), json!([WALL]));
        let wall = hand_card(&s, P1, WALL);
        s.play(wall.as_str(), json!({ "zone": 1 }));
        let scout = (1..=5)
            .filter_map(|lane| s.backrow(P1, lane))
            .find(|card| card.def_id == SCOUT)
            .expect("the play became the Scout");
        assert!(scout.radiant);
    }
}

mod r10232002_an_optional_replacement_is_its_players_choice {
    use super::*;

    fn scouts(s: &Scenario) -> Vec<CardInstance> {
        (1..=5)
            .filter_map(|lane| s.backrow(P1, lane))
            .filter(|card| card.def_id == SCOUT)
            .collect()
    }

    fn swaps_of(s: &Scenario, id: &str) -> Vec<ActionBody> {
        legal_actions(s.state(), P1)
            .into_iter()
            .filter(|action| {
                matches!(action, ActionBody::Play { instance_id, face_down: Some(RevealAt::Replaced), .. } if instance_id == id)
            })
            .collect()
    }

    #[test]
    fn r10232002_a_unit_may_be_played_as_itself_or_as_the_given_card_in_a_backrow_zone() {
        let mut s = board("r10232002-a", "p1", json!([MAY_THROW]), json!([WALL, WALL]));
        let ids: Vec<String> = s.hand(P1).into_iter().map(|card| card.id).collect();
        s.play(ids[0].as_str(), json!({ "zone": 1 }));
        assert_eq!(s.unit_at(P1, 1).def_id, WALL);
        assert!(scouts(&s).is_empty());

        let swaps = swaps_of(&s, &ids[1]);
        assert!(!swaps.is_empty());
        let mana = s.state().players[P1].mana.current;
        s.act(swaps[0].clone(), P1, "the swap");
        let made = scouts(&s);
        assert_eq!(made.len(), 1);
        assert!(made[0].granted_keywords.contains(&Keyword::Stack));
        assert!(made[0].granted_keywords.contains(&Keyword::Flexible));
        assert!(made[0].set_as.is_none(), "a Trap of its own, not a set Unit");
        assert!(
            s.state().players[P1].mana.current <= mana,
            "the card's own price is paid"
        );
        let ActionBody::Play { zone: Some(zone), .. } = &swaps[0] else {
            panic!("the swap names its zone");
        };
        assert_eq!(
            s.backrow(P1, zone.lane).map(|card| card.def_id),
            Some(SCOUT.to_string())
        );
    }

    #[test]
    fn r10232002_a_field_spell_too_never_a_spell_and_never_the_opponents() {
        let s = board("r10232002-b", "p1", json!([MAY_THROW]), json!([PLOT, SPARK]));
        assert!(!swaps_of(&s, &hand_card(&s, P1, PLOT)).is_empty());
        assert!(swaps_of(&s, &hand_card(&s, P1, SPARK)).is_empty());
        let s = board("r10232002-c", "p2", json!([MAY_THROW]), json!([WALL]));
        assert!(!legal_actions(s.state(), P2).iter().any(|action| matches!(
            action,
            ActionBody::Play {
                face_down: Some(_),
                ..
            }
        )));
    }

    #[test]
    fn r10232002_the_swap_is_refused_with_no_such_aura() {
        let s = board("r10232002-d", "p1", json!([]), json!([WALL]));
        let id = hand_card(&s, P1, WALL);
        assert!(swaps_of(&s, &id).is_empty());
        let swap: ActionBody = json_as(
            json!({ "type": "play", "instanceId": id, "zone": { "row": "backrow", "lane": 1 }, "faceDown": "replaced" }),
        );
        let refused = reduce(s.state(), &Action::new(swap, P1, "swap-refused"));
        assert!(refused.error.is_some());
    }
}
