//! The qualifier and the Bot Arena (SPEC §9.14, #7861): a qualifier's start and its house bot (R7861003),
//! qualifying through its results (R7861000, R7861001), the arena queue's pairing and house fill (R7861004,
//! R7861005), the account's caps (R7861006), the arena ladder beside the human one (R7861007), the pay
//! (R7861008), the public leaderboard (R7861009), the token-bound seat and churn (R7861010), a ticket from
//! before a card patch (R8555000), Recently played leaving these games out (R8805000), an account whose bot
//! is playing not being deleted (R8923000), a token's seat writing no last board (R8924000) and a token that
//! never connects (R9413000). The pure rules are `crates/shared/tests/bot_arena.rs`'; the seat check's,
//! `bot_api::seat`'s unit tests.

use std::sync::Arc;

use serde_json::{Value, json};

use jackioh_engine::{Action, ActionBody, GameOverReason, LastBoardEntry, PlayerId, Winner};
use jackioh_server::actor::contracts::{RecordResultInput, TerminalOutcome};
use jackioh_server::actor::ws_server::MatchCredential;
use jackioh_server::api::collection::grant_entire_catalog;
use jackioh_server::api::results::record_result;
use jackioh_server::app::{App, now_ms};
use jackioh_server::bot_api::arena::{ArenaSweep, house_strength, sweep};
use jackioh_server::bot_api::arena_store::{ArenaMatchRow, ArenaRatingRow};
use jackioh_server::bot_api::conduct::reassess;
use jackioh_server::bot_api::store::{BotConductRow, BotStandingUpdate};
use jackioh_server::config::{
    ARENA_LEADERBOARD_SIZE, BOT_ARENA_CONCURRENT_MAX, BOT_ARENA_GAMES_PER_DAY, BOT_ARENA_WAIT_MS,
    BOT_CONDUCT_MIN_GAMES, BOT_GAME_REFUSED_MAX, BOT_QUALIFY_MIN_WINS, BOT_QUALIFY_STRENGTH, BOT_STRENGTHS,
    BOT_SUSPENSION_BASE_MS, BOT_THROTTLE_CLEAN_GAMES, BOT_THROTTLED_GAMES_PER_HOUR, JLORE_GAMES_DAILY_CAP,
    MAX_SAVED_DECKS,
};
use jackioh_server::db::store::{BotDeck, LastBoardKind, MatchActionRow, MatchRow, MatchSeat, NewBot};
use jackioh_server::economy::store::{JloreGrant, JloreReason};
use jackioh_server::ranked::glicko2::Glicko;
use jackioh_shared::bot_arena::{
    ARENA_START, ArenaKind, ArenaTicketStatus, day_start, house_glicko, rate_arena_game,
};
use jackioh_shared::bot_conduct::{BotStanding, GameEnding};

use super::bot_conduct::clean as conduct_clean;
use crate::actor::match_starts::assert_waits_for_the_start;
use crate::support::common::{api_expect, bot_app, bot_call, mint_bot};
use crate::support::deps::call;
use crate::support::store::{
    Account, account, fail_on, fake_lock, from, hold_after, q, record_calls, stop_failing, uuid,
};

const ARENA: &[&str] = &["play:arena", "account:read"];

fn pool() -> Vec<String> {
    jackioh_cards::register_all();
    jackioh_cards::CATALOG
        .values()
        .filter(|def| !def.token && jackioh_engine::set_ships(def.set))
        .map(|def| def.id.clone())
        .collect()
}

fn a_deck(slot: usize) -> Vec<String> {
    let size = usize::try_from(jackioh_engine::config::DECK_SIZE).expect("a deck size");
    pool()[slot * size..(slot + 1) * size].to_vec()
}

/// An account with a legal saved deck and one arena token.
pub(super) struct Owner {
    account: Account,
    pub(super) token: String,
    pub(super) token_id: String,
    deck_id: String,
}

async fn owner(app: &Arc<App>, account: Account, n: u32) -> Owner {
    grant_entire_catalog(app, &account.id, None).await.expect("the launch grant");
    let deck_id = uuid(7_861_000 + n);
    let now = now_ms();
    q!(
        app,
        decks_upsert(
            &from(json!({
                "id": deck_id,
                "profileId": account.id,
                "name": "Arena",
                "cards": a_deck(0),
                "portrait": null,
                "catalogVersion": app.catalog.version,
                "createdAt": now,
                "updatedAt": now,
            })),
            MAX_SAVED_DECKS as i64,
        )
    );
    let token = mint_bot(app, &account, ARENA).await;
    let token_id = q!(app, bot_tokens_list(&account.id))
        .into_iter()
        .max_by_key(|token| token.created_at)
        .expect("the minted token")
        .id;
    Owner { account, token, token_id, deck_id }
}

pub(super) async fn bench() -> (Arc<App>, Owner) {
    let (app, first) = bot_app().await;
    let first = owner(&app, first, 1).await;
    (app, first)
}

/// A house bot of the pool at `strength`, dealt a deck for this catalog.
async fn house(app: &App, n: u32, strength: usize) -> String {
    let id = uuid(7_861_100 + n);
    let new: NewBot = from(json!({
        "profileId": id,
        "strength": strength,
        "speed": 1.0,
        "persona": "balanced",
        "activeFromHour": 0,
        "activeHours": 24,
        "decks": [],
        "decksCatalogVersion": null,
        "createdAt": now_ms() - 30 * 86_400_000_i64,
        "seedRating": BOT_STRENGTHS[strength].seed_rating,
    }));
    q!(app, bots_create(&new));
    let decks = vec![BotDeck {
        cards: a_deck(1),
        portrait: jackioh_engine::pick_portrait_from_seed("bot-deck").to_string(),
        slots: None,
    }];
    q!(app, bots_set_decks(&id, &decks, &app.catalog.version));
    id
}

pub(super) async fn set_standing(app: &App, token_id: &str, standing: BotStanding) {
    let update = BotStandingUpdate {
        standing,
        strikes: 0,
        suspended_until: None,
        standing_since: 0,
        reasons: Vec::new(),
    };
    q!(app, bot_standing_set(token_id, &update));
}

async fn standing_of(app: &App, token_id: &str) -> BotStanding {
    q!(app, bot_standing_get(token_id)).expect("the token's standing").standing
}

async fn qualify(app: &Arc<App>, o: &Owner) -> (u16, Value) {
    let (status, _, body) =
        bot_call(app, "POST", "/api/bot/v1/qualify", &o.token, json!({ "deckId": o.deck_id }), None).await;
    (status, body)
}

pub(super) async fn enqueue(app: &Arc<App>, o: &Owner) -> (u16, Value) {
    let (status, _, body) =
        bot_call(app, "POST", "/api/bot/v1/arena/queue", &o.token, json!({ "deckId": o.deck_id }), None)
            .await;
    (status, body)
}

async fn arena_row(app: &App, match_id: &str) -> ArenaMatchRow {
    q!(app, bot_arena_matches_get(match_id)).expect("the arena row")
}

async fn match_of(app: &App, match_id: &str) -> MatchRow {
    q!(app, matches_get(match_id)).expect("the match row")
}

/// The card on an account's saved board before a game, and the card each seat's board holds as it ends.
pub(super) const EARLIER_CARD: &str = "core-096";
pub(super) const ENDED_CARDS: [&str; 2] = ["core-012", "core-025"];

/// A board of the one card.
pub(super) fn board(def_id: &str) -> Vec<LastBoardEntry> {
    from(json!([{ "defId": def_id, "radiant": false }]))
}

pub(super) async fn save_board(app: &App, profile_id: &str, def_id: &str) {
    q!(app, last_boards_put(profile_id, LastBoardKind::Server, &board(def_id), now_ms()));
}

pub(super) async fn saved_board(app: &App, profile_id: &str) -> Option<Vec<LastBoardEntry>> {
    q!(app, last_boards_get(profile_id, LastBoardKind::Server))
}

/// Records `match_id`'s result: `winner` (an account) wins by concession, the token seats' conduct clean.
async fn finish(app: &Arc<App>, match_id: &str, winner: &str) {
    let row = match_of(app, match_id).await;
    let arena = arena_row(app, match_id).await;
    let seat = |at: usize| MatchSeat {
        profile_id: [&row.players.0, &row.players.1][at].clone(),
        player: [jackioh_engine::PlayerId::P1, jackioh_engine::PlayerId::P2][at],
        deck: [&row.decks.0, &row.decks.1][at].clone(),
        portrait: None,
        deck_slots: None,
    };
    let winner_seat = if row.players.0 == winner { Winner::P1 } else { Winner::P2 };
    let at = now_ms();
    let conduct: Vec<BotConductRow> =
        [(&arena.seats.0, jackioh_engine::PlayerId::P1), (&arena.seats.1, jackioh_engine::PlayerId::P2)]
            .into_iter()
            .filter_map(|(seat, player)| seat.as_ref().map(|seat| (seat, player)))
            .map(|(seat, player)| BotConductRow {
                match_id: match_id.to_string(),
                seat: player,
                token_id: seat.token_id.clone(),
                refused: 0,
                too_fast: 0,
                expired: 0,
                malformed: 0,
                recorded_at: at,
                actions_sent: 40,
                turns: 10,
                clock_turns: 0,
                idle_turns: 0,
                ending: Some(if seat.owner_id == winner { GameEnding::Win } else { GameEnding::Loss }),
                ended_turn: Some(20),
                vs_person: false,
                objected: false,
            })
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

fn match_id_of(body: &Value) -> String {
    body["matchId"].as_str().unwrap_or_else(|| panic!("a match id: {body}")).to_string()
}

#[tokio::test]
async fn r7861003_a_qualifier_meets_the_weakest_free_house_bot_at_the_qualifier_strength() {
    let (app, o) = bench().await;
    let (status, body) = qualify(&app, &o).await;
    assert_eq!(status, 503, "no house bot is free: {body}");

    let strong = house(&app, 1, BOT_STRENGTHS.len() - 1).await;
    let weak = house(&app, 2, 1).await;
    let (status, body) = qualify(&app, &o).await;
    assert_eq!(status, 200, "{body}");
    let match_id = match_id_of(&body);
    let row = match_of(&app, &match_id).await;
    assert_eq!((row.ranked, row.mode), (Some(false), Some(jackioh_server::db::store::QueueMode::Bo1)));
    assert!(row.players.0 == weak || row.players.1 == weak, "the weakest free bot: {:?}", row.players);
    assert!(row.players.0 != strong && row.players.1 != strong);
    let arena = arena_row(&app, &match_id).await;
    assert_eq!((arena.kind, arena.house_bot_id.as_deref()), (ArenaKind::Qualifier, Some(weak.as_str())));
    let token_seat = arena.seats.0.as_ref().or(arena.seats.1.as_ref()).expect("the token's seat");
    assert_eq!(token_seat.token_id, o.token_id);
    let loadouts = row.loadouts.expect("the frozen loadouts");
    let token_p1 = row.players.0 == o.account.id;
    assert_eq!((loadouts.0.automated, loadouts.1.automated), (token_p1, !token_p1), "only the token's seat");
    // The bot plays at the qualifier's strength whatever its own, now and in a rebuilt actor.
    let strength = {
        let mut tx = app.db.begin(None).await.expect("a transaction");
        let strength = house_strength(&mut tx, &match_id).await.expect("the read");
        tx.commit().await.expect("the commit");
        strength
    };
    assert_eq!(strength, Some(BOT_QUALIFY_STRENGTH));
    // R7861010: the game holds no seat of the owner's account.
    let profile = q!(app, profiles_get_by_id(&o.account.id)).expect("the owner");
    assert_eq!(profile.in_match_id, None);
    assert!(app.seats.of(&o.account.id).is_none(), "the ledger holds no seat of the owner");

    // A token past probation plays no qualifier.
    set_standing(&app, &o.token_id, BotStanding::Good).await;
    let (status, body) = qualify(&app, &o).await;
    assert_eq!((status, body["error"]["code"].as_str()), (403, Some("bot_forbidden")), "{body}");
}

#[tokio::test]
async fn r7861001_three_qualifier_wins_move_probation_to_good_and_r7861008_a_qualifier_pays_nothing() {
    let (mut app, o) = bench().await;
    Arc::get_mut(&mut app).expect("one handle").economy_live = true;
    let bot = house(&app, 1, 0).await;
    for game in 1..=BOT_QUALIFY_MIN_WINS {
        assert_eq!(standing_of(&app, &o.token_id).await, BotStanding::Probation, "before win {game}");
        let (status, body) = qualify(&app, &o).await;
        assert_eq!(status, 200, "{body}");
        finish(&app, &match_id_of(&body), &o.account.id).await;
        let paid: i64 = q!(app, economy_ledger_get(&o.account.id))
            .jlore
            .iter()
            .filter(|grant| grant.reason == JloreReason::Game)
            .map(|grant| grant.delta)
            .sum();
        assert_eq!(paid, 0, "a qualifier pays nothing");
    }
    assert_eq!(standing_of(&app, &o.token_id).await, BotStanding::Good);
    let (status, _, body) = bot_call(&app, "GET", "/api/bot/v1/qualify", &o.token, Value::Null, None).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["standing"], json!("good"));
    assert_eq!(body["progress"]["wins"], json!(BOT_QUALIFY_MIN_WINS));
    assert_eq!(body["progress"]["qualified"], json!(true));
    // A reassessment after it keeps Good: the window still holds the qualifier's games.
    reassess(&app, &o.token_id, now_ms()).await;
    assert_eq!(standing_of(&app, &o.token_id).await, BotStanding::Good);
    assert_eq!(q!(app, profiles_get_by_id(&bot)).expect("the bot").in_match_id, None, "each game let it go");
}

#[tokio::test]
async fn r7861004_the_arena_never_pairs_one_owners_tokens_or_a_linked_cluster() {
    let (app, a) = bench().await;
    set_standing(&app, &a.token_id, BotStanding::Good).await;
    // A second token of the same account.
    let second_token = mint_bot(&app, &a.account, ARENA).await;
    let second_id = q!(app, bot_tokens_list(&a.account.id))
        .into_iter()
        .find(|token| token.id != a.token_id)
        .expect("the second token")
        .id;
    set_standing(&app, &second_id, BotStanding::Good).await;
    let same =
        Account { id: a.account.id.clone(), name: a.account.name.clone(), token: a.account.token.clone() };
    let a2 = Owner { account: same, token: second_token, token_id: second_id, deck_id: a.deck_id.clone() };
    let (status, body) = enqueue(&app, &a).await;
    assert_eq!((status, body["status"].as_str()), (200, Some("open")), "{body}");
    let (status, body) = enqueue(&app, &a2).await;
    assert_eq!((status, body["status"].as_str()), (200, Some("open")), "one owner's tokens: {body}");

    // Another account, its requests from the same address: a linked cluster.
    let b = owner(&app, account(&app, 2, "Linked").await, 2).await;
    set_standing(&app, &b.token_id, BotStanding::Good).await;
    let (status, body) = enqueue(&app, &b).await;
    assert_eq!((status, body["status"].as_str()), (200, Some("open")), "one address: {body}");
    assert!(sweep(&app, now_ms()).await.expect("a sweep").started.is_empty());

    // Unlinked: B's addresses are its own.
    {
        let mut data = fake_lock(&app).await;
        for token in data.tables.bot_tokens.iter_mut().filter(|token| token.profile_id == b.account.id) {
            token.last_ip_hash = Some("ip-b".to_string());
        }
        for ticket in
            data.tables.bot_arena_tickets.iter_mut().filter(|ticket| ticket.profile_id == b.account.id)
        {
            ticket.ip_hash = Some("ip-b".to_string());
        }
    }
    let report = sweep(&app, now_ms()).await.expect("a sweep");
    assert_eq!(report.started.len(), 1, "{report:?}");
    let arena = arena_row(&app, &report.started[0]).await;
    let mut owners: Vec<String> =
        [&arena.seats.0, &arena.seats.1].into_iter().flatten().map(|seat| seat.owner_id.clone()).collect();
    owners.sort();
    let mut expected = vec![a.account.id.clone(), b.account.id.clone()];
    expected.sort();
    assert_eq!(owners, expected, "the oldest A ticket meets B");
    assert_eq!(arena.house_bot_id, None);
    let row = match_of(&app, &report.started[0]).await;
    let loadouts = row.loadouts.expect("the loadouts");
    assert_eq!((loadouts.0.automated, loadouts.1.automated), (true, true));
    let (_, _, body) = bot_call(&app, "GET", "/api/bot/v1/arena/queue", &b.token, Value::Null, None).await;
    assert_eq!(body["status"], json!("matched"));
    assert_eq!(body["matchId"], json!(report.started[0]));
}

/// A sweep reads every waiting owner's tokens in one query; what it decides is what a query per owner
/// decided: an owner's second token joins its cluster, a token that can no longer play is let go.
#[tokio::test]
async fn a_sweep_reads_every_owners_tokens_once_and_decides_as_before() {
    let (app, a) = bench().await;
    set_standing(&app, &a.token_id, BotStanding::Good).await;
    let second_token = mint_bot(&app, &a.account, ARENA).await;
    let second_id = q!(app, bot_tokens_list(&a.account.id))
        .into_iter()
        .find(|token| token.id != a.token_id)
        .expect("the second token")
        .id;
    set_standing(&app, &second_id, BotStanding::Good).await;
    let a2 = Owner {
        account: Account {
            id: a.account.id.clone(),
            name: a.account.name.clone(),
            token: a.account.token.clone(),
        },
        token: second_token,
        token_id: second_id,
        deck_id: a.deck_id.clone(),
    };
    let b = owner(&app, account(&app, 2, "Bea").await, 2).await;
    let c = owner(&app, account(&app, 3, "Cy").await, 3).await;
    set_standing(&app, &b.token_id, BotStanding::Good).await;
    set_standing(&app, &c.token_id, BotStanding::Good).await;
    for token in [&a, &a2, &b, &c] {
        let (status, body) = enqueue(&app, token).await;
        assert_eq!((status, body["status"].as_str()), (200, Some("open")), "{body}");
    }
    // C's only token is revoked after its ticket opened: its ticket is let go.
    assert!(q!(app, bot_tokens_revoke(&c.account.id, &c.token_id, now_ms())));
    let calls = record_calls(&app).await;
    let reads = |name: &str| calls.lock().expect("the log").iter().filter(|call| *call == name).count();

    // One address for A and B: a cluster, so nothing starts; C's ticket is cancelled.
    let report = sweep(&app, now_ms()).await.expect("a sweep");
    assert!(report.started.is_empty(), "{report:?}");
    assert_eq!(report.cancelled.len(), 1, "{report:?}");
    assert_eq!((reads("botTokens.list"), reads("botTokens.listOf")), (0, 1));

    // B on an address of its own meets A.
    {
        let mut data = fake_lock(&app).await;
        for token in data.tables.bot_tokens.iter_mut().filter(|token| token.profile_id == b.account.id) {
            token.last_ip_hash = Some("ip-b".to_string());
        }
        for ticket in
            data.tables.bot_arena_tickets.iter_mut().filter(|ticket| ticket.profile_id == b.account.id)
        {
            ticket.ip_hash = Some("ip-b".to_string());
        }
    }
    let report = sweep(&app, now_ms()).await.expect("a sweep");
    assert_eq!(report.started.len(), 1, "{report:?}");
    assert!(report.cancelled.is_empty(), "{report:?}");
    assert_eq!((reads("botTokens.list"), reads("botTokens.listOf")), (0, 2));
}

/// R7861004: an insert that loses the race on `bot_arena_tickets_open_key` answers the documented 409
/// with the winner's ticket, never a 500.
#[tokio::test]
async fn r7861004_a_queue_insert_that_loses_the_race_answers_already_queued_with_the_winners_ticket() {
    use jackioh_server::bot_api::arena_store::ArenaTicketRow;
    use jackioh_server::db::fake::{CallOutcome, FakeTables};
    use std::sync::atomic::{AtomicBool, Ordering};

    let (app, o) = bench().await;
    set_standing(&app, &o.token_id, BotStanding::Good).await;
    let rival_id = uuid(7_861_999);
    let profile_id = o.account.id.clone();
    let catalog_version = app.catalog.version.clone();
    let deck_cards = a_deck(0);
    let raced = Arc::new(AtomicBool::new(false));
    {
        let mut data = fake_lock(&app).await;
        let raced = Arc::clone(&raced);
        let hook_rival = rival_id.clone();
        let (token_id, profile_id, catalog_version, deck_cards) =
            (o.token_id.clone(), profile_id.clone(), catalog_version.clone(), deck_cards.clone());
        data.before_call = Some(Arc::new(move |method: &str, tables: &mut FakeTables| {
            // `check_caps`'s own transaction: it commits, after the open-ticket read check and before
            // the insert, so the rival is the committed winner the insert loses to.
            if method == "botArena.held" && !raced.swap(true, Ordering::SeqCst) {
                tables.bot_arena_tickets.push(ArenaTicketRow {
                    id: hook_rival.clone(),
                    token_id: token_id.clone(),
                    profile_id: profile_id.clone(),
                    rating: ARENA_START.rating,
                    deck: jackioh_shared::deck::FrozenDeck {
                        name: "Arena".to_string(),
                        cards: deck_cards.clone(),
                        portrait: None,
                        slots: None,
                    },
                    catalog_version: catalog_version.clone(),
                    ip_hash: None,
                    enqueued_at: now_ms(),
                    status: ArenaTicketStatus::Open,
                    match_id: None,
                    closed_at: None,
                });
            }
            CallOutcome::Proceed
        }));
    }

    let (status, body) = enqueue(&app, &o).await;
    fake_lock(&app).await.before_call = None;

    assert_eq!(status, 409, "{body}");
    assert_eq!(body["error"]["code"], json!("already_queued"), "{body}");
    assert_eq!(body["error"]["details"]["ticketId"], json!(rival_id), "{body}");
    let open = q!(app, bot_arena_tickets_open());
    assert_eq!(open.len(), 1, "no second open row: {open:?}");
    assert_eq!(open[0].id, rival_id);
    let latest = q!(app, bot_arena_tickets_latest(&o.token_id)).expect("the ticket");
    assert_eq!((latest.id, latest.status), (rival_id.clone(), ArenaTicketStatus::Open));
    let (status, _, body) =
        bot_call(&app, "GET", "/api/bot/v1/arena/queue", &o.token, Value::Null, None).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["status"], json!("open"), "{body}");
    assert_eq!(body["ticketId"], json!(rival_id), "{body}");
}

#[tokio::test]
async fn r7861005_a_house_bot_fills_the_seat_after_the_wait() {
    let (app, o) = bench().await;
    set_standing(&app, &o.token_id, BotStanding::Good).await;
    let strongest = BOT_STRENGTHS.len() - 1;
    let weakest = house(&app, 1, 0).await;
    let top = house(&app, 2, strongest).await;
    let (status, body) = enqueue(&app, &o).await;
    assert_eq!((status, body["status"].as_str()), (200, Some("open")), "{body}");
    let enqueued = q!(app, bot_arena_tickets_open())[0].enqueued_at;
    assert!(sweep(&app, enqueued + BOT_ARENA_WAIT_MS - 1).await.expect("a sweep").started.is_empty());
    let report = sweep(&app, enqueued + BOT_ARENA_WAIT_MS).await.expect("a sweep");
    assert_eq!(report.started.len(), 1, "{report:?}");
    let arena = arena_row(&app, &report.started[0]).await;
    let gap = |strength: usize| (house_glicko(strength).rating - ARENA_START.rating).abs();
    let nearest = if gap(0) <= gap(strongest) { &weakest } else { &top };
    assert_eq!(arena.house_bot_id.as_ref(), Some(nearest), "the house bot rated nearest the ticket");
    assert_eq!(arena.kind, ArenaKind::Arena);
    let ticket = q!(app, bot_arena_tickets_latest(&o.token_id)).expect("the ticket");
    assert_eq!(
        (ticket.status, ticket.match_id.as_ref()),
        (ArenaTicketStatus::Matched, Some(&report.started[0]))
    );
}

#[tokio::test]
async fn r7861006_the_concurrency_and_daily_caps() {
    let (app, o) = bench().await;
    for n in 0..=BOT_ARENA_CONCURRENT_MAX {
        house(&app, n, 0).await;
    }
    for _ in 0..BOT_ARENA_CONCURRENT_MAX {
        let (status, body) = qualify(&app, &o).await;
        assert_eq!(status, 200, "{body}");
    }
    let (status, body) = qualify(&app, &o).await;
    assert_eq!(status, 409, "the concurrency cap: {body}");
    // Arena tickets count with them.
    set_standing(&app, &o.token_id, BotStanding::Good).await;
    let (status, body) = enqueue(&app, &o).await;
    assert_eq!(status, 409, "a ticket too: {body}");

    // The daily cap: the account's games started this UTC day, finished or not.
    {
        let mut data = fake_lock(&app).await;
        for game in &mut data.tables.bot_arena_matches {
            game.finished_at = Some(now_ms());
        }
        let today = data.tables.bot_arena_matches[0].clone();
        let more =
            usize::try_from(BOT_ARENA_GAMES_PER_DAY).expect("a cap") - data.tables.bot_arena_matches.len();
        for n in 0..more {
            data.tables
                .bot_arena_matches
                .push(ArenaMatchRow { match_id: format!("earlier-{n}"), ..today.clone() });
        }
    }
    let (status, _, body) =
        bot_call(&app, "POST", "/api/bot/v1/arena/queue", &o.token, json!({ "deckId": o.deck_id }), None)
            .await;
    assert_eq!(status, 429, "the daily cap: {body}");
    assert!(body["error"]["details"]["retryAfterMs"].as_i64().is_some_and(|wait| wait > 0), "{body}");
}

/// Another token of `o`'s account (not `o` or one of `known`), on the same deck, still to qualify.
async fn sibling(app: &Arc<App>, o: &Owner, known: &[&Owner]) -> Owner {
    let token = mint_bot(app, &o.account, ARENA).await;
    let token_id = q!(app, bot_tokens_list(&o.account.id))
        .into_iter()
        .map(|token| token.id)
        .find(|id| *id != o.token_id && known.iter().all(|k| *id != k.token_id))
        .expect("the second token");
    let account =
        Account { id: o.account.id.clone(), name: o.account.name.clone(), token: o.account.token.clone() };
    Owner { account, token, token_id, deck_id: o.deck_id.clone() }
}

/// Leaves `o`'s account with `started` finished games begun today and nothing held.
async fn started_today(app: &Arc<App>, o: &Owner, started: i64) {
    house(app, 0, 0).await;
    let (status, body) = qualify(app, o).await;
    assert_eq!(status, 200, "{body}");
    let mut data = fake_lock(app).await;
    for game in &mut data.tables.bot_arena_matches {
        game.finished_at = Some(now_ms());
    }
    let today = data.tables.bot_arena_matches[0].clone();
    let more = usize::try_from(started).expect("a count") - data.tables.bot_arena_matches.len();
    for n in 0..more {
        data.tables
            .bot_arena_matches
            .push(ArenaMatchRow { match_id: format!("earlier-{n}"), ..today.clone() });
    }
}

#[tokio::test]
async fn r7861006_an_open_ticket_counts_toward_the_daily_cap() {
    let (app, first) = bench().await;
    started_today(&app, &first, BOT_ARENA_GAMES_PER_DAY as i64 - 1).await;
    set_standing(&app, &first.token_id, BotStanding::Good).await;
    let (status, body) = enqueue(&app, &first).await;
    assert_eq!(status, 200, "the 200th start: {body}");

    // One ticket waits, so the account has begun 200 games for the day: its other token starts no more.
    let second = sibling(&app, &first, &[]).await;
    let unqualified = sibling(&app, &first, &[&second]).await;
    set_standing(&app, &second.token_id, BotStanding::Good).await;
    for (what, (status, body)) in
        [("queue", enqueue(&app, &second).await), ("qualify", qualify(&app, &unqualified).await)]
    {
        assert_eq!(status, 429, "{what} beside an open ticket: {body}");
        assert_eq!(body["error"]["code"], "rate_limited", "{what}: {body}");
        assert!(body["error"]["details"]["retryAfterMs"].as_i64().is_some_and(|wait| wait > 0), "{body}");
    }
}

#[tokio::test]
async fn r7861006_one_place_under_the_daily_cap_still_passes_beside_an_open_ticket() {
    let (app, first) = bench().await;
    started_today(&app, &first, BOT_ARENA_GAMES_PER_DAY as i64 - 2).await;
    set_standing(&app, &first.token_id, BotStanding::Good).await;
    let (status, body) = enqueue(&app, &first).await;
    assert_eq!(status, 200, "{body}");
    let second = sibling(&app, &first, &[]).await;
    set_standing(&app, &second.token_id, BotStanding::Good).await;
    let (status, body) = enqueue(&app, &second).await;
    assert_eq!(status, 200, "198 started and one ticket leave the 200th place: {body}");
    let third = sibling(&app, &first, &[&second]).await;
    set_standing(&app, &third.token_id, BotStanding::Good).await;
    let (status, body) = enqueue(&app, &third).await;
    assert_eq!(status, 429, "and now 200 are counted: {body}");
}

#[tokio::test]
async fn r7861007_an_arena_result_moves_the_arena_ladder_and_no_human_rating_and_r7861008_pays_under_the_shared_cap()
 {
    let (mut app, o) = bench().await;
    Arc::get_mut(&mut app).expect("one handle").economy_live = true;
    set_standing(&app, &o.token_id, BotStanding::Good).await;
    let bot = house(&app, 1, 0).await;
    let before = q!(app, profiles_get_by_id(&o.account.id)).expect("the owner");
    let bot_before =
        q!(app, bots_list()).into_iter().find(|row| row.profile_id == bot).expect("the bot").rating;
    // Earlier games today left 3 Jlore of the account's daily cap.
    let grant = JloreGrant {
        profile_id: o.account.id.clone(),
        delta: JLORE_GAMES_DAILY_CAP - 3,
        reason: JloreReason::Game,
        reference: Some("earlier-game".to_string()),
        dev: false,
        at: now_ms(),
    };
    q!(app, economy_jlore_grant(&grant));

    enqueue(&app, &o).await;
    let enqueued = q!(app, bot_arena_tickets_open())[0].enqueued_at;
    let match_id = sweep(&app, enqueued + BOT_ARENA_WAIT_MS).await.expect("a sweep").started.remove(0);
    finish(&app, &match_id, &o.account.id).await;

    let rated: ArenaRatingRow = q!(app, bot_arena_ratings_get(&o.token_id)).expect("the arena rating");
    assert_eq!((rated.games, rated.wins, rated.losses, rated.draws), (1, 1, 0, 0));
    assert!(rated.glicko.rating > ARENA_START.rating, "a win moves it up: {rated:?}");
    let after = q!(app, profiles_get_by_id(&o.account.id)).expect("the owner");
    assert_eq!(
        (after.rating, after.rating_deviation, after.random_rating),
        (before.rating, before.rating_deviation, before.random_rating),
        "no human ladder moves"
    );
    let result = q!(app, results_get_by_match(&match_id)).expect("the result");
    assert_eq!(result.rating_before, result.rating_after, "recorded unrated");
    let bot_after =
        q!(app, bots_list()).into_iter().find(|row| row.profile_id == bot).expect("the bot").rating;
    assert_eq!(bot_after, bot_before, "the house bot's ladder rating stays");
    let (status, _, body) =
        bot_call(&app, "GET", "/api/bot/v1/arena/rating", &o.token, Value::Null, None).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!((body["games"].clone(), body["wins"].clone()), (json!(1), json!(1)));

    // R7861008: paid at the unranked rate, clamped by the cap the account's other games share.
    let paid: Vec<(i64, Option<String>)> = q!(app, economy_ledger_get(&o.account.id))
        .jlore
        .into_iter()
        .filter(|grant| {
            grant.reason == JloreReason::Game && grant.reference.as_deref() != Some("earlier-game")
        })
        .map(|grant| (grant.delta, grant.reference))
        .collect();
    assert_eq!(paid, vec![(3, Some(match_id.clone()))]);
}

#[tokio::test]
async fn an_arena_result_reads_only_its_house_bot_and_rates_against_it() {
    let (app, o) = bench().await;
    set_standing(&app, &o.token_id, BotStanding::Good).await;
    let strongest = BOT_STRENGTHS.len() - 1;
    let houses = [(house(&app, 1, 0).await, 0), (house(&app, 2, strongest).await, strongest)];
    enqueue(&app, &o).await;
    let enqueued = q!(app, bot_arena_tickets_open())[0].enqueued_at;
    let match_id = sweep(&app, enqueued + BOT_ARENA_WAIT_MS).await.expect("a sweep").started.remove(0);
    let arena = arena_row(&app, &match_id).await;
    let playing = arena.house_bot_id.clone().expect("a house bot plays");
    let strength = houses.iter().find(|(id, _)| *id == playing).expect("one of the two").1;
    let other = houses.iter().find(|(id, _)| *id != playing).expect("the other").1;
    // Retired with its game live, it still rates that game.
    q!(app, bots_set_retired(&playing, Some(now_ms())));

    let calls = record_calls(&app).await;
    finish(&app, &match_id, &o.account.id).await;
    let reads = |name: &str| calls.lock().expect("the log").iter().filter(|call| *call == name).count();
    assert_eq!((reads("bots.list"), reads("bots.getMany")), (0, 1));

    let side = usize::from(arena.seats.0.is_none());
    let against = |house: Glicko| {
        let mut sides = [house; 2];
        sides[side] = ARENA_START;
        let rated = rate_arena_game(&sides[0], &sides[1], Some(side));
        [rated.0, rated.1][side]
    };
    let expected = against(house_glicko(strength));
    assert_ne!(expected, against(ARENA_START), "premise: a missed house bot rates differently");
    assert_ne!(expected, against(house_glicko(other)), "premise: so does the wrong one");
    let rated: ArenaRatingRow = q!(app, bot_arena_ratings_get(&o.token_id)).expect("the arena rating");
    assert_eq!(rated.glicko, expected);
}

#[tokio::test]
async fn r7861009_the_public_leaderboard_shows_only_name_owner_and_rating() {
    let (app, o) = bench().await;
    let rival = owner(&app, account(&app, 2, "Rival").await, 2).await;
    let row = |token: &Owner, rating: f64, games: i32| ArenaRatingRow {
        token_id: token.token_id.clone(),
        profile_id: token.account.id.clone(),
        glicko: jackioh_shared::ranked::glicko2::Glicko { rating, ..ARENA_START },
        games,
        wins: games,
        losses: 0,
        draws: 0,
        updated_at: now_ms(),
    };
    q!(app, bot_arena_ratings_put(&row(&o, 1_234.4, 2)));
    q!(app, bot_arena_ratings_put(&row(&rival, 1_500.6, 1)));
    let (status, _, body) = call(&app, "GET", "/api/arena/leaderboard", None, Value::Null).await;
    assert_eq!(status, 200, "{body}");
    let top: Vec<&str> = body.as_object().expect("an object").keys().map(String::as_str).collect();
    assert_eq!(top, vec!["entries"]);
    let entries = body["entries"].as_array().expect("entries");
    for entry in entries {
        let mut keys: Vec<&str> = entry.as_object().expect("an entry").keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(keys, vec!["botName", "ownerUsername", "rating"], "nothing else leaks: {entry}");
    }
    assert_eq!(
        body["entries"],
        json!([
            { "botName": "runner", "ownerUsername": rival.account.name, "rating": 1501 },
            { "botName": "runner", "ownerUsername": o.account.name, "rating": 1234 },
        ])
    );
    // A revoked token leaves it; the board is at most its size.
    let (status, _, _) = call(
        &app,
        "DELETE",
        &format!("/api/account/bots/{}", rival.token_id),
        Some(&rival.account.token),
        Value::Null,
    )
    .await;
    assert_eq!(status, 200);
    let (_, _, body) = call(&app, "GET", "/api/arena/leaderboard", None, Value::Null).await;
    assert_eq!(body["entries"].as_array().map(Vec::len), Some(1));
    assert!(body["entries"].as_array().map_or(0, Vec::len) <= ARENA_LEADERBOARD_SIZE);
}

#[tokio::test]
async fn r7861010_leaving_the_arena_queue_counts_as_churn() {
    let (app, o) = bench().await;
    set_standing(&app, &o.token_id, BotStanding::Good).await;
    let (_, body) = enqueue(&app, &o).await;
    assert_eq!(body["status"], json!("open"), "{body}");
    let (status, _, body) =
        bot_call(&app, "DELETE", "/api/bot/v1/arena/queue", &o.token, Value::Null, None).await;
    assert_eq!((status, body["status"].clone()), (200, json!("cancelled")), "{body}");
    let (status, _, body) =
        bot_call(&app, "DELETE", "/api/bot/v1/arena/queue", &o.token, Value::Null, None).await;
    assert_eq!((status, body["status"].clone()), (200, json!("cancelled")), "a second leave changes nothing");
    let counted = app.bot_tally.take(&o.token_id);
    assert_eq!(counted.iter().map(|row| row.queue_churn).sum::<i32>(), 1, "{counted:?}");
    // A token on probation is refused the queue, and a token without play:arena both routes.
    set_standing(&app, &o.token_id, BotStanding::Probation).await;
    let (status, body) = enqueue(&app, &o).await;
    assert_eq!((status, body["error"]["code"].as_str()), (403, Some("bot_forbidden")), "{body}");
    let reader = mint_bot(&app, &o.account, &["account:read"]).await;
    let (status, _, _) =
        bot_call(&app, "POST", "/api/bot/v1/qualify", &reader, json!({ "deckId": o.deck_id }), None).await;
    assert_eq!(status, 403);
}

// #8441, docs/implicit-states.md state 39 (AR5): a ticket whose token is no longer live is cancelled by the
// sweep (R7861005) before any pairing or house fill, no churn counted, its status `cancelled` with no match.
#[tokio::test]
async fn r7861005_the_sweep_cancels_a_ticket_whose_token_its_owner_revoked() {
    let (app, o) = bench().await;
    set_standing(&app, &o.token_id, BotStanding::Good).await;
    house(&app, 1, 0).await;
    let (status, body) = enqueue(&app, &o).await;
    assert_eq!((status, body["status"].as_str()), (200, Some("open")), "{body}");
    let enqueued = q!(app, bot_arena_tickets_open())[0].enqueued_at;
    let path = format!("/api/account/bots/{}", o.token_id);
    let (status, _, _) = call(&app, "DELETE", &path, Some(&o.account.token), json!({})).await;
    assert_eq!(status, 200);
    let report = sweep(&app, enqueued + BOT_ARENA_WAIT_MS).await.expect("a sweep");
    assert!(report.started.is_empty(), "no house bot for a revoked token: {report:?}");
    let ticket = q!(app, bot_arena_tickets_latest(&o.token_id)).expect("the ticket");
    assert_eq!((ticket.status, ticket.match_id), (ArenaTicketStatus::Cancelled, None));
    assert_eq!(report.cancelled, vec![ticket.id.clone()]);
    assert!(q!(app, bot_arena_tickets_open()).is_empty());
    assert!(app.bot_tally.take(&o.token_id).is_empty(), "the sweep's cancel is no churn");
}

/// #8870, state 39 (AR9): the hour's last place goes while the ticket waits.
#[tokio::test]
async fn r7861005_the_sweep_cancels_a_throttled_tokens_ticket_once_its_hour_is_spent() {
    let (app, o) = bench().await;
    set_standing(&app, &o.token_id, BotStanding::Throttled).await;
    house(&app, 1, 0).await;
    let (status, body) = enqueue(&app, &o).await;
    assert_eq!((status, body["status"].as_str()), (200, Some("open")), "{body}");
    let enqueued = q!(app, bot_arena_tickets_open())[0].enqueued_at;
    for n in 0..BOT_THROTTLED_GAMES_PER_HOUR {
        let mut game = conduct_clean(&uuid(7_861_900 + n), &o.token_id, enqueued + 1);
        game.vs_person = false;
        fake_lock(&app).await.tables.bot_conduct.push(game);
    }
    let report = sweep(&app, enqueued + BOT_ARENA_WAIT_MS).await.expect("a sweep");
    assert!(report.started.is_empty(), "no game past the hour's places: {report:?}");
    let ticket = q!(app, bot_arena_tickets_latest(&o.token_id)).expect("the ticket");
    assert_eq!((ticket.status, ticket.match_id), (ArenaTicketStatus::Cancelled, None));
    assert_eq!(report.cancelled, vec![ticket.id]);
    assert!(app.bot_tally.take(&o.token_id).is_empty(), "the sweep's cancel is no churn");
}

/// #8870, state 39 (AR10), unspecified: R7861004 says nothing of a start that failed after its claim.
#[tokio::test]
async fn a_claimed_ticket_whose_start_failed_stays_matched_with_no_match() {
    let (app, o) = bench().await;
    set_standing(&app, &o.token_id, BotStanding::Good).await;
    house(&app, 1, 0).await;
    let (status, body) = enqueue(&app, &o).await;
    assert_eq!((status, body["status"].as_str()), (200, Some("open")), "{body}");
    let enqueued = q!(app, bot_arena_tickets_open())[0].enqueued_at;
    fail_on(&app, "matches.create", "the store cannot answer").await;
    let report = sweep(&app, enqueued + BOT_ARENA_WAIT_MS).await.expect("a sweep");
    stop_failing(&app).await;
    assert_eq!(report, ArenaSweep::default());
    let ticket = q!(app, bot_arena_tickets_latest(&o.token_id)).expect("the ticket");
    assert_eq!(ticket.status, ArenaTicketStatus::Matched);
    let named = ticket.match_id.expect("the id it was claimed for");
    assert_eq!(q!(app, matches_get(&named)), None);
    assert_eq!(q!(app, bot_arena_matches_get(&named)), None);
    assert_eq!(q!(app, bot_arena_held(&o.account.id)), 0);
    let (status, body) = enqueue(&app, &o).await;
    assert_eq!(status, 200, "it may queue again at once: {body}");
}

/// R8555000: a catalog version no running server holds, as one before a card patch.
const OLDER_CATALOG: &str = "v-before-the-patch";

/// R8555000: stamps `token_id`'s open ticket as taken under `OLDER_CATALOG`, as a deploy that changed the
/// catalog leaves it.
async fn restamp_older(app: &App, token_id: &str) {
    let mut data = fake_lock(app).await;
    let ticket = data
        .tables
        .bot_arena_tickets
        .iter_mut()
        .find(|ticket| ticket.token_id == token_id && ticket.status == ArenaTicketStatus::Open)
        .expect("the token's open ticket");
    ticket.catalog_version = OLDER_CATALOG.to_string();
}

#[tokio::test]
async fn r8555000_an_arena_ticket_from_before_a_patch_is_cancelled_and_starts_no_match() {
    let (app, o) = bench().await;
    set_standing(&app, &o.token_id, BotStanding::Good).await;
    house(&app, 1, 0).await;
    let (status, body) = enqueue(&app, &o).await;
    assert_eq!((status, body["status"].as_str()), (200, Some("open")), "{body}");
    let open = q!(app, bot_arena_tickets_open());
    assert_eq!(open[0].catalog_version, app.catalog.version, "the enqueue stamps the running catalog");
    let enqueued = open[0].enqueued_at;
    restamp_older(&app, &o.token_id).await;

    // Past the wait, so a current ticket would get the free house bot.
    let report = sweep(&app, enqueued + BOT_ARENA_WAIT_MS).await.expect("a sweep");

    assert!(report.started.is_empty(), "{report:?}");
    let ticket = q!(app, bot_arena_tickets_latest(&o.token_id)).expect("the ticket");
    assert_eq!((ticket.status, ticket.match_id.clone()), (ArenaTicketStatus::Cancelled, None));
    assert_eq!(report.cancelled, vec![ticket.id.clone()]);
    assert!(fake_lock(&app).await.tables.bot_arena_matches.is_empty(), "no arena match row");
    assert!(app.bot_tally.take(&o.token_id).is_empty(), "the catalog's cancel is no churn");
    assert_eq!(q!(app, bot_arena_held(&o.account.id)), 0, "the cancelled ticket is held no more");
    assert_eq!(
        q!(app, bot_arena_started_since(&o.account.id, day_start(enqueued))),
        0,
        "nor counted toward the day's starts"
    );

    // The token queues again, its deck frozen under today's catalog.
    let (status, body) = enqueue(&app, &o).await;
    assert_eq!((status, body["status"].as_str()), (200, Some("open")), "{body}");
    let again = q!(app, bot_arena_tickets_latest(&o.token_id)).expect("the new ticket");
    assert_ne!(again.id, ticket.id);
    assert_eq!(again.catalog_version, app.catalog.version);
}

/// R8555000: two Good tokens of two accounts at two addresses, each with an open ticket the sweep would pair,
/// A's stamped as taken before a card patch.
async fn rivals_one_from_before_the_patch() -> (Arc<App>, Owner, Owner) {
    let (app, a, b) = waiting_rivals().await;
    restamp_older(&app, &a.token_id).await;
    (app, a, b)
}

/// Two owners' tickets waiting, unlinked, for the next sweep to pair.
async fn waiting_rivals() -> (Arc<App>, Owner, Owner) {
    let (app, a) = bench().await;
    set_standing(&app, &a.token_id, BotStanding::Good).await;
    let b = owner(&app, account(&app, 2, "Rival").await, 2).await;
    set_standing(&app, &b.token_id, BotStanding::Good).await;
    // Both queue from one address, so neither enqueue's sweep pairs them.
    let (status, body) = enqueue(&app, &a).await;
    assert_eq!((status, body["status"].as_str()), (200, Some("open")), "{body}");
    let (status, body) = enqueue(&app, &b).await;
    assert_eq!((status, body["status"].as_str()), (200, Some("open")), "{body}");
    // Unlinked, as `r7861004_the_arena_never_pairs_one_owners_tokens_or_a_linked_cluster` pairs them.
    {
        let mut data = fake_lock(&app).await;
        for token in data.tables.bot_tokens.iter_mut().filter(|token| token.profile_id == b.account.id) {
            token.last_ip_hash = Some("ip-b".to_string());
        }
        for ticket in
            data.tables.bot_arena_tickets.iter_mut().filter(|ticket| ticket.profile_id == b.account.id)
        {
            ticket.ip_hash = Some("ip-b".to_string());
        }
    }
    (app, a, b)
}

#[tokio::test]
async fn r9575000_a_token_whose_ticket_names_an_arena_game_joins_while_it_starts() {
    let (app, a, b) = waiting_rivals().await;
    let held = hold_after(&app, "botArena.matchesInsert", 1).await;
    let sweeper = Arc::clone(&app);
    let swept = tokio::spawn(async move { sweep(&sweeper, now_ms()).await.expect("a sweep").started });
    held.reached.notified().await;
    let game = q!(app, bot_arena_tickets_latest(&a.token_id)).and_then(|ticket| ticket.match_id);
    let game = game.expect("the ticket names its game");
    let credential = MatchCredential::Bot { token: b.token.clone(), address: "ip-b".to_string() };
    assert_waits_for_the_start(&app, &held, &game, credential).await;
    assert_eq!(swept.await.expect("the sweep ends"), vec![game]);
}

#[tokio::test]
async fn r8555000_of_two_arena_tickets_that_would_pair_the_one_from_before_the_patch_is_cancelled() {
    let (app, a, b) = rivals_one_from_before_the_patch().await;

    let report = sweep(&app, now_ms()).await.expect("a sweep");

    assert!(report.started.is_empty(), "{report:?}");
    let older = q!(app, bot_arena_tickets_latest(&a.token_id)).expect("A's ticket");
    assert_eq!((older.status, older.match_id.clone()), (ArenaTicketStatus::Cancelled, None));
    assert_eq!(report.cancelled, vec![older.id.clone()]);
    let current = q!(app, bot_arena_tickets_latest(&b.token_id)).expect("B's ticket");
    assert_eq!((current.status, current.match_id), (ArenaTicketStatus::Open, None));
    assert!(fake_lock(&app).await.tables.bot_arena_matches.is_empty(), "no arena match row");
}

#[tokio::test]
async fn r8555000_a_sweep_on_the_old_epoch_cancels_no_arena_ticket_and_pairs_none() {
    let (app, a, b) = rivals_one_from_before_the_patch().await;
    // A newer server has booted: the queue is its, and this one's cancel is fenced. A pair takes no fence, so
    // only the version keeps A's ticket out of it.
    fake_lock(&app).await.tables.seat_epoch += 1;

    let report = sweep(&app, now_ms()).await.expect("a sweep");

    assert_eq!(report, ArenaSweep::default(), "nothing cancelled, nothing started");
    for token_id in [&a.token_id, &b.token_id] {
        let ticket = q!(app, bot_arena_tickets_latest(token_id)).expect("the ticket");
        assert_eq!(
            (ticket.status, ticket.match_id),
            (ArenaTicketStatus::Open, None),
            "left to the newer server"
        );
    }
    assert!(fake_lock(&app).await.tables.bot_arena_matches.is_empty(), "no arena match row");
}

/// `who`'s Recently played, as profile ids.
async fn recently_played(app: &Arc<App>, who: &Account) -> Vec<Value> {
    let (status, _, body) = call(app, "GET", "/api/friends/recent", Some(&who.token), Value::Null).await;
    assert_eq!(status, 200, "{body}");
    let recent = body["recent"].as_array().expect("a recent list");
    recent.iter().map(|entry| entry["profileId"].clone()).collect()
}

/// Ends `match_id`, `winner` winning, with a log row, so that nothing but the bot's mark keeps it off the list:
/// nobody here plays a turn.
async fn finish_with_a_log(app: &Arc<App>, match_id: &str, winner: &str) {
    if q!(app, matches_actions(match_id)).is_empty() {
        let action = MatchActionRow {
            match_id: match_id.to_string(),
            seq: 1,
            action: Action::new(ActionBody::Concede, PlayerId::P1, "n1".to_string()),
            at: now_ms(),
        };
        q!(app, matches_append_actions(&[action]));
    }
    finish(app, match_id, winner).await;
}

#[tokio::test]
async fn r8805000_no_arena_or_qualifier_opponent_is_recently_played() {
    let (app, a, b) = waiting_rivals().await;
    let report = sweep(&app, now_ms()).await.expect("a sweep");
    assert_eq!(report.started.len(), 1, "the two owners' bots meet: {report:?}");
    let arena = report.started[0].clone();
    finish_with_a_log(&app, &arena, &a.account.id).await;

    let house_bot = house(&app, 1, 0).await;
    let c = owner(&app, account(&app, 3, "Third").await, 3).await;
    let (status, body) = qualify(&app, &c).await;
    assert_eq!(status, 200, "{body}");
    let qualifier = match_id_of(&body);
    finish_with_a_log(&app, &qualifier, &c.account.id).await;
    let row = match_of(&app, &qualifier).await;
    assert!([&row.players.0, &row.players.1].contains(&&house_bot));

    for (who, match_id) in [(&a, &arena), (&b, &arena), (&c, &qualifier)] {
        let history = q!(app, replays_list_with_modes(&who.account.id, 10, None));
        assert_eq!(
            history.iter().map(|replay| &replay.id).collect::<Vec<_>>(),
            vec![match_id],
            "Match history keeps the game"
        );
        let read = q!(app, replays_recent_people(&who.account.id, 10, 10, None));
        assert!(read.is_empty(), "the read passes over it: {read:?}");
        assert!(recently_played(&app, &who.account).await.is_empty());
    }
}

const IN_BOT_GAME: &str =
    "One of your bots is playing a game. Revoke its token and wait for its games to end, then try again.";

async fn delete_account(app: &Arc<App>, who: &Account) -> (u16, Value) {
    let (status, _, body) = call(app, "DELETE", "/api/account", Some(&who.token), Value::Null).await;
    (status, body)
}

/// R8923000: `o`'s deletion is refused while `match_id` runs, and changes nothing.
async fn refused_while_playing(app: &Arc<App>, o: &Owner, match_id: &str) {
    let read = || async {
        (
            q!(app, profiles_get_by_id(&o.account.id)).expect("the owner"),
            match_of(app, match_id).await,
            arena_row(app, match_id).await,
            q!(app, bot_tokens_list(&o.account.id)),
        )
    };
    let before = read().await;
    let (status, body) = delete_account(app, &o.account).await;
    assert_eq!(
        (status, body["error"]["code"].as_str(), body["error"]["message"].as_str()),
        (409, Some("conflict"), Some(IN_BOT_GAME)),
        "{body}"
    );
    assert_eq!(read().await, before, "nothing changed");
}

async fn deleted(app: &Arc<App>, o: &Owner) {
    let (status, body) = delete_account(app, &o.account).await;
    assert_eq!(status, 204, "{body}");
    assert_eq!(q!(app, profiles_get_by_id(&o.account.id)), None);
}

#[tokio::test]
async fn r8923000_an_account_whose_bot_is_playing_is_deleted_only_once_the_game_ends() {
    // A qualifier against the house bot.
    let (app, o) = bench().await;
    house(&app, 1, 0).await;
    let (status, body) = qualify(&app, &o).await;
    assert_eq!(status, 200, "{body}");
    let qualifier = match_id_of(&body);
    refused_while_playing(&app, &o, &qualifier).await;
    finish(&app, &qualifier, &o.account.id).await;
    deleted(&app, &o).await;

    // An arena match between two owners' bots: each is held.
    let (app, a, b) = waiting_rivals().await;
    let report = sweep(&app, now_ms()).await.expect("a sweep");
    assert_eq!(report.started.len(), 1, "{report:?}");
    let arena = report.started[0].clone();
    assert_eq!(arena_row(&app, &arena).await.kind, ArenaKind::Arena);
    refused_while_playing(&app, &a, &arena).await;
    refused_while_playing(&app, &b, &arena).await;
    finish(&app, &arena, &a.account.id).await;
    deleted(&app, &a).await;
    deleted(&app, &b).await;
}

#[tokio::test]
async fn r8923000_an_open_arena_ticket_does_not_hold_its_account() {
    let (app, o) = bench().await;
    set_standing(&app, &o.token_id, BotStanding::Good).await;
    let (status, body) = enqueue(&app, &o).await;
    assert_eq!((status, body["status"].as_str()), (200, Some("open")), "{body}");
    deleted(&app, &o).await;
    assert!(q!(app, bot_arena_tickets_open()).is_empty(), "the ticket went with the account");
}

/// A game that ends with the Bot API off never stamps its arena row's `finished_at` (`record_result`), so the
/// refusal reads whether the match itself is live.
#[tokio::test]
async fn r8923000_a_game_that_ended_with_the_bot_api_off_does_not_hold_its_account() {
    let (mut app, o) = bench().await;
    house(&app, 1, 0).await;
    let (status, body) = qualify(&app, &o).await;
    assert_eq!(status, 200, "{body}");
    let match_id = match_id_of(&body);
    // Its actor holds the app's other handle; the match row stays live without it.
    app.matches.stop(&match_id).await;
    Arc::get_mut(&mut app).expect("one handle").bot_api_live = false;
    refused_while_playing(&app, &o, &match_id).await;
    finish(&app, &match_id, &o.account.id).await;
    assert_eq!(arena_row(&app, &match_id).await.finished_at, None, "the arena row was never stamped");
    deleted(&app, &o).await;
}

/// R8924000: both seats of an arena game are tokens', so neither owner's saved board moves, and an owner with
/// none still has none.
#[tokio::test]
async fn r8924000_an_arena_game_leaves_both_owners_saved_boards_alone() {
    let (app, a, b) = waiting_rivals().await;
    save_board(&app, &a.account.id, EARLIER_CARD).await;
    let report = sweep(&app, now_ms()).await.expect("a sweep");
    assert_eq!(report.started.len(), 1, "{report:?}");
    let arena = report.started[0].clone();
    finish(&app, &arena, &a.account.id).await;
    assert_eq!(saved_board(&app, &a.account.id).await, Some(board(EARLIER_CARD)));
    assert_eq!(saved_board(&app, &b.account.id).await, None);
}

/// R8924000: in a qualifier the token's owner is skipped, and the house bot, which no token drives, saves the
/// board of the seat it held.
#[tokio::test]
async fn r8924000_a_qualifier_leaves_the_owners_board_and_saves_the_house_bots() {
    let (app, o) = bench().await;
    let bot = house(&app, 1, 0).await;
    save_board(&app, &o.account.id, EARLIER_CARD).await;
    let (status, body) = qualify(&app, &o).await;
    assert_eq!(status, 200, "{body}");
    let match_id = match_id_of(&body);
    let bot_at = usize::from(match_of(&app, &match_id).await.players.1 == bot);
    finish(&app, &match_id, &o.account.id).await;
    assert_eq!(saved_board(&app, &o.account.id).await, Some(board(EARLIER_CARD)));
    assert_eq!(saved_board(&app, &bot).await, Some(board(ENDED_CARDS[bot_at])));
}

/// `who`'s all-time record and win rate, as the account screen reads them.
async fn record_of(app: &Arc<App>, who: &Account) -> (Value, Value) {
    let (status, _, body) = call(app, "GET", "/api/profile", Some(&who.token), Value::Null).await;
    assert_eq!(status, 200, "{body}");
    (body["record"].clone(), body["winRate"].clone())
}

#[tokio::test]
async fn r8984000_an_arena_game_and_a_qualifier_leave_the_owners_record_alone() {
    let (app, a, b) = waiting_rivals().await;
    let house_bot = house(&app, 1, 0).await;
    let c = owner(&app, account(&app, 3, "Third").await, 3).await;
    let mut before = Vec::new();
    for o in [&a, &b, &c] {
        before.push(record_of(&app, &o.account).await);
    }

    let report = sweep(&app, now_ms()).await.expect("a sweep");
    let arena = report.started[0].clone();
    finish(&app, &arena, &a.account.id).await;
    let (status, body) = qualify(&app, &c).await;
    assert_eq!(status, 200, "{body}");
    let qualifier = match_id_of(&body);
    finish(&app, &qualifier, &c.account.id).await;
    let row = match_of(&app, &qualifier).await;
    assert!([&row.players.0, &row.players.1].contains(&&house_bot));
    for match_id in [&arena, &qualifier] {
        assert!(q!(app, results_get_by_match(match_id)).is_some(), "the games ended");
    }

    for (o, earlier) in [&a, &b, &c].into_iter().zip(before) {
        assert_eq!(record_of(&app, &o.account).await, earlier);
        assert_eq!(earlier.1, Value::Null, "nobody played: no win rate");
    }
}

/// A token's qualifier progress as its own read answers it, and its owner's health read with it.
async fn progress_of(app: &Arc<App>, o: &Owner) -> (bool, u64) {
    let (status, _, own) = bot_call(app, "GET", "/api/bot/v1/qualify", &o.token, Value::Null, None).await;
    assert_eq!(status, 200, "{own}");
    let path = format!("/api/account/bots/{}/standing", o.token_id);
    let health = api_expect(200, app, "GET", &path, &o.account.token, Value::Null).await;
    assert_eq!(health["qualifier"], own["progress"], "one window, two reads");
    let progress = &own["progress"];
    (progress["qualified"].as_bool().expect("a flag"), progress["wins"].as_u64().expect("a count"))
}

/// Wins `BOT_QUALIFY_MIN_WINS` qualifiers, which moves a token on probation to good.
async fn win_the_qualifier(app: &Arc<App>, o: &Owner) {
    for _ in 0..BOT_QUALIFY_MIN_WINS {
        let (status, body) = qualify(app, o).await;
        assert_eq!(status, 200, "{body}");
        finish(app, &match_id_of(&body), &o.account.id).await;
    }
    assert_eq!(standing_of(app, &o.token_id).await, BotStanding::Good);
}

/// Records `n` games of `o`'s token outside the qualifier, each changed by `change`, from `at + 1`.
async fn arena_games(app: &App, o: &Owner, n: usize, at: i64, change: impl Fn(&mut BotConductRow)) {
    let mut data = fake_lock(app).await;
    for i in 0..n {
        let held = u32::try_from(data.tables.bot_conduct.len()).expect("a count");
        let recorded_at = at + 1 + i64::try_from(i).expect("a count");
        let mut game = conduct_clean(&uuid(9_412_000 + held), &o.token_id, recorded_at);
        game.vs_person = false;
        change(&mut game);
        data.tables.bot_conduct.push(game);
    }
}

#[tokio::test]
async fn r9412001_a_qualified_token_stays_qualified_through_a_throttle() {
    let (app, o) = bench().await;
    house(&app, 1, 0).await;
    win_the_qualifier(&app, &o).await;
    assert_eq!(progress_of(&app, &o).await, (true, u64::from(BOT_QUALIFY_MIN_WINS)));

    let at = now_ms();
    arena_games(&app, &o, BOT_CONDUCT_MIN_GAMES, at, |game| game.clock_turns = 5).await;
    reassess(&app, &o.token_id, at + 1_000).await.expect("a change");
    assert_eq!(standing_of(&app, &o.token_id).await, BotStanding::Throttled);
    // The throttle's window holds none of the wins.
    assert_eq!(progress_of(&app, &o).await, (true, 0));

    arena_games(&app, &o, BOT_THROTTLE_CLEAN_GAMES, at + 2_000, |_| {}).await;
    reassess(&app, &o.token_id, at + 3_000).await.expect("lifted");
    assert_eq!(standing_of(&app, &o.token_id).await, BotStanding::Good);
    assert_eq!(progress_of(&app, &o).await, (true, 0), "and after it recovers");
}

#[tokio::test(start_paused = true)]
async fn r9412001_a_token_back_from_a_suspension_qualifies_again() {
    // A window reads only games recorded after its standing began.
    let tick = || tokio::time::advance(std::time::Duration::from_millis(1));
    let (app, o) = bench().await;
    house(&app, 1, 0).await;
    tick().await;
    win_the_qualifier(&app, &o).await;

    tick().await;
    let over = i32::try_from(BOT_GAME_REFUSED_MAX).expect("a max") + 1;
    arena_games(&app, &o, 1, now_ms(), |game| game.refused = over).await;
    tick().await;
    reassess(&app, &o.token_id, now_ms()).await.expect("a change");
    assert_eq!(standing_of(&app, &o.token_id).await, BotStanding::Suspended);
    assert_eq!(progress_of(&app, &o).await, (false, 0), "a suspended token does have to qualify again");

    let length = u64::try_from(BOT_SUSPENSION_BASE_MS).expect("a length");
    tokio::time::advance(std::time::Duration::from_millis(length)).await;
    assert_eq!(progress_of(&app, &o).await, (false, 0));
    assert_eq!(standing_of(&app, &o.token_id).await, BotStanding::Probation);
    tick().await;
    win_the_qualifier(&app, &o).await;
    assert_eq!(progress_of(&app, &o).await, (true, u64::from(BOT_QUALIFY_MIN_WINS)));
}

/// Records `match_id` as the disconnect of `away`'s seat, whose socket never opened: no actor's conduct.
async fn no_show(app: &Arc<App>, match_id: &str, away: &str) {
    let row = match_of(app, match_id).await;
    let seat = |at: usize| MatchSeat {
        profile_id: [&row.players.0, &row.players.1][at].clone(),
        player: [PlayerId::P1, PlayerId::P2][at],
        deck: [&row.decks.0, &row.decks.1][at].clone(),
        portrait: None,
        deck_slots: None,
    };
    let winner = if row.players.0 == away { Winner::P2 } else { Winner::P1 };
    let input = RecordResultInput {
        match_id: match_id.to_string(),
        seats: (seat(0), seat(1)),
        outcome: TerminalOutcome { winner, reason: GameOverReason::Disconnect },
        turns: 1,
        at: now_ms(),
        last_boards: None,
        final_hash: None,
        conduct: Vec::new(),
    };
    record_result(app, input).await.expect("the result is written");
    app.matches.stop(match_id).await;
}

#[tokio::test]
async fn r9413000_an_arena_no_show_counts_and_a_qualifiers_does_not() {
    let (app, a) = bench().await;
    let b = owner(&app, account(&app, 2, "Other").await, 2).await;
    for o in [&a, &b] {
        set_standing(&app, &o.token_id, BotStanding::Good).await;
    }
    let (status, body) = enqueue(&app, &a).await;
    assert_eq!((status, body["status"].as_str()), (200, Some("open")), "{body}");
    // Apart from A's address, B's ticket meets it at once.
    for token in fake_lock(&app).await.tables.bot_tokens.iter_mut() {
        if token.profile_id == a.account.id {
            token.last_ip_hash = Some("ip-a".to_string());
        }
    }
    for ticket in &mut fake_lock(&app).await.tables.bot_arena_tickets {
        ticket.ip_hash = Some("ip-a".to_string());
    }
    let (status, body) = enqueue(&app, &b).await;
    assert_eq!((status, body["status"].as_str()), (200, Some("matched")), "{body}");
    let match_id = match_id_of(&body);
    no_show(&app, &match_id, &a.account.id).await;
    let rows = q!(app, bot_conduct_for_token(&a.token_id));
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!((rows[0].ending, rows[0].vs_person), (Some(GameEnding::Abandon), false), "{rows:?}");
    assert!(q!(app, bot_conduct_for_token(&b.token_id)).is_empty(), "the other seat's actor counts its own");

    // R7861001: a qualifier's no-show counts nothing, so its window stays empty.
    let (app, o) = bench().await;
    house(&app, 1, 1).await;
    let (status, body) = qualify(&app, &o).await;
    assert_eq!(status, 200, "{body}");
    no_show(&app, &match_id_of(&body), &o.account.id).await;
    assert!(q!(app, bot_conduct_for_token(&o.token_id)).is_empty());
}
