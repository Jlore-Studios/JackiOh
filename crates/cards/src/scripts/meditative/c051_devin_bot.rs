//! M #51 Devin Bot (SPEC §8.8 row 51, R1080, R5347007): (2) Unit, Legendary, 1/1 → 2/2.
//!
//! Base:    "Cry: Fill your board with random 1/1 Units. Overload ({mana})."
//! Radiant: "Cry: Fill your board with random Radiant 1/1 Units. Overload ({mana})."
//! Engine: `fill_board_random` (R1080): every empty unit zone (R1136000), left to right, gets its own
//! pick from the match rng, repeats allowed, from the Units whose printed base face is 1/1, tokens
//! included, never Devin Bot itself (R387). Summons fire no Cry (R1). It has no Reborn.
//! R5347007: since issue #5347 both faces' Cry ends "Overload ({mana}).", the declared `mana` (1, read
//! by the Cry alone), its controller's next refresh giving that much less (§6.3 Overload, `next_turn_mana`,
//! as Core #2 Speciesist's, R4353021); it comes with every Cry that runs, however many zones it fills.
//! Before it the Cry cost nothing, which `script_kept_5347` keeps for those replays (R767000).

use jackioh_engine::prelude::*;

pub const ID: &str = "meditative-051";

/// The face; `overloads`: whether the Cry also Overloads its controller (R5347007, since issue #5347).
fn devin_bot(radiant: bool, overloads: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let mut effects = vec![fill_board_random(json_as(json!({
                "query": {
                    "type": "Unit",
                    "stats": { "attack": 1, "health": 1 },
                    "withTokens": true,
                },
                "radiant": radiant,
            })))];
            if overloads {
                effects.push(next_turn_mana(json_as(json!({ "amount": -param(ctx, "mana") }))));
            }
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: devin_bot(false, true),
        radiant: devin_bot(true, true),
    }
}

/// R767000: before issue #5347 the Cry Overloaded nothing; `KEPT_SCRIPTS` folds those replays under it.
pub fn script_kept_5347() -> CardScripts {
    CardScripts {
        base: devin_bot(false, false),
        radiant: devin_bot(true, false),
    }
}

// M #51 Devin Bot — SPEC §8.8 row 51, BUILD M10 row M 51.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::filler;
    use jackioh_engine::effects::cast_new;
    use jackioh_engine::testkit::*;

    use crate::scenario;
    use jackioh_engine::zones::{ZoneSlot, lock_zone};

    const P1: PlayerId = PlayerId::P1;

    const BOT: &str = "meditative-051";
    const FILLER: &str = "core-005";

    /// p1 plays Devin Bot (`radiant_face`) with an otherwise empty board.
    fn played(seed: &str, radiant_face: bool) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": {
                "hand": [{ "def": BOT, "radiant": radiant_face }, FILLER],
                "library": filler(3),
            },
            "p2": { "hand": [FILLER], "library": filler(4) },
        }));
        s.play(BOT, json!({}));
        s
    }

    fn units_of(s: &Scenario, player: PlayerId) -> Vec<CardInstance> {
        active_units_of(s.state(), player).into_iter().cloned().collect()
    }

    /// Lunar Eclipse (Core #35): (1) Spell, deals 3 to a target.
    const ECLIPSE: &str = "core-035";

    /// p1 with `field` already on the board and Devin Bot in hand.
    fn board(seed: &str, field: Value) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": { "hand": [BOT, FILLER], "field": field, "library": filler(3) },
            "p2": { "hand": [ECLIPSE, FILLER], "library": filler(4) },
        }))
    }

    /// The units p1's Cry summoned (every one but the Bot).
    fn summoned(s: &Scenario) -> Vec<CardInstance> {
        let me = s.card(BOT).id.clone();
        units_of(s, P1).into_iter().filter(|unit| unit.id != me).collect()
    }

    mod m51_devin_bot {
        use super::*;

        /// R5347007: both faces' Cry Overloads its controller 1, its next refresh alone, whatever it
        /// fills; the opponent loses nothing.
        #[test]
        fn r5347007_both_faces_cry_overloads_1_next_turn_and_the_turn_after_is_whole() {
            for radiant in [false, true] {
                let mut s = played("devin-overload", radiant);
                assert_eq!(s.state().players.p1.mana.next_turn_mod, -1, "radiant {radiant}");
                assert_eq!(s.state().players.p2.mana.next_turn_mod, 0, "radiant {radiant}");
                crate::next_turn_of(&mut s, P1);
                let side = &s.state().players.p1;
                assert_eq!(side.mana.current, side.mana.max - 1, "radiant {radiant}");
                crate::next_turn_of(&mut s, P1);
                let side = &s.state().players.p1;
                assert_eq!(side.mana.current, side.mana.max, "radiant {radiant}");
            }
        }

        /// R5347007: the Overload is the Cry's, so a full board that it fills nothing on still costs it.
        #[test]
        fn r5347007_the_cry_overloads_with_no_zone_to_fill() {
            let mut s = board("devin-full", json!(["core-008", "core-008", "core-008", "core-008"]));
            s.play(BOT, json!({}));
            assert_eq!(summoned(&s).len(), 4, "only the Vanillas beside it");
            assert_eq!(s.state().players.p1.mana.next_turn_mod, -1);
        }

        #[test]
        fn r767000_the_kept_script_overloads_nothing() {
            crate::under_kept(BOT, super::super::script_kept_5347(), || {
                let s = played("devin-overload", false);
                assert_eq!(s.state().players.p1.mana.next_turn_mod, 0);
            });
        }

        mod base {
            use super::*;

            #[test]
            fn cry_fills_each_open_zone_left_to_right_with_1_1s_never_itself() {
                let s = played("devin-fill", false);

                let units = units_of(&s, P1);
                assert_eq!(units.len(), 5);
                let lanes: Vec<i32> = units
                    .iter()
                    .map(|unit| slot_of(s.state(), unit).map(|slot| slot.lane).unwrap_or(0))
                    .collect();
                assert_eq!(lanes, vec![1, 2, 3, 4, 5]);
                for unit in &units {
                    let def = crate::card_def(&unit.def_id);
                    assert_eq!((def.base.attack, def.base.health), (Some(1), Some(1)));
                    assert!(!unit.radiant);
                }
                assert_eq!(
                    units.iter().filter(|unit| unit.def_id == BOT).count(),
                    1,
                    "Devin Bot never generates itself (R387)"
                );
            }

            #[test]
            fn has_no_reborn_since_patch_v0_3_10_so_it_dies_for_good() {
                let mut s = board(
                    "devin-reborn-keyword",
                    json!(["core-008", "core-008", "core-008", "core-008"]),
                );
                s.play(BOT, json!({}));
                let me = s.card(BOT).id.clone();
                let keywords = serde_json::to_string(&s.stats(me.as_str()).keywords).expect("JSON");
                assert!(!keywords.contains("Reborn"), "{keywords}");
                s.end_turn();
                s.play(ECLIPSE, pick::targets(pick::id(&me)));
                // Nothing comes back into its zone, lane 5.
                assert!(s.unit(P1, 5).is_none());
                s.expect_in_zone(&me, "graveyard");
            }

            #[test]
            fn r1_a_cast_fires_the_cry_too() {
                let mut s = board("devin-cast", json!([]));
                let (seed, cursor) = (s.state().seed.clone(), s.state().rng_cursor);
                let mut rng = Rng::new(&seed, cursor);
                let mut events: Vec<GameEvent> = Vec::new();
                {
                    let mut sink = EngineSink::new(s.state_mut(), &mut events, &mut rng);
                    {
                        let mut ctx = make_context(
                            &mut sink,
                            None,
                            HookOptions {
                                controller: Some(P1),
                                ..HookOptions::default()
                            },
                        );
                        apply_effects(&[cast_new(json_as(json!({ "def": BOT })))], &mut ctx);
                    }
                    settle(&mut sink, SettleOptions::default());
                }
                s.state_mut().rng_cursor = rng.cursor();
                // Cast, it enters and its Cry fills the other four zones.
                assert_eq!(units_of(&s, P1).len(), 5);
            }

            #[test]
            fn r1136000_r1080_a_locked_zone_gets_its_own_pick_too() {
                let mut s = board("devin-locked", json!([]));
                lock_zone(
                    s.state_mut(),
                    ZoneSlot {
                        player: P1,
                        row: Row::Units,
                        lane: 3,
                    },
                );
                s.play(BOT, json!({ "zone": 1 }));
                let lanes: Vec<i32> = units_of(&s, P1)
                    .iter()
                    .map(|unit| slot_of(s.state(), unit).map(|slot| slot.lane).unwrap_or(0))
                    .collect();
                assert_eq!(lanes, vec![1, 2, 3, 4, 5]);
            }

            #[test]
            fn r1080_each_zone_its_own_pick_tokens_included() {
                let mut mixed = false;
                let mut token = false;
                for n in 0..40 {
                    let mut s = board(&format!("devin-picks-{n}"), json!([]));
                    s.play(BOT, json!({}));
                    let defs: Vec<String> = summoned(&s).into_iter().map(|unit| unit.def_id).collect();
                    assert_eq!(defs.len(), 4, "{n}");
                    let mut distinct = defs.clone();
                    distinct.sort();
                    distinct.dedup();
                    mixed |= distinct.len() > 1;
                    token |= defs.iter().any(|def| crate::card_def(def).token);
                }
                assert!(mixed, "each zone draws its own pick");
                assert!(token, "the pool holds tokens");
            }

            #[test]
            fn r1_the_summoned_1_1s_fire_no_cry() {
                for n in 0..10 {
                    let mut s = board(&format!("devin-no-cry-{n}"), json!([]));
                    s.play(BOT, json!({}));
                    // Only the Bot was played, and no summoned Cry (a Discover, a summon) ran.
                    let plays = s
                        .events()
                        .iter()
                        .filter(|event| matches!(event, GameEvent::CardPlayed { .. }))
                        .count();
                    assert_eq!(plays, 1, "{n}");
                    assert!(s.state().pending.is_none(), "{n}");
                    assert_eq!(units_of(&s, P1).len(), 5, "{n}");
                }
            }

            #[test]
            fn r129_a_board_it_fills_itself_draws_no_random_number() {
                let mut s = board(
                    "devin-last-zone",
                    json!(["core-008", "core-008", "core-008", "core-008"]),
                );
                let cursor = s.state().rng_cursor;
                s.play(BOT, json!({}));
                // It took the last open zone: its Cry finds none and draws nothing.
                assert_eq!(units_of(&s, P1).len(), 5);
                assert_eq!(s.state().rng_cursor, cursor);
            }

            #[test]
            fn r1080_r129_a_full_board_refuses_the_play() {
                let mut s = scenario(json!({
                    "seed": "devin-full-board",
                    "p1": {
                        "hand": [BOT, FILLER],
                        "field": ["core-008", "core-008", "core-008", "core-008", "core-008"],
                        "library": filler(3),
                    },
                    "p2": { "hand": [FILLER], "library": filler(4) },
                }));
                // No open zone: the play itself is refused, so the Cry never runs (R129's draw
                // count is proved at the verb level in the engine's `effects_summon.rs`).
                s.expect_refused(|s| s.play(BOT, json!({})));
            }

            #[test]
            fn its_death_brings_nothing_back_and_fires_no_cry() {
                let mut s = scenario(json!({
                    "seed": "devin-reborn",
                    "p1": {
                        "hand": [BOT, FILLER],
                        "library": filler(3),
                    },
                    "p2": {
                        "hand": [ECLIPSE, FILLER],
                        "library": filler(4),
                    },
                }));
                s.play(BOT, json!({}));
                let mut before: Vec<String> = units_of(&s, P1).iter().map(|unit| unit.id.clone()).collect();
                before.sort();
                assert_eq!(before.len(), 5);
                // Lunar Eclipse deals 3 to the 1/1 Bot itself: a deterministic kill.
                s.end_turn();
                let me = s.card(BOT).id.clone();
                s.play(ECLIPSE, pick::targets(pick::id(&me)));
                let mut after: Vec<String> = units_of(&s, P1).iter().map(|unit| unit.id.clone()).collect();
                after.sort();
                let survivors: Vec<String> = before.into_iter().filter(|id| id != &me).collect();
                assert_eq!(after, survivors);
                s.expect_in_zone(&me, "graveyard");
            }
        }

        mod radiant {
            use super::*;

            #[test]
            fn cry_summons_radiant_1_1s() {
                let s = played("devin-radiant", true);

                let units = units_of(&s, P1);
                assert_eq!(units.len(), 5);
                for unit in units.iter().filter(|unit| unit.id != s.card(BOT).id) {
                    assert!(unit.radiant);
                    let def = crate::card_def(&unit.def_id);
                    assert_eq!((def.base.attack, def.base.health), (Some(1), Some(1)));
                }
                let stats = s.stats(BOT);
                assert_eq!((stats.attack, stats.health), (2, 2));
            }
        }
    }
}
