//! `GET /api/battlegrounds/leaderboard?after=` (R9257003): people and ladder bots by rating, unmarked, a page at
//! a time by a keyset cursor, with the caller's own row beside every page. And `GET /api/battlegrounds/games/:id`
//! (R9262001): what one game did for the caller.

use std::sync::Arc;

use serde::Serialize;

use crate::actor::contracts::one_tx;
use crate::api::collection::caller_profile;
use crate::api::cursor::{join_parts, split_parts, uuid_part};
use crate::api::http::{ApiResult, Req, bad_request, ok_of};
use crate::app::App;
use crate::battlegrounds::ensure_open;
use crate::battlegrounds::ranked_store::{BgBoardCursor, BgBoardRule, BgRatingRow};
use crate::config::{BG_BOARD_PAGE, RANK_PLACEMENT_GAMES};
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

fn shown(row: &BgRatingRow) -> i64 {
    rounded(row.glicko.rating)
}

fn top4_rate(row: &BgRatingRow) -> Option<f64> {
    (row.games > 0).then(|| f64::from(row.top_places) / f64::from(row.games))
}

fn edge_of(row: &BgRatingRow) -> BgBoardCursor {
    BgBoardCursor {
        rating: row.glicko.rating,
        profile_id: row.profile_id.clone(),
    }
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
    let mut tx = app.db.begin(None).await?;
    let page = tx
        .battlegrounds_board(rule, after.as_ref(), BG_BOARD_PAGE)
        .await?;
    let first = match page.first().filter(|_| after.is_some()) {
        Some(top) => tx.battlegrounds_board_ahead(rule, &edge_of(&top.row)).await?,
        None => 0,
    };
    let own = tx
        .battlegrounds_ratings_of(std::slice::from_ref(&caller.id))
        .await?
        .pop()
        .unwrap_or_else(|| BgRatingRow::start(&caller.id));
    let listed = own.games >= rule.min_games && !(rule.strict && own.hand_set);
    let rank = if listed {
        Some(tx.battlegrounds_board_ahead(rule, &edge_of(&own)).await? + 1)
    } else {
        None
    };
    tx.commit().await?;
    let next_after = (page.len() == BG_BOARD_PAGE)
        .then(|| page.last())
        .flatten()
        .map(|last| cursor_text(&edge_of(&last.row)));
    ok_of(&Board {
        rows: page
            .into_iter()
            .zip(first + 1..)
            .map(|(listed, rank)| Row {
                rank,
                rating: shown(&listed.row),
                games: listed.row.games,
                top4_rate: top4_rate(&listed.row).unwrap_or(0.0),
                you: listed.row.profile_id == caller.id,
                username: listed.username,
                profile_id: listed.row.profile_id,
            })
            .collect(),
        next_after,
        you: Own {
            rank,
            username: caller.username(),
            rating: shown(&own),
            games: own.games,
            top4_rate: top4_rate(&own),
            needed: (rule.min_games - own.games).max(0),
        },
    })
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
