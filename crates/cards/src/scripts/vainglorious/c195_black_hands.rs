//! SPEC §8.16 VG #195 Black Hands (R5865100, R7772004).
//! A Field Trap: engine I's `pit_first_two_units` (E31). As the opponent's second Unit play of a turn
//! resolves it reveals, and the second attacks the first, a forced attack; it stays face-up and pits the
//! first two again each later turn. The Radiant face gives both Fragile first.

use jackioh_engine::prelude::*;

use crate::live_counts::{of_goal, on_field};

pub const ID: &str = "vainglorious-195";

/// The Units its text waits for.
const UNITS: i32 = 2;

fn hands(keywords: Vec<Keyword>) -> Script {
    Script {
        triggers: vec![pit_first_two_units(keywords)],
        preview: Some(on_field(|ctx| {
            let plays = units_played_this_turn(ctx.state, ctx.controller.opponent()).len() as i32;
            [of_goal("in a turn", plays, UNITS)]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: hands(Vec::new()),
        radiant: hands(vec![Keyword::Fragile]),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const WALL: &str = "stand-in (1) 2/20";
    const BRUTE: &str = "stand-in (1) 5/20";

    /// p1 has Black Hands set face-down; p2's turn, with two Units and a third to play.
    fn board(radiant: bool) -> Scenario {
        let mut s = crate::scenario(json!({
            "seed": "black-hands",
            "p1": {
                "backrow": [card_spec(ID, radiant)],
                "hand": [FILLER],
                "library": crate::filler(6),
            },
            "p2": { "hand": [WALL, BRUTE, WALL, FILLER], "library": crate::filler(6), "mana": 10 },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s.end_turn();
        s
    }

    fn damage_on(s: &Scenario, lane: i32) -> i32 {
        s.unit_at(P2, lane).damage
    }

    #[test]
    fn base_the_second_unit_played_reveals_it_and_the_two_fight() {
        let mut s = board(false);
        s.play(WALL, json!({ "zone": 1 }));
        assert_eq!(damage_on(&s, 1), 0);
        s.play(BRUTE, json!({ "zone": 2 }));
        assert_eq!(damage_on(&s, 1), 5);
        assert_eq!(damage_on(&s, 2), 2);
        let hands = s.card(ID).clone();
        assert_eq!(hands.face_up, Some(true));
        s.play(WALL, json!({ "zone": 3 }));
        assert_eq!(damage_on(&s, 3), 0, "a third Unit is not pitted");
    }

    #[test]
    fn radiant_gives_both_fragile_first_so_the_blows_destroy_both() {
        let mut s = board(true);
        s.play(WALL, json!({ "zone": 1 }));
        s.play(BRUTE, json!({ "zone": 2 }));
        assert!(s.unit(P2, 1).is_none());
        assert!(s.unit(P2, 2).is_none());
    }
}
