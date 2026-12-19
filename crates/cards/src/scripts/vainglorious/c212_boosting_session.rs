//! SPEC §8.16 VG #212 Boosting Session (R7771000, R7771001, R7771005).
//! A ranked Field Spell (#209's helpers) holding the played rank's memory: a card its controller plays
//! ranked lower than their last played card (Radiant: lower or equal) is made Radiant (`ranks.rs`).

use jackioh_engine::prelude::*;

use crate::scripts::vainglorious::c209_skill_based_match_making::{boosted, ranked};

pub const ID: &str = "vainglorious-212";

pub fn remembers(text: RankText, radiant: bool) -> RankText {
    RankText {
        memory: Some(if radiant { RankMemory::LowerOrEqual } else { RankMemory::Lower }),
        ..text
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: ranked(remembers(boosted(false), false)),
        radiant: ranked(remembers(boosted(true), true)),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::scripts::vainglorious::c209_skill_based_match_making::tests::{rank, ranked_board, set_rank};
    use crate::testing::*;

    const FIRST: &str = "stand-in (1) 2/2";
    const SECOND: &str = "stand-in (1) 1/1";

    pub(crate) fn second_is_radiant(id: &str, radiant: bool, second: i32) -> bool {
        let mut s = scenario(json!({
            "seed": "boosting",
            "active": "p1",
            "p1": {
                "hand": [FIRST, SECOND],
                "backrow": [{ "def": id, "faceUp": true, "radiant": radiant }],
                "mana": 10,
                "library": filler(4),
            },
            "p2": { "library": filler(4) },
        }));
        s.state_mut().players[P1].auto_end_turn = Some(false);
        s.card_mut(FIRST).rank = Some(5);
        s.card_mut(SECOND).rank = Some(second);
        s.play(FIRST, json!({}));
        s.play(SECOND, json!({}));
        s.card(SECOND).radiant
    }

    #[test]
    fn r7771005_a_card_ranked_lower_than_the_last_played_is_made_radiant() {
        assert!(second_is_radiant(ID, false, 3));
        assert!(!second_is_radiant(ID, false, 5), "equal: not on the base face");
        assert!(!second_is_radiant(ID, false, 7));
    }

    #[test]
    fn r7771005_radiant_makes_lower_or_equal_radiant() {
        assert!(second_is_radiant(ID, true, 5));
        assert!(!second_is_radiant(ID, true, 7));
    }

    #[test]
    fn r7771001_its_controllers_units_are_boosted_one_rank_and_three_radiant() {
        assert_eq!((RANK_BOOST.base, RANK_BOOST.radiant), (1, 3));
        for (radiant, boost) in [(false, RANK_BOOST.base), (true, RANK_BOOST.radiant)] {
            let mut s = ranked_board(ID, radiant);
            let mine = s.unit_at(P1, 1).id;
            let theirs = s.unit_at(P2, 1).id;
            set_rank(&mut s, &mine, 4);
            set_rank(&mut s, &theirs, 4);
            assert_eq!(rank(&s, &mine), Some(4 + boost), "radiant {radiant}");
            assert_eq!(rank(&s, &theirs), Some(4), "the enemy's are not BOOSTED");
        }
    }
}
