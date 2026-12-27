//! A bot token's seat on the match socket (SPEC §9.14, #7859): its subprotocol and upgrade (R7859004), the
//! seat check `Registry::attach_as` asks, and the conduct its actor counts (R7859005).

use std::sync::Arc;

use axum::http::HeaderMap;
use axum::http::header::SEC_WEBSOCKET_PROTOCOL;
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use jackioh_engine::GameState;
use jackioh_engine::wire::{Action, ActionBody, Phase, PlayerId};
use jackioh_shared::bot_api::BotScope;
use jackioh_shared::bot_arena::ArenaKind;
use jackioh_shared::bot_conduct::{BotPlayMode, BotStanding, admits};

use super::people_store::PeopleSeatKind;

use crate::actor::ws_server::{AddressSlot, UpgradeFailure, WS_CLOSE, count_signed_in};
use crate::api::http::{ApiErrorCode, assert_active, count_bot_upgrade};
use crate::app::App;
use crate::db::store::Profile;

/// R7859004: the offered subprotocol carrying a bot token in base64url; read, never echoed.
pub const WS_BOT_PROTOCOL_PREFIX: &str = "jackioh.bot.v1.";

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
        /// R7860017: its standing at the upgrade (an ended suspension lapsed) and its arena games in the
        /// last hour.
        standing: BotStanding,
        arena_games: u32,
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

/// What kind of game a seat is in, as its seat check reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SeatGame {
    /// R7862009: a human-facing match (ranked, unranked or a friend's challenge): `token_id` the token its
    /// binding gives the account's seat, `None` for none.
    People {
        kind: PeopleSeatKind,
        token_id: Option<String>,
    },
    /// A qualifier or arena match (R7861010): `token_id` the token its row gives this seat, `None` for the
    /// house bot's.
    Arena {
        kind: ArenaKind,
        token_id: Option<String>,
    },
    /// Any other: no play scope covers it.
    Other,
}

/// R7859004: why a seat (`automated` its frozen mark) refuses its driver, or `None`. R7860017: a token's
/// standing must admit the match's mode (`vs_person`: the other seat is a person). R7861010: a qualifier or
/// arena seat takes only the token its row names, with `play:arena`. R7862009: a human-facing seat takes only
/// the token its binding names, with `play:ranked` in ranked and `play:casual` otherwise.
pub fn seat_refusal(
    driver: &SeatDriver,
    automated: bool,
    game: &SeatGame,
    vs_person: bool,
) -> Option<&'static str> {
    match driver {
        SeatDriver::Person if automated => Some("a bot token plays this seat"),
        SeatDriver::Person => None,
        SeatDriver::Bot { .. } if !automated => Some("a bot token may take only a seat its match gave a bot"),
        SeatDriver::Bot {
            token_id,
            scopes,
            standing,
            arena_games,
        } => match game {
            SeatGame::Other => Some("no play scope lets a bot token play this match's mode"),
            SeatGame::People { token_id: seat, .. } if seat.as_deref() != Some(token_id.as_str()) => {
                Some("another bot token plays this seat")
            }
            SeatGame::People {
                kind: PeopleSeatKind::Ranked,
                ..
            } if !scopes.contains(&BotScope::PlayRanked) => Some("this token lacks the play:ranked scope"),
            SeatGame::People { kind, .. }
                if *kind != PeopleSeatKind::Ranked && !scopes.contains(&BotScope::PlayCasual) =>
            {
                Some("this token lacks the play:casual scope")
            }
            SeatGame::People { .. } => {
                let mode = if vs_person {
                    BotPlayMode::Human
                } else {
                    BotPlayMode::Arena
                };
                admits(*standing, mode, *arena_games).err()
            }
            SeatGame::Arena { token_id: seat, .. } if seat.as_deref() != Some(token_id.as_str()) => {
                Some("another bot token plays this seat")
            }
            SeatGame::Arena { .. } if !scopes.contains(&BotScope::PlayArena) => {
                Some("this token lacks the play:arena scope")
            }
            SeatGame::Arena { kind, .. } => {
                let mode = match kind {
                    ArenaKind::Qualifier => BotPlayMode::Qualifier,
                    ArenaKind::Arena => BotPlayMode::Arena,
                };
                admits(*standing, mode, *arena_games).err()
            }
        },
    }
}

/// R7859004: the account and driver behind a bot upgrade's token (4401, 4429 or 4403 when refused), its
/// socket counted against that account (R9577000). Never refreshes the owner's presence.
pub(crate) async fn authenticate_bot_upgrade(
    app: &Arc<App>,
    presented: &str,
    address: &str,
    path: &str,
    slot: Option<&mut AddressSlot>,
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
    count_signed_in(slot, &caller.profile.id, path)?;
    let (standing, arena_games) = super::conduct::admission(app, &token.id, crate::api::http::now_ms())
        .await
        .map_err(|error| UpgradeFailure::Threw(error.to_string()))?
        .unwrap_or((BotStanding::Disabled, 0));
    let driver = SeatDriver::Bot {
        token_id: token.id,
        scopes: token.scopes,
        standing,
        arena_games,
    };
    Ok((caller.profile, driver))
}

/// R7859005: one bot seat's conduct under one token. R7860000: with every action it sent, its turns, those
/// the turn clock ended and its idle turns.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BotConduct {
    pub refused: i32,
    pub too_fast: i32,
    pub expired: i32,
    pub malformed: i32,
    pub actions_sent: i32,
    pub turns: i32,
    pub clock_turns: i32,
    pub idle_turns: i32,
    /// The turn in which it last acted (any accepted action but ending the turn or its auto-end setting).
    pub acted_turn: Option<i32>,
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
        // R7860000: a refused action, or one refused for going too fast, was still sent.
        if matches!(kind, ConductKind::Refused | ConductKind::TooFast) {
            self.actions_sent = self.actions_sent.saturating_add(1);
        }
        let count = match kind {
            ConductKind::Refused => &mut self.refused,
            ConductKind::TooFast => &mut self.too_fast,
            ConductKind::Expired => &mut self.expired,
            ConductKind::Malformed => &mut self.malformed,
        };
        *count = count.saturating_add(1);
    }

    /// R7860000: the turn clock ended its turn (counted beside the expiry, R7859005).
    pub fn note_clock_turn(&mut self) {
        self.clock_turns = self.clock_turns.saturating_add(1);
    }

    /// R7860000: one action of its seat applied on `before`. A client's counts as sent; on its own main
    /// phase, ending the turn (its `endTurn`, or the clock's `timeout`) counts a turn. Its own `endTurn` is
    /// idle when it did nothing else that turn while it had mana and `legal` (its legal actions on `before`,
    /// read only then) listed a play; a turn the clock ended is a clock turn, never also idle, so one stall
    /// is never two breaches (R7860012).
    pub fn note_applied(
        &mut self,
        before: &GameState,
        action: &Action,
        legal: impl FnOnce() -> Vec<ActionBody>,
    ) {
        let seat = action.player_id;
        let from_server = matches!(
            action.body,
            ActionBody::Timeout | ActionBody::DisconnectExpired { .. } | ActionBody::CeilingReached
        );
        if !from_server {
            self.actions_sent = self.actions_sent.saturating_add(1);
        }
        if before.active != seat || before.phase != Phase::Main {
            return;
        }
        match action.body {
            ActionBody::EndTurn | ActionBody::Timeout => {
                self.turns = self.turns.saturating_add(1);
                if matches!(action.body, ActionBody::EndTurn)
                    && self.acted_turn != Some(before.turn)
                    && had_a_play(before, seat, legal)
                {
                    self.idle_turns = self.idle_turns.saturating_add(1);
                }
                self.acted_turn = None;
            }
            ActionBody::SetAutoEndTurn { .. } | ActionBody::Emote { .. } => {}
            _ => self.acted_turn = Some(before.turn),
        }
    }
}

/// R7860000: `seat` has mana unspent and `legal` lists a play for it.
fn had_a_play(state: &GameState, seat: PlayerId, legal: impl FnOnce() -> Vec<ActionBody>) -> bool {
    state.players[seat].mana.current > 0 && legal().iter().any(|body| matches!(body, ActionBody::Play { .. }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    fn bot(scopes: Vec<BotScope>, standing: BotStanding) -> SeatDriver {
        SeatDriver::Bot {
            token_id: "t".to_string(),
            scopes,
            standing,
            arena_games: 0,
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
        let ranked = SeatGame::People {
            kind: PeopleSeatKind::Ranked,
            token_id: Some("t".to_string()),
        };
        let ranked_token = bot(vec![BotScope::PlayRanked], BotStanding::Good);
        assert_eq!(seat_refusal(&ranked_token, true, &ranked, true), None);
        assert!(
            seat_refusal(&ranked_token, false, &ranked, true).is_some(),
            "a person's seat"
        );
        assert!(
            seat_refusal(&ranked_token, true, &SeatGame::Other, true).is_some(),
            "no scope plays an unranked match"
        );
        assert!(
            seat_refusal(
                &bot(vec![BotScope::AccountRead], BotStanding::Good),
                true,
                &ranked,
                true
            )
            .is_some()
        );
        assert!(
            seat_refusal(
                &bot(vec![BotScope::PlayRanked], BotStanding::Suspended),
                true,
                &ranked,
                true
            )
            .is_some()
        );
        assert_eq!(seat_refusal(&SeatDriver::Person, false, &ranked, true), None);
        assert!(
            seat_refusal(&SeatDriver::Person, true, &ranked, true).is_some(),
            "a bot's seat"
        );
    }

    #[test]
    fn r7862009_a_human_facing_seat_takes_only_its_bound_token_with_the_kinds_scope() {
        let game = |kind, token: Option<&str>| SeatGame::People {
            kind,
            token_id: token.map(str::to_string),
        };
        let both = bot(
            vec![BotScope::PlayRanked, BotScope::PlayCasual],
            BotStanding::Good,
        );
        for kind in [
            PeopleSeatKind::Ranked,
            PeopleSeatKind::Casual,
            PeopleSeatKind::Challenge,
        ] {
            assert_eq!(
                seat_refusal(&both, true, &game(kind, Some("t")), true),
                None,
                "{kind:?}"
            );
            assert!(
                seat_refusal(&both, true, &game(kind, Some("u")), true).is_some(),
                "another token's"
            );
            assert!(
                seat_refusal(&both, true, &game(kind, None), true).is_some(),
                "an unbound seat"
            );
        }
        let ranked_only = bot(vec![BotScope::PlayRanked], BotStanding::Good);
        assert!(seat_refusal(&ranked_only, true, &game(PeopleSeatKind::Casual, Some("t")), true).is_some());
        assert!(
            seat_refusal(
                &ranked_only,
                true,
                &game(PeopleSeatKind::Challenge, Some("t")),
                true
            )
            .is_some()
        );
        let casual_only = bot(vec![BotScope::PlayCasual], BotStanding::Good);
        assert!(seat_refusal(&casual_only, true, &game(PeopleSeatKind::Ranked, Some("t")), true).is_some());
        assert_eq!(
            seat_refusal(&casual_only, true, &game(PeopleSeatKind::Casual, Some("t")), true),
            None
        );
    }

    #[test]
    fn r7860017_a_seat_asks_the_tokens_standing_for_its_mode() {
        let ranked = SeatGame::People {
            kind: PeopleSeatKind::Ranked,
            token_id: Some("t".to_string()),
        };
        let throttled = bot(vec![BotScope::PlayRanked], BotStanding::Throttled);
        assert!(
            seat_refusal(&throttled, true, &ranked, true).is_some(),
            "no person for a throttled token"
        );
        assert_eq!(
            seat_refusal(&throttled, true, &ranked, false),
            None,
            "an arena game under the cap"
        );
        let spent = SeatDriver::Bot {
            token_id: "t".to_string(),
            scopes: vec![BotScope::PlayRanked],
            standing: BotStanding::Throttled,
            arena_games: crate::config::BOT_THROTTLED_GAMES_PER_HOUR,
        };
        assert!(
            seat_refusal(&spent, true, &ranked, false).is_some(),
            "the hour's arena games are spent"
        );
        for open in [BotStanding::Good, BotStanding::Watch] {
            assert_eq!(
                seat_refusal(&bot(vec![BotScope::PlayRanked], open), true, &ranked, true),
                None
            );
        }
        for closed in [
            BotStanding::Probation,
            BotStanding::Suspended,
            BotStanding::Disabled,
        ] {
            assert!(seat_refusal(&bot(vec![BotScope::PlayRanked], closed), true, &ranked, false).is_some());
        }
    }

    #[test]
    fn r7861010_an_arena_seat_takes_only_its_own_token_with_play_arena() {
        let arena = |kind, token: Option<&str>| SeatGame::Arena {
            kind,
            token_id: token.map(str::to_string),
        };
        let qualifier = arena(ArenaKind::Qualifier, Some("t"));
        let probation = bot(vec![BotScope::PlayArena], BotStanding::Probation);
        assert_eq!(seat_refusal(&probation, true, &qualifier, false), None);
        assert!(
            seat_refusal(
                &probation,
                true,
                &arena(ArenaKind::Qualifier, Some("other")),
                false
            )
            .is_some(),
            "another token's seat"
        );
        assert!(
            seat_refusal(&probation, true, &arena(ArenaKind::Qualifier, None), false).is_some(),
            "the house bot's seat"
        );
        assert!(
            seat_refusal(
                &bot(vec![BotScope::PlayRanked], BotStanding::Probation),
                true,
                &qualifier,
                false
            )
            .is_some(),
            "play:ranked is not play:arena"
        );
        assert!(
            seat_refusal(&probation, true, &arena(ArenaKind::Arena, Some("t")), false).is_some(),
            "probation plays no arena game"
        );
        let good = bot(vec![BotScope::PlayArena], BotStanding::Good);
        assert_eq!(
            seat_refusal(&good, true, &arena(ArenaKind::Arena, Some("t")), false),
            None
        );
        assert!(
            seat_refusal(&good, true, &qualifier, false).is_some(),
            "a qualified token plays no qualifier"
        );
    }
}
