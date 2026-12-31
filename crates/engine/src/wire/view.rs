//! What a player may see (SPEC §10.8), which the client renders and nothing else; part 1's type freeze
//! (SURFACE §6.4). serde cannot tag on a boolean, so `BackrowView` (`faceDown`) and `PendingView` (`forYou`)
//! are each an enum of two structs carrying it, read first so a malformed member is an error, never the other
//! member.

use indexmap::IndexMap;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};

use crate::geometry::BlackHole;
use crate::jlards::{BoughtCard, NextBuy, PileKind};
use crate::state::{BoardPlace, DuosLife, MarketShop, Slumber, StarshipMemory};
use crate::wire::actions::{ActionBody, RevealAt};
use crate::wire::catalog_types::{
    CardDef, CardElement, CardType, Keyword, KeywordKind, PlayerId, PromptKind, Rarity, Row, Tag, ZoneName,
    ZoneRef,
};
use crate::wire::craft::CraftRecipe;
use crate::wire::events::{GameEvent, GameResult, Position, SecretChoice, StarscapeReward, TuningChange};
use crate::wire::string_union;

string_union! {
    /// The phase of a game (§2, `GameState.phase`, `PlayerView.phase`).
    pub enum Phase {
        Setup = "setup",
        Mulligan = "mulligan",
        Start = "start",
        Main = "main",
        End = "end",
        Over = "over",
    }
}

/// R3548001: what of a Woozy-stamped card its owner's view blurs (a word of its name, its cost, attack,
/// health or a keyword kind), for the client to render (CLAUDE.md rule 7).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum WoozyBlur {
    Name { word: i32 },
    Cost,
    Attack,
    Health,
    Keyword { keyword: KeywordKind },
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct CardView {
    pub instance_id: String,
    pub def_id: String,
    pub radiant: bool,
    /// ME-CN, R1301: shown in Chinese; only on a card the viewer may read, never `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub chinese: Option<bool>,
    /// MD-B6, R943: minted after deckbuilding; only on a card the viewer may read, never `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub created: Option<bool>,
    /// R1956001: on the viewer's own Created card, the catalog id of the generator it is dressed as.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub created_by: Option<String>,
    /// R8748000: the id of the card that made this one, where the viewer could read it as it did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub maker: Option<String>,
    /// R3536005: evolved or marked to enter evolved; only on a card the viewer may read, never `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub evolved: Option<bool>,
    /// Cost as it stands now (§6.3 Cost, R65); "X" cards show 0 until X is chosen.
    pub cost: i32,
    /// R81, §10.8: on an "A embiggen B" card in the viewer's own hand, its embiggen price now (§10.5 step 1);
    /// `cost` is the normal one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub embiggen_cost: Option<i32>,
    /// R2268000, §10.8: on the viewer's own hand card asking a Tribute (§6.3 "Tribute X"), the X it asks now:
    /// printed, Nerfed or Buffed (R386), less its owner's Floats (R1841003). Absent at 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub tribute: Option<i32>,
    /// R9762003: on the viewer's own hand card that is GIGA and wide (R9762000), so its landing is drawn over
    /// its whole side; never `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub wide: Option<bool>,
    /// R243: the viewer's own Unit hand card's stats: its printed face (radiant or fused) plus permanent
    /// buffs gained in hand (§10.4 layers 1, 3 and 4).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub attack: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub health: Option<i32>,
    /// R243, R43, R151: the power a #98 in hand rolled, by name, as four of its eight powers share a cost.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub power: Option<String>,
    /// R2247000: the word ("FO") the viewer's own hand card shows for its text, from its memory
    /// (`effects::CARD_LABEL_KEY`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub label: Option<String>,
    /// R195, §10.8: the yellow glow, only on the viewer's own card whose printed condition holds now; never
    /// `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub condition_active: Option<bool>,
    /// R667, §10.8: Classic #87's warning, only on the viewer's own hand card a readable field card would
    /// counter at every price it could be played at now; never `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub countered_on_play: Option<bool>,
    /// R10176000, §10.8: Stinkyscape #37's warning, only on the viewer's own hand card a readable field card
    /// would Allure at every price it could be played at now; never `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub allured_on_play: Option<bool>,
    /// R1844001, §10.8: the Pareto hint (Stinkyscape #147), only on the viewer's own hand card the judge
    /// calls optimal now while the hint shows; never `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub pareto_optimal: Option<bool>,
    /// R9663091, §10.8: the perfect target (VG+ #2) of the viewer's own hand card now, an instance id or
    /// `hero-<player>`; the client lights it while the card is played.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub perfect_target: Option<String>,
    /// R979000, §10.8: why the viewer's own hand card (R1571000: or a graveyard card a permission admits)
    /// cannot be played now, like `UnitView.attack_reason` (R849000). Only while they may act and
    /// `legal_actions` lists no play of it; never empty, so other views are unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub play_reason: Option<String>,
    /// R1838000, §10.8: why the viewer's own Tradable hand card cannot be Traded now, like `play_reason`;
    /// only while they may act and `legal_actions` lists no `trade` of it. Never empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub trade_reason: Option<String>,
    /// R2574000, §10.8: the viewer's own hand card is Tradable (by face, granted keyword or aura); only in a
    /// live game, never `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub tradable: Option<bool>,
    /// R9663030, §10.8: the viewer's own hand Unit may attack from the hand now, `legal_actions` listing the
    /// attacks; never `false`. The client draws an aura around it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub attacks_from_hand: Option<bool>,
    /// R7760020, §10.8: why the viewer's own hand card with Disenchant cannot be Disenchanted now, like
    /// `trade_reason`; only while they may act and `legal_actions` lists no `disenchant` of it. Never empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub disenchant_reason: Option<String>,
    /// R7760020, §10.8: the viewer's own hand card has Disenchant (by face, granted keyword or aura); only in a
    /// live game, never `false`. The client offers its drag to the graveyard by it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub disenchantable: Option<bool>,
    /// R7760000, §10.8: the viewer has spent this own hand card's Once Per Game, so its marked effect will not
    /// happen. Never `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub once_per_game_spent: Option<bool>,
    /// R90, §10.8: R90's bound dropped choice combinations from this own hand card's plays in `legalActions`,
    /// whose first plays still offer every pick. Never `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub choices_truncated: Option<bool>,
    /// R280, §10.8: the card's formula values now, one per labeled number its `preview` hook returns. Only on
    /// a card the viewer may read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub preview: Option<Vec<PreviewValue>>,
    /// R7203050, §10.8: on the viewer's own hand card, the board each set of choices declared with its play
    /// would leave, one per set its `mode_preview` hook returns.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub mode_preview: Option<Vec<ModePreview>>,
    /// R8688001: on the viewer's own card, the card each declared mode stands for (`Script.mode_cards`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub mode_cards: Option<IndexMap<String, ModeCardView>>,
    /// R8393000: absent at 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub spell_damage: Option<i32>,
    // ---- B2.7, B3, B5 ----
    /// B2.7: the card's type now, only where it differs from its definition's.
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub type_: Option<CardType>,
    /// MD-B15, R923: the card's tags if not its definition's, granted ones included (R1176000).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub tags: Option<Vec<Tag>>,
    /// B3.3, R385: the card's Brittle count, if it has one and the viewer may read it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub brittle: Option<i32>,
    /// R980: the card's element (Meditative #40), if the viewer may read it and a Feng Shui acts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub element: Option<CardElement>,
    /// B3.4, R386: the card's declared numbers now, by key, for the face's `{key}`s.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub params: Option<IndexMap<String, i32>>,
    /// B3.4, R386: what Degrade and Upgrade changed on the card, if the viewer may read it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub tuning: Option<Tuning>,
    /// B5 E39: the enchantments riding the card.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub enchantments: Option<Vec<Enchantment>>,
    /// B5 E38, R243: the keywords the viewer's own hand card will carry onto the field, where not its face's
    /// printed ones.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub keywords: Option<Vec<Keyword>>,
    /// R437: the marks on the card (an effect aimed at it, waiting), on both views.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub marks: Option<Vec<CardMark>>,
    /// B3.2, R384: the card's Activate abilities, on its controller's view of it on the field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub activations: Option<Vec<ActivationView>>,
    /// B5 E33, R404: Classic #90's quests, progress, rewards and held auras, on every field view of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub quest: Option<QuestView>,
    /// B5 E14, R399, R243: the Spell whose text a copier has now, its numbers as read here (R386), on its
    /// owner's view in hand and both views while it resolves; the card keeps its own name, cost and type.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub copies: Option<CopiedTextView>,
    /// R1848003: the X an X-cost card is set at (its price and the X it is played for), printed for X. Only
    /// on a card the viewer may read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub fixed_x: Option<i32>,
    /// R5865303, R5865304: the numbers printed on it when it was made (`CardInstance.stamped`). Only on a card
    /// the viewer may read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub stamped: Option<IndexMap<String, i32>>,
    /// R3548001: what the owner's Woozy stamp blurs, on their view alone; sent under the old name (R5181000).
    #[serde(rename = "tipsyBlur", default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub woozy_blur: Option<WoozyBlur>,
    /// R5865401, R5865403: its Mighty terms and progress, and its options.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub heroic: Option<HeroicView>,
    /// R7771000: its rank (VG #209 to #213), while a ranked Field Spell stands and once drawn; only on a card the
    /// viewer may read, a Unit's with its BOOSTs and shifts. The client draws it as a badge.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub rank: Option<i32>,
}

/// One reward on offer, or one aura held, as `QuestView` lists it: `{ id, text }`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct QuestItemView {
    pub id: String,
    pub text: String,
}

/// One open quest as `QuestView.open` lists it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct QuestOpenView {
    pub id: String,
    pub text: String,
    pub progress: i32,
    pub goal: i32,
    pub rewards: Vec<QuestItemView>,
    /// R1854002: the cost a "play a card that costs …" goal needs, if the quest card holds one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub cost: Option<i32>,
}

string_union! {
    /// R1854000: where a staged quest's line stands with one of its stages.
    pub enum QuestStageState {
        Done = "done",
        Current = "current",
        Upcoming = "upcoming",
    }
}

/// R1854000, §10.8: one stage of a staged quest, public: name, state, goals (the drawn one once open, else
/// every candidate), reward text and, while the line waits on it, the turns left (R1854004).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct QuestStageView {
    pub name: String,
    pub state: QuestStageState,
    pub goals: Vec<String>,
    pub reward: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub hear_back: Option<i32>,
}

/// B5 E33, R404, §10.8: a quest line on the board: each open quest's text, progress ("1/2") and rewards, and
/// `auras` held while the card stays. R1854000: a staged line adds its stages.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct QuestView {
    pub open: Vec<QuestOpenView>,
    pub auras: Vec<QuestItemView>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub stages: Option<Vec<QuestStageView>>,
}

/// B5 E14, R399: what a copier's text is now (`CardView.copies`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct CopiedTextView {
    pub def_id: String,
    pub radiant: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub params: Option<IndexMap<String, i32>>,
}

/// B3.4, R386: the lasting changes Degrade, Upgrade and KY's Constant made to one card, kept in every zone
/// (R78 does not reset it), cost's as `costMod`: `x` steps numbered keywords or X, `numbers` declared
/// numbers, `set` sets either outright over steps, `taken` holds End Times' cuts since its last use
/// (R4828000), `luckCancelled` what Lucky and Unlucky cancelled off the face (R6554000).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct Tuning {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub attack: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub health: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub add_keywords: Option<Vec<Keyword>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub remove_keywords: Option<Vec<KeywordKind>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub x: Option<IndexMap<String, i32>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub numbers: Option<IndexMap<String, i32>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub set: Option<IndexMap<String, i32>>,
    /// R4828000: what the card's own countdown took off a declared number since its last use (R3551002), by
    /// key, for that use to give back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub taken: Option<IndexMap<String, i32>>,
    /// R6554000: what Lucky and Unlucky on the face as tuning leaves it cancelled off each other, by keyword
    /// (`"Lucky"`, `"Unlucky"`), kept in every zone with the tuning it settled (`luck::settle`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub luck_cancelled: Option<IndexMap<String, i32>>,
}

/// B5 E39: a lasting instruction riding a card through every zone.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Enchantment {
    ReturnAfterResolve {
        floor: i32,
    },
    CastOnDraw,
    TargetEnemies,
    /// Classic #55's end-of-turn swap, carried by the Book it became so it goes on (R671). `from` started it,
    /// and no swap picks it.
    SwapsBook {
        from: String,
    },
    /// VG #155 to #159 Traces' end-of-turn transform into a random card of `rarity`, carried by the card a
    /// Trace became until it is played (R7767001); `cost` is a set cost kept through each (R7767002).
    Trace {
        rarity: Rarity,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        cost: Option<i32>,
    },
    /// VG #197 Tempo Discard: Cast on Discard given for good (R5865010, R7767003).
    CastOnDiscard,
    /// R7780004: "Disenchant: the others cost (`amount`) less".
    DisenchantDiscount {
        group: String,
        amount: i32,
    },
    /// R8341006: "Overload (`amount`)" given to a card, paid as it resolves.
    Overload {
        amount: i32,
    },
    /// R9686000: Bound in the hand for `turns` more of its holder's turns.
    Bind {
        turns: i32,
    },
}

/// R437: a mark on a card, and the color key the client draws it with ("purple").
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct CardMark {
    pub mark: String,
    pub color: String,
}

/// B3.2, R384: one Activate ability for its controller's client: `usesLeft` this turn, null for Activate ♾️
/// (capped by `ACTIVATE_UNLIMITED_CAP`); `usable` is `legalActions`' answer, `reason` why not.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct ActivationView {
    pub ability: String,
    pub label: String,
    pub uses_left: Option<i32>,
    pub usable: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub reason: Option<String>,
    /// R3550003: the user's turns the ability still sits out; absent when not cooling down.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub cooldown_turns_left: Option<i32>,
    /// R3291000: the fused ingredient whose text prints the ability, whose art the picker wears; absent for
    /// the card's own or the engine's abilities.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub printed_on: Option<ActivationSource>,
    /// R5236001: the Durability left, one counter all its Activates share, `Some(0)` once spent and the
    /// ability refused. Absent without Durability and on engine abilities (R5236000).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub durability_left: Option<i32>,
}

/// R3291000: the card printing a fused card's Activate: the innermost ingredient, on the face it went in on.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct ActivationSource {
    pub def_id: String,
    /// The ingredient runs on its Radiant face; never `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub radiant: Option<bool>,
}

/// R9659001: the attacks a Unit has `left` this turn of the `of` it makes a turn (§4.1, R636, R3550001).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct AttacksView {
    pub left: i32,
    pub of: i32,
}

/// R280: a card's formula ("+1 per card in your exile") and its value now; `display` is its word, if named by
/// one (#93's grade 3 is "C", R372), which a client prints instead of the number, never deriving one from the
/// other. `ids` are the cards a set formula counts, for a client to mark; the hook never names a card its
/// controller may not read.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct PreviewValue {
    pub label: String,
    pub value: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub display: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub ids: Option<Vec<String>>,
}

/// R7203050, §10.8: the board a play of the viewer's own hand card would leave with `modes` declared (R81),
/// as both seats see it: what `view_for` shows either of them, face-down cards face-down.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct ModePreview {
    pub modes: Vec<String>,
    pub board: String,
}

/// R2321000, §10.8: a count a field card keeps on this Unit (`Script.tallies`), `value` of `goal`, with the
/// keeper's catalog id. Only from a card the viewer may read, so a face-down card's count stays hidden.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct TallyView {
    pub def_id: String,
    pub value: i32,
    pub goal: i32,
}

/// `{ plague?: number; grade?: number }`: a unit's counters.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct Counters {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub plague: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub grade: Option<i32>,
    /// R3540000: the Burn on the Unit, absent at none; it ticks once at the end of the turn (R4154000).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub burn: Option<i32>,
    /// R3540000: the Toxic on the Unit, absent at none; it ticks at the start of its controller's turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub toxic: Option<i32>,
}

/// `UnitView.animated`: B3.1, R383.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct AnimatedView {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub home: Option<i32>,
}

/// `CardView & { … }`: a unit on the field, with `CardView`'s fields but the hand-only `embiggenCost` and
/// `tribute`, and `attack`, `health` and `keywords` required.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct UnitView {
    // ---- CardView ----
    pub instance_id: String,
    pub def_id: String,
    pub radiant: bool,
    pub cost: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub power: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub condition_active: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub countered_on_play: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub preview: Option<Vec<PreviewValue>>,
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub type_: Option<CardType>,
    /// MD-B15, R923: the card's tags if not its definition's, granted ones included (R1176000).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub tags: Option<Vec<Tag>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub brittle: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub element: Option<CardElement>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub params: Option<IndexMap<String, i32>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub tuning: Option<Tuning>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub enchantments: Option<Vec<Enchantment>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub marks: Option<Vec<CardMark>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub activations: Option<Vec<ActivationView>>,
    /// R8688001: `CardView.modeCards`, on its controller's view.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub mode_cards: Option<IndexMap<String, ModeCardView>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub quest: Option<QuestView>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub copies: Option<CopiedTextView>,
    // ---- UnitView ----
    pub owner: PlayerId,
    pub controller: PlayerId,
    pub attack: i32,
    pub max_health: i32,
    pub health: i32,
    pub keywords: Vec<Keyword>,
    pub armor: i32,
    pub position: Position,
    pub counters: Counters,
    /// How many dormant cards lie under this one in its Stack pile (§3.2, R13).
    pub buried: i32,
    /// R10178000: those `buried` cards, top first, each a card the viewer may read or a bare back; absent when
    /// none, and on an entry of this list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub beneath: Option<Vec<BackrowView>>,
    /// R10343025: the Two-Man cards acting from behind this one, left to right, not in `buried`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub rears: Option<Vec<UnitView>>,
    pub can_act: bool,
    /// R243, §6.3 Vanilla, R115: the unit's text, printed keywords and scripts are gone; never `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub vanilla: Option<bool>,
    /// B3.1, R383: a Field Spell, Trap or Field Trap standing in a unit zone as a Unit; `home` is the backrow
    /// lane an "Animated on your turn" card returns to at cleanup, reserved meanwhile (`SideView.reserved`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub animated: Option<AnimatedView>,
    /// B5 E35: the unit has gone Berserk, a status lost when it leaves the field; never `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub berserk: Option<bool>,
    /// R1174000: Frozen, public: it cannot attack, switch position or (R2246000) Activate until it thaws;
    /// never `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub frozen: Option<bool>,
    /// R1839000, R1839001: Dormant, public: unable to attack or be attacked, targeted or reached by an effect
    /// until it awakens, after `turns` of its controller's turn starts (absent: when an effect wakes it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub slumber: Option<Slumber>,
    /// R1848000: Frozen forever (Stinkyscape #2), public as `frozen` is; never `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub frozen_forever: Option<bool>,
    /// R1852000, R1852005: a Starship, public: the `pieces` fused into it, oldest first, and the `name` it
    /// took on launch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub starship: Option<StarshipMemory>,
    /// ME-CN, R1301: shown in Chinese; only on a card the viewer may read, never `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub chinese: Option<bool>,
    /// MD-D5, R1121: the enemy Units an `attack_mods` entry would apply to if this Unit attacked them now,
    /// the drag layer's yellow (R195); only on the viewer's own attackers that may act, never empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub condition_targets: Option<Vec<String>>,
    /// MD-B6, R943: minted after deckbuilding; only on a card the viewer may read, never `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub created: Option<bool>,
    /// R1956001: on the viewer's own Created card, the catalog id of the generator it is dressed as.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub created_by: Option<String>,
    /// R8748000: `CardView.maker`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub maker: Option<String>,
    /// R3536005: evolved or marked to enter evolved; only on a card the viewer may read, never `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub evolved: Option<bool>,
    /// R3546004: fills four zones from here, the other three shown empty; public even face-down, never
    /// `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub giga: Option<bool>,
    /// R5865215: stands in three unit zones from here, the other two shown empty; never `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub wide: Option<bool>,
    /// ME-GRANT (MD-D13): the Death abilities other cards granted this Unit, as its lines read them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub grants: Option<Vec<String>>,
    /// R8394000: its text has a Death ability, printed or granted; never `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub has_death: Option<bool>,
    /// R9659001: only on a Unit with more than one attack a turn, on both seats.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub attacks: Option<AttacksView>,
    /// §4.1, R849000: summoning sick with neither Rush nor Charge, on both seats; never `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub sick: Option<bool>,
    /// R849000: why the viewer's own unit cannot attack now, as `ActivationView.reason` (R384); only while
    /// `canAct`, or Frozen in its controller's main phase (R1174000).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub attack_reason: Option<String>,
    /// R3821000: why the viewer's own unit cannot switch position now, like `attack_reason`; only in its
    /// controller's main phase with no prompt open, so a spent unit says it has acted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub switch_reason: Option<String>,
    /// R2321000: the counts readable field cards keep on this Unit, in R68's order of their keepers; absent
    /// when none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub tallies: Option<Vec<TallyView>>,
    /// R3548001: what the owner's Woozy stamp blurs, on their view alone; sent under the old name (R5181000).
    #[serde(rename = "tipsyBlur", default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub woozy_blur: Option<WoozyBlur>,
    /// R3554007: the shared damage chain this Unit is in, on both seats. Absent otherwise (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub shared_chain: Option<u32>,
    /// R3554007: the split damage chain this Unit is in, on both seats. Absent otherwise (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub split_chain: Option<u32>,
    /// R8389010: the chain an aura holds this Unit in (VG #61 Churnwalker's), on both seats: `spread` or
    /// `shared` from an enemy's, `split` from its own side's. Absent otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub aura_chain: Option<crate::geometry::ChainKind>,
    /// R5865314 (VG #54 Viola): the plays this Unit tracks, oldest first, on both seats. Absent with none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub tracked_plays: Option<Vec<crate::recursion_log::FaceUpPlay>>,
    /// R5865403: the Heroic options it resolved with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub heroic: Option<HeroicView>,
    /// R7771000: its rank (VG #209 to #213), while a ranked Field Spell stands and once drawn; only on a card the
    /// viewer may read, a Unit's with its BOOSTs and shifts. The client draws it as a badge.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub rank: Option<i32>,
}

/// A public backrow card's counters: `grade` is #93's, 1..6, with `gradeLetter`, E..S, named by the engine so
/// a client never works it out (R372); `plague` its Plague Counters (§6.3, B5 E19).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash, Default)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BackrowCounters {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub grade: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub grade_letter: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub plague: Option<i32>,
    /// R3540000: a backrow Unit's Burn, absent at none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub burn: Option<i32>,
    /// R3540000: a backrow Unit's Toxic, absent at none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub toxic: Option<i32>,
}

/// The public member of `BackrowView`: `CardView & { faceDown: false; type: CardType; … }`, with `CardView`'s
/// fields but the hand-only `embiggenCost` and `tribute`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct PublicBackrowView {
    // ---- CardView ----
    pub instance_id: String,
    pub def_id: String,
    pub radiant: bool,
    /// ME-CN, R1301: shown in Chinese; only on a card the viewer may read, never `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub chinese: Option<bool>,
    /// MD-B6, R943: minted after deckbuilding; only on a card the viewer may read, never `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub created: Option<bool>,
    /// R1956001: on the viewer's own Created card, the catalog id of the generator it is dressed as.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub created_by: Option<String>,
    /// R8748000: `CardView.maker`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub maker: Option<String>,
    /// R3536005: evolved or marked to enter evolved; only on a card the viewer may read, never `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub evolved: Option<bool>,
    /// R3546004: fills four zones from here, the other three shown empty; public even face-down, never
    /// `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub giga: Option<bool>,
    /// R9762003: with `giga`, fills its whole side from here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub wide: Option<bool>,
    pub cost: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub attack: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub health: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub power: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub condition_active: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub countered_on_play: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub preview: Option<Vec<PreviewValue>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub brittle: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub element: Option<CardElement>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub params: Option<IndexMap<String, i32>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub tuning: Option<Tuning>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub enchantments: Option<Vec<Enchantment>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub keywords: Option<Vec<Keyword>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub marks: Option<Vec<CardMark>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub activations: Option<Vec<ActivationView>>,
    /// R8688001: `CardView.modeCards`, on its controller's view.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub mode_cards: Option<IndexMap<String, ModeCardView>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub quest: Option<QuestView>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub copies: Option<CopiedTextView>,
    /// R8855001: what its controller's Spell Damage adds to its marked numbers, absent at 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub spell_damage: Option<i32>,
    // ---- the public backrow card ----
    /// Always `false` here (the discriminant).
    #[cfg_attr(feature = "ts", ts(type = "false"))]
    pub face_down: bool,
    #[serde(rename = "type")]
    pub type_: CardType,
    /// MD-B15, R923: the card's tags if not its definition's, granted ones included (R1176000).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub tags: Option<Vec<Tag>>,
    pub counters: BackrowCounters,
    pub owner: PlayerId,
    pub controller: PlayerId,
    /// R351, R371: `true` on the controller's own view of a still face-down Trap or Field Trap, which it
    /// reads (R33) and the other player sees as a back. Absent on public cards and a fired Field Trap.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub unrevealed: Option<bool>,
    /// ME-ALTPLAY (R1046): when a face-down play of yours reveals, on the controller's view only (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub reveal_at: Option<RevealAt>,
    /// R243, §6.3 Vanilla: the backrow card's text is gone, stamped as a vanilla unit is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub vanilla: Option<bool>,
    /// B5 E21: how many dormant cards lie beneath this one in a backrow pile (§3.2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub buried: Option<i32>,
    /// R10178000: `UnitView.beneath`, for a backrow pile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub beneath: Option<Vec<BackrowView>>,
    /// R10343025: `UnitView.rears`, for a backrow pile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub rears: Option<Vec<UnitView>>,
    /// R1081000: the Unit in this backrow zone when the public top card is one; Units are public in any zone,
    /// so this hides nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub unit: Option<UnitView>,
    /// R1839000, R1839001, R3556000: Dormant, public: unable to attack or be attacked, targeted or reached by
    /// an effect until it awakens, after `turns` of its controller's turn starts (absent: when an effect
    /// wakes it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub slumber: Option<Slumber>,
    /// R3548001: what the owner's Woozy stamp blurs, on their view alone, never face-down; sent under the old
    /// name (R5181000).
    #[serde(rename = "tipsyBlur", default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub woozy_blur: Option<WoozyBlur>,
}

/// The face-down member of `BackrowView`, a marker: §10.8 grants the non-controller only that something is
/// there and its cost (R351).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct FaceDownBackrowView {
    /// Always `true` here (the discriminant).
    #[cfg_attr(feature = "ts", ts(type = "true"))]
    pub face_down: bool,
    /// R351, R370: a face-down Trap's cost, shown to both players as its controller sees it (§6.3 Cost, R65).
    /// Set on every top card, never on one beneath a pile (R10178000), whose back is drawn without it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub cost: Option<i32>,
    /// B5 E19, R471: the face-down card's Plague Counters; tokens are public, so both see the count on its
    /// back. Absent at none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub plague: Option<i32>,
    /// B5 E21: how many dormant cards lie beneath it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub buried: Option<i32>,
    /// R10178000: `UnitView.beneath`: a face-up card under a face-down one is shown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub beneath: Option<Vec<BackrowView>>,
    /// R437: the face-down card's marks, which a player who may not read it sees on its back (R33).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub marks: Option<Vec<CardMark>>,
    /// R3546004: fills four zones from here, the other three shown empty; public even face-down, never
    /// `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub giga: Option<bool>,
    /// R9762003: with `giga`, fills its whole side from here; public as `giga` is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub wide: Option<bool>,
}

/// R3777001: an unreadable card one of the viewer's actions names as a declared target, by the id
/// `legalActions` carries (R177, R227), and its back's public zone (R821000); nothing else.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct HiddenTargetView {
    pub instance_id: String,
    pub zone: ZoneRef,
}

/// A backrow zone: a public card or a face-down trap (§3, §10.8); an empty zone is `None` (TS's `null`). A
/// public card names its `owner` and `controller`, because R33 keys readability on the controller and a
/// steal, swap or rotation can leave it in another's backrow. A face-down zone stays a marker (§10.8, R351).
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(untagged)]
#[expect(
    clippy::large_enum_variant,
    reason = "a view is built, serialized and dropped; a Box buys nothing"
)]
pub enum BackrowView {
    Public(PublicBackrowView),
    FaceDown(FaceDownBackrowView),
}

impl<'de> Deserialize<'de> for BackrowView {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = serde_json::Value::deserialize(deserializer)?;
        match value.get("faceDown").and_then(serde_json::Value::as_bool) {
            Some(false) => serde_json::from_value(value)
                .map(BackrowView::Public)
                .map_err(D::Error::custom),
            Some(true) => serde_json::from_value(value)
                .map(BackrowView::FaceDown)
                .map_err(D::Error::custom),
            None => Err(D::Error::custom("a backrow view needs a boolean `faceDown`")),
        }
    }
}

/// A Heroic Power on the field (§8 #98, R43, R752), as the client needs it to act.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct HeroPowerView {
    /// #98's instance, so its `activate {instanceId}` is built from the view alone (§10.2).
    pub instance_id: String,
    pub def_id: String,
    /// The power's stored name (R103), the id of its Activate ability.
    pub name: String,
    /// The power's name on the card's face (R752): "Expedition Map", "Tank Up" on a Radiant Armor Up.
    pub title: String,
    /// "Activate: Spend (X)" (R752): the mana each use pays.
    pub x: i32,
    pub used_this_turn: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct HeroView {
    pub health: i32,
    /// The Armor §4.4 step 2 takes from each hit on this hero: its own plus every granting backrow card's
    /// (R124), so it drops when a granter leaves.
    pub armor: i32,
    /// R3540000: the Burn on this hero, absent at none; it ticks once at the end of the turn (R4154000).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub burn: Option<i32>,
    /// R3540000: the Toxic on this hero, absent at none; it ticks at the start of its owner's turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub toxic: Option<i32>,
    /// Every Heroic Power this player controls, in board order (a stolen Field Spell adds the opponent's #98,
    /// §3), each once per turn (R43).
    pub powers: Vec<HeroPowerView>,
    /// `powers[0] ?? null`: the one a single-button hero panel shows.
    pub power: Option<HeroPowerView>,
    /// #936 S3, B61: in a Duos duel, this hero's team pool and whether its own HP is spent, public. Absent in
    /// 1v1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub duos: Option<DuosLife>,
}

/// One player-level modifier (§10.1 `PlayerState.mods`) on the hero panel. `id` is the one §10.3's
/// `modifierChanged` names on both seats, so badge and animation agree; `label`, a caption from its kind,
/// numbers and (while R48 keeps it dormant) timing, is all it reveals, never `sourceId` or its card, so no
/// face-down card leaks on a badge.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct ModifierView {
    pub id: String,
    pub label: String,
}

/// R310: one kind of card in the viewer's own library: a definition, its face going in (R311) and a count,
/// with no instance id or position, so it cannot say where a card lies.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct LibraryEntryView {
    pub def_id: String,
    pub radiant: bool,
    pub count: i32,
    /// MD-B6, R943: the entry's cards are Created (read off the live card `known_as` names); never `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub created: Option<bool>,
}

/// R310–R312: the viewer's own library, unordered: `cards` what they were shown of each card going in, one
/// entry per definition and face, sorted by cost, name, id, base face first (R310), never by position;
/// `unknown` the cards never shown (R312), drawn as backs. Together they make `libraryCount`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct LibraryView {
    pub cards: Vec<LibraryEntryView>,
    pub unknown: i32,
}

/// `{ current: number; max: number }`: `SideView.mana`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct ManaView {
    pub current: i32,
    pub max: i32,
}

/// `CardView[] | { count: number }`: full cards for the viewer, a count only for the opponent (§10.8).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(untagged)]
pub enum HandView {
    Cards(Vec<CardView>),
    Count { count: i32 },
}

/// One flag per lane of each row (`SideView.locks` and `.reserved`, `PlayerState.locks`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash, Default)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct RowFlags {
    pub units: Vec<bool>,
    pub backrow: Vec<bool>,
}

impl RowFlags {
    /// `flags[row]`.
    pub fn row(&self, row: Row) -> &Vec<bool> {
        match row {
            Row::Units => &self.units,
            Row::Backrow => &self.backrow,
        }
    }

    pub fn row_mut(&mut self, row: Row) -> &mut Vec<bool> {
        match row {
            Row::Units => &mut self.units,
            Row::Backrow => &mut self.backrow,
        }
    }
}

/// R5865300, R7599000: one card of a hidden hand revealed to (or seen by) the viewer, at its place in that hand.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct RevealedHandCard {
    pub index: i32,
    pub card: CardView,
}

/// R1223–R1225: a credit line: what its controller can still borrow (`available`), the instalments owed
/// (`owed`, next first), the last taken (`locked`) and, under a lapsing face, `used` this turn. Public, as
/// lenders are face-up and the schedule is public.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct CreditView {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub available: Option<i32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub owed: Vec<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub locked: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub used: Option<bool>,
}

/// R1847000: one starscape node, its reward and amount (`STARSCAPE_REWARDS`); the edge has none.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct StarscapeNodeView {
    pub reward: StarscapeReward,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub amount: Option<i32>,
}

/// R1847000: a seat's starscape map, public: its nodes in order, edge last, and `at`, the player's node (0
/// the start).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct StarscapeView {
    pub nodes: Vec<StarscapeNodeView>,
    pub at: i32,
}

/// ME-SECRET, R860: one secret of a side, its choice only for its owner or once revealed (R864).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct SecretView {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub choice: Option<SecretChoice>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct SideView {
    pub player: PlayerId,
    pub hero: HeroView,
    /// This seat's player modifiers in install order, public on BOTH seats: every Core modifier comes from a
    /// face-up Cry (§10.5 step 4) and `modifierChanged` is unredacted, so the label repeats only the public
    /// play (see `ModifierView`).
    pub modifiers: Vec<ModifierView>,
    pub mana: ManaView,
    /// Full cards for the viewer; a count only for the opponent (§10.8).
    pub hand: HandView,
    pub library_count: i32,
    /// R310: the viewer's own library, unordered, on their own side only; the opponent's is `libraryCount`
    /// alone (§9.1, §10.8).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub own_library: Option<LibraryView>,
    /// R8352003: in a puzzle game only, this side's library in order, the next draw first, to either seat
    /// (§17.1); absent in every other game.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub library: Option<Vec<CardView>>,
    pub graveyard: Vec<CardView>,
    pub exile: Vec<CardView>,
    /// Cards mid-resolution, a Spell between play and graveyard (§10.5 step 4): public, as playing is, and
    /// still itself (R98), so a Spell that opened a prompt stays on the board.
    pub resolving: Vec<CardView>,
    pub units: Vec<Option<UnitView>>,
    pub backrow: Vec<Option<BackrowView>>,
    /// B5 E21, R446: the Unit on each backrow carrier, by lane, public, neither attacking nor attacked;
    /// absent when none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub carried: Option<Vec<Option<UnitView>>>,
    /// R1143: this seat's hand size once an effect set one (Meditative #79), public; absent means `HAND_CAP`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub hand_cap: Option<i32>,
    /// R1141: on the opponent's seat, how many of their hand cards carry a mark, never which, a card in
    /// `revealed_hand` left out (R7599000). Absent when none, on the viewer's own seat and after the game
    /// (hands revealed, R434).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub hand_marked: Option<i32>,
    /// R5865300: on the opponent's seat while their hand is a count, the cards in it revealed one at a time,
    /// each with its place in that hand; R7599000: each card the viewer saw there too. Absent when none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub revealed_hand: Option<Vec<RevealedHandCard>>,
    /// R1223: this seat's credit line; absent with no line, debt or locked instalment, so a creditless game
    /// views as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub credit: Option<CreditView>,
    pub locks: RowFlags,
    /// R64: a zone held for a dying Reborn unit until it returns, taking no summon like a Locked zone though
    /// `locks` shows it open. B3.1 rule 6: an "Animated on your turn" card's home zone is held so too.
    pub reserved: RowFlags,
    pub fatigue_count: i32,
    /// ME-JADE, R961: this seat's Jade Counter, public; absent until it first rises (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub jade: Option<i32>,
    /// R8190007: this seat became a Jade Beauty: the client draws Jade Beauty's portrait for its hero. Public.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub jade_beauty: Option<bool>,
    /// R3548000: this seat's Woozy counter, public, absent at none; sent under the old name (R5181000).
    #[serde(rename = "tipsy", default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub woozy: Option<i32>,
    /// R3548004: while an infinite-mana card acts on this seat's field, costs spend no mana and the tray
    /// shows infinity. Public; never `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub infinite_mana: Option<bool>,
    /// R1840005: this seat's Credits, public, absent until first gained (D14); not the credit line's `credit`
    /// (R1223).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub market_credits: Option<i32>,
    /// R846 (Meditative #19.1): extra turns owed to this player; absent at none, so it serializes as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub extra_turns: Option<i32>,
    /// R847 (Meditative #19.1): this player's once-a-game Temporal Rift flag; never `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub rift_extra_turn: Option<bool>,
    /// ME-SECRET, R860: this side's secrets, the choice only where the viewer may read it; absent at none
    /// (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub secrets: Option<Vec<SecretView>>,
    /// R987, Meditative #40: the side's Luck for best-of rolls (`query::luck_of`); absent at 0, so a game
    /// without Feng Shui looks as before (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub luck: Option<i32>,
    /// R4595000: the sets this seat's deck is dealt from, public; absent when its setup names none (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub deck_sets: Option<Vec<crate::wire::SetName>>,
    /// R1847000: this seat's starscape map, public; absent until the player first travels (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub starscape: Option<StarscapeView>,
    /// R7770008: the rows of this side a tripwire is stretched across, public; absent with none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub tripwires: Option<Vec<Row>>,
    /// R7770010: the lane sigils this side threw, public; absent with none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub lane_sigils: Option<Vec<crate::effects::lanes::LaneSigil>>,
    /// R7770011: this side's standing bulwarks and the zones each covers, public; absent with none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub bulwarks: Option<Vec<crate::effects::lanes::BulwarkView>>,
}

/// The `forYou: true` member of `PendingView`: the prompt this viewer must answer.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct PendingPromptView {
    /// Always `true` here (the discriminant).
    #[cfg_attr(feature = "ts", ts(type = "true"))]
    pub for_you: bool,
    pub choice_id: String,
    pub kind: PromptKind,
    pub options: Vec<PendingOption>,
    pub min: i32,
    pub max: i32,
    pub prompt: String,
    /// B5 E18: a `pick` prompt's budget, the most its options' `cost`s may sum to (Classic #44), or a
    /// `market` prompt's yuan left (R1000).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub budget: Option<i32>,
    /// A `craft` prompt's mode (R1182000 to R1182002): `scratch` a bare editor; `potion` and `hugePotion` the
    /// potion frame. Absent elsewhere and on Meditative #17's crafter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub craft_mode: Option<crate::wire::CraftMode>,
    /// R1563007: a `craft` prompt's offer, the blocks the editor shows and the answer may use; absent
    /// elsewhere and on Scratch Pad's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub craft_offer: Option<crate::wire::CraftOffer>,
    /// R1184000: a sequence question's right answers so far (Meditative+ #20), for its chooser, who may then
    /// Stop.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub streak: Option<i32>,
    /// R7769010: a `market` prompt's money when not yuan: `gold` for the item shop (VG #101).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub money: Option<crate::wire::MarketMoney>,
    /// R2646000: the asking card's definition, to title the choice, only while the chooser may read it where
    /// it is (`sourceId`'s test, R1088). A view field: no hash moves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub source_def_id: Option<String>,
    /// R2646000: whether the card asking is Radiant, present exactly when that card is named.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub source_radiant: Option<bool>,
}

/// The `forYou: false` member of `PendingView`: someone else is answering.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct PendingElsewhereView {
    /// Always `false` here (the discriminant).
    #[cfg_attr(feature = "ts", ts(type = "false"))]
    pub for_you: bool,
    pub pending_for: PlayerId,
    /// R2739000: how many cards the other seat's picker offers, drawn as backs, never which. Only for a
    /// `discover`, or a `mode`, `reward` or `answer` of at most `PROMPT_CARD_OPTION_LIMIT` options whose card
    /// and options this viewer may read; never for the mulligan (R265). A view field: no hash moves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub option_count: Option<i32>,
}

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(untagged)]
pub enum PendingView {
    ForYou(PendingPromptView),
    Elsewhere(PendingElsewhereView),
}

impl<'de> Deserialize<'de> for PendingView {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = serde_json::Value::deserialize(deserializer)?;
        match value.get("forYou").and_then(serde_json::Value::as_bool) {
            Some(true) => serde_json::from_value(value)
                .map(PendingView::ForYou)
                .map_err(D::Error::custom),
            Some(false) => serde_json::from_value(value)
                .map(PendingView::Elsewhere)
                .map_err(D::Error::custom),
            None => Err(D::Error::custom("a pending view needs a boolean `forYou`")),
        }
    }
}

/// R8688001: the card a declared mode stands for, as the picker draws it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct ModeCardView {
    pub def_id: String,
    /// Only ever `true`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub radiant: Option<bool>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct PendingOption {
    /// The selection to send back in an `answer` action.
    pub key: String,
    pub label: String,
    /// R10005000: what the option does, in the engine's words with its numbers filled; only on a crafted
    /// Field Spell's Discovers (VG+ #14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub instance_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub def_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub player: Option<PlayerId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub row: Option<Row>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub lane: Option<i32>,
    /// B5 E18: what the option counts against `budget`: a `pick` option's cost, a `market` lot's price, a
    /// barter's yuan as a negative (R1000, R1001).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub cost: Option<i32>,
    /// The option shows a Radiant face; never `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub radiant: Option<bool>,
    /// ME-CRAFT (Meditative #17, R880): a `craft` option's recipe, sent only to the prompt's holder (§10.8;
    /// D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub recipe: Option<CraftRecipe>,
    /// ME-CN, R1301: shown in Chinese; only on a card the viewer may read, never `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub chinese: Option<bool>,
    /// MD-B6, R943: minted after deckbuilding; only on a card the viewer may read, never `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub created: Option<bool>,
    /// R1183005 (Meditative+ #25): the option is a code block, its `label`, naming no card (no `defId`);
    /// never `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub code: Option<bool>,
    /// R5718000: the board place a `mode` option names.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub at: Option<BoardPlace>,
    /// R8688000: a past or place-keyed option's definition whole, under its card's own id (`defId`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub face: Option<Box<CardDef>>,
}

/// R265, R266: the concurrent mulligan as one seat may see it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct MulliganView {
    pub you_ready: bool,
    pub opponent_ready: bool,
    /// The ids the viewer kept, once it has answered (R266).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub kept: Option<Vec<String>>,
}

/// `PlayerView.drawOffer`: the standing draw offer and who made it.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct DrawOfferView {
    pub by: PlayerId,
}

/// R1838000, §10.8: the viewer's own Trades: what one costs and how many are left this turn.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct TradesView {
    /// `TRADE_COST`, in mana.
    pub cost: i32,
    /// The Trades a turn less those made this turn (`trade::trades_left`).
    pub left: i32,
}

/// §19.6: Jlore Jlards as the viewer sees it. All of it is public but `you.deck` and `premoves`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct JlardsView {
    pub piles: Vec<PileView>,
    pub you: JlardsSideView,
    pub opponent: JlardsSideView,
    /// The Valor that wins.
    pub goal: i32,
    /// The Valor each Glory reward is owed at, lowest first.
    pub thresholds: Vec<i32>,
    /// On the other player's turn, what the viewer could do had their own just begun: what a premove may queue.
    /// Absent on their own turn, in setup and once the game is over.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub premoves: Option<Vec<ActionBody>>,
}

/// §19.3: a pile of the shop, priced for the viewer.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct PileView {
    /// What `buy` names.
    pub id: String,
    pub kind: PileKind,
    pub def_id: String,
    pub left: i32,
    /// What a copy costs the viewer now, their discount taken off: mana, or Prophet at a `prophet` pile.
    pub price: i32,
    pub radiant_price: i32,
    /// Locked through this turn; absent on an open pile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub locked_through: Option<i32>,
    /// Why the viewer may not buy a copy now; absent when they may.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub reason: Option<String>,
    /// The same for a Radiant copy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub radiant_reason: Option<String>,
}

/// §19.6: one player's side of the mode.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct JlardsSideView {
    pub valor: i32,
    pub prophet: i32,
    /// The Buys left this turn; on the other player's turn, those of the next one.
    pub buys: i32,
    /// How many of `thresholds` this Valor has ever reached, and how many of their rewards are paid.
    pub glory: i32,
    pub glory_paid: i32,
    /// Every purchase, in order.
    pub bought: Vec<BoughtCard>,
    pub next_buy: NextBuy,
    /// The viewer's own deck, wherever its cards are; absent on the opponent's side.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub deck: Option<Vec<JlardsDeckCard>>,
}

/// §19.6: the copies of one card, on one face, in one zone.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct JlardsDeckCard {
    pub def_id: String,
    pub radiant: bool,
    pub zone: ZoneName,
    pub count: i32,
}

/// R1853000–R1853003, R2250002, §10.8: the open Marketplace's lots offered to the viewer; which buys are
/// offered is `legal_actions`' answer.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct MarketplaceView {
    /// The viewer's own offers (R2250002, R3047000): the four rolled at their turn's start, then lots effects
    /// added (R1853005).
    pub offers: Vec<MarketOfferView>,
    /// R4410000: always empty, as nothing sells at the Marketplace; kept (like `marketSell` and `marketSold`)
    /// so views read as before.
    pub sales: Vec<MarketSaleView>,
}

/// R1853001–R1853003, R1853005, R2250002, R3047002: one lot offered to the viewer.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct MarketOfferView {
    /// Its index in the offering, which `marketBuy` names.
    pub offer: i32,
    pub def_id: String,
    /// A Radiant lot; never `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub radiant: Option<bool>,
    /// This turn's price, in Credits.
    pub price: i32,
    /// The copies the viewer may still buy (`marketplace::market_left`): 1 or 0 (R2250002).
    pub left: i32,
    /// A lot an effect added for the rest of the game, the viewer's alone (R1853005); never `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub fixed: Option<bool>,
    /// R3047002, R7580003: a Buffed lot's Buffs, one a Buff in the order its buy lands them, each raising its
    /// price by `MARKETPLACE_BUFF_PRICE_PERCENT`; absent on a lot with none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub upgrades: Option<Vec<MarketUpgradeView>>,
    /// R7580003: a Buffed lot's card as its buy adds it to the viewer's hand, its Buffs on it, at its printed
    /// cost as every offer is drawn (bought, it costs (0), R3047001); absent on a lot with no Buff.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub card: Option<CardView>,
    /// R10343017: the shop whose contract it is, the page the client draws it on; absent on a lot a card adds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub shop: Option<MarketShop>,
    /// R10343019: what it asks in Radiant mode, whose buy adds it Radiant; absent where it has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub radiant_price: Option<i32>,
    /// R10343019: `reason`, for its Radiant buy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub radiant_reason: Option<String>,
    /// Why the viewer may not buy it now, only while they may act and `legal_actions` lists no `marketBuy` of
    /// it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub reason: Option<String>,
    /// R8190004: a free Glitch hovers over the lot until its owner buys one or their next roll; the lot's `price` reads 0
    /// and a buy adds Glitch. Only ever `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub glitch: Option<bool>,
}

/// R7580003: one Buff of a lot offered to the viewer: the change its buy lands, as `upgraded` reports it, and,
/// for a declared number, its value before and after.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct MarketUpgradeView {
    pub change: TuningChange,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub from: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub to: Option<i32>,
}

/// R1853002, R1853003, R1861000: a hand card of the viewer's that sells from there at this turn's price; none
/// now (R4410000).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct MarketSaleView {
    pub instance_id: String,
    pub def_id: String,
    /// A Radiant card, sold at its Radiant face's quote; never `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub radiant: Option<bool>,
    pub credits: i32,
}

/// R3554000: the open Black Hole, public: its lane, what it swallowed and its capacity.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BlackHoleView {
    pub lane: i32,
    pub swallowed: i32,
    pub capacity: i32,
}

impl SideView {
    /// R434, R4592003, R5865300, R7599000: the hand cards this side shows face up: all of a hand sent in full,
    /// else each card revealed one at a time.
    pub fn face_up_hand(&self) -> Vec<&CardView> {
        match &self.hand {
            HandView::Cards(cards) => cards.iter().collect(),
            HandView::Count { .. } => self
                .revealed_hand
                .iter()
                .flatten()
                .map(|shown| &shown.card)
                .collect(),
        }
    }

    /// R10343025: this side's Two-Man rears, unit zones then backrow.
    pub fn rears(&self) -> impl Iterator<Item = &UnitView> {
        let units = self.units.iter().flatten().filter_map(|unit| unit.rears.as_ref());
        let backrow = self.backrow.iter().flatten().filter_map(|entry| match entry {
            BackrowView::Public(card) => card.rears.as_ref(),
            BackrowView::FaceDown(_) => None,
        });
        units.chain(backrow).flatten()
    }
}

impl BlackHoleView {
    pub fn of(hole: &BlackHole, capacity: i32) -> BlackHoleView {
        BlackHoleView {
            lane: hole.lane,
            swallowed: hole.swallowed_count(),
            capacity,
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
pub struct PlayerView {
    pub viewer: PlayerId,
    pub turn: i32,
    pub active: PlayerId,
    pub phase: Phase,
    pub you: SideView,
    pub opponent: SideView,
    pub pending: Option<PendingView>,
    /// The last N events, for animation (§10.10), redacted, not truncated: an event naming a card this viewer
    /// may not read keeps its type and animation fields with `"hidden"` for its `instanceId` and `defId`
    /// (R97).
    pub events: Vec<GameEvent>,
    pub result: Option<GameResult>,
    /// Milliseconds left on the turn clock, when the server is running one (R79).
    pub clock_ms: Option<i32>,
    /// §2.1 step 3, R265, R266: while both mulligans are open, whether each seat has answered and the ids the
    /// viewer kept; never the opponent's choice or cards (§9.1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub mulligan: Option<MulliganView>,
    /// §2.5, R36, R269: the active player's draw offer this turn, not yet answered, public (`drawOffered`);
    /// gone once answered or lapsed at the offerer's turn end.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub draw_offer: Option<DrawOfferView>,
    /// §2.5, R36: how many of the viewer's own turns a declined offer still blocks their draw offers for, the
    /// current one if theirs, not the decline's turn. Only their own (CLAUDE.md rule 7).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub draw_offer_blocked_turns: Option<i32>,
    /// R345: `false` when the viewer has turned R82's automatic turn end off; absent means on. Only the
    /// viewer's own; never `true`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "false"))]
    pub auto_end_turn: Option<bool>,
    /// R243: the definitions of match-made cards this view names, a Fuse's (R77) or a crafted card's (R102,
    /// R179), which no client catalog holds. Only readable cards bring one: a hidden id is already the
    /// sentinel (R97).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub defs: Option<IndexMap<String, CardDef>>,
    /// R1200 (ME-RANDOMTARGETS): a Mayor acts, so declared targets, `target` prompts and attack targets are
    /// drawn at random and the client asks for none; never `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub random_targets: Option<bool>,
    /// MD-D29, R1127: an acting opposing card hears emotes, so the client sends them as `Emote` actions;
    /// never `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub emotes_heard: Option<bool>,
    /// R1838000: the viewer's own Trades while their hand holds a Tradable card, for the Trade control's
    /// price and count; `legal_actions` says which are offered. Only their own (CLAUDE.md rule 7).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub trades: Option<TradesView>,
    /// R1853000, R1853003: the open Marketplace as the viewer reads it: the public offering and prices and
    /// their own stock and sales (CLAUDE.md rule 7); absent while closed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub marketplace: Option<MarketplaceView>,
    /// Jlore Jlards (§19.6): the shop, both sides' counts and the viewer's own deck; absent in every other game.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub jlards: Option<JlardsView>,
    /// R3554000: the open Black Hole, on both seats. Absent while none is open (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub black_hole: Option<BlackHoleView>,
    /// R3554002: the lane the slash voided, on both seats. Absent on an unslashed board (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub slashed_lane: Option<i32>,
    /// R3777001: each unreadable card one of the viewer's actions names as a declared target, with its back's
    /// zone for a client to light; the id is `legalActions`' own (R177) or a premove's (R10370006). Only the
    /// viewer's own (CLAUDE.md rule 7).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub hidden_targets: Option<Vec<HiddenTargetView>>,
    /// R8517000, R8517001: each of `events`' causes, index for index, `parent` an index into `events`; a
    /// source the viewer may not read is withheld with its parent (the event shows as a root). Empty, and off
    /// the wire, when every cause in the window is a root's `{}` (D14), so read a missing entry as `{}`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<crate::wire::EventCause>>", optional))]
    pub causes: Vec<crate::wire::EventCause>,
    /// R10440000: the board at moments along the newest action, oldest first, for a client to draw as its
    /// events play. Absent when the host recorded none, or none shows this seat anything (D14).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<ViewStep>>", optional))]
    pub trail: Vec<ViewStep>,
}

/// R10440000: one moment of `PlayerView.trail`. Its board is `turn`, `active`, `phase`, both sides,
/// `marketplace`, `jlards`, `blackHole`, `slashedLane` and the `defs` they name, as this view would have held
/// them then.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct ViewStep {
    /// How many of this view's `events` came before it.
    pub at: i32,
    /// From the next step's board, or this view's on the last step, back to this one's; absent when alike.
    #[serde(default, skip_serializing_if = "ViewPatch::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<ViewPatch>", optional))]
    pub undo: ViewPatch,
}

/// R10440000: how one JSON object or list becomes another. An object loses `gone`, takes `set` whole and
/// patches the members in `within`; a list takes `splice` first, then the same by index.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct ViewPatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub splice: Option<ViewSplice>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<String>>", optional))]
    pub gone: Vec<String>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    #[cfg_attr(feature = "ts", ts(optional, type = "Record<string, unknown>"))]
    pub set: IndexMap<String, serde_json::Value>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    #[cfg_attr(feature = "ts", ts(optional, type = "Record<string, ViewPatch>"))]
    pub within: IndexMap<String, ViewPatch>,
}

impl ViewPatch {
    pub fn is_empty(&self) -> bool {
        self.splice.is_none() && self.gone.is_empty() && self.set.is_empty() && self.within.is_empty()
    }
}

/// R10440000: `cut` elements from `at` on give way to `put`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct ViewSplice {
    pub at: i32,
    pub cut: i32,
    #[cfg_attr(feature = "ts", ts(type = "Array<unknown>"))]
    pub put: Vec<serde_json::Value>,
}

/// R5865400, R5865401, R5865403: a card's Heroic state.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct HeroicView {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub options: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub mighty: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub tribute: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub discards_hand: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub discards_deck: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub unlucky: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub unlucky_needed: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub letters: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub unlocked: Option<bool>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boolean_discriminated_unions_read_their_boolean() {
        let down: BackrowView = serde_json::from_str(r#"{"faceDown":true,"cost":2}"#).unwrap();
        assert!(matches!(
            down,
            BackrowView::FaceDown(FaceDownBackrowView { cost: Some(2), .. })
        ));
        assert_eq!(
            serde_json::to_string(&down).unwrap(),
            r#"{"faceDown":true,"cost":2}"#
        );
        let elsewhere: PendingView = serde_json::from_str(r#"{"forYou":false,"pendingFor":"p2"}"#).unwrap();
        assert!(matches!(
            elsewhere,
            PendingView::Elsewhere(PendingElsewhereView {
                pending_for: PlayerId::P2,
                ..
            })
        ));
        assert!(serde_json::from_str::<PendingView>(r#"{"forYou":true,"pendingFor":"p2"}"#).is_err());
        let hand: HandView = serde_json::from_str(r#"{"count":4}"#).unwrap();
        assert_eq!(hand, HandView::Count { count: 4 });
    }
}
