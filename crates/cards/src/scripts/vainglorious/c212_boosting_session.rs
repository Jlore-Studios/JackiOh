//! SPEC §8.16 VG #212 Boosting Session (R7771000, R7771001, R7771005).
//! A ranked Field Spell (#209's helpers) holding the played rank's memory: a card its controller plays
//! ranked lower than their last played card (Radiant: lower or equal) is made Radiant (`ranks.rs`).
//! R9023000: the rank it compares with, for its controller alone, since the last play may be a face-down card's.

use jackioh_engine::prelude::*;

use crate::scripts::vainglorious::c209_skill_based_match_making::{boosted, ranked};

pub const ID: &str = "vainglorious-212";

pub fn remembers(text: RankText, radiant: bool) -> RankText {
    RankText {
        memory: Some(if radiant { RankMemory::LowerOrEqual } else { RankMemory::Lower }),
        ..text
    }
}

/// `script` showing after `label` the rank its memory holds.
pub fn showing_the_last_rank(label: &'static str, script: Script) -> Script {
    Script {
        preview: Some(condition_hook(move |ctx: ConditionContext<'_>| {
            vec![number_preview(label, last_played_rank(ctx.state, ctx.controller))]
        })),
        preview_private: true,
        ..script
    }
}

fn face(radiant: bool) -> Script {
    showing_the_last_rank("the last card you played", ranked(remembers(boosted(radiant), radiant)))
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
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

    /// R9023000: `id` in hand and standing shows the last play's rank after `label`, never to the opponent.
    pub(crate) fn check_the_last_rank_shown(id: &str, label: &str) {
        const TRAP: &str = "stand-in (1) Trap";
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [FIRST, TRAP, card_spec(id, radiant)],
                    "backrow": [{ "def": id, "faceUp": true, "radiant": radiant }],
                    "mana": 10,
                    "library": filler(4),
                },
                "p2": idle(),
            }));
            s.state_mut().players[P1].auto_end_turn = Some(false);
            s.card_mut(FIRST).rank = Some(5);
            s.card_mut(TRAP).rank = Some(3);
            let stands = s.state().players[P1].backrow.iter().flatten().next().cloned().expect("it stands");
            for (play, shown) in [(None, "—"), (Some(FIRST), "5"), (Some(TRAP), "3")] {
                if let Some(play) = play {
                    s.play(play, json!({ "zone": 2 }));
                }
                assert_eq!(braced(&s, P1, &stands), format!("{label} {{{shown}}}"), "radiant {radiant}");
                assert_eq!(braced_in_hand(&s, P1, id), format!("{label} {{{shown}}}"));
                assert_eq!(braced(&s, P2, &stands), "", "a face-down card's rank stays its owner's");
            }
        }
    }

    #[test]
    fn r9023000_a_face_down_play_never_reaches_the_opponents_view() {
        check_the_last_rank_shown(ID, "the last card you played");
    }
}
