//! `GET /api/daily/games/:matchId/opponent-turn?from=&count=` (R9238000): the opponent's last turn, and
//! what they did since the caller's last action, as steps the caller's seat sees (R768, CLAUDE.md rule 7).
//!
//! The game is folded as a finished one's replay is, checked against the state as played, behind the
//! replays' permits (R3500000) and rate limit, and kept by match and seq. A log the rules now refuse, or
//! that folds to another state, has no steps: the board opens as it stands.

use std::sync::Arc;

use jackioh_engine::{
    ActionBody, Phase, PlayerId, ReplayCheckpoints, ReplayOpen, ReplayRecord, ReplayStep,
    config::REPLAY_CHECKPOINT_EVERY, config::REPLAY_PAGE_STEPS, opponent_of,
};
use serde::Serialize;

use crate::actor::engine::{self, EngineState, Pinned};
use crate::actor::registry::stored_fold_args;
use crate::api::collection::caller_profile;
use crate::api::http::{ApiError, ApiErrorCode, ApiResult, Req, bad_request, now_ms, ok_of};
use crate::api::replays::{ReplayCache, check_rate, page_query, seat_run};
use crate::app::App;
use crate::daily::games::{Loaded, Stored, fold_stored, home_of, read_stored};
use crate::social::{not_found, param};

/// Opened games by [`key_of`]; they hold whole states, so only this route reads them (CLAUDE.md rule 7).
pub type OpenedTurns = ReplayCache<Opened>;

pub enum Opened {
    Refused,
    Ready {
        checkpoints: Box<ReplayCheckpoints>,
        /// By home seat (R677).
        shown: (Shown, Shown),
    },
}

/// Steps, both ends shown: the board before the first action, and after the last.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    from: usize,
    to: usize,
}

/// What of the log its player may be shown again.
#[derive(Serialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Shown {
    /// The opponent's last turn they acted in.
    turn: Option<Span>,
    /// From the player's last action to now, when the opponent has acted since.
    unseen: Option<Span>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OpponentTurn {
    match_id: String,
    /// The log's last action: the last step's number.
    seq: i64,
    #[serde(flatten)]
    shown: Shown,
    /// From `from`, or from what is unseen, else the turn's start; short pages as R768's.
    steps: Vec<ReplayStep>,
}

/// One logged action, by the home seats of its sender and of the turn it was made in (none in the mulligan).
#[derive(Clone, Copy, Debug)]
struct Played {
    by: PlayerId,
    turn_of: Option<PlayerId>,
    /// A setting or the server's own act shows nothing on the board.
    seen: bool,
}

/// Whether the board shows an action: not a setting, nor the server's own act.
pub(crate) fn seen_on_board(action: &ActionBody) -> bool {
    !matches!(
        action,
        ActionBody::SetAutoEndTurn { .. } | ActionBody::DisconnectExpired { .. } | ActionBody::Timeout
    )
}

fn played(state: &EngineState, by: PlayerId, action: &ActionBody) -> Played {
    // R677's swap is its own inverse.
    let home = |seat| engine::seat_played_by(state, seat);
    Played {
        by: home(by),
        turn_of: (state.phase != Phase::Mulligan).then(|| home(state.active)),
        seen: seen_on_board(action),
    }
}

/// What `me` may be shown of `log`, whose action `i` leads from step `i` to step `i + 1`.
fn shown_to(log: &[Played], me: PlayerId) -> Shown {
    let them = opponent_of(me);
    let theirs = |action: &Played| action.by == them && action.seen;
    let in_turn = |action: &Played| action.turn_of == Some(them);
    let turn = log
        .iter()
        .rposition(|action| in_turn(action) && theirs(action))
        .map(|last| Span {
            from: log[..last]
                .iter()
                .rposition(|action| !in_turn(action))
                .map_or(0, |before| before + 1),
            to: log[last..]
                .iter()
                .position(|action| !in_turn(action))
                .map_or(log.len(), |past| last + past),
        });
    // The board sends the player's own setting as it opens, which answers nothing.
    let answered = |action: &Played| action.by == me && action.seen;
    let unseen = log.iter().rposition(answered).and_then(|mine| {
        // The mulligan's answers are hidden, so what is shown starts with the first turn.
        let since = &log[mine + 1..];
        let first = since.iter().position(|action| action.turn_of.is_some())?;
        since[first..].iter().any(theirs).then_some(Span {
            from: mine + 1 + first,
            to: log.len(),
        })
    });
    Shown { turn, unseen }
}

/// The state before each accepted action, read off the kept states as `replay_page` reads them.
fn log_played(pinned: Pinned, checkpoints: &ReplayCheckpoints) -> Vec<Played> {
    let mut log = Vec::with_capacity(checkpoints.accepted.len());
    for (actions, start) in checkpoints
        .accepted
        .chunks(REPLAY_CHECKPOINT_EVERY)
        .zip(&checkpoints.states)
    {
        let mut state = start.clone();
        for (at, action) in actions.iter().enumerate() {
            log.push(played(&state, action.player_id, &action.body));
            if at + 1 < actions.len() {
                state = engine::reduce(pinned, &state, action).state;
            }
        }
    }
    log
}

/// The game as `loaded` folded it, opened as a replay is; `Refused` when the log no longer leads there.
fn open_loaded(loaded: &Loaded) -> Opened {
    let args = stored_fold_args(
        &loaded.match_row,
        loaded.log.iter().map(|row| row.action.clone()).collect(),
        Some(loaded.daily.mode),
    );
    let record = ReplayRecord {
        catalog_version: loaded.match_row.catalog_version.clone(),
        final_hash: engine::hash_state(&loaded.state),
    };
    let ReplayOpen::Ready { checkpoints, .. } = loaded.pinned.run(|| engine::replay_open(&args, &record))
    else {
        return Opened::Refused;
    };
    // A refused row is skipped, and would put every later step a number behind its seq.
    if checkpoints.accepted.len() != loaded.log.len() {
        return Opened::Refused;
    }
    let log = log_played(loaded.pinned, &checkpoints);
    Opened::Ready {
        checkpoints: Box::new(checkpoints),
        shown: (shown_to(&log, PlayerId::P1), shown_to(&log, PlayerId::P2)),
    }
}

/// A later action opens the game anew.
fn key_of(match_id: &str, seq: i64) -> String {
    format!("{match_id}@{seq}")
}

async fn open(app: &Arc<App>, stored: Stored) -> Result<Arc<Opened>, ApiError> {
    let key = key_of(&stored.match_row.id, stored.last_seq());
    if let Some(open) = app.daily.turns.get(&key, now_ms()) {
        return Ok(open);
    }
    let match_id = stored.match_row.id.clone();
    app.daily
        .turns
        .open(&app.replays.folds, &key, |permit| async move {
            let loaded = fold_stored(app, stored).await?;
            // Held by the job, so a request dropped while it folds still counts (R3500000).
            let opened = engine::off_runtime(app.engine_thread, move || {
                let _permit = permit;
                open_loaded(&loaded)
            })
            .await;
            Ok(opened.unwrap_or_else(|message| {
                tracing::error!(event = "daily.turn.panicked", matchId = %match_id, message = %message);
                Opened::Refused
            }))
        })
        .await
}

pub async fn read(app: &Arc<App>, req: Req) -> ApiResult {
    let me = caller_profile(&req)?.id;
    check_rate(app, &me)?;
    let match_id = param(&req, "matchId");
    let (from, count) = page_query(&req)?;
    let (stored, _) = Box::pin(read_stored(app, &match_id, None))
        .await?
        .ok_or_else(|| not_found("no such daily game"))?;
    let home = home_of(&stored.daily, &me).ok_or_else(|| not_found("no such daily game"))?;
    if stored.moves_gone() {
        return Err(ApiError::new(ApiErrorCode::Gone, "expired"));
    }
    let mut answer = OpponentTurn {
        match_id,
        seq: stored.last_seq(),
        shown: Shown::default(),
        steps: Vec::new(),
    };
    let opened = Box::pin(open(app, stored)).await?;
    let Opened::Ready { checkpoints, shown } = opened.as_ref() else {
        return ok_of(&answer);
    };
    answer.shown = if home == PlayerId::P1 { shown.0 } else { shown.1 };
    let spans = [answer.shown.unseen, answer.shown.turn];
    let Some(first) = spans.iter().flatten().next() else {
        return ok_of(&answer);
    };
    let from = if req.query.contains_key("from") {
        from
    } else {
        first.from
    };
    // The steps left of the span `from` is in; no other step of the game is this route's to show.
    let Some(left) = spans
        .iter()
        .flatten()
        .filter(|span| (span.from..=span.to).contains(&from))
        .map(|span| span.to - from + 1)
        .max()
    else {
        return Err(bad_request(format!(
            "step {from} is not one of the opponent's last turn"
        )));
    };
    let pinned = Pinned::of_checkpoints(checkpoints);
    let (seat, run) = seat_run(
        pinned,
        checkpoints,
        home,
        from,
        count.min(REPLAY_PAGE_STEPS).min(left),
    );
    answer.steps = engine::replay_page(checkpoints, seat, from, run).steps;
    ok_of(&answer)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ME: PlayerId = PlayerId::P1;
    const THEM: PlayerId = PlayerId::P2;

    fn act(by: PlayerId, turn_of: Option<PlayerId>) -> Played {
        Played {
            by,
            turn_of,
            seen: true,
        }
    }

    fn setting(by: PlayerId, turn_of: Option<PlayerId>) -> Played {
        Played {
            seen: false,
            ..act(by, turn_of)
        }
    }

    fn span(from: usize, to: usize) -> Option<Span> {
        Some(Span { from, to })
    }

    const MULLIGAN: [Played; 2] = [
        Played {
            by: ME,
            turn_of: None,
            seen: true,
        },
        Played {
            by: THEM,
            turn_of: None,
            seen: true,
        },
    ];

    #[test]
    fn r9238000_the_mulligan_shows_nothing() {
        assert_eq!(shown_to(&[], ME), Shown::default());
        assert_eq!(shown_to(&MULLIGAN, ME), Shown::default());
        assert_eq!(shown_to(&MULLIGAN, THEM), Shown::default());
    }

    #[test]
    fn r9238000_a_whole_turn_since_the_players_last_action_is_both_spans() {
        let mut log = MULLIGAN.to_vec();
        log.extend([act(ME, Some(ME)), act(THEM, Some(THEM)), act(THEM, Some(THEM))]);
        assert_eq!(
            shown_to(&log, ME),
            Shown {
                turn: span(3, 5),
                unseen: span(3, 5)
            }
        );
        // The player who just moved is owed nothing new, and keeps the turn before.
        assert_eq!(
            shown_to(&log, THEM),
            Shown {
                turn: span(2, 3),
                unseen: None
            }
        );
    }

    #[test]
    fn r9238000_the_players_own_moves_leave_the_last_turn_to_show_again() {
        let mut log = MULLIGAN.to_vec();
        log.extend([
            act(THEM, Some(THEM)),
            act(THEM, Some(THEM)),
            act(ME, Some(ME)),
            act(ME, Some(ME)),
        ]);
        assert_eq!(
            shown_to(&log, ME),
            Shown {
                turn: span(2, 4),
                unseen: None
            }
        );
    }

    #[test]
    fn r9238000_an_answer_given_in_the_opponents_turn_is_where_the_unseen_part_starts() {
        let mut log = MULLIGAN.to_vec();
        log.extend([
            act(ME, Some(ME)),
            act(THEM, Some(THEM)),
            act(ME, Some(THEM)),
            act(THEM, Some(THEM)),
        ]);
        assert_eq!(
            shown_to(&log, ME),
            Shown {
                turn: span(3, 6),
                unseen: span(5, 6)
            }
        );
    }

    #[test]
    fn r9238000_an_opponents_answer_in_the_players_own_turn_is_unseen_and_no_turn_of_theirs() {
        let mut log = MULLIGAN.to_vec();
        log.extend([act(ME, Some(ME)), act(THEM, Some(ME))]);
        assert_eq!(
            shown_to(&log, ME),
            Shown {
                turn: None,
                unseen: span(3, 4)
            }
        );
    }

    #[test]
    fn r9238000_the_first_turn_is_unseen_from_its_start_not_from_the_mulligan() {
        let mut log = MULLIGAN.to_vec();
        log.push(act(THEM, Some(THEM)));
        assert_eq!(
            shown_to(&log, ME),
            Shown {
                turn: span(2, 3),
                unseen: span(2, 3)
            }
        );
    }

    #[test]
    fn r9238000_a_setting_or_the_servers_own_act_is_nothing_to_show() {
        let mut log = MULLIGAN.to_vec();
        log.extend([
            act(THEM, Some(THEM)),
            act(ME, Some(ME)),
            setting(THEM, Some(THEM)),
        ]);
        assert_eq!(
            shown_to(&log, ME),
            Shown {
                turn: span(2, 3),
                unseen: None
            }
        );

        let mut log = MULLIGAN.to_vec();
        log.extend([act(THEM, Some(THEM)), setting(ME, Some(ME))]);
        assert_eq!(
            shown_to(&log, ME),
            Shown {
                turn: span(2, 3),
                unseen: span(2, 4)
            }
        );
    }
}
