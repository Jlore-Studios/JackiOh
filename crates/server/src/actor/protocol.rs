//! The WebSocket protocol (BUILD M6-T4, SPEC §9.1, §9.3, §10.8): hello, view, action, ack, error, prompt,
//! clock.
//!  - §9.1: client sends intent, never state; `view` carries `PlayerView` and legal actions.
//!  - §9.3: actions carry a client nonce, deduped server-side; `error` relays the reducer's reason verbatim.
//!  - §9.5: `clock` carries `MatchClocks` and the server's `now`.
//!  - §10.6, §10.8: `prompt` is split on `forYou`; the opponent only sees that a prompt is open.
//!
//! Security asymmetry: a client `action` frame has `playerId` discarded; the actor stamps the seat.
//! SURFACE §11.3: the action nonce is read only inside `action`; `joinRoom` is answered `malformed`.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use jackioh_engine::{
    ActionBody, ActionType, Aim, CombatForecast, EmoteId, Format, FormatPick, PerPlayer, PlagueSpend,
    PlayerId, PlayerView, PortraitId, PromptKind, RevealAt, Selection, ZoneChoice, is_emote_id, is_player_id,
    is_row, parse_aim,
};
use jackioh_shared::host::ActionAnswer;

use crate::db::store::{MatchClocks, Pilot};
use crate::economy::rewards::GameEconomy;
use crate::economy::store::CardPicks;
use crate::loadout::{CardStamp, Loadout, SeatCards, SeatLoadout};

// ---- Client -> server ----

/// The first frame on a socket. Authentication happens at the upgrade (`ws_server.rs`), so `hello` means
/// "push me a fresh full view" (§9.5: "Reconnect gets a fresh full view, never a log replay"); its fields
/// are ignored, so a token here can never re-seat a socket.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct HelloMessage {
    pub token: Option<String>,
    pub match_id: Option<String>,
    pub room_code: Option<String>,
}

/// An action the client wants applied. `playerId` never survives parsing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionMessage {
    pub nonce: String,
    pub body: ActionBody,
}

/// R643: cosmetic emote, outside `ActionBody` (no reduce, log, hash, nonce or ack). Unpooled ids are
/// malformed; undealt or rate-limited emotes drop silently (R1342).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EmoteMessage {
    pub emote: EmoteId,
}

/// R738: what the sender aims at for the opponent's board; `None` when aim ends. Cosmetic: never reaches
/// `reduce` or the log, no nonce. Ends are public handles only (`jackioh_engine::wire::aim`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AimMessage {
    pub aim: Option<Aim>,
}

/// R2739001: the option of the sender's own card picker under its pointer, by place in the prompt's
/// options; `None` when it leaves. Cosmetic like R738: whether the opponent sees it is the actor's call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChoiceHoverMessage {
    pub index: Option<i32>,
}

/// Messages accepted from a client (SURFACE §11.3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClientMessage {
    Hello(HelloMessage),
    Action(ActionMessage),
    Emote(EmoteMessage),
    Aim(AimMessage),
    ChoiceHover(ChoiceHoverMessage),
}

/// What `parse_client_message` answers on failure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MalformedMessage {
    pub reason: String,
}

/// R79: `timeout`, `disconnectExpired` and `ceilingReached` are server-only: one from a socket could end the
/// opponent's turn or the match. MD-D29, R1127: `emote` is server-minted after R643's rate gate.
pub const SERVER_ONLY_ACTION_TYPES: &[ActionType] = &[
    ActionType::Timeout,
    ActionType::DisconnectExpired,
    ActionType::CeilingReached,
    ActionType::Emote,
];

/// R923000: the practice sandbox's tools; a socket that sends one is answered `malformed`.
pub const PRACTICE_ONLY_ACTION_TYPES: &[ActionType] = &[ActionType::Sandbox];

/// Actions a socket may carry (§10.2 union). R384's `activate` covers Activate abilities and Heroic Powers
/// (R752); without it all are refused online (#491).
pub const CLIENT_ACTION_TYPES: &[ActionType] = &[
    ActionType::Mulligan,
    ActionType::Play,
    ActionType::Attack,
    ActionType::SwitchPosition,
    ActionType::Activate,
    ActionType::ActivatePower,
    ActionType::Answer,
    ActionType::OfferDraw,
    ActionType::AnswerDraw,
    ActionType::Concede,
    ActionType::EndTurn,
    // R1838000: a Trade of a Tradable card.
    ActionType::Trade,
    // R7760020: a Disenchant of a hand card with Disenchant.
    ActionType::Disenchant,
    // R1853003: Marketplace buy or sale.
    ActionType::MarketBuy,
    ActionType::MarketSell,
    // Jlore Jlards (§19.3): a purchase from the shop.
    ActionType::Buy,
    ActionType::SetAutoEndTurn,
];

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum SocketErrorCode {
    Malformed,
    IllegalAction,
    /// A server-only action type, or an action for a seat this socket does not hold.
    Forbidden,
    /// §9.8: the per-match action rate limit.
    RateLimited,
    MatchOver,
    Internal,
}

/// Every frame the server sends, tagged on `type` (BUILD §1).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum ServerMessage {
    /// §10.8 `PlayerView` plus the viewer's own `legalActions` (BUILD M5-T2, §10.2); never the opponent's,
    /// which would name its hand (§9.1). `jlore_capped` (R1483000) and `economy` (#1657) are only the
    /// receiving seat's, never a watcher's or a bot's. R3477000: `forecast` likewise; a watcher's has none.
    View {
        view: Box<PlayerView>,
        legal: Vec<ActionBody>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        forecast: Option<CombatForecast>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        jlore_capped: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        economy: Option<GameEconomy>,
    },
    /// §9.3: the nonce accepted and the append-only log seq it was written at.
    Ack { nonce: String, seq: i64 },
    /// `nonce` is present exactly when the failure belongs to an action the client sent.
    Error {
        code: SocketErrorCode,
        message: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        nonce: Option<String>,
    },
    /// §10.6: opponent only learns a prompt exists. `deadline` is prompt clock (R79).
    /// `choice_id` and `kind` are only present when `for_you: true`.
    Prompt {
        for_you: bool,
        pending_for: PlayerId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        choice_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kind: Option<PromptKind>,
        deadline: Option<i64>,
    },
    /// §9.5: the deadlines both clients render. `now` is the server's clock at send time, so the client
    /// counts `deadline - now` on its own monotonic clock, never trusting its wall clock.
    Clock { now: i64, clocks: MatchClocks },
    /// R642: both seats' hero portraits, with the account's emote hand. R6370000: and the format the match
    /// was dealt in, `"all"` or a format's id (never `"random"`), public to both seats and never in
    /// `PlayerView`. R10040000: a watcher's greeting carries it too, its `emotes` empty.
    Portraits {
        p1: PortraitId,
        p2: PortraitId,
        emotes: Vec<EmoteId>,
        #[serde(default)]
        format: FormatPick,
        /// R7859002: the seats a bot token drives; left out when none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        automated: Option<PerPlayer<bool>>,
    },
    /// R643: an opponent's emote, relayed; the sender sees its own locally and gets nothing back.
    Emote { from: PlayerId, emote: EmoteId },
    /// R738: the opponent's aim, relayed — never to the sender, never part of `PlayerView`, and only
    /// once the actor has checked that every end names something the receiver may see.
    Aim { from: PlayerId, aim: Option<Aim> },
    /// R2739001: the option the opponent's open card picker hovers, relayed never to the sender, only while
    /// the receiver's view shows that picker's count (R2739000) and `index` is under it; `null` when it ends.
    ChoiceHover { from: PlayerId, index: Option<i32> },
    /// R1834002, R1834003: both seats' loadouts as frozen, naming no card (R1953001 defaults); sent before
    /// the view on join and reconnect, and to watchers. Never in `PlayerView` (CLAUDE.md rule 7). Each half
    /// is boxed (R3335000) so this frame does not size every other.
    Loadouts {
        p1: Box<SeatLoadout>,
        p2: Box<SeatLoadout>,
        /// R7859002: as `portraits` carries it; the frame a watcher's greeting gets.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        automated: Option<PerPlayer<bool>>,
    },
    /// R1834003: card picks for `seat`'s deck, each sent after the first view showing it, not again until a
    /// hello or attach (`loadout::cards_due`); an unshown card never travels (§10.8). R3013002: with the
    /// stamps of those cards that wear one.
    CardLoadouts {
        seat: PlayerId,
        cards: Vec<CardPicks>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        stamps: Vec<CardStamp>,
    },
    /// R2990001: a watcher's own emote hand, dealt from the match seed and the watcher's account
    /// (`social::watch::deal_spectator_emote_hand`); sent to that watcher alone.
    SpectatorHand { emotes: Vec<EmoteId> },
    /// R2990000: a watcher's emote, relayed live to both seats and every other watcher. `watcher` is the
    /// username friend lists show (R1436), never an id.
    SpectatorEmote { watcher: String, emote: EmoteId },
    /// R7859000, R7859001: a bot token's socket's own legal actions.
    Legal { actions: Vec<ActionBody> },
}

// ---- Builders ----

/// `legal` must be `legal_actions(state, view.viewer)`; the actor is the only caller (`push_view`).
/// `forecast` is `combat_forecast(state, view.viewer)`, `None` for a watcher (R3477000),
/// `jlore_capped` the viewer's own account's flag, false for a watcher (R1483000), and
/// `economy` what the result paid the viewer's own account, `None` for a watcher (#1657).
pub fn view_message(
    view: PlayerView,
    legal: &[ActionBody],
    forecast: Option<CombatForecast>,
    jlore_capped: bool,
    economy: Option<GameEconomy>,
) -> ServerMessage {
    ServerMessage::View {
        view: Box::new(view),
        legal: legal.to_vec(),
        forecast,
        jlore_capped,
        economy,
    }
}

pub fn ack_message(nonce: &str, seq: i64) -> ServerMessage {
    ServerMessage::Ack {
        nonce: nonce.to_string(),
        seq,
    }
}

pub fn error_message(code: SocketErrorCode, message: &str, nonce: Option<&str>) -> ServerMessage {
    ServerMessage::Error {
        code,
        message: message.to_string(),
        nonce: nonce.map(str::to_string),
    }
}

pub fn clock_message(now: i64, clocks: MatchClocks) -> ServerMessage {
    ServerMessage::Clock { now, clocks }
}

pub fn portraits_message(
    p1: PortraitId,
    p2: PortraitId,
    emotes: &[EmoteId],
    format: Option<Format>,
    automated: PerPlayer<bool>,
) -> ServerMessage {
    ServerMessage::Portraits {
        p1,
        p2,
        emotes: emotes.to_vec(),
        format: format.map_or(FormatPick::All, FormatPick::Format),
        automated: automated_mark(automated),
    }
}

/// R7859002: the seats a bot token drives, by engine seat, as the frozen loadouts say.
pub fn automated_of(loadouts: &(Loadout, Loadout)) -> PerPlayer<bool> {
    PerPlayer::new(loadouts.0.automated, loadouts.1.automated)
}

/// R8803000: who chose each seat's moves, by the seat its account began in: `ai` where a ladder bot sits
/// (`ladder_bots`) or a bot token drives (the frozen loadout's `automated`), else `human`. A match from
/// before loadouts were frozen (R1834002) has no token's seat.
pub fn pilots_of(ladder_bots: PerPlayer<bool>, loadouts: Option<&(Loadout, Loadout)>) -> PerPlayer<Pilot> {
    let automated = loadouts.map_or(PerPlayer::new(false, false), automated_of);
    ladder_bots.map(|seat, ladder_bot| {
        if *ladder_bot || automated[seat] {
            Pilot::Ai
        } else {
            Pilot::Human
        }
    })
}

/// R7859002: the mark a frame carries, none when no seat is token-driven.
pub fn automated_mark(automated: PerPlayer<bool>) -> Option<PerPlayer<bool>> {
    (automated.p1 || automated.p2).then_some(automated)
}

pub fn loadouts_message(loadouts: &(Loadout, Loadout)) -> ServerMessage {
    ServerMessage::Loadouts {
        p1: Box::new(loadouts.0.seat.clone()),
        p2: Box::new(loadouts.1.seat.clone()),
        automated: automated_mark(automated_of(loadouts)),
    }
}

pub fn legal_message(actions: Vec<ActionBody>) -> ServerMessage {
    ServerMessage::Legal { actions }
}

pub fn card_loadouts_message(cards: SeatCards) -> ServerMessage {
    ServerMessage::CardLoadouts {
        seat: cards.seat,
        cards: cards.cards,
        stamps: cards.stamps,
    }
}

pub fn emote_relay_message(from: PlayerId, emote: EmoteId) -> ServerMessage {
    ServerMessage::Emote { from, emote }
}

pub fn spectator_hand_message(emotes: &[EmoteId]) -> ServerMessage {
    ServerMessage::SpectatorHand {
        emotes: emotes.to_vec(),
    }
}

pub fn spectator_emote_message(watcher: &str, emote: EmoteId) -> ServerMessage {
    ServerMessage::SpectatorEmote {
        watcher: watcher.to_string(),
        emote,
    }
}

pub fn aim_relay_message(from: PlayerId, aim: Option<Aim>) -> ServerMessage {
    ServerMessage::Aim { from, aim }
}

pub fn choice_hover_relay_message(from: PlayerId, index: Option<i32>) -> ServerMessage {
    ServerMessage::ChoiceHover { from, index }
}

pub fn prompt_for_you(
    pending_for: PlayerId,
    choice_id: &str,
    kind: PromptKind,
    deadline: Option<i64>,
) -> ServerMessage {
    ServerMessage::Prompt {
        for_you: true,
        pending_for,
        choice_id: Some(choice_id.to_string()),
        kind: Some(kind),
        deadline,
    }
}

pub fn prompt_for_opponent(pending_for: PlayerId, deadline: Option<i64>) -> ServerMessage {
    ServerMessage::Prompt {
        for_you: false,
        pending_for,
        choice_id: None,
        kind: None,
        deadline,
    }
}

/// R679: the close reason of a voided match's sockets, with `MATCH_VOIDED_CLOSE_CODE`. No new frame: the
/// last `view` already shows the game over, and the close says the match is gone, not to reconnect.
pub const MATCH_VOIDED_CLOSE_REASON: &str = "voided";

/// R1253000: the `internal` answer to an action the reducer panicked on, on 1v1 and co-op sockets.
pub const ACTION_PANICKED_MESSAGE: &str = "the server could not apply this action; it has been reported";

/// The frame an action's answer is sent as (§9.3), on a 1v1 or co-op socket. A panicked action (R1253000)
/// gets the same answer first and on every resend of its nonce.
pub fn answer_frame<M>(
    nonce: &str,
    answer: ActionAnswer,
    ack: fn(&str, i64) -> M,
    error: fn(SocketErrorCode, &str, Option<&str>) -> M,
) -> M {
    match answer {
        ActionAnswer::Ack { seq } => ack(nonce, seq),
        ActionAnswer::Illegal { reason } => error(SocketErrorCode::IllegalAction, &reason, Some(nonce)),
        ActionAnswer::MatchOver => error(
            SocketErrorCode::MatchOver,
            "this match already has a result",
            Some(nonce),
        ),
        ActionAnswer::Panicked => error(SocketErrorCode::Internal, ACTION_PANICKED_MESSAGE, Some(nonce)),
        ActionAnswer::NotRecorded => error(
            SocketErrorCode::Internal,
            "your move couldn't be recorded; try again",
            Some(nonce),
        ),
        // R4013000: a 1v1 nonce is its own seat's duplicate check, as a co-op host's is.
        ActionAnswer::NonceTaken => error(
            SocketErrorCode::Malformed,
            "that nonce is already taken",
            Some(nonce),
        ),
        // R7859003: a bot seat sent another action while its last waits out the gap.
        ActionAnswer::Paced => error(
            SocketErrorCode::RateLimited,
            "wait for your last action's answer",
            Some(nonce),
        ),
    }
}

pub fn encode<M: Serialize>(message: &M) -> String {
    serde_json::to_string(message).unwrap_or_else(|error| {
        format!(r#"{{"type":"error","code":"internal","message":"the frame could not be encoded: {error}"}}"#)
    })
}

fn is_string(value: Option<&Value>) -> Option<&str> {
    value.and_then(Value::as_str)
}

fn is_string_list(value: Option<&Value>) -> Option<Vec<String>> {
    let list = value?.as_array()?;
    list.iter()
        .map(|entry| entry.as_str().map(str::to_string))
        .collect()
}

fn is_bool(value: Option<&Value>) -> Option<bool> {
    value.and_then(Value::as_bool)
}

pub(crate) fn is_int(value: Option<&Value>) -> Option<f64> {
    let number = value?.as_f64()?;
    if number.is_finite() && number.fract() == 0.0 {
        Some(number)
    } else {
        None
    }
}

pub(crate) fn malformed(reason: impl Into<String>) -> MalformedMessage {
    MalformedMessage {
        reason: reason.into(),
    }
}

fn non_negative_int(value: Option<&Value>) -> Option<i32> {
    let number = is_int(value)?;
    if number < 0.0 { None } else { Some(number as i32) }
}

fn parse_zone(value: &Value) -> Option<ZoneChoice> {
    let record = (value).as_object()?;
    let row = is_row(record.get("row"))?;
    let lane = non_negative_int(record.get("lane"))?;
    // R5238002: the zone's side; absent means the player's own.
    let player = match record.get("player") {
        None | Some(Value::Null) => None,
        Some(side) => Some(is_player_id(Some(side))?),
    };
    // R10742011: how it enters a zone something acts in.
    let place = match record.get("place") {
        None | Some(Value::Null) => None,
        Some(way) => Some(serde_json::from_value(way.clone()).ok()?),
    };
    Some(ZoneChoice {
        row,
        lane,
        player,
        place,
    })
}

fn parse_plague(value: &Value) -> Option<PlagueSpend> {
    let record = value.as_object()?;
    let from = is_string(record.get("from"))?;
    let tokens = non_negative_int(record.get("tokens"))?;
    Some(PlagueSpend {
        from: from.to_string(),
        tokens,
    })
}

fn parse_selection(value: &Value) -> Option<Selection> {
    let record = (value).as_object()?;
    match record.get("pick").and_then(Value::as_str) {
        Some("instance") => is_string(record.get("instanceId")).map(|instance_id| Selection::Instance {
            instance_id: instance_id.to_string(),
        }),
        Some("hero") => is_player_id(record.get("player")).map(|player| Selection::Hero { player }),
        Some("zone") => {
            let player = is_player_id(record.get("player"))?;
            let row = is_row(record.get("row"))?;
            let lane = non_negative_int(record.get("lane"))?;
            Some(Selection::Zone { player, row, lane })
        }
        Some("mode") => is_string(record.get("option")).map(|option| Selection::Mode {
            option: option.to_string(),
        }),
        // ME-CRAFT (Meditative #17, R880): a recipe from the block editor. Structural validation only; the
        // engine refuses an over-budget one.
        Some("craft") => serde_json::from_value(record.get("recipe")?.clone())
            .ok()
            .map(|recipe| Selection::Craft { recipe }),
        Some("none") => Some(Selection::None),
        _ => None,
    }
}

fn parse_selections(value: &Value) -> Option<Vec<Selection>> {
    let list = value.as_array()?;
    let mut out = Vec::with_capacity(list.len());
    for entry in list {
        out.push(parse_selection(entry)?);
    }
    Some(out)
}

/// Structural validation only; legality is the reducer's call (§9.3). It rebuilds the body field by field,
/// which keeps a client-supplied `playerId` (or any other smuggled key) from reaching `reduce`.
pub(crate) fn parse_action_body(raw: &Map<String, Value>) -> Result<ActionBody, MalformedMessage> {
    let Some(type_) = is_string(raw.get("type")) else {
        return Err(malformed(r#""action.type" must be a string"#));
    };
    let parsed = type_.parse::<ActionType>().ok();
    // MD-D29, R1127: an emote rides its own message, never the action channel.
    if parsed == Some(ActionType::Emote) {
        return Err(malformed(
            r#""emote" is an emote message, never an action (R1127)"#,
        ));
    }
    if parsed.is_some_and(|kind| SERVER_ONLY_ACTION_TYPES.contains(&kind)) {
        return Err(malformed(format!(r#""{type_}" is a server-only action (R79)"#)));
    }
    // R923000: the practice sandbox's tools work in a practice game alone.
    if parsed.is_some_and(|kind| PRACTICE_ONLY_ACTION_TYPES.contains(&kind)) {
        return Err(malformed(
            r#""sandbox" is a practice tool, never an action of a match (R923000)"#,
        ));
    }
    let Some(kind) = parsed.filter(|kind| CLIENT_ACTION_TYPES.contains(kind)) else {
        return Err(malformed(format!(r#""{type_}" is not an action type"#)));
    };

    match kind {
        ActionType::Mulligan => {
            let Some(keep) = is_string_list(raw.get("keep")) else {
                return Err(malformed(r#""mulligan.keep" must be an array of ids"#));
            };
            Ok(ActionBody::Mulligan { keep })
        }
        ActionType::Play => {
            let Some(instance_id) = is_string(raw.get("instanceId")) else {
                return Err(malformed(r#""play.instanceId" must be a string"#));
            };
            let mut zone = None;
            if let Some(value) = raw.get("zone") {
                let Some(parsed) = parse_zone(value) else {
                    return Err(malformed(r#""play.zone" must be { row, lane }"#));
                };
                zone = Some(parsed);
            }
            let mut x = None;
            if let Some(value) = raw.get("x") {
                let Some(parsed) = non_negative_int(Some(value)) else {
                    return Err(malformed(r#""play.x" must be a non-negative integer"#));
                };
                x = Some(parsed);
            }
            let mut embiggen = None;
            if let Some(value) = raw.get("embiggen") {
                let Some(parsed) = is_bool(Some(value)) else {
                    return Err(malformed(r#""play.embiggen" must be a boolean"#));
                };
                embiggen = Some(parsed);
            }
            // R1086: Equip; the old name `magnetic` is read the same (R781000).
            let mut equip = None;
            if let Some(value) = raw.get("equip").or_else(|| raw.get("magnetic")) {
                let Some(parsed) = is_bool(Some(value)) else {
                    return Err(malformed(r#""play.equip" must be a boolean"#));
                };
                equip = Some(parsed);
            }
            let mut tributes = None;
            if let Some(value) = raw.get("tributes") {
                let Some(parsed) = is_string_list(Some(value)) else {
                    return Err(malformed(r#""play.tributes" must be an array of ids"#));
                };
                tributes = Some(parsed);
            }
            let mut targets = None;
            if let Some(value) = raw.get("targets") {
                let Some(parsed) = parse_selections(value) else {
                    return Err(malformed(r#""play.targets" must be an array of selections"#));
                };
                targets = Some(parsed);
            }
            let mut modes = None;
            if let Some(value) = raw.get("modes") {
                let Some(parsed) = is_string_list(Some(value)) else {
                    return Err(malformed(r#""play.modes" must be an array of strings"#));
                };
                modes = Some(parsed);
            }
            // B5 E11, R454: the Plague Counters that pay for a play from the graveyard (Classic #74
            // Corpse Plantation); whether they may pay is the reducer's.
            let mut plague = None;
            if let Some(value) = raw.get("plague") {
                let Some(parsed) = parse_plague(value) else {
                    return Err(malformed(r#""play.plague" must be { from, tokens }"#));
                };
                plague = Some(parsed);
            }
            // R783004, R1044: how a face-down play reveals.
            let mut face_down = None;
            if let Some(value) = raw.get("faceDown") {
                let Ok(parsed) = serde_json::from_value::<RevealAt>(value.clone()) else {
                    return Err(malformed(r#""play.faceDown" must be a reveal timing"#));
                };
                face_down = Some(parsed);
            }
            Ok(ActionBody::Play {
                instance_id: instance_id.to_string(),
                zone,
                x,
                embiggen,
                equip,
                tributes,
                targets,
                modes,
                plague,
                face_down,
            })
        }
        ActionType::Attack => {
            let (Some(attacker_id), Some(target_id)) =
                (is_string(raw.get("attackerId")), is_string(raw.get("targetId")))
            else {
                return Err(malformed(r#""attack" needs "attackerId" and "targetId""#));
            };
            Ok(ActionBody::Attack {
                attacker_id: attacker_id.to_string(),
                target_id: target_id.to_string(),
            })
        }
        ActionType::SwitchPosition => {
            let Some(instance_id) = is_string(raw.get("instanceId")) else {
                return Err(malformed(r#""switchPosition.instanceId" must be a string"#));
            };
            Ok(ActionBody::SwitchPosition {
                instance_id: instance_id.to_string(),
            })
        }
        ActionType::Activate => {
            // R384, R81: the ability and its targets travel as a play's do.
            let Some(instance_id) = is_string(raw.get("instanceId")) else {
                return Err(malformed(r#""activate.instanceId" must be a string"#));
            };
            let mut ability = None;
            if let Some(value) = raw.get("ability") {
                let Some(parsed) = value.as_str() else {
                    return Err(malformed(r#""activate.ability" must be a string"#));
                };
                ability = Some(parsed.to_string());
            }
            let mut targets = None;
            if let Some(value) = raw.get("targets") {
                let Some(parsed) = parse_selections(value) else {
                    return Err(malformed(r#""activate.targets" must be an array of selections"#));
                };
                targets = Some(parsed);
            }
            let mut modes = None;
            if let Some(value) = raw.get("modes") {
                let Some(parsed) = is_string_list(Some(value)) else {
                    return Err(malformed(r#""activate.modes" must be an array of strings"#));
                };
                modes = Some(parsed);
            }
            let mut tributes = None;
            if let Some(value) = raw.get("tributes") {
                let Some(parsed) = is_string_list(Some(value)) else {
                    return Err(malformed(r#""activate.tributes" must be an array of ids"#));
                };
                tributes = Some(parsed);
            }
            Ok(ActionBody::Activate {
                instance_id: instance_id.to_string(),
                ability,
                targets,
                modes,
                tributes,
            })
        }
        ActionType::ActivatePower => {
            let Some(instance_id) = is_string(raw.get("instanceId")) else {
                return Err(malformed(r#""activatePower.instanceId" must be a string"#));
            };
            let mut targets = None;
            if let Some(value) = raw.get("targets") {
                let Some(parsed) = parse_selections(value) else {
                    return Err(malformed(r#""activatePower.targets" must be selections"#));
                };
                targets = Some(parsed);
            }
            Ok(ActionBody::ActivatePower {
                instance_id: instance_id.to_string(),
                targets,
            })
        }
        ActionType::Answer => {
            let Some(choice_id) = is_string(raw.get("choiceId")) else {
                return Err(malformed(r#""answer.choiceId" must be a string"#));
            };
            let Some(selection) = raw.get("selection").and_then(parse_selections) else {
                return Err(malformed(r#""answer.selection" must be an array of selections"#));
            };
            Ok(ActionBody::Answer {
                choice_id: choice_id.to_string(),
                selection,
            })
        }
        ActionType::AnswerDraw => {
            let Some(accept) = is_bool(raw.get("accept")) else {
                return Err(malformed(r#""answerDraw.accept" must be a boolean"#));
            };
            Ok(ActionBody::AnswerDraw { accept })
        }
        ActionType::OfferDraw => Ok(ActionBody::OfferDraw),
        ActionType::Concede => Ok(ActionBody::Concede),
        ActionType::EndTurn => Ok(ActionBody::EndTurn),
        ActionType::Trade => {
            let Some(instance_id) = is_string(raw.get("instanceId")) else {
                return Err(malformed(r#""trade.instanceId" must be a string"#));
            };
            Ok(ActionBody::Trade {
                instance_id: instance_id.to_string(),
            })
        }
        ActionType::Disenchant => {
            let Some(instance_id) = is_string(raw.get("instanceId")) else {
                return Err(malformed(r#""disenchant.instanceId" must be a string"#));
            };
            Ok(ActionBody::Disenchant {
                instance_id: instance_id.to_string(),
            })
        }
        ActionType::MarketBuy => {
            let Some(offer) = non_negative_int(raw.get("offer")) else {
                return Err(malformed(r#""marketBuy.offer" must be a non-negative integer"#));
            };
            // R10343019: Radiant mode's buy.
            let radiant = match raw.get("radiant") {
                None => None,
                value => match is_bool(value) {
                    Some(radiant) => radiant.then_some(true),
                    None => return Err(malformed(r#""marketBuy.radiant" must be a boolean"#)),
                },
            };
            Ok(ActionBody::MarketBuy { offer, radiant })
        }
        ActionType::MarketSell => {
            let Some(instance_id) = is_string(raw.get("instanceId")) else {
                return Err(malformed(r#""marketSell.instanceId" must be a string"#));
            };
            Ok(ActionBody::MarketSell {
                instance_id: instance_id.to_string(),
            })
        }
        ActionType::Buy => {
            let Some(pile) = is_string(raw.get("pile")) else {
                return Err(malformed(r#""buy.pile" must be a string"#));
            };
            let radiant = match raw.get("radiant") {
                None => None,
                Some(value) => match is_bool(Some(value)) {
                    Some(radiant) => Some(radiant),
                    None => return Err(malformed(r#""buy.radiant" must be a boolean"#)),
                },
            };
            Ok(ActionBody::Buy {
                pile: pile.to_string(),
                radiant,
            })
        }
        ActionType::SetAutoEndTurn => {
            let Some(enabled) = is_bool(raw.get("enabled")) else {
                return Err(malformed(r#""setAutoEndTurn.enabled" must be a boolean"#));
            };
            Ok(ActionBody::SetAutoEndTurn { enabled })
        }
        ActionType::Timeout
        | ActionType::DisconnectExpired
        | ActionType::CeilingReached
        | ActionType::Emote
        | ActionType::Sandbox => Err(malformed(format!(r#""{type_}" is not an action type"#))),
    }
}

/// Longest nonce in the dedupe map (§9.8), in UTF-16 code units.
pub const MAX_NONCE_LENGTH: usize = 128;

/// SPEC §11 R270: prefix for server-minted nonces. A client may not send one: a known nonce is acked and not
/// applied, so it would swallow an expiry. The match host's machine mints them (`jackioh_shared::host`).
pub use jackioh_shared::host::SERVER_NONCE_PREFIX;

/// SPEC §9.3, §9.8 and R270: a client nonce is a non-empty string of at most `MAX_NONCE_LENGTH`, outside
/// the server's namespace. The co-op parser holds them too (`duos::protocol`).
pub(crate) fn client_nonce(value: Option<&Value>) -> Result<&str, MalformedMessage> {
    let nonce = match is_string(value) {
        Some(nonce) if !nonce.is_empty() => nonce,
        _ => return Err(malformed("every action carries a client nonce (SPEC §9.3)")),
    };
    if nonce.encode_utf16().count() > MAX_NONCE_LENGTH {
        return Err(malformed("that nonce is too long"));
    }
    if nonce.starts_with(SERVER_NONCE_PREFIX) {
        return Err(malformed(format!(
            r#"a nonce starting "{SERVER_NONCE_PREFIX}" is the server's own (R270)"#
        )));
    }
    Ok(nonce)
}

/// Frames over this are rejected before parsing (§9.8), the transport's 1009 bound (SURFACE §11.3).
pub const MAX_FRAME_BYTES: usize = 64 * 1024;

/// Total client message parser, never panics; every kept field is rebuilt.
pub fn parse_client_message(text: &str) -> Result<ClientMessage, MalformedMessage> {
    if text.encode_utf16().count() > MAX_FRAME_BYTES {
        return Err(malformed("that frame is too large"));
    }

    let Ok(parsed) = serde_json::from_str::<Value>(text) else {
        return Err(malformed("every frame must be JSON"));
    };
    let Some(parsed) = parsed.as_object() else {
        return Err(malformed("every frame must be a JSON object"));
    };

    let Some(type_) = is_string(parsed.get("type")) else {
        return Err(malformed(r#""type" must be a string"#));
    };

    match type_ {
        "hello" => {
            let mut message = HelloMessage::default();
            if let Some(value) = parsed.get("token") {
                let Some(token) = value.as_str() else {
                    return Err(malformed(r#""hello.token" must be a string"#));
                };
                message.token = Some(token.to_string());
            }
            if let Some(value) = parsed.get("matchId") {
                let Some(match_id) = value.as_str() else {
                    return Err(malformed(r#""hello.matchId" must be a string"#));
                };
                message.match_id = Some(match_id.to_string());
            }
            if let Some(value) = parsed.get("roomCode") {
                let Some(room_code) = value.as_str() else {
                    return Err(malformed(r#""hello.roomCode" must be a string"#));
                };
                message.room_code = Some(room_code.to_string());
            }
            Ok(ClientMessage::Hello(message))
        }
        // SURFACE §11.3: joining a room is HTTP (`rooms.rs`): its single-claim is an HTTP concern.
        "joinRoom" => Err(malformed(
            "join a room with POST /api/rooms/:code/join, not over the socket",
        )),
        "action" => {
            let Some(raw) = parsed.get("action").and_then(Value::as_object) else {
                return Err(malformed(r#""action" must be an object"#));
            };
            // SURFACE §11.3: the nonce is read inside `action` only (the client's form).
            let nonce = client_nonce(raw.get("nonce"))?;
            let body = parse_action_body(raw)?;
            Ok(ClientMessage::Action(ActionMessage {
                nonce: nonce.to_string(),
                body,
            }))
        }
        "emote" => {
            // R643, R1340: the pool's ids are the whole vocabulary; there is nothing else on the frame.
            let value = parsed.get("emote").unwrap_or(&Value::Null);
            let emote = if is_emote_id(value) {
                value.as_str().and_then(|text| text.parse::<EmoteId>().ok())
            } else {
                None
            };
            match emote {
                Some(emote) => Ok(ClientMessage::Emote(EmoteMessage { emote })),
                None => Err(malformed(r#""emote" must be a known emote id"#)),
            }
        }
        "aim" => {
            // R738: shape check only; a missing `aim` (not `null`) is malformed. Visibility is the actor's.
            match parsed.get("aim").and_then(parse_aim) {
                Some(aim) => Ok(ClientMessage::Aim(AimMessage { aim })),
                None => Err(malformed(
                    r#""aim" must be null or { source, target } of public handles"#,
                )),
            }
        }
        "choiceHover" => {
            // R2739001: shape check only; a missing `index` (not `null`) is malformed.
            let index = match parsed.get("index") {
                Some(Value::Null) => Some(None),
                value => non_negative_int(value).map(Some),
            };
            match index {
                Some(index) => Ok(ClientMessage::ChoiceHover(ChoiceHoverMessage { index })),
                None => Err(malformed(
                    r#""index" must be null or a whole number of at least 0"#,
                )),
            }
        }
        other => Err(malformed(format!(r#""{other}" is not a client message"#))),
    }
}

// ---- Social: watching and shared replays (#939, #940) ----

/// B51: `{"type":"watchers","count":n}`, sent to the players' match sockets when the number of watching
/// sockets changes (S7). Not a `ServerMessage`: it carries nothing about the game.
pub fn watchers_frame(count: usize) -> String {
    format!(r#"{{"type":"watchers","count":{count}}}"#)
}

/// The parser's checks (#3490, #3516): each shape SURFACE §11.3 lets a client send is read as sent.
#[cfg(test)]
mod tests {
    use jackioh_engine::Row;
    use jackioh_engine::wire::actions::PlaceAt;
    use serde_json::json;

    use super::*;

    fn action(mut body: Value) -> Result<ClientMessage, MalformedMessage> {
        body["nonce"] = json!("n");
        parse_client_message(&json!({ "type": "action", "action": body }).to_string())
    }

    fn body_of(body: Value) -> ActionBody {
        match action(body) {
            Ok(ClientMessage::Action(message)) => message.body,
            other => panic!("not an action: {other:?}"),
        }
    }

    fn ids(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|id| id.to_string()).collect()
    }

    #[test]
    fn a_frame_that_is_no_client_message_is_malformed_with_its_reason() {
        for (frame, reason) in [
            ("not json", "every frame must be JSON"),
            ("[]", "every frame must be a JSON object"),
            ("{}", r#""type" must be a string"#),
            (r#"{"type":7}"#, r#""type" must be a string"#),
            (r#"{"type":"nope"}"#, r#""nope" is not a client message"#),
            (
                r#"{"type":"joinRoom"}"#,
                "join a room with POST /api/rooms/:code/join, not over the socket",
            ),
            (r#"{"type":"action","action":7}"#, r#""action" must be an object"#),
            (
                r#"{"type":"aim"}"#,
                r#""aim" must be null or { source, target } of public handles"#,
            ),
        ] {
            assert_eq!(parse_client_message(frame), Err(malformed(reason)), "{frame}");
        }
        assert_eq!(
            parse_client_message(r#"{"type":"aim","aim":null}"#),
            Ok(ClientMessage::Aim(AimMessage { aim: None }))
        );
    }

    #[test]
    fn a_frame_of_65_536_utf_16_units_is_read_and_one_more_is_too_large() {
        // SURFACE §11.3: "A frame over 65,536 bytes closes with 1009".
        assert_eq!(MAX_FRAME_BYTES, 65_536);
        let hello = r#"{"type":"hello"}"#;
        let at_the_bound = format!("{hello}{}", " ".repeat(MAX_FRAME_BYTES - hello.len()));
        assert_eq!(
            parse_client_message(&at_the_bound),
            Ok(ClientMessage::Hello(HelloMessage::default()))
        );
        assert_eq!(
            parse_client_message(&format!("{at_the_bound} ")),
            Err(malformed("that frame is too large"))
        );
    }

    #[test]
    fn a_nonce_is_a_non_empty_string_of_at_most_max_nonce_length_outside_the_servers_namespace() {
        let missing = malformed("every action carries a client nonce (SPEC §9.3)");
        assert_eq!(client_nonce(None), Err(missing.clone()));
        assert_eq!(client_nonce(Some(&json!(""))), Err(missing.clone()));
        assert_eq!(client_nonce(Some(&json!(7))), Err(missing.clone()));

        let too_long = malformed("that nonce is too long");
        let longest = "n".repeat(MAX_NONCE_LENGTH);
        assert_eq!(client_nonce(Some(&json!(longest))), Ok(longest.as_str()));
        assert_eq!(
            client_nonce(Some(&json!(format!("{longest}n")))),
            Err(too_long.clone())
        );
        let longest = "😀".repeat(MAX_NONCE_LENGTH / 2);
        assert_eq!(client_nonce(Some(&json!(longest))), Ok(longest.as_str()));
        assert_eq!(client_nonce(Some(&json!(format!("{longest}😀")))), Err(too_long));

        assert_eq!(
            client_nonce(Some(&json!(format!("{SERVER_NONCE_PREFIX}x")))),
            Err(malformed(format!(
                r#"a nonce starting "{SERVER_NONCE_PREFIX}" is the server's own (R270)"#
            )))
        );
        assert_eq!(
            parse_client_message(r#"{"type":"action","action":{"type":"endTurn"}}"#),
            Err(missing)
        );
    }

    #[test]
    fn whole_numbers_are_read_as_javascript_reads_them() {
        assert_eq!(is_int(Some(&json!(3))), Some(3.0));
        assert_eq!(is_int(Some(&json!(3.0))), Some(3.0));
        assert_eq!(is_int(Some(&json!(1.5))), None);
        assert_eq!(is_int(Some(&json!("3"))), None);
        assert_eq!(is_int(None), None);

        assert_eq!(non_negative_int(Some(&json!(0))), Some(0));
        assert_eq!(non_negative_int(Some(&json!(5))), Some(5));
        assert_eq!(non_negative_int(Some(&json!(-1))), None);
        assert_eq!(non_negative_int(Some(&json!(2.5))), None);
    }

    #[test]
    fn each_selection_kind_parses_to_its_own_selection() {
        let instance = json!({ "pick": "instance", "instanceId": "c1" });
        for (value, selection) in [
            (
                instance.clone(),
                Selection::Instance {
                    instance_id: "c1".into(),
                },
            ),
            (
                json!({ "pick": "hero", "player": "p1" }),
                Selection::Hero { player: PlayerId::P1 },
            ),
            (
                json!({ "pick": "hero", "player": "p2" }),
                Selection::Hero { player: PlayerId::P2 },
            ),
            (
                json!({ "pick": "zone", "player": "p2", "row": "backrow", "lane": 2 }),
                Selection::Zone {
                    player: PlayerId::P2,
                    row: Row::Backrow,
                    lane: 2,
                },
            ),
            (
                json!({ "pick": "zone", "player": "p1", "row": "units", "lane": 0 }),
                Selection::Zone {
                    player: PlayerId::P1,
                    row: Row::Units,
                    lane: 0,
                },
            ),
            (
                json!({ "pick": "mode", "option": "a" }),
                Selection::Mode { option: "a".into() },
            ),
            (json!({ "pick": "none" }), Selection::None),
        ] {
            assert_eq!(parse_selection(&value), Some(selection), "{value}");
        }
        for value in [
            json!({ "pick": "nope" }),
            json!({ "pick": "zone", "player": "p1", "row": "middle", "lane": 0 }),
            json!({ "pick": "hero", "player": "p3" }),
        ] {
            assert_eq!(parse_selection(&value), None, "{value}");
        }

        let none = json!({ "pick": "none" });
        assert_eq!(
            parse_selections(&json!([instance, none])),
            Some(vec![
                Selection::Instance {
                    instance_id: "c1".into()
                },
                Selection::None
            ])
        );
        assert_eq!(parse_selections(&json!([instance, { "pick": "nope" }])), None);
        assert_eq!(parse_selections(&json!({})), None);
    }

    #[test]
    fn a_play_keeps_every_field_it_was_sent() {
        let play = json!({
            "type": "play",
            "instanceId": "c1",
            "zone": { "row": "units", "lane": 1 },
            "x": 2,
            "embiggen": false,
            "equip": true,
            "tributes": ["c2", "c3"],
            "targets": [{ "pick": "none" }],
            "modes": ["a", "b"],
            "plague": { "from": "c4", "tokens": 3 },
            "faceDown": "cloaked",
        });
        assert_eq!(
            body_of(play),
            ActionBody::Play {
                instance_id: "c1".into(),
                zone: Some(ZoneChoice {
                    row: Row::Units,
                    lane: 1,
                    player: None,
                    place: None,
                }),
                x: Some(2),
                embiggen: Some(false),
                equip: Some(true),
                tributes: Some(ids(&["c2", "c3"])),
                targets: Some(vec![Selection::None]),
                modes: Some(ids(&["a", "b"])),
                plague: Some(PlagueSpend {
                    from: "c4".into(),
                    tokens: 3
                }),
                face_down: Some(RevealAt::Cloaked),
            }
        );

        let only = ActionBody::Play {
            instance_id: "c1".into(),
            zone: None,
            x: None,
            embiggen: None,
            equip: None,
            tributes: None,
            targets: None,
            modes: None,
            plague: None,
            face_down: None,
        };
        assert_eq!(body_of(json!({ "type": "play", "instanceId": "c1" })), only);
        let ActionBody::Play { embiggen, .. } =
            body_of(json!({ "type": "play", "instanceId": "c1", "embiggen": true }))
        else {
            panic!("not a play");
        };
        assert_eq!(embiggen, Some(true));
        // R781000: the old name of `equip` is read the same.
        let ActionBody::Play { equip, .. } =
            body_of(json!({ "type": "play", "instanceId": "c1", "magnetic": false }))
        else {
            panic!("not a play");
        };
        assert_eq!(equip, Some(false));

        for (play, reason) in [
            (
                json!({ "type": "play", "instanceId": "c1", "x": 1.5 }),
                r#""play.x" must be a non-negative integer"#,
            ),
            (
                json!({ "type": "play", "instanceId": "c1", "x": -1 }),
                r#""play.x" must be a non-negative integer"#,
            ),
            (
                json!({ "type": "play", "instanceId": "c1", "embiggen": "yes" }),
                r#""play.embiggen" must be a boolean"#,
            ),
            (
                json!({ "type": "play", "instanceId": "c1", "zone": { "row": "units", "lane": -1 } }),
                r#""play.zone" must be { row, lane }"#,
            ),
            (
                json!({ "type": "play", "instanceId": "c1", "tributes": ["c2", 7] }),
                r#""play.tributes" must be an array of ids"#,
            ),
            (json!({ "type": "play" }), r#""play.instanceId" must be a string"#),
        ] {
            assert_eq!(action(play.clone()), Err(malformed(reason)), "{play}");
        }
    }

    #[test]
    fn r10742011_a_play_says_how_its_card_enters_a_zone_something_acts_in() {
        let play = |place: Value| {
            action(json!({
                "type": "play",
                "instanceId": "c1",
                "zone": { "row": "units", "lane": 2, "place": place },
            }))
        };
        for (sent, read) in [
            (json!("stack"), Some(PlaceAt::Stack)),
            (json!("left"), Some(PlaceAt::Left)),
            (json!("right"), Some(PlaceAt::Right)),
            (Value::Null, None),
        ] {
            let Ok(ClientMessage::Action(message)) = play(sent.clone()) else {
                panic!("{sent} was refused");
            };
            let ActionBody::Play { zone: Some(zone), .. } = message.body else {
                panic!("{sent} lost its zone");
            };
            assert_eq!(zone.place, read, "{sent}");
        }
        assert!(play(json!("under")).is_err(), "no such way in");
    }

    #[test]
    fn each_other_action_type_parses_to_its_own_body() {
        for (body, parsed) in [
            (
                json!({ "type": "mulligan", "keep": ["c1"] }),
                ActionBody::Mulligan { keep: ids(&["c1"]) },
            ),
            (
                json!({ "type": "attack", "attackerId": "c1", "targetId": "c2" }),
                ActionBody::Attack {
                    attacker_id: "c1".into(),
                    target_id: "c2".into(),
                },
            ),
            (
                json!({ "type": "switchPosition", "instanceId": "c1" }),
                ActionBody::SwitchPosition {
                    instance_id: "c1".into(),
                },
            ),
            (
                json!({
                    "type": "activate",
                    "instanceId": "c1",
                    "ability": "a",
                    "targets": [{ "pick": "none" }],
                    "modes": ["m"],
                    "tributes": ["c2"],
                }),
                ActionBody::Activate {
                    instance_id: "c1".into(),
                    ability: Some("a".into()),
                    targets: Some(vec![Selection::None]),
                    modes: Some(ids(&["m"])),
                    tributes: Some(ids(&["c2"])),
                },
            ),
            (
                json!({ "type": "activate", "instanceId": "c1" }),
                ActionBody::Activate {
                    instance_id: "c1".into(),
                    ability: None,
                    targets: None,
                    modes: None,
                    tributes: None,
                },
            ),
            (
                json!({
                    "type": "activatePower",
                    "instanceId": "c1",
                    "targets": [{ "pick": "hero", "player": "p2" }],
                }),
                ActionBody::ActivatePower {
                    instance_id: "c1".into(),
                    targets: Some(vec![Selection::Hero { player: PlayerId::P2 }]),
                },
            ),
            (
                json!({ "type": "answer", "choiceId": "q1", "selection": [{ "pick": "none" }] }),
                ActionBody::Answer {
                    choice_id: "q1".into(),
                    selection: vec![Selection::None],
                },
            ),
            (
                json!({ "type": "answerDraw", "accept": true }),
                ActionBody::AnswerDraw { accept: true },
            ),
            (
                json!({ "type": "answerDraw", "accept": false }),
                ActionBody::AnswerDraw { accept: false },
            ),
            (json!({ "type": "offerDraw" }), ActionBody::OfferDraw),
            (json!({ "type": "concede" }), ActionBody::Concede),
            (json!({ "type": "endTurn" }), ActionBody::EndTurn),
            (
                json!({ "type": "trade", "instanceId": "c1" }),
                ActionBody::Trade {
                    instance_id: "c1".into(),
                },
            ),
            (
                json!({ "type": "disenchant", "instanceId": "c1" }),
                ActionBody::Disenchant {
                    instance_id: "c1".into(),
                },
            ),
            (
                json!({ "type": "marketBuy", "offer": 0 }),
                ActionBody::MarketBuy {
                    offer: 0,
                    radiant: None,
                },
            ),
            (
                json!({ "type": "marketBuy", "offer": 0, "radiant": true }),
                ActionBody::MarketBuy {
                    offer: 0,
                    radiant: Some(true),
                },
            ),
            (
                json!({ "type": "marketSell", "instanceId": "c1" }),
                ActionBody::MarketSell {
                    instance_id: "c1".into(),
                },
            ),
            (
                json!({ "type": "buy", "pile": "jlorejlards-001" }),
                ActionBody::Buy {
                    pile: "jlorejlards-001".into(),
                    radiant: None,
                },
            ),
            (
                json!({ "type": "buy", "pile": "jlorejlards-001", "radiant": true }),
                ActionBody::Buy {
                    pile: "jlorejlards-001".into(),
                    radiant: Some(true),
                },
            ),
            (
                json!({ "type": "setAutoEndTurn", "enabled": true }),
                ActionBody::SetAutoEndTurn { enabled: true },
            ),
            (
                json!({ "type": "setAutoEndTurn", "enabled": false }),
                ActionBody::SetAutoEndTurn { enabled: false },
            ),
        ] {
            assert_eq!(body_of(body.clone()), parsed, "{body}");
        }
    }

    #[test]
    fn a_client_never_sends_a_server_only_a_practice_or_an_emote_action() {
        for (body, reason) in [
            (
                json!({ "type": "timeout" }),
                r#""timeout" is a server-only action (R79)"#,
            ),
            (
                json!({ "type": "disconnectExpired", "player": "p2" }),
                r#""disconnectExpired" is a server-only action (R79)"#,
            ),
            (
                json!({ "type": "ceilingReached" }),
                r#""ceilingReached" is a server-only action (R79)"#,
            ),
            (
                json!({ "type": "sandbox" }),
                r#""sandbox" is a practice tool, never an action of a match (R923000)"#,
            ),
            (
                json!({ "type": "emote", "emote": "laugh" }),
                r#""emote" is an emote message, never an action (R1127)"#,
            ),
            (json!({ "type": "nope" }), r#""nope" is not an action type"#),
            (json!({ "type": 7 }), r#""action.type" must be a string"#),
        ] {
            assert_eq!(action(body.clone()), Err(malformed(reason)), "{body}");
        }
    }

    #[test]
    fn hello_emote_and_choice_hover_frames_parse_their_fields() {
        assert_eq!(
            parse_client_message(r#"{"type":"hello","token":"t","matchId":"m","roomCode":"r"}"#),
            Ok(ClientMessage::Hello(HelloMessage {
                token: Some("t".into()),
                match_id: Some("m".into()),
                room_code: Some("r".into()),
            }))
        );
        for (frame, reason) in [
            (
                r#"{"type":"hello","token":7}"#,
                r#""hello.token" must be a string"#,
            ),
            (
                r#"{"type":"hello","matchId":7}"#,
                r#""hello.matchId" must be a string"#,
            ),
            (
                r#"{"type":"hello","roomCode":7}"#,
                r#""hello.roomCode" must be a string"#,
            ),
        ] {
            assert_eq!(parse_client_message(frame), Err(malformed(reason)), "{frame}");
        }

        assert_eq!(
            parse_client_message(r#"{"type":"choiceHover","index":null}"#),
            Ok(ClientMessage::ChoiceHover(ChoiceHoverMessage { index: None }))
        );
        assert_eq!(
            parse_client_message(r#"{"type":"choiceHover","index":2}"#),
            Ok(ClientMessage::ChoiceHover(ChoiceHoverMessage { index: Some(2) }))
        );
        for frame in [
            r#"{"type":"choiceHover","index":-1}"#,
            r#"{"type":"choiceHover"}"#,
        ] {
            assert_eq!(
                parse_client_message(frame),
                Err(malformed(
                    r#""index" must be null or a whole number of at least 0"#
                )),
                "{frame}"
            );
        }

        assert_eq!(
            parse_client_message(r#"{"type":"emote","emote":"laugh"}"#),
            Ok(ClientMessage::Emote(EmoteMessage {
                emote: EmoteId::Laugh
            }))
        );
        assert_eq!(
            parse_client_message(r#"{"type":"emote","emote":"nope"}"#),
            Err(malformed(r#""emote" must be a known emote id"#))
        );
    }

    #[test]
    fn the_watchers_frame_and_encode_write_their_json() {
        assert_eq!(watchers_frame(3), r#"{"type":"watchers","count":3}"#);
        assert_eq!(encode(&json!({ "a": 1 })), r#"{"a":1}"#);
        assert_eq!(
            encode(&ack_message("n", 4)),
            r#"{"type":"ack","nonce":"n","seq":4}"#
        );
    }

    /// §9.3, R1253000, R4013000: each answer an action gets is the same bytes on a match socket and a co-op
    /// one; so is the `forbidden` frame `refuse_watchers` sends a revoked watcher of either.
    #[test]
    fn an_actions_answer_is_the_same_frame_on_a_match_and_a_co_op_socket() {
        use crate::actor::match_actor::WATCH_NOT_ALLOWED;
        use crate::duos::protocol as duos;

        let answers = [
            (ActionAnswer::Ack { seq: 7 }, ack_message("n", 7)),
            (
                ActionAnswer::Illegal {
                    reason: "not your turn".to_string(),
                },
                error_message(SocketErrorCode::IllegalAction, "not your turn", Some("n")),
            ),
            (
                ActionAnswer::MatchOver,
                error_message(
                    SocketErrorCode::MatchOver,
                    "this match already has a result",
                    Some("n"),
                ),
            ),
            (
                ActionAnswer::Panicked,
                error_message(SocketErrorCode::Internal, ACTION_PANICKED_MESSAGE, Some("n")),
            ),
            (
                ActionAnswer::NotRecorded,
                error_message(
                    SocketErrorCode::Internal,
                    "your move couldn't be recorded; try again",
                    Some("n"),
                ),
            ),
            (
                ActionAnswer::NonceTaken,
                error_message(
                    SocketErrorCode::Malformed,
                    "that nonce is already taken",
                    Some("n"),
                ),
            ),
        ];
        for (answer, frame) in answers {
            let on_match = answer_frame("n", answer.clone(), ack_message, error_message);
            assert_eq!(on_match, frame, "{answer:?}");
            let on_co_op = answer_frame("n", answer.clone(), duos::ack_message, duos::error_message);
            assert_eq!(encode(&on_co_op), encode(&on_match), "{answer:?}");
        }
        assert_eq!(
            encode(&duos::error_message(
                SocketErrorCode::Forbidden,
                WATCH_NOT_ALLOWED,
                None
            )),
            encode(&error_message(
                SocketErrorCode::Forbidden,
                WATCH_NOT_ALLOWED,
                None
            )),
        );
    }
}
