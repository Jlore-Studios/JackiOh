//! SPEC §8.16 VG #66 Baron (R5865100, R5865213). Ranged and Cleave (Radiant also Pierce) are catalog data.
//! The damage its attacks deal, its strike and Cleave's splash, is set aside and dealt at the start of its
//! controller's next turn to whatever stands then (`StaticFlags.delays_attack_damage`); it takes the
//! defender's strike back as usual.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-066";

fn baron() -> Script {
    Script {
        static_flags: Some(StaticFlags {
            delays_attack_damage: Some(true),
            ..StaticFlags::default()
        }),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    // The same script: Radiant's Pierce and stats are catalog data.
    CardScripts {
        base: baron(),
        radiant: baron(),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    const WALL: &str = "stand-in (1) 0/30";

    fn board(radiant: bool) -> Scenario {
        let wall = json!({ "def": WALL, "position": "ATK" });
        let mut s = crate::scenario(json!({
            "seed": "baron",
            "p1": { "field": [{ "def": ID, "radiant": radiant, "position": "ATK", "lane": 2 }],
                    "hand": [FILLER], "library": crate::filler(4) },
            "p2": { "field": [wall.clone(), wall.clone(), wall], "hand": [FILLER], "library": crate::filler(4) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    fn damages(s: &Scenario) -> [i32; 3] {
        [1, 2, 3].map(|lane| s.unit_at(P2, lane).damage)
    }

    fn check(radiant: bool, attack: i32) {
        let mut s = board(radiant);
        let baron = s.unit_at(P1, 2).id;
        let middle = s.unit_at(P2, 2).id;
        s.attack(baron.as_str(), middle.as_str());
        assert_eq!(damages(&s), [0, 0, 0]);
        s.end_turn();
        assert_eq!(damages(&s), [0, 0, 0]);
        s.end_turn();
        assert_eq!(damages(&s), [attack, attack, attack]);
    }

    #[test]
    fn base_its_strike_and_cleave_land_at_its_controllers_next_turn() {
        check(false, 5);
    }

    #[test]
    fn radiant_its_strike_and_cleave_land_at_its_controllers_next_turn() {
        check(true, 10);
    }

    #[test]
    fn base_a_hero_hit_waits_a_turn_too() {
        let mut s = crate::scenario(json!({
            "seed": "baron-hero",
            "p1": { "field": [{ "def": ID, "position": "ATK" }], "hand": [FILLER], "library": crate::filler(4) },
            "p2": { "hand": [FILLER], "library": crate::filler(4) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        let baron = s.unit_at(P1, 1).id;
        let hero = s.state().players[P2].hero.health;
        s.attack(baron.as_str(), "hero");
        assert_eq!(s.state().players[P2].hero.health, hero);
        s.end_turn().end_turn();
        assert_eq!(s.state().players[P2].hero.health, hero - 5);
    }
}
