//! SPEC §8.16 VG #50 Conjure Drakes (R5865100, R5865750, R1143, R386, R4).
//! `set_hand_cap` (Meditative #79's) to the declared `size`, never below the hand size its caster has
//! already (R5865750), then one `add_to_hand` of each of VG #45 to #48 in order (VG2), a full hand burning
//! the rest (R4). The Radiant face adds them Radiant.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-050";

/// VG #45 Twilight, #46 Midnight, #47 Sunrise and #48 Midday Drake, the four the list's braces name.
pub const DRAKES: [&str; 4] = ["vainglorious-045", "vainglorious-046", "vainglorious-047", "vainglorious-048"];

fn conjure(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            // R5865750: "increase to" never lowers a larger hand size.
            let size = param(&*ctx, "size").max(hand_cap_of(&*ctx.state, ctx.controller));
            let mut effects = vec![set_hand_cap(json_as(json!({ "cap": size })))];
            for drake in DRAKES {
                effects.push(add_to_hand(json_as(json!({ "defId": drake, "radiant": radiant }))));
            }
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts { base: conjure(false), radiant: conjure(true) }
}

#[cfg(test)]
mod tests {
    use super::{DRAKES, ID};
    use crate::testing::*;

    fn conjure(radiant: bool, held: usize) -> Scenario {
        let mut hand = vec![json!({ "def": ID, "radiant": radiant })];
        hand.extend(vec![json!(FILLER); held]);
        scenario(json!({
            "p1": { "hand": hand, "mana": 10 },
            "p2": { "hand": [FILLER] },
        }))
    }

    fn drakes_in_hand(s: &Scenario) -> Vec<CardInstance> {
        s.hand(P1).into_iter().filter(|card| DRAKES.contains(&card.def_id.as_str())).collect()
    }

    fn adds_each_drake(radiant: bool) {
        let mut s = conjure(radiant, 1);
        s.play(ID, json!({}));
        assert_eq!(hand_cap_of(s.state(), P1), 12);
        let drakes = drakes_in_hand(&s);
        let ids: Vec<&str> = drakes.iter().map(|card| card.def_id.as_str()).collect();
        assert_eq!(ids, DRAKES.to_vec(), "radiant {radiant}: one of each Drake, in order");
        assert!(drakes.iter().all(|card| card.radiant == radiant));
    }

    #[test]
    fn r5865750_a_larger_hand_size_is_kept() {
        let mut s = conjure(false, 1);
        s.state_mut().players[P1].hand_cap = Some(HAND_CAP_MAX);
        s.play(ID, json!({}));
        assert_eq!(hand_cap_of(s.state(), P1), HAND_CAP_MAX);
        assert_eq!(drakes_in_hand(&s).len(), DRAKES.len());
    }

    mod base {
        use super::*;

        #[test]
        fn sets_the_hand_size_to_12_and_adds_one_of_each_drake() {
            adds_each_drake(false);
        }

        #[test]
        fn the_twelve_card_hand_holds_all_four_drakes_past_ten() {
            // Eight held, four Drakes added: twelve, past the old size of 10.
            let mut s = conjure(false, 8);
            s.play(ID, json!({}));
            assert_eq!(s.hand(P1).len(), 12);
            assert_eq!(drakes_in_hand(&s).len(), DRAKES.len());
        }

        #[test]
        fn a_hand_full_at_12_burns_the_drakes_past_it() {
            let mut s = conjure(false, 9);
            s.play(ID, json!({}));
            assert_eq!(s.hand(P1).len(), 12);
            assert_eq!(drakes_in_hand(&s).len(), 3);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn sets_the_hand_size_to_12_and_adds_one_of_each_radiant_drake() {
            adds_each_drake(true);
        }
    }
}
