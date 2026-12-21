//! `cargo jackioh golden check [--file <path> [--seed K]…]`, `cargo jackioh golden record --seeds A..B
//! [--force ids] [--start S] [--format F] --out <path>` and `cargo jackioh golden record --duos --out <path>` (SURFACE §12, §13; part 23).
//!
//! `check` with no `--file` folds the hotseat fixture to `golden::HOTSEAT_HASH`, one short pinned co-op
//! record (`tests/fixtures/duos-golden.json`) to `golden::DUOS_HASH` with no refused action (§13.7), one
//! full-policy pinned co-op record (`tests/fixtures/duos-played-golden.json`) to `DUOS_PLAYED_HASH` (#8559),
//! and one short pinned handicapped, dungeon-fight, endings-channel and dealt, last-boards, Glitch-boards,
//! core, classic, meditative and stinkyscape 1v1 record each to its `*_HASH` (#7646, #7751, #7930, #8559).
//! `check --file <path>` replays a traces file against this build (`replay_game`, §13.3), checking each
//! step's legal actions, hash, both seats' views and events, then the ending and length. A game's first
//! mismatch names the seed, step, hash and action, and writes this build's canonical text to
//! `target/golden-diff/<seed>-<step>-<which>.json`. The fixtures are folded too unless `--seed` picks
//! seeds. The report lists every divergent game, earliest seed first; exit 1 on any.
//!
//! `record` plays golden seeds A..=B (within 1–240; §13.1's decks, seeds and policy streams) into a file.
//! Each `--force` id goes into both decks' first slots, each deck keeping its size; a token is forced
//! through the card whose `refs` name it (§2.6 L3, R279); a token no deck card names, a card only a rule
//! makes (R1857001), a card of an unshipped set (R1420) and an unknown id are refused; a Core card and its
//! Legacy card are forced together (R2511001). The file replays with `check --file` on any build:
//! `classify` records with it and has a parent build replay it. `--core` deals Core cards alone. `--start run|dealt|
//! last-boards|glitch-boards` plays every seed from the fuzz gate's start of that kind and `--format` in a format
//! (R6369000), both built by the gate's own `GameSetup` so their streams are the gate's (#7332). `--endings`
//! plays the channel in the policy's place on its share of seeds (#1572, #8559); `--duos-played` writes the
//! full-policy co-op record. `golden bless` fails, pointing to `record`.

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow, bail};
use clap::Subcommand;
use rayon::prelude::*;
use serde::Serialize;
use serde_json::Value;

use jackioh_cards::{CATALOG, register_all};
use jackioh_engine::replay::fnv1a32_utf16;
use jackioh_engine::rng::Rng;
use jackioh_engine::subsystems::choose_action;
use jackioh_engine::testkit::golden::{
    DUOS_HASH, FORMAT_VERSION, Mismatch, check_hotseat, events_text, hashed_state_text, legal_text,
    replay_game, seed_number, view_texts,
};
use jackioh_engine::{
    Action, ActionBody, CardDef, CreateGameArgs, DeckMark, DuosAction, DuosActionBody, DuosCreateOptions,
    DuosDecks, DuosReplayInput, DuosSeat, Format, GameEvent, GameOverReason, GameState, Handicap,
    LastBoardInput, PLAYER_IDS, PerPlayerOpt, PlayerId, SetName, Winner, begin_game, create_game, deckable,
    duos_fold, hash_state, made_by_a_rule, reduce,
};

use crate::duos_fuzz::record_duos_game;
use crate::fuzz::{
    BoardPools, ENDINGS_SHARE, ENDINGS_TERMINAL_REASONS, GameSetup, SHIPPED_FUZZ_POOL, SHIPPED_HANDICAP_POOL,
    SeedHandicap, StartKind, actor_of, core_board_pools, deal_deck, decks_for_seed_from, endings_action,
    handicap_decks_for_seed_from, handicap_for_seed,
};
use crate::steer::steered_action;

/// The pinned co-op record: `{options, log}` as `replay` reads a co-op game, Core cards alone so a change to
/// another set cannot move it.
const DUOS_FIXTURE: &str = include_str!("../tests/fixtures/duos-golden.json");

/// The pinned handicapped record: `HANDICAP_FIXTURE_SEED` played by `golden record --core`, one line (§13.3).
/// Core decks alone do not hold it still: a pick from a pool that names no set draws from every set (R380), so
/// the seed is one whose record replays identically with every pool rotated, which
/// `every_no_file_fixture_folds_to_its_pinned_hash_with_every_pool_rotated` holds (#7130).
const HANDICAP_FIXTURE: &str = include_str!("../tests/fixtures/handicap-golden.json");

/// The pinned dungeon-fight record: `RUN_START_FIXTURE_SEED` played by `golden record --start run --core`, one
/// line (#7332), a seed whose record replays identically with every pool rotated, as the handicap one does.
const RUN_START_FIXTURE: &str = include_str!("../tests/fixtures/runstart-golden.json");

/// The golden seed `RUN_START_FIXTURE` records.
#[cfg(test)]
const RUN_START_FIXTURE_SEED: u32 = 58;

/// The state hash `RUN_START_FIXTURE` ends on.
pub(crate) const RUN_START_HASH: &str = "8bd8bdd6";

/// The golden seed `HANDICAP_FIXTURE` records: 224 since #7130, whose record replays identically with every
/// pool rotated, where seed 208's moved with the next card to join a pool in any set. Read by the tests.
#[cfg(test)]
const HANDICAP_FIXTURE_SEED: u32 = 224;

/// The state hash `HANDICAP_FIXTURE` ends on. Refresh it on a deliberate change to the fold, with the ruling
/// that moved it, as `DUOS_HASH` is, or with the record of a new `HANDICAP_FIXTURE_SEED`.
pub(crate) const HANDICAP_HASH: &str = "a3eb4b0b";

/// The pinned dealt-seats record: `START_FIXTURE_SEED` played by `golden record --start dealt --core`, one line
/// (#7646). Like the handicap and run-start ones, a seed whose record replays identically with every pool
/// rotated (R380): of seeds 1..=40, only 1 and 37 do, in all four start records.
const DEALT_FIXTURE: &str = include_str!("../tests/fixtures/dealt-golden.json");

/// The pinned last-boards record: `START_FIXTURE_SEED` played by `golden record --start last-boards --core`.
const LAST_BOARDS_FIXTURE: &str = include_str!("../tests/fixtures/lastboards-golden.json");

/// The pinned Glitch-boards record: `START_FIXTURE_SEED` played by `golden record --start glitch-boards --core`.
const GLITCH_BOARDS_FIXTURE: &str = include_str!("../tests/fixtures/glitchboards-golden.json");

/// The pinned Core-format record: `START_FIXTURE_SEED` played by `golden record --format core`, with no
/// `--core`: Core's `Format::row` sets are `[Core]` (R6369000), so the format slice is already Core-only.
const CORE_FIXTURE: &str = include_str!("../tests/fixtures/core-golden.json");

/// The pinned format record: `START_FIXTURE_SEED` played by `golden record --format classic --core`. `--core`
/// keeps the decks to Core cards, so the next Classic card cannot move it, while the record still carries
/// `args.format = classic` (Classic's sets are Core, Classic and Classic+, R6369000).
const CLASSIC_FIXTURE: &str = include_str!("../tests/fixtures/classic-golden.json");

/// The pinned format record: `START_FIXTURE_SEED` played by `golden record --format meditative --core`, as
/// Classic's (#7751).
const MEDITATIVE_FIXTURE: &str = include_str!("../tests/fixtures/meditative-golden.json");

/// The pinned format record: `STINKYSCAPE_FIXTURE_SEED` played by `golden record --format stinkyscape`, with no
/// `--core`: the format holds no Core card (R6369000), so a Stinkyscape card change moves it too (#7751).
const STINKYSCAPE_FIXTURE: &str = include_str!("../tests/fixtures/stinkyscape-golden.json");

/// The golden seed the start records above, `CORE_FIXTURE` and `MEDITATIVE_FIXTURE` share: 1, the shortest
/// of the two seeds (1 and 37) that replay identically with every pool rotated, as
/// `every_no_file_fixture_folds_to_its_pinned_hash_with_every_pool_rotated` holds.
#[cfg(test)]
const START_FIXTURE_SEED: u32 = 1;

/// The golden seed `STINKYSCAPE_FIXTURE` records: 19, found by #7130's method. Of seeds 1..=60, only 19, 37, 43
/// and 48 replay identically with every pool rotated; 43's game has six steps, 19's 43 (50 since #8341).
#[cfg(test)]
const STINKYSCAPE_FIXTURE_SEED: u32 = 19;

/// The state hash `DEALT_FIXTURE` ends on. Refresh it with the record, on a deliberate change to the fold.
pub(crate) const DEALT_HASH: &str = "a6ed2258";

/// The state hash `LAST_BOARDS_FIXTURE` ends on.
pub(crate) const LAST_BOARDS_HASH: &str = "63a497f0";

/// The state hash `GLITCH_BOARDS_FIXTURE` ends on.
pub(crate) const GLITCH_BOARDS_HASH: &str = "f06a77f3";

/// The state hash `CORE_FIXTURE` ends on. Refresh it with the record, on a deliberate change to the fold.
pub(crate) const CORE_HASH: &str = "d4242deb";

/// The state hash `CLASSIC_FIXTURE` ends on.
pub(crate) const CLASSIC_HASH: &str = "bbc33b0e";

/// The state hash `MEDITATIVE_FIXTURE` ends on.
pub(crate) const MEDITATIVE_HASH: &str = "56508b9c";

/// The state hash `STINKYSCAPE_FIXTURE` ends on, re-recorded with #8341.
pub(crate) const STINKYSCAPE_HASH: &str = "dc620d32";

/// The pinned full-policy co-op record: `DUOS_PLAYED_SEED` played by `golden record --duos-played` (#8559).
const DUOS_PLAYED_FIXTURE: &str = include_str!("../tests/fixtures/duos-played-golden.json");

/// The seed `DUOS_PLAYED_FIXTURE` records: 38, the smallest Hard AI-team seed in the gate's range (team B's
/// free passes, its pool health and its seats' handicaps) whose full-policy log plays cards, fires traps and
/// answers prompts, ending by a concession, stable with every pool rotated. Read by `golden record --duos-played`, so not `#[cfg(test)]`.
const DUOS_PLAYED_SEED: u32 = 38;

/// The duos hash `DUOS_PLAYED_FIXTURE` folds to. Refresh it with the record, on a deliberate fold change.
pub(crate) const DUOS_PLAYED_HASH: &str = "ac079830";

/// The pinned endings-channel 1v1 record: `ENDINGS_CHANNEL_SEED` played by
/// `golden record --seeds <seed> --core --endings`, plain with the channel the gate draws (#8559).
const ENDINGS_CHANNEL_FIXTURE: &str = include_str!("../tests/fixtures/endings-channel-golden.json");

/// The seed `ENDINGS_CHANNEL_FIXTURE` records: 26, the smallest seed taking the channel and ending through
/// it, stable with every pool rotated like the fixtures above.
#[cfg(test)]
const ENDINGS_CHANNEL_SEED: u32 = 26;

/// The state hash `ENDINGS_CHANNEL_FIXTURE` ends on. Refresh it with the record, on a deliberate fold change.
pub(crate) const ENDINGS_CHANNEL_HASH: &str = "4299f820";

/// The co-op record's pinned setup, which `golden record --duos` plays: its seed, then a deck for each seat of
/// `DUOS_SEATS`, `core-NNN` from `DUOS_RECORD_FIRST_CARD` on, `DUOS_RECORD_DECK_SIZE` cards a seat, in seat order.
const DUOS_RECORD_SEED: &str = "golden-duos-1";
const DUOS_RECORD_FIRST_CARD: usize = 1;
const DUOS_RECORD_DECK_SIZE: usize = 25;
const DUOS_RECORD_NONCE_PREFIX: &str = "g";
const DUOS_RECORD_PASSED: &str = "c40";

enum DuosStep {
    Mulligan,
    EndTurn,
    Pass(&'static str),
}

/// The pinned script, in log order: the four mulligans, two turns ended, one pass, then turns ended round the table.
const DUOS_RECORD_SCRIPT: [(DuosSeat, DuosStep); 14] = [
    (DuosSeat::A1, DuosStep::Mulligan),
    (DuosSeat::A2, DuosStep::Mulligan),
    (DuosSeat::B1, DuosStep::Mulligan),
    (DuosSeat::B2, DuosStep::Mulligan),
    (DuosSeat::A1, DuosStep::EndTurn),
    (DuosSeat::A2, DuosStep::EndTurn),
    (DuosSeat::B1, DuosStep::Pass(DUOS_RECORD_PASSED)),
    (DuosSeat::B1, DuosStep::EndTurn),
    (DuosSeat::B2, DuosStep::EndTurn),
    (DuosSeat::A1, DuosStep::EndTurn),
    (DuosSeat::A2, DuosStep::EndTurn),
    (DuosSeat::B1, DuosStep::EndTurn),
    (DuosSeat::B2, DuosStep::EndTurn),
    (DuosSeat::A1, DuosStep::EndTurn),
];

/// The pinned co-op record, built from constants alone, never from `DUOS_FIXTURE`.
pub(crate) fn duos_record() -> DuosReplayInput {
    let deck = |seat: usize| -> Vec<String> {
        let first = DUOS_RECORD_FIRST_CARD + seat * DUOS_RECORD_DECK_SIZE;
        (first..first + DUOS_RECORD_DECK_SIZE)
            .map(|n| format!("core-{n:03}"))
            .collect()
    };
    let log = DUOS_RECORD_SCRIPT
        .iter()
        .enumerate()
        .map(|(index, (seat, step))| DuosAction {
            seat: *seat,
            nonce: format!("{DUOS_RECORD_NONCE_PREFIX}{index}"),
            body: match step {
                DuosStep::Mulligan => DuosActionBody::Duel {
                    body: ActionBody::Mulligan { keep: Vec::new() },
                },
                DuosStep::EndTurn => DuosActionBody::Duel {
                    body: ActionBody::EndTurn,
                },
                DuosStep::Pass(id) => DuosActionBody::Pass {
                    instance_id: (*id).to_string(),
                },
            },
        })
        .collect();
    DuosReplayInput {
        options: DuosCreateOptions {
            seed: DUOS_RECORD_SEED.to_string(),
            decks: DuosDecks {
                a1: deck(0),
                a2: deck(1),
                b1: deck(2),
                b2: deck(3),
            },
            ..DuosCreateOptions::default()
        },
        log,
    }
}

const DIFF_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/golden-diff");

/// §13.1: PLAIN_FIRST..=PLAIN_LAST are the plain fuzz's seeds, HANDICAP_* the handicapped fuzz's.
const PLAIN_FIRST: u32 = 1;
const PLAIN_LAST: u32 = 200;

const HANDICAP_FIRST: u32 = 201;
const HANDICAP_LAST: u32 = 240;

/// §13.1: a game is recorded to its end or this many actions.
pub(crate) const STEP_CAP: usize = 3000;

/// Folds a co-op record (`{options, log}`) and compares its `duos_hash` with `pinned`: the hash, or the
/// message naming the seed and, for a refused action, its step and JSON, or for a hash that differs, both
/// hashes. `label` names the fixture in the messages.
pub(crate) fn check_duos_text(label: &str, text: &str, pinned: &str) -> Result<String, String> {
    let game: DuosReplayInput = serde_json::from_str(text)
        .map_err(|error| format!("the {label} fixture is not {{options, log}}: {error}"))?;
    let seed = &game.options.seed;
    let folded = duos_fold(&game);
    if let Some(step) = folded.refused_at {
        let action = serde_json::to_string(&game.log[step]).unwrap_or_default();
        return Err(format!(
            "the {label} fixture refuses an action: seed {seed} step {step} action {action} \
             (the accepted prefix folds to {})",
            folded.hash
        ));
    }
    if folded.hash != pinned {
        return Err(format!(
            "the {label} fixture folds to {}, not {pinned}: seed {seed} step end after {} actions (SURFACE §5.2)",
            folded.hash,
            game.log.len()
        ));
    }
    Ok(folded.hash)
}

/// `DUOS_FIXTURE` folds with no refusal to `DUOS_HASH`. Register the cards first.
fn check_duos() -> Result<String, String> {
    check_duos_text("co-op", DUOS_FIXTURE, DUOS_HASH)
}

/// `DUOS_PLAYED_FIXTURE` folds with no refusal to `DUOS_PLAYED_HASH`. Register the cards first.
fn check_duos_played() -> Result<String, String> {
    check_duos_text("duos-played", DUOS_PLAYED_FIXTURE, DUOS_PLAYED_HASH)
}

/// Replays a handicapped record (one line) and compares the hash its last step ends on with `pinned`: the hash,
/// or the message naming the seed and the mismatch, or both hashes.
pub(crate) fn check_handicap_text(text: &str, pinned: &str) -> Result<String, String> {
    let game: Value = serde_json::from_str(text.trim())
        .map_err(|error| format!("the handicap fixture is not one golden record line: {error}"))?;
    let seed = game["seed"].as_str().unwrap_or("(no seed)").to_string();
    if let Err(mismatch) = replay_game(&seed, &game) {
        return Err(format!("the handicap fixture diverges: {}", mismatch.report()));
    }
    let Some(last) = game["steps"].as_array().and_then(|steps| steps.last()) else {
        return Err(format!("the handicap fixture has no steps: seed {seed}"));
    };
    let folded = last["s"].as_str().unwrap_or_default();
    if folded != pinned {
        return Err(format!(
            "the handicap fixture ends on {folded}, not {pinned}: seed {seed} after {} steps (SURFACE §13.2)",
            game["steps"].as_array().map_or(0, Vec::len)
        ));
    }
    Ok(folded.to_string())
}

fn check_handicap() -> Result<String, String> {
    check_handicap_text(HANDICAP_FIXTURE, HANDICAP_HASH)
}

/// `check_handicap_text` for a dungeon-fight record, which it refuses without the run start's marks and handicaps.
pub(crate) fn check_run_start_text(text: &str, pinned: &str) -> Result<String, String> {
    let game: Value = serde_json::from_str(text.trim())
        .map_err(|error| format!("the run-start fixture is not one golden record line: {error}"))?;
    let seed = game["seed"].as_str().unwrap_or("(no seed)").to_string();
    if !game["args"]["deckMarks"].is_object() || !game["args"]["handicaps"].is_object() {
        return Err(format!(
            "the run-start fixture is not a dungeon fight (no deckMarks and handicaps): seed {seed}"
        ));
    }
    if let Err(mismatch) = replay_game(&seed, &game) {
        return Err(format!("the run-start fixture diverges: {}", mismatch.report()));
    }
    let Some(last) = game["steps"].as_array().and_then(|steps| steps.last()) else {
        return Err(format!("the run-start fixture has no steps: seed {seed}"));
    };
    let folded = last["s"].as_str().unwrap_or_default();
    if folded != pinned {
        return Err(format!(
            "the run-start fixture ends on {folded}, not {pinned}: seed {seed} after {} steps (SURFACE §13.2)",
            game["steps"].as_array().map_or(0, Vec::len)
        ));
    }
    Ok(folded.to_string())
}

fn check_run_start() -> Result<String, String> {
    check_run_start_text(RUN_START_FIXTURE, RUN_START_HASH)
}

/// Replays an endings-channel record (one line) and compares the hash its last step ends on with `pinned`.
/// It refuses a game that did not end through the channel, so a re-record that stops ending by concede,
/// accepted draw, disconnect or match ceiling fails here, not just on its hash (#8559).
pub(crate) fn check_endings_channel_text(text: &str, pinned: &str) -> Result<String, String> {
    let game: Value = serde_json::from_str(text.trim())
        .map_err(|error| format!("the endings-channel fixture is not one golden record line: {error}"))?;
    let seed = game["seed"].as_str().unwrap_or("(no seed)").to_string();
    let reason = game["end"]["reason"].as_str().unwrap_or_default().to_string();
    if !ENDINGS_TERMINAL_REASONS.contains(&reason.as_str()) {
        return Err(format!(
            "the endings-channel fixture did not end through the channel: seed {seed} ended by {reason:?}"
        ));
    }
    if let Err(mismatch) = replay_game(&seed, &game) {
        return Err(format!(
            "the endings-channel fixture diverges: {}",
            mismatch.report()
        ));
    }
    let Some(last) = game["steps"].as_array().and_then(|steps| steps.last()) else {
        return Err(format!("the endings-channel fixture has no steps: seed {seed}"));
    };
    let folded = last["s"].as_str().unwrap_or_default();
    if folded != pinned {
        return Err(format!(
            "the endings-channel fixture ends on {folded}, not {pinned}: seed {seed} after {} steps (SURFACE §13.2)",
            game["steps"].as_array().map_or(0, Vec::len)
        ));
    }
    Ok(folded.to_string())
}

fn check_endings_channel() -> Result<String, String> {
    check_endings_channel_text(ENDINGS_CHANNEL_FIXTURE, ENDINGS_CHANNEL_HASH)
}

/// `check_handicap_text` for a start or format record, which it refuses without every `args` key in `keys`
/// (`dealt`, `lastBoards`, `glitchBoards` or `format`): `label` names the fixture in the messages.
pub(crate) fn check_start_text(
    label: &str,
    text: &str,
    pinned: &str,
    keys: &[&str],
) -> Result<String, String> {
    let game: Value = serde_json::from_str(text.trim())
        .map_err(|error| format!("the {label} fixture is not one golden record line: {error}"))?;
    let seed = game["seed"].as_str().unwrap_or("(no seed)").to_string();
    if let Some(key) = keys.iter().find(|key| game["args"][**key].is_null()) {
        return Err(format!(
            "the {label} fixture is not a {label} game (no {key} in its args): seed {seed}"
        ));
    }
    if let Err(mismatch) = replay_game(&seed, &game) {
        return Err(format!("the {label} fixture diverges: {}", mismatch.report()));
    }
    let Some(last) = game["steps"].as_array().and_then(|steps| steps.last()) else {
        return Err(format!("the {label} fixture has no steps: seed {seed}"));
    };
    let folded = last["s"].as_str().unwrap_or_default();
    if folded != pinned {
        return Err(format!(
            "the {label} fixture ends on {folded}, not {pinned}: seed {seed} after {} steps (SURFACE §13.2)",
            game["steps"].as_array().map_or(0, Vec::len)
        ));
    }
    Ok(folded.to_string())
}

fn check_dealt() -> Result<String, String> {
    check_start_text("dealt", DEALT_FIXTURE, DEALT_HASH, &["dealt"])
}

fn check_last_boards() -> Result<String, String> {
    check_start_text(
        "last-boards",
        LAST_BOARDS_FIXTURE,
        LAST_BOARDS_HASH,
        &["lastBoards"],
    )
}

fn check_glitch_boards() -> Result<String, String> {
    check_start_text(
        "glitch-boards",
        GLITCH_BOARDS_FIXTURE,
        GLITCH_BOARDS_HASH,
        &["glitchBoards"],
    )
}

fn check_core() -> Result<String, String> {
    check_start_text("core", CORE_FIXTURE, CORE_HASH, &["format"])
}

fn check_classic() -> Result<String, String> {
    check_start_text("classic", CLASSIC_FIXTURE, CLASSIC_HASH, &["format"])
}

fn check_meditative() -> Result<String, String> {
    check_start_text("meditative", MEDITATIVE_FIXTURE, MEDITATIVE_HASH, &["format"])
}

fn check_stinkyscape() -> Result<String, String> {
    check_start_text("stinkyscape", STINKYSCAPE_FIXTURE, STINKYSCAPE_HASH, &["format"])
}

/// The start and format fixtures' outcomes, in the order `golden check` prints them.
fn check_start_fixtures() -> [Result<String, String>; 7] {
    [
        check_dealt(),
        check_last_boards(),
        check_glitch_boards(),
        check_core(),
        check_classic(),
        check_meditative(),
        check_stinkyscape(),
    ]
}

/// The label `report_fixture` prints for each of `check_start_fixtures`, in its order.
const START_FIXTURE_LABELS: [&str; 7] = [
    "dealt",
    "last-boards",
    "glitch-boards",
    "core",
    "classic",
    "meditative",
    "stinkyscape",
];

/// Prints one fixture's line (`label: folds to {hash}` or `label: {message}`).
fn report_fixture(label: &str, outcome: &Result<String, String>) {
    match outcome {
        Ok(hash) => println!("{label} fixture: folds to {hash}"),
        Err(message) => println!("{label} fixture: {message}"),
    }
}

/// Prints the start and format fixtures' lines, each under its `START_FIXTURE_LABELS`.
fn report_start_fixtures(starts: &[Result<String, String>; 7]) {
    for (label, outcome) in START_FIXTURE_LABELS.iter().zip(starts) {
        report_fixture(label, outcome);
    }
}

/// The first failed fixture's message, in the order given.
fn first_failure<'a>(fixtures: &[&'a Result<String, String>]) -> Option<&'a str> {
    fixtures
        .iter()
        .find_map(|outcome| outcome.as_ref().err().map(String::as_str))
}

/// `golden check [--file <path> [--seed K]…]`, `golden record --seeds A..B [--force ids] [--start S]
/// [--format F] [--endings] --out <path>`, `golden record --duos --out <path>` and
/// `golden record --duos-played --out <path>`.
#[derive(clap::Args)]
pub struct Args {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Fold the hotseat, co-op, duos-played, handicapped, run-start, endings-channel, dealt, last-boards, Glitch-boards, core, classic, meditative and stinkyscape fixtures; with --file, replay a recorded traces file too; exit 1 on a divergence.
    Check(CheckArgs),
    /// Retired with the 240 committed golden games (#2578).
    #[command(hide = true)]
    Bless(RetiredArgs),
    /// Record golden seeds with cards forced into both decks, into another file.
    Record(RecordArgs),
}

#[derive(clap::Args)]
struct CheckArgs {
    /// The traces to replay, as `golden record` writes them; without it, the hotseat, co-op, duos-played, handicapped, run-start, endings-channel, dealt, last-boards, Glitch-boards, core, classic, meditative and stinkyscape fixtures alone.
    #[arg(long, value_name = "PATH")]
    file: Option<PathBuf>,
    /// Replay only this seed (a record's number, as `golden record --seeds` writes it); repeatable; needs --file.
    #[arg(long = "seed", value_name = "K", requires = "file")]
    seeds: Vec<u32>,
}

/// Whatever `golden bless` is given, taken so every old invocation gets `BLESS_RETIRED`.
#[derive(clap::Args)]
struct RetiredArgs {
    #[arg(trailing_var_arg = true, allow_hyphen_values = true, hide = true)]
    given: Vec<String>,
}

const BLESS_RETIRED: &str = "golden bless is retired with the 240 committed golden games (#2578): \
     record games with `cargo jackioh golden record --seeds A..B [--force ids] --out <path>` and \
     replay them on any build with `cargo jackioh golden check --file <path>`";

#[derive(clap::Args)]
struct RecordArgs {
    /// The golden seeds to play, first..=last (each within 1–240).
    #[arg(long, value_name = "A..B", required_unless_present_any = ["duos", "duos_played"])]
    seeds: Option<String>,
    /// Write the co-op fixture's pinned record (`tests/fixtures/duos-golden.json`).
    #[arg(long, conflicts_with_all = ["seeds", "force", "radiant", "core", "duos_played", "endings"])]
    duos: bool,
    /// Write the full-policy co-op record (`tests/fixtures/duos-played-golden.json`, #8559).
    #[arg(
        long,
        conflicts_with_all = ["seeds", "force", "radiant", "core", "duos", "start", "format", "endings"]
    )]
    duos_played: bool,
    /// Card ids to put into both decks; a token is forced through a card whose `refs` name it (R279).
    #[arg(long, value_name = "IDS", value_delimiter = ',')]
    force: Vec<String>,
    /// Pin the forced cards Radiant in every recorded game (R4850000).
    #[arg(long)]
    radiant: bool,
    /// Deal the decks, and a manufactured board, from Core cards alone.
    #[arg(long)]
    core: bool,
    /// Start every game as the gate's `START` does, not plain: run (a dungeon fight's marks and handicaps),
    /// dealt, last-boards or glitch-boards; its inputs come from the gate's own seed streams (§10.7).
    #[arg(long, value_name = "START", value_parser = parse_start, conflicts_with_all = ["duos", "radiant"])]
    start: Option<StartKind>,
    /// Set every game up in a format (R6369000), its decks dealt from that format's sets: core, classic,
    /// meditative or stinkyscape.
    #[arg(long, value_name = "FORMAT", value_parser = parse_format, conflicts_with = "duos")]
    format: Option<Format>,
    /// Play the endings channel in the policy's place on its share of seeds (#1572, #8559).
    #[arg(long, conflicts_with_all = ["duos", "duos_played"])]
    endings: bool,
    /// The file to write.
    #[arg(long, value_name = "PATH")]
    out: PathBuf,
}

/// The starts `--start` names, by `StartKind::as_str`.
const RECORD_STARTS: [StartKind; 4] = [
    StartKind::Run,
    StartKind::Dealt,
    StartKind::LastBoards,
    StartKind::GlitchBoards,
];

fn parse_start(text: &str) -> Result<StartKind, String> {
    RECORD_STARTS
        .into_iter()
        .find(|kind| kind.as_str() == text)
        .ok_or_else(|| {
            let choices: Vec<&str> = RECORD_STARTS.iter().map(|kind| kind.as_str()).collect();
            format!("{text:?} is not a start; choose one of {}", choices.join(", "))
        })
}

fn parse_format(text: &str) -> Result<Format, String> {
    Format::ALL
        .iter()
        .copied()
        .find(|format| format.as_str() == text)
        .ok_or_else(|| {
            let choices: Vec<&str> = Format::ALL.iter().map(|format| format.as_str()).collect();
            format!("{text:?} is not a format; choose one of {}", choices.join(", "))
        })
}

pub fn run(args: Args) -> Result<()> {
    register_all();
    match args.command {
        Command::Check(check) => run_check(&check),
        Command::Bless(_) => bail!("{BLESS_RETIRED}"),
        Command::Record(record) => run_record(&record),
    }
}

/// R1365000, §13.2: this build's canonical text for one comparison of a recorded game, with its state: `s`,
/// `v-p1`, `v-p2`, `e` after `step` (a number or `begin`), `l` before it; `None` for `refused`, `line`,
/// `end`. `classify` holds it against the parent's side to name the cards a divergence touches.
pub(crate) fn text_at(game: &Value, step: &str, which: &str) -> Result<Option<(String, GameState)>> {
    let args: CreateGameArgs =
        serde_json::from_value(game["args"].clone()).context("a recorded game's createGame options")?;
    let begun = begin_game(&create_game(&args));
    if let Some(error) = begun.error {
        bail!("the recorded game does not begin: {error}");
    }
    let (mut state, mut events) = (begun.state, begun.events);
    if step != "begin" {
        let n: usize = step
            .parse()
            .with_context(|| format!("step {step} is not a step number"))?;
        let steps = game["steps"]
            .as_array()
            .context("a recorded game with no steps")?;
        for (k, line) in steps.iter().enumerate().take(n + 1) {
            let action: Action = serde_json::from_value(line["a"].clone()).context("a recorded action")?;
            if k == n && which == "l" {
                return Ok(Some((legal_text(&state, action.player_id), state)));
            }
            let result = reduce(&state, &action);
            if let Some(error) = result.error {
                bail!("step {k} of the recorded game is refused: {error}");
            }
            (state, events) = (result.state, result.events);
        }
    }
    let text = match which {
        "s" => hashed_state_text(&state),
        "v-p1" | "v-p2" => {
            let [p1, p2] = view_texts(&state);
            if which == "v-p1" { p1 } else { p2 }
        }
        "e" => events_text(&events),
        _ => return Ok(None),
    };
    Ok(Some((text, state)))
}

fn write_diff(mismatch: &mut Mismatch) {
    let Some(text) = &mismatch.text else {
        return;
    };
    let dir = Path::new(DIFF_DIR);
    let path = dir.join(mismatch.diff_file());
    let written = match fs::create_dir_all(dir).and_then(|()| fs::write(&path, format!("{text}\n"))) {
        Ok(()) => path.display().to_string(),
        Err(error) => format!("(could not write {}: {error})", path.display()),
    };
    mismatch.diff = Some(written);
}

type Replayed = Result<usize, Box<Mismatch>>;

/// What replays one stalled record alone: its `--seed` when the line names a numeric one, else the whole file
/// and the line to look for (never an invented seed).
fn check_reproduce(file: &Path, (index, line): (usize, &str)) -> String {
    let seed = serde_json::from_str::<Value>(line)
        .ok()
        .and_then(|game| game["seed"].as_str().and_then(seed_number));
    match seed {
        Some(k) => format!("cargo jackioh golden check --file {} --seed {k}", file.display()),
        None => format!(
            "cargo jackioh golden check --file {} (line {})",
            file.display(),
            index + 1
        ),
    }
}

fn run_check(args: &CheckArgs) -> Result<()> {
    let Some(file) = &args.file else {
        let (hotseat, duos, duos_played, handicap, run_start, endings_channel) = (
            check_hotseat(),
            check_duos(),
            check_duos_played(),
            check_handicap(),
            check_run_start(),
            check_endings_channel(),
        );
        report_fixture("hotseat", &hotseat);
        report_fixture("duos", &duos);
        report_fixture("duos-played", &duos_played);
        report_fixture("handicap", &handicap);
        report_fixture("run-start", &run_start);
        report_fixture("endings-channel", &endings_channel);
        let starts = check_start_fixtures();
        report_start_fixtures(&starts);
        let all = [
            &hotseat,
            &duos,
            &duos_played,
            &handicap,
            &run_start,
            &endings_channel,
        ]
        .into_iter()
        .chain(&starts)
        .collect::<Vec<_>>();
        return match first_failure(&all) {
            Some(message) => bail!("{message}"),
            None => Ok(()),
        };
    };
    let text = fs::read_to_string(file).with_context(|| format!("reading {}", file.display()))?;
    let lines: Vec<(usize, &str)> = text
        .lines()
        .enumerate()
        .filter(|(_, line)| !line.trim().is_empty())
        .collect();

    // Indices into `lines`.
    let replayed = u32::try_from(lines.len()).context("more golden records than a u32 counts")?;
    let owned: Vec<(usize, String)> = lines
        .iter()
        .map(|(index, line)| (*index, (*line).to_string()))
        .collect();
    let owned_seeds = args.seeds.clone();
    let outcomes: Vec<Option<(String, Replayed)>> = crate::seed_watch::watched(
        "golden check",
        0,
        replayed,
        |at| check_reproduce(file, lines[at as usize]),
        move |at| {
            let (index, line) = &owned[at as usize];
            let game: Value = match serde_json::from_str(line) {
                Ok(game) => game,
                Err(error) => {
                    let seed = format!("line-{}", index + 1);
                    let outcome = Err(Box::new(Mismatch {
                        seed: seed.clone(),
                        step: "begin".into(),
                        which: "line",
                        expected: "a JSON line".into(),
                        actual: error.to_string(),
                        action: None,
                        text: None,
                        diff: None,
                    }));
                    return Some((seed, outcome));
                }
            };
            let seed = game["seed"]
                .as_str()
                .map(str::to_string)
                .unwrap_or_else(|| format!("line-{}", index + 1));
            if !owned_seeds.is_empty() && !seed_number(&seed).is_some_and(|k| owned_seeds.contains(&k)) {
                return None;
            }
            let outcome = replay_game(&seed, &game).map_err(|mut mismatch| {
                write_diff(&mut mismatch);
                mismatch
            });
            Some((seed, outcome))
        },
    )
    .into_complete_or_exit();

    let mut games = 0usize;
    let mut steps = 0usize;
    let mut failures: Vec<Box<Mismatch>> = Vec::new();
    for (_, outcome) in outcomes.into_iter().flatten() {
        games += 1;
        match outcome {
            Ok(n) => steps += n,
            Err(mismatch) => failures.push(mismatch),
        }
    }
    if games == 0 {
        bail!(
            "no golden game in {} matches --seed {:?}",
            file.display(),
            args.seeds
        );
    }

    for failure in &failures {
        println!("{}", failure.report());
    }
    let fixtures = args.seeds.is_empty().then(|| {
        (
            check_hotseat(),
            check_duos(),
            check_duos_played(),
            check_handicap(),
            check_run_start(),
            check_endings_channel(),
            check_start_fixtures(),
        )
    });
    if let Some((hotseat, duos, duos_played, handicap, run_start, endings_channel, starts)) = &fixtures {
        report_fixture("hotseat", hotseat);
        report_fixture("duos", duos);
        report_fixture("duos-played", duos_played);
        report_fixture("handicap", handicap);
        report_fixture("run-start", run_start);
        report_fixture("endings-channel", endings_channel);
        report_start_fixtures(starts);
    }
    println!(
        "golden check: {} of {games} games replayed identically ({steps} steps), {} diverged",
        games - failures.len(),
        failures.len()
    );

    if !failures.is_empty() {
        bail!(
            "{} of {games} golden games diverged from their recorded trace",
            failures.len()
        );
    }
    if let Some((hotseat, duos, duos_played, handicap, run_start, endings_channel, starts)) = &fixtures
        && let Some(message) = first_failure(
            &[hotseat, duos, duos_played, handicap, run_start, endings_channel]
                .into_iter()
                .chain(starts)
                .collect::<Vec<_>>(),
        )
    {
        bail!("{message}");
    }
    Ok(())
}

#[derive(Debug)]
pub(crate) struct GameSpec {
    pub(crate) seed: String,
    pub(crate) decks: (Vec<String>, Vec<String>),
    /// R180, R187: the handicapped seat's handicap.
    pub(crate) handicaps: Option<PerPlayerOpt<Handicap>>,
    pub(crate) deck_marks: Option<PerPlayerOpt<Vec<DeckMark>>>,
    pub(crate) dealt: Option<Vec<PlayerId>>,
    pub(crate) last_boards: Option<LastBoardInput>,
    pub(crate) glitch_boards: Option<LastBoardInput>,
    pub(crate) format: Option<Format>,
    /// The policy's stream (§10.7), apart from the game rng.
    pub(crate) policy: String,
    /// R265: picks which seat answers first while both mulligans are open.
    pub(crate) order: String,
    /// The endings channel's steps stream when `--endings` draws the channel (#1572, #8559); `None` plays
    /// the policy alone, as before. Never recorded into the line's args.
    pub(crate) endings: Option<String>,
}

/// The channel's steps stream for golden seed `k` when `endings` asks for the gate's draw, `None` keeping
/// the old record: the policy alone.
fn endings_steps_for(k: u32, endings: bool) -> Option<String> {
    if !endings {
        return None;
    }
    let handicapped = (HANDICAP_FIRST..=HANDICAP_LAST).contains(&k);
    let wave = if handicapped { "handicap-" } else { "" };
    let takes = Rng::new(&format!("jackioh-fuzz-{wave}endings-{k}"), 0).chance(ENDINGS_SHARE);
    takes.then(|| format!("jackioh-fuzz-{wave}endings-steps-{k}"))
}

/// §13.1: seed k's game, dealt as the fuzz file that owns k deals it, from the shipped sets alone (R1420).
pub(crate) fn spec_for_seed(k: u32) -> Result<GameSpec> {
    spec_for_seed_from(k, &SHIPPED_FUZZ_POOL, &SHIPPED_HANDICAP_POOL)
}

fn spec_for_seed_from(k: u32, fuzz_pool: &[String], handicap_pool: &[String]) -> Result<GameSpec> {
    if (HANDICAP_FIRST..=HANDICAP_LAST).contains(&k) {
        let SeedHandicap { seat, handicap, .. } = handicap_for_seed(k);
        let mut handicaps = PerPlayerOpt::default();
        *handicaps.slot(seat) = Some(handicap);
        return Ok(GameSpec {
            seed: format!("jackioh-fuzz-handicap-{k}"),
            decks: handicap_decks_for_seed_from(k, seat, &handicap, handicap_pool),
            handicaps: Some(handicaps),
            deck_marks: None,
            dealt: None,
            last_boards: None,
            glitch_boards: None,
            format: None,
            policy: format!("jackioh-fuzz-handicap-policy-{k}"),
            order: format!("jackioh-fuzz-handicap-policy-order-{k}"),
            endings: None,
        });
    }
    if (PLAIN_FIRST..=PLAIN_LAST).contains(&k) {
        return Ok(GameSpec {
            seed: format!("jackioh-fuzz-{k}"),
            decks: decks_for_seed_from(k, fuzz_pool),
            handicaps: None,
            deck_marks: None,
            dealt: None,
            last_boards: None,
            glitch_boards: None,
            format: None,
            policy: format!("jackioh-fuzz-policy-{k}"),
            order: format!("jackioh-fuzz-policy-order-{k}"),
            endings: None,
        });
    }
    bail!("{}", not_a_golden_seed(k))
}

fn not_a_golden_seed(k: u32) -> String {
    format!(
        "seed {k} is not a golden seed: {PLAIN_FIRST}–{PLAIN_LAST} are fuzz.test.ts's games and \
         {HANDICAP_FIRST}–{HANDICAP_LAST} fuzz-handicap.test.ts's (SURFACE §13.1)"
    )
}

/// What `--start` and `--format` set a game up with (#7332): the gate's start kind, forced, and a format.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Start {
    pub(crate) kind: StartKind,
    pub(crate) format: Option<Format>,
}

impl Start {
    pub(crate) fn is_plain(self) -> bool {
        self.kind == StartKind::Plain && self.format.is_none()
    }
}

/// Seed k's game set up as `start` says, from the gate's own `GameSetup` and the given (shipped, R1420) pools;
/// `forced` is how many cards `--force` puts first, which a Run start sizes its decks to keep whole. A plain
/// start in no format is `spec_for_seed_from`'s game exactly.
pub(crate) fn spec_for_start_from(
    k: u32,
    start: Start,
    forced: usize,
    fuzz_pool: &[String],
    handicap_pool: &[String],
) -> Result<GameSpec> {
    spec_for_start_with(k, start, forced, (fuzz_pool, handicap_pool), None)
}

/// `spec_for_start_from`, boards dealt from `boards` when given.
fn spec_for_start_with(
    k: u32,
    start: Start,
    forced: usize,
    pools: (&[String], &[String]),
    boards: Option<BoardPools>,
) -> Result<GameSpec> {
    let (fuzz_pool, handicap_pool) = pools;
    let plain = spec_for_seed_from(k, fuzz_pool, handicap_pool)?;
    if start.is_plain() {
        return Ok(plain);
    }
    let handicapped = (HANDICAP_FIRST..=HANDICAP_LAST).contains(&k);
    let setup = GameSetup::pinned(k, handicapped, start.kind, start.format);
    let decks = setup.decks_from(forced, (fuzz_pool, handicap_pool));
    if decks.0.is_empty() || decks.1.is_empty() {
        bail!(
            "{}: no card to deal a deck from: the format holds none of the pool's sets",
            plain.seed
        );
    }
    let options = match boards {
        Some(boards) => setup.create_options_from(decks, boards),
        None => setup.create_options(decks),
    };
    Ok(GameSpec {
        seed: options.seed,
        decks: options.decks,
        handicaps: options.handicaps,
        deck_marks: options.deck_marks,
        dealt: options.dealt,
        last_boards: options.last_boards,
        glitch_boards: options.glitch_boards,
        format: options.format,
        policy: plain.policy,
        order: plain.order,
        endings: None,
    })
}

#[derive(Serialize)]
struct GameLine {
    v: u32,
    seed: String,
    args: LineArgs,
    begin: Hashes,
    steps: Vec<StepLine>,
    end: Ending,
}

#[derive(Serialize)]
struct LineArgs {
    seed: String,
    decks: (Vec<String>, Vec<String>),
    handicaps: Option<PerPlayerOpt<Handicap>>,
    /// R4850000: `deckMarks`; absent for a plain game.
    #[serde(rename = "deckMarks", skip_serializing_if = "Option::is_none")]
    deck_marks: Option<PerPlayerOpt<Vec<DeckMark>>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    dealt: Option<Vec<PlayerId>>,
    #[serde(rename = "lastBoards", skip_serializing_if = "Option::is_none")]
    last_boards: Option<LastBoardInput>,
    #[serde(rename = "glitchBoards", skip_serializing_if = "Option::is_none")]
    glitch_boards: Option<LastBoardInput>,
    #[serde(skip_serializing_if = "Option::is_none")]
    format: Option<Format>,
}

#[derive(Serialize)]
struct Hashes {
    s: String,
    v: (String, String),
    e: String,
}

#[derive(Serialize)]
struct StepLine {
    a: Action,
    l: String,
    s: String,
    v: (String, String),
    e: String,
}

#[derive(Serialize)]
struct Ending {
    winner: Option<Winner>,
    reason: Option<GameOverReason>,
    steps: usize,
}

fn hashes_of(state: &GameState, events: &[GameEvent]) -> Hashes {
    let [p1, p2] = view_texts(state);
    Hashes {
        s: hash_state(state),
        v: (fnv1a32_utf16(&p1), fnv1a32_utf16(&p2)),
        e: fnv1a32_utf16(&events_text(events)),
    }
}

fn record_game(spec: GameSpec, steer: &[String]) -> Result<GameLine> {
    let args = CreateGameArgs {
        seed: spec.seed.clone(),
        decks: spec.decks.clone(),
        handicaps: spec.handicaps.clone(),
        deck_marks: spec.deck_marks.clone(),
        dealt: spec.dealt.clone(),
        last_boards: spec.last_boards.clone(),
        glitch_boards: spec.glitch_boards.clone(),
        format: spec.format,
        ..CreateGameArgs::default()
    };
    let begun = begin_game(&create_game(&args));
    if let Some(error) = begun.error {
        bail!("{}: beginGame refused: {error}", spec.seed);
    }
    let mut state = begun.state;
    let begin = hashes_of(&state, &begun.events);

    let mut policy = Rng::new(&spec.policy, 0);
    let mut order = Rng::new(&spec.order, 0);
    let mut endings = spec.endings.as_deref().map(|stream| Rng::new(stream, 0));
    let mut steps: Vec<StepLine> = Vec::new();

    while state.result.is_none() && steps.len() < STEP_CAP {
        let n = steps.len();
        let player = actor_of(&state, &mut order);
        // The channel acts in the policy's place, from its own stream, so a game drawing no channel
        // plays exactly as before (#1572, #8559).
        let sent = endings
            .as_mut()
            .and_then(|rng| endings_action(&state, player, rng));
        let (player, chosen) = match sent {
            Some((seat, body)) => (seat, body),
            None => {
                let chosen = steered_action(&state, player, steer)
                    .or_else(|| choose_action(&state, player, &mut policy))
                    .ok_or_else(|| {
                    anyhow!(
                        "{} step {n}: no legal action for {player} while the game is live (turn {}): R82 auto-ends \
                         a turn with nothing left to do, so this is a stall",
                        spec.seed,
                        state.turn
                    )
                })?;
                (player, chosen)
            }
        };
        let l = fnv1a32_utf16(&legal_text(&state, player));
        let action = Action::new(chosen, player, format!("golden-{n}"));
        let result = reduce(&state, &action);
        if let Some(error) = result.error {
            bail!(
                "{} step {n}: legalActions offered \"{}\" but reduce refused it: {error}",
                spec.seed,
                action.action_type()
            );
        }
        state = result.state;
        let Hashes { s, v, e } = hashes_of(&state, &result.events);
        steps.push(StepLine {
            a: action,
            l,
            s,
            v,
            e,
        });
    }

    Ok(GameLine {
        v: FORMAT_VERSION,
        seed: spec.seed.clone(),
        args: LineArgs {
            seed: spec.seed,
            decks: spec.decks,
            handicaps: spec.handicaps,
            deck_marks: spec.deck_marks,
            dealt: spec.dealt,
            last_boards: spec.last_boards,
            glitch_boards: spec.glitch_boards,
            format: spec.format,
        },
        begin,
        end: Ending {
            winner: state.result.as_ref().map(|result| result.winner),
            reason: state.result.as_ref().map(|result| result.reason),
            steps: steps.len(),
        },
        steps,
    })
}

fn parse_seed_range(text: &str) -> Result<Vec<u32>> {
    let bad = || anyhow!("--seeds takes first..last, two numbers with \"..\" between them, not {text:?}");
    let (first, last) = text.split_once("..").ok_or_else(bad)?;
    let first: u32 = first.trim().parse().map_err(|_| bad())?;
    let last: u32 = last.trim().parse().map_err(|_| bad())?;
    if first > last {
        bail!("--seeds {text}: {first} is after {last}");
    }
    Ok((first..=last).collect())
}

/// Why `carrier_or_refusal` puts no card in a deck.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// A token no deckable card's `refs` name (R279).
    NoCarrier,
    /// A card only a rule makes (R674, R1857001): the Dormant Starship.
    RuleMade,
    /// A card of a set that has not shipped (R1420).
    NotShipped(SetName),
}

impl Refusal {
    /// The refusal's text on a summary line.
    pub(crate) fn reason(self) -> &'static str {
        match self {
            Refusal::NoCarrier => "token no deckable card names, R279",
            Refusal::RuleMade => "rule-made, R1857001",
            Refusal::NotShipped(_) => "set not shipped, R1420",
        }
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refusal::NoCarrier => write!(
                f,
                "no deckable card's refs name this token (R279: it comes from a pool \
                 or a rule); force the card that makes it"
            ),
            Refusal::RuleMade => write!(f, "a card only a rule makes, in no deck (R674, R1857001)"),
            Refusal::NotShipped(set) => write!(f, "{set:?} has not shipped (R1420)"),
        }
    }
}

/// What forcing a card into a deck puts there: the card, or for a token its carrier (R279); a card only a
/// rule makes (R674, R1857001) and an unshipped set's card (R1420) are refused.
pub(crate) fn carrier_or_refusal(id: &str, def: &CardDef) -> Result<String, Refusal> {
    if def.is_token() {
        CATALOG
            .iter()
            .filter(|(_, carrier)| {
                deckable(carrier)
                    && carrier
                        .refs
                        .as_ref()
                        .is_some_and(|refs| refs.iter().any(|named| named == id))
            })
            .map(|(carrier_id, _)| carrier_id)
            .min()
            .cloned()
            .ok_or(Refusal::NoCarrier)
    } else if made_by_a_rule(def) {
        Err(Refusal::RuleMade)
    } else if deckable(def) {
        Ok(id.to_string())
    } else {
        Err(Refusal::NotShipped(def.set))
    }
}

/// `carrier_or_refusal` with the refusal as an error naming the id.
pub(crate) fn carrier_of(id: &str, def: &CardDef) -> Result<String> {
    carrier_or_refusal(id, def).map_err(|refusal| anyhow!("{id}: {refusal}"))
}

pub(crate) fn resolve_forced(id: &str) -> Result<String> {
    let def = CATALOG
        .get(id)
        .ok_or_else(|| anyhow!("{id}: not in the catalog"))?;
    carrier_of(id, def)
}

pub(crate) fn resolve_force(ids: &[String]) -> Result<Vec<String>> {
    let mut forced: Vec<String> = Vec::new();
    for id in ids {
        let resolved = resolve_forced(id)?;
        if forced.contains(&resolved) {
            continue;
        }
        forced.push(resolved);
    }
    Ok(forced)
}

/// `deck` with `forced` in its first slots and its own cards after: same size, no card twice
/// (`fuzz::deal_deck`, #2387). No rng.
pub(crate) fn force_into(deck: &[String], forced: &[String]) -> Vec<String> {
    deal_deck(&mut forced.iter().chain(deck).cloned(), deck.len())
}

/// R4850000: both seats' marks pinning the first `count` deck indices Radiant (the forced slots).
fn radiant_marks(count: usize) -> Option<PerPlayerOpt<Vec<DeckMark>>> {
    if count == 0 {
        return None;
    }
    let mut marks = PerPlayerOpt::default();
    for player in PLAYER_IDS {
        *marks.slot(player) = Some(
            (0..count)
                .map(|index| DeckMark {
                    index,
                    radiant: true,
                    upgrades: 0,
                })
                .collect(),
        );
    }
    Some(marks)
}

fn core_only(pool: &[String]) -> Vec<String> {
    pool.iter()
        .filter(|id| {
            CATALOG
                .get(id.as_str())
                .is_some_and(|def| def.set == SetName::Core)
        })
        .cloned()
        .collect()
}

/// `--core`'s deck pools, then board pools.
type CorePools = ((Vec<String>, Vec<String>), (Vec<String>, Vec<String>));

fn record_forced(
    k: u32,
    forced: &[String],
    steer: &[String],
    setup: RecordSetup,
    pools: Option<&CorePools>,
) -> Result<GameLine> {
    let mut spec = match pools {
        Some(((fuzz, handicap), (board, fusable))) => spec_for_start_with(
            k,
            setup.start,
            forced.len(),
            (fuzz, handicap),
            Some((board, fusable)),
        )?,
        None => spec_for_start_from(
            k,
            setup.start,
            forced.len(),
            &SHIPPED_FUZZ_POOL,
            &SHIPPED_HANDICAP_POOL,
        )?,
    };
    spec.endings = endings_steps_for(k, setup.endings);
    for deck in [&mut spec.decks.0, &mut spec.decks.1] {
        if forced.len() > deck.len() {
            bail!(
                "{}: {} forced cards do not fit a deck of {}",
                spec.seed,
                forced.len(),
                deck.len()
            );
        }
        *deck = force_into(deck, forced);
    }
    if setup.radiant {
        spec.deck_marks = radiant_marks(forced.len());
    }
    record_game(spec, steer)
}

pub(crate) struct Recorded {
    pub games: usize,
    pub steps: usize,
    pub forced: Vec<String>,
}

/// Plays each of `seeds` with `force` in both decks and writes the lines, in seed order, to `out`. A
/// non-empty `steer` (subject first, R3935001) plays those cards as `steer.rs` says; they are forced too.
pub(crate) fn record_seeds(
    seeds: &[u32],
    force: &[String],
    steer: &[String],
    radiant: bool,
    out: &Path,
) -> Result<Recorded> {
    let setup = RecordSetup {
        radiant,
        core: false,
        start: Start::default(),
        endings: false,
    };
    record_seeds_with(seeds, force, steer, setup, out)
}

/// `record_seeds` dealing from Core cards alone when `core`, set up as `start` says (#7332), and playing
/// the endings channel when `endings` draws it (#8559).
pub(crate) fn record_seeds_with(
    seeds: &[u32],
    force: &[String],
    steer: &[String],
    setup: RecordSetup,
    out: &Path,
) -> Result<Recorded> {
    if setup.radiant && setup.start.kind != StartKind::Plain {
        bail!("--radiant pins marks a --start game draws for itself; use one of them (R4850000)");
    }
    let forced = resolve_force(force)?;
    let pools: Option<CorePools> = setup.core.then(|| {
        (
            (core_only(&SHIPPED_FUZZ_POOL), core_only(&SHIPPED_HANDICAP_POOL)),
            core_board_pools(),
        )
    });
    let games: Vec<GameLine> = seeds
        .par_iter()
        .map(|&k| record_forced(k, &forced, steer, setup, pools.as_ref()))
        .collect::<Result<Vec<_>>>()?;
    let steps: usize = games.iter().map(|game| game.steps.len()).sum();

    let mut text = String::new();
    for game in &games {
        text.push_str(&serde_json::to_string(game)?);
        text.push('\n');
    }
    fs::write(out, text).with_context(|| format!("writing {}", out.display()))?;
    Ok(Recorded {
        games: games.len(),
        steps,
        forced,
    })
}

/// `golden record --duos`: folds the pinned co-op record, refusing to write one a fold refuses, and writes it as
/// one line. A hash other than `DUOS_HASH` is not an error: after a deliberate rule change it is the point, and
/// `DUOS_HASH` is refreshed with the ruling that moved it.
fn run_record_duos(out: &Path) -> Result<()> {
    let record = duos_record();
    let folded = duos_fold(&record);
    if let Some(step) = folded.refused_at {
        let action = serde_json::to_string(&record.log[step]).unwrap_or_default();
        bail!("the pinned co-op record refuses an action: step {step} action {action}; nothing written");
    }
    let mut text = serde_json::to_string(&record).context("serializing the co-op record")?;
    text.push('\n');
    fs::write(out, text).with_context(|| format!("writing {}", out.display()))?;
    println!(
        "golden record: wrote a co-op record ({} actions, folds to {}) to {}",
        record.log.len(),
        folded.hash,
        out.display()
    );
    if folded.hash != DUOS_HASH {
        println!("note: DUOS_HASH is {DUOS_HASH}; refresh it in the testkit if this change is deliberate");
    }
    Ok(())
}

/// One `record --seeds` game's setup: the 1v1 flags beyond the seeds and the forced cards.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RecordSetup {
    pub(crate) radiant: bool,
    pub(crate) core: bool,
    pub(crate) start: Start,
    pub(crate) endings: bool,
}

/// `golden record --duos-played`: folds the full-policy co-op record for the pinned seed and writes it
/// as one line, refusing one a fold refuses. A hash other than `DUOS_PLAYED_HASH` is not an error: after a
/// deliberate rule change it is the point.
fn run_record_duos_played(out: &Path) -> Result<()> {
    let record = record_duos_game(DUOS_PLAYED_SEED)?;
    let folded = duos_fold(&record);
    if let Some(step) = folded.refused_at {
        let action = serde_json::to_string(&record.log[step]).unwrap_or_default();
        bail!("the full-policy co-op record refuses an action: step {step} action {action}; nothing written");
    }
    let mut text = serde_json::to_string(&record).context("serializing the co-op record")?;
    text.push('\n');
    fs::write(out, text).with_context(|| format!("writing {}", out.display()))?;
    println!(
        "golden record: wrote a full-policy co-op record of seed {} ({} actions, folds to {}) to {}",
        record.options.seed,
        record.log.len(),
        folded.hash,
        out.display()
    );
    if folded.hash != DUOS_PLAYED_HASH {
        println!(
            "note: DUOS_PLAYED_HASH is {DUOS_PLAYED_HASH}; refresh it in golden.rs if this change is deliberate"
        );
    }
    Ok(())
}

fn run_record(args: &RecordArgs) -> Result<()> {
    if args.duos {
        return run_record_duos(&args.out);
    }
    if args.duos_played {
        return run_record_duos_played(&args.out);
    }
    let range = args
        .seeds
        .as_deref()
        .context("golden record needs --seeds A..B, --duos or --duos-played")?;
    let seeds = parse_seed_range(range)?;
    let start = Start {
        kind: args.start.unwrap_or_default(),
        format: args.format,
    };
    let setup = RecordSetup {
        radiant: args.radiant,
        core: args.core,
        start,
        endings: args.endings,
    };
    let recorded = record_seeds_with(&seeds, &args.force, &[], setup, &args.out)?;
    let forced = if recorded.forced.is_empty() {
        "none".to_string()
    } else {
        recorded.forced.join(", ")
    };
    println!(
        "golden record: wrote {} games ({} steps) to {}, forced: {forced}",
        recorded.games,
        recorded.steps,
        args.out.display()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|id| id.to_string()).collect()
    }

    #[test]
    fn the_pinned_duos_record_folds_without_a_refusal_to_duos_hash() {
        register_all();
        let record = duos_record();
        assert_eq!(record.log.len(), DUOS_RECORD_SCRIPT.len());
        let folded = duos_fold(&record);
        assert_eq!(folded.refused_at, None);
        assert_eq!(folded.hash, DUOS_HASH);
    }

    #[test]
    fn duos_fixture_folds_to_its_pinned_hash() {
        register_all();
        assert_eq!(
            check_duos_text("co-op", DUOS_FIXTURE, DUOS_HASH),
            Ok(DUOS_HASH.to_string())
        );
        assert_eq!(check_duos(), Ok(DUOS_HASH.to_string()));
    }

    /// #7130: a no-file fixture that answers a pick from a random pool is moved by the next card that joins the
    /// pool in any set (R380), whatever its decks hold. Folding all thirteen with every pool rotated, as the pool
    /// probe does, holds them to records that no such card moves, in every pull request.
    #[test]
    fn every_no_file_fixture_folds_to_its_pinned_hash_with_every_pool_rotated() {
        use jackioh_engine::config::POOL_PROBE_SHIFT;
        use jackioh_engine::testkit::golden::HOTSEAT_HASH;
        register_all();
        let _rotated = jackioh_engine::testkit::hold_pool_shift(POOL_PROBE_SHIFT);
        assert_eq!(check_hotseat(), Ok(HOTSEAT_HASH.to_string()));
        assert_eq!(check_duos(), Ok(DUOS_HASH.to_string()));
        assert_eq!(check_duos_played(), Ok(DUOS_PLAYED_HASH.to_string()));
        assert_eq!(check_handicap(), Ok(HANDICAP_HASH.to_string()));
        assert_eq!(check_endings_channel(), Ok(ENDINGS_CHANNEL_HASH.to_string()));
        assert_eq!(check_run_start(), Ok(RUN_START_HASH.to_string()));
        assert_eq!(check_dealt(), Ok(DEALT_HASH.to_string()));
        assert_eq!(check_last_boards(), Ok(LAST_BOARDS_HASH.to_string()));
        assert_eq!(check_glitch_boards(), Ok(GLITCH_BOARDS_HASH.to_string()));
        assert_eq!(check_core(), Ok(CORE_HASH.to_string()));
        assert_eq!(check_classic(), Ok(CLASSIC_HASH.to_string()));
        assert_eq!(check_meditative(), Ok(MEDITATIVE_HASH.to_string()));
        assert_eq!(check_stinkyscape(), Ok(STINKYSCAPE_HASH.to_string()));
    }

    #[test]
    fn duos_doctored_hash_is_named_with_seed() {
        register_all();
        let error = check_duos_text("co-op", DUOS_FIXTURE, "00000000").unwrap_err();
        assert!(error.contains("seed golden-duos-1"), "{error}");
        assert!(error.contains(DUOS_HASH), "{error}");
        assert!(error.contains("not 00000000"), "{error}");
        assert!(error.contains("step end"), "{error}");
    }

    #[test]
    fn duos_refused_action_is_named_with_seed_step_and_action() {
        register_all();
        let mut game: DuosReplayInput = serde_json::from_str(DUOS_FIXTURE).expect("the fixture");
        // A repeated first mulligan: its seat has already answered, so the fold refuses it at step 4.
        let mut repeated = game.log[0].clone();
        repeated.nonce = "doctored".into();
        game.log.insert(4, repeated.clone());
        let text = serde_json::to_string(&game).expect("the doctored game");
        let error = check_duos_text("co-op", &text, DUOS_HASH).unwrap_err();
        assert!(error.contains("seed golden-duos-1"), "{error}");
        assert!(error.contains("step 4"), "{error}");
        assert!(
            error.contains(&serde_json::to_string(&repeated).expect("the action")),
            "{error}"
        );
    }

    #[test]
    fn duos_fixture_is_core_only_and_short() {
        let game: DuosReplayInput = serde_json::from_str(DUOS_FIXTURE).expect("the fixture");
        let decks = &game.options.decks;
        for deck in [&decks.a1, &decks.a2, &decks.b1, &decks.b2] {
            assert!(deck.iter().all(|id| id.starts_with("core-")), "{deck:?}");
        }
        assert!(game.log.len() <= 30, "{} actions", game.log.len());
    }

    #[test]
    fn the_handicap_fixture_replays_and_ends_on_its_pinned_hash() {
        register_all();
        assert_eq!(
            check_handicap_text(HANDICAP_FIXTURE, HANDICAP_HASH),
            Ok(HANDICAP_HASH.to_string())
        );
        assert_eq!(check_handicap(), Ok(HANDICAP_HASH.to_string()));
    }

    #[test]
    fn a_doctored_handicap_hash_fails_naming_seed_and_both_hashes() {
        register_all();
        let error = check_handicap_text(HANDICAP_FIXTURE, "00000000").unwrap_err();
        let seed = format!("seed jackioh-fuzz-handicap-{HANDICAP_FIXTURE_SEED}");
        assert!(error.contains(&seed), "{error}");
        assert!(error.contains(HANDICAP_HASH), "{error}");
        assert!(error.contains("not 00000000"), "{error}");
    }

    #[test]
    fn a_handicap_fixture_with_a_doctored_step_hash_fails_naming_the_seed() {
        register_all();
        let mut game: Value = serde_json::from_str(HANDICAP_FIXTURE).expect("the fixture");
        game["steps"][3]["s"] = Value::from("00000000");
        let error = check_handicap_text(&game.to_string(), HANDICAP_HASH).unwrap_err();
        let seed = format!("jackioh-fuzz-handicap-{HANDICAP_FIXTURE_SEED}");
        assert!(error.contains(&seed), "{error}");
        assert!(error.contains("step 3"), "{error}");
    }

    #[test]
    fn the_run_start_fixture_replays_and_ends_on_its_pinned_hash() {
        register_all();
        assert_eq!(
            check_run_start_text(RUN_START_FIXTURE, RUN_START_HASH),
            Ok(RUN_START_HASH.to_string())
        );
        assert_eq!(check_run_start(), Ok(RUN_START_HASH.to_string()));
    }

    #[test]
    fn a_doctored_run_start_hash_fails_naming_seed_and_both_hashes() {
        register_all();
        let error = check_run_start_text(RUN_START_FIXTURE, "00000000").unwrap_err();
        let seed = format!("seed jackioh-fuzz-{RUN_START_FIXTURE_SEED}");
        assert!(error.contains(&seed), "{error}");
        assert!(error.contains(RUN_START_HASH), "{error}");
        assert!(error.contains("not 00000000"), "{error}");
    }

    #[test]
    fn a_run_start_fixture_with_a_doctored_step_hash_fails_naming_the_seed_and_step() {
        register_all();
        let mut game: Value = serde_json::from_str(RUN_START_FIXTURE).expect("the fixture");
        game["steps"][3]["s"] = Value::from("00000000");
        let error = check_run_start_text(&game.to_string(), RUN_START_HASH).unwrap_err();
        assert!(
            error.contains(&format!("jackioh-fuzz-{RUN_START_FIXTURE_SEED}")),
            "{error}"
        );
        assert!(error.contains("step 3"), "{error}");
        assert!(error.contains("00000000"), "{error}");
    }

    #[test]
    fn a_plain_record_is_refused_as_the_run_start_fixture() {
        register_all();
        let mut game: Value = serde_json::from_str(RUN_START_FIXTURE).expect("the fixture");
        game["args"]["deckMarks"] = Value::Null;
        let error = check_run_start_text(&game.to_string(), RUN_START_HASH).unwrap_err();
        assert!(error.contains("not a dungeon fight"), "{error}");
    }

    #[test]
    fn the_run_start_fixture_is_a_core_only_dungeon_fight_that_ends_short() {
        let game: Value = serde_json::from_str(RUN_START_FIXTURE).expect("the fixture");
        let seed = format!("jackioh-fuzz-{RUN_START_FIXTURE_SEED}");
        assert_eq!(game["seed"].as_str(), Some(seed.as_str()));
        assert!(game["args"]["handicaps"].is_object() && game["args"]["deckMarks"].is_object());
        let decks = game["args"]["decks"].as_array().expect("decks");
        for id in decks.iter().flat_map(|deck| deck.as_array().expect("a deck")) {
            let id = id.as_str().expect("an id");
            assert_eq!(CATALOG[id].set, SetName::Core, "{id}");
        }
        assert!(game["end"]["reason"].is_string(), "the game ends");
        assert!(game["steps"].as_array().expect("steps").len() <= 300);
    }

    /// The start and format fixtures: label, text, pinned hash, `args` key and golden seed.
    const START_FIXTURES: [(&str, &str, &str, &str, u32); 7] = [
        ("dealt", DEALT_FIXTURE, DEALT_HASH, "dealt", START_FIXTURE_SEED),
        (
            "last-boards",
            LAST_BOARDS_FIXTURE,
            LAST_BOARDS_HASH,
            "lastBoards",
            START_FIXTURE_SEED,
        ),
        (
            "glitch-boards",
            GLITCH_BOARDS_FIXTURE,
            GLITCH_BOARDS_HASH,
            "glitchBoards",
            START_FIXTURE_SEED,
        ),
        ("core", CORE_FIXTURE, CORE_HASH, "format", START_FIXTURE_SEED),
        (
            "classic",
            CLASSIC_FIXTURE,
            CLASSIC_HASH,
            "format",
            START_FIXTURE_SEED,
        ),
        (
            "meditative",
            MEDITATIVE_FIXTURE,
            MEDITATIVE_HASH,
            "format",
            START_FIXTURE_SEED,
        ),
        (
            "stinkyscape",
            STINKYSCAPE_FIXTURE,
            STINKYSCAPE_HASH,
            "format",
            STINKYSCAPE_FIXTURE_SEED,
        ),
    ];

    #[test]
    fn each_start_fixture_replays_and_ends_on_its_pinned_hash() {
        register_all();
        for (label, text, hash, key, _) in START_FIXTURES {
            assert_eq!(
                check_start_text(label, text, hash, &[key]),
                Ok(hash.to_string()),
                "{label}"
            );
        }
        let starts = check_start_fixtures();
        for ((label, _, hash, _, _), outcome) in START_FIXTURES.iter().zip(&starts) {
            assert_eq!(outcome, &Ok(hash.to_string()), "{label}");
        }
        assert_eq!(
            START_FIXTURES.map(|fixture| fixture.0),
            START_FIXTURE_LABELS,
            "golden check prints each under its label"
        );
    }

    #[test]
    fn a_doctored_start_hash_fails_naming_seed_and_both_hashes() {
        register_all();
        for (label, text, hash, key, seed) in START_FIXTURES {
            let error = check_start_text(label, text, "00000000", &[key]).unwrap_err();
            let seed = format!("seed jackioh-fuzz-{seed}");
            assert!(error.contains(&seed), "{label}: {error}");
            assert!(error.contains(hash), "{label}: {error}");
            assert!(error.contains("not 00000000"), "{label}: {error}");
        }
    }

    #[test]
    fn a_start_fixture_with_a_doctored_step_hash_fails_naming_the_seed() {
        register_all();
        for (label, text, hash, key, seed) in START_FIXTURES {
            let mut game: Value = serde_json::from_str(text).expect("the fixture");
            game["steps"][0]["s"] = Value::from("00000000");
            let error = check_start_text(label, &game.to_string(), hash, &[key]).unwrap_err();
            assert!(
                error.contains(&format!("jackioh-fuzz-{seed}")),
                "{label}: {error}"
            );
            assert!(error.contains("diverges"), "{label}: {error}");
        }
    }

    #[test]
    fn a_start_record_is_refused_as_another_starts_fixture_and_one_with_no_steps_fails() {
        register_all();
        for (label, text, hash, key, _) in START_FIXTURES {
            let mut game: Value = serde_json::from_str(text).expect("the fixture");
            game["args"][key] = Value::Null;
            let error = check_start_text(label, &game.to_string(), hash, &[key]).unwrap_err();
            assert!(
                error.contains(&format!("no {key} in its args")),
                "{label}: {error}"
            );
            let mut game: Value = serde_json::from_str(text).expect("the fixture");
            game["steps"] = Value::Array(Vec::new());
            assert!(
                check_start_text(label, &game.to_string(), hash, &[key]).is_err(),
                "{label}"
            );
        }
    }

    #[test]
    fn each_start_fixture_is_a_game_of_its_seed_in_its_sets_that_ends_short() {
        for (label, text, _, key, seed) in START_FIXTURES {
            let game: Value = serde_json::from_str(text).expect("the fixture");
            let seed = format!("jackioh-fuzz-{seed}");
            assert_eq!(game["seed"].as_str(), Some(seed.as_str()), "{label}");
            assert!(!game["args"][key].is_null(), "{label}");
            if key == "format" {
                assert_eq!(game["args"]["format"].as_str(), Some(label), "{label}");
            }
            let sets: &[SetName] = if label == "stinkyscape" {
                Format::Stinkyscape.sets()
            } else {
                &[SetName::Core]
            };
            let decks = game["args"]["decks"].as_array().expect("decks");
            for id in decks.iter().flat_map(|deck| deck.as_array().expect("a deck")) {
                let id = id.as_str().expect("an id");
                assert!(sets.contains(&CATALOG[id].set), "{label}: {id}");
            }
            // Boards are Core too (#7646); a fused card is `t-1:<unit>+<unit>` (R179).
            let boards = if key == "lastBoards" || key == "glitchBoards" {
                game["args"][key].as_array().cloned().unwrap_or_default()
            } else {
                Vec::new()
            };
            for entry in boards.iter().flat_map(|board| board.as_array().expect("a board")) {
                let id = entry["defId"].as_str().expect("a def id");
                let parts = id
                    .strip_prefix("t-1:")
                    .map_or(vec![id], |fused| fused.split('+').collect());
                for part in parts {
                    assert_eq!(CATALOG[part].set, SetName::Core, "{label}: board card {part}");
                }
            }
            assert!(game["end"]["reason"].is_string(), "{label}: the game ends");
            assert!(game["steps"].as_array().expect("steps").len() <= 300, "{label}");
        }
    }

    #[test]
    fn a_start_game_keeps_its_seeds_streams_and_adds_only_its_inputs() {
        register_all();
        let (fuzz, handicap) = (&*SHIPPED_FUZZ_POOL, &*SHIPPED_HANDICAP_POOL);
        for k in [3, HANDICAP_FIRST + 4] {
            let plain = spec_for_seed_from(k, fuzz, handicap).unwrap();
            let plain_start = spec_for_start_from(k, Start::default(), 0, fuzz, handicap).unwrap();
            assert_eq!(plain_start.decks, plain.decks);
            assert_eq!(plain_start.handicaps, plain.handicaps);
            for kind in [
                StartKind::Dealt,
                StartKind::LastBoards,
                StartKind::GlitchBoards,
                StartKind::Run,
            ] {
                let start = Start { kind, format: None };
                let spec = spec_for_start_from(k, start, 0, fuzz, handicap).unwrap();
                assert_eq!(
                    (&spec.seed, &spec.policy, &spec.order),
                    (&plain.seed, &plain.policy, &plain.order)
                );
                assert_eq!(spec.dealt.is_some(), kind == StartKind::Dealt, "{kind:?}");
                assert_eq!(
                    spec.last_boards.is_some(),
                    kind == StartKind::LastBoards,
                    "{kind:?}"
                );
                assert_eq!(
                    spec.glitch_boards.is_some(),
                    kind == StartKind::GlitchBoards,
                    "{kind:?}"
                );
                assert_eq!(spec.deck_marks.is_some(), kind == StartKind::Run, "{kind:?}");
                if kind != StartKind::Run {
                    assert_eq!(spec.decks, plain.decks, "{kind:?}");
                    assert_eq!(spec.handicaps, plain.handicaps, "{kind:?}");
                }
            }
        }
    }

    #[test]
    fn a_format_game_deals_from_the_formats_sets_alone_and_a_format_with_no_card_is_refused() {
        register_all();
        let core = (core_only(&SHIPPED_FUZZ_POOL), core_only(&SHIPPED_HANDICAP_POOL));
        let format = |format| Start {
            kind: StartKind::Plain,
            format: Some(format),
        };
        let spec = spec_for_start_from(
            5,
            format(Format::Core),
            0,
            &SHIPPED_FUZZ_POOL,
            &SHIPPED_HANDICAP_POOL,
        )
        .unwrap();
        assert_eq!(spec.format, Some(Format::Core));
        for id in spec.decks.0.iter().chain(&spec.decks.1) {
            assert_eq!(CATALOG[id.as_str()].set, SetName::Core, "{id}");
        }
        let refused = spec_for_start_from(5, format(Format::Stinkyscape), 0, &core.0, &core.1).unwrap_err();
        assert!(refused.to_string().contains("no card to deal"), "{refused}");
    }

    #[test]
    fn a_start_and_a_format_are_named_by_their_ids_and_a_bad_one_names_the_choices() {
        assert_eq!(parse_start("last-boards"), Ok(StartKind::LastBoards));
        assert_eq!(parse_start("run"), Ok(StartKind::Run));
        assert_eq!(parse_format("core"), Ok(Format::Core));
        let bad_start = parse_start("plain").unwrap_err();
        assert!(
            bad_start.contains("run, dealt, last-boards, glitch-boards"),
            "{bad_start}"
        );
        let bad_format = parse_format("nope").unwrap_err();
        assert!(
            bad_format.contains("core, classic, meditative, stinkyscape"),
            "{bad_format}"
        );
    }

    #[test]
    fn a_handicap_fixture_with_no_steps_fails() {
        register_all();
        let mut game: Value = serde_json::from_str(HANDICAP_FIXTURE).expect("the fixture");
        game["steps"] = Value::Array(Vec::new());
        let error = check_handicap_text(&game.to_string(), HANDICAP_HASH).unwrap_err();
        assert!(!error.is_empty());
    }

    #[test]
    fn the_handicap_fixture_is_a_handicapped_core_only_game_that_ends_short() {
        let game: Value = serde_json::from_str(HANDICAP_FIXTURE).expect("the fixture");
        assert!(game["args"]["handicaps"].is_object(), "a handicapped game");
        let seed = format!("jackioh-fuzz-handicap-{HANDICAP_FIXTURE_SEED}");
        assert_eq!(game["seed"].as_str(), Some(seed.as_str()));
        let decks = game["args"]["decks"].as_array().expect("decks");
        for id in decks.iter().flat_map(|deck| deck.as_array().expect("a deck")) {
            let id = id.as_str().expect("an id");
            assert_eq!(CATALOG[id].set, SetName::Core, "{id}");
        }
        assert!(game["end"]["reason"].is_string(), "the game ends");
        assert!(game["steps"].as_array().expect("steps").len() <= 300);
    }

    #[test]
    fn a_core_deal_keeps_the_seeds_handicap_and_streams_and_fills_the_big_deck() {
        register_all();
        let core = (core_only(&SHIPPED_FUZZ_POOL), core_only(&SHIPPED_HANDICAP_POOL));
        let (plain, shipped) = (
            spec_for_seed(HANDICAP_FIXTURE_SEED).unwrap(),
            spec_for_seed_from(HANDICAP_FIXTURE_SEED, &core.0, &core.1).unwrap(),
        );
        assert_eq!(plain.seed, shipped.seed);
        assert_eq!(plain.policy, shipped.policy);
        assert_eq!(plain.handicaps, shipped.handicaps);
        let big = usize::try_from(shipped.handicaps.as_ref().unwrap().p1.unwrap().deck_size).unwrap();
        assert_eq!((shipped.decks.0.len(), shipped.decks.1.len()), (big, 25));
    }

    #[test]
    fn a_stalled_golden_record_is_reproduced_alone_by_its_seed() {
        let file = Path::new("golden.jsonl");
        assert_eq!(
            check_reproduce(file, (6, r#"{"seed":"jackioh-fuzz-17","steps":[]}"#)),
            "cargo jackioh golden check --file golden.jsonl --seed 17"
        );
        for line in ["not json", r#"{"steps":[]}"#, r#"{"seed":"odd"}"#] {
            assert_eq!(
                check_reproduce(file, (6, line)),
                "cargo jackioh golden check --file golden.jsonl (line 7)",
                "{line}"
            );
        }
    }

    #[test]
    fn a_seed_range_is_inclusive_and_runs_forward() {
        assert_eq!(parse_seed_range("1..3").unwrap(), vec![1, 2, 3]);
        assert_eq!(parse_seed_range("5..5").unwrap(), vec![5]);
        for bad in ["3..1", "1-3", "x..3", "1.."] {
            assert!(parse_seed_range(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_forced_card_takes_the_first_slots_and_the_deck_keeps_its_size() {
        assert_eq!(
            force_into(&ids(&["a", "b", "c", "d", "e"]), &ids(&["c", "x"])),
            ids(&["c", "x", "a", "b", "d"])
        );
    }

    #[test]
    fn r2511001_a_forced_card_the_deck_holds_takes_its_own_place_and_a_legacy_card_goes_beside_its_core_card()
    {
        assert_eq!(
            force_into(&ids(&["core-002", "core-001", "core-003"]), &ids(&["core-002"])),
            ids(&["core-002", "core-001", "core-003"])
        );
        assert_eq!(
            force_into(
                &ids(&["traininggrounds-041", "core-001", "core-003"]),
                &ids(&["core-002"])
            ),
            ids(&["core-002", "traininggrounds-041", "core-001"])
        );
        assert_eq!(
            resolve_force(&ids(&["core-002", "traininggrounds-041"])).unwrap(),
            ids(&["core-002", "traininggrounds-041"])
        );
    }

    #[test]
    fn a_token_is_forced_through_the_first_card_by_id_whose_refs_name_it() {
        assert_eq!(
            resolve_force(&ids(&["core-t-felinor", "core-090"])).unwrap(),
            ids(&["classic-032", "core-090"])
        );
        assert_eq!(
            resolve_force(&ids(&["core-t-sheep", "core-041"])).unwrap(),
            ids(&["core-041"])
        );
    }

    #[test]
    fn r4850000_a_radiant_batch_pins_the_forced_cards_and_resolves_them_radiant() {
        use jackioh_engine::PlayerId;

        jackioh_cards::register_all();
        let out = std::env::temp_dir().join(format!("jackioh-radiant-test-{}.jsonl", std::process::id()));
        let seeds: Vec<u32> = (1..=40).collect();
        record_seeds(&seeds, &ids(&["core-002"]), &[], true, &out).expect("recorded");
        let text = fs::read_to_string(&out).expect("the traces");
        let _ = fs::remove_file(&out);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 40);
        let (mut resolved, mut resolved_radiant) = (0usize, 0usize);
        for line in lines {
            let game: Value = serde_json::from_str(line).expect("a game");
            let args: CreateGameArgs = serde_json::from_value(game["args"].clone()).expect("its args");
            let marks = args
                .deck_marks
                .as_ref()
                .expect("a Radiant batch carries deckMarks");
            for player in [PlayerId::P1, PlayerId::P2] {
                let pinned = marks.get(player).expect("both seats carry marks");
                assert!(
                    pinned
                        .iter()
                        .any(|mark| mark.index == 0 && mark.radiant && mark.upgrades == 0),
                    "seat {player} pins index 0 Radiant"
                );
            }
            let seed = game["seed"].as_str().expect("a seed").to_string();
            assert!(replay_game(&seed, &game).is_ok(), "the game replays: {seed}");
            let mut state = begin_game(&create_game(&args)).state;
            let mut radiant_here = false;
            for step in game["steps"].as_array().expect("steps") {
                let action: Action = serde_json::from_value(step["a"].clone()).expect("an action");
                let result = reduce(&state, &action);
                for event in &result.events {
                    if let GameEvent::CardResolved { def_id, radiant, .. } = event
                        && def_id == "core-002"
                    {
                        resolved += 1;
                        if *radiant == Some(true) {
                            radiant_here = true;
                        }
                    }
                }
                state = result.state;
            }
            if radiant_here {
                resolved_radiant += 1;
            }
        }
        assert!(resolved > 0, "the control: the forced games play the card");
        assert!(
            resolved_radiant > 0,
            "none of the Radiant batch's games resolves it Radiant"
        );
    }

    #[test]
    fn a_card_nothing_can_carry_into_a_deck_is_refused() {
        for id in ["classic-t-glitch", "no-such-card"] {
            assert!(resolve_force(&ids(&[id])).is_err(), "{id}");
        }
        // The Coin is named by Classic #57 Echo (R3048000).
        assert_eq!(
            resolve_force(&ids(&["core-t-coin"])).unwrap(),
            ids(&["classic-057"])
        );
    }

    #[test]
    fn a_rule_made_card_is_refused_for_the_rule_not_its_set() {
        register_all();
        let starship = "stinkyscape-t-dormant-starship";
        let refused = resolve_force(&ids(&[starship])).unwrap_err().to_string();
        assert!(refused.contains("R1857001"), "{refused}");
        assert!(!refused.contains("R1420"), "{refused}");
        assert!(
            refused.starts_with("stinkyscape-t-dormant-starship: "),
            "{refused}"
        );
        assert_eq!(
            carrier_or_refusal(starship, &CATALOG[starship]),
            Err(Refusal::RuleMade)
        );
        assert_eq!(
            carrier_or_refusal("classic-t-glitch", &CATALOG["classic-t-glitch"]),
            Err(Refusal::NoCarrier)
        );
        // R1420: no catalog set is unshipped today, so a card of the reserved Boss set is made from one.
        let mut unshipped = CATALOG["core-090"].clone();
        unshipped.set = SetName::Boss;
        assert_eq!(
            carrier_or_refusal("core-090", &unshipped),
            Err(Refusal::NotShipped(SetName::Boss))
        );
        let refused = carrier_of("core-090", &unshipped).unwrap_err().to_string();
        assert!(refused.contains("has not shipped (R1420)"), "{refused}");
        assert_eq!(
            carrier_or_refusal("core-090", &CATALOG["core-090"]),
            Ok("core-090".to_string())
        );
    }

    #[test]
    fn endings_steps_for_draws_the_gate_channel_on_the_gate_streams() {
        // Seed 26 takes the channel on the gate too (its `endings channel: 1 seed(s)`, #8559).
        assert_eq!(endings_steps_for(ENDINGS_CHANNEL_SEED, false), None);
        assert_eq!(
            endings_steps_for(ENDINGS_CHANNEL_SEED, true),
            Some("jackioh-fuzz-endings-steps-26".to_string())
        );
    }

    #[test]
    fn the_duos_played_fixture_folds_to_its_pinned_hash() {
        register_all();
        assert_eq!(
            check_duos_text("duos-played", DUOS_PLAYED_FIXTURE, DUOS_PLAYED_HASH),
            Ok(DUOS_PLAYED_HASH.to_string())
        );
        assert_eq!(check_duos_played(), Ok(DUOS_PLAYED_HASH.to_string()));
    }

    #[test]
    fn a_doctored_duos_played_hash_fails_naming_seed_and_both_hashes() {
        register_all();
        let error = check_duos_text("duos-played", DUOS_PLAYED_FIXTURE, "00000000").unwrap_err();
        let seed = format!("seed jackioh-duos-fuzz-{DUOS_PLAYED_SEED}");
        assert!(error.contains(&seed), "{error}");
        assert!(error.contains(DUOS_PLAYED_HASH), "{error}");
        assert!(error.contains("not 00000000"), "{error}");
        assert!(error.contains("step end"), "{error}");
    }

    #[test]
    fn a_duos_played_fixture_with_a_refused_action_fails_naming_seed_step_and_action() {
        register_all();
        let mut game: DuosReplayInput = serde_json::from_str(DUOS_PLAYED_FIXTURE).expect("the fixture");
        // A repeated first mulligan: its seat has already answered, so the fold refuses it at step 4.
        let mut repeated = game.log[0].clone();
        repeated.nonce = "doctored".into();
        game.log.insert(4, repeated.clone());
        let text = serde_json::to_string(&game).expect("the doctored game");
        let error = check_duos_text("duos-played", &text, DUOS_PLAYED_HASH).unwrap_err();
        let seed = format!("seed jackioh-duos-fuzz-{DUOS_PLAYED_SEED}");
        assert!(error.contains(&seed), "{error}");
        assert!(error.contains("step 4"), "{error}");
        assert!(
            error.contains(&serde_json::to_string(&repeated).expect("the action")),
            "{error}"
        );
    }

    #[test]
    fn the_duos_played_fixture_is_an_ai_team_game_that_plays_cards_fires_traps_and_answers_prompts() {
        use jackioh_engine::{DuosEvent, GameEvent, duos_begin, duos_create, duos_reduce};
        register_all();
        let game: DuosReplayInput = serde_json::from_str(DUOS_PLAYED_FIXTURE).expect("the fixture");
        assert_eq!(game.options.seed, format!("jackioh-duos-fuzz-{DUOS_PLAYED_SEED}"));
        // Team B is the Hard AI team, the tier with every AI-team rule: free passes, a smaller pool's health
        // and handicapped seats with larger decks.
        let hard = jackioh_engine::Difficulty::Hard;
        let teams = game.options.teams.as_ref().expect("no team rules");
        assert_eq!(
            serde_json::to_value(teams.b).expect("rules serialize"),
            serde_json::to_value(jackioh_engine::duos_ai_team(hard)).expect("rules serialize"),
            "team B plays the Hard AI team's rules"
        );
        assert_eq!(
            serde_json::to_value(teams.a).expect("rules serialize"),
            serde_json::to_value(jackioh_engine::DUOS_HUMAN_TEAM).expect("rules serialize"),
            "team A plays the humans' rules"
        );
        let handicap = jackioh_engine::AI_DIFFICULTY[hard];
        let handicaps = game.options.handicaps.as_ref().expect("no handicaps");
        assert!(
            handicaps.a1.is_none() && handicaps.a2.is_none(),
            "team A carries no handicap"
        );
        assert_eq!(handicaps.b1, Some(handicap), "B1 carries the Hard handicap");
        assert_eq!(handicaps.b2, Some(handicap), "B2 carries the Hard handicap");
        assert_eq!(
            serde_json::to_value(&game.options.dealt).expect("dealt serializes"),
            serde_json::json!(["a1"]),
            "seed 38 deals A1's deck"
        );
        let decks = [
            (&game.options.decks.a1, jackioh_engine::DECK_SIZE),
            (&game.options.decks.a2, jackioh_engine::DECK_SIZE),
            (&game.options.decks.b1, handicap.deck_size),
            (&game.options.decks.b2, handicap.deck_size),
        ];
        for (deck, size) in decks {
            assert_eq!(
                i64::try_from(deck.len()).expect("a length"),
                i64::from(size),
                "a seat's deck"
            );
            for id in deck {
                assert_eq!(CATALOG[id.as_str()].set, SetName::Core, "{id}");
            }
        }
        // The log plays cards, fires traps and answers prompts, ending by a concession.
        let begun = duos_begin(&duos_create(&game.options));
        let mut state = begun.state;
        let (mut played, mut trapped, mut prompted) = (0, 0, 0);
        for action in &game.log {
            let duel = action.seat.duel();
            let pending_open = state.duels.get(duel).is_some_and(|duel| duel.pending.is_some());
            let is_mulligan = matches!(
                &action.body,
                DuosActionBody::Duel {
                    body: ActionBody::Mulligan { .. }
                }
            );
            if pending_open && !is_mulligan {
                prompted += 1;
            }
            let result = duos_reduce(&state, action);
            assert!(result.error.is_none(), "the fixture's log is refused");
            for event in &result.events {
                if let DuosEvent::Duel { event, .. } = event {
                    match event {
                        GameEvent::CardPlayed { .. } => played += 1,
                        GameEvent::TrapFired { .. } => trapped += 1,
                        _ => {}
                    }
                }
            }
            state = result.state;
        }
        assert!(played > 0, "the log plays no card");
        assert!(trapped > 0, "the log fires no trap");
        assert!(prompted > 0, "the log answers no prompt");
        let result = state.result.expect("the game ends");
        assert_eq!(result.reason.as_str(), "concede", "the channel ends it");
        assert!(game.log.len() <= 300, "{} actions", game.log.len());
    }

    #[test]
    fn the_endings_channel_fixture_replays_and_ends_on_its_pinned_hash() {
        register_all();
        assert_eq!(
            check_endings_channel_text(ENDINGS_CHANNEL_FIXTURE, ENDINGS_CHANNEL_HASH),
            Ok(ENDINGS_CHANNEL_HASH.to_string())
        );
        assert_eq!(check_endings_channel(), Ok(ENDINGS_CHANNEL_HASH.to_string()));
    }

    #[test]
    fn a_doctored_endings_channel_hash_fails_naming_seed_and_both_hashes() {
        register_all();
        let error = check_endings_channel_text(ENDINGS_CHANNEL_FIXTURE, "00000000").unwrap_err();
        let seed = format!("seed jackioh-fuzz-{ENDINGS_CHANNEL_SEED}");
        assert!(error.contains(&seed), "{error}");
        assert!(error.contains(ENDINGS_CHANNEL_HASH), "{error}");
        assert!(error.contains("not 00000000"), "{error}");
    }

    #[test]
    fn an_endings_channel_fixture_with_a_doctored_step_hash_fails_naming_the_seed() {
        register_all();
        let mut game: Value = serde_json::from_str(ENDINGS_CHANNEL_FIXTURE).expect("the fixture");
        game["steps"][3]["s"] = Value::from("00000000");
        let error = check_endings_channel_text(&game.to_string(), ENDINGS_CHANNEL_HASH).unwrap_err();
        assert!(
            error.contains(&format!("jackioh-fuzz-{ENDINGS_CHANNEL_SEED}")),
            "{error}"
        );
        assert!(error.contains("diverges"), "{error}");
    }

    #[test]
    fn a_game_that_does_not_end_through_the_channel_is_refused_as_the_endings_channel_fixture() {
        register_all();
        // Seed 1's dealt game ends by hero death: the shape check names the fixture before any hash.
        let error = check_endings_channel_text(DEALT_FIXTURE, ENDINGS_CHANNEL_HASH).unwrap_err();
        assert!(error.contains("did not end through the channel"), "{error}");
        assert!(error.contains("jackioh-fuzz-1"), "{error}");
    }

    #[test]
    fn the_endings_channel_fixture_is_a_core_only_plain_game_that_plays_cards_and_ends_through_the_channel() {
        let game: Value = serde_json::from_str(ENDINGS_CHANNEL_FIXTURE).expect("the fixture");
        let seed = format!("jackioh-fuzz-{ENDINGS_CHANNEL_SEED}");
        assert_eq!(game["seed"].as_str(), Some(seed.as_str()));
        // Plain: none of the start, format or dungeon inputs.
        for key in ["dealt", "lastBoards", "glitchBoards", "format", "deckMarks"] {
            assert!(game["args"].get(key).is_none(), "{key} in {}", game["args"]);
        }
        assert!(game["args"]["handicaps"].is_null());
        let decks = game["args"]["decks"].as_array().expect("decks");
        assert_eq!(decks.len(), 2);
        for deck in decks {
            let deck = deck.as_array().expect("a deck");
            assert_eq!(deck.len(), 25);
            for id in deck {
                let id = id.as_str().expect("an id");
                assert_eq!(CATALOG[id].set, SetName::Core, "{id}");
            }
        }
        assert_eq!(game["end"]["reason"].as_str(), Some("match-ceiling"));
        let steps = game["steps"].as_array().expect("steps");
        assert!(!steps.is_empty() && steps.len() <= 300, "{} steps", steps.len());
        let types: Vec<&str> = steps
            .iter()
            .filter_map(|step| step["a"]["type"].as_str())
            .collect();
        assert!(types.contains(&"play"), "the log plays no card: {types:?}");
        assert!(types.contains(&"answer"), "the log answers no prompt: {types:?}");
        assert!(
            types.contains(&"ceilingReached"),
            "the log carries no channel action: {types:?}"
        );
    }
}
