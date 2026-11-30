//! The action union (SPEC §10.2). Every action carries playerId and a client nonce, deduped by the reducer
//! (SURFACE §6.4).

use serde::{Deserialize, Serialize};

use crate::wire::catalog_types::{PlayerId, Row};
use crate::wire::craft::CraftRecipe;
use crate::wire::emotes::EmoteId;
use crate::wire::string_union;

/// Where a permanent is being played (§3.2: the player picks the zone).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct ZoneChoice {
    pub row: Row,
    pub lane: i32,
    /// R5238002: whose side the zone is on; absent is the player's own. Another side only for a card that
    /// plays on either side.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub player: Option<PlayerId>,
}

/// One selection inside a play: an instance, a hero, or a zone (R81).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(tag = "pick", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Selection {
    Instance {
        instance_id: String,
    },
    Hero {
        player: PlayerId,
    },
    Zone {
        player: PlayerId,
        row: Row,
        lane: i32,
    },
    Mode {
        option: String,
    },
    /// ME-CRAFT (Meditative #17, R880): the recipe a `craft` prompt's answer carries.
    Craft {
        recipe: CraftRecipe,
    },
    None,
}

/// B5 E11, E19: Plague Counters paying part of a play from the graveyard (Classic #74): `from` is the card
/// they come off, `tokens` how many, each paying (1).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct PlagueSpend {
    pub from: String,
    pub tokens: i32,
}

/// R783004, R1040, R1044: how a card played face-down as a Trap reveals. `cloaked` has no timing and
/// reveals only when its controller activates its Reveal (R783006). The three timings were ME-ALTPLAY's,
/// offered nowhere since v0.3.7 and kept so old records read.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub enum RevealAt {
    EndOfThisTurn,
    StartOfNextTurn,
    EndOfNextTurn,
    Cloaked,
}

/// R923001: where the practice sandbox puts a card it spawns (`SandboxOp::Spawn`).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(tag = "zone", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum SpawnZone {
    /// Into the hand, as a card added to it (§2.4: a full hand burns it).
    Hand,
    /// Onto the field in that lane: the unit row for a Unit, the backrow for a Trap or Field card (a Trap
    /// face-down), as a summon puts it. The zone must be open.
    Field { row: Row, lane: i32 },
    /// Into the graveyard.
    Graveyard,
    /// On top of the library, the next card drawn.
    LibraryTop,
}

/// R923000: one practice-sandbox tool (#923). Legal only in a sandbox game (`CreateGameOptions.sandbox`),
/// never offered by `legalActions`, refused by the server's match actor.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum SandboxOp {
    /// R923001: a fresh card of `def_id`, base or Radiant, for `player`, placed where `to` says: no Cry, no
    /// play counted, no cost paid.
    Spawn {
        player: PlayerId,
        def_id: String,
        /// The Radiant form. Only ever `Some(true)`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        radiant: Option<bool>,
        to: SpawnZone,
    },
    /// R923002: a hero's health (1 to `SANDBOX_HERO_HEALTH_MAX`) and Armor (0 to `SANDBOX_ARMOR_MAX`); absent
    /// stays as is.
    SetHero {
        player: PlayerId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        health: Option<i32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        armor: Option<i32>,
    },
    /// R923002: a player's current and maximum mana (0 to `SANDBOX_MANA_MAX`); an absent one stays.
    SetMana {
        player: PlayerId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        current: Option<i32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        max: Option<i32>,
    },
    /// R923002: `count` draws for `player` (1 to `SANDBOX_DRAW_MAX`), each one a draw by §2.4.
    Draw { player: PlayerId, count: i32 },
    /// R923003: destroy a card on the field, as a destroy effect does (its Death runs).
    Destroy { instance_id: String },
    /// R923003: take a card out of play: it is exiled from wherever it is, its Death not run.
    Remove { instance_id: String },
}

impl RevealAt {
    /// Every timing, in turn order (none offered since v0.3.7); `Cloaked` is not one.
    pub const ALL: [RevealAt; 3] = [
        RevealAt::EndOfThisTurn,
        RevealAt::StartOfNextTurn,
        RevealAt::EndOfNextTurn,
    ];
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum ActionBody {
    Mulligan {
        keep: Vec<String>,
    },
    Play {
        instance_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        zone: Option<ZoneChoice>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        x: Option<i32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        embiggen: Option<bool>,
        /// R1086: play this Equip card onto one of its controller's Units (ME-EQUIP). Old logs spell it
        /// `magnetic`
        /// (R781000).
        #[serde(default, alias = "magnetic", skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        equip: Option<bool>,
        /// Units sacrificed to pay a Tribute cost (§6.3).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        tributes: Option<Vec<String>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        targets: Option<Vec<Selection>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        modes: Option<Vec<String>>,
        /// B5 E11, E19: Plague Counters paying part of a play from the graveyard (Classic #74): `from` is the
        /// card
        /// they come off, `tokens` how many.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        plague: Option<PlagueSpend>,
        /// R783004, R1040, R1044: play the card face-down into the backrow as a Trap by its Cloaked. Absent,
        /// it is
        /// played as printed.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        face_down: Option<RevealAt>,
    },
    Attack {
        attacker_id: String,
        target_id: String,
    },
    SwitchPosition {
        instance_id: String,
    },
    /// B3.2, R384: use a card's Activate ability. `ability` names it when the card has several; targets and
    /// modes travel as a play's do (R81), `tributes` pays its Tribute cost.
    Activate {
        instance_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        ability: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        targets: Option<Vec<Selection>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        modes: Option<Vec<String>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        tributes: Option<Vec<String>>,
    },
    /// R43, R384: Heroic Power's activation, an alias of `activate` so old logs replay.
    ActivatePower {
        instance_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        targets: Option<Vec<Selection>>,
    },
    Answer {
        choice_id: String,
        selection: Vec<Selection>,
    },
    OfferDraw,
    AnswerDraw {
        accept: bool,
    },
    /// MD-D29, R1127: an emote as a move, legal only while a card hears it (`query::emotes_heard`).
    Emote {
        emote: EmoteId,
    },
    Concede,
    EndTurn,
    /// R1838000: Trade a Tradable card from the sender's hand into their deck at a random position and draw
    /// one, at `TRADE_COST`, within their Trades this turn.
    Trade {
        instance_id: String,
    },
    /// R1853003: buy the Marketplace lot at index `offer` of those offered to the sender (R2250002), for
    /// Credits and no mana, in their own main phase.
    MarketBuy {
        offer: i32,
    },
    /// R1853003, R4410000: refused (`marketplace::NOTHING_SELLS`); kept so an older client's or log's action
    /// reads.
    MarketSell {
        instance_id: String,
    },
    /// R345: the sender's preference for R82's automatic turn end. A setting, not a move: accepted from
    /// either
    /// seat at any moment, never offered by `legalActions`.
    SetAutoEndTurn {
        enabled: bool,
    },
    /// R923000: a practice-sandbox tool, from either seat on either turn, in a sandbox game only.
    Sandbox {
        op: SandboxOp,
    },
    // Server-only (R79): never sent by a client.
    Timeout,
    DisconnectExpired {
        player: PlayerId,
    },
    CeilingReached,
}

string_union! {
    /// `ActionBody["type"]`.
    pub enum ActionType {
        Mulligan = "mulligan",
        Play = "play",
        Attack = "attack",
        SwitchPosition = "switchPosition",
        Activate = "activate",
        ActivatePower = "activatePower",
        Answer = "answer",
        OfferDraw = "offerDraw",
        AnswerDraw = "answerDraw",
        Emote = "emote",
        Concede = "concede",
        EndTurn = "endTurn",
        Trade = "trade",
        MarketBuy = "marketBuy",
        MarketSell = "marketSell",
        SetAutoEndTurn = "setAutoEndTurn",
        Sandbox = "sandbox",
        Timeout = "timeout",
        DisconnectExpired = "disconnectExpired",
        CeilingReached = "ceilingReached",
    }
}

impl ActionBody {
    /// `action.type`.
    pub fn action_type(&self) -> ActionType {
        match self {
            ActionBody::Mulligan { .. } => ActionType::Mulligan,
            ActionBody::Play { .. } => ActionType::Play,
            ActionBody::Attack { .. } => ActionType::Attack,
            ActionBody::SwitchPosition { .. } => ActionType::SwitchPosition,
            ActionBody::Activate { .. } => ActionType::Activate,
            ActionBody::ActivatePower { .. } => ActionType::ActivatePower,
            ActionBody::Answer { .. } => ActionType::Answer,
            ActionBody::OfferDraw => ActionType::OfferDraw,
            ActionBody::AnswerDraw { .. } => ActionType::AnswerDraw,
            ActionBody::Emote { .. } => ActionType::Emote,
            ActionBody::Concede => ActionType::Concede,
            ActionBody::EndTurn => ActionType::EndTurn,
            ActionBody::Trade { .. } => ActionType::Trade,
            ActionBody::MarketBuy { .. } => ActionType::MarketBuy,
            ActionBody::MarketSell { .. } => ActionType::MarketSell,
            ActionBody::SetAutoEndTurn { .. } => ActionType::SetAutoEndTurn,
            ActionBody::Sandbox { .. } => ActionType::Sandbox,
            ActionBody::Timeout => ActionType::Timeout,
            ActionBody::DisconnectExpired { .. } => ActionType::DisconnectExpired,
            ActionBody::CeilingReached => ActionType::CeilingReached,
        }
    }
}

/// `ActionBody & { playerId: PlayerId; nonce: string }`, flattened as TS writes it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct Action {
    #[serde(flatten)]
    pub body: ActionBody,
    pub player_id: PlayerId,
    pub nonce: String,
}

impl Action {
    pub fn new(body: ActionBody, player_id: PlayerId, nonce: impl Into<String>) -> Action {
        Action {
            body,
            player_id,
            nonce: nonce.into(),
        }
    }

    /// `action.type`.
    pub fn action_type(&self) -> ActionType {
        self.body.action_type()
    }
}

/// An action without its nonce (`ActionBody & { playerId }`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct ActionInput {
    #[serde(flatten)]
    pub body: ActionBody,
    pub player_id: PlayerId,
}

impl ActionInput {
    /// The action with its nonce.
    pub fn with_nonce(self, nonce: impl Into<String>) -> Action {
        Action {
            body: self.body,
            player_id: self.player_id,
            nonce: nonce.into(),
        }
    }
}

/// Actions the non-active player may take (BUILD M1-T3).
pub const NON_ACTIVE_ACTION_TYPES: &[ActionType] = &[
    ActionType::Answer,
    ActionType::Concede,
    ActionType::AnswerDraw,
    // MD-D29, R1127: either seat may emote while a card hears it.
    ActionType::Emote,
    ActionType::SetAutoEndTurn,
    // R923000: the sandbox's tools arrange the board on either turn.
    ActionType::Sandbox,
    ActionType::DisconnectExpired,
    ActionType::Timeout,
    ActionType::CeilingReached,
];

/// The actions that may be sent while a prompt is open (BUILD M1-T3).
pub const PROMPT_OPEN_ACTION_TYPES: &[ActionType] = &[
    ActionType::Answer,
    ActionType::Mulligan,
    ActionType::Concede,
    ActionType::SetAutoEndTurn,
    ActionType::Timeout,
    ActionType::DisconnectExpired,
    ActionType::CeilingReached,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actions_serialize_as_ts_writes_them() {
        let action = Action::new(
            ActionBody::Play {
                instance_id: "c12".into(),
                zone: Some(ZoneChoice {
                    row: Row::Units,
                    lane: 2,
                    player: None,
                }),
                x: None,
                embiggen: None,
                equip: None,
                tributes: None,
                targets: Some(vec![Selection::Hero { player: PlayerId::P2 }, Selection::None]),
                modes: None,
                plague: None,
                face_down: None,
            },
            PlayerId::P1,
            "n1",
        );
        let json = serde_json::to_value(&action).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "type": "play", "instanceId": "c12", "zone": { "row": "units", "lane": 2 },
                "targets": [{ "pick": "hero", "player": "p2" }, { "pick": "none" }],
                "playerId": "p1", "nonce": "n1"
            })
        );
        assert_eq!(serde_json::from_value::<Action>(json).unwrap(), action);
        let end: Action = serde_json::from_str(r#"{"type":"endTurn","playerId":"p2","nonce":"x"}"#).unwrap();
        assert_eq!(end.action_type(), ActionType::EndTurn);
        // MD-D29, R1127: the emote action rides the wire as `{"type":"emote","emote":…}`.
        let emote: Action =
            serde_json::from_str(r#"{"type":"emote","emote":"greetings","playerId":"p1","nonce":"e"}"#)
                .unwrap();
        assert_eq!(emote.action_type(), ActionType::Emote);
        assert_eq!(
            serde_json::to_value(&emote).unwrap(),
            serde_json::json!({"type":"emote","emote":"greetings","playerId":"p1","nonce":"e"})
        );
    }
}
