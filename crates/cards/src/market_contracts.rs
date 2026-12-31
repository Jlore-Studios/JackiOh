//! The Marketplace's contracts and covenants (§6.3, §7; R10343017, R10343018): Discover a card of the shop's sets within
//! the costs `MARKETPLACE_SHELVES` gives, which costs (0).

use indexmap::IndexMap;
use jackioh_engine::config::{
    MARKETPLACE_DISRUPTOR_WEIGHT, MARKETPLACE_DISRUPTORS, MARKETPLACE_PIECE_WEIGHT,
    MARKETPLACE_PROBE_PERCENT, MARKETPLACE_PROBES,
};
use jackioh_engine::effects::{add_to_hand, discover_from_catalog, discovered_card};
use jackioh_engine::prelude::*;
use jackioh_engine::{MarketShop, contract_of};

/// `def_id`'s two faces, as its row of `MARKETPLACE_SHELVES` says.
pub(crate) fn contract(def_id: &'static str) -> CardScripts {
    CardScripts {
        base: face(def_id, false),
        radiant: face(def_id, true),
    }
}

/// R10343018: a Stinkyscape contract offers Starship Pieces and Warp Disruptors more often, and a Scanning Probe
/// in one option at most; every card of a covenant is as likely.
fn odds(shop: MarketShop) -> Option<Value> {
    (shop == MarketShop::Stinkyscape).then(|| {
        json!({
            "weighted": [
                { "cards": { "keywords": ["Starship Piece"] }, "weight": MARKETPLACE_PIECE_WEIGHT },
                { "cards": { "defId": MARKETPLACE_DISRUPTORS }, "weight": MARKETPLACE_DISRUPTOR_WEIGHT },
            ],
            "guest": { "defIds": MARKETPLACE_PROBES, "percent": MARKETPLACE_PROBE_PERCENT },
        })
    })
}

fn face(def_id: &'static str, radiant: bool) -> Script {
    const PICKED: &str = "picked";
    Script {
        cry: Some(hook(move |_| {
            let Some((shelf, contract)) = contract_of(def_id) else {
                return vec![];
            };
            vec![discover_from_catalog(json_as(json!({
                "step": PICKED,
                "query": {
                    "set": shelf.sets,
                    "costRange": { "min": contract.least_cost, "max": contract.most_cost },
                },
                "prompt": if radiant { "Discover a Radiant card that costs (0)" } else { "Discover a card that costs (0)" },
                "radiant": radiant,
                "odds": odds(shelf.shop),
            })))]
        })),
        resume: IndexMap::from([(
            PICKED,
            hook(move |ctx| {
                let Some(card) = discovered_card(ctx) else {
                    return vec![];
                };
                vec![add_to_hand(json_as(json!({
                    "defId": card,
                    "radiant": radiant,
                    "costOverride": MARKETPLACE_BOUGHT_COST,
                })))]
            }),
        )]),
        ..Script::default()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::testing::*;
    use jackioh_engine::catalog::{CatalogQueryArgs, query_cost, query_whole};
    use jackioh_engine::testkit::with_pool_shift;

    const GAMES: usize = 60;

    fn holding(def_id: &str, radiant: bool, seed: usize) -> Scenario {
        scenario(json!({
            "seed": format!("r10343018-{def_id}-{seed}"),
            "p1": { "hand": [card_spec(def_id, radiant), FILLER], "library": filler(4) },
            "p2": idle(),
        }))
    }

    /// The options a play of `def_id` offers.
    fn offered(def_id: &str, seed: usize) -> Vec<String> {
        let mut s = holding(def_id, false, seed);
        s.play(def_id, json!({}));
        s.prompt_modes()
    }

    pub(crate) fn discovers_its_band(def_id: &str, radiant: bool) {
        let (shelf, contract) = contract_of(def_id).expect("a contract");
        for seed in 0..GAMES / 10 {
            let mut s = holding(def_id, radiant, seed);
            s.play(def_id, json!({}));
            let options = s.prompt_modes();
            assert_eq!(options.len(), 3, "{def_id}: {options:?}");
            for id in &options {
                let def = crate::card_def(id);
                let cost = query_cost(&def);
                assert!(
                    shelf.sets.contains(&def.set) && !def.is_token(),
                    "{def_id} offers {id}"
                );
                assert!(
                    cost >= contract.least_cost && contract.most_cost.is_none_or(|most| cost <= most),
                    "{def_id} offers {id}, a ({cost})"
                );
            }
        }
    }

    pub(crate) fn makes_the_pick_free(def_id: &str, radiant: bool) {
        let mut s = holding(def_id, radiant, 0);
        s.play(def_id, json!({}));
        let pick = s.prompt_modes().remove(0);
        s.answer(json!(pick));
        let held = s
            .hand(P1)
            .into_iter()
            .find(|card| card.def_id == pick)
            .expect("the pick in hand");
        assert_eq!((held.radiant, held.cost_override), (radiant, Some(0)), "{def_id}");
    }

    #[test]
    fn r10343018_a_cheap_contract_offers_one_probe_half_the_time_and_never_two() {
        let probes = |ids: &[String]| {
            ids.iter()
                .filter(|id| MARKETPLACE_PROBES.contains(&id.as_str()))
                .count()
        };
        let found: Vec<usize> = (0..GAMES)
            .map(|seed| probes(&offered("stinkyscape-t-cheap-contract", seed)))
            .collect();
        assert!(found.iter().all(|probes| *probes <= 1), "{found:?}");
        let with = found.iter().filter(|probes| **probes == 1).count();
        assert!((GAMES / 4..=GAMES * 3 / 4).contains(&with), "{with} of {GAMES}");
        for seed in 0..GAMES / 4 {
            assert_eq!(probes(&offered("stinkyscape-t-professional-contract", seed)), 0);
            assert_eq!(probes(&offered("vainglorious-t-cheap-covenant", seed)), 0);
        }
    }

    #[test]
    fn r10343018_the_odds_name_cards_the_pools_hold() {
        crate::register_all();
        let ids = |query: Value| -> Vec<String> {
            with_pool_shift(0, || query_whole(&json_as::<CatalogQueryArgs>(query)))
                .into_iter()
                .map(|def| def.id.clone())
                .collect()
        };
        let sets = json!(["Stinkyscape", "Stinkyscape+", "Stinkyscape++"]);
        assert_eq!(
            ids(json!({ "defId": MARKETPLACE_DISRUPTORS })),
            MARKETPLACE_DISRUPTORS
        );
        assert_eq!(
            ids(json!({ "set": sets, "defId": MARKETPLACE_PROBES, "costRange": { "min": 0, "max": 1 } })),
            MARKETPLACE_PROBES
        );
        assert!(!ids(json!({ "set": sets, "keywords": ["Starship Piece"] })).is_empty());
    }
}
