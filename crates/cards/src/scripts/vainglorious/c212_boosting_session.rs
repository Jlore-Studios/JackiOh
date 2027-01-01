//! SPEC §8.16 VG #212 Boosting Session (R7771000, R7771001, R7771005, R9131004, R9686003, R10742008, R767000).
//! A ranked Field Spell (#209's helpers) holding the played rank's memory: a card either player
//! plays whose unboosted rank is no higher than their own last played card's BOOSTED one (R9686003,
//! R10742008) is made Radiant (`ranks.rs`, R9131004), and its last line shows both last ranks
//! (`preview`, as M #40 Feng Shui's elements). Its base face BOOSTs 1 rank; `script_before_10742` BOOSTs 2 and
//! takes a lower rank alone, `script_before_9686` BOOSTs 1. `script_before_9131` judges its controller's plays alone and shows none.

use jackioh_engine::prelude::*;

use crate::scripts::vainglorious::c209_skill_based_match_making::{boosted, ranked};

pub const ID: &str = "vainglorious-212";

/// The two "last rank" preview labels, exact substrings of its last line (R280).
const YOUR_LAST: &str = "Your last rank";
const THEIR_LAST: &str = "your opponent's last rank";
/// R767000, R9686003: before #10742.
const BASE_BOOST: i32 = 2;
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

fn face(text: RankText, radiant: bool) -> Script {
    Script {
        preview: Some(preview()),
        ..ranked(remembers(text, radiant))
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        // R10742008: both faces make a card of an equal rank Radiant.
        base: face(boosted(false), true),
        radiant: face(boosted(true), true),
    }
}

pub fn script_before_10742() -> CardScripts {
    CardScripts {
        base: face(RankText { boost: BASE_BOOST, ..boosted(false) }, false),
        radiant: face(boosted(true), true),
    }
}

pub fn script_before_9686() -> CardScripts {
    CardScripts {
        base: face(boosted(false), false),
        radiant: face(boosted(true), true),
    }
}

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
    fn r7771005_r10742008_a_card_ranked_no_higher_than_the_last_played_is_made_radiant() {
        assert!(second_is_radiant(ID, false, 3));
        assert!(second_is_radiant(ID, false, 6), "equal to the BOOSTED 6");
        assert!(!second_is_radiant(ID, false, 7));
        crate::under_kept(ID, script_before_10742(), || {
            assert_eq!([6, 7].map(|rank| second_is_radiant(ID, false, rank)), [true, false], "R767000: below a BOOSTED 7");
        });
    }

    #[test]
    fn r7771005_radiant_makes_lower_or_equal_radiant() {
        assert!(second_is_radiant(ID, true, 8));
        assert!(!second_is_radiant(ID, true, 9));
    }

    #[test]
    fn r9131004_it_makes_the_opponents_lower_card_radiant_too() {
        assert!(their_second_is_radiant(ID, false, 3));
        assert!(their_second_is_radiant(ID, false, 5), "equal");
        assert!(!their_second_is_radiant(ID, false, 6));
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

    /// p1 plays `first` at rank 5, then a card of rank `second`: is that one Radiant?
    fn after(first: &str, radiant: bool, second: i32) -> bool {
        let mut s = scenario(json!({
            "seed": "boosted-memory",
            "p1": { "backrow": [{ "def": ID, "faceUp": true, "radiant": radiant }], "hand": [first, SECOND], "library": filler(4), "mana": 10 },
            "p2": { "library": filler(4) },
        }));
        s.state_mut().players[P1].auto_end_turn = Some(false);
        for (id, rank) in s.hand(P1).into_iter().map(|card| card.id).zip([5, second]) {
            s.card_mut(&id).rank = Some(rank);
        }
        s.play(first, json!({}));
        s.play(SECOND, json!({}));
        s.card(SECOND).radiant
    }

    const SPELL: &str = "stand-in (0) Spell";

    /// The issue's own numbers: a rank-5 Unit is remembered at 6 (Radiant 8), a rank-5 Spell at 5.
    #[test]
    fn r9686003_a_unit_is_remembered_boosted_and_a_spell_as_it_is() {
        assert_eq!([4, 6, 7].map(|rank| after(FIRST, false, rank)), [true, true, false]);
        assert_eq!([5, 6].map(|rank| after(SPELL, false, rank)), [true, false]);
        assert_eq!([7, 8, 9].map(|rank| after(FIRST, true, rank)), [true, true, false]);
        assert_eq!([5, 6].map(|rank| after(SPELL, true, rank)), [true, false]);
    }

    #[test]
    fn r7771001_r10742008_its_controllers_units_are_boosted_one_rank_and_three_radiant() {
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
