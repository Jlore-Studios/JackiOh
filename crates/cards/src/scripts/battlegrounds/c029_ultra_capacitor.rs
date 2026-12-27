//! SPEC §8.18 BG #29 Ultra Capacitor (R9249052, R9249053, R9253000, R1852003).
//! S #133's base script on both faces, `per` twice its card's: the Radiant one leaves itself out too.

use jackioh_engine::prelude::*;

pub const ID: &str = "battlegrounds-029";

pub fn script() -> CardScripts {
    let base = crate::scripts::stinkyscape::c133_ultra_capacitor::script().base;
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const PADDING: &str = "stinkyscapeplusplus-028"; // More Padding: a Starship Piece

    /// What the launched Starship has over its two pieces' own stats.
    fn gained(radiant: bool) -> (i32, i32) {
        let mut s = scenario(json!({
            "p1": {
                "field": [card_spec(ID, radiant), PADDING],
                "hand": [HIT_JOB, HIT_JOB], "mana": 20, "library": crate::filler(6),
            },
            "p2": { "library": crate::filler(6) },
        }));
        let pieces = [s.unit_at(P1, 1), s.unit_at(P1, 2)];
        let own = pieces.iter().map(|unit| s.stats(unit)).fold((0, 0), |(attack, health), view| {
            (attack + view.attack, health + view.max_health)
        });
        for piece in &pieces {
            s.play(HIT_JOB, pick::targets(pick::instance(piece)));
        }
        let ship = dormant_starship_of(s.state(), P1).expect("a Starship").id.clone();
        s.activate(ship.as_str(), json!({ "ability": STARSHIP_LAUNCH_ABILITY }));
        let view = s.stats(ship.as_str());
        (view.attack - own.0, view.max_health - own.1)
    }

    #[test]
    fn base_gains_2_2_for_the_other_piece() {
        assert_eq!(gained(false), (2, 2));
    }

    #[test]
    fn radiant_gains_4_4_for_it() {
        assert_eq!(gained(true), (4, 4));
    }
}
