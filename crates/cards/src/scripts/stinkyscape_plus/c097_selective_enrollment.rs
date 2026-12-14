//! S+ #97 Selective Enrollment (SPEC §8.12 row 97; R1, R766, R767000, R1563000, R1748003, R2657002, R3538001,
//! R7203010, R4353021). Cry (R1): add Radiant S-tier cards (Radiant A-tier when no S card exists, R3538001)
//! until the hand is full; the Radiant face's cards cost (2) less (`costMod`, R1748003). Since #7203 it
//! Overloads (`mana`) as it resolves, a next-refresh modifier on its own side (R7203010, R4353021), and has
//! no Float; `script_before_7203` keeps "Float reduces cost" as S #35 Drone Core IX's (R1563000): a hand
//! trigger on its owner's Float, never in the deck (R2657002), a `costMod` kept until a graveyard or exile
//! (R766). `script_v0_6_6h` replays the older card, without Float (R767000).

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

/// One face. `float`: whether the hand trigger of "Float reduces cost" is printed; `overload`: whether the
/// Cry Overloads (`mana`).
fn face(radiant: bool, float: bool, overload: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let tier = tier_or(CardTier::S, CardTier::A);
            let mut effects = Vec::new();
            let room = room_in(ctx.state, ctx.controller, OffFieldZone::Hand);
            if room > 0 {
                let mut args = json!({
                    "query": { "tier": tier },
                    "count": room,
                    "radiant": true,
                });
                if radiant {
                    args["costMod"] = json!(-DISCOUNT);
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
        base: face(false, false, true),
        radiant: face(true, false, true),
    }
}

/// R767000: before #7203 it had "Float reduces cost" and no Overload.
pub fn script_before_7203() -> CardScripts {
    CardScripts {
        base: face(false, true, false),
        radiant: face(true, true, false),
    }
}

/// R767000: through v0.6.6h it had no Float.
pub fn script_v0_6_6h() -> CardScripts {
    CardScripts {
        base: face(false, false, false),
        radiant: face(true, false, false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    use crate::stinkyscape_family as fam;

    /// R7203003: (3) since #7203.
    const PRINTED: i32 = 3;
    /// R7203010: its printed Overload (2).
    const OVERLOAD: i32 = 2;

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
                "hand": [{ "def": ID, "radiant": radiant }, FILLER],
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

    #[test]
    fn r3538001_base_fills_with_radiant_s_tier_else_a_tier() {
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
    }

    #[test]
    fn r3538001_radiant_cards_cost_two_less() {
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
    }

    #[test]
    fn r7203010_both_faces_overload_2_and_have_no_float() {
        crate::register_all();
        for radiant in [false, true] {
            register_win_rates(table(vec![(FILLER, 800, 1000), ("core-008", 550, 1000)]));
            let mut s = board(radiant, "selective-enrollment-overload");
            s.play(ID, json!({}));
            assert_eq!(s.state().players.p1.mana.next_turn_mod, -OVERLOAD, "radiant {radiant}");
            assert_eq!(s.state().players.p2.mana.next_turn_mod, 0, "radiant {radiant}: its own side");
            clear_overrides();
        }
        let current = script();
        assert!(current.base.hand_triggers.is_empty() && current.radiant.hand_triggers.is_empty());
    }

    /// R1563000, R2657002, R767000: the kept script's Float makes it cost two less in hand, never in the deck.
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
