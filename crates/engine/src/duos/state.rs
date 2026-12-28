//! The Duos state (#936 S4) and `duos_create`. All JSON, so a game round-trips and folds exactly (§9.3).

use serde::{Deserialize, Serialize};

use crate::config::{DUOS_HUMAN_TEAM, DUOS_OWN_HEALTH, Handicap, SETUP_TURN};
use crate::state::{
    CreateGameOptions, DuosLife, EngineError, GameState, PlayerState, SetupKind, create_game,
    create_recorded_game,
};
use crate::wire::{
    DUOS_DUELS, DuosCreateOptions, DuosEvent, DuosResult, DuosSeat, DuosTeamRules, PLAYER_IDS, PerPlayerOpt,
    PerTeam, PlayerId,
};

/// A Duos game (S4).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct DuosState {
    pub seed: String,
    /// Two: duel 0 A1 (`p1`) v B1 (`p2`), duel 1 A2 v B2.
    pub duels: Vec<GameState>,
    pub teams: PerTeam<DuosTeam>,
    /// 1-based team round; 0 until all four mulligans resolve (B2).
    pub round: i32,
    /// Per duel: the seat that may act this round (B4).
    pub round_seats: Vec<DuosSeat>,
    /// Per duel: `turn` at the round's start, so a lone move shows as ended (B7).
    pub round_turns: Vec<i32>,
    /// Per duel: the round seat has ended its turn (B5).
    pub ended: Vec<bool>,
    /// Per duel: End turn reached the duel (B5, B7).
    pub end_applied: Vec<bool>,
    /// Per duel: passes the round seat made this round (B19, B22).
    pub passes: Vec<i32>,
    /// Per duel: begun turns no round took (R1168001); a round opens on the first, one past (R456) counting
    /// ended, so each moves once a round (§13.3).
    #[serde(default = "no_turns_begun")]
    pub begun: Vec<Vec<DuosBegunTurn>>,
    /// Each team's open concede offer (B11), awaiting the teammate.
    pub concede_offer: PerTeam<Option<DuosSeat>>,
    pub result: Option<DuosResult>,
    /// R9991001: what the judge decided in the last action.
    #[serde(skip)]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub judged: crate::subsystems::judge::DuosTape,
}

/// A begun turn no round took (R1168001): number and owner.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct DuosBegunTurn {
    pub turn: i32,
    pub player: PlayerId,
}

/// `DuosState.begun` empty, one list per duel.
pub(super) fn no_turns_begun() -> Vec<Vec<DuosBegunTurn>> {
    vec![Vec::new(); DUOS_DUELS]
}

/// A team's rules and shared pool (B12), equal in every duel (B15).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct DuosTeam {
    pub rules: DuosTeamRules,
    pub pool: i32,
}

/// A Duos step's answer, as `ReduceResult`: a refusal has `error` (its message on the wire), the input state,
/// no events.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DuosReduceResult {
    pub state: DuosState,
    pub events: Vec<DuosEvent>,
    #[serde(default, skip_serializing_if = "Option::is_none", with = "refusal_text")]
    pub error: Option<EngineError>,
}

impl DuosReduceResult {
    pub(super) fn refused(state: &DuosState, error: EngineError) -> DuosReduceResult {
        DuosReduceResult {
            state: state.clone(),
            events: Vec::new(),
            error: Some(error),
        }
    }
}

/// `DuosReduceResult.error` as the message alone.
mod refusal_text {
    use serde::{Deserialize, Deserializer, Serializer};

    use crate::state::EngineError;

    pub fn serialize<S: Serializer>(error: &Option<EngineError>, serializer: S) -> Result<S::Ok, S::Error> {
        match error {
            Some(error) => serializer.serialize_some(&error.message),
            None => serializer.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<EngineError>, D::Error> {
        Ok(Option::<String>::deserialize(deserializer)?.map(EngineError::new))
    }
}

/// S4: duel `duel`'s seed, so the duels deal apart.
pub fn duos_duel_seed(seed: &str, duel: usize) -> String {
    format!("{seed}:duel{duel}")
}

/// A Duos game at setup (B1, B12): two `create_game`s (handicaps as given, B30), R82 off (B9), heroes at own
/// HP on the team pool. A Glitch reset (R676) skips this; `duos_seat` restores it. Panics as `create_game`
/// does.
pub fn duos_create(options: &DuosCreateOptions) -> DuosState {
    duos_create_as(options, SetupKind::New)
}

/// R1705003: `duos_create` via `create_recorded_game`, so pre-#1705 EARLIER_DECK_SIZE decks fold as made.
pub fn duos_create_recorded(options: &DuosCreateOptions) -> DuosState {
    duos_create_as(options, SetupKind::Recorded)
}

fn duos_create_as(options: &DuosCreateOptions, kind: SetupKind) -> DuosState {
    let rules = options
        .teams
        .clone()
        .unwrap_or_else(|| PerTeam::new(DUOS_HUMAN_TEAM, DUOS_HUMAN_TEAM));
    let duels: Vec<GameState> = (0..DUOS_DUELS)
        .map(|duel| create_duel(options, &rules, duel, kind))
        .collect();
    DuosState {
        seed: options.seed.clone(),
        duels,
        teams: PerTeam::new(
            DuosTeam {
                rules: rules.a,
                pool: rules.a.pool_health,
            },
            DuosTeam {
                rules: rules.b,
                pool: rules.b.pool_health,
            },
        ),
        round: 0,
        round_seats: (0..DUOS_DUELS)
            .map(|duel| DuosSeat::of(duel, PlayerId::P1))
            .collect(),
        round_turns: vec![SETUP_TURN; DUOS_DUELS],
        ended: vec![false; DUOS_DUELS],
        end_applied: vec![false; DUOS_DUELS],
        passes: vec![0; DUOS_DUELS],
        begun: no_turns_begun(),
        concede_offer: PerTeam::new(None, None),
        result: None,
        judged: Default::default(),
    }
}

/// One duel at setup: team A's seat as `p1`, team B's as `p2`.
fn create_duel(
    options: &DuosCreateOptions,
    rules: &PerTeam<DuosTeamRules>,
    duel: usize,
    kind: SetupKind,
) -> GameState {
    let seats = PLAYER_IDS.map(|player| DuosSeat::of(duel, player));
    let mut handicaps: PerPlayerOpt<Handicap> = PerPlayerOpt::default();
    for seat in seats {
        *handicaps.slot(seat.player()) = options
            .handicaps
            .as_ref()
            .and_then(|handicaps| handicaps.get(seat))
            .copied();
    }
    let dealt: Option<Vec<PlayerId>> = options.dealt.as_ref().and_then(|dealt| {
        let here: Vec<PlayerId> = dealt
            .iter()
            .filter(|seat| seat.duel() == duel)
            .map(|seat| seat.player())
            .collect();
        (!here.is_empty()).then_some(here)
    });
    let duel_options = CreateGameOptions {
        seed: duos_duel_seed(&options.seed, duel),
        decks: (
            options.decks.of(seats[0]).clone(),
            options.decks.of(seats[1]).clone(),
        ),
        catalog: options.catalog.clone(),
        handicaps: Some(handicaps),
        dealt,
        last_boards: None,
        glitch_boards: None,
        // Co-op: no sandbox (R923000), deck mark (R2702000), snapshot (R3049000), set names (R4595000) or
        // format (R6369000).
        sandbox: None,
        deck_marks: None,
        win_rates: None,
        deck_sets: None,
        format: None,
    };
    let mut game = match kind {
        SetupKind::New => create_game(&duel_options),
        SetupKind::Recorded => create_recorded_game(&duel_options),
    };
    for seat in seats {
        let team = rules[seat.team()];
        duos_seat(&mut game.players[seat.player()], &team, team.pool_health);
    }
    game
}

/// B9, B12: make a side a Duos seat: unspent `pool`, starting own HP (R4831000).
pub(super) fn duos_seat(side: &mut PlayerState, rules: &DuosTeamRules, pool: i32) {
    side.auto_end_turn = Some(false);
    side.hero.health = rules.own_health;
    side.duos = Some(DuosLife {
        pool,
        pool_cap: rules.pool_health,
        spent: false,
        // R4831000: absent at the standard own HP, so games hash as before.
        own_start: (rules.own_health != DUOS_OWN_HEALTH).then_some(rules.own_health),
    });
}
