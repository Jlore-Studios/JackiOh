//! SPEC §8.11 Training Grounds #49 Legacy: Reoccurring Dream (R1420, R2194000, R2195003, R2511000, R2511001, R6554000,
//! R8905000, R8907000).
//! A copy of Core #23's code (SPEC §8.2, §8, R4, R60, R68, R74, R77, R987, §5.1), not a re-export. The roll
//! reads the declared `chance` (R1748003); `script_kept_5414` keeps the roll that read no Unlucky (R767000,
//! R5414000). The snapshot has no shipped history, so it copies neither Core's `script_v0_4_4b` nor its
//! printed odds. Its Radiant face has Lucky 2 (R8846004).
//! The pick is `setRadiantRandom` (R60); the spell is in `resolving` (§10.5), so it never picks itself.
//! Rolls go through the seeded `ctx.rng` (CLAUDE.md rule 4) at the card's net luck (`lucky_on`, R8905000)
//! plus its controller's Luck (R987). The kept scripts roll the fixed print plus given Lucky (R1438,
//! R5414000, R6554000).
//! No effect verb gates on a probability, so the hook rolls and returns the effect or nothing. An empty hand
//! rolls nothing (R129, R60); an all-Radiant hand is rolled like any other, since which cards are Radiant is
//! hidden (§9.1): a success cues the pick it could not make (R177's `cueUnpicked`), the hand size is public.
//! §5.1: no verb sets `returnToHandAtEndOfTurn` yet, so the hook gates on the flag OR this turn's play log;
//! a discarded or milled copy is not in the log and stays in the graveyard (R68).

use jackioh_engine::prelude::*;

pub const ID: &str = "traininggrounds-049";

const PERCENT: i32 = 100;

fn odds(ctx: &EffectContext<'_>) -> f64 {
    f64::from(param(ctx, "chance")) / f64::from(PERCENT)
}

fn make_one_radiant() -> Vec<Effect> {
    vec![set_radiant_random(json_as(
        json!({ "zones": "hand", "count": 1 }),
    ))]
}

/// R129: roll only when the hand has a card to pick; its size is public, which are Radiant is not (§9.1, R177).
fn any_to_make_radiant(ctx: &EffectContext<'_>) -> bool {
    !zone_cards(ctx.state, ctx.controller, OffFieldZone::Hand).is_empty()
}

/// §6.1: the printed Lucky, fixed (D14), which the kept `legacy_reoccurring_dream_before_8905` rolls.
pub(crate) const RADIANT_LUCKY: i32 = 2;
const RADIANT_LUCKY_BEFORE_8846: i32 = 1;

/// R5236021, R5414000: the Unlucky as tuning leaves it plus any given.
fn card_unlucky(state: &GameState, card: &CardInstance) -> i32 {
    numbered_sum(&card_keywords(state, card), KeywordKind::Unlucky).unwrap_or(0)
}

/// R8905000: the card's net luck. With `net` off, the kept scripts' roll: printed Lucky plus any given
/// (R1438), less Unlucky when `unlucky` (R5414000).
fn lucky(ctx: &EffectContext<'_>, printed: i32, unlucky: bool, net: bool) -> i32 {
    let Some(me) = ctx.live_self() else {
        return printed;
    };
    if net {
        return lucky_on(ctx.state, me);
    }
    // R6554000: what cancelled off its face's Lucky comes off the fixed print too, so it rolls at the net
    // it had before the Unlucky cancelled.
    let less = if unlucky {
        card_unlucky(ctx.state, me) + face_lucky_cancelled(me)
    } else {
        0
    };
    printed + given_lucky_on(me) - less
}

/// §5.1, R68: back to the owner's hand at the end of the play turn; a full hand burns it (§2.4, R4), as `bounce` does.
fn returns_to_hand(ctx: &EffectContext<'_>) -> bool {
    let Some(self_) = ctx.live_self() else {
        return false;
    };
    if self_.return_to_hand_at_end_of_turn == Some(true) {
        return true;
    }
    was_played_this_turn(ctx.state, self_.controller, self_)
}

fn end_of_turn() -> Hook {
    hook(|ctx| {
        if returns_to_hand(ctx) {
            vec![bounce(json_as(json!({ "target": { "of": "self" } })))]
        } else {
            vec![]
        }
    })
}

/// Both faces. `unlucky` and `net` are off in the kept scripts that predate them; `radiant_lucky` is the
/// printed Lucky those roll, unread with `net` on.
pub(crate) fn dream(unlucky: bool, radiant_lucky: i32, net: bool) -> CardScripts {
    let base = Script {
        cry: Some(hook(move |ctx| {
            if !any_to_make_radiant(ctx) {
                return vec![];
            }
            // R987: the controller's Luck adds rolls (R1438).
            let lucky = lucky(ctx, 0, unlucky, net) + luck_of(&*ctx.state, ctx.controller);
            let odds = odds(ctx);
            let hit = ctx.rng.lucky(lucky, |rng| rng.chance(odds), |a, b| a || b);
            let mut effects = vec![report_chance(ChanceRoll::of(hit, odds, lucky, "Made Radiant", "Unchanged"))];
            effects.extend(if hit { make_one_radiant() } else { vec![note_failed_roll()] });
            effects
        })),
        end_of_turn: Some(end_of_turn()),
        ..Script::default()
    };

    let radiant = Script {
        // Lucky 2 (§6.1): three rolls, keep a success.
        cry: Some(hook(move |ctx| {
            if !any_to_make_radiant(ctx) {
                return vec![];
            }
            let lucky = lucky(ctx, radiant_lucky, unlucky, net) + luck_of(&*ctx.state, ctx.controller);
            let odds = odds(ctx);
            let hit = ctx.rng.lucky(lucky, |rng| rng.chance(odds), |a, b| a || b);
            let mut effects = vec![report_chance(ChanceRoll::of(hit, odds, lucky, "Made Radiant", "Unchanged"))];
            effects.extend(if hit { make_one_radiant() } else { vec![note_failed_roll()] });
            effects
        })),
        end_of_turn: Some(end_of_turn()),
        ..Script::default()
    };

    CardScripts { base, radiant }
}

pub fn script() -> CardScripts {
    dream(true, RADIANT_LUCKY, true)
}

/// R767000: before #8846.
pub fn script_before_8846() -> CardScripts {
    dream(true, RADIANT_LUCKY_BEFORE_8846, false)
}

/// R767000: the roll before R5414000 read no Unlucky; `KEPT_SCRIPTS` folds those replays under it.
pub fn script_kept_5414() -> CardScripts {
    dream(false, RADIANT_LUCKY_BEFORE_8846, false)
}


#[cfg(test)]
mod tests {
    use super::{script, script_before_8846};
    use crate::testing::*;

    const DREAM: &str = "traininggrounds-049";
    const OTHERS: [&str; 4] = ["core-002", "core-003", "core-004", "core-011"];

    const FULL_HAND: [&str; 10] = [
        "core-002", "core-003", "core-004", "core-005", "core-008", "core-010", "core-011", "core-012",
        "core-013", "core-016",
    ];

    const SEEDS: [&str; 12] = [
        "dream-01", "dream-02", "dream-03", "dream-04", "dream-05", "dream-06", "dream-07", "dream-08",
        "dream-09", "dream-10", "dream-11", "dream-12",
    ];

    fn dream_in(seed: &str, is_radiant: bool, others: &[&str]) -> Scenario {
        let mut hand = vec![json!({ "def": DREAM, "radiant": is_radiant })];
        hand.extend(others.iter().map(|def| json!(def)));
        scenario(json!({
            "seed": seed,
            "p1": { "hand": hand },
            "p2": { "hand": ["core-005"] },
        }))
    }

    fn radiants_after_playing(seed: &str, is_radiant: bool) -> usize {
        let mut s = dream_in(seed, is_radiant, &OTHERS);
        s.play(DREAM, json!({}));
        s.hand(P1).iter().filter(|card| card.radiant).count()
    }

    mod n23_reoccurring_dream {
        use super::*;

        /// Plays with(out) a given Lucky 1 (R1438).
        fn radiants_with(seed: &str, is_radiant: bool, lucky: bool) -> usize {
            let mut hand = vec![json!({ "def": DREAM, "radiant": is_radiant })];
            hand.extend(OTHERS.iter().map(|def| json!(def)));
            let mut s = scenario(json!({
                "seed": seed,
                "p1": { "hand": hand },
                "p2": { "hand": ["core-005"] },
            }));
            if lucky {
                crate::give_lucky(&mut s, DREAM, 1);
            }
            s.play(DREAM, json!({}));
            s.hand(P1).iter().filter(|card| card.radiant).count()
        }

        #[test]
        fn r987_a_given_lucky_adds_a_roll() {
            crate::register_all();
            for radiant in [false, true] {
                let bare: Vec<usize> = SEEDS
                    .iter()
                    .map(|seed| radiants_with(seed, radiant, false))
                    .collect();
                let lucky: Vec<usize> = SEEDS
                    .iter()
                    .map(|seed| radiants_with(seed, radiant, true))
                    .collect();
                // One more roll keeps the success: no hit becomes a miss.
                assert!(bare.iter().zip(&lucky).all(|(hit, lucky)| lucky >= hit));
                assert!(lucky.iter().sum::<usize>() > bare.iter().sum::<usize>());
            }
        }

        fn radiants_buffed(seed: &str, buffs: usize) -> usize {
            let mut s = dream_in(seed, false, &OTHERS);
            for _ in 0..buffs {
                crate::upgrade_number(&mut s, DREAM, "chance");
            }
            s.play(DREAM, json!({}));
            s.hand(P1).iter().filter(|card| card.radiant).count()
        }

        #[test]
        fn r1748003_chance_moves_with_a_buff_or_a_nerf() {
            crate::register_all();
            let mut s = dream_in("dream-tuned", false, &OTHERS);
            assert_eq!(crate::upgrade_number(&mut s, DREAM, "chance"), 50);
            let mut s = dream_in("dream-tuned", false, &OTHERS);
            assert_eq!(crate::degrade_number(&mut s, DREAM, "chance"), 30);
            // Six Buffs reach the bound of 100.
            assert!(SEEDS.iter().all(|seed| radiants_buffed(seed, 6) == 1));
        }

        /// R987, R767000: under v0.5.11r or before, Feng Shui's kept script gives Luck 1 (R3140000): one more roll, as a given Lucky 1.
        #[test]
        fn r987_r767000_its_controllers_luck_rolls_as_a_lucky_given_to_it_does() {
            const FENG_SHUI: &str = "meditative-040"; // Feng Shui: "You have Luck 1" through v0.5.11r
            crate::under_kept(FENG_SHUI, crate::scripts::meditative::c040_feng_shui::script_v0_5_11o(), || {
                let cast = |seed: &str, radiant: bool, luck: bool| -> (Vec<String>, u32) {
                    let mut hand = vec![json!(card_spec(DREAM, radiant))];
                    hand.extend(OTHERS.iter().map(|def| json!(def)));
                    let backrow = if luck { json!([FENG_SHUI]) } else { json!([]) };
                    let mut s = crate::scenario(json!({
                        "seed": seed,
                        "p1": { "hand": hand, "backrow": backrow },
                        "p2": { "hand": ["core-005"] },
                    }));
                    if !luck {
                        crate::give_lucky(&mut s, DREAM, 1);
                    }
                    assert_eq!(luck_of(s.state(), P1), i32::from(luck));
                    s.play(DREAM, json!({}));
                    let flagged = s.hand(P1).into_iter().filter(|card| card.radiant).map(|card| card.id);
                    (flagged.collect(), s.state().rng_cursor)
                };
                for radiant in [false, true] {
                    for seed in &SEEDS {
                        let (luck, lucky) = (cast(seed, radiant, true), cast(seed, radiant, false));
                        assert_eq!(luck, lucky, "{seed}, radiant {radiant}");
                    }
                }
            });
        }

        /// R129, R60: no other card in hand, no roll: the cursor stands.
        #[test]
        fn r129_with_no_other_card_in_hand_neither_face_draws_a_random_number() {
            crate::register_all();
            for radiant in [false, true] {
                let mut s = scenario(json!({
                    "seed": "dream-empty-hand",
                    "p1": { "hand": [card_spec(DREAM, radiant)], "field": ["core-008"], "library": ["core-008"] },
                    "p2": { "hand": ["core-008"], "library": ["core-008"] },
                }));
                let before = s.state().rng_cursor;
                s.play(DREAM, json!({}));

                assert!(s.hand(P1).is_empty(), "radiant {radiant}");
                assert_eq!(s.state().rng_cursor, before, "radiant {radiant}");
            }
        }

        mod base {
            use super::*;

            /// R77, §5.1: fused onto a Unit, it returns the card only on the turn it was played.
            #[test]
            fn r77_fused_onto_a_unit_already_on_the_field_it_returns_nothing_at_the_end_of_the_turn() {
                const BODY: &str = "stand-in (1) 2/2";
                let mut s = crate::scenario(json!({
                    "seed": "dream-fused",
                    "p1": { "hand": [DREAM, "core-005"], "field": [BODY], "library": ["core-005"] },
                    "p2": { "hand": ["core-005"], "library": ["core-005"] },
                }));
                let body = s.card(BODY).clone();
                let dream = s.card(DREAM).clone();
                let mut rng = Rng::new(&s.state().seed.clone(), s.state().rng_cursor);
                let mut events: Vec<GameEvent> = Vec::new();
                let fused = {
                    let mut sink = EngineSink::new(s.state_mut(), &mut events, &mut rng);
                    let args = json!({ "ingredients": [dream], "target": body });
                    subsystems::fuse::fuse(&mut sink, json_as(args))
                };
                assert_eq!(fused.map(|card| card.id), Some(body.id.clone()));

                s.end_turn();

                s.expect_in_zone(&body, "field");
            }

            #[test]
            fn r60_the_40_roll_gates_it_and_a_hit_makes_exactly_one_hand_card_radiant() {
                crate::register_all();
                let results: Vec<usize> = SEEDS
                    .iter()
                    .map(|seed| radiants_after_playing(seed, false))
                    .collect();

                // R60: one random card, never two, and nothing at all on a miss.
                assert!(results.iter().all(|count| *count == 0 || *count == 1));
                assert!(results.contains(&1));
                assert!(results.contains(&0));
            }

            #[test]
            fn the_roll_is_seeded_one_seed_always_replays_to_the_same_outcome() {
                crate::register_all();
                for seed in &SEEDS[..4] {
                    assert_eq!(
                        radiants_after_playing(seed, false),
                        radiants_after_playing(seed, false)
                    );
                }
            }

            #[test]
            fn r60_a_hand_whose_other_cards_are_all_radiant_is_left_alone() {
                crate::register_all();
                // R60: picks among non-Radiant cards, nothing if none are left, at every seed.
                for seed in &SEEDS[..4] {
                    let mut hand = vec![json!({ "def": DREAM })];
                    hand.extend(OTHERS.iter().map(|def| json!({ "def": def, "radiant": true })));
                    let mut s = scenario(json!({
                        "seed": seed,
                        "p1": { "hand": hand },
                        "p2": { "hand": ["core-005"] },
                    }));
                    s.play(DREAM, json!({}));

                    assert_eq!(s.hand(P1).len(), OTHERS.len());
                    assert!(s.hand(P1).iter().all(|card| card.radiant));
                }
            }

            #[test]
            fn s5_1_r68_at_the_end_of_the_turn_it_returns_from_the_graveyard_to_your_hand() {
                crate::register_all();
                let mut s = dream_in("dream-return", false, &OTHERS);
                s.play(DREAM, json!({}));
                let dream = s.card(DREAM).clone();
                s.expect_in_zone(&dream, "graveyard");

                s.end_turn();

                s.expect_in_zone(&dream, "hand");
                assert!(!s.pile(P1, "graveyard").iter().any(|card| card.def_id == DREAM));
            }

            #[test]
            fn r4_a_full_hand_burns_the_returning_card_instead() {
                crate::register_all();
                let mut hand = vec![DREAM];
                hand.extend(FULL_HAND);
                let mut s = scenario(json!({
                    "seed": "dream-burn",
                    "p1": { "hand": hand },
                    "p2": { "hand": ["core-005"] },
                }));
                s.play(DREAM, json!({}));
                let dream = s.card(DREAM).clone();
                assert_eq!(s.hand(P1).len(), FULL_HAND.len());

                s.end_turn();

                s.expect_in_zone(&dream, "graveyard");
                s.expect_events(json!(["burned"]));
            }
        }

        mod radiant {
            use super::*;

            #[test]
            fn r8846004_declares_the_base_40_and_lucky_2() {
                crate::register_all();
                for is_radiant in [false, true] {
                    let s = dream_in("dream-declared", is_radiant, &OTHERS);
                    let chance = param_value(s.state(), Some(s.card(DREAM)), "chance", ParamValueOptions::default());
                    assert_eq!(chance, 40, "radiant {is_radiant}");
                }
                assert_eq!(crate::card_def(DREAM).radiant.keywords, vec![Keyword::Lucky { n: 2 }]);
            }

            #[test]
            fn r8846004_lucky_2_at_40_hits_wherever_the_base_hits_and_at_more_seeds_besides() {
                crate::register_all();
                let base_hits: Vec<&str> = SEEDS
                    .iter()
                    .copied()
                    .filter(|seed| radiants_after_playing(seed, false) == 1)
                    .collect();
                let radiant_hits: Vec<&str> = SEEDS
                    .iter()
                    .copied()
                    .filter(|seed| radiants_after_playing(seed, true) == 1)
                    .collect();

                assert!(!base_hits.is_empty());
                for seed in &base_hits {
                    assert!(radiant_hits.contains(seed));
                }
                // Three rolls: 78% against 40%.
                assert!(radiant_hits.len() > base_hits.len());
                assert!(SEEDS.iter().all(|seed| radiants_after_playing(seed, true) <= 1));
            }

            #[test]
            fn the_return_from_the_graveyard_is_kept_radiant_flag_and_all_s8_conventions_r74() {
                crate::register_all();
                let mut s = dream_in("dream-radiant-return", true, &OTHERS);
                s.play(DREAM, json!({}));
                let dream = s.card(DREAM).clone();

                s.end_turn();

                s.expect_in_zone(&dream, "hand");
                assert_eq!(
                    s.hand(P1)
                        .iter()
                        .find(|card| card.id == dream.id)
                        .map(|card| card.radiant),
                    Some(true)
                );
            }
        }

        /// R1438: given Lucky 1, the base face hits wherever the plain one does and at more seeds; where equal, the lucky cast took one more draw.
        #[test]
        fn r1438_given_lucky_1_the_base_face_rolls_twice_and_keeps_the_better() {
            crate::register_all();
            let cast = |seed: &str, lucky: bool| -> (usize, u32) {
                let mut s = dream_in(seed, false, &OTHERS);
                if lucky {
                    crate::give_lucky(&mut s, DREAM, 1);
                }
                let before = s.state().rng_cursor;
                s.play(DREAM, json!({}));
                (
                    s.hand(P1).iter().filter(|card| card.radiant).count(),
                    s.state().rng_cursor - before,
                )
            };
            let base_hits: Vec<&str> = SEEDS
                .iter()
                .copied()
                .filter(|seed| cast(seed, false).0 == 1)
                .collect();
            let lucky_hits: Vec<&str> = SEEDS
                .iter()
                .copied()
                .filter(|seed| cast(seed, true).0 == 1)
                .collect();

            for seed in &base_hits {
                assert!(lucky_hits.contains(seed));
            }
            assert!(lucky_hits.len() > base_hits.len());
            let mut alike = 0;
            for seed in &SEEDS {
                let ((plain, plain_draws), (lucky, lucky_draws)) = (cast(seed, false), cast(seed, true));
                assert!(lucky <= 1);
                if plain == lucky {
                    alike += 1;
                    assert_eq!(lucky_draws, plain_draws + 1);
                }
            }
            assert!(alike > 0);
        }

        /// R5414000: the next two rolls at the declared `chance`, read off the match rng before the play.
        fn two_rolls(s: &Scenario) -> (bool, bool) {
            let chance = param_value(s.state(), Some(s.card(DREAM)), "chance", ParamValueOptions::default());
            let odds = f64::from(chance) / f64::from(super::super::PERCENT);
            let mut rng = Rng::new(&s.state().seed, s.state().rng_cursor);
            let first = rng.chance(odds);
            (first, rng.chance(odds))
        }

        fn radiants_in_hand(s: &Scenario) -> usize {
            s.hand(P1).iter().filter(|card| card.radiant).count()
        }

        /// R5414000, R5236020: a Nerf's Unlucky 1 rolls twice, keeping a miss: Radiant only when both hit.
        #[test]
        fn r5414000_unlucky_1_on_the_base_face_rolls_twice_and_both_must_hit() {
            crate::register_all();
            let mut kept_miss = 0;
            for n in 1..=40 {
                let seed = format!("dream-unlucky-{n}");
                let mut s = dream_in(&seed, false, &OTHERS);
                crate::nerf_unlucky(&mut s, DREAM, 1);
                let (first, second) = two_rolls(&s);
                s.play(DREAM, json!({}));
                assert_eq!(radiants_in_hand(&s), usize::from(first && second), "{seed}");
                kept_miss += i32::from(first && !second);
            }
            assert!(kept_miss > 0, "no seed whose first roll hit and second missed");
        }

        /// (cards turned Radiant, draws taken).
        fn cast(seed: &str, radiant: bool, prepare: impl Fn(&mut Scenario)) -> (usize, u32) {
            let mut s = dream_in(seed, radiant, &OTHERS);
            prepare(&mut s);
            let before = s.state().rng_cursor;
            s.play(DREAM, json!({}));
            (radiants_in_hand(&s), s.state().rng_cursor - before)
        }

        /// R5414000: Lucky 2 and Unlucky 1 net Lucky 1.
        #[test]
        fn r5414000_r8846004_a_radiant_dream_with_unlucky_1_rolls_twice() {
            crate::register_all();
            let mut differs = 0;
            for n in 1..=40 {
                let seed = format!("dream-unlucky-{n}");
                let nerfed = cast(&seed, true, |s| crate::nerf_unlucky(s, DREAM, 1));
                assert_eq!(nerfed, cast(&seed, false, |s| crate::give_lucky(s, DREAM, 1)), "{seed}");
                differs += i32::from(nerfed.0 != cast(&seed, true, |_| {}).0);
            }
            assert!(differs > 0, "Unlucky 1 never took the Radiant face's third roll away");
        }

        /// R6554000: Unlucky 1 cancels one of its Lucky 2 in the hand; the cast still rolls twice.
        #[test]
        fn r6554000_r8846004_a_nerfed_radiant_dream_rolls_twice() {
            crate::register_all();
            for n in 1..=40 {
                let seed = format!("dream-unlucky-{n}");
                let nerfed = cast(&seed, true, |s| {
                    crate::nerf_unlucky(s, DREAM, 1);
                    let id = s.card(DREAM).id.clone();
                    jackioh_engine::luck::settle(s.state_mut(), &id);
                    let keywords = card_keywords(s.state(), s.card(DREAM));
                    let shown = |kind| numbered_sum(&keywords, kind).unwrap_or(0);
                    assert_eq!(shown(KeywordKind::Lucky), 1, "{seed}: {keywords:?}");
                    assert_eq!(shown(KeywordKind::Unlucky), 0, "{seed}: {keywords:?}");
                    assert_eq!(face_lucky_cancelled(s.card(DREAM)), 1, "{seed}");
                });
                assert_eq!(nerfed, cast(&seed, false, |s| crate::give_lucky(s, DREAM, 1)), "{seed}");
            }
        }

        #[test]
        fn r8846004_r767000_the_kept_script_rolls_the_radiant_face_twice() {
            let casts = || -> Vec<(usize, u32)> {
                let seeds = (1..=40).map(|n| format!("dream-kept-{n}"));
                seeds.map(|seed| cast(&seed, true, |_| {})).collect()
            };
            let lucky_1: Vec<(usize, u32)> = {
                crate::register_all();
                let seeds = (1..=40).map(|n| format!("dream-kept-{n}"));
                seeds.map(|seed| cast(&seed, false, |s| crate::give_lucky(s, DREAM, 1))).collect()
            };
            assert!(casts().iter().zip(&lucky_1).any(|(now, was)| now.0 > was.0), "a third roll hits");
            crate::under_kept(DREAM, script_before_8846(), || assert_eq!(casts(), lucky_1));
        }

        /// R5414000, R767000: the kept script reads no Unlucky: the Nerfed base face rolls once.
        #[test]
        fn r5414000_r767000_the_kept_script_reads_no_unlucky() {
            crate::under_kept(DREAM, super::super::script_kept_5414(), || {
                let mut first_alone = 0;
                for n in 1..=40 {
                    let seed = format!("dream-unlucky-{n}");
                    let mut s = dream_in(&seed, false, &OTHERS);
                    crate::nerf_unlucky(&mut s, DREAM, 1);
                    let (first, second) = two_rolls(&s);
                    s.play(DREAM, json!({}));
                    assert_eq!(radiants_in_hand(&s), usize::from(first), "{seed}");
                    first_alone += i32::from(first && !second);
                }
                assert!(first_alone > 0, "no seed whose first roll hit and second missed");
            });
        }

        const INITIATE: &str = "vainglorious-105";

        /// Casts from a cursor where all `rolls` miss, or the last alone hits: the draws and Radiant cards.
        fn dream_rolls(radiant: bool, lucky: bool, rolls: u32, last_hits: bool) -> (u32, usize) {
            let seed = "dream-net-luck";
            let mut hand = vec![card_spec(DREAM, radiant), json!(INITIATE)];
            hand.extend(OTHERS.iter().map(|def| json!(def)));
            let mut s = scenario(json!({
                "seed": seed,
                "p1": { "hand": hand, "mana": 20 },
                "p2": { "hand": ["core-005"] },
            }));
            if lucky {
                s.play(INITIATE, json!({}));
            }
            let chance = param_value(s.state(), Some(s.card(DREAM)), "chance", ParamValueOptions::default());
            let odds = f64::from(chance) / 100.0;
            let cursor = cursor_where(seed, |cursor| {
                let mut rng = Rng::new(seed, cursor);
                (0..rolls).all(|roll| rng.chance(odds) == (last_hits && roll + 1 == rolls))
            });
            s.state_mut().rng_cursor = cursor;
            s.play(DREAM, json!({}));
            let radiants = s.hand(P1).iter().filter(|card| card.radiant).count();
            (s.state().rng_cursor - cursor, radiants)
        }

        #[test]
        fn r8905000_player_wide_lucky_2_rolls_twice_more() {
            crate::register_all();
            for (radiant, rolls) in [(false, 3), (true, 5)] {
                assert_eq!(dream_rolls(radiant, true, rolls, false), (rolls, 0), "{radiant}");
                assert_eq!(dream_rolls(radiant, true, rolls, true).1, 1, "{radiant}");
            }
        }

        #[test]
        fn r8905000_with_no_luck_the_base_face_draws_once_and_the_radiant_three_times() {
            crate::register_all();
            assert_eq!(dream_rolls(false, false, 1, false), (1, 0));
            assert_eq!(dream_rolls(true, false, 3, false), (3, 0));
        }

        #[test]
        fn r8905000_r767000_the_kept_script_ignores_player_wide_lucky() {
            crate::under_kept(DREAM, crate::history::legacy_reoccurring_dream_before_8905(), || {
                assert_eq!(dream_rolls(false, true, 1, false), (1, 0));
                assert_eq!(dream_rolls(true, true, 3, false), (3, 0));
            });
        }

        #[test]
        fn neither_face_declares_a_play_time_choice_r60_s_pick_is_random_not_chosen() {
            let scripts = script();
            assert!(scripts.base.targets.is_empty());
            assert!(scripts.base.modes.is_empty());
            assert!(scripts.radiant.targets.is_empty());
            assert!(scripts.radiant.modes.is_empty());
            assert!(scripts.base.end_of_turn.is_some());
            assert!(scripts.radiant.end_of_turn.is_some());
        }
    }

    /// R2195003: a roll between Core #23's 18% and its own 40% hits for it alone.
    #[test]
    fn r2195003_the_legacy_card_is_its_own_copy_and_no_longer_plays_as_core_023() {
        crate::register_all();
        let hits = |id: &str, seed: &str| {
            let mut s = scenario(json!({ "seed": seed, "p1": { "hand": [id, "core-008", "core-025"] } }));
            s.play(id, json!({}));
            s.hand(P1).iter().any(|card| card.radiant)
        };
        let games = SEEDS.map(|seed| (hits(DREAM, seed), hits("core-023", seed)));
        assert!(games.iter().all(|(legacy, core)| *legacy || !*core));
        assert!(games.contains(&(true, false)));
    }
}
