//! SPEC §8.15 S++ #14 Precision Miner mk5 (R1751000, R1852000, R1840002, R5680002, R5681001, R5680001, R10343012, R767000).
//! Discover `resources` Resources one after another, each gained into the hand; `script_before_10343` one a use,
//! twice a turn.

use crate::scripts::series::{gathering, precision_miner};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-014";

const USES_BEFORE_10343: i32 = 2;

pub fn script() -> CardScripts {
    gathering::precision_miner()
}

pub fn script_before_10343() -> CardScripts {
    precision_miner::script(USES_BEFORE_10343)
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    const WATER: &str = "stinkyscapeplusplus-t-water";
    const HEAVY_WATER: &str = "stinkyscapeplusplus-t-heavy-water";
    const OFFERED: usize = 3;
    const DISCOVERS: usize = 2;
    const SEEDS: usize = 20;

    fn board(seed: &str, radiant: bool) -> Scenario {
        crate::weapon_board(
            seed,
            json!({ "field": [card_spec(ID, radiant)] }),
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

    /// One use, picking the first of both offers: the picks in order.
    fn discover_twice(s: &mut Scenario, seed: &str) -> Vec<String> {
        let mut picks = Vec::new();
        s.activate(ID, json!({}));
        for _ in 0..DISCOVERS {
            let chosen = offered(s, seed)[0].clone();
            s.answer(pick::mode(&chosen));
            picks.push(chosen);
        }
        assert!(s.state().pending.is_none(), "{seed}");
        picks
    }

    mod base {
        use super::*;

        #[test]
        fn r1751000_r10343012_one_activate_discovers_twice_and_gains_each_pick() {
            let mut s = board("spp-014-twice", false);
            let picks = discover_twice(&mut s, "spp-014-twice");
            let hand = gained(&s);
            assert_eq!(crate::def_ids(&hand), picks);
            assert!(hand.iter().all(|card| !card.radiant));
        }

        #[test]
        fn r1751000_r10343012_a_second_activate_in_the_turn_is_refused() {
            let mut s = board("spp-014-third", false);
            discover_twice(&mut s, "spp-014-third");
            s.expect_refused_with(|s| s.activate(ID, json!({})), "already been used");
            assert_no_prompt(&s);
            assert_eq!(gained(&s).len(), DISCOVERS);
        }

        #[test]
        fn r767000_r10343012_the_kept_script_discovers_once_a_use_twice_a_turn() {
            crate::under_kept(ID, super::super::script_before_10343(), || {
                let mut s = board("spp-014-kept", false);
                for used in 1..=super::super::USES_BEFORE_10343 as usize {
                    s.activate(ID, json!({}));
                    let chosen = offered(&s, "spp-014-kept")[0].clone();
                    s.answer(pick::mode(&chosen));
                    assert_no_prompt(&s);
                    assert_eq!(gained(&s).len(), used);
                }
                s.expect_refused_with(|s| s.activate(ID, json!({})), "used 2 times this turn");
            });
        }

        #[test]
        fn r5680002_it_never_offers_a_water_or_a_heavy_water() {
            for n in 0..SEEDS {
                let seed = format!("spp-014-water-{n}");
                let mut s = board(&seed, false);
                s.activate(ID, json!({}));
                for _ in 0..DISCOVERS {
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
        fn r5681001_it_never_offers_the_same_resource_twice() {
            for n in 0..SEEDS {
                let seed = format!("spp-014-same-{n}");
                let mut s = board(&seed, false);
                s.activate(ID, json!({}));
                for _ in 0..DISCOVERS {
                    let offer = offered(&s, &seed);
                    let different: IndexSet<&String> = offer.iter().collect();
                    assert_eq!(different.len(), OFFERED, "{seed}: {offer:?}");
                    s.answer(pick::mode(&offer[0]));
                }
            }
        }

        #[test]
        fn r5680001_it_carries_the_miner_tag_and_the_miner_pool_holds_it() {
            crate::stinkyscape_family::miner_pool_holds(ID);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn both_picks_are_radiant() {
            let mut s = board("spp-014-radiant", true);
            let picks = discover_twice(&mut s, "spp-014-radiant");
            let hand = gained(&s);
            assert_eq!(crate::def_ids(&hand), picks);
            assert!(hand.iter().all(|card| card.radiant));
        }

        #[test]
        fn r1751000_r10343012_radiant_a_second_activate_in_the_turn_is_refused() {
            let mut s = board("spp-014-radiant-third", true);
            discover_twice(&mut s, "spp-014-radiant-third");
            s.expect_refused_with(|s| s.activate(ID, json!({})), "already been used");
            assert_eq!(gained(&s).len(), DISCOVERS);
        }

        #[test]
        fn r5680002_radiant_it_never_offers_a_water_or_the_same_resource_twice() {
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
