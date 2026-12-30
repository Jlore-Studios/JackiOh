//! Ranked ladder management (SPEC §9.12, R603–R612): rating persistence over `crate::ranked`'s rules, for
//! a ranked match's result (R604), a ranked series' end (R262) and the build's season at boot (R609).
//!
//! Never exposes raw ratings (R612); returns `VisibleRank`, usernames and badges (R1436). The one
//! exception is the dev dashboard's whole-ladder read (`dev_leaderboard`, R3074002), via `api::admin`.

use std::sync::{Arc, Mutex};

use indexmap::{IndexMap, IndexSet};
use serde::Serialize;
use serde_json::{Value, json};

use jackioh_engine::PerPlayer;

use crate::api::collection::caller_profile;
use crate::api::http::{ApiError, ApiErrorCode, ApiResult, Req, log_alert, log_info, now_ms, ok_of};
use crate::api::rematch::has_automated_seat;
use crate::app::App;
use crate::auth::Flights;
use crate::bot_api::people_store::{PeopleRankRow, PeopleRatingRow, PeopleStanding};
use crate::config::{BOT_GRIND_STEP_GAMES, BOT_STRENGTHS, LEADERBOARD_CACHE_TTL_SECONDS, MS_PER_SECOND};
use crate::cosmetics::{JLORIOUS_COSMETICS, ProfileFace};
use crate::db::store::{
    BotRating, MatchRow, Pilot, Profile, ProfileKind, RatedGameKind, RatedGameRow, RatedReason, RatedSide,
    Season, SeasonStanding, SeriesStatus, StoreError, Tx, ladder_of_mode,
};
use crate::economy::store::{CosmeticGrant, EconomyReason};
use crate::ranked::board::{listed, standings_of};
use crate::ranked::game::{RateGameInput, RateSide, decide_among, position_in, rated_sides};
use crate::ranked::glicko2::{Glicko, START_GLICKO};
use crate::ranked::ladder::{
    GRAPE_TIERS, GrapeTier, Ladder, PeakBadge, RankTier, SeasonRank, VisibleRank, VisibleRankWire,
    jlorious_floor, jlorious_order, peak_badge, place_of, tier_index_of, visible_rank,
};
use crate::ranked::season::{ResetPlayer, ResetReport, SeasonPlan, plan_season, season_id_of, soft_reset};

// The game's version (R375) and its season (R609)

/// The newest patch's version: the game's version, which names the season. Compiled in from
/// `crates/cards/patches/patches.json` (SURFACE §11.3).
pub fn load_patch_version() -> String {
    jackioh_cards::catalog_version().to_string()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeasonDeps {
    pub patch_version: String,
}

impl SeasonDeps {
    pub fn current() -> SeasonDeps {
        SeasonDeps {
            patch_version: load_patch_version(),
        }
    }
}

pub fn build_season_id(deps: &SeasonDeps) -> String {
    season_id_of(&deps.patch_version)
}

#[derive(serde::Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct OpenedSeason {
    pub season: Season,
    pub opened: bool,
    pub reset: Option<ResetReport>,
    pub random_reset: Option<ResetReport>,
    pub jlards_reset: Option<ResetReport>,
}

/// R609: the build's season, opened inside `t` when absent. The first season resets nothing; each later
/// one soft-resets every rated player in the season row's transaction, so a season is open and reset or
/// neither. A season already open is read with no lock. Opens serialize on `ranked_lock_seasons` and read
/// again under it, so a second opener (racing deploys too) never resets off a snapshot older than the
/// first's row.
pub async fn open_season_in_tx(t: &mut Tx<'_>, deps: &SeasonDeps) -> Result<OpenedSeason, StoreError> {
    let already = |season: Season| OpenedSeason {
        season,
        opened: false,
        reset: None,
        random_reset: None,
        jlards_reset: None,
    };
    let seasons = t.ranked_seasons().await?;
    if let SeasonPlan::Exists { season } = plan_season(&seasons, &deps.patch_version, now_ms()) {
        return Ok(already(season));
    }
    t.ranked_lock_seasons().await?;
    let seasons = t.ranked_seasons().await?;
    let (season, first) = match plan_season(&seasons, &deps.patch_version, now_ms()) {
        SeasonPlan::Exists { season } => return Ok(already(season)),
        SeasonPlan::New { season, first } => (season, first),
    };
    let id = season.id.clone();
    if !t.ranked_create_season(&season).await? {
        let raced = t
            .ranked_seasons()
            .await?
            .into_iter()
            .find(|candidate| candidate.id == id);
        let Some(raced) = raced else {
            return Err(StoreError::Other(format!(
                "season {id} was neither created nor found"
            )));
        };
        return Ok(already(raced));
    }
    if first {
        log_info(
            "season.opened",
            json!({ "seasonId": id, "patchVersion": deps.patch_version, "reset": null }),
        );
        return Ok(OpenedSeason {
            season,
            opened: true,
            reset: None,
            random_reset: None,
            jlards_reset: None,
        });
    }
    let mut reports: Vec<ResetReport> = Vec::new();
    for ladder in Ladder::ALL {
        let mut players = t.ranked_rated_players(ladder).await?;
        // R7862004: a token's rating on the ladder is pulled with everyone's, toward one mean.
        let tokens = t.bot_people_ratings_of_ladder(ladder).await?;
        players.extend(tokens.iter().map(|row| ResetPlayer {
            profile_id: row.token_id.clone(),
            glicko: row.glicko,
        }));
        let reset = soft_reset(&players);
        let (token_changes, changes): (Vec<_>, Vec<_>) = reset
            .changes
            .iter()
            .cloned()
            .partition(|change| tokens.iter().any(|row| row.token_id == change.profile_id));
        t.ranked_reset_ratings(ladder, &changes).await?;
        for change in &token_changes {
            if let Some(row) = tokens.iter().find(|row| row.token_id == change.profile_id) {
                t.bot_people_rating_put(&PeopleRatingRow {
                    glicko: change.after,
                    updated_at: now_ms(),
                    ..row.clone()
                })
                .await?;
            }
        }
        reports.push(reset.report);
    }
    // In `Ladder::ALL`'s order.
    let mut reports = reports.into_iter();
    let (reset, random_reset, jlards_reset) = (reports.next(), reports.next(), reports.next());
    // Boxed: every start that may open a season carries this future.
    let battlegrounds = Box::pin(crate::battlegrounds::ratings::reset_season(t)).await?;
    log_info(
        "season.opened",
        json!({
            "seasonId": id,
            "patchVersion": deps.patch_version,
            "reset": serde_json::to_value(&reset).unwrap_or(Value::Null),
            "randomReset": serde_json::to_value(&random_reset).unwrap_or(Value::Null),
            "jlardsReset": serde_json::to_value(&jlards_reset).unwrap_or(Value::Null),
            "battlegroundsReset": serde_json::to_value(&battlegrounds).unwrap_or(Value::Null),
        }),
    );
    Ok(OpenedSeason {
        season,
        opened: true,
        reset,
        random_reset,
        jlards_reset,
    })
}

/// R9579000: the build's season, opened if absent and then held open to the transaction's end: results share
/// the hold and never wait on each other, while an opener waits for them, so its reset reads every rating
/// they save. The first lock of a ranked write, before the seats' economy locks, their profile rows and the
/// season rows, each in id order (`crates/server/README.md`, Ranked).
pub async fn hold_season(t: &mut Tx<'_>, deps: &SeasonDeps) -> Result<Season, StoreError> {
    let OpenedSeason { season, .. } = open_season_in_tx(t, deps).await?;
    t.ranked_share_seasons().await?;
    Ok(season)
}

/// Opens the build's season in a transaction of its own (SURFACE §11.2: `app.rs` calls it once before
/// the port opens).
pub async fn open_season(app: &App) -> Result<OpenedSeason, StoreError> {
    let deps = SeasonDeps::current();
    let mut tx = app.db.begin(None).await?;
    let opened = open_season_in_tx(&mut tx, &deps).await?;
    tx.commit().await?;
    Ok(opened)
}

// Rating one ranked game (R603–R608, R610, R611)

/// One side of a ranked game: a player's profile or an AI bot (R610): `jackioh-shared`'s.
pub use crate::ranked::game::RankedSideInput;

#[derive(serde::Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RankedGameInput {
    /// The match's or the series' id: what makes rating the game idempotent.
    pub id: String,
    pub kind: RatedGameKind,
    pub catalog_version: String,
    pub sides: (RankedSideInput, RankedSideInput),
    pub winner_side: Option<usize>,
    pub reason: RatedReason,
    pub at: i64,
    /// R672: a double-or-nothing rematch's stakes. Only 2 changes anything: each rating moves twice the
    /// single update's delta. Absent rates once.
    #[serde(default)]
    pub stake: Option<i32>,
    /// R2778000: the ladder the game moves, its mode's (`ladder_of_mode`): Conquest and Best of 1 the
    /// Constructed one, All Random its own.
    #[serde(default)]
    pub ladder: Ladder,
    /// R7862004: the sides a bot token played, each named in `sides` as a `Player` by its token id and
    /// rated on the token's own rows, never its owner's.
    #[serde(default)]
    pub tokens: Vec<RankedToken>,
}

/// R7862004: a token side of a ranked game and the account it acts for.
#[derive(serde::Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RankedToken {
    pub token_id: String,
    pub owner_id: String,
}

#[derive(Clone, Debug)]
pub struct GlickoWrite {
    pub side: RankedSideInput,
    pub glicko: Glicko,
    pub games: i64,
}

pub use crate::ranked::game::PeakWrite;

#[derive(Clone, Debug)]
pub struct RankedWrites {
    pub glickos: Vec<GlickoWrite>,
    pub ranks: Vec<SeasonRank>,
    pub peaks: Vec<PeakWrite>,
    /// R2755000: people this game leaves Jlorious who may not own the Jlorious card back yet: its own and
    /// each bystander whose peak it writes. Empty while the economy is off (§14.12).
    pub jlorious: Vec<String>,
    /// R7862004: every token on the ladder this game read, by token id, and its owner: their glicko, season
    /// rows and peaks are the token's own, and what they earn is their owner's (R7862006).
    pub token_owners: IndexMap<String, String>,
}

/// Everything one ranked game will write, decided before any write: a series puts the ratings on its own
/// row first, by compare-and-set, and writes nothing if it loses (`series.rs`).
#[derive(Clone, Debug)]
pub struct RankedPlan {
    pub row: RatedGameRow,
    /// None when the game was rated before: nothing is written again.
    pub writes: Option<RankedWrites>,
}

/// Whether a season row counts toward the percentiles, Jlorious and the public leaderboard, and a 1-based
/// Jlorious position: `jackioh-shared`'s, which also decides the game.
pub use crate::ranked::board::counts;

#[derive(Clone, Debug)]
struct Before {
    glicko: Glicko,
    games: i64,
    /// R1560000: a ladder bot's rating row and the AI generation it was last rated on.
    bot_row: bool,
    rated_on: Option<i64>,
}

fn ai_generation() -> Option<i64> {
    jackioh_ai::ai_generation().map(i64::from)
}

async fn before_of(
    t: &mut Tx<'_>,
    profiles: &[Profile],
    side: &RankedSideInput,
    game_id: &str,
    ladder: Ladder,
    tokens: &[RankedToken],
) -> Result<Before, StoreError> {
    let fresh = |glicko: Glicko| Before {
        glicko,
        games: 0,
        bot_row: false,
        rated_on: None,
    };
    match side {
        RankedSideInput::Bot { bot_id } => {
            let bot = t.ranked_bot(bot_id, ladder).await?;
            Ok(match bot {
                Some(bot) => Before {
                    glicko: bot.glicko,
                    games: bot.games,
                    bot_row: true,
                    rated_on: bot.ai_generation,
                },
                None => fresh(START_GLICKO),
            })
        }
        // R7862004: a token's side reads its own rating on the ladder.
        RankedSideInput::Player { profile_id }
            if tokens.iter().any(|token| token.token_id == *profile_id) =>
        {
            Ok(fresh(
                crate::bot_api::people::token_glicko(t, profile_id, ladder).await?,
            ))
        }
        RankedSideInput::Player { profile_id } => {
            match profiles.iter().find(|candidate| candidate.id == *profile_id) {
                None => {
                    // A ranked game cannot outlive its players (foreign keys): rate it from the start and
                    // shout, as `results.rs` does.
                    log_alert(
                        "ranked.profile_missing",
                        json!({ "gameId": game_id, "profileId": profile_id }),
                    );
                    Ok(fresh(START_GLICKO))
                }
                Some(profile) => Ok(fresh(profile.glicko(ladder))),
            }
        }
    }
}

/// [`plan_in_season`] with the season held here, for a caller that does not hold it.
pub async fn plan_ranked_game(
    t: &mut Tx<'_>,
    app: &App,
    input: &RankedGameInput,
) -> Result<RankedPlan, StoreError> {
    let season = hold_season(t, &SeasonDeps::current()).await?;
    Box::pin(plan_in_season(t, app, input, season)).await
}

/// Plans one ranked game (R603–R608) in a season the caller holds (`hold_season`): locks the players'
/// profiles, then reads the profiles, the bots' rows and the part of the standings the game needs, has
/// `jackioh_shared::ranked::game::decide_among` rate both sides against each other's prior rating and move each
/// season toward its new rank, and keeps the result as writes. R640000: a ladder bot's season row moves as
/// a person's, never in Jlorious; a bot id with no bot profile (R610's bare rating) holds no row.
pub async fn plan_in_season(
    t: &mut Tx<'_>,
    app: &App,
    input: &RankedGameInput,
    season: Season,
) -> Result<RankedPlan, StoreError> {
    let (first, second) = (&input.sides.0, &input.sides.1);
    if let (RankedSideInput::Player { profile_id: a }, RankedSideInput::Player { profile_id: b }) =
        (first, second)
        && a == b
    {
        return Err(StoreError::Other(format!(
            "rated game {} names one profile on both sides",
            input.id
        )));
    }
    let sides = [first, second];

    let on = input.ladder;
    let side_ids: Vec<String> = sides
        .iter()
        .map(|side| match side {
            RankedSideInput::Player { profile_id } => profile_id.clone(),
            RankedSideInput::Bot { bot_id } => bot_id.clone(),
        })
        .collect();
    // R9579000: both players' rows, before any read of what a game moves, so results that share a player
    // apply in turn. A token's side holds its owner's row, as its own rating row may not exist yet.
    let holders: Vec<String> = side_ids
        .iter()
        .map(|id| {
            let token = input.tokens.iter().find(|token| token.token_id == *id);
            token.map_or_else(|| id.clone(), |token| token.owner_id.clone())
        })
        .collect();
    let profiles = t.profiles_lock_many(&holders).await?;
    if let Some(recorded) = t.ranked_game(&input.id).await? {
        return Ok(RankedPlan {
            row: recorded,
            writes: None,
        });
    }

    // #9579: the rows a Jlorious order and the sides need; the rest of the ladder is counted below.
    let mut standings = t
        .ranked_standings_subset(&season.id, on, &side_ids, jlorious_floor())
        .await?;
    let read: Vec<String> = standings
        .iter()
        .map(|standing| standing.rank.profile_id.clone())
        .collect();
    // R7862004: every token's row beside people's, so percentiles and Jlorious read the whole ladder.
    let (token_rows, token_people) = live_token_standings(app, t, &season.id, on, None).await?;
    standings.extend(token_rows);
    let mut token_owners: IndexMap<String, String> = token_people
        .iter()
        .map(|row| (row.row.rank.profile_id.clone(), row.row.profile_id.clone()))
        .collect();
    for token in &input.tokens {
        token_owners.insert(token.token_id.clone(), token.owner_id.clone());
    }

    let before = [
        before_of(t, &profiles, first, &input.id, on, &input.tokens).await?,
        before_of(t, &profiles, second, &input.id, on, &input.tokens).await?,
    ];
    // R640000: a bot id names a bot profile or is a bare rating with no season row.
    let rate_side = |index: usize| RateSide {
        side: sides[index].clone(),
        glicko: before[index].glicko,
        bot_row: before[index].bot_row,
        rated_on: before[index].rated_on,
        bot_profile: match sides[index] {
            RankedSideInput::Bot { bot_id } => profiles
                .iter()
                .any(|profile| profile.id == *bot_id && profile.kind == ProfileKind::Bot),
            RankedSideInput::Player { .. } => false,
        },
    };
    let game = RateGameInput {
        standings,
        sides: (rate_side(0), rate_side(1)),
        winner_side: input.winner_side.map(|side| side as i32),
        reason: input.reason,
        stake: input.stake,
        season: season.clone(),
        ladder: on,
        ai_generation: ai_generation(),
        // R3074001: a strict server leaves a hand-set rating out of the percentiles and Jlorious.
        strict: app.env.dev_strict,
        now_ms: input.at,
    };
    // Every id read above is left out, not every row under the floor: a row another game moves across the
    // floor between the two reads is then counted once.
    let (_, after) = rated_sides(&game);
    let rest = t
        .ranked_placed_counts(
            &season.id,
            on,
            after.map(|glicko| glicko.rating),
            &read,
            app.env.dev_strict,
        )
        .await?;
    let decision = decide_among(&game, &rest);
    let mut jlorious = decision.jlorious;
    if !app.economy_live {
        jlorious.clear();
    }

    let outcomes = [&decision.sides.0, &decision.sides.1];
    let side_of = |side: &RankedSideInput, index: usize| -> RatedSide {
        let outcome = outcomes[index];
        let (profile_id, bot_id, pilot) = match side {
            RankedSideInput::Bot { bot_id } => (None, Some(bot_id.clone()), Pilot::Ai),
            // R7862004: a token's side is recorded as a program's, by its token id.
            RankedSideInput::Player { profile_id } if token_owners.contains_key(profile_id) => {
                (None, Some(profile_id.clone()), Pilot::Ai)
            }
            RankedSideInput::Player { profile_id } => (Some(profile_id.clone()), None, Pilot::Human),
        };
        RatedSide {
            profile_id,
            bot_id,
            pilot,
            before: outcome.before,
            after: outcome.after,
            rank_before: outcome.rank_before,
            rank_after: outcome.rank_after,
        }
    };

    let row = RatedGameRow {
        id: input.id.clone(),
        kind: input.kind,
        format: on,
        season_id: season.id.clone(),
        patch_version: load_patch_version(),
        catalog_version: input.catalog_version.clone(),
        sides: (side_of(first, 0), side_of(second, 1)),
        winner_side: input.winner_side,
        reason: input.reason,
        ended_at: input.at,
    };
    let glickos = sides
        .iter()
        .enumerate()
        .map(|(index, side)| GlickoWrite {
            side: (*side).clone(),
            glicko: outcomes[index].after,
            games: before[index].games + 1,
        })
        .collect();
    Ok(RankedPlan {
        row,
        writes: Some(RankedWrites {
            glickos,
            ranks: decision.ranks,
            peaks: decision.peaks,
            jlorious,
            token_owners,
        }),
    })
}

enum SeasonWrite<'a> {
    Rank(&'a SeasonRank),
    Peak(i32),
}

/// Writes a plan inside `t`: both ratings, both season rows, the peaks, the Jlorious card back of each
/// person it leaves Jlorious (R2755000), and the record (R611).
pub async fn commit_ranked_game(t: &mut Tx<'_>, plan: &RankedPlan, at: i64) -> Result<(), StoreError> {
    let Some(writes) = &plan.writes else {
        return Ok(());
    };
    let on = plan.row.format;
    for (index, write) in writes.glickos.iter().enumerate() {
        match &write.side {
            // R7862004: a token's rating is its own row's; its owner's never moves.
            RankedSideInput::Player { profile_id } if writes.token_owners.contains_key(profile_id) => {
                t.bot_people_rating_put(&PeopleRatingRow {
                    token_id: profile_id.clone(),
                    ladder: on,
                    profile_id: writes.token_owners[profile_id].clone(),
                    glicko: write.glicko,
                    games: i32::try_from(write.games).unwrap_or(i32::MAX),
                    updated_at: at,
                })
                .await?
            }
            RankedSideInput::Player { profile_id } => {
                t.profiles_set_glicko(profile_id, on, &write.glicko).await?
            }
            RankedSideInput::Bot { bot_id } => {
                t.ranked_put_bot(&BotRating {
                    bot_id: bot_id.clone(),
                    format: on,
                    glicko: write.glicko,
                    games: write.games as _,
                    updated_at: at,
                    ai_generation: ai_generation(),
                })
                .await?;
                // R1555000: a grinder's rated win counts toward its next strength; its rating is the
                // update above alone.
                if plan.row.winner_side == Some(index) {
                    t.bots_note_grind_win(
                        bot_id,
                        BOT_GRIND_STEP_GAMES,
                        BOT_STRENGTHS.len().saturating_sub(1),
                    )
                    .await?;
                }
            }
        }
    }
    // R9579000: the season rows in one order, people's before tokens' (R7862004: a token's row and its peak
    // are its own), so two games whose players are each other's bystanders never wait in a ring.
    let mut rows: Vec<(bool, &str, SeasonWrite)> = Vec::new();
    for rank in &writes.ranks {
        let id = rank.profile_id.as_str();
        rows.push((writes.token_owners.contains_key(id), id, SeasonWrite::Rank(rank)));
    }
    for peak in &writes.peaks {
        let id = peak.profile_id.as_str();
        rows.push((
            writes.token_owners.contains_key(id),
            id,
            SeasonWrite::Peak(peak.position),
        ));
    }
    rows.sort_by_key(|(token, id, _)| (*token, *id));
    let season_id = &plan.row.season_id;
    for (_, id, write) in rows {
        match (write, writes.token_owners.get(id)) {
            (SeasonWrite::Rank(rank), Some(owner)) => {
                t.bot_people_rank_put(&PeopleRankRow {
                    rank: rank.clone(),
                    profile_id: owner.clone(),
                })
                .await?
            }
            (SeasonWrite::Rank(rank), None) => t.ranked_put_rank(rank).await?,
            (SeasonWrite::Peak(position), Some(_)) => {
                t.bot_people_note_peak_jlorious(season_id, on, id, position)
                    .await?
            }
            (SeasonWrite::Peak(position), None) => {
                t.ranked_note_peak_jlorious(season_id, on, id, i64::from(position))
                    .await?
            }
        }
    }
    // R2755000: a grant to an owner writes nothing. R3335003: the Jlorious Starship likewise. R7862006: a
    // token's Jlorious is its account's, granted once whichever of the person and its tokens got there.
    let mut payees: Vec<String> = Vec::new();
    for profile_id in &writes.jlorious {
        let payee = writes
            .token_owners
            .get(profile_id)
            .cloned()
            .unwrap_or_else(|| profile_id.clone());
        if !payees.contains(&payee) {
            payees.push(payee);
        }
    }
    // R9579000: in id order, as two games may bring the same bystanders in.
    payees.sort();
    for profile_id in &payees {
        for cosmetic_id in JLORIOUS_COSMETICS {
            t.economy_cosmetics_grant(&CosmeticGrant {
                profile_id: profile_id.clone(),
                card_id: None,
                cosmetic_id: cosmetic_id.to_string(),
                delta: 1,
                reason: EconomyReason::Jlorious,
                reference: Some(plan.row.id.clone()),
                dev: false,
                at,
            })
            .await?;
        }
    }
    t.ranked_record_game(&plan.row).await?;
    Ok(())
}

/// [`rate_in_season`] with the season held here, for a caller that does not hold it.
pub async fn rate_ranked_game(
    t: &mut Tx<'_>,
    app: &App,
    input: &RankedGameInput,
) -> Result<RatedGameRow, StoreError> {
    let season = hold_season(t, &SeasonDeps::current()).await?;
    rate_in_season(t, app, input, season).await
}

/// Plans and writes one ranked game inside `t`, in a season the caller holds (`hold_season`). Rating the same
/// id again changes nothing.
pub async fn rate_in_season(
    t: &mut Tx<'_>,
    app: &App,
    input: &RankedGameInput,
    season: Season,
) -> Result<RatedGameRow, StoreError> {
    let plan = Box::pin(plan_in_season(t, app, input, season)).await?;
    commit_ranked_game(t, &plan, input.at).await?;
    Ok(plan.row)
}

/// R7862004, R8983000: the live tokens' rows on `ladder`, which stand beside people's in every Jlorious order,
/// from `minimum` ladder position up (every row with none). A rank read passes `jlorious_floor()`, all its
/// order needs; the leaderboard and a game's rating need every row. Empty while the Bot API is off, with no
/// token table read.
async fn live_token_standings(
    app: &App,
    tx: &mut Tx<'_>,
    season_id: &str,
    ladder: Ladder,
    minimum: Option<i32>,
) -> Result<(Vec<SeasonStanding>, Vec<PeopleStanding>), StoreError> {
    if !app.bot_api_live {
        return Ok((Vec::new(), Vec::new()));
    }
    crate::bot_api::people::token_standings(tx, season_id, ladder, minimum).await
}

fn rank_in(standings: &[SeasonStanding], jlorious: &[String], profile_id: &str) -> VisibleRank {
    let standing = standings
        .iter()
        .find(|candidate| candidate.rank.profile_id == profile_id);
    visible_rank(
        standing.map(|standing| &standing.rank),
        position_in(jlorious, profile_id),
    )
}

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RankRecord {
    pub games: i64,
    pub wins: i64,
    pub losses: i64,
    pub draws: i64,
}

/// R1436: each listed profile's username as shown, read in the transaction that read the standings it
/// labels, so only `profiles` holds a name and a rename shows at the next read (the leaderboard's once its
/// window passes, R9581000). A seat a deleted account left is not looked up; a profile with no row shows an
/// empty name.
pub(crate) async fn usernames_of<'a>(
    tx: &mut Tx<'_>,
    profile_ids: impl IntoIterator<Item = &'a str>,
) -> Result<IndexMap<String, String>, StoreError> {
    let shown = shown_of(tx, profile_ids).await?;
    Ok(shown
        .into_iter()
        .map(|(id, shown)| (id, shown.username))
        .collect())
}

/// How a profile is shown beside its rank: its username, and its picture and frame (R10039002).
#[derive(Clone, Debug, Default)]
struct Shown {
    username: String,
    face: Option<ProfileFace>,
}

/// [`usernames_of`], each with its face, off the same read.
async fn shown_of<'a>(
    tx: &mut Tx<'_>,
    profile_ids: impl IntoIterator<Item = &'a str>,
) -> Result<IndexMap<String, Shown>, StoreError> {
    let wanted: IndexSet<String> = profile_ids
        .into_iter()
        .filter(|profile_id| !profile_id.is_empty())
        .map(str::to_string)
        .collect();
    let wanted: Vec<String> = wanted.into_iter().collect();
    Ok(tx
        .profiles_get_many(&wanted)
        .await?
        .iter()
        .map(|profile| {
            let shown = Shown {
                username: profile.username(),
                face: profile.face(),
            };
            (profile.id.clone(), shown)
        })
        .collect())
}

fn username_in(usernames: &IndexMap<String, String>, profile_id: &str) -> String {
    usernames.get(profile_id).cloned().unwrap_or_default()
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct OwnRankBody {
    pub season: String,
    pub ladder: Ladder,
    pub profile_id: String,
    pub username: String,
    pub rank: VisibleRank,
    /// The win streak, which earns bonus pips below Mythic Grape (R606).
    pub streak: i64,
    pub record: RankRecord,
    pub badges: Vec<PeakBadge>,
}

pub async fn own_rank(app: &App, profile_id: &str, ladder: Ladder) -> Result<OwnRankBody, ApiError> {
    let season_id = build_season_id(&SeasonDeps::current());
    let mut tx = app.db.begin(None).await?;
    let mut standings = tx
        .ranked_standings_subset(&season_id, ladder, &[profile_id.to_string()], jlorious_floor())
        .await?;
    let (token_rows, _) =
        live_token_standings(app, &mut tx, &season_id, ladder, Some(jlorious_floor())).await?;
    standings.extend(token_rows);
    let history = tx.ranked_ranks_of(profile_id).await?;
    let usernames = usernames_of(&mut tx, [profile_id]).await?;
    tx.commit().await?;
    let jlorious = jlorious_order(&standings_of(&standings, app.env.dev_strict));
    let mine = standings
        .iter()
        .find(|standing| standing.rank.profile_id == profile_id)
        .map(|standing| &standing.rank);
    Ok(OwnRankBody {
        season: season_id,
        ladder,
        profile_id: profile_id.to_string(),
        username: username_in(&usernames, profile_id),
        rank: rank_in(&standings, &jlorious, profile_id),
        streak: mine.map(|rank| rank.streak as i64).unwrap_or(0),
        record: RankRecord {
            games: mine.map(|rank| rank.games as i64).unwrap_or(0),
            wins: mine.map(|rank| rank.wins as i64).unwrap_or(0),
            losses: mine.map(|rank| rank.losses as i64).unwrap_or(0),
            draws: mine.map(|rank| rank.draws as i64).unwrap_or(0),
        },
        badges: history
            .iter()
            .filter(|rank| rank.format == ladder)
            .filter_map(peak_badge)
            .rev()
            .collect(),
    })
}

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LeaderboardRow {
    pub profile_id: String,
    pub username: String,
    pub division: i64,
    pub pips: i64,
    pub you: bool,
    /// R7862005: a bot token's row: `profileId` its token id, `username` its name, beside its owner's.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub automated: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner_username: Option<String>,
    /// R10039002: the profile picture and frame beside the name; left out for the default.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub face: Option<ProfileFace>,
}

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct JloriousRow {
    pub position: i32,
    pub profile_id: String,
    pub username: String,
    pub you: bool,
    /// R7862005: as `LeaderboardRow`'s.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub automated: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner_username: Option<String>,
    /// R10039002: the profile picture and frame beside the name; left out for the default.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub face: Option<ProfileFace>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct LeaderboardTier {
    pub tier: GrapeTier,
    pub count: usize,
    pub players: Vec<LeaderboardRow>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct LeaderboardBody {
    pub season: String,
    pub ladder: Ladder,
    pub jlorious: Vec<JloriousRow>,
    pub tiers: Vec<LeaderboardTier>,
    pub raisins: i64,
    pub you: VisibleRank,
}

#[derive(Clone, Debug)]
struct TierEntry {
    profile_id: String,
    ladder: i32,
}

/// R9581000: one ladder as `GET /api/leaderboard` last read it: the page with nobody marked, and what marks
/// a viewer on it. It holds hidden ratings (R612), so it is never serialized, and nothing built for one
/// viewer goes into it.
struct KeptLadder {
    /// When its read began (`app::now_ms`).
    read_at: i64,
    /// Every `you` false, and the page's own `you` nobody's.
    page: LeaderboardBody,
    /// Every row read, listed on the page or not: a viewer's own rank may be in none of its rows.
    standings: Vec<SeasonStanding>,
    jlorious: Vec<String>,
}

impl KeptLadder {
    /// The page as `viewer_id` reads it: their row marked and their own rank.
    fn for_viewer(&self, viewer_id: &str) -> LeaderboardBody {
        let mut body = self.page.clone();
        for row in &mut body.jlorious {
            row.you = row.profile_id == viewer_id;
        }
        for row in body.tiers.iter_mut().flat_map(|tier| &mut tier.players) {
            row.you = row.profile_id == viewer_id;
        }
        body.you = rank_in(&self.standings, &self.jlorious, viewer_id);
        body
    }
}

/// R9581000: each ladder's last read, answered for `LEADERBOARD_CACHE_TTL_SECONDS` from when it began, and
/// the read in flight that requests arriving together share. One per `App`.
pub struct KeptLadders {
    kept: Mutex<IndexMap<Ladder, Arc<KeptLadder>>>,
    flights: Flights<Ladder, Result<Arc<KeptLadder>, ApiError>>,
}

impl Default for KeptLadders {
    fn default() -> KeptLadders {
        KeptLadders {
            kept: Mutex::new(IndexMap::new()),
            flights: Flights::new(),
        }
    }
}

impl KeptLadders {
    /// The kept read of `ladder` while its window lasts; an older one is never answered.
    fn fresh(&self, ladder: Ladder, now: i64) -> Option<Arc<KeptLadder>> {
        let ttl_ms = LEADERBOARD_CACHE_TTL_SECONDS * MS_PER_SECOND;
        self.kept
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(&ladder)
            .filter(|read| now - read.read_at < ttl_ms)
            .map(Arc::clone)
    }

    fn keep(&self, ladder: Ladder, read: Arc<KeptLadder>) {
        self.kept
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .insert(ladder, read);
    }
}

/// R9581000: `ladder`'s kept read, or a new one, which requests arriving while it runs share, its failure
/// included. A failed read is not kept.
async fn kept_ladder(app: &App, ladder: Ladder) -> Result<Arc<KeptLadder>, ApiError> {
    if let Some(read) = app.leaderboards.fresh(ladder, now_ms()) {
        return Ok(read);
    }
    app.leaderboards
        .flights
        .run(ladder, || async {
            // The read before this one may have landed since the look above.
            if let Some(read) = app.leaderboards.fresh(ladder, now_ms()) {
                return Ok(read);
            }
            let read = Arc::new(read_ladder(app, ladder).await?);
            app.leaderboards.keep(ladder, Arc::clone(&read));
            Ok(read)
        })
        .await
}

/// `ladder` read whole (R612 lists everyone), as nobody.
async fn read_ladder(app: &App, ladder: Ladder) -> Result<KeptLadder, ApiError> {
    // R9581000: the window starts before the read, so a slow one keeps no page longer.
    let read_at = now_ms();
    let season_id = build_season_id(&SeasonDeps::current());
    // #6128: every read here is the public ladder's, as nobody (`ranked_standings`, `profiles_get_many`),
    // so the transaction begins as nobody: begun as the viewer, the first read stamped the subject again,
    // one more round trip. A viewer only marks its own rows (`KeptLadder::for_viewer`).
    let mut tx = app.db.begin(None).await?;
    let mut standings = tx.ranked_standings(&season_id, ladder).await?;
    let shown = shown_of(
        &mut tx,
        standings.iter().map(|standing| standing.rank.profile_id.as_str()),
    )
    .await?;
    // R7862005: each token's row beside people's, marked, its name and its owner's username; read only while
    // the Bot API is (#6128's round trips stay as they were while it is off).
    let (token_rows, token_people) = live_token_standings(app, &mut tx, &season_id, ladder, None).await?;
    standings.extend(token_rows);
    let badges = crate::bot_api::people::badges_of(&mut tx, &token_people).await?;
    tx.commit().await?;
    let name_of = |profile_id: &str| match badges.get(profile_id) {
        Some(badge) => badge.token_name.clone(),
        None => shown
            .get(profile_id)
            .map(|shown| shown.username.clone())
            .unwrap_or_default(),
    };
    // A token's row is no account's, so it has no face of its own.
    let face_of = |profile_id: &str| shown.get(profile_id).and_then(|shown| shown.face.clone());
    let owner_of = |profile_id: &str| badges.get(profile_id).map(|badge| badge.owner_username.clone());
    let jlorious = jlorious_order(&standings_of(&standings, app.env.dev_strict));
    let in_jlorious: IndexSet<&str> = jlorious.iter().map(String::as_str).collect();

    let tier_count = GRAPE_TIERS.len();
    let mut groups: Vec<Vec<TierEntry>> = vec![Vec::new(); tier_count];
    let mut raisins = 0;
    for standing in &standings {
        // R3074001, R3290000: a banned account, and on a strict server a hand-set rating, is off the
        // public ladder.
        if !listed(standing, app.env.dev_strict) {
            continue;
        }
        let Some(ladder) = standing.rank.ladder else {
            raisins += 1;
            continue;
        };
        if in_jlorious.contains(standing.rank.profile_id.as_str()) {
            continue;
        }
        let index = (tier_index_of(ladder) as usize).min(tier_count.saturating_sub(1));
        groups[index].push(TierEntry {
            profile_id: standing.rank.profile_id.clone(),
            ladder,
        });
    }

    let tiers = GRAPE_TIERS
        .iter()
        .enumerate()
        .rev()
        .map(|(index, tier)| {
            let mut rows = groups[index].clone();
            rows.sort_by(|a, b| {
                b.ladder
                    .cmp(&a.ladder)
                    .then_with(|| a.profile_id.cmp(&b.profile_id))
            });
            LeaderboardTier {
                tier: *tier,
                count: rows.len(),
                players: rows
                    .iter()
                    .map(|row| {
                        let place = place_of(row.ladder);
                        LeaderboardRow {
                            profile_id: row.profile_id.clone(),
                            username: name_of(&row.profile_id),
                            division: place.division as i64,
                            pips: place.pips as i64,
                            you: false,
                            automated: badges.contains_key(&row.profile_id),
                            owner_username: owner_of(&row.profile_id),
                            face: face_of(&row.profile_id),
                        }
                    })
                    .collect(),
            }
        })
        .collect();

    let page = LeaderboardBody {
        season: season_id,
        ladder,
        jlorious: jlorious
            .iter()
            .enumerate()
            .map(|(index, profile_id)| JloriousRow {
                position: index as i32 + 1,
                profile_id: profile_id.clone(),
                username: name_of(profile_id),
                you: false,
                automated: badges.contains_key(profile_id),
                owner_username: owner_of(profile_id),
                face: face_of(profile_id),
            })
            .collect(),
        tiers,
        raisins,
        you: visible_rank(None, None),
    };
    Ok(KeptLadder {
        read_at,
        page,
        standings,
        jlorious,
    })
}

/// The leaderboard as `viewer_id` reads it: at most `LEADERBOARD_CACHE_TTL_SECONDS` old (R9581000), their
/// own row marked and their rank from the same read.
pub async fn leaderboard(app: &App, viewer_id: &str, ladder: Ladder) -> Result<LeaderboardBody, ApiError> {
    Ok(kept_ladder(app, ladder).await?.for_viewer(viewer_id))
}

/// R3074002: one row of the dev dashboard's whole ladder: every season row on it, a bot's as a person's,
/// marked which, with its strength and persona for a bot.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DevLeaderboardRow {
    pub profile_id: String,
    pub username: String,
    /// `person` or `bot`: the one place a client is told (R1452's exception).
    pub kind: &'static str,
    pub rating: f64,
    pub games: i64,
    pub wins: i64,
    pub losses: i64,
    pub draws: i64,
    pub rank: VisibleRank,
    pub hand_set: bool,
    pub you: bool,
    /// A ladder bot's `bots` row, read-only: strength (an index of `BOT_STRENGTHS`), persona, whether
    /// retired. Null for a person.
    pub bot: Option<Value>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DevLeaderboardBody {
    pub season: String,
    pub ladder: Ladder,
    pub rows: Vec<DevLeaderboardRow>,
}

/// The whole ladder as the dev dashboard shows it: every season row on `ladder`, each visible rank read
/// as the public leaderboard reads it (no ladder bot in Jlorious, the live tokens counted in it though not
/// listed, R8983000, and on a strict server not a hand-set rating's). Only `api::admin`, behind its dev
/// check, calls this.
pub async fn dev_leaderboard(
    app: &App,
    viewer_id: &str,
    ladder: Ladder,
) -> Result<DevLeaderboardBody, ApiError> {
    let season_id = build_season_id(&SeasonDeps::current());
    // #6128: as `leaderboard`, every read here is as nobody, so the transaction begins as nobody.
    let mut tx = app.db.begin(None).await?;
    let standings = tx.ranked_standings(&season_id, ladder).await?;
    let usernames = usernames_of(
        &mut tx,
        standings.iter().map(|standing| standing.rank.profile_id.as_str()),
    )
    .await?;
    let bots = tx.bots_list().await?;
    let (token_rows, _) =
        live_token_standings(app, &mut tx, &season_id, ladder, Some(jlorious_floor())).await?;
    tx.commit().await?;
    let order: Vec<SeasonStanding> = standings.iter().cloned().chain(token_rows).collect();
    let jlorious = jlorious_order(&standings_of(&order, app.env.dev_strict));
    let mut rows: Vec<DevLeaderboardRow> = standings
        .iter()
        .map(|standing| {
            let profile_id = standing.rank.profile_id.as_str();
            let bot = standing
                .bot
                .then(|| bots.iter().find(|bot| bot.profile_id == profile_id))
                .flatten()
                .map(|bot| {
                    json!({
                        "strength": bot.strength,
                        "persona": bot.persona.as_str(),
                        "retired": bot.retired_at.is_some(),
                    })
                });
            DevLeaderboardRow {
                profile_id: profile_id.to_string(),
                username: username_in(&usernames, profile_id),
                kind: if standing.bot { "bot" } else { "person" },
                rating: standing.rating,
                games: standing.rank.games as i64,
                wins: standing.rank.wins as i64,
                losses: standing.rank.losses as i64,
                draws: standing.rank.draws as i64,
                rank: rank_in(&standings, &jlorious, profile_id),
                hand_set: standing.hand_set,
                you: profile_id == viewer_id,
                bot,
            }
        })
        .collect();
    rows.sort_by(|a, b| {
        b.rating
            .total_cmp(&a.rating)
            .then_with(|| a.profile_id.cmp(&b.profile_id))
    });
    Ok(DevLeaderboardBody {
        season: season_id,
        ladder,
        rows,
    })
}

/// R8983000: a seat a bot token drives holds the token's rank, streak and move, under its account's
/// `profileId` and `username`.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct SeatRank {
    pub profile_id: String,
    pub username: String,
    /// R10039002: the profile picture and frame beside the name; left out for the default.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub face: Option<ProfileFace>,
    pub rank: VisibleRank,
    /// R2101000: the seat's ranked win streak off its season row; 0 for a seat with no row.
    pub streak: i64,
    pub you: bool,
    /// R2388000: the seat's visible rank before and after this match's rated record (R611; a ranked
    /// series' last game, the series', R604). Absent until written and on an unranked match or a series'
    /// earlier game: "not recorded yet", never "no change". Never the rating.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rank_before: Option<VisibleRank>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rank_after: Option<VisibleRank>,
}

/// The rated record a match's seats moved by: a ranked match's own, the series' for the last game of an
/// ended ranked series, else none.
async fn rated_game_id(tx: &mut Tx<'_>, row: &MatchRow) -> Result<Option<String>, StoreError> {
    if row.ranked != Some(true) {
        return Ok(None);
    }
    Ok(match tx.series_with_game(&row.id).await? {
        None => Some(row.id.clone()),
        Some(series) => {
            let last = series.games.last().is_some_and(|game| game.match_id == row.id);
            if series.status == SeriesStatus::Over && last {
                Some(series.id)
            } else {
                None
            }
        }
    })
}

/// `GET /api/matches/:matchId/ranks`: both seats' ranks and win streaks and, once its rated record is
/// written, each seat's rank before and after.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct MatchRanksBody {
    /// Whether the match is ranked. A ranked match's end moves the rating itself; a ranked series' games
    /// carry the flag while the series moves it once, when it ends.
    pub ranked: bool,
    pub ladder: Ladder,
    pub seats: PerPlayer<SeatRank>,
}

pub async fn match_ranks(
    app: &App,
    match_id: &str,
    viewer_id: &str,
) -> Result<Option<MatchRanksBody>, ApiError> {
    let mut tx = app.db.begin(None).await?;
    let Some(row) = tx.matches_get(match_id).await? else {
        return Ok(None);
    };
    if row.players.0 != viewer_id && row.players.1 != viewer_id {
        return Ok(None);
    }
    let ladder = tx
        .matches_mode_of(match_id)
        .await?
        .map_or(Ladder::Constructed, ladder_of_mode);
    let season_id = build_season_id(&SeasonDeps::current());
    let mut standings = tx
        .ranked_standings_subset(
            &season_id,
            ladder,
            &[row.players.0.clone(), row.players.1.clone()],
            jlorious_floor(),
        )
        .await?;
    let (token_rows, _) =
        live_token_standings(app, &mut tx, &season_id, ladder, Some(jlorious_floor())).await?;
    standings.extend(token_rows);
    // R8983000: each seat a bot token drives, by its account: the token's id and its own season row, which a
    // revoked token or one below Mythic still holds. Read only for a match with an automated seat.
    let mut driven: IndexMap<String, (String, Option<SeasonRank>)> = IndexMap::new();
    if app.bot_api_live && has_automated_seat(&row) {
        for binding in crate::bot_api::people::bindings_of(&mut tx, match_id).await? {
            let held = tx
                .bot_people_rank_get(&season_id, ladder, &binding.token_id)
                .await?;
            driven.insert(binding.profile_id, (binding.token_id, held.map(|held| held.rank)));
        }
    }
    let shown = shown_of(&mut tx, [row.players.0.as_str(), row.players.1.as_str()]).await?;
    let rated = match rated_game_id(&mut tx, &row).await? {
        Some(id) => tx.ranked_game(&id).await?,
        None => None,
    };
    tx.commit().await?;
    let jlorious = jlorious_order(&standings_of(&standings, app.env.dev_strict));
    let seat = |profile_id: &str| {
        // The id the ladder and the record hold the seat under, and its season row. A token with no row is a
        // new player, never its owner.
        let (held_as, held) = match driven.get(profile_id) {
            Some((token_id, rank)) => (token_id.as_str(), rank.as_ref()),
            None => (
                profile_id,
                standings
                    .iter()
                    .find(|standing| standing.rank.profile_id == profile_id)
                    .map(|standing| &standing.rank),
            ),
        };
        let side = rated.as_ref().and_then(|game| {
            [&game.sides.0, &game.sides.1]
                .into_iter()
                .find(|side| side.profile_id.as_deref().or(side.bot_id.as_deref()) == Some(held_as))
        });
        SeatRank {
            profile_id: profile_id.to_string(),
            username: shown
                .get(profile_id)
                .map(|shown| shown.username.clone())
                .unwrap_or_default(),
            face: shown.get(profile_id).and_then(|shown| shown.face.clone()),
            rank: visible_rank(held, position_in(&jlorious, held_as)),
            streak: held.map(|rank| rank.streak as i64).unwrap_or(0),
            you: profile_id == viewer_id,
            rank_before: side.and_then(|side| side.rank_before),
            rank_after: side.and_then(|side| side.rank_after),
        }
    };
    Ok(Some(MatchRanksBody {
        ranked: row.ranked.unwrap_or(false),
        ladder,
        seats: PerPlayer {
            p1: seat(&row.players.0),
            p2: seat(&row.players.1),
        },
    }))
}

/// R1442: the ladder tier each player of a match holds now (seat order), for the play telemetry's rank
/// bucket: each account's own, a token's seat included (its rows are filed `ai` and no fit reads them,
/// R8803000), in the Jlorious order every read takes (R8983000).
pub async fn ladder_tiers(
    app: &App,
    match_id: &str,
    players: &(String, String),
) -> Result<(RankTier, RankTier), StoreError> {
    let mut tx = app.db.begin(None).await?;
    let ladder = tx
        .matches_mode_of(match_id)
        .await?
        .map_or(Ladder::Constructed, ladder_of_mode);
    let season_id = build_season_id(&SeasonDeps::current());
    let mut standings = tx
        .ranked_standings_subset(
            &season_id,
            ladder,
            &[players.0.clone(), players.1.clone()],
            jlorious_floor(),
        )
        .await?;
    let (token_rows, _) =
        live_token_standings(app, &mut tx, &season_id, ladder, Some(jlorious_floor())).await?;
    standings.extend(token_rows);
    tx.commit().await?;
    let jlorious = jlorious_order(&standings_of(&standings, app.env.dev_strict));
    let tier = |profile_id: &str| VisibleRankWire::from(rank_in(&standings, &jlorious, profile_id)).tier;
    Ok((tier(&players.0), tier(&players.1)))
}

/// `GET /api/ranked`: the caller's rank, record, streak, username and season badges, never the rating,
/// on `?ladder=` (`constructed`, the default, `random` or `jlards`).
pub async fn get_ranked(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let ladder = crate::jlards::ladder_asked(app, &req);
    ok_of(&own_rank(app, &profile.id, ladder).await?)
}

/// `GET /api/leaderboard`. R612: Jlorious #1–#100, then everyone else by Grape tier, then how many are
/// still placing. On `?ladder=`, as `GET /api/ranked`.
pub async fn get_leaderboard(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let ladder = crate::jlards::ladder_asked(app, &req);
    ok_of(&leaderboard(app, &profile.id, ladder).await?)
}

/// `GET /api/matches/:matchId/ranks`: both players' ranks. 404 when the caller is no player, as for a
/// missing match (§9.1: a caller learns nothing about others' matches).
pub async fn get_match_ranks(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let match_id = req.params.get("matchId").map(String::as_str).unwrap_or("");
    match match_ranks(app, match_id, &profile.id).await? {
        Some(body) => ok_of(&body),
        None => Err(ApiError::new(ApiErrorCode::NotFound, "no such match")),
    }
}
