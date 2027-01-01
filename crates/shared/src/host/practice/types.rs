//! What crosses the practice session's boundary (host contract, `crates/shared/README.md`): the setup a
//! game is dealt from, what a save and a kept game hold, and what the page is told. Every type is serde
//! and, behind `ts`, ts-rs (`apps/web/src/wire/generated/`).
//!
//! The config's JSON is the web's `PracticeStartConfig` (`apps/web/src/practice/protocol.ts`), field for
//! field, so an older save or kept game reads as it did.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use jackioh_engine::config::JLARDS_COMPLEXITY_DEFAULT;
use jackioh_engine::jlards::JlardsSetup;
use jackioh_engine::{
    Action, ActionBody, CombatForecast, DeckMark, Difficulty, Format, FormatPick, GameResult, GameState,
    Handicap, LastBoardEntry, LeanPick, PerPlayer, PerPlayerOpt, PlayerId, PlayerView, PortraitId,
    ReplayRefusal, SetName,
};
use jackioh_run::puzzle::Puzzle;
use jackioh_run::{AssaultFightSetup, RunAction, RunFightSetup};

/// The human's deck as the setup asked for it (§9.9). A preset's cards are the web's list (`decks.ts`),
/// which the host puts in `cards`: the machine knows no preset by name.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum PracticeDeckChoice {
    /// R1373, R924000: dealt from the seed, leaning on `lean_set` ("newest" when it deals, R1370, R1371);
    /// a game kept before the picker (R668, R768) carries R1373's `lean_newest`, so it deals the deck it
    /// always dealt.
    Random {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "string"))]
        lean_set: Option<LeanPick>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        lean_newest: Option<bool>,
    },
    Preset {
        id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        cards: Option<Vec<String>>,
    },
    /// The 1-based deck number `saved:<n>` names, and its cards as given.
    Saved {
        index: i32,
        cards: Vec<String>,
        #[serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "crate::absent_or_null"
        )]
        #[cfg_attr(feature = "ts", ts(optional, type = "string | null"))]
        portrait: Option<Option<String>>,
        /// The deck's cosmetics, which only the page reads.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "unknown"))]
        cosmetics: Option<Value>,
    },
    /// R10376000: none: the game is Jlore Jlards (§19), which deals both decks and its shop from the seed.
    Jlards {
        /// §19.9, R10807001: its complexity level; absent, the whole mode.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        complexity: Option<u8>,
    },
}

/// SPEC §9.10, R291: a lesson's fixed decks, read by the host from the web's lesson (`tutorial/lessons.ts`).
/// The handicaps are the machine's (R290, R1705005, R2201001).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct LessonDeal {
    pub human_deck: Vec<String>,
    pub ai_deck: Vec<String>,
    /// R2201001: whether every random pool leaves out Legendary and Mythic cards (lessons 1 to 4).
    #[serde(default)]
    pub pool_hold: bool,
}

/// What a practice game is dealt from (SPEC §9.9): the web's `PracticeStartConfig`, and what the server
/// issues a seed for (`PracticeSetup` in `crates/server/src/economy/store.rs`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct PracticeConfig {
    pub seed: String,
    pub difficulty: Difficulty,
    pub human_seat: PlayerId,
    pub deck: PracticeDeckChoice,
    /// R6372000: the format a Random deck is dealt in; `all` (absent) deals as before.
    #[serde(default, skip_serializing_if = "FormatPick::is_all")]
    #[cfg_attr(feature = "ts", ts(optional, as = "Option<FormatPick>"))]
    pub format: FormatPick,
    /// SPEC §9.10, R291: a tutorial lesson, whose decks (`lesson_deal`) and handicaps replace `deck` and
    /// `difficulty`'s; the seed and seat stay this config's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub lesson: Option<String>,
    /// The lesson's decks, put there by the host (the page never sends one).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub lesson_deal: Option<LessonDeal>,
    /// R417, R508: the human's last board, from the device; a lesson ignores it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub last_board: Option<Vec<LastBoardEntry>>,
    /// R768: both seats' portraits as the page dealt them (R642).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub portraits: Option<PerPlayer<PortraitId>>,
    /// R923000: a sandbox game, whose dev tools only it accepts; no last board, leaves none (R508). Never a
    /// lesson.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub sandbox: Option<bool>,
    /// Issue #1113, tests only: the ids the AI deck is dealt without; absent, the live shadow ban. Present,
    /// the deck is dealt only from the frozen fixture pool's sets, whatever the live gate (R5678004).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub ai_banned: Option<Vec<String>>,
    /// R1303000: on a seed the server issued for this setup, so its end may be claimed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub earning: Option<bool>,
    /// R2882000: today's deal, the UTC day whose seed and seat it plays; kept with the game.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub daily_deal: Option<String>,
    /// DR14, R2706000: a dungeon run's fight, whose setup replaces the free game's deal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub run: Option<RunFightSetup>,
    /// R4582000: an Infinite Assault level's fight, whose setup replaces the free game's deal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub assault: Option<AssaultFightSetup>,
    /// R8355000: a puzzle, whose position replaces the deal; the host drops its solution.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub puzzle: Option<Puzzle>,
}

impl PracticeConfig {
    pub fn free(
        seed: &str,
        difficulty: Difficulty,
        human_seat: PlayerId,
        deck: PracticeDeckChoice,
    ) -> PracticeConfig {
        PracticeConfig {
            seed: seed.to_string(),
            difficulty,
            human_seat,
            deck,
            format: FormatPick::All,
            lesson: None,
            lesson_deal: None,
            last_board: None,
            portraits: None,
            sandbox: None,
            ai_banned: None,
            earning: None,
            daily_deal: None,
            run: None,
            assault: None,
            puzzle: None,
        }
    }

    pub fn is_sandbox(&self) -> bool {
        self.sandbox == Some(true)
    }

    pub fn is_lesson(&self) -> bool {
        self.lesson.is_some()
    }

    pub fn is_run(&self) -> bool {
        self.run.is_some()
    }

    pub fn is_assault(&self) -> bool {
        self.assault.is_some()
    }

    pub fn is_puzzle(&self) -> bool {
        self.puzzle.is_some()
    }

    /// A run's or the Assault's fight, or a puzzle: no last board, never dealt. Only a run's and a puzzle
    /// are never kept (R2706000, R8355000); an Assault fight is (R5125000).
    pub fn is_mode_fight(&self) -> bool {
        self.is_run() || self.is_assault() || self.is_puzzle()
    }

    /// R10376000: a game of Jlore Jlards (§19): no handicap, no last board brought or left.
    pub fn is_jlards(&self) -> bool {
        self.jlards_complexity().is_some()
    }

    /// Its complexity level (§19.9); `None` for any other game.
    pub fn jlards_complexity(&self) -> Option<u8> {
        match self.deck {
            PracticeDeckChoice::Jlards { complexity } if !self.is_lesson() && !self.is_mode_fight() => {
                Some(complexity.unwrap_or(JLARDS_COMPLEXITY_DEFAULT))
            }
            _ => None,
        }
    }

    pub fn is_earning(&self) -> bool {
        self.earning == Some(true)
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "lowercase")]
pub enum PracticeResult {
    Win,
    Loss,
    Draw,
}

impl From<jackioh_engine::SeatOutcome> for PracticeResult {
    fn from(outcome: jackioh_engine::SeatOutcome) -> Self {
        match outcome {
            jackioh_engine::SeatOutcome::Win => PracticeResult::Win,
            jackioh_engine::SeatOutcome::Loss => PracticeResult::Loss,
            jackioh_engine::SeatOutcome::Draw => PracticeResult::Draw,
        }
    }
}

/// The number and step count a kept game was kept under (R768000).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct KeptAs {
    pub game: u32,
    pub steps: u32,
}

/// Rule 7: everything the page ever gets about the game.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct PracticeSnapshot {
    pub view: PlayerView,
    pub legal: Vec<ActionBody>,
    pub ai_to_act: bool,
    pub error: Option<String>,
    /// R508: once a free game is over, the field as the human saw it, the AI's face-down cards left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub last_board: Option<Vec<LastBoardEntry>>,
    /// R768000: once a free game is over and kept, its number and step count.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub replay: Option<KeptAs>,
    /// R2102000: the host's lethal check (`PracticeOutput::Lethal`) says the human has a sure win this
    /// turn; never how.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub lethal: Option<bool>,
    /// R3100000, R3477000: what each legal attack would do, in every snapshot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub forecast: Option<CombatForecast>,
    /// R9269002: Submit would solve this puzzle now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub submits: Option<bool>,
    /// R8355001: a puzzle's log holds an accepted action, so there is one for Undo or Reset to take back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub can_rewind: Option<bool>,
}

/// R668: the worker-only state a game in progress resumes from.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct PracticeSave {
    pub catalog: String,
    /// R1371000: the scheme `catalog` is named by; absent before the version retcon.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub versions: Option<u32>,
    pub config: PracticeConfig,
    pub log: Vec<Action>,
    pub ai_cursor: u32,
    pub hash: String,
}

/// R767000: the setup a kept game was dealt, as `create_game` had it, so a game on an older catalog
/// version folds under it without a fresh deal.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct PracticeReplaySetup {
    pub decks: (Vec<String>, Vec<String>),
    pub handicaps: PerPlayerOpt<Handicap>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub last_boards: Option<(Vec<LastBoardEntry>, Vec<LastBoardEntry>)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub dealt: Option<Vec<PlayerId>>,
    /// R5125000: an Assault fight's enemy marks (R2702000) and sets (R4595000); absent otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub deck_marks: Option<PerPlayerOpt<Vec<DeckMark>>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub deck_sets: Option<PerPlayerOpt<Vec<SetName>>>,
    /// R6372000: the format the game was dealt in, resolved; absent, none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub format: Option<Format>,
    /// R10376000: the mode and its edition; absent in a duel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub jlards: Option<JlardsSetup>,
}

/// R5125000: the Infinite Assault level a kept fight was.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct KeptAssault {
    pub level: u8,
    pub enemy: String,
}

/// R768: one kept practice game as the replay list shows it: never its log, seed or decks.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct PracticeReplaySummary {
    pub game: u32,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub ended_at: i64,
    /// The human's result, from the seat it ended in (R677).
    pub result: PracticeResult,
    pub turns: i32,
    pub steps: u32,
    pub portraits: PerPlayer<PortraitId>,
    /// R5125000: an Assault fight's level and enemy; absent otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub assault: Option<KeptAssault>,
}

/// R768: a finished free game, or R5125000's Assault fight, kept on the device.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct PracticeReplay {
    pub catalog: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub versions: Option<u32>,
    pub config: PracticeConfig,
    /// R767000: absent on a game kept before setups were (it folds only on its own catalog version).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub setup: Option<PracticeReplaySetup>,
    pub log: Vec<Action>,
    pub hash: String,
    /// R677: the seat the human played when the game ended.
    pub end_seat: PlayerId,
    pub summary: PracticeReplaySummary,
}

/// R768: one kept game in the list: its summary, and why it cannot be replayed if it cannot.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct PracticeReplayListing {
    #[serde(flatten)]
    pub summary: PracticeReplaySummary,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub unavailable: Option<ReplayRefusal>,
}

/// R1303000: a finished game on a server seed, as the server checks it (the human's result from the seat
/// it ended in, R677).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct PracticeClaim {
    pub seed: String,
    pub result: PracticeResult,
    pub log: Vec<Action>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct PracticeDebug {
    pub seed: String,
    pub decks: (Vec<String>, Vec<String>),
    pub handicaps: PerPlayerOpt<Handicap>,
    pub log: Vec<Action>,
    #[cfg_attr(feature = "ts", ts(type = "unknown"))]
    pub state: GameState,
    pub hash: String,
    pub difficulty: Difficulty,
    pub human_seat: PlayerId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub lesson: Option<String>,
    /// R417: the last boards `create_game` had, seat ordered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub last_boards: Option<(Vec<LastBoardEntry>, Vec<LastBoardEntry>)>,
    /// R433: the seats `create_game` was told were dealt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub dealt: Option<Vec<PlayerId>>,
    /// R2706000: a run fight's deck marks, which its fold needs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub deck_marks: Option<PerPlayerOpt<Vec<DeckMark>>>,
    /// R923000: present for a sandbox, which its fold must be told.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub sandbox: Option<bool>,
    /// R10376000: present for Jlore Jlards, which its fold must be told.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub jlards: Option<JlardsSetup>,
}

/// What the store must record when the game ends (SPEC §9.5): the human's result, and what the claim and
/// economy read off the log.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct PracticeRecord {
    pub outcome: GameResult,
    pub human_seat: PlayerId,
    /// The result for the human, from that seat (R1843004: the AI's `fled` is the human's draw).
    pub result: PracticeResult,
    pub turns: i32,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at: i64,
    /// The human's accepted actions in order (`h<n>`), counted by the economy (R1302004, §14.9).
    pub human_actions: Vec<ActionBody>,
    pub ai_moves: u32,
    /// R508: the board the human takes, from the seat they ended in.
    pub last_board: Vec<LastBoardEntry>,
    /// R768: the final state's hash, which the replay is held to.
    pub final_hash: String,
}

/// The AI's decision, asked of the host (one step, bounded by `clock_ms`): decide a move for `seat` and
/// answer [`super::PracticeEvent::Decided`].
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct AiAsk {
    pub seat: PlayerId,
    pub rng_seed: String,
    pub rng_cursor: u32,
    /// The wall-clock cap for the search (`PRACTICE_AI_CLOCK_MS`), for a host with a clock.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub clock_ms: i64,
    /// R10374003: in Jlore Jlards, the strength the AI plays at; absent in any other game, whose strengths are
    /// handicaps.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub difficulty: Option<Difficulty>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct AiMove {
    pub body: Option<ActionBody>,
    /// Where the AI's stream stopped; unchanged when the search gave nothing.
    pub rng_cursor: u32,
}

/// R2102000: the lethal check asked of the host, bounded by `clock_ms`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct LethalAsk {
    /// The engine seat the human plays now (R677).
    pub seat: PlayerId,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub clock_ms: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(untagged)]
pub enum RunReport {
    Action { action: Box<RunAction> },
    Refused { error: String },
}
