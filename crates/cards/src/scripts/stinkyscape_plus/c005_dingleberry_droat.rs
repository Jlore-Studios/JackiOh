//! SPEC §8.12 S+ #5 Dingleberry Droat (R1420; R3558004).
//! E8's `fuseGenerated` with `untilCost` (R3558004): random Fruits of the shipped sets (R1420), never
//! this card (R387), are drawn until their printed costs reach 4 (at least two, at most
//! `FUSED_CARDS_CAP`) and fused into one card (R77) that goes to hand costing 2 (`costOverride`, as
//! NA Tech's, R1183001); a full hand burns it (§2.4). The Radiant face fuses Radiant faces (R469).
//! The Fruits come from the pool's simplest level, narrowed once (`simplest`, R5560000);
//! `script_before_5560` drew every Fruit (R767000). R5691001: until issue #5691 the costs reached 5,
//! which `script_before_5691` keeps (R767000).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-005";

const UNTIL_COST: i32 = 4;
/// Before issue #5691 (R5691001).
const UNTIL_COST_BEFORE_5691: i32 = 5;
const HAND_COST: i32 = 2;

fn droat(radiant: bool, simplest: bool, until_cost: i32) -> Script {
    Script {
        cry: Some(hook(move |_ctx| {
            vec![fuse_generated(json_as(json!({
                "query": { "tags": ["Fruit"] },
                "untilCost": until_cost,
                "costOverride": HAND_COST,
                "toHand": "self",
                "radiant": radiant,
                "simplest": simplest,
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: droat(false, true, UNTIL_COST),
        radiant: droat(true, true, UNTIL_COST),
    }
}

/// R767000: before issue #5691 the costs reached 5 (R5691001); `KEPT_SCRIPTS` keeps it.
pub fn script_before_5691() -> CardScripts {
    CardScripts {
        base: droat(false, true, UNTIL_COST_BEFORE_5691),
        radiant: droat(true, true, UNTIL_COST_BEFORE_5691),
    }
}

/// R767000: before issue #5560 the Fruits were any of the pool (R5560000); `KEPT_SCRIPTS` keeps it.
pub fn script_before_5560() -> CardScripts {
    CardScripts {
        base: droat(false, false, UNTIL_COST_BEFORE_5691),
        radiant: droat(true, false, UNTIL_COST_BEFORE_5691),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::subsystems::fuse::fused_ingredients;
    use jackioh_engine::testkit::*;

    use super::{HAND_COST, ID, UNTIL_COST, UNTIL_COST_BEFORE_5691};
    use crate::{filler, scenario};

    const P1: PlayerId = PlayerId::P1;

    fn played(seed: &str, radiant: bool) -> (Scenario, CardInstance) {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, "core-005"], "library": filler(4), "mana": 10 },
            "p2": { "hand": ["core-005"], "library": filler(4) },
        }));
        s.play(ID, json!({ "zone": 1 }));
        let fused = s
            .hand(P1)
            .into_iter()
            .find(|card| fused_ingredients(s.state(), &card.def_id).is_some())
            .expect("the fused card");
        (s, fused)
    }

    fn fruits(s: &Scenario, fused: &CardInstance) -> Vec<String> {
        let ingredients = fused_ingredients(s.state(), &fused.def_id).expect("a fusion");
        assert!(ingredients.len() >= FUSE_MIN_INGREDIENTS, "{ingredients:?}");
        for id in &ingredients {
            let def = def_of(Some(s.state()), id);
            assert!(def.tags.contains(&Tag::Fruit), "{id}");
            assert!(set_ships(def.set), "{id}");
            assert_ne!(id, ID);
        }
        ingredients
    }

    /// R5560000: the Fruits' simplest level, which the Droat draws from.
    fn simplest() -> Option<Complexity> {
        crate::register_all();
        simplest_level(&crate::query::pool(ID, &json_as(json!({ "tags": ["Fruit"] }))))
    }

    /// R5560000: six seeds' Fruits on the `radiant` face, each of the pool's simplest level, Simple.
    fn all_simplest(radiant: bool) {
        let level = simplest();
        assert_eq!(level, Some(Complexity::Simple));
        for n in 0..6 {
            let (s, fused) = played(&format!("r5560000-droat-{n}"), radiant);
            for id in fruits(&s, &fused) {
                assert_eq!(complexity_of(&id), level, "r5560000-droat-{n}: {id}");
            }
        }
    }

    /// R5560000: since issue #5560 every Fruit is of the pool's simplest level, the pool narrowed once.
    #[test]
    fn r5560000_its_picks_are_of_the_simplest_level() {
        all_simplest(false);
    }

    /// R5560000: the Radiant face's Fruits are of the simplest level too.
    #[test]
    fn r5560000_radiant_picks_are_of_the_simplest_level() {
        all_simplest(true);
    }

    /// R767000, R5560000: the script kept before issue #5560 draws every Fruit, past the simplest level, so
    /// the games played on it fold as they were.
    #[test]
    fn r5560000_the_script_kept_before_issue_5560_draws_past_the_simplest_level() {
        let level = simplest();
        crate::under_kept(ID, super::script_before_5560(), || {
            let picks: Vec<String> = (0..8)
                .flat_map(|n| {
                    let (s, fused) = played(&format!("r5560000-droat-kept-{n}"), false);
                    fruits(&s, &fused)
                })
                .collect();
            assert!(picks.iter().any(|id| complexity_of(id) > level), "{picks:?}");
        });
    }

    /// Whether `fused`'s Fruits stop as their printed costs first reach `until` (at least two, at most
    /// `FUSED_CARDS_CAP`).
    fn stops_at(s: &Scenario, fused: &CardInstance, until: i32) -> bool {
        let costs: Vec<i32> = fruits(s, fused)
            .iter()
            .map(|id| query_cost(def_of(Some(s.state()), id)))
            .collect();
        let sum: i32 = costs.iter().sum();
        let before_last = sum - costs.last().copied().unwrap_or(0);
        (sum >= until || costs.len() == FUSED_CARDS_CAP) && (costs.len() <= 2 || before_last < until)
    }

    /// R3558004, R5691001: since issue #5691 the Fruits are drawn until their printed costs reach 4.
    #[test]
    fn r3558004_r5691001_its_cry_fuses_fruits_until_they_cost_4_and_the_card_costs_2() {
        assert_eq!(UNTIL_COST, 4);
        for n in 0..6 {
            let (s, fused) = played(&format!("r3558004-droat-{n}"), false);
            assert!(stops_at(&s, &fused, UNTIL_COST), "{n}: printed costs reach 4: {:?}", fruits(&s, &fused));
            assert_eq!(fused.cost_override, Some(HAND_COST));
            assert_eq!(effective_cost(s.state(), &fused, Default::default()), HAND_COST);
            assert!(!fused.radiant);
        }
    }

    /// R767000, R5691001: the script kept before issue #5691 draws until the costs reach 5.
    #[test]
    fn r5691001_the_script_kept_before_issue_5691_fuses_until_they_cost_5() {
        crate::under_kept(ID, super::script_before_5691(), || {
            for n in 0..6 {
                let (s, fused) = played(&format!("r5691001-droat-kept-{n}"), false);
                assert!(stops_at(&s, &fused, UNTIL_COST_BEFORE_5691), "{n}: {:?}", fruits(&s, &fused));
            }
        });
    }

    #[test]
    fn r3558004_radiant_fuses_radiant_fruits() {
        let (s, fused) = played("r3558004-droat-radiant", true);
        let fused_def = def_of(Some(s.state()), &fused.def_id).clone();
        for id in fruits(&s, &fused) {
            assert!(fused_def.base.text.contains(&crate::card_def(&id).radiant.text), "{id}");
        }
        assert_eq!(effective_cost(s.state(), &fused, Default::default()), HAND_COST);
    }
}
