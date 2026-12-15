//! SPEC §8.16 VG #81.2 Mimicked Elemental (R5865100, R3550002).
//! A Unit token (the list prints Field Spell; VG2 reads it a Unit, as it is summoned and has stats), summoned
//! by VG #81.1 Mimicked Frost Lich. Lifesteal is catalog data. "Damage this deals Freezes" is the static flag
//! `freezesDamaged` (R3550002): a Unit dealt 1 or more by it is Frozen at §4.4 step 7, never a hero. Both
//! faces share the script; the Radiant face differs only in stats.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-081-2";

fn elemental() -> Script {
    Script {
        static_flags: Some(StaticFlags {
            freezes_damaged: Some(true),
            ..StaticFlags::default()
        }),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: elemental(),
        radiant: elemental(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const TOUGH: &str = "stand-in (1) 0/40";

    fn board(radiant: bool, seed: &str) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "field": [{ "def": ID, "radiant": radiant }], "hand": [FILLER] },
            "p2": { "field": [TOUGH], "hand": [FILLER] },
        }));
        s.state_mut().players.p1.hero.health = 20;
        s
    }

    fn attack_freezes_and_heals(radiant: bool, attack: i32) {
        let mut s = board(radiant, "vg-081-2");
        let tough = s.unit_at(P2, 1).id;
        s.attack(ID, tough.as_str());
        assert!(s.card(&tough).frozen.is_some(), "radiant {radiant}: the Unit it hit is Frozen");
        assert_eq!(s.card(&tough).damage, attack);
        assert_eq!(s.state().players.p1.hero.health, 20 + attack, "Lifesteal");
    }

    mod base {
        use super::*;

        #[test]
        fn damage_it_deals_freezes_the_unit_and_lifesteal_heals() {
            attack_freezes_and_heals(false, 3);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn the_radiant_face_freezes_too_with_its_6_attack() {
            attack_freezes_and_heals(true, 6);
        }
    }
}
