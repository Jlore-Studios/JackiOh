//! FvH #64 Fiender Artist (SPEC §8.14 row 64; §6.3, R65, R5235000, R387, R5239000, R923, R4, R1).
//! Core #7's Discover-then-add: `discover_from_catalog` of three non-token Units of printed cost (R65)
//! (3)+ from the sets that ship (R5235000, §6.3), never this card (R387); the answer is added to hand,
//! Radiant on Radiant. The card the add put into the hand (`added_to_hand_so_far`, R5239000) is given the
//! Felinor tag (`grant_tag`): seen by every instance tag read, no catalog pool (R923). A full hand burns
//! the pick, nothing is tagged (R4). The cat ears are the client's, no rule reads them.

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-064";

/// The resume step the Discover's answer re-enters (§10.6).
const CHOSEN: &str = "chosen";

const MIN_COST: i32 = 3;

fn discover(radiant: bool) -> Effect {
    let prompt = if radiant {
        "Discover a Radiant (3)+ Cost Unit"
    } else {
        "Discover a (3)+ Cost Unit"
    };
    discover_from_catalog(json_as(json!({
        "step": CHOSEN,
        "query": { "type": "Unit", "costRange": { "min": MIN_COST } },
        "prompt": prompt,
    })))
}

/// The Felinor tag on every card this step has put into a hand: the one the add just landed.
fn tag_the_added() -> Effect {
    for_each_card(ForEachCardArgs {
        cards: Arc::new(|ctx: &mut EffectContext<'_>| added_to_hand_so_far(ctx)),
        each: Arc::new(|instance_id: &str| {
            grant_tag(GrantTagArgs {
                target: None,
                instance_id: Some(instance_id.to_string()),
                tag: Tag::Felinor,
            })
        }),
    })
}

fn fiender(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |_ctx| vec![discover(radiant)])),
        resume: IndexMap::from([(
            CHOSEN,
            hook(move |ctx| {
                let Some(def_id) = chosen_options(ctx).into_iter().next() else {
                    return vec![];
                };
                vec![
                    add_to_hand(json_as(json!({ "defId": def_id, "radiant": radiant }))),
                    tag_the_added(),
                ]
            }),
        )]),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: fiender(false),
        radiant: fiender(true),
    }
}

// FvH #64 Fiender Artist — SPEC §8.14 row 64.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    fn artist(radiant: bool) -> Scenario {
        scenario(json!({
            "seed": "fvh-064",
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER] },
            "p2": { "hand": [FILLER] },
        }))
    }

    fn discover_first(s: &mut Scenario) -> String {
        s.play(ID, json!({}));
        let first = must(s.prompt_modes().into_iter().next(), "a Discover option");
        s.answer(pick::mode(&first));
        first
    }

    fn held(s: &Scenario, def_id: &str) -> Vec<CardInstance> {
        s.hand(P1).into_iter().filter(|card| card.def_id == def_id).collect()
    }

    fn is_felinor(s: &Scenario, card: &CardInstance) -> bool {
        tags_of(s.state(), s.card(card)).contains(&Tag::Felinor)
    }

    /// R4: with the hand full once the Artist leaves it, the pick burns and no hand card is tagged.
    fn a_full_hand_burns_the_pick_and_tags_nothing(radiant: bool) {
        let mut hand = vec![json!({ "def": ID, "radiant": radiant })];
        hand.extend(vec![json!(FILLER); HAND_CAP as usize]);
        let mut s =
            scenario(json!({ "seed": "fvh-064-full", "p1": { "hand": hand }, "p2": { "hand": [FILLER] } }));
        let picked = discover_first(&mut s);
        let burned: Vec<String> =
            collect_events!(s.events(), GameEvent::Burned { def_id, .. } => def_id.clone());
        assert_eq!(burned, [picked], "radiant {radiant}");
        for card in nonempty(s.hand(P1), "p1's hand") {
            assert!(
                !is_felinor(&s, &card),
                "radiant {radiant}: {} is not tagged",
                card.def_id
            );
        }
    }

    #[test]
    fn r4_a_full_hand_burns_the_pick_and_tags_nothing() {
        a_full_hand_burns_the_pick_and_tags_nothing(false);
        a_full_hand_burns_the_pick_and_tags_nothing(true);
    }

    mod base {
        use super::*;

        #[test]
        fn offers_three_non_token_units_costing_3_or_more() {
            let mut s = artist(false);
            s.play(ID, json!({}));
            let offered = nonempty(s.prompt_modes(), "the Discover's options");
            assert_eq!(offered.len(), 3);
            for id in &offered {
                let def = crate::card_def(id);
                assert_eq!(def.type_, CardType::Unit, "{id}");
                assert!(query_cost(&def) >= MIN_COST, "{id}");
                assert!(!def.token, "{id}");
                assert_ne!(def.id, ID);
            }
        }

        #[test]
        fn the_pick_lands_in_your_hand_as_a_felinor() {
            let mut s = artist(false);
            let picked = discover_first(&mut s);
            let added = nonempty(held(&s, &picked), "the discovered card in hand");
            assert_eq!(added.len(), 1);
            assert!(is_felinor(&s, &added[0]));
            assert!(!added[0].radiant);
            assert!(s.state().pending.is_none());
        }

        #[test]
        fn the_cards_already_in_hand_are_not_tagged() {
            let mut s = artist(false);
            discover_first(&mut s);
            let filler = nonempty(held(&s, FILLER), "the filler in hand");
            assert!(!is_felinor(&s, &filler[0]));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn the_pick_lands_radiant_as_a_felinor() {
            let mut s = artist(true);
            let picked = discover_first(&mut s);
            let added = nonempty(held(&s, &picked), "the discovered card in hand");
            assert_eq!(added.len(), 1);
            assert!(added[0].radiant);
            assert!(is_felinor(&s, &added[0]));
        }

        #[test]
        fn offers_units_costing_3_or_more() {
            let mut s = artist(true);
            s.play(ID, json!({}));
            for id in nonempty(s.prompt_modes(), "the Discover's options") {
                let def = crate::card_def(&id);
                assert_eq!(def.type_, CardType::Unit, "{id}");
                assert!(query_cost(&def) >= MIN_COST, "{id}");
            }
        }
    }
}
