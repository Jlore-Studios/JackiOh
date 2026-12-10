//! Environment mapping for ALERT_RESEND_API_KEY and ALERT_EMAILS (#3595, `alerts.rs`).

use jackioh_server::alerts::Notifier;
use jackioh_server::env::{SERVER_ONLY_ENV_VARS, load_env};

use crate::support::deps::env_with;

#[test]
fn unset_tells_nobody() {
    let env = load_env(&env_with(&[])).expect("a valid environment");
    assert_eq!(env.alert_email_key, None);
    assert!(env.alert_emails.is_empty());
    assert!(Notifier::from_env(&env).is_none());
}

#[test]
fn takes_the_addresses_comma_separated_and_leaves_out_what_is_not_one() {
    let env = load_env(&env_with(&[(
        "ALERT_EMAILS",
        " one@example.com,two@example.org , not-an-address, a b@example.com, @example.com, ,three@mail.example.com",
    )]))
    .expect("a malformed address never refuses the boot");
    assert_eq!(env.alert_emails, ["one@example.com", "two@example.org", "three@mail.example.com"]);
}

#[test]
fn keeps_the_key_and_the_addresses_out_of_the_debug_print() {
    let env = load_env(&env_with(&[
        ("ALERT_RESEND_API_KEY", "re_secret_key"),
        ("ALERT_EMAILS", "someone.private@example.com"),
    ]))
    .expect("a valid environment");
    assert_eq!(env.alert_email_key.as_deref(), Some("re_secret_key"));
    let printed = format!("{env:?}");
    assert!(!printed.contains("re_secret_key"), "{printed}");
    assert!(!printed.contains("someone.private"), "{printed}");
}

#[test]
fn either_way_alone_turns_alerts_on_and_says_which_without_the_addresses() {
    let email = load_env(&env_with(&[
        ("ALERT_RESEND_API_KEY", "re_key"),
        ("ALERT_EMAILS", "one@example.com,two@example.com"),
    ]))
    .expect("a valid environment");
    let ready = Notifier::from_env(&email).expect("email alone is enough").ready();
    assert_eq!(ready["issues"], false);
    assert_eq!(ready["emails"], 2);
    assert_eq!(ready["site"], "play.jackioh.test");
    assert!(!ready.to_string().contains("example.com"), "{ready}");

    let issues =
        load_env(&env_with(&[("CREATE_ISSUES_TOKEN", "github_pat_x")])).expect("a valid environment");
    let ready = Notifier::from_env(&issues).expect("the token alone is enough").ready();
    assert_eq!(ready["issues"], true);
    assert_eq!(ready["emails"], 0);
}

#[test]
fn a_key_without_addresses_or_addresses_without_a_key_email_nobody() {
    for half in [[("ALERT_RESEND_API_KEY", "re_key")], [("ALERT_EMAILS", "one@example.com")]] {
        let env = load_env(&env_with(&half)).expect("half set never refuses the boot");
        assert!(Notifier::from_env(&env).is_none(), "{half:?}");
    }
}

#[test]
fn both_are_server_only() {
    assert!(SERVER_ONLY_ENV_VARS.contains(&"ALERT_RESEND_API_KEY"));
    assert!(SERVER_ONLY_ENV_VARS.contains(&"ALERT_EMAILS"));
}

#[derive(serde::Deserialize)]
struct AlertCase {
    name: String,
    entry: String,
    kept: bool,
}

/// #6337: the shared table both the server and the Worker read, so they agree on every entry.
fn alert_cases() -> Vec<AlertCase> {
    serde_json::from_str(include_str!("../../../engine/tests/fixtures/alert-emails-cases.json"))
        .expect("the shared table is JSON")
}

/// Both trims strip U+FEFF from the edges and leave U+0085, so a kept edge-FEFF row comes back
/// trimmed while every other row comes back as written.
fn expected_outcome(case: &AlertCase) -> Vec<String> {
    if case.kept { vec![case.entry.trim_matches('\u{FEFF}').to_string()] } else { Vec::new() }
}

#[test]
fn alert_emails_agree_with_the_shared_cases() {
    for case in alert_cases() {
        let env = load_env(&env_with(&[("ALERT_EMAILS", case.entry.as_str())]))
            .expect("a malformed address never refuses the boot");
        assert_eq!(env.alert_emails, expected_outcome(&case), "case {}", case.name);
    }
}

#[test]
fn alert_emails_split_the_shared_cases_on_commas() {
    let cases = alert_cases();
    let joined = cases.iter().map(|case| case.entry.as_str()).collect::<Vec<_>>().join(",");
    let env = load_env(&env_with(&[("ALERT_EMAILS", joined.as_str())]))
        .expect("a malformed address never refuses the boot");
    let expected: Vec<String> = cases.iter().flat_map(expected_outcome).collect();
    assert_eq!(env.alert_emails, expected);
}
