//! SPEC §8.16 VG #136 Shoe Seller (R5865100, R7774002, R380, R387).
//! Cry: one random card of the Boots pool (`query::boots`, R7774002) to its controller's hand; the Radiant
//! face's is Radiant and costs (1) less (`costMod`).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-136";

const CARDS: i32 = 1;
/// The Radiant face's "It costs (1) less".
const RADIANT_DISCOUNT: i32 = -1;

fn face(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |_ctx| {
            let mut args = json!({ "query": crate::query::boots(), "count": CARDS });
            if radiant {
                args["radiant"] = json!(true);
                args["costMod"] = json!(RADIANT_DISCOUNT);
            }
            vec![add_random_from_catalog(json_as(args))]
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
    use super::ID;
    use crate::testing::*;

    const BOOTS: [&str; 3] = ["vainglorious-015", "vainglorious-134", "vainglorious-135"];

    fn sold(radiant: bool) -> (Scenario, CardInstance) {
        let _held = preview_sets(&[SetName::Vainglorious]);
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "library": filler(4) },
            "p2": { "hand": [FILLER], "library": filler(4) },
        }));
        s.play(ID, json!({}));
        let added: Vec<CardInstance> =
            s.hand(P1).iter().filter(|card| card.def_id != FILLER).cloned().collect();
        assert_eq!(added.len(), 1, "one Boots card added");
        (s, added[0].clone())
    }

    fn price(s: &Scenario, card: &CardInstance) -> i32 {
        effective_cost(s.state(), s.card(&card.id), Default::default())
    }

    fn printed(card: &CardInstance) -> i32 {
        crate::query::query_cost(&card_def(&card.def_id))
    }

    #[test]
    fn r7774002_base_adds_one_boots_card_at_its_printed_price() {
        let (s, card) = sold(false);
        assert!(BOOTS.contains(&card.def_id.as_str()), "{} is no Boots card", card.def_id);
        assert!(!card.radiant);
        assert_eq!(price(&s, &card), printed(&card));
    }

    #[test]
    fn r7774002_radiant_adds_a_radiant_boots_card_costing_1_less() {
        let (s, card) = sold(true);
        assert!(BOOTS.contains(&card.def_id.as_str()), "{} is no Boots card", card.def_id);
        assert!(card.radiant);
        assert_eq!(price(&s, &card), (printed(&card) - 1).max(0));
    }
}
