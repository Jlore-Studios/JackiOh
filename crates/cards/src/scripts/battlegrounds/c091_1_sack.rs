//! SPEC §8.18 BG #91.1 Sack (R9249052, R9249053, R9966002, R5347000).
//! S #135.1 without Can't Defend.

use jackioh_engine::effects::summon_held_beneath;
use jackioh_engine::prelude::*;

pub const ID: &str = "battlegrounds-091-1";

pub fn script() -> CardScripts {
    let base = Script {
        death: Some(hook(|_ctx| vec![summon_held_beneath()])),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::battlegrounds_traps::stage::*;
    use crate::testing::*;

    #[test]
    fn base_and_radiant_leave_nothing_when_nothing_is_in_it() {
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "active": "p2",
                "p1": { "field": [card_spec(ID, radiant)], "library": crate::filler(4) },
                "p2": { "field": ["stand-in (1) 9/9"], "library": crate::filler(4) },
            }));
            strike(&mut s, 1, 1);
            assert!(units_of(&s, P1).is_empty());
        }
    }
}
