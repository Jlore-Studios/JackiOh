//! ME-CRAFT's wire types (Meditative #17, `docs/meditative-set.md` M6 #17, R880–R883): the recipe a `craft`
//! prompt's answer carries, the block price tables and the editor's preview.
//!
//! A recipe is plain data, like every `Selection`: it serializes as the client writes it (camelCase, every
//! `Option` skipped when absent), so it survives a paused state's JSON round trip (§10.6, R113) and names
//! the transient definition it compiles to (R882).
//!
//! Meditative+ (#1182) adds two modes on the same prompt: the potion frame of M+ #16 and #16.1, which the
//! recipe carries (`frame`), and Scratch Pad's canvas (M+ #26), which only the prompt carries
//! (`CraftMode::Scratch`): R1182000 to R1182002.

use serde::{Deserialize, Serialize};

use crate::wire::catalog_types::{CardDef, CardType, KeywordKind};
use crate::wire::string_union;

string_union! {
    /// One hat a recipe may put an effect under. A Unit takes `cry`, `death`, `startOfTurn` and `endOfTurn`;
    /// a
    /// Field Spell `cry`, `startOfTurn` and `endOfTurn`; a Spell `whenCast`; a Trap exactly one reveal hat
    /// (R883). A Potion takes `whenCast` alone (R1563008); `activate` stays so an old recipe still reads.
    pub enum CraftHatKind {
        Cry = "cry",
        Death = "death",
        StartOfTurn = "startOfTurn",
        EndOfTurn = "endOfTurn",
        WhenCast = "whenCast",
        OpponentPlaysUnit = "opponentPlaysUnit",
        OpponentPlaysSpell = "opponentPlaysSpell",
        OpponentAttacks = "opponentAttacks",
        Activate = "activate",
    }
}

string_union! {
    /// R1182000, R1182001, R1563008: the fixed frame a recipe is crafted in, a Potion (Meditative+ #16, cost
    /// (1)) or a HUGE Potion (#16.1, cost (3), five times the points): a Spell tagged Potion, no stats, whose
    /// one hat is When cast. Meditative #17's crafter carries none.
    pub enum CraftFrame {
        Potion = "potion",
        HugePotion = "hugePotion",
    }
}

string_union! {
    /// What a `craft` prompt asks for beyond #17's free crafter (no mode): `scratch` is Scratch Pad's canvas
    /// (R1182002), the crafter's whole budget where #17's has about 20% fewer points (R3043000), with no
    /// presets, tooltips or hints; `potion` and `hugePotion` the potion frame (R1182000, R1182001).
    pub enum CraftMode {
        Scratch = "scratch",
        Potion = "potion",
        HugePotion = "hugePotion",
    }
}

impl CraftMode {
    /// The frame the answer's recipe must carry: the potion modes' own, none from scratch.
    pub fn frame(self) -> Option<CraftFrame> {
        match self {
            CraftMode::Scratch => None,
            CraftMode::Potion => Some(CraftFrame::Potion),
            CraftMode::HugePotion => Some(CraftFrame::HugePotion),
        }
    }
}

string_union! {
    /// One effect verb a recipe may use: the effects-library call the block becomes (R883).
    pub enum CraftVerb {
        DamageTarget = "damageTarget",
        DamageEnemyHero = "damageEnemyHero",
        DamageRandomEnemy = "damageRandomEnemy",
        DamageEachEnemy = "damageEachEnemy",
        HealTarget = "healTarget",
        HealYourHero = "healYourHero",
        HealYourSide = "healYourSide",
        Draw = "draw",
        GainMana = "gainMana",
        GainArmor = "gainArmor",
        SummonRush = "summonRush",
        SummonFelinor = "summonFelinor",
        SummonSheep = "summonSheep",
        BuffTarget = "buffTarget",
        BuffYourUnits = "buffYourUnits",
        GrantKeyword = "grantKeyword",
        Destroy = "destroy",
        Bounce = "bounce",
        AddRandom = "addRandom",
        Discover = "discover",
        OpponentDiscards = "opponentDiscards",
        BuffRandomCard = "buffRandomCard",
        NerfRandomEnemyCard = "nerfRandomEnemyCard",
        LockRandomZone = "lockRandomZone",
    }
}

/// One keyword block: the keyword and, for Armor, its N. Every other keyword takes no N (R883).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct CraftKeyword {
    pub kind: KeywordKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub n: Option<i32>,
}

/// One effect block: the verb and, where it takes one, its N, keyword (`grantKeyword`) or card type.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct CraftEffect {
    pub verb: CraftVerb,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub n: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub keyword: Option<KeywordKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub card_type: Option<CardType>,
}

/// One hat and the effects snapped beneath it, in order.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct CraftHat {
    pub hat: CraftHatKind,
    pub effects: Vec<CraftEffect>,
}

/// What a `craft` prompt's answer carries (`Selection::Craft`): the card, within the prompt's point and
/// lines-of-code budgets (R880).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct CraftRecipe {
    pub cost: i32,
    #[serde(rename = "type")]
    pub type_: CardType,
    pub adjective: String,
    pub noun: String,
    pub attack: i32,
    pub health: i32,
    pub keywords: Vec<CraftKeyword>,
    pub echo: i32,
    pub hats: Vec<CraftHat>,
    /// R1182000: the potion frame the recipe is crafted in. Absent on #17's and Scratch Pad's recipes, so
    /// their
    /// JSON, digest and id are as before the field existed (R882, D9).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub frame: Option<CraftFrame>,
}

impl CraftRecipe {
    /// "Pure Closure": the card's name (R883); a Potion is "Pure Closure Potion", a HUGE one "HUGE Pure
    /// Closure
    /// Potion" (R1182000, R1182001).
    pub fn name(&self) -> String {
        match self.frame {
            None => format!("{} {}", self.adjective, self.noun),
            Some(CraftFrame::Potion) => format!("{} {} Potion", self.adjective, self.noun),
            Some(CraftFrame::HugePotion) => format!("HUGE {} {} Potion", self.adjective, self.noun),
        }
    }
}

/// R1563007: the blocks a `craft` prompt offers, Kazakus style: `CRAFT_OFFER_KEYWORDS`, `CRAFT_OFFER_HATS`
/// and `CRAFT_OFFER_VERBS`, drawn from the match rng as it opens, and the only blocks its answer may use.
/// Scratch Pad's carries none: it codes from the whole palette (R1182002).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash, Default)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct CraftOffer {
    pub keywords: Vec<KeywordKind>,
    pub hats: Vec<CraftHatKind>,
    pub verbs: Vec<CraftVerb>,
}

/// One row of the verb price table: `points + per_n × N`, halved (rounded up) when `halve`; `lines` counts
/// the `TargetDecl` line a targeted verb adds (R883). Serialize only: the table lives in `config.rs`.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct CraftVerbPrice {
    pub verb: CraftVerb,
    pub points: i32,
    pub per_n: i32,
    pub halve: bool,
    pub lines: i32,
    pub targeted: bool,
    pub takes_n: bool,
}

/// One row of the keyword price table: `points`, or `per_n × N` for Armor. `spell` marks the keywords a
/// Spell may take (R883). Serialize only: the table lives in `config.rs`.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct CraftKeywordPrice {
    pub kind: KeywordKind,
    pub points: i32,
    pub per_n: i32,
    pub spell: bool,
}

/// One row of the hat price table: `lines` for the hook, `multiplier` on its effects' points, and the card
/// types that may take it (R883). Serialize only: the table lives in `config.rs`.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct CraftHatPrice {
    pub hat: CraftHatKind,
    pub lines: i32,
    pub multiplier: i32,
    #[cfg_attr(feature = "ts", ts(as = "Vec<CardType>"))]
    pub types: &'static [CardType],
}

/// What the editor shows (`craft_preview`): the engine's verdict on the recipe, its problems, points and
/// lines against budgets, and the card it would make (R880). The client decides nothing (CLAUDE.md rule 7).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct CraftPreview {
    pub valid: bool,
    pub reasons: Vec<String>,
    pub points: i32,
    pub points_budget: i32,
    pub loc: i32,
    pub loc_budget: i32,
    pub def: CardDef,
}
