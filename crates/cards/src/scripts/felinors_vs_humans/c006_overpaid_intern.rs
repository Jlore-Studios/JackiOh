//! SPEC §8.14 FvH #6 Overpaid Intern (R5235000).
//! Tradable is the catalog's keyword (R1838000). The Cry (R1) takes one enemy backrow card picked with the
//! play (R81), a face-down Trap among them; base destroys it (§6.3), Radiant steals it (§6.3 Steal, R15: its
//! own lane on the thief's side if free, else the first free zone; none, and it is destroyed, R4205000). No
//! enemy backrow card: the Cry does nothing (R90).

use jackioh_engine::effects::{destroy, steal};
use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-006";

fn targets() -> Vec<TargetDecl> {
    vec![TargetDecl {
        aim: Some(TargetAim::Harm),
        ..TargetDecl::target(1, 1, json!({ "side": "enemy", "of": ["backrow"] }))
    }]
}

pub fn script() -> CardScripts {
    CardScripts {
        base: Script {
            targets: targets(),
            cry: Some(hook(|_ctx| vec![destroy(json_as(json!({ "target": { "of": "chosen" } })))])),
            ..Script::default()
        },
        radiant: Script {
            targets: targets(),
            cry: Some(hook(|_ctx| vec![steal(json_as(json!({ "target": { "of": "chosen" } })))])),
            ..Script::default()
        },
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const UNIT: &str = "stand-in (1) 2/2";
    const FOE_TRAP: &str = "stand-in (1) Trap";
    const OWN_TRAP: &str = "stand-in (2) Trap";

    fn board(radiant: bool, foe_backrow: Value) -> Scenario {
        board_with(radiant, json!([]), foe_backrow)
    }

    /// As `board`, p1's backrow holding `own_backrow`.
    fn board_with(radiant: bool, own_backrow: Value, foe_backrow: Value) -> Scenario {
        scenario(json!({
            "p1": {
                "hand": [{ "def": ID, "radiant": radiant }, FILLER],
                "field": [UNIT],
                "backrow": own_backrow,
                "library": crate::filler(3),
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "backrow": foe_backrow, "field": [UNIT], "library": crate::filler(3) },
        }))
    }

    fn play_on_the_trap(s: &mut Scenario) -> CardInstance {
        let trap = s.backrow(P2, 1).expect("the enemy backrow card");
        s.play(ID, pick::targets(pick::instance(&trap)));
        trap
    }

    /// R1838000: Traded from hand into the deck, a card drawn, at no mana.
    fn traded(radiant: bool) {
        let mut s = board(radiant, json!([]));
        let intern = s.card(ID).id.clone();
        let mana = s.state().players.p1.mana.current;
        s.trade(&intern);
        s.expect_events(json!(["traded", "shuffledIn", "drawn"]));
        assert_eq!(s.hand(P1).len(), 2, "radiant {radiant}: one card went in and one came out");
        assert_eq!(s.state().players.p1.mana.current, mana, "radiant {radiant}: at no mana");
    }

    #[test]
    fn declares_no_numbers() {
        assert!(crate::card_def(ID).params.is_none());
    }

    #[test]
    fn r81_only_enemy_backrow_cards_are_legal_picks_on_both_faces() {
        for radiant in [false, true] {
            let s = board(radiant, json!([FOE_TRAP]));
            let picks = pick::instance_ids(&s.play_targets(ID));
            let foe_backrow = s.backrow(P2, 1).expect("the enemy backrow card");
            assert!(picks.contains(&foe_backrow.id), "radiant {radiant}");
            assert!(!picks.contains(&s.unit_at(P2, 1).id), "radiant {radiant}: an enemy Unit is none");
            assert!(!picks.contains(&s.unit_at(P1, 1).id), "radiant {radiant}: a friendly Unit is none");
        }
    }

    #[test]
    fn r90_with_no_enemy_backrow_card_it_is_still_played_and_the_cry_does_nothing() {
        for radiant in [false, true] {
            let mut s = board(radiant, json!([]));
            s.play(ID, json!({}));
            s.expect_in_zone(ID, "field");
            assert!(s.state().pending.is_none(), "radiant {radiant}");
        }
    }

    mod base {
        use super::*;

        #[test]
        fn cry_destroys_an_enemy_backrow_card() {
            let mut s = board(false, json!([FOE_TRAP]));
            let trap = play_on_the_trap(&mut s);
            s.expect_in_zone(&trap, "graveyard");
            assert!(s.backrow(P1, 1).is_none(), "nothing is stolen");
            s.expect_stats(ID, json!({ "attack": 2, "health": 2 }));
        }

        #[test]
        fn r1838000_it_is_tradable_from_the_hand() {
            traded(false);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r15_cry_steals_an_enemy_backrow_card_into_its_lane_on_your_side() {
            let mut s = board(true, json!([FOE_TRAP]));
            let trap = play_on_the_trap(&mut s);
            assert_eq!(s.backrow(P1, 1).map(|card| card.id), Some(trap.id.clone()));
            assert!(s.backrow(P2, 1).is_none());
            assert_eq!(s.card(trap.id.as_str()).controller, P1);
            assert_eq!(s.card(trap.id.as_str()).owner, P2, "R12: control moved, ownership did not");
            s.expect_stats(ID, json!({ "attack": 4, "health": 4 }));
        }

        #[test]
        fn r15_with_its_lane_taken_on_your_side_the_stolen_card_lands_in_the_first_free_zone() {
            let mut s = board_with(true, json!([OWN_TRAP]), json!([FOE_TRAP]));
            let own = s.backrow(P1, 1).expect("p1's own backrow card");
            let trap = play_on_the_trap(&mut s);
            assert_eq!(
                s.backrow(P1, 1).map(|card| card.id),
                Some(own.id),
                "its lane stays as it was"
            );
            assert_eq!(s.backrow(P1, 2).map(|card| card.id), Some(trap.id.clone()));
            assert!(s.backrow(P2, 1).is_none());
            assert_eq!(s.card(trap.id.as_str()).controller, P1);
        }

        #[test]
        fn r4205000_with_no_free_backrow_zone_on_your_side_the_stolen_card_is_destroyed() {
            let full = vec![json!(OWN_TRAP); BACKROW_ZONES as usize];
            let mut s = board_with(true, json!(full), json!([FOE_TRAP]));
            let trap = play_on_the_trap(&mut s);
            s.expect_in_zone(&trap, "graveyard");
            assert!(s.backrow(P2, 1).is_none(), "it left the enemy backrow");
            for lane in 1..=BACKROW_ZONES {
                assert_ne!(
                    s.backrow(P1, lane).map(|card| card.id),
                    Some(trap.id.clone()),
                    "lane {lane}"
                );
            }
        }

        #[test]
        fn r1838000_it_is_tradable_from_the_hand() {
            traded(true);
        }
    }
}
