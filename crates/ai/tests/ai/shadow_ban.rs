//! The AI's shadow ban and the sweep that decides it (SPEC §9.9, R186; https://github.com/Jlore-Studios/JackiOh/blob/636d34b9a749d069264b438f761b82c9238e2bd7/docs/polish/3-ai.md B24, B25).
//!
//! B24: the table itself (and the watch list beside it). Every entry names a real non-token card and a reason starting with the sweep
//! flags that put it there; the AI never deals itself a banned card; enough cards stay unbanned for a
//! 30-card Hard deck; a banned card stays legal for every player.
//!
//! B25: `sweepFlags` raises each flag exactly at its AI_SWEEP threshold (both sides of every bound,
//! synthetic stats); one real `sweepCard` run on a plain card flags no error.

use std::cell::Cell;

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, ai_pool, js};

const FLAGS: &[&str] = &["error", "timeout", "neverPlayed", "selfHarm", "selfKill"];

/// A reason is sweep flags (`FLAGS`) joined by ", ", then ": " and a non-space (no regex in a pure crate).
fn matches_reason(reason: &str) -> bool {
    let Some((head, rest)) = reason.split_once(": ") else {
        return false;
    };
    head.split(", ").all(|flag| FLAGS.contains(&flag))
        && rest.chars().next().is_some_and(|c| !c.is_whitespace())
}

/// Every JSON number as a float, so an `f64` field written `0.0` equals `0`.
fn normalized(value: Value) -> Value {
    match value {
        Value::Number(n) => Value::from(n.as_f64().unwrap_or(f64::NAN)),
        Value::Array(items) => Value::Array(items.into_iter().map(normalized).collect()),
        Value::Object(map) => Value::Object(map.into_iter().map(|(k, v)| (k, normalized(v))).collect()),
        other => other,
    }
}

fn spread(base: Value, over: Option<&Value>) -> Value {
    let mut out = base;
    if let (Some(target), Some(Value::Object(extra))) = (out.as_object_mut(), over) {
        for (key, value) in extra {
            target.insert(key.clone(), value.clone());
        }
    }
    out
}

fn assert_match_object(actual: &Value, expected: &Value) {
    match (actual, expected) {
        (Value::Object(have), Value::Object(want)) => {
            for (key, value) in want {
                let got = have.get(key).unwrap_or(&Value::Null);
                assert_match_object(got, value);
            }
        }
        _ => assert_eq!(normalized(actual.clone()), normalized(expected.clone())),
    }
}

fn ids_of(table: &[(&str, &str)]) -> Vec<String> {
    table.iter().map(|(id, _)| id.to_string()).collect()
}

fn banned_ids() -> Vec<String> {
    SHADOW_BAN_IDS.iter().map(|id| id.to_string()).collect()
}

mod the_shadow_ban_b24 {
    use super::*;

    #[test]
    fn r186_b24_every_entry_is_a_real_non_token_card_with_a_reason_that_starts_with_its_sweep_flags() {
        jackioh_cards::register_all();
        let pool: IndexSet<String> = ai_pool().into_iter().collect();
        for &(def_id, reason) in SHADOW_BAN {
            assert!(pool.contains(def_id), "{def_id} is not a non-token card");
            assert!(matches_reason(reason), "{def_id}: {reason}");
        }
    }

    /// R7323000: a flagged card of a set the ban never takes is watched under its flags' reason; every other
    /// watch row is an at-risk one.
    #[test]
    fn r186_b24_r7323000_every_watch_row_is_a_sorted_real_card_at_risk_or_flagged_unbannable() {
        jackioh_cards::register_all();
        let pool: IndexSet<String> = ai_pool().into_iter().collect();
        for &(def_id, reason) in SHADOW_WATCH {
            assert!(pool.contains(def_id), "{def_id} is not a non-token card");
            let at_risk = reason
                .strip_prefix("at risk: ")
                .is_some_and(|rest| !rest.trim().is_empty());
            let unbannable_flagged = matches_reason(reason)
                && jackioh_engine::set_row(def_of(None, def_id).set)
                    .shadow_ban_share
                    .is_none();
            assert!(at_risk || unbannable_flagged, "{def_id}: {reason}");
        }
        for pair in SHADOW_WATCH.windows(2) {
            assert!(pair[0].0 < pair[1].0, "{} is not before {}", pair[0].0, pair[1].0);
        }
    }

    #[test]
    fn r186_b24_shadow_ban_ids_is_exactly_the_tables_keys_sorted() {
        let mut keys = ids_of(SHADOW_BAN);
        keys.sort();
        assert_eq!(banned_ids(), keys);
        assert_eq!(
            banned_ids().into_iter().collect::<IndexSet<String>>().len(),
            SHADOW_BAN_IDS.len()
        );
    }

    #[test]
    fn r186_b24_the_unbanned_pool_holds_at_least_ai_deck_min_pool_cards_enough_for_a_hard_deck() {
        jackioh_cards::register_all();
        let banned = banned_ids();
        let unbanned: Vec<String> = ai_pool().into_iter().filter(|id| !banned.contains(id)).collect();
        assert!(unbanned.len() >= AI_DECK.min_pool as usize);
        assert!(unbanned.len() >= AI_DIFFICULTY.hard.deck_size as usize);
    }

    #[test]
    fn r186_b24_build_ai_deck_never_deals_a_banned_card_over_200_seeds_at_every_tiers_size_and_cap() {
        jackioh_cards::register_all();
        let banned: IndexSet<String> = banned_ids().into_iter().collect();
        for difficulty in [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard] {
            let h = AI_DIFFICULTY[difficulty];
            for n in 1..=200 {
                let deck = build_ai_deck(
                    &mut create_rng(&format!("shadow-ban:{difficulty}:{n}"), 0),
                    h.deck_size,
                    &AiDeckOptions {
                        mana_cap: Some(h.mana_cap),
                        ..Default::default()
                    },
                );
                for id in &deck {
                    assert!(!banned.contains(id), "{difficulty} seed {n}: {id}");
                }
            }
        }
    }

    #[test]
    fn r186_b24_a_banned_card_stays_legal_for_a_humans_deck() {
        jackioh_cards::register_all();
        let banned = banned_ids();
        let others: Vec<String> = ai_pool().into_iter().filter(|id| !banned.contains(id)).collect();
        let size = DECK_SIZE as usize;
        let deck: Vec<String> = banned
            .iter()
            .take(size)
            .cloned()
            .chain(others)
            .take(size)
            .collect();
        let opponent = build_ai_deck(
            &mut create_rng("shadow-ban-legal", 0),
            DECK_SIZE,
            &AiDeckOptions::default(),
        );
        assert_eq!(deck.iter().collect::<IndexSet<_>>().len(), size);
        // Not panicking in `create_game` is the assertion (SURFACE §6.1).
        let _ = create_game(&CreateGameArgs {
            seed: "shadow-ban-legal".to_string(),
            decks: (deck, opponent),
            ..Default::default()
        });
    }
}

/// A clean `SweepStats` over seedsPerCard games, as JSON. R2425000: a turn the overrides call affordable
/// is playable too unless they give `playableTurns`.
fn stats(overrides: Value) -> Value {
    let playable = overrides
        .get("affordableTurns")
        .cloned()
        .unwrap_or_else(|| json!(0));
    spread(
        json!({
            "defId": "core-011",
            "games": AI_SWEEP.seeds_per_card,
            "drawnGames": AI_SWEEP.seeds_per_card,
            "affordableTurns": 0,
            "playableTurns": playable,
            "plays": 0,
            "errors": 0,
            "timeouts": 0,
            "rawTimeouts": 0,
            "cappedGames": 0,
            "evalDeltaSum": 0,
            "evalDeltaCount": 0,
            "losingPlays": 0,
            "winningPlays": 0,
        }),
        Some(&overrides),
    )
}

fn flags_of(stats: &Value) -> Value {
    js(sweep_flags(&json_as::<SweepStats>(stats.clone())))
}

fn half_of(stats: &Value) -> Value {
    js(half_flags(&json_as::<SweepStats>(stats.clone())))
}

mod sweep_flags_b25 {
    use super::*;

    #[test]
    fn b25_clean_stats_raise_no_flag() {
        assert_eq!(flags_of(&stats(json!({}))), json!([]));
        assert_eq!(
            flags_of(&stats(
                json!({ "affordableTurns": 10, "plays": 3, "evalDeltaSum": 30, "evalDeltaCount": 3 })
            )),
            json!([])
        );
    }

    #[test]
    fn b25_error_is_raised_by_the_first_error_and_not_before() {
        assert!(
            !flags_of(&stats(json!({ "errors": 0 })))
                .as_array()
                .is_some_and(|f| f.contains(&json!("error")))
        );
        assert_eq!(flags_of(&stats(json!({ "errors": 1 }))), json!(["error"]));
    }

    #[test]
    fn b25_timeout_is_raised_by_the_first_timeout_and_not_before() {
        assert!(
            !flags_of(&stats(json!({ "timeouts": 0 })))
                .as_array()
                .is_some_and(|f| f.contains(&json!("timeout")))
        );
        assert_eq!(flags_of(&stats(json!({ "timeouts": 1 }))), json!(["timeout"]));
    }

    #[test]
    fn b25_never_played_needs_min_affordable_turns_affordable_turns_and_no_play() {
        let at = AI_SWEEP.min_affordable_turns;
        assert_eq!(
            flags_of(&stats(json!({ "affordableTurns": at, "plays": 0 }))),
            json!(["neverPlayed"])
        );
        assert_eq!(
            flags_of(&stats(json!({ "affordableTurns": at - 1, "plays": 0 }))),
            json!([])
        );
        assert_eq!(
            flags_of(&stats(
                json!({ "affordableTurns": at, "plays": 1, "evalDeltaSum": 0, "evalDeltaCount": 1 })
            )),
            json!([])
        );
    }

    #[test]
    fn b25_self_harm_needs_a_mean_evaluation_delta_strictly_below_self_harm_delta_over_at_least_min_harm_plays_plays()
     {
        let bound = AI_SWEEP.self_harm_delta;
        let plays = AI_SWEEP.min_harm_plays as i64;
        let base = |extra: Value| {
            stats(spread(
                json!({ "affordableTurns": 5, "plays": plays }),
                Some(&extra),
            ))
        };
        assert_eq!(
            flags_of(&base(
                json!({ "evalDeltaSum": bound * plays as f64, "evalDeltaCount": plays })
            )),
            json!([])
        );
        assert_eq!(
            flags_of(&base(
                json!({ "evalDeltaSum": (bound - 1.0) * plays as f64, "evalDeltaCount": plays })
            )),
            json!(["selfHarm"])
        );
        let fewer = plays - 1;
        assert_eq!(
            flags_of(&base(
                json!({ "plays": fewer, "evalDeltaSum": (bound - 100.0) * fewer as f64, "evalDeltaCount": fewer })
            )),
            json!([])
        );
        assert_eq!(
            flags_of(&base(
                json!({ "evalDeltaSum": bound * 10.0, "evalDeltaCount": 0 })
            )),
            json!([])
        );
    }

    #[test]
    fn b25_several_flags_come_out_in_the_order_error_timeout_never_played_self_harm() {
        let all = stats(json!({
            "errors": 2,
            "timeouts": 1,
            "affordableTurns": AI_SWEEP.min_affordable_turns,
            "plays": 0,
            "evalDeltaSum": (AI_SWEEP.self_harm_delta - 10.0) * AI_SWEEP.min_harm_plays as f64,
            "evalDeltaCount": AI_SWEEP.min_harm_plays,
        }));
        assert_eq!(
            flags_of(&all),
            json!(["error", "timeout", "neverPlayed", "selfHarm"])
        );
    }

    #[test]
    #[ignore = "daily: two games; r977000_a_decision_slow_by_the_clock_and_by_the_retimer_is_a_timeout sweeps the same card over one per pull request, its errors 0"]
    fn b25_sweep_card_on_tempo_timmy_over_2_seeds_plays_2_games_and_flags_no_error() {
        jackioh_cards::register_all();
        let result = js(sweep_card(
            "core-011",
            &SweepOptions {
                seeds: Some(2),
                now: None,
                retime: None,
                tier: None,
                banned: None,
                face: None,
                first: None,
            },
        ));
        assert_eq!(result["defId"], json!("core-011"));
        assert_eq!(result["games"], json!(2));
        assert!(
            !result["flags"]
                .as_array()
                .is_some_and(|f| f.contains(&json!("error")))
        );
        assert_eq!(result["errors"], json!(0));
        assert!(result["drawnGames"].as_i64() <= result["games"].as_i64());
        let mut rest = result.clone();
        let flags = rest
            .as_object_mut()
            .and_then(|map| map.remove("flags"))
            .unwrap_or(Value::Null);
        assert_eq!(flags_of(&rest), flags);
    }
}

// every tier: a ban holds at every difficulty, so a card is judged at the fewest resources and the most

fn result(overrides: Value) -> Value {
    let base = stats(overrides.clone());
    let unswept = base["affordableTurns"].as_f64() == Some(0.0);
    let derived = json!({ "tier": "easy", "flags": flags_of(&base), "unswept": unswept });
    spread(spread(base, Some(&derived)), Some(&overrides))
}

/// A pass-2 result of `forced` at `tier` (fixture numbers): `cards[0]` is the forced card's entry unless
/// it names another defId; entries default to seedsPerCardAtRisk games.
fn pass2_of(forced: &str, tier: &str, cards: Vec<Value>, suspects: Value) -> Value {
    let cards: Vec<Value> = cards
        .into_iter()
        .map(|card| {
            stats(spread(
                json!({ "defId": forced, "games": AI_SWEEP.seeds_per_card_at_risk, "drawnGames": 0 }),
                Some(&card),
            ))
        })
        .collect();
    json!({ "forced": forced, "tier": tier, "games": AI_SWEEP.seeds_per_card_at_risk, "cards": cards, "suspects": suspects })
}

fn results(values: &[Value]) -> Vec<SweepResult> {
    values.iter().map(|value| json_as(value.clone())).collect()
}

fn passes(values: &[Value]) -> Vec<SweepPass2> {
    values.iter().map(|value| json_as(value.clone())).collect()
}

fn verdict(pass1: &[Value], pass2: &[Value]) -> Value {
    js(sweep_verdict(&results(pass1), &passes(pass2)))
}

fn reason_of(verdict: &Value) -> Option<String> {
    verdict["reason"].as_str().map(String::from)
}

/// A game in progress, the AI's seat in p1.
fn running() -> GameState {
    jackioh_cards::register_all();
    scenario(json!({
        "seed": "r390-record-play",
        "p1": { "hand": ["core-008"], "field": ["core-011"] },
        "p2": { "hand": ["core-005"], "field": ["core-008"] },
    }))
    .state()
    .clone()
}

fn finished(state: &GameState, winner: Winner) -> GameState {
    let mut out = state.clone();
    out.result = Some(GameResult {
        winner,
        reason: if winner == Winner::Draw {
            GameOverReason::TurnCap
        } else {
            GameOverReason::HeroDeath
        },
    });
    out.phase = Phase::Over;
    out
}

mod the_sweep_judges_a_card_at_every_tier_r186 {
    use super::*;

    #[test]
    fn r186_ai_sweep_sweeps_at_easy_and_at_hard() {
        let tiers: Vec<Difficulty> = AI_SWEEP.tiers.to_vec();
        assert_eq!(tiers, vec![Difficulty::Easy, Difficulty::Hard]);
    }

    #[test]
    fn r186_a_flag_at_any_tier_bans_the_card_and_the_reason_names_every_tier_that_flagged_it() {
        let at = AI_SWEEP.ban_affordable_turns;
        let easy = result(json!({ "defId": "core-078", "tier": "easy", "affordableTurns": 4, "plays": 0 }));
        let hard = result(json!({ "defId": "core-078", "tier": "hard", "affordableTurns": 5, "plays": 0 }));
        let judged = verdict(
            &[easy, hard],
            &[
                pass2_of(
                    "core-078",
                    "easy",
                    vec![json!({ "affordableTurns": at + 2 })],
                    json!([]),
                ),
                pass2_of(
                    "core-078",
                    "hard",
                    vec![json!({ "affordableTurns": at + 5 })],
                    json!([]),
                ),
            ],
        );
        assert_eq!(judged["flags"], json!(["neverPlayed"]));
        assert_eq!(judged["unswept"], json!(false));
        let reason = reason_of(&judged).unwrap_or_default();
        assert!(matches_reason(&reason), "{reason}");
        assert!(reason.contains(&format!(
            "easy: affordable in hand on {} turns and playable on {} over 24 pass-2 games, never played",
            at + 2,
            at + 2
        )));
        assert!(reason.contains(&format!(
            "hard: affordable in hand on {} turns and playable on {} over 24 pass-2 games, never played",
            at + 5,
            at + 5
        )));

        let only_hard = verdict(
            &[
                result(
                    json!({ "defId": "core-078", "tier": "easy", "affordableTurns": 6, "plays": 2, "evalDeltaSum": 4, "evalDeltaCount": 2 }),
                ),
                result(
                    json!({ "defId": "core-078", "tier": "hard", "errors": 1, "affordableTurns": 4, "plays": 1, "evalDeltaCount": 1 }),
                ),
            ],
            &[],
        );
        assert_eq!(only_hard["flags"], json!(["error"]));
        let reason = reason_of(&only_hard).unwrap_or_default();
        assert!(
            reason.starts_with("error: hard: 1 engine or search error"),
            "{reason}"
        );
        assert!(!reason.contains("easy:"));
    }

    #[test]
    fn r186_a_card_clean_at_every_tier_has_no_reason_one_never_affordable_anywhere_is_unswept_not_clean() {
        let clean = verdict(
            &[
                result(
                    json!({ "tier": "easy", "affordableTurns": 5, "plays": 3, "evalDeltaSum": 9, "evalDeltaCount": 3 }),
                ),
                result(
                    json!({ "tier": "hard", "affordableTurns": 7, "plays": 4, "evalDeltaSum": 8, "evalDeltaCount": 4 }),
                ),
            ],
            &[],
        );
        assert_match_object(&clean, &json!({ "flags": [], "unswept": false, "reason": null }));

        let never_affordable = verdict(
            &[
                result(json!({ "tier": "easy" })),
                result(json!({ "tier": "hard" })),
            ],
            &[],
        );
        assert_match_object(
            &never_affordable,
            &json!({ "flags": [], "unswept": true, "reason": null }),
        );

        let affordable_only_at_hard = verdict(
            &[
                result(json!({ "tier": "easy" })),
                result(json!({ "tier": "hard", "affordableTurns": 4, "plays": 2, "evalDeltaCount": 2 })),
            ],
            &[],
        );
        assert_eq!(affordable_only_at_hard["unswept"], json!(false));
    }

    // One test per tier, 300 s each, dealing from the frozen fixture pool (#1113) so no shadow-ban change
    // or pool rotation (#3117) re-deals them.
    //
    // Easy judges the first game that draws Ceaseless Void (100), never at four crystals (#848); a card a
    // discount brings to four will not do (GIGA Glowy Jelly Bean with R1563000's Floats, Pile On (5)).
    // Since #4285 game 1 runs past turn 25, where the Void's own discount reaches four crystals, so the
    // game plays it at its printed (100) with that discount taken off its script (`cost`).

    /// `run` with Ceaseless Void's own discount taken off, its printed (100) standing (R767000's fold).
    fn void_at_its_printed_100<T>(run: impl FnOnce() -> T) -> T {
        jackioh_cards::register_all();
        let mut void = jackioh_engine::scripts::registered_scripts()
            .get("core-100")
            .cloned()
            .expect("Ceaseless Void's script");
        void.base.cost = None;
        void.radiant.cost = None;
        let shipped: &'static jackioh_engine::ShippedCatalog =
            Box::leak(Box::new(jackioh_engine::ShippedCatalog::new(
                "kept",
                jackioh_cards::CATALOG.clone(),
                IndexMap::from([("core-100".to_string(), void)]),
            )));
        jackioh_engine::with_shipped(Some(shipped), run)
    }

    /// The most games Easy's check reads for one that draws the Void undiscounted.
    const VOID_GAMES_BOUND: i32 = 8;

    #[test]
    fn r186_ceaseless_void_100_mana_is_unswept_at_easys_four_crystals() {
        // The deal is frozen, the game is not (#848): read games 1, 2, … and judge the first that draws the
        // Void undiscounted.
        let easy = (1..=VOID_GAMES_BOUND)
            .map(|game| {
                js(void_at_its_printed_100(|| {
                    sweep_card(
                        "core-100",
                        &SweepOptions {
                            seeds: Some(1),
                            now: None,
                            retime: None,
                            tier: Some(Difficulty::Easy),
                            banned: Some(FIXTURE_BANNED_IDS),
                            face: None,
                            first: Some(game),
                        },
                    )
                }))
            })
            .find(|easy| easy["drawnGames"] == json!(1) && easy["affordableTurns"] == json!(0))
            .unwrap_or_else(|| {
                panic!("none of the first {VOID_GAMES_BOUND} games draws Ceaseless Void out of reach")
            });
        assert_eq!(easy["tier"], json!("easy"));
        assert_eq!(easy["drawnGames"], json!(1));
        assert_eq!(easy["affordableTurns"], json!(0));
        assert_eq!(easy["unswept"], json!(true));
        assert_eq!(easy["flags"], json!([]));
    }

    #[test]
    #[ignore = "daily: 16 games on Hard; r186_ceaseless_void_100_mana_is_unswept_at_easys_four_crystals judges a card by its tier's crystals per pull request"]
    fn r186_giga_glowy_jelly_bean_6_mana_is_judged_at_hards_seven_crystals() {
        jackioh_cards::register_all();
        let hard = js(sweep_card(
            "core-029",
            // Re-pinned for Stinkyscape+ (#3573): the bigger pool deals the card to Hard later.
            &SweepOptions {
                seeds: Some(16),
                now: None,
                retime: None,
                tier: Some(Difficulty::Hard),
                banned: Some(FIXTURE_BANNED_IDS),
                face: None,
                first: None,
            },
        ));
        assert_eq!(hard["tier"], json!("hard"));
        assert_eq!(hard["errors"], json!(0));
        assert!(hard["affordableTurns"].as_i64().unwrap_or(0) > 0);
        assert_eq!(hard["unswept"], json!(false));
    }
}

// #4466: every card is swept on both faces, ordinary and Radiant (dealt through a deck mark, R2702000),
// each judged over its own games, so a card mishandled only when Radiant is banned for that face.

mod both_faces_r186 {
    use super::*;

    fn quiet() -> Value {
        json!({ "affordableTurns": 4, "plays": 2, "evalDeltaCount": 2 })
    }

    fn quiet_with(over: Value) -> Value {
        spread(quiet(), Some(&over))
    }

    #[test]
    fn r186_a_card_that_errs_only_on_its_radiant_face_is_flagged_on_it_and_clear_on_the_base_face() {
        let pass1 = results(&[
            result(quiet()),
            result(quiet_with(json!({ "face": "radiant", "errors": 1 }))),
        ]);
        assert_eq!(
            face_flags("core-011", &pass1, &[], Difficulty::Easy, SweepFace::Radiant),
            vec![SweepFlag::Error]
        );
        assert!(face_flags("core-011", &pass1, &[], Difficulty::Easy, SweepFace::Base).is_empty());
        assert_eq!(
            sweep_verdict(&pass1, &[]).reason.as_deref(),
            Some("error: easy (Radiant): 1 engine or search error(s) over 8 games")
        );
    }

    #[test]
    fn r186_a_pass_2_self_kill_on_the_radiant_face_names_it_and_leaves_the_base_face_clear() {
        let pass1 = [result(quiet()), result(quiet_with(json!({ "face": "radiant" })))];
        let pass2 = [
            pass2_of("core-011", "easy", vec![quiet()], json!([])),
            pass2_of(
                "core-011",
                "easy",
                vec![json!({ "face": "radiant", "plays": 4, "losingPlays": AI_SWEEP.ban_losing_plays })],
                json!([]),
            ),
        ];
        let judged = verdict(&pass1, &pass2);
        assert_eq!(judged["flags"], json!(["selfKill"]));
        let reason = reason_of(&judged).unwrap_or_default();
        assert!(matches_reason(&reason), "{reason}");
        assert!(
            reason.starts_with("selfKill: easy (Radiant): lost the game on 4 of 4 play(s)"),
            "{reason}"
        );
        assert!(!reason.contains("easy: "), "{reason}");
        assert!(
            face_flags(
                "core-011",
                &results(&pass1),
                &passes(&pass2),
                Difficulty::Easy,
                SweepFace::Base
            )
            .is_empty()
        );
        assert_eq!(
            face_flags(
                "core-011",
                &results(&pass1),
                &passes(&pass2),
                Difficulty::Easy,
                SweepFace::Radiant
            ),
            vec![SweepFlag::SelfKill]
        );
    }

    #[test]
    fn r186_a_card_flagged_on_both_faces_lists_each_face() {
        let judged = verdict(
            &[
                result(quiet_with(json!({ "errors": 1 }))),
                result(quiet_with(json!({ "face": "radiant", "errors": 2 }))),
            ],
            &[],
        );
        assert_eq!(judged["flags"], json!(["error"]));
        assert_eq!(
            reason_of(&judged).as_deref(),
            Some(
                "error: easy: 1 engine or search error(s) over 8 games; easy (Radiant): 2 engine or search error(s) over 8 games"
            )
        );
    }

    #[test]
    fn r186_pass_2_stats_add_a_face_over_its_own_entries_and_filler_counts_for_its_base_face() {
        let pass2 = passes(&[
            pass2_of(
                "core-011",
                "easy",
                vec![json!({ "plays": 3 }), json!({ "defId": "core-078", "plays": 1 })],
                json!([]),
            ),
            pass2_of(
                "core-011",
                "easy",
                vec![
                    json!({ "face": "radiant", "plays": 5 }),
                    json!({ "defId": "core-078", "plays": 2 }),
                ],
                json!([]),
            ),
        ]);
        let base = pass2_stats(&pass2, "core-011", Difficulty::Easy, SweepFace::Base);
        let radiant = pass2_stats(&pass2, "core-011", Difficulty::Easy, SweepFace::Radiant);
        assert_eq!((base.plays, base.face), (3, SweepFace::Base));
        assert_eq!((radiant.plays, radiant.face), (5, SweepFace::Radiant));
        let filler = pass2_stats(&pass2, "core-078", Difficulty::Easy, SweepFace::Base);
        assert_eq!(
            (filler.plays, filler.games),
            (3, 2 * AI_SWEEP.seeds_per_card_at_risk)
        );
        assert_eq!(
            pass2_stats(&pass2, "core-078", Difficulty::Easy, SweepFace::Radiant).games,
            0
        );
    }

    #[test]
    fn r186_a_base_line_has_no_face_key_a_radiant_line_names_it_and_an_old_line_reads_as_base() {
        let base: SweepResult = json_as(result(quiet()));
        assert_eq!(base.face, SweepFace::Base);
        assert!(js(&base).get("face").is_none());
        let radiant: SweepResult = json_as(result(quiet_with(json!({ "face": "radiant" }))));
        assert_eq!(radiant.face, SweepFace::Radiant);
        assert_eq!(js(&radiant)["face"], json!("radiant"));
        let old: SweepResult = serde_json::from_value(json!({
            "defId": "core-030", "games": 8, "drawnGames": 6, "affordableTurns": 5, "plays": 3, "errors": 0,
            "timeouts": 0, "evalDeltaSum": 12.5, "evalDeltaCount": 3, "tier": "easy", "flags": [], "unswept": false,
        }))
        .expect("an old pass-1 line reads");
        assert_eq!(old.face, SweepFace::Base);
        assert_eq!(SweepFace::ALL, [SweepFace::Base, SweepFace::Radiant]);
        assert_eq!(
            (SweepFace::Base.to_string(), SweepFace::Radiant.to_string()),
            ("base".to_string(), "radiant".to_string())
        );
    }

    /// A game of `core-011`'s Radiant pass-2 sweep that ends early (game 1 is a whole long one).
    const SHORT_RADIANT_GAME: i32 = 2;

    /// One real pass-2 game on the Radiant face, every pool card at risk: the deck mark is accepted (a
    /// refused one would panic), the forced card counts for its Radiant face, fillers for their base face.
    #[test]
    fn r186_a_real_radiant_pass_2_game_errs_nowhere_and_counts_filler_for_its_base_face() {
        let pool = ai_pool();
        let pass2 = sweep_at_risk(
            "core-011",
            &pool,
            &[],
            &SweepOptions {
                seeds: Some(1),
                now: None,
                retime: None,
                tier: Some(Difficulty::Easy),
                banned: None,
                face: Some(SweepFace::Radiant),
                first: Some(SHORT_RADIANT_GAME),
            },
        );
        assert_eq!(pass2.cards[0].def_id, "core-011");
        assert_eq!(pass2.cards[0].face, SweepFace::Radiant);
        assert_eq!((pass2.cards[0].games, pass2.cards[0].errors), (1, 0));
        assert!(pass2.cards.len() > 1, "the AI was dealt filler");
        assert!(
            pass2.cards[1..]
                .iter()
                .all(|card| card.face == SweepFace::Base && card.def_id != "core-011")
        );
        assert!(pass2.suspects.is_empty(), "{:?}", pass2.suspects);
    }

    #[test]
    fn r186_an_undealable_card_swept_on_its_radiant_face_errs_on_that_face() {
        jackioh_cards::register_all();
        let options = SweepOptions {
            seeds: Some(2),
            now: None,
            retime: None,
            tier: Some(Difficulty::Easy),
            banned: None,
            face: Some(SweepFace::Radiant),
            first: None,
        };
        // build_ai_deck refuses a non-card id, so no game is played: each is an error.
        let first = sweep_card("nonesuch-001", &options);
        assert_eq!(first.face, SweepFace::Radiant);
        assert_eq!((first.games, first.errors), (2, 2));
        assert_eq!(first.flags, vec![SweepFlag::Error]);
        assert_eq!(js(&first)["face"], json!("radiant"));

        let second = sweep_at_risk("nonesuch-001", &["nonesuch-001".to_string()], &[], &options);
        assert_eq!(second.cards.len(), 1);
        assert_eq!(second.cards[0].face, SweepFace::Radiant);
        assert_eq!(second.cards[0].errors, 2);
        assert_eq!(
            sweep_verdict(&[first], &[second]).reason.as_deref(),
            Some("error: easy (Radiant): 4 engine or search error(s) over 4 games")
        );
    }
}

// R390: two passes. Pass 1 finds the cards at risk, pass 2 sweeps them again with more games and deals
// them more often as filler; a judgement ban needs pass 2's numbers. Fixtures, plus one real pass-2 game.

mod the_two_pass_sweep_r390 {
    use super::*;

    #[test]
    fn r390_r6567000_pass_2s_numbers_24_games_per_at_risk_card_and_tier_at_risk_filler_x4_bans_at_6_affordable_turns_and_8_plays()
     {
        // R6567000: pass 1 plays 8 games per card per tier.
        assert_eq!(AI_SWEEP.seeds_per_card as i64, 8); // R6567000
        // R390: pass 1's floors put a card at risk at half strength.
        assert_eq!(AI_SWEEP.min_affordable_turns as i64, 3); // R390, R2425000
        assert_eq!(AI_SWEEP.min_harm_plays as i64, 4); // R390
        assert_eq!(AI_SWEEP.min_losing_plays as i64, 2); // R390
        // R390: pass 2's bans need the full counts, 6 playable turns, 8 plays, 4 lost games.
        assert_eq!(AI_SWEEP.ban_affordable_turns as i64, 6); // R390, R2425000
        assert_eq!(AI_SWEEP.ban_harm_plays as i64, 8); // R390
        assert_eq!(AI_SWEEP.self_harm_delta, -40.0); // R6567000
        assert_eq!(AI_SWEEP.ban_losing_plays as i64, 4); // R390
        // R390: pass 2 plays 24 games per at-risk card with filler weight x4.
        assert_eq!(AI_SWEEP.seeds_per_card_at_risk as i64, 24); // R390
        assert_eq!(AI_SWEEP.at_risk_boost as f64, 4.0); // R390
        // R977000: a timeout is a decision over 2,000 ms or a game past 600 actions.
        assert_eq!(AI_SWEEP.decision_ms as i64, 2000); // R977000
        assert_eq!(AI_SWEEP.max_actions as i64, 600); // R977000
        // R5248000: a re-timed decision counts only over decisionMs x this margin.
        assert_eq!(AI_SWEEP.retime_margin, 1.25); // R5248000
        assert_eq!(
            AI_SWEEP.ban_affordable_turns as i64,
            2 * AI_SWEEP.min_affordable_turns as i64
        );
        assert_eq!(AI_SWEEP.ban_harm_plays as i64, 2 * AI_SWEEP.min_harm_plays as i64);
    }

    #[test]
    fn r390_at_risk_is_a_flag_at_half_strength_affordable_on_min_affordable_turns_turns_and_played_at_most_once_or_a_mean_below_half_of_self_harm_delta()
     {
        let at = AI_SWEEP.min_affordable_turns;
        assert_eq!(
            half_of(&stats(json!({ "affordableTurns": at, "plays": 0 }))),
            json!(["neverPlayed"])
        );
        assert_eq!(
            half_of(&stats(
                json!({ "affordableTurns": at, "plays": 1, "evalDeltaCount": 1 })
            )),
            json!(["neverPlayed"])
        );
        assert_eq!(
            half_of(&stats(
                json!({ "affordableTurns": at, "plays": 2, "evalDeltaCount": 2 })
            )),
            json!([])
        );
        assert_eq!(
            half_of(&stats(json!({ "affordableTurns": at - 1, "plays": 0 }))),
            json!([])
        );
        let half = AI_SWEEP.self_harm_delta / 2.0;
        assert_eq!(
            half_of(&stats(
                json!({ "affordableTurns": 9, "plays": 2, "evalDeltaSum": (half - 1.0) * 2.0, "evalDeltaCount": 2 })
            )),
            json!(["selfHarm"])
        );
        assert_eq!(
            half_of(&stats(
                json!({ "affordableTurns": 9, "plays": 2, "evalDeltaSum": half * 2.0, "evalDeltaCount": 2 })
            )),
            json!([])
        );
        assert_eq!(
            half_of(&stats(
                json!({ "affordableTurns": 9, "plays": 1, "evalDeltaSum": half - 1.0, "evalDeltaCount": 1 })
            )),
            json!(["neverPlayed", "selfHarm"])
        );
    }

    #[test]
    fn r390_the_at_risk_list_is_a_pure_function_of_pass_1s_results_the_ban_and_the_watch_list_sorted() {
        let pass1 = vec![
            result(
                json!({ "defId": "core-030", "tier": "easy", "affordableTurns": 5, "plays": 1, "evalDeltaCount": 1 }),
            ),
            result(
                json!({ "defId": "core-030", "tier": "hard", "affordableTurns": 9, "plays": 6, "evalDeltaCount": 6 }),
            ),
            result(
                json!({ "defId": "core-011", "tier": "easy", "affordableTurns": 9, "plays": 6, "evalDeltaCount": 6 }),
            ),
            result(
                json!({ "defId": "core-012", "tier": "hard", "affordableTurns": 9, "plays": 3, "evalDeltaSum": -90, "evalDeltaCount": 3 }),
            ),
        ];
        let ban: &[(&str, &str)] = &[(
            "core-099",
            "neverPlayed: easy: affordable in hand on 21 turns, never played",
        )];
        let watch: &[(&str, &str)] = &[(
            "classic-020",
            "at risk: easy: pass 1 affordable on 4 turns over 8 games, played 1 time(s)",
        )];
        assert_eq!(
            at_risk_ids(&results(&pass1), ban, watch),
            vec!["classic-020", "core-012", "core-030", "core-099"]
        );
        let mut reversed = pass1.clone();
        reversed.reverse();
        assert_eq!(
            at_risk_ids(&results(&reversed), ban, watch),
            at_risk_ids(&results(&pass1), ban, watch)
        );
        assert_eq!(at_risk_ids(&[], &[], &[]), Vec::<String>::new());
        let at_risk = at_risk_ids(&[], SHADOW_BAN, SHADOW_WATCH);
        for id in banned_ids().into_iter().chain(ids_of(SHADOW_WATCH)) {
            assert!(at_risk.contains(&id), "{id}");
        }
    }

    #[test]
    fn r390_pass_2s_filler_keeps_out_the_cards_banned_for_error_or_timeout_and_lifts_the_ban_for_never_played_and_self_harm()
     {
        let ban: &[(&str, &str)] = &[
            (
                "core-042",
                "neverPlayed: hard: affordable in hand on 21 turns, never played",
            ),
            (
                "core-051",
                "error, neverPlayed: easy: 1 engine or search error(s) over 8 games, affordable in hand on 4 turns, never played",
            ),
            (
                "core-055",
                "timeout: hard: 1 decision(s) re-timed over 2500 ms, 0 game(s) past 600 actions",
            ),
            (
                "core-057",
                "selfHarm: easy: mean evaluate change -60.0 over 9 play(s) over 24 pass-2 games",
            ),
        ];
        let core_051 = ban
            .iter()
            .find(|(id, _)| *id == "core-051")
            .map(|(_, reason)| *reason)
            .unwrap_or("");
        assert_eq!(js(ban_flags(core_051)), json!(["error", "neverPlayed"]));
        let pass1 = results(&[
            result(json!({ "defId": "classic-003", "errors": 2 })),
            result(json!({ "defId": "classic-004", "timeouts": 1 })),
            result(json!({ "defId": "classic-005", "affordableTurns": 5 })),
        ]);
        assert_eq!(
            pass2_keep_out(&pass1, ban),
            vec!["classic-003", "classic-004", "core-051", "core-055"]
        );
    }

    #[test]
    fn r390_pass_1_alone_never_bans_for_never_played_or_self_harm_however_strong_its_numbers_error_and_timeout_ban_as_before()
     {
        let strong = result(json!({
            "defId": "core-078",
            "affordableTurns": 30,
            "plays": 0,
            "evalDeltaSum": AI_SWEEP.self_harm_delta * 100.0,
            "evalDeltaCount": 10,
        }));
        assert_eq!(strong["flags"], json!(["neverPlayed", "selfHarm"]));
        assert_match_object(&verdict(&[strong], &[]), &json!({ "flags": [], "reason": null }));
        assert_eq!(
            verdict(&[result(json!({ "defId": "core-078", "errors": 1 }))], &[])["flags"],
            json!(["error"])
        );
        assert_eq!(
            verdict(&[result(json!({ "defId": "core-078", "timeouts": 1 }))], &[])["flags"],
            json!(["timeout"])
        );
    }

    #[test]
    fn r390_r601_never_played_needs_6_affordable_turns_and_no_play_over_pass_2s_games_at_that_tier_forced_and_filler_games_summed()
     {
        let at = AI_SWEEP.ban_affordable_turns;
        let p1 = vec![result(json!({ "defId": "core-078", "affordableTurns": 4 }))];
        let reason = |pass2: Vec<Value>| -> Option<String> { reason_of(&verdict(&p1, &pass2)) };
        assert!(
            reason(vec![pass2_of(
                "core-078",
                "easy",
                vec![json!({ "affordableTurns": at })],
                json!([])
            )])
            .is_some_and(|text| text.starts_with("neverPlayed: easy: "))
        );
        assert_eq!(
            reason(vec![pass2_of(
                "core-078",
                "easy",
                vec![json!({ "affordableTurns": at - 1 })],
                json!([])
            )]),
            None
        );
        assert_eq!(
            reason(vec![pass2_of(
                "core-078",
                "easy",
                vec![json!({ "affordableTurns": at + 9, "plays": 1, "evalDeltaCount": 1 })],
                json!([])
            )]),
            None
        );
        let own = pass2_of(
            "core-078",
            "easy",
            vec![json!({ "affordableTurns": at / 2 })],
            json!([]),
        );
        let filler = pass2_of(
            "core-030",
            "easy",
            vec![
                json!({ "defId": "core-030", "affordableTurns": 9, "plays": 4, "evalDeltaCount": 4 }),
                json!({ "defId": "core-078", "games": 5, "affordableTurns": at / 2 }),
            ],
            json!([]),
        );
        assert_eq!(reason(vec![own.clone()]), None);
        assert_eq!(
            reason(vec![own.clone(), filler.clone()]),
            Some(format!(
                "neverPlayed: easy: affordable in hand on {at} turns and playable on {at} over 29 pass-2 games, never played"
            ))
        );
        let played = pass2_of(
            "core-030",
            "easy",
            vec![
                json!({ "defId": "core-030" }),
                json!({ "defId": "core-078", "games": 1, "plays": 1, "evalDeltaCount": 1 }),
            ],
            json!([]),
        );
        assert_eq!(reason(vec![own, filler, played]), None);
        assert_eq!(
            reason(vec![
                pass2_of(
                    "core-078",
                    "hard",
                    vec![json!({ "affordableTurns": at - 1 })],
                    json!([])
                ),
                pass2_of(
                    "core-078",
                    "easy",
                    vec![json!({ "affordableTurns": at - 1 })],
                    json!([])
                ),
            ]),
            None
        );
    }

    #[test]
    fn r390_r601_self_harm_needs_8_plays_over_pass_2s_games_averaging_below_self_harm_delta() {
        let plays = AI_SWEEP.ban_harm_plays as i64;
        let bound = AI_SWEEP.self_harm_delta;
        let p1 = vec![result(json!({
            "defId": "core-078",
            "affordableTurns": 4,
            "plays": 2,
            "evalDeltaSum": bound * 2.0,
            "evalDeltaCount": 2,
        }))];
        let harm = |count: i64, each: f64| -> Option<String> {
            reason_of(&verdict(
                &p1,
                &[pass2_of(
                    "core-078",
                    "hard",
                    vec![
                        json!({ "affordableTurns": 20, "plays": count, "evalDeltaSum": each * count as f64, "evalDeltaCount": count }),
                    ],
                    json!([]),
                )],
            ))
        };
        assert_eq!(
            harm(plays, bound - 1.0),
            Some(
                "selfHarm: hard: mean evaluate change -41.0 over 8 play(s) that did not end the game over 24 pass-2 games"
                    .to_string()
            )
        );
        assert_eq!(harm(plays - 1, bound - 100.0), None);
        assert_eq!(harm(plays, bound), None);
    }

    #[test]
    fn r390_an_error_or_timeout_bans_only_its_games_forced_card_at_risk_filler_of_that_game_is_a_suspect_banned_only_if_its_own_games_repeat_it()
     {
        let seed = "sweep2:easy:core-030:7";
        let suspect =
            json!({ "defId": "core-078", "seed": seed, "forced": "core-030", "errors": 1, "timeouts": 0 });
        let forced = pass2_of(
            "core-030",
            "easy",
            vec![
                json!({ "errors": 1, "affordableTurns": 9, "plays": 5, "evalDeltaCount": 5 }),
                json!({ "defId": "core-078", "games": 3, "affordableTurns": 2, "plays": 1, "evalDeltaCount": 1 }),
            ],
            json!([suspect]),
        );
        assert_eq!(
            verdict(
                &[result(
                    json!({ "defId": "core-030", "affordableTurns": 4, "plays": 2, "evalDeltaCount": 2 })
                )],
                std::slice::from_ref(&forced)
            )["flags"],
            json!(["error"])
        );
        let filler_own = pass2_of(
            "core-078",
            "easy",
            vec![json!({ "affordableTurns": 9, "plays": 4, "evalDeltaCount": 4 })],
            json!([]),
        );
        let p1 = vec![result(
            json!({ "defId": "core-078", "affordableTurns": 4, "plays": 1, "evalDeltaCount": 1 }),
        )];
        assert_eq!(verdict(&p1, &[forced.clone(), filler_own])["flags"], json!([]));
        let repeated = pass2_of(
            "core-078",
            "easy",
            vec![json!({ "errors": 1, "affordableTurns": 9, "plays": 4, "evalDeltaCount": 4 })],
            json!([]),
        );
        assert_match_object(
            &verdict(&p1, &[forced.clone(), repeated.clone()]),
            &json!({ "flags": ["error"] }),
        );
        assert_eq!(
            reason_of(&verdict(&p1, &[forced, repeated])),
            Some("error: easy: 1 engine or search error(s) over 35 games".to_string())
        );
    }

    #[test]
    fn r390_r600_the_watch_list_holds_the_cards_at_risk_by_their_own_numbers_that_were_not_banned_with_those_numbers()
     {
        let p1 = vec![result(
            json!({ "defId": "core-078", "affordableTurns": 4, "plays": 1, "evalDeltaCount": 1 }),
        )];
        let cleared = verdict(
            &p1,
            &[pass2_of(
                "core-078",
                "easy",
                vec![json!({ "affordableTurns": 20, "plays": 7, "evalDeltaCount": 7 })],
                json!([]),
            )],
        );
        assert_eq!(cleared["reason"], Value::Null);
        assert_eq!(
            cleared["watch"],
            json!(
                "at risk: easy: pass 1 affordable on 4 turns and playable on 4 over 8 games, played 1 time(s), mean evaluate change 0.0; pass 2 cleared: 7 plays over 24 games"
            )
        );
        let clean = verdict(
            &[result(
                json!({ "defId": "core-099", "affordableTurns": 6, "plays": 4, "evalDeltaCount": 4 }),
            )],
            &[pass2_of(
                "core-099",
                "easy",
                vec![json!({ "affordableTurns": 20, "plays": 9, "evalDeltaCount": 9 })],
                json!([]),
            )],
        );
        assert_match_object(&clean, &json!({ "reason": null, "watch": null }));
        let second = verdict(
            &[result(
                json!({ "defId": "core-099", "affordableTurns": 6, "plays": 4, "evalDeltaCount": 4 }),
            )],
            &[pass2_of(
                "core-099",
                "easy",
                vec![json!({ "affordableTurns": 5, "plays": 1, "evalDeltaCount": 1 })],
                json!([]),
            )],
        );
        let watch = second["watch"].as_str().unwrap_or_default();
        assert!(
            watch.starts_with("at risk: easy: pass 2 affordable on 5 turns and playable on 5 over 24 games, played 1 time(s)"),
            "{watch}"
        );
        assert_match_object(
            &verdict(
                &p1,
                &[pass2_of(
                    "core-078",
                    "easy",
                    vec![json!({ "affordableTurns": 9 })],
                    json!([]),
                )],
            ),
            &json!({ "flags": ["neverPlayed"], "watch": null }),
        );
    }

    /// #6771 a face pass 1 put at risk and pass 2 cleared keeps its pass-1 numbers and names the pass-2
    /// plays and games that cleared it; one pass 2 still flags, and one neither pass flagged, read as before.
    #[test]
    fn sweep_verdict_names_pass_2_games_that_cleared_a_half_flag() {
        let never = json!({ "defId": "core-078", "affordableTurns": 12, "plays": 0 });
        let pass1 = [result(never.clone())];
        let pass1_text = "pass 1 affordable on 12 turns and playable on 12 over 8 games, never played";

        let cleared = verdict(
            &pass1,
            &[pass2_of(
                "core-078",
                "easy",
                vec![json!({ "affordableTurns": 40, "plays": 12, "evalDeltaCount": 12, "games": 24 })],
                json!([]),
            )],
        );
        assert_eq!(cleared["reason"], Value::Null);
        assert_eq!(
            cleared["watch"],
            json!(format!(
                "at risk: easy: {pass1_text}; pass 2 cleared: 12 plays over 24 games"
            ))
        );

        let still = verdict(
            &pass1,
            &[pass2_of(
                "core-078",
                "easy",
                vec![json!({ "affordableTurns": 5, "plays": 1, "evalDeltaCount": 1 })],
                json!([]),
            )],
        );
        assert_eq!(
            still["watch"],
            json!(format!(
                "at risk: easy: {pass1_text}; pass 2 affordable on 5 turns and playable on 5 over 24 games, played 1 time(s), mean evaluate change 0.0"
            ))
        );

        assert_eq!(
            verdict(&pass1, &[])["watch"],
            json!(format!("at risk: easy: {pass1_text}"))
        );

        let quiet = verdict(
            &[result(
                json!({ "defId": "core-078", "affordableTurns": 20, "plays": 7, "evalDeltaCount": 7 }),
            )],
            &[pass2_of(
                "core-078",
                "easy",
                vec![json!({ "affordableTurns": 20, "plays": 7, "evalDeltaCount": 7 })],
                json!([]),
            )],
        );
        assert_eq!(quiet["watch"], Value::Null);
    }

    #[test]
    fn r390_a_pass_2_result_comes_through_json_whole_so_slices_join_in_report() {
        let fixture = pass2_of(
            "core-078",
            "easy",
            vec![json!({ "affordableTurns": 3 })],
            json!([{ "defId": "core-030", "seed": "sweep2:easy:core-078:1", "forced": "core-078", "errors": 0, "timeouts": 1 }]),
        );
        let typed: SweepPass2 = json_as(fixture.clone());
        let text = serde_json::to_string(&typed).expect("serializable");
        let back: Value = serde_json::from_str(&text).expect("parses");
        assert_eq!(normalized(back), normalized(fixture));
    }

    #[test]
    fn r390_a_real_pass_2_game_named_seed_boosted_at_risk_filler_the_ban_lifted_for_judgement_bans_and_kept_for_bugs_timeouts_charged_to_the_forced_card_and_listed_against_the_filler()
     {
        // `lifted` plays the judgement bans (at risk, lifted, dealt as filler), `keep_out` the bug bans,
        // never dealt. A fake clock makes every decision 2.5 s long.
        jackioh_cards::register_all();
        let keep_out: Vec<String> = ai_pool()
            .into_iter()
            .filter(|id| id != "classic-013")
            .take(10)
            .collect();
        // Every other pool card is a judgement ban, so the filler dealt is a lifted one (#4375).
        let lifted: Vec<String> = ai_pool()
            .into_iter()
            .filter(|id| id != "classic-013" && !keep_out.contains(id))
            .collect();
        let mut at_risk: Vec<String> = lifted
            .iter()
            .cloned()
            .chain(keep_out.iter().cloned())
            .chain(["classic-013".to_string()])
            .collect();
        at_risk.sort();
        let clock = Cell::new(0.0_f64);
        let now = || {
            clock.set(clock.get() + 2500.0);
            clock.get()
        };
        let timed = js(sweep_at_risk(
            "classic-013",
            &at_risk,
            &keep_out,
            &SweepOptions {
                seeds: Some(1),
                now: Some(&now),
                retime: None,
                tier: Some(Difficulty::Easy),
                banned: None,
                face: None,
                first: None,
            },
        ));
        assert_eq!(timed["forced"], json!("classic-013"));
        assert_eq!(timed["games"], json!(1));
        let cards = timed["cards"].as_array().cloned().unwrap_or_default();
        let ids: Vec<String> = cards
            .iter()
            .map(|card| card["defId"].as_str().unwrap_or_default().to_string())
            .collect();
        assert_eq!(ids.first().map(String::as_str), Some("classic-013"));
        for id in &ids {
            assert!(at_risk.contains(id), "{id}");
        }
        for id in &keep_out {
            assert!(!ids.contains(id), "{id}");
        }
        assert!(
            ids.iter().any(|id| lifted.contains(id)),
            "dealt: {}",
            ids.join(", ")
        );

        let forced = cards.first().cloned().unwrap_or(Value::Null);
        let filler: Vec<Value> = cards.iter().skip(1).cloned().collect();
        assert!(forced["timeouts"].as_i64().unwrap_or(0) > 0);
        for card in &filler {
            assert_match_object(card, &json!({ "games": 1, "errors": 0, "timeouts": 0 }));
        }
        let suspects = timed["suspects"].as_array().cloned().unwrap_or_default();
        let suspect_ids: Vec<Value> = suspects.iter().map(|entry| entry["defId"].clone()).collect();
        let filler_ids: Vec<Value> = filler.iter().map(|card| card["defId"].clone()).collect();
        assert_eq!(suspect_ids, filler_ids);
        for entry in &suspects {
            assert_match_object(
                entry,
                &json!({ "seed": "sweep2:easy:classic-013:1", "forced": "classic-013", "errors": 0, "timeouts": forced["timeouts"] }),
            );
        }

        // Without a clock the deal and play are the same: the clock only measures.
        let plain = js(sweep_at_risk(
            "classic-013",
            &at_risk,
            &keep_out,
            &SweepOptions {
                seeds: Some(1),
                now: None,
                retime: None,
                tier: Some(Difficulty::Easy),
                banned: None,
                face: None,
                first: None,
            },
        ));
        assert_eq!(plain["suspects"], json!([]));
        let untimed = |cards: &Value| -> Vec<Value> {
            cards
                .as_array()
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .map(|card| spread(card, Some(&json!({ "timeouts": 0, "rawTimeouts": 0 }))))
                .collect()
        };
        assert_eq!(untimed(&plain["cards"]), untimed(&timed["cards"]));
    }
}

/// R977000: a decision the sweep's clock finds slow is timed again by the caller's `retime`; only one
/// still slow is a timeout; `rawTimeouts` keeps the clock's count.
mod a_slow_decision_timed_again_r977000 {
    use super::*;

    /// `sweep` run with a clock making the AI's first decision, and no other, slower than decisionMs, and a
    /// re-timer answering `still_slow`: the answer, decisions handed out, last budget. The re-timer only
    /// records (a panic in it would count as a controller error); callers assert after, with `errors` 0.
    fn with_one_slow_decision<T>(
        still_slow: bool,
        sweep: impl FnOnce(&SweepOptions<'_>) -> T,
    ) -> (T, i32, Option<SearchBudget>) {
        let clock = Cell::new(0.0_f64);
        let handed = Cell::new(0);
        let budget = Cell::new(None);
        // Each call moves past decisionMs until the re-timer first gets a decision, then stands still.
        let now = || {
            if handed.get() == 0 {
                clock.set(clock.get() + f64::from(AI_SWEEP.decision_ms) + 1.0);
            }
            clock.get()
        };
        let retime = |slow: &SlowDecision<'_>| {
            handed.set(handed.get() + 1);
            budget.set(Some(slow.budget));
            still_slow
        };
        let out = sweep(&SweepOptions {
            seeds: Some(1),
            now: Some(&now),
            retime: Some(&retime),
            tier: Some(Difficulty::Easy),
            banned: None,
            face: None,
            first: None,
        });
        (out, handed.get(), budget.get())
    }

    /// A game of `core-011`'s sweep that ends early: one slow decision needs no whole long game.
    const SHORT_SWEEP_GAME: i32 = 5;

    #[test]
    #[ignore = "daily: the same rule in pass 1; r977000_pass_2_charges_both_counts_to_the_forced_card holds it in pass 2 per pull request"]
    fn r977000_a_decision_the_clock_found_slow_and_the_retimer_found_fast_is_a_raw_timeout_not_a_timeout() {
        jackioh_cards::register_all();
        let (result, handed, budget) =
            with_one_slow_decision(false, |options| sweep_card("core-011", options));
        assert_eq!(handed, 1);
        assert_eq!(budget, Some(AI_GATE_BUDGET));
        assert_eq!(result.errors, 0);
        assert_eq!((result.timeouts, result.raw_timeouts), (0, 1));
        assert!(!result.flags.contains(&SweepFlag::Timeout));
        let json = js(&result);
        assert_eq!(json["rawTimeouts"], json!(1));
        assert_eq!(json["timeouts"], json!(0));
    }

    #[test]
    fn r977000_a_decision_slow_by_the_clock_and_by_the_retimer_is_a_timeout() {
        jackioh_cards::register_all();
        let (result, handed, _) = with_one_slow_decision(true, |options| {
            let short = SweepOptions {
                first: Some(SHORT_SWEEP_GAME),
                ..*options
            };
            sweep_card("core-011", &short)
        });
        assert_eq!(handed, 1);
        assert_eq!(result.errors, 0);
        assert_eq!((result.timeouts, result.raw_timeouts), (1, 1));
        assert!(result.flags.contains(&SweepFlag::Timeout));
        assert_eq!(
            sweep_verdict(&[result], &[]).reason,
            Some(format!(
                "timeout: easy: 1 decision(s) re-timed over {} ms, 0 game(s) past {} actions",
                retime_limit_ms(),
                AI_SWEEP.max_actions
            ))
        );
    }

    #[test]
    fn a_line_names_its_first_re_timed_slow_decision_by_seed_turn_and_decision() {
        jackioh_cards::register_all();
        let clock = Cell::new(0.0_f64);
        let count = Cell::new(0);
        let handed = Cell::new(Vec::new());
        // Slow until the re-timer has had three decisions, of which it finds only the first fast.
        let now = || {
            if count.get() < 3 {
                clock.set(clock.get() + f64::from(AI_SWEEP.decision_ms) + 1.0);
            }
            clock.get()
        };
        let retime = |slow: &SlowDecision<'_>| {
            let mut positions = handed.take();
            positions.push((slow.state.seed.clone(), slow.state.turn));
            handed.set(positions);
            count.set(count.get() + 1);
            count.get() > 1
        };
        let result = sweep_card(
            "core-011",
            &SweepOptions {
                seeds: Some(1),
                now: Some(&now),
                retime: Some(&retime),
                tier: Some(Difficulty::Easy),
                first: Some(SHORT_SWEEP_GAME),
                ..SweepOptions::default()
            },
        );
        let handed = handed.into_inner();
        assert_eq!(result.errors, 0);
        assert_eq!(handed.len(), 3);
        assert_eq!((result.timeouts, result.raw_timeouts), (2, 3));
        let (seed, turn) = handed[1].clone();
        assert_eq!(seed, format!("sweep:easy:core-011:{SHORT_SWEEP_GAME}"));
        assert_eq!(
            result.first_slow,
            Some(SweepFirstSlow {
                seed: seed.clone(),
                turn,
                decision: 2
            })
        );
        assert_eq!(
            js(&result)["firstSlow"],
            json!({ "seed": seed, "turn": turn, "decision": 2 })
        );
        assert_eq!(
            sweep_verdict(&[result], &[]).reason,
            Some(format!(
                "timeout: easy: 2 decision(s) re-timed over {} ms, 0 game(s) past {} actions",
                retime_limit_ms(),
                AI_SWEEP.max_actions
            ))
        );
    }

    #[test]
    fn r977000_pass_2_charges_both_counts_to_the_forced_card() {
        jackioh_cards::register_all();
        let (pass2, handed, _) = with_one_slow_decision(false, |options| {
            sweep_at_risk("core-011", &["core-011".to_string()], &[], options)
        });
        assert_eq!(handed, 1);
        assert_eq!(pass2.cards[0].def_id, "core-011");
        assert_eq!((pass2.cards[0].timeouts, pass2.cards[0].raw_timeouts), (0, 1));
        assert_eq!(pass2.first_slow, None);
        assert!(js(&pass2).get("firstSlow").is_none());
        assert_eq!(
            pass2_stats(&[pass2], "core-011", Difficulty::Easy, SweepFace::Base).raw_timeouts,
            1
        );
    }

    #[test]
    #[ignore = "daily: a game with every decision slow; r977000_a_decision_slow_by_the_clock_and_by_the_retimer_is_a_timeout counts one slow decision per pull request"]
    fn r977000_without_a_retimer_every_decision_the_clock_found_slow_is_a_timeout() {
        jackioh_cards::register_all();
        let clock = Cell::new(0.0_f64);
        let slow = || {
            clock.set(clock.get() + f64::from(AI_SWEEP.decision_ms) + 1.0);
            clock.get()
        };
        let result = sweep_card(
            "core-011",
            &SweepOptions {
                seeds: Some(1),
                now: Some(&slow),
                retime: None,
                tier: Some(Difficulty::Easy),
                banned: None,
                face: None,
                first: None,
            },
        );
        assert!(result.timeouts > 0);
        assert_eq!(result.timeouts, result.raw_timeouts);
    }

    #[test]
    fn r977000_a_slice_written_before_the_raw_count_reads_it_as_0() {
        let p1: SweepResult = serde_json::from_value(json!({
            "defId": "core-030", "games": 8, "drawnGames": 6, "affordableTurns": 5, "plays": 3, "errors": 0,
            "timeouts": 0, "evalDeltaSum": 12.5, "evalDeltaCount": 3, "tier": "easy", "flags": [], "unswept": false,
        }))
        .expect("an old pass-1 line reads");
        assert_eq!(p1.raw_timeouts, 0);
        assert_eq!(js(&p1)["rawTimeouts"], json!(0));
    }
}

/// R5248000: a re-timed decision counts only over `decision_ms` × `retime_margin`; a game past maxActions
/// is counted apart, named in the reason, and cleared on a tier that raised nothing.
mod the_retime_margin_and_capped_games_r5248000 {
    use super::*;

    fn quiet() -> Value {
        json!({ "affordableTurns": 4, "plays": 2, "evalDeltaCount": 2 })
    }

    #[test]
    fn r5248000_a_retimed_decision_counts_only_over_the_margin() {
        assert!(!retimed_over_limit(2242.0));
        assert!(!retimed_over_limit(2500.0));
        assert!(retimed_over_limit(2500.5));
        assert!(retimed_over_limit(3500.0));
        assert_eq!(
            retime_limit_ms(),
            f64::from(AI_SWEEP.decision_ms) * AI_SWEEP.retime_margin
        );
    }

    #[test]
    fn r5248000_a_game_past_max_actions_is_a_capped_game_and_a_timeout_named_as_such() {
        let record = MatchRecord {
            result: None,
            log: vec![],
            hash: String::new(),
            turns: 0,
            rejected: vec![],
            thrown: vec![],
            fallbacks: 0,
            decisions: 0,
            nodes: 0,
            sim_panics: 0,
            first_sim_panic: None,
            played: jackioh_engine::PerPlayer::new(vec![], vec![]),
            decision_rows: vec![],
            decision_rows_cut: 0,
        };
        assert_eq!(record_counts(&record, PlayerId::P1), (0, 1));

        let capped = results(&[result(spread(
            quiet(),
            Some(&json!({ "timeouts": 1, "rawTimeouts": 1, "cappedGames": 1 })),
        ))]);
        assert_eq!(capped[0].capped_games, 1);
        assert!(sweep_flags(&capped[0]).contains(&SweepFlag::Timeout));
        assert_eq!(
            sweep_verdict(&capped, &[]).reason.as_deref(),
            Some("timeout: easy: 0 decision(s) re-timed over 2500 ms, 1 game(s) past 600 actions")
        );

        let slow = results(&[result(spread(
            quiet(),
            Some(&json!({ "timeouts": 2, "rawTimeouts": 3, "cappedGames": 0 })),
        ))]);
        assert_eq!(
            sweep_verdict(&slow, &[]).reason.as_deref(),
            Some("timeout: easy: 2 decision(s) re-timed over 2500 ms, 0 game(s) past 600 actions")
        );
    }

    /// R5679004: sweep:easy:stinkyscapeplusplus-034:4's error was the greedy seat's Play of a Last Meow
    /// its guessed deck priced at (4) and its true deck at (5).
    #[test]
    fn r5679004_the_sweep_charges_the_ai_seats_refusals_and_not_the_greedy_seats() {
        let refused = |seat| RejectedAction {
            seat,
            action: ActionBody::EndTurn,
            error: "The Last Meow costs 5, more than your mana".to_string(),
        };
        let record = MatchRecord {
            result: Some(GameResult {
                winner: Winner::P1,
                reason: GameOverReason::Concede,
            }),
            log: vec![],
            hash: String::new(),
            turns: 0,
            rejected: vec![
                refused(PlayerId::P1),
                refused(PlayerId::P2),
                refused(PlayerId::P2),
            ],
            thrown: vec![],
            fallbacks: 0,
            decisions: 0,
            nodes: 0,
            sim_panics: 0,
            first_sim_panic: None,
            played: jackioh_engine::PerPlayer::new(vec![], vec![]),
            decision_rows: vec![],
            decision_rows_cut: 0,
        };
        assert_eq!(record_counts(&record, PlayerId::P1), (1, 0));
        assert_eq!(record_counts(&record, PlayerId::P2), (2, 0));
    }

    fn empty_record() -> MatchRecord {
        MatchRecord {
            result: Some(GameResult {
                winner: Winner::P1,
                reason: GameOverReason::Concede,
            }),
            log: vec![],
            hash: String::new(),
            turns: 0,
            rejected: vec![],
            thrown: vec![],
            fallbacks: 0,
            decisions: 0,
            nodes: 0,
            sim_panics: 0,
            first_sim_panic: None,
            played: jackioh_engine::PerPlayer::new(vec![], vec![]),
            decision_rows: vec![],
            decision_rows_cut: 0,
        }
    }

    #[test]
    fn a_game_names_the_first_error_record_counts_charges() {
        let refused = |seat, error: &str| RejectedAction {
            seat,
            action: ActionBody::EndTurn,
            error: error.to_string(),
        };
        let thrown = ThrownError {
            seat: PlayerId::P2,
            message: "controller greedy threw: boom".to_string(),
        };
        let caught = SimPanic {
            seat: PlayerId::P1,
            message: "index out of bounds".to_string(),
        };
        let mut record = empty_record();
        record.thrown = vec![thrown.clone()];
        record.rejected = vec![refused(PlayerId::P1, "no")];
        record.sim_panics = 1;
        record.first_sim_panic = Some(caught.clone());
        assert_eq!(first_error_of(&record, PlayerId::P1), Some(thrown));
        // Else the AI seat's first refusal, never the greedy seat's (R5679004).
        record.thrown = vec![];
        record.rejected = vec![
            refused(PlayerId::P2, "greedy guess"),
            refused(PlayerId::P1, "costs 5"),
            refused(PlayerId::P1, "later"),
        ];
        let action = ActionBody::EndTurn.action_type();
        assert_eq!(
            first_error_of(&record, PlayerId::P1),
            Some(ThrownError {
                seat: PlayerId::P1,
                message: format!("refused \"{}\": costs 5", action.as_str()),
            })
        );
        record.rejected = vec![refused(PlayerId::P2, "greedy guess")];
        assert_eq!(record_counts(&record, PlayerId::P1).0, 1);
        assert_eq!(
            first_error_of(&record, PlayerId::P1),
            Some(ThrownError {
                seat: PlayerId::P1,
                message: "search panic: index out of bounds".to_string(),
            })
        );
        record.first_sim_panic = None;
        assert_eq!(first_error_of(&record, PlayerId::P1), None);
        // A fallback names its action; without rows there is nothing to name.
        record.rejected = vec![];
        record.fallbacks = 2;
        assert_eq!(first_error_of(&record, PlayerId::P1), None);
        record.decision_rows = vec![MatchDecisionRow {
            at: 1,
            seat: PlayerId::P1,
            action: Some(ActionBody::EndTurn),
            reason: None,
            stats: None,
            fallback: true,
            sim_panics: 0,
        }];
        assert_eq!(
            first_error_of(&record, PlayerId::P1),
            Some(ThrownError {
                seat: PlayerId::P1,
                message: format!("fallback \"{}\"", action.as_str()),
            })
        );
        record.decision_rows[0].action = None;
        assert_eq!(first_error_of(&record, PlayerId::P1), None);
        assert_eq!(first_error_of(&empty_record(), PlayerId::P1), None);
    }

    #[test]
    fn first_failure_and_first_error_are_triage_only_and_older_lines_read_without_them() {
        let failure =
            json!({ "seed": "sweep:easy:core-011:3", "error": { "seat": "p2", "message": "boom" } });
        let suspect = json!({ "defId": "core-012", "seed": "sweep2:easy:core-011:3", "forced": "core-011", "errors": 1, "timeouts": 0 });
        let with_error = spread(
            suspect.clone(),
            Some(&json!({ "firstError": { "seat": "p1", "message": "boom" } })),
        );
        let old: SweepSuspect = json_as(suspect.clone());
        let new: SweepSuspect = json_as(with_error.clone());
        assert_eq!(old.first_error, None);
        assert_eq!(
            new.first_error.map(|error| error.message),
            Some("boom".to_string())
        );
        assert_eq!(js(&old), suspect);
        assert!(js(&old).get("firstError").is_none());

        let pass1 = result(json!({ "affordableTurns": 4, "plays": 2, "evalDeltaCount": 2, "errors": 1 }));
        let pass1_with = spread(pass1.clone(), Some(&json!({ "firstFailure": failure })));
        let pass2 = pass2_of("core-011", "easy", vec![json!({ "errors": 1 })], json!([]));
        let pass2_with = spread(pass2.clone(), Some(&json!({ "firstFailure": failure })));
        let (plain1, shown1): (SweepResult, SweepResult) =
            (json_as(pass1.clone()), json_as(pass1_with.clone()));
        let (plain2, shown2): (SweepPass2, SweepPass2) =
            (json_as(pass2.clone()), json_as(pass2_with.clone()));
        assert_eq!(plain1.first_failure, None);
        assert_eq!(plain2.first_failure, None);
        assert_eq!(
            shown1.first_failure.as_ref().map(|failure| failure.seed.as_str()),
            Some("sweep:easy:core-011:3")
        );
        assert_eq!(
            shown2
                .first_failure
                .and_then(|failure| failure.error)
                .map(|error| error.seat),
            Some(PlayerId::P2)
        );
        assert!(js(&plain1).get("firstFailure").is_none());
        assert!(js(&plain2).get("firstFailure").is_none());
        // A line that only timed out names its seed and no error.
        let slow: SweepFirstFailure = json_as(json!({ "seed": "sweep:hard:core-011:2" }));
        assert_eq!(slow.error, None);
        assert!(js(&slow).get("error").is_none());

        assert_eq!(
            verdict(std::slice::from_ref(&pass1), std::slice::from_ref(&pass2)),
            verdict(&[pass1_with], &[pass2_with])
        );
    }

    #[test]
    fn first_slow_is_triage_only_and_older_lines_read_without_it() {
        let slow = json!({ "firstSlow": { "seed": "sweep:easy:core-011:3", "turn": 9, "decision": 14 } });
        let pass1 = result(json!({ "affordableTurns": 4, "plays": 2, "evalDeltaCount": 2, "timeouts": 1 }));
        let pass1_with = spread(pass1.clone(), Some(&slow));
        let pass2 = pass2_of("core-011", "easy", vec![json!({ "timeouts": 1 })], json!([]));
        let pass2_with = spread(pass2.clone(), Some(&slow));
        let (plain1, shown1): (SweepResult, SweepResult) =
            (json_as(pass1.clone()), json_as(pass1_with.clone()));
        let (plain2, shown2): (SweepPass2, SweepPass2) =
            (json_as(pass2.clone()), json_as(pass2_with.clone()));
        let want = SweepFirstSlow {
            seed: "sweep:easy:core-011:3".to_string(),
            turn: 9,
            decision: 14,
        };
        assert_eq!(
            (plain1.first_slow.clone(), shown1.first_slow),
            (None, Some(want.clone()))
        );
        assert_eq!((plain2.first_slow.clone(), shown2.first_slow), (None, Some(want)));
        assert!(js(&plain1).get("firstSlow").is_none());
        assert!(js(&plain2).get("firstSlow").is_none());

        let judged = verdict(std::slice::from_ref(&pass1), std::slice::from_ref(&pass2));
        assert!(reason_of(&judged).is_some_and(|reason| reason.starts_with("timeout: ")));
        assert_eq!(judged, verdict(&[pass1_with], &[pass2_with]));
    }

    #[test]
    fn an_undealable_card_names_its_first_failing_game_and_the_panic_that_ended_it() {
        jackioh_cards::register_all();
        let options = SweepOptions {
            seeds: Some(2),
            tier: Some(Difficulty::Easy),
            face: Some(SweepFace::Radiant),
            ..SweepOptions::default()
        };
        let first = sweep_card("nonesuch-001", &options)
            .first_failure
            .expect("both games erred");
        assert_eq!(first.seed, "sweep:easy:nonesuch-001:radiant:1");
        let error = first.error.expect("the deal's panic is named");
        assert_eq!(error.seat, PlayerId::P1);
        assert!(
            error.message.starts_with("dealing the game panicked: "),
            "{}",
            error.message
        );
        assert!(error.message.contains("nonesuch-001"), "{}", error.message);

        let later = sweep_card(
            "nonesuch-001",
            &SweepOptions {
                first: Some(2),
                ..options
            },
        )
        .first_failure
        .expect("both games erred");
        assert!(later.seed.ends_with(":2"), "{}", later.seed);
        assert_eq!(later.error.map(|error| error.seat), Some(PlayerId::P2));

        let second = sweep_at_risk("nonesuch-001", &["nonesuch-001".to_string()], &[], &options);
        assert_eq!(
            second.first_failure.map(|failure| failure.seed),
            Some("sweep2:easy:nonesuch-001:radiant:1".to_string())
        );
        // The forced card is no filler, so the game names no suspect.
        assert!(second.suspects.is_empty());
    }

    #[test]
    fn r5248000_a_slice_written_before_the_capped_count_reads_it_as_0() {
        let p1: SweepResult = serde_json::from_value(json!({
            "defId": "core-030", "games": 8, "drawnGames": 6, "affordableTurns": 5, "plays": 3, "errors": 0,
            "timeouts": 0, "evalDeltaSum": 12.5, "evalDeltaCount": 3, "tier": "easy", "flags": [], "unswept": false,
        }))
        .expect("an old pass-1 line reads");
        assert_eq!(p1.capped_games, 0);
        assert_eq!(js(&p1)["cappedGames"], json!(0));
    }

    #[test]
    fn r5248000_face_flags_judges_one_tier() {
        let pass1 = results(&[
            result(spread(quiet(), Some(&json!({ "timeouts": 1 })))),
            result(spread(quiet(), Some(&json!({ "tier": "hard" })))),
        ]);
        assert_eq!(
            face_flags("core-011", &pass1, &[], Difficulty::Easy, SweepFace::Base),
            vec![SweepFlag::Timeout]
        );
        assert!(face_flags("core-011", &pass1, &[], Difficulty::Hard, SweepFace::Base).is_empty());
    }
}

mod a_game_ending_play_r390 {
    use super::*;

    fn typed(overrides: Value) -> SweepStats {
        json_as::<SweepStats>(stats(overrides))
    }

    fn ev(state: &GameState) -> f64 {
        evaluate(state, AI, NextSwing::Enemy, &AI_EVAL)
    }

    fn quiet_pass_1(def_id: &str) -> Value {
        result(json!({ "defId": def_id, "affordableTurns": 4, "plays": 2, "evalDeltaCount": 2 }))
    }

    fn ten_at_minus_50() -> Value {
        json!({ "affordableTurns": 20, "plays": 10, "evalDeltaSum": -500, "evalDeltaCount": 10 })
    }

    #[test]
    fn r390_ninety_plays_at_plus_5_and_one_that_loses_the_game_raise_no_self_harm_at_full_or_half_strength() {
        let before = running();
        let lost = finished(&before, Winner::P2);
        assert!(ev(&lost) - ev(&before) < -AI_EVAL.win / 2.0);

        let mut s =
            typed(json!({ "affordableTurns": 40, "plays": 90, "evalDeltaSum": 450, "evalDeltaCount": 90 }));
        record_sweep_play(&mut s, &before, &lost, AI);
        assert_eq!(s.plays, 91);
        assert_eq!(s.eval_delta_count, 90);
        assert_eq!(s.eval_delta_sum, 450.0);
        assert_eq!(s.losing_plays, 1);
        assert_eq!(s.winning_plays, 0);
        assert_eq!(js(sweep_flags(&s)), json!([]));
        assert_eq!(js(half_flags(&s)), json!(["selfKill"]));

        let pass2 = pass2_of("core-011", "hard", vec![js(&s)], json!([]));
        assert_eq!(verdict(&[quiet_pass_1("core-011")], &[pass2])["flags"], json!([]));
    }

    #[test]
    fn r390_ten_plays_averaging_minus_50_with_none_ending_the_game_still_raise_self_harm() {
        let s = typed(ten_at_minus_50());
        assert!(sweep_flags(&s).contains(&SweepFlag::SelfHarm));
        assert!(half_flags(&s).contains(&SweepFlag::SelfHarm));
        let pass2 = pass2_of("core-078", "hard", vec![ten_at_minus_50()], json!([]));
        assert_eq!(
            reason_of(&verdict(&[quiet_pass_1("core-078")], &[pass2])),
            Some(
                "selfHarm: hard: mean evaluate change -50.0 over 10 play(s) that did not end the game over 24 pass-2 games"
                    .to_string()
            )
        );
    }

    #[test]
    fn r390_one_winning_play_no_longer_lifts_a_mean_otherwise_below_the_threshold() {
        let before = running();
        let mut s = typed(ten_at_minus_50());
        record_sweep_play(&mut s, &before, &finished(&before, Winner::P1), AI);
        assert_eq!(s.winning_plays, 1);
        assert_eq!(s.losing_plays, 0);
        assert_eq!(s.plays, 11);
        assert_eq!(s.eval_delta_count, 10);
        assert_eq!(s.eval_delta_sum, -500.0);
        assert!(sweep_flags(&s).contains(&SweepFlag::SelfHarm));
        assert!(half_flags(&s).contains(&SweepFlag::SelfHarm));
        let pass2 = pass2_of("core-011", "hard", vec![js(&s)], json!([]));
        assert_eq!(
            verdict(&[quiet_pass_1("core-011")], &[pass2])["flags"],
            json!(["selfHarm"])
        );
    }

    #[test]
    fn r390_a_play_the_game_goes_on_after_counts_in_the_mean_and_a_draw_or_a_finished_before_state_in_neither_count()
     {
        let before = running();
        let mut after = before.clone();
        after.players[PlayerId::P2].hero.health -= 3;
        let mut s = typed(json!({}));

        record_sweep_play(&mut s, &before, &after, AI);
        assert_eq!(s.eval_delta_count, 1);
        assert_eq!(s.eval_delta_sum, ev(&after) - ev(&before));
        assert_ne!(s.eval_delta_sum, 0.0);

        record_sweep_play(&mut s, &before, &finished(&before, Winner::Draw), AI);
        let over = finished(&before, Winner::P2);
        record_sweep_play(&mut s, &over, &over, AI);
        assert_eq!(s.plays, 3);
        assert_eq!(s.eval_delta_count, 1);
        assert_eq!(s.losing_plays, 0);
        assert_eq!(s.winning_plays, 0);
    }

    #[test]
    fn r390_pass_2_stats_sum_every_entrys_winning_and_losing_plays() {
        let pass2 = passes(&[
            pass2_of(
                "core-011",
                "easy",
                vec![json!({ "winningPlays": 2, "losingPlays": 1 })],
                json!([]),
            ),
            pass2_of(
                "core-011",
                "easy",
                vec![json!({ "winningPlays": 3, "losingPlays": 0 })],
                json!([]),
            ),
        ]);
        let total = pass2_stats(&pass2, "core-011", Difficulty::Easy, SweepFace::Base);
        assert_eq!((total.winning_plays, total.losing_plays), (5, 1));
    }

    #[test]
    fn r390_a_slice_written_before_the_counts_still_reads_and_merges() {
        let p1: SweepResult = serde_json::from_value(json!({
            "defId": "core-030", "games": 8, "drawnGames": 6, "affordableTurns": 5, "plays": 3, "errors": 0,
            "timeouts": 0, "evalDeltaSum": 12.5, "evalDeltaCount": 3, "tier": "easy", "flags": [], "unswept": false,
        }))
        .expect("an old pass-1 line reads");
        let old_pass2: SweepPass2 = serde_json::from_value(json!({
            "forced": "core-030", "tier": "easy", "games": 24,
            "cards": [{
                "defId": "core-030", "games": 24, "drawnGames": 20, "affordableTurns": 30, "plays": 9,
                "errors": 0, "timeouts": 0, "evalDeltaSum": 18, "evalDeltaCount": 9,
            }],
            "suspects": [],
        }))
        .expect("an old pass-2 line reads");
        assert_eq!((p1.losing_plays, p1.winning_plays), (0, 0));
        assert_eq!(js(&p1)["losingPlays"], json!(0));

        let merged = pass2_stats(
            &[old_pass2.clone(), old_pass2.clone()],
            "core-030",
            Difficulty::Easy,
            SweepFace::Base,
        );
        assert_eq!(merged.games, 48);
        assert_eq!(merged.plays, 18);
        assert_eq!(merged.eval_delta_count, 18);
        assert_eq!(merged.eval_delta_sum, 36.0);
        assert_eq!((merged.losing_plays, merged.winning_plays), (0, 0));

        let judged = sweep_verdict(&[p1], &[old_pass2.clone(), old_pass2]);
        assert!(judged.flags.is_empty());
        assert_eq!(judged.reason, None);
    }

    #[test]
    fn r390_r601_self_kill_is_raised_at_2_lost_games_puts_a_card_at_risk_on_1_and_bans_on_4_in_pass_2_alone()
    {
        assert_eq!(AI_SWEEP.min_losing_plays, 2);
        assert_eq!(AI_SWEEP.ban_losing_plays, 2 * AI_SWEEP.min_losing_plays);

        let lost = |count: i64| {
            stats(json!({ "affordableTurns": 9, "plays": 5, "evalDeltaCount": 3, "losingPlays": count }))
        };
        assert_eq!(flags_of(&lost(2)), json!(["selfKill"]));
        assert_eq!(flags_of(&lost(1)), json!([]));
        assert_eq!(half_of(&lost(1)), json!(["selfKill"]));
        assert_eq!(half_of(&lost(0)), json!([]));

        let bans = i64::from(AI_SWEEP.ban_losing_plays);
        let p1 = vec![quiet_pass_1("core-078")];
        let killed = |count: i64| -> Option<String> {
            reason_of(&verdict(
                &p1,
                &[pass2_of(
                    "core-078",
                    "hard",
                    vec![
                        json!({ "affordableTurns": 20, "plays": 30, "evalDeltaSum": 60, "evalDeltaCount": 26, "losingPlays": count }),
                    ],
                    json!([]),
                )],
            ))
        };
        let reason = killed(bans).expect("four lost games ban the card");
        assert_eq!(
            reason,
            "selfKill: hard: lost the game on 4 of 30 play(s) over 24 pass-2 games"
        );
        assert!(matches_reason(&reason));
        assert_eq!(killed(bans - 1), None);

        let doomed = result(json!({
            "defId": "core-078", "affordableTurns": 9, "plays": 20, "evalDeltaSum": 40, "evalDeltaCount": 10, "losingPlays": 10,
        }));
        assert_eq!(doomed["flags"], json!(["selfKill"]));
        assert_match_object(&verdict(&[doomed], &[]), &json!({ "flags": [], "reason": null }));

        let all = stats(json!({
            "errors": 1,
            "timeouts": 1,
            "affordableTurns": AI_SWEEP.min_affordable_turns,
            "plays": 0,
            "evalDeltaSum": (AI_SWEEP.self_harm_delta - 10.0) * f64::from(AI_SWEEP.min_harm_plays),
            "evalDeltaCount": AI_SWEEP.min_harm_plays,
            "losingPlays": AI_SWEEP.min_losing_plays,
        }));
        assert_eq!(
            flags_of(&all),
            json!(["error", "timeout", "neverPlayed", "selfHarm", "selfKill"])
        );

        // A selfKill ban reads back as one; pass 2's filler lifts it as a judgement ban.
        assert_eq!(js(ban_flags(&reason)), json!(["selfKill"]));
        assert_eq!(
            pass2_keep_out(&[], &[("core-042", reason.as_str())]),
            Vec::<String>::new()
        );
    }

    #[test]
    fn r390_r600_a_card_at_risk_for_a_lost_game_is_watched_with_its_losses_named() {
        let watched = verdict(
            &[result(json!({
                "defId": "core-078", "affordableTurns": 9, "plays": 5, "evalDeltaSum": 10, "evalDeltaCount": 4, "losingPlays": 1,
            }))],
            &[pass2_of(
                "core-078",
                "easy",
                vec![json!({ "affordableTurns": 20, "plays": 9, "evalDeltaCount": 9 })],
                json!([]),
            )],
        );
        assert_eq!(watched["reason"], Value::Null);
        assert_eq!(
            watched["watch"],
            json!(
                "at risk: easy: pass 1 affordable on 9 turns and playable on 9 over 8 games, played 5 time(s), mean evaluate change 2.5, lost the game on 1 play(s); pass 2 cleared: 9 plays over 24 games"
            )
        );
    }
}

mod playable_turns_r2425000 {
    use super::*;
    const TRIGOR: &str = "traininggrounds-025";
    const VANILLA: &str = "core-008";
    fn trigor_turn(units: usize) -> GameState {
        jackioh_cards::register_all();
        scenario(json!({ "seed": "r2425000-trigor", "p1": { "hand": [TRIGOR], "field": vec![VANILLA; units], "mana": 3 } }))
            .state()
            .clone()
    }
    /// (affordable, playable) of Trigor and Tempo Timmy after one turn start.
    fn counted(state: &GameState) -> Vec<(i32, i32)> {
        let mut cards = vec![
            json_as::<SweepStats>(stats(json!({ "defId": TRIGOR }))),
            json_as::<SweepStats>(stats(json!({ "defId": "core-011" }))),
        ];
        record_sweep_turn(&mut cards, &mut SweepMarks::default(), state, AI);
        cards
            .iter()
            .map(|card| (card.affordable_turns, card.playable_turns))
            .collect()
    }

    #[test]
    fn r2425000_a_tribute_3_card_with_two_units_to_tribute_is_affordable_but_not_playable_and_with_three_is_both()
     {
        assert_eq!(counted(&trigor_turn(2)), vec![(1, 0), (0, 0)]);
        assert_eq!(counted(&trigor_turn(3)), vec![(1, 1), (0, 0)]);
    }

    #[test]
    fn r2425000_never_played_its_at_risk_form_and_its_ban_need_playable_turns_not_merely_affordable_ones() {
        let at = AI_SWEEP.min_affordable_turns;
        assert_eq!(
            flags_of(&stats(
                json!({ "affordableTurns": at * 10, "playableTurns": at - 1, "plays": 0 })
            )),
            json!([])
        );
        assert_eq!(
            half_of(&stats(
                json!({ "affordableTurns": at * 10, "playableTurns": at - 1, "plays": 0 })
            )),
            json!([])
        );
        assert_eq!(
            flags_of(&stats(
                json!({ "affordableTurns": at, "playableTurns": at, "plays": 0 })
            )),
            json!(["neverPlayed"])
        );
        assert_eq!(
            half_of(&stats(
                json!({ "affordableTurns": at, "playableTurns": at, "plays": 0 })
            )),
            json!(["neverPlayed"])
        );
        let p1 = vec![result(
            json!({ "defId": TRIGOR, "affordableTurns": 30, "playableTurns": 0 }),
        )];
        assert!(at_risk_ids(&results(&p1), &[], &[]).is_empty());
        let ban_at = AI_SWEEP.ban_affordable_turns;
        let pass2 = |playable: i32| {
            pass2_of(
                TRIGOR,
                "easy",
                vec![json!({ "affordableTurns": 184, "playableTurns": playable })],
                json!([]),
            )
        };
        assert_match_object(
            &verdict(&p1, &[pass2(ban_at - 1)]),
            &json!({ "flags": [], "reason": null, "unswept": false }),
        );
        assert_eq!(
            reason_of(&verdict(&p1, &[pass2(ban_at)])),
            Some(format!(
                "neverPlayed: easy: affordable in hand on 184 turns and playable on {ban_at} over 24 pass-2 games, never played"
            ))
        );
    }

    #[test]
    fn r2425000_a_lone_tracked_card_alone_in_hand_still_counts_its_turn() {
        let mut cards = vec![json_as::<SweepStats>(stats(json!({ "defId": TRIGOR })))];
        record_sweep_turn(&mut cards, &mut SweepMarks::default(), &trigor_turn(3), AI);
        assert_eq!((cards[0].affordable_turns, cards[0].playable_turns), (1, 1));
    }

    #[test]
    fn r2425000_the_ais_turn_start_counts_once_and_never_on_the_other_seats_turn_or_after_the_game() {
        let state = running();
        assert_eq!((state.active, state.phase), (AI, Phase::Main));
        let mut counted = None;
        assert!(sweep_turn_starts(&mut counted, &state, AI));
        assert_eq!(counted, Some(state.turn));
        assert!(!sweep_turn_starts(&mut counted, &state, AI));
        assert_eq!(counted, Some(state.turn));

        let mut fresh = None;
        assert!(!sweep_turn_starts(&mut fresh, &state, PlayerId::P2));
        let mut over = finished(&state, Winner::P2);
        over.phase = Phase::Main;
        assert!(!sweep_turn_starts(&mut fresh, &over, AI));
        let mut ending = state.clone();
        ending.phase = Phase::End;
        assert!(!sweep_turn_starts(&mut fresh, &ending, AI));
        assert_eq!(fresh, None);
    }

    #[test]
    fn r2425000_a_slice_written_before_the_playable_count_reads_it_as_0() {
        let old: SweepResult = serde_json::from_value(json!({
            "defId": TRIGOR, "games": 8, "drawnGames": 6, "affordableTurns": 18, "plays": 0, "errors": 0,
            "timeouts": 0, "evalDeltaSum": 0, "evalDeltaCount": 0, "tier": "easy", "flags": [], "unswept": false,
        }))
        .expect("an old pass-1 line reads");
        assert_eq!(old.playable_turns, 0);
        assert_eq!(js(&old)["playableTurns"], json!(0));
        assert!(half_flags(&old).is_empty());
        assert!(at_risk_ids(&[old], &[], &[]).is_empty());
    }
}

// R186: a game counts as drawn for a card that was in the AI's hand at any point of it.

mod drawn_games_r186 {
    use super::*;

    /// `def_id`'s stats before its game drew it.
    fn undrawn(def_id: &str) -> SweepStats {
        json_as::<SweepStats>(stats(json!({ "defId": def_id, "drawnGames": 0 })))
    }

    #[test]
    fn r186_a_card_in_the_ais_hand_before_or_after_an_action_counts_its_game_drawn_and_one_never_held_does_not()
     {
        let held = running();
        let mut emptied = held.clone();
        emptied.players[AI].hand.clear();
        let drawn = |before: &GameState, after: &GameState, ids: &[&str]| -> Vec<i32> {
            let mut cards: Vec<SweepStats> = ids.iter().map(|id| undrawn(id)).collect();
            record_sweep_draws(&mut cards, before, after, AI);
            cards.iter().map(|card| card.drawn_games).collect()
        };
        assert_eq!(drawn(&held, &held, &["core-008", "core-011"]), vec![1, 0]);
        assert_eq!(drawn(&held, &emptied, &["core-008"]), vec![1]);
        assert_eq!(drawn(&emptied, &held, &["core-008"]), vec![1]);
        assert_eq!(drawn(&emptied, &emptied, &["core-008"]), vec![0]);
    }
}

// R6622000: a cast-on-draw card never sits in a hand, so its sweep reads its resolved draw-cast instead.

mod draw_casts_r6622000 {
    use super::*;

    /// S++ #41 Coercive Compute Build Out: cast on draw.
    const BUILD_OUT: &str = "stinkyscapeplusplus-041";
    const FILLER: &str = "core-005";

    /// `def_id`'s stats before its game drew it.
    fn undrawn(def_id: &str) -> SweepStats {
        json_as::<SweepStats>(stats(json!({ "defId": def_id, "drawnGames": 0 })))
    }

    /// The draw-cast games `record_sweep_draw_casts` counts for `ids` over one action, for the AI's seat.
    fn draw_casts(before: &GameState, after: &GameState, ids: &[&str]) -> Vec<i32> {
        let mut cards: Vec<SweepStats> = ids.iter().map(|id| undrawn(id)).collect();
        record_sweep_draw_casts(&mut cards, before, after, AI);
        cards.iter().map(|card| card.draw_cast_games).collect()
    }

    /// `top` on top of `seat`'s library and its opponent on turn: the state before, and the state after,
    /// that opponent's End turn (a real `reduce`), which draws `top` for `seat`.
    fn drawn_by(seat: PlayerId, top: &str) -> (GameState, GameState) {
        jackioh_cards::register_all();
        let mut library = vec![json!(top)];
        library.extend(vec![json!(FILLER); 6]);
        let (p1, p2) = if seat == PlayerId::P1 {
            (library, vec![json!(FILLER); 7])
        } else {
            (vec![json!(FILLER); 7], library)
        };
        let mut s = scenario(json!({
            "seed": "r6622000-draw-cast",
            "p1": { "library": p1 },
            "p2": { "library": p2 },
        }));
        for player in [PlayerId::P1, PlayerId::P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        if s.state().active == seat {
            s.end_turn();
        }
        let before = s.state().clone();
        let opponent = opponent_of(seat);
        assert_eq!(before.active, opponent);
        let reduced = reduce(&before, &Action::new(ActionBody::EndTurn, opponent, "r6622000"));
        assert_eq!(reduced.error, None);
        (before, reduced.state)
    }

    fn resolved_on_draw(state: &GameState, def_id: &str) -> bool {
        state.applied.last().is_some_and(|applied| {
            applied.events.iter().any(|event| {
                matches!(event, GameEvent::CardResolved { def_id: resolved, on_draw: Some(true), .. }
                    if resolved == def_id)
            })
        })
    }

    #[test]
    fn r6622000_a_cast_on_draw_card_the_ai_draws_and_casts_counts_its_game_once() {
        let (before, after) = drawn_by(AI, BUILD_OUT);
        assert!(
            resolved_on_draw(&after, BUILD_OUT),
            "the End turn drew and cast it"
        );

        // It never sat in the hand, so the hand count misses it (the hole R6622000 closes).
        let mut held = vec![undrawn(BUILD_OUT)];
        record_sweep_draws(&mut held, &before, &after, AI);
        assert_eq!(held[0].drawn_games, 0);

        assert_eq!(draw_casts(&before, &after, &[BUILD_OUT, FILLER]), vec![1, 0]);

        let mut cards = vec![undrawn(BUILD_OUT)];
        record_sweep_draw_casts(&mut cards, &before, &after, AI);
        record_sweep_draw_casts(&mut cards, &before, &after, AI);
        assert_eq!(cards[0].draw_cast_games, 1);
    }

    #[test]
    fn r6622000_a_draw_cast_by_the_other_seat_or_an_ordinary_cards_on_draw_cast_counts_nothing() {
        let (before, after) = drawn_by(HUMAN, BUILD_OUT);
        assert!(
            resolved_on_draw(&after, BUILD_OUT),
            "the greedy seat drew and cast it"
        );
        assert_eq!(draw_casts(&before, &after, &[BUILD_OUT]), vec![0]);

        let (before, after) = drawn_by(AI, "core-008");
        assert!(
            zone_cards(&after, AI, OffFieldZone::Hand)
                .iter()
                .any(|card| card.def_id == "core-008"),
            "an ordinary card is drawn into the hand"
        );
        assert_eq!(draw_casts(&before, &after, &["core-008"]), vec![0]);

        // A deck cast's shape (R3920001): an ordinary card's cardResolved with onDraw counts nothing.
        let held = running();
        let ordinary = zone_cards(&held, AI, OffFieldZone::Hand)
            .iter()
            .find(|card| card.def_id == "core-008")
            .map(|card| card.id.clone())
            .expect("core-008 in the AI's hand");
        let mut cast = held.clone();
        cast.applied.push(AppliedAction {
            nonce: "r6622000-deck-cast".to_string(),
            events: vec![GameEvent::CardResolved {
                player: AI,
                instance_id: ordinary,
                def_id: "core-008".to_string(),
                permanent: true,
                cost_paid: 0,
                radiant: None,
                arrived_during: None,
                exits_from: None,
                answer: None,
                on_draw: Some(true),
            }],
            causes: Vec::new(),
        });
        assert_eq!(draw_casts(&held, &cast, &["core-008"]), vec![0]);
    }

    /// A pass-1 result of Build Out at `tier`, with `unswept` as the sweep would set it.
    fn build_out_result(tier: &str, overrides: Value) -> SweepResult {
        let mut result: SweepResult = json_as(result(spread(
            json!({ "defId": BUILD_OUT, "tier": tier }),
            Some(&overrides),
        )));
        result.unswept = never_swept(&result);
        result
    }

    #[test]
    fn r6622000_a_clean_draw_cast_card_is_not_unswept_and_an_erred_one_still_flags() {
        let easy = build_out_result("easy", json!({ "drawCastGames": 3 }));
        let hard = build_out_result("hard", json!({ "drawCastGames": 2 }));
        assert_eq!(easy.affordable_turns, 0);
        assert!(!never_swept(&easy));
        assert!(!easy.unswept);
        let judged = sweep_verdict(&[easy.clone(), hard.clone()], &[]);
        assert!(!judged.unswept);
        assert_eq!(judged.reason, None);
        assert!(judged.flags.is_empty());

        // Pass 2's draw-casts count too: never draw-cast in pass 1, draw-cast in pass 2.
        let quiet = build_out_result("easy", json!({}));
        assert!(never_swept(&quiet));
        let pass2: Vec<SweepPass2> = passes(&[pass2_of(
            BUILD_OUT,
            "easy",
            vec![json!({ "drawCastGames": 5 })],
            json!([]),
        )]);
        let judged = sweep_verdict(std::slice::from_ref(&quiet), &pass2);
        assert!(!judged.unswept);
        assert_eq!(judged.reason, None);

        // An error still bans it, through its flag, and lists it banned, not unswept.
        let erred = build_out_result("easy", json!({ "drawCastGames": 3, "errors": 1 }));
        assert!(!erred.unswept);
        assert_eq!(js(&erred.flags), json!(["error"]));
        let judged = sweep_verdict(&[erred, hard], &[]);
        assert_eq!(js(&judged.flags), json!(["error"]));
        assert!(!judged.unswept);
        let reason = judged.reason.unwrap_or_default();
        assert!(
            reason.starts_with("error: easy: 1 engine or search error"),
            "{reason}"
        );
    }

    #[test]
    fn r6622000_an_ordinary_never_affordable_card_is_still_unswept() {
        let none = build_out_result("easy", json!({ "defId": "core-100", "drawCastGames": 0 }));
        assert!(none.unswept);
        // A line from before R6622000 has no drawCastGames and reads 0.
        let older: SweepResult = json_as(json!({
            "defId": "core-100", "games": 8, "drawnGames": 8, "affordableTurns": 0, "plays": 0,
            "errors": 0, "timeouts": 0, "evalDeltaSum": 0, "evalDeltaCount": 0, "tier": "hard",
            "flags": [], "unswept": true,
        }));
        assert_eq!(older.draw_cast_games, 0);
        assert!(never_swept(&older));
        let judged = sweep_verdict(&[none.clone(), older], &[]);
        assert!(judged.unswept);
        assert_eq!(judged.reason, None);

        assert_eq!(js(&none.stats).get("drawCastGames"), None);
        let cast = build_out_result("easy", json!({ "drawCastGames": 1 }));
        assert_eq!(js(&cast.stats)["drawCastGames"], json!(1));
    }

    /// A Build Out result a half-strength self-harm puts at risk (so the verdict writes its numbers line),
    /// with `extra` over it.
    fn at_risk_build_out(extra: Value) -> SweepResult {
        build_out_result(
            "easy",
            spread(
                json!({ "plays": 4, "evalDeltaCount": 4, "evalDeltaSum": -400 }),
                Some(&extra),
            ),
        )
    }

    #[test]
    fn r6622000_the_verdict_names_draw_cast_games_beside_affordable_turns() {
        let cast = at_risk_build_out(json!({ "drawCastGames": 3 }));
        assert_eq!(cast.affordable_turns, 0);
        let watch = sweep_verdict(&[cast], &[]).watch.unwrap_or_default();
        assert!(
            watch.contains("affordable on 0 turns (draw-cast in 3 games) and playable on 0 over"),
            "{watch}"
        );
    }

    #[test]
    fn r6622000_a_line_without_draw_cast_games_reads_as_before() {
        let older = at_risk_build_out(json!({}));
        assert_eq!(older.draw_cast_games, 0);
        let watch = sweep_verdict(&[older], &[]).watch.unwrap_or_default();
        assert!(
            watch.contains("affordable on 0 turns and playable on 0 over"),
            "{watch}"
        );
        assert!(!watch.contains("draw-cast"), "{watch}");
    }

    #[test]
    fn r6622000_the_draw_cast_phrase_changes_no_flag_ban_or_watch() {
        let with = at_risk_build_out(json!({ "drawCastGames": 3 }));
        let without = at_risk_build_out(json!({}));
        let judged = sweep_verdict(std::slice::from_ref(&with), &[]);
        let plain = sweep_verdict(std::slice::from_ref(&without), &[]);
        assert_eq!(judged.flags, plain.flags);
        assert_eq!(judged.reason, plain.reason);
        // `unswept` reads the count as evidence already (`never_swept`); the display adds nothing to it.
        assert!(!judged.unswept);
        // Only the numbers line differs: the phrase out, the watch is the same text.
        assert!(judged.watch.is_some());
        assert_eq!(
            judged
                .watch
                .unwrap_or_default()
                .replace(" (draw-cast in 3 games)", ""),
            plain.watch.unwrap_or_default()
        );
    }

    /// The most games Easy's check reads for one that draw-casts Build Out (game 1 did at #6622, game 6
    /// once #7619 changed the pool's cards, game 7 once #9981 did), a few over so the next change needs none.
    const BUILD_OUT_GAMES_BOUND: i32 = 12;

    #[test]
    fn r6622000_coercive_compute_build_out_draw_cast_in_a_sweep_game_is_swept() {
        jackioh_cards::register_all();
        // As R186's Ceaseless Void (#848): read games 1, 2, … and judge the first that draw-casts it.
        let easy = (1..=BUILD_OUT_GAMES_BOUND)
            .map(|game| {
                sweep_card(
                    BUILD_OUT,
                    &SweepOptions {
                        seeds: Some(1),
                        now: None,
                        retime: None,
                        tier: Some(Difficulty::Easy),
                        banned: Some(FIXTURE_BANNED_IDS),
                        face: None,
                        first: Some(game),
                    },
                )
            })
            .find(|easy| easy.draw_cast_games == 1)
            .unwrap_or_else(|| {
                panic!("none of the first {BUILD_OUT_GAMES_BOUND} games draw-casts Build Out")
            });
        assert_eq!(easy.tier, Difficulty::Easy);
        assert_eq!(easy.affordable_turns, 0);
        assert_eq!(easy.errors, 0);
        assert!(easy.flags.is_empty(), "{:?}", easy.flags);
        assert!(!easy.unswept);
    }
}

// V12 (docs/v0.3.0/SURFACE.md §0): the table at cutover

const GENERATION_JSON: &str = include_str!("../../generation.json");

const TS_SHADOW_BAN: &[(&str, &str)] = &[
    (
        "core-042",
        "neverPlayed: hard: affordable in hand on 21 turns, never played",
    ),
    (
        "core-051",
        "neverPlayed: hard: affordable in hand on 20 turns, never played",
    ),
    (
        "core-055",
        "neverPlayed: hard: affordable in hand on 22 turns, never played",
    ),
    (
        "core-057",
        "neverPlayed: hard: affordable in hand on 4 turns, never played",
    ),
    (
        "core-076",
        "neverPlayed: hard: affordable in hand on 15 turns, never played",
    ),
    (
        "core-078",
        "neverPlayed: easy: affordable in hand on 31 turns, never played",
    ),
    (
        "core-082",
        "neverPlayed: hard: affordable in hand on 6 turns, never played",
    ),
    (
        "core-091",
        "neverPlayed: hard: affordable in hand on 19 turns, never played",
    ),
    (
        "core-093",
        "neverPlayed: hard: affordable in hand on 25 turns, never played",
    ),
    (
        "core-094",
        "neverPlayed: hard: affordable in hand on 13 turns, never played",
    ),
    (
        "core-099",
        "neverPlayed: easy: affordable in hand on 21 turns, never played; hard: affordable in hand on 13 turns, never played",
    ),
];

mod v12 {
    use super::*;

    /// R1678000: a sweep of record writes every entry, as each sweep after an AI promotion or a shipped
    /// set (`.github/workflows/sweep.yml`) may ban a card again. `cargo jackioh sweep --check` (the
    /// `jackioh-tools` test `shadow_ban_rs_is_what_its_reports_of_record_dictate`) holds each row to the
    /// reports of record; this keeps only that none is one of generation 0's eleven (removed by 1 to 8).
    #[test]
    fn v12_r1678000_no_entry_is_typescripts_and_the_reports_of_record_hold_the_rest() {
        for entry in SHADOW_BAN {
            assert!(
                !TS_SHADOW_BAN.contains(entry),
                "{} is TypeScript's, removed by generation 8",
                entry.0
            );
        }
        let record: Value = serde_json::from_str(GENERATION_JSON).expect("generation.json is JSON");
        if record["generation"].as_i64() == Some(0) {
            assert_eq!(record["lane"].as_str(), Some("port"));
        }
    }
}

// R732000: the shadow ban holds no card of a set before Meditative and at most half of Meditative (#732)

mod r732000_the_shadow_ban_holds_no_card_of_an_earlier_set {
    use super::*;
    use jackioh_engine::{SET_TABLE, set_row, shadow_ban_ceiling};

    const MEDITATIVE_CARDS: usize = 102;

    /// The Meditative+ set's non-token cards (R1186000).
    const MEDITATIVE_PLUS_CARDS: usize = 26;

    #[test]
    fn r732000_r1186000_no_card_of_an_earlier_set_is_banned_and_at_most_half_of_each_set_is() {
        jackioh_cards::register_all();
        let pool = ai_pool();
        let in_set = |set: SetName| pool.iter().filter(|id| def_of(None, id).set == set).count();
        assert_eq!(in_set(SetName::Meditative), MEDITATIVE_CARDS);
        assert_eq!(in_set(SetName::MeditativePlus), MEDITATIVE_PLUS_CARDS);
        for &(def_id, _) in SHADOW_BAN {
            assert!(
                set_row(def_of(None, def_id).set).shadow_ban_share.is_some(),
                "{def_id}: the shadow ban takes no card of an earlier set (R732000, R1186000, R1885000, R2203000)"
            );
        }
        for (set, cards) in [
            (SetName::Meditative, MEDITATIVE_CARDS),
            (SetName::MeditativePlus, MEDITATIVE_PLUS_CARDS),
        ] {
            let banned = SHADOW_BAN
                .iter()
                .filter(|(def_id, _)| def_of(None, def_id).set == set)
                .count();
            assert!(
                banned <= cards / 2,
                "{banned} of the {cards} {set:?} cards banned, more than half"
            );
        }
    }

    fn non_token_cards(set: SetName) -> usize {
        jackioh_cards::CATALOG
            .values()
            .filter(|def| def.set == set && !def.token)
            .count()
    }

    fn banned_in(set: SetName) -> usize {
        SHADOW_BAN
            .iter()
            .filter(|(def_id, _)| def_of(None, def_id).set == set)
            .count()
    }

    #[test]
    fn r1885000_the_shadow_ban_holds_at_most_a_fifth_of_the_stinkyscape_cards() {
        jackioh_cards::register_all();
        let cards = non_token_cards(SetName::Stinkyscape);
        let ceiling = shadow_ban_ceiling(SetName::Stinkyscape, cards).expect("Stinkyscape takes bans");
        assert_eq!(ceiling, cards / 5, "a fifth of its {cards} cards (R3114001)");
        let banned = banned_in(SetName::Stinkyscape);
        assert!(
            banned <= ceiling,
            "{banned} Stinkyscape cards banned, more than {ceiling} (R1885000)"
        );
    }

    /// R3574000: the Stinkyscape+ sweep of record (fullsend 2) bans at most a fifth of its non-token cards
    /// (33 of 166) and R1390's gate holds none of it.
    #[test]
    fn r3574000_the_shadow_ban_holds_at_most_a_fifth_of_the_stinkyscape_plus_cards() {
        jackioh_cards::register_all();
        let cards = non_token_cards(SetName::StinkyscapePlus);
        assert_eq!(cards, 166, "the set's numbered cards (R3535000)");
        let ceiling = shadow_ban_ceiling(SetName::StinkyscapePlus, cards).expect("Stinkyscape+ takes bans");
        assert_eq!(ceiling, 33, "a fifth of its {cards} cards (R3114001)");
        let banned = banned_in(SetName::StinkyscapePlus);
        assert!(
            banned <= ceiling,
            "{banned} Stinkyscape+ cards banned, more than {ceiling} (R3574000)"
        );
        assert!(!AI_DECK_GATED_SETS.contains(&SetName::StinkyscapePlus));
    }

    /// R5223002: the Felinors vs Humans sweep of record (wave 2, #5223) bans at most a fifth of its
    /// non-token cards (39 of 197) and R1390's gate holds none of it.
    #[test]
    fn r5223002_the_shadow_ban_holds_at_most_a_fifth_of_the_felinors_vs_humans_cards() {
        jackioh_cards::register_all();
        let cards = non_token_cards(SetName::FelinorsVsHumans);
        assert_eq!(cards, 197, "the set's numbered cards (R5235000)");
        let ceiling =
            shadow_ban_ceiling(SetName::FelinorsVsHumans, cards).expect("Felinors vs Humans takes bans");
        assert_eq!(ceiling, 39, "a fifth of its {cards} cards (R3114001)");
        let banned = banned_in(SetName::FelinorsVsHumans);
        assert!(
            banned <= ceiling,
            "{banned} Felinors vs Humans cards banned, more than {ceiling} (R5223002)"
        );
        assert!(!AI_DECK_GATED_SETS.contains(&SetName::FelinorsVsHumans));
    }

    // R3114001: each set the shadow ban takes holds at most its share of its non-token cards.
    #[test]
    fn r3114001_each_ban_set_holds_at_most_its_share_of_its_cards() {
        jackioh_cards::register_all();
        for row in SET_TABLE {
            let cards = non_token_cards(row.set);
            let banned = banned_in(row.set);
            match shadow_ban_ceiling(row.set, cards) {
                Some(most) => assert!(
                    banned <= most,
                    "{banned} of the {cards} {:?} cards banned, more than its share, {most} (R3114001)",
                    row.set
                ),
                None => assert_eq!(banned, 0, "{:?}: the shadow ban takes none of its cards", row.set),
            }
        }
    }

    #[test]
    fn r2203000_the_shadow_ban_holds_at_most_half_the_training_grounds_set() {
        jackioh_cards::register_all();
        let cards = ai_pool()
            .iter()
            .filter(|id| def_of(None, id).set == SetName::TrainingGrounds)
            .count();
        assert!(cards > 0, "the set deals its cards");
        let banned = SHADOW_BAN
            .iter()
            .filter(|(def_id, _)| def_of(None, def_id).set == SetName::TrainingGrounds)
            .count();
        assert!(
            banned <= cards / 2,
            "{banned} of the {cards} Training Grounds cards banned, more than half (R2203000)"
        );
    }

    /// R2521010: the sets whose cards the shadow ban may hold (R3114001), so the unban lane may lift any.
    fn ban_sets() -> Vec<SetName> {
        SET_TABLE
            .iter()
            .filter(|row| row.shadow_ban_share.is_some())
            .map(|row| row.set)
            .collect()
    }

    #[test]
    fn r732000_r2521010_the_unbanned_ids_are_sorted_cards_of_the_ban_sets_out_of_the_ban() {
        jackioh_cards::register_all();
        assert!(
            SHADOW_UNBANNED.windows(2).all(|pair| pair[0] < pair[1]),
            "{SHADOW_UNBANNED:?}: not sorted by id"
        );
        for &def_id in SHADOW_UNBANNED {
            assert!(
                ban_sets().contains(&def_of(None, def_id).set),
                "{def_id}: the shadow ban takes no card of an earlier set (R732000)"
            );
            assert!(
                !SHADOW_BAN_IDS.contains(&def_id),
                "{def_id}: unbanned, so out of SHADOW_BAN"
            );
        }
    }

    /// R3575000 lifted S+ #81 and #157 by hand; R7563000's record swept both again, R10023000's watches both.
    #[test]
    fn r3575000_r7563000_a_later_sweep_ends_doomsayers_and_phantom_shipyards_lift() {
        jackioh_cards::register_all();
        for def_id in ["stinkyscapeplus-081", "stinkyscapeplus-157"] {
            assert_eq!(def_of(None, def_id).set, SetName::StinkyscapePlus, "{def_id}");
            assert!(
                !SHADOW_UNBANNED.contains(&def_id),
                "{def_id}: swept again, so no longer lifted"
            );
            assert!(!SHADOW_BAN_IDS.contains(&def_id), "{def_id}: not banned");
            assert!(
                SHADOW_WATCH.iter().any(|(id, _)| *id == def_id),
                "{def_id}: watched"
            );
        }
    }

    /// R5678002: wave 2's sweep banned 6 of the set's 43 cards, within its fifth; the gate holds none of it.
    #[test]
    fn r5678002_the_shadow_ban_holds_at_most_a_fifth_of_the_stinkyscape_plus_plus_cards() {
        jackioh_cards::register_all();
        let cards = non_token_cards(SetName::StinkyscapePlusPlus);
        assert_eq!(cards, 43, "the set's numbered cards");
        let ceiling =
            shadow_ban_ceiling(SetName::StinkyscapePlusPlus, cards).expect("Stinkyscape++ takes bans");
        assert_eq!(ceiling, 8, "a fifth of its {cards} cards (R3114001)");
        let banned = banned_in(SetName::StinkyscapePlusPlus);
        assert!(
            banned <= ceiling,
            "{banned} Stinkyscape++ cards banned, more than {ceiling} (R5678002)"
        );
        assert!(!AI_DECK_GATED_SETS.contains(&SetName::StinkyscapePlusPlus));
    }

    /// R8000000: none for an `error`, and the gate holds none of the set.
    #[test]
    fn r8000000_the_shadow_ban_holds_at_most_a_fifth_of_the_vainglorious_cards() {
        jackioh_cards::register_all();
        let cards = non_token_cards(SetName::Vainglorious);
        assert_eq!(cards, 219, "the set's numbered cards");
        let ceiling = shadow_ban_ceiling(SetName::Vainglorious, cards).expect("Vainglorious takes bans");
        assert_eq!(ceiling, 43, "a fifth of its {cards} cards (R3114001)");
        let banned = banned_in(SetName::Vainglorious);
        assert!(
            banned <= ceiling,
            "{banned} Vainglorious cards banned, more than {ceiling} (R8000000)"
        );
        assert!(
            SHADOW_BAN
                .iter()
                .all(|(def_id, reason)| !(def_id.starts_with("vainglorious-")
                    && reason.starts_with("error: "))),
            "no Vainglorious card banned for an error"
        );
        assert!(
            SHADOW_WATCH.iter().any(|(id, _)| *id == "vainglorious-216"),
            "VG #216, cut short, keeps its 2026-12-19 watch row"
        );
        assert!(!AI_DECK_GATED_SETS.contains(&SetName::Vainglorious));
    }

    /// R9664001's ten slow cards.
    #[test]
    fn r9664001_r10023000_the_ten_slow_cards_are_no_longer_banned() {
        for def_id in [
            "felinorsvshumans-051",
            "felinorsvshumans-139",
            "felinorsvshumans-178",
            "stinkyscape-089",
            "stinkyscape-159",
            "stinkyscapeplus-004",
            "stinkyscapeplus-018",
            "stinkyscapeplus-147",
            "stinkyscapeplusplus-005",
            "stinkyscapeplusplus-038",
        ] {
            assert!(!SHADOW_UNBANNED.contains(&def_id), "{def_id}: lifted by hand");
            assert!(
                !SHADOW_BAN_IDS.contains(&def_id),
                "{def_id}: no slow decision left"
            );
            assert_eq!(
                SHADOW_WATCH.iter().any(|(id, _)| *id == def_id),
                ![
                    "felinorsvshumans-051",
                    "felinorsvshumans-139",
                    "stinkyscapeplusplus-038"
                ]
                .contains(&def_id),
                "{def_id}: watched when at risk, and in neither table when cleared"
            );
        }
        let slow: Vec<&str> = SHADOW_BAN
            .iter()
            .filter(|(_, why)| why.starts_with("timeout: "))
            .map(|(id, _)| *id)
            .collect();
        assert_eq!(slow, ["traininggrounds-037"]);
        assert!(SHADOW_BAN.iter().all(|(_, why)| !why.contains("error")));
    }

    #[test]
    fn r10023000_the_ban_is_the_four_cards_the_newest_record_bans() {
        let starts = [
            ("stinkyscape-004", "neverPlayed: easy (Radiant): "),
            ("stinkyscape-039", "neverPlayed: easy (Radiant): "),
            ("stinkyscapeplus-052", "neverPlayed: hard: "),
            ("traininggrounds-037", "timeout: hard: "),
        ];
        assert_eq!(SHADOW_BAN_IDS.to_vec(), starts.map(|(id, _)| id));
        for ((def_id, reason), (_, start)) in SHADOW_BAN.iter().zip(starts) {
            assert!(reason.starts_with(start), "{def_id}: {reason}");
            assert!(
                !SHADOW_WATCH.iter().any(|(id, _)| id == def_id),
                "{def_id}: banned, so not watched"
            );
        }
        for def_id in ["vaingloriousplus-010", "vaingloriousplus-022"] {
            assert!(
                SHADOW_WATCH.iter().any(|(id, _)| *id == def_id),
                "{def_id}: banned by R9664000's record, watched since"
            );
        }
    }

    /// R9664000: within the fifth R3114001 allows, and none for an error.
    #[test]
    fn r9664000_the_sweep_of_record_bans_at_most_a_fifth_of_vainglorious_plus() {
        jackioh_cards::register_all();
        let banned: Vec<_> = SHADOW_BAN
            .iter()
            .filter(|(id, _)| id.starts_with("vaingloriousplus-"))
            .collect();
        assert!(banned.len() * 5 <= 22, "{banned:?}");
        assert!(
            banned.iter().all(|(_, why)| !why.starts_with("error: ")),
            "{banned:?}"
        );
    }

    /// R8001000: swept, not lifted.
    #[test]
    fn r8001000_no_vainglorious_card_is_shadow_banned() {
        jackioh_cards::register_all();
        let vainglorious: Vec<&str> = SHADOW_BAN_IDS
            .iter()
            .chain(SHADOW_UNBANNED)
            .copied()
            .filter(|def_id| def_of(None, def_id).set == SetName::Vainglorious)
            .collect();
        assert!(vainglorious.is_empty(), "{vainglorious:?}");
    }

    /// R8000002: swept again by R8001000.
    #[test]
    fn r8000002_a_later_sweep_of_record_replaces_the_follow_ups_four_bans() {
        jackioh_cards::register_all();
        for def_id in [
            "vainglorious-056",
            "vainglorious-081",
            "vainglorious-114",
            "vainglorious-115",
        ] {
            assert!(!SHADOW_BAN_IDS.contains(&def_id), "{def_id}: banned");
            assert!(!SHADOW_UNBANNED.contains(&def_id), "{def_id}: lifted, not swept");
            assert!(
                SHADOW_WATCH.iter().any(|(id, _)| *id == def_id),
                "{def_id}: at risk and cleared, so watched"
            );
        }
    }

    /// R5679005: the four lifted cards. R7563000: a later sweep judges them, so they leave the unban lane.
    #[test]
    fn r5679005_r7563000_r8388000_r9664001_r10023000_the_four_swept_again_hold_the_newest_records_verdicts() {
        jackioh_cards::register_all();
        for def_id in [
            "stinkyscapeplusplus-005",
            "stinkyscapeplusplus-016",
            "stinkyscapeplusplus-018",
            "stinkyscapeplusplus-037",
        ] {
            assert_eq!(def_of(None, def_id).set, SetName::StinkyscapePlusPlus, "{def_id}");
            assert!(
                !SHADOW_UNBANNED.contains(&def_id),
                "{def_id}: swept again, so no longer lifted"
            );
            assert!(
                SHADOW_WATCH.iter().any(|(id, _)| id == &def_id),
                "{def_id}: watched"
            );
        }
        let banned: Vec<&str> = SHADOW_BAN_IDS
            .iter()
            .copied()
            .filter(|def_id| def_of(None, def_id).set == SetName::StinkyscapePlusPlus)
            .collect();
        assert!(
            banned.is_empty(),
            "the 2026-12-19 sweep's bans (R8388000) are cleared (R9186000), and R9664001's two slow cards \
             since (R10023000): {banned:?}"
        );
    }

    #[test]
    fn r7563000_r8388000_r10023000_a_sweep_of_record_that_sweeps_every_lifted_card_empties_the_unban_lane() {
        jackioh_cards::register_all();
        assert!(SHADOW_UNBANNED.is_empty(), "{SHADOW_UNBANNED:?}");
        assert_eq!(SHADOW_BAN.len(), 4, "{SHADOW_BAN_IDS:?}");
        for def_id in [
            "meditative-021",
            "meditative-033",
            "meditative-092",
            "stinkyscape-149",
            "traininggrounds-025",
        ] {
            assert!(
                !SHADOW_BAN_IDS.contains(&def_id),
                "{def_id}: cleared or watched, not banned"
            );
        }
        assert!(
            !SHADOW_WATCH.iter().any(|(id, _)| *id == "meditative-021"),
            "Meditative #21: cleared, so no row"
        );
        assert!(
            !SHADOW_BAN_IDS.contains(&"stinkyscapeplus-081"),
            "Doomsayer: watched"
        );
    }

    /// R8388000: of the 2026-12-19 sweep's 30 `error` bans, later sweeps cleared 17 (R8000000), 6 (R8927000)
    /// and 7 (R9018000).
    #[test]
    fn r8388000_the_2026_12_19_sweep_stands_its_error_bans_among_them_each_set_within_its_ceiling() {
        jackioh_cards::register_all();
        let errors: Vec<&str> = SHADOW_BAN
            .iter()
            .filter(|(_, reason)| reason.starts_with("error: "))
            .map(|(def_id, _)| *def_id)
            .collect();
        assert_eq!(errors.len(), 30 - 17 - 6 - 7, "{errors:?}");
        let mut sets: Vec<SetName> = SHADOW_BAN
            .iter()
            .map(|(def_id, _)| def_of(None, def_id).set)
            .collect();
        sets.dedup();
        for set in sets {
            let cards = non_token_cards(set);
            let ceiling = shadow_ban_ceiling(set, cards)
                .unwrap_or_else(|| panic!("{set}: the ban never takes it, yet holds a card of it"));
            assert!(
                banned_in(set) <= ceiling,
                "{set}: {} banned, more than {ceiling}",
                banned_in(set)
            );
        }
        assert!(
            !SHADOW_BAN_IDS.contains(&"vainglorious-103"),
            "VG #103: swept again by R8000000's record"
        );
    }

    /// R8927000: swept again and flagged for nothing.
    #[test]
    fn r8927000_the_cards_swept_again_hold_no_hidden_card_error_ban() {
        for def_id in [
            "felinorsvshumans-020",
            "felinorsvshumans-039",
            "felinorsvshumans-062",
            "felinorsvshumans-063",
            "meditative-009",
            "meditative-016",
        ] {
            assert!(!SHADOW_UNBANNED.contains(&def_id), "{def_id}: lifted by hand");
            let row = SHADOW_BAN.iter().find(|(id, _)| *id == def_id);
            assert_eq!(row, None, "{def_id}: the sweep found no flag");
        }
    }

    /// R9018000: the seven R8927000's sweep did not reach.
    #[test]
    fn r9018000_the_last_cards_swept_again_hold_no_hidden_card_error_ban() {
        for def_id in [
            "meditativeplus-023",
            "stinkyscape-039",
            "stinkyscape-127",
            "stinkyscapeplus-142",
            "stinkyscapeplus-145",
            "stinkyscapeplus-147",
            "stinkyscapeplusplus-024",
        ] {
            assert!(!SHADOW_UNBANNED.contains(&def_id), "{def_id}: lifted by hand");
            let row = SHADOW_BAN.iter().find(|(id, _)| *id == def_id);
            if def_id == "stinkyscape-039" {
                // R10023000.
                assert!(
                    row.is_some_and(|(_, why)| why.starts_with("neverPlayed: easy (Radiant): ")),
                    "{row:?}"
                );
            } else {
                assert_eq!(row, None, "{def_id}: the sweep found no flag");
            }
        }
    }

    /// R9089000's seven, less the four R9459000 pins.
    #[test]
    fn r9089000_the_cards_swept_again_hold_the_verdicts_of_the_new_record() {
        let row = |table: &[(&str, &'static str)], def_id: &str| {
            table
                .iter()
                .find(|(id, _)| *id == def_id)
                .map(|(_, reason)| *reason)
        };
        for def_id in ["meditative-048", "stinkyscapeplus-081", "stinkyscapeplus-089"] {
            assert!(!SHADOW_UNBANNED.contains(&def_id), "{def_id}: lifted by hand");
            assert_eq!(row(SHADOW_BAN, def_id), None, "{def_id}: lifted");
            assert!(row(SHADOW_WATCH, def_id).is_some(), "{def_id}: watched");
        }
    }

    /// R9186000: the nine cards R9089000's sweep did not reach.
    #[test]
    fn r9186000_the_cards_swept_again_hold_the_verdicts_of_the_new_record() {
        let row = |table: &[(&str, &'static str)], def_id: &str| {
            table
                .iter()
                .find(|(id, _)| *id == def_id)
                .map(|(_, reason)| *reason)
        };
        let olivian_expanse = "stinkyscape-004";
        let reason = row(SHADOW_BAN, olivian_expanse).expect("S #4: banned again");
        assert!(reason.starts_with("neverPlayed: easy (Radiant): "), "{reason}");
        assert_eq!(row(SHADOW_WATCH, olivian_expanse), None, "banned, so not watched");
        let watched = [
            "felinorsvshumans-034",
            "felinorsvshumans-114",
            "felinorsvshumans-173",
            "felinorsvshumans-183",
            "meditativeplus-022",
            "stinkyscape-022",
        ];
        let cleared = ["felinorsvshumans-115", "stinkyscapeplusplus-041"];
        for def_id in watched.into_iter().chain(cleared) {
            assert!(!SHADOW_UNBANNED.contains(&def_id), "{def_id}: lifted by hand");
            assert_eq!(row(SHADOW_BAN, def_id), None, "{def_id}: no longer banned");
            assert_eq!(
                row(SHADOW_WATCH, def_id).is_some(),
                watched.contains(&def_id),
                "{def_id}: watched when at risk, and in neither table when cleared"
            );
        }
    }

    /// R9459000: the four banned cards whose printed cost or text changed after the sweep that banned them.
    #[test]
    fn r9459000_the_banned_cards_changed_since_their_sweep_hold_the_verdicts_of_the_new_record() {
        let row = |table: &[(&str, &'static str)], def_id: &str| {
            table
                .iter()
                .find(|(id, _)| *id == def_id)
                .map(|(_, reason)| *reason)
        };
        let airblast_drill = "stinkyscapeplus-052";
        let reason = row(SHADOW_BAN, airblast_drill).expect("S+ #52: banned again");
        assert!(
            reason.starts_with("neverPlayed: hard: ") && reason.contains("; hard (Radiant): "),
            "{reason}"
        );
        assert!(!reason.contains("easy"), "played on Easy: {reason}");
        assert_eq!(row(SHADOW_WATCH, airblast_drill), None, "banned, so not watched");
        for def_id in ["meditative-026", "stinkyscapeplus-053", "stinkyscapeplus-069"] {
            assert!(!SHADOW_UNBANNED.contains(&def_id), "{def_id}: lifted by hand");
            assert_eq!(row(SHADOW_BAN, def_id), None, "{def_id}: no longer banned");
            assert!(row(SHADOW_WATCH, def_id).is_some(), "{def_id}: watched");
        }
    }

    #[test]
    fn r732000_the_gate_is_lifted_and_generation_json_counts_the_table() {
        // Generation 9 lifted R1390's gate (#1884, #1885); each later set's lifted with its sweep (R3574000,
        // R5223002, R5678002, R8000000, R9664000).
        assert!(AI_DECK_GATED_SETS.is_empty());
        let record: Value = serde_json::from_str(GENERATION_JSON).expect("generation.json is JSON");
        assert_eq!(record["shadowBan"].as_u64(), Some(SHADOW_BAN.len() as u64));
        assert!(record["generation"].as_i64().unwrap_or_default() >= 9, "{record}");
    }
}

mod a_cards_uses_r6496000 {
    use super::*;

    const BODY: &str = "core-008";
    const FIELD: &str = "core-011";

    fn instance_id(state: &GameState, owner: PlayerId, def_id: &str) -> String {
        jackioh_engine::every_instance(state)
            .find(|card| card.owner == owner && card.def_id == def_id)
            .map(|card| card.id.clone())
            .expect("setup")
    }

    fn play(id: &str) -> ActionBody {
        json_as::<ActionBody>(json!({ "type": "play", "instanceId": id }))
    }

    fn activate(id: &str) -> ActionBody {
        json_as::<ActionBody>(json!({ "type": "activate", "instanceId": id }))
    }

    fn tracked() -> Vec<SweepStats> {
        vec![
            json_as::<SweepStats>(stats(json!({ "defId": BODY }))),
            json_as::<SweepStats>(stats(json!({ "defId": FIELD }))),
        ]
    }

    fn counts(cards: &[SweepStats]) -> Vec<(i32, i32, i32)> {
        cards
            .iter()
            .map(|card| (card.plays, card.uses, card.landed_uses))
            .collect()
    }

    fn turn_later(state: &GameState, turns: i32) -> GameState {
        let mut out = state.clone();
        out.turn += turns;
        out
    }

    #[test]
    fn r6496000_a_play_and_its_use_the_same_turn_count_a_play_a_use_and_a_landed_use() {
        let state = running();
        let id = instance_id(&state, AI, BODY);
        let mut cards = tracked();
        let mut marks = SweepMarks::default();
        record_sweep_action(&mut cards, &mut marks, &state, &state, AI, AI, &play(&id));
        record_sweep_action(&mut cards, &mut marks, &state, &state, AI, AI, &activate(&id));
        assert_eq!(counts(&cards), vec![(1, 1, 1), (0, 0, 0)]);
        record_sweep_action(&mut cards, &mut marks, &state, &state, AI, AI, &activate(&id));
        assert_eq!(counts(&cards), vec![(1, 2, 1), (0, 0, 0)]);
    }

    #[test]
    fn r6496000_a_use_on_a_later_turn_counts_in_uses_and_not_in_landed_uses() {
        let state = running();
        let id = instance_id(&state, AI, BODY);
        let mut cards = tracked();
        let mut marks = SweepMarks::default();
        record_sweep_action(&mut cards, &mut marks, &state, &state, AI, AI, &play(&id));
        let later = turn_later(&state, 2);
        record_sweep_action(&mut cards, &mut marks, &later, &later, AI, AI, &activate(&id));
        assert_eq!(counts(&cards), vec![(1, 1, 0), (0, 0, 0)]);
    }

    #[test]
    fn r6496000_a_card_already_on_the_field_counts_a_use_and_no_play() {
        let state = running();
        let id = instance_id(&state, AI, FIELD);
        let mut cards = tracked();
        let mut marks = SweepMarks::default();
        record_sweep_action(&mut cards, &mut marks, &state, &state, AI, AI, &activate(&id));
        assert_eq!(counts(&cards), vec![(0, 0, 0), (0, 1, 0)]);
    }

    #[test]
    fn r6496000_the_other_seats_activate_and_play_count_in_neither() {
        let state = running();
        let own = instance_id(&state, AI, BODY);
        let theirs = instance_id(&state, HUMAN, BODY);
        let mut cards = tracked();
        let mut marks = SweepMarks::default();
        record_sweep_action(&mut cards, &mut marks, &state, &state, HUMAN, AI, &play(&theirs));
        record_sweep_action(
            &mut cards,
            &mut marks,
            &state,
            &state,
            HUMAN,
            AI,
            &activate(&theirs),
        );
        record_sweep_action(&mut cards, &mut marks, &state, &state, HUMAN, AI, &activate(&own));
        assert_eq!(counts(&cards), vec![(0, 0, 0), (0, 0, 0)]);
        assert!(marks.is_empty());
    }

    #[test]
    fn r6496000_an_instance_that_names_no_tracked_card_counts_nowhere() {
        let state = running();
        let untracked = instance_id(&state, HUMAN, "core-005");
        let mut cards = tracked();
        let mut marks = SweepMarks::default();
        record_sweep_action(
            &mut cards,
            &mut marks,
            &state,
            &state,
            AI,
            AI,
            &activate(&untracked),
        );
        record_sweep_action(
            &mut cards,
            &mut marks,
            &state,
            &state,
            AI,
            AI,
            &activate("nowhere"),
        );
        assert_eq!(counts(&cards), vec![(0, 0, 0), (0, 0, 0)]);
    }

    #[test]
    fn r6496000_a_slice_written_before_reads_both_counts_as_0_and_a_flag_does_not_move() {
        let old = stats(json!({ "affordableTurns": 20, "plays": 0 }));
        assert!(old.get("uses").is_none() && old.get("landedUses").is_none());
        let typed = json_as::<SweepStats>(old.clone());
        assert_eq!((typed.uses, typed.landed_uses), (0, 0));
        let used = json_as::<SweepStats>(spread(old, Some(&json!({ "uses": 9, "landedUses": 4 }))));
        assert_eq!(js(sweep_flags(&typed)), js(sweep_flags(&used)));
        assert_eq!(js(half_flags(&typed)), js(half_flags(&used)));
    }
}

mod r8153000_a_play_counts_its_turn {
    use super::*;

    const TRIGOR: &str = "traininggrounds-025";
    const BODY: &str = "core-008";

    fn turn(p1: Value) -> GameState {
        jackioh_cards::register_all();
        scenario(json!({ "seed": "r8153000", "p1": p1 })).state().clone()
    }

    fn trigor_turn(units: usize) -> GameState {
        turn(json!({ "hand": [TRIGOR], "field": vec![BODY; units], "mana": 3 }))
    }

    fn later(state: &GameState, turns: i32) -> GameState {
        let mut out = state.clone();
        out.turn += turns;
        out
    }

    fn tracked(def_id: &str) -> Vec<SweepStats> {
        vec![json_as::<SweepStats>(stats(
            json!({ "defId": def_id, "drawnGames": 0 }),
        ))]
    }

    /// The AI's `nth` copy of `def_id` in hand, played.
    fn play(state: &GameState, def_id: &str, nth: usize) -> ActionBody {
        let id = zone_cards(state, AI, OffFieldZone::Hand)
            .iter()
            .filter(|card| card.def_id == def_id)
            .nth(nth)
            .map(|card| card.id.clone())
            .expect("setup");
        json_as::<ActionBody>(json!({ "type": "play", "instanceId": id }))
    }

    /// (affordable, playable, plays).
    fn counts(cards: &[SweepStats]) -> (i32, i32, i32) {
        (cards[0].affordable_turns, cards[0].playable_turns, cards[0].plays)
    }

    fn act(
        cards: &mut [SweepStats],
        marks: &mut SweepMarks,
        state: &GameState,
        seat: PlayerId,
        action: &ActionBody,
    ) {
        record_sweep_action(cards, marks, state, state, seat, AI, action);
    }

    #[test]
    fn r8153000_a_card_tutored_mid_turn_and_played_counts_that_turn_affordable_and_playable_once() {
        let start = turn(json!({ "hand": ["core-005"] }));
        let tutored = turn(json!({ "hand": [BODY, BODY] }));
        assert_eq!(start.turn, tutored.turn);
        let mut cards = tracked(BODY);
        let mut marks = SweepMarks::default();
        record_sweep_turn(&mut cards, &mut marks, &start, AI);
        assert_eq!(counts(&cards), (0, 0, 0));
        assert!(never_swept(&cards[0]));

        act(&mut cards, &mut marks, &tutored, AI, &play(&tutored, BODY, 0));
        assert_eq!(counts(&cards), (1, 1, 1));
        assert!(!never_swept(&cards[0]));
        act(&mut cards, &mut marks, &tutored, AI, &play(&tutored, BODY, 1));
        assert_eq!(counts(&cards), (1, 1, 2));

        let next = later(&tutored, 2);
        act(&mut cards, &mut marks, &next, AI, &play(&next, BODY, 0));
        assert_eq!(counts(&cards), (2, 2, 3));
    }

    #[test]
    fn r8153000_a_tribute_affordable_at_turn_start_and_playable_only_by_its_play_counts_the_playable_turn() {
        let state = trigor_turn(2);
        let mut cards = tracked(TRIGOR);
        let mut marks = SweepMarks::default();
        record_sweep_turn(&mut cards, &mut marks, &state, AI);
        assert_eq!(counts(&cards), (1, 0, 0));
        act(&mut cards, &mut marks, &state, AI, &play(&state, TRIGOR, 0));
        assert_eq!(counts(&cards), (1, 1, 1));
    }

    #[test]
    fn r8153000_a_card_its_turn_start_counted_is_not_counted_again_by_its_play() {
        let state = trigor_turn(3);
        let mut cards = tracked(TRIGOR);
        let mut marks = SweepMarks::default();
        record_sweep_turn(&mut cards, &mut marks, &state, AI);
        assert_eq!(counts(&cards), (1, 1, 0));
        act(&mut cards, &mut marks, &state, AI, &play(&state, TRIGOR, 0));
        assert_eq!(counts(&cards), (1, 1, 1));
        record_sweep_turn(&mut cards, &mut marks, &state, AI);
        assert_eq!(counts(&cards), (1, 1, 1));
    }

    #[test]
    fn r8153000_a_card_drawn_mid_turn_and_never_played_still_counts_from_its_next_turn_start() {
        let start = turn(json!({ "hand": ["core-005"] }));
        let drawn = trigor_turn(3);
        let mut cards = tracked(TRIGOR);
        let mut marks = SweepMarks::default();
        record_sweep_turn(&mut cards, &mut marks, &start, AI);
        record_sweep_draws(&mut cards, &start, &drawn, AI);
        let other = json_as::<ActionBody>(json!({ "type": "activate", "instanceId": "nowhere" }));
        act(&mut cards, &mut marks, &drawn, AI, &other);
        assert_eq!((cards[0].drawn_games, counts(&cards)), (1, (0, 0, 0)));

        record_sweep_turn(&mut cards, &mut marks, &later(&drawn, 2), AI);
        assert_eq!(counts(&cards), (1, 1, 0));
        assert!(!never_swept(&cards[0]));
    }

    #[test]
    fn r8153000_the_other_seats_play_backfills_nothing() {
        let state = running();
        let theirs = jackioh_engine::every_instance(&state)
            .find(|card| card.owner == HUMAN && card.def_id == BODY)
            .map(|card| card.id.clone())
            .expect("setup");
        let mut cards = tracked(BODY);
        let mut marks = SweepMarks::default();
        let action = json_as::<ActionBody>(json!({ "type": "play", "instanceId": theirs }));
        act(&mut cards, &mut marks, &state, HUMAN, &action);
        assert_eq!(counts(&cards), (0, 0, 0));
        assert!(marks.is_empty());
    }

    #[test]
    fn r8153000_a_played_card_is_never_unswept_even_in_a_slice_written_before() {
        let older = |plays: i32| -> SweepResult {
            json_as(json!({
                "defId": BODY, "games": 8, "drawnGames": 8, "affordableTurns": 0, "plays": plays,
                "errors": 0, "timeouts": 0, "evalDeltaSum": 0, "evalDeltaCount": plays, "tier": "easy",
                "flags": [], "unswept": true,
            }))
        };
        assert!(!never_swept(&older(1)));
        let judged = sweep_verdict(&[older(1)], &[]);
        assert_eq!((judged.unswept, judged.reason, judged.watch), (false, None, None));
        assert!(never_swept(&older(0)));
        assert!(sweep_verdict(&[older(0)], &[]).unswept);
    }
}

mod r8301000_a_play_from_the_graveyard_counts {
    use super::*;

    /// S #21 Moonberry: a (1) Spell with its own Flashback (R783012), so it is playable from the graveyard.
    const MOONBERRY: &str = "stinkyscape-021";
    const BODY: &str = "core-008";

    fn turn(p1: Value) -> GameState {
        jackioh_cards::register_all();
        let mut s = scenario(json!({ "seed": "r8301000", "p1": p1 }));
        // R82: a rolled token with no play (R380) would end every turn, until fatigue ends the game.
        for player in PLAYER_IDS {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s.state().clone()
    }

    fn tracked(def_id: &str) -> Vec<SweepStats> {
        vec![json_as::<SweepStats>(stats(
            json!({ "defId": def_id, "drawnGames": 0 }),
        ))]
    }

    /// The `Play` `legal_actions` lists for the AI's graveyard copy of `def_id`, if any.
    fn graveyard_play(state: &GameState, def_id: &str) -> Option<ActionBody> {
        let id = state.players[AI]
            .graveyard
            .iter()
            .find(|card| card.def_id == def_id)
            .map(|card| card.id.clone())?;
        legal_actions(state, AI)
            .into_iter()
            .find(|action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == id))
    }

    /// (affordable, playable, plays).
    fn counts(cards: &[SweepStats]) -> (i32, i32, i32) {
        (cards[0].affordable_turns, cards[0].playable_turns, cards[0].plays)
    }

    #[test]
    fn r8301000_a_play_from_the_graveyard_counts_a_play_and_its_evaluation_change() {
        let before = turn(json!({ "graveyard": [MOONBERRY], "mana": 3 }));
        let play = graveyard_play(&before, MOONBERRY).expect("Flashback lists the graveyard play");
        let result = reduce(
            &before,
            &Action::new(play.clone(), AI, "r8301000-play".to_string()),
        );
        assert_eq!(result.error, None);
        let after = result.state;

        let mut cards = tracked(MOONBERRY);
        let mut marks = SweepMarks::default();
        record_sweep_action(&mut cards, &mut marks, &before, &after, AI, AI, &play);
        assert_eq!(counts(&cards), (0, 1, 1));
        assert_eq!(cards[0].eval_delta_count, 1);
        let delta = evaluate(&after, AI, NextSwing::Enemy, &AI_EVAL)
            - evaluate(&before, AI, NextSwing::Enemy, &AI_EVAL);
        assert_eq!(cards[0].eval_delta_sum, delta);
        assert!(!never_swept(&cards[0]));
    }

    #[test]
    fn r8301000_a_turn_start_with_the_card_playable_only_from_the_graveyard_counts_a_playable_turn_and_no_affordable_turn()
     {
        let state = turn(json!({ "graveyard": [MOONBERRY], "mana": 3 }));
        assert!(graveyard_play(&state, MOONBERRY).is_some());
        let mut cards = tracked(MOONBERRY);
        let mut marks = SweepMarks::default();
        record_sweep_turn(&mut cards, &mut marks, &state, AI);
        assert_eq!(counts(&cards), (0, 1, 0));
        record_sweep_turn(&mut cards, &mut marks, &state, AI);
        assert_eq!(counts(&cards), (0, 1, 0));
    }

    #[test]
    fn r8301000_a_graveyard_card_with_no_legal_play_counts_nothing() {
        let state = turn(json!({ "graveyard": [BODY], "mana": 3 }));
        assert!(graveyard_play(&state, BODY).is_none());
        let mut cards = tracked(BODY);
        let mut marks = SweepMarks::default();
        record_sweep_turn(&mut cards, &mut marks, &state, AI);
        assert_eq!(counts(&cards), (0, 0, 0));
        assert!(marks.is_empty());
    }

    #[test]
    fn r8301000_a_hand_copy_and_a_graveyard_copy_count_affordable_from_the_hand_and_playable_once() {
        let state = turn(json!({ "hand": [MOONBERRY], "graveyard": [MOONBERRY], "mana": 3 }));
        let mut cards = tracked(MOONBERRY);
        let mut marks = SweepMarks::default();
        record_sweep_turn(&mut cards, &mut marks, &state, AI);
        assert_eq!(counts(&cards), (1, 1, 0));
        let play = graveyard_play(&state, MOONBERRY).expect("Flashback lists the graveyard play");
        record_sweep_action(&mut cards, &mut marks, &state, &state, AI, AI, &play);
        assert_eq!(counts(&cards), (1, 1, 1));
    }

    #[test]
    fn r8301000_a_graveyard_play_on_a_turn_its_start_missed_backfills_playable_and_not_affordable() {
        let start = turn(json!({ "hand": ["core-005"] }));
        let buried = turn(json!({ "graveyard": [MOONBERRY], "mana": 3 }));
        assert_eq!(start.turn, buried.turn);
        let mut cards = tracked(MOONBERRY);
        let mut marks = SweepMarks::default();
        record_sweep_turn(&mut cards, &mut marks, &start, AI);
        assert_eq!(counts(&cards), (0, 0, 0));
        let play = graveyard_play(&buried, MOONBERRY).expect("Flashback lists the graveyard play");
        record_sweep_action(&mut cards, &mut marks, &buried, &buried, AI, AI, &play);
        assert_eq!(counts(&cards), (0, 1, 1));
    }
}

/// R390: the verdict the analysis notebooks re-judge in `analysis/jackioh_records` (`_pass2_flags`,
/// `_pass2_half_flags`), pinned row by row. `analysis/fixtures/sweep-verdict.expected.json` is held to
/// `sweep-verdict.jsonl` here and `load_sweep_pass2` is held to the same rows in `analysis/tests`, so a
/// comparison changed on one side only fails the test of the side left alone.
mod r390_the_analysis_loader_judges_as_the_sweep_does {
    use indexmap::IndexSet;

    use super::*;

    const PASS2_LINES: &str = include_str!("../../../../analysis/fixtures/sweep-verdict.jsonl");
    const EXPECTED_ROWS: &str = include_str!("../../../../analysis/fixtures/sweep-verdict.expected.json");

    fn names(flags: &[SweepFlag]) -> Value {
        js(flags.iter().map(|flag| flag.as_str()).collect::<Vec<_>>())
    }

    /// A pass-1 line with no games, so `sweep_verdict` takes its card's id from it, as the sweep's own
    /// pass 1 would give it (a filler-only card forces no pass-2 line).
    fn empty_pass1(card: &str, tier: &str) -> SweepResult {
        json_as(json!({
            "defId": card, "games": 0, "drawnGames": 0, "affordableTurns": 0, "plays": 0, "errors": 0,
            "timeouts": 0, "evalDeltaSum": 0, "evalDeltaCount": 0, "tier": tier, "flags": [], "unswept": false,
        }))
    }

    #[test]
    fn r390_sweep_verdict_rows_match_the_analysis_fixture() {
        let pass2: Vec<SweepPass2> = PASS2_LINES
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(|line| json_as(serde_json::from_str::<Value>(line).expect("a JSON line")))
            .collect();
        let expected: Vec<Value> = serde_json::from_str(EXPECTED_ROWS).expect("the expected rows");

        // Every card, tier and face the lines hold has a row, and no row stands without one.
        let mut dealt: IndexSet<(String, String, String)> = IndexSet::new();
        for line in &pass2 {
            for card in &line.cards {
                dealt.insert((
                    card.def_id.clone(),
                    js(line.tier).as_str().expect("a tier").to_string(),
                    card.face.as_str().to_string(),
                ));
            }
        }
        let rows: IndexSet<(String, String, String)> = expected
            .iter()
            .map(|row| {
                let text = |key: &str| row[key].as_str().expect(key).to_string();
                (text("card"), text("tier"), text("face"))
            })
            .collect();
        assert_eq!(rows, dealt);
        assert_eq!(rows.len(), expected.len(), "a card, tier and face has one row");

        for row in &expected {
            let card = row["card"].as_str().expect("card");
            let tier: Difficulty = json_as(row["tier"].clone());
            let face: SweepFace = json_as(row["face"].clone());
            let label = format!("{card} at {tier:?} ({face})");

            assert_eq!(
                names(&face_flags(card, &[], &pass2, tier, face)),
                row["flags"],
                "{label}: flags"
            );
            assert_eq!(
                names(&half_flags(&pass2_stats(&pass2, card, tier, face))),
                row["halfFlags"],
                "{label}: halfFlags"
            );
        }

        // The verdict is the card's: its rows' flags together, and the first status of these they hold.
        let cards: IndexSet<&str> = expected
            .iter()
            .map(|row| row["card"].as_str().expect("card"))
            .collect();
        for card in cards {
            let rows: Vec<&Value> = expected
                .iter()
                .filter(|row| row["card"].as_str() == Some(card))
                .collect();
            let held = |key: &str, value: &str| {
                rows.iter().any(|row| match &row[key] {
                    Value::Array(items) => items.iter().any(|item| item.as_str() == Some(value)),
                    other => other.as_str() == Some(value),
                })
            };
            let flags: Vec<&str> = FLAGS.iter().copied().filter(|flag| held("flags", flag)).collect();
            let status = ["banned", "watched", "cleared", "unswept"]
                .into_iter()
                .find(|status| held("status", status))
                .expect("a status");

            let verdict = sweep_verdict(
                &[empty_pass1(card, rows[0]["tier"].as_str().expect("tier"))],
                &pass2,
            );
            let judged = if verdict.reason.is_some() {
                "banned"
            } else if verdict.watch.is_some() {
                "watched"
            } else if verdict.unswept {
                "unswept"
            } else {
                "cleared"
            };
            assert_eq!(judged, status, "{card}: status");
            assert_eq!(names(&verdict.flags), js(flags), "{card}: the verdict's flags");
        }

        // The rows leave no flag, half flag or status unexercised, so a fixture thinned out cannot pass.
        let seen = |key: &str| -> IndexSet<String> {
            expected
                .iter()
                .flat_map(|row| match &row[key] {
                    Value::Array(items) => items
                        .iter()
                        .map(|item| item.as_str().expect(key).to_string())
                        .collect(),
                    other => vec![other.as_str().expect(key).to_string()],
                })
                .collect()
        };
        for (key, wanted) in [
            ("flags", FLAGS),
            ("halfFlags", &["neverPlayed", "selfHarm", "selfKill"][..]),
        ] {
            for flag in wanted {
                assert!(seen(key).contains(*flag), "{key} never holds {flag}");
            }
        }
        for status in ["banned", "watched", "cleared", "unswept"] {
            assert!(seen("status").contains(status), "no row is {status}");
        }
    }
}

/// R8416000: a face never played is banned only when `(1 - p)^n <= neverPlayedOdds` at its other face's rate.
mod r8416000_a_never_played_ban_needs_its_games_to_tell {
    use super::*;

    /// M #26 Alternate Fate forced at `tier` on `face`.
    fn line(tier: &str, face: &str, playable: i32, plays: i32) -> Value {
        pass2_of(
            "meditative-026",
            tier,
            vec![json!({
                "face": face, "affordableTurns": playable, "plays": plays, "evalDeltaCount": plays,
            })],
            json!([]),
        )
    }

    fn judged(lines: &[Value]) -> SweepVerdict {
        sweep_verdict(&[], &passes(lines))
    }

    fn hard_flags(lines: &[Value], face: SweepFace) -> Vec<SweepFlag> {
        face_flags("meditative-026", &[], &passes(lines), Difficulty::Hard, face)
    }

    const RADIANT_22: &str = "neverPlayed: hard (Radiant): affordable in hand on 22 turns and playable on 22 over 24 pass-2 games, never played";

    #[test]
    fn r8416000_never_played_odds_is_0_05() {
        assert_eq!(AI_SWEEP.never_played_odds, 0.05); // R8416000
        assert_eq!(AI_SWEEP.ban_affordable_turns, 6); // R390, R8416000: the other face's floor for a rate
    }

    // The 12-15 sweep of record's numbers for M #26 at Hard.
    #[test]
    fn r8416000_m26s_radiant_face_22_turns_no_play_against_13_of_441_is_watched_with_odds_0_52() {
        let lines = [line("hard", "base", 441, 13), line("hard", "radiant", 22, 0)];
        let verdict = judged(&lines);
        assert_eq!(verdict.reason, None);
        assert!(verdict.flags.is_empty());
        assert_eq!(
            verdict.watch.as_deref(),
            Some(
                "at risk: hard (Radiant): pass 2 affordable on 22 turns and playable on 22 over 24 games, never played, \
                 no play had odds 0.52 at its base face's 13 play(s) on 441 playable turns, above 0.05"
            )
        );
        assert!(hard_flags(&lines, SweepFace::Radiant).is_empty());
        assert!(hard_flags(&lines, SweepFace::Base).is_empty());
    }

    #[test]
    fn r8416000_a_rate_putting_the_odds_at_0_04_bans_it() {
        let odds = (1.0 - 60.0 / 441.0_f64).powf(22.0);
        assert!((0.0395..0.0405).contains(&odds), "{odds}");
        let lines = [line("hard", "base", 441, 60), line("hard", "radiant", 22, 0)];
        let verdict = judged(&lines);
        assert_eq!(verdict.reason.as_deref(), Some(RADIANT_22));
        assert_eq!(verdict.watch, None);
        assert_eq!(
            hard_flags(&lines, SweepFace::Radiant),
            vec![SweepFlag::NeverPlayed]
        );
    }

    // 0.75^n: 0.056 on 10 turns, 0.042 on 11.
    #[test]
    fn r8416000_the_odds_bound_bans_from_the_first_turn_count_at_or_below_it() {
        let status = |turns: i32| {
            let verdict = judged(&[line("hard", "base", 12, 3), line("hard", "radiant", turns, 0)]);
            (verdict.reason.is_some(), verdict.watch.is_some())
        };
        assert_eq!(status(10), (false, true));
        assert_eq!(status(11), (true, false));
        assert_eq!(status(12), (true, false));
    }

    #[test]
    fn r8416000_with_no_rate_the_verdict_is_todays() {
        assert_eq!(
            judged(&[line("hard", "radiant", 22, 0)]).reason.as_deref(),
            Some(RADIANT_22)
        );
        assert_eq!(
            judged(&[line("hard", "base", 441, 0), line("hard", "radiant", 22, 0)])
                .reason
                .as_deref(),
            Some(
                "neverPlayed: hard: affordable in hand on 441 turns and playable on 441 over 24 pass-2 games, never played; \
                 hard (Radiant): affordable in hand on 22 turns and playable on 22 over 24 pass-2 games, never played"
            )
        );
        let short = AI_SWEEP.ban_affordable_turns - 1;
        assert_eq!(
            judged(&[line("hard", "base", short, short), line("hard", "radiant", 22, 0)])
                .reason
                .as_deref(),
            Some(RADIANT_22)
        );
        // (5/6)^22 is 0.018, (5/6)^10 is 0.16.
        let at = AI_SWEEP.ban_affordable_turns;
        assert_eq!(
            judged(&[line("hard", "base", at, 1), line("hard", "radiant", 22, 0)])
                .reason
                .as_deref(),
            Some(RADIANT_22)
        );
        assert_eq!(
            judged(&[line("hard", "base", at, 1), line("hard", "radiant", 10, 0)]).reason,
            None
        );
    }

    #[test]
    fn r8416000_a_base_face_is_spared_by_its_radiant_faces_rate_alike() {
        // (1 - 2/24)^30 is 0.074.
        let lines = [line("hard", "base", 30, 0), line("hard", "radiant", 24, 2)];
        let verdict = judged(&lines);
        assert_eq!(verdict.reason, None);
        assert_eq!(
            verdict.watch.as_deref(),
            Some(
                "at risk: hard: pass 2 affordable on 30 turns and playable on 30 over 24 games, never played, \
                 no play had odds 0.07 at its radiant face's 2 play(s) on 24 playable turns, above 0.05"
            )
        );
        assert!(hard_flags(&lines, SweepFace::Base).is_empty());
    }

    #[test]
    fn r8416000_the_rate_is_read_at_the_same_tier_only() {
        let lines = [line("easy", "base", 441, 13), line("hard", "radiant", 22, 0)];
        assert_eq!(judged(&lines).reason.as_deref(), Some(RADIANT_22));
        assert_eq!(
            hard_flags(&lines, SweepFace::Radiant),
            vec![SweepFlag::NeverPlayed]
        );
    }

    #[test]
    fn r8416000_the_other_faces_filler_games_count_toward_its_rate() {
        // 8 forced turns and 433 as filler: 13 plays on 441.
        let filler = pass2_of(
            "core-030",
            "hard",
            vec![
                json!({ "defId": "core-030", "affordableTurns": 9, "plays": 4, "evalDeltaCount": 4 }),
                json!({ "defId": "meditative-026", "affordableTurns": 433, "plays": 13, "evalDeltaCount": 13 }),
            ],
            json!([]),
        );
        let lines = [line("hard", "base", 8, 0), line("hard", "radiant", 22, 0), filler];
        let verdict = judged(&lines);
        assert_eq!(verdict.reason, None);
        assert!(
            verdict
                .watch
                .as_deref()
                .is_some_and(|watch| watch.contains("odds 0.52"))
        );
    }

    #[test]
    fn r8416000_a_spared_face_stays_out_of_a_ban_another_flag_raised() {
        let lines = [
            pass2_of(
                "meditative-026",
                "hard",
                vec![json!({
                    "affordableTurns": 441, "plays": 13, "evalDeltaCount": 13,
                    "losingPlays": AI_SWEEP.ban_losing_plays,
                })],
                json!([]),
            ),
            line("hard", "radiant", 22, 0),
        ];
        let verdict = judged(&lines);
        assert_eq!(verdict.flags, vec![SweepFlag::SelfKill]);
        let reason = verdict.reason.unwrap_or_default();
        assert!(reason.starts_with("selfKill: hard: "), "{reason}");
        assert!(!reason.contains("Radiant"), "{reason}");
        assert!(hard_flags(&lines, SweepFace::Radiant).is_empty());
    }
}

/// R8631000: the watch reason `sweep_verdict` writes for a face pass 2 cleared is the one AI competence reads
/// as cleared (`pass_2_cleared_everywhere`, through `PASS2_CLEARED`), and one a tier left at risk is not.
#[test]
fn r8631000_the_phrase_the_sweep_writes_is_the_phrase_competence_reads() {
    let at_risk =
        |tier: &str| result(json!({ "defId": "core-078", "tier": tier, "affordableTurns": 12, "plays": 0 }));
    let clean = |tier: &str| {
        pass2_of(
            "core-078",
            tier,
            vec![json!({ "affordableTurns": 40, "plays": 12, "evalDeltaCount": 12, "games": 24 })],
            json!([]),
        )
    };
    let still = |tier: &str| {
        pass2_of(
            "core-078",
            tier,
            vec![json!({ "affordableTurns": 5, "plays": 1, "evalDeltaCount": 1 })],
            json!([]),
        )
    };
    let watch_of = |pass1: &[Value], pass2: &[Value]| {
        verdict(pass1, pass2)["watch"]
            .as_str()
            .unwrap_or_else(|| panic!("a watch row"))
            .to_string()
    };
    let both = [at_risk("easy"), at_risk("hard")];

    let cleared = watch_of(&both, &[clean("easy"), clean("hard")]);
    assert_eq!(cleared.matches(PASS2_CLEARED).count(), 2, "{cleared}");
    assert!(pass_2_cleared_everywhere(&cleared), "{cleared}");

    let mixed = watch_of(&both, &[clean("easy"), still("hard")]);
    assert!(mixed.contains(PASS2_CLEARED), "{mixed}");
    assert!(!pass_2_cleared_everywhere(&mixed), "{mixed}");

    let pass_1_alone = watch_of(&both[..1], &[]);
    assert!(!pass_1_alone.contains(PASS2_CLEARED), "{pass_1_alone}");
    assert!(!pass_2_cleared_everywhere(&pass_1_alone), "{pass_1_alone}");
}

/// R10405000: a card on a hold list (`AI_LAST_RESORT`, `AI_HELD_WHILE_DOOMED`, `AI_HELD_UNSUPPORTED`) is never
/// flagged `neverPlayed`, and every other flag still fires on it.
mod r10405000_a_card_held_on_purpose {
    use super::*;

    const UNHELD: &str = "core-078";
    const TIERS: &[&str] = &["easy", "hard"];
    const FACES: &[SweepFace] = &[SweepFace::Base, SweepFace::Radiant];

    fn held() -> Vec<&'static str> {
        let lists = [AI_LAST_RESORT, AI_HELD_WHILE_DOOMED, AI_HELD_UNSUPPORTED];
        assert!(lists.iter().all(|list| !list.is_empty()));
        lists.concat()
    }

    /// `numbers` for `id` in one pass-1 line and one pass-2 line, at `tier` on `face`.
    fn both_passes(id: &str, tier: &str, face: SweepFace, numbers: Value) -> (SweepResult, SweepPass2) {
        let card = spread(json!({ "defId": id, "face": face.as_str() }), Some(&numbers));
        let first = result(spread(card.clone(), Some(&json!({ "tier": tier }))));
        let second = pass2_of(id, tier, vec![card], json!([]));
        (json_as(first), json_as(second))
    }

    /// Runs `check` on every held card, tier and face.
    fn each_held(check: impl Fn(&str, &str, SweepFace)) {
        for id in held() {
            for tier in TIERS {
                for face in FACES {
                    check(id, tier, *face);
                }
            }
        }
    }

    #[test]
    fn r10405000_a_held_card_is_never_flagged_never_played() {
        for turns in [
            AI_SWEEP.min_affordable_turns,
            AI_SWEEP.ban_affordable_turns,
            AI_SWEEP.ban_affordable_turns * 100,
        ] {
            for plays in [0, 1] {
                let numbers = json!({ "affordableTurns": turns, "plays": plays, "evalDeltaCount": plays });
                each_held(|id, tier, face| {
                    let label = format!("{id} {tier} {face}: {plays} play(s) on {turns} turns");
                    let (first, second) = both_passes(id, tier, face, numbers.clone());
                    assert_eq!(sweep_flags(&first), vec![], "{label}");
                    assert_eq!(half_flags(&first), vec![], "{label}");
                    let (pass1, pass2) = ([first], [second]);
                    let at: Difficulty = json_as(json!(tier));
                    assert_eq!(face_flags(id, &pass1, &pass2, at, face), vec![], "{label}");
                    let judged = sweep_verdict(&pass1, &pass2);
                    assert_eq!(judged.flags, vec![], "{label}");
                    assert_eq!(judged.reason, None, "{label}");
                    assert_eq!(judged.watch, None, "{label}");
                    assert!(!judged.unswept, "{label}");
                });

                // The same numbers on a card the AI does not hold.
                let (first, second) = both_passes(UNHELD, "hard", SweepFace::Base, numbers);
                let never = vec![SweepFlag::NeverPlayed];
                assert_eq!(
                    sweep_flags(&first),
                    if plays == 0 { never.clone() } else { vec![] }
                );
                assert_eq!(half_flags(&first), never);
                let judged = sweep_verdict(&[first], &[second]);
                let bans = plays == 0 && turns >= AI_SWEEP.ban_affordable_turns;
                assert_eq!(judged.flags, if bans { never } else { vec![] });
                assert_eq!(judged.watch.is_some(), !bans);
            }
        }
    }

    /// R8416000's odds never reach a held card's row: its faces give each other no rate to be judged by.
    #[test]
    fn r10405000_a_held_card_gets_no_odds() {
        for id in held() {
            let lines = |id: &str| {
                let face = |face: SweepFace, turns: i32, plays: i32| {
                    let numbers =
                        json!({ "affordableTurns": turns, "plays": plays, "evalDeltaCount": plays });
                    both_passes(id, "hard", face, numbers).1
                };
                [face(SweepFace::Base, 441, 13), face(SweepFace::Radiant, 22, 0)]
            };
            let spared = sweep_verdict(&[], &lines(UNHELD)).watch.unwrap_or_default();
            assert!(spared.contains("odds"), "{spared}");
            assert_eq!(sweep_verdict(&[], &lines(id)).watch, None, "{id}");
        }
    }

    /// `flag` fires on every held card at `pass1` (pass 1's bound) and, through the verdict, at `ban`.
    fn still_fires(flag: SweepFlag, pass1: Value, ban: Value) {
        each_held(|id, tier, face| {
            let label = format!("{id} {tier} {face}");
            let (first, _) = both_passes(id, tier, face, pass1.clone());
            assert_eq!(sweep_flags(&first), vec![flag], "{label}");
            let (_, second) = both_passes(id, tier, face, ban.clone());
            let judged = sweep_verdict(&[], &[second]);
            assert_eq!(judged.flags, vec![flag], "{label}");
            let reason = judged.reason.unwrap_or_default();
            assert!(
                reason.starts_with(&format!("{}: ", flag.as_str())),
                "{label}: {reason}"
            );
            assert!(!reason.contains("neverPlayed"), "{label}: {reason}");
        });
    }

    /// `numbers`, at half of `flag`'s strength, put a held card at risk and on the watch list, unbanned.
    fn still_watched(flag: SweepFlag, numbers: Value) {
        each_held(|id, tier, face| {
            let (first, second) = both_passes(id, tier, face, numbers.clone());
            assert_eq!(half_flags(&first), vec![flag], "{id} {tier} {face}");
            let judged = sweep_verdict(&[first], &[second]);
            assert_eq!(judged.reason, None, "{id} {tier} {face}");
            assert!(judged.watch.is_some(), "{id} {tier} {face}");
        });
    }

    // Each case below leaves the card playable on enough turns, so only the hold keeps `neverPlayed` out.

    #[test]
    fn r10405000_a_held_card_still_errs() {
        let numbers = json!({ "affordableTurns": AI_SWEEP.ban_affordable_turns, "errors": 1 });
        still_fires(SweepFlag::Error, numbers.clone(), numbers);
    }

    #[test]
    fn r10405000_a_held_card_still_times_out() {
        let numbers = json!({ "affordableTurns": AI_SWEEP.ban_affordable_turns, "timeouts": 1 });
        still_fires(SweepFlag::Timeout, numbers.clone(), numbers);
    }

    #[test]
    fn r10405000_a_held_card_still_harms_itself() {
        let harm = |plays: i32, mean: f64| {
            json!({
                "affordableTurns": AI_SWEEP.ban_affordable_turns, "plays": plays, "evalDeltaCount": plays,
                "evalDeltaSum": mean * f64::from(plays),
            })
        };
        let below = AI_SWEEP.self_harm_delta - 1.0;
        still_fires(
            SweepFlag::SelfHarm,
            harm(AI_SWEEP.min_harm_plays, below),
            harm(AI_SWEEP.ban_harm_plays, below),
        );
        still_watched(SweepFlag::SelfHarm, harm(1, AI_SWEEP.self_harm_delta / 2.0 - 1.0));
    }

    #[test]
    fn r10405000_a_held_card_still_kills_itself() {
        let kill = |lost: i32| {
            json!({
                "affordableTurns": AI_SWEEP.ban_affordable_turns, "plays": lost, "losingPlays": lost,
            })
        };
        still_fires(
            SweepFlag::SelfKill,
            kill(AI_SWEEP.min_losing_plays),
            kill(AI_SWEEP.ban_losing_plays),
        );
        still_watched(SweepFlag::SelfKill, kill(AI_SWEEP.min_losing_plays / 2));
    }

    #[test]
    fn r10405000_a_held_card_is_at_risk_only_by_its_other_numbers() {
        for id in held() {
            let turns = AI_SWEEP.ban_affordable_turns;
            let of = |numbers: Value| both_passes(id, "hard", SweepFace::Base, numbers).0;
            let unplayed = of(json!({ "affordableTurns": turns }));
            assert_eq!(at_risk_ids(&[unplayed], &[], &[]), Vec::<String>::new());
            let lost = of(json!({ "affordableTurns": turns, "plays": 1, "losingPlays": 1 }));
            assert_eq!(at_risk_ids(&[lost], &[], &[]), vec![id]);
        }
    }

    #[test]
    fn r10405000_no_table_row_names_a_held_card_never_played() {
        for (id, reason) in SHADOW_BAN.iter().chain(SHADOW_WATCH) {
            if held().contains(id) {
                assert!(
                    !ban_flags(reason).contains(&SweepFlag::NeverPlayed),
                    "{id}: {reason}"
                );
            }
        }
    }
}
