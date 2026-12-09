//! Seasons (SPEC §9.12, R609): which season a build plays in, and the soft reset that opens one.
//!
//! The version is the newest patch in `crates/cards/patches/patches.json` (R375), the one the site footer
//! names.
//!
//! The soft reset pulls every rated player's hidden rating `SEASON_RESET_STRENGTH` of the way toward the
//! mean of those ratings and widens each deviation by `SEASON_RESET_DEVIATION_BOOST` in quadrature, capped
//! at a new player's; volatility is kept. The ladder starts empty, so everyone is a Raisin again. Bots are
//! not reset: their ratings measure a program, not a player back from a break (R610); a new AI widens a
//! bot's deviation instead (R1560000).

use serde::{Deserialize, Serialize};

use super::glicko2::Glicko;
use crate::config::{RATING_DEVIATION_START, SEASON_RESET_DEVIATION_BOOST, SEASON_RESET_STRENGTH};

/// The leading `v<major>.<minor>` of a patch version, read by hand (no regex crate).
fn minor_version(patch_version: &str) -> Option<(&str, &str)> {
    let rest = patch_version.strip_prefix('v')?;
    let major_end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
    if major_end == 0 {
        return None;
    }
    let (major, rest) = rest.split_at(major_end);
    let rest = rest.strip_prefix('.')?;
    let minor_end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
    if minor_end == 0 {
        return None;
    }
    let (minor, rest) = rest.split_at(minor_end);
    match rest.chars().next() {
        None | Some('.') | Some('-') => Some((major, minor)),
        Some(_) => None,
    }
}

fn number_text(digits: &str) -> String {
    let trimmed = digits.trim_start_matches('0');
    if trimmed.is_empty() {
        "0".to_string()
    } else {
        trimmed.to_string()
    }
}

/// R609: the season of a patch version, `v<major>.<minor>`. Panics on an unreadable one: it is compiled in
/// from `patches.json`, so that is a broken build.
pub fn season_id_of(patch_version: &str) -> String {
    match minor_version(patch_version) {
        Some((major, minor)) => format!("v{}.{}", number_text(major), number_text(minor)),
        None => panic!("\"{patch_version}\" is not a patch version (v<major>.<minor>…)"),
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct Season {
    pub id: String,
    pub patch_version: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub started_at: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(tag = "plan", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum SeasonPlan {
    /// Already open.
    Exists { season: Season },
    /// Create `season` at the time given. `first` resets nothing; a later one soft-resets every rated player
    /// of each ladder ([`soft_reset`]) in the transaction that creates it: open and reset, or neither.
    New { season: Season, first: bool },
}

/// R609: opens the season a build plays in (`season_id_of(patch_version)`) among the existing `seasons`, at
/// `now_ms`.
pub fn plan_season(seasons: &[Season], patch_version: &str, now_ms: i64) -> SeasonPlan {
    let id = season_id_of(patch_version);
    if let Some(existing) = seasons.iter().find(|season| season.id == id) {
        return SeasonPlan::Exists {
            season: existing.clone(),
        };
    }
    SeasonPlan::New {
        season: Season {
            id,
            patch_version: patch_version.to_string(),
            started_at: now_ms,
        },
        first: seasons.is_empty(),
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct ResetPlayer {
    pub profile_id: String,
    pub glicko: Glicko,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct ResetChange {
    pub profile_id: String,
    pub before: Glicko,
    pub after: Glicko,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct ResetReport {
    pub players: usize,
    pub mean: f64,
    /// Population standard deviation of the ratings, before and after.
    pub spread_before: f64,
    pub spread_after: f64,
    pub deviation_before: f64,
    pub deviation_after: f64,
    pub lowest_before: f64,
    pub highest_before: f64,
    pub lowest_after: f64,
    pub highest_after: f64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
pub struct SoftReset {
    pub changes: Vec<ResetChange>,
    pub report: ResetReport,
}

fn mean(values: &[f64]) -> f64 {
    if values.is_empty() {
        0.0
    } else {
        values.iter().fold(0.0, |sum, value| sum + value) / values.len() as f64
    }
}

fn spread(values: &[f64], center: f64) -> f64 {
    let squares: Vec<f64> = values
        .iter()
        .map(|value| (value - center) * (value - center))
        .collect();
    mean(&squares).sqrt()
}

fn lowest(values: &[f64]) -> f64 {
    values.iter().copied().fold(f64::INFINITY, f64::min)
}

fn highest(values: &[f64]) -> f64 {
    values.iter().copied().fold(f64::NEG_INFINITY, f64::max)
}

pub fn reset_glicko(glicko: &Glicko, center: f64) -> Glicko {
    Glicko {
        rating: center + (glicko.rating - center) * (1.0 - SEASON_RESET_STRENGTH),
        deviation: (glicko.deviation * glicko.deviation
            + SEASON_RESET_DEVIATION_BOOST * SEASON_RESET_DEVIATION_BOOST)
            .sqrt()
            .min(RATING_DEVIATION_START),
        volatility: glicko.volatility,
    }
}

pub fn soft_reset(players: &[ResetPlayer]) -> SoftReset {
    let mut ordered: Vec<ResetPlayer> = players.to_vec();
    // Stable sort (SURFACE §4.4.1).
    ordered.sort_by(|a, b| a.profile_id.cmp(&b.profile_id));
    let before: Vec<f64> = ordered.iter().map(|player| player.glicko.rating).collect();
    let center = mean(&before);
    let changes: Vec<ResetChange> = ordered
        .iter()
        .map(|player| ResetChange {
            profile_id: player.profile_id.clone(),
            before: player.glicko,
            after: reset_glicko(&player.glicko, center),
        })
        .collect();
    let after: Vec<f64> = changes.iter().map(|change| change.after.rating).collect();
    let deviations_before: Vec<f64> = changes.iter().map(|change| change.before.deviation).collect();
    let deviations_after: Vec<f64> = changes.iter().map(|change| change.after.deviation).collect();
    let report = ResetReport {
        players: ordered.len(),
        mean: center,
        spread_before: spread(&before, center),
        spread_after: spread(&after, mean(&after)),
        deviation_before: mean(&deviations_before),
        deviation_after: mean(&deviations_after),
        lowest_before: if before.is_empty() { 0.0 } else { lowest(&before) },
        highest_before: if before.is_empty() { 0.0 } else { highest(&before) },
        lowest_after: if after.is_empty() { 0.0 } else { lowest(&after) },
        highest_after: if after.is_empty() { 0.0 } else { highest(&after) },
    };
    SoftReset { changes, report }
}
