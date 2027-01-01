//! What a finished game pays (SPEC §14.7 to §14.9; #1302, #1304, #1483, #3104), pure: Jlore and XP at the
//! mode's rates, the daily Jlore cap's partial pay ([[R1483000]]), the set tracks it moves and the levels
//! they reach ([[R1302005]]), the quests it advances ([[R1304001]]), and a new account's starting rewards
//! ([[R1310000]]). [`pay_game`] is the one decision over the records the store read, answering the grants to
//! write, in order, and what the game paid for a client to animate (#1657); [`pay_xp`], [`starting_rewards`]
//! and [`complete_quest`] are the smaller ones. The server writes them under the account's lock (R1301003)
//! and decides nothing (`crates/shared/README.md`, the host contract).
//!
//! - A day's games pay an account at most `JLORE_GAMES_DAILY_CAP` Jlore, every mode's together, over the UTC
//!   day the game ended in ([[R1483000]]): the game that crosses it is paid the part that fits, the ones
//!   after it no Jlore (and no Jlore row); XP and quests are paid in full. Quest and track Jlore neither
//!   count nor stop.
//! - A bot's side pays nothing ([[R1454]]).
//! - Every number is a [`crate::config`] constant (CLAUDE.md rule 9).

use jackioh_engine::wire::{SHIPPED_SETS, SetName, newest_shipped_set};
use jackioh_engine::{ActionBody, GameOverReason, PlayerId};
use serde::{Deserialize, Serialize};

use crate::config::{
    JLORE_CONQUEST_LOSS, JLORE_CONQUEST_WIN, JLORE_COOP_LOSS, JLORE_COOP_WIN, JLORE_GAMES_DAILY_CAP,
    JLORE_LADDER_LOSS, JLORE_LADDER_WIN, JLORE_PRACTICE_LOSS, JLORE_PRACTICE_WIN, JLORE_UNRANKED_LOSS,
    JLORE_UNRANKED_WIN, MS_PER_DAY, SET_TRACK_FIRST_LEVEL, SET_TRACK_LEVELS, SET_TRACK_UNLOCK_LEVEL,
    VISITOR_GAME_PAYS_FROM_TURN, XP_COOP_SCALE, XP_GAME_CAP, XP_PER_ACTION, XP_PER_BATTLEGROUNDS_ROUND,
    XP_PRACTICE_SCALE, XP_WIN_BONUS,
};
use crate::economy::fleet::{FleetPlay, FleetTrack, counts_fleet, pay_fleet};
use crate::economy::ledger::{Cause, InventoryItem, LedgerGrant, QuestBook, QuestChange, SetTrack};
use crate::economy::math::{level_for_xp, level_span_xp, xp_to_next_level};
use crate::economy::quests::{
    GameTally, QuestDef, QuestTopUp, progress_of, quest_def, quest_xp, top_up_book,
};
use crate::economy::track_rewards::{LevelReward, reward_for_level};

/// Which kind of game finished (SPEC §14.8).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(
        export,
        export_to = "../../../apps/web/src/wire/generated/",
        rename = "EconomyGameMode"
    )
)]
#[serde(rename_all = "camelCase")]
pub enum GameMode {
    /// A ranked match that is not a game of a Conquest series.
    Ladder,
    /// A game against the AI in the browser, its log checked by the server (§9.9).
    Practice,
    /// A 1v1 match the queue did not pair that is no game of a Conquest series: a room challenge
    /// and its rematches (R604, [[R1502000]]).
    Unranked,
    /// A game of a Conquest series, ranked or not, paid as its own result ([[R1502000]]).
    Conquest,
    /// A Duos co-op game, each person paid for their own seat ([[R1502000]]).
    Coop,
    /// A ranked Battlegrounds game, each person paid for their own seat, a top place as a win (R9259002).
    Battlegrounds,
}

/// A finished game's summary, as the reward hook takes it (SPEC §14.8).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(
        export,
        export_to = "../../../apps/web/src/wire/generated/",
        rename = "EconomyGameSummary"
    )
)]
#[serde(rename_all = "camelCase")]
pub struct GameSummary {
    pub mode: GameMode,
    pub profile_id: String,
    pub player: PlayerId,
    /// `Some(true)` for a win, `Some(false)` for a loss, `None` for a draw ([[R1302000]]).
    pub won: Option<bool>,
    /// How many actions the player took: the log's rows of their seat that [`is_player_action`] counts,
    /// or of a Battlegrounds seat the rounds its person played (R9259002).
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub actions: i64,
    pub match_id: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub at: i64,
    pub bot: bool,
    pub tally: GameTally,
    /// [[R3013000]]: the cards the seat played that count toward its proficiency, one id per play
    /// (`proficiency::proficiency_plays`); counted only in a mode that counts them.
    pub proficiency: Vec<String>,
    /// [[R3335001]]: what the seat did that the Fleet track pays for (`fleet::fleet_play`), all zero in
    /// a mode that pays none ([`crate::economy::fleet::counts_fleet`]) and in a summary written before #3335.
    #[serde(default)]
    pub fleet: FleetPlay,
}

/// Where one set track stands (§14.7), as `GET /api/tracks` spells it (`api::economy::get_tracks`): its level
/// and XP, the XP its level spans and the XP to the next level, so a client draws the bar without the curve.
/// A track on its last level, `SET_TRACK_LEVELS`, has neither ([[R1302005]]).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct TrackPoint {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub level: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub xp: i64,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub level_xp: Option<i64>,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub xp_to_next: Option<i64>,
}

impl TrackPoint {
    pub fn at(level: i64, xp: i64) -> TrackPoint {
        let next = level < i64::from(SET_TRACK_LEVELS);
        TrackPoint {
            level,
            xp,
            level_xp: next.then(|| level_span_xp(xp)),
            xp_to_next: next.then(|| xp_to_next_level(xp)),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct LevelReached {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub level: i64,
    pub rewards: LevelReward,
}

/// How far one game's payout moved one set track, quest XP included: where it stood before and after, and
/// each level paid, in order. A track the payout unlocked stood on its first level with no XP before, as
/// `GET /api/tracks` reads a locked one.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct TrackGain {
    pub set_id: String,
    pub before: TrackPoint,
    pub after: TrackPoint,
    pub levels: Vec<LevelReached>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct QuestPaid {
    pub quest_id: String,
    pub title: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub jlore: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub xp: i64,
}

impl QuestPaid {
    fn of(def: &QuestDef) -> QuestPaid {
        QuestPaid {
            quest_id: def.id.clone(),
            title: def.title.clone(),
            jlore: i64::from(def.jlore),
            xp: quest_xp(def),
        }
    }
}

/// What [`pay_game_rewards`] paid one game (#1657): its own Jlore and XP, whether the daily cap held some
/// Jlore back ([[R1483000]]), each set track it moved and each quest it completed. All zero and empty for a
/// bot's side.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct GameEconomy {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub jlore: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub xp: i64,
    pub jlore_capped: bool,
    pub tracks: Vec<TrackGain>,
    pub quests: Vec<QuestPaid>,
}

/// Whether a logged action is one the player took, so earns `XP_PER_ACTION` (SPEC §14.8, [[R1302004]]): every
/// move of the game, an emote a card hears (MD-D29) among them. The server's own rows are not ([[R79]]), nor
/// [[R345]]'s automatic-end setting, nor a practice sandbox's tool ([[R923000]]). Every kind is named, so a
/// new one is counted or not by a decision, never by default.
pub fn is_player_action(body: &ActionBody) -> bool {
    match body {
        ActionBody::Mulligan { .. }
        | ActionBody::Play { .. }
        | ActionBody::Attack { .. }
        | ActionBody::SwitchPosition { .. }
        | ActionBody::Activate { .. }
        | ActionBody::ActivatePower { .. }
        | ActionBody::Answer { .. }
        | ActionBody::OfferDraw
        | ActionBody::AnswerDraw { .. }
        | ActionBody::Emote { .. }
        | ActionBody::Concede
        | ActionBody::EndTurn
        // R1838000: a Trade is a move the player took; R1853003: so is a buy or a sale at the Marketplace.
        | ActionBody::Trade { .. }
        // R7760020: so is a Disenchant.
        | ActionBody::Disenchant { .. }
        | ActionBody::MarketBuy { .. }
        | ActionBody::MarketSell { .. }
        // Jlore Jlards (§19.3).
        | ActionBody::Buy { .. } => true,
        ActionBody::SetAutoEndTurn { .. }
        | ActionBody::Sandbox { .. }
        | ActionBody::Timeout
        | ActionBody::DisconnectExpired { .. }
        | ActionBody::CeilingReached => false,
    }
}

/// The level a set track with `total_xp` XP stands on (SPEC §14.7, [[R1302005]]): never past
/// `SET_TRACK_LEVELS`; XP past it lands but reaches no level.
pub fn track_level(total_xp: i64) -> i64 {
    i64::from(level_for_xp(total_xp).min(SET_TRACK_LEVELS))
}

/// A game's XP (SPEC §14.8): `XP_PER_ACTION` per action, `XP_WIN_BONUS` more for a win, never above
/// `XP_GAME_CAP`, so a loop of empty actions cannot farm it; a practice game earns that times
/// `XP_PRACTICE_SCALE`, a co-op game that times `XP_COOP_SCALE`, each rounded down ([[R1502000]]). A Battlegrounds
/// game earns `XP_PER_BATTLEGROUNDS_ROUND` for each round, whatever its place ([[R9259002]]).
pub fn game_xp(mode: GameMode, actions: i64, won: bool) -> i64 {
    let bonus = if won { i64::from(XP_WIN_BONUS) } else { 0 };
    let ladder = i64::from(XP_PER_ACTION)
        .saturating_mul(actions)
        .saturating_add(bonus)
        .min(i64::from(XP_GAME_CAP));
    match mode {
        GameMode::Ladder | GameMode::Unranked | GameMode::Conquest => ladder,
        GameMode::Practice => (ladder as f64 * XP_PRACTICE_SCALE).floor() as i64,
        GameMode::Coop => (ladder as f64 * XP_COOP_SCALE).floor() as i64,
        GameMode::Battlegrounds => i64::from(XP_PER_BATTLEGROUNDS_ROUND)
            .saturating_mul(actions)
            .min(i64::from(XP_GAME_CAP)),
    }
}

/// Whether a finished game moves its player's quests (SPEC §14.9): each asks for a play of the card game.
fn counts_quests(mode: GameMode) -> bool {
    !matches!(mode, GameMode::Battlegrounds)
}

/// A game's Jlore (SPEC §14.8): the mode's win rate for a win, its loss rate for a loss and a draw
/// ([[R1302000]]).
pub fn game_jlore(mode: GameMode, won: Option<bool>) -> i32 {
    match (mode, won == Some(true)) {
        (GameMode::Ladder | GameMode::Battlegrounds, true) => JLORE_LADDER_WIN,
        (GameMode::Ladder | GameMode::Battlegrounds, false) => JLORE_LADDER_LOSS,
        (GameMode::Practice, true) => JLORE_PRACTICE_WIN,
        (GameMode::Practice, false) => JLORE_PRACTICE_LOSS,
        (GameMode::Unranked, true) => JLORE_UNRANKED_WIN,
        (GameMode::Unranked, false) => JLORE_UNRANKED_LOSS,
        (GameMode::Conquest, true) => JLORE_CONQUEST_WIN,
        (GameMode::Conquest, false) => JLORE_CONQUEST_LOSS,
        (GameMode::Coop, true) => JLORE_COOP_WIN,
        (GameMode::Coop, false) => JLORE_COOP_LOSS,
    }
}

/// The mode a person's game against a visitor pays at ([[R10640000]]): an unranked game as practice and a
/// co-op or a 2v2 game at its own rates, which are practice's ([[R10637003]]), or `None`, nothing at all, when a
/// concede or a disconnect, of either side, ended it before `VISITOR_GAME_PAYS_FROM_TURN`. Any other mode pays as
/// it does against anyone.
pub fn visitor_game_mode(mode: GameMode, reason: GameOverReason, turns: i64) -> Option<GameMode> {
    let left = matches!(reason, GameOverReason::Concede | GameOverReason::Disconnect);
    let counts = !left || turns >= VISITOR_GAME_PAYS_FROM_TURN;
    match mode {
        GameMode::Unranked => counts.then_some(GameMode::Practice),
        GameMode::Coop => counts.then_some(GameMode::Coop),
        GameMode::Ladder | GameMode::Practice | GameMode::Conquest | GameMode::Battlegrounds => Some(mode),
    }
}

/// The UTC day `at` (milliseconds) falls in, as `[start, end)` ([[R1483000]]).
pub fn utc_day_bounds(at: i64) -> (i64, i64) {
    let start = at.div_euclid(MS_PER_DAY) * MS_PER_DAY;
    (start, start.saturating_add(MS_PER_DAY))
}

/// A [`TrackGain`] for each shipped set's track that differs from `before` to `after`, in catalog order, each
/// read as [`pay_xp`] reads it ([`held_track`]); levels are those paid in between, `(claimed, claimed']`.
fn track_gains(before: &[SetTrack], after: &[SetTrack]) -> Vec<TrackGain> {
    SHIPPED_SETS
        .iter()
        .filter_map(|set| {
            let (old_xp, old_level, old_claimed) = held_track(before, *set);
            let (xp, level, claimed) = held_track(after, *set);
            ((level, xp, claimed) != (old_level, old_xp, old_claimed)).then(|| TrackGain {
                set_id: set.as_str().to_string(),
                before: TrackPoint::at(old_level, old_xp),
                after: TrackPoint::at(level, xp),
                levels: (old_claimed + 1..=claimed)
                    .map(|level| LevelReached {
                        level,
                        rewards: reward_for_level(level),
                    })
                    .collect(),
            })
        })
        .collect()
}

/// `set`'s track in `tracks` as `(xp, level, levels paid)`: its row's, or its first level with no XP and none
/// paid (§14.7).
fn held_track(tracks: &[SetTrack], set: SetName) -> (i64, i64, i64) {
    tracks
        .iter()
        .find(|track| track.set_id == set.as_str())
        .map(|track| (track.xp, track.level, track.rewards_claimed))
        .unwrap_or((0, SET_TRACK_FIRST_LEVEL, 0))
}

/// What the store holds that a finished game's pay reads: the Jlore its games already paid the account in the
/// UTC day the game ended in, not counting this match's own (R1483000), its set tracks and its quests.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct GameRecords {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub paid_today: i64,
    pub tracks: Vec<SetTrack>,
    pub quests: QuestBook,
    /// [[R3335001]]: the account's Fleet track, with the XP its games paid it today.
    #[serde(default)]
    pub fleet: FleetTrack,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct GamePayout {
    pub economy: GameEconomy,
    /// The writes, in order: the game's Jlore, its XP on every active track and the levels it reached,
    /// its Fleet XP and the levels' rewards (R3335001), the quests that arrived, then each quest's progress
    /// and completion with what it pays.
    pub grants: Vec<LedgerGrant>,
}

/// The tracks after a grant moves one, as the store writes it (a track not yet written starts at its first
/// level).
fn move_track(tracks: &mut Vec<SetTrack>, set_id: &str, xp: i64, levels: i64, rewards: i64) {
    match tracks.iter_mut().find(|track| track.set_id == set_id) {
        Some(track) => {
            track.xp = track.xp.saturating_add(xp);
            track.level = track.level.saturating_add(levels);
            track.rewards_claimed = track.rewards_claimed.saturating_add(rewards);
        }
        None => tracks.push(SetTrack {
            set_id: set_id.to_string(),
            xp,
            level: SET_TRACK_FIRST_LEVEL + levels,
            rewards_claimed: rewards,
        }),
    }
}

/// Pays the levels `(claimed, level]` reached of one track, each once, every row naming `reference`.
fn level_rewards(grants: &mut Vec<LedgerGrant>, set: SetName, claimed: i64, level: i64, reference: &str) {
    for reached in claimed + 1..=level {
        let reward = reward_for_level(reached);
        if reward.jlore != 0 {
            grants.push(LedgerGrant::Jlore {
                delta: reward.jlore,
                cause: Cause::Track,
                reference: Some(reference.to_string()),
            });
        }
        if reward.set_packs != 0 {
            grants.push(LedgerGrant::Inventory {
                item: InventoryItem::SetPack,
                key: set.as_str().to_string(),
                delta: reward.set_packs,
                cause: Cause::Track,
                reference: Some(reference.to_string()),
            });
        }
        if reward.card_tokens != 0 {
            grants.push(LedgerGrant::Inventory {
                item: InventoryItem::CardToken,
                key: String::new(),
                delta: reward.card_tokens,
                cause: Cause::Track,
                reference: Some(reference.to_string()),
            });
        }
    }
}

/// One XP payout onto every active set track (§14.7): a game's or a completed quest's. Every active track
/// gains all of `xp`: the newest set's, active from the start, and every older shipped set with a row, each
/// reaching the levels its XP now stands on and claiming their rewards. One older track unlocks at a time,
/// nearest-older first, once the newest reaches `SET_TRACK_UNLOCK_LEVEL`; it is active from this payout,
/// carrying its XP, and the payout that reaches the unlock level unlocks ([[R1302003]]). `cause` is the track
/// rows' reason (`Track` for a game, `Quest` for a quest); level rewards are always `Track`'s. No XP writes
/// no track row. `tracks` moves as the store's rows will.
fn pay_xp_onto(
    tracks: &mut Vec<SetTrack>,
    grants: &mut Vec<LedgerGrant>,
    xp: i64,
    cause: Cause,
    reference: &str,
) {
    if xp <= 0 {
        return;
    }
    // The tracks as this payout found them: every gate below reads them.
    let found = tracks.clone();
    let held = |set: SetName| held_track(&found, set);
    let newest = newest_shipped_set();
    let mut active: Vec<SetName> = vec![newest];
    active.extend(
        SHIPPED_SETS
            .iter()
            .filter(|set| **set != newest && found.iter().any(|track| track.set_id == set.as_str())),
    );
    for set in &active {
        let (old_xp, old_level, old_claimed) = held(*set);
        let new_level = track_level(old_xp + xp);
        grants.push(LedgerGrant::Track {
            set_id: set.as_str().to_string(),
            xp,
            levels: new_level - old_level,
            rewards: new_level - old_claimed,
            cause,
            reference: Some(reference.to_string()),
        });
        move_track(
            tracks,
            set.as_str(),
            xp,
            new_level - old_level,
            new_level - old_claimed,
        );
        level_rewards(grants, *set, old_claimed, new_level, reference);
    }
    let newest_level = track_level(held(newest).0 + xp);
    if newest_level >= i64::from(SET_TRACK_UNLOCK_LEVEL)
        && let Some(set) = SHIPPED_SETS
            .iter()
            .rev()
            .skip_while(|set| **set != newest)
            .skip(1)
            .find(|set| !found.iter().any(|track| track.set_id == set.as_str()))
    {
        let new_level = track_level(xp);
        grants.push(LedgerGrant::Track {
            set_id: set.as_str().to_string(),
            xp,
            levels: new_level - SET_TRACK_FIRST_LEVEL,
            rewards: new_level,
            cause,
            reference: Some(reference.to_string()),
        });
        move_track(
            tracks,
            set.as_str(),
            xp,
            new_level - SET_TRACK_FIRST_LEVEL,
            new_level,
        );
        level_rewards(grants, *set, 0, new_level, reference);
    }
}

/// A dev tool's or other XP payout onto `tracks` (§14.7, [[R1302003]]): [`pay_xp_onto`]'s writes.
pub fn pay_xp(tracks: &[SetTrack], xp: i64, cause: Cause, reference: &str) -> Vec<LedgerGrant> {
    let mut grants = Vec::new();
    pay_xp_onto(&mut tracks.to_vec(), &mut grants, xp, cause, reference);
    grants
}

pub const STARTING_REWARDS_REFERENCE: &str = "signup";

/// A new account's tracks' first rewards (§14.12, [[R1310000]]): the newest set's track, active from the
/// start, is marked paid through its first level (`SET_TRACK_FIRST_LEVEL`) and that level's
/// [`reward_for_level`] is paid. A track already paid through it writes nothing, so it pays once.
pub fn starting_rewards(tracks: &[SetTrack]) -> Vec<LedgerGrant> {
    let newest = newest_shipped_set();
    let claimed = tracks
        .iter()
        .find(|track| track.set_id == newest.as_str())
        .map_or(0, |track| track.rewards_claimed);
    if claimed >= SET_TRACK_FIRST_LEVEL {
        return Vec::new();
    }
    let mut grants = vec![LedgerGrant::Track {
        set_id: newest.as_str().to_string(),
        xp: 0,
        levels: 0,
        rewards: SET_TRACK_FIRST_LEVEL - claimed,
        cause: Cause::Track,
        reference: Some(STARTING_REWARDS_REFERENCE.to_string()),
    }];
    level_rewards(
        &mut grants,
        newest,
        claimed,
        SET_TRACK_FIRST_LEVEL,
        STARTING_REWARDS_REFERENCE,
    );
    grants
}

/// Completes the quest `def` and pays it onto `tracks`: its row, its Jlore and its XP onto every active track
/// (§14.7).
fn complete_onto(
    tracks: &mut Vec<SetTrack>,
    grants: &mut Vec<LedgerGrant>,
    def: &QuestDef,
    cause: Cause,
    reference: Option<&str>,
    at: i64,
) {
    grants.push(LedgerGrant::Quest {
        quest_id: def.id.clone(),
        change: QuestChange::Completed,
        progress: 0,
        cause,
        reference: reference.map(str::to_string),
        at,
    });
    if def.jlore != 0 {
        grants.push(LedgerGrant::Jlore {
            delta: i64::from(def.jlore),
            cause: Cause::Quest,
            reference: Some(def.id.clone()),
        });
    }
    pay_xp_onto(tracks, grants, quest_xp(def), Cause::Quest, &def.id);
}

/// A dev tool's completion of the held quest `quest_id` (§14.10), or `None` when `quests` does not hold it.
pub fn complete_quest(
    quests: &QuestBook,
    tracks: &[SetTrack],
    quest_id: &str,
    cause: Cause,
    reference: Option<&str>,
    at: i64,
) -> Option<Vec<LedgerGrant>> {
    quests.held.iter().find(|held| held.quest_id == quest_id)?;
    let def = quest_def(quest_id)?;
    let mut grants = Vec::new();
    complete_onto(&mut tracks.to_vec(), &mut grants, def, cause, reference, at);
    Some(grants)
}

/// Pays one finished game's rewards ([[R1302006]]): its Jlore, held to the daily cap ([[R1483000]]), its XP
/// on every active set track ([`pay_xp_onto`]), then moves its quests, which may pay too ([[R1304001]]): the
/// account is topped up at the game's end first (from `seed`), so a quest that fell due as it ended counts
/// it; a quest held with `arrived_at` after the game's end is skipped ([[R1304001]]). A bot's side pays
/// nothing. Each track's gain is read off the tracks before and after the whole payout.
pub fn pay_game(records: &GameRecords, summary: &GameSummary, seed: &str) -> GamePayout {
    if summary.bot {
        return GamePayout::default();
    }
    let mut tracks = records.tracks.clone();
    let mut grants = Vec::new();
    let rate = i64::from(game_jlore(summary.mode, summary.won));
    let jlore = rate.min((JLORE_GAMES_DAILY_CAP - records.paid_today).max(0));
    if jlore != 0 {
        grants.push(LedgerGrant::Jlore {
            delta: jlore,
            cause: Cause::Game,
            reference: Some(summary.match_id.clone()),
        });
    }
    let xp = game_xp(summary.mode, summary.actions, summary.won == Some(true));
    pay_xp_onto(&mut tracks, &mut grants, xp, Cause::Track, &summary.match_id);
    if counts_fleet(summary.mode) {
        grants.extend(pay_fleet(
            &records.fleet,
            &summary.fleet,
            summary.won,
            &summary.match_id,
        ));
    }

    let topped = if counts_quests(summary.mode) {
        top_up_book(&records.quests, seed, summary.at)
    } else {
        QuestTopUp::default()
    };
    grants.extend(topped.grants);
    let mut completed: Vec<&'static QuestDef> = Vec::new();
    for held in &topped.book.held {
        let Some(def) = quest_def(&held.quest_id) else {
            continue;
        };
        if held.arrived_at > summary.at {
            continue;
        }
        let step =
            progress_of(&def.goal, summary.won, &summary.tally).min((def.target - held.progress).max(0));
        if step > 0 {
            grants.push(LedgerGrant::Quest {
                quest_id: def.id.clone(),
                change: QuestChange::Progressed,
                progress: step,
                cause: Cause::Game,
                reference: Some(summary.match_id.clone()),
                at: summary.at,
            });
        }
        if held.progress.saturating_add(step) >= def.target {
            complete_onto(
                &mut tracks,
                &mut grants,
                def,
                Cause::Game,
                Some(&summary.match_id),
                summary.at,
            );
            completed.push(def);
        }
    }
    GamePayout {
        economy: GameEconomy {
            jlore,
            xp,
            jlore_capped: jlore < rate,
            tracks: track_gains(&records.tracks, &tracks),
            quests: completed.into_iter().map(QuestPaid::of).collect(),
        },
        grants,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{QUEST_MAX_HELD, XP_GAME_CAP, XP_PER_ACTION, XP_WIN_BONUS};
    use crate::economy::ledger::HeldQuest;
    use crate::economy::math::total_xp_for_level;
    use crate::economy::quests::{QuestGoal, pool, quest_interval_ms};
    use serde_json::json;

    fn body(action: serde_json::Value) -> ActionBody {
        serde_json::from_value(action).expect("an ActionBody")
    }

    #[test]
    fn r1302004_only_moves_the_player_took_count() {
        for taken in [
            json!({ "type": "mulligan", "keep": [] }),
            json!({ "type": "play", "instanceId": "c1" }),
            json!({ "type": "attack", "attackerId": "c1", "targetId": "c2" }),
            json!({ "type": "switchPosition", "instanceId": "c1" }),
            json!({ "type": "activate", "instanceId": "c1" }),
            json!({ "type": "activatePower", "instanceId": "c1" }),
            json!({ "type": "answer", "choiceId": "q1", "selection": [] }),
            json!({ "type": "offerDraw" }),
            json!({ "type": "answerDraw", "accept": false }),
            json!({ "type": "emote", "emote": "greetings" }),
            json!({ "type": "concede" }),
            json!({ "type": "endTurn" }),
        ] {
            assert!(is_player_action(&body(taken.clone())), "{taken} is a move");
        }
        for not_taken in [
            json!({ "type": "setAutoEndTurn", "enabled": false }),
            json!({ "type": "timeout" }),
            json!({ "type": "disconnectExpired", "player": "p1" }),
            json!({ "type": "ceilingReached" }),
        ] {
            assert!(
                !is_player_action(&body(not_taken.clone())),
                "{not_taken} is no move"
            );
        }
    }

    #[test]
    fn r1302005_a_track_stops_at_its_last_level() {
        let last = i64::from(SET_TRACK_LEVELS);
        let at_last = total_xp_for_level(SET_TRACK_LEVELS);
        assert_eq!(track_level(0), SET_TRACK_FIRST_LEVEL);
        assert_eq!(track_level(at_last - 1), last - 1);
        assert_eq!(track_level(at_last), last);
        assert_eq!(track_level(total_xp_for_level(SET_TRACK_LEVELS + 1)), last);
        assert_eq!(track_level(i64::MAX), last);
    }

    #[test]
    fn xp_counts_actions_and_stops_at_the_cap() {
        assert_eq!(
            game_xp(GameMode::Ladder, 10, false),
            10 * i64::from(XP_PER_ACTION)
        );
        assert_eq!(
            game_xp(GameMode::Ladder, 10, true),
            10 * i64::from(XP_PER_ACTION) + i64::from(XP_WIN_BONUS)
        );
        assert_eq!(
            game_xp(GameMode::Ladder, i64::from(XP_GAME_CAP), true),
            i64::from(XP_GAME_CAP)
        );
        assert_eq!(
            game_xp(GameMode::Ladder, i64::MAX / 2, true),
            i64::from(XP_GAME_CAP)
        );
    }

    #[test]
    fn r1302007_practice_xp_is_the_ladders_times_the_scale_rounded_down() {
        assert_eq!(game_jlore(GameMode::Practice, Some(true)), JLORE_PRACTICE_WIN);
        assert_eq!(game_jlore(GameMode::Practice, Some(false)), JLORE_PRACTICE_LOSS);
        assert_eq!(game_jlore(GameMode::Practice, None), JLORE_PRACTICE_LOSS);
        for (actions, won) in [(0, true), (3, false), (7, true), (i64::MAX, true)] {
            let ladder = game_xp(GameMode::Ladder, actions, won);
            let practice = game_xp(GameMode::Practice, actions, won);
            assert_eq!(practice, (ladder as f64 * XP_PRACTICE_SCALE).floor() as i64);
            assert!(practice <= ladder);
        }
    }

    #[test]
    fn r1502000_each_mode_pays_its_own_rates() {
        for (mode, win, loss) in [
            (GameMode::Unranked, JLORE_UNRANKED_WIN, JLORE_UNRANKED_LOSS),
            (GameMode::Conquest, JLORE_CONQUEST_WIN, JLORE_CONQUEST_LOSS),
            (GameMode::Coop, JLORE_COOP_WIN, JLORE_COOP_LOSS),
        ] {
            assert_eq!(game_jlore(mode, Some(true)), win, "{mode:?} pays its win rate");
            assert_eq!(game_jlore(mode, Some(false)), loss, "{mode:?} pays its loss rate");
            assert_eq!(game_jlore(mode, None), loss, "{mode:?} pays a draw its loss rate");
        }
        for (actions, won) in [(0, true), (3, false), (7, true), (i64::MAX, true)] {
            let ladder = game_xp(GameMode::Ladder, actions, won);
            assert_eq!(game_xp(GameMode::Unranked, actions, won), ladder);
            assert_eq!(game_xp(GameMode::Conquest, actions, won), ladder);
            assert_eq!(
                game_xp(GameMode::Coop, actions, won),
                (ladder as f64 * XP_COOP_SCALE).floor() as i64
            );
        }
    }

    #[test]
    fn r10640000_r10637003_only_an_unranked_or_a_co_op_game_changes_for_a_visitor() {
        let from = VISITOR_GAME_PAYS_FROM_TURN;
        let paid = [
            (GameMode::Unranked, GameMode::Practice),
            (GameMode::Coop, GameMode::Coop),
        ];
        for (mode, at) in paid {
            for reason in [GameOverReason::Concede, GameOverReason::Disconnect] {
                for (turns, pays) in [
                    (0, None),
                    (from - 1, None),
                    (from, Some(at)),
                    (from + 1, Some(at)),
                ] {
                    assert_eq!(
                        visitor_game_mode(mode, reason, turns),
                        pays,
                        "{mode:?}, {reason} at {turns}"
                    );
                }
            }
        }
        for reason in [
            GameOverReason::HeroDeath,
            GameOverReason::DrawAccepted,
            GameOverReason::MatchCeiling,
        ] {
            for (mode, at) in paid {
                for turns in [0, from - 1, from] {
                    assert_eq!(
                        visitor_game_mode(mode, reason, turns),
                        Some(at),
                        "{mode:?}, {reason} at {turns}"
                    );
                }
            }
        }
        for mode in [
            GameMode::Ladder,
            GameMode::Practice,
            GameMode::Conquest,
            GameMode::Battlegrounds,
        ] {
            for turns in [0, from] {
                assert_eq!(
                    visitor_game_mode(mode, GameOverReason::Concede, turns),
                    Some(mode),
                    "{mode:?}"
                );
            }
        }
    }

    #[test]
    fn r9259002_a_battlegrounds_game_pays_the_ladders_jlore_by_its_place_and_xp_by_the_round() {
        let mode = GameMode::Battlegrounds;
        assert_eq!(game_jlore(mode, Some(true)), JLORE_LADDER_WIN);
        assert_eq!(game_jlore(mode, Some(false)), JLORE_LADDER_LOSS);
        let round = i64::from(XP_PER_BATTLEGROUNDS_ROUND);
        for (rounds, xp) in [
            (0, 0),
            (1, round),
            (9, 9 * round),
            (i64::MAX, i64::from(XP_GAME_CAP)),
        ] {
            assert_eq!(game_xp(mode, rounds, true), xp);
            assert_eq!(game_xp(mode, rounds, false), xp, "the place moves no XP");
        }
    }

    #[test]
    fn r9259002_a_battlegrounds_game_shares_the_days_cap_and_moves_no_quest_or_fleet() {
        let def = pool()
            .iter()
            .find(|quest| quest.goal == QuestGoal::PlayGames)
            .expect("a play-games quest");
        let book = QuestBook {
            held: vec![HeldQuest {
                quest_id: def.id.clone(),
                progress: def.target - 1,
                arrived_at: AT - 1,
            }],
            next_due_at: Some(AT - 1),
        };
        let mut win = summary(GameMode::Battlegrounds, Some(true), 9);
        win.fleet = FleetPlay {
            stinkyscape_played: 3,
            ..FleetPlay::default()
        };
        let paid = pay_game(&records(JLORE_GAMES_DAILY_CAP - 5, Vec::new(), book), &win, "s");
        assert_eq!(jlore_of(&paid.grants, Cause::Game), [5]);
        assert_eq!((paid.economy.jlore, paid.economy.jlore_capped), (5, true));
        assert_eq!(paid.economy.xp, game_xp(GameMode::Battlegrounds, 9, true));
        assert!(paid.economy.quests.is_empty());
        for grant in &paid.grants {
            assert!(
                !matches!(
                    grant,
                    LedgerGrant::Quest { .. }
                        | LedgerGrant::QuestDue { .. }
                        | LedgerGrant::Fleet { .. }
                        | LedgerGrant::FleetReward { .. }
                ),
                "{grant:?}"
            );
        }
    }

    #[test]
    fn jlore_pays_the_win_rate_only_for_a_win() {
        assert_eq!(game_jlore(GameMode::Ladder, Some(true)), JLORE_LADDER_WIN);
        assert_eq!(game_jlore(GameMode::Ladder, Some(false)), JLORE_LADDER_LOSS);
        assert_eq!(game_jlore(GameMode::Ladder, None), JLORE_LADDER_LOSS);
    }

    #[test]
    fn the_win_bonus_and_the_cap_shape_the_payout() {
        assert_eq!(game_xp(GameMode::Ladder, 0, true), i64::from(XP_WIN_BONUS));
        assert_eq!(game_xp(GameMode::Ladder, 0, false), 0);
        assert!(game_xp(GameMode::Ladder, 0, true) > game_xp(GameMode::Ladder, 0, false));
        assert_eq!(game_xp(GameMode::Ladder, i64::MAX, false), i64::from(XP_GAME_CAP));
        assert_eq!(game_xp(GameMode::Ladder, i64::MAX, true), i64::from(XP_GAME_CAP));
    }

    #[test]
    fn game_summary_carries_the_seat_the_caller_counted() {
        let summary = GameSummary {
            mode: GameMode::Ladder,
            profile_id: "profile-a".to_string(),
            player: PlayerId::P1,
            won: Some(true),
            actions: 10,
            match_id: "match-1".to_string(),
            at: 42,
            bot: false,
            tally: GameTally::default(),
            proficiency: Vec::new(),
            fleet: FleetPlay::default(),
        };
        assert_eq!(summary.player, PlayerId::P1);
        assert_eq!(summary.won, Some(true));
        assert_eq!(game_jlore(summary.mode, summary.won), JLORE_LADDER_WIN);
        assert_eq!(
            game_xp(summary.mode, summary.actions, summary.won == Some(true)),
            10 * i64::from(XP_PER_ACTION) + i64::from(XP_WIN_BONUS)
        );
    }

    const AT: i64 = 1_700_000_000_000;

    fn summary(mode: GameMode, won: Option<bool>, actions: i64) -> GameSummary {
        GameSummary {
            mode,
            profile_id: "profile-a".to_string(),
            player: PlayerId::P1,
            won,
            actions,
            match_id: "match-1".to_string(),
            at: AT,
            bot: false,
            tally: GameTally::default(),
            proficiency: Vec::new(),
            fleet: FleetPlay::default(),
        }
    }

    fn quiet() -> QuestBook {
        QuestBook {
            held: Vec::new(),
            next_due_at: Some(AT + 1000 * quest_interval_ms()),
        }
    }

    fn records(paid_today: i64, tracks: Vec<SetTrack>, quests: QuestBook) -> GameRecords {
        GameRecords {
            paid_today,
            tracks,
            quests,
            fleet: FleetTrack::default(),
        }
    }

    fn jlore_of(grants: &[LedgerGrant], cause: Cause) -> Vec<i64> {
        grants
            .iter()
            .filter_map(|grant| match grant {
                LedgerGrant::Jlore { delta, cause: at, .. } if *at == cause => Some(*delta),
                _ => None,
            })
            .collect()
    }

    /// R1483000: the game that crosses the day's cap is paid the part that fits, the ones after it no Jlore
    /// and no Jlore row, and its XP is paid in full.
    #[test]
    fn r1483000_the_game_that_crosses_the_cap_is_paid_the_part_that_fits() {
        let win = summary(GameMode::Ladder, Some(true), 10);
        let xp = game_xp(GameMode::Ladder, 10, true);
        let under = pay_game(&records(0, Vec::new(), quiet()), &win, "s");
        assert_eq!(
            jlore_of(&under.grants, Cause::Game),
            [i64::from(JLORE_LADDER_WIN)]
        );
        assert!(!under.economy.jlore_capped);
        let crossing = pay_game(
            &records(JLORE_GAMES_DAILY_CAP - 5, Vec::new(), quiet()),
            &win,
            "s",
        );
        assert_eq!(jlore_of(&crossing.grants, Cause::Game), [5]);
        assert_eq!((crossing.economy.jlore, crossing.economy.jlore_capped), (5, true));
        assert_eq!(crossing.economy.xp, xp);
        let over = pay_game(&records(JLORE_GAMES_DAILY_CAP, Vec::new(), quiet()), &win, "s");
        assert!(jlore_of(&over.grants, Cause::Game).is_empty(), "no Jlore row");
        assert_eq!(
            (over.economy.jlore, over.economy.jlore_capped, over.economy.xp),
            (0, true, xp)
        );
        let past = pay_game(
            &records(JLORE_GAMES_DAILY_CAP + 50, Vec::new(), quiet()),
            &win,
            "s",
        );
        assert!(jlore_of(&past.grants, Cause::Game).is_empty());
        assert_eq!(jlore_of(&over.grants, Cause::Track).first(), Some(&100));
    }

    /// R1302002, R1302005: a game's XP lands on the newest track, each level it reaches paid once, in order.
    #[test]
    fn r1302006_a_game_pays_xp_on_the_newest_track_and_the_levels_it_reaches() {
        let paid = pay_game(
            &records(0, Vec::new(), quiet()),
            &summary(GameMode::Ladder, Some(true), 10),
            "s",
        );
        let newest = newest_shipped_set();
        let xp = game_xp(GameMode::Ladder, 10, true);
        let level = track_level(xp);
        assert!(level >= 2, "the fixture reaches a level");
        let track = paid
            .grants
            .iter()
            .find_map(|grant| match grant {
                LedgerGrant::Track {
                    set_id,
                    xp: gained,
                    levels,
                    rewards,
                    cause,
                    reference,
                } => Some((
                    set_id.as_str(),
                    *gained,
                    *levels,
                    *rewards,
                    *cause,
                    reference.as_deref(),
                )),
                _ => None,
            })
            .expect("a track grant");
        assert_eq!(
            track,
            (
                newest.as_str(),
                xp,
                level - SET_TRACK_FIRST_LEVEL,
                level,
                Cause::Track,
                Some("match-1")
            )
        );
        let mut expected = Vec::new();
        for reached in 1..=level {
            let reward = reward_for_level(reached);
            if reward.jlore != 0 {
                expected.push(("jlore", reward.jlore));
            }
            if reward.set_packs != 0 {
                expected.push(("pack", reward.set_packs));
            }
            if reward.card_tokens != 0 {
                expected.push(("token", reward.card_tokens));
            }
        }
        let rewards: Vec<(&str, i64)> = paid
            .grants
            .iter()
            .filter_map(|grant| match grant {
                LedgerGrant::Jlore {
                    delta,
                    cause: Cause::Track,
                    reference,
                } => {
                    assert_eq!(reference.as_deref(), Some("match-1"));
                    Some(("jlore", *delta))
                }
                LedgerGrant::Inventory {
                    item,
                    delta,
                    cause: Cause::Track,
                    ..
                } => Some((
                    if *item == InventoryItem::SetPack {
                        "pack"
                    } else {
                        "token"
                    },
                    *delta,
                )),
                _ => None,
            })
            .collect();
        assert_eq!(rewards, expected);
        assert_eq!(paid.economy.tracks.len(), 1);
        let gain = &paid.economy.tracks[0];
        assert_eq!(
            (gain.before.level, gain.after.level, gain.after.xp),
            (1, level, xp)
        );
        assert_eq!(gain.levels.len() as i64, level);
    }

    /// R1302003: the payout reaching `SET_TRACK_UNLOCK_LEVEL` unlocks the nearest older track without a row,
    /// one at a time.
    #[test]
    fn r1302003_the_payout_that_reaches_the_unlock_level_unlocks_one_older_track() {
        let newest = newest_shipped_set();
        let older = SHIPPED_SETS
            .iter()
            .rev()
            .skip_while(|set| **set != newest)
            .nth(1)
            .copied()
            .expect("an older shipped set");
        let at_nine = total_xp_for_level(SET_TRACK_UNLOCK_LEVEL - 1);
        let tracks = vec![SetTrack {
            set_id: newest.as_str().to_string(),
            xp: at_nine,
            level: i64::from(SET_TRACK_UNLOCK_LEVEL) - 1,
            rewards_claimed: i64::from(SET_TRACK_UNLOCK_LEVEL) - 1,
        }];
        let xp = total_xp_for_level(SET_TRACK_UNLOCK_LEVEL) - at_nine;
        let grants = pay_xp(&tracks, xp, Cause::Track, "m");
        let unlocked: Vec<(&str, i64, i64, i64)> = grants
            .iter()
            .filter_map(|grant| match grant {
                LedgerGrant::Track {
                    set_id,
                    xp: gained,
                    levels,
                    rewards,
                    ..
                } => Some((set_id.as_str(), *gained, *levels, *rewards)),
                _ => None,
            })
            .collect();
        let older_level = track_level(xp);
        assert_eq!(unlocked.len(), 2, "the newest track and one older");
        assert_eq!(unlocked[0].0, newest.as_str());
        assert_eq!(
            unlocked[1],
            (
                older.as_str(),
                xp,
                older_level - SET_TRACK_FIRST_LEVEL,
                older_level
            )
        );
        let mut both = tracks.clone();
        both.push(SetTrack {
            set_id: older.as_str().to_string(),
            xp: 0,
            level: SET_TRACK_FIRST_LEVEL,
            rewards_claimed: 0,
        });
        let again = pay_xp(&both, xp, Cause::Track, "m");
        let sets: Vec<&str> = again
            .iter()
            .filter_map(|grant| match grant {
                LedgerGrant::Track { set_id, .. } => Some(set_id.as_str()),
                _ => None,
            })
            .collect();
        let next_older = SHIPPED_SETS
            .iter()
            .rev()
            .skip_while(|set| **set != newest)
            .nth(2)
            .copied()
            .expect("a second older shipped set");
        assert_eq!(sets, [newest.as_str(), older.as_str(), next_older.as_str()]);
        assert!(pay_xp(&tracks, 0, Cause::Track, "m").is_empty());
    }

    /// R1302003: whether the payout unlocks an older track reads the newest track with the payout's XP added:
    /// one XP short of the unlock level and one more unlocks, as does the whole paid onto an unwritten track.
    #[test]
    fn r1302003_the_unlock_reads_the_newest_track_with_the_payouts_xp_added() {
        let newest = newest_shipped_set();
        let unlock = total_xp_for_level(SET_TRACK_UNLOCK_LEVEL);
        let short = vec![SetTrack {
            set_id: newest.as_str().to_string(),
            xp: unlock - 1,
            level: i64::from(SET_TRACK_UNLOCK_LEVEL) - 1,
            rewards_claimed: i64::from(SET_TRACK_UNLOCK_LEVEL) - 1,
        }];
        let rows = |grants: &[LedgerGrant]| {
            grants
                .iter()
                .filter(|grant| matches!(grant, LedgerGrant::Track { .. }))
                .count()
        };
        assert_eq!(
            rows(&pay_xp(&short, 1, Cause::Track, "m")),
            2,
            "the newest track and one older"
        );
        assert_eq!(
            rows(&pay_xp(&[], unlock, Cause::Quest, "q")),
            2,
            "the newest track and one older"
        );
    }

    /// R1302003, R1302006: a game that unlocks an older track shows it in its answer from its first level.
    #[test]
    fn r1302003_r1302006_the_answer_shows_the_unlocked_track_at_the_level_its_xp_reached() {
        let newest = newest_shipped_set();
        let older = SHIPPED_SETS
            .iter()
            .rev()
            .skip_while(|set| **set != newest)
            .nth(1)
            .copied()
            .expect("an older shipped set");
        let xp = game_xp(GameMode::Ladder, 10, true);
        let short = total_xp_for_level(SET_TRACK_UNLOCK_LEVEL) - xp;
        let tracks = vec![SetTrack {
            set_id: newest.as_str().to_string(),
            xp: short,
            level: track_level(short),
            rewards_claimed: track_level(short),
        }];
        let paid = pay_game(
            &records(0, tracks, quiet()),
            &summary(GameMode::Ladder, Some(true), 10),
            "s",
        );
        let gain = paid
            .economy
            .tracks
            .iter()
            .find(|gain| gain.set_id == older.as_str())
            .expect("the unlocked track's gain");
        assert_eq!(
            (gain.before.level, gain.after.level, gain.after.xp),
            (SET_TRACK_FIRST_LEVEL, track_level(xp), xp)
        );
        assert_eq!(gain.levels.len() as i64, track_level(xp));
    }

    /// R1304001: a held quest moves by what the game did, never past its target, and pays on completing.
    #[test]
    fn r1304001_a_game_moves_a_held_quest_and_a_completion_pays() {
        let def = pool()
            .iter()
            .find(|quest| quest.goal == QuestGoal::PlayGames)
            .expect("a play-games quest");
        let held = |progress: i64| QuestBook {
            held: vec![HeldQuest {
                quest_id: def.id.clone(),
                progress,
                arrived_at: AT - 1,
            }],
            next_due_at: Some(AT + 1000 * quest_interval_ms()),
        };
        let paid = pay_game(
            &records(0, Vec::new(), held(def.target - 1)),
            &summary(GameMode::Ladder, Some(false), 0),
            "s",
        );
        let quest_rows: Vec<(QuestChange, i64, Cause)> = paid
            .grants
            .iter()
            .filter_map(|grant| match grant {
                LedgerGrant::Quest {
                    change,
                    progress,
                    cause,
                    quest_id,
                    ..
                } => {
                    assert_eq!(*quest_id, def.id);
                    Some((*change, *progress, *cause))
                }
                _ => None,
            })
            .collect();
        assert_eq!(
            quest_rows,
            [
                (QuestChange::Progressed, 1, Cause::Game),
                (QuestChange::Completed, 0, Cause::Game)
            ]
        );
        assert_eq!(jlore_of(&paid.grants, Cause::Quest), [i64::from(def.jlore)]);
        assert_eq!(paid.economy.quests.len(), 1);
        assert_eq!(paid.economy.quests[0].quest_id, def.id);
        let xps: Vec<(i64, Cause)> = paid
            .grants
            .iter()
            .filter_map(|grant| match grant {
                LedgerGrant::Track { xp, cause, .. } => Some((*xp, *cause)),
                _ => None,
            })
            .collect();
        assert_eq!(xps.last(), Some(&(quest_xp(def), Cause::Quest)));
        if def.target > 1 {
            let slower = pay_game(
                &records(0, Vec::new(), held(0)),
                &summary(GameMode::Ladder, Some(false), 0),
                "s",
            );
            assert!(slower.economy.quests.is_empty());
            assert!(slower.grants.iter().all(|grant| !matches!(
                grant,
                LedgerGrant::Quest {
                    change: QuestChange::Completed,
                    ..
                }
            )));
        }
    }

    /// R1304001: the account is topped up at the game's end first.
    #[test]
    fn r1304001_a_quest_due_as_the_game_ended_counts_it() {
        let due = QuestBook {
            held: Vec::new(),
            next_due_at: Some(AT - 1),
        };
        let paid = pay_game(
            &records(0, Vec::new(), due),
            &summary(GameMode::Ladder, Some(true), 3),
            "seed-x",
        );
        let arrivals = paid
            .grants
            .iter()
            .filter(|grant| {
                matches!(
                    grant,
                    LedgerGrant::Quest {
                        change: QuestChange::Arrived,
                        ..
                    }
                )
            })
            .count();
        assert!((1..=QUEST_MAX_HELD).contains(&arrivals));
        assert!(
            paid.grants
                .iter()
                .any(|grant| matches!(grant, LedgerGrant::QuestDue { .. }))
        );
        let mut bot = summary(GameMode::Ladder, Some(true), 3);
        bot.bot = true;
        assert_eq!(
            pay_game(&records(0, Vec::new(), quiet()), &bot, "s"),
            GamePayout::default()
        );
    }

    #[test]
    fn r1304001_a_game_moves_no_quest_that_arrived_after_it_ended() {
        let def = quest_def("win-3").expect("the pool has win-3");
        let book = QuestBook {
            held: vec![HeldQuest {
                quest_id: def.id.clone(),
                progress: 0,
                arrived_at: AT + 1_000,
            }],
            next_due_at: Some(AT + 1000 * quest_interval_ms()),
        };
        let paid = pay_game(
            &records(0, Vec::new(), book),
            &summary(GameMode::Ladder, Some(true), 3),
            "seed-x",
        );
        assert!(
            paid.grants.iter().all(|grant| !matches!(
                grant,
                LedgerGrant::Quest {
                    change: QuestChange::Progressed | QuestChange::Completed,
                    quest_id,
                    ..
                } if quest_id == &def.id
            )),
            "a game that ended at {AT} moved a quest that arrived later: {:?}",
            paid.grants
        );
        assert!(
            paid.economy.quests.is_empty(),
            "no completion is paid: {:?}",
            paid.economy.quests
        );
    }

    /// R1310000: a new account's newest track is marked paid through its first level; a paid one writes
    /// nothing.
    #[test]
    fn r1310000_the_starting_rewards_pay_the_first_level_once() {
        let grants = starting_rewards(&[]);
        let newest = newest_shipped_set();
        assert_eq!(
            grants[0],
            LedgerGrant::Track {
                set_id: newest.as_str().to_string(),
                xp: 0,
                levels: 0,
                rewards: SET_TRACK_FIRST_LEVEL,
                cause: Cause::Track,
                reference: Some(STARTING_REWARDS_REFERENCE.to_string()),
            }
        );
        assert_eq!(
            grants[1],
            LedgerGrant::Jlore {
                delta: reward_for_level(SET_TRACK_FIRST_LEVEL).jlore,
                cause: Cause::Track,
                reference: Some(STARTING_REWARDS_REFERENCE.to_string()),
            }
        );
        let paid = vec![SetTrack {
            set_id: newest.as_str().to_string(),
            xp: 0,
            level: SET_TRACK_FIRST_LEVEL,
            rewards_claimed: SET_TRACK_FIRST_LEVEL,
        }];
        assert!(starting_rewards(&paid).is_empty());
    }

    #[test]
    fn a_completion_pays_a_held_quest_and_only_that() {
        let def = &pool()[0];
        let book = QuestBook {
            held: vec![HeldQuest {
                quest_id: def.id.clone(),
                progress: 0,
                arrived_at: AT,
            }],
            next_due_at: None,
        };
        let grants = complete_quest(&book, &[], &def.id, Cause::Dev, None, AT).expect("a completion");
        assert!(matches!(
            grants[0],
            LedgerGrant::Quest {
                change: QuestChange::Completed,
                cause: Cause::Dev,
                reference: None,
                ..
            }
        ));
        assert_eq!(jlore_of(&grants, Cause::Quest), [i64::from(def.jlore)]);
        assert_eq!(complete_quest(&quiet(), &[], &def.id, Cause::Dev, None, AT), None);
        assert_eq!(complete_quest(&book, &[], "no-such", Cause::Dev, None, AT), None);
    }

    /// R1302005: below the last level a point shows its level's span and the XP to the next; the last
    /// neither.
    #[test]
    fn r1302005_a_track_point_shows_the_next_level_until_the_last() {
        let last = i64::from(SET_TRACK_LEVELS);
        let below = TrackPoint::at(last - 1, total_xp_for_level(SET_TRACK_LEVELS - 1));
        assert!(below.level_xp.is_some() && below.xp_to_next.is_some());
        let at_last = TrackPoint::at(last, total_xp_for_level(SET_TRACK_LEVELS));
        assert_eq!((at_last.level_xp, at_last.xp_to_next), (None, None));
    }

    /// R1483000: the UTC day an instant falls in runs midnight to midnight, before 1970 too.
    #[test]
    fn r1483000_a_utc_day_runs_from_its_midnight_to_the_next() {
        let midnight = 19_000 * MS_PER_DAY;
        let day = (midnight, midnight + MS_PER_DAY);
        assert_eq!(utc_day_bounds(midnight), day);
        assert_eq!(utc_day_bounds(midnight + MS_PER_DAY - 1), day);
        assert_eq!(utc_day_bounds(-1), (-MS_PER_DAY, 0));
    }

    /// R1304001, R1302003: a completed quest's XP lands on the track as the game's own XP left it.
    #[test]
    fn r1304001_a_completed_quests_xp_lands_on_the_track_the_games_xp_moved() {
        let def = pool()
            .iter()
            .find(|quest| quest.goal == QuestGoal::PlayGames)
            .expect("a play-games quest");
        let newest = newest_shipped_set();
        let start_level = SET_TRACK_FIRST_LEVEL + 1;
        let start_xp = total_xp_for_level(2);
        let tracks = vec![SetTrack {
            set_id: newest.as_str().to_string(),
            xp: start_xp,
            level: start_level,
            rewards_claimed: start_level,
        }];
        let book = QuestBook {
            held: vec![HeldQuest {
                quest_id: def.id.clone(),
                progress: def.target - 1,
                arrived_at: AT - 1,
            }],
            next_due_at: Some(AT + 1000 * quest_interval_ms()),
        };
        let paid = pay_game(
            &records(0, tracks, book),
            &summary(GameMode::Ladder, Some(true), 10),
            "s",
        );
        let (game, quest) = (game_xp(GameMode::Ladder, 10, true), quest_xp(def));
        let after_game = track_level(start_xp + game);
        let after_quest = track_level(start_xp + game + quest);
        assert!(
            start_level < after_game && after_game < after_quest,
            "PREMISE: the game and the quest each reach a level"
        );
        let rows: Vec<(i64, i64, i64, Cause)> = paid
            .grants
            .iter()
            .filter_map(|grant| match grant {
                LedgerGrant::Track {
                    set_id,
                    xp,
                    levels,
                    rewards,
                    cause,
                    ..
                } if *set_id == newest.as_str() => Some((*xp, *levels, *rewards, *cause)),
                _ => None,
            })
            .collect();
        assert_eq!(
            rows,
            [
                (
                    game,
                    after_game - start_level,
                    after_game - start_level,
                    Cause::Track
                ),
                (
                    quest,
                    after_quest - after_game,
                    after_quest - after_game,
                    Cause::Quest
                ),
            ]
        );
        let gain = paid
            .economy
            .tracks
            .iter()
            .find(|gain| gain.set_id == newest.as_str())
            .expect("the newest track's gain");
        assert_eq!(
            (gain.before.level, gain.after.level, gain.after.xp),
            (start_level, after_quest, start_xp + game + quest)
        );
        let reached: Vec<i64> = gain.levels.iter().map(|reached| reached.level).collect();
        assert_eq!(reached, (start_level + 1..=after_quest).collect::<Vec<_>>());
    }

    /// R1304001: a game moves a held quest but never past its target; an unmoved quest writes no row.
    #[test]
    fn r1304001_a_quest_moves_no_further_than_its_target_and_one_not_moved_writes_nothing() {
        let attacks = pool()
            .iter()
            .find(|quest| quest.goal == QuestGoal::AttackWithUnits && quest.target > 1)
            .expect("an attacks quest");
        let wins = pool()
            .iter()
            .find(|quest| quest.goal == QuestGoal::WinGames)
            .expect("a wins quest");
        let held = |def: &QuestDef, progress: i64| HeldQuest {
            quest_id: def.id.clone(),
            progress,
            arrived_at: AT - 1,
        };
        let book = QuestBook {
            held: vec![held(attacks, attacks.target - 1), held(wins, 0)],
            next_due_at: Some(AT + 1000 * quest_interval_ms()),
        };
        let mut lost = summary(GameMode::Ladder, Some(false), 0);
        lost.tally.attacks = attacks.target + 5;
        let paid = pay_game(&records(0, Vec::new(), book), &lost, "s");
        let rows: Vec<(&str, QuestChange, i64)> = paid
            .grants
            .iter()
            .filter_map(|grant| match grant {
                LedgerGrant::Quest {
                    quest_id,
                    change,
                    progress,
                    ..
                } => Some((quest_id.as_str(), *change, *progress)),
                _ => None,
            })
            .collect();
        assert_eq!(
            rows,
            [
                (attacks.id.as_str(), QuestChange::Progressed, 1),
                (attacks.id.as_str(), QuestChange::Completed, 0)
            ]
        );
    }
}
