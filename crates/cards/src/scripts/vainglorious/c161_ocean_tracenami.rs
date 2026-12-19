//! SPEC §8.16 VG #161 Ocean Tracenami (R7778004, R7778003, R31, R8389000, R767000).
//! The Cry discards its controller's hand (R31), then fills it to its hand size (`hand_cap_of`) with cards of
//! the Traces pool (`query::traces`), each drawn uniformly by the match rng on its own, so repeats come at once
//! (R8389000); the Radiant face's are Radiant. `script_before_balance_vg_i` keeps the Cry before issue #8389:
//! as many Traces as the hand held, drawn unique (R3563000), none for an empty hand.

use jackioh_engine::prelude::*;
use jackioh_engine::query::zone_count;
use jackioh_engine::zones::OffFieldZone;

pub const ID: &str = "vainglorious-161";

fn tracenami(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let pool = crate::query::query_whole(&crate::query::traces());
            if pool.is_empty() {
                return vec![discard_hand(json_as(json!({})))];
            }
            let room = hand_cap_of(&*ctx.state, ctx.controller).max(0);
            let mut effects = vec![discard_hand(json_as(json!({})))];
            for _ in 0..room {
                let pick = ctx.sink.rng.int(pool.len() as i32) as usize;
                effects.push(add_to_hand(json_as(json!({ "defId": pool[pick].id, "radiant": radiant }))));
            }
            effects
        })),
        ..Script::default()
    }
}

fn tracenami_before_balance_vg_i(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let held = zone_count(ctx.state, ctx.controller, OffFieldZone::Hand);
            if held == 0 {
                return Vec::new();
            }
            vec![
                discard_hand(json_as(json!({}))),
                add_random_from_catalog(json_as(json!({
                    "query": crate::query::traces(),
                    "count": held,
                    "radiant": radiant,
                }))),
            ]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: tracenami(false),
        radiant: tracenami(true),
    }
}

/// R767000: before Vainglorious Balance Changes I (issue #8389).
pub fn script_before_balance_vg_i() -> CardScripts {
    CardScripts {
        base: tracenami_before_balance_vg_i(false),
        radiant: tracenami_before_balance_vg_i(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    fn played(radiant: bool, hand: Value, seed: &str) -> Scenario {
        let mut cards = vec![card_spec(ID, radiant)];
        cards.extend(hand.as_array().cloned().unwrap_or_default());
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": cards, "library": filler(4), "mana": 10 },
            "p2": idle(),
        }));
        s.play(ID, json!({ "zone": 1 }));
        s
    }

    #[test]
    fn r8389000_the_hand_is_discarded_and_filled_with_traces() {
        for radiant in [false, true] {
            let s = played(radiant, json!([FILLER, FILLER, MANA_WELL]), "tracenami");
            assert_eq!(s.pile(P1, "graveyard").len(), 3, "radiant {radiant}");
            let hand = s.hand(P1);
            assert_eq!(hand.len() as i32, jackioh_engine::config::HAND_CAP, "radiant {radiant}: a full hand");
            for card in nonempty(hand.clone(), "the Traces") {
                assert!(card_def(&card.def_id).tags.contains(&Tag::Trace), "{}", card.def_id);
                assert_eq!(card.radiant, radiant);
            }
        }
    }

    #[test]
    fn r8389000_an_empty_hand_is_filled_too() {
        let s = played(false, json!([]), "tracenami-empty");
        assert_eq!(s.hand(P1).len() as i32, jackioh_engine::config::HAND_CAP);
    }

    #[test]
    fn r7778004_kept_before_balance_vg_i_the_hand_is_replaced_card_for_card() {
        crate::under_kept(ID, super::script_before_balance_vg_i(), || {
            for radiant in [false, true] {
                let s = played(radiant, json!([FILLER, FILLER, MANA_WELL]), "tracenami-kept");
                assert_eq!(s.pile(P1, "graveyard").len(), 3, "radiant {radiant}");
                for card in nonempty(s.hand(P1), "the Traces") {
                    assert!(card_def(&card.def_id).tags.contains(&Tag::Trace), "{}", card.def_id);
                    assert_eq!(card.radiant, radiant);
                }
                assert_eq!(s.hand(P1).len(), 3, "radiant {radiant}: as many as the hand held");
            }
        });
    }

    #[test]
    fn r7778004_kept_before_balance_vg_i_an_empty_hand_gains_no_trace() {
        crate::under_kept(ID, super::script_before_balance_vg_i(), || {
            let s = played(false, json!([]), "tracenami-kept-empty");
            assert!(s.hand(P1).is_empty());
        });
    }

    #[test]
    fn r8389000_a_full_hand_of_traces_holds_repeats() {
        let pool = crate::query::query_whole(&crate::query::traces()).len();
        let s = played(false, json!([FILLER]), "tracenami-repeats");
        let mut ids: Vec<String> = s.hand(P1).iter().map(|card| card.def_id.clone()).collect();
        ids.sort();
        ids.dedup();
        assert!(ids.len() <= pool, "{ids:?}");
        assert!(ids.len() < jackioh_engine::config::HAND_CAP as usize, "a pool of {pool} repeats in a hand of ten");
    }
}
