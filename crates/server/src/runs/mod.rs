//! Friends' dungeon runs (SPEC §15.14; issue #6063; R6063300–R6063303): a signed-in player's client sends
//! each dungeon run it plays, and its friends read them on Play together's Runs tab and fold them in their
//! own browser. The server folds nothing (CLAUDE.md rule 7 holds on the reader's side: the run crate in
//! WebAssembly folds the file): it checks the caller, the sizes, the friendship and the owner's setting.
//!
//! - `PUT /api/runs/:runId` `{seed, daily, catalog, startedAt, finished, summary, file}`: the caller's run,
//!   written whole, then the caller's runs pruned to the newest unfinished one and the newest
//!   `RUN_SHARE_KEPT` finished ones (R6063300). Past `RUN_SHARE_FILE_BYTES_MAX` it is 400 (R6063301).
//! - `PUT /api/runs/:runId/fights/:fight` `{replay}`: fight `fight`'s replay input of a held run, under
//!   `RUN_SHARE_FIGHT_BYTES_MAX` and below `RUN_SHARE_FIGHTS_MAX` (R6063301).
//! - `GET /api/runs/friends`: the caller's friends' kept runs, newest upload first, no file (R6063302).
//! - `GET /api/runs/:profileId/:runId`: one run with its file and its fights' replay inputs, to its owner
//!   or a friend of the owner's, anyone else getting what an unknown run gets (R6063302).
//!
//! The owner's setting, "Friends can see my dungeon runs" (R6063303), is the account settings' `runs`
//! group's `shareWithFriends` (R633): absent is on. While it is off an upload is 409 and writes nothing,
//! and the settings write that turns it off deletes every run the account kept (`api::settings`). Both
//! uploads read the settings row under its lock, so an upload and that write never cross.

pub mod store;

use std::sync::Arc;

use serde::Serialize;
use serde_json::{Value, json};

use crate::api::collection::caller_profile;
use crate::api::http::{
    ApiError, ApiErrorCode, ApiResult, Req, bad_request, bool as body_bool, log_info, now_ms, ok_of,
    optional_str, str, whole_number,
};
use crate::app::App;
use crate::config::{
    RUN_SHARE_FIGHT_BYTES_MAX, RUN_SHARE_FIGHTS_MAX, RUN_SHARE_FILE_BYTES_MAX, RUN_SHARE_KEPT,
    RUN_SHARE_LIST_MAX, RUN_SHARE_TEXT_MAX_CHARS,
};
use crate::db::store::{PlayerSettingValue, PlayerSettingsRow, Tx};
use crate::runs::store::{RunShare, RunShareListing, RunShareSummary};
use crate::social::friends::are_friends;
use crate::social::{PlayerRef, iso, no_content, not_found, profiles_by_id};

/// R6063303: the account settings' group that holds the run sharing switch (R633).
pub const RUN_SHARING_GROUP: &str = "runs";
/// R6063303: the switch's key in `RUN_SHARING_GROUP`: false keeps every run off the server.
pub const RUN_SHARING_KEY: &str = "shareWithFriends";

/// R6063303: whether the account lets friends see its dungeon runs: on unless its settings say false.
pub fn shares_runs(settings: Option<&PlayerSettingsRow>) -> bool {
    !matches!(
        settings
            .and_then(|row| row.groups.get(RUN_SHARING_GROUP))
            .and_then(|group| group.values.get(RUN_SHARING_KEY)),
        Some(PlayerSettingValue::Bool(false))
    )
}

/// A kept run's owner and facts, as both reads name it.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RunSummaryView {
    pub owner: PlayerRef,
    pub run_id: String,
    pub seed: String,
    pub daily: bool,
    pub catalog: Option<String>,
    pub started_at: String,
    pub updated_at: String,
    pub finished: bool,
    pub summary: RunShareSummary,
    /// How many of its fights hold a replay input.
    pub fights: i64,
}

impl RunSummaryView {
    fn of(owner: PlayerRef, run: &RunShareListing) -> RunSummaryView {
        RunSummaryView {
            owner,
            run_id: run.run_id.clone(),
            seed: run.seed.clone(),
            daily: run.daily,
            catalog: run.catalog.clone(),
            started_at: iso(run.started_at),
            updated_at: iso(run.updated_at),
            finished: run.finished,
            summary: run.summary.clone(),
            fights: run.fights,
        }
    }
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct FriendsRuns {
    pub runs: Vec<RunSummaryView>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FightView {
    pub fight: i64,
    pub replay: Value,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RunView {
    #[serde(flatten)]
    pub run: RunSummaryView,
    pub file: Value,
    pub fight_replays: Vec<FightView>,
}

/// The one answer for a run the caller may not read, whoever holds it.
fn no_such_run() -> ApiError {
    not_found("no such run")
}

/// R6063301: a text the upload names, at most `RUN_SHARE_TEXT_MAX_CHARS` characters.
fn bounded(field: &str, text: &str) -> Result<(), ApiError> {
    if text.chars().count() > RUN_SHARE_TEXT_MAX_CHARS {
        return Err(bad_request(format!(
            "\"{field}\" must be at most {RUN_SHARE_TEXT_MAX_CHARS} characters"
        )));
    }
    Ok(())
}

/// R6063301: a run id the owner's client minted: lower-case letters, digits and hyphens, at most
/// `RUN_SHARE_TEXT_MAX_CHARS`.
fn run_id_of(req: &Req) -> Result<String, ApiError> {
    let id = req.params.get("runId").cloned().unwrap_or_default();
    if id.is_empty()
        || id.chars().count() > RUN_SHARE_TEXT_MAX_CHARS
        || !id
            .chars()
            .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-')
    {
        return Err(bad_request(format!(
            "a run id is lower-case letters, digits and hyphens, at most {RUN_SHARE_TEXT_MAX_CHARS} characters"
        )));
    }
    Ok(id)
}

/// The JSON size of `value` in bytes, as it is stored.
fn json_bytes(value: &Value) -> Result<usize, ApiError> {
    Ok(serde_json::to_vec(value)?.len())
}

/// R6063303: refuses an upload while the account's setting is off, reading the settings row under its lock so
/// the write that turns it off waits for this transaction or this one sees it.
async fn sharing_on(tx: &mut Tx<'_>, profile_id: &str) -> Result<(), ApiError> {
    let settings = tx.player_settings_get_for_update(profile_id).await?;
    if shares_runs(settings.as_ref()) {
        Ok(())
    } else {
        Err(ApiError::new(
            ApiErrorCode::Conflict,
            "Friends can't see your dungeon runs: that is off in your settings.",
        ))
    }
}

/// R6063301: the upload's body as a run, checked for shape and size; the server folds none of it.
fn run_of(profile_id: &str, run_id: String, body: &Value, now: i64) -> Result<RunShare, ApiError> {
    let seed = str(body, "seed")?;
    bounded("seed", &seed)?;
    let catalog = optional_str(body, "catalog")?;
    if let Some(catalog) = &catalog {
        bounded("catalog", catalog)?;
    }
    let started_at = body
        .get("startedAt")
        .and_then(whole_number)
        .and_then(|at| i64::try_from(at).ok())
        .ok_or_else(|| bad_request("\"startedAt\" must be a whole number of epoch milliseconds"))?;
    let summary_value = body
        .get("summary")
        .cloned()
        .ok_or_else(|| bad_request("\"summary\" must be the run's summary"))?;
    let summary: RunShareSummary = serde_json::from_value(summary_value.clone())
        .map_err(|error| bad_request(format!("\"summary\" is not a run's summary: {error}")))?;
    bounded("summary.phase", &summary.phase)?;
    if let Some(enemy) = &summary.enemy {
        bounded("summary.enemy", enemy)?;
    }
    let file = body.get("file").cloned().unwrap_or(Value::Null);
    let shaped = file.get("setup").is_some_and(Value::is_object)
        && file.get("unlocks").is_some_and(Value::is_object)
        && file.get("log").is_some_and(Value::is_array);
    if !shaped {
        return Err(bad_request(
            "\"file\" must be a run file: { setup, unlocks, log }",
        ));
    }
    if json_bytes(&file)? + json_bytes(&summary_value)? > RUN_SHARE_FILE_BYTES_MAX {
        return Err(bad_request(format!(
            "a run file and its summary take at most {RUN_SHARE_FILE_BYTES_MAX} bytes"
        )));
    }
    Ok(RunShare {
        profile_id: profile_id.to_string(),
        run_id,
        seed,
        daily: body_bool(body, "daily")?,
        catalog,
        started_at,
        updated_at: now,
        finished: body_bool(body, "finished")?,
        summary,
        file,
    })
}

/// `PUT /api/runs/:runId` (R6063300, R6063301).
pub async fn put_run(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let run = run_of(&profile.id, run_id_of(&req)?, &req.body, now_ms())?;
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    sharing_on(&mut tx, &profile.id).await?;
    tx.runs_put(&run).await?;
    let pruned = tx.runs_prune(&profile.id, RUN_SHARE_KEPT).await?;
    tx.commit().await?;
    log_info(
        "runs.put",
        json!({ "profileId": profile.id, "finished": run.finished, "pruned": pruned }),
    );
    Ok(no_content())
}

/// `PUT /api/runs/:runId/fights/:fight` (R6063300, R6063301).
pub async fn put_fight(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let run_id = run_id_of(&req)?;
    let fight = req
        .params
        .get("fight")
        .and_then(|raw| raw.parse::<i64>().ok())
        .filter(|fight| (0..RUN_SHARE_FIGHTS_MAX).contains(fight))
        .ok_or_else(|| {
            bad_request(format!(
                "a fight is a whole number from 0 to {}",
                RUN_SHARE_FIGHTS_MAX - 1
            ))
        })?;
    let replay = req.body.get("replay").cloned().unwrap_or(Value::Null);
    if !replay.is_object() {
        return Err(bad_request("\"replay\" must be the fight's replay input"));
    }
    if json_bytes(&replay)? > RUN_SHARE_FIGHT_BYTES_MAX {
        return Err(bad_request(format!(
            "a fight's replay input takes at most {RUN_SHARE_FIGHT_BYTES_MAX} bytes"
        )));
    }
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    sharing_on(&mut tx, &profile.id).await?;
    let wrote = tx.runs_fight_put(&profile.id, &run_id, fight, &replay).await?;
    if !wrote {
        return Err(no_such_run());
    }
    tx.commit().await?;
    Ok(no_content())
}

/// `GET /api/runs/friends` (R6063302).
pub async fn get_friends_runs(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    let rows = tx.runs_of_friends(&profile.id, RUN_SHARE_LIST_MAX).await?;
    let owners: Vec<String> = rows.iter().map(|run| run.profile_id.clone()).collect();
    // R1436: each username read now, so a rename shows here too.
    let profiles = profiles_by_id(&mut tx, &owners).await?;
    tx.commit().await?;
    let runs = rows
        .iter()
        .filter_map(|run| {
            let owner = profiles.get(&run.profile_id)?;
            Some(RunSummaryView::of(PlayerRef::of(owner), run))
        })
        .collect();
    ok_of(&FriendsRuns { runs })
}

/// `GET /api/runs/:profileId/:runId` (R6063302): to the owner, or to a friend of the owner's.
pub async fn get_run(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let owner_id = req
        .params
        .get("profileId")
        .map(|id| id.to_ascii_lowercase())
        .unwrap_or_default();
    let run_id = run_id_of(&req).map_err(|_| no_such_run())?;
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    if owner_id != profile.id && !are_friends(&mut tx, &profile.id, &owner_id).await? {
        return Err(no_such_run());
    }
    let Some(run) = tx.runs_get(&owner_id, &run_id).await? else {
        return Err(no_such_run());
    };
    let fights = tx.runs_fights(&owner_id, &run_id).await?;
    let owners = profiles_by_id(&mut tx, std::slice::from_ref(&owner_id)).await?;
    tx.commit().await?;
    let Some(owner) = owners.get(&owner_id) else {
        return Err(no_such_run());
    };
    let listing = RunShareListing {
        profile_id: run.profile_id.clone(),
        run_id: run.run_id.clone(),
        seed: run.seed.clone(),
        daily: run.daily,
        catalog: run.catalog.clone(),
        started_at: run.started_at,
        updated_at: run.updated_at,
        finished: run.finished,
        summary: run.summary.clone(),
        fights: i64::try_from(fights.len()).unwrap_or(i64::MAX),
    };
    ok_of(&RunView {
        run: RunSummaryView::of(PlayerRef::of(owner), &listing),
        file: run.file,
        fight_replays: fights
            .into_iter()
            .map(|fight| FightView {
                fight: fight.fight,
                replay: fight.replay,
            })
            .collect(),
    })
}

/// R6063300: the retention purge's step: every run last written `RUN_SHARE_RETENTION_DAYS` ago or more.
pub async fn purge(app: &App, before: i64) -> Result<i64, crate::db::store::StoreError> {
    let mut tx = app.db.begin(None).await?;
    let purged = tx.runs_purge(before).await?;
    tx.commit().await?;
    Ok(purged)
}
