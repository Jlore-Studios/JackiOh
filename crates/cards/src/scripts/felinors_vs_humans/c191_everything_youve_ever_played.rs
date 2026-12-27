//! SPEC §8.14 FvH #191 Plagiarized: Everything You've Ever Played, a frozen copy of IA #230 (R2195003,
//! R4577000, FV4; §8.13, R5235001, R5237013).
//! A copy, not a re-export, so later IA patches do not move it.
//! `summonPlayedCopies` with `fill` over the recursion log's Units played (R4589000, R4594009): one unique
//! pick per open unit zone among the Units the opponent played, distinct, uniform and balanced, fresh on
//! their printed face, Radiant ones on the Radiant face. With nothing played or nowhere to go it draws
//! nothing (R129). R6510001: since issue #6510 each played Unit comes once at most (`unique`), so a short pool
//! leaves zones open, and each copy's base stats are the declared `stats` (3/3, Radiant 6/6);
//! `script_before_6510` drew with replacement at printed stats (R767000). R9304000: since issue #9304 each zone
//! draws only among the Units that fit it (`fitting`).
//! R9023000: how many Units it picks among shows in hand.

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-191";

pub(crate) fn everything(radiant: bool, unique: bool, fitting: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let stats = unique
                .then(|| param(&*ctx, "stats"))
                .map(|n| json!({ "attack": n, "health": n }));
            let args = json!({
                "fill": true, "radiant": radiant, "unique": unique, "stats": stats, "fitting": fitting,
            });
            vec![summon_played_copies(json_as(args))]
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
        vec![count_preview("different random Units your opponent played this game", count_of(pool.len()))]
    })
}

pub fn script() -> CardScripts {
    CardScripts {
        base: everything(false, true, true),
        radiant: everything(true, true, true),
    }
}

/// R767000: before issue #6510 the fill drew with replacement, at printed stats (R6510001).
pub fn script_before_6510() -> CardScripts {
    CardScripts {
        base: everything(false, false, false),
        radiant: everything(true, false, false),
    }
}

// IA #230's tests (R4594009), on this card.
#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::{ID, script_before_6510};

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

    /// Each copy's base stats.
    fn copy_stats(s: &Scenario) -> Vec<(i32, i32)> {
        s.state().players[P1]
            .units
            .iter()
            .flatten()
            .flatten()
            .filter(|card| card.def_id == FIRST || card.def_id == SECOND)
            .map(|card| {
                let stats = card.stats_override.expect("the copy is given its stats");
                (stats.attack, stats.health)
            })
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
        fn r6510001_one_def_played_comes_once_at_3_3() {
            let s = filled(false, "everything-fill", json!([]), &[FIRST]);
            let copies = played_copies(&s);
            assert_eq!(copies.len(), 1, "without replacement");
            assert!(copies.iter().all(|(def, radiant)| def == FIRST && !radiant));
            assert_eq!(copy_stats(&s), vec![(3, 3)]);
        }

        #[test]
        fn r6510001_two_defs_come_once_each_leaving_zones_open() {
            let s = filled(false, "everything-balanced", json!([FILLER]), &[FIRST, SECOND]);
            let copies = played_copies(&s);
            assert_eq!(copies.len(), 2, "each played Unit once");
            assert_eq!(copies.iter().filter(|(def, _)| def == FIRST).count(), 1);
            assert_eq!(copies.iter().filter(|(def, _)| def == SECOND).count(), 1);
            assert_eq!(copy_stats(&s), vec![(3, 3), (3, 3)]);
        }

        #[test]
        fn r4594009_r767000_the_kept_script_fills_every_zone_balanced_at_printed_stats() {
            under_kept(ID, script_before_6510(), || {
                let s = filled(false, "everything-kept", json!([FILLER]), &[FIRST, SECOND]);
                let copies = played_copies(&s);
                assert_eq!(copies.len(), 4, "the four open zones");
                assert_eq!(copies.iter().filter(|(def, _)| def == FIRST).count(), 2);
                assert_eq!(copies.iter().filter(|(def, _)| def == SECOND).count(), 2);
                assert!(
                    s.state().players[P1]
                        .units
                        .iter()
                        .flatten()
                        .flatten()
                        .all(|card| card.stats_override.is_none())
                );
            });
        }

        #[test]
        fn r4594009_nothing_played_nothing_summoned() {
            let s = filled(false, "everything-none", json!([]), &[]);
            assert!(played_copies(&s).is_empty());
        }
    }

    /// TmackTroggasaur, a GIGA Unit.
    const GIGA: &str = "vainglorious-086";

    /// The lanes a GIGA, a 2/2 and a 5/5 come back in, over twelve seeds.
    fn lanes_with_a_giga(radiant: bool) -> Vec<Vec<(String, i32)>> {
        (0..12)
            .map(|seed| {
                let mut s = scenario(json!({
                    "seed": format!("everything-giga-{seed}"),
                    "active": "p1",
                    "p1": { "hand": [card_spec(ID, radiant), STOCKPILE], "library": crate::filler(4) },
                    "p2": { "hand": [STOCKPILE, GIGA, FIRST, SECOND], "library": crate::filler(4), "mana": 10 },
                }));
                s.end_turn();
                s.state_mut().players[P2].mana.current = 10;
                for (play, lane) in [(GIGA, 1), (FIRST, 3), (SECOND, 4)] {
                    s.play(play, json!({ "zone": lane }));
                }
                s.end_turn();
                s.play(ID, json!({}));
                active_units_of(s.state(), P1)
                    .into_iter()
                    .map(|card| (card.def_id.clone(), jackioh_engine::giga::lanes_of(card)[0]))
                    .collect()
            })
            .collect()
    }

    #[test]
    fn r9304000_a_giga_costs_no_other_unit() {
        for radiant in [false, true] {
            for back in lanes_with_a_giga(radiant) {
                let mut defs: Vec<&str> = back.iter().map(|(def, _)| def.as_str()).collect();
                defs.sort_unstable();
                let mut want = vec![FIRST, SECOND, GIGA];
                want.sort_unstable();
                assert_eq!(defs, want, "each played Unit once: {back:?}");
            }
        }
    }

    #[test]
    fn r9304000_r767000_the_kept_script_still_loses_the_unit_drawn_for_a_covered_zone() {
        under_kept(ID, crate::history::everything_before_9304(), || {
            assert!(lanes_with_a_giga(false).iter().any(|back| back.len() == 2));
        });
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4594009_r6510001_the_copies_are_radiant_at_6_6() {
            let s = filled(true, "everything-radiant", json!([]), &[FIRST, SECOND]);
            let copies = played_copies(&s);
            assert_eq!(copies.len(), 2);
            assert!(copies.iter().all(|(_, radiant)| *radiant));
            assert_eq!(copy_stats(&s), vec![(6, 6), (6, 6)]);
        }
    }

    #[test]
    fn r9023000_in_hand_it_counts_the_units_it_then_picks_among() {
        let shown = |n: i32| format!("different random Units your opponent played this game {{{n}}}");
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
            assert_eq!(played_copies(&s).len(), 2);
        }
    }
}
