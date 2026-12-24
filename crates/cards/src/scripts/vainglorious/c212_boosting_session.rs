//! SPEC §8.16 VG #212 Boosting Session (R7771000, R7771001, R7771005, R9131004, R767000).
//! A ranked Field Spell (#209's helpers) holding the played rank's memory: a card either player
//! plays ranked lower than their own last played card (Radiant: lower or equal) is made Radiant (`ranks.rs`,
//! R9131004), and its last line shows both last ranks (`preview`, as M #40 Feng Shui's elements).
//! `script_before_9131` judges its controller's plays alone and shows none.

use jackioh_engine::prelude::*;

use crate::scripts::vainglorious::c209_skill_based_match_making::{boosted, ranked};

pub const ID: &str = "vainglorious-212";

/// The two "last rank" preview labels, exact substrings of its last line (R280).
const YOUR_LAST: &str = "Your last rank";
const THEIR_LAST: &str = "your opponent's last rank";
/// Before any play.
const NO_RANK_SHOWN: &str = "—";

/// R9131004: both players' plays remembered.
pub fn remembers(text: RankText, radiant: bool) -> RankText {
    RankText {
        memory_for_both: true,
        ..remembers_before_9131(text, radiant)
    }
}

/// R767000: its controller's plays alone.
pub fn remembers_before_9131(text: RankText, radiant: bool) -> RankText {
    RankText {
        memory: Some(if radiant { RankMemory::LowerOrEqual } else { RankMemory::Lower }),
        ..text
    }
}

fn rank_preview(label: &str, rank: Option<i32>) -> PreviewValue {
    PreviewValue {
        label: label.to_string(),
        value: rank.unwrap_or(0),
        display: rank.is_none().then(|| NO_RANK_SHOWN.to_string()),
        ids: None,
    }
}

/// R9131004: each player's last rank as its next play is judged against, wherever the card is read.
fn preview() -> PreviewHook {
    condition_hook(|ctx| {
        vec![
            rank_preview(YOUR_LAST, last_played_rank(ctx.state, ctx.controller)),
            rank_preview(THEIR_LAST, last_played_rank(ctx.state, opponent_of(ctx.controller))),
        ]
    })
}

fn face(radiant: bool) -> Script {
    Script {
        preview: Some(preview()),
        ..ranked(remembers(boosted(radiant), radiant))
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

/// R767000: before #9131.
pub fn script_before_9131() -> CardScripts {
    CardScripts {
        base: ranked(remembers_before_9131(boosted(false), false)),
        radiant: ranked(remembers_before_9131(boosted(true), true)),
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
