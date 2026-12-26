//! SPEC §8.12 S+ #5 Dingleberry Droat (R1420; R3558004, R5560000, R5691001, R767000, R6510003, R1).
//! E8's `fuseGenerated` with `untilCost` (R3558004): random Fruits of the shipped sets (R1420), never
//! this card (R387), are drawn until their printed costs reach 5 (at least two, at most
//! `FUSED_CARDS_CAP`) and fused into one card (R77) that goes to hand costing 2 (`costOverride`, as
//! NA Tech's, R1183001); a full hand burns it (§2.4). The Radiant face fuses Radiant faces (R469).
//! The Fruits come from the pool's simplest level, narrowed once (`simplest`, R5560000);
//! `script_before_5560` drew every Fruit (R767000); `script_before_5691` reaches 5 (R5691001). From #6510
//! to #9131 an Overload of `mana` (§6.3) ended the Cry (R6510003, `script_before_9131`).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-005";

const UNTIL_COST: i32 = 5;
/// From #5691 to #6510 (R5691001, R6510003).
const UNTIL_COST_BEFORE_6510: i32 = 4;
const HAND_COST: i32 = 2;

/// Both faces; `overload`: R6510003.
fn droat(simplest: bool, until_cost: i32, overload: bool) -> CardScripts {
    let face = move |radiant: bool| Script {
        cry: Some(hook(move |ctx| {
            let mut effects = vec![fuse_generated(json_as(json!({
                "query": { "tags": ["Fruit"] },
                "untilCost": until_cost,
                "costOverride": param_or(&*ctx, "setCost", HAND_COST),
                "toHand": "self",
                "radiant": radiant,
                "simplest": simplest,
            })))];
            let rider = overload.then(|| next_turn_mana(json_as(json!({ "amount": -param(&*ctx, "mana") }))));
            effects.extend(rider);
            effects
        })),
        ..Script::default()
    };
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

pub fn script() -> CardScripts {
    droat(true, UNTIL_COST, false)
}

/// R767000: from #6510 to #9131, with its Overload (R6510003).
pub fn script_before_9131() -> CardScripts {
    droat(true, UNTIL_COST, true)
}

/// R767000: from #5691 to #6510 (R6510003).
pub fn script_before_6510() -> CardScripts {
    droat(true, UNTIL_COST_BEFORE_6510, false)
}

/// R767000: before #5691 (R5691001).
pub fn script_before_5691() -> CardScripts {
    droat(true, UNTIL_COST, false)
}

/// R767000: before issue #5560 the Fruits were any of the pool (R5560000); `KEPT_SCRIPTS` keeps it.
pub fn script_before_5560() -> CardScripts {
    droat(false, UNTIL_COST, false)
}

#[cfg(test)]
mod tests {
    use crate::testing::*;
    use jackioh_engine::subsystems::fuse::fused_ingredients;

    use super::{HAND_COST, ID, UNTIL_COST, UNTIL_COST_BEFORE_6510};

    fn played(seed: &str, radiant: bool) -> (Scenario, CardInstance) {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [card_spec(ID, radiant), "core-005"], "library": filler(4), "mana": 10 },
            "p2": idle(),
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

    /// Whether `fused`'s Fruits stop as their costs first reach `until`.
    fn stops_at(s: &Scenario, fused: &CardInstance, until: i32) -> bool {
        let costs: Vec<i32> = fruits(s, fused)
            .iter()
            .map(|id| query_cost(def_of(Some(s.state()), id)))
            .collect();
        let sum: i32 = costs.iter().sum();
        let before_last = sum - costs.last().copied().unwrap_or(0);
        (sum >= until || costs.len() == FUSED_CARDS_CAP) && (costs.len() <= 2 || before_last < until)
    }

    #[test]
    fn r3558004_r6510003_its_cry_fuses_fruits_until_they_cost_5_and_the_card_costs_2() {
        assert_eq!(UNTIL_COST, 5);
        for n in 0..6 {
            let (s, fused) = played(&format!("r3558004-droat-{n}"), false);
            assert!(
                stops_at(&s, &fused, UNTIL_COST),
                "{n}: printed costs reach 5: {:?}",
                fruits(&s, &fused)
            );
            assert_eq!(fused.cost_override, Some(HAND_COST));
            assert_eq!(effective_cost(s.state(), &fused, Default::default()), HAND_COST);
            assert!(!fused.radiant);
        }
    }

    /// R6510003: the Cry's Overload (3) on either face.
    #[test]
    fn r6510003_r767000_its_cry_overloaded_3_before_issue_9131_and_overloads_nothing_now() {
        for radiant in [false, true] {
            let (s, _) = played(&format!("r6510003-droat-{radiant}"), radiant);
            assert_eq!(s.state().players.p1.mana.next_turn_mod, 0, "radiant {radiant}");
            crate::under_kept_as(
                ID,
                super::script_before_9131(),
                |def| {
                    def.params = Some(vec![json_as(json!({
                        "key": "mana", "base": 3, "radiant": 3, "better": "down", "step": 1, "min": 1,
                    }))]);
                },
                || {
                    let (s, _) = played(&format!("r6510003-droat-{radiant}"), radiant);
                    assert_eq!(s.state().players.p1.mana.next_turn_mod, -3, "radiant {radiant}");
                },
            );
        }
    }

    #[test]
    fn r6510003_the_script_kept_before_issue_6510_fuses_until_they_cost_4_with_no_overload() {
        crate::under_kept(ID, super::script_before_6510(), || {
            for n in 0..6 {
                let (s, fused) = played(&format!("r6510003-droat-kept-{n}"), false);
                assert!(
                    stops_at(&s, &fused, UNTIL_COST_BEFORE_6510),
                    "{n}: {:?}",
                    fruits(&s, &fused)
                );
            }
            let (s, _) = played("r6510003-droat-kept-mana", false);
            assert_eq!(s.state().players.p1.mana.next_turn_mod, 0, "no Overload");
        });
    }

    #[test]
    fn r5691001_the_script_kept_before_issue_5691_fuses_until_they_cost_5() {
        crate::under_kept(ID, super::script_before_5691(), || {
            for n in 0..6 {
                let (s, fused) = played(&format!("r5691001-droat-kept-{n}"), false);
                assert!(stops_at(&s, &fused, UNTIL_COST), "{n}: {:?}", fruits(&s, &fused));
            }
        });
    }

    #[test]
    fn r3558004_radiant_fuses_radiant_fruits() {
        let (s, fused) = played("r3558004-droat-radiant", true);
        let fused_def = def_of(Some(s.state()), &fused.def_id).clone();
        for id in fruits(&s, &fused) {
            assert!(
                fused_def.base.text.contains(&crate::card_def(&id).radiant.text),
                "{id}"
            );
        }
        assert_eq!(effective_cost(s.state(), &fused, Default::default()), HAND_COST);
    }
}
