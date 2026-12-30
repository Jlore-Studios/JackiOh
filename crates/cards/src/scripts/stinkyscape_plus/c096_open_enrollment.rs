//! S+ #96 Open Enrollment (SPEC §8.12 row 96, R1748003, R5700001, R767000).
//! Cry (R1): add random F- and D-tier cards (R3538001, R10343004; `script_before_10343` D only when no F card
//! exists) until the hand is full, Radiant on the Radiant face. Played Embiggened (R1175000, `ctx.embiggened`), every added card costs `DISCOUNT` less, a
//! `costMod` (R65, never below (0)), or on the Radiant face costs `EMBIGGENED_COST`, a `costOverride`
//! (R4353023). Through v0.6.8d it had no Embiggened price, so none of then needs keeping.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-096";

/// The base face's Embiggened discount (R1748003: a price, printed, declared nowhere).
const DISCOUNT: i32 = 1;
/// The Radiant face's Embiggened cost (R1748003).
const EMBIGGENED_COST: i32 = 0;

fn tier_or(first: CardTier, then: CardTier) -> CardTier {
    if query(&json_as::<CatalogQueryArgs>(json!({ "tier": first }))).is_empty() {
        then
    } else {
        first
    }
}

/// The tiers it adds: both (R10343004), or F alone while it has a card.
fn face(radiant: bool, both: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let tiers = if both {
                vec![CardTier::F, CardTier::D]
            } else {
                vec![tier_or(CardTier::F, CardTier::D)]
            };
            let mut effects = Vec::new();
            let room = room_in(ctx.state, ctx.controller, OffFieldZone::Hand);
            if room > 0 {
                let mut args = json!({
                    "query": { "tier": tiers },
                    "count": room,
                    "radiant": radiant,
                });
                // R4353023: Embiggened, each card added is cheaper: (1) less, or (0) on the Radiant face.
                if ctx.embiggened {
                    if radiant {
                        args["costOverride"] = json!(param_or(&*ctx, "setCost", EMBIGGENED_COST));
                    } else {
                        args["costMod"] = json!(-param_or(&*ctx, "discount", DISCOUNT));
                    }
                }
                effects.push(add_random_from_catalog(json_as(args)));
            }
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false, true),
        radiant: face(true, true),
    }
}

/// R767000: before #10343, F-tier cards alone while any exists.
pub fn script_before_10343() -> CardScripts {
    CardScripts {
        base: face(false, false),
        radiant: face(true, false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    fn table(cards: Vec<(&str, i32, i32)>) -> WinRateTable {
        WinRateTable {
            patch: "v0.3.X".to_string(),
            source: WinRateSource::Provisional,
            cards: cards
                .into_iter()
                .map(|(id, wins, games)| WinRateRow {
                    id: id.to_string(),
                    wins,
                    games,
                })
                .collect(),
        }
    }

    fn board(radiant: bool, seed: &str) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": {
                "hand": [card_spec(ID, radiant), FILLER],
                "field": [{ "def": "core-008", "lane": 1 }],
                "library": filler(8),
                "mana": 3,
            },
            "p2": {
                "hand": [FILLER],
                "field": [{ "def": "core-008", "lane": 1 }],
                "library": filler(8),
            },
        }))
    }

    /// (200, 1000) is F tier and (460, 1000) D tier of record.
    fn both_tiers() -> WinRateTable {
        table(vec![(FILLER, 200, 1000), ("core-008", 460, 1000)])
    }

    /// The tiers it fills the hand with, over a few seeds.
    fn filled(radiant: bool) -> Vec<CardTier> {
        let mut tiers: Vec<CardTier> = Vec::new();
        for n in 0..4 {
            let mut s = board(radiant, &format!("open-enrollment-{n}"));
            s.play(ID, json!({}));
            assert_eq!(s.hand(P1).len(), HAND_CAP as usize, "the hand is full");
            for card in s.hand(P1).into_iter().skip(1) {
                assert_eq!(card.radiant, radiant);
                tiers.push(must(tier_of_record(&card.def_id), "a card with a tier"));
            }
        }
        tiers.sort();
        tiers.dedup();
        tiers
    }

    #[test]
    fn r3538001_r10343004_it_fills_with_f_and_d_tier_cards() {
        crate::register_all();
        register_win_rates(both_tiers());
        let mut both = vec![CardTier::F, CardTier::D];
        both.sort();
        for radiant in [false, true] {
            assert_eq!(filled(radiant), both, "radiant {radiant}");
        }
        clear_overrides();
        register_win_rates(table(vec![("core-008", 460, 1000), (FILLER, 465, 1000)]));
        assert_eq!(filled(false), [CardTier::D], "with no F tier, all D");
        clear_overrides();
    }

    #[test]
    fn r767000_r3538001_the_script_kept_before_10343_fills_with_f_tier_alone_while_there_is_one() {
        crate::under_kept(ID, script_before_10343(), || {
            register_win_rates(both_tiers());
            for radiant in [false, true] {
                assert_eq!(filled(radiant), [CardTier::F], "radiant {radiant}");
            }
            clear_overrides();
            register_win_rates(table(vec![("core-008", 460, 1000), (FILLER, 465, 1000)]));
            assert_eq!(filled(false), [CardTier::D]);
            clear_overrides();
        });
    }

    /// R4353023: at its base price neither face touches the cost of the cards it adds.
    #[test]
    fn r4353023_at_its_base_price_the_cards_keep_their_cost() {
        crate::register_all();
        register_win_rates(table(vec![(FILLER, 200, 1000), ("core-008", 460, 1000)]));
        for radiant in [false, true] {
            let mut s = board(radiant, &format!("open-enrollment-price-{radiant}"));
            s.play(ID, json!({}));
            let added: Vec<CardInstance> = s.hand(P1).into_iter().skip(1).collect();
            assert!(!added.is_empty());
            assert!(
                added.iter().all(|card| card.cost_mod == 0 && card.cost_override.is_none()),
                "radiant {radiant}"
            );
        }
        clear_overrides();
    }

    /// R4353023: Embiggened (3), the base face's cards each cost (1) less, a `costMod`.
    #[test]
    fn r4353023_r5700001_embiggened_the_base_face_s_cards_cost_1_less() {
        crate::register_all();
        register_win_rates(table(vec![(FILLER, 200, 1000), ("core-008", 460, 1000)]));
        let mut s = board(false, "open-enrollment-embiggened");
        s.play(ID, json!({ "embiggen": true }));
        assert_eq!(s.hand(P1).len(), HAND_CAP as usize, "the hand is full");
        let added: Vec<CardInstance> = s.hand(P1).into_iter().skip(1).collect();
        assert!(added.iter().all(|card| card.cost_mod == -DISCOUNT && card.cost_override.is_none()));
        clear_overrides();
    }

    /// R4353023: Embiggened (3), the Radiant face's cards each cost (0), a `costOverride`.
    #[test]
    fn r4353023_embiggened_the_radiant_face_s_cards_cost_0() {
        crate::register_all();
        register_win_rates(table(vec![(FILLER, 200, 1000), ("core-008", 460, 1000)]));
        let mut s = board(true, "open-enrollment-embiggened-radiant");
        s.play(ID, json!({ "embiggen": true }));
        assert_eq!(s.hand(P1).len(), HAND_CAP as usize, "the hand is full");
        let added: Vec<CardInstance> = s.hand(P1).into_iter().skip(1).collect();
        assert!(added.iter().all(|card| card.radiant));
        assert!(added.iter().all(|card| card.cost_override == Some(EMBIGGENED_COST)));
        clear_overrides();
    }
}
