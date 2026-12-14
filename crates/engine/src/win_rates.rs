//! ME-STATS (docs/meditative-set.md M5, SPEC §8.8 row 50): the win-rate table CN Tech picks from.
//!
//! R3049000: the server's cached card stats (R1367000), fixed in the state at `create_game` so every pick and
//! a fold read the same table. Without one, the fold catalog's frozen table (R1266000), else none and CN
//! Tech's script falls back (R2521007). Per card, [[R377]]'s in-deck wins and games.
//!
//! The leader ranks highest among cards of `CN_TECH_MIN_GAMES` games or more (ties: more games, then id),
//! never CN Tech ([[R387]]), Glitch, a token or an uncataloged id; NA Tech's trailer (R1183000) the lowest
//! alike. Snapshots rank by integer Wilson bounds (R3049001), else exact `i64` rate ([[R1100]]) so an older
//! record picks its card again. A pool-holding game (R2201001) leaves out Legendary and Mythic cards
//! (R2386001); a format game ranks among its format's cards when any is eligible (R6369000).

use std::cmp::Ordering;

use serde::{Deserialize, Serialize};

use crate::config::{
    ADJUSTED_WIN_RATE_CENTER, CN_TECH_MIN_GAMES, NO_RECORD_WIN_RATE, TIER_A_FROM, TIER_BAND_HIGH,
    TIER_BAND_LOW, TIER_C_FROM, WIN_RATE_BOUND_SCALE, WIN_RATE_BOUND_Z_DEN, WIN_RATE_BOUND_Z_NUM,
    WIN_RATE_RECORD_MIN_GAMES, WIN_RATE_SNAPSHOT_ENDS,
};
use crate::state::GameState;
use crate::wire::stats::{CardTier, GameSource, WindowedReport};
use crate::wire::string_union;

string_union! {
    /// Whether the figures are live games or a placeholder.
    #[derive(Default)]
    pub enum WinRateSource {
        Live = "live",
        #[default]
        Provisional = "provisional",
    }
}

/// One card's in-deck wins and games ([[R377]]'s `inDeck` breakdown).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct WinRateRow {
    pub id: String,
    pub wins: i32,
    pub games: i32,
}

/// A game's snapshot (R3049000), or a version's frozen `patches/win_rates/<version>.json` (R1329000).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct WinRateTable {
    #[serde(default)]
    pub patch: String,
    #[serde(default)]
    pub source: WinRateSource,
    #[serde(default)]
    pub cards: Vec<WinRateRow>,
}

/// R3049001: the 95% Wilson interval of `wins` in `games` in millionths (`WIN_RATE_BOUND_SCALE`), floored, in
/// integers so no float ranks a card ([[R1100]]): `(2w + z² ∓ z·√(4w(n − w)/n + z²)) / 2(n + z²)`, `z = Z_NUM
/// / Z_DEN`, scaled by `Z_DEN²`. `None` for no games or wins outside `0..=games`; fits `u128` for any `i32`.
pub fn wilson_bounds(wins: i32, games: i32) -> Option<(u128, u128)> {
    if games <= 0 || wins < 0 || wins > games {
        return None;
    }
    let (w, n) = (u128::from(wins.unsigned_abs()), u128::from(games.unsigned_abs()));
    let zn = WIN_RATE_BOUND_Z_NUM * WIN_RATE_BOUND_Z_NUM;
    let zd = WIN_RATE_BOUND_Z_DEN * WIN_RATE_BOUND_Z_DEN;
    let s = WIN_RATE_BOUND_SCALE;
    let centre = 2 * zd * w + zn;
    let spread = zn * (4 * zd * w * (n - w) + n * zn);
    let denominator = 2 * (zd * n + zn);
    let root = (spread * s * s / n).isqrt();
    Some((
        (centre * s - root) / denominator,
        (centre * s + root) / denominator,
    ))
}

/// How a pick ranks a table's rows, by where the table came from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WinRateRanking {
    /// R3049001: a game's snapshot (R3049000): highest Wilson lower bound leads, lowest upper bound trails.
    Bound,
    /// [[R1100]], R1183000: a frozen (R1266000) or testkit table: exact rate, as its version ranked.
    Rate,
}

/// MD-D1: the card `table` ranks highest by `ranking`, `exclude_def_ids` (CN Tech, [[R387]]) left out.
pub fn leader_of(table: &WinRateTable, ranking: WinRateRanking, exclude_def_ids: &[&str]) -> Option<String> {
    ranked_end(table, ranking, exclude_def_ids, RateEnd::Highest)
}

/// R1183000 (NA Tech): the card ranked lowest; `exclude_def_ids` holds NA Tech ([[R387]]) and the leader
/// ([[R1100]]) so the ends differ.
pub fn trailer_of(table: &WinRateTable, ranking: WinRateRanking, exclude_def_ids: &[&str]) -> Option<String> {
    ranked_end(table, ranking, exclude_def_ids, RateEnd::Lowest)
}

/// R3049000: `state`'s table: its snapshot by bounds (R3049001), else the frozen one (R1266000) by rate.
pub fn win_rates_of(state: &GameState) -> (&WinRateTable, WinRateRanking) {
    match &state.win_rates {
        Some(table) => (table, WinRateRanking::Bound),
        None => (crate::catalog::registered_win_rates(), WinRateRanking::Rate),
    }
}

/// MD-D1: `leader_of` the table `state` reads, `exclude_def_id` left out.
pub fn win_rate_leader(state: &GameState, exclude_def_id: &str) -> Option<String> {
    let (table, ranking) = win_rates_of(state);
    leader_of(table, ranking, &[exclude_def_id])
}

/// R1183000: `trailer_of` the table `state` reads, `exclude_def_ids` left out.
pub fn win_rate_trailer(state: &GameState, exclude_def_ids: &[&str]) -> Option<String> {
    let (table, ranking) = win_rates_of(state);
    trailer_of(table, ranking, exclude_def_ids)
}

/// R3049000: what a game keeps of its snapshot: the first `WIN_RATE_SNAPSHOT_ENDS` eligible rows at each end
/// by bounds, sorted by id. A pick skips at most its card and the leader, so it reads the same card off these
/// as off the whole; keeping again keeps all, so a fold keeps the same rows. R6369000: a format game also keeps
/// the first of its format's rows at each end, which its picks rank among.
pub fn kept_for_game(table: &WinRateTable) -> WinRateTable {
    let mut cards: Vec<WinRateRow> = Vec::new();
    let parts: &[bool] = if crate::catalog::pool_format().is_some() {
        &[false, true]
    } else {
        &[false]
    };
    for (end, format_only) in [RateEnd::Highest, RateEnd::Lowest]
        .into_iter()
        .flat_map(|end| parts.iter().map(move |only| (end, *only)))
    {
        let mut rows: Vec<Ranked<'_>> = table
            .cards
            .iter()
            .filter_map(|row| eligible(row, WinRateRanking::Bound, &[]))
            .filter(|ranked| !format_only || in_format(ranked.row))
            .collect();
        rows.sort_by(|a, b| rank(a, b, end));
        cards.extend(
            rows.into_iter()
                .take(WIN_RATE_SNAPSHOT_ENDS)
                .map(|ranked| ranked.row.clone()),
        );
    }
    cards.sort_by(|a, b| {
        a.id.cmp(&b.id)
            .then(a.games.cmp(&b.games))
            .then(a.wins.cmp(&b.wins))
    });
    cards.dedup();
    WinRateTable {
        patch: table.patch.clone(),
        source: table.source,
        cards,
    }
}

/// R3538000: a card's winrate of record: the newest per-version row at or before its id's version (a testkit
/// override's while set); none under `WIN_RATE_RECORD_MIN_GAMES` games.
pub fn win_rate_of_record(def_id: &str) -> Option<(i32, i32)> {
    #[cfg(feature = "testkit")]
    if let Some(table) = crate::testkit::scenario::win_rates_override() {
        return table
            .cards
            .iter()
            .find(|row| row.id == def_id)
            .filter(|row| row.games >= WIN_RATE_RECORD_MIN_GAMES)
            .map(|row| (row.wins, row.games));
    }
    let (card, version) = match crate::catalog::split_past_id(def_id) {
        Some((card, version)) => (card, version),
        None => (def_id, crate::catalog::catalog_version()),
    };
    crate::catalog::past_record(card, version).filter(|(_, games)| *games >= WIN_RATE_RECORD_MIN_GAMES)
}

/// R3538000: a threshold in rounded millionths, so comparisons stay in integers (R3049001).
fn scaled(threshold: f64) -> u128 {
    (threshold * WIN_RATE_BOUND_SCALE as f64).round() as u128
}

/// R3538000: a card's rate as an exact `(numerator, denominator)`: its record, else `NO_RECORD_WIN_RATE` (50%
/// in millionths) as KPIs reads it; compared crosswise, either form orders truly.
fn rate_of(def_id: &str) -> (u128, u128) {
    match win_rate_of_record(def_id) {
        Some((wins, games)) => (u128::from(wins.unsigned_abs()), u128::from(games.unsigned_abs())),
        None => (scaled(NO_RECORD_WIN_RATE), WIN_RATE_BOUND_SCALE),
    }
}

/// R3538007: whether `a`'s rate is strictly below `b`'s, crosswise in integers; no record is 50% (R3538000).
pub fn lower_win_rate(a: &str, b: &str) -> bool {
    let (a_num, a_den) = rate_of(a);
    let (b_num, b_den) = rate_of(b);
    a_num * b_den < b_num * a_den
}

/// R3538001: R3022000's tier (`wire::stats::tier_of`) of a card's record, in integers; `None` without one.
pub fn tier_of_record(def_id: &str) -> Option<CardTier> {
    let (wins, games) = win_rate_of_record(def_id)?;
    let (w, g) = (u128::from(wins.unsigned_abs()), u128::from(games.unsigned_abs()));
    let (low, high) = wilson_bounds(wins, games)?;
    let rate = w * WIN_RATE_BOUND_SCALE;
    let center = scaled(ADJUSTED_WIN_RATE_CENTER);
    if rate > scaled(TIER_BAND_HIGH) * g && low > center {
        Some(CardTier::S)
    } else if rate < scaled(TIER_BAND_LOW) * g && high < center {
        Some(CardTier::F)
    } else if rate >= scaled(TIER_A_FROM) * g {
        Some(CardTier::A)
    } else if rate >= center * g {
        Some(CardTier::B)
    } else if rate >= scaled(TIER_C_FROM) * g {
        Some(CardTier::C)
    } else {
        Some(CardTier::D)
    }
}

/// R3049000, R1367000: a windowed card report's (`/api/stats/cards`) table: in-deck wins and games per card
/// with games, sorted by id under `report.at`; `live` only with a card and no development game counted.
pub fn win_rates_from_report(report: &WindowedReport) -> WinRateTable {
    let live = !report.cards.is_empty()
        && report
            .cards
            .iter()
            .all(|card| !card.window.sources().contains(&GameSource::Dev));
    let mut cards: Vec<WinRateRow> = report
        .cards
        .iter()
        .filter(|card| card.stats.in_deck.games > 0)
        .map(|card| WinRateRow {
            id: card.stats.card.clone(),
            wins: card.stats.in_deck.wins,
            games: card.stats.in_deck.games,
        })
        .collect();
    cards.sort_by(|a, b| a.id.cmp(&b.id));
    WinRateTable {
        patch: report.at.clone(),
        source: if live {
            WinRateSource::Live
        } else {
            WinRateSource::Provisional
        },
        cards,
    }
}

/// Which end of the table a pick reads.
#[derive(Clone, Copy, PartialEq, Eq)]
enum RateEnd {
    Highest,
    Lowest,
}

/// A row a pick may name, with its Wilson bounds when ranked by them.
struct Ranked<'a> {
    row: &'a WinRateRow,
    /// R3049001: `(lower, upper)` for `Bound`; `None` for `Rate`.
    bounds: Option<(u128, u128)>,
}

/// A row of `CN_TECH_MIN_GAMES` games or more, not excluded, naming a deckable card a held pool keeps.
fn eligible<'a>(
    row: &'a WinRateRow,
    ranking: WinRateRanking,
    exclude_def_ids: &[&str],
) -> Option<Ranked<'a>> {
    if row.games < CN_TECH_MIN_GAMES || exclude_def_ids.contains(&row.id.as_str()) {
        return None;
    }
    let def = crate::catalog::find_def(None, &row.id)?;
    // R2386001: a pool-holding game ranks without the cards its pool leaves out.
    if !crate::catalog::deckable(def) || crate::catalog::held_out(def) {
        return None;
    }
    let bounds = match ranking {
        WinRateRanking::Bound => Some(wilson_bounds(row.wins, row.games)?),
        WinRateRanking::Rate => None,
    };
    Some(Ranked { row, bounds })
}

/// `a` before `b` at `end`: by bounds (R3049001), higher lower bound toward the top, lower upper bound toward
/// the bottom, or by exact rate in `i64` ([[R1100]]); then more games, then the smaller id.
fn rank(a: &Ranked<'_>, b: &Ranked<'_>, end: RateEnd) -> Ordering {
    match (a.bounds, b.bounds) {
        (Some((a_lower, a_upper)), Some((b_lower, b_upper))) => match end {
            RateEnd::Highest => b_lower.cmp(&a_lower),
            RateEnd::Lowest => a_upper.cmp(&b_upper),
        },
        _ => {
            let a_rate = i64::from(a.row.wins) * i64::from(b.row.games);
            let b_rate = i64::from(b.row.wins) * i64::from(a.row.games);
            match end {
                RateEnd::Highest => b_rate.cmp(&a_rate),
                RateEnd::Lowest => a_rate.cmp(&b_rate),
            }
        }
    }
    .then(b.row.games.cmp(&a.row.games))
    .then_with(|| a.row.id.cmp(&b.row.id))
}

/// The walk both ends share: the row ranked first at `end`.
fn ranked_end(
    table: &WinRateTable,
    ranking: WinRateRanking,
    exclude_def_ids: &[&str],
    end: RateEnd,
) -> Option<String> {
    let rows: Vec<Ranked<'_>> = table
        .cards
        .iter()
        .filter_map(|row| eligible(row, ranking, exclude_def_ids))
        .collect();
    // R6369000: a format game ranks among its format's cards when any is eligible, else among all.
    crate::catalog::prefer_format_by(rows, |ranked| in_format(ranked.row))
        .into_iter()
        .min_by(|a, b| rank(a, b, end))
        .map(|ranked| ranked.row.id.clone())
}

/// R6369000: whether `row` names a card of the step's format.
fn in_format(row: &WinRateRow) -> bool {
    crate::catalog::find_def(None, &row.id).is_some_and(crate::catalog::in_pool_format)
}
