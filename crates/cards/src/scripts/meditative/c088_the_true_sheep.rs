//! M #88 The True Sheep (R8853000; SPEC §8.8 row 88, §6.3, R101, R380, R386, R1221, R1222, R1420, R5382004, R5382005).
//! The worth is the static flag `playChoices.tributeValueOf` reads through the declared `worth` (R386),
//! toward a play's Tribute X only (R101). The Discover names the pool by query, never by ids, so no
//! `defId` pool skips the R1420 gate or lets tokens in.

use jackioh_engine::effects::{add_to_hand, discover_from_catalog};
use jackioh_engine::prelude::*;

pub const ID: &str = "meditative-088";

/// The one resume step: the Discover's answer comes back here (§10.6).
const PICKED: &str = "picked";

/// R29: Discover is 1 of 3, said explicitly.
const OFFERED: i32 = 3;

/// The catalog's declared `worth`, read off the face that is up (R386).
fn worth() -> Param {
    match crate::card_def(ID)
        .params
        .as_ref()
        .and_then(|params| params.iter().find(|entry| entry.key == "worth"))
    {
        Some(param) => param.clone(),
        None => panic!("meditative-088 declares its worth (catalog params)"),
    }
}

fn sheep(radiant: bool) -> Script {
    let worth = if radiant { worth().radiant } else { worth().base };
    Script {
        static_flags: Some(StaticFlags {
            tribute_worth: Some(worth),
            ..StaticFlags::default()
        }),
        cry: Some(hook(move |_ctx| {
            // R1221: the pool is every non-token Tribute-cost card, by query, never a defId list.
            let discover: DiscoverFromCatalogArgs = json_as(json!({
                "step": PICKED,
                "count": OFFERED,
                "query": { "tribute": true },
                "prompt": if radiant {
                    "Discover a Radiant card with Tribute"
                } else {
                    "Discover a card with Tribute"
                },
            }));
            vec![discover_from_catalog(discover)]
        })),
        resume: IndexMap::from([(
            PICKED,
            // A Discover's pick arrives as a `mode` selection carrying a catalog id (§10.6); it goes to
            // the hand and the Sheep stays (R1222).
            hook(move |ctx| {
                let Some(picked) = chosen_options(ctx).into_iter().next() else {
                    return vec![];
                };
                vec![add_to_hand(json_as(json!({
                    "defId": picked,
                    "radiant": radiant,
                    "costOverride": param(ctx, "setCost"),
                })))]
            }),
        )]),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: sheep(false),
        radiant: sheep(true),
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, OFFERED};
    use crate::testing::*;

    const FILLER: &str = "core-016";
    const MAX: &str = "classic-080"; // BOOM! Big Max: Tribute 3

    fn holding(seed: &str, radiant: bool) -> Scenario {
        crate::scenario(json!({
            "seed": seed,
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "library": [FILLER, FILLER], "mana": 10 },
            "p2": { "hand": [FILLER], "library": [FILLER, FILLER] },
        }))
    }

    /// The registered script's static flags for one face.
    fn flags(face: &Script) -> StaticFlags {
        face.static_flags.clone().unwrap_or_default()
    }

    mod m88_the_true_sheep {
        use super::*;

        mod base {
            use super::*;

            #[test]
            fn r1221_the_pool_is_the_tribute_cost_cards() {
                let mut s = holding("sheep-pool", false);
                s.play(ID, json!({ "zone": 1 }));
                let options = s.prompt_modes();
                assert_eq!(options.len(), OFFERED as usize);
                let mut sorted = options.clone();
                sorted.sort();
                sorted.dedup();
                assert_eq!(sorted.len(), options.len(), "three different options");
                for def_id in &options {
                    let def = crate::card_def(def_id);
                    assert!(!def.token, "{def_id}");
                    let entry = registered_entry(def_id).expect("a registered card");
                    assert!(
                        entry.base.static_flags.as_ref().is_some_and(|flag| flag.tribute.unwrap_or(0) > 0),
                        "{def_id} carries a Tribute cost",
                    );
                }
            }

            #[test]
            fn r1221_the_tribute_query_holds_the_forty_shipped_tribute_cost_cards() {
                crate::register_all();
                // A pool naming no set draws from the sets that ship (R1420), as SPEC §8.8 row 88 lists
                // them. Turtinator's Tribute is an Activate's cost, M #97's buildings are tokens, and
                // S+ #129, #138 and #139 only add Tribute cards, so none is in it. Read unrotated, not
                // as the pool probe (#3117) does: this tests content and order.
                let pool: Vec<&str> = jackioh_engine::testkit::with_pool_shift(0, || {
                    jackioh_engine::catalog::query(&CatalogQueryArgs {
                        tribute: Some(true),
                        ..CatalogQueryArgs::default()
                    })
                })
                .into_iter()
                .map(|def| def.id.as_str())
                .collect();
                assert_eq!(
                    pool,
                    [
                        "core-055",
                        "core-066",
                        "classic-045",
                        "classic-061",
                        "classic-080",
                        "meditative-007",
                        "meditative-025",
                        "meditative-091",
                        "stinkyscape-018",
                        "stinkyscape-026",
                        "stinkyscape-074",
                        "stinkyscape-080",
                        "stinkyscape-085",
                        "stinkyscape-086",
                        "stinkyscape-096",
                        "stinkyscape-109",
                        "stinkyscape-113",
                        "stinkyscape-115",
                        "traininggrounds-025",
                        "traininggrounds-054",
                        "stinkyscapeplus-004",
                        "stinkyscapeplus-007",
                        "stinkyscapeplus-021",
                        "stinkyscapeplus-052",
                        "stinkyscapeplus-072",
                        "stinkyscapeplus-113",
                        "stinkyscapeplus-114",
                        "stinkyscapeplus-118",
                        "stinkyscapeplus-119",
                        "stinkyscapeplus-122",
                        "stinkyscapeplus-123",
                        "stinkyscapeplus-124",
                        "stinkyscapeplus-125",
                        "stinkyscapeplus-126",
                        "stinkyscapeplus-127",
                        "stinkyscapeplus-159",
                        "stinkyscapeplus-160",
                        "felinorsvshumans-002",
                        "felinorsvshumans-040",
                        // S++ #21 Hydrax, Tribute 1 since issue #6510 (R6510000).
                        "stinkyscapeplusplus-021",
                        // Vainglorious #149 and #189 since its release (R8144000).
                        "vainglorious-149",
                        "vainglorious-189",
                    ]
                );
                // `false` forbids them.
                let without = jackioh_engine::catalog::query(&CatalogQueryArgs {
                    tribute: Some(false),
                    ..CatalogQueryArgs::default()
                });
                assert!(without.iter().all(|def| !pool.contains(&def.id.as_str())));
                assert!(!without.is_empty());
            }

            #[test]
            fn r1222_discovers_three_different_to_hand_and_stays() {
                let mut s = holding("sheep-stays", false);
                s.play(ID, json!({ "zone": 1 }));
                let picked = s.prompt_modes().into_iter().next().expect("three options");
                let hand = s.hand(P1).len();
                s.answer(json!(picked));
                let after = def_ids(&s.hand(P1));
                assert_eq!(after.len(), hand + 1);
                assert!(after.contains(&picked));
                let pick = s.hand(P1).into_iter().find(|card| card.def_id == picked).expect("the pick");
                assert!(!pick.radiant);
                s.expect_in_zone(ID, "field");
            }

            #[test]
            fn r1222_the_pick_costs_1() {
                let mut s = holding("sheep-costs", false);
                s.play(ID, json!({ "zone": 1 }));
                let picked = s.prompt_modes().into_iter().next().expect("three options");
                s.answer(json!(picked));
                let pick = s.hand(P1).into_iter().find(|card| card.def_id == picked).expect("the pick");
                assert_eq!(pick.cost_override, Some(1));
            }

            #[test]
            fn r386_its_set_cost_reads_through_param() {
                let mut s = holding("sheep-costs", false);
                step_param(s.card_mut(ID), "setCost", -1);
                s.play(ID, json!({ "zone": 1 }));
                let picked = s.prompt_modes().into_iter().next().expect("three options");
                s.answer(json!(picked));
                let pick = s.hand(P1).into_iter().find(|card| card.def_id == picked).expect("the pick");
                assert_eq!(pick.cost_override, Some(0));
            }

            #[test]
            fn worth_5_pays_boom_big_maxs_tribute_3_alone() {
                let mut s = crate::scenario(json!({
                    "seed": "sheep-pays",
                    "p1": { "field": [ID], "hand": [MAX, FILLER], "library": [FILLER, FILLER], "mana": 10 },
                    "p2": { "hand": [FILLER], "library": [FILLER, FILLER] },
                }));
                let sheep = s.card(ID).id.clone();
                let big = s.card(MAX).clone();
                // Worth 5 pays the whole Tribute 3 as a set of one (R101).
                let sets = legal_tribute_sets(s.state(), P1, &big);
                assert!(sets.contains(&vec![sheep.clone()]));
                s.play(MAX, json!({ "zone": 2, "tributes": [sheep] }));
                s.expect_in_zone(MAX, "field");
            }

            #[test]
            fn worth_reads_through_param() {
                let def = crate::card_def(ID);
                let param = def.params.as_ref().and_then(|params| params.iter().find(|entry| entry.key == "worth")).expect("worth");
                assert_eq!((param.base, param.radiant), (5, 12));
                let entry = registered_entry(ID).expect("registered");
                assert_eq!(flags(&entry.base).tribute_worth, Some(5));
            }
        }

        mod radiant {
            use super::*;

            #[test]
            fn the_pick_is_radiant_and_the_worth_is_12() {
                let mut s = holding("sheep-radiant", true);
                s.play(ID, json!({ "zone": 1 }));
                let picked = s.prompt_modes().into_iter().next().expect("three options");
                s.answer(json!(picked));
                let pick = s.hand(P1).into_iter().find(|card| card.def_id == picked).expect("the pick");
                assert!(pick.radiant);
                assert_eq!(pick.cost_override, Some(0));
                let entry = registered_entry(ID).expect("registered");
                assert_eq!(flags(&entry.radiant).tribute_worth, Some(12));
                let stats = s.stats(ID);
                assert_eq!((stats.attack, stats.health), (2, 2));
            }
        }
    }
}
