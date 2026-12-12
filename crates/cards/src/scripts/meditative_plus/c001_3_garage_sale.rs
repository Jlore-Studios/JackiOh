//! Meditative+ #1.3 Garage Sale (SPEC §8.9 row 1.3, §7, R1178002, R1563003, R11, §2.4, R749).
//! Each round adds as many Coins as the hand has room for (hand size, §6.3, less cards held; this Spell
//! is out of the hand), then discards the whole hand: a Coin is a Spell token, so it reaches the
//! graveyard (R11 spares only a unit-token card). Numbers are read as the hook runs, so round two refills.
//! R5720000: Bob's Plan adds it after S++ #39 Coda Aeterna, whose Death wins on an empty hand.
//! R386: its rounds are the Radiant face's number, read through `param`.

use jackioh_engine::effects::discard_hand;
use jackioh_engine::prelude::*;

pub const ID: &str = "meditativeplus-001-3";

const COIN: &str = "core-t-coin";

fn garage_sale() -> Script {
    Script {
        cry: Some(hook(|ctx| {
            let cap = hand_cap_of(ctx.state, ctx.controller);
            let mut held = zone_count(ctx.state, ctx.controller, OffFieldZone::Hand);
            let mut effects = Vec::new();
            for _ in 0..param(&*ctx, "rounds").max(1) {
                effects.extend((held..cap).map(|_| add_to_hand(json_as(json!({ "defId": COIN })))));
                effects.push(discard_hand(json_as(json!({ "player": "self" }))));
                held = 0;
            }
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    let base = garage_sale();
    // Same script: the Radiant extra round is its declared `rounds`.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    fn sale(radiant: bool, hand_extra: usize) -> Scenario {
        crate::register_all();
        let mut hand = vec![json!({ "def": ID, "radiant": radiant })];
        hand.extend(std::iter::repeat_n(json!(FILLER), hand_extra));
        scenario(json!({
            "seed": "garage-sale",
            "p1": { "hand": hand, "library": [FILLER, FILLER, FILLER] },
            "p2": { "hand": [FILLER], "library": [FILLER, FILLER, FILLER] },
        }))
    }

    fn graveyard(s: &Scenario, def: &str) -> usize {
        s.pile(P1, "graveyard").iter().filter(|card| card.def_id == def).count()
    }

    mod base {
        use super::*;

        #[test]
        fn r1563003_fills_the_hand_with_coins_then_discards_it_all_to_the_graveyard() {
            let mut s = sale(false, 3);
            let cap = hand_cap_of(s.state(), P1) as usize;
            s.play(ID, json!({}));
            assert!(s.hand(P1).is_empty());
            assert_eq!(graveyard(&s, COIN), cap - 3, "a Coin for each free place in the hand");
            assert_eq!(graveyard(&s, FILLER), 3);
            assert_eq!(graveyard(&s, ID), 1);
        }

        #[test]
        fn r1563003_a_hand_at_its_size_takes_no_coin_and_is_discarded() {
            crate::register_all();
            let cap = HAND_CAP as usize;
            let mut s = sale(false, cap - 1);
            let extra = s.card(FILLER).clone();
            s.state_mut().players.p1.hand.push(extra);
            s.play(ID, json!({}));
            assert_eq!(graveyard(&s, COIN), 0);
            assert!(s.hand(P1).is_empty());
        }

    }

    mod radiant {
        use super::*;

        #[test]
        fn r1563003_two_rounds_the_second_fills_the_emptied_hand() {
            let mut s = sale(true, 3);
            let cap = hand_cap_of(s.state(), P1) as usize;
            s.play(ID, json!({}));
            assert!(s.hand(P1).is_empty());
            assert_eq!(graveyard(&s, COIN), (cap - 3) + cap);
            assert_eq!(graveyard(&s, FILLER), 3);
        }

        #[test]
        fn r749_r386_rounds_is_the_radiant_face_s_number_and_reads_through_param() {
            let mut s = sale(true, 0);
            let cap = hand_cap_of(s.state(), P1) as usize;
            step_param(s.card_mut(ID), "rounds", 1);
            s.play(ID, json!({}));
            assert_eq!(graveyard(&s, COIN), 3 * cap);
        }
    }
}
