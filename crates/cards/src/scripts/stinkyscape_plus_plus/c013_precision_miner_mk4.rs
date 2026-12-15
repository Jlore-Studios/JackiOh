//! SPEC §8.15 S++ #13 Precision Miner mk4 (R1852000, R384, R1840002, R5680002, R5681001, R5680001).
//! Discover a Resource, gained into the hand.

use jackioh_engine::effects::{
    DiscoverResourceArgs, GainResourcesArgs, discover_resource, discovered_card, gain_resources,
};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-013";

const USES: i32 = 1;

const GAINED: i32 = 1;

const PICKED: &str = "picked";

fn miner(radiant: bool) -> Script {
    let prompt = if radiant {
        "Discover a Radiant Stinkyscape Resource"
    } else {
        "Discover a Stinkyscape Resource"
    };
    let discover = ActivationDecl {
        id: "discover".to_string(),
        label: prompt.to_string(),
        uses: ActivationUses::Count(USES),
        cost: None,
        targets: Vec::new(),
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(move |_ctx| {
            vec![discover_resource(DiscoverResourceArgs {
                step: PICKED.to_string(),
                prompt: Some(prompt.to_string()),
                ..DiscoverResourceArgs::default()
            })]
        }),
    };
    let gain = hook(move |ctx| {
        let Some(picked) = discovered_card(ctx) else {
            return vec![];
        };
        vec![gain_resources(GainResourcesArgs {
            count: GAINED,
            radiant: radiant.then_some(true),
            pool: Some(vec![picked]),
            ..GainResourcesArgs::default()
        })]
    });
    Script {
        activations: vec![discover],
        resume: IndexMap::from([(PICKED, gain)]),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: miner(false),
        radiant: miner(true),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    const WATER: &str = "stinkyscapeplusplus-t-water";
    const HEAVY_WATER: &str = "stinkyscapeplusplus-t-heavy-water";
    const OFFERED: usize = 3;
    const SEEDS: usize = 20;
    const ODDS_SEEDS: usize = 40;
    /// Commons outweigh the Mythic 55 to 1 a draw; an even draw would offer half as many.
    const COMMONS_PER_MYTHIC: usize = 4;
    const NEW_MINERS: [&str; 6] = [
        "stinkyscapeplusplus-013",
        "stinkyscapeplusplus-014",
        "stinkyscapeplusplus-015",
        "stinkyscapeplusplus-016",
        "stinkyscapeplusplus-017",
        "stinkyscapeplusplus-018",
    ];
    const MINERAL_LAUNCHER: &str = "stinkyscapeplusplus-005";

    fn board(seed: &str, radiant: bool) -> Scenario {
        crate::weapon_board(
            seed,
            json!({ "field": [{ "def": ID, "radiant": radiant }] }),
            json!({}),
        )
    }

    /// The open prompt's offer, once it is p1's Discover.
    fn offered(s: &Scenario, seed: &str) -> Vec<String> {
        let pending = must(s.state().pending.clone(), "the Discover prompt");
        assert_eq!(pending.kind, PromptKind::Discover, "{seed}");
        assert_eq!(pending.player_id, P1, "{seed}");
        s.prompt_modes()
    }

    fn gained(s: &Scenario) -> Vec<CardInstance> {
        resources_in_hand_of(s.state(), P1)
    }

    fn rarity_of(def_id: &str) -> Option<PrintedRarity> {
        crate::card_def(def_id).resource.map(|resource| resource.rarity)
    }

    mod base {
        use super::*;

        #[test]
        fn the_pick_is_gained_so_the_marketplace_opens() {
            let mut s = board("spp-013-market", false);
            assert!(s.state().marketplace.is_none());
            s.activate(ID, json!({}));
            let offer = offered(&s, "spp-013-market");
            s.answer(pick::mode(&offer[0]));
            assert!(s.state().marketplace.is_some());
        }

        #[test]
        fn r5681001_its_activate_discovers_three_resources_and_gains_the_pick() {
            let mut s = board("spp-013-pick", false);
            let held = s.hand(P1).len();
            s.activate(ID, json!({}));
            let offer = offered(&s, "spp-013-pick");
            assert_eq!(offer.len(), OFFERED, "{offer:?}");
            let rolling = jackioh_engine::resources::resource_def_ids();
            assert!(offer.iter().all(|id| rolling.contains(id)), "{offer:?}");
            assert!(gained(&s).is_empty(), "nothing is gained before the pick");
            let chosen = offer[1].clone();
            s.answer(pick::mode(&chosen));
            assert!(s.state().pending.is_none());
            let hand = gained(&s);
            assert_eq!(
                crate::def_ids(&hand),
                vec![chosen],
                "the pick, and not the two passed by"
            );
            assert!(!hand[0].radiant);
            assert_eq!(s.hand(P1).len(), held + 1);
        }

        #[test]
        fn r384_a_second_activate_in_the_turn_is_refused() {
            let mut s = board("spp-013-once", false);
            s.activate(ID, json!({}));
            let offer = offered(&s, "spp-013-once");
            s.answer(pick::mode(&offer[0]));
            s.expect_refused_with(|s| s.activate(ID, json!({})), "already been used");
            assert!(s.state().pending.is_none());
            assert_eq!(gained(&s).len(), 1);
        }

        #[test]
        fn r1840002_the_offer_follows_the_resource_rarity_odds() {
            let (mut commons, mut mythics) = (0, 0);
            for n in 0..ODDS_SEEDS {
                let seed = format!("spp-013-odds-{n}");
                let mut s = board(&seed, false);
                s.activate(ID, json!({}));
                for id in offered(&s, &seed) {
                    match rarity_of(&id) {
                        Some(PrintedRarity::Common) => commons += 1,
                        Some(PrintedRarity::Mythic) => mythics += 1,
                        _ => {}
                    }
                }
            }
            assert!(
                commons > COMMONS_PER_MYTHIC * mythics,
                "{commons} Commons and {mythics} Mythics offered"
            );
        }

        #[test]
        fn r5680002_it_never_offers_a_water_or_a_heavy_water() {
            for n in 0..SEEDS {
                let seed = format!("spp-013-water-{n}");
                let mut s = board(&seed, false);
                s.activate(ID, json!({}));
                let offer = offered(&s, &seed);
                assert_eq!(offer.len(), OFFERED, "{seed}: {offer:?}");
                for id in &offer {
                    assert!(id != WATER && id != HEAVY_WATER, "{seed}: {offer:?}");
                    assert!(rarity_of(id).is_some(), "{seed}: {id} is no Resource");
                }
            }
        }

        #[test]
        fn r5681001_it_never_offers_the_same_resource_twice() {
            for n in 0..SEEDS {
                let seed = format!("spp-013-twice-{n}");
                let mut s = board(&seed, false);
                s.activate(ID, json!({}));
                let offer = offered(&s, &seed);
                let different: IndexSet<&String> = offer.iter().collect();
                assert_eq!(different.len(), OFFERED, "{seed}: {offer:?}");
            }
        }

        #[test]
        fn r5680001_the_miner_pool_holds_the_six_new_miners_and_not_the_mineral_launcher() {
            crate::register_all();
            for id in NEW_MINERS {
                assert!(crate::card_def(id).tags.contains(&Tag::Miner), "{id}");
            }
            let miners = crate::query::pool_ids(&crate::query::miners());
            for id in NEW_MINERS {
                assert!(miners.contains(&id.to_string()), "{id}: {miners:?}");
            }
            assert!(!miners.contains(&MINERAL_LAUNCHER.to_string()), "{miners:?}");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn the_pick_is_radiant() {
            let mut s = board("spp-013-radiant", true);
            s.activate(ID, json!({}));
            let offer = offered(&s, "spp-013-radiant");
            assert_eq!(offer.len(), OFFERED, "{offer:?}");
            let chosen = offer[2].clone();
            s.answer(pick::mode(&chosen));
            let hand = gained(&s);
            assert_eq!(crate::def_ids(&hand), vec![chosen]);
            assert!(hand[0].radiant);
        }

        #[test]
        fn r5680002_radiant_it_never_offers_a_water_or_the_same_resource_twice() {
            for n in 0..SEEDS {
                let seed = format!("spp-013-radiant-offer-{n}");
                let mut s = board(&seed, true);
                s.activate(ID, json!({}));
                let offer = offered(&s, &seed);
                let different: IndexSet<&String> = offer.iter().collect();
                assert_eq!(different.len(), OFFERED, "{seed}: {offer:?}");
                assert!(
                    offer.iter().all(|id| id != WATER && id != HEAVY_WATER),
                    "{seed}: {offer:?}"
                );
            }
        }

        #[test]
        fn r384_radiant_a_second_activate_in_the_turn_is_refused() {
            let mut s = board("spp-013-radiant-once", true);
            s.activate(ID, json!({}));
            let offer = offered(&s, "spp-013-radiant-once");
            s.answer(pick::mode(&offer[0]));
            s.expect_refused_with(|s| s.activate(ID, json!({})), "already been used");
            assert_eq!(gained(&s).len(), 1);
        }
    }
}
