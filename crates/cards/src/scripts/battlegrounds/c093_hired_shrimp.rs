//! SPEC §8.18 BG #93 Hired Shrimp (R9249052, R9249053, R9966004, R1120).
//! M #52's combat-only Poisonous, on a strike at a Unit that shows more Attack than this does.

use jackioh_engine::prelude::*;

use crate::battlegrounds_traps::attack_of;

pub const ID: &str = "battlegrounds-093";

pub fn script() -> CardScripts {
    let base = Script {
        attack_mods: Some(attack_mod_hook(|args| AttackMod {
            attack: 0,
            poisonous: args.attacker.id == args.self_.id
                && attack_of(args.state, &args.defender.id) > attack_of(args.state, &args.attacker.id),
        })),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::battlegrounds_traps::stage::*;
    use crate::testing::*;

    fn attacks(radiant: bool, foes: &[&str]) -> Vec<(i32, i32)> {
        let mut s = scenario(json!({
            "p1": { "field": [card_spec(ID, radiant)], "library": crate::filler(4) },
            "p2": { "field": foes, "library": crate::filler(4) },
        }));
        s.attack(s.unit_at(P1, 1), s.unit_at(P2, 1));
        stats(&s, P2)
    }

    #[test]
    fn base_a_unit_with_more_attack_dies_and_no_other() {
        assert_eq!(attacks(false, &["stand-in (1) 40/90", WALL]), [(0, 40)]);
        assert_eq!(attacks(false, &["stand-in (1) 2/90"]), [(2, 88)]);
    }

    #[test]
    fn radiant_does_the_same_from_4_attack() {
        assert_eq!(attacks(true, &["stand-in (1) 40/90", WALL]), [(0, 40)]);
        assert_eq!(attacks(true, &["stand-in (1) 4/90"]), [(4, 86)]);
    }

    #[test]
    fn r9966004_attacked_it_is_a_unit_like_any_other() {
        let mut s = scenario(json!({
            "active": "p2",
            "p1": { "field": [ID], "library": crate::filler(4) },
            "p2": { "field": ["stand-in (1) 40/90"], "library": crate::filler(4) },
        }));
        strike(&mut s, 1, 1);
        assert_eq!(stats(&s, P2), [(40, 88)]);
    }
}
