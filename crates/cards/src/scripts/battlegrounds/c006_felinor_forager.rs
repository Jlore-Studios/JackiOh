//! SPEC §8.18 BG #6 Felinor Forager (R9249052, R9249053, R9251005, R4).
//! FvH #65 with one known Fruit. A combat's hand lasts no longer than it does (R9249005): the shop's Grape is
//! the entry's rule, and the Death shows it being found.

use jackioh_engine::prelude::*;

pub const ID: &str = "battlegrounds-006";

const NORMAL_GRAPE: &str = "classicplus-065-2";

pub fn script() -> CardScripts {
    let base = Script {
        death: Some(hook(|ctx| {
            let grapes = param(&*ctx, "grapes");
            (0..grapes).map(|_| add_to_hand(json_as(json!({ "defId": NORMAL_GRAPE })))).collect()
        })),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::{ID, NORMAL_GRAPE};
    use crate::testing::*;

    fn found(radiant: bool) -> Vec<String> {
        let mut s = scenario(json!({
            "p1": { "field": [card_spec(ID, radiant)], "hand": [HIT_JOB], "mana": 10, "library": crate::filler(4) },
            "p2": { "library": crate::filler(4) },
        }));
        let me = s.unit_at(P1, 1);
        s.play(HIT_JOB, pick::targets(pick::instance(&me)));
        s.expect_in_zone(&me, "graveyard");
        s.hand(P1).into_iter().map(|card| card.def_id).collect()
    }

    #[test]
    fn base_death_adds_one_normal_grape() {
        assert_eq!(found(false), [NORMAL_GRAPE]);
    }

    #[test]
    fn radiant_death_adds_two() {
        assert_eq!(found(true), [NORMAL_GRAPE, NORMAL_GRAPE]);
    }
}
