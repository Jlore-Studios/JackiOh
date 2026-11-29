//! SPEC §8.11 Training Grounds #49 Legacy: Reoccurring Dream,
//! the Legacy card of Core #23 Reoccurring Dream (`core-023`), a card of the held Training Grounds set (R1420,
//! R2194000), built by #2195.
//!
//! The code is a copy of the Core card's at the foundation's commit, not a re-export, so a later Core
//! patch does not move it (R2195003); it is named `Legacy: <the Core card's name>`, tagged Legacy
//! (R2511000), and is its own card, which a deck holds beside the Core card (R2511001). The Core
//! file's notes, as they stood:
//!
//! #23 Reoccurring Dream (SPEC §8.2, R60, R68, §5.1).
//!
//! Base: "30% chance a random card in your hand becomes Radiant. End of turn: returns from the GY to
//! your hand". Radiant restates the roll only — "Lucky 1 (two rolls, keep the success) at 30%", the
//! base face's chance since issue #4292 (40% before) — so the return-from-the-graveyard clause is
//! kept (§8 Conventions).
//!
//! The pick is `setRadiantRandom`, which is R60's random pick: it draws from the non-Radiant cards of
//! the zone and does nothing when none are left. The spell itself is in `resolving` while its script
//! runs (§10.5), so it can never pick itself.
//!
//! Both rolls go through the seeded `ctx.rng` (CLAUDE.md rule 4), the base one roll at the declared
//! `chance` (30%) and the radiant `lucky(1, …)` — two rolls at its declared chance (30%; 40% until
//! issue #4292), keeping a success, which is §6.1's Lucky X read on a yes/no roll. The X is the
//! face's printed Lucky as it always was (0, or 1 on the Radiant face; a
//! Buff never reaches it, D14) plus any Lucky given (`given_lucky_on`, R1438), less the card's Unlucky
//! as a Nerf leaves it plus any given (R5236021, R5414000), so a base face given Lucky 1 rolls twice at
//! 0.3, a Radiant face given Lucky 1 three times at 0.3, and a base face a Nerf gave Unlucky 1 twice at
//! 0.3, keeping a miss. No
//! effect verb gates on a probability, so the hook does the roll and returns either
//! the effect or nothing; see the report for the `chanceOf` verb this wants. With an empty hand the
//! effect has nothing to do, so it rolls nothing (R129, R60). A hand that is all Radiant is rolled
//! like any other: whether the hand holds a base-face card is the hand's (§9.1), so neither the roll
//! nor the cue may hang on it — a success over it cues the pick it could not make on a Radiant card
//! (R177's `cueUnpicked`), and the hand's size, which decides the roll, is public (R177).
//!
//! §5.1: "Spells with 'End of turn: add this back to your hand' are flagged
//! `returnToHandAtEndOfTurn` when played and return from the graveyard at the end of that turn, as
//! graveyard triggers (R68)". No effect verb sets that flag yet (reported), so the hook gates on the
//! flag OR this turn's play log, which is the same set of cards for a spell played normally: a copy
//! that reached the graveyard by being discarded or milled is not in the log and stays there.
//!
//! Tunes: chance 30 ↑ (Radiant 30; 40 until issue #4292), a percentage stepping 10 up to 100
//! (R1748003); the Radiant face's Lucky 1 stays fixed (D14). Through v0.4.4b the chances were
//! printed, not declared; `script_v0_4_4b` keeps that (R767000).
//!
//! The snapshot has no shipped history, so it copies neither `script_v0_4_4b` nor the printed odds it
//! read (R2195003): its script reads the declared `chance`, and `script_kept_5414` keeps the roll from
//! before issue #5414, which read no Unlucky (R767000). The Unlucky is a rule of its own (R5414000), not
//! a Core patch it follows.

use jackioh_engine::prelude::*;

pub const ID: &str = "traininggrounds-049";

/// The declared `chance` is a percentage.
const PERCENT: i32 = 100;

/// The odds one roll takes: the declared `chance` as it stands.
fn odds(ctx: &EffectContext<'_>) -> f64 {
    f64::from(param(ctx, "chance")) / f64::from(PERCENT)
}

/// R60: one random non-Radiant card in the caster's hand becomes Radiant.
fn make_one_radiant() -> Vec<Effect> {
    vec![set_radiant_random(json_as(
        json!({ "zones": "hand", "count": 1 }),
    ))]
}

/// R129: the roll is taken only when the pick has a hand to look in. The hand's size is public; which
/// of its cards are Radiant is not (§9.1), so an all-Radiant hand is rolled too and its success is
/// cued on a Radiant card (R177).
fn any_to_make_radiant(ctx: &EffectContext<'_>) -> bool {
    !zone_cards(ctx.state, ctx.controller, OffFieldZone::Hand).is_empty()
}

/// §6.1: the Lucky the Radiant face prints, fixed (D14: tuning never reached this roll).
const RADIANT_LUCKY: i32 = 1;

/// R5236021, R5414000: the card's Unlucky as tuning leaves it (a Nerf's) plus any given, read as
/// `lucky_on` reads it.
fn card_unlucky(state: &GameState, card: &CardInstance) -> i32 {
    numbered_sum(&card_keywords(state, card), KeywordKind::Unlucky).unwrap_or(0)
}

/// §6.1, R1438: the Lucky the Dream rolls with: the face's printed number plus any Lucky given, less the
/// card's Unlucky when `unlucky` is on (R5414000; off in the script kept from before it).
fn lucky(ctx: &EffectContext<'_>, printed: i32, unlucky: bool) -> i32 {
    let Some(me) = ctx.live_self() else {
        return printed;
    };
    let less = if unlucky { card_unlucky(ctx.state, me) } else { 0 };
    printed + given_lucky_on(me) - less
}

/// §5.1 and R68: at the end of the turn it was played on, the spell goes from the graveyard back to
/// its owner's hand, and a full hand burns it (§2.4, R4) — both of which `bounce` does.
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

/// Both faces, the card's Unlucky subtracted when `unlucky` is on (R5414000).
fn dream(unlucky: bool) -> CardScripts {
    let base = Script {
        cry: Some(hook(move |ctx| {
            if !any_to_make_radiant(ctx) {
                return vec![];
            }
            // R987: the controller's Luck rolls extra times beside the card's own Lucky (R1438; with
            // neither, `lucky(0)` draws once, as before).
            let lucky = lucky(ctx, 0, unlucky) + luck_of(&*ctx.state, ctx.controller);
            let odds = odds(ctx);
            let hit = ctx.rng.lucky(lucky, |rng| rng.chance(odds), |a, b| a || b);
            if hit { make_one_radiant() } else { vec![] }
        })),
        end_of_turn: Some(end_of_turn()),
        ..Script::default()
    };

    let radiant = Script {
        // Lucky 1: roll twice and keep the success (§6.1), each roll at its declared chance (30%; 40%
        // until issue #4292).
        cry: Some(hook(move |ctx| {
            if !any_to_make_radiant(ctx) {
                return vec![];
            }
            // R987: the controller's Luck rolls extra times beside the card's own Lucky (R1438).
            let lucky = lucky(ctx, RADIANT_LUCKY, unlucky) + luck_of(&*ctx.state, ctx.controller);
            let odds = odds(ctx);
            let hit = ctx.rng.lucky(lucky, |rng| rng.chance(odds), |a, b| a || b);
            if hit { make_one_radiant() } else { vec![] }
        })),
        end_of_turn: Some(end_of_turn()),
        ..Script::default()
    };

    CardScripts { base, radiant }
}

pub fn script() -> CardScripts {
    dream(true)
}

/// R767000: until issue #5414 the roll read no Unlucky; `KEPT_SCRIPTS` folds those replays under it.
pub fn script_kept_5414() -> CardScripts {
    dream(false)
}


// #23 Reoccurring Dream — SPEC §8.2, BUILD M4-T4 row 23 (R60).
// Tests verify seeded rolls, end-of-turn return, hand full burn, and Radiant Lucky 1 at its declared
// chance (30%; 40% until issue #4292).
#[cfg(test)]
mod tests {
    use super::script;
    use jackioh_engine::testkit::*;

    const P1: PlayerId = PlayerId::P1;

    const DREAM: &str = "traininggrounds-049"; // Legacy: Reoccurring Dream
    const OTHERS: [&str; 4] = ["core-002", "core-003", "core-004", "core-011"];

    /// Ten other cards: playing the Dream leaves the hand exactly at HAND_CAP.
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

    /// Plays the Dream and counts the Radiant cards left in the hand.
    fn radiants_after_playing(seed: &str, is_radiant: bool) -> usize {
        let mut s = dream_in(seed, is_radiant, &OTHERS);
        s.play(DREAM, json!({}));
        s.hand(P1).iter().filter(|card| card.radiant).count()
    }

    mod n23_reoccurring_dream {
        use super::*;

        /// Plays the Dream with(out) a Lucky 1 given to it (R1438) and counts the Radiant cards left in
        /// the hand.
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
                // One more roll per seed keeps the success: every bare hit is a lucky hit, and at
                // least one bare miss becomes a hit.
                assert!(bare.iter().zip(&lucky).all(|(hit, lucky)| lucky >= hit));
                assert!(lucky.iter().sum::<usize>() > bare.iter().sum::<usize>());
            }
        }

        /// Plays the Dream after `buffs` Buffs of its `chance` and counts the Radiant cards left in the
        /// hand.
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
            assert_eq!(crate::upgrade_number(&mut s, DREAM, "chance"), 40);
            let mut s = dream_in("dream-tuned", false, &OTHERS);
            assert_eq!(crate::degrade_number(&mut s, DREAM, "chance"), 20);
            // Seven Buffs take it to its bound of 100: every roll hits.
            assert!(SEEDS.iter().all(|seed| radiants_buffed(seed, 7) == 1));
        }

        /// R987, R767000: a game folded under v0.5.11r or before, where Feng Shui's kept script gave its
        /// controller Luck 1 (R3140000), rolls the Dream once more for it, as a Lucky 1 given to the card
        /// does: the same hand cards turn Radiant on the same draws, on either face.
        #[test]
        fn r987_r767000_its_controllers_luck_rolls_as_a_lucky_given_to_it_does() {
            const FENG_SHUI: &str = "meditative-040"; // Feng Shui: "You have Luck 1" through v0.5.11r
            crate::under_kept(FENG_SHUI, crate::scripts::meditative::c040_feng_shui::script_v0_5_11o(), || {
                let cast = |seed: &str, radiant: bool, luck: bool| -> (Vec<String>, u32) {
                    let mut hand = vec![json!({ "def": DREAM, "radiant": radiant })];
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

        /// R129, R60: with no other card in the hand the pick has nothing to look in, so neither face
        /// rolls: the seeded cursor stands where it stood.
        #[test]
        fn r129_with_no_other_card_in_hand_neither_face_draws_a_random_number() {
            crate::register_all();
            for radiant in [false, true] {
                let mut s = scenario(json!({
                    "seed": "dream-empty-hand",
                    "p1": { "hand": [{ "def": DREAM, "radiant": radiant }], "field": ["core-008"], "library": ["core-008"] },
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

            /// R77, §5.1: fused onto a Unit, the Dream's end-of-turn text runs on the field, and it
            /// returns the card only on the turn it was played: a Unit already on the field stays.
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
            fn r60_the_30_roll_gates_it_and_a_hit_makes_exactly_one_hand_card_radiant() {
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
                // R60: "a random 'becomes Radiant' pick chooses among non-Radiant cards and does nothing if
                // none are left" — so this must hold at every seed, hit or miss.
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
                    // Eleven cards: playing the Dream leaves the hand at HAND_CAP.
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

            /// Issue #4292: the Radiant face declares the base face's `chance`, 30 (40 before), and
            /// keeps its printed Lucky 1.
            #[test]
            fn declares_the_base_30_since_issue_4292() {
                crate::register_all();
                for is_radiant in [false, true] {
                    let s = dream_in("dream-declared", is_radiant, &OTHERS);
                    let chance = param_value(s.state(), Some(s.card(DREAM)), "chance", ParamValueOptions::default());
                    assert_eq!(chance, 30, "radiant {is_radiant}");
                }
                assert_eq!(crate::card_def(DREAM).radiant.keywords, vec![Keyword::Lucky { n: 1 }]);
            }

            #[test]
            fn lucky_1_at_30_hits_wherever_the_base_hits_and_at_more_seeds_besides() {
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
                // Two rolls at 30% beat one: 51% against 30% over enough seeds.
                assert!(radiant_hits.len() > base_hits.len());
                // R60: still one card at a time.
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

        /// R1438: given Lucky 1, the base face rolls twice at 30% and keeps a success, so it hits
        /// wherever the plain base face hits and at more seeds besides, one card at a time. Where the
        /// two come out the same, the lucky cast took exactly one more draw: its second roll.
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

        /// R5414000: the Dream's next two rolls at its declared `chance`, read off the match rng before
        /// the play, as nothing draws before its Cry.
        fn two_rolls(s: &Scenario) -> (bool, bool) {
            let chance = param_value(s.state(), Some(s.card(DREAM)), "chance", ParamValueOptions::default());
            let odds = f64::from(chance) / f64::from(super::super::PERCENT);
            let mut rng = Rng::new(&s.state().seed, s.state().rng_cursor);
            let first = rng.chance(odds);
            (first, rng.chance(odds))
        }

        /// The Radiant cards left in the hand.
        fn radiants_in_hand(s: &Scenario) -> usize {
            s.hand(P1).iter().filter(|card| card.radiant).count()
        }

        /// R5414000: a Nerf's Unlucky 1 on the base face rolls twice at its chance and keeps a miss
        /// (R5236020): a card turns Radiant only when both rolls hit, and some seed's first roll hits
        /// where its second misses.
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

        /// R5414000: the Radiant face's Lucky 1 and a Nerf's Unlucky 1 net 0, so it rolls once: the same
        /// card count and draws as a plain base face, and at some seed fewer than the plain Radiant face.
        #[test]
        fn r5414000_a_radiant_dream_with_unlucky_1_rolls_once() {
            crate::register_all();
            let cast = |seed: &str, radiant: bool, unlucky: bool| -> (usize, u32) {
                let mut s = dream_in(seed, radiant, &OTHERS);
                if unlucky {
                    crate::nerf_unlucky(&mut s, DREAM, 1);
                }
                let before = s.state().rng_cursor;
                s.play(DREAM, json!({}));
                (radiants_in_hand(&s), s.state().rng_cursor - before)
            };
            let mut differs = 0;
            for n in 1..=40 {
                let seed = format!("dream-unlucky-{n}");
                let nerfed = cast(&seed, true, true);
                assert_eq!(nerfed, cast(&seed, false, false), "{seed}");
                differs += i32::from(nerfed.0 != cast(&seed, true, false).0);
            }
            assert!(differs > 0, "Unlucky 1 never took the Radiant face's second roll away");
        }

        /// R5414000, R767000: the script kept from before issue #5414 reads no Unlucky, so the Nerfed base
        /// face rolls once: its first roll decides, and some seed's first roll hits where its second misses.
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

    /// R2195003: the snapshot plays exactly as core-023, on both faces: the seeded roll and the return to hand.
    #[test]
    fn r2195003_plays_exactly_as_core_023() {
        for radiant in [false, true] {
            crate::expect_plays_as(
                "core-023",
                super::ID,
                |id| json!({ "seed": "dream-plays-as", "p1": { "hand": [{ "def": id, "radiant": radiant }, "core-008", "core-025", "core-011"] } }),
                |s, id| {
                    s.play(id, json!({}));
                    s.end_turn();
                },
            );
        }
    }
}
