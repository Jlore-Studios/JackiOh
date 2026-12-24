//! SPEC §8.16 VG #54.2 Discord Note (R5865100; §4.4, §6.1, §6.3, R51, R59, R346).
//! A Spell token Viola (#54) deals: {damage} to all enemies, the hero included, in one sweep
//! before one state check (R51, R59), raised by Spell Damage. Radiant's Echo 2 resolves it three times. `script_before_9131` keeps
//! its Pierce (R346, R767000).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-054-2";

const RADIANT_ECHO: i32 = 2;

fn face(radiant: bool, pierce: bool) -> Script {
    Script {
        static_flags: radiant.then(|| StaticFlags {
            echo: Some(RADIANT_ECHO),
            ..StaticFlags::default()
        }),
        cry: Some(hook(move |ctx| {
            vec![damage_all(json_as(json!({
                "amount": param(&*ctx, "damage"),
                "side": "enemy",
                "heroes": true,
                "ignoreArmor": pierce,
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false, false),
        radiant: face(true, false),
    }
}

/// R767000: before #9131, with Pierce.
pub fn script_before_9131() -> CardScripts {
    CardScripts {
        base: face(false, true),
        radiant: face(true, true),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::{ID, script_before_9131};

    const ARMORED: &str = "stand-in (4) 7/7 Armor 1";

    fn board(radiant: bool, theirs: Value) -> Scenario {
        scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }], "field": [VANILLA], "mana": 10, "library": filler(6) },
            "p2": { "hand": filler(1), "field": theirs, "library": filler(6) },
        }))
    }

    #[test]
    fn two_damage_to_each_enemy_less_its_armor_and_none_to_allies() {
        let mut s = board(false, json!([ARMORED, VANILLA]));
        let (armored, plain, mine) = (s.unit_at(P2, 1), s.unit_at(P2, 2), s.unit_at(P1, 1));
        s.state_mut().players[P2].hero.armor = 1;
        s.play(ID, json!({}));
        assert_eq!(s.card(&armored).damage, 1);
        assert_eq!(s.card(&plain).damage, 2);
        assert_eq!(s.card(&mine).damage, 0);
        assert_eq!(s.state().players[P2].hero.health, HERO_HEALTH - 1);
        assert_eq!(s.state().players[P2].hero.armor, 0, "spent");
        assert_eq!(s.state().players[P1].hero.health, HERO_HEALTH);
    }

    #[test]
    fn radiant_resolves_three_times() {
        let mut s = board(true, json!([ARMORED]));
        let armored = s.unit_at(P2, 1);
        s.play(ID, json!({}));
        assert_eq!(s.card(&armored).damage, 3, "Armor 1 off each of the three");
        assert_eq!(s.state().players[P2].hero.health, HERO_HEALTH - 6);
    }

    /// R346, R767000: it had Pierce before #9131.
    #[test]
    fn r767000_the_kept_script_pierces_armor() {
        crate::under_kept(ID, script_before_9131(), || {
            let mut s = board(false, json!([ARMORED]));
            let armored = s.unit_at(P2, 1);
            s.state_mut().players[P2].hero.armor = 5;
            s.play(ID, json!({}));
            assert_eq!(s.card(&armored).damage, 2);
            assert_eq!(s.state().players[P2].hero.health, HERO_HEALTH - 2);
        });
    }
}
