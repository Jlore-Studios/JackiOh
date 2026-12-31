//! SPEC §8.16 VG #166 Roll Lock: Support (R5865100, R7779000; §6.3, R64, §2.4, R4, R10343010, R767000).
//! VG #163's script over this Roll Lock's row of `query::ROLL_LOCKS`.

use jackioh_engine::prelude::*;

use super::c163_roll_lock_top::{roll_lock_scripts, roll_lock_scripts_before_10343};

pub const ID: &str = "vainglorious-166";

pub fn script() -> CardScripts {
    roll_lock_scripts(ID)
}

/// R767000: before #10343, all six Units added.
pub fn script_before_10343() -> CardScripts {
    roll_lock_scripts_before_10343(ID)
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::scripts::vainglorious::c163_roll_lock_top::proof::*;

    #[test]
    fn r767000_r10343010_the_kept_script_adds_all_six() {
        the_kept_script_adds_its_six(ID, super::script_before_10343());
    }

    mod base {
        use super::*;

        #[test]
        fn r7779000_r10343010_summons_its_losers_and_adds_three_of_its_six() {
            summons_its_losers_and_adds_three_of_its_six(ID, false);
        }

        #[test]
        fn r7779000_a_full_hand_burns_the_rest() {
            a_full_hand_burns_the_rest(ID, false);
        }

        #[test]
        fn r7779000_a_full_board_summons_nothing() {
            a_full_board_summons_nothing(ID, false);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r7779000_r10343010_summons_its_radiant_losers_and_adds_three_of_its_six_radiant() {
            summons_its_losers_and_adds_three_of_its_six(ID, true);
        }

        #[test]
        fn r7779000_a_full_hand_burns_the_rest() {
            a_full_hand_burns_the_rest(ID, true);
        }

        #[test]
        fn r7779000_a_full_board_summons_nothing() {
            a_full_board_summons_nothing(ID, true);
        }
    }
}
