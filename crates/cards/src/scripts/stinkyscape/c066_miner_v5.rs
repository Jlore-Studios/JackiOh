//! Stinkyscape #66 Miner mk5 (SPEC §8.10 row 66, R4285001, R1086, R1751000, R1852001, R1852000, R1840001,
//! R5680001, R77, R102, R482, R1872000, R384, R1840002, R2250000, R5382003, R10343012, R767000). Lucky 2 is catalog
//! data. `script_before_5382` keeps Activate 5 with no Lucky.

use crate::scripts::series::gathering;
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-066";

/// Three uses a turn (R384), a Resource each, until #10343.
const USES_BEFORE_10343: i32 = 3;

/// Five uses a turn, through v0.7.0.
const USES_BEFORE_5382: i32 = 5;

pub fn script() -> CardScripts {
    gathering::miner()
}

/// R767000: before #10343, a Resource a use.
pub fn script_before_10343() -> CardScripts {
    gathering::miner_before_10343(USES_BEFORE_10343)
}

pub fn script_before_5382() -> CardScripts {
    gathering::miner_before_5382(USES_BEFORE_5382)
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::stinkyscape_family as fam;

    const GAINED: usize = 3;

    #[test]
    fn r1872000_r2250000_r10343012_its_activate_gains_3_random_resources_into_the_hand() {
        fam::miner_gains(ID, "s066", GAINED);
    }

    #[test]
    fn r1840001_r2250000_into_a_full_hand_the_resource_burns() {
        fam::miner_burns_when_full(ID, "s066");
    }

    #[test]
    fn r384_r10343012_one_use_a_turn_then_refused_and_again_next_turn() {
        fam::miner_uses_limit(ID, "s066", 1, GAINED);
    }

    #[test]
    fn r384_r5382003_r767000_the_kept_script_has_3_uses_a_turn_one_resource_each() {
        crate::under_kept(ID, super::script_before_10343(), || {
            fam::miner_uses_limit(ID, "s066", super::USES_BEFORE_10343, 1);
        });
    }

    #[test]
    fn r1086_r1872000_equipped_onto_a_unit_the_host_takes_the_activate() {
        fam::miner_equip(ID, "s066", GAINED);
    }

    #[test]
    fn r5382003_its_lucky_keeps_the_rarer_resource() {
        fam::miner_lucky_keeps_the_rarer(ID, "s066", super::script_before_5382);
    }

    #[test]
    fn radiant_the_resources_are_radiant() {
        fam::miner_radiant_gain(ID, "s066", GAINED);
    }
}
