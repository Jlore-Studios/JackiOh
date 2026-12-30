//! SPEC §8.16 VG #120 Rivershop (R5865100, R7769000, R7769001, R7769002, R7769003, R7775005, R8566012).
//! Also R767000, R8974001, R9131000, R9131003.
//! Its standing shape (`market_shape`, R7769003): one Item offer, 25% cheaper, and Vainglorious's covenants beside
//! Stinkyscape's contracts (R10343017), both players' (Radiant: its controller's); its Cry restocks the open
//! shops under it (R7775005). Either player's turn start gives that player Credits
//! (R7769001), and since #8566 each Unit's death, for any reason, gives the player it was an enemy of Credits
//! (R8566012; before, a kill gave its killer's controller them, R7769002); its controller
//! gains `creditBonus` percent more of these (R9131003); before #9131 the Radiant one gained 40% more of every
//! Credit (R7769000, `script_before_9131`).

use jackioh_engine::effects::{RerollMarketArgs, reroll_market};
use jackioh_engine::market_auras::{
    CreditsTo, MarketShape, credits_at_turn_start, credits_at_turn_start_with_bonus, credits_per_enemy_death,
    credits_per_enemy_death_with_bonus, credits_per_kill,
};
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-120";

const ITEM_OFFERS: i32 = 1;
const ITEM_PRICE_PERCENT: i32 = 75;
const CREDIT_BONUS_PERCENT: i32 = 40;
/// R9131003, the printed `creditBonus` of each face.
const OWN_BONUS_PERCENT: i32 = 20;
const RADIANT_OWN_BONUS_PERCENT: i32 = 100;
const TURN_CREDITS: i32 = 10;
const KILL_CREDITS: i32 = 7;

/// R9131003 on `rivershop`'s shape: its own Credits raised for its controller, no other's.
fn own_bonus(radiant: bool) -> Script {
    let bonus = if radiant { RADIANT_OWN_BONUS_PERCENT } else { OWN_BONUS_PERCENT };
    let before = rivershop(radiant, true);
    Script {
        static_flags: before.static_flags.map(|flags| StaticFlags {
            credit_bonus_percent: None,
            indestructible_is_immutable: Some(true),
            ..flags
        }),
        triggers: vec![
            credits_at_turn_start_with_bonus(TURN_CREDITS, "credits", CreditsTo::EachPlayer, bonus),
            credits_per_enemy_death_with_bonus(KILL_CREDITS, "killCredits", CreditsTo::EachPlayer, bonus),
        ],
        ..before
    }
}

/// `deaths`: #8566's Credits for every enemy Unit's death (R8566012); without, a kill's (R7769002).
fn rivershop(radiant: bool, deaths: bool) -> Script {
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
            if deaths {
                credits_per_enemy_death(KILL_CREDITS, "killCredits", CreditsTo::EachPlayer)
            } else {
                credits_per_kill(KILL_CREDITS, "killCredits", CreditsTo::EachPlayer)
            },
        ],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: own_bonus(false),
        radiant: own_bonus(true),
    }
}

pub fn script_before_9131() -> CardScripts {
    CardScripts {
        base: rivershop(false, true),
        radiant: rivershop(true, true),
    }
}

/// Before #8566: Credits for a kill (R7769002), kept for replays.
pub fn script_before_balance_vg_ii() -> CardScripts {
    CardScripts {
        base: rivershop(false, false),
        radiant: rivershop(true, false),
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, ITEM_PRICE_PERCENT, script_before_9131, script_before_balance_vg_ii};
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

    fn credits(radiant: bool) -> [i32; 2] {
        let mut s = shop(radiant);
        let big = s.unit_at(P1, 1).id;
        s.attack(&big, s.unit_at(P2, 1));
        assert_eq!(market_credits_of(s.state(), P2), 0, "p2 destroyed nothing");
        s.end_turn();
        s.end_turn();
        [P1, P2].map(|seat| market_credits_of(s.state(), seat))
    }

    /// Whether each player's shop holds one Item and all of Vainglorious's covenants.
    fn stocked(radiant: bool) -> [bool; 2] {
        let mut s = scenario(json!({
            "seed": "rivershop-reroll",
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "library": crate::filler(3), "mana": 10 },
            "p2": { "hand": [FILLER], "library": crate::filler(3) },
        }));
        run_as(&mut s, gain_market_credits(GainMarketCreditsArgs { amount: 1, player: None }), P1);
        s.play(ID, json!({}));
        let market = s.state().marketplace.clone().expect("open");
        [P1, P2].map(|seat| {
            let count = |is: &dyn Fn(&MarketOffer) -> bool| {
                market.offers.iter().filter(|offer| offer.owner == Some(seat) && is(offer)).count()
            };
            let items = count(&|offer| offer.shop.is_none() && is_item(&card_def(&offer.def_id)));
            let covenants = count(&|offer| offer.shop == Some(MarketShop::Vainglorious));
            assert_eq!(count(&|offer| offer.shop == Some(MarketShop::Stinkyscape)), 5);
            assert_eq!((items, covenants), if items == 1 { (1, 5) } else { (0, 0) });
            items == 1
        })
    }

    #[test]
    fn r7775005_r10343017_base_its_cry_restocks_both_open_marketplaces_under_it() {
        assert_eq!(stocked(false), [true, true]);
    }

    #[test]
    fn r7775005_r10343017_radiant_its_cry_restocks_your_open_marketplace_under_it() {
        assert_eq!(stocked(true), [true, false]);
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
    fn r9131003_r7769001_you_gain_20_percent_more_of_its_10_a_turn_and_7_a_death_and_radiant_100() {
        assert_eq!(credits(false), [12 + 8, 10], "7 and 20% is 8, rounded down");
        assert_eq!(credits(true), [20 + 14, 10]);
    }

    #[test]
    fn r9131003_it_raises_no_other_credits() {
        for radiant in [false, true] {
            let mut s = shop(radiant);
            let before = market_credits_of(s.state(), P1);
            run_as(&mut s, gain_market_credits(GainMarketCreditsArgs { amount: 10, player: None }), P1);
            assert_eq!(market_credits_of(s.state(), P1) - before, 10, "radiant {radiant}");
        }
    }

    #[test]
    fn r7769000_r767000_the_kept_script_raises_every_credit_40_percent_on_its_radiant_face_alone() {
        crate::under_kept(ID, script_before_9131(), || {
            assert_eq!(credits(false), [17, 10]);
            assert_eq!(credits(true), [23, 10]);
            let mut s = shop(true);
            run_as(&mut s, gain_market_credits(GainMarketCreditsArgs { amount: 10, player: None }), P1);
            assert_eq!(market_credits_of(s.state(), P1), 14);
        });
    }

    #[test]
    fn r9131000_it_is_immutable_without_the_word() {
        crate::register_all();
        for face in [&card_def(ID).base, &card_def(ID).radiant] {
            assert!(!has_keyword(&face.keywords, KeywordKind::Immutable) && !face.text.contains("Immutable"));
        }
        for radiant in [false, true] {
            let s = shop(radiant);
            assert!(jackioh_engine::layers::is_immutable(s.state(), s.card(ID)), "radiant {radiant}");
        }
    }

    fn own_unit_destroyed() -> [i32; 2] {
        let mut s = scenario(json!({
            "seed": "rivershop-own",
            "p1": {
                "hand": [ID, HIT_JOB, FILLER],
                "field": [BIG],
                "library": crate::filler(6),
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "field": [VANILLA], "library": crate::filler(6) },
        }));
        s.play(ID, json!({}));
        let big = s.unit_at(P1, 1);
        s.play(HIT_JOB, pick::targets(pick::instance(&big)));
        s.expect_in_zone(&big.id, "graveyard");
        [P1, P2].map(|seat| market_credits_of(s.state(), seat))
    }

    #[test]
    fn r8566012_a_unit_its_own_side_destroys_gives_the_other_player_7_credits() {
        assert_eq!(own_unit_destroyed(), [0, 7]);
    }

    #[test]
    fn r8566012_a_trade_pays_both_players() {
        let mut s = scenario(json!({
            "seed": "rivershop-trade",
            "p1": {
                "hand": [ID, FILLER],
                "field": [BIG],
                "library": crate::filler(6),
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "field": [BIG], "library": crate::filler(6) },
        }));
        s.play(ID, json!({}));
        let mine = s.unit_at(P1, 1).id;
        s.attack(&mine, s.unit_at(P2, 1));
        s.expect_in_zone(&mine, "graveyard");
        assert_eq!([P1, P2].map(|seat| market_credits_of(s.state(), seat)), [8, 7], "its controller's 7 and 20% more (R9131003)");
    }

    #[test]
    fn r7769002_the_script_kept_from_before_balance_vg_ii_pays_only_a_kill() {
        crate::under_kept(ID, script_before_balance_vg_ii(), || {
            assert_eq!(own_unit_destroyed(), [0, 0]);
        });
    }

    /// R767000: that script reads the killer as it did, so a dead token's kill still pays no one.
    #[test]
    fn r8974001_r767000_the_kept_rivershop_still_pays_nothing_for_a_tokens_trade() {
        crate::under_kept(ID, script_before_balance_vg_ii(), || {
            let mut s = scenario(json!({
                "seed": "rivershop-token-trade",
                "p1": {
                    "hand": [ID, FILLER],
                    "field": ["core-t-felinor"],
                    "library": crate::filler(6),
                    "mana": 10,
                },
                "p2": { "hand": [FILLER], "field": ["core-t-felinor"], "library": crate::filler(6) },
            }));
            s.play(ID, json!({}));
            let mine = s.unit_at(P1, 1).id;
            s.attack(&mine, s.unit_at(P2, 1));
            assert!([P1, P2].iter().all(|seat| s.unit(*seat, 1).is_none()), "PREMISE: both die");
            assert_eq!([P1, P2].map(|seat| market_credits_of(s.state(), seat)), [0, 0]);
        });
    }
}
