//! SPEC §8.16 VG #99 Glory (R5865100, R7780004, R7760020, R380, R382).
//! {items} random non-token Items of the pool's sets (R380, R382), each its own draw, made Radiant on the Radiant
//! face. Each is given Disenchant (R7760020) and a `DisenchantDiscount` enchantment naming this cast, so
//! Disenchanting one takes {discount} off the others still in hand (R7780004).

use jackioh_engine::effects::add_random_from_catalog;
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-099";

fn face(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let group = ctx.self_.as_ref().map_or_else(|| ID.to_string(), |me| me.id.clone());
            vec![add_random_from_catalog(json_as(json!({
                "query": { "tags": ["Item"] },
                "count": param(&*ctx, "items"),
                "radiant": radiant,
                "keywords": [{ "kind": "Disenchant" }],
                "enchantments": [{ "kind": "disenchantDiscount", "group": group, "amount": param(&*ctx, "discount") }],
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;
    use jackioh_engine::SetName;

    fn glory(radiant_face: bool, hand: Value) -> Scenario {
        let mut cards = vec![json!({ "def": ID, "radiant": radiant_face }), json!(FILLER)];
        cards.extend(hand.as_array().cloned().unwrap_or_default());
        scenario(json!({
            "seed": "glory",
            "p1": { "hand": cards, "library": filler(4), "mana": 10 },
            "p2": { "hand": [FILLER], "library": filler(4) },
        }))
    }

    fn added(s: &Scenario) -> Vec<CardInstance> {
        s.hand(P1)
            .into_iter()
            .filter(|card| {
                card.enchantments
                    .iter()
                    .flatten()
                    .any(|entry| matches!(entry, Enchantment::DisenchantDiscount { .. }))
            })
            .collect()
    }

    #[test]
    fn r7780004_adds_three_items_of_its_face_each_with_disenchant() {
        let _held = preview_sets(&[SetName::Vainglorious]);
        for radiant_face in [false, true] {
            let mut s = glory(radiant_face, json!([]));
            s.play(ID, json!({}));
            let items = added(&s);
            assert_eq!(items.len(), 3);
            for card in nonempty(items, "the Items Glory added") {
                assert!(card_def(&card.def_id).tags.contains(&Tag::Item), "{}", card.def_id);
                assert_eq!(card.radiant, radiant_face);
                assert!(s.stats(card.id.as_str()).keywords.iter().any(|k| k.kind() == KeywordKind::Disenchant));
            }
        }
    }

    #[test]
    fn r7780004_disenchanting_one_takes_the_discount_off_the_others_still_in_hand_only() {
        let _held = preview_sets(&[SetName::Vainglorious]);
        let mut s = glory(false, json!([]));
        s.play(ID, json!({}));
        let items = added(&s);
        let before: Vec<i32> = items.iter().map(|card| card.cost_mod).collect();
        let outsider = s.hand(P1).into_iter().find(|card| card.def_id == FILLER).expect("the filler");
        s.disenchant(items[0].id.as_str());
        for (card, was) in items.iter().zip(&before).skip(1) {
            assert_eq!(s.card(card.id.as_str()).cost_mod, was - 1);
        }
        assert_eq!(s.card(outsider.id.as_str()).cost_mod, outsider.cost_mod, "a card Glory did not add");
        s.disenchant(items[1].id.as_str());
        assert_eq!(s.card(items[2].id.as_str()).cost_mod, before[2] - 2);
        assert_eq!(s.card(items[0].id.as_str()).cost_mod, before[0], "gone from hand before the second");
    }

    #[test]
    fn r7780004_two_glories_discount_only_their_own_items() {
        let _held = preview_sets(&[SetName::Vainglorious]);
        let mut s = glory(false, json!([ID]));
        s.play(ID, json!({}));
        let first = added(&s);
        let second_glory = s.hand(P1).into_iter().find(|card| card.def_id == ID).expect("the second Glory").id;
        s.play(second_glory.as_str(), json!({}));
        let second: Vec<CardInstance> =
            added(&s).into_iter().filter(|card| !first.iter().any(|held| held.id == card.id)).collect();
        assert_eq!(second.len(), 3);
        let before: Vec<i32> = second.iter().map(|card| card.cost_mod).collect();
        s.disenchant(first[0].id.as_str());
        let after: Vec<i32> = second.iter().map(|card| s.card(card.id.as_str()).cost_mod).collect();
        assert_eq!(after, before);
    }
}
