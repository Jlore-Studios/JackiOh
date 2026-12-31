//! The visible ladder (SPEC §9.12, R605–R608): the Grape tiers a player climbs, read off the hidden rating
//! (`glicko2.rs`) without showing it. A placed player's rank is one integer, `ladder`: pips above the bottom
//! of Rotten Grape III, `RANK_DIVISIONS_PER_TIER` divisions of `RANK_PIPS_PER_DIVISION` pips a tier (R605).
//! Above the Grape tiers is Jlorious, not a position but the top `JLORIOUS_SIZE` Mythic Grape players by
//! rating (R608); below is Raisin, the placements (R605).

use serde::{Deserialize, Serialize};

use crate::config::{
    JLORIOUS_SIZE, RANK_CONVERGENCE_GAP_PIPS, RANK_CONVERGENCE_PIPS, RANK_DIVISIONS_PER_TIER, RANK_LOSS_PIPS,
    RANK_PIPS_PER_DIVISION, RANK_PLACEMENT_GAMES, RANK_STREAK_BONUS_PIPS, RANK_STREAK_LENGTH,
    RANK_TIER_PERCENTS, RANK_WIN_PIPS,
};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub enum GrapeTier {
    Rotten,
    Normal,
    Large,
    Golden,
    Mythic,
}

/// R605: the Grape tiers, lowest first; Raisin sits below and Jlorious above.
pub const GRAPE_TIERS: &[GrapeTier] = &[
    GrapeTier::Rotten,
    GrapeTier::Normal,
    GrapeTier::Large,
    GrapeTier::Golden,
    GrapeTier::Mythic,
];

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub enum RankTier {
    Raisin,
    Rotten,
    Normal,
    Large,
    Golden,
    Mythic,
    Jlorious,
}

impl From<GrapeTier> for RankTier {
    fn from(tier: GrapeTier) -> RankTier {
        match tier {
            GrapeTier::Rotten => RankTier::Rotten,
            GrapeTier::Normal => RankTier::Normal,
            GrapeTier::Large => RankTier::Large,
            GrapeTier::Golden => RankTier::Golden,
            GrapeTier::Mythic => RankTier::Mythic,
        }
    }
}

impl RankTier {
    pub fn grape(self) -> Option<GrapeTier> {
        match self {
            RankTier::Rotten => Some(GrapeTier::Rotten),
            RankTier::Normal => Some(GrapeTier::Normal),
            RankTier::Large => Some(GrapeTier::Large),
            RankTier::Golden => Some(GrapeTier::Golden),
            RankTier::Mythic => Some(GrapeTier::Mythic),
            RankTier::Raisin | RankTier::Jlorious => None,
        }
    }
}

pub const PIPS_PER_TIER: i32 = RANK_DIVISIONS_PER_TIER * RANK_PIPS_PER_DIVISION;
pub const LADDER_TOP: i32 = GRAPE_TIERS.len() as i32 * PIPS_PER_TIER - 1;
/// The index of Mythic Grape: Jlorious is drawn from it; no streak bonus reaches it.
const MYTHIC: i32 = GrapeTier::Mythic as i32;

const PERCENT: i32 = 100;

const fn percent_of(tier: GrapeTier) -> i32 {
    match tier {
        GrapeTier::Rotten => RANK_TIER_PERCENTS.rotten,
        GrapeTier::Normal => RANK_TIER_PERCENTS.normal,
        GrapeTier::Large => RANK_TIER_PERCENTS.large,
        GrapeTier::Golden => RANK_TIER_PERCENTS.golden,
        GrapeTier::Mythic => RANK_TIER_PERCENTS.mythic,
    }
}

const _: () = {
    let mut total = 0;
    let mut index = 0;
    while index < GRAPE_TIERS.len() {
        let share = percent_of(GRAPE_TIERS[index]);
        assert!(
            share > 0,
            "RANK_TIER_PERCENTS must be positive whole percents that sum to 100 (R606)"
        );
        total += share;
        index += 1;
    }
    assert!(
        total == PERCENT,
        "RANK_TIER_PERCENTS must be positive whole percents that sum to 100 (R606)"
    );
};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub enum GameResult {
    Win,
    Loss,
    Draw,
}

/// R2778000: the ranked ladders a season holds, each with its own rating, placements, rank, floor, peaks,
/// streak, record and Jlorious: Constructed (Best of 1, Conquest), All Random and, R10375000, Jlore Jlards.
/// Literal: `constructed`, `random`, `jlards`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub enum Ladder {
    #[default]
    Constructed,
    Random,
    Jlards,
}

impl Ladder {
    pub const ALL: [Ladder; 3] = [Ladder::Constructed, Ladder::Random, Ladder::Jlards];

    pub fn as_str(self) -> &'static str {
        match self {
            Ladder::Constructed => "constructed",
            Ladder::Random => "random",
            Ladder::Jlards => "jlards",
        }
    }

    /// `?ladder=`: `random` is All Random, `jlards` Jlore Jlards, anything else Constructed (R2778000).
    pub fn parse(raw: Option<&str>) -> Ladder {
        match raw.map(|value| value.trim().to_lowercase()).as_deref() {
            Some("random") => Ladder::Random,
            Some("jlards") => Ladder::Jlards,
            _ => Ladder::Constructed,
        }
    }

    pub fn from_literal(text: &str) -> Option<Ladder> {
        Ladder::ALL.into_iter().find(|ladder| ladder.as_str() == text)
    }
}

/// One player's season on a ladder: the `season_ranks` row (R605). `ladder` is null until placed; `floor` is
/// the Grape tier index reached, below which the ladder never drops (R607).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct SeasonRank {
    pub season_id: String,
    pub profile_id: String,
    #[serde(default)]
    pub format: Ladder,
    pub games: i32,
    pub wins: i32,
    pub losses: i32,
    pub draws: i32,
    pub ladder: Option<i32>,
    pub floor: i32,
    /// Consecutive wins, ended by a loss; a draw neither extends nor ends it (R606).
    pub streak: i32,
    pub peak_ladder: Option<i32>,
    pub peak_jlorious: Option<i32>,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub updated_at: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct Standing {
    pub profile_id: String,
    pub ladder: Option<i32>,
    pub rating: f64,
}

/// A season row before its first game, on Constructed (R2778000: set `format` for the other).
pub fn fresh_rank(season_id: &str, profile_id: &str, at: i64) -> SeasonRank {
    SeasonRank {
        season_id: season_id.to_string(),
        profile_id: profile_id.to_string(),
        format: Ladder::Constructed,
        games: 0,
        wins: 0,
        losses: 0,
        draws: 0,
        ladder: None,
        floor: 0,
        streak: 0,
        peak_ladder: None,
        peak_jlorious: None,
        updated_at: at,
    }
}

pub fn tier_index_of(ladder: i32) -> i32 {
    ladder
        .div_euclid(PIPS_PER_TIER)
        .max(0)
        .min(GRAPE_TIERS.len() as i32 - 1)
}

pub fn tier_bottom(tier_index: i32) -> i32 {
    tier_index * PIPS_PER_TIER
}

fn grape_at(index: i32, fallback: GrapeTier) -> GrapeTier {
    usize::try_from(index)
        .ok()
        .and_then(|at| GRAPE_TIERS.get(at))
        .copied()
        .unwrap_or(fallback)
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LadderPlace {
    pub tier: GrapeTier,
    pub division: i32,
    pub pips: i32,
}

pub fn place_of(ladder: i32) -> LadderPlace {
    let tier_index = tier_index_of(ladder);
    let within = ladder - tier_bottom(tier_index);
    let from_bottom = within.div_euclid(RANK_PIPS_PER_DIVISION);
    LadderPlace {
        tier: grape_at(tier_index, GrapeTier::Rotten),
        division: RANK_DIVISIONS_PER_TIER - from_bottom,
        pips: within - from_bottom * RANK_PIPS_PER_DIVISION,
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Percentile {
    pub numerator: i64,
    pub denominator: i64,
}

/// Placed ratings as one rating compares to them: how many there are, how many sit below it and how many
/// level with it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlacedCounts {
    pub total: i64,
    pub below: i64,
    pub level: i64,
}

impl PlacedCounts {
    pub fn of(rating: f64, others: &[f64]) -> PlacedCounts {
        let mut counts = PlacedCounts {
            total: others.len() as i64,
            ..PlacedCounts::default()
        };
        for &other in others {
            if other < rating {
                counts.below += 1;
            } else if other == rating {
                counts.level += 1;
            }
        }
        counts
    }

    pub fn plus(self, more: PlacedCounts) -> PlacedCounts {
        PlacedCounts {
            total: self.total + more.total,
            below: self.below + more.below,
            level: self.level + more.level,
        }
    }

    pub fn percentile(self) -> Percentile {
        Percentile {
            numerator: 2 * self.below + self.level + 1,
            denominator: 2 * (self.total + 1),
        }
    }
}

pub fn percentile_of(rating: f64, others: &[f64]) -> Percentile {
    PlacedCounts::of(rating, others).percentile()
}

/// R606: the ladder position a percentile calls for: the tiers take `RANK_TIER_PERCENTS` of the range in
/// order, a boundary belonging to the tier above, spread evenly over its pips.
pub fn target_ladder(percentile: &Percentile) -> i32 {
    let scaled = percentile.numerator * i64::from(PERCENT);
    let mut below: i64 = 0;
    for (tier_index, &tier) in GRAPE_TIERS.iter().enumerate() {
        let share = i64::from(percent_of(tier));
        let last = tier_index == GRAPE_TIERS.len() - 1;
        if last || scaled < (below + share) * percentile.denominator {
            let into = ((scaled - below * percentile.denominator) * i64::from(PIPS_PER_TIER))
                .div_euclid(share * percentile.denominator);
            let clamped = into.max(0).min(i64::from(PIPS_PER_TIER - 1)) as i32;
            return tier_bottom(tier_index as i32) + clamped;
        }
        below += share;
    }
    LADDER_TOP
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PipDeltaInput {
    pub result: GameResult,
    pub ladder: i32,
    pub target: i32,
    pub streak: i32,
}

pub fn pip_delta(input: &PipDeltaInput) -> i32 {
    let gap = input.target - input.ladder;
    match input.result {
        GameResult::Draw => 0,
        GameResult::Win => {
            let lean = if gap >= RANK_CONVERGENCE_GAP_PIPS {
                RANK_CONVERGENCE_PIPS
            } else {
                0
            };
            let bonus = if input.streak >= RANK_STREAK_LENGTH && tier_index_of(input.ladder) < MYTHIC {
                RANK_STREAK_BONUS_PIPS
            } else {
                0
            };
            RANK_WIN_PIPS + lean + bonus
        }
        GameResult::Loss => {
            let lean = if gap <= -RANK_CONVERGENCE_GAP_PIPS {
                RANK_CONVERGENCE_PIPS
            } else {
                0
            };
            -(RANK_LOSS_PIPS + lean)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ApplyRankedGameInput {
    pub result: GameResult,
    pub target: i32,
    pub at: i64,
}

pub fn apply_ranked_game(rank: &SeasonRank, input: &ApplyRankedGameInput) -> SeasonRank {
    let games = rank.games + 1;
    let streak = match input.result {
        GameResult::Win => rank.streak + 1,
        GameResult::Loss => 0,
        GameResult::Draw => rank.streak,
    };
    let tally = SeasonRank {
        games,
        wins: rank.wins + i32::from(input.result == GameResult::Win),
        losses: rank.losses + i32::from(input.result == GameResult::Loss),
        draws: rank.draws + i32::from(input.result == GameResult::Draw),
        streak,
        updated_at: input.at,
        ..rank.clone()
    };

    let Some(current) = rank.ladder else {
        if games < RANK_PLACEMENT_GAMES {
            return tally;
        }
        let placed = input.target.clamp(0, LADDER_TOP);
        return SeasonRank {
            ladder: Some(placed),
            floor: rank.floor.max(tier_index_of(placed)),
            peak_ladder: Some(rank.peak_ladder.unwrap_or(placed).max(placed)),
            ..tally
        };
    };

    let moved = current
        + pip_delta(&PipDeltaInput {
            result: input.result,
            ladder: current,
            target: input.target,
            streak,
        });
    let ladder = LADDER_TOP.min(tier_bottom(rank.floor).max(moved));
    SeasonRank {
        ladder: Some(ladder),
        floor: rank.floor.max(tier_index_of(ladder)),
        peak_ladder: Some(rank.peak_ladder.unwrap_or(ladder).max(ladder)),
        ..tally
    }
}

/// R608: the lowest ladder position `jlorious_order` reads (Mythic Grape's bottom, #2022).
pub fn jlorious_floor() -> i32 {
    tier_bottom(MYTHIC)
}

/// R608: Jlorious, in order: placed Mythic Grape players by hidden rating, highest first, ties by profile
/// id, the first `JLORIOUS_SIZE`. One who falls out is Mythic Grape again, held by the floor.
pub fn jlorious_order(standings: &[Standing]) -> Vec<String> {
    let mut mythic: Vec<&Standing> = standings
        .iter()
        .filter(|standing| {
            standing
                .ladder
                .is_some_and(|ladder| tier_index_of(ladder) == MYTHIC)
        })
        .collect();
    // A tie (or NaN) falls through to the id; the sort is stable.
    mythic.sort_by(|a, b| {
        b.rating
            .partial_cmp(&a.rating)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.profile_id.cmp(&b.profile_id))
    });
    mythic
        .into_iter()
        .take(JLORIOUS_SIZE)
        .map(|standing| standing.profile_id.clone())
        .collect()
}

/// R608: the rank row with a Jlorious position just held, kept if best.
pub fn with_jlorious_peak(rank: &SeasonRank, position: i32) -> SeasonRank {
    if rank.peak_jlorious.is_some_and(|peak| peak <= position) {
        return rank.clone();
    }
    SeasonRank {
        peak_jlorious: Some(position),
        ..rank.clone()
    }
}

/// What a player is shown (R612): Raisin with placements, a Grape tier or a Jlorious position; no rating.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(into = "VisibleRankWire", try_from = "VisibleRankWire")]
#[cfg_attr(feature = "ts", ts(as = "VisibleRankWire"))]
pub enum VisibleRank {
    Raisin {
        placements_played: i32,
        placement_games: i32,
    },
    Grape {
        tier: GrapeTier,
        division: i32,
        pips: i32,
        pips_per_division: i32,
        floor: GrapeTier,
    },
    Jlorious {
        position: i32,
    },
}

/// The JSON shape of [`VisibleRank`] and [`PeakBadge`]; each arm's fields are present only on its arm.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct VisibleRankWire {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub season_id: Option<String>,
    pub tier: RankTier,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placements_played: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placement_games: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub division: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pips: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pips_per_division: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub floor: Option<GrapeTier>,
}

impl VisibleRankWire {
    fn tier_only(season_id: Option<String>, tier: RankTier) -> VisibleRankWire {
        VisibleRankWire {
            season_id,
            tier,
            placements_played: None,
            placement_games: None,
            position: None,
            division: None,
            pips: None,
            pips_per_division: None,
            floor: None,
        }
    }
}

impl From<VisibleRank> for VisibleRankWire {
    fn from(rank: VisibleRank) -> VisibleRankWire {
        match rank {
            VisibleRank::Raisin {
                placements_played,
                placement_games,
            } => VisibleRankWire {
                placements_played: Some(placements_played),
                placement_games: Some(placement_games),
                ..VisibleRankWire::tier_only(None, RankTier::Raisin)
            },
            VisibleRank::Grape {
                tier,
                division,
                pips,
                pips_per_division,
                floor,
            } => VisibleRankWire {
                division: Some(division),
                pips: Some(pips),
                pips_per_division: Some(pips_per_division),
                floor: Some(floor),
                ..VisibleRankWire::tier_only(None, tier.into())
            },
            VisibleRank::Jlorious { position } => VisibleRankWire {
                position: Some(position),
                ..VisibleRankWire::tier_only(None, RankTier::Jlorious)
            },
        }
    }
}

impl TryFrom<VisibleRankWire> for VisibleRank {
    type Error = String;

    fn try_from(wire: VisibleRankWire) -> Result<VisibleRank, String> {
        let missing = |field: &str| format!("a {:?} rank needs `{field}`", wire.tier);
        match wire.tier {
            RankTier::Raisin => Ok(VisibleRank::Raisin {
                placements_played: wire
                    .placements_played
                    .ok_or_else(|| missing("placementsPlayed"))?,
                placement_games: wire.placement_games.ok_or_else(|| missing("placementGames"))?,
            }),
            RankTier::Jlorious => Ok(VisibleRank::Jlorious {
                position: wire.position.ok_or_else(|| missing("position"))?,
            }),
            grape => Ok(VisibleRank::Grape {
                tier: grape.grape().ok_or_else(|| missing("tier"))?,
                division: wire.division.ok_or_else(|| missing("division"))?,
                pips: wire.pips.ok_or_else(|| missing("pips"))?,
                pips_per_division: wire.pips_per_division.ok_or_else(|| missing("pipsPerDivision"))?,
                floor: wire.floor.ok_or_else(|| missing("floor"))?,
            }),
        }
    }
}

pub fn visible_rank(rank: Option<&SeasonRank>, jlorious_position: Option<i32>) -> VisibleRank {
    let Some(placed) = rank.filter(|row| row.ladder.is_some()) else {
        return VisibleRank::Raisin {
            placements_played: rank.map_or(0, |row| row.games).min(RANK_PLACEMENT_GAMES),
            placement_games: RANK_PLACEMENT_GAMES,
        };
    };
    if let Some(position) = jlorious_position {
        return VisibleRank::Jlorious { position };
    }
    let place = place_of(placed.ladder.unwrap_or(0));
    VisibleRank::Grape {
        tier: place.tier,
        division: place.division,
        pips: place.pips,
        pips_per_division: RANK_PIPS_PER_DIVISION,
        floor: grape_at(placed.floor, GrapeTier::Rotten),
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(into = "VisibleRankWire", try_from = "VisibleRankWire")]
#[cfg_attr(feature = "ts", ts(as = "VisibleRankWire"))]
pub enum PeakBadge {
    Jlorious {
        season_id: String,
        position: i32,
    },
    Grape {
        season_id: String,
        tier: GrapeTier,
        division: i32,
    },
}

impl From<PeakBadge> for VisibleRankWire {
    fn from(badge: PeakBadge) -> VisibleRankWire {
        match badge {
            PeakBadge::Jlorious { season_id, position } => VisibleRankWire {
                position: Some(position),
                ..VisibleRankWire::tier_only(Some(season_id), RankTier::Jlorious)
            },
            PeakBadge::Grape {
                season_id,
                tier,
                division,
            } => VisibleRankWire {
                division: Some(division),
                ..VisibleRankWire::tier_only(Some(season_id), tier.into())
            },
        }
    }
}

impl TryFrom<VisibleRankWire> for PeakBadge {
    type Error = String;

    fn try_from(wire: VisibleRankWire) -> Result<PeakBadge, String> {
        let missing = |field: &str| format!("a {:?} badge needs `{field}`", wire.tier);
        let season_id = wire.season_id.clone().ok_or_else(|| missing("seasonId"))?;
        match wire.tier {
            RankTier::Jlorious => Ok(PeakBadge::Jlorious {
                season_id,
                position: wire.position.ok_or_else(|| missing("position"))?,
            }),
            other => Ok(PeakBadge::Grape {
                season_id,
                tier: other.grape().ok_or_else(|| missing("tier"))?,
                division: wire.division.ok_or_else(|| missing("division"))?,
            }),
        }
    }
}

pub fn peak_badge(rank: &SeasonRank) -> Option<PeakBadge> {
    if let Some(position) = rank.peak_jlorious {
        return Some(PeakBadge::Jlorious {
            season_id: rank.season_id.clone(),
            position,
        });
    }
    let peak = rank.peak_ladder?;
    let place = place_of(peak);
    Some(PeakBadge::Grape {
        season_id: rank.season_id.clone(),
        tier: place.tier,
        division: place.division,
    })
}
