//! SPEC §8.15 S++ #16 Strip Miner mk5 (R1751000, R5236020, R5680002, R5382003, R5680001, R6510000, R7203003,
//! R7203011, R767000). Gain `resources` Resources at its net luck. Since issue #8341 (Stinkyscape++ Balance
//! Changes VI) an Activate once a turn of 6 Resources, which a full hand burns (R317); twice a turn of 3 before,
//! which `script_before_balance_vi` keeps (R767000).

use jackioh_engine::effects::{GainResourcesArgs, gain_lucky_resources};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-016";

/// "Activate": once a turn since issue #8341.
const USES: i32 = 1;
/// "Activate 2" before it.
const USES_BEFORE_BALANCE_VI: i32 = 2;

fn miner(radiant: bool, repeats: bool, uses: i32) -> Script {
    let label = if radiant {
        "Gain random Radiant Stinkyscape Resources"
    } else {
        "Gain random Stinkyscape Resources"
    };
    let mine = ActivationDecl {
        id: "mine".to_string(),
        label: label.to_string(),
        uses: ActivationUses::Count(uses),
        cost: None,
        targets: Vec::new(),
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(move |ctx| {
            vec![gain_lucky_resources(GainResourcesArgs {
                count: param(&*ctx, "resources"),
                radiant: radiant.then_some(true),
                repeats: repeats.then_some(true),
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
        base: miner(false, true, USES),
        radiant: miner(true, true, USES),
    }
}

/// R767000: before Stinkyscape++ Balance Changes VI, Activate 2.
pub fn script_before_balance_vi() -> CardScripts {
    CardScripts {
        base: miner(false, true, USES_BEFORE_BALANCE_VI),
        radiant: miner(true, true, USES_BEFORE_BALANCE_VI),
    }
}

pub fn script_before_7203() -> CardScripts {
    CardScripts {
        base: miner(false, false, USES_BEFORE_BALANCE_VI),
        radiant: miner(true, false, USES_BEFORE_BALANCE_VI),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::{ID, script_before_7203, script_before_balance_vi};

    const WATER: &str = "stinkyscapeplusplus-t-water";
    const HEAVY_WATER: &str = "stinkyscapeplusplus-t-heavy-water";
    const GAINED: usize = 6;
    const USES: usize = 1;
    const TUNED: i32 = 5;
    /// Unlucky 1 (R7203003).
    const NET_LUCK: i32 = -1;
    const SEEDS: usize = 12;
    const LUCK_SEEDS: usize = 50;

    fn board(seed: &str, radiant: bool) -> Scenario {
        crate::weapon_board(
            seed,
            json!({ "field": [card_spec(ID, radiant)] }),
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
        fn r1751000_its_one_use_a_turn_gains_six_random_resources() {
            let mut s = board("spp-016-gain", false);
            for use_ in 1..=USES {
                s.activate(ID, json!({}));
                assert_eq!(gained(&s).len(), use_ * GAINED, "after use {use_}");
            }
            assert!(gained(&s).iter().all(|card| !card.radiant));
            all_rolled(&s, "spp-016-gain");
        }

        #[test]
        fn r1751000_a_second_activate_in_the_turn_is_refused() {
            let mut s = board("spp-016-third", false);
            for _ in 0..USES {
                s.activate(ID, json!({}));
            }
            s.expect_refused_with(|s| s.activate(ID, json!({})), "already been used this turn");
            assert_eq!(gained(&s).len(), USES * GAINED);
        }

        #[test]
        fn the_count_reads_its_resources_number() {
            let mut s = board("spp-016-tuned", false);
            set_param(s.card_mut(ID), "resources", TUNED);
            s.activate(ID, json!({}));
            assert_eq!(gained(&s).len(), TUNED as usize);
        }

        #[test]
        fn r5236020_r7203003_unlucky_1_keeps_the_commoner_of_two_rolls() {
            let (unlucky, even) = with_unique_draws(false, || {
                let (mut unlucky, mut even) = (0, 0);
                for n in 0..LUCK_SEEDS {
                    let seed = format!("spp-016-luck-{n}");
                    let mut s = board(&seed, false);
                    assert_eq!(net_luck(&s), NET_LUCK, "it prints Unlucky 1");
                    s.activate(ID, json!({}));
                    unlucky += commons(&s);
                    let mut s = board(&seed, false);
                    crate::give_lucky(&mut s, ID, -NET_LUCK);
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
        fn r5680002_it_never_gains_a_water_or_a_heavy_water() {
            for n in 0..SEEDS {
                let seed = format!("spp-016-water-{n}");
                let mut s = board(&seed, false);
                for _ in 0..USES {
                    s.activate(ID, json!({}));
                }
                assert_eq!(gained(&s).len(), USES * GAINED, "{seed}");
                all_rolled(&s, &seed);
            }
        }

        #[test]
        fn r317_a_hand_with_room_for_fewer_burns_the_rest() {
            let room = 2;
            let hand = vec![FILLER; HAND_CAP as usize - room];
            let mut s = crate::weapon_board(
                "spp-016-burn",
                json!({ "field": [ID], "hand": hand }),
                json!({}),
            );
            s.activate(ID, json!({}));
            assert_eq!(gained(&s).len(), room);
            assert_eq!(s.hand(P1).len(), HAND_CAP as usize);
        }

        #[test]
        fn r767000_kept_before_balance_vi_it_gains_three_twice_a_turn() {
            // Its declared `resources` as it was, 3 on both faces.
            let old = |def: &mut CardDef| {
                def.params = serde_json::from_value(json!([
                    { "key": "resources", "base": 3, "radiant": 3, "better": "up", "step": 1, "min": 1 },
                ]))
                .unwrap();
            };
            crate::under_kept_as(ID, script_before_balance_vi(), old, || {
                let mut s = board("spp-016-kept-vi", false);
                for use_ in 1..=2 {
                    s.activate(ID, json!({}));
                    assert_eq!(gained(&s).len(), use_ * 3, "after use {use_}");
                }
                s.expect_refused_with(|s| s.activate(ID, json!({})), "used 2 times this turn");
            });
        }

        #[test]
        fn r5680001_it_carries_the_miner_tag_and_the_miner_pool_holds_it() {
            crate::stinkyscape_family::miner_pool_holds(ID);
        }

        #[test]
        fn r7203011_one_use_can_gain_the_same_resource_twice() {
            let repeated = (0..4 * SEEDS).any(|n| {
                let mut s = board(&format!("spp-016-repeat-{n}"), false);
                s.activate(ID, json!({}));
                let ids: Vec<String> = gained(&s).into_iter().map(|card| card.def_id).collect();
                (1..ids.len()).any(|at| ids[..at].contains(&ids[at]))
            });
            assert!(repeated, "some seed repeats a Resource within one use");
        }

        #[test]
        fn r767000_the_kept_script_keeps_one_uses_resources_distinct() {
            crate::under_kept(ID, script_before_7203(), || {
                for n in 0..SEEDS {
                    let mut s = board(&format!("spp-016-kept-{n}"), false);
                    s.activate(ID, json!({}));
                    let ids: Vec<String> = gained(&s).into_iter().map(|card| card.def_id).collect();
                    assert!((1..ids.len()).all(|at| !ids[..at].contains(&ids[at])), "{ids:?}");
                }
            });
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn it_gains_six_radiant_resources_a_use() {
            let mut s = board("spp-016-radiant", true);
            for use_ in 1..=USES {
                s.activate(ID, json!({}));
                assert_eq!(gained(&s).len(), use_ * GAINED, "after use {use_}");
            }
            assert!(gained(&s).iter().all(|card| card.radiant));
            all_rolled(&s, "spp-016-radiant");
        }

        #[test]
        fn r1751000_radiant_a_second_activate_in_the_turn_is_refused() {
            let mut s = board("spp-016-radiant-third", true);
            for _ in 0..USES {
                s.activate(ID, json!({}));
            }
            s.expect_refused_with(|s| s.activate(ID, json!({})), "already been used this turn");
            assert_eq!(gained(&s).len(), USES * GAINED);
        }

        #[test]
        fn r5236020_r7203003_radiant_it_still_rolls_at_net_luck_minus_1() {
            let (unlucky, even) = with_unique_draws(false, || {
                let (mut unlucky, mut even) = (0, 0);
                for n in 0..LUCK_SEEDS {
                    let seed = format!("spp-016-radiant-luck-{n}");
                    let mut s = board(&seed, true);
                    assert_eq!(net_luck(&s), NET_LUCK);
                    s.activate(ID, json!({}));
                    unlucky += commons(&s);
                    let mut s = board(&seed, true);
                    crate::give_lucky(&mut s, ID, -NET_LUCK);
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
