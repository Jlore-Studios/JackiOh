//! VG #98 ICE's "You keep them if you win the game" (#7769; R7769025, R7769026): after a ranked game between two
//! people, the winner is granted the cards of the packs they opened in it, as a pack opening grants them, in the
//! result's transaction; a loss, an unranked game and a game against a bot grant nothing. The pack is
//! `TEST_PACK_WIN`'s (or `TEST_PACK_LOSS`'s): it opens a pack of `TEST_PACK_SET`, whose two cards are a Common
//! and a Rare, then ends the game, so the result folds with the pack on the opener's seat.

use std::sync::Arc;

use jackioh_engine::config::MAX_COPIES;
use jackioh_engine::{GameOverReason, PlayerId, Winner};
use jackioh_server::actor::clock::initial_clocks;
use jackioh_server::actor::contracts::{RecordResultInput, TerminalOutcome};
use jackioh_server::api::results::record_result;
use jackioh_server::app::{App, now_ms};
use jackioh_server::db::store::{CollectionEntry, MatchActionRow, MatchRow, MatchSeat};
use jackioh_shared::economy::ledger::Counter;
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
