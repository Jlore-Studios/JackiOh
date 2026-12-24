//! VG #98 ICE's "You keep them if you win the game" (#7769; R7769025, R7769026): after a ranked game between two
//! people, the winner is granted the cards of the packs they opened in it, as a pack opening grants them, in the
//! result's transaction; a loss, an unranked game and a game with a bot in it (a ladder bot's seat, or a seat a
//! bot token drove) grant nothing. The pack is `TEST_PACK_WIN`'s (or `TEST_PACK_LOSS`'s): it opens a pack of
//! `TEST_PACK_SET`, whose two cards are a Common and a Rare, then ends the game, so the result folds with the
//! pack on the opener's seat.

use std::sync::Arc;

use jackioh_engine::config::MAX_COPIES;
use jackioh_engine::{GameOverReason, PlayerId, Winner};
use jackioh_server::actor::clock::initial_clocks;
use jackioh_server::actor::contracts::{RecordResultInput, TerminalOutcome};
use jackioh_server::api::results::record_result;
use jackioh_server::api::series::start_series;
use jackioh_server::app::{App, now_ms};
use jackioh_server::config::{JLORE_CONQUEST_WIN, JLORE_LADDER_WIN};
use jackioh_server::db::store::{CollectionEntry, MatchActionRow, MatchRow, MatchSeat};
use jackioh_server::economy::store::JloreReason;
use jackioh_server::loadout::Loadout;
use jackioh_shared::economy::ledger::Counter;
use jackioh_shared::series::{NewSeriesInput, pick_deck};
use serde_json::{Value, json};

use crate::support::common::{economy_app, seat_of};
use crate::support::engine::{
    TEST_PACK_COMMON, TEST_PACK_LOSS, TEST_PACK_RARE, TEST_PACK_WIN, begun_game, fake_deck, hand_card,
    hand_ids, install_test_cards,
};
use crate::support::store::{fake_ref, store, to_json};

const MATCH_ID: &str = "match-pack";
const A: &str = "profile-a";
const B: &str = "profile-b";
const SEED: &str = "seed-1";

fn decks(card: &str) -> (Vec<String>, Vec<String>) {
    (fake_deck(&[card]), fake_deck(&[]))
}

fn seats(card: &str) -> (MatchSeat, MatchSeat) {
    let (first, second) = decks(card);
    (seat_of(json!(A), "p1", json!(first)), seat_of(json!(B), "p2", json!(second)))
}

/// A match of `card` in p1's deck, `ranked` or not, its log p1's play of it after both mulligans.
async fn played(card: &str, ranked: bool, b_is_bot: bool) -> Arc<App> {
    install_test_cards();
    let app = economy_app(true).await;
    fake_ref(&app).lock().await.reset();
    let _ =
        fake_ref(&app).lock().await.seed_profile(json!({ "id": A, "rating": 1000.0, "inMatchId": MATCH_ID }));
    let b = if b_is_bot {
        json!({ "id": B, "rating": 1000.0, "inMatchId": MATCH_ID, "kind": "bot" })
    } else {
        json!({ "id": B, "rating": 1000.0, "inMatchId": MATCH_ID })
    };
    let _ = fake_ref(&app).lock().await.seed_profile(b);
    let (first, second) = seats(card);
    let started_at = now_ms();
    let row: MatchRow = serde_json::from_value(json!({
        "id": MATCH_ID,
        "seed": SEED,
        "players": [A, B],
        "decks": [to_json(&first)["deck"], to_json(&second)["deck"]],
        "catalogVersion": jackioh_cards::catalog_version(),
        "ranked": ranked,
        "status": "live",
        "createdAt": started_at,
        "finishedAt": null,
        "clocks": to_json(&initial_clocks(started_at)),
    }))
    .expect("a MatchRow");
    store!(app, |t| t.matches_create(&row));
    let opening = begun_game(SEED, decks(card));
    let pack = hand_card(&opening, PlayerId::P1, card).expect("the Quickdraw card is dealt to p1");
    let inputs = [
        json!({ "type": "mulligan", "keep": hand_ids(&opening, PlayerId::P1), "playerId": "p1" }),
        json!({ "type": "mulligan", "keep": hand_ids(&opening, PlayerId::P2), "playerId": "p2" }),
        json!({ "type": "play", "instanceId": pack, "playerId": "p1" }),
    ];
    append_log(&app, &inputs).await;
    app
}

async fn append_log(app: &App, inputs: &[Value]) {
    let rows: Vec<MatchActionRow> = inputs
        .iter()
        .enumerate()
        .map(|(n, input)| {
            let seq = i64::try_from(n).expect("a count") + 1;
            let mut input = input.clone();
            input["nonce"] = json!(format!("log-{seq}"));
            MatchActionRow {
                match_id: MATCH_ID.to_owned(),
                seq,
                action: serde_json::from_value(input).expect("an Action"),
                at: now_ms(),
            }
        })
        .collect();
    store!(app, |t| t.matches_append_actions(&rows));
}

async fn record(app: &Arc<App>, card: &str, winner: Winner) {
    record_result(
        app,
        RecordResultInput {
            match_id: MATCH_ID.to_owned(),
            seats: seats(card),
            outcome: TerminalOutcome { winner, reason: GameOverReason::HeroDeath },
            turns: 1,
            at: now_ms(),
            last_boards: None,
            final_hash: None,
            conduct: Vec::new(),
        },
    )
    .await
    .expect("the result is written");
}

/// The pack cards `profile` holds.
async fn pack_cards(app: &App, profile: &str) -> i64 {
    store!(app, |t| t.collection_get(profile))
        .iter()
        .filter(|entry| entry.card_id == TEST_PACK_COMMON || entry.card_id == TEST_PACK_RARE)
        .map(|entry| entry.quantity)
        .sum()
}

async fn counter(app: &App, profile: &str, which: Counter) -> i64 {
    store!(app, |t| t.economy_counters_get(profile))
        .iter()
        .find(|entry| entry.counter == which && entry.pack.is_empty())
        .map_or(0, |entry| entry.value)
}

/// Freezes the match's loadouts with a bot token on the seats `automated` names (R7859002): the token's
/// account stays an ordinary profile.
async fn freeze_automated(app: &App, automated: (bool, bool)) {
    let loadout = |automated: bool| -> Loadout {
        serde_json::from_value(json!({
            "seat": {
                "table": "table-felt", "field": "field-none", "cardBack": "card-back-standard",
                "foil": "foil-none", "finish": "finish-plain", "border": "border-standard",
            },
            "cards": [],
            "automated": automated,
        }))
        .expect("a Loadout")
    };
    fake_ref(app).lock().await.tables.matches[0].loadouts =
        Some((loadout(automated.0), loadout(automated.1)));
}

/// Makes the match `played` set up the first game of a ranked Conquest series.
async fn in_conquest_series(app: &App) {
    let trio = |owner: &str| {
        let deck = |slot: u8| json!({ "name": format!("{owner} {slot}"), "cards": fake_deck(&[]) });
        json!({ "name": owner, "decks": [deck(0), deck(1), deck(2)] })
    };
    let input: NewSeriesInput = serde_json::from_value(json!({
        "seriesId": "series-pack",
        "firstMatchId": MATCH_ID,
        "sides": [{ "profileId": A, "trio": trio("a") }, { "profileId": B, "trio": trio("b") }],
        "seedBase": SEED,
        "catalogVersion": jackioh_cards::catalog_version(),
        "ranked": true,
    }))
    .expect("a NewSeriesInput");
    let mut tx = app.db.begin(None).await.expect("store.tx");
    let mut row = start_series(app, input, &mut tx).await.expect("the series starts");
    tx.commit().await.expect("the series commits");
    for (slot, seat) in [(0, PlayerId::P1), (1, PlayerId::P2)] {
        let next = pick_deck(&row, seat, slot, now_ms(), None).expect("the pick");
        let _ = store!(app, |t| t.series_update(&next));
        row = next;
    }
}

/// The ledger rows the grant wrote for `profile`: those whose `ref` is the credit's log. The game's own pay
/// references the bare match id.
async fn grant_rows(app: &App, profile: &str) -> usize {
    let ledger = to_json(&store!(app, |t| t.economy_ledger_get(profile)));
    ledger
        .as_object()
        .expect("a ledger")
        .values()
        .flat_map(|rows| rows.as_array().expect("a list of rows"))
        .filter(|row| row["reference"].as_str().is_some_and(|reference| reference.contains("\"slots\"")))
        .count()
}

/// The Jlore the finished game itself paid `profile`.
async fn game_jlore(app: &App, profile: &str) -> i64 {
    store!(app, |t| t.economy_ledger_get(profile))
        .jlore
        .iter()
        .filter(|grant| grant.reason == JloreReason::Game)
        .map(|grant| grant.delta)
        .sum()
}

/// R7769025: `profile` was granted nothing from a pack: no card, no bar point, no ledger row.
async fn assert_kept_nothing(app: &App, profile: &str) {
    assert_eq!(pack_cards(app, profile).await, 0, "{profile} keeps no pack card");
    assert_eq!(counter(app, profile, Counter::CardTokenBar).await, 0, "{profile}'s bar does not move");
    assert_eq!(grant_rows(app, profile).await, 0, "{profile} holds no row of a pack's grant");
}

async fn pity_moved(app: &App, profile: &str) -> bool {
    store!(app, |t| t.economy_counters_get(profile)).iter().any(|entry| {
        matches!(entry.counter, Counter::PityEpic | Counter::PityLegendary | Counter::PityMythic)
    })
}

#[tokio::test]
async fn r7769025_r7769026_a_ranked_winner_keeps_the_packs_cards_and_no_pity_moves() {
    let app = played(TEST_PACK_WIN, true, false).await;
    record(&app, TEST_PACK_WIN, Winner::P1).await;
    // One copy of a card per slot, at most `MAX_COPIES` of each of the two, the rest duplicates.
    let kept = pack_cards(&app, A).await;
    assert!(kept >= 2 && kept <= 2 * i64::from(MAX_COPIES), "{kept} pack cards kept");
    assert!(counter(&app, A, Counter::CardTokenBar).await > 0, "every slot adds its bar points");
    assert!(!pity_moved(&app, A).await, "the account's pity counters stay as they were");
    assert_eq!(pack_cards(&app, B).await, 0);
}

#[tokio::test]
async fn r7769025_a_ranked_loser_keeps_nothing() {
    let app = played(TEST_PACK_LOSS, true, false).await;
    record(&app, TEST_PACK_LOSS, Winner::P2).await;
    assert_eq!(pack_cards(&app, A).await, 0);
    assert_eq!(counter(&app, A, Counter::CardTokenBar).await, 0);
    assert_eq!(pack_cards(&app, B).await, 0, "the winner opened no pack");
}

#[tokio::test]
async fn r7769025_an_unranked_win_keeps_nothing() {
    let app = played(TEST_PACK_WIN, false, false).await;
    record(&app, TEST_PACK_WIN, Winner::P1).await;
    assert_eq!(pack_cards(&app, A).await, 0);
    assert_eq!(counter(&app, A, Counter::CardTokenBar).await, 0);
}

#[tokio::test]
async fn r7769025_a_ranked_win_over_a_bot_keeps_nothing() {
    let app = played(TEST_PACK_WIN, true, true).await;
    record(&app, TEST_PACK_WIN, Winner::P1).await;
    assert_eq!(pack_cards(&app, A).await, 0);
}

#[tokio::test]
async fn r7769025_a_tokens_ranked_win_keeps_nothing_and_still_pays_its_account() {
    let app = played(TEST_PACK_WIN, true, false).await;
    freeze_automated(&app, (true, false)).await;
    record(&app, TEST_PACK_WIN, Winner::P1).await;
    assert_kept_nothing(&app, A).await;
    assert_kept_nothing(&app, B).await;
    assert_eq!(game_jlore(&app, A).await, i64::from(JLORE_LADDER_WIN), "the game still pays its account");
    assert!(!store!(app, |t| t.economy_tracks_get(A)).is_empty(), "and its XP");
}

#[tokio::test]
async fn r7769025_a_ranked_win_over_a_token_keeps_nothing() {
    let app = played(TEST_PACK_WIN, true, false).await;
    freeze_automated(&app, (false, true)).await;
    record(&app, TEST_PACK_WIN, Winner::P1).await;
    assert_kept_nothing(&app, A).await;
    assert_kept_nothing(&app, B).await;
}

#[tokio::test]
async fn r7769025_a_conquest_game_with_a_token_keeps_nothing() {
    // Between two people the same fixture grants, so the zeros below are the token's doing.
    for token in [false, true] {
        let app = played(TEST_PACK_WIN, true, false).await;
        in_conquest_series(&app).await;
        freeze_automated(&app, (false, token)).await;
        record(&app, TEST_PACK_WIN, Winner::P1).await;
        let series = store!(app, |t| t.series_get("series-pack")).expect("the series");
        assert_eq!(series.games.len(), 1, "the result was the series' game");
        assert_eq!(game_jlore(&app, A).await, i64::from(JLORE_CONQUEST_WIN), "paid as a Conquest game");
        if token {
            assert_kept_nothing(&app, A).await;
            assert_kept_nothing(&app, B).await;
        } else {
            assert!(pack_cards(&app, A).await > 0, "a person's Conquest win keeps the pack");
            assert!(grant_rows(&app, A).await > 0, "with its ledger rows");
        }
    }
}

#[tokio::test]
async fn r7769025_a_duplicate_goes_to_the_bars() {
    let app = played(TEST_PACK_WIN, true, false).await;
    let full = [TEST_PACK_COMMON, TEST_PACK_RARE]
        .map(|card_id| CollectionEntry { card_id: card_id.to_owned(), quantity: i64::from(MAX_COPIES) });
    store!(app, |t| t.collection_upsert_quantities(A, &full));
    record(&app, TEST_PACK_WIN, Winner::P1).await;
    assert_eq!(pack_cards(&app, A).await, 2 * i64::from(MAX_COPIES), "no copy past the most");
    assert!(counter(&app, A, Counter::CardTokenBar).await > 0, "the duplicates' points reach the bar");
    assert!(!pity_moved(&app, A).await);
}
