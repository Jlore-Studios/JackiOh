//! `cargo jackioh fuzz` (SURFACE §12): the M4 gate (BUILD "M4 gate", SPEC §10.9, REVIEW B8), and with
//! `--handicap` its handicapped wave (SPEC §9.9, R180–R184, R187).
//!
//! # The gate
//!
//! 1,000 games per wave (seeds 1–1000), decks drawn at random from all implemented cards, played by the
//! policy. Four assertions per seed, in order:
//!   1. NO THROW: playing the game out never panics.
//!   2. TERMINATION: the game reaches a real `state.result` (hero death, both heroes dead, or the R2
//!      turn cap at TURN_CAP_PLAYER_TURNS player-turns) inside a bounded number of actions; hitting the
//!      bound is a reported failure, so a loop fails loudly instead of hanging CI.
//!   3. REPLAY EQUALITY: folding `(seed, decks, log)` in a fresh `create_game` reproduces the same
//!      state hash, with no rejected actions (§9.3). A game's end is played
//!      once, from the restored checkpoint (#9389).
//!   4. FAILURE DETAIL: every card id in the failing seed's two decks is named in the report.
//!
//! At every step, INVARIANTS: every invariant `testkit::invariants` lists, where each is described, holds on
//! every applicable state or action (stage "invariant"). Only the costly I6, I8 and I14 are sampled, by their
//! strides (I8 and I14 also at setup); I13, I15 and the AI's concealed copy (R222, R686, R4592003, R1714000, #7583)
//! ride I6's. Each game carries its `Strides`: a test asks for every state only when it tests that. The summary's `forecast attacks judged:`
//! (`--json`'s `forecastJudged`) shows an I18 filter that judges nothing.
//!
//! After every action, GROWTH (#1254): each action is weighed by the events `reduce` returned, the
//! largest number on any card instance and the instances in play; a seed fails in the "growth" stage
//! when one passes its bound, at the step that grew (R874000's fusion, R884000's University), before
//! the settle cap (§10.3) panics or memory runs out.
//!
//! On every `PROBE_GATE_STRIDE`-th state, PROBES (#1386): forged actions never logged, each owed a refusal
//! with no events and the state kept exactly (nonce memory included): a wrong seat (§9.3), a reused nonce
//! (§10.1, §10.2), a malformed answer to an open prompt (§10.6) and an action with one choice made
//! impossible (§10.5 step 1, R90, R265). A failure is the "probe" stage naming the step and the probe.
//! The probes draw from no random stream.
//!
//! Determinism (SPEC §9.3, §10.7, CLAUDE.md rule 4): nothing here reads OS randomness or the clock for a
//! game (the clock only picks the daily plan's week, times the wave and watches for a stalled seed,
//! `seed_watch.rs`). The deck draw, the game and the policy each come from `Rng::new` over a seed string derived from the seed number, so
//! a reported seed reproduces in any process, on any thread. The policy rng is SEPARATE from the game
//! rng (`reduce` builds its own from `(state.seed, state.rng_cursor)` as `fold` does), so the action log
//! is all replay needs. The seeds run in parallel (rayon), each with its own state, rngs and monitor
//! over the process's read-only `OnceLock`s (SURFACE §3); the report reads results in seed order.
//!
//! # The regression corpus (#1197)
//!
//! A seed's deal moves whenever a card joins `FUZZ_POOL`. Each kept failure therefore pins its own
//! decks, literal start inputs and endings-channel choice in `crates/tools/fuzz-corpus/`; `--regress`
//! replays them, never a deal or board from the live pools, through the gate's checks, and the tools'
//! `cargo test` runs it.
//!
//! # The handicapped wave
//!
//! The same games with one seat given practice's handicap (R181 to R184), rotating by seed over Medium and
//! Hard and over both seats, through the gate's own loop and checks (`GameSetup`, `run_seed`).
//!
//! # Starting states (#1503)
//!
//! On `START_STATE_SHARE` of seeds, in both waves, the game starts from a dealt deck (R433), last boards
//! (R417, R564) or Glitch boards (R678), each board holding one fused Unit (R179): the setup inputs
//! `create_game` and `fold` take beyond the decks. Create, fold and checkpoint take the same inputs, so
//! such a game still folds back to its live hash. A corpus record pins whichever its failure used.
//!
//! # Dungeon-fight starts (#3283)
//!
//! On `RUN_START_SHARE` of seeds, in both 1v1 waves, the game starts as a dungeon fight does
//! (`crates/run/src/fight.rs`, `run_fight_setup`; `StartKind::Run`): marked cards, heroes with a health and
//! Armor of their own, extra opening cards or crystals, a deck of any size. The seed is checked first, from a `run-start-` stream of its own, so every
//! other seed draws the start it always drew, and a `Run` seed draws no board. Its decks come from the
//! `run-start-decks-` stream (`GameSetup::decks`): `RUN_START_DECK_MIN` to `RUN_START_DECK_MAX` cards
//! each, at least as many as `--cards` forces. Its handicaps and `deckMarks` come from the
//! `start-inputs-` stream (`run_start_inputs`), the handicapped wave's tier kept on its rotated seat.
//! The summary's `starts:` line and `--json`'s `starts` count these games as `run`; a failure's report
//! and `--json` print the handicaps and marks, which `--from N --seeds 1` deals again from the seed alone
//! and a corpus record pins literally.
//! # Formats (R6369000)
//!
//! On `FORMAT_SHARE` of the gate's seeds the game is set up in a format, drawn uniformly from `Format::ALL`
//! on the seed's own `format-` stream, so no other stream moves and the handicapped, Radiant, Duos, golden
//! and perf games stay as they were. Its decks are dealt from the format's slice of `FUZZ_POOL` (and
//! `--cards` still forces its own cards), and its generated cards prefer the format. The summary's
//! `formats:` line and `--json`'s `formats` count the games by format (`all` for none); a failure's report
//! prints the `format` a corpus record pins.
//!
//! # The endings channel (#1572)
//!
//! The policy never concedes, offers or answers a draw, or emotes (R84), and `timeout`,
//! `disconnectExpired`, `ceilingReached` and `setAutoEndTurn` are the server's. On `ENDINGS_SHARE` of
//! seeds, in both waves, `endings_action` may send one of those in the policy's place, logged like any
//! other, so replay, the hash and the checkpoint fold it. A corpus record pins whether its failure took
//! the channel; the shipped §10.7 policy (`AI_SKIPPED_ACTIONS`) is unchanged.
//!
//! # Forced cards (#2387)
//!
//! `--cards` deals the named cards into both decks of every seed of both 1v1 waves, and into all four
//! seats' decks of every Duos seed, through `golden.rs` (a token through the card whose `refs` name it,
//! R279; a Core card and its Legacy card are two, R2511001). The streams are untouched.
//!
//! # Changed cards (#3113)
//!
//! The pull request's gate, bare `cargo jackioh fuzz --seeds 200` (no `--from`, `--handicap`, `--cards`
//! or `--json`), plays the plain wave and then, when the change touches cards, more. The cards come from
//! `changed::changed_cards`: the scripts and catalog entries the pull request moved and the pending
//! fragments' claims, a held set's new card (R1420) among them; one no deck can hold is named with its
//! reason in a `changed cards passed over:` line (#6150). `CHANGED_DEALS_PER_CARD` games deal each into
//! both decks, seeds `1..=rotation_seeds(..)` at most `CHANGED_WAVE_MAX_SEEDS`, forced as `--cards` forces
//! and failing as the gate does, its `reproduce:` line naming the slice; past its cap a rotation widens its
//! window (at most a deck) and names what no seed dealt;
//! `fused_pairs::play_changed` plays
//! every fused pair with one as body or text, up to `CHANGED_PAIRS_MAX`, and `carried::play_changed` every
//! carried era of each, up to `CHANGED_ERAS_MAX`. A change with no card, or a run naming its own seeds,
//! wave or cards, plays as before.
//!
//! Then the Radiant rotation (`play_radiant_rotation`): `CHANGED_RADIANT_DEALS_PER_CARD` games for each
//! changed card, at most `CHANGED_RADIANT_MAX_SEEDS` seeds, each a dungeon-fight start with the cards forced
//! into both decks and pinned Radiant through `deckMarks` (`GameSetup::radiant`) after the start's own draws, so
//! no stream moves. Its `reproduce:` line ends in `--radiant`, which `--cards` takes. Which dealt cards resolved
//! Radiant is printed and never fails the gate: the random policy may not play a card in a few games.
//!
//! Then the changed-Duos rotation (#4369): `CHANGED_DUOS_DEALS_PER_CARD` Duos games for each changed card,
//! at most `CHANGED_DUOS_MAX_SEEDS` seeds, the cards forced into all four seats' decks, through the Duos wave's
//! checks (`reproduce:` names `--duos --cards …`).
//!
//! Then the changed-handicap rotation (#8655): `CHANGED_HANDICAP_DEALS_PER_CARD` games for each changed
//! card, at most `CHANGED_HANDICAP_MAX_SEEDS` seeds, through the handicapped wave (`reproduce:` names
//! `--handicap --cards …`). Each of the three widens its window past its cap and fails the gate as the wave does.
//!
//! Then the changed-Battlegrounds rotation (#10255, #10682): when the change touches Battlegrounds content,
//! one bounded run of lobbies over the changed `bg-*` ids, after the duel rotations. `CHANGED_BG_DEALS_PER_ID`
//! lobbies force each id, at most `CHANGED_BG_MAX_SEEDS` lobbies, each lobby forcing a window of the ids
//! the way `--units` and friends force them, played through the Battlegrounds fuzz driver: forged shop
//! actions among the bots' own, each step held to the log's fold, the pool's wholeness, singly awarded
//! places, rival-view secrecy, the known refusal wording and no refused fight or wrong augment offer, and
//! each lobby to an end; a failure prints a `reproduce:` line replaying it under `battlegrounds fuzz`, and
//! ids no lobby held print in a `changed battlegrounds passed over:` line, so the duel line never changes.
//! A change with no `bg-*` id plays nothing new.
//!
//! Then the changed-Jlards rotation (#10476): when the change touches Jlards cards, at most
//! `CHANGED_JLARDS_MAX_GAMES` Jlards games on seeds picked from `1..=CHANGED_JLARDS_SEARCH_SEEDS`, since a
//! shop cannot be forced: every changed id is held once before any is held
//! `CHANGED_JLARDS_DEALS_PER_CARD` times. A failure prints a `reproduce:` line with `--jlards`, and ids no
//! played seed held print in a `changed jlards passed over:` line. Each of those seeds is then played again
//! by the `quick` AI on both seats, its `reproduce:` line naming `jlards-sim`. A change with no Jlards id
//! plays nothing new.
//!
//! # The daily run's size (#3113, R6079000)
//!
//! The daily run deals each pool card `DAILY_DEALS_PER_CARD` deck slots (`daily_seeds(pool)`). super.yml
//! asks the binary under test, `fuzz --daily k/K --minutes T`, for shard k's seeds of the plain and
//! handicapped, the Duos, the Jlards and the Battlegrounds waves, new each week past shard 1 (R9227000);
//! time is the one limit (K and T: scripts/super-limits.toml). Each duel wave's summary has `Coverage::deals_line`.
//!
//! # Pool coverage (#2426)
//!
//! Each wave reports, over the passing games, the dealt ids no `CardPlayed`, `TrapFired` or
//! `CardAnnounced` event named, setup's included (`Coverage`); it never fails a seed, and played is not
//! every hook run. A second line names the dealt ids no `cardResolved` showed `radiant`; the Radiant
//! rotation has its own `coverage (Radiant faces)` line. Ids merge in seed order and the list is sorted,
//! so any thread count gives the same report.

use std::borrow::Borrow;
use std::cell::RefCell;
use std::fs;
use std::panic::{self, AssertUnwindSafe};
use std::path::Path;
use std::sync::{LazyLock, Once};
use std::time::Instant;

use anyhow::{Context, bail};
use indexmap::{IndexMap, IndexSet};
use jackioh_ai::{JlardsPolicy, JlardsRecord, play_jlards};
use jackioh_cards::{CATALOG, register_all, shipped_versions};
use jackioh_engine::config::JLARDS_EDITION;
use jackioh_engine::jlards::JlardsSetup;
use jackioh_engine::testkit::{
    I6_GATE_STRIDE, I8_GATE_STRIDE, I14_GATE_STRIDE, ListedFinding, create_invariant_monitor,
    malformed_actions, malformed_answers, preview_every_set, prompt_blocked_action, set_ships,
};
use jackioh_engine::{
    AI_DIFFICULTY, AI_PLAYOUT_STEP_CAP, Action, ActionBody, BACKROW_ZONES, CardDef, CardInstance, CardType,
    CreateGameOptions, DECK_SIZE, DeckMark, Difficulty, DuosActionBody, DuosDecks, DuosEvent, DuosSeat,
    DuosState, EARLIER_DECK_SIZE, FoldArgs, FoldError, FoldResult, Format, GameEvent, GameState,
    HUMAN_HANDICAP, Handicap, LastBoardEntry, LastBoardInput, PLAYER_IDS, PerPlayer, PerPlayerOpt, Phase,
    PlayerId, ReduceResult, Rng, SetName, SetupKind, TURN_CAP_PLAYER_TURNS, UNIT_ZONES, begin_game,
    create_game, create_recorded_game, find_instance, fold, has_standing_draw_offer, hash_state,
    legal_actions, made_by_a_rule, mulligan_owed, opponent_of, reduce, seat_to_act, subsystems,
    validate_setup,
};
use jackioh_run::battlegrounds::{BgContent, bg_content, bg_step};
use jackioh_run::config::{BG_HAND_MAX, RUN_ARTIFACT_LEVEL_MAX, RUN_DECK_MAX, RUN_STARTER_SIZE, RUN_TIERS};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::agent::panic_message;
use crate::battlegrounds::fuzz::{FuzzArgs, Stepper, play_wave as play_bg_wave};
use crate::carried;
use crate::changed;
use crate::fused_pairs;
use crate::gate::MS_PER_SECOND;
use crate::golden::{carrier_or_refusal, force_into, resolve_force};
use crate::jlards_sim::record_fault;

/// `cargo jackioh fuzz [--from N] [--seeds N] [--handicap | --duos | --jlards | --regress] [--cards ids|set [--radiant]]`
/// (SURFACE §12).
#[derive(clap::Args, Debug)]
pub struct Args {
    /// The first seed of the wave (TS `JACKIOH_FUZZ_FROM`): 1 for the gate. `--from 700 --seeds 1`
    /// replays exactly the seed a report named, without the 699 before it.
    #[arg(long)]
    pub from: Option<u32>,
    /// How many seeds this run plays (TS `JACKIOH_FUZZ_SEEDS`): narrows the wave by hand while chasing
    /// a failure, or widens it past WAVE_SEEDS (the daily run's quarters, `--seeds 2500`, #659).
    #[arg(long)]
    pub seeds: Option<u32>,
    /// Play the handicapped wave (fuzz-handicap.test.ts) instead of the gate: one seat on Medium or
    /// Hard, rotating by seed.
    #[arg(long)]
    pub handicap: bool,
    /// Play random-policy Duos co-op games instead of the gate (#936 B25, `duos_fuzz.rs`): 200 seeds
    /// unless `--seeds` says otherwise.
    #[arg(long)]
    pub duos: bool,
    /// Play random-policy games of Jlore Jlards (§19) instead of the gate, buying as the policy picks.
    #[arg(long, conflicts_with_all = ["handicap", "duos", "cards", "regress"])]
    pub jlards: bool,
    /// Deal these into both decks of every seed of the gate's or the handicapped wave, and into all
    /// four seats' decks of every Duos seed (`--duos`, #4369) (#2387): card ids, each forced as
    /// `golden record --force` forces it (a token through the card whose `refs` name it), or one
    /// set's name as the catalog spells it ("Stinkyscape", "Training Grounds"), whose cards go in
    /// FORCED_SET_CARDS_PER_SEED a seed, in turn.
    #[arg(long, value_name = "IDS|SET", value_delimiter = ',', conflicts_with_all = ["regress"])]
    pub cards: Vec<String>,
    /// Pin the `--cards` cards Radiant (#4161): every seed then starts as a dungeon fight with them
    /// marked, which is how a failing seed of the changed cards' Radiant rotation is replayed.
    #[arg(long, requires = "cards", conflicts_with_all = ["handicap", "duos", "regress"])]
    pub radiant: bool,
    /// Replay the regression corpus (`crates/tools/fuzz-corpus/`, #1197) instead of a wave: each kept
    /// failure's pinned decks, literal start inputs and endings-channel choice.
    #[arg(long, conflicts_with_all = ["from", "seeds", "handicap", "duos"])]
    pub regress: bool,
    /// Print the wave, the gate's or with `--handicap` the handicapped one, as one JSON object
    /// instead of text (#1254): its failures, each measure's heaviest actions and the growth bounds.
    #[arg(long, conflicts_with_all = ["regress"])]
    pub json: bool,
    /// Print shard k of K ("k/K") of the daily run's seeds as `name=value` lines and play nothing
    /// (R6079000); fails when it would pass `--minutes`.
    #[arg(long, value_name = "k/K", requires = "minutes",
          conflicts_with_all = ["from", "seeds", "handicap", "duos", "cards", "regress", "json"])]
    pub daily: Option<String>,
    /// The `--daily` shard's job's time limit, in minutes.
    #[arg(long, requires = "daily")]
    pub minutes: Option<u32>,
    /// The week `--daily` plans: this week by default, 0 being 2026-12-21's (R9227000).
    #[arg(long, requires = "daily")]
    pub week: Option<u32>,
}

/// Runs the gate, or with `--handicap` the handicapped wave, `--duos` the Duos wave or `--regress` the
/// corpus; prints its numbers and, on a failed seed, the report, and fails (exit 1). The bare gate then
/// also plays the cards the change touches (`play_changed_cards`).
pub fn run(args: Args) -> anyhow::Result<()> {
    if args.regress {
        return run_regress();
    }
    if let (Some(shard), Some(minutes)) = (&args.daily, args.minutes) {
        let (shard, shards) = daily_shard(shard)?;
        let week = args.week.unwrap_or_else(|| week_of(fused_pairs::today()));
        let plan = daily_plan(FUZZ_POOL.len(), shard, shards, minutes, week).map_err(anyhow::Error::msg)?;
        print!("{}", plan.lines());
        return Ok(());
    }
    let from = first_seed(args.from);
    if args.duos {
        let forcing = Forcing::from_cards(&args.cards)?;
        return crate::duos_fuzz::run(from, args.seeds, args.json, &forcing);
    }
    let ran = wave_size(args.seeds);
    let forcing = Forcing::from_cards(&args.cards)?;
    let forcing = if args.radiant {
        forcing.pinned_radiant()
    } else {
        forcing
    };
    let wave = if args.handicap {
        play_handicap_wave(from, ran, &forcing)
    } else if args.jlards {
        play_jlards_wave(from, ran)
    } else if args.radiant {
        play_radiant_wave(from, ran, &forcing)
    } else {
        play_wave(from, ran, &forcing)
    };
    if args.json {
        println!("{}", serde_json::to_string_pretty(&wave.json())?);
    } else {
        print!("{}", wave.summary());
    }
    let mut failed: Vec<String> = Vec::new();
    if !wave.failures.is_empty() {
        if !args.json {
            println!("{}", report(&wave.failures, ran, wave.elapsed_ms));
        }
        failed.push(format!(
            "{}: {} of {} seeds failed",
            if args.jlards {
                JLARDS_WAVE
            } else {
                wave_name(args.handicap)
            },
            wave.failures.len(),
            ran
        ));
    }
    if plays_changed(&args) {
        failed.extend(play_changed_cards(&crate::patches::repo_root()));
    }
    if !failed.is_empty() {
        bail!("{}", failed.join("; "));
    }
    Ok(())
}

/// Whether this run plays the changed cards after its wave: only the bare gate does.
fn plays_changed(args: &Args) -> bool {
    args.from.is_none() && !args.handicap && !args.jlards && !args.json && args.cards.is_empty()
}

/// The changed cards' wave, fused pairs and carried eras, and the changed Battlegrounds content's
/// rotation; the messages of what failed.
fn play_changed_cards(root: &Path) -> Vec<String> {
    let changed = changed::changed_cards(root);
    if let Some(warning) = &changed.warning {
        println!("warning: {warning}");
    }
    if changed.ids.is_empty() && changed.bg_ids.is_empty() {
        return Vec::new();
    }
    println!("changed by this pull request: {}", changed.notes.join("; "));
    let mut failed = Vec::new();
    let (duel_ids, jlards_ids) = split_changed_jlards_ids(&changed.ids);
    if !duel_ids.is_empty() {
        let forcing = Forcing::from_changed(&duel_ids);
        if forcing.cards.is_empty() {
            println!("changed cards: none a deck can hold, so no wave or Radiant rotation");
            if let Some(line) = forcing.passed_over_line() {
                println!("{line}");
            }
        } else {
            let forcing = forcing.widened(
                CHANGED_DEALS_PER_CARD,
                CHANGED_WAVE_MAX_SEEDS,
                CHANGED_WINDOW_DECK_CEILING,
            );
            let seeds = rotation_seeds(forcing.cards.len(), forcing.per_seed, CHANGED_DEALS_PER_CARD)
                .min(CHANGED_WAVE_MAX_SEEDS);
            println!(
                "changed cards: {} forced ({} a seed) over seeds 1..{seeds}: {}",
                forcing.cards.len(),
                forcing.per_seed,
                shown_ids(&forcing.cards)
            );
            if let Some(line) = forcing.passed_over_line() {
                println!("{line}");
            }
            if let Some(line) = forcing.dealt_none_line(seeds) {
                println!("{line}");
            }
            let wave = play_wave(1, seeds, &forcing);
            print!("{}", wave.summary());
            if !wave.failures.is_empty() {
                println!("{}", report(&wave.failures, seeds, wave.elapsed_ms));
                failed.push(format!(
                    "the changed cards' wave: {} of {seeds} seeds failed",
                    wave.failures.len()
                ));
            }
            failed.extend(play_radiant_rotation(&forcing));
            failed.extend(play_changed_duos_rotation(&forcing));
            failed.extend(play_changed_handicap_rotation(&forcing));
        }
    }
    if !changed.ids.is_empty() {
        if let Err(error) = fused_pairs::play_changed(&changed.ids) {
            failed.push(format!("{error:#}"));
        }
        if let Err(error) = carried::play_changed(&changed.ids) {
            failed.push(format!("{error:#}"));
        }
    }
    if !jlards_ids.is_empty() {
        failed.extend(play_changed_jlards_rotation(&jlards_ids).failed);
    }
    if !changed.bg_ids.is_empty() {
        failed.extend(play_changed_bg_rotation(&changed.bg_ids));
    }
    failed
}

/// Changed ids of Jlards cards, by catalog set, from the rest; Core and other cards the shop also sells
/// stay with the duel rotations.
fn split_changed_jlards_ids(ids: &[String]) -> (Vec<String>, Vec<String>) {
    let _preview = preview_every_set();
    let mut duel = Vec::new();
    let mut jlards = Vec::new();
    for id in ids {
        if CATALOG
            .get(id.as_str())
            .is_some_and(|def| def.set == SetName::JloreJlards)
        {
            jlards.push(id.clone());
        } else {
            duel.push(id.clone());
        }
    }
    duel.sort();
    duel.dedup();
    jlards.sort();
    jlards.dedup();
    (duel, jlards)
}

/// The changed cards' Radiant rotation (#4161). Returns the failures; which cards resolved Radiant is
/// printed, never a failure.
fn play_radiant_rotation(forcing: &Forcing) -> Vec<String> {
    let radiant = forcing
        .widened(
            CHANGED_RADIANT_DEALS_PER_CARD,
            CHANGED_RADIANT_MAX_SEEDS,
            CHANGED_RADIANT_WINDOW_STARTER_CEILING,
        )
        .pinned_radiant();
    let seeds = rotation_seeds(
        radiant.cards.len(),
        radiant.per_seed,
        CHANGED_RADIANT_DEALS_PER_CARD,
    )
    .min(CHANGED_RADIANT_MAX_SEEDS);
    println!(
        "changed cards (Radiant faces): {} pinned Radiant ({} a seed) over seeds 1..{seeds}: {}",
        radiant.cards.len(),
        radiant.per_seed,
        shown_ids(&radiant.cards)
    );
    if let Some(line) = radiant.dealt_none_line(seeds) {
        println!("{line}");
    }
    let wave = play_radiant_wave(1, seeds, &radiant);
    print!("{}", wave.summary());
    let mut failed = Vec::new();
    if !wave.failures.is_empty() {
        println!("{}", report(&wave.failures, seeds, wave.elapsed_ms));
        failed.push(format!(
            "the changed cards' Radiant rotation: {} of {seeds} seeds failed",
            wave.failures.len()
        ));
    }
    let (resolved, never) = resolved_and_never(&radiant.cards, &wave.coverage);
    let listed = |ids: &[String]| {
        if ids.is_empty() {
            "none".to_string()
        } else {
            shown_ids(ids)
        }
    };
    println!(
        "changed cards resolved Radiant: {}; never: {}",
        listed(&resolved),
        listed(&never)
    );
    failed
}

/// The changed cards' Duos rotation; the messages of what failed.
fn play_changed_duos_rotation(forcing: &Forcing) -> Vec<String> {
    let forcing = forcing.widened(
        CHANGED_DUOS_DEALS_PER_CARD,
        CHANGED_DUOS_MAX_SEEDS,
        CHANGED_WINDOW_DECK_CEILING,
    );
    let seeds = rotation_seeds(forcing.cards.len(), forcing.per_seed, CHANGED_DUOS_DEALS_PER_CARD)
        .min(CHANGED_DUOS_MAX_SEEDS);
    println!(
        "changed cards (Duos): {} forced ({} a seed) over seeds 1..{seeds}: {}",
        forcing.cards.len(),
        forcing.per_seed,
        shown_ids(&forcing.cards)
    );
    if let Some(line) = forcing.dealt_none_line(seeds) {
        println!("{line}");
    }
    let outcomes = crate::duos_fuzz::play_duos_wave(1, seeds, &forcing);
    print!("{}", crate::duos_fuzz::summary(1, seeds, &outcomes, &forcing));
    let failures = crate::duos_fuzz::failure_lines(&outcomes, &forcing);
    let mut failed = Vec::new();
    if !failures.is_empty() {
        println!("{}", failures.join("\n"));
        failed.push(format!(
            "the changed cards' Duos rotation: {} of {seeds} seeds failed",
            failures.len()
        ));
    }
    failed
}

/// The line the changed-handicap rotation announces itself with.
fn changed_handicap_header(forcing: &Forcing, seeds: u32) -> String {
    format!(
        "changed cards (Medium/Hard): {} forced ({} a seed) over seeds 1..{seeds}: {}",
        forcing.cards.len(),
        forcing.per_seed,
        shown_ids(&forcing.cards)
    )
}

/// The changed cards' handicap rotation (#8655); the messages of what failed.
fn play_changed_handicap_rotation(forcing: &Forcing) -> Vec<String> {
    let forcing = forcing.widened(
        CHANGED_HANDICAP_DEALS_PER_CARD,
        CHANGED_HANDICAP_MAX_SEEDS,
        CHANGED_WINDOW_DECK_CEILING,
    );
    let seeds = rotation_seeds(
        forcing.cards.len(),
        forcing.per_seed,
        CHANGED_HANDICAP_DEALS_PER_CARD,
    )
    .min(CHANGED_HANDICAP_MAX_SEEDS);
    println!("{}", changed_handicap_header(&forcing, seeds));
    if let Some(line) = forcing.dealt_none_line(seeds) {
        println!("{line}");
    }
    let wave = play_handicap_wave(1, seeds, &forcing);
    print!("{}", wave.summary());
    let mut failed = Vec::new();
    if !wave.failures.is_empty() {
        println!("{}", report(&wave.failures, seeds, wave.elapsed_ms));
        failed.push(format!(
            "the changed cards' handicap rotation: {} of {seeds} seeds failed",
            wave.failures.len()
        ));
    }
    failed
}

/// What one Jlards seed's game can hold, over this wave's streams (`jlards_shops` owns the picker).
fn jlards_held_ids(seed: u32) -> IndexSet<String> {
    crate::jlards_shops::held_ids_for_seed(&GameSetup::jlards(seed).stream(""))
}

/// What each seed the rotation may play can hold.
fn jlards_shops() -> Vec<(u32, IndexSet<String>)> {
    (1..=CHANGED_JLARDS_SEARCH_SEEDS)
        .map(|seed| (seed, jlards_held_ids(seed)))
        .collect()
}

/// The seeds of `shops` to play for `ids`, ascending, at most `CHANGED_JLARDS_MAX_GAMES`
/// (`jlards_shops` owns the picker).
fn jlards_rotation_seeds(shops: &[(u32, IndexSet<String>)], ids: &[String]) -> Vec<u32> {
    crate::jlards_shops::rotation_seeds(
        shops,
        ids,
        usize::try_from(CHANGED_JLARDS_DEALS_PER_CARD).unwrap_or(usize::MAX),
        CHANGED_JLARDS_MAX_GAMES,
    )
}

/// The summary's passed-over line for the Jlards rotation, if any.
fn jlards_passed_over_line(passed_over: &[String]) -> Option<String> {
    let entries: Vec<String> = passed_over
        .iter()
        .map(|id| format!("{id} ({PASSED_OVER_JLARDS_UNHELD})"))
        .collect();
    (!entries.is_empty()).then(|| format!("changed jlards passed over: {}", shown_ids(&entries)))
}

/// What the changed-Jlards rotation played.
#[derive(Default)]
struct JlardsRotation {
    seeds: Vec<u32>,
    passed: usize,
    passed_over: Vec<String>,
    failed: Vec<String>,
    ai_passed: usize,
    /// Each failed AI game and its `reproduce:` line.
    ai_faults: Vec<String>,
}

/// The changed-Jlards rotation (#10476). Prints the run, its `reproduce:` and passed-over lines, and which
/// changed ids the games played and which they never did (information only: the policy may not buy one).
fn play_changed_jlards_rotation(jlards_ids: &[String]) -> JlardsRotation {
    if jlards_ids.is_empty() {
        return JlardsRotation::default();
    }
    let shops = jlards_shops();
    let seeds = jlards_rotation_seeds(&shops, jlards_ids);
    let (held, passed_over): (Vec<String>, Vec<String>) = jlards_ids.iter().cloned().partition(|id| {
        shops
            .iter()
            .any(|(seed, held)| seeds.contains(seed) && held.contains(id))
    });
    let mut rotation = JlardsRotation {
        seeds,
        passed_over,
        ..JlardsRotation::default()
    };
    if !rotation.seeds.is_empty() {
        play_jlards_rotation_seeds(&held, &mut rotation);
        play_jlards_ai_seeds(&mut rotation, quick_jlards_game);
    }
    if let Some(line) = jlards_passed_over_line(&rotation.passed_over) {
        println!("{line}");
    }
    rotation
}

/// Plays `rotation.seeds` for the `held` ids, each as a wave of its own so its `--from` is its seed.
fn play_jlards_rotation_seeds(held: &[String], rotation: &mut JlardsRotation) {
    let ran = rotation.seeds.len();
    let seeds: Vec<String> = rotation.seeds.iter().map(u32::to_string).collect();
    println!(
        "changed jlards: {} held over {ran} seeds ({}): {}",
        held.len(),
        seeds.join(", "),
        shown_ids(held)
    );
    let mut failures = Vec::new();
    let mut coverage = Coverage::default();
    let (mut actions_max, mut turn_max, mut elapsed_ms) = (0, 0, 0.0);
    for seed in &rotation.seeds {
        let wave = play_jlards_wave(*seed, 1);
        rotation.passed += wave.passed();
        actions_max = actions_max.max(wave.actions_max);
        turn_max = turn_max.max(wave.turn_max);
        elapsed_ms += wave.elapsed_ms;
        coverage.merge(wave.coverage);
        failures.extend(wave.failures);
    }
    println!(
        "  {} of {ran} passed; {actions_max} actions at most, longest game ended on turn {turn_max}; {}s",
        rotation.passed,
        round(elapsed_ms / MS_PER_SECOND)
    );
    if !failures.is_empty() {
        println!(
            "{}",
            report(&failures, u32::try_from(ran).unwrap_or(u32::MAX), elapsed_ms)
        );
        rotation.failed.push(format!(
            "the changed Jlards rotation: {} of {ran} seeds failed",
            failures.len()
        ));
    }
    let (played, never): (Vec<String>, Vec<String>) =
        held.iter().cloned().partition(|id| coverage.played.contains(id));
    let listed = |ids: &[String]| {
        if ids.is_empty() {
            "none".to_string()
        } else {
            shown_ids(ids)
        }
    };
    println!(
        "changed jlards played: {}; never: {}",
        listed(&played),
        listed(&never)
    );
}

fn quick_jlards_game(seed: &str) -> JlardsRecord {
    let quick = JlardsPolicy::parse("quick").expect("quick parses");
    play_jlards(seed, &PerPlayer::new(quick, quick))
}

/// Plays the rotation seed `seed` again: `--join -` makes `jlards-sim` seed it as `GameSetup::stream` does.
pub(crate) fn jlards_ai_replay(seed: u32) -> String {
    format!("cargo jackioh jlards-sim --seed jackioh-fuzz --from {seed} --games 1 --join -")
}

/// Plays `rotation.seeds` with the AI (#10635), under no set preview, as the replay line does. `play` is a
/// parameter so a test can plant a fault.
fn play_jlards_ai_seeds(rotation: &mut JlardsRotation, play: fn(&str) -> JlardsRecord) {
    record_panic_locations();
    let started_at = Instant::now();
    let seeds = rotation.seeds.clone();
    let ran = u32::try_from(seeds.len()).unwrap_or(u32::MAX);
    let played = seeds.clone();
    let outcome = crate::seed_watch::watched(
        "changed jlards AI, by index",
        0,
        ran,
        |at| jlards_ai_replay(seeds[at as usize]),
        move |at| {
            let game = GameSetup::jlards(played[at as usize]).stream("");
            // `play_jlards` catches the policy's panics only, not the engine's.
            panic::catch_unwind(AssertUnwindSafe(|| play(&game))).map_or_else(
                |payload| Some(format!("panicked: {}", panic_message(payload.as_ref()))),
                |record| record_fault(&record),
            )
        },
    );
    for ((at, seed), result) in (0..).zip(&seeds).zip(outcome.results) {
        let fault = match result {
            Some(None) => {
                rotation.ai_passed += 1;
                continue;
            }
            Some(Some(fault)) => fault,
            None if outcome.stalled.contains(&at) => "stalled".to_string(),
            None => "was not run, for another game stalled".to_string(),
        };
        let lines = format!(
            "jlards AI game of seed {seed} {fault}\n  reproduce: {}",
            jlards_ai_replay(*seed)
        );
        println!("{lines}");
        rotation.ai_faults.push(lines);
    }
    println!(
        "  {} of {ran} passed with the AI; {}s",
        rotation.ai_passed,
        round(started_at.elapsed().as_secs_f64())
    );
    if !rotation.ai_faults.is_empty() {
        rotation.failed.push(format!(
            "the changed Jlards rotation: {} of {ran} AI games failed",
            rotation.ai_faults.len()
        ));
    }
}

/// The sorted `bg_ids` the Battlegrounds rotation can force, and the ones no lobby can hold, with why.
/// Unknown ids never deal; ids no lobby of the run held are named after it.
fn split_bg_ids(content: &BgContent, bg_ids: &[String]) -> (Vec<String>, Vec<PassedOver>) {
    let mut known = Vec::new();
    let mut passed_over = Vec::new();
    for id in bg_ids {
        if content.units.contains_key(id)
            || content.heroes.contains_key(id)
            || content.augments.contains_key(id)
            || content.backrow.contains_key(id)
            || content.spells.contains_key(id)
        {
            known.push(id.clone());
        } else {
            passed_over.push(PassedOver {
                id: id.clone(),
                reason: PASSED_OVER_UNKNOWN_BG,
            });
        }
    }
    known.sort();
    known.dedup();
    passed_over.sort();
    passed_over.dedup();
    (known, passed_over)
}

/// One window of `known`: `seed`'s turn of `per_seed` in turn, like `Forcing::for_seed`.
fn bg_window(known: &[String], per_seed: usize, seed: u32) -> Vec<String> {
    let count = known.len();
    if per_seed >= count {
        return known.to_vec();
    }
    let turn = usize::try_from(seed.saturating_sub(1)).unwrap_or(0) % count;
    let first = (turn * per_seed) % count;
    (first..first + per_seed)
        .map(|at| known[at % count].clone())
        .collect()
}

/// `window` split by kind, an id in each map that holds it, with the `battlegrounds fuzz` line
/// replaying lobby `seed` with it.
fn bg_lobby_args(content: &BgContent, seed: u32, window: &[String]) -> (FuzzArgs, String) {
    let mut units = Vec::new();
    let mut heroes = Vec::new();
    let mut augments = Vec::new();
    let mut backrow = Vec::new();
    let mut spells = Vec::new();
    for id in window {
        if content.units.contains_key(id) {
            units.push(id.clone());
        }
        if content.heroes.contains_key(id) {
            heroes.push(id.clone());
        }
        if content.augments.contains_key(id) {
            augments.push(id.clone());
        }
        if content.backrow.contains_key(id) {
            backrow.push(id.clone());
        }
        if content.spells.contains_key(id) {
            spells.push(id.clone());
        }
    }
    let args = FuzzArgs {
        seeds: 1,
        from: seed,
        seed: CHANGED_BG_SEED.to_string(),
        units,
        heroes,
        augments,
        backrow,
        spells,
        json: false,
    };
    let reproduce = crate::battlegrounds::fuzz::reproduce_line(&args, seed);
    (args, reproduce)
}

/// The summary's passed-over line for the Battlegrounds rotation, if any.
fn bg_passed_over_line(passed_over: &[PassedOver]) -> Option<String> {
    if passed_over.is_empty() {
        return None;
    }
    let entries: Vec<String> = passed_over
        .iter()
        .map(|passed| format!("{} ({})", passed.id, passed.reason))
        .collect();
    Some(format!(
        "changed battlegrounds passed over: {}",
        shown_ids(&entries)
    ))
}

/// The changed Battlegrounds rotation (#10255, #10682): one bounded run of fuzz-driver lobbies forcing
/// the changed `bg-*` ids, each step held to the fold, the pool, the places, the views, the refusal
/// wording, the fights and the augment offers. Returns the messages of what failed; prints the run and its `reproduce:` and passed-over
/// lines. Nothing when `bg_ids` is empty.
fn play_changed_bg_rotation(bg_ids: &[String]) -> Vec<String> {
    if bg_ids.is_empty() {
        return Vec::new();
    }
    register_all();
    play_changed_bg_on(&bg_content(), bg_ids)
}

/// `play_changed_bg_rotation` over `content`, so a test can plant a fault in it.
fn play_changed_bg_on(content: &BgContent, bg_ids: &[String]) -> Vec<String> {
    play_changed_bg_with(content, bg_ids, bg_step)
}

/// `play_changed_bg_on` with `stepper` in `bg_step`'s place, so a test can plant a fault in a step.
fn play_changed_bg_with(content: &BgContent, bg_ids: &[String], stepper: Stepper) -> Vec<String> {
    let (known, mut passed_over) = split_bg_ids(content, bg_ids);
    if known.is_empty() {
        if let Some(line) = bg_passed_over_line(&passed_over) {
            println!("{line}");
        }
        return Vec::new();
    }
    let per_seed = widened_per_seed(
        known.len(),
        CHANGED_BG_DEALS_PER_ID,
        CHANGED_BG_MAX_SEEDS,
        CHANGED_BG_WINDOW_CEILING,
    );
    let seeds = rotation_seeds(known.len(), per_seed, CHANGED_BG_DEALS_PER_ID).min(CHANGED_BG_MAX_SEEDS);
    println!(
        "changed battlegrounds: {} forced ({} a lobby) over seeds 1..{seeds}: {}",
        known.len(),
        per_seed,
        shown_ids(&known)
    );
    let mut held: IndexSet<String> = IndexSet::new();
    let mut faults = 0;
    for seed in 1..=seeds {
        let window = bg_window(&known, per_seed, seed);
        let (args, _) = bg_lobby_args(content, seed, &window);
        let (lobbies, failed) = play_bg_wave(content, &args, stepper);
        held.extend(lobbies.iter().flat_map(|lobby| lobby.held.iter().cloned()));
        for fault in &failed {
            println!("{}", fault.display(&args));
            faults += 1;
        }
    }
    passed_over.extend(
        known
            .iter()
            .filter(|id| !held.contains(*id))
            .map(|id| PassedOver {
                id: (*id).clone(),
                reason: PASSED_OVER_UNHELD,
            }),
    );
    passed_over.sort();
    if let Some(line) = bg_passed_over_line(&passed_over) {
        println!("{line}");
    }
    if faults == 0 {
        Vec::new()
    } else {
        vec![format!(
            "the changed Battlegrounds rotation: {faults} of {seeds} lobbies failed"
        )]
    }
}

const CHANGED_IDS_SHOWN: usize = 40;

fn shown_ids(ids: &[String]) -> String {
    if ids.len() > CHANGED_IDS_SHOWN {
        format!(
            "{}, … (+{} more)",
            ids[..CHANGED_IDS_SHOWN].join(", "),
            ids.len() - CHANGED_IDS_SHOWN
        )
    } else {
        ids.join(", ")
    }
}

// Strides

/// Each sampled check runs on every that-many-th state of a game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Strides {
    /// I6, with I13, I15 and the AI's concealed copy; also on the last state.
    pub(crate) hidden: usize,
    /// I8; also at setup.
    pub(crate) unlisted: usize,
    /// I14; also at setup.
    pub(crate) listed: usize,
    pub(crate) probes: usize,
}

impl Strides {
    /// The command line's: both 1v1 waves, the corpus and `--duos`.
    pub(crate) const FUZZ: Strides = Strides {
        hidden: I6_GATE_STRIDE,
        unlisted: I8_GATE_STRIDE,
        listed: I14_GATE_STRIDE,
        probes: PROBE_GATE_STRIDE,
    };

    /// I14, the costliest, keeps its stride.
    #[cfg(test)]
    pub(crate) const EVERY_STATE: Strides = Strides {
        hidden: 1,
        unlisted: 1,
        probes: 1,
        ..Strides::FUZZ
    };
}

// Wave size

/// BUILD M4 gate: seeds 1–1000, one game each.
pub const WAVE_SEEDS: u32 = 1000;

/// The smoke wave `cargo test` runs (seeds 1–20).
pub const SWEEP_SEEDS: u32 = 20;

pub fn wave_size(raw: Option<u32>) -> u32 {
    match raw {
        Some(parsed) if parsed >= 1 => parsed,
        _ => {
            if cfg!(test) {
                SWEEP_SEEDS
            } else {
                WAVE_SEEDS
            }
        }
    }
}

pub fn first_seed(raw: Option<u32>) -> u32 {
    match raw {
        Some(parsed) if parsed >= 1 => parsed,
        _ => 1,
    }
}

// The daily run's size (#3113, R6079000)

/// The fewest seeds the daily 1v1 run plays: its size at 633 cards.
pub const DAILY_FUZZ_SEEDS_FLOOR: u32 = 10_000;

/// Each pool card's deck slots over the daily run: 790 at 633 cards, rounded down.
pub const DAILY_DEALS_PER_CARD: u64 = 780;

/// The daily Duos wave's seeds (§13, #936 B25), ten times `fuzz --duos`'s 200.
pub const DAILY_DUOS_SEEDS: u32 = 2_000;

/// One seed's plain and handicapped games on a four-core runner, in ms: the slowest shard measured,
/// run 50532960995's second `rust (fuzz, daily size 2/6)`, 1,260 ms, rounded up (#8389). An estimate;
/// no game is held to it.
pub const DAILY_PAIR_MS_A_SEED: u64 = 1_270;

/// One Duos seed there, the same way: run 50491612523's `fuzz (3/6)`, 1,692 ms.
pub const DAILY_DUOS_MS_A_SEED: u64 = 1_700;

/// The daily Jlards wave's seeds (§19, #10624), twenty times the merge queue's slice.
pub const DAILY_JLARDS_SEEDS: u32 = 4_000;

/// One Jlards seed there: run 53059463349's `rust (fuzz slice 1/4)`, 164 ms, the slowest of 12 shards.
pub const DAILY_JLARDS_MS_A_SEED: u64 = 170;

/// The daily Battlegrounds wave's lobbies (§18, #10731), twenty times the merge queue's slice.
pub const DAILY_BG_SEEDS: u32 = 4_000;

/// One Battlegrounds lobby there: run 53142525656's `rust (fuzz slice 3/4)`, 140 ms, the slowest of 4 shards.
pub const DAILY_BG_MS_A_SEED: u64 = 150;

/// A shard's job's time before its first seed.
pub const DAILY_SHARD_SETUP_MS: u64 = 120_000;

/// The seeds that deal each of `pool` cards `DAILY_DEALS_PER_CARD` slots, at least the floor.
pub fn daily_seeds(pool: usize) -> u32 {
    let slots_a_seed = 2 * u64::try_from(DECK_SIZE).unwrap_or(1);
    let pool = u64::try_from(pool).unwrap_or(u64::MAX);
    let needed = DAILY_DEALS_PER_CARD.saturating_mul(pool).div_ceil(slots_a_seed);
    u32::try_from(needed)
        .unwrap_or(u32::MAX)
        .max(DAILY_FUZZ_SEEDS_FLOOR)
}

/// Week 0's Monday, 2026-12-21, in days since the epoch (R9227000).
const WEEK_ZERO_DAY: u64 = 20_808;

pub const DAYS_PER_WEEK: u32 = 7;

/// The week of `day`, a count of days since the epoch; any before week 0 is week 0.
pub fn week_of(day: u64) -> u32 {
    let weeks = day.saturating_sub(WEEK_ZERO_DAY) / u64::from(DAYS_PER_WEEK);
    u32::try_from(weeks).unwrap_or(u32::MAX)
}

/// One shard of the daily run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DailyPlan {
    pub from: u32,
    pub seeds: u32,
    pub duos_from: u32,
    pub duos_seeds: u32,
    pub jlards_from: u32,
    pub jlards_seeds: u32,
    pub bg_from: u32,
    pub bg_seeds: u32,
}

impl DailyPlan {
    /// The plan as super.yml reads it.
    pub fn lines(&self) -> String {
        format!(
            "from={}\nseeds={}\nduos_from={}\nduos_seeds={}\njlards_from={}\njlards_seeds={}\nbg_from={}\nbg_seeds={}\n",
            self.from,
            self.seeds,
            self.duos_from,
            self.duos_seeds,
            self.jlards_from,
            self.jlards_seeds,
            self.bg_from,
            self.bg_seeds
        )
    }
}

/// One of `shards` shards' minutes, by the estimates above.
fn daily_shard_minutes(seeds: u32, shards: u32) -> u64 {
    let ms = u64::from(seeds.div_ceil(shards)) * DAILY_PAIR_MS_A_SEED
        + u64::from(DAILY_DUOS_SEEDS.div_ceil(shards)) * DAILY_DUOS_MS_A_SEED
        + u64::from(DAILY_JLARDS_SEEDS.div_ceil(shards)) * DAILY_JLARDS_MS_A_SEED
        + u64::from(DAILY_BG_SEEDS.div_ceil(shards)) * DAILY_BG_MS_A_SEED
        + DAILY_SHARD_SETUP_MS;
    ms.div_ceil(MS_PER_MINUTE)
}

/// A minute in milliseconds.
const MS_PER_MINUTE: u64 = 60_000;

/// Shard `shard` of `shards` (1-based) of the daily run on `pool` cards (R6079000), each the same count
/// rounded up. Err, asking for shards, when one would pass `minutes`: the size is not for trimming.
pub fn daily_plan(
    pool: usize,
    shard: u32,
    shards: u32,
    minutes: u32,
    week: u32,
) -> Result<DailyPlan, String> {
    if shards == 0 || shard == 0 || shard > shards {
        return Err(format!(
            "--daily must be \"k/K\" with 1 ≤ k ≤ K, not {shard}/{shards}"
        ));
    }
    let seeds = daily_seeds(pool);
    let needs = daily_shard_minutes(seeds, shards);
    if needs > u64::from(minutes) {
        let fit = (shards + 1..=DAILY_SHARDS_SEARCHED)
            .find(|&more| daily_shard_minutes(seeds, more) <= u64::from(minutes));
        let ask = fit.map_or_else(
            || format!("no count up to {DAILY_SHARDS_SEARCHED} fits: raise its `minutes` too"),
            |more| format!("{more} shards fit"),
        );
        return Err(format!(
            "the pool of {pool} cards needs {seeds} seeds a day: one of {shards} shards would play {} of them plain and handicapped, {} Duos seeds, {} Jlards seeds and {} Battlegrounds lobbies, about {needs} minutes of its job's {minutes}. Raise `fuzz` under [shards] in scripts/super-limits.toml ({ask})",
            seeds.div_ceil(shards),
            DAILY_DUOS_SEEDS.div_ceil(shards),
            DAILY_JLARDS_SEEDS.div_ceil(shards),
            DAILY_BG_SEEDS.div_ceil(shards),
        ));
    }
    let per = seeds.div_ceil(shards);
    let duos_per = DAILY_DUOS_SEEDS.div_ceil(shards);
    let jlards_per = DAILY_JLARDS_SEEDS.div_ceil(shards);
    let bg_per = DAILY_BG_SEEDS.div_ceil(shards);
    Ok(DailyPlan {
        from: shard_start(per, shard, shards, week)?,
        seeds: per,
        duos_from: shard_start(duos_per, shard, shards, week)?,
        duos_seeds: duos_per,
        jlards_from: shard_start(jlards_per, shard, shards, week)?,
        jlards_seeds: jlards_per,
        bg_from: shard_start(bg_per, shard, shards, week)?,
        bg_seeds: bg_per,
    })
}

/// A shard's first seed of a wave of `per` a shard: shard 1's never moves (R9227000).
fn shard_start(per: u32, shard: u32, shards: u32, week: u32) -> Result<u32, String> {
    let moved = if shard == 1 {
        0
    } else {
        u64::from(week) * u64::from(shards - 1)
    };
    (moved + u64::from(shard - 1))
        .checked_mul(u64::from(per))
        .filter(|before| before.saturating_add(u64::from(per)) <= u64::from(u32::MAX))
        .and_then(|before| u32::try_from(before + 1).ok())
        .ok_or_else(|| {
            format!(
                "week {week}'s seeds for shard {shard}/{shards} pass the last one, {}",
                u32::MAX
            )
        })
}

/// The most shards `daily_plan`'s message tries.
const DAILY_SHARDS_SEARCHED: u32 = 64;

/// `--daily`'s "k/K" as (k, K).
fn daily_shard(raw: &str) -> anyhow::Result<(u32, u32)> {
    let parsed = raw
        .split_once('/')
        .and_then(|(shard, shards)| Some((shard.trim().parse().ok()?, shards.trim().parse().ok()?)));
    parsed.with_context(|| format!("--daily must be \"k/K\" with 1 ≤ k ≤ K, not {raw}"))
}

/// Actions one game may take before it is declared non-terminating: TURN_CAP_PLAYER_TURNS times
/// AI_PLAYOUT_STEP_CAP, the engine's worst case, so it fires only on a genuine loop.
fn max_actions_per_game() -> usize {
    usize::try_from(TURN_CAP_PLAYER_TURNS).unwrap_or(0) * AI_PLAYOUT_STEP_CAP
}

/// §2.5 plus R84: the policy never concedes or offers a draw, so only these can occur: a Glitch that
/// voids the match (R679), the Brains' votes (R1843001), Stinkyscape #148.1 Edge of the Universe's
/// flight (R1843002), Jlore Jlards' Valor (R10370005), and with the endings channel
/// `ENDINGS_TERMINAL_REASONS`.
const TERMINAL_REASONS: &[&str] = &[
    "hero-death",
    "both-heroes-dead",
    "turn-cap",
    "alt-win",
    "won-by-effect",
    "voided",
    "voted-out",
    "both-voted-out",
    "fled",
    "fled-decisive",
    "valor",
];

// The deck pool

pub struct PoolExclusion {
    pub id: &'static str,
    #[expect(dead_code, reason = "read by the person editing the list; nothing prints it")]
    pub why: &'static str,
}

/// Cards kept OUT of the fuzz deck pool; must stay empty in a green tree (BUILD definition of done).
pub const POOL_EXCLUSIONS: &[PoolExclusion] = &[];

static EXCLUDED_IDS: LazyLock<IndexSet<&'static str>> =
    LazyLock::new(|| POOL_EXCLUSIONS.iter().map(|entry| entry.id).collect());

/// R10370000: whether a deck of the card game may hold a card of `set`, once it ships.
fn dealt_to_decks(set: SetName) -> bool {
    set != SetName::JloreJlards
}

/// Every deck-legal card: catalog minus tokens (§2.6 L3) and rule-made cards (R1857001) and
/// `POOL_EXCLUSIONS`, previewing every set (R1420), sorted by catalog id.
pub static FUZZ_POOL: LazyLock<Vec<String>> = LazyLock::new(|| {
    let mut pool: Vec<String> = CATALOG
        .iter()
        .filter(|(_, def)| !def.is_token() && !made_by_a_rule(def) && dealt_to_decks(def.set))
        .map(|(id, _)| id.clone())
        .filter(|id| !EXCLUDED_IDS.contains(id.as_str()))
        .collect();
    pool.sort();
    pool
});

/// R1420: `FUZZ_POOL` without the sets that have not shipped, same order. The golden traces deal from it
/// (`golden.rs`), so a set being built never changes a recorded game's decks (§13.1).
pub static SHIPPED_FUZZ_POOL: LazyLock<Vec<String>> = LazyLock::new(|| shipped_only(&FUZZ_POOL));

fn shipped_only(pool: &[String]) -> Vec<String> {
    pool.iter()
        .filter(|id| CATALOG.get(id.as_str()).is_some_and(|def| set_ships(def.set)))
        .cloned()
        .collect()
}

static CARD_NAMES: LazyLock<IndexMap<String, String>> = LazyLock::new(|| {
    CATALOG
        .iter()
        .map(|(id, def)| (id.clone(), format!("{} (#{})", def.name, def.index)))
        .collect()
});

fn describe_card(id: &str) -> String {
    format!(
        "{id} — {}",
        CARD_NAMES.get(id).map_or("unknown card", String::as_str)
    )
}

/// Seeded deck draw (§9.3): one shuffle of the pool, distinct cards (§2.6 L3).
#[cfg(test)]
pub fn decks_for_seed(seed: u32) -> (Vec<String>, Vec<String>) {
    decks_for_seed_from(seed, &FUZZ_POOL)
}

/// `decks_for_seed` over another pool (the golden traces deal from `SHIPPED_FUZZ_POOL`).
pub fn decks_for_seed_from(seed: u32, pool: &[String]) -> (Vec<String>, Vec<String>) {
    let mut rng = Rng::new(&format!("jackioh-fuzz-decks-{seed}"), 0);
    let mut shuffled = rng.shuffle(pool).into_iter();
    let size = usize::try_from(DECK_SIZE).unwrap_or(0);
    let p1 = deal_deck(&mut shuffled, size);
    (p1, deal_deck(&mut shuffled, size))
}

/// One run-start deck's size: `RUN_START_DECK_MIN` to `RUN_START_DECK_MAX`, raised to `forced`
/// (a deck holds `--cards`' cards whole), at most the maximum.
fn run_deck_size(rng: &mut Rng, forced: usize) -> usize {
    let drawn = RUN_START_DECK_MIN + rng.int(RUN_START_DECK_MAX - RUN_START_DECK_MIN + 1);
    let size = usize::try_from(drawn).unwrap_or(0).max(forced);
    size.min(usize::try_from(RUN_START_DECK_MAX).unwrap_or(0))
}

/// The next `size` cards of a shuffled pool as one deck, skipping ids it holds (forced cards). R2511001: a
/// Core card and its Legacy card are two cards, so a deck may hold both.
pub(crate) fn deal_deck(shuffled: &mut impl Iterator<Item = String>, size: usize) -> Vec<String> {
    let mut deck: Vec<String> = Vec::with_capacity(size);
    while deck.len() < size {
        let Some(id) = shuffled.next() else { break };
        if !deck.contains(&id) {
            deck.push(id);
        }
    }
    deck
}

// Forced cards (#2387)

/// How many of a set's cards `--cards <set>` forces per seed: seed k takes the k-th slice in `FUZZ_POOL`'s
/// order, wrapping.
pub const FORCED_SET_CARDS_PER_SEED: usize = 10;

/// Games dealing each changed card into both decks, or `CHANGED_WAVE_MAX_SEEDS` seeds if fewer.
pub const CHANGED_DEALS_PER_CARD: u32 = 20;

/// The most seeds the changed cards' wave plays, keeping `rust (checks, fuzz 200)` in budget.
pub const CHANGED_WAVE_MAX_SEEDS: u32 = 100;

/// Games dealing each changed card on its Radiant face, or `CHANGED_RADIANT_MAX_SEEDS` seeds if fewer: the
/// plain wave's copies are Radiant only by an in-game upgrade.
pub const CHANGED_RADIANT_DEALS_PER_CARD: u32 = 6;

/// The most seeds the Radiant rotation plays, on top of the changed wave, in the same budget.
pub const CHANGED_RADIANT_MAX_SEEDS: u32 = 30;

/// Games dealing each changed card into all four Duos seats, or `CHANGED_DUOS_MAX_SEEDS` seeds if fewer;
/// four-seat games cost more.
pub const CHANGED_DUOS_DEALS_PER_CARD: u32 = 4;

/// The most seeds the changed-Duos rotation plays, in the same budget.
pub const CHANGED_DUOS_MAX_SEEDS: u32 = 16;

/// Handicapped games dealing each changed card into both decks.
pub const CHANGED_HANDICAP_DEALS_PER_CARD: u32 = 4;

/// The most seeds the changed-handicap rotation plays.
pub const CHANGED_HANDICAP_MAX_SEEDS: u32 = 16;

/// Lobbies forcing each changed Battlegrounds piece, or `CHANGED_BG_MAX_SEEDS` lobbies if fewer.
pub const CHANGED_BG_DEALS_PER_ID: u32 = 4;

/// The most lobbies the changed-Battlegrounds rotation plays, in the same budget as the other rotations.
pub const CHANGED_BG_MAX_SEEDS: u32 = 16;

/// Jlards games holding each changed Jlards card, or fewer where `CHANGED_JLARDS_MAX_GAMES` runs out.
pub const CHANGED_JLARDS_DEALS_PER_CARD: u32 = 4;

/// The most games the changed-Jlards rotation plays, in the same budget as the other rotations.
pub const CHANGED_JLARDS_MAX_GAMES: usize = 16;

/// The seeds whose shops the changed-Jlards rotation looks through for the changed ids: enough that every
/// card of the set is held in `CHANGED_JLARDS_DEALS_PER_CARD` of them.
pub const CHANGED_JLARDS_SEARCH_SEEDS: u32 = 400;

/// One lobby of the capped Battlegrounds rotation forces at most this many pieces: a hand holds no more.
pub const CHANGED_BG_WINDOW_CEILING: usize = BG_HAND_MAX;

/// What the Jlards rotation says of an id no played seed held.
const PASSED_OVER_JLARDS_UNHELD: &str = "no played seed held it";

/// What the Battlegrounds rotation passes over of an id unknown to the content.
const PASSED_OVER_UNKNOWN_BG: &str = "unknown to Battlegrounds content";

/// What it says of a known id no lobby of the rotation held.
const PASSED_OVER_UNHELD: &str = "no lobby held it";

/// The seed the rotation's lobbies play under, so a `reproduce:` line replays one.
const CHANGED_BG_SEED: &str = "changed-bg";

/// One seed of a capped plain or Duos rotation forces at most this many cards.
pub const CHANGED_WINDOW_DECK_CEILING: usize = DECK_SIZE as usize;

/// One seed of the capped Radiant rotation forces at most this many cards.
pub const CHANGED_RADIANT_WINDOW_STARTER_CEILING: usize = RUN_STARTER_SIZE;

fn gcd(a: usize, b: usize) -> usize {
    if b == 0 { a } else { gcd(b, a % b) }
}

fn widened_per_seed(count: usize, deals: u32, cap: u32, ceiling: usize) -> usize {
    let base = FORCED_SET_CARDS_PER_SEED.min(count);
    if rotation_seeds(count, base, deals) <= cap {
        return base;
    }
    let cap = usize::try_from(cap).unwrap_or(usize::MAX).max(1);
    base.max(count.div_ceil(cap)).min(ceiling)
}

fn resolved_and_never(cards: &[String], coverage: &Coverage) -> (Vec<String>, Vec<String>) {
    cards
        .iter()
        .filter(|id| coverage.dealt.contains(*id))
        .cloned()
        .partition(|id| coverage.radiant.contains(id))
}

/// The fewest seeds from seed 1 after which `Forcing::for_seed`'s windows of `per_seed` of `count` cards
/// have dealt every card equally often, at least `deals` each: the windows advance `per_seed` a seed and
/// wrap, so the cards come round after `count / gcd(per_seed, count)` seeds. 0 when nothing is dealt.
pub(crate) fn rotation_seeds(count: usize, per_seed: usize, deals: u32) -> u32 {
    if count == 0 || per_seed == 0 {
        return 0;
    }
    let per_seed = per_seed.min(count);
    let divisor = gcd(per_seed, count);
    let (round, per_round) = (count / divisor, per_seed / divisor);
    let rounds = usize::try_from(deals).unwrap_or(usize::MAX).div_ceil(per_round);
    u32::try_from(round.saturating_mul(rounds)).unwrap_or(u32::MAX)
}

/// What `PassedOver` says of an id the catalog lacks.
const PASSED_OVER_UNKNOWN: &str = "unknown to the catalog";
/// What it says of a card outside `FUZZ_POOL`.
const PASSED_OVER_OUTSIDE_POOL: &str = "outside FUZZ_POOL";

/// A changed id `Forcing::from_changed` left out, and why.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct PassedOver {
    pub(crate) id: String,
    pub(crate) reason: &'static str,
}

/// What `--cards` deals into both decks of every seed; the default forces nothing.
#[derive(Clone, Debug, Default)]
pub(crate) struct Forcing {
    named: Vec<String>,
    /// The ids, each token resolved to its carrier (`golden::resolve_force`), or the set's cards.
    cards: Vec<String>,
    /// How many of `cards` one seed forces: all of an id list, `FORCED_SET_CARDS_PER_SEED` of a set's.
    per_seed: usize,
    /// Whether the games pin the forced cards Radiant: each seed is a dungeon fight.
    radiant: bool,
    /// The changed ids `from_changed` left out, with why (#6150); empty for `--cards`.
    passed_over: Vec<PassedOver>,
}

impl Forcing {
    pub(crate) fn pinned_radiant(&self) -> Forcing {
        Forcing {
            radiant: true,
            ..self.clone()
        }
    }

    pub(crate) fn from_cards(named: &[String]) -> anyhow::Result<Forcing> {
        if named.is_empty() {
            return Ok(Forcing::default());
        }
        let _preview = preview_every_set();
        if let Some(set) = SetName::ALL
            .iter()
            .copied()
            .find(|known| named.iter().any(|entry| entry == known.as_str()))
        {
            if named.len() > 1 {
                bail!(
                    "--cards takes card ids or one set's name, not {}",
                    named.join(",")
                );
            }
            let cards: Vec<String> = FUZZ_POOL
                .iter()
                .filter(|id| CATALOG.get(id.as_str()).is_some_and(|def| def.set == set))
                .cloned()
                .collect();
            if cards.is_empty() {
                bail!("--cards {}: the set holds no card a deck may hold", set.as_str());
            }
            let per_seed = FORCED_SET_CARDS_PER_SEED.min(cards.len());
            return Ok(Forcing {
                named: named.to_vec(),
                cards,
                per_seed,
                radiant: false,
                passed_over: Vec::new(),
            });
        }
        let cards = resolve_force(named).context("--cards")?;
        if cards.len() > usize::try_from(DECK_SIZE).unwrap_or(0) {
            bail!("--cards: {} cards do not fit a deck of {DECK_SIZE}", cards.len());
        }
        Ok(Forcing {
            named: named.to_vec(),
            cards: cards.clone(),
            per_seed: cards.len(),
            radiant: false,
            passed_over: Vec::new(),
        })
    }

    /// What the changed cards `ids` force: each as `--cards` forces it (R1420), only what `FUZZ_POOL` can
    /// deal; the rest go to `passed_over` with a reason (R1857001, #6150).
    pub(crate) fn from_changed(ids: &[String]) -> Forcing {
        Forcing::from_changed_in(ids, &FUZZ_POOL)
    }

    /// `from_changed` over a sorted test `pool`.
    fn from_changed_in(ids: &[String], pool: &[String]) -> Forcing {
        let _preview = preview_every_set();
        let mut cards: Vec<String> = Vec::new();
        let mut passed_over: Vec<PassedOver> = Vec::new();
        for id in ids {
            let reason = match CATALOG.get(id.as_str()) {
                None => PASSED_OVER_UNKNOWN,
                Some(def) => match carrier_or_refusal(id, def) {
                    Ok(card) if pool.binary_search(&card).is_ok() => {
                        cards.push(card);
                        continue;
                    }
                    Ok(_) => PASSED_OVER_OUTSIDE_POOL,
                    Err(refusal) => refusal.reason(),
                },
            };
            passed_over.push(PassedOver {
                id: id.clone(),
                reason,
            });
        }
        cards.sort();
        cards.dedup();
        passed_over.sort();
        passed_over.dedup();
        Forcing {
            named: cards.clone(),
            per_seed: FORCED_SET_CARDS_PER_SEED.min(cards.len()),
            cards,
            passed_over,
            radiant: false,
        }
    }

    /// The summary's passed-over line (#6150), if any.
    pub(crate) fn passed_over_line(&self) -> Option<String> {
        if self.passed_over.is_empty() {
            return None;
        }
        let entries: Vec<String> = self
            .passed_over
            .iter()
            .map(|passed| format!("{} ({})", passed.id, passed.reason))
            .collect();
        Some(format!("changed cards passed over: {}", shown_ids(&entries)))
    }

    pub(crate) fn widened(&self, deals: u32, cap: u32, ceiling: usize) -> Forcing {
        Forcing {
            per_seed: widened_per_seed(self.cards.len(), deals, cap, ceiling),
            ..self.clone()
        }
    }

    pub(crate) fn undealt_ids(&self, seeds: u32) -> Vec<String> {
        let mut dealt: IndexSet<String> = IndexSet::new();
        for seed in 1..=seeds {
            dealt.extend(self.for_seed(seed));
        }
        self.cards
            .iter()
            .filter(|id| !dealt.contains(*id))
            .cloned()
            .collect()
    }

    pub(crate) fn dealt_none_line(&self, seeds: u32) -> Option<String> {
        let undealt = self.undealt_ids(seeds);
        if undealt.is_empty() {
            return None;
        }
        Some(format!(
            "changed cards dealt none of: {} ({})",
            undealt.len(),
            shown_ids(&undealt)
        ))
    }

    pub(crate) fn for_seed(&self, seed: u32) -> Vec<String> {
        let count = self.cards.len();
        if self.per_seed >= count {
            return self.cards.clone();
        }
        let turn = usize::try_from(seed.saturating_sub(1)).unwrap_or(0) % count;
        let first = (turn * self.per_seed) % count;
        (first..first + self.per_seed)
            .map(|at| self.cards[at % count].clone())
            .collect()
    }

    pub(crate) fn deal(&self, seed: u32, decks: (Vec<String>, Vec<String>)) -> (Vec<String>, Vec<String>) {
        let forced = self.for_seed(seed);
        if forced.is_empty() {
            return decks;
        }
        (force_into(&decks.0, &forced), force_into(&decks.1, &forced))
    }

    /// `decks` with this seed's forced cards in all four Duos seats; no rng drawn.
    pub(crate) fn deal_duos(&self, seed: u32, decks: DuosDecks) -> DuosDecks {
        let forced = self.for_seed(seed);
        if forced.is_empty() {
            return decks;
        }
        DuosDecks {
            a1: force_into(&decks.a1, &forced),
            a2: force_into(&decks.a2, &forced),
            b1: force_into(&decks.b1, &forced),
            b2: force_into(&decks.b2, &forced),
        }
    }

    fn play(
        &self,
        seed: u32,
        decks: (Vec<String>, Vec<String>),
        play: impl FnOnce((Vec<String>, Vec<String>)) -> Result<Passed, Failure>,
    ) -> Result<Passed, Failure> {
        play(self.deal(seed, decks)).map_err(|failure| Failure {
            forced: self.for_seed(seed),
            ..failure
        })
    }

    pub(crate) fn summary_line(&self) -> Option<String> {
        self.summary_line_in("both decks of every seed", "both decks of each seed")
    }

    pub(crate) fn summary_line_duos(&self) -> Option<String> {
        self.summary_line_in(
            "all four seats' decks of every seed",
            "all four seats' decks of each seed",
        )
    }

    fn summary_line_in(&self, every: &str, each: &str) -> Option<String> {
        if self.cards.is_empty() {
            return None;
        }
        let named = self.named.join(",");
        let pinned = if self.radiant {
            ", pinned Radiant (each seed starts as a dungeon fight)"
        } else {
            ""
        };
        if self.per_seed < self.cards.len() {
            Some(format!(
                "  forced (--cards {named}): {} of its {} cards into {each}, in turn{pinned}\n",
                self.per_seed,
                self.cards.len()
            ))
        } else {
            Some(format!(
                "  forced (--cards {named}): {} into {every}{pinned}\n",
                self.cards.join(", ")
            ))
        }
    }

    pub(crate) fn json(&self) -> Value {
        if self.cards.is_empty() {
            return Value::Null;
        }
        let mut forced = json!({ "named": self.named, "cards": self.cards, "perSeed": self.per_seed });
        if self.radiant {
            forced["radiant"] = Value::Bool(true);
        }
        forced
    }
}

// Starting states (#1503)

/// What a game starts from beyond its decks: the setup inputs a plain deal never sets (§9.3).
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum StartKind {
    #[default]
    Plain,
    /// A dealt deck for one seat or both, its library unknown to its owner's view (R433).
    Dealt,
    /// Each seat's last board, which C+ #29 Portal to the Past can bring back (R417, R564).
    LastBoards,
    /// The two boards a Glitch may put on the field (R678).
    GlitchBoards,
    /// A dungeon fight's start: marks and a run's handicaps, no boards.
    Run,
    /// A game of Jlore Jlards (§19), which deals its own decks. `--jlards`'s alone.
    Jlards,
}

impl StartKind {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            StartKind::Plain => "plain",
            StartKind::Dealt => "dealt",
            StartKind::LastBoards => "last-boards",
            StartKind::GlitchBoards => "glitch-boards",
            StartKind::Run => "run",
            StartKind::Jlards => "jlards",
        }
    }
}

/// The starts the gate and the handicapped wave deal.
pub(crate) const START_KINDS: [StartKind; 5] = [
    StartKind::Plain,
    StartKind::Dealt,
    StartKind::LastBoards,
    StartKind::GlitchBoards,
    StartKind::Run,
];

const DRAWN_STARTS: [StartKind; 3] = [StartKind::Dealt, StartKind::LastBoards, StartKind::GlitchBoards];

/// The share of seeds, in both waves, starting from one of `DRAWN_STARTS`, from each seed's own `start-`
/// stream, so no other stream moves.
pub const START_STATE_SHARE: f64 = 0.5;

/// The share of seeds, in both waves, starting as a dungeon fight; a strawman. From the seed's own
/// `run-start-` stream before the `start-` draw, so no other seed moves.
pub const RUN_START_SHARE: f64 = 0.15;

/// R6369000: the share of the gate's seeds played in a format, one of `Format::ALL` drawn uniformly, from each
/// seed's own `format-` stream, so no other stream moves; a strawman.
pub const FORMAT_SHARE: f64 = 0.2;

/// The name the summary and `--json` count a game with no format by.
const NO_FORMAT: &str = "all";

/// The fewest cards a run-start deck holds: a run's starting deck (`RUN_STARTER_SIZE`, DR3).
const RUN_START_DECK_MIN: i32 = RUN_STARTER_SIZE as i32;

/// The most cards a run-start deck holds: the library cap (R184), which `RUN_DECK_MAX` restates.
const RUN_START_DECK_MAX: i32 = RUN_DECK_MAX as i32;

/// The most health a run-start hero begins with: the final boss's (`RUN_TIERS`, R3586001); the least is 1
/// (R290).
const RUN_START_HERO_HEALTH_MAX: i32 = RUN_TIERS[RUN_TIERS.len() - 1]
    .hero_health
    .expect("the final boss's row sets its health");

/// The largest Armor a placeholder Combat artifact gives per level (R2922001: `Temp Crown`, R5243000).
const RUN_START_ARMOR_AMOUNT: i32 = 6;

/// The most opening cards a placeholder Combat artifact gives per level (R2922001: `Temp Final Relic`).
const RUN_START_OPENING_AMOUNT: i32 = 2;

/// The most Armor a run-start hero begins with (R2922000): a Combat artifact at its top level
/// (`RUN_ARTIFACT_LEVEL_MAX`) gives its effect once per level (R2922001).
const RUN_START_ARMOR_MAX: i32 = RUN_START_ARMOR_AMOUNT * RUN_ARTIFACT_LEVEL_MAX;

/// The most opening cards a run-start seat draws beyond the usual (R182, R2922001).
const RUN_START_OPENING_MAX: i32 = RUN_START_OPENING_AMOUNT * RUN_ARTIFACT_LEVEL_MAX;

/// The most crystals a run-start seat gains, to bonus and cap together (R181); a strawman (R2922001).
const RUN_START_MANA_MAX: i32 = 3;

/// The most Buffs a marked card of a run-start deck is dealt with (R2702000). A strawman.
const RUN_START_BUFFS_MAX: i32 = 3;

/// The chance a run-start deck card is drawn a mark (Radiant, Buffed or both).
const RUN_START_MARK_CHANCE: f64 = 0.3;

const DEALT_SEATS: [&[PlayerId]; 3] = [&[PlayerId::P1], &[PlayerId::P2], &[PlayerId::P1, PlayerId::P2]];

/// The most cards a manufactured board draws from `BOARD_POOL`: every zone of both sides (R417).
const BOARD_MOST_CARDS: i32 = PLAYER_IDS.len() as i32 * (UNIT_ZONES + BACKROW_ZONES);

/// The head of a readable fused id (R179), before its two ingredients.
const BOARD_FUSED_HEAD: &str = "t-1:";

/// Every catalog card that can stand on the field as a game ends: Units (tokens included, R11, R417),
/// Traps, Field Spells and Field Traps, every set (R1420). Sorted by catalog id.
static BOARD_POOL: LazyLock<Vec<String>> = LazyLock::new(|| {
    let mut pool: Vec<String> = CATALOG
        .iter()
        .filter(|(_, def)| def.type_ != CardType::Spell && dealt_to_decks(def.set))
        .map(|(id, _)| id.clone())
        .collect();
    pool.sort();
    pool
});

/// A manufactured board's cards (`BOARD_POOL`) and fusable Units (`FUSABLE_UNITS`).
pub(crate) type BoardPools<'a> = (&'a [String], &'a [String]);

/// Both board pools cut to Core cards (`golden record --core`).
pub(crate) fn core_board_pools() -> (Vec<String>, Vec<String>) {
    let core = |pool: &[String]| -> Vec<String> {
        pool.iter()
            .filter(|id| {
                CATALOG
                    .get(id.as_str())
                    .is_some_and(|def| def.set == SetName::Core)
            })
            .cloned()
            .collect()
    };
    (core(&BOARD_POOL), core(&FUSABLE_UNITS))
}

/// R23, R4353000, R9131000: never fuses a card Immutable on either face.
pub(crate) fn is_immutable(def: &CardDef) -> bool {
    [false, true]
        .into_iter()
        .any(|radiant| jackioh_engine::layers::immutable_face(def, radiant))
}

/// The Units a manufactured board's fused card can be made of: no token, and no Immutable card (R23).
pub(crate) static FUSABLE_UNITS: LazyLock<Vec<String>> = LazyLock::new(|| {
    let mut pool: Vec<String> = CATALOG
        .iter()
        .filter(|(_, def)| def.type_ == CardType::Unit && !def.is_token() && dealt_to_decks(def.set))
        .filter(|(_, def)| !is_immutable(def))
        .map(|(id, _)| id.clone())
        .collect();
    pool.sort();
    pool
});

/// One seat's board, as the server keeps it (R417, R564): up to `BOARD_MOST_CARDS` distinct `BOARD_POOL`
/// cards, each on a coin-drawn face, and one fused Unit of two `FUSABLE_UNITS` (R179).
fn manufactured_board(rng: &mut Rng, pools: BoardPools) -> Vec<LastBoardEntry> {
    let (board_pool, fusable_units) = pools;
    let count = usize::try_from(1 + rng.int(BOARD_MOST_CARDS)).unwrap_or(1);
    let cards = rng.shuffle(board_pool);
    let mut board: Vec<LastBoardEntry> = cards
        .into_iter()
        .take(count)
        .map(|def_id| LastBoardEntry {
            def_id,
            radiant: rng.coin(),
        })
        .collect();
    if let [first, second, ..] = rng.shuffle(fusable_units).as_slice() {
        board.push(LastBoardEntry {
            def_id: format!("{BOARD_FUSED_HEAD}{first}+{second}"),
            radiant: rng.coin(),
        });
    }
    board
}

/// What a dungeon fight sets at its start for both seats, from `rng` alone, p1 then p2: each seat's
/// handicap (from `base`'s, the handicapped wave's tier or a human's, R180, plus `run_fight_setup`'s changes
/// in `crates/run/src/fight.rs`: deck size R184, hero health R290, Armor R2922000, opening cards R182,
/// crystals R181) and its deck's marks (R2702000). Every handicap is explicit, so
/// `standard_deck_size` never reads its deck's length (R1705003).
fn run_start_inputs(
    rng: &mut Rng,
    base: Option<PerPlayerOpt<Handicap>>,
    decks: &(Vec<String>, Vec<String>),
) -> (PerPlayerOpt<Handicap>, PerPlayerOpt<Vec<DeckMark>>) {
    let base = base.unwrap_or_default();
    let mut handicaps = PerPlayerOpt::default();
    let mut marks = PerPlayerOpt::default();
    for (player, deck) in [(PlayerId::P1, &decks.0), (PlayerId::P2, &decks.1)] {
        let mut handicap = base.get(player).copied().unwrap_or(HUMAN_HANDICAP);
        handicap.deck_size = i32::try_from(deck.len()).unwrap_or(i32::MAX);
        handicap.hero_health = Some(1 + rng.int(RUN_START_HERO_HEALTH_MAX));
        let armor = rng.int(RUN_START_ARMOR_MAX + 1);
        handicap.hero_armor = (armor > 0).then_some(armor);
        handicap.extra_opening_cards += rng.int(RUN_START_OPENING_MAX + 1);
        let mana = rng.int(RUN_START_MANA_MAX + 1);
        handicap.mana_bonus += mana;
        handicap.mana_cap += mana;
        let mut list = Vec::new();
        for index in 0..deck.len() {
            if rng.chance(RUN_START_MARK_CHANCE) {
                let radiant = rng.coin();
                let upgrades = rng.int(RUN_START_BUFFS_MAX + 1);
                if radiant || upgrades > 0 {
                    list.push(DeckMark {
                        index,
                        radiant,
                        upgrades,
                    });
                }
            }
        }
        *handicaps.slot(player) = Some(handicap);
        *marks.slot(player) = Some(list);
    }
    (handicaps, marks)
}

/// Marks the first `count` deck indices of both seats Radiant, keeping a mark's drawn upgrades;
/// forced cards sit first, and `run_deck_size` keeps a deck at least `forced` long.
fn pin_radiant(marks: Option<&mut PerPlayerOpt<Vec<DeckMark>>>, count: usize) {
    let Some(marks) = marks else { return };
    for player in PLAYER_IDS {
        let list = marks.slot(player).get_or_insert_with(Vec::new);
        for index in 0..count {
            match list.iter_mut().find(|mark| mark.index == index) {
                Some(mark) => mark.radiant = true,
                None => list.push(DeckMark {
                    index,
                    radiant: true,
                    upgrades: 0,
                }),
            }
        }
        list.sort_by_key(|mark| mark.index);
    }
}

// The endings channel (#1572)

/// The share of seeds, in both 1v1 waves, taking the endings channel, from the seed's `endings-` stream.
pub const ENDINGS_SHARE: f64 = 0.25;
/// Per step in a channel game: the chance it concedes, expires a disconnect or reaches the match ceiling
/// in the policy's place (§2.5, R79).
pub const ENDINGS_END_CHANCE: f64 = 0.004;
/// Per step while a draw offer stands: the chance its addressee answers it (R36); an unanswered offer
/// lapses with its turn (R269).
pub const ENDINGS_ANSWER_CHANCE: f64 = 0.2;
/// Per step: the chance it sends an offer, an emote (R1127), a timeout (R268) or the R345 setting.
pub const ENDINGS_ACT_CHANCE: f64 = 0.03;

/// The endings only the channel reaches.
pub(crate) const ENDINGS_TERMINAL_REASONS: &[&str] =
    &["concede", "draw-accepted", "disconnect", "match-ceiling"];

fn listed(state: &GameState, seat: PlayerId, keep: fn(&ActionBody) -> bool) -> Vec<ActionBody> {
    legal_actions(state, seat).into_iter().filter(keep).collect()
}

/// What the endings channel sends at `state` in the policy's place, from which seat, or `None` when the
/// policy acts. `rng` is the `endings-steps-` stream. An offer, its answer and an emote go only while
/// `legal_actions` lists them; the rest are the server's, which `reduce` takes from either seat.
pub(crate) fn endings_action(
    state: &GameState,
    player: PlayerId,
    rng: &mut Rng,
) -> Option<(PlayerId, ActionBody)> {
    let seats = [player, opponent_of(player)];
    if rng.chance(ENDINGS_END_CHANCE) {
        let seat = *rng.pick(&seats)?;
        let endings = [
            ActionBody::Concede,
            ActionBody::DisconnectExpired { player: seat },
            ActionBody::CeilingReached,
        ];
        return rng.pick(&endings).map(|body| (seat, body.clone()));
    }
    // R36, R269: the seat with an offer to answer is the one the active player made it to.
    if let Some(&seat) = seats.iter().find(|seat| has_standing_draw_offer(state, **seat))
        && rng.chance(ENDINGS_ANSWER_CHANCE)
    {
        let answers = listed(state, seat, |body| matches!(body, ActionBody::AnswerDraw { .. }));
        return rng.pick(&answers).map(|body| (seat, body.clone()));
    }
    if !rng.chance(ENDINGS_ACT_CHANCE) {
        return None;
    }
    let mut acts: Vec<(PlayerId, ActionBody)> = Vec::new();
    for seat in seats {
        let offered = listed(state, seat, |body| {
            matches!(body, ActionBody::OfferDraw | ActionBody::Emote { .. })
        });
        acts.extend(offered.into_iter().map(|body| (seat, body)));
        acts.push((seat, ActionBody::Timeout));
        let enabled = state.players[seat].auto_end_turn == Some(false);
        acts.push((seat, ActionBody::SetAutoEndTurn { enabled }));
    }
    rng.pick(&acts).cloned()
}

// Playing one game with the real policy

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FailureStage {
    Play,
    Termination,
    Replay,
    Invariant,
    Growth,
    Probe,
    Checkpoint,
    Stall,
}

impl FailureStage {
    fn as_str(self) -> &'static str {
        match self {
            FailureStage::Play => "play",
            FailureStage::Termination => "termination",
            FailureStage::Replay => "replay",
            FailureStage::Invariant => "invariant",
            FailureStage::Growth => "growth",
            FailureStage::Probe => "probe",
            FailureStage::Checkpoint => "checkpoint",
            FailureStage::Stall => "stall",
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct At {
    turn: i32,
    actions: usize,
}

/// A failure carrying its stage, so the report can group by kind, and how far the game got (a raw panic
/// out of `play_game` leaves no run to read that from).
#[derive(Debug)]
struct FuzzFailure {
    stage: FailureStage,
    message: String,
    at: At,
    /// The step behind the failure; boxed.
    trace: Option<Box<StepTrace>>,
}

impl FuzzFailure {
    fn new(stage: FailureStage, message: String, at: At) -> FuzzFailure {
        FuzzFailure {
            stage,
            message,
            at,
            trace: None,
        }
    }

    fn with_trace(mut self, trace: StepTrace) -> FuzzFailure {
        self.trace = Some(Box::new(trace));
        self
    }
}

/// The step a failing seed stopped at, printed under its `message:`: the action, those before it and one
/// step's events, capped by `TRACE_EVENTS_SHOWN`. Built only on a failure, outside `signature_of`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct StepTrace {
    /// Which step: `step 12`, `before step 12`, `step 12 (refused)`, `setup` or `I14 branch after step 12`.
    pub(crate) label: String,
    /// The action as logged, JSON with seat and nonce; `None` at setup.
    pub(crate) action: Option<String>,
    /// `step N <action>` of the steps before this one, oldest first.
    pub(crate) earlier: Vec<String>,
    /// Whose events: `step 12`, `step 11 (the previous step)`, `setup` or `the branch`.
    pub(crate) events_of: String,
    pub(crate) total: usize,
    /// The events counted by type, most first, ties by name.
    pub(crate) by_type: Vec<(String, usize)>,
    pub(crate) head: Vec<String>,
    pub(crate) tail: Vec<String>,
}

impl StepTrace {
    pub(crate) fn new<A: Serialize, E: Serialize>(
        label: String,
        acting: Option<&A>,
        log: &[A],
        events_of: String,
        events: &[E],
        event_type: impl Fn(&E) -> String,
    ) -> StepTrace {
        let first = log.len().saturating_sub(TRACE_EARLIER_ACTIONS);
        let earlier = log[first..]
            .iter()
            .enumerate()
            .map(|(offset, action)| clip(format!("step {} {}", first + offset + 1, json_of(action))))
            .collect();
        let mut counts: IndexMap<String, usize> = IndexMap::new();
        for event in events {
            *counts.entry(event_type(event)).or_default() += 1;
        }
        let mut by_type: Vec<(String, usize)> = counts.into_iter().collect();
        by_type.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        let line = |event: &E| clip(json_of(event));
        let (head, tail) = if events.len() > TRACE_EVENTS_SHOWN {
            (
                events[..TRACE_EVENTS_HEAD].iter().map(line).collect(),
                events[events.len() - (TRACE_EVENTS_SHOWN - TRACE_EVENTS_HEAD)..]
                    .iter()
                    .map(line)
                    .collect(),
            )
        } else {
            (events.iter().map(line).collect(), Vec::new())
        };
        StepTrace {
            label,
            action: acting.map(|action| clip(json_of(action))),
            earlier,
            events_of,
            total: events.len(),
            by_type,
            head,
            tail,
        }
    }

    fn setup(events: &[GameEvent]) -> StepTrace {
        StepTrace::new(
            "setup".to_string(),
            None,
            &[] as &[Action],
            "setup".to_string(),
            events,
            game_event_type,
        )
    }

    fn after_step(log: &[Action], events: &[GameEvent]) -> StepTrace {
        let step = log.len();
        StepTrace::new(
            format!("step {step}"),
            log.last(),
            &log[..step.saturating_sub(1)],
            format!("step {step}"),
            events,
            game_event_type,
        )
    }

    fn before_step(log: &[Action], acting: &Action, last_events: &[GameEvent], refused: bool) -> StepTrace {
        let step = log.len() + 1;
        StepTrace::new(
            if refused {
                format!("step {step} (refused)")
            } else {
                format!("before step {step}")
            },
            Some(acting),
            log,
            if log.is_empty() {
                "setup".to_string()
            } else {
                format!("step {} (the previous step)", log.len())
            },
            last_events,
            game_event_type,
        )
    }

    fn branch(log: &[Action], finding: &ListedFinding) -> StepTrace {
        StepTrace::new(
            format!("I14 branch after step {}", log.len()),
            Some(&finding.action),
            log,
            "the branch".to_string(),
            &finding.events,
            game_event_type,
        )
    }

    pub(crate) fn elided(&self) -> usize {
        self.total - self.head.len() - self.tail.len()
    }

    pub(crate) fn lines(&self) -> Vec<String> {
        let mut lines = vec![format!("  trace: {}", self.label)];
        if let Some(action) = &self.action {
            lines.push(format!("    action: {action}"));
        }
        if !self.earlier.is_empty() {
            lines.push("    earlier actions:".to_string());
            lines.extend(self.earlier.iter().map(|earlier| format!("      {earlier}")));
        }
        let counts = if self.by_type.is_empty() {
            "none".to_string()
        } else {
            self.by_type
                .iter()
                .map(|(name, n)| format!("{name}×{n}"))
                .collect::<Vec<_>>()
                .join(", ")
        };
        lines.push(format!(
            "    events of {}: {} in all; by type: {counts}",
            self.events_of, self.total
        ));
        lines.extend(self.head.iter().map(|event| format!("      {event}")));
        if self.elided() > 0 {
            lines.push(format!("      … {} more", self.elided()));
        }
        lines.extend(self.tail.iter().map(|event| format!("      {event}")));
        lines
    }

    pub(crate) fn json(&self) -> Value {
        json!({
            "label": self.label,
            "action": self.action,
            "earlier": self.earlier,
            "eventsOf": self.events_of,
            "eventCount": self.total,
            "byType": self.by_type.iter().cloned().collect::<IndexMap<_, _>>(),
            "events": self.head.iter().chain(&self.tail).collect::<Vec<_>>(),
            "elided": self.elided(),
        })
    }
}

fn game_event_type(event: &GameEvent) -> String {
    event.event_type().as_str().to_string()
}

pub(crate) fn json_of(value: &impl Serialize) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

pub(crate) fn clip(text: String) -> String {
    if text.chars().count() <= TRACE_LINE_CHARS {
        return text;
    }
    let mut cut: String = text.chars().take(TRACE_LINE_CHARS).collect();
    cut.push('…');
    cut
}

#[derive(Clone)]
struct GameRun {
    state: GameState,
    log: Vec<Action>,
    decks: (Vec<String>, Vec<String>),
    heaviest: Heaviest,
    /// Prefix lengths whose end state held paused work, 0 the setup state; the checkpoint draws from these.
    paused: Vec<usize>,
    played: IndexSet<String>,
    radiant: IndexSet<String>,
    /// I18: the attacks held to their forecast.
    forecast_judged: usize,
}

fn pending_label(state: &GameState) -> String {
    match &state.pending {
        None => "none".to_string(),
        Some(pending) => format!("\"{}\"", pending.kind),
    }
}

/// With a prompt open only its holder may act (§9.3); otherwise the active player. R265: while both
/// mulligans are open either seat may answer first; `order` picks which.
pub(crate) fn actor_of(state: &GameState, order: &mut Rng) -> PlayerId {
    if mulligan_owed(state).len() == 2 && order.coin() {
        PlayerId::P2
    } else {
        seat_to_act(state).unwrap_or(state.active)
    }
}

/// The pools a game's decks are dealt from: the plain (and Run) start's, then the handicapped wave's.
pub(crate) type DealPools<'a> = (&'a [String], &'a [String]);

/// What one game is played as: the seed naming its streams, the handicapped seat (`handicap_for_seed`) in
/// the handicapped wave, and its start (`StartKind`). Both waves share one loop.
#[derive(Clone, Copy, Debug)]
pub(crate) struct GameSetup {
    seed: u32,
    rotation: Option<SeedHandicap>,
    start: StartKind,
    endings: bool,
    /// Whether the game is a corpus record's (R1705003).
    recorded: bool,
    /// How many leading deck indices of a `Run` start are pinned Radiant: the forced cards.
    radiant: usize,
    /// R6369000: the format the game is set up in, if any.
    format: Option<Format>,
    strides: Strides,
}

impl GameSetup {
    fn gate(seed: u32) -> GameSetup {
        GameSetup::plain(seed)
            .with_drawn_start()
            .with_drawn_endings()
            .with_drawn_format()
    }

    pub(crate) fn plain(seed: u32) -> GameSetup {
        GameSetup {
            seed,
            rotation: None,
            start: StartKind::Plain,
            endings: false,
            recorded: false,
            radiant: 0,
            format: None,
            strides: Strides::FUZZ,
        }
    }

    /// The Radiant rotation's game for `seed`: a dungeon fight, `pinned` leading indices Radiant.
    fn radiant(seed: u32, pinned: usize) -> GameSetup {
        GameSetup {
            start: StartKind::Run,
            radiant: pinned,
            ..GameSetup::plain(seed)
        }
        .with_drawn_endings()
    }

    /// A game of Jlore Jlards (`--jlards`).
    pub(crate) fn jlards(seed: u32) -> GameSetup {
        GameSetup {
            start: StartKind::Jlards,
            ..GameSetup::plain(seed)
        }
    }

    fn handicapped(seed: u32) -> GameSetup {
        GameSetup {
            seed,
            rotation: Some(handicap_for_seed(seed)),
            start: StartKind::Plain,
            endings: false,
            recorded: false,
            radiant: 0,
            format: None,
            strides: Strides::FUZZ,
        }
        .with_drawn_start()
        .with_drawn_endings()
    }

    /// `self` with the start its seed draws: `Run` on `RUN_START_SHARE` of seeds (`run-start-` stream, no
    /// board); else on `START_STATE_SHARE` one of `DRAWN_STARTS` (`start-`), else `Plain`.
    fn with_drawn_start(self) -> GameSetup {
        if Rng::new(&self.stream("run-start-"), 0).chance(RUN_START_SHARE) {
            return GameSetup {
                start: StartKind::Run,
                ..self
            };
        }
        let mut rng = Rng::new(&self.stream("start-"), 0);
        let start = if rng.chance(START_STATE_SHARE) {
            rng.pick(&DRAWN_STARTS).copied().unwrap_or(StartKind::Plain)
        } else {
            StartKind::Plain
        };
        GameSetup { start, ..self }
    }

    /// R6369000: `self` in a format on `FORMAT_SHARE` of seeds, one of `Format::ALL`, from the `format-` stream.
    fn with_drawn_format(self) -> GameSetup {
        let mut rng = Rng::new(&self.stream("format-"), 0);
        let format = if rng.chance(FORMAT_SHARE) {
            rng.pick(Format::ALL).copied()
        } else {
            None
        };
        GameSetup { format, ..self }
    }

    /// `golden record`'s game for `seed` (the handicapped wave's when `handicapped`), its start and format given,
    /// not drawn, and no endings channel (#7332).
    pub(crate) fn pinned(
        seed: u32,
        handicapped: bool,
        start: StartKind,
        format: Option<Format>,
    ) -> GameSetup {
        let base = if handicapped {
            GameSetup {
                rotation: Some(handicap_for_seed(seed)),
                ..GameSetup::plain(seed)
            }
        } else {
            GameSetup::plain(seed)
        };
        GameSetup {
            start,
            format,
            ..base
        }
    }

    /// R6369000: what the decks are dealt from: `pool`, or its cards of the format's sets, same order.
    fn deck_pool_from(&self, pool: &[String]) -> Vec<String> {
        let Some(format) = self.format else {
            return pool.to_vec();
        };
        pool.iter()
            .filter(|id| CATALOG.get(id.as_str()).is_some_and(|def| format.holds(def.set)))
            .cloned()
            .collect()
    }

    /// `self` taking the endings channel on `ENDINGS_SHARE` of seeds, from the `endings-` stream.
    fn with_drawn_endings(self) -> GameSetup {
        let endings = Rng::new(&self.stream("endings-"), 0).chance(ENDINGS_SHARE);
        GameSetup { endings, ..self }
    }

    /// The stream named `kind` (`""` for the game's own, `policy-`, `policy-order-`, `checkpoint-`,
    /// `endings-`, `endings-steps-`): `jackioh-fuzz-<kind><seed>`, `jackioh-fuzz-handicap-<kind><seed>` in
    /// the handicapped wave.
    pub(crate) fn stream(&self, kind: &str) -> String {
        let wave = if self.rotation.is_some() { "handicap-" } else { "" };
        format!("jackioh-fuzz-{wave}{kind}{}", self.seed)
    }

    fn handicaps(&self) -> Option<PerPlayerOpt<Handicap>> {
        self.rotation.map(|SeedHandicap { seat, handicap, .. }| {
            let mut handicaps = PerPlayerOpt::default();
            *handicaps.slot(seat) = Some(handicap);
            handicaps
        })
    }

    /// The decks dealt before `--cards` forces any: the wave's own, or for a `Run` start each seat's
    /// `RUN_START_DECK_MIN` to `RUN_START_DECK_MAX` cards from the `run-start-decks-` stream, at least
    /// `forced` long so forced cards (put first) stay whole.
    fn decks(&self, forced: usize) -> (Vec<String>, Vec<String>) {
        self.decks_from(forced, (&FUZZ_POOL, &HANDICAP_POOL))
    }

    /// `decks` dealt from `pools` (the plain and Run pool, the handicapped wave's), as the golden traces deal
    /// from the shipped sets alone (R1420, §13.1).
    pub(crate) fn decks_from(&self, forced: usize, pools: DealPools) -> (Vec<String>, Vec<String>) {
        if self.start == StartKind::Jlards {
            return (Vec::new(), Vec::new());
        }
        let (fuzz_pool, handicap_pool) = pools;
        if self.start == StartKind::Run {
            let mut rng = Rng::new(&self.stream("run-start-decks-"), 0);
            let first = run_deck_size(&mut rng, forced);
            let second = run_deck_size(&mut rng, forced);
            let mut shuffled = rng.shuffle(self.deck_pool_from(fuzz_pool).as_slice()).into_iter();
            let p1 = deal_deck(&mut shuffled, first);
            return (p1, deal_deck(&mut shuffled, second));
        }
        match self.rotation {
            Some(SeedHandicap { seat, handicap, .. }) => {
                handicap_decks_for_seed_from(self.seed, seat, &handicap, handicap_pool)
            }
            None => decks_for_seed_from(self.seed, &self.deck_pool_from(fuzz_pool)),
        }
    }

    /// What `create_game` takes: the stream, `decks`, handicaps and the start's inputs (from
    /// `start-inputs-`). Equal on every call, so the fold and checkpoint rebuild the game from it.
    pub(crate) fn create_options(&self, decks: (Vec<String>, Vec<String>)) -> CreateGameOptions {
        self.create_options_from(decks, (&BOARD_POOL, &FUSABLE_UNITS))
    }

    /// `create_options` dealing a manufactured board from `boards`.
    pub(crate) fn create_options_from(
        &self,
        decks: (Vec<String>, Vec<String>),
        boards: BoardPools,
    ) -> CreateGameOptions {
        let mut options = CreateGameOptions {
            seed: self.stream(""),
            decks,
            handicaps: self.handicaps(),
            format: self.format,
            ..CreateGameOptions::default()
        };
        let mut rng = Rng::new(&self.stream("start-inputs-"), 0);
        match self.start {
            StartKind::Plain => {}
            StartKind::Jlards => options.jlards = Some(JlardsSetup::default()),
            StartKind::Dealt => options.dealt = rng.pick(&DEALT_SEATS).map(|seats| seats.to_vec()),
            StartKind::LastBoards => {
                options.last_boards = Some((
                    manufactured_board(&mut rng, boards),
                    manufactured_board(&mut rng, boards),
                ));
            }
            StartKind::GlitchBoards => {
                options.glitch_boards = Some((
                    manufactured_board(&mut rng, boards),
                    manufactured_board(&mut rng, boards),
                ));
            }
            StartKind::Run => {
                let (handicaps, marks) = run_start_inputs(&mut rng, options.handicaps.take(), &options.decks);
                options.handicaps = Some(handicaps);
                options.deck_marks = Some(marks);
                // After `run_start_inputs`, so none of its draws move.
                if self.radiant > 0 {
                    pin_radiant(options.deck_marks.as_mut(), self.radiant);
                }
            }
        }
        options
    }

    /// What `fold` takes to replay `log` over `decks`: `create_options`' setup (§9.3, R180, R187, R433,
    /// R417, R678, R2702000).
    #[cfg(test)]
    fn fold_args(&self, decks: (Vec<String>, Vec<String>), log: Vec<Action>) -> FoldArgs {
        fold_args_from_options(&self.create_options(decks), log)
    }
}

pub(crate) fn fold_args_from_options(options: &CreateGameOptions, log: Vec<Action>) -> FoldArgs {
    FoldArgs {
        seed: options.seed.clone(),
        decks: options.decks.clone(),
        log,
        handicaps: options.handicaps.clone(),
        dealt: options.dealt.clone(),
        last_boards: options.last_boards.clone(),
        glitch_boards: options.glitch_boards.clone(),
        deck_marks: options.deck_marks.clone(),
        // R6369000: or the fold's pools prefer no format.
        format: options.format,
        jlards: options.jlards,
        ..FoldArgs::default()
    }
}

/// One game played by §10.7's policy (`legal_actions` minus `AI_SKIPPED_ACTIONS`, R84, R44); in an
/// endings seed `endings_action` may act, and probes go through `probe`.
fn play_game(
    setup: &GameSetup,
    decks: (Vec<String>, Vec<String>),
    probe: Reducer,
) -> Result<GameRun, FuzzFailure> {
    play_game_with_options(setup, &setup.create_options(decks), probe)
}

/// `play_game` from literal setup options, as corpus replay passes its pinned inputs.
fn play_game_with_options(
    setup: &GameSetup,
    options: &CreateGameOptions,
    probe: Reducer,
) -> Result<GameRun, FuzzFailure> {
    register_all();

    // R1705003: a corpus record's game is already made, under the deck size it was found with.
    let start = if setup.recorded {
        create_recorded_game(options)
    } else {
        create_game(options)
    };
    let begun = begin_game(&start);
    let mut state = begun.state;
    let mut policy = Rng::new(&setup.stream("policy-"), 0);
    // R265: a stream of its own picks which seat answers first while both mulligans are open.
    let mut order = Rng::new(&setup.stream("policy-order-"), 0);
    let mut endings = setup
        .endings
        .then(|| Rng::new(&setup.stream("endings-steps-"), 0));
    let mut log: Vec<Action> = Vec::new();
    let mut monitor = create_invariant_monitor(&state);
    let Strides {
        hidden: stride,
        unlisted: unlisted_stride,
        listed: listed_stride,
        probes: probe_stride,
    } = setup.strides;
    let max_actions = max_actions_per_game();
    let mut heaviest = Heaviest::default();
    // The events the last logged action returned, which a probe of its nonce is owed.
    let mut last_events: Vec<GameEvent> = Vec::new();
    let mut played: IndexSet<String> = IndexSet::new();
    note_played(&mut played, &begun.events);
    let mut radiant: IndexSet<String> = IndexSet::new();
    note_radiant(&mut radiant, &begun.events);
    let mut opening = monitor.after(&begun.events, &state);
    opening.extend(monitor.hidden(&state));
    opening.extend(monitor.unlisted(&state, probe));
    let stepwise = opening.len();
    let branches = monitor.listed_findings(&state, probe);
    opening.extend(branches.iter().map(|found| found.message.clone()));
    if let Some(first) = opening.first() {
        let trace = match branches.first() {
            Some(branch) if stepwise == 0 => StepTrace::branch(&log, branch),
            _ => StepTrace::setup(&begun.events),
        };
        return Err(FuzzFailure::new(
            FailureStage::Invariant,
            first.clone(),
            At {
                turn: state.turn,
                actions: 0,
            },
        )
        .with_trace(trace));
    }
    let mut paused_steps: Vec<usize> = Vec::new();
    if state_paused(&state) {
        paused_steps.push(0);
    }

    while state.result.is_none() {
        if log.len() >= max_actions {
            return Err(FuzzFailure::new(
                FailureStage::Termination,
                format!(
                    "game did not terminate within {max_actions} actions (turn {}/{TURN_CAP_PLAYER_TURNS}, phase \"{}\", pending {})",
                    state.turn,
                    state.phase,
                    pending_label(&state)
                ),
                At {
                    turn: state.turn,
                    actions: log.len(),
                },
            ));
        }

        let player = actor_of(&state, &mut order);
        let sent = endings
            .as_mut()
            .and_then(|rng| endings_action(&state, player, rng));
        let from_channel = sent.is_some();
        let (player, chosen) = if let Some(sent) = sent {
            sent
        } else {
            let Some(chosen): Option<ActionBody> = subsystems::choose_action(&state, player, &mut policy)
            else {
                return Err(FuzzFailure::new(
                    FailureStage::Termination,
                    format!(
                        "no legal action for {player} while the game is live (turn {}, phase \"{}\", pending {}): R82 auto-ends a turn with nothing left to do, so this is a stall, not an ending",
                        state.turn,
                        state.phase,
                        pending_label(&state)
                    ),
                    At {
                        turn: state.turn,
                        actions: log.len(),
                    },
                ));
            };
            (player, chosen)
        };

        let unsound = monitor.before(&state, player, &chosen);
        if let Some(first) = unsound.first() {
            let acting = Action::new(chosen.clone(), player, format!("fuzz-{}", log.len()));
            return Err(FuzzFailure::new(
                FailureStage::Invariant,
                first.clone(),
                At {
                    turn: state.turn,
                    actions: log.len(),
                },
            )
            .with_trace(StepTrace::before_step(&log, &acting, &last_events, false)));
        }

        // Forged actions against this state, never logged. None when this step sends a channel action: the
        // other seat may send a concede or a server action too (§9.3).
        if !from_channel
            && log.len().is_multiple_of(probe_stride)
            && let Some(message) = probe_state(
                &state,
                player,
                &chosen,
                log.last().map(|logged| (logged, last_events.as_slice())),
                log.len(),
                probe,
            )
        {
            let acting = Action::new(chosen.clone(), player, format!("fuzz-{}", log.len()));
            return Err(FuzzFailure::new(
                FailureStage::Probe,
                message,
                At {
                    turn: state.turn,
                    actions: log.len(),
                },
            )
            .with_trace(StepTrace::before_step(&log, &acting, &last_events, false)));
        }

        let action = Action::new(chosen, player, format!("fuzz-{}", log.len()));
        let result = reduce(&state, &action);
        if let Some(error) = &result.error {
            return Err(FuzzFailure::new(
                FailureStage::Play,
                format!(
                    "{} \"{}\" but reduce refused it: {error}",
                    if from_channel {
                        "the endings channel sent"
                    } else {
                        "legalActions offered"
                    },
                    action.action_type().as_str()
                ),
                At {
                    turn: state.turn,
                    actions: log.len(),
                },
            )
            .with_trace(StepTrace::before_step(&log, &action, &last_events, true)));
        }

        let action_type = action.action_type().as_str().to_string();
        let card = acting_card(&state, &action.body);
        // R9991001: what a host logs, so the fold below reads the verdicts back.
        log.push(jackioh_engine::subsystems::recorded(action, &result.state));
        state = result.state;
        if state_paused(&state) {
            paused_steps.push(log.len());
        }

        let mut broken = monitor.after(&result.events, &state);
        if log.len().is_multiple_of(stride) || state.result.is_some() {
            broken.extend(monitor.hidden(&state));
        }
        if log.len().is_multiple_of(unlisted_stride) {
            broken.extend(monitor.unlisted(&state, reduce));
        }
        let stepwise = broken.len();
        let mut branches: Vec<ListedFinding> = Vec::new();
        if log.len().is_multiple_of(listed_stride) {
            branches = monitor.listed_findings(&state, probe);
            broken.extend(branches.iter().map(|found| found.message.clone()));
        }
        if let Some(first) = broken.first() {
            let trace = match branches.first() {
                Some(branch) if stepwise == 0 => StepTrace::branch(&log, branch),
                _ => StepTrace::after_step(&log, &result.events),
            };
            return Err(FuzzFailure::new(
                FailureStage::Invariant,
                first.clone(),
                At {
                    turn: state.turn,
                    actions: log.len(),
                },
            )
            .with_trace(trace));
        }

        let step = log.len();
        let weights = weigh(&result.events, &state);
        let depth = state
            .applied
            .last()
            .and_then(|entry| entry.causes.iter().map(|cause| cause.depth).max());
        for (measure, value) in MEASURES.into_iter().zip(weights) {
            if heaviest.list(measure).first().is_none_or(|top| value > top.value) {
                let heavy = Heavy {
                    seed: setup.seed,
                    step,
                    action: action_type.clone(),
                    card: card.clone(),
                    value,
                    depth: Some(depth.unwrap_or(0)),
                };
                heaviest.keep(measure, heavy, 1);
            }
        }
        if let Some(message) = growth_breach(&weights, &state, step, &action_type, card.as_deref()) {
            return Err(FuzzFailure::new(
                FailureStage::Growth,
                message,
                At {
                    turn: state.turn,
                    actions: step,
                },
            )
            .with_trace(StepTrace::after_step(&log, &result.events)));
        }
        note_played(&mut played, &result.events);
        note_radiant(&mut radiant, &result.events);
        last_events = result.events;
    }

    Ok(GameRun {
        state,
        log,
        decks: options.decks.clone(),
        heaviest,
        paused: paused_steps,
        played,
        radiant,
        forecast_judged: monitor.forecast_judged(),
    })
}

/// Assertion 2: the game ended as §2.5 says a policy game can, inside the R2 cap.
fn check_termination(setup: &GameSetup, run: &GameRun) -> Result<(), FuzzFailure> {
    let at = At {
        turn: run.state.turn,
        actions: run.log.len(),
    };
    let Some(result) = &run.state.result else {
        return Err(FuzzFailure::new(
            FailureStage::Termination,
            "the game loop exited with no result".to_string(),
            at,
        ));
    };
    let channel: &[&str] = if setup.endings {
        ENDINGS_TERMINAL_REASONS
    } else {
        &[]
    };
    let allowed: Vec<&str> = TERMINAL_REASONS.iter().chain(channel).copied().collect();
    if !allowed.contains(&result.reason.as_str()) {
        return Err(FuzzFailure::new(
            FailureStage::Termination,
            format!(
                "ended with reason \"{}\"; the policy never concedes or offers a draw (R84), so §2.5 leaves only {}",
                result.reason,
                allowed.join(", ")
            ),
            at,
        ));
    }
    if run.state.turn > TURN_CAP_PLAYER_TURNS {
        return Err(FuzzFailure::new(
            FailureStage::Termination,
            format!(
                "reached turn {}, past the R2 cap of {TURN_CAP_PLAYER_TURNS} player-turns",
                run.state.turn
            ),
            at,
        ));
    }
    if run.state.phase != Phase::Over {
        return Err(FuzzFailure::new(
            FailureStage::Termination,
            format!("finished in phase \"{}\" rather than \"over\"", run.state.phase),
            at,
        ));
    }
    Ok(())
}

/// Where the serialized restart starts: the drawn step, whether it holds paused work, and the state folding
/// `log[..step]` reaches, not yet held to the live game.
pub(crate) struct CheckpointStart<S> {
    pub(crate) step: usize,
    pub(crate) paused: bool,
    pub(crate) state: S,
}

/// `fold` past its prefix, refusals added to `errors`.
fn fold_tail(
    state: &GameState,
    tail: &[Action],
    mut errors: Vec<FoldError>,
    continue_with: Reducer,
) -> FoldResult {
    let mut reached: Option<GameState> = None;
    for action in tail {
        let result = continue_with(reached.as_ref().unwrap_or(state), action);
        if let Some(error) = result.error {
            errors.push(FoldError {
                nonce: action.nonce.clone(),
                error,
            });
            continue;
        }
        reached = Some(result.state);
    }
    let state = reached.unwrap_or_else(|| state.clone());
    FoldResult { state, errors }
}

fn refused_nothing(errors: &[FoldError], at: At) -> Result<(), FuzzFailure> {
    let Some(first) = errors.first() else {
        return Ok(());
    };
    Err(FuzzFailure::new(
        FailureStage::Replay,
        format!(
            "replaying the log rejected {} action(s); first at nonce \"{}\": {}",
            errors.len(),
            first.nonce,
            first.error
        ),
        at,
    ))
}

/// Assertion 3: `(seed, log)` is the truth (§9.3), `replayed` being a fold of the whole log.
fn judge_replay(run: &GameRun, replayed: &FoldResult) -> Result<(), FuzzFailure> {
    let at = At {
        turn: run.state.turn,
        actions: run.log.len(),
    };
    refused_nothing(&replayed.errors, at)?;

    let live = hash_state(&run.state);
    let again = hash_state(&replayed.state);
    if live != again {
        return Err(FuzzFailure::new(
            FailureStage::Replay,
            format!(
                "replay hash {again} != live hash {live} after {} actions — folding (seed, log) did not reproduce the match (§9.3)",
                run.log.len()
            ),
            at,
        ));
    }

    let live_result = serde_json::to_string(&run.state.result).unwrap_or_default();
    let replayed_result = serde_json::to_string(&replayed.state.result).unwrap_or_default();
    if live_result != replayed_result {
        return Err(FuzzFailure::new(
            FailureStage::Replay,
            format!("replay ended {replayed_result}, live ended {live_result}"),
            at,
        ));
    }
    if replayed.state != run.state {
        return Err(FuzzFailure::new(
            FailureStage::Replay,
            format!(
                "replay: {} — folding (seed, log) did not reproduce the match (§9.3)",
                join_state_diff(&run.state, &replayed.state)
            ),
            at,
        ));
    }
    Ok(())
}

#[cfg(test)]
fn check_replay(setup: &GameSetup, run: &GameRun) -> Result<CheckpointStart<GameState>, FuzzFailure> {
    check_replayed(setup, run, setup.fold_args(run.decks.clone(), run.log.clone()))
}

fn check_replay_with_options(
    setup: &GameSetup,
    options: &CreateGameOptions,
    run: &GameRun,
) -> Result<CheckpointStart<GameState>, FuzzFailure> {
    check_replayed(setup, run, fold_args_from_options(options, run.log.clone()))
}

/// Assertion 3 up to the checkpoint; the rest is `check_replay_and_restart`'s.
fn check_replayed(
    setup: &GameSetup,
    run: &GameRun,
    mut fold_args: FoldArgs,
) -> Result<CheckpointStart<GameState>, FuzzFailure> {
    register_all();
    let (step, paused) = checkpoint_step(&setup.stream("checkpoint-"), &run.paused, run.log.len());
    let tail = fold_args.log.split_off(step);
    let prefix = fold(&fold_args);
    if !prefix.errors.is_empty() {
        // The report counts the whole log's refusals.
        let whole = fold_tail(&prefix.state, &tail, prefix.errors, reduce);
        let at = At {
            turn: run.state.turn,
            actions: run.log.len(),
        };
        refused_nothing(&whole.errors, at)?;
    }
    Ok(CheckpointStart {
        step,
        paused,
        state: prefix.state,
    })
}

/// The replay check and the restart, the tail played once (#9389). A failing restart plays it unrestored
/// too: if that fails as well, the failure is the replay's.
fn check_replay_and_restart(
    setup: &GameSetup,
    options: &CreateGameOptions,
    run: &GameRun,
    continue_with: Reducer,
) -> Result<CheckpointReport, FuzzFailure> {
    let from = check_replay_with_options(setup, options, run)?;
    check_serial_restart_with_options(
        setup,
        options,
        &run.log,
        &run.state,
        &run.paused,
        Some(&from),
        continue_with,
    )
    .or_else(|restart| {
        let unrestored = fold_tail(&from.state, &run.log[from.step..], Vec::new(), continue_with);
        judge_replay(run, &unrestored)?;
        Err(restart)
    })
}

// The serialization checkpoint (#1387)

/// Whether the state holds paused work (§10.1): an open prompt, a parked `work` remainder or an owed
/// mulligan.
pub(crate) fn state_paused(state: &GameState) -> bool {
    state.pending.is_some() || !state.work.is_empty() || !mulligan_owed(state).is_empty()
}

/// Which prefix length the checkpoint restarts from, and whether it holds paused work: a seed-drawn
/// paused step if one occurred, else a mid-game one. `actions` is the live log's length.
pub(crate) fn checkpoint_step(stream: &str, paused: &[usize], actions: usize) -> (usize, bool) {
    if paused.is_empty() {
        return (actions / 2, false);
    }
    let mut rng = Rng::new(stream, 0);
    (rng.pick(paused).copied().unwrap_or(actions / 2), true)
}

/// The state through JSON text and back, as §9.3's checkpoint stores it and §10.1 requires paused work to
/// survive.
pub(crate) fn round_trip<S: Serialize + for<'de> Deserialize<'de>>(state: &S) -> Result<S, String> {
    let text = serde_json::to_string(state)
        .map_err(|error| format!("the round trip could not serialize the state: {error}"))?;
    serde_json::from_str(&text)
        .map_err(|error| format!("the round trip could not parse the state back: {error}"))
}

/// The top-level fields where two serialized states differ, in key order: `{field} differs`, naming the
/// first differing entry inside `applied` and `generators`, which `hash_state` leaves out (§9.3). Empty
/// when equal.
pub(crate) fn state_diff(live: &Value, other: &Value) -> Vec<String> {
    let (Value::Object(left), Value::Object(right)) = (live, other) else {
        if live == other {
            return Vec::new();
        }
        return vec!["state differs".to_string()];
    };
    let mut out = Vec::new();
    for key in left
        .keys()
        .chain(right.keys().filter(|key| !left.contains_key(*key)))
    {
        if left.get(key) == right.get(key) {
            continue;
        }
        out.push(match key.as_str() {
            "applied" => match (left.get(key), right.get(key)) {
                (Some(Value::Array(before)), Some(Value::Array(after))) => {
                    match first_applied_at(before, after) {
                        Some(at) => format!("applied differs (first at {at})"),
                        None => "applied differs".to_string(),
                    }
                }
                _ => "applied differs".to_string(),
            },
            "generators" => match (left.get(key), right.get(key)) {
                (Some(Value::Object(before)), Some(Value::Object(after))) => {
                    match first_generator_at(before, after) {
                        Some(at) => format!("generators differs (first at {at})"),
                        None => "generators differs".to_string(),
                    }
                }
                _ => "generators differs".to_string(),
            },
            _ => format!("{key} differs"),
        });
    }
    out
}

/// The first generator whose root differs or is missing on one side: the Created card's instance id.
fn first_generator_at(before: &Map<String, Value>, after: &Map<String, Value>) -> Option<String> {
    before
        .keys()
        .chain(after.keys().filter(|key| !before.contains_key(*key)))
        .find(|key| before.get(*key) != after.get(*key))
        .cloned()
}

/// The first index where two `applied` logs differ: the live nonce if any, else `#{index}`; for a
/// strict prefix, the first missing index.
fn first_applied_at(before: &[Value], after: &[Value]) -> Option<String> {
    for (index, (one, another)) in before.iter().zip(after.iter()).enumerate() {
        if one != another {
            let at = one
                .get("nonce")
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| format!("#{index}"));
            return Some(at);
        }
    }
    (before.len() != after.len()).then(|| format!("#{}", before.len().min(after.len())))
}

/// `state_diff` of two states, joined; never empty, so a mismatch names a field.
pub(crate) fn join_state_diff<S: Serialize>(live: &S, other: &S) -> String {
    let diff = match (serde_json::to_value(live), serde_json::to_value(other)) {
        (Ok(live), Ok(other)) => state_diff(&live, &other),
        _ => Vec::new(),
    };
    if diff.is_empty() {
        "state differs".to_string()
    } else {
        diff.join(", ")
    }
}

/// `state` restored by `restore`, required to hash as `state` does and then to equal it (the equality
/// arm catches what `hash_state` skips): the restored state, or the mismatch. A test plants a lossy
/// restore.
pub(crate) fn verify_round_trip<S: Serialize + for<'de> Deserialize<'de> + PartialEq>(
    state: &S,
    hash: impl Fn(&S) -> String,
    restore: impl FnOnce(&S) -> Result<S, String>,
) -> Result<S, String> {
    let restored = restore(state)?;
    let (live, again) = (hash(state), hash(&restored));
    if again != live {
        let mut message = format!("the round trip changed the state: hash {again} != {live}");
        if let (Ok(live), Ok(again)) = (serde_json::to_value(state), serde_json::to_value(&restored)) {
            let diff = state_diff(&live, &again);
            if !diff.is_empty() {
                message.push_str(&format!(" ({})", diff.join(", ")));
            }
        }
        return Err(message);
    }
    if restored != *state {
        return Err(format!(
            "the round trip changed the state: {}",
            join_state_diff(state, &restored)
        ));
    }
    Ok(restored)
}

struct CheckpointReport {
    paused: bool,
    ms: u128,
}

#[cfg(test)]
fn check_serial_restart(
    setup: &GameSetup,
    decks: &(Vec<String>, Vec<String>),
    log: &[Action],
    live: &GameState,
    paused: &[usize],
    from: Option<CheckpointStart<GameState>>,
) -> Result<CheckpointReport, FuzzFailure> {
    check_serial_restart_with(setup, decks, log, live, paused, from, reduce)
}

#[cfg(test)]
fn check_serial_restart_with(
    setup: &GameSetup,
    decks: &(Vec<String>, Vec<String>),
    log: &[Action],
    live: &GameState,
    paused: &[usize],
    from: Option<CheckpointStart<GameState>>,
    continue_with: Reducer,
) -> Result<CheckpointReport, FuzzFailure> {
    check_serial_restart_with_options(
        setup,
        &setup.create_options(decks.clone()),
        log,
        live,
        paused,
        from.as_ref(),
        continue_with,
    )
}

/// Assertion 4: state survives a serialized restart at the checkpoint step, the rest of the log applied
/// through `continue_with` (`reduce`; a test plants a slow or broken one). Fails in the "checkpoint" stage,
/// or when its round trip takes over `CHECKPOINT_TIME_BOUND_MS`. Without `from` it folds the prefix itself.
fn check_serial_restart_with_options(
    setup: &GameSetup,
    options: &CreateGameOptions,
    log: &[Action],
    live: &GameState,
    paused: &[usize],
    from: Option<&CheckpointStart<GameState>>,
    continue_with: Reducer,
) -> Result<CheckpointReport, FuzzFailure> {
    let at = At {
        turn: live.turn,
        actions: log.len(),
    };
    register_all();
    let folded;
    let from = if let Some(from) = from {
        from
    } else {
        let (step, paused) = checkpoint_step(&setup.stream("checkpoint-"), paused, log.len());
        let prefix = fold(&fold_args_from_options(options, log[..step].to_vec()));
        if let Some(first) = prefix.errors.first() {
            return Err(FuzzFailure::new(
                FailureStage::Checkpoint,
                format!(
                    "checkpoint prefix fold rejected {} action(s); first at nonce \"{}\": {}",
                    prefix.errors.len(),
                    first.nonce,
                    first.error
                ),
                at,
            ));
        }
        folded = CheckpointStart {
            step,
            paused,
            state: prefix.state,
        };
        &folded
    };
    let started_at = Instant::now();
    let mut state = verify_round_trip(&from.state, hash_state, round_trip)
        .map_err(|message| FuzzFailure::new(FailureStage::Checkpoint, message, at))?;
    // The restart's cost ends here; the continuation is held to the live hash and ending, untimed.
    let ms = started_at.elapsed().as_millis();
    // From the restored state: only that shows `fused_scripts`, skipped by JSON and equality, is rebuilt (R179).
    for action in &log[from.step..] {
        let result = continue_with(&state, action);
        if let Some(error) = &result.error {
            return Err(FuzzFailure::new(
                FailureStage::Checkpoint,
                format!(
                    "checkpoint continuation refused \"{}\" at nonce \"{}\": {error}",
                    action.action_type().as_str(),
                    action.nonce
                ),
                at,
            ));
        }
        state = result.state;
    }
    let live_hash = hash_state(live);
    let again = hash_state(&state);
    if live_hash != again {
        return Err(FuzzFailure::new(
            FailureStage::Checkpoint,
            format!(
                "checkpoint hash {again} != live hash {live_hash} after {} actions — the restored game diverged (§9.3)",
                log.len()
            ),
            at,
        ));
    }
    let live_result = serde_json::to_string(&live.result).unwrap_or_default();
    let continued_result = serde_json::to_string(&state.result).unwrap_or_default();
    if live_result != continued_result {
        return Err(FuzzFailure::new(
            FailureStage::Checkpoint,
            format!("checkpoint ended {continued_result}, live ended {live_result}"),
            at,
        ));
    }
    // The restored game must resume to the live state whole: a loss in `applied`, `opening` or `generators`
    // survives the round trip (§9.3).
    if state != *live {
        return Err(FuzzFailure::new(
            FailureStage::Checkpoint,
            format!(
                "checkpoint: {} — the restored game diverged (§9.3)",
                join_state_diff(live, &state)
            ),
            at,
        ));
    }
    if ms > CHECKPOINT_TIME_BOUND_MS {
        return Err(FuzzFailure::new(
            FailureStage::Checkpoint,
            format!(
                "the checkpoint's round trip took {ms}ms, past CHECKPOINT_TIME_BOUND_MS ({CHECKPOINT_TIME_BOUND_MS}ms)"
            ),
            at,
        ));
    }
    Ok(CheckpointReport {
        paused: from.paused,
        ms,
    })
}

// Growth inside one action (#1254)

/// The most wall-clock time one game's serialized restart may take: the round trip through JSON and its
/// two hashes. Neither the prefix fold nor the continuation is timed (both grow with the game); the
/// continuation is still held to the live hash, ending and whole state.
pub const CHECKPOINT_TIME_BOUND_MS: u128 = 5_000;

/// The most events one turn of one action may emit: bounds runaway growth before the settle cap (§10.3),
/// with margin for R58's full-library draw chain. An action playing several turns unasked (R3569004) is
/// weighed a turn at a time (`most_events_in_a_turn`).
pub const GROWTH_EVENTS_BOUND: i64 = 10_000;

/// The most events of one step a failure's trace prints: the first `TRACE_EVENTS_HEAD` and the
/// rest from the end, a `… K more` line between.
pub(crate) const TRACE_EVENTS_SHOWN: usize = 200;

/// How many of `TRACE_EVENTS_SHOWN` come from the start of the step.
pub(crate) const TRACE_EVENTS_HEAD: usize = TRACE_EVENTS_SHOWN / 2;

/// How many steps before the failing one a trace lists the action of.
pub(crate) const TRACE_EARLIER_ACTIONS: usize = 4;

/// The longest an action's or an event's line in a trace, in characters; a longer one ends in `…`.
pub(crate) const TRACE_LINE_CHARS: usize = 600;

/// The largest number any card instance may carry after one action, catching runaway scaling (R884000
/// University).
pub const GROWTH_NUMBER_BOUND: i64 = 2_000;

/// The most card instances both sides may hold after one action, catching chains adding unbounded cards
/// (fusions bounded by R874000 `FUSED_CARDS_CAP`).
pub const GROWTH_INSTANCES_BOUND: i64 = 2_000;

/// The most events one Duos action may emit; a round-close settles two duels.
pub const DUOS_GROWTH_EVENTS_BOUND: i64 = 10_000;

/// The largest number any card instance may carry after one Duos action, in either duel.
pub const DUOS_GROWTH_NUMBER_BOUND: i64 = 2_000;

/// The most card instances both duels may hold after one Duos action, in every zone.
pub const DUOS_GROWTH_INSTANCES_BOUND: i64 = 2_000;

/// How many of a measure's heaviest actions the summary and `--json` list.
pub const HEAVIEST_SHOWN: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Measure {
    Events,
    Largest,
    Instances,
}

pub(crate) const MEASURES: [Measure; 3] = [Measure::Events, Measure::Largest, Measure::Instances];

impl Measure {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Measure::Events => "events",
            Measure::Largest => "largest",
            Measure::Instances => "instances",
        }
    }

    fn bound(self) -> i64 {
        match self {
            Measure::Events => GROWTH_EVENTS_BOUND,
            Measure::Largest => GROWTH_NUMBER_BOUND,
            Measure::Instances => GROWTH_INSTANCES_BOUND,
        }
    }

    fn bound_name(self) -> &'static str {
        match self {
            Measure::Events => "GROWTH_EVENTS_BOUND",
            Measure::Largest => "GROWTH_NUMBER_BOUND",
            Measure::Instances => "GROWTH_INSTANCES_BOUND",
        }
    }

    fn duos_bound(self) -> i64 {
        match self {
            Measure::Events => DUOS_GROWTH_EVENTS_BOUND,
            Measure::Largest => DUOS_GROWTH_NUMBER_BOUND,
            Measure::Instances => DUOS_GROWTH_INSTANCES_BOUND,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Heavy {
    pub(crate) seed: u32,
    pub(crate) step: usize,
    pub(crate) action: String,
    pub(crate) card: Option<String>,
    pub(crate) value: i64,
    /// R8517000: the deepest cause of the action's events; `None` in Duos, whose events carry none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) depth: Option<u32>,
}

/// The heaviest actions by each measure, heaviest first, ties to the lower seed, then the lower step.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub(crate) struct Heaviest {
    events: Vec<Heavy>,
    largest: Vec<Heavy>,
    instances: Vec<Heavy>,
}

impl Heaviest {
    pub(crate) fn list(&self, measure: Measure) -> &[Heavy] {
        match measure {
            Measure::Events => &self.events,
            Measure::Largest => &self.largest,
            Measure::Instances => &self.instances,
        }
    }

    pub(crate) fn keep(&mut self, measure: Measure, heavy: Heavy, limit: usize) {
        let list = match measure {
            Measure::Events => &mut self.events,
            Measure::Largest => &mut self.largest,
            Measure::Instances => &mut self.instances,
        };
        list.push(heavy);
        list.sort_by(|a, b| {
            b.value
                .cmp(&a.value)
                .then(a.seed.cmp(&b.seed))
                .then(a.step.cmp(&b.step))
        });
        list.truncate(limit);
    }

    pub(crate) fn merge(&mut self, game: &Heaviest) {
        for measure in MEASURES {
            for heavy in game.list(measure) {
                self.keep(measure, heavy.clone(), HEAVIEST_SHOWN);
            }
        }
    }
}

/// The largest absolute number a card instance carries, on its fields and in its memory. Turn stamps
/// (`summoned_turn`, `frozen`, Brittle's `since`) are left out: the game's own cap bounds them. A cost change
/// or override is read as a price (R5344002), by `from_a_price`; `state` resolves a fused card's definitions.
pub(crate) fn largest_number(state: Option<&GameState>, card: &CardInstance) -> i64 {
    let printed = printed_costs(state, card);
    let change = i64::from(card.cost_mod);
    let changed = printed
        .iter()
        .map(|cost| from_a_price(&printed, cost + change))
        .fold(change.abs(), i64::min);
    let overridden = card
        .cost_override
        .map_or(0, |cost| from_a_price(&printed, i64::from(cost)));
    let mut most = changed.max(overridden);
    let mut see = |n: i32| most = most.max(i64::from(n).abs());
    see(card.damage);
    see(card.buffs.attack);
    see(card.buffs.health);
    card.x.into_iter().for_each(&mut see);
    card.exertion.attacks.into_iter().for_each(&mut see);
    if let Some(stats) = &card.stats_override {
        see(stats.attack);
        see(stats.health);
    }
    card.armor_override.into_iter().for_each(&mut see);
    card.counters.plague.into_iter().for_each(&mut see);
    card.counters.grade.into_iter().for_each(&mut see);
    card.brittle.iter().for_each(|brittle| see(brittle.count));
    card.times_played.into_iter().for_each(&mut see);
    if let Some(tuning) = &card.tuning {
        tuning.attack.into_iter().for_each(&mut see);
        tuning.health.into_iter().for_each(&mut see);
        for numbers in [&tuning.x, &tuning.numbers, &tuning.set].into_iter().flatten() {
            numbers.values().for_each(|n| see(*n));
        }
    }
    card.memory
        .iter()
        .filter(|(key, _)| !NOTED_COST_KEYS.contains(&key.as_str()))
        .map(|(_, value)| largest_in_json(value))
        .fold(most, i64::max)
}

/// R5344002: the costs `card`'s own definitions print (`query_cost`), every ingredient's if fused.
fn printed_costs(state: Option<&GameState>, card: &CardInstance) -> Vec<i64> {
    std::iter::once(card.def_id.clone())
        .chain(jackioh_engine::catalog::self_def_ids(state, &card.def_id))
        .filter_map(|id| jackioh_engine::catalog::find_def(state, &id))
        .map(|def| i64::from(jackioh_engine::catalog::query_cost(def)))
        .collect()
}

/// R5344002: how far `cost`, from a cost change or override, lies from the nearer of zero and one of
/// `printed`. FvH #16.1 Travertine Stack prints (9999), the price of a card played only at a lowered
/// price: C+ #31 Fusion Lab keeps it at (9999), C+ #41 KY's Constant lowers it to (3); prices, not growths.
/// On a card printed at (10) or less this is at most 10 less than `cost`'s size.
fn from_a_price(printed: &[i64], cost: i64) -> i64 {
    printed
        .iter()
        .map(|price| (cost - price).abs())
        .fold(cost.abs(), i64::min)
}

/// The stamps `largest_number` leaves out, by JSON name, also out of a card record in a memory: S+ #84 Bogos
/// Binted keeps its side's cards there (R3550007), a Unit frozen forever carries `FROZEN_FOREVER` (R1848000),
/// a turn; a launched Starship's `launched` is its launch order (`GameState.next_seq` then, R1852005).
const TURN_STAMP_KEYS: [&str; 4] = ["summonedTurn", "frozen", "since", "launched"];

/// R5344002: the costs a memory notes, left out too: S #112 Job Application's resume cost (R1854002),
/// (9997) for a Travertine Stack lowered by 2; R5575001: a `differentCostsInTurn` goal's per-play prices
/// (`memory.quest.costs`, R1854002), (9999) played on infinite mana (R3548004). Only the quest memory
/// names a key `costs`.
const NOTED_COST_KEYS: [&str; 2] = ["resumeCost", "costs"];

pub(crate) fn largest_in_json(value: &Value) -> i64 {
    match value {
        Value::Number(number) => number
            .as_i64()
            .map(i64::saturating_abs)
            .or_else(|| number.as_f64().map(|f| f.abs() as i64))
            .unwrap_or(0),
        Value::Array(items) => items.iter().map(largest_in_json).max().unwrap_or(0),
        Value::Object(fields) => fields
            .iter()
            .filter(|(key, _)| {
                !TURN_STAMP_KEYS.contains(&key.as_str()) && !NOTED_COST_KEYS.contains(&key.as_str())
            })
            .map(|(_, value)| largest_in_json(value))
            .max()
            .unwrap_or(0),
        _ => 0,
    }
}

/// One action's weights, in `MEASURES`' order: the events `reduce` returned, the largest number on any
/// instance and the instances, in the state it produced.
pub(crate) fn weigh(events: &[GameEvent], state: &GameState) -> [i64; 3] {
    let (largest, instances) = jackioh_engine::every_instance(state)
        .fold((0_i64, 0_i64), |(largest, count), card| {
            (largest.max(largest_number(Some(state), card)), count + 1)
        });
    [
        i64::try_from(most_events_in_a_turn(events)).unwrap_or(i64::MAX),
        largest,
        instances,
    ]
}

/// The most of one action's events within one turn (between `turnStarted` events): runaway growth is
/// growth inside a turn, and an action playing turn after turn unasked (R3569004) is none.
fn most_events_in_a_turn(events: &[GameEvent]) -> usize {
    events
        .split(|event| matches!(event, GameEvent::TurnStarted { .. }))
        .map(<[GameEvent]>::len)
        .max()
        .unwrap_or(0)
}

/// The def id of the card an action is by, read in the state it was chosen in.
pub(crate) fn acting_card(state: &GameState, body: &ActionBody) -> Option<String> {
    let id = match body {
        ActionBody::Play { instance_id, .. }
        | ActionBody::SwitchPosition { instance_id }
        | ActionBody::Activate { instance_id, .. }
        | ActionBody::ActivatePower { instance_id, .. } => instance_id,
        ActionBody::Attack { attacker_id, .. } => attacker_id,
        _ => return None,
    };
    find_instance(state, id).map(|card| card.def_id.clone())
}

fn holder_of_largest(state: &GameState, value: i64) -> String {
    jackioh_engine::every_instance(state)
        .find(|card| largest_number(Some(state), card) == value)
        .map_or_else(|| "no card".to_string(), |card| card.def_id.clone())
}

/// The wording of a growth failure.
fn growth_message(
    measure: Measure,
    value: i64,
    bound: (i64, &'static str),
    step: usize,
    action: &str,
    card: Option<&str>,
    holder: &str,
) -> String {
    let by = card.map_or_else(String::new, |id| format!(" by {id}"));
    let what = match measure {
        Measure::Events => format!("emitted {value} events"),
        Measure::Largest => format!("left a largest number of {value} on {holder}"),
        Measure::Instances => format!("left {value} card instances in play"),
    };
    format!(
        "step {step} (\"{action}\"{by}) {what}, past {} ({}): runaway growth inside one action",
        bound.1, bound.0,
    )
}

/// The failure message of the first measure past its bound (a value at the bound passes).
pub(crate) fn growth_breach(
    weights: &[i64; 3],
    state: &GameState,
    step: usize,
    action: &str,
    card: Option<&str>,
) -> Option<String> {
    let (measure, value) = MEASURES
        .into_iter()
        .zip(weights.iter().copied())
        .find(|(measure, value)| *value > measure.bound())?;
    let holder;
    let holder = match measure {
        Measure::Largest => {
            holder = holder_of_largest(state, value);
            holder.as_str()
        }
        _ => "no card",
    };
    Some(growth_message(
        measure,
        value,
        (measure.bound(), measure.bound_name()),
        step,
        action,
        card,
        holder,
    ))
}

/// One Duos action's weights, in `MEASURES`' order: the `duos_reduce` events, the largest number on any
/// instance of either duel and the instances in both.
pub(crate) fn weigh_duos(events: &[DuosEvent], state: &DuosState) -> [i64; 3] {
    let (largest, instances) = state
        .duels
        .iter()
        .flat_map(|duel| jackioh_engine::every_instance(duel).map(move |card| (duel, card)))
        .fold((0_i64, 0_i64), |(largest, count), (duel, card)| {
            (largest.max(largest_number(Some(duel), card)), count + 1)
        });
    [
        i64::try_from(events.len()).unwrap_or(i64::MAX),
        largest,
        instances,
    ]
}

/// The def id of the card a Duos action is by, read in the state it was chosen in.
pub(crate) fn duos_acting_card(state: &DuosState, seat: DuosSeat, body: &DuosActionBody) -> Option<String> {
    match body {
        DuosActionBody::Duel { body } => acting_card(&state.duels[seat.duel()], body),
        DuosActionBody::Pass { .. } | DuosActionBody::Concede => None,
    }
}

fn duos_holder_of_largest(state: &DuosState, value: i64) -> String {
    state
        .duels
        .iter()
        .flat_map(|duel| jackioh_engine::every_instance(duel).map(move |card| (duel, card)))
        .find(|(duel, card)| largest_number(Some(duel), card) == value)
        .map_or_else(|| "no card".to_string(), |(_, card)| card.def_id.clone())
}

/// `growth_breach` over the Duos wave: the first measure past its `DUOS_GROWTH_*_BOUND`.
pub(crate) fn duos_growth_breach(
    weights: &[i64; 3],
    state: &DuosState,
    step: usize,
    action: &str,
    card: Option<&str>,
) -> Option<String> {
    let (measure, value) = MEASURES
        .into_iter()
        .zip(weights.iter().copied())
        .find(|(measure, value)| *value > measure.duos_bound())?;
    let holder;
    let holder = match measure {
        Measure::Largest => {
            holder = duos_holder_of_largest(state, value);
            holder.as_str()
        }
        _ => "no card",
    };
    Some(growth_message(
        measure,
        value,
        (
            measure.duos_bound(),
            match measure {
                Measure::Events => "DUOS_GROWTH_EVENTS_BOUND",
                Measure::Largest => "DUOS_GROWTH_NUMBER_BOUND",
                Measure::Instances => "DUOS_GROWTH_INSTANCES_BOUND",
            },
        ),
        step,
        action,
        card,
        holder,
    ))
}

// Forged-action probes (#1386)

/// Probes under the gate, the handicapped wave and `--duos`: every this-many-th state (`Strides::FUZZ`).
pub const PROBE_GATE_STRIDE: usize = 10;

pub(crate) const WRONG_SEAT_PROBE: &str = "wrong-seat";

pub(crate) const REUSED_NONCE_PROBE: &str = "reused-nonce";

pub(crate) const MALFORMED_ANSWER_PROBE: &str = "malformed-answer";

pub(crate) const MALFORMED_ACTION_PROBE: &str = "malformed-action";

pub(crate) const PROMPT_OPEN_PROBE: &str = "prompt-open";

/// What a probe's forged action or a checkpoint's continuation goes through: `reduce`, or a test's broken
/// or slow one.
type Reducer = fn(&GameState, &Action) -> ReduceResult;

/// What a probe's `result` did wrong (§9.3, §10.2): `owed` `None` is a refusal with no events, `Some` its
/// nonce's first answer; either way `state` exactly, nonce memory included.
fn judge_probe(state: &GameState, result: &ReduceResult, owed: Option<&[GameEvent]>) -> Option<String> {
    let mut wrong: Vec<String> = Vec::new();
    match (owed, &result.error) {
        (None, None) => wrong.push("was accepted".to_string()),
        (Some(_), Some(error)) => wrong.push(format!("was refused ({error})")),
        _ => {}
    }
    if result.events.as_slice() != owed.unwrap_or_default() {
        wrong.push(match owed {
            None => format!("emitted {} event(s)", result.events.len()),
            Some(first) => format!(
                "answered {} event(s), not the {} the nonce first returned",
                result.events.len(),
                first.len()
            ),
        });
    }
    if result.state != *state {
        wrong.push(format!(
            "moved the state (hash {} became {})",
            hash_state(state),
            hash_state(&result.state)
        ));
    }
    (!wrong.is_empty()).then(|| wrong.join(" and "))
}

/// Probes on one state, never logged, each owed a refusal: reused nonce, wrong seat (unless answering
/// mulligan, R265), malformed prompt answers, a non-answer action while a non-mulligan prompt is open and
/// malformed actions.
fn probe_state(
    state: &GameState,
    player: PlayerId,
    chosen: &ActionBody,
    last: Option<(&Action, &[GameEvent])>,
    step: usize,
    probe: Reducer,
) -> Option<String> {
    if let Some((logged, first)) = last {
        let forged = Action::new(ActionBody::Concede, player, logged.nonce.clone());
        if let Some(wrong) = judge_probe(state, &probe(state, &forged), Some(first)) {
            return Some(format!(
                "{REUSED_NONCE_PROBE} probe after step {step}: {player} sent \"concede\" under step {step}'s nonce \"{}\", and it {wrong}",
                logged.nonce
            ));
        }
    }
    let other = opponent_of(player);
    if !mulligan_owed(state).contains(&other) {
        let forged = Action::new(chosen.clone(), other, format!("fuzz-probe-{step}"));
        if let Some(wrong) = judge_probe(state, &probe(state, &forged), None) {
            return Some(format!(
                "{WRONG_SEAT_PROBE} probe after step {step}: {other} sent \"{}\" while {player} was to act, and it {wrong}",
                chosen.action_type().as_str()
            ));
        }
    }
    for (variant, seat, body) in malformed_answers(state, chosen) {
        let forged = Action::new(body, seat, format!("fuzz-probe-{step}"));
        if let Some(wrong) = judge_probe(state, &probe(state, &forged), None) {
            return Some(format!(
                "{MALFORMED_ANSWER_PROBE} probe after step {step}: {seat} sent the {variant} answer to the open prompt, and it {wrong}"
            ));
        }
    }
    // While a non-mulligan prompt is open a non-answer action is owed the same refusal (§9.3, R79); the
    // mulligan path stays (R265-R266).
    if let Some((variant, seat, body)) = prompt_blocked_action(state, player) {
        let forged = Action::new(body, seat, format!("fuzz-probe-{step}"));
        if let Some(wrong) = judge_probe(state, &probe(state, &forged), None) {
            return Some(format!(
                "{PROMPT_OPEN_PROBE} probe after step {step}: {seat} sent the {variant} while a prompt was open, and it {wrong}"
            ));
        }
    }
    for (variant, seat, body) in malformed_actions(state, player, chosen) {
        let sent = body.action_type();
        let forged = Action::new(body, seat, format!("fuzz-probe-{step}"));
        if let Some(wrong) = judge_probe(state, &probe(state, &forged), None) {
            return Some(format!(
                "{MALFORMED_ACTION_PROBE} probe after step {step}: {seat} sent the {variant} \"{}\", and it {wrong}",
                sent.as_str()
            ));
        }
    }
    None
}

// Failure collection and the grouped report

#[derive(Clone, Debug)]
struct Failure {
    seed: u32,
    /// The handicapped wave's tier and seat for `seed`, `None` in the gate's; outside `signature`.
    rotation: Option<(Difficulty, PlayerId)>,
    /// What the seed's game started from; outside `signature`.
    start: StartKind,
    endings: bool,
    stage: FailureStage,
    signature: String,
    message: String,
    /// The two decks the seed was dealt, p1's then p2's. Boxed for clippy's `result_large_err`.
    decks: Box<(Vec<String>, Vec<String>)>,
    forced: Vec<String>,
    /// How many leading deck indices the game pinned Radiant, 0 outside the Radiant rotation; outside
    /// `signature`.
    radiant: usize,
    /// An `i32` like `GameState.turn`; `-1` for a panic before the game began.
    turn: i32,
    actions: i64,
    /// The step behind the failure, under `message:`; outside `signature`; boxed.
    trace: Option<Box<StepTrace>>,
}

impl Failure {
    fn cards(&self) -> impl Iterator<Item = &String> {
        self.decks.0.iter().chain(&self.decks.1)
    }

    /// The optional setup inputs the wave drew from this seed and decks; `start` and `endings` come from
    /// the failure, so the text report is record-ready.
    fn start_options(&self) -> CreateGameOptions {
        let drawn = if self.start == StartKind::Jlards {
            GameSetup::jlards(self.seed)
        } else if self.rotation.is_some() {
            GameSetup::handicapped(self.seed)
        } else {
            GameSetup::gate(self.seed)
        };
        let setup = GameSetup {
            start: self.start,
            endings: self.endings,
            radiant: self.radiant,
            ..drawn
        };
        setup.create_options((*self.decks).clone())
    }
}

/// The `--jlards` wave's name.
const JLARDS_WAVE: &str = "fuzz-jlards";

fn wave_name(handicapped: bool) -> &'static str {
    if handicapped {
        "fuzz-handicap"
    } else {
        "M4 fuzz gate"
    }
}

/// #7192: the seeds a stall stopped before they finished, which neither passed nor failed.
pub(crate) fn not_run_line(seeds: &[u32]) -> String {
    let named = seeds.iter().map(u32::to_string).collect::<Vec<_>>().join(", ");
    format!(
        "  not run (the wave stopped at a stall): {} seed(s): {named}\n",
        seeds.len()
    )
}

pub(crate) fn stall_message(seed: u32, reproduce: &str) -> String {
    format!(
        "seed {seed} stalled: no result within SEED_STALL_BOUND_SECS ({}s); reproduce: {reproduce}",
        crate::seed_watch::stall_bound().as_secs()
    )
}

fn stall_failure(setup: &GameSetup, forcing: &Forcing) -> Failure {
    let forced = forcing.for_seed(setup.seed);
    let message = stall_message(
        setup.seed,
        &reproduce_command(
            setup.seed,
            setup.rotation.is_some(),
            setup.start == StartKind::Jlards,
            forcing,
        ),
    );
    Failure {
        seed: setup.seed,
        rotation: setup.rotation.map(SeedHandicap::who),
        start: setup.start,
        endings: setup.endings,
        stage: FailureStage::Stall,
        signature: signature_of(FailureStage::Stall, &message),
        message,
        decks: Box::new(forcing.deal(setup.seed, setup.decks(forced.len()))),
        forced,
        radiant: setup.radiant,
        turn: -1,
        actions: -1,
        trace: None,
    }
}

/// The command that plays `seed` of this wave alone.
fn reproduce_command(seed: u32, handicapped: bool, jlards: bool, forcing: &Forcing) -> String {
    let forced = forcing.for_seed(seed);
    format!(
        "cargo jackioh fuzz --from {seed} --seeds 1{}{}{}{}",
        if handicapped { " --handicap" } else { "" },
        if jlards { " --jlards" } else { "" },
        if forced.is_empty() {
            String::new()
        } else {
            format!(" --cards {}", forced.join(","))
        },
        if forcing.radiant { " --radiant" } else { "" }
    )
}

fn is_word_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn boundary_at(chars: &[char], at: usize) -> bool {
    let before = at > 0 && chars.get(at - 1).is_some_and(|c| is_word_char(*c));
    let after = chars.get(at).is_some_and(|c| is_word_char(*c));
    before != after
}

fn starts_with_at(chars: &[char], at: usize, needle: &str) -> bool {
    needle
        .chars()
        .enumerate()
        .all(|(offset, expected)| chars.get(at + offset) == Some(&expected))
}

fn blank_quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('"') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        match after.find('"') {
            Some(close) => {
                out.push_str("\"…\"");
                rest = &after[close + 1..];
            }
            None => {
                out.push_str(&rest[open..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

fn blank_card_ids(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let in_class = |c: char| c.is_ascii_digit() || c.is_ascii_lowercase() || c == '.' || c == '-';
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while at < chars.len() {
        if starts_with_at(&chars, at, "core-") && boundary_at(&chars, at) {
            let from = at + "core-".len();
            let mut end = from;
            while end < chars.len() && in_class(chars[end]) {
                end += 1;
            }
            if let Some(stop) = (from + 1..=end).rev().find(|stop| boundary_at(&chars, *stop)) {
                out.push_str("<card>");
                at = stop;
                continue;
            }
        }
        out.push(chars[at]);
        at += 1;
    }
    out
}

fn blank_instance_ids(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while at < chars.len() {
        if chars[at] == 'c' && boundary_at(&chars, at) {
            let mut end = at + 1;
            while end < chars.len() && chars[end].is_ascii_digit() {
                end += 1;
            }
            if end > at + 1 && boundary_at(&chars, end) {
                out.push_str("<inst>");
                at = end;
                continue;
            }
        }
        out.push(chars[at]);
        at += 1;
    }
    out
}

fn blank_hashes(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let hex = |c: &char| c.is_ascii_digit() || ('a'..='f').contains(c);
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while at < chars.len() {
        if at + 8 <= chars.len()
            && boundary_at(&chars, at)
            && chars[at..at + 8].iter().all(hex)
            && boundary_at(&chars, at + 8)
        {
            out.push_str("<hash>");
            at += 8;
            continue;
        }
        out.push(chars[at]);
        at += 1;
    }
    out
}

/// One pass: a §x.y or Rn reference is kept whole, any other run of digits becomes N.
fn blank_numbers(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let digits_from = |from: usize| {
        let mut end = from;
        while end < chars.len() && chars[end].is_ascii_digit() {
            end += 1;
        }
        end
    };
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while at < chars.len() {
        if chars[at] == '§' && chars.get(at + 1).is_some_and(char::is_ascii_digit) {
            let mut end = digits_from(at + 1);
            while chars.get(end) == Some(&'.') && chars.get(end + 1).is_some_and(char::is_ascii_digit) {
                end = digits_from(end + 1);
            }
            out.extend(&chars[at..end]);
            at = end;
            continue;
        }
        if chars[at] == 'R' && boundary_at(&chars, at) && chars.get(at + 1).is_some_and(char::is_ascii_digit)
        {
            let end = digits_from(at + 1);
            if boundary_at(&chars, end) {
                out.extend(&chars[at..end]);
                at = end;
                continue;
            }
        }
        if chars[at].is_ascii_digit() {
            out.push('N');
            at = digits_from(at);
            continue;
        }
        out.push(chars[at]);
        at += 1;
    }
    out
}

/// A stable bug signature blanking varying values (ids, hashes, numbers) but keeping citations (R81).
fn signature_of(stage: FailureStage, message: &str) -> String {
    format!("[{}] {}", stage.as_str(), blank_message(message))
}

/// A failure message blanked of what varies between seeds: the shape both waves' signatures share (#6342).
pub(crate) fn blank_message(message: &str) -> String {
    let shape = blank_numbers(&blank_hashes(&blank_instance_ids(&blank_card_ids(
        &blank_quoted(message),
    ))));
    shape.trim().to_string()
}

thread_local! {
    /// Where the last panic on this thread was raised (`file:line:column`).
    static PANIC_AT: RefCell<Option<String>> = const { RefCell::new(None) };
}

static PANIC_HOOK: Once = Once::new();

/// Installs, once, a panic hook that records where each panic was raised for `origin_of`, then calls the
/// previous hook.
fn record_panic_locations() {
    PANIC_HOOK.call_once(|| {
        let previous = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            let at = info
                .location()
                .map(|location| format!("{}:{}:{}", location.file(), location.line(), location.column()));
            PANIC_AT.with(|cell| *cell.borrow_mut() = at);
            previous(info);
        }));
    });
}

/// The first `crates/` location of a panic, outside the fuzz tool itself.
fn origin_of(location: Option<&str>) -> String {
    match location {
        Some(at) if at.contains("crates/") && !at.contains("crates/tools/src/fuzz.rs") => {
            format!(" [at {at}]")
        }
        _ => String::new(),
    }
}

fn count_by<'a>(values: impl IntoIterator<Item = &'a str>) -> IndexMap<String, usize> {
    let mut counts: IndexMap<String, usize> = IndexMap::new();
    for value in values {
        *counts.entry(value.to_string()).or_insert(0) += 1;
    }
    counts
}

/// .5 rounds up (SURFACE §4.4.4).
fn round(x: f64) -> i64 {
    (x + 0.5).floor() as i64
}

fn report(failures: &[Failure], ran: u32, elapsed_ms: f64) -> String {
    let mut groups: IndexMap<String, Vec<&Failure>> = IndexMap::new();
    for failure in failures {
        groups.entry(failure.signature.clone()).or_default().push(failure);
    }
    let mut ordered: Vec<(String, Vec<&Failure>)> = groups.into_iter().collect();
    ordered.sort_by_key(|group| std::cmp::Reverse(group.1.len()));

    let handicapped = failures.first().is_some_and(|failure| failure.rotation.is_some());
    let jlards = failures.iter().any(|failure| failure.start == StartKind::Jlards);
    let mut lines: Vec<String> = Vec::new();
    lines.push(format!(
        "{}: {} of {ran} seeds failed ({} distinct failure signature(s), {}s).",
        if jlards {
            JLARDS_WAVE
        } else {
            wave_name(handicapped)
        },
        failures.len(),
        ordered.len(),
        round(elapsed_ms / MS_PER_SECOND)
    ));
    lines.push(format!(
        "Pool: {} deck-legal cards, {} excluded.",
        FUZZ_POOL.len(),
        POOL_EXCLUSIONS.len()
    ));
    lines.push(String::new());

    for (index, (signature, bucket)) in ordered.iter().enumerate() {
        let seeds: Vec<String> = bucket.iter().map(|failure| failure.seed.to_string()).collect();
        let first = bucket[0];
        let counts = count_by(
            bucket
                .iter()
                .flat_map(|failure| failure.cards().map(String::as_str)),
        );
        let mut always: Vec<String> = counts
            .iter()
            .filter(|(_, n)| **n == bucket.len())
            .map(|(id, _)| id.clone())
            .collect();
        always.sort();
        let mut frequent: Vec<(&String, &usize)> = counts.iter().collect();
        frequent.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));
        frequent.truncate(10);

        lines.push(format!(
            "--- signature {}/{} — {} seed(s) ---",
            index + 1,
            ordered.len(),
            bucket.len()
        ));
        lines.push(format!("  {signature}"));
        let who = first
            .rotation
            .map_or_else(String::new, |(tier, seat)| format!("{tier} {seat}, "));
        lines.push(format!(
            "  example: seed {} ({who}turn {}, {} actions)",
            first.seed, first.turn, first.actions
        ));
        lines.push(format!("  start: {}", first.start.as_str()));
        let start_options = first.start_options();
        if first.start == StartKind::Run {
            lines.push(format!("  handicaps: {}", json!(start_options.handicaps)));
            lines.push(format!("  marks: {}", json!(start_options.deck_marks)));
        }
        lines.push(format!("  \"start\": {},", json!(first.start)));
        match first.start {
            StartKind::Plain => {}
            StartKind::Jlards => {
                lines.push(format!("  \"jlards\": {},", json!(start_options.jlards)));
            }
            StartKind::Dealt => lines.push(format!("  \"dealt\": {},", json!(start_options.dealt))),
            StartKind::LastBoards => {
                lines.push(format!("  \"lastBoards\": {},", json!(start_options.last_boards)))
            }
            StartKind::GlitchBoards => lines.push(format!(
                "  \"glitchBoards\": {},",
                json!(start_options.glitch_boards)
            )),
            StartKind::Run => {
                lines.push(format!("  \"handicaps\": {},", json!(start_options.handicaps)));
                lines.push(format!("  \"deckMarks\": {},", json!(start_options.deck_marks)));
            }
        }
        if first.rotation.is_some() {
            // A handicapped record pins the seat's handicap whatever the start.
            if first.start != StartKind::Run {
                lines.push(format!("  \"handicaps\": {},", json!(start_options.handicaps)));
            }
            lines.push("  \"handicapped\": true,".to_string());
        }
        // R6369000: a format game's record pins its format.
        if let Some(format) = start_options.format {
            lines.push(format!("  \"format\": {},", json!(format)));
        }
        lines.push(format!("  \"endings\": {},", first.endings));
        if !first.forced.is_empty() || first.start == StartKind::Jlards {
            if !first.forced.is_empty() {
                lines.push(format!("  forced: {}", first.forced.join(", ")));
            }
            let mut reproduce = format!("  reproduce: cargo jackioh fuzz --from {} --seeds 1", first.seed);
            if handicapped {
                reproduce.push_str(" --handicap");
            }
            if first.start == StartKind::Jlards {
                reproduce.push_str(" --jlards");
            }
            if !first.forced.is_empty() {
                reproduce.push_str(&format!(" --cards {}", first.forced.join(",")));
            }
            if first.radiant > 0 {
                reproduce.push_str(" --radiant");
            }
            lines.push(reproduce);
        }
        lines.push(format!("  message: {}", first.message));
        if let Some(trace) = &first.trace {
            lines.extend(trace.lines());
        }
        let shown: Vec<String> = seeds.iter().take(40).cloned().collect();
        let more = if seeds.len() > 40 {
            format!(", … ({} total)", seeds.len())
        } else {
            String::new()
        };
        lines.push(format!("  seeds: {}{more}", shown.join(", ")));
        if bucket.len() > 1 {
            lines.push(if always.is_empty() {
                "  in EVERY failing seed of this group: none — the cause is shared, not a single card"
                    .to_string()
            } else {
                format!(
                    "  in EVERY failing seed of this group ({}): {}",
                    always.len(),
                    always
                        .iter()
                        .map(|id| describe_card(id))
                        .collect::<Vec<_>>()
                        .join("; ")
                )
            });
            lines.push(format!(
                "  most frequent: {}",
                frequent
                    .iter()
                    .map(|(id, n)| format!("{id}×{n}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        lines.push(format!(
            "  seed {} p1 deck: {}",
            first.seed,
            first.decks.0.join(", ")
        ));
        lines.push(format!(
            "  seed {} p2 deck: {}",
            first.seed,
            first.decks.1.join(", ")
        ));
        lines.push(String::new());
    }

    let mut all_cards: Vec<String> = failures
        .iter()
        .flat_map(|failure| failure.cards().cloned())
        .collect::<IndexSet<String>>()
        .into_iter()
        .collect();
    all_cards.sort();
    lines.push(format!(
        "Cards appearing in at least one failing seed ({}):",
        all_cards.len()
    ));
    lines.push(format!("  {}", all_cards.join(", ")));
    lines.push(String::new());
    let forced = failures
        .iter()
        .find_map(|failure| (!failure.forced.is_empty()).then(|| failure.forced.join(",")));
    lines.push(format!(
        "Reproduce one seed with: cargo jackioh fuzz --from <seed> --seeds 1{}{}{}{}",
        if failures.iter().any(|failure| failure.start == StartKind::Jlards) {
            " --jlards"
        } else {
            ""
        },
        if handicapped { " --handicap" } else { "" },
        forced.map_or_else(String::new, |cards| format!(" --cards {cards}")),
        if failures.iter().any(|failure| failure.radiant > 0) {
            " --radiant"
        } else {
            ""
        }
    ));
    lines.join("\n")
}

// Pool coverage (#2426)

/// How many never-played ids the summary's `coverage:` line names before counting the rest; `--json` lists
/// all.
pub const COVERAGE_SHOWN: usize = 20;

/// The ids a `coverage:` line names, here and in the Battlegrounds report.
pub fn coverage_ids<S: Borrow<str>>(ids: &[S]) -> String {
    if ids.is_empty() {
        "none".to_string()
    } else if ids.len() > COVERAGE_SHOWN {
        format!(
            "{}, … (+{} more)",
            ids[..COVERAGE_SHOWN].join(", "),
            ids.len() - COVERAGE_SHOWN
        )
    } else {
        ids.join(", ")
    }
}

fn note_played(played: &mut IndexSet<String>, events: &[GameEvent]) {
    for event in events {
        if let GameEvent::CardPlayed { def_id, .. }
        | GameEvent::TrapFired { def_id, .. }
        | GameEvent::CardAnnounced { def_id, .. } = event
        {
            played.insert(def_id.clone());
        }
    }
}

fn note_radiant(radiant: &mut IndexSet<String>, events: &[GameEvent]) {
    for event in events {
        if let GameEvent::CardResolved {
            def_id,
            radiant: Some(true),
            ..
        } = event
        {
            radiant.insert(def_id.clone());
        }
    }
}

/// Which cards a wave's passing games dealt and which either seat played: a report, never a failure;
/// played means an event named the card, so it understates.
#[derive(Debug, Default)]
struct Coverage {
    dealt: IndexSet<String>,
    played: IndexSet<String>,
    /// Ids `note_radiant` found: cards that resolved on their Radiant face.
    radiant: IndexSet<String>,
    /// For each id dealt, the games that dealt it into either deck, once per game.
    deals: IndexMap<String, u32>,
    forecast_judged: usize,
}

impl Coverage {
    fn of_game(decks: &(Vec<String>, Vec<String>), played: IndexSet<String>) -> Coverage {
        let dealt: IndexSet<String> = decks.0.iter().chain(&decks.1).cloned().collect();
        Coverage {
            deals: dealt.iter().map(|id| (id.clone(), 1)).collect(),
            dealt,
            played,
            radiant: IndexSet::new(),
            forecast_judged: 0,
        }
    }

    fn with_radiant(self, radiant: IndexSet<String>) -> Coverage {
        Coverage { radiant, ..self }
    }

    fn with_forecast_judged(self, forecast_judged: usize) -> Coverage {
        Coverage {
            forecast_judged,
            ..self
        }
    }

    fn merge(&mut self, other: Coverage) {
        self.dealt.extend(other.dealt);
        self.played.extend(other.played);
        self.radiant.extend(other.radiant);
        for (id, games) in other.deals {
            *self.deals.entry(id).or_insert(0) += games;
        }
        self.forecast_judged += other.forecast_judged;
    }

    /// The pool card dealt in the fewest games and the one dealt in the most, each with its count; ties go
    /// to the smaller id.
    fn fewest_and_most(&self) -> ((&str, u32), (&str, u32)) {
        let mut cards = FUZZ_POOL
            .iter()
            .map(|id| (id.as_str(), self.deals.get(id).copied().unwrap_or(0)));
        let Some(first) = cards.next() else {
            return (("", 0), ("", 0));
        };
        cards.fold((first, first), |(fewest, most), card| {
            (
                if card.1 < fewest.1 { card } else { fewest },
                if card.1 > most.1 { card } else { most },
            )
        })
    }

    fn deals_line(&self) -> String {
        let ((least_id, least), (most_id, most)) = self.fewest_and_most();
        format!("  deals per pool card: fewest {least} ({least_id}), most {most} ({most_id})\n")
    }

    fn forecast_line(&self) -> String {
        format!("  forecast attacks judged: {}\n", self.forecast_judged)
    }

    fn never_played(&self) -> Vec<&str> {
        let mut never: Vec<&str> = self
            .dealt
            .iter()
            .filter(|id| !self.played.contains(*id))
            .map(String::as_str)
            .collect();
        never.sort_unstable();
        never
    }

    fn never_radiant(&self) -> Vec<&str> {
        let mut never: Vec<&str> = self
            .dealt
            .iter()
            .filter(|id| !self.radiant.contains(*id))
            .map(String::as_str)
            .collect();
        never.sort_unstable();
        never
    }

    /// The summary's `coverage:` line.
    fn line(&self) -> String {
        let never = self.never_played();
        let shown = coverage_ids(&never);
        format!(
            "  coverage: {} of {} dealt pool cards never played ({} of {} pool cards dealt): {shown}\n",
            never.len(),
            self.dealt.len(),
            self.dealt.len(),
            FUZZ_POOL.len(),
        )
    }

    fn radiant_line(&self) -> String {
        let never = self.never_radiant();
        format!(
            "  coverage (Radiant faces): {} of {} dealt pool cards never resolved Radiant: {}\n",
            never.len(),
            self.dealt.len(),
            coverage_ids(&never),
        )
    }

    /// `--json`'s `coverage`, its id lists sorted.
    fn json(&self) -> Value {
        let never = self.never_played();
        let never_radiant = self.never_radiant();
        json!({
            "pool": FUZZ_POOL.len(),
            "dealt": self.dealt.len(),
            "played": self.dealt.len() - never.len(),
            "neverPlayed": never,
            "radiantResolved": self.dealt.len() - never_radiant.len(),
            "neverRadiant": never_radiant,
        })
    }
}

// The gate

struct Passed {
    hash: String,
    reason: String,
    actions: usize,
    turn: i32,
    heaviest: Heaviest,
    checkpoint_paused: bool,
    checkpoint_ms: u128,
    start: StartKind,
    coverage: Coverage,
    #[cfg(test)]
    strides: Strides,
}

/// One seed through the four assertions: no panic, termination by hero death or the R2 cap, and
/// `(seed, log)` folding to the same hash; a failure names every card in the seed's decks. `setup` is its
/// game in either 1v1 wave or the Radiant rotation; its decks hold `forcing`'s cards (`GameSetup::decks`).
fn play_setup(setup: &GameSetup, forcing: &Forcing) -> Result<Passed, Failure> {
    let decks = setup.decks(forcing.for_seed(setup.seed).len());
    forcing.play(setup.seed, decks, |decks| run_seed(setup, decks, reduce))
}

/// One seed of the gate at the fuzz's strides.
#[cfg(test)]
fn fuzz_seed(seed: u32, forcing: &Forcing) -> Result<Passed, Failure> {
    play_setup(&GameSetup::gate(seed), forcing)
}

#[cfg(test)]
fn fuzz_deal(seed: u32, decks: (Vec<String>, Vec<String>)) -> Result<Passed, Failure> {
    fuzz_deal_probed(seed, decks, reduce)
}

#[cfg(test)]
fn fuzz_deal_probed(seed: u32, decks: (Vec<String>, Vec<String>), probe: Reducer) -> Result<Passed, Failure> {
    run_seed(&GameSetup::gate(seed), decks, probe)
}

/// One seed of the handicapped wave (`handicap_for_seed`) at the fuzz's strides.
#[cfg(test)]
fn fuzz_handicap_seed(seed: u32, forcing: &Forcing) -> Result<Passed, Failure> {
    play_setup(&GameSetup::handicapped(seed), forcing)
}

#[cfg(test)]
fn fuzz_handicap_deal(
    seed: u32,
    decks: (Vec<String>, Vec<String>),
    probe: Reducer,
) -> Result<Passed, Failure> {
    run_seed(&GameSetup::handicapped(seed), decks, probe)
}

/// One seed of the Radiant rotation: a dungeon-fight start with the forced cards pinned Radiant.
#[cfg(test)]
fn fuzz_radiant_deal(
    seed: u32,
    pinned: usize,
    decks: (Vec<String>, Vec<String>),
    probe: Reducer,
) -> Result<Passed, Failure> {
    run_seed(&GameSetup::radiant(seed, pinned), decks, probe)
}

/// One seed of a Jlards game with a planted probe reducer.
#[cfg(test)]
fn fuzz_jlards_deal(seed: u32, decks: (Vec<String>, Vec<String>), probe: Reducer) -> Result<Passed, Failure> {
    run_seed(&GameSetup::jlards(seed), decks, probe)
}

fn run_seed(setup: &GameSetup, decks: (Vec<String>, Vec<String>), probe: Reducer) -> Result<Passed, Failure> {
    run_seed_with_options(setup, &setup.create_options(decks), probe)
}

fn run_seed_with_options(
    setup: &GameSetup,
    options: &CreateGameOptions,
    probe: Reducer,
) -> Result<Passed, Failure> {
    let _preview = preview_every_set();
    let mut reached: Option<At> = None;
    let caught = panic::catch_unwind(AssertUnwindSafe(|| -> Result<Passed, FuzzFailure> {
        let run = if setup.recorded {
            play_game_with_options(setup, options, probe)?
        } else {
            play_game(setup, options.decks.clone(), probe)?
        };
        reached = Some(At {
            turn: run.state.turn,
            actions: run.log.len(),
        });
        check_termination(setup, &run)?;
        let checkpoint = check_replay_and_restart(setup, options, &run, reduce)?;
        Ok(Passed {
            hash: hash_state(&run.state),
            reason: run
                .state
                .result
                .map_or_else(|| "none".to_string(), |result| result.reason.as_str().to_string()),
            actions: run.log.len(),
            turn: run.state.turn,
            heaviest: run.heaviest,
            checkpoint_paused: checkpoint.paused,
            checkpoint_ms: checkpoint.ms,
            start: setup.start,
            coverage: Coverage::of_game(&run.decks, run.played)
                .with_radiant(run.radiant)
                .with_forecast_judged(run.forecast_judged),
            #[cfg(test)]
            strides: setup.strides,
        })
    }));
    let (stage, message, turn, actions, trace) = match caught {
        Ok(Ok(passed)) => return Ok(passed),
        Ok(Err(failure)) => (
            failure.stage,
            failure.message,
            failure.at.turn,
            i64::try_from(failure.at.actions).unwrap_or(i64::MAX),
            failure.trace,
        ),
        Err(payload) => {
            let location = PANIC_AT.with(|cell| cell.borrow_mut().take());
            (
                FailureStage::Play,
                format!(
                    "panic: {}{}",
                    panic_message(&*payload),
                    origin_of(location.as_deref())
                ),
                reached.map_or(-1, |at| at.turn),
                reached.map_or(-1, |at| i64::try_from(at.actions).unwrap_or(i64::MAX)),
                None,
            )
        }
    };
    Err(Failure {
        seed: setup.seed,
        rotation: setup.rotation.map(SeedHandicap::who),
        start: setup.start,
        endings: setup.endings,
        stage,
        signature: signature_of(stage, &message),
        message,
        decks: Box::new(options.decks.clone()),
        forced: Vec::new(),
        radiant: setup.radiant,
        turn,
        actions,
        trace,
    })
}

struct Wave {
    handicapped: bool,
    jlards: bool,
    from: u32,
    ran: u32,
    failures: Vec<Failure>,
    reasons: IndexMap<String, usize>,
    actions_total: usize,
    actions_max: usize,
    turn_max: i32,
    heaviest: Heaviest,
    elapsed_ms: f64,
    checkpoint_paused: usize,
    checkpoint_mid: usize,
    checkpoint_max_ms: u128,
    starts: IndexMap<&'static str, usize>,
    endings: usize,
    /// R6369000: the seeds played in each format, `NO_FORMAT` for none.
    formats: IndexMap<String, usize>,
    forcing: Forcing,
    coverage: Coverage,
    /// #7192: the seeds a stall stopped before they finished, none of them past the bound: neither passed nor
    /// failed, so the base is never asked to replay them.
    not_run: Vec<u32>,
    strides: Strides,
}

/// The plain wave's `--json` over seeds `from..from + ran` (`legibility record`).
pub(crate) fn plain_wave_json(from: u32, ran: u32) -> Value {
    play_wave(from, ran, &Forcing::default()).json()
}

/// The setup and the whole log of the gate's game for `seed` (`legibility record`).
pub(crate) fn gate_log(seed: u32) -> anyhow::Result<(CreateGameOptions, Vec<Action>)> {
    let _preview = preview_every_set();
    let setup = GameSetup::gate(seed);
    let options = setup.create_options(setup.decks(0));
    let run = play_game_with_options(&setup, &options, reduce)
        .map_err(|failure| anyhow::anyhow!("seed {seed}: {}", failure.message))?;
    Ok((options, run.log))
}

fn play_wave(from: u32, ran: u32, forcing: &Forcing) -> Wave {
    play_wave_at(Strides::FUZZ, from, ran, forcing)
}

fn play_wave_at(strides: Strides, from: u32, ran: u32, forcing: &Forcing) -> Wave {
    play_seeds(strides, false, false, from, ran, forcing, GameSetup::gate)
}

fn play_handicap_wave(from: u32, ran: u32, forcing: &Forcing) -> Wave {
    play_handicap_wave_at(Strides::FUZZ, from, ran, forcing)
}

fn play_handicap_wave_at(strides: Strides, from: u32, ran: u32, forcing: &Forcing) -> Wave {
    play_seeds(strides, true, false, from, ran, forcing, GameSetup::handicapped)
}

/// Games of Jlore Jlards, §19: their decks are their own, so no card is forced.
fn play_jlards_wave(from: u32, ran: u32) -> Wave {
    play_seeds(
        Strides::FUZZ,
        false,
        true,
        from,
        ran,
        &Forcing::default(),
        GameSetup::jlards,
    )
}

fn play_radiant_wave(from: u32, ran: u32, forcing: &Forcing) -> Wave {
    let dealt = forcing.clone();
    play_seeds(Strides::FUZZ, false, false, from, ran, forcing, move |seed| {
        GameSetup::radiant(seed, dealt.for_seed(seed).len())
    })
}

fn play_seeds(
    strides: Strides,
    handicapped: bool,
    jlards: bool,
    from: u32,
    ran: u32,
    forcing: &Forcing,
    setup_of: impl Fn(u32) -> GameSetup + Clone + Sync + Send + 'static,
) -> Wave {
    record_panic_locations();
    register_all();
    let started_at = Instant::now();
    let setup_of = move |seed| GameSetup {
        strides,
        ..setup_of(seed)
    };
    let (played, owned) = (setup_of.clone(), forcing.clone());
    let outcome = crate::seed_watch::watched(
        if jlards {
            JLARDS_WAVE
        } else {
            wave_name(handicapped)
        },
        from,
        ran,
        |at| reproduce_command(at, handicapped, jlards, forcing),
        move |seed| play_setup(&played(seed), &owned),
    );
    // #7192: a seed past the bound is a stall; one the stall stopped short of it is not run.
    let mut not_run = Vec::new();
    let results: Vec<Result<Passed, Failure>> = outcome
        .results
        .into_iter()
        .zip(from..)
        .filter_map(|(result, seed)| match result {
            Some(result) => Some(result),
            None if outcome.stalled.contains(&seed) => Some(Err(stall_failure(&setup_of(seed), forcing))),
            None => {
                not_run.push(seed);
                None
            }
        })
        .collect();
    let elapsed_ms = started_at.elapsed().as_secs_f64() * MS_PER_SECOND;
    let mut wave = Wave {
        handicapped,
        jlards,
        from,
        ran,
        failures: Vec::new(),
        reasons: IndexMap::new(),
        actions_total: 0,
        actions_max: 0,
        turn_max: 0,
        heaviest: Heaviest::default(),
        elapsed_ms,
        checkpoint_paused: 0,
        checkpoint_mid: 0,
        checkpoint_max_ms: 0,
        starts: IndexMap::new(),
        endings: (from..from + ran).filter(|seed| setup_of(*seed).endings).count(),
        formats: count_by(
            (from..from + ran).map(|seed| setup_of(seed).format.map_or(NO_FORMAT, Format::as_str)),
        ),
        forcing: forcing.clone(),
        coverage: Coverage::default(),
        not_run,
        strides,
    };
    for result in results {
        let start = match &result {
            Ok(passed) => passed.start,
            Err(failure) => failure.start,
        };
        *wave.starts.entry(start.as_str()).or_insert(0) += 1;
        match result {
            Ok(passed) => {
                *wave.reasons.entry(passed.reason).or_insert(0) += 1;
                wave.actions_total += passed.actions;
                wave.actions_max = wave.actions_max.max(passed.actions);
                wave.turn_max = wave.turn_max.max(passed.turn);
                wave.heaviest.merge(&passed.heaviest);
                wave.coverage.merge(passed.coverage);
                if passed.checkpoint_paused {
                    wave.checkpoint_paused += 1;
                } else {
                    wave.checkpoint_mid += 1;
                }
                wave.checkpoint_max_ms = wave.checkpoint_max_ms.max(passed.checkpoint_ms);
            }
            Err(failure) => wave.failures.push(failure),
        }
    }
    wave
}

impl Wave {
    /// R6369000: the seeds per format, `NO_FORMAT` first, then `Format::ALL`'s order.
    fn format_counts(&self) -> impl Iterator<Item = (&'static str, usize)> + '_ {
        std::iter::once(NO_FORMAT)
            .chain(Format::ALL.iter().map(|format| format.as_str()))
            .map(|name| (name, self.formats.get(name).copied().unwrap_or(0)))
    }

    fn start_counts(&self) -> impl Iterator<Item = (&'static str, usize)> + '_ {
        START_KINDS
            .into_iter()
            .map(|start| {
                let name = start.as_str();
                (name, self.starts.get(name).copied().unwrap_or(0))
            })
            .chain(self.starts.iter().filter_map(|(name, n)| {
                (!START_KINDS.iter().any(|kind| kind.as_str() == *name)).then_some((*name, *n))
            }))
    }

    /// The seeds that finished clean: neither failed nor stopped by a stall (#7192).
    fn passed(&self) -> usize {
        self.ran as usize - self.failures.len() - self.not_run.len()
    }

    fn summary(&self) -> String {
        let passed = self.passed();
        let by_stage = count_by(self.failures.iter().map(|failure| failure.stage.as_str()));
        let stage = |name: &str| by_stage.get(name).copied().unwrap_or(0);
        let endings = self
            .reasons
            .iter()
            .map(|(reason, n)| format!("{reason}={n}"))
            .collect::<Vec<_>>()
            .join(" ");
        let average = if passed > 0 {
            round(self.actions_total as f64 / passed as f64)
        } else {
            0
        };
        let (label, full, wave, command) = if self.jlards {
            (
                JLARDS_WAVE,
                "FULL JLARDS WAVE",
                "the Jlards wave",
                "cargo jackioh fuzz --jlards",
            )
        } else if self.handicapped {
            (
                "fuzz-handicap",
                "FULL HANDICAP WAVE",
                "the handicapped wave",
                "cargo jackioh fuzz --handicap",
            )
        } else {
            ("M4 fuzz", "FULL GATE", "the gate", "cargo jackioh fuzz")
        };
        let mut text = format!(
            "[{label}] {}\n  seeds {}..{}: {passed} passed, {} failed\n  {} panic(s), {} over the {}-action bound or stalled, {} replay mismatch(es), {} invariant violation(s), {} past a growth bound, {} failed a probe, {} checkpoint mismatch(es), {} seed-watch stall(s)\n  endings: {}\n  {average} actions/game on average, {} at most; longest game ended on turn {} of {TURN_CAP_PLAYER_TURNS}\n  checkpoints: {} paused, {} mid-game fallback; slowest {}ms of {CHECKPOINT_TIME_BOUND_MS}ms\n  pool: {} deck-legal cards, {} excluded; I6 every {} state(s), I8 every {} state(s), I14 every {} state(s), probes every {} state(s); {}s\n",
            if self.ran >= WAVE_SEEDS {
                full.to_string()
            } else {
                format!("SHORT WAVE ({wave} is {WAVE_SEEDS} seeds: {command})")
            },
            self.from,
            self.from + self.ran - 1,
            self.failures.len(),
            stage("play"),
            stage("termination"),
            max_actions_per_game(),
            stage("replay"),
            stage("invariant"),
            stage("growth"),
            stage("probe"),
            stage("checkpoint"),
            stage("stall"),
            if endings.is_empty() {
                "none".to_string()
            } else {
                endings
            },
            self.actions_max,
            self.turn_max,
            self.checkpoint_paused,
            self.checkpoint_mid,
            self.checkpoint_max_ms,
            FUZZ_POOL.len(),
            POOL_EXCLUSIONS.len(),
            self.strides.hidden,
            self.strides.unlisted,
            self.strides.listed,
            self.strides.probes,
            round(self.elapsed_ms / MS_PER_SECOND),
        );
        let starts = self
            .start_counts()
            .map(|(start, n)| format!("{start}={n}"))
            .collect::<Vec<_>>()
            .join(" ");
        text.push_str(&format!("  starts: {starts}\n"));
        text.push_str(&format!("  endings channel: {} seed(s)\n", self.endings));
        let formats = self
            .format_counts()
            .map(|(format, n)| format!("{format}={n}"))
            .collect::<Vec<_>>()
            .join(" ");
        text.push_str(&format!("  formats: {formats}\n"));
        if let Some(line) = self.forcing.summary_line() {
            text.push_str(&line);
        }
        if !self.not_run.is_empty() {
            text.push_str(&not_run_line(&self.not_run));
        }
        text.push_str(&self.coverage.line());
        text.push_str(&self.coverage.radiant_line());
        text.push_str(&self.coverage.deals_line());
        text.push_str(&self.coverage.forecast_line());
        text.push_str(&heaviest_lines(&self.heaviest));
        text
    }

    /// `--json`: the wave as one object.
    fn json(&self) -> Value {
        let mut json = json!({
            "from": self.from,
            "ran": self.ran,
            "passed": self.passed(),
            "failures": self.failures.iter().map(|failure| {
                let run = (failure.start == StartKind::Run).then(|| failure.start_options());
                json!({
                    "seed": failure.seed,
                    "tier": failure.rotation.map(|(tier, _)| tier.to_string()),
                    "seat": failure.rotation.map(|(_, seat)| seat.to_string()),
                    "start": failure.start.as_str(),
                    "stage": failure.stage.as_str(),
                    "signature": failure.signature,
                    "turn": failure.turn,
                    "step": failure.actions,
                    "message": failure.message,
                    "trace": failure.trace.as_ref().map(|trace| trace.json()),
                    "forced": failure.forced,
                    "handicaps": run.as_ref().map(|options| json!(options.handicaps)),
                    "marks": run.as_ref().map(|options| json!(options.deck_marks)),
                })
            }).collect::<Vec<_>>(),
            "heaviest": self.heaviest,
            "starts": self.start_counts().collect::<IndexMap<_, _>>(),
            "endingsChannel": self.endings,
            "formats": self.format_counts().collect::<IndexMap<_, _>>(),
            "forced": self.forcing.json(),
            "coverage": self.coverage.json(),
            "forecastJudged": self.coverage.forecast_judged,
            "bounds": MEASURES
                .into_iter()
                .map(|measure| (measure.as_str(), measure.bound()))
                .collect::<IndexMap<_, _>>(),
            "checkpoint": {
                "paused": self.checkpoint_paused,
                "midGame": self.checkpoint_mid,
                "slowestMs": u64::try_from(self.checkpoint_max_ms).unwrap_or(u64::MAX),
                "boundMs": u64::try_from(CHECKPOINT_TIME_BOUND_MS).unwrap_or(u64::MAX),
            },
        });
        // #7192: only when a stall stopped the wave, so every other wave's object is as it was.
        if !self.not_run.is_empty() {
            json["notRun"] = json!(self.not_run);
        }
        json
    }
}

/// The summary's lines for each measure's heaviest actions, each bound read off `bound_of`.
fn heaviest_lines_with(heaviest: &Heaviest, bound_of: impl Fn(Measure) -> i64) -> String {
    let mut text = "  heaviest actions, one per game (seed/step action card: weight):\n".to_string();
    for measure in MEASURES {
        let entries = heaviest
            .list(measure)
            .iter()
            .map(|heavy| {
                format!(
                    "{}/{} {} {}: {}",
                    heavy.seed,
                    heavy.step,
                    heavy.action,
                    heavy.card.as_deref().unwrap_or("-"),
                    heavy.value
                )
            })
            .collect::<Vec<_>>()
            .join("; ");
        text.push_str(&format!(
            "    {} (bound {}): {}\n",
            measure.as_str(),
            bound_of(measure),
            if entries.is_empty() { "none" } else { &entries }
        ));
    }
    text
}

fn heaviest_lines(heaviest: &Heaviest) -> String {
    heaviest_lines_with(heaviest, Measure::bound)
}

pub(crate) fn duos_heaviest_lines(heaviest: &Heaviest) -> String {
    heaviest_lines_with(heaviest, Measure::duos_bound)
}

// The regression corpus (#1197)

/// Where the kept failures live: one JSON file per record (`fuzz-corpus/README.md`).
pub const CORPUS_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/fuzz-corpus");

/// One kept fuzz failure: its seed, decks and literal optional setup inputs, so a later card in
/// `FUZZ_POOL` or `BOARD_POOL` cannot redraw it as another game.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CorpusRecord {
    pub seed: u32,
    pub catalog_version: String,
    pub decks: (Vec<String>, Vec<String>),
    #[serde(default)]
    pub start: StartKind,
    /// R433: the seats whose decks were dealt (`Dealt`).
    #[serde(default)]
    pub dealt: Option<Vec<PlayerId>>,
    /// R417, R564: both literal last boards (`LastBoards`).
    #[serde(default)]
    pub last_boards: Option<LastBoardInput>,
    /// R678: both literal Glitch boards (`GlitchBoards`).
    #[serde(default)]
    pub glitch_boards: Option<LastBoardInput>,
    /// R180: both dungeon-fight handicaps (`Run`); for a `handicapped` record of another start, the one
    /// handicapped seat's.
    #[serde(default)]
    pub handicaps: Option<PerPlayerOpt<Handicap>>,
    /// R2702000: both dungeon-fight decks' marks (`Run`).
    #[serde(default)]
    pub deck_marks: Option<PerPlayerOpt<Vec<DeckMark>>>,
    /// §19: the pinned shop edition (`Jlards`); required for a Jlards start, refused elsewhere.
    #[serde(default)]
    pub jlards: Option<JlardsSetup>,
    #[serde(default)]
    pub endings: bool,
    /// Whether the failure came from the handicapped wave (`--handicap`, R180): the record replays
    /// on that wave's streams (`jackioh-fuzz-handicap-<kind><seed>`) with its pinned `handicaps`, never the
    /// live `AI_DIFFICULTY`. Legacy records omit it: the gate's.
    #[serde(default)]
    pub handicapped: bool,
    /// R6369000: the format the game was set up in; omitted, none.
    #[serde(default)]
    pub format: Option<Format>,
    pub found: String,
    /// Which ids left the catalog: a retired record is listed and not replayed, never edited.
    #[serde(default)]
    pub retired: Option<String>,
}

impl CorpusRecord {
    /// The game this record replays as (R1705003): its seed's streams (the handicapped wave's if
    /// `handicapped`), start and endings choice; every input comes from `create_options`.
    fn setup(&self) -> GameSetup {
        GameSetup {
            rotation: self.handicapped.then(|| handicap_for_seed(self.seed)),
            start: self.start,
            endings: self.endings,
            recorded: true,
            format: self.format,
            ..GameSetup::plain(self.seed)
        }
    }

    fn create_options(&self) -> CreateGameOptions {
        CreateGameOptions {
            seed: self.setup().stream(""),
            decks: self.decks.clone(),
            handicaps: self.handicaps.clone(),
            dealt: self.dealt.clone(),
            last_boards: self.last_boards.clone(),
            glitch_boards: self.glitch_boards.clone(),
            deck_marks: self.deck_marks.clone(),
            format: self.format,
            jlards: self.jlards,
            ..CreateGameOptions::default()
        }
    }
}

/// Engine validation of a record's handicaps, deck sizes and marks. A retired record may name a deck id
/// the live catalog lacks, so only those ids get a non-token stand-in; the lint below still reports them
/// for a live record.
fn validate_record_setup(record: &CorpusRecord) -> Result<(), String> {
    // R1420: validate with every set previewed, as `fuzz_deal` deals.
    let _preview = preview_every_set();
    let Some(stand_in) = FUZZ_POOL.iter().find_map(|id| CATALOG.get(id)).cloned() else {
        return Err("the fuzz pool has no non-token card to validate a retired record with".to_string());
    };
    let mut catalog = (*CATALOG).clone();
    for id in record.decks.0.iter().chain(&record.decks.1) {
        if !catalog.contains_key(id) {
            catalog.insert(id.clone(), stand_in.clone());
        }
    }
    validate_setup(&record.create_options(), &catalog, SetupKind::Recorded).map_err(|error| error.message)
}

fn lint_record(record: &CorpusRecord) -> Vec<String> {
    let mut problems: Vec<String> = Vec::new();
    if record.seed == 0 {
        problems.push("seed must be 1 or more".to_string());
    }
    if !shipped_versions().contains(&record.catalog_version.as_str()) {
        problems.push(format!(
            "catalogVersion \"{}\" is no version in crates/cards/patches/patches.json",
            record.catalog_version
        ));
    }
    if record.found.trim().is_empty() {
        problems.push("found is empty: say which run failed, how, and the issue".to_string());
    }

    let inputs = [
        ("dealt", record.dealt.is_some()),
        ("lastBoards", record.last_boards.is_some()),
        ("glitchBoards", record.glitch_boards.is_some()),
        ("handicaps", record.handicaps.is_some()),
        ("deckMarks", record.deck_marks.is_some()),
        ("jlards", record.jlards.is_some()),
    ];
    for (name, present) in inputs {
        let by_start = match record.start {
            StartKind::Plain => false,
            StartKind::Jlards => name == "jlards",
            StartKind::Dealt => name == "dealt",
            StartKind::LastBoards => name == "lastBoards",
            StartKind::GlitchBoards => name == "glitchBoards",
            StartKind::Run => matches!(name, "handicaps" | "deckMarks"),
        };
        let by_wave = record.handicapped && name == "handicaps";
        if by_wave && !present {
            problems.push(format!("a handicapped record requires {name}"));
        } else if by_start && !present {
            problems.push(format!("{} start requires {name}", record.start.as_str()));
        } else if !by_start && !by_wave && present {
            problems.push(format!("{} start cannot set {name}", record.start.as_str()));
        }
    }
    if record.start == StartKind::Jlards && record.handicapped {
        problems.push("a Jlards record is never handicapped".to_string());
    }
    // R180, R183: outside a dungeon fight, the handicapped wave handicaps its rotation's seat alone.
    let rotation_seat = handicap_for_seed(record.seed).seat;
    if record.handicapped
        && record.start != StartKind::Run
        && record.handicaps.as_ref().is_some_and(|handicaps| {
            PLAYER_IDS
                .into_iter()
                .any(|player| handicaps.get(player).is_some() != (player == rotation_seat))
        })
    {
        problems.push(format!(
            "a handicapped record of a {} start handicaps its seed's seat ({rotation_seat}) alone",
            record.start.as_str()
        ));
    }
    if let Some(dealt) = &record.dealt
        && !DEALT_SEATS.contains(&dealt.as_slice())
    {
        problems.push("dealt must be [\"p1\"], [\"p2\"] or [\"p1\",\"p2\"]".to_string());
    }
    if record.start == StartKind::Run {
        if record.handicaps.as_ref().is_some_and(|handicaps| {
            PLAYER_IDS
                .into_iter()
                .any(|player| handicaps.get(player).is_none())
        }) {
            problems.push("run start requires handicaps for p1 and p2".to_string());
        }
        if record
            .deck_marks
            .as_ref()
            .is_some_and(|marks| PLAYER_IDS.into_iter().any(|player| marks.get(player).is_none()))
        {
            problems.push(
                "run start requires deckMarks for p1 and p2 (use an empty list for no marks)".to_string(),
            );
        }
    }

    let decks = [("p1", &record.decks.0), ("p2", &record.decks.1)];
    if record.start == StartKind::Jlards {
        for (label, deck) in decks {
            if !deck.is_empty() {
                problems.push(format!(
                    "{label} deck holds {} ids, not 0 (a Jlards game deals its own decks)",
                    deck.len()
                ));
            }
        }
    } else if record.start == StartKind::Run {
        for (label, deck) in decks {
            let size = i32::try_from(deck.len()).unwrap_or(i32::MAX);
            if !(RUN_START_DECK_MIN..=RUN_START_DECK_MAX).contains(&size) {
                problems.push(format!(
                    "{label} run deck holds {} ids, outside RUN_START_DECK_MIN {RUN_START_DECK_MIN} through RUN_START_DECK_MAX {RUN_START_DECK_MAX}",
                    deck.len()
                ));
            }
        }
    } else if record.handicapped {
        // R184: the handicapped seat's deck holds its handicap's deckSize cards, the other DECK_SIZE.
        for (player, (label, deck)) in PLAYER_IDS.into_iter().zip(decks) {
            let handicap = record
                .handicaps
                .as_ref()
                .and_then(|handicaps| handicaps.get(player));
            let size = handicap.map_or(DECK_SIZE, |handicap| handicap.deck_size);
            if usize::try_from(size).ok() != Some(deck.len()) {
                problems.push(format!(
                    "{label} deck holds {} ids, not {size} (its handicap's deckSize, or DECK_SIZE {DECK_SIZE} \
                     for the seat without one)",
                    deck.len()
                ));
            }
        }
    } else {
        let sizes = [DECK_SIZE, EARLIER_DECK_SIZE].map(|size| usize::try_from(size).unwrap_or(0));
        let deck_size = if sizes.contains(&record.decks.0.len()) {
            record.decks.0.len()
        } else {
            sizes[0]
        };
        for (label, deck) in decks {
            if deck.len() != deck_size {
                problems.push(format!(
                    "{label} deck holds {} ids, not {deck_size} (DECK_SIZE {DECK_SIZE} or, for a record found \
                     before #1705, EARLIER_DECK_SIZE {EARLIER_DECK_SIZE}, both decks alike)",
                    deck.len()
                ));
            }
        }
    }
    let ids: Vec<&str> = decks
        .iter()
        .flat_map(|(_, deck)| deck.iter().map(String::as_str))
        .collect();
    if ids.iter().collect::<IndexSet<_>>().len() < ids.len() {
        problems.push("an id appears twice across the decks: one shuffle deals distinct cards".to_string());
    }
    // The ids the live catalog no longer ships, by the same lookups the live arm reports per id:
    // a retired record is excused only when this collection is non-empty.
    let gone_ids: Vec<&str> = ids
        .iter()
        .copied()
        .filter(|id| !CATALOG.contains_key(*id))
        .collect();
    let gone_boards: Vec<&str> = [&record.last_boards, &record.glitch_boards]
        .into_iter()
        .flatten()
        .flat_map(|boards| boards.0.iter().chain(&boards.1))
        .map(|entry| entry.def_id.as_str())
        .filter(|def_id| !subsystems::last_boards::rebuildable_from_id(def_id, &CATALOG))
        .collect();
    let edition_stale = record.jlards.is_some_and(|setup| setup.edition != JLARDS_EDITION);
    match &record.retired {
        Some(why) if why.trim().is_empty() => {
            problems.push("retired is empty: say which ids left the catalog".to_string());
        }
        Some(_) => {
            if gone_ids.is_empty() && gone_boards.is_empty() && !edition_stale {
                problems.push("retired but every id still resolves: drop the marker".to_string());
            }
        }
        None => {
            for id in gone_ids {
                problems.push(format!(
                    "\"{id}\" names no catalog card: mark the record retired, never edit its decks"
                ));
            }
            for def_id in gone_boards {
                problems.push(format!(
                    "\"{def_id}\" cannot be rebuilt from the live catalog: mark the record retired, never edit its boards"
                ));
            }
        }
    }
    if let Err(problem) = validate_record_setup(record) {
        let edition_report = problem.contains("edition");
        if !(record.retired.is_some() && edition_stale && edition_report) {
            problems.push(problem);
        }
    }
    problems
}

type NamedRecord = (String, CorpusRecord);

pub(crate) type NamedRecords<T> = (Vec<(String, T)>, Vec<String>);

/// Every `.json` file of `dir`, sorted by name, parsed as a `T` and linted by `lint`; each problem (a file
/// that is no `what` included) is a line led by the file's name. The fuzz and perf corpora's reader.
pub(crate) fn read_named_records<T: DeserializeOwned>(
    dir: &Path,
    what: &str,
    lint: impl Fn(&T) -> Vec<String>,
) -> anyhow::Result<NamedRecords<T>> {
    let mut paths: Vec<_> = fs::read_dir(dir)
        .with_context(|| format!("reading {}", dir.display()))?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<_, _>>()
        .with_context(|| format!("reading {}", dir.display()))?;
    paths.retain(|path| path.extension().is_some_and(|extension| extension == "json"));
    paths.sort();
    let mut records = Vec::new();
    let mut problems = Vec::new();
    for path in paths {
        let name = path
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        let text = fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
        match serde_json::from_str::<T>(&text) {
            Ok(record) => {
                problems.extend(
                    lint(&record)
                        .into_iter()
                        .map(|problem| format!("{name}: {problem}")),
                );
                records.push((name, record));
            }
            Err(error) => problems.push(format!("{name}: not a {what}: {error}")),
        }
    }
    Ok((records, problems))
}

/// `read_named_records` for the fuzz corpus.
fn read_corpus(dir: &Path) -> anyhow::Result<(Vec<NamedRecord>, Vec<String>)> {
    read_named_records(dir, "corpus record", lint_record)
}

fn replay_record(record: &CorpusRecord) -> Result<Passed, Failure> {
    // R1705003: replay as the game it was, decks of the size it was found with; the rest is the record's.
    run_seed_with_options(&record.setup(), &record.create_options(), reduce)
}

struct Regress {
    lines: Vec<String>,
    failed: Vec<String>,
}

/// What the watch prints for a stalled record: the record's file and the command that plays its seed alone.
fn regress_reproduce((name, record): &NamedRecord) -> String {
    format!(
        "crates/tools/fuzz-corpus/{name}: {}",
        reproduce_command(
            record.seed,
            record.handicapped,
            record.start == StartKind::Jlards,
            &Forcing::default()
        )
    )
}

fn regress(dir: &Path) -> anyhow::Result<Regress> {
    record_panic_locations();
    register_all();
    let (records, problems) = read_corpus(dir)?;
    if !problems.is_empty() {
        return Ok(Regress {
            lines: Vec::new(),
            failed: problems,
        });
    }
    let live: Vec<NamedRecord> = records
        .iter()
        .filter(|entry| entry.1.retired.is_none())
        .cloned()
        .collect();
    let replayed = u32::try_from(live.len()).context("more live corpus records than a u32 counts")?;
    // Indices into `live`.
    let mut results = crate::seed_watch::watched(
        "fuzz regress",
        0,
        replayed,
        |at| regress_reproduce(&live[at as usize]),
        {
            let live = live.clone();
            move |at| replay_record(&live[at as usize].1)
        },
    )
    .into_complete_or_exit()
    .into_iter();
    let mut out = Regress {
        lines: Vec::new(),
        failed: Vec::new(),
    };
    for (name, record) in &records {
        let CorpusRecord {
            seed,
            catalog_version,
            ..
        } = record;
        if let Some(why) = &record.retired {
            out.lines
                .push(format!("{name}: seed {seed} ({catalog_version}): retired: {why}"));
            continue;
        }
        match results.next() {
            Some(Ok(passed)) => out.lines.push(format!(
                "{name}: seed {seed} ({catalog_version}): passed, {} on turn {}, {} actions, hash {}",
                passed.reason, passed.turn, passed.actions, passed.hash
            )),
            Some(Err(failure)) => out.failed.push(regress_failure_line(name, record, &failure)),
            None => {}
        }
    }
    Ok(out)
}

/// What fails the per-pull-request stand-in (#6824): every lint problem of every record, then each
/// live touched record that `replay` fails, by its line; a retired record is listed and not replayed.
#[cfg(test)]
fn touched_record_failures(
    touched: &std::collections::BTreeSet<String>,
    records: &[NamedRecord],
    problems: &[String],
    replay: impl Fn(&NamedRecord) -> Option<String>,
) -> Vec<String> {
    let mut failed: Vec<String> = problems.to_vec();
    if failed.is_empty() {
        failed.extend(
            records
                .iter()
                .filter(|(name, record)| touched.contains(name) && record.retired.is_none())
                .filter_map(&replay),
        );
    }
    failed
}

/// A failing record's line: its message, the step's trace, then what the record found.
fn regress_failure_line(name: &str, record: &CorpusRecord, failure: &Failure) -> String {
    let trace = failure
        .trace
        .as_ref()
        .map_or_else(String::new, |trace| format!("\n{}", trace.lines().join("\n")));
    format!(
        "{name}: seed {} ({}) failed [{}] at turn {}, {} actions: {}{trace}\n  found: {}",
        record.seed,
        record.catalog_version,
        failure.stage.as_str(),
        failure.turn,
        failure.actions,
        failure.message,
        record.found
    )
}

/// `cargo jackioh fuzz --regress`: prints each record's line and the totals, and fails on any problem.
fn run_regress() -> anyhow::Result<()> {
    let regress = regress(Path::new(CORPUS_DIR))?;
    for line in &regress.lines {
        println!("{line}");
    }
    println!(
        "[fuzz regress] {} record(s) passed or retired, {} problem(s)",
        regress.lines.len(),
        regress.failed.len()
    );
    if !regress.failed.is_empty() {
        println!("{}", regress.failed.join("\n"));
        bail!("fuzz regress: {} problem(s)", regress.failed.len());
    }
    Ok(())
}

// The handicapped wave

/// Every deck-legal card, sorted, as `FUZZ_POOL`: every set (R1420), no card only a rule makes (R1857001).
static HANDICAP_POOL: LazyLock<Vec<String>> = LazyLock::new(|| {
    let mut pool: Vec<String> = CATALOG
        .iter()
        .filter(|(_, def)| !def.is_token() && !made_by_a_rule(def) && dealt_to_decks(def.set))
        .map(|(id, _)| id.clone())
        .collect();
    pool.sort();
    pool
});

pub static SHIPPED_HANDICAP_POOL: LazyLock<Vec<String>> = LazyLock::new(|| shipped_only(&HANDICAP_POOL));

#[derive(Clone, Copy, Debug)]
pub struct SeedHandicap {
    pub seat: PlayerId,
    pub tier: Difficulty,
    pub handicap: Handicap,
}

impl SeedHandicap {
    fn who(self) -> (Difficulty, PlayerId) {
        (self.tier, self.seat)
    }
}

/// Which seat is handicapped, and how: seeds rotate over Medium and Hard and over p1 and p2.
pub fn handicap_for_seed(seed: u32) -> SeedHandicap {
    let tier = if seed % 2 == 1 {
        Difficulty::Hard
    } else {
        Difficulty::Medium
    };
    let seat = if (seed / 2).is_multiple_of(2) {
        PlayerId::P1
    } else {
        PlayerId::P2
    };
    SeedHandicap {
        seat,
        tier,
        handicap: AI_DIFFICULTY[tier],
    }
}

#[cfg(test)]
pub(crate) fn handicap_decks_for_seed(
    seed: u32,
    seat: PlayerId,
    handicap: &Handicap,
) -> (Vec<String>, Vec<String>) {
    handicap_decks_for_seed_from(seed, seat, handicap, &HANDICAP_POOL)
}

pub(crate) fn handicap_decks_for_seed_from(
    seed: u32,
    seat: PlayerId,
    handicap: &Handicap,
    pool: &[String],
) -> (Vec<String>, Vec<String>) {
    let mut shuffled = Rng::new(&format!("jackioh-fuzz-handicap-decks-{seed}"), 0)
        .shuffle(pool)
        .into_iter();
    let big_size = usize::try_from(handicap.deck_size).unwrap_or(0);
    let small_size = usize::try_from(DECK_SIZE).unwrap_or(0);
    let big = deal_deck(&mut shuffled, big_size);
    let small = deal_deck(&mut shuffled, small_size);
    match seat {
        PlayerId::P1 => (big, small),
        PlayerId::P2 => (small, big),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use jackioh_engine::{GameOverReason, GameResult, Winner};

    /// A pattern out of `scripts/failures.py`, read live (`NAME = re.compile(r"…")` on one line), so a pin
    /// that names it fails when the constant is renamed or stops being one raw pattern.
    pub(crate) fn failures_py_pattern(name: &str) -> regex::Regex {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let triage = fs::read_to_string(root.join("scripts/failures.py")).expect("scripts/failures.py reads");
        let line = triage
            .lines()
            .find(|line| line.starts_with(&format!("{name} = ")))
            .unwrap_or_else(|| panic!("{name} is in scripts/failures.py"));
        let pattern = line
            .strip_prefix(&format!("{name} = re.compile(r\""))
            .and_then(|rest| rest.strip_suffix("\")"))
            .unwrap_or_else(|| panic!("{name} in scripts/failures.py is one raw pattern"));
        regex::Regex::new(pattern)
            .unwrap_or_else(|error| panic!("{name} in scripts/failures.py compiles: {error}"))
    }

    mod fuzz_m4_gate {
        use super::fuzz_regression_corpus::sound;
        use super::fuzz_step_trace::empty_wave;
        use super::*;

        #[test]
        fn every_setup_checks_at_the_fuzz_s_strides_unless_told() {
            assert_eq!(
                Strides::FUZZ,
                Strides {
                    hidden: I6_GATE_STRIDE,
                    unlisted: I8_GATE_STRIDE,
                    listed: I14_GATE_STRIDE,
                    probes: PROBE_GATE_STRIDE,
                }
            );
            // What the tests that name it are promised.
            assert_eq!(
                Strides::EVERY_STATE,
                Strides {
                    hidden: 1,
                    unlisted: 1,
                    listed: I14_GATE_STRIDE,
                    probes: 1,
                }
            );
            let setups = [
                ("plain", GameSetup::plain(1)),
                ("gate", GameSetup::gate(1)),
                ("handicapped", GameSetup::handicapped(1)),
                ("radiant", GameSetup::radiant(1, 1)),
                ("pinned", GameSetup::pinned(1, false, StartKind::Plain, None)),
                (
                    "pinned handicapped",
                    GameSetup::pinned(1, true, StartKind::Plain, None),
                ),
                ("a corpus record's", sound(1).setup()),
            ];
            for (name, setup) in setups {
                assert_eq!(setup.strides, Strides::FUZZ, "{name}");
            }
        }

        #[test]
        fn a_wave_s_summary_prints_the_strides_it_was_checked_at() {
            for strides in [Strides::FUZZ, Strides::EVERY_STATE] {
                let summary = Wave {
                    strides,
                    ..empty_wave(1)
                }
                .summary();
                let Strides {
                    hidden,
                    unlisted,
                    listed,
                    probes,
                } = strides;
                let line = format!(
                    "I6 every {hidden} state(s), I8 every {unlisted} state(s), I14 every {listed} state(s), probes every {probes} state(s)"
                );
                assert!(summary.contains(&line), "{summary}");
            }
        }

        #[test]
        fn draws_both_decks_from_the_seed_alone() {
            let deck_size = usize::try_from(DECK_SIZE).unwrap_or(0);
            assert!(FUZZ_POOL.len() >= deck_size * 2);
            for seed in [1, 500, 1000] {
                let (p1, p2) = decks_for_seed(seed);
                assert_eq!(
                    decks_for_seed(seed),
                    (p1.clone(), p2.clone()),
                    "seed {seed} must redraw identically"
                );
                assert_eq!(p1.len(), deck_size);
                assert_eq!(p2.len(), deck_size);
                // §2.6 L3: no duplicate ids in a deck; one shuffle keeps the pair disjoint too.
                let distinct: IndexSet<&String> = p1.iter().chain(p2.iter()).collect();
                assert_eq!(distinct.len(), deck_size * 2);
                for id in p1.iter().chain(p2.iter()) {
                    assert!(FUZZ_POOL.contains(id), "{id}");
                }
            }
            assert_ne!(decks_for_seed(1), decks_for_seed(2));
        }

        /// BUILD M12 gate (R1857000, R1420): held sets are previewed and fuzzed (#2204, R1846001).
        #[test]
        fn r1857000_the_fuzz_tool_previews_every_held_set() {
            register_all();
            let held = |id: &String| !set_ships(CATALOG[id.as_str()].set);
            let legal_held: Vec<&String> = CATALOG
                .iter()
                .filter(|(id, def)| {
                    !set_ships(def.set)
                        && !def.is_token()
                        && !made_by_a_rule(def)
                        && dealt_to_decks(def.set)
                        && !EXCLUDED_IDS.contains(id.as_str())
                })
                .map(|(id, _)| id)
                .collect();
            assert!(legal_held.iter().all(|id| FUZZ_POOL.contains(*id)));
            assert!(!SHIPPED_FUZZ_POOL.iter().any(held));
            if let Some(seed) = (1..=SWEEP_SEEDS).find(|seed| {
                let (p1, p2) = decks_for_seed(*seed);
                p1.iter().chain(p2.iter()).any(held)
            }) {
                assert_eq!(
                    fuzz_seed(seed, &Forcing::default())
                        .err()
                        .map(|failure| failure.message),
                    None
                );
            }
            let held_set = jackioh_engine::wire::CATALOG_SETS
                .iter()
                .copied()
                .find(|set| !set_ships(*set));
            let set = held_set.unwrap_or(jackioh_engine::SINGLE_PLAYER_SETS[0]);
            let face = json!({ "attack": 1, "health": 1, "keywords": [], "text": "" });
            let def: jackioh_engine::CardDef = jackioh_engine::testkit::json_as(json!({
                "id": HELD_FIXTURE, "index": HELD_FIXTURE, "name": "Held (fuzz fixture)", "set": set,
                "type": "Unit", "tags": [], "rarity": "Common", "token": false, "cost": 1,
                "base": face, "radiant": face,
            }));
            let mut catalog = (*CATALOG).clone();
            catalog.insert(HELD_FIXTURE.to_string(), def);
            jackioh_engine::testkit::register_catalog_as(catalog, jackioh_cards::catalog_version());
            let _single_player = held_set
                .is_none()
                .then(|| jackioh_engine::testkit::preview::preview_sets(&[set]));
            let (mut p1, mut p2) = decks_for_seed(1);
            p1[0] = HELD_FIXTURE.to_string();
            p2[0] = HELD_FIXTURE.to_string();
            let failure = fuzz_deal(1, (p1, p2)).err().map(|failure| failure.message);
            jackioh_engine::testkit::clear_overrides();
            assert_eq!(failure, None);
        }

        /// R1857000: the fixture held card the preview test deals.
        const HELD_FIXTURE: &str = "fuzz-held";

        /// BUILD M13's foundation gate (R2194000): Training Grounds ships (#2204), so both pools deal it.
        #[test]
        fn r2194000_the_fuzz_pool_and_the_golden_pool_hold_the_shipped_training_grounds_set() {
            register_all();
            let training_grounds =
                |id: &String| CATALOG[id.as_str()].set == jackioh_engine::SetName::TrainingGrounds;
            assert!(
                set_ships(jackioh_engine::SetName::TrainingGrounds),
                "shipped by its release, #2204"
            );
            assert!(FUZZ_POOL.iter().any(training_grounds));
            assert!(SHIPPED_FUZZ_POOL.iter().any(training_grounds));
        }

        #[test]
        fn seeds_widens_the_wave_past_the_gate_as_the_daily_run_asks() {
            // super.yml plays each quarter of its 12,500 seeds as `--from <q> --seeds 3125` (#659).
            assert_eq!(wave_size(Some(2500)), 2500);
            assert_eq!(wave_size(Some(WAVE_SEEDS)), WAVE_SEEDS);
            assert_eq!(wave_size(Some(1)), 1);
            assert_eq!(wave_size(Some(0)), SWEEP_SEEDS);
            assert_eq!(wave_size(None), SWEEP_SEEDS);
        }

        #[test]
        fn a_wave_of_at_least_the_gates_seeds_reports_as_the_full_gate() {
            let wave = |ran| Wave {
                handicapped: false,
                jlards: false,
                from: 5001,
                ran,
                failures: Vec::new(),
                reasons: IndexMap::new(),
                actions_total: 0,
                actions_max: 0,
                turn_max: 0,
                heaviest: Heaviest::default(),
                elapsed_ms: 0.0,
                checkpoint_paused: 0,
                checkpoint_mid: 0,
                checkpoint_max_ms: 0,
                starts: IndexMap::new(),
                endings: 0,
                formats: IndexMap::new(),
                forcing: Forcing::default(),
                coverage: Coverage::default(),
                not_run: Vec::new(),
                strides: Strides::FUZZ,
            };
            assert!(wave(2500).summary().starts_with("[M4 fuzz] FULL GATE\n"));
            assert!(wave(WAVE_SEEDS).summary().starts_with("[M4 fuzz] FULL GATE\n"));
            assert!(wave(200).summary().starts_with("[M4 fuzz] SHORT WAVE"));
        }

        #[test]
        fn a_handicapped_wave_reports_under_its_own_name_and_command() {
            let wave = |ran| Wave {
                handicapped: true,
                jlards: false,
                from: 1,
                ran,
                failures: Vec::new(),
                reasons: IndexMap::new(),
                actions_total: 0,
                actions_max: 0,
                turn_max: 0,
                heaviest: Heaviest::default(),
                elapsed_ms: 0.0,
                checkpoint_paused: 0,
                checkpoint_mid: 0,
                checkpoint_max_ms: 0,
                starts: IndexMap::new(),
                endings: 0,
                formats: IndexMap::new(),
                forcing: Forcing::default(),
                coverage: Coverage::default(),
                not_run: Vec::new(),
                strides: Strides::FUZZ,
            };
            assert!(
                wave(WAVE_SEEDS)
                    .summary()
                    .starts_with("[fuzz-handicap] FULL HANDICAP WAVE\n")
            );
            let short = wave(200).summary();
            assert!(
                short.starts_with("[fuzz-handicap] SHORT WAVE (the handicapped wave is"),
                "{short}"
            );
            assert!(short.contains("cargo jackioh fuzz --handicap)"), "{short}");
        }

        #[test]
        fn jlards_summary_names_the_jlards_wave() {
            let wave = |ran| Wave {
                handicapped: false,
                jlards: true,
                from: 1,
                ran,
                failures: Vec::new(),
                reasons: IndexMap::new(),
                actions_total: 0,
                actions_max: 0,
                turn_max: 0,
                heaviest: Heaviest::default(),
                elapsed_ms: 0.0,
                checkpoint_paused: 0,
                checkpoint_mid: 0,
                checkpoint_max_ms: 0,
                starts: IndexMap::new(),
                endings: 0,
                formats: IndexMap::new(),
                forcing: Forcing::default(),
                coverage: Coverage::default(),
                not_run: Vec::new(),
                strides: Strides::FUZZ,
            };
            assert!(
                wave(WAVE_SEEDS)
                    .summary()
                    .starts_with("[fuzz-jlards] FULL JLARDS WAVE\n")
            );
            let short = wave(200).summary();
            assert!(
                short.starts_with("[fuzz-jlards] SHORT WAVE (the Jlards wave is"),
                "{short}"
            );
            assert!(short.contains("cargo jackioh fuzz --jlards)"), "{short}");
            assert!(!short.contains("M4 fuzz"), "{short}");
        }

        #[test]
        fn jlards_report_header_says_fuzz_jlards() {
            let failure = Failure {
                seed: 12,
                rotation: None,
                start: StartKind::Jlards,
                endings: false,
                stage: FailureStage::Invariant,
                signature: signature_of(FailureStage::Invariant, "I21 planted"),
                message: "I21 planted".into(),
                decks: Box::new((Vec::new(), Vec::new())),
                forced: Vec::new(),
                radiant: 0,
                turn: 2,
                actions: 7,
                trace: None,
            };
            let text = report(std::slice::from_ref(&failure), 1, 0.0);
            assert!(
                text.lines()
                    .next()
                    .is_some_and(|header| header.starts_with("fuzz-jlards:")),
                "{text}"
            );
            let header = failures_py_pattern("FUZZ_HEADER");
            let first = text.lines().next().expect("a header line");
            assert!(
                header.is_match(first),
                "FUZZ_HEADER rejects the Jlards header: {first}"
            );
        }

        #[test]
        #[ignore = "daily: 20 seeds; a_seed_played_alone_starts_from_the_start_it_draws_in_its_wave plays three through the same wave per pull request"]
        fn plays_the_seeded_games_to_a_result_and_replays_each_to_the_same_hash_short_wave() {
            let ran = wave_size(None);
            let wave = play_wave_at(Strides::EVERY_STATE, first_seed(None), ran, &Forcing::default());
            assert_eq!(wave.strides, Strides::EVERY_STATE);
            print!("{}", wave.summary());
            let detail = if wave.failures.is_empty() {
                String::new()
            } else {
                report(&wave.failures, ran, wave.elapsed_ms)
            };
            assert_eq!(wave.failures.len(), 0, "{detail}");
            for measure in MEASURES {
                let list = wave.heaviest.list(measure);
                assert_eq!(
                    list.len(),
                    HEAVIEST_SHOWN.min(ran as usize),
                    "{}",
                    measure.as_str()
                );
                let seeds: IndexSet<u32> = list.iter().map(|heavy| heavy.seed).collect();
                assert_eq!(
                    seeds.len(),
                    list.len(),
                    "{}: a game listed twice",
                    measure.as_str()
                );
            }
        }

        #[test]
        fn a_failure_signature_blanks_what_varies_between_seeds_and_keeps_spec_and_ruling_references() {
            assert_eq!(
                signature_of(
                    FailureStage::Play,
                    "legalActions offered \"play\" but reduce refused it: c12 core-043 a798906b R81 §9.3 needs 3"
                ),
                "[play] legalActions offered \"…\" but reduce refused it: <inst> <card> <hash> R81 §9.3 needs N"
            );
            assert_eq!(
                signature_of(FailureStage::Replay, "  turn 12/60, R2x and c3a  "),
                "[replay] turn N/N, RNx and cNa"
            );
            assert_eq!(
                origin_of(Some("crates/engine/src/zones.rs:10:5")),
                " [at crates/engine/src/zones.rs:10:5]"
            );
            assert_eq!(origin_of(Some("crates/tools/src/fuzz.rs:10:5")), "");
            assert_eq!(origin_of(None), "");
        }

        /// A token's id holds letters where a card's holds digits (`core-t-rush`).
        #[test]
        fn a_failure_signature_blanks_a_tokens_id_whole() {
            assert_eq!(
                signature_of(
                    FailureStage::Play,
                    "core-t-rush and core-t-sheep were dealt twice"
                ),
                "[play] <card> and <card> were dealt twice"
            );
        }

        #[test]
        fn a_stall_failure_is_a_named_failure_with_a_stable_signature() {
            let forcing = Forcing::default();
            let first = stall_failure(&GameSetup::gate(812), &forcing);
            let again = stall_failure(&GameSetup::gate(812), &forcing);
            assert_eq!(first.stage, FailureStage::Stall);
            assert_eq!(first.stage.as_str(), "stall");
            assert_eq!(first.seed, 812);
            assert_eq!(first.turn, -1);
            assert_eq!(first.actions, -1);
            assert!(first.trace.is_none());
            assert!(first.message.contains("812"), "{}", first.message);
            assert!(
                first.message.contains("SEED_STALL_BOUND_SECS"),
                "{}",
                first.message
            );
            assert_eq!(first.signature, again.signature);
            assert!(first.signature.starts_with("[stall] "), "{}", first.signature);
            assert!(
                !first.signature.chars().any(|c| c.is_ascii_digit()),
                "{}",
                first.signature
            );
        }

        #[test]
        fn not_run_line_is_one_line_naming_the_seeds() {
            assert_eq!(
                not_run_line(&[1, 3]),
                "  not run (the wave stopped at a stall): 2 seed(s): 1, 3\n"
            );
            assert_eq!(
                not_run_line(&[7]),
                "  not run (the wave stopped at a stall): 1 seed(s): 7\n"
            );
            let line = not_run_line(&[4, 5, 6]);
            assert_eq!(line.matches('\n').count(), 1, "{line:?}");
            assert!(line.ends_with('\n'), "{line:?}");
        }

        #[test]
        fn r679_a_glitch_that_voids_the_match_is_a_real_ending() {
            register_all();
            let _preview = preview_every_set();
            let decks = decks_for_seed(1);
            let mut state = create_game(&CreateGameOptions {
                seed: "jackioh-fuzz-1".to_string(),
                decks: decks.clone(),
                ..CreateGameOptions::default()
            });
            state.result = Some(GameResult {
                winner: Winner::Draw,
                reason: GameOverReason::Voided,
            });
            state.phase = Phase::Over;
            let run = GameRun {
                state,
                log: Vec::new(),
                decks,
                heaviest: Heaviest::default(),
                paused: Vec::new(),
                played: IndexSet::new(),
                radiant: IndexSet::new(),
                forecast_judged: 0,
            };
            assert_eq!(
                check_termination(&GameSetup::plain(1), &run)
                    .err()
                    .map(|failure| failure.message),
                None
            );
        }

        #[test]
        fn r1843002_a_flight_is_a_real_ending() {
            register_all();
            let _preview = preview_every_set();
            let decks = decks_for_seed(1);
            for reason in [GameOverReason::Fled, GameOverReason::FledDecisive] {
                let mut state = create_game(&CreateGameOptions {
                    seed: "jackioh-fuzz-1".to_string(),
                    decks: decks.clone(),
                    ..CreateGameOptions::default()
                });
                state.result = Some(GameResult {
                    winner: Winner::P1,
                    reason,
                });
                state.phase = Phase::Over;
                let run = GameRun {
                    state,
                    log: Vec::new(),
                    decks: decks.clone(),
                    heaviest: Heaviest::default(),
                    paused: Vec::new(),
                    played: IndexSet::new(),
                    radiant: IndexSet::new(),
                    forecast_judged: 0,
                };
                assert_eq!(
                    check_termination(&GameSetup::plain(1), &run)
                        .err()
                        .map(|failure| failure.message),
                    None,
                    "{}",
                    reason.as_str()
                );
            }
        }
    }

    mod state_diff_tests {
        use super::*;

        #[test]
        fn state_diff_names_exactly_the_fields_that_differ() {
            let live = json!({
                "turn": 3,
                "generators": {"card-a": "root-a", "card-b": "root-b"},
                "opening": null,
            });
            let other = json!({
                "turn": 4,
                "generators": {"card-a": "root-changed", "card-c": "root-c"},
                "opening": null,
            });
            assert_eq!(
                state_diff(&live, &other),
                [
                    "generators differs (first at card-a)".to_string(),
                    "turn differs".to_string(),
                ]
            );
            assert!(state_diff(&live, &live.clone()).is_empty());
        }

        #[test]
        fn state_diff_names_the_first_applied_entry_that_differs() {
            let live = json!({ "applied": [{"nonce": "n1"}, {"nonce": "n2"}] });
            let changed = json!({ "applied": [{"nonce": "n1"}, {"nonce": "n2", "events": [1]}] });
            assert_eq!(
                state_diff(&live, &changed),
                ["applied differs (first at n2)".to_string()]
            );
            let anonymous = json!({ "applied": [1, 2] });
            let anonymous_changed = json!({ "applied": [1, 3] });
            assert_eq!(
                state_diff(&anonymous, &anonymous_changed),
                ["applied differs (first at #1)".to_string()]
            );
            let prefix = json!({ "applied": [{"nonce": "n1"}] });
            assert_eq!(
                state_diff(&live, &prefix),
                ["applied differs (first at #1)".to_string()]
            );
            let not_a_log = json!({ "applied": {"nonce": "n1"} });
            assert_eq!(state_diff(&live, &not_a_log), ["applied differs".to_string()]);
        }
    }

    mod fuzz_serial_restart {
        use std::cell::Cell;
        use std::sync::OnceLock;

        use super::*;

        #[test]
        fn checkpoint_step_prefers_a_paused_step_and_is_deterministic() {
            let stream = "jackioh-fuzz-checkpoint-1";
            let paused = vec![3, 7, 11];
            let first = checkpoint_step(stream, &paused, 20);
            assert_eq!(first, checkpoint_step(stream, &paused, 20));
            assert!(first.1, "{first:?}");
            assert!(paused.contains(&first.0), "{first:?}");
            assert_eq!(checkpoint_step(stream, &[], 20), (10, false));
            assert_eq!(checkpoint_step(stream, &[], 21), (10, false));
            assert_eq!(checkpoint_step(stream, &[], 0), (0, false));
        }

        fn lossy(state: &GameState) -> Result<GameState, String> {
            let mut restored = round_trip(state)?;
            restored.players[PlayerId::P1].hero.health += 1;
            Ok(restored)
        }

        /// Gate seed 1's game, played once in whichever test asks first; each caller gets its own copy
        /// (#8958). The preview is the filling thread's, so the game is the same whoever fills it.
        fn seed_one() -> GameRun {
            static RUN: OnceLock<GameRun> = OnceLock::new();
            RUN.get_or_init(|| {
                let _preview = preview_every_set();
                play_game(&GameSetup::gate(1), decks_for_seed(1), reduce)
                    .unwrap_or_else(|failure| panic!("{}", failure.message))
            })
            .clone()
        }

        fn replay_and_restart(
            run: &GameRun,
            continue_with: Reducer,
        ) -> Result<CheckpointReport, FuzzFailure> {
            let setup = GameSetup::gate(1);
            let options = setup.create_options(run.decks.clone());
            check_replay_and_restart(&setup, &options, run, continue_with)
        }

        fn seed_one_checkpoint(
            run: &GameRun,
            log: &[Action],
            live: &GameState,
        ) -> Result<CheckpointReport, FuzzFailure> {
            check_serial_restart(&GameSetup::gate(1), &run.decks, log, live, &run.paused, None)
        }

        #[test]
        fn a_planted_lossy_round_trip_fails_verification() {
            register_all();
            let _preview = preview_every_set();
            let begun = begin_game(&create_game(&CreateGameOptions {
                seed: "jackioh-fuzz-1".to_string(),
                decks: decks_for_seed(1),
                ..CreateGameOptions::default()
            }));
            let restored = verify_round_trip(&begun.state, hash_state, round_trip)
                .expect("the honest state round-trips");
            assert_eq!(hash_state(&restored), hash_state(&begun.state));
            let error = verify_round_trip(&begun.state, hash_state, lossy)
                .expect_err("one health point lost in the round trip must fail it");
            assert!(error.contains("the round trip changed the state"), "{error}");
        }

        fn lossy_without_generators(state: &GameState) -> Result<GameState, String> {
            let mut restored = round_trip(state)?;
            restored.generators.clear();
            Ok(restored)
        }

        fn lossy_without_applied(state: &GameState) -> Result<GameState, String> {
            let mut restored = round_trip(state)?;
            restored.applied.clear();
            Ok(restored)
        }

        #[test]
        fn a_lossy_round_trip_that_drops_generators_fails_naming_generators() {
            let _preview = preview_every_set();
            let run = seed_one();
            assert!(
                !run.state.generators.is_empty(),
                "seed 1 must create a card, or this plants nothing"
            );
            let restored = lossy_without_generators(&run.state).expect("the planted restore builds");
            assert_eq!(
                hash_state(&restored),
                hash_state(&run.state),
                "today's hash is blind to a dropped generators record"
            );
            let error = verify_round_trip(&run.state, hash_state, lossy_without_generators)
                .expect_err("a round trip that drops generators must fail it");
            assert!(error.contains("the round trip changed the state"), "{error}");
            assert!(error.contains("generators"), "{error}");
        }

        #[test]
        fn a_lossy_round_trip_that_empties_applied_fails_naming_applied() {
            let _preview = preview_every_set();
            let run = seed_one();
            assert!(
                !run.state.applied.is_empty(),
                "seed 1 must apply an action, or this plants nothing"
            );
            let restored = lossy_without_applied(&run.state).expect("the planted restore builds");
            assert_eq!(
                hash_state(&restored),
                hash_state(&run.state),
                "today's hash is blind to an emptied applied record"
            );
            let error = verify_round_trip(&run.state, hash_state, lossy_without_applied)
                .expect_err("a round trip that empties applied must fail it");
            assert!(error.contains("the round trip changed the state"), "{error}");
            assert!(error.contains("applied"), "{error}");
        }

        #[test]
        fn a_replay_that_loses_generators_fails_naming_generators() {
            let _preview = preview_every_set();
            let mut run = seed_one();
            assert!(
                !run.state.generators.is_empty(),
                "seed 1 must create a card, or this plants nothing"
            );
            run.state.generators.clear();
            let Err(failure) = replay_and_restart(&run, reduce) else {
                panic!("a replay that loses the generators record must fail");
            };
            assert_eq!(failure.stage, FailureStage::Replay, "{}", failure.message);
            assert!(failure.message.contains("generators"), "{}", failure.message);
        }

        #[test]
        fn a_replay_that_empties_applied_fails_naming_applied() {
            let _preview = preview_every_set();
            let mut run = seed_one();
            run.state.applied.clear();
            let Err(failure) = replay_and_restart(&run, reduce) else {
                panic!("a replay that empties the applied record must fail");
            };
            assert_eq!(failure.stage, FailureStage::Replay, "{}", failure.message);
            assert!(failure.message.contains("applied"), "{}", failure.message);
        }

        #[test]
        fn a_restored_game_that_misses_the_live_hash_fails_in_the_checkpoint_stage() {
            let _preview = preview_every_set();
            let run = seed_one();
            let mut live = run.state.clone();
            live.players[PlayerId::P1].hero.health += 1;
            let Err(failure) = seed_one_checkpoint(&run, &run.log, &live) else {
                panic!("a live state the restored game never reaches must fail the checkpoint");
            };
            assert_eq!(failure.stage, FailureStage::Checkpoint, "{}", failure.message);
            assert!(
                failure.message.contains("the restored game diverged"),
                "{}",
                failure.message
            );
        }

        #[test]
        fn a_checkpoint_continuation_that_loses_generators_fails_naming_generators() {
            let _preview = preview_every_set();
            let run = seed_one();
            assert!(
                !run.state.generators.is_empty(),
                "seed 1 must create a card, or this plants nothing"
            );
            let mut live = run.state.clone();
            live.generators.clear();
            let Err(failure) = seed_one_checkpoint(&run, &run.log, &live) else {
                panic!("a checkpoint that loses the generators record must fail");
            };
            assert_eq!(failure.stage, FailureStage::Checkpoint, "{}", failure.message);
            assert!(failure.message.contains("generators"), "{}", failure.message);
        }

        #[test]
        fn a_checkpoint_continuation_that_loses_applied_fails_naming_applied() {
            let _preview = preview_every_set();
            let run = seed_one();
            let mut live = run.state.clone();
            live.applied.clear();
            let Err(failure) = seed_one_checkpoint(&run, &run.log, &live) else {
                panic!("a checkpoint that loses the applied record must fail");
            };
            assert_eq!(failure.stage, FailureStage::Checkpoint, "{}", failure.message);
            assert!(failure.message.contains("applied"), "{}", failure.message);
        }

        #[test]
        fn a_continuation_the_restored_game_refuses_fails_in_the_checkpoint_stage() {
            let _preview = preview_every_set();
            let run = seed_one();
            let mut log = run.log.clone();
            let mut after = log.last().cloned().expect("seed 1 played an action");
            after.nonce = "planted-after-the-ending".to_string();
            log.push(after);
            let Err(failure) = seed_one_checkpoint(&run, &log, &run.state) else {
                panic!("an action after the ending must fail the checkpoint");
            };
            assert_eq!(failure.stage, FailureStage::Checkpoint, "{}", failure.message);
            assert!(
                failure.message.contains("continuation refused"),
                "{}",
                failure.message
            );
            assert!(
                failure.message.contains("the game is over"),
                "{}",
                failure.message
            );
        }

        const PLANTED_CONTINUATION_MS: u64 = 300;

        thread_local! {
            static PLANTED_SLEPT: Cell<bool> = const { Cell::new(false) };
        }

        fn slow_continuation(state: &GameState, action: &Action) -> ReduceResult {
            if !PLANTED_SLEPT.with(|slept| slept.replace(true)) {
                std::thread::sleep(std::time::Duration::from_millis(PLANTED_CONTINUATION_MS));
            }
            reduce(state, action)
        }

        /// One planted slow continuation passes, and the report carries the round trip's cost.
        #[test]
        fn the_checkpoint_clock_times_the_round_trip_and_not_the_continuation() {
            let _preview = preview_every_set();
            let run = seed_one();
            let setup = GameSetup::gate(1);
            let (step, _) = checkpoint_step(&setup.stream("checkpoint-"), &run.paused, run.log.len());
            assert!(
                step < run.log.len(),
                "seed 1's checkpoint at {step} of {} leaves nothing to continue",
                run.log.len()
            );
            PLANTED_SLEPT.with(|slept| slept.set(false));
            let report = check_serial_restart_with(
                &setup,
                &run.decks,
                &run.log,
                &run.state,
                &run.paused,
                None,
                slow_continuation,
            )
            .unwrap_or_else(|failure| panic!("{}", failure.message));
            assert!(
                PLANTED_SLEPT.with(Cell::get),
                "the continuation went through the planted reducer"
            );
            assert!(
                report.ms < u128::from(PLANTED_CONTINUATION_MS),
                "the checkpoint's clock counted the continuation: {}ms",
                report.ms
            );
        }

        #[test]
        fn the_replay_check_hands_over_the_state_a_fresh_fold_of_the_prefix_reaches() {
            let _preview = preview_every_set();
            let run = seed_one();
            let setup = GameSetup::gate(1);
            let from = check_replay(&setup, &run).unwrap_or_else(|failure| panic!("{}", failure.message));
            let drawn = checkpoint_step(&setup.stream("checkpoint-"), &run.paused, run.log.len());
            assert_eq!((from.step, from.paused), drawn);
            let fresh = fold(&setup.fold_args(run.decks.clone(), run.log[..from.step].to_vec()));
            // Whole, not by hash, which skips `applied` and `generators`.
            assert!(
                from.state == fresh.state,
                "{}",
                join_state_diff(&fresh.state, &from.state)
            );
        }

        #[test]
        fn the_two_part_fold_matches_the_engines_fold() {
            let _preview = preview_every_set();
            let run = seed_one();
            let setup = GameSetup::gate(1);
            let (step, _) = checkpoint_step(&setup.stream("checkpoint-"), &run.paused, run.log.len());
            assert!(step > 0 && step < run.log.len(), "seed 1's checkpoint at {step}");
            let agrees = |log: &[Action], steps: &[usize]| {
                let args = setup.fold_args(run.decks.clone(), log.to_vec());
                let whole = fold(&args);
                for &step in steps {
                    let prefix = fold(&FoldArgs {
                        log: log[..step].to_vec(),
                        ..args.clone()
                    });
                    let two = fold_tail(&prefix.state, &log[step..], prefix.errors, reduce);
                    assert_eq!(two.errors, whole.errors, "split at {step}");
                    assert!(two.state == whole.state, "split at {step}");
                }
                whole.errors
            };
            assert!(agrees(&run.log, &[0, step, run.log.len()]).is_empty());

            // One refused action either side of the split: an answer to no prompt first, a fresh nonce after
            // the ending.
            let mut log = run.log.clone();
            let mut late = log.last().cloned().expect("seed 1 played an action");
            late.nonce = "planted-late".to_string();
            log.push(late.clone());
            let mut early = late;
            early.nonce = "planted-early".to_string();
            early.player_id = PlayerId::P1;
            early.body = ActionBody::Answer {
                choice_id: "planted-no-such-prompt".to_string(),
                selection: Vec::new(),
            };
            log.insert(0, early);
            let errors = agrees(&log, &[0, step + 1, log.len()]);
            let nonces: Vec<&str> = errors.iter().map(|error| error.nonce.as_str()).collect();
            assert_eq!(nonces, ["planted-early", "planted-late"]);
        }

        /// The handed state is used as it is: the prefix is not folded a second time.
        #[test]
        fn the_restart_check_starts_from_the_state_it_is_handed() {
            let _preview = preview_every_set();
            let run = seed_one();
            let setup = GameSetup::gate(1);
            let restart = |from: CheckpointStart<GameState>| {
                check_serial_restart(&setup, &run.decks, &run.log, &run.state, &run.paused, Some(from))
            };
            let handed =
                || check_replay(&setup, &run).unwrap_or_else(|failure| panic!("{}", failure.message));
            restart(handed()).unwrap_or_else(|failure| panic!("{}", failure.message));
            let mut tampered = handed();
            // Play never rewrites the seed; a health point it can erase (#9332).
            tampered.state.seed.push_str("-tampered");
            let Err(failure) = restart(tampered) else {
                panic!("a restart from a tampered state must fail");
            };
            assert_eq!(failure.stage, FailureStage::Checkpoint, "{}", failure.message);
        }

        thread_local! {
            static CONTINUED: Cell<usize> = const { Cell::new(0) };
        }

        fn counted_continuation(state: &GameState, action: &Action) -> ReduceResult {
            CONTINUED.with(|count| count.set(count.get() + 1));
            reduce(state, action)
        }

        /// Fails only the pass that runs first.
        fn refuses_once(state: &GameState, action: &Action) -> ReduceResult {
            if CONTINUED.with(|count| count.replace(count.get() + 1)) == 0 {
                return ReduceResult {
                    state: state.clone(),
                    events: Vec::new(),
                    error: Some("planted refusal".to_string()),
                };
            }
            reduce(state, action)
        }

        #[test]
        fn a_passing_seed_applies_each_action_after_the_checkpoint_once() {
            let _preview = preview_every_set();
            let run = seed_one();
            let stream = GameSetup::gate(1).stream("checkpoint-");
            let (step, _) = checkpoint_step(&stream, &run.paused, run.log.len());
            CONTINUED.with(|count| count.set(0));
            replay_and_restart(&run, counted_continuation)
                .unwrap_or_else(|failure| panic!("{}", failure.message));
            assert!(
                step < run.log.len(),
                "seed 1's checkpoint at {step} leaves no tail"
            );
            assert_eq!(CONTINUED.with(Cell::get), run.log.len() - step);
        }

        #[test]
        fn the_replay_check_leaves_the_tail_to_the_restart() {
            let _preview = preview_every_set();
            let mut run = seed_one();
            let mut after = run.log.last().cloned().expect("seed 1 played an action");
            after.nonce = "planted-after-the-ending".to_string();
            run.log.push(after);
            let setup = GameSetup::gate(1);
            let from = check_replay(&setup, &run).unwrap_or_else(|failure| panic!("{}", failure.message));
            let drawn = checkpoint_step(&setup.stream("checkpoint-"), &run.paused, run.log.len());
            assert_eq!((from.step, from.paused), drawn);
            let Err(failure) = replay_and_restart(&run, reduce) else {
                panic!("an action after the ending must fail the seed");
            };
            assert_eq!(failure.stage, FailureStage::Replay, "{}", failure.message);
            assert!(
                failure
                    .message
                    .starts_with("replaying the log rejected 1 action(s)"),
                "{}",
                failure.message
            );
        }

        #[test]
        fn a_refusal_before_the_checkpoint_counts_the_whole_logs_refusals() {
            let _preview = preview_every_set();
            let mut run = seed_one();
            let mut late = run.log.last().cloned().expect("seed 1 played an action");
            late.nonce = "planted-late".to_string();
            let mut early = late.clone();
            early.nonce = "planted-early".to_string();
            early.player_id = PlayerId::P1;
            early.body = ActionBody::Answer {
                choice_id: "planted-no-such-prompt".to_string(),
                selection: Vec::new(),
            };
            run.log.insert(0, early);
            run.log.push(late);
            let Err(failure) = check_replay(&GameSetup::gate(1), &run) else {
                panic!("a refusal before the checkpoint must fail the replay check");
            };
            assert_eq!(failure.stage, FailureStage::Replay, "{}", failure.message);
            assert!(
                failure
                    .message
                    .starts_with("replaying the log rejected 2 action(s); first at nonce \"planted-early\""),
                "{}",
                failure.message
            );
        }

        #[test]
        fn a_mismatch_that_fails_without_the_restore_too_is_reported_in_the_replay_stage() {
            let _preview = preview_every_set();
            let mut run = seed_one();
            run.state.players[PlayerId::P1].hero.health += 1;
            let Err(failure) = replay_and_restart(&run, reduce) else {
                panic!("a live state the log never reaches must fail the seed");
            };
            assert_eq!(failure.stage, FailureStage::Replay, "{}", failure.message);
            assert!(failure.message.starts_with("replay hash"), "{}", failure.message);
        }

        #[test]
        fn a_failure_only_the_restored_game_meets_stays_in_the_checkpoint_stage() {
            let _preview = preview_every_set();
            let run = seed_one();
            CONTINUED.with(|count| count.set(0));
            let Err(failure) = replay_and_restart(&run, refuses_once) else {
                panic!("a refusal in the restored game must fail the seed");
            };
            assert_eq!(failure.stage, FailureStage::Checkpoint, "{}", failure.message);
            assert!(failure.message.contains("planted refusal"), "{}", failure.message);
        }

        #[test]
        fn one_seed_crosses_its_checkpoint_and_reports_cost() {
            let passed =
                fuzz_deal(1, decks_for_seed(1)).unwrap_or_else(|failure| panic!("{}", failure.message));
            assert!(passed.checkpoint_ms <= CHECKPOINT_TIME_BOUND_MS);
            let _preview = preview_every_set();
            let run = seed_one();
            let report = seed_one_checkpoint(&run, &run.log, &run.state)
                .unwrap_or_else(|failure| panic!("{}", failure.message));
            assert_eq!(report.paused, !run.paused.is_empty());
            assert!(report.ms <= CHECKPOINT_TIME_BOUND_MS);
            let again = seed_one_checkpoint(&run, &run.log, &run.state)
                .unwrap_or_else(|failure| panic!("{}", failure.message));
            assert_eq!(again.paused, report.paused);
        }
    }

    /// #7583: I6 holds the AI's concealed copy to what each seat hides, on a fuzz state.
    mod fuzz_concealed_copy_stage {
        use super::*;
        use jackioh_engine::subsystems::scorer::HIDDEN_CARD_DEF_ID;
        use jackioh_engine::testkit::hold_concealed_copy_tamper;

        const PLANTED_SEEDS: u32 = 20;

        /// A copy that shows every hand card as printed: the rival's hand is no longer blurred.
        fn shows_every_hand(copy: &mut GameState) {
            for player in PLAYER_IDS {
                for card in &mut copy.players[player].hand {
                    card.def_id = "fuzz-shown".to_string();
                }
            }
        }

        /// A copy that blurs every hand card: the viewer's own hand is no longer readable.
        fn hides_every_hand(copy: &mut GameState) {
            for player in PLAYER_IDS {
                for card in &mut copy.players[player].hand {
                    card.def_id = HIDDEN_CARD_DEF_ID.to_string();
                }
            }
        }

        #[test]
        fn a_planted_concealed_copy_violation_fails_the_invariant_stage() {
            for (tamper, says) in [
                (
                    shows_every_hand as fn(&mut GameState),
                    "but the hidden set hides it",
                ),
                (hides_every_hand, "but the hidden set shows it"),
            ] {
                let _hold = hold_concealed_copy_tamper(tamper);
                let failure = (1..=PLANTED_SEEDS)
                    .find_map(|seed| fuzz_deal(seed, decks_for_seed(seed)).err())
                    .expect("a copy that misjudges the hands must fail one of the planted seeds");
                assert_eq!(failure.stage, FailureStage::Invariant, "{}", failure.message);
                assert!(
                    failure.message.starts_with("I6 concealed copy:"),
                    "{}",
                    failure.message
                );
                assert!(failure.message.contains(says), "{}", failure.message);
            }
        }
    }

    mod fuzz_growth_stage {
        use super::*;
        use jackioh_engine::config::FROZEN_FOREVER;
        use jackioh_engine::effects::SIDE_SNAPSHOT_KEY;
        use jackioh_engine::testkit::{
            CardScripts, GameEventType, Script, TriggerDef, clear_overrides, effects, json_as,
            register_catalog_as, register_scripts,
        };
        use jackioh_engine::{CardDef, Effect, Tuning};

        /// A fixture Unit that Buffs itself at the start of every turn, University's old mistake (R884000).
        const GROWER: &str = "fuzz-grower";
        const GROWER_FACTOR: i32 = 9;
        const PLANTED_SEEDS: u32 = 20;

        fn install_grower() {
            let grow = TriggerDef::new(
                "fuzz-grower-grow",
                &[GameEventType::TurnStarted],
                |ctx, _event| {
                    let Some(gain) = ctx.live_self().map(|me| GROWER_FACTOR * me.buffs.attack.max(1)) else {
                        return vec![];
                    };
                    vec![effects::buff(json_as(
                        json!({ "target": { "of": "self" }, "attack": gain, "health": gain }),
                    ))]
                },
            );
            install_planted(
                GROWER,
                "Can't attack\nAt the start of each turn: this gains nine times its Buffs (at least +9/+9).",
                grow,
            );
        }

        fn install_planted(id: &str, text: &str, trigger: TriggerDef) {
            register_all();
            let face = json!({ "attack": 1, "health": 1, "keywords": [{ "kind": "Can't attack" }],
                "text": text });
            let def: CardDef = json_as(json!({ "id": id, "index": id, "name": "Planted (fuzz fixture)",
                "set": "Core", "type": "Unit", "tags": [], "rarity": "Common", "token": false, "cost": 1,
                "base": face, "radiant": face }));
            let mut catalog = (*CATALOG).clone();
            catalog.insert(id.to_string(), def);
            register_catalog_as(catalog, jackioh_cards::catalog_version());
            let script = Script {
                triggers: vec![trigger],
                ..Script::default()
            };
            let mut scripts = jackioh_cards::scripts_of();
            scripts.insert(
                id.to_string(),
                CardScripts {
                    base: script.clone(),
                    radiant: script,
                },
            );
            register_scripts(scripts);
        }

        fn planted_decks(seed: u32) -> (Vec<String>, Vec<String>) {
            let (mut p1, mut p2) = decks_for_seed(seed);
            p1[0] = GROWER.to_string();
            p2[0] = GROWER.to_string();
            (p1, p2)
        }

        #[test]
        fn a_planted_card_that_buffs_itself_each_turn_fails_in_the_growth_stage_naming_seed_and_step() {
            install_grower();
            let failure = (1..=PLANTED_SEEDS)
                .find_map(|seed| fuzz_deal(seed, planted_decks(seed)).err())
                .expect("a card that grows without end must fail one of the planted seeds");
            clear_overrides();
            assert_eq!(failure.stage, FailureStage::Growth, "{}", failure.message);
            assert!(
                failure.message.contains(&format!("step {}", failure.actions)),
                "{}",
                failure.message
            );
            assert!(failure.message.contains(GROWER), "{}", failure.message);
            assert!(
                failure.message.contains("GROWTH_NUMBER_BOUND"),
                "{}",
                failure.message
            );
            let text = report(std::slice::from_ref(&failure), 1, 0.0);
            assert!(
                text.contains(&format!(
                    "example: seed {} (turn {}, {} actions)",
                    failure.seed, failure.turn, failure.actions
                )),
                "{text}"
            );
            assert!(text.contains("[growth]"), "{text}");
            let trace = failure.trace.as_ref().expect("a growth failure carries its step");
            assert_eq!(trace.label, format!("step {}", failure.actions));
            assert!(
                text.contains(&format!("events of step {}:", failure.actions)),
                "{text}"
            );
            assert!(text.contains("in all; by type: "), "{text}");
            let events = text.lines().filter(|line| line.starts_with("      {")).count();
            assert!(
                events > 0 && events <= TRACE_EVENTS_SHOWN,
                "{events} event lines in {text}"
            );
            assert_eq!(failure.signature, signature_of(failure.stage, &failure.message));
        }

        const DRAINER: &str = "fuzz-drainer";

        #[test]
        fn a_planted_step_that_breaks_an_invariant_prints_its_events_in_the_trace() {
            // p1's own turn start, whose `manaChanged` I9 reads; at p2's only I17 sees it.
            let drain = TriggerDef::new("fuzz-drainer-drain", &[GameEventType::TurnStarted], |_, event| {
                if !matches!(
                    event,
                    GameEvent::TurnStarted {
                        player: PlayerId::P1,
                        ..
                    }
                ) {
                    return Vec::new();
                }
                vec![Effect::new("fuzz-drain", |ctx| {
                    ctx.sink.state.players[PlayerId::P1].mana.current = -1;
                })]
            });
            install_planted(
                DRAINER,
                "Can't attack\nAt the start of p1's turn: drain mana.",
                drain,
            );
            // A seed whose I14 branch ends the turn first fails there, without the step's trace.
            let failure = (1..=PLANTED_SEEDS)
                .find_map(|seed| {
                    let (mut p1, mut p2) = decks_for_seed(seed);
                    p1[0] = DRAINER.to_string();
                    p2[0] = DRAINER.to_string();
                    let failure = fuzz_deal(seed, (p1, p2)).err()?;
                    (!failure.message.starts_with("I14 branch: ")).then_some(failure)
                })
                .expect("a card that writes mana below nothing must fail one of the planted seeds");
            clear_overrides();
            assert_eq!(failure.stage, FailureStage::Invariant, "{}", failure.message);
            assert!(
                failure.message.starts_with("I9 wrong mana"),
                "{}",
                failure.message
            );
            let trace = failure
                .trace
                .as_ref()
                .expect("an after-step failure carries its step");
            assert_eq!(trace.label, format!("step {}", failure.actions));
            let text = report(std::slice::from_ref(&failure), 1, 0.0);
            assert!(
                text.contains(&format!("  trace: step {}", failure.actions)),
                "{text}"
            );
            assert!(text.contains("\"type\":\"turnStarted\""), "{text}");
            assert!(
                text.contains(&format!("\"nonce\":\"fuzz-{}\"", failure.actions - 1)),
                "{text}"
            );
        }

        fn planted_handicap_decks(seed: u32) -> (Vec<String>, Vec<String>) {
            let SeedHandicap { seat, handicap, .. } = handicap_for_seed(seed);
            let (mut p1, mut p2) = handicap_decks_for_seed(seed, seat, &handicap);
            p1[0] = GROWER.to_string();
            p2[0] = GROWER.to_string();
            (p1, p2)
        }

        #[test]
        fn a_planted_grower_in_handicapped_decks_fails_in_the_growth_stage() {
            install_grower();
            let failure = (1..=PLANTED_SEEDS)
                .filter_map(|seed| fuzz_handicap_deal(seed, planted_handicap_decks(seed), reduce).err())
                .find(|failure| failure.message.contains(GROWER))
                .expect("a card that grows without end must fail one of the planted handicapped seeds");
            clear_overrides();
            assert_eq!(failure.stage, FailureStage::Growth, "{}", failure.message);
            assert!(
                failure.message.contains(&format!("step {}", failure.actions)),
                "{}",
                failure.message
            );
            assert!(
                failure.message.contains("GROWTH_NUMBER_BOUND"),
                "{}",
                failure.message
            );
            let decks = planted_handicap_decks(failure.seed);
            assert_eq!(&*failure.decks, &decks);
            let text = report(std::slice::from_ref(&failure), 1, 0.0);
            assert!(text.contains("[growth]"), "{text}");
            assert!(
                text.contains(&format!("seed {} p1 deck: {}", failure.seed, decks.0.join(", "))),
                "{text}"
            );
            assert!(
                text.contains(&format!("seed {} p2 deck: {}", failure.seed, decks.1.join(", "))),
                "{text}"
            );
        }

        #[test]
        fn weighs_an_action_by_its_events_the_largest_number_on_a_card_and_the_cards_in_play() {
            register_all();
            let _preview = preview_every_set();
            let begun = begin_game(&create_game(&CreateGameOptions {
                seed: "jackioh-fuzz-1".to_string(),
                decks: decks_for_seed(1),
                ..CreateGameOptions::default()
            }));
            let weights = weigh(&begun.events, &begun.state);
            assert_eq!(weights[0], i64::try_from(begun.events.len()).unwrap());
            assert!(weights[2] >= 2 * i64::from(DECK_SIZE), "{weights:?}");

            let mut state = begun.state.clone();
            let card = &mut state.players[PlayerId::P1].library[0];
            card.buffs.health = -700;
            assert_eq!(largest_number(None, card), 700);
            card.buffs.health = 0;
            card.memory
                .insert("activations".to_string(), json!({ "turn": 3, "count": 4100 }));
            assert_eq!(largest_number(None, card), 4100);
            card.memory.clear();
            // A card record on a memory (R3550007's side snapshot) counts no turn stamp.
            card.memory.insert(
                SIDE_SNAPSHOT_KEY.to_string(),
                json!({ "turn": 12, "side": { "units": [[{ "frozen": FROZEN_FOREVER, "summonedTurn": 9,
                    "brittle": [{ "count": 2, "since": 11 }], "buffs": { "attack": 1, "health": 30 } }]] } }),
            );
            assert_eq!(largest_number(None, card), 30);
            // Nor a launched Starship's launch order there (R1852005).
            card.memory.insert(
                SIDE_SNAPSHOT_KEY.to_string(),
                json!({ "turn": 12, "side": { "backrow": [{ "starship": { "launched": 2542, "pieces": [] },
                    "buffs": { "attack": 0, "health": 30 } }] } }),
            );
            assert_eq!(largest_number(None, card), 30);
            card.memory.clear();
            card.tuning = Some(Tuning {
                numbers: Some(IndexMap::from([("times".to_string(), 33_724)])),
                ..Tuning::default()
            });
            assert_eq!(largest_number(None, card), 33_724);
            assert_eq!(weigh(&[], &state)[1], 33_724);
        }

        /// R5344002: a cost number is read by how far it lies from the nearer of zero and a cost the card's
        /// own definitions print: C+ #31 Fusion Lab's (9999) override on a fused FvH #16.1 Travertine Stack,
        /// C+ #41 KY's Constant's (3) and S #112 Job Application's noted resume cost are no growth; the same
        /// numbers on a card printing no such cost are.
        #[test]
        fn r5344002_a_cost_number_is_read_as_a_price_from_the_card_s_printed_costs() {
            register_all();
            let _preview = preview_every_set();
            let begun = begin_game(&create_game(&CreateGameOptions {
                seed: "jackioh-fuzz-1".to_string(),
                decks: decks_for_seed(1),
                ..CreateGameOptions::default()
            }));
            let mut state = begun.state.clone();
            let card = &mut state.players[PlayerId::P1].library[0];
            let turtinator = i64::from(jackioh_engine::catalog::query_cost(
                jackioh_engine::catalog::find_def(None, "classic-021").expect("C #21"),
            ));
            *card = CardInstance {
                def_id: "t-4:classic-021+felinorsvshumans-016-1".to_string(),
                cost_override: Some(9999),
                ..card.clone()
            };
            assert!(largest_number(None, card) < GROWTH_NUMBER_BOUND, "{card:?}");
            card.cost_override = Some(9996);
            assert!(largest_number(None, card) < GROWTH_NUMBER_BOUND, "{card:?}");
            card.def_id = "classic-021".to_string();
            card.cost_override = Some(9999);
            assert_eq!(largest_number(None, card), 9999 - turtinator);
            card.cost_override = None;
            card.cost_mod = -9996;
            assert_eq!(largest_number(None, card), 9996 - turtinator);
            card.def_id = "felinorsvshumans-016-1".to_string();
            assert!(largest_number(None, card) < GROWTH_NUMBER_BOUND, "{card:?}");
            card.cost_mod = 0;
            card.memory.insert("resumeCost".to_string(), json!(9997));
            assert!(largest_number(None, card) < GROWTH_NUMBER_BOUND, "{card:?}");
            card.memory.insert("times".to_string(), json!(9997));
            assert_eq!(largest_number(None, card), 9997);
        }

        /// R5575001: S #112 Job Application's Interview goal notes each play's price in its quest memory
        /// (R1854002), (9999) for a Travertine Stack played on infinite mana (R3548004): a price, not growth.
        #[test]
        fn r5575001_the_costs_a_quest_notes_of_this_turn_s_plays_are_prices() {
            register_all();
            let _preview = preview_every_set();
            let begun = begin_game(&create_game(&CreateGameOptions {
                seed: "jackioh-fuzz-1".to_string(),
                decks: decks_for_seed(1),
                ..CreateGameOptions::default()
            }));
            let mut state = begun.state.clone();
            let card = &mut state.players[PlayerId::P1].library[0];
            *card = CardInstance {
                def_id: "stinkyscape-112".to_string(),
                ..card.clone()
            };
            let quest = |progress: i64| {
                json!({
                    "active": ["behavioral"],
                    "auras": [],
                    "costs": { "behavioral": { "costs": [9999], "turn": 12 } },
                    "done": ["resume"],
                    "progress": { "behavioral": progress, "resume": 0 },
                    "stage": 2,
                    "waiting": [],
                })
            };
            card.memory.insert("quest".to_string(), quest(0));
            assert!(largest_number(None, card) < GROWTH_NUMBER_BOUND, "{card:?}");
            assert!(weigh(&[], &state)[1] < GROWTH_NUMBER_BOUND);
            let card = &mut state.players[PlayerId::P1].library[0];
            card.memory.insert("quest".to_string(), quest(9999));
            assert_eq!(largest_number(None, card), 9999);
        }

        #[test]
        fn an_action_that_plays_several_turns_is_weighed_a_turn_at_a_time() {
            // R3569004: The Enigmata's turns play inside one action; each is weighed alone, and one turn
            // past the bound still fails.
            let ended = |turn: i32| GameEvent::TurnEnded {
                player: PlayerId::P1,
                turn,
                unspent_mana: 0,
            };
            let started = |turn: i32| GameEvent::TurnStarted {
                player: PlayerId::P2,
                turn,
                extra: None,
            };
            let per_turn = usize::try_from(GROWTH_EVENTS_BOUND).expect("a count");
            let mut events: Vec<GameEvent> = Vec::new();
            for turn in 1..=3 {
                events.extend((0..per_turn).map(|_| ended(turn)));
                events.push(started(turn + 1));
            }
            assert!(events.len() > per_turn * 3);
            assert_eq!(most_events_in_a_turn(&events), per_turn);
            events.push(ended(4));
            events.extend((0..per_turn).map(|_| ended(4)));
            assert_eq!(most_events_in_a_turn(&events), per_turn + 1);
            assert_eq!(most_events_in_a_turn(&[]), 0);
        }

        #[test]
        fn the_growth_stage_names_the_first_measure_past_its_bound_and_passes_one_at_it() {
            register_all();
            let _preview = preview_every_set();
            let state = create_game(&CreateGameOptions {
                seed: "jackioh-fuzz-1".to_string(),
                decks: decks_for_seed(1),
                ..CreateGameOptions::default()
            });
            assert_eq!(
                growth_breach(&MEASURES.map(Measure::bound), &state, 5, "play", Some("core-001")),
                None
            );
            let events = growth_breach(
                &[GROWTH_EVENTS_BOUND + 1, GROWTH_NUMBER_BOUND + 1, 0],
                &state,
                7,
                "play",
                Some("core-001"),
            )
            .expect("events past their bound");
            assert!(
                events.starts_with("step 7 (\"play\" by core-001) emitted"),
                "{events}"
            );
            assert!(events.contains("GROWTH_EVENTS_BOUND"), "{events}");
            let instances = growth_breach(&[0, 0, GROWTH_INSTANCES_BOUND + 1], &state, 9, "endTurn", None)
                .expect("instances past their bound");
            assert!(instances.starts_with("step 9 (\"endTurn\") left"), "{instances}");
            assert!(instances.contains("GROWTH_INSTANCES_BOUND"), "{instances}");
        }

        #[test]
        fn the_summary_and_json_list_each_measure_s_heaviest_actions_heaviest_first() {
            let heavy = |seed: u32, value: i64| Heavy {
                seed,
                step: 3,
                action: "play".to_string(),
                card: Some("core-001".to_string()),
                value,
                depth: Some(2),
            };
            let mut heaviest = Heaviest::default();
            for (seed, value) in [(1, 10), (2, 50), (3, 30), (4, 50), (5, 20), (6, 40), (7, 5)] {
                heaviest.keep(Measure::Events, heavy(seed, value), HEAVIEST_SHOWN);
            }
            let seeds: Vec<u32> = heaviest.list(Measure::Events).iter().map(|h| h.seed).collect();
            assert_eq!(seeds, vec![2, 4, 6, 3, 5]);

            let wave = Wave {
                handicapped: false,
                jlards: false,
                from: 1,
                ran: 7,
                failures: Vec::new(),
                reasons: IndexMap::new(),
                actions_total: 0,
                actions_max: 0,
                turn_max: 0,
                heaviest,
                elapsed_ms: 0.0,
                checkpoint_paused: 0,
                checkpoint_mid: 0,
                checkpoint_max_ms: 0,
                starts: IndexMap::new(),
                endings: 0,
                formats: IndexMap::new(),
                forcing: Forcing::default(),
                coverage: Coverage::default(),
                not_run: Vec::new(),
                strides: Strides::FUZZ,
            };
            let summary = wave.summary();
            assert!(
                summary.contains(&format!(
                    "    events (bound {GROWTH_EVENTS_BOUND}): 2/3 play core-001: 50; 4/3 play core-001: 50; 6/3"
                )),
                "{summary}"
            );
            assert!(
                summary.contains(&format!("    largest (bound {GROWTH_NUMBER_BOUND}): none")),
                "{summary}"
            );
            let json = wave.json();
            assert_eq!(
                json["heaviest"]["events"][0],
                json!({ "seed": 2, "step": 3, "action": "play", "card": "core-001", "value": 50, "depth": 2 })
            );
            assert_eq!(json["bounds"]["largest"], json!(GROWTH_NUMBER_BOUND));
            assert_eq!(json["passed"], json!(7));
            assert!(summary.contains("0 paused, 0 mid-game fallback"), "{summary}");
            assert_eq!(json["checkpoint"]["paused"], json!(0));
            assert_eq!(json["checkpoint"]["midGame"], json!(0));
            assert_eq!(
                json["checkpoint"]["boundMs"],
                json!(u64::try_from(CHECKPOINT_TIME_BOUND_MS).unwrap_or(u64::MAX))
            );
        }
    }

    mod fuzz_probe_stage {
        use std::cell::Cell;

        use super::*;
        use jackioh_engine::testkit::{
            ANSWERED_MULLIGAN_ACTION, I8_NONCE, I14_NONCE, PROMPT_OPEN_END_TURN_ACTION,
            PROMPT_OPEN_PLAY_ACTION, UNDEALT_KEEP_ACTION, UNOFFERED_ROW_ACTION,
        };

        /// The seeds searched for a game with a prompt open that is no mulligan.
        const PROMPT_SEEDS: std::ops::RangeInclusive<u32> = 2..=20;

        /// A reducer that answers a probe's forged action for the seat the game waits on, whoever sent it;
        /// any other action (I14's) reduces as sent.
        pub(super) fn seatless(state: &GameState, action: &Action) -> ReduceResult {
            if !action.nonce.starts_with("fuzz-probe-") {
                return reduce(state, action);
            }
            let seat = seat_to_act(state).unwrap_or(state.active);
            reduce(
                state,
                &Action::new(action.body.clone(), seat, action.nonce.clone()),
            )
        }

        fn forgetful(state: &GameState, action: &Action) -> ReduceResult {
            let mut fresh = state.clone();
            fresh.applied.clear();
            reduce(&fresh, action)
        }

        /// Probes every state: the fuzz's strides can step over the ones these reducers give way on.
        fn assert_caught(seed: u32, probe: Reducer, name: &str) {
            register_all();
            let setup = GameSetup {
                strides: Strides::EVERY_STATE,
                ..GameSetup::gate(seed)
            };
            let Some(failure) = run_seed(&setup, decks_for_seed(seed), probe).err() else {
                panic!("a reducer that breaks the {name} probe must fail seed {seed}");
            };
            assert_names_the_probe(seed, &failure, name);
        }

        thread_local! {
            /// Whether a broken reducer let one of the running game's probes through.
            static LET_THROUGH: Cell<bool> = const { Cell::new(false) };
        }

        fn let_through(action: &Action) {
            if action.nonce.starts_with("fuzz-probe-") {
                LET_THROUGH.set(true);
            }
        }

        /// `assert_caught` for a probe of an open prompt, on the first of `PROMPT_SEEDS` whose game has one open where
        /// it is probed: which seeds do is the card pool's to say. `probe` tells `let_through` of what it breaks.
        fn assert_caught_at_a_prompt(probe: Reducer, name: &str) {
            register_all();
            for seed in PROMPT_SEEDS {
                LET_THROUGH.set(false);
                let failure = fuzz_deal_probed(seed, decks_for_seed(seed), probe).err();
                if let Some(failure) = failure {
                    return assert_names_the_probe(seed, &failure, name);
                }
                assert!(
                    !LET_THROUGH.get(),
                    "seed {seed} passes though its {name} probe was let through"
                );
            }
            panic!("no seed of {PROMPT_SEEDS:?} reaches the {name} probe");
        }

        fn assert_names_the_probe(seed: u32, failure: &Failure, name: &str) {
            assert_eq!(failure.stage, FailureStage::Probe, "{}", failure.message);
            assert!(
                failure
                    .message
                    .starts_with(&format!("{name} probe after step {}:", failure.actions)),
                "{}",
                failure.message
            );
            let text = report(std::slice::from_ref(failure), 1, 0.0);
            assert!(text.contains(&format!("example: seed {seed} (")), "{text}");
            assert!(text.contains("[probe]"), "{text}");
        }

        #[test]
        fn a_probe_failure_prints_the_previous_step_s_action_and_events() {
            register_all();
            let Some(failure) = fuzz_deal_probed(1, decks_for_seed(1), forgetful).err() else {
                panic!("a reducer that forgets nonces must fail seed 1");
            };
            assert_eq!(failure.stage, FailureStage::Probe, "{}", failure.message);
            let trace = failure.trace.as_ref().expect("a probe failure carries its step");
            assert!(trace.label.starts_with("before step "), "{}", trace.label);
            assert!(trace.action.is_some());
            let earlier = trace.earlier.last().expect("the previous step's action");
            assert!(
                earlier.starts_with(&format!("step {} ", failure.actions)),
                "{earlier}"
            );
            assert!(
                trace.events_of.contains(&format!("step {}", failure.actions)),
                "{}",
                trace.events_of
            );
            let text = report(std::slice::from_ref(&failure), 1, 0.0);
            assert!(text.contains("    earlier actions:"), "{text}");
        }

        fn lenient(state: &GameState, action: &Action) -> ReduceResult {
            if let (ActionBody::Answer { .. }, Some(pending)) = (&action.body, &state.pending)
                && pending.player_id == action.player_id
                && let Some(first) = jackioh_engine::prompt_answers(pending).into_iter().next()
            {
                let_through(action);
                return reduce(state, &Action::new(first, action.player_id, action.nonce.clone()));
            }
            reduce(state, action)
        }

        fn refuses_the_listed_concede(state: &GameState, action: &Action) -> ReduceResult {
            if action.nonce == I14_NONCE && matches!(action.body, ActionBody::Concede) {
                return ReduceResult {
                    state: state.clone(),
                    events: Vec::new(),
                    error: Some("planted refusal".to_string()),
                };
            }
            reduce(state, action)
        }

        fn forgiving(state: &GameState, action: &Action) -> ReduceResult {
            if matches!(action.body, ActionBody::Play { .. }) {
                let listed = legal_actions(state, action.player_id);
                if !listed.contains(&action.body)
                    && let Some(first) = listed
                        .into_iter()
                        .find(|body| matches!(body, ActionBody::Play { .. }))
                {
                    return reduce(state, &Action::new(first, action.player_id, action.nonce.clone()));
                }
            }
            reduce(state, action)
        }

        #[test]
        fn a_reducer_that_breaks_a_probe_fails_the_seed_in_that_probe() {
            let cases: [(u32, Reducer, &str); 3] = [
                (1, seatless, WRONG_SEAT_PROBE),
                (1, forgetful, REUSED_NONCE_PROBE),
                (1, forgiving, MALFORMED_ACTION_PROBE),
            ];
            for (seed, probe, name) in cases {
                assert_caught(seed, probe, name);
            }
            assert_caught_at_a_prompt(lenient, MALFORMED_ANSWER_PROBE);
        }

        /// A reducer that accepts the `unoffered-row` probe's cross-row plays, which the engine
        /// refuses (§3.2, R3543000, R10014000): a face-up, non-Equip play naming the other row of
        /// a card the row gate keeps there. Any other action reduces as sent.
        fn accepts_unoffered_row(state: &GameState, action: &Action) -> ReduceResult {
            if action.nonce.starts_with("fuzz-probe-")
                && let ActionBody::Play {
                    instance_id,
                    zone: Some(zone),
                    equip,
                    face_down,
                    ..
                } = &action.body
                && *equip != Some(true)
                && face_down.is_none()
                && let Some(card) = find_instance(state, instance_id)
                && jackioh_engine::play_choices::needs_zone(state, card)
            {
                let own = jackioh_engine::play_choices::row_for_card(state, card);
                let lawful = if own == jackioh_engine::Row::Units {
                    jackioh_engine::layers::is_flexible(state, card)
                } else {
                    jackioh_engine::layers::lies_flexibly(state, card)
                };
                if zone.row != own && !lawful {
                    return ReduceResult {
                        state: state.clone(),
                        events: Vec::new(),
                        error: None,
                    };
                }
            }
            reduce(state, action)
        }

        #[test]
        fn cross_row_acceptance_fails_the_probe() {
            register_all();
            let mut reached = None;
            for seed in 1..=20 {
                let setup = GameSetup {
                    strides: Strides::EVERY_STATE,
                    ..GameSetup::gate(seed)
                };
                match run_seed(&setup, decks_for_seed(seed), accepts_unoffered_row) {
                    Err(failure) => {
                        assert_eq!(failure.stage, FailureStage::Probe, "{}", failure.message);
                        assert!(
                            failure
                                .message
                                .starts_with(&format!("{MALFORMED_ACTION_PROBE} probe after step ")),
                            "{}",
                            failure.message
                        );
                        assert!(
                            failure.message.contains(UNOFFERED_ROW_ACTION),
                            "{}",
                            failure.message
                        );
                        reached = Some(seed);
                        break;
                    }
                    Ok(_) => continue,
                }
            }
            let seed = reached.expect("a seed reaches an unoffered-row probe");
            let setup = GameSetup {
                strides: Strides::EVERY_STATE,
                ..GameSetup::gate(seed)
            };
            assert!(run_seed(&setup, decks_for_seed(seed), reduce).is_ok());
        }

        #[test]
        fn a_reducer_that_refuses_a_listed_action_fails_the_seed_in_the_invariant_stage() {
            register_all();
            let Some(failure) = fuzz_deal_probed(1, decks_for_seed(1), refuses_the_listed_concede).err()
            else {
                panic!("a reducer that refuses a listed action must fail seed 1 (I14, #3062)");
            };
            assert_eq!(failure.stage, FailureStage::Invariant, "{}", failure.message);
            assert!(
                failure.message.starts_with("I14 listed action refused"),
                "{}",
                failure.message
            );
            assert!(failure.message.contains("planted refusal"), "{}", failure.message);
            assert!(
                failure.message.contains("seed jackioh-fuzz-1"),
                "{}",
                failure.message
            );
            let text = report(std::slice::from_ref(&failure), 1, 0.0);
            assert!(text.contains("example: seed 1 ("), "{text}");
            assert!(text.contains("[invariant]"), "{text}");
            assert!(text.contains("  trace: I14 branch after step "), "{text}");
            assert!(text.contains("\"type\":\"concede\""), "{text}");
            assert!(text.contains(&format!("\"nonce\":\"{I14_NONCE}\"")), "{text}");
            let Some(again) = fuzz_deal_probed(1, decks_for_seed(1), refuses_the_listed_concede).err() else {
                panic!("the same seed fails the same way");
            };
            assert_eq!(report(std::slice::from_ref(&again), 1, 0.0), text);
        }

        /// A reducer that accepts one listed action (I14) but returns a Unit token in a graveyard:
        /// only the branch check catches it.
        fn plants_branch_token_in_graveyard(state: &GameState, action: &Action) -> ReduceResult {
            let mut result = reduce(state, action);
            if action.nonce == I14_NONCE && matches!(action.body, ActionBody::Concede) {
                let token = jackioh_engine::state::new_instance(
                    &mut result.state,
                    "core-t-rush",
                    action.player_id,
                    jackioh_engine::wire::Zone::Graveyard {
                        player: action.player_id,
                    },
                );
                result.state.players[action.player_id].graveyard.push(token);
            }
            result
        }

        #[test]
        fn a_reducer_that_plants_a_unit_token_in_graveyard_on_a_branch_fails_the_seed_in_the_invariant_stage()
        {
            register_all();
            let Some(failure) =
                fuzz_deal_probed(1, decks_for_seed(1), plants_branch_token_in_graveyard).err()
            else {
                panic!("a reducer that plants a unit token on a branch must fail seed 1 (I14, #4057)");
            };
            assert_eq!(failure.stage, FailureStage::Invariant, "{}", failure.message);
            assert!(
                failure.message.starts_with("I14 branch: after "),
                "{}",
                failure.message
            );
            assert!(failure.message.contains("concede"), "{}", failure.message);
            assert!(
                failure.message.contains("(listed, not played)"),
                "{}",
                failure.message
            );
            assert!(
                failure.message.contains("I11 unit token in pile:"),
                "{}",
                failure.message
            );
            assert!(failure.message.contains("p1"), "{}", failure.message);
            assert!(failure.message.contains("turn 0"), "{}", failure.message);
            assert!(
                failure.message.contains("seed jackioh-fuzz-1"),
                "{}",
                failure.message
            );
            let text = report(std::slice::from_ref(&failure), 1, 0.0);
            assert!(text.contains("example: seed 1 ("), "{text}");
            assert!(text.contains("[invariant]"), "{text}");
            let trace = failure
                .trace
                .as_ref()
                .expect("a branch finding carries its branch");
            assert_eq!(trace.events_of, "the branch");
            assert!(
                trace
                    .action
                    .as_ref()
                    .is_some_and(|action| action.contains("concede"))
            );
            assert!(text.contains("  trace: I14 branch after step "), "{text}");
            assert!(text.contains("events of the branch: "), "{text}");
        }

        /// A reducer that accepts one listed action (I14) but, on the branch only, leaves work owed with no
        /// prompt open (I7).
        fn leaves_branch_work_owed(state: &GameState, action: &Action) -> ReduceResult {
            let mut result = reduce(state, action);
            if action.nonce == I14_NONCE
                && matches!(action.body, ActionBody::EndTurn)
                && result.state.result.is_none()
                && result.state.pending.is_none()
                && result.state.mulligan.is_none()
            {
                result.state.work.push(jackioh_engine::state::WorkItem {
                    id: "w-planted".to_string(),
                    seq: 0,
                    owner: action.player_id,
                    resume: jackioh_engine::state::Resume {
                        def_id: "core-051".to_string(),
                        hook: "resume".to_string(),
                        step: "orphaned".to_string(),
                        radiant: false,
                        instance_id: None,
                        data: indexmap::IndexMap::new(),
                    },
                });
            }
            result
        }

        /// The seeds searched for one whose I14 branch lists `endTurn` with no prompt open (R380).
        const PLANTED_WORK_SEEDS: u32 = 20;

        #[test]
        fn a_reducer_that_leaves_work_owed_on_a_branch_fails_the_seed_in_the_invariant_stage() {
            register_all();
            let (seed, failure) = (1..=PLANTED_WORK_SEEDS)
                .find_map(|seed| {
                    fuzz_deal_probed(seed, decks_for_seed(seed), leaves_branch_work_owed)
                        .err()
                        .map(|failure| (seed, failure))
                })
                .unwrap_or_else(|| {
                    panic!(
                        "a reducer that leaves work owed on a branch must fail a seed of \
                         1..={PLANTED_WORK_SEEDS} (I14, #4057)"
                    )
                });
            assert_eq!(failure.stage, FailureStage::Invariant, "{}", failure.message);
            assert!(
                failure.message.starts_with("I14 branch: after "),
                "{}",
                failure.message
            );
            assert!(failure.message.contains("endTurn"), "{}", failure.message);
            assert!(
                failure.message.contains("(listed, not played)"),
                "{}",
                failure.message
            );
            assert!(
                failure.message.contains("I7 orphaned work:"),
                "{}",
                failure.message
            );
            assert!(
                failure.message.contains("p1") || failure.message.contains("p2"),
                "{}",
                failure.message
            );
            assert!(failure.message.contains("turn "), "{}", failure.message);
            assert!(
                failure.message.contains(&format!("seed jackioh-fuzz-{seed}")),
                "{}",
                failure.message
            );
            let text = report(std::slice::from_ref(&failure), 1, 0.0);
            assert!(text.contains(&format!("example: seed {seed} (")), "{text}");
            assert!(text.contains("[invariant]"), "{text}");
        }

        /// A reducer that drops the last cause of every I14 branch with events (I34, R8517000).
        fn drops_a_branch_cause(state: &GameState, action: &Action) -> ReduceResult {
            let mut result = reduce(state, action);
            if action.nonce == I14_NONCE
                && let Some(entry) = result.state.applied.last_mut()
            {
                entry.causes.pop();
            }
            result
        }

        #[test]
        fn a_reducer_that_drops_a_cause_on_a_branch_fails_the_seed_in_the_invariant_stage() {
            register_all();
            let Some(failure) = fuzz_deal_probed(1, decks_for_seed(1), drops_a_branch_cause).err() else {
                panic!("a reducer that drops a branch's cause must fail seed 1 (I34, #10333)");
            };
            assert_eq!(failure.stage, FailureStage::Invariant, "{}", failure.message);
            assert!(
                failure.message.starts_with("I14 branch: after "),
                "{}",
                failure.message
            );
            assert!(failure.message.contains("I34 cause count"), "{}", failure.message);
            assert!(
                failure.message.contains("seed jackioh-fuzz-1"),
                "{}",
                failure.message
            );
            let text = report(std::slice::from_ref(&failure), 1, 0.0);
            assert!(text.contains("  trace: I14 branch after step "), "{text}");
        }

        /// A reducer that accepts the prompt-open probe's forged actions, which the engine refuses (§9.3,
        /// R79).
        fn takes_prompt_open_plays(state: &GameState, action: &Action) -> ReduceResult {
            if state
                .pending
                .as_ref()
                .is_some_and(|pending| pending.kind != jackioh_engine::PromptKind::Mulligan)
                && matches!(action.body, ActionBody::Play { .. } | ActionBody::EndTurn)
                && action.nonce.starts_with("fuzz-probe-")
            {
                let_through(action);
                return ReduceResult {
                    state: state.clone(),
                    events: Vec::new(),
                    error: None,
                };
            }
            reduce(state, action)
        }

        #[test]
        fn a_reducer_that_accepts_a_play_while_a_prompt_is_open_fails_the_prompt_open_probe() {
            assert_caught_at_a_prompt(takes_prompt_open_plays, PROMPT_OPEN_PROBE);
        }

        #[test]
        fn a_play_or_end_turn_sent_while_a_prompt_is_open_is_refused_with_the_state_kept() {
            register_all();
            let _preview = preview_every_set();
            let mut found = None;
            for seed in PROMPT_SEEDS {
                let mut state = begin_game(&create_game(&CreateGameOptions {
                    seed: format!("jackioh-fuzz-{seed}"),
                    decks: decks_for_seed(seed),
                    ..CreateGameOptions::default()
                }))
                .state;
                let mut policy = Rng::new(&format!("jackioh-probe-test-{seed}"), 0);
                let mut last: Option<Action> = None;
                let mut last_events: Vec<GameEvent> = Vec::new();
                for step in 0..200 {
                    if let Some(pending) = &state.pending
                        && pending.kind != jackioh_engine::PromptKind::Mulligan
                    {
                        let player = seat_to_act(&state).unwrap_or(state.active);
                        let Some(chosen) = subsystems::choose_action(&state, player, &mut policy) else {
                            break;
                        };
                        found = Some((state, player, chosen, last, last_events, step));
                        break;
                    }
                    if state.result.is_some() {
                        break;
                    }
                    let player = seat_to_act(&state).unwrap_or(state.active);
                    let Some(chosen) = subsystems::choose_action(&state, player, &mut policy) else {
                        break;
                    };
                    let action = Action::new(chosen, player, format!("probe-test-{seed}-{step}"));
                    let result = reduce(&state, &action);
                    if result.error.is_some() {
                        break;
                    }
                    last_events = result.events.clone();
                    state = result.state;
                    last = Some(action);
                }
                if found.is_some() {
                    break;
                }
            }
            let Some((state, player, chosen, last, last_events, step)) = found else {
                panic!("no seed opened a non-mulligan prompt");
            };
            let holder = state.pending.as_ref().expect("a prompt is open").player_id;
            assert_eq!(player, holder);

            let (variant, seat, _) =
                prompt_blocked_action(&state, player).expect("a non-mulligan prompt is open");
            assert_eq!(seat, holder);
            if state.players[holder].hand.is_empty() {
                assert_eq!(variant, PROMPT_OPEN_END_TURN_ACTION);
            } else {
                assert_eq!(variant, PROMPT_OPEN_PLAY_ACTION);
            }

            let play = ActionBody::Play {
                instance_id: state.players[holder]
                    .hand
                    .first()
                    .map(|held| held.id.clone())
                    .unwrap_or_else(|| "prompt-open-probe-no-card".to_string()),
                zone: None,
                x: None,
                embiggen: None,
                equip: None,
                tributes: None,
                targets: None,
                modes: None,
                plague: None,
                face_down: None,
            };
            for (nth, body) in [play, ActionBody::EndTurn].into_iter().enumerate() {
                let result = reduce(
                    &state,
                    &Action::new(body, holder, format!("probe-test-forged-{nth}")),
                );
                assert!(result.error.is_some(), "a non-answer while prompted is refused");
                assert!(result.events.is_empty(), "a refused probe emits no events");
                assert_eq!(result.state, state, "a refused probe keeps the state");
                assert_eq!(judge_probe(&state, &result, None), None);
            }

            let last = last.as_ref().map(|logged| (logged, last_events.as_slice()));
            assert_eq!(probe_state(&state, player, &chosen, last, step, reduce), None);
        }

        #[test]
        fn a_mulligan_keeping_an_undealt_card_and_a_second_answer_from_the_seat_that_gave_one_are_refused() {
            register_all();
            let _preview = preview_every_set();
            let state = begin_game(&create_game(&CreateGameOptions {
                seed: "jackioh-fuzz-1".to_string(),
                decks: decks_for_seed(1),
                ..CreateGameOptions::default()
            }))
            .state;
            let first_mulligan = |state: &GameState, seat: PlayerId| {
                legal_actions(state, seat)
                    .into_iter()
                    .find(|body| matches!(body, ActionBody::Mulligan { .. }))
                    .expect("a seat owing its mulligan is listed one")
            };
            let names = |state: &GameState, seat: PlayerId| {
                malformed_actions(state, seat, &first_mulligan(state, seat))
                    .into_iter()
                    .map(|(name, sender, _)| (name, sender))
                    .collect::<Vec<_>>()
            };

            assert_eq!(names(&state, PlayerId::P1), [(UNDEALT_KEEP_ACTION, PlayerId::P1)]);

            let kept = reduce(
                &state,
                &Action::new(
                    first_mulligan(&state, PlayerId::P1),
                    PlayerId::P1,
                    "probe-test-1".to_string(),
                ),
            );
            assert_eq!(kept.error, None);
            assert_eq!(
                names(&kept.state, PlayerId::P2),
                [
                    (UNDEALT_KEEP_ACTION, PlayerId::P2),
                    (ANSWERED_MULLIGAN_ACTION, PlayerId::P1)
                ]
            );

            for (state, seat) in [(&state, PlayerId::P1), (&kept.state, PlayerId::P2)] {
                for (name, sender, body) in malformed_actions(state, seat, &first_mulligan(state, seat)) {
                    let result = reduce(state, &Action::new(body, sender, "probe-test-2".to_string()));
                    assert_eq!(judge_probe(state, &result, None), None, "{name} sent by {sender}");
                }
            }
        }

        #[test]
        fn a_handicapped_probe_failure_reports_tier_seat_stage_signature_and_both_decks() {
            register_all();
            let SeedHandicap { seat, tier, handicap } = handicap_for_seed(1);
            let decks = handicap_decks_for_seed(1, seat, &handicap);
            let failure = fuzz_handicap_deal(1, decks.clone(), seatless)
                .err()
                .expect("a reducer that breaks the probe must fail the handicapped seed");
            assert_eq!(failure.stage, FailureStage::Probe, "{}", failure.message);
            assert_eq!((tier, seat), (Difficulty::Hard, PlayerId::P1));
            assert_eq!(failure.rotation, Some((tier, seat)));
            assert_eq!(&*failure.decks, &decks);
            assert!(failure.decks.0.len() > failure.decks.1.len());
            assert_eq!(
                failure.signature,
                signature_of(FailureStage::Probe, &failure.message)
            );

            let text = report(std::slice::from_ref(&failure), 1, 0.0);
            assert!(text.starts_with("fuzz-handicap: 1 of 1 seeds failed"), "{text}");
            assert!(text.contains("[probe]"), "{text}");
            assert!(
                text.contains(&format!(
                    "example: seed 1 (hard p1, turn {}, {} actions)",
                    failure.turn, failure.actions
                )),
                "{text}"
            );
            assert!(
                text.contains(&format!("seed 1 p1 deck: {}", decks.0.join(", "))),
                "{text}"
            );
            assert!(
                text.contains(&format!("seed 1 p2 deck: {}", decks.1.join(", "))),
                "{text}"
            );
            assert!(
                text.contains("cargo jackioh fuzz --from <seed> --seeds 1 --handicap"),
                "{text}"
            );

            let other = Failure {
                seed: 2,
                rotation: Some(handicap_for_seed(2).who()),
                ..failure.clone()
            };
            let both = report(&[failure, other], 2, 0.0);
            assert!(both.contains("(1 distinct failure signature(s)"), "{both}");
            assert!(both.contains("seeds: 1, 2"), "{both}");

            let gate = fuzz_deal_probed(1, decks_for_seed(1), seatless)
                .err()
                .expect("the gate's seed 1 fails under the same reducer");
            assert!(gate.rotation.is_none());
            let text = report(std::slice::from_ref(&gate), 1, 0.0);
            assert!(text.starts_with("M4 fuzz gate: 1 of 1 seeds failed"), "{text}");
            assert!(text.contains("example: seed 1 (turn "), "{text}");
            assert!(!text.contains("--handicap"), "{text}");
        }

        #[test]
        fn the_judge_passes_a_refusal_and_a_nonce_s_first_answer_and_names_a_moved_nonce_memory() {
            register_all();
            let _preview = preview_every_set();
            let state = begin_game(&create_game(&CreateGameOptions {
                seed: "jackioh-fuzz-1".to_string(),
                decks: decks_for_seed(1),
                ..CreateGameOptions::default()
            }))
            .state;
            let act = |state: &GameState, body: ActionBody, player: PlayerId, nonce: &str| {
                reduce(state, &Action::new(body, player, nonce.to_string()))
            };

            let refused = act(&state, ActionBody::EndTurn, PlayerId::P1, "probe-test-1");
            assert!(refused.error.is_some());
            assert_eq!(judge_probe(&state, &refused, None), None);

            let kept = act(
                &state,
                ActionBody::Mulligan { keep: Vec::new() },
                PlayerId::P1,
                "probe-test-2",
            );
            assert_eq!(kept.error, None);
            let again = act(&kept.state, ActionBody::Concede, PlayerId::P2, "probe-test-2");
            assert_eq!(
                judge_probe(&kept.state, &again, Some(kept.events.as_slice())),
                None
            );

            let accepted = act(&state, ActionBody::Concede, PlayerId::P1, "probe-test-3");
            let wrong = judge_probe(&state, &accepted, None).expect("an accepted concede is no refusal");
            assert!(wrong.contains("was accepted"), "{wrong}");
            assert!(wrong.contains("moved the state"), "{wrong}");

            let mut remembered = refused.clone();
            remembered.state.applied = kept.state.applied.clone();
            assert_eq!(hash_state(&remembered.state), hash_state(&state));
            let wrong = judge_probe(&state, &remembered, None).expect("a moved nonce memory is no refusal");
            assert!(wrong.contains("moved the state"), "{wrong}");
        }

        /// A reducer that accepts the I8 forged trade at setup, as a mulligan bug that listed a
        /// keep-subset but accepted a trade would.
        fn accepts_forged_trade(state: &GameState, action: &Action) -> ReduceResult {
            if action.nonce == I8_NONCE && matches!(action.body, ActionBody::Trade { .. }) {
                return ReduceResult {
                    state: state.clone(),
                    events: Vec::new(),
                    error: None,
                };
            }
            reduce(state, action)
        }

        #[test]
        fn i8_a_setup_that_accepts_a_forged_trade_fails_at_setup_with_the_setup_trace() {
            register_all();
            let Some(failure) = fuzz_deal_probed(1, decks_for_seed(1), accepts_forged_trade).err() else {
                panic!("a reducer that accepts a forged trade must fail seed 1 at setup (I8, #10080)");
            };
            assert_eq!(failure.stage, FailureStage::Invariant, "{}", failure.message);
            assert!(
                failure.message.starts_with("I8 unlisted trade accepted"),
                "{}",
                failure.message
            );
            assert_eq!(failure.actions, 0, "{}", failure.message);
            let trace = failure.trace.as_ref().expect("a setup failure carries its trace");
            assert_eq!(trace.label, "setup", "{}", failure.message);
            assert!(trace.action.is_none(), "setup carries no acting action");
            let text = report(std::slice::from_ref(&failure), 1, 0.0);
            assert!(text.contains("example: seed 1 ("), "{text}");
            assert!(text.contains("[invariant]"), "{text}");
            assert!(text.contains("  trace: setup"), "{text}");
        }

        #[test]
        fn i8_a_clean_mulligan_setup_passes_the_unlisted_check() {
            register_all();
            let _preview = preview_every_set();
            let state = begin_game(&create_game(&CreateGameOptions {
                seed: "jackioh-fuzz-1".to_string(),
                decks: decks_for_seed(1),
                ..CreateGameOptions::default()
            }))
            .state;
            assert!(
                seat_to_act(&state).is_some(),
                "seed 1 should owe a mulligan at setup, or the check is vacuous"
            );
            let monitor = create_invariant_monitor(&state);
            assert_eq!(monitor.unlisted(&state, reduce), Vec::<String>::new());
        }
    }

    mod fuzz_step_trace {
        use super::fuzz_regression_corpus::sound;
        use super::*;

        fn ended(turn: i32) -> GameEvent {
            GameEvent::TurnEnded {
                player: PlayerId::P1,
                turn,
                unspent_mana: 0,
            }
        }

        fn log_of(steps: usize) -> Vec<Action> {
            (0..steps)
                .map(|step| Action::new(ActionBody::EndTurn, PlayerId::P2, format!("fuzz-{step}")))
                .collect()
        }

        fn failure_with(trace: Option<StepTrace>) -> Failure {
            Failure {
                seed: 1,
                rotation: None,
                start: StartKind::Plain,
                endings: false,
                stage: FailureStage::Invariant,
                signature: signature_of(FailureStage::Invariant, "I21 planted"),
                message: "I21 planted".into(),
                decks: Box::new((Vec::new(), Vec::new())),
                forced: Vec::new(),
                radiant: 0,
                turn: 2,
                actions: 7,
                trace: trace.map(Box::new),
            }
        }

        /// A handicapped wave with no game in it; `ran` is at least the failures planted in it (`Wave::passed`).
        pub(super) fn empty_wave(ran: u32) -> Wave {
            register_all();
            Wave {
                handicapped: true,
                jlards: false,
                from: 1,
                ran,
                failures: Vec::new(),
                reasons: IndexMap::new(),
                actions_total: 0,
                actions_max: 0,
                turn_max: 0,
                heaviest: Heaviest::default(),
                elapsed_ms: 0.0,
                checkpoint_paused: 0,
                checkpoint_mid: 0,
                checkpoint_max_ms: 0,
                starts: IndexMap::new(),
                endings: 0,
                formats: IndexMap::new(),
                forcing: Forcing::default(),
                coverage: Coverage::default(),
                not_run: Vec::new(),
                strides: Strides::FUZZ,
            }
        }

        /// `scripts/failures.py` files the fuzz text report by `FUZZ_HEADER` (its first line) and `FUZZ_SIGNATURE`
        /// (each bucket's separator). Both patterns are read live out of that file and matched against the lines
        /// `report` builds, the way `merge_report_line_matches_gate_wins_reader` pins the gate's merge line (#6850):
        /// whoever rewords either line updates the parser or this pin in the same pull request.
        #[test]
        fn report_header_and_signature_separator_match_failures_py_reader() {
            let planted = |seed: u32, message: &str| Failure {
                seed,
                signature: signature_of(FailureStage::Invariant, message),
                message: message.into(),
                ..failure_with(None)
            };
            let plain = report(
                &[
                    planted(1, "I21 planted"),
                    planted(2, "I21 planted"),
                    planted(3, "mana planted"),
                ],
                3,
                0.0,
            );
            let mut plain_lines = plain.lines();
            assert_eq!(
                plain_lines.next(),
                Some("M4 fuzz gate: 3 of 3 seeds failed (2 distinct failure signature(s), 0s)."),
                "{plain}"
            );
            let separators: Vec<&str> = plain
                .lines()
                .filter(|line| line.starts_with("--- signature "))
                .collect();
            assert_eq!(
                separators,
                [
                    "--- signature 1/2 — 2 seed(s) ---",
                    "--- signature 2/2 — 1 seed(s) ---"
                ],
                "{plain}"
            );

            let header = failures_py_pattern("FUZZ_HEADER");
            let signature = failures_py_pattern("FUZZ_SIGNATURE");
            let first = plain.lines().next().expect("a header line");
            assert!(
                header.is_match(first),
                "FUZZ_HEADER rejects the report's header: {first}"
            );
            assert!(
                !signature.is_match(first),
                "FUZZ_SIGNATURE takes the header: {first}"
            );
            for separator in &separators {
                assert!(
                    signature.is_match(separator),
                    "FUZZ_SIGNATURE rejects the separator: {separator}"
                );
                assert!(
                    !header.is_match(separator),
                    "FUZZ_HEADER takes the separator: {separator}"
                );
            }
            for wrong in [
                "M5 fuzz gate: 3 of 3 seeds failed",
                "fuzz gate: 3 of 3 seeds failed",
                "M4 fuzz gate: three of 3 seeds failed",
                "M4 fuzz gate: 3 of 3 seeds passed",
                " M4 fuzz gate: 3 of 3 seeds failed",
            ] {
                assert!(!header.is_match(wrong), "FUZZ_HEADER takes {wrong}");
            }
            for wrong in [
                "--- signature one/two — 2 seed(s) ---",
                "--- signature 1/2",
                "--- signatures 1/2 — 2 seed(s) ---",
                " --- signature 1/2 — 2 seed(s) ---",
            ] {
                assert!(!signature.is_match(wrong), "FUZZ_SIGNATURE takes {wrong}");
            }

            let handicapped = Failure {
                rotation: Some(handicap_for_seed(2).who()),
                ..planted(2, "I21 planted")
            };
            let text = report(std::slice::from_ref(&handicapped), 5, 12_000.0);
            assert_eq!(
                text.lines().next(),
                Some("fuzz-handicap: 1 of 5 seeds failed (1 distinct failure signature(s), 12s)."),
                "{text}"
            );
            assert!(
                text.lines()
                    .any(|line| line == "--- signature 1/1 — 1 seed(s) ---"),
                "{text}"
            );
            let handicapped_first = text.lines().next().expect("a header line");
            assert!(
                header.is_match(handicapped_first),
                "FUZZ_HEADER rejects the handicapped header: {handicapped_first}"
            );
            assert!(
                text.lines()
                    .any(|line| line.starts_with("--- signature ") && signature.is_match(line)),
                "FUZZ_SIGNATURE rejects every handicapped separator: {text}"
            );
        }

        /// #7606: `scripts/failures.py` files an invariant failure under its id, read off the
        /// `message: ` line (`^(I\d+)\b`), not the blanked signature (`[invariant] IN …`, where the
        /// id never survives blanking). The pattern is read live out of `scripts/failures.py`, the
        /// way `the_report_names_every_failed_test_and_both_fixes` reads its markers (#6889):
        /// whoever rewords the line updates the parser or this pin in the same pull request.
        #[test]
        fn invariant_triage_key_comes_from_the_message_id() {
            let message = "I21 Spell reached Immune to Spells: core-001 names core-002 on turn 3 in P1's run (§6.1, R4453000)";
            let failure = Failure {
                seed: 7,
                signature: signature_of(FailureStage::Invariant, message),
                message: message.into(),
                ..failure_with(None)
            };
            assert!(failure.signature.starts_with("[invariant] "), "{message}");
            assert!(!failure.signature.contains("I21"), "{message}");
            let text = report(std::slice::from_ref(&failure), 1, 0.0);
            let lines: Vec<&str> = text.lines().collect();
            let at = lines
                .iter()
                .position(|line| line.starts_with("--- signature "))
                .expect("a signature bucket");
            let signature = lines[at + 1].trim().to_string();
            assert_eq!(signature, failure.signature, "{text}");
            let reported = lines
                .iter()
                .find_map(|line| line.strip_prefix("  message: "))
                .expect("a message line");
            assert_eq!(reported, message, "{text}");
            let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
            let triage = fs::read_to_string(root.join("scripts/failures.py")).expect("failures.py reads");
            let line = triage
                .lines()
                .find(|line| line.starts_with("FUZZ_INVARIANT = "))
                .expect("FUZZ_INVARIANT is in failures.py");
            let pattern = line
                .strip_prefix("FUZZ_INVARIANT = re.compile(r\"")
                .and_then(|rest| rest.strip_suffix("\")"))
                .expect("FUZZ_INVARIANT is one raw pattern");
            let invariant = regex::Regex::new(pattern).expect("FUZZ_INVARIANT compiles");
            let id = invariant
                .captures(reported)
                .and_then(|captures| captures.get(1))
                .map(|id| id.as_str().to_string())
                .expect("the message line carries the invariant id");
            assert_eq!(id, "I21", "{reported}");
            assert!(invariant.captures(&signature).is_none(), "{signature}");
            assert_eq!(format!("fuzz plain seed 7 ({id})"), "fuzz plain seed 7 (I21)");
        }

        #[test]
        fn a_step_trace_elides_the_middle_of_a_long_event_list_and_counts_the_types() {
            let events: Vec<GameEvent> = (0..500).map(ended).collect();
            let trace = StepTrace::after_step(&log_of(7), &events);
            let text = trace.lines().join("\n");
            let shown = trace
                .lines()
                .iter()
                .filter(|line| line.starts_with("      {"))
                .count();
            assert_eq!(shown, TRACE_EVENTS_SHOWN, "{text}");
            let kind = events[0].event_type().as_str();
            assert!(
                text.contains(&format!("500 in all; by type: {kind}×500")),
                "{text}"
            );
            let lines = trace.lines();
            let more = lines
                .iter()
                .position(|line| line == &format!("      … {} more", 500 - TRACE_EVENTS_SHOWN))
                .unwrap_or_else(|| panic!("no elision line in {text}"));
            assert!(lines[more - 1].starts_with("      {"), "{text}");
            assert!(lines[more + 1].starts_with("      {"), "{text}");
            assert!(
                lines[more - 1].contains("\"turn\":99"),
                "the head ends at event 99: {text}"
            );
            assert!(
                lines[more + 1].contains("\"turn\":400"),
                "the tail starts at event 400: {text}"
            );
            assert_eq!(trace.json()["elided"], json!(500 - TRACE_EVENTS_SHOWN));

            let short = StepTrace::after_step(&log_of(7), &events[..5]).lines().join("\n");
            assert!(!short.contains(" more"), "{short}");
            assert!(
                StepTrace::after_step(&log_of(1), &[])
                    .lines()
                    .join("\n")
                    .contains("0 in all; by type: none")
            );
        }

        #[test]
        fn a_step_trace_names_the_step_its_action_its_seat_and_the_steps_before() {
            let log = log_of(7);
            let trace = StepTrace::after_step(&log, &[ended(3)]);
            let text = trace.lines().join("\n");
            assert_eq!(trace.label, "step 7");
            assert!(
                text.contains("action: {\"type\":\"endTurn\",\"playerId\":\"p2\",\"nonce\":\"fuzz-6\"}"),
                "{text}"
            );
            assert_eq!(trace.earlier.len(), TRACE_EARLIER_ACTIONS);
            assert!(trace.earlier[0].starts_with("step 3 "), "{:?}", trace.earlier);
            assert!(
                trace.earlier[TRACE_EARLIER_ACTIONS - 1].starts_with("step 6 "),
                "{:?}",
                trace.earlier
            );
            assert!(text.contains(&json_of(&ended(3))), "{text}");

            let refused = StepTrace::before_step(&log, &log[0], &[ended(3)], true);
            assert_eq!(refused.label, "step 8 (refused)");
            assert_eq!(refused.events_of, "step 7 (the previous step)");
            assert_eq!(
                StepTrace::before_step(&[], &log[0], &[], false).events_of,
                "setup"
            );
            assert_eq!(StepTrace::setup(&[]).action, None);
        }

        #[test]
        fn a_line_longer_than_the_cap_is_cut() {
            let long = clip("x".repeat(TRACE_LINE_CHARS + 50));
            assert_eq!(long.chars().count(), TRACE_LINE_CHARS + 1);
            assert!(long.ends_with('…'));
            assert_eq!(clip("short".to_string()), "short");
        }

        #[test]
        fn a_failure_without_a_trace_prints_no_trace_lines_and_a_null_trace() {
            let failure = failure_with(None);
            let text = report(std::slice::from_ref(&failure), 1, 0.0);
            assert!(!text.contains("  trace:"), "{text}");
            let wave = Wave {
                failures: vec![failure],
                ..empty_wave(1)
            };
            assert!(wave.json()["failures"][0]["trace"].is_null());
        }

        #[test]
        fn a_trace_stays_out_of_the_signature_and_the_report_prints_it_under_the_message() {
            let trace = StepTrace::after_step(&log_of(7), &[ended(3)]);
            let plain = failure_with(None);
            let traced = failure_with(Some(trace.clone()));
            assert_eq!(plain.signature, traced.signature);
            let text = report(&[traced, plain], 1, 0.0);
            assert!(text.contains("1 distinct failure signature"), "{text}");
            let lines: Vec<&str> = text.lines().collect();
            let message = lines
                .iter()
                .position(|line| line == &"  message: I21 planted")
                .expect("message");
            assert_eq!(lines[message + 1], "  trace: step 7", "{text}");
        }

        #[test]
        fn json_carries_the_trace_beside_the_step_count() {
            let trace = StepTrace::after_step(&log_of(7), &[ended(3)]);
            let wave = Wave {
                failures: vec![failure_with(Some(trace))],
                ..empty_wave(1)
            };
            let json = wave.json();
            let failure = &json["failures"][0];
            assert_eq!(failure["step"], json!(7));
            assert_eq!(failure["trace"]["label"], json!("step 7"));
            assert_eq!(failure["trace"]["eventCount"], json!(1));
            assert_eq!(failure["trace"]["events"].as_array().map(Vec::len), Some(1));
            assert_eq!(failure["trace"]["elided"], json!(0));
        }

        #[test]
        fn json_carries_the_failure_signature_matching_the_text_report_grouping() {
            let failure = failure_with(None);
            let wave = Wave {
                failures: vec![failure.clone()],
                ..empty_wave(1)
            };
            let json = wave.json();
            assert_eq!(json["failures"][0]["signature"], json!(failure.signature));
            assert_eq!(
                json["failures"][0]["signature"],
                json!(signature_of(failure.stage, &failure.message))
            );
            let text = report(std::slice::from_ref(&failure), 1, 0.0);
            assert!(text.contains(&format!("  {}", failure.signature)), "{text}");
        }

        /// #7225: pins the `Wave::json` failure-object keys the queue reads.
        #[test]
        fn fuzz_json_failure_object_has_exactly_the_keys_the_queue_reads() {
            const FAILURE_KEYS: [&str; 13] = [
                "forced",
                "handicaps",
                "marks",
                "message",
                "seat",
                "seed",
                "signature",
                "stage",
                "start",
                "step",
                "tier",
                "trace",
                "turn",
            ];
            let trace = StepTrace::after_step(&log_of(7), &[ended(3)]);
            let plain = failure_with(None);
            let run_start = Failure {
                start: StartKind::Run,
                rotation: Some(handicap_for_seed(2).who()),
                ..failure_with(Some(trace))
            };
            let wave = Wave {
                failures: vec![plain, run_start],
                ..empty_wave(2)
            };
            let json = wave.json();
            let failures = json["failures"].as_array().expect("failures is a list");
            assert_eq!(failures.len(), 2, "{json}");
            for failure in failures {
                let mut keys: Vec<&str> = failure
                    .as_object()
                    .expect("a failure is an object")
                    .keys()
                    .map(String::as_str)
                    .collect();
                keys.sort_unstable();
                assert_eq!(keys, FAILURE_KEYS, "{failure}");
                assert!(failure["seed"].is_u64(), "{failure}");
                assert!(
                    failure["message"]
                        .as_str()
                        .is_some_and(|message| !message.is_empty()),
                    "{failure}"
                );
                assert!(
                    failure["signature"]
                        .as_str()
                        .is_some_and(|signature| !signature.is_empty()),
                    "a null signature is the same silent downgrade: {failure}"
                );
                assert_eq!(
                    failure["signature"],
                    json!(signature_of(FailureStage::Invariant, "I21 planted")),
                    "{failure}"
                );
            }
            assert!(failures[0]["trace"].is_null(), "{}", failures[0]);
            assert!(failures[0]["handicaps"].is_null(), "{}", failures[0]);
            assert!(failures[0]["marks"].is_null(), "{}", failures[0]);
            assert!(failures[0]["tier"].is_null(), "{}", failures[0]);
            assert!(failures[0]["seat"].is_null(), "{}", failures[0]);
            let traced = &failures[1]["trace"];
            assert!(traced.is_object(), "{}", failures[1]);
            for key in ["label", "eventCount", "events", "elided"] {
                assert!(traced.get(key).is_some(), "no `{key}` in {}", failures[1]);
            }
            assert!(!failures[1]["handicaps"].is_null(), "{}", failures[1]);
            assert!(!failures[1]["marks"].is_null(), "{}", failures[1]);
            assert!(failures[1]["tier"].is_string(), "{}", failures[1]);
            assert!(failures[1]["seat"].is_string(), "{}", failures[1]);
        }

        #[test]
        fn the_regress_failure_line_prints_the_trace_when_there_is_one() {
            let record = sound(1);
            let trace = StepTrace::after_step(&log_of(7), &[ended(3)]);
            let traced = regress_failure_line("r1", &record, &failure_with(Some(trace.clone())));
            for line in trace.lines() {
                assert!(traced.contains(&line), "{traced}");
            }
            assert!(
                traced.contains("actions: I21 planted\n  trace: step 7\n"),
                "{traced}"
            );
            assert!(
                traced.ends_with(&format!("\n  found: {}", record.found)),
                "{traced}"
            );
            let plain = regress_failure_line("r1", &record, &failure_with(None));
            assert!(plain.contains("actions: I21 planted\n  found: "), "{plain}");
        }
    }

    mod fuzz_regression_corpus {
        use super::*;
        use jackioh_cards::CATALOG_VERSION;
        use std::collections::BTreeSet;

        pub(super) fn sound(seed: u32) -> CorpusRecord {
            CorpusRecord {
                seed,
                catalog_version: CATALOG_VERSION.to_string(),
                decks: decks_for_seed(seed),
                start: StartKind::Plain,
                dealt: None,
                last_boards: None,
                glitch_boards: None,
                handicaps: None,
                deck_marks: None,
                jlards: None,
                endings: false,
                handicapped: false,
                format: None,
                found: "a test's record".to_string(),
                retired: None,
            }
        }

        fn sound_jlards(seed: u32) -> CorpusRecord {
            CorpusRecord {
                decks: (Vec::new(), Vec::new()),
                start: StartKind::Jlards,
                jlards: Some(JlardsSetup::default()),
                ..sound(seed)
            }
        }

        fn sound_run(seed: u32) -> CorpusRecord {
            let setup = GameSetup {
                start: StartKind::Run,
                ..GameSetup::plain(seed)
            };
            let decks = setup.decks(0);
            let options = setup.create_options(decks.clone());
            CorpusRecord {
                decks,
                start: StartKind::Run,
                handicaps: options.handicaps,
                deck_marks: options.deck_marks,
                ..sound(seed)
            }
        }

        /// The record a handicapped-wave failure of `seed` prints, with its live deal.
        fn sound_handicapped(seed: u32) -> CorpusRecord {
            let setup = GameSetup::handicapped(seed);
            let decks = setup.decks(0);
            let options = setup.create_options(decks.clone());
            CorpusRecord {
                decks,
                start: setup.start,
                dealt: options.dealt,
                last_boards: options.last_boards,
                glitch_boards: options.glitch_boards,
                handicaps: options.handicaps,
                deck_marks: options.deck_marks,
                endings: setup.endings,
                handicapped: true,
                ..sound(seed)
            }
        }

        fn first_handicapped_seed_drawing(start: StartKind) -> u32 {
            const SEARCHED: u32 = 200;
            (1..=SEARCHED)
                .find(|seed| GameSetup::handicapped(*seed).start == start)
                .unwrap_or_else(|| panic!("no handicapped seed of 1..={SEARCHED} draws {}", start.as_str()))
        }

        #[test]
        fn a_handicapped_record_replays_the_handicapped_wave_s_own_game() {
            /// Picked for a short game.
            const SEED: u32 = 11;
            register_all();
            let setup = GameSetup::handicapped(SEED);
            assert_eq!((setup.start, setup.endings), (StartKind::Plain, false));
            let record = sound_handicapped(SEED);
            assert_eq!(lint_record(&record), Vec::<String>::new());
            assert_eq!(
                lint_record(&sound_handicapped(first_handicapped_seed_drawing(StartKind::Run))),
                Vec::<String>::new()
            );

            let rotation = handicap_for_seed(SEED);
            let failure = Failure {
                seed: SEED,
                rotation: Some(rotation.who()),
                start: record.start,
                endings: record.endings,
                stage: FailureStage::Replay,
                signature: String::new(),
                message: "it broke".into(),
                decks: Box::new(record.decks.clone()),
                forced: Vec::new(),
                turn: 2,
                radiant: 0,
                actions: 1,
                trace: None,
            };
            let text = report(std::slice::from_ref(&failure), 1, 0.0);
            assert!(text.contains("\n  \"handicapped\": true,\n"), "{text}");
            assert!(
                text.contains(&format!("\n  \"handicaps\": {},\n", json!(record.handicaps))),
                "{text}"
            );

            let replayed = replay_record(&record).unwrap_or_else(|failure| panic!("{}", failure.message));
            let live = fuzz_handicap_seed(SEED, &Forcing::default())
                .unwrap_or_else(|failure| panic!("{}", failure.message));
            assert_eq!(replayed.hash, live.hash);

            let cases: Vec<(CorpusRecord, &str)> = vec![
                (
                    CorpusRecord {
                        handicapped: false,
                        ..record.clone()
                    },
                    "plain start cannot set handicaps",
                ),
                (
                    CorpusRecord {
                        handicaps: None,
                        ..record.clone()
                    },
                    "a handicapped record requires handicaps",
                ),
                (
                    CorpusRecord {
                        handicaps: record.handicaps.clone().map(|mut handicaps| {
                            let other = PLAYER_IDS
                                .into_iter()
                                .find(|player| *player != rotation.seat)
                                .expect("two seats");
                            *handicaps.slot(other) = Some(rotation.handicap);
                            handicaps
                        }),
                        ..record.clone()
                    },
                    "alone",
                ),
                (
                    CorpusRecord {
                        decks: decks_for_seed(SEED),
                        ..record.clone()
                    },
                    "its handicap's deckSize",
                ),
            ];
            for (case, expected) in cases {
                let problems = lint_record(&case);
                assert!(
                    problems.iter().any(|problem| problem.contains(expected)),
                    "{expected}: {problems:?}"
                );
            }
        }

        #[test]
        fn a_jlards_record_replays_the_jlards_wave_s_own_game() {
            /// Picked for a short game.
            const SEED: u32 = 1;
            register_all();
            let record = sound_jlards(SEED);
            assert_eq!(lint_record(&record), Vec::<String>::new());
            let replayed = replay_record(&record).unwrap_or_else(|failure| panic!("{}", failure.message));
            assert_eq!(replayed.start, StartKind::Jlards);
            let live = run_seed(&GameSetup::jlards(SEED), (Vec::new(), Vec::new()), reduce)
                .unwrap_or_else(|failure| panic!("{}", failure.message));
            assert_eq!(replayed.hash, live.hash);
            let options = record.create_options();
            assert_eq!(options.jlards, Some(JlardsSetup::default()));
            assert!(options.decks.0.is_empty() && options.decks.1.is_empty());
        }

        #[test]
        fn a_jlards_record_lints_its_edition_and_empty_decks() {
            register_all();
            let missing = CorpusRecord {
                jlards: None,
                ..sound_jlards(1)
            };
            assert!(
                lint_record(&missing)
                    .iter()
                    .any(|problem| problem.contains("jlards start requires jlards")),
                "{:?}",
                lint_record(&missing)
            );
            let misplaced = CorpusRecord {
                jlards: Some(JlardsSetup::default()),
                ..sound(1)
            };
            assert!(
                lint_record(&misplaced)
                    .iter()
                    .any(|problem| problem.contains("plain start cannot set jlards")),
                "{:?}",
                lint_record(&misplaced)
            );
            let dealt = CorpusRecord {
                decks: decks_for_seed(1),
                ..sound_jlards(1)
            };
            assert!(
                lint_record(&dealt)
                    .iter()
                    .any(|problem| problem.contains("deals its own decks")),
                "{:?}",
                lint_record(&dealt)
            );
            let handicapped = CorpusRecord {
                handicapped: true,
                ..sound_jlards(1)
            };
            assert!(
                lint_record(&handicapped)
                    .iter()
                    .any(|problem| problem.contains("never handicapped")),
                "{:?}",
                lint_record(&handicapped)
            );
            let stale = CorpusRecord {
                jlards: Some(JlardsSetup {
                    edition: JLARDS_EDITION + 1,
                    ..JlardsSetup::default()
                }),
                ..sound_jlards(1)
            };
            assert!(
                lint_record(&stale)
                    .iter()
                    .any(|problem| problem.contains("edition")),
                "{:?}",
                lint_record(&stale)
            );
            let retired = CorpusRecord {
                retired: Some("edition 1 retired".to_string()),
                ..stale
            };
            assert_eq!(lint_record(&retired), Vec::<String>::new());
        }

        #[test]
        fn a_record_replays_its_pinned_decks_whatever_cards_join_the_live_pool() {
            /// Picked for short games.
            const SEED: u32 = 41;
            const EXTRA_CARDS: usize = 3;
            register_all();
            let setup = GameSetup::gate(SEED);
            assert_eq!(
                (setup.start, setup.endings, setup.format),
                (StartKind::Plain, false, None)
            );
            let before = FUZZ_POOL[..FUZZ_POOL.len() - EXTRA_CARDS].to_vec();
            let record = CorpusRecord {
                decks: decks_for_seed_from(SEED, &before),
                ..sound(SEED)
            };
            assert_eq!(lint_record(&record), Vec::<String>::new());
            assert_ne!(decks_for_seed(SEED), record.decks);
            let replay = || replay_record(&record).unwrap_or_else(|failure| panic!("{}", failure.message));
            let first = replay();
            assert_eq!(first.hash, replay().hash);
            let live =
                fuzz_seed(SEED, &Forcing::default()).unwrap_or_else(|failure| panic!("{}", failure.message));
            assert_ne!(first.hash, live.hash);
        }

        #[test]
        fn the_lint_passes_a_sound_record_and_names_each_malformed_one() {
            register_all();
            assert_eq!(lint_record(&sound(1)), Vec::<String>::new());
            assert_eq!(lint_record(&sound_run(1)), Vec::<String>::new());
            let token = CATALOG
                .iter()
                .find(|(_, def)| def.is_token())
                .map(|(id, _)| id.clone())
                .unwrap_or_default();
            let short = format!("p1 deck holds {}", DECK_SIZE - 1);
            let cases: Vec<(CorpusRecord, &str)> = vec![
                (CorpusRecord { seed: 0, ..sound(1) }, "seed must be"),
                (
                    CorpusRecord {
                        catalog_version: "v9.9.9".to_string(),
                        ..sound(1)
                    },
                    "catalogVersion",
                ),
                (
                    CorpusRecord {
                        found: " ".to_string(),
                        ..sound(1)
                    },
                    "found is empty",
                ),
                (
                    {
                        let mut record = sound(1);
                        record.decks.0.pop();
                        record
                    },
                    &short,
                ),
                (
                    {
                        let mut record = sound(1);
                        record.decks.1[0] = record.decks.0[0].clone();
                        record
                    },
                    "twice",
                ),
                (
                    {
                        let mut record = sound(1);
                        record.decks.0[0] = "core-gone".to_string();
                        record
                    },
                    "mark the record retired",
                ),
                (
                    {
                        let mut record = sound(1);
                        record.decks.0[0] = token;
                        record
                    },
                    "Token",
                ),
                (
                    CorpusRecord {
                        retired: Some(String::new()),
                        ..sound(1)
                    },
                    "retired is empty",
                ),
                (
                    CorpusRecord {
                        start: StartKind::Dealt,
                        ..sound(1)
                    },
                    "dealt start requires dealt",
                ),
                (
                    CorpusRecord {
                        start: StartKind::LastBoards,
                        ..sound(1)
                    },
                    "last-boards start requires lastBoards",
                ),
                (
                    CorpusRecord {
                        start: StartKind::GlitchBoards,
                        ..sound(1)
                    },
                    "glitch-boards start requires glitchBoards",
                ),
                (
                    CorpusRecord {
                        start: StartKind::Run,
                        handicaps: None,
                        ..sound_run(1)
                    },
                    "run start requires handicaps",
                ),
                (
                    CorpusRecord {
                        handicaps: Some(PerPlayerOpt::default()),
                        ..sound_run(1)
                    },
                    "run start requires handicaps for p1 and p2",
                ),
                (
                    CorpusRecord {
                        deck_marks: Some(PerPlayerOpt::default()),
                        ..sound_run(1)
                    },
                    "run start requires deckMarks for p1 and p2",
                ),
                (
                    CorpusRecord {
                        dealt: Some(vec![PlayerId::P1]),
                        ..sound(1)
                    },
                    "plain start cannot set dealt",
                ),
                (
                    CorpusRecord {
                        start: StartKind::Dealt,
                        dealt: Some(vec![PlayerId::P1, PlayerId::P1]),
                        ..sound(1)
                    },
                    "dealt must be",
                ),
                (
                    {
                        let mut record = sound_run(1);
                        record
                            .decks
                            .0
                            .truncate(usize::try_from(RUN_START_DECK_MIN - 1).unwrap_or_default());
                        record
                    },
                    "outside RUN_START_DECK_MIN",
                ),
                (
                    {
                        let mut record = sound_run(1);
                        record.decks.1 = FUZZ_POOL
                            .iter()
                            .take(usize::try_from(RUN_START_DECK_MAX + 1).unwrap_or(usize::MAX))
                            .cloned()
                            .collect();
                        record
                    },
                    "outside RUN_START_DECK_MIN",
                ),
                (
                    {
                        let mut record = sound_run(1);
                        let mut marks = record.deck_marks.take().unwrap_or_default();
                        *marks.slot(PlayerId::P1) = Some(vec![DeckMark {
                            index: record.decks.0.len(),
                            radiant: true,
                            upgrades: 0,
                        }]);
                        record.deck_marks = Some(marks);
                        record
                    },
                    "deck mark index",
                ),
                (
                    {
                        let mut record = sound_run(1);
                        let mut handicaps = record.handicaps.take().unwrap_or_default();
                        handicaps
                            .get_mut(PlayerId::P1)
                            .expect("a run record handicaps p1")
                            .hero_armor = Some(-1);
                        record.handicaps = Some(handicaps);
                        record
                    },
                    "heroArmor",
                ),
                (
                    CorpusRecord {
                        start: StartKind::LastBoards,
                        last_boards: Some((
                            vec![LastBoardEntry {
                                def_id: "core-gone".to_string(),
                                radiant: false,
                            }],
                            Vec::new(),
                        )),
                        ..sound(1)
                    },
                    "never edit its boards",
                ),
                (
                    CorpusRecord {
                        start: StartKind::GlitchBoards,
                        glitch_boards: Some((
                            vec![LastBoardEntry {
                                def_id: format!("{BOARD_FUSED_HEAD}{}+core-gone", FUSABLE_UNITS[0]),
                                radiant: true,
                            }],
                            Vec::new(),
                        )),
                        ..sound(1)
                    },
                    "never edit its boards",
                ),
            ];
            for (record, phrase) in cases {
                let problems = lint_record(&record).join("\n");
                assert!(
                    problems.contains(phrase),
                    "expected \"{phrase}\" in: {problems:?}"
                );
            }
            let mut retired = sound(1);
            retired.decks.0[0] = "core-gone".to_string();
            retired.retired = Some("core-gone left the catalog".to_string());
            assert_eq!(lint_record(&retired), Vec::<String>::new());

            let mut retired_board = sound(1);
            retired_board.start = StartKind::LastBoards;
            retired_board.last_boards = Some((
                vec![LastBoardEntry {
                    def_id: "core-gone".to_string(),
                    radiant: false,
                }],
                Vec::new(),
            ));
            retired_board.retired = Some("core-gone left the catalog".to_string());
            assert_eq!(lint_record(&retired_board), Vec::<String>::new());

            let retired_run = || {
                let mut record = sound_run(1);
                record.decks.0[0] = "core-gone".to_string();
                record.retired = Some("core-gone left the catalog".to_string());
                record
            };
            let retired_cases = [
                (
                    {
                        let mut record = retired_run();
                        record
                            .handicaps
                            .as_mut()
                            .and_then(|handicaps| handicaps.get_mut(PlayerId::P1))
                            .expect("a run record handicaps p1")
                            .hero_armor = Some(-1);
                        record
                    },
                    "heroArmor",
                ),
                (
                    {
                        let mut record = retired_run();
                        record
                            .handicaps
                            .as_mut()
                            .and_then(|handicaps| handicaps.get_mut(PlayerId::P1))
                            .expect("a run record handicaps p1")
                            .deck_size += 1;
                        record
                    },
                    "its handicap",
                ),
                (
                    {
                        let mut record = retired_run();
                        record.deck_marks.as_mut().expect("a run record sets marks").p1 =
                            Some(vec![DeckMark {
                                index: record.decks.0.len(),
                                radiant: true,
                                upgrades: 0,
                            }]);
                        record
                    },
                    "deck mark index",
                ),
                (
                    {
                        let mut record = retired_run();
                        record.deck_marks.as_mut().expect("a run record sets marks").p1 = Some(vec![
                            DeckMark {
                                index: 0,
                                radiant: true,
                                upgrades: 0,
                            },
                            DeckMark {
                                index: 0,
                                radiant: false,
                                upgrades: 1,
                            },
                        ]);
                        record
                    },
                    "two deck marks name index",
                ),
                (
                    {
                        let mut record = retired_run();
                        record.deck_marks.as_mut().expect("a run record sets marks").p1 =
                            Some(vec![DeckMark {
                                index: 0,
                                radiant: false,
                                upgrades: -1,
                            }]);
                        record
                    },
                    "deck mark upgrades",
                ),
            ];
            for (record, phrase) in retired_cases {
                let problems = lint_record(&record).join("\n");
                assert!(
                    problems.contains(phrase),
                    "expected retired record problem {phrase:?} in {problems:?}"
                );
            }
        }

        #[test]
        fn a_retired_record_whose_ids_still_resolve_is_told_to_drop_the_marker() {
            register_all();
            let record = CorpusRecord {
                retired: Some("all ids still ship".to_string()),
                ..sound(1)
            };
            assert_eq!(
                lint_record(&record),
                ["retired but every id still resolves: drop the marker"]
            );
        }

        #[test]
        fn a_corpus_file_of_the_wrong_shape_does_not_parse() {
            let record = sound(1);
            let fields = serde_json::json!({
                "seed": record.seed,
                "catalogVersion": record.catalog_version,
                "decks": record.decks,
                "found": record.found,
            });
            let parses = |value: &serde_json::Value| serde_json::from_str::<CorpusRecord>(&value.to_string());
            let legacy = parses(&fields).expect("legacy records still parse");
            assert_eq!(legacy, record.clone());
            assert_eq!(legacy.start, StartKind::Plain);
            assert!(!legacy.endings);

            let mut missing = fields.clone();
            missing
                .as_object_mut()
                .map(|object| object.remove("catalogVersion"));
            assert!(parses(&missing).is_err());

            let mut three = fields.clone();
            three["decks"] = serde_json::json!([record.decks.0, record.decks.1, record.decks.0]);
            assert!(parses(&three).is_err());

            let mut unknown = fields;
            unknown["log"] = serde_json::json!([]);
            assert!(parses(&unknown).is_err());
        }

        #[test]
        fn regress_reproduce_names_record_and_replay() {
            let (records, problems) =
                read_corpus(Path::new(CORPUS_DIR)).unwrap_or_else(|error| panic!("{error:#}"));
            assert_eq!(problems, Vec::<String>::new(), "{}", problems.join("\n"));
            let (name, record) = records.first().expect("the corpus holds a record");
            let mut gate = record.clone();
            gate.handicapped = false;
            let line = regress_reproduce(&(name.clone(), gate.clone()));
            assert_eq!(
                line,
                format!(
                    "crates/tools/fuzz-corpus/{name}: cargo jackioh fuzz --from {} --seeds 1",
                    gate.seed
                )
            );
            let mut handicapped = gate;
            handicapped.handicapped = true;
            let line = regress_reproduce(&(name.clone(), handicapped.clone()));
            assert!(line.ends_with(&format!("--from {} --seeds 1 --handicap", handicapped.seed)));
            let jlards = sound_jlards(3);
            let line = regress_reproduce(&("seed-3-jlards.json".to_string(), jlards));
            assert!(line.ends_with("--from 3 --seeds 1 --jlards"), "{line}");
        }

        #[test]
        #[ignore = "daily: replays every record; the_corpus_records_a_pull_request_adds_or_edits_lint_clean_and_replay lints them all and replays the touched ones per pull request"]
        fn the_checked_in_corpus_lints_clean_and_every_record_replays() {
            let regress = regress(Path::new(CORPUS_DIR)).unwrap_or_else(|error| panic!("{error:#}"));
            assert_eq!(
                regress.failed,
                Vec::<String>::new(),
                "{}",
                regress.failed.join("\n")
            );
            assert!(!regress.lines.is_empty());
        }

        #[test]
        fn a_corpus_record_replays_its_pinned_dealt_seats() {
            /// Picked for short games.
            const SEED: u32 = 17;
            register_all();
            let (records, problems) =
                read_corpus(Path::new(CORPUS_DIR)).unwrap_or_else(|error| panic!("{error:#}"));
            assert_eq!(problems, Vec::<String>::new(), "{}", problems.join("\n"));
            let seed_8 = records
                .iter()
                .find(|(_, record)| record.seed == 8)
                .map(|(_, record)| record)
                .expect("the checked-in corpus keeps seed 8");
            assert_eq!(seed_8.start, StartKind::Dealt);
            assert_eq!(seed_8.dealt, Some(vec![PlayerId::P1, PlayerId::P2]));
            assert!(!seed_8.endings);
            let record = CorpusRecord {
                start: StartKind::Dealt,
                dealt: Some(vec![PlayerId::P1, PlayerId::P2]),
                ..sound(SEED)
            };
            assert_eq!(lint_record(&record), Vec::<String>::new());
            let replayed = replay_record(&record).unwrap_or_else(|failure| panic!("{}", failure.message));
            assert_eq!(replayed.start, StartKind::Dealt);
            let mut p1_only = record;
            p1_only.dealt = Some(vec![PlayerId::P1]);
            let p1_only = replay_record(&p1_only).unwrap_or_else(|failure| panic!("{}", failure.message));
            assert_ne!(
                replayed.hash, p1_only.hash,
                "replay_record ignored the pinned dealt seats"
            );

            let seed_3760 = records
                .iter()
                .find(|(_, record)| record.seed == 3760)
                .map(|(_, record)| record)
                .expect("the checked-in corpus keeps seed 3760");
            assert_eq!(seed_3760.start, StartKind::Plain);
            assert!(seed_3760.endings);
        }

        #[test]
        fn the_corpus_records_a_pull_request_adds_or_edits_lint_clean_and_replay() {
            let touched = match crate::changed::corpus_since_base(&crate::patches::repo_root()) {
                Ok(touched) => touched,
                Err(note) => {
                    println!("[fuzz regress] {note}; no touched corpus record to replay");
                    return;
                }
            };
            record_panic_locations();
            register_all();
            let (records, problems) =
                read_corpus(Path::new(CORPUS_DIR)).unwrap_or_else(|error| panic!("{error:#}"));
            let failed = touched_record_failures(&touched, &records, &problems, |(name, record)| {
                replay_record(record)
                    .err()
                    .map(|failure| regress_failure_line(name, record, &failure))
            });
            println!(
                "[fuzz regress] {} touched corpus record(s), {} record(s) linted",
                touched.len(),
                records.len()
            );
            assert_eq!(failed, Vec::<String>::new(), "{}", failed.join("\n"));
        }

        #[test]
        fn a_touched_record_fails_by_its_name_and_an_untouched_or_retired_one_is_not_replayed() {
            register_all();
            let (records, _) = read_corpus(Path::new(CORPUS_DIR)).unwrap_or_else(|error| panic!("{error:#}"));
            let mut records: Vec<NamedRecord> = records.into_iter().take(3).collect();
            assert_eq!(records.len(), 3, "the checked-in corpus keeps three records");
            records[2].1.retired = Some("core-gone left the catalog".to_string());
            let names: Vec<String> = records.iter().map(|(name, _)| name.clone()).collect();
            let replayed = RefCell::new(Vec::new());
            let refuse = |(name, _): &NamedRecord| {
                replayed.borrow_mut().push(name.clone());
                Some(format!("{name}: no longer replays"))
            };

            let none = touched_record_failures(&BTreeSet::new(), &records, &[], refuse);
            assert!(
                none.is_empty() && replayed.borrow().is_empty(),
                "nothing touched replays nothing"
            );

            let touched = BTreeSet::from([names[0].clone(), names[2].clone()]);
            let failed = touched_record_failures(&touched, &records, &[], refuse);
            assert_eq!(failed, [format!("{}: no longer replays", names[0])]);
            assert_eq!(
                *replayed.borrow(),
                [names[0].clone()],
                "the untouched and the retired record are not replayed"
            );

            replayed.borrow_mut().clear();
            let problems = [
                format!("{}: not a corpus record", names[0]),
                format!("{}: a lint", names[1]),
            ];
            let failed = touched_record_failures(&touched, &records, &problems, refuse);
            assert_eq!(
                failed, problems,
                "a touched record's lint and an untouched record's lint both fail it, before any replay"
            );
            assert!(replayed.borrow().is_empty());
        }

        #[test]
        fn an_untouched_records_lint_fails_a_pull_request_that_touches_no_record() {
            register_all();
            let (records, _) = read_corpus(Path::new(CORPUS_DIR)).unwrap_or_else(|error| panic!("{error:#}"));
            let records: Vec<NamedRecord> = records.into_iter().take(1).collect();
            assert_eq!(records.len(), 1, "the checked-in corpus keeps a record");
            let name = records[0].0.clone();
            let replayed = RefCell::new(Vec::new());
            let refuse = |(name, _): &NamedRecord| {
                replayed.borrow_mut().push(name.clone());
                Some(format!("{name}: no longer replays"))
            };
            let problems = [format!(
                "{name}: \"core-gone\" names no catalog card: mark the record retired, never edit its decks"
            )];
            let failed = touched_record_failures(&BTreeSet::new(), &records, &problems, refuse);
            assert_eq!(failed, problems);
            assert!(replayed.borrow().is_empty());
        }

        #[test]
        fn a_corpus_record_uses_its_pinned_endings_channel_flag() {
            /// Walked from a short game: the channel acts by chance, so a seed's two games may match.
            const SEEDS: std::ops::RangeInclusive<u32> = 34..=43;
            register_all();
            let (records, problems) =
                read_corpus(Path::new(CORPUS_DIR)).unwrap_or_else(|error| panic!("{error:#}"));
            assert_eq!(problems, Vec::<String>::new(), "{}", problems.join("\n"));
            let record = records
                .iter()
                .find(|(_, record)| record.seed == 3760)
                .map(|(_, record)| record)
                .expect("the checked-in corpus keeps seed 3760");
            assert!(record.endings);
            let hash = |seed: u32, endings: bool| {
                replay_record(&CorpusRecord {
                    endings,
                    ..sound(seed)
                })
                .unwrap_or_else(|failure| panic!("{}", failure.message))
                .hash
            };
            // No assertion on the terminal reason: a channel game ending through the channel is chance
            // (ENDINGS_END_CHANCE per step). The hash comparison proves replay_record uses record.endings.
            assert!(
                SEEDS
                    .into_iter()
                    .any(|seed| hash(seed, true) != hash(seed, false)),
                "replay_record ignored record.endings"
            );
        }

        #[test]
        fn a_corpus_record_uses_its_pinned_run_handicaps_and_deck_marks() {
            register_all();
            let mut record = sound_run(1);
            record
                .handicaps
                .as_mut()
                .and_then(|handicaps| handicaps.get_mut(PlayerId::P1))
                .expect("a run record handicaps p1")
                .hero_armor = Some(7);
            record.deck_marks.as_mut().expect("a run record sets marks").p1 = Some(vec![DeckMark {
                index: 0,
                radiant: true,
                upgrades: 1,
            }]);
            assert_eq!(lint_record(&record), Vec::<String>::new());
            let pinned = replay_record(&record).unwrap_or_else(|failure| panic!("{}", failure.message));
            assert_eq!(pinned.start, StartKind::Run);

            let mut other_handicap = record.clone();
            other_handicap
                .handicaps
                .as_mut()
                .and_then(|handicaps| handicaps.get_mut(PlayerId::P1))
                .expect("a run record handicaps p1")
                .hero_armor = Some(8);
            assert_eq!(lint_record(&other_handicap), Vec::<String>::new());
            let other_handicap =
                replay_record(&other_handicap).unwrap_or_else(|failure| panic!("{}", failure.message));
            assert_ne!(
                pinned.hash, other_handicap.hash,
                "replay_record ignored the pinned handicaps"
            );

            let mut no_marks = record;
            no_marks.deck_marks.as_mut().expect("a run record sets marks").p1 = Some(Vec::new());
            assert_eq!(lint_record(&no_marks), Vec::<String>::new());
            let no_marks = replay_record(&no_marks).unwrap_or_else(|failure| panic!("{}", failure.message));
            assert_ne!(
                pinned.hash, no_marks.hash,
                "replay_record ignored the pinned deck marks"
            );
        }
    }

    mod fuzz_handicapped_games_r180_r184_r187 {
        use super::*;

        #[test]
        fn r183_the_rotation_covers_medium_and_hard_on_both_seats() {
            let seen: IndexSet<String> = [1, 2, 3, 4]
                .into_iter()
                .map(|seed| {
                    let rotation = handicap_for_seed(seed);
                    format!("{}:{}", rotation.tier, rotation.seat)
                })
                .collect();
            let mut seen: Vec<String> = seen.into_iter().collect();
            seen.sort();
            assert_eq!(seen, vec!["hard:p1", "hard:p2", "medium:p1", "medium:p2"]);
        }

        #[test]
        #[ignore = "daily: 20 seeds; r180_a_handicapped_seed_plays_through_its_wave_and_replays plays one per pull request"]
        fn r180_seeds_with_one_seat_on_medium_or_hard_no_throw_a_real_ending_and_a_replay_that_matches() {
            let from = first_seed(None);
            let size = wave_size(None);
            let wave = play_handicap_wave_at(Strides::EVERY_STATE, from, size, &Forcing::default());
            assert_eq!(wave.strides, Strides::EVERY_STATE);
            print!("{}", wave.summary());
            let detail = if wave.failures.is_empty() {
                String::new()
            } else {
                report(&wave.failures, size, wave.elapsed_ms)
            };
            assert_eq!(wave.failures.len(), 0, "{detail}");
        }

        /// One seed of the wave the daily test above plays 20 of.
        #[test]
        fn r180_a_handicapped_seed_plays_through_its_wave_and_replays() {
            let wave = play_handicap_wave_at(Strides::EVERY_STATE, 1, 1, &Forcing::default());
            assert_eq!(wave.strides, Strides::EVERY_STATE);
            assert!(wave.failures.is_empty(), "{}", report(&wave.failures, 1, 0.0));
        }

        #[test]
        fn a_game_setup_names_the_streams_and_handicaps_each_wave_has_always_played_under() {
            let gate = GameSetup::gate(7);
            assert_eq!(gate.stream(""), "jackioh-fuzz-7");
            assert_eq!(gate.stream("policy-"), "jackioh-fuzz-policy-7");
            assert_eq!(gate.stream("policy-order-"), "jackioh-fuzz-policy-order-7");
            assert_eq!(gate.stream("checkpoint-"), "jackioh-fuzz-checkpoint-7");
            assert_eq!(gate.handicaps(), None);

            // Seed 7 is Hard (odd), on p2 (7 / 2 = 3 is odd).
            let handicapped = GameSetup::handicapped(7);
            assert_eq!(handicapped.stream(""), "jackioh-fuzz-handicap-7");
            assert_eq!(handicapped.stream("policy-"), "jackioh-fuzz-handicap-policy-7");
            assert_eq!(
                handicapped.stream("policy-order-"),
                "jackioh-fuzz-handicap-policy-order-7"
            );
            assert_eq!(
                handicapped.stream("checkpoint-"),
                "jackioh-fuzz-handicap-checkpoint-7"
            );
            let handicaps = handicapped.handicaps().expect("a handicapped game has handicaps");
            assert_eq!(handicaps.p1, None);
            assert_eq!(handicaps.p2, Some(AI_DIFFICULTY[Difficulty::Hard]));
        }

        #[test]
        fn a_handicapped_game_that_ends_outside_over_fails_in_the_termination_stage() {
            register_all();
            let _preview = preview_every_set();
            let setup = GameSetup::handicapped(2);
            let SeedHandicap { seat, handicap, .. } = handicap_for_seed(2);
            let decks = handicap_decks_for_seed(2, seat, &handicap);
            let mut run = play_game(&setup, decks, reduce)
                .unwrap_or_else(|failure| panic!("[{}] {}", failure.stage.as_str(), failure.message));
            assert_eq!(run.state.phase, Phase::Over);
            assert_eq!(
                check_termination(&setup, &run)
                    .err()
                    .map(|failure| failure.message),
                None
            );
            run.state.phase = Phase::Main;
            let failure = check_termination(&setup, &run)
                .expect_err("a finished game still in the main phase must fail");
            assert_eq!(failure.stage, FailureStage::Termination, "{}", failure.message);
            assert!(
                failure
                    .message
                    .contains("finished in phase \"main\" rather than \"over\""),
                "{}",
                failure.message
            );
        }

        #[test]
        fn a_handicapped_wave_prints_as_one_json_object_with_each_failure_s_tier_and_seat() {
            let wave = play_handicap_wave(1, 2, &Forcing::default());
            let json = wave.json();
            assert_eq!(json["from"], json!(1));
            assert_eq!(json["ran"], json!(2));
            assert_eq!(json["bounds"]["events"], json!(GROWTH_EVENTS_BOUND));
            assert!(json["heaviest"]["events"].is_array(), "{json}");
            assert_eq!(json["failures"], json!([]), "{json}");
            // The handicapped wave reports its coverage as the gate does.
            assert!(
                json["coverage"]["dealt"].as_u64().is_some_and(|dealt| dealt > 0),
                "{json}"
            );
            assert!(json["coverage"]["neverPlayed"].is_array(), "{json}");

            let failure = Failure {
                seed: 1,
                rotation: Some(handicap_for_seed(1).who()),
                start: StartKind::Plain,
                endings: false,
                stage: FailureStage::Growth,
                signature: String::new(),
                message: "step 3 grew".into(),
                decks: Box::new((Vec::new(), Vec::new())),
                forced: Vec::new(),
                turn: 4,
                radiant: 0,
                actions: 3,
                trace: None,
            };
            let failed = Wave {
                failures: vec![
                    failure.clone(),
                    Failure {
                        rotation: None,
                        ..failure
                    },
                ],
                ..wave
            };
            let json = failed.json();
            assert_eq!(json["failures"][0]["tier"], json!("hard"));
            assert_eq!(json["failures"][0]["seat"], json!("p1"));
            assert_eq!(json["failures"][0]["stage"], json!("growth"));
            assert!(json["failures"][1]["tier"].is_null(), "{json}");
            assert!(json["failures"][1]["seat"].is_null(), "{json}");
        }

        #[test]
        fn r679_seed_4679_whose_glitch_voids_the_match_passes() {
            // The daily run's handicapped seed a Glitch voided at 96b68c9 (#1055).
            if let Err(failure) = fuzz_handicap_seed(4679, &Forcing::default()) {
                panic!("[{}] {}", failure.stage.as_str(), failure.message);
            }
        }
    }

    mod fuzz_starting_states {
        use super::*;

        /// The seeds CI's `cargo jackioh fuzz --seeds 200` plays.
        const CI_SEEDS: u32 = 200;

        /// How many seeds the tests that plant a card try.
        const PLANTED_SEEDS: u32 = 20;

        /// C+ #29 Portal to the Past, which reads the last board (R417, R564).
        const PORTAL: &str = "classicplus-029";

        /// The first seed of `1..=CI_SEEDS` whose gate game draws `start`.
        fn first_seed_drawing(start: StartKind) -> u32 {
            (1..=CI_SEEDS)
                .find(|seed| GameSetup::gate(*seed).start == start)
                .unwrap_or_else(|| panic!("no seed of 1..={CI_SEEDS} draws {}", start.as_str()))
        }

        /// The three setup inputs `options` sets, in the order dealt, last boards, Glitch boards.
        fn inputs_set(options: &CreateGameOptions) -> (bool, bool, bool) {
            (
                options.dealt.is_some(),
                options.last_boards.is_some(),
                options.glitch_boards.is_some(),
            )
        }

        #[test]
        fn ci_s_seeds_draw_every_start_in_both_waves_and_a_plain_setup_draws_none() {
            let waves: [fn(u32) -> GameSetup; 2] = [GameSetup::gate, GameSetup::handicapped];
            for wave in waves {
                let drawn: IndexSet<&str> = (1..=CI_SEEDS).map(|seed| wave(seed).start.as_str()).collect();
                for start in START_KINDS {
                    assert!(drawn.contains(start.as_str()), "no seed draws {}", start.as_str());
                }
            }
            assert_eq!(GameSetup::gate(7).stream("start-"), "jackioh-fuzz-start-7");
            assert_eq!(
                GameSetup::handicapped(7).stream("start-inputs-"),
                "jackioh-fuzz-handicap-start-inputs-7"
            );
            for seed in 1..=CI_SEEDS {
                assert_eq!(GameSetup::plain(seed).start, StartKind::Plain);
            }
        }

        #[test]
        fn each_start_sets_its_own_create_game_input_and_the_fold_takes_the_same() {
            let decks = decks_for_seed(1);
            let plain = GameSetup::plain(1).create_options(decks.clone());
            assert_eq!(inputs_set(&plain), (false, false, false));
            for start in DRAWN_STARTS {
                let setup = GameSetup {
                    start,
                    ..GameSetup::plain(1)
                };
                let options = setup.create_options(decks.clone());
                assert_eq!(options, setup.create_options(decks.clone()), "{}", start.as_str());
                let only = match start {
                    StartKind::Plain => (false, false, false),
                    StartKind::Dealt => (true, false, false),
                    StartKind::LastBoards => (false, true, false),
                    StartKind::GlitchBoards => (false, false, true),
                    StartKind::Run | StartKind::Jlards => (false, false, false),
                };
                assert_eq!(inputs_set(&options), only, "{}", start.as_str());
                let without = CreateGameOptions {
                    dealt: None,
                    last_boards: None,
                    glitch_boards: None,
                    ..options.clone()
                };
                assert_eq!(without, plain, "{}", start.as_str());
                let fold = setup.fold_args(decks.clone(), Vec::new());
                assert_eq!(fold.seed, options.seed);
                assert_eq!(fold.decks, options.decks);
                assert_eq!(fold.dealt, options.dealt, "{}", start.as_str());
                assert_eq!(fold.last_boards, options.last_boards, "{}", start.as_str());
                assert_eq!(fold.glitch_boards, options.glitch_boards, "{}", start.as_str());
            }
        }

        #[test]
        fn a_manufactured_board_holds_field_cards_and_one_fusion_and_create_game_keeps_it_whole() {
            register_all();
            let _preview = preview_every_set();
            let most = usize::try_from(BOARD_MOST_CARDS).unwrap_or(0) + 1;
            for seed in 1..=PLANTED_SEEDS {
                let setup = GameSetup {
                    start: StartKind::LastBoards,
                    ..GameSetup::plain(seed)
                };
                let options = setup.create_options(decks_for_seed(seed));
                let (p1, p2) = options
                    .last_boards
                    .clone()
                    .expect("a last-boards start sets them");
                for board in [&p1, &p2] {
                    assert!(
                        (2..=most).contains(&board.len()),
                        "seed {seed}: {} cards",
                        board.len()
                    );
                    let (fused, cards) = board.split_last().expect("a board holds a fusion");
                    assert!(
                        fused.def_id.starts_with(BOARD_FUSED_HEAD),
                        "seed {seed}: {}",
                        fused.def_id
                    );
                    let ids: IndexSet<&str> = cards.iter().map(|entry| entry.def_id.as_str()).collect();
                    assert_eq!(ids.len(), cards.len(), "seed {seed}: a card twice");
                    for id in ids {
                        let def = CATALOG
                            .get(id)
                            .unwrap_or_else(|| panic!("seed {seed}: {id} is no card"));
                        assert_ne!(def.type_, CardType::Spell, "seed {seed}: {id}");
                    }
                }
                let kept = create_game(&options)
                    .last_boards
                    .expect("create_game freezes the boards");
                assert_eq!(kept.p1, Some(p1), "seed {seed}: R564 drops nothing");
                assert_eq!(kept.p2, Some(p2), "seed {seed}: R564 drops nothing");
            }
        }

        #[test]
        #[ignore = "daily: a second game from each start; a_seed_played_alone_starts_from_the_start_it_draws_in_its_wave plays one from each per pull request"]
        fn a_game_from_each_start_plays_monitor_clean_and_folds_back_to_its_live_hash() {
            register_all();
            for start in DRAWN_STARTS {
                let setup = GameSetup {
                    start,
                    strides: Strides::EVERY_STATE,
                    ..GameSetup::plain(1)
                };
                let passed = run_seed(&setup, decks_for_seed(1), reduce).unwrap_or_else(|failure| {
                    panic!(
                        "{}: [{}] {}",
                        start.as_str(),
                        failure.stage.as_str(),
                        failure.message
                    )
                });
                assert_eq!(passed.start, start);
                assert_eq!(passed.strides, Strides::EVERY_STATE);
            }
        }

        #[test]
        fn each_start_changes_the_game_it_creates() {
            register_all();
            let _preview = preview_every_set();
            let plain = hash_state(&create_game(
                &GameSetup::plain(1).create_options(decks_for_seed(1)),
            ));
            for start in DRAWN_STARTS {
                let setup = GameSetup {
                    start,
                    ..GameSetup::plain(1)
                };
                let created = create_game(&setup.create_options(decks_for_seed(1)));
                assert_ne!(hash_state(&created), plain, "{} changes nothing", start.as_str());
            }
        }

        #[test]
        #[ignore = "daily: searches up to 20 games for the cast; r417_offers_3_different_cards_of_the_caster_s_own_last_board_never_the_opponent_s casts it, and a_seed_played_alone_starts_from_the_start_it_draws_in_its_wave folds a last-boards game, per pull request"]
        fn a_planted_portal_to_the_past_is_cast_from_a_manufactured_last_board_and_the_game_folds_back() {
            register_all();
            let _preview = preview_every_set();
            let setup = |seed| GameSetup {
                start: StartKind::LastBoards,
                ..GameSetup::plain(seed)
            };
            // A deck takes no duplicate, so p1's first card gives way only when it is not Portal.
            let planted = |seed: u32| {
                let (mut p1, p2) = decks_for_seed(seed);
                if !p1.iter().any(|id| id == PORTAL) {
                    p1[0] = PORTAL.to_string();
                }
                (p1, p2)
            };
            let seed = (1..=PLANTED_SEEDS)
                .find(|seed| {
                    let decks = planted(*seed);
                    let created = create_game(&setup(*seed).create_options(decks.clone()));
                    let portal = created.players[PlayerId::P1]
                        .library
                        .iter()
                        .find(|card| card.def_id == PORTAL)
                        .map(|card| card.id.clone())
                        .expect("p1's library holds Portal at the setup");
                    let run = play_game(&setup(*seed), decks, reduce)
                        .unwrap_or_else(|failure| panic!("seed {seed}: {}", failure.message));
                    run.log.iter().any(|action| {
                        matches!(&action.body, ActionBody::Play { instance_id, .. } if *instance_id == portal)
                    })
                })
                .expect("one of the planted seeds casts Portal to the Past");
            if let Err(failure) = run_seed(&setup(seed), planted(seed), reduce) {
                panic!("seed {seed}: [{}] {}", failure.stage.as_str(), failure.message);
            }
        }

        #[test]
        fn a_seed_played_alone_starts_from_the_start_it_draws_in_its_wave() {
            for start in DRAWN_STARTS {
                let seed = first_seed_drawing(start);
                let wave = play_wave_at(Strides::EVERY_STATE, seed, 1, &Forcing::default());
                assert_eq!(wave.strides, Strides::EVERY_STATE);
                assert!(wave.failures.is_empty(), "{}", report(&wave.failures, 1, 0.0));
                for measure in MEASURES {
                    let heaviest = wave.heaviest.list(measure);
                    assert_eq!(heaviest.len(), 1, "{}", measure.as_str());
                    assert_eq!(heaviest[0].seed, seed, "{}", measure.as_str());
                }
                let counts: Vec<(&str, usize)> = wave.start_counts().collect();
                let expected: Vec<(&str, usize)> = START_KINDS
                    .into_iter()
                    .map(|kind| (kind.as_str(), usize::from(kind == start)))
                    .collect();
                assert_eq!(counts, expected);
                let name = start.as_str();
                assert!(
                    wave.summary().contains(&format!("{name}=1")),
                    "{}",
                    wave.summary()
                );
                assert_eq!(wave.json()["starts"][name], json!(1));
            }
        }

        #[test]
        fn a_failure_names_its_start_in_the_report_and_the_json_and_the_summary_counts_every_start() {
            let failure = Failure {
                seed: 3,
                rotation: None,
                start: StartKind::GlitchBoards,
                endings: false,
                stage: FailureStage::Replay,
                signature: String::new(),
                message: "it broke".into(),
                decks: Box::new((Vec::new(), Vec::new())),
                forced: Vec::new(),
                turn: 2,
                radiant: 0,
                actions: 1,
                trace: None,
            };
            let text = report(std::slice::from_ref(&failure), 1, 0.0);
            assert!(text.contains("\n  start: glitch-boards\n"), "{text}");
            let wave = Wave {
                handicapped: false,
                jlards: false,
                from: 3,
                ran: 1,
                failures: vec![failure],
                reasons: IndexMap::new(),
                actions_total: 0,
                actions_max: 0,
                turn_max: 0,
                heaviest: Heaviest::default(),
                elapsed_ms: 0.0,
                checkpoint_paused: 0,
                checkpoint_mid: 0,
                checkpoint_max_ms: 0,
                starts: IndexMap::from([("glitch-boards", 1)]),
                endings: 0,
                formats: IndexMap::new(),
                forcing: Forcing::default(),
                coverage: Coverage::default(),
                not_run: Vec::new(),
                strides: Strides::FUZZ,
            };
            let summary = wave.summary();
            assert!(
                summary.contains("\n  starts: plain=0 dealt=0 last-boards=0 glitch-boards=1 run=0\n"),
                "{summary}"
            );
            let json = wave.json();
            assert_eq!(json["failures"][0]["start"], json!("glitch-boards"));
            assert_eq!(
                json["starts"],
                json!({"plain": 0, "dealt": 0, "last-boards": 0, "glitch-boards": 1, "run": 0})
            );
        }

        #[test]
        fn a_failure_prints_copy_pasteable_pinned_corpus_fields() {
            let failure = |start: StartKind, endings: bool| Failure {
                seed: 1,
                rotation: None,
                start,
                endings,
                stage: FailureStage::Replay,
                signature: String::new(),
                message: "it broke".into(),
                decks: Box::new(decks_for_seed(1)),
                forced: Vec::new(),
                turn: 2,
                radiant: 0,
                actions: 1,
                trace: None,
            };
            for (start, endings, field) in [
                (StartKind::Plain, false, None),
                (StartKind::Dealt, false, Some("dealt")),
                (StartKind::LastBoards, true, Some("lastBoards")),
                (StartKind::GlitchBoards, false, Some("glitchBoards")),
                (StartKind::Jlards, false, Some("jlards")),
            ] {
                let mut failure = failure(start, endings);
                if start == StartKind::Jlards {
                    *failure.decks = (Vec::new(), Vec::new());
                }
                let options = failure.start_options();
                let text = report(std::slice::from_ref(&failure), 1, 0.0);
                assert!(
                    text.contains(&format!("\n  \"start\": {},\n", json!(start))),
                    "{text}"
                );
                assert!(text.contains(&format!("\n  \"endings\": {endings},\n")), "{text}");
                if let Some(field) = field {
                    let value = match start {
                        StartKind::Dealt => json!(options.dealt),
                        StartKind::LastBoards => json!(options.last_boards),
                        StartKind::GlitchBoards => json!(options.glitch_boards),
                        StartKind::Jlards => json!(options.jlards),
                        StartKind::Plain | StartKind::Run => Value::Null,
                    };
                    assert!(text.contains(&format!("\n  \"{field}\": {value},\n")), "{text}");
                }
            }
        }

        #[test]
        fn a_corpus_record_replays_its_pinned_last_boards() {
            register_all();
            let seed = first_seed_drawing(StartKind::LastBoards);
            let pinned = (
                vec![LastBoardEntry {
                    def_id: BOARD_POOL[0].clone(),
                    radiant: false,
                }],
                vec![LastBoardEntry {
                    def_id: BOARD_POOL[1].clone(),
                    radiant: true,
                }],
            );
            let record = CorpusRecord {
                start: StartKind::LastBoards,
                last_boards: Some(pinned.clone()),
                ..super::fuzz_regression_corpus::sound(seed)
            };
            assert_eq!(lint_record(&record), Vec::<String>::new());
            assert_ne!(
                record.last_boards,
                GameSetup::gate(seed)
                    .create_options(record.decks.clone())
                    .last_boards,
                "the fixture must differ from the board this seed draws today"
            );
            let replayed = replay_record(&record).unwrap_or_else(|failure| panic!("{}", failure.message));
            assert_eq!(replayed.start, StartKind::LastBoards);
            let mut other = record.clone();
            other.last_boards = Some((pinned.1, pinned.0));
            assert_eq!(lint_record(&other), Vec::<String>::new());
            let other = replay_record(&other).unwrap_or_else(|failure| panic!("{}", failure.message));
            assert_ne!(
                replayed.hash, other.hash,
                "replay_record ignored the literal pinned last boards"
            );
        }

        #[test]
        fn a_corpus_record_replays_its_pinned_glitch_boards() {
            register_all();
            let seed = first_seed_drawing(StartKind::GlitchBoards);
            let pinned = (
                vec![LastBoardEntry {
                    def_id: BOARD_POOL[0].clone(),
                    radiant: false,
                }],
                vec![LastBoardEntry {
                    def_id: BOARD_POOL[1].clone(),
                    radiant: true,
                }],
            );
            let record = CorpusRecord {
                start: StartKind::GlitchBoards,
                glitch_boards: Some(pinned.clone()),
                ..super::fuzz_regression_corpus::sound(seed)
            };
            assert_eq!(lint_record(&record), Vec::<String>::new());
            assert_ne!(
                record.glitch_boards,
                GameSetup::gate(seed)
                    .create_options(record.decks.clone())
                    .glitch_boards,
                "the fixture must differ from the board this seed draws today"
            );
            let replayed = replay_record(&record).unwrap_or_else(|failure| panic!("{}", failure.message));
            assert_eq!(replayed.start, StartKind::GlitchBoards);
            let mut other = record.clone();
            other.glitch_boards = Some((pinned.1, pinned.0));
            assert_eq!(lint_record(&other), Vec::<String>::new());
            let other = replay_record(&other).unwrap_or_else(|failure| panic!("{}", failure.message));
            assert_ne!(
                replayed.hash, other.hash,
                "replay_record ignored the literal pinned glitch boards"
            );
        }
    }

    /// The dungeon-fight start `StartKind::Run`.
    mod fuzz_formats {
        use super::*;

        /// The seeds CI's `cargo jackioh fuzz --seeds 200` plays.
        const CI_SEEDS: u32 = 200;

        #[test]
        fn r6369000_the_gate_plays_a_share_of_its_seeds_in_each_format_from_its_sets() {
            register_all();
            let mut counts: IndexMap<Option<Format>, usize> = IndexMap::new();
            for seed in 1..=CI_SEEDS {
                let setup = GameSetup::gate(seed);
                assert_eq!(
                    GameSetup::gate(seed).format,
                    setup.format,
                    "seed {seed}: drawn from the seed alone"
                );
                assert_eq!(
                    GameSetup::handicapped(seed).format,
                    None,
                    "seed {seed}: the handicapped wave"
                );
                *counts.entry(setup.format).or_insert(0) += 1;
                let (p1, p2) = setup.decks(0);
                match setup.format {
                    Some(format) => {
                        for id in p1.iter().chain(&p2) {
                            let set = CATALOG.get(id.as_str()).map(|def| def.set);
                            assert!(
                                set.is_some_and(|set| format.holds(set)),
                                "seed {seed}: {id} in {format:?}"
                            );
                        }
                        assert_eq!(setup.create_options((p1, p2)).format, Some(format));
                    }
                    // A seed with no format deals as it always did.
                    None if setup.start != StartKind::Run => assert_eq!((p1, p2), decks_for_seed(seed)),
                    None => {}
                }
            }
            let share = f64::from(CI_SEEDS) * FORMAT_SHARE;
            let formatted = (CI_SEEDS as usize - counts.get(&None).copied().unwrap_or(0)) as f64;
            assert!(
                formatted > 0.5 * share && formatted < 1.5 * share,
                "{formatted} of {CI_SEEDS} seeds in a format, near {share}"
            );
            for format in Format::ALL {
                assert!(
                    counts.get(&Some(*format)).is_some_and(|n| *n > 0),
                    "{format:?}: {counts:?}"
                );
            }
        }

        #[test]
        fn r6369000_a_format_seed_folds_to_its_live_hash() {
            register_all();
            let _preview = preview_every_set();
            let setup = (1..=CI_SEEDS)
                .map(GameSetup::gate)
                .find(|setup| setup.format.is_some() && setup.start == StartKind::Plain)
                .expect("a plain seed of 1..=200 plays in a format");
            let decks = setup.decks(0);
            let live = begin_game(&create_game(&setup.create_options(decks.clone()))).state;
            assert_eq!(live.format, setup.format);
            let args = setup.fold_args(decks, Vec::new());
            assert_eq!(args.format, setup.format);
            assert_eq!(hash_state(&fold(&args).state), hash_state(&live));
            let unformatted = FoldArgs { format: None, ..args };
            assert_ne!(hash_state(&fold(&unformatted).state), hash_state(&live));
            // A corpus record pins the format and replays in it.
            let record: CorpusRecord = serde_json::from_value(json!({
                "seed": setup.seed,
                "catalogVersion": jackioh_cards::CATALOG_VERSION,
                "decks": setup.decks(0),
                "format": setup.format,
                "found": "a test's record",
            }))
            .expect("a record parses");
            assert_eq!(record.create_options().format, setup.format);
            assert_eq!(record.setup().format, setup.format);
        }
    }

    mod fuzz_run_starts {
        use super::*;
        use jackioh_engine::testkit::json_as;

        /// The seeds CI's `cargo jackioh fuzz --seeds 200` plays.
        const CI_SEEDS: u32 = 200;

        /// A wave's `GameSetup` for a seed.
        type SetupOf = fn(u32) -> GameSetup;
        /// A wave's seeds `from..from + ran` played together (`play_wave`, `play_handicap_wave`).
        type PlayWave = fn(u32, u32, &Forcing) -> Wave;

        /// Each wave's name and `GameSetup`.
        const WAVES: [(&str, SetupOf); 2] =
            [("gate", GameSetup::gate), ("handicapped", GameSetup::handicapped)];

        /// The seeds of `1..=CI_SEEDS` whose game `setup_of` starts as a dungeon fight.
        fn run_seeds(setup_of: SetupOf) -> Vec<u32> {
            (1..=CI_SEEDS)
                .filter(|seed| setup_of(*seed).start == StartKind::Run)
                .collect()
        }

        /// The first Run seed of a wave.
        fn first_run_seed(setup_of: SetupOf) -> u32 {
            *run_seeds(setup_of)
                .first()
                .expect("a seed of 1..=200 starts as a run")
        }

        fn passed(result: Result<Passed, Failure>) -> Passed {
            result.unwrap_or_else(|failure| panic!("{}", failure.message))
        }

        #[test]
        fn the_run_start_is_drawn_for_a_share_of_seeds_and_every_other_seed_starts_as_before() {
            let names = |setup_of: SetupOf| -> Vec<&'static str> {
                (1..=20).map(|seed| setup_of(seed).start.as_str()).collect()
            };
            // Pinned: the `run-start-` and `start-` draws for the first twenty seeds; a non-`run` seed keeps
            // the start the `start-` stream alone gave it before #3283.
            assert_eq!(
                names(GameSetup::gate),
                [
                    "plain",
                    "glitch-boards",
                    "last-boards",
                    "plain",
                    "glitch-boards",
                    "run",
                    "run",
                    "dealt",
                    "plain",
                    "plain",
                    "dealt",
                    "dealt",
                    "plain",
                    "run",
                    "last-boards",
                    "glitch-boards",
                    "dealt",
                    "plain",
                    "glitch-boards",
                    "dealt",
                ]
            );
            assert_eq!(
                names(GameSetup::handicapped),
                [
                    "plain",
                    "dealt",
                    "dealt",
                    "glitch-boards",
                    "dealt",
                    "dealt",
                    "dealt",
                    "plain",
                    "run",
                    "last-boards",
                    "plain",
                    "plain",
                    "plain",
                    "plain",
                    "plain",
                    "glitch-boards",
                    "last-boards",
                    "plain",
                    "plain",
                    "plain",
                ]
            );
            let share = f64::from(CI_SEEDS) * RUN_START_SHARE;
            for (wave, setup_of) in WAVES {
                let runs = run_seeds(setup_of).len() as f64;
                assert!(
                    runs > 0.5 * share && runs < 1.5 * share,
                    "{wave}: {runs} of {CI_SEEDS} seeds run, near {share}"
                );
            }
            for seed in 1..=CI_SEEDS {
                assert_eq!(GameSetup::plain(seed).start, StartKind::Plain);
            }
        }

        #[test]
        fn a_seed_outside_the_share_deals_its_decks_and_options_exactly_as_before() {
            register_all();
            let _preview = preview_every_set();
            for (wave, setup_of) in WAVES {
                for seed in (1..=CI_SEEDS).filter(|seed| setup_of(*seed).start != StartKind::Run) {
                    let setup = setup_of(seed);
                    let decks = setup.decks(0);
                    let before = match setup.rotation {
                        Some(SeedHandicap { seat, handicap, .. }) => {
                            handicap_decks_for_seed(seed, seat, &handicap)
                        }
                        None => decks_for_seed(seed),
                    };
                    // R6369000: a format seed deals from its format's cards
                    // (`r6369000_the_gate_plays_a_share_of_its_seeds_in_each_format_from_its_sets`).
                    if setup.format.is_none() {
                        assert_eq!(decks, before, "{wave} seed {seed}");
                    }
                    let options = setup.create_options(decks);
                    assert!(options.deck_marks.is_none(), "{wave} seed {seed}");
                    assert_eq!(options.handicaps, setup.handicaps(), "{wave} seed {seed}");
                }
            }
        }

        #[test]
        fn a_run_start_is_the_same_on_every_call_and_the_engine_takes_it() {
            register_all();
            let _preview = preview_every_set();
            let mut sizes: IndexSet<usize> = IndexSet::new();
            let mut marked = 0;
            for (wave, setup_of) in WAVES {
                for seed in run_seeds(setup_of) {
                    let at = format!("{wave} seed {seed}");
                    let setup = setup_of(seed);
                    let decks = setup.decks(0);
                    assert_eq!(decks, setup.decks(0), "{at}");
                    let options = setup.create_options(decks.clone());
                    assert_eq!(options, setup.create_options(decks.clone()), "{at}");

                    let handicaps = options.handicaps.as_ref().expect("a run start sets handicaps");
                    let marks = options.deck_marks.as_ref().expect("a run start sets marks");
                    for (player, deck) in [(PlayerId::P1, &decks.0), (PlayerId::P2, &decks.1)] {
                        let size = i32::try_from(deck.len()).unwrap_or(i32::MAX);
                        assert!(
                            (RUN_START_DECK_MIN..=RUN_START_DECK_MAX).contains(&size),
                            "{at}: {size}"
                        );
                        sizes.insert(deck.len());
                        let handicap = handicaps.get(player).expect("a run start handicaps both seats");
                        assert_eq!(handicap.deck_size, size, "{at}");
                        let health = handicap.hero_health.expect("a run start sets health");
                        assert!(
                            (1..=RUN_START_HERO_HEALTH_MAX).contains(&health),
                            "{at}: {health}"
                        );
                        assert!(
                            handicap
                                .hero_armor
                                .is_none_or(|armor| (1..=RUN_START_ARMOR_MAX).contains(&armor)),
                            "{at}: {:?}",
                            handicap.hero_armor
                        );
                        let list = marks.get(player).expect("a run start marks both seats");
                        marked += list.len();
                        for mark in list {
                            assert!(mark.index < deck.len(), "{at}: {mark:?}");
                            assert!(mark.radiant || mark.upgrades > 0, "{at}: {mark:?}");
                            assert!(
                                (0..=RUN_START_BUFFS_MAX).contains(&mark.upgrades),
                                "{at}: {mark:?}"
                            );
                        }
                    }
                    assert_eq!(validate_setup(&options, &CATALOG, SetupKind::New), Ok(()), "{at}");

                    let fold = setup.fold_args(decks.clone(), Vec::new());
                    assert_eq!(fold.handicaps, options.handicaps, "{at}");
                    assert_eq!(fold.deck_marks, options.deck_marks, "{at}");

                    // `--cards`: a deck holds at least as many cards as are forced into it.
                    let forced = usize::try_from(DECK_SIZE).unwrap_or(0);
                    let (first, second) = setup.decks(forced);
                    assert!(first.len() >= forced && second.len() >= forced, "{at}");
                }
            }
            assert!(
                sizes
                    .iter()
                    .any(|size| *size != usize::try_from(DECK_SIZE).unwrap_or(0)),
                "{sizes:?}"
            );
            assert!(marked > 0, "no run start marks a card");
        }

        #[test]
        #[ignore = "daily: six games; a_run_seed_of_the_gate_plays_clean_and_is_counted_as_run plays one and a_run_start_is_the_same_on_every_call_and_the_engine_takes_it holds the start per pull request"]
        fn a_run_start_game_plays_monitor_clean_and_folds_back_to_its_live_hash() {
            register_all();
            for (_, setup_of) in WAVES {
                let seed = first_run_seed(setup_of);
                let setup = GameSetup {
                    strides: Strides::EVERY_STATE,
                    ..setup_of(seed)
                };
                let first = passed(play_setup(&setup, &Forcing::default()));
                let again = passed(play_setup(&setup, &Forcing::default()));
                assert_eq!(first.strides, Strides::EVERY_STATE, "seed {seed}");
                assert_eq!(again.strides, Strides::EVERY_STATE, "seed {seed}");
                assert_eq!(first.start, StartKind::Run, "seed {seed}");
                assert_eq!(
                    first.hash, again.hash,
                    "seed {seed}: the start is not the same on every run"
                );
                // The same seed from the plain start, over the wave's own decks.
                let plain_setup = GameSetup {
                    start: StartKind::Plain,
                    ..setup
                };
                let plain = passed(run_seed(&plain_setup, plain_setup.decks(0), reduce));
                assert_eq!(plain.strides, Strides::EVERY_STATE, "seed {seed}");
                assert_ne!(first.hash, plain.hash, "seed {seed}");
            }
        }

        #[test]
        #[ignore = "daily: both waves; a_run_seed_of_the_gate_plays_clean_and_is_counted_as_run plays the plain one per pull request"]
        fn a_run_seed_played_alone_is_counted_as_run_in_the_summary_and_the_json() {
            a_run_seed_is_counted_in(&[
                (GameSetup::gate, play_wave),
                (GameSetup::handicapped, play_handicap_wave),
            ]);
        }

        #[test]
        fn a_run_seed_of_the_gate_plays_clean_and_is_counted_as_run() {
            a_run_seed_is_counted_in(&[(GameSetup::gate, play_wave)]);
        }

        fn a_run_seed_is_counted_in(waves: &[(SetupOf, PlayWave)]) {
            register_all();
            for (setup_of, play) in waves {
                let seed = first_run_seed(*setup_of);
                let wave = play(seed, 1, &Forcing::default());
                assert!(
                    wave.failures.is_empty(),
                    "seed {seed}: {}",
                    report(&wave.failures, 1, 0.0)
                );
                let counts: Vec<(&str, usize)> = wave.start_counts().collect();
                assert_eq!(
                    counts,
                    [
                        ("plain", 0),
                        ("dealt", 0),
                        ("last-boards", 0),
                        ("glitch-boards", 0),
                        ("run", 1)
                    ]
                );
                assert!(wave.summary().contains("run=1"), "{}", wave.summary());
                assert_eq!(wave.json()["starts"]["run"], json!(1));
            }
        }

        #[test]
        fn a_jlards_seed_played_alone_is_counted_as_jlards() {
            register_all();
            let wave = play_jlards_wave(1, 1);
            assert!(wave.failures.is_empty(), "{}", report(&wave.failures, 1, 0.0));
            let counts: Vec<(&str, usize)> = wave.start_counts().collect();
            assert_eq!(
                counts,
                [
                    ("plain", 0),
                    ("dealt", 0),
                    ("last-boards", 0),
                    ("glitch-boards", 0),
                    ("run", 0),
                    ("jlards", 1)
                ]
            );
            assert!(wave.summary().contains("jlards=1"), "{}", wave.summary());
            assert_eq!(wave.json()["starts"]["jlards"], json!(1));
        }

        #[test]
        fn a_run_failure_prints_its_handicaps_and_marks_in_the_report_and_the_json() {
            register_all();
            let _preview = preview_every_set();
            let seed = first_run_seed(GameSetup::gate);
            let failure = |start: StartKind, decks: (Vec<String>, Vec<String>)| Failure {
                seed,
                rotation: None,
                start,
                endings: false,
                stage: FailureStage::Replay,
                signature: String::new(),
                message: "it broke".into(),
                decks: Box::new(decks),
                forced: Vec::new(),
                turn: 2,
                radiant: 0,
                actions: 1,
                trace: None,
            };
            let wave_of = |failure: Failure| Wave {
                handicapped: false,
                jlards: false,
                from: seed,
                ran: 1,
                failures: vec![failure],
                reasons: IndexMap::new(),
                actions_total: 0,
                actions_max: 0,
                turn_max: 0,
                heaviest: Heaviest::default(),
                elapsed_ms: 0.0,
                checkpoint_paused: 0,
                checkpoint_mid: 0,
                checkpoint_max_ms: 0,
                starts: IndexMap::new(),
                endings: 0,
                formats: IndexMap::new(),
                forcing: Forcing::default(),
                coverage: Coverage::default(),
                not_run: Vec::new(),
                strides: Strides::FUZZ,
            };

            let run = failure(StartKind::Run, GameSetup::gate(seed).decks(0));
            let options = GameSetup::gate(seed).create_options(GameSetup::gate(seed).decks(0));
            let text = report(std::slice::from_ref(&run), 1, 0.0);
            assert!(text.contains("\n  start: run\n  handicaps: {"), "{text}");
            assert!(text.contains("\n  marks: {"), "{text}");
            assert!(
                text.contains(&format!("\n  handicaps: {}\n", json!(options.handicaps))),
                "{text}"
            );
            assert!(
                text.contains(&format!("\n  marks: {}\n", json!(options.deck_marks))),
                "{text}"
            );
            assert!(text.contains("\n  \"start\": \"run\",\n"), "{text}");
            assert!(
                text.contains(&format!("\n  \"handicaps\": {},\n", json!(options.handicaps))),
                "{text}"
            );
            assert!(
                text.contains(&format!("\n  \"deckMarks\": {},\n", json!(options.deck_marks))),
                "{text}"
            );
            assert!(text.contains("\n  \"endings\": false,\n"), "{text}");
            let json = wave_of(run).json();
            assert_eq!(json["failures"][0]["handicaps"], json!(options.handicaps));
            assert_eq!(json["failures"][0]["marks"], json!(options.deck_marks));
            assert!(!json["failures"][0]["handicaps"].is_null());
            assert!(!json["failures"][0]["marks"].is_null());

            let plain = failure(StartKind::Plain, (Vec::new(), Vec::new()));
            let text = report(std::slice::from_ref(&plain), 1, 0.0);
            assert!(!text.contains("handicaps:") && !text.contains("marks:"), "{text}");
            let json = wave_of(plain).json();
            assert!(json["failures"][0]["handicaps"].is_null());
            assert!(json["failures"][0]["marks"].is_null());
        }

        #[test]
        fn the_radiant_coverage_names_the_dealt_cards_no_game_resolved_on_their_radiant_face() {
            let resolved = |radiant: Option<bool>, def_id: &str| -> GameEvent {
                let mut event = json!({
                    "type": "cardResolved",
                    "player": "p1",
                    "instanceId": "x",
                    "defId": def_id,
                    "permanent": false,
                    "costPaid": 1,
                });
                if let Some(radiant) = radiant {
                    event["radiant"] = json!(radiant);
                }
                json_as::<GameEvent>(event)
            };
            let mut radiant: IndexSet<String> = IndexSet::new();
            note_radiant(
                &mut radiant,
                &[
                    resolved(Some(false), "core-002"),
                    resolved(None, "core-003"),
                    resolved(Some(true), "core-001"),
                ],
            );
            assert_eq!(
                radiant.iter().map(String::as_str).collect::<Vec<_>>(),
                ["core-001"]
            );

            let ids = |ids: &[&str]| ids.iter().map(|id| id.to_string()).collect::<IndexSet<String>>();
            let coverage = Coverage {
                dealt: ids(&["core-003", "core-001", "core-002"]),
                radiant: ids(&["core-002", "fuzz-token"]),
                ..Coverage::default()
            };
            assert_eq!(coverage.never_radiant(), ["core-001", "core-003"]);
            assert_eq!(
                coverage.radiant_line(),
                "  coverage (Radiant faces): 2 of 3 dealt pool cards never resolved Radiant: core-001, core-003\n"
            );
            let json = coverage.json();
            assert_eq!(json["radiantResolved"], json!(1));
            assert_eq!(json["neverRadiant"], json!(["core-001", "core-003"]));

            let mut merged = Coverage::default();
            merged.merge(Coverage::default().with_radiant(ids(&["core-001"])));
            merged.merge(Coverage::default().with_radiant(ids(&["core-002", "core-001"])));
            assert_eq!(
                merged.radiant.iter().map(String::as_str).collect::<Vec<_>>(),
                ["core-001", "core-002"]
            );

            let many = Coverage {
                dealt: (0..COVERAGE_SHOWN + 2)
                    .rev()
                    .map(|n| format!("core-{n:03}"))
                    .collect(),
                ..Coverage::default()
            };
            let line = many.radiant_line();
            assert!(line.contains(": core-000, core-001, "), "{line}");
            assert!(line.ends_with(", … (+2 more)\n"), "{line}");
            assert!(
                Coverage::default()
                    .radiant_line()
                    .ends_with("0 of 0 dealt pool cards never resolved Radiant: none\n")
            );
        }
    }

    pub(crate) mod fuzz_endings_channel {
        use super::*;
        use jackioh_engine::testkit::{
            CardScripts, Script, clear_overrides, json_as, register_catalog_as, register_scripts,
        };
        use jackioh_engine::{ActionType, CardDef, StaticFlags};

        /// The seeds the channel tests search: wide enough that a card joining the pool cannot drop a kind.
        const CHANNEL_SEEDS: u32 = 400;

        /// What the endings channel sends, by wire name: each must reach a log in the gate's waves.
        const CHANNEL_KINDS: [&str; 7] = [
            "concede",
            "offerDraw",
            "answerDraw",
            "timeout",
            "setAutoEndTurn",
            "disconnectExpired",
            "ceilingReached",
        ];

        /// A fixture Unit whose owner's opponent's emotes reach the board (Radiant M#71's flag), the only
        /// card that makes an emote legal (R1127).
        pub(crate) const LISTENER: &str = "fuzz-listener";

        /// `failure` as a panic that names its seed and stage, the report's own order.
        fn fail(seed: u32, failure: FuzzFailure) -> ! {
            panic!("seed {seed}: [{}] {}", failure.stage.as_str(), failure.message)
        }

        /// `setup`'s game held to termination, replay and the serialized restart; a failure panics with its
        /// seed and stage.
        fn checked_run(setup: &GameSetup, decks: (Vec<String>, Vec<String>)) -> GameRun {
            let seed = setup.seed;
            let run = play_game(setup, decks, reduce).unwrap_or_else(|failure| fail(seed, failure));
            check_termination(setup, &run).unwrap_or_else(|failure| fail(seed, failure));
            let options = setup.create_options(run.decks.clone());
            check_replay_and_restart(setup, &options, &run, reduce)
                .unwrap_or_else(|failure| fail(seed, failure));
            run
        }

        /// Puts the listener in this thread's catalog and scripts; `clear_overrides` takes it out.
        pub(crate) fn install_listener() {
            register_all();
            let face = json!({ "attack": 1, "health": 1, "keywords": [],
                "text": "Your opponent's emotes reach the board (fuzz fixture)." });
            let def: CardDef = json_as(
                json!({ "id": LISTENER, "index": LISTENER, "name": "Listener (fuzz fixture)",
                "set": "Core", "type": "Unit", "tags": [], "rarity": "Common", "token": false, "cost": 1,
                "base": face, "radiant": face }),
            );
            let mut catalog = (*CATALOG).clone();
            catalog.insert(LISTENER.to_string(), def);
            register_catalog_as(catalog, jackioh_cards::catalog_version());
            let script = Script {
                static_flags: Some(StaticFlags {
                    hears_emotes: Some(true),
                    ..StaticFlags::default()
                }),
                ..Script::default()
            };
            let mut scripts = jackioh_cards::scripts_of();
            scripts.insert(
                LISTENER.to_string(),
                CardScripts {
                    base: script.clone(),
                    radiant: script,
                },
            );
            register_scripts(scripts);
        }

        #[test]
        fn a_share_of_ci_s_seeds_takes_the_channel_in_both_waves_and_a_plain_setup_takes_none() {
            for setup_of in [GameSetup::gate, GameSetup::handicapped] {
                let taking = (1..=200).filter(|seed| setup_of(*seed).endings).count();
                assert!(
                    0 < taking && taking < 200,
                    "{taking} of 200 seeds take the channel"
                );
            }
            assert_eq!(GameSetup::gate(7).stream("endings-"), "jackioh-fuzz-endings-7");
            assert_eq!(
                GameSetup::handicapped(7).stream("endings-steps-"),
                "jackioh-fuzz-handicap-endings-steps-7"
            );
            assert!((1..=200).all(|seed| !GameSetup::plain(seed).endings));
        }

        #[test]
        #[ignore = "daily: walks up to 400 seeds for every channel action; a_channel_seed_s_failure_names_its_seed_and_both_decks_and_the_summary_counts_the_channel plays one channel seed clean per pull request"]
        fn the_gate_s_channel_games_log_its_actions_and_fold_back_from_a_concede_and_an_accepted_draw() {
            register_all();
            let _preview = preview_every_set();
            let mut kinds: IndexSet<String> = IndexSet::new();
            let mut declined = false;
            let mut reasons: IndexSet<String> = IndexSet::new();
            for seed in (1..=CHANNEL_SEEDS).filter(|seed| GameSetup::gate(*seed).endings) {
                let run = checked_run(&GameSetup::gate(seed), decks_for_seed(seed));
                kinds.extend(
                    run.log
                        .iter()
                        .map(|action| action.action_type().as_str().to_string()),
                );
                declined |= run
                    .log
                    .iter()
                    .any(|action| action.body == ActionBody::AnswerDraw { accept: false });
                reasons.extend(run.state.result.map(|result| result.reason.as_str().to_string()));
                let all_kinds = CHANNEL_KINDS.iter().all(|kind| kinds.contains(*kind));
                if all_kinds && declined && reasons.contains("concede") && reasons.contains("draw-accepted") {
                    break;
                }
            }
            for kind in CHANNEL_KINDS {
                assert!(
                    kinds.contains(kind),
                    "no channel game of seeds 1..={CHANNEL_SEEDS} logged \"{kind}\""
                );
            }
            assert!(declined, "no channel game logged a declined draw");
            for reason in ["concede", "draw-accepted"] {
                assert!(
                    reasons.contains(reason),
                    "no channel game ended by \"{reason}\": {reasons:?}"
                );
            }
        }

        #[test]
        #[ignore = "daily: walks up to 400 seeds for an emote; the engine's r1127_legal_either_seat_only_while_heard sends one, and a_channel_seed_s_failure_names_its_seed_and_both_decks_and_the_summary_counts_the_channel folds a channel game, per pull request"]
        fn a_planted_listener_s_opponent_emotes_through_the_channel_and_the_game_folds_back() {
            install_listener();
            let _preview = preview_every_set();
            // The overrides are this thread's, so the seeds run here.
            let emoted = (1..=CHANNEL_SEEDS)
                .filter(|seed| GameSetup::gate(*seed).endings)
                .find(|seed| {
                    let (mut p1, mut p2) = decks_for_seed(*seed);
                    p1[0] = LISTENER.to_string();
                    p2[0] = LISTENER.to_string();
                    let run = checked_run(&GameSetup::gate(*seed), (p1, p2));
                    run.log
                        .iter()
                        .any(|action| action.action_type() == ActionType::Emote)
                });
            clear_overrides();
            assert!(
                emoted.is_some(),
                "no planted channel game of seeds 1..={CHANNEL_SEEDS} logged an emote"
            );
        }

        #[test]
        fn a_game_without_the_channel_still_fails_on_each_channel_ending() {
            register_all();
            let _preview = preview_every_set();
            let decks = decks_for_seed(1);
            for reason in [
                GameOverReason::Concede,
                GameOverReason::DrawAccepted,
                GameOverReason::Disconnect,
                GameOverReason::MatchCeiling,
            ] {
                let mut state = create_game(&CreateGameOptions {
                    seed: "jackioh-fuzz-1".to_string(),
                    decks: decks.clone(),
                    ..CreateGameOptions::default()
                });
                state.result = Some(GameResult {
                    winner: Winner::Draw,
                    reason,
                });
                state.phase = Phase::Over;
                let run = GameRun {
                    state,
                    log: Vec::new(),
                    decks: decks.clone(),
                    heaviest: Heaviest::default(),
                    paused: Vec::new(),
                    played: IndexSet::new(),
                    radiant: IndexSet::new(),
                    forecast_judged: 0,
                };
                let failure = check_termination(&GameSetup::plain(1), &run)
                    .expect_err("a game without the channel cannot end by one of its endings");
                assert_eq!(failure.stage, FailureStage::Termination, "{}", failure.message);
                assert!(
                    failure
                        .message
                        .contains(&format!("ended with reason \"{}\"", reason.as_str())),
                    "{}",
                    failure.message
                );
                let channel = GameSetup {
                    endings: true,
                    ..GameSetup::plain(1)
                };
                assert_eq!(
                    check_termination(&channel, &run)
                        .err()
                        .map(|failure| failure.message),
                    None
                );
            }
        }

        /// R1843001: the Brains (Stinkyscape #18) vote by their own start-of-turn hooks, so a policy game
        /// reaches both vote endings with no channel.
        #[test]
        fn a_game_without_the_channel_may_end_by_a_vote() {
            register_all();
            let _preview = preview_every_set();
            let decks = decks_for_seed(1);
            for reason in [GameOverReason::VotedOut, GameOverReason::BothVotedOut] {
                let mut state = create_game(&CreateGameOptions {
                    seed: "jackioh-fuzz-1".to_string(),
                    decks: decks.clone(),
                    ..CreateGameOptions::default()
                });
                state.result = Some(GameResult {
                    winner: Winner::Draw,
                    reason,
                });
                state.phase = Phase::Over;
                let run = GameRun {
                    state,
                    log: Vec::new(),
                    decks: decks.clone(),
                    heaviest: Heaviest::default(),
                    paused: Vec::new(),
                    played: IndexSet::new(),
                    radiant: IndexSet::new(),
                    forecast_judged: 0,
                };
                assert_eq!(
                    check_termination(&GameSetup::plain(1), &run)
                        .err()
                        .map(|failure| failure.message),
                    None,
                    "{}",
                    reason.as_str()
                );
            }
        }

        #[test]
        fn a_channel_seed_s_failure_names_its_seed_and_both_decks_and_the_summary_counts_the_channel() {
            register_all();
            let seed = (1..=200)
                .find(|seed| GameSetup::gate(*seed).endings)
                .expect("some seed of 1..=200 takes the channel");
            let decks = decks_for_seed(seed);
            let failure = fuzz_deal_probed(seed, decks.clone(), fuzz_probe_stage::seatless)
                .err()
                .expect("a reducer that breaks the wrong-seat probe must fail the seed");
            assert_eq!((failure.seed, &*failure.decks), (seed, &decks));
            let text = report(std::slice::from_ref(&failure), 1, 0.0);
            assert!(text.contains(&format!("example: seed {seed} (")), "{text}");
            assert!(
                text.contains(&format!("seed {seed} p1 deck: {}", decks.0.join(", "))),
                "{text}"
            );
            assert!(
                text.contains(&format!("seed {seed} p2 deck: {}", decks.1.join(", "))),
                "{text}"
            );

            let wave = play_wave(seed, 1, &Forcing::default());
            assert!(wave.failures.is_empty(), "{}", report(&wave.failures, 1, 0.0));
            assert_eq!(wave.endings, 1);
            let summary = wave.summary();
            assert!(summary.contains("\n  endings channel: 1 seed(s)\n"), "{summary}");
            assert_eq!(wave.json()["endingsChannel"], json!(1));
        }
    }

    mod fuzz_forced_cards {
        use super::fuzz_probe_stage::seatless;
        use super::*;
        use jackioh_engine::validate_deck;

        /// The seeds CI's `cargo jackioh fuzz --seeds 200` plays.
        const CI_SEEDS: u32 = 200;

        fn forcing_of(named: &[&str]) -> anyhow::Result<Forcing> {
            register_all();
            Forcing::from_cards(&named.iter().map(|id| id.to_string()).collect::<Vec<_>>())
        }

        /// The deck holds every forced id at `size` cards and passes a dealt deck's checks (`validate_deck`).
        fn assert_forced(deck: &[String], forced: &[String], size: usize) {
            assert_eq!(deck.len(), size, "{deck:?}");
            for id in forced {
                assert!(deck.contains(id), "{id} is not in {deck:?}");
            }
            if let Err(error) = validate_deck(deck, &CATALOG, "p1", i32::try_from(size).unwrap_or(0)) {
                panic!("{error:?}");
            }
        }

        #[test]
        fn every_seed_s_two_decks_hold_the_forced_cards_keep_their_size_and_hold_no_card_twice() {
            register_all();
            let _preview = preview_every_set();
            let forcing = forcing_of(&["core-090", "traininggrounds-041"]).unwrap();
            let size = usize::try_from(DECK_SIZE).unwrap_or(0);
            for seed in 1..=CI_SEEDS {
                let forced = forcing.for_seed(seed);
                assert_eq!(
                    forced,
                    ["core-090", "traininggrounds-041"]
                        .into_iter()
                        .map(str::to_string)
                        .collect::<Vec<_>>()
                );
                let (p1, p2) = forcing.deal(seed, decks_for_seed(seed));
                assert_forced(&p1, &forced, size);
                assert_forced(&p2, &forced, size);
                let SeedHandicap { seat, handicap, .. } = handicap_for_seed(seed);
                let (h1, h2) = handicap_decks_for_seed(seed, seat, &handicap);
                let (n1, n2) = (h1.len(), h2.len());
                let (f1, f2) = forcing.deal(seed, (h1, h2));
                assert_forced(&f1, &forced, n1);
                assert_forced(&f2, &forced, n2);
            }
        }

        /// R2511001: a Core card and its Legacy card are two cards, so both are forced into one deck.
        #[test]
        fn r2511001_a_core_card_and_its_legacy_card_are_forced_together() {
            register_all();
            // A dealt deck may hold a held set's card (R4577000), which fuzz previews as it deals.
            let _preview = preview_every_set();
            let forced: Vec<String> = ["core-002", "traininggrounds-041"]
                .into_iter()
                .map(str::to_string)
                .collect();
            let forcing = forcing_of(&["core-002", "traininggrounds-041"]).unwrap();
            assert_eq!(forcing.for_seed(1), forced);
            let size = usize::try_from(DECK_SIZE).unwrap_or(0);
            for seed in 1..=CI_SEEDS {
                let (p1, p2) = forcing.deal(seed, decks_for_seed(seed));
                assert_forced(&p1, &forced, size);
                assert_forced(&p2, &forced, size);
            }
        }

        #[test]
        fn a_set_s_cards_are_forced_a_slice_a_seed_until_every_one_has_been() {
            register_all();
            let _preview = preview_every_set();
            let forcing = forcing_of(&["Training Grounds"]).unwrap();
            let cards: Vec<String> = FUZZ_POOL
                .iter()
                .filter(|id| {
                    CATALOG
                        .get(id.as_str())
                        .is_some_and(|def| def.set == SetName::TrainingGrounds)
                })
                .cloned()
                .collect();
            assert_eq!(forcing.cards, cards);
            assert_eq!(forcing.per_seed, FORCED_SET_CARDS_PER_SEED);
            let size = usize::try_from(DECK_SIZE).unwrap_or(0);
            let slices = cards.len().div_ceil(forcing.per_seed);
            let mut seen: Vec<String> = Vec::new();
            for seed in 1..=slices as u32 {
                let forced = forcing.for_seed(seed);
                assert_eq!(forced.len(), forcing.per_seed);
                assert_eq!(forced.iter().collect::<IndexSet<_>>().len(), forced.len());
                let (p1, p2) = forcing.deal(seed, decks_for_seed(seed));
                assert_forced(&p1, &forced, size);
                assert_forced(&p2, &forced, size);
                seen.extend(forced);
            }
            seen.sort();
            seen.dedup();
            let mut all = cards.clone();
            all.sort();
            assert_eq!(seen, all);
        }

        #[test]
        fn a_token_is_forced_through_its_referrer_and_an_unknown_id_is_refused_with_a_message() {
            register_all();
            let _preview = preview_every_set();
            let forcing = forcing_of(&["core-t-felinor"]).unwrap();
            assert_eq!(forcing.cards, ["classic-032".to_string()]);
            let (p1, p2) = forcing.deal(1, decks_for_seed(1));
            for deck in [&p1, &p2] {
                assert!(deck.contains(&"classic-032".to_string()), "{deck:?}");
                assert!(!deck.contains(&"core-t-felinor".to_string()), "{deck:?}");
            }
            let err = format!("{:#}", forcing_of(&["no-such-card"]).unwrap_err());
            assert!(err.starts_with("--cards"), "{err}");
            assert!(err.contains("no-such-card: not in the catalog"), "{err}");
            // `{:#}` prints the whole context chain; `Display` shows only `--cards`.
            let set = format!("{:#}", forcing_of(&["Stinkyscape", "core-090"]).unwrap_err());
            assert!(set.contains("one set's name"), "{set}");
        }

        #[test]
        fn a_forced_failure_names_its_cards_and_its_reproduce_line_replays_it() {
            register_all();
            let _preview = preview_every_set();
            for named in [&["core-t-felinor"][..], &["Training Grounds"][..]] {
                let forcing = forcing_of(named).unwrap();
                let (seed, failure) = (2..=SWEEP_SEEDS)
                    .find_map(|seed| {
                        forcing
                            .play(seed, decks_for_seed(seed), |decks| {
                                fuzz_deal_probed(seed, decks, seatless)
                            })
                            .err()
                            .map(|failure| (seed, failure))
                    })
                    .expect("a forced seed must fail under the seatless probe reducer");
                assert_eq!(failure.forced, forcing.for_seed(seed));
                let text = report(std::slice::from_ref(&failure), 1, 0.0);
                assert!(
                    text.contains(&format!("  forced: {}", failure.forced.join(", "))),
                    "{text}"
                );
                assert!(
                    text.contains(&format!(
                        "  reproduce: cargo jackioh fuzz --from {seed} --seeds 1 --cards {}",
                        failure.forced.join(",")
                    )),
                    "{text}"
                );
                assert!(
                    text.contains(&format!(
                        "Reproduce one seed with: cargo jackioh fuzz --from <seed> --seeds 1 --cards {}",
                        failure.forced.join(",")
                    )),
                    "{text}"
                );
                let rotated = Failure {
                    rotation: Some(handicap_for_seed(seed).who()),
                    ..failure.clone()
                };
                let rotated_text = report(std::slice::from_ref(&rotated), 1, 0.0);
                assert!(
                    rotated_text.contains(&format!(
                        "  reproduce: cargo jackioh fuzz --from {seed} --seeds 1 --handicap --cards {}",
                        failure.forced.join(",")
                    )),
                    "{rotated_text}"
                );
                // The `reproduce:` line's `--cards` fails the same seed the same way.
                let replay = Forcing::from_cards(&failure.forced).unwrap();
                let again = replay
                    .play(seed, decks_for_seed(seed), |decks| {
                        fuzz_deal_probed(seed, decks, seatless)
                    })
                    .err()
                    .expect("the reproduce line's --cards must fail the same seed");
                assert_eq!(again.decks, failure.decks);
                assert_eq!(again.message, failure.message);
                assert_eq!(again.forced, failure.forced);
            }
        }

        /// A stalled seed's command plays that seed alone.
        #[test]
        fn a_stalled_seeds_command_names_its_wave_and_forced_cards() {
            assert_eq!(
                reproduce_command(12, false, false, &Forcing::default()),
                "cargo jackioh fuzz --from 12 --seeds 1"
            );
            assert_eq!(
                reproduce_command(12, true, false, &Forcing::default()),
                "cargo jackioh fuzz --from 12 --seeds 1 --handicap"
            );
            assert_eq!(
                reproduce_command(12, false, true, &Forcing::default()),
                "cargo jackioh fuzz --from 12 --seeds 1 --jlards"
            );
            let _preview = preview_every_set();
            let token = forcing_of(&["core-t-felinor"]).unwrap();
            assert_eq!(
                reproduce_command(12, true, false, &token),
                "cargo jackioh fuzz --from 12 --seeds 1 --handicap --cards classic-032"
            );
            let set = forcing_of(&["Training Grounds"]).unwrap();
            assert_eq!(
                reproduce_command(12, false, false, &set),
                format!(
                    "cargo jackioh fuzz --from 12 --seeds 1 --cards {}",
                    set.for_seed(12).join(",")
                )
            );
        }

        #[test]
        fn jlards_stall_reproduce_carries_jlards() {
            let command = reproduce_command(12, false, true, &Forcing::default());
            assert!(command.ends_with("--from 12 --seeds 1 --jlards"), "{command}");
            let stalled = stall_failure(&GameSetup::jlards(12), &Forcing::default());
            assert_eq!(stalled.start, StartKind::Jlards);
            assert!(stalled.message.contains(&command), "{}", stalled.message);
            assert!(stalled.message.contains("--jlards"), "{}", stalled.message);
        }

        #[test]
        fn a_forced_wave_names_its_cards_in_the_summary_and_json_and_no_cards_deals_as_before() {
            register_all();
            let _preview = preview_every_set();
            let wave = play_wave(1, 1, &forcing_of(&["core-t-felinor"]).unwrap());
            let summary = wave.summary();
            assert!(
                summary.contains(
                    "  forced (--cards core-t-felinor): classic-032 into both decks of every seed\n"
                ),
                "{summary}"
            );
            assert_eq!(
                wave.json()["forced"],
                json!({"named": ["core-t-felinor"], "cards": ["classic-032"], "perSeed": 1})
            );
            let plain = Forcing::default();
            for seed in 1..=CI_SEEDS {
                assert_eq!(plain.deal(seed, decks_for_seed(seed)), decks_for_seed(seed));
                let SeedHandicap { seat, handicap, .. } = handicap_for_seed(seed);
                let dealt = handicap_decks_for_seed(seed, seat, &handicap);
                assert_eq!(plain.deal(seed, dealt.clone()), dealt);
            }
            let wave = play_wave(1, 1, &Forcing::default());
            assert_eq!(wave.json()["forced"], Value::Null);
            assert!(
                !wave.summary().contains("  forced (--cards"),
                "{}",
                wave.summary()
            );
        }

        #[test]
        fn cards_force_into_duos_seeds_but_radiant_still_refuses_them() {
            use clap::Parser;
            #[derive(Parser)]
            struct Cli {
                #[command(flatten)]
                args: Args,
            }
            let parse =
                |words: &[&str]| Cli::try_parse_from(std::iter::once("fuzz").chain(words.iter().copied()));
            let duos = parse(&["--duos", "--cards", "core-090"]).expect("--cards with --duos parses");
            assert_eq!(duos.args.cards, ["core-090".to_string()]);
            assert!(duos.args.duos);
            assert!(
                parse(&["--duos", "--cards", "core-090", "--radiant"]).is_err(),
                "--radiant --duos is refused"
            );
            assert!(
                parse(&["--duos", "--radiant"]).is_err(),
                "--radiant --duos is refused without --cards too"
            );
            assert!(
                parse(&["--cards", "core-090", "--regress"]).is_err(),
                "--cards --regress is still refused"
            );
        }
    }

    /// The pull request's gate also plays the cards its change touches.
    mod fuzz_changed_cards {
        use super::fuzz_probe_stage::seatless;
        use super::*;

        fn ids(ids: &[&str]) -> Vec<String> {
            ids.iter().map(|id| id.to_string()).collect()
        }

        fn args() -> Args {
            Args {
                from: None,
                seeds: None,
                handicap: false,
                duos: false,
                jlards: false,
                cards: Vec::new(),
                radiant: false,
                regress: false,
                json: false,
                daily: None,
                minutes: None,
                week: None,
            }
        }

        /// After `rotation_seeds` seeds, for counts that divide by the window and counts that do not.
        #[test]
        fn a_rotation_deals_every_card_equally_and_at_least_the_asked_times() {
            for (count, per_seed) in [
                (1, 1),
                (3, 3),
                (11, 10),
                (25, 10),
                (30, 10),
                (101, 10),
                (630, 10),
                (633, 10),
            ] {
                let forcing = Forcing {
                    named: Vec::new(),
                    cards: (0..count).map(|n| format!("card-{n}")).collect(),
                    per_seed: per_seed.min(count),
                    radiant: false,
                    passed_over: Vec::new(),
                };
                let seeds = rotation_seeds(count, per_seed, CHANGED_DEALS_PER_CARD);
                let mut dealt: IndexMap<String, u32> = IndexMap::new();
                for seed in 1..=seeds {
                    for id in forcing.for_seed(seed) {
                        *dealt.entry(id).or_insert(0) += 1;
                    }
                }
                assert_eq!(
                    dealt.len(),
                    count,
                    "{count} cards, {per_seed} a seed, {seeds} seeds"
                );
                let first = dealt["card-0"];
                assert!(
                    dealt.values().all(|n| *n == first),
                    "{count} cards, {per_seed} a seed, {seeds} seeds: {dealt:?}"
                );
                assert!(
                    first >= CHANGED_DEALS_PER_CARD,
                    "{count} cards, {per_seed} a seed, {seeds} seeds: {first} deals"
                );
            }
            assert_eq!(rotation_seeds(0, 10, CHANGED_DEALS_PER_CARD), 0);
            assert_eq!(rotation_seeds(5, 0, CHANGED_DEALS_PER_CARD), 0);
            assert_eq!(
                rotation_seeds(2, 2, CHANGED_DEALS_PER_CARD),
                CHANGED_DEALS_PER_CARD
            );
        }

        /// A token through its carrier, once; an unknown id is passed over.
        #[test]
        fn the_changed_wave_forces_what_a_deck_can_hold_and_passes_over_the_rest() {
            register_all();
            let forcing =
                Forcing::from_changed(&ids(&["core-090", "core-t-felinor", "no-such-card", "core-090"]));
            assert_eq!(forcing.cards, ["classic-032", "core-090"]);
            assert_eq!(forcing.per_seed, 2);
            assert!(Forcing::from_changed(&[]).cards.is_empty());
            assert!(Forcing::from_changed(&ids(&["no-such-card"])).cards.is_empty());
            assert!(Forcing::from_changed(&[]).for_seed(1).is_empty());
        }

        /// #6150: each id left out is kept once, sorted, with its reason.
        #[test]
        fn the_changed_wave_names_each_id_it_passes_over_with_its_reason() {
            register_all();
            let forcing = Forcing::from_changed(&ids(&[
                "core-090",
                "core-t-felinor",
                "no-such-card",
                "classic-t-glitch",
                "stinkyscape-t-dormant-starship",
                "core-090",
            ]));
            assert_eq!(forcing.cards, ["classic-032", "core-090"]);
            let passed = |id: &str, reason: &'static str| PassedOver {
                id: id.to_string(),
                reason,
            };
            assert_eq!(
                forcing.passed_over,
                [
                    passed("classic-t-glitch", "token no deckable card names, R279"),
                    passed("no-such-card", PASSED_OVER_UNKNOWN),
                    passed("stinkyscape-t-dormant-starship", "rule-made, R1857001"),
                ]
            );
            assert!(Forcing::from_changed(&ids(&["core-090"])).passed_over.is_empty());
        }

        /// #6150: a rule-made card prints the line and plays no wave.
        #[test]
        fn the_passed_over_line_is_absent_for_ordinary_cards_and_a_rule_made_card_plays_no_wave() {
            register_all();
            assert_eq!(
                Forcing::from_changed(&ids(&["core-090"])).passed_over_line(),
                None
            );
            let starship = Forcing::from_changed(&ids(&["stinkyscape-t-dormant-starship"]));
            assert!(starship.cards.is_empty());
            assert_eq!(
                starship.passed_over_line().as_deref(),
                Some("changed cards passed over: stinkyscape-t-dormant-starship (rule-made, R1857001)")
            );
            assert_eq!(
                rotation_seeds(starship.cards.len(), starship.per_seed, CHANGED_DEALS_PER_CARD),
                0
            );
            assert_eq!(
                Forcing::from_changed(&ids(&["core-090", "no-such-card"]))
                    .passed_over_line()
                    .as_deref(),
                Some("changed cards passed over: no-such-card (unknown to the catalog)")
            );
            let many: Vec<String> = (0..CHANGED_IDS_SHOWN + 2)
                .map(|n| format!("no-such-card-{n:03}"))
                .collect();
            let line = Forcing::from_changed(&many).passed_over_line().unwrap();
            assert!(
                line.ends_with("no-such-card-039 (unknown to the catalog), … (+2 more)"),
                "{line}"
            );
        }

        /// #6150: a card outside the pool is passed over as such.
        #[test]
        fn an_id_outside_the_pool_is_passed_over_as_outside_fuzz_pool() {
            register_all();
            let forcing = Forcing::from_changed_in(&ids(&["core-090", "core-041"]), &ids(&["core-090"]));
            assert_eq!(forcing.cards, ["core-090"]);
            assert_eq!(
                forcing.passed_over,
                [PassedOver {
                    id: "core-041".to_string(),
                    reason: PASSED_OVER_OUTSIDE_POOL
                }]
            );
        }

        /// The changed-Duos rotation deals each card `CHANGED_DUOS_DEALS_PER_CARD` times in at most
        /// `CHANGED_DUOS_MAX_SEEDS` seeds, a smaller wave than the 1v1 one.
        #[test]
        fn the_changed_duos_rotation_is_bounded_and_smaller_than_the_1v1_wave() {
            assert!(rotation_seeds(1, 1, CHANGED_DUOS_DEALS_PER_CARD) > 0);
            assert_eq!(
                rotation_seeds(100, 10, CHANGED_DUOS_DEALS_PER_CARD).min(CHANGED_DUOS_MAX_SEEDS),
                CHANGED_DUOS_MAX_SEEDS
            );
            const { assert!(CHANGED_DUOS_MAX_SEEDS <= CHANGED_WAVE_MAX_SEEDS) };
            const { assert!(CHANGED_DUOS_DEALS_PER_CARD <= CHANGED_DEALS_PER_CARD) };
        }

        /// The Battlegrounds rotation is bounded under its caps, folds every lobby through the fuzz
        /// driver, names what no lobby held, and replays a lobby through its `reproduce:` line
        /// (#10255, #10682).
        #[test]
        fn changed_bg_rotation_is_bounded_and_folds() {
            register_all();
            const {
                assert!(CHANGED_BG_DEALS_PER_ID <= CHANGED_DEALS_PER_CARD);
                assert!(CHANGED_BG_MAX_SEEDS <= CHANGED_WAVE_MAX_SEEDS);
            }
            for count in [1, 10, 100] {
                let per_seed = FORCED_SET_CARDS_PER_SEED.min(count);
                let seeds =
                    rotation_seeds(count, per_seed, CHANGED_BG_DEALS_PER_ID).min(CHANGED_BG_MAX_SEEDS);
                assert!(seeds > 0 && seeds <= CHANGED_BG_MAX_SEEDS, "{count} ids: {seeds}");
            }
            assert!(play_changed_bg_rotation(&[]).is_empty());
            let content = bg_content();

            let named = ids(&["bg-jewelosco-scarab", "bg-hero-gary", "bg-aug-stimmycheck"]);
            assert_eq!(
                bg_window(&named, named.len(), 1),
                named,
                "a window holds the whole list when it fits"
            );
            assert_eq!(
                bg_window(&ids(&["a", "b", "c"]), 1, 2),
                ids(&["b"]),
                "past it, one window a lobby in turn"
            );
            let (known, passed_over) = split_bg_ids(&content, &named);
            let mut sorted = named.clone();
            sorted.sort();
            assert_eq!(known, sorted);
            assert_eq!(bg_passed_over_line(&passed_over), None);
            let (known, passed_over) = split_bg_ids(&content, &ids(&["bg-no-such-piece"]));
            assert!(known.is_empty());
            assert_eq!(
                bg_passed_over_line(&passed_over),
                Some(
                    "changed battlegrounds passed over: bg-no-such-piece (unknown to Battlegrounds content)"
                        .to_string()
                )
            );
            assert!(play_changed_bg_on(&content, &ids(&["bg-no-such-piece"])).is_empty());

            assert!(
                play_changed_bg_on(&content, &named).is_empty(),
                "clean content holds every lobby, folds included"
            );

            let (known, _) = split_bg_ids(&content, &named);
            let per_seed = widened_per_seed(
                known.len(),
                CHANGED_BG_DEALS_PER_ID,
                CHANGED_BG_MAX_SEEDS,
                CHANGED_BG_WINDOW_CEILING,
            );
            let (args, reproduce) = bg_lobby_args(&content, 1, &bg_window(&known, per_seed, 1));
            assert_eq!((args.seeds, args.from), (1, 1));
            assert_eq!(args.seed, CHANGED_BG_SEED);
            assert!(
                reproduce.contains("battlegrounds fuzz")
                    && reproduce.contains("--from 1")
                    && reproduce.contains("--seed changed-bg")
                    && reproduce.contains("--units bg-jewelosco-scarab")
                    && reproduce.contains("--augments bg-aug-stimmycheck")
                    && reproduce.contains("--heroes bg-hero-gary"),
                "{reproduce}"
            );
            let (lobbies, faults) = play_bg_wave(&content, &args, bg_step);
            assert!(faults.is_empty(), "{faults:?}");
            assert!(!lobbies.is_empty(), "a forced lobby held");
        }

        /// The Battlegrounds rotation fails on the content faults `battlegrounds sim` fails on: a wrong
        /// augment offer, a fight the engine refused and a lobby that never ends, each replayed by its
        /// lobby's `battlegrounds fuzz` line (#10682).
        #[test]
        fn changed_bg_rotation_fails_on_the_sims_content_faults() {
            use jackioh_run::battlegrounds::{BgAction, BgAugmentCategory, BgAugmentTier, BgStep};

            register_all();
            let content = bg_content();
            let mut broken = content.clone();
            broken.augments.clear();
            for tier in [
                BgAugmentTier::Silver,
                BgAugmentTier::Gold,
                BgAugmentTier::Prismatic,
            ] {
                for n in 0..3 {
                    let mut augment = content.augments["bg-aug-stimmycheck"].clone();
                    augment.id = format!("bg-aug-test-{tier:?}-{n}");
                    augment.tier = tier;
                    augment.category = BgAugmentCategory::Economy;
                    broken.augments.insert(augment.id.clone(), augment);
                }
            }
            let refusing: Stepper = |state, content, entry| {
                let mut after = bg_step(state, content, entry)?;
                for fight in &mut after.fights {
                    fight.refused = Some("planted".to_string());
                }
                Ok(after)
            };
            // Neither a phase's end nor a concede moves the lobby on, so it never ends.
            let stuck: Stepper = |state, content, entry| match &entry.step {
                BgStep::EndPhase
                | BgStep::Act {
                    action: BgAction::Concede,
                    ..
                } => Ok(state.clone()),
                _ => bg_step(state, content, entry),
            };
            let planted: [(&BgContent, &str, Stepper, &str); 3] = [
                (
                    &broken,
                    "bg-aug-test-Silver-0",
                    bg_step,
                    "an offer breaks its guards",
                ),
                (
                    &content,
                    "bg-jewelosco-scarab",
                    refusing,
                    "a fight refused: planted",
                ),
                (&content, "bg-jewelosco-scarab", stuck, "no end after "),
            ];
            for (content, id, stepper, words) in planted {
                let changed = ids(&[id]);
                let failed = play_changed_bg_with(content, &changed, stepper);
                assert_eq!(
                    failed,
                    ["the changed Battlegrounds rotation: 4 of 4 lobbies failed"],
                    "{words}"
                );
                let (args, reproduce) = bg_lobby_args(content, 1, &changed);
                assert!(
                    reproduce.starts_with("cargo jackioh battlegrounds fuzz --seed changed-bg --from 1 ")
                        && reproduce.ends_with(id),
                    "{reproduce}"
                );
                let (_, faults) = play_bg_wave(content, &args, stepper);
                assert_eq!(faults.len(), 1, "{faults:?}");
                let rendered = faults[0].display(&args);
                let (first, line) = rendered.split_once("\n  reproduce: ").expect("a reproduce line");
                assert_eq!(line, reproduce);
                assert!(first.contains(words), "{first}");
                assert!(failures_py_pattern("BG_LOBBY").is_match(first), "{first}");
            }
        }

        /// The Battlegrounds rotation forges refusals on forced lobbies: a planted wrong refusal on
        /// a forced id fails the rotation with a `battlegrounds fuzz` reproduce line that replays it
        /// under the fuzz driver (#10682).
        #[test]
        fn changed_bg_rotation_forges_refusals_on_forced_ids() {
            use crate::battlegrounds::fuzz::UNKNOWN_UID;
            use jackioh_run::battlegrounds::{BgAction, BgStep, bg_view};

            register_all();
            let content = bg_content();
            let changed = ids(&["bg-jewelosco-scarab"]);
            // A stepper that wrongly applies every forged target-carrier instead of refusing it.
            let wrong: Stepper = |state, content, entry| {
                let BgStep::Act { seat, action } = &entry.step else {
                    return bg_step(state, content, entry);
                };
                let forged = match action {
                    BgAction::PickFind { uid } => *uid >= UNKNOWN_UID,
                    BgAction::Play {
                        target: Some(target), ..
                    } => *target >= UNKNOWN_UID,
                    BgAction::HeroPower {
                        round,
                        target: Some(target),
                    } if *round == state.round => *target >= UNKNOWN_UID,
                    BgAction::HeroPower { round, target: None } if *round == state.round => {
                        let own = bg_view(state, content, *seat).own;
                        own.power_targets.is_some() && own.power_refusal.is_none()
                    }
                    BgAction::HeroPower { round, .. } => *round != state.round,
                    BgAction::TierUp { tier } => *tier <= state.seats[*seat].tier,
                    _ => false,
                };
                if forged {
                    return Ok(state.clone());
                }
                bg_step(state, content, entry)
            };
            let failed = play_changed_bg_with(&content, &changed, wrong);
            assert_eq!(failed.len(), 1, "{failed:?}");
            assert!(
                failed[0].starts_with("the changed Battlegrounds rotation: ")
                    && failed[0].ends_with("lobbies failed"),
                "{}",
                failed[0]
            );
            let (known, _) = split_bg_ids(&content, &changed);
            let per_seed = widened_per_seed(
                known.len(),
                CHANGED_BG_DEALS_PER_ID,
                CHANGED_BG_MAX_SEEDS,
                CHANGED_BG_WINDOW_CEILING,
            );
            let seeds =
                rotation_seeds(known.len(), per_seed, CHANGED_BG_DEALS_PER_ID).min(CHANGED_BG_MAX_SEEDS);
            let mut replayed = Vec::new();
            for seed in 1..=seeds {
                let (args, reproduce) = bg_lobby_args(&content, seed, &bg_window(&known, per_seed, seed));
                assert!(
                    reproduce.contains("battlegrounds fuzz")
                        && reproduce.contains("--seed changed-bg")
                        && reproduce.contains("--units bg-jewelosco-scarab"),
                    "{reproduce}"
                );
                assert!(
                    reproduce.starts_with("cargo jackioh battlegrounds fuzz --seed changed-bg "),
                    "{reproduce}"
                );
                let (_, faults) = play_bg_wave(&content, &args, wrong);
                replayed.extend(faults.iter().map(|fault| fault.display(&args)));
            }
            assert!(!replayed.is_empty(), "the reproduce lines replay no fault");
            assert!(
                replayed.iter().all(|fault| fault.contains("was not refused")),
                "{replayed:?}"
            );
            // #10683: `scripts/failures.py` files the lobby by this line and its command.
            for fault in &replayed {
                let first = fault.lines().next().unwrap_or_default();
                let caught = failures_py_pattern("BG_LOBBY")
                    .captures(first)
                    .unwrap_or_else(|| panic!("BG_LOBBY rejects the fault: {fault}"));
                assert_eq!(&caught[1], "changed-bg", "{fault}");
                assert_eq!(
                    first,
                    format!("changed-bg-{}: {}", &caught[2], &caught[3]),
                    "{fault}"
                );
            }
        }

        fn synthetic_forcing(count: usize, per_seed: usize) -> Forcing {
            Forcing {
                named: Vec::new(),
                cards: (0..count).map(|n| format!("card-{n:03}")).collect(),
                per_seed,
                radiant: false,
                passed_over: Vec::new(),
            }
        }

        #[test]
        fn capped_duos_rotation_deals_every_changed_card_within_the_ceiling() {
            let count = 216;
            let window = widened_per_seed(
                count,
                CHANGED_DUOS_DEALS_PER_CARD,
                CHANGED_DUOS_MAX_SEEDS,
                CHANGED_WINDOW_DECK_CEILING,
            );
            assert_eq!(window, 14);
            assert!(window <= CHANGED_WINDOW_DECK_CEILING, "{window}");
            let forcing = synthetic_forcing(count, window);
            let seeds =
                rotation_seeds(count, window, CHANGED_DUOS_DEALS_PER_CARD).min(CHANGED_DUOS_MAX_SEEDS);
            assert_eq!(seeds, CHANGED_DUOS_MAX_SEEDS);
            assert!(forcing.undealt_ids(seeds).is_empty());
            assert_eq!(forcing.dealt_none_line(seeds), None);
        }

        #[test]
        fn changed_handicap_rotation_stays_capped_and_announces_medium_hard() {
            const {
                assert!(CHANGED_HANDICAP_DEALS_PER_CARD <= CHANGED_DEALS_PER_CARD);
                assert!(CHANGED_HANDICAP_MAX_SEEDS <= CHANGED_WAVE_MAX_SEEDS);
            }
            for count in [1, 10, 633] {
                let per_seed = FORCED_SET_CARDS_PER_SEED.min(count);
                let seeds = rotation_seeds(count, per_seed, CHANGED_HANDICAP_DEALS_PER_CARD)
                    .min(CHANGED_HANDICAP_MAX_SEEDS);
                assert!(
                    seeds > 0 && seeds <= CHANGED_HANDICAP_MAX_SEEDS,
                    "{count} cards: {seeds}"
                );
            }
            let count = 216;
            let window = widened_per_seed(
                count,
                CHANGED_HANDICAP_DEALS_PER_CARD,
                CHANGED_HANDICAP_MAX_SEEDS,
                CHANGED_WINDOW_DECK_CEILING,
            );
            assert!(window <= CHANGED_WINDOW_DECK_CEILING, "{window}");
            let forcing = synthetic_forcing(count, window);
            let seeds = rotation_seeds(count, window, CHANGED_HANDICAP_DEALS_PER_CARD)
                .min(CHANGED_HANDICAP_MAX_SEEDS);
            assert_eq!(seeds, CHANGED_HANDICAP_MAX_SEEDS);
            assert!(forcing.undealt_ids(seeds).is_empty());
            assert_eq!(forcing.dealt_none_line(seeds), None);

            register_all();
            let forcing = Forcing::from_changed(&ids(&["core-090"]));
            let widened = forcing.widened(
                CHANGED_HANDICAP_DEALS_PER_CARD,
                CHANGED_HANDICAP_MAX_SEEDS,
                CHANGED_WINDOW_DECK_CEILING,
            );
            let seeds = rotation_seeds(
                widened.cards.len(),
                widened.per_seed,
                CHANGED_HANDICAP_DEALS_PER_CARD,
            )
            .min(CHANGED_HANDICAP_MAX_SEEDS);
            assert_eq!(
                changed_handicap_header(&widened, seeds),
                "changed cards (Medium/Hard): 1 forced (1 a seed) over seeds 1..4: core-090"
            );
            assert!(play_changed_handicap_rotation(&forcing).is_empty());
        }

        /// A failing handicap seed's report names tier, seat and decks; its `reproduce:` line replays it.
        #[test]
        fn changed_handicap_rotation_plays_forced_cards_handicapped_and_replays_with_handicap() {
            register_all();
            let _preview = preview_every_set();
            let forcing = Forcing::from_changed(&ids(&["core-090"]));
            let play = |seed: u32, forcing: &Forcing| {
                let decks = GameSetup::handicapped(seed).decks(forcing.for_seed(seed).len());
                forcing.play(seed, decks, |decks| fuzz_handicap_deal(seed, decks, seatless))
            };
            let (seed, failure) = (1..=SWEEP_SEEDS)
                .filter(|seed| GameSetup::handicapped(*seed).start == StartKind::Plain)
                .find_map(|seed| play(seed, &forcing).err().map(|failure| (seed, failure)))
                .expect("a handicapped seed must fail under the seatless probe reducer");
            let SeedHandicap { seat, tier, handicap } = handicap_for_seed(seed);
            assert_eq!(failure.rotation, Some((tier, seat)));
            assert_eq!(failure.forced, ["core-090"]);
            for deck in [&failure.decks.0, &failure.decks.1] {
                assert_eq!(deck[0], "core-090");
            }
            let big = usize::try_from(handicap.deck_size).unwrap_or(0);
            let small = usize::try_from(DECK_SIZE).unwrap_or(0);
            let (p1, p2) = if seat == PlayerId::P1 {
                (big, small)
            } else {
                (small, big)
            };
            assert_eq!((failure.decks.0.len(), failure.decks.1.len()), (p1, p2));
            let text = report(std::slice::from_ref(&failure), 1, 0.0);
            assert!(
                text.contains(&format!(
                    "example: seed {seed} ({tier} {seat}, turn {}, {} actions)",
                    failure.turn, failure.actions
                )),
                "{text}"
            );
            assert!(
                text.contains(&format!("seed {seed} p1 deck: {}", failure.decks.0.join(", "))),
                "{text}"
            );
            assert!(
                text.contains(&format!("seed {seed} p2 deck: {}", failure.decks.1.join(", "))),
                "{text}"
            );
            assert!(
                text.contains(&format!(
                    "  reproduce: cargo jackioh fuzz --from {seed} --seeds 1 --handicap --cards core-090"
                )),
                "{text}"
            );
            assert!(
                text.contains(
                    "Reproduce one seed with: cargo jackioh fuzz --from <seed> --seeds 1 --handicap --cards core-090"
                ),
                "{text}"
            );
            let replay = Forcing::from_cards(&ids(&["core-090"])).unwrap();
            let again = play(seed, &replay)
                .err()
                .expect("the reproduce line's --handicap --cards must fail the same seed");
            assert_eq!(again.decks, failure.decks);
            assert_eq!(again.message, failure.message);
            assert_eq!(again.forced, failure.forced);
            assert_eq!(again.rotation, failure.rotation);
        }

        #[test]
        fn changed_jlards_rotation_holds_each_card_within_its_cap() {
            let shops = jlards_shops();
            let holders = |id: &str| -> Vec<u32> {
                let holding = shops.iter().filter(|(_, held)| held.contains(id));
                holding.map(|(seed, _)| *seed).collect()
            };
            let mut set: Vec<String> = crate::jlards_shops::sold_ids()
                .into_iter()
                .map(str::to_string)
                .collect();
            set.retain(|id| CATALOG[id.as_str()].set == SetName::JloreJlards);
            assert!(!set.is_empty());
            // Sold by no pile: the cards that make it stand for it.
            assert!(!set.contains(&"jlorejlards-013".to_string()));
            set.push("jlorejlards-013".to_string());

            let deals = CHANGED_JLARDS_DEALS_PER_CARD as usize;
            for id in &set {
                let seeds = jlards_rotation_seeds(&shops, std::slice::from_ref(id));
                assert_eq!(seeds.len(), deals, "{id}: {seeds:?}");
                assert_eq!(seeds, holders(id)[..deals], "{id}: the first seeds holding it");
            }
            let seeds = jlards_rotation_seeds(&shops, &set);
            assert!(seeds.len() <= CHANGED_JLARDS_MAX_GAMES, "{seeds:?}");
            for id in &set {
                assert!(
                    holders(id).iter().any(|seed| seeds.contains(seed)),
                    "{id}: no game of {seeds:?} holds it"
                );
            }
            assert_eq!(
                jlards_rotation_seeds(&shops, &ids(&["jlorejlards-001"])),
                [1, 2, 3, 4]
            );
            assert!(jlards_rotation_seeds(&shops, &ids(&["core-001-unsold"])).is_empty());
            assert!(jlards_rotation_seeds(&shops, &[]).is_empty());
        }

        #[test]
        fn cursed_pig_is_held_where_a_card_that_makes_it_is() {
            let makers = ["jlorejlards-028", "jlorejlards-029", "jlorejlards-037"];
            for (seed, held) in jlards_shops() {
                assert_eq!(
                    held.contains("jlorejlards-013"),
                    makers.iter().any(|id| held.contains(*id)),
                    "seed {seed}"
                );
            }
        }

        #[test]
        fn changed_jlards_ids_leave_the_duel_passed_over_line() {
            register_all();
            let (duel, jlards) =
                split_changed_jlards_ids(&ids(&["core-090", "jlorejlards-009", "no-such-card"]));
            assert_eq!(duel, ids(&["core-090", "no-such-card"]));
            assert_eq!(jlards, ids(&["jlorejlards-009"]));
            let forcing = Forcing::from_changed(&duel);
            assert_eq!(forcing.cards, ["core-090"]);
            assert!(
                forcing
                    .passed_over
                    .iter()
                    .any(|passed| passed.id == "no-such-card")
            );
            assert!(
                !forcing
                    .passed_over
                    .iter()
                    .any(|passed| passed.id == "jlorejlards-009")
            );
            let (duel, jlards) = split_changed_jlards_ids(&ids(&["core-090"]));
            assert_eq!(duel, ids(&["core-090"]));
            assert!(jlards.is_empty());
            let (duel, jlards) = split_changed_jlards_ids(&ids(&["jlorejlards-999"]));
            assert_eq!(duel, ids(&["jlorejlards-999"]));
            assert!(jlards.is_empty());
            assert_eq!(
                Forcing::from_changed(&duel).passed_over_line().as_deref(),
                Some("changed cards passed over: jlorejlards-999 (unknown to the catalog)")
            );
        }

        #[test]
        fn changed_jlards_rotation_plays_and_passes() {
            let rotation = play_changed_jlards_rotation(&ids(&["jlorejlards-009", "no-such-card"]));
            assert!(rotation.failed.is_empty(), "{:?}", rotation.failed);
            assert_eq!(rotation.seeds.len(), CHANGED_JLARDS_DEALS_PER_CARD as usize);
            assert_eq!(rotation.passed, rotation.seeds.len());
            assert_eq!(rotation.ai_passed, rotation.seeds.len());
            assert_eq!(rotation.passed_over, ["no-such-card"]);
            assert_eq!(
                jlards_passed_over_line(&rotation.passed_over).as_deref(),
                Some("changed jlards passed over: no-such-card (no played seed held it)")
            );
            let _preview = preview_every_set();
            for seed in &rotation.seeds {
                assert!(jlards_held_ids(*seed).contains("jlorejlards-009"), "seed {seed}");
            }
            let none = play_changed_jlards_rotation(&[]);
            assert!(none.seeds.is_empty());
            assert_eq!(none.ai_passed, 0);
        }

        #[test]
        fn changed_jlards_ai_games_open_the_shop_that_holds_the_card() {
            let changed = "jlorejlards-009";
            let shops = jlards_shops();
            let seed = jlards_rotation_seeds(&shops, &ids(&[changed]))[0];
            let record = quick_jlards_game(&GameSetup::jlards(seed).stream(""));
            let piles: Vec<&str> = record.piles.iter().map(|pile| pile.def_id.as_str()).collect();
            assert!(piles.contains(&changed), "seed {seed}: {piles:?}");
            let _preview = preview_every_set();
            let setup = GameSetup::jlards(seed);
            let state = create_game(&setup.create_options((Vec::new(), Vec::new())));
            let dealt = state.jlards.expect("a Jlards game has a shop").piles;
            assert_eq!(record.piles, dealt, "seed {seed}");
        }

        #[test]
        fn changed_jlards_ai_faults_fail_the_rotation() {
            fn clean(seed: &str) -> JlardsRecord {
                JlardsRecord {
                    seed: seed.to_string(),
                    result: Some(GameResult {
                        winner: Winner::Draw,
                        reason: GameOverReason::TurnCap,
                    }),
                    turns: 1,
                    piles: Vec::new(),
                    bought: Default::default(),
                    played: Default::default(),
                    valor: Default::default(),
                    health: Default::default(),
                    rows: Vec::new(),
                    log: Vec::new(),
                    decisions: Default::default(),
                    nodes: Default::default(),
                    most_nodes: Default::default(),
                    came_round: 0,
                    decision_rows: Vec::new(),
                    fallbacks: 0,
                    faults: Vec::new(),
                }
            }
            type Planted = fn(&str) -> JlardsRecord;
            let cases: [(Planted, &str); 5] = [
                (
                    |seed| JlardsRecord {
                        faults: vec!["1 panic(s) caught".to_string()],
                        ..clean(seed)
                    },
                    "faulted: 1 panic(s)",
                ),
                (
                    |seed| JlardsRecord {
                        faults: vec!["refused EndTurn".to_string()],
                        ..clean(seed)
                    },
                    "faulted: refused",
                ),
                (
                    |seed| JlardsRecord {
                        fallbacks: 1,
                        ..clean(seed)
                    },
                    "fell back 1",
                ),
                (
                    |seed| JlardsRecord {
                        result: None,
                        ..clean(seed)
                    },
                    "never finished",
                ),
                (|_| panic!("planted"), "panicked: planted"),
            ];
            let replayed = |play| {
                let mut rotation = JlardsRotation {
                    seeds: vec![3, 8],
                    ..JlardsRotation::default()
                };
                play_jlards_ai_seeds(&mut rotation, play);
                rotation
            };
            let passed = replayed(clean);
            assert_eq!(passed.ai_passed, 2);
            assert!(passed.failed.is_empty() && passed.ai_faults.is_empty());
            for (play, said) in cases {
                let rotation = replayed(play);
                assert_eq!(rotation.ai_passed, 0, "{said}");
                assert_eq!(rotation.failed.len(), 1, "{said}");
                assert_eq!(rotation.ai_faults.len(), 2, "{said}");
                for (lines, seed) in rotation.ai_faults.iter().zip([3, 8]) {
                    assert!(lines.contains(said), "{lines}");
                    let replay = format!("  reproduce: {}", jlards_ai_replay(seed));
                    assert!(lines.ends_with(&replay), "{lines}");
                }
            }
        }

        #[test]
        fn a_jlards_failure_prints_a_reproduce_line_that_replays_it() {
            register_all();
            let play = |seed: u32| fuzz_jlards_deal(seed, (Vec::new(), Vec::new()), seatless);
            let (seed, failure) = (1..=SWEEP_SEEDS)
                .find_map(|seed| play(seed).err().map(|failure| (seed, failure)))
                .expect("a Jlards seed must fail under the seatless probe reducer");
            assert_eq!(failure.start, StartKind::Jlards);
            assert!(failure.forced.is_empty());
            let text = report(std::slice::from_ref(&failure), 1, 0.0);
            assert!(
                text.contains(&format!(
                    "  reproduce: cargo jackioh fuzz --from {seed} --seeds 1 --jlards"
                )),
                "{text}"
            );
            assert!(!text.contains("--cards"), "{text}");
            assert!(
                text.contains("Reproduce one seed with: cargo jackioh fuzz --from <seed> --seeds 1 --jlards"),
                "{text}"
            );
            assert!(text.contains("\n  \"jlards\": "), "{text}");
            let again = play(seed).err().expect("the reproduce line replays the failure");
            assert_eq!(again.message, failure.message);
            assert_eq!(again.start, StartKind::Jlards);
        }

        #[test]
        fn radiant_rotation_covers_every_card_at_its_cap() {
            let count = 300;
            let window = widened_per_seed(
                count,
                CHANGED_RADIANT_DEALS_PER_CARD,
                CHANGED_RADIANT_MAX_SEEDS,
                CHANGED_RADIANT_WINDOW_STARTER_CEILING,
            );
            assert_eq!(window, FORCED_SET_CARDS_PER_SEED);
            let forcing = synthetic_forcing(count, window);
            let seeds =
                rotation_seeds(count, window, CHANGED_RADIANT_DEALS_PER_CARD).min(CHANGED_RADIANT_MAX_SEEDS);
            assert_eq!(seeds, CHANGED_RADIANT_MAX_SEEDS);
            assert!(forcing.undealt_ids(seeds).is_empty());
            assert_eq!(forcing.dealt_none_line(seeds), None);
        }

        #[test]
        fn uncapped_rotations_keep_todays_windows_and_seed_counts() {
            for (count, wave, radiant, duos) in [(5, 20, 6, 4), (40, 80, 24, 16)] {
                let base = FORCED_SET_CARDS_PER_SEED.min(count);
                assert_eq!(
                    widened_per_seed(
                        count,
                        CHANGED_DEALS_PER_CARD,
                        CHANGED_WAVE_MAX_SEEDS,
                        CHANGED_WINDOW_DECK_CEILING
                    ),
                    base,
                    "{count} cards"
                );
                assert_eq!(
                    widened_per_seed(
                        count,
                        CHANGED_RADIANT_DEALS_PER_CARD,
                        CHANGED_RADIANT_MAX_SEEDS,
                        CHANGED_RADIANT_WINDOW_STARTER_CEILING
                    ),
                    base,
                    "{count} cards"
                );
                assert_eq!(
                    widened_per_seed(
                        count,
                        CHANGED_DUOS_DEALS_PER_CARD,
                        CHANGED_DUOS_MAX_SEEDS,
                        CHANGED_WINDOW_DECK_CEILING
                    ),
                    base,
                    "{count} cards"
                );
                assert_eq!(rotation_seeds(count, base, CHANGED_DEALS_PER_CARD), wave);
                assert_eq!(
                    rotation_seeds(count, base, CHANGED_RADIANT_DEALS_PER_CARD),
                    radiant
                );
                assert_eq!(rotation_seeds(count, base, CHANGED_DUOS_DEALS_PER_CARD), duos);
            }
        }

        #[test]
        fn past_the_ceiling_the_rotation_names_the_cards_it_dealt_none_of() {
            let count = 400;
            let window = widened_per_seed(
                count,
                CHANGED_RADIANT_DEALS_PER_CARD,
                CHANGED_RADIANT_MAX_SEEDS,
                CHANGED_RADIANT_WINDOW_STARTER_CEILING,
            );
            assert_eq!(window, CHANGED_RADIANT_WINDOW_STARTER_CEILING);
            let forcing = synthetic_forcing(count, window);
            let seeds =
                rotation_seeds(count, window, CHANGED_RADIANT_DEALS_PER_CARD).min(CHANGED_RADIANT_MAX_SEEDS);
            assert_eq!(seeds, CHANGED_RADIANT_MAX_SEEDS);
            let undealt = forcing.undealt_ids(seeds);
            assert_eq!(undealt, forcing.cards[300..].to_vec());
            let first: Vec<String> = (300..300 + CHANGED_IDS_SHOWN)
                .map(|n| format!("card-{n:03}"))
                .collect();
            assert_eq!(
                forcing.dealt_none_line(seeds),
                Some(format!(
                    "changed cards dealt none of: 100 ({}, … (+60 more))",
                    first.join(", ")
                ))
            );
        }

        #[test]
        fn radiant_never_lists_only_cards_it_dealt() {
            let cards = ids(&["card-a", "card-b", "card-c"]);
            let coverage = Coverage {
                dealt: ids(&["card-a", "card-b"]).into_iter().collect(),
                played: IndexSet::new(),
                radiant: ids(&["card-b", "card-c"]).into_iter().collect(),
                deals: IndexMap::new(),
                forecast_judged: 0,
            };
            assert_eq!(
                resolved_and_never(&cards, &coverage),
                (ids(&["card-b"]), ids(&["card-a"]))
            );
        }

        #[test]
        fn a_changed_card_is_dealt_in_every_seed_of_its_wave_and_the_summary_counts_its_deals() {
            let wave = play_wave(1, 3, &Forcing::from_changed(&ids(&["core-090"])));
            assert!(
                wave.failures.is_empty(),
                "{}",
                report(&wave.failures, 3, wave.elapsed_ms)
            );
            assert_eq!(wave.coverage.deals.get("core-090"), Some(&3));
            let summary = wave.summary();
            assert!(summary.contains("deals per pool card: fewest "), "{summary}");
            assert!(
                summary.contains("forced (--cards core-090): core-090 into both decks"),
                "{summary}"
            );
        }

        /// The deck marks a `Run` start at `seed` draws and pins `pinned` Radiant, both seats.
        fn radiant_marks(seed: u32, pinned: usize, forcing: &Forcing) -> PerPlayerOpt<Vec<DeckMark>> {
            let setup = GameSetup::radiant(seed, pinned);
            let decks = forcing.deal(seed, setup.decks(pinned));
            setup
                .create_options(decks)
                .deck_marks
                .expect("a run start sets deck marks")
        }

        /// A Radiant game is a dungeon fight whose forced cards, first in both decks, are marked
        /// Radiant; pinning none leaves the drawn marks.
        #[test]
        fn a_radiant_game_pins_its_forced_cards_radiant_in_both_decks() {
            register_all();
            let forcing = Forcing::from_changed(&ids(&["core-090"])).pinned_radiant();
            let setup = GameSetup::radiant(1, 1);
            assert_eq!(setup.start, StartKind::Run);
            let decks = forcing.deal(1, setup.decks(1));
            assert_eq!(decks.0[0], "core-090");
            assert_eq!(decks.1[0], "core-090");
            let options = setup.create_options(decks.clone());
            assert_eq!(options.decks, decks);
            let marks = options.deck_marks.expect("a run start sets deck marks");
            for player in [PlayerId::P1, PlayerId::P2] {
                let list = marks.get(player).expect("each seat has marks");
                let first: Vec<&DeckMark> = list.iter().filter(|mark| mark.index == 0).collect();
                assert_eq!(first.len(), 1, "{player:?}: {list:?}");
                assert!(first[0].radiant, "{player:?}: {list:?}");
                assert!(
                    list.windows(2).all(|pair| pair[0].index < pair[1].index),
                    "{list:?}"
                );
            }
            // Pinning none is the plain run start's own draw.
            let plain = GameSetup {
                start: StartKind::Run,
                ..GameSetup::plain(1)
            };
            assert_eq!(
                radiant_marks(1, 0, &forcing),
                plain
                    .create_options(forcing.deal(1, plain.decks(1)))
                    .deck_marks
                    .unwrap()
            );
        }

        /// How many windows the Radiant rotation's test tries for one where plain games never resolve
        /// core-090 Radiant by chance.
        const PLAIN_WINDOWS: u32 = 8;

        /// The rotation plays the changed card Radiant-resolved, which the plain wave over the same
        /// seeds does not: the first window where core-090 resolves Radiant in no plain game (#848).
        #[test]
        fn a_radiant_rotation_resolves_the_changed_card_radiant() {
            let forcing = Forcing::from_changed(&ids(&["core-090"]));
            let from = (0..PLAIN_WINDOWS)
                .map(|window| 1 + window * CHANGED_RADIANT_DEALS_PER_CARD)
                .find(|from| {
                    let plain = play_wave(*from, CHANGED_RADIANT_DEALS_PER_CARD, &forcing);
                    !plain.coverage.radiant.contains("core-090")
                })
                .expect("a window of plain games that never resolves core-090 Radiant");
            let wave = play_radiant_wave(from, CHANGED_RADIANT_DEALS_PER_CARD, &forcing.pinned_radiant());
            assert!(
                wave.failures.is_empty(),
                "{}",
                report(&wave.failures, CHANGED_RADIANT_DEALS_PER_CARD, wave.elapsed_ms)
            );
            assert!(wave.coverage.radiant.contains("core-090"), "{}", wave.summary());
            assert_eq!(
                wave.coverage.deals.get("core-090"),
                Some(&CHANGED_RADIANT_DEALS_PER_CARD)
            );
            assert_eq!(
                wave.starts.get("run"),
                Some(&(CHANGED_RADIANT_DEALS_PER_CARD as usize))
            );
        }

        /// The caps sit at or under the changed wave's.
        #[test]
        fn the_radiant_rotation_is_sized_within_its_caps() {
            const {
                assert!(CHANGED_RADIANT_DEALS_PER_CARD <= CHANGED_DEALS_PER_CARD);
                assert!(CHANGED_RADIANT_MAX_SEEDS <= CHANGED_WAVE_MAX_SEEDS);
            }
            for count in [1, 10, 633] {
                let per_seed = FORCED_SET_CARDS_PER_SEED.min(count);
                let seeds = rotation_seeds(count, per_seed, CHANGED_RADIANT_DEALS_PER_CARD)
                    .min(CHANGED_RADIANT_MAX_SEEDS);
                assert!(
                    seeds > 0 && seeds <= CHANGED_RADIANT_MAX_SEEDS,
                    "{count} cards: {seeds}"
                );
            }
        }

        /// A failing Radiant seed's report has a `reproduce:` line with `--radiant`, its marks pin the
        /// card, and `--cards ... --radiant` replays the identical game.
        #[test]
        fn a_radiant_failure_prints_a_reproduce_line_that_replays_it() {
            register_all();
            let _preview = preview_every_set();
            let forcing = Forcing::from_changed(&ids(&["core-090"])).pinned_radiant();
            let play = |seed: u32, forcing: &Forcing| {
                let pinned = forcing.for_seed(seed).len();
                let decks = GameSetup::radiant(seed, pinned).decks(pinned);
                forcing.play(seed, decks, |decks| {
                    fuzz_radiant_deal(seed, pinned, decks, seatless)
                })
            };
            let (seed, failure) = (2..=SWEEP_SEEDS)
                .find_map(|seed| play(seed, &forcing).err().map(|failure| (seed, failure)))
                .expect("a Radiant seed must fail under the seatless probe reducer");
            assert_eq!(failure.radiant, 1);
            assert_eq!(failure.forced, ["core-090"]);
            let text = report(std::slice::from_ref(&failure), 1, 0.0);
            assert!(
                text.contains(&format!(
                    "  reproduce: cargo jackioh fuzz --from {seed} --seeds 1 --cards core-090 --radiant"
                )),
                "{text}"
            );
            assert!(
                text.contains("Reproduce one seed with: cargo jackioh fuzz --from <seed> --seeds 1 --cards core-090 --radiant"),
                "{text}"
            );
            let marks = failure.start_options().deck_marks;
            assert!(
                text.contains(&format!("  \"deckMarks\": {},", json!(marks))),
                "{text}"
            );
            let marks = marks.expect("a run start has marks");
            for player in [PlayerId::P1, PlayerId::P2] {
                assert!(
                    marks
                        .get(player)
                        .is_some_and(|list| list.iter().any(|mark| mark.index == 0 && mark.radiant)),
                    "{player:?}"
                );
            }
            let replay = Forcing::from_cards(&failure.forced).unwrap().pinned_radiant();
            let again = play(seed, &replay)
                .err()
                .expect("the reproduce line replays the failure");
            assert_eq!(again.decks, failure.decks);
            assert_eq!(again.message, failure.message);
            assert_eq!(again.forced, failure.forced);
            assert_eq!(again.radiant, failure.radiant);
        }

        /// `--radiant` replays one seed, needs `--cards`, excludes the other waves, and changes
        /// nothing without it.
        #[test]
        fn the_radiant_flag_replays_one_seed_and_stays_out_of_the_other_runs() {
            assert!(!plays_changed(&Args {
                radiant: true,
                cards: ids(&["core-090"]),
                ..args()
            }));
            let forcing = Forcing::from_changed(&ids(&["core-090"]));
            assert!(reproduce_command(3, false, false, &forcing).ends_with("--cards core-090"));
            assert!(
                reproduce_command(3, false, false, &forcing.pinned_radiant())
                    .ends_with("--cards core-090 --radiant")
            );
            assert!(forcing.json().get("radiant").is_none());
            assert_eq!(forcing.pinned_radiant().json()["radiant"], json!(true));
            let plain = forcing.summary_line().unwrap();
            assert_eq!(
                plain,
                "  forced (--cards core-090): core-090 into both decks of every seed\n"
            );
            let pinned = forcing.pinned_radiant().summary_line().unwrap();
            assert!(pinned.contains("pinned Radiant"), "{pinned}");
            let parse = |argv: &[&str]| {
                <Args as clap::Args>::augment_args(clap::Command::new("t"))
                    .try_get_matches_from(std::iter::once("t").chain(argv.iter().copied()))
            };
            assert!(parse(&["--cards", "core-090", "--radiant"]).is_ok());
            assert!(parse(&["--radiant"]).is_err());
            assert!(parse(&["--radiant", "--handicap", "--cards", "x"]).is_err());
            assert!(parse(&["--radiant", "--regress", "--cards", "x"]).is_err());
        }

        #[test]
        fn the_empty_changed_forcing_plays_no_radiant_games() {
            let forcing = Forcing::from_changed(&ids(&["no-such-card"]));
            assert!(forcing.cards.is_empty());
            assert_eq!(
                rotation_seeds(
                    forcing.cards.len(),
                    forcing.per_seed,
                    CHANGED_RADIANT_DEALS_PER_CARD
                ),
                0
            );
        }

        #[test]
        fn the_gate_plays_the_changed_wave_only_when_nothing_else_is_asked() {
            assert!(plays_changed(&args()));
            assert!(plays_changed(&Args {
                seeds: Some(20),
                ..args()
            }));
            assert!(!plays_changed(&Args {
                from: Some(700),
                ..args()
            }));
            assert!(!plays_changed(&Args {
                handicap: true,
                ..args()
            }));
            assert!(!plays_changed(&Args {
                cards: ids(&["core-090"]),
                ..args()
            }));
            assert!(!plays_changed(&Args { json: true, ..args() }));
        }

        /// A change with no card, or an unreadable base, plays and prints nothing extra; the long id
        /// list is cut.
        #[test]
        fn a_change_with_no_card_plays_nothing_and_a_long_list_is_cut() {
            let nowhere = std::env::temp_dir().join(format!("jackioh-fuzz-changed-{}", std::process::id()));
            assert!(play_changed_cards(&nowhere).is_empty());
            let few = ids(&["core-001", "core-002"]);
            assert_eq!(shown_ids(&few), "core-001, core-002");
            let many: Vec<String> = (0..CHANGED_IDS_SHOWN + 3)
                .map(|n| format!("core-{n:03}"))
                .collect();
            let shown = shown_ids(&many);
            assert!(shown.starts_with("core-000, core-001, "), "{shown}");
            assert!(shown.ends_with("core-039, … (+3 more)"), "{shown}");
        }
    }

    /// #3113, R6079000: the daily run's seeds grow with the pool.
    mod fuzz_daily_size {
        use super::*;

        /// scripts/super-limits.toml's whole number `key` under `[table]`.
        fn limit(table: &str, key: &str) -> u32 {
            let path = crate::patches::repo_root().join("scripts/super-limits.toml");
            let text =
                fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
            let mut inside = false;
            for line in text.lines() {
                let line = line.trim();
                if line.starts_with('[') {
                    inside = line == format!("[{table}]");
                } else if inside
                    && let Some((name, value)) = line.split_once('=')
                    && name.trim() == key
                {
                    return value.trim().parse().unwrap_or_else(|_| {
                        panic!("{}: [{table}] {key} is no whole number", path.display())
                    });
                }
            }
            panic!("{}: no `{key}` under [{table}]", path.display());
        }

        #[test]
        fn daily_seeds_grow_with_the_pool_from_the_floor() {
            // The pool the floor was sized for needs no more, and the first card past it does.
            assert_eq!(daily_seeds(0), DAILY_FUZZ_SEEDS_FLOOR);
            assert_eq!(daily_seeds(633), DAILY_FUZZ_SEEDS_FLOOR);
            assert_eq!(daily_seeds(641), DAILY_FUZZ_SEEDS_FLOOR);
            assert_eq!(daily_seeds(642), DAILY_FUZZ_SEEDS_FLOOR + 16);
            assert_eq!(daily_seeds(1_096), 17_098);
            assert_eq!(daily_seeds(1_097), 17_114);
            assert_eq!(daily_seeds(1_279), 19_953);
            assert!(
                daily_seeds(2 * 1_279).abs_diff(2 * daily_seeds(1_279)) <= 1,
                "twice the pool, twice the seeds"
            );
        }

        #[test]
        fn the_shards_of_a_plan_play_every_seed_once_and_in_order() {
            for shards in 1..=9 {
                let mut next = 1;
                let mut duos_next = 1;
                let mut jlards_next = 1;
                let mut bg_next = 1;
                for shard in 1..=shards {
                    let plan = daily_plan(1_279, shard, shards, u32::MAX, 0).expect("no time limit");
                    assert_eq!(
                        (plan.from, plan.duos_from, plan.jlards_from, plan.bg_from),
                        (next, duos_next, jlards_next, bg_next),
                        "{shard}/{shards}"
                    );
                    next += plan.seeds;
                    duos_next += plan.duos_seeds;
                    jlards_next += plan.jlards_seeds;
                    bg_next += plan.bg_seeds;
                }
                assert!(
                    (19_953..19_953 + shards).contains(&(next - 1)),
                    "{shards}: {next}"
                );
                assert!(
                    (DAILY_DUOS_SEEDS..DAILY_DUOS_SEEDS + shards).contains(&(duos_next - 1)),
                    "{shards}: {duos_next}"
                );
                assert!(
                    (DAILY_JLARDS_SEEDS..DAILY_JLARDS_SEEDS + shards).contains(&(jlards_next - 1)),
                    "{shards}: {jlards_next}"
                );
                assert!(
                    (DAILY_BG_SEEDS..DAILY_BG_SEEDS + shards).contains(&(bg_next - 1)),
                    "{shards}: {bg_next}"
                );
            }
            assert_eq!(
                daily_plan(1_279, 2, 4, 128, 0).expect("four shards fit").lines(),
                "from=4990\nseeds=4989\nduos_from=501\nduos_seeds=500\njlards_from=1001\njlards_seeds=1000\nbg_from=1001\nbg_seeds=1000\n"
            );
            assert_eq!(daily_shard("2/4").expect("k/K"), (2, 4));
            for bad in ["", "2", "a/4", "2/"] {
                assert!(daily_shard(bad).is_err(), "{bad}");
            }
            for (shard, shards) in [(0, 4), (5, 4), (1, 0)] {
                assert!(
                    daily_plan(1_279, shard, shards, 90, 0).is_err(),
                    "{shard}/{shards}"
                );
            }
        }

        /// R6079000, #5265: a change that outgrows the daily shards fails its own pull request.
        #[test]
        fn r6079000_the_days_fuzz_fits_its_shards_and_minutes_at_todays_pool() {
            let (shards, minutes) = (limit("shards", "fuzz"), limit("minutes", "fuzz"));
            if let Err(message) = daily_plan(FUZZ_POOL.len(), 1, shards, minutes, 0) {
                panic!("{message}");
            }
        }

        /// R6079000: fifty more cards grow the size and fail nothing.
        #[test]
        fn r6079000_fifty_more_cards_change_the_size_the_tool_reports_and_fail_nothing() {
            let (shards, minutes) = (limit("shards", "fuzz"), limit("minutes", "fuzz"));
            let pool = FUZZ_POOL.len();
            let today = daily_plan(pool, shards, shards, minutes, 0).expect("today's pool fits");
            let grown = daily_plan(pool + 50, shards, shards, minutes, 0).expect("fifty more cards fit");
            assert_eq!(daily_seeds(pool + 50) - daily_seeds(pool), 780);
            assert!(
                grown.seeds > today.seeds,
                "each shard plays more: {today:?} {grown:?}"
            );
            assert!(
                grown.from > today.from,
                "the last shard starts later: {today:?} {grown:?}"
            );
            assert_eq!(grown.duos_seeds, today.duos_seeds, "the Duos wave does not grow");
            assert_eq!(
                grown.jlards_seeds, today.jlards_seeds,
                "the Jlards wave does not grow"
            );
            assert_eq!(
                grown.bg_seeds, today.bg_seeds,
                "the Battlegrounds wave does not grow"
            );
        }

        /// R6079000: no file states the day's size.
        #[test]
        fn r6079000_super_yml_asks_the_tool_for_the_days_seeds_and_states_no_size() {
            let path = crate::patches::repo_root().join(".github/workflows/super.yml");
            let text =
                fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
            assert!(!text.contains("FUZZ_SEEDS"), "super.yml states a fuzz size");
            assert!(
                text.contains(r#"target/release/jackioh fuzz --daily "$SHARD" --minutes "$MINUTES""#),
                "super.yml's fuzz job asks `jackioh fuzz --daily` for its seeds"
            );
        }

        /// R6079000: passing the time limit asks for a shard.
        #[test]
        fn r6079000_a_shard_past_its_minutes_asks_for_the_shards_that_fit() {
            // 4,989 seeds at 1,270 ms, 500 Duos seeds at 1,700 ms, 1,000 Jlards seeds at 170 ms, 1,000
            // Battlegrounds lobbies at 150 ms and the setup: 128 minutes, 125 without the lobbies.
            assert_eq!(daily_shard_minutes(19_953, 4), 128);
            assert!(daily_plan(1_279, 1, 4, 128, 0).is_ok());
            let message = daily_plan(1_279, 1, 4, 127, 0).expect_err("127 minutes are one short");
            for part in [
                "1279 cards",
                "19953 seeds",
                "one of 4 shards",
                "4989 of them",
                "500 Duos seeds",
                "1000 Jlards seeds",
                "1000 Battlegrounds lobbies",
                "about 128 minutes of its job's 127",
                "Raise `fuzz` under [shards] in scripts/super-limits.toml (5 shards fit)",
            ] {
                assert!(message.contains(part), "{part}: {message}");
            }
            let message = daily_plan(1_279, 1, 4, 2, 0).expect_err("two minutes fit no count");
            assert!(
                message.contains("no count up to 64 fits: raise its `minutes` too"),
                "{message}"
            );
        }

        const WEEKS: [u32; 5] = [0, 1, 2, 53, 2_609];

        type Range = std::ops::Range<u32>;

        fn ranges(shards: u32, week: u32) -> [Vec<Range>; 4] {
            let plans: Vec<DailyPlan> = (1..=shards)
                .map(|shard| daily_plan(1_279, shard, shards, u32::MAX, week).expect("the week fits"))
                .collect();
            [
                plans.iter().map(|p| p.from..p.from + p.seeds).collect(),
                plans
                    .iter()
                    .map(|p| p.duos_from..p.duos_from + p.duos_seeds)
                    .collect(),
                plans
                    .iter()
                    .map(|p| p.jlards_from..p.jlards_from + p.jlards_seeds)
                    .collect(),
                plans.iter().map(|p| p.bg_from..p.bg_from + p.bg_seeds).collect(),
            ]
        }

        #[test]
        fn r9227000_shard_1_stays_and_the_others_play_one_unbroken_block() {
            for shards in 1..=9 {
                let still = ranges(shards, 0);
                for week in WEEKS {
                    for (wave, still) in ranges(shards, week).iter().zip(&still) {
                        assert_eq!(wave[0], still[0], "shard 1/{shards}, week {week}");
                        assert_eq!(wave[0].start, 1, "shard 1/{shards}, week {week}");
                        for pair in wave[1..].windows(2) {
                            assert_eq!(pair[0].end, pair[1].start, "{shards} shards, week {week}");
                        }
                        if let Some(second) = wave.get(1) {
                            assert!(second.start >= wave[0].end, "{shards} shards, week {week}");
                        }
                    }
                }
            }
        }

        #[test]
        fn r9227000_two_weeks_share_only_shard_1s_seeds() {
            for shards in 2..=9 {
                for (at, &early) in WEEKS.iter().enumerate() {
                    for &late in &WEEKS[at + 1..] {
                        for (early_wave, late_wave) in ranges(shards, early).iter().zip(ranges(shards, late))
                        {
                            let last = early_wave.last().expect("a shard").end;
                            assert!(
                                last <= late_wave[1].start,
                                "{shards} shards, weeks {early} and {late}: {last} {:?}",
                                late_wave[1]
                            );
                            if late == early + 1 {
                                assert_eq!(
                                    last, late_wave[1].start,
                                    "{shards} shards, week {late} skips seeds"
                                );
                            }
                        }
                    }
                }
            }
        }

        #[test]
        fn r9227000_the_week_moves_no_count_and_no_time_estimate() {
            let refusal = |week| daily_plan(1_279, 2, 4, 127, week).expect_err("127 minutes are one short");
            for week in WEEKS {
                let plan = daily_plan(1_279, 2, 4, 128, week).expect("four shards fit");
                assert_eq!(
                    (plan.seeds, plan.duos_seeds, plan.jlards_seeds, plan.bg_seeds),
                    (4_989, 500, 1_000, 1_000),
                    "week {week}"
                );
                assert_eq!(refusal(week), refusal(0), "week {week}");
            }
        }

        #[test]
        fn r9227000_a_week_turns_on_monday_and_starts_at_zero() {
            let days = [0, 20_807, 20_808, 20_814, 20_815, 20_821, 20_822];
            assert_eq!(days.map(week_of), [0, 0, 0, 0, 1, 1, 2]);
            assert_eq!(week_of(u64::MAX), u32::MAX);
        }

        #[test]
        fn r9227000_fifty_years_of_weeks_fit_at_twice_the_pool() {
            let pool = 2 * FUZZ_POOL.len();
            let last_week = 50 * 366 / DAYS_PER_WEEK + 1;
            for shards in 1..=9 {
                let plan = daily_plan(pool, shards, shards, u32::MAX, last_week);
                assert!(plan.is_ok(), "{shards} shards: {plan:?}");
            }
            let message = daily_plan(pool, 2, 7, u32::MAX, u32::MAX).expect_err("past the last seed");
            assert!(
                message.contains("week 4294967295's seeds for shard 2/7"),
                "{message}"
            );
            assert!(daily_plan(pool, 1, 7, u32::MAX, u32::MAX).is_ok());
            assert_eq!(shard_start(u32::MAX, 1, 1, 0), Ok(1));
            assert_eq!(shard_start(1 << 31, 2, 2, 0).ok(), None);
            assert_eq!(shard_start((1 << 31) - 1, 2, 2, 0), Ok(1 << 31));
        }
    }

    mod fuzz_coverage {
        use super::*;

        /// A fixture Unit no mana pays for, dealt into both decks of seed 1.
        const UNCASTABLE_FIXTURE: &str = "fuzz-uncastable";
        /// Ten times the catalog's dearest card (Core #100 Ceaseless Void, 100).
        const UNCASTABLE_COST: i32 = 1_000;
        /// The seeds the thread-count test plays on each pool.
        const THREAD_TEST_SEEDS: u32 = 4;

        #[test]
        fn an_uncastable_dealt_card_is_never_played_and_a_card_its_game_played_is_not() {
            register_all();
            let face = json!({ "attack": 1, "health": 1, "keywords": [], "text": "" });
            let def: jackioh_engine::CardDef = jackioh_engine::testkit::json_as(json!({
                "id": UNCASTABLE_FIXTURE, "index": UNCASTABLE_FIXTURE, "name": "Uncastable (fuzz fixture)",
                "set": "Core", "type": "Unit", "tags": [], "rarity": "Common", "token": false,
                "cost": UNCASTABLE_COST, "base": face, "radiant": face,
            }));
            let mut catalog = (*CATALOG).clone();
            catalog.insert(UNCASTABLE_FIXTURE.to_string(), def);
            jackioh_engine::testkit::register_catalog_as(catalog, jackioh_cards::catalog_version());
            let (mut p1, mut p2) = decks_for_seed(1);
            p1[0] = UNCASTABLE_FIXTURE.to_string();
            p2[0] = UNCASTABLE_FIXTURE.to_string();
            let passed = fuzz_deal(1, (p1.clone(), p2.clone()));
            jackioh_engine::testkit::clear_overrides();

            let coverage = passed
                .unwrap_or_else(|failure| panic!("{}", failure.message))
                .coverage;
            let never = coverage.never_played();
            assert!(never.contains(&UNCASTABLE_FIXTURE), "{never:?}");
            let played: Vec<&String> = p1
                .iter()
                .chain(&p2)
                .filter(|id| coverage.played.contains(*id))
                .collect();
            assert!(!played.is_empty(), "the game played none of its dealt cards");
            assert!(
                played.iter().all(|id| !never.contains(&id.as_str())),
                "{played:?} against {never:?}"
            );
        }

        #[test]
        #[ignore = "daily: four seeds; the_coverage_of_two_seeds_is_the_same_on_one_thread_and_on_two plays two per pull request"]
        fn the_coverage_is_the_same_on_one_thread_and_on_four() {
            coverage_is_the_same_on(4, THREAD_TEST_SEEDS);
        }

        #[test]
        fn the_coverage_of_two_seeds_is_the_same_on_one_thread_and_on_two() {
            coverage_is_the_same_on(2, 2);
        }

        fn coverage_is_the_same_on(threads: usize, seeds: u32) {
            let one = rayon::ThreadPoolBuilder::new().num_threads(1).build().unwrap();
            let many = rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .build()
                .unwrap();
            let serial = one.install(|| play_wave(1, seeds, &Forcing::default()));
            let parallel = many.install(|| play_wave(1, seeds, &Forcing::default()));
            assert!(
                serial.failures.is_empty(),
                "{}",
                report(&serial.failures, seeds, 0.0)
            );
            assert_eq!(serial.json()["coverage"], parallel.json()["coverage"]);
            assert_eq!(serial.coverage.line(), parallel.coverage.line());

            let never = serial.coverage.never_played();
            assert!(never.iter().all(|id| serial.coverage.dealt.contains(*id)));
            let played: Vec<&String> = serial
                .coverage
                .dealt
                .iter()
                .filter(|id| serial.coverage.played.contains(*id))
                .collect();
            assert!(!played.is_empty(), "no dealt card was played");
            assert!(played.iter().all(|id| !never.contains(&id.as_str())));
            assert!(
                serial.summary().contains("\n  coverage: "),
                "{}",
                serial.summary()
            );
        }

        /// The line names only the first `COVERAGE_SHOWN`.
        #[test]
        fn the_summary_line_and_the_json_count_the_dealt_cards_never_played_sorted_by_id() {
            let ids = |ids: &[&str]| ids.iter().map(|id| id.to_string()).collect::<IndexSet<String>>();
            let coverage = Coverage {
                dealt: ids(&["core-003", "core-001", "core-002"]),
                played: ids(&["core-002", "fuzz-token"]),
                ..Coverage::default()
            };
            assert_eq!(coverage.never_played(), vec!["core-001", "core-003"]);
            assert_eq!(
                coverage.json(),
                json!({
                    "pool": FUZZ_POOL.len(),
                    "dealt": 3,
                    "played": 1,
                    "neverPlayed": ["core-001", "core-003"],
                    "radiantResolved": 0,
                    "neverRadiant": ["core-001", "core-002", "core-003"],
                })
            );
            assert_eq!(
                coverage.line(),
                format!(
                    "  coverage: 2 of 3 dealt pool cards never played (3 of {} pool cards dealt): core-001, core-003\n",
                    FUZZ_POOL.len()
                )
            );
            assert!(
                Coverage::default()
                    .line()
                    .ends_with(&format!("(0 of {} pool cards dealt): none\n", FUZZ_POOL.len()))
            );

            let many = Coverage {
                dealt: (0..COVERAGE_SHOWN + 2)
                    .rev()
                    .map(|n| format!("core-{n:03}"))
                    .collect(),
                played: IndexSet::new(),
                ..Coverage::default()
            };
            let line = many.line();
            assert!(line.contains(": core-000, core-001, "), "{line}");
            assert!(line.ends_with(", … (+2 more)\n"), "{line}");
            assert_eq!(
                many.json()["neverPlayed"].as_array().map(Vec::len),
                Some(COVERAGE_SHOWN + 2)
            );
        }

        /// A card counts once per game that dealt it, whichever deck held it; the line names the pool's
        /// fewest and most dealt, an undealt card counting 0 and a tie going to the smaller id.
        #[test]
        fn the_deals_line_counts_the_games_that_dealt_each_pool_card() {
            let deck = |ids: &[&str]| ids.iter().map(|id| id.to_string()).collect::<Vec<String>>();
            let mut coverage = Coverage::default();
            coverage.merge(Coverage::of_game(
                &(deck(&["core-001", "core-002"]), deck(&["core-001"])),
                IndexSet::new(),
            ));
            coverage.merge(Coverage::of_game(
                &(deck(&["core-001"]), deck(&["core-003"])),
                IndexSet::new(),
            ));
            assert_eq!(coverage.deals.get("core-001"), Some(&2));
            assert_eq!(coverage.deals.get("core-002"), Some(&1));
            assert_eq!(coverage.deals.get("core-003"), Some(&1));
            let ((fewest, least), (most, many)) = coverage.fewest_and_most();
            assert_eq!(least, 0, "{fewest}: a pool card no game dealt counts 0");
            assert_eq!(
                FUZZ_POOL
                    .iter()
                    .filter(|id| !coverage.deals.contains_key(*id))
                    .min()
                    .map(String::as_str),
                Some(fewest),
                "the smallest id of the undealt"
            );
            assert_eq!((most, many), ("core-001", 2));
            assert_eq!(
                coverage.deals_line(),
                format!("  deals per pool card: fewest 0 ({fewest}), most 2 (core-001)\n")
            );
            assert_eq!(
                Coverage::default().deals_line(),
                format!(
                    "  deals per pool card: fewest 0 ({0}), most 0 ({0})\n",
                    FUZZ_POOL[0]
                )
            );
        }

        /// I18: summed over the wave.
        #[test]
        fn the_summary_counts_the_attacks_held_to_their_forecast() {
            assert_eq!(
                Coverage::default().with_forecast_judged(3).forecast_line(),
                "  forecast attacks judged: 3\n"
            );
            let mut coverage = Coverage::default();
            coverage.merge(Coverage::default().with_forecast_judged(3));
            coverage.merge(Coverage::default().with_forecast_judged(4));
            assert_eq!(coverage.forecast_judged, 7);
            assert_eq!(
                Coverage::default().forecast_line(),
                "  forecast attacks judged: 0\n"
            );
        }

        /// §19: random games of Jlore Jlards, buying as the policy picks, hold to every invariant, the hidden
        /// information's among them, and replay to the same hash.
        #[test]
        fn a_jlards_wave_passes() {
            const SEEDS: u32 = 12;
            let wave = play_jlards_wave(1, SEEDS);
            assert!(wave.failures.is_empty(), "{}", report(&wave.failures, SEEDS, 0.0));
            assert!(wave.actions_total > 0);
        }

        /// I18: plain attacks are held to the forecast; the summary and `--json` say how many were judged.
        #[test]
        fn a_wave_holds_its_attacks_to_their_forecast() {
            let wave = play_wave(1, 1, &Forcing::default());
            assert!(wave.failures.is_empty(), "{}", report(&wave.failures, 1, 0.0));
            let judged = wave.json()["forecastJudged"].as_u64().unwrap_or(0);
            assert!(judged > 0, "seed 1 judged no attack against its forecast");
            assert!(
                wave.summary()
                    .contains(&format!("\n  forecast attacks judged: {judged}\n")),
                "{}",
                wave.summary()
            );
        }
    }
}
