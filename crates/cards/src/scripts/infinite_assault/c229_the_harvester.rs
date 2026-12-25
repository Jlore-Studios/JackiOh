//! IA #229 The Harvester (SPEC §8.13 row 229, R4577000, R60, R12, R97, R129, R4589000, R70, R451, R4594009).
//! The Cry takes three random enemy library cards into hand (R60, R12), hidden per zone (R97);
//! a short deck gives what there is (R129). The Start of turn summons from the recursion log's
//! Units played (`summonPlayedCopies`, R4589000): one pick among every resolved Unit play the
//! opponent made (casts count, R70; countered plays and Cloaked sets never, R451), summoned twice
//! on Radiant (R4594009). With nothing played the cursor stands.
//! R448: a countered play and a Cloaked set are out of the Units it summons.
//! R9023000: how many Units its start picks among.

use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-229";

const STEALS: i32 = 3;

const COPIES: i32 = 1;
const RADIANT_COPIES: i32 = 2;

fn preview(copies: i32) -> PreviewHook {
    condition_hook(move |ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        let pool = played_unit_pool(ctx.state, opponent_of(ctx.controller));
        let label = if copies == COPIES {
            "a copy of a random Unit your opponent played this game"
        } else {
            "two copies of a random Unit your opponent played this game"
        };
        vec![count_preview(label, count_of(pool.len()))]
    })
}

fn harvester(copies: i32) -> Script {
    Script {
        cry: Some(hook(|_| {
            vec![take_from_library(json_as(json!({
                "from": "enemy",
                "pick": "random",
                "count": STEALS,
            })))]
        })),
        start_of_turn: Some(hook(move |_| {
            vec![summon_played_copies(json_as(json!({ "copies": copies })))]
        })),
        preview: Some(preview(copies)),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts { base: harvester(COPIES), radiant: harvester(RADIANT_COPIES) }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    const PLAYED: &str = "core-008"; // Mr. Vanilla: the Unit p2 plays.

    fn standing(radiant: bool, seed: &str) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "active": "p1",
            "p1": {
                "hand": [card_spec(ID, radiant), STOCKPILE],
                "library": crate::filler(4),
            },
            "p2": { "hand": [PLAYED, STOCKPILE], "library": [STOCKPILE, STOCKPILE, STOCKPILE] },
        }));
        s.play(ID, json!({ "zone": 1 }));
        s
    }

    fn copies(s: &Scenario) -> Vec<CardInstance> {
        s.state().players[P1]
            .units
            .iter()
            .flatten()
            .flatten()
            .filter(|card| card.def_id == PLAYED)
            .cloned()
            .collect()
    }

    mod base {
        use super::*;

        #[test]
        fn r4594009_the_cry_steals_three_hidden_from_the_victim() {
            let s = standing(false, "harvester-cry");
            assert_eq!(s.hand(P1).len(), 1 + 3, "stockpile plus three steals");
            assert!(s.state().players[P2].library.is_empty());
            let theirs = crate::js(&s.view(P2));
            assert_eq!(theirs["opponent"]["hand"], json!({ "count": 4 }), "no defs leak");
        }

        #[test]
        fn r4594009_the_start_summons_a_copy_of_p2s_play() {
            let mut s = standing(false, "harvester-copy");
            assert!(copies(&s).is_empty());
            s.end_turn();
            s.play(PLAYED, json!({ "zone": 1 }));
            s.end_turn();
            let summoned = copies(&s);
            assert_eq!(summoned.len(), 1, "one copy of p2's play");
            assert!(!summoned[0].radiant, "a plain copy");
        }

        #[test]
        fn r4594009_nothing_played_nothing_summoned() {
            let mut s = standing(false, "harvester-none");
            let before = s.state().rng_cursor;
            s.end_turn();
            s.end_turn();
            assert!(copies(&s).is_empty());
            assert_eq!(s.state().rng_cursor, before, "no number drawn");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4594009_the_start_summons_two_of_the_one_pick() {
            let mut s = standing(true, "harvester-radiant");
            s.end_turn();
            s.play(PLAYED, json!({ "zone": 1 }));
            s.end_turn();
            assert_eq!(copies(&s).len(), 2, "the one pick twice");
        }
    }

    #[test]
    fn r9023000_it_counts_the_units_its_start_then_picks_among() {
        for (radiant, copied) in [(false, "a copy"), (true, "two copies")] {
            let shown = |n: i32| format!("{copied} of a random Unit your opponent played this game {{{n}}}");
            let mut s = scenario(json!({
                "active": "p2",
                "p1": { "field": [{ "def": ID, "radiant": radiant, "lane": 5 }], "hand": [card_spec(ID, radiant), STOCKPILE], "library": crate::filler(4) },
                "p2": { "hand": [PLAYED, PLAYED, STOCKPILE], "library": crate::filler(4), "mana": 10 },
            }));
            let standing = s.unit_at(P1, 5);
            assert_eq!(braced(&s, P1, &standing), shown(0));
            s.play(PLAYED, json!({}));
            s.play(PLAYED, json!({}));
            for viewer in [P1, P2] {
                assert_eq!(braced(&s, viewer, &standing), shown(1), "each Unit once");
            }
            assert_eq!(braced_in_hand(&s, P1, ID), shown(1));
            s.end_turn();
            assert_eq!(copies(&s).len(), if radiant { 2 } else { 1 });
        }
    }
}
