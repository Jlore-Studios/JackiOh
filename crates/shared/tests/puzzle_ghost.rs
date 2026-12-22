//! The simulated opponent of a rated Rush battle (`src/puzzle/ghost.rs`, SPEC §17.11, #8359): its timeline and
//! name (R8359000) and the battle rating's update (R8359004).

use jackioh_run::puzzle::Tier;
use jackioh_shared::config::GHOST_MIN_MS;
use jackioh_shared::puzzle::ghost::{
    GhostAnswer, GhostPuzzle, ghost_glicko, ghost_name, ghost_solve_chance, ghost_timeline, rate_battle,
};
use jackioh_shared::ranked::glicko2::{Glicko, START_GLICKO, rate_game_scored};

const DURATION_MS: i64 = 300_000;
const STRIKES: usize = 3;
/// Rating gaps (puzzle less ghost) the solve rate is measured at.
const GAPS: [i32; 7] = [-600, -300, -100, 0, 100, 300, 600];
const SEEDS: usize = 2_000;
const TOLERANCE: f64 = 0.04;
const DAILY_SEEDS: usize = 40_000;
const DAILY_TOLERANCE: f64 = 0.01;

/// A battle's puzzles: from 400 up, 40 apart, each in its band's tier.
fn climb() -> Vec<GhostPuzzle> {
    (0..100)
        .map(|k| {
            let rating = f64::from(400 + 40 * k).min(2200.0);
            let tier = match rating {
                r if r < 1000.0 => Tier::Easy,
                r if r < 1600.0 => Tier::Medium,
                _ => Tier::Hard,
            };
            GhostPuzzle { tier, rating }
        })
        .collect()
}

fn play(seed: &str, rating: f64) -> Vec<GhostAnswer> {
    ghost_timeline(seed, rating, &climb(), DURATION_MS, STRIKES)
}

fn solves(answers: &[GhostAnswer]) -> usize {
    answers.iter().filter(|answer| answer.solved).count()
}

#[test]
fn r8359000_a_timeline_is_the_same_for_the_same_inputs() {
    let first = play("battle-1", 1000.0);
    assert!(!first.is_empty());
    assert_eq!(first, play("battle-1", 1000.0));
    assert_ne!(first, play("battle-2", 1000.0), "the seed");
    assert_ne!(first, play("battle-1", 1400.0), "the rating");
    let mut harder = climb();
    harder[0].rating = 900.0;
    assert_ne!(first, ghost_timeline("battle-1", 1000.0, &harder, DURATION_MS, STRIKES), "a puzzle");
}

#[test]
fn r8359000_expected_score_rises_with_the_rating() {
    let mean = |rating: i32| {
        let total: usize = (0..400).map(|n| solves(&play(&format!("rise-{n}"), f64::from(rating)))).sum();
        total as f64 / 400.0
    };
    let means: Vec<f64> = [600, 900, 1200, 1500, 1800].map(mean).to_vec();
    assert!(means.windows(2).all(|pair| pair[1] > pair[0] + 0.5), "{means:?}");
}

/// The share of one-puzzle timelines that solve: a full one, stopped by its strikes, would count too few misses.
fn sweep(seeds: usize, tolerance: f64) {
    for rating in [800.0, 1400.0] {
        for gap in GAPS {
            let puzzle = GhostPuzzle { tier: Tier::Easy, rating: rating + f64::from(gap) };
            let solved: usize = (0..seeds)
                .map(|n| solves(&ghost_timeline(&format!("s-{n}"), rating, &[puzzle], i64::MAX, STRIKES)))
                .sum();
            let rate = solved as f64 / seeds as f64;
            let logistic = 1.0 / (1.0 + 10f64.powf(f64::from(gap) / 400.0));
            assert!((rate - logistic).abs() <= tolerance, "gap {gap}: {rate:.4}, not {logistic:.4}");
            assert!((ghost_solve_chance(rating, puzzle.rating) - logistic).abs() < 1e-12);
        }
    }
}

#[test]
fn r8359000_the_solve_rate_matches_the_logistic() {
    sweep(SEEDS, TOLERANCE);
}

#[test]
#[ignore = "daily: DAILY_SEEDS timelines a gap; the per-PR test r8359000_the_solve_rate_matches_the_logistic plays SEEDS of them"]
fn r8359000_the_solve_rate_matches_the_logistic_wide() {
    sweep(DAILY_SEEDS, DAILY_TOLERANCE);
}

#[test]
fn r8359000_its_time_is_the_tiers_median_scaled_by_the_gap() {
    let median = |tier: Tier, gap: f64| {
        let puzzle = GhostPuzzle { tier, rating: 1200.0 + gap };
        let mut times: Vec<i64> = (0..2_001)
            .map(|n| ghost_timeline(&format!("t-{n}"), 1200.0, &[puzzle], i64::MAX, STRIKES)[0].ms)
            .collect();
        times.sort_unstable();
        assert!(times[0] < times[2_000], "the noise spreads them");
        times[1_000] as f64
    };
    for (tier, gap, expected) in [
        (Tier::Easy, 0.0, 20_000.0),
        (Tier::Medium, 0.0, 45_000.0),
        (Tier::Hard, 0.0, 90_000.0),
        (Tier::Easy, 800.0, 200_000.0),
        (Tier::Hard, -800.0, 9_000.0),
    ] {
        let found = median(tier, gap);
        assert!((found / expected - 1.0).abs() < 0.05, "{tier:?} {gap}: {found}, not {expected}");
    }
}

#[test]
fn r8359000_it_stops_at_the_deadline_or_the_third_strike_and_never_beats_the_floor() {
    let (mut struck_out, mut timed_out) = (0, 0);
    for n in 0..300 {
        for rating in [500.0, 1000.0, 2600.0] {
            let answers = play(&format!("stop-{n}"), rating);
            let strikes = answers.iter().filter(|answer| !answer.solved).count();
            assert!(strikes <= STRIKES);
            assert!(answers.iter().all(|answer| answer.ms <= DURATION_MS));
            let mut before = 0;
            for answer in &answers {
                assert!(answer.ms - before >= GHOST_MIN_MS as i64, "{answers:?}");
                before = answer.ms;
            }
            if strikes == STRIKES {
                assert!(!answers.last().expect("an answer").solved, "nothing after the last strike");
                struck_out += 1;
            } else {
                timed_out += 1;
            }
        }
    }
    assert!(struck_out > 0 && timed_out > 0, "{struck_out} struck out, {timed_out} ran out of time");
}

#[test]
fn r8359000_its_name_is_a_ladder_bots_draw() {
    let named = |seed: &str| ghost_name(seed, &mut |name| Some(name.to_string()));
    let names: Vec<Option<String>> = (0..200).map(|n| named(&format!("n-{n}"))).collect();
    assert_eq!(names[7], named("n-7"));
    let kept = names.iter().filter(|name| name.is_none()).count();
    assert!((30..=90).contains(&kept), "{kept} of 200 keep the default name");
    assert!(
        (0..200).all(|n| ghost_name(&format!("n-{n}"), &mut |_| None).is_none()),
        "the host's filter holds"
    );
}

#[test]
fn r8359004_a_battle_rates_both_sides_from_before_it() {
    let a = Glicko { rating: 1100.0, deviation: 80.0, ..START_GLICKO };
    let b = ghost_glicko(1000.0);
    assert_eq!(
        (b.rating, b.deviation, b.volatility),
        (1000.0, START_GLICKO.deviation, START_GLICKO.volatility)
    );
    let won = rate_battle(&a, &b, 1.0);
    assert_eq!(won, rate_game_scored(&a, &b, 1.0, 0.0));
    assert!(won.a.rating > a.rating && won.b.rating < b.rating);
    let drawn = rate_battle(&a, &b, 0.5);
    assert!(drawn.a.rating < a.rating && drawn.b.rating > b.rating, "a draw with a weaker side costs");
}
