//! SPEC §8.16 VG #166 Roll Lock: Support (R5865100, R7779000; §6.3, R64, §2.4, R4).
//! VG #163's script over this Roll Lock's row of `query::ROLL_LOCKS`.

use jackioh_engine::prelude::*;

use super::c163_roll_lock_top::roll_lock_scripts;

pub const ID: &str = "vainglorious-166";

pub fn script() -> CardScripts {
    roll_lock_scripts(ID)
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::scripts::vainglorious::c163_roll_lock_top::proof::*;

    mod base {
        use super::*;

        #[test]
        fn r7779000_summons_its_losers_and_adds_its_six() {
            summons_its_losers_and_adds_its_six(ID, false);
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
        fn r7779000_summons_its_radiant_losers_and_adds_its_six_radiant() {
            summons_its_losers_and_adds_its_six(ID, true);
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
