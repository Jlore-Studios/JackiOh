//! SPEC §8.16 VG #165 Roll Lock: Mid (R5865100, R7779000, R8389005, R767000; §6.3, R64, §2.4, R4, R10343010).
//! VG #163's script over this Roll Lock's row of `query::ROLL_LOCKS`, each Loser's Cry triggered once it is
//! summoned (R8389005); `script_before_balance_vg_i` keeps the Cries untriggered for replays.

use jackioh_engine::prelude::*;

use super::c163_roll_lock_top::{
    roll_lock_scripts_before_10343, roll_lock_scripts_with_cries, roll_lock_scripts_with_cries_before_10343,
};

pub const ID: &str = "vainglorious-165";

pub fn script() -> CardScripts {
    roll_lock_scripts_with_cries(ID)
}

/// R767000: before #10343, all six Units added.
pub fn script_before_10343() -> CardScripts {
    roll_lock_scripts_with_cries_before_10343(ID)
}

pub fn script_before_balance_vg_i() -> CardScripts {
    roll_lock_scripts_before_10343(ID)
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::query::roll_lock;
    use crate::scripts::vainglorious::c163_roll_lock_top::proof::*;
    use crate::testing::*;

    const ICE_OR_GLORY: [&str; 2] = ["vainglorious-098", "vainglorious-099"];

    fn summons_its_losers_triggers_their_cries_and_adds_three_of_its_six(radiant: bool) {
        let lock = roll_lock(ID);
        let s = cast(ID, radiant, json!({ "field": [VANILLA] }));
        let coins: Vec<String> = s
            .last_events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::Rolled { def_id, .. } => Some(def_id.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(coins, vec![lock.loser.to_string(), lock.mobile_loser.to_string()], "radiant {radiant}");
        assert_eq!(s.unit_at(P1, 3).def_id, lock.mobile_loser);
        let hand = s.hand(P1);
        assert!(ICE_OR_GLORY.contains(&hand[1].def_id.as_str()), "{}", hand[1].def_id);
        assert_eq!(hand[1].radiant, radiant);
        assert_eq!(hand.len(), 2 + ADDED);
        are_different_ones_of(lock, &def_ids(&hand[2..]));
    }

    #[test]
    fn r767000_r10343010_the_kept_script_adds_all_six() {
        the_kept_script_adds_its_six(ID, super::script_before_10343());
    }

    mod base {
        use super::*;

        #[test]
        fn r8389005_summons_its_losers_triggers_their_cries_and_adds_three_of_its_six() {
            summons_its_losers_triggers_their_cries_and_adds_three_of_its_six(false);
        }

        #[test]
        fn r7779000_a_full_board_summons_nothing() {
            a_full_board_summons_nothing(ID, false);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r8389005_summons_its_radiant_losers_triggers_their_cries_and_adds_three_of_its_six_radiant() {
            summons_its_losers_triggers_their_cries_and_adds_three_of_its_six(true);
        }

        #[test]
        fn r7779000_a_full_board_summons_nothing() {
            a_full_board_summons_nothing(ID, true);
        }
    }
}
