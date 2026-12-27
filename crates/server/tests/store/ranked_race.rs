//! R9579000 against a real Postgres: ranked results saving at the same time, and a season opening beside
//! them. Only Postgres runs two transactions at once, so without `DATABASE_URL` every case returns at once.
//! A result held open stands for a slow one; each expected commit has a deadline, so a wait fails its case.

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use jackioh_engine::{GameOverReason, PlayerId, Winner};
use jackioh_server::actor::contracts::{RecordResultInput, TerminalOutcome};
use jackioh_server::api::ranked::{
    RankedGameInput, SeasonDeps, build_season_id, open_season, open_season_in_tx, rate_ranked_game,
};
use jackioh_server::api::results::record_result;
use jackioh_server::app::App;
use jackioh_server::bot_api::people_store::{PeopleRankRow, PeopleRatingRow};
use jackioh_server::bot_api::store::BotToken;
use jackioh_server::bot_api::token_hash;
use jackioh_server::config::RANKED_LOCK_TIMEOUT_MS;
use jackioh_server::db::store::{Db, MatchRow, MatchSeat, ProfileCreateInput, SeriesRow, Tx};
use jackioh_server::ranked::glicko2::{Glicko, START_GLICKO};
use jackioh_server::ranked::ladder::{Ladder, SeasonRank, fresh_rank, tier_bottom};
use jackioh_shared::bot_api::BotScope;
use jackioh_shared::config::SERIES_WINS_NEEDED;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use tokio::task::JoinHandle;

use super::contract::{PG_SERIAL, StoreHarness};
use crate::support::test_app::{TestAppOptions, test_app_with};

/// Under `RANKED_LOCK_TIMEOUT_MS`, so a result that waits on another fails here, not on its own timeout.
const COMMITS_WITHIN: Duration = Duration::from_millis(3_000);
/// Long enough for a result that need not wait to have finished.
const STILL_WAITING_AFTER: Duration = Duration::from_millis(400);

const LADDER: Ladder = Ladder::Constructed;

struct Race {
    app: Arc<App>,
    harness: StoreHarness,
    _one_at_a_time: tokio::sync::MutexGuard<'static, ()>,
}

fn from<T: DeserializeOwned>(value: Value) -> T {
    serde_json::from_value(value.clone()).unwrap_or_else(|error| panic!("{error}: {value}"))
}

fn id() -> String {
    uuid::Uuid::new_v4().to_string()
}

async fn commits<T>(what: &str, work: impl Future<Output = T>) -> T {
    tokio::time::timeout(COMMITS_WITHIN, work).await.unwrap_or_else(|_| panic!("{what} waited on a lock"))
}

async fn assert_waits<T>(what: &str, work: &JoinHandle<T>) {
    tokio::time::sleep(STILL_WAITING_AFTER).await;
    assert!(!work.is_finished(), "{what} did not wait");
}

fn season() -> String {
    build_season_id(&SeasonDeps::current())
}

fn player(profile_id: &str) -> Value {
    json!({ "kind": "player", "profileId": profile_id })
}

/// A game `winner` won, each side a person's id or a token's, `tokens` naming the tokens' owners.
fn game(winner: &str, loser: &str, tokens: &[(&str, &str)]) -> RankedGameInput {
    let tokens: Vec<Value> =
        tokens.iter().map(|(token, owner)| json!({ "tokenId": token, "ownerId": owner })).collect();
    from(json!({
        "id": id(),
        "kind": "match",
        "catalogVersion": "test-1",
        "sides": [player(winner), player(loser)],
        "winnerSide": 0,
        "reason": "hero-death",
        "at": 1_000,
        "tokens": tokens,
    }))
}

/// Rated and left uncommitted: every lock the result takes is held.
async fn held<'a>(app: &'a App, input: &RankedGameInput) -> Tx<'a> {
    let mut tx = app.db.begin(None).await.expect("begin");
    rate_ranked_game(&mut tx, app, input).await.expect("rate");
    tx
}

async fn rate(app: &App, input: &RankedGameInput) {
    held(app, input).await.commit().await.expect("commit");
}

fn rating_in_background(app: &Arc<App>, input: RankedGameInput) -> JoinHandle<()> {
    let app = app.clone();
    tokio::spawn(async move { rate(&app, &input).await })
}

impl Race {
    /// The store on Postgres with the build's season open; none without `DATABASE_URL`.
    async fn start() -> Option<Race> {
        let race = Race::with_no_season().await?;
        open_season(&race.app).await.expect("the season opens");
        Some(race)
    }

    async fn with_no_season() -> Option<Race> {
        let one_at_a_time = PG_SERIAL.lock().await;
        let harness = StoreHarness::postgres().await?;
        harness.reset().await;
        let options = TestAppOptions { db: Some(harness.db.clone()), ..TestAppOptions::default() };
        let app = test_app_with(options).await;
        Some(Race { app, harness, _one_at_a_time: one_at_a_time })
    }

    fn db(&self) -> &Db {
        &self.app.db
    }

    async fn person(&self, rating: f64) -> String {
        let email = format!("ranked-race-{}@example.test", id());
        let user_id = self.harness.new_user_id(&email).await;
        let mut tx = self.db().begin(None).await.expect("begin");
        let at = self.harness.now();
        let made =
            tx.profiles_create(&ProfileCreateInput { user_id, email, rating, at }).await.expect("a profile");
        tx.commit().await.expect("commit");
        made.id
    }

    async fn people<const N: usize>(&self) -> [String; N] {
        let mut ids = Vec::new();
        for _ in 0..N {
            ids.push(self.person(1000.0).await);
        }
        // In id order, so a case can name who a sorted lock reaches first.
        ids.sort();
        ids.try_into().expect("N people")
    }

    async fn token(&self, owner_id: &str) -> String {
        let token = BotToken {
            id: id(),
            profile_id: owner_id.to_string(),
            name: "runner".to_string(),
            token_hash: token_hash(&id()),
            scopes: vec![BotScope::AccountRead],
            created_at: 1_000,
            expires_at: self.harness.now() + 86_400_000,
            revoked_at: None,
            last_used_at: None,
            last_ip_hash: None,
            standing: "probation".to_string(),
        };
        let mut tx = self.db().begin(None).await.expect("begin");
        tx.bot_tokens_insert(&token).await.expect("a token");
        tx.commit().await.expect("commit");
        token.id
    }

    /// A placed Mythic Grape row with no Jlorious peak yet, so any game that reads it notes one.
    fn mythic(&self, holder_id: &str) -> SeasonRank {
        let mut rank = fresh_rank(&season(), holder_id, 0);
        rank.games = 10;
        rank.wins = 10;
        rank.ladder = Some(tier_bottom(4) + 5);
        rank.floor = 4;
        rank.peak_ladder = rank.ladder;
        rank
    }

    async fn rank_of(&self, profile_id: &str) -> Option<SeasonRank> {
        let mut tx = self.db().begin(None).await.expect("begin");
        tx.ranked_rank(&season(), profile_id, LADDER).await.expect("a rank read")
    }

    async fn glicko_of(&self, profile_id: &str) -> Glicko {
        let mut tx = self.db().begin(None).await.expect("begin");
        tx.profiles_get_by_id(profile_id).await.expect("a read").expect("a profile").glicko(LADDER)
    }

    async fn match_between(&self, a: &str, b: &str, ranked: bool) -> MatchRow {
        let decks = super::real_decks();
        let row: MatchRow = from(json!({
            "id": id(),
            "seed": "seed-1",
            "players": [a, b],
            "decks": [decks.0, decks.1],
            "catalogVersion": self.app.catalog.version,
            "ranked": ranked,
            "status": "live",
            "createdAt": 0,
            "finishedAt": null,
            "clocks": {
                "turnDeadline": null,
                "promptDeadline": null,
                "graceDeadline": { "p1": null, "p2": null },
                "ceilingAt": 0,
            },
        }));
        let mut tx = self.db().begin(None).await.expect("begin");
        tx.matches_create(&row).await.expect("a match");
        tx.commit().await.expect("commit");
        row
    }

    /// The first seat's win, through the result path a finished match takes.
    async fn finish(&self, row: &MatchRow) {
        let seat = |profile_id: &String, player: PlayerId| MatchSeat {
            profile_id: profile_id.clone(),
            player,
            deck: Vec::new(),
            portrait: None,
            deck_slots: None,
        };
        let input = RecordResultInput {
            match_id: row.id.clone(),
            seats: (seat(&row.players.0, PlayerId::P1), seat(&row.players.1, PlayerId::P2)),
            outcome: TerminalOutcome { winner: Winner::P1, reason: GameOverReason::Concede },
            turns: 7,
            at: self.harness.now(),
            last_boards: None,
            final_hash: None,
            conduct: Vec::new(),
        };
        record_result(&self.app, input).await.expect("the result saves");
    }

    /// A ranked series one win from its end, in its last game.
    async fn series_at_match_point(&self, a: &str, b: &str) -> MatchRow {
        let row = self.match_between(a, b, true).await;
        let deck = |name: &str| json!({ "name": name, "cards": [] });
        let trio = json!({ "name": "Trio", "decks": [deck("A"), deck("B"), deck("C")] });
        let last = SERIES_WINS_NEEDED - 1;
        let mut games: Vec<Value> = (0..last)
            .map(|slot| {
                json!({
                    "gameNo": slot + 1, "matchId": id(), "slots": [slot, 0], "first": "p1",
                    "winner": "p1", "reason": "hero-death",
                })
            })
            .collect();
        games.push(json!({
            "gameNo": last + 1, "matchId": row.id, "slots": [last, 0], "first": "p1",
            "winner": null, "reason": null,
        }));
        let series: SeriesRow = from(json!({
            "id": id(),
            "sides": [
                { "profileId": a, "trio": trio, "wins": last, "pick": null },
                { "profileId": b, "trio": trio, "wins": 0, "pick": null },
            ],
            "catalogVersion": "test-1",
            "seedBase": "series-seed",
            "status": "playing",
            "games": games,
            "nextMatchId": row.id,
            "ranked": true,
            "pickDeadline": null,
            "winner": null,
            "endReason": null,
            "ratingBefore": null,
            "ratingAfter": null,
            "createdAt": 0,
            "updatedAt": 0,
            "endedAt": null,
            "version": 1,
        }));
        let mut tx = self.db().begin(None).await.expect("begin");
        tx.series_create(&series).await.expect("a series");
        tx.commit().await.expect("commit");
        row
    }
}

/// #9579: with one result held open, a ranked match and a ranked series' last game of other players save.
#[tokio::test]
async fn r9579000_ranked_results_with_different_players_save_at_the_same_time() {
    let Some(race) = Race::start().await else { return };
    let [a, b, c, d, e, f] = race.people().await;
    let single = race.match_between(&c, &d, true).await;
    let last = race.series_at_match_point(&e, &f).await;

    let open = held(&race.app, &game(&a, &b, &[])).await;
    commits("a match with other players", race.finish(&single)).await;
    commits("a series with other players", race.finish(&last)).await;
    for winner in [&c, &e] {
        assert!(race.glicko_of(winner).await.rating > 1000.0, "the winner's rating moved");
        assert_eq!(race.rank_of(winner).await.expect("a season row").wins, 1);
    }
    assert!(race.rank_of(&a).await.is_none(), "premise: the first result is still open");
    open.commit().await.expect("commit");
    assert_eq!(race.rank_of(&a).await.expect("a season row").wins, 1);
}

/// Two results that share a player, or a token and its owner, apply in turn, each on what the other wrote.
#[tokio::test]
async fn r9579000_results_that_share_a_player_apply_in_turn() {
    let Some(race) = Race::start().await else { return };
    let [a, b, c, x, y, z] = race.people().await;

    // In turn, on a trio of their own, for what the overlapping pair must come to.
    rate(&race.app, &game(&x, &y, &[])).await;
    rate(&race.app, &game(&z, &x, &[])).await;

    let open = held(&race.app, &game(&a, &b, &[])).await;
    let second = rating_in_background(&race.app, game(&c, &a, &[]));
    assert_waits("a result that shares a player", &second).await;
    open.commit().await.expect("commit");
    commits("the second result", second).await.expect("rated");
    for (overlapped, in_turn) in [(&a, &x), (&b, &y), (&c, &z)] {
        assert_eq!(race.glicko_of(overlapped).await, race.glicko_of(in_turn).await);
    }
    let shared = race.rank_of(&a).await.expect("a season row");
    assert_eq!((shared.games, shared.wins, shared.losses), (2, 1, 1));

    // A token's side holds its owner's row, so two games of one token run in turn from its first on.
    let token = race.token(&b).await;
    let open = held(&race.app, &game(&token, &c, &[(&token, &b)])).await;
    let second = rating_in_background(&race.app, game(&token, &a, &[(&token, &b)]));
    assert_waits("a result of the same token", &second).await;
    open.commit().await.expect("commit");
    commits("the token's second result", second).await.expect("rated");
    let mut tx = race.db().begin(None).await.expect("begin");
    let rated = tx.bot_people_rating_get(&token, LADDER).await.expect("a read").expect("a rating");
    let rank = tx.bot_people_rank_get(&season(), LADDER, &token).await.expect("a read").expect("a row");
    assert_eq!(rank.rank.wins, 2, "neither game of the token is lost");
    assert!(rated.glicko.rating > START_GLICKO.rating);
}

/// Each game's players are the other's Jlorious bystanders, so each writes season rows the other holds.
#[tokio::test]
async fn r9579000_results_whose_players_are_each_others_bystanders_both_land() {
    let Some(race) = Race::start().await else { return };
    for round in 0..4 {
        let [a, b, c, d] = race.people().await;
        let mut tx = race.db().begin(None).await.expect("begin");
        for holder in [&a, &b, &c, &d] {
            tx.ranked_put_rank(&race.mythic(holder)).await.expect("a season row");
        }
        tx.commit().await.expect("commit");

        // The ids interleave, so writes in side-then-bystander order would cross.
        let first = rating_in_background(&race.app, game(&d, &a, &[]));
        let second = rating_in_background(&race.app, game(&c, &b, &[]));
        commits("the first game", first).await.unwrap_or_else(|error| panic!("round {round}: {error}"));
        commits("the second game", second).await.unwrap_or_else(|error| panic!("round {round}: {error}"));
        for holder in [&a, &b, &c, &d] {
            let rank = race.rank_of(holder).await.expect("a season row");
            assert_eq!(rank.games, 11, "round {round}: its own game counts once");
            assert!(rank.peak_jlorious.is_some(), "round {round}: a Jlorious place is noted");
        }
    }
}

/// Another game's peak note for a token waits for the token's own result and changes only the peak.
#[tokio::test]
async fn r9579000_a_tokens_result_survives_a_peak_noted_at_the_same_time() {
    let Some(race) = Race::start().await else { return };
    let [owner, rival, c, d] = race.people().await;
    let token = race.token(&owner).await;
    let mut tx = race.db().begin(None).await.expect("begin");
    let row = PeopleRankRow { rank: race.mythic(&token), profile_id: owner.clone() };
    tx.bot_people_rank_put(&row).await.expect("the token's row");
    tx.bot_people_rating_put(&PeopleRatingRow {
        token_id: token.clone(),
        ladder: LADDER,
        profile_id: owner.clone(),
        glicko: Glicko { rating: 2000.0, ..START_GLICKO },
        games: 10,
        updated_at: 0,
    })
    .await
    .expect("the token's rating");
    tx.commit().await.expect("commit");

    let open = held(&race.app, &game(&token, &rival, &[(&token, &owner)])).await;
    let bystander = rating_in_background(&race.app, game(&c, &d, &[]));
    assert_waits("a peak noted on a row being saved", &bystander).await;
    open.commit().await.expect("commit");
    commits("the bystanders' game", bystander).await.expect("rated");
    let mut tx = race.db().begin(None).await.expect("begin");
    let kept = tx.bot_people_rank_get(&season(), LADDER, &token).await.expect("a read").expect("a row");
    assert_eq!((kept.rank.games, kept.rank.wins), (11, 11), "the token's own game stands");
    assert_eq!(kept.rank.peak_jlorious, Some(1));
}

fn next_season() -> SeasonDeps {
    let season = season();
    let (major, minor) = season.trim_start_matches('v').split_once('.').expect("v<major>.<minor>");
    let minor: u64 = minor.parse().expect("a minor version");
    SeasonDeps { patch_version: format!("v{major}.{}.0", minor + 1) }
}

/// The second opener waits for the first, then finds the season open and resets nobody again.
#[tokio::test]
async fn r609_two_servers_opening_a_season_at_once_reset_everyone_once() {
    let Some(race) = Race::start().await else { return };
    let [a, b] = race.people().await;
    rate(&race.app, &game(&a, &b, &[])).await;

    let mut first = race.db().begin(None).await.expect("begin");
    let opened = open_season_in_tx(&mut first, &next_season()).await.expect("the first opens");
    assert!(opened.opened);
    let app = race.app.clone();
    let second = tokio::spawn(async move {
        let mut tx = app.db.begin(None).await.expect("begin");
        let opened = open_season_in_tx(&mut tx, &next_season()).await.expect("the second reads");
        tx.commit().await.expect("commit");
        opened
    });
    assert_waits("a second opener", &second).await;
    first.commit().await.expect("commit");
    let after_first = [race.glicko_of(&a).await, race.glicko_of(&b).await];
    let second = commits("the second opener", second).await.expect("ran");
    assert!(!second.opened, "one opens");
    assert!(second.reset.is_none() && second.random_reset.is_none(), "and one resets");
    assert_eq!([race.glicko_of(&a).await, race.glicko_of(&b).await], after_first);
    assert_eq!(opened.reset.expect("a reset").players, 2);
}

/// Two results of a build whose season is not open yet: neither asks for the opener's lock while it holds
/// the shared one, so both land, in one season.
#[tokio::test]
async fn r609_two_first_results_open_the_season_once() {
    let Some(race) = Race::with_no_season().await else { return };
    let [a, b, c, d] = race.people().await;
    let first = rating_in_background(&race.app, game(&a, &b, &[]));
    let second = rating_in_background(&race.app, game(&c, &d, &[]));
    commits("the first result", first).await.expect("rated");
    commits("the second result", second).await.expect("rated");
    let mut tx = race.db().begin(None).await.expect("begin");
    assert_eq!(tx.ranked_seasons().await.expect("the seasons").len(), 1);
}

/// An opener waits for a result being saved, so the reset starts from the rating the result leaves.
#[tokio::test]
async fn r609_an_opener_waits_for_a_result_being_saved_and_resets_its_new_rating() {
    let Some(race) = Race::start().await else { return };
    let [a, b] = race.people().await;
    rate(&race.app, &game(&a, &b, &[])).await;
    let open = held(&race.app, &game(&a, &b, &[])).await;
    let app = race.app.clone();
    let opener = tokio::spawn(async move {
        let mut tx = app.db.begin(None).await.expect("begin");
        let opened = open_season_in_tx(&mut tx, &next_season()).await.expect("the season opens");
        tx.commit().await.expect("commit");
        opened
    });
    assert_waits("an opener", &opener).await;
    open.commit().await.expect("commit");
    let report = commits("the opener", opener).await.expect("ran").reset.expect("a reset");

    // The same two games with no opener beside them, for the rating the reset must have started from.
    let [x, y] = race.people().await;
    rate(&race.app, &game(&x, &y, &[])).await;
    rate(&race.app, &game(&x, &y, &[])).await;
    assert_eq!(report.highest_before, race.glicko_of(&x).await.rating);
}

/// A result waits for a lock only so long, so it gives its connection back.
#[tokio::test]
async fn r9579000_a_ranked_result_bounds_its_lock_waits() {
    let Some(race) = Race::start().await else { return };
    let [a, b] = race.people().await;
    let Tx::Pg(mut open) = held(&race.app, &game(&a, &b, &[])).await else { panic!("Postgres") };
    let set: i64 = sqlx::query_scalar("select setting::bigint from pg_settings where name = 'lock_timeout'")
        .fetch_one(&mut *open)
        .await
        .expect("the setting");
    assert_eq!(set, RANKED_LOCK_TIMEOUT_MS);
}
