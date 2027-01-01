//! R10374003 (#10374): the strengths of Jlore Jlards held apart by games. The strongest beats the weakest, a
//! random player, a plan that buys only Resources and Valor and one that never buys Valor, each by a margin; and
//! each strength beats the one below. A handful of games a pairing runs per pull request, the measured margins
//! daily.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::register_cards;

/// The share of `games` games `a` wins against `b`, seats changing every game, a draw half a win.
fn share(a: &str, b: &str, games: usize) -> f64 {
    register_cards();
    let policy = |text: &str| JlardsPolicy::parse(text).expect("a policy");
    let (a, b) = (policy(a), policy(b));
    let mut won = 0.0;
    for game in 0..games {
        let seat = if game % 2 == 0 { PlayerId::P1 } else { PlayerId::P2 };
        let seats = match seat {
            PlayerId::P1 => PerPlayer::new(a, b),
            PlayerId::P2 => PerPlayer::new(b, a),
        };
        let record = play_jlards(&format!("jlards-gate:{game}"), &seats);
        assert_eq!(record.faults, Vec::<String>::new(), "game {game}");
        assert_eq!(record.fallbacks, 0, "game {game}");
        let winner = record.result.map(|result| result.winner);
        won += match winner {
            Some(Winner::Draw) | None => 0.5,
            Some(winner) => f64::from(winner == Winner::from(seat)),
        };
    }
    won / games as f64
}

fn beats(a: &str, b: &str, games: usize, floor: f64) {
    let won = share(a, b, games);
    assert!(
        won >= floor,
        "{a} won {won:.2} of {games} against {b}, under {floor}"
    );
}

// A few games each, so that a pull request sees a strength or a plan that broke; the margins are the daily tests'.

#[test]
fn r10374003_few_games_hard_beats_easy() {
    beats("hard", "easy", 3, 0.6);
}

#[test]
fn r10374003_few_games_hard_beats_random_play() {
    beats("hard", "random", 2, 1.0);
}

#[test]
fn r10374003_few_games_hard_beats_money_alone() {
    beats("hard", "money", 3, 0.3);
}

#[test]
fn r10374003_few_games_hard_beats_a_plan_without_valor() {
    beats("hard", "no-valor", 3, 0.3);
}

#[test]
fn r10374003_few_games_hard_beats_medium() {
    beats("hard", "medium", 3, 0.5);
}

#[test]
fn r10374003_few_games_medium_beats_easy() {
    beats("medium", "easy", 3, 0.5);
}

// The floors stand below what `cargo jackioh jlards-sim` measured when they were set, which each names.

#[test]
#[ignore = "daily: 40 whole games; the r10374003_few_games_ tests play a few per pull request"]
fn r10374003_hard_beats_easy() {
    // Measured: 58 of 60.
    beats("hard", "easy", 40, 0.8);
}

#[test]
#[ignore = "daily: 40 whole games; the r10374003_few_games_ tests play a few per pull request"]
fn r10374003_hard_beats_medium() {
    // Measured: 42 of 60.
    beats("hard", "medium", 40, 0.6);
}

#[test]
#[ignore = "daily: 40 whole games; the r10374003_few_games_ tests play a few per pull request"]
fn r10374003_medium_beats_easy() {
    // Measured: 47 of 60.
    beats("medium", "easy", 40, 0.6);
}

#[test]
#[ignore = "daily: 20 whole games; the r10374003_few_games_ tests play a few per pull request"]
fn r10374003_hard_beats_random_play() {
    beats("hard", "random", 20, 0.9);
}

#[test]
#[ignore = "daily: 40 whole games; the r10374003_few_games_ tests play a few per pull request"]
fn r10374003_hard_beats_money_alone() {
    // Measured: 40 of 60.
    beats("hard", "money", 40, 0.6);
}

#[test]
#[ignore = "daily: 60 whole games; the r10374003_few_games_ tests play a few per pull request"]
fn r10374003_hard_beats_a_plan_without_valor() {
    // Measured: 50 of 60.
    beats("hard", "no-valor", 60, 0.55);
}
