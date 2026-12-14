//! FvH #57.2 Tackling (SPEC §8.14 row 57.2; §2.4, R4586005, R5238007, R3951001, R5255002, R7239000).
//! A `choosePick` over the top three of its caster's library in library order, to the caster alone, no rng
//! (R4586005); the cards looked at ride the prompt's data so the answer reads the same three. The pick
//! moves by `addToHand` of its instance (identity kept, no steal, no draw, R5255002), made Radiant first on
//! the Radiant face (R74); a full hand burns it (§2.4). The others go by `discardLibrary` with their ids
//! (R5238007), no discard from a hand (R3951001). The look is the declared `look`, never below 2 so "the
//! others" stay; "one" is the card's word.

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-057-2";

const TACKLE: &str = "tackle";
const LOOKED: &str = "looked";
const LOOK: i32 = 3;
const KEEP: i32 = 1;

fn looked_ids(ctx: &EffectContext<'_>) -> Vec<String> {
    ctx.data
        .get(LOOKED)
        .and_then(Value::as_array)
        .map(|ids| ids.iter().filter_map(|id| id.as_str().map(str::to_string)).collect())
        .unwrap_or_default()
}

fn picked_ids(ctx: &EffectContext<'_>) -> Vec<String> {
    ctx.targets
        .iter()
        .filter_map(|selection| match selection {
            Selection::Instance { instance_id } => Some(instance_id.clone()),
            _ => None,
        })
        .collect()
}

fn tackling(radiant: bool) -> Script {
    Script {
        cry: Some(hook(|ctx| {
            let look = param_or(&*ctx, "look", LOOK);
            let looked: Vec<String> = zone_cards(ctx.state, ctx.controller, OffFieldZone::Library)
                .into_iter()
                .take(usize::try_from(look).unwrap_or(0))
                .map(|card| card.id)
                .collect();
            let mut args = json!({
                "step": TACKLE,
                "from": [{ "zone": "library", "player": "self", "top": look }],
                "min": KEEP,
                "max": KEEP,
                "prompt": "Tackling: add one to your hand, the others to the graveyard",
            });
            args["data"][LOOKED] = json!(looked);
            vec![choose_pick(json_as(args))]
        })),
        resume: IndexMap::from([(
            TACKLE,
            hook(move |ctx| {
                let picked = picked_ids(ctx);
                // Always a list, even an empty one: absent, `discardLibrary` takes the whole deck.
                let others: Vec<String> = looked_ids(ctx)
                    .into_iter()
                    .filter(|id| !picked.contains(id))
                    .collect();
                vec![
                    add_to_hand(json_as(json!({ "instance": { "of": "chosen" }, "radiant": radiant }))),
                    discard_library(json_as(json!({ "instanceIds": others }))),
                ]
            }),
        )]),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: tackling(false),
        radiant: tackling(true),
    }
}

// FvH #57.2 Tackling — SPEC §8.14 row 57.2 (R4586005, R5238007, R3951001, R5255002).
#[cfg(test)]
mod tests {
    use super::{ID, TACKLE};
    use crate::testing::*;

    const TOP_A: &str = "stand-in (1) 1/1";
    const TOP_B: &str = "stand-in (2) 2/2";
    const TOP_C: &str = "stand-in (3) 3/3";
    const REST_D: &str = "stand-in (4) 4/4";
    const REST_E: &str = "stand-in (5) 5/5";
    const FILLER: &str = "stand-in (0) Spell";

    fn tackled(radiant: bool, library: Value) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "library": library },
            "p2": { "hand": [FILLER] },
        }));
        s.play(ID, json!({}));
        s
    }

    fn looked_at(s: &Scenario) -> Vec<String> {
        let pending = must(s.state().pending.clone(), "the look's pick");
        assert_eq!(pending.resume.step, TACKLE);
        let selections: Vec<Selection> = pending.options.iter().map(|option| option.selection.clone()).collect();
        pick::instance_ids(&selections)
    }

    fn defs_of(s: &Scenario, ids: &[String]) -> Vec<String> {
        ids.iter().map(|id| s.card(id.as_str()).def_id.clone()).collect()
    }

    fn discarded_from_the_deck(s: &Scenario) -> Vec<String> {
        def_ids(&s.pile(P1, "graveyard")).into_iter().filter(|def| def != ID).collect()
    }

    fn kept(s: &Scenario) -> Vec<CardInstance> {
        s.hand(P1).into_iter().filter(|card| card.def_id != FILLER).collect()
    }

    /// R4586005: the pick is the caster's, and the other seat's view shows a prompt open elsewhere, none
    /// of the cards looked at.
    fn offered_to_the_caster_alone(radiant: bool) {
        let s = tackled(radiant, json!([TOP_A, TOP_B, TOP_C, REST_D]));
        let looked = nonempty(looked_at(&s), "the cards looked at");
        assert_eq!(must(s.state().pending.as_ref(), "the pick").player_id, P1);
        assert!(
            matches!(s.view(P1).pending, Some(PendingView::ForYou(_))),
            "radiant {radiant}"
        );
        assert!(
            matches!(s.view(P2).pending, Some(PendingView::Elsewhere(_))),
            "radiant {radiant}"
        );
        let theirs = js(&s.view(P2).pending).to_string();
        for id in &looked {
            assert!(
                !theirs.contains(id.as_str()),
                "radiant {radiant}: {id} in {theirs}"
            );
        }
    }

    #[test]
    fn r4586005_the_pick_is_offered_to_the_caster_alone() {
        offered_to_the_caster_alone(false);
        offered_to_the_caster_alone(true);
    }

    mod base {
        use super::*;

        #[test]
        fn r7239000_a_buffed_tackling_looks_at_the_top_four() {
            let mut s = scenario(json!({
                "p1": { "hand": [{ "def": ID }, FILLER], "library": [TOP_A, TOP_B, TOP_C, REST_D, REST_E] },
                "p2": { "hand": [FILLER] },
            }));
            step_param(s.card_mut(ID), "look", 1);
            s.play(ID, json!({}));
            let looked = looked_at(&s);
            assert_eq!(defs_of(&s, &looked), [TOP_A, TOP_B, TOP_C, REST_D]);
            s.answer(pick::id(&looked[0]));
            assert_eq!(discarded_from_the_deck(&s), [TOP_B, TOP_C, REST_D]);
        }

        #[test]
        fn r4586005_the_top_three_are_offered_in_library_order() {
            let s = tackled(false, json!([TOP_A, TOP_B, TOP_C, REST_D, REST_E]));
            let looked = looked_at(&s);
            assert_eq!(defs_of(&s, &looked), [TOP_A, TOP_B, TOP_C]);
        }

        #[test]
        fn r5255002_the_pick_is_added_to_the_hand_and_the_others_go_to_the_graveyard() {
            let mut s = tackled(false, json!([TOP_A, TOP_B, TOP_C, REST_D, REST_E]));
            let looked = looked_at(&s);

            s.answer(pick::id(&looked[1]));

            let hand = kept(&s);
            assert_eq!(def_ids(&hand), [TOP_B]);
            assert!(!hand[0].radiant, "the base face leaves the pick as it was");
            assert_eq!(discarded_from_the_deck(&s), [TOP_A, TOP_C]);
            assert_eq!(def_ids(&s.pile(P1, "library")), [REST_D, REST_E]);
        }

        #[test]
        fn r5255002_r3951001_it_is_no_draw_and_no_discard() {
            let mut s = tackled(false, json!([TOP_A, TOP_B, TOP_C, REST_D]));
            let looked = looked_at(&s);

            s.answer(pick::id(&looked[0]));

            assert_eq!(s.count("drawn"), 0, "the pick is added, not drawn");
            assert_eq!(s.count("discarded"), 0, "nothing leaves a hand");
            assert_eq!(discarded_from_the_deck(&s), [TOP_B, TOP_C], "the other two reach the graveyard");
        }

        #[test]
        fn r4586005_a_deck_of_two_offers_both_and_discards_the_one_not_picked() {
            let mut s = tackled(false, json!([TOP_A, TOP_B]));
            let looked = looked_at(&s);
            assert_eq!(defs_of(&s, &looked), [TOP_A, TOP_B]);

            s.answer(pick::id(&looked[0]));

            assert_eq!(def_ids(&kept(&s)), [TOP_A]);
            assert_eq!(discarded_from_the_deck(&s), [TOP_B]);
            assert!(s.pile(P1, "library").is_empty());
        }

        #[test]
        fn r5238007_a_deck_of_one_keeps_it_and_discards_nothing() {
            let mut s = tackled(false, json!([TOP_A]));
            let looked = looked_at(&s);
            assert_eq!(defs_of(&s, &looked), [TOP_A]);

            s.answer(pick::id(&looked[0]));

            assert_eq!(def_ids(&kept(&s)), [TOP_A]);
            assert!(discarded_from_the_deck(&s).is_empty());
        }

        #[test]
        fn an_empty_deck_asks_nothing() {
            let s = tackled(false, json!([]));
            assert!(s.state().pending.is_none());
            assert!(kept(&s).is_empty());
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5255002_the_pick_is_made_radiant_and_the_others_go_to_the_graveyard() {
            let mut s = tackled(true, json!([TOP_A, TOP_B, TOP_C, REST_D]));
            let looked = looked_at(&s);

            s.answer(pick::id(&looked[2]));

            let hand = kept(&s);
            assert_eq!(def_ids(&hand), [TOP_C]);
            assert!(hand[0].radiant, "the pick is Radiant");
            assert_eq!(discarded_from_the_deck(&s), [TOP_A, TOP_B]);
            assert_eq!(def_ids(&s.pile(P1, "library")), [REST_D]);
        }
    }
}
