//! SPEC §8.11 TG #42 Legacy: Stockpile, the Legacy card of Core #5 Stockpile (`core-005`) (§2.4, §3, §8,
//! §8.1, §10.5, R4, R1420, R2194000, R767000).
//! A copy of the Core card's code at the foundation's commit, not a re-export, so a later Core patch does not
//! move it (R2195003); named `Legacy: <the Core card's name>`, tagged Legacy (R2511000), its own card beside
//! the Core card in a deck (R2511001). The hand cap is the draw pipeline's job (§2.4, R4), so this file just
//! asks for the draws. A hero has no maximum health (§3), so the heal may exceed 30 (`heal` with an `amount`
//! adds with no cap). A Spell's on-resolve script hangs off `cry` (§10.5 step 5). The radiant cell changes
//! only the numbers of the base clause (§8 Conventions).
//! Its tests also cite R386.

use jackioh_engine::effects::{draw, heal};
use jackioh_engine::prelude::*;

pub const ID: &str = "traininggrounds-042";

/// The draw and the heal are the declared `draw` and `heal` (R386), read off the running face.
pub fn script() -> CardScripts {
    let base = Script {
        cry: Some(hook(|ctx| {
            vec![
                draw(json_as(json!({ "count": param(&*ctx, "draw") }))),
                heal(json_as(json!({ "target": { "of": "selfHero" }, "amount": param(&*ctx, "heal") }))),
            ]
        })),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    /// Nine simple cards, enough to fill a hand to the cap next to the Stockpile being played.
    const NINE_FILLERS: [&str; 9] = [
        "core-001", "core-002", "core-003", "core-004", "core-008", "core-011", "core-012", "core-015", "core-020",
    ];

    mod n5_stockpile {
        use super::*;

        #[test]
        fn draws_1_and_heals_the_hero_2() {
            let mut s = scenario(json!({
                "p1": { "hand": ["traininggrounds-042"], "health": 20, "library": ["core-025", "core-007", "core-012"] }
            }));
            s.play("traininggrounds-042", json!({}));

            s.expect_health(PlayerId::P1, 22);
            s.expect_in_zone("core-025", "hand");
            s.expect_in_zone("core-007", "library");
            s.expect_in_zone("core-012", "library");
            s.expect_in_zone("traininggrounds-042", "graveyard");
            assert_eq!(s.hand(PlayerId::P1).len(), 1);
        }

        #[test]
        fn the_hero_may_go_above_30_it_has_no_maximum_health_s3() {
            let mut s = scenario(json!({
                "p1": { "hand": ["traininggrounds-042"], "health": 30, "library": ["core-025", "core-007"] }
            }));
            s.play("traininggrounds-042", json!({}));
            s.expect_health(PlayerId::P1, 32);
        }

        #[test]
        fn r4_the_hand_cap_burns_the_extra_draw_to_the_graveyard() {
            crate::register_all();
            let mut hand = vec![json!({ "def": "traininggrounds-042", "radiant": true })];
            hand.extend(NINE_FILLERS.iter().map(|id| json!(id)));
            let mut s = scenario(json!({
                // The Radiant Stockpile, which draws two, plus nine fillers is a hand of 10; playing it leaves
                // 9, so the first draw fills the hand back to the cap and the second is burned.
                "p1": { "hand": hand, "health": 20, "library": ["core-025", "core-007"] }
            }));
            s.play("traininggrounds-042", json!({}));

            assert_eq!(s.hand(PlayerId::P1).len(), 10);
            s.expect_in_zone("core-025", "hand");
            s.expect_in_zone("core-007", "graveyard");
            s.expect_health(PlayerId::P1, 24);
            s.expect_events(json!(["cardPlayed", "burned"]));
        }

        #[test]
        fn radiant_draws_2_and_heals_4() {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [{ "def": "traininggrounds-042", "radiant": true }],
                    "health": 20,
                    "library": ["core-025", "core-007", "core-012", "core-011", "core-020", "core-008"]
                }
            }));
            s.play("traininggrounds-042", json!({}));

            s.expect_health(PlayerId::P1, 24);
            assert_eq!(s.hand(PlayerId::P1).len(), 2);
            s.expect_in_zone("core-007", "hand");
            s.expect_in_zone("core-012", "library");
        }

        #[test]
        fn r386_an_upgrade_draws_2_or_heals_3_and_a_degrade_heals_1_or_a_radiant_one_draws_1() {
            for (radiant, upgrade, key, number, cards, health) in [
                (false, true, "draw", 2, 2, 22),
                (false, true, "heal", 3, 1, 23),
                (false, false, "heal", 1, 1, 21),
                (true, false, "draw", 1, 1, 24),
            ] {
                let mut s = scenario(json!({
                    // #10 Rapid Replenish, a (0) Spell, keeps the turn from auto-ending (R82).
                    "p1": {
                        "hand": [card_spec("traininggrounds-042", radiant), "core-010"],
                        "health": 20,
                        "library": ["core-025", "core-007", "core-012", "core-011"]
                    }
                }));
                // The base draw of 1 is at its floor.
                assert_eq!(crate::can_degrade_number(&s, "traininggrounds-042", "draw"), radiant);
                let moved = if upgrade {
                    crate::upgrade_number(&mut s, "traininggrounds-042", key)
                } else {
                    crate::degrade_number(&mut s, "traininggrounds-042", key)
                };
                assert_eq!(moved, number);
                s.play("traininggrounds-042", json!({}));
                assert_eq!(s.hand(PlayerId::P1).len(), cards + 1);
                s.expect_health(PlayerId::P1, health);
            }
        }
    }

    /// R2195003: the snapshot plays exactly as core-005 would at the snapshot's own cost, draw and heal, on both
    /// faces; issue #9280 moved the two cards' numbers apart.
    #[test]
    fn r2195003_plays_exactly_as_core_005() {
        use crate::scripts::core::c005_stockpile;
        crate::register_all();
        let legacy = crate::card_def(super::ID);
        let at_its_numbers = |core: &mut CardDef| {
            assert_ne!((&core.cost, &core.params), (&legacy.cost, &legacy.params), "the numbers are apart");
            core.cost = legacy.cost;
            core.params = legacy.params.clone();
        };
        crate::under_kept_as(c005_stockpile::ID, c005_stockpile::script(), at_its_numbers, || {
            for radiant in [false, true] {
                crate::expect_plays_as(
                    c005_stockpile::ID,
                    super::ID,
                    |id| {
                        json!({ "p1": {
                            "hand": [{ "def": id, "radiant": radiant }], "library": crate::filler(6), "health": 20
                        } })
                    },
                    |s, id| {
                        s.play(id, json!({}));
                    },
                );
            }
        });
    }
}
