//! SPEC §8.16 VG #50 Conjure Drakes (R5865100, R5865750, R1143, R386, R4, R10343013, R767000).
//! Raise the hand size to the declared `size`, never lowering it (R5865750), then add `drakes` different
//! ones of VG #45 to #48 at random, each at the declared `setCost`, a full hand burning the rest (R4). Radiant adds
//! them Radiant. `script_before_10343` adds the four in order at their own prices.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-050";

/// VG #45 Twilight, #46 Midnight, #47 Sunrise and #48 Midday Drake, the four the list's braces name.
pub const DRAKES: [&str; 4] = ["vainglorious-045", "vainglorious-046", "vainglorious-047", "vainglorious-048"];

/// `every`: one of each at its own price, as before #10343.
fn conjure(radiant: bool, every: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            // R5865750: "increase to" never lowers a larger hand size.
            let size = param(&*ctx, "size").max(hand_cap_of(&*ctx.state, ctx.controller));
            let mut effects = vec![set_hand_cap(json_as(json!({ "cap": size })))];
            if !every {
                effects.push(add_random_from_catalog(json_as(json!({
                    "query": { "defId": DRAKES },
                    "count": param(&*ctx, "drakes"),
                    "radiant": radiant,
                    "costOverride": param(&*ctx, "setCost"),
                }))));
                return effects;
            }
            for drake in DRAKES {
                effects.push(add_to_hand(json_as(json!({ "defId": drake, "radiant": radiant }))));
            }
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts { base: conjure(false, false), radiant: conjure(true, false) }
}

/// R767000: before #10343, one of each Drake at its own price.
pub fn script_before_10343() -> CardScripts {
    CardScripts { base: conjure(false, true), radiant: conjure(true, true) }
}

#[cfg(test)]
mod tests {
    use super::{DRAKES, ID};
    use crate::testing::*;

    fn conjure(radiant: bool, held: usize) -> Scenario {
        conjure_at("drakes", radiant, held)
    }

    fn conjure_at(seed: &str, radiant: bool, held: usize) -> Scenario {
        let mut hand = vec![json!({ "def": ID, "radiant": radiant })];
        hand.extend(vec![json!(FILLER); held]);
        scenario(json!({
            "seed": seed,
            "p1": { "hand": hand, "mana": 10 },
            "p2": { "hand": [FILLER] },
        }))
    }

    fn drakes_in_hand(s: &Scenario) -> Vec<CardInstance> {
        s.hand(P1).into_iter().filter(|card| DRAKES.contains(&card.def_id.as_str())).collect()
    }

    const ADDED: usize = 2;
    const SEEDS: usize = 12;

    /// Two different Drakes costing (0), over the seeds each of the four.
    fn adds_two_drakes(radiant: bool) {
        let mut seen: IndexSet<String> = IndexSet::new();
        for n in 0..SEEDS {
            let mut s = conjure_at(&format!("drakes-{n}"), radiant, 1);
            s.play(ID, json!({}));
            assert_eq!(hand_cap_of(s.state(), P1), 12);
            let drakes = drakes_in_hand(&s);
            assert_eq!(drakes.len(), ADDED);
            assert_ne!(drakes[0].def_id, drakes[1].def_id, "seed {n}: never the same Drake twice");
            for drake in &drakes {
                assert_eq!(drake.radiant, radiant);
                assert_eq!(cost_now(s.state(), drake), 0, "seed {n}: {}", drake.def_id);
                seen.insert(drake.def_id.clone());
            }
        }
        assert_eq!(seen.len(), DRAKES.len(), "each Drake is one of the pool");
    }

    #[test]
    fn r767000_r10343013_the_kept_script_adds_one_of_each_at_its_own_price() {
        for radiant in [false, true] {
            crate::under_kept(ID, super::script_before_10343(), || {
                let mut s = conjure(radiant, 1);
                s.play(ID, json!({}));
                let drakes = drakes_in_hand(&s);
                assert_eq!(def_ids(&drakes), DRAKES, "radiant {radiant}: in order");
                assert!(drakes.iter().all(|card| card.radiant == radiant && card.cost_override.is_none()));
            });
        }
    }

    #[test]
    fn r5865750_a_larger_hand_size_is_kept() {
        let mut s = conjure(false, 1);
        s.state_mut().players[P1].hand_cap = Some(HAND_CAP_MAX);
        s.play(ID, json!({}));
        assert_eq!(hand_cap_of(s.state(), P1), HAND_CAP_MAX);
        assert_eq!(drakes_in_hand(&s).len(), ADDED);
    }

    mod base {
        use super::*;

        #[test]
        fn r10343013_sets_the_hand_size_to_12_and_adds_2_different_drakes_for_0() {
            adds_two_drakes(false);
        }

        #[test]
        fn the_twelve_card_hand_holds_both_drakes_past_ten() {
            // Ten held, two Drakes added: twelve, past the old size of 10.
            let mut s = conjure(false, 10);
            s.play(ID, json!({}));
            assert_eq!(s.hand(P1).len(), 12);
            assert_eq!(drakes_in_hand(&s).len(), ADDED);
        }

        #[test]
        fn a_hand_full_at_12_burns_the_drakes_past_it() {
            let mut s = conjure(false, 11);
            s.play(ID, json!({}));
            assert_eq!(s.hand(P1).len(), 12);
            assert_eq!(drakes_in_hand(&s).len(), 1);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r10343013_sets_the_hand_size_to_12_and_adds_2_different_radiant_drakes_for_0() {
            adds_two_drakes(true);
        }
    }
}
