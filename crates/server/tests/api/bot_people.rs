//! Bots meeting people (SPEC §9.14, Meeting people and Ranked, #7862): the entry bar (R7862000), pairing
//! (R7862001, R7862003), one human-facing game per account (R7862002), a token's own ladder (R7862004), the
//! leaderboard's mark (R7862005), the account's one Jlorious reward (R7862006), Report bot (R7862007), a
//! token's friend challenge (R7862008), queue churn (R7862010) and a queued token that can no longer play
//! (R8774000), a token's challenge its token can no longer play (R9208000), whose requests keep a token's
//! ticket queued (R9028000), who Recently played lists after these games (R8805000), whose last board they save (R8924000),
//! what the owner's client is told while its bot plays (R8982000) and a token's seat that never connects
//! (R9413000), and the one Jlore Jlards level a token queues at (R10807001). The pure rules are
//! `crates/shared/tests/bot_people.rs`'; the seat check's (R7862009),
//! `bot_api::seat`'s unit tests.

use std::sync::Arc;

use serde_json::{Value, json};

use jackioh_engine::{Action, ActionBody, GameOverReason, PlayerId, Winner};
use jackioh_server::actor::contracts::{RecordResultInput, TerminalOutcome};
use jackioh_server::api::collection::grant_entire_catalog;
use jackioh_server::api::queue::try_pair;
use jackioh_server::api::ranked::{
    RankedGameInput, dev_leaderboard, ladder_tiers, leaderboard, rate_ranked_game,
};
use jackioh_server::api::rematch::rematch_offer_count;
use jackioh_server::api::results::record_result;
use jackioh_server::app::{App, now_ms};
use jackioh_server::bot_api::arena_store::ArenaRatingRow;
use jackioh_server::bot_api::people::seat_binding;
use jackioh_server::bot_api::people_store::{
    BotChallengeRow, PeopleRankRow, PeopleRatingRow, PeopleSeatKind,
};
use jackioh_server::bot_api::store::{BotConductRow, BotStandingUpdate};
use jackioh_server::config::{
    BOT_ABANDON_BREACH_PERMILLE, BOT_CONDUCT_MIN_GAMES, BOT_HUMAN_QUEUE_MIN_ARENA_GAMES,
    BOT_HUMAN_QUEUE_MIN_RATING, BOT_REPORTS_PER_HOUR, JLORIOUS_SIZE, MAX_SAVED_DECKS, MAX_SAVED_TRIOS,
    QUEUE_TICKET_STALE_MS, RANK_PLACEMENT_GAMES,
};
use jackioh_server::cosmetics::JLORIOUS_CARD_BACK;
use jackioh_server::db::fake::{CallOutcome, FakeTables};
use jackioh_server::db::store::{
    ChallengeState, MatchActionRow, MatchRow, MatchSeat, ProfileStatus, TicketStatus,
};
use jackioh_server::economy::store::{EconomyReason, JloreReason};
use jackioh_server::ranked::ladder::{
    Ladder, RankTier, SeasonRank, VisibleRank, fresh_rank, tier_bottom, visible_rank,
};
use jackioh_server::ranked::season::season_id_of;
use jackioh_shared::bot_arena::ARENA_START;
use jackioh_shared::bot_conduct::{BotStanding, GameEnding};
use jackioh_shared::ranked::glicko2::Glicko;

use crate::api::bot_arena::{EARLIER_CARD, ENDED_CARDS, board, save_board, saved_board};
use crate::support::common::{JsonLogs, api, api_expect, bot_app, bot_call, dark_app, mint_bot};
use crate::support::store::{
    Account, account, advance, befriend, fail_on, fake_lock, from, q, record_calls, sleep_settled,
    slow_store, stop_failing, to_json, uuid,
};

const PEOPLE: &[&str] = &["play:ranked", "play:casual", "account:read"];

/// A token of `owner`'s account, its id beside it.
pub(super) struct Bot {
    pub(super) owner: Account,
    token: String,
    token_id: String,
}

pub(super) async fn bot_of(app: &Arc<App>, owner: Account) -> Bot {
    grant_entire_catalog(app, &owner.id, None).await.expect("the launch grant");
    let before: Vec<String> = q!(app, bot_tokens_list(&owner.id)).into_iter().map(|token| token.id).collect();
    let token = mint_bot(app, &owner, PEOPLE).await;
    let token_id = q!(app, bot_tokens_list(&owner.id))
        .into_iter()
        .find(|token| !before.contains(&token.id))
        .expect("the minted token")
        .id;
    Bot { owner, token, token_id }
}

/// An account that plays as a person.
async fn person(app: &Arc<App>, n: u32, name: &str) -> Account {
    let who = account(app, n, name).await;
    grant_entire_catalog(app, &who.id, None).await.expect("the launch grant");
    who
}

async fn set_standing(app: &App, token_id: &str, standing: BotStanding) {
    let update = BotStandingUpdate {
        standing,
        strikes: 0,
        suspended_until: None,
        standing_since: 0,
        reasons: Vec::new(),
    };
    q!(app, bot_standing_set(token_id, &update));
}

async fn set_arena(app: &App, bot: &Bot, games: u32, rating: f64) {
    let games = i32::try_from(games).expect("a count");
    q!(
        app,
        bot_arena_ratings_put(&ArenaRatingRow {
            token_id: bot.token_id.clone(),
            profile_id: bot.owner.id.clone(),
            glicko: Glicko { rating, ..ARENA_START },
            games,
            wins: games,
            losses: 0,
            draws: 0,
            updated_at: now_ms(),
        })
    );
}

/// R7862000: past the entry bar, just.
pub(super) async fn admit(app: &App, bot: &Bot) {
    set_standing(app, &bot.token_id, BotStanding::Good).await;
    set_arena(app, bot, BOT_HUMAN_QUEUE_MIN_ARENA_GAMES, BOT_HUMAN_QUEUE_MIN_RATING).await;
}

pub(super) async fn bot_queue(app: &Arc<App>, bot: &Bot, queue: &str) -> (u16, Value) {
    let (status, _, body) = bot_call(
        app,
        "POST",
        &format!("/api/bot/v1/{queue}/queue"),
        &bot.token,
        json!({ "mode": "random" }),
        None,
    )
    .await;
    (status, body)
}

async fn bot_get(app: &Arc<App>, bot: &Bot, path: &str) -> Value {
    let (status, _, body) = bot_call(app, "GET", path, &bot.token, Value::Null, None).await;
    assert_eq!(status, 200, "{path}: {body}");
    body
}

async fn person_queue(app: &Arc<App>, who: &Account, ranked: bool) -> (u16, Value) {
    api(app, "POST", "/api/queue", &who.token, json!({ "mode": "random", "ranked": ranked })).await
}

/// R7862003: `who`'s `matchPlayerBots` setting.
pub(super) async fn opt_in(app: &Arc<App>, who: &Account, on: bool) {
    let body = json!({ "groups": { "gameplay": { "at": now_ms(), "values": { "matchPlayerBots": on } } } });
    let (status, answer) = api(app, "PUT", "/api/settings", &who.token, body).await;
    assert_eq!(status, 200, "{answer}");
}

/// Gives `owner_id`'s tokens and their tickets' requests an address of their own: no longer one cluster with
/// the test's one address.
pub(super) async fn relink(app: &App, owner_id: &str, ip_hash: &str) {
    let mut data = fake_lock(app).await;
    let tokens: Vec<String> = data
        .tables
        .bot_tokens
        .iter_mut()
        .filter(|token| token.profile_id == owner_id)
        .map(|token| {
            token.last_ip_hash = Some(ip_hash.to_string());
            token.id.clone()
        })
        .collect();
    for terms in &mut data.tables.queue_ticket_terms {
        if terms.token_id.as_ref().is_some_and(|token| tokens.contains(token)) {
            terms.ip_hash = Some(ip_hash.to_string());
        }
    }
}

async fn in_match(app: &App, profile_id: &str) -> Option<String> {
    q!(app, profiles_get_by_id(profile_id)).expect("the profile").in_match_id
}

async fn match_of(app: &App, match_id: &str) -> MatchRow {
    q!(app, matches_get(match_id)).expect("the match row")
}

/// The automated mark of `profile_id`'s seat of `row`.
fn automated(row: &MatchRow, profile_id: &str) -> bool {
    let loadouts = row.loadouts.as_ref().expect("the frozen loadouts");
    if row.players.0 == profile_id { loadouts.0.automated } else { loadouts.1.automated }
}

/// Records `match_id`'s result, `winner` (an account) winning by concession; `token` is the bot token that
/// drove `token_owner`'s seat, whose clean conduct lands with it.
async fn finish(app: &Arc<App>, match_id: &str, winner: &str, token: Option<(&str, &str)>) {
    let row = match_of(app, match_id).await;
    let seat = |at: usize| MatchSeat {
        profile_id: [&row.players.0, &row.players.1][at].clone(),
        player: [jackioh_engine::PlayerId::P1, jackioh_engine::PlayerId::P2][at],
        deck: [&row.decks.0, &row.decks.1][at].clone(),
        portrait: None,
        deck_slots: None,
    };
    let winner_seat = if row.players.0 == winner { Winner::P1 } else { Winner::P2 };
    let at = now_ms();
    let conduct: Vec<BotConductRow> = token
        .map(|(token_id, owner_id)| BotConductRow {
            match_id: match_id.to_string(),
            seat: if row.players.0 == owner_id {
                jackioh_engine::PlayerId::P1
            } else {
                jackioh_engine::PlayerId::P2
            },
            token_id: token_id.to_string(),
            refused: 0,
            too_fast: 0,
            expired: 0,
            malformed: 0,
            recorded_at: at,
            actions_sent: 40,
            turns: 10,
            clock_turns: 0,
            idle_turns: 0,
            ending: Some(if owner_id == winner { GameEnding::Win } else { GameEnding::Loss }),
            ended_turn: Some(20),
            vs_person: true,
            objected: false,
        })
        .into_iter()
        .collect();
    record_result(
        app,
        RecordResultInput {
            match_id: match_id.to_string(),
            seats: (seat(0), seat(1)),
            outcome: TerminalOutcome { winner: winner_seat, reason: GameOverReason::Concede },
            turns: 20,
            at,
            last_boards: Some((board(ENDED_CARDS[0]), board(ENDED_CARDS[1]))),
            final_hash: None,
            conduct,
        },
    )
    .await
    .expect("the result is written");
    app.matches.stop(match_id).await;
}

fn forbidden(status: u16, body: &Value) -> bool {
    status == 403 && body["error"]["code"] == json!("bot_forbidden")
}

/// A ranked All Random game between an admitted token and a person, started through both queues.
async fn ranked_game(app: &Arc<App>) -> (Bot, Account, String) {
    let bot = bot_of(app, account(app, 2, "Owner").await).await;
    admit(app, &bot).await;
    let rival = person(app, 3, "Rival").await;
    let (status, body) = bot_queue(app, &bot, "ranked").await;
    assert_eq!((status, body["status"].as_str()), (200, Some("open")), "{body}");
    let (status, body) = person_queue(app, &rival, true).await;
    assert_eq!(status, 200, "{body}");
    let match_id = in_match(app, &rival.id).await.expect("the person is seated");
    (bot, rival, match_id)
}

#[tokio::test]
async fn r7862000_a_token_below_the_entry_bar_is_refused_both_queues_and_one_above_it_is_seated() {
    let (app, _) = bot_app().await;
    let bot = bot_of(&app, account(&app, 2, "Owner").await).await;
    for queue in ["ranked", "casual"] {
        let (status, body) = bot_queue(&app, &bot, queue).await;
        assert!(forbidden(status, &body), "probation, {queue}: {status} {body}");
    }
    set_standing(&app, &bot.token_id, BotStanding::Good).await;
    set_arena(&app, &bot, BOT_HUMAN_QUEUE_MIN_ARENA_GAMES - 1, BOT_HUMAN_QUEUE_MIN_RATING + 200.0).await;
    for queue in ["ranked", "casual"] {
        let (status, body) = bot_queue(&app, &bot, queue).await;
        assert!(forbidden(status, &body), "too few games, {queue}: {status} {body}");
    }
    set_arena(&app, &bot, BOT_HUMAN_QUEUE_MIN_ARENA_GAMES, BOT_HUMAN_QUEUE_MIN_RATING - 1.0).await;
    for queue in ["ranked", "casual"] {
        let (status, body) = bot_queue(&app, &bot, queue).await;
        assert!(forbidden(status, &body), "too low a rating, {queue}: {status} {body}");
    }
    set_arena(&app, &bot, BOT_HUMAN_QUEUE_MIN_ARENA_GAMES, BOT_HUMAN_QUEUE_MIN_RATING).await;
    let (status, body) = bot_queue(&app, &bot, "ranked").await;
    assert_eq!(
        (status, body["status"].as_str(), body["queue"].as_str()),
        (200, Some("open"), Some("ranked"))
    );

    // A person's ranked ticket meets it: a ranked match, the account's seat automated and bound to the token.
    let rival = person(&app, 3, "Rival").await;
    let (status, body) = person_queue(&app, &rival, true).await;
    assert_eq!(status, 200, "{body}");
    let match_id = in_match(&app, &rival.id).await.expect("paired");
    assert_eq!(in_match(&app, &bot.owner.id).await.as_ref(), Some(&match_id), "the account's seat");
    let row = match_of(&app, &match_id).await;
    assert_eq!(row.ranked, Some(true));
    assert!(automated(&row, &bot.owner.id) && !automated(&row, &rival.id));
    let ticket = bot_get(&app, &bot, "/api/bot/v1/queue").await;
    assert_eq!(
        (ticket["status"].as_str(), ticket["matchId"].as_str()),
        (Some("matched"), Some(match_id.as_str()))
    );
    let found = bot_get(&app, &bot, "/api/bot/v1/match").await;
    assert_eq!(found["matchId"].as_str(), Some(match_id.as_str()), "{found}");
    let bound = q!(app, bot_people_seats_of_match(&match_id));
    assert_eq!(bound.len(), 1);
    assert_eq!((bound[0].token_id.as_str(), bound[0].kind), (bot.token_id.as_str(), PeopleSeatKind::Ranked));
}

/// A token's two queues play the whole of Jlore Jlards, as a person's do.
#[tokio::test]
async fn r10807001_a_tokens_queues_take_level_4_alone() {
    let (app, owner) = bot_app().await;
    let bot = bot_of(&app, owner).await;
    admit(&app, &bot).await;
    for queue in ["ranked", "casual"] {
        let path = format!("/api/bot/v1/{queue}/queue");
        for complexity in [1, 2, 3] {
            let asked = json!({ "mode": "jlards", "complexity": complexity });
            let (status, _, body) = bot_call(&app, "POST", &path, &bot.token, asked, None).await;
            assert_eq!(status, 400, "{queue}, level {complexity}: {body}");
        }
        assert!(q!(app, tickets_list_open()).is_empty(), "{queue}: a refused ticket is not queued");
        let asked = json!({ "mode": "jlards", "complexity": 4 });
        let (status, _, body) = bot_call(&app, "POST", &path, &bot.token, asked, None).await;
        assert_eq!((status, &body["status"]), (200, &json!("open")), "{queue}: {body}");
        let (status, _, body) = bot_call(&app, "DELETE", &path, &bot.token, Value::Null, None).await;
        assert_eq!(status, 200, "{queue}: {body}");
    }
}

#[tokio::test]
async fn r7862001_a_token_never_meets_a_ticket_of_its_ip_cluster_in_ranked_and_two_bots_may_meet() {
    let (app, _) = bot_app().await;
    let a = bot_of(&app, account(&app, 2, "Ada").await).await;
    let b = bot_of(&app, account(&app, 3, "Bea").await).await;
    admit(&app, &a).await;
    admit(&app, &b).await;
    assert_eq!(bot_queue(&app, &a, "ranked").await.0, 200);
    assert_eq!(bot_queue(&app, &b, "ranked").await.0, 200);
    // Both tickets came from the test's one address: one cluster.
    assert_eq!(try_pair(&app).await.expect("a sweep").made, 0);

    // A person whose own token used that address is of the cluster too.
    let linked = bot_of(&app, person(&app, 4, "Linked").await).await;
    bot_get(&app, &linked, "/api/bot/v1/me").await;
    let (status, body) = person_queue(&app, &linked.owner, true).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(in_match(&app, &linked.owner.id).await, None, "a linked person waits");

    // Apart, the two bots meet each other in ranked; the linked person still waits.
    relink(&app, &b.owner.id, "ip-b").await;
    assert_eq!(try_pair(&app).await.expect("a sweep").made, 1);
    let match_id = in_match(&app, &a.owner.id).await.expect("A is paired");
    assert_eq!(in_match(&app, &b.owner.id).await.as_ref(), Some(&match_id), "with B");
    let row = match_of(&app, &match_id).await;
    assert!(automated(&row, &a.owner.id) && automated(&row, &b.owner.id));
    assert_eq!(in_match(&app, &linked.owner.id).await, None);
}

/// Pairing reads every open ticket's owner's tokens in one query, and what it reads is what one query per
/// ticket did: each owner's tokens' last addresses and the ticket's own, sorted and without repeats.
#[tokio::test]
async fn people_tickets_read_every_owners_tokens_once_and_in_full() {
    let (app, _) = bot_app().await;
    let a = bot_of(&app, account(&app, 2, "Ada").await).await;
    let b = bot_of(&app, account(&app, 3, "Bea").await).await;
    let c = bot_of(&app, account(&app, 4, "Cy").await).await;
    let dee = person(&app, 5, "Dee").await;
    for bot in [&a, &b, &c] {
        admit(&app, bot).await;
    }
    mint_bot(&app, &a.owner, PEOPLE).await;
    opt_in(&app, &dee, true).await;
    for bot in [&a, &b, &c] {
        assert_eq!(bot_queue(&app, bot, "ranked").await.0, 200);
    }
    let (status, body) = person_queue(&app, &dee, false).await;
    assert_eq!(status, 200, "{body}");
    {
        let mut data = fake_lock(&app).await;
        let hashes = [(&a.owner.id, ["ip-a2", "ip-a1"].as_slice()), (&c.owner.id, ["ip-c"].as_slice())];
        for (owner, hashes) in hashes {
            let mut mine = data.tables.bot_tokens.iter_mut().filter(|token| &token.profile_id == owner);
            for hash in hashes {
                if let Some(token) = mine.next() {
                    token.last_ip_hash = Some((*hash).to_string());
                }
            }
        }
        for token in data.tables.bot_tokens.iter_mut().filter(|token| token.profile_id == b.owner.id) {
            token.last_ip_hash = None;
        }
    }

    let open = q!(app, tickets_list_open());
    assert_eq!(open.len(), 4, "{open:?}");
    let terms = q!(app, queue_terms_of(&open.iter().map(|ticket| ticket.id.clone()).collect::<Vec<_>>()));
    let calls = record_calls(&app).await;
    let read =
        jackioh_server::bot_api::people::people_tickets(&app, &open, &terms).await.expect("the tickets");
    let tokens_read = |name: &str| calls.lock().expect("the log").iter().filter(|call| *call == name).count();
    assert_eq!((tokens_read("botTokens.list"), tokens_read("botTokens.listOf")), (0, 1));

    let mut expected = indexmap::IndexMap::new();
    for ticket in &open {
        let held = terms.iter().find(|terms| terms.ticket_id == ticket.id);
        let mut ip_hashes: Vec<String> = q!(app, bot_tokens_list(&ticket.profile_id))
            .into_iter()
            .filter_map(|token| token.last_ip_hash)
            .chain(held.and_then(|terms| terms.ip_hash.clone()))
            .collect();
        ip_hashes.sort();
        ip_hashes.dedup();
        expected.insert(
            ticket.id.clone(),
            jackioh_shared::bot_people::PeopleTicket {
                owner_id: ticket.profile_id.clone(),
                token_id: held.and_then(|terms| terms.token_id.clone()),
                ip_hashes,
                ranked: held.is_none_or(|terms| terms.ranked),
                match_player_bots: ticket.profile_id == dee.id,
                visitor: false,
            },
        );
    }
    assert_eq!(read, expected);
    // Pinned by hand, so the expectation above is no copy of the code under test.
    let ticket_of = |owner: &str| read.values().find(|ticket| ticket.owner_id == owner).expect("a ticket");
    let ada = &ticket_of(&a.owner.id).ip_hashes;
    assert!(ada.contains(&"ip-a1".to_string()) && ada.contains(&"ip-a2".to_string()), "{ada:?}");
    assert!(ticket_of(&c.owner.id).ip_hashes.contains(&"ip-c".to_string()));
    assert!(!ticket_of(&b.owner.id).ip_hashes.contains(&"ip-c".to_string()));
    assert!(ticket_of(&dee.id).match_player_bots && !ticket_of(&a.owner.id).match_player_bots);
}

#[tokio::test]
async fn r7862002_an_account_holds_one_human_facing_ticket_or_game_and_r7862010_leaving_counts_as_churn() {
    let (app, _) = bot_app().await;
    let bot = bot_of(&app, account(&app, 2, "Owner").await).await;
    admit(&app, &bot).await;
    let same =
        Account { id: bot.owner.id.clone(), name: bot.owner.name.clone(), token: bot.owner.token.clone() };
    let second = bot_of(&app, same).await;
    admit(&app, &second).await;

    let (status, body) = bot_queue(&app, &bot, "casual").await;
    assert_eq!((status, body["status"].as_str()), (200, Some("open")), "{body}");
    // Its person and its other token are held out while it waits: a bot never meets its own owner.
    let (status, body) = person_queue(&app, &bot.owner, true).await;
    assert_eq!(status, 409, "its person: {body}");
    let (status, body) = bot_queue(&app, &second, "ranked").await;
    assert_eq!(status, 409, "its other token: {body}");

    // R7862010: leaving the other queue cancels nothing; leaving its own does, once, and counts.
    let (status, _, body) =
        bot_call(&app, "DELETE", "/api/bot/v1/ranked/queue", &bot.token, Value::Null, None).await;
    assert_eq!((status, body["status"].as_str()), (200, Some("open")), "{body}");
    let (status, _, body) =
        bot_call(&app, "DELETE", "/api/bot/v1/casual/queue", &bot.token, Value::Null, None).await;
    assert_eq!((status, body["status"].as_str()), (200, Some("cancelled")), "{body}");
    let (status, _, body) =
        bot_call(&app, "DELETE", "/api/bot/v1/casual/queue", &bot.token, Value::Null, None).await;
    assert_eq!((status, body["status"].as_str()), (200, Some("cancelled")), "a second leave changes nothing");
    let counted = app.bot_tally.take(&bot.token_id);
    assert_eq!(counted.iter().map(|row| row.queue_churn).sum::<i32>(), 1, "{counted:?}");

    // Its person's ticket holds the tokens out in turn, and a token's leave never touches it.
    let (status, body) = person_queue(&app, &bot.owner, true).await;
    assert_eq!(status, 200, "{body}");
    let (status, body) = bot_queue(&app, &bot, "ranked").await;
    assert_eq!(status, 409, "while its person waits: {body}");
    bot_call(&app, "DELETE", "/api/bot/v1/ranked/queue", &bot.token, Value::Null, None).await;
    let open = q!(app, tickets_open_for_profile(&bot.owner.id));
    assert!(open.is_some(), "the person's ticket stays");
}

#[tokio::test]
async fn r9565000_a_tokens_leave_that_loses_to_a_pairing_counts_no_churn() {
    let (app, _) = bot_app().await;
    let bot = bot_of(&app, account(&app, 2, "Owner").await).await;
    admit(&app, &bot).await;
    let (status, body) = bot_queue(&app, &bot, "casual").await;
    assert_eq!((status, body["status"].as_str()), (200, Some("open")), "{body}");
    fake_lock(&app).await.before_call = Some(Arc::new(|method: &str, tables: &mut FakeTables| {
        if method == "tickets.cancel" {
            for ticket in &mut tables.tickets {
                ticket.status = TicketStatus::Matched;
                ticket.match_id = Some("m-raced".to_string());
            }
        }
        CallOutcome::Proceed
    }));

    let (status, _, body) =
        bot_call(&app, "DELETE", "/api/bot/v1/casual/queue", &bot.token, Value::Null, None).await;
    fake_lock(&app).await.before_call = None;

    assert_eq!(status, 200, "{body}");
    assert_ne!(body["status"].as_str(), Some("cancelled"), "{body}");
    assert_eq!(token_ticket(&app, &bot).await, TicketStatus::Matched);
    let churn: i32 = app.bot_tally.take(&bot.token_id).iter().map(|row| row.queue_churn).sum();
    assert_eq!(churn, 0, "no churn is counted");
}

#[tokio::test]
async fn r7862003_a_person_with_match_player_bots_off_never_meets_a_bot_in_unranked() {
    let (app, _) = bot_app().await;
    let mut bots = Vec::new();
    for n in 0..4 {
        let bot = bot_of(&app, account(&app, 10 + n, &format!("Owner{n}")).await).await;
        admit(&app, &bot).await;
        bots.push(bot);
    }
    let mut off = Vec::new();
    for n in 0..6 {
        off.push(person(&app, 20 + n, &format!("Off{n}")).await);
    }
    let mut on = Vec::new();
    for n in 0..2 {
        let who = person(&app, 30 + n, &format!("On{n}")).await;
        opt_in(&app, &who, true).await;
        on.push(who);
    }
    opt_in(&app, &off[0], true).await;
    opt_in(&app, &off[0], false).await;

    // Interleaved, so each ticket finds both kinds waiting.
    for (n, off_person) in off.iter().enumerate() {
        if let Some(bot) = bots.get(n) {
            assert_eq!(bot_queue(&app, bot, "casual").await.0, 200);
            relink(&app, &bot.owner.id, &format!("ip-{n}")).await;
        }
        assert_eq!(person_queue(&app, off_person, false).await.0, 200);
        if let Some(who) = on.get(n) {
            assert_eq!(person_queue(&app, who, false).await.0, 200);
        }
    }
    try_pair(&app).await.expect("a sweep");

    let owners: Vec<&str> = bots.iter().map(|bot| bot.owner.id.as_str()).collect();
    let opted: Vec<&str> = on.iter().map(|who| who.id.as_str()).collect();
    let rows: Vec<MatchRow> = fake_lock(&app).await.tables.matches.clone();
    assert_eq!(
        rows.len(),
        6,
        "every ticket paired: {:?}",
        rows.iter().map(|row| &row.players).collect::<Vec<_>>()
    );
    for row in &rows {
        assert_eq!(row.ranked, Some(false), "the unranked queue's game");
        for (one, other) in [(&row.players.0, &row.players.1), (&row.players.1, &row.players.0)] {
            if owners.contains(&one.as_str()) {
                assert!(automated(row, one), "a token's seat");
                assert!(
                    owners.contains(&other.as_str()) || opted.contains(&other.as_str()),
                    "a bot met {other}, who never turned matchPlayerBots on"
                );
            } else {
                assert!(!automated(row, one), "a person's seat");
            }
        }
    }
    let met_bots = |who: &Account| {
        rows.iter().any(|row| {
            let other = if row.players.0 == who.id { &row.players.1 } else { &row.players.0 };
            (row.players.0 == who.id || row.players.1 == who.id) && owners.contains(&other.as_str())
        })
    };
    assert!(off.iter().all(|who| !met_bots(who)));
    assert!(on.iter().all(met_bots), "the opted in met bots");
}

#[tokio::test]
async fn r7862003_a_closed_unranked_queue_answers_unavailable() {
    let app = dark_app().await;
    let asker = person(&app, 2, "Asker").await;

    let (status, body) = person_queue(&app, &asker, false).await;
    assert_eq!(status, 503, "{body}");
    assert_eq!(body["error"]["code"], "unavailable", "{body}");
    assert_eq!(body["error"]["message"], "the unranked queue is not open", "{body}");
    assert!(q!(app, tickets_open_for_profile(&asker.id)).is_none(), "no ticket");

    // A malformed `ranked` is still the caller's mistake.
    let malformed = json!({ "mode": "random", "ranked": "no" });
    let (status, body) = api(&app, "POST", "/api/queue", &asker.token, malformed).await;
    assert_eq!(status, 400, "{body}");

    let (status, body) = person_queue(&app, &asker, true).await;
    assert_eq!(status, 200, "{body}");
    let other = person(&app, 3, "Other").await;
    api_expect(200, &app, "POST", "/api/queue", &other.token, json!({ "mode": "random" })).await;
}

#[tokio::test]
async fn r7862004_a_bots_ranked_game_moves_its_own_rating_never_its_owners_and_pays_its_account() {
    let (mut app, _) = bot_app().await;
    Arc::get_mut(&mut app).expect("one handle").economy_live = true;
    let (bot, rival, match_id) = ranked_game(&app).await;
    let owner_before = q!(app, profiles_get_by_id(&bot.owner.id)).expect("the owner");
    let rival_before = q!(app, profiles_get_by_id(&rival.id)).expect("the rival").random_rating;
    finish(&app, &match_id, &rival.id, Some((&bot.token_id, &bot.owner.id))).await;

    let rated: PeopleRatingRow =
        q!(app, bot_people_rating_get(&bot.token_id, Ladder::Random)).expect("the token's own rating");
    assert_eq!(rated.games, 1);
    assert!(rated.glicko.rating < BOT_HUMAN_QUEUE_MIN_RATING, "a loss moves it down: {rated:?}");
    let owner_after = q!(app, profiles_get_by_id(&bot.owner.id)).expect("the owner");
    assert_eq!(
        (owner_after.rating, owner_after.random_rating, owner_after.random_rating_deviation),
        (owner_before.rating, owner_before.random_rating, owner_before.random_rating_deviation),
        "the owner's ratings stay"
    );
    let season = season_id_of(jackioh_cards::catalog_version());
    assert_eq!(q!(app, ranked_rank(&season, &bot.owner.id, Ladder::Random)), None, "the owner has no row");
    let rival_after = q!(app, profiles_get_by_id(&rival.id)).expect("the rival").random_rating;
    assert!(rival_after > rival_before, "the person's moves as ever");
    let rank = bot_get(&app, &bot, "/api/bot/v1/ranked?ladder=random").await;
    assert_eq!((rank["games"].clone(), rank["losses"].clone()), (json!(1), json!(1)), "{rank}");
    assert_eq!(rank["tokenId"].as_str(), Some(bot.token_id.as_str()));

    let paid = q!(app, economy_ledger_get(&bot.owner.id)).jlore.iter().any(|grant| {
        grant.reason == JloreReason::Game && grant.reference.as_deref() == Some(match_id.as_str())
    });
    assert!(paid, "the account is paid for its bot's game");
}

/// R8804000: the mark the ranked queue freezes is the one the refusal reads, so the bot's owner cannot take
/// its seat in a rematch, and the person's offer waits for nobody.
#[tokio::test(start_paused = true)]
async fn r8804000_a_bot_s_owner_cannot_take_its_ranked_rematch() {
    let (app, _) = bot_app().await;
    let (bot, rival, match_id) = ranked_game(&app).await;
    finish(&app, &match_id, &rival.id, Some((&bot.token_id, &bot.owner.id))).await;
    let path = format!("/api/matches/{match_id}/rematch");
    for who in [&rival, &bot.owner] {
        let body = api_expect(409, &app, "POST", &path, &who.token, json!({ "stakes": 1 })).await;
        assert_eq!(body["error"]["code"], json!("automated_seat"), "{body}");
    }
    assert_eq!(rematch_offer_count(&app), 0);
    assert_eq!(in_match(&app, &rival.id).await, None);
    assert_eq!(in_match(&app, &bot.owner.id).await, None);
}

/// A placed season row on the Constructed ladder.
fn placed(profile_id: &str, ladder: i32) -> SeasonRank {
    let season = season_id_of(jackioh_cards::catalog_version());
    let mut rank = to_json(&fresh_rank(&season, profile_id, 0));
    let fields = json!({
        "games": RANK_PLACEMENT_GAMES,
        "wins": RANK_PLACEMENT_GAMES,
        "ladder": ladder,
        "floor": ladder / tier_bottom(1),
        "peakLadder": ladder,
    });
    for (key, value) in fields.as_object().expect("fields") {
        rank[key] = value.clone();
    }
    from(rank)
}

async fn place_person(app: &App, profile_id: &str, rating: f64, ladder: i32) {
    {
        let mut data = fake_lock(app).await;
        let profile =
            data.tables.profiles.iter_mut().find(|profile| profile.id == profile_id).expect("a profile");
        profile.rating = rating;
    }
    q!(app, ranked_put_rank(&placed(profile_id, ladder)));
}

async fn place_token(app: &App, bot: &Bot, rating: f64, ladder: i32) {
    q!(
        app,
        bot_people_rating_put(&PeopleRatingRow {
            token_id: bot.token_id.clone(),
            ladder: Ladder::Constructed,
            profile_id: bot.owner.id.clone(),
            glicko: Glicko { rating, ..ARENA_START },
            games: RANK_PLACEMENT_GAMES,
            updated_at: now_ms(),
        })
    );
    q!(
        app,
        bot_people_rank_put(&PeopleRankRow {
            rank: placed(&bot.token_id, ladder),
            profile_id: bot.owner.id.clone()
        })
    );
}

/// The leaderboard row of `profile_id`, wherever the body holds it.
fn row_of<'a>(body: &'a Value, profile_id: &str) -> Option<&'a Value> {
    match body {
        Value::Object(object) if object.get("profileId").and_then(Value::as_str) == Some(profile_id) => {
            Some(body)
        }
        Value::Object(object) => object.values().find_map(|value| row_of(value, profile_id)),
        Value::Array(items) => items.iter().find_map(|value| row_of(value, profile_id)),
        _ => None,
    }
}

#[tokio::test]
async fn r7862005_the_leaderboard_marks_a_token_automated_with_its_name_and_its_owners_username() {
    let (app, viewer) = bot_app().await;
    let bot = bot_of(&app, account(&app, 2, "Owner").await).await;
    let rival = person(&app, 3, "Rival").await;
    place_token(&app, &bot, 1_300.0, tier_bottom(1) + 3).await;
    place_person(&app, &rival.id, 1_200.0, tier_bottom(1) + 1).await;
    let body = to_json(&leaderboard(&app, &viewer.id, Ladder::Constructed).await.expect("the leaderboard"));
    let token_row = row_of(&body, &bot.token_id).unwrap_or_else(|| panic!("the token's row: {body}"));
    assert_eq!(token_row["automated"], json!(true), "{token_row}");
    assert_eq!(token_row["username"], json!("runner"), "the token's name");
    assert_eq!(token_row["ownerUsername"], json!(bot.owner.name));
    let person_row = row_of(&body, &rival.id).unwrap_or_else(|| panic!("the person's row: {body}"));
    assert!(
        person_row.get("automated").is_none() && person_row.get("ownerUsername").is_none(),
        "{person_row}"
    );
    assert!(row_of(&body, &bot.owner.id).is_none(), "the owner has no row of the token's");
}

#[tokio::test]
async fn r7862006_a_token_and_its_person_both_jlorious_reward_the_account_once() {
    let (mut app, _) = bot_app().await;
    Arc::get_mut(&mut app).expect("one handle").economy_live = true;
    let bot = bot_of(&app, account(&app, 2, "Owner").await).await;
    let rival = person(&app, 3, "Rival").await;
    let mythic = tier_bottom(4);
    // The owner's own row and its token's both sit in the top tier; the token's win leaves both Jlorious.
    place_person(&app, &bot.owner.id, 1_400.0, mythic + 1).await;
    place_token(&app, &bot, 1_450.0, mythic + 1).await;
    place_person(&app, &rival.id, 1_300.0, tier_bottom(1)).await;
    let input: RankedGameInput = from(json!({
        "id": "j-1",
        "kind": "match",
        "catalogVersion": "test-1",
        "sides": [
            { "kind": "player", "profileId": bot.token_id },
            { "kind": "player", "profileId": rival.id },
        ],
        "winnerSide": 0,
        "reason": "hero-death",
        "at": 1,
        "tokens": [{ "tokenId": bot.token_id, "ownerId": bot.owner.id }],
    }));
    for _ in 0..2 {
        let mut tx = app.db.begin(None).await.expect("begin");
        rate_ranked_game(&mut tx, &app, &input).await.expect("rated");
        tx.commit().await.expect("commit");
    }
    let backs = |profile_id: String| {
        let app = Arc::clone(&app);
        async move {
            q!(app, economy_ledger_get(&profile_id))
                .cosmetics
                .into_iter()
                .filter(|row| row.cosmetic_id == JLORIOUS_CARD_BACK)
                .map(|row| (row.reason, row.reference))
                .collect::<Vec<_>>()
        }
    };
    assert_eq!(backs(bot.owner.id.clone()).await, vec![(EconomyReason::Jlorious, Some("j-1".to_string()))]);
    assert!(backs(bot.token_id.clone()).await.is_empty(), "nothing is granted to a token");
    let season = season_id_of(jackioh_cards::catalog_version());
    let token_rank =
        q!(app, bot_people_rank_get(&season, Ladder::Constructed, &bot.token_id)).expect("its row");
    assert!(token_rank.rank.peak_jlorious.is_some(), "its own Jlorious peak: {token_rank:?}");
}

#[tokio::test]
async fn r7862007_report_bot_once_per_match_against_an_automated_seat_by_the_other_seat_and_rate_limited() {
    let (app, _) = bot_app().await;
    let (bot, rival, match_id) = ranked_game(&app).await;
    let report = |who: &Account, id: &str| {
        let (app, path, token) =
            (Arc::clone(&app), format!("/api/matches/{id}/report-bot"), who.token.clone());
        async move { api(&app, "POST", &path, &token, Value::Null).await }
    };
    let (status, body) = report(&rival, &match_id).await;
    assert_eq!(status, 403, "not before it ends: {body}");
    finish(&app, &match_id, &bot.owner.id, Some((&bot.token_id, &bot.owner.id))).await;

    let stranger = person(&app, 4, "Stranger").await;
    let (status, body) = report(&stranger, &match_id).await;
    assert_eq!(status, 403, "only a seat's person: {body}");
    let (status, body) = report(&bot.owner, &match_id).await;
    assert_eq!(status, 403, "never the bot's own seat: {body}");
    let (status, body) = report(&rival, &match_id).await;
    assert_eq!(status, 204, "{body}");
    // R7862007, R7860008: it counts in the complaint signal as a block does.
    let objected = fake_lock(&app)
        .await
        .tables
        .bot_conduct
        .iter()
        .filter(|row| row.match_id == match_id)
        .all(|row| row.objected);
    assert!(objected, "the token's game is marked objected");
    let (status, body) = report(&rival, &match_id).await;
    assert_eq!(status, 409, "once per match: {body}");

    let other = person(&app, 5, "Other").await;
    let (status, _) = person_queue(&app, &stranger, true).await;
    assert_eq!(status, 200);
    let (status, _) = person_queue(&app, &other, true).await;
    assert_eq!(status, 200);
    let people_match = in_match(&app, &stranger.id).await.expect("paired");
    finish(&app, &people_match, &other.id, None).await;
    let (status, body) = report(&stranger, &people_match).await;
    assert_eq!(status, 403, "{body}");
    let (status, body) = report(&other, &people_match).await;
    assert_eq!(status, 403, "{body}");

    // Every attempt counts toward the account's hour.
    let used_by_rival = 3;
    for _ in used_by_rival..BOT_REPORTS_PER_HOUR {
        let (status, _) = report(&rival, &match_id).await;
        assert_eq!(status, 409);
    }
    let (status, body) = report(&rival, &match_id).await;
    assert_eq!(status, 429, "{body}");
}

#[tokio::test]
async fn r7862008_a_tokens_challenge_reaches_only_a_friend_and_shows_as_from_a_bot() {
    let (app, _) = bot_app().await;
    let bot = bot_of(&app, account(&app, 2, "Owner").await).await;
    let friend = person(&app, 3, "Friend").await;
    let stranger = person(&app, 4, "Stranger").await;
    befriend(&app, &bot.owner, &friend).await;
    for who in [&bot.owner, &friend, &stranger] {
        let (status, body) = api(&app, "POST", "/api/presence", &who.token, Value::Null).await;
        assert_eq!(status, 204, "{body}");
    }
    let challenge = |to: &Account, mode: &str| json!({ "friendId": to.id, "mode": mode });
    let (status, _, body) =
        bot_call(&app, "POST", "/api/bot/v1/challenges", &bot.token, challenge(&friend, "random"), None)
            .await;
    assert!(forbidden(status, &body), "below the entry bar: {status} {body}");
    admit(&app, &bot).await;
    let (status, _, body) =
        bot_call(&app, "POST", "/api/bot/v1/challenges", &bot.token, challenge(&stranger, "random"), None)
            .await;
    assert_eq!(status, 404, "not a friend: {body}");
    let (status, _, body) =
        bot_call(&app, "POST", "/api/bot/v1/challenges", &bot.token, challenge(&friend, "bo3"), None).await;
    assert_eq!(status, 400, "one game only: {body}");
    let (status, _, body) =
        bot_call(&app, "POST", "/api/bot/v1/challenges", &bot.token, challenge(&friend, "random"), None)
            .await;
    assert_eq!(status, 201, "{body}");
    let code = body["roomCode"].as_str().expect("a room code").to_string();

    let badge = json!({ "tokenName": "runner", "ownerUsername": bot.owner.name });
    let (_, theirs) = api(&app, "GET", "/api/social", &friend.token, Value::Null).await;
    assert_eq!(theirs["incoming"][0]["fromBot"], badge, "{theirs}");
    let (_, mine) = api(&app, "GET", "/api/social", &bot.owner.token, Value::Null).await;
    assert_eq!(mine["outgoing"][0]["fromBot"], badge, "{mine}");

    let (status, body) =
        api(&app, "POST", "/api/challenges", &friend.token, challenge(&bot.owner, "random")).await;
    assert_eq!(status, 201, "{body}");
    let (_, mine) = api(&app, "GET", "/api/social", &bot.owner.token, Value::Null).await;
    assert!(mine["incoming"][0].get("fromBot").is_none(), "{mine}");

    let (status, body) =
        api(&app, "POST", &format!("/api/rooms/{code}/join"), &friend.token, json!({ "mode": "random" }))
            .await;
    assert_eq!(status, 200, "{body}");
    let match_id = in_match(&app, &friend.id).await.expect("the friend is seated");
    let row = match_of(&app, &match_id).await;
    assert_eq!(row.ranked, Some(false));
    assert!(automated(&row, &bot.owner.id) && !automated(&row, &friend.id));
    let bound = q!(app, bot_people_seats_of_match(&match_id));
    assert_eq!(bound.len(), 1);
    assert_eq!(
        (bound[0].token_id.as_str(), bound[0].kind),
        (bot.token_id.as_str(), PeopleSeatKind::Challenge)
    );
    let found = bot_get(&app, &bot, "/api/bot/v1/match").await;
    assert_eq!(found["matchId"].as_str(), Some(match_id.as_str()), "{found}");
}

// ---- R9208000: a token's challenge its token can no longer play ----

/// `bot`'s open challenge to a friend of its owner, both accounts online and the token admitted.
struct Sent {
    bot: Bot,
    friend: Account,
    challenge_id: String,
    code: String,
}

async fn token_challenge(app: &Arc<App>) -> Sent {
    let bot = bot_of(app, account(app, 2, "Owner").await).await;
    let friend = person(app, 3, "Friend").await;
    befriend(app, &bot.owner, &friend).await;
    for who in [&bot.owner, &friend] {
        let (status, body) = api(app, "POST", "/api/presence", &who.token, Value::Null).await;
        assert_eq!(status, 204, "{body}");
    }
    admit(app, &bot).await;
    let asked = json!({ "friendId": friend.id, "mode": "random" });
    let (status, _, body) = bot_call(app, "POST", "/api/bot/v1/challenges", &bot.token, asked, None).await;
    assert_eq!(status, 201, "{body}");
    let challenge_id = body["challengeId"].as_str().expect("a challenge id").to_string();
    let code = body["roomCode"].as_str().expect("a room code").to_string();
    Sent { bot, friend, challenge_id, code }
}

async fn join_room(app: &Arc<App>, who: &Account, code: &str) -> (u16, Value) {
    let path = format!("/api/rooms/{code}/join");
    api(app, "POST", &path, &who.token, json!({ "mode": "random" })).await
}

async fn social(app: &Arc<App>, who: &Account) -> Value {
    let (status, body) = api(app, "GET", "/api/social", &who.token, Value::Null).await;
    assert_eq!(status, 200, "{body}");
    body
}

async fn challenge_state(app: &App, challenge_id: &str) -> ChallengeState {
    q!(app, challenges_get(challenge_id)).expect("the challenge").state
}

/// The friend joins: an unknown code's answer, nobody seated, and the challenge closed with its room.
async fn assert_join_closes(app: &Arc<App>, sent: &Sent, when: &str) {
    let unknown = join_room(app, &sent.friend, "ZZZZZZ").await;
    assert_eq!(unknown.0, 404, "{when}: {}", unknown.1);
    assert_eq!(join_room(app, &sent.friend, &sent.code).await, unknown, "{when}");
    assert!(fake_lock(app).await.tables.matches.is_empty(), "{when}: no match starts");
    assert_eq!(in_match(app, &sent.friend.id).await, None, "{when}");
    assert_eq!(in_match(app, &sent.bot.owner.id).await, None, "{when}");
    assert_eq!(challenge_state(app, &sent.challenge_id).await, ChallengeState::Canceled, "{when}");
    assert_eq!(q!(app, rooms_get(&sent.code)), None, "{when}: its room is free");
}

#[tokio::test]
async fn r9208000_a_revoked_tokens_challenge_is_refused_and_closed_when_its_friend_joins() {
    let (app, _) = bot_app().await;
    let (logs, _guard) = JsonLogs::record();
    let sent = token_challenge(&app).await;
    lose(&app, &sent.bot, Lost::Revoked).await;
    assert_join_closes(&app, &sent, "revoked").await;
    assert_eq!(logs.count("challenge.closed"), 1, "{:?}", logs.entries());

    let again = json!({ "friendId": sent.friend.id, "mode": "random" });
    let (status, body) = api(&app, "POST", "/api/challenges", &sent.bot.owner.token, again).await;
    assert_eq!(status, 201, "{body}");
}

#[tokio::test]
async fn r9208000_an_expired_or_refused_standing_closes_it_too() {
    for lost in [
        Lost::Expired,
        Lost::Standing(BotStanding::Probation),
        Lost::Standing(BotStanding::Throttled),
        Lost::Standing(BotStanding::Suspended),
        Lost::Standing(BotStanding::Disabled),
    ] {
        let (app, _) = bot_app().await;
        let sent = token_challenge(&app).await;
        lose(&app, &sent.bot, lost).await;
        assert_join_closes(&app, &sent, &format!("{lost:?}")).await;
    }
}

#[tokio::test]
async fn r9208000_a_good_or_watch_tokens_challenge_still_starts_its_game() {
    for standing in [BotStanding::Good, BotStanding::Watch] {
        let (app, _) = bot_app().await;
        let sent = token_challenge(&app).await;
        set_standing(&app, &sent.bot.token_id, standing).await;
        assert_eq!(social(&app, &sent.friend).await["incoming"].as_array().map(Vec::len), Some(1));
        let (status, body) = join_room(&app, &sent.friend, &sent.code).await;
        assert_eq!(status, 200, "{standing:?}: {body}");
        let match_id = in_match(&app, &sent.friend.id).await.expect("the friend is seated");
        let bound = q!(app, bot_people_seats_of_match(&match_id));
        assert_eq!(
            bound.iter().map(|row| row.token_id.as_str()).collect::<Vec<_>>(),
            vec![sent.bot.token_id.as_str()],
            "{standing:?}"
        );
    }
}

#[tokio::test]
async fn r9208000_only_the_challenges_own_token_decides() {
    let (app, _) = bot_app().await;
    let sent = token_challenge(&app).await;
    let same = Account {
        id: sent.bot.owner.id.clone(),
        name: sent.bot.owner.name.clone(),
        token: sent.bot.owner.token.clone(),
    };
    let idle = bot_of(&app, same).await;
    lose(&app, &idle, Lost::Revoked).await;

    assert_eq!(social(&app, &sent.friend).await["incoming"].as_array().map(Vec::len), Some(1));
    let (status, body) = join_room(&app, &sent.friend, &sent.code).await;
    assert_eq!(status, 200, "another token's revocation costs nothing: {body}");
}

#[tokio::test]
async fn r9208000_the_friends_list_drops_it_and_the_owners_keeps_it() {
    let (app, _) = bot_app().await;
    let sent = token_challenge(&app).await;
    lose(&app, &sent.bot, Lost::Revoked).await;

    let theirs = social(&app, &sent.friend).await;
    assert_eq!(theirs["incoming"], json!([]), "{theirs}");
    let mine = social(&app, &sent.bot.owner).await;
    assert_eq!(mine["outgoing"][0]["challengeId"], json!(sent.challenge_id), "{mine}");
    assert_eq!(mine["outgoing"][0]["fromBot"]["tokenName"], json!("runner"), "{mine}");
    assert_eq!(challenge_state(&app, &sent.challenge_id).await, ChallengeState::Open);
    let path = format!("/api/challenges/{}", sent.challenge_id);
    let (status, body) = api(&app, "DELETE", &path, &sent.bot.owner.token, Value::Null).await;
    assert_eq!(status, 204, "{body}");
}

#[tokio::test]
async fn r9208000_a_strangers_join_or_a_code_lookup_closes_nothing() {
    let (app, _) = bot_app().await;
    let sent = token_challenge(&app).await;
    let stranger = person(&app, 4, "Stranger").await;
    lose(&app, &sent.bot, Lost::Revoked).await;

    let (status, body) = join_room(&app, &stranger, &sent.code).await;
    assert_eq!(status, 404, "{body}");
    let lookup = format!("/api/lobbies/{}", sent.code);
    let (status, body) = api(&app, "GET", &lookup, &sent.friend.token, Value::Null).await;
    assert_eq!(status, 404, "{body}");
    assert_eq!(challenge_state(&app, &sent.challenge_id).await, ChallengeState::Open);
    assert!(q!(app, rooms_get(&sent.code)).is_some(), "its room stays");
}

#[tokio::test]
async fn r9208000_with_the_bot_api_off_a_tokens_challenge_starts_nothing() {
    let (mut app, _) = bot_app().await;
    let bot = bot_of(&app, account(&app, 2, "Owner").await).await;
    admit(&app, &bot).await;
    let friend = person(&app, 3, "Friend").await;
    let other = person(&app, 4, "Other").await;
    befriend(&app, &bot.owner, &friend).await;
    befriend(&app, &bot.owner, &other).await;
    // Off before any challenge: one made leaves a timer holding the app.
    Arc::get_mut(&mut app).expect("one handle").bot_api_live = false;
    for who in [&bot.owner, &friend, &other] {
        let (status, body) = api(&app, "POST", "/api/presence", &who.token, Value::Null).await;
        assert_eq!(status, 204, "{body}");
    }
    // The facade answers nothing now, so the token's challenge is its row written by hand.
    let asked = json!({ "friendId": friend.id, "mode": "random" });
    let (status, body) = api(&app, "POST", "/api/challenges", &bot.owner.token, asked).await;
    assert_eq!(status, 201, "{body}");
    let challenge_id = body["challengeId"].as_str().expect("a challenge id").to_string();
    let code = body["roomCode"].as_str().expect("a room code").to_string();
    q!(
        app,
        bot_challenges_insert(&BotChallengeRow {
            challenge_id: challenge_id.clone(),
            token_id: bot.token_id.clone(),
            created_at: now_ms(),
        })
    );
    let sent = Sent { bot, friend, challenge_id, code };

    let theirs = social(&app, &sent.friend).await;
    assert_eq!(theirs["incoming"], json!([]), "{theirs}");
    assert_join_closes(&app, &sent, "the Bot API is off").await;

    let asked = json!({ "friendId": other.id, "mode": "random" });
    let (status, body) = api(&app, "POST", "/api/challenges", &sent.bot.owner.token, asked).await;
    assert_eq!(status, 201, "{body}");
    let (status, body) = join_room(&app, &other, body["roomCode"].as_str().expect("a room code")).await;
    assert_eq!(status, 200, "{body}");
    assert!(in_match(&app, &other.id).await.is_some());
}

#[tokio::test]
async fn the_social_list_reads_challenge_owners_tokens_once_and_badges_each() {
    let (app, _) = bot_app().await;
    let ada = bot_of(&app, account(&app, 2, "Ada").await).await;
    let bea = bot_of(&app, account(&app, 3, "Bea").await).await;
    let friend = person(&app, 4, "Friend").await;
    for bot in [&ada, &bea] {
        befriend(&app, &bot.owner, &friend).await;
        admit(&app, bot).await;
        let (status, body) = api(&app, "POST", "/api/presence", &bot.owner.token, Value::Null).await;
        assert_eq!(status, 204, "{body}");
    }
    let (status, body) = api(&app, "POST", "/api/presence", &friend.token, Value::Null).await;
    assert_eq!(status, 204, "{body}");
    for bot in [&ada, &bea] {
        let body = json!({ "friendId": friend.id, "mode": "random" });
        let (status, _, answer) =
            bot_call(&app, "POST", "/api/bot/v1/challenges", &bot.token, body, None).await;
        assert_eq!(status, 201, "{answer}");
    }

    let calls = record_calls(&app).await;
    let (status, social) = api(&app, "GET", "/api/social", &friend.token, Value::Null).await;
    assert_eq!(status, 200, "{social}");
    let count = |name: &str| calls.lock().expect("the log").iter().filter(|call| *call == name).count();
    assert_eq!((count("botTokens.list"), count("botTokens.listOf")), (0, 1));
    let mut badges: Vec<(String, String, String)> = social["incoming"]
        .as_array()
        .expect("the incoming list")
        .iter()
        .map(|row| {
            (
                row["from"]["username"].as_str().unwrap_or_default().to_string(),
                row["fromBot"]["tokenName"].as_str().unwrap_or_default().to_string(),
                row["fromBot"]["ownerUsername"].as_str().unwrap_or_default().to_string(),
            )
        })
        .collect();
    badges.sort();
    let expected =
        [&ada, &bea].map(|bot| (bot.owner.name.clone(), "runner".to_string(), bot.owner.name.clone()));
    assert_eq!(badges, expected.to_vec(), "{social}");
}

/// A saved Conquest trio of `profile_id`: three legal decks sharing no card.
pub(super) async fn save_trio(app: &App, profile_id: &str, n: u32) -> String {
    jackioh_cards::register_all();
    let size = usize::try_from(jackioh_engine::config::DECK_SIZE).expect("a deck size");
    let pool: Vec<String> = jackioh_cards::CATALOG
        .values()
        .filter(|def| !def.token && jackioh_engine::set_ships(def.set))
        .map(|def| def.id.clone())
        .collect();
    let now = now_ms();
    let mut deck_ids = Vec::new();
    for slot in 0..3_u32 {
        let deck_id = uuid(7_862_100 + n * 10 + slot);
        let at = usize::try_from(slot).expect("a slot") * size;
        q!(
            app,
            decks_upsert(
                &from(json!({
                    "id": deck_id,
                    "profileId": profile_id,
                    "name": format!("Conquest {slot}"),
                    "cards": pool[at..at + size],
                    "portrait": null,
                    "catalogVersion": app.catalog.version,
                    "createdAt": now,
                    "updatedAt": now,
                })),
                MAX_SAVED_DECKS as i64,
            )
        );
        deck_ids.push(deck_id);
    }
    let trio_id = uuid(7_862_100 + n * 10 + 9);
    q!(
        app,
        trios_upsert(
            &from(json!({
                "id": trio_id,
                "profileId": profile_id,
                "name": "Conquest",
                "deckIds": deck_ids,
                "createdAt": now,
                "updatedAt": now,
            })),
            MAX_SAVED_TRIOS as i64,
        )
    );
    trio_id
}

/// A ranked Conquest series between an admitted token and a person, started through both queues.
async fn conquest(app: &Arc<App>) -> (Bot, Account, String) {
    let bot = bot_of(app, account(app, 2, "Owner").await).await;
    admit(app, &bot).await;
    let rival = person(app, 3, "Rival").await;
    let bot_trio = save_trio(app, &bot.owner.id, 1).await;
    let rival_trio = save_trio(app, &rival.id, 2).await;
    let (status, _, body) = bot_call(
        app,
        "POST",
        "/api/bot/v1/ranked/queue",
        &bot.token,
        json!({ "mode": "bo3", "trioId": bot_trio }),
        None,
    )
    .await;
    assert_eq!((status, body["status"].as_str()), (200, Some("open")), "{body}");
    let (status, body) =
        api(app, "POST", "/api/queue", &rival.token, json!({ "mode": "bo3", "trioId": rival_trio })).await;
    assert_eq!(status, 200, "{body}");
    let found = bot_get(app, &bot, "/api/bot/v1/match").await;
    let series_id = found["seriesId"].as_str().unwrap_or_else(|| panic!("a series: {found}")).to_string();
    (bot, rival, series_id)
}

#[tokio::test]
async fn r7862004_a_tokens_ranked_conquest_series_rates_the_token_and_the_person_never_its_owner() {
    let (app, _) = bot_app().await;
    // The pairing made a ranked series whose owner's side the token drives, every game of it.
    let (bot, rival, series_id) = conquest(&app).await;
    let owner_before = q!(app, profiles_get_by_id(&bot.owner.id)).expect("the owner");
    let rival_before = q!(app, profiles_get_by_id(&rival.id)).expect("the rival").rating;
    let bound = q!(app, bot_people_seats_of_series(&series_id));
    assert_eq!(bound.len(), 1, "{bound:?}");
    assert_eq!(
        (bound[0].profile_id.as_str(), bound[0].kind),
        (bot.owner.id.as_str(), PeopleSeatKind::Ranked)
    );
    let view = bot_get(&app, &bot, &format!("/api/bot/v1/series/{series_id}")).await;
    assert_eq!(view["ranked"], json!(true), "{view}");

    let (status, body) =
        api(&app, "POST", &format!("/api/series/{series_id}/forfeit"), &rival.token, Value::Null).await;
    assert_eq!(status, 200, "{body}");

    let rated: PeopleRatingRow =
        q!(app, bot_people_rating_get(&bot.token_id, Ladder::Constructed)).expect("the token's own rating");
    assert_eq!(rated.games, 1, "{rated:?}");
    assert!(rated.glicko.rating > BOT_HUMAN_QUEUE_MIN_RATING, "a series win moves it up: {rated:?}");
    let season = season_id_of(jackioh_cards::catalog_version());
    let token_rank =
        q!(app, bot_people_rank_get(&season, Ladder::Constructed, &bot.token_id)).expect("its row");
    assert_eq!((token_rank.rank.games, token_rank.rank.wins), (1, 1), "{token_rank:?}");
    let owner_after = q!(app, profiles_get_by_id(&bot.owner.id)).expect("the owner");
    assert_eq!(
        (owner_after.rating, owner_after.rating_deviation),
        (owner_before.rating, owner_before.rating_deviation),
        "the owner's Conquest rating stays"
    );
    assert_eq!(
        q!(app, ranked_rank(&season, &bot.owner.id, Ladder::Constructed)),
        None,
        "the owner has no row"
    );
    let rival_after = q!(app, profiles_get_by_id(&rival.id)).expect("the rival").rating;
    assert!(
        rival_after < rival_before,
        "the person's moves as for any series: {rival_before} to {rival_after}"
    );
    let rival_rank = q!(app, ranked_rank(&season, &rival.id, Ladder::Constructed)).expect("the person's row");
    assert_eq!((rival_rank.games, rival_rank.losses), (1, 1));
}

// #8870, state 40 (BS7): a Conquest game's binding is its series', in play and after it ends, so its person
// can report the bot (R7862007) and its token still holds the seat (R7862009).
#[tokio::test]
async fn r7862007_report_bot_reaches_a_finished_conquest_game() {
    let (app, _) = bot_app().await;
    let (bot, rival, series_id) = conquest(&app).await;
    let pick = json!({ "slot": 0 });
    let (status, body) =
        api(&app, "POST", &format!("/api/series/{series_id}/pick"), &rival.token, pick.clone()).await;
    assert_eq!(status, 200, "{body}");
    let path = format!("/api/bot/v1/series/{series_id}/pick");
    let (status, _, body) = bot_call(&app, "POST", &path, &bot.token, pick, None).await;
    assert_eq!(status, 200, "{body}");
    let game = in_match(&app, &rival.id).await.expect("the first game");
    let bound = |app: Arc<App>, game: String, owner: String| async move {
        seat_binding(&app, &game, &owner).await.expect("the binding").map(|row| row.token_id)
    };
    let token = Some(bot.token_id.clone());
    assert_eq!(bound(Arc::clone(&app), game.clone(), bot.owner.id.clone()).await, token, "in play");

    finish(&app, &game, &bot.owner.id, Some((&bot.token_id, &bot.owner.id))).await;
    assert_eq!(bound(Arc::clone(&app), game.clone(), bot.owner.id.clone()).await, token, "after it ends");
    let report = format!("/api/matches/{game}/report-bot");
    let (status, body) = api(&app, "POST", &report, &rival.token, Value::Null).await;
    assert_eq!(status, 204, "{body}");
    let (status, body) = api(&app, "POST", &report, &bot.owner.token, Value::Null).await;
    assert_eq!(status, 403, "never the bot's own seat: {body}");
}

// #8870, state 28 (AB22): what the live-game banner of a token's owner reads (R8982000: its bot, and no game), and
// what the series' own forfeit, which R8982000 leaves alone, still does for its owner.
#[tokio::test]
async fn the_owner_of_a_playing_token_is_named_no_game_and_may_still_forfeit_its_series() {
    let (app, _) = bot_app().await;
    let (bot, _, _) = ranked_game(&app).await;
    assert_bot_plays(&app, &bot, "ranked").await;

    let (app, _) = bot_app().await;
    let (bot, _, series_id) = conquest(&app).await;
    assert_bot_plays(&app, &bot, "between games").await;
    let path = format!("/api/series/{series_id}/forfeit");
    let (status, body) = api(&app, "POST", &path, &bot.owner.token, Value::Null).await;
    assert_eq!(status, 200, "{body}");
    let rated =
        q!(app, bot_people_rating_get(&bot.token_id, Ladder::Constructed)).expect("the token's rating");
    assert!(rated.glicko.rating < BOT_HUMAN_QUEUE_MIN_RATING, "the token lost the series: {rated:?}");
}

// ---- R8774000: a queued token that can no longer play ----

/// What can happen to a queued token that makes its seat refuse a game against a person.
#[derive(Clone, Copy, Debug)]
enum Lost {
    Revoked,
    Expired,
    Standing(BotStanding),
}

async fn lose(app: &Arc<App>, bot: &Bot, lost: Lost) {
    match lost {
        Lost::Revoked => {
            let path = format!("/api/account/bots/{}", bot.token_id);
            let (status, body) = api(app, "DELETE", &path, &bot.owner.token, Value::Null).await;
            assert!(status < 300, "revoke: {status} {body}");
        }
        Lost::Expired => {
            let mut data = fake_lock(app).await;
            let token = data.tables.bot_tokens.iter_mut().find(|token| token.id == bot.token_id);
            token.expect("the token").expires_at = now_ms() - 1;
        }
        Lost::Standing(standing) => set_standing(app, &bot.token_id, standing).await,
    }
}

/// The status of the newest ticket `bot`'s token queued, read from the store: a revoked or expired token
/// reads nothing itself.
async fn token_ticket(app: &App, bot: &Bot) -> TicketStatus {
    let terms = q!(app, queue_terms_latest_for_token(&bot.token_id)).expect("the token's terms");
    q!(app, tickets_get(&terms.ticket_id)).expect("the token's ticket").status
}

async fn waits(app: &App, profile_id: &str) -> bool {
    q!(app, tickets_open_for_profile(profile_id)).is_some()
}

/// An admitted token waiting alone in `queue`.
async fn waiting_bot(app: &Arc<App>, n: u32, queue: &str) -> Bot {
    let bot = bot_of(app, account(app, n, "Owner").await).await;
    admit(app, &bot).await;
    let (status, body) = bot_queue(app, &bot, queue).await;
    assert_eq!((status, body["status"].as_str()), (200, Some("open")), "{body}");
    bot
}

/// `who` queues where `bot` waits: no match starts, the token's ticket is cancelled and the person's stays.
async fn assert_dropped(app: &Arc<App>, bot: &Bot, who: &Account, ranked: bool, lost: Lost) {
    let (status, body) = person_queue(app, who, ranked).await;
    assert_eq!(status, 200, "{lost:?}: {body}");
    assert!(fake_lock(app).await.tables.matches.is_empty(), "{lost:?}: no match starts");
    assert_eq!(in_match(app, &who.id).await, None, "{lost:?}");
    assert_eq!(token_ticket(app, bot).await, TicketStatus::Canceled, "{lost:?}");
    assert!(waits(app, &who.id).await, "{lost:?}: the person still waits");
    assert_eq!(app.queue_presence.last_heard(&bot.token_id), None, "{lost:?}: its presence goes with it");
    let churn: i32 = app.bot_tally.take(&bot.token_id).iter().map(|row| row.queue_churn).sum();
    assert_eq!(churn, 0, "{lost:?}: no churn is counted");
}

#[tokio::test]
async fn r8774000_a_token_revoked_while_queued_leaves_ranked_and_the_person_waits() {
    let (app, _) = bot_app().await;
    let (logs, _guard) = JsonLogs::record();
    let bot = waiting_bot(&app, 2, "ranked").await;
    let rival = person(&app, 3, "Rival").await;
    lose(&app, &bot, Lost::Revoked).await;
    assert_dropped(&app, &bot, &rival, true, Lost::Revoked).await;
    assert_eq!(logs.count("queue.token_refused"), 1, "{:?}", logs.entries());

    let (status, body) = person_queue(&app, &bot.owner, true).await;
    assert_eq!(status, 200, "{body}");
}

// #8870, state 20 (Z20): the person's own leave takes the account's one ticket, their token's too, and counts no
// churn. No source says whether it should.
#[tokio::test]
async fn a_persons_leave_cancels_the_ticket_their_token_queued() {
    let (app, _) = bot_app().await;
    let bot = waiting_bot(&app, 2, "ranked").await;
    let (status, body) = api(&app, "DELETE", "/api/queue", &bot.owner.token, Value::Null).await;
    assert_eq!((status, &body["cancelled"]), (200, &json!(true)), "{body}");
    assert_eq!(token_ticket(&app, &bot).await, TicketStatus::Canceled);
    assert_eq!(app.queue_presence.last_heard(&bot.token_id), None, "its presence goes with it");
    let churn: i32 = app.bot_tally.take(&bot.token_id).iter().map(|row| row.queue_churn).sum();
    assert_eq!(churn, 0);
}

// #8870, state 20 (Z5 with Z20): a new server's first window leaves an unheard ticket alone (R8775000), a
// refused token's too, though R8774000 cancels one before any pairing. It pairs with nobody meanwhile, its
// account's person does not keep it (R9028000), and it goes once the window ends.
#[tokio::test(start_paused = true)]
async fn a_refused_tokens_unheard_ticket_waits_out_a_new_servers_first_window() {
    let (app, _) = bot_app().await;
    let bot = waiting_bot(&app, 2, "ranked").await;
    let rival = person(&app, 3, "Rival").await;
    lose(&app, &bot, Lost::Revoked).await;
    let ticket_id =
        q!(app, queue_terms_latest_for_token(&bot.token_id)).expect("the token's terms").ticket_id;
    for ticket in &mut fake_lock(&app).await.tables.tickets {
        if ticket.id == ticket_id {
            ticket.enqueued_at -= 2 * QUEUE_TICKET_STALE_MS;
        }
    }
    // The new server has heard nobody yet.
    app.queue_presence.forget(&bot.token_id);
    assert!(!app.queue_presence.expiry_due(now_ms()));

    let (status, body) = person_queue(&app, &rival, true).await;
    assert_eq!(status, 200, "{body}");
    try_pair(&app).await.expect("a sweep");
    assert_eq!(token_ticket(&app, &bot).await, TicketStatus::Open);
    assert!(fake_lock(&app).await.tables.matches.is_empty());
    assert!(waits(&app, &rival.id).await);

    me(&app, &bot.owner).await;
    try_pair(&app).await.expect("a sweep");
    assert_eq!(token_ticket(&app, &bot).await, TicketStatus::Open);

    for _ in 0..2 {
        advance(QUEUE_TICKET_STALE_MS / 2).await;
        me(&app, &bot.owner).await;
        me(&app, &rival).await;
    }
    try_pair(&app).await.expect("a sweep");
    assert_eq!(token_ticket(&app, &bot).await, TicketStatus::Canceled);
    assert!(waits(&app, &rival.id).await);
}

#[tokio::test]
async fn r8774000_a_token_throttled_suspended_or_expired_while_queued_is_never_paired() {
    for lost in [
        Lost::Standing(BotStanding::Throttled),
        Lost::Standing(BotStanding::Suspended),
        Lost::Standing(BotStanding::Probation),
        Lost::Standing(BotStanding::Disabled),
        Lost::Expired,
    ] {
        let (app, _) = bot_app().await;
        let bot = waiting_bot(&app, 2, "ranked").await;
        let rival = person(&app, 3, "Rival").await;
        lose(&app, &bot, lost).await;
        assert_dropped(&app, &bot, &rival, true, lost).await;
    }
}

#[tokio::test]
async fn r8774000_the_unranked_queue_drops_it_too_beside_an_opted_in_person() {
    for lost in [None, Some(Lost::Revoked), Some(Lost::Standing(BotStanding::Throttled))] {
        let (app, _) = bot_app().await;
        let bot = waiting_bot(&app, 2, "casual").await;
        relink(&app, &bot.owner.id, "ip-bot").await;
        let rival = person(&app, 3, "Rival").await;
        opt_in(&app, &rival, true).await;
        match lost {
            Some(lost) => {
                lose(&app, &bot, lost).await;
                assert_dropped(&app, &bot, &rival, false, lost).await;
            }
            // The control: the same two pair while the token may play.
            None => {
                assert_eq!(person_queue(&app, &rival, false).await.0, 200);
                assert!(in_match(&app, &rival.id).await.is_some(), "the control pairs");
                assert_eq!(token_ticket(&app, &bot).await, TicketStatus::Matched);
            }
        }
    }
}

#[tokio::test]
async fn r8774000_a_good_or_watch_token_still_pairs() {
    for standing in [BotStanding::Good, BotStanding::Watch] {
        let (app, _) = bot_app().await;
        let bot = waiting_bot(&app, 2, "ranked").await;
        let rival = person(&app, 3, "Rival").await;
        set_standing(&app, &bot.token_id, standing).await;
        let (status, body) = person_queue(&app, &rival, true).await;
        assert_eq!(status, 200, "{body}");
        let match_id = in_match(&app, &rival.id).await.unwrap_or_else(|| panic!("{standing:?} pairs"));
        assert_eq!(in_match(&app, &bot.owner.id).await, Some(match_id));
        assert_eq!(token_ticket(&app, &bot).await, TicketStatus::Matched);
        assert_eq!(app.queue_presence.last_heard(&bot.token_id), None, "its presence goes with it");
    }
}

#[tokio::test]
async fn r8774000_only_the_tickets_own_token_decides() {
    for revoke_the_queued_one in [false, true] {
        let (app, _) = bot_app().await;
        let queued = waiting_bot(&app, 2, "ranked").await;
        let same = Account {
            id: queued.owner.id.clone(),
            name: queued.owner.name.clone(),
            token: queued.owner.token.clone(),
        };
        let idle = bot_of(&app, same).await;
        admit(&app, &idle).await;
        let rival = person(&app, 3, "Rival").await;
        if revoke_the_queued_one {
            lose(&app, &queued, Lost::Revoked).await;
            assert_dropped(&app, &queued, &rival, true, Lost::Revoked).await;
        } else {
            lose(&app, &idle, Lost::Revoked).await;
            assert_eq!(person_queue(&app, &rival, true).await.0, 200);
            assert!(in_match(&app, &rival.id).await.is_some(), "another token's revocation costs nothing");
            assert_eq!(token_ticket(&app, &queued).await, TicketStatus::Matched);
        }
    }
}

/// R1523000, R6313000: a newer server holds the seats, so this one's sweep cancels nothing, and tries no
/// claim for the ticket it would have cancelled.
#[tokio::test]
async fn r8774000_a_sweep_on_the_old_epoch_cancels_no_token_ticket_and_pairs_none() {
    let (app, _) = bot_app().await;
    let bot = waiting_bot(&app, 2, "casual").await;
    relink(&app, &bot.owner.id, "ip-bot").await;
    let rival = person(&app, 3, "Rival").await;
    // Not opted in, both wait; the opt-in then makes them a pair for the next sweep.
    assert_eq!(person_queue(&app, &rival, false).await.0, 200);
    opt_in(&app, &rival, true).await;
    lose(&app, &bot, Lost::Revoked).await;
    let heard = app.queue_presence.last_heard(&bot.token_id);
    assert!(heard.is_some());
    fake_lock(&app).await.tables.seat_epoch += 1;

    let report = try_pair(&app).await.expect("a sweep");

    assert_eq!(report.made, 0);
    assert!(report.failed.is_empty(), "no claim is tried: {:?}", report.failed.len());
    assert_eq!(token_ticket(&app, &bot).await, TicketStatus::Open);
    assert!(waits(&app, &rival.id).await);
    assert_eq!(app.queue_presence.last_heard(&bot.token_id), heard, "its presence is kept");
}

#[tokio::test]
async fn r8774000_a_sweep_whose_tokens_may_all_play_makes_no_new_store_call() {
    let (app, _) = bot_app().await;
    let bot = waiting_bot(&app, 2, "ranked").await;
    let rival = person(&app, 3, "Rival").await;
    assert_eq!(person_queue(&app, &rival, false).await.0, 200);

    let calls = record_calls(&app).await;
    assert_eq!(try_pair(&app).await.expect("a sweep").made, 0);
    let made = calls.lock().expect("the log").clone();

    // The list a sweep made before R8774000, with R9256005's read since and, for the rival's Casual
    // ticket, R10418000's of its owner: the token rows it judges by are the ones already read.
    let before = [
        "tickets.listOpen",
        "botPeople.termsOf",
        "profiles.inMatch",
        "presence.inSeries",
        "presence.inDuos",
        "battlegrounds.playing",
        "botTokens.listOf",
        "profiles.getMany",
        "playerSettings.get",
    ];
    assert_eq!(made, before);
    assert_eq!(token_ticket(&app, &bot).await, TicketStatus::Open);
}

/// R9573000: a token's join shares the queue's sweep, whose failure is not the join's.
#[tokio::test(start_paused = true)]
async fn r9573000_a_tokens_join_is_answered_from_its_ticket_when_the_sweep_fails() {
    let (app, _) = bot_app().await;
    let bot = bot_of(&app, account(&app, 2, "Owner").await).await;
    admit(&app, &bot).await;
    fail_on(&app, "tickets.listOpen", "the queue cannot be read").await;
    let (status, body) = bot_queue(&app, &bot, "ranked").await;
    stop_failing(&app).await;
    assert_eq!((status, body["status"].as_str()), (200, Some("open")), "{body}");
    assert_eq!(token_ticket(&app, &bot).await, TicketStatus::Open);
}

// ---- R9028000: whose requests keep a token's ticket ----

#[tokio::test(start_paused = true)]
async fn r9028000_a_silent_tokens_ticket_expires_while_its_owner_browses() {
    let (app, _) = bot_app().await;
    let bot = waiting_bot(&app, 2, "ranked").await;
    let rival = person(&app, 3, "Rival").await;
    // Four requests, each well inside the window, past it in all.
    for _ in 0..4 {
        advance(QUEUE_TICKET_STALE_MS / 3).await;
        me(&app, &bot.owner).await;
    }

    let (status, body) = person_queue(&app, &rival, true).await;

    assert_eq!(status, 200, "{body}");
    assert!(fake_lock(&app).await.tables.matches.is_empty(), "no match starts");
    assert_eq!(token_ticket(&app, &bot).await, TicketStatus::Canceled);
    assert!(waits(&app, &rival.id).await, "the person still waits");
    assert_eq!(app.queue_presence.last_heard(&bot.token_id), None);
}

#[tokio::test(start_paused = true)]
async fn r9028000_a_polling_token_keeps_its_ticket_while_its_owner_is_away() {
    let (app, _) = bot_app().await;
    let bot = waiting_bot(&app, 2, "ranked").await;
    for _ in 0..4 {
        advance(QUEUE_TICKET_STALE_MS / 3).await;
        assert_eq!(bot_get(&app, &bot, "/api/bot/v1/queue").await["status"], json!("open"));
    }
    try_pair(&app).await.expect("a sweep");
    assert_eq!(token_ticket(&app, &bot).await, TicketStatus::Open);

    let rival = person(&app, 3, "Rival").await;
    let (status, body) = person_queue(&app, &rival, true).await;

    assert_eq!(status, 200, "{body}");
    assert!(in_match(&app, &rival.id).await.is_some());
    assert_eq!(token_ticket(&app, &bot).await, TicketStatus::Matched);
}

#[tokio::test(start_paused = true)]
async fn r9028000_the_sweep_keeps_an_open_token_tickets_entry_and_forgets_one_with_no_ticket() {
    let (app, _) = bot_app().await;
    let bot = waiting_bot(&app, 2, "ranked").await;
    let heard = app.queue_presence.last_heard(&bot.token_id);
    assert!(heard.is_some(), "the join is the token's");
    advance(QUEUE_TICKET_STALE_MS + 1).await;
    // A newer server holds the seats, so the stale ticket stays open here.
    fake_lock(&app).await.tables.seat_epoch += 1;
    try_pair(&app).await.expect("a sweep");
    assert_eq!(token_ticket(&app, &bot).await, TicketStatus::Open);
    assert_eq!(app.queue_presence.last_heard(&bot.token_id), heard);

    for ticket in &mut fake_lock(&app).await.tables.tickets {
        ticket.status = TicketStatus::Canceled;
    }
    try_pair(&app).await.expect("a sweep");

    assert_eq!(app.queue_presence.last_heard(&bot.token_id), None);
}

// A sweep may list the new ticket the moment it is in; the join is heard by then.
#[tokio::test]
async fn r9028000_a_join_is_heard_before_its_ticket_is_in() {
    let (app, _) = bot_app().await;
    let bot = bot_of(&app, account(&app, 2, "Owner").await).await;
    admit(&app, &bot).await;
    fail_on(&app, "tickets.insert", "the store is down").await;

    assert_eq!(bot_queue(&app, &bot, "ranked").await.0, 500);

    assert!(app.queue_presence.last_heard(&bot.token_id).is_some());
}

// ---- R9574000: a token's request in flight ----

#[tokio::test(start_paused = true)]
async fn r9574000_a_tokens_join_in_flight_keeps_its_ticket_and_its_owners_does_not() {
    const PAST_THE_WINDOW_MS: i64 = QUEUE_TICKET_STALE_MS + 1;
    let (app, _) = bot_app().await;
    let bot = bot_of(&app, account(&app, 2, "Owner").await).await;
    admit(&app, &bot).await;
    me(&app, &bot.owner).await;

    // The store goes quiet for longer than a window once the join was heard, before its ticket is in; the
    // join's own sweep then judges the ticket.
    let store = fake_lock(&app).await;
    let joining = Arc::clone(&app);
    let token = bot.token.clone();
    let join = tokio::spawn(async move {
        let body = json!({ "mode": "random" });
        bot_call(&joining, "POST", "/api/bot/v1/ranked/queue", &token, body, None).await
    });
    sleep_settled(0).await;
    let token_id = bot.token_id.clone();
    let heard = move |app: &App| app.queue_presence.last_heard(&token_id).is_some();
    let slow = tokio::spawn(slow_store(Arc::clone(&app), heard, PAST_THE_WINDOW_MS));
    sleep_settled(0).await;
    let began = now_ms();
    drop(store);
    let (status, _, body) = join.await.expect("the join");
    slow.await.expect("the slow store");
    assert_eq!((status, &body["status"]), (200, &json!("open")), "{body}");
    assert!(now_ms() - began > QUEUE_TICKET_STALE_MS, "the join outlasted a window");
    assert_eq!(app.queue_presence.last_heard(&bot.token_id), Some(now_ms()), "heard as the answer left");

    let store = fake_lock(&app).await;
    advance(PAST_THE_WINDOW_MS).await;
    let (reading, token) = (Arc::clone(&app), bot.token.clone());
    let read = tokio::spawn(async move {
        bot_call(&reading, "GET", "/api/bot/v1/queue", &token, Value::Null, None).await
    });
    sleep_settled(0).await;
    let sweeping = Arc::clone(&app);
    let sweep = tokio::spawn(async move { try_pair(&sweeping).await.expect("a sweep").made });
    sleep_settled(0).await;
    drop(store);
    assert_eq!(sweep.await.expect("the sweep"), 0);
    assert_eq!(token_ticket(&app, &bot).await, TicketStatus::Open);
    assert_eq!(read.await.expect("the read").0, 200);

    // The owner's request in flight keeps nothing of the token's.
    let store = fake_lock(&app).await;
    advance(PAST_THE_WINDOW_MS).await;
    let sweeping = Arc::clone(&app);
    let sweep = tokio::spawn(async move { try_pair(&sweeping).await.expect("a sweep").made });
    sleep_settled(0).await;
    let (browsing, owner) = (Arc::clone(&app), bot.owner.token.clone());
    let read = tokio::spawn(async move { api(&browsing, "GET", "/api/auth/me", &owner, Value::Null).await });
    sleep_settled(0).await;
    drop(store);
    assert_eq!(sweep.await.expect("the sweep"), 0);
    assert_eq!(token_ticket(&app, &bot).await, TicketStatus::Canceled);
    assert_eq!(read.await.expect("the owner's read").0, 200);

    // A read with no ticket open is no wait.
    assert_eq!(bot_get(&app, &bot, "/api/bot/v1/queue").await["status"], json!("cancelled"));
    assert_eq!(app.queue_presence.last_heard(&bot.token_id), None);
}

/// `who`'s Recently played, as profile ids.
async fn recently_played(app: &Arc<App>, who: &Account) -> Vec<Value> {
    let (status, body) = api(app, "GET", "/api/friends/recent", &who.token, Value::Null).await;
    assert_eq!(status, 200, "{body}");
    let recent = body["recent"].as_array().expect("a recent list");
    recent.iter().map(|entry| entry["profileId"].clone()).collect()
}

/// `finish` with a log row first, so that only what the list leaves out keeps the game off it: nobody here
/// plays a turn. Match history then holds it for both seats.
async fn finish_with_a_log(app: &Arc<App>, match_id: &str, winner: &str, token: Option<(&str, &str)>) {
    if q!(app, matches_actions(match_id)).is_empty() {
        let action = MatchActionRow {
            match_id: match_id.to_string(),
            seq: 1,
            action: Action::new(ActionBody::Concede, PlayerId::P1, "n1".to_string()),
            at: now_ms(),
        };
        q!(app, matches_append_actions(&[action]));
    }
    finish(app, match_id, winner, token).await;
    let row = match_of(app, match_id).await;
    for seat in [&row.players.0, &row.players.1] {
        let history = q!(app, replays_list_with_modes(seat, 10, None));
        assert!(history.iter().any(|replay| replay.id == match_id), "Match history keeps the game");
    }
}

#[tokio::test]
async fn r8805000_a_casual_or_challenge_game_against_a_token_lists_neither_side() {
    let (app, _) = bot_app().await;
    let bot = bot_of(&app, account(&app, 2, "Owner").await).await;
    admit(&app, &bot).await;
    let token = Some((bot.token_id.as_str(), bot.owner.id.as_str()));

    let rival = person(&app, 3, "Rival").await;
    opt_in(&app, &rival, true).await;
    let (status, body) = bot_queue(&app, &bot, "casual").await;
    assert_eq!((status, body["status"].as_str()), (200, Some("open")), "{body}");
    let (status, body) = person_queue(&app, &rival, false).await;
    assert_eq!(status, 200, "{body}");
    let casual = in_match(&app, &rival.id).await.expect("the person is seated");
    assert!(automated(&match_of(&app, &casual).await, &bot.owner.id));
    finish_with_a_log(&app, &casual, &rival.id, token).await;
    assert!(recently_played(&app, &rival).await.is_empty());
    assert!(recently_played(&app, &bot.owner).await.is_empty());

    let friend = person(&app, 4, "Friend").await;
    befriend(&app, &bot.owner, &friend).await;
    for who in [&bot.owner, &friend] {
        let (status, body) = api(&app, "POST", "/api/presence", &who.token, Value::Null).await;
        assert_eq!(status, 204, "{body}");
    }
    let challenge = json!({ "friendId": friend.id, "mode": "random" });
    let (status, _, body) =
        bot_call(&app, "POST", "/api/bot/v1/challenges", &bot.token, challenge, None).await;
    assert_eq!(status, 201, "{body}");
    let code = body["roomCode"].as_str().expect("a room code").to_string();
    let (status, body) =
        api(&app, "POST", &format!("/api/rooms/{code}/join"), &friend.token, json!({ "mode": "random" }))
            .await;
    assert_eq!(status, 200, "{body}");
    let challenged = in_match(&app, &friend.id).await.expect("the friend is seated");
    assert!(automated(&match_of(&app, &challenged).await, &bot.owner.id));
    finish_with_a_log(&app, &challenged, &friend.id, token).await;
    // Friends are never listed: end the friendship, so only the bot's mark is left to leave them out.
    let (status, body) =
        api(&app, "DELETE", &format!("/api/friends/{}", friend.id), &bot.owner.token, Value::Null).await;
    assert_eq!(status, 204, "{body}");
    assert!(recently_played(&app, &friend).await.is_empty());
    assert!(recently_played(&app, &bot.owner).await.is_empty());
}

#[tokio::test]
async fn r8805000_an_unranked_queue_game_between_people_is_listed() {
    let (app, _) = bot_app().await;
    let ada = person(&app, 2, "Ada").await;
    let bea = person(&app, 3, "Bea").await;
    for who in [&ada, &bea] {
        let (status, body) = person_queue(&app, who, false).await;
        assert_eq!(status, 200, "{body}");
    }
    let match_id = in_match(&app, &bea.id).await.expect("the two are paired");
    let row = match_of(&app, &match_id).await;
    assert_eq!(row.ranked, Some(false), "the unranked queue's game");
    finish_with_a_log(&app, &match_id, &ada.id, None).await;

    assert_eq!(recently_played(&app, &ada).await, vec![json!(bea.id)]);
    assert_eq!(recently_played(&app, &bea).await, vec![json!(ada.id)]);
}

/// R8924000: after `match_id`, the token's owner still has the board it had and `person` has the board of the
/// seat they held.
async fn assert_only_the_persons_board_saved(app: &App, match_id: &str, bot: &Bot, person: &Account) {
    let at = usize::from(match_of(app, match_id).await.players.1 == person.id);
    assert_eq!(saved_board(app, &bot.owner.id).await, Some(board(EARLIER_CARD)), "the owner's stays");
    assert_eq!(saved_board(app, &person.id).await, Some(board(ENDED_CARDS[at])), "the person's is saved");
}

#[tokio::test]
async fn r8924000_a_tokens_ranked_game_saves_only_the_persons_board() {
    let (app, _) = bot_app().await;
    let (bot, rival, match_id) = ranked_game(&app).await;
    save_board(&app, &bot.owner.id, EARLIER_CARD).await;
    save_board(&app, &rival.id, EARLIER_CARD).await;
    finish(&app, &match_id, &rival.id, Some((&bot.token_id, &bot.owner.id))).await;
    assert_only_the_persons_board_saved(&app, &match_id, &bot, &rival).await;
}

#[tokio::test]
async fn r8924000_a_tokens_unranked_and_challenge_games_save_only_the_persons_board() {
    let (app, _) = bot_app().await;
    let bot = bot_of(&app, account(&app, 2, "Owner").await).await;
    admit(&app, &bot).await;
    let token = Some((bot.token_id.as_str(), bot.owner.id.as_str()));
    save_board(&app, &bot.owner.id, EARLIER_CARD).await;

    let rival = person(&app, 3, "Rival").await;
    opt_in(&app, &rival, true).await;
    let (status, body) = bot_queue(&app, &bot, "casual").await;
    assert_eq!((status, body["status"].as_str()), (200, Some("open")), "{body}");
    let (status, body) = person_queue(&app, &rival, false).await;
    assert_eq!(status, 200, "{body}");
    let casual = in_match(&app, &rival.id).await.expect("the person is seated");
    assert!(automated(&match_of(&app, &casual).await, &bot.owner.id));
    finish(&app, &casual, &rival.id, token).await;
    assert_only_the_persons_board_saved(&app, &casual, &bot, &rival).await;

    let friend = person(&app, 4, "Friend").await;
    befriend(&app, &bot.owner, &friend).await;
    for who in [&bot.owner, &friend] {
        let (status, body) = api(&app, "POST", "/api/presence", &who.token, Value::Null).await;
        assert_eq!(status, 204, "{body}");
    }
    let challenge = json!({ "friendId": friend.id, "mode": "random" });
    let (status, _, body) =
        bot_call(&app, "POST", "/api/bot/v1/challenges", &bot.token, challenge, None).await;
    assert_eq!(status, 201, "{body}");
    let code = body["roomCode"].as_str().expect("a room code").to_string();
    let (status, body) =
        api(&app, "POST", &format!("/api/rooms/{code}/join"), &friend.token, json!({ "mode": "random" }))
            .await;
    assert_eq!(status, 200, "{body}");
    let challenged = in_match(&app, &friend.id).await.expect("the friend is seated");
    assert!(automated(&match_of(&app, &challenged).await, &bot.owner.id));
    finish(&app, &challenged, &friend.id, token).await;
    assert_only_the_persons_board_saved(&app, &challenged, &bot, &friend).await;
}

// ---- R8982000: what the owner's client is told while its bot plays ----

async fn me(app: &Arc<App>, who: &Account) -> Value {
    let (status, body) = api(app, "GET", "/api/auth/me", &who.token, Value::Null).await;
    assert_eq!(status, 200, "{body}");
    body
}

/// The owner is told the bot's name and no game to join.
async fn assert_bot_plays(app: &Arc<App>, bot: &Bot, when: &str) {
    assert!(in_match(app, &bot.owner.id).await.is_some() || when.contains("between"), "{when}");
    let told = me(app, &bot.owner).await;
    assert_eq!(told["currentMatchId"], Value::Null, "{when}: {told}");
    assert_eq!(told["currentSeriesId"], Value::Null, "{when}: {told}");
    assert_eq!(told["botGame"], json!({ "name": "runner" }), "{when}: {told}");
}

/// `who` plays `match_id` as a person.
async fn assert_plays(app: &Arc<App>, who: &Account, match_id: &str, when: &str) {
    let told = me(app, who).await;
    assert_eq!(told["currentMatchId"], json!(match_id), "{when}: {told}");
    assert!(told.get("botGame").is_none(), "{when}: {told}");
}

async fn assert_free(app: &Arc<App>, who: &Account, when: &str) {
    let told = me(app, who).await;
    assert_eq!(told["currentMatchId"], Value::Null, "{when}: {told}");
    assert_eq!(told["currentSeriesId"], Value::Null, "{when}: {told}");
    assert!(told.get("botGame").is_none(), "{when}: {told}");
}

#[tokio::test]
async fn r8982000_the_owner_of_a_playing_bot_is_told_its_name_and_no_match() {
    let (app, _) = bot_app().await;
    let bot = bot_of(&app, account(&app, 2, "Owner").await).await;
    admit(&app, &bot).await;
    let rival = person(&app, 3, "Rival").await;
    assert_free(&app, &bot.owner, "before any game").await;

    // Unranked. The rated game comes last, since it moves the two ratings apart.
    opt_in(&app, &rival, true).await;
    assert_eq!(bot_queue(&app, &bot, "casual").await.0, 200);
    relink(&app, &bot.owner.id, "ip-bot").await;
    assert_eq!(person_queue(&app, &rival, false).await.0, 200);
    let casual = in_match(&app, &rival.id).await.expect("paired in unranked");
    assert_bot_plays(&app, &bot, "unranked").await;
    assert_plays(&app, &rival, &casual, "unranked").await;
    finish(&app, &casual, &rival.id, None).await;
    assert_free(&app, &bot.owner, "after the unranked game").await;

    befriend(&app, &bot.owner, &rival).await;
    for who in [&bot.owner, &rival] {
        assert_eq!(api(&app, "POST", "/api/presence", &who.token, Value::Null).await.0, 204);
    }
    let body = json!({ "friendId": rival.id, "mode": "random" });
    let (status, _, sent) = bot_call(&app, "POST", "/api/bot/v1/challenges", &bot.token, body, None).await;
    assert_eq!(status, 201, "{sent}");
    let path = format!("/api/rooms/{}/join", sent["roomCode"].as_str().expect("a room code"));
    let (status, body) = api(&app, "POST", &path, &rival.token, json!({ "mode": "random" })).await;
    assert_eq!(status, 200, "{body}");
    let challenge = in_match(&app, &rival.id).await.expect("the friend is seated");
    assert_bot_plays(&app, &bot, "challenge").await;
    assert_plays(&app, &rival, &challenge, "challenge").await;
    finish(&app, &challenge, &rival.id, None).await;

    assert_eq!(bot_queue(&app, &bot, "ranked").await.0, 200);
    assert_eq!(person_queue(&app, &rival, true).await.0, 200);
    let ranked = in_match(&app, &rival.id).await.expect("paired in ranked");
    assert_bot_plays(&app, &bot, "ranked").await;
    assert_plays(&app, &rival, &ranked, "ranked").await;
    finish(&app, &ranked, &rival.id, None).await;
    assert_free(&app, &bot.owner, "after the ranked game").await;

    // The owner's own game is theirs, though the bot's finished ones keep their bindings.
    let other = person(&app, 4, "Other").await;
    assert_eq!(person_queue(&app, &bot.owner, true).await.0, 200);
    assert_eq!(person_queue(&app, &other, true).await.0, 200);
    let own = in_match(&app, &bot.owner.id).await.expect("the owner is paired");
    assert_eq!(q!(app, bot_people_seats_of_match(&ranked)).len(), 1, "the old binding stays");
    assert_plays(&app, &bot.owner, &own, "the owner's own game").await;
}

#[tokio::test]
async fn r8982000_a_bots_conquest_series_is_its_bots_during_a_game_and_between_games() {
    let (app, _) = bot_app().await;
    let bot = bot_of(&app, account(&app, 2, "Owner").await).await;
    admit(&app, &bot).await;
    let rival = person(&app, 3, "Rival").await;
    let bot_trio = save_trio(&app, &bot.owner.id, 1).await;
    let rival_trio = save_trio(&app, &rival.id, 2).await;
    let body = json!({ "mode": "bo3", "trioId": bot_trio });
    let (status, _, body) = bot_call(&app, "POST", "/api/bot/v1/ranked/queue", &bot.token, body, None).await;
    assert_eq!(status, 200, "{body}");
    let body = json!({ "mode": "bo3", "trioId": rival_trio });
    let (status, body) = api(&app, "POST", "/api/queue", &rival.token, body).await;
    assert_eq!(status, 200, "{body}");
    let series_id = me(&app, &rival).await["currentSeriesId"].as_str().expect("the series").to_string();
    assert_bot_plays(&app, &bot, "between games, before the first").await;

    let pick = json!({ "slot": 0 });
    let path = format!("/api/bot/v1/series/{series_id}/pick");
    let (status, _, body) = bot_call(&app, "POST", &path, &bot.token, pick.clone(), None).await;
    assert_eq!(status, 200, "{body}");
    let (status, body) =
        api(&app, "POST", &format!("/api/series/{series_id}/pick"), &rival.token, pick).await;
    assert_eq!(status, 200, "{body}");
    let game = in_match(&app, &rival.id).await.expect("the first game");
    assert!(q!(app, bot_people_seats_of_match(&game)).is_empty(), "the series alone is bound");
    assert_bot_plays(&app, &bot, "during a game").await;
    assert_plays(&app, &rival, &game, "during a game").await;

    finish(&app, &game, &rival.id, None).await;
    assert_eq!(in_match(&app, &bot.owner.id).await, None);
    assert_bot_plays(&app, &bot, "between games, after the first").await;
    let told = me(&app, &rival).await;
    assert_eq!(told["currentSeriesId"], json!(series_id), "{told}");
    assert!(told.get("botGame").is_none(), "{told}");
}

#[tokio::test]
async fn r8982000_a_revoked_bot_is_still_named_until_its_game_ends() {
    let (app, _) = bot_app().await;
    let (bot, rival, match_id) = ranked_game(&app).await;
    lose(&app, &bot, Lost::Revoked).await;
    assert_bot_plays(&app, &bot, "revoked").await;
    finish(&app, &match_id, &rival.id, None).await;
    assert_free(&app, &bot.owner, "after the game").await;
}

#[tokio::test]
async fn r8982000_a_bots_ticket_leaves_its_owner_unqueued() {
    let (app, _) = bot_app().await;
    let bot = waiting_bot(&app, 2, "ranked").await;
    assert!(waits(&app, &bot.owner.id).await);
    assert_eq!(me(&app, &bot.owner).await["queued"], json!(false), "the bot's ticket");
    // A person's ranked ticket has no terms, an unranked one has terms that name no token.
    for (n, ranked) in [(3, true), (4, false)] {
        let who = account(&app, n, &format!("Person{n}")).await;
        // Its address is the bot's, so the two never pair.
        let linked = bot_of(&app, who).await;
        bot_get(&app, &linked, "/api/bot/v1/me").await;
        let (status, body) = person_queue(&app, &linked.owner, ranked).await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(me(&app, &linked.owner).await["queued"], json!(true), "ranked: {ranked}");
    }
}

// ---- R8983000: a token's seat and its place on every read ----

/// A placed season row on `ladder` at `position`, on a win streak of `streak`.
fn placed_on(ladder: Ladder, holder: &str, position: i32, streak: i32) -> SeasonRank {
    let mut rank = placed(holder, position);
    rank.format = ladder;
    rank.streak = streak;
    rank
}

/// The token's own season row on `ladder`, and a hidden rating beside it.
async fn place_token_on(app: &App, bot: &Bot, ladder: Ladder, position: i32, streak: i32) {
    q!(
        app,
        bot_people_rating_put(&PeopleRatingRow {
            token_id: bot.token_id.clone(),
            ladder,
            profile_id: bot.owner.id.clone(),
            glicko: Glicko { rating: 1_300.0, ..ARENA_START },
            games: RANK_PLACEMENT_GAMES,
            updated_at: now_ms(),
        })
    );
    q!(
        app,
        bot_people_rank_put(&PeopleRankRow {
            rank: placed_on(ladder, &bot.token_id, position, streak),
            profile_id: bot.owner.id.clone(),
        })
    );
}

/// `GET /api/matches/:id/ranks` as `who`, with no rating and no token id anywhere in it.
async fn ranks_of(app: &Arc<App>, who: &Account, match_id: &str, token_id: &str) -> Value {
    let (status, body) =
        api(app, "GET", &format!("/api/matches/{match_id}/ranks"), &who.token, Value::Null).await;
    assert_eq!(status, 200, "{body}");
    let text = body.to_string();
    for hidden in ["rating", "deviation", "volatility", token_id] {
        assert!(!text.contains(hidden), "{hidden} is in {text}");
    }
    body
}

/// The seat of `body` that `profile_id` holds.
fn ranked_seat<'a>(body: &'a Value, profile_id: &str) -> &'a Value {
    [&body["seats"]["p1"], &body["seats"]["p2"]]
        .into_iter()
        .find(|seat| seat["profileId"] == json!(profile_id))
        .unwrap_or_else(|| panic!("a seat of {profile_id}: {body}"))
}

/// The visible rank the record of `rated_id` holds for the side played by the profile or token `held_as`.
async fn recorded_move(app: &App, rated_id: &str, held_as: &str) -> (Value, Value) {
    let record = to_json(&q!(app, ranked_game(rated_id)).expect("the rated record"));
    let side = record["sides"]
        .as_array()
        .expect("two sides")
        .iter()
        .find(|side| side["profileId"] == json!(held_as) || side["botId"] == json!(held_as))
        .unwrap_or_else(|| panic!("a side of {held_as}: {record}"))
        .clone();
    assert!(!side["rankBefore"].is_null() && !side["rankAfter"].is_null(), "{side}");
    (side["rankBefore"].clone(), side["rankAfter"].clone())
}

#[tokio::test]
async fn r8983000_a_tokens_seat_shows_its_own_rank_streak_and_recorded_move() {
    let (app, _) = bot_app().await;
    let (bot, rival, match_id) = ranked_game(&app).await;
    let on = Ladder::Random;
    let owner_row = placed_on(on, &bot.owner.id, tier_bottom(3) + 1, 5);
    let rival_row = placed_on(on, &rival.id, tier_bottom(1) + 2, 1);
    q!(app, ranked_put_rank(&owner_row));
    q!(app, ranked_put_rank(&rival_row));
    let owner_name = q!(app, profiles_get_by_id(&bot.owner.id)).expect("the owner").username();

    // With no row of its own the token is a new player, never its owner.
    let body = ranks_of(&app, &rival, &match_id, &bot.token_id).await;
    let seat = ranked_seat(&body, &bot.owner.id);
    assert_eq!((&seat["rank"], &seat["streak"]), (&to_json(&visible_rank(None, None)), &json!(0)), "{body}");

    place_token_on(&app, &bot, on, tier_bottom(2) + 1, 3).await;
    let token_row = placed_on(on, &bot.token_id, tier_bottom(2) + 1, 3);
    for who in [&rival, &bot.owner] {
        let body = ranks_of(&app, who, &match_id, &bot.token_id).await;
        let token_seat = ranked_seat(&body, &bot.owner.id);
        assert_eq!(token_seat["rank"], to_json(&visible_rank(Some(&token_row), None)), "{body}");
        assert_eq!(token_seat["streak"], json!(3), "{body}");
        assert_eq!(token_seat["username"], json!(owner_name), "{body}");
        assert!(token_seat.get("rankBefore").is_none() && token_seat.get("rankAfter").is_none());
        let person_seat = ranked_seat(&body, &rival.id);
        assert_eq!(person_seat["rank"], to_json(&visible_rank(Some(&rival_row), None)), "{body}");
        assert_eq!(person_seat["streak"], json!(1), "{body}");
    }

    finish(&app, &match_id, &rival.id, Some((&bot.token_id, &bot.owner.id))).await;
    let body = ranks_of(&app, &rival, &match_id, &bot.token_id).await;
    for (account_id, held_as) in [(&bot.owner.id, &bot.token_id), (&rival.id, &rival.id)] {
        let seat = ranked_seat(&body, account_id);
        let (before, after) = recorded_move(&app, &match_id, held_as).await;
        assert_eq!((&seat["rankBefore"], &seat["rankAfter"]), (&before, &after), "{held_as}: {body}");
        assert_eq!(seat["rank"], after, "{held_as}: {body}");
    }
    let token_seat = ranked_seat(&body, &bot.owner.id);
    assert_eq!(token_seat["streak"], json!(0), "the token lost: {body}");
    assert_eq!(ranked_seat(&body, &rival.id)["streak"], json!(2), "{body}");
}

#[tokio::test]
async fn r8983000_a_revoked_tokens_finished_match_still_shows_its_rank() {
    let (app, _) = bot_app().await;
    let (bot, rival, match_id) = ranked_game(&app).await;
    let on = Ladder::Random;
    q!(app, ranked_put_rank(&placed_on(on, &bot.owner.id, tier_bottom(3) + 1, 5)));
    place_token_on(&app, &bot, on, tier_bottom(2) + 1, 3).await;
    finish(&app, &match_id, &rival.id, Some((&bot.token_id, &bot.owner.id))).await;
    lose(&app, &bot, Lost::Revoked).await;

    let season = season_id_of(jackioh_cards::catalog_version());
    let held = q!(app, bot_people_rank_get(&season, on, &bot.token_id)).expect("its row");
    let body = ranks_of(&app, &rival, &match_id, &bot.token_id).await;
    let seat = ranked_seat(&body, &bot.owner.id);
    assert_eq!(seat["rank"], to_json(&visible_rank(Some(&held.rank), None)), "{body}");
    let (before, after) = recorded_move(&app, &match_id, &bot.token_id).await;
    assert_eq!((&seat["rankBefore"], &seat["rankAfter"]), (&before, &after), "{body}");
}

/// A token's ranked Conquest series against a person, played to its end with the token winning every game:
/// the series and each game's match.
async fn conquest_series(app: &Arc<App>) -> (Bot, Account, String, Vec<String>) {
    let bot = bot_of(app, account(app, 2, "Owner").await).await;
    admit(app, &bot).await;
    let rival = person(app, 3, "Rival").await;
    let bot_trio = save_trio(app, &bot.owner.id, 1).await;
    let rival_trio = save_trio(app, &rival.id, 2).await;
    let queued = json!({ "mode": "bo3", "trioId": bot_trio });
    let (status, _, body) = bot_call(app, "POST", "/api/bot/v1/ranked/queue", &bot.token, queued, None).await;
    assert_eq!(status, 200, "{body}");
    let queued = json!({ "mode": "bo3", "trioId": rival_trio });
    let (status, body) = api(app, "POST", "/api/queue", &rival.token, queued).await;
    assert_eq!(status, 200, "{body}");
    let found = bot_get(app, &bot, "/api/bot/v1/match").await;
    let series_id = found["seriesId"].as_str().unwrap_or_else(|| panic!("a series: {found}")).to_string();

    let mut games = Vec::new();
    for slot in 0..3 {
        let path = format!("/api/bot/v1/series/{series_id}/pick");
        let (status, _, body) = bot_call(app, "POST", &path, &bot.token, json!({ "slot": slot }), None).await;
        assert_eq!(status, 200, "game {slot}: {body}");
        let path = format!("/api/series/{series_id}/pick");
        let (status, body) = api(app, "POST", &path, &rival.token, json!({ "slot": 0 })).await;
        assert_eq!(status, 200, "game {slot}: {body}");
        let match_id = in_match(app, &rival.id).await.expect("the game started");
        finish(app, &match_id, &bot.owner.id, Some((&bot.token_id, &bot.owner.id))).await;
        games.push(match_id);
    }
    (bot, rival, series_id, games)
}

#[tokio::test]
async fn r8983000_the_last_game_of_a_tokens_conquest_series_carries_its_move() {
    let (app, _) = bot_app().await;
    let (bot, rival, series_id, games) = conquest_series(&app).await;
    let season = season_id_of(jackioh_cards::catalog_version());
    q!(app, ranked_put_rank(&placed_on(Ladder::Constructed, &bot.owner.id, tier_bottom(3) + 1, 5)));
    let held = q!(app, bot_people_rank_get(&season, Ladder::Constructed, &bot.token_id)).expect("its row");

    for (game, match_id) in games.iter().enumerate() {
        let body = ranks_of(&app, &rival, match_id, &bot.token_id).await;
        let seat = ranked_seat(&body, &bot.owner.id);
        assert_eq!(seat["rank"], to_json(&visible_rank(Some(&held.rank), None)), "game {game}: {body}");
        assert_eq!(seat["streak"], json!(1), "game {game}: {body}");
        if game + 1 < games.len() {
            for side in ["p1", "p2"] {
                assert!(body["seats"][side].get("rankBefore").is_none(), "game {game}: {body}");
                assert!(body["seats"][side].get("rankAfter").is_none(), "game {game}: {body}");
            }
            continue;
        }
        for (account_id, held_as) in [(&bot.owner.id, &bot.token_id), (&rival.id, &rival.id)] {
            let seat = ranked_seat(&body, account_id);
            let (before, after) = recorded_move(&app, &series_id, held_as).await;
            assert_eq!((&seat["rankBefore"], &seat["rankAfter"]), (&before, &after), "{held_as}: {body}");
        }
    }
}

#[tokio::test]
async fn r7862007_an_ended_conquest_game_against_a_token_can_be_reported() {
    let (app, _) = bot_app().await;
    let (_, rival, _, games) = conquest_series(&app).await;
    let path = format!("/api/matches/{}/report-bot", games.last().expect("a last game"));
    let (status, body) = api(&app, "POST", &path, &rival.token, Value::Null).await;
    assert_eq!(status, 204, "{body}");
}

/// The rank `GET /api/ranked` answers `who` on the All Random ladder.
async fn own_rank_of(app: &Arc<App>, who: &Account) -> Value {
    let (status, body) = api(app, "GET", "/api/ranked?ladder=random", &who.token, Value::Null).await;
    assert_eq!(status, 200, "{body}");
    body["rank"].clone()
}

/// A person placed on the All Random ladder at `position`, with a hidden rating of `rating` there.
async fn place_person_random(app: &App, profile_id: &str, rating: f64, position: i32) {
    {
        let mut data = fake_lock(app).await;
        let profile =
            data.tables.profiles.iter_mut().find(|profile| profile.id == profile_id).expect("a profile");
        profile.random_rating = rating;
    }
    q!(app, ranked_put_rank(&placed_on(Ladder::Random, profile_id, position, 0)));
}

#[tokio::test]
async fn r8983000_a_persons_jlorious_place_is_the_same_on_every_read() {
    let (app, viewer) = bot_app().await;
    let on = Ladder::Random;
    let bot = bot_of(&app, account(&app, 2, "Owner").await).await;
    let rival = person(&app, 3, "Rival").await;
    let other = person(&app, 4, "Other").await;
    for who in [&rival, &other] {
        let (status, body) = person_queue(&app, who, true).await;
        assert_eq!(status, 200, "{body}");
    }
    let match_id = in_match(&app, &rival.id).await.expect("paired");
    // Both Mythic: the token, rated 1300 by `place_token_on`, above the person.
    let mythic = tier_bottom(4) + 1;
    place_token_on(&app, &bot, on, mythic, 0).await;
    place_person_random(&app, &rival.id, 1_200.0, mythic).await;

    let second = to_json(&VisibleRank::Jlorious { position: 2 });
    let board = to_json(&leaderboard(&app, &rival.id, on).await.expect("the leaderboard"));
    let row = row_of(&board["jlorious"], &rival.id).unwrap_or_else(|| panic!("in Jlorious: {board}"));
    assert_eq!(row["position"], json!(2), "{board}");
    assert_eq!(board["you"], second, "{board}");
    assert_eq!(own_rank_of(&app, &rival).await, second);
    let body = ranks_of(&app, &rival, &match_id, &bot.token_id).await;
    assert_eq!(ranked_seat(&body, &rival.id)["rank"], second, "{body}");
    let dev = to_json(&dev_leaderboard(&app, &viewer.id, on).await.expect("the dev read"));
    assert_eq!(row_of(&dev, &rival.id).expect("the person's row")["rank"], second, "{dev}");
    assert!(row_of(&dev, &bot.token_id).is_none(), "the dev tab lists no token: {dev}");
    let players = (rival.id.clone(), other.id.clone());
    let tiers = ladder_tiers(&app, &match_id, &players).await.expect("the tiers");
    assert_eq!(tiers.0, RankTier::Jlorious, "with room in Jlorious");

    // Fill Jlorious above the person: without the token it would be #100, with it #101.
    let above = u32::try_from(JLORIOUS_SIZE).expect("a size") - 1;
    for n in 0..above {
        let who = account(&app, 100 + n, &format!("Above{n}")).await;
        place_person_random(&app, &who.id, 1_250.0, mythic).await;
    }
    let tiers = ladder_tiers(&app, &match_id, &players).await.expect("the tiers");
    assert_eq!(tiers.0, RankTier::Mythic, "the token counts above it");
    let held = own_rank_of(&app, &rival).await;
    assert_eq!(held["tier"], json!("mythic"), "{held}");
}

#[tokio::test]
async fn r8983000_the_token_tables_are_read_only_when_needed() {
    for live in [false, true] {
        let (mut app, viewer) = bot_app().await;
        Arc::get_mut(&mut app).expect("one handle").bot_api_live = live;
        let ada = person(&app, 2, "Ada").await;
        let bea = person(&app, 3, "Bea").await;
        for who in [&ada, &bea] {
            let (status, body) = person_queue(&app, who, true).await;
            assert_eq!(status, 200, "{body}");
        }
        let match_id = in_match(&app, &bea.id).await.expect("the two are paired");

        let calls = record_calls(&app).await;
        own_rank_of(&app, &ada).await;
        ranks_of(&app, &ada, &match_id, "no-token").await;
        leaderboard(&app, &viewer.id, Ladder::Random).await.expect("the leaderboard");
        dev_leaderboard(&app, &viewer.id, Ladder::Random).await.expect("the dev read");
        ladder_tiers(&app, &match_id, &(ada.id.clone(), bea.id.clone())).await.expect("the tiers");
        let token_reads: Vec<String> = calls
            .lock()
            .expect("the log")
            .iter()
            .filter(|call| call.starts_with("botPeople."))
            .cloned()
            .collect();
        if live {
            // Every order reads the standings; a match of two people reads no seat and no token's row.
            assert!(
                !token_reads.is_empty() && token_reads.iter().all(|call| call == "botPeople.standings"),
                "{token_reads:?}"
            );
        } else {
            assert!(token_reads.is_empty(), "{token_reads:?}");
        }
    }
}

// ---- R8984000: a token's games are not its owner's ----

/// `who`'s all-time record and win rate, as the account screen reads them.
async fn record_of(app: &Arc<App>, who: &Account) -> (Value, Value) {
    let (status, body) = api(app, "GET", "/api/profile", &who.token, Value::Null).await;
    assert_eq!(status, 200, "{body}");
    (body["record"].clone(), body["winRate"].clone())
}

#[tokio::test]
async fn r8984000_a_tokens_ranked_game_moves_only_the_persons_record() {
    let (app, _) = bot_app().await;
    let (bot, rival, match_id) = ranked_game(&app).await;
    let owner_before = record_of(&app, &bot.owner).await;
    finish(&app, &match_id, &rival.id, Some((&bot.token_id, &bot.owner.id))).await;

    assert_eq!(record_of(&app, &bot.owner).await, owner_before, "the owner did not play it");
    assert_eq!(record_of(&app, &rival).await, (json!({ "wins": 1, "losses": 0, "draws": 0 }), json!(1.0)));
}

#[tokio::test]
async fn r8984000_a_tokens_conquest_series_moves_only_the_persons_record() {
    let (app, _) = bot_app().await;
    let (bot, rival, series_id) = conquest(&app).await;
    let owner_before = record_of(&app, &bot.owner).await;
    let pick = json!({ "slot": 0 });
    let (status, body) =
        api(&app, "POST", &format!("/api/series/{series_id}/pick"), &rival.token, pick.clone()).await;
    assert_eq!(status, 200, "{body}");
    let path = format!("/api/bot/v1/series/{series_id}/pick");
    let (status, _, body) = bot_call(&app, "POST", &path, &bot.token, pick, None).await;
    assert_eq!(status, 200, "{body}");
    let game = in_match(&app, &rival.id).await.expect("the first game");
    finish(&app, &game, &rival.id, Some((&bot.token_id, &bot.owner.id))).await;
    assert!(q!(app, results_get_by_match(&game)).is_some(), "the game ended");

    assert_eq!(record_of(&app, &bot.owner).await, owner_before, "the owner did not play it");
    assert_eq!(record_of(&app, &rival).await, (json!({ "wins": 1, "losses": 0, "draws": 0 }), json!(1.0)));
}

// ---- R9413000: a token's seat that never connects ----

/// The result an actor writes when the grace runs out on `away`'s seat, whose socket never opened: its
/// disconnect, and no conduct of its own.
async fn no_show_input(app: &App, match_id: &str, away: &str) -> RecordResultInput {
    let row = match_of(app, match_id).await;
    let seat = |at: usize| MatchSeat {
        profile_id: [&row.players.0, &row.players.1][at].clone(),
        player: [PlayerId::P1, PlayerId::P2][at],
        deck: [&row.decks.0, &row.decks.1][at].clone(),
        portrait: None,
        deck_slots: None,
    };
    let winner = if row.players.0 == away { Winner::P2 } else { Winner::P1 };
    RecordResultInput {
        match_id: match_id.to_string(),
        seats: (seat(0), seat(1)),
        outcome: TerminalOutcome { winner, reason: GameOverReason::Disconnect },
        turns: 1,
        at: now_ms(),
        last_boards: None,
        final_hash: None,
        conduct: Vec::new(),
    }
}

async fn write(app: &Arc<App>, input: RecordResultInput) {
    let match_id = input.match_id.clone();
    record_result(app, input).await.expect("the result is written");
    app.matches.stop(&match_id).await;
}

async fn no_show(app: &Arc<App>, match_id: &str, away: &str) {
    let input = no_show_input(app, match_id, away).await;
    write(app, input).await;
}

async fn conduct_of(app: &App, token_id: &str) -> Vec<BotConductRow> {
    q!(app, bot_conduct_for_token(token_id))
}

async fn standing_of(app: &App, token_id: &str) -> BotStanding {
    q!(app, bot_standing_get(token_id)).expect("the token's standing").standing
}

/// `games` clean wins of `token_id` against people, the first `objected` of them objected to.
async fn seed_games(app: &App, token_id: &str, games: usize, objected: usize) {
    for n in 0..games {
        let row = BotConductRow {
            match_id: uuid(9_413_000 + u32::try_from(n).expect("a count")),
            seat: PlayerId::P1,
            token_id: token_id.to_string(),
            refused: 0,
            too_fast: 0,
            expired: 0,
            malformed: 0,
            recorded_at: now_ms(),
            actions_sent: 40,
            turns: 10,
            clock_turns: 0,
            idle_turns: 0,
            ending: Some(GameEnding::Win),
            ended_turn: Some(20),
            vs_person: true,
            objected: n < objected,
        };
        fake_lock(app).await.tables.bot_conduct.push(row);
    }
}

/// The admitted `bot` and a new person, paired in unranked: a loss moves no rating a later pairing reads.
async fn pair_casual(app: &Arc<App>, bot: &Bot, n: u32) -> (Account, String) {
    let rival = person(app, n, &format!("Rival{n}")).await;
    opt_in(app, &rival, true).await;
    assert_eq!(bot_queue(app, bot, "casual").await.0, 200);
    relink(app, &bot.owner.id, "ip-bot").await;
    let (status, body) = person_queue(app, &rival, false).await;
    assert_eq!(status, 200, "{body}");
    let match_id = in_match(app, &rival.id).await.expect("paired");
    (rival, match_id)
}

#[tokio::test]
async fn r9413000_no_shows_past_the_limit_throttle_the_token() {
    let (app, _) = bot_app().await;
    let bot = bot_of(&app, account(&app, 2, "Owner").await).await;
    admit(&app, &bot).await;
    // The fewest no-shows that reach the abandon limit over the smallest judged window.
    let limit = usize::try_from(BOT_ABANDON_BREACH_PERMILLE).expect("a share");
    let needed = (limit * BOT_CONDUCT_MIN_GAMES).div_ceil(1_000);
    seed_games(&app, &bot.token_id, BOT_CONDUCT_MIN_GAMES - needed, 0).await;

    for n in 0..needed {
        assert_eq!(standing_of(&app, &bot.token_id).await, BotStanding::Good, "before no-show {n}");
        let (_, match_id) = pair_casual(&app, &bot, 3 + u32::try_from(n).expect("a count")).await;
        no_show(&app, &match_id, &bot.owner.id).await;
    }
    assert_eq!(standing_of(&app, &bot.token_id).await, BotStanding::Throttled);
}

#[tokio::test]
async fn r9413000_report_bot_on_a_no_show_marks_it_objected_and_reassesses() {
    let (app, _) = bot_app().await;
    let bot = bot_of(&app, account(&app, 2, "Owner").await).await;
    admit(&app, &bot).await;
    seed_games(&app, &bot.token_id, BOT_CONDUCT_MIN_GAMES - 1, 1).await;
    let (rival, match_id) = pair_casual(&app, &bot, 3).await;
    no_show(&app, &match_id, &bot.owner.id).await;
    assert_ne!(standing_of(&app, &bot.token_id).await, BotStanding::Throttled, "one objection is allowed");

    let path = format!("/api/matches/{match_id}/report-bot");
    let (status, body) = api(&app, "POST", &path, &rival.token, Value::Null).await;
    assert_eq!(status, 204, "{body}");
    let rows = conduct_of(&app, &bot.token_id).await;
    let row = rows.iter().find(|row| row.match_id == match_id).expect("the no-show's row");
    assert!(row.objected, "{row:?}");
    assert_eq!(standing_of(&app, &bot.token_id).await, BotStanding::Throttled);
}

#[tokio::test]
async fn r9413000_a_repeated_result_adds_nothing() {
    let (app, _) = bot_app().await;
    let (bot, _, match_id) = ranked_game(&app).await;
    let input = no_show_input(&app, &match_id, &bot.owner.id).await;
    write(&app, input.clone()).await;
    let first = conduct_of(&app, &bot.token_id).await;
    assert_eq!(first.len(), 1, "{first:?}");
    write(&app, input).await;
    assert_eq!(conduct_of(&app, &bot.token_id).await, first);
}

#[tokio::test]
async fn r9413000_a_revoked_expired_or_suspended_token_has_no_abandon() {
    for lost in [
        Lost::Revoked,
        Lost::Expired,
        Lost::Standing(BotStanding::Probation),
        Lost::Standing(BotStanding::Throttled),
        Lost::Standing(BotStanding::Suspended),
        Lost::Standing(BotStanding::Disabled),
    ] {
        let (app, _) = bot_app().await;
        let (bot, _, match_id) = ranked_game(&app).await;
        lose(&app, &bot, lost).await;
        no_show(&app, &match_id, &bot.owner.id).await;
        assert!(conduct_of(&app, &bot.token_id).await.is_empty(), "{lost:?}");
    }
    // An account that may not play is refused the seat too.
    let (app, _) = bot_app().await;
    let (bot, _, match_id) = ranked_game(&app).await;
    for profile in &mut fake_lock(&app).await.tables.profiles {
        if profile.id == bot.owner.id {
            profile.status = ProfileStatus::Banned;
        }
    }
    no_show(&app, &match_id, &bot.owner.id).await;
    assert!(conduct_of(&app, &bot.token_id).await.is_empty(), "banned");

    // The control: a token on watch may still take the seat.
    let (app, _) = bot_app().await;
    let (bot, _, match_id) = ranked_game(&app).await;
    set_standing(&app, &bot.token_id, BotStanding::Watch).await;
    no_show(&app, &match_id, &bot.owner.id).await;
    assert_eq!(conduct_of(&app, &bot.token_id).await.len(), 1, "watch");
}

#[tokio::test]
async fn r9413000_a_no_show_in_a_conquest_game_is_counted() {
    let (app, _) = bot_app().await;
    let (bot, rival, series_id) = conquest(&app).await;
    let pick = json!({ "slot": 0 });
    let path = format!("/api/series/{series_id}/pick");
    let (status, body) = api(&app, "POST", &path, &rival.token, pick.clone()).await;
    assert_eq!(status, 200, "{body}");
    let path = format!("/api/bot/v1/series/{series_id}/pick");
    let (status, _, body) = bot_call(&app, "POST", &path, &bot.token, pick, None).await;
    assert_eq!(status, 200, "{body}");
    let game = in_match(&app, &rival.id).await.expect("the first game");
    assert!(q!(app, bot_people_seats_of_match(&game)).is_empty(), "the series alone is bound");
    no_show(&app, &game, &bot.owner.id).await;

    let rows = conduct_of(&app, &bot.token_id).await;
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!((rows[0].ending, rows[0].vs_person), (Some(GameEnding::Abandon), true), "{rows:?}");
}

#[tokio::test]
async fn r9413000_a_no_show_is_filed_on_its_home_seat_after_a_swap() {
    let (app, _) = bot_app().await;
    let (bot, _, match_id) = ranked_game(&app).await;
    let mut input = no_show_input(&app, &match_id, &bot.owner.id).await;
    // R677: each account now plays the other's engine seat, as a Glitch leaves them.
    std::mem::swap(&mut input.seats.0.profile_id, &mut input.seats.1.profile_id);
    input.outcome.winner = if input.outcome.winner == Winner::P1 { Winner::P2 } else { Winner::P1 };
    write(&app, input).await;

    let home =
        if match_of(&app, &match_id).await.players.0 == bot.owner.id { PlayerId::P1 } else { PlayerId::P2 };
    let rows = conduct_of(&app, &bot.token_id).await;
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!((rows[0].seat, rows[0].ending), (home, Some(GameEnding::Abandon)), "{rows:?}");
}

#[tokio::test]
async fn r9413000_two_people_ending_by_disconnect_write_no_conduct() {
    let (app, _) = bot_app().await;
    let ada = person(&app, 2, "Ada").await;
    let bea = person(&app, 3, "Bea").await;
    for who in [&ada, &bea] {
        let (status, body) = person_queue(&app, who, true).await;
        assert_eq!(status, 200, "{body}");
    }
    let match_id = in_match(&app, &bea.id).await.expect("paired");
    no_show(&app, &match_id, &ada.id).await;
    assert!(q!(app, results_get_by_match(&match_id)).is_some());
    assert!(fake_lock(&app).await.tables.bot_conduct.is_empty());
}
