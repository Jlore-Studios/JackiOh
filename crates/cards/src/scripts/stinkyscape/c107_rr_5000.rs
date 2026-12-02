//! SPEC §8.10 Stinkyscape 107 RR-5000 (R62, R386, R783000, R1852000, R1860005).
//! Starship Piece: its death fuses a copy into its owner's Dormant Starship. Start of turn: `buff` +N
//! Attack on itself, lasting. The declared `attackGain` is the Radiant face's.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-107";

pub fn script() -> CardScripts {
    let base = Script {
        start_of_turn: Some(hook(|ctx| {
            vec![buff(json_as(json!({
                "target": { "of": "self" },
                "attack": param(ctx, "attackGain"),
            })))]
        })),
        ..Script::default()
    };
    // Same script: the Radiant +8 is the declared `attackGain`.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::scenario;
    use crate::filler;
    use crate::stinkyscape_family as fam;

    const RR: &str = "stinkyscape-107";
    const ANCHOR: &str = "core-010"; // Rapid Replenish: Spell (§2.5).

    mod base {
        use super::*;

        #[test]
        fn r1860005_start_of_turn_gains_4_attack_lasting_and_stacking() {
            let mut s = scenario(json!({
                "p1": { "hand": [ANCHOR], "field": [RR], "library": filler(4) },
                "p2": { "hand": [ANCHOR], "library": filler(4) },
            }));
            s.expect_stats(RR, json!({ "attack": 4 }));

            s.end_turn();
            s.end_turn();
            s.expect_stats(RR, json!({ "attack": 8 }));
            s.end_turn();
            s.end_turn();
            s.expect_stats(RR, json!({ "attack": 12 }));
        }

        #[test]
        fn r1860005_the_opponent_s_turn_start_gains_nothing() {
            let mut s = scenario(json!({
                "p1": { "hand": [ANCHOR], "field": [RR], "library": filler(4) },
                "p2": { "hand": [ANCHOR], "library": filler(4) },
            }));
            s.end_turn();

            s.expect_stats(RR, json!({ "attack": 4 }));
        }

        #[test]
        fn attack_gain_reads_through_param() {
            let mut s = scenario(json!({
                "p1": { "hand": [ANCHOR], "field": [RR], "library": filler(4) },
                "p2": { "hand": [ANCHOR], "library": filler(4) },
            }));
            let gain = crate::upgrade_number(&mut s, RR, "attackGain");
            let before = s.stats(RR).attack;
            s.end_turn();
            s.end_turn();

            assert_eq!(s.stats(RR).attack, before + gain);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r1860005_radiant_start_of_turn_gains_8_attack() {
            let mut s = scenario(json!({
                "p1": { "hand": [ANCHOR], "field": [{ "def": RR, "radiant": true }], "library": filler(4) },
                "p2": { "hand": [ANCHOR], "library": filler(4) },
            }));
            s.expect_stats(RR, json!({ "attack": 8 }));

            s.end_turn();
            s.end_turn();
            s.expect_stats(RR, json!({ "attack": 16 }));
        }

        const RADIANT_ATTACK_GAIN: i32 = 8;

        /// R4334000: a launched Starship holding a Radiant copy gains the Radiant `attackGain` each turn.
        #[test]
        fn r4334000_a_starship_holding_a_radiant_copy_uses_its_radiant_number() {
            let (mut s, ship) = fam::piece_ship(
                ID,
                "s107-piece-ship",
                true,
                json!({}),
                json!({}),
            );
            assert_eq!(
                fam::shown_number(&s, &ship, "attackGain"),
                Some(RADIANT_ATTACK_GAIN)
            );
            let before = s.stats(ship.as_str()).attack;
            s.end_turn();
            s.end_turn();
            assert_eq!(s.stats(ship.as_str()).attack, before + RADIANT_ATTACK_GAIN);
        }
    }
}
