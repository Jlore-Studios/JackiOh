//! FvH #74.1 Yile, Acceleration Supremacist Prime (SPEC §8.14 row 74.1; §10.6, R4353021, R4751000, R5235000, R60, R77, R469, R1183001, R5239000, R4).
//! The list's "Overload 4" is folded into the Cry (FV2, R4353021, R4751000), paid first, whatever the
//! Discovers find. Then four Discovers in turn (Core #99's chain, picks carried in the step data): two of
//! non-token Human Units, two of Felinor Units, of the sets that ship (R5235000); a Unit with both tags
//! may be offered in either, repeats allowed (R60). The last answer fuses the four into one hand card
//! (`fuse_cards`, R77), Radiant on Radiant since the ingredients are (R469, as R1183001's); its price is
//! then set (`set_cost_override` on the card the fusion put into the hand, via `added_to_hand_so_far`,
//! R5239000). A full hand burns it and no price is set (R4).

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-074-1";

const PICKED: &str = "picked";

const PICKS_KEY: &str = "picks";

const DISCOVER_TAGS: [Tag; 4] = [Tag::Human, Tag::Human, Tag::Felinor, Tag::Felinor];

/// The Discover after `picks`, or none once all four are made. Each arm keeps its own
/// `let prompt = if radiant …` so the R711000 prompt scan still reads every title.
fn next_discover(picks: &[String], radiant: bool) -> Option<Effect> {
    let tag = DISCOVER_TAGS.get(picks.len())?;
    if *tag == Tag::Human {
        let prompt = if radiant {
            "Discover a Radiant Human Unit"
        } else {
            "Discover a Human Unit"
        };
        Some(discover_from_catalog(json_as(json!({
            "step": PICKED,
            "query": { "type": "Unit", "tags": [tag] },
            "prompt": prompt,
            "data": { PICKS_KEY: picks },
        }))))
    } else {
        let prompt = if radiant {
            "Discover a Radiant Felinor Unit"
        } else {
            "Discover a Felinor Unit"
        };
        Some(discover_from_catalog(json_as(json!({
            "step": PICKED,
            "query": { "type": "Unit", "tags": [tag] },
            "prompt": prompt,
            "data": { PICKS_KEY: picks },
        }))))
    }
}

fn picks_so_far(ctx: &EffectContext<'_>) -> Vec<String> {
    match ctx.data.get(PICKS_KEY).and_then(Value::as_array) {
        Some(stored) => stored
            .iter()
            .filter_map(|pick| pick.as_str().map(str::to_string))
            .collect(),
        None => Vec::new(),
    }
}

fn fuse_to_hand(picks: &[String], radiant: bool, set_cost: i32) -> Vec<Effect> {
    vec![
        fuse_cards(json_as(json!({
            "defIds": picks,
            "toHand": "self",
            "radiantIngredients": radiant,
        }))),
        for_each_card(ForEachCardArgs {
            cards: Arc::new(|ctx: &mut EffectContext<'_>| added_to_hand_so_far(ctx)),
            each: Arc::new(move |instance_id: &str| {
                set_cost_override(json_as(json!({
                    "target": { "of": "instance", "instanceId": instance_id },
                    "cost": set_cost,
                })))
            }),
        }),
    ]
}

fn prime(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let mut effects = vec![next_turn_mana(json_as(json!({ "amount": -param(ctx, "mana") })))];
            effects.extend(next_discover(&[], radiant));
            effects
        })),
        resume: IndexMap::from([(
            PICKED,
            hook(move |ctx| {
                // A Discover is answered with one of its options (§10.6); naming none adds nothing.
                let Some(picked) = chosen_options(ctx).into_iter().next() else {
                    return vec![];
                };
                let mut picks = picks_so_far(ctx);
                picks.push(picked);
                if let Some(discover) = next_discover(&picks, radiant) {
                    return vec![discover];
                }
                fuse_to_hand(&picks, radiant, param(ctx, "setCost"))
            }),
        )]),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: prime(false),
        radiant: prime(true),
    }
}

// FvH #74.1 Yile, Acceleration Supremacist Prime — SPEC §8.14 row 74.1.
#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::testkit::*;

    use crate::scenario;

    const P1: PlayerId = PlayerId::P1;

    const FILLER: &str = "core-005"; // Stockpile

    fn prime_game(radiant: bool) -> Scenario {
        scenario(json!({
            "seed": "fvh-074-1",
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER] },
            "p2": { "hand": [FILLER] },
        }))
    }

    fn answer_first(s: &mut Scenario, tag: Tag) -> String {
        let offered = nonempty(s.prompt_modes(), "the Discover's options");
        for id in &offered {
            let def = crate::card_def(id);
            assert_eq!(def.type_, CardType::Unit, "{id}");
            assert!(def.tags.contains(&tag), "{id} is offered as a {tag:?}");
            assert!(!def.token, "{id}");
        }
        let first = offered[0].clone();
        s.answer(pick::mode(&first));
        first
    }

    fn crafted(radiant: bool) -> (Scenario, Vec<String>, CardInstance) {
        let mut s = prime_game(radiant);
        s.play(ID, json!({}));
        let held: Vec<String> = s.hand(P1).into_iter().map(|card| card.id).collect();
        let mut picks = Vec::new();
        for tag in DISCOVER_TAGS {
            picks.push(answer_first(&mut s, tag));
        }
        assert!(s.state().pending.is_none(), "four Discovers, no more");
        let made: Vec<CardInstance> = s
            .hand(P1)
            .into_iter()
            .filter(|card| !held.contains(&card.id))
            .collect();
        assert_eq!(made.len(), 1, "one hand card");
        let card = must(made.into_iter().next(), "the fused card");
        (s, picks, card)
    }

    mod base {
        use super::*;

        #[test]
        fn its_cry_overloads_4_before_the_discovers() {
            let mut s = prime_game(false);
            s.play(ID, json!({}));
            assert!(s.state().pending.is_some(), "the first Discover is open");
            assert_eq!(s.state().players.p1.mana.next_turn_mod, -4);
        }

        #[test]
        fn discovers_two_humans_then_two_felinors_and_fuses_them_into_a_hand_card_costing_2() {
            let (s, picks, card) = crafted(false);
            let parts = must(fused_id_parts(Some(s.state()), &card.def_id), "a fused card");
            assert_eq!(parts.len(), 4);
            for pick in &picks {
                assert!(parts.contains(pick), "{pick} is fused in");
            }
            assert!(!card.radiant, "the product is not Radiant");
            assert_eq!(s.card(&card).cost_override, Some(2));
        }

        #[test]
        fn the_ingredients_go_in_on_their_base_faces() {
            let (s, _picks, card) = crafted(false);
            let specs = nonempty(
                must(fused_id_specs(Some(s.state()), &card.def_id), "a fused card"),
                "the ingredients",
            );
            for spec in &specs {
                assert_eq!(spec.radiant, None, "{}", spec.def_id);
            }
        }

        #[test]
        fn the_four_discovers_name_human_human_felinor_felinor() {
            let mut s = prime_game(false);
            s.play(ID, json!({}));
            let expected = [
                "Discover a Human Unit",
                "Discover a Human Unit",
                "Discover a Felinor Unit",
                "Discover a Felinor Unit",
            ];
            let tags = [Tag::Human, Tag::Human, Tag::Felinor, Tag::Felinor];
            for (want, tag) in expected.into_iter().zip(tags) {
                let pending = must(s.state().pending.clone(), "an open Discover");
                assert_eq!(pending.kind, PromptKind::Discover);
                assert_eq!(pending.prompt, want);
                answer_first(&mut s, tag);
            }
            assert!(s.state().pending.is_none(), "four Discovers, no more");
        }

        #[test]
        fn the_numbers_tune() {
            let mut s = prime_game(false);
            set_param(s.card_mut(ID), "mana", 3);
            set_param(s.card_mut(ID), "setCost", 1);
            s.play(ID, json!({}));
            assert_eq!(s.state().players.p1.mana.next_turn_mod, -3);
            let held: Vec<String> = s.hand(P1).into_iter().map(|card| card.id).collect();
            for tag in DISCOVER_TAGS {
                answer_first(&mut s, tag);
            }
            let made = nonempty(
                s.hand(P1)
                    .into_iter()
                    .filter(|card| !held.contains(&card.id))
                    .collect(),
                "the fused card",
            );
            assert_eq!(made[0].cost_override, Some(1));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn the_ingredients_go_in_radiant_and_so_the_product_is_radiant() {
            let (s, _picks, card) = crafted(true);
            let specs = nonempty(
                must(fused_id_specs(Some(s.state()), &card.def_id), "a fused card"),
                "the ingredients",
            );
            assert_eq!(specs.len(), 4);
            for spec in &specs {
                assert_eq!(spec.radiant, Some(true), "{}", spec.def_id);
            }
            // R469: no kept card and every ingredient Radiant, so the result is Radiant (as R1183001's).
            assert!(card.radiant);
            assert_eq!(s.card(&card).cost_override, Some(2));
        }

        #[test]
        fn its_cry_overloads_4() {
            let mut s = prime_game(true);
            s.play(ID, json!({}));
            assert_eq!(s.state().players.p1.mana.next_turn_mod, -4);
        }

        #[test]
        fn the_four_discovers_name_radiant_human_human_felinor_felinor() {
            let mut s = prime_game(true);
            s.play(ID, json!({}));
            let expected = [
                "Discover a Radiant Human Unit",
                "Discover a Radiant Human Unit",
                "Discover a Radiant Felinor Unit",
                "Discover a Radiant Felinor Unit",
            ];
            let tags = [Tag::Human, Tag::Human, Tag::Felinor, Tag::Felinor];
            for (want, tag) in expected.into_iter().zip(tags) {
                let pending = must(s.state().pending.clone(), "an open Discover");
                assert_eq!(pending.kind, PromptKind::Discover);
                assert_eq!(pending.prompt, want);
                answer_first(&mut s, tag);
            }
            assert!(s.state().pending.is_none(), "four Discovers, no more");
        }
    }
}
