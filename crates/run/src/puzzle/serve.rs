//! §17.6, R8354003: the serve check.

use jackioh_engine::catalog::catalog_version;
use jackioh_engine::replay::catalog_for;
use jackioh_engine::wire::ReplayRefusal;
use serde::{Deserialize, Serialize};

use super::{Puzzle, judge};

/// R8354003: whether a stored puzzle may still be served.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum ServeCheck {
    Ok { final_hash: String },
    Retired { reason: ReplayRefusal, detail: String },
}

/// R8354003: `puzzle` judged on its stored solution. `oldest_browser_version` is the oldest catalog version
/// the browser's module carries (R3538002's `PAST_FROM`) and `release_order` every shipped version oldest
/// first (`jackioh_cards::shipped_versions()`), since versions do not order by their names (R1371000).
pub fn revalidate(puzzle: &Puzzle, oldest_browser_version: &str, release_order: &[&str]) -> ServeCheck {
    let retired = |reason: ReplayRefusal, detail: String| ServeCheck::Retired { reason, detail };
    let version = puzzle.catalog_version.as_str();
    if catalog_for(version, catalog_version()).is_err() {
        return retired(
            ReplayRefusal::EarlierPatch,
            format!("this build does not carry catalog version {version}"),
        );
    }
    if version != catalog_version() {
        let at = |name: &str| release_order.iter().position(|shipped| *shipped == name);
        match (at(version), at(oldest_browser_version)) {
            (Some(own), Some(oldest)) if own >= oldest => {}
            _ => {
                return retired(
                    ReplayRefusal::EarlierPatch,
                    format!(
                        "the browser's module carries no catalog version {version} (its oldest is {oldest_browser_version})"
                    ),
                );
            }
        }
    }
    let Some(solution) = &puzzle.solution else {
        return retired(
            ReplayRefusal::RulesChanged,
            "the puzzle keeps no solution".to_string(),
        );
    };
    let verdict = judge(puzzle, &solution.log);
    match (verdict.solved, verdict.final_hash) {
        (true, Some(final_hash)) => ServeCheck::Ok { final_hash },
        _ => retired(
            ReplayRefusal::RulesChanged,
            format!("its solution no longer solves it: {}", verdict.reason),
        ),
    }
}
