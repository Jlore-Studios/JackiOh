//! SPEC §8.16 VG #145 Book of Treants (R5865100, R7775000, R380).
//! One `add_random_from_catalog` from the Treants (`query::treants`, R7775000), made Radiant on both faces,
//! its cost overridden to the face's `cost` for good; a full hand burns it (R4).

use jackioh_engine::prelude::*;

use crate::query::treants;

pub const ID: &str = "vainglorious-145";

pub fn script() -> CardScripts {
    let base = Script {
        cry: Some(hook(|ctx| {
            vec![add_random_from_catalog(AddRandomFromCatalogArgs {
                query: Some(treants()),
                radiant: Some(true),
                cost_override: Some(param(ctx, "cost")),
                ..AddRandomFromCatalogArgs::default()
            })]
        })),
        ..Script::default()
    };
    // The Radiant face's lower cost is its `cost` param.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::query::TREANTS;
    use crate::testing::*;

    fn adds_a_radiant_treant(radiant: bool, cost: i32) {
        for seed in 0..8 {
            let mut s = scenario(json!({
                "seed": format!("book-of-treants-{seed}"),
                "p1": { "hand": [card_spec(ID, radiant), FILLER], "library": crate::filler(3), "mana": 10 },
                "p2": { "hand": [FILLER], "library": crate::filler(3) },
            }));
            s.play(ID, json!({}));
            let added: Vec<CardInstance> = s.hand(P1).into_iter().filter(|card| card.def_id != FILLER).collect();
            assert_eq!(added.len(), 1, "seed {seed}");
            assert!(TREANTS.contains(&added[0].def_id.as_str()), "{}", added[0].def_id);
            assert!(added[0].radiant, "seed {seed}: a Radiant Treant");
            assert_eq!(effective_cost(s.state(), &added[0], Default::default()), cost, "seed {seed}");
        }
    }

    #[test]
    fn base_adds_a_radiant_treant_costing_2() {
        adds_a_radiant_treant(false, 2);
    }

    #[test]
    fn radiant_adds_a_radiant_treant_costing_0() {
        adds_a_radiant_treant(true, 0);
    }
}
