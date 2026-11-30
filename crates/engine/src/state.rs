//! The state model of SPEC §10.1. Everything here is JSON: no functions, no class instances, no
//! closures, so a state survives a JSON round trip and a replay is exact (§9.3).
//!
//! Port of `packages/engine/src/state.ts` (part 1's type freeze, SURFACE §6.4), every type and
//! function. Also here, because a state field needs them and the state must compile on its own:
//! `CostRule` (TS `costRules.ts`, inside `PlayerModifier`), `EventStay` (TS `stays.ts`, carried by
//! `EffectContext` and paused work) and `EngineError` (SURFACE §6.2). Their TS modules' ports use
//! these and do not redefine them.
//!
//! Field order follows TS's type declarations; JSON key order never matters to the engine, whose
//! hash sorts keys (SURFACE §5.2). Presence matters: every `x?:` is an `Option` that serializes only
//! when set, and is `None` exactly where TS deletes the key (SURFACE §4.4.7).

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;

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
    GameEvent, Keyword, PLAYER_IDS, PerPlayer, PerPlayerOpt, PlayerId, PromptKind, RevealAt, RowFlags,
    SecretChoice, Selection, SetName, StarscapeReward, Tag, Tuning, Zone, ZoneRef, string_union,
};

pub use crate::wire::{GameResult, Phase, Position, Winner};

/// SURFACE §6.2: the one error type. A TS function that returned `{ error }` or a refusal string
/// returns `Result<T, EngineError>` with the TS message text verbatim (SURFACE §4.4.9).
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

/// §4.1: `attacked` and `switched` spend the turn's exertion. R636: `attacks` counts the attacks
/// declared this turn once there is a second one (absent, it is 1 when `attacked` and 0 otherwise)
/// against `combat.attacksPerTurn`, two with Windfury.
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

/// R311: what a card's owner was shown of it as it went into their library (`CardInstance.knownAs`).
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

/// ME-GRANT (MD-D13): one Death ability another card granted this one — `<defId>#<key>` naming a
/// hook the granting card registers beside its faces (`Script.grants`), the face it was granted on,
/// and the numbers it was granted with. Plain data, never a closure, so state stays JSON and
/// replays exactly. A grant behaves like a granted keyword (§10.4): it shows on the Unit, survives
/// a copy (R57) and a Vanilla, and is lost when the card leaves the field (R78).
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
    /// R5237006 (FvH #79 Post Human Aesthetist): when the granted ability runs. Absent is a Death, as
    /// every grant was before, so a game without an End of turn grant hashes as it did (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub on: Option<GrantOn>,
}

string_union! {
    /// R5237006: `Grant.on`, the moment a granted ability runs: as the card dies (§4.5 step 3), or at
    /// its controller's end of turn, as its own End of turn would (§6.2, R62).
    pub enum GrantOn {
        Death = "death",
        EndOfTurn = "endOfTurn",
    }
}

/// R1839000, R1839001: a Dormant card's status (SPEC §6.1 Dormant, `CardInstance.slumber`): on the
/// field, filling its zone, and out of every attack's, target's and effect's reach until it awakens
/// (`slumber.rs`). `turns` is "Dormant for N turns"'s countdown: how many more of its controller's
/// turns must start before it awakens at the start of the last of them; absent, it sleeps until an
/// effect awakens it (`effects::awaken`, the Dormant Starship's Activate). Named apart from the
/// "dormant" of a card beneath a Stack pile (§3.2, R13), which is a place, not a status.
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

/// R1852000, R1852005: a Starship's memory (`CardInstance.starship`, `starship.rs`): the Starship
/// Pieces fused into it, in the order they fused, and — once it has launched (R1852003) — the name it
/// took and when. Started as the Dormant Starship enters the field; a status, so R78's reset takes it
/// off as the card leaves the field. Absent on every other card, so a game with no Starship serializes
/// and hashes as before (D14).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash, Default)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct StarshipMemory {
    /// R1852005: each piece a copy of which fused into it, oldest first.
    pub pieces: Vec<StarshipPieceRecord>,
    /// R1852004: the name it took as it launched; absent while it is Dormant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub name: Option<String>,
    /// R1852005: the order it launched in among every Starship of the game (`GameState.next_seq` as it
    /// launched), so "the launched Starship" is the latest; absent while it is Dormant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub launched: Option<u32>,
    /// R3539000 (S+ #155 The Far Vagabond): the price of its launch by hand, set by the card that
    /// made it; absent launches for `launch_cost` as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub price: Option<i32>,
}

/// R1852005: one piece a Starship holds — the definition its copy fused in on, and whether on its
/// Radiant face.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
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
}

/// R4591000 (IA #148 Quarantine): a set Attack this turn (`CardInstance.attack_this_turn`,
/// `effects::firewall::set_attack_this_turn`): the Attack `layers` reads instead of every other
/// layer while `turn` is the game's. A status, never text: R78's reset takes it off as the card
/// leaves the field. Absent on every other card, so a game nothing sets an Attack in serializes
/// and hashes as before (D14).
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

/// R4591001 (IA #157 Containment Field): a timed "can't attack or be attacked"
/// (`CardInstance.contained`, `effects::firewall::contain_until_next_turn`): the bars
/// `restrictions::cannot_attack` and `cannot_be_attacked` read. It ends as its caster's next turn
/// begins — the turn stamped as it lands, never worked out later (as the thaw is stamped, R49) —
/// or when the Unit leaves the field. A status, never text: R78's reset takes it off with the card
/// leaving the field. Absent on every other card (D14).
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

/// B3.3, R385, R638: a card's Brittle count and the turn it started (`CardInstance.brittle`).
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

/// R4587000: "+N Attack and <keywords> this turn": holds while `turn` is `state.turn` (layers.rs).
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

/// R5237001 (FvH #7 Whimsy!, #8 Joy!): "+N Attack and <keywords> for a turn / for two turns": holds while
/// `player` (the caster) has started fewer than `until_turns_started` turns (`PlayerState.turns_started`),
/// so it ends as the caster's `turns`-th turn from the grant starts (layers.rs, beside `TurnBuff`).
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
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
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
    /// R1181003 (Meditative+ #23 Enormous Elderberry's "its Embiggened version costs (0)"): the price of
    /// the Embiggened version alone, in place of its printed dearer price and of `costOverride` for it,
    /// before every modifier (R65); the normal version keeps its price. A price, so R766 takes it off.
    /// Since #4350 only games of v0.6.8d and before carry it (R4350000).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub embiggen_cost_override: Option<i32>,
    /// R4350000 (Meditative+ #23 Enormous Elderberry's "Their Embiggened version costs no extra mana"):
    /// no Embiggen premium. The Embiggened version (under a Garden, the dearer choice) costs the normal
    /// price plus a premium of 0 (`mana::dearer_premium`, R5109000), so the two prices are equal.
    /// Price-like, so R766 takes it off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub no_embiggen_premium: Option<bool>,
    pub counters: Counters,
    #[cfg_attr(feature = "ts", ts(type = "Record<string, unknown>"))]
    pub memory: IndexMap<String, Value>,
    /// §4.1: `attacked` and `switched` spend the turn's exertion. R636: `attacks` counts the attacks
    /// declared this turn once there is a second one (absent, it is 1 when `attacked` and 0 otherwise)
    /// against `combat.attacksPerTurn`, two with Windfury.
    pub exertion: Exertion,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub stats_override: Option<AttackHealth>,
    /// §7: the Bread Token's radiant face prints "Armor X", where X is the same unspent-mana X its
    /// stats use — so it cannot be a printed number any more than its X/X can. Set beside
    /// `statsOverride` by whoever summons it, and substituted into the printed `Armor` keyword by
    /// `faceOf`. Inert until the token is radiant, because only the radiant face prints Armor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub armor_override: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub return_to_hand_at_end_of_turn: Option<bool>,
    /// Indestructible would-destroy: no Taunt for this turn (R46).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub taunt_suppressed_turn: Option<i32>,
    /// R4587000: "+N Attack and <keywords> this turn" (layers.rs reads it while its turn is now).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub turn_buff: Option<TurnBuff>,
    /// R5237001: "+N Attack and <keywords> for N turns" (`effects::turn_buff::grant_for_turns`), each
    /// held until its caster has started its turns; read in the layers beside `turn_buff`, cleared by
    /// R78's reset. Absent on every other card (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub timed_buffs: Option<Vec<TimedBuff>>,
    /// A backrow card whose identity is public, e.g. a Field Trap that has fired (R33).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub face_up: Option<bool>,
    /// R638: a backrow Trap or Field Trap both players may read while it stays armed — revealed, not
    /// face-up, so it still fires. Cleared by R78's reset with the card leaving the field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub revealed: Option<bool>,
    /// Instance id of the source whose damage instance was lethal — the hit that took this unit from
    /// above 0 health to 0 or less, or a Poisonous hit — for "destroys a unit" (R42, R89). Unset while
    /// no hit has killed it (`damage.creditKiller`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub last_damaged_by: Option<String>,
    /// Divine Shield has absorbed a hit and is gone until granted again (§6.1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub divine_shield_spent: Option<bool>,
    /// Destroyed by an effect; the next state check collects it (§4.5, §6.3 Destroy).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub marked_destroyed: Option<bool>,
    /// MD-D31, R1124: damaged by a card that exiles on damage; the next state check exiles it ahead
    /// of deaths (§4.4 step 7, §4.5 step 1). No Death, no Reborn, no `destroyed`. Only ever
    /// `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub marked_exiled: Option<bool>,
    /// R4205000: marked destroyed by a steal that had no room for it (§6.3 Steal). Nothing keeps it on the
    /// field: Indestructible drops no mark (R46), no "would die" replacement is offered it; a
    /// destroy-to-exile aura still exiles it (R1849002). Only ever `Some(true)`; R78's reset clears it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub unpreventable_destroy: Option<bool>,
    /// Came back through Reborn, so it no longer has it (§4.5 step 4).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub reborn_spent: Option<bool>,
    /// R311: what this card's owner was shown of it as it went into their library — its definition and
    /// its face — written by `own_library::show_to_owner` where a card goes in openly and read by
    /// `view_for` for the owner's library list (R310) and by nothing else. Absent on a library card its
    /// owner was never shown (R312). A change made to the card inside the library, where nobody sees
    /// it, leaves this record as it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub known_as: Option<KnownAs>,
    // ---- Patch v0.2.0: what rides a card through every zone (R78's reset leaves these alone) ----
    /// B3.4, R386: what Degrade, Upgrade and KY's Constant have changed on this card (`tuning.rs`). Kept
    /// in every zone and through leaving the field; a copy keeps it, a Transform makes a card without
    /// it, a Fuse sums it (R57, R102).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub tuning: Option<Tuning>,
    /// B3.3, R385, R638: the card's Brittle count and the turn it started, which the first tick waits two
    /// player-turns behind (`brittle.rs`). Kept in every zone but ticking on the field only: a card in a
    /// hand or a deck holds its count, and `since` is set again as the card enters the field from one. A
    /// copy never inherits it (R57), and a count that has crumbled its card (0) is spent and goes with
    /// R78's reset (R441). `printed` marks a count its printed Brittle started as the card entered the
    /// field, which a Vanilla switches off while a given one stays (B3.3 rule 5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub brittle: Option<BrittleCounter>,
    /// R5236000, R5236004: the Durability the card's uses have spent on this stay on the field
    /// (`subsystems::activate::spend_durability`), one counter for all its Activates. Absent until the
    /// first use, so a game no Durability card is used in stores and hashes as before (D14); R78's reset
    /// clears it, so a card back from leaving the field has its whole Durability again. Refresh never
    /// touches it (R5236003).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub durability_spent: Option<i32>,
    /// R2179001: what is left of the card's Temporary X once its first end of turn in a hand has
    /// counted it down (`temporary.rs`); before that the keyword's own number is the count. Kept in
    /// every zone like Brittle's count, though it counts only in a hand; a copy never inherits it (R57).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub temporary: Option<i32>,
    /// B5 E39: lasting instructions riding the card through every zone (`enchantments.rs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub enchantments: Option<Vec<Enchantment>>,
    /// B5 E35: this unit has gone Berserk (Classic+ #19.2 sends Classic+ #19.5 there) — a status an
    /// effect sets (`effects::statuses::go_berserk`), never text, so a Vanilla keeps it; R78's reset
    /// takes it off with the card leaving the field. Its own card makes the forced attacks it owes.
    /// Only ever `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub berserk: Option<bool>,
    /// R1174000: this Unit is Frozen (`effects::statuses::freeze`), so it can neither declare an attack
    /// nor switch its own position (`combat::has_exertion_in`). The number is its thaw, stamped as the
    /// freeze lands (`freeze::thaw_turn`): it thaws at the cleanup of its controller's first turn
    /// numbered this or later. A status, never text: R78's reset takes it off with the card leaving
    /// the field, and a Vanilla removes it. Absent on every other card, so a game nothing freezes in
    /// serializes and hashes as before (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub frozen: Option<i32>,
    /// R1839000: the card is Dormant (`slumber.rs`): it entered the field printing it
    /// (`StaticFlags.slumber`) and has not awakened. A status, never text: it goes with R78's reset as
    /// the card leaves the field, and an awakening takes it off. Absent on every other card, so a game
    /// with no Dormant card serializes and hashes as before (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub slumber: Option<Slumber>,
    /// R3039000: the card has awakened (`slumber::awaken_card`: its countdown, its Activate, an Awaken,
    /// a Starship's launch), so it never enters Dormant again (`slumber::start_slumber_on_field`). Kept
    /// in every zone and through R78's and R766's resets, like `flashback_spent`; a copy or a Transform
    /// is a new card without it, and so is a fresh Dormant Starship. Only ever `Some(true)`; absent on
    /// every other card, so a game where nothing awakens serializes and hashes as before (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub awakened: Option<bool>,
    /// R1852000, R1852005: the card is a Starship — the Dormant Starship, whose hull text
    /// (`StaticFlags.starshipHull`) started this as it entered the field — and this is its memory: the
    /// pieces fused into it and, once it has launched, its name. A status, never text: R78's reset takes
    /// it off with the card leaving the field. Absent on every other card (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub starship: Option<StarshipMemory>,
    /// R429: how many times this card has been played, the play under way included — counted at §10.5
    /// step 4 (casts too, R70; a countered play never reaches it) for a card whose script asks
    /// (`StaticFlags.countsPlays`, #31 KY's Math Equation) and absent on every other card. Kept in every
    /// zone and through leaving the field, like `costMod` (R78's reset leaves it alone); a copy or a
    /// Transform is a new card with a count of its own (R57).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub times_played: Option<i32>,
    /// R783013 (upheld by R3039001): the card has used its Flashback, played from its graveyard by it,
    /// so it has no Flashback any more, printed or given (`layers`). Kept in every zone and through
    /// R78's and R766's resets, so the card is never offered from a graveyard by it again; a copy or a
    /// Transform is a new card without it. Only ever `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub flashback_spent: Option<bool>,
    /// ME-CN, R1300: the card is shown in Chinese (`effects::translate`). One rule reads it: a card
    /// in Chinese is CN (`query::tags_of`, R1176000). Kept in every zone and through R78's and R766's
    /// resets; a copy keeps it, a Transform's new card is without it. Only ever `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub chinese: Option<bool>,
    /// MD-B6, R943 (ME-CREATED): the instance was minted after the decks were built — by an
    /// effect or a rule during the game, never a dealt deck card. Public wherever the viewer may
    /// read the card. Kept in every zone and through R78's and R766's resets; a card that keeps
    /// its instance keeps it. Only ever `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub created: Option<bool>,
    /// R783004, R1040, R1044: the card was played face-down into the backrow as a Trap by its Cloaked
    /// (printed, or lent by an aura such as Knowledge Breaker's or Paranoia's) and has not finished
    /// revealing. Its controller's alone to read while it is face-down (R33, R1046); R78's reset takes
    /// it off with the card leaving the field (R1045). Absent on every other card.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub set_as: Option<SetAs>,
    /// MD-B15, R923: tags an effect gave the card (`effects::grant_tag`, Meditative #35). Part of
    /// the card for every instance-level tag read (`query::tags_of`); catalog pools never see it.
    /// Kept in every zone and through R78's and R766's resets; an instance copy keeps it, a Fuse
    /// unites it, a Transform drops it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub granted_tags: Option<Vec<Tag>>,
    /// ME-GRANT (MD-D13): the Death abilities other cards granted this card, in the order granted.
    /// R78's reset takes them off with the card leaving the field; an instance copy keeps them, a
    /// Fuse unites them, a Transform drops them — as `granted_tags` above.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub grants: Option<Vec<Grant>>,
    /// R1848003 (Stinkyscape #102 Book of Nono-Words, "their prices are set at 1, 2, 3, 4"): the X an
    /// X-cost card is set at, so its player chooses none: it is played for this X, which is its price
    /// (R65: exactly X, no modifier reaching it) and what its text reads. A price, so it rides a hand,
    /// a library and a bounce as `costOverride` does and R766 takes it off a card reaching a graveyard
    /// or an exile pile; a copy is a new card without it (R57). Absent on every other card.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub fixed_x: Option<i32>,
    /// R1845000: Nerfs no seat may read, the owner's included, waiting to land at §10.5 step 3 of the
    /// card's next play or cast (R1845001). Kept in every zone; a copy or a Transform is a new card
    /// without them (R57). Absent on every other card, so a game nothing hides a Nerf in serializes
    /// and hashes as before (D3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub hidden_nerfs: Option<i32>,
    /// R5238001: a secret grant's disguise (`effects::secret_grant`): keywords the seat that does not
    /// control the card is shown on it besides its own, on the true target and each decoy alike, so that
    /// seat cannot tell which holds the keyword. Taken off by R78's reset as the card leaves the field.
    /// Absent on every other card.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub shown_to_opponent: Option<Vec<Keyword>>,
    /// R3536000: has evolved, so it evolves no more; R78's reset takes it off; only `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub evolved: Option<bool>,
    /// R3536002: marked to enter the field evolved; rides every zone until the state check after it enters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub enters_evolved: Option<bool>,
    /// R3546000: fills four zones; stamped as it enters the field, or as a Fuse that keeps it makes it GIGA
    /// (R5359000); fixed there otherwise; taken off by R78's reset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub giga: Option<bool>,
    /// R3548001: the Woozy counter stamped on this card as it arrived, if one was up. Taken off by
    /// R78's reset with the card leaving the field; only its owner's view reads it. Stored under the
    /// keyword's old name, so a game filed before the rename hashes as it was filed (R5181000).
    #[serde(rename = "tipsy", default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub woozy: Option<WoozyStamp>,
    /// R3554003: the half of a slashed board this card was cast on (a Spell in the resolving zone)
    /// or stands on. Taken off by R78's reset with the card leaving the field. Absent on every other
    /// card, so a game nothing slashes serializes and hashes as before (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub half: Option<Half>,
    /// R3554007: the shared damage chain this Unit is in (S+ #7 Churnwalker). Taken off by R78's
    /// reset with the card leaving the field. Absent on every other card (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub shared_chain: Option<u32>,
    /// R3554007: the split damage chain this Unit is in. As `shared_chain`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub split_chain: Option<u32>,
    /// R4592002: the player whose deck this card started in (before any steal, swap or keeper).
    /// Kept in every zone and through resets; a copy is a new card without it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub started_in: Option<PlayerId>,
    /// R4591000: this Unit's Attack is set to `attack` while the game's turn is `turn`
    /// (`effects::firewall::attack_set_this_turn`), read after every other Attack layer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub attack_this_turn: Option<TurnAttack>,
    /// R4591001: this Unit can't attack or be attacked until its caster's next turn begins
    /// (`effects::firewall::is_contained`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub contained: Option<ContainedUntil>,
}

/// R783004, R1040, R1044: what a card played face-down as a Trap carries until it has revealed — how
/// it reveals (`cloaked`, by its Reveal; the three timings are from before patch v0.3.7), the turn it
/// was set in, the Echo stamped as it was set (none since then, R1045), and that a set Spell's own text
/// resolves now (`revealing`): once it has turned face-up as it reveals, or (R3806000) still face-down
/// as it is set under Meditative #99 Paranoia.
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
    /// R1045: the Echo stamped as the card was set, once. Nothing stamps one since patch v0.3.7:
    /// Radiant Paranoia's Echo is read as the Spell reveals (`alt_play::reveal_echo_bonus`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub echo: Option<i32>,
    /// R1044: a set Spell's Spell text is resolving now, as it reveals or (R3806000) as it is set under
    /// Paranoia. Only ever `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub revealing: Option<bool>,
}

/// B5 E12, R452: one cast being driven that makes its caster's choices at random (`random`), narrows
/// its target picks to enemies when one is legal (`targetEnemies`), or both. `casts` counts the casts
/// a random cast's resolution has made in all, itself included, against RANDOM_CAST_CHAIN_CAP.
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
    /// R1850004: its target picks are narrowed to its caster's own hero and permanents, strictly: a
    /// declaration with none of those is passed. Only ever `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub friends_only: Option<bool>,
}

/// A unit zone holds a Stack pile, top card first (§3.2).
pub type Pile = Vec<CardInstance>;

/// B3.1 rule 6: an animated "Animated on your turn" card's backrow zone, held for its return (SPEC §10.1).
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
    /// Lasts through that player's next turn; `fromTurn` is the turn it was created on (R48).
    NextTurnOf {
        player: PlayerId,
        from_turn: i32,
    },
    Used,
    Never,
}

/// One rung of a price (E15). `types` names the card types it reaches, all of them when absent — a
/// card's type is its running face's (B2.7, `faces::card_type_of`), and a text that says "Trap" names
/// "Field Trap" too, which the card's own list spells out. `minCost` makes it a threshold rule, "Cost
/// (N)+ cards", tested against the price the flat rungs left (R363). `amount` is added to the price
/// (below 0 a discount, above 0 a surcharge); `setTo` is "costs (N)", which wins over every add.
/// (TS `costRules.ts`; here because `PlayerModifier` holds one.)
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
    /// R4577003 (Infinite Assault #18 Prompt Engineer, "your Created cards"): the rule reaches only
    /// a Created card (`query::is_created`, R943). Absent, it reaches dealt and Created cards alike.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub created: Option<bool>,
    /// R4577003 ("but not less than (1)"): the rule's `amount` stops at this price, on the number
    /// every flat and threshold rung left, and never lifts a card already below it. Absent, the add
    /// has no floor of its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub floor: Option<i32>,
    /// R4592002 (Infinite Assault #187 Fine-Tuner, "your cards that started in your opponent's deck"):
    /// the rule reaches only a card that started in the opponent's deck.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub from_opponents_deck: Option<bool>,
}

/// What a player modifier does, discriminated on `kind` (TS: the union half of `PlayerModifier`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum ModifierKind {
    /// `minCurrentCost`: R48, R363 — only a card whose cost is then this or more (#77, "Cost (4)+").
    /// `onlyType` is "Spell" (§8.2 #35) or "Unit" (IA #60).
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
    /// R831005 (Meditative #53 Prestige, patch v0.3.10): the next card this player plays becomes Radiant
    /// as it is played (a cast counts, R70), and that play spends it; expiry `thisTurn`.
    RadiantNextPlay,
    // ---- v0.2.0 modifier kinds, by workstream: play pipeline (E15 costs, E39 stamping, Devil's Pact) ----
    // play pipeline B (E15, E39; R455). A price rule on this player's cards (`cost_rules.rs`): Classic #2's
    // "your next Trap or Field Spell costs (2) less" or "costs (0)" (until used, spent by the play it
    // priced), AI Alignment Tax's "(1) more during their next turn" (R48's `nextTurnOf`).
    CostRule {
        rule: CostRule,
    },
    /// Classic+ #14 Forever&: the next Spell its player plays gains this enchantment (E39), until used.
    EnchantNextSpell {
        enchantment: Enchantment,
    },
    /// Classic #23 Devil's Pact, R449: each card this player plays (a cast included, R70) is replaced at
    /// §10.5 step 3 by a new instance of `defId`, Radiant when `radiant` says so, which resolves as that
    /// play (`play_steps::replace_played_card`).
    ReplacePlays {
        def_id: String,
        radiant: bool,
    },
    // ---- v0.2.0 modifier kinds, by workstream: activate and turn (E28 rest of the game) ----
    /// B5 E10, R456: this player's turn ends once `actionsLeft` more main-phase actions of theirs have
    /// resolved. 0 is "your turn ends" — as soon as what is resolving now has resolved (Classic+ #26's
    /// "End your turn", the AI card Rate Limit) — and 1 is "you may take one more action, then your turn
    /// ends" (Classic+ #26 Radiant). `byInstanceId` is the card whose effect it is. Expiry `thisTurn`:
    /// ending the turn any other way ends it too (`reduce.rs` counts the actions and ends the turn).
    TurnEnds {
        actions_left: i32,
        by_instance_id: Option<String>,
    },
    /// B5 E28, R458: "For the rest of the game: at the start of your turn, …" (Classic+ #52). `resume`
    /// re-enters the card's step at each start of this player's turn, in R62's delayed-effect stage
    /// among the delayed effects in creation order (`seq`); `ranTurn` is the turn it last ran, so a
    /// prompt that pauses the stage never runs it twice. `label` is its badge (R169), the card's own
    /// words. Expiry `never`; several stack, each its own modifier. `atEnd` (R1861002, Stinkyscape #39)
    /// makes it "at the end of each of your turns" instead, in the end of turn's delayed stage.
    StartOfTurnEffect {
        seq: u32,
        resume: Resume,
        label: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        ran_turn: Option<i32>,
        /// R1861002: due at the end of this player's turns, not the start. Only ever `Some(true)`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        at_end: Option<bool>,
    },
    // ---- v0.2.0 modifier kinds, by workstream: damage and combat (E8 heal into damage) ----
    /// B5 E8: a heal of X on one of this player's enemies — the enemy hero or an enemy unit — deals X
    /// Pierce damage to it instead, from the converting card (Classic+ #22 Blood Moon's base face, "for
    /// the rest of this turn"). `converterId` rather than `sourceId`: the converter is a Trap already in
    /// its graveyard, and `endOrphanedModifiers` ends a `sourceId` modifier whose card left the field.
    HealToDamage {
        converter_id: String,
    },
    /// R757: #98's Armor Up — Armor on this player's hero, added to `damage::hero_armor_of`'s total from
    /// the moment it is gained until the cleanup that ends the opponent's next turn takes it off (expiry
    /// `nextTurnOf` the opponent), so it is gone when this player's next turn begins.
    HeroArmor {
        amount: i32,
    },
    /// R848 (Meditative #20): a chosen alternative win condition, held for the rest of the game
    /// (expiry `never`, R458). Several stack, each its own modifier, and any one met wins.
    AltWin {
        condition: AltWinCondition,
        threshold: i32,
    },
    /// MD-B22, R946: Showdown's turn watcher (Meditative #98, Radiant face) — for the rest of the
    /// turn, after a card of this player enters one of their zones in `lane`, the stored `resume`
    /// re-enters the card's step with the card's id in its data. Expiry `thisTurn`. `label` is its
    /// badge (R169), the card's own words.
    LaneWatch {
        lane: i32,
        resume: Resume,
        label: String,
    },
    /// R5237000 (FvH #4 KY's Unification Mandate): "for the rest of the game, whenever you summon a
    /// Unit, …" — after each card of this player's that later enters one of their zones (a permanent's
    /// resolved play, or a summon no play made), `resume` re-enters the card's step with the card's id
    /// in its data, as `LaneWatch` answers but in any lane; with `unitsOnly`, a Unit's only. Expiry
    /// `never`; several stack, each its own record. `label` is its badge (R169).
    SummonWatch {
        resume: Resume,
        label: String,
        /// Only ever `Some(true)`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        units_only: Option<bool>,
    },
    /// MD-C21, R1021: Meditative #48 Tranquility — this player's hero is immune to damage: every
    /// damage instance to it is 0 (a cap of 0 `damage::hero_damage_cap` reads at §4.4 step 3).
    /// Expiry is R757's Armor Up expiry, so it is gone as this player's next turn begins.
    HeroImmune,
    /// R4591004 (IA #168 Impenetrable): this player's Units are immune to damage — every damage
    /// instance to one of them is no damage instance at all, so Divine Shield stays (as in
    /// R1849000). Expiry is R757's Armor Up expiry, so it is gone as this player's next turn
    /// begins. Covers every Unit the player controls while it holds, summoned later ones included.
    UnitsImmune,
    // ---- Meditative+ (docs/meditative-plus-set.md MP5, issue #1180) ----
    /// R1180001 (Meditative+ #11 Living Mana Potion): "You have Spell Damage +N this turn" — added to
    /// this player's Spell Damage, the one sum §4.4 step 0 reads (`damage::spell_damage_of`), while it
    /// is live. Expiry `thisTurn`; several stack, each its own modifier, and none has a source, so it
    /// stays when the card that gave it leaves.
    SpellDamage {
        amount: i32,
    },
    /// R1180004 (Meditative+ #6 Bloodbloom): the next Spell this player plays from their hand, face-up,
    /// costs no mana and `multiple` times its cost in health (`mana::health_price_rule`), and gains
    /// `echo` Echo (the Radiant face's 1). Expiry `used`: the play it prices spends it, and a newer
    /// one replaces it (`effects::price_next_spell_in_health`).
    HealthPrice {
        multiple: i32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        echo: Option<i32>,
    },
    // ---- Stinkyscape (issue #1848) ----
    /// R1848002 (Stinkyscape #13 Asphyxiants Cloud, "your next Spell this turn has Poisonous"): the next
    /// Spell this player plays face-up (a cast included, R70) has `keyword` for its resolution, given
    /// at §10.5 step 4 as Forever&'s enchantment is (`play_steps::give_next_spell_keywords`), which
    /// spends it. Expiry `thisTurn`; several are each spent by that one Spell.
    KeywordNextSpell {
        keyword: Keyword,
    },
    /// R4590001 (IA #130 Prompt Injection): the next Spell this player plays face-up has its declared
    /// targets drawn at random (`random_targets::play_targets_random`), spent at §10.5 step 4. A
    /// countered play spends none (R90); a cast never carries one (R70). Expiry `used`.
    RandomTargetsNextSpell,
    // ---- Stinkyscape's Starship (issue #1852) ----
    /// R1852006: "Your Starship launch costs (N)": this player's next launch by the Activate costs
    /// `cost` (`starship::launch_cost`), the least of several, until a launch it prices spends it
    /// (expiry `used`).
    StarshipLaunchCost {
        cost: i32,
    },
    // ---- Stinkyscape's drones (issue #1863) ----
    /// R1863000 (Stinkyscape #44 Great Paperclip Theory): "for the rest of the game, the first time you
    /// play each …": after this player's first resolved play (a cast included, R70) of each of `def_ids`,
    /// `resume` re-enters the card's step with that card's `defId` in its data, and the definition comes
    /// off `def_ids`. Expiry `never`; several stack, each its own record. `label` is its badge (R169).
    PlayWatch {
        def_ids: Vec<String>,
        resume: Resume,
        label: String,
    },
    // ---- Stinkyscape's Calls to Chaos (issue #1882) ----
    /// R1882004 (Stinkyscape #150 Call to Chaos (Stinky Edition), entry 8): "for the rest of the game,
    /// whenever an Acclaimed card dies, its controller casts a random Call to Chaos": after each
    /// `destroyed` of a card that prints `tag`, either player's, `resume` re-enters its step as the
    /// player who controlled the card as it died. Expiry `never`; several stack, each its own record.
    /// `label` is its badge (R169).
    DeathWatch {
        tag: crate::wire::Tag,
        resume: Resume,
        label: String,
    },
    // ---- Stinkyscape+'s Calls to Chaos (issue #3570) ----
    /// R3570004 (Stinkyscape+ #142 Call to Chaos (Mindustrial-Swarm Edition), entry 8): "for the rest of
    /// the game, when you launch a Starship, cast a random Call to Chaos and summon a random (2) cost
    /// Weapon": after each `starshipLaunched` of its holder, `resume` re-enters its step as the holder.
    /// Expiry `never`; several stack, each its own record. `label` is its badge (R169).
    LaunchWatch {
        resume: Resume,
        label: String,
    },
    // ---- Stinkyscape's War Doctrines (issue #1859) ----
    /// R1859007: "For the rest of the game, your Units have Trample": every Unit this player controls
    /// on the field has `keyword` (§10.4, beside the auras' grants), those that arrive later too, but
    /// a Vanilla, Dormant or buried one (`layers::lent_by_player`). Expiry `never`; it outlasts the
    /// War Doctrine that gave it. R1870004: Stinkyscape #4.4 Last Word's "your Units have Charge during
    /// it" is the same modifier with expiry `nextTurnOf`, lending only while live (`mana::modifier_is_live`).
    /// R4508000: one a Spell made lends nothing to a Unit Immune to Spells (§6.1, R4453000).
    UnitsHaveKeyword {
        keyword: Keyword,
        /// R4508000: set when a Spell made it (`restrictions::effect_is_from_spell`), so it passes a Unit
        /// Immune to Spells by (§6.1, R4453000). Only ever `Some(true)`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        from_spell: Option<bool>,
    },
    /// R4586006 (Infinite Assault #33 Uncanny Valley, "Enemy Units have −N Attack until your next
    /// turn"): every Unit this player controls on the field has `amount` more Attack — below 0 a
    /// cut — those that arrive later too (`layers::attack_lent_by_player`), gated as R1859007.
    /// Attack is floored at 0 (§10.4). Expiry `nextTurnOf` the caster's turn (R757); R4588000,
    /// R4594002: `thisTurn` for "your Units have +N Attack this turn" (`give_units_attack_this_turn`).
    UnitsAttack {
        amount: i32,
        /// R4594002: set when a Spell made it (`restrictions::effect_is_from_spell`), so it passes a Unit
        /// Immune to Spells by (§6.1, R4453000). Only ever `Some(true)`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        from_spell: Option<bool>,
    },
    /// R5237007 (FvH #73 Bloodforged Crusader, "for the rest of the game your Humans have +2/+2"): every
    /// Unit this player controls on the field whose tags (`query::tags_of`) hold one of `tags` — every
    /// Unit, absent — has `attack` more Attack and `health` more max Health, those that arrive later too
    /// (`layers::stats_lent_by_player`), gated as R1859007's lend. Live from the moment it is made until
    /// its expiry, as `UnitsAttack` is.
    UnitsStats {
        attack: i32,
        health: i32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        tags: Option<Vec<crate::wire::Tag>>,
        /// Set when a Spell made it, so it passes a Unit Immune to Spells by (R4508000). Only ever
        /// `Some(true)`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        from_spell: Option<bool>,
    },
    /// R5237008 (FvH #95, Radiant face, "for the rest of the game your cards have <keyword>"): every
    /// card this player controls on the field (any row) or resolving has `keyword`
    /// (`layers::lent_to_cards`), those that arrive later too, but a Vanilla, Dormant or buried one.
    /// Expiry `never`; it outlasts the card that gave it.
    CardsHaveKeyword {
        keyword: Keyword,
        /// Set when a Spell made it, so it passes a card Immune to Spells by (R4508000). Only ever
        /// `Some(true)`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        from_spell: Option<bool>,
    },
    // ---- Stinkyscape+ Balance Changes V (issue #4353) ----
    /// R4353020 (Stinkyscape+ #79 A Glimpse into the Endless Sea, "You are immune to fatigue damage"):
    /// this player's draws from an empty library still happen, counted and announced (`fatigue`, its
    /// nominal hit), but deal their hero no damage (`draw::draw_one`). Expiry `never`; several are one.
    FatigueImmune,
}

/// `{ id; expiry } & (kind union)`: one player-level modifier (§10.1 `PlayerState.mods`). The kind's
/// fields are flattened beside `id` and `expiry`, as TS writes them.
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
    /// B5 E27, R458: the first turn number whose boundary may run it — "at the end of your *next* turn"
    /// (Classic #37 Radiant) is made with the current turn plus one, so the end of the turn it was made
    /// on passes it by. Absent: the next such boundary.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub not_before: Option<i32>,
    /// A serializable continuation: script id, hook name, captured data (§10.6).
    pub resume: Resume,
    /// R174: the instance this effect is aimed at, when it is aimed at one on the field (#50 Kpop
    /// Fanatic's chosen permanent). The entry is dropped the moment that card leaves the field
    /// (`zones::move_to_zone`), so a card that comes back — bounced and replayed, or a Reborn body — is a
    /// new arrival the effect never chose, and R76's "fizzles if the target has left the field" holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub watch: Option<String>,
    /// R1140 (ME-HANDMARK, Meditative #76 Do or Die): the hand cards this effect is aimed at, in the
    /// order it picked them. Each is dropped the moment its stay in that hand ends
    /// (`zones::forget_hand_watch`), and the entry with it once none is left; as it runs, its step
    /// reads the ones still watched (`effects::delay::HAND_WATCH_KEY`). Absent on every other entry,
    /// so a game that never watches a hand hashes as it did before this field existed (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub hand_watch: Option<Vec<String>>,
    /// R1181000 (Meditative+ #4 Supply Drop's "in 3 turns"): the `turns_started` count of `at.player`
    /// at which the entry comes due, so it waits through that player's turns before then. Absent on
    /// every other entry (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub due_own_turn: Option<i32>,
    /// R1181000: the caption of the countdown badge an entry with `due_own_turn` shows its owner's side
    /// in both views while it waits (R169). Absent: no badge.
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
    /// A named step, so a continuation reads as the script wrote it (§10.6).
    pub step: String,
    pub radiant: bool,
    /// The instance the script belongs to, when it still exists.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub instance_id: Option<String>,
    #[cfg_attr(feature = "ts", ts(type = "Record<string, unknown>"))]
    pub data: IndexMap<String, Value>,
}

/// One paused step of an engine sequence (§9.3: "mid-action choices are state, not callbacks").
/// A work item never holds effects — those are closures — it names the continuation to re-enter,
/// so a state with paused work survives JSON and replays exactly (`work.rs`).
///
/// §10.3: an emitted event waiting for the trigger loop to dispatch it.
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

/// R30: a spell's pending Echo repeats. A repeat waits here while a prompt from the first
/// resolution is still open, so the sequence survives the pause (§10.6, `work.rs`).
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
    /// B5 E18: what this option counts against the prompt's `budget`: a `pick` option's R65 cost, a
    /// `market` lot's price, a barter's yuan written negative (R1000, R1001).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub cost: Option<i32>,
    /// A face the option shows: the card it offers is Radiant, or a definition is offered Radiant.
    /// Only ever `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub radiant: Option<bool>,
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
    /// B5 E18: a `pick` prompt's budget — the most its picked options' `cost`s may add up to (Classic
    /// #44's "a total cost of (5) or less"), or a `market` prompt's yuan left (R1000). Absent on every
    /// other prompt, so a state without one hashes as it did before the field existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub budget: Option<i32>,
    /// A `craft` prompt's mode beyond Meditative #17's free crafter: Scratch Pad's empty canvas or a
    /// potion frame (R1182000 to R1182002), which the answer check and the client read. Absent on
    /// every other prompt and on Meditative #17's, so a state without one hashes as it did (D9).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub craft_mode: Option<CraftMode>,
    /// R1563007: a `craft` prompt's offer, the only blocks its answer may use (`CraftOffer`). Absent on
    /// every other prompt and on Scratch Pad's, so a state without one hashes as it did (D9).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub craft_offer: Option<crate::wire::CraftOffer>,
    /// R1184000: an `answer` prompt that is one question of a sequence (Meditative+ #20 KY's
    /// Competition) carries the right answers so far, which its chooser sees, and offers Stop after
    /// its answers (`prompts::ANSWER_STOP_KEY`). Absent on every other prompt (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub streak: Option<i32>,
    pub resume: Resume,
}

/// §2.1 step 3, R265: one seat's mulligan while the mulligans are open. `prompt` is the seat's own
/// prompt, whose options are its opening hand; `keep` is its sealed answer — the ids it keeps — and
/// null until it answers. Nothing reads an answer before both seats have given one (R266).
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

/// §4.2 step 4 and R44: the attack whose trap window is open — the moment between a declaration,
/// which has already spent the attacker's exertion, and the damage of step 5. `combat.rs` opens
/// it, a trap that fires inside it closes it with `effects::combat::cancel_attack` (§6.3 "Cancel an
/// attack"), and step 5 reads it back to find out whether there is still a combat to resolve.
///
/// Ids and flags only, like the rest of §10.1: no instances and no closures, so the field survives
/// a clone of the state. That is not decoration here — My Pawn's window hands the rest of the turn to
/// the AI policy, which drives `reduce`, which clones, so by the time step 5 runs every
/// `CardInstance` the declaration was built from is a different object and only the ids still name
/// the same cards.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct DeclaredAttack {
    /// This declaration, told apart from one opened inside its own window (R44's AI turn takes
    /// actions of its own). Deterministic, from `nextSeq`, so a replay mints the same ids.
    pub id: String,
    /// The attacker's instance id.
    pub attacker_id: String,
    /// §4.2 step 2's two possibilities: an enemy unit's instance id, or `hero-<player>`.
    pub target_id: String,
    /// Set by `cancel_attack` inside the window, so step 5 resolves no combat (§6.3, R44).
    pub cancelled: bool,
    /// R220: the player who declared it, whose unit the attacker must still be at step 5.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub by: Option<PlayerId>,
    /// R220, R174: the field's departures when it was declared (`stays::exit_mark`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub exits_from: Option<u32>,
    /// ME-ATTACKSUMMON (R1202): bounce the substitute after its combat when set — Windfast's base
    /// face bounces the summoned Unit if it is still on the field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub bounce_after: Option<bool>,
    /// MD-D19, R1122: a trap in the window re-aimed this attack at an ally of its attacker, which
    /// §4.3 then resolves as a combat between allies. Only ever `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub redirected: Option<bool>,
    /// MD-D20, R1123: once that combat's state check has run, this player gets a fresh copy of each
    /// Unit it destroyed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub copies_for: Option<PlayerId>,
}

/// MD-D28, R1125: the verdict on one opponent's play — whether it was their best-scored playable
/// card, judged on the pre-play state from their own view. Never in a view (§10.8).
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
    /// The cost each play this turn actually paid (R56), in play order beside `playedIds`, a cast's 0
    /// included (R70). #64 Gifted Program's "the first card costing 1 or less you play each turn" is
    /// the player's count, not the card's (R213). Optional so a log written without it reads as no
    /// plays; `startTurn` rebuilds the log, which clears it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub costs_paid: Option<Vec<i32>>,
    /// B5 E4: this turn's plays by the type each was played as (B2.7), casts included (R70), countered
    /// plays never — Classic+ #37 Wardrum counts Spells, Field Spells and Traps. `startTurn` rebuilds
    /// the log for both players, which clears it as it clears the rest of "this turn".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub played_by_type: Option<IndexMap<CardType, i32>>,
    /// R1223: how much mana this player borrowed this turn, one debt however many spends made it;
    /// above 0 is "used the credit line" (R1225). `startTurn` rebuilds the log, which clears it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub mana_borrowed: Option<i32>,
    /// R1223: how many instalments this turn's debt is split into. Cleared with the log.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub borrowed_parts: Option<i32>,
    /// R1224: the instalment actually taken off this turn's refresh, after any forgiveness — the
    /// locked crystals the view shows. Set at the refresh, which follows the log reset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub mana_locked: Option<i32>,
    /// R3800003: how many entries `playedIds` held as this turn's end began (§2.2), set on a player's log
    /// by the first card it plays or casts during the end (absent, every play came before it, so a game
    /// with none hashes as before, R767000): Classic+ #37 Wardrum's end of turn casts from the plays
    /// before it, so what the end of turn itself plays or casts (another Wardrum's copies) joins no pool.
    /// `startTurn` rebuilds the log, which clears it, and a game over clears it too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub played_before_end: Option<i32>,
    /// R4591002 (IA #152 Rate Limiter): the ids of the Units that attacked on this turn while an
    /// attack limit acted, in the order they first attacked — beside `played_before_end`. A Unit
    /// that attacked and then left the field still counts, and one already counted may attack
    /// again. Written only while a limit acts, so a game with no limit serializes as before (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub attackers: Option<Vec<String>>,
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

/// R1853000–R1853005, R2250002: Stinkyscape's Marketplace (`marketplace.rs`), one for both players:
/// each player's offers, rolled at the start of their turn, the lots effects added, and the quotes the
/// Resources and the cards that sell from the hand fetch this turn.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct Marketplace {
    /// The lots on offer, by their index: each player's rolled offers and the lots effects added, in
    /// the order they were made.
    pub offers: Vec<MarketOffer>,
    /// R1853002: what each of the catalog's Resources sells for this turn. Absent while the catalog
    /// holds none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<ResourceQuote>>", optional))]
    pub quotes: Vec<ResourceQuote>,
}

/// R1853005, R2250002, R3047002: one lot at the Marketplace: a card of `def_id`, at `price` Credits (`base`
/// before it moved), offered to `owner` alone, `stock` of it and the copies each player has bought.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct MarketOffer {
    pub def_id: String,
    /// R1853001: a Radiant lot, sold on its Radiant face. Only ever `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub radiant: Option<bool>,
    pub base: i32,
    pub price: i32,
    pub stock: i32,
    pub bought: PerPlayer<i32>,
    /// R2250002, R1853005: the one player the lot is offered to: the player it was rolled for, or the
    /// player an effect added it for. Absent on no lot since #2250.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub owner: Option<PlayerId>,
    /// R1853005: a lot an effect added for the rest of the game, at a price that never moves, renewed
    /// at its owner's turn start; absent on a rolled offer, which the owner's next turn start replaces.
    /// Only ever `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub fixed: Option<bool>,
    /// R3047002: the Buffs the lot was rolled with, each landed on the card bought (R3047003) and each
    /// raising `base`. Absent on a lot with none, a Nerfed or a fixed one among them (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub buffs: Option<i32>,
    /// R3047002: the Nerfs the lot was rolled with, each landed on the card bought (R3047003) and each
    /// lowering `base`. Absent on a lot with none, a Buffed or a fixed one among them (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub nerfs: Option<i32>,
}

/// R1853002: what a Resource of `def_id` sells for at the Marketplace this turn, on each face.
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

/// R1183002 (Meditative+ #18 Cognitive Offloading): the engine plays the rest of this player's turn
/// `turn` (`subsystems::autopilot`); `actions` counts what it has taken, toward
/// `AUTOPILOT_MAX_ACTIONS`. Set by the `autopilot` verb on its caster's own turn, or by an autopilot
/// aura as its controller's turn begins (R1844000), cleared at that turn's cleanup.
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
    /// R1844000: the R456 actions taken on a turn an autopilot aura engaged, read against the aura's
    /// count; absent for Cognitive Offloading's whole turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub aura_actions: Option<i32>,
}

/// R1180006: the answering card last named for a player (R1180005) and the answers before it in that
/// chain, counting the first as 1; the chain ends when its count reaches SPELL_ANSWER_CHAIN_CAP.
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

/// R1847000 (Stinkyscape #148 Alteran Reach): a player's starscape map (`subsystems::starscape`), charted
/// from the match rng at their first travel. `nodes` is the map, node n at `nodes[n - 1]` and the edge
/// last; `at` is the node they stand on, 0 the start; `travelled_on` is the `GameState.turn` of their
/// last travel (R1847002).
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

/// R3548000: a player's Woozy counter (`woozy.rs`): the count, and the turn it first rose on,
/// which a stamp newer than a clearing reads. Absent at none, so a game without one hashes as before.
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

/// R3548001: what a card carries of the Woozy counter that was up as it arrived: whose, how high and
/// on which turn. Written as the card is drawn, played or summoned while the counter is up; R78's
/// reset takes it off as the card leaves the field.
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

/// #936 S3: a Duos duel's side — its team's shared pool, the pool's cap, whether this seat's own HP
/// is spent, and the own HP it started on (B12–B15, `duos_life.rs`). Present only in a duel a
/// `DuosState` holds, so a 1v1 state hashes as before (B3).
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
    /// R4831000: the own HP this seat started on, its team's `own_health` (`duos_seat`), which
    /// `query::starting_health_of` answers for the seat, spent or not. Absent at DUOS_OWN_HEALTH, so a
    /// co-op game on the standard rules serializes and hashes as before and a state stored before this
    /// field loads.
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
    /// Cards mid-resolution: a Spell sits here between its play and its graveyard (§10.5).
    pub resolving: Vec<CardInstance>,
    pub units: Vec<Option<Pile>>,
    pub backrow: Vec<Option<CardInstance>>,
    pub locks: RowFlags,
    pub mods: Vec<PlayerModifier>,
    pub turn_log: TurnLog,
    pub draw_offer: DrawOfferState,
    pub fatigue_count: i32,
    /// Turns this player has started, for the mana refresh (§2.3).
    pub turns_started: i32,
    /// R1223: the instalment due at each of this player's coming refreshes, the next one first,
    /// with trailing zeros trimmed; `None` when empty, so a game without credit hashes as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub owed_instalments: Option<Vec<i32>>,
    /// My Pawn: the AI policy plays out the rest of this turn (R44).
    pub ai_turn: bool,
    /// R180: this seat's handicap. Absent means HUMAN_HANDICAP, and createGame never stores one equal
    /// to it, so a game without handicaps hashes exactly as it did before this field existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub handicap: Option<Handicap>,
    /// R4595000: the sets this seat's deck was dealt from, public, as the setup named them
    /// (`CreateGameOptions.deckSets`). Determinization samples the seat's unseen cards from these sets'
    /// non-token cards. Absent, the seat names none and samples as before, so no other game's hash moves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub deck_sets: Option<Vec<SetName>>,
    /// R345: `false` once this player has turned R82's automatic turn end off (`setAutoEndTurn`).
    /// Absent means on, and turning it back on deletes the field, so a game in which nobody touched
    /// the setting hashes exactly as it did before this field existed. Only ever `Some(false)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "false"))]
    pub auto_end_turn: Option<bool>,
    // ---- v0.2.0 player fields, by workstream: field (B3.1, E20, E21, E22) ----
    /// B5 E21: the dormant cards beneath each backrow zone's top card, top first, by lane (index lane −
    /// 1). The top stays in `backrow` and is the one card that acts there (§3.2, R13); these are face-down
    /// and not on the field for effects (`zones::is_buried`). Absent while no backrow zone holds a pile, so a
    /// game that never builds one hashes as it did before the field existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub backrow_piles: Option<Vec<Vec<CardInstance>>>,
    /// B5 E21, R446: the Unit a carrier in each backrow zone holds, by lane — a Unit played on top of a
    /// backrow card whose static flag lets one (Classic+ #33 Ivory Tower). It stands in that backrow
    /// zone (its `zone.row` is "backrow"), is a Unit for every rule (`zones::active_units_of`), and can
    /// neither attack nor be attacked (`zones::is_carried`). Absent while nothing is carried.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub carried: Option<Vec<Option<CardInstance>>>,
    // ---- v0.2.0 player fields, by workstream: play pipeline (E4 play counters, E11) ----
    /// B5 E4, R451: what this player's plays leave for the rest of the game, never reset
    /// (`play_counts.rs`): `playedByTag`, their plays by tag (Classic+ #64's Fruit, AI Scaling Law's AI),
    /// casts included (R70) and countered plays never; `lastFaceUpPlay`, the last face-up card they
    /// played (AI Autocomplete). Absent until their first play, so a game without one hashes as it did
    /// before this field existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub game_log: Option<GameLog>,
    /// R4589000: what this player's plays and deaths leave for the Recursion cards to read back
    /// (`recursion_log.rs`): every face-up play this game and every Unit that died under them.
    /// Absent until the game holds an Infinite Assault card (or, R5237013, a Plagiarized one), so a game
    /// without one hashes as it did before this field existed (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub recursion: Option<RecursionLog>,
    // ---- v0.2.0 player fields, by workstream: activate and turn (E3, E4 draw counts, E10) ----
    /// B5 E3, E4, R457: how many draws this player has made on turn `turn`, whoever's turn it is — a
    /// fatigue draw included, a draw a limit stopped not. A count kept for an earlier turn reads as 0,
    /// so it resets where the turn log does without anything clearing it (`draw::draws_this_turn`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub draws: Option<DrawCount>,
    /// R1838000: how many Trades this player has made on turn `turn`, kept as `draws` is: a count kept
    /// for an earlier turn reads as 0 (`trade::trades_this_turn`). Absent until their first Trade, so a
    /// game nobody trades in hashes as it did before this field existed (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub trades: Option<DrawCount>,
    /// R1838000: the Trades this player may make each turn, once an effect has set a figure of their
    /// own; absent means `TRADES_PER_TURN` (`trade::trades_per_turn_of`), so a game that never sets
    /// one hashes as it did before this field existed (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub trades_per_turn: Option<i32>,
    /// R2176001: how many Calls to Chaos this player has cast on turn `turn` by S #150's death watch
    /// (R1882004), kept as `draws` is: a count kept for an earlier turn reads as 0
    /// (`call_to_chaos_stinky::death_watch_casts_this_turn`). Absent until the watch first casts, so a
    /// game without one hashes as it did before this field existed (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub death_watch_casts: Option<DrawCount>,
    /// R3570004: how many launches S+ #142's launch watch (entry 8) has answered for this player on turn
    /// `turn`, kept as `death_watch_casts` is: a count kept for an earlier turn reads as 0
    /// (`call_to_chaos_mindustrial_swarm::launch_watch_answers_this_turn`). Absent until the watch first
    /// answers, so a game without one hashes as it did before this field existed (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub launch_watch_casts: Option<DrawCount>,
    // ---- Meditative player fields (docs/meditative-set.md M5, ME-HANDCAP) ----
    /// R1143: this player's hand size for the rest of the game, once an effect has set one (Meditative
    /// #79 Touched by KY), the latest setting winning; every rule that reads the hand cap reads it
    /// (`query::hand_cap_of`). Absent means `HAND_CAP`, so a game that never sets one hashes as it did
    /// before this field existed (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub hand_cap: Option<i32>,
    /// ME-JADE, R961: this player's Jade Counter, public, which only rises (`effects::jade`). Absent until
    /// it first rises, so a game without a Jade hashes as it did before this field existed (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub jade: Option<i32>,
    /// R844 (Meditative #18, #19): the `turns_started` index through which this player's refresh
    /// gives 0 mana. Absent while no loss covers a future refresh, so a game that never loses one
    /// hashes as it did before this field existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub lost_refresh_through: Option<i32>,
    /// R1854003: the mana crystals effects have moved on this player's count (§2.3's "turns you have
    /// started", inside the cap): negative once theirs were stolen, positive once they stole some under
    /// the steal of v0.6.9c and before (`mana::max_mana_for`; R4331001 counts a steal's gain apart).
    /// Absent (never 0 stored) while none moved, so a game without a steal hashes as it did before this
    /// field existed (D3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub mana_crystals: Option<i32>,
    /// R4331001: the mana crystals this player stole (`mana::move_mana_crystals`), counted on top of
    /// the cap rather than inside it, so a steal can take them past it; a steal from this player takes
    /// them too. Absent (never 0 stored) while none were stolen, so a game without a steal hashes as it
    /// did before this field existed (D3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub stolen_mana_crystals: Option<i32>,
    /// R5237003 (FvH #18 Villa-D Moneybags): how far effects have raised this player's mana cap for the
    /// rest of the game (`effects::mana::raise_mana_cap`), added to the seat's `Handicap.mana_cap`
    /// wherever the cap is read (`mana::mana_cap_of`). Absent (never 0 stored) while none has, so a game
    /// without one hashes as it did before this field existed (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub mana_cap_bonus: Option<i32>,
    /// R5237002 (FvH #16.2 Travertine Golem): the mana this player left unspent at the end of their last
    /// turn (their last Float, R1563000), set at their cleanup beside `turnLog.unspentAtEnd` and never
    /// reset, so it holds through their next turn (`query::float_last_turn`). Absent before their first
    /// turn ends, and in a game holding no Felinors vs Humans card (`recursion_log::fvh_kept`), so no
    /// other game's hash moves (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub last_float: Option<i32>,
    /// R846 (Meditative #19.1): extra turns owed to this player, taken when their turn ends by
    /// starting their turn again. Absent (never 0 stored) while none is owed, so a game without one
    /// hashes as it did before this field existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub extra_turns: Option<i32>,
    /// R847 (Meditative #19.1): once-a-game Temporal Rift flag — set when a Rift grants this player
    /// an extra turn, so a later Rift grants none. Only ever `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub rift_extra_turn: Option<bool>,
    /// R850 (Meditative #8, #20): set when an effect wins the game for this player outright
    /// (`win_game`). Only ever `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub won_by_effect: Option<bool>,
    /// #936 S3, B12: this seat's Duos life. Present only in a duel a `DuosState` holds, so a 1v1 state
    /// hashes as before this field existed (B3). Every write to `hero.health` goes through
    /// `duos_life.rs`, which reads it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub duos: Option<DuosLife>,
    /// R1183002: the autopilot plays the rest of this player's turn. Absent but in that turn, so a
    /// game without Meditative+ #18 hashes as before this field existed (D9).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub autopilot: Option<Autopilot>,
    /// R1844001: the turn this player is shown the Pareto hint for (the `pareto_hint` verb); absent
    /// otherwise, so a game without it hashes as before this field existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub pareto_hint: Option<i32>,
    /// R1180006: the answer chain under way (R1180005) — the card last named to answer one of this
    /// player's Spells and how many answers led to it. Absent but while one is, so a game without an
    /// answering card hashes as before this field existed (D9).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub answer_chain: Option<AnswerChain>,
    // ---- Stinkyscape player fields (#1840, `resources`) ----
    /// R1840005: this player's Credits, public, gained by playing or discarding Resources (R2250001) and
    /// by selling cards, and spent at the Marketplace (`resources::add_market_credits`). Named apart
    /// from Jlarna's credit line (R1223).
    /// Absent until first gained, so a game without Credits hashes as it did before this field existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub market_credits: Option<i32>,
    /// R1843000 (Stinkyscape #18's Brains): the votes cast this turn to remove this player from the
    /// game (`effects::vote_out`). Absent until a first vote, so a game without one hashes as before
    /// this field existed (D3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub votes: Option<VoteTally>,
    /// R1843002 (Stinkyscape #148.1 Edge of the Universe): set when this player flees
    /// (`effects::flee`), with what it leaves the other player; the state check's game-end point ends
    /// the game on it. Absent otherwise, so a game without one hashes as before this field existed
    /// (D3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub fled: Option<crate::wire::FleeOpponent>,
    /// R1847000: this player's starscape map, public. Absent until their first travel, so a game
    /// without one hashes as before this field existed (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub starscape: Option<StarscapeMap>,
    /// R1855003 (Stinkyscape #166 and #167, the Scanning Probes): how many of this player's Anomaly
    /// scans have missed (`effects::scan_for_anomaly`), each adding to their later scans' chances.
    /// Absent until the first miss, so a game without one hashes as before this field existed (D3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub anomaly_misses: Option<i32>,
    /// R3536004: how many of this player's cards evolved this game (`evolution::begin`). Absent
    /// until the first, so a game without one hashes as before this field existed (D3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub evolutions: Option<i32>,
    /// R3540000: the Burn on this player's hero (`afflictions::afflict`), ticking once at the end of the
    /// turn (R4154000). Absent at none, so a game without one hashes as before this field existed (D3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub hero_burn: Option<i32>,
    /// R3540000: the Toxic on this player's hero, as `hero_burn`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub hero_toxic: Option<i32>,
    /// R3548000: this player's Woozy counter, public on both seats. Absent at none, so a game
    /// without one hashes as it did before this field existed. Stored under the keyword's old name,
    /// so a game filed before the rename hashes as it was filed (R5181000).
    #[serde(rename = "tipsy", default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub woozy: Option<WoozyCounter>,
    /// R3560000: the once-a-game firsts this player has used, by key (S+ #120, #121). Absent until
    /// the first, so a game without one hashes as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub once_a_game: Option<Vec<String>>,
}

/// R1843000: one player's votes to remove them from the game, on turn `turn` (`PlayerState.votes`).
/// A tally kept for an earlier turn counts nothing: the first vote of a later turn starts it again.
/// `ballots` holds one card per definition, in the order they voted; `VOTE_TALLY_SIZE` of them remove
/// the player at the state check's game-end point (`win_conditions::vote_check`).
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
    /// R848 (Meditative #20): which measure a chosen alternative win condition reads.
    pub enum AltWinCondition {
        Health = "health",
        Graveyard = "graveyard",
        Board = "board",
    }
}

/// Ceaseless Void's four game counters (R55): `GameState.counters`.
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

/// Nonce dedupe: one already-applied action and the events it produced (§9.3, `GameState.applied`).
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
    /// Player-turn counter, 1-based, capped by TURN_CAP_PLAYER_TURNS (§2.5, R2).
    pub turn: i32,
    pub active: PlayerId,
    pub phase: Phase,
    pub players: PerPlayer<PlayerState>,
    pub pending: Option<PendingChoice>,
    pub trigger_queue: Vec<QueuedTrigger>,
    /// The attack whose trap window is open, between declaration and damage (§4.2 step 4, R44).
    pub declared_attack: Option<DeclaredAttack>,
    /// MD-D28, R1125: the verdict on the last judged play, stored as the play began. Never in a
    /// view (§10.8). Absent while no card judges plays, so a game without one hashes as it did
    /// before this field existed (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub play_judgement: Option<PlayJudgement>,
    /// Paused sequences waiting to continue, in order (§9.3, §10.6).
    pub work: Vec<WorkItem>,
    /// R113: how many items the *current* pause cascade has parked. A scope parks its remainder at
    /// this index and advances it, so one cascade lands innermost-first, and taking an item resets it
    /// to 0 so the next cascade is inserted ahead of everything still owed. Neither a plain queue nor
    /// a plain stack is correct: a Cry's parked tail must run before the play steps that follow it,
    /// while a prompt opened *inside* that tail must run before both.
    pub work_cursor: usize,
    /// Echo repeats owed but not yet resolved (R30).
    pub echo_queue: Vec<EchoItem>,
    /// Events emitted but not yet dispatched to triggers (§10.3).
    pub dispatch: Vec<DispatchItem>,
    pub delayed: Vec<DelayedEffect>,
    /// Ceaseless Void's four game counters (R55).
    pub counters: GameCounters,
    pub transient_defs: IndexMap<String, CardDef>,
    /// Zones a dying Reborn unit holds until it returns (R64).
    pub reserved: Vec<ZoneRef>,
    /// Players whose mulligan has resolved, in seat order (§2.1, R265).
    pub mulliganed: Vec<PlayerId>,
    /// §2.1 step 3, R265: both seats' mulligans, open at once. Present only while they are open — the
    /// opening deal done, `pending` null, phase `mulligan` — and gone the moment the second answer
    /// resolves them, so a state past its mulligan hashes as it did before this field existed.
    /// `pending` stays the one prompt §10.1 allows; the two mulligans are the one sealed-bid step.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub mulligan: Option<PerPlayer<MulliganSeat>>,
    pub result: Option<GameResult>,
    /// Next instance/choice/trigger id, so ids are deterministic under replay.
    pub next_id: u32,
    /// Monotonic sequence for R68's creation order.
    pub next_seq: u32,
    /// Nonce dedupe: the events each already-applied action produced (§9.3).
    pub applied: Vec<AppliedAction>,
    /// R217: how many cards the cast-on-draw chain that is running has cast, draws made by its casts
    /// included, so R58's cap bounds the whole chain. Present only while a chain runs (a pause inside
    /// one keeps it here for the answer), and gone once the draw that began it has finished.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub cast_chain: Option<i32>,
    /// R174: the field's departures, counted, and each card's latest (`stays.rs`). An effect aimed at a
    /// card on the field is aimed at that stay, and a sequence a prompt splits resumes in a later
    /// action whose event list does not hold what happened before the pause, so "has this card left
    /// the field since" is read off this record, which survives the pause. Absent until a card first
    /// leaves the field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub field_exits: Option<FieldExits>,
    /// R2396000: the killers that answer "Whenever this destroys a Unit" even once gone, each as it
    /// stood when it killed, by the id of the Unit it killed: written as the state check reports the
    /// death (`state_check::collect`), taken as that `destroyed` is dispatched
    /// (`triggers::dispatch_event_at`). Absent while none waits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub kill_snapshots: Option<IndexMap<String, CardInstance>>,
    // ---- v0.2.0 game fields, by workstream: field (B3.1 home zones, E21) ----
    /// B3.1 rule 6, R383: the backrow zone each animated "Animated on your turn" card goes back to at
    /// its controller's cleanup, held for it meanwhile as R64 holds a dying Reborn unit's zone
    /// (`zones::is_reserved` reads both). Absent while no such card is animated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub homes: Option<Vec<HomeZone>>,
    // ---- v0.2.0 game fields, by workstream: play pipeline (E1 announce, E4 last plays, E12) ----
    /// play pipeline B (E12, R452): the casts being driven right now that change how choices are made —
    /// a random cast (every choice its caster makes answered from the rng) or a cast that targets
    /// enemies when it can — innermost last. Present only while such a cast's steps run
    /// (`random_cast::with_cast_mode`), so a state at rest, a paused one included, never carries it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub casts_resolving: Option<Vec<CastMode>>,
    /// B5 E1, R448: the plays whose announce window is open, innermost last (a cast a responder makes
    /// announces inside the window it answers). Present only while one is open (`announce.rs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub announcing: Option<Vec<AnnounceRecord>>,
    /// B5 E4: the last Spell anyone played (Classic #57 Echo), overwritten by the next, never cleared.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub last_spell: Option<PlayRecord>,
    /// R58: the cards a cast-on-draw draw is casting, by the id each was drawn under, whose `drawn` is
    /// held from every dispatch until that cast has resolved — the draw's "complete" point
    /// (`draw_complete.rs`). Present only while one is held.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub held_draws: Option<Vec<String>>,
    // ---- v0.2.0 game fields, by workstream: Core patches and cosmetics (R433) ----
    /// R437: the marks cards carry for an effect aimed at them that is still to come — #50 K-Pop
    /// Fanatic's pending steal on its target — one entry per mark, tied to the delayed effect that
    /// made it (`marks.rs`). `view_for` puts them on the card in both views; the mark goes when its
    /// effect resolves or fizzles, or is dropped because its card left the field (R174), and a
    /// `marked` event says so each way. Absent when no card is marked, so a game without marks hashes
    /// as it did before the field existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub marks: Option<Vec<MarkRecord>>,
    // ---- v0.2.0 game fields, by workstream: cards-plus-c (E30) ----
    /// R417: each seat's last board, a `create_game` input frozen into the match and never written
    /// again (`subsystems::last_boards`). Only a seat with one has a key, and a game with none has no
    /// field, so it hashes as it did before. `view_for` never sends it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub last_boards: Option<PerPlayerOpt<Vec<LastBoardEntry>>>,
    /// C+ #35 Rollback, R419: the field as each of the last BOARD_HISTORY_DEPTH turns began, oldest first
    /// (`subsystems::board_history`). Never in a view (§10.8). Absent until the first turn starts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub board_history: Option<Vec<BoardSnapshot>>,
    // ---- the Glitch Easter egg (issue #170; R673–R679) ----
    /// R673: how many "… in the System" cards either player has played. Absent at 0, so a match without one hashes as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub system_plays: Option<i32>,
    /// R676: the decks and dealt seats `create_game` began with, which a reset deals again. Never in a view.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub opening: Option<OpeningRecord>,
    /// R676: how many times Glitch has reset the match; keys the reset's id numbering. Absent until the first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub resets: Option<i32>,
    /// R676: a reset Glitch owes, done once the action that drew it has settled (`subsystems::glitch`).
    /// Only ever `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub reset_owed: Option<bool>,
    /// R677: how many times Glitch has swapped the seats; odd means each account now holds the other seat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub seat_swaps: Option<i32>,
    /// R678: the two boards of other players' games a Glitch may put on the field, a `create_game` input
    /// frozen like `lastBoards` (R417, R564). Never in a view.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub glitch_boards: Option<PerPlayerOpt<Vec<LastBoardEntry>>>,
    // ---- Meditative MB05 (ME-SECRET, R860–R865) ----
    /// R860: the hidden choices Mind Games kept. D14: absent until the first secret is kept, so a game
    /// that never uses one hashes exactly as before this field existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub secrets: Option<Vec<SecretRecord>>,
    /// R923000: this game is a practice sandbox, whose tools (`ActionBody::Sandbox`) it alone accepts.
    /// A `create_game` input, frozen with the game. D14: absent in every other game, so a game that
    /// is no sandbox hashes exactly as before this field existed. Only ever `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub sandbox: Option<bool>,
    /// R1850003: the permanents held beneath a card until it leaves the field (`effects::hold`), in the
    /// order they were taken. D14: absent until the first is held, so a game that never holds one
    /// hashes exactly as before this field existed. Never in a view: the view sees `held` events.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub held: Option<Vec<HeldCard>>,
    /// R1853000: Stinkyscape's Marketplace, opened for both players by the first Resource or Credits
    /// either gains (`marketplace.rs`). Absent until then, so a game without either hashes as it did
    /// before this field existed (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub marketplace: Option<Marketplace>,
    /// R3548002: every Warhero Token's worth in Credits, game-wide. Absent until the first one is
    /// minted, so a game without one hashes as it did before this field existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub warhero_worth: Option<i32>,
    /// R3554000: the open Black Hole (S+ #77), if any. Absent until one opens (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub black_hole: Option<BlackHole>,
    /// R3554002: the lane the slash voided (S+ #78), if any. Absent until one slashes (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub slashed_lane: Option<i32>,
    /// R5482004: the players a Radiant S+ #78 marked, in the order it marked them: each Spell of theirs
    /// that a slashed board would cast on one half is cast on both, the Left first. Absent until one is
    /// marked (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub both_halves: Option<Vec<PlayerId>>,
    /// R3554007: how many damage chains have been made (S+ #7 Churnwalker), so the next stamps a
    /// fresh id. Absent until the first is made (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub chains_made: Option<u32>,
    /// R3558002: the pairs of cards of each hand that become Radiant when they meet, in the order
    /// they were made. Absent until the first pair, so a game without one hashes as it did before
    /// this field existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub hand_meets: Option<Vec<HandMeet>>,
    /// R3558001: the Radiance each hand card lends its neighbour now, in hand order, so the state
    /// check can take back what no longer sits beside its lender. Absent while nothing is lent, so
    /// a game without a lend hashes as it did before this field existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub radiance_lends: Option<Vec<RadianceLend>>,
    /// R3569000: Tears of the Kwzki Tree resolved: every card is Radiant for the rest of the game, a
    /// card made later at the next settled check. Absent until then (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub radiant_world: Option<bool>,
    /// R1956001: each Created card's generator by instance id: the catalog id of the card whose
    /// script minted it, or that card's own generator when it was Created too
    /// (`generators::record_generator`). Presentation only (CLAUDE.md rule 7): no rule reads it,
    /// `replay::hash_state` leaves it out, and only the card's owner is told it (`CardView.createdBy`).
    /// Empty, and absent from the JSON, until a card's script creates a card.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<IndexMap<String, String>>", optional))]
    pub generators: IndexMap<String, String>,
    /// R4672001: each Created card's maker by instance id: the catalog id of the card whose effect minted
    /// it and the face it ran (`generators::record_maker`), where `generators` keeps the root. The game
    /// record's (§9.11): no rule reads it, `replay::hash_state` leaves it out, no view is told it and the
    /// AI's redaction drops it. Empty, and absent from the JSON, until a card's effect creates a card.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    #[cfg_attr(
        feature = "ts",
        ts(as = "Option<IndexMap<String, crate::wire::MadeBy>>", optional)
    )]
    pub makers: IndexMap<String, crate::wire::MadeBy>,
    /// R3049000: the win-rate snapshot the game was handed (`CreateGameOptions.winRates`), as
    /// `win_rates::kept_for_game` keeps it, which M #50 CN Tech and M+ #2 NA Tech read
    /// (`win_rates::win_rates_of`). A `create_game` input, frozen with the game, so every pick reads
    /// the same table however the live figures move. Absent in a game handed none, which hashes as
    /// it did before this field existed (D14) and reads its shipped catalog's frozen table instead
    /// (R1266000). Never in a view: the figures are public, but no rule shows them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub win_rates: Option<crate::win_rates::WinRateTable>,
    // ---- derived, never sent, stored or hashed ----
    /// R179: the scripts of `transient_defs`' fused definitions, composed once (as a Fuse mints one, and
    /// on entry to `reduce`: `scripts::sync_fused_scripts`) and shared by every state cloned from this
    /// one, so a lookup does not compose them again. Serde skips it and every state compares equal on
    /// it; a state that came through JSON has none, and its lookups compose until its next `reduce`.
    #[serde(skip)]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub fused_scripts: crate::scripts::FusedScripts,
}

/// R676: what a Glitch reset deals again — `create_game`'s decks, dealt seats and deck marks (R2702000).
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
    /// R2702000: the marks the game was made with; absent when it had none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub deck_marks: Option<PerPlayerOpt<Vec<DeckMark>>>,
}

/// R417: one card of a last board — the card and its face, never stats, buffs or damage.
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

/// R417: each seat's last board in seat order, as `create_game` and `replay::fold` take them.
pub type LastBoardInput = (Vec<LastBoardEntry>, Vec<LastBoardEntry>);

/// ME-SECRET, R860: one hidden choice a Mind Games kept (`state.secrets`). The choice reaches only
/// its owner's view until `revealed` is set — by the reward resolving, or by a Fortify Mind judged
/// against it (R864) — and the AI's `redact` drops it while `determinize` samples it (R865).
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

/// R437: one mark on one card, while the delayed effect `delayedId` waits (`marks.rs`).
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

/// R3558002: two cards of one player's hand that become Radiant together the moment they sit side by
/// side ("when they meet"), each by its id, with the price they take then (`cost`, absent keeping
/// theirs).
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

/// R3558001: the Radiance a hand card lends its neighbour while the lender sits beside it — the lent
/// card, and the card lending it — so the state check can take it back when the pair parts.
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

/// R419: one side of the field as a turn began — its zones' cards whole, its Locks, the homes held then.
/// (TS `Pick<PlayerState, "units" | "backrow" | "backrowPiles" | "carried" | "locks"> & { homes? }`.)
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

/// R419: the field at the start of player-turn `turn` (`subsystems::board_history`).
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

/// R227, R419: a card that took a fresh id is still the card the history recorded, so the history follows it.
pub fn rename_in_board_history(state: &mut GameState, from: &str, to: &str) {
    for snapshot in state.board_history.iter_mut().flatten() {
        for player in PLAYER_IDS {
            rename_in_side(&mut snapshot.sides[player], from, to);
        }
    }
    // R227, R3550007: Bogos Binted's Cry keeps its side in memory, so a card set again under a fresh id goes
    // back as itself (Duos seed 1616, #4079). Only a note it renamed is written back.
    for player in PLAYER_IDS {
        for card in side_cards_mut(&mut state.players[player]) {
            rename_in_side_note(card, from, to);
        }
    }
}

/// R3550007: rename_in_board_history on one card's side snapshot note (SIDE_SNAPSHOT_KEY). Only a note it renamed is written back.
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

/// R4265001: the fresh ids `events` gave (R227's `formerId`), followed in the side snapshot notes of
/// `cards`, the copies a Death pass still owes, which no zone holds for `rename_in_board_history` to
/// reach: a Death run again (R823) resets the side its last run left (Duos fuzz seed 476, #4265).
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

/// `rename_in_board_history` on one side: its cards and their homes. Whether it renamed anything.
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

/// R174, R212, R436: what a queued trigger answering an event carries — the cards the event names,
/// and the field's departures when it happened (`triggers::queue_trigger`, `EffectContext.event_stay`),
/// so a card the event names is aimed at the stay it had then, while every other card the trigger
/// reads off the board as it resolves is judged from when its run began. All JSON.
/// (TS `stays.ts`; here because `EffectContext` and paused work carry one.)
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

/// R174: `count` departures so far; `last` maps a card to the departure that was its latest.
/// `uncovered` (R212, §3.2) maps a card that has left the top of a Stack pile — died, bounced,
/// exiled, stolen, fused away — to the note of that removal (`stays::note_uncovered`), so the events
/// reporting its leaving, and every event before them, are not answered by the card it uncovered.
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

/// R212, §3.2: `resumed` is the dormant card that became its pile's top when the card left.
/// `reported`: the loop has dispatched a report of that removal (`stays::note_reported`). `movedOn`: the
/// card that left has moved zones again since (`stays::note_moved`). The note goes once both are true.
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

/// B5 E1, R448: one play or cast between its announce and §10.5 step 4. `faceDown` is a card that
/// will be set face-down (a Trap or Field Trap): while it waits in the resolving zone only `player`
/// reads it (`view_for`). `countered` is set by the Counter that canceled it (`effects::move_::counter_play`).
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

/// R1850003: a permanent held beneath another card (`holder_id`) until that card leaves the field
/// after `holder_mark` (`stays::exit_mark` as it was taken), then summoned for `to`. `card` is the
/// card as it left the field, reset as R78 resets a card that leaves it.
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
    /// R1865000: a hand card set aside beneath its holder (`effects::hold::set_aside_from_hand`), held as
    /// it was in the hand, with no reset, and exiled rather than summoned once the holder leaves the
    /// field. Only ever `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub exile_on_release: Option<bool>,
    /// R5347000: a card only its holder's Death brings back (`effects::hold::summon_held_beneath`, S #135.1
    /// Sack's "Death: Summon the Unit stuffed into this"): a holder gone any other way leaves it exiled.
    /// Only ever `Some(true)`.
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

/// B5 E4: a face-up play's record, with the type it was played as (B2.7). (TS `PlayRecord & { type }`.)
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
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
    /// R1300: the played card was Chinese (T-AI-5's copy is too). Only ever `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub chinese: Option<bool>,
}

/// B5 E4, R451: a player's per-game play record (`PlayerState.gameLog`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct GameLog {
    pub played_by_tag: IndexMap<Tag, i32>,
    /// R4593000 (Infinite Assault #195 Power Law): this player's plays of each single-player set's cards
    /// this game, counted as `played_by_tag` is; written only for such a card, so a game without one
    /// serializes as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub played_by_set: Option<IndexMap<SetName, i32>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub last_face_up_play: Option<FaceUpRecord>,
    /// R982: the element of the player's last face-up play (Meditative #40 Feng Shui), written in
    /// every game since the Meditative set shipped (v0.3.5; before it, only while the set was
    /// previewed, D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub last_element: Option<CardElement>,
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
        recursion: None,
        draws: None,
        hand_cap: None,
        jade: None,
        lost_refresh_through: None,
        mana_crystals: None,
        stolen_mana_crystals: None,
        mana_cap_bonus: None,
        last_float: None,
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
        votes: None,
        fled: None,
        starscape: None,
        anomaly_misses: None,
        evolutions: None,
        hero_burn: None,
        hero_toxic: None,
        woozy: None,
        once_a_game: None,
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
    /// The catalog to deal from. TS registered it for the process; Rust registers nothing here (the
    /// registry is a `OnceLock`, SURFACE §3, and tests use the testkit's override, §8): when given,
    /// `create_game` validates the decks against it instead of the registered catalog.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub catalog: Option<CardDefs>,
    /// R180: per-seat handicaps. An omitted seat, or one equal to HUMAN_HANDICAP, stores nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub handicaps: Option<PerPlayerOpt<Handicap>>,
    /// R433: the seats whose deck their player was dealt rather than built — All Random's (R258),
    /// practice's fresh random deck. Their starting library is written no record of what its owner
    /// was shown (R311), so its cards list as unknown until they leave it (R312). Setup, not an
    /// action: a replay passes the same list (`replay::ReplayInput.dealt`). Omitted, every deck was built.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub dealt: Option<Vec<PlayerId>>,
    /// R417: each seat's last board (C+ #29). Setup, not an action: a replay passes the same boards
    /// (`replay::ReplayInput.lastBoards`). Omitted, both are empty (hotseat, practice, a first game).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub last_boards: Option<LastBoardInput>,
    /// R678: the boards of two other players' games a Glitch may put on the field, one per seat. Setup,
    /// not an action, frozen as `lastBoards` is (R564): a replay passes the same boards
    /// (`replay::ReplayInput.glitchBoards`). Omitted, a Glitch's boards outcome leaves both fields empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub glitch_boards: Option<LastBoardInput>,
    /// R923000: make the game a practice sandbox (`GameState.sandbox`). Setup, not an action: a replay
    /// passes the same flag (`replay::ReplayInput.sandbox`). The server never sets it. Omitted or
    /// false, the game is no sandbox.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub sandbox: Option<bool>,
    /// R2702000: each seat's deck marks, cards of its list dealt Radiant or Buffed at setup. Setup,
    /// not an action: a replay passes the same marks (`replay::ReplayInput.deckMarks`). Omitted,
    /// nothing is marked or stored.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub deck_marks: Option<PerPlayerOpt<Vec<DeckMark>>>,
    /// R3049000: the win-rate snapshot M #50 CN Tech and M+ #2 NA Tech read, the server's cached card
    /// stats as a match starts (`win_rates::win_rates_from_report`). Setup, not an action: the game
    /// keeps what a pick can name (`GameState.winRates`) and a replay passes the same snapshot
    /// (`replay::ReplayInput.winRates`). Omitted (practice, hotseat, the Sandbox, the run, the tools),
    /// the game reads its shipped catalog's frozen table, else none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub win_rates: Option<crate::win_rates::WinRateTable>,
    /// R4595000: per seat, the sets its deck is dealt from, public (the view shows them), so
    /// determinization samples that seat's unseen cards from those sets. Every card of the seat's deck
    /// must be of one of them. Setup, not an action: a replay passes the same sets
    /// (`replay::ReplayInput.deckSets`). Omitted, or a seat's list empty, the seat names none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub deck_sets: Option<PerPlayerOpt<Vec<SetName>>>,
}

/// SURFACE §6.1's name for `CreateGameOptions`.
pub type CreateGameArgs = CreateGameOptions;

/// The five fields of a handicap, in §9.9's order, so every reader walks the same list.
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

/// R180: the handicap a seat plays with. A seat that stores none has this spec's resources.
pub fn handicap_of(side: &PlayerState) -> Handicap {
    side.handicap.unwrap_or(HUMAN_HANDICAP)
}

/// R290: the health a seat's hero starts with — its handicap's `heroHealth`, else §2's HERO_HEALTH.
pub fn starting_hero_health(handicap: Option<&Handicap>) -> i32 {
    handicap.and_then(|h| h.hero_health).unwrap_or(HERO_HEALTH)
}

/// R180: whether a handicap is exactly a human's, which is what `create_game` declines to store. A
/// human's deck is `standard` cards, the game's `standard_deck_size` (R1705003).
fn is_human_handicap(handicap: &Handicap, standard: i32) -> bool {
    let human = Handicap {
        deck_size: standard,
        ..HUMAN_HANDICAP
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

/// R2201000: the least health `player`'s hero can fall to, when its handicap sets a floor.
pub fn hero_floor_of(state: &GameState, player: PlayerId) -> Option<i32> {
    state.players[player].handicap.and_then(|h| h.hero_floor)
}

/// R3582000: whether the turn `side` started last is one on which it takes its start-of-turn draws
/// (R183): every turn unless its handicap's `drawEvery` is above DRAW_EVERY_TURN, else only a turn
/// whose `turns_started` (extra turns included, R845) is a multiple of it.
pub fn takes_turn_draws(side: &PlayerState) -> bool {
    // The floor keeps a state written past `validate_handicap` from dividing by zero.
    let every = handicap_of(side)
        .draw_every
        .unwrap_or(DRAW_EVERY_TURN)
        .max(DRAW_EVERY_TURN);
    side.turns_started % every == 0
}

/// R2201000: whether `player` can lose the game. A seat whose handicap sets a floor cannot: its hero
/// never falls below it, and nothing the other player does ends the game as its loss.
pub fn can_lose(state: &GameState, player: PlayerId) -> bool {
    hero_floor_of(state, player).is_none()
}

/// R2533000: whether `player` plays only the tutorial's cards (its handicap's `tutorialCardsOnly`).
pub fn plays_only_tutorial_cards(state: &GameState, player: PlayerId) -> bool {
    state.players[player]
        .handicap
        .is_some_and(|h| h.tutorial_cards_only == Some(true))
}

/// R2533000: whether `def` is a card the tutorial opponent may play: of TUTORIAL_CARD_SET, its rarity
/// none of TUTORIAL_BARRED_RARITIES, a token's read from its printed rarity.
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

/// R2533000 (replacing R2433000's Core-only bar): whether `player` may not play `card`: the seat plays
/// only the tutorial's cards and this is not one. Asked of a card in its hand or its graveyard,
/// however it got there; a card that reaches the field another way (a summon, a steal) is not played.
pub fn barred_from_play(state: &GameState, player: PlayerId, card: &CardInstance) -> bool {
    plays_only_tutorial_cards(state, player)
        && !crate::catalog::find_def(Some(state), &card.def_id).is_some_and(is_tutorial_card)
}

/// R2201001: whether the game holds Legendary and Mythic cards out of its random pools: either
/// seat's handicap sets `poolHold`.
pub fn holds_pools(state: &GameState) -> bool {
    PLAYER_IDS.into_iter().any(|player| {
        state.players[player]
            .handicap
            .is_some_and(|h| h.pool_hold == Some(true))
    })
}

/// R180, R184: a handicap is five non-negative integers, and its deck size is one a library can
/// hold (R80's LIBRARY_CAP). Refuses naming the seat and the field, as `validate_deck` does. (TS
/// throws; `create_game` panics with the message.)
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
    // R2433001: optional, and when given at least one copy of a card.
    if let Some(copies) = handicap.deck_copies
        && copies < 1
    {
        return Err(EngineError::new(format!(
            "{label}: handicap deckCopies must be a positive integer (R2433001), got {copies}"
        )));
    }
    // R2922000: optional, and when given Armor the hero can hold.
    if let Some(armor) = handicap.hero_armor
        && armor < 0
    {
        return Err(EngineError::new(format!(
            "{label}: handicap heroArmor must be a non-negative integer (R2922000), got {armor}"
        )));
    }
    // R3582000: optional, and when given a count of cards, never a negative one.
    if let Some(fewer) = handicap.fewer_opening_cards
        && fewer < 0
    {
        return Err(EngineError::new(format!(
            "{label}: handicap fewerOpeningCards must be a non-negative integer (R3582000), got {fewer}"
        )));
    }
    // R3582000: optional, and when given a seat that still draws on some of its turns.
    if let Some(every) = handicap.draw_every
        && every < DRAW_EVERY_TURN
    {
        return Err(EngineError::new(format!(
            "{label}: handicap drawEvery must be a positive integer (R3582000), got {every}"
        )));
    }
    // R2201000: optional, and when given a floor the hero starts at or above.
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

/// §2.6 and §9.4 L2, L3, L6: the rules a deck must satisfy before a game exists. `size` is the
/// seat's handicap deck size (R184), DECK_SIZE when it has none, whose message is §2.6's own; any
/// other size is the handicap's, and the message says so. (TS throws; `create_game` panics with the
/// message.)
pub fn validate_deck(deck: &[String], catalog: &CardDefs, label: &str, size: i32) -> Result<(), EngineError> {
    validate_deck_with(deck, catalog, label, size, MAX_COPIES)
}

/// `validate_deck` with the most copies of one id the seat's deck may hold: MAX_COPIES, or its
/// handicap's `deckCopies` (R2433001).
pub fn validate_deck_with(
    deck: &[String],
    catalog: &CardDefs,
    label: &str,
    size: i32,
    copies: i32,
) -> Result<(), EngineError> {
    validate_seat_deck(deck, catalog, label, size, copies, &[])
}

/// `validate_deck_with` for a seat whose setup names the sets its deck is dealt from (R4595000):
/// R4597001, a card of an open single-player set (`SINGLE_PLAYER_SETS`) that `named` holds is in
/// reach of that seat's deck, as an Assault enemy's deck holds the Infinite Assault's cards.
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
        // R1420: nor is a card of a set that has not shipped, unless the testkit previews it, or
        // (R4597001) an open single-player set the seat's deck is dealt from.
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

/// §2.6 L3, R2433001: refuses `def_id` when the deck already holds `copies` of it. With one copy
/// allowed, the message is L3's own.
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

/// R1705003: whether a game is being made now or built again from a record of one already made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetupKind {
    /// `create_game`: a game made now, under today's rules.
    New,
    /// A game already made, built again by a fold, a replay, a summary or a Glitch reset.
    Recorded,
}

/// R1705000, R1705003: the cards a seat with no handicap holds. A new game's is DECK_SIZE. A recorded
/// one made before #1705 raised it dealt EARLIER_DECK_SIZE to such a seat, so a recorded game with a
/// seat holding that many folds under the size it was made under, and stores the handicaps it stored.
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

/// R2702000: each seat's deck marks against its deck list: an index inside it, no index marked
/// twice, no negative Buffs. Checked after the decks, so a bad deck is named first.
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

/// R180, R184: every seat's handicap, then every seat's deck against its handicap's size, or
/// `standard_deck_size` for a seat with none, then each seat's deck marks (R2702000). `create_game`
/// panics with the message; a caller that must not panic checks this first.
pub fn validate_setup(
    options: &CreateGameOptions,
    catalog: &CardDefs,
    kind: SetupKind,
) -> Result<(), EngineError> {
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
        // R2433001: the seat's own limit on copies, MAX_COPIES without one.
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

/// R4595000: a seat's named sets, when it names any, hold every card of its deck. Checked last, so a
/// bad deck or mark is named first.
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

/// R4595000: the sets `player`'s deck is dealt from, when its setup names any.
fn named_deck_sets(options: &CreateGameOptions, player: PlayerId) -> Option<&Vec<SetName>> {
    options
        .deck_sets
        .as_ref()
        .and_then(|sets| sets.get(player))
        .filter(|sets| !sets.is_empty())
}

/// TS's `Pick<GameState, "nextId">`: whatever hands out instance ids. The state does; so does a
/// bare counter (fuse's scratch numbering, `{ nextId: 0 }` in TS).
pub trait NextId {
    fn next_id_mut(&mut self) -> &mut u32;
    /// R3548002, R3538002: a card of this definition was minted. A scratch counter keeps none of it.
    fn minted(&mut self, _def_id: &str) {}
}

impl NextId for GameState {
    fn next_id_mut(&mut self) -> &mut u32 {
        &mut self.next_id
    }

    fn minted(&mut self, def_id: &str) {
        crate::warhero::note_minted(self, def_id);
        // R3538002: a past version's definition rides along in `transient_defs`, so the view ships
        // it (R243). Nothing for any other id.
        if crate::catalog::split_past_id(def_id).is_some()
            && !self.transient_defs.contains_key(def_id)
            && let Some(def) = crate::catalog::find_def(None, def_id)
        {
            self.transient_defs.insert(def_id.to_string(), def.clone());
        }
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
        durability_spent: None,
        temporary: None,
        enchantments: None,
        berserk: None,
        frozen: None,
        slumber: None,
        awakened: None,
        starship: None,
        times_played: None,
        flashback_spent: None,
        chinese: None,
        // R943: every instance minted after the deal is Created; `new_dealt_instance` clears the
        // mark. Written in every game since the Meditative set shipped (v0.3.5; before it, only
        // while the set was previewed, D14).
        created: Some(true),
        set_as: None,
        granted_tags: None,
        grants: None,
        fixed_x: None,
        hidden_nerfs: None,
        shown_to_opponent: None,
        evolved: None,
        enters_evolved: None,
        giga: None,
        woozy: None,
        half: None,
        shared_chain: None,
        split_chain: None,
        started_in: None,
        attack_this_turn: None,
        contained: None,
    };
    *next_id += 1;
    // R3548002: minting a Warhero Token starts its worth at 0, wherever the card is minted; R3538002:
    // a past version's definition rides along.
    state.minted(def_id);
    instance
}

/// MD-B6, R943: the dealt deck cards — `build_game`'s deck loop and a Glitch reset's new deal —
/// are never Created. Every other `new_instance` call mints a Created card.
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

/// A game in phase `setup`: libraries hold the decks in list order, and `setup.rs` (M1-T5)
/// shuffles them with the match rng and deals the opening hands.
///
/// R180: each seat's handicap is validated first, so a bad deck size is named as the handicap's
/// fault; then each deck is checked against its seat's deck size (R184). A handicap is stored on the
/// seat only when it differs from a human's, so a game with none — or with Easy's, which *is* a
/// human's — carries no `handicap` key and hashes and replays exactly as before the field existed.
///
/// R2702000: each seat's deck marks are dealt here, before `begin_game` shuffles.
///
/// Panics with TS's message on a bad handicap, deck or deck mark, as TS threw (SURFACE §6.1 fixes the
/// return type; a caller that must not panic checks `validate_setup` first).
pub fn create_game(options: &CreateGameOptions) -> GameState {
    build_game(options, 1, "", SetupKind::New)
}

/// R1705003: `create_game` for a game already made — a fold, a replay, a summary — which holds a
/// seat with no handicap to the size the game was made under (`standard_deck_size`), so a game dealt
/// EARLIER_DECK_SIZE-card decks before #1705 is built again exactly as it was.
pub fn create_recorded_game(options: &CreateGameOptions) -> GameState {
    build_game(options, 1, "", SetupKind::Recorded)
}

/// R676: the new game a Glitch reset deals — `create_game`'s, with ids numbered on from `next_id` in
/// an order drawn from a stream of this reset's own (R223), so no id the old game showed names a card
/// of the new one. (TS `createGameForReset(options, { nextId, resets })`.)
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
        held: None,
        marketplace: None,
        warhero_worth: None,
        black_hole: None,
        slashed_lane: None,
        both_halves: None,
        chains_made: None,
        hand_meets: None,
        radiance_lends: None,
        radiant_world: None,
        generators: IndexMap::new(),
        makers: IndexMap::new(),
        win_rates: None,
        fused_scripts: crate::scripts::FusedScripts::default(),
    };

    // R223: the numbers each deck's cards take are drawn in an order of the seed's own, so a card's id
    // says nothing about where it stood in the list the deck was handed over in — which the server's
    // store sorts by card id, so an id numbered in list order told the opponent how many of a deck's
    // cards sort before it, hidden ones included (§9.1, R97). The library itself is still the list in
    // order, for §2.1's shuffle, and the stream is not the match's rng, whose draws are untouched.
    let mut numbering = Rng::new(&format!("{}{}{}", options.seed, INSTANCE_ID_STREAM, stream), 0);
    for (seat, player) in PLAYER_IDS.into_iter().enumerate() {
        let deck = deck_of(options, seat);
        let mut library: Vec<CardInstance> = deck
            .iter()
            .map(|def_id| new_dealt_instance(&mut state, def_id, player, Zone::Library { player }))
            .collect();
        let numbers: Vec<String> = library.iter().map(|card| card.id.clone()).collect();
        let ids = numbering.shuffle(&numbers);
        // R433: a dealt deck is not one its player built, so they know none of it yet.
        let built = !options
            .dealt
            .as_ref()
            .is_some_and(|dealt| dealt.contains(&player));
        for (at, card) in library.iter_mut().enumerate() {
            if let Some(id) = ids.get(at) {
                card.id = id.clone();
            }
            // R2702000: a marked card is dealt on its Radiant face, the face its owner is shown (R311).
            if marked_radiant(options.deck_marks.as_ref(), player, at) {
                card.radiant = true;
            }
            // R311: a player's own deck is the first thing they know of their library.
            if built {
                crate::own_library::show_to_owner(card);
            }
        }
        let side = &mut state.players[player];
        side.library = library;
        // R4595000: the sets the seat's deck is dealt from, when its setup names any.
        side.deck_sets = named_deck_sets(options, player).cloned();

        // R180: a copy of the five fields and nothing else, so no stray key reaches the state or its hash.
        // R290: `heroHealth` joins them only when it moves the hero off HERO_HEALTH, so a tier that does
        // not set it stores exactly what it stored before the field existed.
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
                // R2201000, R2201001: each joins only when set, so no other game stores either.
                hero_floor: handicap.hero_floor,
                pool_hold: handicap.pool_hold.filter(|hold| *hold),
                tutorial_cards_only: handicap.tutorial_cards_only.filter(|only| *only),
                deck_copies: handicap.deck_copies.filter(|copies| *copies != MAX_COPIES),
                // R2922000: joins only above 0, so no other game stores it.
                hero_armor: handicap.hero_armor.filter(|armor| *armor > 0),
                // R3582000: each joins only when it changes the seat's draws, so no other game stores
                // either.
                fewer_opening_cards: handicap.fewer_opening_cards.filter(|fewer| *fewer > 0),
                draw_every: handicap.draw_every.filter(|every| *every > DRAW_EVERY_TURN),
            });
            side.hero.health = hero_health;
            // R2922000: the hero's own Armor, as any it gains later.
            side.hero.armor = handicap.hero_armor.unwrap_or(0);
        }
    }
    apply_deck_marks(&mut state, options);

    // R3049000: the rows of the snapshot a pick can name, under the catalog and the hold the game
    // plays under, frozen with the game.
    let kept = options
        .win_rates
        .as_ref()
        .map(|table| crate::catalog::with_pool_hold(&state, || crate::win_rates::kept_for_game(table)));
    state.win_rates = kept;

    // R417, R564: frozen as the match is created, minus every entry this match cannot rebuild.
    state.last_boards =
        crate::subsystems::last_boards::freeze_last_boards(options.last_boards.as_ref(), catalog);
    // R678: the same freeze for the boards a Glitch may lay down.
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
    });

    state
}

/// R2702000: whether `player`'s marks deal the card at `index` of its list on its Radiant face.
fn marked_radiant(marks: Option<&PerPlayerOpt<Vec<DeckMark>>>, player: PlayerId, index: usize) -> bool {
    marks
        .and_then(|marks| marks.get(player))
        .is_some_and(|list| list.iter().any(|mark| mark.index == index && mark.radiant))
}

/// R2702000: the marks the opening record keeps: the options', unless no seat has one.
fn kept_deck_marks(options: &CreateGameOptions) -> Option<PerPlayerOpt<Vec<DeckMark>>> {
    options.deck_marks.clone().filter(|marks| {
        PLAYER_IDS
            .into_iter()
            .any(|player| marks.get(player).is_some_and(|list| !list.is_empty()))
    })
}

/// R2702000: the Buffs each seat's marks owe, once every deck is dealt and before §2.1's shuffle
/// (the library is still the list in order): seat by seat, each mark in the order given, `upgrades`
/// Buffs of its card, each one change drawn from the game's rng as a Buff in play draws it. Setup,
/// not an action: `create_game` reports nothing, so the Buffs' events go nowhere.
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

/// R223: the seed suffix of the stream `create_game` numbers the decks' cards from.
pub const INSTANCE_ID_STREAM: &str = ":instance-ids";

/// R223 mid-game: the order a batch of new cards takes its numbers in, when the batch fills a zone
/// nobody may read — #83 Transmogulate replaces a whole library, top down, and numbered in that walk
/// the new ids were one run in library order, so the first id of the next public card told its owner
/// where every library card they are later shown lies (§9.1, §10.8). The order is drawn from the
/// seed's own stream, keyed by the next id to be handed out so each batch draws its own, and the
/// match's rng is untouched.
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

/// §2.1, §2.2: whether it is `player`'s turn. Setup (`SETUP_TURN`) is no player's turn: `active`
/// names p1 there only as a placeholder until p1 takes the first turn (§2.1 step 5), so a clause a
/// card makes during setup — a cast on the opening deal or a mulligan's replacement draw (R70) — is
/// made on no turn of its controller's (R155, R241).
pub fn is_turn_of(state: &GameState, player: PlayerId) -> bool {
    state.turn != SETUP_TURN && state.active == player
}

/// R68: the two sides in the order simultaneous things happen on them, the active player's first.
pub fn active_first(state: &GameState) -> [PlayerId; 2] {
    if state.active == PlayerId::P1 {
        [PlayerId::P1, PlayerId::P2]
    } else {
        [PlayerId::P2, PlayerId::P1]
    }
}

/// Every place a card can be, in `find_instance`'s order, for one side.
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
        // R98: a card that asks a question mid-resolution is still itself, and §10.5 parks it here
        // between its play and its destination, so a resumed step finds `ctx.self` rather than null.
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

/// Every card instance both sides hold, in `find_instance`'s order: p1's zones, then p2's, each side
/// in `side_cards`'s order.
pub fn every_instance(state: &GameState) -> impl Iterator<Item = &CardInstance> {
    PLAYER_IDS
        .into_iter()
        .flat_map(|player| side_cards(&state.players[player]))
}

pub fn find_instance<'a>(state: &'a GameState, instance_id: &str) -> Option<&'a CardInstance> {
    every_instance(state).find(|card| card.id == instance_id)
}

/// `find_instance`, mutably: TS handed back the live object, which its callers wrote through.
pub fn find_instance_mut<'a>(state: &'a mut GameState, instance_id: &str) -> Option<&'a mut CardInstance> {
    let in_p1 = side_cards(&state.players.p1).any(|card| card.id == instance_id);
    let side = if in_p1 {
        &mut state.players.p1
    } else {
        &mut state.players.p2
    };
    side_cards_mut(side).find(|card| card.id == instance_id)
}

/// R1845000: no seat reads a hidden Nerf, the card's own owner included, so a copy of the state made
/// for a seat holds none: on any card of either side, beneath a card that holds it (R1850003), nor in
/// Rollback's snapshots (R419). The AI's `redact` (R185) and the dry run's `concealed_copy` (R222) both
/// end with it.
pub fn forget_hidden_nerfs(state: &mut GameState) {
    for player in PLAYER_IDS {
        for card in side_cards_mut(&mut state.players[player]) {
            card.hidden_nerfs = None;
        }
    }
    for held in state.held.iter_mut().flatten() {
        held.card.hidden_nerfs = None;
    }
    // R2396000: nor a gone killer's snapshot, waiting for its kill's dispatch.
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
