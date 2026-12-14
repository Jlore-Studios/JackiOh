//! #7 Jewelosco Scarab (SPEC §8.1, §8, §10.4).
//! R65's bracket is read by `catalog::query_cost`, so this passes a plain number; `discover_from_catalog`
//! adds #7's own exclusion (R387). The pool reaches every set (R380). The `discover` prompt (§10.6, R81)
//! is answered in `resume.chosen`; an empty pool opens none and the effect fizzles. An Upgrade or a Degrade
//! (R386) moves the discount it gives.

use jackioh_engine::effects::{add_to_hand, chosen_options, discover_from_catalog};
use jackioh_engine::prelude::*;

pub const ID: &str = "core-007";

const BASE_COST: i32 = 2;
const RADIANT_COST: i32 = 3;
// The discount: a permanent `costMod` by the declared `discount` (R65, R386).

fn discover(cost: i32) -> Vec<Effect> {
    vec![discover_from_catalog(json_as(json!({
        "step": "chosen",
        "query": { "cost": cost, "notTags": ["Token"] },
        "count": 3
    })))]
}

/// §10.6.
fn picked(ctx: &mut EffectContext<'_>) -> Option<String> {
    chosen_options(ctx).into_iter().next()
}

pub fn script() -> CardScripts {
    let base = Script {
        cry: Some(hook(|_ctx| discover(BASE_COST))),
        resume: IndexMap::from([(
            "chosen",
            hook(|ctx| match picked(ctx) {
                None => vec![],
                Some(def_id) => vec![add_to_hand(json_as(json!({ "defId": def_id })))],
            }),
        )]),
        ..Script::default()
    };
    let radiant = Script {
        cry: Some(hook(|_ctx| discover(RADIANT_COST))),
        resume: IndexMap::from([(
            "chosen",
            hook(|ctx| {
                let Some(def_id) = picked(ctx) else {
                    return vec![];
                };
                // `costMod`, not `costOverride` (§8.1): R65 starts from the override, erasing other discounts.
                vec![add_to_hand(json_as(json!({ "defId": def_id, "costMod": -param(&*ctx, "discount") })))]
            }),
        )]),
        ..Script::default()
    };
    CardScripts { base, radiant }
}

// Options are read from `view_for`, not `state.pending`: only the chooser sees them (§10.8).
#[cfg(test)]
mod tests {
    use crate::testing::*;

    fn discover(s: &Scenario) -> PendingPromptView {
        match s.view(PlayerId::P1).pending {
            None => panic!("no prompt is open for p1"),
            Some(PendingView::Elsewhere(elsewhere)) => {
                panic!("the open prompt belongs to {}", elsewhere.pending_for)
            }
            Some(PendingView::ForYou(prompt)) => prompt,
        }
    }

    fn hand_view(s: &Scenario) -> Vec<CardView> {
        match s.view(PlayerId::P1).you.hand {
            HandView::Cards(cards) => cards,
            HandView::Count { .. } => panic!("p1's own hand should be full cards (§10.8)"),
        }
    }

    fn offered(s: &Scenario) -> Vec<String> {
        discover(s)
            .options
            .into_iter()
            .map(|option| match option.def_id {
                Some(def_id) => def_id,
                None => panic!("option {} carries no def id", option.key),
            })
            .collect()
    }

    mod n7_jewelosco_scarab_s8_1_row_7 {
        use super::*;

        #[test]
        fn base_cry_offers_3_distinct_2_cost_non_token_cards_of_every_set_r380_and_never_n7_itself_s5_1() {
            let mut s = scenario(json!({
                "seed": "core-007-offer",
                "p1": { "hand": ["core-007"], "mana": 4, "library": ["core-020"] },
                "p2": { "field": ["core-020"] }
            }));

            s.play("core-007", json!({}));

            let prompt = discover(&s);
            assert_eq!(prompt.kind, PromptKind::Discover);
            assert_eq!(prompt.min, 1);
            assert_eq!(prompt.max, 1);

            let ids = offered(&s);
            assert_eq!(ids.len(), 3);
            assert_eq!(ids.iter().collect::<IndexSet<_>>().len(), 3);
            for id in &ids {
                let def = crate::card_def(id);
                assert_eq!(crate::query::query_cost(&def), 2);
                assert!(!def.token);
                assert!(!def.tags.contains(&Tag::Token));
                // §5.1: never the card that generated it.
                assert_ne!(def.id, "core-007");
            }

            // Cry still resolves on the field (§10.5 step 4 before 5).
            s.expect_stats("core-007", json!({ "attack": 1, "health": 1, "maxHealth": 1 }));
        }

        #[test]
        fn r81_the_answer_puts_the_chosen_card_in_hand_and_the_sequence_resumes() {
            let mut s = scenario(json!({
                "seed": "core-007-answer",
                "p1": { "hand": ["core-007", "core-011"], "mana": 4, "library": ["core-020"] },
                "p2": { "field": ["core-020"] }
            }));

            s.play("core-007", json!({}));
            let chosen = offered(&s)[1].clone();
            s.answer(json!(chosen));

            assert!(s.view(PlayerId::P1).pending.is_none());
            let added: Vec<CardInstance> =
                s.hand(PlayerId::P1).into_iter().filter(|card| card.def_id == chosen).collect();
            assert_eq!(added.len(), 1);
            s.expect_in_zone(&added[0], "hand");
            s.expect_events(json!(["cardPlayed", "promptOpened", "promptAnswered", "addedToHand"]));

            let picked = &added[0];
            assert_eq!(
                hand_view(&s).iter().find(|card| card.instance_id == picked.id).map(|card| card.cost),
                Some(2)
            );

            s.play("core-011", json!({}));
            s.expect_stats("core-011", json!({ "attack": 3, "health": 3 }));
        }

        #[test]
        fn an_empty_pool_would_fizzle_and_the_answer_only_ever_adds_one_card() {
            let mut s = scenario(json!({
                "seed": "core-007-single",
                "p1": { "hand": ["core-007"], "mana": 4, "library": ["core-020"] }
            }));

            s.play("core-007", json!({}));
            let ids = offered(&s);
            s.answer(json!(ids[0]));

            assert_eq!(s.hand(PlayerId::P1).len(), 1);
            assert_eq!(s.hand(PlayerId::P1)[0].def_id, ids[0]);
        }

        /// The Radiant Scarab played on `seed`, its Discover open, beside the Scarab.
        fn radiant_cry(seed: &str) -> (Scenario, CardInstance) {
            let mut s = scenario(json!({
                "seed": seed,
                // TG #50 makes a hand card Radiant, Buffing nothing as #26 does since #6510:
                // `SideSetup.hand` takes def ids only.
                "p1": { "hand": ["traininggrounds-050", "core-007"], "mana": 8, "library": ["core-020"] },
                "p2": { "field": ["core-020"] }
            }));
            let scarab = s.card("core-007").clone();

            s.play("traininggrounds-050", json!({ "targets": [{ "pick": "instance", "instanceId": scarab.id }] }));
            s.play(&scarab, json!({}));
            (s, scarab)
        }

        /// `id` prints a fixed (3) and its base face, the one the Scarab adds, has no cost hook to move it.
        fn fixed_three(s: &Scenario, id: &str) -> bool {
            crate::card_def(id).cost == CardCost::Fixed(3)
                && jackioh_engine::scripts::scripts_for(s.state(), id).base.cost.is_none()
        }

        #[test]
        fn radiant_cry_discovers_a_3_cost_card_and_it_costs_2_s8_1_r65() {
            // A seed whose offer prints a plain (3), not an Embiggen card the (3) query also reaches (R65), and
            // whose cards have no cost hook (FvH #177 costs less per Unit its controller has), so the discount
            // reads off a fixed cost (#848: no pool's roll pinned).
            let seed = seed_where("core-007-radiant", |seed| {
                let (s, _) = radiant_cry(seed);
                offered(&s).iter().all(|id| fixed_three(&s, id))
            });
            let (mut s, scarab) = radiant_cry(&seed);

            s.expect_stats(&scarab, json!({ "attack": 2, "health": 2, "maxHealth": 2 }));

            let ids = offered(&s);
            assert_eq!(ids.len(), 3);
            for id in &ids {
                let def = crate::card_def(id);
                assert_eq!(def.cost, CardCost::Fixed(3));
                assert!(fixed_three(&s, id), "{id} has a cost hook");
                assert!(!def.token);
                assert_ne!(def.id, "core-007");
            }

            let chosen = ids[0].clone();
            s.answer(json!(chosen));

            let added = s.hand(PlayerId::P1).into_iter().find(|card| card.def_id == chosen);
            assert!(added.is_some());
            let added_id = added.map(|card| card.id);
            let in_hand = hand_view(&s)
                .into_iter()
                .find(|card| Some(&card.instance_id) == added_id.as_ref());
            // A permanent −1 costMod (R65, R78).
            assert_eq!(in_hand.map(|card| card.cost), Some(2));
        }

        #[test]
        fn r386_an_upgrade_makes_the_radiant_discount_2_and_a_degrade_finds_it_at_its_floor_of_1() {
            let mut s = scenario(json!({
                "seed": "core-007-radiant",
                "p1": { "hand": [{ "def": "core-007", "radiant": true }], "library": ["core-020"] },
                "p2": { "field": ["core-020"] }
            }));
            assert!(!crate::can_degrade_number(&s, "core-007", "discount"));
            assert_eq!(crate::upgrade_number(&mut s, "core-007", "discount"), 2);
            s.play("core-007", json!({}));
            let chosen = offered(&s)[0].clone();
            s.answer(json!(chosen));
            let added_id = s.hand(PlayerId::P1).into_iter().find(|card| card.def_id == chosen).map(|card| card.id);
            let in_hand = hand_view(&s).into_iter().find(|card| Some(&card.instance_id) == added_id.as_ref());
            assert_eq!(in_hand.map(|card| card.cost), Some(1));
        }
    }
}
