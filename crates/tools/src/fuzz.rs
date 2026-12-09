//! `cargo jackioh fuzz` (SURFACE §12): the M4 gate (BUILD "M4 gate", SPEC §10.9, REVIEW B8), and with
//! `--handicap` its handicapped wave (SPEC §9.9, R180–R184, R187).
//!
//! # The gate
//!
//! 1,000 games per wave (seeds 1–1000), decks drawn at random from all implemented cards, played by the
//! policy. Four assertions per seed, in this order:
//!   1. NO THROW: playing the game out raises nothing (a panic, here).
//!   2. TERMINATION: the game reaches a real `state.result` (hero death, both heroes dead, or the R2
//!      turn cap at TURN_CAP_PLAYER_TURNS player-turns), inside a bounded number of actions. Hitting
//!      the bound is a reported failure, so a non-terminating game fails loudly instead of hanging CI.
//!   3. REPLAY EQUALITY: folding `(seed, decks, log)` in a fresh `create_game` reproduces the same
//!      state hash, with no rejected actions: SPEC §9.3's "(seed, log) reconstructs any match".
//!   4. FAILURE DETAIL: every card id in the failing seed's two decks is named in the report, because
//!      a bare seed number is useless against a 100-card pool.
//!
//! And at every step, INVARIANTS: `testkit::invariants`'s I1–I23 hold on every applicable state or action
//! (stage "invariant"); I11 finds Unit tokens left in the graveyards, exile piles or held cards (R11), I12
//! shadows chosen switches and declared attacks through each turn and stint (R49, R636), I13 holds every
//! hand card and admitted graveyard card `legalActions` lists no play of to a `playReason` (§10.8, R979000,
//! R2975000), I15 every Activate ability a view shows to the listing, `usable` exactly when an `activate`
//! of it is listed (§10.8, R384, R3061000), I16 each card's own zone, owner and controller to the pile or
//! slot that holds it, and a card off the field to R78's and R766's resets (§3.2). Only the costly I6 (no
//! card a seat may not read in its view or legal actions, §10.8) and I8 (no unlisted play, attack, switch,
//! activation, Trade or Marketplace deal `reduce` accepts, §4.1, §4.2, §6.3, §10.2, §10.5) are sampled,
//! by their strides; I13 and I15 read I6's view and listing, so they ride I6's stride. I14 (every action
//! `legalActions` lists is accepted by `reduce`, §10.2) is sampled too, at setup and by its stride.
//! I17 holds what the state check leaves (§4.5): on a settled state no unit dead but R69's or R3539003's,
//! no unit in Defense Position that §4.5 step 1 switches out of it (R2179000, R2657000, R3543002,
//! R1849006) and no 1v1 hero at 0 that can lose; on every state no mana or card damage below 0 and no
//! `damage` of 0 (R63).
//! I18 holds each plain attack to the forecast its seat was shown (R3100000, R4111000); the summary's
//! `forecast attacks judged:` (`--json`'s `forecastJudged`) shows a filter that judges nothing.
//! I19 holds every card Dormant as a step begins untouched until it wakes (§6.1 Dormant, R1839000; #4454),
//! on the played path, on I14's branches and in each Duos duel.
//! I20 holds each field card's stored `damage` to the stream's `damage` and `healed` events (§4.4, §10.3, R78;
//! #4478), on the played path and in each Duos duel.
//! I21 fails a step in which a Spell changes a Unit Immune to Spells on the field (§6.1, R4453000; #4508), on
//! the played path, on I14's branches and in each Duos duel.
//! I22 holds every random `target` draw, listed `target` declaration and open `target` prompt to what its
//! source may aim at (R450, R452, R1200, R1839000, R4353002; #4540), on the played path and in each Duos duel.
//! I23 fails a step that changes an Immutable card's text, by the keyword or by Indestructible on a Unit card
//! (§6.1, R23, R386, R4353000, R4609000; #4609), on the played path, on I14's branches and in each Duos duel.
//! I9 holds the wire to the state: each `turnStarted`, `turnEnded`, `gameOver` and `manaChanged` to the
//! state it left, each `fatigue` to its seat's count, and each 1v1 hero's health to a tally kept from
//! `damage`, `healthLost`, `healed`, `healthSet` and `swapped` alone (§10.3).
//!
//! And after every action, GROWTH (#1254): each action is weighed by the events `reduce` returned, the
//! largest number on any card instance and the instances in play, and a seed fails in the "growth" stage
//! when one passes its bound. That catches runaway growth (R874000's fusion, R884000's University) at the
//! step that grew, before the engine's settle cap (§10.3) panics or memory runs out. It reads events and
//! state only, so it is as deterministic as the game.
//!
//! And on every `probe_stride()`-th state, PROBES (#1386): forged actions that are never logged, each
//! owed a refusal with no events and the state kept exactly (the nonce memory `hash_state` leaves out
//! included): a wrong seat (§9.3), a reused nonce (§10.1, §10.2), a malformed answer to an open prompt
//! (§10.6, #1574) and an action with one choice made impossible (§10.5 step 1, R90, R265, #1694). A
//! failure is the "probe" stage and names the step and the probe. The probes draw from no random
//! stream, so every game plays as it did before them.
//!
//! Determinism (SPEC §9.3, §10.7, CLAUDE.md rule 4): nothing here reads OS randomness or the clock for a
//! game (the clock only times the wave and watches it for a stalled seed, `seed_watch.rs`, #3158).
//! The deck draw, the game and the policy each come from `Rng::new`
//! over a seed string derived from the seed number, so a reported seed reproduces its game exactly, in
//! this process or any other, on any thread. The policy rng is SEPARATE from the game rng: `reduce`
//! builds its own from `(state.seed, state.rng_cursor)` as `fold` does, so the policy's coin flips are
//! outside the state and the action log is all replay needs (what assertion 3 proves).
//!
//! The seeds run in parallel (rayon): each game has its own state, rngs and monitor, and the registries
//! are the process's read-only `OnceLock`s (SURFACE §3). The report reads results back in seed order.
//!
//! # The regression corpus (#1197)
//!
//! A seed's deal moves whenever a card joins `FUZZ_POOL`, so a seed a past report named stops
//! reproducing the day the next card lands. A board drawn from the catalog moves for the same reason.
//! Each kept failure therefore pins its own decks, literal start inputs and endings-channel choice in
//! `crates/tools/fuzz-corpus/`; `--regress` replays them, never a deal or board from the live pools,
//! through the gate's checks, and the tools' `cargo test` runs it.
//!
//! # The handicapped wave
//!
//! Practice gives the AI's seat a handicap, which changes the rules a game runs through: a 25- or
//! 30-card deck (R184), one more crystal up to a higher cap (R181), an extra opening card (R182), and at
//! Hard a second start-of-turn draw with its own cast-on-draw chain, hand-cap check and fatigue step
//! (R183). This wave plays the same games with one seat handicapped, rotating by seed over Medium and
//! Hard and over both seats, through the gate's own loop and checks (`GameSetup`, `run_seed`), its log
//! folding back, handicaps included, to the live hash.
//!
//! # Starting states (#1503)
//!
//! A plain deal never sets the three setup inputs `create_game` and `fold` take beyond the decks, so the
//! paths that read them would have no random coverage. On `START_STATE_SHARE` of seeds, in both waves,
//! the game starts from a dealt deck (R433), last boards (R417, R564) or Glitch boards (R678), each board
//! holding one fused Unit (R179). Create, fold and checkpoint take the same inputs, so such a game still
//! folds back to its live hash. A corpus record pins whichever of these inputs its failure used.
//!
//! # Dungeon-fight starts (#3283)
//!
//! A dungeon fight starts its game in ways no other game does (`crates/run/src/fight.rs`,
//! `run_fight_setup`): some cards of the player's deck begin Radiant or Buffed (R2702000), each hero
//! starts at a health of its own and may hold Armor (R290, R2922000), either seat may open with extra
//! cards or crystals (R182, R181, R2922001), and a deck may hold other than `DECK_SIZE` cards (R184).
//! On `RUN_START_SHARE` of seeds, in both 1v1 waves, the game starts as that: `StartKind::Run`. The
//! seed is checked first, from a `run-start-` stream of its own, so every other seed draws the start
//! it always drew, and a `Run` seed draws no board, for a dungeon fight has none. Its decks come from
//! the `run-start-decks-` stream (`GameSetup::decks`): each of `RUN_START_DECK_MIN` to
//! `RUN_START_DECK_MAX` cards, at least as many as `--cards` forces. Its handicaps and `deckMarks`
//! come from the `start-inputs-` stream (`run_start_inputs`), the handicapped wave's tier kept on its
//! rotated seat and the run's changes layered on it, each seat's hero health drawn from 1 to
//! `RUN_START_HERO_HEALTH_MAX` with up to `RUN_START_ARMOR_MAX` Armor, up to `RUN_START_OPENING_MAX`
//! opening cards and `RUN_START_MANA_MAX` crystals, and some cards marked Radiant or Buffed up to
//! `RUN_START_BUFFS_MAX` times. Create, fold and checkpoint take the same handicaps and marks, so the
//! game goes through every check above and folds back to its live hash. The summary's `starts:`
//! line and `--json`'s `starts` count these games as `run`, and a failure's report and `--json` print
//! the handicaps and marks, which `--from N --seeds 1` deals again from the seed alone and a corpus
//! record pins literally.
//!
//! # The endings channel (#1572)
//!
//! The policy never concedes, offers or answers a draw, or emotes (R84), and `timeout`,
//! `disconnectExpired`, `ceilingReached` and `setAutoEndTurn` are the server's, so a plain wave never
//! plays those endings and cleanups across random boards. On `ENDINGS_SHARE` of seeds, in both waves,
//! `endings_action` may send one of those actions in the policy's place, logged like any other, so
//! replay, the hash and the checkpoint fold it. A corpus record pins whether its failure took the
//! channel, and the shipped §10.7 policy (`AI_SKIPPED_ACTIONS`) is unchanged.
//!
//! # Forced cards (#2387)
//!
//! A seed deals 50 of about 630 cards, so a plain wave deals any one card in fewer than one seed in
//! ten. `--cards` deals the named cards into both decks of every seed of both 1v1 waves, and into
//! all four seats' decks of every Duos seed (#4369), through `golden.rs` (a token through the card
//! whose `refs` name it, R279; a Core card and its Legacy card are two, R2511001). The streams are
//! untouched, so a wave without `--cards` plays as it always did.
//!
//! # Changed cards (#3113)
//!
//! The pull request's gate, bare `cargo jackioh fuzz --seeds 200` (no `--from`, `--handicap`, `--cards`
//! or `--json`), plays the plain wave as above and then, when the change touches cards, two more
//! things. The cards come from `changed::changed_cards`: the card scripts and catalog entries the
//! pull request moved against its base, and the pending fragments' claims, a held set's new card
//! (R1420) among them (a card no deck can hold is left out of the waves and named with its reason in a
//! `changed cards passed over:` line, #6150). Then `CHANGED_DEALS_PER_CARD` games deal
//! each of them into both decks, seeds `1..=rotation_seeds(..)` at most `CHANGED_WAVE_MAX_SEEDS`, forced
//! as `--cards` forces and failing as the gate does, its `reproduce:` line naming the slice; and
//! `fused_pairs::play_changed` plays every fused pair with one of them as its body or its text, up to
//! `CHANGED_PAIRS_MAX`, and `carried::play_changed` plays every carried era of each of them, up to
//! `CHANGED_ERAS_MAX` (#4382). A change with no card plays and prints what it always did, and so does any run
//! that names its own seeds, wave or cards.
//!
//! The wave deals every card on its normal face, so a Radiant face is played only when a game upgrades
//! the card by chance. After it, the Radiant rotation (#4161, `play_radiant_rotation`) plays
//! `CHANGED_RADIANT_DEALS_PER_CARD` games for each changed card, at most `CHANGED_RADIANT_MAX_SEEDS`
//! seeds: each is a dungeon-fight start (#3283) with the changed cards forced into both decks and the
//! forced indices (first in each deck) pinned Radiant through `deckMarks` (`GameSetup::radiant`), after
//! the start's own draws so no stream moves. It goes through the same checks and fails the gate as the
//! wave does; its `reproduce:` line ends in `--radiant`, which `--cards` takes to pin those cards for
//! one seed. Which cards resolved Radiant is printed (`changed cards resolved Radiant: …; never: …`)
//! and never fails the gate: the random policy may not play a card in a few games.
//!
//! After it, the changed-Duos rotation (#4369) plays `CHANGED_DUOS_DEALS_PER_CARD` games for each
//! changed card, at most `CHANGED_DUOS_MAX_SEEDS` seeds: Duos games with the changed cards forced
//! into all four seats' decks, through the Duos wave's checks with their own summary and coverage
//! line. It fails the gate as the wave does; its `reproduce:` line names `--duos --cards …`, which
//! forces those cards into one Duos seed's four decks.
//!
//! # The daily run's size (#3113, R6079000)
//!
//! The daily 1v1 run keeps each pool card's deck slots over the day at `DAILY_DEALS_PER_CARD`, so a
//! card the pool gains is dealt as often as the cards before it: `daily_seeds(pool)` is the seeds that
//! takes, never under `DAILY_FUZZ_SEEDS_FLOOR`. No file states that size. super.yml's `fuzz` job asks
//! the binary it is about to run, `fuzz --daily k/K --minutes T`, which prints shard k's seeds of the
//! plain and handicapped waves and of the Duos wave (`DAILY_DUOS_SEEDS`) as `name=value` lines and
//! plays nothing, so the size follows the pool of the commit under test. What stays a limit is time:
//! the plan fails, naming the fewest shards that fit, only when a shard's three waves would pass its
//! job's T minutes at `DAILY_PAIR_MS_A_SEED` and `DAILY_DUOS_MS_A_SEED`. K and T are
//! scripts/super-limits.toml's `fuzz`, which the night bot may change, and
//! `r6079000_the_days_fuzz_fits_its_shards_and_minutes_at_todays_pool` fails the pull request whose
//! cards outgrow them, before a day's run does. Each wave's summary reports the fewest and most games
//! any pool card was dealt in (`Coverage::deals_line`), so the daily log shows what each card got.
//!
//! # Pool coverage (#2426)
//!
//! A card dealt into many decks may never have its rules run, when the policy never plays it. Each wave
//! reports, over the games that passed, the dealt ids no `CardPlayed`, `TrapFired` or `CardAnnounced`
//! event named, setup's included (`Coverage`). It never fails a seed, and played is not every hook run.
//! A second line names the dealt ids no `cardResolved` showed `radiant` (#3283), so a Radiant face no
//! game ever played is listed too.
//! The changed cards' Radiant rotation (#4161) has its own summary, so its `coverage (Radiant faces)`
//! line says which of them it played Radiant.
//! The ids merge in seed order and the list is sorted, so any thread count gives the same report.

use std::cell::RefCell;
use std::fs;
use std::panic::{self, AssertUnwindSafe};
use std::path::Path;
use std::sync::{LazyLock, Once};
use std::time::Instant;

use anyhow::{Context, bail};
use indexmap::{IndexMap, IndexSet};
use jackioh_cards::{CATALOG, register_all, shipped_versions};
use jackioh_engine::testkit::{
    I6_GATE_STRIDE, I8_GATE_STRIDE, I14_GATE_STRIDE, ListedFinding, create_invariant_monitor,
    malformed_actions, malformed_answers, preview_every_set, prompt_blocked_action, set_ships,
};
use jackioh_engine::{
    AI_DIFFICULTY, AI_PLAYOUT_STEP_CAP, Action, ActionBody, BACKROW_ZONES, CardDef, CardInstance, CardType,
    CreateGameOptions, DECK_SIZE, DeckMark, Difficulty, DuosActionBody, DuosDecks, DuosEvent, DuosSeat,
    DuosState, EARLIER_DECK_SIZE, FoldArgs, GameEvent, GameState, HUMAN_HANDICAP, Handicap, KeywordKind,
    LastBoardEntry, LastBoardInput, PLAYER_IDS, PerPlayerOpt, Phase, PlayerId, ReduceResult, Rng, SetName,
    SetupKind, TURN_CAP_PLAYER_TURNS, UNIT_ZONES, begin_game, create_game, create_recorded_game,
    find_instance, fold, has_standing_draw_offer, hash_state, legal_actions, made_by_a_rule, mulligan_owed,
    opponent_of, reduce, seat_to_act, subsystems, validate_setup,
};
use jackioh_run::config::{RUN_ARTIFACT_LEVEL_MAX, RUN_DECK_MAX, RUN_STARTER_SIZE, RUN_TIERS};
use rayon::prelude::*;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::agent::panic_message;
use crate::carried;
use crate::changed;
use crate::fused_pairs;
use crate::gate::MS_PER_SECOND;
use crate::golden::{carrier_or_refusal, force_into, resolve_force};

/// `cargo jackioh fuzz [--from N] [--seeds N] [--handicap | --duos | --regress] [--cards ids|set [--radiant]]`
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
    /// Print shard k of K ("k/K") of the daily run's seeds, sized from the pool, as `name=value` lines
    /// (`from`, `seeds`, `duos_from`, `duos_seeds`), and play nothing (R6079000): super.yml's `fuzz`
    /// job reads them. Fails when the shard would pass `--minutes`, naming the shards that fit.
    #[arg(long, value_name = "k/K", requires = "minutes",
          conflicts_with_all = ["from", "seeds", "handicap", "duos", "cards", "regress", "json"])]
    pub daily: Option<String>,
    /// The time limit of the job that plays the `--daily` shard, in minutes.
    #[arg(long, requires = "daily")]
    pub minutes: Option<u32>,
}

/// Runs the gate, or with `--handicap` the handicapped wave, or with `--duos` the Duos wave, or with
/// `--regress` the regression corpus; prints its numbers and, when a seed failed, the report, and fails
/// (exit 1). The bare gate then also plays the cards the change touches (#3113, `play_changed_cards`).
pub fn run(args: Args) -> anyhow::Result<()> {
    if args.regress {
        return run_regress();
    }
    if let (Some(shard), Some(minutes)) = (&args.daily, args.minutes) {
        let (shard, shards) = daily_shard(shard)?;
        let plan = daily_plan(FUZZ_POOL.len(), shard, shards, minutes).map_err(anyhow::Error::msg)?;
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
            wave_name(args.handicap),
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

/// Whether this run plays the changed cards after its wave (#3113): only the bare gate does. A run that
/// names its seeds, its wave or its cards, or asks for JSON, plays what it names and nothing more.
fn plays_changed(args: &Args) -> bool {
    args.from.is_none() && !args.handicap && !args.json && args.cards.is_empty()
}

/// The changed cards' wave, fused pairs (#3113) and carried eras (#4382), after the plain wave; the
/// messages of what failed. A change with no card prints and plays nothing here; a change none of whose
/// cards a deck can hold prints the passed-over line and plays no wave.
fn play_changed_cards(root: &Path) -> Vec<String> {
    let changed = changed::changed_cards(root);
    if let Some(warning) = &changed.warning {
        println!("warning: {warning}");
    }
    if changed.ids.is_empty() {
        return Vec::new();
    }
    println!("changed by this pull request: {}", changed.notes.join("; "));
    let mut failed = Vec::new();
    let forcing = Forcing::from_changed(&changed.ids);
    if forcing.cards.is_empty() {
        println!("changed cards: none a deck can hold, so no wave or Radiant rotation");
        if let Some(line) = forcing.passed_over_line() {
            println!("{line}");
        }
    } else {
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
    }
    if let Err(error) = fused_pairs::play_changed(&changed.ids) {
        failed.push(format!("{error:#}"));
    }
    if let Err(error) = carried::play_changed(&changed.ids) {
        failed.push(format!("{error:#}"));
    }
    failed
}

/// The changed cards' Radiant rotation (#4161), after their wave: run-start games with each card forced
/// into both decks and pinned Radiant, `CHANGED_RADIANT_DEALS_PER_CARD` deals each at most
/// `CHANGED_RADIANT_MAX_SEEDS` seeds. The messages of what failed; which cards resolved Radiant is
/// printed and never fails, since the random policy may not play a card in a few games.
fn play_radiant_rotation(forcing: &Forcing) -> Vec<String> {
    let radiant = forcing.pinned_radiant();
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
    let (resolved, never): (Vec<String>, Vec<String>) = radiant
        .cards
        .iter()
        .cloned()
        .partition(|id| wave.coverage.radiant.contains(id));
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

/// The changed cards' Duos rotation (#4369), after their Radiant rotation: Duos games with each
/// card forced into all four seats' decks, `CHANGED_DUOS_DEALS_PER_CARD` deals each at most
/// `CHANGED_DUOS_MAX_SEEDS` seeds, through the Duos wave's checks. The messages of what failed.
fn play_changed_duos_rotation(forcing: &Forcing) -> Vec<String> {
    let seeds = rotation_seeds(forcing.cards.len(), forcing.per_seed, CHANGED_DUOS_DEALS_PER_CARD)
        .min(CHANGED_DUOS_MAX_SEEDS);
    println!(
        "changed cards (Duos): {} forced ({} a seed) over seeds 1..{seeds}: {}",
        forcing.cards.len(),
        forcing.per_seed,
        shown_ids(&forcing.cards)
    );
    let outcomes = crate::duos_fuzz::play_duos_wave(1, seeds, forcing);
    print!("{}", crate::duos_fuzz::summary(1, seeds, &outcomes, forcing));
    let failures = crate::duos_fuzz::failure_lines(&outcomes, forcing);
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

/// How many ids `shown_ids` names before it counts the rest.
const CHANGED_IDS_SHOWN: usize = 40;

/// `ids` joined, the first `CHANGED_IDS_SHOWN` of them and a count of the rest.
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

// Wave size

/// BUILD M4 gate: seeds 1–1000, one game each. This is the gate and the default.
pub const WAVE_SEEDS: u32 = 1000;

/// The smoke wave `cargo test` runs (seeds 1–20), keeping the suite's runtime bounded.
pub const SWEEP_SEEDS: u32 = 20;

/// Whether this process is the whole-suite sweep: the test build. Every other way in — `cargo
/// jackioh fuzz`, a CI step — gets the full 1,000, because the safe default when the caller is
/// unknown is the gate, not the smoke test.
fn is_whole_suite_sweep() -> bool {
    cfg!(test)
}

/// I6's stride: every state in the test sweep, every I6_GATE_STRIDE-th in the gate.
pub fn hidden_stride() -> usize {
    if is_whole_suite_sweep() { 1 } else { I6_GATE_STRIDE }
}

/// I8's stride: every state in the test sweep, every I8_GATE_STRIDE-th in the gate and the
/// handicapped wave.
pub fn unlisted_stride() -> usize {
    if is_whole_suite_sweep() { 1 } else { I8_GATE_STRIDE }
}

/// I14's stride: I14_GATE_STRIDE in the gate, the handicapped wave and the test sweep alike.
pub fn listed_stride() -> usize {
    I14_GATE_STRIDE
}

/// How many seeds this run plays from `first_seed()`: `--seeds 25` narrows it while chasing a failure,
/// `--seeds 2500` widens it (super.yml's quarters); the summary line reports which seeds ran.
pub fn wave_size(raw: Option<u32>) -> u32 {
    match raw {
        Some(parsed) if parsed >= 1 => parsed,
        _ => {
            if is_whole_suite_sweep() {
                SWEEP_SEEDS
            } else {
                WAVE_SEEDS
            }
        }
    }
}

/// The first seed of the wave, 1 unless a developer moves it. A seed is its own game whatever wave it
/// sits in, so this changes which games run and nothing about how they run.
pub fn first_seed(raw: Option<u32>) -> u32 {
    match raw {
        Some(parsed) if parsed >= 1 => parsed,
        _ => 1,
    }
}

// The daily run's size (#3113, R6079000)

/// The fewest seeds the daily 1v1 run plays, whatever the pool: what it played at 633 cards.
pub const DAILY_FUZZ_SEEDS_FLOOR: u32 = 10_000;

/// The deck slots each pool card gets over the daily run's seeds, kept as the pool grows: at 633
/// cards `DAILY_FUZZ_SEEDS_FLOOR` seeds, two decks of `DECK_SIZE` each, dealt 790 slots a card,
/// rounded down.
pub const DAILY_DEALS_PER_CARD: u64 = 780;

/// The daily Duos wave's seeds (§13, #936 B25), ten times `fuzz --duos`'s 200: a Duos game is four
/// seats and a pool, several times a 1v1 game's work. It does not grow with the pool.
pub const DAILY_DUOS_SEEDS: u32 = 2_000;

/// What one seed costs a shard of the daily run, plain and then handicapped, in milliseconds on one
/// of GitHub's four-core runners: the slowest of eight quarters of 5,000 seeds measured on 2026-12-07
/// and 2026-12-08 (runs 47846944190 and 48093893129: 2,726 to 3,764 s). An estimate that sizes the
/// plan against its job's time limit; no game is held to it.
pub const DAILY_PAIR_MS_A_SEED: u64 = 760;

/// What one Duos seed costs there: the slowest of the same eight quarters, of 500 seeds (325 to 464 s).
pub const DAILY_DUOS_MS_A_SEED: u64 = 930;

/// What a shard's job spends before its first seed: the checkout, the binaries' download and unpack.
pub const DAILY_SHARD_SETUP_MS: u64 = 120_000;

/// The seeds that deal each pool card `DAILY_DEALS_PER_CARD` deck slots when the pool holds `pool`
/// cards, never under `DAILY_FUZZ_SEEDS_FLOOR`.
pub fn daily_seeds(pool: usize) -> u32 {
    let slots_a_seed = 2 * u64::try_from(DECK_SIZE).unwrap_or(1);
    let pool = u64::try_from(pool).unwrap_or(u64::MAX);
    let needed = DAILY_DEALS_PER_CARD.saturating_mul(pool).div_ceil(slots_a_seed);
    u32::try_from(needed)
        .unwrap_or(u32::MAX)
        .max(DAILY_FUZZ_SEEDS_FLOOR)
}

/// One shard of the daily run: the seeds it plays plain and handicapped, and its Duos seeds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DailyPlan {
    pub from: u32,
    pub seeds: u32,
    pub duos_from: u32,
    pub duos_seeds: u32,
}

impl DailyPlan {
    /// The plan as super.yml's step reads it, a `name=value` line each.
    pub fn lines(&self) -> String {
        format!(
            "from={}\nseeds={}\nduos_from={}\nduos_seeds={}\n",
            self.from, self.seeds, self.duos_from, self.duos_seeds
        )
    }
}

/// The minutes one of `shards` shards takes to play its share of `seeds` and of the Duos wave, by
/// the three estimates above, rounded up.
fn daily_shard_minutes(seeds: u32, shards: u32) -> u64 {
    let ms = u64::from(seeds.div_ceil(shards)) * DAILY_PAIR_MS_A_SEED
        + u64::from(DAILY_DUOS_SEEDS.div_ceil(shards)) * DAILY_DUOS_MS_A_SEED
        + DAILY_SHARD_SETUP_MS;
    ms.div_ceil(MS_PER_MINUTE)
}

/// A minute in milliseconds.
const MS_PER_MINUTE: u64 = 60_000;

/// Shard `shard` of `shards` (1-based) of the daily run on a pool of `pool` cards (R6079000): every
/// shard plays the same count, rounded up, so the shards together play at least `daily_seeds(pool)`
/// and a seed is its own game whichever shard holds it. Err, with what to change, when a shard would
/// pass its job's `minutes`: the size is the pool's and is not for trimming, so it asks for shards.
pub fn daily_plan(pool: usize, shard: u32, shards: u32, minutes: u32) -> Result<DailyPlan, String> {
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
            "the pool of {pool} cards needs {seeds} seeds a day: one of {shards} shards would play {} of them plain and handicapped and {} Duos seeds, about {needs} minutes of its job's {minutes}. Raise `fuzz` under [shards] in scripts/super-limits.toml ({ask})",
            seeds.div_ceil(shards),
            DAILY_DUOS_SEEDS.div_ceil(shards),
        ));
    }
    let per = seeds.div_ceil(shards);
    let duos_per = DAILY_DUOS_SEEDS.div_ceil(shards);
    Ok(DailyPlan {
        from: (shard - 1) * per + 1,
        seeds: per,
        duos_from: (shard - 1) * duos_per + 1,
        duos_seeds: duos_per,
    })
}

/// The most shards `daily_plan`'s message looks through for a count that fits.
const DAILY_SHARDS_SEARCHED: u32 = 64;

/// `--daily`'s "k/K" as (k, K).
fn daily_shard(raw: &str) -> anyhow::Result<(u32, u32)> {
    let parsed = raw
        .split_once('/')
        .and_then(|(shard, shards)| Some((shard.trim().parse().ok()?, shards.trim().parse().ok()?)));
    parsed.with_context(|| format!("--daily must be \"k/K\" with 1 ≤ k ≤ K, not {raw}"))
}

/// Actions one game may take before it is declared non-terminating. A game is capped at
/// TURN_CAP_PLAYER_TURNS player-turns and a turn is capped at AI_PLAYOUT_STEP_CAP policy steps, so
/// their product is the engine's own worst case; this bound sits at that ceiling so it can only ever
/// fire on a genuine loop, never on a long-but-legal game.
fn max_actions_per_game() -> usize {
    usize::try_from(TURN_CAP_PLAYER_TURNS).unwrap_or(0) * AI_PLAYOUT_STEP_CAP
}

/// §2.5 plus R84: the policy never concedes or offers a draw, so only these can occur, a Glitch that
/// voids the match (R679), the Brains' votes (R1843001) and Stinkyscape #148.1 Edge of the
/// Universe's flight (R1843002) among them, and, in a game that takes the endings channel,
/// `ENDINGS_TERMINAL_REASONS` (#1572).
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
];

// The deck pool

/// A card kept out of the pool, with the reason and the issue it waits on.
pub struct PoolExclusion {
    pub id: &'static str,
    #[expect(dead_code, reason = "read by the person editing the list; nothing prints it")]
    pub why: &'static str,
}

/// Cards deliberately kept OUT of the fuzz deck pool.
/// Must stay empty in a green tree (BUILD definition of done: "1,000 seeds with full card pool").
pub const POOL_EXCLUSIONS: &[PoolExclusion] = &[];

static EXCLUDED_IDS: LazyLock<IndexSet<&'static str>> =
    LazyLock::new(|| POOL_EXCLUSIONS.iter().map(|entry| entry.id).collect());

/// Every deck-legal card: catalog minus tokens (§2.6 L3) and rule-made cards (R1857001),
/// minus `POOL_EXCLUSIONS`, previewing every set (R1420), sorted by catalog id.
pub static FUZZ_POOL: LazyLock<Vec<String>> = LazyLock::new(|| {
    let mut pool: Vec<String> = CATALOG
        .iter()
        .filter(|(_, def)| !def.is_token() && !made_by_a_rule(def))
        .map(|(id, _)| id.clone())
        .filter(|id| !EXCLUDED_IDS.contains(id.as_str()))
        .collect();
    pool.sort();
    pool
});

/// R1420: `FUZZ_POOL` with the sets that have not shipped left out, in the same order. The golden
/// traces deal from it (`golden.rs`), so a set being built never changes a recorded game's decks:
/// while every set ships it is `FUZZ_POOL` itself, and the decks are §13.1's.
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

/// Seeded deck draw (§9.3): one shuffle of pool, ensuring distinct cards without duplicates (§2.6 L3).
pub fn decks_for_seed(seed: u32) -> (Vec<String>, Vec<String>) {
    decks_for_seed_from(seed, &FUZZ_POOL)
}

/// `decks_for_seed` over another pool: the golden traces deal seed k from `SHIPPED_FUZZ_POOL`.
pub fn decks_for_seed_from(seed: u32, pool: &[String]) -> (Vec<String>, Vec<String>) {
    let mut rng = Rng::new(&format!("jackioh-fuzz-decks-{seed}"), 0);
    let mut shuffled = rng.shuffle(pool).into_iter();
    let size = usize::try_from(DECK_SIZE).unwrap_or(0);
    let p1 = deal_deck(&mut shuffled, size);
    (p1, deal_deck(&mut shuffled, size))
}

/// One run-start deck's size (#3283): drawn from `RUN_START_DECK_MIN` to `RUN_START_DECK_MAX`, then
/// raised to `forced` (`--cards`' cards, which a deck must hold whole) and held to the maximum.
fn run_deck_size(rng: &mut Rng, forced: usize) -> usize {
    let drawn = RUN_START_DECK_MIN + rng.int(RUN_START_DECK_MAX - RUN_START_DECK_MIN + 1);
    let size = usize::try_from(drawn).unwrap_or(0).max(forced);
    size.min(usize::try_from(RUN_START_DECK_MAX).unwrap_or(0))
}

/// The next `size` cards of a shuffled pool, as one deck, an id the deck already holds passed over
/// (a forced card, #2387). R2511001: a Core card and its Legacy card are two cards, so a deck may hold
/// both; over a pool of distinct ids this is the plain slice of the shuffle.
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

/// How many of a set's cards `--cards <set>` forces into one seed's decks (#2387): every set holds more
/// cards than a deck, so seed k takes the k-th slice of this many in `FUZZ_POOL`'s order, wrapping round.
pub const FORCED_SET_CARDS_PER_SEED: usize = 10;

/// How many games deal each changed card into both decks (#3113): the pull request's wave plays this
/// many, or `CHANGED_WAVE_MAX_SEEDS` seeds when that is fewer. A plain wave deals a card in about one
/// seed in ten; this is a wave of its own, so one changed card meets its own rules in every game it is in.
pub const CHANGED_DEALS_PER_CARD: u32 = 20;

/// The most seeds the changed cards' wave plays (#3113), about 22 seconds on the gate's runner: a change
/// of more than `CHANGED_WAVE_MAX_SEEDS * FORCED_SET_CARDS_PER_SEED / CHANGED_DEALS_PER_CARD` cards deals
/// each fewer than `CHANGED_DEALS_PER_CARD` times, which keeps `rust (checks, fuzz 200)` in its budget.
pub const CHANGED_WAVE_MAX_SEEDS: u32 = 100;

/// How many games deal each changed card on its Radiant face (#4161): the Radiant rotation plays this
/// many, or `CHANGED_RADIANT_MAX_SEEDS` seeds when that is fewer. The plain wave's copies are Radiant
/// only by an in-game upgrade, so this small second batch pins them Radiant (`GameSetup::radiant`).
pub const CHANGED_RADIANT_DEALS_PER_CARD: u32 = 6;

/// The most seeds the Radiant rotation plays (#4161), about 7 seconds on the gate's runner, on top of
/// `CHANGED_WAVE_MAX_SEEDS`'s wave: a change of many cards deals each fewer than
/// `CHANGED_RADIANT_DEALS_PER_CARD` times, which keeps `rust (checks, fuzz 200)` in its budget.
pub const CHANGED_RADIANT_MAX_SEEDS: u32 = 30;

/// How many games deal each changed card into all four Duos seats' decks (#4369): the changed-Duos
/// rotation plays this many, or `CHANGED_DUOS_MAX_SEEDS` seeds when that is fewer. Four-seat games
/// cost more than 1v1 ones, so this is smaller than `CHANGED_DEALS_PER_CARD`.
pub const CHANGED_DUOS_DEALS_PER_CARD: u32 = 4;

/// The most seeds the changed-Duos rotation plays (#4369), on top of `CHANGED_WAVE_MAX_SEEDS`'s
/// wave and the Radiant rotation: a change of many cards deals each fewer than
/// `CHANGED_DUOS_DEALS_PER_CARD` times, which keeps `rust (checks, fuzz 200)` in its budget.
pub const CHANGED_DUOS_MAX_SEEDS: u32 = 16;

/// The greatest common divisor of `a` and `b`.
fn gcd(a: usize, b: usize) -> usize {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// The fewest seeds, counted from seed 1, after which `Forcing::for_seed`'s windows of `per_seed` of
/// `count` cards have dealt every card the same number of times, and at least `deals` of them (#3113):
/// the windows start `per_seed` further on each seed and wrap, so the cards come round after
/// `count / gcd(per_seed, count)` seeds, each dealt `per_seed / gcd(per_seed, count)` times in that
/// round. 0 when there is nothing to deal.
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
/// What it says of a card `FUZZ_POOL` cannot deal.
const PASSED_OVER_OUTSIDE_POOL: &str = "outside FUZZ_POOL";

/// A changed id `Forcing::from_changed` left out, and why (#6150).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct PassedOver {
    pub(crate) id: String,
    pub(crate) reason: &'static str,
}

/// What `--cards` deals into both decks of every seed (#2387); the default forces nothing.
#[derive(Clone, Debug, Default)]
pub(crate) struct Forcing {
    /// What `--cards` named, as given.
    named: Vec<String>,
    /// The ids with each token resolved to its carrier (`golden::resolve_force`), or the set's cards of `FUZZ_POOL`.
    cards: Vec<String>,
    /// How many of `cards` one seed forces: all of an id list, `FORCED_SET_CARDS_PER_SEED` of a set's.
    per_seed: usize,
    /// Whether the games pin the forced cards Radiant (#4161): each seed then starts as a dungeon
    /// fight with the forced indices marked (`GameSetup::radiant`).
    radiant: bool,
    /// The changed ids `from_changed` left out, with why (#6150); empty for `--cards`.
    passed_over: Vec<PassedOver>,
}

impl Forcing {
    /// `self` with its games pinning the forced cards Radiant (#4161).
    pub(crate) fn pinned_radiant(&self) -> Forcing {
        Forcing {
            radiant: true,
            ..self.clone()
        }
    }

    /// What `--cards named` forces, or the default when it named nothing.
    pub(crate) fn from_cards(named: &[String]) -> anyhow::Result<Forcing> {
        if named.is_empty() {
            return Ok(Forcing::default());
        }
        // R1420: the fuzz deals every set, so the forcing resolves under the same preview.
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

    /// What the changed cards `ids` force (#3113): each id as `--cards` forces it (a token through the
    /// card whose `refs` name it), a held set's card included (R1420), and only what `FUZZ_POOL` can deal.
    /// An id the catalog lacks (a card the change removed), a token no card's `refs` name and a card a
    /// rule makes (R1857001) are passed over, each kept in `passed_over` with its reason (#6150); nothing
    /// left forces nothing.
    pub(crate) fn from_changed(ids: &[String]) -> Forcing {
        Forcing::from_changed_in(ids, &FUZZ_POOL)
    }

    /// `from_changed` over `pool` (sorted) instead of `FUZZ_POOL`, so a test can leave a card out of it.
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

    /// The changed-cards summary's line naming what `from_changed` passed over and why (#6150): `None`
    /// when it passed nothing over.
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

    /// The cards seed `seed` forces: the whole list, or the seed's slice of a set's, in turn.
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

    /// `decks` with this seed's forced cards in both: untouched when nothing is forced, so a wave
    /// without `--cards` plays the games it always played.
    pub(crate) fn deal(&self, seed: u32, decks: (Vec<String>, Vec<String>)) -> (Vec<String>, Vec<String>) {
        let forced = self.for_seed(seed);
        if forced.is_empty() {
            return decks;
        }
        (force_into(&decks.0, &forced), force_into(&decks.1, &forced))
    }

    /// `decks` with this seed's forced cards in all four Duos seats (#4369): untouched when nothing
    /// is forced, so a Duos wave without `--cards` deals exactly the decks it always dealt and draws
    /// no extra rng.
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

    /// `play` over this seed's forced decks, naming them on the failure.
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

    /// The summary's line naming what `--cards` forced, or `None` when it forced nothing.
    pub(crate) fn summary_line(&self) -> Option<String> {
        self.summary_line_in("both decks of every seed", "both decks of each seed")
    }

    /// `summary_line` for a Duos wave (#4369): the cards go into all four seats' decks, not two.
    pub(crate) fn summary_line_duos(&self) -> Option<String> {
        self.summary_line_in(
            "all four seats' decks of every seed",
            "all four seats' decks of each seed",
        )
    }

    /// `summary_line` with the decks named by `every` (the whole list) and `each` (a set's slice).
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

    /// `--json`'s `forced`: `null` when `--cards` forced nothing.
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

/// What a game starts from beyond its ordinary decks: the setup inputs `create_game` and `fold` take
/// that a plain deal never sets (§9.3).
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum StartKind {
    /// Two built decks and no boards: the plain deal.
    #[default]
    Plain,
    /// A deck dealt for one seat or both, its starting library unknown to its owner's view (R433).
    Dealt,
    /// Each seat's last board, which C+ #29 Portal to the Past can bring back (R417, R564).
    LastBoards,
    /// The two boards a Glitch may put on the field (R678).
    GlitchBoards,
    /// What a dungeon fight starts from (#3283): marks and a run's handicaps, no boards.
    Run,
}

impl StartKind {
    /// The name the summary, `--json` and the report print.
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            StartKind::Plain => "plain",
            StartKind::Dealt => "dealt",
            StartKind::LastBoards => "last-boards",
            StartKind::GlitchBoards => "glitch-boards",
            StartKind::Run => "run",
        }
    }
}

/// Every start, in the order the summary and `--json` list them.
pub(crate) const START_KINDS: [StartKind; 5] = [
    StartKind::Plain,
    StartKind::Dealt,
    StartKind::LastBoards,
    StartKind::GlitchBoards,
    StartKind::Run,
];

/// The starts a seed that does not play the plain one draws from.
const DRAWN_STARTS: [StartKind; 3] = [StartKind::Dealt, StartKind::LastBoards, StartKind::GlitchBoards];

/// The share of seeds, in both waves, that start from one of `DRAWN_STARTS`. Drawn from each seed's
/// own `start-` stream, so no other stream moves and a seed that draws `Plain` plays the game it
/// always played.
pub const START_STATE_SHARE: f64 = 0.5;

/// The share of seeds, in both waves, that start as a dungeon fight does (#3283): marks, a drawn hero
/// health and Armor, extra opening cards and crystals, and a deck of another size. A strawman. It is
/// drawn from each seed's own `run-start-` stream and checked before the `start-` draw, so a seed
/// outside it draws exactly the start it always drew.
pub const RUN_START_SHARE: f64 = 0.15;

/// The fewest cards a run-start deck holds: the deck a run begins with (`RUN_STARTER_SIZE`, DR3).
const RUN_START_DECK_MIN: i32 = RUN_STARTER_SIZE as i32;

/// The most cards a run-start deck holds: the engine's library cap, which `RUN_DECK_MAX` restates
/// (R184), the most a handicap's `deckSize` may be.
const RUN_START_DECK_MAX: i32 = RUN_DECK_MAX as i32;

/// The most health a run-start hero begins with: the final boss's (its row of `RUN_TIERS`, R3586001),
/// the highest a dungeon fight starts a hero at. The least is 1 (R290), a hero a run brought down to
/// its last point. A relic that raises the run's health only moves this up.
const RUN_START_HERO_HEALTH_MAX: i32 = RUN_TIERS[RUN_TIERS.len() - 1]
    .hero_health
    .expect("the final boss's row sets its health");

/// The largest Armor a placeholder Combat artifact gives per level (`RunFightEffect::OwnArmor`'s `n`,
/// R2922001: `Temp Crown`'s, 6 since R5243000).
const RUN_START_ARMOR_AMOUNT: i32 = 6;

/// The largest number of opening cards a placeholder Combat artifact gives per level
/// (`RunFightEffect`'s `n`, R2922001: `Temp Final Relic`'s).
const RUN_START_OPENING_AMOUNT: i32 = 2;

/// The most Armor a run-start hero begins with (R2922000): one Combat artifact at its top level
/// (`RUN_ARTIFACT_LEVEL_MAX`) gives its effect once per level (R2922001).
const RUN_START_ARMOR_MAX: i32 = RUN_START_ARMOR_AMOUNT * RUN_ARTIFACT_LEVEL_MAX;

/// The most opening cards a run-start seat draws beyond the usual (R182, R2922001), reached as Armor is.
const RUN_START_OPENING_MAX: i32 = RUN_START_OPENING_AMOUNT * RUN_ARTIFACT_LEVEL_MAX;

/// The most crystals a run-start seat gains, added to its bonus and its cap together (R181). A
/// strawman: the placeholder content's one mana curse gives the enemy one (R2922001), so three leaves
/// room for the content that follows it.
const RUN_START_MANA_MAX: i32 = 3;

/// The most Buffs a marked card of a run-start deck is dealt with (R2702000). A strawman: a run's
/// campfires and shops (`RUN_BUFF_TICKETS`) Buff a card as often as the player pays or rests.
const RUN_START_BUFFS_MAX: i32 = 3;

/// The chance, per card of a run-start deck, that it is drawn a mark (Radiant, Buffed or both; a
/// draw of neither marks nothing).
const RUN_START_MARK_CHANCE: f64 = 0.3;

/// Which seats a `Dealt` start deals: p1's, p2's or both (R433).
const DEALT_SEATS: [&[PlayerId]; 3] = [&[PlayerId::P1], &[PlayerId::P2], &[PlayerId::P1, PlayerId::P2]];

/// The most cards a manufactured board draws from `BOARD_POOL`: every zone a field has, both sides'
/// (the board a game ends on, R417), before its one fused Unit.
const BOARD_MOST_CARDS: i32 = PLAYER_IDS.len() as i32 * (UNIT_ZONES + BACKROW_ZONES);

/// The head of a readable fused id (R179), which `manufactured_board` puts before its two ingredients.
const BOARD_FUSED_HEAD: &str = "t-1:";

/// Every catalog card that can stand on the field as a game ends: Units, the tokens among them (R11,
/// R417), Traps, Field Spells and Field Traps. It holds no Spell, and covers every set, as
/// `FUZZ_POOL` does (R1420). Sorted by catalog id, so a seeded shuffle of it is the same everywhere.
static BOARD_POOL: LazyLock<Vec<String>> = LazyLock::new(|| {
    let mut pool: Vec<String> = CATALOG
        .iter()
        .filter(|(_, def)| def.type_ != CardType::Spell)
        .map(|(id, _)| id.clone())
        .collect();
    pool.sort();
    pool
});

/// R23: an Immutable card, on either face, is never fused; R4353000: nor an Indestructible Unit card,
/// which is Immutable innately.
pub(crate) fn is_immutable(def: &CardDef) -> bool {
    let unit = def.type_ == CardType::Unit;
    [&def.base, &def.radiant].iter().any(|face| {
        face.keywords.iter().any(|keyword| {
            keyword.kind() == KeywordKind::Immutable
                || (unit && keyword.kind() == KeywordKind::Indestructible)
        })
    })
}

/// The Units a manufactured board's fused card can be made of: no token, and no Immutable card, which
/// R23 means is never fused. Sorted by catalog id.
pub(crate) static FUSABLE_UNITS: LazyLock<Vec<String>> = LazyLock::new(|| {
    let mut pool: Vec<String> = CATALOG
        .iter()
        .filter(|(_, def)| def.type_ == CardType::Unit && !def.is_token())
        .filter(|(_, def)| !is_immutable(def))
        .map(|(id, _)| id.clone())
        .collect();
    pool.sort();
    pool
});

/// One seat's board, in the shape the server keeps (R417, R564): up to `BOARD_MOST_CARDS` distinct
/// cards of `BOARD_POOL`, each on a face drawn by coin, and one fused Unit of two `FUSABLE_UNITS` so
/// the fused rebuild (R179) runs. Drawn from `rng` alone.
fn manufactured_board(rng: &mut Rng) -> Vec<LastBoardEntry> {
    let count = usize::try_from(1 + rng.int(BOARD_MOST_CARDS)).unwrap_or(1);
    let cards = rng.shuffle(BOARD_POOL.as_slice());
    let mut board: Vec<LastBoardEntry> = cards
        .into_iter()
        .take(count)
        .map(|def_id| LastBoardEntry {
            def_id,
            radiant: rng.coin(),
        })
        .collect();
    if let [first, second, ..] = rng.shuffle(FUSABLE_UNITS.as_slice()).as_slice() {
        board.push(LastBoardEntry {
            def_id: format!("{BOARD_FUSED_HEAD}{first}+{second}"),
            radiant: rng.coin(),
        });
    }
    board
}

/// What a dungeon fight sets at its start for both seats (#3283), drawn from `rng` alone, p1 then p2:
/// each seat's handicap and its deck's marks. A seat starts from `base`'s handicap, the handicapped
/// wave's tier for its rotated seat, else a human's (R180), and layers on `run_fight_setup`'s own
/// changes (`crates/run/src/fight.rs`): the deck's size (R184), a hero health from 1 up to
/// `RUN_START_HERO_HEALTH_MAX` (R290), Armor (R2922000), more opening cards (R182) and crystals (R181).
/// `deck_marks` deal some cards Radiant or Buffed (R2702000). Every seat's handicap is explicit, so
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

/// Marks the first `count` deck indices of both seats Radiant (#4161), keeping a mark's drawn upgrades
/// and adding one where the draw left none. Forced cards sit first in each deck (`golden::force_into`)
/// and `run_deck_size` keeps a run deck at least as long as `forced`, so the indices are valid.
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

/// The share of seeds, in both 1v1 waves, that take the endings channel (#1572), drawn from the
/// seed's `endings-` stream. The rest play as the policy alone does, so they keep their depth.
pub const ENDINGS_SHARE: f64 = 0.25;
/// Per step, in a game that takes the channel: the chance it concedes, expires a disconnect or
/// reaches the match ceiling in the policy's place (§2.5, R79).
pub const ENDINGS_END_CHANCE: f64 = 0.004;
/// Per step while a draw offer stands, in a game that takes the channel: the chance the seat it was
/// made to answers it (R36); an offer left unanswered lapses with its turn (R269).
pub const ENDINGS_ANSWER_CHANCE: f64 = 0.2;
/// Per step, in a game that takes the channel: the chance it sends an offer, an emote (R1127), a
/// timeout (R268) or the R345 setting in the policy's place.
pub const ENDINGS_ACT_CHANCE: f64 = 0.03;

/// The endings only the endings channel reaches (#1572).
const ENDINGS_TERMINAL_REASONS: &[&str] = &["concede", "draw-accepted", "disconnect", "match-ceiling"];

/// The actions `legal_actions` offers `seat` that `keep` holds, in its order.
fn listed(state: &GameState, seat: PlayerId, keep: fn(&ActionBody) -> bool) -> Vec<ActionBody> {
    legal_actions(state, seat).into_iter().filter(keep).collect()
}

/// What the endings channel sends at `state` in the policy's place, and from which seat, or `None`
/// when the policy acts (#1572). `player` is the seat the game waits on, `rng` the seed's
/// `endings-steps-` stream. An offer, its answer and an emote go only while `legal_actions` lists
/// them; the rest are the server's, which `reduce` takes from either seat while the game is live.
fn endings_action(state: &GameState, player: PlayerId, rng: &mut Rng) -> Option<(PlayerId, ActionBody)> {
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
        }
    }
}

/// How far a game had got when it failed.
#[derive(Clone, Copy, Debug)]
struct At {
    turn: i32,
    actions: usize,
}

/// A failure carrying the stage it happened in, so the report can group by kind as well as by text,
/// plus how far the game had got — a raw panic out of `play_game` leaves no run for the report to
/// read that from.
#[derive(Debug)]
struct FuzzFailure {
    stage: FailureStage,
    message: String,
    at: At,
    /// The step behind the failure (#5154); boxed so the error stays small.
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

/// The step a failing seed stopped at (#5154), printed under its `message:`: the action, the actions
/// before it and the events one step emitted, capped by `TRACE_EVENTS_SHOWN`. Built only on a failure, so
/// a passing seed pays nothing, and kept out of `signature_of`, so grouping is unchanged.
#[derive(Clone, Debug, PartialEq, Eq)]
struct StepTrace {
    /// Which step: `step 12`, `before step 12`, `step 12 (refused)`, `setup` or `I14 branch after step 12`.
    label: String,
    /// The action as the log holds it, JSON with its seat and nonce; `None` at setup.
    action: Option<String>,
    /// `step N <action>` of the steps before this one, oldest first.
    earlier: Vec<String>,
    /// Whose events these are: `step 12`, `step 11 (the previous step)`, `setup` or `the branch`.
    events_of: String,
    total: usize,
    /// The events counted by type, most first, ties by name.
    by_type: Vec<(String, usize)>,
    head: Vec<String>,
    tail: Vec<String>,
}

impl StepTrace {
    /// `log` holds the steps before the traced one; `acting` is the traced one's action, if any.
    fn new(
        label: String,
        acting: Option<&Action>,
        log: &[Action],
        events_of: String,
        events: &[GameEvent],
    ) -> StepTrace {
        let first = log.len().saturating_sub(TRACE_EARLIER_ACTIONS);
        let earlier = log[first..]
            .iter()
            .enumerate()
            .map(|(offset, action)| clip(format!("step {} {}", first + offset + 1, json_of(action))))
            .collect();
        let mut counts: IndexMap<String, usize> = IndexMap::new();
        for event in events {
            *counts.entry(event.event_type().as_str().to_string()).or_default() += 1;
        }
        let mut by_type: Vec<(String, usize)> = counts.into_iter().collect();
        by_type.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        let line = |event: &GameEvent| clip(json_of(event));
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

    /// Setup's own events, the opening deal's.
    fn setup(events: &[GameEvent]) -> StepTrace {
        StepTrace::new("setup".to_string(), None, &[], "setup".to_string(), events)
    }

    /// The step just logged: `log` ends with its action and `events` are what its `reduce` emitted.
    fn after_step(log: &[Action], events: &[GameEvent]) -> StepTrace {
        let step = log.len();
        StepTrace::new(
            format!("step {step}"),
            log.last(),
            &log[..step.saturating_sub(1)],
            format!("step {step}"),
            events,
        )
    }

    /// A check made before `acting` is reduced, or `acting` refused: the previous step's events.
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
        )
    }

    /// An I14 finding: the listed action sent on a copy of the state after `log`, and what it emitted.
    fn branch(log: &[Action], finding: &ListedFinding) -> StepTrace {
        StepTrace::new(
            format!("I14 branch after step {}", log.len()),
            Some(&finding.action),
            log,
            "the branch".to_string(),
            &finding.events,
        )
    }

    fn elided(&self) -> usize {
        self.total - self.head.len() - self.tail.len()
    }

    /// The report's lines, indented as `report()`'s are.
    fn lines(&self) -> Vec<String> {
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

    fn json(&self) -> Value {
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

fn json_of(value: &impl Serialize) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

/// `text` cut to `TRACE_LINE_CHARS` characters, with `…` where it was cut.
fn clip(text: String) -> String {
    if text.chars().count() <= TRACE_LINE_CHARS {
        return text;
    }
    let mut cut: String = text.chars().take(TRACE_LINE_CHARS).collect();
    cut.push('…');
    cut
}

struct GameRun {
    state: GameState,
    log: Vec<Action>,
    decks: (Vec<String>, Vec<String>),
    heaviest: Heaviest,
    /// The prefix lengths whose end state held paused work (#1387): step 0 is the setup state,
    /// otherwise the state after that many actions. The checkpoint is drawn from these.
    paused: Vec<usize>,
    /// The def ids either seat played, set, fired or announced (#2426), setup's included.
    played: IndexSet<String>,
    /// The def ids that resolved on their Radiant face (#3283), setup's included.
    radiant: IndexSet<String>,
    /// I18: the attacks the monitor held to their forecast (#4111).
    forecast_judged: usize,
}

fn pending_label(state: &GameState) -> String {
    match &state.pending {
        None => "none".to_string(),
        Some(pending) => format!("\"{}\"", pending.kind),
    }
}

/// With a prompt open only its holder may act (§9.3); otherwise it is the active player's turn.
/// R265: while both mulligans are open either seat may answer first; `order` picks which.
pub(crate) fn actor_of(state: &GameState, order: &mut Rng) -> PlayerId {
    if mulligan_owed(state).len() == 2 && order.coin() {
        PlayerId::P2
    } else {
        seat_to_act(state).unwrap_or(state.active)
    }
}

/// What one game is played as: the seed that names its streams and, for the handicapped wave, which
/// seat is handicapped and how (`handicap_for_seed`), and what it starts from (`StartKind`, #1503).
/// The gate's and the handicapped wave's games go through the same loop, told apart by this alone.
#[derive(Clone, Copy, Debug)]
struct GameSetup {
    seed: u32,
    /// The handicapped wave's rotation for `seed`; `None` for the gate's two plain seats.
    rotation: Option<SeedHandicap>,
    /// What the game starts from beyond its decks (#1503), drawn from `seed` alone.
    start: StartKind,
    /// Whether the game also takes the endings channel's actions (#1572), drawn from seed alone.
    endings: bool,
    /// Whether the game is a corpus record's, made under the deck size it was found with and so
    /// created as a recorded game (`create_recorded_game`, R1705003).
    recorded: bool,
    /// How many leading deck indices of a `Run` start are pinned Radiant (#4161): the forced cards,
    /// which `force_into` puts first. 0 pins none.
    radiant: usize,
}

impl GameSetup {
    /// The gate's game for `seed`, from the start the seed draws.
    fn gate(seed: u32) -> GameSetup {
        GameSetup::plain(seed).with_drawn_start().with_drawn_endings()
    }

    /// The gate's game for `seed` from the plain start, drawing no optional inputs.
    fn plain(seed: u32) -> GameSetup {
        GameSetup {
            seed,
            rotation: None,
            start: StartKind::Plain,
            endings: false,
            recorded: false,
            radiant: 0,
        }
    }

    /// The Radiant rotation's game for `seed` (#4161): a dungeon fight whatever the seed draws, the
    /// seed's own endings draw, and the first `pinned` indices of both decks marked Radiant.
    fn radiant(seed: u32, pinned: usize) -> GameSetup {
        GameSetup {
            start: StartKind::Run,
            radiant: pinned,
            ..GameSetup::plain(seed)
        }
        .with_drawn_endings()
    }

    /// The handicapped wave's game for `seed`, with its rotation and the start the seed draws.
    fn handicapped(seed: u32) -> GameSetup {
        GameSetup {
            seed,
            rotation: Some(handicap_for_seed(seed)),
            start: StartKind::Plain,
            endings: false,
            recorded: false,
            radiant: 0,
        }
        .with_drawn_start()
        .with_drawn_endings()
    }

    /// `self` with the start its seed draws: on `RUN_START_SHARE` of seeds `Run` (#3283), drawn first
    /// from the `run-start-` stream; else (#1503) on `START_STATE_SHARE` of seeds one of
    /// `DRAWN_STARTS`, else `Plain`, drawn from the `start-` stream. A seed outside the run's share
    /// reads the `start-` stream as it always did, and a run seed draws no board (a dungeon fight
    /// starts with none).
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

    /// `self` taking the endings channel on `ENDINGS_SHARE` of seeds (#1572). The draw reads the
    /// `endings-` stream and nothing else.
    fn with_drawn_endings(self) -> GameSetup {
        let endings = Rng::new(&self.stream("endings-"), 0).chance(ENDINGS_SHARE);
        GameSetup { endings, ..self }
    }

    /// The stream named `kind` (`""` for the game's own, `policy-`, `policy-order-`, `checkpoint-`,
    /// `endings-` and `endings-steps-`): `jackioh-fuzz-<kind><seed>` for the gate and
    /// `jackioh-fuzz-handicap-<kind><seed>` for the handicapped wave.
    fn stream(&self, kind: &str) -> String {
        let wave = if self.rotation.is_some() { "handicap-" } else { "" };
        format!("jackioh-fuzz-{wave}{kind}{}", self.seed)
    }

    /// The handicap the game is created, replayed and checkpointed with (R180, R187): one seat's.
    fn handicaps(&self) -> Option<PerPlayerOpt<Handicap>> {
        self.rotation.map(|SeedHandicap { seat, handicap, .. }| {
            let mut handicaps = PerPlayerOpt::default();
            *handicaps.slot(seat) = Some(handicap);
            handicaps
        })
    }

    /// The two decks the game is dealt before `--cards` forces any (#3283): the wave's own, or for a
    /// `Run` start each seat's deck of `RUN_START_DECK_MIN` to `RUN_START_DECK_MAX` cards from
    /// `FUZZ_POOL`, both drawn from the `run-start-decks-` stream. `forced` is how many cards `--cards`
    /// forces into each deck: a `Run` deck holds at least that many, so forced cards (which `force_into`
    /// puts first) stay whole.
    fn decks(&self, forced: usize) -> (Vec<String>, Vec<String>) {
        if self.start == StartKind::Run {
            let mut rng = Rng::new(&self.stream("run-start-decks-"), 0);
            let first = run_deck_size(&mut rng, forced);
            let second = run_deck_size(&mut rng, forced);
            let mut shuffled = rng.shuffle(FUZZ_POOL.as_slice()).into_iter();
            let p1 = deal_deck(&mut shuffled, first);
            return (p1, deal_deck(&mut shuffled, second));
        }
        match self.rotation {
            Some(SeedHandicap { seat, handicap, .. }) => handicap_decks_for_seed(self.seed, seat, &handicap),
            None => decks_for_seed(self.seed),
        }
    }

    /// What `create_game` takes for this game (#1503): the game's stream, `decks`, the handicaps and
    /// the start's inputs (a board's, the dealt seats, or a dungeon fight's handicaps and marks,
    /// R2702000), drawn from the `start-inputs-` stream. Equal on every call, which is what lets the
    /// fold and the checkpoint rebuild the game from `fold_args`.
    fn create_options(&self, decks: (Vec<String>, Vec<String>)) -> CreateGameOptions {
        let mut options = CreateGameOptions {
            seed: self.stream(""),
            decks,
            handicaps: self.handicaps(),
            ..CreateGameOptions::default()
        };
        let mut rng = Rng::new(&self.stream("start-inputs-"), 0);
        match self.start {
            StartKind::Plain => {}
            StartKind::Dealt => options.dealt = rng.pick(&DEALT_SEATS).map(|seats| seats.to_vec()),
            StartKind::LastBoards => {
                options.last_boards = Some((manufactured_board(&mut rng), manufactured_board(&mut rng)));
            }
            StartKind::GlitchBoards => {
                options.glitch_boards = Some((manufactured_board(&mut rng), manufactured_board(&mut rng)));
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

    /// What `fold` takes to replay `log` over `decks`: the same setup `create_options` gives
    /// `create_game` (§9.3, R180, R187, R433, R417, R678, R2702000).
    fn fold_args(&self, decks: (Vec<String>, Vec<String>), log: Vec<Action>) -> FoldArgs {
        fold_args_from_options(&self.create_options(decks), log)
    }
}

/// What `fold` takes to replay `log` over the literal setup `options` gave `create_game` (§9.3).
fn fold_args_from_options(options: &CreateGameOptions, log: Vec<Action>) -> FoldArgs {
    FoldArgs {
        seed: options.seed.clone(),
        decks: options.decks.clone(),
        log,
        handicaps: options.handicaps.clone(),
        dealt: options.dealt.clone(),
        last_boards: options.last_boards.clone(),
        glitch_boards: options.glitch_boards.clone(),
        deck_marks: options.deck_marks.clone(),
        ..FoldArgs::default()
    }
}

/// One game played by §10.7's policy (`legal_actions` minus `AI_SKIPPED_ACTIONS`, R84, R44).
/// In an endings channel seed, `endings_action` may act (#1572); probes go through `probe` (#1386).
fn play_game(
    setup: &GameSetup,
    decks: (Vec<String>, Vec<String>),
    probe: Reducer,
) -> Result<GameRun, FuzzFailure> {
    play_game_with_options(setup, &setup.create_options(decks), probe)
}

/// `play_game` from literal setup options. Corpus replay passes its pinned inputs here unchanged.
fn play_game_with_options(
    setup: &GameSetup,
    options: &CreateGameOptions,
    probe: Reducer,
) -> Result<GameRun, FuzzFailure> {
    register_all();

    // R1705003: a corpus record's game is one already made, under the deck size it was found with.
    let start = if setup.recorded {
        create_recorded_game(options)
    } else {
        create_game(options)
    };
    let begun = begin_game(&start);
    let mut state = begun.state;
    let mut policy = Rng::new(&setup.stream("policy-"), 0);
    // R265: while both mulligans are open either seat may answer first; a stream of its own picks
    // which, so the fuzz plays both orders (the game is the same either way, R265).
    let mut order = Rng::new(&setup.stream("policy-order-"), 0);
    let mut endings = setup
        .endings
        .then(|| Rng::new(&setup.stream("endings-steps-"), 0));
    let mut log: Vec<Action> = Vec::new();
    let mut monitor = create_invariant_monitor(&state);
    let stride = hidden_stride();
    let unlisted_stride = unlisted_stride();
    let listed_stride = listed_stride();
    let probe_stride = probe_stride();
    let max_actions = max_actions_per_game();
    let mut heaviest = Heaviest::default();
    // The events the last logged action returned, which a probe of its nonce is owed (#1386).
    let mut last_events: Vec<GameEvent> = Vec::new();
    // #2426: the cards the game played, from setup's events on (a cast on draw among them).
    let mut played: IndexSet<String> = IndexSet::new();
    note_played(&mut played, &begun.events);
    // #3283: the cards that resolved Radiant, as `played` is gathered.
    let mut radiant: IndexSet<String> = IndexSet::new();
    note_radiant(&mut radiant, &begun.events);
    // Setup's own events: a Unit cast on draw in the opening deal (C+ #26 Tommy Tempo) enters there.
    let mut opening = monitor.after(&begun.events, &state);
    opening.extend(monitor.hidden(&state));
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
    // #1387: the checkpoint prefers a state with paused work; step 0 is the setup state.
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

        // #1386: forged actions against this state, never logged. A channel action is skipped: the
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
        log.push(action);
        state = result.state;
        if state_paused(&state) {
            paused_steps.push(log.len());
        }

        let mut broken = monitor.after(&result.events, &state);
        if log.len().is_multiple_of(stride) || state.result.is_some() {
            broken.extend(monitor.hidden(&state));
        }
        if log.len().is_multiple_of(unlisted_stride) {
            broken.extend(monitor.unlisted(&state));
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
        for (measure, value) in MEASURES.into_iter().zip(weights) {
            if heaviest.list(measure).first().is_none_or(|top| value > top.value) {
                let heavy = Heavy {
                    seed: setup.seed,
                    step,
                    action: action_type.clone(),
                    card: card.clone(),
                    value,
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

/// Assertion 2: the game ended the way §2.5 says a policy game can end, inside the R2 cap.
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

/// Assertion 3: `(seed, log)` is the truth (§9.3). Fold from scratch and compare the hash.
fn check_replay(setup: &GameSetup, run: &GameRun) -> Result<(), FuzzFailure> {
    check_replayed(run, setup.fold_args(run.decks.clone(), run.log.clone()))
}

/// `check_replay` from the same literal setup options that created the live game.
fn check_replay_with_options(options: &CreateGameOptions, run: &GameRun) -> Result<(), FuzzFailure> {
    check_replayed(run, fold_args_from_options(options, run.log.clone()))
}

/// Checks the state `fold_args` rebuilds against the live `run`.
fn check_replayed(run: &GameRun, fold_args: FoldArgs) -> Result<(), FuzzFailure> {
    let at = At {
        turn: run.state.turn,
        actions: run.log.len(),
    };
    register_all();
    // R180, R187: the handicaps are part of what a game replays from, and so is its start (#1503).
    let replayed = fold(&fold_args);

    if let Some(first) = replayed.errors.first() {
        return Err(FuzzFailure::new(
            FailureStage::Replay,
            format!(
                "replaying the log rejected {} action(s); first at nonce \"{}\": {}",
                replayed.errors.len(),
                first.nonce,
                first.error
            ),
            at,
        ));
    }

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
    // What `hash_state` leaves out (`applied`, `opening`, `generators`) still has to fold back:
    // a fold that rebuilds the hash but not the whole match did not reproduce it (§9.3).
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

// The serialization checkpoint (#1387)

/// Whether the state holds paused work (SPEC §10.1): an open prompt, a parked `work` remainder,
/// or an owed mulligan. This is the single definition of the states the checkpoint prefers.
pub(crate) fn state_paused(state: &GameState) -> bool {
    state.pending.is_some() || !state.work.is_empty() || !mulligan_owed(state).is_empty()
}

/// Which prefix length the checkpoint restarts from, and whether it holds paused work: a
/// seed-drawn paused step when one occurred, else the mid-game fallback. `actions` is the live
/// log's length, so step 0 is the setup state and the fallback halves the game.
pub(crate) fn checkpoint_step(stream: &str, paused: &[usize], actions: usize) -> (usize, bool) {
    if paused.is_empty() {
        return (actions / 2, false);
    }
    let mut rng = Rng::new(stream, 0);
    (rng.pick(paused).copied().unwrap_or(actions / 2), true)
}

/// The state through JSON text and back: what SPEC §9.3's checkpoint stores after the log's
/// newest row and §10.1 requires paused work to survive. A 1v1 game's or a Duos game's.
pub(crate) fn round_trip<S: Serialize + for<'de> Deserialize<'de>>(state: &S) -> Result<S, String> {
    let text = serde_json::to_string(state)
        .map_err(|error| format!("the round trip could not serialize the state: {error}"))?;
    serde_json::from_str(&text)
        .map_err(|error| format!("the round trip could not parse the state back: {error}"))
}

/// The top-level fields where two serialized states differ (`serde_json::to_value` of each),
/// in key order: the left value's keys, then keys only the right value holds. One entry per
/// differing field — `{field} differs`, naming the first differing entry inside `applied` and
/// `generators`, the records `hash_state` leaves out — so a failure names what the hash cannot
/// see (§9.3). Empty when the two values are equal.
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

/// The first generator whose root differs or is missing on one side, in key order: the left map's
/// keys, then keys only the right map holds. That key is the Created card's instance id.
fn first_generator_at(before: &Map<String, Value>, after: &Map<String, Value>) -> Option<String> {
    before
        .keys()
        .chain(after.keys().filter(|key| !before.contains_key(*key)))
        .find(|key| before.get(*key) != after.get(*key))
        .cloned()
}

/// The first index where two `applied` logs differ: the live entry's nonce when it carries one,
/// else its `#{index}`; when one log is a strict prefix of the other, the first missing index.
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

/// `state_diff` between two states, joined for a failure message: never empty, so a mismatch
/// names a field rather than reporting a bare inequality.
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

/// `state` restored by `restore`, required to hash as `state` does under `hash` and then to equal
/// it: the restored state, or the mismatch. The equality arm catches what the hash leaves out
/// (`applied`, `opening`, `generators`), which `hash_state` skips by design. Every wave restores
/// with `round_trip`; a test plants a lossy one.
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

/// What one game's checkpoint crossed and what it cost: whether it restarted from paused work and
/// its round trip's cost in milliseconds.
struct CheckpointReport {
    paused: bool,
    ms: u128,
}

/// Assertion 4 (#1387): state survives serialized restart at checkpoint step.
/// Fails in "checkpoint" stage, or when its round trip takes longer than `CHECKPOINT_TIME_BOUND_MS`
/// (#1803, #3712).
fn check_serial_restart(
    setup: &GameSetup,
    decks: &(Vec<String>, Vec<String>),
    log: &[Action],
    live: &GameState,
    paused: &[usize],
) -> Result<CheckpointReport, FuzzFailure> {
    check_serial_restart_with(setup, decks, log, live, paused, reduce)
}

/// `check_serial_restart`, the rest of the log applied to the restored state through `continue_with`
/// (`reduce`; a test plants a slow one, #3712).
fn check_serial_restart_with(
    setup: &GameSetup,
    decks: &(Vec<String>, Vec<String>),
    log: &[Action],
    live: &GameState,
    paused: &[usize],
    continue_with: Reducer,
) -> Result<CheckpointReport, FuzzFailure> {
    check_serial_restart_with_options(
        setup,
        &setup.create_options(decks.clone()),
        log,
        live,
        paused,
        continue_with,
    )
}

/// `check_serial_restart` from the same literal setup options that created the live game.
fn check_serial_restart_with_options(
    setup: &GameSetup,
    options: &CreateGameOptions,
    log: &[Action],
    live: &GameState,
    paused: &[usize],
    continue_with: Reducer,
) -> Result<CheckpointReport, FuzzFailure> {
    let at = At {
        turn: live.turn,
        actions: log.len(),
    };
    let (step, was_paused) = checkpoint_step(&setup.stream("checkpoint-"), paused, log.len());
    register_all();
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
    let started_at = Instant::now();
    let mut state = verify_round_trip(&prefix.state, hash_state, round_trip)
        .map_err(|message| FuzzFailure::new(FailureStage::Checkpoint, message, at))?;
    // #3712: the restart's cost ends here. The continuation below is the game's own `reduce`, checked
    // for the live hash and ending but not timed: its cost grows with the game, as the prefix fold's does.
    let ms = started_at.elapsed().as_millis();
    for action in &log[step..] {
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
    // The restored game must resume to the live state whole, not only to its hash: a loss in
    // `applied`, `opening` or `generators` survives the round trip and the continuation (§9.3).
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
        paused: was_paused,
        ms,
    })
}

// Growth inside one action (#1254)

/// The most wall-clock time one game's serialized restart may take (#1387): the state's round trip
/// through JSON and its two hashes. It times neither the prefix fold that rebuilds the checkpoint state
/// from turn 0 nor the continuation from the restored state: both are the game's own `fold` and
/// `reduce`, which grow with its length and board, and a loaded runner stretched each past the bound
/// (#1803: seed 1557 handicapped, the fold; #3712: seed 247, a Zephrys dry run on a 300-instance
/// board, the continuation). The continuation is still held to the live hash, the ending and
/// the whole live state.
pub const CHECKPOINT_TIME_BOUND_MS: u128 = 5_000;

/// The most events one turn of one action may emit. Bounds runaway growth before settle cap (§10.3),
/// leaving margin for R58's full-library draw chain. An action that plays several turns, nobody asked
/// anything between them (S+ T-the-enigmata's self-playing turns, R3569004), is weighed a turn at a
/// time (`most_events_in_a_turn`, #4375).
pub const GROWTH_EVENTS_BOUND: i64 = 10_000;

/// The most events of one step a failure's trace prints (#5154): the first `TRACE_EVENTS_HEAD` and the
/// rest of this count from the end, with a `… K more` line between them when the step emitted more.
const TRACE_EVENTS_SHOWN: usize = 200;

/// How many of `TRACE_EVENTS_SHOWN` come from the start of the step's events.
const TRACE_EVENTS_HEAD: usize = TRACE_EVENTS_SHOWN / 2;

/// How many of the steps before the failing one a trace lists the action of.
const TRACE_EARLIER_ACTIONS: usize = 4;

/// The longest an action's or an event's line in a trace may be, in characters; a longer one ends in `…`.
const TRACE_LINE_CHARS: usize = 600;

/// The largest number any card instance may carry after one action (attack, health, cost, counter),
/// catching runaway scaling (e.g. R884000 University).
pub const GROWTH_NUMBER_BOUND: i64 = 2_000;

/// The most card instances both sides may hold after one action in every zone,
/// catching chains adding unbounded cards (fusions bounded by R874000 `FUSED_CARDS_CAP`).
pub const GROWTH_INSTANCES_BOUND: i64 = 2_000;

/// The most events one Duos action may emit. Measured 2026-10-20 over the release Duos wave
/// (seeds 1–200): the most one passing game's action emitted was 157 (seed 63, step 263), so this
/// keeps a margin of about 63×. A round-close legitimately settles two duels, so expect about twice
/// the solo traffic here; no bound/6 breach, so the solo-matching starting value stands.
pub const DUOS_GROWTH_EVENTS_BOUND: i64 = 10_000;

/// The largest number any card instance may carry after one Duos action, in either duel. Measured
/// 2026-10-20 over the same wave: the largest was 54 (seed 29, step 305), so this keeps a margin of
/// about 37×; no bound/6 breach, so the solo-matching starting value stands.
pub const DUOS_GROWTH_NUMBER_BOUND: i64 = 2_000;

/// The most card instances both duels may hold after one Duos action, in every zone. Measured
/// 2026-10-20 over the same wave: the most was 275 (seed 63, step 271), so this keeps a margin of
/// about 7×; no bound/6 breach, so the solo-matching starting value stands.
pub const DUOS_GROWTH_INSTANCES_BOUND: i64 = 2_000;

/// How many of a measure's heaviest actions the summary and `--json` list.
pub const HEAVIEST_SHOWN: usize = 5;

/// What one action is weighed by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Measure {
    Events,
    Largest,
    Instances,
}

/// Every measure, in the order `weigh` returns them.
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

    /// The Duos wave's bound for this measure (`DUOS_GROWTH_*_BOUND`).
    fn duos_bound(self) -> i64 {
        match self {
            Measure::Events => DUOS_GROWTH_EVENTS_BOUND,
            Measure::Largest => DUOS_GROWTH_NUMBER_BOUND,
            Measure::Instances => DUOS_GROWTH_INSTANCES_BOUND,
        }
    }
}

/// One action's weight by one measure.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Heavy {
    pub(crate) seed: u32,
    /// The action's 1-based place in the game's log.
    pub(crate) step: usize,
    /// The action's wire name (`ActionType`).
    pub(crate) action: String,
    /// The def id of the card that acted, for an action with one.
    pub(crate) card: Option<String>,
    pub(crate) value: i64,
}

/// The heaviest actions by each measure, heaviest first, ties to the lower seed and then the lower step.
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

    /// Folds one game's heaviest actions in, keeping HEAVIEST_SHOWN of each measure.
    pub(crate) fn merge(&mut self, game: &Heaviest) {
        for measure in MEASURES {
            for heavy in game.list(measure) {
                self.keep(measure, heavy.clone(), HEAVIEST_SHOWN);
            }
        }
    }
}

/// The largest absolute number a card instance carries: its damage, buffs, cost changes, X, exertion
/// count, overridden stats, counters, Brittle count, play count, tuned numbers and every number in its
/// memory. Turn stamps (`summoned_turn`, `frozen`, Brittle's `since`) are left out: they count turns,
/// which the game's own cap bounds. A cost change and a cost override are read as a price (R5344002):
/// by how far the cost each gives lies from the nearer of zero and a cost the card's own definitions
/// print (`from_a_price`), so a card printed at (9999) and lowered to (3) carries no growth; `state` (the
/// one the card is in) resolves a fused card's definitions.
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

/// R5344002 (issue #5344): the costs `card`'s own definitions print (`query_cost`): its own, and a fused
/// card's every ingredient's (`self_def_ids`).
fn printed_costs(state: Option<&GameState>, card: &CardInstance) -> Vec<i64> {
    std::iter::once(card.def_id.clone())
        .chain(jackioh_engine::catalog::self_def_ids(state, &card.def_id))
        .filter_map(|id| jackioh_engine::catalog::find_def(state, &id))
        .map(|def| i64::from(jackioh_engine::catalog::query_cost(def)))
        .collect()
}

/// R5344002 (issue #5344, fuzz seeds 4168, 17681 and 18240): how far `cost`, a cost a card's cost change
/// or override gives it, lies from the nearer of zero and one of `printed`. FvH #16.1 Travertine Stack
/// prints (9999), the price of a card played only at a lowered price: C+ #31 Fusion Lab keeps it at
/// (9999) by an override as it fuses a card in, and C+ #41 KY's Constant lowers it to (3) by a change of
/// -9996, prices and not growths. On a card printed at (10) or less this is the number less at most 10.
fn from_a_price(printed: &[i64], cost: i64) -> i64 {
    printed
        .iter()
        .map(|price| (cost - price).abs())
        .fold(cost.abs(), i64::min)
}

/// The turn stamps `largest_number` leaves out, by their JSON names, left out of a card record a
/// memory holds as well: S+ #84 Bogos Binted keeps its side's cards on its memory (R3550007), and a
/// Unit frozen forever there carries `FROZEN_FOREVER` (R1848000), a turn, not a growth (issue #3800).
/// So is a launched Starship's `launched`, its launch order (`GameState.next_seq` as it launched,
/// R1852005), which `largest_number` never reads on the live card (issue #4816).
const TURN_STAMP_KEYS: [&str; 4] = ["summonedTurn", "frozen", "since", "launched"];

/// R5344002 (issue #5344, fuzz seed 17681): the costs a memory notes, a card's cost as it stood, left out
/// as well: S #112 Job Application notes its resume's cost now (R1854002), (9997) for a Travertine Stack
/// lowered by 2, a price the measure reads on the card itself (`from_a_price`). R5575001 (issue #5575,
/// fuzz seed 7601 of the handicapped wave): and a `differentCostsInTurn` goal notes the price of each card
/// played this turn (`memory.quest.costs`, R1854002), (9999) for a Travertine Stack played on infinite
/// mana (R3548004). Only the quest memory names a key `costs`.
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

/// One action's weights, in `MEASURES`' order: the events `reduce` returned, the largest number on
/// any instance of `state` (the state it produced) and the instances in it.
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

/// The most of one action's events that fall within one turn: the stretches between its `turnStarted`
/// events. Runaway growth is growth inside a turn; an action that plays turn after turn with nobody
/// asked anything (R3569004) emits each turn's events in it, and no one of those turns is runaway
/// (#4375: seed 2096 played The Enigmata's turns past 10,000 events in one action).
fn most_events_in_a_turn(events: &[GameEvent]) -> usize {
    events
        .split(|event| matches!(event, GameEvent::TurnStarted { .. }))
        .map(<[GameEvent]>::len)
        .max()
        .unwrap_or(0)
}

/// The def id of the card an action is by, read in the state it was chosen in: the instance a
/// play, switch or activation names, or the attacker. Any other action has none.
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

/// The def id of the first instance carrying `value` as its largest number.
fn holder_of_largest(state: &GameState, value: i64) -> String {
    jackioh_engine::every_instance(state)
        .find(|card| largest_number(Some(state), card) == value)
        .map_or_else(|| "no card".to_string(), |card| card.def_id.clone())
}

/// The shared wording of a growth failure: the step, the action and the card that grew, what
/// one measure reached and whose bound it passed. Every arm names its measure (`events`,
/// `largest`, `instances`), so the report says what grew, not just how much.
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

/// The failure message of the first measure past its bound, when one is: a value at the bound passes.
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

/// One Duos action's weights, in `MEASURES`' order: the `duos_reduce` events, the largest number on
/// any instance of either duel afterwards and the instances in both.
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

/// The def id of the card a Duos action is by, read in the state it was chosen in: a `Duel` action
/// delegates to `acting_card` in the seat's own duel; a pass or a concede names none.
pub(crate) fn duos_acting_card(state: &DuosState, seat: DuosSeat, body: &DuosActionBody) -> Option<String> {
    match body {
        DuosActionBody::Duel { body } => acting_card(&state.duels[seat.duel()], body),
        DuosActionBody::Pass { .. } | DuosActionBody::Concede => None,
    }
}

/// The def id of the first instance carrying `value` as its largest number, across both duels.
fn duos_holder_of_largest(state: &DuosState, value: i64) -> String {
    state
        .duels
        .iter()
        .flat_map(|duel| jackioh_engine::every_instance(duel).map(move |card| (duel, card)))
        .find(|(duel, card)| largest_number(Some(duel), card) == value)
        .map_or_else(|| "no card".to_string(), |(_, card)| card.def_id.clone())
}

/// `growth_breach` over the Duos wave: the message of the first measure past its `DUOS_GROWTH_*_BOUND`.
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

/// Probes under the gate, the handicapped wave and `--duos`: every this-many-th state (#1386, #1694);
/// the test sweep probes every state.
pub const PROBE_GATE_STRIDE: usize = 10;

pub(crate) const WRONG_SEAT_PROBE: &str = "wrong-seat";

pub(crate) const REUSED_NONCE_PROBE: &str = "reused-nonce";

pub(crate) const MALFORMED_ANSWER_PROBE: &str = "malformed-answer";

pub(crate) const MALFORMED_ACTION_PROBE: &str = "malformed-action";

pub(crate) const PROMPT_OPEN_PROBE: &str = "prompt-open";

/// The probes' stride: every state in the test sweep, every PROBE_GATE_STRIDE-th otherwise.
pub fn probe_stride() -> usize {
    if is_whole_suite_sweep() {
        1
    } else {
        PROBE_GATE_STRIDE
    }
}

/// What a probe's forged action, or a checkpoint's continuation (#3712), goes through: `reduce`, or in
/// a test a broken or slow one it must catch.
type Reducer = fn(&GameState, &Action) -> ReduceResult;

/// What a probe's `result` did wrong (§9.3, §10.2): with `owed` `None` it owed a refusal with no
/// events, with `Some` its nonce's first answer; either way `state` exactly, the nonce memory that
/// `hash_state` leaves out included. `None` when it held.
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

/// Probes on one state (#1386), never logged: reused nonce, wrong seat (unless answering mulligan, R265),
/// malformed prompt answers (#1574), a non-answer action while a non-mulligan prompt is open (#2829),
/// and malformed actions (#1694), each owed a refusal.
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
    // #2829: while a non-mulligan prompt is open the seat's non-answer action is owed the same
    // refusal (§9.3, R79); the mulligan path stays as it is (R265-R266).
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
    /// The handicapped wave's tier and seat for `seed`; `None` in the gate's. Kept out of
    /// `signature`, so one bug stays one group across the rotation's four slots.
    rotation: Option<(Difficulty, PlayerId)>,
    /// What the seed's game started from (#1503). Kept out of `signature` as the rotation is.
    start: StartKind,
    /// Whether the failing game took the endings channel (#1572).
    endings: bool,
    stage: FailureStage,
    signature: String,
    message: String,
    /// The two decks the seed was dealt, p1's then p2's: a handicapped seat's is longer than
    /// `DECK_SIZE`, so the report cannot split one flat list. Boxed: `Failure` rides in every
    /// `Result<Passed, Failure>`, so it stays under clippy's `result_large_err` threshold.
    decks: Box<(Vec<String>, Vec<String>)>,
    /// The cards `--cards` forced into both decks of this seed (#2387); empty without it.
    forced: Vec<String>,
    /// How many leading deck indices the failing game pinned Radiant (#4161); 0 outside the Radiant
    /// rotation. Kept out of `signature`, like `start`.
    radiant: usize,
    /// An `i32` like `GameState.turn`, with `-1` for a panic before the game began; it and the boxed trace
    /// keep `Failure` under clippy's `result_large_err` threshold.
    turn: i32,
    actions: i64,
    /// The step behind the failure (#5154), printed under `message:`. Kept out of `signature`, like
    /// `start`; boxed like `decks`.
    trace: Option<Box<StepTrace>>,
}

impl Failure {
    fn cards(&self) -> impl Iterator<Item = &String> {
        self.decks.0.iter().chain(&self.decks.1)
    }

    /// The exact optional setup inputs the failing wave drew from this seed and these decks. `start`
    /// and `endings` come from the failure rather than being redrawn, so the text report is record-ready.
    fn start_options(&self) -> CreateGameOptions {
        let drawn = if self.rotation.is_some() {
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

/// The name of the gate's wave or of the handicapped one, in the report's heading and the exit message.
fn wave_name(handicapped: bool) -> &'static str {
    if handicapped {
        "fuzz-handicap"
    } else {
        "M4 fuzz gate"
    }
}

/// The command that plays `seed` of this wave alone, as a stalled seed's report gives it (#3158): its
/// forced cards as the seed's ids, as a failure's `reproduce:` line names them.
fn reproduce_command(seed: u32, handicapped: bool, forcing: &Forcing) -> String {
    let forced = forcing.for_seed(seed);
    format!(
        "cargo jackioh fuzz --from {seed} --seeds 1{}{}{}",
        if handicapped { " --handicap" } else { "" },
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
            // `+` is greedy and gives characters back until `\b` holds.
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

/// One pass, in which a §x.y or Rn reference is kept whole and any other run of digits becomes N.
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

/// A stable bug signature blanking varying values (ids, hashes, numbers) while preserving
/// identifying citations ("§9.3", "R81").
fn signature_of(stage: FailureStage, message: &str) -> String {
    let shape = blank_numbers(&blank_hashes(&blank_instance_ids(&blank_card_ids(
        &blank_quoted(message),
    ))));
    format!("[{}] {}", stage.as_str(), shape.trim())
}

thread_local! {
    /// Where the last panic on this thread was raised (`file:line:column`).
    static PANIC_AT: RefCell<Option<String>> = const { RefCell::new(None) };
}

static PANIC_HOOK: Once = Once::new();

/// Installs, once per process, a panic hook that records where each panic was raised for
/// `origin_of`, then hands the panic to the hook that was there before (which prints it).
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

/// Counts in first-seen order.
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

/// Failure report grouping seeds by bug signature, listing suspects and reproduction info.
fn report(failures: &[Failure], ran: u32, elapsed_ms: f64) -> String {
    let mut groups: IndexMap<String, Vec<&Failure>> = IndexMap::new();
    for failure in failures {
        groups.entry(failure.signature.clone()).or_default().push(failure);
    }
    let mut ordered: Vec<(String, Vec<&Failure>)> = groups.into_iter().collect();
    ordered.sort_by_key(|group| std::cmp::Reverse(group.1.len()));

    let handicapped = failures.first().is_some_and(|failure| failure.rotation.is_some());
    let mut lines: Vec<String> = Vec::new();
    lines.push(format!(
        "{}: {} of {ran} seeds failed ({} distinct failure signature(s), {}s).",
        wave_name(handicapped),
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
            // Issue #5344: a handicapped record pins the seat's handicap whatever the start.
            if first.start != StartKind::Run {
                lines.push(format!("  \"handicaps\": {},", json!(start_options.handicaps)));
            }
            lines.push("  \"handicapped\": true,".to_string());
        }
        lines.push(format!("  \"endings\": {},", first.endings));
        if !first.forced.is_empty() {
            lines.push(format!("  forced: {}", first.forced.join(", ")));
            lines.push(format!(
                "  reproduce: cargo jackioh fuzz --from {} --seeds 1{} --cards {}{}",
                first.seed,
                if handicapped { " --handicap" } else { "" },
                first.forced.join(","),
                if first.radiant > 0 { " --radiant" } else { "" }
            ));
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
        "Reproduce one seed with: cargo jackioh fuzz --from <seed> --seeds 1{}{}{}",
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

/// How many never-played ids the summary's `coverage:` line names before it counts the rest;
/// `--json` lists them all (#2426).
pub const COVERAGE_SHOWN: usize = 20;

/// Adds to `played` the def id of every card `events` show played, set, fired or announced (#2426).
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

/// Adds to `radiant` the def id of every card `events` show resolved on its Radiant face (#3283).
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

/// Which cards a wave's passing games dealt and which either seat played (#2426): a report, never
/// a failure. Played means an event named the card, so a card whose Death or trigger never fired
/// counts as played and the list understates what the games missed.
#[derive(Debug, Default)]
struct Coverage {
    /// Every id dealt into either deck.
    dealt: IndexSet<String>,
    /// Every id `note_played` found, cards no deck held (a token, a copy an effect made) included.
    played: IndexSet<String>,
    /// Every id `note_radiant` found: cards that resolved on their Radiant face (#3283), tokens
    /// and made copies included.
    radiant: IndexSet<String>,
    /// For each id dealt, how many games dealt it into either deck (#3113), once a game however many
    /// copies or decks held it.
    deals: IndexMap<String, u32>,
    /// I18: the attacks the monitor held to their forecast (#4111), so a filter that judges nothing shows.
    forecast_judged: usize,
}

impl Coverage {
    /// One game's coverage: its two decks and the ids its events show played.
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

    /// `self` with the ids its game's events show resolved Radiant (#3283).
    fn with_radiant(self, radiant: IndexSet<String>) -> Coverage {
        Coverage { radiant, ..self }
    }

    /// `self` with the attacks its game's monitor held to their forecast (I18, #4111).
    fn with_forecast_judged(self, forecast_judged: usize) -> Coverage {
        Coverage {
            forecast_judged,
            ..self
        }
    }

    /// Adds another game's coverage; the wave adds them in seed order.
    fn merge(&mut self, other: Coverage) {
        self.dealt.extend(other.dealt);
        self.played.extend(other.played);
        self.radiant.extend(other.radiant);
        for (id, games) in other.deals {
            *self.deals.entry(id).or_insert(0) += games;
        }
        self.forecast_judged += other.forecast_judged;
    }

    /// The pool card dealt in the fewest games and the one dealt in the most, each with its count; a
    /// card no game dealt counts 0, and a tie goes to the smaller id (#3113).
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

    /// The summary's line of how often the pool's cards were dealt: the fewest games and the most,
    /// with the card each (#3113). The daily run's log shows what each card got.
    fn deals_line(&self) -> String {
        let ((least_id, least), (most_id, most)) = self.fewest_and_most();
        format!("  deals per pool card: fewest {least} ({least_id}), most {most} ({most_id})\n")
    }

    /// The summary's line of how many attacks I18 held to their forecast (#4111): 0 says its filter
    /// judged nothing.
    fn forecast_line(&self) -> String {
        format!("  forecast attacks judged: {}\n", self.forecast_judged)
    }

    /// The dealt ids no game played, sorted by id.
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

    /// The dealt ids no game resolved on their Radiant face (#3283), sorted by id.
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

    /// `ids` as a summary line names them: the first `COVERAGE_SHOWN`, then a count of the rest, or
    /// `none`.
    fn shown(ids: &[&str]) -> String {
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

    /// The summary's line: the dealt cards never played, of those dealt, of the pool, then the
    /// first `COVERAGE_SHOWN` never-played ids.
    fn line(&self) -> String {
        let never = self.never_played();
        let shown = Coverage::shown(&never);
        format!(
            "  coverage: {} of {} dealt pool cards never played ({} of {} pool cards dealt): {shown}\n",
            never.len(),
            self.dealt.len(),
            self.dealt.len(),
            FUZZ_POOL.len(),
        )
    }

    /// The summary's second line (#3283): the dealt cards no game resolved on their Radiant face, of
    /// those dealt, then the first `COVERAGE_SHOWN` of them.
    fn radiant_line(&self) -> String {
        let never = self.never_radiant();
        format!(
            "  coverage (Radiant faces): {} of {} dealt pool cards never resolved Radiant: {}\n",
            never.len(),
            self.dealt.len(),
            Coverage::shown(&never),
        )
    }

    /// `--json`'s `coverage`: the pool's size, the ids dealt, the dealt ids played and every
    /// never-played id, sorted; and (#3283) the dealt ids that resolved Radiant and every one that
    /// never did, sorted.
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
    /// The final state's hash (§9.3), for --regress's lines.
    hash: String,
    reason: String,
    actions: usize,
    turn: i32,
    heaviest: Heaviest,
    checkpoint_paused: bool,
    checkpoint_ms: u128,
    start: StartKind,
    coverage: Coverage,
}

/// One seed through the four assertions: never panic, always terminate by hero death or the R2 cap,
/// and fold `(seed, log)` to the same hash; a failure names every card in this seed's decks.
fn fuzz_seed(seed: u32, forcing: &Forcing) -> Result<Passed, Failure> {
    let decks = GameSetup::gate(seed).decks(forcing.for_seed(seed).len());
    forcing.play(seed, decks, |decks| fuzz_deal(seed, decks))
}

/// One game through the four assertions: `seed` names the game's and the policy's streams, `decks` the
/// deal.
fn fuzz_deal(seed: u32, decks: (Vec<String>, Vec<String>)) -> Result<Passed, Failure> {
    fuzz_deal_probed(seed, decks, reduce)
}

/// `fuzz_deal` with the probes' forged actions going through `probe` (#1386).
fn fuzz_deal_probed(seed: u32, decks: (Vec<String>, Vec<String>), probe: Reducer) -> Result<Passed, Failure> {
    run_seed(&GameSetup::gate(seed), decks, probe)
}

/// One seed of the handicapped wave through the same checks as the gate's: its rotation's tier and
/// seat (`handicap_for_seed`), its decks (`GameSetup::decks`), its own streams.
fn fuzz_handicap_seed(seed: u32, forcing: &Forcing) -> Result<Passed, Failure> {
    let decks = GameSetup::handicapped(seed).decks(forcing.for_seed(seed).len());
    forcing.play(seed, decks, |decks| fuzz_handicap_deal(seed, decks, reduce))
}

/// `decks` played as `seed`'s handicapped game, the probes' forged actions going through `probe`.
fn fuzz_handicap_deal(
    seed: u32,
    decks: (Vec<String>, Vec<String>),
    probe: Reducer,
) -> Result<Passed, Failure> {
    run_seed(&GameSetup::handicapped(seed), decks, probe)
}

/// One seed of the Radiant rotation (#4161) through the same checks: a dungeon-fight start with the
/// seed's forced cards (first in each deck) pinned Radiant.
fn fuzz_radiant_seed(seed: u32, forcing: &Forcing) -> Result<Passed, Failure> {
    let pinned = forcing.for_seed(seed).len();
    let decks = GameSetup::radiant(seed, pinned).decks(pinned);
    forcing.play(seed, decks, |decks| {
        fuzz_radiant_deal(seed, pinned, decks, reduce)
    })
}

/// `decks` played as `seed`'s Radiant game with `pinned` indices marked, the probes' forged actions
/// going through `probe`.
fn fuzz_radiant_deal(
    seed: u32,
    pinned: usize,
    decks: (Vec<String>, Vec<String>),
    probe: Reducer,
) -> Result<Passed, Failure> {
    run_seed(&GameSetup::radiant(seed, pinned), decks, probe)
}

/// One game through the four assertions, whichever wave `setup` is of.
fn run_seed(setup: &GameSetup, decks: (Vec<String>, Vec<String>), probe: Reducer) -> Result<Passed, Failure> {
    run_seed_with_options(setup, &setup.create_options(decks), probe)
}

/// `run_seed` from one literal setup shape, shared by live creation, full fold and checkpoint fold.
fn run_seed_with_options(
    setup: &GameSetup,
    options: &CreateGameOptions,
    probe: Reducer,
) -> Result<Passed, Failure> {
    // R1420: the fuzz pool is the whole catalog, every set shipped or not, so this worker thread
    // previews every set for the game, its checks and its replay.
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
        let checkpoint = if setup.recorded {
            check_replay_with_options(options, &run)?;
            check_serial_restart_with_options(setup, options, &run.log, &run.state, &run.paused, reduce)?
        } else {
            check_replay(setup, &run)?;
            check_serial_restart(setup, &run.decks, &run.log, &run.state, &run.paused)?
        };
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
            // A raw panic out of the engine or a card script: the message alone rarely says which file
            // it came from, so carry where it was raised into the report.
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

/// A whole wave's results, in seed order.
struct Wave {
    handicapped: bool,
    from: u32,
    ran: u32,
    failures: Vec<Failure>,
    reasons: IndexMap<String, usize>,
    actions_total: usize,
    actions_max: usize,
    turn_max: i32,
    /// The heaviest actions of the games that passed, one per game (#1254): a failed seed adds nothing.
    heaviest: Heaviest,
    elapsed_ms: f64,
    checkpoint_paused: usize,
    checkpoint_mid: usize,
    checkpoint_max_ms: u128,
    /// How many seeds, passed or failed, started from each kind of start (#1503).
    starts: IndexMap<&'static str, usize>,
    /// How many seeds, passed or failed, took the endings channel (#1572).
    endings: usize,
    forcing: Forcing,
    /// Which cards the passing games dealt and played (#2426): a failed seed adds nothing.
    coverage: Coverage,
}

/// Plays the gate's seeds `from..from + ran`, in parallel, and gathers them back in seed order.
fn play_wave(from: u32, ran: u32, forcing: &Forcing) -> Wave {
    play_seeds(false, from, ran, forcing, |seed| fuzz_seed(seed, forcing))
}

/// Plays the handicapped wave's seeds `from..from + ran` the same way.
fn play_handicap_wave(from: u32, ran: u32, forcing: &Forcing) -> Wave {
    play_seeds(true, from, ran, forcing, |seed| fuzz_handicap_seed(seed, forcing))
}

/// Plays the Radiant rotation's seeds `from..from + ran` the same way (#4161).
fn play_radiant_wave(from: u32, ran: u32, forcing: &Forcing) -> Wave {
    play_seeds(false, from, ran, forcing, |seed| fuzz_radiant_seed(seed, forcing))
}

/// `seed` over `from..from + ran`, in parallel, gathered back in seed order into one wave's numbers.
fn play_seeds(
    handicapped: bool,
    from: u32,
    ran: u32,
    forcing: &Forcing,
    seed: impl Fn(u32) -> Result<Passed, Failure> + Sync + Send,
) -> Wave {
    record_panic_locations();
    register_all();
    let started_at = Instant::now();
    let results: Vec<Result<Passed, Failure>> = crate::seed_watch::watched(
        wave_name(handicapped),
        from,
        ran,
        |at| reproduce_command(at, handicapped, forcing),
        seed,
    );
    let elapsed_ms = started_at.elapsed().as_secs_f64() * MS_PER_SECOND;
    let setup_of = if handicapped {
        GameSetup::handicapped
    } else {
        GameSetup::gate
    };

    let mut wave = Wave {
        handicapped,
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
        forcing: forcing.clone(),
        coverage: Coverage::default(),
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
    /// How many seeds started from each of `START_KINDS`, in that order, none counted as 0 (#1503).
    fn start_counts(&self) -> impl Iterator<Item = (&'static str, usize)> + '_ {
        START_KINDS.into_iter().map(|start| {
            let name = start.as_str();
            (name, self.starts.get(name).copied().unwrap_or(0))
        })
    }

    /// REVIEW B8 asks the fuzz run to REPORT its numbers — seeds, panics, hash mismatches, games
    /// over the cap — and not merely to pass: a green gate with no numbers is not evidence.
    fn summary(&self) -> String {
        let passed = self.ran as usize - self.failures.len();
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
        let (label, full, wave, command) = if self.handicapped {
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
            "[{label}] {}\n  seeds {}..{}: {passed} passed, {} failed\n  {} panic(s), {} over the {}-action bound or stalled, {} replay mismatch(es), {} invariant violation(s), {} past a growth bound, {} failed a probe, {} checkpoint mismatch(es)\n  endings: {}\n  {average} actions/game on average, {} at most; longest game ended on turn {} of {TURN_CAP_PLAYER_TURNS}\n  checkpoints: {} paused, {} mid-game fallback; slowest {}ms of {CHECKPOINT_TIME_BOUND_MS}ms\n  pool: {} deck-legal cards, {} excluded; I6 every {} state(s), I8 every {} state(s), I14 every {} state(s), probes every {} state(s); {}s\n",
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
            hidden_stride(),
            unlisted_stride(),
            listed_stride(),
            probe_stride(),
            round(self.elapsed_ms / MS_PER_SECOND),
        );
        let starts = self
            .start_counts()
            .map(|(start, n)| format!("{start}={n}"))
            .collect::<Vec<_>>()
            .join(" ");
        text.push_str(&format!("  starts: {starts}\n"));
        text.push_str(&format!("  endings channel: {} seed(s)\n", self.endings));
        if let Some(line) = self.forcing.summary_line() {
            text.push_str(&line);
        }
        text.push_str(&self.coverage.line());
        text.push_str(&self.coverage.radiant_line());
        text.push_str(&self.coverage.deals_line());
        text.push_str(&self.coverage.forecast_line());
        text.push_str(&heaviest_lines(&self.heaviest));
        text
    }

    /// `--json`: the wave's failures (the handicapped wave's with their tier and seat, `null` in the
    /// gate's), each seed's start counted (#1503), the forced cards (#2387), the pool coverage
    /// (#2426), each measure's heaviest actions and the growth bounds (#1254).
    fn json(&self) -> Value {
        json!({
            "from": self.from,
            "ran": self.ran,
            "passed": self.ran as usize - self.failures.len(),
            "failures": self.failures.iter().map(|failure| {
                let run = (failure.start == StartKind::Run).then(|| failure.start_options());
                json!({
                    "seed": failure.seed,
                    "tier": failure.rotation.map(|(tier, _)| tier.to_string()),
                    "seat": failure.rotation.map(|(_, seat)| seat.to_string()),
                    "start": failure.start.as_str(),
                    "stage": failure.stage.as_str(),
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
        })
    }
}

/// The summary's lines for each measure's heaviest actions (#1254), with each bound read off
/// `bound_of`: the gate's below, the Duos wave's in `duos_heaviest_lines`.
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

/// The Duos summary's lines for each measure's heaviest actions (#1364): the same shape as the
/// gate's, with the `DUOS_GROWTH_*_BOUND` values.
pub(crate) fn duos_heaviest_lines(heaviest: &Heaviest) -> String {
    heaviest_lines_with(heaviest, Measure::duos_bound)
}

// The regression corpus (#1197)

/// Where the kept failures live: one JSON file per record (`fuzz-corpus/README.md`).
pub const CORPUS_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/fuzz-corpus");

/// One kept fuzz failure: the seed, decks and literal optional setup inputs it was dealt, so a later
/// card in `FUZZ_POOL` or `BOARD_POOL` cannot redraw it as another game.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CorpusRecord {
    /// Names the game's and the policy's streams (`jackioh-fuzz-<seed>`).
    pub seed: u32,
    /// What `cargo jackioh catalog-version` printed on the day it failed.
    pub catalog_version: String,
    /// p1's deck then p2's, as the report's `seed N p1 deck:` / `p2 deck:` lines print them.
    pub decks: (Vec<String>, Vec<String>),
    /// What the failure's game started from. Omitted legacy records replay the plain start.
    #[serde(default)]
    pub start: StartKind,
    /// R433: the seats whose decks were dealt, for a `Dealt` start.
    #[serde(default)]
    pub dealt: Option<Vec<PlayerId>>,
    /// R417, R564: both literal last boards, for a `LastBoards` start.
    #[serde(default)]
    pub last_boards: Option<LastBoardInput>,
    /// R678: both literal Glitch boards, for a `GlitchBoards` start.
    #[serde(default)]
    pub glitch_boards: Option<LastBoardInput>,
    /// R180: both dungeon-fight handicaps, for a `Run` start; for a handicapped record (`handicapped`)
    /// of any other start, the one handicapped seat's.
    #[serde(default)]
    pub handicaps: Option<PerPlayerOpt<Handicap>>,
    /// R2702000: both dungeon-fight decks' marks, for a `Run` start.
    #[serde(default)]
    pub deck_marks: Option<PerPlayerOpt<Vec<DeckMark>>>,
    /// Whether the failure took the endings channel. Omitted legacy records did not.
    #[serde(default)]
    pub endings: bool,
    /// Whether the failure came from the handicapped wave (`--handicap`, R180, issue #5344): the record
    /// replays on that wave's streams (`jackioh-fuzz-handicap-<kind><seed>`) with its pinned `handicaps`,
    /// never the live `AI_DIFFICULTY`. Omitted legacy records are the gate's.
    #[serde(default)]
    pub handicapped: bool,
    /// Which run failed, how, and the issue that fixed or filed it.
    pub found: String,
    /// Which ids left the catalog: a retired record is listed and not replayed, never edited.
    #[serde(default)]
    pub retired: Option<String>,
}

impl CorpusRecord {
    /// The game this record replays as (R1705003): its seed's streams, the handicapped wave's for a
    /// handicapped record, with its own start and endings choice. Only the streams' names come from
    /// the rotation: every input the game is created with comes from `create_options`.
    fn setup(&self) -> GameSetup {
        GameSetup {
            rotation: self.handicapped.then(|| handicap_for_seed(self.seed)),
            start: self.start,
            endings: self.endings,
            recorded: true,
            ..GameSetup::plain(self.seed)
        }
    }

    /// The literal game setup this record pins. No board or dungeon input is redrawn from its seed.
    fn create_options(&self) -> CreateGameOptions {
        CreateGameOptions {
            seed: self.setup().stream(""),
            decks: self.decks.clone(),
            handicaps: self.handicaps.clone(),
            dealt: self.dealt.clone(),
            last_boards: self.last_boards.clone(),
            glitch_boards: self.glitch_boards.clone(),
            deck_marks: self.deck_marks.clone(),
            ..CreateGameOptions::default()
        }
    }
}

/// Engine validation of a record's handicaps, deck sizes and marks. A retired record may name a
/// deck id the live catalog no longer has, so give only those missing ids a non-token stand-in: the
/// lint below still reports them for a live record, while every catalog-independent setup check runs
/// for both live and retired records.
fn validate_record_setup(record: &CorpusRecord) -> Result<(), String> {
    // R1420: validate against the live catalog with every set previewed, the way `fuzz_deal` deals.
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

/// One line per problem with `record`: its shape, then its ids against the live catalog.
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
    ];
    for (name, present) in inputs {
        let by_start = match record.start {
            StartKind::Plain => false,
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
    if record.start == StartKind::Run {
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
        // R1705003: a record found before #1705 holds EARLIER_DECK_SIZE-card decks and replays as made.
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
    match &record.retired {
        Some(why) if why.trim().is_empty() => {
            problems.push("retired is empty: say which ids left the catalog".to_string());
        }
        Some(_) => {}
        None => {
            for &id in &ids {
                if !CATALOG.contains_key(id) {
                    problems.push(format!(
                        "\"{id}\" names no catalog card: mark the record retired, never edit its decks"
                    ));
                }
            }
            for boards in [&record.last_boards, &record.glitch_boards].into_iter().flatten() {
                for entry in boards.0.iter().chain(&boards.1) {
                    if !subsystems::last_boards::rebuildable_from_id(&entry.def_id, &CATALOG) {
                        problems.push(format!(
                            "\"{}\" cannot be rebuilt from the live catalog: mark the record retired, never edit its boards",
                            entry.def_id
                        ));
                    }
                }
            }
        }
    }
    if let Err(problem) = validate_record_setup(record) {
        problems.push(problem);
    }
    problems
}

type NamedRecord = (String, CorpusRecord);

/// A corpus as `read_named_records` reads it: each record led by its file's name, and every problem.
pub(crate) type NamedRecords<T> = (Vec<(String, T)>, Vec<String>);

/// Every `.json` file of `dir`, sorted by name, parsed as a `T` and linted by `lint`; with every problem
/// found, a file that is no `what` included, one line each, led by the file's name. The fuzz corpus's
/// and the perf corpus's reader.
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

/// Every `.json` file of `dir`, sorted by name, parsed; with every problem found, a file that is no
/// record included, one line each, led by the file's name.
fn read_corpus(dir: &Path) -> anyhow::Result<(Vec<NamedRecord>, Vec<String>)> {
    read_named_records(dir, "corpus record", lint_record)
}

/// `record` through the gate's checks with its pinned decks and literal optional start inputs.
fn replay_record(record: &CorpusRecord) -> Result<Passed, Failure> {
    // R1705003: replay as the game it was, dealt the decks of the size it was found with. Its boards,
    // dungeon inputs, handicaps and endings choice come from the record, never the live draw pools.
    run_seed_with_options(&record.setup(), &record.create_options(), reduce)
}

/// What `--regress` found: a line per record that passed or is retired, and every problem.
struct Regress {
    lines: Vec<String>,
    failed: Vec<String>,
}

/// Lints every record of `dir`, then, when all are sound, replays each unretired one in parallel.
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
    let live: Vec<&NamedRecord> = records.iter().filter(|entry| entry.1.retired.is_none()).collect();
    let mut results = live
        .par_iter()
        .map(|entry| replay_record(&entry.1))
        .collect::<Vec<_>>()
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

/// A failing record's line: its message, the failing step's trace when there is one (#5154), then what
/// the record found.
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

/// Every deck-legal card, sorted, as the gate's FUZZ_POOL (its exclusion list is empty): every set,
/// shipped or not (R1420), and no card only a rule makes (R1857001).
static HANDICAP_POOL: LazyLock<Vec<String>> = LazyLock::new(|| {
    let mut pool: Vec<String> = CATALOG
        .iter()
        .filter(|(_, def)| !def.is_token() && !made_by_a_rule(def))
        .map(|(id, _)| id.clone())
        .collect();
    pool.sort();
    pool
});

/// R1420: `HANDICAP_POOL` with the sets that have not shipped left out, for the golden traces.
pub static SHIPPED_HANDICAP_POOL: LazyLock<Vec<String>> = LazyLock::new(|| shipped_only(&HANDICAP_POOL));

#[derive(Clone, Copy, Debug)]
pub struct SeedHandicap {
    pub seat: PlayerId,
    pub tier: Difficulty,
    pub handicap: Handicap,
}

impl SeedHandicap {
    /// The tier and seat, which a failure names.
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

/// One shuffle of the pool: the handicapped seat takes its deckSize cards, the other the next
/// `DECK_SIZE`.
pub(crate) fn handicap_decks_for_seed(
    seed: u32,
    seat: PlayerId,
    handicap: &Handicap,
) -> (Vec<String>, Vec<String>) {
    handicap_decks_for_seed_from(seed, seat, handicap, &HANDICAP_POOL)
}

/// `handicap_decks_for_seed` over another pool: the golden traces deal from `SHIPPED_HANDICAP_POOL`.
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

    mod fuzz_m4_gate {
        use super::*;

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
                // §2.6 L3: no duplicate ids inside a deck, and one shuffle keeps the pair disjoint too.
                let distinct: IndexSet<&String> = p1.iter().chain(p2.iter()).collect();
                assert_eq!(distinct.len(), deck_size * 2);
                for id in p1.iter().chain(p2.iter()) {
                    assert!(FUZZ_POOL.contains(id), "{id}");
                }
            }
            // Different seeds must give different decks, or the "random decks" of the gate are a fiction.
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
            // A fixture held card, dealt first into both decks, so the path runs whatever ships.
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

        /// BUILD M13's foundation gate, "the fuzz tool previews it" (R2194000): the Training Grounds
        /// set ships (#2204), so both pools deal its cards.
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
                forcing: Forcing::default(),
                coverage: Coverage::default(),
            };
            assert!(wave(2500).summary().starts_with("[M4 fuzz] FULL GATE\n"));
            assert!(wave(WAVE_SEEDS).summary().starts_with("[M4 fuzz] FULL GATE\n"));
            assert!(wave(200).summary().starts_with("[M4 fuzz] SHORT WAVE"));
        }

        #[test]
        fn a_handicapped_wave_reports_under_its_own_name_and_command() {
            let wave = |ran| Wave {
                handicapped: true,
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
                forcing: Forcing::default(),
                coverage: Coverage::default(),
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
        #[ignore = "daily: off per-PR CI by owner decision (#4093), no per-PR stand-in"]
        fn plays_the_seeded_games_to_a_result_and_replays_each_to_the_same_hash_short_wave() {
            let ran = wave_size(None);
            let wave = play_wave(first_seed(None), ran, &Forcing::default());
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

        /// A token's id holds letters where a card's holds digits (`core-t-rush`), and the signature blanks
        /// it whole, so two seeds that deal different tokens twice share one signature.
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
        fn r679_a_glitch_that_voids_the_match_is_a_real_ending() {
            register_all();
            // R1420: the fuzz pool holds unshipped sets: its decks are legal only under a preview.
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
            // R1420: the fuzz pool holds unshipped sets: its decks are legal only under a preview.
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
            // One entry per differing top-level key, in key order: the changed generator's card
            // id is named, the missing `card-b` and the extra `card-c` add no second entry, and
            // the equal `opening` is never named.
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
            // Same length, one entry's body changed: the live entry's nonce names it.
            let changed = json!({ "applied": [{"nonce": "n1"}, {"nonce": "n2", "events": [1]}] });
            assert_eq!(
                state_diff(&live, &changed),
                ["applied differs (first at n2)".to_string()]
            );
            // No nonce to name: the index names it.
            let anonymous = json!({ "applied": [1, 2] });
            let anonymous_changed = json!({ "applied": [1, 3] });
            assert_eq!(
                state_diff(&anonymous, &anonymous_changed),
                ["applied differs (first at #1)".to_string()]
            );
            // The other log is a strict prefix of the live one: the first missing index.
            let prefix = json!({ "applied": [{"nonce": "n1"}] });
            assert_eq!(
                state_diff(&live, &prefix),
                ["applied differs (first at #1)".to_string()]
            );
            // A shape that is not an array on both sides names no entry.
            let not_a_log = json!({ "applied": {"nonce": "n1"} });
            assert_eq!(state_diff(&live, &not_a_log), ["applied differs".to_string()]);
        }
    }

    mod fuzz_serial_restart {
        use std::cell::Cell;

        use super::*;

        #[test]
        fn checkpoint_step_prefers_a_paused_step_and_is_deterministic() {
            let stream = "jackioh-fuzz-checkpoint-1";
            let paused = vec![3, 7, 11];
            // The same seed draws the same step twice, and a non-empty paused list always wins
            // over the mid-game fallback.
            let first = checkpoint_step(stream, &paused, 20);
            assert_eq!(first, checkpoint_step(stream, &paused, 20));
            assert!(first.1, "{first:?}");
            assert!(paused.contains(&first.0), "{first:?}");
            // No paused state: the fallback halves the game, and the empty game checkpoints setup.
            assert_eq!(checkpoint_step(stream, &[], 20), (10, false));
            assert_eq!(checkpoint_step(stream, &[], 21), (10, false));
            assert_eq!(checkpoint_step(stream, &[], 0), (0, false));
        }

        /// A planted lossy restore: the JSON round trip, then one hero health point added.
        fn lossy(state: &GameState) -> Result<GameState, String> {
            let mut restored = round_trip(state)?;
            restored.players[PlayerId::P1].hero.health += 1;
            Ok(restored)
        }

        /// Seed 1's game, played and checked as the gate plays it (under the caller's preview).
        fn seed_one() -> GameRun {
            play_game(&GameSetup::gate(1), decks_for_seed(1), reduce)
                .unwrap_or_else(|failure| panic!("{}", failure.message))
        }

        /// Seed 1's checkpoint over `log` against `live`, as `fuzz_deal` checks it.
        fn seed_one_checkpoint(
            run: &GameRun,
            log: &[Action],
            live: &GameState,
        ) -> Result<CheckpointReport, FuzzFailure> {
            check_serial_restart(&GameSetup::gate(1), &run.decks, log, live, &run.paused)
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

        /// A planted lossy restore: the JSON round trip, then the Created cards' record dropped.
        /// `hash_state` skips `generators` by design, so the hash cannot see the loss.
        fn lossy_without_generators(state: &GameState) -> Result<GameState, String> {
            let mut restored = round_trip(state)?;
            restored.generators.clear();
            Ok(restored)
        }

        /// A planted lossy restore: the JSON round trip, then the applied-action record emptied.
        /// `hash_state` skips `applied` by design, so the hash cannot see the loss.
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
            let Err(failure) = check_replay(&GameSetup::gate(1), &run) else {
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
            let Err(failure) = check_replay(&GameSetup::gate(1), &run) else {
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
            // A fresh nonce: a repeated one is answered as before, never refused (§9.3).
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

        /// How long the planted continuation sleeps before its first action: far over seed 1's round
        /// trip, so a clock that still counted the continuation would report at least this much.
        const PLANTED_CONTINUATION_MS: u64 = 300;

        thread_local! {
            /// Whether the planted continuation has slept yet on this thread.
            static PLANTED_SLEPT: Cell<bool> = const { Cell::new(false) };
        }

        /// `reduce`, after sleeping `PLANTED_CONTINUATION_MS` before the first action on this thread.
        fn slow_continuation(state: &GameState, action: &Action) -> ReduceResult {
            if !PLANTED_SLEPT.with(|slept| slept.replace(true)) {
                std::thread::sleep(std::time::Duration::from_millis(PLANTED_CONTINUATION_MS));
            }
            reduce(state, action)
        }

        /// #3712: the bound times the restart, the round trip and its hashes, never the continuation's
        /// own `reduce`: one planted slow still passes, and the report carries the round trip's cost.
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

    mod fuzz_growth_stage {
        use super::*;
        use jackioh_engine::config::FROZEN_FOREVER;
        use jackioh_engine::effects::SIDE_SNAPSHOT_KEY;
        use jackioh_engine::testkit::{
            CardScripts, GameEventType, Script, TriggerDef, clear_overrides, effects, json_as,
            register_catalog_as, register_scripts,
        };
        use jackioh_engine::{CardDef, Effect, Tuning};

        /// A fixture Unit that Buffs itself at the start of every turn, University's mistake before
        /// R884000.
        const GROWER: &str = "fuzz-grower";
        /// Each trigger adds this many times the Buffs it already holds, so they run 9, 90, 900, 9,000.
        const GROWER_FACTOR: i32 = 9;
        /// Seeds the planted test tries; the grower is dealt into both decks of each.
        const PLANTED_SEEDS: u32 = 20;

        /// Puts the grower in this thread's catalog and scripts; `clear_overrides` takes it out.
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

        /// Puts a Unit `id` that can't attack and runs `trigger` in this thread's catalog and scripts.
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

        /// `seed`'s deal with the grower first in both decks.
        fn planted_decks(seed: u32) -> (Vec<String>, Vec<String>) {
            let (mut p1, mut p2) = decks_for_seed(seed);
            p1[0] = GROWER.to_string();
            p2[0] = GROWER.to_string();
            (p1, p2)
        }

        #[test]
        fn a_planted_card_that_buffs_itself_each_turn_fails_in_the_growth_stage_naming_seed_and_step() {
            install_grower();
            // The overrides are this thread's, so the seeds run here and not under rayon.
            let failure = (1..=PLANTED_SEEDS)
                .find_map(|seed| fuzz_deal(seed, planted_decks(seed)).err())
                .expect("a card that grows without end must fail one of the planted seeds");
            clear_overrides();
            // The growth stage, so no settle cap or arithmetic overflow panicked first.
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
            // #5154: the step behind it is printed under `message:`, capped, and kept out of the signature.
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

        /// The planted Unit that writes P1's mana below nothing each turn (I17).
        const DRAINER: &str = "fuzz-drainer";

        #[test]
        fn a_planted_step_that_breaks_an_invariant_prints_its_events_in_the_trace() {
            // The engine's mana verbs floor at 0, so the fixture writes below it directly.
            let drain = TriggerDef::new("fuzz-drainer-drain", &[GameEventType::TurnStarted], |_, _| {
                vec![Effect::new("fuzz-drain", |ctx| {
                    ctx.sink.state.players[PlayerId::P1].mana.current = -1;
                })]
            });
            install_planted(
                DRAINER,
                "Can't attack\nAt the start of each turn: drain mana.",
                drain,
            );
            let failure = (1..=PLANTED_SEEDS)
                .find_map(|seed| {
                    let (mut p1, mut p2) = decks_for_seed(seed);
                    p1[0] = DRAINER.to_string();
                    p2[0] = DRAINER.to_string();
                    fuzz_deal(seed, (p1, p2)).err()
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

        /// `seed`'s handicapped deal with the grower first in both decks.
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
            // The overrides are this thread's, so the seeds run here and not under rayon. The first seed
            // whose failure names the grower: a seed may fuse it into another card before it grows, whose
            // fused definition goes by its hash, and which seeds do moves with every card joining a pool
            // (#848).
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
            // Issue #3800: a card record on a memory (R3550007's side snapshot) counts no turn stamp.
            card.memory.insert(
                SIDE_SNAPSHOT_KEY.to_string(),
                json!({ "turn": 12, "side": { "units": [[{ "frozen": FROZEN_FOREVER, "summonedTurn": 9,
                    "brittle": [{ "count": 2, "since": 11 }], "buffs": { "attack": 1, "health": 30 } }]] } }),
            );
            assert_eq!(largest_number(None, card), 30);
            // Issue #4816: nor a launched Starship's launch order there (R1852005).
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

        /// R5344002 (issue #5344, fuzz seeds 4168, 17681 and 18240): a cost number is read by how far the
        /// cost it gives lies from the nearer of zero and a cost the card's own definitions print. C+ #31
        /// Fusion Lab keeps a fused FvH #16.1 Travertine Stack at its printed (9999) by an override, C+
        /// #41 KY's Constant lowers one to (3) by a change of -9996, and S #112 Job Application notes a
        /// resume's cost: none is a growth. The same numbers on a card that prints no such cost still are.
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

        /// R5575001 (issue #5575, fuzz seed 7601 of the handicapped wave): S #112 Job Application's
        /// Interview goal "Play 2 cards of different costs in one turn" notes each play's price in its
        /// quest memory (R1854002), (9999) for a FvH #16.1 Travertine Stack played on infinite mana
        /// (R3548004): a price, not a growth. The same number as the quest's progress still is one.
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
            // #4375, R3569004: The Enigmata's turns play themselves inside one action; each turn's
            // events are weighed alone, and one turn past the bound still fails.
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
            };
            let mut heaviest = Heaviest::default();
            for (seed, value) in [(1, 10), (2, 50), (3, 30), (4, 50), (5, 20), (6, 40), (7, 5)] {
                heaviest.keep(Measure::Events, heavy(seed, value), HEAVIEST_SHOWN);
            }
            let seeds: Vec<u32> = heaviest.list(Measure::Events).iter().map(|h| h.seed).collect();
            assert_eq!(seeds, vec![2, 4, 6, 3, 5]);

            let wave = Wave {
                handicapped: false,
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
                forcing: Forcing::default(),
                coverage: Coverage::default(),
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
                json!({ "seed": 2, "step": 3, "action": "play", "card": "core-001", "value": 50 })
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
        use super::*;
        use jackioh_engine::testkit::{
            ANSWERED_MULLIGAN_ACTION, I14_NONCE, PROMPT_OPEN_END_TURN_ACTION, PROMPT_OPEN_PLAY_ACTION,
            UNDEALT_KEEP_ACTION,
        };

        /// A reducer that ignores who sent a probe's forged action and answers for the seat the game waits on.
        /// Any other action (I14's listed ones, each sent as its own seat) reduces as sent.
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

        /// A reducer that forgets every nonce it has applied.
        fn forgetful(state: &GameState, action: &Action) -> ReduceResult {
            let mut fresh = state.clone();
            fresh.applied.clear();
            reduce(&fresh, action)
        }

        /// `probe` fails `seed` in the probe stage, naming the probe called `name` and its step.
        fn assert_caught(seed: u32, probe: Reducer, name: &str) {
            register_all();
            let Some(failure) = fuzz_deal_probed(seed, decks_for_seed(seed), probe).err() else {
                panic!("a reducer that breaks the {name} probe must fail seed {seed}");
            };
            assert_eq!(failure.stage, FailureStage::Probe, "{}", failure.message);
            assert!(
                failure
                    .message
                    .starts_with(&format!("{name} probe after step {}:", failure.actions)),
                "{}",
                failure.message
            );
            let text = report(std::slice::from_ref(&failure), 1, 0.0);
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

        /// A reducer that takes any answer from the prompt's holder as the prompt's first listed answer.
        fn lenient(state: &GameState, action: &Action) -> ReduceResult {
            if let (ActionBody::Answer { .. }, Some(pending)) = (&action.body, &state.pending)
                && pending.player_id == action.player_id
                && let Some(first) = jackioh_engine::prompt_answers(pending).into_iter().next()
            {
                return reduce(state, &Action::new(first, action.player_id, action.nonce.clone()));
            }
            reduce(state, action)
        }

        /// A reducer that refuses the concede I14 sends: every listing holds one, so the planted refusal is
        /// reached whatever the game's deal is.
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

        /// A reducer that takes any play its seat is not listed as the seat's first listed play.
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
            let cases: [(u32, Reducer, &str); 4] = [
                (1, seatless, WRONG_SEAT_PROBE),
                (1, forgetful, REUSED_NONCE_PROBE),
                // Seed 1's game opens no prompt under #1705's 25-card decks; seed 2's does.
                (2, lenient, MALFORMED_ANSWER_PROBE),
                (1, forgiving, MALFORMED_ACTION_PROBE),
            ];
            for (seed, probe, name) in cases {
                assert_caught(seed, probe, name);
            }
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
            // #5154: the branch's action is printed, and a replay prints the same bytes.
            assert!(text.contains("  trace: I14 branch after step "), "{text}");
            assert!(text.contains("\"type\":\"concede\""), "{text}");
            assert!(text.contains(&format!("\"nonce\":\"{I14_NONCE}\"")), "{text}");
            let Some(again) = fuzz_deal_probed(1, decks_for_seed(1), refuses_the_listed_concede).err() else {
                panic!("the same seed fails the same way");
            };
            assert_eq!(report(std::slice::from_ref(&again), 1, 0.0), text);
        }

        /// A reducer that accepts one listed action (I14) but returns a state with a Unit token in a
        /// graveyard (#4057): the played game stays clean, but the branch check catches it.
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
            // #5154: the branch's action and the events it emitted are printed.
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

        /// A reducer that accepts one listed action (I14) but leaves work owed with no prompt open (I7)
        /// on the branch only (#4057): the played action stays clean, which proves the finding comes
        /// from the branch.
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

        #[test]
        fn a_reducer_that_leaves_work_owed_on_a_branch_fails_the_seed_in_the_invariant_stage() {
            register_all();
            let Some(failure) = fuzz_deal_probed(1, decks_for_seed(1), leaves_branch_work_owed).err() else {
                panic!("a reducer that leaves work owed on a branch must fail seed 1 (I14, #4057)");
            };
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
                failure.message.contains("seed jackioh-fuzz-1"),
                "{}",
                failure.message
            );
            let text = report(std::slice::from_ref(&failure), 1, 0.0);
            assert!(text.contains("example: seed 1 ("), "{text}");
            assert!(text.contains("[invariant]"), "{text}");
        }

        /// A reducer that accepts the prompt-open probe's forged actions, which the real game
        /// refuses (§9.3, R79): a `Play` or `EndTurn` sent while a non-mulligan prompt is open.
        fn takes_prompt_open_plays(state: &GameState, action: &Action) -> ReduceResult {
            if state
                .pending
                .as_ref()
                .is_some_and(|pending| pending.kind != jackioh_engine::PromptKind::Mulligan)
                && matches!(action.body, ActionBody::Play { .. } | ActionBody::EndTurn)
                && action.nonce.starts_with("fuzz-probe-")
            {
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
            // Seed 2's game opens a prompt, as the malformed-answer test above relies on.
            assert_caught(2, takes_prompt_open_plays, PROMPT_OPEN_PROBE);
        }

        #[test]
        fn a_play_or_end_turn_sent_while_a_prompt_is_open_is_refused_with_the_state_kept() {
            register_all();
            let _preview = preview_every_set();
            // Drive real games to an open non-mulligan prompt, tracking the last logged action.
            let mut found = None;
            for seed in 2..=20 {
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

            // The helper forges a play naming a held card when the holder holds one, else end turn.
            let (variant, seat, _) =
                prompt_blocked_action(&state, player).expect("a non-mulligan prompt is open");
            assert_eq!(seat, holder);
            if state.players[holder].hand.is_empty() {
                assert_eq!(variant, PROMPT_OPEN_END_TURN_ACTION);
            } else {
                assert_eq!(variant, PROMPT_OPEN_PLAY_ACTION);
            }

            // Both bodies are refused with no events and a byte-identical state, prompt or no card.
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

            // And the real engine passes the extended gate at that step.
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

            // 1. Before anyone has answered, a keep the seat was not dealt is the only variant.
            assert_eq!(names(&state, PlayerId::P1), [(UNDEALT_KEEP_ACTION, PlayerId::P1)]);

            // 2. Once P1 has answered, P2's list adds P1's second answer.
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

            // 3. Every one is refused, with no events and the state kept.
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
            // Seed 1 is Hard on p1, whose deck is longer than the other seat's.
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

            // The rotation is not in the signature: the same bug on another tier and seat is one group.
            let other = Failure {
                seed: 2,
                rotation: Some(handicap_for_seed(2).who()),
                ..failure.clone()
            };
            let both = report(&[failure, other], 2, 0.0);
            assert!(both.contains("(1 distinct failure signature(s)"), "{both}");
            assert!(both.contains("seeds: 1, 2"), "{both}");

            // The gate's failure has no tier or seat to name.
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

            // 1. The mulligans are open, so End turn is refused with the state kept.
            let refused = act(&state, ActionBody::EndTurn, PlayerId::P1, "probe-test-1");
            assert!(refused.error.is_some());
            assert_eq!(judge_probe(&state, &refused, None), None);

            // 2. A nonce answers with its first action's events whatever came under it the second time.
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

            // 3. An action that is accepted where a refusal was owed moves the state.
            let accepted = act(&state, ActionBody::Concede, PlayerId::P1, "probe-test-3");
            let wrong = judge_probe(&state, &accepted, None).expect("an accepted concede is no refusal");
            assert!(wrong.contains("was accepted"), "{wrong}");
            assert!(wrong.contains("moved the state"), "{wrong}");

            // 4. A refusal that remembered its nonce hashes as the state it refused, yet is not it.
            let mut remembered = refused.clone();
            remembered.state.applied = kept.state.applied.clone();
            assert_eq!(hash_state(&remembered.state), hash_state(&state));
            let wrong = judge_probe(&state, &remembered, None).expect("a moved nonce memory is no refusal");
            assert!(wrong.contains("moved the state"), "{wrong}");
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
            // The offending event is in the trace.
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
                ..play_handicap_wave(1, 1, &Forcing::default())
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
                ..play_handicap_wave(1, 1, &Forcing::default())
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

        /// A record that lints clean: seed `seed`'s deal from the live pool.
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
                endings: false,
                handicapped: false,
                found: "a test's record".to_string(),
                retired: None,
            }
        }

        /// A sound pinned dungeon-fight start, including its run-sized decks and literal inputs.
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

        /// Issue #5344: the record a handicapped-wave failure of `seed` prints, with its live deal.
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

        /// The first seed of 1..=SEARCHED whose handicapped game draws `start`.
        fn first_handicapped_seed_drawing(start: StartKind) -> u32 {
            const SEARCHED: u32 = 200;
            (1..=SEARCHED)
                .find(|seed| GameSetup::handicapped(*seed).start == start)
                .unwrap_or_else(|| panic!("no handicapped seed of 1..={SEARCHED} draws {}", start.as_str()))
        }

        #[test]
        fn a_handicapped_record_replays_the_handicapped_wave_s_own_game() {
            register_all();
            let seed = first_handicapped_seed_drawing(StartKind::Plain);
            let record = sound_handicapped(seed);
            assert_eq!(lint_record(&record), Vec::<String>::new());
            assert_eq!(
                lint_record(&sound_handicapped(first_handicapped_seed_drawing(StartKind::Run))),
                Vec::<String>::new()
            );

            // What the failure's report prints is the record.
            let rotation = handicap_for_seed(seed);
            let failure = Failure {
                seed,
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

            // It replays the wave's game, not the gate's game of the same decks.
            let replayed = replay_record(&record).unwrap_or_else(|failure| panic!("{}", failure.message));
            let live = fuzz_handicap_seed(seed, &Forcing::default())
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
                        decks: decks_for_seed(seed),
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
        fn a_record_replays_its_pinned_decks_whatever_cards_join_the_live_pool() {
            register_all();
            // The pool before its last cards landed: the grown pool redeals seed 1.
            const EXTRA_CARDS: usize = 3;
            let before = FUZZ_POOL[..FUZZ_POOL.len() - EXTRA_CARDS].to_vec();
            let record = CorpusRecord {
                decks: decks_for_seed_from(1, &before),
                ..sound(1)
            };
            assert_eq!(lint_record(&record), Vec::<String>::new());
            assert_ne!(decks_for_seed(1), record.decks);
            let replay = || replay_record(&record).unwrap_or_else(|failure| panic!("{}", failure.message));
            let first = replay();
            assert_eq!(first.hash, replay().hash);
            let live =
                fuzz_seed(1, &Forcing::default()).unwrap_or_else(|failure| panic!("{}", failure.message));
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
            // A retired record keeps its unknown ids: it is listed, not linted for them.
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
        #[ignore = "daily: off per-PR CI by owner decision (#4093), no per-PR stand-in"]
        fn the_checked_in_corpus_lints_clean_and_every_record_replays() {
            let regress = regress(Path::new(CORPUS_DIR)).unwrap_or_else(|error| panic!("{error:#}"));
            assert_eq!(
                regress.failed,
                Vec::<String>::new(),
                "{}",
                regress.failed.join("\n")
            );
            assert!(!regress.lines.is_empty());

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
            let replayed = replay_record(seed_8).unwrap_or_else(|failure| panic!("{}", failure.message));
            assert_eq!(replayed.start, StartKind::Dealt);
            let mut p1_only = seed_8.clone();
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
        fn a_corpus_record_uses_its_pinned_endings_channel_flag() {
            register_all();
            let (records, problems) =
                read_corpus(Path::new(CORPUS_DIR)).unwrap_or_else(|error| panic!("{error:#}"));
            assert_eq!(problems, Vec::<String>::new(), "{}", problems.join("\n"));
            let record = records
                .iter()
                .find(|(_, record)| record.seed == 3760)
                .map(|(_, record)| record)
                .expect("the checked-in corpus keeps seed 3760");
            let with = replay_record(record).unwrap_or_else(|failure| panic!("{}", failure.message));
            let mut without_record = record.clone();
            without_record.endings = false;
            let without =
                replay_record(&without_record).unwrap_or_else(|failure| panic!("{}", failure.message));
            // No assertion on the terminal reason: whether this seed's channel game ends
            // through the channel is chance (ENDINGS_END_CHANCE per step), so any
            // game-altering card, engine or policy change can flip it; the second
            // half was vacuous besides (check_termination already refuses those
            // reasons without the channel). The hash comparison below is the
            // property of the change: it proves replay_record uses record.endings.
            assert_ne!(with.hash, without.hash, "replay_record ignored record.endings");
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
        #[ignore = "daily: off per-PR CI by owner decision (#4093), no per-PR stand-in"]
        fn r180_seeds_with_one_seat_on_medium_or_hard_no_throw_a_real_ending_and_a_replay_that_matches() {
            let from = first_seed(None);
            let size = wave_size(None);
            let wave = play_handicap_wave(from, size, &Forcing::default());
            print!("{}", wave.summary());
            let detail = if wave.failures.is_empty() {
                String::new()
            } else {
                report(&wave.failures, size, wave.elapsed_ms)
            };
            assert_eq!(wave.failures.len(), 0, "{detail}");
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
            // #2426: the handicapped wave reports its coverage as the gate does.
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
            // The daily run's handicapped seed that a Glitch voided at 96b68c9 (#1055).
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
                    StartKind::Run => (false, false, false),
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
        #[ignore = "daily: off per-PR CI by owner decision (#4093), no per-PR stand-in"]
        fn a_game_from_each_start_plays_monitor_clean_and_folds_back_to_its_live_hash() {
            register_all();
            let plain = {
                let _preview = preview_every_set();
                hash_state(&create_game(
                    &GameSetup::plain(1).create_options(decks_for_seed(1)),
                ))
            };
            for start in DRAWN_STARTS {
                let setup = GameSetup {
                    start,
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
                let _preview = preview_every_set();
                let created = create_game(&setup.create_options(decks_for_seed(1)));
                assert_ne!(hash_state(&created), plain, "{} changes nothing", start.as_str());
            }
        }

        #[test]
        #[ignore = "daily: off per-PR CI by owner decision (#4093), no per-PR stand-in"]
        fn a_planted_portal_to_the_past_is_cast_from_a_manufactured_last_board_and_the_game_folds_back() {
            register_all();
            let _preview = preview_every_set();
            let setup = |seed| GameSetup {
                start: StartKind::LastBoards,
                ..GameSetup::plain(seed)
            };
            // A deck takes no duplicate card, so p1's first card gives way only when it is not Portal.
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
                let wave = play_wave(seed, 1, &Forcing::default());
                assert!(wave.failures.is_empty(), "{}", report(&wave.failures, 1, 0.0));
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
                forcing: Forcing::default(),
                coverage: Coverage::default(),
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
            ] {
                let failure = failure(start, endings);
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
            assert_eq!(
                replayed.hash,
                replay_record(&record)
                    .unwrap_or_else(|failure| panic!("{}", failure.message))
                    .hash
            );
            let mut other = record.clone();
            other.last_boards = Some((pinned.1, pinned.0));
            assert_eq!(lint_record(&other), Vec::<String>::new());
            let other = replay_record(&other).unwrap_or_else(|failure| panic!("{}", failure.message));
            assert_ne!(
                replayed.hash, other.hash,
                "replay_record ignored the literal pinned last boards"
            );
        }
    }

    /// #3283: the dungeon-fight start `StartKind::Run`.
    mod fuzz_run_starts {
        use super::*;
        use jackioh_engine::testkit::json_as;

        /// The seeds CI's `cargo jackioh fuzz --seeds 200` plays.
        const CI_SEEDS: u32 = 200;

        /// A wave's `GameSetup` for a seed.
        type SetupOf = fn(u32) -> GameSetup;
        /// One seed of a wave through the gate's checks (`fuzz_seed`, `fuzz_handicap_seed`).
        type PlaySeed = fn(u32, &Forcing) -> Result<Passed, Failure>;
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

        /// The first Run seed of a wave, and `fuzz_seed` or `fuzz_handicap_seed` to play it.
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
            // Pinned: the draws of `run-start-` and `start-` for the first twenty seeds. A seed that is
            // not `run` keeps the start the `start-` stream alone gave it before #3283.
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
                    assert_eq!(decks, before, "{wave} seed {seed}");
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
        #[ignore = "daily: off per-PR CI by owner decision (#4093), no per-PR stand-in"]
        fn a_run_start_game_plays_monitor_clean_and_folds_back_to_its_live_hash() {
            register_all();
            let waves: [(SetupOf, PlaySeed); 2] = [
                (GameSetup::gate, fuzz_seed),
                (GameSetup::handicapped, fuzz_handicap_seed),
            ];
            for (setup_of, play) in waves {
                let seed = first_run_seed(setup_of);
                let first = passed(play(seed, &Forcing::default()));
                let again = passed(play(seed, &Forcing::default()));
                assert_eq!(first.start, StartKind::Run, "seed {seed}");
                assert_eq!(
                    first.hash, again.hash,
                    "seed {seed}: the start is not the same on every run"
                );
                // The same seed from the plain start, over the wave's own decks.
                let plain_setup = GameSetup {
                    start: StartKind::Plain,
                    ..setup_of(seed)
                };
                let plain = passed(run_seed(&plain_setup, plain_setup.decks(0), reduce));
                assert_ne!(first.hash, plain.hash, "seed {seed}");
            }
        }

        #[test]
        #[ignore = "daily: off per-PR CI by owner decision (#4093), no per-PR stand-in"]
        fn a_run_seed_played_alone_is_counted_as_run_in_the_summary_and_the_json() {
            register_all();
            let waves: [(SetupOf, PlayWave); 2] = [
                (GameSetup::gate, play_wave),
                (GameSetup::handicapped, play_handicap_wave),
            ];
            for (setup_of, play) in waves {
                let seed = first_run_seed(setup_of);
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
                forcing: Forcing::default(),
                coverage: Coverage::default(),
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

        /// The seeds the channel tests search: wide enough that a card joining the pool cannot leave
        /// a kind of action out of the games they play.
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

        /// A fixture Unit whose owner's opponent's emotes reach the board (Radiant M#71's flag), the
        /// only card that makes an emote legal (R1127).
        pub(crate) const LISTENER: &str = "fuzz-listener";

        /// `failure` as a panic that names its seed and stage, the report's own order.
        fn fail(seed: u32, failure: FuzzFailure) -> ! {
            panic!("seed {seed}: [{}] {}", failure.stage.as_str(), failure.message)
        }

        /// `setup`'s game played and held to termination, replay and the serialized restart, a
        /// failure of any panicking with its seed and stage.
        fn checked_run(setup: &GameSetup, decks: (Vec<String>, Vec<String>)) -> GameRun {
            let seed = setup.seed;
            let run = play_game(setup, decks, reduce).unwrap_or_else(|failure| fail(seed, failure));
            check_termination(setup, &run).unwrap_or_else(|failure| fail(seed, failure));
            check_replay(setup, &run).unwrap_or_else(|failure| fail(seed, failure));
            check_serial_restart(setup, &run.decks, &run.log, &run.state, &run.paused)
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
        #[ignore = "daily: off per-PR CI by owner decision (#4093), no per-PR stand-in"]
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
        #[ignore = "daily: off per-PR CI by owner decision (#4093), no per-PR stand-in"]
        fn a_planted_listener_s_opponent_emotes_through_the_channel_and_the_game_folds_back() {
            install_listener();
            let _preview = preview_every_set();
            // The overrides are this thread's, so the seeds run here and not under rayon.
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

        /// R1843001: the Brains (Stinkyscape #18) vote by their own start-of-turn hooks, so a policy
        /// game reaches both vote endings with no channel.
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

        /// The deck holds every forced id at `size` cards, and passes the checks a dealt deck does:
        /// the size and no id twice (`validate_deck`).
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

        /// #3158: a stalled seed's command plays that seed of its wave alone, its forced cards as the
        /// seed's ids (a token's carrier, a set's slice), as a failure's `reproduce:` line has them.
        #[test]
        fn a_stalled_seeds_command_names_its_wave_and_forced_cards() {
            assert_eq!(
                reproduce_command(12, false, &Forcing::default()),
                "cargo jackioh fuzz --from 12 --seeds 1"
            );
            assert_eq!(
                reproduce_command(12, true, &Forcing::default()),
                "cargo jackioh fuzz --from 12 --seeds 1 --handicap"
            );
            let _preview = preview_every_set();
            let token = forcing_of(&["core-t-felinor"]).unwrap();
            assert_eq!(
                reproduce_command(12, true, &token),
                "cargo jackioh fuzz --from 12 --seeds 1 --handicap --cards classic-032"
            );
            let set = forcing_of(&["Training Grounds"]).unwrap();
            assert_eq!(
                reproduce_command(12, false, &set),
                format!(
                    "cargo jackioh fuzz --from 12 --seeds 1 --cards {}",
                    set.for_seed(12).join(",")
                )
            );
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

        /// #4369: `--cards` forces into Duos seeds too, while `--radiant` still refuses them.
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

    /// #3113: the pull request's gate also plays the cards its change touches.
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
                cards: Vec::new(),
                radiant: false,
                regress: false,
                json: false,
                daily: None,
                minutes: None,
            }
        }

        /// #3113: after `rotation_seeds` seeds the windows have dealt every one of `count` cards the same
        /// number of times, and at least the asked number, for counts that divide by the window and counts
        /// that do not.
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

        /// #3113: what a deck can hold is forced, a token through its carrier, once; an id the catalog
        /// lacks is passed over.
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

        /// #6150: each changed id left out is kept with its reason, sorted, once.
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

        /// #6150: ordinary cards print no passed-over line; a rule-made card prints it and plays no wave.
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

        /// #6150: a card the pool cannot deal is passed over as outside it.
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

        /// #4369: the changed-Duos rotation deals each card `CHANGED_DUOS_DEALS_PER_CARD` times in
        /// at most `CHANGED_DUOS_MAX_SEEDS` seeds, a smaller wave than the 1v1 one.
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

        /// #3113: a changed card is in both decks of every seed of its wave, and the summary counts the
        /// games that dealt each pool card.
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

        /// #4161: a Radiant game is a dungeon fight whose forced cards, first in both decks, are marked
        /// Radiant; pinning none leaves the marks the run start drew.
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

        /// How many windows of `CHANGED_RADIANT_DEALS_PER_CARD` seeds the Radiant rotation's test tries
        /// for one whose plain games never resolve core-090 Radiant by chance.
        const PLAIN_WINDOWS: u32 = 8;

        /// #4161: the Radiant rotation plays the changed card Radiant-resolved, which its plain wave over
        /// the same seeds does not. The seeds are the first window where core-090 resolves Radiant by
        /// chance in no plain game, since which games do moves with every card joining a pool (#848).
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

        /// #4161: the rotation stays within its caps, which sit at or under the changed wave's.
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

        /// #4161: a failing Radiant seed's report has a `reproduce:` line with `--radiant`, its marks pin
        /// the card, and `--cards ... --radiant` replays the identical game.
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

        /// #4161: `--radiant` replays one seed, needs `--cards`, excludes the other waves, and changes
        /// nothing in a run without it.
        #[test]
        fn the_radiant_flag_replays_one_seed_and_stays_out_of_the_other_runs() {
            assert!(!plays_changed(&Args {
                radiant: true,
                cards: ids(&["core-090"]),
                ..args()
            }));
            let forcing = Forcing::from_changed(&ids(&["core-090"]));
            assert!(reproduce_command(3, false, &forcing).ends_with("--cards core-090"));
            assert!(
                reproduce_command(3, false, &forcing.pinned_radiant())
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

        /// #4161: no deckable changed card forces nothing, so the rotation plays no seed.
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

        /// #3113: only the bare gate plays the changed cards.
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

        /// #3113: a change with no card, or a base that cannot be read, plays and prints nothing extra;
        /// the long id list is cut.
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

    /// #3113, R6079000: the daily run's seeds grow with the pool, so a card's deals do not fall as cards
    /// join it, and the size is the tool's own, read at run time.
    mod fuzz_daily_size {
        use super::*;

        /// scripts/super-limits.toml's whole number `key` under `[table]`: the file is one `key = n` a
        /// line under its tables (.github/ci/super_limits.py reads it whole and holds its shape).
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
                for shard in 1..=shards {
                    let plan = daily_plan(1_279, shard, shards, u32::MAX).expect("no time limit");
                    assert_eq!((plan.from, plan.duos_from), (next, duos_next), "{shard}/{shards}");
                    next += plan.seeds;
                    duos_next += plan.duos_seeds;
                }
                assert!(
                    (19_953..19_953 + shards).contains(&(next - 1)),
                    "{shards}: {next}"
                );
                assert!(
                    (DAILY_DUOS_SEEDS..DAILY_DUOS_SEEDS + shards).contains(&(duos_next - 1)),
                    "{shards}: {duos_next}"
                );
            }
            assert_eq!(
                daily_plan(1_279, 2, 4, 90).expect("four shards fit").lines(),
                "from=4990\nseeds=4989\nduos_from=501\nduos_seeds=500\n"
            );
            assert_eq!(daily_shard("2/4").expect("k/K"), (2, 4));
            for bad in ["", "2", "a/4", "2/"] {
                assert!(daily_shard(bad).is_err(), "{bad}");
            }
            for (shard, shards) in [(0, 4), (5, 4), (1, 0)] {
                assert!(daily_plan(1_279, shard, shards, 90).is_err(), "{shard}/{shards}");
            }
        }

        /// R6079000, #5265: free arithmetic, so a card change that outgrows the daily run's shards
        /// fails its own pull request, and what it asks for is a count in a file the bots may edit.
        #[test]
        fn r6079000_the_days_fuzz_fits_its_shards_and_minutes_at_todays_pool() {
            let (shards, minutes) = (limit("shards", "fuzz"), limit("minutes", "fuzz"));
            if let Err(message) = daily_plan(FUZZ_POOL.len(), 1, shards, minutes) {
                panic!("{message}");
            }
        }

        /// R6079000: the size is the pool's. Fifty more cards change what the tool reports, by
        /// `DAILY_DEALS_PER_CARD` slots each, and fail nothing: no constant waits for a person.
        #[test]
        fn r6079000_fifty_more_cards_change_the_size_the_tool_reports_and_fail_nothing() {
            let (shards, minutes) = (limit("shards", "fuzz"), limit("minutes", "fuzz"));
            let pool = FUZZ_POOL.len();
            let today = daily_plan(pool, shards, shards, minutes).expect("today's pool fits");
            let grown = daily_plan(pool + 50, shards, shards, minutes).expect("fifty more cards fit");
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
        }

        /// R6079000: no file states the day's size. super.yml asks the binary it is about to run.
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

        /// R6079000: time is the one limit left, and what passing it asks for is a shard.
        #[test]
        fn r6079000_a_shard_past_its_minutes_asks_for_the_shards_that_fit() {
            // 4,989 seeds at 760 ms, 500 Duos seeds at 930 ms and the setup: 73 minutes.
            assert_eq!(daily_shard_minutes(19_953, 4), 73);
            assert!(daily_plan(1_279, 1, 4, 73).is_ok());
            let message = daily_plan(1_279, 1, 4, 72).expect_err("72 minutes are one short");
            for part in [
                "1279 cards",
                "19953 seeds",
                "one of 4 shards",
                "4989 of them",
                "500 Duos seeds",
                "about 73 minutes of its job's 72",
                "Raise `fuzz` under [shards] in scripts/super-limits.toml (5 shards fit)",
            ] {
                assert!(message.contains(part), "{part}: {message}");
            }
            let message = daily_plan(1_279, 1, 4, 2).expect_err("two minutes fit no count");
            assert!(
                message.contains("no count up to 64 fits: raise its `minutes` too"),
                "{message}"
            );
        }
    }

    mod fuzz_coverage {
        use super::*;

        /// A fixture Unit no mana pays for, dealt into both decks of seed 1's game.
        const UNCASTABLE_FIXTURE: &str = "fuzz-uncastable";
        /// Ten times the catalog's dearest card, Core #100 Ceaseless Void's 100.
        const UNCASTABLE_COST: i32 = 1_000;
        /// The seeds the thread-count test plays on each pool.
        const THREAD_TEST_SEEDS: u32 = 4;

        /// #2426: a card dealt into the game that no mana can pay for is in the never-played list,
        /// and a card the game did play is not.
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

        /// #2426: the report is the same whatever the thread count, over the same seeds.
        #[test]
        #[ignore = "daily: off per-PR CI by owner decision (#4093), no per-PR stand-in"]
        fn the_coverage_is_the_same_on_one_thread_and_on_four() {
            let one = rayon::ThreadPoolBuilder::new().num_threads(1).build().unwrap();
            let four = rayon::ThreadPoolBuilder::new().num_threads(4).build().unwrap();
            let serial = one.install(|| play_wave(1, THREAD_TEST_SEEDS, &Forcing::default()));
            let parallel = four.install(|| play_wave(1, THREAD_TEST_SEEDS, &Forcing::default()));
            assert!(
                serial.failures.is_empty(),
                "{}",
                report(&serial.failures, THREAD_TEST_SEEDS, 0.0)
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

        /// #2426: the line and the object count the dealt cards no game played, sorted by id, and the
        /// line names only the first `COVERAGE_SHOWN` of them.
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

        /// #3113: a card counts once for each game that dealt it, whichever deck or both held it, and the
        /// line names the pool's fewest and most dealt, an undealt card counting 0 and a tie going to the
        /// smaller id.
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

        /// I18 (#4111): the summary counts the attacks the monitor held to their forecast, summed over
        /// the wave's games.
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

        /// I18 (#4111): a wave's games hold their plain attacks to the forecast, and the summary and
        /// `--json` say how many they judged, so a filter that judges nothing shows.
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
