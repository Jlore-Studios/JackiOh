//! SPEC §8.10 Stinkyscape 69 Falcon (§6.1, R1852000).
//! Keywords only: its script is empty. No Starship Piece, so its death fuses nothing.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-069";

pub fn script() -> CardScripts {
    let base = Script::default();
    // Radiant stats and Pierce are catalog data only.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::testkit::*;

    use crate::scenario;
    use crate::filler;

    const FALCON: &str = "stinkyscape-069";
    const ARMORED: &str = "stand-in (4) 7/7 Armor 7 R14/14 Armor 7, Reborn";
    const HIT_JOB: &str = "core-016"; // Hit Job: Destroy a Unit.
    const ANCHOR: &str = "core-010"; // Rapid Replenish: Spell (§2.5).

    #[test]
    fn charge_may_attack_the_hero_the_turn_it_is_played() {
        let mut s = scenario(json!({
            "p1": { "hand": [FALCON, ANCHOR], "mana": 10, "library": filler(4) },
            "p2": { "hand": [ANCHOR], "library": filler(4) },
        }));
        s.play(FALCON, json!({ "zone": 1 }));
        s.attack(FALCON, "hero");

        s.expect_health(PlayerId::P2, 26);
    }

    #[test]
    fn its_death_fuses_nothing_it_is_no_starship_piece() {
        let mut s = scenario(json!({
            "p1": { "hand": [HIT_JOB, ANCHOR], "mana": 10, "field": [FALCON], "library": filler(4) },
            "p2": { "hand": [ANCHOR], "library": filler(4) },
        }));
        let me = s.card(FALCON).clone();
        assert!(!has_keyword(&s.stats(&me).keywords, KeywordKind::StarshipPiece));
        s.play(HIT_JOB, json!({ "targets": pick::instance(&me) }));

        s.expect_in_zone(&me, "graveyard");
        assert!(dormant_starship_of(s.state(), PlayerId::P1).is_none(), "no Dormant Starship");
        assert!(!s.events().iter().any(|event| matches!(event, GameEvent::StarshipFused { .. })));
    }

    #[test]
    fn radiant_pierce_ignores_armor() {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": FALCON, "radiant": true }, ANCHOR], "mana": 10, "library": filler(4) },
            "p2": { "hand": [ANCHOR], "field": [ARMORED], "library": filler(4) },
        }));
        s.play(FALCON, json!({ "zone": 1 }));
        // R346: the 8-attack hit ignores the 7 Armor, so the 7/7 takes 8.
        s.attack(FALCON, ARMORED);

        s.expect_in_zone(ARMORED, "graveyard");
        s.expect_in_zone(FALCON, "graveyard");
    }
}
