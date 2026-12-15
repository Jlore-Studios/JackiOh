//! SPEC §8.16 VG #4.1 Top Mobile Loser (R5865100, R5865207).
//! A token Unit: `StaticFlags.attackable_only_by` (A4, R5865207) lets only an attacker of a listed catalog
//! rarity declare an attack on it, Legendary or Mythic (Radiant: Mythic); a token's rarity is Token, so no
//! token may. A forced attack is bound too; Spells, abilities and Activate Attack are not attacks.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-004-1";

fn loser(rarities: Vec<Rarity>) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            attackable_only_by: Some(rarities),
            ..StaticFlags::default()
        }),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: loser(vec![Rarity::Legendary, Rarity::Mythic]),
        radiant: loser(vec![Rarity::Mythic]),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    /// Core #52 Silly Silas: a Legendary 7/7 (its Cry does not fire when placed).
    const LEGENDARY: &str = "core-052";
    /// Core #100 Ceaseless Void: a Mythic 10/10.
    const MYTHIC: &str = "core-100";

    fn board(radiant: bool) -> (Scenario, [String; 3], String) {
        let s = crate::scenario(json!({
            "p1": { "hand": [FILLER], "field": [LEGENDARY, MYTHIC, VANILLA], "library": filler(4) },
            "p2": { "hand": [FILLER], "field": [{ "def": ID, "radiant": radiant }], "library": filler(4) },
        }));
        let attackers = [1, 2, 3].map(|zone| s.unit_at(P1, zone).id);
        let loser = s.unit_at(P2, 1).id;
        (s, attackers, loser)
    }

    fn may_attack(s: &Scenario, attacker: &str, target: &str) -> bool {
        s.attacks_of(attacker).into_iter().any(|attack| {
            serde_json::to_value(&attack)
                .unwrap()
                .to_string()
                .contains(target)
        })
    }

    #[test]
    fn base_only_legendary_and_mythic_attackers_may_attack_it() {
        let (s, [legendary, mythic, common], loser) = board(false);
        assert!(may_attack(&s, &legendary, &loser));
        assert!(may_attack(&s, &mythic, &loser));
        assert!(!may_attack(&s, &common, &loser));
    }

    #[test]
    fn radiant_only_mythic_attackers_may_attack_it() {
        let (s, [legendary, mythic, common], loser) = board(true);
        assert!(!may_attack(&s, &legendary, &loser));
        assert!(may_attack(&s, &mythic, &loser));
        assert!(!may_attack(&s, &common, &loser));
    }

    #[test]
    fn a_legendary_attack_on_it_lands() {
        let (mut s, [legendary, _, _], loser) = board(false);
        s.attack(legendary.as_str(), loser.as_str());
        let standing = find_instance(s.state(), &loser).is_some_and(|card| card.zone.z() == ZoneName::Field);
        assert!(!standing, "the 7/7 Legendary kills the 1/1");
    }
}
