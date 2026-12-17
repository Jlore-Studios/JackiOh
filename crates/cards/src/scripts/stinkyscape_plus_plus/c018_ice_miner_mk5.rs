//! SPEC §8.15 S++ #18 Ice Miner mk5 (R987, R5683000, R5680002, R1751000, R5680001, R767000, R6510005, R1841000, R7203030).
//! Activate, gain a Water or a Heavy Water.
//! R6510005: once a turn since issue #6510; `script_before_6510` twice (R767000).
//! R7203030: since issue #7203 each use cools down through its owner's next turn (R1841000);
//! `script_before_7203` has no cooldown (R767000).

use jackioh_engine::effects::{GainResourcesArgs, gain_resources};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-018";

const USES: i32 = 1;
/// Before issue #6510 (R6510005).
const USES_BEFORE_6510: i32 = 2;

const GAINED: i32 = 1;

fn miner(radiant: bool, uses: i32, cools: bool) -> Script {
    let label = if radiant {
        "Gain a Radiant Water or a Radiant Heavy Water"
    } else {
        "Gain a Water or a Heavy Water"
    };
    let ice = ActivationDecl {
        id: "ice".to_string(),
        label: label.to_string(),
        uses: ActivationUses::Count(uses),
        cost: cools.then(|| ActivationCost {
            extra_turn_cooldown: Some(true),
            ..ActivationCost::default()
        }),
        targets: Vec::new(),
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(move |ctx| {
            let lucky = ctx.live_self().map_or(0, |me| lucky_on(&*ctx.state, me))
                + luck_of(&*ctx.state, ctx.controller);
            let water = jackioh_engine::resources::roll_ice_miner(&mut *ctx.rng, lucky);
            vec![gain_resources(GainResourcesArgs {
                count: GAINED,
                radiant: radiant.then_some(true),
                pool: Some(vec![water]),
                ..GainResourcesArgs::default()
            })]
        }),
    };
    Script {
        activations: vec![ice],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: miner(false, USES, true),
        radiant: miner(true, USES, true),
    }
}

/// R767000, R7203030: before issue #7203 it had no cooldown.
pub fn script_before_7203() -> CardScripts {
    CardScripts {
        base: miner(false, USES, false),
        radiant: miner(true, USES, false),
    }
}

/// R767000, R6510005: before issue #6510 it activated twice a turn.
pub fn script_before_6510() -> CardScripts {
    CardScripts {
        base: miner(false, USES_BEFORE_6510, false),
        radiant: miner(true, USES_BEFORE_6510, false),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::{ID, script_before_6510, script_before_7203};

    const WATER: &str = "stinkyscapeplusplus-t-water";
    const HEAVY_WATER: &str = "stinkyscapeplusplus-t-heavy-water";
    const USES: usize = 1;
    const NET_LUCK: i32 = 1;
    const SEEDS: usize = 12;
    const ODDS_SEEDS: usize = 100;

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

    fn net_luck(s: &Scenario) -> i32 {
        jackioh_engine::query::lucky_on(s.state(), s.card(ID))
    }

    /// One use's gain: one card more, a Water or a Heavy Water.
    fn mine_once(s: &mut Scenario, seed: &str) -> CardInstance {
        let held = crate::ids(&s.hand(P1));
        s.activate(ID, json!({}));
        let new: Vec<CardInstance> = s
            .hand(P1)
            .into_iter()
            .filter(|card| !held.contains(&card.id))
            .collect();
        let [card] = new.as_slice() else {
            panic!("{seed}: one card gained, got {:?}", crate::def_ids(&new));
        };
        assert!(
            card.def_id == WATER || card.def_id == HEAVY_WATER,
            "{seed}: {}",
            card.def_id
        );
        card.clone()
    }

    /// Heavy Waters over the one use of a board on `seed`, its Lucky 1 cancelled when `even`.
    fn heavy_waters(seed: &str, even: bool) -> usize {
        let mut s = board(seed, false);
        if even {
            s.card_mut(ID).granted_keywords.push(Keyword::Unlucky { n: 1 });
            assert_eq!(net_luck(&s), 0, "{seed}");
        } else {
            assert_eq!(net_luck(&s), NET_LUCK, "{seed}: it prints Lucky 1");
        }
        (0..USES)
            .filter(|_| mine_once(&mut s, seed).def_id == HEAVY_WATER)
            .count()
    }

    mod base {
        use super::*;

        #[test]
        fn r1751000_each_use_gains_a_water_or_a_heavy_water() {
            let mut s = board("spp-018-gain", false);
            for _ in 0..USES {
                let card = mine_once(&mut s, "spp-018-gain");
                assert!(!card.radiant);
            }
            assert_eq!(gained(&s).len(), USES);
            assert!(s.state().pending.is_none(), "a gain asks nothing");
        }

        #[test]
        fn r6510005_a_second_activate_in_the_turn_is_refused() {
            let mut s = board("spp-018-second", false);
            mine_once(&mut s, "spp-018-second");
            s.expect_refused_with(|s| s.activate(ID, json!({})), "already been used");
            assert_eq!(gained(&s).len(), USES);
        }

        #[test]
        fn r1751000_r6510005_the_kept_script_activates_twice_a_turn() {
            crate::under_kept(ID, script_before_6510(), || {
                let mut s = board("spp-018-kept", false);
                for _ in 0..2 {
                    mine_once(&mut s, "spp-018-kept");
                }
                s.expect_refused_with(|s| s.activate(ID, json!({})), "used 2 times this turn");
                assert_eq!(gained(&s).len(), 2);
            });
        }

        #[test]
        fn r5680002_it_gains_no_other_resource() {
            for n in 0..SEEDS {
                let seed = format!("spp-018-only-{n}");
                let mut s = board(&seed, false);
                for _ in 0..USES {
                    mine_once(&mut s, &seed);
                }
                let hand = gained(&s);
                assert!(
                    hand.iter()
                        .all(|card| card.def_id == WATER || card.def_id == HEAVY_WATER),
                    "{seed}: {:?}",
                    crate::def_ids(&hand)
                );
            }
        }

        #[test]
        fn r987_lucky_1_keeps_the_heavy_water_of_two_rolls() {
            let (mut lucky, mut even) = (0, 0);
            for n in 0..ODDS_SEEDS {
                let seed = format!("spp-018-luck-{n}");
                lucky += heavy_waters(&seed, false);
                even += heavy_waters(&seed, true);
            }
            assert!(even > 0, "no Heavy Water at net luck 0");
            assert!(
                lucky > even,
                "{lucky} Heavy Waters at net luck 1, {even} at net luck 0"
            );
        }

        #[test]
        fn r5680001_it_carries_the_miner_tag_and_the_miner_pool_holds_it() {
            crate::register_all();
            assert!(crate::card_def(ID).tags.contains(&Tag::Miner));
            let miners = crate::query::miner_ids();
            assert!(miners.contains(&ID.to_string()), "{miners:?}");
        }

        #[test]
        fn r7203030_it_cools_down_through_the_next_turn_then_mines_again() {
            let mut s = board("spp-018-r7203030", false);
            mine_once(&mut s, "spp-018-r7203030");
            crate::next_turn_of(&mut s, P1);
            s.expect_refused_with(|s| s.activate(ID, json!({})), "cooling down");
            crate::next_turn_of(&mut s, P1);
            mine_once(&mut s, "spp-018-r7203030");
            assert_eq!(gained(&s).len(), 2);
        }

        #[test]
        fn r7203030_the_script_kept_before_7203_mines_again_next_turn() {
            crate::under_kept(ID, script_before_7203(), || {
                let mut s = board("spp-018-r7203030-kept", false);
                mine_once(&mut s, "spp-018-r7203030-kept");
                crate::next_turn_of(&mut s, P1);
                mine_once(&mut s, "spp-018-r7203030-kept");
            });
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r1751000_each_use_gains_a_radiant_water_or_heavy_water() {
            for n in 0..SEEDS {
                let seed = format!("spp-018-radiant-{n}");
                let mut s = board(&seed, true);
                for _ in 0..USES {
                    let card = mine_once(&mut s, &seed);
                    assert!(card.radiant, "{seed}: {}", card.def_id);
                }
            }
        }

        #[test]
        fn r6510005_radiant_a_second_activate_in_the_turn_is_refused() {
            let mut s = board("spp-018-radiant-second", true);
            mine_once(&mut s, "spp-018-radiant-second");
            s.expect_refused_with(|s| s.activate(ID, json!({})), "already been used");
            assert_eq!(gained(&s).len(), USES);
        }

        #[test]
        fn r7203030_radiant_it_cools_down_through_the_next_turn() {
            let mut s = board("spp-018-r7203030-radiant", true);
            mine_once(&mut s, "spp-018-r7203030-radiant");
            crate::next_turn_of(&mut s, P1);
            s.expect_refused_with(|s| s.activate(ID, json!({})), "cooling down");
        }
    }
}
