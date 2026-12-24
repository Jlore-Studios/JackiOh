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

    /// `player` plays a card of rank 5, then one of rank `second`, over p1's `id`.
    fn played(id: &str, radiant: bool, player: PlayerId, second: i32) -> Scenario {
        let mut s = scenario(json!({
            "seed": "boosting",
            "active": player,
            "p1": { "backrow": [{ "def": id, "faceUp": true, "radiant": radiant }], "library": filler(4) },
            "p2": { "library": filler(4) },
        }));
        let side = &mut s.state_mut().players[player];
        side.auto_end_turn = Some(false);
        side.mana.current = 10;
        for (def, rank) in [(FIRST, 5), (SECOND, second)] {
            let mut card = new_instance(s.state_mut(), def, player, Zone::Hand { player });
            card.rank = Some(rank);
            s.state_mut().players[player].hand.push(card);
        }
        s.play(FIRST, json!({}));
        s.play(SECOND, json!({}));
        s
    }

    pub(crate) fn second_is_radiant(id: &str, radiant: bool, second: i32) -> bool {
        played(id, radiant, P1, second).card(SECOND).radiant
    }

    /// R9131004: the opponent's plays, each against their own last.
    pub(crate) fn their_second_is_radiant(id: &str, radiant: bool, second: i32) -> bool {
        played(id, radiant, P2, second).card(SECOND).radiant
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
    fn r9131004_it_makes_the_opponents_lower_card_radiant_too() {
        assert!(their_second_is_radiant(ID, false, 3));
        assert!(!their_second_is_radiant(ID, false, 5), "equal: not on the base face");
        assert!(their_second_is_radiant(ID, true, 5));
        assert!(!their_second_is_radiant(ID, true, 7));
    }

    #[test]
    fn r9131004_its_last_line_shows_both_last_ranks() {
        let shown = |s: &Scenario, viewer: PlayerId| crate::preview_seen(s, viewer, &s.card(ID).id);
        let none = Some(NO_RANK_SHOWN.to_string());
        let s = ranked_board(ID, false);
        for viewer in [P1, P2] {
            assert_eq!(
                shown(&s, viewer),
                vec![(YOUR_LAST.to_string(), 0, none.clone()), (THEIR_LAST.to_string(), 0, none.clone())]
            );
        }
        let s = played(ID, false, P2, 3);
        for viewer in [P1, P2] {
            assert_eq!(
                shown(&s, viewer),
                vec![(YOUR_LAST.to_string(), 0, none.clone()), (THEIR_LAST.to_string(), 3, None)]
            );
        }
        let text = &crate::card_def(ID).base.text;
        assert!(text.contains(YOUR_LAST) && text.contains(THEIR_LAST), "R280: {text}");
    }

    #[test]
    fn r767000_the_kept_script_judges_its_controllers_plays_alone() {
        crate::under_kept(ID, script_before_9131(), || {
            assert!(second_is_radiant(ID, false, 3));
            assert!(!their_second_is_radiant(ID, false, 3));
            let s = ranked_board(ID, false);
            assert!(crate::preview_seen(&s, P1, &s.card(ID).id).is_empty());
        });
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
