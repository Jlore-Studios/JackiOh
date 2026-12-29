//! Dev accounts and administrative tools (`src/api/dev.rs`, SPEC §14.10, R1300000).

use std::collections::HashSet;
use std::sync::Arc;

use serde_json::{Value, json};

use jackioh_engine::config::{DORMANT_STARSHIP_DEF_ID, GLITCH_DEF_ID, MAX_COPIES};
use jackioh_engine::{Rarity, set_ships};
use jackioh_server::app::{self, App, now_ms};
use jackioh_server::config::{
    CARD_TOKEN_BAR_SIZE, FLEET_TRACK_LEVELS, SET_TRACK_FIRST_LEVEL, SET_TRACK_LEVELS,
};
use jackioh_server::cosmetics::{
    ANIMATED_ART_ID_PREFIX, AUGMENT_ID_PREFIX, Cosmetic, CosmeticKind, CosmeticTrack, JLORIOUS_CARD_BACK,
    JLORIOUS_COSMETICS, VERSION_EXTENDED_ART_ID, VERSION_FULL_ART_ANIMATED_ID, VERSION_FULL_ART_ID,
    VERSION_ID_PREFIX, is_default_look, offered, owns, shipped,
};
use jackioh_server::db::store::{CollectionEntry, CollectionGrant};
use jackioh_server::economy::store::{
    CosmeticGrant, Counter, CounterEntry, CounterGrant, EconomyLedger, EconomyReason, InventoryItem,
    JloreReason, OwnedCosmetics, SetTrack,
};
use jackioh_server::env::{SERVER_ONLY_ENV_VARS, load_env, parse_dev_profile_ids};
use jackioh_shared::economy::math::total_xp_for_level;

use crate::support::common::{api, api_expect, record_store_calls};
use crate::support::deps::{TestAppOptions, add_user, env_with, test_app_with};
use crate::support::store::{fake, q};

const DEV: &str = "d0000000-0000-4000-8000-000000001300";
const OTHER: &str = "d0000000-0000-4000-8000-000000001301";

/// `DEV` listed (upper case reads as the same id), both accounts active; their tokens, dev's first.
async fn dev_app() -> (Arc<App>, String, String) {
    let app = test_app_with(TestAppOptions {
        skip_fixtures: true,
        env: vec![("DEV_PROFILE_IDS".to_string(), DEV.to_uppercase())],
        ..TestAppOptions::default()
    })
    .await;
    let dev = account(&app, DEV, 1).await;
    let other = account(&app, OTHER, 2).await;
    (app, dev, other)
}

async fn account(app: &Arc<App>, id: &str, n: u32) -> String {
    let user_id = format!("user-{n}");
    fake(app).lock().await.seed_profile(json!({
        "id": id,
        "userId": user_id,
        "status": "active",
        "username": format!("Dev{n}"),
        "usernamePrompted": true,
    }));
    add_user(app, &user_id, &format!("{user_id}@example.test"), true)
}

async fn ok(app: &Arc<App>, path: &str, token: &str, body: Value) -> Value {
    let (status, answer) = api(app, "POST", path, token, body).await;
    assert_eq!(status, 200, "{path}: {answer}");
    answer
}

/// The economy and collection methods among `calls`, in order.
fn economy_calls(calls: &std::sync::Mutex<Vec<String>>) -> Vec<String> {
    calls
        .lock()
        .expect("the call log")
        .iter()
        .filter(|method| method.starts_with("economy.") || method.starts_with("collection."))
        .cloned()
        .collect()
}

#[derive(Clone, Debug, PartialEq)]
struct Holdings {
    cards: Vec<CollectionEntry>,
    cosmetics: OwnedCosmetics,
    jlore: i64,
    counters: Vec<CounterEntry>,
    tracks: Vec<SetTrack>,
}

impl Holdings {
    fn cards_empty(&self) -> bool {
        self.cards.is_empty()
    }
    fn cosmetics_empty(&self) -> bool {
        self.cosmetics.cards.is_empty() && self.cosmetics.account.is_empty()
    }
    fn jlore_empty(&self) -> bool {
        self.jlore == 0
    }
    fn counters_empty(&self) -> bool {
        self.counters.is_empty()
    }
    fn tracks_empty(&self) -> bool {
        self.tracks.is_empty()
    }
}

async fn holdings(app: &App, profile_id: &str) -> Holdings {
    let mut tx = app.db.begin(Some(profile_id)).await.expect("begin");
    let mut cards = tx.collection_get(profile_id).await.expect("the collection");
    cards.retain(|entry| entry.quantity > 0);
    cards.sort_by(|a, b| a.card_id.cmp(&b.card_id));
    let cosmetics = tx.economy_cosmetics_get(profile_id).await.expect("the cosmetics");
    let jlore = tx.economy_jlore_get(profile_id).await.expect("the wallet");
    let mut counters = tx.economy_counters_get(profile_id).await.expect("the counters");
    counters.retain(|entry| entry.value > 0);
    let mut tracks = tx.economy_tracks_get(profile_id).await.expect("the tracks");
    tracks.retain(|track| (track.xp, track.level, track.rewards_claimed) != (0, SET_TRACK_FIRST_LEVEL, 0));
    tx.commit().await.expect("commit");
    Holdings { cards, cosmetics, jlore, counters, tracks }
}

async fn ledger(app: &App, profile_id: &str) -> EconomyLedger {
    let mut tx = app.db.begin(Some(profile_id)).await.expect("begin");
    let ledger = tx.economy_ledger_get(profile_id).await.expect("the ledger");
    tx.commit().await.expect("commit");
    ledger
}

async fn card_grants(app: &App, profile_id: &str) -> Vec<CollectionGrant> {
    fake(app).lock().await.grants_for(profile_id)
}

/// The card cosmetics `held` lists, as a set of (card, cosmetic).
fn card_pairs(held: &Holdings) -> HashSet<(&str, &str)> {
    held.cosmetics.cards.iter().map(|owned| (owned.card_id.as_str(), owned.cosmetic_id.as_str())).collect()
}

fn new_marks(before: &EconomyLedger, after: &EconomyLedger) -> Vec<(&'static str, bool, bool)> {
    let mut marks = Vec::new();
    let mut push = |table, rows: Vec<(bool, bool)>| {
        marks.extend(rows.into_iter().map(|(dev_reason, dev)| (table, dev_reason, dev)))
    };
    push(
        "jlore",
        after.jlore[before.jlore.len()..]
            .iter()
            .map(|row| (row.reason == JloreReason::Dev, row.dev))
            .collect(),
    );
    push(
        "inventory",
        after.inventory[before.inventory.len()..]
            .iter()
            .map(|row| (row.reason == EconomyReason::Dev, row.dev))
            .collect(),
    );
    push(
        "counters",
        after.counters[before.counters.len()..]
            .iter()
            .map(|row| (row.reason == EconomyReason::Dev, row.dev))
            .collect(),
    );
    push(
        "tracks",
        after.tracks[before.tracks.len()..]
            .iter()
            .map(|row| (row.reason == EconomyReason::Dev, row.dev))
            .collect(),
    );
    push(
        "quests",
        after.quests[before.quests.len()..]
            .iter()
            .map(|row| (row.reason == EconomyReason::Dev, row.dev))
            .collect(),
    );
    push(
        "cosmetics",
        after.cosmetics[before.cosmetics.len()..]
            .iter()
            .map(|row| (row.reason == EconomyReason::Dev, row.dev))
            .collect(),
    );
    marks
}

/// The cards a fill grants: §14's collectable ones (non-token, unbanned, no card only a rule
/// makes per R1857001 and R5497000, of a set that ships).
fn collectable(app: &App) -> Vec<String> {
    app.catalog
        .card_ids
        .iter()
        .filter(|card_id| {
            !app.catalog.is_token(card_id)
                && !app.catalog.is_banned(card_id)
                && !app.catalog.is_rule_made(card_id)
                && app.catalog.defs.get(*card_id).is_some_and(|def| set_ships(def.set))
        })
        .cloned()
        .collect()
}

// The list (§14.10: read at boot, a malformed id fails it)

#[test]
fn r1300000_unset_or_blank_lists_no_dev_account() {
    assert_eq!(parse_dev_profile_ids(None), Ok(Vec::new()));
    assert_eq!(parse_dev_profile_ids(Some(" , ")), Ok(Vec::new()));
    let env = load_env(&env_with(&[])).expect("a valid environment");
    assert_eq!(env.dev_profile_ids, Vec::<String>::new());
    let env = load_env(&env_with(&[("DEV_PROFILE_IDS", "  ")])).expect("a valid environment");
    assert_eq!(env.dev_profile_ids, Vec::<String>::new());
}

#[test]
fn r1300000_parses_a_comma_separated_list_to_canonical_ids() {
    let listed = format!(
        " {} ,{},, {} ",
        DEV.to_uppercase(),
        OTHER.replace('-', ""),
        "D0000000-0000-4000-8000-000000001302"
    );
    let env = load_env(&env_with(&[("DEV_PROFILE_IDS", &listed)])).expect("a valid environment");
    assert_eq!(
        env.dev_profile_ids,
        vec![DEV.to_string(), OTHER.to_string(), "d0000000-0000-4000-8000-000000001302".to_string()]
    );
    // The ids are account secret IDs: a debug print says how many, never which.
    let printed = format!("{env:?}");
    assert!(!printed.contains(DEV) && !printed.contains(OTHER), "{printed}");
}

#[test]
fn r1300000_a_malformed_id_fails_the_boot_naming_it() {
    let listed = format!("{DEV},not-a-uuid, 1234");
    let refused = load_env(&env_with(&[("DEV_PROFILE_IDS", &listed)])).expect_err("a malformed id");
    let message = refused.to_string();
    assert!(message.contains("DEV_PROFILE_IDS"), "{message}");
    assert!(message.contains("\"not-a-uuid\""), "{message}");
    assert!(message.contains("\"1234\""), "{message}");
    assert!(!message.contains(DEV), "a well-formed id is not named: {message}");

    let mut source = env_with(&[("DEV_PROFILE_IDS", "not-a-uuid")]);
    source.insert("E2E".to_string(), "1".to_string());
    let refused = app::load_server_env(&source).expect_err("the end-to-end server refuses it too");
    let message = format!("{refused:#}");
    assert!(message.contains("DEV_PROFILE_IDS") && message.contains("\"not-a-uuid\""), "{message}");
}

#[test]
fn dev_profile_ids_is_server_only() {
    assert!(SERVER_ONLY_ENV_VARS.contains(&"DEV_PROFILE_IDS"));
}

// The server decides (CLAUDE.md rule 7)

#[tokio::test]
async fn r1300000_me_says_is_dev_for_a_listed_account_only() {
    let (app, dev, other) = dev_app().await;
    let (status, me) = api(&app, "GET", "/api/auth/me", &dev, Value::Null).await;
    assert_eq!((status, &me["isDev"]), (200, &json!(true)), "{me}");
    let (status, me) = api(&app, "GET", "/api/auth/me", &other, Value::Null).await;
    assert_eq!((status, &me["isDev"]), (200, &json!(false)), "{me}");
}

#[tokio::test]
async fn r1300000_a_non_dev_gets_403_on_every_dev_route_and_nothing_is_written() {
    let (app, _dev, other) = dev_app().await;
    let routes: Vec<(&str, String)> = app::ROUTES
        .iter()
        .filter(|(_, path, _, _)| path.starts_with("/api/dev/"))
        .map(|(method, path, _, _)| {
            let path = path.replace(":part", "everything").replace(":bar", "card");
            (*method, path.replace(":questId", "win-1"))
        })
        .collect();
    assert_eq!(
        routes,
        vec![
            ("POST", "/api/dev/quests".to_string()),
            ("POST", "/api/dev/quests/win-1/complete".to_string()),
            ("POST", "/api/dev/xp".to_string()),
            ("POST", "/api/dev/jlore".to_string()),
            ("POST", "/api/dev/fill".to_string()),
            ("POST", "/api/dev/cosmetics".to_string()),
            ("POST", "/api/dev/clear/everything".to_string()),
            ("POST", "/api/dev/bar/card".to_string()),
            ("POST", "/api/dev/stats-refresh".to_string()),
            ("POST", "/api/dev/synthetic".to_string()),
        ]
    );
    for (method, path) in &routes {
        let body = json!({ "setId": "Core", "xp": 100, "jlore": 50 });
        let (status, answer) = api(&app, method, path, &other, body).await;
        assert_eq!(status, 403, "{method} {path}: {answer}");
        assert_eq!(answer["error"]["code"], json!("forbidden"), "{method} {path}: {answer}");
    }
    assert_eq!(ledger(&app, OTHER).await, EconomyLedger::default());
    assert_eq!(card_grants(&app, OTHER).await, Vec::<CollectionGrant>::new());
}

// Give

#[tokio::test]
async fn r1300000_giving_xp_moves_the_track_through_the_level_curve_marked_dev() {
    let (app, dev, _other) = dev_app().await;
    let to_ten = total_xp_for_level(10);
    let answer = ok(&app, "/api/dev/xp", &dev, json!({ "setId": "Core", "xp": to_ten })).await;
    assert_eq!(answer["track"], json!({ "setId": "Core", "xp": to_ten, "level": 10, "rewardsClaimed": 0 }));
    let tracks = ledger(&app, DEV).await.tracks;
    assert_eq!(tracks.len(), 1);
    let row = &tracks[0];
    assert_eq!(
        (row.set_id.as_str(), row.xp, row.levels, row.rewards, row.reason, row.dev),
        ("Core", to_ten, 9, 0, EconomyReason::Dev, true)
    );

    // §14.7: a track has `SET_TRACK_LEVELS` levels, however much XP it holds.
    let past_the_last = total_xp_for_level(SET_TRACK_LEVELS + 1);
    let answer = ok(&app, "/api/dev/xp", &dev, json!({ "setId": "Core", "xp": past_the_last })).await;
    assert_eq!(answer["track"]["level"], json!(SET_TRACK_LEVELS));
    assert_eq!(answer["track"]["xp"], json!(to_ten + past_the_last));
    assert_eq!(ledger(&app, DEV).await.tracks[1].levels, i64::from(SET_TRACK_LEVELS) - 10);

    // positive whole number write nothing.
    for body in [
        json!({ "setId": "Boss", "xp": 100 }),
        json!({ "setId": "Nowhere", "xp": 100 }),
        json!({ "xp": 100 }),
        json!({ "setId": "Core", "xp": 0 }),
        json!({ "setId": "Core", "xp": -5 }),
        json!({ "setId": "Core", "xp": 1.5 }),
        json!({ "setId": "Core" }),
    ] {
        let (status, answer) = api(&app, "POST", "/api/dev/xp", &dev, body.clone()).await;
        assert_eq!(status, 400, "{body}: {answer}");
    }
    assert_eq!(ledger(&app, DEV).await.tracks.len(), 2);
}

#[tokio::test]
async fn r1300000_giving_jlore_adds_it_marked_dev() {
    let (app, dev, _other) = dev_app().await;
    assert_eq!(ok(&app, "/api/dev/jlore", &dev, json!({ "jlore": 50 })).await, json!({ "jlore": 50 }));
    assert_eq!(ok(&app, "/api/dev/jlore", &dev, json!({ "jlore": 25 })).await, json!({ "jlore": 75 }));
    let rows: Vec<(i64, JloreReason, bool)> =
        ledger(&app, DEV).await.jlore.iter().map(|row| (row.delta, row.reason, row.dev)).collect();
    assert_eq!(rows, vec![(50, JloreReason::Dev, true), (25, JloreReason::Dev, true)]);
    for body in [json!({ "jlore": 0 }), json!({ "jlore": 2.5 }), json!({ "jlore": "50" })] {
        let (status, answer) = api(&app, "POST", "/api/dev/jlore", &dev, body.clone()).await;
        assert_eq!(status, 400, "{body}: {answer}");
    }
    assert_eq!(holdings(&app, DEV).await.jlore, 75);
}

// Fill

fn offered_pairs<'a>(registry: &'a [Cosmetic], cards: &'a [String]) -> Vec<(&'a str, &'a str)> {
    registry
        .iter()
        .filter(|cosmetic| cosmetic.kind.is_offered())
        .flat_map(|cosmetic| {
            cards
                .iter()
                .filter(|card| offered(cosmetic, Some(card.as_str())))
                .map(|card| (card.as_str(), cosmetic.id.as_str()))
        })
        .collect()
}

#[tokio::test]
async fn r2725001_r3017000_dev_fill_grants_each_version_on_every_offered_card() {
    let (app, dev, _other) = dev_app().await;
    let cards = collectable(&app);
    let registry = shipped().expect("the registry parses");
    let expected = offered_pairs(&registry, &cards);
    for cosmetic in registry.iter().filter(|cosmetic| cosmetic.kind.is_offered()) {
        let on: Vec<&str> =
            expected.iter().filter(|(_, id)| *id == cosmetic.id).map(|(card, _)| *card).collect();
        assert!(!on.is_empty() && on.len() < cards.len(), "{}: {}", cosmetic.id, on.len());
    }
    ok(&app, "/api/dev/fill", &dev, json!({})).await;
    let held = holdings(&app, DEV).await;
    let mut granted: Vec<(&str, &str)> = held
        .cosmetics
        .cards
        .iter()
        .filter(|row| {
            row.cosmetic_id.starts_with(VERSION_ID_PREFIX) || row.cosmetic_id.starts_with(AUGMENT_ID_PREFIX)
        })
        .map(|row| (row.card_id.as_str(), row.cosmetic_id.as_str()))
        .collect();
    let mut expected = expected;
    granted.sort_unstable();
    expected.sort_unstable();
    assert_eq!(granted, expected);
}

#[tokio::test]
async fn r1300000_r2755000_fill_grants_every_card_and_every_cosmetic_but_the_jlorious_back_marked_dev() {
    let (app, dev, _other) = dev_app().await;
    let cards = collectable(&app);
    let registry = shipped().expect("the registry parses");
    let per_card =
        |kind: CosmeticKind| matches!(kind, CosmeticKind::Foil | CosmeticKind::Finish | CosmeticKind::Border);
    let card_cosmetics: Vec<&str> = registry
        .iter()
        .filter(|cosmetic| !cosmetic.default && per_card(cosmetic.kind))
        .map(|cosmetic| cosmetic.id.as_str())
        .collect();
    // R1313000: a full art is owned on the one card it names; R2725001: a version or an augment on each
    // card it is offered.
    let full_arts: Vec<(&str, &str)> = registry
        .iter()
        .filter(|cosmetic| cosmetic.kind == CosmeticKind::FullArt)
        .filter_map(|cosmetic| Some((cosmetic.card.as_deref()?, cosmetic.id.as_str())))
        .chain(offered_pairs(&registry, &cards))
        .collect();
    let mut account_cosmetics: Vec<String> = registry
        .iter()
        .filter(|cosmetic| {
            !cosmetic.default
                && !cosmetic.kind.is_per_card()
                // R2755000: only reaching Jlorious grants it.
                && !cosmetic.jlorious
        })
        .map(|cosmetic| cosmetic.id.clone())
        .collect();
    account_cosmetics.sort();
    assert!(
        !cards.is_empty()
            && !card_cosmetics.is_empty()
            && !full_arts.is_empty()
            && !account_cosmetics.is_empty()
    );
    let on_cards = cards.len() * card_cosmetics.len() + full_arts.len();
    // The long lists, looked up in a set: tens of thousands of rows are checked against them.
    let full_art_pairs: HashSet<(&str, &str)> = full_arts.iter().copied().collect();

    let answer = ok(&app, "/api/dev/fill", &dev, json!({})).await;
    assert_eq!(
        answer,
        json!({
            "cards": cards.len(),
            "cosmetics": on_cards + account_cosmetics.len(),
        })
    );

    let held = holdings(&app, DEV).await;
    let mut expected_cards = cards.clone();
    expected_cards.sort();
    assert_eq!(held.cards.iter().map(|entry| entry.card_id.clone()).collect::<Vec<_>>(), expected_cards);
    assert!(held.cards.iter().all(|entry| entry.quantity == i64::from(MAX_COPIES)));
    assert_eq!(held.cosmetics.cards.len(), on_cards);
    assert_eq!(held.cosmetics.account, account_cosmetics);
    assert!(!held.cosmetics.account.iter().any(|id| id == JLORIOUS_CARD_BACK));
    assert!(
        held.cosmetics.cards.iter().all(|owned| {
            card_cosmetics.contains(&owned.cosmetic_id.as_str())
                || full_art_pairs.contains(&(owned.card_id.as_str(), owned.cosmetic_id.as_str()))
        }),
        "a default or unknown cosmetic was granted, or a full art on another card"
    );
    let held_pairs = card_pairs(&held);
    assert!(full_arts.iter().all(|pair| held_pairs.contains(pair)));

    let grants = card_grants(&app, DEV).await;
    assert_eq!(grants.len(), cards.len());
    assert!(
        grants.iter().all(|grant| grant.reason == "dev" && grant.dev && grant.delta == i64::from(MAX_COPIES))
    );
    let after = ledger(&app, DEV).await;
    let marks = new_marks(&EconomyLedger::default(), &after);
    assert_eq!(marks.len(), on_cards + account_cosmetics.len());
    assert!(marks.iter().all(|(table, dev_reason, dev)| *table == "cosmetics" && *dev_reason && *dev));

    assert_eq!(ok(&app, "/api/dev/fill", &dev, json!({})).await, json!({ "cards": 0, "cosmetics": 0 }));
    assert_eq!(card_grants(&app, DEV).await.len(), cards.len());
    assert_eq!(ledger(&app, DEV).await, after);
}

/// R1857001, R5497000: Glitch and the Dormant Starship are made only by a rule, in no deck, so
/// no saved pick or stamp of them could ever reach a game: the dev grant list holds neither,
/// while still holding an ordinary card of the Starship's set.
#[tokio::test]
async fn r5497000_dev_fill_grants_no_rule_made_card() {
    let (app, dev, _other) = dev_app().await;
    // PREMISE: both ids are in the catalog: only R5497000 keeps them out of the grant list.
    for id in [GLITCH_DEF_ID, DORMANT_STARSHIP_DEF_ID] {
        assert!(app.catalog.card_ids.iter().any(|known| known == id), "{id}");
    }
    let ordinary = app
        .catalog
        .card_ids
        .iter()
        .find(|id| {
            id.starts_with("stinkyscape-") && !app.catalog.is_token(id) && !app.catalog.is_rule_made(id)
        })
        .cloned()
        .expect("Stinkyscape ships an ordinary card");
    let cards = collectable(&app);
    assert!(!cards.iter().any(|id| id == GLITCH_DEF_ID || id == DORMANT_STARSHIP_DEF_ID));
    assert!(cards.iter().any(|id| id == &ordinary), "{ordinary}");

    ok(&app, "/api/dev/fill", &dev, json!({})).await;
    let held = holdings(&app, DEV).await;
    assert!(held.cards.iter().any(|entry| entry.card_id == ordinary));
    assert!(
        held.cards
            .iter()
            .all(|entry| entry.card_id != GLITCH_DEF_ID && entry.card_id != DORMANT_STARSHIP_DEF_ID)
    );
}

#[tokio::test]
async fn r3335002_fill_grants_every_fleet_reward_but_not_the_jlorious_starship() {
    let (app, dev, _other) = dev_app().await;
    let registry = shipped().expect("the registry parses");
    let on_track = |track: CosmeticTrack| -> Vec<String> {
        registry
            .iter()
            .filter(|cosmetic| cosmetic.track == Some(track))
            .map(|cosmetic| cosmetic.id.clone())
            .collect()
    };
    let (fleet, hall) = (on_track(CosmeticTrack::Fleet), on_track(CosmeticTrack::HallOfFame));
    assert_eq!(fleet.len(), FLEET_TRACK_LEVELS as usize);
    assert!(!hall.is_empty());
    ok(&app, "/api/dev/fill", &dev, json!({})).await;
    let held = holdings(&app, DEV).await;
    // §14.10: a dev account wears every Fleet track reward, and the Hall of Fame's (R8366003); only Jlorious
    // grants the Jlorious Starship, as the card back.
    for id in fleet.iter().chain(&hall) {
        assert!(held.cosmetics.account.contains(id), "{id}");
    }
    for id in JLORIOUS_COSMETICS {
        assert!(!held.cosmetics.account.iter().any(|owned| owned == id), "{id}");
    }
    // Each Starship kind's default stays owned with no row (§14.2).
    for kind in CosmeticKind::STARSHIP {
        let default = registry
            .iter()
            .find(|cosmetic| cosmetic.kind == kind && cosmetic.default)
            .map(|cosmetic| cosmetic.id.clone())
            .expect("a default per Starship kind");
        assert!(!held.cosmetics.account.contains(&default), "{default}");
    }
}

#[tokio::test]
async fn r3156001_unlocking_cosmetics_grants_what_the_fill_does_of_them_and_no_card_marked_dev() {
    let (app, dev, _other) = dev_app().await;
    let cards_before = holdings(&app, DEV).await.cards;
    let before = ledger(&app, DEV).await;

    let answer = ok(&app, "/api/dev/cosmetics", &dev, json!({})).await;
    let written = answer["cosmetics"].as_u64().expect("a count of cosmetics");
    assert!(written > 0, "{answer}");
    assert_eq!(answer, json!({ "cosmetics": written }));

    let held = holdings(&app, DEV).await;
    assert_eq!(held.cards, cards_before);
    assert_eq!(card_grants(&app, DEV).await, Vec::<CollectionGrant>::new());
    let mut tx = app.db.begin(Some(DEV)).await.expect("begin");
    let proficiency = tx.economy_card_proficiency_get(DEV).await.expect("the proficiency");
    tx.commit().await.expect("commit");
    assert!(proficiency.is_empty(), "{proficiency:?}");
    assert!(!held.cosmetics.account.iter().any(|id| id == JLORIOUS_CARD_BACK));
    let after = ledger(&app, DEV).await;
    let marks = new_marks(&before, &after);
    assert_eq!(marks.len(), usize::try_from(written).expect("a count"));
    assert!(marks.iter().all(|(table, dev_reason, dev)| *table == "cosmetics" && *dev_reason && *dev));

    assert_eq!(ok(&app, "/api/dev/cosmetics", &dev, json!({})).await, json!({ "cosmetics": 0 }));
    assert_eq!(ledger(&app, DEV).await, after);

    // account's fill grants as many.
    assert_eq!(ok(&app, "/api/dev/fill", &dev, json!({})).await["cosmetics"], json!(0));
    let (fresh, fresh_dev, _) = dev_app().await;
    assert_eq!(ok(&fresh, "/api/dev/fill", &fresh_dev, json!({})).await["cosmetics"], json!(written));
}

#[tokio::test]
async fn r3156001_a_non_dev_unlocking_cosmetics_gets_403_and_nothing_is_written() {
    let (app, _dev, other) = dev_app().await;
    let answer = api_expect(403, &app, "POST", "/api/dev/cosmetics", &other, json!({})).await;
    assert_eq!(answer["error"]["code"], json!("forbidden"), "{answer}");
    assert_eq!(ledger(&app, OTHER).await, EconomyLedger::default());
}

#[tokio::test]
async fn r2715000_fill_grants_each_full_art_card_its_animated_art() {
    let (app, dev, _other) = dev_app().await;
    let registry = shipped().expect("the registry parses");
    // The 21 Animated arts, each on the one card it names (R1313000, R2715000).
    let animated: Vec<(&str, &str)> = registry
        .iter()
        .filter(|cosmetic| cosmetic.kind == CosmeticKind::FullArt)
        .filter(|cosmetic| cosmetic.id.starts_with(ANIMATED_ART_ID_PREFIX))
        .filter_map(|cosmetic| Some((cosmetic.card.as_deref()?, cosmetic.id.as_str())))
        .collect();
    assert_eq!(animated.len(), 21);
    assert!(
        holdings(&app, DEV).await.cosmetics.cards.is_empty(),
        "the dev account starts with no per-card cosmetic"
    );

    ok(&app, "/api/dev/fill", &dev, json!({})).await;

    let held = holdings(&app, DEV).await;
    for (card, id) in &animated {
        let on: Vec<&str> = held
            .cosmetics
            .cards
            .iter()
            .filter(|owned| owned.cosmetic_id == *id)
            .map(|owned| owned.card_id.as_str())
            .collect();
        assert_eq!(on, [*card], "{id}");
    }
    let rows: Vec<(bool, bool)> = ledger(&app, DEV)
        .await
        .cosmetics
        .iter()
        .filter(|row| row.cosmetic_id.starts_with(ANIMATED_ART_ID_PREFIX))
        .map(|row| (row.reason == EconomyReason::Dev, row.dev))
        .collect();
    assert_eq!(rows, vec![(true, true); animated.len()]);
}

#[tokio::test]
async fn r3343000_dev_fill_writes_no_default_look_and_owns_it_by_rule() {
    let (app, dev, _other) = dev_app().await;
    let registry = shipped().expect("the registry parses");
    let by_id =
        |id: &str| registry.iter().find(|cosmetic| cosmetic.id == id).unwrap_or_else(|| panic!("{id} ships"));
    let (full_art, extended) = (by_id(VERSION_FULL_ART_ID), by_id(VERSION_EXTENDED_ART_ID));
    let rarity = |card: &str| app.catalog.defs.get(card).map(|def| def.rarity);
    assert_eq!(rarity("core-100"), Some(Rarity::Mythic));
    assert_eq!(rarity("core-052"), Some(Rarity::Legendary));
    ok(&app, "/api/dev/fill", &dev, json!({})).await;
    let held = holdings(&app, DEV).await;
    let held_pairs = card_pairs(&held);
    let row = |card: &str, id: &str| held_pairs.contains(&(card, id));
    // R3343000: a Mythic's Default draws Full art's first level and a Legendary's Extended art's, so the fill
    // writes no default look.
    let defaults: Vec<(&str, &str)> = held
        .cosmetics
        .cards
        .iter()
        .filter(|owned| match rarity(&owned.card_id) {
            Some(Rarity::Mythic) => owned.cosmetic_id == VERSION_FULL_ART_ID,
            Some(Rarity::Legendary) => owned.cosmetic_id == VERSION_EXTENDED_ART_ID,
            _ => false,
        })
        .chain(held.cosmetics.cards.iter().filter(|owned| {
            registry
                .iter()
                .any(|cosmetic| cosmetic.id == owned.cosmetic_id && is_default_look(cosmetic, &owned.card_id))
        }))
        .map(|owned| (owned.card_id.as_str(), owned.cosmetic_id.as_str()))
        .collect();
    assert_eq!(defaults, Vec::<(&str, &str)>::new());
    // Where no default look, it writes them: Full art on The Mother Pancake, Extended art on Scratch Pad.
    assert!(row("classicplus-012", VERSION_FULL_ART_ID));
    assert!(row("meditativeplus-026", VERSION_EXTENDED_ART_ID));
    // The account owns each default look there by rule, so the level above it, which the fill wrote, has
    // every level below it owned (R3015004).
    for owned in [&held.cosmetics, &OwnedCosmetics::default()] {
        assert!(owns(full_art, Some("core-100"), owned));
        assert!(owns(extended, Some("core-052"), owned));
    }
    assert!(row("core-100", VERSION_FULL_ART_ANIMATED_ID));
    assert!(row("core-052", "version-extended-art-animated"));
    for card in collectable(&app) {
        match rarity(&card) {
            Some(Rarity::Mythic) => assert!(owns(full_art, Some(&card), &held.cosmetics), "{card}"),
            Some(Rarity::Legendary) => assert!(owns(extended, Some(&card), &held.cosmetics), "{card}"),
            _ => {}
        }
    }
}

// Clear

async fn stocked() -> (Arc<App>, String) {
    let (app, dev, _other) = dev_app().await;
    ok(&app, "/api/dev/fill", &dev, json!({})).await;
    ok(&app, "/api/dev/jlore", &dev, json!({ "jlore": 500 })).await;
    ok(&app, "/api/dev/xp", &dev, json!({ "setId": "Core", "xp": total_xp_for_level(10) })).await;
    let mut tx = app.db.begin(Some(DEV)).await.expect("begin");
    tx.economy_counters_grant(&CounterGrant {
        profile_id: DEV.to_string(),
        counter: Counter::PityEpic,
        pack: String::new(),
        delta: 3,
        reason: EconomyReason::PackOpen,
        reference: None,
        dev: false,
        at: now_ms(),
    })
    .await
    .expect("the counter")
    .expect("a count");
    tx.commit().await.expect("commit");
    let held = holdings(&app, DEV).await;
    assert!(
        !held.cards_empty()
            && !held.cosmetics_empty()
            && !held.jlore_empty()
            && !held.counters_empty()
            && !held.tracks_empty(),
        "{held:?}"
    );
    (app, dev)
}

#[tokio::test]
async fn r1300000_each_clear_removes_only_what_it_names() {
    type Empty = fn(&Holdings) -> bool;
    let parts: [(&str, Empty); 5] = [
        ("cards", Holdings::cards_empty),
        ("cosmetics", Holdings::cosmetics_empty),
        ("jlore", Holdings::jlore_empty),
        ("counters", Holdings::counters_empty),
        ("tracks", Holdings::tracks_empty),
    ];
    for (part, emptied) in parts {
        let (app, dev) = stocked().await;
        let before = holdings(&app, DEV).await;
        let ledger_before = ledger(&app, DEV).await;
        let grants_before = card_grants(&app, DEV).await.len();

        let answer = ok(&app, &format!("/api/dev/clear/{part}"), &dev, json!({})).await;
        let after = holdings(&app, DEV).await;
        assert!(emptied(&after), "{part}: {after:?}");
        let named = |name: &str| name == part;
        assert!(named("cards") || after.cards == before.cards, "{part}: the cards");
        assert!(named("cosmetics") || after.cosmetics == before.cosmetics, "{part}: the cosmetics");
        assert!(named("jlore") || after.jlore == before.jlore, "{part}: the Jlore");
        assert!(named("counters") || after.counters == before.counters, "{part}: the counters");
        assert!(named("tracks") || after.tracks == before.tracks, "{part}: the tracks");

        let grants = card_grants(&app, DEV).await;
        let new_grants = &grants[grants_before..];
        assert!(new_grants.iter().all(|grant| grant.reason == "dev" && grant.dev), "{part}");
        let marks = new_marks(&ledger_before, &ledger(&app, DEV).await);
        assert!(marks.iter().all(|(_, dev_reason, dev)| *dev_reason && *dev), "{part}: {marks:?}");
        let written = new_grants.len() + marks.len();
        assert!(written > 0, "{part}");
        assert_eq!(answer, json!({ "written": written }), "{part}");

        assert_eq!(
            ok(&app, &format!("/api/dev/clear/{part}"), &dev, json!({})).await,
            json!({ "written": 0 }),
            "{part}"
        );
        if part == "cards" {
            let (status, collection) = api(&app, "GET", "/api/collection", &dev, Value::Null).await;
            assert_eq!((status, &collection["entries"]), (200, &json!([])), "{collection}");
        }
    }
}

#[tokio::test]
async fn r1300000_clearing_everything_empties_all_five_and_a_bogus_part_is_no_clear() {
    let (app, dev) = stocked().await;
    let answer = api_expect(404, &app, "POST", "/api/dev/clear/bogus", &dev, json!({})).await;
    assert_eq!(answer["error"]["code"], json!("not_found"));

    let ledger_before = ledger(&app, DEV).await;
    ok(&app, "/api/dev/clear/everything", &dev, json!({})).await;
    let after = holdings(&app, DEV).await;
    assert!(
        after.cards_empty()
            && after.cosmetics_empty()
            && after.jlore_empty()
            && after.counters_empty()
            && after.tracks_empty(),
        "{after:?}"
    );
    let marks = new_marks(&ledger_before, &ledger(&app, DEV).await);
    for table in ["jlore", "counters", "tracks", "cosmetics"] {
        assert!(marks.iter().any(|(written, _, _)| *written == table), "{table}: {marks:?}");
    }
    assert!(marks.iter().all(|(_, dev_reason, dev)| *dev_reason && *dev));
    // Its tracks are back at their start: the first level, no XP, nothing paid (§14.7).
    let mut tx = app.db.begin(Some(DEV)).await.expect("begin");
    let tracks = tx.economy_tracks_get(DEV).await.expect("the tracks");
    tx.commit().await.expect("commit");
    assert_eq!(
        tracks,
        vec![SetTrack {
            set_id: "Core".to_string(),
            xp: 0,
            level: SET_TRACK_FIRST_LEVEL,
            rewards_claimed: 0,
        }]
    );
}

#[tokio::test]
async fn fill_and_every_clear_take_the_accounts_economy_lock_before_they_read() {
    let (app, dev, _other) = dev_app().await;
    for path in [
        "/api/dev/fill",
        "/api/dev/cosmetics",
        "/api/dev/clear/cards",
        "/api/dev/clear/cosmetics",
        "/api/dev/clear/jlore",
        "/api/dev/clear/counters",
        "/api/dev/clear/tracks",
        "/api/dev/fill",
        "/api/dev/clear/everything",
    ] {
        let calls = record_store_calls(&app).await;
        ok(&app, path, &dev, json!({})).await;
        fake(&app).lock().await.on_call = None;
        let asked = economy_calls(&calls);
        assert_eq!(
            asked.first().map(String::as_str),
            Some("economy.lock"),
            "{path}: {:?}",
            &asked[..asked.len().min(3)]
        );
    }
}

// The batch a press writes (R1300000)

/// A cosmetic's ledger row as a press writes it: its card (`None` for the account's), its id, the delta,
/// whether its reason is `dev`, and its `dev` mark.
type Row<'a> = (Option<&'a str>, &'a str, i64, bool, bool);

/// The cosmetic rows `after` holds beyond `before`'s.
fn new_rows<'a>(before: &EconomyLedger, after: &'a EconomyLedger) -> Vec<Row<'a>> {
    after.cosmetics[before.cosmetics.len()..]
        .iter()
        .map(|row| {
            (
                row.card_id.as_deref(),
                row.cosmetic_id.as_str(),
                row.delta,
                row.reason == EconomyReason::Dev,
                row.dev,
            )
        })
        .collect()
}

/// `written` is `expected`, row for row; a failure names the first that differs, not all of them.
fn assert_rows(written: &[Row<'_>], expected: &[Row<'_>]) {
    assert_eq!(written.len(), expected.len(), "the rows written");
    let differs = written.iter().zip(expected).position(|(one, other)| one != other);
    assert_eq!(differs.map(|at| (at, written[at], expected[at])), None);
}

#[tokio::test]
async fn r1300000_a_fill_and_a_clear_write_their_cosmetic_rows_in_order() {
    let (app, dev, _other) = dev_app().await;
    let cards = collectable(&app);
    let registry = shipped().expect("the registry parses");
    // The fill's order: the registry's, a per-card cosmetic on each card it is offered in catalog order.
    let mut every: Vec<(Option<&str>, &str)> = Vec::new();
    for cosmetic in registry.iter().filter(|cosmetic| !cosmetic.default && !cosmetic.jlorious) {
        if cosmetic.kind.is_per_card() {
            every.extend(
                cards
                    .iter()
                    .filter(|card| offered(cosmetic, Some(card.as_str())))
                    .map(|card| (Some(card.as_str()), cosmetic.id.as_str())),
            );
        } else {
            every.push((None, cosmetic.id.as_str()));
        }
    }
    // One cosmetic on a card and one on the account are owned already: the fill writes neither again.
    let on_card = *every.iter().filter(|(card, _)| card.is_some()).nth(1).expect("two card cosmetics");
    let on_account = *every.iter().find(|(card, _)| card.is_none()).expect("an account cosmetic");
    let mut tx = app.db.begin(Some(DEV)).await.expect("begin");
    for (card_id, cosmetic_id) in [on_card, on_account] {
        let granted = tx
            .economy_cosmetics_grant(&CosmeticGrant {
                profile_id: DEV.to_string(),
                card_id: card_id.map(str::to_string),
                cosmetic_id: cosmetic_id.to_string(),
                delta: 1,
                reason: EconomyReason::PackOpen,
                reference: None,
                dev: false,
                at: now_ms(),
            })
            .await
            .expect("the grant");
        assert!(granted, "{cosmetic_id}");
    }
    tx.commit().await.expect("commit");

    let before = ledger(&app, DEV).await;
    let answer = ok(&app, "/api/dev/fill", &dev, json!({})).await;
    let filled = ledger(&app, DEV).await;
    let expected: Vec<Row> = every
        .iter()
        .filter(|row| **row != on_card && **row != on_account)
        .map(|&(card_id, cosmetic_id)| (card_id, cosmetic_id, 1, true, true))
        .collect();
    assert_rows(&new_rows(&before, &filled), &expected);
    assert_eq!(answer["cosmetics"], json!(expected.len()));

    // The clear's order: the holdings' own, the cards' then the account's, each offset once.
    let held = holdings(&app, DEV).await;
    let expected: Vec<Row> = held
        .cosmetics
        .cards
        .iter()
        .map(|owned| (Some(owned.card_id.as_str()), owned.cosmetic_id.as_str()))
        .chain(held.cosmetics.account.iter().map(|id| (None, id.as_str())))
        .map(|(card_id, cosmetic_id)| (card_id, cosmetic_id, -1, true, true))
        .collect();
    let answer = ok(&app, "/api/dev/clear/cosmetics", &dev, json!({})).await;
    assert_rows(&new_rows(&filled, &ledger(&app, DEV).await), &expected);
    assert_eq!(answer, json!({ "written": expected.len() }));
}

/// Issue #10039: the clear takes back what the account owned, so it unpicks a face that needs owning.
#[tokio::test]
async fn r10039001_clearing_cosmetics_unpicks_a_face_no_longer_owned_and_keeps_a_starter() {
    let (app, dev, _other) = dev_app().await;
    let face = async || {
        let held = q!(app, profiles_get_by_id(DEV)).expect("the profile");
        (held.picture, held.frame)
    };
    ok(&app, "/api/dev/fill", &dev, json!({})).await;
    let worn = json!({ "picture": "picture-void", "frame": "frame-carved-wood" });
    api_expect(200, &app, "PUT", "/api/profile/face", &dev, worn).await;
    ok(&app, "/api/dev/clear/cosmetics", &dev, json!({})).await;
    assert_eq!(face().await, (None, Some("frame-carved-wood".to_string())));
    ok(&app, "/api/dev/clear/cosmetics", &dev, json!({})).await;
    assert_eq!(face().await, (None, Some("frame-carved-wood".to_string())));
}

/// More economy and collection calls than one press of a fill or a clear makes, whatever the registry
/// holds: a call per row would pass it many times over.
const DEV_PRESS_STORE_CALLS_MAX: usize = 16;

#[tokio::test]
async fn r1300000_a_fill_and_a_clear_make_a_fixed_number_of_store_calls() {
    let (app, dev, _other) = dev_app().await;
    for (path, batch) in [
        ("/api/dev/fill", "economy.cosmetics.grantAll"),
        ("/api/dev/clear/cosmetics", "economy.cosmetics.clearAll"),
        ("/api/dev/cosmetics", "economy.cosmetics.grantAll"),
        ("/api/dev/clear/everything", "economy.cosmetics.clearAll"),
    ] {
        if path == "/api/dev/clear/everything" {
            ok(&app, "/api/dev/jlore", &dev, json!({ "jlore": 500 })).await;
            ok(&app, "/api/dev/xp", &dev, json!({ "setId": "Core", "xp": total_xp_for_level(10) })).await;
        }
        let calls = record_store_calls(&app).await;
        ok(&app, path, &dev, json!({})).await;
        fake(&app).lock().await.on_call = None;
        let asked = economy_calls(&calls);
        // One more than a press makes, so a call per row fails without printing them all.
        let cosmetics: Vec<&str> = asked
            .iter()
            .map(String::as_str)
            .filter(|method| method.starts_with("economy.cosmetics."))
            .take(3)
            .collect();
        assert_eq!(cosmetics, ["economy.cosmetics.get", batch], "{path}");
        assert!(asked.len() <= DEV_PRESS_STORE_CALLS_MAX, "{path}: {} calls", asked.len());
    }
}

// A bar filled (R1310003)

async fn held_by(app: &App, profile_id: &str, item: InventoryItem, key: &str) -> i64 {
    let mut tx = app.db.begin(Some(profile_id)).await.expect("begin");
    let inventory = tx.economy_inventory_get(profile_id).await.expect("the inventory");
    tx.commit().await.expect("commit");
    inventory.iter().filter(|entry| entry.item == item && entry.key == key).map(|entry| entry.count).sum()
}

async fn counter_of(app: &App, profile_id: &str, counter: Counter) -> i64 {
    let mut tx = app.db.begin(Some(profile_id)).await.expect("begin");
    let counters = tx.economy_counters_get(profile_id).await.expect("the counters");
    tx.commit().await.expect("commit");
    counters
        .iter()
        .find(|entry| entry.counter == counter && entry.pack.is_empty())
        .map_or(0, |entry| entry.value)
}

#[tokio::test]
async fn r1310003_filling_a_bar_pays_its_token_marked_dev() {
    let (app, dev, _other) = dev_app().await;

    // The card bar part way to its size: the fill tops it up, pays one card token and keeps nothing.
    let mut tx = app.db.begin(Some(DEV)).await.expect("begin");
    tx.economy_counters_grant(&CounterGrant {
        profile_id: DEV.to_string(),
        counter: Counter::CardTokenBar,
        pack: String::new(),
        delta: CARD_TOKEN_BAR_SIZE / 2,
        reason: EconomyReason::PackOpen,
        reference: None,
        dev: false,
        at: now_ms(),
    })
    .await
    .expect("the counter")
    .expect("a count");
    tx.commit().await.expect("commit");
    let before = ledger(&app, DEV).await;
    let answer = ok(&app, "/api/dev/bar/card", &dev, json!({})).await;
    assert_eq!(answer, json!({ "written": 2 }));
    assert_eq!(held_by(&app, DEV, InventoryItem::CardToken, "").await, 1);
    assert_eq!(counter_of(&app, DEV, Counter::CardTokenBar).await, 0);
    let marks = new_marks(&before, &ledger(&app, DEV).await);
    assert_eq!(marks, vec![("inventory", true, true), ("counters", true, true)]);

    ok(&app, "/api/dev/bar/card", &dev, json!({})).await;
    assert_eq!(held_by(&app, DEV, InventoryItem::CardToken, "").await, 2);

    // The cosmetic bar pays the cycle's steps in order (§14.5): a Rare token, then an Epic one.
    let before = ledger(&app, DEV).await;
    ok(&app, "/api/dev/bar/cosmetic", &dev, json!({})).await;
    assert_eq!(held_by(&app, DEV, InventoryItem::CosmeticToken, "Rare").await, 1);
    assert_eq!(held_by(&app, DEV, InventoryItem::CosmeticToken, "Epic").await, 0);
    assert_eq!(counter_of(&app, DEV, Counter::CosmeticTokenCycle).await, 1);
    ok(&app, "/api/dev/bar/cosmetic", &dev, json!({})).await;
    assert_eq!(held_by(&app, DEV, InventoryItem::CosmeticToken, "Rare").await, 1);
    assert_eq!(held_by(&app, DEV, InventoryItem::CosmeticToken, "Epic").await, 1);
    assert_eq!(counter_of(&app, DEV, Counter::CosmeticTokenCycle).await, 2);
    assert_eq!(counter_of(&app, DEV, Counter::CosmeticTokenBar).await, 0);
    let marks = new_marks(&before, &ledger(&app, DEV).await);
    assert_eq!(marks.len(), 4, "{marks:?}");
    assert!(marks.iter().all(|(_, dev_reason, dev)| *dev_reason && *dev), "{marks:?}");

    let before = ledger(&app, DEV).await;
    let answer = api_expect(404, &app, "POST", "/api/dev/bar/bogus", &dev, json!({})).await;
    assert_eq!(answer["error"]["code"], json!("not_found"));
    assert_eq!(ledger(&app, DEV).await, before);
}

async fn grant_counter_of(app: &App, counter: Counter, delta: i64) {
    let mut tx = app.db.begin(Some(DEV)).await.expect("begin");
    tx.economy_counters_grant(&CounterGrant {
        profile_id: DEV.to_string(),
        counter,
        pack: String::new(),
        delta,
        reason: EconomyReason::PackOpen,
        reference: None,
        dev: false,
        at: now_ms(),
    })
    .await
    .expect("the counter")
    .expect("a count");
    tx.commit().await.expect("commit");
}

#[tokio::test]
async fn r2728000_a_dev_fill_fills_the_cosmetic_bar_to_its_current_step_s_size() {
    let (app, dev, _other) = dev_app().await;

    // At the cycle's Legendary step with 30 points: the fill tops the bar up, pays a Legendary token and
    // keeps
    // nothing, the cycle's place moved on.
    grant_counter_of(&app, Counter::CosmeticTokenCycle, 2).await;
    grant_counter_of(&app, Counter::CosmeticTokenBar, 30).await;
    let answer = ok(&app, "/api/dev/bar/cosmetic", &dev, json!({})).await;
    assert_eq!(answer, json!({ "written": 3 }));
    assert_eq!(held_by(&app, DEV, InventoryItem::CosmeticToken, "Legendary").await, 1);
    assert_eq!(counter_of(&app, DEV, Counter::CosmeticTokenBar).await, 0);
    assert_eq!(counter_of(&app, DEV, Counter::CosmeticTokenCycle).await, 3);

    // The next step is the second lap's Rare: an empty bar fills whole to it, its points needing no row.
    let answer = ok(&app, "/api/dev/bar/cosmetic", &dev, json!({})).await;
    assert_eq!(answer, json!({ "written": 2 }));
    assert_eq!(held_by(&app, DEV, InventoryItem::CosmeticToken, "Rare").await, 1);
    assert_eq!(counter_of(&app, DEV, Counter::CosmeticTokenBar).await, 0);
    assert_eq!(counter_of(&app, DEV, Counter::CosmeticTokenCycle).await, 4);

    // A bar past its step's size (R1953000) pays every step it holds first, then tops up: at the Epic step,
    // 199 points pay Epic (75) and the pack (100), keeping 24, and the fill tops up the next Rare (50).
    grant_counter_of(&app, Counter::CosmeticTokenBar, 199).await;
    let answer = ok(&app, "/api/dev/bar/cosmetic", &dev, json!({})).await;
    assert_eq!(answer, json!({ "written": 5 }));
    assert_eq!(held_by(&app, DEV, InventoryItem::CosmeticToken, "Epic").await, 1);
    assert_eq!(held_by(&app, DEV, InventoryItem::CosmeticPack, "").await, 1);
    assert_eq!(held_by(&app, DEV, InventoryItem::CosmeticToken, "Rare").await, 2);
    assert_eq!(counter_of(&app, DEV, Counter::CosmeticTokenBar).await, 0);
    assert_eq!(counter_of(&app, DEV, Counter::CosmeticTokenCycle).await, 7);
}
