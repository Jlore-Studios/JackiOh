//! C #24 Book of Knowledge (SPEC §8.6 row 24; R58, R317, R386, R767000, R60, R97, R831001, R3139000, R7203003,
//! R9180000).
//! "Draw N" is N separate draws (§2.4, R58) through `effects/draw` (hand burn R4, R317, draw limit
//! R457); this file names the count only, the declared `draw` (R386) read through `param`. Both faces run
//! one script. Kept for replays (R767000): `script_before_9280` drew `least` plus one match-rng coin flip
//! per card up to `most`, rolled as the Spell resolved (a Nerf that crossed them rolled between the two),
//! the whole count one roll at the card's net luck (`lucky_on` plus `luck_of`), the higher kept (R9180000);
//! `script_v0_5_9f` drew a fixed `draw`.

use jackioh_engine::effects::draw;
use jackioh_engine::prelude::*;

pub const ID: &str = "classic-024";

/// "Draw `least`-`most`": `least`, and one flip of the match rng for each card past it up to `most`, all
/// of it rolled again per point of `lucky` (R9180000).
fn roll(rng: &mut Rng, least: i32, most: i32, lucky: i32) -> i32 {
    let (lo, hi) = if least <= most { (least, most) } else { (most, least) };
    rng.lucky(lucky, |rng| lo + (lo..hi).map(|_| rng.int(2)).sum::<i32>(), i32::max)
}

/// `net_luck` off is the plain roll the kept script runs.
pub(crate) fn book(net_luck: bool) -> CardScripts {
    let base = Script {
        cry: Some(hook(move |ctx| {
            let (least, most) = (param(&*ctx, "least"), param(&*ctx, "most"));
            let lucky = ctx.live_self().map_or(0, |me| lucky_on(&*ctx.state, me)) + luck_of(&*ctx.state, ctx.controller);
            let lucky = if net_luck { lucky } else { 0 };
            let count = roll(&mut *ctx.rng, least, most, lucky);
            let rolled = ChanceRoll::flips(count, lucky, (least, most), |count| format!("Draw {count}"));
            report_then(rolled, vec![draw(json_as(json!({ "count": count })))])
        })),
        ..Script::default()
    };
    // Same script on both faces: `param` reads `least` and `most` off the running face.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

pub fn script() -> CardScripts {
    let base = Script {
        cry: Some(hook(|ctx| vec![draw(json_as(json!({ "count": param(&*ctx, "draw") })))])),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

pub fn script_before_9280() -> CardScripts {
    book(true)
}

/// R767000: kept for replays through v0.5.9f, which drew its declared `draw` with no roll.
pub fn script_v0_5_9f() -> CardScripts {
    script()
}

// R58, R317, §2.4, R386. Pipeline cases set `draw` to one count. Steal case: C #4 Palantir's
// base face steals a (1) Cost Spell (R7203003) and casts it itself (R831001), so the Book draws for the
// opponent. The draw-limit half is proved in C #4's test file.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const BOOK: &str = "classic-024";
    const PALANTIR: &str = "classic-004";
    const VIRUS: &str = "core-090-1";
    const A: &str = "core-019";
    const B: &str = "core-011";
    const C: &str = "core-001";
    const D: &str = "core-020";
    const E: &str = "core-012";
    const F: &str = "core-045";
    const G: &str = "core-032";

    fn fixed(s: &mut Scenario, n: i32) {
        set_param(s.card_mut(BOOK), "draw", n);
    }

    /// Runs with the Book as it was before #9280: a roll from `least` to `most`, under `scripts`.
    fn rolled<T>(scripts: CardScripts, run: impl FnOnce() -> T) -> T {
        let old = |def: &mut CardDef| {
            let declared: Vec<Param> = serde_json::from_value(json!([
                { "key": "least", "base": 2, "radiant": 4, "better": "up", "step": 1, "min": 1 },
                { "key": "most", "base": 3, "radiant": 6, "better": "up", "step": 1, "min": 1 },
            ]))
            .expect("the ends before #9280");
            def.params = Some(declared);
        };
        crate::under_kept_as(BOOK, scripts, old, run)
    }

    /// How many cards the Book drew over `seeds` seeds of the given face, each count's tally.
    fn counts(radiant: bool, seeds: usize) -> IndexMap<usize, usize> {
        let mut seen: IndexMap<usize, usize> = IndexMap::new();
        for n in 0..seeds {
            let mut s = scenario(json!({
                "seed": format!("c024-roll-{radiant}-{n}"),
                "p1": { "hand": [card_spec(BOOK, radiant)], "library": [A, B, C, D, E, F, G] },
                "p2": { "hand": [FILLER] },
            }));
            let cursor = s.state().rng_cursor;
            s.play(BOOK, json!({}));
            let drawn = s.hand(P1).len();
            *seen.entry(drawn).or_default() += 1;
            // One flip per card past the low end, and no other draw.
            let flips = if radiant { 2 } else { 1 };
            assert_eq!(s.state().rng_cursor, cursor + flips, "seed {n}");
        }
        seen
    }

    fn drawn_with_no_roll(radiant: bool) -> usize {
        let mut s = scenario(json!({
            "p1": { "hand": [card_spec(BOOK, radiant)], "library": [A, B, C, D, E, F, G] },
            "p2": { "hand": [FILLER] },
        }));
        let cursor = s.state().rng_cursor;
        s.play(BOOK, json!({}));
        assert_eq!(s.state().rng_cursor, cursor, "no roll");
        s.hand(P1).len()
    }

    mod c_n24_book_of_knowledge {
        use super::*;

        mod base {
            use super::*;

            #[test]
            fn set_to_3_it_draws_3_from_the_top_one_draw_each() {
                let mut s = scenario(json!({ "p1": { "hand": [BOOK], "library": [A, B, C, D] }, "p2": { "hand": [FILLER] } }));
                fixed(&mut s, 3);

                s.play(BOOK, json!({}));

                assert_eq!(def_ids(&s.hand(P1)), vec![A, B, C]);
                assert_eq!(def_ids(&s.pile(P1, "library")), vec![D]);
                assert_eq!(s.count(GameEventType::Drawn), 3);
            }

            #[test]
            fn r58_each_draw_has_its_own_cast_on_draw_chain_a_super_virus_casts_and_its_draw_repeats() {
                let mut s = scenario(json!({ "p1": { "hand": [BOOK], "library": [VIRUS, A, B, C, D] }, "p2": { "hand": [FILLER] } }));
                fixed(&mut s, 3);

                s.play(BOOK, json!({}));

                assert_eq!(def_ids(&s.hand(P1)), vec![A, B, C]);
                s.expect_health(P1, 29);
                assert_eq!(def_ids(&s.pile(P1, "library")), vec![D]);
            }

            #[test]
            fn s2_4_an_empty_deck_fatigues_one_card_then_fatigue_1_and_2() {
                let mut s = scenario(json!({ "p1": { "hand": [BOOK], "library": [A] }, "p2": { "hand": [FILLER] } }));
                fixed(&mut s, 3);

                s.play(BOOK, json!({}));

                assert_eq!(def_ids(&s.hand(P1)), vec![A]);
                assert_eq!(s.count(GameEventType::Fatigue), 2);
                s.expect_health(P1, 27);
            }

            #[test]
            fn r4_r317_a_full_hand_burns_the_overflow_into_the_graveyard_which_both_players_read() {
                let mut s = scenario(json!({
                    "p1": {
                        "hand": [BOOK, FILLER, FILLER, FILLER, FILLER, FILLER, FILLER, FILLER, FILLER, FILLER],
                        "library": [A, B, C],
                    },
                    "p2": { "hand": [FILLER] },
                }));
                fixed(&mut s, 3);

                s.play(BOOK, json!({}));

                assert_eq!(s.hand(P1).len(), 10);
                assert_eq!(def_ids(&s.hand(P1)).last().map(String::as_str), Some(A));
                assert_eq!(s.count(GameEventType::Burned), 2);
                let graveyard = def_ids(&s.pile(P1, "graveyard"));
                assert!(graveyard.contains(&B.to_string()) && graveyard.contains(&C.to_string()));
                let theirs = serde_json::to_string(&s.view(P2)).unwrap();
                assert!(theirs.contains(B));
                assert!(theirs.contains(C));
                assert!(!theirs.contains(A));
            }

            #[test]
            fn r831001_r7203003_palantir_s_base_face_steals_the_1_cost_book_with_no_prompt_and_its_3_draws_are_the_opponent_s() {
                // The (1) Cost Book is the Cost Palantir answers (R7203003).
                let mut s = scenario(json!({
                    "p1": { "hand": [BOOK], "library": [A, B, C] },
                    "p2": { "hand": [FILLER], "backrow": [{ "def": PALANTIR, "faceUp": true }], "library": [D, E, F] },
                }));
                fixed(&mut s, 3);
                let book = s.card(BOOK).clone();

                s.play(BOOK, json!({}));
                assert_no_prompt(&s);
                s.expect_in_zone(PALANTIR, "graveyard");
                let stolen = s.card(book.id.as_str());
                assert_eq!(stolen.owner, P2);
                assert_eq!(stolen.zone, Zone::Graveyard { player: P2 });
                assert_eq!(def_ids(&s.hand(P2)), [FILLER, D, E, F]);
                assert_eq!(s.pile(P1, "library").len(), 3);
                assert_eq!(def_ids(&s.hand(P1)), Vec::<String>::new());
            }

            #[test]
            fn r97_the_drawn_cards_are_never_named_in_the_opponent_s_view() {
                let mut s = scenario(json!({ "p1": { "hand": [BOOK], "library": [A, B, C] }, "p2": { "hand": [FILLER] } }));
                fixed(&mut s, 3);

                s.play(BOOK, json!({}));

                let theirs = serde_json::to_string(&s.view(P2)).unwrap();
                for id in [A, B, C] {
                    assert!(!theirs.contains(id));
                }
                assert_eq!(serde_json::to_value(&s.view(P2).opponent.hand).unwrap(), json!({ "count": 3 }));
                let mine = serde_json::to_string(&s.view(P1)).unwrap();
                for id in [A, B, C] {
                    assert!(mine.contains(id));
                }
            }

            #[test]
            fn draws_2_with_no_roll() {
                assert_eq!(drawn_with_no_roll(false), 2);
            }

            #[test]
            fn r386_an_upgrade_makes_it_draw_3() {
                let mut s = scenario(json!({ "p1": { "hand": [BOOK], "library": [A, B, C, D, E] }, "p2": { "hand": [FILLER] } }));
                step_param(s.card_mut(BOOK), "draw", 1);
                s.play(BOOK, json!({}));
                assert_eq!(def_ids(&s.hand(P1)), vec![A, B, C]);
            }

            #[test]
            fn r767000_the_script_kept_for_v0_5_9f_draws_its_declared_draw_with_no_roll() {
                let old = |def: &mut CardDef| {
                    let declared: Vec<Param> = serde_json::from_value(json!([{
                        "key": "draw", "base": 3, "radiant": 6, "better": "up", "step": 1, "min": 1
                    }]))
                    .expect("v0.5.9f's draw");
                    def.params = Some(declared);
                };
                crate::under_kept_as(BOOK, script_v0_5_9f(), old, || {
                    let mut s = scenario(json!({ "p1": { "hand": [BOOK], "library": [A, B, C, D] }, "p2": { "hand": [FILLER] } }));
                    let cursor = s.state().rng_cursor;
                    s.play(BOOK, json!({}));
                    assert_eq!(def_ids(&s.hand(P1)), vec![A, B, C]);
                    assert_eq!(s.state().rng_cursor, cursor, "no roll");
                });
            }
        }

        mod radiant {
            use super::*;

            #[test]
            fn draws_4_with_no_roll() {
                assert_eq!(drawn_with_no_roll(true), 4);
            }

            #[test]
            fn s2_4_six_draws_from_a_deck_of_four_four_cards_then_fatigue_1_and_2() {
                let mut s = scenario(json!({
                    "p1": { "hand": [card_spec(BOOK, true)], "library": [A, B, C, D] },
                    "p2": { "hand": [FILLER] },
                }));
                fixed(&mut s, 6);

                s.play(BOOK, json!({}));

                assert_eq!(def_ids(&s.hand(P1)), vec![A, B, C, D]);
                s.expect_health(P1, 27);
            }

            #[test]
            fn r386_its_draw_reads_through_param() {
                let mut s = scenario(json!({
                    "p1": { "hand": [card_spec(BOOK, true)], "library": [A, B, C, D, E, F, G] },
                    "p2": { "hand": [FILLER] },
                }));
                fixed(&mut s, 7);

                s.play(BOOK, json!({}));

                assert_eq!(def_ids(&s.hand(P1)), vec![A, B, C, D, E, F, G]);
            }
        }
    }

    /// R767000: the roll of the versions before #9280.
    mod before_9280 {
        use super::*;

        #[test]
        fn r767000_draws_2_or_3_at_50_50_one_flip_of_the_rng() {
            rolled(script_before_9280(), || {
                let seen = counts(false, 200);
                let (two, three) = (seen.get(&2).copied().unwrap_or(0), seen.get(&3).copied().unwrap_or(0));
                assert_eq!(two + three, 200, "2 or 3 only: {seen:?}");
                assert!(two > 70 && three > 70, "about half each: {seen:?}");
            });
        }

        #[test]
        fn r767000_draws_4_5_or_6_at_25_50_25_two_flips_of_the_rng() {
            rolled(script_before_9280(), || {
                let seen = counts(true, 200);
                let [four, five, six] = [4, 5, 6].map(|n| seen.get(&n).copied().unwrap_or(0));
                assert_eq!(four + five + six, 200, "4 to 6 only: {seen:?}");
                assert!(five > four && five > six && four > 20 && six > 20, "25/50/25: {seen:?}");
            });
        }

        #[test]
        fn r386_r767000_an_upgrade_of_both_ends_makes_it_draw_3_or_4() {
            rolled(script_before_9280(), || {
                let mut seen: IndexSet<usize> = IndexSet::new();
                for n in 0..24 {
                    let mut s = scenario(json!({
                        "seed": format!("c024-up-{n}"),
                        "p1": { "hand": [BOOK], "library": [A, B, C, D, E] },
                        "p2": { "hand": [FILLER] },
                    }));
                    step_param(s.card_mut(BOOK), "least", 1);
                    step_param(s.card_mut(BOOK), "most", 1);
                    s.play(BOOK, json!({}));
                    seen.insert(s.hand(P1).len());
                }
                let mut seen: Vec<usize> = seen.into_iter().collect();
                seen.sort();
                assert_eq!(seen, vec![3, 4]);
            });
        }

        #[test]
        fn r767000_a_nerf_that_crossed_the_ends_rolls_between_them() {
            rolled(script_before_9280(), || {
                let mut s = scenario(json!({
                    "seed": "c024-crossed",
                    "p1": { "hand": [BOOK], "library": [A, B, C, D, E] },
                    "p2": { "hand": [FILLER] },
                }));
                set_param(s.card_mut(BOOK), "least", 4);
                s.play(BOOK, json!({}));
                assert!((3..=4).contains(&s.hand(P1).len()));
            });
        }
    }

    /// R9180000, R767000: the net luck of the roll before #9280.
    mod r9180000_net_luck {
        use super::*;

        const INITIATE: &str = "vainglorious-105";
        const MECHANIC_BREAK: &str = "vainglorious-080-5";
        const SEED: &str = "classic-024-net-luck";

        fn board(radiant: bool, extra: Value) -> Scenario {
            let mut hand = vec![card_spec(BOOK, radiant)];
            hand.extend(extra.as_array().cloned().unwrap_or_default());
            scenario(json!({
                "seed": SEED,
                "p1": { "hand": hand, "mana": 20, "library": [A, B, C, D, E, F, G] },
                "p2": { "hand": [FILLER], "library": filler(4) },
            }))
        }

        /// The cards drawn and the rng draws.
        fn read_from(s: &mut Scenario, cursor: u32) -> (usize, u32) {
            let library = s.pile(P1, "library").len();
            s.state_mut().rng_cursor = cursor;
            s.play(BOOK, json!({}));
            (library - s.pile(P1, "library").len(), s.state().rng_cursor - cursor)
        }

        /// The first cursor whose rolls, each the cards past the low end over `flips` coins, are `rolls`.
        fn cursor_rolling(flips: u32, rolls: &[i32]) -> u32 {
            cursor_where(SEED, |cursor| {
                let mut rng = Rng::new(SEED, cursor);
                rolls.iter().all(|want| (0..flips).map(|_| rng.int(2)).sum::<i32>() == *want)
            })
        }

        /// Three rolls, only the last the most.
        fn check_last_kept(board: impl Fn(bool) -> Scenario) {
            assert_eq!(read_from(&mut board(false), cursor_rolling(1, &[0, 0, 1])), (3, 3));
            assert_eq!(read_from(&mut board(true), cursor_rolling(2, &[0, 1, 2])), (6, 6));
        }

        #[test]
        fn r9180000_given_lucky_keeps_the_better_roll() {
            rolled(script_before_9280(), || {
                check_last_kept(|radiant| {
                    let mut s = board(radiant, json!([]));
                    crate::give_lucky(&mut s, BOOK, 2);
                    s
                });
            });
        }

        #[test]
        fn r9180000_high_rolling_initiates_lucky_2_rolls_twice_more() {
            rolled(script_before_9280(), || {
                check_last_kept(|radiant| {
                    let mut s = board(radiant, json!([INITIATE]));
                    s.play(INITIATE, json!({}));
                    s
                });
            });
        }

        #[test]
        fn r9180000_unlucky_1_keeps_the_worse_roll() {
            rolled(script_before_9280(), || {
                let unlucky = |radiant: bool| {
                    let mut s = board(radiant, json!([]));
                    s.card_mut(BOOK).granted_keywords.push(Keyword::Unlucky { n: 1 });
                    s
                };
                assert_eq!(read_from(&mut unlucky(false), cursor_rolling(1, &[1, 0])), (2, 2));
                assert_eq!(read_from(&mut unlucky(true), cursor_rolling(2, &[2, 0])), (4, 4));
            });
        }

        #[test]
        fn r9180000_infinite_luck_rolls_120_more() {
            rolled(script_before_9280(), || {
                for (radiant, most, flips) in [(false, 3, 1), (true, 6, 2)] {
                    let mut s = board(radiant, json!([card_spec(MECHANIC_BREAK, true)]));
                    s.play(MECHANIC_BREAK, json!({ "modes": ["Infinite luck"] }));
                    assert_eq!(read_from(&mut s, 0), (most, 121 * flips), "radiant {radiant}");
                }
            });
        }

        #[test]
        fn r9180000_r767000_with_no_luck_it_plays_as_the_kept_script() {
            crate::register_all();
            let kept = crate::history::book_of_knowledge_before_9180;
            let runs = |lucky: i32| {
                let mut seen = vec![];
                for n in 0..24 {
                    for radiant in [false, true] {
                        let mut s = board(radiant, json!([]));
                        crate::give_lucky(&mut s, BOOK, lucky);
                        seen.push((n, radiant, read_from(&mut s, n * 7), s.state().rng_cursor));
                    }
                }
                seen
            };
            let live = rolled(script_before_9280(), || runs(0));
            assert_eq!(rolled(kept(), || runs(0)), live);
            assert_eq!(rolled(kept(), || runs(2)), live, "Lucky");
        }
    }
}
