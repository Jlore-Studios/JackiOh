//! S #145 Fortify Flesh (SPEC §8.10 row S 145; §4.4, §6.1, R124, R1438, R1867008, R5183004, R5236020, R5744000).
//! One roll from the match rng, uniform from the declared least to most, ends included (a Buff lifting the
//! low end past the high rolls between the two), then `gain_hero_armor`: §4.4 step 2's reduction of every
//! hit, worn 1 per hit (R5183000), stacking with Armor already there (C+ #46, R124). Lucky is the card's net
//! luck (`lucky_on`: Lucky less a Nerf's Unlucky) plus its controller's Luck (C+ #25's shape): Radiant prints
//! Lucky 1, so it rolls twice and keeps the higher (§6.1 Lucky X, R1438, R987); below 0 it rolls |net| more
//! and keeps the lower (R5236020, R5744000). `script_kept_5744` keeps the roll that took one plain draw
//! there (R767000).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-145";

fn fortify_flesh(reads_net: bool) -> CardScripts {
    let base = Script {
        cry: Some(hook(move |ctx| {
            let least = param(&*ctx, "least");
            let most = param(&*ctx, "most");
            let (lo, hi) = if least <= most { (least, most) } else { (most, least) };
            let span = hi - lo + 1;
            let roll = |rng: &mut Rng| lo + rng.int(span);
            let total = ctx.live_self().map_or(0, |me| lucky_on(&*ctx.state, me))
                + luck_of(&*ctx.state, ctx.controller);
            let amount = if total > 0 || (reads_net && total < 0) {
                ctx.rng.lucky(total, roll, Ord::max)
            } else {
                roll(&mut *ctx.rng)
            };
            vec![gain_hero_armor(json_as(json!({ "amount": amount })))]
        })),
        ..Script::default()
    };
    // Same script: the Radiant face's range and printed Lucky 1 are catalog data.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

pub fn script() -> CardScripts {
    fortify_flesh(true)
}

/// R767000: kept for replays before issue #5744, whose roll took one plain draw at a net of 0 or below.
pub fn script_kept_5744() -> CardScripts {
    fortify_flesh(false)
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::*;

    use crate::scenario;

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;

    const FORTIFY: &str = "stinkyscape-145";
    const VANILLA: &str = "stand-in (1) 4/4 R12/12";
    const FILLER: &str = "core-005";

    fn armor_of(s: &Scenario, player: PlayerId) -> i32 {
        s.state().players[player].hero.armor
    }

    fn gained(seed: &str, hand: Value) -> (i32, u32) {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": hand },
            "p2": { "hand": [FILLER] },
        }));
        let before = s.state().rng_cursor;
        s.play(FORTIFY, json!({}));
        (armor_of(&s, P1), s.state().rng_cursor - before)
    }

    /// R5744000: a cast with `unlucky` Unlucky from a Nerf (none at 0), on the base or the Radiant face: the
    /// Armor gained, the draws it took, and the first three plain rolls of 5 to 8 from the cursor it began at.
    fn cast_with_unlucky(seed: &str, radiant: bool, unlucky: i32) -> (i32, u32, Vec<i32>) {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [{ "def": FORTIFY, "radiant": radiant }, FILLER] },
            "p2": { "hand": [FILLER] },
        }));
        if unlucky > 0 {
            crate::nerf_unlucky(&mut s, FORTIFY, unlucky);
        }
        let mut rng = Rng::new(&s.state().seed, s.state().rng_cursor);
        let rolls: Vec<i32> = (0..3).map(|_| 5 + rng.int(4)).collect();
        let before = s.state().rng_cursor;
        s.play(FORTIFY, json!({}));
        (armor_of(&s, P1), s.state().rng_cursor - before, rolls)
    }

    /// The lowest of the first `n` of `rolls`.
    fn lowest(rolls: &[i32], n: usize) -> i32 {
        rolls.iter().take(n).copied().min().unwrap_or_default()
    }

    mod base {
        use super::*;

        #[test]
        fn r1867008_r5183004_armor_rises_by_5_to_8_each_seen_over_the_seeds() {
            let mut seen: IndexSet<i32> = IndexSet::new();
            for seed in 0..120 {
                let (gained, draws) = gained(&format!("fortify-{seed}"), json!([FORTIFY, FILLER]));
                assert!((5..=8).contains(&gained), "{gained} in 5 to 8");
                assert_eq!(draws, 1, "one roll");
                seen.insert(gained);
            }
            let expected: IndexSet<i32> = [5, 6, 7, 8].into_iter().collect();
            assert_eq!(seen, expected);
        }

        #[test]
        fn r5183000_armor_persists_on_later_turns_stacks_with_armor_already_there_and_a_hit_wears_it() {
            let mut s = scenario(json!({
                "seed": "fortify-persist",
                "p1": { "hand": [FORTIFY, FILLER], "armor": 2 },
                "p2": {
                    "hand": [FILLER],
                    "field": [{ "def": VANILLA, "statsOverride": { "attack": 6, "health": 6 } }],
                },
            }));
            let hammer = s.unit_at(P2, 1);

            s.play(FORTIFY, json!({}));
            let armor = armor_of(&s, P1);
            assert!((7..=10).contains(&armor), "2 stacked with a roll of 5 to 8: {armor}");

            let before = s.state().players.p1.hero.health;
            s.attack(&hammer.id, "hero");
            let dealt = before - s.state().players.p1.hero.health;
            assert_eq!(dealt, (6 - armor).max(0), "a 6-hit through {armor} Armor");
            assert_eq!(armor_of(&s, P1), armor - 1, "the hit wore 1 off it");
        }

        /// R3857000: the gain is reported on the caster's hero, its roll and the Armor after it, to both seats.
        #[test]
        fn r3857000_the_gain_is_reported_on_the_casters_hero() {
            let mut s = scenario(json!({
                "seed": "fortify-reported",
                "p1": { "hand": [FORTIFY, FILLER], "armor": 2 },
                "p2": { "hand": [FILLER] },
            }));
            s.play(FORTIFY, json!({}));
            let armor = armor_of(&s, P1);
            let gained = GameEvent::ArmorGained {
                player: P1,
                amount: armor - 2,
                armor,
            };
            assert!((5..=8).contains(&(armor - 2)), "a roll of 5 to 8: {armor}");
            assert_eq!(s.events_of(GameEventType::ArmorGained), vec![gained.clone()]);
            for viewer in [P1, P2] {
                assert!(s.view(viewer).events.contains(&gained), "{viewer:?} sees the gain");
            }
        }

        #[test]
        fn r1867008_a_lift_of_the_low_end_past_the_high_one_rolls_between_the_two() {
            for seed in 0..40 {
                let mut s = scenario(json!({
                    "seed": format!("fortify-inverted-{seed}"),
                    "p1": { "hand": [FORTIFY, FILLER] },
                    "p2": { "hand": [FILLER] },
                }));
                step_param(s.card_mut(FORTIFY), "least", 4);
                s.play(FORTIFY, json!({}));
                let armor = armor_of(&s, P1);
                assert!((8..=9).contains(&armor), "between 8 and 9: {armor}");
            }
        }

        #[test]
        fn r386_an_upgrade_of_most_to_9_rolls_up_to_9() {
            let mut seen: IndexSet<i32> = IndexSet::new();
            for seed in 0..60 {
                let mut s = scenario(json!({
                    "seed": format!("fortify-most-{seed}"),
                    "p1": { "hand": [FORTIFY, FILLER] },
                    "p2": { "hand": [FILLER] },
                }));
                step_param(s.card_mut(FORTIFY), "most", 1);
                s.play(FORTIFY, json!({}));
                seen.insert(armor_of(&s, P1));
            }
            assert!(seen.contains(&9), "{seen:?}");
            assert!(seen.iter().all(|armor| (5..=9).contains(armor)), "{seen:?}");
        }
    }

    mod radiant {
        use super::*;

        fn radiant_gained(seed: &str) -> (i32, u32) {
            gained(seed, json!([{ "def": FORTIFY, "radiant": true }, FILLER]))
        }

        #[test]
        fn r1867008_r5183004_radiant_rolls_5_to_8_twice_keeping_the_higher() {
            let mut seen: IndexSet<i32> = IndexSet::new();
            for seed in 0..200 {
                let (gained, draws) = radiant_gained(&format!("fortify-radiant-{seed}"));
                assert!((5..=8).contains(&gained), "{gained} in 5 to 8");
                assert_eq!(draws, 2, "Lucky 1 rolls twice");
                seen.insert(gained);
            }
            assert!(seen.contains(&5) && seen.contains(&8), "{seen:?}");
        }

        #[test]
        fn r1867008_a_radiant_roll_is_never_below_the_base_faces_on_the_same_seed() {
            for seed in 0..20 {
                let (plain, _) =
                    gained(&format!("fortify-paired-{seed}"), json!([FORTIFY, FILLER]));
                let (lucky, _) = radiant_gained(&format!("fortify-paired-{seed}"));
                assert!(lucky >= plain, "radiant {lucky} against base {plain}");
            }
        }
    }

    mod unlucky {
        use super::*;

        #[test]
        fn r5744000_unlucky_1_on_the_base_face_rolls_twice_and_gains_the_lower() {
            let mut lower = 0;
            for seed in 0..120 {
                let name = format!("r5744000-base-{seed}");
                let (armor, draws, rolls) = cast_with_unlucky(&name, false, 1);
                assert_eq!(draws, 2, "seed {seed}: Unlucky 1 rolls twice");
                assert_eq!(armor, lowest(&rolls, 2), "seed {seed}: the lower of {rolls:?}");
                let (plain, plain_draws) = gained(&name, json!([FORTIFY, FILLER]));
                assert_eq!(plain_draws, 1, "seed {seed}: un-Nerfed rolls once");
                assert!(armor <= plain, "seed {seed}: {armor} against un-Nerfed {plain}");
                if armor < plain {
                    lower += 1;
                }
            }
            assert!(lower > 0, "no seed where Unlucky gained less than an un-Nerfed one");
        }

        #[test]
        fn r5744000_unlucky_2_on_the_base_face_rolls_three_times_and_gains_the_lowest() {
            for seed in 0..60 {
                let name = format!("r5744000-base2-{seed}");
                let (armor, draws, rolls) = cast_with_unlucky(&name, false, 2);
                assert_eq!(draws, 3, "seed {seed}: Unlucky 2 rolls three times");
                assert_eq!(armor, lowest(&rolls, 3), "seed {seed}: the lowest of {rolls:?}");
            }
        }

        #[test]
        fn r5744000_a_radiant_fortify_flesh_with_unlucky_1_plays_as_an_un_nerfed_base_one() {
            for seed in 0..60 {
                let name = format!("r5744000-net0-{seed}");
                let (armor, draws, _) = cast_with_unlucky(&name, true, 1);
                assert_eq!(draws, 1, "seed {seed}: Lucky 1 less Unlucky 1 is a plain roll");
                assert_eq!(
                    (armor, draws),
                    gained(&name, json!([FORTIFY, FILLER])),
                    "seed {seed}"
                );
            }
        }

        #[test]
        fn r5744000_a_radiant_fortify_flesh_with_unlucky_2_rolls_twice_and_gains_the_lower() {
            let mut below_first = 0;
            for seed in 0..120 {
                let name = format!("r5744000-radiant2-{seed}");
                let (armor, draws, rolls) = cast_with_unlucky(&name, true, 2);
                assert_eq!(draws, 2, "seed {seed}: a net of -1 rolls twice");
                assert_eq!(armor, lowest(&rolls, 2), "seed {seed}: the lower of {rolls:?}");
                if rolls.first().is_some_and(|first| armor < *first) {
                    below_first += 1;
                }
            }
            assert!(below_first > 0, "no seed where the lower roll was the second");
        }

        /// R5744000, R767000: the kept script takes one plain draw at any net of 0 or below, so Unlucky
        /// changes neither the Armor gained nor the draws.
        #[test]
        fn r5744000_r767000_the_kept_script_takes_one_plain_draw_at_a_net_below_0() {
            crate::under_kept(FORTIFY, super::super::script_kept_5744(), || {
                for seed in 0..40 {
                    let name = format!("r5744000-kept-{seed}");
                    let plain = gained(&name, json!([FORTIFY, FILLER]));
                    assert_eq!(plain.1, 1, "seed {seed}: one draw");
                    for (radiant, unlucky) in [(false, 1), (false, 2), (true, 1), (true, 2)] {
                        let (armor, draws, _) = cast_with_unlucky(&name, radiant, unlucky);
                        assert_eq!(
                            (armor, draws),
                            plain,
                            "seed {seed}: radiant {radiant}, Unlucky {unlucky}"
                        );
                    }
                    let (_, lucky_draws, _) = cast_with_unlucky(&name, true, 0);
                    assert_eq!(lucky_draws, 2, "seed {seed}: the kept script still reads Lucky");
                }
            });
        }
    }
}
