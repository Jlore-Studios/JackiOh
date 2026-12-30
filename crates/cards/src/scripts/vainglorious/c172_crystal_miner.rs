//! SPEC §8.16 VG #172 Crystal Miner (R5865100, R5865208, R1840002, R7769004, R10343017).
//! Cry: `add_market_set` of Vainglorious for both players, for good (R7769004): its shop of covenants, from each
//! one's next turn (R10343017).
//! Alt-Attack (A9, R5865208), in place of an attack: three `gain_resources` rolls (R1840002), a full hand
//! burning the rest (R4); the Radiant face's are Radiant.

use jackioh_engine::effects::{AddMarketSetArgs, GainResourcesArgs, add_market_set, gain_resources};
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-172";

/// "Add 3 Resources".
const RESOURCES: i32 = 3;

fn miner(radiant: bool) -> Script {
    let label = if radiant {
        "Alt-Attack: Add {resources|random Radiant Resource|random Radiant Resources} to your hand"
    } else {
        "Alt-Attack: Add {resources|random Resource|random Resources} to your hand"
    };
    Script {
        activations: vec![ActivationDecl {
            id: "mine".to_string(),
            label: label.to_string(),
            uses: ActivationUses::Count(1),
            cost: Some(json_as(json!({ "attack": true }))),
            targets: vec![],
            modes: vec![],
            can_activate: None,
            has: None,
            run: hook(move |ctx| {
                vec![gain_resources(GainResourcesArgs {
                    count: param_or(&*ctx, "resources", RESOURCES),
                    radiant: radiant.then_some(true),
                    ..GainResourcesArgs::default()
                })]
            }),
        }],
        cry: Some(hook(|_ctx| {
            vec![add_market_set(AddMarketSetArgs {
                set: SetName::Vainglorious,
                player: None,
                both_players: Some(true),
            })]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: miner(false),
        radiant: miner(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;
    use jackioh_engine::market_auras::market_sets_of;

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "seed": "crystal-miner",
            "p1": { "hand": [FILLER], "field": [card_spec(ID, radiant)], "library": crate::filler(3) },
            "p2": { "hand": [FILLER], "library": crate::filler(3) },
        }))
    }

    fn adds_three_resources(radiant: bool) {
        let mut s = board(radiant);
        s.activate(ID, json!({}));
        let added = resources_in_hand(&s, P1);
        assert_eq!(added.len(), 3, "{:?}", def_ids(&added));
        assert!(added.iter().all(|card| card.radiant == radiant));
        assert!(s.attacks_of(ID).is_empty(), "the Activate spent its attack");
        assert!(s.activations_of(ID).is_empty());
    }

    #[test]
    fn base_alt_attack_adds_3_random_resources() {
        adds_three_resources(false);
    }

    #[test]
    fn radiant_alt_attack_adds_3_random_radiant_resources() {
        adds_three_resources(true);
    }

    #[test]
    fn r7769004_its_cry_adds_vainglorious_cards_to_both_players_marketplaces() {
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": { "hand": [card_spec(ID, radiant), FILLER], "library": crate::filler(3), "mana": 10 },
                "p2": { "hand": [FILLER], "library": crate::filler(3) },
            }));
            s.play(ID, json!({}));
            for seat in [P1, P2] {
                assert_eq!(market_sets_of(s.state(), seat), vec![SetName::Vainglorious], "radiant {radiant}");
            }
        }
    }

    #[test]
    fn r10343017_from_each_players_next_turn_their_marketplace_sells_the_covenants() {
        use jackioh_engine::effects::gain_market_credits;
        let mut s = scenario(json!({
            "p1": { "hand": [ID, FILLER], "library": crate::filler(3), "mana": 10 },
            "p2": { "hand": [FILLER], "library": crate::filler(3) },
        }));
        run_as(&mut s, gain_market_credits(json_as(json!({ "amount": 1 }))), P1);
        s.play(ID, json!({}));
        for seat in [P2, P1] {
            s.end_turn();
            let market = s.state().marketplace.clone().expect("open");
            let covenants =
                market.offers.iter().filter(|offer| offer.shop == Some(MarketShop::Vainglorious));
            let owners: Vec<_> = covenants.map(|offer| offer.owner).collect();
            assert_eq!(owners.iter().filter(|owner| **owner == Some(seat)).count(), 5, "{seat:?}");
        }
    }

    #[test]
    fn it_is_not_offered_the_turn_it_is_played() {
        let mut s = scenario(json!({
            "p1": { "hand": [ID, FILLER], "library": crate::filler(3), "mana": 10 },
            "p2": { "hand": [FILLER], "library": crate::filler(3) },
        }));
        s.play(ID, json!({}));
        assert!(s.activations_of(ID).is_empty(), "summoning sick, it could not attack");
    }
}
