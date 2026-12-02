//! SPEC §8.15 S++ #18 Ice Miner mk5 (R5680002, R987): Activate 2, gain a Water or a Heavy Water.

use jackioh_engine::effects::{GainResourcesArgs, gain_resources};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-018";

const USES: i32 = 2;

const GAINED: i32 = 1;

fn miner(radiant: bool) -> Script {
    let label = if radiant {
        "Gain a Radiant Water or a Radiant Heavy Water"
    } else {
        "Gain a Water or a Heavy Water"
    };
    let ice = ActivationDecl {
        id: "ice".to_string(),
        label: label.to_string(),
        uses: ActivationUses::Count(USES),
        cost: None,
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
    const USES: usize = 2;
    const NET_LUCK: i32 = 1;
    const SEEDS: usize = 12;
    const ODDS_SEEDS: usize = 100;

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

    /// Heavy Waters over both uses of a board on `seed`, its Lucky 1 cancelled when `even`.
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
        fn b15_each_use_gains_a_water_or_a_heavy_water() {
            let mut s = board("spp-018-gain", false);
            for _ in 0..USES {
                let card = mine_once(&mut s, "spp-018-gain");
                assert!(!card.radiant);
            }
            assert_eq!(gained(&s).len(), USES);
            assert!(s.state().pending.is_none(), "a gain asks nothing");
        }

        #[test]
        fn b15_a_third_activate_in_the_turn_is_refused() {
            let mut s = board("spp-018-third", false);
            for _ in 0..USES {
                mine_once(&mut s, "spp-018-third");
            }
            s.expect_refused_with(|s| s.activate(ID, json!({})), "used 2 times this turn");
            assert_eq!(gained(&s).len(), USES);
        }

        #[test]
        fn b15_it_gains_no_other_resource() {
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
        fn b15_lucky_1_keeps_the_heavy_water_of_two_rolls() {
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
        fn b15_each_use_gains_a_radiant_water_or_heavy_water() {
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
        fn b15_radiant_a_third_activate_in_the_turn_is_refused() {
            let mut s = board("spp-018-radiant-third", true);
            for _ in 0..USES {
                mine_once(&mut s, "spp-018-radiant-third");
            }
            s.expect_refused_with(|s| s.activate(ID, json!({})), "used 2 times this turn");
            assert_eq!(gained(&s).len(), USES);
        }
    }
}
