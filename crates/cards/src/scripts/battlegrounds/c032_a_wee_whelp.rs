//! SPEC §8.18 BG #32 A Wee Whelp (R9249052, R9249053, R7619000).
//! S+ #101's base script on both faces, its gain the declared `buff`.

use jackioh_engine::prelude::*;

pub const ID: &str = "battlegrounds-032";

pub fn script() -> CardScripts {
    let base = crate::scripts::stinkyscape_plus::c101_a_wee_whelp::script().base;
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    /// Its stats after a kill, then after another.
    fn grown(radiant: bool) -> [(i32, i32); 2] {
        let mut s = scenario(json!({
            "p1": { "field": [card_spec(ID, radiant)], "library": crate::filler(8) },
            "p2": { "field": ["stand-in (1) 0/1", "stand-in (1) 0/1"], "library": crate::filler(8) },
        }));
        let me = s.unit_at(P1, 1).id;
        [1, 2].map(|lane| {
            let prey = s.unit_at(P2, lane).id;
            s.attack(me.as_str(), prey.as_str());
            s.expect_in_zone(prey.as_str(), "graveyard");
            let view = s.stats(me.as_str());
            crate::next_turn_of(&mut s, P1);
            (view.attack, view.max_health)
        })
    }

    #[test]
    fn base_the_first_kill_gives_4_4() {
        assert_eq!(grown(false), [(6, 5); 2]);
    }

    #[test]
    fn radiant_the_first_kill_gives_8_8() {
        assert_eq!(grown(true), [(12, 10); 2]);
    }
}
