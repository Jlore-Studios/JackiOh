//! SPEC §8.15 S++ #14 Precision Miner mk5 (R5681001, R5680002): Discover a Resource, gained into the hand.

use jackioh_engine::effects::{
    DiscoverResourceArgs, GainResourcesArgs, discover_resource, discovered_card, gain_resources,
};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-014";

const USES: i32 = 2;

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
    use jackioh_engine::testkit::PlayerId::P1;
    use jackioh_engine::testkit::*;

    use super::ID;

    const WATER: &str = "stinkyscapeplusplus-t-water";
    const HEAVY_WATER: &str = "stinkyscapeplusplus-t-heavy-water";
    const OFFERED: usize = 3;
    const USES: usize = 2;
    const SEEDS: usize = 20;

    fn board(seed: &str, radiant: bool) -> Scenario {
        crate::weapon_board(
            seed,
            json!({ "field": [{ "def": ID, "radiant": radiant }] }),
            json!({}),
        )
    }

    /// The open prompt's offer, once it is p1's Discover of three.
    fn offered(s: &Scenario, seed: &str) -> Vec<String> {
        let pending = must(s.state().pending.clone(), "the Discover prompt");
        assert_eq!(pending.kind, PromptKind::Discover, "{seed}");
        assert_eq!(pending.player_id, P1, "{seed}");
        let offer = s.prompt_modes();
        assert_eq!(offer.len(), OFFERED, "{seed}: {offer:?}");
        offer
    }

    fn gained(s: &Scenario) -> Vec<CardInstance> {
        resources_in_hand_of(s.state(), P1)
    }

    /// Both uses, each picking the offer's first: the picks in order.
    fn discover_twice(s: &mut Scenario, seed: &str) -> Vec<String> {
        let mut picks = Vec::new();
        for _ in 0..USES {
            s.activate(ID, json!({}));
            let chosen = offered(s, seed)[0].clone();
            s.answer(pick::mode(&chosen));
            assert!(s.state().pending.is_none(), "{seed}");
            picks.push(chosen);
        }
        picks
    }

    mod base {
        use super::*;

        #[test]
        fn b10_it_discovers_twice_a_turn_and_gains_each_pick() {
            let mut s = board("spp-014-twice", false);
            let picks = discover_twice(&mut s, "spp-014-twice");
            let hand = gained(&s);
            assert_eq!(crate::def_ids(&hand), picks);
            assert!(hand.iter().all(|card| !card.radiant));
        }

        #[test]
        fn b10_a_third_activate_in_the_turn_is_refused() {
            let mut s = board("spp-014-third", false);
            discover_twice(&mut s, "spp-014-third");
            s.expect_refused_with(|s| s.activate(ID, json!({})), "used 2 times this turn");
            assert!(s.state().pending.is_none());
            assert_eq!(gained(&s).len(), USES);
        }

        #[test]
        fn b11_it_never_offers_a_water_or_a_heavy_water() {
            for n in 0..SEEDS {
                let seed = format!("spp-014-water-{n}");
                let mut s = board(&seed, false);
                for _ in 0..USES {
                    s.activate(ID, json!({}));
                    let offer = offered(&s, &seed);
                    assert!(
                        offer.iter().all(|id| id != WATER && id != HEAVY_WATER),
                        "{seed}: {offer:?}"
                    );
                    s.answer(pick::mode(&offer[0]));
                }
            }
        }

        #[test]
        fn b11_it_never_offers_the_same_resource_twice() {
            for n in 0..SEEDS {
                let seed = format!("spp-014-same-{n}");
                let mut s = board(&seed, false);
                for _ in 0..USES {
                    s.activate(ID, json!({}));
                    let offer = offered(&s, &seed);
                    let different: IndexSet<&String> = offer.iter().collect();
                    assert_eq!(different.len(), OFFERED, "{seed}: {offer:?}");
                    s.answer(pick::mode(&offer[0]));
                }
            }
        }

        #[test]
        fn b16_it_carries_the_miner_tag_and_the_miner_pool_holds_it() {
            crate::register_all();
            assert!(crate::card_def(ID).tags.contains(&Tag::Miner));
            let _preview = preview_sets(&[SetName::StinkyscapePlusPlus]);
            let miners = crate::query::pool_ids(&crate::query::miners());
            assert!(miners.contains(&ID.to_string()), "{miners:?}");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn b10_both_picks_are_radiant() {
            let mut s = board("spp-014-radiant", true);
            let picks = discover_twice(&mut s, "spp-014-radiant");
            let hand = gained(&s);
            assert_eq!(crate::def_ids(&hand), picks);
            assert!(hand.iter().all(|card| card.radiant));
        }

        #[test]
        fn b10_radiant_a_third_activate_in_the_turn_is_refused() {
            let mut s = board("spp-014-radiant-third", true);
            discover_twice(&mut s, "spp-014-radiant-third");
            s.expect_refused_with(|s| s.activate(ID, json!({})), "used 2 times this turn");
            assert_eq!(gained(&s).len(), USES);
        }

        #[test]
        fn b11_radiant_it_never_offers_a_water_or_the_same_resource_twice() {
            for n in 0..SEEDS {
                let seed = format!("spp-014-radiant-offer-{n}");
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
    }
}
