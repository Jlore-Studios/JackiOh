//! `GET /api/battlegrounds/leaderboard?after=` (R9257003): people and ladder bots by rating, unmarked, a page at
//! a time by a keyset cursor, with the caller's own row beside every page. And `GET /api/battlegrounds/games/:id`
//! (R9262001): what one game did for the caller.
//!
//! R10801000: the whole board is read in one statement and kept; each request cuts its page and its own row
//! from that read. A ranked game's end drops it.

use std::sync::{Arc, Mutex, MutexGuard};

use indexmap::IndexMap;
use serde::Serialize;

use jackioh_shared::ranked::glicko2::START_GLICKO;

use crate::actor::contracts::one_tx;
use crate::api::collection::caller_profile;
use crate::api::cursor::{join_parts, split_parts, uuid_part};
use crate::api::http::{ApiError, ApiResult, Req, bad_request, ok_of};
use crate::app::{App, now_ms};
use crate::auth::Flights;
use crate::battlegrounds::ensure_open;
use crate::battlegrounds::ranked_store::{BgBoardCursor, BgBoardRow, BgBoardRule};
use crate::config::{BG_BOARD_PAGE, LEADERBOARD_CACHE_TTL_SECONDS, MS_PER_SECOND, RANK_PLACEMENT_GAMES};
use crate::social::not_found;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    rank: i64,
    profile_id: String,
    username: String,
    rating: i64,
    games: i32,
    /// The share of its games it was in the top 4 of.
    top4_rate: f64,
    you: bool,
}

/// The caller's own row, whatever page is read.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Own {
    /// None while the board does not list the caller.
    rank: Option<i64>,
    username: String,
    rating: i64,
    games: i32,
    /// None before a game.
    top4_rate: Option<f64>,
    /// Games still to play before the board lists the caller.
    needed: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Board {
    rows: Vec<Row>,
    next_after: Option<String>,
    you: Own,
}

/// The caller's own seat and nothing of another's.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OwnGame {
    ranked: bool,
    over: bool,
    /// None while the caller plays on, and in a voided game.
    place: Option<i32>,
    seats: usize,
    /// None until a ranked game's end has rated it.
    rating: Option<RatingChange>,
}

#[derive(Serialize)]
struct RatingChange {
    before: i64,
    after: i64,
}

/// A rating as it is shown.
fn rounded(rating: f64) -> i64 {
    rating.round() as i64
}

fn top4_rate(row: &BgBoardRow) -> Option<f64> {
    (row.games > 0).then(|| f64::from(row.top_places) / f64::from(row.games))
}

fn edge_of(row: &BgBoardRow) -> BgBoardCursor {
    BgBoardCursor {
        rating: row.rating,
        profile_id: row.profile_id.clone(),
    }
}

/// Whether the board has `row` after `at`, by their keys alone: the row `at` was written from may have moved
/// or gone since.
fn past(row: &BgBoardRow, at: &BgBoardCursor) -> bool {
    row.rating < at.rating || (row.rating == at.rating && row.profile_id > at.profile_id)
}

/// `<rating>_<profileId>`, the rating unrounded: two shown alike may lie on two pages.
fn cursor_text(cursor: &BgBoardCursor) -> String {
    join_parts(&[&cursor.rating, &cursor.profile_id])
}

/// A cursor exactly as a page wrote it, or None.
fn parse_cursor(text: &str) -> Option<BgBoardCursor> {
    let [rating, profile_id] = split_parts::<2>(text)?;
    let cursor = BgBoardCursor {
        rating: rating.parse::<f64>().ok().filter(|rating| rating.is_finite())?,
        profile_id: uuid_part(profile_id)?,
    };
    (cursor_text(&cursor) == text).then_some(cursor)
}

/// One read of every rating. It holds rows no player may be shown, so it is never serialized itself.
struct KeptBoard {
    /// When the read began, in epoch ms.
    read_at: i64,
    /// Best first, ties by profile id: a row's place is its rank.
    listed: Vec<BgBoardRow>,
    unlisted: Vec<BgBoardRow>,
}

impl KeptBoard {
    /// The page past `after` as `viewer_id` reads it, with their own row, named `username`.
    fn for_viewer(&self, viewer_id: &str, username: String, after: Option<&BgBoardCursor>) -> Board {
        let first = after.map_or(0, |at| self.listed.partition_point(|row| !past(row, at)));
        let page = &self.listed[first..self.listed.len().min(first + BG_BOARD_PAGE)];
        let next_after = (page.len() == BG_BOARD_PAGE)
            .then(|| page.last())
            .flatten()
            .map(|last| cursor_text(&edge_of(last)));
        Board {
            rows: page
                .iter()
                .zip(first as i64 + 1..)
                .map(|(row, rank)| Row {
                    rank,
                    profile_id: row.profile_id.clone(),
                    username: row.username.clone(),
                    rating: rounded(row.rating),
                    games: row.games,
                    top4_rate: top4_rate(row).unwrap_or(0.0),
                    you: row.profile_id == viewer_id,
                })
                .collect(),
            next_after,
            you: self.own(viewer_id, username),
        }
    }

    fn own(&self, viewer_id: &str, username: String) -> Own {
        let mine = |row: &BgBoardRow| row.profile_id == viewer_id;
        let place = self.listed.iter().position(mine);
        let row = place
            .map(|at| &self.listed[at])
            .or_else(|| self.unlisted.iter().find(|row| mine(row)));
        // An account with no row stands where a new player starts.
        let games = row.map_or(0, |row| row.games);
        Own {
            rank: place.map(|at| at as i64 + 1),
            username,
            rating: rounded(row.map_or(START_GLICKO.rating, |row| row.rating)),
            games,
            top4_rate: row.and_then(top4_rate),
            needed: (RANK_PLACEMENT_GAMES - games).max(0),
        }
    }
}

/// R10801000: each rule's last read of the board, answered for `LEADERBOARD_CACHE_TTL_SECONDS` from when it
/// began unless a ranked game ends first, and the read in flight that requests arriving together share. One
/// per `App`.
pub struct KeptBoards {
    kept: Mutex<Kept>,
    /// Keyed by the drops before it too, so nobody joins a read that began before the latest.
    flights: Flights<(BgBoardRule, u64), Result<Arc<KeptBoard>, ApiError>>,
}

#[derive(Default)]
struct Kept {
    /// How often the reads have been dropped.
    drops: u64,
    reads: IndexMap<BgBoardRule, Arc<KeptBoard>>,
}

impl Default for KeptBoards {
    fn default() -> KeptBoards {
        KeptBoards {
            kept: Mutex::new(Kept::default()),
            flights: Flights::new(),
        }
    }
}

impl KeptBoards {
    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// R10801000: drops every kept read, and any in flight will not be kept.
    pub fn forget(&self) {
        let mut kept = self.kept();
        kept.drops += 1;
        kept.reads.clear();
    }

    /// The drops so far, and the kept read under `rule` while its window lasts.
    fn look(&self, rule: BgBoardRule, now: i64) -> (u64, Option<Arc<KeptBoard>>) {
        let ttl_ms = LEADERBOARD_CACHE_TTL_SECONDS * MS_PER_SECOND;
        let kept = self.kept();
        let read = kept.reads.get(&rule).filter(|read| now - read.read_at < ttl_ms);
        (kept.drops, read.map(Arc::clone))
    }

    /// Keeps `read`, unless the reads were dropped since it set out after `drops` of them.
    fn keep(&self, drops: u64, rule: BgBoardRule, read: Arc<KeptBoard>) {
        let mut kept = self.kept();
        if kept.drops == drops {
            kept.reads.insert(rule, read);
        }
    }
}

/// R10801000: the kept read under `rule`, or a new one, which requests arriving while it runs share, its
/// failure included. A failed read is not kept.
async fn kept_board(app: &App, rule: BgBoardRule) -> Result<Arc<KeptBoard>, ApiError> {
    let boards = &app.battlegrounds_boards;
    let (drops, read) = boards.look(rule, now_ms());
    if let Some(read) = read {
        return Ok(read);
    }
    boards
        .flights
        .run((rule, drops), || async {
            // The read before this one may have landed since the look above.
            if let (_, Some(read)) = boards.look(rule, now_ms()) {
                return Ok(read);
            }
            // The window starts before the read, so a slow one keeps no board longer.
            let read_at = now_ms();
            let rows = one_tx!(app.db, |t| t.battlegrounds_board_read(rule).await?)?;
            let (listed, unlisted) = rows.into_iter().partition(|row| row.listed);
            let read = Arc::new(KeptBoard {
                read_at,
                listed,
                unlisted,
            });
            boards.keep(drops, rule, Arc::clone(&read));
            Ok(read)
        })
        .await
}

pub async fn get_leaderboard(app: &Arc<App>, req: Req) -> ApiResult {
    ensure_open(app)?;
    let caller = caller_profile(&req)?;
    let after = match req.query.get("after") {
        None => None,
        Some(text) => Some(
            parse_cursor(text)
                .ok_or_else(|| bad_request("\"after\" must be the nextAfter a page answered"))?,
        ),
    };
    let rule = BgBoardRule {
        min_games: RANK_PLACEMENT_GAMES,
        strict: app.env.dev_strict,
    };
    let board = kept_board(app, rule).await?;
    ok_of(&board.for_viewer(&caller.id, caller.username(), after.as_ref()))
}

/// One 404 for a game that is not there and one the caller has no seat in.
pub async fn get_own_game(app: &Arc<App>, req: Req) -> ApiResult {
    ensure_open(app)?;
    let caller = caller_profile(&req)?;
    let id = req.params.get("id").and_then(|id| uuid_part(id));
    let row = match id {
        Some(id) => one_tx!(app.db, |t| t.battlegrounds_get(&id).await?)?,
        None => None,
    };
    let own = row
        .as_ref()
        .and_then(|row| Some((row, row.seats.get(row.seat_of(&caller.id)?)?)));
    let Some((row, seat)) = own else {
        return Err(not_found("no such game"));
    };
    ok_of(&OwnGame {
        ranked: row.ranked,
        over: row.ended_at.is_some(),
        place: seat.place.filter(|_| !row.voided),
        seats: row.seats.len(),
        rating: seat.rated.map(|(before, after)| RatingChange {
            before: rounded(before),
            after: rounded(after),
        }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "0b9d3a4e-5c1f-4a77-8e2d-6f1a9c3b7d10";

    #[test]
    fn r9257003_a_cursor_reads_back_only_the_text_a_page_wrote() {
        for rating in [1_234.567_890_123, 1000.0, 0.1 + 0.2, -5.25] {
            let cursor = BgBoardCursor {
                rating,
                profile_id: ID.to_string(),
            };
            assert_eq!(parse_cursor(&cursor_text(&cursor)), Some(cursor));
        }
        for text in [
            "7".to_string(),
            format!("NaN_{ID}"),
            format!("inf_{ID}"),
            format!("+7_{ID}"),
            format!("7.0_{ID}"),
            format!("7_{}", ID.to_uppercase()),
            format!("7_{ID}_x"),
        ] {
            assert_eq!(parse_cursor(&text), None, "{text}");
        }
    }
}
