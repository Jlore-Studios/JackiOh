//! SPEC §8.16 VG #213 Ranked Lobby (R7771000, R7771001, R7771002, R7771003, R7771004, R7771005, R7784006, R9131004,
//! R9686003, R767000).
//! A ranked Field Spell holding its own BOOST and the other four's texts at once (R7784006): #209's fight,
//! #210's bonuses, #212's memory (both players' since #9131; its
//! controller's alone in `script_before_9131`) and #211's end of turn, each as the face it is on prints it (the Radiant
//! face's memory lower or equal, its Buffs 3).
//! R9023000: after "Boosting Session", both last ranks that memory judges by, its controller's first.

use jackioh_engine::prelude::*;

use crate::scripts::vainglorious::c209_skill_based_match_making::{boosted, fights, ranked};
use crate::scripts::vainglorious::c210_unit_mastery::bonuses;
use crate::scripts::vainglorious::c211_unbalanced_5_stack::five_stack;
use crate::scripts::vainglorious::c212_boosting_session::{remembers, remembers_before_9131};

pub const ID: &str = "vainglorious-213";

const RADIANT_BUFFS: i32 = 3;
const BOOSTING_SESSION: &str = "Boosting Session";

fn last_ranks(ctx: ConditionContext<'_>) -> Vec<PreviewValue> {
    let mine = last_played_rank(ctx.state, ctx.controller);
    let theirs = last_played_rank(ctx.state, opponent_of(ctx.controller));
    let shown = [mine, theirs].map(|rank| rank.map_or(NOTHING_REMEMBERED.to_string(), |rank| rank.to_string()));
    vec![PreviewValue {
        display: Some(shown.join(" / ")),
        ..number_preview(BOOSTING_SESSION, mine)
    }]
}

fn face(radiant: bool, memory: fn(RankText, bool) -> RankText, shows: bool) -> Script {
    Script {
        end_of_turn: Some(five_stack(if radiant { RADIANT_BUFFS } else { 1 })),
        preview: shows.then(|| condition_hook(last_ranks)),
        ..ranked(memory(bonuses(fights(boosted(radiant))), radiant))
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false, remembers, true),
        radiant: face(true, remembers, true),
    }
}

/// It shows no ranks: its memory judges one seat's plays.
pub fn script_before_9131() -> CardScripts {
    CardScripts {
        base: face(false, remembers_before_9131, false),
        radiant: face(true, remembers_before_9131, false),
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
        // The first, rank 5, is remembered BOOSTED: 6 on the base face (R9686003).
        assert!(second_is_radiant(ID, false, 5));
        assert!(!second_is_radiant(ID, false, 6));
        // Its own BOOST of 3 takes a Unit past 5 to rank 9, whose bonus makes it Radiant anyway (R7771003).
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

    #[test]
    fn r9023000_it_shows_both_seats_the_last_ranks_its_memory_judges_by() {
        const MINE: &str = "stand-in (1) 2/2";
        const THEIRS: &str = "stand-in (1) 1/1";
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [MINE, card_spec(ID, radiant)],
                    "backrow": [{ "def": ID, "faceUp": true, "radiant": radiant }],
                    "mana": 10,
                    "library": filler(4),
                },
                "p2": { "hand": [THEIRS], "mana": 10, "library": filler(4) },
            }));
            s.state_mut().players[P1].auto_end_turn = Some(false);
            s.card_mut(MINE).rank = Some(5);
            s.card_mut(THEIRS).rank = Some(3);
            let stands = s.state().players[P1].backrow.iter().flatten().next().cloned().expect("it stands");
            let check = |s: &Scenario, ranks: &str| {
                let shown = format!("{BOOSTING_SESSION} {{{ranks}}}");
                assert_eq!(braced(s, P1, &stands), shown, "radiant {radiant}");
                assert_eq!(braced(s, P2, &stands), shown, "R9131004: a last rank is public");
                assert_eq!(braced_in_hand(s, P1, ID), shown);
            };
            check(&s, "— / —");
            s.play(MINE, json!({}));
            // R9686003: its controller's Unit BOOSTED.
            let mine = if radiant { 8 } else { 6 };
            check(&s, &format!("{mine} / —"));
            s.end_turn();
            s.play(THEIRS, json!({}));
            check(&s, &format!("{mine} / 3"));
        }
        crate::under_kept(ID, script_before_9131(), || {
            let s = scenario(json!({ "p1": { "hand": [ID] } }));
            assert_eq!(braced_in_hand(&s, P1, ID), "");
        });
    }
}
