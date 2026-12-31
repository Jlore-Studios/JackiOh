//! Stinkyscape #64 Miner mk3 (SPEC §8.10 row 64, R4285001, R1086, R1751000, R1852001, R1852000, R1840001,
//! R5680001, R77, R102, R482, R1872000, R384, R1840002, R2250000, R5382003, R767000). Lucky 1 is catalog
//! data. `script_before_5382` keeps Activate 2 with no Lucky.

use crate::scripts::series::miner;
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-064";

/// One use a turn (R384).
const USES: i32 = 1;

/// Two uses a turn, through v0.7.0.
const USES_BEFORE_5382: i32 = 2;

pub fn script() -> CardScripts {
    miner::script(USES)
}

pub fn script_before_5382() -> CardScripts {
    miner::script_before_5382(USES_BEFORE_5382)
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::stinkyscape_family as fam;

    #[test]
    fn r1872000_r2250000_its_activate_gains_one_random_resource_into_the_hand() {
        fam::miner_gains(ID, "s064", 1);
    }

    #[test]
    fn r1840001_r2250000_into_a_full_hand_the_resource_burns() {
        fam::miner_burns_when_full(ID, "s064");
    }

    #[test]
    fn r384_r5382003_1_use_a_turn_then_refused_and_again_next_turn() {
        fam::miner_uses_limit(ID, "s064", super::USES, 1);
    }

    #[test]
    fn r1086_r1872000_equipped_onto_a_unit_the_host_takes_the_activate() {
        fam::miner_equip(ID, "s064", 1);
    }

    #[test]
    fn r5382003_its_lucky_keeps_the_rarer_resource() {
        fam::miner_lucky_keeps_the_rarer(ID, "s064", super::script_before_5382);
    }

    #[test]
    fn radiant_the_resource_is_radiant() {
        fam::miner_radiant_gain(ID, "s064", 1);
    }
}
