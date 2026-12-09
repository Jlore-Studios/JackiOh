//! SPEC §8.15 S++ #9 Circle Back Next Q (R3556000).
//! Face-up permanents go Dormant.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-009";

fn circle_back(side: ScopeSide) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            vec![dormant_all(DormantAllArgs {
                scope: BoardScope {
                    side: Some(side),
                    rows: Some(vec![Row::Units, Row::Backrow]),
                    ..BoardScope::default()
                },
                turns: param(&*ctx, "turns"),
            })]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: circle_back(ScopeSide::Any),
        radiant: circle_back(ScopeSide::Enemy),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::{filler, scenario};

    const UNIT: &str = "stand-in (1) 2/2";
    const FIELD_SPELL: &str = "stand-in (2) Field Spell";
    const TRAP: &str = "stand-in (1) Trap";
    const TURNS: i32 = 3;

    fn board(radiant: bool, their_unit: Value) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "hand": [{ "def": ID, "radiant": radiant }],
                "field": [UNIT],
                "backrow": [{ "def": FIELD_SPELL, "faceUp": true }, TRAP],
                "library": filler(8),
            },
            "p2": {
                "field": [their_unit],
                "backrow": [{ "def": FIELD_SPELL, "faceUp": true }, TRAP],
                "library": filler(8),
            },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    fn cast(radiant: bool) -> Scenario {
        let mut s = board(radiant, json!(UNIT));
        s.play(ID, json!({}));
        s
    }

    fn permanents(s: &Scenario, player: PlayerId) -> [CardInstance; 2] {
        [
            s.unit_at(player, 1),
            must(s.backrow(player, 1), "a face-up Field Spell"),
        ]
    }

    fn set_trap(s: &Scenario, player: PlayerId) -> CardInstance {
        must(s.backrow(player, 2), "a set Trap")
    }

    mod base {
        use super::*;

        #[test]
        fn r3556000_every_unit_and_face_up_permanent_on_both_sides_goes_dormant_for_3_turns() {
            let s = cast(false);
            for player in [P1, P2] {
                for card in permanents(&s, player) {
                    let def_id = &card.def_id;
                    assert_eq!(slumber_turns_of(&card), Some(TURNS), "{player}'s {def_id}");
                }
            }
        }

        #[test]
        fn r3556000_face_down_cards_are_passed_by() {
            let s = cast(false);
            for player in [P1, P2] {
                assert!(
                    !is_slumbering(&set_trap(&s, player)),
                    "{player}'s set Trap stays awake"
                );
            }
        }

        #[test]
        fn a_unit_wakes_at_its_controllers_third_turn_start() {
            let mut s = cast(false);
            let theirs = s.unit_at(P2, 1).id;
            for _ in 0..TURNS {
                crate::next_turn_of(&mut s, P2);
            }
            assert!(!is_slumbering(s.card(theirs.as_str())));
        }

        #[test]
        fn it_does_not_wake_before_its_controllers_third_turn_start() {
            let mut s = cast(false);
            let theirs = s.unit_at(P2, 1).id;
            for _ in 0..TURNS - 1 {
                crate::next_turn_of(&mut s, P2);
            }
            let unit = s.card(theirs.as_str());
            assert!(is_slumbering(unit));
            assert_eq!(slumber_turns_of(unit), Some(1));
        }

        #[test]
        fn r3556000_a_card_dormant_already_keeps_its_countdown() {
            let mut s = board(false, json!({ "def": UNIT, "slumber": { "turns": 1 } }));
            s.play(ID, json!({}));
            assert_eq!(slumber_turns_of(&s.unit_at(P2, 1)), Some(1));
        }

        #[test]
        fn reads_its_turns_param() {
            let mut s = board(false, json!(UNIT));
            set_param(s.card_mut(ID), "turns", 2);
            s.play(ID, json!({}));
            for player in [P1, P2] {
                for card in permanents(&s, player) {
                    assert_eq!(slumber_turns_of(&card), Some(2));
                }
            }
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r3556000_only_the_enemys_units_and_face_up_permanents_go_dormant() {
            let s = cast(true);
            for card in permanents(&s, P2) {
                let def_id = &card.def_id;
                assert_eq!(slumber_turns_of(&card), Some(TURNS), "p2's {def_id}");
            }
        }

        #[test]
        fn your_own_units_and_permanents_stay_awake() {
            let s = cast(true);
            for card in permanents(&s, P1) {
                let def_id = &card.def_id;
                assert!(!is_slumbering(&card), "p1's {def_id}");
            }
        }

        #[test]
        fn r3556000_face_down_enemy_cards_are_passed_by() {
            let s = cast(true);
            assert!(!is_slumbering(&set_trap(&s, P2)));
        }
    }
}
