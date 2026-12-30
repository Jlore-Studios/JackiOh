//! SPEC §8.14 FvH #113 Ball Knower (R5235000, R5239008, R5261004, §10.6, R1183005).
//! Cry (R1): `discover_from_catalog` of the non-token Units with `past_options` 1: one of the three options
//! is a past Unit version (R3538002), the offer keyed by place so the other seat is not told which. The
//! resume reads the pick with `discovered_card` and `add_to_hand`s it, Radiant on the Radiant face (R3538004);
//! a past pick also `buff`s this. With no past Unit in the catalog the options are current ones.

use jackioh_engine::effects::buff;
use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-113";

const PICKED: &str = "ball-knower-pick";

const PAST_OPTIONS: i32 = 1;

fn knower(radiant: bool) -> Script {
    let mut resume: IndexMap<&'static str, Hook> = IndexMap::new();
    resume.insert(
        PICKED,
        hook(move |ctx| {
            let Some(picked) = discovered_card(ctx) else {
                return vec![];
            };
            // R5261004: the pick is added either way; a past one also grows this.
            let from_the_past = split_past_id(&picked).is_some();
            let mut effects = vec![add_to_hand(json_as(json!({ "defId": picked, "radiant": radiant })))];
            if from_the_past {
                let gain = param(&*ctx, "buff");
                let grown = json!({ "target": { "of": "self" }, "attack": gain, "health": gain });
                effects.push(buff(json_as(grown)));
            }
            effects
        }),
    );
    Script {
        cry: Some(hook(move |_ctx| {
            vec![discover_from_catalog(json_as(json!({
                "step": PICKED,
                "query": { "type": "Unit" },
                "prompt": if radiant {
                    "Discover a Radiant Unit, one of them from the past"
                } else {
                    "Discover a Unit, one of them from the past"
                },
                "pastOptions": PAST_OPTIONS,
                "radiant": radiant,
            })))]
        })),
        resume,
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: knower(false),
        radiant: knower(true),
    }
}

// FvH #113 Ball Knower — SPEC §8.14 row 113 (R5261004, R5239008).
#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const KEEPER: &str = "stand-in (0) 1/1"; // a play always open, so no turn ends by itself

    fn played(radiant: bool, seed: &str) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [card_spec(ID, radiant), KEEPER], "library": filler(4) },
            "p2": { "hand": [KEEPER], "library": filler(4) },
        }));
        s.play(ID, json!({ "zone": 1 }));
        s
    }

    fn offer_cards(s: &Scenario) -> Vec<String> {
        let pending = must(s.state().pending.clone(), "an open Discover");
        assert_eq!(pending.kind, PromptKind::Discover);
        assert_eq!(pending.player_id, P1);
        let behind = must(pending.resume.data.get(DISCOVER_OFFERS_KEY).cloned(), "the offer's cards");
        must(behind.as_array().cloned(), "a list")
            .iter()
            .filter_map(|id| id.as_str().map(str::to_string))
            .collect()
    }

    fn place_of(s: &Scenario, past: bool) -> (String, String) {
        let cards = offer_cards(s);
        let at = must(
            cards.iter().position(|id| split_past_id(id).is_some() == past),
            if past { "a past option" } else { "a current option" },
        );
        (format!("{OFFER_OPTION_PREFIX}{at}"), cards[at].clone())
    }

    /// Played on a seed whose first `past` (or current) option acts nothing in a hand: an old Tatches the
    /// Totem (M #87) summons itself out of it after a tribal play like this one, and an old Toxopid (S+ #121) adds
    /// a Crawler as it enters.
    fn played_for_a_pick(radiant: bool, prefix: &str, past: bool) -> Scenario {
        let seed = seed_where(prefix, |seed| {
            let s = played(radiant, seed);
            let def = def_of(Some(s.state()), &place_of(&s, past).1);
            let face = if radiant { &def.radiant } else { &def.base };
            !["in your hand", "enters your hand"].iter().any(|acts| face.text.contains(acts))
        });
        played(radiant, &seed)
    }

    fn added(s: &Scenario) -> Vec<CardInstance> {
        s.hand(P1).into_iter().filter(|card| card.def_id != KEEPER).collect()
    }

    /// R5239008: three Units, exactly one a past version, every option keyed by its place.
    fn offers_three_units_one_from_the_past(radiant: bool) {
        let s = played(radiant, &format!("ball-knower-offer-{radiant}"));
        let cards = offer_cards(&s);
        assert_eq!(cards.len(), DISCOVER_OPTIONS as usize);
        assert_eq!(
            cards.iter().filter(|id| split_past_id(id).is_some()).count(),
            PAST_OPTIONS as usize
        );
        for id in nonempty(cards, "the offered cards") {
            assert_eq!(def_of(Some(s.state()), &id).type_, CardType::Unit, "{id}");
        }
        for mode in nonempty(s.prompt_modes(), "the options") {
            assert!(
                mode.starts_with(OFFER_OPTION_PREFIX),
                "{mode} names its place, never its card"
            );
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r5239008_it_offers_three_units_exactly_one_from_the_past_keyed_by_place() {
            offers_three_units_one_from_the_past(false);
        }

        #[test]
        fn r5261004_picking_the_past_one_adds_it_and_this_gains_3_3() {
            let mut s = played_for_a_pick(false, "ball-knower-past", true);
            let (place, card) = place_of(&s, true);
            s.answer(pick::mode(&place));
            let got = added(&s);
            assert_eq!(crate::def_ids(&got), vec![card]);
            assert!(!got[0].radiant);
            let knower = s.unit_at(P1, 1);
            s.expect_stats(&knower, json!({ "attack": 4, "health": 4 }));
        }

        #[test]
        fn r5261004_picking_a_current_one_adds_it_and_this_gains_nothing() {
            let mut s = played_for_a_pick(false, "ball-knower-now", false);
            let (place, card) = place_of(&s, false);
            s.answer(pick::mode(&place));
            assert_eq!(crate::def_ids(&added(&s)), vec![card]);
            let knower = s.unit_at(P1, 1);
            s.expect_stats(&knower, json!({ "attack": 1, "health": 1 }));
        }

        #[test]
        fn the_discover_prompt_names_a_unit_one_of_them_from_the_past() {
            let s = played(false, "ball-knower-prompt");
            let pending = must(s.state().pending.clone(), "an open Discover");
            assert_eq!(pending.kind, PromptKind::Discover);
            assert_eq!(pending.prompt, "Discover a Unit, one of them from the past");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5239008_it_offers_three_units_exactly_one_from_the_past_keyed_by_place() {
            offers_three_units_one_from_the_past(true);
        }

        #[test]
        fn r5261004_picking_the_past_one_adds_it_radiant_and_this_gains_6_6() {
            let mut s = played_for_a_pick(true, "ball-knower-radiant-past", true);
            let (place, card) = place_of(&s, true);
            s.answer(pick::mode(&place));
            let got = added(&s);
            assert_eq!(crate::def_ids(&got), vec![card]);
            assert!(got[0].radiant, "the pick is Radiant");
            let knower = s.unit_at(P1, 1);
            s.expect_stats(&knower, json!({ "attack": 8, "health": 8 }));
        }

        #[test]
        fn r5261004_picking_a_current_one_adds_it_radiant_and_this_gains_nothing() {
            let mut s = played_for_a_pick(true, "ball-knower-radiant-now", false);
            let (place, card) = place_of(&s, false);
            s.answer(pick::mode(&place));
            let got = added(&s);
            assert_eq!(crate::def_ids(&got), vec![card]);
            assert!(got[0].radiant);
            let knower = s.unit_at(P1, 1);
            s.expect_stats(&knower, json!({ "attack": 2, "health": 2 }));
        }

        #[test]
        fn the_discover_prompt_names_a_radiant_unit_one_of_them_from_the_past() {
            let s = played(true, "ball-knower-radiant-prompt");
            let pending = must(s.state().pending.clone(), "an open Discover");
            assert_eq!(pending.kind, PromptKind::Discover);
            assert_eq!(
                pending.prompt,
                "Discover a Radiant Unit, one of them from the past"
            );
        }
    }
}
