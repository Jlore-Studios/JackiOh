//! SPEC §8.1 #5 Stockpile (R767000).
//! "Heal 10" is still the hero (§8). The hand cap (§2.4, R4) is the draw pipeline's job; a hero has no
//! maximum health (§3), so the heal may pass 30. A Spell's on-resolve script hangs off `cry` (§10.5 step 5).
//! Its tests also cite R386.

use jackioh_engine::effects::{draw, heal};
use jackioh_engine::prelude::*;

pub const ID: &str = "core-005";

/// `draw` and `heal` are declared (R386), read off the face that is running.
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

// `library[0]` is the top of the library (the next card drawn).
#[cfg(test)]
mod tests {
    use crate::testing::*;

    /// Enough to fill a hand to the cap beside the Stockpile.
    const NINE_FILLERS: [&str; 9] = [
        "core-001", "core-002", "core-003", "core-004", "core-008", "core-011", "core-012", "core-015", "core-020",
    ];

    mod n5_stockpile {
        use super::*;

        #[test]
        fn draws_2_and_heals_the_hero_5() {
            let mut s = scenario(json!({
                "p1": { "hand": ["core-005"], "health": 20, "library": ["core-025", "core-007", "core-012"] }
            }));
            s.play("core-005", json!({}));

            s.expect_health(PlayerId::P1, 25);
            s.expect_in_zone("core-025", "hand");
            s.expect_in_zone("core-007", "hand");
            s.expect_in_zone("core-012", "library");
            s.expect_in_zone("core-005", "graveyard");
            assert_eq!(s.hand(PlayerId::P1).len(), 2);
        }

        #[test]
        fn the_hero_may_go_above_30_it_has_no_maximum_health_s3() {
            let mut s = scenario(json!({
                "p1": { "hand": ["core-005"], "health": 30, "library": ["core-025", "core-007"] }
            }));
            s.play("core-005", json!({}));
            s.expect_health(PlayerId::P1, 35);
        }

        #[test]
        fn r4_the_hand_cap_burns_the_extra_draw_to_the_graveyard() {
            crate::register_all();
            let mut hand = vec![json!("core-005")];
            hand.extend(NINE_FILLERS.iter().map(|id| json!(id)));
            let mut s = scenario(json!({
                // 10 cards; playing one leaves 9, so the first draw fills the hand and the second burns.
                "p1": { "hand": hand, "health": 20, "library": ["core-025", "core-007"] }
            }));
            s.play("core-005", json!({}));

            assert_eq!(s.hand(PlayerId::P1).len(), 10);
            s.expect_in_zone("core-025", "hand");
            s.expect_in_zone("core-007", "graveyard");
            s.expect_health(PlayerId::P1, 25);
            s.expect_events(json!(["cardPlayed", "burned"]));
        }

        #[test]
        fn radiant_draws_4_and_heals_10() {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [{ "def": "core-005", "radiant": true }],
                    "health": 20,
                    "library": ["core-025", "core-007", "core-012", "core-011", "core-020", "core-008"]
                }
            }));
            s.play("core-005", json!({}));

            s.expect_health(PlayerId::P1, 30);
            assert_eq!(s.hand(PlayerId::P1).len(), 4);
            s.expect_in_zone("core-011", "hand");
            s.expect_in_zone("core-020", "library");
        }

        #[test]
        fn r386_an_upgrade_draws_3_or_heals_6_and_a_degrade_draws_1_or_heals_4() {
            for (upgrade, key, number, cards, health) in [
                (true, "draw", 3, 3, 25),
                (true, "heal", 6, 2, 26),
                (false, "draw", 1, 1, 25),
                (false, "heal", 4, 2, 24),
            ] {
                let mut s = scenario(json!({
                    // #10, a (0) Spell, keeps the turn from auto-ending (R82).
                    "p1": { "hand": ["core-005", "core-010"], "health": 20, "library": ["core-025", "core-007", "core-012", "core-011"] }
                }));
                let moved = if upgrade {
                    crate::upgrade_number(&mut s, "core-005", key)
                } else {
                    crate::degrade_number(&mut s, "core-005", key)
                };
                assert_eq!(moved, number);
                s.play("core-005", json!({}));
                assert_eq!(s.hand(PlayerId::P1).len(), cards + 1);
                s.expect_health(PlayerId::P1, health);
            }
        }
    }
}
