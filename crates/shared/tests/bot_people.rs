//! `src/bot_people.rs` (SPEC §9.14, Meeting people and Ranked, #7862).

use jackioh_shared::bot_api::BotScope;
use jackioh_shared::bot_conduct::BotStanding;
use jackioh_shared::bot_people::{
    PeopleTicket, ReportCase, best_finish, entry_refusal, may_meet, report_refusal,
};
use jackioh_shared::config::{BOT_HUMAN_QUEUE_MIN_ARENA_GAMES, BOT_HUMAN_QUEUE_MIN_RATING};
use jackioh_shared::ranked::ladder::fresh_rank;

fn person(owner: &str, ranked: bool, opted_in: bool) -> PeopleTicket {
    PeopleTicket {
        owner_id: owner.to_string(),
        token_id: None,
        ip_hashes: Vec::new(),
        ranked,
        match_player_bots: opted_in,
        visitor: false,
    }
}

fn token(owner: &str, token: &str, ranked: bool, hashes: &[&str]) -> PeopleTicket {
    PeopleTicket {
        owner_id: owner.to_string(),
        token_id: Some(token.to_string()),
        ip_hashes: hashes.iter().map(|hash| hash.to_string()).collect(),
        ranked,
        match_player_bots: false,
        visitor: false,
    }
}

#[test]
fn r7862000_the_entry_bar_reads_standing_arena_games_and_arena_rating() {
    let games = BOT_HUMAN_QUEUE_MIN_ARENA_GAMES;
    let rating = BOT_HUMAN_QUEUE_MIN_RATING;
    assert_eq!(entry_refusal(BotStanding::Good, games, rating), None);
    // Watch changes nothing (R7860017).
    assert_eq!(entry_refusal(BotStanding::Watch, games, rating), None);
    for standing in
        [BotStanding::Probation, BotStanding::Throttled, BotStanding::Suspended, BotStanding::Disabled]
    {
        assert!(entry_refusal(standing, games, rating).is_some(), "{standing:?}");
    }
    assert!(entry_refusal(BotStanding::Good, games - 1, rating).is_some());
    assert!(entry_refusal(BotStanding::Good, games, rating - 1.0).is_some());
    assert_eq!(entry_refusal(BotStanding::Good, games + 30, rating + 400.0), None);
}

#[test]
fn r7862001_a_token_never_meets_its_owner_or_a_same_owner_or_same_cluster_token() {
    for ranked in [true, false] {
        let owner = person("o", ranked, true);
        assert!(!may_meet(&owner, &token("o", "t1", ranked, &[])), "its own owner");
        assert!(!may_meet(&token("o", "t1", ranked, &[]), &token("o", "t2", ranked, &[])));
        let a = token("a", "t1", ranked, &["h1"]);
        let b = token("b", "t2", ranked, &["h2", "h1"]);
        assert!(!may_meet(&a, &b), "one cluster");
        assert!(!may_meet(&b, &a));
        assert!(may_meet(&a, &token("c", "t3", ranked, &["h3"])), "two bots may meet");
        // A person linked to a token by an address (their own tokens' last address) is never its opponent.
        let mut linked = person("p", ranked, true);
        linked.ip_hashes = vec!["h1".into()];
        assert!(!may_meet(&a, &linked));
    }
    // Two people pair as ever, an address shared or not.
    let mut p = person("p", true, false);
    p.ip_hashes = vec!["h".into()];
    let mut q = person("q", true, false);
    q.ip_hashes = vec!["h".into()];
    assert!(may_meet(&p, &q));
}

#[test]
fn r7862003_a_person_meets_a_bot_in_unranked_only_opted_in_and_r7862004_ranked_has_no_opt_out() {
    let bot = token("b", "t", false, &[]);
    assert!(!may_meet(&person("p", false, false), &bot));
    assert!(!may_meet(&bot, &person("p", false, false)));
    assert!(may_meet(&person("p", false, true), &bot));
    // Ranked: the opt-in is never read.
    assert!(may_meet(&person("p", true, false), &token("b", "t", true, &[])));
    // A ticket pairs only within its queue.
    assert!(!may_meet(&person("p", true, true), &bot));
    assert!(!may_meet(&person("p", true, false), &person("q", false, false)));
    assert!(may_meet(&person("p", false, false), &person("q", false, false)));
}

#[test]
fn r10418001_a_visitor_meets_people_and_never_a_token() {
    let bot = token("b", "t", false, &[]);
    for opted_in in [false, true] {
        let visitor = PeopleTicket { visitor: true, ..person("v", false, opted_in) };
        assert!(!may_meet(&visitor, &bot) && !may_meet(&bot, &visitor), "opted in: {opted_in}");
        assert!(may_meet(&visitor, &person("p", false, false)));
        assert!(may_meet(&visitor, &PeopleTicket { visitor: true, ..person("w", false, false) }));
        assert!(!may_meet(&visitor, &person("p", true, false)), "never a ranked ticket");
    }
}

#[test]
fn r7862006_the_account_is_rewarded_for_its_best_finish() {
    let mut person = fresh_rank("s", "person", 0);
    person.peak_ladder = Some(30);
    let mut climber = fresh_rank("s", "token-1", 0);
    climber.peak_ladder = Some(40);
    let mut jlorious = fresh_rank("s", "token-2", 0);
    jlorious.peak_ladder = Some(44);
    jlorious.peak_jlorious = Some(12);
    let mut top = jlorious.clone();
    top.profile_id = "token-3".into();
    top.peak_jlorious = Some(3);
    assert_eq!(best_finish(&[]), None);
    let rows = [person.clone(), climber.clone()];
    assert_eq!(best_finish(&rows).map(|row| row.profile_id.as_str()), Some("token-1"));
    let rows = [person, climber, jlorious, top];
    assert_eq!(best_finish(&rows).map(|row| row.profile_id.as_str()), Some("token-3"));
}

#[test]
fn r7862007_report_bot_only_by_the_other_seats_person_after_the_match_against_a_bot_once() {
    let ok =
        ReportCase { seated: true, finished: true, other_automated: true, own_person: true, reported: false };
    assert_eq!(report_refusal(ok), None);
    for case in [
        ReportCase { seated: false, ..ok },
        ReportCase { own_person: false, ..ok },
        ReportCase { finished: false, ..ok },
        ReportCase { other_automated: false, ..ok },
        ReportCase { reported: true, ..ok },
    ] {
        assert!(report_refusal(case).is_some(), "{case:?}");
    }
}

#[test]
fn the_casual_scope_reads_back() {
    assert_eq!(BotScope::parse("play:casual"), Some(BotScope::PlayCasual));
}
