//! SPEC §8.15 S++ T-water Water (R5680002, R692, R5683001, R5683002, R6216000, R2250001).
//! Bounce a declared Unit; Radiant, the Units beside it too.

use jackioh_engine::effects::{BoardScope, BounceArgs, TargetSpec, adjacent_to_aimed, bounce};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-t-water";

fn back(target: TargetSpec) -> Effect {
    bounce(BounceArgs {
        target,
        cost_mod: None,
        cost_mod_up_to: None,
        radiant: None,
    })
}

fn face(radiant: bool) -> Script {
    Script {
        targets: vec![TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit"] }))],
        cry: Some(hook(move |ctx| {
            let chosen = TargetSpec::Chosen { index: None };
            let scope = BoardScope::default();
            let beside = if radiant {
                adjacent_to_aimed(&*ctx, &chosen, &scope, TargetAim::Harm)
            } else {
                Vec::new()
            };
            let mut effects = vec![back(chosen)];
            for unit in beside {
                effects.push(back(TargetSpec::Instance { instance_id: unit.id }));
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

    use super::ID;

    /// R6216000: a sale's draw from its range.
    const CREDITS: std::ops::RangeInclusive<i32> = 6..=8;
    const RADIANT_CREDITS: std::ops::RangeInclusive<i32> = 12..=16;
    const ONE: &str = "stand-in (1) 1/1";
    const TWO: &str = "stand-in (2) 2/2";
    const THREE: &str = "stand-in (3) 3/3";
    const FOUR: &str = "stand-in (4) 4/4";
    const OWN: &str = "stand-in (5) 5/5";
    const FIELD_SPELL: &str = "stand-in (1) Field Spell";
    /// Stinkyscape #62 to #66, Miner mk1 to mk5.
    const MINERS: [&str; 5] = [
        "stinkyscape-062",
        "stinkyscape-063",
        "stinkyscape-064",
        "stinkyscape-065",
        "stinkyscape-066",
    ];
    const ROLL_SEEDS: usize = 12;

    /// p1 holds the Water; each side's field and backrow as given.
    fn holding(radiant: bool, mut p1: Value, p2: Value) -> Scenario {
        p1["hand"] = json!([{ "def": ID, "radiant": radiant }]);
        crate::weapon_board("spp-water", p1, p2)
    }

    fn credits(s: &Scenario) -> Option<i32> {
        s.state().players[P1].market_credits
    }

    mod base {
        use super::*;

        #[test]
        fn r692_it_bounces_an_enemy_unit_to_its_owners_hand() {
            let mut s = holding(false, json!({}), json!({ "field": [TWO] }));
            let target = s.unit_at(P2, 1);
            s.play(ID, pick::targets(pick::instance(&target)));
            assert!(s.unit(P2, 1).is_none());
            assert_eq!(crate::def_ids(&s.hand(P2)), vec![TWO.to_string()]);
            assert!(s.hand(P1).iter().all(|card| card.def_id != TWO));
        }

        #[test]
        fn r692_it_bounces_a_friendly_unit_to_its_owners_hand() {
            let mut s = holding(false, json!({ "field": [OWN] }), json!({ "field": [TWO] }));
            let own = s.unit_at(P1, 1);
            s.play(ID, pick::targets(pick::instance(&own)));
            assert!(s.unit(P1, 1).is_none());
            assert_eq!(crate::def_ids(&s.hand(P1)), vec![OWN.to_string()]);
            assert_eq!(s.unit_at(P2, 1).def_id, TWO);
        }

        #[test]
        fn r2250001_played_it_pays_6_to_8_credits() {
            let mut s = holding(false, json!({}), json!({ "field": [TWO] }));
            assert_eq!(credits(&s), None);
            let target = s.unit_at(P2, 1);
            s.play(ID, pick::targets(pick::instance(&target)));
            assert!(
                credits(&s).is_some_and(|paid| CREDITS.contains(&paid)),
                "{:?}",
                credits(&s)
            );
        }

        #[test]
        fn the_units_beside_it_stay() {
            let mut s = holding(false, json!({}), json!({ "field": [ONE, TWO, THREE] }));
            let target = s.unit_at(P2, 2);
            s.play(ID, pick::targets(pick::instance(&target)));
            assert!(s.unit(P2, 2).is_none());
            assert_eq!(s.unit_at(P2, 1).def_id, ONE);
            assert_eq!(s.unit_at(P2, 3).def_id, THREE);
            assert_eq!(crate::def_ids(&s.hand(P2)), vec![TWO.to_string()]);
        }

        #[test]
        fn r5683001_a_hero_is_refused() {
            let mut s = holding(false, json!({}), json!({ "field": [TWO] }));
            s.expect_refused(|s| s.play(ID, pick::targets(pick::hero(P2))));
            s.expect_refused(|s| s.play(ID, pick::targets(pick::hero(P1))));
            assert_eq!(s.unit_at(P2, 1).def_id, TWO);
            assert_eq!(credits(&s), None);
        }

        #[test]
        fn r5683001_a_backrow_card_is_refused() {
            let field_spell = json!({ "def": FIELD_SPELL, "faceUp": true });
            let mut s = holding(
                false,
                json!({}),
                json!({ "field": [TWO], "backrow": [field_spell] }),
            );
            let backrow = must(s.backrow(P2, 1), "p2's Field Spell");
            s.expect_refused(|s| s.play(ID, pick::targets(pick::instance(&backrow))));
            assert!(s.backrow(P2, 1).is_some());
            assert!(s.hand(P2).is_empty());
        }

        #[test]
        fn r5680002_water_never_rolls_over_every_resource() {
            crate::register_all();
            let rolling = jackioh_engine::resources::resource_def_ids();
            assert!(!rolling.is_empty());
            assert!(!rolling.contains(&ID.to_string()), "{rolling:?}");
        }

        #[test]
        fn r5680002_no_miner_mk1_to_mk5_ever_gains_a_water() {
            let mut gained = 0;
            for miner in MINERS {
                for n in 0..ROLL_SEEDS {
                    let seed = format!("spp-water-{miner}-{n}");
                    let mut s = crate::weapon_board(&seed, json!({ "field": [miner] }), json!({}));
                    s.activate(miner, json!({ "ability": "mine" }));
                    for card in resources_in_hand_of(s.state(), P1) {
                        assert_ne!(card.def_id, ID, "{seed}");
                        gained += 1;
                    }
                }
            }
            assert!(gained > 0, "the Miners gained nothing");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5683002_it_bounces_the_unit_and_the_units_beside_it() {
            let mut s = holding(
                true,
                json!({ "field": [{ "def": OWN, "lane": 2 }] }),
                json!({ "field": [ONE, TWO, THREE, FOUR] }),
            );
            let target = s.unit_at(P2, 2);
            s.play(ID, pick::targets(pick::instance(&target)));
            for lane in 1..=3 {
                assert!(s.unit(P2, lane).is_none(), "lane {lane}");
            }
            let mut bounced = crate::def_ids(&s.hand(P2));
            bounced.sort();
            assert_eq!(bounced, vec![ONE.to_string(), TWO.to_string(), THREE.to_string()]);
            assert_eq!(s.unit_at(P2, 4).def_id, FOUR, "lane 4 is not beside lane 2");
            assert_eq!(
                s.unit_at(P1, 2).def_id,
                OWN,
                "the Unit across the lane is not beside it"
            );
        }

        #[test]
        fn r5683002_radiant_at_an_end_lane_it_bounces_the_one_unit_beside_it() {
            let mut s = holding(true, json!({}), json!({ "field": [ONE, TWO, THREE] }));
            let target = s.unit_at(P2, 1);
            s.play(ID, pick::targets(pick::instance(&target)));
            let mut bounced = crate::def_ids(&s.hand(P2));
            bounced.sort();
            assert_eq!(bounced, vec![ONE.to_string(), TWO.to_string()]);
            assert_eq!(s.unit_at(P2, 3).def_id, THREE);
        }

        #[test]
        fn r5683002_radiant_a_friendly_target_bounces_its_friendly_neighbours_only() {
            let mut s = holding(
                true,
                json!({ "field": [ONE, TWO, THREE] }),
                json!({ "field": [FOUR] }),
            );
            let target = s.unit_at(P1, 2);
            s.play(ID, pick::targets(pick::instance(&target)));
            let mut bounced = crate::def_ids(&s.hand(P1));
            bounced.sort();
            assert_eq!(bounced, vec![ONE.to_string(), TWO.to_string(), THREE.to_string()]);
            assert_eq!(s.unit_at(P2, 1).def_id, FOUR);
            assert!(s.hand(P2).is_empty());
        }

        #[test]
        fn r2250001_radiant_played_it_pays_12_to_16_credits() {
            let mut s = holding(true, json!({}), json!({ "field": [TWO] }));
            let target = s.unit_at(P2, 1);
            s.play(ID, pick::targets(pick::instance(&target)));
            assert!(
                credits(&s).is_some_and(|paid| RADIANT_CREDITS.contains(&paid)),
                "{:?}",
                credits(&s)
            );
        }

        #[test]
        fn r5683001_radiant_a_hero_or_a_backrow_card_is_refused() {
            let field_spell = json!({ "def": FIELD_SPELL, "faceUp": true });
            let mut s = holding(
                true,
                json!({}),
                json!({ "field": [TWO], "backrow": [field_spell] }),
            );
            let backrow = must(s.backrow(P2, 1), "p2's Field Spell");
            s.expect_refused(|s| s.play(ID, pick::targets(pick::hero(P2))));
            s.expect_refused(|s| s.play(ID, pick::targets(pick::instance(&backrow))));
            assert_eq!(s.unit_at(P2, 1).def_id, TWO);
            assert!(s.backrow(P2, 1).is_some());
            assert_eq!(credits(&s), None);
        }
    }

    #[test]
    fn r5683001_a_stolen_unit_goes_to_its_controllers_hand_and_an_empty_field_still_plays() {
        let mut s = holding(false, json!({ "field": [TWO] }), json!({}));
        let stolen = s.unit_at(P1, 1).id;
        s.card_mut(stolen.as_str()).owner = P2;
        s.play(ID, pick::targets(pick::id(&stolen)));
        assert_eq!(crate::ids(&s.hand(P1)), [stolen]);
        assert!(s.hand(P2).is_empty());

        let mut s = holding(false, json!({}), json!({}));
        s.play(ID, json!({}));
        assert!(s.hand(P1).is_empty());
        assert!(
            credits(&s).is_some_and(|paid| CREDITS.contains(&paid)),
            "{:?}",
            credits(&s)
        );
    }

    #[test]
    fn r5683002_radiant_the_pick_goes_first_and_a_neighbour_immune_to_spells_stays() {
        let immune = "stand-in (1) 1/1 Immune to Spells";
        let mut s = holding(true, json!({}), json!({ "field": [immune, TWO, THREE] }));
        let target = s.unit_at(P2, 2).id;
        s.play(ID, pick::targets(pick::id(&target)));
        assert_eq!(crate::def_ids(&s.hand(P2)), [TWO, THREE]);
        assert_eq!(s.unit_at(P2, 1).def_id, immune);
    }
}
