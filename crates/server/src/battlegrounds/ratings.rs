//! What a finished ranked lobby and a new season do to the ratings (R9257001, R9257004); the numbers are
//! `jackioh_shared::ranked`'s.

use jackioh_run::config::BG_TOP_PLACES;
use jackioh_shared::ranked::battlegrounds::{Placed, rate_lobby};
use jackioh_shared::ranked::season::{ResetPlayer, ResetReport, soft_reset};

use crate::battlegrounds::ranked_store::BgRatingRow;
use crate::battlegrounds::store::{BgSave, BgSeatRow};
use crate::db::store::{StoreResult, Tx};

/// A seat as it is rated: who owns it, whoever played it out, and its place.
pub struct Finished<'a> {
    pub owner: &'a str,
    pub place: i32,
}

/// Rates a game over its seats, in the caller's transaction, and answers each one's rating before and after, in
/// their order: none for an account that is gone, which nobody is rated against either.
pub async fn rate(t: &mut Tx<'_>, seats: &[Finished<'_>], at: i64) -> StoreResult<Vec<Option<(f64, f64)>>> {
    let owners: Vec<String> = seats.iter().map(|seat| seat.owner.to_string()).collect();
    let rows = t.battlegrounds_ratings_lock(&owners).await?;
    let mut rated: Vec<(usize, BgRatingRow)> = Vec::with_capacity(rows.len());
    for (index, seat) in seats.iter().enumerate() {
        if let Some(row) = rows.iter().find(|row| row.profile_id == seat.owner) {
            rated.push((index, row.clone()));
        }
    }
    let mut moves = vec![None; seats.len()];
    // One seat alone beat nobody.
    if rated.len() < 2 {
        return Ok(moves);
    }
    let placed: Vec<Placed> = rated
        .iter()
        .map(|(index, row)| Placed {
            glicko: row.glicko,
            place: seats[*index].place,
        })
        .collect();
    for ((index, row), after) in rated.iter_mut().zip(rate_lobby(&placed)) {
        moves[*index] = Some((row.glicko.rating, after.rating));
        row.glicko = after;
        row.games += 1;
        row.top_places += i32::from(seats[*index].place <= BG_TOP_PLACES);
        row.last_game_at = Some(at);
    }
    let rows: Vec<BgRatingRow> = rated.into_iter().map(|(_, row)| row).collect();
    t.battlegrounds_ratings_put(&rows).await?;
    Ok(moves)
}

/// R9257001: rates the ranked game `end` ended, in the transaction that wrote its end, so once. Answers what it
/// did, as `battlegrounds_seats_rated` takes it.
pub async fn rate_game(
    t: &mut Tx<'_>,
    seats: &[BgSeatRow],
    end: &BgSave,
) -> StoreResult<Vec<(usize, f64, f64)>> {
    let finished: Vec<(usize, Finished<'_>)> = seats
        .iter()
        .zip(&end.seats)
        .enumerate()
        .filter_map(|(seat, (dealt, now))| {
            let (owner, place) = (dealt.owner()?, now.place?);
            Some((seat, Finished { owner, place }))
        })
        .collect();
    let (at, finished): (Vec<usize>, Vec<Finished<'_>>) = finished.into_iter().unzip();
    let moves = rate(t, &finished, end.at).await?;
    let moved: Vec<(usize, f64, f64)> = at
        .into_iter()
        .zip(moves)
        .filter_map(|(seat, moved)| moved.map(|(before, after)| (seat, before, after)))
        .collect();
    t.battlegrounds_seats_rated(&end.id, &moved).await?;
    Ok(moved)
}

/// R9257004: the season's soft reset, people and ladder bots alike, and its counts back at none. None when
/// nobody has a rating.
pub async fn reset_season(t: &mut Tx<'_>) -> StoreResult<Option<ResetReport>> {
    let mut rows = t.battlegrounds_ratings_lock_all().await?;
    if rows.is_empty() {
        return Ok(None);
    }
    let players: Vec<ResetPlayer> = rows
        .iter()
        .map(|row| ResetPlayer {
            profile_id: row.profile_id.clone(),
            glicko: row.glicko,
        })
        .collect();
    let reset = soft_reset(&players);
    // Both are in the order of their accounts, and there is a change a row.
    rows.sort_by(|a, b| a.profile_id.cmp(&b.profile_id));
    for (row, change) in rows.iter_mut().zip(reset.changes) {
        row.glicko = change.after;
        (row.games, row.top_places) = (0, 0);
    }
    t.battlegrounds_ratings_put(&rows).await?;
    Ok(Some(reset.report))
}
