//! ME-CRAFT's wire types (`docs/meditative-set.md` M6 #17, R880–R883): a `craft` answer's recipe, the block
//! price tables and the editor's preview.
//!
//! A recipe is plain data like every `Selection`, serialized as the client writes it (camelCase, absent
//! `Option`s skipped), so it survives a paused state's JSON round trip (§10.6, R113) and names the definition
//! it compiles to (R882). Meditative+ adds the potion frame (M+ #16, #16.1), which the recipe carries
//! (`frame`), and Scratch Pad's canvas (M+ #26), which only the prompt carries (`CraftMode::Scratch`):
//! R1182000 to R1182002. Vainglorious #95 Craft an Item crafts an Item of a kind (`item`), R7768004; Vainglorious+
//! #14 a Field Spell of two chosen effects (`field`), R9663071.

use serde::{Deserialize, Serialize};

use crate::config::FIELD_CRAFT_EFFECTS;
use crate::wire::catalog_types::{CardDef, CardType, KeywordKind, Tag};
use crate::wire::string_union;

string_union! {
    /// R7768004 (VG E18, #95 Craft an Item): the Item kind a crafted Item is, each one of the set's Item tags
    /// ("weapon" is Power).
    pub enum CraftItemKind {
        Consumable = "consumable",
        Utility = "utility",
        Crystal = "crystal",
        Power = "power",
        Defense = "defense",
    }
}

impl CraftItemKind {
    /// Its tag beside `Item`.
    pub fn tag(self) -> Tag {
        match self {
            CraftItemKind::Consumable => Tag::ConsumableItem,
            CraftItemKind::Utility => Tag::UtilityItem,
            CraftItemKind::Crystal => Tag::CrystalItem,
            CraftItemKind::Power => Tag::PowerItem,
            CraftItemKind::Defense => Tag::DefenseItem,
        }
    }

    /// Its name on a prompt's option.
    pub fn label(self) -> &'static str {
        match self {
            CraftItemKind::Consumable => "Consumable",
            CraftItemKind::Utility => "Utility",
            CraftItemKind::Crystal => "Crystal",
            CraftItemKind::Power => "Power",
            CraftItemKind::Defense => "Defense",
        }
    }
}

string_union! {
    /// R9663071 (VG+ #14 J-lease V-Vain EX-plorer): an effect a crafted Field Spell's Activate may do, sized
    /// by the card's Cost (`subsystems::field_craft`); the last four are the Radiant face's.
    pub enum CraftFieldOption {
        BurstingGeyser = "Bursting Geyser",
        LavaStream = "Lava Stream",
        NestingGrounds = "Nesting Grounds",
        RadiantCrystals = "Radiant Crystals",
        RunicInscriptions = "Runic Inscriptions",
        ShiningMoonlight = "Shining Moonlight",
        SnappingPlants = "Snapping Plants",
        EdgeOfTheWorld = "Edge of the World",
        UnendingStampede = "Unending Stampede",
        TreasureTrove = "Treasure Trove",
        MysteriousPortal = "Mysterious Portal",
    }
}

impl CraftFieldOption {
    /// R9663071: one of the "secret extra options" only the Radiant face offers.
    pub fn is_secret(self) -> bool {
        matches!(
            self,
            CraftFieldOption::EdgeOfTheWorld
                | CraftFieldOption::UnendingStampede
                | CraftFieldOption::TreasureTrove
                | CraftFieldOption::MysteriousPortal
        )
    }
}

/// R7768004: a crafted Item kind's frame: the card type it is, the hats it may put effects under and the verbs
/// it may use. The table is in `config.rs`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CraftItemRow {
    pub kind: CraftItemKind,
    pub type_: CardType,
    pub hats: &'static [CraftHatKind],
    pub verbs: &'static [CraftVerb],
}

string_union! {
    /// A hat a recipe may put effects under: a Unit takes `cry`, `death`, `startOfTurn`, `endOfTurn`; a Field
    /// Spell `cry`, `startOfTurn`, `endOfTurn`; a Spell `whenCast`; a Trap exactly one reveal hat (R883); a
    /// Potion `whenCast` alone (R1563008). `activate` stays so an old recipe still reads.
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
    /// R1182000, R1182001, R1563008: the fixed frame, a Potion (M+ #16, cost (1)) or a HUGE Potion (#16.1,
    /// cost (3), five times the points): a statless Spell tagged Potion whose one hat is When cast.
    pub enum CraftFrame {
        Potion = "potion",
        HugePotion = "hugePotion",
    }
}

string_union! {
    /// A `craft` prompt's mode beyond #17's crafter (none): `scratch` is Scratch Pad's canvas (R1182002), the
    /// full budget where #17's has about 20% fewer points (R3043000), without presets, tooltips or hints;
    /// `potion` and `hugePotion` the potion frame (R1182000, R1182001).
    pub enum CraftMode {
        Scratch = "scratch",
        Potion = "potion",
        HugePotion = "hugePotion",
    }
}

impl CraftMode {
    /// The answer's recipe's frame: the potion modes' own, none from scratch.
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

/// A `craft` answer (`Selection::Craft`): the card, within the prompt's point and lines-of-code budgets
/// (R880).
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
    /// R1182000: the recipe's potion frame; absent on #17's and Scratch Pad's, so their JSON, digest and id
    /// are unchanged (R882, D9).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub frame: Option<CraftFrame>,
    /// R7768004: the Item kind of #95's crafted Item; absent on every other recipe, so their JSON, digest and
    /// id are unchanged (R882).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub item: Option<CraftItemKind>,
    /// R9663071: the two effects of VG+ #14's crafted Field Spell, in the order picked; absent on every other
    /// recipe, so their JSON, digest and id are unchanged (R882).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub field: Option<[CraftFieldOption; FIELD_CRAFT_EFFECTS]>,
    /// R10006000: `field`'s effects are one Activate; absent on a recipe from before it, which has one for each.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub one_activate: Option<bool>,
}

impl CraftRecipe {
    /// "Pure Closure": the card's name (R883); a Potion is "Pure Closure Potion", a HUGE one "HUGE Pure
    /// Closure Potion" (R1182000, R1182001).
    pub fn name(&self) -> String {
        match self.frame {
            None => format!("{} {}", self.adjective, self.noun),
            Some(CraftFrame::Potion) => format!("{} {} Potion", self.adjective, self.noun),
            Some(CraftFrame::HugePotion) => format!("HUGE {} {} Potion", self.adjective, self.noun),
        }
    }
}

/// R1563007: the blocks a `craft` prompt offers, Kazakus style (`CRAFT_OFFER_KEYWORDS`, `CRAFT_OFFER_HATS`,
/// `CRAFT_OFFER_VERBS` of them), drawn from the match rng as it opens; its answer may use no other. Scratch
/// Pad's is empty, coding from the whole palette (R1182002).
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

/// A verb price row: `points + per_n × N`, halved (rounded up) when `halve`; `lines` counts a targeted verb's
/// `TargetDecl` line (R883). Serialize only: the table is in `config.rs`.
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

/// A keyword price row: `points`, or `per_n × N` for Armor; `spell` marks those a Spell may take (R883).
/// Serialize only: the table is in `config.rs`.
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

/// A hat price row: the hook's `lines`, the `multiplier` on its effects' points, and the card types that may
/// take it (R883). Serialize only: the table is in `config.rs`.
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

/// The editor's preview (`craft_preview`): the engine's verdict, problems, points and lines against budgets,
/// and the card it would make (R880). The client decides nothing (CLAUDE.md rule 7).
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
