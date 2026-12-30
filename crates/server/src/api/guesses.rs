//! R4008000: the codes a caller can only learn by being told them (a room's, a co-op room's, a lobby's)
//! are held by a limit that counts **guesses**, not requests (#4008, part of #3897).
//!
//! A request carries one guess, the path's code; nothing else in a request or frame is read as a code, so
//! a batch (an array, a second field) carries no extra guesses. What is counted is the *distinct code* a
//! caller tried, **right or wrong**: one claim per (account, code) and per (address, code) in the window,
//! so a client that re-reads a lobby which has closed (the web's lobby screen, every `LOBBY_POLL_MS`)
//! spends one guess, not one a poll. Counting only the misses would let the first refusal tell the
//! caller which codes are held. The claim is made in one step, with no `await` between the check and the
//! count, and **before** the answer is given, so requests sent at once cannot all pass a check that none
//! has counted yet: past the allowance a lookup is 429 `rate_limited` whatever its outcome, a right
//! code's too. A malformed code could never be a room's, is refused unread and counts nothing. The
//! people of the code (the host or guest of the room, a member of the lobby) are not guessing, so their
//! own reads claim nothing, and neither do the join doors when the looked-up row names the caller as its
//! host or a member (R7618000). Kept in memory, per `App`, like the other per-address limits of §9.8.

use std::future::Future;

use crate::api::http::{
    ApiError, RateLimiter, Req, account_key, address_key, create_rate_limiter, rate_limited,
};
use crate::app::now_ms;
use crate::config::{CODE_TRIES_PER_ACCOUNT_PER_HOUR, CODE_TRIES_PER_ADDRESS_PER_HOUR, CODE_TRY_WINDOW_MS};
use crate::duos::rooms::code_of;

const REFUSED_MESSAGE: &str = "too many codes tried; try again later";

/// The allowances of the code doors, one per `App`.
pub struct CodeGuesses {
    per_account: RateLimiter,
    per_address: RateLimiter,
    /// A limit of one: whether a (who, code) pair was already claimed in the window.
    claimed: RateLimiter,
}

impl Default for CodeGuesses {
    fn default() -> Self {
        CodeGuesses {
            per_account: create_rate_limiter(CODE_TRIES_PER_ACCOUNT_PER_HOUR, CODE_TRY_WINDOW_MS),
            per_address: create_rate_limiter(CODE_TRIES_PER_ADDRESS_PER_HOUR, CODE_TRY_WINDOW_MS),
            claimed: create_rate_limiter(1, CODE_TRY_WINDOW_MS),
        }
    }
}

impl CodeGuesses {
    /// Claims the path's code for the caller and their address, or is 429 `rate_limited` once the account's
    /// or the address's allowance of distinct codes is spent. `own` is a caller reading a code that is
    /// theirs, who is not guessing. Called after the lookup and before its answer is given.
    pub fn claim(&self, req: &Req, account: &str, own: bool) -> Result<(), ApiError> {
        // Malformed: refused unread, counts nothing.
        let Some(code) = code_of(req).filter(|_| !own) else {
            return Ok(());
        };
        let now = now_ms();
        for (allowance, key) in [
            (&self.per_account, account_key(account)),
            (&self.per_address, address_key(&req.address)),
        ] {
            let pair = format!("{key}|{code}");
            // Tried already in the window: it was claimed then, and costs nothing again.
            if self.claimed.retry_after_ms(&pair, now) > 0 {
                continue;
            }
            if !allowance.allow(&key, now) {
                return Err(rate_limited(REFUSED_MESSAGE, allowance.retry_after_ms(&key, now)));
            }
            self.claimed.allow(&pair, now);
        }
        Ok(())
    }

    /// A lookup of the path's code: its answer is given only once the code is claimed, unless `own`
    /// names the caller in the looked-up row (R7618000).
    ///
    /// When the caller's allowance is already spent on codes no pair holds yet, the lookup is
    /// refused before the door runs, with the same 429 `claim` would give, so a spent caller
    /// costs no lookup. The peek counts nothing: the check and the count stay one step after the
    /// lookup, which still refuses whatever slipped past the peek in between.
    ///
    /// `own` tests the door's answer: when it is `Ok` and `own` holds, the caller is one of the
    /// code's people, so no guess is claimed. An `Err` answer has no row to test, so it claims
    /// exactly as a stranger's does.
    pub async fn lookup<T>(
        &self,
        req: &Req,
        account: &str,
        door: impl Future<Output = Result<T, ApiError>>,
        own: impl FnOnce(&T) -> bool,
    ) -> Result<T, ApiError> {
        if let Some(code) = code_of(req) {
            let now = now_ms();
            let account_bucket = account_key(account);
            let address_bucket = address_key(&req.address);
            let account_pair = format!("{account_bucket}|{code}");
            let address_pair = format!("{address_bucket}|{code}");
            if self.claimed.retry_after_ms(&account_pair, now) == 0
                && self.claimed.retry_after_ms(&address_pair, now) == 0
            {
                for (allowance, bucket) in [
                    (&self.per_account, &account_bucket),
                    (&self.per_address, &address_bucket),
                ] {
                    let wait = allowance.retry_after_ms(bucket, now);
                    if wait > 0 {
                        return Err(rate_limited(REFUSED_MESSAGE, wait));
                    }
                }
            }
        }
        let outcome = door.await;
        // R7618000: the caller's own code is not a guess. Anything else — a stranger's row, or an
        // answer with no row to test — claims exactly as before.
        let own = matches!(&outcome, Ok(row) if own(row));
        self.claim(req, account, own)?;
        outcome
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    use indexmap::IndexMap;
    use serde_json::Value;

    use super::*;
    use crate::api::http::ApiErrorCode;
    use crate::config::{
        CODE_ALPHABET, CODE_TRIES_PER_ACCOUNT_PER_HOUR, CODE_TRIES_PER_ADDRESS_PER_HOUR, ROOM_CODE_LENGTH,
    };

    const ADDRESS: &str = "test-address-1";

    /// A well-formed room code holding `n`, distinct for every `n` below either allowance.
    fn code(n: usize) -> String {
        let alphabet: Vec<char> = CODE_ALPHABET.chars().collect();
        let base = alphabet.len();
        let mut rest = n;
        let mut digits = Vec::new();
        for _ in 0..ROOM_CODE_LENGTH {
            digits.push(alphabet[rest % base]);
            rest /= base;
        }
        digits.into_iter().rev().collect()
    }

    fn request(code: &str, address: &str) -> Req {
        Req {
            caller: None,
            params: [("code".to_string(), code.to_string())].into_iter().collect(),
            query: IndexMap::new(),
            body: Value::Null,
            raw: String::new(),
            address: address.to_string(),
            network: Default::default(),
            headers: axum::http::HeaderMap::new(),
        }
    }

    /// A door future that records being polled, then answers `Ok`.
    fn door(ran: &Arc<AtomicBool>) -> impl Future<Output = Result<&'static str, ApiError>> + use<> {
        let ran = Arc::clone(ran);
        async move {
            ran.store(true, Ordering::SeqCst);
            Ok("through")
        }
    }

    /// A refusal's delay is its scope's delay at the clock `lookup` read, which falls between the delay read
    /// just before the call (`early`) and the one read just after it (`late`): the delay only shrinks as the
    /// clock runs, so a millisecond ticking between two reads moves it by that much and no more.
    fn assert_delay_between(refused: Option<i64>, early: i64, late: i64) {
        assert!(late > 0, "the scope is still spent after the lookup");
        let wait = refused.expect("a refusal carries its delay");
        assert!(
            (late..=early).contains(&wait),
            "the refusal's delay {wait} lies between the delay just after the lookup ({late}) and the one \
             just before it ({early})"
        );
    }

    #[tokio::test]
    async fn lookup_refuses_before_running_the_door_once_the_accounts_allowance_is_spent() {
        let guesses = CodeGuesses::default();
        for n in 0..CODE_TRIES_PER_ACCOUNT_PER_HOUR {
            guesses
                .claim(&request(&code(n), ADDRESS), "account", false)
                .expect("within the allowance");
        }
        let ran = Arc::new(AtomicBool::new(false));
        let before = now_ms();
        let refused = guesses
            .lookup(&request(&code(1000), ADDRESS), "account", door(&ran), |_| false)
            .await
            .expect_err("past the allowance the door never runs");
        assert_eq!(refused.code, ApiErrorCode::RateLimited);
        assert!(!ran.load(Ordering::SeqCst), "the door never ran");
        // The account scope names itself first, as `claim` would.
        let wait = |at| guesses.per_account.retry_after_ms(&account_key("account"), at);
        assert_delay_between(refused.retry_after_ms, wait(before), wait(now_ms()));
    }

    #[tokio::test]
    async fn lookup_refuses_with_the_address_scope_and_its_retry_delay() {
        let guesses = CodeGuesses::default();
        let mut spent = 0;
        let mut who = 0;
        while spent < CODE_TRIES_PER_ADDRESS_PER_HOUR {
            let account = format!("account-{who}");
            who += 1;
            for _ in 0..CODE_TRIES_PER_ACCOUNT_PER_HOUR.min(CODE_TRIES_PER_ADDRESS_PER_HOUR - spent) {
                guesses
                    .claim(&request(&code(spent), ADDRESS), &account, false)
                    .expect("within both allowances");
                spent += 1;
            }
        }
        let ran = Arc::new(AtomicBool::new(false));
        let before = now_ms();
        let refused = guesses
            .lookup(&request(&code(1000), ADDRESS), "fresh", door(&ran), |_| false)
            .await
            .expect_err("past the address allowance the door never runs");
        assert_eq!(refused.code, ApiErrorCode::RateLimited);
        assert!(!ran.load(Ordering::SeqCst), "the door never ran");
        // A fresh account holds its own allowance: the refusal names the address scope.
        assert_eq!(
            guesses
                .per_account
                .retry_after_ms(&account_key("fresh"), now_ms()),
            0
        );
        let wait = |at| guesses.per_address.retry_after_ms(&address_key(ADDRESS), at);
        assert_delay_between(refused.retry_after_ms, wait(before), wait(now_ms()));
    }

    #[tokio::test]
    async fn lookup_runs_the_door_for_an_already_counted_code_and_for_a_malformed_one() {
        let guesses = CodeGuesses::default();
        let counted = code(0);
        guesses
            .claim(&request(&counted, ADDRESS), "account", false)
            .expect("one guess");
        for n in 1..CODE_TRIES_PER_ACCOUNT_PER_HOUR {
            guesses
                .claim(&request(&code(n), ADDRESS), "account", false)
                .expect("within the allowance");
        }
        // The lobby's poll re-reads a counted code: the door runs and its answer passes through.
        let ran = Arc::new(AtomicBool::new(false));
        let outcome = guesses
            .lookup(&request(&counted, ADDRESS), "account", door(&ran), |_| false)
            .await
            .expect("a counted code passes through");
        assert_eq!(outcome, "through");
        assert!(ran.load(Ordering::SeqCst), "the door ran");
        // A malformed code is refused unread and counts nothing, as before.
        let ran = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&ran);
        let outcome = guesses
            .lookup(
                &request("ZZZ", ADDRESS),
                "account",
                async move {
                    flag.store(true, Ordering::SeqCst);
                    Err::<&str, ApiError>(ApiError::new(ApiErrorCode::NotFound, "that room is not open"))
                },
                |_| false,
            )
            .await
            .expect_err("the door's answer passes through");
        assert_eq!(outcome.code, ApiErrorCode::NotFound);
        assert!(ran.load(Ordering::SeqCst), "the door ran");
    }

    #[tokio::test]
    async fn lookup_still_claims_after_the_door_while_the_allowance_holds() {
        let guesses = CodeGuesses::default();
        let runs = Arc::new(AtomicUsize::new(0));
        // A wrong code inside the allowance runs the door, and re-reading it (the lobby's poll)
        // runs it again: the poll costs nothing extra.
        for _ in 0..2 {
            let runs = Arc::clone(&runs);
            let outcome = guesses
                .lookup(
                    &request(&code(0), ADDRESS),
                    "account",
                    async move {
                        runs.fetch_add(1, Ordering::SeqCst);
                        Ok::<&str, ApiError>("wrong")
                    },
                    |_| false,
                )
                .await
                .expect("inside the allowance");
            assert_eq!(outcome, "wrong");
        }
        assert_eq!(runs.load(Ordering::SeqCst), 2);
        // The code above counted exactly once: nine more distinct codes spend the allowance.
        for n in 1..CODE_TRIES_PER_ACCOUNT_PER_HOUR {
            let runs = Arc::clone(&runs);
            guesses
                .lookup(
                    &request(&code(n), ADDRESS),
                    "account",
                    async move {
                        runs.fetch_add(1, Ordering::SeqCst);
                        Ok::<&str, ApiError>("wrong")
                    },
                    |_| false,
                )
                .await
                .expect("inside the allowance");
        }
        let ran = Arc::new(AtomicBool::new(false));
        let refused = guesses
            .lookup(&request(&code(1000), ADDRESS), "account", door(&ran), |_| false)
            .await
            .expect_err("the allowance is spent");
        assert_eq!(refused.code, ApiErrorCode::RateLimited);
        assert!(!ran.load(Ordering::SeqCst), "the door never ran");
    }

    #[tokio::test]
    async fn r7618000_lookup_skips_the_claim_when_own_names_the_caller_in_the_row() {
        let guesses = CodeGuesses::default();
        // R7618000: the caller's own row runs the door and answers, but claims nothing.
        let ran = Arc::new(AtomicBool::new(false));
        let outcome = guesses
            .lookup(&request(&code(0), ADDRESS), "account", door(&ran), |_| true)
            .await
            .expect("an own row passes through");
        assert_eq!(outcome, "through");
        assert!(ran.load(Ordering::SeqCst), "the door ran");
        // The allowance is whole: every distinct code still passes, then one more is refused.
        for n in 0..CODE_TRIES_PER_ACCOUNT_PER_HOUR {
            let ran = Arc::new(AtomicBool::new(false));
            guesses
                .lookup(&request(&code(n), ADDRESS), "account", door(&ran), |_| false)
                .await
                .expect("inside the allowance");
        }
        let ran = Arc::new(AtomicBool::new(false));
        let refused = guesses
            .lookup(&request(&code(1000), ADDRESS), "account", door(&ran), |_| false)
            .await
            .expect_err("the allowance is spent");
        assert_eq!(refused.code, ApiErrorCode::RateLimited);
        assert!(!ran.load(Ordering::SeqCst), "the door never ran");
    }

    #[tokio::test]
    async fn r7618000_lookup_claims_a_strangers_row_and_an_answer_with_no_row() {
        let guesses = CodeGuesses::default();
        // A row that does not name the caller claims once, as before.
        let ran = Arc::new(AtomicBool::new(false));
        guesses
            .lookup(&request(&code(0), ADDRESS), "account", door(&ran), |_| false)
            .await
            .expect("inside the allowance");
        // An `Err` answer has no row for `own` to test, so it claims even with `own` true.
        let ran = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&ran);
        guesses
            .lookup(
                &request(&code(1), ADDRESS),
                "account",
                async move {
                    flag.store(true, Ordering::SeqCst);
                    Err::<&str, ApiError>(ApiError::new(ApiErrorCode::NotFound, "gone"))
                },
                |_| true,
            )
            .await
            .expect_err("the door's answer passes through");
        assert!(ran.load(Ordering::SeqCst), "the door ran");
        // Two distinct codes are spent: the rest of the allowance still passes.
        for n in 2..CODE_TRIES_PER_ACCOUNT_PER_HOUR {
            let ran = Arc::new(AtomicBool::new(false));
            guesses
                .lookup(&request(&code(n), ADDRESS), "account", door(&ran), |_| false)
                .await
                .expect("inside the allowance");
        }
        let ran = Arc::new(AtomicBool::new(false));
        let refused = guesses
            .lookup(&request(&code(1000), ADDRESS), "account", door(&ran), |_| false)
            .await
            .expect_err("the allowance is spent");
        assert_eq!(refused.code, ApiErrorCode::RateLimited);
        assert!(!ran.load(Ordering::SeqCst), "the door never ran");
    }
}
