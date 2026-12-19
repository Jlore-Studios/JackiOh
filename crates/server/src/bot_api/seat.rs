//! A bot token's seat on the match socket (SPEC §9.14, #7859): its subprotocol and upgrade (R7859004), the
//! seat check `Registry::attach_as` asks, and the conduct its actor counts (R7859005).

use std::sync::Arc;

use axum::http::HeaderMap;
use axum::http::header::SEC_WEBSOCKET_PROTOCOL;
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use jackioh_shared::bot_api::BotScope;

use crate::actor::ws_server::{UpgradeFailure, WS_CLOSE};
use crate::api::http::{ApiErrorCode, assert_active, count_bot_upgrade};
use crate::app::App;
use crate::db::store::Profile;

/// R7859004: the offered subprotocol carrying a bot token in base64url; read, never echoed.
pub const WS_BOT_PROTOCOL_PREFIX: &str = "jackioh.bot.v1.";

/// The standing part 1 mints; it allows every mode until part 3.
pub const STANDING_PROBATION: &str = "probation";

/// R7859004: what a bot offers for `token`.
pub fn bot_protocol(token: &str) -> String {
    format!("{WS_BOT_PROTOCOL_PREFIX}{}", URL_SAFE_NO_PAD.encode(token))
}

/// R7859004: the offered bot token; empty when it does not decode, so it is still refused as a bot's.
pub fn offered_bot_token(headers: &HeaderMap) -> Option<String> {
    let encoded = headers
        .get_all(SEC_WEBSOCKET_PROTOCOL)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .find_map(|protocol| protocol.trim().strip_prefix(WS_BOT_PROTOCOL_PREFIX))?;
    Some(
        URL_SAFE_NO_PAD
            .decode(encoded)
            .ok()
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .unwrap_or_default(),
    )
}

/// Who drives a seat's socket: a person's session, or a bot token of the seat's account.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SeatDriver {
    Person,
    Bot {
        token_id: String,
        scopes: Vec<BotScope>,
        standing: String,
    },
}

impl SeatDriver {
    pub fn token_id(&self) -> Option<&str> {
        match self {
            SeatDriver::Person => None,
            SeatDriver::Bot { token_id, .. } => Some(token_id),
        }
    }
}

/// R7859004: why a seat (`automated` its frozen mark) refuses its driver, or `None`.
pub fn seat_refusal(driver: &SeatDriver, automated: bool, ranked: bool) -> Option<&'static str> {
    match driver {
        SeatDriver::Person if automated => Some("a bot token plays this seat"),
        SeatDriver::Person => None,
        SeatDriver::Bot { .. } if !automated => Some("a bot token may take only a seat its match gave a bot"),
        SeatDriver::Bot { scopes, standing, .. } => {
            if !ranked {
                Some("no play scope lets a bot token play this match's mode")
            } else if !scopes.contains(&BotScope::PlayRanked) {
                Some("this token lacks the play:ranked scope")
            } else if standing != STANDING_PROBATION {
                Some("this token's standing does not allow this match's mode")
            } else {
                None
            }
        }
    }
}

/// R7859004: the account and driver behind a bot upgrade's token (4401, 4429 or 4403 when refused). Never
/// refreshes the owner's presence.
pub(crate) async fn authenticate_bot_upgrade(
    app: &Arc<App>,
    presented: &str,
    address: &str,
    path: &str,
) -> Result<(Profile, SeatDriver), UpgradeFailure> {
    let started = tokio::time::Instant::now();
    let hashed = crate::api::crypto::hashes_for_pepper(&app.env.code_pepper).ip(address);
    let found = super::live_token(app, presented, &hashed)
        .await
        .map_err(|error| UpgradeFailure::Threw(error.message))?;
    let Some((profile, token)) = found else {
        let refused = super::refused_after_floor(started).await;
        return Err(UpgradeFailure::refused(WS_CLOSE.unauthorized, &refused.message));
    };
    let caller = super::bot_caller(profile, &token);
    count_bot_upgrade(app, path, &caller).map_err(|error| {
        if error.code == ApiErrorCode::RateLimited {
            UpgradeFailure::refused(WS_CLOSE.rate_limited, &error.message)
        } else {
            UpgradeFailure::refused(WS_CLOSE.unauthorized, &error.message)
        }
    })?;
    assert_active(&caller.profile).map_err(|error| UpgradeFailure::api(&error))?;
    let driver = SeatDriver::Bot {
        token_id: token.id,
        scopes: token.scopes,
        standing: token.standing,
    };
    Ok((caller.profile, driver))
}

/// R7859005: one bot seat's conduct under one token.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BotConduct {
    pub refused: i32,
    pub too_fast: i32,
    pub expired: i32,
    pub malformed: i32,
}

/// Which count an event moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConductKind {
    Refused,
    TooFast,
    Expired,
    Malformed,
}

impl BotConduct {
    pub fn note(&mut self, kind: ConductKind) {
        let count = match kind {
            ConductKind::Refused => &mut self.refused,
            ConductKind::TooFast => &mut self.too_fast,
            ConductKind::Expired => &mut self.expired,
            ConductKind::Malformed => &mut self.malformed,
        };
        *count = count.saturating_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    fn bot(scopes: Vec<BotScope>, standing: &str) -> SeatDriver {
        SeatDriver::Bot {
            token_id: "t".to_string(),
            scopes,
            standing: standing.to_string(),
        }
    }

    #[test]
    fn r7859004_an_offered_bot_credential_is_read_and_a_bad_one_reads_empty() {
        let mut headers = HeaderMap::new();
        let offer = format!("jackioh.v1, {}", bot_protocol("jkb_abc"));
        headers.insert(
            SEC_WEBSOCKET_PROTOCOL,
            HeaderValue::from_str(&offer).expect("a header"),
        );
        assert_eq!(offered_bot_token(&headers).as_deref(), Some("jkb_abc"));
        headers.insert(
            SEC_WEBSOCKET_PROTOCOL,
            HeaderValue::from_static("jackioh.v1, jackioh.bot.v1.!!!"),
        );
        assert_eq!(offered_bot_token(&headers).as_deref(), Some(""));
        headers.insert(SEC_WEBSOCKET_PROTOCOL, HeaderValue::from_static("jackioh.v1"));
        assert_eq!(offered_bot_token(&headers), None);
    }

    #[test]
    fn r7859004_a_seat_takes_only_its_own_kind_of_driver_and_a_token_needs_the_modes_scope() {
        let ranked_token = bot(vec![BotScope::PlayRanked], STANDING_PROBATION);
        assert_eq!(seat_refusal(&ranked_token, true, true), None);
        assert!(
            seat_refusal(&ranked_token, false, true).is_some(),
            "a person's seat"
        );
        assert!(
            seat_refusal(&ranked_token, true, false).is_some(),
            "no scope plays an unranked match"
        );
        assert!(seat_refusal(&bot(vec![BotScope::AccountRead], STANDING_PROBATION), true, true).is_some());
        assert!(seat_refusal(&bot(vec![BotScope::PlayRanked], "suspended"), true, true).is_some());
        assert_eq!(seat_refusal(&SeatDriver::Person, false, true), None);
        assert!(
            seat_refusal(&SeatDriver::Person, true, true).is_some(),
            "a bot's seat"
        );
    }
}
