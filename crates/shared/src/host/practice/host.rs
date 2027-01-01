//! The practice session as one pure state machine (#3099, #2956 Part B; SPEC §9.9, §9.10): a game against
//! the AI seat, with practice's own setup (`deal`) and rules.
//!
//! [`PracticeHost`] is the state a host holds. [`step`] takes it, a [`PracticeEvent`] and the time, and
//! returns the state and the [`PracticeOutput`]s to carry out, in order: the snapshot the page is told
//! (rule 7), the save and the kept game to write, the AI's move to decide, the game's end to record. No I/O,
//! clock or random number the state does not hold: a restarted host resumes from the state as JSON
//! (`crates/shared/README.md`, host contract).
//!
//! The machine decides: nonces (`h<n>` the human's, `a<n>` the AI's, each counting only accepted actions,
//! so a refused action spends nothing and the log folds exactly: R187, R508, R433), each action's seat (a
//! Glitch swap moves both players, R677), what the AI may never take and its fallback (R188, R923000), the
//! snapshot (R508, R3100000), the save and resume (R668), the kept game and its number (R768), the end
//! (R679) and the claim of a game on a server seed (R1303000). The host holds the store, the AI's search
//! (`Decide`) and the lethal check (`Lethal`) under their clocks, and the pacing of the AI's turn.
//!
//! The AI draws from its own stream, `"{seed}:ai"`, never the match's: the host answers `Decide` with the
//! cursor the search stopped at. The machine reduces under the catalog the host has set (R388, R767000): a
//! host with a pinned catalog runs `step` inside it.

use std::panic::{AssertUnwindSafe, catch_unwind};

use serde::{Deserialize, Serialize};

use jackioh_ai::{AiOptions, SearchBudget, ai_to_act};
use jackioh_engine::{
    Action, ActionBody, CreateGameOptions, GameOverReason, GameState, JudgeVerdict, PlayerId, ReplayInput,
    Rng, ShippedCatalog, VERSIONS_SCHEME, outcome_for,
};
use jackioh_run::puzzle::Verdict;

use super::super::clock::{ClockExpiry, MatchClock};
use super::super::snapshot::{clock_view_for, snapshot as match_snapshot};
use super::super::timer::{Fx, TimerCommand, TimerKey};
use super::deal::deal;
use super::puzzle;
use super::types::{
    AiAsk, AiMove, KeptAs, KeptAssault, LethalAsk, PracticeClaim, PracticeConfig, PracticeDebug,
    PracticeRecord, PracticeReplay, PracticeReplaySetup, PracticeReplaySummary, PracticeSave,
    PracticeSnapshot, RunReport,
};
use crate::config::{PRACTICE_AI_CLOCK_MS, PRACTICE_LETHAL_HINT_CLOCK_MS, PRACTICE_REPLAYS_KEPT};

const HUMAN_NONCE: char = 'h';
const AI_NONCE: char = 'a';

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(tag = "event", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum PracticeEvent {
    /// The human's action, minted `h<n>`, from the seat it plays now (R677).
    Act { body: ActionBody },
    /// The AI's turn, when the host's pacing says so: it owes a move (`Decide`) or nothing.
    AiTurn,
    /// The AI's move as `Decide` asked (R188: a move it never takes falls back, R923000).
    Decided { moved: AiMove },
    /// An action of a game already played, under its own nonce and seat (a save resumed, R668; a claim
    /// checked, R2560000). Refused if its nonce is not its player's next or its seat not the one played now.
    Fold { action: Action },
    /// R768: the host is about to list or open the kept games (`replays.rs`). Refused while this game is
    /// in progress, whose fold would stall the host.
    Replays,
    /// R1563006: a timer the machine set came due (the sequence window). A stale one does nothing.
    TimerFired { key: TimerKey, id: u32 },
    /// R1303000: the finished game's claim. Refused before the end (CLAUDE.md rule 7: the log names the
    /// AI's hidden cards while it runs) and for a game not on a server seed.
    Claim,
    /// DR14, R2706000: a finished fight as the run reads it. Refused before the end and for a game that
    /// is no fight; only the run's action crosses, never the log.
    RunReport,
    /// Dev builds only: the raw game, for the e2e replay check.
    Debug,
    /// R8355001: a puzzle's last accepted action taken back, its position folded again without it.
    Undo,
    /// R8355001: a puzzle back at its position.
    Reset,
    /// R8355002: a finished puzzle's verdict.
    PuzzleReport,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(tag = "output", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum PracticeOutput {
    /// The game is on (made, or resumed): the seat the AI plays; it began there.
    Began { ai_seat: PlayerId },
    /// R668: write this save, or clear it (`None`). R3476000: a run fight's goes in its own slot, filed by
    /// the driver, never touching the free game's.
    Save { save: Option<Box<PracticeSave>> },
    /// R768: append this game to the ones kept and keep only the newest `keep`.
    Keep { replay: Box<PracticeReplay>, keep: u32 },
    /// The game is over: record it (SPEC §9.5).
    Finished { record: Box<PracticeRecord> },
    /// R679: a Glitch voided the game: no result, no replay, no claim.
    Voided {
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        at: i64,
    },
    /// R1563006: set or take back a timer; its firing returns as `timerFired` with the same key and id.
    /// Only the human's question sequence has one (practice keeps no turn clock, SPEC §9.9).
    Timer { command: TimerCommand },
    /// What the page is told (rule 7).
    Snapshot { snapshot: Box<PracticeSnapshot> },
    /// R2102000: ask the lethal check for `seat` under a clock; on yes the snapshot says `lethal`. A host
    /// with no such check leaves it out.
    Lethal { ask: LethalAsk },
    /// The AI owes a move: decide it under the clock, and feed `Decided`.
    Decide { ask: AiAsk },
    /// R1303000: the finished game's claim.
    Claim { claim: Box<PracticeClaim> },
    /// DR14: the fight as the run reads it.
    RunReport { report: Box<RunReport> },
    /// Dev builds only.
    Debug { debug: Box<PracticeDebug> },
    /// R8355002: the judge's verdict on the puzzle's log, and the log, for the server (R8360001).
    PuzzleReport { verdict: Box<Verdict>, log: Vec<Action> },
    /// The event was refused and nothing changed: the page is told this reason.
    Failed { message: String },
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct PracticeHost {
    /// The config played under (a run fight's seed replaces the asked one, R2706000).
    config: PracticeConfig,
    options: CreateGameOptions,
    /// The catalog version played on (R767000), named in its save and kept game; a puzzle's own (R8355000).
    catalog: String,
    /// The seat the AI began in; after a Glitch swap it plays the other (R677).
    ai_seat: PlayerId,
    game: GameState,
    log: Vec<Action>,
    ai_cursor: u32,
    human_count: u32,
    ai_count: u32,
    error: Option<String>,
    /// R768: its end has been dealt with, so only once.
    ended: bool,
    /// R768: the numbers of the games kept on the device, or `None` when the host keeps none.
    kept_games: Option<Vec<u32>>,
    /// R768000: the number and step count it was kept under.
    kept_as: Option<KeptAs>,
    /// R1563006: the match clock (only the question sequence's window runs here) and its timers.
    clock: MatchClock,
    fx: Fx,
    #[serde(skip)]
    #[cfg_attr(feature = "ts", ts(skip))]
    out: Vec<PracticeOutput>,
}

pub fn step(mut host: PracticeHost, event: PracticeEvent, now: i64) -> (PracticeHost, Vec<PracticeOutput>) {
    let outputs = host.step(event, now);
    (host, outputs)
}

/// R188: the actions the AI never takes, even as a fallback. MD-D29, R1127: the persona's emote comes on
/// its own request. R923000: the sandbox's tools are the human's alone (`legal_actions` never lists one;
/// this gate holds it twice).
pub fn ai_never_takes(body: &ActionBody) -> bool {
    super::super::bot::r188_forbidden(body) || matches!(body, ActionBody::Sandbox { .. })
}

/// R1371000: the catalog a kept game or save was played on, as named now: one with no `versions` marker
/// predates the version retcon, and an older marker names a v0.5 version as it was (R2532000).
pub fn catalog_of(catalog: &str, versions: Option<u32>) -> String {
    jackioh_cards::versions::versions_now_in(versions.unwrap_or(1), catalog)
}

fn panic_text(body: &ActionBody, payload: &(dyn std::any::Any + Send)) -> String {
    format!(
        "the engine failed on {}: {}",
        body.action_type(),
        jackioh_ai::panic_message(payload)
    )
}

impl PracticeHost {
    /// A game for `config` on `catalog`, dealt and begun. `kept`: the numbers of the games kept on the
    /// device (`None`: none). `Err` is the engine's reason for a refused deck or setup.
    pub fn start(
        config: &PracticeConfig,
        catalog: &str,
        kept: Option<Vec<u32>>,
        now: i64,
    ) -> Result<(PracticeHost, Vec<PracticeOutput>), String> {
        if let Some(asked) = &config.puzzle {
            let shipped = puzzle::catalog_at_start(config, asked, catalog)?;
            return puzzle::under(shipped, || {
                let mut host = PracticeHost::open_puzzle(config, asked)?;
                host.began(now);
                let outputs = host.take_out();
                Ok((host, outputs))
            });
        }
        let mut host = PracticeHost::open(config, catalog, kept)?;
        host.began(now);
        let outputs = host.take_out();
        Ok((host, outputs))
    }

    /// R668: the game `save` left, folded again through the same nonces to the same hash. `asked` is the
    /// game the page remembers; a save of another game, or another catalog than `build`, is refused.
    pub fn resume(
        asked: &PracticeConfig,
        save: Option<&PracticeSave>,
        build: &str,
        kept: Option<Vec<u32>>,
        now: i64,
    ) -> Result<(PracticeHost, Vec<PracticeOutput>), String> {
        // R8355000: a puzzle leaves no save.
        if asked.is_puzzle() {
            return Err("a puzzle is never saved, so none resumes".to_string());
        }
        let Some(save) = save else {
            return Err("no practice game is saved on this device".to_string());
        };
        // R923000: a sandbox game is the page's only when it remembers one, whose panel it shows.
        let kept_config = &save.config;
        if kept_config.seed != asked.seed
            || kept_config.human_seat != asked.human_seat
            || kept_config.difficulty != asked.difficulty
            || kept_config.sandbox != asked.sandbox
            // R6372000
            || kept_config.format != asked.format
        {
            return Err("the saved practice game is not the one the page remembers".to_string());
        }
        // R3476000: a free game never resumes a run fight's save, nor a run fight a free game's; two run
        // fights rest on the seed (the run's seed, row and column). R4582001: likewise for Assault, whose
        // seed names the day, level and attempt.
        if kept_config.is_run() != asked.is_run()
            || kept_config.is_assault() != asked.is_assault()
            || kept_config.is_puzzle()
            // R10376000, R10807001: nor at another level of it.
            || kept_config.jlards_complexity() != asked.jlards_complexity()
        {
            return Err("the saved practice game is not the one the page remembers".to_string());
        }
        let saved_on = catalog_of(&save.catalog, save.versions);
        if saved_on != build {
            return Err(format!(
                "the saved game was played on catalog {saved_on}, not {build}"
            ));
        }
        let mut host = PracticeHost::open(&save.config, build, kept)?;
        for action in &save.log {
            host.fold(action)
                .map_err(|refusal| format!("the saved game does not fold: {refusal}"))?;
        }
        if jackioh_engine::hash_state(&host.game) != save.hash {
            return Err("the saved game does not fold to the state it was saved at".to_string());
        }
        host.ai_cursor = save.ai_cursor;
        host.began(now);
        let outputs = host.take_out();
        Ok((host, outputs))
    }

    fn open(config: &PracticeConfig, catalog: &str, kept: Option<Vec<u32>>) -> Result<PracticeHost, String> {
        let opening = deal(config)?;
        let created = catch_unwind(AssertUnwindSafe(|| jackioh_engine::create_game(&opening.options)))
            .map_err(|payload| jackioh_ai::panic_message(&*payload))?;
        // `create_game` throws on an illegal deck; `begin_game` reports a refusal: no game.
        let begun = jackioh_engine::begin_game(&created);
        if let Some(error) = begun.error {
            return Err(format!("the engine refused to begin the game: {error}"));
        }
        Ok(PracticeHost {
            ai_seat: opening.config.human_seat.opponent(),
            config: opening.config,
            options: opening.options,
            catalog: catalog.to_string(),
            game: begun.state,
            log: Vec::new(),
            ai_cursor: 0,
            human_count: 0,
            ai_count: 0,
            error: None,
            ended: false,
            kept_games: kept,
            kept_as: None,
            clock: MatchClock::new(0),
            fx: Fx::default(),
            out: Vec::new(),
        })
    }

    /// R8355000: a puzzle's game, built from its position and never dealt.
    fn open_puzzle(
        config: &PracticeConfig,
        asked: &jackioh_run::puzzle::Puzzle,
    ) -> Result<PracticeHost, String> {
        let game = puzzle::refold(asked, &[])?;
        let config = puzzle::kept_config(config, asked);
        Ok(PracticeHost {
            ai_seat: config.human_seat.opponent(),
            options: puzzle::placeholder_options(asked),
            catalog: asked.catalog_version.clone(),
            config,
            game,
            log: Vec::new(),
            ai_cursor: 0,
            human_count: 0,
            ai_count: 0,
            error: None,
            ended: false,
            kept_games: None,
            kept_as: None,
            clock: MatchClock::new(0),
            fx: Fx::default(),
            out: Vec::new(),
        })
    }

    /// R767000, R8355000: a puzzle on a carried version steps under it.
    fn shipped(&self) -> Option<&'static ShippedCatalog> {
        puzzle::shipped_of(&self.config, &self.catalog)
    }

    pub fn step(&mut self, event: PracticeEvent, now: i64) -> Vec<PracticeOutput> {
        puzzle::under(self.shipped(), || self.step_now(event, now))
    }

    fn step_now(&mut self, event: PracticeEvent, now: i64) -> Vec<PracticeOutput> {
        if self.config.is_puzzle()
            && matches!(
                event,
                PracticeEvent::AiTurn
                    | PracticeEvent::Decided { .. }
                    | PracticeEvent::Fold { .. }
                    | PracticeEvent::Debug
            )
        {
            // R8355000: no AI seat (the engine plays a Survive puzzle's enemy turn), and nothing dealt to fold.
            self.emit(PracticeOutput::Failed {
                message: "a puzzle has no AI seat and folds no dealt game".to_string(),
            });
            return self.take_out();
        }
        match event {
            PracticeEvent::Act { body } => {
                self.error = self.apply(body, true).err();
                self.answered(now);
            }
            PracticeEvent::AiTurn => self.on_ai_turn(now),
            PracticeEvent::Decided { moved } => self.on_decided(moved, now),
            PracticeEvent::TimerFired { key, id } => self.on_timer(key, id, now),
            PracticeEvent::Fold { action } => match self.fold(&action) {
                Ok(()) => self.end_of_game(now, false),
                Err(message) => self.emit(PracticeOutput::Failed { message }),
            },
            PracticeEvent::Replays => {
                if !self.is_over() {
                    self.emit(PracticeOutput::Failed {
                        message: "replays are not available while a practice game is in progress".to_string(),
                    });
                }
            }
            PracticeEvent::Claim => self.on_claim(),
            PracticeEvent::RunReport => self.on_run_report(),
            PracticeEvent::Debug => {
                let debug = Box::new(self.debug());
                self.emit(PracticeOutput::Debug { debug });
            }
            PracticeEvent::Undo => self.on_rewind(true, now),
            PracticeEvent::Reset => self.on_rewind(false, now),
            PracticeEvent::PuzzleReport => self.on_puzzle_report(),
        }
        self.take_out()
    }

    pub fn config(&self) -> &PracticeConfig {
        &self.config
    }

    /// The game as it stands (never sent to the page: see [`PracticeSnapshot`]).
    pub fn game(&self) -> &GameState {
        &self.game
    }

    pub fn log(&self) -> &[Action] {
        &self.log
    }

    pub fn fold_args(&self) -> ReplayInput {
        replay_input(&self.options, self.log.clone())
    }

    /// R677: the seat the human plays now: its first, or the AI's after an odd number of swaps.
    pub fn human_seat(&self) -> PlayerId {
        jackioh_engine::seat_played_by(&self.game, self.config.human_seat)
    }

    pub fn ai_seat(&self) -> PlayerId {
        jackioh_engine::seat_played_by(&self.game, self.ai_seat)
    }

    pub fn is_over(&self) -> bool {
        self.game.result.is_some()
    }

    /// The AI's move for `ask`, for a host in the same process with no clock: the search ends at `budget`, or in Jlore
    /// Jlards at its strength's own.
    /// One that panics gives no move, as `Decide` allows.
    pub fn decide(&self, ask: &AiAsk, budget: SearchBudget) -> AiMove {
        let mut options = AiOptions {
            rng: Rng::new(&ask.rng_seed, ask.rng_cursor),
            budget,
            should_stop: None,
            wrap_up: None,
        };
        let decision = catch_unwind(AssertUnwindSafe(|| match ask.difficulty {
            Some(difficulty) => jackioh_ai::decide_jlards(&self.game, ask.seat, &mut options, difficulty),
            None => jackioh_ai::decide(&self.game, ask.seat, &mut options),
        }));
        match decision {
            Ok(decision) => AiMove {
                body: decision.map(|decision| decision.action),
                rng_cursor: options.rng.cursor(),
            },
            Err(_) => AiMove {
                body: None,
                rng_cursor: ask.rng_cursor,
            },
        }
    }

    fn emit(&mut self, output: PracticeOutput) {
        self.out.push(output);
    }

    fn take_out(&mut self) -> Vec<PracticeOutput> {
        std::mem::take(&mut self.out)
    }

    /// R677: in the seat the player plays now; `Ok` when accepted, else the engine's reason. Nonces count
    /// by player, not seat, so a swap leaves both streams unbroken.
    fn apply(&mut self, body: ActionBody, human: bool) -> Result<(), String> {
        let watched = [self.human_seat()];
        self.apply_judged(body, human, Vec::new(), &watched)
    }

    /// `apply`, of an action whose log row gives what the judge decided (R9991001). `watched` seats' views carry
    /// its steps (R10440000).
    fn apply_judged(
        &mut self,
        body: ActionBody,
        human: bool,
        judged: Vec<JudgeVerdict>,
        watched: &[PlayerId],
    ) -> Result<(), String> {
        let seat = if human { self.human_seat() } else { self.ai_seat() };
        let nonce = if human {
            format!("{HUMAN_NONCE}{}", self.human_count)
        } else {
            format!("{AI_NONCE}{}", self.ai_count)
        };
        let action = Action {
            judged,
            ..Action::new(body, seat, nonce)
        };
        let result = catch_unwind(AssertUnwindSafe(|| {
            jackioh_engine::reduce_watched(&self.game, &action, watched)
        }))
        .map_err(|payload| panic_text(&action.body, &*payload))?;
        if let Some(error) = result.error {
            return Err(error);
        }
        self.game = result.state;
        self.log
            .push(jackioh_engine::subsystems::recorded(action, &self.game));
        if human {
            self.human_count += 1;
        } else {
            self.ai_count += 1;
        }
        Ok(())
    }

    /// An action already played, under its own nonce and seat (R2560000: an AI action is held to its nonce
    /// and seat and reduced like any other, never re-decided). `Err` is why it does not fold.
    fn fold(&mut self, action: &Action) -> Result<(), String> {
        if self.is_over() {
            return Err("an action after the end of the game".to_string());
        }
        let human = if action.nonce == format!("{AI_NONCE}{}", self.ai_count) {
            false
        } else if action.nonce == format!("{HUMAN_NONCE}{}", self.human_count) {
            true
        } else {
            return Err("a nonce differs".to_string());
        };
        let seat = if human { self.human_seat() } else { self.ai_seat() };
        if action.player_id != seat {
            return Err(format!("{} is not the seat its player plays now", action.nonce));
        }
        self.apply_judged(action.body.clone(), human, action.judged.clone(), &[])
    }

    /// The answer to a human action or AI move: the save, the game's end if it came, the snapshot.
    fn answered(&mut self, now: i64) {
        self.save();
        self.end_of_game(now, true);
        self.sync_clock(now);
        self.snapshot();
    }

    fn began(&mut self, now: i64) {
        let ai_seat = self.ai_seat;
        self.emit(PracticeOutput::Began { ai_seat });
        self.save();
        self.sync_clock(now);
        self.snapshot();
    }

    /// R668: the save a game in progress leaves after each answer (R3476000: a run fight's too, in its
    /// own slot); none for a lesson (its coach reads the game from its first snapshot, so it restarts) and
    /// a finished game clears the slot.
    fn save(&mut self) {
        // R8355000: a puzzle writes no save and clears none.
        if self.config.is_puzzle() {
            return;
        }
        let save = (!self.config.is_lesson() && !self.is_over()).then(|| {
            Box::new(PracticeSave {
                catalog: self.catalog.clone(),
                versions: Some(VERSIONS_SCHEME),
                config: self.config.clone(),
                log: self.log.clone(),
                ai_cursor: self.ai_cursor,
                hash: jackioh_engine::hash_state(&self.game),
            })
        });
        self.emit(PracticeOutput::Save { save });
    }

    /// R768: a free game that has just ended is kept, as is R5125000's Assault fight; not a lesson, a
    /// game Glitch voided (R679) or R2706000's run fight (the run records it). `keep` is false for a game
    /// being folded (a claim, a resume).
    fn end_of_game(&mut self, now: i64, keep: bool) {
        let Some(result) = self.game.result else {
            return;
        };
        if self.ended {
            return;
        }
        self.ended = true;
        self.clock.stop(&mut self.fx);
        self.flush_timers();
        // R679: the one ending that records nothing.
        if result.reason == GameOverReason::Voided {
            self.emit(PracticeOutput::Voided { at: now });
            return;
        }
        if keep && !self.config.is_lesson() && !self.config.is_run() && !self.config.is_puzzle() {
            self.keep(now);
        }
        let human = self.human_seat();
        let record = PracticeRecord {
            outcome: result,
            human_seat: human,
            // R1843004: the AI's `fled` is the human's draw.
            result: outcome_for(&result, human).into(),
            turns: self.game.turn,
            at: now,
            human_actions: self
                .log
                .iter()
                .filter(|action| action.nonce.starts_with(HUMAN_NONCE))
                .map(|action| action.body.clone())
                .collect(),
            ai_moves: self.ai_count,
            last_board: jackioh_engine::last_board_for(&self.game, human),
            final_hash: jackioh_engine::hash_state(&self.game),
        };
        self.emit(PracticeOutput::Finished {
            record: Box::new(record),
        });
    }

    /// R768: the finished game as kept, numbered after the newest held.
    fn keep(&mut self, now: i64) {
        let Some(kept) = &mut self.kept_games else {
            return;
        };
        let Some(result) = self.game.result else {
            return;
        };
        let game = kept.iter().copied().max().unwrap_or(0) + 1;
        kept.push(game);
        let surplus = kept.len().saturating_sub(PRACTICE_REPLAYS_KEPT as usize);
        kept.drain(..surplus);
        let end_seat = self.human_seat();
        let steps = u32::try_from(self.log.len() + 1).unwrap_or(u32::MAX);
        let replay = PracticeReplay {
            catalog: self.catalog.clone(),
            versions: Some(VERSIONS_SCHEME),
            config: self.config.clone(),
            setup: Some(PracticeReplaySetup {
                decks: self.options.decks.clone(),
                handicaps: self.options.handicaps.clone().unwrap_or_default(),
                last_boards: self.options.last_boards.clone(),
                dealt: self.options.dealt.clone(),
                // R5125000: an Assault fight's enemy marks and sets, so its replay folds to its hash.
                deck_marks: self.options.deck_marks.clone(),
                deck_sets: self.options.deck_sets.clone(),
                // R6372000: the resolved format.
                format: self.options.format,
                jlards: self.options.jlards,
            }),
            log: self.log.clone(),
            hash: jackioh_engine::hash_state(&self.game),
            end_seat,
            summary: PracticeReplaySummary {
                game,
                ended_at: now,
                // R1843004: the AI's `fled` is the human's draw.
                result: outcome_for(&result, end_seat).into(),
                turns: self.game.turn,
                steps,
                portraits: self.config.portraits.clone().unwrap_or_else(default_portraits),
                assault: self.config.assault.as_ref().map(|assault| KeptAssault {
                    level: assault.level.level,
                    enemy: assault.level.enemy.clone(),
                }),
            },
        };
        self.kept_as = Some(KeptAs { game, steps });
        self.emit(PracticeOutput::Keep {
            replay: Box::new(replay),
            keep: PRACTICE_REPLAYS_KEPT,
        });
    }

    /// What the page is told, and the lethal check to run for it (R2102000, R2291000).
    fn snapshot(&mut self) {
        let snapshot = Box::new(self.snapshot_now());
        let seat = self.human_seat();
        self.emit(PracticeOutput::Snapshot { snapshot });
        // R8355000: the hint would give a Lethal puzzle away.
        if self.config.is_puzzle() {
            return;
        }
        self.emit(PracticeOutput::Lethal {
            ask: LethalAsk {
                seat,
                clock_ms: PRACTICE_LETHAL_HINT_CLOCK_MS,
            },
        });
    }

    /// The page's window onto the game as it stands now (rule 7): what a snapshot output holds, for a host
    /// that is asked for it again (a page that reloads).
    pub fn snapshot_now(&self) -> PracticeSnapshot {
        puzzle::under(self.shipped(), || self.snapshot_here())
    }

    fn snapshot_here(&self) -> PracticeSnapshot {
        // R677: the human sees, and acts from, the seat it plays now.
        let human = self.human_seat();
        // R508: the board the human takes away once a free game is over; none for R679's voided game,
        // R923000's sandbox, R2706000's run fight, R4582000's Assault fight or R10376000's Jlore Jlards.
        let keeps_board = self
            .game
            .result
            .is_some_and(|result| result.reason != GameOverReason::Voided)
            && !self.config.is_lesson()
            && !self.config.is_sandbox()
            && !self.config.is_mode_fight()
            && !self.config.is_jlards();
        PracticeSnapshot {
            view: jackioh_engine::view_for(&self.game, human),
            legal: jackioh_engine::legal_actions(&self.game, human),
            ai_to_act: !self.config.is_puzzle() && ai_to_act(&self.game, self.ai_seat()),
            error: self.error.clone(),
            last_board: keeps_board.then(|| jackioh_engine::last_board_for(&self.game, human)),
            replay: self.kept_as,
            lethal: None,
            // R3100000, R3477000: every snapshot; a lesson's coach names its attacks by it.
            forecast: Some(jackioh_engine::combat_forecast(&self.game, human)),
            submits: self.submits().then_some(true),
            // R8355001: only a puzzle is rewound; a refused action never enters its log.
            can_rewind: (self.config.is_puzzle() && !self.log.is_empty()).then_some(true),
        }
    }

    /// R9269002.
    fn submits(&self) -> bool {
        let Some(asked) = &self.config.puzzle else {
            return false;
        };
        !self.is_over() && puzzle::submit_solves(asked, &self.log)
    }

    // The sequence clock (R1563006)

    /// R1563006: a sequence's first question for the human (Meditative+ #20 KY's Competition) arms the
    /// window `KY_COMPETITION_SECONDS` long, a later one keeps it, none open clears it. Read as the 1v1
    /// clock reads it (`host::clock`, `sync_sequence`); only the human's questions run it, as the AI
    /// answers its own without a clock.
    fn sync_clock(&mut self, now: i64) {
        if self.clock.is_stopped() {
            return;
        }
        let mut view = clock_view_for(&match_snapshot(&self.game));
        let human = self.human_seat();
        view.sequence = view.sequence.filter(|question| question.player == human);
        self.clock.sync_sequence(&view, now, &mut self.fx);
        self.flush_timers();
    }

    fn flush_timers(&mut self) {
        for command in self.fx.take() {
            self.emit(PracticeOutput::Timer { command });
        }
    }

    /// R1563006: the window lapsed with a question of its sequence still open for the human: answered Stop
    /// (R1184001), as a timeout gives, and logged as the human's `h<n>` so a claim's log still folds.
    fn on_timer(&mut self, key: TimerKey, id: u32, now: i64) {
        if let Some(ClockExpiry::Sequence { player }) = self.clock.fire(key, id) {
            let open = match_snapshot(&self.game)
                .sequence
                .is_some_and(|question| question.player == player && player == self.human_seat());
            if open && let Some(stop) = jackioh_engine::prompts::stop_answer(&self.game) {
                self.error = self.apply(stop, true).err();
            }
        }
        self.answered(now);
    }

    fn on_ai_turn(&mut self, now: i64) {
        let seat = self.ai_seat();
        if !ai_to_act(&self.game, seat) {
            self.answered(now);
            return;
        }
        let ask = AiAsk {
            seat,
            rng_seed: format!("{}:ai", self.config.seed),
            rng_cursor: self.ai_cursor,
            clock_ms: PRACTICE_AI_CLOCK_MS,
            difficulty: self.game.jlards.is_some().then_some(self.config.difficulty),
        };
        self.emit(PracticeOutput::Decide { ask });
    }

    /// One AI action. R188: a move it never takes, or the engine refuses, falls back on `endTurn` and then
    /// the rest of what is legal, never one R188 forbids; it fails only when no action is possible.
    fn on_decided(&mut self, moved: AiMove, now: i64) {
        if !ai_to_act(&self.game, self.ai_seat()) {
            self.answered(now);
            return;
        }
        self.ai_cursor = moved.rng_cursor;
        if let Some(body) = moved.body.filter(|body| !ai_never_takes(body))
            && self.apply(body, false).is_ok()
        {
            self.error = None;
            self.answered(now);
            return;
        }
        let mut last_refusal = "no legal action".to_string();
        for candidate in self.fallbacks() {
            match self.apply(candidate, false) {
                Ok(()) => {
                    self.error = None;
                    self.answered(now);
                    return;
                }
                Err(refusal) => last_refusal = refusal,
            }
        }
        self.emit(PracticeOutput::Failed {
            message: format!(
                "the AI owes an action and the engine accepts none of its legal ones ({last_refusal})"
            ),
        });
    }

    /// The AI's fallback when its decision gave nothing usable: `endTurn` first, never one R188 forbids.
    fn fallbacks(&self) -> Vec<ActionBody> {
        let legal: Vec<ActionBody> = jackioh_engine::legal_actions(&self.game, self.ai_seat())
            .into_iter()
            .filter(|body| !ai_never_takes(body))
            .collect();
        let (end_turn, rest): (Vec<ActionBody>, Vec<ActionBody>) = legal
            .into_iter()
            .partition(|body| matches!(body, ActionBody::EndTurn));
        end_turn.into_iter().chain(rest).collect()
    }

    /// R8355001: undo folds the position again without the last accepted action, reset with none; either
    /// reopens a finished puzzle. R9269002: a solving Submit takes the action before it along. The clock starts afresh
    /// but `fx` counts on, so a stale timer never matches.
    fn on_rewind(&mut self, undo: bool, now: i64) {
        let Some(asked) = &self.config.puzzle else {
            return self.emit(PracticeOutput::Failed {
                message: "only a puzzle is undone or reset".to_string(),
            });
        };
        let kept = if undo {
            let Some(kept) = self.log.len().checked_sub(1) else {
                return self.emit(PracticeOutput::Failed {
                    message: "there is no action to undo".to_string(),
                });
            };
            let submitted = matches!(self.log[kept].body, ActionBody::EndTurn);
            if submitted && puzzle::verdict(asked, &self.log).solved {
                kept.saturating_sub(1)
            } else {
                kept
            }
        } else {
            0
        };
        let game = match puzzle::refold(asked, &self.log[..kept]) {
            Ok(game) => game,
            Err(message) => return self.emit(PracticeOutput::Failed { message }),
        };
        self.game = game;
        self.log.truncate(kept);
        self.human_count = u32::try_from(kept).unwrap_or(u32::MAX);
        self.error = None;
        self.ended = false;
        self.clock.stop(&mut self.fx);
        self.flush_timers();
        self.clock = MatchClock::new(0);
        self.answered(now);
    }

    /// R8355002: the judge's verdict on the log, once the puzzle is over.
    fn on_puzzle_report(&mut self) {
        let Some(asked) = &self.config.puzzle else {
            return self.emit(PracticeOutput::Failed {
                message: "this practice game is not a puzzle".to_string(),
            });
        };
        if !self.is_over() {
            return self.emit(PracticeOutput::Failed {
                message: "a puzzle is judged only once its game is over".to_string(),
            });
        }
        let verdict = Box::new(puzzle::verdict(asked, &self.log));
        let log = self.log.clone();
        self.emit(PracticeOutput::PuzzleReport { verdict, log });
    }

    fn on_claim(&mut self) {
        if !self.config.is_earning() {
            return self.emit(PracticeOutput::Failed {
                message: "this practice game is not on a server seed, so it earns nothing".to_string(),
            });
        }
        let Some(result) = self.game.result else {
            return self.emit(PracticeOutput::Failed {
                message: "a practice game is claimed only once it is over".to_string(),
            });
        };
        let end_seat = self.human_seat();
        let claim = PracticeClaim {
            seed: self.config.seed.clone(),
            // R677, R1843004: from the seat the human ended in, as `keep` and the server's fold read it.
            result: outcome_for(&result, end_seat).into(),
            log: self.log.clone(),
        };
        self.emit(PracticeOutput::Claim {
            claim: Box::new(claim),
        });
    }

    /// DR14, R2706000: `run_fight_report` over the game's setup and log, for the seat the human ended in
    /// (R677). The log never crosses.
    fn on_run_report(&mut self) {
        if !self.config.is_run() {
            return self.emit(PracticeOutput::Failed {
                message: "this practice game is not a dungeon run's fight".to_string(),
            });
        }
        if !self.is_over() {
            return self.emit(PracticeOutput::Failed {
                message: "a fight is reported only once it is over".to_string(),
            });
        }
        let report = match jackioh_run::run_fight_report(&self.fold_args(), self.human_seat()) {
            Ok(action) => RunReport::Action {
                action: Box::new(action),
            },
            Err(error) => RunReport::Refused { error },
        };
        self.emit(PracticeOutput::RunReport {
            report: Box::new(report),
        });
    }

    fn debug(&self) -> PracticeDebug {
        PracticeDebug {
            seed: self.config.seed.clone(),
            decks: self.options.decks.clone(),
            handicaps: self.options.handicaps.clone().unwrap_or_default(),
            log: self.log.clone(),
            state: self.game.clone(),
            hash: jackioh_engine::hash_state(&self.game),
            difficulty: self.config.difficulty,
            human_seat: self.config.human_seat,
            lesson: self.config.lesson.clone(),
            last_boards: self.options.last_boards.clone(),
            dealt: self.options.dealt.clone(),
            deck_marks: self.options.deck_marks.clone(),
            sandbox: self.config.is_sandbox().then_some(true),
            jlards: self.options.jlards,
        }
    }
}

/// R768: both seats' portraits when the page dealt none.
fn default_portraits() -> jackioh_engine::PerPlayer<jackioh_engine::PortraitId> {
    jackioh_engine::PerPlayer::new(jackioh_engine::DEFAULT_PORTRAIT, jackioh_engine::DEFAULT_PORTRAIT)
}

pub(super) fn replay_input(options: &CreateGameOptions, log: Vec<Action>) -> ReplayInput {
    ReplayInput {
        seed: options.seed.clone(),
        decks: options.decks.clone(),
        log,
        catalog: None,
        handicaps: options.handicaps.clone(),
        dealt: options.dealt.clone(),
        last_boards: options.last_boards.clone(),
        glitch_boards: None,
        sandbox: options.sandbox,
        deck_marks: options.deck_marks.clone(),
        win_rates: options.win_rates.clone(),
        deck_sets: options.deck_sets.clone(),
        // R6369000: the game's format, so the fold prefers it as the game did.
        format: options.format,
        jlards: options.jlards,
    }
}
