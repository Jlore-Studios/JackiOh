//! SPEC §8.16 VG #71 Mr. Wide (R5865100, R5865215, R5865855, R5865944). It stands in three neighbouring front-row zones
//! (`stands_wide`): played only where three are open, an attack at any of them is at it. Set face-down in the
//! backrow it is one card in one zone.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-071";

fn wide() -> Script {
    Script {
        static_flags: Some(StaticFlags {
            stands_wide: Some(true),
            ..StaticFlags::default()
        }),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    // The same script: Radiant's stats are catalog data.
    CardScripts {
        base: wide(),
        radiant: wide(),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    fn board(radiant: bool, field: Value) -> Scenario {
        let mut s = crate::scenario(json!({
            "seed": "mr-wide",
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "field": field,
                    "library": crate::filler(4), "mana": 10 },
            "p2": { "hand": [FILLER], "library": crate::filler(4) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    fn held(s: &Scenario) -> CardInstance {
        s.hand(P1)
            .into_iter()
            .find(|card| card.def_id == ID)
            .expect("Mr. Wide is in hand")
    }

    fn lanes_offered(s: &Scenario) -> Vec<i32> {
        jackioh_engine::play_choices::legal_zones_for(s.state(), P1, &held(s), &[])
            .into_iter()
            .map(|zone| zone.lane)
            .collect()
    }

    fn check(radiant: bool) {
        let pawn = |lane: i32| json!([{ "def": VANILLA, "position": "ATK", "lane": lane }]);
        assert_eq!(lanes_offered(&board(radiant, pawn(4))), vec![1]);
        assert!(lanes_offered(&board(radiant, pawn(3))).is_empty());
        let mut s = board(radiant, json!([]));
        let wide = held(&s).id;
        s.play(wide.as_str(), json!({ "zone": 2 }));
        let card = s.card(wide.as_str()).clone();
        assert_eq!(jackioh_engine::giga::lanes_of(&card), vec![2, 3, 4]);
    }

    #[test]
    fn base_it_needs_three_open_in_a_row_and_fills_them() {
        check(false);
    }

    #[test]
    fn radiant_it_needs_three_open_in_a_row_and_fills_them() {
        check(true);
    }

    #[test]
    fn r5865855_set_face_down_in_the_backrow_it_takes_one_zone() {
        let mut s = board(false, json!([]));
        let mut card = held(&s);
        s.state_mut().players[P1].hand.retain(|held| held.id != card.id);
        card.set_as = Some(SetAs {
            reveal: RevealAt::Cloaked,
            set_turn: s.state().turn - 1,
            echo: None,
            revealing: None,
        });
        let slot = jackioh_engine::zones::ZoneSlot {
            player: P1,
            row: Row::Backrow,
            lane: 1,
        };
        assert!(jackioh_engine::zones::place_on_field(
            s.state_mut(),
            &mut card,
            slot,
            jackioh_engine::zones::PlaceOnFieldOptions::default(),
        ));
        let card = s.card(card.id.as_str()).clone();
        assert_eq!(card.wide, None);
        assert_eq!(jackioh_engine::giga::lanes_of(&card), vec![1]);
    }

    #[test]
    fn r5865944_a_play_into_a_lane_whose_span_is_not_open_is_refused_as_legal_actions_leave_it_out() {
        let pawn = json!([{ "def": VANILLA, "position": "ATK", "lane": 4 }]);
        let mut s = board(false, pawn);
        assert!(!lanes_offered(&s).contains(&2));
        let wide = held(&s).id;
        s.expect_refused(|s| s.play(wide.as_str(), json!({ "zone": 2 })));
        assert!(s.hand(P1).iter().any(|card| card.id == wide), "it stays in hand");
    }
}
