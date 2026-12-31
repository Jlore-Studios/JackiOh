//! SPEC §8.19 VG+ #4 Roll Lock: River (R9663000, R9663013, R9663014, R7779000, R8389005, R10343010, R767000). VG #163's script over
//! `query::RIVER`: its Losers summoned, then their Cries triggered in that order, then its six made in hand. The
//! Radiant face makes every one Radiant.

use jackioh_engine::prelude::*;

use crate::scripts::vainglorious::c163_roll_lock_top::{
    roll_lock_scripts_with_cries, roll_lock_scripts_with_cries_before_10343,
};

pub const ID: &str = "vaingloriousplus-004";

pub fn script() -> CardScripts {
    roll_lock_scripts_with_cries(ID)
}

/// R767000: before #10343, all six Units added.
pub fn script_before_10343() -> CardScripts {
    roll_lock_scripts_with_cries_before_10343(ID)
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::query::{RIVER, ROLL_LOCKS, every_roll_lock};
    use crate::scripts::vainglorious::c163_roll_lock_top::proof::*;
    use crate::testing::*;

    fn summons_both_then_their_cries_then_adds_three(radiant: bool) {
        let s = cast(ID, radiant, json!({}));
        let landed: Vec<(String, bool)> = s
            .last_events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::Summoned { def_id, .. } => Some((def_id.clone(), false)),
                GameEvent::Rolled { def_id, .. } => Some((def_id.clone(), true)),
                _ => None,
            })
            .take(4)
            .collect();
        let named = |id: &str, rolled: bool| (id.to_string(), rolled);
        assert_eq!(
            landed,
            [
                named(RIVER.loser, false),
                named(RIVER.mobile_loser, false),
                named(RIVER.loser, true),
                named(RIVER.mobile_loser, true),
            ]
        );
        assert_eq!(s.unit_at(P1, 1).radiant, radiant);
        let hand = s.hand(P1);
        assert_eq!(hand.len(), 1 + ADDED);
        are_different_ones_of(&RIVER, &def_ids(&hand[1..]));
        assert!(hand[1..].iter().all(|card| card.radiant == radiant));
    }

    #[test]
    fn r9663013_base_it_summons_its_losers_triggers_their_cries_and_adds_three_of_its_six() {
        summons_both_then_their_cries_then_adds_three(false);
    }

    #[test]
    fn r9663013_radiant_it_summons_its_losers_triggers_their_cries_and_adds_three_of_its_six_radiant() {
        summons_both_then_their_cries_then_adds_three(true);
    }

    #[test]
    fn r767000_r10343010_the_kept_script_adds_all_six() {
        the_kept_script_adds_its_six(ID, super::script_before_10343());
    }

    #[test]
    fn r7779000_a_full_board_summons_nothing_and_triggers_no_cry() {
        for radiant in [false, true] {
            a_full_board_summons_nothing(ID, radiant);
        }
    }

    #[test]
    fn r9663013_its_six_are_in_no_other_roll_lock_and_it_joins_no_perfect_team() {
        for lock in &ROLL_LOCKS {
            assert_ne!(lock.id, ID);
            assert!(lock.units.iter().all(|unit| !RIVER.units.contains(unit)), "{}", lock.lane);
        }
        assert_eq!(every_roll_lock().count(), ROLL_LOCKS.len() + 1);
    }
}
