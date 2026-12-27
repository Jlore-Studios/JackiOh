//! SPEC §8.16 VG #123.1 Guard Protector (R9652007; §6.1).
//! A body with Taunt, Can't attack and Armor, the keywords its row's; #123's token.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-123-1";

pub fn script() -> CardScripts {
    CardScripts {
        base: Script::default(),
        radiant: Script::default(),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::damage::DamageTarget;

    use crate::testing::*;

    use super::ID;

    fn targets_of(s: &Scenario, id: &str) -> Vec<String> {
        jackioh_engine::combat::attack_targets(s.state(), s.card(id))
            .iter()
            .map(|target| match target {
                DamageTarget::Unit { instance } => instance.id.clone(),
                DamageTarget::Hero { player } => format!("hero-{}", player.as_str()),
            })
            .collect()
    }

    /// A Unit held to it by Taunt hits for its Armor less, and it hits nobody.
    fn holds_the_line(radiant: bool, armor: i32) {
        const ATTACK: i32 = 3;
        let mut s = scenario(json!({
            "p1": { "field": [{ "def": "stand-in (1) 3/9", "lane": 3 }], "library": filler(4) },
            "p2": { "field": [{ "def": ID, "radiant": radiant, "lane": 2 }, { "def": "stand-in (1) 1/9", "lane": 4 }], "library": filler(4) },
        }));
        let attacker = s.unit_at(P1, 3).id.clone();
        let guard = s.unit_at(P2, 2).id.clone();
        assert_eq!(targets_of(&s, &attacker), std::slice::from_ref(&guard), "Taunt");
        s.attack(&attacker, &guard);
        assert_eq!(s.card(guard.as_str()).damage, ATTACK - armor);
        s.end_turn();
        assert!(targets_of(&s, &guard).is_empty(), "Can't attack");
    }

    #[test]
    fn r9652007_base_it_taunts_with_armor_1_and_cannot_attack() {
        holds_the_line(false, 1);
    }

    #[test]
    fn r9652007_radiant_its_armor_doubles() {
        holds_the_line(true, 2);
    }
}
