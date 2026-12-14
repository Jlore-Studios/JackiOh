//! SPEC §8.16 VG #54.2 Discord Note (R5865100; §4.4, §6.1, §6.3, R51, R59, R346).
//! A Spell token Viola (#54) deals: Pierce; deal {damage} damage to all enemies, the enemy hero among them, in
//! one sweep before one state check (R51, R59), raised by Spell Damage (§4.4 step 0); Pierce skips Armor
//! (R346). Radiant prints Echo 2 (`StaticFlags.echo`), so it resolves three times, the 3 Notes Power Ballad
//! counts.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-054-2";

/// Radiant's Echo 2.
const RADIANT_ECHO: i32 = 2;

fn face(radiant: bool) -> Script {
    Script {
        static_flags: radiant.then(|| StaticFlags {
            echo: Some(RADIANT_ECHO),
            ..StaticFlags::default()
        }),
        cry: Some(hook(|ctx| {
            vec![damage_all(json_as(json!({
                "amount": param(&*ctx, "damage"),
                "side": "enemy",
                "heroes": true,
                "ignoreArmor": true,
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    const ARMORED: &str = "stand-in (4) 7/7 Armor 7 R14/14 Armor 7, Reborn";

    fn board(radiant: bool, theirs: Value) -> Scenario {
        scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }], "field": [VANILLA], "mana": 10, "library": filler(6) },
            "p2": { "hand": filler(1), "field": theirs, "library": filler(6) },
        }))
    }

    #[test]
    fn two_damage_to_each_enemy_through_armor_and_none_to_allies() {
        let mut s = board(false, json!([ARMORED, VANILLA]));
        let (armored, plain, mine) = (s.unit_at(P2, 1), s.unit_at(P2, 2), s.unit_at(P1, 1));
        s.state_mut().players[P2].hero.armor = 5;
        s.play(ID, json!({}));
        assert_eq!(s.card(&armored).damage, 2);
        assert_eq!(s.card(&plain).damage, 2);
        assert_eq!(s.card(&mine).damage, 0);
        assert_eq!(s.state().players[P2].hero.health, HERO_HEALTH - 2);
        assert_eq!(s.state().players[P2].hero.armor, 5);
        assert_eq!(s.state().players[P1].hero.health, HERO_HEALTH);
    }

    /// Radiant's Echo 2 resolves it three times: 6 to each enemy.
    #[test]
    fn radiant_resolves_three_times() {
        let mut s = board(true, json!([ARMORED]));
        let armored = s.unit_at(P2, 1);
        s.play(ID, json!({}));
        assert_eq!(s.card(&armored).damage, 6);
        assert_eq!(s.state().players[P2].hero.health, HERO_HEALTH - 6);
    }
}
