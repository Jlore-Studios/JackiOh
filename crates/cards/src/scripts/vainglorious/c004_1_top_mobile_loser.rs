//! SPEC §8.16 VG #4.1 Top Mobile Loser (R5865100, R5865207).
//! A token Unit only an attacker of a listed rarity may attack (A4): Legendary or Mythic (Radiant: Mythic), so
//! no token. Forced attacks are bound too; Spells, abilities and Activate Attack are not attacks.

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
    /// Classic+ #46.1 Felinor Flagbearer Prime: a token printed Legendary, a 5-Attack Unit.
    const TOKEN: &str = "classicplus-046-1";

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

    /// R5865207: a forced attack's random targets pass it by for a Common attacker, not for a Legendary one.
    #[test]
    fn r5865207_a_forced_attack_is_bound_too() {
        let (s, [legendary, _, common], loser) = board(false);
        let names = |attacker: &str| {
            let card = must(find_instance(s.state(), attacker), "the attacker").clone();
            jackioh_engine::random_attack_targets(s.state(), &card, jackioh_engine::AttackAmong::Enemies)
                .iter()
                .any(|target| matches!(target, DamageTarget::Unit { instance } if instance.id == loser))
        };
        assert!(names(&legendary), "a Legendary's forced attack may land on it");
        assert!(!names(&common), "a Common's forced attack may not");
    }

    /// R5865207: a token's rarity is Token, so a token attacker may not attack it, whatever it prints.
    #[test]
    fn r5865207_a_token_attacker_is_refused() {
        let s = crate::scenario(json!({
            "p1": { "hand": [FILLER], "field": [TOKEN], "library": filler(4) },
            "p2": { "hand": [FILLER], "field": [ID], "library": filler(4) },
        }));
        let token = s.unit_at(P1, 1).id;
        let loser = s.unit_at(P2, 1).id;
        assert!(may_attack(&s, &token, "hero"), "the token may attack, just not this Unit");
        assert!(!may_attack(&s, &token, &loser));
    }

    #[test]
    fn a_legendary_attack_on_it_lands() {
        let (mut s, [legendary, _, _], loser) = board(false);
        s.attack(legendary.as_str(), loser.as_str());
        let standing = find_instance(s.state(), &loser).is_some_and(|card| card.zone.z() == ZoneName::Field);
        assert!(!standing, "the 7/7 Legendary kills the 1/1");
    }
}
