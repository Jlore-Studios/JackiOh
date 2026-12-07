//! #5724: `SUPABASE_JWT_SECRET`, the HS256 key that holds if every elliptic curve and RSA is broken.

use jackioh_server::env::load_env;

use crate::support::deps::env_with;

#[test]
fn unset_leaves_only_the_key_set() {
    let env = load_env(&env_with(&[])).expect("a valid environment");
    assert_eq!(env.supabase_jwt_secret, None);
}

#[test]
fn takes_a_secret_of_thirty_two_characters_and_keeps_it_out_of_the_debug_print() {
    let secret = "a-jwt-secret-of-exactly-32-chars";
    assert_eq!(secret.len(), 32);
    let env = load_env(&env_with(&[("SUPABASE_JWT_SECRET", secret)])).expect("a valid environment");
    assert_eq!(env.supabase_jwt_secret.as_deref(), Some(secret));
    assert!(!format!("{env:?}").contains(secret));
}

#[test]
fn refuses_to_boot_on_a_secret_shorter_than_thirty_two_characters() {
    let problems = load_env(&env_with(&[(
        "SUPABASE_JWT_SECRET",
        "a-jwt-secret-of-only-31-chars!!",
    )]))
    .expect_err("a short HMAC key fails at boot");
    let message = format!("{problems:?}");
    assert!(message.contains("SUPABASE_JWT_SECRET"), "{message}");
    assert!(message.contains("length 31"), "{message}");
}
