//! SPEC §8.16 VG #94 Phinn (R5865100).
//! Keywords only: Immune to Spells, Immutable, Taunt and Armor are catalog data.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-094";

pub fn script() -> CardScripts {
    let base = Script::default();
    // The Radiant face's Armor 6 and stats are catalog data.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    /// Core #16 Hit Job, a Spell that destroys a declared enemy Unit.
    const SPELL: &str = HIT_JOB;

    fn board(radiant: bool, attacker: &str) -> Scenario {
        scenario(json!({
            "p1": { "hand": [SPELL, FILLER], "field": [attacker] },
            "p2": { "hand": [FILLER], "field": [card_spec(ID, radiant), "stand-in (1) 1/1"] },
        }))
    }

    /// Immune to Spells: no Spell may declare it.
    fn no_spell_declares_it(radiant: bool) {
        let s = board(radiant, VANILLA);
        let phinn = s.unit_at(P2, 1);
        let ids = pick::instance_ids(&s.play_targets(SPELL));
        assert!(!ids.contains(&phinn.id), "{ids:?}");
    }

    /// Taunt: an attacker must declare it, and Armor takes `armor` off the hit.
    fn taunts_and_armors(radiant: bool, armor: i32, health: i32) {
        let mut s = board(radiant, "stand-in (1) 10/10 Rush");
        let (attacker, phinn) = (s.unit_at(P1, 1), s.unit_at(P2, 1));
        let targets: Vec<String> = s
            .attacks_of(&attacker.id)
            .into_iter()
            .filter_map(|action| match action {
                ActionBody::Attack { target_id, .. } => Some(target_id),
                _ => None,
            })
            .collect();
        assert_eq!(targets, vec![phinn.id.clone()], "Taunt draws every attack");
        s.attack(&attacker.id, &phinn.id);
        s.expect_stats(&phinn, json!({ "health": health - (10 - armor) }));
    }

    fn immutable(radiant: bool) {
        let s = board(radiant, VANILLA);
        let phinn = s.unit_at(P2, 1);
        assert!(jackioh_engine::layers::is_immutable(s.state(), &phinn));
    }

    mod base {
        use super::*;

        #[test]
        fn immune_to_spells_no_spell_declares_it() {
            no_spell_declares_it(false);
        }

        #[test]
        fn taunt_draws_the_attack_and_armor_3_takes_3_off_the_hit() {
            taunts_and_armors(false, 3, 9);
        }

        #[test]
        fn it_is_immutable() {
            immutable(false);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn immune_to_spells_no_spell_declares_it() {
            no_spell_declares_it(true);
        }

        #[test]
        fn taunt_draws_the_attack_and_armor_6_takes_6_off_the_hit() {
            taunts_and_armors(true, 6, 18);
        }

        #[test]
        fn it_is_immutable() {
            immutable(true);
        }
    }
}
