//! The state model of SPEC §10.1: plain JSON, so a state survives a round trip and a replay is exact (§9.3).
//!
//! SURFACE §6.4's types, plus `CostRule`, `EventStay` and `EngineError` (SURFACE §6.2), which fields need.
//!
//! Key order never matters (the hash sorts keys, SURFACE §5.2); presence does: an `Option` is `None` exactly
//! where TS deletes the key (SURFACE §4.4.7).
//!
//! D14: a field added after the format froze is an `Option` absent at its default, never stored as `0`,
//! `false` or empty, so a state that never moved it, however old, hashes as before. A field doc citing D14,
//! D3, D9 or B3 means this.

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::catalog::standard_mana_cap;
use crate::config::{
    BACKROW_ZONES, DECK_SIZE, DRAW_EVERY_TURN, EARLIER_DECK_SIZE, HERO_HEALTH, HUMAN_HANDICAP, Handicap,
    LIBRARY_CAP, MAX_COPIES, SETUP_TURN, UNIT_ZONES,
};
use crate::effects::tune::{TuneDirection, tune_once};
use crate::geometry::{BlackHole, Half};
use crate::recursion_log::RecursionLog;
use crate::resolve::{HookOptions, make_context};
use crate::rng::Rng;
use crate::script::EngineSink;
use crate::wire::{
    AttackHealth, CardDef, CardDefs, CardElement, CardType, Counters, CraftMode, DeckMark, Enchantment,
    GameEvent, Keyword, PLAYER_IDS, PerPlayer, PerPlayerOpt, PlayerId, PromptKind, RevealAt, Row, RowFlags,
    SecretChoice, Selection, SetName, StarscapeReward, Tag, Tuning, TuningChange, Zone, ZoneRef,
    string_union,
};

pub use crate::wire::{GameResult, Phase, Position, Winner};

/// SURFACE §6.2: the one error type, with the TS message text verbatim (SURFACE §4.4.9).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct EngineError {
    pub message: String,
}

impl EngineError {
    pub fn new(message: impl Into<String>) -> EngineError {
        EngineError {
            message: message.into(),
        }
    }
}

impl std::fmt::Display for EngineError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for EngineError {}

impl From<String> for EngineError {
    fn from(message: String) -> EngineError {
        EngineError { message }
    }
}

impl From<&str> for EngineError {
    fn from(message: &str) -> EngineError {
        EngineError {
            message: message.to_string(),
        }
    }
}

/// §4.1: `attacked` and `switched` spend the turn's exertion. R636: `attacks`, set from the second on
/// (absent: 1 if `attacked`, else 0).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct Exertion {
    pub attacked: bool,
    pub switched: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub attacks: Option<i32>,
}

/// R311: what an owner was shown of a card entering their library (`CardInstance.knownAs`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct KnownAs {
    pub def_id: String,
    pub radiant: bool,
}

/// ME-GRANT (MD-D13): a granted Death ability: the granter's hook (`Script.grants`) as `<defId>#<key>`, its
/// face and numbers; kept by a copy (R57) and a Vanilla, lost leaving the field (R78), like a granted keyword
/// (§10.4).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct Grant {
    pub grant: String,
    pub radiant: bool,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub params: IndexMap<String, i32>,
    /// R5237006 (FvH #79): when it runs; absent is a Death (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub on: Option<GrantOn>,
}

string_union! {
    /// R5237006: on death (§4.5 step 3) or at its controller's end of turn (§6.2, R62).
    pub enum GrantOn {
        Death = "death",
        EndOfTurn = "endOfTurn",
    }
}

/// R1839000, R1839001: Dormant (SPEC §6.1): fills its zone, out of reach of every attack, target and effect
/// (`slumber.rs`); `turns` left, else until awakened. Not a Stack pile's "dormant" (§3.2, R13).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct Slumber {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub turns: Option<i32>,
}

/// R1852000, R1852005: a Starship's memory (`starship.rs`): its Pieces and, once launched (R1852003), its
/// name and when. R78 clears it (D14).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash, Default)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct StarshipMemory {
    /// R1852005: each piece fused into it, oldest first.
    pub pieces: Vec<StarshipPieceRecord>,
    /// R1852004: taken at launch; absent while Dormant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub name: Option<String>,
    /// R1852005: `GameState.next_seq` at launch, so "the launched Starship" is the latest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub launched: Option<u32>,
    /// R3539000 (S+ #155): its launch price by hand, set by its maker; absent, `launch_cost`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub price: Option<i32>,
}

/// R1852005: one piece: the definition it fused in on, and whether Radiant.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct StarshipPieceRecord {
    pub def_id: String,
    /// Only ever `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub radiant: Option<bool>,
    /// R9253000: its Attack and Health where not its card's, in a skirmish alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub stats: Option<AttackHealth>,
}

/// R4591000 (IA #148): a set Attack (`effects::firewall::set_attack_this_turn`), read by `layers` over every
/// other layer while `turn` is the game's; R78 clears it (D14).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct TurnAttack {
    pub turn: i32,
    pub attack: i32,
}

/// R4591001 (IA #157): a timed "can't attack or be attacked" (`effects::firewall::contain_until_next_turn`),
/// ended by its caster's next turn (stamped on landing, as the thaw is, R49) or R78's reset (D14).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct ContainedUntil {
    pub until_turn: i32,
}

/// B3.3, R385, R638: a Brittle count and the turn it started.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BrittleCounter {
    pub count: i32,
    pub since: i32,
    /// Only ever `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub printed: Option<bool>,
}

/// R4587000: "+N Attack and <keywords> this turn", while `turn` is `state.turn` (layers.rs).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct TurnBuff {
    pub turn: i32,
    pub attack: i32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keywords: Vec<Keyword>,
}

/// R5865213: one attack hit set aside.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct DelayedHit {
    pub source: CardInstance,
    pub target_id: String,
    pub amount: i32,
    pub player: PlayerId,
    pub due: i32,
}

/// R5865209: "can attack N times per turn", each attack `percent`% of base Attack above the last.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct AttackRamp {
    pub attacks: i32,
    pub percent: i32,
    /// R8389002 (VG #69 Devastation Flail): attacking a hero spends every attack left this turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub ends_on_hero: Option<bool>,
}

/// R5237001 (FvH #7, #8): "+N Attack and <keywords>" for one or two turns, while `player` has started fewer
/// than `until_turns_started`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct TimedBuff {
    pub player: PlayerId,
    pub until_turns_started: i32,
    pub attack: i32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keywords: Vec<Keyword>,
    /// R9663032: holds through that turn of `player`'s too, to its end.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(type = "true", optional))]
    pub through: Option<bool>,
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct CardInstance {
    pub id: String,
    pub def_id: String,
    pub owner: PlayerId,
    pub controller: PlayerId,
    pub radiant: bool,
    pub zone: Zone,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub position: Option<Position>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub summoned_turn: Option<i32>,
    pub damage: i32,
    pub buffs: AttackHealth,
    pub granted_keywords: Vec<Keyword>,
    pub vanilla: bool,
    pub cost_mod: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub cost_override: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub x: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub embiggened: Option<bool>,
    /// R1181003 (Meditative+ #23): the Embiggened version's own price, before modifiers (R65); cleared by
    /// R766. Only v0.6.8d and older games carry it (R4350000).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub embiggen_cost_override: Option<i32>,
    /// R4350000 (Meditative+ #23): no Embiggen premium (`mana::dearer_premium`, R5109000); cleared by R766,
    /// as prices are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub no_embiggen_premium: Option<bool>,
    pub counters: Counters,
    #[cfg_attr(feature = "ts", ts(type = "Record<string, unknown>"))]
    pub memory: IndexMap<String, Value>,
    /// §4.1, R636: the turn's exertion (see `Exertion`).
    pub exertion: Exertion,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub stats_override: Option<AttackHealth>,
    /// §7: the radiant Bread Token's "Armor X", its X/X's X, set beside `statsOverride`, substituted by
    /// `faceOf`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub armor_override: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub return_to_hand_at_end_of_turn: Option<bool>,
    /// Indestructible would-destroy: no Taunt this turn (R46).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub taunt_suppressed_turn: Option<i32>,
    /// R4587000: read by layers.rs while its turn is now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub turn_buff: Option<TurnBuff>,
    /// R5237001: set by `effects::turn_buff::grant_for_turns`; R78 clears it (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub timed_buffs: Option<Vec<TimedBuff>>,
    /// A backrow card with a public identity, e.g. a fired Field Trap (R33).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub face_up: Option<bool>,
    /// R638: an armed backrow Trap both players may read (not face-up); R78 clears it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub revealed: Option<bool>,
    /// The source of the lethal (or Poisonous) hit, for "destroys a unit" (R42, R89; `damage.creditKiller`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub last_damaged_by: Option<String>,
    /// Divine Shield absorbed a hit: gone until granted again (§6.1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub divine_shield_spent: Option<bool>,
    /// Destroyed by an effect; the next state check collects it (§4.5, §6.3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub marked_destroyed: Option<bool>,
    /// MD-D31, R1124: damaged by an exile-on-damage card; the next state check exiles it before deaths (§4.4
    /// step 7, §4.5 step 1), with no Death or Reborn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub marked_exiled: Option<bool>,
    /// R4205000: destroyed by a steal with no room (§6.3 Steal): neither Indestructible (R46) nor a "would
    /// die" replacement saves it; a destroy-to-exile aura exiles it (R1849002). R78 clears it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub unpreventable_destroy: Option<bool>,
    /// Came back through Reborn, so no longer has it (§4.5 step 4).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub reborn_spent: Option<bool>,
    /// R311: what the owner was shown of this card entering their library (`own_library::show_to_owner`),
    /// read only by `view_for`'s library list (R310); absent if never shown (R312). A change made inside the
    /// library, where nobody sees it, leaves this as it was (§9.1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub known_as: Option<KnownAs>,
    // ---- Patch v0.2.0: rides a card through every zone (R78 leaves these alone) ----
    /// B3.4, R386: Degrade, Upgrade and KY's Constant's changes (`tuning.rs`), kept in every zone; a copy
    /// keeps it, a Transform drops it, a Fuse sums it (R57, R102).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub tuning: Option<Tuning>,
    /// B3.3, R385, R638: the Brittle count and start turn, first tick two player-turns behind (`brittle.rs`);
    /// ticks on the field only, `since` reset on entering. Never copied (R57); spent, it goes with R78's
    /// reset (R441). `printed`: a Vanilla switches it off (B3.3 rule 5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub brittle: Option<BrittleCounter>,
    /// R10343020: this card is the right card of a Two-Man pair: beneath the card it stands behind, and acting
    /// (`zones::acting_in`). Off the field and atop a pile it is unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub two_man: Option<bool>,
    /// R5236000, R5236004: Durability spent this stay (`subsystems::activate::spend_durability`), shared by
    /// all Activates; R78 clears it, Refresh never does (R5236003) (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub durability_spent: Option<i32>,
    /// R5865001: what missed crit rolls took off the chance; R78 clears it (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub crit_spent: Option<i32>,
    /// R5865202: the last turn a hit dealt it 1 or more, while the game keeps the record (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub damaged_on_turn: Option<i32>,
    /// R5865209: an attack ramp (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub attack_ramp: Option<AttackRamp>,
    /// R5865217: its declared attack's first-attack rider, spent by that combat's strike (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub attack_rider: Option<crate::script::FirstAttackRider>,
    /// R5865216: the type it was made (R78's reset clears it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub became: Option<CardType>,
    /// R2179001: Temporary X's count after its first end of turn in hand (`temporary.rs`); kept in every
    /// zone, never copied (R57).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub temporary: Option<i32>,
    /// B5 E39: lasting instructions kept through every zone (`enchantments.rs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub enchantments: Option<Vec<Enchantment>>,
    /// B5 E35: Berserk (`effects::statuses::go_berserk`, Classic+ #19.2): its card makes the forced attacks.
    /// A Vanilla keeps it, R78 clears it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub berserk: Option<bool>,
    /// R1174000: Frozen (`effects::statuses::freeze`): no attack or position switch. Thaws at the cleanup of
    /// its controller's first turn numbered this or later (`freeze::thaw_turn`); R78 and a Vanilla clear it
    /// (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub frozen: Option<i32>,
    /// R9243000: how many of its controller's turns `frozen` lasts, when over one ("Freeze for two turns",
    /// R8341003), so a change of control restamps the full length; goes with `frozen` (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub frozen_turns: Option<i32>,
    /// R1839000: Dormant (`slumber.rs`, `StaticFlags.slumber`) until an awakening or R78's reset (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub slumber: Option<Slumber>,
    /// R3039000: awakened (`slumber::awaken_card`), so never Dormant again; survives every zone, R78 and
    /// R766, never in a copy, Transform or fresh Dormant Starship (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub awakened: Option<bool>,
    /// R1852000, R1852005: started by its hull text (`StaticFlags.starshipHull`) on entering the field; R78
    /// clears it (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub starship: Option<StarshipMemory>,
    /// R429: this card's plays, this one included, counted at §10.5 step 4 (casts too, R70) if its script
    /// asks (`StaticFlags.countsPlays`, #31); kept through R78's reset, restarted by a copy (R57).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub times_played: Option<i32>,
    /// R783013 (upheld by R3039001): Flashback used up (`layers`); survives every zone, R78 and R766, never
    /// in a copy or Transform.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub flashback_spent: Option<bool>,
    /// ME-CN, R1300: shown in Chinese (`effects::translate`), so CN (`query::tags_of`, R1176000); survives
    /// every zone, R78, R766 and a copy, not a Transform.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub chinese: Option<bool>,
    /// R10742016: the element a Feng Shui set in its player's hand, in place of its index's (R980), until it leaves
    /// the field or changes form.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub element: Option<CardElement>,
    /// MD-B6, R943 (ME-CREATED): minted in-game, not dealt. Public only where the viewer may read the card;
    /// survives every zone, R78 and R766.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub created: Option<bool>,
    /// R783004, R1040, R1044: set face-down as a Trap by its Cloaked, unrevealed; only its controller may
    /// read it (R33, R1046); R78 clears it (R1045).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub set_as: Option<SetAs>,
    /// MD-B15, R923: tags an effect gave (`effects::grant_tag`, Meditative #35), read by `query::tags_of`.
    /// They survive every zone, R78 and R766; copies keep, Fuses unite, Transforms drop them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub granted_tags: Option<Vec<Tag>>,
    /// ME-GRANT (MD-D13): granted Death abilities, in order; R78 clears them, otherwise as `granted_tags`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub grants: Option<Vec<Grant>>,
    /// R1848003 (Stinkyscape #102): the X an X-cost card is set at, its exact price (R65); kept in hand,
    /// library and bounce like `costOverride` until R766; never copied (R57).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub fixed_x: Option<i32>,
    /// R5865303, R5865304 (VG #62.1 Second Jolt, #75, #80.3–#80.5): numbers printed on this card as it was
    /// made (`effects::stamp`, `addToHand`'s `stamped`): a damage, a heal, which one effect it has. Kept
    /// through every zone, reset and copy, not a Transform (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub stamped: Option<IndexMap<String, i32>>,
    /// R5865314 (VG #54 Viola): the plays it tracks (`effects::track_play`), oldest first, public; R78 clears
    /// them (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub tracked_plays: Option<Vec<crate::recursion_log::FaceUpPlay>>,
    /// R1845000: hidden Nerfs landing at §10.5 step 3 of its next play or cast (R1845001); kept in every
    /// zone, not by a copy or Transform (R57) (D3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub hidden_nerfs: Option<i32>,
    /// R5238001: a secret grant's disguise (`effects::secret_grant`): keywords the other seat sees on target
    /// and decoys alike, so it cannot tell which holds it; R78 clears it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub shown_to_opponent: Option<Vec<Keyword>>,
    /// R3536000: has evolved, so never again until R78's reset; only `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub evolved: Option<bool>,
    /// R3536002: will enter the field evolved; kept in every zone until the state check after it enters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub enters_evolved: Option<bool>,
    /// R3546000: GIGA, filling four zones; stamped on entering or by a keeping Fuse (R5359000); R78 clears
    /// it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub giga: Option<bool>,
    /// R5865215: fills three unit zones; stamped on entering, cleared by R78's reset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub wide: Option<bool>,
    /// R3548001: the Woozy counter stamped on arrival, for its owner's view; R78 clears it. Stored under the
    /// old name, so older games hash as filed (R5181000).
    #[serde(rename = "tipsy", default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub woozy: Option<WoozyStamp>,
    /// R3554003: the slashed board half it was cast or stands on; R78 clears it (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub half: Option<Half>,
    /// R3554007: its shared damage chain (S+ #7); R78 clears it (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub shared_chain: Option<u32>,
    /// R3554007: its split damage chain. As `shared_chain`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub split_chain: Option<u32>,
    /// R4592002: whose deck it started in, kept through every zone and reset, not by a copy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub started_in: Option<PlayerId>,
    /// R4591000: a set Attack this turn (`effects::firewall::attack_set_this_turn`), read after every layer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub attack_this_turn: Option<TurnAttack>,
    /// R4591001: until its caster's next turn (`effects::firewall::is_contained`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub contained: Option<ContainedUntil>,
    /// R5865401, R5865403: Mighty progress in hand, then the options it resolved with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub heroic: Option<crate::heroic::HeroicMemory>,
    /// R6554000: what a given Lucky or Unlucky cancelled off the face's opposite, by keyword, the given entry
    /// lowered beside it (`luck::settle`); R78 clears it with the given keywords (R215).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub given_luck_cancelled: Option<IndexMap<String, i32>>,
    /// R7771000 (VG #209 to #213): the natural rank, `NATURAL_RANK_MIN` to `NATURAL_RANK_MAX`, drawn at the
    /// first state check that finds it in a hand, a graveyard or on the field while a ranked Field Spell
    /// stands (`ranks::settle_ranks`); survives every zone, R78 and R766 (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub rank: Option<i32>,
    /// R7771004: its rank shifts this stay (`effects::shift_rank`, VG #211); R78 clears it (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub rank_shift: Option<i32>,
}

macro_rules! copy_of_card {
    ($card:ident; $($field:ident),+ $(,)?) => {
        CardInstance {
            memory: copy_of_memory(&$card.memory),
            $($field: $card.$field.clone(),)+
        }
    };
}

/// As derived, but for an empty `memory`, whose copy costs more than a plain card's rest.
impl Clone for CardInstance {
    fn clone(&self) -> CardInstance {
        copy_of_card!(
            self;
            id, def_id, owner, controller, radiant, zone, position, summoned_turn, damage,
            buffs, granted_keywords, vanilla, cost_mod, cost_override, x, embiggened,
            embiggen_cost_override, no_embiggen_premium, counters, exertion, stats_override,
            armor_override, return_to_hand_at_end_of_turn, taunt_suppressed_turn, turn_buff,
            timed_buffs, face_up, revealed, last_damaged_by, divine_shield_spent,
            marked_destroyed, marked_exiled, unpreventable_destroy, reborn_spent, known_as,
            tuning, brittle, durability_spent, crit_spent, damaged_on_turn, attack_ramp,
            attack_rider, became, temporary, enchantments, berserk, frozen, frozen_turns,
            slumber, awakened, starship, times_played, flashback_spent, chinese, element,
            created, set_as, granted_tags, grants, fixed_x, stamped, tracked_plays, hidden_nerfs,
            shown_to_opponent, evolved, enters_evolved, giga, wide, woozy, half, shared_chain,
            split_chain, started_in, attack_this_turn, contained, heroic, given_luck_cancelled,
            rank, rank_shift, two_man,
        )
    }
}

fn copy_of_memory(memory: &IndexMap<String, Value>) -> IndexMap<String, Value> {
    if memory.is_empty() {
        IndexMap::new()
    } else {
        memory.clone()
    }
}

/// R783004, R1040, R1044: what a face-down set Trap carries until revealed: `cloaked`, set turn, Echo (none
/// since v0.3.7, R1045), and `revealing`, its Spell text resolving now (face-up, or under Meditative #99,
/// R3806000).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct SetAs {
    pub reveal: RevealAt,
    pub set_turn: i32,
    /// R1045: the Echo stamped when set; none since v0.3.7: Radiant Paranoia's is read on reveal
    /// (`alt_play::reveal_echo_bonus`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub echo: Option<i32>,
    /// R1044: its Spell text is resolving, on reveal or set under Paranoia (R3806000); only `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub revealing: Option<bool>,
}

/// B5 E12, R452: a cast choosing at random (`random`) and/or narrowing target picks to enemies
/// (`targetEnemies`); `casts` counts a random cast's casts against RANDOM_CAST_CHAIN_CAP.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct CastMode {
    pub instance_id: String,
    pub player: PlayerId,
    pub random: bool,
    pub target_enemies: bool,
    pub casts: i32,
    /// R1850004: picks only its caster's hero and permanents, else the declaration passes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub friends_only: Option<bool>,
}

/// A unit zone holds a Stack pile, top card first (§3.2).
pub type Pile = Vec<CardInstance>;

/// B3.1 rule 6: an "Animated on your turn" card's backrow zone, held for its return (SPEC §10.1).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct HomeZone {
    pub instance_id: String,
    pub zone: ZoneRef,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(tag = "until", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum ModifierExpiry {
    ThisTurn {
        turn: i32,
    },
    /// Through that player's next turn; `fromTurn` is the turn of creation (R48).
    NextTurnOf {
        player: PlayerId,
        from_turn: i32,
    },
    Used,
    Never,
    /// R5865305 (VG #82 DC Glitch): through the cleanup of `player`'s turn once their `turns_started` reaches
    /// `turns_started`.
    ThroughOwnTurn {
        player: PlayerId,
        turns_started: i32,
    },
}

/// One price rung (E15). `types`: by running face (B2.7, `faces::card_type_of`), all if absent; `minCost`: a
/// "Cost (N)+" threshold on the flat rungs' price (R363); `amount` adds; `setTo`, "costs (N)", beats every
/// add.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash, Default)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct CostRule {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub types: Option<Vec<CardType>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub min_cost: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub amount: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub set_to: Option<i32>,
    /// R4577003 (Infinite Assault #18): only Created cards (`query::is_created`, R943).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub created: Option<bool>,
    /// R4577003 ("but not less than (1)"): `amount`'s floor, never lifting a cheaper card.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub floor: Option<i32>,
    /// R4592002 (Infinite Assault #187): only cards that started in the opponent's deck.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub from_opponents_deck: Option<bool>,
    /// R9686005 (VG #178): only this card, by identity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub def_id: Option<String>,
}

/// What a player modifier does, by `kind` (TS: the union half of `PlayerModifier`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum ModifierKind {
    /// `minCurrentCost`: R48, R363, a "Cost (4)+" bar (#77). `onlyType`: "Spell" (§8.2 #35) or "Unit" (IA
    /// #60).
    CostDiscount {
        amount: i32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "\"Spell\" | \"Unit\""))]
        only_type: Option<CardType>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        min_current_cost: Option<i32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        once_per_turn: Option<bool>,
    },
    EchoNextSpell {
        amount: i32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        source_id: Option<String>,
    },
    RadiantFirstCheapCard {
        max_cost: i32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        used_turn: Option<i32>,
    },
    ComboDraw {
        amount: i32,
    },
    QuickstrikerDamage,
    /// R831005 (Meditative #53): their next play or cast (R70) becomes Radiant; expiry `thisTurn`.
    RadiantNextPlay,
    /// R9067000 (VG #190): each card they play, never a cast, becomes Radiant; no play spends it.
    RadiantPlays,
    /// R9994005 (VG #190 Midas's Touch): their first `plays` cards played each turn become Radiant.
    RadiantFirstPlays {
        plays: i32,
    },
    // ---- v0.2.0 modifier kinds: play pipeline (E15 costs, E39 stamping, Devil's Pact) ---- E15, E39, R455:
    // a price rule on this player's cards (`cost_rules.rs`), e.g. Classic #2's "next Trap … costs (2) less"
    // or "(1) more during their next turn" (R48's `nextTurnOf`).
    CostRule {
        rule: CostRule,
    },
    /// Classic+ #14 Forever&: the next Spell they play gains this enchantment (E39).
    EnchantNextSpell {
        enchantment: Enchantment,
    },
    /// Classic #23, R449: each card they play (casts too, R70) is replaced at §10.5 step 3 by a new `defId`
    /// resolving as that play (`play_steps::replace_played_card`).
    ReplacePlays {
        def_id: String,
        radiant: bool,
    },
    // ---- v0.2.0 modifier kinds: activate and turn (E28 rest of the game) ----
    /// B5 E10, R456: the turn ends after `actionsLeft` more main-phase actions: 0 once what is resolving
    /// resolves (Classic+ #26), 1 after one more; `byInstanceId` is the source. Expiry `thisTurn`
    /// (`reduce.rs` counts).
    TurnEnds {
        actions_left: i32,
        by_instance_id: Option<String>,
    },
    /// B5 E28, R458: "at the start of your turn, …" for the game (Classic+ #52): `resume` re-enters each turn
    /// start, in R62's delayed stage by `seq`; `ranTurn` stops a paused stage rerunning it; `label` is its
    /// badge (R169). `atEnd` (R1861002, Stinkyscape #39): at turn end.
    StartOfTurnEffect {
        seq: u32,
        resume: Resume,
        label: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        ran_turn: Option<i32>,
        /// R1861002: due at the end of their turns. Only `Some(true)`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        at_end: Option<bool>,
    },
    // ---- v0.2.0 modifier kinds: damage and combat (E8 heal into damage) ----
    /// B5 E8: a heal of X on this player's enemy deals X Pierce damage instead (Classic+ #22). `converterId`,
    /// not `sourceId`: `endOrphanedModifiers` would end it, as the converter is a Trap in its graveyard.
    HealToDamage {
        converter_id: String,
    },
    /// R757: #98's Armor Up (`damage::hero_armor_of`), until the cleanup ending the opponent's next turn
    /// (expiry `nextTurnOf` the opponent).
    HeroArmor {
        amount: i32,
    },
    /// R7767007 (VG #215.3 The Third Winter): "Freeze your hero" (expiry `nextTurnOf` the player): each of
    /// their turns ends once it reaches its main phase with nothing resolving (`reduce`'s due turns), so they
    /// take no action; `byInstanceId` is the source.
    HeroFrozen {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        by_instance_id: Option<String>,
    },
    /// R7767006 (VG #190's Payday Loan): at the end of each of their turns their max mana falls by `amount`
    /// (`mana::pay_max_mana_upkeep`), as `loseMaxMana` takes it; expiry `never`. `fromTurn`: made during that
    /// turn's end, which it skips.
    MaxManaUpkeep {
        amount: i32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        from_turn: Option<i32>,
        /// R8566015: crystals stopped growing (§2.3); never `false`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        no_growth: Option<bool>,
    },
    /// R848 (Meditative #20): a chosen alternative win condition (expiry `never`, R458); any one wins.
    AltWin {
        condition: AltWinCondition,
        threshold: i32,
    },
    /// MD-B22, R946: Showdown's watcher (Meditative #98 Radiant): this turn, after a card of theirs enters
    /// their zone in `lane`, `resume` re-enters with its id; `label` is its badge (R169).
    LaneWatch {
        lane: i32,
        resume: Resume,
        label: String,
    },
    /// R5237000 (FvH #4): "whenever you summon a Unit, …": `LaneWatch` in any lane (`unitsOnly`: Units only);
    /// `label` is its badge (R169).
    SummonWatch {
        resume: Resume,
        label: String,
        /// Only ever `Some(true)`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        units_only: Option<bool>,
    },
    /// MD-C21, R1021: Meditative #48: their hero takes 0 damage (`damage::hero_damage_cap`, §4.4 step 3),
    /// expiring as R757's Armor Up.
    HeroImmune,
    /// R4591004 (IA #168): their Units take no damage instance at all, so Divine Shield stays (as in
    /// R1849000); expires as R757's Armor Up.
    UnitsImmune,
    // ---- Meditative+ (docs/meditative-plus-set.md MP5, issue #1180) ----
    /// R1180001 (Meditative+ #11): "Spell Damage +N this turn", added at §4.4 step 0
    /// (`damage::spell_damage_of`); sourceless, so it outlasts its card. Expiry `thisTurn`.
    SpellDamage {
        amount: i32,
    },
    /// R1180004 (Meditative+ #6): the next face-up Spell from hand costs `multiple` times its cost in health,
    /// not mana (`mana::health_price_rule`), and gains `echo` Echo. Expiry `used`; a newer one replaces it.
    HealthPrice {
        multiple: i32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        echo: Option<i32>,
    },
    // ---- Stinkyscape (issue #1848) ----
    /// R1848002 (Stinkyscape #13): the next face-up Spell (casts too, R70) gets `keyword` at §10.5 step 4
    /// (`play_steps::give_next_spell_keywords`), spending all such. Expiry `thisTurn`.
    KeywordNextSpell {
        keyword: Keyword,
    },
    /// R4590001 (IA #130): the next face-up Spell's targets are random
    /// (`random_targets::play_targets_random`), spent at §10.5 step 4, not by a countered play (R90) or a
    /// cast (R70).
    RandomTargetsNextSpell,
    // ---- Stinkyscape's Starship (issue #1852) ----
    /// R1852006: "Your Starship launch costs (N)", next Activate launch only (`starship::launch_cost`), least
    /// of several; expiry `used`.
    StarshipLaunchCost {
        cost: i32,
    },
    // ---- Stinkyscape's drones (issue #1863) ----
    /// R1863000 (Stinkyscape #44): "the first time you play each …": after the first resolved play (casts
    /// too, R70) of each of `def_ids`, `resume` re-enters with its `defId`, removed from `def_ids`; `label`
    /// is its badge (R169).
    PlayWatch {
        def_ids: Vec<String>,
        resume: Resume,
        label: String,
    },
    // ---- Stinkyscape's Calls to Chaos (issue #1882) ----
    /// R1882004 (Stinkyscape #150, entry 8): "whenever an Acclaimed card dies, …": after each `destroyed` of
    /// a card printing `tag`, `resume` re-enters as its controller; `label` is its badge (R169).
    DeathWatch {
        tag: crate::wire::Tag,
        resume: Resume,
        label: String,
    },
    // ---- Stinkyscape+'s Calls to Chaos (issue #3570) ----
    /// R3570004 (Stinkyscape+ #142, entry 8): "when you launch a Starship, …": after each `starshipLaunched`
    /// of its holder, `resume` re-enters as the holder. Expiry `never`; `label` is its badge (R169).
    LaunchWatch {
        resume: Resume,
        label: String,
    },
    /// R7782009: runs `resume` after its holder's crits, `answered` times on `turn` at most.
    CritWatch {
        resume: Resume,
        label: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        turn: Option<i32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        answered: Option<i32>,
    },
    // ---- Stinkyscape's War Doctrines (issue #1859) ----
    /// R1859007: "your Units have Trample": their Units on the field have `keyword` (§10.4) unless Vanilla,
    /// Dormant or buried (`layers::lent_by_player`). R1870004: with expiry `nextTurnOf`
    /// (`mana::modifier_is_live`). R4508000: a Spell's skips Units Immune to Spells (§6.1, R4453000).
    UnitsHaveKeyword {
        keyword: Keyword,
        /// R4508000: a Spell made it: Immune to Spells blocks it (§6.1, R4453000).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        from_spell: Option<bool>,
    },
    /// R4586006 (Infinite Assault #33): their Units on the field have `amount` more Attack
    /// (`layers::attack_lent_by_player`), gated as R1859007, floored at 0 (§10.4). Expiry `nextTurnOf` the
    /// caster (R757) or, R4588000, R4594002, `thisTurn`.
    UnitsAttack {
        amount: i32,
        /// R4594002: a Spell made it: Immune to Spells blocks it (§6.1, R4453000).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        from_spell: Option<bool>,
    },
    /// R5237007 (FvH #73): their Units on the field with one of `tags` (any, absent) have `attack` more
    /// Attack and `health` more max Health (`layers::stats_lent_by_player`), gated as R1859007.
    UnitsStats {
        attack: i32,
        health: i32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        tags: Option<Vec<crate::wire::Tag>>,
        /// A Spell made it: Immune to Spells blocks it (R4508000).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        from_spell: Option<bool>,
    },
    /// R5237008 (FvH #95 Radiant): every card they control on the field or resolving has `keyword`
    /// (`layers::lent_to_cards`), unless Vanilla, Dormant or buried. Expiry `never`.
    CardsHaveKeyword {
        keyword: Keyword,
        /// A Spell made it: Immune to Spells blocks it (R4508000).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        from_spell: Option<bool>,
    },
    // ---- Stinkyscape+ Balance Changes V (issue #4353) ----
    /// R4353020 (Stinkyscape+ #79): empty-library draws still announce (`fatigue`) but deal no damage
    /// (`draw::draw_one`). Expiry `never`.
    FatigueImmune,
    // ---- Felinors vs Humans Balance Changes IV (issue #5700) ----
    /// R5700060 (FvH #100's entry 7): every Unit and Field Spell they control on the field, in hand, deck or
    /// graveyard, or resolving, has GIGA (`layers::lasting_giga`), arrivals too. Expiry `never`.
    GigaUnitsAndFieldSpells,
    // ---- Vainglorious (issue #5865) ----
    /// R5865301 (VG #19 Minion's Foot): the next card they play face-up from hand gains Lucky `amount`, all
    /// such modifiers spent and summed (`play_steps::give_next_card_lucky`). Expiry `used`.
    LuckyNextCard {
        amount: i32,
    },
    /// R5865312 (VG #80.5 Mechanic Break mk3): infinite luck for the game (`query::lucky_on`,
    /// `query::luck_of`, `crit`). Expiry `never`.
    InfiniteLuck,
    /// R7783000: their cards' net luck is `amount` more. Expiry `never`.
    PlayerLucky {
        amount: i32,
    },
    /// R7783003: their hand has `keyword`. Expiry `never`.
    HandHasKeyword {
        keyword: Keyword,
    },
    /// R7783003: `resume` runs after each of their Disenchants. Expiry `never`.
    DisenchantWatch {
        resume: Resume,
        label: String,
    },
}

/// A player modifier (§10.1 `PlayerState.mods`): `{ id; expiry } & (kind union)`, flattened.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct PlayerModifier {
    pub id: String,
    pub expiry: ModifierExpiry,
    #[serde(flatten)]
    pub kind: ModifierKind,
}

/// `GameState.makers`' entry (R4672001): the maker of a Created card, on the face it ran.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct MakerRecord {
    pub card: String,
    pub radiant: bool,
    /// R8748000: the seats that could read the maker then; empty in older saves.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<PlayerId>>", optional))]
    pub readers: Vec<PlayerId>,
}

/// `DelayedEffect.at`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct DelayedAt {
    /// Only `Phase::Start` or `Phase::End` (TS `"start" | "end"`).
    #[cfg_attr(feature = "ts", ts(type = "\"start\" | \"end\""))]
    pub phase: Phase,
    pub player: PlayerId,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct DelayedEffect {
    pub id: String,
    /// Whose script scheduled it, for R68's creation order.
    pub seq: u32,
    pub owner: PlayerId,
    pub at: DelayedAt,
    /// B5 E27, R458: the first turn whose boundary may run it (Classic #37 Radiant's "*next* turn" is now
    /// plus one); absent, the next.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub not_before: Option<i32>,
    /// A serializable continuation (§10.6).
    pub resume: Resume,
    /// R174: the field instance it is aimed at (#50), dropped as that leaves the field
    /// (`zones::move_to_zone`), so a returning card is a new arrival and R76's fizzle holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub watch: Option<String>,
    /// R1140 (ME-HANDMARK, Meditative #76): the hand cards aimed at, in pick order, each dropped as it leaves
    /// the hand (`zones::forget_hand_watch`) (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub hand_watch: Option<Vec<String>>,
    /// R1181000 (Meditative+ #4): `at.player`'s `turns_started` when it comes due (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub due_own_turn: Option<i32>,
    /// R1181000: the countdown badge's caption on its owner's side (R169), if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub label: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct Resume {
    pub def_id: String,
    pub hook: String,
    /// A named step, as the script wrote it (§10.6).
    pub step: String,
    pub radiant: bool,
    /// The script's instance, when it still exists.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub instance_id: Option<String>,
    #[cfg_attr(feature = "ts", ts(type = "Record<string, unknown>"))]
    pub data: IndexMap<String, Value>,
}

/// One paused step (§9.3: "mid-action choices are state, not callbacks"), naming a continuation, never a
/// closure, so it survives JSON (`work.rs`).
///
/// §10.3: an emitted event waiting for the trigger loop.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct DispatchItem {
    pub id: String,
    pub seq: u32,
    pub event: GameEvent,
}

/// R30: a spell's pending Echo repeats, waiting out the first resolution's prompt (§10.6, `work.rs`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct EchoItem {
    pub id: String,
    pub seq: u32,
    pub instance_id: String,
    pub controller: PlayerId,
    /// Repeats still owed to this instance.
    pub remaining: i32,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct WorkItem {
    pub id: String,
    /// Creation order, so the queue is deterministic (R68).
    pub seq: u32,
    pub owner: PlayerId,
    pub resume: Resume,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct PromptOption {
    pub key: String,
    pub label: String,
    pub selection: Selection,
    /// B5 E18: its share of `budget`: a `pick`'s R65 cost, a `market` lot's price, a barter's yuan negated
    /// (R1000, R1001).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub cost: Option<i32>,
    /// The option shows a Radiant face. Only `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub radiant: Option<bool>,
}

/// R5718000: a zone, or a whole lane (no `player`, `row`), a `mode` option names (`prompts::prompt_places`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BoardPlace {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub player: Option<PlayerId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub row: Option<Row>,
    pub lane: i32,
}

impl BoardPlace {
    pub fn lane(lane: i32) -> BoardPlace {
        BoardPlace {
            player: None,
            row: None,
            lane,
        }
    }

    pub fn zone(player: PlayerId, row: Row, lane: i32) -> BoardPlace {
        BoardPlace {
            player: Some(player),
            row: Some(row),
            lane,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct PendingChoice {
    pub id: String,
    pub player_id: PlayerId,
    pub kind: PromptKind,
    pub prompt: String,
    pub options: Vec<PromptOption>,
    pub min: i32,
    pub max: i32,
    /// B5 E18: a `pick` prompt's total `cost` cap (Classic #44's "(5) or less") or a `market` prompt's yuan
    /// left (R1000) (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub budget: Option<i32>,
    /// A `craft` mode past Meditative #17's: Scratch Pad's canvas or a potion frame (R1182000 to R1182002)
    /// (D9).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub craft_mode: Option<CraftMode>,
    /// R1563007: the only blocks a `craft` answer may use (D9).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub craft_offer: Option<crate::wire::CraftOffer>,
    /// R1184000: right answers so far in a sequenced `answer` prompt (Meditative+ #20), which offers Stop
    /// (`prompts::ANSWER_STOP_KEY`) (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub streak: Option<i32>,
    /// R7769010: a `market` prompt's money when not yuan (the item shop's gold) (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub money: Option<crate::wire::MarketMoney>,
    pub resume: Resume,
}

/// §2.1 step 3, R265: one seat's open mulligan: `prompt` offers its opening hand; `keep` is its sealed
/// answer, never read before both answer (R266).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct MulliganSeat {
    pub prompt: PendingChoice,
    pub keep: Option<Vec<String>>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct QueuedTrigger {
    pub id: String,
    pub seq: u32,
    pub instance_id: String,
    pub hook: String,
    pub resume: Resume,
}

/// §4.2 step 4 and R44: the attack whose trap window is open, between declaration (exertion spent) and step
/// 5's damage. `combat.rs` opens it, a trap closes it with `effects::combat::cancel_attack` (§6.3 "Cancel an
/// attack"), step 5 reads it back.
///
/// Ids and flags only (§10.1): in My Pawn's window the AI policy drives `reduce`, which clones, so by step 5
/// only ids still name the cards.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct DeclaredAttack {
    /// Distinct from a declaration inside its own window (R44); from `nextSeq`, so replays mint the same ids.
    pub id: String,
    /// The attacker's instance id.
    pub attacker_id: String,
    /// §4.2 step 2: an enemy unit's instance id, or `hero-<player>`.
    pub target_id: String,
    /// Set by `cancel_attack`, so step 5 resolves no combat (§6.3, R44).
    pub cancelled: bool,
    /// R220: who declared it and must still control the attacker at step 5.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub by: Option<PlayerId>,
    /// R220, R174: the field's departures at declaration (`stays::exit_mark`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub exits_from: Option<u32>,
    /// ME-ATTACKSUMMON (R1202): bounce the summoned substitute after combat if on the field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub bounce_after: Option<bool>,
    /// MD-D19, R1122: a window trap re-aimed this at an ally (§4.3); only `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub redirected: Option<bool>,
    /// MD-D20, R1123: after its state check, a fresh copy of each Unit it destroyed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub copies_for: Option<PlayerId>,
    /// R9254007: the card its attacker becomes afterwards.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub becomes: Option<String>,
}

/// MD-D28, R1125: whether an opponent's play was their best-scored card, judged pre-play from their view;
/// never in a view (§10.8).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct PlayJudgement {
    pub instance_id: String,
    pub optimal: bool,
    pub turn: i32,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct TurnLog {
    pub played_ids: Vec<String>,
    pub cards_played: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub unspent_at_end: Option<i32>,
    /// The cost of each play this turn (R56), beside `playedIds`, casts' 0 included (R70); #64's "first card
    /// costing 1 or less" counts per player (R213). `startTurn` clears it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub costs_paid: Option<Vec<i32>>,
    /// B5 E4: this turn's plays by played type (B2.7), casts included (R70), countered never (Classic+ #37);
    /// `startTurn` clears it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub played_by_type: Option<IndexMap<CardType, i32>>,
    /// R1223: mana borrowed this turn; above 0 is "used the credit line" (R1225).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub mana_borrowed: Option<i32>,
    /// R1223: this turn's debt's instalment count. Cleared with the log.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub borrowed_parts: Option<i32>,
    /// R1224: the instalment off this turn's refresh, after forgiveness (the locked crystals).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub mana_locked: Option<i32>,
    /// R3800003: `playedIds`' length as this turn's end began (§2.2), set by the first play during it
    /// (absent, every play came before it, so a game with none hashes as before, R767000), so Classic+ #37
    /// casts only from earlier plays; cleared by `startTurn` and game over.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub played_before_end: Option<i32>,
    /// R4591002 (IA #152): Units that attacked this turn under an attack limit, in order, gone ones included;
    /// a counted one may attack again (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub attackers: Option<Vec<String>>,
    /// R9686002: Units summoned to this side this turn, in order, gone ones included
    /// (`play_rules::note_summoned`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub summoned_units: Option<Vec<String>>,
}

/// `PlayerState.hero`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct HeroState {
    pub health: i32,
    pub armor: i32,
}

/// `PlayerState.mana`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct ManaState {
    pub current: i32,
    pub max: i32,
    pub next_turn_mod: i32,
    pub perm_mod: i32,
}

/// `PlayerState.drawOffer`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct DrawOfferState {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub offered_turn: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub blocked_until: Option<i32>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct NamedDeaths {
    pub turn: i32,
    pub ids: Vec<String>,
}

/// `PlayerState.draws`: B5 E3, E4, R457.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct DrawCount {
    pub turn: i32,
    pub count: i32,
}

/// R1853000–R1853005, R2250002: the shared Marketplace (`marketplace.rs`): each turn start's rolled offers,
/// lots effects added, this turn's quotes.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct Marketplace {
    /// Lots on offer, rolled and added, in the order made.
    pub offers: Vec<MarketOffer>,
    /// R1853002: each catalog Resource's sale price this turn, if any.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<ResourceQuote>>", optional))]
    pub quotes: Vec<ResourceQuote>,
}

/// R1853005, R2250002, R3047002: a lot: a `def_id` card at `price` Credits (`base` before moves) for `owner`
/// alone, its `stock` and copies bought.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct MarketOffer {
    pub def_id: String,
    /// R1853001: sold on its Radiant face. Only `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub radiant: Option<bool>,
    pub base: i32,
    pub price: i32,
    pub stock: i32,
    pub bought: PerPlayer<i32>,
    /// R2250002, R1853005: the one player it is offered to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub owner: Option<PlayerId>,
    /// R1853005: added by an effect for the game, at a fixed price, renewed each owner turn start; absent,
    /// rolled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub fixed: Option<bool>,
    /// R3047002: rolled Buffs, each raising `base` (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub buffs: Option<i32>,
    /// R7580002: each Buff's Upgrade, in the order drawn as the offer rolled: what the buy reports.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub upgrades: Option<Vec<TuningChange>>,
    /// R7580002: what those Upgrades write on the bought card's `tuning`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub tuning: Option<Tuning>,
    /// R10343017: the shop whose contract this is, sold at `price` or, in Radiant mode, at twice it; absent on
    /// any other lot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub shop: Option<MarketShop>,
    /// R8190004: a free Glitch hovers over the lot until its owner buys one or their next roll; buying the
    /// lot then adds Glitch for 0 Credits. Only `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub glitch: Option<bool>,
}

/// R10343017: a shop of the Marketplace, a page of its own in the client.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub enum MarketShop {
    Stinkyscape,
    Vainglorious,
}

/// R1853002: a Resource's Marketplace sale price this turn, on each face.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct ResourceQuote {
    pub def_id: String,
    pub base: i32,
    pub radiant: i32,
}

/// R1183002 (Meditative+ #18): the engine plays their turn `turn` (`subsystems::autopilot`), up to
/// `AUTOPILOT_MAX_ACTIONS`; set by the verb or an aura (R1844000), cleared at cleanup.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct Autopilot {
    pub turn: i32,
    pub actions: i32,
    /// R1844000: R456 actions taken, against an autopilot aura's count.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub aura_actions: Option<i32>,
}

/// R1180006: the last answering card named (R1180005) and its chain count, at most SPELL_ANSWER_CHAIN_CAP.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash, Default)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct AnswerChain {
    pub by: String,
    pub depth: i32,
}

/// R1847000 (Stinkyscape #148): a starscape map, charted at first travel: node n at `nodes[n - 1]`, edge
/// last; `at` their node (0 start); `travelled_on` the last travel's turn (R1847002).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash, Default)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct StarscapeMap {
    pub nodes: Vec<StarscapeReward>,
    pub at: i32,
    pub travelled_on: i32,
}

/// R3548000: a Woozy counter (`woozy.rs`): count and first-rise turn (read by stamps newer than a clearing)
/// (D14).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct WoozyCounter {
    pub count: i32,
    pub since: i32,
}

/// R3548001: the Woozy counter up as a card arrived; R78 clears it.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct WoozyStamp {
    pub player: PlayerId,
    pub level: i32,
    pub turn: i32,
}

/// #936 S3: a Duos side: the team's shared pool and cap, whether this seat's own HP is spent, its starting
/// own
/// HP (B12–B15, `duos_life.rs`); never in 1v1 (B3).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct DuosLife {
    pub pool: i32,
    pub pool_cap: i32,
    pub spent: bool,
    /// R4831000: starting own HP (`duos_seat`, `query::starting_health_of`), absent at DUOS_OWN_HEALTH (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub own_start: Option<i32>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct PlayerState {
    pub hero: HeroState,
    pub mana: ManaState,
    pub hand: Vec<CardInstance>,
    pub library: Vec<CardInstance>,
    pub graveyard: Vec<CardInstance>,
    pub exile: Vec<CardInstance>,
    /// Cards mid-resolution: a Spell between its play and its graveyard (§10.5).
    pub resolving: Vec<CardInstance>,
    pub units: Vec<Option<Pile>>,
    pub backrow: Vec<Option<CardInstance>>,
    pub locks: RowFlags,
    pub mods: Vec<PlayerModifier>,
    pub turn_log: TurnLog,
    pub draw_offer: DrawOfferState,
    pub fatigue_count: i32,
    /// Turns started, for the mana refresh (§2.3).
    pub turns_started: i32,
    /// R1223: instalments due at each coming refresh, next first, trailing zeros trimmed (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub owed_instalments: Option<Vec<i32>>,
    /// My Pawn: the AI policy plays out this turn (R44).
    pub ai_turn: bool,
    /// R180: this seat's handicap, never HUMAN_HANDICAP (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub handicap: Option<Handicap>,
    /// R4595000: the public sets this seat was dealt from, which determinization samples unseen cards from;
    /// absent, it names none (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub deck_sets: Option<Vec<SetName>>,
    /// R345: `Some(false)` once R82's automatic turn end is off (`setAutoEndTurn`), deleted when back on
    /// (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "false"))]
    pub auto_end_turn: Option<bool>,
    // ---- v0.2.0 player fields: field (B3.1, E20, E21, E22) ----
    /// B5 E21: the dormant cards beneath each backrow top, top first, by lane (index lane − 1), face-down and
    /// buried (`zones::is_buried`); only the top, in `backrow`, acts (§3.2, R13). Absent with no pile (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub backrow_piles: Option<Vec<Vec<CardInstance>>>,
    /// B5 E21, R446: the Unit a backrow carrier holds, by lane (Classic+ #33): a Unit for every rule
    /// (`zones::active_units_of`) that can neither attack nor be attacked (`zones::is_carried`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub carried: Option<Vec<Option<CardInstance>>>,
    // ---- v0.2.0 player fields: play pipeline (E4 play counters, E11) ----
    /// B5 E4, R451: lifetime play records (`play_counts.rs`): `playedByTag` (Classic+ #64, …), casts included
    /// (R70), countered never; `lastFaceUpPlay` (AI Autocomplete) (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub game_log: Option<GameLog>,
    /// R7771005 (VG #212 Boosting Session): the rank of their last card played while the rank system stood
    /// (`ranks::remember_played`) (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub last_played_rank: Option<i32>,
    /// R4589000: their face-up plays and Units that died under them, for Recursion (`recursion_log.rs`); only
    /// with an Infinite Assault (or, R5237013, Plagiarized) card in the game (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub recursion: Option<RecursionLog>,
    // ---- v0.2.0 player fields: activate and turn (E3, E4 draw counts, E10) ----
    /// B5 E3, E4, R457: draws on turn `turn`, fatigue included, stopped ones not; an earlier turn's count
    /// reads as 0, so nothing clears it (`draw::draws_this_turn`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub draws: Option<DrawCount>,
    /// R1838000: Trades on turn `turn`, kept as `draws` (`trade::trades_this_turn`) (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub trades: Option<DrawCount>,
    /// R1838000: Trades per turn once set, else `TRADES_PER_TURN` (`trade::trades_per_turn_of`) (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub trades_per_turn: Option<i32>,
    /// R2176001: S #150's death-watch casts on turn `turn` (R1882004), kept as `draws`
    /// (`call_to_chaos_stinky::death_watch_casts_this_turn`) (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub death_watch_casts: Option<DrawCount>,
    /// R3570004: S+ #142's launch-watch answers on turn `turn`, kept as `death_watch_casts`
    /// (`call_to_chaos_mindustrial_swarm::launch_watch_answers_this_turn`) (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub launch_watch_casts: Option<DrawCount>,
    // ---- Meditative player fields (docs/meditative-set.md M5, ME-HANDCAP) ----
    /// R1143: hand size once an effect set one (Meditative #79), the latest winning (`query::hand_cap_of`),
    /// else `HAND_CAP` (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub hand_cap: Option<i32>,
    /// R5865300 (VG #31 VG Flare): hand cards revealed to the opponent or, R7599000, seen by them
    /// (`revealed_hand::mark_seen`), each until it leaves the hand (`revealed_hand::forget_revealed`); later
    /// arrivals stay hidden (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub revealed_hand_cards: Option<Vec<String>>,
    /// ME-JADE, R961: the public Jade Counter, which only rises (`effects::jade`) (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub jade: Option<i32>,
    /// R8190007: became a Jade Beauty at a Jade Counter of 100 (`effects::jade`); public, only `Some(true)`
    /// (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub jade_beauty: Option<bool>,
    /// R844 (Meditative #18, #19): the `turns_started` index through which refreshes give 0 mana. Absent
    /// while no loss covers a future refresh (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub lost_refresh_through: Option<i32>,
    /// R1854003: crystals effects moved on this player's count (§2.3, inside the cap): negative once stolen
    /// from, positive for a v0.6.9c-or-older steal (`mana::max_mana_for`; R4331001 counts later gains apart)
    /// (D3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub mana_crystals: Option<i32>,
    /// Jlore Jlards (§19.2): the mana the Currency cards of this turn's hand gave, which stands for the crystals
    /// in `mana.max`; absent in every other game.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub resource_mana: Option<i32>,
    /// R4331001: stolen crystals (`mana::move_mana_crystals`), on top of the cap so a steal can pass it; a
    /// steal from them takes these too (D3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub stolen_mana_crystals: Option<i32>,
    /// R5237003 (FvH #18): raises to the mana cap (`effects::mana::raise_mana_cap`), added to
    /// `Handicap.mana_cap` (`mana::mana_cap_of`) (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub mana_cap_bonus: Option<i32>,
    /// R7770008 (VG #127 Silvernail): rows of this side under an opponent's tripwire; a card this player
    /// plays into one Locks its zone after it lands (`effects::lanes::trip_on_play`) (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub tripwires: Option<Vec<crate::wire::Row>>,
    /// R7770010 (VG #106 Lyra): the lane sigils they threw, pulsing at each turn's end (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub lane_sigils: Option<Vec<crate::effects::lanes::LaneSigil>>,
    /// R7770011 (VG #106 Lyra): the bulwarks their cards raised (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub bulwarks: Option<Vec<crate::effects::lanes::Bulwark>>,
    /// R5237002 (FvH #16.2): mana unspent at their last turn end (last Float, R1563000), set at cleanup
    /// (`query::float_last_turn`); only with a Felinors vs Humans card in the game
    /// (`recursion_log::fvh_kept`) (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub last_float: Option<i32>,
    /// R5865202: the last turn a hit dealt this hero 1 or more, while the game keeps the record (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub hero_damaged_on_turn: Option<i32>,
    /// R5865203: health the hero's auras lend it now (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub hero_health_lent: Option<i32>,
    /// R846 (Meditative #19.1): extra turns owed, taken by restarting their turn as it ends (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub extra_turns: Option<i32>,
    /// R847 (Meditative #19.1): a Rift granted them an extra turn, so no later one does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub rift_extra_turn: Option<bool>,
    /// R850 (Meditative #8, #20): an effect won them the game outright (`win_game`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub won_by_effect: Option<bool>,
    /// #936 S3, B12: Duos life, only in a `DuosState` duel (B3); every `hero.health` write reads it via
    /// `duos_life.rs`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub duos: Option<DuosLife>,
    /// R1183002: the autopilot plays the rest of their turn; absent outside it (D9).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub autopilot: Option<Autopilot>,
    /// R1844001: the turn they see the Pareto hint for (the `pareto_hint` verb) (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub pareto_hint: Option<i32>,
    /// R1180006: the answer chain under way against their Spells (R1180005) (D9).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub answer_chain: Option<AnswerChain>,
    // ---- Stinkyscape player fields (#1840, `resources`) ----
    /// R1840005: public Credits, from playing or discarding Resources (R2250001) and selling cards, spent at
    /// the Marketplace (`resources::add_market_credits`); not the credit line (R1223) (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub market_credits: Option<i32>,
    /// R7769004 (VG #172 Crystal Miner): sets added to their Marketplace for the game, in order
    /// (`market_auras::add_market_set`) (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub market_sets: Option<Vec<SetName>>,
    /// R7769024 (VG #98 ICE): card packs opened in game, in order, each slot's card and rolled rarity
    /// (`card_pack::OpenedPack`), which the server grants them after a ranked win (R7769025) (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub opened_packs: Option<Vec<crate::card_pack::OpenedPack>>,
    /// R1843000 (Stinkyscape #18): this turn's votes to remove them (`effects::vote_out`) (D3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub votes: Option<VoteTally>,
    /// R1843002 (Stinkyscape #148.1): they fled (`effects::flee`), leaving this to the other; the game-end
    /// check ends the game on it (D3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub fled: Option<crate::wire::FleeOpponent>,
    /// R1847000: their public starscape map, from their first travel (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub starscape: Option<StarscapeMap>,
    /// R1855003 (Stinkyscape #166, #167): missed Anomaly scans (`effects::scan_for_anomaly`), each raising
    /// later chances (D3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub anomaly_misses: Option<i32>,
    /// R3536004: cards evolved this game (`evolution::begin`) (D3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub evolutions: Option<i32>,
    /// R3540000: the hero's Burn (`afflictions::afflict`), ticking once at turn end (R4154000) (D3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub hero_burn: Option<i32>,
    /// R3540000: the hero's Toxic, as `hero_burn`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub hero_toxic: Option<i32>,
    /// R3548000: the public Woozy counter, stored under the old name, so older games hash as filed
    /// (R5181000).
    #[serde(rename = "tipsy", default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub woozy: Option<WoozyCounter>,
    /// R3560000: the once-a-game firsts used, by key (S+ #120, #121) (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub once_a_game: Option<Vec<String>>,
    /// R5865402: this player's Unlucky outcomes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub unlucky: Option<i32>,
    /// R7759003: Freezes and Vanillas their effects put on enemy cards, only in a game that counts them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub subdued: Option<i32>,
    /// R9652003: Starships launched, if the game counts them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub launches: Option<i32>,
    /// R9663050: `heroic::hits_dealt`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub hits_dealt: Option<i32>,
}

/// R1843000: votes to remove a player on turn `turn` (earlier turns count nothing), one card per definition;
/// `VOTE_TALLY_SIZE` remove them at the game-end check (`win_conditions::vote_check`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct VoteTally {
    pub turn: i32,
    pub ballots: Vec<crate::wire::Ballot>,
}

string_union! {
    /// R848 (Meditative #20): what an alternative win condition measures.
    pub enum AltWinCondition {
        Health = "health",
        Graveyard = "graveyard",
        Board = "board",
    }
}

/// Ceaseless Void's four game counters (R55).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct GameCounters {
    pub drawn: i32,
    pub played: i32,
    pub destroyed: i32,
    pub exiled: i32,
}

/// Nonce dedupe: an applied action and its events (§9.3, `GameState.applied`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct AppliedAction {
    pub nonce: String,
    pub events: Vec<GameEvent>,
    /// R8517000: each event's cause, index for index; empty, and off the wire, for an entry recorded with
    /// none (an older state, a search's copy of a view) (D14).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<crate::wire::EventCause>>", optional))]
    pub causes: Vec<crate::wire::EventCause>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct GameState {
    pub seed: String,
    pub rng_cursor: u32,
    /// Player-turn counter, 1-based, at most TURN_CAP_PLAYER_TURNS (§2.5, R2).
    pub turn: i32,
    pub active: PlayerId,
    pub phase: Phase,
    pub players: PerPlayer<PlayerState>,
    pub pending: Option<PendingChoice>,
    pub trigger_queue: Vec<QueuedTrigger>,
    /// The attack whose trap window is open (§4.2 step 4, R44).
    pub declared_attack: Option<DeclaredAttack>,
    /// MD-D28, R1125: the last judged play's verdict, stored as it began; never in a view (§10.8) (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub play_judgement: Option<PlayJudgement>,
    /// Paused sequences, in order (§9.3, §10.6).
    pub work: Vec<WorkItem>,
    /// R113: how many items the *current* pause cascade has parked. A scope parks its remainder at this index
    /// and advances it, so a cascade lands innermost-first; taking an item resets it to 0, so the next
    /// cascade goes ahead of all still owed. Neither queue nor stack works: a Cry's parked tail runs before
    /// the play steps after it, a prompt opened *inside* that tail before both.
    pub work_cursor: usize,
    /// Echo repeats owed but not yet resolved (R30).
    pub echo_queue: Vec<EchoItem>,
    /// Events not yet dispatched to triggers (§10.3).
    pub dispatch: Vec<DispatchItem>,
    pub delayed: Vec<DelayedEffect>,
    /// Ceaseless Void's four game counters (R55).
    pub counters: GameCounters,
    pub transient_defs: IndexMap<String, CardDef>,
    /// Zones a dying Reborn unit holds until it returns (R64).
    pub reserved: Vec<ZoneRef>,
    /// Players whose mulligan resolved, in seat order (§2.1, R265).
    pub mulliganed: Vec<PlayerId>,
    /// §2.1 step 3, R265: both seats' mulligans, only while open (deal done, `pending` null, phase
    /// `mulligan`) (D14); `pending` stays §10.1's one prompt, the mulligans one sealed-bid step.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub mulligan: Option<PerPlayer<MulliganSeat>>,
    pub result: Option<GameResult>,
    /// Next instance/choice/trigger id, deterministic under replay.
    pub next_id: u32,
    /// Monotonic sequence for R68's creation order.
    pub next_seq: u32,
    /// Nonce dedupe: each applied action's events (§9.3).
    pub applied: Vec<AppliedAction>,
    /// R217: cards the running cast-on-draw chain has cast, its draws included, so R58's cap bounds it; only
    /// while it runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub cast_chain: Option<i32>,
    /// R9131024: Cries triggered since the last action that found nothing waiting, at most
    /// `CRY_TRIGGER_ACTION_CAP`; only while a prompt or owed work waits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub cry_triggers: Option<i32>,
    /// R174: the field's departures, counted, and each card's latest (`stays.rs`): a split sequence resumes
    /// without its earlier events, so "has this card left the field since" reads this.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub field_exits: Option<FieldExits>,
    /// R2396000: gone killers still answering "Whenever this destroys a Unit", as each stood, by victim id;
    /// written by `state_check::collect`, taken by `triggers::dispatch_event_at`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub kill_snapshots: Option<IndexMap<String, CardInstance>>,
    // ---- v0.2.0 game fields: field (B3.1 home zones, E21) ----
    /// B3.1 rule 6, R383: the backrow zone each "Animated on your turn" card returns to at cleanup, held as
    /// R64 holds a Reborn unit's (`zones::is_reserved`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub homes: Option<Vec<HomeZone>>,
    // ---- v0.2.0 game fields: play pipeline (E1 announce, E4 last plays, E12) ----
    /// E12, R452: the running casts that change how choices are made, innermost last; only while their steps
    /// run (`random_cast::with_cast_mode`), never at rest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub casts_resolving: Option<Vec<CastMode>>,
    /// B5 E1, R448: plays with an open announce window, innermost last (`announce.rs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub announcing: Option<Vec<AnnounceRecord>>,
    /// B5 E4: the last Spell anyone played (Classic #57 Echo), never cleared.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub last_spell: Option<PlayRecord>,
    /// R58: cards a cast-on-draw is casting, by drawn id, holding `drawn` until the cast resolves
    /// (`draw_complete.rs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub held_draws: Option<Vec<String>>,
    // ---- v0.2.0 game fields: Core patches and cosmetics (R433) ----
    /// R437: marks for effects still to come (#50's steal), each tied to its delayed effect (`marks.rs`), in
    /// both views; each goes, with a `marked` event, as its effect resolves or fizzles or its card leaves
    /// (R174) (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub marks: Option<Vec<MarkRecord>>,
    // ---- v0.2.0 game fields: cards-plus-c (E30) ----
    /// R417: each seat's last board, a frozen `create_game` input (`subsystems::last_boards`) (D14).
    /// `view_for` never sends it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub last_boards: Option<PerPlayerOpt<Vec<LastBoardEntry>>>,
    /// C+ #35, R419: the field at the last BOARD_HISTORY_DEPTH turn starts; never in a view (§10.8).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub board_history: Option<Vec<BoardSnapshot>>,
    // ---- the Glitch Easter egg (issue #170; R673–R679) ----
    /// R673: "… in the System" cards played by either player (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub system_plays: Option<i32>,
    /// R676: the decks and dealt seats `create_game` began with, for a reset. Never in a view.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub opening: Option<OpeningRecord>,
    /// R676: Glitch resets so far; keys the reset's id numbering (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub resets: Option<i32>,
    /// R676: a reset owed once the drawing action settles (`subsystems::glitch`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub reset_owed: Option<bool>,
    /// R677: Glitch seat swaps; odd means each account holds the other seat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub seat_swaps: Option<i32>,
    /// R678: two other games' boards a Glitch may field, frozen like `lastBoards` (R417, R564).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub glitch_boards: Option<PerPlayerOpt<Vec<LastBoardEntry>>>,
    // ---- Meditative MB05 (ME-SECRET, R860–R865) ----
    /// R860: the hidden choices Mind Games kept (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub secrets: Option<Vec<SecretRecord>>,
    /// R923000: a practice sandbox, the only game taking `ActionBody::Sandbox`; a frozen `create_game` input
    /// (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub sandbox: Option<bool>,
    /// R8352001: a puzzle game (§17): who solves it and where it stops; absent in every other game, which so
    /// hashes as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub puzzle: Option<crate::puzzle::PuzzleGame>,
    /// `skirmish.rs`; absent in every other game.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub skirmish: Option<crate::skirmish::Skirmish>,
    /// R1850003: permanents held beneath a card until it leaves the field (`effects::hold`), in order (D14);
    /// views see `held` events instead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub held: Option<Vec<HeldCard>>,
    /// R1853000: the Marketplace, opened for both by the first Resource or Credits gained (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub marketplace: Option<Marketplace>,
    /// Jlore Jlards (§19): its shop and both sides (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub jlards: Option<crate::jlards::Jlards>,
    /// R3548002: every Warhero Token's worth in Credits, game-wide, once one is minted (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub warhero_worth: Option<i32>,
    /// R3554000: the open Black Hole (S+ #77) (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub black_hole: Option<BlackHole>,
    /// R3554002: the lane the slash voided (S+ #78) (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub slashed_lane: Option<i32>,
    /// R5482004: players a Radiant S+ #78 marked, in order: their Spells cast on one slashed half are cast on
    /// both, Left first (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub both_halves: Option<Vec<PlayerId>>,
    /// R3554007: damage chains made (S+ #7), so the next id is fresh (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub chains_made: Option<u32>,
    /// R8389007: the chains that spread a hit, absent until the first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub spread_chains: Option<Vec<u32>>,
    /// R3558002: hand card pairs that become Radiant when they meet, in order made (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub hand_meets: Option<Vec<HandMeet>>,
    /// R3558001: each hand card's lent Radiance, so the state check can take back what no longer sits beside
    /// its lender (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub radiance_lends: Option<Vec<RadianceLend>>,
    /// R3569000: Tears of the Kwzki Tree resolved: every card is Radiant for the game, later ones at the next
    /// settled check (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub radiant_world: Option<bool>,
    /// R5865202: the game keeps each hit's turn (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub damage_turns: Option<bool>,
    /// R5865213: attack hits set aside (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub delayed_hits: Option<Vec<DelayedHit>>,
    /// R1956001: each Created card's generator (minter's catalog id, or its own generator;
    /// `generators::record_generator`). Presentation only (CLAUDE.md rule 7): unread by rules, unhashed
    /// (`replay::hash_state`), owner-only (`CardView.createdBy`).
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<IndexMap<String, String>>", optional))]
    pub generators: IndexMap<String, String>,
    /// R4672001: each Created card's maker and face (`generators::record_maker`), for the game record (§9.11)
    /// and, R8748000, the views of seats that could read it (`CardView.maker`): unread by rules, unhashed
    /// (`replay::hash_state`), dropped by AI redaction.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<IndexMap<String, MakerRecord>>", optional))]
    pub makers: IndexMap<String, MakerRecord>,
    /// R7053001: each held win's card, by `win_conditions::ClaimKey`, for `gameOver`'s `wonBy`: unread by
    /// rules, unhashed, in no view, dropped by AI redaction.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<IndexMap<String, String>>", optional))]
    pub win_cards: IndexMap<String, String>,
    /// R3049000: the win-rate snapshot (`win_rates::kept_for_game`) for M #50 and M+ #2
    /// (`win_rates::win_rates_of`), frozen so every pick reads one table; absent (D14), the catalog's
    /// (R1266000). Never in a view.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub win_rates: Option<crate::win_rates::WinRateTable>,
    /// R6369000: the game's format (§9.9), whose sets its random pools prefer (`catalog::with_pool_hold`)
    /// (D14). A frozen `create_game` input.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub format: Option<crate::wire::Format>,
    /// R9234000: absent until a counted card dies (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub named_deaths: Option<IndexMap<String, NamedDeaths>>,
    // ---- derived, never sent, stored or hashed ----
    /// R179: `transient_defs`' fused scripts, composed once (`scripts::sync_fused_scripts`) and shared by
    /// clones; serde skips it, equality ignores it, and a state from JSON composes on lookup until its next
    /// `reduce`.
    #[serde(skip)]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub fused_scripts: crate::scripts::FusedScripts,
    /// What the game's cards' texts declare (`texts`), known while the engine alone changes the state.
    #[serde(skip)]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub texts: crate::texts::GameTexts,
    /// The unit views of a state nobody changes any more (`views`).
    #[serde(skip)]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub views: crate::views::StillViews,
    /// R9665000: a search's world (`reduce_unpiloted`), where a ranking dry-runs a sample of its pool.
    #[serde(skip)]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub searched: SearchedWorld,
    /// R9991001: what the judge decided.
    #[serde(skip)]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub judged: crate::subsystems::judge::JudgeTape,
    /// R10440000: the boards along the newest action, when someone watched it.
    #[serde(skip)]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub trail: crate::trail::Trail,
}

/// R9665000's mark, then the autopilot's search's (`judge::next_action`); equality ignores it.
#[derive(Clone, Copy, Debug, Default)]
pub struct SearchedWorld(pub bool, pub bool);

impl PartialEq for SearchedWorld {
    fn eq(&self, _other: &SearchedWorld) -> bool {
        true
    }
}

/// R676: what a Glitch reset deals again: decks, dealt seats and deck marks (R2702000).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct OpeningRecord {
    pub decks: (Vec<String>, Vec<String>),
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub dealt: Option<Vec<PlayerId>>,
    /// R2702000: the game's deck marks, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub deck_marks: Option<PerPlayerOpt<Vec<DeckMark>>>,
    /// Jlore Jlards' setup, dealing the same shop and decks again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub jlards: Option<crate::jlards::JlardsSetup>,
}

/// R417: a last board's card and face, never stats, buffs or damage.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct LastBoardEntry {
    pub def_id: String,
    pub radiant: bool,
}

/// R417: each seat's last board, as `create_game` and `replay::fold` take them.
pub type LastBoardInput = (Vec<LastBoardEntry>, Vec<LastBoardEntry>);

/// ME-SECRET, R860: a hidden choice a Mind Games kept, owner-only until `revealed` (by its reward or a
/// Fortify Mind, R864); `redact` drops it, `determinize` samples it (R865).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct SecretRecord {
    pub id: String,
    pub owner: PlayerId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub choice: Option<SecretChoice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub revealed: Option<bool>,
}

/// R437: a card's mark while the delayed effect `delayedId` waits (`marks.rs`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct MarkRecord {
    pub instance_id: String,
    pub mark: String,
    pub color: String,
    pub delayed_id: String,
}

/// R3558002: two hand cards that become Radiant once side by side, then at `cost` (absent, their own).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct HandMeet {
    pub player: PlayerId,
    pub left: String,
    pub right: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub cost: Option<i32>,
}

/// R3558001: Radiance lent to a neighbour in hand, taken back by the state check when they part.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct RadianceLend {
    pub player: PlayerId,
    pub lender: String,
    pub card: String,
}

/// R419: a side as a turn began: its zones' cards whole, its Locks, the homes held.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct SideSnapshot {
    pub units: Vec<Option<Pile>>,
    pub backrow: Vec<Option<CardInstance>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub backrow_piles: Option<Vec<Vec<CardInstance>>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub carried: Option<Vec<Option<CardInstance>>>,
    pub locks: RowFlags,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub homes: Option<Vec<HomeZone>>,
}

/// R419: the field as `turn` started (`subsystems::board_history`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BoardSnapshot {
    pub turn: i32,
    pub sides: PerPlayer<SideSnapshot>,
}

/// R419: every card one side of a snapshot holds.
pub fn side_snapshot_instances(side: &SideSnapshot) -> Vec<&CardInstance> {
    let mut out: Vec<&CardInstance> = Vec::new();
    out.extend(side.units.iter().flatten().flatten());
    out.extend(side.backrow.iter().flatten());
    out.extend(side.backrow_piles.iter().flatten().flatten());
    out.extend(side.carried.iter().flatten().flatten());
    out
}

/// `side_snapshot_instances`, mutably, in the same order.
pub fn side_snapshot_instances_mut(side: &mut SideSnapshot) -> Vec<&mut CardInstance> {
    let mut out: Vec<&mut CardInstance> = Vec::new();
    out.extend(side.units.iter_mut().flatten().flatten());
    out.extend(side.backrow.iter_mut().flatten());
    out.extend(side.backrow_piles.iter_mut().flatten().flatten());
    out.extend(side.carried.iter_mut().flatten().flatten());
    out
}

/// R227, R419: a card under a fresh id is still the one recorded, so the history follows it.
pub fn rename_in_board_history(state: &mut GameState, from: &str, to: &str) {
    for snapshot in state.board_history.iter_mut().flatten() {
        for player in PLAYER_IDS {
            rename_in_side(&mut snapshot.sides[player], from, to);
        }
    }
    // R227, R3550007: a Cry's remembered side follows it too (Duos seed 1616, #4079).
    for player in PLAYER_IDS {
        for card in side_cards_mut(&mut state.players[player]) {
            rename_in_side_note(card, from, to);
        }
    }
}

/// R3550007: `rename_in_board_history` on a card's side snapshot note. Only a renamed note is written back.
fn rename_in_side_note(card: &mut CardInstance, from: &str, to: &str) {
    let key = crate::subsystems::board_history::SIDE_SNAPSHOT_KEY;
    let Some(slot) = card.memory.get_mut(key).and_then(|note| note.get_mut("side")) else {
        return;
    };
    let Ok(mut side) = serde_json::from_value::<SideSnapshot>(slot.clone()) else {
        return;
    };
    if rename_in_side(&mut side, from, to)
        && let Ok(renamed) = serde_json::to_value(&side)
    {
        *slot = renamed;
    }
}

/// A count kept in JSON (`memory` or resume data, §10.1; R28, R425), read defensively (SURFACE §4.4.10): a
/// finite number above zero truncates (saturating), anything else is 0.
pub(crate) fn json_count(value: Option<&Value>) -> i32 {
    match value.and_then(Value::as_f64) {
        Some(n) if n.is_finite() && n > 0.0 => n.trunc() as i32,
        _ => 0,
    }
}

/// R4265001: follows `events`' fresh ids (R227's `formerId`) into the side notes of `cards`, Death copies no
/// zone holds: a rerun Death (R823) resets its last run's side (Duos fuzz seed 476).
pub(crate) fn follow_fresh_ids(cards: &mut [CardInstance], events: &[GameEvent]) {
    for event in events {
        let (GameEvent::CardPlayed {
            instance_id,
            former_id: Some(former),
            ..
        }
        | GameEvent::Summoned {
            instance_id,
            former_id: Some(former),
            ..
        }
        | GameEvent::ControlChanged {
            instance_id,
            former_id: Some(former),
            ..
        }) = event
        else {
            continue;
        };
        for card in cards.iter_mut() {
            rename_in_side_note(card, former, instance_id);
        }
    }
}

/// `rename_in_board_history` on one side's cards and homes. True if it renamed anything.
fn rename_in_side(side: &mut SideSnapshot, from: &str, to: &str) -> bool {
    let mut renamed = false;
    for card in side_snapshot_instances_mut(side) {
        if card.id == from {
            card.id = to.to_string();
            renamed = true;
        }
    }
    for home in side.homes.iter_mut().flatten() {
        if home.instance_id == from {
            home.instance_id = to.to_string();
            renamed = true;
        }
    }
    renamed
}

/// R174, R212, R436: a queued trigger's event cards and the departures then (`triggers::queue_trigger`), so
/// those cards are aimed at their stays then, others judged from the run's start.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct EventStay {
    pub from: u32,
    pub ids: Vec<String>,
}

/// R174: `count` departures; `last`, each card's latest. `uncovered` (R212, §3.2): cards that left a Stack
/// pile's top (`stays::note_uncovered`), so the uncovered card answers no event up to its leaving.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct FieldExits {
    pub count: u32,
    pub last: IndexMap<String, u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub uncovered: Option<IndexMap<String, UncoveredNote>>,
}

/// R212, §3.2: `resumed` became the pile's top; the note goes once `reported` and `movedOn` are true
/// (`stays::note_reported`, `stays::note_moved`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct UncoveredNote {
    pub resumed: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub reported: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub moved_on: Option<bool>,
}

// ---- v0.2.0 play pipeline A (E1 announce, E4 records) ----

/// B5 E1, R448: a play or cast between announce and §10.5 step 4; `faceDown`, only `player` reads it
/// (`view_for`); `countered`, a Counter canceled it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct AnnounceRecord {
    pub instance_id: String,
    pub player: PlayerId,
    /// Only ever `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub face_down: Option<bool>,
    /// Only ever `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub countered: Option<bool>,
}

/// R1850003: a permanent held beneath `holder_id` until that leaves after `holder_mark` (`stays::exit_mark`),
/// then summoned for `to`; reset per R78.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct HeldCard {
    pub holder_id: String,
    pub holder_mark: u32,
    pub to: PlayerId,
    pub card: CardInstance,
    /// R1865000: a hand card set aside beneath its holder, unreset, exiled once the holder leaves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub exile_on_release: Option<bool>,
    /// R5347000: only its holder's Death brings it back (S #135.1), else it is exiled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub at_death: Option<bool>,
}

/// B5 E4: a card as a play record names it — the definition and the face it was played with.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct PlayRecord {
    pub def_id: String,
    pub radiant: bool,
}

/// B5 E4: a face-up play and its type as played (B2.7). (TS `PlayRecord & { type }`.)
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct FaceUpRecord {
    pub def_id: String,
    pub radiant: bool,
    #[serde(rename = "type")]
    pub type_: CardType,
    /// R1300: the played card was Chinese (T-AI-5's copy is too). Only `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub chinese: Option<bool>,
    /// R8973000: the played card's `CardInstance.stamped`, which a copy keeps.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub stamped: Option<IndexMap<String, i32>>,
}

/// B5 E4, R451: a player's per-game play record.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct GameLog {
    pub played_by_tag: IndexMap<Tag, i32>,
    /// R4593000 (Infinite Assault #195): plays per single-player set, counted as `played_by_tag`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub played_by_set: Option<IndexMap<SetName, i32>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub last_face_up_play: Option<FaceUpRecord>,
    /// R982: the last face-up play's element (Meditative #40), since v0.3.5 (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub last_element: Option<CardElement>,
    /// R7619003: mana their plays from a hand were discounted this game (printed cost less cost paid, never
    /// below 0), logged only once a `reads_play_discounts` card is anywhere (R767000).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub mana_discounted: Option<i32>,
    /// R9663070: the different Costs (R213's) they paid for plays, in order; only in a game with a
    /// `reads_played_costs` card (R767000).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub played_costs: Option<Vec<i32>>,
    /// R7780006: kept by a `reads_play_before` play alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub play_before_last: Option<FaceUpRecord>,
}

fn empty_row<T: Clone>(size: i32) -> Vec<Option<T>> {
    vec![None; size.max(0) as usize]
}

fn empty_locks(size: i32) -> Vec<bool> {
    vec![false; size.max(0) as usize]
}

pub fn create_player_state() -> PlayerState {
    PlayerState {
        hero: HeroState {
            health: HERO_HEALTH,
            armor: 0,
        },
        mana: ManaState {
            current: 0,
            max: 0,
            next_turn_mod: 0,
            perm_mod: 0,
        },
        hand: Vec::new(),
        library: Vec::new(),
        graveyard: Vec::new(),
        exile: Vec::new(),
        resolving: Vec::new(),
        units: empty_row::<Pile>(UNIT_ZONES),
        backrow: empty_row::<CardInstance>(BACKROW_ZONES),
        locks: RowFlags {
            units: empty_locks(UNIT_ZONES),
            backrow: empty_locks(BACKROW_ZONES),
        },
        mods: Vec::new(),
        turn_log: TurnLog {
            played_ids: Vec::new(),
            cards_played: 0,
            ..TurnLog::default()
        },
        draw_offer: DrawOfferState::default(),
        fatigue_count: 0,
        turns_started: 0,
        owed_instalments: None,
        ai_turn: false,
        handicap: None,
        deck_sets: None,
        auto_end_turn: None,
        backrow_piles: None,
        carried: None,
        game_log: None,
        last_played_rank: None,
        recursion: None,
        draws: None,
        hand_cap: None,
        revealed_hand_cards: None,
        jade: None,
        jade_beauty: None,
        lost_refresh_through: None,
        mana_crystals: None,
        resource_mana: None,
        stolen_mana_crystals: None,
        mana_cap_bonus: None,
        tripwires: None,
        lane_sigils: None,
        bulwarks: None,
        last_float: None,
        hero_damaged_on_turn: None,
        hero_health_lent: None,
        extra_turns: None,
        rift_extra_turn: None,
        won_by_effect: None,
        duos: None,
        autopilot: None,
        pareto_hint: None,
        answer_chain: None,
        trades: None,
        trades_per_turn: None,
        death_watch_casts: None,
        launch_watch_casts: None,
        market_credits: None,
        market_sets: None,
        opened_packs: None,
        votes: None,
        fled: None,
        starscape: None,
        anomaly_misses: None,
        evolutions: None,
        hero_burn: None,
        hero_toxic: None,
        woozy: None,
        once_a_game: None,
        unlucky: None,
        subdued: None,
        launches: None,
        hits_dealt: None,
    }
}

/// `createGame`'s options.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct CreateGameOptions {
    pub seed: String,
    pub decks: (Vec<String>, Vec<String>),
    /// The catalog to validate decks against, not the registered `OnceLock` (SURFACE §3; tests use the
    /// testkit's override, §8).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub catalog: Option<CardDefs>,
    /// R180: per seat; one omitted or equal to HUMAN_HANDICAP stores nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub handicaps: Option<PerPlayerOpt<Handicap>>,
    /// R433: seats dealt a deck, not built (All Random's, R258; practice): no shown record (R311), so unknown
    /// until a card leaves (R312); a replay passes the same (`replay::ReplayInput.dealt`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub dealt: Option<Vec<PlayerId>>,
    /// R417: each seat's last board (C+ #29; `replay::ReplayInput.lastBoards`); omitted, empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub last_boards: Option<LastBoardInput>,
    /// R678: two other games' boards a Glitch may field, frozen (R564; `replay::ReplayInput.glitchBoards`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub glitch_boards: Option<LastBoardInput>,
    /// R923000: a sandbox (`replay::ReplayInput.sandbox`); never set by the server.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub sandbox: Option<bool>,
    /// R2702000: list cards dealt Radiant or Buffed (`replay::ReplayInput.deckMarks`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub deck_marks: Option<PerPlayerOpt<Vec<DeckMark>>>,
    /// R3049000: the win rates M #50 and M+ #2 read, the server's cached stats
    /// (`win_rates::win_rates_from_report`; `replay::ReplayInput.winRates`); omitted, the shipped frozen
    /// table.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub win_rates: Option<crate::win_rates::WinRateTable>,
    /// R4595000: per seat, the public sets that hold its whole deck, for determinization
    /// (`replay::ReplayInput.deckSets`); omitted or empty, none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub deck_sets: Option<PerPlayerOpt<Vec<SetName>>>,
    /// R6369000: the game's format, whose sets its random pools prefer (`replay::ReplayInput.format`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub format: Option<crate::wire::Format>,
    /// Makes the game Jlore Jlards (§19), which deals the decks: `decks` are empty, and no built-deck option
    /// goes with it (`replay::ReplayInput.jlards`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub jlards: Option<crate::jlards::JlardsSetup>,
}

/// SURFACE §6.1's name for `CreateGameOptions`.
pub type CreateGameArgs = CreateGameOptions;

/// A handicap's five fields, in §9.9's order, which every reader walks.
const HANDICAP_FIELDS: [&str; 5] = [
    "deckSize",
    "manaBonus",
    "manaCap",
    "extraOpeningCards",
    "extraDrawsPerTurn",
];

/// `handicap[field]` for one of `HANDICAP_FIELDS`.
fn handicap_field(handicap: &Handicap, field: &str) -> i32 {
    match field {
        "deckSize" => handicap.deck_size,
        "manaBonus" => handicap.mana_bonus,
        "manaCap" => handicap.mana_cap,
        "extraOpeningCards" => handicap.extra_opening_cards,
        _ => handicap.extra_draws_per_turn,
    }
}

/// R180, R9280000: this spec's resources, at the mana cap of the version folded under.
fn human_handicap() -> Handicap {
    Handicap {
        mana_cap: standard_mana_cap(),
        ..HUMAN_HANDICAP
    }
}

/// R180: a seat that stores none has this spec's resources.
pub fn handicap_of(side: &PlayerState) -> Handicap {
    side.handicap.unwrap_or_else(human_handicap)
}

/// R290: the handicap's `heroHealth`, else §2's HERO_HEALTH.
pub fn starting_hero_health(handicap: Option<&Handicap>) -> i32 {
    handicap.and_then(|h| h.hero_health).unwrap_or(HERO_HEALTH)
}

/// R180: a human's handicap (`standard` cards, R1705003), which `create_game` does not store.
fn is_human_handicap(handicap: &Handicap, standard: i32) -> bool {
    let human = Handicap {
        deck_size: standard,
        ..human_handicap()
    };
    HANDICAP_FIELDS
        .iter()
        .all(|field| handicap_field(handicap, field) == handicap_field(&human, field))
        && starting_hero_health(Some(handicap)) == HERO_HEALTH
        && handicap.hero_floor.is_none()
        && handicap.pool_hold != Some(true)
        && handicap.tutorial_cards_only != Some(true)
        && handicap.deck_copies.is_none_or(|copies| copies == MAX_COPIES)
        && handicap.hero_armor.is_none_or(|armor| armor == 0)
        && handicap.fewer_opening_cards.is_none_or(|fewer| fewer == 0)
        && handicap.draw_every.is_none_or(|every| every == DRAW_EVERY_TURN)
}

/// R2201000: the least health a handicap or a skirmish lets `player`'s hero fall to.
pub fn hero_floor_of(state: &GameState, player: PlayerId) -> Option<i32> {
    if state.skirmish.is_some() {
        return Some(crate::config::SKIRMISH_HERO_FLOOR);
    }
    state.players[player].handicap.and_then(|h| h.hero_floor)
}

/// R3582000: whether `side`'s latest turn takes its start-of-turn draws (R183): every turn, or, with a
/// `drawEvery` above DRAW_EVERY_TURN, when `turns_started` (extra turns too, R845) is a multiple of it.
pub fn takes_turn_draws(side: &PlayerState) -> bool {
    // Keeps a state written past `validate_handicap` from dividing by zero.
    let every = handicap_of(side)
        .draw_every
        .unwrap_or(DRAW_EVERY_TURN)
        .max(DRAW_EVERY_TURN);
    side.turns_started % every == 0
}

/// R2201000: not with a handicap floor under its hero.
pub fn can_lose(state: &GameState, player: PlayerId) -> bool {
    hero_floor_of(state, player).is_none()
}

/// R2533000: the handicap's `tutorialCardsOnly`.
pub fn plays_only_tutorial_cards(state: &GameState, player: PlayerId) -> bool {
    state.players[player]
        .handicap
        .is_some_and(|h| h.tutorial_cards_only == Some(true))
}

/// R2533000: what the tutorial opponent may play: TUTORIAL_CARD_SET, no TUTORIAL_BARRED_RARITIES rarity (a
/// token's printed).
pub fn is_tutorial_card(def: &CardDef) -> bool {
    let rarity = if def.rarity == crate::wire::Rarity::Token {
        def.printed_rarity
            .and_then(|printed| printed.as_str().parse::<crate::wire::Rarity>().ok())
    } else {
        Some(def.rarity)
    };
    def.set == crate::config::TUTORIAL_CARD_SET
        && !rarity.is_some_and(|rarity| crate::config::TUTORIAL_BARRED_RARITIES.contains(&rarity))
}

/// R2533000 (replacing R2433000's Core-only bar): a tutorial-only `player` may not play `card`, from hand or
/// graveyard; a summon or steal is not a play.
pub fn barred_from_play(state: &GameState, player: PlayerId, card: &CardInstance) -> bool {
    plays_only_tutorial_cards(state, player)
        && !crate::catalog::find_def(Some(state), &card.def_id).is_some_and(is_tutorial_card)
}

/// R2201001: either seat's `poolHold` keeps Legendary and Mythic cards out of random pools.
pub fn holds_pools(state: &GameState) -> bool {
    PLAYER_IDS.into_iter().any(|player| {
        state.players[player]
            .handicap
            .is_some_and(|h| h.pool_hold == Some(true))
    })
}

/// R180, R184: five non-negative integers, the deck size within R80's LIBRARY_CAP; refusals name seat and
/// field.
pub fn validate_handicap(handicap: &Handicap, label: &str) -> Result<(), EngineError> {
    for field in HANDICAP_FIELDS {
        let value = handicap_field(handicap, field);
        if value < 0 {
            return Err(EngineError::new(format!(
                "{label}: handicap {field} must be a non-negative integer (R180), got {value}"
            )));
        }
    }
    if handicap.deck_size < 1 || handicap.deck_size > LIBRARY_CAP {
        return Err(EngineError::new(format!(
            "{label}: handicap deckSize must be between 1 and {LIBRARY_CAP} (R184), got {}",
            handicap.deck_size
        )));
    }
    // R290: optional, and when given a hero that starts alive.
    if let Some(hero_health) = handicap.hero_health
        && hero_health < 1
    {
        return Err(EngineError::new(format!(
            "{label}: handicap heroHealth must be a positive integer (R290), got {hero_health}"
        )));
    }
    // R2433001: if given, at least one copy.
    if let Some(copies) = handicap.deck_copies
        && copies < 1
    {
        return Err(EngineError::new(format!(
            "{label}: handicap deckCopies must be a positive integer (R2433001), got {copies}"
        )));
    }
    // R2922000: if given, never negative.
    if let Some(armor) = handicap.hero_armor
        && armor < 0
    {
        return Err(EngineError::new(format!(
            "{label}: handicap heroArmor must be a non-negative integer (R2922000), got {armor}"
        )));
    }
    // R3582000: if given, never negative.
    if let Some(fewer) = handicap.fewer_opening_cards
        && fewer < 0
    {
        return Err(EngineError::new(format!(
            "{label}: handicap fewerOpeningCards must be a non-negative integer (R3582000), got {fewer}"
        )));
    }
    // R3582000: if given, the seat still draws on some turns.
    if let Some(every) = handicap.draw_every
        && every < DRAW_EVERY_TURN
    {
        return Err(EngineError::new(format!(
            "{label}: handicap drawEvery must be a positive integer (R3582000), got {every}"
        )));
    }
    // R2201000: if given, a floor the hero starts at or above.
    if let Some(floor) = handicap.hero_floor {
        let start = starting_hero_health(Some(handicap));
        if floor < 1 || floor > start {
            return Err(EngineError::new(format!(
                "{label}: handicap heroFloor must be between 1 and the hero's starting health {start} (R2201000), got {floor}"
            )));
        }
    }
    Ok(())
}

/// §2.6 and §9.4 L2, L3, L6: a deck's rules before a game exists; `size` is the handicap's (R184), else
/// DECK_SIZE with §2.6's own message.
pub fn validate_deck(deck: &[String], catalog: &CardDefs, label: &str, size: i32) -> Result<(), EngineError> {
    validate_deck_with(deck, catalog, label, size, MAX_COPIES)
}

/// With the seat's copy limit: MAX_COPIES, or its handicap's `deckCopies` (R2433001).
pub fn validate_deck_with(
    deck: &[String],
    catalog: &CardDefs,
    label: &str,
    size: i32,
    copies: i32,
) -> Result<(), EngineError> {
    validate_seat_deck(deck, catalog, label, size, copies, &[])
}

/// `validate_deck_with` for a seat naming its sets (R4595000): R4597001, an open single-player set's card
/// (`SINGLE_PLAYER_SETS`) in `named` is in reach, as for an Assault enemy.
fn validate_seat_deck(
    deck: &[String],
    catalog: &CardDefs,
    label: &str,
    size: i32,
    copies: i32,
    named: &[SetName],
) -> Result<(), EngineError> {
    if deck.len() as i32 != size {
        if size == DECK_SIZE {
            return Err(EngineError::new(format!(
                "{label}: deck must hold exactly {DECK_SIZE} cards (§2.6 L2), got {}",
                deck.len()
            )));
        }
        return Err(EngineError::new(format!(
            "{label}: deck must hold exactly {size} cards (its handicap, R184), got {}",
            deck.len()
        )));
    }
    let mut seen: Vec<&str> = Vec::with_capacity(deck.len());
    for def_id in deck {
        let Some(def) = catalog.get(def_id) else {
            return Err(EngineError::new(format!(
                "{label}: \"{def_id}\" is not in the catalog (§9.4 L6)"
            )));
        };
        too_many_copies(&seen, def_id, label, copies)?;
        seen.push(def_id);
        if def.is_token() {
            return Err(EngineError::new(format!(
                "{label}: \"{def_id}\" is a Token card and cannot be in a deck (§2.6 L3)"
            )));
        }
        // R1420: no unshipped set's card, unless previewed or (R4597001) a named open set.
        let named_single_player =
            named.contains(&def.set) && crate::wire::SINGLE_PLAYER_SETS.contains(&def.set);
        if !crate::catalog::set_is_open(def.set) && !named_single_player {
            return Err(EngineError::new(format!(
                "{label}: \"{def_id}\" is a card of {}, which has not shipped yet (§2.6 L3, R1420)",
                def.set.as_str()
            )));
        }
    }
    Ok(())
}

/// §2.6 L3, R2433001: refuses `def_id` past `copies`; at one copy, with L3's message.
fn too_many_copies(seen: &[&str], def_id: &str, label: &str, copies: i32) -> Result<(), EngineError> {
    let held = seen.iter().filter(|id| **id == def_id).count() as i32;
    if held < copies {
        return Ok(());
    }
    if copies <= MAX_COPIES {
        return Err(EngineError::new(format!(
            "{label}: \"{def_id}\" appears twice; no duplicate card ids (§2.6 L3)"
        )));
    }
    Err(EngineError::new(format!(
        "{label}: \"{def_id}\" appears more than {copies} times; its handicap allows {copies} copies of a card (§2.6 L3, R2433001)"
    )))
}

/// R1705003: a game made now, or rebuilt from a record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetupKind {
    /// `create_game`: a game made now, under today's rules.
    New,
    /// Built again by a fold, a replay, a summary or a Glitch reset.
    Recorded,
}

/// R1705000, R1705003: a no-handicap seat's deck size: DECK_SIZE, or EARLIER_DECK_SIZE for a recorded game
/// whose seat holds that (its handicaps stored as they were).
pub fn standard_deck_size(options: &CreateGameOptions, kind: SetupKind) -> i32 {
    let handicaps = options.handicaps.as_ref();
    let earlier = PLAYER_IDS.into_iter().enumerate().any(|(seat, player)| {
        handicaps.and_then(|handicaps| handicaps.get(player)).is_none()
            && deck_of(options, seat).len() as i32 == EARLIER_DECK_SIZE
    });
    if kind == SetupKind::Recorded && earlier {
        EARLIER_DECK_SIZE
    } else {
        DECK_SIZE
    }
}

/// R2702000: marks index inside their list, none twice, no negative Buffs; checked after the decks.
fn validate_deck_marks(options: &CreateGameOptions) -> Result<(), EngineError> {
    let Some(marks) = &options.deck_marks else {
        return Ok(());
    };
    for (seat, player) in PLAYER_IDS.into_iter().enumerate() {
        let label = player.as_str();
        let size = deck_of(options, seat).len();
        let mut seen: Vec<usize> = Vec::new();
        for mark in marks.get(player).into_iter().flatten() {
            if mark.index >= size {
                return Err(EngineError::new(format!(
                    "{label}: deck mark index {} is past its deck of {size} cards (R2702000)",
                    mark.index
                )));
            }
            if seen.contains(&mark.index) {
                return Err(EngineError::new(format!(
                    "{label}: two deck marks name index {} (R2702000)",
                    mark.index
                )));
            }
            if mark.upgrades < 0 {
                return Err(EngineError::new(format!(
                    "{label}: deck mark upgrades must be a non-negative integer (R2702000), got {}",
                    mark.upgrades
                )));
            }
            seen.push(mark.index);
        }
    }
    Ok(())
}

/// R180, R184: handicaps, then decks against their sizes (or `standard_deck_size`), then marks (R2702000);
/// check before `create_game`, which panics.
pub fn validate_setup(
    options: &CreateGameOptions,
    catalog: &CardDefs,
    kind: SetupKind,
) -> Result<(), EngineError> {
    if let Some(setup) = options.jlards {
        return validate_jlards(options, catalog, setup);
    }
    let no_handicaps = PerPlayerOpt::default();
    let handicaps: &PerPlayerOpt<Handicap> = options.handicaps.as_ref().unwrap_or(&no_handicaps);
    for player in PLAYER_IDS {
        if let Some(handicap) = handicaps.get(player) {
            validate_handicap(handicap, player.as_str())?;
        }
    }
    let standard = standard_deck_size(options, kind);
    for (seat, player) in PLAYER_IDS.into_iter().enumerate() {
        let size = handicaps.get(player).map_or(standard, |h| h.deck_size);
        // R2433001: the seat's own copy limit.
        let copies = handicaps
            .get(player)
            .and_then(|h| h.deck_copies)
            .unwrap_or(MAX_COPIES);
        let named = named_deck_sets(options, player).map_or(&[][..], |sets| sets.as_slice());
        validate_seat_deck(
            deck_of(options, seat),
            catalog,
            player.as_str(),
            size,
            copies,
            named,
        )?;
    }
    validate_deck_marks(options)?;
    validate_deck_sets(options, catalog)
}

/// §19.1: a Jlore Jlards game is of this build's edition and brings no deck, nor anything about one.
fn validate_jlards(
    options: &CreateGameOptions,
    catalog: &CardDefs,
    setup: crate::jlards::JlardsSetup,
) -> Result<(), EngineError> {
    if setup.edition != crate::config::JLARDS_EDITION {
        return Err(EngineError::new(format!(
            "this Jlore Jlards game is of edition {}, and this build plays edition {}",
            setup.edition,
            crate::config::JLARDS_EDITION
        )));
    }
    if crate::jlards::levels::find_rules(setup.complexity).is_none() {
        return Err(EngineError::new(format!(
            "Jlore Jlards has no complexity level {}",
            setup.complexity
        )));
    }
    if !options.decks.0.is_empty() || !options.decks.1.is_empty() {
        return Err(EngineError::new(
            "a Jlore Jlards game deals its own decks: send none",
        ));
    }
    if options.handicaps.is_some() || options.deck_marks.is_some() || options.deck_sets.is_some() {
        return Err(EngineError::new(
            "a Jlore Jlards game takes no handicap, deck mark or deck set",
        ));
    }
    match crate::jlards::deal::starting_deck(setup.complexity)
        .iter()
        .find(|def_id| !catalog.contains_key(*def_id))
    {
        Some(missing) => Err(EngineError::new(format!("the catalog has no \"{missing}\""))),
        None => Ok(()),
    }
}

/// R4595000: a seat's named sets hold its whole deck; checked last.
fn validate_deck_sets(options: &CreateGameOptions, catalog: &CardDefs) -> Result<(), EngineError> {
    for (seat, player) in PLAYER_IDS.into_iter().enumerate() {
        let Some(sets) = named_deck_sets(options, player) else {
            continue;
        };
        for def_id in deck_of(options, seat) {
            if let Some(def) = catalog.get(def_id)
                && !sets.contains(&def.set)
            {
                return Err(EngineError::new(format!(
                    "{}: \"{def_id}\" is of {}, not of the sets its deck is dealt from (R4595000)",
                    player.as_str(),
                    def.set.as_str()
                )));
            }
        }
    }
    Ok(())
}

/// R4595000: the sets `player`'s deck is dealt from, if named.
fn named_deck_sets(options: &CreateGameOptions, player: PlayerId) -> Option<&Vec<SetName>> {
    options
        .deck_sets
        .as_ref()
        .and_then(|sets| sets.get(player))
        .filter(|sets| !sets.is_empty())
}

/// Hands out instance ids: the state, or a bare counter (fuse's scratch numbering).
pub trait NextId {
    fn next_id_mut(&mut self) -> &mut u32;
    /// R3548002, R3538002: a card of this definition was minted. A scratch counter ignores it.
    fn minted(&mut self, _def_id: &str) {}
}

impl NextId for GameState {
    fn next_id_mut(&mut self) -> &mut u32 {
        &mut self.next_id
    }

    fn minted(&mut self, def_id: &str) {
        crate::warhero::note_minted(self, def_id);
        // R3538002: a past version's definition rides in `transient_defs` so the view ships it (R243).
        if crate::catalog::split_past_id(def_id).is_some()
            && !self.transient_defs.contains_key(def_id)
            && let Some(def) = crate::catalog::find_def(None, def_id)
        {
            self.transient_defs.insert(def_id.to_string(), def.clone());
        }
        crate::texts::note_text(self, def_id);
    }
}

impl NextId for u32 {
    fn next_id_mut(&mut self) -> &mut u32 {
        self
    }
}

pub fn new_instance(state: &mut impl NextId, def_id: &str, owner: PlayerId, zone: Zone) -> CardInstance {
    let next_id = state.next_id_mut();
    let instance = CardInstance {
        id: format!("c{next_id}"),
        def_id: def_id.to_string(),
        owner,
        controller: owner,
        radiant: false,
        zone,
        position: None,
        summoned_turn: None,
        damage: 0,
        buffs: AttackHealth { attack: 0, health: 0 },
        granted_keywords: Vec::new(),
        vanilla: false,
        cost_mod: 0,
        cost_override: None,
        x: None,
        embiggened: None,
        embiggen_cost_override: None,
        no_embiggen_premium: None,
        counters: Counters::default(),
        memory: IndexMap::new(),
        exertion: Exertion {
            attacked: false,
            switched: false,
            attacks: None,
        },
        stats_override: None,
        armor_override: None,
        return_to_hand_at_end_of_turn: None,
        taunt_suppressed_turn: None,
        turn_buff: None,
        timed_buffs: None,
        face_up: None,
        revealed: None,
        last_damaged_by: None,
        divine_shield_spent: None,
        marked_destroyed: None,
        marked_exiled: None,
        unpreventable_destroy: None,
        reborn_spent: None,
        known_as: None,
        tuning: None,
        brittle: None,
        two_man: None,
        durability_spent: None,
        crit_spent: None,
        damaged_on_turn: None,
        attack_ramp: None,
        attack_rider: None,
        became: None,
        temporary: None,
        enchantments: None,
        berserk: None,
        frozen: None,
        frozen_turns: None,
        slumber: None,
        awakened: None,
        starship: None,
        times_played: None,
        flashback_spent: None,
        chinese: None,
        element: None,
        // R943: minted after the deal (`new_dealt_instance` clears it) (D14).
        created: Some(true),
        set_as: None,
        granted_tags: None,
        grants: None,
        fixed_x: None,
        stamped: None,
        tracked_plays: None,
        hidden_nerfs: None,
        shown_to_opponent: None,
        evolved: None,
        enters_evolved: None,
        giga: None,
        wide: None,
        woozy: None,
        half: None,
        shared_chain: None,
        split_chain: None,
        started_in: None,
        attack_this_turn: None,
        contained: None,
        heroic: None,
        given_luck_cancelled: None,
        rank: None,
        rank_shift: None,
    };
    *next_id += 1;
    // R3548002: a Warhero Token's worth starts at 0; R3538002: past versions ride along.
    state.minted(def_id);
    instance
}

/// MD-B6, R943: dealt deck cards (deck loop, Glitch reset), never Created, unlike other `new_instance`s.
pub fn new_dealt_instance(
    state: &mut impl NextId,
    def_id: &str,
    owner: PlayerId,
    zone: Zone,
) -> CardInstance {
    let mut card = new_instance(state, def_id, owner, zone);
    card.created = None;
    card
}

/// A game in phase `setup`, libraries in list order for `setup.rs` (M1-T5) to shuffle and deal.
///
/// R180: handicaps are validated first, so a bad deck size blames the handicap, then decks (R184). Only a
/// non-human handicap is stored (Easy's is human) (D14).
///
/// R2702000: deck marks are dealt here, before `begin_game` shuffles.
///
/// Panics on a bad handicap, deck or mark (SURFACE §6.1 fixes the return type; check `validate_setup` first).
pub fn create_game(options: &CreateGameOptions) -> GameState {
    build_game(options, 1, "", SetupKind::New)
}

/// R1705003: `create_game` for a fold, replay or summary: a no-handicap seat keeps the size it was made under
/// (`standard_deck_size`).
pub fn create_recorded_game(options: &CreateGameOptions) -> GameState {
    build_game(options, 1, "", SetupKind::Recorded)
}

/// R676: a Glitch reset's new game, ids numbered on from `next_id` in its own stream's order (R223), so no
/// old id names a new card.
pub fn create_game_for_reset(options: &CreateGameOptions, next_id: u32, resets: i32) -> GameState {
    build_game(options, next_id, &format!(":reset-{resets}"), SetupKind::Recorded)
}

fn deck_of(options: &CreateGameOptions, seat: usize) -> &Vec<String> {
    if seat == 0 {
        &options.decks.0
    } else {
        &options.decks.1
    }
}

fn build_game(options: &CreateGameOptions, first_id: u32, stream: &str, kind: SetupKind) -> GameState {
    let catalog: &CardDefs = match &options.catalog {
        Some(catalog) => catalog,
        None => crate::catalog::registered_catalog(),
    };

    let no_handicaps = PerPlayerOpt::default();
    let handicaps: &PerPlayerOpt<Handicap> = options.handicaps.as_ref().unwrap_or(&no_handicaps);

    if let Err(error) = validate_setup(options, catalog, kind) {
        panic!("{error}");
    }
    let standard = standard_deck_size(options, kind);

    let mut state = GameState {
        seed: options.seed.clone(),
        rng_cursor: 0,
        turn: SETUP_TURN,
        active: PlayerId::P1,
        phase: Phase::Setup,
        players: PerPlayer {
            p1: create_player_state(),
            p2: create_player_state(),
        },
        pending: None,
        trigger_queue: Vec::new(),
        declared_attack: None,
        play_judgement: None,
        work: Vec::new(),
        work_cursor: 0,
        echo_queue: Vec::new(),
        dispatch: Vec::new(),
        delayed: Vec::new(),
        counters: GameCounters {
            drawn: 0,
            played: 0,
            destroyed: 0,
            exiled: 0,
        },
        transient_defs: IndexMap::new(),
        reserved: Vec::new(),
        mulliganed: Vec::new(),
        mulligan: None,
        result: None,
        next_id: first_id,
        next_seq: 1,
        applied: Vec::new(),
        cast_chain: None,
        cry_triggers: None,
        field_exits: None,
        kill_snapshots: None,
        homes: None,
        casts_resolving: None,
        announcing: None,
        last_spell: None,
        held_draws: None,
        marks: None,
        last_boards: None,
        board_history: None,
        system_plays: None,
        opening: None,
        resets: None,
        reset_owed: None,
        seat_swaps: None,
        glitch_boards: None,
        secrets: None,
        sandbox: options.sandbox.filter(|sandbox| *sandbox),
        puzzle: None,
        skirmish: None,
        held: None,
        marketplace: None,
        jlards: None,
        warhero_worth: None,
        black_hole: None,
        slashed_lane: None,
        both_halves: None,
        chains_made: None,
        spread_chains: None,
        hand_meets: None,
        radiance_lends: None,
        radiant_world: None,
        damage_turns: None,
        delayed_hits: None,
        generators: IndexMap::new(),
        makers: IndexMap::new(),
        win_cards: IndexMap::new(),
        win_rates: None,
        // R6369000: set before anything reads a pool (`kept_for_game` below).
        format: options.format,
        named_deaths: None,
        fused_scripts: crate::scripts::FusedScripts::default(),
        texts: crate::texts::GameTexts::default(),
        views: crate::views::StillViews::default(),
        searched: SearchedWorld::default(),
        judged: Default::default(),
        trail: Default::default(),
    };

    // R223: deck numbers follow a seed-drawn order, as the server's store sorts by card id and list-order ids
    // leaked hidden positions (§9.1, R97); the library stays in list order for §2.1's shuffle. Its own
    // stream, so the match rng's draws do not move.
    let mut numbering = Rng::new(&format!("{}{}{}", options.seed, INSTANCE_ID_STREAM, stream), 0);
    let starting = options
        .jlards
        .map(|setup| crate::jlards::deal::starting_deck(setup.complexity));
    for (seat, player) in PLAYER_IDS.into_iter().enumerate() {
        let deck = starting.as_ref().unwrap_or(deck_of(options, seat));
        let mut library: Vec<CardInstance> = deck
            .iter()
            .map(|def_id| new_dealt_instance(&mut state, def_id, player, Zone::Library { player }))
            .collect();
        let numbers: Vec<String> = library.iter().map(|card| card.id.clone()).collect();
        let ids = numbering.shuffle(&numbers);
        // R433: nobody built a dealt deck, so its player knows none of it yet.
        let built = !options
            .dealt
            .as_ref()
            .is_some_and(|dealt| dealt.contains(&player));
        for (at, card) in library.iter_mut().enumerate() {
            if let Some(id) = ids.get(at) {
                card.id = id.clone();
            }
            // R2702000: dealt on its Radiant face, which its owner is shown (R311).
            if marked_radiant(options.deck_marks.as_ref(), player, at) {
                card.radiant = true;
            }
            // R311: a player's own deck is the first they know of their library.
            if built {
                crate::own_library::show_to_owner(card);
            }
        }
        let side = &mut state.players[player];
        side.library = library;
        // R4595000: only when the setup names any.
        side.deck_sets = named_deck_sets(options, player).cloned();

        // R180: the five fields only, so no stray key reaches the hash; R290: `heroHealth` only off
        // HERO_HEALTH.
        if let Some(handicap) = handicaps.get(player)
            && !is_human_handicap(handicap, standard)
        {
            let hero_health = starting_hero_health(Some(handicap));
            side.handicap = Some(Handicap {
                deck_size: handicap.deck_size,
                mana_bonus: handicap.mana_bonus,
                mana_cap: handicap.mana_cap,
                extra_opening_cards: handicap.extra_opening_cards,
                extra_draws_per_turn: handicap.extra_draws_per_turn,
                hero_health: if hero_health == HERO_HEALTH {
                    None
                } else {
                    Some(hero_health)
                },
                // R2201000, R2201001: stored only when set.
                hero_floor: handicap.hero_floor,
                pool_hold: handicap.pool_hold.filter(|hold| *hold),
                tutorial_cards_only: handicap.tutorial_cards_only.filter(|only| *only),
                deck_copies: handicap.deck_copies.filter(|copies| *copies != MAX_COPIES),
                // R2922000: stored only above 0.
                hero_armor: handicap.hero_armor.filter(|armor| *armor > 0),
                // R3582000: stored only when it changes the draws.
                fewer_opening_cards: handicap.fewer_opening_cards.filter(|fewer| *fewer > 0),
                draw_every: handicap.draw_every.filter(|every| *every > DRAW_EVERY_TURN),
            });
            side.hero.health = hero_health;
            // R2922000: the hero's own Armor, as any it gains later.
            side.hero.armor = handicap.hero_armor.unwrap_or(0);
        }
    }
    apply_deck_marks(&mut state, options);

    // R3049000: the snapshot rows a pick can name under the game's catalog and hold.
    let kept = options
        .win_rates
        .as_ref()
        .map(|table| crate::catalog::with_pool_hold(&state, || crate::win_rates::kept_for_game(table)));
    state.win_rates = kept;

    // R417, R564: frozen at creation, minus every entry this match cannot rebuild.
    state.last_boards =
        crate::subsystems::last_boards::freeze_last_boards(options.last_boards.as_ref(), catalog);
    // R678: the same freeze for a Glitch's boards.
    state.glitch_boards =
        crate::subsystems::last_boards::freeze_last_boards(options.glitch_boards.as_ref(), catalog);
    // R676: what a Glitch reset deals again.
    state.opening = Some(OpeningRecord {
        decks: (options.decks.0.clone(), options.decks.1.clone()),
        dealt: match &options.dealt {
            Some(dealt) if !dealt.is_empty() => Some(dealt.clone()),
            _ => None,
        },
        deck_marks: kept_deck_marks(options),
        jlards: options.jlards,
    });
    if let Some(setup) = options.jlards {
        crate::jlards::open(&mut state, setup);
        for player in PLAYER_IDS {
            state.players[player].hero.health = crate::config::JLARDS_HERO_HEALTH;
        }
    }

    state
}

/// R2702000: whether `player`'s marks deal list card `index` Radiant.
fn marked_radiant(marks: Option<&PerPlayerOpt<Vec<DeckMark>>>, player: PlayerId, index: usize) -> bool {
    marks
        .and_then(|marks| marks.get(player))
        .is_some_and(|list| list.iter().any(|mark| mark.index == index && mark.radiant))
}

/// R2702000: the options' marks, unless no seat has one.
fn kept_deck_marks(options: &CreateGameOptions) -> Option<PerPlayerOpt<Vec<DeckMark>>> {
    options.deck_marks.clone().filter(|marks| {
        PLAYER_IDS
            .into_iter()
            .any(|player| marks.get(player).is_some_and(|list| !list.is_empty()))
    })
}

/// R2702000: the Buffs the marks owe, after the deal and before §2.1's shuffle: seat by seat, mark by mark,
/// from the game's rng; their events go nowhere (setup).
fn apply_deck_marks(state: &mut GameState, options: &CreateGameOptions) {
    let Some(marks) = &options.deck_marks else {
        return;
    };
    let mut events: Vec<GameEvent> = Vec::new();
    let mut rng = Rng::new(&state.seed, state.rng_cursor);
    {
        let mut sink = EngineSink::new(state, &mut events, &mut rng);
        let mut ctx = make_context(&mut sink, None, HookOptions::default());
        for player in PLAYER_IDS {
            for mark in marks.get(player).into_iter().flatten() {
                let Some(card) = ctx.state.players[player].library.get(mark.index).cloned() else {
                    continue;
                };
                for _ in 0..mark.upgrades {
                    tune_once(&mut ctx, &card, TuneDirection::Upgrade, true);
                }
            }
        }
    }
    state.rng_cursor = rng.cursor();
}

/// R223: the seed suffix of the deck-numbering stream.
pub const INSTANCE_ID_STREAM: &str = ":instance-ids";

/// R223 mid-game: new cards filling a hidden zone (#83's library) are numbered in a seed-drawn order keyed by
/// the next id, as library-order ids placed every later-shown card (§9.1, §10.8); the match's rng is
/// untouched.
pub fn numbering_order<T: Clone>(state: &GameState, items: &[T]) -> Vec<T> {
    if items.len() < 2 {
        return items.to_vec();
    }
    Rng::new(
        &format!("{}{}:{}", state.seed, INSTANCE_ID_STREAM, state.next_id),
        0,
    )
    .shuffle(items)
}

/// §2.1, §2.2: setup (`SETUP_TURN`) is nobody's turn (`active` names p1 as a placeholder, §2.1 step 5), so a
/// setup cast or mulligan draw (R70) is on no controller's turn (R155, R241).
pub fn is_turn_of(state: &GameState, player: PlayerId) -> bool {
    state.turn != SETUP_TURN && state.active == player
}

/// R68: the order simultaneous things happen in, the active player's side first.
pub fn active_first(state: &GameState) -> [PlayerId; 2] {
    if state.active == PlayerId::P1 {
        [PlayerId::P1, PlayerId::P2]
    } else {
        [PlayerId::P2, PlayerId::P1]
    }
}

/// Every place a card can be on one side, in `find_instance`'s order.
pub(crate) fn side_cards(side: &PlayerState) -> impl Iterator<Item = &CardInstance> {
    side.hand
        .iter()
        .chain(side.library.iter())
        .chain(side.graveyard.iter())
        .chain(side.exile.iter())
        .chain(side.units.iter().flatten().flatten())
        .chain(side.backrow.iter().flatten())
        // B5 E21: a backrow pile's dormant cards and a carrier's Unit are on the board too (R446).
        .chain(side.backrow_piles.iter().flatten().flatten())
        .chain(side.carried.iter().flatten().flatten())
        // R98: §10.5 parks a resolving card here, so a resumed step finds `ctx.self`.
        .chain(side.resolving.iter())
}

fn side_cards_mut(side: &mut PlayerState) -> impl Iterator<Item = &mut CardInstance> {
    side.hand
        .iter_mut()
        .chain(side.library.iter_mut())
        .chain(side.graveyard.iter_mut())
        .chain(side.exile.iter_mut())
        .chain(side.units.iter_mut().flatten().flatten())
        .chain(side.backrow.iter_mut().flatten())
        .chain(side.backrow_piles.iter_mut().flatten().flatten())
        .chain(side.carried.iter_mut().flatten().flatten())
        .chain(side.resolving.iter_mut())
}

/// Both sides' card instances, p1's then p2's, each as `side_cards`.
pub fn every_instance(state: &GameState) -> impl Iterator<Item = &CardInstance> {
    PLAYER_IDS
        .into_iter()
        .flat_map(|player| side_cards(&state.players[player]))
}

/// Up to this many memory keys are compared one by one, cheaper than hashing.
const MEMORY_SCAN: usize = 8;

/// `card.memory.get(key)`.
pub(crate) fn memory_of<'a>(card: &'a CardInstance, key: &str) -> Option<&'a Value> {
    if card.memory.len() > MEMORY_SCAN {
        return card.memory.get(key);
    }
    card.memory
        .iter()
        .find(|(held, _)| *held == key)
        .map(|(_, value)| value)
}

pub fn find_instance<'a>(state: &'a GameState, instance_id: &str) -> Option<&'a CardInstance> {
    every_instance(state).find(|card| card.id == instance_id)
}

/// `find_instance`, mutably, as TS callers wrote through the live object.
pub fn find_instance_mut<'a>(state: &'a mut GameState, instance_id: &str) -> Option<&'a mut CardInstance> {
    let _ = crate::views::stir(state);
    let in_p1 = side_cards(&state.players.p1).any(|card| card.id == instance_id);
    let side = if in_p1 {
        &mut state.players.p1
    } else {
        &mut state.players.p2
    };
    side_cards_mut(side).find(|card| card.id == instance_id)
}

/// R1845000: no seat reads a hidden Nerf, so a seat's copy holds none: on cards, held beneath (R1850003) or
/// in Rollback snapshots (R419); `redact` (R185) and `concealed_copy` (R222) end with it.
pub fn forget_hidden_nerfs(state: &mut GameState) {
    for player in PLAYER_IDS {
        for card in side_cards_mut(&mut state.players[player]) {
            card.hidden_nerfs = None;
        }
    }
    for held in state.held.iter_mut().flatten() {
        held.card.hidden_nerfs = None;
    }
    // R2396000: nor a gone killer's snapshot, awaiting dispatch.
    for killer in state
        .kill_snapshots
        .iter_mut()
        .flat_map(|snapshots| snapshots.values_mut())
    {
        killer.hidden_nerfs = None;
    }
    for snapshot in state.board_history.iter_mut().flatten() {
        for player in PLAYER_IDS {
            for card in side_snapshot_instances_mut(&mut snapshot.sides[player]) {
                card.hidden_nerfs = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_count_reads_garbage_as_zero() {
        use serde_json::json;
        let cases: [(Option<Value>, i32); 18] = [
            (None, 0),
            (Some(json!("3")), 0),
            (Some(json!(true)), 0),
            (Some(Value::Null), 0),
            (Some(json!([2])), 0),
            (Some(json!({ "n": 2 })), 0),
            (Some(json!(-2.5)), 0),
            (Some(json!(-3)), 0),
            (Some(json!(-0.0)), 0),
            (Some(json!(0)), 0),
            (Some(json!(0.9)), 0),
            (Some(json!(2.7)), 2),
            (Some(json!(4)), 4),
            (Some(json!(1e12)), i32::MAX),
            (Some(json!(u64::MAX)), i32::MAX),
            (Some(json!(i64::MIN)), 0),
            (Some(json!(1.0)), 1),
            (Some(json!(i32::MAX)), i32::MAX),
        ];
        for (value, want) in cases {
            assert_eq!(json_count(value.as_ref()), want, "{value:?}");
        }
        // A `Value` cannot hold NaN or an infinity (`json!` makes them null): the fact the `is_finite` guard
        // backs up.
        for n in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(serde_json::Number::from_f64(n), None);
        }
    }

    #[test]
    fn new_instances_number_from_next_id() {
        let mut counter: u32 = 7;
        let card = new_instance(
            &mut counter,
            "core-001",
            PlayerId::P2,
            Zone::Hand { player: PlayerId::P2 },
        );
        assert_eq!(card.id, "c7");
        assert_eq!(counter, 8);
        let json = serde_json::to_value(&card).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "id": "c7", "defId": "core-001", "owner": "p2", "controller": "p2", "radiant": false,
                "zone": { "z": "hand", "player": "p2" }, "damage": 0, "buffs": { "attack": 0, "health": 0 },
                "grantedKeywords": [], "vanilla": false, "costMod": 0, "counters": {}, "memory": {},
                "exertion": { "attacked": false, "switched": false }, "created": true
            })
        );
        assert_eq!(serde_json::from_value::<CardInstance>(json).unwrap(), card);
    }

    #[test]
    fn player_modifiers_flatten_their_kind() {
        let modifier = PlayerModifier {
            id: "m1".into(),
            expiry: ModifierExpiry::NextTurnOf {
                player: PlayerId::P1,
                from_turn: 3,
            },
            kind: ModifierKind::CostDiscount {
                amount: 2,
                only_type: Some(CardType::Spell),
                min_current_cost: None,
                once_per_turn: None,
            },
        };
        let json = serde_json::to_value(&modifier).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "id": "m1", "expiry": { "until": "nextTurnOf", "player": "p1", "fromTurn": 3 },
                "kind": "costDiscount", "amount": 2, "onlyType": "Spell"
            })
        );
        assert_eq!(serde_json::from_value::<PlayerModifier>(json).unwrap(), modifier);
    }

    #[test]
    fn handicaps_and_decks_refuse_with_ts_messages() {
        let bad = Handicap {
            deck_size: 0,
            ..HUMAN_HANDICAP
        };
        assert_eq!(
            validate_handicap(&bad, "p2").unwrap_err().message,
            "p2: handicap deckSize must be between 1 and 60 (R184), got 0"
        );
        let catalog = CardDefs::new();
        assert_eq!(
            validate_deck(&["core-001".to_string()], &catalog, "p1", DECK_SIZE)
                .unwrap_err()
                .message,
            "p1: deck must hold exactly 25 cards (§2.6 L2), got 1"
        );
        assert!(is_human_handicap(&HUMAN_HANDICAP, DECK_SIZE));
        assert!(!is_human_handicap(&HUMAN_HANDICAP, EARLIER_DECK_SIZE));
    }
}
