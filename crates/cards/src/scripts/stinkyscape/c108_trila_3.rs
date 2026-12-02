//! SPEC §8.10 Stinkyscape 108 Trila 3 (§6.1, R783000, R1852000).
//! Keywords only, an empty script; Starship Piece's death fuses a copy into a Dormant Starship.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-108";

pub fn script() -> CardScripts {
    let base = Script::default();
    // Same script: the Radiant stats and Rush are catalog data.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::scenario;
    use crate::filler;

    const TRILA: &str = "stinkyscape-108";
    const VANILLA: &str = "stand-in (1) 4/4 R12/12";
    const ANCHOR: &str = "core-010"; // Rapid Replenish: Spell (§2.5).

    #[test]
    fn windfury_attacks_twice_a_turn() {
        let mut s = scenario(json!({
            "p1": { "hand": [ANCHOR], "field": [TRILA], "library": filler(4) },
            "p2": { "hand": [ANCHOR], "library": filler(4) },
        }));
        s.attack(TRILA, "hero");
        s.expect_health(PlayerId::P2, 23);
        s.attack(TRILA, "hero");
        s.expect_health(PlayerId::P2, 16);
    }

    #[test]
    fn radiant_rush_may_attack_a_unit_the_turn_it_is_played() {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": TRILA, "radiant": true }, ANCHOR], "mana": 10, "library": filler(4) },
            "p2": { "hand": [ANCHOR], "field": [VANILLA], "library": filler(4) },
        }));
        s.play(TRILA, json!({ "zone": 1 }));
        s.expect_refused(|s| s.attack(TRILA, "hero"));
        s.attack(TRILA, VANILLA);
        s.expect_in_zone(VANILLA, "graveyard");
    }

    /// A 7/4 (Radiant 14/8) since, from a 7/5 (14/10).
    #[test]
    fn stands_at_7_4_radiant_at_14_8() {
        for (radiant, attack, health) in [(false, 7, 4), (true, 14, 8)] {
            let mut s = scenario(json!({
                "p1": { "hand": [ANCHOR], "field": [{ "def": TRILA, "radiant": radiant }], "library": filler(4) },
                "p2": { "hand": [ANCHOR], "library": filler(4) },
            }));
            s.expect_stats(TRILA, json!({ "attack": attack, "health": health, "maxHealth": health }));
        }
    }
}
