//! A Duos replay (#936 B24): `(options, log)` folds to the live state and `duos_hash` compares folds. A
//! refused action stops the fold: a Duos log is what a server accepted.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::replay::{canonical, fnv1a32_utf16};
use crate::wire::{DuosAction, DuosCreateOptions};

use super::reduce::{duos_begin, duos_reduce};
use super::state::{DuosState, duos_create_recorded};

/// What a Duos fold starts from: the setup and the accepted actions, in order.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct DuosReplayInput {
    pub options: DuosCreateOptions,
    pub log: Vec<DuosAction>,
}

/// Where a fold got to: state, hash, refused index.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DuosReplayResult {
    pub state: DuosState,
    pub hash: String,
    pub refused_at: Option<usize>,
}

/// FNV-1a over the whole state's canonical JSON, both nonce logs included.
pub fn duos_hash(state: &DuosState) -> String {
    let mut value = match serde_json::to_value(state) {
        Ok(value) => value,
        Err(error) => panic!("duos_hash: a DuosState did not serialize: {error}"),
    };
    if let Some(Value::Array(duels)) = value.get_mut("duels") {
        for duel in duels.iter_mut() {
            // R8517000: causes never move a hash.
            if let Some(Value::Array(entries)) = duel.get_mut("applied") {
                for entry in entries.iter_mut().filter_map(Value::as_object_mut) {
                    entry.remove("causes");
                }
            }
            // R8748000: nor do the readers of a Created card's maker, which only a view reads.
            if let Some(Value::Object(makers)) = duel.get_mut("makers") {
                for maker in makers.values_mut().filter_map(Value::as_object_mut) {
                    maker.remove("readers");
                }
            }
        }
    }
    fnv1a32_utf16(&canonical(&value))
}

/// Create (as already made, R1705003), begin, apply the log until a refusal. Panics as `duos_create` does.
pub fn duos_fold(input: &DuosReplayInput) -> DuosReplayResult {
    duos_fold_from(
        duos_begin(&duos_create_recorded(&input.options)).state,
        &input.log,
        0,
    )
}

/// `duos_fold` resumed from `state` after `skipped` actions (a checkpoint, #4169) over `tail`; `refused_at`
/// counts from the log's start.
pub fn duos_fold_from(mut state: DuosState, tail: &[DuosAction], skipped: usize) -> DuosReplayResult {
    let mut refused_at: Option<usize> = None;
    for (at, action) in tail.iter().enumerate() {
        let result = duos_reduce(&state, action);
        if result.error.is_some() {
            refused_at = Some(skipped + at);
            break;
        }
        state = result.state;
    }
    let hash = duos_hash(&state);
    DuosReplayResult {
        state,
        hash,
        refused_at,
    }
}
