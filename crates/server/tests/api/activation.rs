//! How an account becomes active (`src/api/activation.rs`, SPEC §9.4, R10423000 to R10423004), against a
//! stand-in for Cloudflare. The SQL half and its locks are `store/contract.rs`'s and `store/activation_race.rs`'s.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use serde_json::{Value, json};

use jackioh_server::api::collection::LAUNCH_COPIES;
use jackioh_server::api::e2e::{E2E_TURNSTILE_SITE_KEY, E2E_TURNSTILE_TOKEN};
use jackioh_server::app::{self, App, now_ms};
use jackioh_server::cli::moderate::{ban_profile, set_new_accounts, unban_profile};
use jackioh_server::config::{
    ACTIVATIONS_PER_ADDRESS_PER_DAY, ACTIVATIONS_PER_ADDRESS_PER_HOUR, MIN_ACCOUNT_AGE_YEARS, MS_PER_DAY,
    MS_PER_HOUR, MS_PER_SECOND, SET_TRACK_FIRST_LEVEL, STARTER_CARDS, TERMS_VERSION,
    TURNSTILE_TOKEN_MAX_BYTES,
};
use jackioh_server::db::fake::{E2eStoreOptions, FakeCatalog, create_e2e_store};
use jackioh_server::db::store::{AccountActivation, ProfileStatus};
use jackioh_shared::economy::track_rewards::reward_for_level;

use crate::support::common::code_is;
use crate::support::deps::{add_user, call, json_request, record_logs, send};
use crate::support::store::{advance, fake_lock, q};
use crate::support::test_app::{TestAppOptions, test_app_with, test_env};
use crate::support::turnstile::{Cloudflare, OUR_HOST, SECRET, SITE_KEY, cloudflare, with_fixture_check};

const ACTIVATE: &str = "/api/account/activate";
const ACTIVATION: &str = "/api/account/activation";
const IP: &str = "198.51.100.7";
const OTHER_IP: &str = "198.51.100.8";

/// An app whose store runs R111's launch grant, asking about a token at `url`.
async fn app_at(url: String, extra: &[(&str, &str)]) -> Arc<App> {
    let ours = format!("https://{OUR_HOST}");
    let base = [
        ("TURNSTILE_SITE_KEY", SITE_KEY),
        ("TURNSTILE_SECRET_KEY", SECRET),
        ("PUBLIC_ORIGINS", ours.as_str()),
    ];
    let catalog = FakeCatalog {
        card_ids: STARTER_CARDS.iter().map(|id| (*id).to_string()).collect(),
        is_token: Arc::new(|_: &str| false),
        is_banned: Arc::new(|_: &str| false),
    };
    test_app_with(TestAppOptions {
        env: base
            .iter()
            .chain(extra)
            .map(|(name, value)| ((*name).to_string(), (*value).to_string()))
            .collect(),
        db: Some(create_e2e_store(E2eStoreOptions { catalog, now: Arc::new(now_ms), new_accounts: None })),
        turnstile_url: Some(url),
        ..TestAppOptions::default()
    })
    .await
}

async fn open_app() -> (Arc<App>, Arc<Cloudflare>) {
    let (state, url) = cloudflare().await;
    (app_at(url, &[]).await, state)
}

/// A profile `id` of `status`, with its email confirmed or not and its age check and terms answered or not; its
/// session's token.
async fn person(app: &Arc<App>, id: &str, status: &str, confirmed: bool, consent: bool) -> String {
    let user_id = format!("user-{id}");
    let token = add_user(app, &user_id, &format!("{id}@example.test"), confirmed);
    fake_lock(app)
        .await
        .seed_profile(json!({ "id": id, "userId": user_id, "status": status, "consent": consent }));
    token
}

/// Somebody the check is all that is left for.
async fn ready(app: &Arc<App>, id: &str) -> String {
    person(app, id, "pending", true, true).await
}

async fn activate_from(app: &Arc<App>, token: &str, turnstile: &str, ip: &str) -> (u16, Value) {
    let body = json!({ "turnstileToken": turnstile });
    let (status, _, body) = send(app, json_request("POST", ACTIVATE, &body, Some(token), Some(ip))).await;
    (status, body)
}

async fn activate(app: &Arc<App>, token: &str, turnstile: &str) -> (u16, Value) {
    activate_from(app, token, turnstile, IP).await
}

async fn refused(app: &Arc<App>, token: &str, turnstile: &str, status: u16, code: &str) {
    let (found, body) = activate(app, token, turnstile).await;
    assert!(found == status && code_is(&body, code), "{turnstile}: {found} {body}");
}

fn passed() -> (u16, Value) {
    (200, json!({ "status": "active" }))
}

async fn status_of(app: &App, id: &str) -> ProfileStatus {
    q!(app, profiles_get_by_id(id)).expect("the profile").status
}

/// The starter cards and the first track's reward, each once.
async fn assert_granted_once(app: &App, id: &str) {
    assert_eq!(status_of(app, id).await, ProfileStatus::Active, "{id}");
    let owned = q!(app, collection_get(id));
    assert_eq!(owned.len(), STARTER_CARDS.len(), "{id}");
    assert!(owned.iter().all(|entry| entry.quantity == LAUNCH_COPIES), "{id}");
    assert_eq!(fake_lock(app).await.grants_for(id).len(), STARTER_CARDS.len(), "{id}");
    assert_eq!(q!(app, economy_jlore_get(id)), reward_for_level(SET_TRACK_FIRST_LEVEL).jlore, "{id}");
}

async fn assert_untouched(app: &App, id: &str) {
    assert_eq!(status_of(app, id).await, ProfileStatus::Pending, "{id}");
    assert!(q!(app, collection_get(id)).is_empty(), "{id}");
    assert_eq!(q!(app, economy_jlore_get(id)), 0, "{id}");
}

#[tokio::test]
async fn r10423000_a_good_token_activates_the_account_and_grants_once_however_often_it_is_sent() {
    let logs = record_logs();
    let (app, cloudflare) = open_app().await;
    let token = ready(&app, "p-1").await;
    let (_, _, before) = call(&app, "GET", "/api/collection", Some(&token), Value::Null).await;
    assert!(code_is(&before, "account_pending"), "{before}");

    assert_eq!(activate(&app, &token, "good-1").await, passed());
    assert_granted_once(&app, "p-1").await;
    assert_eq!(
        *cloudflare.asked.lock().expect("the requests"),
        [json!({ "secret": SECRET, "response": "good-1" })],
        "asked once, and never told the visitor's address"
    );
    assert_eq!(call(&app, "GET", "/api/collection", Some(&token), Value::Null).await.0, 200);

    assert_eq!(activate(&app, &token, "good-1").await, passed());
    assert_granted_once(&app, "p-1").await;

    let said = logs.named("account.activated");
    assert_eq!(said.len(), 1);
    assert!(said[0].data.to_string().contains("p-1"), "{:?}", said[0]);
    for entry in logs.entries() {
        let line = format!("{entry:?}");
        assert!(!line.contains("good-1") && !line.contains(SECRET) && !line.contains(IP), "{line}");
    }
}

/// R10423000, R170: two tabs of one account finish at once.
#[tokio::test]
async fn r10423000_two_activations_sent_at_once_grant_once() {
    let (app, cloudflare) = open_app().await;
    let token = ready(&app, "p-1").await;
    let both = async {
        for _ in 0..2 {
            cloudflare.reached.notified().await;
        }
        cloudflare.go.notify_waiters();
    };
    let (first, second, ()) =
        tokio::join!(activate(&app, &token, "held-1"), activate(&app, &token, "held-2"), both);
    assert_eq!((first, second), (passed(), passed()));
    assert_eq!(cloudflare.asked(), 2);
    assert_granted_once(&app, "p-1").await;
    assert_eq!(fake_lock(&app).await.tables.activations.len(), 1, "one activation is logged");
}

/// R10423000, R757001: each condition alone keeps the account pending, costs no token, and costs nothing else.
#[tokio::test]
async fn r10423000_r757001_stays_pending_while_the_email_the_age_check_or_the_terms_is_missing() {
    let (app, cloudflare) = open_app().await;
    let unconfirmed = person(&app, "p-mail", "pending", false, true).await;
    refused(&app, &unconfirmed, "good-1", 403, "email_unverified").await;
    assert_untouched(&app, "p-mail").await;

    let owing = person(&app, "p-owing", "pending", true, false).await;
    refused(&app, &owing, "good-1", 403, "consent_owed").await;
    // The terms of another day, with the age check answered: the terms alone are owed.
    let old_terms = ready(&app, "p-terms").await;
    fake_lock(&app)
        .await
        .tables
        .terms_acceptances
        .iter_mut()
        .filter(|row| row.profile_id == "p-terms")
        .for_each(|row| row.version = "2000-01-01/2000-01-01".to_string());
    refused(&app, &old_terms, "good-1", 403, "consent_owed").await;
    assert_untouched(&app, "p-terms").await;

    let ready = ready(&app, "p-check").await;
    let long = "x".repeat(TURNSTILE_TOKEN_MAX_BYTES + 1);
    for body in [json!({}), json!({ "turnstileToken": 1 }), json!({ "turnstileToken": long })] {
        let (status, _, body) = call(&app, "POST", ACTIVATE, Some(&ready), body).await;
        assert_eq!(status, 400, "{body}");
    }
    assert_untouched(&app, "p-check").await;
    assert_eq!(cloudflare.asked(), 0);

    // Each finishes with the one thing it missed.
    add_user(&app, "user-p-mail", "p-mail@example.test", true);
    let (year, _) = jackioh_server::api::consent::utc_year_month(now_ms());
    let consent = json!({
        "termsVersion": TERMS_VERSION, "birthYear": year - MIN_ACCOUNT_AGE_YEARS - 1, "birthMonth": 1,
    });
    assert_eq!(call(&app, "POST", "/api/account/consent", Some(&owing), consent).await.0, 200);
    for (id, token) in [("p-mail", &unconfirmed), ("p-owing", &owing), ("p-check", &ready)] {
        assert_eq!(activate(&app, token, &format!("good-{id}")).await, passed(), "{id}");
        assert_granted_once(&app, id).await;
    }
}

/// R10423000, R9596000: a Roblox sign-in with no address on it waits until one is added and confirmed.
#[tokio::test]
async fn r10423000_r9596000_an_account_with_no_address_adds_and_confirms_one_first() {
    let (app, cloudflare) = open_app().await;
    let token = add_user(&app, "user-roblox", "", false);
    fake_lock(&app)
        .await
        .seed_profile(json!({ "id": "p-roblox", "userId": "user-roblox", "status": "pending", "email": "" }));
    refused(&app, &token, "good-1", 403, "email_unverified").await;
    add_user(&app, "user-roblox", "roblox@example.test", false);
    refused(&app, &token, "good-1", 403, "email_unverified").await;
    assert_eq!(cloudflare.asked(), 0);
    add_user(&app, "user-roblox", "roblox@example.test", true);
    assert_eq!(activate(&app, &token, "good-1").await, passed());
    assert_granted_once(&app, "p-roblox").await;
}

/// R10423000, R10423004: an account that waited on a code is a pending one with everything answered.
#[tokio::test]
async fn r10423000_r10423004_an_account_that_waited_on_a_code_activates_with_no_code() {
    let (app, _) = open_app().await;
    let token = ready(&app, "p-waited").await;
    let (_, _, me) = call(&app, "GET", "/api/auth/me", Some(&token), Value::Null).await;
    assert_eq!(me["profile"]["status"], json!("pending"), "{me}");
    assert_eq!(me["needsInviteCode"], json!(true), "a page left open still reads its key: {me}");
    assert_eq!(activate(&app, &token, "good-1").await, passed());
    assert_granted_once(&app, "p-waited").await;
}

#[tokio::test]
async fn r10423000_r170_banned_stays_banned_and_an_active_account_is_never_checked() {
    let (app, cloudflare) = open_app().await;
    let banned = ready(&app, "p-banned").await;
    ban_profile(&app.db, "p-banned").await.expect("the ban lands");
    refused(&app, &banned, "good-1", 403, "account_banned").await;
    assert_eq!(status_of(&app, "p-banned").await, ProfileStatus::Banned);

    let active = person(&app, "p-active", "active", true, true).await;
    assert_eq!(activate(&app, &active, "good-1").await, passed());
    assert!(q!(app, collection_get("p-active")).is_empty(), "an active account is granted nothing");
    assert_eq!(cloudflare.asked(), 0);

    // #887: an unban puts back the status the account had.
    unban_profile(&app.db, "p-banned").await.expect("the unban lands");
    let status = status_of(&app, "p-banned").await;
    assert_ne!(status, ProfileStatus::Banned);

    // Banned, or deleted, while Cloudflare answers.
    for (id, held, code, expected) in
        [("p-late", "held-1", "account_banned", 403), ("p-gone", "held-2", "conflict", 409)]
    {
        let token = ready(&app, id).await;
        let meanwhile = async {
            cloudflare.reached.notified().await;
            if id == "p-late" {
                ban_profile(&app.db, id).await.expect("the ban lands");
            } else {
                fake_lock(&app).await.tables.profiles.retain(|row| row.id != id);
            }
            cloudflare.go.notify_waiters();
        };
        let ((), ()) = tokio::join!(refused(&app, &token, held, expected, code), meanwhile);
        assert!(fake_lock(&app).await.grants_for(id).is_empty(), "{id}");
    }
    assert_eq!(status_of(&app, "p-late").await, ProfileStatus::Banned);
}

#[tokio::test]
async fn r10423001_a_refused_a_reused_and_another_sites_token_leave_the_account_pending() {
    let logs = record_logs();
    let (app, _) = open_app().await;
    let first = ready(&app, "p-1").await;
    assert_eq!(activate(&app, &first, "good-1").await, passed());

    let token = ready(&app, "p-2").await;
    for bad in ["bad", "good-1", "elsewhere-1"] {
        refused(&app, &token, bad, 403, "check_failed").await;
    }
    assert_untouched(&app, "p-2").await;
    assert_eq!(logs.named("turnstile.other_host").len(), 1);
    assert_eq!(activate(&app, &token, "good-2").await, passed(), "a later pass finishes it");
    assert_granted_once(&app, "p-2").await;
}

/// R10423001: Cloudflare finds a reused token only a while later, so the server itself passes each one once.
#[tokio::test]
async fn r10423001_a_token_cloudflare_would_pass_twice_makes_one_account_active() {
    let (app, cloudflare) = open_app().await;
    let (first, second) = (ready(&app, "p-1").await, ready(&app, "p-2").await);
    let sent = tokio::join!(activate(&app, &first, "twice-1"), activate(&app, &second, "twice-1"));
    let mut statuses = [sent.0.0, sent.1.0];
    statuses.sort_unstable();
    assert_eq!(statuses, [200, 403], "{sent:?}");
    assert_eq!(cloudflare.asked(), 1);
    assert_eq!(fake_lock(&app).await.tables.activations.len(), 1);
}

/// The end-to-end server with keys (`e2e/README.md`, Guest play): Cloudflare's test keys pass any token, so an
/// activation never asks them, and they give everybody one token, which each device account may use.
#[tokio::test]
async fn r10423001_the_end_to_end_server_with_keys_asks_cloudflare_about_a_device_account_alone() {
    use jackioh_server::device_accounts::{DeviceAccounts, turnstile::Checker};
    let (cloudflare, url) = cloudflare().await;
    let app = app_at(url.clone(), &[("GUEST_PLAY", "on")]).await;
    let app = Arc::try_unwrap(app).unwrap_or_else(|_| panic!("one handle"));
    let app = Arc::new(App { device_accounts: DeviceAccounts::new(Checker::fixture(Some(&url))), ..app });
    let token = ready(&app, "p-1").await;
    let (_, _, shown) = call(&app, "GET", ACTIVATION, Some(&token), Value::Null).await;
    assert_eq!(shown["siteKey"], json!(E2E_TURNSTILE_SITE_KEY));
    refused(&app, &token, "good-1", 403, "check_failed").await;
    assert_eq!(activate(&app, &token, E2E_TURNSTILE_TOKEN).await, passed());
    assert_eq!(cloudflare.asked(), 0);

    let (_, _, shown) = call(&app, "GET", "/api/device-accounts", None, Value::Null).await;
    assert_eq!(shown["siteKey"], json!(SITE_KEY));
    for turnstile in ["twice-1", "twice-1"] {
        let body = json!({
            "birthYear": 1990, "birthMonth": 1, "termsVersion": TERMS_VERSION, "turnstileToken": turnstile,
        });
        let (status, _, body) = call(&app, "POST", "/api/device-accounts", None, body).await;
        assert!(status == 200 || status == 201, "{status} {body}");
    }
    assert_eq!(cloudflare.asked(), 2);
}

#[tokio::test]
async fn r10423001_cloudflare_not_answering_leaves_the_account_pending_and_a_later_pass_finishes_it() {
    let logs = record_logs();
    let (app, cloudflare) = open_app().await;
    let token = ready(&app, "p-1").await;
    cloudflare.down.store(true, Ordering::SeqCst);
    refused(&app, &token, "good-1", 503, "unavailable").await;
    cloudflare.down.store(false, Ordering::SeqCst);
    // A paused clock moves on once every task waits, so the limit on the wait passes at once.
    tokio::time::pause();
    refused(&app, &token, "hang", 503, "unavailable").await;
    tokio::time::resume();
    assert_untouched(&app, "p-1").await;
    assert_eq!(logs.named("turnstile.unanswered").len(), 2);
    assert_eq!(activate(&app, &token, "good-2").await, passed());

    // Our secret refused is ours to fix, never the visitor's failure.
    let (_, url) = crate::support::turnstile::cloudflare().await;
    let wrong = app_at(url, &[("TURNSTILE_SECRET_KEY", "0x-an-old-secret")]).await;
    let token = ready(&wrong, "p-1").await;
    refused(&wrong, &token, "good-1", 503, "unavailable").await;
    assert_untouched(&wrong, "p-1").await;
}

/// R10423001: with either key missing nobody becomes active, the server starts, and it says why. `GUEST_PLAY` has
/// no say.
#[tokio::test]
async fn r10423001_with_no_keys_nobody_becomes_active_and_the_boot_says_which_is_missing() {
    let (cloudflare, url) = cloudflare().await;
    for (site, secret, missing) in [
        (SITE_KEY, "", "TURNSTILE_SECRET_KEY"),
        ("", SECRET, "TURNSTILE_SITE_KEY"),
        ("", "", "TURNSTILE_SITE_KEY, TURNSTILE_SECRET_KEY"),
    ] {
        let keys = [("TURNSTILE_SITE_KEY", site), ("TURNSTILE_SECRET_KEY", secret), ("GUEST_PLAY", "on")];
        let app = app_at(url.clone(), &keys).await;
        let token = ready(&app, "p-1").await;
        let (status, _, shown) = call(&app, "GET", ACTIVATION, Some(&token), Value::Null).await;
        assert_eq!((status, shown), (200, json!({ "siteKey": null, "paused": false })));
        refused(&app, &token, "good-1", 503, "unavailable").await;
        assert_untouched(&app, "p-1").await;

        let logs = record_logs();
        let env = [("TURNSTILE_SITE_KEY", site), ("TURNSTILE_SECRET_KEY", secret)];
        app::build(test_env(&env)).await.expect("the server starts");
        assert!(logs.named("sign_up.closed").is_empty(), "end-to-end mode has its own check: {missing}");
        jackioh_server::device_accounts::turnstile::log_if_closed(&app);
        let said = logs.named("sign_up.closed");
        assert_eq!(said.len(), 1, "{missing}");
        assert_eq!((said[0].level, &said[0].data["missing"]), ("alert", &json!(missing)));
    }
    assert_eq!(cloudflare.asked(), 0);

    let app = app_at(url, &[("GUEST_PLAY", "off")]).await;
    let token = ready(&app, "p-1").await;
    let (_, _, shown) = call(&app, "GET", ACTIVATION, Some(&token), Value::Null).await;
    assert_eq!(shown, json!({ "siteKey": SITE_KEY, "paused": false }));
    assert_eq!(activate(&app, &token, "good-1").await, passed());
}

/// R192: `IP` is refused another account, and told to wait `window_ms`, in the body and the header.
async fn limited(app: &Arc<App>, token: &str, window_ms: i64) {
    let body = json!({ "turnstileToken": E2E_TURNSTILE_TOKEN });
    let (status, headers, body) =
        send(app, json_request("POST", ACTIVATE, &body, Some(token), Some(IP))).await;
    assert!(status == 429 && code_is(&body, "rate_limited"), "{status} {body}");
    assert_eq!(body["error"]["details"]["retryAfterMs"], json!(window_ms), "R192: {body}");
    let seconds = (window_ms / MS_PER_SECOND).to_string();
    assert_eq!(headers.get("retry-after").map(|value| value.as_bytes()), Some(seconds.as_bytes()));
}

/// R10423002 (once R9578000 and R4131000): the limit counts activations alone, and one address's never touches
/// another's.
#[tokio::test(start_paused = true)]
async fn r10423002_r106_r192_r4131000_r9578000_the_address_limit_admits_a_class_and_refuses_the_next() {
    let app = with_fixture_check(app_at(String::new(), &[]).await);
    let good = E2E_TURNSTILE_TOKEN;

    let limit = usize::try_from(ACTIVATIONS_PER_ADDRESS_PER_HOUR).expect("a count");
    assert!(limit >= 40, "a class behind one address signs up in one hour");
    for n in 0..limit {
        let token = ready(&app, &format!("p-{n}")).await;
        refused(&app, &token, "bad", 403, "check_failed").await;
        assert_eq!(activate(&app, &token, good).await, passed(), "{n}");
    }
    let late = ready(&app, "p-late").await;
    limited(&app, &late, MS_PER_HOUR).await;
    assert_untouched(&app, "p-late").await;

    let elsewhere = ready(&app, "p-elsewhere").await;
    assert_eq!(activate_from(&app, &elsewhere, good, OTHER_IP).await, passed());
    advance(MS_PER_HOUR + 1).await;
    assert_eq!(activate(&app, &late, good).await, passed(), "the hour rolled");
}

#[tokio::test(start_paused = true)]
async fn r10423002_r192_the_address_limit_of_a_day_admits_its_last_and_opens_the_next_day() {
    let app = with_fixture_check(app_at(String::new(), &[]).await);
    let good = E2E_TURNSTILE_TOKEN;
    let token = ready(&app, "p-first").await;
    assert_eq!(activate(&app, &token, good).await, passed());
    let first = fake_lock(&app).await.tables.activations[0].clone();
    let mut tx = app.db.begin(None).await.expect("a transaction opens");
    for _ in 2..ACTIVATIONS_PER_ADDRESS_PER_DAY {
        let row = AccountActivation { profile_id: None, ..first.clone() };
        tx.activations_append(&row).await.expect("the activation is logged");
    }
    tx.commit().await.expect("the transaction commits");

    advance(MS_PER_HOUR + 1).await;
    let last = ready(&app, "p-last").await;
    assert_eq!(activate(&app, &last, good).await, passed(), "the day's last");
    let late = ready(&app, "p-late").await;
    limited(&app, &late, MS_PER_DAY).await;
    advance(MS_PER_HOUR + 1).await;
    limited(&app, &late, MS_PER_DAY).await;
    assert_untouched(&app, "p-late").await;
    let elsewhere = ready(&app, "p-elsewhere").await;
    assert_eq!(activate_from(&app, &elsewhere, good, OTHER_IP).await, passed());

    advance(MS_PER_DAY - 2 * MS_PER_HOUR).await;
    assert_eq!(activate(&app, &late, good).await, passed(), "the next day");
    assert_granted_once(&app, "p-late").await;
}

#[tokio::test]
async fn r10423003_the_pause_holds_new_accounts_and_nobody_else_and_costs_no_token() {
    let (app, cloudflare) = open_app().await;
    let token = ready(&app, "p-1").await;
    let active = person(&app, "p-active", "active", true, true).await;
    set_new_accounts(&app.db, false).await.expect("the switch flips");
    let (_, _, shown) = call(&app, "GET", ACTIVATION, Some(&token), Value::Null).await;
    assert_eq!(shown, json!({ "siteKey": SITE_KEY, "paused": true }));
    refused(&app, &token, "good-1", 503, "sign_ups_paused").await;
    assert_untouched(&app, "p-1").await;
    assert_eq!(cloudflare.asked(), 0);
    assert_eq!(activate(&app, &active, "good-1").await, passed());
    assert_eq!(call(&app, "GET", "/api/collection", Some(&active), Value::Null).await.0, 200);

    // Switched while Cloudflare answers.
    set_new_accounts(&app.db, true).await.expect("the switch flips");
    let meanwhile = async {
        cloudflare.reached.notified().await;
        set_new_accounts(&app.db, false).await.expect("the switch flips");
        cloudflare.go.notify_waiters();
    };
    let ((), ()) = tokio::join!(refused(&app, &token, "held-1", 503, "sign_ups_paused"), meanwhile);
    assert_untouched(&app, "p-1").await;

    set_new_accounts(&app.db, true).await.expect("the switch flips");
    assert_eq!(activate(&app, &token, "good-2").await, passed());
    assert_granted_once(&app, "p-1").await;
}

#[tokio::test]
async fn r10423004_r107_r145_r161_the_old_redeem_route_says_reload() {
    let (app, _) = open_app().await;
    let pending = ready(&app, "p-1").await;
    let active = person(&app, "p-2", "active", true, true).await;
    for token in [None, Some(pending.as_str()), Some(active.as_str())] {
        for body in [json!({}), json!({ "code": "ABCD-EFGH-JKMN-PQRT" }), json!({ "code": 7 })] {
            let (status, _, body) = call(&app, "POST", "/api/codes/redeem", token, body).await;
            assert!(status == 409 && code_is(&body, "update_required"), "{status} {body}");
            let said = body["error"]["message"].as_str().expect("a message");
            assert!(said.contains("Reload the page"), "{said}");
        }
    }
    assert_untouched(&app, "p-1").await;
    assert_eq!(call(&app, "GET", "/api/codes/status", Some(&pending), Value::Null).await.0, 404);
}

#[tokio::test]
async fn r10423000_the_activation_routes_need_a_session() {
    let (app, cloudflare) = open_app().await;
    assert_eq!(call(&app, "GET", ACTIVATION, None, Value::Null).await.0, 401);
    let body = json!({ "turnstileToken": "good-1" });
    assert_eq!(call(&app, "POST", ACTIVATE, None, body).await.0, 401);
    assert_eq!(cloudflare.asked(), 0);
}
