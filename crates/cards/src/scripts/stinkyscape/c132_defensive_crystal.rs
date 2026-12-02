//! SPEC §8.10 Stinkyscape 132 Defensive Crystal (§6.1, §6.2, R124, R386, R1852000, R1860006, R4334000, R5183000, R5183004).
//! Starship Piece: its death fuses a copy into a Dormant Starship. Death: `gain_hero_armor` (§6.1's Armor
//! on the hero, as Meditative #95's), each hit wearing 1 off it. The Radiant Armor is the declared `heroArmor`.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-132";

pub fn script() -> CardScripts {
    let base = Script {
        death: Some(hook(|ctx| {
            vec![gain_hero_armor(json_as(json!({
                "amount": param(ctx, "heroArmor"),
            })))]
        })),
        ..Script::default()
    };
    // Same script: the Radiant 6 is the declared `heroArmor`.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::testkit::*;

    use crate::scenario;
    use crate::filler;
    use crate::stinkyscape_family as fam;

    const CRYSTAL: &str = "stinkyscape-132";
    const HIT_JOB: &str = "core-016"; // Hit Job: Destroy a Unit.
    const ANCHOR: &str = "core-010"; // Rapid Replenish: Spell (§2.5).

    fn armor_of(s: &Scenario, player: PlayerId) -> i32 {
        s.state().players[player].hero.armor
    }

    mod base {
        use super::*;

        #[test]
        fn r1860006_r5183004_death_gives_your_hero_3_armor_then_fuses() {
            let mut s = scenario(json!({
                "p1": { "hand": [HIT_JOB, ANCHOR], "mana": 10, "field": [CRYSTAL], "library": filler(4) },
                "p2": { "hand": [ANCHOR], "library": filler(4) },
            }));
            assert_eq!(armor_of(&s, PlayerId::P1), 0);
            let me = s.card(CRYSTAL).clone();
            s.play(HIT_JOB, json!({ "targets": pick::instance(&me) }));

            s.expect_in_zone(CRYSTAL, "graveyard");
            assert_eq!(armor_of(&s, PlayerId::P1), 3);
            let ship = dormant_starship_of(s.state(), PlayerId::P1).cloned();
            assert!(ship.is_some(), "a piece that died fuses a copy into a Dormant Starship");
        }

        #[test]
        fn hero_armor_reads_through_param() {
            let mut s = scenario(json!({
                "p1": { "hand": [HIT_JOB, ANCHOR], "mana": 10, "field": [CRYSTAL], "library": filler(4) },
                "p2": { "hand": [ANCHOR], "library": filler(4) },
            }));
            let armor = crate::upgrade_number(&mut s, CRYSTAL, "heroArmor");
            let me = s.card(CRYSTAL).clone();
            s.play(HIT_JOB, json!({ "targets": pick::instance(&me) }));

            assert_eq!(armor_of(&s, PlayerId::P1), armor);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r1860006_r5183004_radiant_death_gives_your_hero_6_armor() {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [HIT_JOB, ANCHOR],
                    "mana": 10,
                    "field": [{ "def": CRYSTAL, "radiant": true }],
                    "library": filler(4),
                },
                "p2": { "hand": [ANCHOR], "library": filler(4) },
            }));
            let me = s.card(CRYSTAL).clone();
            s.play(HIT_JOB, json!({ "targets": pick::instance(&me) }));

            s.expect_in_zone(CRYSTAL, "graveyard");
            assert_eq!(armor_of(&s, PlayerId::P1), 6);
        }

        const RADIANT_HERO_ARMOR: i32 = 6;

        /// R4334000: a launched Starship holding a Radiant copy gives its hero the Radiant `heroArmor` when it dies.
        #[test]
        fn r4334000_a_starship_holding_a_radiant_copy_uses_its_radiant_number() {
            let (mut s, ship) = fam::piece_ship(
                ID,
                "s132-piece-ship",
                true,
                json!({ "hand": [HIT_JOB] }),
                json!({}),
            );
            assert_eq!(
                fam::shown_number(&s, &ship, "heroArmor"),
                Some(RADIANT_HERO_ARMOR)
            );
            // The piece's own Death gave Armor already, as it died to build the Starship.
            let before = armor_of(&s, PlayerId::P1);
            s.state_mut().players.p1.mana.current = 10;
            s.play(HIT_JOB, json!({ "targets": pick::id(&ship) }));
            assert_eq!(armor_of(&s, PlayerId::P1), before + RADIANT_HERO_ARMOR);
        }
    }
}
