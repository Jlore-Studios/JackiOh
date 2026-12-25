//! IA #230 Everything You've Ever Played (SPEC §8.13 row 230, R4577000, R4589000, R4594009, R129).
//! `summonPlayedCopies` with `fill` (R4589000): one unique pick per open unit zone among the
//! opponent's played Units (distinct, uniform, balanced, R4594009), fresh on their printed face,
//! Radiant on the Radiant face. Nothing played or nowhere to go draws nothing (R129).
//! R9023000: how many Units it picks among shows in hand.

use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-230";

fn everything(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |_| {
            vec![summon_played_copies(json_as(json!({ "fill": true, "radiant": radiant })))]
        })),
        preview: Some(preview()),
        ..Script::default()
    }
}

fn preview() -> PreviewHook {
    condition_hook(|ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        if ctx.zone != ConditionZone::Hand {
            return vec![];
        }
        let pool = played_unit_pool(ctx.state, opponent_of(ctx.controller));
        vec![count_preview("random Units your opponent played this game", count_of(pool.len()))]
    })
}

pub fn script() -> CardScripts {
    CardScripts { base: everything(false), radiant: everything(true) }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    const FIRST: &str = "stand-in (1) 2/2";
    const SECOND: &str = "stand-in (3) 5/5";
    const FILLER: &str = "core-008"; // Mr. Vanilla: holds a zone without joining the pool.

    fn played_copies(s: &Scenario) -> Vec<(String, bool)> {
        s.state().players[P1]
            .units
            .iter()
            .flatten()
            .flatten()
            .filter(|card| card.def_id == FIRST || card.def_id == SECOND)
            .map(|card| (card.def_id.clone(), card.radiant))
            .collect()
    }

    fn filled(radiant: bool, seed: &str, p1_field: Value, p2_plays: &[&str]) -> Scenario {
        let mut p2_hand = vec![json!(STOCKPILE)];
        for play in p2_plays {
            p2_hand.push(json!(play));
        }
        let mut s = scenario(json!({
            "seed": seed,
            "active": "p1",
            "p1": { "hand": [card_spec(ID, radiant), STOCKPILE], "field": p1_field, "library": crate::filler(4) },
            "p2": { "hand": p2_hand, "library": crate::filler(4) },
        }));
        s.end_turn();
        for (lane, play) in p2_plays.iter().enumerate() {
            s.play(*play, json!({ "zone": lane as i32 + 1 }));
        }
        s.end_turn();
        s.play(ID, json!({}));
        s
    }

    mod base {
        use super::*;

        #[test]
        fn r4594009_an_empty_board_fills_with_the_one_def_played() {
            let s = filled(false, "everything-fill", json!([]), &[FIRST]);
            let copies = played_copies(&s);
            assert_eq!(copies.len(), 5, "every zone");
            assert!(copies.iter().all(|(def, radiant)| def == FIRST && !radiant));
        }

        #[test]
        fn r4594009_two_defs_over_four_zones_come_twice_each() {
            let s = filled(false, "everything-balanced", json!([FILLER]), &[FIRST, SECOND]);
            let copies = played_copies(&s);
            assert_eq!(copies.len(), 4, "the four open zones");
            assert_eq!(copies.iter().filter(|(def, _)| def == FIRST).count(), 2);
            assert_eq!(copies.iter().filter(|(def, _)| def == SECOND).count(), 2);
        }

        #[test]
        fn r4594009_nothing_played_nothing_summoned() {
            let s = filled(false, "everything-none", json!([]), &[]);
            assert!(played_copies(&s).is_empty());
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4594009_the_copies_are_radiant() {
            let s = filled(true, "everything-radiant", json!([]), &[FIRST]);
            let copies = played_copies(&s);
            assert_eq!(copies.len(), 5);
            assert!(copies.iter().all(|(_, radiant)| *radiant));
        }
    }

    #[test]
    fn r9023000_in_hand_it_counts_the_units_it_then_picks_among() {
        let shown = |n: i32| format!("random Units your opponent played this game {{{n}}}");
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "active": "p2",
                "p1": { "hand": [card_spec(ID, radiant), STOCKPILE], "library": crate::filler(4) },
                "p2": { "hand": [FIRST, SECOND, FIRST, STOCKPILE], "library": crate::filler(4), "mana": 10 },
            }));
            assert_eq!(braced_in_hand(&s, P1, ID), shown(0));
            for play in [FIRST, SECOND, FIRST] {
                s.play(play, json!({}));
            }
            assert_eq!(braced_in_hand(&s, P1, ID), shown(2), "each Unit once");
            s.end_turn();
            s.state_mut().players[P1].mana.current = 10;
            s.play(ID, json!({}));
            assert_eq!(played_copies(&s).len(), 5);
        }
    }
}
