//! SPEC §8.19 VG+ T-false-vacuum False Vacuum (R3869000, R453, R1855000, R317).
//! Casts a new Anomaly Found! (`cast_new`, its choices as a cast's of its own), then adds `copies` more of it to
//! hand, Radiant on the Radiant face; a full hand burns the rest. As a Terminus token of a set that ships it is in
//! `query::terminus_cards` (R3869000), the one place it is met.

use jackioh_engine::effects::{CastHow, CastNewArgs, cast_new};
use jackioh_engine::prelude::*;

use crate::scripts::stinkyscape::t_anomaly_found::ID as ANOMALY_FOUND;

pub const ID: &str = "vaingloriousplus-t-false-vacuum";

fn face(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let mut effects = vec![cast_new(CastNewArgs {
                def: ANOMALY_FOUND.into(),
                radiant: Some(radiant),
                how: CastHow::default(),
            })];
            effects.extend(
                (0..param(&*ctx, "copies"))
                    .map(|_| add_to_hand(json_as(json!({ "defId": ANOMALY_FOUND, "radiant": radiant })))),
            );
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::{ANOMALY_FOUND, ID};

    fn cast(radiant: bool, fillers: usize) -> Scenario {
        let mut hand = vec![card_spec(ID, radiant)];
        hand.extend(vec![json!(FILLER); fillers]);
        let mut s = scenario(json!({
            "p1": { "hand": hand, "mana": 10, "library": filler(10) },
            "p2": { "hand": filler(1), "library": filler(10) },
        }));
        s.state_mut().players.p1.auto_end_turn = Some(false);
        s.play(ID, json!({}));
        s
    }

    fn held(s: &Scenario) -> Vec<bool> {
        let cards = s.hand(P1).into_iter().filter(|card| card.def_id == ANOMALY_FOUND);
        cards.map(|card| card.radiant).collect()
    }

    #[test]
    fn it_casts_the_anomaly_and_adds_two_more() {
        for radiant in [false, true] {
            let s = cast(radiant, 1);
            assert_eq!(s.count(GameEventType::BoardReplaced), 1);
            assert_eq!(held(&s), [radiant; 2]);
        }
    }

    #[test]
    fn a_full_hand_burns_the_copies() {
        let s = cast(false, HAND_CAP as usize);
        assert_eq!(s.count(GameEventType::BoardReplaced), 1);
        assert!(held(&s).is_empty());
    }

    #[test]
    fn r3869000_it_is_a_terminus_card_of_the_pool() {
        crate::register_all();
        assert!(crate::query::pool_ids(&crate::query::terminus_cards()).contains(&ID.to_string()));
    }
}
