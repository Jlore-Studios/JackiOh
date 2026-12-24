//! SPEC §8.16 VG #213 Ranked Lobby (R7771000, R7771001, R7771002, R7771003, R7771004, R7771005, R7784006, R9131004,
//! R767000).
//! A ranked Field Spell holding its own BOOST and the other four's texts at once (R7784006): #209's fight,
//! #210's bonuses, #212's memory (both players' since #9131; its
//! controller's alone in `script_before_9131`) and #211's end of turn, each as the face it is on prints it (the Radiant
//! face's memory lower or equal, its Buffs 3).

use jackioh_engine::prelude::*;

use crate::scripts::vainglorious::c209_skill_based_match_making::{boosted, fights, ranked};
use crate::scripts::vainglorious::c210_unit_mastery::bonuses;
use crate::scripts::vainglorious::c211_unbalanced_5_stack::five_stack;
use crate::scripts::vainglorious::c212_boosting_session::{remembers, remembers_before_9131};

pub const ID: &str = "vainglorious-213";

const RADIANT_BUFFS: i32 = 3;

fn face(radiant: bool, memory: fn(RankText, bool) -> RankText) -> Script {
    Script {
        end_of_turn: Some(five_stack(if radiant { RADIANT_BUFFS } else { 1 })),
        ..ranked(memory(bonuses(fights(boosted(radiant))), radiant))
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false, remembers),
        radiant: face(true, remembers),
    }
}

/// R767000: before #9131.
pub fn script_before_9131() -> CardScripts {
    CardScripts {
        base: face(false, remembers_before_9131),
        radiant: face(true, remembers_before_9131),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scripts::vainglorious::c211_unbalanced_5_stack::tests::check_five_stack;
    use crate::scripts::vainglorious::c212_boosting_session::tests::{second_is_radiant, their_second_is_radiant};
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
    fn r9131004_its_memory_judges_the_opponents_plays_too() {
        assert!(their_second_is_radiant(ID, false, 3));
        assert!(!their_second_is_radiant(ID, false, 5));
        assert!(their_second_is_radiant(ID, true, 5));
        crate::under_kept(ID, script_before_9131(), || {
            assert!(second_is_radiant(ID, false, 3));
            assert!(!their_second_is_radiant(ID, false, 3), "its controller's alone before #9131");
        });
    }
}
