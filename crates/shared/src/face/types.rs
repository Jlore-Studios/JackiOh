//! The face model's types: what a host hands in (`FaceSource`, `LiveCard`, `FaceCall`) and what it gets back
//! (`FaceModel`, the spans of its text), all serde and, behind the `ts` feature, ts-rs (README.md, host
//! contract 2).

use indexmap::IndexMap;
use jackioh_engine::catalog::Complexity;
use jackioh_engine::wire::{
    AttacksView, CardDef, CardElement, CardMark, CardType, Enchantment, HeroicView, Keyword, KeywordKind,
    PreviewValue, PrintedRarity, QuestView, Rarity, SetName, Tag, Tuning,
};
use serde::{Deserialize, Serialize};

/// The reader's language (#711, R711000): the words around a card in its dictionary and every card's name and
/// text from its card table (R1301). English and Simplified Chinese are compiled in; any other reads from the
/// `Language` its host loaded, and in English until it has (R9596000).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
pub enum Locale {
    #[default]
    #[serde(rename = "en")]
    En,
    #[serde(rename = "zh-CN")]
    ZhCn,
    #[serde(rename = "es")]
    Es,
    #[serde(rename = "pt-BR")]
    PtBr,
    #[serde(rename = "id")]
    Id,
    #[serde(rename = "zh-TW")]
    ZhTw,
    #[serde(rename = "ko")]
    Ko,
    #[serde(rename = "th")]
    Th,
    #[serde(rename = "vi")]
    Vi,
    #[serde(rename = "tr")]
    Tr,
    #[serde(rename = "ja")]
    Ja,
    #[serde(rename = "fr")]
    Fr,
    #[serde(rename = "de")]
    De,
    #[serde(rename = "it")]
    It,
    #[serde(rename = "ru")]
    Ru,
}

impl Locale {
    /// What stands between a keyword and its number: a space ("Armor 2"), and in Chinese, either script, nothing.
    pub fn number_space(self) -> &'static str {
        match self {
            Locale::ZhCn | Locale::ZhTw => "",
            _ => " ",
        }
    }
}

// ---- the spans a face's text is made of

/// Which way a moved number went for the card's controller (B3.4, R386).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub enum Way {
    Better,
    Worse,
}

/// One entry of the keyword glossary (SPEC §6), in the reader's words; `tip`: whether it prints at all.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct GlossaryEntry {
    pub id: String,
    pub label: String,
    pub rule: String,
    /// The spec section it states: "§5.2", "§6.1" to "§6.3", or for Jlore Jlards' counts "§19.3" or "§19.4".
    pub section: String,
    /// The name of its row in the spec's §6 table, where that is not `id`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub row: Option<String>,
    /// R5722000: false for a term that prints bold with no tooltip and no glossary line
    /// (`data/glossary.json`'s `"tip": false`); absent on the wire means true.
    #[serde(default = "default_tip")]
    pub tip: bool,
}

/// A glossary entry has a tooltip unless its row says otherwise (R5722000).
fn default_tip() -> bool {
    true
}

/// A stretch of a face's text, final and in the reader's words. A client maps each kind to its own markup and
/// decides nothing; a span that wraps others (`card`, `mark`) holds them in `children`, already nested.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Span {
    /// Plain words.
    Text { text: String },
    /// A glossary term, printed in bold, with its entry (R2098000); it may hold a moved number ("Armor 3").
    Keyword {
        entry: GlossaryEntry,
        children: Vec<Span>,
    },
    /// A number the view moved off its printed value (B3.4, R386): `way` is better or worse for the
    /// controller, `printed` the printed value, `title` the words that say so; R8393000's `spellDamage`.
    Number {
        text: String,
        key: String,
        printed: i32,
        way: Way,
        title: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        spell_damage: Option<i32>,
    },
    /// A name that points at another card (R279), printed face `radiant` or base.
    Card {
        def_id: String,
        radiant: bool,
        children: Vec<Span>,
    },
    /// Words a Radiant face prints that its base face does not (R277).
    Mark { children: Vec<Span> },
    /// What a card's formula comes to now (R280), after its label: `text` is how it prints ("{3}"), `value`
    /// the bare number or word, `title` its explanation.
    Value {
        text: String,
        value: String,
        label: String,
        title: String,
    },
}

/// Text with its spans: `full` is the plain words (what a client measures and keys on), `spans` the same
/// words as a face prints them, with the formula values of R280 where they stand.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct RichText {
    pub full: String,
    pub spans: Vec<Span>,
    /// The same words as `spans` with no card reference, for a client that cannot find the cards `spans`
    /// names. Absent when `spans` holds no reference.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub unlinked: Option<Vec<Span>>,
}

// ---- what a host hands in

/// A card's definition by id, for the ones the catalog does not hold: a match-made card (R77, R102, R179).
pub type DefMap = IndexMap<String, CardDef>;

/// The power a #98 Heroic Power rolled (R43, R243), by the name the view gives it (R103).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct RolledPower {
    pub name: String,
}

/// R2321000: a count a card on the field keeps on a Unit, by the name of the card keeping it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct NamedTally {
    pub name: String,
    pub value: i32,
    pub goal: i32,
}

/// R1852005, R2249000: one Starship Piece fused into a Starship, on the face it fused on; R5050000, one piece of
/// gear a unit holds.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct StarshipPieceRef {
    pub def_id: String,
    pub radiant: bool,
}

/// B3.1, R383: a card standing in a unit zone as a Unit, and where an "Animated on your turn" card goes
/// back to (a backrow lane).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct AnimatedFace {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub home: Option<i32>,
}

/// R1839000, R1839001: a Dormant card, `turns` its countdown or null for none.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct DormantFace {
    pub turns: Option<i32>,
}

/// R1852000, R1852004: the card is a Starship: its piece count, the name it took as it launched (null
/// while Dormant), printed in place of its own, and its pieces, oldest first.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct StarshipIn {
    pub pieces: i32,
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub list: Option<Vec<StarshipPieceRef>>,
}

/// B5 E14, R399: the Spell a copier has the text of, with its definition and the numbers it reads.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct CopiesIn {
    pub def: CardDef,
    pub radiant: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub params: Option<IndexMap<String, i32>>,
}

/// A hand Unit's stats as they stand (R243, `CardView.attack` and `.health`).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct HandStats {
    pub attack: i32,
    pub health: i32,
}

/// What a game adds to a face (R243); its presence makes a face one in play. Every field is what the view
/// says about the card (CLAUDE.md rule 7); the states are R385, R404, R437, R752, R943, R980, R1174000,
/// R1848000 and R3536005.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct InPlay {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub heroic: Option<HeroicView>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub hand_stats: Option<HandStats>,
    /// B5 E38, R1438: a hand card's keywords as the view gives them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub hand_keywords: Option<Vec<Keyword>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub vanilla: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub power: Option<RolledPower>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub label: Option<String>,
    /// R8566010: which of its printed effects a card fixed as it was made holds (`CardView.stamped`'s
    /// `effect`, R5865304), so its face prints that one alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub fixed_effect: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub preview: Option<Vec<PreviewValue>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub params: Option<IndexMap<String, i32>>,
    /// R5865303: the numbers the card was made with (`CardView.stamped`); a card that prints them words them
    /// (`stamped.rs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub stamped: Option<IndexMap<String, i32>>,
    /// R8393000: `CardView.spell_damage`, kept out of `params`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub spell_damage: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub brittle: Option<i32>,
    /// #2437: the card lies in a hand, the one zone its Temporary counts in (R637).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub in_hand: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub element: Option<CardElement>,
    /// R7771000: its rank while a ranked Field Spell stands, as the view gives it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub rank: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub tuning: Option<Tuning>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub enchantments: Option<Vec<Enchantment>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub animated: Option<AnimatedFace>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub berserk: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub frozen: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub dormant: Option<DormantFace>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub frozen_forever: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub starship: Option<StarshipIn>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub created: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub evolved: Option<bool>,
    /// R1956001: the card that generated the viewer's own Created card.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub created_by: Option<String>,
    /// R8748000: `CardView.maker`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub maker: Option<String>,
    /// R9534000: the version of a past card drawn under its card's own id, a prompt option's, whose key names
    /// it; any other past card's is in its id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub past: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub marks: Option<Vec<CardMark>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub quest: Option<QuestView>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub copies: Option<CopiesIn>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub grants: Option<Vec<String>>,
    /// R9659001: the attacks left, of a unit with more than one a turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub attacks: Option<AttacksView>,
    /// R849000: why the viewer's own unit cannot attack now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub attack_reason: Option<String>,
    /// R3821000: why the viewer's own unit cannot switch now, absent where it repeats the attack reason.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub switch_reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub tallies: Option<Vec<NamedTally>>,
    /// R979000: why a card in the viewer's own hand (or, R1571000, graveyard) cannot be played now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub play_reason: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct LiveStats {
    pub attack: i32,
    pub health: i32,
    pub max_health: i32,
    pub keywords: Vec<Keyword>,
}

/// What a face is made from: a catalog definition and, in a game, the view's account of it. A face with no
/// `in_play` is the card as printed (SPEC §10.10).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct FaceSource {
    pub def_id: String,
    /// The definition. Absent: the catalog's, else the view's match-made ones, else the card is drawn by its id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub def: Option<CardDef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub name: Option<String>,
    #[serde(default, rename = "type", skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub type_: Option<CardType>,
    pub radiant: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub live_cost: Option<i32>,
    /// R1181003: `CardView.embiggenCost`, what a play of the Embiggened version costs now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub live_embiggen_cost: Option<i32>,
    /// R1848003: `CardView.fixedX`, the X an X-cost card is set at.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub fixed_x: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub live: Option<LiveStats>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub in_play: Option<InPlay>,
    /// ME-CN, R1301: the view says the card is Chinese, whatever the reader's language.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub chinese: Option<bool>,
    /// MD-B15, R923: the view's tags where they differ from the definition's (a granted tag).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub tags: Option<Vec<Tag>>,
}

// ---- what a face is

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub enum CostTone {
    Base,
    Down,
    Up,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct FaceCost {
    pub text: String,
    /// `data-cost`: the live number when there is one, else `text`.
    pub value: String,
    pub tone: CostTone,
    /// The embiggen price, shown small beside the gem: the view's `embiggenCost` wherever it gives one
    /// (R5109001), else the printed one while the gem shows the base price; null otherwise.
    pub alt: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub enum StatTone {
    Base,
    Buffed,
    Reduced,
    Damaged,
}

/// R277: on a printed Radiant face, which stats it raised over the base face's.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct Grew {
    pub attack: bool,
    pub health: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct FaceStats {
    pub attack: i32,
    pub health: i32,
    pub max_health: i32,
    pub attack_tone: StatTone,
    pub health_tone: StatTone,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub grew: Option<Grew>,
}

/// One change Degrade, Upgrade or KY's Constant made to a card, in a player's words ("+2 Attack").
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum TuneChange {
    Stat {
        stat: String,
        delta: i32,
        way: Way,
    },
    Keyword {
        keyword: String,
        added: bool,
        way: Way,
    },
    Count {
        key: String,
        delta: i32,
        way: Way,
    },
    Number {
        key: String,
        printed: i32,
        value: i32,
        way: Way,
    },
    Set {
        key: String,
        value: i32,
    },
}

/// The card as a whole: every change better, every change worse, or a mix (or a number set outright).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub enum TuneVerdict {
    Upgraded,
    Degraded,
    Tuned,
}

/// B3.4, R386: what changed on a card, from its view's `tuning` and `params` against its printed face.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct FaceTuning {
    pub verdict: TuneVerdict,
    pub glyph: String,
    pub word: String,
    pub changes: Vec<TuneChange>,
    pub change_words: Vec<String>,
    pub summary: String,
    /// The stat pips: which way each stat was tuned; absent for a stat no change moved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub attack: Option<Way>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub health: Option<Way>,
    pub added: Vec<Keyword>,
    pub removed: Vec<KeywordKind>,
}

/// A keyword chip a tuned face prints at the foot of its rules box: "+Rush", struck "−Taunt" (R386).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct TuningChip {
    pub sign: String,
    pub text: String,
    pub added: bool,
    pub title: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct TagChip {
    /// The tag, or "All Tribes" for a card with every tribal tag (R1382).
    pub tag: String,
    /// What the chip prints: `full`, or its short form on a row of `TAG_SHORT_FROM_CHIPS` or more (R5375000).
    pub text: String,
    pub full: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct StarshipFace {
    pub pieces: i32,
    pub launched: bool,
    pub list: Vec<StarshipPieceRef>,
    pub term: Option<GlossaryEntry>,
}

/// R5050000, R9157000: what was fused into a card (`fused.rs` `equipped_of`), listed as a Starship's pieces
/// (R2249000).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct EquippedFace {
    pub host: String,
    /// The cards fused into it, oldest first, each on the face it reads on (R469).
    pub list: Vec<StarshipPieceRef>,
    /// Every one is gear, a Miner or a Weapon: the list is headed Equipped, else Fused.
    pub gear: bool,
    pub term: Option<GlossaryEntry>,
}

/// B5 E14, R511: the Spell a copier's text is now.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct Copying {
    pub def_id: String,
    pub name: String,
    pub radiant: bool,
}

/// A card a face's text names (R279): the printed face the hover preview shows beside it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct Mention {
    pub def_id: String,
    pub radiant: bool,
}

/// R2521009: what a Resource sells for on one face, its least and its most.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct FaceCredits {
    pub min: i32,
    pub max: i32,
}

/// Which badge a state is (SPEC §10.8): the rail draws what ends the card first, then what it is doing.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub enum StateBadgeKind {
    Brittle,
    Temporary,
    Quest,
    QuestStage,
    Tuned,
    ReturnAfterResolve,
    CastOnDraw,
    TargetEnemies,
    SwapsBook,
    Trace,
    CastOnDiscard,
    DisenchantDiscount,
    Overload,
    Bind,
    Animated,
    Berserk,
    Frozen,
    Dormant,
    Starship,
    Created,
    Past,
    Evolved,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub enum BadgeIcon {
    Brittle,
    ReturnHand,
    CastOnDraw,
    Target,
    Cog,
    Sword,
    Chains,
}

/// A per-card state a face draws beside its printed text (SPEC §10.8): a badge and an inspect line.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct StateBadge {
    pub kind: StateBadgeKind,
    pub text: Option<String>,
    pub icon: Option<BadgeIcon>,
    pub words: String,
    pub data: IndexMap<String, String>,
}

/// R2450000: what a Quest card's rules box prints, and whether it is less than the whole text.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct QuestBox {
    pub text: RichText,
    pub less: bool,
}

/// R8395000: a Heroic option: its mode string, printed name and words.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct HeroicOption {
    pub key: String,
    pub name: String,
    pub words: String,
}

/// What a card face prints (https://github.com/Jlore-Studios/JackiOh/blob/6d2a8ce687c8b72771ce77d1dd2c4516ea3f955f/docs/polish/6-cards.md, Surface B), final and in the reader's words, computed
/// from a catalog definition and the view. A client lays it out and decides nothing.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct FaceModel {
    pub def_id: String,
    /// False when no catalog def was available (the unknown-card fallback).
    pub known: bool,
    pub name: String,
    #[serde(rename = "type")]
    pub type_: CardType,
    pub tags: Vec<Tag>,
    pub rarity: Option<Rarity>,
    /// B2.5, R503: the rarity a token prints, which its frame shows in place of Token's. Display only.
    pub printed_rarity: Option<PrintedRarity>,
    pub token: bool,
    pub index: Option<String>,
    pub set: Option<SetName>,
    pub radiant: bool,
    pub cost: FaceCost,
    /// Units only: live when `live` was given, else the printed face; null for non-units and unknown stats.
    pub stats: Option<FaceStats>,
    /// What the rules box prints in full; on a Radiant face the stretches the base text lacks are `mark`s.
    pub text: RichText,
    /// A short form of the text for a box that cannot hold it (#814, #1017): the card's own, or a Quest's
    /// one stage (R2450000). Absent when the face prints its whole text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub short: Option<RichText>,
    /// The Summit's header and next Ascent line (#814), for a board that gives its level.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub summit: Option<RichText>,
    pub ascent: Option<i32>,
    /// The face's text is longer than any box holds, so it clamps (#1017): its short form is the whole text.
    pub clamp: bool,
    pub has_short_form: bool,
    /// R5693000: the card's long description (`long.rs`), filled and marked as `text` is. Only on a
    /// collection face printing the build's catalog text, in the reader's language.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub long: Option<RichText>,
    pub quest_box: Option<QuestBox>,
    pub refs: Vec<String>,
    /// R279: the cards the text names, in first-named order, each once and the card itself left out.
    pub mentions: Vec<Mention>,
    pub values: Vec<PreviewValue>,
    /// Live keywords when `live` was given, a hand card's as the view gives them, else the printed face's.
    pub keywords: Vec<Keyword>,
    pub keyword_words: Vec<String>,
    /// What joins a list of keywords in the face's words: ", ", or "，" on a Chinese face.
    pub keyword_join: String,
    pub in_play: bool,
    pub vanilla: bool,
    pub gained: Vec<Keyword>,
    pub gained_line: RichText,
    /// ME-GRANT, R1107: the Death abilities other cards granted the unit, each on its own line.
    pub grants: Vec<RichText>,
    /// The collection's text for this face when the face in play prints something else.
    pub printed: Option<RichText>,
    pub brittle: Option<i32>,
    pub temporary: Option<i32>,
    pub element: Option<CardElement>,
    /// R7771000: the rank badge's number, while a ranked Field Spell stands.
    pub rank: Option<i32>,
    pub tuning: Option<FaceTuning>,
    pub tuning_chips: Vec<TuningChip>,
    pub enchantments: Vec<Enchantment>,
    pub animated: Option<AnimatedFace>,
    pub berserk: bool,
    pub frozen: bool,
    pub dormant: Option<DormantFace>,
    pub frozen_forever: bool,
    pub starship: Option<StarshipFace>,
    /// R5050000, R9157000: a card others were fused into, as a Starship lists its pieces: the card it still
    /// is, whose text the face prints, and what went in; absent otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub equipped: Option<EquippedFace>,
    /// R3337001: the code of the board an Anomaly Found! in play holds (its label, R2247000), whose picture
    /// its art draws; absent otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub anomaly: Option<String>,
    pub created: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub created_by: Option<String>,
    /// R9534000: the version a past card is, which `name` ends with; absent on a card that is up to date.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub past: Option<String>,
    pub loc: Option<i32>,
    /// R5558000: the card's complexity level by R1846000's code lines, live from complexity_of; None where it is None.
    pub complexity: Option<Complexity>,
    pub credits: Option<FaceCredits>,
    pub credits_line: String,
    pub marks: Vec<CardMark>,
    pub quest: Option<QuestView>,
    pub copying: Option<Copying>,
    /// The type line in the face's words: "Unit", "Token Unit", on a Chinese face "衍生物单位" (R1177001).
    pub type_line: String,
    /// The frame's tags, "All Tribes" for every tribal tag (R1382), short on a crowded row (R5375000).
    pub tag_chips: Vec<TagChip>,
    pub badges: Vec<StateBadge>,
    /// The glossary entries the face names: its text's terms, then its keywords, then its states'.
    pub glossary: Vec<GlossaryEntry>,
    /// R8395000: the options its text does not print, in the order printed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub heroic_options: Option<Vec<HeroicOption>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub chinese: Option<bool>,
    /// R711000: the view flagged the card Chinese (R1301), as opposed to a Chinese reader's own language.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub flagged: Option<bool>,
    /// R1301: on a Chinese face, the name the English face prints, which picks the art's motif (R503).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub english_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub english_text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub attacks: Option<AttacksView>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub attack_reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub switch_reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub tallies: Option<Vec<NamedTally>>,
    /// R979000: in play, why a card in the viewer's own hand (or graveyard) cannot be played now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub play_reason: Option<String>,
}
