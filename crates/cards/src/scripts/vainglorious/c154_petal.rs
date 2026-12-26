//! SPEC §8.16 VG #154 Petal (R7767010, R4, R8906000).
//! The Cry adds the Munion Seeds (`add_to_hand_growing_sooner`): each one burned from a full hand (R4) makes
//! the Seeds in the hand grow once more, now. The Radiant face's Seeds are Radiant.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-154";

const MUNION_SEED: &str = "vainglorious-150";

/// "Add 4 Munion Seeds to your hand."
const SEEDS: i32 = 4;

fn petal(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            vec![add_to_hand_growing_sooner(AddToHandGrowingSoonerArgs {
                add: json_as(json!({ "defId": MUNION_SEED, "radiant": radiant })),
                count: param_or(&*ctx, "seeds", SEEDS),
            })]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: petal(false),
        radiant: petal(true),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::config::HAND_CAP;

    use super::{ID, MUNION_SEED};
    use crate::testing::*;

    fn played(radiant: bool, others: usize) -> Scenario {
        let mut hand = vec![card_spec(ID, radiant)];
        hand.extend((0..others).map(|_| json!(FILLER)));
        let mut s = scenario(json!({
            "p1": { "hand": hand, "library": filler(6), "mana": 10 },
            "p2": idle(),
        }));
        s.play(ID, json!({ "zone": 1 }));
        s
    }

    fn seeds(s: &Scenario) -> Vec<CardInstance> {
        s.hand(P1).into_iter().filter(|card| card.def_id == MUNION_SEED).collect()
    }

    #[test]
    fn r7767010_four_seeds_join_a_roomy_hand_ungrown() {
        for radiant in [false, true] {
            let mut s = played(radiant, 1);
            let added = seeds(&s);
            assert_eq!(added.len(), 4, "radiant {radiant}");
            let side = if radiant { 2 } else { 1 };
            for seed in nonempty(added, "the Seeds") {
                assert_eq!(seed.radiant, radiant);
                s.expect_stats(seed.id.as_str(), json!({ "attack": side, "health": side }));
            }
        }
    }

    // Eight held: two Seeds fit and two burn, so the two kept grow twice, now.
    /// Two Seeds fit and two burn: the two kept (1/1, or 2/2 Radiant) grow +2/+2, or +4/+4, twice, now.
    fn each_seed_burned_grows_the_seeds_kept_once_more(radiant: bool, grown: i32) {
        let mut s = played(radiant, usize::try_from(HAND_CAP - 2).expect("a cap"));
        let kept = seeds(&s);
        assert_eq!(kept.len(), 2);
        for seed in nonempty(kept, "the Seeds kept") {
            assert_eq!(seed.radiant, radiant);
            s.expect_stats(seed.id.as_str(), json!({ "attack": grown, "health": grown }));
        }
    }

    #[test]
    fn r7767010_each_seed_burned_grows_the_seeds_kept_once_more() {
        each_seed_burned_grows_the_seeds_kept_once_more(false, 5);
    }

    #[test]
    fn r7767010_radiant_each_seed_burned_grows_its_radiant_seeds_kept_once_more() {
        each_seed_burned_grows_the_seeds_kept_once_more(true, 10);
    }

    /// One Seed fits and three burn.
    #[test]
    fn r8906000_a_seed_burned_grows_a_buffed_seed_by_its_own_number() {
        let mut hand = vec![json!(ID), json!(MUNION_SEED)];
        hand.extend((0..HAND_CAP - 2).map(|_| json!(FILLER)));
        let mut s = scenario(json!({
            "p1": { "hand": hand, "library": filler(6), "mana": 10 },
            "p2": idle(),
        }));
        let buffed = must(seeds(&s).pop(), "the Seed held").id;
        assert_eq!(crate::upgrade_number(&mut s, &buffed, "growth"), 3);
        s.play(ID, json!({ "zone": 1 }));
        let kept = seeds(&s);
        assert_eq!(kept.len(), 2);
        for seed in nonempty(kept, "the Seeds kept") {
            let grown = if seed.id == buffed { 1 + 3 * 3 } else { 1 + 3 * 2 };
            s.expect_stats(seed.id.as_str(), json!({ "attack": grown, "health": grown }));
        }
    }
}
