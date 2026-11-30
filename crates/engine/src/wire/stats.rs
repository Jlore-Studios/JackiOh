//! Card statistics (SPEC §9.11, R376–R378): the record a finished game leaves, and the card win rates
//! read off a set of those records.
//!
//! Two writers make records. The server writes one for every live match that ends, once its result
//! is in (`crates/server/src/api/game_records.rs`), and the AI's development runs write one for every
//! game they play (`crates/ai/src/dev_run.rs`). Both take the `game` half from the engine's
//! `summarize_game`, which reads it off `(seed, decks, log)`. Everything below is pure data over those
//! records, shared by the server's report and import scripts and the AI's run, so the numbers the
//! three print are one computation.
//!
//! Port of `packages/shared/src/stats.ts` and, as `mod tests`, `packages/shared/test/stats.test.ts`
//! (SURFACE §4.1). The web's TS copy, which no screen read, went in #900.

use std::ops::Index;

use indexmap::{IndexMap, IndexSet};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::catalog::RULE_MADE_DEF_IDS;
use crate::config::{
    ADJUSTED_FIELD_MIN_CARDS, ADJUSTED_FIELD_SPREAD_FLOOR, ADJUSTED_WIN_RATE_CENTER,
    ADJUSTED_WIN_RATE_PRIOR_SPREAD, CO_PLAYED_KEPT, COIN_DEF_ID, NORMAL_TIER_A_FROM, NORMAL_TIER_BAND_HIGH,
    NORMAL_TIER_BAND_LOW, NORMAL_TIER_C_FROM, RADIANT_TIER_A_FROM, RADIANT_TIER_BAND_HIGH,
    RADIANT_TIER_BAND_LOW, RADIANT_TIER_C_FROM, ROLL_COIN_SIDES, ROLL_EXPECTED_SCALE, STATS_INTERVAL_Z,
    STATS_SHARE_PRECISION, TIER_A_FROM, TIER_BAND_HIGH, TIER_BAND_LOW, TIER_C_FROM, VARIANT_X_GROUP_FROM,
};
use crate::state::EngineError;
use crate::wire::catalog_types::{PLAYER_IDS, PerPlayer, PlayerId};
use crate::wire::codes::utf16_len;
use crate::wire::events::{GameOverReason, RollHit, Winner};
use crate::wire::string_union;

pub mod swing;
pub mod window;
pub use swing::*;
pub use window::*;
pub mod play_versions;
pub use play_versions::*;
pub mod hall_of_fame;
pub use hall_of_fame::*;
pub mod sparse;
pub use sparse::*;

// ---------------------------------------------------------------------------
// The record (R376)
// ---------------------------------------------------------------------------

string_union! {
    /// R376, R378: where a game was played. `live` is a match the server ran; `dev` is a game of an
    /// internal AI development run, which no live figure includes unless it is asked for.
    pub enum GameSource {
        Live = "live",
        Dev = "dev",
    }
}

/// R376, R378: every record source, in TS's order.
pub const GAME_SOURCES: &[GameSource] = GameSource::ALL;

string_union! {
    /// R257's three modes: the match type a record is filed under. Conquest is `bo3` on the wire.
    pub enum GameMode {
        Bo1 = "bo1",
        Bo3 = "bo3",
        Random = "random",
    }
}

/// R257's three modes, in TS's order.
pub const GAME_MODES: &[GameMode] = GameMode::ALL;

string_union! {
    /// R376: who chose a seat's moves.
    pub enum Pilot {
        Human = "human",
        Ai = "ai",
    }
}

/// R376: both pilots, in TS's order.
pub const PILOTS: &[Pilot] = Pilot::ALL;

/// §2.5's endings, as `gameOver` names them, for reading a record back. TS proved the list complete
/// with a type (`GameOverReasonsAreExhaustive`); here the test `game_over_reasons_are_exhaustive` does.
pub const GAME_OVER_REASONS: &[GameOverReason] = &[
    GameOverReason::HeroDeath,
    GameOverReason::BothHeroesDead,
    GameOverReason::Concede,
    GameOverReason::DrawAccepted,
    GameOverReason::TurnCap,
    GameOverReason::Disconnect,
    GameOverReason::MatchCeiling,
    GameOverReason::Voided,
    GameOverReason::AltWin,
    GameOverReason::WonByEffect,
    GameOverReason::VotedOut,
    GameOverReason::BothVotedOut,
    GameOverReason::Fled,
    GameOverReason::FledDecisive,
];

/// R376: what one seat's cards did in one game, as catalog ids.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct SeatSummary {
    /// The decklist the seat played.
    pub deck: Vec<String>,
    /// Its hand once both mulligans had resolved, as the first turn began: the cards it kept and its
    /// replacements (§2.1). Empty when the game ended before a turn began. R2089000: dealt cards
    /// alone, so The Coin and every other Created card (R943) are left out, as in `drawn` and `played`.
    pub opening: Vec<String>,
    /// Every card it drew into its hand after that, in order. A card burned or cast on its draw never reached the hand.
    pub drawn: Vec<String>,
    /// Every card it played from its hand, in order: a cast (§2.4, R70) is not a play from hand.
    pub played: Vec<String>,
    /// Turn number (1-indexed) each card in `played` was played on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub played_turns: Option<Vec<i32>>,
    /// R1147000: whether each card in `played` was Radiant as played, in the same order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub played_radiant: Option<Vec<bool>>,
    /// R5054000: the dealt cards this seat held Radiant in its hand at some point from its opening hand on,
    /// each once, in the order it first held one so: they entered the hand Radiant, or turned Radiant there.
    /// Present on every record written since, empty when there were none; absent from every record written
    /// before, whose seen games have no face.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub held_radiant: Option<Vec<String>>,
    /// R4672000: what was chosen for each card in `played`, in the same order, `None` for a play whose
    /// card offered no choice. Absent when no play had one, and from every record written before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub played_variants: Option<Vec<Option<PlayVariant>>>,
    /// R1256000: draws from an empty library this seat took.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub fatigue_draws: Option<i32>,
    /// R1256000: the nominal pre-Armor hits those draws dealt (their `amount`s added).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub fatigue_damage: Option<i32>,
    /// R1256000: Traps this seat set face-down from its hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub traps_set: Option<i32>,
    /// R1256000: Traps of this seat's that fired, whoever's effect fired them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub traps_fired: Option<i32>,
    /// R1256000: position switches by units this seat controlled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub position_switches: Option<i32>,
    /// R1256000: cards of this seat's that an effect made Radiant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub radiant_upgrades: Option<i32>,
    /// R2089000: the Created cards this seat made that were used, each instance once, at its first use
    /// by either seat: played from a hand, cast or put onto a field. Absent when there were none, and
    /// from every record written before the change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub created_used: Option<Vec<CreatedUse>>,
    /// R2089000: the Created cards this seat made that were never used, by catalog id, one per
    /// instance: the baseline of `created_used`. Absent when there were none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub created_unused: Option<Vec<String>>,
    /// R4672001: the card whose effect made each card in `created_unused`, in the same order, `None` for
    /// one a rule made (The Coin). Absent when every entry is `None`, and from every record written
    /// before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub created_unused_sources: Option<Vec<Option<MadeBy>>>,
    /// R2089000: the Created cards this seat played from its hand, whoever made them, every play, as
    /// `played` keeps the dealt ones; the quests count them with `played` (§14.9). Absent when none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub created_played: Option<Vec<CreatedUse>>,
    /// R4279000: the dealt cards an effect cast or summoned from this seat's own deck or hand, every time,
    /// none of them a play from the hand: cast on its draw (§2.4) or from the deck (§6.3), or summoned
    /// from the deck or the hand (M #87 Tatches the Totem, a Recruit). The statistics count each as
    /// played. Absent when there were none, and from every record written before the change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub cast_or_summoned: Option<Vec<CreatedUse>>,
    /// R3335001: the Starship Pieces that fused into this seat's Starships (§6.1), each fusion once. Absent when
    /// there were none, and from every record written before the count.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub starship_pieces_fused: Option<i32>,
    /// R3335001: the Starships this seat launched (§6.3). Absent when there were none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub starships_launched: Option<i32>,
    /// R4672002: every Discover-like choice this seat's cards asked of it, in order: the cards it offered
    /// and the ones picked. Absent when there were none, and from every record written before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub picks: Option<Vec<CardPick>>,
    /// R4552000: one row per turn the seat took, read at its start (`SwingTurn`), which the AI's fold
    /// writes (`crates/ai/src/swing_turns.rs`). Absent from every record written before it. No client
    /// reads it, so the web's types leave it out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub swing_turns: Option<Vec<SwingTurn>>,
}

/// R2089000: one use of a Created card: its catalog id, the turn (§2.5's counter) and whether it was
/// Radiant then (R1147000). R4279000: also a dealt card's cast or summon by an effect (`castOrSummoned`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct CreatedUse {
    pub card: String,
    pub turn: i32,
    pub radiant: bool,
    /// R4672000: what was chosen for this play or cast, when its card offered a choice and the seat it
    /// is listed under played it. Absent otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub variant: Option<PlayVariant>,
    /// R4672001: the card whose effect made this Created card, on a `createdUsed` entry; absent for one
    /// a rule made (The Coin), on the other lists, and on every record written before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub source: Option<MadeBy>,
}

/// R4672000: what was chosen for one play of a card that offered a choice: the Choose One options and
/// any other answer its own definition fixes (in the card's option order), the X paid (R65, R348), and
/// whether an Embiggen card was Embiggened (§6). Each part is absent when the card offered none.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct PlayVariant {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<String>>", optional))]
    pub modes: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub x: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub embiggened: Option<bool>,
    /// R4707000: what the play rolled, each roll of its card's table, coins or dice in the order rolled,
    /// a Recursion's casts' among them (R28). No part of its label: a play's rolls are no choice of its
    /// player's.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<RolledOutcome>>", optional))]
    pub rolled: Vec<RolledOutcome>,
}

string_union! {
    /// R4707001: what a card's rolled outcome is (`PublicRolledGroup.kind`): an entry of its table of
    /// effects, the coins of a flip, or a die's face; Extended stats heads each kind's rows apart, in this
    /// order.
    pub enum RolledKind {
        Effect = "effect",
        Coin = "coin",
        Die = "die",
    }
}

/// R4707000: the key of a die's outcome when it landed on a face its card checks for (`RollHit`), and when
/// it did not.
pub const ROLLED_HIT_KEY: &str = "hit";
pub const ROLLED_MISS_KEY: &str = "miss";

/// R4707000: one roll a play made, as the game record keeps it: which outcome of a fixed list came up, keyed
/// so a rewording splits no row. `card` is the card whose table, coins or dice they are (a Recursion's cast
/// names its own edition).
///  - `effect`: the places in the card's table of the entries rolled (`picked`, its clauses in `labels`), of
///    a table of `of` entries: one, or a Radiant Call to Chaos's three different ones (R423);
///  - `coin`: a batch of `coins` coins flipped at Lucky `lucky` (R1440), `heads` of them heads, the side a
///    coin's card takes as its better one;
///  - `die`: dice of `sides` faces rolled at Lucky `lucky`, the face each kept, and the faces its card
///    checks for when it checks any (`hit`, Dice of Doom's 67).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum RolledOutcome {
    Effect {
        card: String,
        picked: Vec<i32>,
        labels: Vec<String>,
        of: i32,
    },
    Coin {
        card: String,
        coins: i32,
        heads: i32,
        lucky: i32,
    },
    Die {
        card: String,
        sides: i32,
        lucky: i32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        hit: Option<RollHit>,
        kept: Vec<i32>,
    },
}

/// R4707001: the chance that one roll of `lucky` extra rolls, best kept, lands where one plain roll does
/// with chance `chance` (§6.1 Lucky, R1440: any of the 1 + X lands there).
fn lucky_chance(chance: f64, lucky: i32) -> f64 {
    let chance = chance.clamp(0.0, 1.0);
    // R5236020: below 0 every one of the 1 + |X| rolls must land there, the worst being kept.
    if lucky < 0 {
        return chance.powi(lucky.saturating_neg().saturating_add(1));
    }
    1.0 - (1.0 - chance).powi(lucky + 1)
}

/// R4707001: the chance of exactly `k` of `n` independent tries landing, each with chance `p`.
fn binomial(n: i32, k: i32, p: f64) -> f64 {
    let mut ways = 1.0;
    for i in 0..k {
        ways = ways * f64::from(n - i) / f64::from(i + 1);
    }
    ways * p.powi(k) * (1.0 - p).powi(n - k)
}

impl RolledOutcome {
    /// The card whose table, coins or dice they are.
    pub fn card(&self) -> &str {
        match self {
            RolledOutcome::Effect { card, .. }
            | RolledOutcome::Coin { card, .. }
            | RolledOutcome::Die { card, .. } => card,
        }
    }

    pub fn kind(&self) -> RolledKind {
        match self {
            RolledOutcome::Effect { .. } => RolledKind::Effect,
            RolledOutcome::Coin { .. } => RolledKind::Coin,
            RolledOutcome::Die { .. } => RolledKind::Die,
        }
    }

    /// R4707001: the group its outcomes are read against each other in, `<kind>:<card>` (`rolled_group`).
    pub fn group_key(&self) -> String {
        format!("{}{ROLLED_GROUP_JOIN}{}", self.kind().as_str(), self.card())
    }

    /// R4707001: the keys of the outcomes this roll came up with: each entry rolled, by its place; how many
    /// of the batch's coins landed heads, `<heads>/<coins>`; whether any die landed on its card's faces, or
    /// each die's face when its card checks none.
    pub fn came_up(&self) -> Vec<String> {
        match self {
            RolledOutcome::Effect { picked, .. } => picked.iter().map(i32::to_string).collect(),
            RolledOutcome::Coin { coins, heads, .. } => vec![format!("{heads}/{coins}")],
            RolledOutcome::Die {
                hit: Some(hit), kept, ..
            } => {
                let landed = kept.iter().any(|face| hit.holds(*face));
                vec![if landed { ROLLED_HIT_KEY } else { ROLLED_MISS_KEY }.to_string()]
            }
            RolledOutcome::Die { hit: None, kept, .. } => kept.iter().map(i32::to_string).collect(),
        }
    }

    /// R4707001: every outcome the roll could have come up with, `(key, label, expected)`: its words where
    /// the roll knows them, and how many times this roll was expected to come up with it, as its card's
    /// table predicts: one in N for an entry of a uniform table (three in ten for each on a Radiant Call to
    /// Chaos, R423), the binomial chance of a batch's heads with each coin's chance raised by Lucky, a
    /// die's chance of its card's faces raised by Lucky over its dice, a plain die's faces each one in its
    /// sides per die.
    pub fn outcomes(&self) -> Vec<(String, Option<String>, f64)> {
        match self {
            RolledOutcome::Effect {
                picked, labels, of, ..
            } => {
                let each = if *of > 0 {
                    picked.len() as f64 / f64::from(*of)
                } else {
                    0.0
                };
                (0..*of)
                    .map(|at| {
                        let label = picked
                            .iter()
                            .position(|place| *place == at)
                            .and_then(|index| labels.get(index))
                            .cloned();
                        (at.to_string(), label, each)
                    })
                    .collect()
            }
            RolledOutcome::Coin { coins, lucky, .. } => {
                let heads = lucky_chance(1.0 / f64::from(ROLL_COIN_SIDES), *lucky);
                (0..=*coins)
                    .map(|landed| {
                        let label = match (*coins, landed) {
                            (1, 1) => ROLLED_HEADS_LABEL.to_string(),
                            (1, _) => ROLLED_TAILS_LABEL.to_string(),
                            _ => format!("{landed} of {coins} heads"),
                        };
                        (
                            format!("{landed}/{coins}"),
                            Some(label),
                            binomial(*coins, landed, heads),
                        )
                    })
                    .collect()
            }
            RolledOutcome::Die {
                sides,
                lucky,
                hit: Some(hit),
                kept,
                ..
            } => {
                let faces = f64::from(hit.to - hit.from + 1).max(0.0);
                let each = if *sides > 0 {
                    lucky_chance(faces / f64::from(*sides), *lucky)
                } else {
                    0.0
                };
                let dice = i32::try_from(kept.len()).unwrap_or(i32::MAX);
                let landed = 1.0 - (1.0 - each).powi(dice);
                let (on, off) = if hit.from == hit.to {
                    (format!("Lands on {}", hit.from), format!("Misses {}", hit.from))
                } else {
                    (
                        format!("Lands {}–{}", hit.from, hit.to),
                        format!("Lands outside {}–{}", hit.from, hit.to),
                    )
                };
                vec![
                    (ROLLED_HIT_KEY.to_string(), Some(on), landed),
                    (ROLLED_MISS_KEY.to_string(), Some(off), 1.0 - landed),
                ]
            }
            RolledOutcome::Die {
                sides,
                hit: None,
                kept,
                ..
            } => {
                let each = if *sides > 0 {
                    kept.len() as f64 / f64::from(*sides)
                } else {
                    0.0
                };
                (1..=*sides)
                    .map(|face| (face.to_string(), Some(face.to_string()), each))
                    .collect()
            }
        }
    }
}

/// R4707001: how a rolled group's key joins its kind and its card (`RolledOutcome::group_key`).
pub const ROLLED_GROUP_JOIN: &str = ":";

/// R4707001: a single coin's two outcomes' words.
pub const ROLLED_HEADS_LABEL: &str = "Heads";
pub const ROLLED_TAILS_LABEL: &str = "Tails";

/// R4707001: a rolled group's kind and card, read off its key (`RolledOutcome::group_key`).
pub fn rolled_group(key: &str) -> Option<(RolledKind, &str)> {
    let (kind, card) = key.split_once(ROLLED_GROUP_JOIN)?;
    let kind = RolledKind::ALL.iter().find(|known| known.as_str() == kind)?;
    Some((*kind, card))
}

/// R4672003: how a variant's options are joined in its label.
pub const VARIANT_MODE_JOIN: &str = " + ";

/// R4672003: how a variant's parts are joined in its label.
pub const VARIANT_PART_JOIN: &str = ", ";

/// R4672003: the start of a variant label's X part, `X=<x>`.
pub const VARIANT_X_PREFIX: &str = "X=";

/// R4672003: a variant label's Embiggen part.
pub const VARIANT_EMBIGGENED: &str = "Embiggened";
pub const VARIANT_NOT_EMBIGGENED: &str = "Not Embiggened";

impl PlayVariant {
    /// R4672003: the key a variant is totalled under and the name it is printed with: its options, then
    /// `X=<x>`, then whether it was Embiggened.
    pub fn label(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if !self.modes.is_empty() {
            parts.push(self.modes.join(VARIANT_MODE_JOIN));
        }
        if let Some(x) = self.x {
            parts.push(format!("{VARIANT_X_PREFIX}{x}"));
        }
        if let Some(embiggened) = self.embiggened {
            parts.push(
                if embiggened {
                    VARIANT_EMBIGGENED
                } else {
                    VARIANT_NOT_EMBIGGENED
                }
                .to_string(),
            );
        }
        parts.join(VARIANT_PART_JOIN)
    }
}

/// R4672001: the card whose effect made a Created card: its catalog id and whether it ran its Radiant
/// face.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct MadeBy {
    pub card: String,
    pub radiant: bool,
}

/// R4672002: one Discover-like choice a card asked: the card that asked, the catalog ids it offered in
/// the order offered, and the ones picked.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct CardPick {
    pub source: MadeBy,
    pub offered: Vec<String>,
    pub picked: Vec<String>,
}

/// R376: a finished game, read off its replay by the engine's `summarize_game`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct GameSummary {
    /// The seat that took the first turn (§2.1: Player 1).
    pub first: PlayerId,
    pub winner: Winner,
    pub reason: GameOverReason,
    /// The player-turn counter at the end (§2.5).
    pub turns: i32,
    pub seats: PerPlayer<SeatSummary>,
}

/// R378: how a development record's id begins, and a live one's (a match id) never does.
pub const DEV_RECORD_ID_PREFIX: &str = "dev:";

/// R1284000: the start of a forced run's seed series. `cargo jackioh stats --force <id>`
/// files under `dev-force-<id>`, for `stats compare` and `stats report`, never for
/// `stats-import`.
pub const FORCED_SERIES_PREFIX: &str = "dev-force-";

/// R1284000: the forced series a development record was filed under, or `None` when it is
/// not a forced run's. A development id is `dev:<patch>:<series>:<n>`, so the series is the
/// middle; a record whose id is not shaped like one is not forced. The patch segment is not
/// compared to the record's patch, so a mistyped patch cannot hide a forced series.
pub fn forced_series(record: &GameRecord) -> Option<&str> {
    let rest = record.id.strip_prefix(DEV_RECORD_ID_PREFIX)?;
    let (_, after_patch) = rest.split_once(':')?;
    let (series, _) = after_patch.rsplit_once(':')?;
    series.starts_with(FORCED_SERIES_PREFIX).then_some(series)
}

/// R376: one game, filed by where, how and by whom it was played.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct GameRecord {
    /// Unique among records: a live game's match id, a development game's `dev:<patch>:<series>:<n>`.
    pub id: String,
    pub source: GameSource,
    pub mode: GameMode,
    /// R388's version of the cards the game was played with: the newest patch of the build that played it.
    pub patch: String,
    pub pilots: PerPlayer<Pilot>,
    pub game: GameSummary,
    /// R1367000: the build that played the game. Absent from a record written before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub build: Option<RecordBuild>,
}

/// R1367000: the build a game was played on, so an AI change can be split out of a patch's figures
/// without splitting the patch.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct RecordBuild {
    /// The git commit the server or tool that played the game was built from.
    pub commit: String,
    /// The AI generation (`crates/ai/generation.json`) that build holds, when the AI played a seat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub ai_generation: Option<i32>,
}

impl RecordBuild {
    /// R1367000: the build of a game played by a build of `commit` holding AI generation
    /// `generation`, which it names only when the AI played one of `pilots`. `None` without a commit.
    pub fn of(
        commit: Option<&str>,
        generation: Option<i32>,
        pilots: &PerPlayer<Pilot>,
    ) -> Option<RecordBuild> {
        let commit = commit.filter(|commit| !commit.is_empty())?;
        let ai_played = PLAYER_IDS.into_iter().any(|seat| pilots[seat] == Pilot::Ai);
        Some(RecordBuild {
            commit: commit.to_string(),
            ai_generation: generation.filter(|_| ai_played),
        })
    }
}

// ---------------------------------------------------------------------------
// Which records a query reads (R377, R378)
// ---------------------------------------------------------------------------

string_union! {
    /// R378: live data unless a development run is asked for by name; `all` is both.
    pub enum SourceFilter {
        Live = "live",
        Dev = "dev",
        All = "all",
    }
}

/// R378: every source filter, in TS's order.
pub const SOURCE_FILTERS: &[SourceFilter] = SourceFilter::ALL;

string_union! {
    /// R377: the seats a query counts. `unified` is every seat, human and AI combined.
    pub enum PilotFilter {
        Human = "human",
        Ai = "ai",
        Unified = "unified",
    }
}

/// R377: every pilot filter, in TS's order.
pub const PILOT_FILTERS: &[PilotFilter] = PilotFilter::ALL;

/// Any combination of match type, patch and pilot, over live data, development data or both.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct CardStatsFilter {
    pub source: SourceFilter,
    /// One match type, or null for every mode.
    pub mode: Option<GameMode>,
    /// One patch, or null for every patch.
    pub patch: Option<String>,
    pub pilot: PilotFilter,
}

/// R378: what a query reads when it names nothing: live games of every mode, patch and pilot.
pub const DEFAULT_CARD_STATS_FILTER: CardStatsFilter = CardStatsFilter {
    source: SourceFilter::Live,
    mode: None,
    patch: None,
    pilot: PilotFilter::Unified,
};

/// R377, R2777001: the match types a public figure counts: every mode, one of R257's three, or
/// Constructed, the two modes whose decks a player built (Best of 1 and Conquest), apart from the
/// dealt decks of All Random.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ModeFilter {
    #[default]
    All,
    Only(GameMode),
    Constructed,
}

impl ModeFilter {
    /// The modes it reads, as `CardStatsFilter::mode` names them: `None` for every mode.
    pub fn modes(self) -> &'static [Option<GameMode>] {
        match self {
            ModeFilter::All => &[None],
            ModeFilter::Only(GameMode::Bo1) => &[Some(GameMode::Bo1)],
            ModeFilter::Only(GameMode::Bo3) => &[Some(GameMode::Bo3)],
            ModeFilter::Only(GameMode::Random) => &[Some(GameMode::Random)],
            ModeFilter::Constructed => &[Some(GameMode::Bo1), Some(GameMode::Bo3)],
        }
    }

    /// Whether a record of `mode` counts.
    pub fn counts(self, mode: GameMode) -> bool {
        self.modes()
            .iter()
            .any(|wanted| wanted.is_none_or(|wanted| wanted == mode))
    }
}

impl From<Option<GameMode>> for ModeFilter {
    fn from(mode: Option<GameMode>) -> ModeFilter {
        mode.map_or(ModeFilter::All, ModeFilter::Only)
    }
}

/// The record sources a source filter reads. Only `dev` and `all` read a development run.
pub fn sources_of(source: SourceFilter) -> Vec<GameSource> {
    match source {
        SourceFilter::All => GAME_SOURCES.to_vec(),
        SourceFilter::Live => vec![GameSource::Live],
        SourceFilter::Dev => vec![GameSource::Dev],
    }
}

/// Whether a record is one the filter reads: its source, its mode and its patch. Pilots are per seat.
pub fn record_matches(record: &GameRecord, filter: &CardStatsFilter) -> bool {
    sources_of(filter.source).contains(&record.source)
        && filter.mode.is_none_or(|mode| record.mode == mode)
        && filter.patch.as_ref().is_none_or(|patch| record.patch == *patch)
}

// ---------------------------------------------------------------------------
// The breakdowns (R377)
// ---------------------------------------------------------------------------

/// Games, wins and draws for one breakdown of one card. A game is one deck in one game, so a game in
/// which both decks held the card counts once for each, and a draw is a game that was not won.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct Tally {
    pub games: i32,
    pub wins: i32,
    pub draws: i32,
}

impl Tally {
    /// No games: a breakdown nothing counted.
    pub fn is_empty(&self) -> bool {
        self.games == 0
    }
}

string_union! {
    /// R377's breakdowns, each over the decks that held the card:
    ///  - `inDeck`: every one of them;
    ///  - `openingHand`: the card was in the opening hand (`SeatSummary.opening`);
    ///  - `goingFirst` and `goingSecond`: the deck's seat took the first turn, or did not;
    ///  - `played`: the seat played the card from its hand at least once;
    ///  - `drawnNotPlayed`: the card reached the seat's hand — in the opening hand or by a later draw —
    ///    and the seat never played it. This is the played delta's baseline.
    pub enum Breakdown {
        InDeck = "inDeck",
        OpeningHand = "openingHand",
        GoingFirst = "goingFirst",
        GoingSecond = "goingSecond",
        Played = "played",
        DrawnNotPlayed = "drawnNotPlayed",
        PlayedRadiant = "playedRadiant",
        PlayedNormal = "playedNormal",
    }
}

/// R377's breakdowns, in column order.
pub const BREAKDOWNS: &[Breakdown] = Breakdown::ALL;

/// `{ card: string } & Record<Breakdown, Tally>`: one card's breakdowns.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct CardStats {
    pub card: String,
    pub in_deck: Tally,
    pub opening_hand: Tally,
    pub going_first: Tally,
    pub going_second: Tally,
    pub played: Tally,
    pub drawn_not_played: Tally,
    /// R1147000: played Radiant at least once.
    #[serde(default)]
    pub played_radiant: Tally,
    /// R1147000: played, never Radiant.
    #[serde(default)]
    pub played_normal: Tally,
    /// R5054000: seen (`seen`: played, cast or summoned, or reached the hand and never played) and Radiant at
    /// least once while seen: held Radiant in the hand, played Radiant, or cast or summoned Radiant. Counted
    /// only from the records that keep the face a card was seen on (`SeatSummary::held_radiant`), and absent
    /// while empty, so a total folded before it reads and is stored as before.
    #[serde(default, skip_serializing_if = "Tally::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Tally>", optional))]
    pub seen_radiant: Tally,
    /// R5054000: seen, never Radiant, from the same records.
    #[serde(default, skip_serializing_if = "Tally::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Tally>", optional))]
    pub seen_normal: Tally,
    /// R2089000: a seat made a Created copy of the card and used one. The four Created tallies are
    /// kept beside the deck's, under the same key, and read apart from them (`card_stats_of`'s
    /// `created`); each is absent while empty, so a deck row reads and is stored as before.
    #[serde(default, skip_serializing_if = "Tally::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Tally>", optional))]
    pub created_played: Tally,
    /// R2089000: a seat made Created copies of the card and used none.
    #[serde(default, skip_serializing_if = "Tally::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Tally>", optional))]
    pub created_not_played: Tally,
    /// R2089000: of `created_played`, a copy was Radiant at its first use.
    #[serde(default, skip_serializing_if = "Tally::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Tally>", optional))]
    pub created_played_radiant: Tally,
    /// R2089000: of `created_played`, none was.
    #[serde(default, skip_serializing_if = "Tally::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Tally>", optional))]
    pub created_played_normal: Tally,
    /// R4552001: the turns of the seats that held the card it was played on, acted on their field and
    /// acted against the other's, which its Swing and Decisiveness are read off. Absent while empty, and
    /// sent to no client.
    #[serde(default, skip_serializing_if = "Sparse::is_empty")]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub swing: Sparse<SwingTally>,
    /// R4552002: the same of the card's Created copies, kept beside the deck's as the four Created tallies
    /// are and read apart from them (`CreatedStats::of`).
    #[serde(default, skip_serializing_if = "Sparse::is_empty")]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub created_swing: Sparse<SwingTally>,
    /// R4672003: the card's variants, what its copies made and what they offered, kept beside the deck's
    /// tallies under the same key and read apart from them (`card_stats_of`'s `choices`). Absent while
    /// empty, so a total written before it, or with none, reads and is stored as before; no report a
    /// client reads carries it.
    #[serde(default, skip_serializing_if = "Sparse::is_empty")]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub choices: Sparse<CardChoices>,
}

/// R4672003: a tally split by a card's face: Radiant at that play (or when it made the card), or not.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct FaceTally {
    #[serde(default, skip_serializing_if = "Tally::is_empty")]
    pub radiant: Tally,
    #[serde(default, skip_serializing_if = "Tally::is_empty")]
    pub normal: Tally,
}

impl FaceTally {
    /// The tally of one face.
    pub fn face_mut(&mut self, radiant: bool) -> &mut Tally {
        if radiant {
            &mut self.radiant
        } else {
            &mut self.normal
        }
    }

    /// Both faces added.
    pub fn both(&self) -> Tally {
        let mut both = self.radiant;
        add_tally(&mut both, &self.normal);
        both
    }

    pub fn add(&mut self, other: &FaceTally) {
        add_tally(&mut self.radiant, &other.radiant);
        add_tally(&mut self.normal, &other.normal);
    }

    pub fn is_empty(&self) -> bool {
        self.radiant.is_empty() && self.normal.is_empty()
    }
}

/// R4672003: one card a Discover-like choice offered: the seat-games it was offered in, and those it
/// was picked in, each by the asking card's face.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct OfferTally {
    #[serde(default, skip_serializing_if = "FaceTally::is_empty")]
    pub offered: FaceTally,
    #[serde(default, skip_serializing_if = "FaceTally::is_empty")]
    pub picked: FaceTally,
}

impl OfferTally {
    pub fn add(&mut self, other: &OfferTally) {
        self.offered.add(&other.offered);
        self.picked.add(&other.picked);
    }

    pub fn is_empty(&self) -> bool {
        self.offered.is_empty() && self.picked.is_empty()
    }
}

/// R4707001: a count split by a card's face, as `FaceTally` splits a tally.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct FaceCount {
    #[serde(default, skip_serializing_if = "is_zero")]
    pub radiant: i64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub normal: i64,
}

fn is_zero(count: &i64) -> bool {
    *count == 0
}

impl FaceCount {
    /// The count of one face.
    pub fn face_mut(&mut self, radiant: bool) -> &mut i64 {
        if radiant {
            &mut self.radiant
        } else {
            &mut self.normal
        }
    }

    /// The count a face reads: both faces on All.
    pub fn on(&self, face: StatsFace) -> i64 {
        match face {
            StatsFace::All => self.radiant + self.normal,
            StatsFace::Normal => self.normal,
            StatsFace::Radiant => self.radiant,
        }
    }

    pub fn add(&mut self, other: &FaceCount) {
        self.radiant += other.radiant;
        self.normal += other.normal;
    }

    pub fn is_empty(&self) -> bool {
        self.radiant == 0 && self.normal == 0
    }
}

/// R4707001: one outcome of a card's rolled group: the seats that rolled it, a seat once a game; how many
/// times it came up and was expected to (in `ROLL_EXPECTED_SCALE`ths of a roll), over every roll; and its
/// words, the newest folded roll's.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct RolledTally {
    #[serde(default, skip_serializing_if = "FaceTally::is_empty")]
    pub games: FaceTally,
    #[serde(default, skip_serializing_if = "FaceCount::is_empty")]
    pub rolled: FaceCount,
    #[serde(default, skip_serializing_if = "FaceCount::is_empty")]
    pub expected: FaceCount,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

impl RolledTally {
    pub fn add(&mut self, other: &RolledTally) {
        self.games.add(&other.games);
        self.rolled.add(&other.rolled);
        self.expected.add(&other.expected);
        if other.label.is_some() {
            self.label.clone_from(&other.label);
        }
    }
}

/// R4707001: a card's rolled group (`RolledOutcome::group_key`): how many rolls it made, by face, and each
/// outcome's tally, by its key (`RolledOutcome::came_up`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct RollTally {
    #[serde(default, skip_serializing_if = "FaceCount::is_empty")]
    pub rolls: FaceCount,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub outcomes: IndexMap<String, RolledTally>,
}

impl RollTally {
    pub fn add(&mut self, other: &RollTally) {
        self.rolls.add(&other.rolls);
        for (key, tally) in &other.outcomes {
            self.outcomes.entry(key.clone()).or_default().add(tally);
        }
    }
}

/// R4672003: one card's choices, each a seat once a game: the seats that played it with each variant
/// (`PlayVariant::label`), the seats whose copy of it made each card, and the seat-games each card was
/// offered and picked in by its Discover-like choices. R4707001: and what its plays rolled, by group.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct CardChoices {
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub variants: IndexMap<String, FaceTally>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub outputs: IndexMap<String, FaceTally>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub offers: IndexMap<String, OfferTally>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub rolled: IndexMap<String, RollTally>,
}

impl CardChoices {
    pub fn add(&mut self, other: &CardChoices) {
        for (variant, tally) in &other.variants {
            self.variants.entry(variant.clone()).or_default().add(tally);
        }
        for (card, tally) in &other.outputs {
            self.outputs.entry(card.clone()).or_default().add(tally);
        }
        for (card, tally) in &other.offers {
            self.offers.entry(card.clone()).or_default().add(tally);
        }
        for (group, tally) in &other.rolled {
            self.rolled.entry(group.clone()).or_default().add(tally);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.variants.is_empty()
            && self.outputs.is_empty()
            && self.offers.is_empty()
            && self.rolled.is_empty()
    }

    /// Each list in key order, so two totals read back the same whatever order they were folded or
    /// stored in (Postgres keeps a jsonb object's keys in its own order).
    pub fn sort(&mut self) {
        self.variants.sort_keys();
        self.outputs.sort_keys();
        self.offers.sort_keys();
        self.rolled.sort_keys();
        for group in self.rolled.values_mut() {
            group.outcomes.sort_keys();
        }
    }
}

impl SparsePart for CardChoices {
    fn is_empty_part(&self) -> bool {
        self.is_empty()
    }

    fn add_part(&mut self, other: &Self) {
        self.add(other);
    }
}

/// R4672003: one card's choices in a report, by catalog id.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CardChoicesRow {
    pub card: String,
    #[serde(flatten)]
    pub choices: CardChoices,
}

/// R2089000: a Created card's figures, by its catalog id: over the seats that made a Created copy of
/// it, each seat once per game however many copies it made. `createdPlayed` against its baseline,
/// `createdNotPlayed`, makes the Created played delta (`created_played_delta`), and the used are split
/// by the face at first use as R1147000 splits a deck's plays.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct CreatedStats {
    pub card: String,
    pub created_played: Tally,
    pub created_not_played: Tally,
    pub created_played_radiant: Tally,
    pub created_played_normal: Tally,
    /// R4552002: the turns of the Created copies (`CardStats.created_swing`).
    #[serde(default, skip_serializing_if = "SwingTally::is_empty")]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub swing: SwingTally,
}

impl CreatedStats {
    /// The Created figures a card's totals hold.
    pub fn of(stats: &CardStats) -> CreatedStats {
        CreatedStats {
            card: stats.card.clone(),
            created_played: stats.created_played,
            created_not_played: stats.created_not_played,
            created_played_radiant: stats.created_played_radiant,
            created_played_normal: stats.created_played_normal,
            swing: stats.created_swing.get().cloned().unwrap_or_default(),
        }
    }

    /// The seats it counts: every one that made a copy, used or not.
    pub fn games(&self) -> i32 {
        self.created_played.games + self.created_not_played.games
    }

    /// R3070000, R4082000: the games of the seats that made a copy, used or not: what its win rate, its
    /// adjusted win rate and its tier read.
    pub fn made(&self) -> Tally {
        let mut made = self.created_played;
        add_tally(&mut made, &self.created_not_played);
        made
    }
}

/// `stats[breakdown]`.
impl Index<Breakdown> for CardStats {
    type Output = Tally;

    fn index(&self, breakdown: Breakdown) -> &Tally {
        match breakdown {
            Breakdown::InDeck => &self.in_deck,
            Breakdown::OpeningHand => &self.opening_hand,
            Breakdown::GoingFirst => &self.going_first,
            Breakdown::GoingSecond => &self.going_second,
            Breakdown::Played => &self.played,
            Breakdown::DrawnNotPlayed => &self.drawn_not_played,
            Breakdown::PlayedRadiant => &self.played_radiant,
            Breakdown::PlayedNormal => &self.played_normal,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct CardStatsReport {
    pub filter: CardStatsFilter,
    /// Records the filter read with at least one seat it counts.
    pub games: i32,
    /// Seats counted across them: the decks every card's figures are drawn from.
    pub decks: i32,
    /// One entry per card some counted deck held, by catalog id.
    pub cards: Vec<CardStats>,
    /// R2089000: one entry per card some counted seat made a Created copy of, by catalog id, apart
    /// from `cards`. Absent from a report written before it.
    #[serde(default)]
    pub created: Vec<CreatedStats>,
    /// R4672003: one entry per card some counted seat played with a variant, or whose copies made or
    /// offered a card, by catalog id. Absent when there is none; only the operators' CLIs fill it, so no
    /// report a client reads carries it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub choices: Vec<CardChoicesRow>,
}

fn empty_tally() -> Tally {
    Tally {
        games: 0,
        wins: 0,
        draws: 0,
    }
}

fn empty_stats(card: &str) -> CardStats {
    CardStats {
        card: card.to_string(),
        in_deck: empty_tally(),
        opening_hand: empty_tally(),
        going_first: empty_tally(),
        going_second: empty_tally(),
        played: empty_tally(),
        drawn_not_played: empty_tally(),
        played_radiant: empty_tally(),
        played_normal: empty_tally(),
        seen_radiant: empty_tally(),
        seen_normal: empty_tally(),
        created_played: empty_tally(),
        created_not_played: empty_tally(),
        created_played_radiant: empty_tally(),
        created_played_normal: empty_tally(),
        swing: Sparse::default(),
        created_swing: Sparse::default(),
        choices: Sparse::default(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Outcome {
    Win,
    Draw,
    Loss,
}

/// R1843004: the seat's result as the ladder reads it (`game_over::seat_outcome`): a fled game is the
/// fleer's win and the other seat's draw.
fn outcome_for(game: &GameSummary, seat: PlayerId) -> Outcome {
    match crate::game_over::seat_outcome(game.winner, game.reason, seat) {
        crate::game_over::SeatOutcome::Win => Outcome::Win,
        crate::game_over::SeatOutcome::Draw => Outcome::Draw,
        crate::game_over::SeatOutcome::Loss => Outcome::Loss,
    }
}

fn count(tally: &mut Tally, outcome: Outcome) {
    tally.games += 1;
    if outcome == Outcome::Win {
        tally.wins += 1;
    }
    if outcome == Outcome::Draw {
        tally.draws += 1;
    }
}

/// R377: every card's breakdowns over the records the filter reads. A card is counted by its catalog
/// id for the decks that held it, and a card no counted deck held has no entry. `cards` lists the ids
/// in catalog-id order. R2089000: a Created copy of a card is no dealt card, so it counts in `created`,
/// for the seat that made it, and never as the deck's card (a record written before the change still
/// counts the copies its seat played as the deck's).
///
/// R1044000: the records are folded into totals and the report read off them, as the server reads
/// the totals it keeps, so the two cannot count differently.
///
/// TS's `filter` defaulted to `DEFAULT_CARD_STATS_FILTER`; a caller passes `&DEFAULT_CARD_STATS_FILTER`.
pub fn card_stats(records: &[GameRecord], filter: &CardStatsFilter) -> CardStatsReport {
    let mut totals = StatsTotals::default();
    for record in records.iter().filter(|record| record_matches(record, filter)) {
        totals.fold(record, false);
    }
    card_stats_of(&totals, filter)
}

// ---------------------------------------------------------------------------
// The totals: the records folded (R1044000)
// ---------------------------------------------------------------------------

/// R1044000: a turn's or a co-played card's games and wins, as the card drill-down counts them: one
/// deck in one game, a draw a game not won.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct DrillCount {
    pub games: i64,
    pub wins: i64,
}

impl DrillCount {
    fn add(&mut self, other: &DrillCount) {
        self.games += other.games;
        self.wins += other.wins;
    }
}

/// R1044000: where two cards were first met in one deck, the records taken in id order: the record,
/// its seat (0 for p1, 1 for p2) and the other card's place among that seat's distinct cards. The
/// drill-down lists the co-played cards with the most games first and a tie in the order first met,
/// so the totals keep the earliest meeting. Ordered field by field, the id by its bytes, as the store
/// reads records (`order by id collate "C"`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct FirstMet {
    pub record: String,
    pub seat: u8,
    pub index: u32,
}

impl FirstMet {
    /// Keeps the earlier of this meeting and `(record, seat, index)`.
    pub fn keep_earlier(&mut self, record: &str, seat: u8, index: u32) {
        if (record, seat, index) < (self.record.as_str(), self.seat, self.index) {
            *self = FirstMet {
                record: record.to_string(),
                seat,
                index,
            };
        }
    }
}

/// R1044000: a card's games and wins with one other card in its deck, and where the two first met.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct CoCount {
    pub games: i64,
    pub wins: i64,
    pub first: FirstMet,
}

/// R4673001: one face's share of a card's drills: the games of the seats that played the card on that
/// face (R1147000's split, `playedRadiant` or `playedNormal`) by the turn it was played on and with each
/// card that shared its deck. Where two cards first met is the card's own (`CardTotal::co`), so a face
/// keeps counts alone. Folded from R4673001 on: totals folded before it hold none.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
pub struct FaceDrills {
    pub turns: IndexMap<i32, DrillCount>,
    pub co: IndexMap<String, DrillCount>,
}

impl FaceDrills {
    /// No turn and no co-played card counted.
    pub fn is_empty(&self) -> bool {
        self.turns.is_empty() && self.co.is_empty()
    }

    /// Adds `other`'s counts.
    fn add(&mut self, other: &FaceDrills) {
        for (turn, count) in &other.turns {
            self.turns.entry(*turn).or_default().add(count);
        }
        for (card, count) in &other.co {
            match self.co.get_mut(card) {
                None => {
                    self.co.insert(card.clone(), *count);
                }
                Some(held) => held.add(count),
            }
        }
    }
}

impl SparsePart for FaceDrills {
    fn is_empty_part(&self) -> bool {
        self.is_empty()
    }

    fn add_part(&mut self, other: &Self) {
        self.add(other);
    }
}

/// R1044000: one card's totals under one key: R377's breakdowns, and the drill-down's games by the
/// turn the card was played on and with each card that shared its deck. R4673001: the same drills of
/// the seats that played it Radiant, and of those that played it normal.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct CardTotal {
    pub stats: CardStats,
    pub turns: IndexMap<i32, DrillCount>,
    pub co: IndexMap<String, CoCount>,
    #[serde(default, skip_serializing_if = "Sparse::is_empty")]
    pub radiant: Sparse<FaceDrills>,
    #[serde(default, skip_serializing_if = "Sparse::is_empty")]
    pub normal: Sparse<FaceDrills>,
}

impl CardTotal {
    pub fn new(card: &str) -> CardTotal {
        CardTotal {
            stats: empty_stats(card),
            turns: IndexMap::new(),
            co: IndexMap::new(),
            radiant: Sparse::default(),
            normal: Sparse::default(),
        }
    }

    /// R4673001: a face's drills, `empty` for a face that counted none; `None` for All, whose drills are
    /// `turns` and `co`.
    pub fn face<'a>(&'a self, face: StatsFace, empty: &'a FaceDrills) -> Option<&'a FaceDrills> {
        match face {
            StatsFace::All => None,
            StatsFace::Normal => Some(self.normal.or(empty)),
            StatsFace::Radiant => Some(self.radiant.or(empty)),
        }
    }

    /// R4673001: a face's drills, to count into; `None` for All.
    pub fn face_mut(&mut self, face: StatsFace) -> Option<&mut FaceDrills> {
        match face {
            StatsFace::All => None,
            StatsFace::Normal => Some(self.normal.get_mut()),
            StatsFace::Radiant => Some(self.radiant.get_mut()),
        }
    }

    /// Adds `other`'s counts, each pair keeping its earlier first meeting.
    pub fn add(&mut self, other: &CardTotal) {
        add_stats(&mut self.stats, &other.stats);
        self.radiant.add(&other.radiant);
        self.normal.add(&other.normal);
        for (turn, count) in &other.turns {
            self.turns.entry(*turn).or_default().add(count);
        }
        for (card, count) in &other.co {
            match self.co.get_mut(card) {
                None => {
                    self.co.insert(card.clone(), count.clone());
                }
                Some(held) => {
                    held.games += count.games;
                    held.wins += count.wins;
                    held.first
                        .keep_earlier(&count.first.record, count.first.seat, count.first.index);
                }
            }
        }
        self.keep_co();
    }

    /// R5387000: keeps the `CO_PLAYED_KEPT` co-played cards with the most games, a tie in the order first
    /// met (the drill-down's order), and each face's counts of those alone, so a card's totals hold at
    /// most that many co-played cards however many cards it has shared a deck with. A card let go keeps
    /// nothing of its count; met again, it counts from then.
    pub fn keep_co(&mut self) {
        if self.co.len() <= CO_PLAYED_KEPT {
            return;
        }
        let mut ranked: Vec<(&String, &CoCount)> = self.co.iter().collect();
        ranked.sort_by(|a, b| b.1.games.cmp(&a.1.games).then_with(|| a.1.first.cmp(&b.1.first)));
        let kept: IndexSet<String> = ranked
            .into_iter()
            .take(CO_PLAYED_KEPT)
            .map(|(card, _)| card.clone())
            .collect();
        self.co.retain(|card, _| kept.contains(card));
        for face in [&mut self.radiant, &mut self.normal] {
            if face.get().is_some() {
                face.get_mut().co.retain(|card, _| kept.contains(card));
            }
        }
    }
}

/// R1044000: the seats a card total gathers: one patch, source and mode, and the seat's pilot.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
pub struct TotalsKey {
    pub patch: String,
    pub source: GameSource,
    pub mode: GameMode,
    pub pilot: Pilot,
}

/// R1044000: the records a record count gathers: one patch, source and mode, and both seats' pilots
/// (p1's, then p2's), from which a query's games and decks are read for any pilot filter.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
pub struct RecordsKey {
    pub patch: String,
    pub source: GameSource,
    pub mode: GameMode,
    pub pilots: (Pilot, Pilot),
}

/// R1044000: where a decklist was first seen, the records taken in id order: the record and its seat.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct FirstSeen {
    pub record: String,
    pub seat: u8,
}

/// R1044000 (R1454, R750000): one distinct decklist people took into a patch's live Best-of-1
/// games: the list as the first record held it, its sorted ids (which make two orderings one list),
/// its games and the games it won (a draw a game not won).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct ListTotal {
    pub deck: Vec<String>,
    pub key: Vec<String>,
    pub games: i64,
    pub wins: i64,
    pub first: FirstSeen,
}

impl ListTotal {
    /// Adds `other`'s games and wins; the list keeps the order of whichever was seen first.
    pub fn add(&mut self, other: &ListTotal) {
        self.games += other.games;
        self.wins += other.wins;
        if other.first < self.first {
            self.deck = other.deck.clone();
            self.first = other.first.clone();
        }
    }
}

/// R1994000: one key's whole games, which the game figures are read from: who won from which seat,
/// how the games ended and how long they ran, and R1256000's counts, both seats added, over the
/// records that carry them. They are kept apart from the records' detail, so R1044001's purge
/// leaves them whole.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct GameTotal {
    pub games: i64,
    /// Games nobody won.
    pub draws: i64,
    /// Games the seat that took the first turn won.
    pub first_wins: i64,
    /// Games per ending; an ending no game had is absent.
    pub reasons: IndexMap<GameOverReason, i64>,
    /// Games per turn counter at the end (§2.5).
    pub turns: IndexMap<i32, i64>,
    /// Games whose records carry all six of R1256000's counts on both seats: the sums below are
    /// over these alone.
    pub counted: i64,
    /// Counted games with a draw from an empty library.
    pub fatigue_games: i64,
    pub fatigue_damage: i64,
    pub traps_set: i64,
    pub traps_fired: i64,
    pub position_switches: i64,
    pub radiant_upgrades: i64,
    /// R4552001: every turn of the games whose records carry turn rows, per bucket (`swing_bucket`): the
    /// turns, `Σq` and `Σq²`, which an ordinary turn's gain is read off. Absent while empty.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub swing: SwingRows,
}

/// R1256000's counts of one game, both seats added.
#[derive(Clone, Copy, Default)]
struct GameCounts {
    fatigue_draws: i64,
    fatigue_damage: i64,
    traps_set: i64,
    traps_fired: i64,
    position_switches: i64,
    radiant_upgrades: i64,
}

/// R1256000: a game's counts, or `None` when either seat's record lacks one (written before them).
fn game_counts(game: &GameSummary) -> Option<GameCounts> {
    let mut sum = GameCounts::default();
    for seat in PLAYER_IDS {
        let seat = &game.seats[seat];
        sum.fatigue_draws += i64::from(seat.fatigue_draws?);
        sum.fatigue_damage += i64::from(seat.fatigue_damage?);
        sum.traps_set += i64::from(seat.traps_set?);
        sum.traps_fired += i64::from(seat.traps_fired?);
        sum.position_switches += i64::from(seat.position_switches?);
        sum.radiant_upgrades += i64::from(seat.radiant_upgrades?);
    }
    Some(sum)
}

impl GameTotal {
    /// R1994000: adds one game. A win is the seat the record names, so a fled game (R1843004) is the
    /// fleer's, as `stats report --games` always read it.
    fn count(&mut self, game: &GameSummary) {
        self.games += 1;
        self.draws += i64::from(game.winner == Winner::Draw);
        self.first_wins += i64::from(game.winner.player() == Some(game.first));
        *self.reasons.entry(game.reason).or_default() += 1;
        *self.turns.entry(game.turns).or_default() += 1;
        if let Some(counts) = game_counts(game) {
            self.counted += 1;
            self.fatigue_games += i64::from(counts.fatigue_draws > 0);
            self.fatigue_damage += counts.fatigue_damage;
            self.traps_set += counts.traps_set;
            self.traps_fired += counts.traps_fired;
            self.position_switches += counts.position_switches;
            self.radiant_upgrades += counts.radiant_upgrades;
        }
    }

    /// R1994000: adds `other`'s games, each ending's and each turn's entry by entry.
    pub fn add(&mut self, other: &GameTotal) {
        self.games += other.games;
        self.draws += other.draws;
        self.first_wins += other.first_wins;
        for (reason, games) in &other.reasons {
            *self.reasons.entry(*reason).or_default() += games;
        }
        for (turn, games) in &other.turns {
            *self.turns.entry(*turn).or_default() += games;
        }
        self.counted += other.counted;
        self.fatigue_games += other.fatigue_games;
        self.fatigue_damage += other.fatigue_damage;
        self.traps_set += other.traps_set;
        self.traps_fired += other.traps_fired;
        self.position_switches += other.position_switches;
        self.radiant_upgrades += other.radiant_upgrades;
        add_swing_rows(&mut self.swing, &other.swing);
    }
}

/// R1044000: records folded into the counts every card figure is read from. Adding is commutative
/// and associative, so records folded in any order, or in pieces and added, make the same totals.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StatsTotals {
    /// Records by patch, source, mode and both seats' pilots.
    pub records: IndexMap<RecordsKey, i64>,
    /// Each key's cards, by catalog id.
    pub cards: IndexMap<TotalsKey, IndexMap<String, CardTotal>>,
    /// Each patch's live Best-of-1 human decklists, by their sorted ids joined with commas.
    pub lists: IndexMap<String, IndexMap<String, ListTotal>>,
    /// R1994000: the whole games under each records key. A record folded before they were kept
    /// counts in `records` and not here.
    pub game_totals: IndexMap<RecordsKey, GameTotal>,
}

/// One breakdown added into another.
fn add_tally(into: &mut Tally, other: &Tally) {
    into.games += other.games;
    into.wins += other.wins;
    into.draws += other.draws;
}

/// Every breakdown of one card's figures added into another's.
pub fn add_stats(into: &mut CardStats, other: &CardStats) {
    add_tally(&mut into.in_deck, &other.in_deck);
    add_tally(&mut into.opening_hand, &other.opening_hand);
    add_tally(&mut into.going_first, &other.going_first);
    add_tally(&mut into.going_second, &other.going_second);
    add_tally(&mut into.played, &other.played);
    add_tally(&mut into.drawn_not_played, &other.drawn_not_played);
    add_tally(&mut into.played_radiant, &other.played_radiant);
    add_tally(&mut into.played_normal, &other.played_normal);
    add_tally(&mut into.seen_radiant, &other.seen_radiant);
    add_tally(&mut into.seen_normal, &other.seen_normal);
    add_tally(&mut into.created_played, &other.created_played);
    add_tally(&mut into.created_not_played, &other.created_not_played);
    add_tally(&mut into.created_played_radiant, &other.created_played_radiant);
    add_tally(&mut into.created_played_normal, &other.created_played_normal);
    into.swing.add(&other.swing);
    into.created_swing.add(&other.created_swing);
    into.choices.add(&other.choices);
}

/// R2089000: one Created card's figures added into another's.
pub fn add_created(into: &mut CreatedStats, other: &CreatedStats) {
    add_tally(&mut into.created_played, &other.created_played);
    add_tally(&mut into.created_not_played, &other.created_not_played);
    add_tally(&mut into.created_played_radiant, &other.created_played_radiant);
    add_tally(&mut into.created_played_normal, &other.created_played_normal);
    into.swing.add(&other.swing);
}

/// R4672003: one seat's choices in one game, each once: `(card, variant label, radiant)` for the cards
/// it played with a variant, and `(source, card, radiant)` for what its source cards made, offered and
/// picked, by the source's face. A record written before them has none.
/// R4707001: and every roll its plays made, `(card, roll, radiant)`, with `(card, group, outcome, radiant)`
/// for each outcome they came up with, each once.
#[derive(Default)]
struct SeatChoices<'a> {
    variants: IndexSet<(&'a str, String, bool)>,
    outputs: IndexSet<(&'a str, &'a str, bool)>,
    offered: IndexSet<(&'a str, &'a str, bool)>,
    picked: IndexSet<(&'a str, &'a str, bool)>,
    rolls: Vec<(&'a str, &'a RolledOutcome, bool)>,
    rolled: IndexSet<(&'a str, String, String, bool)>,
}

impl<'a> SeatChoices<'a> {
    /// A play's variant: its label, unless the play chose nothing (R4707000: its rolls alone), and its rolls.
    fn note(&mut self, card: &'a str, variant: &'a PlayVariant, radiant: bool) {
        let label = variant.label();
        if !label.is_empty() {
            self.variants.insert((card, label, radiant));
        }
        for roll in &variant.rolled {
            self.rolls.push((card, roll, radiant));
            for key in roll.came_up() {
                self.rolled.insert((card, roll.group_key(), key, radiant));
            }
        }
    }

    fn of(summary: &'a SeatSummary) -> SeatChoices<'a> {
        let mut choices = SeatChoices::default();
        // A play from the hand's variant, read only when every play has an entry and a face flag.
        if let (Some(variants), Some(flags)) = (&summary.played_variants, &summary.played_radiant)
            && variants.len() == summary.played.len()
            && flags.len() == summary.played.len()
        {
            for ((card, variant), radiant) in summary.played.iter().zip(variants).zip(flags) {
                if let Some(variant) = variant {
                    choices.note(card.as_str(), variant, *radiant);
                }
            }
        }
        for uses in [
            &summary.cast_or_summoned,
            &summary.created_used,
            &summary.created_played,
        ] {
            for used in uses.iter().flatten() {
                if let Some(variant) = &used.variant {
                    choices.note(used.card.as_str(), variant, used.radiant);
                }
            }
        }
        for used in summary.created_used.iter().flatten() {
            if let Some(source) = &used.source {
                choices
                    .outputs
                    .insert((source.card.as_str(), used.card.as_str(), source.radiant));
            }
        }
        // The unused cards' makers, read only when every one has an entry.
        if let (Some(unused), Some(sources)) = (&summary.created_unused, &summary.created_unused_sources)
            && unused.len() == sources.len()
        {
            for (card, source) in unused.iter().zip(sources) {
                if let Some(source) = source {
                    choices
                        .outputs
                        .insert((source.card.as_str(), card.as_str(), source.radiant));
                }
            }
        }
        for pick in summary.picks.iter().flatten() {
            let source = (pick.source.card.as_str(), pick.source.radiant);
            for card in &pick.offered {
                choices.offered.insert((source.0, card.as_str(), source.1));
            }
            for card in &pick.picked {
                choices.picked.insert((source.0, card.as_str(), source.1));
            }
        }
        choices
    }

    fn is_empty(&self) -> bool {
        self.variants.is_empty()
            && self.outputs.is_empty()
            && self.offered.is_empty()
            && self.picked.is_empty()
            && self.rolls.is_empty()
    }
}

/// R4672003: a card's choices among one key's cards, a total begun for it when it has none.
fn choices_of<'a>(cards: &'a mut IndexMap<String, CardTotal>, card: &str) -> &'a mut CardChoices {
    cards
        .entry(card.to_string())
        .or_insert_with(|| CardTotal::new(card))
        .stats
        .choices
        .get_mut()
}

/// A seat's place in `PLAYER_IDS`, as `FirstMet` and `FirstSeen` keep it.
fn seat_index(seat: PlayerId) -> u8 {
    match seat {
        PlayerId::P1 => 0,
        PlayerId::P2 => 1,
    }
}

impl StatsTotals {
    /// R1044000: adds one record. Each seat's cards go under its own pilot's key, counted as R377
    /// counts them. With `drills`, also each card's games by the turn it was played on and with each
    /// card that shared its deck, which the card drill-down reads; without, R377's breakdowns and the
    /// decklists alone, which are all `card_stats` reads. R1994000: the whole game goes under the
    /// records key either way.
    pub fn fold(&mut self, record: &GameRecord, drills: bool) {
        let records_key = RecordsKey {
            patch: record.patch.clone(),
            source: record.source,
            mode: record.mode,
            pilots: (record.pilots.p1, record.pilots.p2),
        };
        *self.records.entry(records_key.clone()).or_default() += 1;
        self.game_totals
            .entry(records_key)
            .or_default()
            .count(&record.game);

        for seat in PLAYER_IDS {
            let pilot = record.pilots[seat];
            let summary = &record.game.seats[seat];
            let outcome = outcome_for(&record.game, seat);
            let won = outcome == Outcome::Win;
            let opening: IndexSet<&str> = summary.opening.iter().map(String::as_str).collect();
            let in_hand: IndexSet<&str> = summary
                .opening
                .iter()
                .chain(summary.drawn.iter())
                .map(String::as_str)
                .collect();
            // R4279000: a dealt card an effect cast or summoned from the seat's deck or hand went into
            // play, so it counts as played: seen, and never among the never-drawn.
            let cast_or_summoned = summary.cast_or_summoned.as_deref().unwrap_or_default();
            let played: IndexSet<&str> = summary
                .played
                .iter()
                .map(String::as_str)
                .chain(cast_or_summoned.iter().map(|cast| cast.card.as_str()))
                .collect();
            let first = record.game.first == seat;
            // The turn of each play, read only when every play has one.
            let played_turns = summary
                .played_turns
                .as_ref()
                .filter(|turns| turns.len() == summary.played.len());
            // R1147000: cards played Radiant at least once, read only when every play from the hand has
            // a face flag (a seat with none needs none); R4279000: a cast or summon by its face then.
            let played_radiant: Option<IndexSet<&str>> = match &summary.played_radiant {
                Some(flags) if flags.len() == summary.played.len() => Some(
                    summary
                        .played
                        .iter()
                        .zip(flags.iter())
                        .filter_map(|(id, &radiant)| if radiant { Some(id.as_str()) } else { None })
                        .collect(),
                ),
                None if summary.played.is_empty() => Some(IndexSet::new()),
                _ => None,
            }
            .map(|mut radiant: IndexSet<&str>| {
                radiant.extend(
                    cast_or_summoned
                        .iter()
                        .filter(|cast| cast.radiant)
                        .map(|cast| cast.card.as_str()),
                );
                radiant
            });
            // R5054000: the cards the seat saw on their Radiant face, read only from a record that keeps the
            // cards it held Radiant: those, those it cast or summoned Radiant, and those played Radiant when
            // its plays carry face flags (a play from the hand on its Radiant face was held so, too).
            let seen_radiant: Option<IndexSet<&str>> = summary.held_radiant.as_ref().map(|held| {
                held.iter()
                    .map(String::as_str)
                    .chain(
                        cast_or_summoned
                            .iter()
                            .filter(|cast| cast.radiant)
                            .map(|cast| cast.card.as_str()),
                    )
                    .chain(played_radiant.iter().flatten().copied())
                    .collect()
            });

            let key = TotalsKey {
                patch: record.patch.clone(),
                source: record.source,
                mode: record.mode,
                pilot,
            };
            let deck: IndexSet<&str> = summary.deck.iter().map(String::as_str).collect();
            // R2089000: the Created cards the seat made, each once: used (Radiant at a first use, or
            // not), and made but never used. A record written before them has neither.
            let used: IndexSet<&str> = summary
                .created_used
                .iter()
                .flatten()
                .map(|used| used.card.as_str())
                .collect();
            let used_radiant: IndexSet<&str> = summary
                .created_used
                .iter()
                .flatten()
                .filter(|used| used.radiant)
                .map(|used| used.card.as_str())
                .collect();
            let unused: IndexSet<&str> = summary
                .created_unused
                .iter()
                .flatten()
                .map(String::as_str)
                .filter(|card| !used.contains(card))
                .collect();
            let choices = SeatChoices::of(summary);
            // A seat with no cards adds no key, as the store keeps no row for it.
            let mut none = IndexMap::new();
            let cards = if deck.is_empty() && used.is_empty() && unused.is_empty() && choices.is_empty() {
                &mut none
            } else {
                self.cards.entry(key).or_default()
            };
            for &card in &deck {
                let total = cards
                    .entry(card.to_string())
                    .or_insert_with(|| CardTotal::new(card));
                let stats = &mut total.stats;
                count(&mut stats.in_deck, outcome);
                if opening.contains(card) {
                    count(&mut stats.opening_hand, outcome);
                }
                count(
                    if first {
                        &mut stats.going_first
                    } else {
                        &mut stats.going_second
                    },
                    outcome,
                );
                if played.contains(card) {
                    count(&mut stats.played, outcome);
                    if let Some(radiant) = &played_radiant {
                        count(
                            if radiant.contains(card) {
                                &mut stats.played_radiant
                            } else {
                                &mut stats.played_normal
                            },
                            outcome,
                        );
                    }
                } else if in_hand.contains(card) {
                    count(&mut stats.drawn_not_played, outcome);
                }
                if let Some(radiant) = &seen_radiant
                    && (played.contains(card) || in_hand.contains(card))
                {
                    count(
                        if radiant.contains(card) {
                            &mut stats.seen_radiant
                        } else {
                            &mut stats.seen_normal
                        },
                        outcome,
                    );
                }
                if !drills {
                    continue;
                }
                // R4673001: the face the seat played the card on, as R1147000 counts it above: Radiant at
                // least once, or never. A seat that did not play it, or whose plays carry no face flags,
                // counts in neither face's drills.
                let face = played_radiant
                    .as_ref()
                    .filter(|_| played.contains(card))
                    .map(|radiant| {
                        if radiant.contains(card) {
                            StatsFace::Radiant
                        } else {
                            StatsFace::Normal
                        }
                    });

                // Each turn the card was played on counts the game once, a cast or summon's (R4279000)
                // among them.
                let mut turns_played_in_game: IndexSet<i32> = IndexSet::new();
                if let Some(played_turns) = played_turns {
                    for (index, played) in summary.played.iter().enumerate() {
                        if played == card
                            && let Some(turn) = played_turns.get(index).copied()
                            && turn > 0
                        {
                            turns_played_in_game.insert(turn);
                        }
                    }
                }
                for cast in cast_or_summoned {
                    if cast.card == card && cast.turn > 0 {
                        turns_played_in_game.insert(cast.turn);
                    }
                }
                if let Some(faced) = face.and_then(|face| total.face_mut(face)) {
                    let game = DrillCount {
                        games: 1,
                        wins: i64::from(won),
                    };
                    for &turn in &turns_played_in_game {
                        faced.turns.entry(turn).or_default().add(&game);
                    }
                    for &other in &deck {
                        if other == card {
                            continue;
                        }
                        match faced.co.get_mut(other) {
                            None => {
                                faced.co.insert(other.to_string(), game);
                            }
                            Some(held) => held.add(&game),
                        }
                    }
                }
                for turn in turns_played_in_game {
                    let tally = total.turns.entry(turn).or_default();
                    tally.games += 1;
                    tally.wins += i64::from(won);
                }

                for (index, &other) in deck.iter().enumerate() {
                    if other == card {
                        continue;
                    }
                    let index = u32::try_from(index).unwrap_or(u32::MAX);
                    match total.co.get_mut(other) {
                        None => {
                            let first = FirstMet {
                                record: record.id.clone(),
                                seat: seat_index(seat),
                                index,
                            };
                            total.co.insert(
                                other.to_string(),
                                CoCount {
                                    games: 1,
                                    wins: i64::from(won),
                                    first,
                                },
                            );
                        }
                        Some(held) => {
                            held.games += 1;
                            held.wins += i64::from(won);
                            held.first.keep_earlier(&record.id, seat_index(seat), index);
                        }
                    }
                }
                // R5387000: a card keeps its `CO_PLAYED_KEPT` partners with the most games.
                total.keep_co();
            }

            for &card in &used {
                let stats = &mut cards
                    .entry(card.to_string())
                    .or_insert_with(|| CardTotal::new(card))
                    .stats;
                count(&mut stats.created_played, outcome);
                count(
                    if used_radiant.contains(card) {
                        &mut stats.created_played_radiant
                    } else {
                        &mut stats.created_played_normal
                    },
                    outcome,
                );
            }
            for &card in &unused {
                let stats = &mut cards
                    .entry(card.to_string())
                    .or_insert_with(|| CardTotal::new(card))
                    .stats;
                count(&mut stats.created_not_played, outcome);
            }
            // R4672003: a played card's variants, and what a source card made and offered, each a seat
            // once a game by the face it had.
            for (card, variant, radiant) in &choices.variants {
                let tally = choices_of(cards, card)
                    .variants
                    .entry(variant.clone())
                    .or_default();
                count(tally.face_mut(*radiant), outcome);
            }
            for (source, made, radiant) in &choices.outputs {
                let tally = choices_of(cards, source)
                    .outputs
                    .entry(made.to_string())
                    .or_default();
                count(tally.face_mut(*radiant), outcome);
            }
            for (source, offered, radiant) in &choices.offered {
                let tally = choices_of(cards, source)
                    .offers
                    .entry(offered.to_string())
                    .or_default();
                count(tally.offered.face_mut(*radiant), outcome);
            }
            for (source, picked, radiant) in &choices.picked {
                let tally = choices_of(cards, source)
                    .offers
                    .entry(picked.to_string())
                    .or_default();
                count(tally.picked.face_mut(*radiant), outcome);
            }
            // R4707001: every roll a card's plays made, and the seats each outcome came up for, a seat once
            // a game by the face the card had.
            for (card, roll, radiant) in &choices.rolls {
                let group = choices_of(cards, card)
                    .rolled
                    .entry(roll.group_key())
                    .or_default();
                *group.rolls.face_mut(*radiant) += 1;
                for (key, label, expected) in roll.outcomes() {
                    let tally = group.outcomes.entry(key).or_default();
                    *tally.expected.face_mut(*radiant) +=
                        (expected * ROLL_EXPECTED_SCALE as f64).round() as i64;
                    if label.is_some() {
                        tally.label = label;
                    }
                }
                for key in roll.came_up() {
                    *group.outcomes.entry(key).or_default().rolled.face_mut(*radiant) += 1;
                }
            }
            for (card, group, key, radiant) in &choices.rolled {
                let tally = choices_of(cards, card)
                    .rolled
                    .entry(group.clone())
                    .or_default()
                    .outcomes
                    .entry(key.clone())
                    .or_default();
                count(tally.games.face_mut(*radiant), outcome);
            }

            // R1454, R750000: the lists people took into live Best-of-1 games.
            if record.source == GameSource::Live && record.mode == GameMode::Bo1 && pilot == Pilot::Human {
                let mut sorted = summary.deck.clone();
                sorted.sort();
                let joined = sorted.join(",");
                let list = ListTotal {
                    deck: summary.deck.clone(),
                    key: sorted,
                    games: 1,
                    wins: i64::from(won),
                    first: FirstSeen {
                        record: record.id.clone(),
                        seat: seat_index(seat),
                    },
                };
                let lists = self.lists.entry(record.patch.clone()).or_default();
                match lists.get_mut(&joined) {
                    None => {
                        lists.insert(joined, list);
                    }
                    Some(held) => held.add(&list),
                }
            }
        }
        // R4552000: the turn rows, when the record carries them.
        self.fold_swing(record);
    }

    /// R1044000: adds `other`'s totals into these.
    pub fn add(&mut self, other: &StatsTotals) {
        for (key, records) in &other.records {
            *self.records.entry(key.clone()).or_default() += records;
        }
        for (key, cards) in &other.cards {
            let held = self.cards.entry(key.clone()).or_default();
            for (card, total) in cards {
                match held.get_mut(card) {
                    None => {
                        held.insert(card.clone(), total.clone());
                    }
                    Some(mine) => mine.add(total),
                }
            }
        }
        for (patch, lists) in &other.lists {
            let held = self.lists.entry(patch.clone()).or_default();
            for (key, list) in lists {
                match held.get_mut(key) {
                    None => {
                        held.insert(key.clone(), list.clone());
                    }
                    Some(mine) => mine.add(list),
                }
            }
        }
        for (key, total) in &other.game_totals {
            self.game_totals.entry(key.clone()).or_default().add(total);
        }
    }

    /// R1044000: the totals of the sources, mode (or every mode) and patch (or every patch) given,
    /// each card's turn and co-played counts only with `drills`, their whole games (R1994000), and
    /// no decklists (`decklists` reads those).
    pub fn select(
        &self,
        sources: &[GameSource],
        mode: Option<GameMode>,
        patch: Option<&str>,
        drills: bool,
    ) -> StatsTotals {
        let wanted = |key_patch: &str, source: GameSource, key_mode: GameMode| {
            sources.contains(&source)
                && mode.is_none_or(|mode| key_mode == mode)
                && patch.is_none_or(|patch| key_patch == patch)
        };
        let records = self
            .records
            .iter()
            .filter(|(key, _)| wanted(&key.patch, key.source, key.mode))
            .map(|(key, records)| (key.clone(), *records))
            .collect();
        let cards = self
            .cards
            .iter()
            .filter(|(key, _)| wanted(&key.patch, key.source, key.mode))
            .map(|(key, cards)| {
                let cards = cards
                    .iter()
                    .map(|(card, total)| {
                        let total = if drills {
                            total.clone()
                        } else {
                            CardTotal {
                                stats: total.stats.clone(),
                                turns: IndexMap::new(),
                                co: IndexMap::new(),
                                radiant: Sparse::default(),
                                normal: Sparse::default(),
                            }
                        };
                        (card.clone(), total)
                    })
                    .collect();
                (key.clone(), cards)
            })
            .collect();
        let game_totals = self
            .game_totals
            .iter()
            .filter(|(key, _)| wanted(&key.patch, key.source, key.mode))
            .map(|(key, total)| (key.clone(), total.clone()))
            .collect();
        StatsTotals {
            records,
            cards,
            lists: IndexMap::new(),
            game_totals,
        }
    }

    /// R1044000 (R1454, R750000): a patch's live Best-of-1 human decklists, in the order the records
    /// first held them.
    pub fn decklists(&self, patch: &str) -> Vec<ListTotal> {
        let mut lists: Vec<ListTotal> = self
            .lists
            .get(patch)
            .map(|lists| lists.values().cloned().collect())
            .unwrap_or_default();
        lists.sort_by(|a, b| a.first.cmp(&b.first));
        lists
    }

    /// R654: a patch's live games, which the publication gate counts.
    pub fn live_games(&self, patch: &str) -> i64 {
        self.records
            .iter()
            .filter(|(key, _)| key.source == GameSource::Live && key.patch == patch)
            .map(|(_, records)| records)
            .sum()
    }

    /// R1973001: every record filed under `patch`, live and development alike.
    pub fn games(&self, patch: &str) -> i64 {
        self.records
            .iter()
            .filter(|(key, _)| key.patch == patch)
            .map(|(_, records)| records)
            .sum()
    }
}

/// Whether a pilot filter counts a seat with this pilot.
fn pilot_counts(filter: PilotFilter, pilot: Pilot) -> bool {
    filter == PilotFilter::Unified || pilot.as_str() == filter.as_str()
}

/// R377, R1044000: every card's breakdowns over the totals the filter reads, as `card_stats` counts
/// the records folded into them: the games are the records with a seat the filter counts, the decks
/// those seats, `cards` the cards some counted deck held, and (R2089000) `created` the cards some
/// counted seat made a Created copy of, each in catalog-id order.
pub fn card_stats_of(totals: &StatsTotals, filter: &CardStatsFilter) -> CardStatsReport {
    let sources = sources_of(filter.source);
    let wanted = |patch: &str, source: GameSource, mode: GameMode| {
        sources.contains(&source)
            && filter.mode.is_none_or(|wanted| mode == wanted)
            && filter.patch.as_ref().is_none_or(|wanted| patch == wanted)
    };
    let (mut games, mut decks) = (0i64, 0i64);
    for (key, records) in &totals.records {
        if !wanted(&key.patch, key.source, key.mode) {
            continue;
        }
        let seats = i64::from(pilot_counts(filter.pilot, key.pilots.0))
            + i64::from(pilot_counts(filter.pilot, key.pilots.1));
        if seats > 0 {
            games += records;
            decks += records * seats;
        }
    }

    let mut by_card: IndexMap<&str, CardStats> = IndexMap::new();
    for (key, cards) in &totals.cards {
        if !wanted(&key.patch, key.source, key.mode) || !pilot_counts(filter.pilot, key.pilot) {
            continue;
        }
        for (card, total) in cards {
            match by_card.get_mut(card.as_str()) {
                None => {
                    by_card.insert(card, total.stats.clone());
                }
                Some(held) => add_stats(held, &total.stats),
            }
        }
    }
    // R2089000: the Created figures apart from the deck's, and a deck row without them. A card no
    // counted deck held has no deck row.
    let mut cards: Vec<CardStats> = Vec::new();
    let mut created: Vec<CreatedStats> = Vec::new();
    let mut choices: Vec<CardChoicesRow> = Vec::new();
    for mut stats in by_card.into_values() {
        // R4672003: the choices apart from both, and neither row with them.
        let mut held = stats.choices.take();
        if !held.is_empty() {
            held.sort();
            choices.push(CardChoicesRow {
                card: stats.card.clone(),
                choices: held,
            });
        }
        let made = CreatedStats::of(&stats);
        if made.games() > 0 {
            created.push(made);
        }
        if stats.in_deck.games > 0 {
            stats.created_played = Tally::default();
            stats.created_not_played = Tally::default();
            stats.created_played_radiant = Tally::default();
            stats.created_played_normal = Tally::default();
            stats.created_swing = Sparse::default();
            cards.push(stats);
        }
    }
    // A stable sort by id (SURFACE §4.4.1; ids are ASCII, so `str::cmp` is JS's `<`).
    cards.sort_by(|a, b| a.card.cmp(&b.card));
    created.sort_by(|a, b| a.card.cmp(&b.card));
    choices.sort_by(|a, b| a.card.cmp(&b.card));
    CardStatsReport {
        filter: filter.clone(),
        games: i32::try_from(games).unwrap_or(i32::MAX),
        decks: i32::try_from(decks).unwrap_or(i32::MAX),
        cards,
        created,
        choices,
    }
}

/// R1044000: one card's drill-down over the totals a query counts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardDrill {
    /// Games by the turn the card was played on, in turn order.
    pub by_turn: Vec<(i32, DrillCount)>,
    /// The cards that shared its deck, most games first (ties in the order first met), at most the
    /// `top` asked for.
    pub co_played: Vec<(String, DrillCount)>,
}

/// R978000, R1044000: every card's drill-down over the totals whose key `counts`, each turn's and
/// each other card's counts summed across those keys and each pair keeping its earliest meeting, so
/// a tie lists in the order the records first met it, as counting the records themselves did.
/// R4673001: on All the card's drills, on Normal or Radiant those of the seats that played it on that
/// face (`CardTotal::face`), a tie among the co-played cards listed in the order the card first met
/// them on any face. Totals folded before R4673001 give a face no drills.
pub fn face_drills_of(
    totals: &StatsTotals,
    counts: impl Fn(&TotalsKey) -> bool,
    top: usize,
    face: StatsFace,
) -> IndexMap<String, CardDrill> {
    type Merged<'a> = (
        IndexMap<i32, DrillCount>,
        IndexMap<&'a str, (DrillCount, FirstMet)>,
    );
    let empty = FaceDrills::default();
    let mut merged: IndexMap<&str, Merged> = IndexMap::new();
    for (key, cards) in &totals.cards {
        if !counts(key) {
            continue;
        }
        for (card, total) in cards {
            let (turns, co) = merged.entry(card.as_str()).or_default();
            let faced = total.face(face, &empty);
            for (turn, count) in faced.map_or(&total.turns, |faced| &faced.turns) {
                turns.entry(*turn).or_default().add(count);
            }
            for (other, count) in &total.co {
                let pair = match faced {
                    None => DrillCount {
                        games: count.games,
                        wins: count.wins,
                    },
                    Some(faced) => match faced.co.get(other) {
                        Some(pair) => *pair,
                        None => continue,
                    },
                };
                match co.get_mut(other.as_str()) {
                    None => {
                        co.insert(other, (pair, count.first.clone()));
                    }
                    Some((held, first)) => {
                        held.add(&pair);
                        first.keep_earlier(&count.first.record, count.first.seat, count.first.index);
                    }
                }
            }
        }
    }
    merged
        .into_iter()
        .map(|(card, (turns, co))| {
            let mut by_turn: Vec<(i32, DrillCount)> = turns.into_iter().collect();
            by_turn.sort_by_key(|(turn, _)| *turn);
            let mut co_played: Vec<(&str, DrillCount, FirstMet)> = co
                .into_iter()
                .map(|(other, (count, first))| (other, count, first))
                .collect();
            co_played.sort_by(|a, b| b.1.games.cmp(&a.1.games).then_with(|| a.2.cmp(&b.2)));
            co_played.truncate(top);
            let co_played = co_played
                .into_iter()
                .map(|(other, count, _)| (other.to_string(), count))
                .collect();
            (card.to_string(), CardDrill { by_turn, co_played })
        })
        .collect()
}

/// Wins over games; `None` when there are no games, so an empty breakdown never reads as 0%.
pub fn win_rate(tally: &Tally) -> Option<f64> {
    if tally.games == 0 {
        None
    } else {
        Some(f64::from(tally.wins) / f64::from(tally.games))
    }
}

/// R377: the played delta, the played win rate minus the drawn-but-not-played win rate, as a fraction
/// (0.082 is 8.2 points). `None` when either side has no games.
pub fn played_delta(stats: &CardStats) -> Option<f64> {
    let played = win_rate(&stats.played)?;
    let baseline = win_rate(&stats.drawn_not_played)?;
    Some(played - baseline)
}

/// R2427000: the decks that held the card and never had it in hand: in deck less played less
/// drawn but not played, for games, wins and draws alike. Read off the totals, never stored.
pub fn not_drawn(stats: &CardStats) -> Tally {
    Tally {
        games: stats.in_deck.games - stats.played.games - stats.drawn_not_played.games,
        wins: stats.in_deck.wins - stats.played.wins - stats.drawn_not_played.wins,
        draws: stats.in_deck.draws - stats.played.draws - stats.drawn_not_played.draws,
    }
}

/// R2427000: the drawn delta, the drawn win rate (played and drawn but not played together) minus
/// the never-drawn win rate, as a fraction. `None` when either side has no games; the public
/// page's floor is the server's (R654).
pub fn drawn_delta(stats: &CardStats) -> Option<f64> {
    let drawn = win_rate(&seen(stats))?;
    let baseline = win_rate(&not_drawn(stats))?;
    Some(drawn - baseline)
}

/// R2777000: the games a card was seen in, its drawn games (played and drawn but not played together):
/// R2427000's drawn side, and under All Random the only games that count as the card's.
pub fn seen(stats: &CardStats) -> Tally {
    let mut seen = stats.played;
    add_tally(&mut seen, &stats.drawn_not_played);
    seen
}

/// R3950000: a card's play rate, how often it was played when seen: its played games over its seen games
/// (played, or drawn and never played; `seen`), in every mode. A card only a rule makes (R3070000), which
/// `made` names as the games a seat made one (`CreatedStats::made`), reads its used Created games over
/// them. `None` when it was never seen, so a card nobody held never reads as 0%.
pub fn play_rate(
    stats: Option<&CardStats>,
    created: Option<&CreatedStats>,
    made: Option<&Tally>,
) -> Option<f64> {
    let (played, seen_games) = match made {
        Some(made) => (
            created.map_or(0, |created| created.created_played.games),
            made.games,
        ),
        None => stats.map_or((0, 0), |stats| (stats.played.games, seen(stats).games)),
    };
    (seen_games > 0).then(|| f64::from(played) / f64::from(seen_games))
}

string_union! {
    /// R4673000: which of a card's faces its figures read, each against a field of its own:
    ///  - `all`: every seat, as R2777000 and R3022000 read the card (its seen games against its never-drawn);
    ///  - `normal`: the seats that played it and never on its Radiant face (R1147000's `playedNormal`);
    ///  - `radiant`: the seats that played it Radiant at least once (`playedRadiant`).
    ///
    /// A Created card's faces are its used copies' (R2089000's `createdPlayedNormal` and
    /// `createdPlayedRadiant`).
    pub enum StatsFace {
        All = "all",
        Normal = "normal",
        Radiant = "radiant",
    }
}

/// R3022000, R4673000: a face's balance band and its quarters, the floors `tier_in` reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TierBand {
    pub low: f64,
    pub high: f64,
    pub a_from: f64,
    pub c_from: f64,
}

impl TierBand {
    /// R3022000: All's band.
    pub const ALL: TierBand = TierBand {
        low: TIER_BAND_LOW,
        high: TIER_BAND_HIGH,
        a_from: TIER_A_FROM,
        c_from: TIER_C_FROM,
    };

    /// R4673000: the normal faces' band, its own constants.
    pub const NORMAL: TierBand = TierBand {
        low: NORMAL_TIER_BAND_LOW,
        high: NORMAL_TIER_BAND_HIGH,
        a_from: NORMAL_TIER_A_FROM,
        c_from: NORMAL_TIER_C_FROM,
    };

    /// R4673000: the Radiant faces' band, its own constants.
    pub const RADIANT: TierBand = TierBand {
        low: RADIANT_TIER_BAND_LOW,
        high: RADIANT_TIER_BAND_HIGH,
        a_from: RADIANT_TIER_A_FROM,
        c_from: RADIANT_TIER_C_FROM,
    };
}

impl StatsFace {
    /// R4673000: the band the face's tiers are read in.
    pub fn band(self) -> TierBand {
        match self {
            StatsFace::All => TierBand::ALL,
            StatsFace::Normal => TierBand::NORMAL,
            StatsFace::Radiant => TierBand::RADIANT,
        }
    }
}

/// R4673000: the games a face reads as the card's seen side: on All its seen games (`seen`). R5054000: on
/// Normal the seats that saw it and never Radiant, on Radiant those that saw it Radiant at least once, played
/// or not, so a win-more card's plays are not its whole face; a total folded before the records kept that face
/// has none.
pub fn face_side(stats: &CardStats, face: StatsFace) -> Tally {
    match face {
        StatsFace::All => seen(stats),
        StatsFace::Normal => stats.seen_normal,
        StatsFace::Radiant => stats.seen_radiant,
    }
}

/// R4673000: the games a face reads of a Created card: on All every seat that made a copy
/// (`CreatedStats::made`), on Normal or Radiant the seats that used one on that face (R2089000).
pub fn created_face_side(stats: &CreatedStats, face: StatsFace) -> Tally {
    match face {
        StatsFace::All => stats.made(),
        StatsFace::Normal => stats.created_played_normal,
        StatsFace::Radiant => stats.created_played_radiant,
    }
}

/// R3022000: what a card's adjusted win rate is read against: the field of cards it is measured beside.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StatsField {
    /// The field's mean drawn delta, as a fraction: the delta an average card shows, which reads as an
    /// even game. Games in which a deck sees more of its cards are not an even split of wins, so it need
    /// not be 0.
    pub center: f64,
    /// τ: the spread (one standard deviation) of real card lifts, as a fraction.
    pub spread: f64,
    /// The cards `center` and `spread` were read from; 0 for `StatsField::PRIOR`.
    pub cards: usize,
    /// R3070000: the average deck's win rate, as a fraction: the average card's in-deck win rate over every
    /// card the field was given, a draw a game not won. A card read against it (`held_posterior`) is one
    /// with too few never-drawn games for its drawn delta.
    pub baseline: f64,
    /// R3070000: the never-drawn games a card's drawn delta needs, at least 1; with fewer, the card is read
    /// against `baseline`. The page's floor (R2427000), passed in, as the floor is the page's (R654).
    pub drawn_floor: i32,
}

impl StatsField {
    /// R2777000's field, kept below `ADJUSTED_FIELD_MIN_CARDS`: a drawn delta of 0 reads an even game, and
    /// real lifts spread `ADJUSTED_WIN_RATE_PRIOR_SPREAD`. R3070000: a card never undrawn is read against
    /// an even game.
    pub const PRIOR: StatsField = StatsField {
        center: 0.0,
        spread: ADJUSTED_WIN_RATE_PRIOR_SPREAD,
        cards: 0,
        baseline: ADJUSTED_WIN_RATE_CENTER,
        drawn_floor: 1,
    };
}

/// R3022000: the field read from the cards' drawn deltas by DerSimonian and Laird's random-effects
/// estimate. Each card with games on both sides gives its delta `d` and that delta's sampling variance
/// `v` (`delta_noise`); with `w = 1/v`, the fixed-effect mean is `Σw·d / Σw`, Cochran's
/// `Q = Σw·(d − mean)²`, and `τ² = (Q − (k − 1)) / (Σw − Σw²/Σw)`, at least
/// `ADJUSTED_FIELD_SPREAD_FLOOR²`. The centre is then `Σw*·d / Σw*`, `w* = 1/(v + τ²)`. With fewer than
/// `ADJUSTED_FIELD_MIN_CARDS` such cards it keeps `StatsField::PRIOR`'s centre and spread. The cards'
/// deltas share games, which the estimate ignores: a card shares about one game in twenty-five with
/// another.
///
/// R3070000: only a card with `drawn_floor` games on both sides (at least 1) gives a delta, and every card
/// given counts toward `baseline`, the average card's in-deck win rate (an even game when none has a game).
pub fn stats_field<'a>(cards: impl IntoIterator<Item = &'a CardStats>, drawn_floor: i32) -> StatsField {
    face_stats_field(cards, StatsFace::All, drawn_floor)
}

/// R4673000: `stats_field` over one face: each card's delta is its face's win rate (`face_side`) less its
/// never-drawn games', from the cards with `drawn_floor` games on both sides, so the face has a centre and a
/// spread of its own. The centre takes in what every card's face shares: a play's selection over a mere
/// draw and, on Radiant, the seat's having upgraded. Below `ADJUSTED_FIELD_MIN_CARDS` such cards it keeps
/// `StatsField::PRIOR`'s centre and spread, as All does; `baseline` is the average deck's either way.
pub fn face_stats_field<'a>(
    cards: impl IntoIterator<Item = &'a CardStats>,
    face: StatsFace,
    drawn_floor: i32,
) -> StatsField {
    let drawn_floor = drawn_floor.max(1);
    let mut held = Tally::default();
    let lifts: Vec<(f64, f64)> = cards
        .into_iter()
        .filter_map(|stats| {
            add_tally(&mut held, &stats.in_deck);
            let seen = face_side(stats, face);
            let never = not_drawn(stats);
            if seen.games < drawn_floor || never.games < drawn_floor {
                return None;
            }
            let delta = win_rate(&seen)? - win_rate(&never)?;
            Some((delta, delta_noise(&seen, &never)))
        })
        .collect();
    let baseline = win_rate(&held).unwrap_or(ADJUSTED_WIN_RATE_CENTER);
    field_of_lifts(&lifts, baseline, drawn_floor)
}

/// R3022000: the field of `(lift, noise)` pairs: their random-effects centre and spread, or
/// `StatsField::PRIOR`'s below `ADJUSTED_FIELD_MIN_CARDS` pairs, with `baseline` and `drawn_floor` as given.
fn field_of_lifts(lifts: &[(f64, f64)], baseline: f64, drawn_floor: i32) -> StatsField {
    if lifts.len() < ADJUSTED_FIELD_MIN_CARDS {
        return StatsField {
            baseline,
            drawn_floor,
            ..StatsField::PRIOR
        };
    }
    let (center, spread_squared) = random_effects(lifts);
    StatsField {
        center,
        spread: spread_squared.sqrt(),
        cards: lifts.len(),
        baseline,
        drawn_floor,
    }
}

/// R3022000: DerSimonian and Laird's random-effects estimate over `(lift, noise)` pairs, `noise` each lift's
/// sampling variance: `(centre, τ²)`, τ² at least `ADJUSTED_FIELD_SPREAD_FLOOR²`. `lifts` holds at least
/// `ADJUSTED_FIELD_MIN_CARDS` pairs.
fn random_effects(lifts: &[(f64, f64)]) -> (f64, f64) {
    let weights: f64 = lifts.iter().map(|(_, noise)| 1.0 / noise).sum();
    let squares: f64 = lifts.iter().map(|(_, noise)| 1.0 / (noise * noise)).sum();
    let fixed = lifts.iter().map(|(delta, noise)| delta / noise).sum::<f64>() / weights;
    let q: f64 = lifts
        .iter()
        .map(|(delta, noise)| (delta - fixed) * (delta - fixed) / noise)
        .sum();
    let excess = q - (lifts.len() - 1) as f64;
    let floor = ADJUSTED_FIELD_SPREAD_FLOOR * ADJUSTED_FIELD_SPREAD_FLOOR;
    let spread_squared = (excess / (weights - squares / weights)).max(floor);
    let shared = |noise: f64| 1.0 / (noise + spread_squared);
    let center = lifts
        .iter()
        .map(|(delta, noise)| delta * shared(*noise))
        .sum::<f64>()
        / lifts.iter().map(|(_, noise)| shared(*noise)).sum::<f64>();
    (center, spread_squared)
}

/// R2777000: the drawn delta's sampling variance at its widest,
/// `p(1 − p) · (1/seen + 1/never drawn)` at `p = ADJUSTED_WIN_RATE_CENTER`. Both sides must have games.
fn delta_noise(seen: &Tally, never: &Tally) -> f64 {
    let game_variance = ADJUSTED_WIN_RATE_CENTER * (1.0 - ADJUSTED_WIN_RATE_CENTER);
    game_variance * (1.0 / f64::from(seen.games) + 1.0 / f64::from(never.games))
}

/// R2777000, R3022000: the adjusted win rate, as a fraction. The drawn delta (R2427000) is how far seeing
/// the card moves its deck's win rate; this keeps as much of its distance from the field's centre as the
/// card's own games let a reader believe, and reads it from an even game:
/// `ADJUSTED_WIN_RATE_CENTER + weight · (delta − field.center)`, where `weight = τ² / (τ² + SE²)`, `τ` is
/// `field.spread` and `SE²` the delta's sampling variance at its widest (`delta_noise`). It is the
/// posterior mean of a card's lift under a normal prior of spread `τ` about the field's centre, so a
/// few games' swing is mostly discounted and many games' is mostly kept, and an average card reads an
/// even game. `StatsField::PRIOR` gives R2777000's own figure. R3070000: a card with fewer than
/// `field.drawn_floor` never-drawn games is read against the average deck instead (`held_posterior`).
/// `None` when it was never seen.
pub fn adjusted_win_rate(stats: &CardStats, field: &StatsField) -> Option<f64> {
    adjusted_posterior(stats, field).map(|(mean, _)| mean)
}

/// R2895000: the 95% interval of the adjusted win rate, `(low, high)` as fractions: R2777000's posterior,
/// `adjusted ± STATS_INTERVAL_Z · √(weight · SE²)`, its variance `weight · SE²` being `τ²·SE² / (τ² + SE²)`.
/// It is never wider than `± STATS_INTERVAL_Z · τ` and narrows to the drawn delta's own `± z · SE` as the
/// games pile up. A credible interval under the field's prior, not a frequentist one. `None` when the
/// adjusted win rate is.
pub fn adjusted_interval(stats: &CardStats, field: &StatsField) -> Option<(f64, f64)> {
    let (mean, variance) = adjusted_posterior(stats, field)?;
    let half = STATS_INTERVAL_Z * variance.sqrt();
    Some((mean - half, mean + half))
}

/// R2777000, R2895000, R3022000: the posterior of a card's lift read from an even game, `(mean, variance)`.
/// R3070000: with fewer than `field.drawn_floor` never-drawn games, `held_posterior` of its seen games.
fn adjusted_posterior(stats: &CardStats, field: &StatsField) -> Option<(f64, f64)> {
    face_posterior(stats, StatsFace::All, field)
}

/// R4673000: `adjusted_posterior` on one face, its seen side `face_side` and `field` that face's
/// (`face_stats_field`). A face with fewer than `field.drawn_floor` never-drawn games has no posterior:
/// R3070000's reading against the average deck would read the play's selection as the face's strength.
fn face_posterior(stats: &CardStats, face: StatsFace, field: &StatsField) -> Option<(f64, f64)> {
    let seen = face_side(stats, face);
    let never = not_drawn(stats);
    if never.games < field.drawn_floor.max(1) {
        return match face {
            StatsFace::All => held_posterior(&seen, field),
            StatsFace::Normal | StatsFace::Radiant => None,
        };
    }
    lift_posterior(&seen, &never, field)
}

/// R2777000: the posterior of a lift read from an even game, `(mean, variance)`: `seen`'s win rate less
/// `never`'s kept in the share `τ²/(τ² + SE²)` about `field.center`. `None` when either side has no games.
fn lift_posterior(seen: &Tally, never: &Tally, field: &StatsField) -> Option<(f64, f64)> {
    let delta = win_rate(seen)? - win_rate(never)?;
    let noise = delta_noise(seen, never);
    let prior = field.spread * field.spread;
    let weight = prior / (prior + noise);
    Some((
        ADJUSTED_WIN_RATE_CENTER + weight * (delta - field.center),
        weight * noise,
    ))
}

/// R3070000: the posterior of the lift of a card its seats always had in hand, read from an even game,
/// `(mean, variance)`: the win rate of `games` (the seats that saw it, or for the Dormant Starship the
/// seats that made one) less the average deck's (`field.baseline`), kept in the share `τ² / (τ² + SE²)`
/// with `SE² = p(1 − p) / games` at `p = ADJUSTED_WIN_RATE_CENTER`: the seen side's variance alone, as
/// the baseline is read over every deck. `None` when `games` has none.
pub fn held_posterior(games: &Tally, field: &StatsField) -> Option<(f64, f64)> {
    let rate = win_rate(games)?;
    let noise = held_noise(games);
    let prior = field.spread * field.spread;
    let weight = prior / (prior + noise);
    Some((
        ADJUSTED_WIN_RATE_CENTER + weight * (rate - field.baseline),
        weight * noise,
    ))
}

/// R3070000: the sampling variance of a win rate over `games` read against a baseline of every deck,
/// `p(1 − p) / games` at `p = ADJUSTED_WIN_RATE_CENTER`. `games` must have games.
fn held_noise(games: &Tally) -> f64 {
    ADJUSTED_WIN_RATE_CENTER * (1.0 - ADJUSTED_WIN_RATE_CENTER) / f64::from(games.games)
}

/// R3070000: `held_posterior` as a page shows it: the adjusted win rate and its 95% range,
/// `(rate, (low, high))`, the range R2895000's at `STATS_INTERVAL_Z`.
pub fn held_adjusted(games: &Tally, field: &StatsField) -> Option<(f64, (f64, f64))> {
    let (mean, variance) = held_posterior(games, field)?;
    let half = STATS_INTERVAL_Z * variance.sqrt();
    Some((mean, (mean - half, mean + half)))
}

/// R4673000: a card's adjusted win rate on one face and its 95% range, `(rate, (low, high))`, read as
/// R2777000 reads the card against that face's field (`face_stats_field`): `ADJUSTED_WIN_RATE_CENTER +
/// τ²/(τ² + SE²) · (delta − center)`, the range R2895000's. On All it is `adjusted_win_rate` and
/// `adjusted_interval`. `None` when the face has no games, or (on a face) too few never-drawn games.
pub fn face_adjusted(stats: &CardStats, face: StatsFace, field: &StatsField) -> Option<(f64, (f64, f64))> {
    let (mean, variance) = face_posterior(stats, face, field)?;
    let half = STATS_INTERVAL_Z * variance.sqrt();
    Some((mean, (mean - half, mean + half)))
}

/// R4673000: the Radiant gap, a card's Radiant adjusted win rate less its Normal one, each `(rate, (low,
/// high))` on its own face's centred scale, with its 95% range: the gap `± √(h_n² + h_r²)`, each `h` the
/// half-width of a face's range. Above 0, the card's Radiant face gains more over its normal face than a
/// typical card's does. The two variances are summed as if the faces were independent; they share the
/// card's never-drawn games, so the range is a little wide, never narrow.
pub fn radiant_gap(normal: (f64, (f64, f64)), radiant: (f64, (f64, f64))) -> (f64, (f64, f64)) {
    let gap = radiant.0 - normal.0;
    let half = |(_, (low, high)): (f64, (f64, f64))| (high - low) / 2.0;
    let spread = half(normal).hypot(half(radiant));
    (gap, (gap - spread, gap + spread))
}

string_union! {
    /// R4676000: the kinds of choice Extended stats splits a card's variants (R4672000) by, in the order it
    /// shows them:
    ///  - `mode`: the options chosen with the play (its Choose One options and its own prompts' answers), each
    ///    set of options one row, so a "choose two" is one row per pair;
    ///  - `x`: the X paid, every X from `VARIANT_X_GROUP_FROM` up one row;
    ///  - `embiggen`: Embiggened or not.
    pub enum VariantKind {
        Mode = "mode",
        X = "x",
        Embiggen = "embiggen",
    }
}

/// R4676000: the key of the row every X from `VARIANT_X_GROUP_FROM` up is counted in.
pub const VARIANT_X_GROUP_KEY: &str = "top";

/// R4676000: the keys of the Embiggen rows.
pub const VARIANT_EMBIGGENED_KEY: &str = "embiggened";
pub const VARIANT_NOT_EMBIGGENED_KEY: &str = "notEmbiggened";

/// R4676000: one row of a card's choices: its kind, its key (the options as recorded, the X paid or
/// `VARIANT_X_GROUP_KEY`, or an Embiggen key), the words a page shows, and the seats that played the card
/// with it, by face. A seat that played two variants of one row's kind with the same part (two Choose One
/// options at the same X, say) counts once in each of its labels, so the row adds both, as R4672003 already
/// counts a seat in each of its variants.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VariantRow {
    pub kind: VariantKind,
    pub key: String,
    pub label: String,
    pub games: FaceTally,
}

impl VariantRow {
    /// R4676000: a `mode` row's options as recorded, one or a "choose two"'s pair (its key joins them with
    /// `VARIANT_MODE_JOIN`, as `PlayVariant::label` does), for a page to name in the card's own words; none
    /// for the other kinds.
    pub fn options(&self) -> Vec<String> {
        match self.kind {
            VariantKind::Mode => self.key.split(VARIANT_MODE_JOIN).map(str::to_string).collect(),
            VariantKind::X | VariantKind::Embiggen => Vec::new(),
        }
    }
}

impl FaceTally {
    /// R4676000: the seats a face reads: both faces on All.
    pub fn on(&self, face: StatsFace) -> Tally {
        match face {
            StatsFace::All => self.both(),
            StatsFace::Normal => self.normal,
            StatsFace::Radiant => self.radiant,
        }
    }
}

/// R4676000: a variant label's parts (`PlayVariant::label`), read from its end, `(kind, key, label)`: an
/// Embiggen word, then `X=<x>`, and what is left is the options.
fn variant_parts(label: &str) -> Vec<(VariantKind, String, String)> {
    let mut parts = Vec::new();
    let mut rest = label;
    let take = |rest: &mut &str, word: &str| -> bool {
        let Some(head) = rest.strip_suffix(word) else {
            return false;
        };
        if head.is_empty() || head.ends_with(VARIANT_PART_JOIN) {
            *rest = head.strip_suffix(VARIANT_PART_JOIN).unwrap_or(head);
            true
        } else {
            false
        }
    };
    if take(&mut rest, VARIANT_NOT_EMBIGGENED) {
        parts.push((
            VariantKind::Embiggen,
            VARIANT_NOT_EMBIGGENED_KEY.to_string(),
            VARIANT_NOT_EMBIGGENED.to_string(),
        ));
    } else if take(&mut rest, VARIANT_EMBIGGENED) {
        parts.push((
            VariantKind::Embiggen,
            VARIANT_EMBIGGENED_KEY.to_string(),
            VARIANT_EMBIGGENED.to_string(),
        ));
    }
    let (head, last) = match rest.rsplit_once(VARIANT_PART_JOIN) {
        Some((head, last)) => (head, last),
        None => ("", rest),
    };
    if let Some(x) = last
        .strip_prefix(VARIANT_X_PREFIX)
        .and_then(|x| x.parse::<i32>().ok())
    {
        parts.push(if x >= VARIANT_X_GROUP_FROM {
            (
                VariantKind::X,
                VARIANT_X_GROUP_KEY.to_string(),
                format!("X ≥ {VARIANT_X_GROUP_FROM}"),
            )
        } else {
            (VariantKind::X, x.to_string(), format!("X = {x}"))
        });
        rest = head;
    }
    if !rest.is_empty() {
        parts.push((VariantKind::Mode, rest.to_string(), rest.to_string()));
    }
    parts
}

/// R4676000: a card's choices as Extended stats lists them: each variant's parts (`variant_parts`) summed by
/// kind and key, in `VariantKind`'s order, then by X paid, then by key.
pub fn variant_rows(choices: &CardChoices) -> Vec<VariantRow> {
    let mut rows: IndexMap<(VariantKind, String), VariantRow> = IndexMap::new();
    for (label, games) in &choices.variants {
        for (kind, key, label) in variant_parts(label) {
            rows.entry((kind, key.clone()))
                .or_insert_with(|| VariantRow {
                    kind,
                    key,
                    label,
                    games: FaceTally::default(),
                })
                .games
                .add(games);
        }
    }
    let mut rows: Vec<VariantRow> = rows.into_values().collect();
    let x_order = |row: &VariantRow| row.key.parse::<i32>().unwrap_or(VARIANT_X_GROUP_FROM);
    rows.sort_by(|a, b| {
        a.kind
            .cmp(&b.kind)
            .then_with(|| x_order(a).cmp(&x_order(b)))
            .then_with(|| a.key.cmp(&b.key))
    });
    rows
}

/// R4676000: the field a variant is read against: `stats_field`'s estimate over every row (`variant_rows`)
/// of every card given, each with its card's baseline (its never-drawn games, or a Created card's made but
/// never used), the row's games on `face` against it, from the rows with `drawn_floor` games on both sides.
/// Its centre is what a typical card's play with a choice is worth over the card never drawn, so a variant
/// at an even game plays as a typical play does. `baseline` is unused here and an even game.
pub fn variant_field<'a>(
    cards: impl IntoIterator<Item = (&'a CardChoices, Tally)>,
    face: StatsFace,
    drawn_floor: i32,
) -> StatsField {
    let drawn_floor = drawn_floor.max(1);
    let lifts: Vec<(f64, f64)> = cards
        .into_iter()
        .filter(|(_, never)| never.games >= drawn_floor)
        .flat_map(|(choices, never)| {
            variant_rows(choices).into_iter().filter_map(move |row| {
                let seen = row.games.on(face);
                if seen.games < drawn_floor {
                    return None;
                }
                let delta = win_rate(&seen)? - win_rate(&never)?;
                Some((delta, delta_noise(&seen, &never)))
            })
        })
        .collect();
    field_of_lifts(&lifts, ADJUSTED_WIN_RATE_CENTER, drawn_floor)
}

/// R4676000: one variant's figures on a face, as Extended stats shows them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VariantFigures {
    pub games: i32,
    /// R2777000, R2895000: the adjusted win rate and its 95% range, `(rate, (low, high))`.
    pub adjusted: Option<(f64, (f64, f64))>,
    /// R3022000: null below the floor, as the rate is shown.
    pub tier: Option<CardTier>,
    pub has_enough_games: bool,
}

/// R4676000: a variant's figures: `seen` (its games on `face`) against `never` (its card's baseline), read
/// as R2777000 reads a card against `field` (`variant_field` of the same face), its tier in the face's band
/// (`StatsFace::band`). It has no rate when its card has fewer than `field.drawn_floor` baseline games, and
/// no tier below `field.drawn_floor` games of its own (R654).
pub fn variant_figures(seen: &Tally, never: &Tally, face: StatsFace, field: &StatsField) -> VariantFigures {
    let has_enough_games = seen.games >= field.drawn_floor.max(1);
    let adjusted = (never.games >= field.drawn_floor.max(1))
        .then(|| lift_posterior(seen, never, field))
        .flatten()
        .map(|(mean, variance)| {
            let half = STATS_INTERVAL_Z * variance.sqrt();
            (mean, (mean - half, mean + half))
        });
    VariantFigures {
        games: seen.games,
        adjusted,
        tier: adjusted
            .filter(|_| has_enough_games)
            .map(|(rate, (low, high))| tier_in(rate, low, high, face.band())),
        has_enough_games,
    }
}

/// R4679000: each card a source made on `face`, `(card, seen, siblings)`: `seen` the seats whose source made
/// it, `siblings` those whose source made one of its other outputs, every output's seats added less its own.
/// A seat that made two outputs in a game counts in both.
fn output_sides(choices: &CardChoices, face: StatsFace) -> Vec<(&str, Tally, Tally)> {
    let mut total = Tally::default();
    for made in choices.outputs.values() {
        add_tally(&mut total, &made.on(face));
    }
    choices
        .outputs
        .iter()
        .map(|(card, made)| {
            let seen = made.on(face);
            let siblings = Tally {
                games: total.games - seen.games,
                wins: total.wins - seen.wins,
                draws: total.draws - seen.draws,
            };
            (card.as_str(), seen, siblings)
        })
        .collect()
}

/// R4679000: the field an output is read against: `stats_field`'s estimate (R3022000) over every output of
/// every source given, each output's seats on `face` against its siblings' (`output_sides`), from the outputs
/// with `drawn_floor` games on both sides. Its centre is how far a typical output reads from its siblings, so
/// one source's outputs sit on one scale and an output at an even game is as good as its siblings. `baseline`
/// is unused here and an even game.
pub fn output_field<'a>(
    sources: impl IntoIterator<Item = &'a CardChoices>,
    face: StatsFace,
    drawn_floor: i32,
) -> StatsField {
    let drawn_floor = drawn_floor.max(1);
    let lifts: Vec<(f64, f64)> = sources
        .into_iter()
        .flat_map(|choices| output_sides(choices, face))
        .filter(|(_, seen, siblings)| seen.games >= drawn_floor && siblings.games >= drawn_floor)
        .filter_map(|(_, seen, siblings)| {
            let delta = win_rate(&seen)? - win_rate(&siblings)?;
            Some((delta, delta_noise(&seen, &siblings)))
        })
        .collect();
    field_of_lifts(&lifts, ADJUSTED_WIN_RATE_CENTER, drawn_floor)
}

/// R4679000: one card a source made or offered, as Extended stats' Outputs shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct OutputFigures {
    pub card: String,
    /// The seats whose source made it on the face.
    pub games: i32,
    /// Its games over every output's on the face: how often the source gives it.
    pub share: f64,
    /// R2777000, R2895000: the adjusted win rate against its siblings and its 95% range, `(rate, (low, high))`.
    pub adjusted: Option<(f64, (f64, f64))>,
    /// R3022000: null below the floor, as the rate is shown.
    pub tier: Option<CardTier>,
    pub has_enough_games: bool,
    /// A Discover-like source's: the seat-games it was offered in on the face; `None` for a source that
    /// offers nothing.
    pub offered: Option<i32>,
    /// Picked over offered; `None` when it was never offered on the face.
    pub pick_rate: Option<f64>,
}

/// R4679000: a source's outputs and offers on `face`, each read against its siblings as `variant_figures`
/// reads a variant against its card's baseline, against `field` (`output_field` of the same face). A card
/// with neither games nor offers on the face is left out. Sorted by adjusted rate, best first, a row below
/// the floor after every row above it, then by games, then by id.
pub fn output_figures(choices: &CardChoices, face: StatsFace, field: &StatsField) -> Vec<OutputFigures> {
    let sides = output_sides(choices, face);
    let total: i32 = sides.iter().map(|(_, seen, _)| seen.games).sum();
    let cards: IndexSet<&str> = choices
        .outputs
        .keys()
        .chain(choices.offers.keys())
        .map(String::as_str)
        .collect();
    let mut rows: Vec<OutputFigures> = cards
        .into_iter()
        .filter_map(|card| {
            let (seen, siblings) = sides
                .iter()
                .find(|(made, _, _)| *made == card)
                .map(|(_, seen, siblings)| (*seen, *siblings))
                .unwrap_or_default();
            let offer = choices.offers.get(card);
            let offered = offer.map(|offer| offer.offered.on(face).games);
            let picked = offer.map_or(0, |offer| offer.picked.on(face).games);
            if seen.games == 0 && offered.unwrap_or(0) == 0 {
                return None;
            }
            let figures = variant_figures(&seen, &siblings, face, field);
            Some(OutputFigures {
                card: card.to_string(),
                games: figures.games,
                share: if total > 0 {
                    round_share(f64::from(seen.games) / f64::from(total))
                } else {
                    0.0
                },
                adjusted: figures.adjusted,
                tier: figures.tier,
                has_enough_games: figures.has_enough_games,
                offered: (!choices.offers.is_empty()).then_some(offered.unwrap_or(0)),
                pick_rate: offered
                    .filter(|&offered| offered > 0)
                    .map(|offered| round_share(f64::from(picked) / f64::from(offered))),
            })
        })
        .collect();
    let rate = |row: &OutputFigures| {
        row.adjusted
            .filter(|_| row.has_enough_games)
            .map(|(rate, _)| rate)
    };
    rows.sort_by(|a, b| {
        match (rate(a), rate(b)) {
            (Some(x), Some(y)) => y.total_cmp(&x),
            (x, y) => y.is_some().cmp(&x.is_some()),
        }
        .then_with(|| b.games.cmp(&a.games))
        .then_with(|| a.card.cmp(&b.card))
    });
    rows
}

/// R4707001: each outcome of a card's rolled groups on `face`, `(group, key, seen, siblings)`: `seen` the
/// seats it came up for, `siblings` those its group's other outcomes came up for, every outcome's seats
/// added less its own, as `output_sides` reads an output. A seat that rolled two outcomes in a game counts
/// in both.
fn rolled_sides(choices: &CardChoices, face: StatsFace) -> Vec<(&str, &str, Tally, Tally)> {
    let mut sides = Vec::new();
    for (group, tally) in &choices.rolled {
        let mut total = Tally::default();
        for outcome in tally.outcomes.values() {
            add_tally(&mut total, &outcome.games.on(face));
        }
        for (key, outcome) in &tally.outcomes {
            let seen = outcome.games.on(face);
            let siblings = Tally {
                games: total.games - seen.games,
                wins: total.wins - seen.wins,
                draws: total.draws - seen.draws,
            };
            sides.push((group.as_str(), key.as_str(), seen, siblings));
        }
    }
    sides
}

/// R4707001: the field a rolled outcome is read against: `output_field`'s estimate over every rolled outcome
/// of every card given, each against its siblings (`rolled_sides`), from those with `drawn_floor` games on
/// both sides, so one card's outcomes sit on one scale and an outcome at an even game is as good as its
/// siblings.
pub fn rolled_field<'a>(
    sources: impl IntoIterator<Item = &'a CardChoices>,
    face: StatsFace,
    drawn_floor: i32,
) -> StatsField {
    let drawn_floor = drawn_floor.max(1);
    let lifts: Vec<(f64, f64)> = sources
        .into_iter()
        .flat_map(|choices| rolled_sides(choices, face))
        .filter(|(_, _, seen, siblings)| seen.games >= drawn_floor && siblings.games >= drawn_floor)
        .filter_map(|(_, _, seen, siblings)| {
            let delta = win_rate(&seen)? - win_rate(&siblings)?;
            Some((delta, delta_noise(&seen, &siblings)))
        })
        .collect();
    field_of_lifts(&lifts, ADJUSTED_WIN_RATE_CENTER, drawn_floor)
}

/// R4707001: one outcome a card rolled, as Extended stats' Outputs shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct RolledFigures {
    pub kind: RolledKind,
    /// The card whose table, coins or dice it is: the card itself, or an edition its Recursion cast (R28).
    pub table: String,
    /// The outcome's key in its group (`RolledOutcome::came_up`).
    pub key: String,
    pub label: String,
    /// The seats it came up for on the face.
    pub games: i32,
    /// How often it came up over its group's rolls on the face, and how often its table expected it to.
    pub share: f64,
    pub expected: f64,
    /// R2777000, R2895000: the adjusted win rate against its siblings and its 95% range, `(rate, (low, high))`.
    pub adjusted: Option<(f64, (f64, f64))>,
    /// R3022000: null below the floor, as the rate is shown.
    pub tier: Option<CardTier>,
    pub has_enough_games: bool,
}

/// R4707001: a card's rolled outcomes on `face`, each read against its group's other outcomes as
/// `output_figures` reads an output, against `field` (`rolled_field` of the same face): every outcome its
/// group's rolls on the face could come up with (it was expected) or came up with, that has words. Sorted
/// as `output_figures` sorts, then by table and key.
pub fn rolled_figures(choices: &CardChoices, face: StatsFace, field: &StatsField) -> Vec<RolledFigures> {
    let sides = rolled_sides(choices, face);
    let mut rows: Vec<RolledFigures> = Vec::new();
    for &(group, key, ref seen, ref siblings) in &sides {
        let Some((kind, table)) = rolled_group(group) else {
            continue;
        };
        let Some(tally) = choices.rolled.get(group) else {
            continue;
        };
        let rolls = tally.rolls.on(face);
        let Some(outcome) = tally.outcomes.get(key) else {
            continue;
        };
        let (rolled, expected) = (outcome.rolled.on(face), outcome.expected.on(face));
        if rolls == 0 || (rolled == 0 && expected == 0) {
            continue;
        }
        let Some(label) = outcome.label.clone() else {
            continue;
        };
        let figures = variant_figures(seen, siblings, face, field);
        rows.push(RolledFigures {
            kind,
            table: table.to_string(),
            key: key.to_string(),
            label,
            games: figures.games,
            share: round_share(rolled as f64 / rolls as f64),
            expected: round_share(expected as f64 / ROLL_EXPECTED_SCALE as f64 / rolls as f64),
            adjusted: figures.adjusted,
            tier: figures.tier,
            has_enough_games: figures.has_enough_games,
        });
    }
    let rate = |row: &RolledFigures| {
        row.adjusted
            .filter(|_| row.has_enough_games)
            .map(|(rate, _)| rate)
    };
    rows.sort_by(|a, b| {
        match (rate(a), rate(b)) {
            (Some(x), Some(y)) => y.total_cmp(&x),
            (x, y) => y.is_some().cmp(&x.is_some()),
        }
        .then_with(|| b.games.cmp(&a.games))
        .then_with(|| a.table.cmp(&b.table))
        .then_with(|| a.key.cmp(&b.key))
    });
    rows
}

string_union! {
    /// R3022000: a card's balance tier, from its adjusted win rate and that rate's 95% range:
    ///  - `S`: above the band (`TIER_BAND_HIGH`), its range wholly above an even game: a nerf candidate;
    ///  - `A`, `B`, `C`, `D`: every other card by its rate, the band's quarters from the top
    ///    (`TIER_A_FROM`, `ADJUSTED_WIN_RATE_CENTER`, `TIER_C_FROM`); a card beyond the band whose range
    ///    still reaches an even game is A or D, as sure of nothing more;
    ///  - `F`: below the band (`TIER_BAND_LOW`), its range wholly below an even game: a buff candidate.
    pub enum CardTier {
        S = "S",
        A = "A",
        B = "B",
        C = "C",
        D = "D",
        F = "F",
    }
}

/// R3022000: the tier of an adjusted win rate and its 95% range.
pub fn tier_of(rate: f64, low: f64, high: f64) -> CardTier {
    tier_in(rate, low, high, TierBand::ALL)
}

/// R4673000: `tier_of` in a face's band (`StatsFace::band`): S and F mean S or F among that face's cards.
pub fn tier_in(rate: f64, low: f64, high: f64, band: TierBand) -> CardTier {
    if rate > band.high && low > ADJUSTED_WIN_RATE_CENTER {
        CardTier::S
    } else if rate < band.low && high < ADJUSTED_WIN_RATE_CENTER {
        CardTier::F
    } else if rate >= band.a_from {
        CardTier::A
    } else if rate >= ADJUSTED_WIN_RATE_CENTER {
        CardTier::B
    } else if rate >= band.c_from {
        CardTier::C
    } else {
        CardTier::D
    }
}

/// R4082000: whether a rule makes the Created card, not a card's text: The Coin, which the rules deal every
/// second seat once the mulligans are answered (`OPENING_COINS`, R244), and the cards only a rule makes
/// (`catalog::RULE_MADE_DEF_IDS`: Glitch and the Dormant Starship, R1857001). A rule makes one whenever its
/// moment comes, so no play of the seat's chooses the seats that made one: it is read against the average
/// deck (R3070000) and is no part of the Created field (`created_field`).
pub fn made_by_the_rules(card: &str) -> bool {
    card == COIN_DEF_ID || RULE_MADE_DEF_IDS.contains(&card)
}

/// R4082000: the field a Created card is read against: the Created cards of a report, each with at least
/// `deck.drawn_floor` games made (R654's floor, as the deck field's), those a rule makes left out
/// (`made_by_the_rules`). A seat makes such a card only once a card it played made it, so the seats that
/// made one win more than the average deck (`deck.baseline`) whatever the card. Each card's lift is its
/// made win rate (`CreatedStats::made`) less the average deck's, its sampling variance `¼ / made games`
/// (R3070000's, the baseline read over every deck), and DerSimonian and Laird's estimate (R3022000) reads
/// the lift an average Created card shows (`center`) and how far real ones differ (`spread`) from them.
/// `baseline` is then the win rate of the seats that make an average Created card, `deck.baseline +
/// center`, which `held_posterior` reads a Created card's made games against, so an average one reads
/// an even game. With fewer than `ADJUSTED_FIELD_MIN_CARDS` such cards it is the deck field, `cards` and
/// `center` 0: a Created card is then read against the average deck, as R3070000 reads the Dormant
/// Starship.
pub fn created_field<'a>(
    created: impl IntoIterator<Item = &'a CreatedStats>,
    deck: &StatsField,
) -> StatsField {
    created_face_field(created, StatsFace::All, deck)
}

/// R4673000: `created_field` over one face: each Created card's lift is the win rate of the seats that used
/// a copy on that face (`created_face_side`) less the average deck's (`deck.baseline`, All's), so the face
/// reads its own centre and spread. Below `ADJUSTED_FIELD_MIN_CARDS` such cards it is the deck field, as All's
/// is.
pub fn created_face_field<'a>(
    created: impl IntoIterator<Item = &'a CreatedStats>,
    face: StatsFace,
    deck: &StatsField,
) -> StatsField {
    let floor = deck.drawn_floor.max(1);
    let lifts: Vec<(f64, f64)> = created
        .into_iter()
        .filter(|stats| !made_by_the_rules(&stats.card))
        .filter_map(|stats| {
            let made = created_face_side(stats, face);
            if made.games < floor {
                return None;
            }
            Some((win_rate(&made)? - deck.baseline, held_noise(&made)))
        })
        .collect();
    if lifts.len() < ADJUSTED_FIELD_MIN_CARDS {
        return StatsField {
            center: 0.0,
            cards: 0,
            drawn_floor: floor,
            ..*deck
        };
    }
    let (center, spread_squared) = random_effects(&lifts);
    StatsField {
        center,
        spread: spread_squared.sqrt(),
        cards: lifts.len(),
        baseline: deck.baseline + center,
        drawn_floor: floor,
    }
}

/// R4082000: a Created card's adjusted win rate and its 95% range, `(rate, (low, high))`: R3070000's
/// `held_adjusted` of its made games against the Created field (`created_field`), or against the average
/// deck (`deck`) for one a rule makes (`made_by_the_rules`), as the Dormant Starship's row in the deck
/// table reads it (R3070000). `None` when no seat made one.
pub fn created_adjusted(
    stats: &CreatedStats,
    created: &StatsField,
    deck: &StatsField,
) -> Option<(f64, (f64, f64))> {
    created_face_adjusted(stats, StatsFace::All, created, deck)
}

/// R4673000: `created_adjusted` on one face: the games of the seats that used a copy on that face
/// (`created_face_side`) against that face's Created field (`created_face_field`), or for a card a rule
/// makes against the average deck (`deck`, All's), as on All. `None` when no seat counts on the face.
pub fn created_face_adjusted(
    stats: &CreatedStats,
    face: StatsFace,
    created: &StatsField,
    deck: &StatsField,
) -> Option<(f64, (f64, f64))> {
    let field = if made_by_the_rules(&stats.card) {
        deck
    } else {
        created
    };
    held_adjusted(&created_face_side(stats, face), field)
}

/// R2089000: the Created played delta, R377's over a Created card's used and never-used seats.
pub fn created_played_delta(stats: &CreatedStats) -> Option<f64> {
    let played = win_rate(&stats.created_played)?;
    let baseline = win_rate(&stats.created_not_played)?;
    Some(played - baseline)
}

// ---------------------------------------------------------------------------
// The game figures (R1994000)
// ---------------------------------------------------------------------------

/// The turns are cut into this many parts by their quartiles.
const QUARTERS: usize = 4;

/// R850000, R1994000: the 95% Wilson score interval of `wins` in `games`: the range a true win rate
/// can sit in and still give this result. It stays inside [0, 1] and is sound at 0 or every win,
/// where the normal approximation is not. No games is no information: [0, 1].
pub fn wilson_interval(wins: i64, games: i64) -> (f64, f64) {
    if games <= 0 {
        return (0.0, 1.0);
    }
    let n = games as f64;
    let p = wins as f64 / n;
    let z2 = STATS_INTERVAL_Z * STATS_INTERVAL_Z;
    let denominator = 1.0 + z2 / n;
    let center = (p + z2 / (2.0 * n)) / denominator;
    let half = STATS_INTERVAL_Z * (p * (1.0 - p) / n + z2 / (4.0 * n * n)).sqrt() / denominator;
    ((center - half).max(0.0), (center + half).min(1.0))
}

/// R1994000: a share to three places (`STATS_SHARE_PRECISION`).
pub fn round_share(share: f64) -> f64 {
    (share * STATS_SHARE_PRECISION).round() / STATS_SHARE_PRECISION
}

/// R1994000: the figures of some games read whole, whichever of their seats a filter counts.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GameFigures {
    /// How many games.
    pub games: i64,
    /// How many of them nobody won.
    pub draws: i64,
    /// How many the seat that took the first turn won.
    pub first_wins: i64,
    /// R2567000: `first_wins` over the decided games (`games - draws`), to three places, or null
    /// when every game was drawn.
    pub first_share: Option<f64>,
    /// The low end of the 95% Wilson interval of `first_share`, over the decided games: 0 when none.
    pub first_low: f64,
    /// The high end of the 95% Wilson interval of `first_share`, over the decided games: 1 when none.
    pub first_high: f64,
    /// Games per ending, every `GameOverReason` in its declared order, the ones no game had at 0.
    pub reasons: IndexMap<GameOverReason, i64>,
    /// The turn counter at the end: the first, second and third quartiles, nearest rank.
    pub turn_quartiles: [i32; QUARTERS - 1],
    /// How many of the games have R1256000's counts: the figures below are over these only.
    pub counted: i64,
    /// How many of the counted games had a draw from an empty library, or null when none is counted.
    pub fatigue_games: Option<i64>,
    /// `fatigue_games` over `counted`, to three places.
    pub fatigue_share: Option<f64>,
    /// The mean of the nominal fatigue damage a counted game dealt, both seats added, to three places.
    pub fatigue_damage_mean: Option<f64>,
    /// Traps set from a hand over the counted games, both seats.
    pub traps_set: Option<i64>,
    /// Traps that fired over the counted games, both seats.
    pub traps_fired: Option<i64>,
    /// `traps_fired` over `traps_set` to three places, or null when no Trap was set.
    pub traps_fired_per_set: Option<f64>,
    /// Position switches by units over the counted games, both seats.
    pub position_switches: Option<i64>,
    /// The mean of `position_switches` over the counted games, to three places.
    pub position_switches_mean: Option<f64>,
    /// Cards an effect made Radiant over the counted games, both seats.
    pub radiant_upgrades: Option<i64>,
    /// The mean of `radiant_upgrades` over the counted games, to three places.
    pub radiant_upgrades_mean: Option<f64>,
}

/// `stats report --games`: one patch's figures in one mode from one source.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GameGroup {
    /// The patch the games were played with.
    pub patch: String,
    /// The match type.
    pub mode: GameMode,
    /// Where the games were played: live matches or an AI development run's.
    pub source: GameSource,
    #[serde(flatten)]
    pub figures: GameFigures,
}

/// `stats report --games`: the groups a filter reads and the records it left to another source.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GameReport {
    /// What the report read.
    pub filter: CardStatsFilter,
    /// How many records came from a source the filter does not read (R378).
    pub other_sources: i64,
    /// One group per patch, mode and source, in the order a record of it was first read.
    pub groups: Vec<GameGroup>,
}

/// R1994000: the figures of a total's games, `None` when it holds none. The turn quartiles are
/// read off the histogram by nearest rank, as off the games' turns sorted.
fn game_figures(total: &GameTotal) -> Option<GameFigures> {
    if total.games <= 0 {
        return None;
    }
    // R2567000: a draw is neither seat's win, so the first seat's share is over the decided games.
    let decided = total.games - total.draws;
    let (low, high) = wilson_interval(total.first_wins, decided);

    let mut reasons: IndexMap<GameOverReason, i64> =
        GAME_OVER_REASONS.iter().map(|reason| (*reason, 0)).collect();
    for (reason, games) in &total.reasons {
        *reasons.entry(*reason).or_default() += games;
    }

    let mut turns: Vec<(i32, i64)> = total.turns.iter().map(|(turn, games)| (*turn, *games)).collect();
    turns.sort_unstable();
    let n = usize::try_from(total.games).unwrap_or(usize::MAX);
    let turn_quartiles = std::array::from_fn(|cut| {
        let rank = ((cut + 1) * n).div_ceil(QUARTERS);
        let mut seen = 0usize;
        turns
            .iter()
            .find(|(_, games)| {
                seen += usize::try_from(*games).unwrap_or(0);
                seen >= rank
            })
            .map_or(0, |(turn, _)| *turn)
    });

    let counted = total.counted;
    let any = counted > 0;
    let mean = |sum: i64| round_share(sum as f64 / counted as f64);
    Some(GameFigures {
        games: total.games,
        draws: total.draws,
        first_wins: total.first_wins,
        first_share: (decided > 0).then(|| round_share(total.first_wins as f64 / decided as f64)),
        first_low: round_share(low),
        first_high: round_share(high),
        reasons,
        turn_quartiles,
        counted,
        fatigue_games: any.then_some(total.fatigue_games),
        fatigue_share: any.then(|| mean(total.fatigue_games)),
        fatigue_damage_mean: any.then(|| mean(total.fatigue_damage)),
        traps_set: any.then_some(total.traps_set),
        traps_fired: any.then_some(total.traps_fired),
        traps_fired_per_set: (any && total.traps_set > 0)
            .then(|| round_share(total.traps_fired as f64 / total.traps_set as f64)),
        position_switches: any.then_some(total.position_switches),
        position_switches_mean: any.then(|| mean(total.position_switches)),
        radiant_upgrades: any.then_some(total.radiant_upgrades),
        radiant_upgrades_mean: any.then(|| mean(total.radiant_upgrades)),
    })
}

/// R1994000: the game figures over the totals the filter reads, as `stats report --games` counted
/// the records folded into them: a key counts when the filter reads its source, mode and patch and
/// its pilot reads one of the key's seats (as `CardStatsReport.games` counts a record), and a key of
/// a source the filter does not read is only tallied (R378). One group per patch, mode and source,
/// in the order their first key was folded.
pub fn game_figures_of(totals: &StatsTotals, filter: &CardStatsFilter) -> GameReport {
    let sources = sources_of(filter.source);
    let mut other_sources = 0;
    let mut grouped: IndexMap<(String, GameMode, GameSource), GameTotal> = IndexMap::new();
    for (key, total) in &totals.game_totals {
        if !sources.contains(&key.source) {
            other_sources += total.games;
        } else if filter.mode.is_none_or(|mode| key.mode == mode)
            && filter.patch.as_ref().is_none_or(|patch| key.patch == *patch)
            && (pilot_counts(filter.pilot, key.pilots.0) || pilot_counts(filter.pilot, key.pilots.1))
        {
            grouped
                .entry((key.patch.clone(), key.mode, key.source))
                .or_default()
                .add(total);
        }
    }
    GameReport {
        filter: filter.clone(),
        other_sources,
        groups: grouped
            .into_iter()
            .filter_map(|((patch, mode, source), total)| {
                Some(GameGroup {
                    patch,
                    mode,
                    source,
                    figures: game_figures(&total)?,
                })
            })
            .collect(),
    }
}

/// R1994000: the game figures over records, folded into totals and read off them as the server
/// reads the totals it keeps, so `stats report --games` and `GET /api/stats/games` cannot count
/// differently. Groups are in the order a record of each was first read.
pub fn game_report(records: &[GameRecord], filter: &CardStatsFilter) -> GameReport {
    let mut totals = StatsTotals::default();
    for record in records {
        totals.fold(record, false);
    }
    game_figures_of(&totals, filter)
}

// ---------------------------------------------------------------------------
// The report as text
// ---------------------------------------------------------------------------

/// A rate or a delta prints with this many decimal places: "52.1%", "+8.2". Presentation only.
const DECIMALS: usize = 1;
/// A fraction as a percentage.
const PERCENT: f64 = 100.0;
/// What a breakdown with no games, or a delta it cannot compute, prints.
const NO_FIGURE: &str = "—";
/// How many places past the rounding place `to_fixed` reads a double's exact expansion to: far past
/// the last place where a double near a tie can differ from it.
const EXACT_EXTRA_DIGITS: usize = 40;

/// TS `MODE_NAMES`.
fn mode_name(mode: GameMode) -> &'static str {
    match mode {
        GameMode::Bo1 => "Best of 1",
        GameMode::Bo3 => "Conquest",
        GameMode::Random => "All Random",
    }
}

/// TS `SOURCE_NAMES`.
fn source_name(source: SourceFilter) -> &'static str {
    match source {
        SourceFilter::Live => "live games",
        SourceFilter::Dev => "AI development runs",
        SourceFilter::All => "live games and AI development runs",
    }
}

/// TS `PILOT_NAMES`.
fn pilot_name(pilot: PilotFilter) -> &'static str {
    match pilot {
        PilotFilter::Human => "human pilots",
        PilotFilter::Ai => "AI pilots",
        PilotFilter::Unified => "human and AI pilots (unified)",
    }
}

/// `Readonly<Record<Breakdown, string>>`: `BREAKDOWN_TITLES[breakdown]` is the column's heading.
#[derive(Clone, Copy, Debug)]
pub struct BreakdownTitles;

impl Index<Breakdown> for BreakdownTitles {
    type Output = str;

    fn index(&self, breakdown: Breakdown) -> &str {
        match breakdown {
            Breakdown::InDeck => "In deck",
            Breakdown::OpeningHand => "Opening hand",
            Breakdown::GoingFirst => "Going first",
            Breakdown::GoingSecond => "Going second",
            Breakdown::Played => "Played",
            Breakdown::DrawnNotPlayed => "Drawn, not played",
            Breakdown::PlayedRadiant => "Played Radiant",
            Breakdown::PlayedNormal => "Played normal",
        }
    }
}

/// The column headings, in `BREAKDOWNS` order.
pub const BREAKDOWN_TITLES: BreakdownTitles = BreakdownTitles;

/// One line naming what a filter read.
pub fn describe_filter(filter: &CardStatsFilter) -> String {
    let mode = match filter.mode {
        None => "every mode".to_string(),
        Some(mode) => mode_name(mode).to_string(),
    };
    let patch = match &filter.patch {
        None => "every patch".to_string(),
        Some(patch) => format!("patch {patch}"),
    };
    format!(
        "{}, {}, {}, {}",
        source_name(filter.source),
        mode,
        patch,
        pilot_name(filter.pilot)
    )
}

/// JS `x.toFixed(digits)` for a finite `x` below 1e21: the decimal with `digits` places nearest `x`'s
/// exact value, a tie going to the larger magnitude, and a "-" before any negative `x` — JS writes
/// `(-0.01).toFixed(1)` as "-0.0". Rust's `{:.1}` breaks ties to even, so it is not used directly.
fn to_fixed(x: f64, digits: usize) -> String {
    let negative = x < 0.0;
    let exact = format!("{:.*}", digits + EXACT_EXTRA_DIGITS, x.abs());
    let (whole, fraction) = exact.split_once('.').unwrap_or((exact.as_str(), ""));
    let mut kept: Vec<u8> = whole
        .bytes()
        .chain(fraction.bytes().take(digits))
        .map(|digit| digit - b'0')
        .collect();
    if fraction
        .as_bytes()
        .get(digits)
        .is_some_and(|digit| *digit >= b'5')
    {
        let mut at = kept.len();
        loop {
            if at == 0 {
                kept.insert(0, 1);
                break;
            }
            at -= 1;
            if kept[at] == 9 {
                kept[at] = 0;
            } else {
                kept[at] += 1;
                break;
            }
        }
    }
    let whole_len = kept.len() - digits;
    let mut out = String::new();
    if negative {
        out.push('-');
    }
    for (at, digit) in kept.iter().enumerate() {
        if at == whole_len {
            out.push('.');
        }
        out.push(char::from(b'0' + digit));
    }
    out
}

/// A fraction as "52.1%", or `NO_FIGURE` for none.
fn percent(rate: Option<f64>) -> String {
    rate.map_or_else(
        || NO_FIGURE.to_string(),
        |rate| format!("{}%", to_fixed(rate * PERCENT, DECIMALS)),
    )
}

/// "52.1% (310)": the win rate with its sample size, the games behind it, always beside it.
pub fn format_tally(tally: &Tally) -> String {
    format!("{} ({})", percent(win_rate(tally)), tally.games)
}

/// "+8.2": the played delta in percentage points.
pub fn format_delta(delta: Option<f64>) -> String {
    let Some(delta) = delta else {
        return NO_FIGURE.to_string();
    };
    let points = to_fixed(delta * PERCENT, DECIMALS);
    if delta > 0.0 { format!("+{points}") } else { points }
}

fn pad_end(text: &str, width: usize) -> String {
    let mut out = text.to_string();
    out.push_str(&" ".repeat(width.saturating_sub(utf16_len(text))));
    out
}

fn pad_start(text: &str, width: usize) -> String {
    let mut out = " ".repeat(width.saturating_sub(utf16_len(text)));
    out.push_str(text);
    out
}

/// The report as a plain-text table: one row per card, each breakdown's win rate with its games
/// beside it, and the never-drawn tally with the drawn delta. `name_of` turns an id into the name
/// shown after it (TS's default, `() => undefined`, is `|_| None`).
pub fn format_card_stats(report: &CardStatsReport, name_of: impl Fn(&str) -> Option<String>) -> String {
    let named = |card: &str| match name_of(card) {
        None => card.to_string(),
        Some(name) => format!("{card} {name}"),
    };
    let mut header: Vec<String> = vec!["Card".to_string()];
    header.extend(
        BREAKDOWNS
            .iter()
            .map(|breakdown| BREAKDOWN_TITLES[*breakdown].to_string()),
    );
    header.push("Not drawn".to_string());
    header.push("Drawn Δ".to_string());
    let rows: Vec<Vec<String>> = report
        .cards
        .iter()
        .map(|stats| {
            let mut row = vec![named(&stats.card)];
            row.extend(
                BREAKDOWNS
                    .iter()
                    .map(|breakdown| format_tally(&stats[*breakdown])),
            );
            row.push(format_tally(&not_drawn(stats)));
            row.push(format_delta(drawn_delta(stats)));
            row
        })
        .collect();

    let mut lines: Vec<String> = vec![
        format!("Card win rates: {}.", describe_filter(&report.filter)),
        format!("{} games, {} decks.", report.games, report.decks),
        "Each cell is the win rate of the decks that held the card, with those games in brackets. A game counts once for".to_string(),
        "each deck that held the card, and a draw is a game not won. Drawn means the card reached the hand, in the opening".to_string(),
        "hand or by a later draw; Not drawn counts the decks that never had it there. Drawn Δ is the win rate of the decks".to_string(),
        "that drew it, played or not, minus Not drawn's, in points. Played Radiant counts the decks that played the card".to_string(),
        "Radiant at least once, Played normal the other played ones.".to_string(),
        String::new(),
    ];
    lines.extend(table(&header, &rows));
    // R2089000: the Created cards' own table, after the deck's, only when some seat made one.
    if !report.created.is_empty() {
        let header: Vec<String> = [
            "Card",
            "Created, used",
            "Created, not used",
            "Used Radiant",
            "Used normal",
            "Created Δ",
        ]
        .map(str::to_string)
        .to_vec();
        let rows: Vec<Vec<String>> = report
            .created
            .iter()
            .map(|stats| {
                vec![
                    named(&stats.card),
                    format_tally(&stats.created_played),
                    format_tally(&stats.created_not_played),
                    format_tally(&stats.created_played_radiant),
                    format_tally(&stats.created_played_normal),
                    format_delta(created_played_delta(stats)),
                ]
            })
            .collect();
        lines.extend([
            String::new(),
            "Created cards: every card made after the decks were built, tokens and The Coin among them. Each cell is the win".to_string(),
            "rate of the seats that made a Created copy of the card and used one, or made copies and used none, with those".to_string(),
            "games in brackets; a seat counts once a game however many it made. Created Δ is the used rate minus the other.".to_string(),
            String::new(),
        ]);
        lines.extend(table(&header, &rows));
    }
    lines.join("\n")
}

/// R4672003: one card's variants table and its outputs table, which `stats-cards --card` and `stats
/// report --card` print after the card's other tables. Each cell is a win rate with its seat-games in
/// brackets, as `format_card_stats`' are.
pub fn format_card_choices(
    report: &CardStatsReport,
    card: &str,
    name_of: impl Fn(&str) -> Option<String>,
) -> String {
    let named = |card: &str| match name_of(card) {
        None => card.to_string(),
        Some(name) => format!("{card} {name}"),
    };
    let none = CardChoices::default();
    let choices = report
        .choices
        .iter()
        .find(|row| row.card == card)
        .map_or(&none, |row| &row.choices);
    let mut lines: Vec<String> = vec![format!("Variants of {}:", named(card))];
    if choices.variants.is_empty() {
        lines.push("No variant recorded.".to_string());
    } else {
        lines.push(
            "Each cell is the win rate of the seats that played the card with that variant at least once, by its face at that"
                .to_string(),
        );
        lines.push(
            "play, with those games in brackets; a seat that played two variants counts in both.".to_string(),
        );
        let header: Vec<String> = ["Variant", "Radiant", "Normal"].map(str::to_string).to_vec();
        let rows: Vec<Vec<String>> = choices
            .variants
            .iter()
            .map(|(variant, tally)| {
                vec![
                    variant.clone(),
                    format_tally(&tally.radiant),
                    format_tally(&tally.normal),
                ]
            })
            .collect();
        lines.extend(table(&header, &rows));
    }
    lines.push(String::new());
    lines.push(format!("Outputs of {}:", named(card)));
    let mut made: Vec<&str> = choices
        .outputs
        .keys()
        .chain(choices.offers.keys())
        .map(String::as_str)
        .collect::<IndexSet<&str>>()
        .into_iter()
        .collect();
    made.sort();
    if made.is_empty() {
        lines.push("No output recorded.".to_string());
    } else {
        lines.push(
            "By Radiant and By normal are the win rates of the seats whose copy of the card made that card, by the copy's face;"
                .to_string(),
        );
        lines.push(
            "Offered and Picked those of the seats its choices offered the card to, and of those that picked it, both faces."
                .to_string(),
        );
        let header: Vec<String> = ["Made", "By Radiant", "By normal", "Offered", "Picked"]
            .map(str::to_string)
            .to_vec();
        let rows: Vec<Vec<String>> = made
            .iter()
            .map(|&made| {
                let output = choices.outputs.get(made).copied().unwrap_or_default();
                let offer = choices.offers.get(made).copied().unwrap_or_default();
                vec![
                    named(made),
                    format_tally(&output.radiant),
                    format_tally(&output.normal),
                    format_tally(&offer.offered.both()),
                    format_tally(&offer.picked.both()),
                ]
            })
            .collect();
        lines.extend(table(&header, &rows));
    }
    lines.join("\n")
}

/// A plain-text table: the first column padded on the right, the rest on the left, each as wide as
/// its widest cell, two spaces between.
fn table(header: &[String], rows: &[Vec<String>]) -> Vec<String> {
    let widths: Vec<usize> = header
        .iter()
        .enumerate()
        .map(|(column, title)| {
            rows.iter()
                .map(|row| utf16_len(row.get(column).map_or("", String::as_str)))
                .fold(utf16_len(title), usize::max)
        })
        .collect();
    let line = |cells: &[String]| -> String {
        cells
            .iter()
            .enumerate()
            .map(|(column, cell)| {
                let width = widths.get(column).copied().unwrap_or(0);
                if column == 0 {
                    pad_end(cell, width)
                } else {
                    pad_start(cell, width)
                }
            })
            .collect::<Vec<String>>()
            .join("  ")
            .trim_end()
            .to_string()
    };
    std::iter::once(line(header))
        .chain(rows.iter().map(|row| line(row)))
        .collect()
}

// ---------------------------------------------------------------------------
// Reading a record back (the import script, the AI run's own file)
// ---------------------------------------------------------------------------

fn is_record(value: Option<&Value>) -> Option<&Map<String, Value>> {
    // `typeof value === "object" && value !== null && !Array.isArray(value)`.
    value.and_then(Value::as_object)
}

/// `typeof value === "number" && Number.isInteger(value)`: any JSON number holding a whole number.
fn whole_number(value: &Value) -> Option<i64> {
    let number = value.as_f64()?;
    if number.is_finite() && number.fract() == 0.0 {
        Some(number as i64)
    } else {
        None
    }
}

/// R1256000: one of the per-seat counts: absent reads as `None`, anything but a non-negative
/// whole number is refused, as R1147000's malformed fields are.
fn seat_count(value: Option<&Value>, at: &str) -> Result<Option<i32>, EngineError> {
    match value {
        None => Ok(None),
        Some(value) => match whole_number(value)
            .filter(|n| *n >= 0)
            .and_then(|n| i32::try_from(n).ok())
        {
            Some(n) => Ok(Some(n)),
            None => Err(EngineError::new(format!(
                "{at} is not a non-negative whole number"
            ))),
        },
    }
}

fn ids(value: Option<&Value>, at: &str) -> Result<Vec<String>, EngineError> {
    let list = value.and_then(Value::as_array).filter(|items| {
        items
            .iter()
            .all(|item| item.as_str().is_some_and(|id| !id.is_empty()))
    });
    match list {
        Some(items) => Ok(items
            .iter()
            .filter_map(|item| item.as_str().map(str::to_string))
            .collect()),
        None => Err(EngineError::new(format!("{at} is not a list of card ids"))),
    }
}

fn one_of<T: Copy + std::fmt::Display>(
    value: Option<&Value>,
    allowed: &[T],
    at: &str,
) -> Result<T, EngineError> {
    if let Some(text) = value.and_then(Value::as_str)
        && let Some(found) = allowed.iter().find(|candidate| candidate.to_string() == text)
    {
        return Ok(*found);
    }
    let names: Vec<String> = allowed.iter().map(T::to_string).collect();
    Err(EngineError::new(format!(
        "{at} is not one of {}",
        names.join(", ")
    )))
}

fn text(value: Option<&Value>, at: &str) -> Result<String, EngineError> {
    match value.and_then(Value::as_str) {
        Some(text) if !text.is_empty() => Ok(text.to_string()),
        _ => Err(EngineError::new(format!("{at} is not a non-empty string"))),
    }
}

/// R2089000: a list of a Created card's uses: absent reads as `None`; each entry must name a card, a
/// turn of 1 or more and its face. R4279000's `castOrSummoned` is read the same way.
fn created_uses(value: Option<&Value>, at: &str) -> Result<Option<Vec<CreatedUse>>, EngineError> {
    card_uses(value, at, "Created card's use", "Created cards' uses")
}

/// A list of `CreatedUse`s, `one` and `many` naming an entry and the list in a refusal.
fn card_uses(
    value: Option<&Value>,
    at: &str,
    one: &str,
    many: &str,
) -> Result<Option<Vec<CreatedUse>>, EngineError> {
    let Some(value) = value else {
        return Ok(None);
    };
    let Some(items) = value.as_array() else {
        return Err(EngineError::new(format!("{at} is not a list of {many}")));
    };
    let mut uses: Vec<CreatedUse> = Vec::with_capacity(items.len());
    for (idx, item) in items.iter().enumerate() {
        let entry = is_record(Some(item));
        let card = entry
            .and_then(|entry| entry.get("card"))
            .and_then(Value::as_str)
            .filter(|card| !card.is_empty());
        let turn = entry
            .and_then(|entry| entry.get("turn"))
            .and_then(whole_number)
            .filter(|turn| *turn >= 1)
            .and_then(|turn| i32::try_from(turn).ok());
        let radiant = entry
            .and_then(|entry| entry.get("radiant"))
            .and_then(Value::as_bool);
        // R4672000, R4672001: the variant and the maker, each absent on a record written before them.
        let variant = optional(entry.and_then(|entry| entry.get("variant")));
        let source = optional(entry.and_then(|entry| entry.get("source")));
        match (card, turn, radiant, variant, source) {
            (Some(card), Some(turn), Some(radiant), Ok(variant), Ok(source)) => uses.push(CreatedUse {
                card: card.to_string(),
                turn,
                radiant,
                variant,
                source,
            }),
            _ => {
                return Err(EngineError::new(format!("{at}[{idx}] is not a {one}")));
            }
        }
    }
    Ok(Some(uses))
}

/// R4672000 to R4672002: an optional field read with its type's own shape: absent (or null) reads as
/// `None`, anything that is not one is refused.
fn optional<T: serde::de::DeserializeOwned>(value: Option<&Value>) -> Result<Option<T>, ()> {
    match value.filter(|value| !value.is_null()) {
        None => Ok(None),
        Some(value) => T::deserialize(value).map(Some).map_err(|_| ()),
    }
}

/// `optional`, refused with `at` and what the field should be.
fn optional_at<T: serde::de::DeserializeOwned>(
    value: Option<&Value>,
    at: &str,
    what: &str,
) -> Result<Option<T>, EngineError> {
    optional(value).map_err(|()| EngineError::new(format!("{at} is not {what}")))
}

fn seat_summary(value: Option<&Value>, at: &str) -> Result<SeatSummary, EngineError> {
    let Some(record) = is_record(value) else {
        return Err(EngineError::new(format!("{at} is not a seat summary")));
    };
    let mut summary = SeatSummary {
        deck: ids(record.get("deck"), &format!("{at}.deck"))?,
        opening: ids(record.get("opening"), &format!("{at}.opening"))?,
        drawn: ids(record.get("drawn"), &format!("{at}.drawn"))?,
        played: ids(record.get("played"), &format!("{at}.played"))?,
        played_turns: None,
        played_radiant: None,
        // R5054000: absent from a record written before it; present, a list of catalog ids.
        held_radiant: match record.get("heldRadiant").filter(|value| !value.is_null()) {
            None => None,
            held => Some(ids(held, &format!("{at}.heldRadiant"))?),
        },
        played_variants: optional_at(
            record.get("playedVariants"),
            &format!("{at}.playedVariants"),
            "a list of play variants",
        )?,
        fatigue_draws: seat_count(record.get("fatigueDraws"), &format!("{at}.fatigueDraws"))?,
        fatigue_damage: seat_count(record.get("fatigueDamage"), &format!("{at}.fatigueDamage"))?,
        traps_set: seat_count(record.get("trapsSet"), &format!("{at}.trapsSet"))?,
        traps_fired: seat_count(record.get("trapsFired"), &format!("{at}.trapsFired"))?,
        position_switches: seat_count(record.get("positionSwitches"), &format!("{at}.positionSwitches"))?,
        radiant_upgrades: seat_count(record.get("radiantUpgrades"), &format!("{at}.radiantUpgrades"))?,
        created_used: created_uses(record.get("createdUsed"), &format!("{at}.createdUsed"))?,
        created_unused: match record.get("createdUnused") {
            None => None,
            Some(value) => Some(ids(Some(value), &format!("{at}.createdUnused"))?),
        },
        created_unused_sources: optional_at(
            record.get("createdUnusedSources"),
            &format!("{at}.createdUnusedSources"),
            "a list of makers",
        )?,
        created_played: created_uses(record.get("createdPlayed"), &format!("{at}.createdPlayed"))?,
        cast_or_summoned: card_uses(
            record.get("castOrSummoned"),
            &format!("{at}.castOrSummoned"),
            "cast or summon",
            "casts and summons",
        )?,
        starship_pieces_fused: seat_count(
            record.get("starshipPiecesFused"),
            &format!("{at}.starshipPiecesFused"),
        )?,
        starships_launched: seat_count(
            record.get("starshipsLaunched"),
            &format!("{at}.starshipsLaunched"),
        )?,
        picks: optional_at(record.get("picks"), &format!("{at}.picks"), "a list of picks")?,
        swing_turns: match record.get("swingTurns") {
            None | Some(Value::Null) => None,
            Some(value) => Some(
                serde_json::from_value::<Vec<SwingTurn>>(value.clone())
                    .map_err(|_| EngineError::new(format!("{at}.swingTurns is not a list of turn rows")))?,
            ),
        },
    };
    if let Some(Value::Array(turns)) = record.get("playedTurns") {
        let mut out: Vec<i32> = Vec::with_capacity(turns.len());
        for (idx, turn) in turns.iter().enumerate() {
            match whole_number(turn)
                .filter(|t| *t >= 1)
                .and_then(|t| i32::try_from(t).ok())
            {
                Some(turn) => out.push(turn),
                None => {
                    return Err(EngineError::new(format!(
                        "{at}.playedTurns[{idx}] is not a positive whole number"
                    )));
                }
            }
        }
        summary.played_turns = Some(out);
    }
    if let Some(Value::Array(flags)) = record.get("playedRadiant") {
        let mut out: Vec<bool> = Vec::with_capacity(flags.len());
        for (idx, flag) in flags.iter().enumerate() {
            match flag.as_bool() {
                Some(b) => out.push(b),
                None => {
                    return Err(EngineError::new(format!(
                        "{at}.playedRadiant[{idx}] is not a boolean"
                    )));
                }
            }
        }
        summary.played_radiant = Some(out);
    }
    Ok(summary)
}

/// A record read back from JSON, checked field by field. Refuses with an error naming the first bad
/// field (TS threw it), in TS's order.
pub fn parse_game_record(value: &Value) -> Result<GameRecord, EngineError> {
    let Some(record) = value.as_object() else {
        return Err(EngineError::new("a game record is an object"));
    };
    let Some(pilots) = is_record(record.get("pilots")) else {
        return Err(EngineError::new("pilots is not an object"));
    };
    let Some(game) = is_record(record.get("game")) else {
        return Err(EngineError::new("game is not an object"));
    };
    let Some(seats) = is_record(game.get("seats")) else {
        return Err(EngineError::new("game.seats is not an object"));
    };
    let Some(turns) = game
        .get("turns")
        .and_then(whole_number)
        .filter(|turns| *turns >= 0)
        .and_then(|turns| i32::try_from(turns).ok())
    else {
        return Err(EngineError::new("game.turns is not a whole number"));
    };
    // Struct fields are evaluated in the order written, which is TS's object literal's.
    Ok(GameRecord {
        id: text(record.get("id"), "id")?,
        source: one_of(record.get("source"), GAME_SOURCES, "source")?,
        mode: one_of(record.get("mode"), GAME_MODES, "mode")?,
        patch: text(record.get("patch"), "patch")?,
        pilots: PerPlayer {
            p1: one_of(pilots.get("p1"), PILOTS, "pilots.p1")?,
            p2: one_of(pilots.get("p2"), PILOTS, "pilots.p2")?,
        },
        game: GameSummary {
            first: one_of(game.get("first"), &PLAYER_IDS, "game.first")?,
            winner: one_of(game.get("winner"), Winner::ALL, "game.winner")?,
            reason: one_of(game.get("reason"), GAME_OVER_REASONS, "game.reason")?,
            turns,
            seats: PerPlayer {
                p1: seat_summary(seats.get("p1"), "game.seats.p1")?,
                p2: seat_summary(seats.get("p2"), "game.seats.p2")?,
            },
        },
        build: record_build(record.get("build"))?,
    })
}

/// R1367000: a record's build, absent (or null) on a record written before builds were recorded.
fn record_build(value: Option<&Value>) -> Result<Option<RecordBuild>, EngineError> {
    let Some(value) = value.filter(|value| !value.is_null()) else {
        return Ok(None);
    };
    let Some(build) = value.as_object() else {
        return Err(EngineError::new("build is not an object"));
    };
    Ok(Some(RecordBuild {
        commit: text(build.get("commit"), "build.commit")?,
        ai_generation: seat_count(build.get("aiGeneration"), "build.aiGeneration")?,
    }))
}

/// Records written one JSON object per line, as a development run writes them. Blank lines are skipped.
pub fn parse_game_record_lines(contents: &str) -> Result<Vec<GameRecord>, EngineError> {
    let mut records: Vec<GameRecord> = Vec::new();
    for (index, line) in contents.split('\n').enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let parsed = serde_json::from_str::<Value>(line)
            .map_err(|error| error.to_string())
            .and_then(|value| parse_game_record(&value).map_err(|error| error.message));
        match parsed {
            Ok(record) => records.push(record),
            Err(message) => {
                return Err(EngineError::new(format!("line {}: {}", index + 1, message)));
            }
        }
    }
    Ok(records)
}

// SPEC §9.11, R376–R378: card win rates read off game records. The records here are written by hand,
// so each figure can be counted on the fingers; the engine's `summarize_game` (game_summary's tests)
// and the two writers (the server's game-records tests, the AI's dev-run tests) prove the records
// themselves.
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn list(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|id| id.to_string()).collect()
    }

    /// TS `seat()`: deck a, b, c and nothing else.
    fn seat_default() -> SeatSummary {
        seat(&["a", "b", "c"], &[], &[], &[])
    }

    fn seat(deck: &[&str], opening: &[&str], drawn: &[&str], played: &[&str]) -> SeatSummary {
        SeatSummary {
            deck: list(deck),
            opening: list(opening),
            drawn: list(drawn),
            played: list(played),
            played_turns: None,
            played_radiant: None,
            held_radiant: None,
            fatigue_draws: None,
            fatigue_damage: None,
            traps_set: None,
            traps_fired: None,
            position_switches: None,
            radiant_upgrades: None,
            created_used: None,
            created_unused: None,
            created_played: None,
            cast_or_summoned: None,
            starship_pieces_fused: None,
            starships_launched: None,
            played_variants: None,
            created_unused_sources: None,
            picks: None,
            swing_turns: None,
        }
    }

    /// TS `record({ winner })` with nothing else given.
    fn record_won_by(winner: Winner) -> GameRecord {
        GameRecord {
            id: "m1".to_string(),
            source: GameSource::Live,
            mode: GameMode::Bo1,
            patch: "v0.1.1".to_string(),
            pilots: PerPlayer::new(Pilot::Human, Pilot::Human),
            game: GameSummary {
                first: PlayerId::P1,
                winner,
                reason: if winner == Winner::Draw {
                    GameOverReason::TurnCap
                } else {
                    GameOverReason::HeroDeath
                },
                turns: 12,
                seats: PerPlayer::new(seat_default(), seat_default()),
            },
            build: None,
        }
    }

    fn record() -> GameRecord {
        record_won_by(Winner::P1)
    }

    fn game(
        winner: Winner,
        reason: GameOverReason,
        turns: i32,
        p1: SeatSummary,
        p2: SeatSummary,
    ) -> GameSummary {
        GameSummary {
            first: PlayerId::P1,
            winner,
            reason,
            turns,
            seats: PerPlayer::new(p1, p2),
        }
    }

    fn stats_of<'a>(report: &'a CardStatsReport, card: &str) -> &'a CardStats {
        report
            .cards
            .iter()
            .find(|stats| stats.card == card)
            .unwrap_or_else(|| panic!("no entry for {card}"))
    }

    fn tally(games: i32, wins: i32, draws: i32) -> Tally {
        Tally { games, wins, draws }
    }

    fn live() -> CardStatsFilter {
        DEFAULT_CARD_STATS_FILTER.clone()
    }

    /// `line.split(/\s{2,}/)`: the cells of a table line, split on runs of two or more spaces.
    fn split_wide(line: &str) -> Vec<String> {
        let mut cells: Vec<String> = Vec::new();
        let mut cell = String::new();
        let mut run = String::new();
        for character in line.chars() {
            if character.is_whitespace() {
                run.push(character);
                continue;
            }
            if run.chars().count() >= 2 {
                cells.push(std::mem::take(&mut cell));
            } else {
                cell.push_str(&run);
            }
            run.clear();
            cell.push(character);
        }
        if run.chars().count() >= 2 {
            cells.push(std::mem::take(&mut cell));
        } else {
            cell.push_str(&run);
        }
        cells.push(cell);
        cells
    }

    #[test]
    fn game_over_reasons_are_exhaustive() {
        assert_eq!(GAME_OVER_REASONS, GameOverReason::ALL);
    }

    mod card_win_rates {
        use super::*;
        use crate::config::{DORMANT_STARSHIP_DEF_ID, GLITCH_DEF_ID};

        /// R3022000: a card's balance tier (`CardTier`) against the field, `tier_of` its adjusted win
        /// rate and range; `None` when it has no adjusted win rate. The server reads the two itself
        /// (crates/server/src/api/stats.rs), so only these tests compose them.
        fn card_tier(stats: &CardStats, field: &StatsField) -> Option<CardTier> {
            let rate = adjusted_win_rate(stats, field)?;
            let (low, high) = adjusted_interval(stats, field)?;
            Some(tier_of(rate, low, high))
        }

        #[test]
        fn r377_counts_every_breakdown_over_the_decks_that_held_the_card_a_mirror_once_per_deck() {
            let games = vec![
                // p1 wins going first. p1 opens with a, draws b and plays a; c stays in its library.
                GameRecord {
                    id: "g1".to_string(),
                    game: game(
                        Winner::P1,
                        GameOverReason::HeroDeath,
                        9,
                        seat(&["a", "b", "c"], &["a"], &["b"], &["a"]),
                        // p2 holds a too: the mirror counts it once more, as a loss going second.
                        seat(&["a", "d"], &["core-t-coin", "d"], &["a"], &["d"]),
                    ),
                    ..record()
                },
                // p2 wins going second with a in its opening hand, played.
                GameRecord {
                    id: "g2".to_string(),
                    game: game(
                        Winner::P2,
                        GameOverReason::Concede,
                        4,
                        seat(&["b", "c"], &["b", "c"], &[], &["c"]),
                        seat(&["a", "b"], &["a"], &[], &["a", "a"]),
                    ),
                    ..record_won_by(Winner::P2)
                },
                // A draw: both decks hold b, drawn and never played.
                GameRecord {
                    id: "g3".to_string(),
                    game: game(
                        Winner::Draw,
                        GameOverReason::TurnCap,
                        30,
                        seat(&["b"], &[], &["b"], &[]),
                        seat(&["b"], &["b"], &[], &[]),
                    ),
                    ..record()
                },
            ];

            let report = card_stats(&games, &live());
            assert_eq!(report.games, 3);
            assert_eq!(report.decks, 6);
            let cards: Vec<&str> = report.cards.iter().map(|stats| stats.card.as_str()).collect();
            assert_eq!(cards, ["a", "b", "c", "d"]);

            let a = stats_of(&report, "a");
            assert_eq!(a.in_deck, tally(3, 2, 0));
            assert_eq!(a.opening_hand, tally(2, 2, 0));
            assert_eq!(a.going_first, tally(1, 1, 0));
            assert_eq!(a.going_second, tally(2, 1, 0));
            // Played twice in g2 is still one game.
            assert_eq!(a.played, tally(2, 2, 0));
            // g1's p2 drew a and never played it.
            assert_eq!(a.drawn_not_played, tally(1, 0, 0));

            let b = stats_of(&report, "b");
            assert_eq!(b.in_deck, tally(5, 2, 2));
            assert_eq!(b.opening_hand, tally(2, 0, 1));
            assert_eq!(b.played, tally(0, 0, 0));
            // g1 p1 (drawn), g2 p1 (opening), g3 both: never played. g2 p2 held b and never drew it.
            assert_eq!(b.drawn_not_played, tally(4, 1, 2));

            // c never reached g1's hand, so it is in neither side of the delta there.
            let c = stats_of(&report, "c");
            assert_eq!(c.in_deck.games, 2);
            assert_eq!(c.played, tally(1, 0, 0));
            assert_eq!(c.drawn_not_played, tally(0, 0, 0));

            // The Coin was in an opening hand and is in no deck, so it has no entry.
            assert!(!report.cards.iter().any(|stats| stats.card == "core-t-coin"));
        }

        #[test]
        fn r377_puts_a_card_played_without_being_drawn_on_the_played_side_never_the_baseline() {
            let made = GameRecord {
                game: game(
                    Winner::P1,
                    GameOverReason::HeroDeath,
                    8,
                    seat(&["a"], &[], &[], &["a"]),
                    seat(&["z"], &[], &[], &[]),
                ),
                ..record()
            };
            let report = card_stats(&[made], &live());
            let a = stats_of(&report, "a");
            assert_eq!(a.played.games, 1);
            assert_eq!(a.drawn_not_played.games, 0);
        }

        #[test]
        fn r377_defines_the_played_delta_against_the_drawn_but_not_played_baseline_in_points() {
            let stats = CardStats {
                card: "a".to_string(),
                in_deck: tally(10, 5, 0),
                opening_hand: tally(0, 0, 0),
                going_first: tally(5, 3, 0),
                going_second: tally(5, 2, 0),
                played: tally(4, 3, 0),
                drawn_not_played: tally(5, 2, 1),
                played_radiant: tally(0, 0, 0),
                played_normal: tally(0, 0, 0),
                seen_radiant: tally(0, 0, 0),
                seen_normal: tally(0, 0, 0),
                created_played: tally(0, 0, 0),
                created_not_played: tally(0, 0, 0),
                created_played_radiant: tally(0, 0, 0),
                created_played_normal: tally(0, 0, 0),
                swing: Sparse::default(),
                created_swing: Sparse::default(),
                choices: Sparse::default(),
            };
            assert_eq!(win_rate(&stats.played), Some(0.75));
            assert_eq!(win_rate(&stats.drawn_not_played), Some(0.4));
            let delta = played_delta(&stats).unwrap();
            assert!((delta - 0.35).abs() < 0.005);
            assert_eq!(format_delta(played_delta(&stats)), "+35.0");
            assert_eq!(format_delta(Some(-0.082)), "-8.2");
            assert_eq!(win_rate(&stats.opening_hand), None);
            assert_eq!(
                played_delta(&CardStats {
                    drawn_not_played: tally(0, 0, 0),
                    ..stats.clone()
                }),
                None
            );
            assert_eq!(format_delta(None), "—");
        }

        #[test]
        fn r2427000_never_drawn_is_in_deck_less_both_drawn_sides_and_the_drawn_delta_needs_both() {
            let stats = CardStats {
                card: "a".to_string(),
                in_deck: tally(20, 9, 3),
                opening_hand: tally(0, 0, 0),
                going_first: tally(0, 0, 0),
                going_second: tally(0, 0, 0),
                played: tally(8, 6, 1),
                drawn_not_played: tally(4, 1, 1),
                played_radiant: tally(0, 0, 0),
                played_normal: tally(0, 0, 0),
                seen_radiant: tally(0, 0, 0),
                seen_normal: tally(0, 0, 0),
                created_played: tally(0, 0, 0),
                created_not_played: tally(0, 0, 0),
                created_played_radiant: tally(0, 0, 0),
                created_played_normal: tally(0, 0, 0),
                swing: Sparse::default(),
                created_swing: Sparse::default(),
                choices: Sparse::default(),
            };
            assert_eq!(not_drawn(&stats), tally(8, 2, 1));
            let delta = drawn_delta(&stats).unwrap();
            assert!((delta - (7.0 / 12.0 - 0.25)).abs() < 1e-12);
            assert_eq!(format_delta(drawn_delta(&stats)), "+33.3");
            // Nothing ever reached the hand: no baseline and no delta.
            let never_drawn = CardStats {
                in_deck: tally(12, 7, 2),
                ..stats.clone()
            };
            assert_eq!(not_drawn(&never_drawn), tally(0, 0, 0));
            assert_eq!(drawn_delta(&never_drawn), None);
            // Nothing ever left it: never drawn is the whole deck, and still no delta.
            let never_played = CardStats {
                played: tally(0, 0, 0),
                drawn_not_played: tally(0, 0, 0),
                ..stats.clone()
            };
            assert_eq!(not_drawn(&never_played), never_played.in_deck);
            assert_eq!(drawn_delta(&never_played), None);
        }

        /// R2777000, R2895000: `games` drawn games won at `seen_rate`, and as many never drawn won at `never_rate`.
        fn seen_and_unseen(games: i32, seen_rate: f64, never_rate: f64) -> CardStats {
            let wins = |rate: f64| (f64::from(games) * rate).round() as i32;
            CardStats {
                card: "a".to_string(),
                in_deck: tally(2 * games, wins(seen_rate) + wins(never_rate), 0),
                opening_hand: tally(0, 0, 0),
                going_first: tally(0, 0, 0),
                going_second: tally(0, 0, 0),
                played: tally(games, wins(seen_rate), 0),
                drawn_not_played: tally(0, 0, 0),
                played_radiant: tally(0, 0, 0),
                played_normal: tally(0, 0, 0),
                seen_radiant: tally(0, 0, 0),
                seen_normal: tally(0, 0, 0),
                created_played: tally(0, 0, 0),
                created_not_played: tally(0, 0, 0),
                created_played_radiant: tally(0, 0, 0),
                created_played_normal: tally(0, 0, 0),
                swing: Sparse::default(),
                created_swing: Sparse::default(),
                choices: Sparse::default(),
            }
        }

        #[test]
        fn r2777000_the_adjusted_win_rate_keeps_as_much_of_the_drawn_delta_as_the_games_seen_and_unseen_back()
        {
            let card = seen_and_unseen;
            let close = |a: f64, b: f64| (a - b).abs() < 1e-9;
            let weight = |games: f64| {
                let prior = ADJUSTED_WIN_RATE_PRIOR_SPREAD * ADJUSTED_WIN_RATE_PRIOR_SPREAD;
                prior / (prior + 0.25 * (2.0 / games))
            };

            // No lift reads an even game, whatever the deck's own win rate.
            assert!(close(
                adjusted_win_rate(&card(400, 0.7, 0.7), &StatsField::PRIOR).unwrap(),
                ADJUSTED_WIN_RATE_CENTER
            ));
            // The same +20-point lift: 40 games each side keep a sixth of it, 4,000 nearly all.
            let small = adjusted_win_rate(&card(40, 0.6, 0.4), &StatsField::PRIOR).unwrap();
            let large = adjusted_win_rate(&card(4000, 0.6, 0.4), &StatsField::PRIOR).unwrap();
            assert!(close(small, 0.5 + weight(40.0) * 0.2));
            assert!(close(large, 0.5 + weight(4000.0) * 0.2));
            assert!(small < 0.54 && large > 0.69, "{small} {large}");
            // A losing card is pulled up toward an even game just as far.
            assert!(close(
                adjusted_win_rate(&card(40, 0.4, 0.6), &StatsField::PRIOR).unwrap(),
                1.0 - small
            ));
            // The seen games are both drawn sides together.
            let split = CardStats {
                played: tally(30, 18, 0),
                drawn_not_played: tally(10, 6, 0),
                ..card(40, 0.6, 0.4)
            };
            assert_eq!(seen(&split), tally(40, 24, 0));
            assert!(close(
                adjusted_win_rate(&split, &StatsField::PRIOR).unwrap(),
                small
            ));
            // Nothing seen: no adjusted rate.
            let never_seen = CardStats {
                played: tally(0, 0, 0),
                ..card(40, 0.6, 0.4)
            };
            assert_eq!(adjusted_win_rate(&never_seen, &StatsField::PRIOR), None);
            // R3070000 amends this: a card never left undrawn is read against an even game under the prior
            // field, its 40 seen games alone the noise.
            let always_seen = CardStats {
                in_deck: tally(40, 24, 0),
                ..card(40, 0.6, 0.4)
            };
            let held = 0.0025 / (0.0025 + 0.25 / 40.0);
            assert!(close(
                adjusted_win_rate(&always_seen, &StatsField::PRIOR).unwrap(),
                0.5 + held * 0.1
            ));
        }

        #[test]
        fn r2895000_the_adjusted_interval_is_its_posterior_never_wider_than_the_prior_and_narrowing_with_games()
         {
            let close = |a: f64, b: f64| (a - b).abs() < 1e-9;
            let widest = STATS_INTERVAL_Z * ADJUSTED_WIN_RATE_PRIOR_SPREAD;
            // The posterior's spread: the weight times the delta's sampling variance, at an even game.
            let half = |games: f64| {
                let prior = ADJUSTED_WIN_RATE_PRIOR_SPREAD * ADJUSTED_WIN_RATE_PRIOR_SPREAD;
                let noise = 0.25 * (2.0 / games);
                STATS_INTERVAL_Z * (prior / (prior + noise) * noise).sqrt()
            };

            // R2777000's examples: +20 points over 40 games each side, 53.3% (44.4% to 62.3%); over 4,000,
            // 69.0% (66.9% to 71.2%).
            let mut last = widest;
            for (games, low, high) in [(40, 0.444, 0.623), (4000, 0.669, 0.712)] {
                let card = seen_and_unseen(games, 0.6, 0.4);
                let rate = adjusted_win_rate(&card, &StatsField::PRIOR).unwrap();
                let (from, to) = adjusted_interval(&card, &StatsField::PRIOR).unwrap();
                assert!(close(rate - from, half(f64::from(games))), "{games}: {from}");
                assert!(close(to - rate, half(f64::from(games))), "{games}: {to}");
                assert!(
                    (from - low).abs() < 5e-4 && (to - high).abs() < 5e-4,
                    "{games}: {from} {to}"
                );
                // It holds the rate, is never wider than the prior's own ± z·τ, and narrows with games.
                assert!(from < rate && rate < to);
                assert!(to - rate < widest && to - rate < last, "{games}: {}", to - rate);
                last = to - rate;
            }
            // A handful of games keeps nearly the prior's whole width; no lift is centred on an even game.
            let (from, to) = adjusted_interval(&seen_and_unseen(2, 0.5, 0.5), &StatsField::PRIOR).unwrap();
            assert!(close(from + to, 2.0 * ADJUSTED_WIN_RATE_CENTER));
            assert!(to - ADJUSTED_WIN_RATE_CENTER > 0.95 * widest, "{to}");
            // No adjusted rate, no interval.
            let never_seen = CardStats {
                played: tally(0, 0, 0),
                ..seen_and_unseen(40, 0.6, 0.4)
            };
            assert_eq!(adjusted_interval(&never_seen, &StatsField::PRIOR), None);
        }

        /// R3022000: `count` cards of `games` a side, the first half lifted to +10 points (56% seen,
        /// 46% never drawn) and the rest to −4 (48% against 52%): a field whose mean delta is +3.
        fn lifted_field(count: usize, games: i32) -> Vec<CardStats> {
            (0..count)
                .map(|at| {
                    if at < count / 2 {
                        seen_and_unseen(games, 0.56, 0.46)
                    } else {
                        seen_and_unseen(games, 0.48, 0.52)
                    }
                })
                .collect()
        }

        #[test]
        fn r3022000_the_field_reads_its_centre_and_its_spread_off_the_cards_drawn_deltas() {
            let close = |a: f64, b: f64| (a - b).abs() < 1e-9;
            let cards = lifted_field(40, 1000);
            let field = stats_field(&cards, 1);
            // Equal games, so equal weights: the centre is the mean delta, and τ² the deltas' sample
            // variance less their sampling variance.
            let noise: f64 = 0.25 * (2.0 / 1000.0);
            let variance = 40.0 * 0.07 * 0.07 / 39.0;
            assert_eq!(field.cards, 40);
            assert!(close(field.center, 0.03), "{}", field.center);
            assert!(close(field.spread, (variance - noise).sqrt()), "{}", field.spread);

            // An average card reads an even game; a lifted one keeps its distance from the centre as R2777000
            // keeps a delta, at the field's spread.
            let average = seen_and_unseen(1000, 0.515, 0.485);
            assert!(close(
                adjusted_win_rate(&average, &field).unwrap(),
                ADJUSTED_WIN_RATE_CENTER
            ));
            let weight = field.spread * field.spread / (field.spread * field.spread + noise);
            assert!(close(
                adjusted_win_rate(&cards[0], &field).unwrap(),
                0.5 + weight * 0.07
            ));
            // The prior field is R2777000's own figure.
            assert!(close(
                adjusted_win_rate(&cards[0], &StatsField::PRIOR).unwrap(),
                0.5 + 0.0025 / (0.0025 + noise) * 0.10
            ));

            // Too few cards with both sides keep the prior's centre and spread: a card never seen gives no
            // delta. R3070000: every card still counts toward the baseline.
            let mut few = lifted_field(ADJUSTED_FIELD_MIN_CARDS - 1, 1000);
            few.push(CardStats {
                played: tally(0, 0, 0),
                ..seen_and_unseen(1000, 0.56, 0.46)
            });
            let prior = stats_field(&few, 1);
            assert_eq!(
                (prior.center, prior.spread, prior.cards),
                (
                    StatsField::PRIOR.center,
                    StatsField::PRIOR.spread,
                    StatsField::PRIOR.cards
                )
            );
            assert!(close(prior.baseline, 30300.0 / 60000.0), "{}", prior.baseline);
            assert_eq!(
                stats_field(&lifted_field(ADJUSTED_FIELD_MIN_CARDS, 1000), 1).cards,
                ADJUSTED_FIELD_MIN_CARDS
            );

            // Cards all alike read the floor, never a spread of 0.
            let alike = vec![seen_and_unseen(1000, 0.55, 0.45); 40];
            let flat = stats_field(&alike, 1);
            assert!(close(flat.spread, ADJUSTED_FIELD_SPREAD_FLOOR), "{}", flat.spread);
            assert!(close(flat.center, 0.10));
        }

        #[test]
        fn r3022000_a_card_is_tier_s_above_the_band_f_below_it_and_a_to_d_by_the_band_s_quarters() {
            use CardTier::*;
            // S and F need the rate beyond the band and the 95% range clear of an even game.
            assert_eq!(tier_of(0.56, 0.51, 0.61), S);
            assert_eq!(tier_of(0.56, 0.49, 0.63), A);
            assert_eq!(tier_of(TIER_BAND_HIGH, 0.52, 0.58), A);
            assert_eq!(tier_of(0.44, 0.39, 0.49), F);
            assert_eq!(tier_of(0.44, 0.38, 0.51), D);
            assert_eq!(tier_of(TIER_BAND_LOW, 0.42, 0.48), D);
            // A to D: the band's quarters, each floor its own.
            assert_eq!(tier_of(TIER_A_FROM, 0.4, 0.6), A);
            assert_eq!(tier_of(TIER_A_FROM - 1e-9, 0.4, 0.6), B);
            assert_eq!(tier_of(ADJUSTED_WIN_RATE_CENTER, 0.4, 0.6), B);
            assert_eq!(tier_of(ADJUSTED_WIN_RATE_CENTER - 1e-9, 0.4, 0.6), C);
            assert_eq!(tier_of(TIER_C_FROM, 0.4, 0.6), C);
            assert_eq!(tier_of(TIER_C_FROM - 1e-9, 0.4, 0.6), D);
            assert!((TIER_A_FROM - 0.525).abs() < 1e-12 && (TIER_C_FROM - 0.475).abs() < 1e-12);

            // R2777000's +20-point card: 4,000 games a side is S (69.0%, 66.9% to 71.2%); 40 is only A (53.3%,
            // inside the band, its range reaching 44.4%); the same drop is F; never seen has none.
            assert_eq!(
                card_tier(&seen_and_unseen(4000, 0.6, 0.4), &StatsField::PRIOR),
                Some(S)
            );
            assert_eq!(
                card_tier(&seen_and_unseen(40, 0.6, 0.4), &StatsField::PRIOR),
                Some(A)
            );
            assert_eq!(
                card_tier(&seen_and_unseen(4000, 0.4, 0.6), &StatsField::PRIOR),
                Some(F)
            );
            let never_seen = CardStats {
                played: tally(0, 0, 0),
                ..seen_and_unseen(40, 0.6, 0.4)
            };
            assert_eq!(card_tier(&never_seen, &StatsField::PRIOR), None);
        }

        #[test]
        fn r3070000_a_card_never_left_undrawn_is_read_against_the_average_deck() {
            let close = |a: f64, b: f64| (a - b).abs() < 1e-9;
            // The field of R3022000's test, its floor at 20 never-drawn games: the average card's decks win
            // (20 · 1,020 + 20 · 1,000) of 80,000.
            let cards = lifted_field(40, 1000);
            let field = stats_field(&cards, 20);
            assert_eq!((field.cards, field.drawn_floor), (40, 20));
            assert!(close(field.baseline, 40400.0 / 80000.0), "{}", field.baseline);
            let weight = |games: f64| {
                let prior = field.spread * field.spread;
                prior / (prior + 0.25 / games)
            };

            // A Quickdraw card: in every one of its 500 decks' hands, 300 of them won. Its lift is its win
            // rate less the average deck's, kept at the field's spread with the seen side's noise alone.
            let quickdraw = CardStats {
                in_deck: tally(500, 300, 0),
                played: tally(500, 300, 0),
                ..seen_and_unseen(0, 0.5, 0.5)
            };
            let rate = adjusted_win_rate(&quickdraw, &field).unwrap();
            assert!(
                close(rate, 0.5 + weight(500.0) * (0.6 - field.baseline)),
                "{rate}"
            );
            let (low, high) = adjusted_interval(&quickdraw, &field).unwrap();
            let half = STATS_INTERVAL_Z * (weight(500.0) * 0.25 / 500.0).sqrt();
            assert!(close(rate - low, half) && close(high - rate, half));
            assert_eq!(card_tier(&quickdraw, &field), Some(CardTier::S));

            // Ten never-drawn games, below the floor: read against the average deck too, from its seen games.
            let rarely_undrawn = CardStats {
                in_deck: tally(500, 297, 0),
                played: tally(490, 294, 0),
                ..seen_and_unseen(0, 0.5, 0.5)
            };
            assert_eq!(not_drawn(&rarely_undrawn), tally(10, 3, 0));
            assert!(close(
                adjusted_win_rate(&rarely_undrawn, &field).unwrap(),
                0.5 + weight(490.0) * (0.6 - field.baseline)
            ));
            // At the floor, the drawn delta as before.
            let drawn = seen_and_unseen(20, 0.6, 0.4);
            let noise = 0.25 * (2.0 / 20.0);
            let kept = field.spread * field.spread / (field.spread * field.spread + noise);
            assert!(close(
                adjusted_win_rate(&drawn, &field).unwrap(),
                0.5 + kept * (0.2 - field.center)
            ));

            // The Dormant Starship's games are a tally of their own: the same figure, and its range.
            let (made, (from, to)) = held_adjusted(&tally(500, 300, 0), &field).unwrap();
            assert!(close(made, rate) && close(from, low) && close(to, high));
            assert_eq!(held_adjusted(&tally(0, 0, 0), &field), None);
        }

        /// R4082000: a Created card whose `games` seats won at `rate`, half of them having used a copy.
        fn made_at(card: &str, games: i32, rate: f64) -> CreatedStats {
            let wins = (f64::from(games) * rate).round() as i32;
            CreatedStats {
                card: card.to_string(),
                created_played: tally(games / 2, wins / 2, 0),
                created_not_played: tally(games - games / 2, wins - wins / 2, 0),
                created_played_radiant: tally(0, 0, 0),
                created_played_normal: tally(games / 2, wins / 2, 0),
                swing: SwingTally::default(),
            }
        }

        #[test]
        fn r4082000_a_created_card_is_read_against_the_created_cards_an_average_one_reading_an_even_game() {
            let close = |a: f64, b: f64| (a - b).abs() < 1e-9;
            let deck = StatsField {
                baseline: 0.5,
                drawn_floor: 20,
                ..StatsField::PRIOR
            };
            // Forty Created cards, each made by 1,000 seats: half won 60%, half 52%. A seat makes one only
            // once it played what makes it, so they average 6 points over the average deck.
            let mut created: Vec<CreatedStats> = (0..40)
                .map(|at| made_at(&format!("t{at}"), 1000, if at < 20 { 0.60 } else { 0.52 }))
                .collect();
            assert_eq!(created[0].made(), tally(1000, 600, 0));
            // Below the floor, The Coin and a card only a rule makes give no lift.
            created.push(made_at("rare", 19, 1.0));
            created.push(made_at(COIN_DEF_ID, 1000, 0.40));
            created.push(made_at(DORMANT_STARSHIP_DEF_ID, 1000, 0.40));
            let field = created_field(&created, &deck);
            let noise: f64 = 0.25 / 1000.0;
            let variance = 40.0 * 0.04 * 0.04 / 39.0;
            assert_eq!((field.cards, field.drawn_floor), (40, 20));
            assert!(close(field.center, 0.06), "{}", field.center);
            assert!(close(field.spread, (variance - noise).sqrt()), "{}", field.spread);
            assert!(close(field.baseline, 0.56), "{}", field.baseline);

            // An average Created card reads an even game; one 4 points above them keeps its distance as the
            // field's spread lets it, with R3070000's range.
            let average = made_at("average", 1000, 0.56);
            let (rate, (low, high)) = created_adjusted(&average, &field, &deck).unwrap();
            assert!(close(rate, ADJUSTED_WIN_RATE_CENTER), "{rate}");
            let weight = field.spread * field.spread / (field.spread * field.spread + noise);
            let (rate, (low_lifted, high_lifted)) = created_adjusted(&created[0], &field, &deck).unwrap();
            assert!(close(rate, 0.5 + weight * 0.04), "{rate}");
            let half = STATS_INTERVAL_Z * (weight * noise).sqrt();
            assert!(close(rate - low_lifted, half) && close(high_lifted - rate, half));
            assert!(close(high - low, high_lifted - low_lifted));
            assert_eq!(tier_of(rate, low_lifted, high_lifted), CardTier::A);
            // Read against the average deck instead, the same card would be a nerf candidate.
            let (deck_rate, (deck_low, deck_high)) = held_adjusted(&created[0].made(), &deck).unwrap();
            assert_eq!(tier_of(deck_rate, deck_low, deck_high), CardTier::S);

            // The Coin, dealt to every second seat before any play, and the cards only a rule makes are read
            // against the average deck.
            for card in [COIN_DEF_ID, GLITCH_DEF_ID, DORMANT_STARSHIP_DEF_ID] {
                assert!(made_by_the_rules(card), "{card}");
                let made = made_at(card, 1000, 0.48);
                assert_eq!(
                    created_adjusted(&made, &field, &deck),
                    held_adjusted(&made.made(), &deck)
                );
            }
            assert!(!made_by_the_rules("t0"));
            // No seat made one: no rate.
            assert_eq!(created_adjusted(&made_at("none", 0, 0.5), &field, &deck), None);

            // Too few Created cards with the floor: the deck field, and each card read against the average deck.
            let few = created_field(&created[..29], &deck);
            assert_eq!(
                (few.cards, few.center, few.baseline, few.spread),
                (0, 0.0, 0.5, deck.spread)
            );
            assert_eq!(
                created_adjusted(&created[0], &few, &deck),
                held_adjusted(&created[0].made(), &deck)
            );
        }

        #[test]
        fn r378_reads_live_games_only_unless_a_development_run_is_asked_for_by_name() {
            let records = vec![
                GameRecord {
                    id: "live-1".to_string(),
                    source: GameSource::Live,
                    ..record_won_by(Winner::P1)
                },
                GameRecord {
                    id: "dev-1".to_string(),
                    source: GameSource::Dev,
                    pilots: PerPlayer::new(Pilot::Ai, Pilot::Ai),
                    ..record_won_by(Winner::P2)
                },
                GameRecord {
                    id: "dev-2".to_string(),
                    source: GameSource::Dev,
                    pilots: PerPlayer::new(Pilot::Ai, Pilot::Ai),
                    ..record_won_by(Winner::P2)
                },
            ];
            assert_eq!(DEFAULT_CARD_STATS_FILTER.source, SourceFilter::Live);
            assert_eq!(card_stats(&records, &DEFAULT_CARD_STATS_FILTER).games, 1);
            assert_eq!(
                stats_of(&card_stats(&records, &DEFAULT_CARD_STATS_FILTER), "a")
                    .in_deck
                    .wins,
                1
            );
            let dev = CardStatsFilter {
                source: SourceFilter::Dev,
                ..live()
            };
            assert_eq!(card_stats(&records, &dev).games, 2);
            let all = CardStatsFilter {
                source: SourceFilter::All,
                ..live()
            };
            assert_eq!(card_stats(&records, &all).games, 3);
        }

        #[test]
        fn r377_filters_by_any_combination_of_match_type_patch_and_pilot() {
            let records = vec![
                GameRecord {
                    id: "1".to_string(),
                    mode: GameMode::Bo1,
                    patch: "v0.1.1".to_string(),
                    ..record()
                },
                GameRecord {
                    id: "2".to_string(),
                    mode: GameMode::Random,
                    patch: "v0.1.1".to_string(),
                    ..record()
                },
                GameRecord {
                    id: "3".to_string(),
                    mode: GameMode::Bo3,
                    patch: "v0.2.3".to_string(),
                    ..record()
                },
                // A practice-shaped record: one human seat, one AI seat. The AI's deck holds only z.
                GameRecord {
                    id: "4".to_string(),
                    mode: GameMode::Random,
                    patch: "v0.2.3".to_string(),
                    pilots: PerPlayer::new(Pilot::Human, Pilot::Ai),
                    game: game(
                        Winner::P2,
                        GameOverReason::HeroDeath,
                        10,
                        seat_default(),
                        seat(&["z"], &[], &[], &[]),
                    ),
                    ..record()
                },
            ];
            let games = |mode: Option<GameMode>, patch: Option<&str>| -> i32 {
                let filter = CardStatsFilter {
                    mode,
                    patch: patch.map(str::to_string),
                    ..live()
                };
                card_stats(&records, &filter).games
            };

            assert_eq!(games(None, None), 4);
            assert_eq!(games(Some(GameMode::Random), None), 2);
            assert_eq!(games(None, Some("v0.2.3")), 2);
            assert_eq!(games(Some(GameMode::Random), Some("v0.2.3")), 1);
            assert_eq!(games(Some(GameMode::Bo1), Some("v0.2.3")), 0);

            // Pilots count seats: record 4's human seat holds a, its AI seat z.
            let by_pilot = |pilot: PilotFilter| card_stats(&records, &CardStatsFilter { pilot, ..live() });
            let human = by_pilot(PilotFilter::Human);
            assert_eq!(human.decks, 7);
            let human_cards: Vec<&str> = human.cards.iter().map(|stats| stats.card.as_str()).collect();
            assert_eq!(human_cards, ["a", "b", "c"]);
            let ai = by_pilot(PilotFilter::Ai);
            assert_eq!(ai.games, 1);
            assert_eq!(ai.decks, 1);
            let ai_cards: Vec<&str> = ai.cards.iter().map(|stats| stats.card.as_str()).collect();
            assert_eq!(ai_cards, ["z"]);
            assert_eq!(stats_of(&ai, "z").in_deck, tally(1, 1, 0));
            let unified = by_pilot(PilotFilter::Unified);
            assert_eq!(unified.decks, 8);
            assert_eq!(stats_of(&unified, "a").in_deck.games, 7);
        }

        #[test]
        fn r377_shows_every_breakdown_for_each_card_with_its_games_beside_every_win_rate() {
            let report = card_stats(
                &[GameRecord {
                    game: game(
                        Winner::P1,
                        GameOverReason::HeroDeath,
                        9,
                        seat(&["a"], &["a"], &[], &["a"]),
                        seat(&["b"], &[], &["b"], &[]),
                    ),
                    ..record()
                }],
                &CardStatsFilter {
                    mode: Some(GameMode::Bo1),
                    patch: Some("v0.1.1".to_string()),
                    pilot: PilotFilter::Human,
                    ..live()
                },
            );
            let names: IndexMap<&str, &str> = [("a", "Alpha")].into_iter().collect();
            let text = format_card_stats(&report, |card| names.get(card).map(|name| name.to_string()));
            let lines: Vec<&str> = text.split('\n').collect();

            assert_eq!(
                lines[0],
                "Card win rates: live games, Best of 1, patch v0.1.1, human pilots."
            );
            assert_eq!(lines[1], "1 games, 2 decks.");
            // The table starts after the blank line under the legend.
            let blank = lines.iter().position(|line| line.is_empty()).unwrap();
            let heading = lines[blank + 1];
            assert!(heading.starts_with("Card "));
            for breakdown in BREAKDOWNS {
                assert!(heading.contains(&BREAKDOWN_TITLES[*breakdown]));
            }
            assert!(heading.contains("Not drawn"));
            assert!(heading.contains("Drawn Δ"));
            assert!(!heading.contains("Played Δ"));

            let alpha = lines.iter().find(|line| line.starts_with("a Alpha")).unwrap();
            // In deck, opening hand, going first, going second, played, drawn-not-played, played-radiant, played-normal, not drawn; then the delta.
            assert_eq!(
                split_wide(alpha)[1..],
                [
                    "100.0% (1)",
                    "100.0% (1)",
                    "100.0% (1)",
                    "— (0)",
                    "100.0% (1)",
                    "— (0)",
                    "— (0)",
                    "— (0)",
                    "— (0)",
                    "—"
                ]
            );
            let beta = lines.iter().find(|line| line.starts_with("b ")).unwrap();
            assert_eq!(
                split_wide(beta)[1..],
                [
                    "0.0% (1)", "— (0)", "— (0)", "0.0% (1)", "— (0)", "0.0% (1)", "— (0)", "— (0)", "— (0)",
                    "—"
                ]
            );

            assert_eq!(format_tally(&tally(3, 1, 1)), "33.3% (3)");
            assert_eq!(
                describe_filter(&CardStatsFilter {
                    source: SourceFilter::All,
                    mode: None,
                    patch: None,
                    pilot: PilotFilter::Unified
                }),
                "live games and AI development runs, every mode, every patch, human and AI pilots (unified)"
            );
            assert_eq!(
                describe_filter(&CardStatsFilter {
                    source: SourceFilter::Dev,
                    mode: Some(GameMode::Random),
                    patch: Some("v0.2.3".to_string()),
                    pilot: PilotFilter::Ai
                }),
                "AI development runs, All Random, patch v0.2.3, AI pilots"
            );
        }

        #[test]
        fn r1147000_splits_the_played_decks_by_the_face_the_card_was_played_on() {
            let mut s1 = seat(&["a", "b"], &[], &[], &["a", "b", "a"]);
            s1.played_radiant = Some(vec![false, false, true]);
            let mut s2 = seat(&["a"], &[], &[], &["a"]);
            s2.played_radiant = Some(vec![false]);

            let m1 = GameRecord {
                id: "m1".to_string(),
                game: game(Winner::P1, GameOverReason::HeroDeath, 5, s1, s2),
                ..record()
            };

            let s1_m2 = seat(&["a"], &[], &[], &["a"]);
            let mut s2_m2 = seat(&["a"], &[], &[], &["a"]);
            s2_m2.played_radiant = Some(vec![true, true]); // wrong length

            let m2 = GameRecord {
                id: "m2".to_string(),
                game: game(Winner::P2, GameOverReason::HeroDeath, 5, s1_m2, s2_m2),
                ..record()
            };

            let report = card_stats(&[m1, m2], &live());
            let stats_a = stats_of(&report, "a");
            assert_eq!(stats_a.played, tally(4, 2, 0));
            assert_eq!(stats_a.played_radiant, tally(1, 1, 0));
            assert_eq!(stats_a.played_normal, tally(1, 0, 0));

            let stats_b = stats_of(&report, "b");
            assert_eq!(stats_b.played_normal, tally(1, 1, 0));

            let mut json_a = serde_json::to_value(stats_a).unwrap();
            json_a.as_object_mut().unwrap().remove("playedRadiant");
            json_a.as_object_mut().unwrap().remove("playedNormal");
            let deserialized: CardStats = serde_json::from_value(json_a).unwrap();
            assert_eq!(deserialized.played_radiant, tally(0, 0, 0));
            assert_eq!(deserialized.played_normal, tally(0, 0, 0));
        }

        #[test]
        fn r5054000_splits_the_seen_decks_by_the_face_the_card_was_seen_on_played_or_not() {
            let cast = |card: &str, radiant: bool| CreatedUse {
                card: card.to_string(),
                turn: 3,
                radiant,
                variant: None,
                source: None,
            };
            // P1 holds a Radiant and never plays it, sees b and plays it normal, casts c Radiant from its deck and
            // never draws d; P2 plays a Radiant from its hand, which it held so.
            let mut s1 = seat(&["a", "b", "c", "d"], &["a"], &["b"], &["b"]);
            s1.held_radiant = Some(vec!["a".to_string()]);
            s1.played_radiant = Some(vec![false]);
            s1.cast_or_summoned = Some(vec![cast("c", true)]);
            let mut s2 = seat(&["a"], &[], &["a"], &["a"]);
            s2.held_radiant = Some(vec!["a".to_string()]);
            s2.played_radiant = Some(vec![true]);
            let m1 = GameRecord {
                id: "m1".to_string(),
                game: game(Winner::P1, GameOverReason::HeroDeath, 5, s1, s2),
                ..record()
            };
            // A record written before the field: its seen cards have no face, even one played Radiant.
            let mut s1_old = seat(&["a"], &["a"], &[], &["a"]);
            s1_old.played_radiant = Some(vec![true]);
            let s2_old = seat(&["b"], &["b"], &[], &[]);
            let m2 = GameRecord {
                id: "m2".to_string(),
                game: game(Winner::P2, GameOverReason::HeroDeath, 5, s1_old, s2_old),
                ..record()
            };

            let report = card_stats(&[m1, m2], &live());
            let a = stats_of(&report, "a");
            assert_eq!(
                a.seen_radiant,
                tally(2, 1, 0),
                "held and never played, and played Radiant"
            );
            assert_eq!(a.seen_normal, tally(0, 0, 0));
            assert_eq!(
                a.played_radiant,
                tally(2, 0, 0),
                "the played split still counts the older record"
            );
            assert_eq!(seen(a), tally(3, 1, 0));
            let b = stats_of(&report, "b");
            assert_eq!(
                b.seen_normal,
                tally(1, 1, 0),
                "the older record's seen b is in neither"
            );
            assert_eq!(b.seen_radiant, tally(0, 0, 0));
            let c = stats_of(&report, "c");
            assert_eq!(c.seen_radiant, tally(1, 1, 0), "cast Radiant from the deck");
            let d = stats_of(&report, "d");
            assert_eq!(
                (d.seen_radiant, d.seen_normal),
                (tally(0, 0, 0), tally(0, 0, 0)),
                "never seen"
            );
            // A face reads its seen games, not its played ones.
            assert_eq!(face_side(a, StatsFace::Radiant), a.seen_radiant);
            assert_eq!(face_side(b, StatsFace::Normal), b.seen_normal);
            // A total folded before the tallies reads them empty, and an empty one is not stored.
            let json = serde_json::to_value(d).unwrap();
            assert!(
                json.get("seenRadiant").is_none() && json.get("seenNormal").is_none(),
                "{json}"
            );
        }
    }

    /// R1044000: the totals read every figure the records gave. Each reference below is the counting
    /// that read the records themselves before the totals (`card_stats` here, `card_drills` in the
    /// server's `api/stats.rs` and `ranked_human_bo1_decklists`' loop in `bots/pool.rs`), kept as it
    /// was so the totals are measured against it.
    mod totals {
        use super::*;

        /// The seats of a record the pilot filter counts, in seat order: the record-by-record
        /// reference the totals are held to.
        fn seats_counted(record: &GameRecord, pilot: PilotFilter) -> Vec<PlayerId> {
            PLAYER_IDS
                .into_iter()
                .filter(|seat| pilot_counts(pilot, record.pilots[*seat]))
                .collect()
        }

        /// `card_stats` as it counted the records themselves.
        fn reference_card_stats(records: &[GameRecord], filter: &CardStatsFilter) -> CardStatsReport {
            let mut by_card: IndexMap<String, CardStats> = IndexMap::new();
            let mut games = 0;
            let mut decks = 0;
            for record in records {
                if !record_matches(record, filter) {
                    continue;
                }
                let seats = seats_counted(record, filter.pilot);
                if seats.is_empty() {
                    continue;
                }
                games += 1;
                for seat in seats {
                    decks += 1;
                    let summary = &record.game.seats[seat];
                    let outcome = outcome_for(&record.game, seat);
                    let opening: IndexSet<&str> = summary.opening.iter().map(String::as_str).collect();
                    let in_hand: IndexSet<&str> = summary
                        .opening
                        .iter()
                        .chain(summary.drawn.iter())
                        .map(String::as_str)
                        .collect();
                    let played: IndexSet<&str> = summary.played.iter().map(String::as_str).collect();
                    let first = record.game.first == seat;
                    let played_radiant: Option<IndexSet<&str>> = summary
                        .played_radiant
                        .as_ref()
                        .filter(|flags| flags.len() == summary.played.len())
                        .map(|flags| {
                            summary
                                .played
                                .iter()
                                .zip(flags.iter())
                                .filter_map(|(id, &radiant)| if radiant { Some(id.as_str()) } else { None })
                                .collect()
                        });
                    let deck: IndexSet<&str> = summary.deck.iter().map(String::as_str).collect();
                    for card in deck {
                        let stats = by_card
                            .entry(card.to_string())
                            .or_insert_with(|| empty_stats(card));
                        count(&mut stats.in_deck, outcome);
                        if opening.contains(card) {
                            count(&mut stats.opening_hand, outcome);
                        }
                        count(
                            if first {
                                &mut stats.going_first
                            } else {
                                &mut stats.going_second
                            },
                            outcome,
                        );
                        if played.contains(card) {
                            count(&mut stats.played, outcome);
                            if let Some(radiant) = &played_radiant {
                                count(
                                    if radiant.contains(card) {
                                        &mut stats.played_radiant
                                    } else {
                                        &mut stats.played_normal
                                    },
                                    outcome,
                                );
                            }
                        } else if in_hand.contains(card) {
                            count(&mut stats.drawn_not_played, outcome);
                        }
                    }
                }
            }
            let mut cards: Vec<CardStats> = by_card.into_values().collect();
            cards.sort_by(|a, b| a.card.cmp(&b.card));
            CardStatsReport {
                filter: filter.clone(),
                games,
                decks,
                cards,
                created: Vec::new(),
                choices: Vec::new(),
            }
        }

        /// The server's `seat_counted`: a development seat always counts, a live one when the pilot
        /// is merged or names it.
        fn seat_counted(source: GameSource, pilot: Pilot, live_pilot: PilotFilter) -> bool {
            source == GameSource::Dev || pilot_counts(live_pilot, pilot)
        }

        type ReferenceDrill = (Vec<(i32, DrillCount)>, Vec<(String, DrillCount)>);

        /// The server's `card_drills`, over the records in id order.
        fn reference_card_drills(
            records: &[GameRecord],
            live_pilot: PilotFilter,
            top: usize,
        ) -> IndexMap<String, ReferenceDrill> {
            type Tallies<'a> = (IndexMap<i32, DrillCount>, IndexMap<&'a str, DrillCount>);
            let mut tallies: IndexMap<&str, Tallies> = IndexMap::new();
            for record in records {
                for seat in PLAYER_IDS {
                    if !seat_counted(record.source, record.pilots[seat], live_pilot) {
                        continue;
                    }
                    let summary = &record.game.seats[seat];
                    let won = record.game.winner == Winner::from(seat);
                    let distinct: IndexSet<&str> = summary.deck.iter().map(String::as_str).collect();
                    for &card_id in &distinct {
                        let (turn_tallies, co_played_tallies) = tallies.entry(card_id).or_default();
                        let mut turns_played_in_game: IndexSet<i32> = IndexSet::new();
                        if let Some(played_turns) = summary
                            .played_turns
                            .as_ref()
                            .filter(|turns| turns.len() == summary.played.len())
                        {
                            for (index, played) in summary.played.iter().enumerate() {
                                if played == card_id
                                    && let Some(turn) = played_turns.get(index).copied()
                                    && turn > 0
                                {
                                    turns_played_in_game.insert(turn);
                                }
                            }
                        }
                        for turn in turns_played_in_game {
                            let tally = turn_tallies.entry(turn).or_default();
                            tally.games += 1;
                            if won {
                                tally.wins += 1;
                            }
                        }
                        for &other_id in &distinct {
                            if other_id == card_id {
                                continue;
                            }
                            let tally = co_played_tallies.entry(other_id).or_default();
                            tally.games += 1;
                            if won {
                                tally.wins += 1;
                            }
                        }
                    }
                }
            }
            tallies
                .into_iter()
                .map(|(card_id, (turn_tallies, co_played_tallies))| {
                    let mut by_turn: Vec<(i32, DrillCount)> = turn_tallies.into_iter().collect();
                    by_turn.sort_by_key(|(turn, _)| *turn);
                    let mut co_played: Vec<(&str, DrillCount)> = co_played_tallies.into_iter().collect();
                    co_played.sort_by_key(|(_, tally)| std::cmp::Reverse(tally.games));
                    co_played.truncate(top);
                    let co_played = co_played
                        .into_iter()
                        .map(|(id, tally)| (id.to_string(), tally))
                        .collect();
                    (card_id.to_string(), (by_turn, co_played))
                })
                .collect()
        }

        /// The ladder bots' loop over a patch's live Best-of-1 records in id order: each distinct
        /// list's first deck, sorted ids, games and wins, in the order first met.
        fn reference_lists(records: &[GameRecord]) -> Vec<(Vec<String>, Vec<String>, i64, i64)> {
            let mut lists: IndexMap<Vec<String>, (Vec<String>, i64, i64)> = IndexMap::new();
            for record in records {
                if record.source != GameSource::Live || record.mode != GameMode::Bo1 {
                    continue;
                }
                for seat in PLAYER_IDS {
                    if record.pilots[seat] != Pilot::Human {
                        continue;
                    }
                    let deck = &record.game.seats[seat].deck;
                    let mut key = deck.clone();
                    key.sort();
                    let list = lists.entry(key).or_insert_with(|| (deck.clone(), 0, 0));
                    list.1 += 1;
                    if record.game.winner.player() == Some(seat) {
                        list.2 += 1;
                    }
                }
            }
            lists
                .into_iter()
                .map(|(key, (deck, games, wins))| (deck, key, games, wins))
                .collect()
        }

        /// A small deterministic generator (xorshift64), so the records are many and varied and the
        /// same on every run.
        struct Draws(u64);

        impl Draws {
            fn next(&mut self) -> u64 {
                self.0 ^= self.0 << 13;
                self.0 ^= self.0 >> 7;
                self.0 ^= self.0 << 17;
                self.0
            }

            fn below(&mut self, n: usize) -> usize {
                usize::try_from(self.next() % n as u64).unwrap_or(0)
            }

            fn pick<'a>(&mut self, from: &[&'a str]) -> &'a str {
                from[self.below(from.len())]
            }
        }

        /// Few cards, so pairs tie often and every tie-break is exercised.
        const CARDS: &[&str] = &["a", "b", "c", "d", "e", "f", "g"];

        fn random_seat(draws: &mut Draws) -> SeatSummary {
            let size = 3 + draws.below(4);
            let deck: Vec<String> = (0..size).map(|_| draws.pick(CARDS).to_string()).collect();
            let some = |draws: &mut Draws, most: usize| -> Vec<String> {
                (0..draws.below(most + 1))
                    .map(|_| draws.pick(CARDS).to_string())
                    .collect()
            };
            let opening = some(draws, 3);
            let drawn = some(draws, 3);
            let played = some(draws, 4);
            // Every kind of turn list: none, one per play (some of them 0, which counts no turn),
            // and one of the wrong length, which the drill-down reads as none.
            let played_turns = match draws.below(4) {
                0 => None,
                1 => Some(vec![1; played.len() + 1]),
                _ => Some(
                    played
                        .iter()
                        .map(|_| i32::try_from(draws.below(5)).unwrap_or(0))
                        .collect(),
                ),
            };
            let played_radiant = played_turns
                .as_ref()
                .map(|t| t.iter().map(|turn| turn % 2 == 1).collect());
            SeatSummary {
                deck,
                opening,
                drawn,
                played,
                played_turns,
                played_radiant,
                held_radiant: None,
                fatigue_draws: None,
                fatigue_damage: None,
                traps_set: None,
                traps_fired: None,
                position_switches: None,
                radiant_upgrades: None,
                created_used: None,
                created_unused: None,
                created_played: None,
                cast_or_summoned: None,
                starship_pieces_fused: None,
                starships_launched: None,
                played_variants: None,
                created_unused_sources: None,
                picks: None,
                swing_turns: None,
            }
        }

        fn random_record(draws: &mut Draws, n: usize) -> GameRecord {
            let source = if draws.below(3) == 0 {
                GameSource::Dev
            } else {
                GameSource::Live
            };
            let pilot = |draws: &mut Draws| {
                if draws.below(3) == 0 {
                    Pilot::Ai
                } else {
                    Pilot::Human
                }
            };
            let pilots = PerPlayer::new(pilot(draws), pilot(draws));
            let winner = match draws.below(5) {
                0 => Winner::Draw,
                1 | 2 => Winner::P1,
                _ => Winner::P2,
            };
            GameRecord {
                // Ids sort apart from the order they are made in, and live ones as match ids do.
                id: match source {
                    GameSource::Dev => format!("dev:x:{:03}", (n * 37) % 1000),
                    GameSource::Live => format!("m{:03}", (n * 53) % 1000),
                },
                source,
                mode: [GameMode::Bo1, GameMode::Bo3, GameMode::Random][draws.below(3)],
                patch: ["v1", "v2"][draws.below(2)].to_string(),
                pilots,
                game: GameSummary {
                    first: if draws.below(2) == 0 {
                        PlayerId::P1
                    } else {
                        PlayerId::P2
                    },
                    winner,
                    reason: GAME_OVER_REASONS[n % GAME_OVER_REASONS.len()],
                    turns: 3 + i32::try_from(n % 23).unwrap_or(0),
                    seats: with_counts(PerPlayer::new(random_seat(draws), random_seat(draws)), n),
                },
                build: None,
            }
        }

        /// R1256000's six counts, made from `n` so the draws stay as they were: on both seats in
        /// three records of four, on p1's alone in one of eight (which no game figure counts), on
        /// neither in the rest, as records written before them.
        fn with_counts(mut seats: PerPlayer<SeatSummary>, n: usize) -> PerPlayer<SeatSummary> {
            let both = !n.is_multiple_of(4);
            let p1_only = n.is_multiple_of(8);
            for (index, seat) in [PlayerId::P1, PlayerId::P2].into_iter().enumerate() {
                if !(both || (p1_only && seat == PlayerId::P1)) {
                    continue;
                }
                let at = |offset: usize, most: usize| i32::try_from((n + index + offset) % most).unwrap_or(0);
                let summary = &mut seats[seat];
                summary.fatigue_draws = Some(at(0, 3) * at(1, 2));
                summary.fatigue_damage = Some(at(2, 7));
                summary.traps_set = Some(at(3, 4));
                summary.traps_fired = Some(at(4, 3));
                summary.position_switches = Some(at(5, 5));
                summary.radiant_upgrades = Some(at(6, 3));
            }
            seats
        }

        /// Records as the store reads them: one per id, in id order.
        fn records() -> Vec<GameRecord> {
            let mut draws = Draws(0x9e37_79b9_7f4a_7c15);
            let mut records: Vec<GameRecord> = (0..400).map(|n| random_record(&mut draws, n)).collect();
            records.sort_by(|a, b| a.id.cmp(&b.id));
            records.dedup_by(|later, earlier| later.id == earlier.id);
            records
        }

        /// The records folded out of order, in two pieces added together.
        fn folded(records: &[GameRecord]) -> StatsTotals {
            let mut shuffled: Vec<&GameRecord> = records.iter().collect();
            let mut draws = Draws(7);
            for index in (1..shuffled.len()).rev() {
                shuffled.swap(index, draws.below(index + 1));
            }
            let (first, second) = shuffled.split_at(shuffled.len() / 3);
            let mut totals = StatsTotals::default();
            for record in first {
                totals.fold(record, true);
            }
            let mut rest = StatsTotals::default();
            for record in second {
                rest.fold(record, true);
            }
            totals.add(&rest);
            totals
        }

        #[test]
        fn r1044000_totals_give_every_card_report_the_records_gave() {
            let records = records();
            let totals = folded(&records);
            let mut checked = 0;
            for source in SOURCE_FILTERS {
                for mode in [
                    None,
                    Some(GameMode::Bo1),
                    Some(GameMode::Bo3),
                    Some(GameMode::Random),
                ] {
                    for patch in [None, Some("v1"), Some("v2"), Some("v3")] {
                        for pilot in PILOT_FILTERS {
                            let filter = CardStatsFilter {
                                source: *source,
                                mode,
                                patch: patch.map(str::to_string),
                                pilot: *pilot,
                            };
                            let expected = reference_card_stats(&records, &filter);
                            assert_eq!(card_stats_of(&totals, &filter), expected, "{filter:?}");
                            assert_eq!(card_stats(&records, &filter), expected, "{filter:?}");
                            checked += expected.games;
                        }
                    }
                }
            }
            assert!(checked > 0, "the filters read some games");
        }

        #[test]
        fn r1044000_totals_give_every_drill_down_the_records_gave_ties_in_the_order_first_met() {
            let records = records();
            let totals = folded(&records);
            for patch in ["v1", "v2"] {
                for source in SOURCE_FILTERS {
                    let sources = sources_of(*source);
                    let counted: Vec<GameRecord> = records
                        .iter()
                        .filter(|record| record.patch == patch && sources.contains(&record.source))
                        .cloned()
                        .collect();
                    for live_pilot in PILOT_FILTERS {
                        for top in [1, 2, 3, 10] {
                            let expected = reference_card_drills(&counted, *live_pilot, top);
                            let drills = face_drills_of(
                                &totals,
                                |key| {
                                    key.patch == patch
                                        && sources.contains(&key.source)
                                        && seat_counted(key.source, key.pilot, *live_pilot)
                                },
                                top,
                                StatsFace::All,
                            );
                            assert_eq!(drills.len(), expected.len(), "{patch} {source} {live_pilot}");
                            for (card, (by_turn, co_played)) in &expected {
                                let drill = &drills[card.as_str()];
                                assert_eq!(&drill.by_turn, by_turn, "{patch} {source} {live_pilot} {card}");
                                assert_eq!(
                                    &drill.co_played, co_played,
                                    "{patch} {source} {live_pilot} {card} top {top}"
                                );
                            }
                        }
                    }
                }
            }
        }

        #[test]
        fn r1044000_totals_hold_each_patchs_live_best_of_one_lists_in_the_order_first_held() {
            let records = records();
            let totals = folded(&records);
            for patch in ["v1", "v2"] {
                let of_patch: Vec<GameRecord> = records
                    .iter()
                    .filter(|record| record.patch == patch)
                    .cloned()
                    .collect();
                let lists: Vec<(Vec<String>, Vec<String>, i64, i64)> = totals
                    .decklists(patch)
                    .into_iter()
                    .map(|list| (list.deck, list.key, list.games, list.wins))
                    .collect();
                assert_eq!(lists, reference_lists(&of_patch), "{patch}");
                assert!(!lists.is_empty());
            }
        }

        #[test]
        fn r1044000_folding_in_any_order_or_in_pieces_makes_the_same_totals() {
            let records = records();
            let mut in_order = StatsTotals::default();
            for record in &records {
                in_order.fold(record, true);
            }
            assert_eq!(folded(&records), in_order);
            // Selecting without drills keeps the breakdowns and drops the turn and pair counts.
            let selected = in_order.select(&[GameSource::Live], Some(GameMode::Bo1), Some("v1"), false);
            assert!(
                selected.cards.keys().all(|key| key.source == GameSource::Live
                    && key.mode == GameMode::Bo1
                    && key.patch == "v1")
            );
            assert!(
                selected
                    .cards
                    .values()
                    .flat_map(|cards| cards.values())
                    .all(|total| total.turns.is_empty() && total.co.is_empty())
            );
            let filter = CardStatsFilter {
                source: SourceFilter::Live,
                mode: Some(GameMode::Bo1),
                patch: Some("v1".to_string()),
                pilot: PilotFilter::Unified,
            };
            assert_eq!(
                card_stats_of(&selected, &filter),
                card_stats_of(&in_order, &filter)
            );
            // R1994000: and the whole games of the keys it keeps.
            assert!(!selected.game_totals.is_empty());
            assert!(
                selected
                    .game_totals
                    .keys()
                    .all(|key| key.source == GameSource::Live
                        && key.mode == GameMode::Bo1
                        && key.patch == "v1")
            );
            assert_eq!(
                game_figures_of(&selected, &filter).groups,
                game_figures_of(&in_order, &filter).groups
            );
            assert_eq!(
                in_order.live_games("v1"),
                records
                    .iter()
                    .filter(|record| record.patch == "v1" && record.source == GameSource::Live)
                    .count() as i64
            );
        }

        /// R2089000: the Created table as the records themselves give it: each counted seat once for
        /// each card it made, in `createdPlayed` when it used one, split by whether any was Radiant at
        /// its first use, else in `createdNotPlayed`.
        fn reference_created(records: &[GameRecord], filter: &CardStatsFilter) -> Vec<CreatedStats> {
            let mut by_card: IndexMap<String, CreatedStats> = IndexMap::new();
            for record in records {
                if !record_matches(record, filter) {
                    continue;
                }
                for seat in seats_counted(record, filter.pilot) {
                    let summary = &record.game.seats[seat];
                    let outcome = outcome_for(&record.game, seat);
                    let uses = summary.created_used.clone().unwrap_or_default();
                    let unused = summary.created_unused.clone().unwrap_or_default();
                    let mut made: Vec<&str> = uses
                        .iter()
                        .map(|used| used.card.as_str())
                        .chain(unused.iter().map(String::as_str))
                        .collect();
                    made.sort_unstable();
                    made.dedup();
                    for card in made {
                        let stats = by_card.entry(card.to_string()).or_insert_with(|| CreatedStats {
                            card: card.to_string(),
                            created_played: Tally::default(),
                            created_not_played: Tally::default(),
                            created_played_radiant: Tally::default(),
                            created_played_normal: Tally::default(),
                            swing: SwingTally::default(),
                        });
                        let of_card: Vec<&CreatedUse> =
                            uses.iter().filter(|used| used.card == card).collect();
                        if of_card.is_empty() {
                            count(&mut stats.created_not_played, outcome);
                            continue;
                        }
                        count(&mut stats.created_played, outcome);
                        count(
                            if of_card.iter().any(|used| used.radiant) {
                                &mut stats.created_played_radiant
                            } else {
                                &mut stats.created_played_normal
                            },
                            outcome,
                        );
                    }
                }
            }
            let mut created: Vec<CreatedStats> = by_card.into_values().collect();
            created.sort_by(|a, b| a.card.cmp(&b.card));
            created
        }

        /// The records with Created lists drawn for two seats in three, the rest left as records
        /// written before them. `a` is a deck card too, and `t`, `u` and `v` are no deck's.
        fn with_created(records: &[GameRecord]) -> Vec<GameRecord> {
            const MADE: &[&str] = &["a", "t", "u", "v"];
            let mut draws = Draws(0x2089_0000_2089);
            let mut out = records.to_vec();
            for record in &mut out {
                for seat in PLAYER_IDS {
                    if draws.below(3) == 0 {
                        continue;
                    }
                    let mut used: Vec<CreatedUse> = Vec::new();
                    for _ in 0..draws.below(4) {
                        used.push(CreatedUse {
                            card: draws.pick(MADE).to_string(),
                            turn: 1 + i32::try_from(draws.below(9)).unwrap_or(0),
                            radiant: draws.below(3) == 0,
                            variant: None,
                            source: None,
                        });
                    }
                    let unused: Vec<String> = (0..draws.below(3))
                        .map(|_| draws.pick(MADE).to_string())
                        .collect();
                    let summary = &mut record.game.seats[seat];
                    summary.created_used = (!used.is_empty()).then_some(used);
                    summary.created_unused = (!unused.is_empty()).then_some(unused);
                }
            }
            out
        }

        #[test]
        fn r2089000_totals_give_the_created_table_the_records_gave_and_the_deck_table_they_gave_before() {
            let plain = records();
            let records = with_created(&plain);
            let totals = folded(&records);
            let mut in_order = StatsTotals::default();
            for record in &records {
                in_order.fold(record, true);
            }
            assert_eq!(totals, in_order, "folded in any order or in pieces");
            let mut rows = 0;
            for source in SOURCE_FILTERS {
                for mode in [None, Some(GameMode::Bo1), Some(GameMode::Random)] {
                    for patch in [None, Some("v1"), Some("v2")] {
                        for pilot in PILOT_FILTERS {
                            let filter = CardStatsFilter {
                                source: *source,
                                mode,
                                patch: patch.map(str::to_string),
                                pilot: *pilot,
                            };
                            let report = card_stats_of(&totals, &filter);
                            assert_eq!(report.created, reference_created(&records, &filter), "{filter:?}");
                            // The deck table is the one the same records gave without their lists.
                            let dealt = reference_card_stats(&plain, &filter);
                            assert_eq!(
                                (report.games, report.decks, &report.cards),
                                (dealt.games, dealt.decks, &dealt.cards),
                                "{filter:?}"
                            );
                            assert_eq!(card_stats(&records, &filter), report, "{filter:?}");
                            rows += report.created.len();
                        }
                    }
                }
            }
            assert!(rows > 0, "the filters read some Created cards");
            // A selection keeps them as it keeps the deck's.
            let filter = CardStatsFilter {
                source: SourceFilter::Live,
                mode: Some(GameMode::Bo1),
                patch: Some("v1".to_string()),
                pilot: PilotFilter::Unified,
            };
            let selected = in_order.select(&[GameSource::Live], Some(GameMode::Bo1), Some("v1"), false);
            assert!(!card_stats_of(&selected, &filter).created.is_empty());
            assert_eq!(
                card_stats_of(&selected, &filter),
                card_stats_of(&in_order, &filter)
            );
        }

        /// One group's figures over its records, which are never none: `stats report --games` as
        /// it counted the records themselves (`crates/tools/src/stats.rs`, before R1994000).
        /// The first seat's share is over the decided games (R2567000).
        fn reference_game_group(key: (String, GameMode, GameSource), records: &[&GameRecord]) -> GameGroup {
            let (patch, mode, source) = key;
            let n = records.len();
            let draws = records
                .iter()
                .filter(|record| record.game.winner == Winner::Draw)
                .count();
            let first_wins = records
                .iter()
                .filter(|record| record.game.winner.player() == Some(record.game.first))
                .count();
            let decided = n - draws;
            let (low, high) = wilson_interval(first_wins as i64, decided as i64);

            let mut reasons: IndexMap<GameOverReason, i64> =
                GAME_OVER_REASONS.iter().map(|reason| (*reason, 0)).collect();
            for record in records {
                *reasons.entry(record.game.reason).or_default() += 1;
            }

            let mut turns: Vec<i32> = records.iter().map(|record| record.game.turns).collect();
            turns.sort_unstable();
            let turn_quartiles = std::array::from_fn(|cut| turns[((cut + 1) * n).div_ceil(QUARTERS) - 1]);

            let known: Vec<GameCounts> = records
                .iter()
                .filter_map(|record| game_counts(&record.game))
                .collect();
            let counted = known.len();
            let any = counted > 0;
            let fatigue_games = known.iter().filter(|counts| counts.fatigue_draws > 0).count();
            let damage: i64 = known.iter().map(|counts| counts.fatigue_damage).sum();
            let traps_set: i64 = known.iter().map(|counts| counts.traps_set).sum();
            let traps_fired: i64 = known.iter().map(|counts| counts.traps_fired).sum();
            let switches: i64 = known.iter().map(|counts| counts.position_switches).sum();
            let upgrades: i64 = known.iter().map(|counts| counts.radiant_upgrades).sum();
            GameGroup {
                patch,
                mode,
                source,
                figures: GameFigures {
                    games: n as i64,
                    draws: draws as i64,
                    first_wins: first_wins as i64,
                    first_share: (decided > 0).then(|| round_share(first_wins as f64 / decided as f64)),
                    first_low: round_share(low),
                    first_high: round_share(high),
                    reasons,
                    turn_quartiles,
                    counted: counted as i64,
                    fatigue_games: any.then_some(fatigue_games as i64),
                    fatigue_share: any.then(|| round_share(fatigue_games as f64 / counted as f64)),
                    fatigue_damage_mean: any.then(|| round_share(damage as f64 / counted as f64)),
                    traps_set: any.then_some(traps_set),
                    traps_fired: any.then_some(traps_fired),
                    traps_fired_per_set: (any && traps_set > 0)
                        .then(|| round_share(traps_fired as f64 / traps_set as f64)),
                    position_switches: any.then_some(switches),
                    position_switches_mean: any.then(|| round_share(switches as f64 / counted as f64)),
                    radiant_upgrades: any.then_some(upgrades),
                    radiant_upgrades_mean: any.then(|| round_share(upgrades as f64 / counted as f64)),
                },
            }
        }

        /// `stats report --games` over the records themselves, before R1994000.
        fn reference_game_report(records: &[GameRecord], filter: &CardStatsFilter) -> GameReport {
            let sources = sources_of(filter.source);
            let mut other_sources = 0;
            let mut grouped: IndexMap<(String, GameMode, GameSource), Vec<&GameRecord>> = IndexMap::new();
            for record in records {
                if !sources.contains(&record.source) {
                    other_sources += 1;
                } else if record_matches(record, filter) && !seats_counted(record, filter.pilot).is_empty() {
                    grouped
                        .entry((record.patch.clone(), record.mode, record.source))
                        .or_default()
                        .push(record);
                }
            }
            GameReport {
                filter: filter.clone(),
                other_sources,
                groups: grouped
                    .into_iter()
                    .map(|(key, records)| reference_game_group(key, &records))
                    .collect(),
            }
        }

        /// A report's groups by patch, mode and source, as totals folded out of order hold them.
        fn sorted(mut report: GameReport) -> GameReport {
            report
                .groups
                .sort_by(|a, b| (&a.patch, a.mode, a.source).cmp(&(&b.patch, b.mode, b.source)));
            report
        }

        #[test]
        fn r1994000_game_figures_off_totals_folded_in_any_order_are_what_the_records_give() {
            let records = records();
            let totals = folded(&records);
            let mut counted = 0;
            for source in SOURCE_FILTERS {
                for mode in [
                    None,
                    Some(GameMode::Bo1),
                    Some(GameMode::Bo3),
                    Some(GameMode::Random),
                ] {
                    for patch in [None, Some("v1"), Some("v2"), Some("v3")] {
                        for pilot in PILOT_FILTERS {
                            let filter = CardStatsFilter {
                                source: *source,
                                mode,
                                patch: patch.map(str::to_string),
                                pilot: *pilot,
                            };
                            let expected = reference_game_report(&records, &filter);
                            assert_eq!(game_report(&records, &filter), expected, "{filter:?}");
                            assert_eq!(
                                sorted(game_figures_of(&totals, &filter)),
                                sorted(expected.clone()),
                                "{filter:?}"
                            );
                            counted += expected
                                .groups
                                .iter()
                                .filter(|group| group.figures.counted > 0)
                                .count();
                        }
                    }
                }
            }
            assert!(counted > 0, "some group's records carry R1256000's counts");
            // A total is stored as its JSON and read back whole.
            for total in totals.game_totals.values() {
                let json = serde_json::to_string(total).unwrap();
                assert_eq!(&serde_json::from_str::<GameTotal>(&json).unwrap(), total);
            }
        }

        #[test]
        fn r2567000_the_first_share_counts_only_the_decided_games() {
            // 10 games: 4 first-seat wins, 4 second-seat wins, 2 draws.
            let total = GameTotal {
                games: 10,
                draws: 2,
                first_wins: 4,
                turns: [(12, 10)].into_iter().collect(),
                ..GameTotal::default()
            };
            let figures = game_figures(&total).unwrap();
            assert_eq!((figures.games, figures.draws, figures.first_wins), (10, 2, 4));
            assert_eq!(figures.first_share, Some(0.5));
            let (low, high) = wilson_interval(4, 8);
            assert_eq!(
                (figures.first_low, figures.first_high),
                (round_share(low), round_share(high))
            );
            assert_eq!((figures.first_low, figures.first_high), (0.215, 0.785));
        }

        #[test]
        fn r2567000_every_game_drawn_leaves_the_first_share_unknown() {
            let total = GameTotal {
                games: 3,
                draws: 3,
                turns: [(40, 3)].into_iter().collect(),
                ..GameTotal::default()
            };
            let figures = game_figures(&total).unwrap();
            assert_eq!(figures.first_share, None);
            assert_eq!((figures.first_low, figures.first_high), (0.0, 1.0));
            assert_eq!(
                serde_json::to_value(&figures).unwrap()["firstShare"],
                serde_json::Value::Null
            );
        }
    }

    mod reading_a_record_back {
        use super::*;

        /// `{ ...value, [key]: replacement }` on a JSON object.
        fn with(value: &Value, key: &str, replacement: Value) -> Value {
            let mut out = value.clone();
            out.as_object_mut().unwrap().insert(key.to_string(), replacement);
            out
        }

        fn refusal(value: &Value) -> String {
            parse_game_record(value).unwrap_err().message
        }

        #[test]
        fn r1367000_a_record_without_build_still_loads_and_one_with_it_reads_back() {
            let old = record();
            assert_eq!(old.build, None);
            let json = serde_json::to_value(&old).unwrap();
            assert!(json.get("build").is_none(), "an absent build is not written");
            assert_eq!(parse_game_record(&json).unwrap(), old);
            assert_eq!(serde_json::from_value::<GameRecord>(json.clone()).unwrap(), old);
            assert_eq!(
                parse_game_record(&with(&json, "build", Value::Null)).unwrap(),
                old
            );

            let built = GameRecord {
                build: Some(RecordBuild {
                    commit: "0123abc".to_string(),
                    ai_generation: Some(12),
                }),
                ..record()
            };
            let json = serde_json::to_value(&built).unwrap();
            assert_eq!(json["build"], json!({ "commit": "0123abc", "aiGeneration": 12 }));
            assert_eq!(parse_game_record(&json).unwrap(), built);
            let human = with(&json, "build", json!({ "commit": "0123abc" }));
            assert_eq!(
                parse_game_record(&human).unwrap().build.unwrap().ai_generation,
                None
            );

            assert!(refusal(&with(&json, "build", json!("0123abc"))).contains("build is not an object"));
            assert!(refusal(&with(&json, "build", json!({ "commit": "" }))).contains("build.commit"));
            assert!(
                refusal(&with(
                    &json,
                    "build",
                    json!({ "commit": "a", "aiGeneration": -1 })
                ))
                .contains("build.aiGeneration")
            );
        }

        #[test]
        fn r376_reads_back_what_was_written_and_refuses_a_record_with_a_bad_field() {
            let written = GameRecord {
                source: GameSource::Dev,
                pilots: PerPlayer::new(Pilot::Ai, Pilot::Ai),
                ..record()
            };
            let json = serde_json::to_value(&written).unwrap();
            assert_eq!(parse_game_record(&json).unwrap(), written);

            assert!(
                refusal(&with(&json, "source", json!("practice"))).contains("source is not one of live, dev")
            );
            assert!(refusal(&with(&json, "mode", json!("bo5"))).contains("mode"));
            assert!(refusal(&with(&json, "patch", json!(""))).contains("patch"));
            assert!(
                refusal(&with(&json, "pilots", json!({ "p1": "ai", "p2": "robot" }))).contains("pilots.p2")
            );
            let game = &json["game"];
            assert!(
                refusal(&with(&json, "game", with(game, "reason", json!("rage-quit"))))
                    .contains("game.reason")
            );
            assert!(refusal(&with(&json, "game", with(game, "turns", json!(-1)))).contains("game.turns"));
            let bad_seat = with(
                &serde_json::to_value(seat_default()).unwrap(),
                "played",
                json!([7]),
            );
            let seats = with(&game["seats"], "p2", bad_seat);
            assert!(
                refusal(&with(&json, "game", with(game, "seats", seats))).contains("game.seats.p2.played")
            );
            assert!(refusal(&json!([json])).contains("an object"));
        }

        #[test]
        fn reads_one_record_per_line_skipping_blank_lines_and_naming_the_line_it_cannot_read() {
            let one = GameRecord {
                id: "x".to_string(),
                ..record()
            };
            let two = GameRecord {
                id: "y".to_string(),
                ..record()
            };
            let one_line = serde_json::to_string(&one).unwrap();
            let two_line = serde_json::to_string(&two).unwrap();
            assert_eq!(
                parse_game_record_lines(&format!("{one_line}\n\n{two_line}\n")).unwrap(),
                vec![one, two]
            );
            assert!(
                parse_game_record_lines(&format!("{one_line}\n{{\"id\":\"z\"}}\n"))
                    .unwrap_err()
                    .message
                    .starts_with("line 2: ")
            );
            assert!(
                parse_game_record_lines("not json")
                    .unwrap_err()
                    .message
                    .starts_with("line 1: ")
            );
        }

        #[test]
        fn r1147000_reads_back_each_plays_face_and_refuses_a_flag_that_is_not_a_boolean() {
            let mut s = seat(&["a", "b"], &[], &[], &["a", "b"]);
            s.played_radiant = Some(vec![true, false]);
            let written = GameRecord {
                game: game(Winner::P1, GameOverReason::HeroDeath, 5, s, seat_default()),
                ..record()
            };
            let json = serde_json::to_value(&written).unwrap();
            assert_eq!(json["game"]["seats"]["p1"]["playedRadiant"], json!([true, false]));
            assert_eq!(parse_game_record(&json).unwrap(), written);

            let bad_seat = with(
                &serde_json::to_value(seat(&["a", "b"], &[], &[], &["a", "b"])).unwrap(),
                "playedRadiant",
                json!([1]),
            );
            let bad_record = with(
                &json,
                "game",
                with(
                    &json["game"],
                    "seats",
                    with(&json["game"]["seats"], "p1", bad_seat),
                ),
            );
            assert!(refusal(&bad_record).contains("game.seats.p1.playedRadiant[0]"));
        }

        #[test]
        fn r1256000_reads_back_the_per_seat_counts_absent_on_older_records() {
            // A record written before the change holds none of the six keys, and still reads.
            let json = serde_json::to_value(record()).unwrap();
            assert!(
                !json["game"]["seats"]["p1"]
                    .as_object()
                    .unwrap()
                    .contains_key("fatigueDraws")
            );
            let read = parse_game_record(&json).unwrap();
            for seat in [read.game.seats.p1, read.game.seats.p2] {
                assert_eq!(seat.fatigue_draws, None);
                assert_eq!(seat.fatigue_damage, None);
                assert_eq!(seat.traps_set, None);
                assert_eq!(seat.traps_fired, None);
                assert_eq!(seat.position_switches, None);
                assert_eq!(seat.radiant_upgrades, None);
            }

            // A full round-trip keeps every count.
            let mut s = seat(&["a"], &[], &[], &[]);
            s.fatigue_draws = Some(8);
            s.fatigue_damage = Some(36);
            s.traps_set = Some(1);
            s.traps_fired = Some(1);
            s.position_switches = Some(2);
            s.radiant_upgrades = Some(3);
            let written = GameRecord {
                game: game(Winner::P2, GameOverReason::HeroDeath, 48, s, seat_default()),
                ..record()
            };
            let json = serde_json::to_value(&written).unwrap();
            assert_eq!(json["game"]["seats"]["p1"]["fatigueDraws"], json!(8));
            assert_eq!(json["game"]["seats"]["p1"]["radiantUpgrades"], json!(3));
            assert_eq!(parse_game_record(&json).unwrap(), written);
        }

        #[test]
        fn r1256000_refuses_a_count_that_is_not_a_non_negative_whole_number() {
            let json = serde_json::to_value(record()).unwrap();
            let bad = |key: &str, value: Value| {
                refusal(&with(
                    &json,
                    "game",
                    with(
                        &json["game"],
                        "seats",
                        with(
                            &json["game"]["seats"],
                            "p2",
                            with(&serde_json::to_value(seat_default()).unwrap(), key, value),
                        ),
                    ),
                ))
            };
            for key in [
                "fatigueDraws",
                "fatigueDamage",
                "trapsSet",
                "trapsFired",
                "positionSwitches",
                "radiantUpgrades",
            ] {
                assert!(
                    bad(key, json!(-1)).contains(&format!("game.seats.p2.{key}")),
                    "{key}"
                );
                assert!(
                    bad(key, json!(1.5)).contains(&format!("game.seats.p2.{key}")),
                    "{key}"
                );
                assert!(
                    bad(key, json!(true)).contains(&format!("game.seats.p2.{key}")),
                    "{key}"
                );
                assert!(
                    bad(key, json!("3")).contains(&format!("game.seats.p2.{key}")),
                    "{key}"
                );
            }
        }
    }

    /// R2089000: the Created cards' figures, kept apart from the deck table.
    mod r2089000_created_cards {
        use super::*;

        fn used(card: &str, turn: i32, radiant: bool) -> CreatedUse {
            CreatedUse {
                card: card.to_string(),
                turn,
                radiant,
                variant: None,
                source: None,
            }
        }

        /// p1 (who wins) used two Created `t`s, one Radiant at its first use, and a Created `a`, a card
        /// its deck holds too, and made a `t` and a `u` it never used; p2 made a `u` it never used.
        fn made() -> GameRecord {
            let mut p1 = seat(&["a", "b"], &["a"], &[], &["a"]);
            p1.played_radiant = Some(vec![false]);
            p1.created_used = Some(vec![used("t", 2, false), used("t", 3, true), used("a", 4, false)]);
            p1.created_unused = Some(list(&["t", "u"]));
            p1.created_played = Some(vec![used("a", 4, false)]);
            let mut p2 = seat(&["b"], &[], &["b"], &[]);
            p2.created_unused = Some(list(&["u"]));
            GameRecord {
                game: game(Winner::P1, GameOverReason::HeroDeath, 9, p1, p2),
                ..record()
            }
        }

        /// The record as one written before the lists.
        fn without_lists(mut record: GameRecord) -> GameRecord {
            for seat in PLAYER_IDS {
                let summary = &mut record.game.seats[seat];
                summary.created_used = None;
                summary.created_unused = None;
                summary.created_played = None;
            }
            record
        }

        fn created_of<'a>(report: &'a CardStatsReport, card: &str) -> &'a CreatedStats {
            report
                .created
                .iter()
                .find(|stats| stats.card == card)
                .unwrap_or_else(|| panic!("no Created entry for {card}"))
        }

        #[test]
        fn r2089000_counts_each_created_card_once_per_seat_game_apart_from_the_deck_table() {
            let report = card_stats(&[made()], &live());
            let ids: Vec<&str> = report.created.iter().map(|stats| stats.card.as_str()).collect();
            assert_eq!(ids, ["a", "t", "u"]);

            // p1 used a `t`, so it counts once among the used however many it made, and as Radiant
            // since one was at its first use; the `t` it never used puts it in no baseline.
            let t = created_of(&report, "t");
            assert_eq!(t.created_played, tally(1, 1, 0));
            assert_eq!(t.created_played_radiant, tally(1, 1, 0));
            assert_eq!(t.created_played_normal, tally(0, 0, 0));
            assert_eq!(t.created_not_played, tally(0, 0, 0));
            assert_eq!(created_played_delta(t), None);
            let a = created_of(&report, "a");
            assert_eq!(a.created_played, tally(1, 1, 0));
            assert_eq!(a.created_played_normal, tally(1, 1, 0));
            // Both seats made a `u` and used none: two games, p1's won.
            let u = created_of(&report, "u");
            assert_eq!(u.created_not_played, tally(2, 1, 0));
            assert_eq!(u.created_played, tally(0, 0, 0));
            assert_eq!(u.games(), 2);

            // No deck held `t` or `u`, so neither has a deck row, and `a`'s is its dealt copies' alone,
            // written as a deck row was before the Created figures.
            let ids: Vec<&str> = report.cards.iter().map(|stats| stats.card.as_str()).collect();
            assert_eq!(ids, ["a", "b"]);
            let deck_a = stats_of(&report, "a");
            assert_eq!(deck_a.played, tally(1, 1, 0));
            assert_eq!(deck_a.played_normal, tally(1, 1, 0));
            assert_eq!(deck_a.created_played, tally(0, 0, 0));
            let json = serde_json::to_value(deck_a).unwrap();
            assert!(
                json.as_object()
                    .unwrap()
                    .keys()
                    .all(|key| !key.starts_with("created"))
            );
            assert_eq!((report.games, report.decks), (1, 2));

            // The delta is R377's over the used and the never-used seats.
            let mut both = u.clone();
            both.created_played = tally(4, 3, 0);
            assert_eq!(created_played_delta(&both), Some(0.75 - 0.5));
        }

        #[test]
        fn r2089000_a_record_without_the_lists_folds_as_before() {
            let plain = without_lists(made());
            let report = card_stats(std::slice::from_ref(&plain), &live());
            assert!(report.created.is_empty());
            assert_eq!(report.cards, card_stats(&[made()], &live()).cards);
            let mut totals = StatsTotals::default();
            totals.fold(&plain, true);
            assert!(
                totals
                    .cards
                    .values()
                    .flat_map(|cards| cards.keys())
                    .all(|card| card == "a" || card == "b"),
                "no row for a card no deck held"
            );
            // A seat with no deck and no Created card still adds no key.
            let mut empty = StatsTotals::default();
            empty.fold(
                &GameRecord {
                    game: game(
                        Winner::P1,
                        GameOverReason::Concede,
                        1,
                        SeatSummary::default(),
                        SeatSummary::default(),
                    ),
                    ..record()
                },
                true,
            );
            assert!(empty.cards.is_empty());
        }

        #[test]
        fn r2089000_parse_reads_the_lists_and_refuses_a_malformed_use() {
            let written = made();
            let json = serde_json::to_value(&written).unwrap();
            let p1 = &json["game"]["seats"]["p1"];
            assert_eq!(
                p1["createdUsed"][1],
                json!({ "card": "t", "turn": 3, "radiant": true })
            );
            assert_eq!(p1["createdUnused"], json!(["t", "u"]));
            assert_eq!(
                p1["createdPlayed"],
                json!([{ "card": "a", "turn": 4, "radiant": false }])
            );
            assert!(
                json["game"]["seats"]["p2"].get("createdUsed").is_none(),
                "an absent list is not written"
            );
            assert_eq!(parse_game_record(&json).unwrap(), written);
            assert_eq!(
                parse_game_record(&serde_json::to_value(without_lists(made())).unwrap()).unwrap(),
                without_lists(made())
            );

            let refusal = |key: &str, list: Value| {
                let mut bad = json.clone();
                bad["game"]["seats"]["p1"][key] = list;
                parse_game_record(&bad).unwrap_err().message
            };
            for bad in [
                json!([{ "card": "t", "turn": 0, "radiant": false }]),
                json!([{ "card": "t", "turn": 2 }]),
                json!([{ "card": "", "turn": 2, "radiant": false }]),
                json!(["t"]),
            ] {
                assert!(
                    refusal("createdUsed", bad.clone())
                        .contains("game.seats.p1.createdUsed[0] is not a Created card's use"),
                    "{bad}"
                );
            }
            assert!(
                refusal("createdPlayed", json!("a"))
                    .contains("game.seats.p1.createdPlayed is not a list of Created cards' uses")
            );
            assert!(refusal("createdUnused", json!("t")).contains("game.seats.p1.createdUnused"));
        }

        #[test]
        fn r2089000_format_card_stats_prints_the_created_table_after_the_deck_table() {
            let names: IndexMap<&str, &str> = [("t", "Token")].into_iter().collect();
            let name_of = |card: &str| names.get(card).map(|name| name.to_string());
            let report = card_stats(&[made()], &live());
            let text = format_card_stats(&report, name_of);
            // The deck's table is what it was without them, and the Created one follows it.
            let plain = format_card_stats(&card_stats(&[without_lists(made())], &live()), name_of);
            assert!(text.starts_with(&format!("{plain}\n\nCreated cards: ")));
            let lines: Vec<&str> = text[plain.len()..].split('\n').collect();
            let heading = lines.iter().position(|line| line.starts_with("Card ")).unwrap();
            assert_eq!(
                split_wide(lines[heading]),
                [
                    "Card",
                    "Created, used",
                    "Created, not used",
                    "Used Radiant",
                    "Used normal",
                    "Created Δ"
                ]
            );
            let token = lines.iter().find(|line| line.starts_with("t Token")).unwrap();
            assert_eq!(
                split_wide(token)[1..],
                ["100.0% (1)", "— (0)", "100.0% (1)", "— (0)", "—"]
            );
            let u = lines.iter().find(|line| line.starts_with("u ")).unwrap();
            assert_eq!(split_wide(u)[1..], ["— (0)", "50.0% (2)", "— (0)", "— (0)", "—"]);
            assert_eq!(lines.len(), heading + 4, "a row for each of a, t and u");
        }
    }

    /// R4672000 to R4672003: the variants, the makers and the picks a record carries, how the totals
    /// count them (a seat once a game, by face) and how they read back.
    mod r4672003_choices {
        use super::*;

        fn variant(modes: &[&str], x: Option<i32>, embiggened: Option<bool>) -> PlayVariant {
            PlayVariant {
                modes: list(modes),
                x,
                embiggened,
                ..PlayVariant::default()
            }
        }

        fn by(card: &str, radiant: bool) -> MadeBy {
            MadeBy {
                card: card.to_string(),
                radiant,
            }
        }

        fn used(
            card: &str,
            radiant: bool,
            variant: Option<PlayVariant>,
            source: Option<MadeBy>,
        ) -> CreatedUse {
            CreatedUse {
                card: card.to_string(),
                turn: 2,
                radiant,
                variant,
                source,
            }
        }

        fn choices_of<'a>(report: &'a CardStatsReport, card: &str) -> &'a CardChoices {
            &report
                .choices
                .iter()
                .find(|row| row.card == card)
                .unwrap_or_else(|| panic!("no choices for {card}"))
                .choices
        }

        fn face(radiant: Tally, normal: Tally) -> FaceTally {
            FaceTally { radiant, normal }
        }

        /// p1 (who wins) played `a` three times, Choose One `one` Radiant twice and normal once, and `b` at
        /// X=1 and X=2; it cast `c` with `two` and played a Created `d` it made, Embiggened. p2 (who
        /// loses) played `a` with `one`, normal.
        fn variant_game() -> GameRecord {
            let mut p1 = seat(&["a", "b", "c"], &[], &[], &["a", "a", "a", "b", "b"]);
            p1.played_radiant = Some(vec![true, true, false, false, false]);
            p1.played_variants = Some(vec![
                Some(variant(&["one"], None, None)),
                Some(variant(&["one"], None, None)),
                Some(variant(&["one"], None, None)),
                Some(variant(&[], Some(1), None)),
                Some(variant(&[], Some(2), None)),
            ]);
            p1.cast_or_summoned = Some(vec![used("c", false, Some(variant(&["two"], None, None)), None)]);
            let embiggened = Some(variant(&[], None, Some(true)));
            p1.created_used = Some(vec![used("d", false, embiggened.clone(), Some(by("s", false)))]);
            p1.created_played = Some(vec![used("d", false, embiggened, None)]);
            let mut p2 = seat(&["a"], &[], &[], &["a"]);
            p2.played_radiant = Some(vec![false]);
            p2.played_variants = Some(vec![Some(variant(&["one"], None, None))]);
            GameRecord {
                game: game(Winner::P1, GameOverReason::HeroDeath, 9, p1, p2),
                ..record()
            }
        }

        /// p1 (who wins) used two `t`s its Radiant `s` made, kept a `u` its normal `s` made and The Coin,
        /// and its normal `s` Discovered twice: `y` of `x y z`, then `x` of `x w y`. p2 (who loses) kept a
        /// `u` its normal `s` made.
        fn output_game() -> GameRecord {
            let mut p1 = seat(&["s"], &[], &[], &[]);
            p1.created_used = Some(vec![
                used("t", false, None, Some(by("s", true))),
                used("t", true, None, Some(by("s", true))),
            ]);
            p1.created_unused = Some(list(&["u", COIN_DEF_ID]));
            p1.created_unused_sources = Some(vec![Some(by("s", false)), None]);
            p1.picks = Some(vec![
                CardPick {
                    source: by("s", false),
                    offered: list(&["x", "y", "z"]),
                    picked: list(&["y"]),
                },
                CardPick {
                    source: by("s", false),
                    offered: list(&["x", "w", "y"]),
                    picked: list(&["x"]),
                },
            ]);
            let mut p2 = seat(&["s"], &[], &[], &[]);
            p2.created_unused = Some(list(&["u"]));
            p2.created_unused_sources = Some(vec![Some(by("s", false))]);
            GameRecord {
                game: game(Winner::P1, GameOverReason::HeroDeath, 9, p1, p2),
                ..record()
            }
        }

        /// The record as one written before the variants, the makers and the picks.
        fn without_choices(mut record: GameRecord) -> GameRecord {
            for seat in PLAYER_IDS {
                let summary = &mut record.game.seats[seat];
                summary.played_variants = None;
                summary.created_unused_sources = None;
                summary.picks = None;
                for uses in [
                    &mut summary.created_used,
                    &mut summary.created_played,
                    &mut summary.cast_or_summoned,
                ] {
                    for one in uses.iter_mut().flatten() {
                        one.variant = None;
                        one.source = None;
                    }
                }
            }
            record
        }

        #[test]
        fn r4672003_a_variant_s_label_names_its_parts_in_order() {
            assert_eq!(variant(&["mana"], Some(1), None).label(), "mana, X=1");
            assert_eq!(variant(&["health", "skip"], None, None).label(), "health + skip");
            assert_eq!(variant(&[], None, Some(false)).label(), "Not Embiggened");
            assert_eq!(variant(&[], None, Some(true)).label(), "Embiggened");
        }

        #[test]
        fn r4672003_a_seat_counts_once_a_game_per_variant_and_face() {
            let report = card_stats(&[variant_game()], &live());
            // p1 played `one` Radiant twice: one Radiant game, won; normal once, as did p2: two games.
            let a = choices_of(&report, "a");
            assert_eq!(
                a.variants,
                IndexMap::from([("one".to_string(), face(tally(1, 1, 0), tally(2, 1, 0)))])
            );
            assert!(a.outputs.is_empty() && a.offers.is_empty());
            // A cast's variant and a Created card's are counted as a play's are.
            assert_eq!(
                choices_of(&report, "c").variants,
                IndexMap::from([("two".to_string(), face(tally(0, 0, 0), tally(1, 1, 0)))])
            );
            assert_eq!(
                choices_of(&report, "d").variants,
                IndexMap::from([("Embiggened".to_string(), face(tally(0, 0, 0), tally(1, 1, 0)))])
            );
            // The deck rows read as they did, and carry none of it.
            assert_eq!(
                report.cards,
                card_stats(&[without_choices(variant_game())], &live()).cards
            );
            let json = serde_json::to_value(&report.cards).unwrap();
            assert!(!json.to_string().contains("choices"), "{json}");
        }

        #[test]
        fn r4672003_a_seat_with_two_variants_counts_in_both() {
            let report = card_stats(&[variant_game()], &live());
            let b = choices_of(&report, "b");
            assert_eq!(
                b.variants,
                IndexMap::from([
                    ("X=1".to_string(), face(tally(0, 0, 0), tally(1, 1, 0))),
                    ("X=2".to_string(), face(tally(0, 0, 0), tally(1, 1, 0))),
                ])
            );
            // The two add up to more seats than played the card: each counts its own.
            assert_eq!(stats_of(&report, "b").played, tally(1, 1, 0));
        }

        #[test]
        fn r4672003_outputs_and_offers_count_a_seat_once_a_game_by_the_source_s_face() {
            let report = card_stats(&[output_game()], &live());
            let ids: Vec<&str> = report.choices.iter().map(|row| row.card.as_str()).collect();
            assert_eq!(
                ids,
                ["s"],
                "The Coin names no source, so no card is credited with it"
            );
            let s = choices_of(&report, "s");
            assert!(s.variants.is_empty());
            // Two `t`s, one game, by the Radiant `s` that made them (whatever the `t`s' own faces).
            assert_eq!(s.outputs["t"], face(tally(1, 1, 0), tally(0, 0, 0)));
            // A `u` made and never used counts as made, for both seats.
            assert_eq!(s.outputs["u"], face(tally(0, 0, 0), tally(2, 1, 0)));
            assert_eq!(s.outputs.len(), 2);
            // `x` and `y` were offered twice and picked once each, one game each; `z` and `w` once,
            // never picked.
            let normal = |games: i32, wins: i32| face(tally(0, 0, 0), tally(games, wins, 0));
            for (card, picked) in [("x", true), ("y", true), ("z", false), ("w", false)] {
                let offer = s.offers[card];
                assert_eq!(offer.offered, normal(1, 1), "{card}");
                assert_eq!(
                    offer.picked,
                    if picked {
                        normal(1, 1)
                    } else {
                        FaceTally::default()
                    },
                    "{card}"
                );
            }
            assert_eq!(s.offers.len(), 4);
            // The rows read back in key order.
            let keys: Vec<&str> = s.offers.keys().map(String::as_str).collect();
            assert_eq!(keys, ["w", "x", "y", "z"]);
        }

        #[test]
        fn r4672003_a_record_without_the_fields_adds_nothing() {
            for record in [variant_game(), output_game()] {
                let plain = without_choices(record);
                let report = card_stats(std::slice::from_ref(&plain), &live());
                assert!(report.choices.is_empty(), "{:?}", report.choices);
                let mut totals = StatsTotals::default();
                totals.fold(&plain, true);
                for total in totals.cards.values().flat_map(|cards| cards.values()) {
                    assert!(total.stats.choices.is_empty(), "{total:?}");
                    let json = serde_json::to_value(&total.stats).unwrap();
                    assert!(json.get("choices").is_none(), "{json}");
                }
                assert!(serde_json::to_value(&report).unwrap().get("choices").is_none());
            }
            // A seat whose only cards are choices still adds its key, and one with none adds nothing.
            let mut only = seat(&[], &[], &[], &[]);
            only.picks = Some(vec![CardPick {
                source: by("s", true),
                offered: list(&["x"]),
                picked: Vec::new(),
            }]);
            let mut totals = StatsTotals::default();
            totals.fold(
                &GameRecord {
                    game: game(
                        Winner::P1,
                        GameOverReason::Concede,
                        1,
                        only,
                        SeatSummary::default(),
                    ),
                    ..record()
                },
                false,
            );
            assert_eq!(totals.cards.len(), 1);
        }

        #[test]
        fn r4672003_an_older_total_without_the_keys_reads_as_none_and_a_new_one_round_trips() {
            let mut totals = StatsTotals::default();
            totals.fold(&output_game(), true);
            let stats = totals.cards.values().next().unwrap()["s"].stats.clone();
            assert!(!stats.choices.is_empty());
            let mut json = serde_json::to_value(&stats).unwrap();
            assert_eq!(serde_json::from_value::<CardStats>(json.clone()).unwrap(), stats);
            json.as_object_mut().unwrap().remove("choices");
            let older: CardStats = serde_json::from_value(json).unwrap();
            assert!(older.choices.is_empty());
            assert_eq!(
                older,
                CardStats {
                    choices: Sparse::default(),
                    ..stats
                }
            );
            // An older total adds to a newer one as no data.
            let mut newer = totals.clone();
            let mut old_totals = StatsTotals::default();
            old_totals.fold(&without_choices(output_game()), true);
            newer.add(&old_totals);
            let report = card_stats_of(&newer, &live());
            assert_eq!(
                choices_of(&report, "s").outputs["u"],
                face(tally(0, 0, 0), tally(2, 1, 0))
            );
        }

        #[test]
        fn r4672000_parse_game_record_reads_the_new_fields_and_refuses_a_bad_one() {
            for written in [variant_game(), output_game()] {
                let json = serde_json::to_value(&written).unwrap();
                assert_eq!(parse_game_record(&json).unwrap(), written);
            }
            let json = serde_json::to_value(output_game()).unwrap();
            let p1 = &json["game"]["seats"]["p1"];
            assert_eq!(
                p1["createdUsed"][0],
                json!({ "card": "t", "turn": 2, "radiant": false, "source": { "card": "s", "radiant": true } })
            );
            assert_eq!(
                p1["createdUnusedSources"],
                json!([{ "card": "s", "radiant": false }, null])
            );
            assert_eq!(
                p1["picks"][0],
                json!({ "source": { "card": "s", "radiant": false }, "offered": ["x", "y", "z"], "picked": ["y"] })
            );
            let json_v = serde_json::to_value(variant_game()).unwrap();
            assert_eq!(
                json_v["game"]["seats"]["p1"]["playedVariants"][3],
                json!({ "x": 1 })
            );
            assert_eq!(
                json_v["game"]["seats"]["p1"]["playedVariants"][0],
                json!({ "modes": ["one"] })
            );

            let refusal = |json: &Value, key: &str, bad: Value| {
                let mut bad_record = json.clone();
                bad_record["game"]["seats"]["p1"][key] = bad;
                parse_game_record(&bad_record).unwrap_err().message
            };
            assert!(
                refusal(&json_v, "playedVariants", json!([{ "x": "one" }]))
                    .contains("game.seats.p1.playedVariants is not a list of play variants")
            );
            assert!(
                refusal(&json, "createdUnusedSources", json!(["s"]))
                    .contains("game.seats.p1.createdUnusedSources is not a list of makers")
            );
            assert!(
                refusal(&json, "picks", json!([{ "offered": [] }]))
                    .contains("game.seats.p1.picks is not a list of picks")
            );
            assert!(
                refusal(
                    &json,
                    "createdUsed",
                    json!([{ "card": "t", "turn": 2, "radiant": false, "source": "s" }])
                )
                .contains("game.seats.p1.createdUsed[0] is not a Created card's use")
            );
            assert!(
                refusal(
                    &json_v,
                    "castOrSummoned",
                    json!([{ "card": "c", "turn": 2, "radiant": false, "variant": "two" }])
                )
                .contains("game.seats.p1.castOrSummoned[0] is not a cast or summon")
            );
        }

        #[test]
        fn r4672003_format_card_choices_prints_both_tables() {
            let names: IndexMap<&str, &str> = [("s", "Source"), ("t", "Token")].into_iter().collect();
            let name_of = |card: &str| names.get(card).map(|name| name.to_string());
            let report = card_stats(&[variant_game(), output_game()], &live());

            let text = format_card_choices(&report, "s", name_of);
            let lines: Vec<&str> = text.split('\n').collect();
            assert_eq!(lines[0], "Variants of s Source:");
            assert_eq!(lines[1], "No variant recorded.");
            assert_eq!(lines[2], "");
            assert_eq!(lines[3], "Outputs of s Source:");
            let heading = lines.iter().position(|line| line.starts_with("Made ")).unwrap();
            assert_eq!(
                split_wide(lines[heading]),
                ["Made", "By Radiant", "By normal", "Offered", "Picked"]
            );
            let rows: Vec<Vec<String>> = lines[heading + 1..].iter().map(|line| split_wide(line)).collect();
            assert_eq!(
                rows,
                [
                    // `variant_game`'s `d`, made by a normal `s`.
                    ["d", "— (0)", "100.0% (1)", "— (0)", "— (0)"],
                    ["t Token", "100.0% (1)", "— (0)", "— (0)", "— (0)"],
                    ["u", "— (0)", "50.0% (2)", "— (0)", "— (0)"],
                    ["w", "— (0)", "— (0)", "100.0% (1)", "— (0)"],
                    ["x", "— (0)", "— (0)", "100.0% (1)", "100.0% (1)"],
                    ["y", "— (0)", "— (0)", "100.0% (1)", "100.0% (1)"],
                    ["z", "— (0)", "— (0)", "100.0% (1)", "— (0)"],
                ]
                .map(|row| row.map(str::to_string).to_vec())
                .to_vec()
            );

            let text = format_card_choices(&report, "b", name_of);
            let lines: Vec<&str> = text.split('\n').collect();
            assert_eq!(lines[0], "Variants of b:");
            let heading = lines
                .iter()
                .position(|line| line.starts_with("Variant "))
                .unwrap();
            assert_eq!(split_wide(lines[heading]), ["Variant", "Radiant", "Normal"]);
            assert_eq!(split_wide(lines[heading + 1]), ["X=1", "— (0)", "100.0% (1)"]);
            assert_eq!(split_wide(lines[heading + 2]), ["X=2", "— (0)", "100.0% (1)"]);
            assert_eq!(lines[heading + 3], "");
            assert_eq!(lines[heading + 4], "Outputs of b:");
            assert_eq!(lines[heading + 5], "No output recorded.");
        }
    }

    #[test]
    fn r1284000_forced_series_is_some_only_for_a_record_filed_under_a_forced_series() {
        let forced = GameRecord {
            id: "dev:v0.2.3:dev-force-core-090:1".to_string(),
            patch: "v0.2.3".to_string(),
            ..record()
        };
        assert_eq!(forced_series(&forced), Some("dev-force-core-090"));
        let plain = GameRecord {
            id: "dev:v0.2.3:dev:1".to_string(),
            patch: "v0.2.3".to_string(),
            ..record()
        };
        assert_eq!(forced_series(&plain), None);
        assert_eq!(forced_series(&record()), None);
        let mismatched = GameRecord {
            id: "dev:run:1".to_string(),
            patch: "v0.2.3".to_string(),
            ..record()
        };
        assert_eq!(forced_series(&mismatched), None);
        // A mistyped patch cannot hide a forced series: the id alone decides.
        let spoofed = GameRecord {
            id: "dev:v0.2.3:dev-force-core-090:1".to_string(),
            patch: "v9.9.9".to_string(),
            ..record()
        };
        assert_eq!(forced_series(&spoofed), Some("dev-force-core-090"));
    }

    /// R4279000: a dealt card an effect cast or summoned from its seat's deck or hand went into play, so its
    /// game is a played one, on the seen side, and never among the never-drawn.
    mod r4279000_cast_or_summoned {
        use super::*;

        fn cast(card: &str, turn: i32, radiant: bool) -> CreatedUse {
            CreatedUse {
                card: card.to_string(),
                turn,
                radiant,
                variant: None,
                source: None,
            }
        }

        /// p1 (who wins) cast `a` on its draw on turn 3, Radiant, summoned `b` from its deck on turn 5,
        /// played `c` from its hand and never saw `d`; p2 (who loses) held `a` and never saw it.
        fn cast_game() -> GameRecord {
            let mut p1 = seat(&["a", "b", "c", "d"], &["c"], &[], &["c"]);
            p1.played_turns = Some(vec![2]);
            p1.played_radiant = Some(vec![false]);
            p1.cast_or_summoned = Some(vec![cast("a", 3, true), cast("b", 5, false)]);
            let p2 = seat(&["a"], &[], &[], &[]);
            GameRecord {
                game: game(Winner::P1, GameOverReason::HeroDeath, 9, p1, p2),
                ..record()
            }
        }

        #[test]
        fn r4279000_a_card_cast_or_summoned_from_the_deck_is_played_and_seen_never_never_drawn() {
            let report = card_stats(&[cast_game()], &live());
            let a = stats_of(&report, "a");
            assert_eq!(a.in_deck, tally(2, 1, 0));
            assert_eq!(a.played, tally(1, 1, 0));
            assert_eq!(a.drawn_not_played, tally(0, 0, 0));
            assert_eq!(seen(a), tally(1, 1, 0));
            // Only p2's deck, which never saw it, is never drawn.
            assert_eq!(not_drawn(a), tally(1, 0, 0));
            assert_eq!(drawn_delta(a), Some(1.0));
            assert!(
                adjusted_win_rate(a, &StatsField::PRIOR).is_some_and(|rate| rate > ADJUSTED_WIN_RATE_CENTER),
                "{a:?}"
            );
            // R1147000: split by the face it went into play on.
            assert_eq!(a.played_radiant, tally(1, 1, 0));
            assert_eq!(a.played_normal, tally(0, 0, 0));
            let b = stats_of(&report, "b");
            assert_eq!(b.played, tally(1, 1, 0));
            assert_eq!(b.played_normal, tally(1, 1, 0));
            assert_eq!(not_drawn(b), tally(0, 0, 0));
            // A play from the hand reads as before, and a card never seen is never drawn.
            let c = stats_of(&report, "c");
            assert_eq!((c.played, c.played_normal), (tally(1, 1, 0), tally(1, 1, 0)));
            assert_eq!(not_drawn(stats_of(&report, "d")), tally(1, 1, 0));
        }

        #[test]
        fn r4279000_a_seat_that_only_cast_splits_its_casts_by_face_and_counts_their_turns() {
            let mut p1 = seat(&["a"], &[], &[], &[]);
            p1.cast_or_summoned = Some(vec![cast("a", 4, false), cast("a", 6, false)]);
            let lost = GameRecord {
                game: game(
                    Winner::P2,
                    GameOverReason::HeroDeath,
                    9,
                    p1,
                    seat(&[], &[], &[], &[]),
                ),
                ..record()
            };
            let report = card_stats(std::slice::from_ref(&lost), &live());
            let a = stats_of(&report, "a");
            assert_eq!(a.played, tally(1, 0, 0));
            assert_eq!(a.played_normal, tally(1, 0, 0));
            assert_eq!(not_drawn(a), tally(0, 0, 0));
            let mut totals = StatsTotals::default();
            totals.fold(&lost, true);
            let drills = face_drills_of(&totals, |_: &TotalsKey| true, 10, StatsFace::All);
            let once = DrillCount { games: 1, wins: 0 };
            assert_eq!(drills["a"].by_turn, vec![(4, once), (6, once)]);
        }

        #[test]
        fn r4279000_parse_reads_the_casts_and_summons_and_refuses_a_malformed_one() {
            let written = cast_game();
            let json = serde_json::to_value(&written).unwrap();
            assert_eq!(
                json["game"]["seats"]["p1"]["castOrSummoned"][0],
                json!({ "card": "a", "turn": 3, "radiant": true })
            );
            assert!(
                json["game"]["seats"]["p2"].get("castOrSummoned").is_none(),
                "an absent list is not written"
            );
            assert_eq!(parse_game_record(&json).unwrap(), written);

            let refusal = |list: Value| {
                let mut bad = json.clone();
                bad["game"]["seats"]["p1"]["castOrSummoned"] = list;
                parse_game_record(&bad).unwrap_err().message
            };
            assert!(
                refusal(json!([{ "card": "a", "turn": 0, "radiant": false }]))
                    .contains("game.seats.p1.castOrSummoned[0] is not a cast or summon")
            );
            assert!(
                refusal(json!("a"))
                    .contains("game.seats.p1.castOrSummoned is not a list of casts and summons")
            );
        }
    }

    // R4673000, R4673001: each face of a card read against a field of its own, and its drills.
    mod r4673000_faces {
        use super::*;

        fn close(a: f64, b: f64) -> bool {
            (a - b).abs() < 1e-9
        }

        /// `games` seats a side: played (so seen, R5054000) Radiant won at `radiant`, played normal at `normal`,
        /// and never drawn at `never`.
        fn faced(games: i32, radiant: f64, normal: f64, never: f64) -> CardStats {
            let wins = |rate: f64| (f64::from(games) * rate).round() as i32;
            let won = wins(radiant) + wins(normal);
            CardStats {
                card: "a".to_string(),
                in_deck: tally(3 * games, won + wins(never), 0),
                opening_hand: tally(0, 0, 0),
                going_first: tally(0, 0, 0),
                going_second: tally(0, 0, 0),
                played: tally(2 * games, won, 0),
                drawn_not_played: tally(0, 0, 0),
                played_radiant: tally(games, wins(radiant), 0),
                played_normal: tally(games, wins(normal), 0),
                seen_radiant: tally(games, wins(radiant), 0),
                seen_normal: tally(games, wins(normal), 0),
                created_played: tally(0, 0, 0),
                created_not_played: tally(0, 0, 0),
                created_played_radiant: tally(0, 0, 0),
                created_played_normal: tally(0, 0, 0),
                swing: Sparse::default(),
                created_swing: Sparse::default(),
                choices: Sparse::default(),
            }
        }

        /// Forty cards of 1,000 seats a face: half Radiant at 71%, half at 57%, every normal face at 52%, every
        /// never-drawn deck at 50%. A Radiant face is 14 points above its never-drawn games on average, a
        /// normal face 2.
        fn upgraded_field() -> Vec<CardStats> {
            (0..40)
                .map(|at| faced(1000, if at < 20 { 0.71 } else { 0.57 }, 0.52, 0.50))
                .collect()
        }

        #[test]
        fn r4673000_a_typical_radiant_face_reads_an_even_game_against_the_radiant_field() {
            let cards = upgraded_field();
            let radiant = face_stats_field(&cards, StatsFace::Radiant, 1);
            // Equal games, so equal weights: the centre is the mean delta, τ² the deltas' sample variance less
            // their sampling variance.
            assert_eq!(radiant.cards, 40);
            assert!(close(radiant.center, 0.14), "{}", radiant.center);
            let noise: f64 = 0.25 * (2.0 / 1000.0);
            assert!(
                close(radiant.spread, (40.0 * 0.07 * 0.07 / 39.0 - noise).sqrt()),
                "{}",
                radiant.spread
            );
            // The normal faces are alike: their centre is their shared 2 points, their spread the floor.
            let normal = face_stats_field(&cards, StatsFace::Normal, 1);
            assert!(close(normal.center, 0.02), "{}", normal.center);
            assert!(close(normal.spread, ADJUSTED_FIELD_SPREAD_FLOOR));
            // Every face's baseline is the average deck's, as All's is.
            let all = stats_field(&cards, 1);
            assert!(close(radiant.baseline, all.baseline) && close(normal.baseline, all.baseline));

            // A card whose Radiant face is exactly as much better as the field's reads an even game on Radiant,
            // and on Normal too, its normal face the field's.
            let typical = faced(1000, 0.64, 0.52, 0.50);
            let (rate, (low, high)) = face_adjusted(&typical, StatsFace::Radiant, &radiant).unwrap();
            assert!(close(rate, ADJUSTED_WIN_RATE_CENTER), "{rate}");
            assert!(low < rate && rate < high);
            assert!(close(
                face_adjusted(&typical, StatsFace::Normal, &normal).unwrap().0,
                ADJUSTED_WIN_RATE_CENTER
            ));
            // Read with no field of its own (R2777000's prior, centred on no lift), the same Radiant face would
            // read above the band.
            assert!(
                face_adjusted(&typical, StatsFace::Radiant, &StatsField::PRIOR)
                    .unwrap()
                    .0
                    > TIER_BAND_HIGH
            );
        }

        #[test]
        fn r4673000_a_radiant_face_above_the_field_reads_above_it_and_its_gap_clears_zero() {
            let cards = upgraded_field();
            let radiant_field = face_stats_field(&cards, StatsFace::Radiant, 1);
            let normal_field = face_stats_field(&cards, StatsFace::Normal, 1);
            // 24 points above its never-drawn games on Radiant, 10 above the field's 14; its normal face the
            // field's own.
            let strong = faced(4000, 0.74, 0.52, 0.50);
            let radiant = face_adjusted(&strong, StatsFace::Radiant, &radiant_field).unwrap();
            let normal = face_adjusted(&strong, StatsFace::Normal, &normal_field).unwrap();
            assert!(radiant.0 > TIER_BAND_HIGH, "{radiant:?}");
            assert!(close(normal.0, ADJUSTED_WIN_RATE_CENTER), "{normal:?}");
            let weight = |field: &StatsField| {
                let prior = field.spread * field.spread;
                prior / (prior + 0.25 * (2.0 / 4000.0))
            };
            assert!(close(radiant.0, 0.5 + weight(&radiant_field) * 0.10));
            assert_eq!(
                tier_in(radiant.0, radiant.1.0, radiant.1.1, StatsFace::Radiant.band()),
                CardTier::S
            );

            // The gap: Radiant less Normal, its range the two half-widths summed in quadrature, clear of 0.
            let (gap, (low, high)) = radiant_gap(normal, radiant);
            assert!(close(gap, radiant.0 - normal.0));
            let half = |(_, (from, to)): (f64, (f64, f64))| (to - from) / 2.0;
            let spread = (half(normal).powi(2) + half(radiant).powi(2)).sqrt();
            assert!(close(gap - low, spread) && close(high - gap, spread));
            assert!(low > 0.0, "{low}");
            // A card whose faces are both the field's has a gap of about 0, its range across 0.
            let typical = faced(4000, 0.64, 0.52, 0.50);
            let (even, (from, to)) = radiant_gap(
                face_adjusted(&typical, StatsFace::Normal, &normal_field).unwrap(),
                face_adjusted(&typical, StatsFace::Radiant, &radiant_field).unwrap(),
            );
            assert!(close(even, 0.0) && from < 0.0 && to > 0.0, "{even} {from} {to}");
        }

        #[test]
        fn r4673000_a_face_short_of_games_or_of_never_drawn_games_reads_none() {
            let cards = upgraded_field();
            let field = face_stats_field(&cards, StatsFace::Radiant, 20);
            // Never seen Radiant (R5054000): no Radiant rate, while its normal face has one.
            let never_radiant = CardStats {
                played_radiant: tally(0, 0, 0),
                seen_radiant: tally(0, 0, 0),
                ..faced(1000, 0.64, 0.52, 0.50)
            };
            assert_eq!(face_adjusted(&never_radiant, StatsFace::Radiant, &field), None);
            let normal = face_stats_field(&cards, StatsFace::Normal, 20);
            assert!(face_adjusted(&never_radiant, StatsFace::Normal, &normal).is_some());
            // Ten never-drawn games, below the floor of 20: no face reads a rate, though All reads the card against
            // the average deck (R3070000).
            let rarely_undrawn = CardStats {
                in_deck: tally(2010, 1165, 0),
                ..faced(1000, 0.64, 0.52, 0.50)
            };
            assert_eq!(not_drawn(&rarely_undrawn), tally(10, 5, 0));
            for face in [StatsFace::Normal, StatsFace::Radiant] {
                assert_eq!(face_adjusted(&rarely_undrawn, face, &field), None, "{face}");
            }
            assert!(face_adjusted(&rarely_undrawn, StatsFace::All, &field).is_some());
            assert_eq!(
                face_adjusted(&rarely_undrawn, StatsFace::All, &field),
                adjusted_win_rate(&rarely_undrawn, &field).zip(adjusted_interval(&rarely_undrawn, &field))
            );

            // A face's field reads only the cards with the floor on both sides: 19 Radiant seats give no delta, and
            // too few cards keep the prior's centre and spread.
            let mut few: Vec<CardStats> = cards[..ADJUSTED_FIELD_MIN_CARDS - 1].to_vec();
            few.push(CardStats {
                played_radiant: tally(19, 14, 0),
                seen_radiant: tally(19, 14, 0),
                ..faced(1000, 0.71, 0.52, 0.50)
            });
            let prior = face_stats_field(&few, StatsFace::Radiant, 20);
            assert_eq!(
                (prior.center, prior.spread, prior.cards),
                (
                    StatsField::PRIOR.center,
                    StatsField::PRIOR.spread,
                    StatsField::PRIOR.cards
                )
            );
            assert_eq!(
                face_stats_field(&few, StatsFace::Normal, 20).cards,
                ADJUSTED_FIELD_MIN_CARDS
            );

            // A Created card no seat used on a face reads none on it.
            let made = CreatedStats {
                card: "t".to_string(),
                created_played: tally(40, 24, 0),
                created_not_played: tally(40, 20, 0),
                created_played_radiant: tally(0, 0, 0),
                created_played_normal: tally(40, 24, 0),
                swing: SwingTally::default(),
            };
            let deck = StatsField {
                baseline: 0.5,
                ..StatsField::PRIOR
            };
            assert_eq!(
                created_face_adjusted(&made, StatsFace::Radiant, &deck, &deck),
                None
            );
            assert_eq!(
                created_face_adjusted(&made, StatsFace::Normal, &deck, &deck),
                held_adjusted(&tally(40, 24, 0), &deck)
            );
        }

        #[test]
        fn r4673000_all_reads_as_before() {
            // R2777000's +20-point card over 4,000 games a side under the prior field: the very bits of its
            // formula, `0.5 + τ²/(τ² + SE²) · delta`.
            let card = CardStats {
                in_deck: tally(8000, 4000, 0),
                played: tally(4000, 2400, 0),
                played_radiant: tally(0, 0, 0),
                played_normal: tally(0, 0, 0),
                ..faced(4000, 0.5, 0.5, 0.4)
            };
            let noise =
                ADJUSTED_WIN_RATE_CENTER * (1.0 - ADJUSTED_WIN_RATE_CENTER) * (1.0 / 4000.0 + 1.0 / 4000.0);
            let prior = ADJUSTED_WIN_RATE_PRIOR_SPREAD * ADJUSTED_WIN_RATE_PRIOR_SPREAD;
            let weight = prior / (prior + noise);
            let delta = 2400.0 / 4000.0 - 1600.0 / 4000.0;
            let rate = ADJUSTED_WIN_RATE_CENTER + weight * (delta - 0.0);
            let half = STATS_INTERVAL_Z * (weight * noise).sqrt();
            let (all, (low, high)) = face_adjusted(&card, StatsFace::All, &StatsField::PRIOR).unwrap();
            assert_eq!(all.to_bits(), rate.to_bits());
            assert_eq!(low.to_bits(), (rate - half).to_bits());
            assert_eq!(high.to_bits(), (rate + half).to_bits());
            assert_eq!(
                adjusted_win_rate(&card, &StatsField::PRIOR).map(f64::to_bits),
                Some(rate.to_bits())
            );

            // On All the face functions are the card's own, field, Created field and tier alike.
            let cards = upgraded_field();
            for floor in [1, 20] {
                let field = stats_field(&cards, floor);
                assert_eq!(face_stats_field(&cards, StatsFace::All, floor), field);
                for card in &cards {
                    assert_eq!(
                        face_adjusted(card, StatsFace::All, &field),
                        adjusted_win_rate(card, &field).zip(adjusted_interval(card, &field))
                    );
                    assert_eq!(face_side(card, StatsFace::All), seen(card));
                }
            }
            let created: Vec<CreatedStats> = (0..40)
                .map(|at| CreatedStats {
                    card: format!("t{at}"),
                    created_played: tally(500, if at < 20 { 300 } else { 260 }, 0),
                    created_not_played: tally(500, 280, 0),
                    created_played_radiant: tally(200, 130, 0),
                    created_played_normal: tally(300, if at < 20 { 170 } else { 130 }, 0),
                    swing: SwingTally::default(),
                })
                .collect();
            let deck = stats_field(&cards, 20);
            let made = created_field(&created, &deck);
            assert_eq!(created_face_field(&created, StatsFace::All, &deck), made);
            assert_eq!(made.cards, 40);
            for stats in &created {
                assert_eq!(created_face_side(stats, StatsFace::All), stats.made());
                assert_eq!(
                    created_face_adjusted(stats, StatsFace::All, &made, &deck),
                    created_adjusted(stats, &made, &deck)
                );
            }
            // A Created face reads its own field: the normal uses differ, the Radiant ones are all alike.
            let radiant = created_face_field(&created, StatsFace::Radiant, &deck);
            assert_eq!(radiant.cards, 40);
            assert!(close(radiant.spread, ADJUSTED_FIELD_SPREAD_FLOOR));
            assert!(close(radiant.baseline, deck.baseline + radiant.center));
            assert!(close(radiant.center, 0.65 - deck.baseline), "{}", radiant.center);

            // All's band is R3022000's constants, each face's its own; a band moves the tiers read in it.
            assert_eq!(
                TierBand::ALL,
                TierBand {
                    low: TIER_BAND_LOW,
                    high: TIER_BAND_HIGH,
                    a_from: TIER_A_FROM,
                    c_from: TIER_C_FROM
                }
            );
            assert_eq!(
                StatsFace::Normal.band(),
                TierBand {
                    low: NORMAL_TIER_BAND_LOW,
                    high: NORMAL_TIER_BAND_HIGH,
                    a_from: NORMAL_TIER_A_FROM,
                    c_from: NORMAL_TIER_C_FROM
                }
            );
            assert_eq!(
                StatsFace::Radiant.band(),
                TierBand {
                    low: RADIANT_TIER_BAND_LOW,
                    high: RADIANT_TIER_BAND_HIGH,
                    a_from: RADIANT_TIER_A_FROM,
                    c_from: RADIANT_TIER_C_FROM
                }
            );
            assert_eq!(StatsFace::All.band(), TierBand::ALL);
            for (rate, low, high) in [
                (0.56, 0.51, 0.61),
                (0.56, 0.49, 0.63),
                (0.53, 0.4, 0.6),
                (0.51, 0.4, 0.6),
                (0.48, 0.4, 0.6),
                (0.46, 0.4, 0.6),
                (0.44, 0.39, 0.49),
            ] {
                assert_eq!(tier_in(rate, low, high, TierBand::ALL), tier_of(rate, low, high));
            }
            let wide = TierBand {
                low: 0.40,
                high: 0.60,
                a_from: 0.55,
                c_from: 0.45,
            };
            assert_eq!(tier_in(0.56, 0.51, 0.61, wide), CardTier::A);
            assert_eq!(tier_in(0.53, 0.4, 0.6, wide), CardTier::B);
            assert_eq!(tier_in(0.44, 0.39, 0.49, wide), CardTier::D);
        }

        /// A seat whose deck is a, b and c, which played `played` on turn 2 each, Radiant where `radiant` says, or
        /// with no face flags at all when `radiant` is `None`.
        fn played_seat(played: &[&str], radiant: Option<Vec<bool>>) -> SeatSummary {
            SeatSummary {
                played_turns: Some(vec![2; played.len()]),
                played_radiant: radiant,
                ..seat(&["a", "b", "c"], played, &[], played)
            }
        }

        #[test]
        fn r4673001_the_drills_are_folded_by_face_and_a_seat_without_face_flags_is_in_neither() {
            let record = |id: &str, winner: Winner, p1: SeatSummary, p2: SeatSummary| GameRecord {
                id: id.to_string(),
                game: game(winner, GameOverReason::HeroDeath, 12, p1, p2),
                ..record()
            };
            let records = [
                // p1 plays a Radiant and wins; p2 plays a normal and loses.
                record(
                    "m1",
                    Winner::P1,
                    played_seat(&["a"], Some(vec![true])),
                    played_seat(&["a"], Some(vec![false])),
                ),
                // a played twice, once Radiant: the seat counts on Radiant alone. p2's plays carry no flags.
                record(
                    "m2",
                    Winner::P2,
                    played_seat(&["a", "a"], Some(vec![false, true])),
                    played_seat(&["a"], None),
                ),
                // p1 never plays a; p2 plays it normal and wins.
                record(
                    "m3",
                    Winner::P2,
                    played_seat(&["b"], Some(vec![true])),
                    played_seat(&["a"], Some(vec![false])),
                ),
            ];
            let mut totals = StatsTotals::default();
            for record in &records {
                totals.fold(record, true);
            }
            let mut a = CardTotal::new("a");
            for cards in totals.cards.values() {
                a.add(&cards["a"]);
            }
            let game = |games: i64, wins: i64| DrillCount { games, wins };
            // R1147000's tallies and the face drills count the same seats.
            assert_eq!(a.stats.played_radiant, tally(2, 1, 0));
            assert_eq!(a.stats.played_normal, tally(2, 1, 0));
            assert_eq!(a.radiant.get().unwrap().turns, IndexMap::from([(2, game(2, 1))]));
            assert_eq!(a.normal.get().unwrap().turns, IndexMap::from([(2, game(2, 1))]));
            assert_eq!(
                a.radiant.get().unwrap().co,
                IndexMap::from([("b".to_string(), game(2, 1)), ("c".to_string(), game(2, 1))])
            );
            // All counts every seat that held it, the flagless one among them.
            assert_eq!(a.turns, IndexMap::from([(2, game(5, 3))]));
            assert_eq!(a.co["b"].games, 6);
            assert_eq!(a.face(StatsFace::All, &FaceDrills::default()), None);
            // An empty face is that face's, empty, never All's.
            let empty = FaceDrills::default();
            assert_eq!(CardTotal::new("a").face(StatsFace::Radiant, &empty), Some(&empty));

            // The drill-down reads each face's drills, its co-played ties in the order first met.
            let drills = |face| face_drills_of(&totals, |_: &TotalsKey| true, 10, face);
            let radiant = &drills(StatsFace::Radiant)["a"];
            assert_eq!(radiant.by_turn, vec![(2, game(2, 1))]);
            assert_eq!(
                radiant.co_played,
                vec![("b".to_string(), game(2, 1)), ("c".to_string(), game(2, 1))]
            );
            assert_eq!(drills(StatsFace::Normal)["a"].by_turn, vec![(2, game(2, 1))]);

            // Totals folded before the faces were (or without drills) give a face none.
            let mut old = totals.clone();
            for cards in old.cards.values_mut() {
                for total in cards.values_mut() {
                    total.radiant = Sparse::default();
                    total.normal = Sparse::default();
                }
            }
            let empty = &face_drills_of(&old, |_: &TotalsKey| true, 10, StatsFace::Radiant)["a"];
            assert!(empty.by_turn.is_empty() && empty.co_played.is_empty());
            let selected = totals.select(&[GameSource::Live], None, None, false);
            assert!(selected.cards.values().all(|cards| {
                cards
                    .values()
                    .all(|total| total.radiant.is_empty() && total.normal.is_empty())
            }));
            assert_eq!(
                totals.select(&[GameSource::Live], None, None, true).cards,
                totals.cards
            );

            // A total with no face drills writes as before; one with them reads back the same.
            let json = serde_json::to_value(&old.cards.values().next().unwrap()["a"]).unwrap();
            assert!(json.get("radiant").is_none() && json.get("normal").is_none());
            let written = &totals.cards.values().next().unwrap()["a"];
            let back: CardTotal = serde_json::from_value(serde_json::to_value(written).unwrap()).unwrap();
            assert_eq!(&back, written);
        }
    }

    // R4676000: each choice a card offers read against a field of every card's variants.
    mod r4676000_variants {
        use super::*;

        fn close(a: f64, b: f64) -> bool {
            (a - b).abs() < 1e-9
        }

        fn won(games: i32, rate: f64) -> Tally {
            tally(games, (f64::from(games) * rate).round() as i32, 0)
        }

        /// A card's choices, each `(label, radiant tally, normal tally)`.
        fn choices(rows: &[(&str, Tally, Tally)]) -> CardChoices {
            CardChoices {
                variants: rows
                    .iter()
                    .map(|(label, radiant, normal)| {
                        (
                            label.to_string(),
                            FaceTally {
                                radiant: *radiant,
                                normal: *normal,
                            },
                        )
                    })
                    .collect(),
                ..CardChoices::default()
            }
        }

        #[test]
        fn r4676000_rows_split_a_label_by_kind_and_group_the_top_x() {
            let a = won(10, 0.5);
            let none = Tally::default();
            let card = choices(&[
                ("deal + heal, X=1, Embiggened", a, none),
                ("deal + heal, X=2, Not Embiggened", a, none),
                ("gain, X=7", a, a),
                ("gain, X=5", a, none),
                ("X=3", none, a),
            ]);
            let rows = variant_rows(&card);
            let keys: Vec<(VariantKind, &str, &str)> = rows
                .iter()
                .map(|row| (row.kind, row.key.as_str(), row.label.as_str()))
                .collect();
            assert_eq!(
                keys,
                [
                    (VariantKind::Mode, "deal + heal", "deal + heal"),
                    (VariantKind::Mode, "gain", "gain"),
                    (VariantKind::X, "1", "X = 1"),
                    (VariantKind::X, "2", "X = 2"),
                    (VariantKind::X, "3", "X = 3"),
                    (VariantKind::X, VARIANT_X_GROUP_KEY, "X ≥ 5"),
                    (VariantKind::Embiggen, VARIANT_EMBIGGENED_KEY, VARIANT_EMBIGGENED),
                    (
                        VariantKind::Embiggen,
                        VARIANT_NOT_EMBIGGENED_KEY,
                        VARIANT_NOT_EMBIGGENED
                    ),
                ]
            );
            // X=5 and X=7 are one row: their seats added, by face.
            let top = &rows[5];
            assert_eq!(top.games.radiant.games, 20);
            assert_eq!(top.games.normal.games, 10);
            assert_eq!(top.games.on(StatsFace::All).games, 30);
            // The options' row adds every label that holds them, and names each option apart.
            assert_eq!(rows[0].games.on(StatsFace::All).games, 20);
            assert_eq!(rows[0].options(), ["deal", "heal"]);
            assert_eq!(rows[1].options(), ["gain"]);
            assert!(rows[2].options().is_empty());
            assert!(rows[6].options().is_empty());
            // A label is what `PlayVariant::label` writes.
            let label = PlayVariant {
                modes: vec!["deal".to_string(), "heal".to_string()],
                x: Some(1),
                embiggened: Some(true),
                ..PlayVariant::default()
            }
            .label();
            assert_eq!(label, "deal + heal, X=1, Embiggened");
        }

        #[test]
        fn r4676000_a_variant_that_wins_more_than_its_sibling_reads_above_it() {
            let never = won(400, 0.45);
            let card = choices(&[
                ("bounce all units", won(200, 0.60), Tally::default()),
                ("destroy all enemy units", won(200, 0.50), Tally::default()),
            ]);
            let field = variant_field([(&card, never)], StatsFace::All, 20);
            // Too few rows for a field of its own: the prior's centre and spread.
            assert_eq!(field.cards, 0);
            let rows = variant_rows(&card);
            let read = |at: usize| {
                variant_figures(&rows[at].games.on(StatsFace::All), &never, StatsFace::All, &field)
            };
            let (better, worse) = (read(0), read(1));
            assert!(better.has_enough_games && worse.has_enough_games);
            assert!(better.adjusted.unwrap().0 > worse.adjusted.unwrap().0);
            assert!(
                better.tier.unwrap() <= worse.tier.unwrap(),
                "{better:?} {worse:?}"
            );
        }

        #[test]
        fn r4676000_the_field_is_read_over_every_cards_variants() {
            // Forty cards, each two options 4 and 8 points over its never-drawn games: the field's centre is the
            // typical play's 6 points, so a variant at 6 points reads an even game.
            let never = won(1000, 0.50);
            let cards: Vec<CardChoices> = (0..40)
                .map(|_| {
                    choices(&[
                        ("a", won(1000, 0.54), Tally::default()),
                        ("b", won(1000, 0.58), Tally::default()),
                    ])
                })
                .collect();
            let field = variant_field(cards.iter().map(|card| (card, never)), StatsFace::All, 20);
            assert_eq!(field.cards, 80);
            assert!(close(field.center, 0.06), "{}", field.center);
            let typical = variant_figures(&won(1000, 0.56), &never, StatsFace::All, &field);
            assert!(close(typical.adjusted.unwrap().0, ADJUSTED_WIN_RATE_CENTER));
            // A card with too few never-drawn games gives the field nothing.
            let short = variant_field(cards.iter().map(|card| (card, won(19, 0.5))), StatsFace::All, 20);
            assert_eq!(short.cards, 0);
        }

        #[test]
        fn r4676000_a_variant_below_the_floor_reads_none_and_faces_split_them() {
            let never = won(400, 0.5);
            let card = choices(&[("a", won(30, 0.6), won(10, 0.4))]);
            let field = variant_field([(&card, never)], StatsFace::All, 20);
            let row = &variant_rows(&card)[0];
            // All reads both faces' 40 seats; Normal its 10, below the floor: no tier.
            let all = variant_figures(&row.games.on(StatsFace::All), &never, StatsFace::All, &field);
            assert_eq!(all.games, 40);
            assert!(all.has_enough_games && all.tier.is_some());
            let normal = variant_figures(
                &row.games.on(StatsFace::Normal),
                &never,
                StatsFace::Normal,
                &field,
            );
            assert_eq!(normal.games, 10);
            assert!(!normal.has_enough_games);
            assert_eq!(normal.tier, None);
            let radiant = variant_figures(
                &row.games.on(StatsFace::Radiant),
                &never,
                StatsFace::Radiant,
                &field,
            );
            assert_eq!(radiant.games, 30);
            assert!(radiant.adjusted.unwrap().0 > normal.adjusted.unwrap().0);
            // A card with too few never-drawn games reads no rate at all.
            let short = variant_figures(&won(30, 0.6), &won(19, 0.5), StatsFace::All, &field);
            assert_eq!(short.adjusted, None);
            assert_eq!(short.tier, None);
        }
    }

    // R4679000: each card a source made read against the source's other outputs.
    mod r4679000_outputs {
        use super::*;

        fn close(a: f64, b: f64) -> bool {
            (a - b).abs() < 1e-9
        }

        fn won(games: i32, rate: f64) -> Tally {
            tally(games, (f64::from(games) * rate).round() as i32, 0)
        }

        /// A source's outputs, each `(card, radiant tally, normal tally)`.
        fn outputs(rows: &[(&str, Tally, Tally)]) -> CardChoices {
            CardChoices {
                outputs: rows
                    .iter()
                    .map(|(card, radiant, normal)| {
                        (
                            card.to_string(),
                            FaceTally {
                                radiant: *radiant,
                                normal: *normal,
                            },
                        )
                    })
                    .collect(),
                ..CardChoices::default()
            }
        }

        /// The normal face's seats alone.
        fn normal(games: Tally) -> FaceTally {
            FaceTally {
                radiant: Tally::default(),
                normal: games,
            }
        }

        fn keys(rows: &[OutputFigures]) -> Vec<&str> {
            rows.iter().map(|row| row.card.as_str()).collect()
        }

        fn row<'a>(rows: &'a [OutputFigures], card: &str) -> &'a OutputFigures {
            rows.iter().find(|row| row.card == card).unwrap()
        }

        #[test]
        fn r4679000_siblings_are_read_against_each_other() {
            let none = Tally::default();
            // Written out of order: the rows come back by adjusted rate, best first.
            let source = outputs(&[
                ("c", none, tally(10, 5, 2)),
                ("b", none, won(100, 0.4)),
                ("a", none, won(100, 0.6)),
            ]);
            // Each output's siblings are every other output's seats, added.
            let sides = output_sides(&source, StatsFace::All);
            assert_eq!(
                sides,
                [
                    ("c", tally(10, 5, 2), tally(200, 100, 0)),
                    ("b", won(100, 0.4), tally(110, 65, 2)),
                    ("a", won(100, 0.6), tally(110, 45, 2)),
                ]
            );
            let field = output_field([&source], StatsFace::All, 20);
            // Too few outputs for a field of their own: the prior's centre and spread.
            assert_eq!(field.cards, 0);
            let rows = output_figures(&source, StatsFace::All, &field);
            assert_eq!(keys(&rows), ["a", "b", "c"]);
            let (a, b, c) = (&rows[0], &rows[1], &rows[2]);
            assert!(a.adjusted.unwrap().0 > ADJUSTED_WIN_RATE_CENTER, "{a:?}");
            assert!(b.adjusted.unwrap().0 < ADJUSTED_WIN_RATE_CENTER, "{b:?}");
            assert!(a.tier.is_some() && a.has_enough_games);
            // c has too few seats of its own: no tier, and after every row with one.
            assert!(!c.has_enough_games);
            assert_eq!(c.tier, None);
            assert_eq!(
                rows.iter().map(|row| row.share).collect::<Vec<_>>(),
                [0.476, 0.476, 0.048]
            );
            assert!(
                rows.iter()
                    .all(|row| row.offered.is_none() && row.pick_rate.is_none())
            );
            // A source with a single output has no sibling to read it against.
            let alone = outputs(&[("only", none, won(50, 0.5))]);
            let rows = output_figures(&alone, StatsFace::All, &field);
            assert_eq!(rows.len(), 1);
            assert!(close(rows[0].share, 1.0));
            assert_eq!(rows[0].adjusted, None);
            assert_eq!(rows[0].tier, None);
        }

        #[test]
        fn r4679000_the_field_is_read_over_every_sources_outputs() {
            // Forty sources, each two outputs 4 points apart: the field's centre is a typical output's distance
            // from its siblings, none, so the two read as far above an even game as below it.
            let sources: Vec<CardChoices> = (0..40)
                .map(|_| {
                    outputs(&[
                        ("a", Tally::default(), won(1000, 0.54)),
                        ("b", Tally::default(), won(1000, 0.58)),
                    ])
                })
                .collect();
            let field = output_field(&sources, StatsFace::All, 20);
            assert_eq!(field.cards, 80);
            assert!(field.center.abs() < 1e-9, "{}", field.center);
            let rows = output_figures(&sources[0], StatsFace::All, &field);
            let (a, b) = (
                row(&rows, "a").adjusted.unwrap().0,
                row(&rows, "b").adjusted.unwrap().0,
            );
            assert!(close(a + b, 2.0 * ADJUSTED_WIN_RATE_CENTER), "{a} {b}");
            assert!(a < ADJUSTED_WIN_RATE_CENTER, "{a}");
            // Outputs below the floor on either side give the field nothing.
            let short: Vec<CardChoices> = (0..40)
                .map(|_| {
                    outputs(&[
                        ("a", Tally::default(), won(19, 0.5)),
                        ("b", Tally::default(), won(19, 0.5)),
                    ])
                })
                .collect();
            assert_eq!(output_field(&short, StatsFace::All, 20).cards, 0);
        }

        #[test]
        fn r4679000_a_discover_reads_its_offers_and_pick_rate() {
            let offer = |offered: i32, picked: i32| OfferTally {
                offered: normal(tally(offered, 0, 0)),
                picked: normal(tally(picked, 0, 0)),
            };
            // v was made though never offered (a copy of the source made it another way); w too few times to read.
            let source = CardChoices {
                outputs: [
                    ("v", won(3, 0.5)),
                    ("x", won(40, 0.6)),
                    ("w", won(5, 0.4)),
                    ("y", won(25, 0.4)),
                ]
                .into_iter()
                .map(|(card, games)| (card.to_string(), normal(games)))
                .collect(),
                offers: [
                    ("z", offer(30, 0)),
                    ("y", offer(50, 25)),
                    ("w", offer(10, 5)),
                    ("x", offer(50, 40)),
                ]
                .into_iter()
                .map(|(card, offer)| (card.to_string(), offer))
                .collect(),
                ..CardChoices::default()
            };
            let field = output_field([&source], StatsFace::All, 20);
            let rows = output_figures(&source, StatsFace::All, &field);
            // The two read first, then the rest by games.
            assert_eq!(keys(&rows), ["x", "y", "w", "v", "z"]);
            assert_eq!(
                rows.iter().map(|row| row.pick_rate).collect::<Vec<_>>(),
                [Some(0.8), Some(0.5), Some(0.5), None, Some(0.0)]
            );
            assert_eq!(
                rows.iter().map(|row| row.offered).collect::<Vec<_>>(),
                [Some(50), Some(50), Some(10), Some(0), Some(30)]
            );
            // z was offered and never picked: no seat made it.
            let z = &rows[4];
            assert_eq!(z.games, 0);
            assert!(close(z.share, 0.0));
            assert_eq!(z.adjusted, None);
            assert_eq!(z.tier, None);
            // Nothing offered on the Radiant face: no row there.
            assert!(output_figures(&source, StatsFace::Radiant, &field).is_empty());
            // A source that only offered: its rows have no share to read.
            let asked = CardChoices {
                offers: [("z".to_string(), offer(30, 6))].into_iter().collect(),
                ..CardChoices::default()
            };
            let only = output_figures(&asked, StatsFace::All, &field);
            assert_eq!(keys(&only), ["z"]);
            assert!(close(only[0].share, 0.0) && only[0].pick_rate == Some(0.2));
        }

        #[test]
        fn r4679000_a_source_made_on_both_faces_splits_by_its_face() {
            let source = outputs(&[
                ("t", won(30, 0.6), won(10, 0.4)),
                ("u", won(30, 0.5), won(30, 0.5)),
                ("v", won(20, 0.5), Tally::default()),
            ]);
            let read = |face: StatsFace| output_figures(&source, face, &output_field([&source], face, 20));
            let all = read(StatsFace::All);
            assert_eq!(["t", "u", "v"].map(|card| row(&all, card).games), [40, 60, 20]);
            // Normal reads the normal sources' seats: v was made only by a Radiant one.
            let normal = read(StatsFace::Normal);
            assert_eq!(normal.len(), 2);
            let (t, u) = (row(&normal, "t"), row(&normal, "u"));
            assert_eq!(t.games, 10);
            assert!(!t.has_enough_games);
            assert!(close(t.share, 0.25) && close(u.share, 0.75));
            // Radiant: t wins 60% against its siblings' 50%, u 50% against their 56%.
            let radiant = read(StatsFace::Radiant);
            let (t, u) = (row(&radiant, "t"), row(&radiant, "u"));
            assert_eq!(t.games, 30);
            assert!(close(t.share, 0.375));
            assert!(t.adjusted.unwrap().0 > u.adjusted.unwrap().0, "{t:?} {u:?}");
            assert_eq!(keys(&radiant)[0], "t");
        }
    }

    mod r4707001_rolled {
        use super::*;

        fn close(a: f64, b: f64) -> bool {
            (a - b).abs() < 1e-9
        }

        fn effect(card: &str, picked: &[i32], of: i32) -> RolledOutcome {
            RolledOutcome::Effect {
                card: card.to_string(),
                picked: picked.to_vec(),
                labels: picked.iter().map(|at| format!("entry {at}")).collect(),
                of,
            }
        }

        fn coin(coins: i32, heads: i32, lucky: i32) -> RolledOutcome {
            RolledOutcome::Coin {
                card: "gary".to_string(),
                coins,
                heads,
                lucky,
            }
        }

        fn die(sides: i32, lucky: i32, hit: Option<(i32, i32)>, kept: &[i32]) -> RolledOutcome {
            RolledOutcome::Die {
                card: "dice".to_string(),
                sides,
                lucky,
                hit: hit.map(|(from, to)| RollHit { from, to }),
                kept: kept.to_vec(),
            }
        }

        fn rolling(rolled: Vec<RolledOutcome>) -> Option<PlayVariant> {
            Some(PlayVariant {
                rolled,
                ..PlayVariant::default()
            })
        }

        /// The outcome's expected count in this roll.
        fn expected(roll: &RolledOutcome, key: &str) -> f64 {
            roll.outcomes()
                .into_iter()
                .find(|(at, _, _)| at == key)
                .map_or(f64::NAN, |(_, _, expected)| expected)
        }

        fn group<'a>(report: &'a CardStatsReport, card: &str, key: &str) -> &'a RollTally {
            let row = report.choices.iter().find(|row| row.card == card).unwrap();
            row.choices.rolled.get(key).unwrap()
        }

        fn count(radiant: i64, normal: i64) -> FaceCount {
            FaceCount { radiant, normal }
        }

        /// p1 (who wins) played `chaos` twice in the game, normal rolling entry 1 and Radiant rolling 1, 4
        /// and 7; p2 (who loses) played it normal and rolled entry 1.
        fn chaos_game() -> GameRecord {
            let mut p1 = seat(&["chaos"], &[], &[], &["chaos", "chaos"]);
            p1.played_radiant = Some(vec![false, true]);
            p1.played_variants = Some(vec![
                rolling(vec![effect("chaos", &[1], 10)]),
                rolling(vec![effect("chaos", &[1, 4, 7], 10)]),
            ]);
            let mut p2 = seat(&["chaos"], &[], &[], &["chaos"]);
            p2.played_radiant = Some(vec![false]);
            p2.played_variants = Some(vec![rolling(vec![effect("chaos", &[1], 10)])]);
            GameRecord {
                game: game(Winner::P1, GameOverReason::HeroDeath, 9, p1, p2),
                ..record()
            }
        }

        #[test]
        fn r4707001_a_seat_counts_once_per_outcome_per_game_by_face() {
            let report = card_stats(&[chaos_game(), chaos_game()], &live());
            let rolled = group(&report, "chaos", "effect:chaos");
            // Every roll counts in the rolls: per record, p1's two and p2's one, on their faces.
            assert_eq!(rolled.rolls, count(2, 4));
            let one = &rolled.outcomes["1"];
            assert_eq!(one.rolled, count(2, 4));
            // A seat once a game: entry 1 came up for p1 on both faces and for p2 normal, in each record.
            assert_eq!(one.games.radiant, tally(2, 2, 0));
            assert_eq!(one.games.normal, tally(4, 2, 0));
            assert_eq!(one.label.as_deref(), Some("entry 1"));
            // Every entry of the table is expected: one in ten a normal roll, three in ten a Radiant one.
            let two = &rolled.outcomes["2"];
            assert_eq!(two.expected, count(2 * 300_000, 4 * 100_000));
            assert_eq!(
                (two.rolled, two.games, two.label.clone()),
                (count(0, 0), FaceTally::default(), None)
            );
            assert_eq!(rolled.outcomes["4"].games.radiant, tally(2, 2, 0));
            assert_eq!(rolled.outcomes["4"].games.normal, Tally::default());
            // A variant of rolls alone is no choice: the card has no variant row.
            let row = report.choices.iter().find(|row| row.card == "chaos").unwrap();
            assert!(row.choices.variants.is_empty(), "{:?}", row.choices.variants);
            // The totals round-trip and add as they fold.
            let mut totals = StatsTotals::default();
            totals.fold(&chaos_game(), true);
            let mut twice = totals.clone();
            twice.add(&totals);
            let mut folded = StatsTotals::default();
            folded.fold(&chaos_game(), true);
            folded.fold(&chaos_game(), true);
            assert_eq!(
                card_stats_of(&twice, &live()).choices,
                card_stats_of(&folded, &live()).choices
            );
            let json = serde_json::to_string(&rolled).unwrap();
            assert_eq!(&serde_json::from_str::<RollTally>(&json).unwrap(), rolled);
        }

        #[test]
        fn r4707001_expected_shares_uniform_three_of_ten_weighted_and_a_coin_with_lucky() {
            // A uniform table: one in N; a Radiant Call to Chaos's three different of ten: three in ten each.
            assert!(close(expected(&effect("chaos", &[3], 10), "0"), 0.1));
            assert!(close(expected(&effect("chaos", &[1, 4, 7], 10), "9"), 0.3));
            let ten: f64 = effect("chaos", &[3], 10)
                .outcomes()
                .iter()
                .map(|(_, _, x)| x)
                .sum();
            assert!(close(ten, 1.0));
            // A printed chance: Dice of Doom's 67 is 1 in 100, Unreal Estate's 50% half, and the Radiant
            // Dice of Doom's two d80s land on 67 with 1 - (79/80)^2.
            assert!(close(
                expected(&die(100, 0, Some((67, 67)), &[12]), ROLLED_HIT_KEY),
                0.01
            ));
            assert!(close(
                expected(&die(100, 0, Some((67, 67)), &[12]), ROLLED_MISS_KEY),
                0.99
            ));
            assert!(close(
                expected(&die(100, 0, Some((1, 50)), &[51]), ROLLED_HIT_KEY),
                0.5
            ));
            let two_d80 = 1.0 - (79.0_f64 / 80.0).powi(2);
            assert!(close(
                expected(&die(80, 0, Some((67, 67)), &[3, 67]), ROLLED_HIT_KEY),
                two_d80
            ));
            // Lucky rolls again, best kept: a Lucky 1 d100 lands on 67 with 1 - (99/100)^2.
            let lucky_d100 = 1.0 - (99.0_f64 / 100.0).powi(2);
            assert!(close(
                expected(&die(100, 1, Some((67, 67)), &[67]), ROLLED_HIT_KEY),
                lucky_d100
            ));
            // A die its card checks no face of: each face one in its sides per die.
            assert!(close(expected(&die(6, 0, None, &[2, 5]), "3"), 2.0 / 6.0));
            // A fair coin is half; Lucky 1 lands heads if either flip does, three in four.
            assert!(close(expected(&coin(1, 1, 0), "1/1"), 0.5));
            assert!(close(expected(&coin(1, 1, 1), "1/1"), 0.75));
            assert!(close(expected(&coin(1, 0, 1), "0/1"), 0.25));
            // Six fair coins landing three heads: 20 of 64.
            assert!(close(expected(&coin(6, 3, 0), "3/6"), 20.0 / 64.0));
            let labels: Vec<Option<String>> = coin(1, 1, 0)
                .outcomes()
                .into_iter()
                .map(|(_, label, _)| label)
                .collect();
            assert_eq!(labels, [Some("Tails".to_string()), Some("Heads".to_string())]);
            assert_eq!(coin(6, 3, 0).outcomes()[3].1.as_deref(), Some("3 of 6 heads"));
            // What each came up with.
            assert_eq!(coin(6, 3, 0).came_up(), ["3/6"]);
            assert_eq!(die(80, 0, Some((67, 67)), &[3, 67]).came_up(), [ROLLED_HIT_KEY]);
            assert_eq!(die(100, 0, Some((67, 67)), &[3]).came_up(), [ROLLED_MISS_KEY]);
            assert_eq!(die(6, 0, None, &[2, 5]).came_up(), ["2", "5"]);
            assert_eq!(effect("chaos", &[1, 4, 7], 10).came_up(), ["1", "4", "7"]);
            // Kept in the totals in millionths, so the share's expectation reads back exact.
            let mut seat_p1 = seat(&["gary"], &[], &[], &["gary"]);
            seat_p1.played_radiant = Some(vec![false]);
            seat_p1.played_variants = Some(vec![rolling(vec![coin(6, 3, 0)])]);
            let record = GameRecord {
                game: game(
                    Winner::P1,
                    GameOverReason::HeroDeath,
                    9,
                    seat_p1,
                    seat(&[], &[], &[], &[]),
                ),
                ..record()
            };
            let report = card_stats(&[record], &live());
            let gary = group(&report, "gary", "coin:gary");
            assert_eq!(gary.outcomes["3/6"].expected, count(0, 312_500));
            assert_eq!(gary.outcomes["0/6"].expected, count(0, 15_625));
            let choices = &report
                .choices
                .iter()
                .find(|row| row.card == "gary")
                .unwrap()
                .choices;
            let rows = rolled_figures(choices, StatsFace::All, &StatsField::PRIOR);
            let three = rows.iter().find(|row| row.key == "3/6").unwrap();
            assert_eq!(
                (three.share, three.expected, three.kind, three.table.as_str()),
                (1.0, 0.313, RolledKind::Coin, "gary")
            );
            // Every outcome its rolls were expected to come up with has a row, those that never did at 0.
            assert_eq!(rows.len(), 7);
            assert!(
                rows.iter()
                    .filter(|row| row.key != "3/6")
                    .all(|row| row.share == 0.0 && row.games == 0)
            );
        }

        #[test]
        fn r4707001_rolled_figures_read_each_outcome_against_its_siblings() {
            let won = |games: i32, rate: f64| tally(games, (f64::from(games) * rate).round() as i32, 0);
            let outcome = |games: Tally, rolled: i64, expected: i64, label: Option<&str>| RolledTally {
                games: FaceTally {
                    radiant: Tally::default(),
                    normal: games,
                },
                rolled: count(0, rolled),
                expected: count(0, expected),
                label: label.map(str::to_string),
            };
            let scale = ROLL_EXPECTED_SCALE;
            let choices = CardChoices {
                rolled: IndexMap::from([
                    (
                        "die:doom".to_string(),
                        RollTally {
                            rolls: count(0, 300),
                            outcomes: IndexMap::from([
                                (
                                    "miss".to_string(),
                                    outcome(won(200, 0.4), 290, 297 * scale, Some("Misses 67")),
                                ),
                                (
                                    "hit".to_string(),
                                    outcome(won(10, 0.9), 10, 3 * scale, Some("Lands on 67")),
                                ),
                            ]),
                        },
                    ),
                    (
                        "effect:chaos".to_string(),
                        RollTally {
                            rolls: count(0, 200),
                            outcomes: IndexMap::from([
                                (
                                    "0".to_string(),
                                    outcome(won(100, 0.6), 100, 100 * scale, Some("heal")),
                                ),
                                (
                                    "1".to_string(),
                                    outcome(won(100, 0.4), 100, 100 * scale, Some("draw")),
                                ),
                                // Expected and never rolled, and no words: no row.
                                ("2".to_string(), outcome(Tally::default(), 0, 100 * scale, None)),
                            ]),
                        },
                    ),
                ]),
                ..CardChoices::default()
            };
            let field = rolled_field([&choices], StatsFace::All, 20);
            assert_eq!(field.cards, 0);
            let rows = rolled_figures(&choices, StatsFace::All, &field);
            let keys: Vec<(&str, &str)> = rows
                .iter()
                .map(|row| (row.table.as_str(), row.key.as_str()))
                .collect();
            // Best adjusted first, each against its own group's siblings; a 67 below the floor leaves its miss
            // nothing to read against, so both follow every row with a rate, by games.
            assert_eq!(
                keys,
                [("chaos", "0"), ("chaos", "1"), ("doom", "miss"), ("doom", "hit")]
            );
            assert!(
                rows[1].adjusted.unwrap().0 < ADJUSTED_WIN_RATE_CENTER,
                "{:?}",
                rows[1]
            );
            assert_eq!((rows[2].adjusted, rows[2].has_enough_games), (None, true));
            let heal = &rows[0];
            assert!(heal.adjusted.unwrap().0 > ADJUSTED_WIN_RATE_CENTER, "{heal:?}");
            assert_eq!(
                (
                    heal.kind,
                    heal.label.as_str(),
                    heal.share,
                    heal.expected,
                    heal.games
                ),
                (RolledKind::Effect, "heal", 0.5, 0.5, 100)
            );
            let hit = &rows[3];
            assert_eq!((hit.share, hit.expected), (0.033, 0.01));
            assert!(!hit.has_enough_games && hit.tier.is_none());
            // The other face has no rolls and no rows.
            assert!(rolled_figures(&choices, StatsFace::Radiant, &field).is_empty());
            assert_eq!(
                rolled_group("effect:core-095"),
                Some((RolledKind::Effect, "core-095"))
            );
            assert_eq!(rolled_group("dice"), None);
        }

        #[test]
        fn r4707001_a_variant_with_rolls_alone_adds_no_variant_row() {
            let mut p1 = seat(&["chaos"], &[], &[], &["chaos"]);
            p1.played_radiant = Some(vec![false]);
            p1.played_variants = Some(vec![Some(PlayVariant {
                x: Some(2),
                rolled: vec![effect("chaos", &[0], 10)],
                ..PlayVariant::default()
            })]);
            let record = GameRecord {
                game: game(
                    Winner::P1,
                    GameOverReason::HeroDeath,
                    9,
                    p1,
                    seat(&[], &[], &[], &[]),
                ),
                ..record()
            };
            let report = card_stats(std::slice::from_ref(&record), &live());
            let row = report.choices.iter().find(|row| row.card == "chaos").unwrap();
            // A play that chose and rolled keeps its choice's row, its label naming no roll.
            assert_eq!(row.choices.variants.keys().collect::<Vec<_>>(), ["X=2"]);
            assert_eq!(row.choices.rolled["effect:chaos"].rolls, count(0, 1));
            // A record without the rolls adds none, and an older total without the key reads as none.
            let mut older = record;
            if let Some(variants) = older.game.seats.p1.played_variants.as_mut() {
                for variant in variants.iter_mut().flatten() {
                    variant.rolled.clear();
                }
            }
            let report = card_stats(&[older], &live());
            assert!(report.choices.iter().all(|row| row.choices.rolled.is_empty()));
            let read: CardChoices = serde_json::from_str(r#"{"variants":{}}"#).unwrap();
            assert!(read.rolled.is_empty());
        }
    }

    #[test]
    fn to_fixed_rounds_as_js_does() {
        // JS breaks a tie towards the larger magnitude, where Rust's formatter goes to even.
        assert_eq!(to_fixed(0.25, 1), "0.3");
        assert_eq!(to_fixed(12.5, 0), "13");
        assert_eq!(to_fixed(99.95, 1), "100.0");
        assert_eq!(to_fixed(-8.2, 1), "-8.2");
        assert_eq!(to_fixed(-0.01, 1), "-0.0");
        assert_eq!(to_fixed(0.0, 1), "0.0");
        assert_eq!(to_fixed(100.0 / 3.0, 1), "33.3");
    }

    // R5387000: a card's totals keep its `CO_PLAYED_KEPT` co-played cards with the most games, so they
    // grow with the cards and not with their pairs.
    mod r5387000_co_played_kept {
        use super::*;

        /// Record `n`: p1's deck is `a`, `hot` and `p<n>`, p2's holds no `a`, and p1 wins.
        fn met(n: usize) -> GameRecord {
            let mut record = record();
            record.id = format!("r{n:04}");
            let partner = format!("p{n:04}");
            record.game.seats.p1 = seat(&["a", "hot", &partner], &[], &[], &[]);
            record.game.seats.p2 = seat(&["z"], &[], &[], &[]);
            record
        }

        fn co_of_a(totals: &StatsTotals) -> &IndexMap<String, CoCount> {
            &totals.cards.values().next().expect("one key")["a"].co
        }

        fn total_with(card: &str, partners: &[(&str, i64, &str)]) -> CardTotal {
            let mut total = CardTotal::new(card);
            for &(other, games, first) in partners {
                let first = FirstMet {
                    record: first.to_string(),
                    seat: 0,
                    index: 0,
                };
                total.co.insert(
                    other.to_string(),
                    CoCount {
                        games,
                        wins: 0,
                        first,
                    },
                );
                total
                    .radiant
                    .get_mut()
                    .co
                    .insert(other.to_string(), DrillCount { games, wins: 0 });
            }
            total
        }

        #[test]
        fn r5387000_a_fold_keeps_the_partners_met_most_and_counts_them_whole() {
            let games = CO_PLAYED_KEPT + 6;
            let mut totals = StatsTotals::default();
            for n in 0..games {
                totals.fold(&met(n), true);
            }
            let co = co_of_a(&totals);
            assert_eq!(co.len(), CO_PLAYED_KEPT);
            // `hot` shared every deck: kept, its count whole.
            let hot = &co["hot"];
            assert_eq!(
                (hot.games, hot.wins),
                (i64::try_from(games).unwrap(), i64::try_from(games).unwrap())
            );
            // The once-met partners tie on one game each: those met first stay, the rest are let go.
            for n in 0..games {
                assert_eq!(
                    co.contains_key(&format!("p{n:04}")),
                    n < CO_PLAYED_KEPT - 1,
                    "p{n:04}"
                );
            }
        }

        #[test]
        fn r5387000_adding_totals_keeps_the_bound_and_each_face_counts_the_kept_alone() {
            let xs: Vec<String> = (0..CO_PLAYED_KEPT).map(|n| format!("x{n:04}")).collect();
            let ys: Vec<String> = (0..CO_PLAYED_KEPT).map(|n| format!("y{n:04}")).collect();
            let mine: Vec<(&str, i64, &str)> = xs.iter().map(|x| (x.as_str(), 2, x.as_str())).collect();
            let mut theirs: Vec<(&str, i64, &str)> = ys.iter().map(|y| (y.as_str(), 1, y.as_str())).collect();
            theirs[0].1 = 5;
            let mut total = total_with("a", &mine);
            total.add(&total_with("a", &theirs));

            assert_eq!(total.co.len(), CO_PLAYED_KEPT);
            // y0000's five games lead; then the x cards' two each, the one met last let go.
            assert_eq!(total.co["y0000"].games, 5);
            assert!(xs[..CO_PLAYED_KEPT - 1].iter().all(|x| total.co.contains_key(x)));
            assert!(!total.co.contains_key(&xs[CO_PLAYED_KEPT - 1]));
            assert!(ys[1..].iter().all(|y| !total.co.contains_key(y)));
            // A face keeps the counts of the kept cards alone.
            let radiant = total.radiant.get().expect("a radiant face");
            assert_eq!(
                radiant.co.keys().collect::<Vec<_>>(),
                total.co.keys().collect::<Vec<_>>()
            );
        }

        #[test]
        fn r5387000_keeping_changes_nothing_at_or_under_the_bound() {
            let names: Vec<String> = (0..CO_PLAYED_KEPT).map(|n| format!("c{n:04}")).collect();
            let partners: Vec<(&str, i64, &str)> =
                names.iter().map(|c| (c.as_str(), 1, c.as_str())).collect();
            let mut total = total_with("a", &partners);
            let before = total.clone();
            total.keep_co();
            assert_eq!(total, before);
        }
    }
}
