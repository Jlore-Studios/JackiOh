//! #76 Field of Dreams (SPEC §8.3, R31, R4, R11, R50, §10.5, §8).
//! R31: the replacement is a DISCARD of the whole hand, so the old cards land in the graveyard #72
//! Reminisce discovers from (R50); a unit-token card there ceases to exist (R11). N is the hand size AT
//! RESOLUTION: §10.5 step 4 already moved this card to `resolving`. R4's cap never bites (N ≤ HAND_CAP − 1,
//! emptied hand). `discard_random` would shift `rng_cursor` and break replay parity (§9.3, §10.7).
//! Since issue #8566 it adds one more Reminisce than the hand held (`EXTRA`), N + 1 ≤ HAND_CAP still;
//! `script_before_balance_vg_ii` adds N (R767000).

use jackioh_engine::effects::{add_to_hand, discard_hand, exile};
use jackioh_engine::prelude::*;

pub const ID: &str = "core-076";

/// R31: #72 Reminisce, by catalog id.
const REMINISCE: &str = "core-072";

/// §10.9: N goes through the read-only `zone_count` (keeps BUILD M3-T1's `state.players` grep clean).
fn hand_size_of(ctx: &EffectContext<'_>) -> i32 {
    zone_count(ctx.state, ctx.controller, OffFieldZone::Hand)
}

/// "the number of cards + 1": the Reminisces beyond the hand's count.
const EXTRA: i32 = 1;

/// The faces differ only in whether the copies are Radiant (§5.2, R74).
fn field_of_dreams(radiant: bool, extra: i32) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let count = hand_size_of(ctx) + extra;
            let mut effects = Vec::new();
            effects.push(discard_hand(json_as(json!({ "player": "self" }))));
            for _ in 0..count {
                effects.push(add_to_hand(json_as(json!({ "defId": REMINISCE, "radiant": radiant }))));
            }
            // "exile this": leaves from `resolving`, never reaching the graveyard.
            effects.push(exile(json_as(json!({ "target": { "of": "self" } }))));
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: field_of_dreams(false, EXTRA),
        radiant: field_of_dreams(true, EXTRA),
    }
}

/// R767000: through issue #8566, as many Reminisces as the hand held.
pub fn script_before_balance_vg_ii() -> CardScripts {
    CardScripts {
        base: field_of_dreams(false, 0),
        radiant: field_of_dreams(true, 0),
    }
}

// #76: BUILD M4-T4.
#[cfg(test)]
mod tests {
    use crate::testing::*;

    const FIELD_OF_DREAMS: &str = "core-076";
    const REMINISCE: &str = "core-072";

    const FILLER: [&str; 4] = ["core-001", "core-002", "core-003", "core-004"];
    const NINE: [&str; 9] = [
        "core-001", "core-002", "core-003", "core-004", "core-005", "core-006", "core-007", "core-008", "core-009",
    ];

    /// A unit on each side and a library, so no turn auto-ends (R82).
    fn keep_busy() -> Value {
        json!({ "field": ["core-019"], "library": ["core-008", "core-008"] })
    }

    fn busy_with_hand(hand: Value) -> Value {
        let mut side = keep_busy();
        side["hand"] = hand;
        side
    }

    fn setup(opts: Value) -> Scenario {
        scenario(opts)
    }

    fn hand_of(first: Value, rest: &[&str]) -> Value {
        let mut hand = vec![first];
        hand.extend(rest.iter().map(|id| json!(id)));
        Value::Array(hand)
    }

    fn sorted(ids: &[&str]) -> Vec<String> {
        let mut ids: Vec<String> = ids.iter().map(|id| id.to_string()).collect();
        ids.sort();
        ids
    }

    fn sorted_owned(mut ids: Vec<String>) -> Vec<String> {
        ids.sort();
        ids
    }

    /// Costs (0) and its play spends none of 5 mana.
    fn spends_0(radiant: bool) {
        assert_eq!(crate::card_def(FIELD_OF_DREAMS).cost, CardCost::Fixed(0));
        let mut p1 = busy_with_hand(hand_of(json!(card_spec(FIELD_OF_DREAMS, radiant)), &FILLER));
        p1["mana"] = json!(5);
        let mut s = setup(json!({ "p1": p1, "p2": keep_busy() }));
        s.play(FIELD_OF_DREAMS, json!({}));
        s.expect_mana(P1, 5);
    }

    mod field_of_dreams_base {
        use super::*;

        #[test]
        fn costs_0_and_a_play_spends_nothing() {
            spends_0(false);
        }

        #[test]
        fn r31_replaces_a_hand_of_n_with_n_plus_1_reminisce_and_puts_the_replaced_cards_in_the_graveyard() {
            let mut s = setup(json!({
                "p1": busy_with_hand(hand_of(json!(FIELD_OF_DREAMS), &FILLER)),
                "p2": keep_busy(),
            }));

            s.play(FIELD_OF_DREAMS, json!({}));

            // N = 4: Field of Dreams never counts itself (§10.5 step 4); one more since #8566.
            assert_eq!(def_ids(&s.pile(P1, "hand")), [REMINISCE; 5]);
            assert_eq!(sorted_owned(def_ids(&s.pile(P1, "graveyard"))), sorted(&FILLER));
        }

        #[test]
        fn r31_the_new_reminisce_are_not_radiant_on_the_base_face() {
            let mut s = setup(json!({
                "p1": busy_with_hand(hand_of(json!(FIELD_OF_DREAMS), &FILLER)),
                "p2": keep_busy(),
            }));

            s.play(FIELD_OF_DREAMS, json!({}));

            let radiant: Vec<bool> = s.pile(P1, "hand").into_iter().map(|card| card.radiant).collect();
            assert_eq!(radiant, [false; 5]);
        }

        #[test]
        fn exiles_itself_rather_than_going_to_the_graveyard() {
            let mut s = setup(json!({
                "p1": busy_with_hand(hand_of(json!(FIELD_OF_DREAMS), &FILLER)),
                "p2": keep_busy(),
            }));
            let self_ = s.card(FIELD_OF_DREAMS).clone();

            s.play(FIELD_OF_DREAMS, json!({}));

            s.expect_in_zone(&self_, "exile");
            assert!(!def_ids(&s.pile(P1, "graveyard")).contains(&FIELD_OF_DREAMS.to_string()));
            // Order: discarded, replaced, then exiled.
            s.expect_events(json!(["cardPlayed", "discarded", "enteredGraveyard", "exiled"]));
        }

        #[test]
        fn n_0_an_empty_hand_gets_one_reminisce_and_field_of_dreams_is_still_exiled() {
            let mut s = setup(json!({
                "p1": busy_with_hand(json!([FIELD_OF_DREAMS])),
                "p2": keep_busy(),
            }));
            let self_ = s.card(FIELD_OF_DREAMS).clone();

            s.play(FIELD_OF_DREAMS, json!({}));

            assert_eq!(def_ids(&s.pile(P1, "hand")), [REMINISCE]);
            assert!(def_ids(&s.pile(P1, "graveyard")).is_empty());
            s.expect_in_zone(&self_, "exile");
        }

        #[test]
        fn r4_a_full_hand_of_10_becomes_10_reminisce_and_nothing_is_burned() {
            let mut s = setup(json!({
                "p1": busy_with_hand(hand_of(json!(FIELD_OF_DREAMS), &NINE)),
                "p2": keep_busy(),
            }));

            s.play(FIELD_OF_DREAMS, json!({}));

            // The cap never bites: the copies arrive into an emptied hand.
            assert_eq!(def_ids(&s.pile(P1, "hand")), vec![REMINISCE; 10]);
            assert_eq!(sorted_owned(def_ids(&s.pile(P1, "graveyard"))), sorted(&NINE));
        }
    }

    mod field_of_dreams_radiant {
        use super::*;

        #[test]
        fn costs_0_and_a_play_spends_nothing() {
            spends_0(true);
        }

        #[test]
        fn gives_radiant_reminisce_and_still_buries_the_replaced_hand_r31() {
            let mut s = setup(json!({
                "p1": busy_with_hand(hand_of(json!(card_spec(FIELD_OF_DREAMS, true)), &FILLER)),
                "p2": keep_busy(),
            }));

            s.play(FIELD_OF_DREAMS, json!({}));

            let hand = s.pile(P1, "hand");
            let ids: Vec<&str> = hand.iter().map(|card| card.def_id.as_str()).collect();
            assert_eq!(ids, [REMINISCE; 5]);
            // §5.2, R74: "Radiant Reminisce" is the radiant flag on each copy and nothing else.
            let radiant: Vec<bool> = hand.iter().map(|card| card.radiant).collect();
            assert_eq!(radiant, [true; 5]);
            assert_eq!(sorted_owned(def_ids(&s.pile(P1, "graveyard"))), sorted(&FILLER));
        }

        #[test]
        fn radiant_still_exiles_itself_and_n_0_creates_one() {
            let mut s = setup(json!({
                "p1": busy_with_hand(json!([card_spec(FIELD_OF_DREAMS, true)])),
                "p2": keep_busy(),
            }));
            let self_ = s.card(FIELD_OF_DREAMS).clone();

            s.play(FIELD_OF_DREAMS, json!({}));

            assert_eq!(def_ids(&s.pile(P1, "hand")), [REMINISCE]);
            assert!(s.pile(P1, "hand")[0].radiant);
            s.expect_in_zone(&self_, "exile");
        }
    }

    #[test]
    fn r767000_kept_before_balance_vg_ii_it_gives_as_many_as_the_hand_held() {
        crate::under_kept(FIELD_OF_DREAMS, super::script_before_balance_vg_ii(), || {
            let mut s = setup(json!({
                "p1": busy_with_hand(hand_of(json!(FIELD_OF_DREAMS), &FILLER)),
                "p2": keep_busy(),
            }));
            s.play(FIELD_OF_DREAMS, json!({}));
            assert_eq!(def_ids(&s.pile(P1, "hand")), [REMINISCE; 4]);
        });
    }
}
