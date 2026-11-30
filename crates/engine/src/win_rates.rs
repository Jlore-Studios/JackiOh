//! ME-STATS (docs/meditative-set.md M5, SPEC §8.8 row 50): the win-rate table M #50 CN Tech picks from.
//!
//! R3049000: a snapshot of the server's cached card stats (R1367000), handed to `create_game` and fixed in
//! the state, so every pick and a fold read the same table; `kept_for_game` keeps only the rows a pick can
//! name. A game handed none reads its fold catalog's frozen table (R1266000), else none, and CN Tech's script
//! falls back (R2521007). Per card, [[R377]]'s in-deck wins and games.
//!
//! The leader ranks highest among cards with `CN_TECH_MIN_GAMES` games or more (ties: more games, then id),
//! never CN Tech ([[R387]]), Glitch, a token or an uncataloged id; NA Tech's trailer (R1183000) ranks lowest
//! alike. A snapshot ranks by integer Wilson bounds (R3049001), a table read without one by exact `i64` rate
//! ([[R1100]]) as its version did, so an older record picks its card again. A pool-holding game (R2201001)
//! ranks without Legendary and Mythic cards (R2386001).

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

/// A game's snapshot (R3049000), or a version's frozen `crates/cards/patches/win_rates/<version>.json`
/// (R1329000).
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

/// R3049001: the 95% Wilson score interval of `wins` in `games` in millionths (`WIN_RATE_BOUND_SCALE`), ends
/// rounded down, in integers so no float ranks a card ([[R1100]]). With `z = Z_NUM / Z_DEN`: `(2w + z² ∓
/// z·√(4w(n − w)/n + z²)) / 2(n + z²)`, scaled by `Z_DEN²`. `None` for no games or wins outside `0..=games`;
/// fits `u128` for any `i32`.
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
    /// [[R1100]], R1183000: a table read with no snapshot (frozen, R1266000, or the testkit's): exact rate,
    /// as its version ranked.
    Rate,
}

/// MD-D1: the card `table` ranks highest by `ranking`, `exclude_def_ids` (CN Tech, [[R387]]) left out, among
/// rows of `CN_TECH_MIN_GAMES` games or more naming deckable cards. Ties: more games, then the smaller id.
pub fn leader_of(table: &WinRateTable, ranking: WinRateRanking, exclude_def_ids: &[&str]) -> Option<String> {
    ranked_end(table, ranking, exclude_def_ids, RateEnd::Highest)
}

/// R1183000 (NA Tech): the card `table` ranks lowest; `exclude_def_ids` holds NA Tech ([[R387]]) and the
/// leader ([[R1100]]), so the ends differ.
pub fn trailer_of(table: &WinRateTable, ranking: WinRateRanking, exclude_def_ids: &[&str]) -> Option<String> {
    ranked_end(table, ranking, exclude_def_ids, RateEnd::Lowest)
}

/// R3049000: the table `state`'s picks read, and its ranking: the snapshot by Wilson bounds (R3049001), else
/// the shipped catalog's frozen table (R1266000) by exact rate.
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

/// R3049000: what a game keeps of its snapshot: the first `WIN_RATE_SNAPSHOT_ENDS` rows at each end by
/// bounds, under the catalog and pool hold, sorted by id. A pick passes over at most its card and the leader,
/// so it reads the same card off these as off the whole; keeping again keeps all, so a fold keeps the same
/// rows.
pub fn kept_for_game(table: &WinRateTable) -> WinRateTable {
    let mut cards: Vec<WinRateRow> = Vec::new();
    for end in [RateEnd::Highest, RateEnd::Lowest] {
        let mut rows: Vec<Ranked<'_>> = table
            .cards
            .iter()
            .filter_map(|row| eligible(row, WinRateRanking::Bound, &[]))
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
/// override's row while set). Under `WIN_RATE_RECORD_MIN_GAMES` games, or no row, is no record.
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

/// R3538000: a card's rate as an exact `(numerator, denominator)`: its record, else the 50% default in
/// millionths (`NO_RECORD_WIN_RATE`), as KPIs reads it; compared crosswise, either form orders truly.
fn rate_of(def_id: &str) -> (u128, u128) {
    match win_rate_of_record(def_id) {
        Some((wins, games)) => (u128::from(wins.unsigned_abs()), u128::from(games.unsigned_abs())),
        None => (scaled(NO_RECORD_WIN_RATE), WIN_RATE_BOUND_SCALE),
    }
}

/// R3538007: whether `a`'s rate is strictly below `b`'s, compared crosswise in integers; no record counts as
/// 50% (R3538000).
pub fn lower_win_rate(a: &str, b: &str) -> bool {
    let (a_num, a_den) = rate_of(a);
    let (b_num, b_den) = rate_of(b);
    a_num * b_den < b_num * a_den
}

/// R3538001: a card's tier of record, R3022000's (`wire::stats::tier_of`) read off the record in integers.
/// `None` with no record.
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

/// R3049000, R1367000: the table a windowed card report holds (`/api/stats/cards`): each card's in-deck wins
/// and games over its window, gameless cards out, sorted by id under `report.at`; `live` only with a card and
/// no development game counted.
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

/// A row with at least `CN_TECH_MIN_GAMES` games, not excluded, naming a deckable card a held pool keeps, and
/// with bounds when ranked by them.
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

/// `a` before `b` at `end`: by bounds (R3049001), the higher lower bound first toward the top and the lower
/// upper bound toward the bottom, or by exact rate crosswise in `i64` ([[R1100]]); then more games, then the
/// smaller id.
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
    table
        .cards
        .iter()
        .filter_map(|row| eligible(row, ranking, exclude_def_ids))
        .min_by(|a, b| rank(a, b, end))
        .map(|ranked| ranked.row.id.clone())
}
