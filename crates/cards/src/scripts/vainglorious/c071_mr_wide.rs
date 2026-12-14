//! SPEC §8.16 VG #71 Mr. Wide (R5865100, R5865215). Can't Defend is catalog data. It stands in three
//! neighbouring unit zones of its controller's front row (`StaticFlags.stands_wide`): it is played only
//! where three are open in a row, and an attack aimed at any of them is aimed at it.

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
}
