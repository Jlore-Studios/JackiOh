//! #1169: a live match's checkpoint (SPEC §9.3, §9.5), so a rebuild folds only the log's tail.
//!
//! When the restart drain stops a live match's actor (`Registry::stop_all`), and after every
//! `MATCH_CHECKPOINT_MIN_ACTIONS`-th log row while it is played (#4224, `Task::Checkpoint`), the actor stores
//! what it holds after the log's newest row (`MatchActor::checkpoint`): the engine state, the play
//! telemetry's recorder (R1442) and each bot's last move turn (R639000), as one JSON `body`.
//!
//! The next rebuild (`Registry::rebuild`) resumes from a checkpoint that passes every check in `verify` and
//! folds only later rows; on refusal the whole log is folded. R8433000: when that whole fold refuses a row
//! and the checkpoint passes every check but the rules build's (`verify_other_rules`), the rebuild resumes
//! from it all the same, so the match plays on from the state its players saw. No replay (R768) reads a
//! checkpoint. A refusal logs its reason, never the body.
//!
//! #4169: a co-op or 2v2 checkpoint (`duos::checkpoint`) is written by the same `row_for` and held to the
//! same `verify_body`, so the two cannot drift apart.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use jackioh_engine::config::JLARDS_COMPLEXITY_DEFAULT;
use jackioh_engine::{FoldError, PerPlayer, fnv1a32_utf16};

use crate::actor::engine::{self, EngineState, FoldResult, Pinned};
use crate::actor::telemetry::Recorder;
use crate::config::MATCH_CHECKPOINT_VERSION;
use crate::db::store::{MatchActionRow, MatchCheckpointRow, MatchRow};

pub const RULES_FINGERPRINT: &str = env!("JACKIOH_RULES_FINGERPRINT");

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CheckpointBody {
    pub state: EngineState,
    pub telemetry: Recorder,
    pub bot_moved_turn: PerPlayer<Option<i32>>,
}

pub fn checkpoint_row(
    match_row: &MatchRow,
    seq: i64,
    nonce: &str,
    body: &CheckpointBody,
    at: i64,
) -> Result<MatchCheckpointRow, serde_json::Error> {
    row_for(&match_row.id, &match_row.catalog_version, seq, nonce, body, at)
}

/// #4169: the row that stores any body, stamped alike: this build's rules fingerprint and checkpoint
/// version, and the body's own FNV-1a.
pub(crate) fn row_for<B: Serialize>(
    match_id: &str,
    catalog_version: &str,
    seq: i64,
    nonce: &str,
    body: &B,
    at: i64,
) -> Result<MatchCheckpointRow, serde_json::Error> {
    let body = serde_json::to_string(body)?;
    Ok(MatchCheckpointRow {
        match_id: match_id.to_string(),
        seq,
        nonce: nonce.to_string(),
        catalog_version: catalog_version.to_string(),
        rules: RULES_FINGERPRINT.to_string(),
        checkpoint_version: MATCH_CHECKPOINT_VERSION,
        body_hash: fnv1a32_utf16(&body),
        body,
        at,
    })
}

/// Why a checkpoint was refused, in the order `verify` checks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Version,
    Rules,
    Catalog,
    Seq,
    Nonce,
    Hash,
    Body,
    Shape,
    Edition,
}

impl Refusal {
    pub fn as_str(self) -> &'static str {
        match self {
            Refusal::Version => "version",
            Refusal::Rules => "rules",
            Refusal::Catalog => "catalog",
            Refusal::Seq => "seq",
            Refusal::Nonce => "nonce",
            Refusal::Hash => "hash",
            Refusal::Body => "body",
            Refusal::Shape => "shape",
            Refusal::Edition => "edition",
        }
    }
}

pub fn verify(
    checkpoint: &MatchCheckpointRow,
    match_row: &MatchRow,
    log: &[MatchActionRow],
) -> Result<CheckpointBody, Refusal> {
    let body: CheckpointBody = verify_body(
        checkpoint,
        &match_row.catalog_version,
        row_at(log, checkpoint.seq).map(|row| (row.seq, row.action.nonce.as_str())),
    )?;
    // R10375001: a checkpoint of another edition than its own row's is refused. The setup check
    // already refuses an edition this build does not play; this only compares the row with the body.
    check_edition(&body, match_row)?;
    Ok(body)
}

/// R8433000: every check `verify` makes but the rules build's, for a checkpoint `verify` refused and a
/// whole-log fold that refused a row too. A checkpoint of this build's rules passes it as it passes `verify`.
pub fn verify_other_rules(
    checkpoint: &MatchCheckpointRow,
    match_row: &MatchRow,
    log: &[MatchActionRow],
) -> Result<CheckpointBody, Refusal> {
    let body: CheckpointBody = checked(
        checkpoint,
        &match_row.catalog_version,
        row_at(log, checkpoint.seq).map(|row| (row.seq, row.action.nonce.as_str())),
        false,
    )?;
    check_edition(&body, match_row)?;
    Ok(body)
}

/// R10375001, R10807001: the row's Jlore Jlards edition and level against those inside the body's game state,
/// whole `Option` to `Option`. `None` on both sides passes; `Some` against `None`, either way
/// round, is refused.
fn check_edition(body: &CheckpointBody, match_row: &MatchRow) -> Result<(), Refusal> {
    let held = body
        .state
        .jlards
        .as_ref()
        .map(|jlards| (jlards.edition, jlards.complexity));
    let frozen = match_row.jlards_edition.map(|edition| {
        (
            edition,
            match_row.jlards_complexity.unwrap_or(JLARDS_COMPLEXITY_DEFAULT),
        )
    });
    if held == frozen {
        Ok(())
    } else {
        Err(Refusal::Edition)
    }
}

pub(crate) fn row_at<R>(log: &[R], seq: i64) -> Option<&R> {
    usize::try_from(seq.saturating_sub(1))
        .ok()
        .and_then(|index| log.get(index))
}

/// #4169: every check `verify` makes, for a 1v1's body or a co-op match's: the match is played under
/// `catalog_version`, and `logged` is the seq and nonce of the log row at the checkpoint's place, if any.
pub(crate) fn verify_body<B: Serialize + DeserializeOwned>(
    checkpoint: &MatchCheckpointRow,
    catalog_version: &str,
    logged: Option<(i64, &str)>,
) -> Result<B, Refusal> {
    checked(checkpoint, catalog_version, logged, true)
}

/// `verify_body`'s checks in its order; the rules build's only when `same_rules` (R8433000).
fn checked<B: Serialize + DeserializeOwned>(
    checkpoint: &MatchCheckpointRow,
    catalog_version: &str,
    logged: Option<(i64, &str)>,
    same_rules: bool,
) -> Result<B, Refusal> {
    if checkpoint.checkpoint_version != MATCH_CHECKPOINT_VERSION {
        return Err(Refusal::Version);
    }
    if same_rules && checkpoint.rules != RULES_FINGERPRINT {
        return Err(Refusal::Rules);
    }
    if checkpoint.catalog_version != catalog_version {
        return Err(Refusal::Catalog);
    }
    let (_, nonce) = logged
        .filter(|(seq, _)| *seq == checkpoint.seq)
        .ok_or(Refusal::Seq)?;
    if nonce != checkpoint.nonce {
        return Err(Refusal::Nonce);
    }
    if fnv1a32_utf16(&checkpoint.body) != checkpoint.body_hash {
        return Err(Refusal::Hash);
    }
    let body: B = serde_json::from_str(&checkpoint.body).map_err(|_| Refusal::Body)?;
    if serde_json::to_string(&body).ok().as_deref() != Some(checkpoint.body.as_str()) {
        return Err(Refusal::Shape);
    }
    Ok(body)
}

/// R8433000: the whole fold's refusals, then each of the tail fold's that names another row.
pub fn refusals_of(whole: Vec<FoldError>, tail: Vec<FoldError>) -> Vec<FoldError> {
    let mut refused = whole;
    for error in tail {
        if !refused.iter().any(|seen| seen.nonce == error.nonce) {
            refused.push(error);
        }
    }
    refused
}

/// The log's rows after a checkpoint of `seq`.
pub fn tail_after<R>(log: &[R], seq: i64) -> &[R] {
    &log[usize::try_from(seq).unwrap_or(log.len()).min(log.len())..]
}

pub fn fold_tail(pinned: Pinned, mut state: EngineState, tail: &[MatchActionRow]) -> FoldResult {
    let mut errors = Vec::new();
    for row in tail {
        let result = engine::reduce(pinned, &state, &row.action);
        if let Some(error) = result.error {
            errors.push(FoldError {
                nonce: row.action.nonce.clone(),
                error,
            });
            continue;
        }
        state = result.state;
    }
    FoldResult { state, errors }
}
