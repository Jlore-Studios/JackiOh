//! Card statistics (SPEC §9.11, R376–R378): game records, written by the server and AI dev runs, and the win
//! rates read off them, in one pure computation (SURFACE §4.1).

use std::ops::Index;

use indexmap::{IndexMap, IndexSet};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::catalog::RULE_MADE_DEF_IDS;
use crate::config::{
    ADJUSTED_FIELD_MIN_CARDS, ADJUSTED_FIELD_SPREAD_FLOOR, ADJUSTED_WIN_RATE_CENTER,
    ADJUSTED_WIN_RATE_PRIOR_SPREAD, CO_PLAYED_KEPT, COIN_DEF_ID, NORMAL_TIER_A_FROM, NORMAL_TIER_BAND_HIGH,
    NORMAL_TIER_BAND_LOW, NORMAL_TIER_C_FROM, PERCENT, RADIANT_TIER_A_FROM, RADIANT_TIER_BAND_HIGH,
    RADIANT_TIER_BAND_LOW, RADIANT_TIER_C_FROM, ROLL_BATCH_RELEVANT_PERCENT, ROLL_COIN_SIDES,
    ROLL_EXPECTED_SCALE, STATS_INTERVAL_Z, STATS_SHARE_PRECISION, TIER_A_FROM, TIER_BAND_HIGH, TIER_BAND_LOW,
    TIER_C_FROM, VARIANT_X_GROUP_FROM,
};
use crate::state::EngineError;
use crate::subsystems::{ChaosEffectDef, ChaosGroup};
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

// ---- The record (R376) ----

string_union! {
    /// R376, R378: `live` a server match, `dev` an AI development run.
    pub enum GameSource {
        Live = "live",
        Dev = "dev",
    }
}

/// R376, R378: every record source, in TS's order.
pub const GAME_SOURCES: &[GameSource] = GameSource::ALL;

string_union! {
    /// R257's three modes; Conquest is `bo3` on the wire.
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

/// §2.5's endings as `gameOver` names them (`game_over_reasons_are_exhaustive`).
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
    GameOverReason::PuzzleSubmitted,
    GameOverReason::Valor,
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
    /// The seat's decklist.
    pub deck: Vec<String>,
    /// The hand after mulligans (§2.1), empty if no turn began; dealt cards only (R2089000, R943).
    pub opening: Vec<String>,
    /// Later draws into hand, in order (not one burned or cast on its draw).
    pub drawn: Vec<String>,
    /// Cards played from hand, in order (not a cast, §2.4, R70).
    pub played: Vec<String>,
    /// Each of `played`'s turn (1-indexed).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub played_turns: Option<Vec<i32>>,
    /// R1147000: whether each of `played` was Radiant as played.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub played_radiant: Option<Vec<bool>>,
    /// R5054000: dealt cards ever held Radiant, once each in first-held order; absent if older.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub held_radiant: Option<Vec<String>>,
    /// R4672000: each play's choice (`None` if not offered); absent if none had one, or older.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub played_variants: Option<Vec<Option<PlayVariant>>>,
    /// R1256000: draws from an empty library.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub fatigue_draws: Option<i32>,
    /// R1256000: those draws' nominal pre-Armor hits (their `amount`s added).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub fatigue_damage: Option<i32>,
    /// R1256000: Traps set face-down from hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub traps_set: Option<i32>,
    /// R1256000: its Traps that fired, by anyone's effect.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub traps_fired: Option<i32>,
    /// R1256000: position switches by its units.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub position_switches: Option<i32>,
    /// R1256000: its cards an effect made Radiant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub radiant_upgrades: Option<i32>,
    /// R2089000: its Created copies used (played, cast or put onto a field) by either seat, at first use.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub created_used: Option<Vec<CreatedUse>>,
    /// R2089000: its Created copies never used: `created_used`'s baseline.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub created_unused: Option<Vec<String>>,
    /// R4672001: each of `created_unused`'s maker, `None` for a rule's (The Coin); absent if all are `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub created_unused_sources: Option<Vec<Option<MadeBy>>>,
    /// R2089000: hand plays of Created cards, whoever made them; the quests count these and `played` (§14.9).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub created_played: Option<Vec<CreatedUse>>,
    /// R4279000: dealt cards an effect cast (§2.4, §6.3) or summoned (M #87) from deck or hand, as played.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub cast_or_summoned: Option<Vec<CreatedUse>>,
    /// R3335001: Starship Pieces fused into its Starships (§6.1), each fusion once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub starship_pieces_fused: Option<i32>,
    /// R3335001: Starships it launched (§6.3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub starships_launched: Option<i32>,
    /// R4672002: each Discover-like choice its cards asked, in order: offered and picked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub picks: Option<Vec<CardPick>>,
    /// R4552000: a row per turn it took, read at its start; not in TS.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub swing_turns: Option<Vec<SwingTurn>>,
    /// R7769024 (VG #98 ICE): the card packs it opened in game, as its final state holds them, which the server
    /// grants after a ranked win (R7769025); not in TS.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub opened_packs: Option<Vec<crate::card_pack::OpenedPack>>,
}

/// R2089000: a Created card's use (id, turn §2.5, Radiant then R1147000), or R4279000's effect cast or
/// summon.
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
    /// R4672000: the choice made, if the card offered one and the listing seat played it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub variant: Option<PlayVariant>,
    /// R4672001: its maker, on a `createdUsed` entry; absent for a rule's (The Coin) and on the other lists.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub source: Option<MadeBy>,
}

/// R4672000: options in definition order, X paid (R65, R348), Embiggened (§6); each absent if not offered.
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
    /// R9123000: whether it was played onto the opponent's side; absent for a card played on its own side alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub other_side: Option<bool>,
    /// R4707000: its table, coin or die rolls in order (Recursion casts' too, R28); unchosen, so unlabelled.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<RolledOutcome>>", optional))]
    pub rolled: Vec<RolledOutcome>,
    /// R9123000: each use of its Activate abilities while in play, in order; empty for a card with one never
    /// used, absent for a card with none. No part of the label.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub activated: Option<Vec<AbilityUse>>,
}

/// R9123000: one use of an Activate ability (`ActivationDecl.id`) and the options chosen for it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct AbilityUse {
    pub ability: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<String>>", optional))]
    pub modes: Vec<String>,
}

/// R9123001: between an ability and its options in an activation's key; no ability id holds it.
pub const ACTIVATED_OPTIONS_JOIN: &str = ":";

/// R9123001: the key of the seats that played the card and used none of its abilities; no ability id is it.
pub const ACTIVATED_NEVER_KEY: &str = "never";
pub const ACTIVATED_NEVER_LABEL: &str = "Never activated";

impl AbilityUse {
    /// R9123001: the key a use is totalled under: the ability, then its options.
    pub fn key(&self) -> String {
        if self.modes.is_empty() {
            return self.ability.clone();
        }
        format!(
            "{}{ACTIVATED_OPTIONS_JOIN}{}",
            self.ability,
            self.modes.join(VARIANT_MODE_JOIN)
        )
    }
}

string_union! {
    /// R5694001: a trait the Traits filter picks (`PublicCardStat.traits`), in its order.
    pub enum CardTrait {
        XCost = "xCost",
        Embiggen = "embiggen",
        ChooseOne = "chooseOne",
        CallToChaos = "callToChaos",
        DiceAndCoins = "diceAndCoins",
        MultipleOutcomes = "multipleOutcomes",
        OneOutcome = "oneOutcome",
        Choices = "choices",
        Outputs = "outputs",
        Outcomes = "outcomes",
    }
}

/// R5694001: the traits a card's definition holds, Multiple outcomes or One outcome among them.
pub fn card_traits(def: &crate::CardDef) -> Vec<CardTrait> {
    use crate::catalog::{
        casts_call_to_chaos, has_several_outcomes, is_choose_one_card, is_embiggen_card, is_x_cost_card,
        rolls_dice_or_coins,
    };
    let held = [
        (CardTrait::XCost, is_x_cost_card(def)),
        (CardTrait::Embiggen, is_embiggen_card(def)),
        (CardTrait::ChooseOne, is_choose_one_card(def)),
        (CardTrait::CallToChaos, casts_call_to_chaos(def)),
        (CardTrait::DiceAndCoins, rolls_dice_or_coins(def)),
    ];
    let several = if has_several_outcomes(def) {
        CardTrait::MultipleOutcomes
    } else {
        CardTrait::OneOutcome
    };
    held.into_iter()
        .filter_map(|(kept, holds)| holds.then_some(kept))
        .chain([several])
        .collect()
}

string_union! {
    /// R4707001: a rolled outcome's kind (`PublicRolledGroup.kind`), Extended stats' headings in order.
    pub enum RolledKind {
        Effect = "effect",
        Coin = "coin",
        Die = "die",
        Crit = "crit",
        Chance = "chance",
    }
}

/// R4707000: a die's outcome keys, on a face its card checks for (`RollHit`) or not.
pub const ROLLED_HIT_KEY: &str = "hit";
pub const ROLLED_MISS_KEY: &str = "miss";
/// R8850000: its miss is `ROLLED_MISS_KEY`.
pub const ROLLED_CRIT_KEY: &str = "crit";

/// R4707000: a play's roll, keyed by its outcome in a fixed list so a rewording splits no row; `card` owns
/// the table, coins or dice (a Recursion cast's edition). `effect`: rolled entries' places in an `of` table
/// (R423); `coin`: `heads` of `coins` at `lucky` (R1440); `die`: kept faces and the faces its card checks.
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
    /// R8850000: all a play's crit rolls; `expected` crits in `ROLL_EXPECTED_SCALE`ths.
    Crit {
        card: String,
        rolls: i32,
        crits: i32,
        expected: i64,
    },
    /// R8856000: a script's own roll, its odds as rolled; `roll` names it when the card makes several.
    Chance {
        card: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        roll: Option<String>,
        landed: String,
        outcomes: Vec<super::ChanceOutcome>,
    },
}

/// R4707001: the chance that any of 1 + `lucky` rolls at `chance` lands, best kept (§6.1 Lucky, R1440).
pub(crate) fn lucky_chance(chance: f64, lucky: i32) -> f64 {
    let chance = chance.clamp(0.0, 1.0);
    // R5236020: below 0 all 1 + |X| rolls must land there (the worst is kept).
    if lucky < 0 {
        return chance.powi(lucky.saturating_neg().saturating_add(1));
    }
    1.0 - (1.0 - chance).powi(lucky + 1)
}

/// R8850002: the chance a d`sides` keeps `face`: its highest of 1 + `lucky` rolls, below 0 its lowest.
fn kept_face_chance(face: i32, sides: i32, lucky: i32) -> f64 {
    if sides <= 0 {
        return 0.0;
    }
    let under = |face: i32| f64::from(face) / f64::from(sides);
    if lucky < 0 {
        return lucky_chance(under(sides - face + 1), lucky) - lucky_chance(under(sides - face), lucky);
    }
    under(face).powi(lucky + 1) - under(face - 1).powi(lucky + 1)
}

/// R4707001: the chance of exactly `k` of `n` tries landing, each at `p`.
fn binomial(n: i32, k: i32, p: f64) -> f64 {
    let mut ways = 1.0;
    for i in 0..k {
        ways = ways * f64::from(n - i) / f64::from(i + 1);
    }
    ways * p.powi(k) * (1.0 - p).powi(n - k)
}

impl RolledOutcome {
    /// The card owning the roll.
    pub fn card(&self) -> &str {
        match self {
            RolledOutcome::Effect { card, .. }
            | RolledOutcome::Coin { card, .. }
            | RolledOutcome::Die { card, .. }
            | RolledOutcome::Crit { card, .. }
            | RolledOutcome::Chance { card, .. } => card,
        }
    }

    pub fn kind(&self) -> RolledKind {
        match self {
            RolledOutcome::Effect { .. } => RolledKind::Effect,
            RolledOutcome::Coin { .. } => RolledKind::Coin,
            RolledOutcome::Die { .. } => RolledKind::Die,
            RolledOutcome::Crit { .. } => RolledKind::Crit,
            RolledOutcome::Chance { .. } => RolledKind::Chance,
        }
    }

    /// R4707001: how many of its group's rolls it is.
    pub fn rolls(&self) -> i64 {
        match self {
            RolledOutcome::Crit { rolls, .. } => i64::from(*rolls),
            _ => 1,
        }
    }

    /// R4707001: the group its outcomes are compared in, `<kind>:<card>` (`rolled_group`), and `#<roll>` for one
    /// of a card's several chances (R8856000).
    pub fn group_key(&self) -> String {
        let group = format!("{}{ROLLED_GROUP_JOIN}{}", self.kind().as_str(), self.card());
        match self {
            RolledOutcome::Chance { roll: Some(roll), .. } => format!("{group}{ROLLED_ROLL_JOIN}{roll}"),
            _ => group,
        }
    }

    /// R8856000: a chance's row key, its roll's name first, so a card's several rolls share none.
    fn chance_key(roll: Option<&String>, key: &str) -> String {
        roll.map_or_else(|| key.to_string(), |roll| format!("{roll}-{key}"))
    }

    pub fn came_up(&self) -> Vec<String> {
        self.landed().into_iter().map(|(key, _)| key).collect()
    }

    /// R4707001: its keys and how often each came up: entry places; `<heads>/<coins>`; whether any die hit,
    /// else each die's face; crits and misses.
    pub fn landed(&self) -> Vec<(String, i64)> {
        let once = |key: String| (key, 1);
        match self {
            RolledOutcome::Effect { picked, .. } => {
                picked.iter().map(|place| once(place.to_string())).collect()
            }
            RolledOutcome::Coin { coins, heads, .. } => vec![once(format!("{heads}/{coins}"))],
            RolledOutcome::Die {
                hit: Some(hit), kept, ..
            } => {
                let landed = kept.iter().any(|face| hit.holds(*face));
                vec![once(
                    if landed { ROLLED_HIT_KEY } else { ROLLED_MISS_KEY }.to_string(),
                )]
            }
            RolledOutcome::Die { hit: None, kept, .. } => {
                kept.iter().map(|face| once(face.to_string())).collect()
            }
            RolledOutcome::Crit { rolls, crits, .. } => [
                (ROLLED_CRIT_KEY, i64::from(*crits)),
                (ROLLED_MISS_KEY, i64::from(*rolls - *crits)),
            ]
            .into_iter()
            .filter(|(_, times)| *times > 0)
            .map(|(key, times)| (key.to_string(), times))
            .collect(),
            RolledOutcome::Chance { roll, landed, .. } => {
                vec![once(Self::chance_key(roll.as_ref(), landed))]
            }
        }
    }

    /// R4707001: every possible outcome, `(key, label if known, times expected)`, at its odds (R423).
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
                let dice = crate::capped_i32(kept.len());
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
                lucky,
                hit: None,
                kept,
                ..
            } => (1..=*sides)
                .map(|face| {
                    let each = kept.len() as f64 * kept_face_chance(face, *sides, *lucky);
                    (face.to_string(), Some(face.to_string()), each)
                })
                .collect(),
            RolledOutcome::Crit { rolls, expected, .. } => {
                let crits = *expected as f64 / ROLL_EXPECTED_SCALE as f64;
                vec![
                    (
                        ROLLED_CRIT_KEY.to_string(),
                        Some(ROLLED_CRIT_LABEL.to_string()),
                        crits,
                    ),
                    (
                        ROLLED_MISS_KEY.to_string(),
                        Some(ROLLED_NO_CRIT_LABEL.to_string()),
                        f64::from(*rolls) - crits,
                    ),
                ]
            }
            RolledOutcome::Chance { roll, outcomes, .. } => outcomes
                .iter()
                .map(|outcome| {
                    (
                        Self::chance_key(roll.as_ref(), &outcome.key),
                        Some(outcome.label.clone()),
                        f64::from(outcome.odds) / ROLL_EXPECTED_SCALE as f64,
                    )
                })
                .collect(),
        }
    }
}

/// R4707001: the join of a rolled group key's kind and card.
pub const ROLLED_GROUP_JOIN: &str = ":";
/// R8856000: the join of its card and the name of one of its several rolls.
pub const ROLLED_ROLL_JOIN: &str = "#";

/// R4707001: one coin's two outcomes' words.
pub const ROLLED_HEADS_LABEL: &str = "Heads";
pub const ROLLED_TAILS_LABEL: &str = "Tails";

pub const ROLLED_CRIT_LABEL: &str = "Crit";
pub const ROLLED_NO_CRIT_LABEL: &str = "No crit";

/// R4707001: a rolled group key's kind and card.
pub fn rolled_group(key: &str) -> Option<(RolledKind, &str)> {
    let (kind, card) = key.split_once(ROLLED_GROUP_JOIN)?;
    let kind = RolledKind::ALL.iter().find(|known| known.as_str() == kind)?;
    let card = card.split_once(ROLLED_ROLL_JOIN).map_or(card, |(card, _)| card);
    Some((*kind, card))
}

/// R4672003: the join of a variant label's options.
pub const VARIANT_MODE_JOIN: &str = " + ";

/// R4672003: the join of a variant label's parts.
pub const VARIANT_PART_JOIN: &str = ", ";

/// R4672003: a variant label's X part's start, `X=<x>`.
pub const VARIANT_X_PREFIX: &str = "X=";

/// R4672003: a variant label's Embiggen part.
pub const VARIANT_EMBIGGENED: &str = "Embiggened";
pub const VARIANT_NOT_EMBIGGENED: &str = "Not Embiggened";

/// R9123000: a variant label's side part.
pub const VARIANT_YOUR_SIDE: &str = "Your side";
pub const VARIANT_OTHER_SIDE: &str = "Enemy side";

impl PlayVariant {
    /// R4672003: the key a variant is totalled and printed under: options, `X=<x>`, Embiggened, side (R9123000).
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
        if let Some(other_side) = self.other_side {
            parts.push(
                if other_side {
                    VARIANT_OTHER_SIDE
                } else {
                    VARIANT_YOUR_SIDE
                }
                .to_string(),
            );
        }
        parts.join(VARIANT_PART_JOIN)
    }
}

/// R4672001: a Created card's maker, and whether it ran its Radiant face.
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

/// R4672002: one Discover-like choice: the asking card, the ids offered in order, those picked.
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

/// R376: a finished game, read off its replay by `summarize_game`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct GameSummary {
    /// The seat that went first (§2.1: Player 1).
    pub first: PlayerId,
    pub winner: Winner,
    pub reason: GameOverReason,
    /// The player-turn counter at the end (§2.5).
    pub turns: i32,
    pub seats: PerPlayer<SeatSummary>,
}

/// R378: a development record id's start, never a live one's (a match id).
pub const DEV_RECORD_ID_PREFIX: &str = "dev:";

/// R1284000: `stats --force <id>` files under series `dev-force-<id>`, which `stats-import` never reads.
pub const FORCED_SERIES_PREFIX: &str = "dev-force-";

/// R1284000: a dev record's forced series, else `None`; the patch is unchecked, so a typo cannot hide one.
pub fn forced_series(record: &GameRecord) -> Option<&str> {
    let rest = record.id.strip_prefix(DEV_RECORD_ID_PREFIX)?;
    let (_, after_patch) = rest.split_once(':')?;
    let (series, _) = after_patch.rsplit_once(':')?;
    series.starts_with(FORCED_SERIES_PREFIX).then_some(series)
}

/// R376: one game, filed by source, mode and pilots.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct GameRecord {
    /// Unique: a live game's match id, a development one's `dev:<patch>:<series>:<n>`.
    pub id: String,
    pub source: GameSource,
    pub mode: GameMode,
    /// R388's card version: the newest patch of the build that played it.
    pub patch: String,
    pub pilots: PerPlayer<Pilot>,
    pub game: GameSummary,
    /// R1367000: the build that played it; absent from older records.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub build: Option<RecordBuild>,
    /// R6370000: the format an All Random game was dealt in (§9.9), whose sets its random pools prefer;
    /// absent, every shipped set (R380), and in every older record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub format: Option<crate::wire::Format>,
}

/// R1367000: a game's build, so an AI change splits out of a patch's figures without splitting the patch.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct RecordBuild {
    /// The git commit the playing server or tool was built from.
    pub commit: String,
    /// Its AI generation (`crates/ai/generation.json`), when the AI played a seat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub ai_generation: Option<i32>,
}

impl RecordBuild {
    /// R1367000: a build of `commit`, with `generation` if the AI is among `pilots`; `None` without a commit.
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

// ---- Which records a query reads (R377, R378) ----

string_union! {
    /// R378: live unless a development run is named; `all` is both.
    pub enum SourceFilter {
        Live = "live",
        Dev = "dev",
        All = "all",
    }
}

/// R378: every source filter, in TS's order.
pub const SOURCE_FILTERS: &[SourceFilter] = SourceFilter::ALL;

string_union! {
    /// R377: the seats a query counts; `unified` is human and AI combined.
    pub enum PilotFilter {
        Human = "human",
        Ai = "ai",
        Unified = "unified",
    }
}

/// R377: every pilot filter, in TS's order.
pub const PILOT_FILTERS: &[PilotFilter] = PilotFilter::ALL;

/// A match type, patch and pilot, over live data, development data or both.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct CardStatsFilter {
    pub source: SourceFilter,
    /// One mode, or null for all.
    pub mode: Option<GameMode>,
    /// One patch, or null for all.
    pub patch: Option<String>,
    pub pilot: PilotFilter,
}

/// R378: a query naming nothing: live games of every mode, patch and pilot.
pub const DEFAULT_CARD_STATS_FILTER: CardStatsFilter = CardStatsFilter {
    source: SourceFilter::Live,
    mode: None,
    patch: None,
    pilot: PilotFilter::Unified,
};

/// R377, R2777001: a public figure's modes: all, one of R257's, or Constructed (Best of 1 and Conquest).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ModeFilter {
    #[default]
    All,
    Only(GameMode),
    Constructed,
}

impl ModeFilter {
    /// Its modes as `CardStatsFilter::mode` names them (`None`: every mode).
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

/// The record sources a source filter reads.
pub fn sources_of(source: SourceFilter) -> Vec<GameSource> {
    match source {
        SourceFilter::All => GAME_SOURCES.to_vec(),
        SourceFilter::Live => vec![GameSource::Live],
        SourceFilter::Dev => vec![GameSource::Dev],
    }
}

/// Whether the filter reads a record, by source, mode and patch; pilots are per seat.
pub fn record_matches(record: &GameRecord, filter: &CardStatsFilter) -> bool {
    sources_of(filter.source).contains(&record.source)
        && filter.mode.is_none_or(|mode| record.mode == mode)
        && filter.patch.as_ref().is_none_or(|patch| record.patch == *patch)
}

// ---- The breakdowns (R377) ----

/// One breakdown of one card: a game is one deck in one game (a mirror counts twice), a draw a game not won.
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
    /// No games counted.
    pub fn is_empty(&self) -> bool {
        self.games == 0
    }
}

string_union! {
    /// R377's breakdowns over the decks holding the card; `drawnNotPlayed` is the played delta's baseline.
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
    /// R5054000: seen and Radiant while seen (records with `held_radiant`); absent while empty, as before.
    #[serde(default, skip_serializing_if = "Tally::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Tally>", optional))]
    pub seen_radiant: Tally,
    /// R5054000: seen, never Radiant, from the same records.
    #[serde(default, skip_serializing_if = "Tally::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Tally>", optional))]
    pub seen_normal: Tally,
    /// R2089000: a seat made and used a Created copy; like the three below, absent while empty, as before.
    #[serde(default, skip_serializing_if = "Tally::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Tally>", optional))]
    pub created_played: Tally,
    /// R2089000: a seat made Created copies and used none.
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
    /// R4552001: holders' turns played, acting and facing (Swing, Decisiveness); unsent, absent while empty.
    #[serde(default, skip_serializing_if = "Sparse::is_empty")]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub swing: Sparse<SwingTally>,
    /// R4552002: the same for its Created copies, read apart (`CreatedStats::of`).
    #[serde(default, skip_serializing_if = "Sparse::is_empty")]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub created_swing: Sparse<SwingTally>,
    /// R4672003: its variants and what its copies made and offered; absent while empty, as before; unsent.
    #[serde(default, skip_serializing_if = "Sparse::is_empty")]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub choices: Sparse<CardChoices>,
}

/// R4672003: a tally split by face: Radiant at that play (or when it made the card), or not.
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

/// R4672003: a card a Discover-like choice offered: seat-games offered and picked in, by the asker's face.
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

/// R4707001: a rolled group's outcome: seats that rolled it (once a game), times it came up and was expected
/// to (in `ROLL_EXPECTED_SCALE`ths), the newest roll's words.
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

/// R4707001: a `RolledOutcome::group_key` group: rolls by face, outcomes by `RolledOutcome::came_up` key.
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

/// R9123001: one use of a card's Activate (`AbilityUse::key`): the seats that made it, once a game, and how
/// often, by the face the card was played on.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct ActivatedTally {
    #[serde(default, skip_serializing_if = "FaceTally::is_empty")]
    pub games: FaceTally,
    #[serde(default, skip_serializing_if = "FaceCount::is_empty")]
    pub uses: FaceCount,
}

impl ActivatedTally {
    pub fn add(&mut self, other: &ActivatedTally) {
        self.games.add(&other.games);
        self.uses.add(&other.uses);
    }
}

/// R4672003: one card's choices, a seat once a game: by variant (`PlayVariant::label`), and by card its
/// copies made, offered and picked. R4707001: its rolls, by group. R9123001: its Activates' uses, by key.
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
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub activated: IndexMap<String, ActivatedTally>,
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
        for (key, tally) in &other.activated {
            self.activated.entry(key.clone()).or_default().add(tally);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.variants.is_empty()
            && self.outputs.is_empty()
            && self.offers.is_empty()
            && self.rolled.is_empty()
            && self.activated.is_empty()
    }

    /// Sorts each list by key, so totals read back alike however folded or stored (Postgres reorders jsonb).
    pub fn sort(&mut self) {
        self.variants.sort_keys();
        self.outputs.sort_keys();
        self.offers.sort_keys();
        self.rolled.sort_keys();
        self.activated.sort_keys();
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

/// R2089000: a Created card's figures over its makers once a game, by face at first use (R1147000).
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

    /// Seats that made a copy, used or not.
    pub fn games(&self) -> i32 {
        self.created_played.games + self.created_not_played.games
    }

    /// R3070000, R4082000: those seats' games, for its win rate, adjusted win rate and tier.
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
    /// Records read with a counted seat.
    pub games: i32,
    /// Seats counted: the decks every card's figures come from.
    pub decks: i32,
    /// Each card a counted deck held, by catalog id.
    pub cards: Vec<CardStats>,
    /// R2089000: each card a counted seat made a Created copy of, apart from `cards`; absent if older.
    #[serde(default)]
    pub created: Vec<CreatedStats>,
    /// R4672003: cards a counted seat played with a variant or whose copies made or offered one; CLI-only.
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

/// R1843004: the ladder's `game_over::seat_outcome`: a fled game is the fleer's win, the other's draw.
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

/// R377: card breakdowns; R2089000: `created` by maker; R1044000: off folded totals so the server agrees.
pub fn card_stats(records: &[GameRecord], filter: &CardStatsFilter) -> CardStatsReport {
    let mut totals = StatsTotals::default();
    for record in records.iter().filter(|record| record_matches(record, filter)) {
        totals.fold(record, false);
    }
    card_stats_of(&totals, filter)
}

// ---- The totals: the records folded (R1044000) ----

/// R1044000: a drill-down turn's or co-played card's games and wins: a deck in a game, a draw not a win.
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

/// R1044000: where two cards first met: record, seat (0 p1, 1 p2), the other's place in the seat's distinct
/// cards; ties keep the earliest, ids by bytes as the store sorts (`collate "C"`).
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

/// R1044000: a card's games and wins beside one other in its deck, and where they first met.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct CoCount {
    pub games: i64,
    pub wins: i64,
    pub first: FirstMet,
}

/// R4673001: a face's drills, by turn and co-played card, of seats that played it on that face (R1147000);
/// first meetings stay in `CardTotal::co`; none in totals before R4673001.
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

/// R1044000: a card's totals: R377's breakdowns and drills, by face too (R4673001).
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

    /// R4673001: a face's drills (`empty` if none); `None` for All, whose drills are `turns` and `co`.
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

    /// R5387000: keeps the `CO_PLAYED_KEPT` co-played cards with most games (ties by first meeting),
    /// bounding a card's totals; one let go, met again, counts afresh.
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

/// R1044000: a card total's seats: one patch, source, mode and seat pilot.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
pub struct TotalsKey {
    pub patch: String,
    pub source: GameSource,
    pub mode: GameMode,
    pub pilot: Pilot,
}

/// R1044000: records by patch, source, mode and both pilots (p1's, then p2's), which any pilot filter reads.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
pub struct RecordsKey {
    pub patch: String,
    pub source: GameSource,
    pub mode: GameMode,
    pub pilots: (Pilot, Pilot),
}

/// R1044000: where a decklist was first seen, records in id order: record and seat.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct FirstSeen {
    pub record: String,
    pub seat: u8,
}

/// R1044000 (R1454, R750000): a patch's distinct live Bo1 decklist: as first held, sorted ids, games, wins.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct ListTotal {
    pub deck: Vec<String>,
    pub key: Vec<String>,
    pub games: i64,
    pub wins: i64,
    pub first: FirstSeen,
}

impl ListTotal {
    /// Adds `other`'s games and wins; the list keeps the first-seen order.
    pub fn add(&mut self, other: &ListTotal) {
        self.games += other.games;
        self.wins += other.wins;
        if other.first < self.first {
            self.deck = other.deck.clone();
            self.first = other.first.clone();
        }
    }
}

/// R1994000: a key's whole games (R1256000's counts too), kept apart so R1044001's purge spares them.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct GameTotal {
    pub games: i64,
    /// Games nobody won.
    pub draws: i64,
    /// Games won by the seat going first.
    pub first_wins: i64,
    /// Games per ending (absent if none).
    pub reasons: IndexMap<GameOverReason, i64>,
    /// Games per turn counter at the end (§2.5).
    pub turns: IndexMap<i32, i64>,
    /// Games carrying all six R1256000 counts on both seats; the sums below cover these alone.
    pub counted: i64,
    /// Counted games with a draw from an empty library.
    pub fatigue_games: i64,
    pub fatigue_damage: i64,
    pub traps_set: i64,
    pub traps_fired: i64,
    pub position_switches: i64,
    pub radiant_upgrades: i64,
    /// R4552001: the turns of games with turn rows per bucket (`swing_bucket`): turns, `Σq`, `Σq²`.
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

/// R1256000: a game's counts, `None` if either seat lacks one (an older record).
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
    /// R1994000: adds a game; the win is the named seat's (R1843004: a fled game is the fleer's).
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

    /// R1994000: adds `other`'s games, per ending and per turn.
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

/// R1044000: records folded into counts; adding commutes and associates, so any order or split agrees.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StatsTotals {
    /// Records by patch, source, mode and both seats' pilots.
    pub records: IndexMap<RecordsKey, i64>,
    /// Each key's cards, by catalog id.
    pub cards: IndexMap<TotalsKey, IndexMap<String, CardTotal>>,
    /// Each patch's live Best-of-1 human decklists, by their sorted ids joined with commas.
    pub lists: IndexMap<String, IndexMap<String, ListTotal>>,
    /// R1994000: whole games per records key; an older fold counts only in `records`.
    pub game_totals: IndexMap<RecordsKey, GameTotal>,
}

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

/// R4672003, R4707001: a seat's game choices, once each by face: variants, outputs, offers, picks, rolls;
/// R9123001: every Activate use, and the plays whose abilities went unused.
#[derive(Default)]
struct SeatChoices<'a> {
    variants: IndexSet<(&'a str, String, bool)>,
    outputs: IndexSet<(&'a str, &'a str, bool)>,
    offered: IndexSet<(&'a str, &'a str, bool)>,
    picked: IndexSet<(&'a str, &'a str, bool)>,
    rolls: Vec<(&'a str, &'a RolledOutcome, bool)>,
    rolled: IndexSet<(&'a str, String, String, bool)>,
    uses: Vec<(&'a str, String, bool)>,
    unused: IndexSet<(&'a str, bool)>,
}

impl<'a> SeatChoices<'a> {
    /// A play's variant label, unless it chose nothing (R4707000: rolls alone), its rolls and its Activates.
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
        if let Some(uses) = &variant.activated {
            if uses.is_empty() {
                self.unused.insert((card, radiant));
            }
            self.uses
                .extend(uses.iter().map(|used| (card, used.key(), radiant)));
        }
    }

    /// R9123001: the keys a seat counts in once a game: each it used, or that it used none on any play.
    fn activated(&self) -> IndexSet<(&'a str, &str, bool)> {
        let used = self
            .uses
            .iter()
            .map(|(card, key, radiant)| (*card, key.as_str(), *radiant));
        let on: IndexSet<(&str, bool)> = self
            .uses
            .iter()
            .map(|(card, _, radiant)| (*card, *radiant))
            .collect();
        let never = self
            .unused
            .iter()
            .filter(|play| !on.contains(*play))
            .map(|(card, radiant)| (*card, ACTIVATED_NEVER_KEY, *radiant));
        used.chain(never).collect()
    }

    fn of(summary: &'a SeatSummary) -> SeatChoices<'a> {
        let mut choices = SeatChoices::default();
        // Hand plays' variants, only when every play has one and a face flag.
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
        // Unused cards' makers, only when each has an entry.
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
            && self.uses.is_empty()
            && self.unused.is_empty()
    }
}

/// R4672003: a card's choices in one key's cards, starting its total if absent.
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
    /// R1044000: adds a record, each seat's cards under its pilot's key (R377); `drills` adds turn and
    /// co-played counts, else only `card_stats`'s (R377's breakdowns, decklists). R1994000: whole games
    /// either way.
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
            // R4279000: one an effect cast or summoned counts as played and seen, never as never-drawn.
            let cast_or_summoned = summary.cast_or_summoned.as_deref().unwrap_or_default();
            let played: IndexSet<&str> = summary
                .played
                .iter()
                .map(String::as_str)
                .chain(cast_or_summoned.iter().map(|cast| cast.card.as_str()))
                .collect();
            let first = record.game.first == seat;
            // Each play's turn, only when every play has one.
            let played_turns = summary
                .played_turns
                .as_ref()
                .filter(|turns| turns.len() == summary.played.len());
            // R1147000: cards ever played Radiant (all hand plays flagged); R4279000: casts, summons by face.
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
            // R5054000: cards seen Radiant (records with `held_radiant`): held, cast, summoned or played so.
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
            // R2089000: its Created cards, once each: used (by first-use face) or not; none in older records.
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
                // R4673001: its played face (R1147000); unplayed or flagless, in neither face's drills.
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

                // Each turn it was played on (a cast or summon's included, R4279000) counts the game once.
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
                    let index = crate::capped_u32(index);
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
            // R4672003: played variants and what source cards made and offered, a seat once a game by face.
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
            // R4707001: each play's rolls, and the seats each outcome came up for, once a game by face.
            for (card, roll, radiant) in &choices.rolls {
                let group = choices_of(cards, card)
                    .rolled
                    .entry(roll.group_key())
                    .or_default();
                *group.rolls.face_mut(*radiant) += roll.rolls();
                for (key, label, expected) in roll.outcomes() {
                    let tally = group.outcomes.entry(key).or_default();
                    *tally.expected.face_mut(*radiant) +=
                        (expected * ROLL_EXPECTED_SCALE as f64).round() as i64;
                    if label.is_some() {
                        tally.label = label;
                    }
                }
                for (key, times) in roll.landed() {
                    *group.outcomes.entry(key).or_default().rolled.face_mut(*radiant) += times;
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
            // R9123001: each Activate use, and the seats that made it, once a game by face.
            for (card, key, radiant) in &choices.uses {
                let tally = choices_of(cards, card).activated.entry(key.clone()).or_default();
                *tally.uses.face_mut(*radiant) += 1;
            }
            for (card, key, radiant) in choices.activated() {
                let tally = choices_of(cards, card)
                    .activated
                    .entry(key.to_string())
                    .or_default();
                count(tally.games.face_mut(radiant), outcome);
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

    /// R1044000: totals by sources, mode, patch (`None`: all); drills if asked; R1994000's games; no lists.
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

    /// R1044000 (R1454, R750000): a patch's live Best-of-1 human decklists, in first-held order.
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

fn pilot_counts(filter: PilotFilter, pilot: Pilot) -> bool {
    filter == PilotFilter::Unified || pilot.as_str() == filter.as_str()
}

/// R377, R1044000: `card_stats` over the filtered totals, `created` (R2089000) apart.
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
    // R2089000: Created figures apart from the deck row, which a card no counted deck held lacks.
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
        games: crate::capped_i32(games),
        decks: crate::capped_i32(decks),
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
    /// The cards that shared its deck, most games first (ties by first meeting), at most `top`.
    pub co_played: Vec<(String, DrillCount)>,
}

/// R978000, R1044000: every card's drill-down over the totals whose key `counts`, pairs at their earliest
/// meeting so ties list as the records would; R4673001: or one face's (none before R4673001).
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

/// Wins over games; `None` with no games, so an empty breakdown never reads 0%.
pub fn win_rate(tally: &Tally) -> Option<f64> {
    if tally.games == 0 {
        None
    } else {
        Some(f64::from(tally.wins) / f64::from(tally.games))
    }
}

/// R377: played win rate less drawn-not-played's (0.082 is 8.2 points); `None` if a side has no games.
pub fn played_delta(stats: &CardStats) -> Option<f64> {
    let played = win_rate(&stats.played)?;
    let baseline = win_rate(&stats.drawn_not_played)?;
    Some(played - baseline)
}

/// R2427000: decks holding the card never in hand; never stored.
pub fn not_drawn(stats: &CardStats) -> Tally {
    Tally {
        games: stats.in_deck.games - stats.played.games - stats.drawn_not_played.games,
        wins: stats.in_deck.wins - stats.played.wins - stats.drawn_not_played.wins,
        draws: stats.in_deck.draws - stats.played.draws - stats.drawn_not_played.draws,
    }
}

/// R2427000: `seen`'s win rate less never-drawn's, `None` if a side has none; the server's floor (R654).
pub fn drawn_delta(stats: &CardStats) -> Option<f64> {
    let drawn = win_rate(&seen(stats))?;
    let baseline = win_rate(&not_drawn(stats))?;
    Some(drawn - baseline)
}

/// R2777000: played plus drawn-not-played: R2427000's drawn side, and All Random's only games for the card.
pub fn seen(stats: &CardStats) -> Tally {
    let mut seen = stats.played;
    add_tally(&mut seen, &stats.drawn_not_played);
    seen
}

/// R3950000: played over `seen` games (rule-made, R3070000: used Created over made); `None` if never seen.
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
    /// R4673000: the face a card's figures read, each against its own field: `all` every seat (R2777000,
    /// R3022000), `normal` seats that played it never Radiant (R1147000), `radiant` those that played it
    /// Radiant; a Created card's, its used copies' (R2089000).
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

    /// R4673000: the Normal face's band.
    pub const NORMAL: TierBand = TierBand {
        low: NORMAL_TIER_BAND_LOW,
        high: NORMAL_TIER_BAND_HIGH,
        a_from: NORMAL_TIER_A_FROM,
        c_from: NORMAL_TIER_C_FROM,
    };

    /// R4673000: the Radiant face's band.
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

/// R4673000: a face's seen side: on All `seen`; R5054000: on Normal seats that saw it never Radiant, on
/// Radiant those that did, played or not (a win-more card's plays are not its face).
pub fn face_side(stats: &CardStats, face: StatsFace) -> Tally {
    match face {
        StatsFace::All => seen(stats),
        StatsFace::Normal => stats.seen_normal,
        StatsFace::Radiant => stats.seen_radiant,
    }
}

/// R4673000: a Created card's side: on All seats that made a copy, else those using one on it (R2089000).
pub fn created_face_side(stats: &CreatedStats, face: StatsFace) -> Tally {
    match face {
        StatsFace::All => stats.made(),
        StatsFace::Normal => stats.created_played_normal,
        StatsFace::Radiant => stats.created_played_radiant,
    }
}

/// R3022000: the field of cards a card's adjusted win rate is read against.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StatsField {
    /// Mean drawn delta, read as even. It need not be 0: a deck seeing more of its cards does not split wins
    /// evenly.
    pub center: f64,
    /// τ: the spread (one standard deviation) of real card lifts.
    pub spread: f64,
    /// The cards `center` and `spread` were read from; 0 for `StatsField::PRIOR`.
    pub cards: usize,
    /// R3070000: the average deck's win rate (cards' mean in-deck), for a card short of never-drawn games.
    pub baseline: f64,
    /// R3070000: the page's floor (R2427000, R654): never-drawn games a delta needs (≥1), else `baseline`.
    pub drawn_floor: i32,
}

impl StatsField {
    /// R2777000's field, kept below `ADJUSTED_FIELD_MIN_CARDS`: a 0 drawn delta reads even. R3070000: a card
    /// never undrawn reads against an even game.
    pub const PRIOR: StatsField = StatsField {
        center: 0.0,
        spread: ADJUSTED_WIN_RATE_PRIOR_SPREAD,
        cards: 0,
        baseline: ADJUSTED_WIN_RATE_CENTER,
        drawn_floor: 1,
    };
}

/// R3022000: the field from the cards' drawn deltas by random-effects estimate; below
/// `ADJUSTED_FIELD_MIN_CARDS` cards, `StatsField::PRIOR`'s; shared games (about 1 in 25 a pair) ignored.
/// R3070000: only cards with `drawn_floor` games on both sides give a delta; all count toward `baseline`.
pub fn stats_field<'a>(cards: impl IntoIterator<Item = &'a CardStats>, drawn_floor: i32) -> StatsField {
    face_stats_field(cards, StatsFace::All, drawn_floor)
}

/// R4673000: `stats_field` on a face; the centre absorbs what faces share (play selection, Radiant's
/// upgrade).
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

/// R3022000: `random_effects`'s field of `(lift, noise)` pairs, `PRIOR`'s below `ADJUSTED_FIELD_MIN_CARDS`.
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

/// R3022000: DerSimonian and Laird's `(centre, τ²)` over `(lift, noise)` pairs, τ² at least
/// `ADJUSTED_FIELD_SPREAD_FLOOR²`; needs `ADJUSTED_FIELD_MIN_CARDS` pairs.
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

/// R2777000: the drawn delta's widest sampling variance, at `p = ADJUSTED_WIN_RATE_CENTER`; sides need games.
fn delta_noise(seen: &Tally, never: &Tally) -> f64 {
    let game_variance = ADJUSTED_WIN_RATE_CENTER * (1.0 - ADJUSTED_WIN_RATE_CENTER);
    game_variance * (1.0 / f64::from(seen.games) + 1.0 / f64::from(never.games))
}

/// R2777000, R3022000: the drawn delta (R2427000) shrunk toward the field's centre as far as its games
/// allow (a normal prior's posterior mean); `StatsField::PRIOR` gives R2777000's own figure. R3070000:
/// under `field.drawn_floor` never-drawn games, against the average deck. `None` when never seen.
pub fn adjusted_win_rate(stats: &CardStats, field: &StatsField) -> Option<f64> {
    adjusted_posterior(stats, field).map(|(mean, _)| mean)
}

/// R2895000: the adjusted rate's 95% credible interval from R2777000's posterior; `None` when the rate is.
pub fn adjusted_interval(stats: &CardStats, field: &StatsField) -> Option<(f64, f64)> {
    let (mean, variance) = adjusted_posterior(stats, field)?;
    let half = STATS_INTERVAL_Z * variance.sqrt();
    Some((mean - half, mean + half))
}

/// R2777000, R2895000, R3022000: a card's lift posterior from an even game, `(mean, variance)`; R3070000:
/// under `field.drawn_floor` never-drawn games, `held_posterior` of its seen games.
fn adjusted_posterior(stats: &CardStats, field: &StatsField) -> Option<(f64, f64)> {
    face_posterior(stats, StatsFace::All, field)
}

/// R4673000: `adjusted_posterior` on one face; none under `field.drawn_floor` never-drawn games, as
/// R3070000's average-deck reading would take the play's selection for the face's strength.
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

/// R2777000: `(mean, variance)` from an even game: `seen`'s rate less `never`'s, shrunk about `field.center`.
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

/// R3070000: an always-in-hand card's lift posterior, `(mean, variance)`: `games`' win rate (seats that
/// saw it, or made the Dormant Starship) less `field.baseline`. `None` without games.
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

/// R3070000: `games`' win-rate sampling variance against an every-deck baseline; `games` must have some.
fn held_noise(games: &Tally) -> f64 {
    ADJUSTED_WIN_RATE_CENTER * (1.0 - ADJUSTED_WIN_RATE_CENTER) / f64::from(games.games)
}

/// R3070000: `held_posterior` as shown, `(rate, (low, high))`, R2895000's range at `STATS_INTERVAL_Z`.
pub fn held_adjusted(games: &Tally, field: &StatsField) -> Option<(f64, (f64, f64))> {
    let (mean, variance) = held_posterior(games, field)?;
    let half = STATS_INTERVAL_Z * variance.sqrt();
    Some((mean, (mean - half, mean + half)))
}

/// R4673000: a card's adjusted win rate and 95% range on one face (R2777000, R2895000) in its field; on
/// All, `adjusted_win_rate`'s. `None` without games, or on Normal and Radiant too few never-drawn.
pub fn face_adjusted(stats: &CardStats, face: StatsFace, field: &StatsField) -> Option<(f64, (f64, f64))> {
    let (mean, variance) = face_posterior(stats, face, field)?;
    let half = STATS_INTERVAL_Z * variance.sqrt();
    Some((mean, (mean - half, mean + half)))
}

/// R4673000: Radiant adjusted win rate less Normal, range `± √(h_n² + h_r²)`; above 0, the Radiant face gains
/// more than a typical card's. Shared never-drawn games make it err wide, never narrow.
pub fn radiant_gap(normal: (f64, (f64, f64)), radiant: (f64, (f64, f64))) -> (f64, (f64, f64)) {
    let gap = radiant.0 - normal.0;
    let half = |(_, (low, high)): (f64, (f64, f64))| (high - low) / 2.0;
    let spread = half(normal).hypot(half(radiant));
    (gap, (gap - spread, gap + spread))
}

string_union! {
    /// R4676000: Extended stats' variant kinds (R4672000), in display order: options (a row per set), X paid
    /// (one row from `VARIANT_X_GROUP_FROM` up), Embiggened, and (R9123001) the side played on and what its
    /// Activates were used for.
    pub enum VariantKind {
        Mode = "mode",
        X = "x",
        Embiggen = "embiggen",
        Side = "side",
        Activate = "activate",
    }
}

/// R4676000: the row key of every X from `VARIANT_X_GROUP_FROM` up.
pub const VARIANT_X_GROUP_KEY: &str = "top";

/// R4676000: the keys of the Embiggen rows.
pub const VARIANT_EMBIGGENED_KEY: &str = "embiggened";
pub const VARIANT_NOT_EMBIGGENED_KEY: &str = "notEmbiggened";

/// R9123001: the keys of the side rows.
pub const VARIANT_YOUR_SIDE_KEY: &str = "yourSide";
pub const VARIANT_OTHER_SIDE_KEY: &str = "otherSide";

/// R4676000: a row of a card's choices: kind, key, words, seats by face; a seat with two variants sharing
/// a part counts in both (R4672003).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VariantRow {
    pub kind: VariantKind,
    pub key: String,
    pub label: String,
    pub games: FaceTally,
    /// R9123001: how often an `activate` row's ability was used, for its uses a game.
    pub uses: Option<FaceCount>,
}

impl VariantRow {
    /// R4676000: a `mode` row's options (a "choose two"'s pair split at `VARIANT_MODE_JOIN`), an `activate`
    /// row's (R9123001), else none.
    pub fn options(&self) -> Vec<String> {
        let options = match self.kind {
            VariantKind::Mode => Some(self.key.as_str()),
            VariantKind::Activate => self
                .key
                .split_once(ACTIVATED_OPTIONS_JOIN)
                .map(|(_, options)| options),
            VariantKind::X | VariantKind::Embiggen | VariantKind::Side => None,
        };
        options.map_or_else(Vec::new, |options| {
            options.split(VARIANT_MODE_JOIN).map(str::to_string).collect()
        })
    }

    /// R9123001: an `activate` row's ability id; none for the seats that used none, and for other kinds.
    pub fn ability(&self) -> Option<&str> {
        (self.kind == VariantKind::Activate && !self.is_never_activated()).then(|| {
            self.key
                .split_once(ACTIVATED_OPTIONS_JOIN)
                .map_or(self.key.as_str(), |(ability, _)| ability)
        })
    }

    /// R9123001: the row of the seats that used none of the card's abilities: how the game went for the card,
    /// not a choice, so no row is read against it.
    pub fn is_never_activated(&self) -> bool {
        self.kind == VariantKind::Activate && self.key == ACTIVATED_NEVER_KEY
    }

    /// R9123001: an `activate` row's uses in each game that used it, on `face`.
    pub fn uses_per_game(&self, face: StatsFace) -> Option<f64> {
        let games = self.games.on(face).games;
        self.uses
            .filter(|_| games > 0)
            .map(|uses| round_share(uses.on(face) as f64 / f64::from(games)))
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

/// R4676000: a `PlayVariant::label`'s parts from the end, `(kind, key, label)`: side (R9123001), Embiggen,
/// `X=<x>`, options.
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
    for (word, key) in [
        (VARIANT_YOUR_SIDE, VARIANT_YOUR_SIDE_KEY),
        (VARIANT_OTHER_SIDE, VARIANT_OTHER_SIDE_KEY),
    ] {
        if take(&mut rest, word) {
            parts.push((VariantKind::Side, key.to_string(), word.to_string()));
            break;
        }
    }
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
    if crafted_field_group(rest).is_some() {
        // R9663076: three answers to three questions, a row each.
        parts.extend(
            rest.split(VARIANT_MODE_JOIN)
                .map(|option| (VariantKind::Mode, option.to_string(), option.to_string())),
        );
    } else if !rest.is_empty() {
        parts.push((VariantKind::Mode, rest.to_string(), rest.to_string()));
    }
    parts
}

/// R9663076: which question of VG+ #14's craft a `mode` row answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CraftedFieldGroup {
    Cost,
    Effect,
}

/// R9663076: the question the first of `options` (joined as a label's) answers, when every one of them is a name
/// or an effect of a crafted Field Spell (R9663071), a plain Choose one's options being none.
fn crafted_field_group(options: &str) -> Option<CraftedFieldGroup> {
    let mut groups = options.split(VARIANT_MODE_JOIN).map(|option| {
        if crate::subsystems::field_craft::field_cost_named(option).is_some() {
            Some(CraftedFieldGroup::Cost)
        } else {
            let effect = option.parse::<crate::wire::CraftFieldOption>().ok();
            effect.map(|_| CraftedFieldGroup::Effect)
        }
    });
    let first = groups.next()??;
    groups.all(|group| group.is_some()).then_some(first)
}

/// R4676000: Extended stats' rows: `variant_parts` summed by kind and key, sorted by `VariantKind`, X, key;
/// R9123001: then the Activates' uses, an ability with no options labelled by its id.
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
                    uses: None,
                })
                .games
                .add(games);
        }
    }
    let mut rows: Vec<VariantRow> = rows.into_values().collect();
    rows.extend(choices.activated.iter().map(|(key, tally)| {
        let mut row = VariantRow {
            kind: VariantKind::Activate,
            key: key.clone(),
            label: String::new(),
            games: tally.games,
            uses: (key != ACTIVATED_NEVER_KEY).then_some(tally.uses),
        };
        let options = row.options();
        row.label = if row.is_never_activated() {
            ACTIVATED_NEVER_LABEL.to_string()
        } else if options.is_empty() {
            key.clone()
        } else {
            options.join(VARIANT_MODE_JOIN)
        };
        row
    }));
    let x_order = |row: &VariantRow| row.key.parse::<i32>().unwrap_or(VARIANT_X_GROUP_FROM);
    rows.sort_by(|a, b| {
        a.kind
            .cmp(&b.kind)
            .then_with(|| x_order(a).cmp(&x_order(b)))
            .then_with(|| a.key.cmp(&b.key))
    });
    rows
}

/// R4676000, R5695000: each of `rows` on `face` with its siblings, `(seen, siblings)`: the seats that played
/// the card with another choice of the row's kind, every row of the kind added less its own, as `output_sides`
/// reads an output. R9123001: the seats that never activated the card are no row's siblings and have none.
/// R9663076: a crafted Field Spell's Costs are read against its Costs, its effects against its effects.
pub fn variant_sides(rows: &[VariantRow], face: StatsFace) -> Vec<(Tally, Tally)> {
    rows.iter()
        .map(|row| {
            let mut total = Tally::default();
            let seen = row.games.on(face);
            if row.is_never_activated() {
                return (seen, Tally::default());
            }
            for kin in rows
                .iter()
                .filter(|kin| kin.kind == row.kind && !kin.is_never_activated())
                .filter(|kin| {
                    row.kind != VariantKind::Mode
                        || crafted_field_group(&kin.key) == crafted_field_group(&row.key)
                })
            {
                add_tally(&mut total, &kin.games.on(face));
            }
            let siblings = Tally {
                games: total.games - seen.games,
                wins: total.wins - seen.wins,
                draws: total.draws - seen.draws,
            };
            (seen, siblings)
        })
        .collect()
}

/// R4676000, R5695000: a variant's field over every card's `variant_rows`, each against its siblings
/// (`variant_sides`); its centre is how far a typical choice reads from the card's other choices, so one
/// card's choices sit on one scale.
pub fn variant_field<'a>(
    cards: impl IntoIterator<Item = &'a CardChoices>,
    face: StatsFace,
    drawn_floor: i32,
) -> StatsField {
    let drawn_floor = drawn_floor.max(1);
    let lifts: Vec<(f64, f64)> = cards
        .into_iter()
        .flat_map(|choices| variant_sides(&variant_rows(choices), face))
        .filter(|(seen, siblings)| seen.games >= drawn_floor && siblings.games >= drawn_floor)
        .filter_map(|(seen, siblings)| {
            let delta = win_rate(&seen)? - win_rate(&siblings)?;
            Some((delta, delta_noise(&seen, &siblings)))
        })
        .collect();
    field_of_lifts(&lifts, ADJUSTED_WIN_RATE_CENTER, drawn_floor)
}

/// R4676000: one variant's figures on a face, as Extended stats shows them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VariantFigures {
    pub games: i32,
    /// R2777000, R2895000: the adjusted win rate and its 95% range.
    pub adjusted: Option<(f64, (f64, f64))>,
    /// R3022000: null below the floor, as the rate is shown.
    pub tier: Option<CardTier>,
    pub has_enough_games: bool,
}

/// R4676000: a row's figures, `seen` against its `siblings` (R5695000, R4679000, R4707001) as R2777000 in
/// `field`, tiered in `StatsFace::band`; no rate under `field.drawn_floor` sibling games, no tier under as many
/// of its own (R654).
pub fn variant_figures(
    seen: &Tally,
    siblings: &Tally,
    face: StatsFace,
    field: &StatsField,
) -> VariantFigures {
    let has_enough_games = seen.games >= field.drawn_floor.max(1);
    let adjusted = (siblings.games >= field.drawn_floor.max(1))
        .then(|| lift_posterior(seen, siblings, field))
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

/// R4679000: each card a source made on `face`, `(card, seen, siblings)`; a seat making two counts in both.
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

/// R4679000: an output's field (R3022000), each output against its siblings (`output_sides`).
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
    /// R2777000, R2895000: the adjusted win rate against its siblings, and its 95% range.
    pub adjusted: Option<(f64, (f64, f64))>,
    /// R3022000: null below the floor, as the rate is shown.
    pub tier: Option<CardTier>,
    pub has_enough_games: bool,
    /// Seat-games a Discover-like source offered it on the face; `None` for one that offers nothing.
    pub offered: Option<i32>,
    /// Picked over offered; `None` when it was never offered on the face.
    pub pick_rate: Option<f64>,
    /// R5697000: whether Relevant only shows it: enough games of its own, or offered in as many seat-games.
    pub relevant: bool,
}

/// R4679000: a source's outputs and offers on `face` in `field`, empty ones out; best adjusted rate first,
/// under the floor last, then by games and id.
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
                relevant: figures.has_enough_games || offered.unwrap_or(0) >= field.drawn_floor.max(1),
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

/// R4707001: each rolled outcome on `face`, `(group, key, seen, siblings)`, as `output_sides` reads an
/// output.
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

/// R4707001: a rolled outcome's field: `output_field`'s estimate, each outcome against its siblings.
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
    /// The table's, coins' or dice's card: itself, or an edition its Recursion cast (R28).
    pub table: String,
    /// The outcome's key in its group (`RolledOutcome::came_up`).
    pub key: String,
    pub label: String,
    /// The seats it came up for on the face.
    pub games: i32,
    /// Its share of its group's rolls on the face, and the share its table expected.
    pub share: f64,
    pub expected: f64,
    /// R2777000, R2895000: the adjusted win rate against its siblings, and its 95% range.
    pub adjusted: Option<(f64, (f64, f64))>,
    /// R3022000: null below the floor, as the rate is shown.
    pub tier: Option<CardTier>,
    pub has_enough_games: bool,
    /// R5698000: whether Relevant only shows it: the card's own, not one an edition its Recursion cast rolled
    /// (R4707000's chain), nor of a rare number of coins (R8850001).
    pub relevant: bool,
    /// R5698000: a Call to Chaos entry's group in its edition's current table, read by its place.
    pub group: Option<ChaosGroup>,
    /// R5698000: a Unique entry's number among its table's Unique entries, 1 first, in list order.
    pub unique: Option<i32>,
}

/// R5698000: a table entry's group and, for a Unique one, its number, by its place (`key`), or none when the
/// table is no Call to Chaos's or holds no such place.
fn chaos_entry(table: Option<&[ChaosEffectDef]>, key: &str) -> (Option<ChaosGroup>, Option<i32>) {
    let Some((table, at)) = table.zip(key.parse::<usize>().ok()) else {
        return (None, None);
    };
    let Some(entry) = table.get(at) else {
        return (None, None);
    };
    let unique = (entry.group == ChaosGroup::Unique).then(|| {
        let before = table[..at]
            .iter()
            .filter(|earlier| earlier.group == ChaosGroup::Unique)
            .count();
        crate::capped_i32(before + 1)
    });
    (Some(entry.group), unique)
}

/// R8850001: whether a coin outcome's number of coins made `ROLL_BATCH_RELEVANT_PERCENT` of its group's rolls
/// (a roll's outcomes' expected counts sum to one). Any other kind's is common.
fn common_batch(tally: &RollTally, kind: RolledKind, key: &str, face: StatsFace) -> bool {
    let coins = |key: &str| key.split_once('/').map(|(_, coins)| coins.to_string());
    if kind != RolledKind::Coin {
        return true;
    }
    let batch = coins(key);
    let flips: i64 = tally
        .outcomes
        .iter()
        .filter(|(other, _)| coins(other) == batch)
        .map(|(_, outcome)| outcome.expected.on(face))
        .sum();
    flips * i64::from(PERCENT) >= tally.rolls.on(face) * ROLL_BATCH_RELEVANT_PERCENT * ROLL_EXPECTED_SCALE
}

/// R4707001: `card`'s rolled outcomes on `face` in `field`, sorted as `output_figures` (then by table
/// and key): every worded outcome its rolls could or did come up with. R5698000: each says whether it is the
/// card's own and, from `table_of` (an edition's Call to Chaos table by its id), its entry's group. R8850001:
/// another card's group shows only when both are Call to Chaos editions.
pub fn rolled_figures(
    card: &str,
    choices: &CardChoices,
    face: StatsFace,
    field: &StatsField,
    table_of: impl Fn(&str) -> Option<&'static [ChaosEffectDef]>,
) -> Vec<RolledFigures> {
    let sides = rolled_sides(choices, face);
    let mut rows: Vec<RolledFigures> = Vec::new();
    for &(group, key, ref seen, ref siblings) in &sides {
        let Some((kind, table)) = rolled_group(group) else {
            continue;
        };
        if table != card && (table_of(card).is_none() || table_of(table).is_none()) {
            continue;
        }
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
        let (group, unique) = match kind {
            RolledKind::Effect => chaos_entry(table_of(table), key),
            RolledKind::Coin | RolledKind::Die | RolledKind::Crit | RolledKind::Chance => (None, None),
        };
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
            relevant: table == card && common_batch(tally, kind, key, face),
            group,
            unique,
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
    /// R3022000: a card's balance tier, from its adjusted win rate and 95% range: `S` above the band, range
    /// wholly above even (a nerf candidate); `A` to `D` the band's quarters by rate (A or D beyond the band
    /// with a range reaching even); `F` below the band, range wholly below even (a buff candidate).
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

/// R4082000: whether a rule, not card text, makes the Created card: The Coin (R244) and the rule-only
/// cards (R1857001). No play chooses its maker, so it reads against the average deck (R3070000).
pub fn made_by_the_rules(card: &str) -> bool {
    card == COIN_DEF_ID || RULE_MADE_DEF_IDS.contains(&card)
}

/// R4082000: a Created card's field, from the report's Created cards with `deck.drawn_floor` made games
/// (R654), rule-made out. A seat makes one only once a card it played made it, so makers win more than the
/// average deck whatever the card: `baseline` is `deck.baseline` plus the made lifts' centre (R3022000,
/// R3070000's variance), and an average Created card reads even. Below `ADJUSTED_FIELD_MIN_CARDS`, the deck
/// field (R3070000).
pub fn created_field<'a>(
    created: impl IntoIterator<Item = &'a CreatedStats>,
    deck: &StatsField,
) -> StatsField {
    created_face_field(created, StatsFace::All, deck)
}

/// R4673000: `created_field` over one face, each lift from seats using a copy on it
/// (`created_face_side`); below `ADJUSTED_FIELD_MIN_CARDS`, the deck field.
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

/// R4082000: a Created card's adjusted win rate and range, R3070000's `held_adjusted` of its made games
/// against `created_field`, or `deck` for a rule-made one (R3070000). `None` if no seat made one.
pub fn created_adjusted(
    stats: &CreatedStats,
    created: &StatsField,
    deck: &StatsField,
) -> Option<(f64, (f64, f64))> {
    created_face_adjusted(stats, StatsFace::All, created, deck)
}

/// R4673000: `created_adjusted` on one face, from seats that used a copy on it; `None` if none did.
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

// ---- The game figures (R1994000) ----

/// Parts the quartiles cut the turns into.
const QUARTERS: usize = 4;

/// R850000, R1994000: the 95% Wilson interval of `wins` in `games`, sound at 0 or all wins; no games: [0, 1].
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
    /// Games nobody won.
    pub draws: i64,
    /// Games won by the seat going first.
    pub first_wins: i64,
    /// R2567000: `first_wins` over decided games (`games - draws`), to three places; null if all were drawn.
    pub first_share: Option<f64>,
    /// `first_share`'s 95% Wilson low end, over decided games: 0 when none.
    pub first_low: f64,
    /// `first_share`'s 95% Wilson high end, over decided games: 1 when none.
    pub first_high: f64,
    /// Games per ending, every `GameOverReason` in declared order, those no game had at 0.
    pub reasons: IndexMap<GameOverReason, i64>,
    /// The final turn counter's three quartiles, nearest rank.
    pub turn_quartiles: [i32; QUARTERS - 1],
    /// Games with R1256000's counts, which the figures below cover alone.
    pub counted: i64,
    /// Counted games with a draw from an empty library; null when none is counted.
    pub fatigue_games: Option<i64>,
    /// `fatigue_games` over `counted`, to three places.
    pub fatigue_share: Option<f64>,
    /// Mean nominal fatigue damage per counted game, both seats, to three places.
    pub fatigue_damage_mean: Option<f64>,
    /// Traps set from hand in counted games, both seats.
    pub traps_set: Option<i64>,
    /// Traps fired in counted games, both seats.
    pub traps_fired: Option<i64>,
    /// `traps_fired` over `traps_set`, to three places; null when none was set.
    pub traps_fired_per_set: Option<f64>,
    /// Position switches in counted games, both seats.
    pub position_switches: Option<i64>,
    /// `position_switches` per counted game, to three places.
    pub position_switches_mean: Option<f64>,
    /// Cards an effect made Radiant in counted games, both seats.
    pub radiant_upgrades: Option<i64>,
    /// `radiant_upgrades` per counted game, to three places.
    pub radiant_upgrades_mean: Option<f64>,
}

/// `stats report --games`: one patch's figures in one mode from one source.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GameGroup {
    /// The games' patch.
    pub patch: String,
    /// The match type.
    pub mode: GameMode,
    /// Live matches or an AI development run's.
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
    /// Records from a source the filter does not read (R378).
    pub other_sources: i64,
    /// A group per patch, mode and source, in first-read order.
    pub groups: Vec<GameGroup>,
}

/// R1994000: a total's game figures, `None` when it holds none; turn quartiles by nearest rank.
fn game_figures(total: &GameTotal) -> Option<GameFigures> {
    if total.games <= 0 {
        return None;
    }
    // R2567000: a draw is neither's win, so the first seat's share is over decided games.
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

/// R1994000: the game figures over the filtered totals, keys counting as `CardStatsReport.games`; an unread
/// source's key only tallied (R378). A group per patch, mode and source, first-folded first.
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

/// R1994000: game figures over records, folded as the server's so the CLI and `GET /api/stats/games` agree.
pub fn game_report(records: &[GameRecord], filter: &CardStatsFilter) -> GameReport {
    let mut totals = StatsTotals::default();
    for record in records {
        totals.fold(record, false);
    }
    game_figures_of(&totals, filter)
}

// ---- The report as text ----

/// Decimal places of a printed rate or delta ("52.1%", "+8.2"); presentation only.
const DECIMALS: usize = 1;
/// Printed for a breakdown with no games or a delta it cannot compute.
const NO_FIGURE: &str = "—";
/// Digits `to_fixed` reads past the rounding place of a double's exact expansion, beyond any near-tie.
const EXACT_EXTRA_DIGITS: usize = 40;

fn mode_name(mode: GameMode) -> &'static str {
    match mode {
        GameMode::Bo1 => "Best of 1",
        GameMode::Bo3 => "Conquest",
        GameMode::Random => "All Random",
    }
}

fn source_name(source: SourceFilter) -> &'static str {
    match source {
        SourceFilter::Live => "live games",
        SourceFilter::Dev => "AI development runs",
        SourceFilter::All => "live games and AI development runs",
    }
}

fn pilot_name(pilot: PilotFilter) -> &'static str {
    match pilot {
        PilotFilter::Human => "human pilots",
        PilotFilter::Ai => "AI pilots",
        PilotFilter::Unified => "human and AI pilots (unified)",
    }
}

/// `BREAKDOWN_TITLES[breakdown]` is the column's heading.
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

/// JS `x.toFixed(digits)` for finite `x` under 1e21: the `digits`-place decimal nearest `x`'s exact value,
/// ties away from 0, "-" before any negative (`(-0.01).toFixed(1)` is "-0.0"); Rust's `{:.1}` ties to even.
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
        |rate| format!("{}%", to_fixed(rate * f64::from(PERCENT), DECIMALS)),
    )
}

/// "52.1% (310)": the win rate, its games always beside it.
pub fn format_tally(tally: &Tally) -> String {
    format!("{} ({})", percent(win_rate(tally)), tally.games)
}

/// "+8.2": the played delta in percentage points.
pub fn format_delta(delta: Option<f64>) -> String {
    let Some(delta) = delta else {
        return NO_FIGURE.to_string();
    };
    let points = to_fixed(delta * f64::from(PERCENT), DECIMALS);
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

/// The report as a text table: a row per card of each breakdown's rate and games, never-drawn and drawn
/// delta.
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
    // R2089000: the Created cards' table, after the deck's, when some seat made one.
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

/// R4672003: one card's variants and outputs tables (`stats-cards --card`, `stats report --card`), each
/// cell a win rate and its seat-games.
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
    if !choices.activated.is_empty() {
        lines.push(String::new());
        lines.push(format!("Activates of {}:", named(card)));
        lines.push(
            "Each cell is the win rate of the seats that used it at least once, by the face the card was played on, with those"
                .to_string(),
        );
        lines.push(
            "games in brackets, then how often they used it; `never` is the seats that used none."
                .to_string(),
        );
        let header: Vec<String> = ["Activate", "Radiant", "Uses", "Normal", "Uses"]
            .map(str::to_string)
            .to_vec();
        let rows: Vec<Vec<String>> = choices
            .activated
            .iter()
            .map(|(key, tally)| {
                vec![
                    key.clone(),
                    format_tally(&tally.games.radiant),
                    tally.uses.radiant.to_string(),
                    format_tally(&tally.games.normal),
                    tally.uses.normal.to_string(),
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

/// A text table: first column padded right, the rest left, each as wide as its widest cell, two apart.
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

// ---- Reading a record back (the import script, the AI run's own file) ----

fn is_record(value: Option<&Value>) -> Option<&Map<String, Value>> {
    value.and_then(Value::as_object)
}

/// Any JSON number holding a whole number.
fn whole_number(value: &Value) -> Option<i64> {
    let number = value.as_f64()?;
    if number.is_finite() && number.fract() == 0.0 {
        Some(number as i64)
    } else {
        None
    }
}

/// R1256000: a per-seat count (absent `None`); only a non-negative whole number reads, as R1147000's fields.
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

/// R2089000: Created uses (absent `None`): card, turn (1 or more), face; R4279000's `castOrSummoned` too.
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
        // R4672000, R4672001: variant and maker, absent from older records.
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

/// R4672000 to R4672002: an optional field: absent or null is `None`, else it must have its type's shape.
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
        // R5054000: absent from older records, else a list of catalog ids.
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
        // R7769024: the packs its seat opened, read defensively as the rest.
        opened_packs: match record.get("openedPacks") {
            None | Some(Value::Null) => None,
            Some(value) => Some(
                serde_json::from_value::<Vec<crate::card_pack::OpenedPack>>(value.clone())
                    .map_err(|_| EngineError::new(format!("{at}.openedPacks is not a list of packs")))?,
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

/// A record read back from JSON, checked field by field in TS's order; the error names the first bad field.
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
    // Fields evaluate in written order, TS's object literal's.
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
        // R6370000: absent or null on a record of every shipped set, and on every older record.
        format: match record.get("format").filter(|value| !value.is_null()) {
            None => None,
            Some(format) => Some(one_of(Some(format), crate::wire::Format::ALL, "format")?),
        },
    })
}

/// R1367000: a record's build; absent or null on older records.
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

/// Records one JSON object per line, as a development run writes them; blank lines skipped.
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

// SPEC §9.11, R376–R378: card win rates off hand-written records small enough to count by hand.
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn list(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|id| id.to_string()).collect()
    }

    /// Deck a, b, c.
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
            opened_packs: None,
        }
    }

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
            format: None,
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

    /// A table line's cells, split on runs of two or more spaces.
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

        /// R3022000: `tier_of` a card's adjusted rate and range; the server composes these itself.
        fn card_tier(stats: &CardStats, field: &StatsField) -> Option<CardTier> {
            let rate = adjusted_win_rate(stats, field)?;
            let (low, high) = adjusted_interval(stats, field)?;
            Some(tier_of(rate, low, high))
        }

        #[test]
        fn r377_counts_every_breakdown_over_the_decks_that_held_the_card_a_mirror_once_per_deck() {
            let games = vec![
                // p1 wins going first: opens with a, draws b, plays a; c stays in its library.
                GameRecord {
                    id: "g1".to_string(),
                    game: game(
                        Winner::P1,
                        GameOverReason::HeroDeath,
                        9,
                        seat(&["a", "b", "c"], &["a"], &["b"], &["a"]),
                        // p2 holds a too: the mirror counts it again, as a loss going second.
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

            // c never reached g1's hand: in neither side of the delta there.
            let c = stats_of(&report, "c");
            assert_eq!(c.in_deck.games, 2);
            assert_eq!(c.played, tally(1, 0, 0));
            assert_eq!(c.drawn_not_played, tally(0, 0, 0));

            // The Coin, in an opening hand but no deck, has no entry.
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
            // Nothing reached the hand: no baseline, no delta.
            let never_drawn = CardStats {
                in_deck: tally(12, 7, 2),
                ..stats.clone()
            };
            assert_eq!(not_drawn(&never_drawn), tally(0, 0, 0));
            assert_eq!(drawn_delta(&never_drawn), None);
            // Nothing left it: never drawn is the whole deck, still no delta.
            let never_played = CardStats {
                played: tally(0, 0, 0),
                drawn_not_played: tally(0, 0, 0),
                ..stats.clone()
            };
            assert_eq!(not_drawn(&never_played), never_played.in_deck);
            assert_eq!(drawn_delta(&never_played), None);
        }

        /// R2777000, R2895000: `games` drawn games won at `seen_rate`, as many never drawn at `never_rate`.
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
            // A losing card is pulled up just as far.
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
            // R3070000: always drawn, read against an even game under the prior, its 40 seen games the noise.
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
            // The posterior's spread: weight times the delta's sampling variance, at an even game.
            let half = |games: f64| {
                let prior = ADJUSTED_WIN_RATE_PRIOR_SPREAD * ADJUSTED_WIN_RATE_PRIOR_SPREAD;
                let noise = 0.25 * (2.0 / games);
                STATS_INTERVAL_Z * (prior / (prior + noise) * noise).sqrt()
            };

            // R2777000's examples: +20 points, 40 a side: 53.3% (44.4%–62.3%); 4,000: 69.0% (66.9%–71.2%).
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
            // A handful of games keeps nearly the prior's width; no lift centres on an even game.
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

        /// R3022000: `count` cards, `games` a side: first half +10 (56%/46%), rest −4 (48%/52%); mean +3.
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
            // Equal games: the centre is the mean delta; τ² is sample variance less sampling variance.
            let noise: f64 = 0.25 * (2.0 / 1000.0);
            let variance = 40.0 * 0.07 * 0.07 / 39.0;
            assert_eq!(field.cards, 40);
            assert!(close(field.center, 0.03), "{}", field.center);
            assert!(close(field.spread, (variance - noise).sqrt()), "{}", field.spread);

            // An average card reads even; a lifted one keeps its distance from the centre, as R2777000 a
            // delta.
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

            // Too few two-sided cards keep the prior; R3070000: all (an unseen one too) set the baseline.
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

            // R2777000's +20-point card: S at 4,000 games a side (69.0%, 66.9%–71.2%), only A at 40 (53.3%,
            // in the band, range to 44.4%); the drop is F; unseen, none.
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
            // R3022000's test field, floor 20: the average deck wins (20 · 1,020 + 20 · 1,000) of 80,000.
            let cards = lifted_field(40, 1000);
            let field = stats_field(&cards, 20);
            assert_eq!((field.cards, field.drawn_floor), (40, 20));
            assert!(close(field.baseline, 40400.0 / 80000.0), "{}", field.baseline);
            let weight = |games: f64| {
                let prior = field.spread * field.spread;
                prior / (prior + 0.25 / games)
            };

            // Quickdraw, in all 500 hands, 300 won: its rate less the average deck's, seen-side noise only.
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

            // Ten never-drawn games, below the floor: read against the average deck too.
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

            // The Dormant Starship's games are a tally of their own: the same figure and range.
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
            // Forty Created cards of 1,000 seats, half won 60%, half 52%: 6 points over the average deck, as
            // a seat makes one only after playing its maker.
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

            // An average Created card reads even; one 4 above keeps what the spread allows, R3070000's range.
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
            // Against the average deck instead, the same card would be a nerf candidate.
            let (deck_rate, (deck_low, deck_high)) = held_adjusted(&created[0].made(), &deck).unwrap();
            assert_eq!(tier_of(deck_rate, deck_low, deck_high), CardTier::S);

            // The Coin (the second seat's, before any play) and rule-only cards read against the average
            // deck.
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

            // Too few Created cards with the floor: the deck field, each card against the average deck.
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
                // A practice-shaped record: one human seat, one AI seat whose deck holds only z.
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
            // P1 holds a Radiant unplayed, plays b normal, casts c Radiant from its deck, never draws d; P2
            // plays a Radiant from hand, held so.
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
            // A record from before the field: its seen cards have no face, even one played Radiant.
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
            // A total folded before the tallies reads them empty; an empty one is not stored.
            let json = serde_json::to_value(d).unwrap();
            assert!(
                json.get("seenRadiant").is_none() && json.get("seenNormal").is_none(),
                "{json}"
            );
        }
    }

    /// R1044000: the totals read every figure the records gave; the references below count the records as
    /// before (`card_stats` here, the server's `card_drills`, the bots' `ranked_human_bo1_decklists`).
    mod totals {
        use super::*;

        /// A record's seats the pilot filter counts, in seat order: the totals' per-record reference.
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

        /// The server's `seat_counted`: dev seats always, a live one if the pilot is merged or names it.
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

        /// The ladder bots' loop over a patch's live Best-of-1 records in id order: each distinct list's
        /// first deck, sorted ids, games and wins, in first-met order.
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

        /// A deterministic generator (xorshift64): many varied records, the same on every run.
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
            // Turn lists: none, one a play (a 0 counts no turn), or of the wrong length (read as none).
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
                opened_packs: None,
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
                // Ids sort apart from their making order, live ones as match ids do.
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
                format: None,
            }
        }

        /// R1256000's six counts, from `n` so the draws stay as they were: on both seats in 3 records of 4,
        /// on p1's alone in 1 of 8 (no game figure counts it), on neither in the rest (older records).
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

        /// R2089000: the Created table from the records: each counted seat once per card it made, in
        /// `createdPlayed` (by face at first use) if it used one, else `createdNotPlayed`.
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

        /// Created lists on 2 of 3 seats, the rest older; `a` is a deck card too, `t`, `u` and `v` no deck's.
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
                            // The deck table is what the same records gave without their lists.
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

        /// One group's figures over its (never empty) records, as `stats report --games` counted them before
        /// R1994000; the first seat's share is over decided games (R2567000).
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
            // A record from before the change holds none of the six keys, and still reads.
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

            // p1 used two `t`s: once, Radiant as one was at first use; its unused `t` puts it in no baseline.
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

            // No deck held `t` or `u`, so no deck row; `a`'s counts its dealt copies alone.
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
            // The deck's table is as it was without them, the Created one after it.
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

    /// R4672000 to R4672003: a record's variants, makers and picks; totals count a seat once a game by face.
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

        /// p1 (wins) played `a` with Choose One `one` Radiant twice and normal once, and `b` at X=1 and X=2;
        /// cast `c` with `two`; played its Created `d` Embiggened. p2 (loses) played `a` with `one`, normal.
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

        /// p1 (wins) used two `t`s its Radiant `s` made, kept a `u` its normal `s` made and The Coin, and its
        /// normal `s` Discovered `y` of `x y z`, then `x` of `x w y`. p2 (loses) kept a `u` its normal `s`
        /// made.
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
            // A cast's variant and a Created card's count as a play's do.
            assert_eq!(
                choices_of(&report, "c").variants,
                IndexMap::from([("two".to_string(), face(tally(0, 0, 0), tally(1, 1, 0)))])
            );
            assert_eq!(
                choices_of(&report, "d").variants,
                IndexMap::from([("Embiggened".to_string(), face(tally(0, 0, 0), tally(1, 1, 0)))])
            );
            // The deck rows read as they did, carrying none of it.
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
            // `x` and `y`: offered twice, picked once, one game each; `z` and `w` offered once, never picked.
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
            // A seat whose only cards are choices still adds its key; one with none adds nothing.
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

    /// R4279000: a dealt card an effect cast or summoned counts as played and seen, never never-drawn.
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

        /// p1 (wins) cast `a` Radiant on its draw on turn 3, summoned `b` from deck on turn 5, played `c`,
        /// never saw `d`; p2 (loses) held `a` and never saw it.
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
            // A hand play reads as before, and a card never seen is never drawn.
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

        /// Forty cards of 1,000 seats a face: half Radiant at 71%, half at 57%, normal faces 52%, never-drawn
        /// 50%; Radiant averages 14 points over never-drawn, normal 2.
        fn upgraded_field() -> Vec<CardStats> {
            (0..40)
                .map(|at| faced(1000, if at < 20 { 0.71 } else { 0.57 }, 0.52, 0.50))
                .collect()
        }

        #[test]
        fn r4673000_a_typical_radiant_face_reads_an_even_game_against_the_radiant_field() {
            let cards = upgraded_field();
            let radiant = face_stats_field(&cards, StatsFace::Radiant, 1);
            // Equal games: the centre is the mean delta; τ² is sample variance less sampling variance.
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

            // A card whose faces lift as the field's do reads an even game on both.
            let typical = faced(1000, 0.64, 0.52, 0.50);
            let (rate, (low, high)) = face_adjusted(&typical, StatsFace::Radiant, &radiant).unwrap();
            assert!(close(rate, ADJUSTED_WIN_RATE_CENTER), "{rate}");
            assert!(low < rate && rate < high);
            assert!(close(
                face_adjusted(&typical, StatsFace::Normal, &normal).unwrap().0,
                ADJUSTED_WIN_RATE_CENTER
            ));
            // Under R2777000's prior (centred on no lift), the same Radiant face would read above the band.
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
            // Radiant 24 over never-drawn, 10 above the field's 14; its normal face the field's own.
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
            // Ten never-drawn, below 20: no face rate; All reads against the average deck (R3070000).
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

            // A face's field needs the floor both sides (19 Radiant seats: none); too few keep the prior.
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
            // R2777000's +20-point card, 4,000 a side, prior field: exactly `0.5 + τ²/(τ² + SE²) · delta`.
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

        /// Deck a, b, c, playing `played` on turn 2, Radiant where `radiant` says (no face flags when
        /// `None`).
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

        /// R9663076: VG+ #14's three answers are a row each, summed over every craft that holds one, and a Cost is
        /// read against the other Costs, an effect against the other effects.
        #[test]
        fn r9663076_a_crafted_field_spells_cost_and_effects_are_counted_apart() {
            let normal = Tally::default();
            let card = choices(&[
                ("The River + Bursting Geyser + Lava Stream", normal, won(10, 0.5)),
                ("The River + Lava Stream + Nesting Grounds", normal, won(20, 0.5)),
                (
                    "The Fountain + Mysterious Portal + Bursting Geyser",
                    won(40, 1.0),
                    normal,
                ),
            ]);
            let rows = variant_rows(&card);
            let games: IndexMap<&str, i32> = rows
                .iter()
                .map(|row| (row.key.as_str(), row.games.on(StatsFace::All).games))
                .collect();
            assert_eq!(
                games,
                IndexMap::from([
                    ("Bursting Geyser", 50),
                    ("Lava Stream", 30),
                    ("Mysterious Portal", 40),
                    ("Nesting Grounds", 20),
                    ("The Fountain", 40),
                    ("The River", 30),
                ])
            );
            assert!(rows.iter().all(|row| row.options() == [row.key.clone()]));
            let sides = variant_sides(&rows, StatsFace::All);
            let siblings = |key: &str| sides[rows.iter().position(|row| row.key == key).unwrap()].1.games;
            assert_eq!(siblings("The River"), 40, "The Fountain's alone");
            assert_eq!(siblings("Nesting Grounds"), 50 + 30 + 40, "the other effects'");
            // Every name and effect there is reads so; another card's pair stays one row.
            for name in crate::subsystems::field_craft::field_names() {
                assert_eq!(
                    crafted_field_group(&name),
                    Some(CraftedFieldGroup::Cost),
                    "{name}"
                );
            }
            for option in crate::wire::CraftFieldOption::ALL {
                assert_eq!(
                    crafted_field_group(option.as_str()),
                    Some(CraftedFieldGroup::Effect)
                );
            }
            assert_eq!(crafted_field_group("deal + heal"), None);
            assert_eq!(crafted_field_group("Lava Stream + heal"), None);
        }

        #[test]
        fn r4676000_a_variant_that_wins_more_than_its_sibling_reads_above_it() {
            let card = choices(&[
                ("bounce all units", won(200, 0.60), Tally::default()),
                ("destroy all enemy units", won(200, 0.50), Tally::default()),
            ]);
            let field = variant_field([&card], StatsFace::All, 20);
            // Too few rows for a field of its own: the prior's centre and spread.
            assert_eq!(field.cards, 0);
            let sides = variant_sides(&variant_rows(&card), StatsFace::All);
            let read = |at: usize| {
                let (seen, siblings) = sides[at];
                variant_figures(&seen, &siblings, StatsFace::All, &field)
            };
            let (better, worse) = (read(0), read(1));
            assert!(better.has_enough_games && worse.has_enough_games);
            assert!(better.adjusted.unwrap().0 > ADJUSTED_WIN_RATE_CENTER);
            assert!(worse.adjusted.unwrap().0 < ADJUSTED_WIN_RATE_CENTER);
            assert!(
                better.tier.unwrap() <= worse.tier.unwrap(),
                "{better:?} {worse:?}"
            );
        }

        #[test]
        fn r4676000_the_field_is_read_over_every_cards_variants() {
            // Forty cards, two options each at 54% and 58%: each reads 4 points from its sibling, the centre 0.
            let cards: Vec<CardChoices> = (0..40)
                .map(|_| {
                    choices(&[
                        ("a", won(1000, 0.54), Tally::default()),
                        ("b", won(1000, 0.58), Tally::default()),
                    ])
                })
                .collect();
            let field = variant_field(&cards, StatsFace::All, 20);
            assert_eq!(field.cards, 80);
            assert!(close(field.center, 0.0), "{}", field.center);
            assert!(field.spread > ADJUSTED_FIELD_SPREAD_FLOOR, "{}", field.spread);
            let typical = variant_figures(&won(1000, 0.56), &won(1000, 0.56), StatsFace::All, &field);
            assert!(close(typical.adjusted.unwrap().0, ADJUSTED_WIN_RATE_CENTER));
            // A card with one choice has no sibling, and gives the field nothing.
            let lone: Vec<CardChoices> = (0..40)
                .map(|_| choices(&[("a", won(1000, 0.54), Tally::default())]))
                .collect();
            assert_eq!(variant_field(&lone, StatsFace::All, 20).cards, 0);
        }

        #[test]
        fn r4676000_a_variant_below_the_floor_reads_none_and_faces_split_them() {
            let card = choices(&[
                ("a", won(30, 0.6), won(10, 0.4)),
                ("b", won(40, 0.5), won(40, 0.5)),
            ]);
            let field = variant_field([&card], StatsFace::All, 20);
            let rows = variant_rows(&card);
            let read = |face: StatsFace| {
                let (seen, siblings) = variant_sides(&rows, face)[0];
                variant_figures(&seen, &siblings, face, &field)
            };
            // All reads both faces' 40 seats; Normal its 10, below the floor: no tier.
            let all = read(StatsFace::All);
            assert_eq!(all.games, 40);
            assert!(all.has_enough_games && all.tier.is_some());
            let normal = read(StatsFace::Normal);
            assert_eq!(normal.games, 10);
            assert!(!normal.has_enough_games);
            assert_eq!(normal.tier, None);
            let radiant = read(StatsFace::Radiant);
            assert_eq!(radiant.games, 30);
            assert!(radiant.adjusted.unwrap().0 > normal.adjusted.unwrap().0);
            // A row with too few sibling games reads no rate at all.
            let short = variant_figures(&won(30, 0.6), &won(19, 0.5), StatsFace::All, &field);
            assert_eq!(short.adjusted, None);
            assert_eq!(short.tier, None);
        }

        #[test]
        fn r5695000_a_card_that_wins_whenever_it_is_played_reads_its_choices_against_each_other() {
            // Travertine's case: every play wins far more than a game it is never drawn in, Embiggened or not.
            // Read against the never-drawn games each option read S; against each other the even pair reads
            // even, and an option ahead of its sibling reads above it and the sibling below.
            let even = choices(&[
                ("Embiggened", won(400, 0.70), Tally::default()),
                ("Not Embiggened", won(400, 0.70), Tally::default()),
            ]);
            let lopsided = choices(&[
                ("Embiggened", won(400, 0.78), Tally::default()),
                ("Not Embiggened", won(400, 0.62), Tally::default()),
            ]);
            let mut cards = vec![even.clone(), lopsided.clone()];
            cards.extend((0..40).map(|_| {
                choices(&[
                    ("Embiggened", won(400, 0.53), Tally::default()),
                    ("Not Embiggened", won(400, 0.47), Tally::default()),
                ])
            }));
            let field = variant_field(&cards, StatsFace::All, 20);
            assert!(field.cards >= ADJUSTED_FIELD_MIN_CARDS);
            let read = |card: &CardChoices| -> Vec<VariantFigures> {
                variant_sides(&variant_rows(card), StatsFace::All)
                    .iter()
                    .map(|(seen, siblings)| variant_figures(seen, siblings, StatsFace::All, &field))
                    .collect()
            };
            for row in read(&even) {
                assert!(
                    close(row.adjusted.unwrap().0, ADJUSTED_WIN_RATE_CENTER),
                    "{row:?}"
                );
                assert!(matches!(row.tier, Some(CardTier::B | CardTier::C)), "{row:?}");
            }
            let lopsided = read(&lopsided);
            let (embiggened, not) = (lopsided[0].adjusted.unwrap(), lopsided[1].adjusted.unwrap());
            assert!(embiggened.0 > ADJUSTED_WIN_RATE_CENTER && not.0 < ADJUSTED_WIN_RATE_CENTER);
            assert!(close(
                embiggened.0 - ADJUSTED_WIN_RATE_CENTER,
                ADJUSTED_WIN_RATE_CENTER - not.0
            ));
            assert_eq!(lopsided[0].tier, Some(CardTier::S));
            assert_eq!(lopsided[1].tier, Some(CardTier::F));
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
            // Forty sources, two outputs 4 apart: the centre is 0, so the two read as far above even as
            // below.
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
        fn r5697000_a_row_is_relevant_with_enough_games_or_offered_in_as_many_seat_games() {
            let offer = |offered: i32| OfferTally {
                offered: normal(tally(offered, 0, 0)),
                picked: normal(tally(0, 0, 0)),
            };
            // Drone Assembler mk4's case: a real output, and a 6-game stray no offer keeps.
            let maker = CardChoices {
                outputs: [("interceptor", won(1869, 0.5)), ("hat", won(6, 0.5))]
                    .into_iter()
                    .map(|(card, games)| (card.to_string(), normal(games)))
                    .collect(),
                ..CardChoices::default()
            };
            let field = output_field([&maker], StatsFace::All, 20);
            let relevant = |rows: &[OutputFigures]| -> Vec<(String, bool)> {
                rows.iter().map(|row| (row.card.clone(), row.relevant)).collect()
            };
            let rows = output_figures(&maker, StatsFace::All, &field);
            assert_eq!(
                relevant(&rows),
                [("interceptor".to_string(), true), ("hat".to_string(), false)]
            );
            // A Discover's offer keeps a row offered in the floor's seat-games, made in none or a few.
            let discover = CardChoices {
                outputs: [("made", won(20, 0.5)), ("few", won(3, 0.5))]
                    .into_iter()
                    .map(|(card, games)| (card.to_string(), normal(games)))
                    .collect(),
                offers: [("few", offer(20)), ("never", offer(20)), ("rare", offer(19))]
                    .into_iter()
                    .map(|(card, offer)| (card.to_string(), offer))
                    .collect(),
                ..CardChoices::default()
            };
            let rows = output_figures(&discover, StatsFace::All, &field);
            let flag = |card: &str| row(&rows, card).relevant;
            assert!(flag("made") && flag("few") && flag("never"));
            assert!(!flag("rare"));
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

        /// p1 (wins) rolled `chaos`'s entry 1 normal and 1, 4 and 7 Radiant; p2 (loses) entry 1 normal.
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
            let rows = rolled_figures("gary", choices, StatsFace::All, &StatsField::PRIOR, |_| None);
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
        fn r8850000_a_play_s_crits_count_each_hit_at_its_odds_and_a_seat_once_a_game() {
            // Hits at 50, 100 and 50 in 100.
            let crits = RolledOutcome::Crit {
                card: "alex".to_string(),
                rolls: 3,
                crits: 2,
                expected: 2 * ROLL_EXPECTED_SCALE,
            };
            assert_eq!(
                (crits.rolls(), crits.came_up()),
                (3, vec!["crit".to_string(), "miss".to_string()])
            );
            let sure = RolledOutcome::Crit {
                card: "alex".to_string(),
                rolls: 1,
                crits: 1,
                expected: ROLL_EXPECTED_SCALE,
            };
            assert_eq!(sure.came_up(), ["crit"]);
            let mut p1 = seat(&["alex"], &[], &[], &["alex", "alex"]);
            p1.played_radiant = Some(vec![false, false]);
            p1.played_variants = Some(vec![rolling(vec![crits]), rolling(vec![sure])]);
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
            let report = card_stats(&[record], &live());
            let tallied = group(&report, "alex", "crit:alex");
            assert_eq!(tallied.rolls, count(0, 4));
            assert_eq!(tallied.outcomes["crit"].rolled, count(0, 3));
            assert_eq!(tallied.outcomes["crit"].games.normal, tally(1, 1, 0));
            let choices = &report
                .choices
                .iter()
                .find(|row| row.card == "alex")
                .unwrap()
                .choices;
            let rows = rolled_figures("alex", choices, StatsFace::All, &StatsField::PRIOR, |_| None);
            let read: Vec<(&str, f64, f64, bool)> = rows
                .iter()
                .map(|row| (row.label.as_str(), row.share, row.expected, row.relevant))
                .collect();
            assert_eq!(read, [("Crit", 0.75, 0.75, true), ("No crit", 0.25, 0.25, true)]);
        }

        #[test]
        fn r8850001_another_card_s_rolls_have_no_row_and_a_rare_number_of_coins_is_not_relevant() {
            let mut p1 = seat(&["gary"], &[], &[], &["gary"; 30]);
            p1.played_radiant = Some(vec![false; 30]);
            let mut plays: Vec<Option<PlayVariant>> = (0..28).map(|_| rolling(vec![coin(6, 3, 0)])).collect();
            // One batch of seven, and a roll of a card fused in play (a record filed before R8850001).
            plays.push(rolling(vec![coin(7, 2, 0)]));
            plays.push(rolling(vec![effect("t-34:gary+chaos", &[0], 10)]));
            p1.played_variants = Some(plays);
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
            let report = card_stats(&[record], &live());
            let choices = &report
                .choices
                .iter()
                .find(|row| row.card == "gary")
                .unwrap()
                .choices;
            let rows = rolled_figures("gary", choices, StatsFace::All, &StatsField::PRIOR, |_| None);
            assert!(rows.iter().all(|row| row.table == "gary"), "{rows:?}");
            // Seven coins are one roll in 29.
            for row in &rows {
                assert_eq!(row.relevant, row.key.ends_with("/6"), "{row:?}");
            }
            assert_eq!(rows.iter().filter(|row| row.relevant).count(), 7);
            assert_eq!(rows.len(), 7 + 8);
        }

        #[test]
        fn r8850002_a_split_die_and_an_unlucky_coin_expect_what_their_kept_roll_can_land() {
            // 12 lands unless both draws miss it, 1 only when both land on it.
            let lucky = die(12, 1, None, &[7]);
            assert!(close(expected(&lucky, "12"), 1.0 - (11.0_f64 / 12.0).powi(2)));
            assert!(close(expected(&lucky, "1"), (1.0_f64 / 12.0).powi(2)));
            // Unlucky 1 (R5236020) is the mirror.
            let unlucky = die(12, -1, None, &[7]);
            assert!(close(expected(&unlucky, "1"), 1.0 - (11.0_f64 / 12.0).powi(2)));
            assert!(close(expected(&coin(1, 0, -1), "1/1"), 0.25));
            for roll in [lucky, unlucky] {
                let sum: f64 = roll.outcomes().iter().map(|(_, _, share)| share).sum();
                assert!(close(sum, 1.0), "{roll:?}: {sum}");
            }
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
            // Both read as Call to Chaos editions, so the other's group is a chain's (R8850001).
            let edition = |_: &str| -> Option<&'static [ChaosEffectDef]> { Some(&[]) };
            let rows = rolled_figures("chaos", &choices, StatsFace::All, &field, edition);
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
            assert!(rolled_figures("chaos", &choices, StatsFace::Radiant, &field, edition).is_empty());
            assert_eq!(
                rolled_group("effect:core-095"),
                Some((RolledKind::Effect, "core-095"))
            );
            assert_eq!(rolled_group("dice"), None);
        }

        #[test]
        fn r5698000_a_call_to_chaos_reads_its_own_entries_by_group_and_its_chain_as_not_relevant() {
            use crate::subsystems::{CHAOS_EFFECTS, CHAOS_PLUS_EFFECTS};
            let played = |games: i32| RolledTally {
                games: FaceTally {
                    radiant: Tally::default(),
                    normal: tally(games, games / 2, 0),
                },
                rolled: count(0, i64::from(games)),
                expected: count(0, i64::from(games) * ROLL_EXPECTED_SCALE),
                label: Some(format!("{games} games")),
            };
            let table = |places: &[(&str, i32)]| RollTally {
                rolls: count(0, places.iter().map(|(_, games)| i64::from(*games)).sum()),
                outcomes: places
                    .iter()
                    .map(|(at, games)| ((*at).to_string(), played(*games)))
                    .collect(),
            };
            // Core #95 rolled its Golem (7), its recast (9) and two of its own (0, 8); the recast's Classic+
            // cast rolled that edition's entry 2, kept under the Core play (R4707000). And a coin of its own.
            let choices = CardChoices {
                rolled: IndexMap::from([
                    (
                        "effect:core-095".to_string(),
                        table(&[("0", 10), ("7", 11), ("8", 12), ("9", 13), ("12", 1)]),
                    ),
                    ("effect:classicplus-073".to_string(), table(&[("2", 13)])),
                    ("coin:core-095".to_string(), table(&[("1/1", 5)])),
                ]),
                ..CardChoices::default()
            };
            let table_of = |id: &str| match id {
                "core-095" => Some(CHAOS_EFFECTS),
                "classicplus-073" => Some(CHAOS_PLUS_EFFECTS),
                _ => None,
            };
            let rows = rolled_figures("core-095", &choices, StatsFace::All, &StatsField::PRIOR, table_of);
            let read = |table: &str, key: &str| {
                let row = rows
                    .iter()
                    .find(|row| row.table == table && row.key == key)
                    .unwrap_or_else(|| panic!("{table}:{key}"));
                (row.relevant, row.group, row.unique)
            };
            use ChaosGroup::{Golem, Other, Unique};
            assert_eq!(read("core-095", "7"), (true, Some(Golem), None));
            assert_eq!(read("core-095", "9"), (true, Some(Other), None));
            // Core has no More entry: its eight others are Unique 1 to 8, the Golem's place skipped.
            assert_eq!(read("core-095", "0"), (true, Some(Unique), Some(1)));
            assert_eq!(read("core-095", "8"), (true, Some(Unique), Some(8)));
            // A place its current table lacks has no group.
            assert_eq!(read("core-095", "12"), (true, None, None));
            // The chain's row is the cast edition's entry, read from that edition's table, and not relevant.
            assert_eq!(read("classicplus-073", "2"), (false, Some(Unique), Some(3)));
            // A coin of the card's own is relevant and no table's entry.
            assert_eq!(read("core-095", "1/1"), (true, None, None));
            // With no table to read, no row has a group and the cast edition has no row (R8850001).
            let bare = rolled_figures("core-095", &choices, StatsFace::All, &StatsField::PRIOR, |_| None);
            assert!(bare.iter().all(|row| row.group.is_none() && row.unique.is_none()));
            assert!(bare.iter().all(|row| row.table == "core-095"), "{bare:?}");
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

    // R5387000: a card keeps its `CO_PLAYED_KEPT` top partners, so totals grow with cards, not pairs.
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

    mod r9123001_sides_and_activates {
        use super::*;

        fn used(ability: &str, modes: &[&str]) -> AbilityUse {
            AbilityUse {
                ability: ability.to_string(),
                modes: modes.iter().map(|mode| mode.to_string()).collect(),
            }
        }

        fn using(uses: Vec<AbilityUse>) -> Option<PlayVariant> {
            Some(PlayVariant {
                activated: Some(uses),
                ..PlayVariant::default()
            })
        }

        fn normal(games: Tally, uses: i64) -> ActivatedTally {
            ActivatedTally {
                games: FaceTally {
                    radiant: Tally::default(),
                    normal: games,
                },
                uses: FaceCount {
                    radiant: 0,
                    normal: uses,
                },
            }
        }

        fn won(games: i32, rate: f64) -> Tally {
            tally(games, (f64::from(games) * rate).round() as i32, 0)
        }

        /// p1 (wins) plays `punish` twice, damaging twice with one and unused with the other; p2 (loses) plays it
        /// once and never uses it.
        fn punish_game() -> GameRecord {
            let mut p1 = seat(&["punish"], &[], &[], &["punish", "punish"]);
            p1.played_radiant = Some(vec![false, false]);
            p1.played_variants = Some(vec![
                using(vec![
                    used("punish", &["damage"]),
                    used("punish", &["damage"]),
                    used("tribute", &[]),
                ]),
                using(vec![]),
            ]);
            let mut p2 = seat(&["punish"], &[], &[], &["punish"]);
            p2.played_radiant = Some(vec![false]);
            p2.played_variants = Some(vec![using(vec![])]);
            GameRecord {
                game: game(Winner::P1, GameOverReason::HeroDeath, 9, p1, p2),
                ..record()
            }
        }

        fn choices(card: &str, records: &[GameRecord]) -> CardChoices {
            let report = card_stats(records, &live());
            let row = report.choices.iter().find(|row| row.card == card).unwrap();
            row.choices.clone()
        }

        #[test]
        fn r9123001_a_use_counts_each_time_and_its_seat_once_a_game_and_a_seat_that_used_none_never() {
            let choices = choices("punish", &[punish_game(), punish_game()]);
            assert_eq!(
                choices.activated,
                IndexMap::from([
                    // p2 alone: p1's unused second copy does not make a seat that used the first one a `never`.
                    ("never".to_string(), normal(tally(2, 0, 0), 0)),
                    ("punish:damage".to_string(), normal(tally(2, 2, 0), 4)),
                    ("tribute".to_string(), normal(tally(2, 2, 0), 2)),
                ])
            );
            // No play variant: uses are no part of a play's label.
            assert!(choices.variants.is_empty(), "{:?}", choices.variants);

            let rows = variant_rows(&choices);
            assert!(rows.iter().all(|row| row.kind == VariantKind::Activate));
            let words: Vec<(&str, &str)> = rows
                .iter()
                .map(|row| (row.key.as_str(), row.label.as_str()))
                .collect();
            assert_eq!(
                words,
                [
                    ("never", "Never activated"),
                    ("punish:damage", "damage"),
                    ("tribute", "tribute"),
                ]
            );
            let options: Vec<Vec<String>> = rows.iter().map(VariantRow::options).collect();
            assert_eq!(options, [vec![], vec!["damage".to_string()], vec![]]);
            let uses: Vec<Option<f64>> = rows
                .iter()
                .map(|row| row.uses_per_game(StatsFace::Normal))
                .collect();
            assert_eq!(uses, [None, Some(2.0), Some(1.0)]);
            let abilities: Vec<Option<&str>> = rows.iter().map(VariantRow::ability).collect();
            assert_eq!(abilities, [None, Some("punish"), Some("tribute")]);
            // Nobody played it Radiant.
            assert!(
                rows.iter()
                    .all(|row| row.uses_per_game(StatsFace::Radiant).is_none())
            );

            // The totals round-trip and add as they fold.
            let mut totals = StatsTotals::default();
            totals.fold(&punish_game(), true);
            let mut twice = totals.clone();
            twice.add(&totals);
            let mut folded = totals;
            folded.fold(&punish_game(), true);
            assert_eq!(twice.cards, folded.cards);
            let stored = serde_json::to_value(&choices).unwrap();
            assert_eq!(serde_json::from_value::<CardChoices>(stored).unwrap(), choices);
        }

        #[test]
        fn r9123001_the_seats_that_never_activated_it_are_no_baseline_and_a_lone_ability_reads_no_rate() {
            let activated = |rows: &[(&str, Tally)]| CardChoices {
                activated: rows
                    .iter()
                    .map(|(key, games)| (key.to_string(), normal(*games, i64::from(games.games))))
                    .collect(),
                ..CardChoices::default()
            };
            let two = activated(&[
                ("a:damage", won(100, 0.6)),
                ("a:discard", won(100, 0.5)),
                ("never", won(100, 0.1)),
            ]);
            let one = activated(&[("tribute", won(100, 0.7)), ("never", won(100, 0.1))]);
            let read = |choices: &CardChoices, field: &StatsField| -> Vec<(String, VariantFigures)> {
                let rows = variant_rows(choices);
                let sides = variant_sides(&rows, StatsFace::All);
                rows.into_iter()
                    .zip(sides)
                    .map(|(row, (seen, siblings))| {
                        (row.key, variant_figures(&seen, &siblings, StatsFace::All, field))
                    })
                    .collect()
            };
            // The field reads the two options alone, 10 points either way.
            let field = variant_field([&two, &one], StatsFace::All, 20);
            assert_eq!(
                field,
                variant_field(
                    [&activated(&[
                        ("a:damage", won(100, 0.6)),
                        ("a:discard", won(100, 0.5)),
                    ])],
                    StatsFace::All,
                    20
                )
            );
            let rows = read(&two, &field);
            let rate = |at: usize| rows[at].1.adjusted.map(|(rate, _)| rate);
            assert!(rate(0).unwrap() > ADJUSTED_WIN_RATE_CENTER, "{rows:?}");
            assert!(rate(1).unwrap() < ADJUSTED_WIN_RATE_CENTER, "{rows:?}");
            assert_eq!(
                (rate(2), rows[2].1.tier, rows[2].1.has_enough_games),
                (None, None, true)
            );
            for (key, figures) in read(&one, &field) {
                assert_eq!((figures.adjusted, figures.tier), (None, None), "{key}");
            }
        }

        #[test]
        fn r9123001_the_side_is_a_label_s_last_part_and_a_kind_of_its_own() {
            let label = |modes: &[&str], embiggened: Option<bool>, other_side: Option<bool>| {
                PlayVariant {
                    modes: modes.iter().map(|mode| mode.to_string()).collect(),
                    embiggened,
                    other_side,
                    ..PlayVariant::default()
                }
                .label()
            };
            assert_eq!(label(&[], None, Some(false)), "Your side");
            assert_eq!(
                label(&["deal"], Some(true), Some(true)),
                "deal, Embiggened, Enemy side"
            );
            let kinds = |label: &str| -> Vec<(VariantKind, String)> {
                variant_parts(label)
                    .into_iter()
                    .map(|(kind, key, _)| (kind, key))
                    .collect()
            };
            assert_eq!(
                kinds("deal, Embiggened, Enemy side"),
                [
                    (VariantKind::Side, "otherSide".to_string()),
                    (VariantKind::Embiggen, "embiggened".to_string()),
                    (VariantKind::Mode, "deal".to_string()),
                ]
            );
            assert_eq!(kinds("Your side"), [(VariantKind::Side, "yourSide".to_string())]);
        }

        #[test]
        fn r9123001_a_record_and_a_total_written_before_the_fields_read_as_none() {
            let variant: PlayVariant = serde_json::from_value(json!({ "x": 2 })).unwrap();
            assert_eq!((variant.other_side, variant.activated), (None, None));
            let choices: CardChoices = serde_json::from_value(json!({ "variants": {} })).unwrap();
            assert!(choices.is_empty());
            assert_eq!(serde_json::to_value(&choices).unwrap(), json!({}));
            // Written absent when there is nothing to say, and kept empty for a card with an unused Activate.
            assert_eq!(
                serde_json::to_value(using(vec![])).unwrap(),
                json!({ "activated": [] })
            );
        }
    }
}
