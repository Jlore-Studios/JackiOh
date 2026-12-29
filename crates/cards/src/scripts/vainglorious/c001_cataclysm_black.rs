//! SPEC §8.16 VG #1 Cataclysm Black (R5865650, R5865010, R5865100, R10232011).
//! Destroy all Units (Radiant: the enemy's), then discard its caster's hand (R31's order); Cast on Discard
//! cards cast once the discard resolves (R5865010), so a Unit among them lands on the emptied board.
//! Its tests also prove R8144000.

use jackioh_engine::effects::{destroy_all, discard_hand};
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-001";

fn face(side: &'static str) -> Script {
    Script {
        cry: Some(hook(move |_ctx| {
            vec![
                destroy_all(json_as(json!({ "side": side, "rows": ["units"] }))),
                discard_hand(json_as(json!({ "player": "self" }))),
            ]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face("any"),
        radiant: face("enemy"),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;
    use jackioh_engine::SetName;

    const TRUTHER: &str = "vainglorious-003";
    const BODY: &str = "stand-in (1) 1/1";

    /// R5865100: every entry the foundation wrote has its script (`c001_cataclysm_black.rs` was the stubs'
    /// prover while the set was held); since its release the set ships and is open (R8144000).
    #[test]
    fn r5865100_r8144000_every_vainglorious_entry_has_a_script_and_the_set_ships() {
        let scripts = crate::scripts_of();
        let set: Vec<&str> = crate::CATALOG
            .values()
            .filter(|def| def.set == SetName::Vainglorious)
            .map(|def| def.id.as_str())
            .collect();
        assert!(set.contains(&super::ID));
        let missing: Vec<&str> = set.into_iter().filter(|id| !scripts.contains_key(*id)).collect();
        assert_eq!(missing, Vec::<&str>::new());
        assert!(jackioh_engine::catalog::set_is_open(SetName::Vainglorious));
    }

    fn board(radiant: bool, hand: Value) -> Scenario {
        let mut cards = vec![json!({ "def": super::ID, "radiant": radiant })];
        cards.extend(hand.as_array().cloned().unwrap_or_default());
        scenario(json!({
            "p1": { "hand": cards, "field": [BODY, BODY], "library": filler(4) },
            "p2": { "hand": [FILLER], "field": [BODY, BODY, BODY], "library": filler(4) },
        }))
    }

    fn units(s: &Scenario, player: PlayerId) -> usize {
        (1..=5).filter(|lane| s.unit(player, *lane).is_some()).count()
    }

    /// R5865650: the opponent's hand is untouched on both faces.
    #[test]
    fn r5865650_the_opponents_hand_is_untouched_on_both_faces() {
        for radiant in [false, true] {
            let mut s = board(radiant, json!([FILLER, FILLER]));
            for player in [P1, P2] {
                s.state_mut().players[player].auto_end_turn = Some(false);
            }
            let theirs: Vec<String> = s.hand(P2).into_iter().map(|card| card.id).collect();
            s.play(super::ID, json!({}));
            let after: Vec<String> = s.hand(P2).into_iter().map(|card| card.id).collect();
            assert_eq!(after, theirs, "radiant {radiant}");
            assert!(s.pile(P2, "graveyard").iter().all(|card| !theirs.contains(&card.id)));
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r5865650_destroys_every_unit_on_both_sides_then_discards_its_casters_hand() {
            let mut s = board(false, json!([FILLER, FILLER]));
            s.play(super::super::ID, json!({}));
            assert_eq!((units(&s, P1), units(&s, P2)), (0, 0));
            assert!(s.hand(P1).is_empty());
            let discarded = s.events().iter().filter(|event| matches!(event, GameEvent::Discarded { .. })).count();
            assert_eq!(discarded, 2);
        }

        #[test]
        fn r5865650_a_cast_on_discard_unit_in_the_hand_is_cast_onto_the_emptied_board() {
            let mut s = board(false, json!([TRUTHER, FILLER]));
            s.play(super::super::ID, json!({}));
            assert_eq!(units(&s, P2), 0);
            let truther = s.unit(P1, 1).expect("3-Mans Truther, cast from the graveyard");
            assert_eq!(truther.def_id, TRUTHER);
            assert_eq!(units(&s, P1), 1);
            assert!(s.hand(P1).is_empty());
        }

        #[test]
        fn r5865650_with_an_empty_hand_it_still_clears_the_board() {
            let mut s = board(false, json!([]));
            s.play(super::super::ID, json!({}));
            assert_eq!((units(&s, P1), units(&s, P2)), (0, 0));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5865650_destroys_only_the_enemy_units_then_discards_its_casters_hand() {
            let mut s = board(true, json!([FILLER]));
            s.play(super::super::ID, json!({}));
            assert_eq!((units(&s, P1), units(&s, P2)), (2, 0));
            assert!(s.hand(P1).is_empty());
        }

        #[test]
        fn r5865650_a_cast_on_discard_unit_joins_the_units_it_spared() {
            let mut s = board(true, json!([TRUTHER]));
            s.play(super::super::ID, json!({}));
            assert_eq!((units(&s, P1), units(&s, P2)), (3, 0));
            assert_eq!(s.unit_at(P1, 3).def_id, TRUTHER);
        }
    }
}
