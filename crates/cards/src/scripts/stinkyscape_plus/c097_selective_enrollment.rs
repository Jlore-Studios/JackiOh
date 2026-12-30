//! S+ #97 Selective Enrollment (SPEC §8.12 row 97; R1, R766, R767000, R1563000, R1748003, R2657002, R3538001,
//! R7203010, R4353021). Cry (R1): add `cards` random Radiant S- and A-tier cards (R3538001, R10343004;
//! `script_before_10343` A only when no S card exists), one with no room burned (R129); the Radiant face's cost (2) less (`costMod`, R1748003). Until
//! #9994 it filled the hand (R9994001; `script_before_9994`). Before #9280 it Overloaded (`mana`, R7203010,
//! R4353021); `script_before_7203` keeps "Float reduces cost" (R1563000, R2657002, R766).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-097";

const DISCOUNT: i32 = 2;

fn tier_or(first: CardTier, then: CardTier) -> CardTier {
    if query(&json_as::<CatalogQueryArgs>(json!({ "tier": first }))).is_empty() {
        then
    } else {
        first
    }
}

/// One face, of both tiers when `both` (R10343004), filling the hand when `fills`, with "Float reduces cost" when
/// `float` and Overload when `overload`.
fn face(radiant: bool, both: bool, float: bool, overload: bool, fills: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let tiers = if both {
                vec![CardTier::S, CardTier::A]
            } else {
                vec![tier_or(CardTier::S, CardTier::A)]
            };
            let mut effects = Vec::new();
            let count = if fills {
                room_in(ctx.state, ctx.controller, OffFieldZone::Hand)
            } else {
                param(&*ctx, "cards")
            };
            if count > 0 {
                let mut args = json!({
                    "query": { "tier": tiers },
                    "count": count,
                    "radiant": true,
                });
                if radiant {
                    args["costMod"] = json!(-param_or(&*ctx, "discount", DISCOUNT));
                }
                effects.push(add_random_from_catalog(json_as(args)));
            }
            if overload {
                effects.push(next_turn_mana(json_as(json!({ "amount": -param(&*ctx, "mana") }))));
            }
            effects
        })),
        hand_triggers: if float {
            vec![float_reduces_cost("selective-enrollment-float-hand")]
        } else {
            vec![]
        },
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false, true, false, false, false),
        radiant: face(true, true, false, false, false),
    }
}

/// R767000: before #10343, S-tier cards alone while any exists.
pub fn script_before_10343() -> CardScripts {
    CardScripts {
        base: face(false, false, false, false, false),
        radiant: face(true, false, false, false, false),
    }
}

pub fn script_before_9994() -> CardScripts {
    script_v0_6_6h()
}

pub fn script_before_9280() -> CardScripts {
    CardScripts {
        base: face(false, false, false, true, true),
        radiant: face(true, false, false, true, true),
    }
}

pub fn script_before_7203() -> CardScripts {
    CardScripts {
        base: face(false, false, true, false, true),
        radiant: face(true, false, true, false, true),
    }
}

/// R767000: through v0.6.6h it had no Float.
pub fn script_v0_6_6h() -> CardScripts {
    CardScripts {
        base: face(false, false, false, false, true),
        radiant: face(true, false, false, false, true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    use crate::stinkyscape_family as fam;

    /// (5) since #9280, (4) before.
    const PRINTED: i32 = 5;
    const OVERLOAD: i32 = 2;
    const SPARE_MANA: i32 = 10;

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
                "mana": PRINTED,
            },
            "p2": {
                "hand": [FILLER],
                "field": [{ "def": "core-008", "lane": 1 }],
                "library": filler(8),
            },
        }))
    }

    /// The tiers of the cards it adds, over a few seeds.
    fn added_tiers() -> Vec<CardTier> {
        crate::register_all();
        register_win_rates(table(vec![(FILLER, 800, 1000), ("core-008", 550, 1000)]));
        let mut tiers: Vec<CardTier> = Vec::new();
        for (radiant, cards, discount) in [(false, 3, 0), (true, 4, -DISCOUNT)] {
            for n in 0..6 {
                let mut s = board(radiant, &format!("selective-enrollment-adds-{n}"));
                s.play(ID, json!({}));
                let added: Vec<CardInstance> = s.hand(P1).into_iter().skip(1).collect();
                assert_eq!(added.len(), cards, "radiant {radiant}");
                for card in &added {
                    assert!(card.radiant, "{}", card.def_id);
                    assert_eq!(card.cost_mod, discount);
                    tiers.push(must(tier_of_record(&card.def_id), "a card with a tier"));
                }
            }
        }
        clear_overrides();
        tiers.sort();
        tiers.dedup();
        tiers
    }

    #[test]
    fn r9994001_r10343004_it_adds_3_radiant_s_or_a_tier_cards_or_4_that_cost_2_less() {
        let mut both = vec![CardTier::S, CardTier::A];
        both.sort();
        assert_eq!(added_tiers(), both);
        crate::under_kept(ID, script_before_10343(), || {
            assert_eq!(added_tiers(), [CardTier::S], "R767000: S tier alone while there is one");
        });
    }

    #[test]
    fn r3538001_base_fills_with_radiant_s_tier_else_a_tier() {
        crate::under_kept(ID, script_before_9994(), || {
            crate::register_all();
            // (800, 1000) is S tier and (550, 1000) A tier of record.
            register_win_rates(table(vec![(FILLER, 800, 1000), ("core-008", 550, 1000)]));
            let mut s = board(false, "selective-enrollment");
            s.play(ID, json!({}));
            assert_eq!(s.hand(P1).len(), HAND_CAP as usize, "the hand is full");
            let added: Vec<CardInstance> = s.hand(P1).into_iter().skip(1).collect();
            assert!(
                added.iter().all(|card| tier_of_record(&card.def_id) == Some(CardTier::S)),
                "every card filled is S tier"
            );
            assert!(added.iter().all(|card| card.radiant), "all of them Radiant");
            assert!(added.iter().all(|card| card.cost_mod == 0), "no discount");
            clear_overrides();

            register_win_rates(table(vec![("core-008", 550, 1000), (FILLER, 540, 1000)]));
            let mut s = board(false, "selective-enrollment-a-tier");
            s.play(ID, json!({}));
            assert_eq!(s.hand(P1).len(), HAND_CAP as usize, "the hand is full");
            let added: Vec<CardInstance> = s.hand(P1).into_iter().skip(1).collect();
            assert!(
                added.iter().all(|card| tier_of_record(&card.def_id) == Some(CardTier::A)),
                "with no S tier, every card filled is A tier"
            );
            assert!(added.iter().all(|card| card.radiant), "still Radiant");
            clear_overrides();
        });
    }

    #[test]
    fn r3538001_radiant_cards_cost_two_less() {
        crate::under_kept(ID, script_before_9994(), || {
            crate::register_all();
            register_win_rates(table(vec![(FILLER, 800, 1000), ("core-008", 550, 1000)]));
            let mut s = board(true, "selective-enrollment-radiant");
            s.play(ID, json!({}));
            assert_eq!(s.hand(P1).len(), HAND_CAP as usize, "the hand is full");
            let added: Vec<CardInstance> = s.hand(P1).into_iter().skip(1).collect();
            assert!(
                added.iter().all(|card| tier_of_record(&card.def_id) == Some(CardTier::S)),
                "every card filled is S tier"
            );
            assert!(added.iter().all(|card| card.radiant), "all of them Radiant");
            assert!(
                added.iter().all(|card| card.cost_mod == -DISCOUNT),
                "each costs (2) less"
            );
            clear_overrides();
        });
    }

    /// The two players' riders on their next refresh once p1 plays it.
    fn riders_after_play(radiant: bool) -> [i32; 2] {
        crate::register_all();
        register_win_rates(table(vec![(FILLER, 800, 1000), ("core-008", 550, 1000)]));
        let mut s = board(radiant, "selective-enrollment-overload");
        s.state_mut().players.p1.mana.current = SPARE_MANA;
        s.play(ID, json!({}));
        clear_overrides();
        [P1, P2].map(|player| s.state().players[player].mana.next_turn_mod)
    }

    #[test]
    fn r7203010_neither_face_overloads_or_has_a_float() {
        for radiant in [false, true] {
            assert_eq!(riders_after_play(radiant), [0, 0], "radiant {radiant}");
        }
        let current = script();
        assert!(current.base.hand_triggers.is_empty() && current.radiant.hand_triggers.is_empty());
    }

    /// R7203010, R767000: until #9280 it Overloaded (2), its own side alone.
    #[test]
    fn r7203010_r767000_the_script_kept_before_9280_overloads_2_on_both_faces() {
        crate::under_kept_as(
            ID,
            script_before_9280(),
            |def| {
                def.params = json_as(json!([
                    { "key": "mana", "base": 2, "radiant": 2, "better": "down", "step": 1, "min": 1 }
                ]));
            },
            || {
                for radiant in [false, true] {
                    assert_eq!(riders_after_play(radiant), [-OVERLOAD, 0], "radiant {radiant}");
                }
            },
        );
    }

    #[test]
    fn r1563000_r767000_the_kept_scripts_float_lowers_its_cost_in_hand_never_in_the_deck() {
        crate::under_kept(ID, script_before_7203(), || fam::drone_float_two_less(ID, PRINTED));
    }

    #[test]
    fn r1563000_r767000_under_the_kept_script_the_opponents_float_lowers_nothing() {
        crate::under_kept(ID, script_before_7203(), || fam::drone_float_opponent(ID, PRINTED));
    }

    #[test]
    fn r767000_the_script_kept_for_v0_6_6h_has_no_float() {
        let kept = script_v0_6_6h();
        assert!(kept.base.hand_triggers.is_empty());
        assert!(kept.radiant.hand_triggers.is_empty());
        let before = script_before_7203();
        assert_eq!(before.base.hand_triggers.len(), 1);
        assert_eq!(before.radiant.hand_triggers.len(), 1);
    }
}
