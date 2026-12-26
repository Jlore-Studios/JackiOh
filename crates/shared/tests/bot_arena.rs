//! `src/bot_arena.rs` (SPEC §9.14, #7861).

use jackioh_shared::bot_arena::{
    ARENA_START, ArenaTicket, HouseBot, QualifierProgress, cap_refusal, choose_house, day_start,
    game_breached, house_glicko, linked, plan_arena, progress_at, qualifier_progress, rate_arena_game, shown,
};
use jackioh_shared::bot_conduct::{
    BotPlayMode, BotStanding, GameConduct, GameEnding, HourCounts, admits, standing,
};
use jackioh_shared::config::{
    BOT_ARENA_CONCURRENT_MAX, BOT_ARENA_DAY_MS, BOT_ARENA_GAMES_PER_DAY, BOT_ARENA_PAIR_GAP,
    BOT_ARENA_WAIT_MS, BOT_CLOCK_TURNS_BREACH_PERMILLE, BOT_CONDUCT_MIN_GAMES, BOT_EARLY_CONCEDE_TURN,
    BOT_GAME_MALFORMED_MAX, BOT_GAME_REFUSED_MAX, BOT_IDLE_TURNS_BREACH_PERMILLE, BOT_QUALIFY_GAMES,
    BOT_QUALIFY_MIN_WINS, BOT_REFUSED_BREACH_PERMILLE, BOT_SEED_RATINGS, BOT_STRENGTHS,
    BOT_TOO_FAST_BREACH_PERMILLE,
};

fn game(ending: GameEnding) -> GameConduct {
    GameConduct {
        actions_sent: 40,
        refused: 0,
        too_fast: 0,
        malformed: 0,
        turns: 10,
        clock_turns: 0,
        idle_turns: 0,
        ending,
        ended_turn: 18,
        vs_person: false,
        objected: false,
    }
}

/// The fewest of `of` at a share's breach level.
fn at_breach(of: u32, permille: u32) -> u32 {
    (of * permille).div_ceil(1000)
}

fn record(wins: u32, total: usize) -> Vec<GameConduct> {
    (0..total).map(|i| game(if (i as u32) < wins { GameEnding::Win } else { GameEnding::Loss })).collect()
}

#[test]
fn r7861001_qualifying_at_exactly_the_bar_and_not_one_under() {
    let at_bar = qualifier_progress(&record(BOT_QUALIFY_MIN_WINS, BOT_QUALIFY_GAMES));
    assert!(at_bar.qualified, "{at_bar:?}");
    assert_eq!(
        (at_bar.wins, at_bar.games, at_bar.breached),
        (BOT_QUALIFY_MIN_WINS, BOT_QUALIFY_GAMES as u32, 0)
    );
    let under = qualifier_progress(&record(BOT_QUALIFY_MIN_WINS - 1, BOT_QUALIFY_GAMES));
    assert!(!under.qualified, "{under:?}");
    let early = qualifier_progress(&record(BOT_QUALIFY_MIN_WINS, BOT_QUALIFY_MIN_WINS as usize));
    assert!(early.qualified);
    let mut old_wins = record(0, BOT_QUALIFY_GAMES);
    old_wins.extend(record(BOT_QUALIFY_GAMES as u32, BOT_QUALIFY_GAMES));
    let stale = qualifier_progress(&old_wins);
    assert_eq!((stale.wins, stale.games, stale.qualified), (0, BOT_QUALIFY_GAMES as u32, false));
    assert_eq!(qualifier_progress(&[]).games, 0);
}

#[test]
fn r9412001_a_standing_past_probation_reads_as_qualified() {
    for window in [Vec::new(), record(BOT_QUALIFY_MIN_WINS, BOT_QUALIFY_GAMES)] {
        let read = qualifier_progress(&window);
        for standing in BotStanding::ALL {
            let past = matches!(standing, BotStanding::Good | BotStanding::Watch | BotStanding::Throttled);
            let at = progress_at(standing, &window);
            assert_eq!(at.qualified, past || read.qualified, "{standing:?} over {} games", window.len());
            assert_eq!(QualifierProgress { qualified: read.qualified, ..at }, read, "{standing:?}");
        }
    }
}

#[test]
fn r7861002_a_breach_in_the_qualifier_window_blocks_qualifying() {
    let breaches: [fn(&mut GameConduct); 8] = [
        |g| g.refused = BOT_GAME_REFUSED_MAX + 1,
        |g| g.malformed = BOT_GAME_MALFORMED_MAX + 1,
        |g| g.ending = GameEnding::Abandon,
        |g| {
            g.ending = GameEnding::Concede;
            g.ended_turn = BOT_EARLY_CONCEDE_TURN - 1;
        },
        |g| g.refused = at_breach(g.actions_sent, BOT_REFUSED_BREACH_PERMILLE),
        |g| g.too_fast = at_breach(g.actions_sent, BOT_TOO_FAST_BREACH_PERMILLE),
        |g| g.clock_turns = at_breach(g.turns, BOT_CLOCK_TURNS_BREACH_PERMILLE),
        |g| g.idle_turns = at_breach(g.turns, BOT_IDLE_TURNS_BREACH_PERMILLE),
    ];
    for (at, breach) in breaches.iter().enumerate() {
        let mut window = record(BOT_QUALIFY_GAMES as u32, BOT_QUALIFY_GAMES);
        breach(&mut window[BOT_QUALIFY_GAMES - 1]);
        assert!(game_breached(&window[BOT_QUALIFY_GAMES - 1]), "breach {at}");
        let progress = qualifier_progress(&window);
        assert_eq!((progress.breached, progress.qualified), (1, false), "breach {at}");
        window.insert(0, game(GameEnding::Win));
        assert!(qualifier_progress(&window).qualified, "breach {at} slid out");
    }
    let mut fine = game(GameEnding::Concede);
    fine.ended_turn = BOT_EARLY_CONCEDE_TURN;
    fine.refused = at_breach(fine.actions_sent, BOT_REFUSED_BREACH_PERMILLE) - 1;
    fine.too_fast = at_breach(fine.actions_sent, BOT_TOO_FAST_BREACH_PERMILLE) - 1;
    fine.clock_turns = at_breach(fine.turns, BOT_CLOCK_TURNS_BREACH_PERMILLE) - 1;
    fine.idle_turns = at_breach(fine.turns, BOT_IDLE_TURNS_BREACH_PERMILLE) - 1;
    assert!(!game_breached(&fine));
    assert!(!game_breached(&game(GameEnding::Loss)), "losing is never a breach");
}

#[test]
fn r7861000_probation_holds_until_the_qualifier_and_plays_only_it() {
    let quiet = HourCounts::default();
    let clean = record(0, BOT_CONDUCT_MIN_GAMES * 2);
    assert_eq!(standing(&clean, &quiet, BotStanding::Probation, 0).standing, BotStanding::Probation);
    let mut stalling = clean.clone();
    for g in &mut stalling {
        g.clock_turns = g.turns;
    }
    let held = standing(&stalling, &quiet, BotStanding::Probation, 0);
    assert_eq!(held.standing, BotStanding::Probation);
    assert!(!held.reasons.is_empty(), "the breach is still reported");
    let mut hard = record(0, 1);
    hard[0].malformed = BOT_GAME_MALFORMED_MAX + 1;
    assert_eq!(standing(&hard, &quiet, BotStanding::Probation, 0).standing, BotStanding::Suspended);
    assert_eq!(admits(BotStanding::Probation, BotPlayMode::Qualifier, 0), Ok(()));
    assert!(admits(BotStanding::Probation, BotPlayMode::Arena, 0).is_err());
    assert!(admits(BotStanding::Probation, BotPlayMode::Human, 0).is_err());
    for qualified in [BotStanding::Good, BotStanding::Watch, BotStanding::Throttled] {
        assert!(admits(qualified, BotPlayMode::Qualifier, 0).is_err(), "{qualified:?}");
    }
    assert_eq!(admits(BotStanding::Good, BotPlayMode::Arena, 0), Ok(()));
}

fn ticket(id: &str, owner: &str, hashes: &[&str], rating: f64, enqueued_at: i64) -> ArenaTicket {
    ArenaTicket {
        id: id.to_string(),
        token_id: format!("token-{id}"),
        owner_id: owner.to_string(),
        ip_hashes: hashes.iter().map(|hash| hash.to_string()).collect(),
        rating,
        enqueued_at,
    }
}

#[test]
fn r7861004_pairing_never_meets_one_owners_tokens_or_a_linked_cluster() {
    let now = 1_000_000;
    let a1 = ticket("a1", "alice", &["h1"], 1500.0, now - 3);
    let a2 = ticket("a2", "alice", &["h2"], 1500.0, now - 2);
    assert!(linked(&a1, &a2), "one owner");
    assert!(plan_arena(&[a1.clone(), a2.clone()], now).pairs.is_empty());
    let b = ticket("b", "bob", &["h9", "h1"], 1500.0, now - 1);
    assert!(linked(&a1, &b), "a shared IP hash links two owners");
    let c = ticket("c", "carol", &["h3"], 1500.0, now);
    assert!(!linked(&a1, &c));
    let plan = plan_arena(&[a1.clone(), a2.clone(), b.clone(), c.clone()], now);
    // a1 skips a2 (owner) and b (cluster) for c.
    assert_eq!(plan.pairs, vec![("a1".to_string(), "c".to_string()), ("a2".to_string(), "b".to_string())]);
    for (x, y) in &plan.pairs {
        let find = |id: &str| [&a1, &a2, &b, &c].into_iter().find(|t| t.id == id).cloned().expect("a ticket");
        assert!(!linked(&find(x), &find(y)));
    }
}

#[test]
fn r7861005_a_house_bot_fills_the_seat_after_the_wait() {
    let now = 10_000_000;
    let far = ticket("far", "dan", &["hd"], 1500.0 + BOT_ARENA_PAIR_GAP + 1.0, now - BOT_ARENA_WAIT_MS + 1);
    let lone = ticket("lone", "erin", &["he"], 1500.0, now - BOT_ARENA_WAIT_MS + 1);
    let early = plan_arena(&[far.clone(), lone.clone()], now);
    assert!(early.pairs.is_empty() && early.house.is_empty(), "too far apart, and neither has waited");
    let due = plan_arena(&[far.clone(), lone.clone()], now + 1);
    assert_eq!(due.house, vec!["far".to_string(), "lone".to_string()]);
    let near = ticket("near", "fay", &["hf"], 1500.0 + BOT_ARENA_PAIR_GAP, now);
    assert_eq!(plan_arena(&[lone.clone(), near], now).pairs.len(), 1);
    let bots: Vec<HouseBot> = (0..BOT_STRENGTHS.len())
        .map(|strength| HouseBot { id: format!("bot-{strength}"), strength })
        .collect();
    for (strength, each) in BOT_STRENGTHS.iter().enumerate() {
        assert_eq!(choose_house(&bots, each.seed_rating).map(|bot| bot.strength), Some(strength));
    }
    assert_eq!(choose_house(&[], 1500.0), None);
    assert_eq!(house_glicko(0).rating, BOT_STRENGTHS[0].seed_rating);
    assert_eq!(house_glicko(0).rating, BOT_SEED_RATINGS[0]);
}

#[test]
fn r7861006_the_concurrency_and_daily_caps() {
    assert_eq!(cap_refusal(BOT_ARENA_CONCURRENT_MAX - 1, BOT_ARENA_GAMES_PER_DAY - 1), None);
    assert!(cap_refusal(BOT_ARENA_CONCURRENT_MAX, 0).is_some());
    assert!(cap_refusal(0, BOT_ARENA_GAMES_PER_DAY).is_some());
    let day = 7 * BOT_ARENA_DAY_MS;
    assert_eq!(day_start(day), day);
    assert_eq!(day_start(day + BOT_ARENA_DAY_MS - 1), day);
    assert_eq!(day_start(day + BOT_ARENA_DAY_MS), day + BOT_ARENA_DAY_MS);
}

#[test]
fn r7861007_the_arena_ladder_rates_both_sides_as_a_ranked_game_does() {
    let house = house_glicko(0);
    let (won, house_after) = rate_arena_game(&ARENA_START, &house, Some(0));
    assert!(won.rating > ARENA_START.rating);
    assert!(won.deviation < ARENA_START.deviation);
    assert!(house_after.rating < house.rating, "the house side would move: the caller keeps it");
    let (lost, _) = rate_arena_game(&ARENA_START, &house, Some(1));
    assert!(lost.rating < ARENA_START.rating);
    let (drawn_a, drawn_b) = rate_arena_game(&ARENA_START, &ARENA_START, None);
    assert_eq!(drawn_a, drawn_b);
    assert_eq!(shown(1499.5), 1500);
    assert_eq!(shown(f64::NAN), 0);
}
