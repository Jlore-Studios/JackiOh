//! #37 Gravedigger (SPEC §8.2), §8 Conventions: the radiant cell restates the whole clause.
//! Base: `addRandomFromGraveyard` draws from `ctx.rng` and does nothing on an empty graveyard (§8.2).
//! Radiant opens a RESOLUTION prompt, not R81's play-time target: it offers the actual graveyard (R50),
//! none when empty. The answer re-enters via `resume.picked` (pick in `ctx.targets`); `bounce` moves it
//! to hand (R747, §6.3), then `setCostMod -1` is R65's "costs 1 less", kept in every zone (R78); a pick
//! a full hand burns gets none (§2.4, R4).

use jackioh_engine::effects::{add_random_from_graveyard, bounce, discover_from_graveyard, set_cost_mod};
use jackioh_engine::prelude::*;

pub const ID: &str = "core-037";

const PICKED: &str = "picked";

// The 1 of "costs 1 less" is the declared number `discount` (R386).

pub fn script() -> CardScripts {
    CardScripts {
        base: Script {
            start_of_turn: Some(hook(|_ctx| {
                vec![add_random_from_graveyard(json_as(json!({ "player": "self" })))]
            })),
            ..Script::default()
        },
        radiant: Script {
            start_of_turn: Some(hook(|_ctx| {
                vec![discover_from_graveyard(json_as(json!({
                    "step": PICKED,
                    "prompt": "Discover a card from your graveyard",
                })))]
            })),
            resume: IndexMap::from([(
                PICKED,
                hook(|ctx| {
                    vec![
                        bounce(json_as(json!({ "target": { "of": "chosen" } }))),
                        // R4: the cost mod is its price in hand, so a burned pick keeps its cost.
                        set_cost_mod(json_as(json!({
                            "target": { "of": "chosen" },
                            "amount": -param(&*ctx, "discount"),
                            "inHandOnly": true,
                        }))),
                    ]
                }),
            )]),
            ..Script::default()
        },
    }
}

// #37 Gravedigger (SPEC §8.2).
#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::*;

    use crate::scenario;
    use crate::def_ids;

    const GRAVEDIGGER: &str = "core-037";
    const STOCKPILE: &str = "core-005"; // Stockpile
    const HIT_JOB: &str = "core-016"; // Hit Job
    const THREE_SPELL: &str = "stand-in (3) Spell";
    const DRAWN: &str = "core-011";

    const SEED: &str = "gravedigger-37";
    const SEEDED_PICK: &str = THREE_SPELL;

    fn scn(opts: Value) -> Scenario {
        scenario(opts)
    }

    fn sorted(mut ids: Vec<String>) -> Vec<String> {
        ids.sort();
        ids
    }

    fn strings(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|id| id.to_string()).collect()
    }

    mod gravedigger {
        use super::*;

        #[test]
        fn base_adds_a_graveyard_card_to_your_hand_at_the_start_of_your_turn_before_the_draw() {
            let mut s = scn(json!({
                "seed": SEED,
                "p1": { "field": [GRAVEDIGGER], "graveyard": [STOCKPILE], "library": [DRAWN] },
                "p2": { "hand": [STOCKPILE], "library": [STOCKPILE] },
            }));

            s.start_turn();

            assert!(s.pile("p1", "graveyard").is_empty());
            assert_eq!(sorted(def_ids(&s.hand("p1"))), sorted(strings(&[STOCKPILE, DRAWN])));
            // §2.2/R62: start-of-turn hooks run before the draw, so the add is logged first.
            s.expect_events(json!(["addedToHand", "drawn"]));
        }

        #[test]
        fn base_picks_with_the_seeded_rng_so_a_fixed_seed_gives_a_fixed_card() {
            let build = || -> Scenario {
                let mut s = scn(json!({
                    "seed": SEED,
                    "p1": {
                        "field": [GRAVEDIGGER],
                        "graveyard": [STOCKPILE, HIT_JOB, THREE_SPELL],
                        "library": [DRAWN],
                    },
                    "p2": { "hand": [STOCKPILE], "library": [STOCKPILE] },
                }));
                s.start_turn();
                s
            };

            let first = build();
            let second = build();

            let moved = |s: &Scenario| -> Vec<String> {
                def_ids(&s.hand("p1")).into_iter().filter(|id| id != DRAWN).collect()
            };

            assert_eq!(moved(&first), strings(&[SEEDED_PICK]));
            assert_eq!(moved(&second), strings(&[SEEDED_PICK]));
            // It MOVED, not copied (R78, §6.3).
            assert_eq!(first.pile("p1", "graveyard").len(), 2);
            assert!(
                !first
                    .pile("p1", "graveyard")
                    .iter()
                    .any(|card| card.def_id == SEEDED_PICK)
            );
        }

        #[test]
        fn base_does_nothing_with_an_empty_graveyard_sec8_2_engine() {
            let mut s = scn(json!({
                "seed": SEED,
                "p1": { "field": [GRAVEDIGGER], "library": [DRAWN] },
                "p2": { "hand": [STOCKPILE], "library": [STOCKPILE] },
            }));

            s.start_turn();

            assert_eq!(def_ids(&s.hand("p1")), strings(&[DRAWN]));
            assert!(s.pile("p1", "graveyard").is_empty());
        }

        #[test]
        fn radiant_discovers_from_the_graveyard_the_pick_lands_in_hand_at_1_less_r50_r65_r78() {
            let mut s = scn(json!({
                "seed": SEED,
                "p1": {
                    "field": [{ "def": GRAVEDIGGER, "radiant": true }],
                    "graveyard": [STOCKPILE, HIT_JOB, THREE_SPELL],
                    "library": [DRAWN],
                },
                "p2": { "hand": [STOCKPILE], "library": [STOCKPILE] },
            }));

            s.start_turn();

            let pending = s
                .state()
                .pending
                .clone()
                .expect("the radiant face should have opened a Discover");
            assert_eq!(pending.kind, PromptKind::Discover);
            assert_eq!(pending.player_id, PlayerId::P1);
            let offered: Vec<Selection> = pending.options.iter().map(|option| option.selection.clone()).collect();
            assert_eq!(offered.len(), 3);
            for selection in &offered {
                assert!(matches!(selection, Selection::Instance { .. }));
            }

            s.answer(json!(THREE_SPELL));

            let picked = s.card(THREE_SPELL).clone();
            s.expect_in_zone(&picked, "hand");
            assert_eq!(picked.cost_mod, -1);
            assert_eq!(effective_cost(s.state(), s.card(&picked.id), Default::default()), 2);
            let left = def_ids(&s.pile("p1", "graveyard"));
            assert_eq!(sorted(left), sorted(strings(&[HIT_JOB, STOCKPILE])));
        }

        /// R62's order ("start-of-turn triggers → draw") across the prompt: the owed draw waits in
        /// `state.work` (R113, R117, R122).
        #[test]
        fn r62_radiant_resumes_across_the_prompt_the_draw_comes_after_the_start_of_turn_trigger() {
            let mut s = scn(json!({
                "seed": SEED,
                "p1": {
                    "field": [{ "def": GRAVEDIGGER, "radiant": true }],
                    "graveyard": [STOCKPILE, HIT_JOB, THREE_SPELL],
                    "library": [DRAWN],
                },
                "p2": { "hand": [STOCKPILE], "library": [STOCKPILE] },
            }));

            s.start_turn().answer(json!(THREE_SPELL));

            assert!(s.state().pending.is_none());
            assert!(s.state().work.is_empty());
            assert_eq!(sorted(def_ids(&s.hand("p1"))), sorted(strings(&[DRAWN, THREE_SPELL])));
            assert_eq!(s.state().phase, Phase::Main);
            s.expect_events(json!(["promptOpened", "promptAnswered", "addedToHand", "drawn", "addedToHand"]));
        }

        #[test]
        fn radiant_does_nothing_with_an_empty_graveyard_no_prompt_at_all_sec6_3() {
            let mut s = scn(json!({
                "seed": SEED,
                "p1": { "field": [{ "def": GRAVEDIGGER, "radiant": true }], "library": [DRAWN] },
                "p2": { "hand": [STOCKPILE], "library": [STOCKPILE] },
            }));

            s.start_turn();

            assert!(s.state().pending.is_none());
            assert_eq!(def_ids(&s.hand("p1")), strings(&[DRAWN]));
        }

        #[test]
        fn r386_an_upgrade_makes_the_pick_cost_2_less_and_a_degrade_finds_the_discount_at_its_floor() {
            let mut s = scn(json!({
                "seed": SEED,
                "p1": {
                    "field": [{ "def": GRAVEDIGGER, "radiant": true }],
                    "graveyard": [STOCKPILE, HIT_JOB, THREE_SPELL],
                    "library": [DRAWN],
                },
                "p2": { "hand": [STOCKPILE], "library": [STOCKPILE] },
            }));
            assert!(!crate::can_degrade_number(&s, GRAVEDIGGER, "discount"));
            assert_eq!(crate::upgrade_number(&mut s, GRAVEDIGGER, "discount"), 2);

            s.start_turn();
            s.answer(json!(THREE_SPELL));

            let picked = s.card(THREE_SPELL).clone();
            assert_eq!(picked.cost_mod, -2);
            assert_eq!(effective_cost(s.state(), s.card(&picked.id), Default::default()), 1);
        }
    }
}
