//! SPEC §17.11, Rush battles (#8359): two sides play the same puzzles at the same time, each on a Mixed Rush run
//! (`rush`), and the most solved wins. The battle, its list and its settling (R8359001), a friend's challenge
//! (R8359002), the rated queue and its simulated opponent (R8359003), and the battle rating (R8359004).
//!
//! ```text
//!   POST   /api/puzzles/battles/challenges <- { friendId }      -> 201 { challengeId, expiresAt }   (active)
//!   POST   /api/puzzles/battles/challenges/:id/accept           -> { battleId }                     (active)
//!   POST   /api/puzzles/battles/challenges/:id/decline          -> 204                              (active)
//!   DELETE /api/puzzles/battles/challenges/:id                  -> 204                              (active)
//!   POST   /api/puzzles/battles/queue                           -> { state, battleId }              (active)
//!   DELETE /api/puzzles/battles/queue                           -> 204                              (active)
//!   GET    /api/puzzles/battles/:id
//!     -> { id, kind, state, now, startsAt, deadline, you, opponent, friendId, result, rating }      (active)
//! ```
//!
//! Rows are locked players (by id), battle, runs. A run's own transaction holds its player's lock, so a battle
//! is never settled inside one.

use std::sync::{Arc, Mutex};

use indexmap::IndexMap;
use jackioh_run::puzzle::puzzle_rush_seed;
use jackioh_shared::puzzle::ghost::{
    GhostAnswer, GhostPuzzle, ghost_glicko, ghost_name, ghost_timeline, rate_battle,
};
use serde::Serialize;
use serde_json::{Value, json};

use super::rush::{RushKind, RushRun, allowed, choose, end};
use super::{PuzzleProfile, PuzzleRow, RatingMove, check_stored, ensure_open, uuid_param, whole};
use crate::api::http::{
    ApiError, ApiErrorCode, ApiResult, Req, account_key, caller_of, lock, log_info, log_warn, ok, ok_of,
    rate_limited, str as text_field,
};
use crate::app::{App, now_ms};
use crate::bots::pool::bot_name_filter;
use crate::config::{
    CHALLENGE_TTL_MS, PUZZLE_PLAYER_START_RATING, RUSH_BATTLE_COUNTDOWN_MS, RUSH_BATTLE_MAX_GAP,
    RUSH_BATTLE_PUZZLES, RUSH_BATTLE_STALE_MS, RUSH_BATTLE_START_GAP, RUSH_BATTLE_WAIT_MS, RUSH_GRACE_MS,
    RUSH_STRIKES, RUSH_SWEEP_AFTER_MS, USERNAME_DEFAULT_BASE,
};
use crate::db::store::{Profile, StoreResult, Tx};
use crate::social::friends::are_friends;
use crate::social::live::{push_social, push_social_after};
use crate::social::presence::{Status, standings};
use crate::social::{PlayerRef, created, iso, no_content, not_found, profiles_by_id, refused};
use crate::username::{render_username, username_key};

/// Migration 0127's `rush_battles.kind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BattleKind {
    Friend,
    Rated,
}

impl BattleKind {
    pub fn name(self) -> &'static str {
        match self {
            BattleKind::Friend => "friend",
            BattleKind::Rated => "rated",
        }
    }

    pub fn parse(text: &str) -> Option<BattleKind> {
        [BattleKind::Friend, BattleKind::Rated]
            .into_iter()
            .find(|kind| kind.name() == text)
    }
}

/// Migration 0127's `rush_battles.winner`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Winner {
    A,
    B,
    Draw,
}

impl Winner {
    pub fn name(self) -> &'static str {
        match self {
            Winner::A => "a",
            Winner::B => "b",
            Winner::Draw => "draw",
        }
    }

    pub fn parse(text: &str) -> Option<Winner> {
        [Winner::A, Winner::B, Winner::Draw]
            .into_iter()
            .find(|winner| winner.name() == text)
    }
}

/// R8359000: a simulated opponent, all it will do worked out when the battle was made.
#[derive(Clone, Debug, PartialEq)]
pub struct Ghost {
    pub name: String,
    pub rating: f64,
    pub timeline: Vec<GhostAnswer>,
}

/// A battle's second side; a deleted player is `Player(None)`.
#[derive(Clone, Debug, PartialEq)]
pub enum Rival {
    Player(Option<String>),
    Ghost(Ghost),
}

/// One row of `public.rush_battles`.
#[derive(Clone, Debug, PartialEq)]
pub struct Battle {
    pub id: String,
    pub kind: BattleKind,
    pub seed: String,
    pub puzzles: Vec<String>,
    pub starts_at: i64,
    pub deadline: i64,
    /// A player always; none once deleted.
    pub a: Option<String>,
    pub b: Rival,
    pub settled_at: Option<i64>,
    pub winner: Option<Winner>,
    /// R8359004: each player's battle rating before and after it.
    pub a_move: Option<(f64, f64)>,
    pub b_move: Option<(f64, f64)>,
}

impl Battle {
    /// Its players still there, by id: the order their rows are locked in.
    pub fn players(&self) -> Vec<&String> {
        let b = match &self.b {
            Rival::Player(profile) => profile.as_ref(),
            Rival::Ghost(_) => None,
        };
        let mut players: Vec<&String> = self.a.iter().chain(b).collect();
        players.sort();
        players
    }

    /// Migration 0127's `on delete set null`.
    pub fn forget(&mut self, profile_id: &str) {
        if self.a.as_deref() == Some(profile_id) {
            self.a = None;
        }
        if matches!(&self.b, Rival::Player(Some(id)) if id == profile_id) {
            self.b = Rival::Player(None);
        }
    }

    /// R8359001: whether `at` is past the deadline and its grace, for either side.
    fn lapsed(&self, at: i64) -> bool {
        at > self.deadline + RUSH_GRACE_MS
    }

    fn a_run<'r>(&self, runs: &'r [RushRun]) -> Option<&'r RushRun> {
        run_of(runs, self.a.as_deref())
    }

    /// Side b's tally at `now`; none for a deleted player.
    fn b_tally(&self, runs: &[RushRun], now: i64) -> Option<Tally> {
        match &self.b {
            Rival::Player(profile) => run_of(runs, profile.as_deref()).map(Tally::of_run),
            Rival::Ghost(ghost) => Some(Tally::of_ghost(&ghost.timeline, self.starts_at, now)),
        }
    }

    /// R8359001: whether it may settle at `now`: both sides have ended, or their time is up. A ghost ends by the
    /// clock too, so no early result tells of it.
    fn over(&self, runs: &[RushRun], now: i64) -> bool {
        self.lapsed(now)
            || (runs.iter().all(|run| run.finished_at.is_some())
                && self.b_tally(runs, now).is_none_or(|tally| tally.struck_out()))
    }
}

fn run_of<'r>(runs: &'r [RushRun], profile: Option<&str>) -> Option<&'r RushRun> {
    runs.iter().find(|run| Some(run.profile_id.as_str()) == profile)
}

/// What a side has done so far.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub score: i64,
    pub strikes: i64,
    pub last_solve_at: Option<i64>,
}

impl Tally {
    fn of_run(run: &RushRun) -> Tally {
        Tally {
            score: run.score,
            strikes: run.strikes,
            last_solve_at: run.last_solve_at,
        }
    }

    /// R8359003: the answers of a ghost that `now` has passed, and no other.
    fn of_ghost(timeline: &[GhostAnswer], starts_at: i64, now: i64) -> Tally {
        let mut tally = Tally::default();
        for answer in timeline {
            let at = starts_at + answer.ms;
            if at > now {
                break;
            }
            if answer.solved {
                tally.score += 1;
                tally.last_solve_at = Some(at);
            } else {
                tally.strikes += 1;
            }
        }
        tally
    }

    fn struck_out(&self) -> bool {
        self.strikes >= RUSH_STRIKES
    }
}

/// R8359001: the most solved, then the fewer strikes, then the earlier last solve; else a draw. A side whose
/// player was deleted loses to one that stands.
pub fn winner_of(a: Option<Tally>, b: Option<Tally>) -> Winner {
    let (a, b) = match (a, b) {
        (Some(a), Some(b)) => (a, b),
        (Some(_), None) => return Winner::A,
        (None, Some(_)) => return Winner::B,
        (None, None) => return Winner::Draw,
    };
    let better = b
        .score
        .cmp(&a.score)
        .then(a.strikes.cmp(&b.strikes))
        // Equal scores: neither has a last solve, or both do.
        .then(a.last_solve_at.cmp(&b.last_solve_at));
    match better {
        std::cmp::Ordering::Less => Winner::A,
        std::cmp::Ordering::Greater => Winner::B,
        std::cmp::Ordering::Equal => Winner::Draw,
    }
}

// ---- The battle: its list, its start and its settling (R8359001) ----

/// The Mixed Rush a battle plays, from the pool as it stands: puzzle `k` by the solo Rush's pick (R8358000),
/// never one whose solution a player of it has seen, and one neither attempted where the bucket holds any. The
/// caller holds the players' locks, so none reads a solution between this and their runs' insert.
async fn draw(
    tx: &mut Tx<'_>,
    players: &[String],
    seed: &str,
) -> Result<(Vec<String>, Vec<GhostPuzzle>), ApiError> {
    let mut pool: Option<Vec<super::rush::RushCandidate>> = None;
    for player in players {
        let theirs = tx.rush_candidates(player).await?;
        pool = Some(match pool {
            None => theirs,
            Some(held) => {
                let attempted: IndexMap<String, bool> = theirs
                    .into_iter()
                    .map(|candidate| (candidate.id, candidate.attempted))
                    .collect();
                held.into_iter()
                    .filter_map(|mut candidate| {
                        candidate.attempted |= *attempted.get(&candidate.id)?;
                        Some(candidate)
                    })
                    .collect()
            }
        });
    }
    let pool = pool.unwrap_or_default();
    let mut dealt: Vec<String> = Vec::new();
    let mut rated = Vec::new();
    for k in 0..RUSH_BATTLE_PUZZLES {
        let draw = puzzle_rush_seed(seed, u32::try_from(k).unwrap_or(u32::MAX));
        let Some(chosen) = choose(&pool, &dealt, RushKind::Mixed.aim(k), &draw) else {
            break;
        };
        dealt.push(chosen.id.clone());
        rated.push(GhostPuzzle {
            tier: chosen.tier,
            rating: chosen.rating,
        });
    }
    if dealt.is_empty() {
        return Err(ApiError::new(
            ApiErrorCode::Unavailable,
            "no puzzle is ready for a Rush battle; try again soon",
        ));
    }
    Ok((dealt, rated))
}

/// The battle's puzzle after `last` (the first, for none) that the serve check passes: one retired is skipped,
/// for the other side too. The battle and the first candidate are read in one transaction, committed before the
/// serve check, which may write; only a puzzle passed over costs another.
pub(super) async fn next_puzzle(
    app: &Arc<App>,
    battle: &str,
    last: Option<&String>,
) -> Result<Option<PuzzleRow>, ApiError> {
    let mut tx = app.db.begin(None).await?;
    let Some(held) = tx.battles_get(battle, false).await? else {
        tx.commit().await?;
        return Ok(None);
    };
    let from = last
        .and_then(|last| held.puzzles.iter().position(|id| id == last))
        .map_or(0, |at| at + 1);
    let mut open = Some(tx);
    for id in held.puzzles.iter().skip(from) {
        let mut tx = match open.take() {
            Some(tx) => tx,
            None => app.db.begin(None).await?,
        };
        let row = tx.puzzles_get(id).await?;
        tx.commit().await?;
        let Some(row) = row.filter(|row| row.retired_at.is_none()) else {
            continue;
        };
        if let Some(row) = check_stored(app, row).await? {
            return Ok(Some(row));
        }
    }
    // The list had run out: the battle's read is still open.
    if let Some(tx) = open {
        tx.commit().await?;
    }
    Ok(None)
}

/// The battle the account is playing, its run not over and its time not up.
pub(crate) async fn battle_of(tx: &mut Tx<'_>, profile: &str, now: i64) -> StoreResult<Option<String>> {
    Ok(tx
        .rush_open(profile)
        .await?
        .into_iter()
        .filter(|run| !run.lapsed(now))
        .find_map(|run| run.battle))
}

/// Who a battle is being made for.
enum Pairing {
    /// The challenge it answers, and its two accounts, challenger first.
    Friend {
        challenge: String,
        players: [String; 2],
    },
    Rated([String; 2]),
    /// The player, and the ghost's rating, which is theirs.
    Ghost(String, f64),
}

impl Pairing {
    fn players(&self) -> Vec<String> {
        match self {
            Pairing::Friend { players, .. } | Pairing::Rated(players) => players.to_vec(),
            Pairing::Ghost(player, _) => vec![player.clone()],
        }
    }
}

enum Opened {
    Battle(String),
    /// One of its players is in a battle already.
    Busy,
    /// The challenge was answered, canceled or lapsed, or its two are no longer friends.
    Gone,
}

/// Makes the battle and a run for each player in it, starting `RUSH_BATTLE_COUNTDOWN_MS` after its puzzles are
/// drawn. An account plays one battle at a time (`rush_runs_open_battle_key`), read under the players' locks.
async fn open_battle(app: &Arc<App>, pairing: Pairing) -> Result<Opened, ApiError> {
    let id = uuid::Uuid::new_v4().to_string();
    let seed = uuid::Uuid::new_v4().to_string();
    let mut players = pairing.players();
    let (kind, mut b) = match &pairing {
        Pairing::Friend { players, .. } => (BattleKind::Friend, Rival::Player(Some(players[1].clone()))),
        Pairing::Rated(players) => (BattleKind::Rated, Rival::Player(Some(players[1].clone()))),
        Pairing::Ghost(_, rating) => (
            BattleKind::Rated,
            Rival::Ghost(Ghost {
                name: ghost_username(app, &seed).await?,
                rating: *rating,
                // Worked out below, once the puzzles are drawn.
                timeline: Vec::new(),
            }),
        ),
    };
    let a = players.first().cloned();
    players.sort();

    let mut tx = app.db.begin(None).await?;
    for player in &players {
        let mut row = tx
            .puzzle_profiles_lock(&PuzzleProfile::start(player, now_ms()))
            .await?;
        let now = now_ms();
        for open in tx.rush_open(player).await? {
            if open.battle.is_none() {
                continue;
            }
            if !open.lapsed(now) {
                return Ok(Opened::Busy);
            }
            // Left open past its time: ended here, as a new solo run ends the last.
            if let Some(mut open) = tx.rush_get(&open.id, true).await? {
                let deadline = open.deadline;
                end(&mut tx, &mut row, &mut open, deadline).await?;
            }
        }
    }
    if let Pairing::Friend {
        challenge,
        players: [from, to],
    } = &pairing
    {
        if !are_friends(&mut tx, from, to).await? || !tx.battle_challenges_close(challenge).await? {
            return Ok(Opened::Gone);
        }
        // One the other way is answered by the same battle.
        tx.battle_challenges_close_between(from, to).await?;
    }
    let (puzzles, rated) = draw(&mut tx, &players, &seed).await?;
    if let Rival::Ghost(ghost) = &mut b {
        ghost.timeline = ghost_timeline(
            &seed,
            ghost.rating,
            &rated,
            app.puzzles.rush_ms(),
            usize::try_from(RUSH_STRIKES).unwrap_or(usize::MAX),
        );
    }
    let starts_at = now_ms() + RUSH_BATTLE_COUNTDOWN_MS;
    let battle = Battle {
        id: id.clone(),
        kind,
        seed: seed.clone(),
        puzzles,
        starts_at,
        deadline: starts_at + app.puzzles.rush_ms(),
        a,
        b,
        settled_at: None,
        winner: None,
        a_move: None,
        b_move: None,
    };
    tx.battles_insert(&battle).await?;
    for player in &players {
        tx.rush_insert(&RushRun {
            id: uuid::Uuid::new_v4().to_string(),
            profile_id: player.clone(),
            rush: RushKind::Mixed,
            battle: Some(id.clone()),
            seed: seed.clone(),
            started_at: battle.starts_at,
            deadline: battle.deadline,
            puzzles: Vec::new(),
            served_at: battle.starts_at,
            score: 0,
            strikes: 0,
            last_solve_at: None,
            finished_at: None,
        })
        .await?;
    }
    tx.commit().await?;
    for player in &players {
        app.puzzles.battle_queue.leave(player);
    }
    log_info(
        "puzzles.battle_made",
        json!({ "battle": id, "kind": kind.name(), "players": players }),
    );
    let told: Vec<&str> = players.iter().map(String::as_str).collect();
    push_social(app, &told);
    // R8359002: told again once it lapses, one past the grace, so a player who left drops it.
    push_social_after(app, players, battle.deadline + RUSH_GRACE_MS + 1 - now_ms());
    Ok(Opened::Battle(id))
}

/// R8359000: the name a simulated opponent of a battle of `seed` plays under: one drawn as a ladder bot's is, tagged
/// as a player claiming it now would be, or the default `Player#n` a new account would get now. No account holds it.
pub async fn ghost_username(app: &App, seed: &str) -> Result<String, ApiError> {
    let drawn = ghost_name(seed, &mut |name| bot_name_filter(name));
    let mut tx = app.db.begin(None).await?;
    let name = match drawn {
        Some(base) => {
            let tag = tx
                .profiles_username_tag_for(&uuid::Uuid::new_v4().to_string(), &username_key(&base))
                .await?;
            render_username(&base, tag)
        }
        // Never bare: a default always carries a tag (R1434), so a bare one would mark the ghost.
        None => render_username(
            USERNAME_DEFAULT_BASE,
            Some(tx.profiles_default_username_tag().await?),
        ),
    };
    tx.commit().await?;
    Ok(name)
}

/// R8359001: settles the battle once it is over: ends the runs whose time is up, names the winner and, in a rated
/// one, moves the players' battle ratings. Does nothing while it goes on or, unless `forced`, while an answer
/// that arrived in time is with the judge. A side whose player was deleted leaves it unrated.
async fn settle(app: &App, id: &str, forced: bool) -> StoreResult<()> {
    let mut tx = app.db.begin(None).await?;
    let seen = tx.battles_get(id, false).await?;
    let Some(seen) = seen.filter(|battle| battle.settled_at.is_none()) else {
        return tx.commit().await;
    };
    let mut players: Vec<PuzzleProfile> = Vec::new();
    for player in seen.players() {
        players.push(
            tx.puzzle_profiles_lock(&PuzzleProfile::start(player, now_ms()))
                .await?,
        );
    }
    let Some(mut battle) = tx.battles_get(id, true).await? else {
        return Ok(());
    };
    let mut runs = tx.battles_runs(id, true).await?;
    let now = now_ms();
    let judged = |run: &RushRun| run.finished_at.is_none() && app.puzzles.is_judging(&run.id);
    if battle.settled_at.is_some() || !battle.over(&runs, now) || (!forced && runs.iter().any(judged)) {
        return tx.commit().await;
    }
    for run in &mut runs {
        if let Some(player) = players
            .iter_mut()
            .find(|player| player.profile_id == run.profile_id)
        {
            let deadline = run.deadline;
            end(&mut tx, player, run, deadline).await?;
        }
    }
    let a = battle.a_run(&runs).map(Tally::of_run);
    let b = battle.b_tally(&runs, now);
    let winner = winner_of(a, b);
    if battle.kind == BattleKind::Rated && a.is_some() && b.is_some() {
        rate(&mut battle, &mut players, winner);
        for player in &players {
            tx.puzzle_profiles_put(player).await?;
        }
    }
    battle.settled_at = Some(now);
    battle.winner = Some(winner);
    // R9756000: a lapsed friend battle tells its players whoever settled it, after the commit: a restart
    // between the deadline and the settling still leaves nobody untold. Rated battles stay silent (R8359003),
    // as do battles both sides ended in time (each side was already told alone, R8359002).
    let tell_lapsed_friend = battle.kind == BattleKind::Friend && battle.lapsed(now);
    tx.battles_settle(&battle).await?;
    tx.commit().await?;
    if tell_lapsed_friend {
        let players: Vec<&str> = battle.players().into_iter().map(String::as_str).collect();
        push_social(app, &players);
    }
    log_info(
        "puzzles.battle_settled",
        json!({ "battle": id, "kind": battle.kind.name(), "winner": winner.name() }),
    );
    Ok(())
}

/// R8359004: moves the battle rating of the players, each against the other side's from before the battle.
fn rate(battle: &mut Battle, players: &mut [PuzzleProfile], winner: Winner) {
    let glicko = |id: Option<&str>| {
        players
            .iter()
            .find(|player| Some(player.profile_id.as_str()) == id)
            .map(|player| player.battle)
    };
    let b_id = match &battle.b {
        Rival::Player(id) => id.clone(),
        Rival::Ghost(_) => None,
    };
    let b = match &battle.b {
        Rival::Player(id) => glicko(id.as_deref()),
        Rival::Ghost(ghost) => Some(ghost_glicko(ghost.rating)),
    };
    let Some((a, b)) = glicko(battle.a.as_deref()).zip(b) else {
        return;
    };
    let score = match winner {
        Winner::A => 1.0,
        Winner::Draw => 0.5,
        Winner::B => 0.0,
    };
    let moved = rate_battle(&a, &b, score);
    for player in players {
        let after = if Some(&player.profile_id) == b_id.as_ref() {
            battle.b_move = Some((b.rating, moved.b.rating));
            moved.b
        } else {
            battle.a_move = Some((a.rating, moved.a.rating));
            moved.a
        };
        player.battle = after;
        player.battle_games += 1;
        player.updated_at = now_ms();
    }
}

/// `settle` once a run of the battle ended: the answer that ended it stands whatever comes of it, and a read or
/// the sweep settles it after a failure.
pub(super) async fn settle_after_run(app: &App, id: &str) {
    if let Err(error) = settle(app, id, false).await {
        log_warn(
            "puzzles.battle_settle_failed",
            json!({ "battle": id, "message": error.to_string() }),
        );
    }
}

/// R8359001: settles every battle `RUSH_SWEEP_AFTER_MS` past its grace, and R8359002 deletes the challenges that
/// lapsed. R9756000: the sweep tells the purged challenges' accounts, after the commit and before the settle
/// loop, so one battle's failure costs no challenge its frame. One battle's failure leaves the others settled
/// and is the sweep's.
pub(super) async fn sweep(app: &App) -> StoreResult<()> {
    let now = now_ms();
    let mut tx = app.db.begin(None).await?;
    let purged = tx.battle_challenges_purge(now).await?;
    let due = tx.battles_due(now - RUSH_GRACE_MS - RUSH_SWEEP_AFTER_MS).await?;
    tx.commit().await?;
    let mut told: Vec<String> = Vec::new();
    for row in &purged {
        for id in [&row.from_profile, &row.to_profile] {
            if !told.contains(id) {
                told.push(id.clone());
            }
        }
    }
    if !told.is_empty() {
        let ids: Vec<&str> = told.iter().map(String::as_str).collect();
        push_social(app, &ids);
    }
    let mut failed = None;
    for id in &due {
        if let Err(error) = settle(app, id, true).await {
            failed.get_or_insert(error);
        }
    }
    failed.map_or(Ok(()), Err)
}

/// A side as either player is shown it: the same for a person and a ghost (R8359003).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SideAnswer {
    /// None once its player is deleted.
    name: Option<String>,
    score: i64,
    strikes: i64,
    finished: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct YouAnswer {
    /// Where the caller's answers go: `/api/puzzles/rush/:id`.
    run_id: String,
    #[serde(flatten)]
    side: SideAnswer,
}

/// `GET /api/puzzles/battles/:id`'s answer.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BattleAnswer {
    id: String,
    kind: &'static str,
    /// `playing` (the countdown among it) or `over`, once settled.
    state: &'static str,
    /// The server's clock, which `startsAt` and `deadline` are on.
    now: i64,
    starts_at: i64,
    deadline: i64,
    you: YouAnswer,
    opponent: SideAnswer,
    /// R8361001: the friend a friend battle is with, to challenge again; none in a rated battle, whoever is there.
    friend_id: Option<String>,
    result: Option<&'static str>,
    /// R8359004: the caller's battle rating, whole, over a rated battle.
    rating: Option<RatingMove>,
}

fn no_battle() -> ApiError {
    not_found("no such Rush battle")
}

/// `GET /api/puzzles/battles/:id` (`active`), R8359001: both sides so far, for one of its players; settles it
/// once it is over.
pub async fn get_battle(app: &Arc<App>, req: Req) -> ApiResult {
    ensure_open(app)?;
    let me = caller_of(&req)?.profile.id.clone();
    let id = uuid_param(&req).ok_or_else(no_battle)?;
    let (mut battle, mut runs, mut profiles) = read_battle(app, &id, &me).await?;
    if battle.settled_at.is_none() && battle.over(&runs, now_ms()) {
        settle(app, &id, false).await?;
        (battle, runs, profiles) = read_battle(app, &id, &me).await?;
    }

    let now = now_ms();
    let mine = run_of(&runs, Some(&me)).ok_or_else(no_battle)?;
    let is_a = battle.a.as_deref() == Some(me.as_str());
    let name_of = |id: Option<&String>| id.and_then(|id| profiles.get(id)).map(Profile::username);
    let side = |name: Option<String>, tally: Option<Tally>| {
        let tally = tally.unwrap_or_default();
        SideAnswer {
            name,
            score: tally.score,
            strikes: tally.strikes,
            finished: battle.settled_at.is_some() || tally.struck_out() || battle.lapsed(now),
        }
    };
    let opponent = if is_a {
        let name = match &battle.b {
            Rival::Player(id) => name_of(id.as_ref()),
            Rival::Ghost(ghost) => Some(ghost.name.clone()),
        };
        side(name, battle.b_tally(&runs, now))
    } else {
        side(name_of(battle.a.as_ref()), battle.a_run(&runs).map(Tally::of_run))
    };
    let result = battle.winner.map(|winner| match winner {
        Winner::Draw => "draw",
        Winner::A if is_a => "win",
        Winner::B if !is_a => "win",
        Winner::A | Winner::B => "loss",
    });
    ok_of(&BattleAnswer {
        id: battle.id.clone(),
        kind: battle.kind.name(),
        state: if battle.settled_at.is_some() {
            "over"
        } else {
            "playing"
        },
        now,
        starts_at: battle.starts_at,
        deadline: battle.deadline,
        you: YouAnswer {
            run_id: mine.id.clone(),
            side: side(name_of(Some(&me)), Some(Tally::of_run(mine))),
        },
        opponent,
        friend_id: (battle.kind == BattleKind::Friend)
            .then(|| {
                battle
                    .players()
                    .into_iter()
                    .find(|player| **player != me)
                    .cloned()
            })
            .flatten(),
        result,
        rating: if is_a { battle.a_move } else { battle.b_move }.map(|(before, after)| RatingMove {
            before: whole(before),
            after: whole(after),
        }),
    })
}

/// The battle, its runs and its players' accounts, for a player in it; another's is no battle, and no name is
/// read for them.
async fn read_battle(
    app: &App,
    id: &str,
    me: &str,
) -> Result<(Battle, Vec<RushRun>, IndexMap<String, Profile>), ApiError> {
    let mut tx = app.db.begin(None).await?;
    let battle = tx.battles_get(id, false).await?;
    let runs = tx.battles_runs(id, false).await?;
    let Some(battle) = battle.filter(|battle| battle.players().iter().any(|player| *player == me)) else {
        tx.commit().await?;
        return Err(no_battle());
    };
    let ids: Vec<String> = battle.players().into_iter().cloned().collect();
    let profiles = profiles_by_id(&mut tx, &ids).await?;
    tx.commit().await?;
    Ok((battle, runs, profiles))
}

// ---- Challenging a friend (R8359002) ----

/// One row of `public.rush_battle_challenges`: open while it stands and has not lapsed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BattleChallenge {
    pub id: String,
    pub from_profile: String,
    pub to_profile: String,
    pub created_at: i64,
    pub expires_at: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ChallengeAnswer {
    challenge_id: String,
    from: PlayerRef,
    to: PlayerRef,
    expires_at: String,
}

/// `GET /api/social`'s `rush`: the caller's open challenges to a battle, received and sent, and the battle they
/// are playing. Empty while the puzzles are closed, and then nothing is read.
pub(crate) async fn social_rush(app: &App, tx: &mut Tx<'_>, me: &str, now: i64) -> Result<Value, ApiError> {
    if !app.puzzles.is_open() {
        return Ok(json!({ "incoming": [], "outgoing": [], "battle": null }));
    }
    let open = tx.battle_challenges_of(me, now).await?;
    let named: Vec<String> = open
        .iter()
        .flat_map(|row| [row.from_profile.clone(), row.to_profile.clone()])
        .collect();
    let profiles = profiles_by_id(tx, &named).await?;
    let (incoming, outgoing): (Vec<&BattleChallenge>, Vec<&BattleChallenge>) =
        open.iter().partition(|row| row.to_profile == me);
    let shown = |rows: Vec<&BattleChallenge>| -> Vec<ChallengeAnswer> {
        rows.into_iter()
            .filter_map(|row| {
                Some(ChallengeAnswer {
                    challenge_id: row.id.clone(),
                    from: PlayerRef::of(profiles.get(&row.from_profile)?),
                    to: PlayerRef::of(profiles.get(&row.to_profile)?),
                    expires_at: iso(row.expires_at),
                })
            })
            .collect()
    };
    Ok(json!({
        "incoming": shown(incoming),
        "outgoing": shown(outgoing),
        "battle": battle_of(tx, me, now).await?,
    }))
}

fn no_challenge() -> ApiError {
    not_found("no such challenge")
}

/// B48's refusal of a friend who is not free: in a match, or in a battle.
async fn not_free(
    app: &App,
    tx: &mut Tx<'_>,
    me: &str,
    friend: &Profile,
) -> Result<Option<ApiResult>, ApiError> {
    let status = standings(tx, app, me, std::slice::from_ref(friend))
        .await?
        .get(&friend.id)
        .map(|standing| standing.status);
    Ok(match status {
        Some(Status::Online) if battle_of(tx, &friend.id, now_ms()).await?.is_none() => None,
        Some(Status::Online | Status::InMatch) => {
            Some(refused(409, "busy", "They're playing a game right now."))
        }
        _ => Some(refused(409, "offline", "They're not online.")),
    })
}

/// `POST /api/puzzles/battles/challenges` (`active`), R8359002: the live challenge's checks (B48), and its hourly
/// count.
pub async fn post_challenge(app: &Arc<App>, req: Req) -> ApiResult {
    ensure_open(app)?;
    let me = caller_of(&req)?.profile.id.clone();
    let friend_id = text_field(&req.body, "friendId")?.to_ascii_lowercase();
    let now = now_ms();
    let key = account_key(&me);
    if !app.social.challenges.allow(&key, now) {
        return Err(rate_limited(
            "too many challenges; try again later",
            app.social.challenges.retry_after_ms(&key, now),
        ));
    }
    let mut tx = app.db.begin(Some(&me)).await?;
    let friend = if are_friends(&mut tx, &me, &friend_id).await? {
        tx.profiles_get_by_id(&friend_id).await?
    } else {
        None
    };
    let friend = friend.ok_or_else(|| not_found("that player isn't your friend"))?;
    if let Some(refusal) = not_free(app, &mut tx, &me, &friend).await? {
        return refusal;
    }
    let challenge = BattleChallenge {
        id: uuid::Uuid::new_v4().to_string(),
        from_profile: me.clone(),
        to_profile: friend.id.clone(),
        created_at: now,
        expires_at: now + CHALLENGE_TTL_MS,
    };
    if !tx.battle_challenges_insert(&challenge).await? {
        return refused(409, "already_challenged", "You've already challenged them.");
    }
    tx.commit().await?;
    push_social(app, &[&me, &friend.id]);
    push_social_after(app, vec![me, friend.id], challenge.expires_at - now_ms());
    Ok(created(json!({
        "challengeId": challenge.id,
        "expiresAt": iso(challenge.expires_at),
    })))
}

/// The open challenge the path names, when `mine` says the caller may act on it.
async fn open_challenge(
    app: &App,
    req: &Req,
    me: &str,
    mine: fn(&BattleChallenge) -> &String,
) -> Result<BattleChallenge, ApiError> {
    let id = uuid_param(req).ok_or_else(no_challenge)?;
    let mut tx = app.db.begin(None).await?;
    let challenge = tx.battle_challenges_get(&id).await?;
    tx.commit().await?;
    challenge
        .filter(|row| mine(row) == me && row.expires_at > now_ms())
        .ok_or_else(no_challenge)
}

/// `POST /api/puzzles/battles/challenges/:id/accept` (`active`), R8359002: starts the battle, both players free.
pub async fn post_accept(app: &Arc<App>, req: Req) -> ApiResult {
    ensure_open(app)?;
    let caller = caller_of(&req)?.profile.clone();
    let me = caller.id.clone();
    let challenge = open_challenge(app, &req, &me, |row| &row.to_profile).await?;
    let from = challenge.from_profile.clone();
    let mut tx = app.db.begin(Some(&me)).await?;
    let challenger = tx.profiles_get_by_id(&from).await?.ok_or_else(no_challenge)?;
    if let Some(refusal) = not_free(app, &mut tx, &me, &challenger).await? {
        return refusal;
    }
    let mine = standings(&mut tx, app, &me, std::slice::from_ref(&caller)).await?;
    tx.commit().await?;
    let you_are_busy = || refused(409, "busy", "You're playing a game right now.");
    if mine
        .get(&me)
        .is_some_and(|standing| standing.status == Status::InMatch)
    {
        return you_are_busy();
    }
    let pairing = Pairing::Friend {
        challenge: challenge.id,
        players: [from, me],
    };
    match open_battle(app, pairing).await? {
        Opened::Battle(battle) => Ok(ok(json!({ "battleId": battle }))),
        // The challenger was free a moment ago.
        Opened::Busy => you_are_busy(),
        Opened::Gone => Err(no_challenge()),
    }
}

/// `POST /api/puzzles/battles/challenges/:id/decline` (`active`), by its friend.
pub async fn post_decline(app: &Arc<App>, req: Req) -> ApiResult {
    close(app, &req, |row| &row.to_profile).await
}

/// `DELETE /api/puzzles/battles/challenges/:id` (`active`), by its challenger.
pub async fn delete_challenge(app: &Arc<App>, req: Req) -> ApiResult {
    close(app, &req, |row| &row.from_profile).await
}

async fn close(app: &App, req: &Req, mine: fn(&BattleChallenge) -> &String) -> ApiResult {
    ensure_open(app)?;
    let me = caller_of(req)?.profile.id.clone();
    let challenge = open_challenge(app, req, &me, mine).await?;
    let mut tx = app.db.begin(None).await?;
    let closed = tx.battle_challenges_close(&challenge.id).await?;
    tx.commit().await?;
    if closed {
        push_social(app, &[&challenge.from_profile, &challenge.to_profile]);
    }
    Ok(no_content())
}

// ---- The rated queue (R8359003) ----

#[derive(Clone, Debug, PartialEq)]
struct Waiter {
    rating: f64,
    since: i64,
    heard: i64,
    /// Its battle is being made: it is paired with nobody else meanwhile.
    forming: bool,
}

/// Who waits for a rated battle. In memory: the players keep themselves in it by asking again, so a restart costs
/// them only the wait so far.
#[derive(Default)]
pub struct BattleQueue {
    waiting: Mutex<IndexMap<String, Waiter>>,
}

#[derive(Debug, PartialEq)]
enum Match {
    Wait,
    Pair(String),
    Ghost(f64),
}

/// R8359003: how far apart two ratings may be once one of them has waited `waited` ms.
pub fn battle_gap(waited: i64) -> f64 {
    let share = (waited as f64 / RUSH_BATTLE_WAIT_MS as f64).clamp(0.0, 1.0);
    RUSH_BATTLE_START_GAP + share * (RUSH_BATTLE_MAX_GAP - RUSH_BATTLE_START_GAP)
}

impl BattleQueue {
    fn holds(&self, profile: &str) -> bool {
        lock(&self.waiting).contains_key(profile)
    }

    /// Takes the player out, whatever becomes of them.
    fn leave(&self, profile: &str) {
        lock(&self.waiting).shift_remove(profile);
    }

    /// Takes a waiting player out; false when a battle of theirs is being made.
    fn cancel(&self, profile: &str) -> bool {
        let mut waiting = lock(&self.waiting);
        if waiting.get(profile).is_some_and(|waiter| waiter.forming) {
            return false;
        }
        waiting.shift_remove(profile);
        true
    }

    /// The player asks at `now`: put in or kept in, and paired with the nearest rating in reach, the longest
    /// waiting of two as near; or, once they have waited `RUSH_BATTLE_WAIT_MS`, with a ghost. Whoever is paired is
    /// marked `forming`.
    fn ask(&self, profile: &str, rating: f64, now: i64) -> Match {
        let mut waiting = lock(&self.waiting);
        waiting.retain(|_, waiter| waiter.forming || now - waiter.heard <= RUSH_BATTLE_STALE_MS);
        let me = waiting.entry(profile.to_string()).or_insert(Waiter {
            rating,
            since: now,
            heard: now,
            forming: false,
        });
        me.heard = now;
        if me.forming {
            return Match::Wait;
        }
        me.rating = rating;
        let since = me.since;
        let away = |waiter: &Waiter| (waiter.rating - rating).abs();
        let found = waiting
            .iter()
            .filter(|(id, waiter)| {
                id.as_str() != profile
                    && !waiter.forming
                    && away(waiter) <= battle_gap(now - since.min(waiter.since))
            })
            .min_by(|(_, x), (_, y)| away(x).total_cmp(&away(y)).then(x.since.cmp(&y.since)))
            .map(|(id, _)| id.clone());
        let matched = match found {
            Some(other) => Match::Pair(other),
            None if now - since >= RUSH_BATTLE_WAIT_MS => Match::Ghost(rating),
            None => return Match::Wait,
        };
        for (id, waiter) in waiting.iter_mut() {
            if id == profile || matches!(&matched, Match::Pair(other) if other == id) {
                waiter.forming = true;
            }
        }
        matched
    }

    fn release(&self, profiles: &[String]) {
        let mut waiting = lock(&self.waiting);
        for profile in profiles {
            if let Some(waiter) = waiting.get_mut(profile) {
                waiter.forming = false;
            }
        }
    }
}

/// Lets the paired players wait on when their battle was not made, a dropped request among the ways.
struct Forming<'q> {
    queue: &'q BattleQueue,
    players: Vec<String>,
}

impl Drop for Forming<'_> {
    fn drop(&mut self) {
        self.queue.release(&self.players);
    }
}

/// `POST /api/puzzles/battles/queue`'s answer.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct QueueAnswer {
    state: &'static str,
    battle_id: Option<String>,
}

impl QueueAnswer {
    fn of(battle_id: Option<String>) -> QueueAnswer {
        QueueAnswer {
            state: if battle_id.is_some() { "matched" } else { "waiting" },
            battle_id,
        }
    }
}

/// `POST /api/puzzles/battles/queue` (`active`), R8359003: enters the queue, or stays in it, and answers the
/// battle once there is one; asked again every `RUSH_BATTLE_POLL_MS`.
pub async fn post_queue(app: &Arc<App>, req: Req) -> ApiResult {
    ensure_open(app)?;
    let me = caller_of(&req)?.profile.id.clone();
    let mut tx = app.db.begin(None).await?;
    let playing = battle_of(&mut tx, &me, now_ms()).await?;
    let rating = tx
        .puzzle_profiles_get(&me)
        .await?
        .map_or(PUZZLE_PLAYER_START_RATING, |row| row.battle.rating);
    tx.commit().await?;
    let queue = &app.puzzles.battle_queue;
    if playing.is_some() {
        queue.leave(&me);
        return ok_of(&QueueAnswer::of(playing));
    }
    if !queue.holds(&me) {
        allowed(
            &app.puzzles.rush_starts,
            &me,
            "too many Puzzle Rushes; try again later",
        )?;
    }
    let pairing = match queue.ask(&me, rating, now_ms()) {
        Match::Wait => return ok_of(&QueueAnswer::of(None)),
        // The one who waited longer is side a.
        Match::Pair(other) => Pairing::Rated([other, me]),
        Match::Ghost(rating) => Pairing::Ghost(me, rating),
    };
    let _forming = Forming {
        queue,
        players: pairing.players(),
    };
    ok_of(&QueueAnswer::of(match open_battle(app, pairing).await? {
        Opened::Battle(battle) => Some(battle),
        // Whichever is in a battle is answered it when they next ask.
        Opened::Busy | Opened::Gone => None,
    }))
}

/// `DELETE /api/puzzles/battles/queue` (`active`): leaves the queue; 409 while the caller's battle is being made
/// (R8359003) or is on (R9487000).
pub async fn delete_queue(app: &Arc<App>, req: Req) -> ApiResult {
    ensure_open(app)?;
    let me = caller_of(&req)?.profile.id.clone();
    let starting = || ApiError::new(ApiErrorCode::Conflict, "your Rush battle is starting");
    if !app.puzzles.battle_queue.cancel(&me) {
        return Err(starting());
    }
    // R9487000: read after `cancel`. `open_battle` commits a battle before it takes its players out of the queue,
    // so one the queue paired is refused above or seen here.
    let mut tx = app.db.begin(None).await?;
    let playing = battle_of(&mut tx, &me, now_ms()).await?;
    tx.commit().await?;
    if playing.is_some() {
        return Err(starting());
    }
    Ok(no_content())
}

#[cfg(test)]
mod tests {
    use super::*;

    // #8870, docs/implicit-states.md, state 42 (RB14).
    #[test]
    fn r8359003_a_player_whose_battle_is_being_made_pairs_with_nobody_else_and_cannot_leave() {
        let rating = PUZZLE_PLAYER_START_RATING;
        let queue = BattleQueue::default();
        assert_eq!(queue.ask("ada", rating, 0), Match::Wait);
        assert_eq!(queue.ask("bea", rating, 0), Match::Pair("ada".to_string()));
        assert!(!queue.cancel("ada") && !queue.cancel("bea"));
        assert_eq!(queue.ask("cy", rating, 0), Match::Wait);
        // The battle was not made: both wait on, and may leave.
        queue.release(&["ada".to_string(), "bea".to_string()]);
        assert!(queue.cancel("ada"));
        assert_eq!(queue.ask("cy", rating, 0), Match::Pair("bea".to_string()));
    }
}
