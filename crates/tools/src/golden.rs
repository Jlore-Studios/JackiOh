//! `cargo jackioh golden check [--file <path> [--seed K]…]`, `cargo jackioh golden record --seeds A..B
//! [--force ids] [--start S] [--format F] [--endings] --out <path>`, `cargo jackioh golden record --duos --out
//! <path>`, `cargo jackioh golden record (--duos-seed | --jlards-seed | --bg-seed) K --out <path>` and
//! `cargo jackioh golden record --assault-date D --out <path>` (SURFACE §12, §13; part 23).
//!
//! `check` with no `--file` folds the hotseat fixture (`golden::HOTSEAT_HASH`) and each short pinned record of
//! `tests/fixtures/*-golden.json`, one a kind of start, format, wave, channel and mode (§13.7, #7646, #7751, #7930,
//! #8559, #10521, #10819): each must replay identically and end on its `*_HASH`.
//! `check --file <path>` replays a traces file against this build (`replay_game`, §13.3), checking each
//! step's legal actions, hash, both seats' views and events, then the ending and length. A game's first
//! mismatch names the seed, step, hash and action, and writes this build's canonical text to
//! `target/golden-diff/<seed>-<step>-<which>.json`. The fixtures are folded too unless `--seed` picks
//! seeds, and a seed the file lacks fails the check once the ones it holds have replayed. The report lists
//! every divergent game, earliest seed first; exit 1 on any.
//!
//! `record` plays golden seeds A..=B (within 1–240; §13.1's decks, seeds and policy streams) into a file.
//! Each `--force` id goes into both decks' first slots, each deck keeping its size; a token is forced
//! through the card whose `refs` name it (§2.6 L3, R279); a token no deck card names, a card only a rule
//! makes (R1857001), a card of an unshipped set (R1420) and an unknown id are refused; a Core card and its
//! Legacy card are forced together (R2511001). The file replays with `check --file` on any build:
//! `classify` records with it and has a parent build replay it. `--core` deals Core cards alone. `--start run|dealt|
//! last-boards|glitch-boards` plays every seed from the fuzz gate's start of that kind and `--format` in a format
//! (R6369000), both built by the gate's own `GameSetup` so their streams are the gate's (#7332). `--endings`
//! takes the gate's endings channel; `--duos-seed K` plays the Duos wave's seed K on Core decks (#8559).
//! `golden bless` fails, pointing to `record`.
//!
//! `--bg-seed K` and `--assault-date D` write a `mode` line, which `check --file` replays by that mode's fold.

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow, bail};
use clap::Subcommand;
use rayon::prelude::*;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use jackioh_cards::{CATALOG, register_all};
use jackioh_engine::jlards::JlardsSetup;
use jackioh_engine::replay::fnv1a32_utf16;
use jackioh_engine::rng::Rng;
use jackioh_engine::subsystems::choose_action;
use jackioh_engine::testkit::golden::{
    DUOS_HASH, FORMAT_VERSION, Mismatch, check_hotseat, events_text, hashed_state_text, legal_text,
    replay_game, seed_number, view_texts,
};
use jackioh_engine::wire::HELD_SINGLE_PLAYER_SETS;
use jackioh_engine::{
    Action, ActionBody, CardDef, CreateGameArgs, DECK_SIZE, DUOS_DUELS, DUOS_HUMAN_TEAM, DeckMark,
    DuosAction, DuosActionBody, DuosCreateOptions, DuosDecks, DuosHandicaps, DuosReplayInput, DuosSeat,
    Format, GameEvent, GameOverReason, GameState, Handicap, LastBoardInput, PLAYER_IDS, PerPlayerOpt,
    PlayerId, SetName, Winner, begin_game, create_game, deckable, duos_fold, hash_state, made_by_a_rule,
    reduce,
};
use jackioh_run::assault::{
    AssaultAction, AssaultDay, AssaultDeckSource, AssaultFile, AssaultPhase, AssaultRecord, AssaultSetup,
    AssaultState,
};
use jackioh_run::battlegrounds::{
    BgEntry, BgFile, BgPhase, BgSetup, BgState, bg_content, bg_create, bg_step,
};
use jackioh_run::{assault_create, assault_day, assault_fight_setup, assault_fold, assault_reduce};

use crate::assault_sim::browser_content;
use crate::battlegrounds::fuzz::lobby_file;
use crate::duos_fuzz::{duos_options_dealt, play_duos_policy};
use crate::fuzz::{
    BoardPools, ENDINGS_TERMINAL_REASONS, GameSetup, SHIPPED_FUZZ_POOL, SHIPPED_HANDICAP_POOL, SeedHandicap,
    StartKind, actor_of, core_board_pools, deal_deck, decks_for_seed_from, endings_action,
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
const RUN_START_FIXTURE_SEED: u32 = 32;

/// The state hash `RUN_START_FIXTURE` ends on.
pub(crate) const RUN_START_HASH: &str = "77205b5c";

/// The `args` keys a dungeon-fight record holds, each an object: the run start's marks and handicaps.
const RUN_START_KEYS: [&str; 2] = ["deckMarks", "handicaps"];

/// The golden seed `HANDICAP_FIXTURE` records: 224 since #10343, the one of 201..=400 whose record replays
/// identically with every pool rotated (#7130). Read by the tests.
#[cfg(test)]
const HANDICAP_FIXTURE_SEED: u32 = 224;

/// The state hash `HANDICAP_FIXTURE` ends on. Refresh it on a deliberate change to the fold, with the ruling
/// that moved it, as `DUOS_HASH` is, or with the record of a new `HANDICAP_FIXTURE_SEED`.
pub(crate) const HANDICAP_HASH: &str = "636750ca";

/// The pinned dealt-seats record: `START_FIXTURE_SEED` played by `golden record --start dealt --core`, one line
/// (#7646). Like the handicap and run-start ones, a seed whose record replays identically with every pool
/// rotated (R380): of seeds 1..=120, eight do since #9280, in all six records that share it.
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

/// The pinned format record: `VAINGLORIOUS_FIXTURE_SEED` played by `golden record --format vainglorious`, with no
/// `--core`, as Stinkyscape's: a change to a Vainglorious or Vainglorious+ card its game holds moves it (R10232000).
const VAINGLORIOUS_FIXTURE: &str = include_str!("../tests/fixtures/vainglorious-golden.json");

/// The golden seed the start records above, `CORE_FIXTURE` and `MEDITATIVE_FIXTURE` share: 58, the shortest
/// of the eight seeds that replay identically with every pool rotated, as
/// `every_no_file_fixture_folds_to_its_pinned_hash_with_every_pool_rotated` holds.
#[cfg(test)]
const START_FIXTURE_SEED: u32 = 58;

/// The golden seed `STINKYSCAPE_FIXTURE` records: 92 (58 steps) since #10343, found by #7130's method: one of the
/// six of seeds 1..=240 that replay identically with every pool rotated, the Marketplace's lots included (#9450).
#[cfg(test)]
const STINKYSCAPE_FIXTURE_SEED: u32 = 92;

/// The golden seed `VAINGLORIOUS_FIXTURE` records: 67 (50 steps) since #10742, found by #7130's method: one of the
/// three of seeds 1..=240 that replay identically with every pool rotated (R10232000).
#[cfg(test)]
const VAINGLORIOUS_FIXTURE_SEED: u32 = 67;

/// The state hash `DEALT_FIXTURE` ends on. Refresh it with the record, on a deliberate change to the fold.
pub(crate) const DEALT_HASH: &str = "928fe3bd";

/// The state hash `LAST_BOARDS_FIXTURE` ends on.
pub(crate) const LAST_BOARDS_HASH: &str = "11eb4b16";

/// The state hash `GLITCH_BOARDS_FIXTURE` ends on.
pub(crate) const GLITCH_BOARDS_HASH: &str = "66c0d833";

/// The state hash `CORE_FIXTURE` ends on. Refresh it with the record, on a deliberate change to the fold.
pub(crate) const CORE_HASH: &str = "9ab4db79";

/// The state hash `CLASSIC_FIXTURE` ends on.
pub(crate) const CLASSIC_HASH: &str = "78106798";

/// The state hash `MEDITATIVE_FIXTURE` ends on.
pub(crate) const MEDITATIVE_HASH: &str = "48ae00fe";

/// The state hash `STINKYSCAPE_FIXTURE` ends on, re-recorded with #10343.
pub(crate) const STINKYSCAPE_HASH: &str = "eace4e05";

/// The state hash `VAINGLORIOUS_FIXTURE` ends on.
pub(crate) const VAINGLORIOUS_HASH: &str = "5648baac";

/// The pinned played co-op record: `golden record --duos-seed DUOS_PLAYED_SEED` (#8559).
const DUOS_PLAYED_FIXTURE: &str = include_str!("../tests/fixtures/duos-played-golden.json");

/// A Hard AI team seed (`k % 4 == 2`): of 2..=398, nine fold alike with every pool rotated (R380) since
/// #9280; 354 (42 actions) plays, passes, answers a prompt and ends through the channel.
pub(crate) const DUOS_PLAYED_SEED: u32 = 354;

/// The `duos_hash` `DUOS_PLAYED_FIXTURE` folds to.
pub(crate) const DUOS_PLAYED_HASH: &str = "92b71f95";

/// `duos_core_decks`' stream: `<prefix><seed>-duel<n>`.
const DUOS_PLAYED_DECKS_STREAM: &str = "jackioh-golden-duos-decks-";

/// `--duos-seed`'s nonces, apart from `DUOS_NONCE_PREFIX` (§13.3).
const DUOS_PLAYED_NONCE_PREFIX: &str = "golden-duos-";

/// The pinned endings-channel record: `ENDINGS_FIXTURE_SEED` played by `golden record --endings --core` (#8559).
const ENDINGS_FIXTURE: &str = include_str!("../tests/fixtures/endings-golden.json");

/// Of 1..=200, twenty-one replay alike with every pool rotated and end through the channel since #9280; 69 (42
/// steps) is the longest of the three ending on an accepted draw (an offer and its answer, R36).
#[cfg(test)]
const ENDINGS_FIXTURE_SEED: u32 = 69;

/// The state hash `ENDINGS_FIXTURE` ends on.
pub(crate) const ENDINGS_HASH: &str = "f967897c";

/// The pinned Jlards record: `golden record --jlards-seed JLARDS_SEED` (§19, #10521).
const JLARDS_FIXTURE: &str = include_str!("../tests/fixtures/jlards-golden.json");

/// The Jlards wave's seed `JLARDS_FIXTURE` records: one that replays identically with every pool rotated (R380),
/// buys and plays a card, and ends on `valor` in few steps (82).
pub(crate) const JLARDS_SEED: u32 = 215;

/// The state hash `JLARDS_FIXTURE` ends on. Refresh it with the record on a deliberate change to the fold: a card
/// added to `DRAFT_POOL` or `PROPHET_POOL`, a pooled card's cost or rarity, or `JLARDS_EDITION`
/// (`cargo jackioh golden record --jlards-seed K --out crates/tools/tests/fixtures/jlards-golden.json`).
pub(crate) const JLARDS_HASH: &str = "0672e51f";

/// The pinned Battlegrounds record: `golden record --bg-seed BG_SEED` (§18, #10819).
const BG_FIXTURE: &str = include_str!("../tests/fixtures/bg-golden.json");

/// `BG_FIXTURE`'s lobby: its fights may draw from random pools (R380), so one that folds alike with each rotated.
pub(crate) const BG_SEED: u32 = 1;

/// The state hash `BG_FIXTURE` ends on. Refresh both on a deliberate change to the fold, with its ruling.
pub(crate) const BG_HASH: &str = "74c1650c";

/// The pinned Assault record (IA6, #10819): a day's deal and an attempt winning every level, no duel played.
const ASSAULT_FIXTURE: &str = include_str!("../tests/fixtures/assault-golden.json");

/// The day `ASSAULT_FIXTURE` records: a Monday, whose date a week's deal is seeded by (R9498000).
pub(crate) const ASSAULT_DATE: &str = "2026-11-23";

/// The hash `ASSAULT_FIXTURE` ends on, refreshed as `BG_HASH` is.
pub(crate) const ASSAULT_HASH: &str = "bfff4b3c";

/// A mode record's `mode`: a line holding one is no `createGame` record.
const BG_MODE: &str = "battlegrounds";
const ASSAULT_MODE: &str = "assault";

/// The turns every fight of a recorded Assault attempt is won in.
const ASSAULT_RECORD_TURNS: i32 = 10;

/// A recorded attempt's `AssaultFile.version`: the fold reads none (R4579002).
const ASSAULT_RECORD_VERSION: &str = "golden";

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
            judged: Vec::new(),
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

/// Folds a co-op record (`{options, log}`, text) and compares its `duos_hash` with `pinned`: the hash, or the
/// message naming the seed and, for a refused action, its step and JSON (as the 1v1 path's `Mismatch::report`
/// does), or for a hash that differs, both hashes.
pub(crate) fn check_duos_text(text: &str, pinned: &str) -> Result<String, String> {
    let game: DuosReplayInput = serde_json::from_str(text)
        .map_err(|error| format!("the co-op fixture is not {{options, log}}: {error}"))?;
    check_duos_game("co-op", &game, pinned)
}

/// `check_duos_text`'s fold, `label` naming the fixture.
fn check_duos_game(label: &str, game: &DuosReplayInput, pinned: &str) -> Result<String, String> {
    let seed = &game.options.seed;
    let folded = duos_fold(game);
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
    check_duos_text(DUOS_FIXTURE, DUOS_HASH)
}

/// What a played co-op record lacks: AI team rules, team B handicaps, a played card or a pass.
fn played_duos_gap(game: &DuosReplayInput) -> Option<&'static str> {
    let options = &game.options;
    let ai_rules = options
        .teams
        .as_ref()
        .is_some_and(|teams| teams.b != DUOS_HUMAN_TEAM);
    if !ai_rules {
        return Some("team B plays the humans' rules, not an AI team's");
    }
    let handicapped = options
        .handicaps
        .as_ref()
        .is_some_and(|handicaps| handicaps.b1.is_some() && handicaps.b2.is_some());
    if !handicapped {
        return Some("team B's seats carry no AI handicap");
    }
    let played = game.log.iter().any(|action| {
        matches!(
            action.body,
            DuosActionBody::Duel {
                body: ActionBody::Play { .. }
            }
        )
    });
    if !played {
        return Some("no card is played");
    }
    if !game
        .log
        .iter()
        .any(|action| matches!(action.body, DuosActionBody::Pass { .. }))
    {
        return Some("no seat passes");
    }
    None
}

/// `check_duos_text`, refusing a record `played_duos_gap` faults.
pub(crate) fn check_duos_played_text(text: &str, pinned: &str) -> Result<String, String> {
    let game: DuosReplayInput = serde_json::from_str(text)
        .map_err(|error| format!("the played co-op fixture is not {{options, log}}: {error}"))?;
    if let Some(gap) = played_duos_gap(&game) {
        return Err(format!(
            "the played co-op fixture is not an AI team's game, played ({gap}): seed {}",
            game.options.seed
        ));
    }
    check_duos_game("played co-op", &game, pinned)
}

fn check_duos_played() -> Result<String, String> {
    check_duos_played_text(DUOS_PLAYED_FIXTURE, DUOS_PLAYED_HASH)
}

/// Replays a pinned 1v1 record (one line), which it refuses without every `args` key in `keys`, and compares the
/// hash its last step ends on with `pinned`: the hash, or the message naming the seed and the mismatch, or both
/// hashes. `label` names the fixture in the messages. A `deckMarks` or `handicaps` key must be an object; any
/// other must not be null.
pub(crate) fn check_start_text(
    label: &str,
    text: &str,
    pinned: &str,
    keys: &[&str],
) -> Result<String, String> {
    let game: Value = serde_json::from_str(text.trim())
        .map_err(|error| format!("the {label} fixture is not one golden record line: {error}"))?;
    let seed = game["seed"].as_str().unwrap_or("(no seed)").to_string();
    if let Some(key) = keys.iter().copied().find(|&key| {
        let value = &game["args"][key];
        value.is_null() || RUN_START_KEYS.contains(&key) && !value.is_object()
    }) {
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

fn check_handicap() -> Result<String, String> {
    check_start_text("handicap", HANDICAP_FIXTURE, HANDICAP_HASH, &[])
}

fn check_run_start() -> Result<String, String> {
    check_start_text("run-start", RUN_START_FIXTURE, RUN_START_HASH, &RUN_START_KEYS)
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

fn check_vainglorious() -> Result<String, String> {
    check_start_text(
        "vainglorious",
        VAINGLORIOUS_FIXTURE,
        VAINGLORIOUS_HASH,
        &["format"],
    )
}

/// `check_start_text`, refusing a record that ends on none of `ENDINGS_TERMINAL_REASONS`.
pub(crate) fn check_endings_text(text: &str, pinned: &str) -> Result<String, String> {
    let game: Value = serde_json::from_str(text.trim())
        .map_err(|error| format!("the endings fixture is not one golden record line: {error}"))?;
    let reason = game["end"]["reason"].as_str().unwrap_or("none");
    if !ENDINGS_TERMINAL_REASONS.contains(&reason) {
        return Err(format!(
            "the endings fixture does not end through the endings channel (it ends on {reason}, not one of {}): seed {}",
            ENDINGS_TERMINAL_REASONS.join(", "),
            game["seed"].as_str().unwrap_or("(no seed)")
        ));
    }
    check_start_text("endings", text, pinned, &[])
}

fn check_endings() -> Result<String, String> {
    check_endings_text(ENDINGS_FIXTURE, ENDINGS_HASH)
}

fn check_jlards() -> Result<String, String> {
    check_start_text("jlards", JLARDS_FIXTURE, JLARDS_HASH, &["jlards"])
}

/// One step of a Battlegrounds or Assault record: the action, then the hash after it.
#[derive(Serialize)]
struct ModeStep<A> {
    a: A,
    s: String,
}

#[derive(Serialize)]
struct BgLine {
    mode: &'static str,
    v: u32,
    seed: String,
    setup: BgSetup,
    steps: Vec<ModeStep<BgEntry>>,
    end: BgEnd,
}

#[derive(Serialize)]
struct BgEnd {
    phase: BgPhase,
    round: i32,
    places: Vec<Option<i32>>,
}

impl BgEnd {
    fn of(state: &BgState) -> BgEnd {
        BgEnd {
            phase: state.phase,
            round: state.round,
            places: state.seats.iter().map(|seat| seat.place).collect(),
        }
    }
}

#[derive(Serialize)]
struct AssaultLine {
    mode: &'static str,
    v: u32,
    seed: String,
    setup: AssaultSetup,
    record: AssaultRecord,
    steps: Vec<ModeStep<AssaultAction>>,
    end: AssaultEnd,
}

#[derive(Serialize)]
struct AssaultEnd {
    phase: AssaultPhase,
    level: u8,
    beaten: Vec<u8>,
    turns: i32,
}

impl AssaultEnd {
    fn of(state: &AssaultState) -> AssaultEnd {
        AssaultEnd {
            phase: state.phase,
            level: state.level,
            beaten: state.beaten.clone(),
            turns: state.turns,
        }
    }
}

/// The text a Battlegrounds step's `s` hashes: the lobby's state.
fn bg_text(state: &BgState) -> String {
    serde_json::to_string(state).expect("a BgState serializes")
}

/// The text an Assault step's `s` hashes: the state and the setup of the fight it stands on, since the state holds
/// none of the day's deal.
fn assault_text(state: &AssaultState, day: &AssaultDay) -> String {
    serde_json::to_string(&(state, assault_fight_setup(state, day))).expect("an attempt serializes")
}

/// Lobby `k` of the Battlegrounds fuzz driver as one record.
fn bg_line(k: u32) -> Result<BgLine, String> {
    let content = bg_content();
    let BgFile { setup, steps } = lobby_file(&content, k)?;
    let mut state = bg_create(&setup, &content)?;
    let mut recorded = Vec::new();
    for entry in steps {
        state = bg_step(&state, &content, &entry)?;
        recorded.push(ModeStep {
            a: entry,
            s: fnv1a32_utf16(&bg_text(&state)),
        });
    }
    Ok(BgLine {
        mode: BG_MODE,
        v: FORMAT_VERSION,
        seed: setup.seed.clone(),
        setup,
        steps: recorded,
        end: BgEnd::of(&state),
    })
}

/// The attempt `--assault-date` records, on the browser's content, with a Core deck and no duel played.
fn assault_line(date: &str) -> Result<AssaultLine, String> {
    let day = assault_day(date, &browser_content()?)?;
    let setup = AssaultSetup {
        date: date.to_string(),
        deck: (1..=DECK_SIZE).map(|n| format!("core-{n:03}")).collect(),
        source: AssaultDeckSource::Saved,
        start_level: 1,
        attempt: 1,
    };
    let record = AssaultRecord {
        date: date.to_string(),
        best: 0,
        checkpoints: Vec::new(),
        attempts: 0,
        repelled_on: None,
    };
    let mut state = assault_create(&setup, &record, &day)?;
    let mut steps = Vec::new();
    while state.phase == AssaultPhase::Briefing {
        let won = AssaultAction::FightOver {
            won: true,
            turns: ASSAULT_RECORD_TURNS,
        };
        for action in [AssaultAction::Fight, won] {
            state = assault_reduce(&state, &day, &action)?;
            steps.push(ModeStep {
                a: action,
                s: fnv1a32_utf16(&assault_text(&state, &day)),
            });
        }
    }
    Ok(AssaultLine {
        mode: ASSAULT_MODE,
        v: FORMAT_VERSION,
        seed: day.seed.clone(),
        setup,
        record,
        steps,
        end: AssaultEnd::of(&state),
    })
}

fn mode_mismatch(seed: &str, step: &str, which: &'static str, expected: &str, actual: &str) -> Box<Mismatch> {
    Box::new(Mismatch {
        seed: seed.to_string(),
        step: step.to_string(),
        which,
        expected: expected.to_string(),
        actual: actual.to_string(),
        action: None,
        text: None,
        diff: None,
    })
}

/// A mode record's mismatch: `Mismatch::report` without its TypeScript advice, since no TypeScript played these.
fn mode_report(mismatch: &Mismatch) -> String {
    let mut text = format!(
        "seed {} step {}: `{}` expected {}, Rust has {}",
        mismatch.seed, mismatch.step, mismatch.which, mismatch.expected, mismatch.actual
    );
    if let Some(action) = &mismatch.action {
        text.push_str(&format!("\n    action: {action}"));
    }
    if let Some(diff) = &mismatch.diff {
        text.push_str(&format!("\n    Rust side: {diff}"));
    }
    text
}

/// A record's `key`, or the mismatch naming why it is no such value.
fn mode_field<T: DeserializeOwned>(seed: &str, value: &Value, key: &str) -> Result<T, Box<Mismatch>> {
    serde_json::from_value(value[key].clone())
        .map_err(|error| mode_mismatch(seed, "begin", "line", &format!("a {key}"), &error.to_string()))
}

/// Folds a record's `steps` through `apply`, which returns the text the step's `s` hashes, to the first step
/// refused or hashing otherwise.
fn replay_mode_steps<A: DeserializeOwned>(
    seed: &str,
    game: &Value,
    mut apply: impl FnMut(&A) -> Result<String, String>,
) -> Result<Vec<A>, Box<Mismatch>> {
    let steps: Vec<Value> = mode_field(seed, game, "steps")?;
    let mut actions = Vec::new();
    for (n, line) in steps.iter().enumerate() {
        let at = n.to_string();
        let recorded = line["s"].as_str().unwrap_or("(no hash)");
        let named = |mut mismatch: Box<Mismatch>| {
            mismatch.action = Some(line["a"].to_string());
            mismatch
        };
        let action: A = serde_json::from_value(line["a"].clone())
            .map_err(|error| named(mode_mismatch(seed, &at, "line", "an action", &error.to_string())))?;
        let text =
            apply(&action).map_err(|error| named(mode_mismatch(seed, &at, "refused", "applied", &error)))?;
        let hash = fnv1a32_utf16(&text);
        if hash != recorded {
            let mut mismatch = named(mode_mismatch(seed, &at, "s", recorded, &hash));
            mismatch.text = Some(text);
            return Err(mismatch);
        }
        actions.push(action);
    }
    Ok(actions)
}

/// The record's `end` against the replayed game's.
fn same_end(seed: &str, game: &Value, end: &impl Serialize) -> Result<(), Box<Mismatch>> {
    let end = serde_json::to_value(end).expect("an end serializes");
    if game["end"] != end {
        return Err(mode_mismatch(
            seed,
            "end",
            "end",
            &game["end"].to_string(),
            &end.to_string(),
        ));
    }
    Ok(())
}

fn replay_bg(seed: &str, game: &Value) -> Result<usize, Box<Mismatch>> {
    let setup: BgSetup = mode_field(seed, game, "setup")?;
    let content = bg_content();
    let mut state = bg_create(&setup, &content)
        .map_err(|error| mode_mismatch(seed, "begin", "refused", "a lobby", &error))?;
    let actions = replay_mode_steps(seed, game, |entry: &BgEntry| {
        state = bg_step(&state, &content, entry)?;
        Ok(bg_text(&state))
    })?;
    same_end(seed, game, &BgEnd::of(&state))?;
    Ok(actions.len())
}

/// An Assault record replayed on `day`, then folded as `assault_fold` folds its file, to the same state.
fn replay_assault(seed: &str, game: &Value, day: &AssaultDay) -> Result<usize, Box<Mismatch>> {
    let setup: AssaultSetup = mode_field(seed, game, "setup")?;
    let record: AssaultRecord = mode_field(seed, game, "record")?;
    let mut state = assault_create(&setup, &record, day)
        .map_err(|error| mode_mismatch(seed, "begin", "refused", "an attempt", &error))?;
    let actions = replay_mode_steps(seed, game, |action: &AssaultAction| {
        state = assault_reduce(&state, day, action)?;
        Ok(assault_text(&state, day))
    })?;
    same_end(seed, game, &AssaultEnd::of(&state))?;
    let played = actions.len();
    let file = AssaultFile {
        version: ASSAULT_RECORD_VERSION.to_string(),
        setup,
        record,
        actions,
    };
    match assault_fold(&file, day) {
        Ok(folded) if folded == state => Ok(played),
        Ok(folded) => Err(mode_mismatch(
            seed,
            "end",
            "end",
            &assault_text(&state, day),
            &assault_text(&folded, day),
        )),
        Err(error) => Err(mode_mismatch(seed, "end", "refused", "a fold", &error)),
    }
}

/// A line holding a `mode`, replayed by that mode's fold: its steps, or its first mismatch.
fn replay_mode(seed: &str, game: &Value) -> Result<usize, Box<Mismatch>> {
    match game["mode"].as_str() {
        Some(BG_MODE) => replay_bg(seed, game),
        Some(ASSAULT_MODE) => {
            let setup: AssaultSetup = mode_field(seed, game, "setup")?;
            let day = browser_content()
                .and_then(|content| assault_day(&setup.date, &content))
                .map_err(|error| mode_mismatch(seed, "begin", "refused", "a day", &error))?;
            replay_assault(seed, game, &day)
        }
        _ => Err(mode_mismatch(
            seed,
            "begin",
            "line",
            "a mode golden check replays",
            &game["mode"].to_string(),
        )),
    }
}

/// `check_start_text` for a `mode` record, which must be a finished game of that mode.
pub(crate) fn check_mode_text(mode: &str, text: &str, pinned: &str) -> Result<String, String> {
    let game: Value = serde_json::from_str(text.trim())
        .map_err(|error| format!("the {mode} fixture is not one golden record line: {error}"))?;
    let seed = game["seed"].as_str().unwrap_or("(no seed)").to_string();
    if game["mode"].as_str() != Some(mode) {
        return Err(format!(
            "the {mode} fixture is not a record of that mode: seed {seed}"
        ));
    }
    let steps = game["steps"].as_array().map_or(0, Vec::len);
    let Some(last) = game["steps"].as_array().and_then(|steps| steps.last()) else {
        return Err(format!("the {mode} fixture has no steps: seed {seed}"));
    };
    if let Err(mismatch) = replay_mode(&seed, &game) {
        return Err(format!("the {mode} fixture diverges: {}", mode_report(&mismatch)));
    }
    let ended = match mode {
        BG_MODE => game["end"]["phase"] == serde_json::json!(BgPhase::Over),
        _ => [
            AssaultPhase::Lost,
            AssaultPhase::Repelled,
            AssaultPhase::Abandoned,
        ]
        .iter()
        .any(|phase| game["end"]["phase"] == serde_json::json!(phase)),
    };
    if !ended {
        return Err(format!("the {mode} fixture is not a finished game: seed {seed}"));
    }
    let folded = last["s"].as_str().unwrap_or_default();
    if folded != pinned {
        return Err(format!(
            "the {mode} fixture ends on {folded}, not {pinned}: seed {seed} after {steps} steps (SURFACE §13)"
        ));
    }
    Ok(folded.to_string())
}

fn check_bg() -> Result<String, String> {
    check_mode_text(BG_MODE, BG_FIXTURE, BG_HASH)
}

fn check_assault() -> Result<String, String> {
    check_mode_text(ASSAULT_MODE, ASSAULT_FIXTURE, ASSAULT_HASH)
}

/// The start and format fixtures' outcomes, in the order `golden check` prints them.
fn check_start_fixtures() -> [Result<String, String>; 8] {
    [
        check_dealt(),
        check_last_boards(),
        check_glitch_boards(),
        check_core(),
        check_classic(),
        check_meditative(),
        check_stinkyscape(),
        check_vainglorious(),
    ]
}

/// The label `report_fixture` prints for each of `check_start_fixtures`, in its order.
const START_FIXTURE_LABELS: [&str; 8] = [
    "dealt",
    "last-boards",
    "glitch-boards",
    "core",
    "classic",
    "meditative",
    "stinkyscape",
    "vainglorious",
];

/// The fixtures folded after the start ones, by label.
fn check_shape_fixtures() -> [(&'static str, Result<String, String>); 5] {
    [
        ("duos-played", check_duos_played()),
        ("endings", check_endings()),
        ("jlards", check_jlards()),
        ("battlegrounds", check_bg()),
        ("assault", check_assault()),
    ]
}

/// Each `GameSetup::with_drawn_*` shape, the Duos wave and the Jlards wave, with the fixtures pinning it; acceptance's
/// `every_gate_shape_holds_a_golden_fixture` holds it to the gate.
#[cfg(test)]
const GATE_SHAPE_FIXTURES: [(&str, &[&str]); 5] = [
    ("start", &["dealt", "last-boards", "glitch-boards", "run-start"]),
    (
        "format",
        &["core", "classic", "meditative", "stinkyscape", "vainglorious"],
    ),
    ("endings", &["endings"]),
    ("duos", &["duos", "duos-played"]),
    ("jlards", &["jlards"]),
];

/// Prints one fixture's line (`label: folds to {hash}` or `label: {message}`).
fn report_fixture(label: &str, outcome: &Result<String, String>) {
    match outcome {
        Ok(hash) => println!("{label} fixture: folds to {hash}"),
        Err(message) => println!("{label} fixture: {message}"),
    }
}

/// Prints the start and format fixtures' lines, each under its `START_FIXTURE_LABELS`.
fn report_start_fixtures(starts: &[Result<String, String>; 8]) {
    for (label, outcome) in START_FIXTURE_LABELS.iter().zip(starts) {
        report_fixture(label, outcome);
    }
}

fn report_shape_fixtures(shapes: &[(&str, Result<String, String>)]) {
    for (label, outcome) in shapes {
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
/// [--format F] [--endings] --out <path>`, `golden record --duos | --duos-seed K | --jlards-seed K |
/// --bg-seed K | --assault-date D --out <path>`.
#[derive(clap::Args)]
pub struct Args {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Fold the hotseat, co-op, handicapped, run-start, dealt, last-boards, Glitch-boards, core, classic, meditative, stinkyscape, vainglorious, played co-op, endings, Jlards, Battlegrounds and Assault fixtures; with --file, replay a recorded traces file too; exit 1 on a divergence.
    Check(CheckArgs),
    /// Retired with the 240 committed golden games (#2578).
    #[command(hide = true)]
    Bless(RetiredArgs),
    /// Record golden seeds with cards forced into both decks, or a Duos, Jlards, Battlegrounds or Assault record.
    Record(RecordArgs),
}

#[derive(clap::Args)]
struct CheckArgs {
    /// The traces to replay, as `golden record` writes them; without it, the hotseat, co-op, handicapped, run-start, dealt, last-boards, Glitch-boards, core, classic, meditative, stinkyscape, vainglorious, played co-op, endings, Jlards, Battlegrounds and Assault fixtures alone.
    #[arg(long, value_name = "PATH")]
    file: Option<PathBuf>,
    /// Replay only this seed (a record's number, as `golden record --seeds` writes it); repeatable; needs --file, and fails if the file lacks it.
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
    #[arg(long, value_name = "A..B", required_unless_present_any = ["duos", "duos_seed", "jlards_seed", "bg_seed", "assault_date"])]
    seeds: Option<String>,
    /// Write the co-op fixture's pinned record (`tests/fixtures/duos-golden.json`).
    #[arg(long, conflicts_with_all = ["seeds", "force", "radiant", "core"])]
    duos: bool,
    /// Play the Duos wave's seed K, decks dealt from Core cards alone.
    #[arg(
        long = "duos-seed",
        value_name = "K",
        conflicts_with_all = ["seeds", "duos", "force", "radiant", "core", "start", "format", "endings"]
    )]
    duos_seed: Option<u32>,
    /// Play the Jlards wave's seed K, without the set preview `fuzz --jlards` runs under, so its pools may draw
    /// differently from the wave's game.
    #[arg(
        long = "jlards-seed",
        value_name = "K",
        conflicts_with_all = ["seeds", "duos", "duos_seed", "force", "radiant", "core", "start", "format", "endings"]
    )]
    jlards_seed: Option<u32>,
    /// Play lobby K of `battlegrounds fuzz`'s default seed, nothing forced, as one Battlegrounds record.
    #[arg(
        long = "bg-seed",
        value_name = "K",
        conflicts_with_all = ["seeds", "duos", "duos_seed", "jlards_seed", "assault_date", "force", "radiant", "core", "start", "format", "endings"]
    )]
    bg_seed: Option<u32>,
    /// Record an Infinite Assault attempt on the day's deal, every level won, as one Assault record.
    #[arg(
        long = "assault-date",
        value_name = "YYYY-MM-DD",
        conflicts_with_all = ["seeds", "duos", "duos_seed", "jlards_seed", "force", "radiant", "core", "start", "format", "endings"]
    )]
    assault_date: Option<String>,
    /// Card ids to put into both decks; a token is forced through a card whose `refs` name it (R279).
    #[arg(long, value_name = "IDS", value_delimiter = ',')]
    force: Vec<String>,
    /// Pin the forced cards Radiant in every recorded game (R4850000); needs --force.
    #[arg(long, requires = "force")]
    radiant: bool,
    /// Deal the decks, and a manufactured board, from Core cards alone.
    #[arg(long)]
    core: bool,
    /// Start every game as the gate's `START` does, not plain: run (a dungeon fight's marks and handicaps),
    /// dealt, last-boards or glitch-boards; its inputs come from the gate's own seed streams (§10.7).
    #[arg(long, value_name = "START", value_parser = parse_start, conflicts_with_all = ["duos", "radiant"])]
    start: Option<StartKind>,
    /// Set every game up in a format (R6369000), its decks dealt from that format's sets: core, classic,
    /// meditative, stinkyscape or vainglorious.
    #[arg(long, value_name = "FORMAT", value_parser = parse_format, conflicts_with = "duos")]
    format: Option<Format>,
    /// Take the fuzz gate's endings channel in every game.
    #[arg(long, conflicts_with = "duos")]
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

/// A record's replayed steps, or the report of its first mismatch.
type Replayed = Result<usize, String>;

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
        let (hotseat, duos, handicap, run_start) =
            (check_hotseat(), check_duos(), check_handicap(), check_run_start());
        report_fixture("hotseat", &hotseat);
        report_fixture("duos", &duos);
        report_fixture("handicap", &handicap);
        report_fixture("run-start", &run_start);
        let starts = check_start_fixtures();
        report_start_fixtures(&starts);
        let shapes = check_shape_fixtures();
        report_shape_fixtures(&shapes);
        let all = [&hotseat, &duos, &handicap, &run_start]
            .into_iter()
            .chain(&starts)
            .chain(shapes.iter().map(|(_, outcome)| outcome))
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
    // Each outcome leads with the seed its record names itself: a `line-N` label is not seed N.
    let outcomes: Vec<Option<(Option<u32>, Replayed)>> = crate::seed_watch::watched(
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
                    let mismatch = mode_mismatch(&seed, "begin", "line", "a JSON line", &error.to_string());
                    return Some((None, Err(mismatch.report())));
                }
            };
            let named = game["seed"].as_str();
            let seed = named.map_or_else(|| format!("line-{}", index + 1), str::to_string);
            if !owned_seeds.is_empty() && !seed_number(&seed).is_some_and(|k| owned_seeds.contains(&k)) {
                return None;
            }
            let outcome = if game["mode"].is_null() {
                replay_game(&seed, &game).map_err(|mut mismatch| {
                    write_diff(&mut mismatch);
                    mismatch.report()
                })
            } else {
                replay_mode(&seed, &game).map_err(|mut mismatch| {
                    write_diff(&mut mismatch);
                    mode_report(&mismatch)
                })
            };
            Some((named.and_then(seed_number), outcome))
        },
    )
    .into_complete_or_exit();

    let mut games = 0usize;
    let mut steps = 0usize;
    let mut failures: Vec<String> = Vec::new();
    let mut missing = args.seeds.clone();
    missing.sort_unstable();
    missing.dedup();
    for (named, outcome) in outcomes.into_iter().flatten() {
        games += 1;
        missing.retain(|k| Some(*k) != named);
        match outcome {
            Ok(n) => steps += n,
            Err(report) => failures.push(report),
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
        println!("{failure}");
    }
    let fixtures = args.seeds.is_empty().then(|| {
        (
            check_hotseat(),
            check_duos(),
            check_handicap(),
            check_run_start(),
            check_start_fixtures(),
            check_shape_fixtures(),
        )
    });
    if let Some((hotseat, duos, handicap, run_start, starts, shapes)) = &fixtures {
        report_fixture("hotseat", hotseat);
        report_fixture("duos", duos);
        report_fixture("handicap", handicap);
        report_fixture("run-start", run_start);
        report_start_fixtures(starts);
        report_shape_fixtures(shapes);
    }
    println!(
        "golden check: {} of {games} games replayed identically ({steps} steps), {} diverged",
        games - failures.len(),
        failures.len()
    );

    if !missing.is_empty() {
        bail!("no golden game in {} matches --seed {missing:?}", file.display());
    }
    if !failures.is_empty() {
        bail!(
            "{} of {games} golden games diverged from their recorded trace",
            failures.len()
        );
    }
    if let Some((hotseat, duos, handicap, run_start, starts, shapes)) = &fixtures
        && let Some(message) = first_failure(
            &[hotseat, duos, handicap, run_start]
                .into_iter()
                .chain(starts)
                .chain(shapes.iter().map(|(_, outcome)| outcome))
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
    /// §19: a game of Jlore Jlards, its decks and handicaps the mode's own.
    pub(crate) jlards: Option<JlardsSetup>,
    /// The policy's stream (§10.7), apart from the game rng.
    pub(crate) policy: String,
    /// R265: picks which seat answers first while both mulligans are open.
    pub(crate) order: String,
    /// The endings channel's stream, if any.
    pub(crate) endings: Option<String>,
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
            jlards: None,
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
            jlards: None,
            policy: format!("jackioh-fuzz-policy-{k}"),
            order: format!("jackioh-fuzz-policy-order-{k}"),
            endings: None,
        });
    }
    bail!("{}", not_a_golden_seed(k))
}

/// The Jlards wave's seed `k`: the gate's setup and streams (§19), no endings channel.
fn jlards_spec(k: u32) -> GameSpec {
    let setup = GameSetup::jlards(k);
    let options = setup.create_options((Vec::new(), Vec::new()));
    GameSpec {
        seed: options.seed,
        decks: options.decks,
        handicaps: options.handicaps,
        deck_marks: options.deck_marks,
        dealt: options.dealt,
        last_boards: options.last_boards,
        glitch_boards: options.glitch_boards,
        format: options.format,
        jlards: options.jlards,
        policy: setup.stream("policy-"),
        order: setup.stream("policy-order-"),
        endings: None,
    }
}

/// `golden record --jlards-seed K`: that game, one line.
fn run_record_jlards_seed(seed: u32, out: &Path) -> Result<()> {
    let game = record_game(jlards_spec(seed), &[])?;
    let mut text = serde_json::to_string(&game)?;
    text.push('\n');
    fs::write(out, text).with_context(|| format!("writing {}", out.display()))?;
    let folded = game.steps.last().map_or("", |step| step.s.as_str());
    println!(
        "golden record: wrote Jlards seed {seed}'s record ({} steps, ends on {folded}) to {}",
        game.steps.len(),
        out.display()
    );
    if seed == JLARDS_SEED && folded != JLARDS_HASH {
        println!("note: JLARDS_HASH is {JLARDS_HASH}; refresh it in golden.rs if this change is deliberate");
    }
    Ok(())
}

/// `golden record --bg-seed K`: that lobby, one line.
fn run_record_bg_seed(seed: u32, out: &Path) -> Result<()> {
    let game = bg_line(seed).map_err(|error| anyhow!("lobby {seed}: {error}"))?;
    let mut text = serde_json::to_string(&game)?;
    text.push('\n');
    fs::write(out, text).with_context(|| format!("writing {}", out.display()))?;
    let folded = game.steps.last().map_or("", |step| step.s.as_str());
    println!(
        "golden record: wrote Battlegrounds lobby {seed}'s record ({} steps, ends on {folded}) to {}",
        game.steps.len(),
        out.display()
    );
    if seed == BG_SEED && folded != BG_HASH {
        println!("note: BG_HASH is {BG_HASH}; refresh it in golden.rs if this change is deliberate");
    }
    Ok(())
}

/// `golden record --assault-date D`: that day's attempt, one line.
fn run_record_assault_date(date: &str, out: &Path) -> Result<()> {
    let game = assault_line(date).map_err(|error| anyhow!("assault day {date}: {error}"))?;
    let mut text = serde_json::to_string(&game)?;
    text.push('\n');
    fs::write(out, text).with_context(|| format!("writing {}", out.display()))?;
    let folded = game.steps.last().map_or("", |step| step.s.as_str());
    println!(
        "golden record: wrote {date}'s Assault record ({} steps, ends on {folded}) to {}",
        game.steps.len(),
        out.display()
    );
    if date == ASSAULT_DATE && folded != ASSAULT_HASH {
        println!(
            "note: ASSAULT_HASH is {ASSAULT_HASH}; refresh it in golden.rs if this change is deliberate"
        );
    }
    Ok(())
}

fn not_a_golden_seed(k: u32) -> String {
    format!(
        "seed {k} is not a golden seed: {PLAIN_FIRST}–{PLAIN_LAST} are fuzz.test.ts's games and \
         {HANDICAP_FIRST}–{HANDICAP_LAST} fuzz-handicap.test.ts's (SURFACE §13.1)"
    )
}

/// What `--start`, `--format` and `--endings` set a game up with (#7332, #8559).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Start {
    pub(crate) kind: StartKind,
    pub(crate) format: Option<Format>,
    pub(crate) endings: bool,
}

impl Start {
    /// Dealt as `spec_for_seed_from` deals: the channel does not change the deal.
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
    let handicapped = (HANDICAP_FIRST..=HANDICAP_LAST).contains(&k);
    let setup = GameSetup::pinned(k, handicapped, start.kind, start.format);
    let endings = start.endings.then(|| setup.stream("endings-steps-"));
    if start.is_plain() {
        return Ok(GameSpec { endings, ..plain });
    }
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
        jlards: options.jlards,
        policy: plain.policy,
        order: plain.order,
        endings,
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
    #[serde(skip_serializing_if = "Option::is_none")]
    jlards: Option<JlardsSetup>,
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

/// Plays `spec`'s game to its end or `STEP_CAP`, seats answering in the order its `order` stream draws and
/// acting as its `policy` stream draws, or as `steer` (R3935001) or its endings channel says. It hashes
/// nothing: the begun game goes to `begun`, and each action to `step` with the state it met and the state and
/// events `reduce` made of it. Returns what `begun` made and the last state.
pub(crate) fn play_game<B>(
    spec: &GameSpec,
    steer: &[String],
    begun: impl FnOnce(&GameState, &[GameEvent]) -> B,
    mut step: impl FnMut(&GameState, Action, &GameState, &[GameEvent]),
) -> Result<(B, GameState)> {
    let args = CreateGameArgs {
        seed: spec.seed.clone(),
        decks: spec.decks.clone(),
        handicaps: spec.handicaps.clone(),
        deck_marks: spec.deck_marks.clone(),
        dealt: spec.dealt.clone(),
        last_boards: spec.last_boards.clone(),
        glitch_boards: spec.glitch_boards.clone(),
        format: spec.format,
        jlards: spec.jlards,
        ..CreateGameArgs::default()
    };
    let game = begin_game(&create_game(&args));
    if let Some(error) = game.error {
        bail!("{}: beginGame refused: {error}", spec.seed);
    }
    let mut state = game.state;
    let opening = begun(&state, &game.events);

    let mut policy = Rng::new(&spec.policy, 0);
    let mut order = Rng::new(&spec.order, 0);
    let mut endings = spec.endings.as_deref().map(|stream| Rng::new(stream, 0));
    let mut n = 0;

    while state.result.is_none() && n < STEP_CAP {
        let player = actor_of(&state, &mut order);
        let sent = endings
            .as_mut()
            .and_then(|rng| endings_action(&state, player, rng));
        let from_channel = sent.is_some();
        let (player, chosen) = match sent {
            Some(sent) => sent,
            None => {
                let chosen = steered_action(&state, player, steer)
                    .or_else(|| choose_action(&state, player, &mut policy))
                    .ok_or_else(|| {
                        anyhow!(
                            "{} step {n}: no legal action for {player} while the game is live (turn {}): R82 \
                             auto-ends a turn with nothing left to do, so this is a stall",
                            spec.seed,
                            state.turn
                        )
                    })?;
                (player, chosen)
            }
        };
        let action = Action::new(chosen, player, format!("golden-{n}"));
        let result = reduce(&state, &action);
        if let Some(error) = result.error {
            bail!(
                "{} step {n}: {} \"{}\" but reduce refused it: {error}",
                spec.seed,
                if from_channel {
                    "the endings channel sent"
                } else {
                    "legalActions offered"
                },
                action.action_type()
            );
        }
        // R9991001: the verdicts go with the action, so a build with another judge folds the same game.
        let action = jackioh_engine::subsystems::recorded(action, &result.state);
        step(&state, action, &result.state, &result.events);
        state = result.state;
        n += 1;
    }

    Ok((opening, state))
}

fn record_game(spec: GameSpec, steer: &[String]) -> Result<GameLine> {
    let mut steps: Vec<StepLine> = Vec::new();
    let (begin, state) = play_game(&spec, steer, hashes_of, |before, action, after, events| {
        // The acting seat's, which the channel may switch.
        let l = fnv1a32_utf16(&legal_text(before, action.player_id));
        let Hashes { s, v, e } = hashes_of(after, events);
        steps.push(StepLine {
            a: action,
            l,
            s,
            v,
            e,
        });
    })?;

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
            jlards: spec.jlards,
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
            // A held single-player set's card, deckable only while previewed, carries what no deck set's does.
            .min_by_key(|(id, carrier)| (HELD_SINGLE_PLAYER_SETS.contains(&carrier.set), *id))
            .map(|(id, _)| id.clone())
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
pub(crate) fn radiant_marks(count: usize) -> Option<PerPlayerOpt<Vec<DeckMark>>> {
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

/// Seed k's game set up as `start` says, `forced` first in both decks and Radiant there when `radiant`
/// (R4850000).
pub(crate) fn forced_spec(
    k: u32,
    forced: &[String],
    radiant: bool,
    start: Start,
    pools: Option<&CorePools>,
) -> Result<GameSpec> {
    let mut spec = match pools {
        Some(((fuzz, handicap), (board, fusable))) => {
            spec_for_start_with(k, start, forced.len(), (fuzz, handicap), Some((board, fusable)))?
        }
        None => spec_for_start_from(k, start, forced.len(), &SHIPPED_FUZZ_POOL, &SHIPPED_HANDICAP_POOL)?,
    };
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
    if radiant {
        spec.deck_marks = radiant_marks(forced.len());
    }
    Ok(spec)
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
    record_seeds_with(seeds, force, steer, radiant, false, Start::default(), out)
}

/// `record_seeds` dealing from Core cards alone when `core`, and set up as `start` says (#7332).
pub(crate) fn record_seeds_with(
    seeds: &[u32],
    force: &[String],
    steer: &[String],
    radiant: bool,
    core: bool,
    start: Start,
    out: &Path,
) -> Result<Recorded> {
    if radiant && start.kind != StartKind::Plain {
        bail!("--radiant pins marks a --start game draws for itself; use one of them (R4850000)");
    }
    let forced = resolve_force(force)?;
    let pools: Option<CorePools> = core.then(|| {
        (
            (core_only(&SHIPPED_FUZZ_POOL), core_only(&SHIPPED_HANDICAP_POOL)),
            core_board_pools(),
        )
    });
    let games: Vec<GameLine> = seeds
        .par_iter()
        .map(|&k| record_game(forced_spec(k, &forced, radiant, start, pools.as_ref())?, steer))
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

/// Core decks, one shuffle per duel, each seat its handicap's size (R184): one four-seat shuffle cannot fill
/// an AI team's larger decks from Core.
fn duos_core_decks(seed: u32, handicaps: &DuosHandicaps) -> Result<DuosDecks> {
    let pool = core_only(&SHIPPED_FUZZ_POOL);
    let mut decks = DuosDecks::default();
    for duel in 0..DUOS_DUELS {
        let mut rng = Rng::new(&format!("{DUOS_PLAYED_DECKS_STREAM}{seed}-duel{duel}"), 0);
        let mut shuffled = rng.shuffle(pool.as_slice()).into_iter();
        for player in PLAYER_IDS {
            let seat = DuosSeat::of(duel, player);
            let size = handicaps
                .get(seat)
                .map_or(DECK_SIZE, |handicap| handicap.deck_size);
            let size = usize::try_from(size).context("a negative deck size")?;
            let deck = deal_deck(&mut shuffled, size);
            if deck.len() < size {
                bail!(
                    "duos seed {seed}: {} Core cards do not deal {seat} a deck of {size} beside its duel's other seat",
                    pool.len()
                );
            }
            match seat {
                DuosSeat::A1 => decks.a1 = deck,
                DuosSeat::A2 => decks.a2 = deck,
                DuosSeat::B1 => decks.b1 = deck,
                DuosSeat::B2 => decks.b2 = deck,
            }
        }
    }
    Ok(decks)
}

/// The Duos wave's seed `seed` on `duos_core_decks`, played by `play_duos_policy`.
pub(crate) fn duos_played_record(seed: u32) -> Result<DuosReplayInput> {
    let mut options = duos_options_dealt(seed, |_| DuosDecks::default());
    options.decks = duos_core_decks(seed, &options.handicaps.clone().unwrap_or_default())?;
    let log = play_duos_policy(seed, &options, DUOS_PLAYED_NONCE_PREFIX)
        .map_err(|error| anyhow!("duos seed {seed}: {error}"))?;
    Ok(DuosReplayInput { options, log })
}

/// `golden record --duos-seed K`, as `run_record_duos` writes.
fn run_record_duos_seed(seed: u32, out: &Path) -> Result<()> {
    let record = duos_played_record(seed)?;
    let folded = duos_fold(&record);
    if let Some(step) = folded.refused_at {
        let action = serde_json::to_string(&record.log[step]).unwrap_or_default();
        bail!(
            "duos seed {seed}'s record refuses an action on its fold: step {step} action {action}; nothing written"
        );
    }
    let mut text = serde_json::to_string(&record).context("serializing the co-op record")?;
    text.push('\n');
    fs::write(out, text).with_context(|| format!("writing {}", out.display()))?;
    println!(
        "golden record: wrote duos seed {seed}'s played record ({} actions, folds to {}) to {}",
        record.log.len(),
        folded.hash,
        out.display()
    );
    if seed == DUOS_PLAYED_SEED && folded.hash != DUOS_PLAYED_HASH {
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
    if let Some(seed) = args.duos_seed {
        return run_record_duos_seed(seed, &args.out);
    }
    if let Some(seed) = args.jlards_seed {
        return run_record_jlards_seed(seed, &args.out);
    }
    if let Some(seed) = args.bg_seed {
        return run_record_bg_seed(seed, &args.out);
    }
    if let Some(date) = &args.assault_date {
        return run_record_assault_date(date, &args.out);
    }
    let range = args.seeds.as_deref().context(
        "golden record needs --seeds A..B, --duos, --duos-seed K, --jlards-seed K, --bg-seed K or \
             --assault-date D",
    )?;
    let seeds = parse_seed_range(range)?;
    let start = Start {
        kind: args.start.unwrap_or_default(),
        format: args.format,
        endings: args.endings,
    };
    let recorded = record_seeds_with(
        &seeds,
        &args.force,
        &[],
        args.radiant,
        args.core,
        start,
        &args.out,
    )?;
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
            check_duos_text(DUOS_FIXTURE, DUOS_HASH),
            Ok(DUOS_HASH.to_string())
        );
        assert_eq!(check_duos(), Ok(DUOS_HASH.to_string()));
    }

    /// #7130: a no-file fixture that answers a pick from a random pool is moved by the next card that joins the
    /// pool in any set (R380), whatever its decks hold. Folding all seventeen with every pool rotated, as the pool
    /// probe does, holds them to records that no such card moves, in every pull request.
    #[test]
    fn every_no_file_fixture_folds_to_its_pinned_hash_with_every_pool_rotated() {
        use jackioh_engine::config::POOL_PROBE_SHIFT;
        use jackioh_engine::testkit::golden::HOTSEAT_HASH;
        register_all();
        let _rotated = jackioh_engine::testkit::hold_pool_shift(POOL_PROBE_SHIFT);
        assert_eq!(check_hotseat(), Ok(HOTSEAT_HASH.to_string()));
        assert_eq!(check_duos(), Ok(DUOS_HASH.to_string()));
        assert_eq!(check_handicap(), Ok(HANDICAP_HASH.to_string()));
        assert_eq!(check_run_start(), Ok(RUN_START_HASH.to_string()));
        assert_eq!(check_dealt(), Ok(DEALT_HASH.to_string()));
        assert_eq!(check_last_boards(), Ok(LAST_BOARDS_HASH.to_string()));
        assert_eq!(check_glitch_boards(), Ok(GLITCH_BOARDS_HASH.to_string()));
        assert_eq!(check_core(), Ok(CORE_HASH.to_string()));
        assert_eq!(check_classic(), Ok(CLASSIC_HASH.to_string()));
        assert_eq!(check_meditative(), Ok(MEDITATIVE_HASH.to_string()));
        assert_eq!(check_stinkyscape(), Ok(STINKYSCAPE_HASH.to_string()));
        assert_eq!(check_vainglorious(), Ok(VAINGLORIOUS_HASH.to_string()));
        assert_eq!(check_duos_played(), Ok(DUOS_PLAYED_HASH.to_string()));
        assert_eq!(check_endings(), Ok(ENDINGS_HASH.to_string()));
        assert_eq!(check_jlards(), Ok(JLARDS_HASH.to_string()));
        assert_eq!(check_bg(), Ok(BG_HASH.to_string()));
        assert_eq!(check_assault(), Ok(ASSAULT_HASH.to_string()));
    }

    /// The Assault state holds none of the day's deal, so each step's hash takes in the fight's setup.
    #[test]
    fn a_changed_assault_deal_moves_the_assault_hash() {
        register_all();
        let game: Value = serde_json::from_str(ASSAULT_FIXTURE.trim()).expect("the fixture");
        let content = browser_content().expect("the browser's content");
        let mut day = assault_day(ASSAULT_DATE, &content).expect("the day deals");
        let replayed = replay_assault("seed", &game, &day).map_err(|mismatch| mode_report(&mismatch));
        assert_eq!(replayed, Ok(40));
        let changed = &mut day.levels[2].deck[0];
        let other = if changed == "core-001" {
            "core-002"
        } else {
            "core-001"
        };
        *changed = other.to_string();
        let mismatch = replay_assault("seed", &game, &day).unwrap_err();
        // Level 3's `fight`, after two levels of two steps each.
        assert_eq!((mismatch.step.as_str(), mismatch.which), ("4", "s"));
        assert_eq!(mismatch.action.as_deref(), Some(r#"{"kind":"fight"}"#));
    }

    #[test]
    fn a_bg_record_with_a_refused_action_is_named_with_seed_step_and_action() {
        register_all();
        let mut game: Value = serde_json::from_str(BG_FIXTURE.trim()).expect("the fixture");
        game["steps"][2]["a"]["step"] = serde_json::json!({"type": "seat", "seat": 99, "bot": null});
        let action = game["steps"][2]["a"].to_string();
        let error = check_mode_text(BG_MODE, &game.to_string(), BG_HASH).unwrap_err();
        let named = format!("seed fuzz-{BG_SEED} step 2: `refused` expected applied, Rust has ");
        assert!(error.contains(&named), "{error}");
        assert!(error.contains(&format!("action: {action}")), "{error}");
        assert!(!error.contains("TS side"), "{error}");
    }

    #[test]
    fn a_mode_fixture_of_another_mode_cut_short_or_doctored_is_refused() {
        register_all();
        let seed = format!("seed fuzz-{BG_SEED}");
        let error = check_mode_text(BG_MODE, BG_FIXTURE, "00000000").unwrap_err();
        assert!(error.contains(&seed) && error.contains(BG_HASH), "{error}");
        assert!(error.contains("not 00000000"), "{error}");
        let error = check_mode_text(ASSAULT_MODE, BG_FIXTURE, BG_HASH).unwrap_err();
        assert!(error.contains("not a record of that mode"), "{error}");
        let mut game: Value = serde_json::from_str(ASSAULT_FIXTURE.trim()).expect("the fixture");
        let mut ended = game.clone();
        ended["end"]["turns"] = Value::from(0);
        let error = check_mode_text(ASSAULT_MODE, &ended.to_string(), ASSAULT_HASH).unwrap_err();
        assert!(error.contains("step end: `end` expected"), "{error}");
        // The first two steps alone: a record of an attempt still running.
        game["steps"].as_array_mut().expect("steps").truncate(2);
        let last = game["steps"][1]["s"].as_str().expect("a hash").to_string();
        game["end"] = serde_json::json!({"phase": "briefing", "level": 2, "beaten": [1], "turns": 10});
        let error = check_mode_text(ASSAULT_MODE, &game.to_string(), &last).unwrap_err();
        assert!(error.contains("not a finished game"), "{error}");
        game["steps"] = serde_json::json!([]);
        let error = check_mode_text(ASSAULT_MODE, &game.to_string(), &last).unwrap_err();
        assert!(error.contains("has no steps"), "{error}");
        let mismatch = replay_mode("seed", &serde_json::json!({"mode": "chess"})).unwrap_err();
        assert_eq!((mismatch.which, mismatch.actual.as_str()), ("line", "\"chess\""));
    }

    #[test]
    fn the_jlards_fixture_replays_and_ends_on_its_pinned_hash() {
        register_all();
        assert_eq!(check_jlards(), Ok(JLARDS_HASH.to_string()));
        let game: Value = serde_json::from_str(JLARDS_FIXTURE.trim()).expect("the fixture");
        assert_eq!(
            game["seed"].as_str(),
            Some(format!("jackioh-fuzz-{JLARDS_SEED}").as_str())
        );
    }

    #[test]
    fn a_doctored_jlards_hash_fails_naming_seed_and_both_hashes() {
        register_all();
        let seed = format!("seed jackioh-fuzz-{JLARDS_SEED}");
        let error = check_start_text("jlards", JLARDS_FIXTURE, "00000000", &["jlards"]).unwrap_err();
        assert!(error.contains(&seed), "{error}");
        assert!(error.contains(JLARDS_HASH), "{error}");
        assert!(error.contains("not 00000000"), "{error}");

        let mut game: Value = serde_json::from_str(JLARDS_FIXTURE.trim()).expect("the fixture");
        game["steps"][4]["s"] = Value::from("00000000");
        let error = check_start_text("jlards", &game.to_string(), JLARDS_HASH, &["jlards"]).unwrap_err();
        assert!(error.contains(&format!("{seed} step 4")), "{error}");
    }

    #[test]
    fn a_record_without_the_jlards_key_is_refused_as_the_jlards_fixture() {
        register_all();
        let mut game: Value = serde_json::from_str(JLARDS_FIXTURE.trim()).expect("the fixture");
        game["args"].as_object_mut().expect("args").remove("jlards");
        let error = check_start_text("jlards", &game.to_string(), JLARDS_HASH, &["jlards"]).unwrap_err();
        assert!(error.contains("no jlards in its args"), "{error}");
        assert!(
            error.contains(&format!("seed jackioh-fuzz-{JLARDS_SEED}")),
            "{error}"
        );
    }

    #[test]
    fn duos_doctored_hash_is_named_with_seed() {
        register_all();
        let error = check_duos_text(DUOS_FIXTURE, "00000000").unwrap_err();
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
        let error = check_duos_text(&text, DUOS_HASH).unwrap_err();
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
    fn the_played_duos_fixture_folds_to_its_pinned_hash() {
        register_all();
        assert_eq!(check_duos_played(), Ok(DUOS_PLAYED_HASH.to_string()));
    }

    #[test]
    fn played_duos_fixture_is_core_dealt_hard_tier_and_plays_cards() {
        use jackioh_engine::{AI_DIFFICULTY, Difficulty, duos_ai_team};
        let game: DuosReplayInput = serde_json::from_str(DUOS_PLAYED_FIXTURE).expect("the fixture");
        let options = &game.options;
        assert_eq!(options.seed, format!("jackioh-duos-fuzz-{DUOS_PLAYED_SEED}"));
        let teams = options.teams.as_ref().expect("team rules");
        assert_eq!(teams.a, DUOS_HUMAN_TEAM);
        assert_eq!(teams.b, duos_ai_team(Difficulty::Hard));
        let handicaps = options.handicaps.as_ref().expect("handicaps");
        let hard = AI_DIFFICULTY[Difficulty::Hard];
        assert_eq!((handicaps.a1, handicaps.a2), (None, None));
        assert_eq!((handicaps.b1, handicaps.b2), (Some(hard), Some(hard)));
        for seat in [DuosSeat::A1, DuosSeat::A2, DuosSeat::B1, DuosSeat::B2] {
            let deck = options.decks.of(seat);
            let size = handicaps
                .get(seat)
                .map_or(DECK_SIZE, |handicap| handicap.deck_size);
            assert_eq!(deck.len(), usize::try_from(size).unwrap(), "{seat}");
            assert!(deck.iter().all(|id| id.starts_with("core-")), "{seat}: {deck:?}");
        }
        assert_eq!(played_duos_gap(&game), None);
        let answered = game.log.iter().any(|action| {
            matches!(
                action.body,
                DuosActionBody::Duel {
                    body: ActionBody::Answer { .. }
                }
            )
        });
        assert!(answered, "the played record answers no prompt");
        assert!(
            game.log
                .iter()
                .all(|action| action.nonce.starts_with(DUOS_PLAYED_NONCE_PREFIX)),
            "a nonce outside {DUOS_PLAYED_NONCE_PREFIX}"
        );
    }

    #[test]
    fn played_duos_core_decks_fill_each_seat_with_no_card_twice_in_a_duel() {
        use jackioh_engine::{AI_DIFFICULTY, Difficulty};
        register_all();
        let hard = AI_DIFFICULTY[Difficulty::Hard];
        let handicaps = DuosHandicaps {
            b1: Some(hard),
            b2: Some(hard),
            ..DuosHandicaps::default()
        };
        let decks = duos_core_decks(DUOS_PLAYED_SEED, &handicaps).expect("Core deals both duels");
        let size = usize::try_from(hard.deck_size).unwrap();
        assert!(size > usize::try_from(DECK_SIZE).unwrap());
        for (team_a, team_b) in [(&decks.a1, &decks.b1), (&decks.a2, &decks.b2)] {
            assert_eq!(team_a.len(), usize::try_from(DECK_SIZE).unwrap());
            assert_eq!(team_b.len(), size);
            assert!(
                team_a.iter().all(|id| !team_b.contains(id)),
                "{team_a:?} {team_b:?}"
            );
        }
        let four_seats = 2 * usize::try_from(DECK_SIZE).unwrap() + 2 * size;
        assert!(core_only(&SHIPPED_FUZZ_POOL).len() < four_seats);
    }

    #[test]
    fn played_duos_doctored_hash_is_named_with_seed_and_both_hashes() {
        register_all();
        let error = check_duos_played_text(DUOS_PLAYED_FIXTURE, "00000000").unwrap_err();
        assert!(
            error.contains(&format!("seed jackioh-duos-fuzz-{DUOS_PLAYED_SEED}")),
            "{error}"
        );
        assert!(error.contains(DUOS_PLAYED_HASH), "{error}");
        assert!(error.contains("not 00000000"), "{error}");
        assert!(error.contains("played co-op fixture"), "{error}");
    }

    #[test]
    fn played_duos_refused_action_is_named_with_seed_step_and_action() {
        register_all();
        let mut game: DuosReplayInput = serde_json::from_str(DUOS_PLAYED_FIXTURE).expect("the fixture");
        // An action after the game's end: the fold refuses it.
        let mut late = game.log[game.log.len() - 1].clone();
        late.nonce = "doctored".into();
        let step = game.log.len();
        game.log.push(late.clone());
        let text = serde_json::to_string(&game).expect("the doctored game");
        let error = check_duos_played_text(&text, DUOS_PLAYED_HASH).unwrap_err();
        assert!(
            error.contains(&format!("seed jackioh-duos-fuzz-{DUOS_PLAYED_SEED}")),
            "{error}"
        );
        assert!(error.contains(&format!("step {step}")), "{error}");
        assert!(
            error.contains(&serde_json::to_string(&late).expect("the action")),
            "{error}"
        );
    }

    #[test]
    fn a_human_rules_or_unplayed_duos_record_is_refused_by_the_played_check() {
        register_all();
        let error = check_duos_played_text(DUOS_FIXTURE, DUOS_HASH).unwrap_err();
        assert!(error.contains("humans' rules"), "{error}");
        assert!(error.contains("seed golden-duos-1"), "{error}");
        let played: DuosReplayInput = serde_json::from_str(DUOS_PLAYED_FIXTURE).expect("the fixture");
        let mut unhandicapped = played.clone();
        unhandicapped.options.handicaps = None;
        assert_eq!(
            played_duos_gap(&unhandicapped),
            Some("team B's seats carry no AI handicap")
        );
        let mut unplayed = played.clone();
        unplayed.log.retain(|action| {
            !matches!(
                action.body,
                DuosActionBody::Duel {
                    body: ActionBody::Play { .. }
                }
            )
        });
        assert_eq!(played_duos_gap(&unplayed), Some("no card is played"));
        let mut unpassed = played;
        unpassed
            .log
            .retain(|action| !matches!(action.body, DuosActionBody::Pass { .. }));
        assert_eq!(played_duos_gap(&unpassed), Some("no seat passes"));
    }

    #[test]
    fn endings_fixture_ends_through_the_channel_on_its_pinned_hash() {
        register_all();
        assert_eq!(check_endings(), Ok(ENDINGS_HASH.to_string()));
        let game: Value = serde_json::from_str(ENDINGS_FIXTURE.trim()).expect("the fixture");
        assert_eq!(
            game["seed"].as_str(),
            Some(format!("jackioh-fuzz-{ENDINGS_FIXTURE_SEED}").as_str())
        );
        let reason = game["end"]["reason"].as_str().unwrap_or_default();
        assert!(ENDINGS_TERMINAL_REASONS.contains(&reason), "{reason}");
        let args = game["args"].as_object().expect("args");
        let mut keys: Vec<&str> = args.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(keys, ["decks", "handicaps", "seed"]);
    }

    #[test]
    fn endings_doctored_end_hash_is_named_with_seed_and_both_hashes() {
        register_all();
        let error = check_endings_text(ENDINGS_FIXTURE, "00000000").unwrap_err();
        assert!(
            error.contains(&format!("seed jackioh-fuzz-{ENDINGS_FIXTURE_SEED}")),
            "{error}"
        );
        assert!(
            error.contains(&format!("ends on {ENDINGS_HASH}, not 00000000")),
            "{error}"
        );
    }

    #[test]
    fn a_record_that_does_not_end_through_the_channel_is_refused_by_the_endings_check() {
        register_all();
        let error = check_endings_text(DEALT_FIXTURE, DEALT_HASH).unwrap_err();
        assert!(
            error.contains("does not end through the endings channel"),
            "{error}"
        );
        assert!(error.contains("seed jackioh-fuzz-"), "{error}");
    }

    #[test]
    fn endings_takes_the_gate_stream_and_leaves_the_deal_alone() {
        register_all();
        let endings = Start {
            endings: true,
            ..Start::default()
        };
        for (k, stream) in [
            (7, "jackioh-fuzz-endings-steps-7"),
            (224, "jackioh-fuzz-handicap-endings-steps-224"),
        ] {
            let plain =
                spec_for_start_from(k, Start::default(), 0, &SHIPPED_FUZZ_POOL, &SHIPPED_HANDICAP_POOL)
                    .expect("plain");
            let channel = spec_for_start_from(k, endings, 0, &SHIPPED_FUZZ_POOL, &SHIPPED_HANDICAP_POOL)
                .expect("endings");
            assert_eq!(plain.endings, None);
            assert_eq!(channel.endings.as_deref(), Some(stream));
            assert_eq!(
                (&channel.seed, &channel.decks, &channel.policy, &channel.order),
                (&plain.seed, &plain.decks, &plain.policy, &plain.order)
            );
            assert_eq!(channel.handicaps, plain.handicaps);
        }
    }

    #[test]
    fn every_gate_shape_label_is_a_fixture_golden_check_folds() {
        register_all();
        let mut folded: Vec<(&str, Result<String, String>)> =
            vec![("duos", check_duos()), ("run-start", check_run_start())];
        folded.extend(START_FIXTURE_LABELS.into_iter().zip(check_start_fixtures()));
        folded.extend(check_shape_fixtures());
        for (shape, labels) in GATE_SHAPE_FIXTURES {
            for label in labels {
                let outcome = folded
                    .iter()
                    .find(|(name, _)| name == label)
                    .map(|(_, outcome)| outcome);
                assert!(
                    matches!(outcome, Some(Ok(_))),
                    "shape {shape}: fixture {label} is not one golden check folds clean: {outcome:?}"
                );
            }
        }
    }

    #[test]
    fn the_handicap_fixture_replays_and_ends_on_its_pinned_hash() {
        register_all();
        assert_eq!(
            check_start_text("handicap", HANDICAP_FIXTURE, HANDICAP_HASH, &[]),
            Ok(HANDICAP_HASH.to_string())
        );
        assert_eq!(check_handicap(), Ok(HANDICAP_HASH.to_string()));
    }

    #[test]
    fn a_doctored_handicap_hash_fails_naming_seed_and_both_hashes() {
        register_all();
        let error = check_start_text("handicap", HANDICAP_FIXTURE, "00000000", &[]).unwrap_err();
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
        let error = check_start_text("handicap", &game.to_string(), HANDICAP_HASH, &[]).unwrap_err();
        let seed = format!("jackioh-fuzz-handicap-{HANDICAP_FIXTURE_SEED}");
        assert!(error.contains(&seed), "{error}");
        assert!(error.contains("step 3"), "{error}");
    }

    #[test]
    fn the_run_start_fixture_replays_and_ends_on_its_pinned_hash() {
        register_all();
        assert_eq!(
            check_start_text("run-start", RUN_START_FIXTURE, RUN_START_HASH, &RUN_START_KEYS),
            Ok(RUN_START_HASH.to_string())
        );
        assert_eq!(check_run_start(), Ok(RUN_START_HASH.to_string()));
    }

    #[test]
    fn a_doctored_run_start_hash_fails_naming_seed_and_both_hashes() {
        register_all();
        let error =
            check_start_text("run-start", RUN_START_FIXTURE, "00000000", &RUN_START_KEYS).unwrap_err();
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
        let error =
            check_start_text("run-start", &game.to_string(), RUN_START_HASH, &RUN_START_KEYS).unwrap_err();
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
        for key in RUN_START_KEYS {
            for doctored in [Value::Null, serde_json::json!(["not an object"])] {
                let mut game: Value = serde_json::from_str(RUN_START_FIXTURE).expect("the fixture");
                game["args"][key] = doctored;
                let error = check_start_text("run-start", &game.to_string(), RUN_START_HASH, &RUN_START_KEYS)
                    .unwrap_err();
                assert!(error.contains(&format!("no {key} in its args")), "{error}");
            }
        }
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
    const START_FIXTURES: [(&str, &str, &str, &str, u32); 8] = [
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
        (
            "vainglorious",
            VAINGLORIOUS_FIXTURE,
            VAINGLORIOUS_HASH,
            "format",
            VAINGLORIOUS_FIXTURE_SEED,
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
            let sets: &[SetName] = match label {
                "stinkyscape" => Format::Stinkyscape.sets(),
                "vainglorious" => Format::Vainglorious.sets(),
                _ => &[SetName::Core],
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
                let start = Start {
                    kind,
                    format: None,
                    endings: false,
                };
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
            endings: false,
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
            bad_format.contains("core, classic, meditative, stinkyscape, vainglorious"),
            "{bad_format}"
        );
    }

    #[test]
    fn a_handicap_fixture_with_no_steps_fails() {
        register_all();
        let mut game: Value = serde_json::from_str(HANDICAP_FIXTURE).expect("the fixture");
        game["steps"] = Value::Array(Vec::new());
        let error = check_start_text("handicap", &game.to_string(), HANDICAP_HASH, &[]).unwrap_err();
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
        let handicaps = shipped.handicaps.as_ref().unwrap();
        let sizes = [handicaps.p1, handicaps.p2]
            .map(|held| usize::try_from(held.map_or(DECK_SIZE, |held| held.deck_size)).unwrap());
        assert_ne!(sizes[0], sizes[1], "one seat holds the big deck");
        assert_eq!([shipped.decks.0.len(), shipped.decks.1.len()], sizes);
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
        let (mut resolved, mut resolved_radiant) = (0usize, 0usize);
        for k in 1..=40 {
            record_seeds(&[k], &ids(&["core-002"]), &[], true, &out).expect("recorded");
            let text = fs::read_to_string(&out).expect("the traces");
            let _ = fs::remove_file(&out);
            assert_eq!(text.lines().count(), 1, "seed {k}");
            let game: Value = serde_json::from_str(&text).expect("a game");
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
                break;
            }
        }
        assert!(resolved > 0, "the control: the forced games play the card");
        assert!(
            resolved_radiant > 0,
            "none of the Radiant batch's games resolves it Radiant"
        );
    }

    #[test]
    fn a_steered_recording_holds_the_played_game_and_replays() {
        register_all();
        let steer = ids(&["stinkyscapeplus-065", "meditativeplus-021", "classicplus-071"]);
        let out = std::env::temp_dir().join(format!("jackioh-steered-test-{}.jsonl", std::process::id()));
        record_seeds(&[1], &steer, &steer, false, &out).expect("recorded");
        let text = fs::read_to_string(&out).expect("the traces");
        let _ = fs::remove_file(&out);
        let game: Value = serde_json::from_str(&text).expect("a game");
        let seed = game["seed"].as_str().expect("a seed").to_string();
        assert!(replay_game(&seed, &game).is_ok(), "the game replays: {seed}");
        let recorded: Vec<Action> = game["steps"]
            .as_array()
            .expect("steps")
            .iter()
            .map(|step| serde_json::from_value(step["a"].clone()).expect("an action"))
            .collect();
        let forced = resolve_force(&steer).expect("forced");
        let played = |steer: &[String]| {
            let spec = forced_spec(1, &forced, false, Start::default(), None).expect("a spec");
            let mut actions = Vec::new();
            play_game(&spec, steer, |_, _| (), |_, action, _, _| actions.push(action)).expect("played");
            actions
        };
        assert_eq!(recorded, played(&steer));
        assert_ne!(recorded, played(&[]), "the steer changes seed 1's game");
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
}
