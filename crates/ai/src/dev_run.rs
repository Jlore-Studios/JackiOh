//! SPEC §9.11, R378: an internal AI development run: AI-against-AI games played on a build before its patch
//! ships, each filed as a game record (R376) of source "dev", which no live figure counts unless asked, so
//! a patch's pre-release card win rates can be compared with its live games'.
//!
//! A development game is an All Random game (R258) with two AI pilots: both decks are dealt with nothing
//! banned from the game seed and the seat (`${seed}:p1-deck`, `${seed}:p2-deck`), as the server deals a live
//! one, no handicap (R180), at the browser's budget. A card the shadow ban (R186) keeps out of the AI's
//! decks is dealt here too. A run can force one card into one seat's deck (R1284000,
//! `forced_dev_game_config`), for `cargo jackioh stats compare`. Pure and seeded (CLAUDE.md rule 4):
//! `cargo jackioh stats` loops over the games and writes the file.

use jackioh_engine::config::DECK_SIZE;
use jackioh_engine::{
    DEV_RECORD_ID_PREFIX, GameMode, GameRecord, GameSource, PerPlayer, Pilot, PlayerId, RecordBuild, Rng,
};
use serde::{Deserialize, Serialize};

use crate::config::AI_BUDGET;
use crate::deck::{AiDeckOptions, build_ai_deck};
use crate::gate::subject_seat_of;
use crate::match_::{MatchConfig, MatchHooks, MatchSetup, SeatController, play_match};
use crate::swing_turns::summarize_with_swing_turns;
use crate::types::SearchBudget;

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AiDevRun {
    pub games: i32,
    /// The default seed series: game n's seed is `${series}:${n}`.
    pub series: &'static str,
}

pub const AI_DEV_RUN: AiDevRun = AiDevRun {
    games: 200,
    series: "dev",
};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DevRunOptions {
    pub series: String,
    /// R388's version the run tests (the record's patch).
    pub patch: String,
    /// The AI's budget; the browser's (`AI_BUDGET`) by default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget: Option<SearchBudget>,
    /// R1284000: a card dealt to one seat in every game (`forced_dev_game_config`); `None` deals R258's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub force: Option<String>,
    /// R1367000: the git commit the tool was built from, filed as each record's build with this build's AI
    /// generation (`ai_generation`); `None` files no build.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
}

/// `crates/ai/generation.json`, compiled in (CLAUDE.md rule 4).
const GENERATION_JSON: &str = include_str!("../generation.json");

/// R1367000: the AI generation this build holds, which a game record the AI played a seat of files.
pub fn ai_generation() -> Option<i32> {
    serde_json::from_str::<serde_json::Value>(GENERATION_JSON)
        .ok()?
        .get("generation")?
        .as_i64()
        .and_then(|generation| i32::try_from(generation).ok())
}

/// One seat's dealt deck of game `seed`. R258: All Random's deal, `build_ai_deck` with only `banned` banned,
/// as `crates/server` deals it, less the AI's soft gate (R1390): neither deck holds a gated set's card.
fn dev_deck(seed: &str, seat: PlayerId, banned: &[String]) -> Vec<String> {
    build_ai_deck(
        &mut Rng::new(&format!("{seed}:{}-deck", seat.as_str()), 0),
        DECK_SIZE,
        &AiDeckOptions {
            banned: Some(banned.to_vec()),
            ..AiDeckOptions::default()
        },
    )
}

fn dev_match(seed: String, decks: (Vec<String>, Vec<String>), budget: Option<SearchBudget>) -> MatchConfig {
    let budget = budget.unwrap_or(AI_BUDGET);
    MatchConfig {
        seed,
        decks,
        handicaps: None,
        controllers: PerPlayer {
            p1: SeatController::Ai {
                budget: Some(budget),
                skill: None,
            },
            p2: SeatController::Ai {
                budget: Some(budget),
                skill: None,
            },
        },
        max_actions: None,
        setup: MatchSetup::default(),
    }
}

pub fn dev_game_config(n: i32, series: &str, budget: Option<SearchBudget>) -> MatchConfig {
    let seed = format!("{series}:{n}");
    let decks = (
        dev_deck(&seed, PlayerId::P1, &[]),
        dev_deck(&seed, PlayerId::P2, &[]),
    );
    dev_match(seed, decks, budget)
}

/// Game n of a series with `card` in one seat's deck (R1284000). Both decks are R258's deal with `card`
/// banned, so the other seat never holds it; the holder's card at the slot `${seed}:force` picks is
/// replaced by `card`, which the caller resolves to a deckable card (`cargo jackioh stats --force`).
pub fn forced_dev_game_config(n: i32, series: &str, budget: Option<SearchBudget>, card: &str) -> MatchConfig {
    let seed = format!("{series}:{n}");
    let banned = [card.to_string()];
    let mut decks = (
        dev_deck(&seed, PlayerId::P1, &banned),
        dev_deck(&seed, PlayerId::P2, &banned),
    );
    // R1284000: p1 holds the forced card in an odd game, p2 in an even one.
    let held = match subject_seat_of(n) {
        PlayerId::P1 => &mut decks.0,
        PlayerId::P2 => &mut decks.1,
    };
    let slot = Rng::new(&format!("{seed}:force"), 0).int(DECK_SIZE) as usize;
    held[slot] = card.to_string();
    dev_match(seed, decks, budget)
}

/// Game n of the run `options` describes: R258's deal, or R1284000's with `options.force` in one seat.
pub fn dev_run_config(n: i32, options: &DevRunOptions) -> MatchConfig {
    match options.force.as_deref() {
        None => dev_game_config(n, &options.series, options.budget),
        Some(card) => forced_dev_game_config(n, &options.series, options.budget, card),
    }
}

/// R378: a development record's id, `dev:<patch>:<seed>`: the same seeds played for another patch are
/// other records, which `stats:import` adds rather than skipping.
pub fn dev_record_id(patch: &str, seed: &str) -> String {
    format!("{DEV_RECORD_ID_PREFIX}{patch}:{seed}")
}

/// R376, R378: plays game n and files it; `None` when the game did not finish.
pub fn dev_game_record(n: i32, options: &DevRunOptions) -> Option<GameRecord> {
    let config = dev_run_config(n, options);
    let played = play_match(&config, &mut MatchHooks::default());
    played.result?;
    // R4552000: with the turn rows Decisiveness is read off.
    let game = summarize_with_swing_turns(&config.fold_args(played.log))?;
    Some(GameRecord {
        id: dev_record_id(&options.patch, &config.seed),
        source: GameSource::Dev,
        mode: GameMode::Random,
        patch: options.patch.clone(),
        pilots: PerPlayer {
            p1: Pilot::Ai,
            p2: Pilot::Ai,
        },
        game,
        build: RecordBuild::of(
            options.commit.as_deref(),
            ai_generation(),
            &PerPlayer::new(Pilot::Ai, Pilot::Ai),
        ),
        // R6370000: a development run deals from every shipped set.
        format: None,
    })
}
