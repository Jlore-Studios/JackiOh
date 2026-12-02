//! SPEC §8.15 S++ #15 Strip Miner mk4 (R5382003, R5236020): gain `resources` Resources at its net luck.

use jackioh_engine::effects::{GainResourcesArgs, gain_lucky_resources};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-015";

const USES: i32 = 1;

fn miner(radiant: bool) -> Script {
    let label = if radiant {
        "Gain random Radiant Stinkyscape Resources"
    } else {
        "Gain random Stinkyscape Resources"
    };
    let mine = ActivationDecl {
        id: "mine".to_string(),
        label: label.to_string(),
        uses: ActivationUses::Count(USES),
        cost: None,
        targets: Vec::new(),
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(move |ctx| {
            vec![gain_lucky_resources(GainResourcesArgs {
                count: param(&*ctx, "resources"),
                radiant: radiant.then_some(true),
                ..GainResourcesArgs::default()
            })]
        }),
    };
    Script {
        activations: vec![mine],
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
    const GAINED: usize = 4;
    const TUNED: i32 = 2;
    const NET_LUCK: i32 = -1;
    const SEEDS: usize = 12;
    const LUCK_SEEDS: usize = 40;

    fn board(seed: &str, radiant: bool) -> Scenario {
        crate::weapon_board(
            seed,
            json!({ "field": [{ "def": ID, "radiant": radiant }] }),
            json!({}),
        )
    }

    fn gained(s: &Scenario) -> Vec<CardInstance> {
        resources_in_hand_of(s.state(), P1)
    }

    /// Every gained card is a Resource that rolls over every Resource: never a Water.
    fn all_rolled(s: &Scenario, seed: &str) {
        let rolling = jackioh_engine::resources::resource_def_ids();
        for card in gained(s) {
            assert!(card.def_id != WATER && card.def_id != HEAVY_WATER, "{seed}");
            assert!(rolling.contains(&card.def_id), "{seed}: {}", card.def_id);
        }
    }

    fn commons(s: &Scenario) -> usize {
        gained(s)
            .iter()
            .filter(|card| {
                crate::card_def(&card.def_id)
                    .resource
                    .is_some_and(|resource| resource.rarity == PrintedRarity::Common)
            })
            .count()
    }

    fn net_luck(s: &Scenario) -> i32 {
        jackioh_engine::query::lucky_on(s.state(), s.card(ID))
    }

    mod base {
        use super::*;

        #[test]
        fn b12_its_activate_gains_four_random_resources() {
            let mut s = board("spp-015-gain", false);
            let held = s.hand(P1).len();
            s.activate(ID, json!({}));
            let hand = gained(&s);
            assert_eq!(hand.len(), GAINED);
            assert!(hand.iter().all(|card| !card.radiant));
            assert_eq!(s.hand(P1).len(), held + GAINED);
            assert!(s.state().pending.is_none(), "a gain asks nothing");
            all_rolled(&s, "spp-015-gain");
        }

        #[test]
        fn b12_a_second_activate_in_the_turn_is_refused() {
            let mut s = board("spp-015-once", false);
            s.activate(ID, json!({}));
            s.expect_refused_with(|s| s.activate(ID, json!({})), "already been used");
            assert_eq!(gained(&s).len(), GAINED);
        }

        #[test]
        fn b12_the_count_reads_its_resources_number() {
            let mut s = board("spp-015-tuned", false);
            set_param(s.card_mut(ID), "resources", TUNED);
            s.activate(ID, json!({}));
            assert_eq!(gained(&s).len(), TUNED as usize);
        }

        #[test]
        fn b12_unlucky_1_keeps_the_commoner_of_two_rolls() {
            let (unlucky, even) = with_unique_draws(false, || {
                let (mut unlucky, mut even) = (0, 0);
                for n in 0..LUCK_SEEDS {
                    let seed = format!("spp-015-luck-{n}");
                    let mut s = board(&seed, false);
                    assert_eq!(net_luck(&s), NET_LUCK, "it prints Unlucky 1");
                    s.activate(ID, json!({}));
                    unlucky += commons(&s);
                    let mut s = board(&seed, false);
                    crate::give_lucky(&mut s, ID, 1);
                    assert_eq!(net_luck(&s), 0);
                    s.activate(ID, json!({}));
                    even += commons(&s);
                }
                (unlucky, even)
            });
            assert!(
                unlucky > even,
                "{unlucky} Commons at net luck -1, {even} at net luck 0"
            );
        }

        #[test]
        fn b12_it_never_gains_a_water_or_a_heavy_water() {
            for n in 0..SEEDS {
                let seed = format!("spp-015-water-{n}");
                let mut s = board(&seed, false);
                s.activate(ID, json!({}));
                assert_eq!(gained(&s).len(), GAINED, "{seed}");
                all_rolled(&s, &seed);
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
        fn b12_it_gains_four_radiant_resources() {
            let mut s = board("spp-015-radiant", true);
            s.activate(ID, json!({}));
            let hand = gained(&s);
            assert_eq!(hand.len(), GAINED);
            assert!(hand.iter().all(|card| card.radiant));
            all_rolled(&s, "spp-015-radiant");
        }

        #[test]
        fn b12_radiant_a_second_activate_in_the_turn_is_refused() {
            let mut s = board("spp-015-radiant-once", true);
            s.activate(ID, json!({}));
            s.expect_refused_with(|s| s.activate(ID, json!({})), "already been used");
            assert_eq!(gained(&s).len(), GAINED);
        }

        #[test]
        fn b12_radiant_it_still_rolls_at_net_luck_minus_1() {
            let (unlucky, even) = with_unique_draws(false, || {
                let (mut unlucky, mut even) = (0, 0);
                for n in 0..LUCK_SEEDS {
                    let seed = format!("spp-015-radiant-luck-{n}");
                    let mut s = board(&seed, true);
                    assert_eq!(net_luck(&s), NET_LUCK);
                    s.activate(ID, json!({}));
                    unlucky += commons(&s);
                    let mut s = board(&seed, true);
                    crate::give_lucky(&mut s, ID, 1);
                    s.activate(ID, json!({}));
                    even += commons(&s);
                }
                (unlucky, even)
            });
            assert!(
                unlucky > even,
                "{unlucky} Commons at net luck -1, {even} at net luck 0"
            );
        }
    }
}
