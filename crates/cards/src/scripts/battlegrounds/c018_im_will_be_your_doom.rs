//! SPEC §8.18 BG #18 I'M WILL BE YOUR DOOM (R9249052, R9249053, R9249020, R360).
//! M #70's Cry at the start of combat, a skirmish's start of turn. A side with no open zone gets none.

use jackioh_engine::prelude::*;

pub const ID: &str = "battlegrounds-018";

pub fn script() -> CardScripts {
    let original = crate::scripts::meditative::c070_im_will_be_your_doom::script();
    let opening = |face: Script| Script {
        start_of_turn: face.cry.clone(),
        cry: None,
        ..face
    };
    CardScripts {
        base: opening(original.base),
        radiant: opening(original.radiant),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const READY: &str = "meditative-070-1"; // Ready… I'm

    fn summoned(radiant: bool) -> [Vec<bool>; 2] {
        let mut s = scenario(json!({
            "p1": { "field": [card_spec(ID, radiant)], "library": crate::filler(6) },
            "p2": { "library": crate::filler(6) },
        }));
        crate::next_turn_of(&mut s, P1);
        [P1, P2].map(|player| {
            let units = units_of(&s, player);
            units.iter().filter(|unit| unit.def_id == READY).map(|unit| unit.radiant).collect()
        })
    }

    #[test]
    fn base_summons_one_for_the_opponent() {
        assert_eq!(summoned(false), [vec![], vec![false]]);
    }

    #[test]
    fn radiant_summons_a_radiant_one_for_you_too() {
        assert_eq!(summoned(true), [vec![true], vec![false]]);
    }
}
