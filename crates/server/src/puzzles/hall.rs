//! SPEC §17.15 (#8366): the Puzzle Hall of Fame's progress: its puzzles stored for the attempts to name
//! (R8366000), what a solve of one counts for (R8366001) and the card backs 10 and 20 of them earn (R8366003).

use std::sync::{Arc, Mutex};

use jackioh_run::puzzle::{HallPuzzle, Puzzle, Tier, band, hall_of_fame};
use jackioh_shared::cosmetics::hall_rewards;
use serde::Serialize;

use super::{PuzzleKind, PuzzleProfile, PuzzleRow, ensure_open, guest_allowed};
use crate::api::http::{ApiResult, Req, lock, ok_of};
use crate::app::{App, now_ms};
use crate::config::HALL_OF_FAME_REWARD_SOLVES;
use crate::db::store::{StoreResult, Tx};
use crate::economy::store::{CosmeticGrant, EconomyReason};

/// The ledger's reference of a card back the Hall of Fame pays.
const GRANT_REFERENCE: &str = "puzzle-hall-of-fame";

/// The puzzles this build carries, and whether this process has stored them.
pub struct Hall {
    puzzles: Mutex<Arc<Vec<HallPuzzle>>>,
    stored: tokio::sync::Mutex<bool>,
}

impl Hall {
    pub(super) fn new() -> Hall {
        Hall {
            puzzles: Mutex::new(Arc::new(hall_of_fame())),
            stored: tokio::sync::Mutex::new(false),
        }
    }

    /// Stands other puzzles in, as a later build carries them.
    pub async fn set_puzzles(&self, puzzles: Vec<HallPuzzle>) {
        *lock(&self.puzzles) = Arc::new(puzzles);
        *self.stored.lock().await = false;
    }

    /// The next read stores them again: an end-to-end reseed wipes the table.
    pub(super) async fn forget_stored(&self) {
        *self.stored.lock().await = false;
    }

    pub(super) fn puzzles(&self) -> Arc<Vec<HallPuzzle>> {
        Arc::clone(&lock(&self.puzzles))
    }
}

/// R8366000: this build's puzzles stored, once a process: the first time each, else what changed since.
pub(super) async fn ensure_stored(app: &App) -> StoreResult<()> {
    let mut stored = app.puzzles.hall.stored.lock().await;
    if *stored {
        return Ok(());
    }
    let mut tx = app.db.begin(None).await?;
    for held in app.puzzles.hall.puzzles().iter() {
        let row = PuzzleRow {
            kind: PuzzleKind::Hall,
            ..PuzzleRow::generated(held.puzzle.clone(), &held.puzzle.id, now_ms())
        };
        tx.puzzles_put_hall(&row).await?;
    }
    tx.commit().await?;
    *stored = true;
    Ok(())
}

/// R8366001: the tier a solve of `puzzle` counts in: a Hall of Fame puzzle's is the band its rating is in.
pub(super) fn counted_tier(puzzle: &Puzzle) -> Tier {
    if puzzle.tier != Tier::HallOfFame {
        return puzzle.tier;
    }
    [Tier::Hard, Tier::Medium]
        .into_iter()
        .find(|tier| puzzle.rating >= band(*tier).0)
        .unwrap_or(Tier::Easy)
}

/// R8366003: grants `profile_id` each card back `solved` has earned that it does not own; answers those.
pub(super) async fn grant(
    tx: &mut Tx<'_>,
    app: &App,
    profile_id: &str,
    solved: i64,
    at: i64,
) -> StoreResult<Vec<String>> {
    let mut granted = Vec::new();
    if !app.economy_live {
        return Ok(granted);
    }
    for back in hall_rewards(solved) {
        let written = tx
            .economy_cosmetics_grant(&CosmeticGrant {
                profile_id: profile_id.to_string(),
                card_id: None,
                cosmetic_id: back.id.clone(),
                delta: 1,
                reason: EconomyReason::Track,
                reference: Some(GRANT_REFERENCE.to_string()),
                dev: false,
                at,
            })
            .await?;
        if written {
            granted.push(back.id.clone());
        }
    }
    Ok(granted)
}

#[derive(Serialize)]
struct HallEntry {
    title: String,
    puzzle: Puzzle,
    solved: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct HallReward {
    cosmetic_id: String,
    /// The puzzles solved that earn it.
    at: i64,
}

/// `GET /api/puzzles/hall`'s answer.
#[derive(Serialize)]
struct HallAnswer {
    puzzles: Vec<HallEntry>,
    solved: i64,
    rewards: Vec<HallReward>,
    /// The card backs this read granted.
    granted: Vec<String>,
}

/// `GET /api/puzzles/hall` (`active or guest`), R8366000: every puzzle in order without its solution, which
/// the caller has solved, and the card backs, one earned before it could be granted granted now (R8366003).
pub async fn get_hall(app: &Arc<App>, req: Req) -> ApiResult {
    ensure_open(app)?;
    ensure_stored(app).await?;
    let puzzles = app.puzzles.hall.puzzles();
    let mut solves = Vec::new();
    let mut solved = 0;
    let mut granted = Vec::new();
    if let Some(caller) = &req.caller {
        let profile_id = &caller.profile.id;
        let now = now_ms();
        let mut tx = app.db.begin(Some(profile_id)).await?;
        solved = tx
            .puzzle_profiles_get(profile_id)
            .await?
            .unwrap_or_else(|| PuzzleProfile::start(profile_id, now))
            .hall_solved;
        solves = tx.puzzle_hall_solves(profile_id).await?;
        granted = grant(&mut tx, app, profile_id, solved, now).await?;
        tx.commit().await?;
        for held in puzzles.iter() {
            // R8356001: the server's clock times the attempt from here.
            app.puzzles.note_served(profile_id, &held.puzzle.id, now);
        }
    } else {
        guest_allowed(&app.puzzles.guest_serves, &req)?;
    }
    ok_of(&HallAnswer {
        puzzles: puzzles
            .iter()
            .map(|held| HallEntry {
                title: held.title.clone(),
                solved: solves.contains(&held.puzzle.id),
                puzzle: Puzzle {
                    solution: None,
                    ..held.puzzle.clone()
                },
            })
            .collect(),
        solved,
        rewards: hall_rewards(
            HALL_OF_FAME_REWARD_SOLVES
                .iter()
                .copied()
                .map(i64::from)
                .max()
                .unwrap_or(0),
        )
        .map(|back| HallReward {
            cosmetic_id: back.id.clone(),
            at: i64::from(back.track_level.unwrap_or(0)),
        })
        .collect(),
        granted,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    use jackioh_engine::catalog::catalog_version;
    use jackioh_engine::puzzle::PuzzlePolicy;
    use jackioh_run::config::PUZZLE_GENERATOR_VERSION;
    use jackioh_run::puzzle::Goal;

    #[test]
    fn r8366001_a_hall_of_fame_solve_counts_in_the_band_its_rating_is_in() {
        jackioh_cards::register_all();
        let rated = |tier, rating| {
            counted_tier(&Puzzle {
                id: "hof-01".to_string(),
                catalog_version: catalog_version().to_string(),
                generator_version: PUZZLE_GENERATOR_VERSION,
                policy_version: PuzzlePolicy::V1,
                tier,
                goal: Goal::Lethal,
                position: serde_json::from_value(serde_json::json!({
                    "seed": "r8366001", "turn": 9, "active": "p1", "p1": {}, "p2": {},
                }))
                .expect("a position"),
                rating,
                solution: None,
            })
        };
        for (rating, tier) in [
            (999, Tier::Easy),
            (1000, Tier::Medium),
            (1599, Tier::Medium),
            (1600, Tier::Hard),
            (3000, Tier::Hard),
        ] {
            assert_eq!(rated(Tier::HallOfFame, rating), tier, "{rating}");
        }
        assert_eq!(
            rated(Tier::Easy, 3000),
            Tier::Easy,
            "a tier's own puzzle keeps its tier"
        );
    }
}
