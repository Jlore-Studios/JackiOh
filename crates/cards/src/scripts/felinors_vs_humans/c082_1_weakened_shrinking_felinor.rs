//! SPEC §7 FvH #82.1 Weakened Shrinking Felinor (R6510008, R5888002, R78, R64, R5260000;
//! M #94's R1181, R1828003).
//! FvH #82 The Last Meow's token: M #94 Shrinking Felinor's script on an 8/8 (Radiant 13/13) body. Its Death
//! summons a base M #94 Shrinking Felinor whose base stats are this one's less the declared shrink.

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-082-1";

pub fn script() -> CardScripts {
    crate::scripts::meditative::c094_shrinking_felinor::script()
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const SHRINKING_FELINOR: &str = "meditative-094";

    /// A Weakened Shrinking Felinor of p1's destroyed: the Shrinking Felinor its Death summoned.
    fn felled(radiant: bool) -> CardInstance {
        let mut s = scenario(json!({
            "p1": { "hand": [HIT_JOB], "mana": 10, "field": [{ "def": ID, "radiant": radiant }], "library": filler(4) },
            "p2": { "hand": [FILLER], "library": filler(4) },
        }));
        let me = s.card(ID).clone();
        s.play(HIT_JOB, json!({ "targets": pick::instance(&me) }));
        s.expect_in_zone(me.id.as_str(), "gone"); // A token leaves play for good.
        s.state().players[P1]
            .units
            .iter()
            .flatten()
            .flatten()
            .find(|card| card.def_id == SHRINKING_FELINOR)
            .cloned()
            .expect("its Death summons a Shrinking Felinor")
    }

    mod base {
        use super::*;

        #[test]
        fn r6510008_its_death_summons_a_5_5_shrinking_felinor() {
            let next = felled(false);
            assert!(!next.radiant);
            assert_eq!(next.stats_override, Some(AttackHealth { attack: 5, health: 5 }));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r6510008_its_death_summons_a_base_10_10_shrinking_felinor() {
            let next = felled(true);
            assert!(!next.radiant, "R1828003: a base body");
            assert_eq!(
                next.stats_override,
                Some(AttackHealth {
                    attack: 10,
                    health: 10
                })
            );
        }
    }
}
