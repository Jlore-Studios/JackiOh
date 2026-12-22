//! SPEC §8.16 VG #32 Halcyon Potion (R5865656, R8341011; an older version's replay folds without the tag, R767000).
//! "Heal 5 your hero 1" reads "heal your hero 5": heal {heal}, gain {armor} Armor, draw {draw} (§2.4);
//! Radiant then refreshes {refresh} spent mana crystals (§2.3's Replenish).

use jackioh_engine::effects::{draw, gain_hero_armor, heal, refresh_mana};
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-032";

fn face(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let mut effects = vec![
                heal(json_as(json!({ "target": { "of": "selfHero" }, "amount": param(&*ctx, "heal") }))),
                gain_hero_armor(json_as(json!({ "amount": param(&*ctx, "armor") }))),
                draw(json_as(json!({ "count": param(&*ctx, "draw") }))),
            ];
            if radiant {
                effects.push(refresh_mana(json_as(json!({ "amount": param(&*ctx, "refresh") }))));
            }
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    fn potion(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": super::ID, "radiant": radiant }], "library": filler(4) },
            "p2": { "hand": [FILLER], "library": filler(4) },
        }));
        s.state_mut().players.p1.hero.health = 10;
        s
    }

    /// Whether Potion Pouch, over `seeds` seeds, ever adds a Halcyon Potion.
    fn pouch_adds_it(seeds: u32) -> bool {
        (0..seeds).any(|n| {
            let mut s = scenario(json!({
                "seed": format!("vg032-pouch-{n}"),
                "p1": { "hand": ["meditativeplus-014", FILLER] },
                "p2": { "hand": [FILLER] },
            }));
            s.play("meditativeplus-014", json!({}));
            s.hand(P1).iter().any(|card| card.def_id == super::ID)
        })
    }

    mod base {
        use super::*;

        #[test]
        fn r8341011_it_is_a_potion_so_the_potion_pools_and_potion_pouch_reach_it() {
            crate::register_all();
            assert!(crate::card_def(super::super::ID).tags.contains(&Tag::Potion));
            for with_tokens in [false, true] {
                let pool: Vec<String> = jackioh_engine::testkit::with_pool_shift(0, || {
                    crate::query::query(&json_as(json!({ "tags": ["Potion"], "withTokens": with_tokens })))
                })
                .iter()
                .map(|def| def.id.clone())
                .collect();
                assert!(pool.iter().any(|id| id == super::super::ID), "withTokens {with_tokens}: {pool:?}");
            }
            assert!(pouch_adds_it(60));
        }

        #[test]
        fn r5865656_heals_its_hero_5_gives_it_armor_1_and_draws_1() {
            let mut s = potion(false);
            let mana = unspent_mana_of(s.state(), P1);
            s.play(super::super::ID, json!({}));
            assert_eq!(hero_of(s.state(), P1).health, 15);
            assert_eq!(hero_armor_of(s.state(), P1), 1);
            assert_eq!(s.hand(P1).len(), 1);
            assert_eq!(unspent_mana_of(s.state(), P1), mana - 1);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5865656_heals_10_gives_armor_2_draws_2_and_replenishes_its_mana() {
            let mut s = potion(true);
            let mana = unspent_mana_of(s.state(), P1);
            s.play(super::super::ID, json!({}));
            assert_eq!(hero_of(s.state(), P1).health, 20);
            assert_eq!(hero_armor_of(s.state(), P1), 2);
            assert_eq!(s.hand(P1).len(), 2);
            assert_eq!(unspent_mana_of(s.state(), P1), mana);
        }
    }
}
