//! The action union (SPEC §10.2); the reducer dedupes each by its nonce (SURFACE §6.4).

use serde::{Deserialize, Serialize};

use crate::wire::catalog_types::{PlayerId, Row};
use crate::wire::craft::CraftRecipe;
use crate::wire::emotes::EmoteId;
use crate::wire::string_union;

/// R10742011: how a card enters a zone something acts in: atop it, or beside it, on that side, as a Two-Man pair.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub enum PlaceAt {
    Stack,
    Left,
    Right,
}

/// Where a permanent is played (§3.2: the player's pick).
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
    /// R5238002: absent the player's own; another only for a card playable on either side.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub player: Option<PlayerId>,
    /// R10742011: listed where the card may enter more than one way; absent, a Two-Man side before a Stack.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub place: Option<PlaceAt>,
}

/// One selection in a play (R81).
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
    /// ME-CRAFT (Meditative #17, R880): answers a `craft` prompt.
    Craft {
        recipe: CraftRecipe,
    },
    None,
}

/// B5 E11, E19: Plague Counters paying part of a graveyard play (Classic #74): `tokens` off `from`, each
/// paying (1).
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

/// R783004, R1040, R1044: how a face-down Trap play reveals; `cloaked` only by its controller's Reveal
/// (R783006). ME-ALTPLAY's three timings, offered nowhere, stay so old records read. `replaced` (R10232002) is no
/// timing: the play becomes the card an optional `replacesPlays` aura gives.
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
    Replaced,
}

/// R923001: where `SandboxOp::Spawn` puts its card.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(tag = "zone", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum SpawnZone {
    /// Into the hand (§2.4: a full hand burns it).
    Hand,
    /// As a summon puts it (a Trap face-down).
    Field { row: Row, lane: i32 },
    /// Into the graveyard.
    Graveyard,
    /// On top of the library.
    LibraryTop,
}

/// R923000: a practice-sandbox tool, only in a sandbox game (`CreateGameOptions.sandbox`); never offered by
/// `legalActions`, refused by the server's match actor.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum SandboxOp {
    /// R923001: a fresh `def_id` card where `to` says: no Cry, no play counted, no cost.
    Spawn {
        player: PlayerId,
        def_id: String,
        /// Only `Some(true)`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        radiant: Option<bool>,
        to: SpawnZone,
    },
    /// R923002: health (1 to `SANDBOX_HERO_HEALTH_MAX`) and Armor (0 to `SANDBOX_ARMOR_MAX`); absent stays.
    SetHero {
        player: PlayerId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        health: Option<i32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        armor: Option<i32>,
    },
    /// R923002: mana (0 to `SANDBOX_MANA_MAX`); absent stays.
    SetMana {
        player: PlayerId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        current: Option<i32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        max: Option<i32>,
    },
    /// R923002: §2.4 draws (1 to `SANDBOX_DRAW_MAX`).
    Draw { player: PlayerId, count: i32 },
    /// R923003: destroy as an effect does (its Death runs).
    Destroy { instance_id: String },
    /// R923003: exile a card from anywhere, its Death not run.
    Remove { instance_id: String },
}

impl RevealAt {
    /// In turn order; `Cloaked` and `Replaced` are none.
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
        /// R1086: play this Equip card onto one's own Unit (ME-EQUIP); old logs' `magnetic` (R781000).
        #[serde(default, alias = "magnetic", skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        equip: Option<bool>,
        /// Units paying a Tribute cost (§6.3).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        tributes: Option<Vec<String>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        targets: Option<Vec<Selection>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        modes: Option<Vec<String>>,
        /// B5 E11, E19 (Classic #74).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        plague: Option<PlagueSpend>,
        /// R783004, R1040, R1044: play face-down as a Trap (Cloaked); absent, as printed.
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
    /// B3.2, R384: a card's Activate ability (`ability` names one of several); targets and modes travel as a
    /// play's (R81), `tributes` pays its Tribute cost.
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
    /// R43, R384: Heroic Power's activation, kept so old logs replay.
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
    /// MD-D29, R1127: legal only while a card hears it (`query::emotes_heard`).
    Emote {
        emote: EmoteId,
    },
    Concede,
    EndTurn,
    /// R1838000: shuffle a Tradable card from hand into the deck and draw, at `TRADE_COST`, within the turn's
    /// Trades.
    Trade {
        instance_id: String,
    },
    /// R7760020: a hand card with Disenchant goes to the sender's graveyard for its effect, free, in their
    /// main phase.
    Disenchant {
        instance_id: String,
    },
    /// R1853003: buy Marketplace lot `offer` (R2250002) for Credits, no mana, in the main phase. R10343019:
    /// `radiant`, in Radiant mode: a contract at its Radiant price, Radiant.
    MarketBuy {
        offer: i32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
        radiant: Option<bool>,
    },
    /// R1853003, R4410000: refused (`marketplace::NOTHING_SELLS`); kept so older clients' and logs' actions
    /// read.
    MarketSell {
        instance_id: String,
    },
    /// Jlore Jlards (§19.3): buy a copy from shop pile `pile`, in the sender's main phase.
    Buy {
        pile: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        radiant: Option<bool>,
    },
    /// R345: sets R82's automatic turn end, from either seat at any moment, never offered by `legalActions`.
    SetAutoEndTurn {
        enabled: bool,
    },
    /// R923000: a sandbox tool, either seat, either turn.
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
        Disenchant = "disenchant",
        MarketBuy = "marketBuy",
        MarketSell = "marketSell",
        Buy = "buy",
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
            ActionBody::Disenchant { .. } => ActionType::Disenchant,
            ActionBody::MarketBuy { .. } => ActionType::MarketBuy,
            ActionBody::MarketSell { .. } => ActionType::MarketSell,
            ActionBody::Buy { .. } => ActionType::Buy,
            ActionBody::SetAutoEndTurn { .. } => ActionType::SetAutoEndTurn,
            ActionBody::Sandbox { .. } => ActionType::Sandbox,
            ActionBody::Timeout => ActionType::Timeout,
            ActionBody::DisconnectExpired { .. } => ActionType::DisconnectExpired,
            ActionBody::CeilingReached => ActionType::CeilingReached,
        }
    }
}

/// Flattened, as TS writes it.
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
    /// R9991001: the judge's decisions as this was applied, in the order asked; written by the host that
    /// applied it, never a client.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(optional, as = "Option<Vec<JudgeVerdict>>"))]
    pub judged: Vec<JudgeVerdict>,
}

/// R9991001: one decision of §10.7's judge.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum JudgeVerdict {
    /// Cards ranked, by definition id, best first.
    Cards { ids: Vec<String> },
    /// Whether the play was optimal (Meditative #71, R1125).
    Optimal { optimal: bool },
    /// The hand cards a Scout revealed (R7774010).
    Scouted { ids: Vec<String> },
    /// The autopilot's next action (R1183003).
    Piloted { body: Option<Box<ActionBody>> },
    /// Which offered attack a forced attack took (R7780002), by its place.
    Attack { at: Option<usize> },
}

impl Action {
    pub fn new(body: ActionBody, player_id: PlayerId, nonce: impl Into<String>) -> Action {
        Action {
            body,
            player_id,
            nonce: nonce.into(),
            judged: Vec::new(),
        }
    }

    /// `action.type`.
    pub fn action_type(&self) -> ActionType {
        self.body.action_type()
    }
}

/// An action without its nonce.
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
            judged: Vec::new(),
        }
    }
}

/// Actions the non-active player may take (BUILD M1-T3).
pub const NON_ACTIVE_ACTION_TYPES: &[ActionType] = &[
    ActionType::Answer,
    ActionType::Concede,
    ActionType::AnswerDraw,
    // MD-D29, R1127: while a card hears emotes.
    ActionType::Emote,
    ActionType::SetAutoEndTurn,
    // R923000: on either turn.
    ActionType::Sandbox,
    ActionType::DisconnectExpired,
    ActionType::Timeout,
    ActionType::CeilingReached,
];

/// Actions sendable while a prompt is open (BUILD M1-T3).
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
                    place: None,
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
        // MD-D29, R1127: the wire form is `{"type":"emote","emote":…}`.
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
