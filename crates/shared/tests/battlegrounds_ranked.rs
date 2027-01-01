//! Ranked Battlegrounds' rules (SPEC §18.13).

use jackioh_engine::Rng;
use jackioh_run::config::{BG_SEATS_MAX, BG_TOP_PLACES};
use jackioh_shared::config::{
    BG_BOT_DRAW_FACTOR, BG_BOT_REST_SECONDS, BG_RATING_VOLATILITY_MAX, MS_PER_SECOND,
};
use jackioh_shared::ranked::battlegrounds::{
    FreeBot, Placed, Waiting, choose_bots, choose_career, company, form_lobby, longest_waits, rate_lobby,
};
use jackioh_shared::ranked::glicko2::{Glicko, START_GLICKO};

fn waiting(tickets: &[(f64, f64)]) -> Vec<Waiting> {
    tickets.iter().map(|(rating, reach)| Waiting { rating: *rating, reach: *reach }).collect()
}

fn sorted(mut places: Vec<usize>) -> Vec<usize> {
    places.sort_unstable();
    places
}

#[test]
fn r9257000_a_lobby_is_eight_within_every_members_window() {
    let even = |count: usize| waiting(&vec![(1000.0, 100.0); count]);
    assert_eq!(form_lobby(&even(BG_SEATS_MAX - 1)), None, "seven wait for an eighth");
    assert_eq!(form_lobby(&even(BG_SEATS_MAX)).map(sorted), Some((0..8).collect()));

    // One too far from the rest is no eighth, however long the others' windows are.
    let mut far = waiting(&[(1000.0, 400.0); 7]);
    far.push(Waiting { rating: 1150.0, reach: 100.0 });
    assert_eq!(form_lobby(&far), None);
    far[7].reach = 150.0;
    assert_eq!(form_lobby(&far).map(sorted), Some((0..8).collect()));

    // Each is near the oldest, and the two ends are not near each other.
    let mut ends = waiting(&[(1000.0, 100.0); 6]);
    ends.extend(waiting(&[(920.0, 100.0), (1080.0, 100.0)]));
    assert_eq!(form_lobby(&ends), None);

    let mut run = waiting(&[(1000.0, 200.0)]);
    run.extend(waiting(&[(900.0, 200.0); 7]));
    run.extend(waiting(&[(1050.0, 200.0); 7]));
    assert_eq!(form_lobby(&run).map(sorted), Some([0].into_iter().chain(8..15).collect()));

    // An oldest ticket that can have none does not hold the next one back.
    let mut lonely = waiting(&[(2500.0, 400.0)]);
    lonely.extend(even(8));
    assert_eq!(form_lobby(&lonely).map(sorted), Some((1..9).collect()));
}

#[test]
fn r9257000_the_people_near_a_due_ticket_come_first() {
    let queue =
        waiting(&[(1000.0, 200.0), (1150.0, 200.0), (980.0, 100.0), (1900.0, 400.0), (1090.0, 100.0)]);
    // 980 is the nearest, and its own window then reaches neither 1090 nor 1150.
    assert_eq!(company(&queue, 0), [0, 2]);
    assert_eq!(company(&queue, 3), [3], "nobody near");
    assert_eq!(company(&waiting(&[(1000.0, 100.0); 12]), 4).len(), BG_SEATS_MAX);
}

fn bot(n: usize, rating: f64) -> FreeBot {
    FreeBot { profile_id: format!("bot-{n:02}"), rating, on_schedule: true, last_game_at: None }
}

#[test]
fn r9257000_bots_are_drawn_from_the_nearest_on_schedule() {
    let mut bots: Vec<FreeBot> = (0..40).map(|n| bot(n, 1000.0 + 10.0 * n as f64)).collect();
    let mut seen = std::collections::BTreeSet::new();
    for n in 0..50 {
        let chosen =
            choose_bots(&bots, 1000.0, 7, &mut Rng::new(&format!("draw-{n}"), 0)).expect("enough bots");
        assert_eq!(sorted(chosen.clone()).windows(2).filter(|pair| pair[0] == pair[1]).count(), 0);
        assert_eq!(chosen.len(), 7);
        seen.extend(chosen);
    }
    assert_eq!(seen, (0..7 * BG_BOT_DRAW_FACTOR).collect(), "drawn from the nearest, not always the same");

    // Off their hours they fill only what the others leave.
    for one in &mut bots[5..] {
        one.on_schedule = false;
    }
    let chosen = choose_bots(&bots, 1000.0, 7, &mut Rng::new("off", 0)).expect("enough bots");
    assert_eq!(sorted(chosen.clone())[..5], [0, 1, 2, 3, 4]);
    assert_eq!(chosen.len(), 7);
    assert_eq!(choose_bots(&bots[..6], 1000.0, 7, &mut Rng::new("few", 0)), None);
}

#[test]
fn r9257002_a_resting_bot_plays_no_career_game() {
    let now = 1_000_000_000;
    let rest = BG_BOT_REST_SECONDS * MS_PER_SECOND;
    let mut bots: Vec<FreeBot> = (0..9).map(|n| bot(n, 1000.0 + 50.0 * n as f64)).collect();
    bots[8].last_game_at = Some(now - 3 * rest);
    for one in &mut bots[..8] {
        one.last_game_at = Some(now - 2 * rest);
    }
    let chosen = choose_career(&bots, now).expect("nine are ready");
    assert_eq!(chosen[0], 8);
    assert_eq!(sorted(chosen), (1..9).collect::<Vec<_>>());

    bots[3].last_game_at = Some(now - rest + 1);
    assert!(!choose_career(&bots, now).expect("eight are ready").contains(&3));
    bots[4].last_game_at = Some(now);
    assert_eq!(choose_career(&bots, now), None, "seven fill no lobby");
    (bots[4].last_game_at, bots[4].on_schedule) = (None, false);
    assert_eq!(choose_career(&bots, now), None, "nor does one off its hours");
    bots[4].on_schedule = true;
    assert_eq!(choose_career(&bots, now).expect("eight again")[0], 4, "one that never played first");
}

#[test]
fn r10421001_the_longest_waits_start_and_one_with_no_place_is_passed_over() {
    assert_eq!(longest_waits(10, |_| true), (0..8).collect::<Vec<_>>());
    assert_eq!(longest_waits(3, |_| true), [0, 1, 2]);
    assert_eq!(longest_waits(0, |_| true), [0; 0]);
    // The first two are of a kind only one of which has a place.
    let one_of_two = |members: &[usize]| members.iter().filter(|at| **at < 2).count() <= 1;
    assert_eq!(longest_waits(10, one_of_two), [0, 2, 3, 4, 5, 6, 7, 8]);
    assert_eq!(longest_waits(2, |members| !members.contains(&0)), [1]);
}

fn glicko(rating: f64, deviation: f64) -> Glicko {
    Glicko { rating, deviation, ..START_GLICKO }
}

/// `own` in place 1 to 8, the others at `others`: how far each place moves it.
fn moves(own: Glicko, others: Glicko) -> Vec<f64> {
    (1..=8)
        .map(|place| {
            let mut seats = vec![Placed { glicko: own, place }];
            seats.extend(
                (1..=8).filter(|other| *other != place).map(|place| Placed { glicko: others, place }),
            );
            rate_lobby(&seats)[0].rating - own.rating
        })
        .collect()
}

#[test]
fn r9257001_each_place_of_an_even_lobby_moves_by_its_place() {
    for deviation in [START_GLICKO.deviation, 40.0] {
        let even = glicko(1000.0, deviation);
        let moved = moves(even, even);
        assert!(moved.windows(2).all(|pair| pair[0] > pair[1]), "a better place pays more: {moved:?}");
        for (at, own) in moved.iter().enumerate() {
            assert_eq!(
                *own > 0.0,
                i32::try_from(at).expect("a place") < BG_TOP_PLACES,
                "place {}: {own}",
                at + 1
            );
            assert!((own + moved[7 - at]).abs() < 1e-6, "symmetric about the middle: {moved:?}");
        }
        let total: f64 = moved.iter().sum();
        assert!(total.abs() < 1e-6, "an even lobby makes no points: {total}");
    }
    let settled = moves(glicko(1000.0, 38.0), glicko(1000.0, 38.0));
    assert!((20.0..40.0).contains(&settled[0]), "a settled 1st: {settled:?}");
}

#[test]
fn r9257001_a_first_place_pays_more_over_a_stronger_lobby() {
    let own = glicko(1000.0, 40.0);
    let first = |others: f64| moves(own, glicko(others, 40.0))[0];
    let (weaker, even, stronger) = (first(800.0), first(1000.0), first(1200.0));
    assert!(0.0 < weaker && weaker < even && even < stronger, "{weaker} {even} {stronger}");
    let last = |others: f64| moves(own, glicko(others, 40.0))[7];
    assert!(last(800.0) < last(1000.0) && last(1000.0) < last(1200.0) && last(1200.0) < 0.0);
}

/// Players of known strength, on the rating's own scale, meeting in random lobbies.
struct Field {
    strengths: Vec<f64>,
    ratings: Vec<Glicko>,
    rng: Rng,
}

impl Field {
    fn new(seed: &str) -> Field {
        let strengths: Vec<f64> = (0..40).map(|n| 512.5 + 25.0 * f64::from(n)).collect();
        Field { ratings: vec![START_GLICKO; strengths.len()], strengths, rng: Rng::new(seed, 0) }
    }

    /// Everyone plays one game. A seat's day is its strength and a logistic draw of the Elo scale's width, so
    /// the chance to place above another is what their ratings say it is; the best day is 1st.
    fn round(&mut self) {
        let all: Vec<usize> = (0..self.strengths.len()).collect();
        for lobby in self.rng.shuffle(&all).chunks(BG_SEATS_MAX) {
            let mut days: Vec<(f64, usize)> = lobby
                .iter()
                .map(|who| {
                    // The difference of two Gumbel draws is logistic.
                    let draw = self.rng.next().clamp(1e-12, 1.0 - 1e-12);
                    (self.strengths[*who] - 400.0 / std::f64::consts::LN_10 * (-draw.ln()).ln(), *who)
                })
                .collect();
            days.sort_by(|a, b| b.0.total_cmp(&a.0));
            let placed: Vec<Placed> = days
                .iter()
                .zip(1..)
                .map(|((_, who), place)| Placed { glicko: self.ratings[*who], place })
                .collect();
            for ((_, who), after) in days.iter().zip(rate_lobby(&placed)) {
                self.ratings[*who] = after;
            }
        }
    }

    fn spread(&self, of: fn(&Glicko) -> f64) -> (f64, f64) {
        let values = || self.ratings.iter().map(of);
        (values().fold(f64::INFINITY, f64::min), values().fold(f64::NEG_INFINITY, f64::max))
    }
}

/// Spearman's rank correlation of two lists that hold no ties.
fn rank_correlation(a: &[f64], b: &[f64]) -> f64 {
    let ranks = |values: &[f64]| -> Vec<f64> {
        values.iter().map(|own| values.iter().filter(|other| *other < own).count() as f64).collect()
    };
    let n = a.len() as f64;
    let apart: f64 = ranks(a).iter().zip(ranks(b)).map(|(a, b)| (a - b) * (a - b)).sum();
    1.0 - 6.0 * apart / (n * (n * n - 1.0))
}

#[test]
fn r9257001_ratings_come_out_in_order_of_strength() {
    for seed in ["careers-1", "careers-2", "careers-3"] {
        let mut field = Field::new(seed);
        // The mean of the settled part, since one moment's rating also holds the last few games' luck.
        let mut mean = vec![0.0; field.strengths.len()];
        for round in 0..1_000 {
            field.round();
            if round >= 200 {
                for (sum, own) in mean.iter_mut().zip(&field.ratings) {
                    *sum += own.rating / 800.0;
                }
                let (tightest, widest) = field.spread(|own| own.deviation);
                assert!(
                    tightest > 25.0 && widest < 60.0,
                    "{seed}: a deviation froze or blew up: {tightest} to {widest}"
                );
                assert!(field.spread(|own| own.volatility).1 <= BG_RATING_VOLATILITY_MAX, "{seed}");
            }
        }
        assert!(field.ratings.iter().all(|own| own.rating.is_finite()), "{seed}: {:?}", field.ratings);
        for (at, pair) in mean.windows(5).enumerate() {
            assert!(pair[4] > pair[0], "{seed}: {at} to {}: {mean:?}", at + 4);
        }
        assert!(rank_correlation(&mean, &field.strengths) > 0.98, "{seed}: {mean:?}");
        let now: Vec<f64> = field.ratings.iter().map(|own| own.rating).collect();
        assert!(rank_correlation(&now, &field.strengths) > 0.9, "{seed}: {now:?}");

        // It does not freeze: a player 400 stronger from today has half of it back within 30 games.
        let who = 10;
        let before = field.ratings[who].rating;
        field.strengths[who] += 400.0;
        for _ in 0..30 {
            field.round();
        }
        let climbed = field.ratings[who].rating - before;
        assert!(climbed > 200.0, "{seed}: climbed {climbed}");
    }
}
