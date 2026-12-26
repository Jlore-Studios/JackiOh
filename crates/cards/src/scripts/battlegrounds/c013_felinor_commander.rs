//! SPEC §8.18 BG #13 Felinor Commander (R9249052, R9249053, R9249054, R9249020, R1136000).
//! FvH #70's aura, itself included, with its fill at the start of combat, a skirmish's start of turn
//! (R9249020): Felinor Tokens for random Felinors, on their base face from either.

use jackioh_engine::prelude::*;

pub const ID: &str = "battlegrounds-013";

const FELINOR_TOKEN: &str = "core-t-felinor";

pub fn script() -> CardScripts {
    let original = crate::scripts::felinors_vs_humans::c070_felinor_commander::script().base;
    let base = Script {
        cry: None,
        start_of_turn: Some(hook(|_ctx| vec![fill_board(json_as(json!({ "defId": FELINOR_TOKEN })))])),
        ..original
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::{FELINOR_TOKEN, ID};
    use crate::testing::*;

    fn opened(radiant: bool, own: i32, token: i32) {
        let mut s = scenario(json!({
            "p1": { "field": [card_spec(ID, radiant)], "library": crate::filler(6) },
            "p2": { "library": crate::filler(6) },
        }));
        crate::next_turn_of(&mut s, P1);
        let units = units_of(&s, P1);
        assert_eq!(units.len(), 5);
        assert_eq!(s.stats(&units[0]).attack, own);
        for unit in &units[1..] {
            assert_eq!((unit.def_id.as_str(), unit.radiant), (FELINOR_TOKEN, false));
            assert_eq!(s.stats(unit).attack, token);
        }
    }

    #[test]
    fn base_fills_the_board_and_lifts_every_felinor_by_2() {
        opened(false, 9, 3);
    }

    #[test]
    fn radiant_lifts_them_by_4() {
        opened(true, 18, 5);
    }
}
