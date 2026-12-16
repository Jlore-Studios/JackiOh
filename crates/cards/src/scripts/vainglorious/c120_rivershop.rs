//! SPEC §8.16 VG #120 Rivershop (R5865100, R7769000, R7769001, R7769002, R7769003, R7775005).
//! Its standing shape (`market_shape`, R7769003): one Item offer first, 25% cheaper, the other offers Vainglorious
//! cards at equal odds with the table's Stinkyscape ones, both players' (Radiant: its controller's); its Cry
//! rerolls the open offers under it (R7775005). Either player's turn start and kill give that player Credits
//! (R7769001, R7769002); the Radiant face's controller gains 40% more (R7769000).

use jackioh_engine::effects::{RerollMarketArgs, reroll_market};
use jackioh_engine::market_auras::{CreditsTo, MarketShape, credits_at_turn_start, credits_per_kill};
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-120";

/// The Item offers each roll guarantees.
const ITEM_OFFERS: i32 = 1;
/// "25% cheaper": an Item's price in percent of its quote.
const ITEM_PRICE_PERCENT: i32 = 75;
/// The Radiant face's Credits bonus, its declared `creditBonus` (R386).
const CREDIT_BONUS_PERCENT: i32 = 40;
/// The declared numbers' defaults (R386): the turn start's Credits and a kill's.
const TURN_CREDITS: i32 = 10;
const KILL_CREDITS: i32 = 7;

fn rivershop(radiant: bool) -> Script {
    let both = (!radiant).then_some(true);
    Script {
        static_flags: Some(StaticFlags {
            market_shape: Some(MarketShape {
                items: ITEM_OFFERS,
                item_price_percent: Some(ITEM_PRICE_PERCENT),
                sets: vec![SetName::Vainglorious],
                both_players: both,
            }),
            credit_bonus_percent: radiant.then_some(CREDIT_BONUS_PERCENT),
            ..StaticFlags::default()
        }),
        cry: Some(hook(move |_ctx| {
            vec![reroll_market(RerollMarketArgs {
                player: None,
                both_players: both,
            })]
        })),
        triggers: vec![
            credits_at_turn_start(TURN_CREDITS, "credits", CreditsTo::EachPlayer),
            credits_per_kill(KILL_CREDITS, "killCredits", CreditsTo::EachPlayer),
        ],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: rivershop(false),
        radiant: rivershop(true),
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, ITEM_PRICE_PERCENT};
    use crate::testing::*;
    use jackioh_engine::effects::{GainMarketCreditsArgs, gain_market_credits};
    use jackioh_engine::market_auras::{is_item, market_shape_for};

    const BIG: &str = "stand-in (1) 9/9";

    fn shop(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "seed": "rivershop",
            "p1": {
                "hand": [card_spec(ID, radiant), FILLER],
                "field": [BIG],
                "library": crate::filler(6),
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "field": [VANILLA], "library": crate::filler(6) },
        }));
        s.play(ID, json!({}));
        s
    }

    fn shapes(radiant: bool) -> [bool; 2] {
        let s = shop(radiant);
        [P1, P2].map(|seat| {
            let shape = market_shape_for(s.state(), seat);
            shape.items == 1
                && shape.item_price_percent == Some(ITEM_PRICE_PERCENT)
                && shape.sets == vec![SetName::Vainglorious]
        })
    }

    /// Each player's Credits after p1's Unit kills p2's in combat and two turn starts (p2's, then p1's).
    fn credits(radiant: bool) -> [i32; 2] {
        let mut s = shop(radiant);
        let big = s.unit_at(P1, 1).id;
        s.attack(&big, s.unit_at(P2, 1));
        assert_eq!(market_credits_of(s.state(), P2), 0, "p2 destroyed nothing");
        s.end_turn();
        s.end_turn();
        [P1, P2].map(|seat| market_credits_of(s.state(), seat))
    }

    /// Whether each player's first rolled offer is an Item once Rivershop lands on an open Marketplace.
    fn item_first(radiant: bool) -> [bool; 2] {
        let _preview = preview_sets(&[SetName::Vainglorious]);
        let mut s = scenario(json!({
            "seed": "rivershop-reroll",
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "library": crate::filler(3), "mana": 10 },
            "p2": { "hand": [FILLER], "library": crate::filler(3) },
        }));
        run_as(&mut s, gain_market_credits(GainMarketCreditsArgs { amount: 1, player: None }), P1);
        s.play(ID, json!({}));
        let market = s.state().marketplace.clone().expect("open");
        [P1, P2].map(|seat| {
            market
                .offers
                .iter()
                .find(|offer| offer.owner == Some(seat) && offer.fixed.is_none())
                .is_some_and(|offer| is_item(&card_def(&offer.def_id)))
        })
    }

    #[test]
    fn r7775005_base_its_cry_rerolls_both_open_marketplaces_under_it() {
        assert_eq!(item_first(false), [true, true]);
    }

    #[test]
    fn r7775005_radiant_its_cry_rerolls_your_open_marketplace_under_it() {
        assert!(item_first(true)[0]);
    }

    #[test]
    fn r7769003_base_shapes_both_players_marketplaces() {
        assert_eq!(shapes(false), [true, true]);
    }

    #[test]
    fn r7769003_radiant_shapes_your_marketplace_alone() {
        assert_eq!(shapes(true), [true, false]);
    }

    #[test]
    fn r7769001_base_each_player_gains_10_credits_at_their_turn_start_and_7_for_a_kill() {
        // p1: 7 for the kill, 10 at its next turn start; p2: 10 at its turn start.
        assert_eq!(credits(false), [17, 10]);
    }

    #[test]
    fn r7769000_radiant_you_gain_40_percent_more_credits() {
        // p1's 7 and 10 each raised by 40%, rounded down: 9 and 14.
        assert_eq!(credits(true), [23, 10]);
    }
}
