//! SPEC §8.16 VG #213 Ranked Lobby (R7771000, R7771001, R7771002, R7771003, R7771004, R7771005, R7784006).
//! A ranked Field Spell holding its own BOOST and the other four's texts at once (R7784006): #209's fight,
//! #210's bonuses, #212's memory and #211's end of turn, each as the face it is on prints it (the Radiant
//! face's memory lower or equal, its Buffs 3).
//! R9023000: #212's rank after "Boosting Session", for its controller alone.

use jackioh_engine::prelude::*;

use crate::scripts::vainglorious::c209_skill_based_match_making::{boosted, fights, ranked};
use crate::scripts::vainglorious::c210_unit_mastery::bonuses;
use crate::scripts::vainglorious::c211_unbalanced_5_stack::five_stack;
use crate::scripts::vainglorious::c212_boosting_session::{remembers, showing_the_last_rank};

pub const ID: &str = "vainglorious-213";

const RADIANT_BUFFS: i32 = 3;

fn face(radiant: bool) -> Script {
    Script {
        end_of_turn: Some(five_stack(if radiant { RADIANT_BUFFS } else { 1 })),
        ..showing_the_last_rank("Boosting Session", ranked(remembers(bonuses(fights(boosted(radiant))), radiant)))
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scripts::vainglorious::c211_unbalanced_5_stack::tests::check_five_stack;
    use crate::scripts::vainglorious::c212_boosting_session::tests::{check_the_last_rank_shown, second_is_radiant};
    use crate::testing::*;

    #[test]
    fn r7784006_it_holds_all_four_texts_and_one_boost() {
        for radiant in [false, true] {
            let text = must(if radiant { script().radiant.ranks } else { script().base.ranks }, "its rank text");
            assert!(text.fight && text.bonus);
            assert_eq!(text.boost, if radiant { RANK_BOOST.radiant } else { RANK_BOOST.base }, "its own BOOST alone");
            let memory = if radiant { RankMemory::LowerOrEqual } else { RankMemory::Lower };
            assert_eq!(text.memory, Some(memory));
        }
    }

    #[test]
    fn r7771004_its_end_of_turn_is_unbalanced_5_stacks() {
        check_five_stack(ID, false, 1);
        check_five_stack(ID, true, 3);
    }

    #[test]
    fn r7771005_its_memory_is_boosting_sessions() {
        assert!(second_is_radiant(ID, false, 3));
        assert!(!second_is_radiant(ID, false, 5));
        assert!(second_is_radiant(ID, true, 5));
    }

    #[test]
    fn r9023000_a_face_down_play_never_reaches_the_opponents_view() {
        check_the_last_rank_shown(ID, "Boosting Session");
    }
}
