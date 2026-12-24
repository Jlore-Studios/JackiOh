//! `cargo jackioh arena`: the training arena (SURFACE §14.2; training/README.md). A referee holds the true
//! state and plays seeded games between two agents, each seeing only `redact(state, seat)` (R185): `self`
//! (this build's AI), `random` (SPEC §10.7's random policy, the gates' baseline) or `bin:<path>` (another
//! build's AI, spawned as `<path> agent`, SURFACE §14.1).
//!
//! At skill `s` (R747000) an AI decision follows the agent with chance `s`, else is the skill miss
//! (R2214000), rolled on the seat's own stream. A paired series (`--paired`, R850000) plays each deal twice
//! with the seats swapped; `--set improve-dev` is the improve lane's dev set (R850001). No base may name a
//! training gate's own seeds (`<lane>` or `<lane>:…`). Each deck is `build_ai_deck` minus its agent's shadow
//! ban (R186), Easy both (R180), by one rule (R976000). Fallbacks and caught search panics are counted per
//! seat (R1489000). A game is a function of its seed and agents, whatever the thread count.
//!
//! Each finished game leaves one `GameRecord` (R376, R378) on a JSONL line in `<--out>/<date>.jsonl`, else
//! `$JACKIOH_TRAINING_OUT/<date>.jsonl`, else stdout; a tally closes the duel lines with agent `a`'s share
//! of games won and its 95% Wilson interval (a paired series adds its edge). `--forks` hands the trunk to
//! `crate::fork_screen` (R4397000): control on both seats, candidate probed at each decision, each fork
//! played out both ways.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Mutex, Once, mpsc};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Context, anyhow, bail};
use jackioh_ai::{
    AI_GATE_BUDGET, AI_SKILL_MAX, AI_SKILL_MIN, AiDeckOptions, Decision, DecisionReason, NodeCounter,
    RejectedAction, SearchBudget, SimPanic, build_ai_deck, create_tally_counter, plays_best, random_action,
    redact, skill_miss_action_counted,
};
use jackioh_engine::{
    AI_DIFFICULTY, Action, ActionBody, CreateGameOptions, DEV_RECORD_ID_PREFIX, FoldArgs, Format, GameRecord,
    GameResult, GameState, PerPlayer, PlayerId, RecordBuild, Rng, STATS_INTERVAL_Z, Winner, begin_game,
    create_game, fold, hash_state, legal_actions, reduce, seat_to_act, subsystems, summarize_game,
};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::agent::{self, AgentInfo, InfoAnswer};
use crate::fork_screen::{
    FORK_SAVE_VERSION, SaveHeader, append_save_line, check_header, create_save, heal_save, info_of,
    parse_save_lines, plan_missing, split_save,
};
use crate::gate::MS_PER_SECOND;
use crate::patches::utc_date_of;

/// The referee's ceiling on actions in one game; the engine's turn cap (R2) ends every real game first.
const ARENA_MAX_ACTIONS: usize = 3000;

/// R1006007: the words each settle cap of the engine panics with (§10.3, R283) when a board runs to it.
pub(crate) const UNSETTLED_PANIC: &str = "did not settle";

thread_local! {
    /// R1006007: set on a `watch_unsettled` thread; tells its watcher of an `UNSETTLED_PANIC` panic.
    static UNSETTLED: RefCell<Option<Box<dyn Fn()>>> = const { RefCell::new(None) };
}

/// R1006007: a panic hook in front of the one in place (which still prints every panic) that tells a
/// watched thread's watcher of each `UNSETTLED_PANIC` panic, caught or not: the AI's search catches them.
fn tell_unsettled_panics() {
    static HOOK: Once = Once::new();
    HOOK.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if info
                .payload_as_str()
                .is_some_and(|message| message.contains(UNSETTLED_PANIC))
            {
                UNSETTLED.with(|tell| {
                    if let Some(tell) = &*tell.borrow() {
                        tell();
                    }
                });
            }
            previous(info);
        }));
    });
}

/// R1006007: `work` on a thread of its own: its value, or `None` at its first `UNSETTLED_PANIC` panic,
/// caught or not (a capped loop can take minutes, and the search may hit it on every determinization).
pub(crate) fn watch_unsettled<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    tell_unsettled_panics();
    let (sender, receiver) = mpsc::channel::<Option<T>>();
    let tell = sender.clone();
    std::thread::spawn(move || {
        UNSETTLED.with(|cell| {
            *cell.borrow_mut() = Some(Box::new(move || {
                let _ = tell.send(None);
            }))
        });
        let _ = sender.send(Some(work()));
    });
    receiver.recv().ok().flatten()
}

/// The directory game records go to when `--out` names none (SURFACE §14.2).
pub(crate) const TRAINING_OUT_ENV: &str = "JACKIOH_TRAINING_OUT";

const DUEL_PERCENTILE: f64 = 0.95;

/// R850001: the fewest games a screen plays, and its default when `--games` names none: 200 deals twice.
pub(crate) const SCREEN_GAMES: i32 = 400;

/// R4319000: a screen with fewer decided deals than this is `inconclusive: true`: at 20 the keep rule keeps
/// a change that wins 15 of them.
pub(crate) const SCREEN_MIN_DECIDED: usize = 20;

/// R4319000: the most games a screen with `--extend` plays: the promotion gate's own maximum.
pub(crate) const SCREEN_MAX_GAMES: i32 = 2000;

/// R4319000: the deals each `--extend` batch after the first plays (200 games).
pub(crate) const SCREEN_EXTEND_DEALS: i32 = 100;

#[derive(clap::Args)]
pub struct Args {
    /// Agent a: self | random | bin:<path>. It sits p1 on odd games and p2 on even ones.
    #[arg(long, value_parser = parse_agent)]
    pub a: AgentSpec,
    /// Agent b: self | random | bin:<path>.
    #[arg(long, value_parser = parse_agent)]
    pub b: AgentSpec,
    /// Games to play: 1..=N. A seed set plays `SCREEN_GAMES` (400) unless this says more.
    #[arg(long)]
    pub games: Option<i32>,
    /// The seed base: game n's seed is `<base>:<n>`, or deal d's `<base>:<d>` when paired. Never a
    /// training gate's own (`improve`, `unban`, or either followed by `:`).
    #[arg(long, conflicts_with = "set", required_unless_present = "set")]
    pub seed: Option<String>,
    /// R850001: a fixed seed set to screen on, played paired.
    #[arg(long, value_enum)]
    pub set: Option<SeedSet>,
    /// R6368000: deal each game's decks from this format's sets, on `--seed`'s games; refused with
    /// `--set`, whose dev-set deals stay all-shipped.
    #[arg(long, value_parser = format_name, conflicts_with = "set")]
    pub format: Option<Format>,
    /// R850000: play each deal twice with the seats swapped (an even number of games).
    #[arg(long)]
    pub paired: bool,
    /// R4319000: on a screen (`--set`), keep playing in batches of `SCREEN_EXTEND_DEALS` deals
    /// until `SCREEN_MIN_DECIDED` deals are decided or `SCREEN_MAX_GAMES` games are played.
    #[arg(long)]
    pub extend: bool,
    /// R4397000: the fork screen: each deal of the set once with the control on both seats, the
    /// candidate asked each decision until the game's fork cap, each fork played out both ways.
    /// Needs `--set improve-dev`; the candidate is probed at full skill, so `--a-skill` stays 1.
    #[arg(long)]
    pub forks: bool,
    /// R4607000: the run's save file: without it a screen behaves as today; with it
    /// each finished deal is appended as one JSON line (after one header line) as soon as it is
    /// done, and running the same command again plays only the deals still missing. The fork
    /// screen's save file is its record store, so it takes no `--out`; the deal screen files
    /// records as today.
    #[arg(long)]
    pub save: Option<PathBuf>,
    /// The directory the game records go to (`<dir>/<date>.jsonl`); default `$JACKIOH_TRAINING_OUT`,
    /// else stdout.
    #[arg(long)]
    pub out: Option<PathBuf>,
    /// R747000: agent a's skill in [0, 1], the chance each decision follows its AI, the rest the skill
    /// miss (R2214000). 1 plays the AI as it is. Not for `random`.
    #[arg(long, default_value_t = AI_SKILL_MAX)]
    pub a_skill: f64,
    /// R747000: agent b's skill, as `--a-skill`.
    #[arg(long, default_value_t = AI_SKILL_MAX)]
    pub b_skill: f64,
}

/// R850001: the fixed seed sets a screen plays, each paired.
#[derive(clap::ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeedSet {
    /// The improve lane's dev set: deal `d` is `improve-dev:<d>`.
    ImproveDev,
}

impl SeedSet {
    /// The set's seed base.
    pub(crate) fn base(self) -> &'static str {
        match self {
            SeedSet::ImproveDev => "improve-dev",
        }
    }
}

/// The retired training lanes (#4701, #4702): their hold-out deals `<lane>:<tree>:<d>` are in
/// `training/history/`, so no run plays a base naming one (R850001, R1006002).
const GATE_LANES: [&str; 3] = ["improve", "unban", "learn"];

/// R850001: whether a seed base names a training gate's seeds, a lane's name alone or followed by `:`.
pub(crate) fn is_gate_seed_base(base: &str) -> bool {
    GATE_LANES.into_iter().any(|lane| {
        base.strip_prefix(lane)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(':'))
    })
}

/// The series `args` name: seed base, whether paired, games. A seed set is always paired and plays at least
/// `SCREEN_GAMES`; a gate's seeds are refused (R850001), as is an odd paired count.
fn series(args: &Args) -> anyhow::Result<(String, bool, i32)> {
    if args.extend && args.set.is_none() {
        bail!("arena: --extend screens a seed set, so it needs --set improve-dev");
    }
    let (base, paired, games) = match (args.set, &args.seed) {
        (Some(set), _) => {
            let games = args.games.unwrap_or(SCREEN_GAMES);
            if games < SCREEN_GAMES {
                bail!(
                    "arena: a screen on a seed set plays at least {SCREEN_GAMES} games, not {games} \
                     (R850001); a quick look plays a base of your own (--seed, --paired)"
                );
            }
            (set.base().to_string(), true, games)
        }
        (None, Some(seed)) => {
            if is_gate_seed_base(seed) {
                bail!(
                    "arena: the seed base \"{seed}\" names a training gate's hold-out seeds, which no \
                     screen plays (R850001): screen on `--set improve-dev`, or on a base of your own"
                );
            }
            let Some(games) = args.games else {
                bail!("arena: a seed base needs --games");
            };
            (seed.clone(), args.paired, games)
        }
        (None, None) => bail!("arena: name a seed set (--set) or a seed base (--seed)"),
    };
    if games < 1 {
        bail!("arena: --games must be at least 1, not {games}");
    }
    if paired && games % 2 != 0 {
        bail!("arena: a paired series plays each deal twice, so its games are even, not {games}");
    }
    Ok((base, paired, games))
}

/// Who plays a seat (SURFACE §14.2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AgentSpec {
    /// This build's AI.
    SelfAi,
    /// SPEC §10.7's random policy.
    Random,
    /// Another build's AI: `<path> agent`.
    Bin(PathBuf),
}

/// clap's parser for `--a`/`--b`. A leading `~/` in a `bin:` path reads as `$HOME/` (no shell expands it).
fn parse_agent(text: &str) -> Result<AgentSpec, String> {
    match text {
        "self" => Ok(AgentSpec::SelfAi),
        "random" => Ok(AgentSpec::Random),
        _ => match text.strip_prefix("bin:") {
            Some(path) if !path.is_empty() => Ok(AgentSpec::Bin(expand_home(path))),
            _ => Err(format!("an agent is self, random or bin:<path>, not \"{text}\"")),
        },
    }
}

fn expand_home(path: &str) -> PathBuf {
    match (path.strip_prefix("~/"), std::env::var_os("HOME")) {
        (Some(rest), Some(home)) => PathBuf::from(home).join(rest),
        _ => PathBuf::from(path),
    }
}

/// `cargo jackioh arena --format <name>`: one of the formats `Format::ALL` names, as `stats.rs`'s
/// `one_of` reads its filters (R6368000).
fn format_name(raw: &str) -> Result<Format, String> {
    if let Some(found) = Format::ALL.iter().find(|format| format.as_str() == raw) {
        return Ok(*found);
    }
    let names: Vec<&str> = Format::ALL.iter().map(|format| format.as_str()).collect();
    Err(format!("must be one of {}", names.join(", ")))
}

/// An agent ready to play, with the label its records carry and the shadow ban (R186) its seats' decks omit.
#[derive(Clone, Debug)]
pub(crate) struct Entrant {
    pub spec: AgentSpec,
    pub label: String,
    /// The agent's generation (SURFACE §14.3); `None` for `random`, which is no generation of the AI.
    pub generation: Option<i64>,
    pub lane: Option<String>,
    pub shadow_ban: Vec<String>,
    /// R747000: the chance each decision follows the agent's AI; `AI_SKILL_MAX` for `random`, which
    /// has none.
    pub skill: f64,
}

/// R747000: a skill is in `AI_SKILL_MIN..=AI_SKILL_MAX`; a NaN is outside it.
fn check_skill(skill: f64) -> anyhow::Result<()> {
    if !(AI_SKILL_MIN..=AI_SKILL_MAX).contains(&skill) {
        bail!("arena: a skill is between {AI_SKILL_MIN} and {AI_SKILL_MAX}, not {skill}");
    }
    Ok(())
}

/// R747000: `entrant` at `skill`. A skill short of full is part of the label (`self-s0.5`), so records of
/// games at different skills, which share seeds, stay separate (R378).
pub(crate) fn entrant_at(spec: &AgentSpec, skill: f64) -> anyhow::Result<Entrant> {
    check_skill(skill)?;
    let mut ready = match spec {
        AgentSpec::Bin(path) => {
            let answer = query_info(path)?;
            check_own_miss(path, &answer, skill)?;
            bin_entrant(spec, answer.info)
        }
        _ => entrant(spec)?,
    };
    if skill < AI_SKILL_MAX {
        if *spec == AgentSpec::Random {
            bail!("arena: random plays no AI decision, so it has no skill to set");
        }
        ready.skill = skill;
        ready.label = format!("{}-s{skill}", ready.label);
    }
    Ok(ready)
}

/// Readies an agent: `self` reads this build, `bin:` asks the binary (`info`), `random` is dealt this
/// build's shadow ban, as the gates deal the baseline's seat.
pub(crate) fn entrant(spec: &AgentSpec) -> anyhow::Result<Entrant> {
    match spec {
        AgentSpec::SelfAi => {
            let info = agent::own_info();
            Ok(Entrant {
                spec: spec.clone(),
                label: "self".to_string(),
                generation: Some(info.generation),
                lane: Some(info.lane),
                shadow_ban: info.shadow_ban,
                skill: AI_SKILL_MAX,
            })
        }
        AgentSpec::Random => Ok(Entrant {
            spec: spec.clone(),
            label: "random".to_string(),
            generation: None,
            lane: None,
            shadow_ban: agent::own_info().shadow_ban,
            skill: AI_SKILL_MAX,
        }),
        AgentSpec::Bin(path) => Ok(bin_entrant(spec, query_info(path)?.info)),
    }
}

fn bin_entrant(spec: &AgentSpec, info: AgentInfo) -> Entrant {
    Entrant {
        spec: spec.clone(),
        label: format!("bin-gen{}", info.generation),
        generation: Some(info.generation),
        lane: Some(info.lane),
        shadow_ban: info.shadow_ban,
        skill: AI_SKILL_MAX,
    }
}

/// R7673000: below full skill a `bin:` seat's misses are its own build's, so a build without `miss`
/// is refused before a game starts.
fn check_own_miss(path: &Path, answer: &InfoAnswer, skill: f64) -> anyhow::Result<()> {
    if skill < AI_SKILL_MAX && !answer.skill_miss {
        bail!(
            "arena: {} has no `miss` op, so it cannot play skill {skill} (R7673000); rebuild it from a later main",
            path.display()
        );
    }
    Ok(())
}

pub(crate) fn query_info(path: &Path) -> anyhow::Result<InfoAnswer> {
    let mut bin = BinAgent::spawn(path)?;
    let answer = bin.call(&json!({ "op": "info" }))?;
    bin.quit();
    if let Some(error) = answer.get("error") {
        bail!("{}: info answered an error: {error}", path.display());
    }
    serde_json::from_value(answer)
        .with_context(|| format!("{}: info's answer is not an AgentInfo", path.display()))
}

#[derive(Clone, Debug)]
pub(crate) struct ArenaGame {
    /// 1-based, as `gameConfig` numbers a gate's games.
    pub n: i32,
    pub seed: String,
    pub decks: (Vec<String>, Vec<String>),
    pub seats: PerPlayer<AgentSpec>,
    /// R747000: each seat's skill, from its agent's.
    pub skills: PerPlayer<f64>,
    /// Where agent `a` sits.
    pub a_seat: PlayerId,
    /// The agents' labels, a's then b's, for the records.
    pub labels: (String, String),
    /// R850000: whether the game is one of a deal's two, which share its seed.
    pub paired: bool,
    /// R6368000: the format the decks were dealt from; `None` deals from every shipped set.
    pub format: Option<Format>,
    /// R1006005: the most actions one turn may take before the game ends without a result; `None` for
    /// only `ARENA_MAX_ACTIONS` (the arena's and the gates').
    pub turn_actions: Option<usize>,
    /// R1006007: whether a decision whose search ran a board to a settle cap ends the game without a
    /// result (self-play's); the arena's and the gates' play on.
    pub stop_unsettled: bool,
    /// R1489000: the budget a `self` seat decides at: `AI_GATE_BUDGET`, the browser's, but a test's
    /// starves it. A `bin:` agent decides at its own build's.
    pub self_budget: SearchBudget,
}

/// The budget a test decides at when it plays whole games to prove how one is dealt, seated, replayed or
/// filed: `AI_GATE_BUDGET` at about a quarter of its nodes and one determinization (60 nodes falls back,
/// R1489000; 80 files clean). Also `run-sim --budget tiny`'s.
pub(crate) const TEST_BUDGET: SearchBudget = SearchBudget {
    nodes: 150,
    lethal_nodes: 40,
    determinizations: 1,
    ..AI_GATE_BUDGET
};

/// What a game came to.
#[derive(Clone, Debug)]
pub(crate) struct ArenaOutcome {
    pub game: ArenaGame,
    /// `None` when the action ceiling was hit or a controller threw.
    pub result: Option<GameResult>,
    pub log: Vec<Action>,
    /// `hash_state` of the final state.
    pub hash: String,
    pub turns: i32,
    pub rejected: Vec<RejectedAction>,
    pub thrown: Vec<String>,
    /// Each seat's fallbacks: "no move" answers replaced by the random policy on the seat's stream, and AI
    /// decisions off the fallback path (`DecisionReason::Fallback`, R1489000).
    pub fallbacks: PerPlayer<i32>,
    /// R1489000: each seat's AI `stats.sim_panics`, summed; a `bin:` seat's as its verbose answers tell.
    /// R7672000: with the panics its skill miss's one-ply probes caught.
    pub sim_panics: PerPlayer<usize>,
    /// The first that kept its message (a `self` seat's, or any seat's skill miss), by seat.
    pub first_sim_panic: Option<SimPanic>,
    /// R7673000: each seat's decisions its skill roll gave to the skill miss.
    pub misses: PerPlayer<usize>,
    /// Each seat's decision times, in milliseconds.
    pub times: PerPlayer<Vec<f64>>,
}

impl ArenaOutcome {
    pub(crate) fn drawn(&self) -> bool {
        matches!(self.result, Some(result) if result.winner == Winner::Draw)
    }

    /// R1489000: what either seat's AI did off its own path, p1 first: refused actions, fallbacks and
    /// caught search panics, each naming the seat. Empty when none.
    pub(crate) fn faults(&self) -> Vec<String> {
        let mut faults = Vec::new();
        for seat in [PlayerId::P1, PlayerId::P2] {
            let refused = self
                .rejected
                .iter()
                .filter(|rejected| rejected.seat == seat)
                .count();
            if refused > 0 {
                faults.push(format!("{}: {refused} refused actions", seat.as_str()));
            }
            if self.fallbacks[seat] > 0 {
                faults.push(format!("{}: {} fallbacks", seat.as_str(), self.fallbacks[seat]));
            }
            if self.sim_panics[seat] > 0 {
                let first = match &self.first_sim_panic {
                    Some(first) if first.seat == seat => format!(", the first: {}", first.message),
                    _ => String::new(),
                };
                faults.push(format!(
                    "{}: {} search panics{first}",
                    seat.as_str(),
                    self.sim_panics[seat]
                ));
            }
        }
        faults
    }
}

pub(crate) fn won_by(result: Option<GameResult>, seat: PlayerId) -> bool {
    matches!(result, Some(result) if result.winner == Winner::from(seat))
}

/// R850000: the deal game `n` of a paired series plays, 1-based: games `2d − 1` and `2d` are deal `d`.
pub(crate) fn deal_of(n: i32) -> i32 {
    (n + 1) / 2
}

/// Games 1..=games between `a` and `b`, game `n` on `seed_of(n)`, or when `paired` `seed_of(deal_of(n))`
/// (R850000). Decks are built before any game, so an unbuildable deck fails the run.
pub(crate) fn setups(
    a: &Entrant,
    b: &Entrant,
    games: i32,
    paired: bool,
    seed_of: impl Fn(i32) -> String,
    format: Option<Format>,
) -> anyhow::Result<Vec<ArenaGame>> {
    let mut out = Vec::new();
    for n in 1..=games {
        let seed = seed_of(if paired { deal_of(n) } else { n });
        out.push(game_setup(seed, n, paired, a, b, format)?);
    }
    Ok(out)
}

/// Game `n` on `seed`: agent `a` sits p1 on odd `n`, and each seat's deck omits its own agent's shadow ban.
pub(crate) fn game_setup(
    seed: String,
    n: i32,
    paired: bool,
    a: &Entrant,
    b: &Entrant,
    format: Option<Format>,
) -> anyhow::Result<ArenaGame> {
    let a_seat = if n % 2 == 1 { PlayerId::P1 } else { PlayerId::P2 };
    let (p1, p2) = if a_seat == PlayerId::P1 { (a, b) } else { (b, a) };
    let decks = (
        deck_for(&seed, PlayerId::P1, p1, format)?,
        deck_for(&seed, PlayerId::P2, p2, format)?,
    );
    Ok(ArenaGame {
        n,
        seed,
        decks,
        seats: PerPlayer::new(p1.spec.clone(), p2.spec.clone()),
        skills: PerPlayer::new(p1.skill, p2.skill),
        a_seat,
        labels: (a.label.clone(), b.label.clone()),
        paired,
        format,
        turn_actions: None,
        stop_unsettled: false,
        self_budget: AI_GATE_BUDGET,
    })
}

/// A seat's deck: `buildAiDeck` seeded `<seed>:deck:<seat>` at Easy's resources (R180: no handicap), over
/// all three sets (R184, R380), or the format's when one is named (R6368000), minus the entrant's shadow
/// ban; both seats by one rule (R976000).
fn deck_for(
    seed: &str,
    seat: PlayerId,
    entrant: &Entrant,
    format: Option<Format>,
) -> anyhow::Result<Vec<String>> {
    let handicap = AI_DIFFICULTY.easy;
    let mut rng = Rng::new(&format!("{seed}:deck:{}", seat.as_str()), 0);
    let options = AiDeckOptions {
        banned: Some(entrant.shadow_ban.clone()),
        mana_cap: Some(handicap.mana_cap),
        format,
        ..Default::default()
    };
    catch_unwind(AssertUnwindSafe(|| {
        build_ai_deck(&mut rng, handicap.deck_size, &options)
    }))
    .map_err(|panic| {
        anyhow!(
            "{seed}: {} deck: {}",
            seat.as_str(),
            agent::panic_message(&*panic)
        )
    })
}

/// Plays every game in parallel, outcomes in game order. An agent that cannot start fails the run.
pub(crate) fn play_games(games: &[ArenaGame]) -> anyhow::Result<Vec<ArenaOutcome>> {
    games.par_iter().map(play_game).collect()
}

/// Who decides for a seat while a game plays; the fork screen's probe holds one too (R4397000).
pub(crate) enum Live {
    SelfAi,
    Random,
    Bin(BinAgent),
}

impl Live {
    pub(crate) fn start(spec: &AgentSpec) -> anyhow::Result<Live> {
        Ok(match spec {
            AgentSpec::SelfAi => Live::SelfAi,
            AgentSpec::Random => Live::Random,
            AgentSpec::Bin(path) => Live::Bin(BinAgent::spawn(path)?),
        })
    }

    fn label(&self) -> &'static str {
        match self {
            Live::SelfAi => "self",
            Live::Random => "random",
            Live::Bin(_) => "bin",
        }
    }

    pub(crate) fn finish(self) {
        if let Live::Bin(bin) = self {
            bin.quit();
        }
    }
}

pub(crate) struct BinAgent {
    path: PathBuf,
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

/// `decide`'s request, in SURFACE §14.1's key order.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DecideRequest<'a> {
    op: &'static str,
    state: &'a GameState,
    seat: PlayerId,
    rng_seed: &'a str,
    rng_cursor: u32,
    /// R1489000: true for `decide`, for the decision's `reason` and `stats.simPanics`; `miss` sends none.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    verbose: bool,
}

impl<'a> DecideRequest<'a> {
    /// The request the arena sends for `view`, the seat's redacted state: always verbose (R1489000).
    pub(crate) fn new(view: &'a GameState, seat: PlayerId, rng_seed: &'a str, rng_cursor: u32) -> Self {
        DecideRequest {
            op: "decide",
            state: view,
            seat,
            rng_seed,
            rng_cursor,
            verbose: true,
        }
    }

    /// R7673000: the `miss` request, on the same view and stream as `decide`'s.
    pub(crate) fn miss(view: &'a GameState, seat: PlayerId, rng_seed: &'a str, rng_cursor: u32) -> Self {
        DecideRequest {
            op: "miss",
            verbose: false,
            ..DecideRequest::new(view, seat, rng_seed, rng_cursor)
        }
    }
}

impl BinAgent {
    pub(crate) fn spawn(path: &Path) -> anyhow::Result<BinAgent> {
        let mut child = Command::new(path)
            .arg("agent")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .with_context(|| format!("arena: cannot start `{} agent`", path.display()))?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| anyhow!("arena: {} has no stdin", path.display()))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| anyhow!("arena: {} has no stdout", path.display()))?;
        Ok(BinAgent {
            path: path.to_path_buf(),
            child,
            stdin,
            stdout: BufReader::new(stdout),
        })
    }

    pub(crate) fn call(&mut self, request: &impl Serialize) -> anyhow::Result<Value> {
        let path = self.path.display().to_string();
        serde_json::to_writer(&mut self.stdin, request)
            .with_context(|| format!("arena: writing to {path}"))?;
        self.stdin
            .write_all(b"\n")
            .with_context(|| format!("arena: writing to {path}"))?;
        self.stdin
            .flush()
            .with_context(|| format!("arena: writing to {path}"))?;
        let mut line = String::new();
        let read = self
            .stdout
            .read_line(&mut line)
            .with_context(|| format!("arena: reading from {path}"))?;
        if read == 0 {
            bail!("arena: {path} closed its stdout");
        }
        serde_json::from_str(&line).with_context(|| format!("arena: {path} answered a line that is not JSON"))
    }

    pub(crate) fn quit(mut self) {
        let _ = serde_json::to_writer(&mut self.stdin, &json!({ "op": "quit" }));
        let _ = self.stdin.write_all(b"\n");
        let _ = self.stdin.flush();
        drop(self.stdin);
        let _ = self.child.wait();
    }

    /// The agent's move on `redact(state, seat)`; the stream moves to the cursor the agent answers with.
    /// `pub(crate)` for the fork screen's probe (R4397000).
    pub(crate) fn decide(
        &mut self,
        state: &GameState,
        seat: PlayerId,
        rng_seed: &str,
        rng: &mut Rng,
    ) -> Result<Choice, String> {
        let view = redact(state, seat);
        let request = DecideRequest::new(&view, seat, rng_seed, rng.cursor());
        let (action, answer) = self.ask(&request, rng_seed, rng)?;
        let (fell_back, sim_panics) = told_of(&answer);
        Ok(Choice {
            action,
            fell_back,
            sim_panics,
            ..Choice::default()
        })
    }

    /// R7673000: the agent's own skill miss on `redact(state, seat)`, the stream moved as `decide` moves it.
    pub(crate) fn miss(
        &mut self,
        state: &GameState,
        seat: PlayerId,
        rng_seed: &str,
        rng: &mut Rng,
    ) -> Result<Choice, String> {
        let view = redact(state, seat);
        let request = DecideRequest::miss(&view, seat, rng_seed, rng.cursor());
        let (action, answer) = self.ask(&request, rng_seed, rng)?;
        // R7672000: its probes' panics, as the agent counted them.
        let (_, sim_panics) = told_of(&answer);
        let first = answer.get("firstSimPanic").and_then(Value::as_str);
        Ok(Choice {
            action,
            sim_panics,
            first_sim_panic: first.map(str::to_string),
            ..Choice::default()
        })
    }

    /// Sends `request` and reads the answer's action, moving `rng` to the cursor it hands back.
    fn ask(
        &mut self,
        request: &DecideRequest,
        rng_seed: &str,
        rng: &mut Rng,
    ) -> Result<(Option<ActionBody>, Value), String> {
        let answer = self.call(request).map_err(|error| format!("{error:#}"))?;
        if let Some(error) = answer.get("error") {
            return Err(match error.as_str() {
                Some(text) => text.to_string(),
                None => error.to_string(),
            });
        }
        let cursor = answer
            .get("rngCursor")
            .and_then(Value::as_u64)
            .and_then(|cursor| u32::try_from(cursor).ok())
            .ok_or_else(|| "the answer has no rngCursor".to_string())?;
        let action: Option<ActionBody> =
            serde_json::from_value(answer.get("action").cloned().unwrap_or(Value::Null))
                .map_err(|error| format!("the answer's action is not an ActionBody: {error}"))?;
        *rng = Rng::new(rng_seed, cursor);
        Ok((action, answer))
    }
}

/// One controller call's answer: the action (`None` for "no move") and what an AI told of its decision
/// (R1489000). `pub(crate)` for the fork screen's probe (R4397000).
#[derive(Default)]
pub(crate) struct Choice {
    pub action: Option<ActionBody>,
    /// The decision came off the AI's fallback path (`DecisionReason::Fallback`).
    pub fell_back: bool,
    /// The panics its search caught (`SearchStats::sim_panics`).
    pub sim_panics: usize,
    /// The first one's message, when the agent kept it (`self` does; a `bin:` agent sends none).
    pub first_sim_panic: Option<String>,
    /// R7673000: the seat's skill roll gave this decision to the skill miss.
    pub missed: bool,
}

impl Choice {
    /// An answer that is only its action: the random policy's.
    pub(crate) fn plain(action: Option<ActionBody>) -> Choice {
        Choice {
            action,
            ..Choice::default()
        }
    }

    /// `self`'s answer: the decision's action and what it tells of itself.
    pub(crate) fn of(decision: Option<Decision>) -> Choice {
        let Some(decision) = decision else {
            return Choice::default();
        };
        Choice {
            fell_back: decision.reason == DecisionReason::Fallback,
            sim_panics: decision.stats.sim_panics,
            first_sim_panic: decision.first_sim_panic,
            action: Some(decision.action),
            missed: false,
        }
    }
}

/// R1489000: what a `bin:` agent's verbose answer tells: off the fallback path (`"reason":"fallback"`) and
/// the panics its search caught (`stats.simPanics`); an answer that tells neither counts none.
fn told_of(answer: &Value) -> (bool, usize) {
    let fell_back = answer.get("reason").and_then(Value::as_str) == Some(DecisionReason::Fallback.as_str());
    let sim_panics = answer
        .pointer("/stats/simPanics")
        .and_then(Value::as_u64)
        .map_or(0, |count| usize::try_from(count).unwrap_or(usize::MAX));
    (fell_back, sim_panics)
}

/// One controller call: the agent's action, `None` for "no move", or what it threw. `self` decides on
/// `redact(state, seat)`; `random` on the referee's state. R747000: a decision the seat's roll does not
/// give the AI is the skill miss (R2214000), on the same stream: `jackioh_ai::skill_miss_action_counted`
/// for `self` (R7672000), the agent's own `miss` for `bin:` (R7673000). `pub(crate)` for the fork screen's
/// probe (R4397000).
pub(crate) fn choose_for(
    live: &mut Live,
    skill: f64,
    state: &GameState,
    seat: PlayerId,
    rng_seed: &str,
    rng: &mut Rng,
    budget: SearchBudget,
) -> Result<Choice, String> {
    if !matches!(live, Live::Random) && !plays_best(skill, rng) {
        let missed = match live {
            Live::Bin(bin) => bin.miss(state, seat, rng_seed, rng),
            // R7672000: the miss's one-ply probes count their panics on this seat.
            _ => {
                let tally = create_tally_counter();
                catch_unwind(AssertUnwindSafe(|| {
                    skill_miss_action_counted(state, seat, rng, &tally)
                }))
                .map(|action| Choice {
                    action,
                    sim_panics: tally.sim_panics(),
                    first_sim_panic: tally.first_sim_panic(),
                    ..Choice::default()
                })
                .map_err(|panic| agent::panic_message(&*panic))
            }
        };
        return missed.map(|choice| Choice {
            missed: true,
            ..choice
        });
    }
    match live {
        Live::SelfAi => {
            let view = redact(state, seat);
            let start = rng.clone();
            let (decision, next) = catch_unwind(AssertUnwindSafe(|| {
                agent::decide_full(&view, seat, start, budget)
            }))
            .map_err(|panic| agent::panic_message(&*panic))?;
            *rng = next;
            Ok(Choice::of(decision))
        }
        Live::Random => catch_unwind(AssertUnwindSafe(|| random_action(state, seat, rng)))
            .map(Choice::plain)
            .map_err(|panic| agent::panic_message(&*panic)),
        Live::Bin(bin) => bin.decide(state, seat, rng_seed, rng),
    }
}

/// What stands in for a refused action: endTurn if legal, else the first legal answer (or mulligan), else
/// any other action the random policy would take.
fn replacements_for(state: &GameState, seat: PlayerId) -> Vec<ActionBody> {
    let legal: Vec<ActionBody> = legal_actions(state, seat)
        .into_iter()
        .filter(|action| !subsystems::AI_SKIPPED_ACTIONS.contains(&action.action_type()))
        .collect();
    let is_answer =
        |action: &ActionBody| matches!(action, ActionBody::Answer { .. } | ActionBody::Mulligan { .. });
    let is_end_turn = |action: &ActionBody| matches!(action, ActionBody::EndTurn);
    let mut out: Vec<ActionBody> = legal
        .iter()
        .filter(|&action| is_end_turn(action))
        .cloned()
        .collect();
    out.extend(legal.iter().filter(|&action| is_answer(action)).cloned());
    out.extend(
        legal
            .iter()
            .filter(|&action| !is_end_turn(action) && !is_answer(action))
            .cloned(),
    );
    out
}

/// The chosen action, or, when the reducer refuses it, the first replacement it accepts (recorded);
/// `pub(crate)` for the fork screen's rollouts (R4397000).
pub(crate) fn accept(
    state: &GameState,
    seat: PlayerId,
    chosen: &ActionBody,
    nonce: &str,
    rejected: &mut Vec<RejectedAction>,
) -> Option<(Action, GameState)> {
    let action = Action::new(chosen.clone(), seat, nonce);
    let result = reduce(state, &action);
    let Some(error) = result.error else {
        return Some((action, result.state));
    };
    rejected.push(RejectedAction {
        seat,
        action: chosen.clone(),
        error,
    });
    for replacement in replacements_for(state, seat) {
        let alternative = Action::new(replacement, seat, nonce);
        let retry = reduce(state, &alternative);
        if retry.error.is_none() {
            return Some((alternative, retry.state));
        }
    }
    None
}

/// A game in progress, so a fork rollout can play on from a mid-game state (R4397000); a rollout builds
/// one per arm, with the fork's streams and the control on both seats.
pub(crate) struct FinishCtx {
    /// Each seat's stream seed (`<seed>:ctl:<seat>` in a game, the fork's own in a rollout arm).
    pub ctl: PerPlayer<String>,
    pub live: PerPlayer<Live>,
    pub skills: PerPlayer<f64>,
    /// R1489000: the budget a `self` seat decides at (a `bin:` agent decides at its own build's).
    pub budget: SearchBudget,
    pub turn_actions: Option<usize>,
    pub stop_unsettled: bool,
    pub log: Vec<Action>,
    pub rejected: Vec<RejectedAction>,
    pub thrown: Vec<String>,
    pub fallbacks: PerPlayer<i32>,
    pub sim_panics: PerPlayer<usize>,
    pub first_sim_panic: Option<SimPanic>,
    pub misses: PerPlayer<usize>,
    pub times: PerPlayer<Vec<f64>>,
    pub rngs: PerPlayer<Rng>,
    pub turn: i32,
    pub this_turn: usize,
    /// R4397000: the fork screen's probe, asking the candidate at each decision; `None` elsewhere.
    pub probe: Option<crate::fork_screen::Probe>,
}

/// What playing on came to: the result, final hash and turn, what the loop collected, and the fork
/// screen's probe points and faults (R4397000).
pub(crate) struct PlayTail {
    pub result: Option<GameResult>,
    pub hash: String,
    pub turns: i32,
    pub log: Vec<Action>,
    pub rejected: Vec<RejectedAction>,
    pub thrown: Vec<String>,
    pub fallbacks: PerPlayer<i32>,
    pub sim_panics: PerPlayer<usize>,
    pub first_sim_panic: Option<SimPanic>,
    pub misses: PerPlayer<usize>,
    pub times: PerPlayer<Vec<f64>>,
    pub points: Vec<crate::fork_screen::ForkPoint>,
    pub probe_faults: Vec<String>,
}

/// Plays on from `state` to the end through `ctx`, then finishes its agents (R4397000: the trunk and each
/// fork rollout start here). Every input is owned, so Rayon's order never reaches the output.
pub(crate) fn finish_from(mut state: GameState, mut ctx: FinishCtx) -> PlayTail {
    while state.result.is_none() && ctx.log.len() < ARENA_MAX_ACTIONS {
        // R1006005: a turn that will not end ends the game without a result once it passes the ceiling.
        if state.turn != ctx.turn {
            ctx.turn = state.turn;
            ctx.this_turn = 0;
        }
        if let Some(ceiling) = ctx.turn_actions
            && ctx.this_turn >= ceiling
        {
            ctx.thrown.push(format!(
                "{} actions in turn {}, the ceiling of one turn (R1006005)",
                ctx.this_turn, ctx.turn
            ));
            break;
        }
        ctx.this_turn += 1;
        let Some(seat) = seat_to_act(&state) else {
            ctx.thrown.push(format!(
                "no seat to act while the game is live (turn {})",
                state.turn
            ));
            break;
        };

        // R4397000: the candidate sees the same request on the stream cloned before the control moves it.
        let probe_rng = ctx.probe.as_ref().map(|_| ctx.rngs[seat].clone());

        let started = Instant::now();
        let budget = ctx.budget;
        let choice = if ctx.stop_unsettled && matches!(ctx.live[seat], Live::SelfAi) {
            // R1006007: a decision whose search runs a board to a settle cap ends the game without
            // a result, at the cap's first panic.
            let (skill, at, ctl_seed, start) = (
                ctx.skills[seat],
                state.clone(),
                ctx.ctl[seat].clone(),
                ctx.rngs[seat].clone(),
            );
            let watched = watch_unsettled(move || {
                let mut rng = start;
                let choice = choose_for(&mut Live::SelfAi, skill, &at, seat, &ctl_seed, &mut rng, budget);
                (choice, rng)
            });
            let Some((choice, next)) = watched else {
                ctx.thrown.push(format!(
                    "{}: a line the search played did not settle (turn {}, R1006007)",
                    seat.as_str(),
                    state.turn
                ));
                break;
            };
            ctx.rngs[seat] = next;
            choice
        } else {
            choose_for(
                &mut ctx.live[seat],
                ctx.skills[seat],
                &state,
                seat,
                &ctx.ctl[seat],
                &mut ctx.rngs[seat],
                ctx.budget,
            )
        };
        ctx.times[seat].push(started.elapsed().as_secs_f64() * MS_PER_SECOND);
        let choice = match choice {
            Ok(choice) => choice,
            Err(message) => {
                ctx.thrown.push(format!(
                    "{}: controller {} threw: {message}",
                    seat.as_str(),
                    ctx.live[seat].label()
                ));
                break;
            }
        };
        // R1489000: what an AI's decision told of itself, counted as match_.rs's `play_match` counts it.
        if choice.fell_back {
            ctx.fallbacks[seat] += 1;
        }
        ctx.misses[seat] += usize::from(choice.missed);
        ctx.sim_panics[seat] += choice.sim_panics;
        if ctx.first_sim_panic.is_none()
            && let Some(message) = &choice.first_sim_panic
        {
            ctx.first_sim_panic = Some(SimPanic {
                seat,
                message: message.clone(),
            });
        }

        let chosen = match choice.action {
            Some(chosen) => chosen,
            None => {
                ctx.fallbacks[seat] += 1;
                match random_action(&state, seat, &mut ctx.rngs[seat]) {
                    Some(chosen) => chosen,
                    None => {
                        ctx.thrown.push(format!(
                            "no action for {} while the game is live (turn {})",
                            seat.as_str(),
                            state.turn
                        ));
                        break;
                    }
                }
            }
        };

        // R4397000: ask the candidate before the trunk plays the control's action; the probe records forks.
        if let (Some(probe), Some(rng)) = (ctx.probe.as_mut(), probe_rng.as_ref()) {
            probe.check(&state, seat, &ctx.ctl[seat], rng, &chosen, ctx.log.len());
        }

        let nonce = format!("m{}", ctx.log.len());
        let current = &state;
        let step = catch_unwind(AssertUnwindSafe(|| {
            accept(current, seat, &chosen, &nonce, &mut ctx.rejected)
        }));
        let accepted = match step {
            Ok(accepted) => accepted,
            Err(panic) => {
                ctx.thrown.push(format!(
                    "{}: reduce threw on \"{}\": {}",
                    seat.as_str(),
                    chosen.action_type().as_str(),
                    agent::panic_message(&*panic)
                ));
                break;
            }
        };
        let Some((action, next)) = accepted else {
            ctx.thrown.push(format!(
                "{}: no legal replacement for a refused \"{}\" (turn {})",
                seat.as_str(),
                chosen.action_type().as_str(),
                state.turn
            ));
            break;
        };

        ctx.log.push(action);
        state = next;
    }

    let PerPlayer { p1, p2 } = ctx.live;
    p1.finish();
    p2.finish();
    let (points, probe_faults) = ctx
        .probe
        .map(crate::fork_screen::Probe::finish)
        .unwrap_or_default();

    PlayTail {
        result: state.result,
        hash: hash_state(&state),
        turns: state.turn,
        log: ctx.log,
        rejected: ctx.rejected,
        thrown: ctx.thrown,
        fallbacks: ctx.fallbacks,
        sim_panics: ctx.sim_panics,
        first_sim_panic: ctx.first_sim_panic,
        misses: ctx.misses,
        times: ctx.times,
        points,
        probe_faults,
    }
}

/// Plays one game with the fork screen's probe beside it, asking the candidate at each decision until the
/// game's fork cap (R4397000); the probe records where it would have differed, with its query faults.
pub(crate) fn play_game_probed(
    game: &ArenaGame,
    probe: Option<crate::fork_screen::Probe>,
) -> anyhow::Result<(ArenaOutcome, Vec<crate::fork_screen::ForkPoint>, Vec<String>)> {
    let options = CreateGameOptions {
        seed: game.seed.clone(),
        decks: game.decks.clone(),
        // R6369000: the format whose sets the game's random pools prefer; none draws from every set.
        format: game.format,
        ..Default::default()
    };
    let state =
        catch_unwind(AssertUnwindSafe(|| begin_game(&create_game(&options)).state)).map_err(|panic| {
            anyhow!(
                "{}: the game cannot start: {}",
                game.seed,
                agent::panic_message(&*panic)
            )
        })?;

    let ctl = PerPlayer::new(format!("{}:ctl:p1", game.seed), format!("{}:ctl:p2", game.seed));
    let turn = state.turn;
    let ctx = FinishCtx {
        rngs: PerPlayer::new(Rng::new(&ctl.p1, 0), Rng::new(&ctl.p2, 0)),
        ctl,
        live: PerPlayer::new(Live::start(&game.seats.p1)?, Live::start(&game.seats.p2)?),
        skills: PerPlayer::new(game.skills[PlayerId::P1], game.skills[PlayerId::P2]),
        budget: game.self_budget,
        turn_actions: game.turn_actions,
        stop_unsettled: game.stop_unsettled,
        log: Vec::new(),
        rejected: Vec::new(),
        thrown: Vec::new(),
        fallbacks: PerPlayer::new(0, 0),
        sim_panics: PerPlayer::new(0, 0),
        first_sim_panic: None,
        misses: PerPlayer::new(0, 0),
        times: PerPlayer::new(Vec::new(), Vec::new()),
        turn,
        this_turn: 0,
        probe,
    };
    let tail = finish_from(state, ctx);

    Ok((
        ArenaOutcome {
            game: game.clone(),
            result: tail.result,
            hash: tail.hash,
            turns: tail.turns,
            log: tail.log,
            rejected: tail.rejected,
            thrown: tail.thrown,
            fallbacks: tail.fallbacks,
            sim_panics: tail.sim_panics,
            first_sim_panic: tail.first_sim_panic,
            misses: tail.misses,
            times: tail.times,
        },
        tail.points,
        tail.probe_faults,
    ))
}

/// Plays one game: the actor is `seat_to_act` (R265), its stream `<seed>:ctl:<seat>`, the nonce `m<log
/// length>`. "No move" is replaced by the random policy; a refused action is recorded in `rejected` and
/// replaced; a throw ends the game.
pub(crate) fn play_game(game: &ArenaGame) -> anyhow::Result<ArenaOutcome> {
    play_game_probed(game, None).map(|(outcome, _, _)| outcome)
}

fn fold_args(outcome: &ArenaOutcome) -> anyhow::Result<FoldArgs> {
    let args = json!({
        "seed": outcome.game.seed,
        "decks": [outcome.game.decks.0, outcome.game.decks.1],
        "log": outcome.log,
        // R6369000: a fold passes the live game's format again, so it generates the same cards.
        "format": outcome.game.format,
    });
    serde_json::from_value(args).context("arena: a game's fold input does not parse")
}

pub(crate) fn replays(outcome: &ArenaOutcome) -> anyhow::Result<bool> {
    let replay = fold(&fold_args(outcome)?);
    Ok(replay.errors.is_empty() && hash_state(&replay.state) == outcome.hash)
}

/// R378: an arena record's id, `dev:<patch>:arena:<a>-vs-<b>:<seed>`; the agents are in it, so games
/// sharing seeds against random and the parent are separate records. A paired game adds agent `a`'s seat
/// (`…:<seed>:p1`), so a deal's two games are two records (R850000).
pub(crate) fn record_id(patch: &str, game: &ArenaGame) -> String {
    let id = format!(
        "{DEV_RECORD_ID_PREFIX}{patch}:arena:{}-vs-{}:{}",
        game.labels.0, game.labels.1, game.seed
    );
    if game.paired {
        format!("{id}:{}", game.a_seat.as_str())
    } else {
        id
    }
}

/// R376, R378: a finished game filed as a development record (`source: "dev"`, `mode: "random"`, both
/// seats an AI). `None` for a game without a result.
pub(crate) fn game_record(outcome: &ArenaOutcome) -> anyhow::Result<Option<GameRecord>> {
    if outcome.result.is_none() {
        return Ok(None);
    }
    let Some(game) = summarize_game(&fold_args(outcome)?) else {
        return Ok(None);
    };
    let patch = jackioh_cards::catalog_version();
    let record = json!({
        "id": record_id(patch, &outcome.game),
        "source": "dev",
        "mode": "random",
        "patch": patch,
        "pilots": { "p1": "ai", "p2": "ai" },
        "game": game,
    });
    let mut record: GameRecord =
        serde_json::from_value(record).context("arena: a game record does not parse as a GameRecord")?;
    // R1367000: the build that played it.
    record.build = RecordBuild::of(
        crate::selfplay::build_commit().as_deref(),
        jackioh_ai::ai_generation(),
        &record.pilots,
    );
    // R6370000: the format the decks were dealt from; absent for all-shipped runs, as in older rows.
    record.format = outcome.game.format;
    Ok(Some(record))
}

/// The directory a run's output goes to: `out`, else `$JACKIOH_TRAINING_OUT`, else `None`.
pub(crate) fn training_out(out: Option<&Path>) -> Option<PathBuf> {
    match out {
        Some(dir) => Some(dir.to_path_buf()),
        None => match std::env::var_os(TRAINING_OUT_ENV) {
            Some(dir) if !dir.is_empty() => Some(PathBuf::from(dir)),
            _ => None,
        },
    }
}

/// Where the records go: `<out>/<date>.jsonl`, else `$JACKIOH_TRAINING_OUT/<date>.jsonl`, else `None`.
pub(crate) fn records_path(out: Option<&Path>) -> Option<PathBuf> {
    training_out(out).map(|dir| dir.join(format!("{}.jsonl", utc_date())))
}

pub(crate) fn append_records(path: &Path, records: &[GameRecord]) -> anyhow::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("arena: cannot create {}", dir.display()))?;
    }
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .with_context(|| format!("arena: cannot open {}", path.display()))?;
    let mut text = String::new();
    for record in records {
        text.push_str(&jackioh_cards::versions::game_record_line(record));
        text.push('\n');
    }
    file.write_all(text.as_bytes())
        .with_context(|| format!("arena: cannot write {}", path.display()))?;
    Ok(())
}

/// The Unix time now, in whole seconds.
pub(crate) fn unix_now() -> i64 {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0);
    i64::try_from(seconds).unwrap_or(i64::MAX)
}

pub(crate) fn utc_date() -> String {
    utc_date_of(unix_now())
}

/// One game's duel line from agent `a`'s side, in key order.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DuelLine<'a> {
    n: i32,
    seed: &'a str,
    subject: PlayerId,
    won: bool,
    draw: bool,
    lost: bool,
    aborted: bool,
    reason: Option<String>,
    turns: i32,
    hash: &'a str,
    rejected: usize,
    thrown: &'a [String],
    fallbacks: i32,
    sim_panics: usize,
    misses: usize,
    replay_ok: bool,
    decisions: usize,
    ms_sum: i64,
    ms_max: i64,
    ms_p95: i64,
}

fn round_ms(ms: f64) -> i64 {
    (ms + 0.5).floor() as i64
}

/// The per-game duel line: outcome from a's side, `aborted` (no result; no gate counts it a draw), why it
/// ended, hash, whether it replays, both seats' fallbacks, caught panics and misses (R7673000), a's decision
/// count and times.
/// `pub(crate)` for the fork screen's trunk lines (R4397000).
pub(crate) fn duel_line(outcome: &ArenaOutcome, replay_ok: bool) -> anyhow::Result<String> {
    let subject = outcome.game.a_seat;
    let other = subject.opponent();
    let mine = &outcome.times[subject];
    let mut sorted = mine.clone();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let p95_at = (sorted.len() as f64 * DUEL_PERCENTILE).floor() as usize;
    let line = DuelLine {
        n: outcome.game.n,
        seed: &outcome.game.seed,
        subject,
        won: won_by(outcome.result, subject),
        draw: outcome.drawn(),
        lost: won_by(outcome.result, other),
        aborted: outcome.result.is_none(),
        reason: outcome.result.map(|result| result.reason.as_str().to_string()),
        turns: outcome.turns,
        hash: &outcome.hash,
        rejected: outcome.rejected.len(),
        thrown: &outcome.thrown,
        fallbacks: outcome.fallbacks.p1 + outcome.fallbacks.p2,
        sim_panics: outcome.sim_panics.p1 + outcome.sim_panics.p2,
        misses: outcome.misses.p1 + outcome.misses.p2,
        replay_ok,
        decisions: mine.len(),
        ms_sum: round_ms(mine.iter().sum()),
        ms_max: round_ms(sorted.last().copied().unwrap_or(0.0)),
        ms_p95: round_ms(sorted.get(p95_at).copied().unwrap_or(0.0)),
    };
    Ok(serde_json::to_string(&line)?)
}

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Tally {
    pub a: String,
    pub b: String,
    pub games: usize,
    pub a_wins: usize,
    pub b_wins: usize,
    pub draws: usize,
    pub aborted: usize,
    /// `a_wins` over `games`, and its 95% Wilson interval.
    pub a_share: f64,
    pub a_low: f64,
    pub a_high: f64,
    /// R850000: a paired series' edge; nothing for an unpaired one.
    #[serde(flatten)]
    pub paired: Option<Paired>,
}

/// R850000: a paired series' deals and agent `a`'s edge, the mean over deals of its wins less the other
/// agent's over the deal's two games, with the mean's 95% interval.
#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Paired {
    pub deals: usize,
    pub edge: f64,
    pub edge_low: f64,
    pub edge_high: f64,
    /// R4319000: the deals whose edge is not 0, split into both-won and both-lost.
    pub decided: usize,
    pub won_both: usize,
    pub lost_both: usize,
    /// R4319000: the deals whose two games end on different hashes (the agents played differently).
    pub diverged: usize,
    /// R4319000: on a screen (`--set`) with fewer than `SCREEN_MIN_DECIDED` decided deals;
    /// R7673000: also on a skill screen (a seat below `AI_SKILL_MAX`) whose games total no missed
    /// decisions, which measured nothing. Absent otherwise, so other series print no new key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inconclusive: Option<bool>,
}

/// The 95% Wilson score interval of `wins` in `games`, the engine's (R1994000).
pub(crate) fn wilson_interval(wins: usize, games: usize) -> (f64, f64) {
    let count = |n: usize| i64::try_from(n).unwrap_or(i64::MAX);
    jackioh_engine::wire::stats::wilson_interval(count(wins), count(games))
}

/// R850000: each deal's edge for the agent whose seat each game names, over (result, that agent's seat)
/// pairs in deal order, two to a deal: its wins less the other's, from 1 (both won) to −1 (both lost). A
/// draw or a game without a result is nobody's win.
pub(crate) fn deal_edges(games: &[(Option<GameResult>, PlayerId)]) -> Vec<f64> {
    games
        .chunks(2)
        .map(|deal| {
            let wins = deal
                .iter()
                .filter(|(result, seat)| won_by(*result, *seat))
                .count();
            let losses = deal
                .iter()
                .filter(|(result, seat)| won_by(*result, seat.opponent()))
                .count();
            (wins as f64 - losses as f64) / 2.0
        })
        .collect()
}

/// R850000: the mean of the deals' edges and its 95% interval, the mean ± `STATS_INTERVAL_Z` standard
/// errors (sample deviation over the root of the deals), inside [−1, 1]. Fewer than two deals have no
/// spread, so their interval is all of [−1, 1].
pub(crate) fn paired_interval(edges: &[f64]) -> (f64, f64, f64) {
    if edges.is_empty() {
        return (0.0, -1.0, 1.0);
    }
    let n = edges.len() as f64;
    let mean = edges.iter().sum::<f64>() / n;
    if edges.len() < 2 {
        return (mean, -1.0, 1.0);
    }
    let variance = edges.iter().map(|edge| (edge - mean).powi(2)).sum::<f64>() / (n - 1.0);
    let half = STATS_INTERVAL_Z * (variance / n).sqrt();
    (mean, (mean - half).max(-1.0), (mean + half).min(1.0))
}

/// A tally's shares to three places, as the game figures round theirs (R1994000).
pub(crate) use jackioh_engine::wire::stats::round_share;

/// R4319000: how many deals a screen decided (edge not 0, a draw or no result included), split into
/// both-won and both-lost.
pub(crate) fn decided_of(edges: &[f64]) -> (usize, usize, usize) {
    let mut decided = 0;
    let mut won_both = 0;
    let mut lost_both = 0;
    for edge in edges {
        if *edge != 0.0 {
            decided += 1;
        }
        if *edge == 1.0 {
            won_both += 1;
        } else if *edge == -1.0 {
            lost_both += 1;
        }
    }
    (decided, won_both, lost_both)
}

/// R4319000: how many deals' two games end on different hashes, over the hashes in game order.
/// A trailing lone game (tests only) never diverges.
fn diverged_of_hashes(hashes: &[String]) -> usize {
    hashes
        .chunks(2)
        .filter(|deal| deal.len() == 2 && deal[0] != deal[1])
        .count()
}

/// R4319000, R4397000: whether `--extend` stops with this many decided deals (or live forks) after this
/// many games: at the floor or the cap. It never looks at which way they went.
pub(crate) fn screen_done(decided: usize, games: i32) -> bool {
    decided >= SCREEN_MIN_DECIDED || games >= SCREEN_MAX_GAMES
}

pub(crate) fn tally(a: &str, b: &str, outcomes: &[ArenaOutcome], paired: bool, screen: bool) -> Tally {
    let results: Vec<(Option<GameResult>, PlayerId)> = outcomes
        .iter()
        .map(|outcome| (outcome.result, outcome.game.a_seat))
        .collect();
    let hashes: Vec<String> = outcomes.iter().map(|outcome| outcome.hash.clone()).collect();
    // R7673000: a skill screen whose games read 0 missed decisions measured nothing.
    let skill_screen = outcomes
        .iter()
        .any(|outcome| outcome.game.skills.p1 < AI_SKILL_MAX || outcome.game.skills.p2 < AI_SKILL_MAX);
    let misses: usize = outcomes
        .iter()
        .map(|outcome| outcome.misses.p1 + outcome.misses.p2)
        .sum();
    tally_of(TallyInputs {
        a,
        b,
        results: &results,
        hashes: &hashes,
        paired,
        screen,
        skill_screen,
        misses,
    })
}

/// R4319000, R850000: what a tally reads: the games' results and hashes in game order, whether
/// the series is paired or a screen, and (R7673000) whether a seat played below full skill and how
/// many decisions the miss made there.
pub(crate) struct TallyInputs<'a> {
    pub a: &'a str,
    pub b: &'a str,
    pub results: &'a [(Option<GameResult>, PlayerId)],
    pub hashes: &'a [String],
    pub paired: bool,
    pub screen: bool,
    pub skill_screen: bool,
    pub misses: usize,
}

/// R4319000, R850000: the tally over `TallyInputs` in game order: what `tally` reads from live
/// outcomes, so a resumed save prints the tally one uninterrupted run prints.
pub(crate) fn tally_of(inputs: TallyInputs<'_>) -> Tally {
    let TallyInputs {
        a,
        b,
        results,
        hashes,
        paired,
        screen,
        skill_screen,
        misses,
    } = inputs;
    let games = results.len();
    let a_wins = results
        .iter()
        .filter(|(result, seat)| won_by(*result, *seat))
        .count();
    let (low, high) = wilson_interval(a_wins, games);
    Tally {
        a: a.to_string(),
        b: b.to_string(),
        games,
        a_wins,
        b_wins: results
            .iter()
            .filter(|(result, seat)| won_by(*result, seat.opponent()))
            .count(),
        draws: results
            .iter()
            .filter(|(result, _)| matches!(result, Some(result) if result.winner == Winner::Draw))
            .count(),
        aborted: results.iter().filter(|(result, _)| result.is_none()).count(),
        a_share: round_share(if games == 0 {
            0.0
        } else {
            a_wins as f64 / games as f64
        }),
        a_low: round_share(low),
        a_high: round_share(high),
        paired: paired.then(|| {
            let edges = deal_edges(results);
            let (edge, edge_low, edge_high) = paired_interval(&edges);
            let (decided, won_both, lost_both) = decided_of(&edges);
            Paired {
                deals: edges.len(),
                edge: round_share(edge),
                edge_low: round_share(edge_low),
                edge_high: round_share(edge_high),
                decided,
                won_both,
                lost_both,
                diverged: diverged_of_hashes(hashes),
                inconclusive: (screen && (decided < SCREEN_MIN_DECIDED || (skill_screen && misses == 0)))
                    .then_some(true),
            }
        }),
    }
}

pub(crate) fn records_of(outcomes: &[ArenaOutcome]) -> anyhow::Result<Vec<GameRecord>> {
    let mut records = Vec::new();
    for outcome in outcomes {
        if let Some(record) = game_record(outcome)? {
            records.push(record);
        }
    }
    Ok(records)
}

/// A duel's records and lines, `arena`'s and the fork screen's: appended to the records file
/// (`records_path`) with the lines and `totals` on stdout, or, with none, records on stdout and the rest
/// on stderr.
pub(crate) fn write_duel_output(
    out: Option<&Path>,
    outcomes: &[ArenaOutcome],
    totals: &impl Serialize,
) -> anyhow::Result<()> {
    let records = records_of(outcomes)?;
    let path = records_path(out);
    let mut lines = Vec::new();
    for outcome in outcomes {
        lines.push(duel_line(outcome, replays(outcome)?)?);
    }
    let totals = serde_json::to_string(totals)?;
    match &path {
        Some(path) => {
            append_records(path, &records)?;
            let mut stdout = std::io::stdout().lock();
            for line in &lines {
                writeln!(stdout, "{line}")?;
            }
            writeln!(stdout, "{totals}")?;
            writeln!(stdout, "{} records appended to {}", records.len(), path.display())?;
        }
        None => {
            let mut stdout = std::io::stdout().lock();
            for record in &records {
                writeln!(stdout, "{}", jackioh_cards::versions::game_record_line(record))?;
            }
            for line in &lines {
                eprintln!("{line}");
            }
            eprintln!("{totals}");
        }
    }
    Ok(())
}

/// R4607000: one finished deal of a deal screen as the save file holds it: both games' duel lines
/// in game order (which carry the decision times, so the saved strings are replayed, never
/// recomputed), the hashes, results and agent `a`'s seats the tally reads, each game's missed
/// decisions, and the two game records `--out` files.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DealSaveLine {
    pub deal: i32,
    pub duels: Vec<String>,
    pub hashes: Vec<String>,
    pub results: Vec<Option<GameResult>>,
    pub a_seats: Vec<PlayerId>,
    pub misses: Vec<usize>,
    pub records: Vec<Option<GameRecord>>,
}

/// R850000: deal `deal`'s games between `a` and `b` on `<base>:<deal>`, numbered as the live screen
/// numbers them: a paired deal holds games `2d - 1` and `2d` with the seats swapped, an unpaired one
/// game `deal`.
fn deal_games(
    a: &Entrant,
    b: &Entrant,
    base: &str,
    deal: i32,
    paired: bool,
    format: Option<Format>,
) -> anyhow::Result<Vec<ArenaGame>> {
    if paired {
        let n = (deal - 1) * 2 + 1;
        Ok(vec![
            game_setup(format!("{base}:{deal}"), n, true, a, b, format)?,
            game_setup(format!("{base}:{deal}"), n + 1, true, a, b, format)?,
        ])
    } else {
        Ok(vec![game_setup(
            format!("{base}:{deal}"),
            deal,
            false,
            a,
            b,
            format,
        )?])
    }
}

/// R4607000: one finished deal's save line from its games, played in game order.
fn deal_save_line(deal: i32, outcomes: &[ArenaOutcome]) -> anyhow::Result<DealSaveLine> {
    let mut duels = Vec::with_capacity(outcomes.len());
    let mut hashes = Vec::with_capacity(outcomes.len());
    let mut results = Vec::with_capacity(outcomes.len());
    let mut a_seats = Vec::with_capacity(outcomes.len());
    let mut misses = Vec::with_capacity(outcomes.len());
    let mut records = Vec::with_capacity(outcomes.len());
    for outcome in outcomes {
        duels.push(duel_line(outcome, replays(outcome)?)?);
        hashes.push(outcome.hash.clone());
        results.push(outcome.result);
        a_seats.push(outcome.game.a_seat);
        misses.push(outcome.misses.p1 + outcome.misses.p2);
        records.push(game_record(outcome)?);
    }
    Ok(DealSaveLine {
        deal,
        duels,
        hashes,
        results,
        a_seats,
        misses,
        records,
    })
}

/// R4607000: what resuming a deal save read back: the tally and the duel lines and records in
/// deal order.
#[derive(Debug)]
pub(crate) struct DealSaveReport {
    pub tally: String,
    pub duels: Vec<String>,
    pub records: Vec<GameRecord>,
}

/// R4607000: the tally and the duel lines and records from saved deal lines in deal order, as one
/// uninterrupted run prints them; the duel lines are the saved strings.
fn finished_deal_report(
    expected: &SaveHeader,
    map: &BTreeMap<i32, DealSaveLine>,
    screen: bool,
) -> anyhow::Result<DealSaveReport> {
    let mut duels = Vec::new();
    let mut results = Vec::new();
    let mut hashes = Vec::new();
    let mut misses = 0usize;
    let mut records = Vec::new();
    for line in map.values() {
        duels.extend(line.duels.iter().cloned());
        results.extend(
            line.results
                .iter()
                .zip(line.a_seats.iter())
                .map(|(result, seat)| (*result, *seat)),
        );
        hashes.extend(line.hashes.iter().cloned());
        misses += line.misses.iter().sum::<usize>();
        records.extend(line.records.iter().flatten().cloned());
    }
    let skill_screen = expected.a_skill < AI_SKILL_MAX || expected.b_skill < AI_SKILL_MAX;
    let tally = tally_of(TallyInputs {
        a: &expected.a_label,
        b: &expected.b_label,
        results: &results,
        hashes: &hashes,
        paired: expected.paired,
        screen,
        skill_screen,
        misses,
    });
    Ok(DealSaveReport {
        tally: serde_json::to_string(&tally)?,
        duels,
        records,
    })
}

/// R4607000: resumes a deal save file: refuses a foreign file by field name, replays nothing when it
/// is finished (R850001), else replays the first saved deal's games as an identity check and then
/// plays only the missing deals, in the batches the live screen would stop at. `play` plays one
/// deal's games: the live run passes `play_games`, the tests a counting wrapper.
pub(crate) fn resume_deal_save(
    path: &Path,
    expected: &SaveHeader,
    base: &str,
    a: &Entrant,
    b: &Entrant,
    play: &(dyn Fn(&[ArenaGame]) -> anyhow::Result<Vec<ArenaOutcome>> + Sync),
) -> anyhow::Result<DealSaveReport> {
    let games_per_deal = if expected.paired { 2 } else { 1 };
    let initial_deals = expected.games / games_per_deal;
    let screen = !expected.set.is_empty();
    let mut map: BTreeMap<i32, DealSaveLine> = if path.exists() {
        let (header, lines) = split_save(path)?;
        check_header(&header, expected, path)?;
        let (parsed, torn) = parse_save_lines(path, &lines, |line: &DealSaveLine| line.deal)?;
        for (deal, line) in &parsed {
            let counts = [
                line.duels.len(),
                line.hashes.len(),
                line.results.len(),
                line.a_seats.len(),
                line.misses.len(),
                line.records.len(),
            ];
            if counts.iter().any(|&count| count != games_per_deal as usize) {
                bail!(
                    "arena: save {}'s deal {deal} holds {} games, not {games_per_deal}",
                    path.display(),
                    counts.iter().max().copied().unwrap_or(0),
                );
            }
        }
        if torn {
            heal_save(path, &header, &parsed)?;
        }
        parsed
    } else {
        create_save(path, expected)?;
        BTreeMap::new()
    };
    let decided_upto = |upto: i32, map: &BTreeMap<i32, DealSaveLine>| -> usize {
        let mut results = Vec::new();
        for deal in 1..=upto {
            if let Some(line) = map.get(&deal) {
                results.extend(
                    line.results
                        .iter()
                        .zip(line.a_seats.iter())
                        .map(|(result, seat)| (*result, *seat)),
                );
            }
        }
        decided_of(&deal_edges(&results)).0
    };
    // R4607000: where the uncut run stands; a finished save plays nothing, not even the identity games.
    let Some(mut target) = plan_missing(
        |deal| map.contains_key(&deal),
        |upto| decided_upto(upto, &map),
        expected.extend,
        initial_deals,
        games_per_deal,
    ) else {
        return finished_deal_report(expected, &map, screen);
    };
    if let Some(first) = map.keys().next().copied() {
        let mut games = deal_games(a, b, base, first, expected.paired, expected.format)?;
        for game in &mut games {
            game.self_budget = expected.budget;
        }
        let replayed = play(&games)?;
        let hashes: Vec<&str> = replayed.iter().map(|outcome| outcome.hash.as_str()).collect();
        let wanted: Vec<&str> = map[&first].hashes.iter().map(String::as_str).collect();
        if hashes != wanted {
            bail!(
                "arena: save {}: deal {first}'s replay hashes differ from the saved ones",
                path.display(),
            );
        }
    }
    loop {
        let missing: Vec<i32> = (1..=target).filter(|deal| !map.contains_key(deal)).collect();
        if !missing.is_empty() {
            // Each finished deal reaches the file at once, one writer at a time.
            let append = Mutex::new(());
            let played: Vec<(i32, DealSaveLine)> = missing
                .par_iter()
                .map(|&deal| {
                    let mut games = deal_games(a, b, base, deal, expected.paired, expected.format)?;
                    for game in &mut games {
                        game.self_budget = expected.budget;
                    }
                    let outcomes = play(&games)?;
                    let line = deal_save_line(deal, &outcomes)?;
                    let _guard = append
                        .lock()
                        .map_err(|_| anyhow!("arena: save: the save writer is poisoned"))?;
                    append_save_line(path, &line)?;
                    Ok((deal, line))
                })
                .collect::<anyhow::Result<Vec<_>>>()?;
            for (deal, line) in played {
                map.insert(deal, line);
            }
        }
        match plan_missing(
            |deal| map.contains_key(&deal),
            |upto| decided_upto(upto, &map),
            expected.extend,
            initial_deals,
            games_per_deal,
        ) {
            None => break,
            Some(next) => target = next,
        }
    }
    finished_deal_report(expected, &map, screen)
}

pub fn run(args: Args) -> anyhow::Result<()> {
    if args.forks {
        return crate::fork_screen::run(args);
    }
    jackioh_cards::register_all();
    let (base, paired, games) = series(&args)?;
    let screen = args.set.is_some();
    let a = entrant_at(&args.a, args.a_skill)?;
    let b = entrant_at(&args.b, args.b_skill)?;
    // R4607000: with `--save` each finished deal is appended as it finishes and a rerun plays only
    // the deals still missing; the records file is still filed as today.
    if let Some(save) = args.save.as_deref() {
        let expected = SaveHeader {
            v: FORK_SAVE_VERSION,
            screen: "deal".to_string(),
            set: args.set.map(|set| set.base().to_string()).unwrap_or_default(),
            seed: args.seed.clone().unwrap_or_default(),
            games,
            extend: args.extend,
            paired,
            a_skill: args.a_skill,
            b_skill: args.b_skill,
            format: args.format,
            budget: AI_GATE_BUDGET,
            fork_rollouts: 0,
            fork_max_per_game: 0,
            catalog: jackioh_cards::catalog_version().to_string(),
            a_label: a.label.clone(),
            b_label: b.label.clone(),
            a_info: info_of(&a),
            b_info: info_of(&b),
        };
        let report = resume_deal_save(save, &expected, &base, &a, &b, &play_games)?;
        let mut stdout = std::io::stdout().lock();
        for line in &report.duels {
            writeln!(stdout, "{line}")?;
        }
        writeln!(stdout, "{}", report.tally)?;
        if let Some(path) = records_path(args.out.as_deref()) {
            append_records(&path, &report.records)?;
            writeln!(
                stdout,
                "{} records appended to {}",
                report.records.len(),
                path.display()
            )?;
        }
        return Ok(());
    }
    // R4319000: `--extend` plays a screen in batches until `SCREEN_MIN_DECIDED` deals are decided or
    // `SCREEN_MAX_GAMES` are played; `setups` hands the closure the deal's number; the edge is read last.
    let mut outcomes: Vec<ArenaOutcome> = Vec::new();
    let mut games_done = 0i32;
    let mut deals_done = 0i32;
    loop {
        let batch_games = if games_done == 0 {
            games
        } else {
            (SCREEN_MAX_GAMES - games_done).min(SCREEN_EXTEND_DEALS * 2)
        };
        let mut batch = setups(
            &a,
            &b,
            batch_games,
            paired,
            |d| format!("{base}:{}", deals_done + d),
            args.format,
        )?;
        for game in &mut batch {
            game.n += games_done;
        }
        outcomes.extend(play_games(&batch)?);
        games_done += batch_games;
        deals_done += batch_games / 2;
        if !(args.extend && screen) {
            break;
        }
        let results: Vec<(Option<GameResult>, PlayerId)> = outcomes
            .iter()
            .map(|outcome| (outcome.result, outcome.game.a_seat))
            .collect();
        let (decided, _, _) = decided_of(&deal_edges(&results));
        if screen_done(decided, games_done) {
            break;
        }
    }
    write_duel_output(
        args.out.as_deref(),
        &outcomes,
        &tally(&a.label, &b.label, &outcomes, paired, screen),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::GameOverReason;

    const SECONDS_PER_DAY: i64 = 86_400;

    fn self_entrant() -> Entrant {
        entrant(&AgentSpec::SelfAi).unwrap()
    }

    #[test]
    fn agents_parse_as_surface_writes_them() {
        assert_eq!(parse_agent("self"), Ok(AgentSpec::SelfAi));
        assert_eq!(parse_agent("random"), Ok(AgentSpec::Random));
        assert_eq!(
            parse_agent("bin:/opt/jackioh"),
            Ok(AgentSpec::Bin(PathBuf::from("/opt/jackioh")))
        );
        assert!(parse_agent("bin:").is_err());
        assert!(parse_agent("greedy").is_err());
    }

    #[test]
    fn seats_alternate_with_a_on_p1_in_odd_games() {
        jackioh_cards::register_all();
        let a = self_entrant();
        let b = entrant(&AgentSpec::Random).unwrap();
        let games = setups(&a, &b, 4, false, |n| format!("arena-test:{n}"), None).unwrap();
        let seats: Vec<PlayerId> = games.iter().map(|game| game.a_seat).collect();
        assert_eq!(
            seats,
            vec![PlayerId::P1, PlayerId::P2, PlayerId::P1, PlayerId::P2]
        );
        assert_eq!(games[0].seats.p1, AgentSpec::SelfAi);
        assert_eq!(games[1].seats.p1, AgentSpec::Random);
        assert_eq!(games[2].seed, "arena-test:3");
    }

    #[test]
    #[ignore = "daily: eight full-skill games; r747000_a_mid_skill_game_reproduces_and_replays holds an arena game's replay per pull request"]
    fn two_self_agents_over_four_games_are_deterministic() {
        jackioh_cards::register_all();
        let a = self_entrant();
        let b = self_entrant();
        let games = setups(&a, &b, 4, false, |n| format!("arena-determinism:{n}"), None).unwrap();
        let first = play_games(&games).unwrap();
        let second = play_games(&games).unwrap();
        let hashes = |outcomes: &[ArenaOutcome]| {
            outcomes
                .iter()
                .map(|outcome| outcome.hash.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(hashes(&first), hashes(&second));
        let records_first = records_of(&first).unwrap();
        let records_second = records_of(&second).unwrap();
        assert_eq!(records_first, records_second);
        assert_eq!(
            serde_json::to_string(&records_first).unwrap(),
            serde_json::to_string(&records_second).unwrap()
        );
        for outcome in &first {
            assert!(
                replays(outcome).unwrap(),
                "{} does not replay to its hash",
                outcome.game.seed
            );
            // Clean, as a gate game must be (B31): `decide` redacts again and must never throw.
            assert_eq!(outcome.thrown, Vec::<String>::new(), "{}", outcome.game.seed);
            assert!(outcome.result.is_some(), "{} has no result", outcome.game.seed);
        }
    }

    #[test]
    fn a_draw_is_not_a_win_and_no_result_is_nobodys() {
        let draw = Some(GameResult {
            winner: Winner::Draw,
            reason: GameOverReason::TurnCap,
        });
        assert!(!won_by(draw, PlayerId::P1));
        assert!(!won_by(draw, PlayerId::P2));
        assert!(!won_by(None, PlayerId::P1));
        let p2 = Some(GameResult {
            winner: Winner::P2,
            reason: GameOverReason::HeroDeath,
        });
        assert!(won_by(p2, PlayerId::P2));
        assert!(!won_by(p2, PlayerId::P1));
    }

    #[test]
    fn the_wilson_interval_brackets_the_share_and_narrows_with_games() {
        let (low, high) = wilson_interval(65, 100);
        assert_eq!((round_share(low), round_share(high)), (0.553, 0.736));
        let (low_400, high_400) = wilson_interval(260, 400);
        assert!(high_400 - low_400 < (high - low) * 0.55);
        assert!(low_400 < 0.65 && 0.65 < high_400);
        let (none_low, none_high) = wilson_interval(0, 60);
        assert_eq!(none_low, 0.0);
        assert!(none_high > 0.0);
        let (all_low, all_high) = wilson_interval(60, 60);
        assert!(all_low < 1.0);
        assert_eq!(round_share(all_high), 1.0);
        assert_eq!(wilson_interval(0, 0), (0.0, 1.0));
    }

    #[test]
    fn record_ids_name_the_agents_and_the_seed() {
        let game = ArenaGame {
            n: 1,
            seed: "improve:abc:1".to_string(),
            decks: (Vec::new(), Vec::new()),
            seats: PerPlayer::new(AgentSpec::SelfAi, AgentSpec::Random),
            skills: PerPlayer::new(AI_SKILL_MAX, AI_SKILL_MAX),
            a_seat: PlayerId::P1,
            labels: ("self".to_string(), "random".to_string()),
            paired: false,
            format: None,
            turn_actions: None,
            stop_unsettled: false,
            self_budget: AI_GATE_BUDGET,
        };
        assert_eq!(
            record_id("0.2.0", &game),
            "dev:0.2.0:arena:self-vs-random:improve:abc:1"
        );
    }

    #[test]
    fn r850000_a_paired_series_plays_each_deal_twice_with_the_seats_swapped() {
        jackioh_cards::register_all();
        let a = self_entrant();
        let b = entrant(&AgentSpec::Random).unwrap();
        let games = setups(&a, &b, 4, true, |d| format!("t:{d}"), None).unwrap();
        let seeds: Vec<&str> = games.iter().map(|game| game.seed.as_str()).collect();
        assert_eq!(seeds, vec!["t:1", "t:1", "t:2", "t:2"]);
        let seats: Vec<PlayerId> = games.iter().map(|game| game.a_seat).collect();
        assert_eq!(
            seats,
            vec![PlayerId::P1, PlayerId::P2, PlayerId::P1, PlayerId::P2]
        );
        assert_eq!(games[0].decks, games[1].decks);
        assert_eq!(games[2].decks, games[3].decks);
        assert_ne!(games[0].decks, games[2].decks);
        assert_eq!(games[0].seats.p1, AgentSpec::SelfAi);
        assert_eq!(games[1].seats.p2, AgentSpec::SelfAi);
        assert_eq!(games[1].seats.p1, AgentSpec::Random);
        // R378: the deal's two games are two records.
        assert!(record_id("0.2.0", &games[0]).ends_with(":self-vs-random:t:1:p1"));
        assert!(record_id("0.2.0", &games[1]).ends_with(":self-vs-random:t:1:p2"));
        assert_eq!(deal_of(1), 1);
        assert_eq!(deal_of(2), 1);
        assert_eq!(deal_of(399), 200);
        assert_eq!(deal_of(400), 200);
    }

    #[test]
    fn r850000_one_ai_on_both_seats_splits_every_deal() {
        jackioh_cards::register_all();
        let a = self_entrant();
        let b = self_entrant();
        let mut games = setups(&a, &b, 2, true, |d| format!("r850000-split-4:{d}"), None).unwrap();
        for game in &mut games {
            game.self_budget = TEST_BUDGET;
        }
        let outcomes = play_games(&games).unwrap();
        assert_eq!(outcomes[0].hash, outcomes[1].hash);
        assert_eq!(outcomes[0].log, outcomes[1].log);
        assert!(outcomes[0].result.is_some());
        let totals = tally("self", "self", &outcomes, true, false);
        assert_eq!(
            totals.paired,
            Some(Paired {
                deals: 1,
                edge: 0.0,
                edge_low: -1.0,
                edge_high: 1.0,
                decided: 0,
                won_both: 0,
                lost_both: 0,
                diverged: 0,
                inconclusive: None,
            })
        );
        let paired = totals.paired.as_ref().unwrap();
        assert_eq!(paired.decided, 0);
        assert_eq!(paired.diverged, 0);
    }

    #[test]
    fn r850000_the_paired_interval_is_the_deals_mean_and_spread() {
        let ended = |winner| {
            Some(GameResult {
                winner,
                reason: GameOverReason::HeroDeath,
            })
        };
        let draw = Some(GameResult {
            winner: Winner::Draw,
            reason: GameOverReason::TurnCap,
        });
        let games = vec![
            (ended(Winner::P1), PlayerId::P1),
            (ended(Winner::P2), PlayerId::P2),
            (draw, PlayerId::P1),
            (None, PlayerId::P2),
            (ended(Winner::P2), PlayerId::P1),
            (ended(Winner::P2), PlayerId::P2),
            (ended(Winner::P2), PlayerId::P1),
            (ended(Winner::P1), PlayerId::P2),
        ];
        assert_eq!(deal_edges(&games), vec![1.0, 0.0, 0.0, -1.0]);

        let rounded =
            |(mean, low, high): (f64, f64, f64)| (round_share(mean), round_share(low), round_share(high));
        assert_eq!(paired_interval(&[]), (0.0, -1.0, 1.0));
        assert_eq!(paired_interval(&[1.0]), (1.0, -1.0, 1.0));
        assert_eq!(paired_interval(&[0.0; 200]), (0.0, 0.0, 0.0));
        let mut edges = vec![1.0; 60];
        edges.extend([-1.0; 40]);
        edges.extend([0.0; 100]);
        assert_eq!(rounded(paired_interval(&edges)), (0.1, 0.003, 0.197));

        let unpaired = serde_json::to_string(&tally("self", "self", &[], false, false)).unwrap();
        assert!(!unpaired.contains("\"deals\""), "{unpaired}");
        let paired = serde_json::to_string(&tally("self", "self", &[], true, false)).unwrap();
        assert!(
            paired.ends_with(
                r#""deals":0,"edge":0.0,"edgeLow":-1.0,"edgeHigh":1.0,"decided":0,"wonBoth":0,"lostBoth":0,"diverged":0}"#
            ),
            "{paired}"
        );
    }

    fn screen(
        seed: Option<&str>,
        set: Option<SeedSet>,
        games: Option<i32>,
        paired: bool,
        extend: bool,
    ) -> Args {
        Args {
            a: AgentSpec::SelfAi,
            b: AgentSpec::Random,
            games,
            seed: seed.map(str::to_string),
            set,
            format: None,
            paired,
            extend,
            forks: false,
            save: None,
            out: None,
            a_skill: AI_SKILL_MAX,
            b_skill: AI_SKILL_MAX,
        }
    }

    #[test]
    fn r850001_screens_play_the_dev_set_and_never_a_gates_seeds() {
        assert_eq!(
            series(&screen(None, Some(SeedSet::ImproveDev), None, false, false)).unwrap(),
            ("improve-dev".to_string(), true, SCREEN_GAMES)
        );
        assert_eq!(SCREEN_GAMES, 400);
        assert_eq!(
            series(&screen(None, Some(SeedSet::ImproveDev), Some(800), false, false)).unwrap(),
            ("improve-dev".to_string(), true, 800)
        );
        assert!(series(&screen(None, Some(SeedSet::ImproveDev), Some(398), false, false)).is_err());
        assert_eq!(
            series(&screen(Some("improve-try-3"), None, Some(60), false, false)).unwrap(),
            ("improve-try-3".to_string(), false, 60)
        );
        assert_eq!(
            series(&screen(Some("improve-try-3"), None, Some(60), true, false)).unwrap(),
            ("improve-try-3".to_string(), true, 60)
        );
        for gate in ["improve", "improve:abc", "unban:abc:7", "unban"] {
            let refused = series(&screen(Some(gate), None, Some(400), true, false)).unwrap_err();
            assert!(refused.to_string().contains("R850001"), "{gate}: {refused}");
        }
        assert!(series(&screen(Some("improve-try-3"), None, None, false, false)).is_err());
        assert!(series(&screen(Some("improve-try-3"), None, Some(5), true, false)).is_err());
        assert!(series(&screen(None, Some(SeedSet::ImproveDev), Some(401), false, false)).is_err());
        assert!(series(&screen(Some("improve-try-3"), None, Some(0), false, false)).is_err());
        assert!(series(&screen(None, None, Some(400), false, false)).is_err());
        for own in ["improve-dev", "improve-try-3", "unban-try-1", "improvement:1"] {
            assert!(!is_gate_seed_base(own), "{own}");
        }
        let base = SeedSet::ImproveDev.base();
        for d in 1..=deal_of(SCREEN_GAMES) {
            let seed = format!("{base}:{d}");
            assert!(
                !seed.starts_with("improve:") && !seed.starts_with("unban:"),
                "{seed}"
            );
        }
    }

    fn deal_save_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("jackioh-deal-save-{}-{name}", std::process::id()))
    }

    fn deal_test_header(set: &str, seed: &str, games: i32, paired: bool) -> SaveHeader {
        let a = entrant(&AgentSpec::Random).unwrap();
        let b = entrant(&AgentSpec::Random).unwrap();
        SaveHeader {
            v: FORK_SAVE_VERSION,
            screen: "deal".to_string(),
            set: set.to_string(),
            seed: seed.to_string(),
            games,
            extend: false,
            paired,
            a_skill: AI_SKILL_MAX,
            b_skill: AI_SKILL_MAX,
            format: None,
            budget: TEST_BUDGET,
            fork_rollouts: 0,
            fork_max_per_game: 0,
            catalog: jackioh_cards::catalog_version().to_string(),
            a_label: a.label.clone(),
            b_label: b.label.clone(),
            a_info: info_of(&a),
            b_info: info_of(&b),
        }
    }

    fn read_deal_lines(path: &Path) -> Vec<DealSaveLine> {
        let text = std::fs::read_to_string(path).unwrap();
        text.lines()
            .skip(1)
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    fn line_without_duels(line: &DealSaveLine) -> serde_json::Value {
        let mut value = serde_json::to_value(line).unwrap();
        value.as_object_mut().unwrap().remove("duels");
        value
    }

    /// A seed base with short deals (#9026).
    const SHORT_DEAL_BASE: &str = "deal-save-append";

    /// R4607000 generalized: a tiny deal screen with `--save` appends one header line naming the
    /// deal screen and one line per finished deal, and a finished save rerun plays nothing.
    #[test]
    fn deal_save_appends_header_and_deal_lines() {
        jackioh_cards::register_all();
        let a = entrant(&AgentSpec::Random).unwrap();
        let b = entrant(&AgentSpec::Random).unwrap();
        let path = deal_save_path("append");
        let _ = std::fs::remove_file(&path);
        let expected = deal_test_header("deal-save-append", "", 4, true);

        let report = resume_deal_save(&path, &expected, "deal-save-append", &a, &b, &play_games).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        let mut lines = text.lines();
        let header: SaveHeader = serde_json::from_str(lines.next().unwrap()).unwrap();
        assert_eq!(header.screen, "deal");
        assert_eq!(header.set, "deal-save-append");
        assert_eq!((header.games, header.paired), (4, true));
        let rest: Vec<&str> = lines.collect();
        assert_eq!(rest.len(), 2);
        let mut deals = Vec::new();
        for line in &rest {
            // Parallel deals land in completion order, so the file is sorted by deal only on read.
            let parsed: DealSaveLine = serde_json::from_str(line).unwrap();
            assert_eq!(parsed.duels.len(), 2);
            assert_eq!(parsed.hashes.len(), 2);
            deals.push(parsed.deal);
        }
        deals.sort();
        assert_eq!(deals, vec![1, 2]);
        assert_eq!(report.duels.len(), 4);
        assert_eq!(report.records.len(), 4);
        assert!(report.tally.contains("\"deals\":2"), "{}", report.tally);

        // A finished save, run again, plays nothing and prints its tally again.
        let file = std::fs::read(&path).unwrap();
        let calls = std::sync::atomic::AtomicUsize::new(0);
        let counting = |games: &[ArenaGame]| -> anyhow::Result<Vec<ArenaOutcome>> {
            calls.fetch_add(games.len(), std::sync::atomic::Ordering::SeqCst);
            play_games(games)
        };
        let again = resume_deal_save(&path, &expected, "deal-save-append", &a, &b, &counting).unwrap();
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(again.tally, report.tally);
        assert_eq!(again.duels, report.duels);
        assert_eq!(std::fs::read(&path).unwrap(), file);

        let _ = std::fs::remove_file(&path);
    }

    /// R4607000 generalized: a cut file resumed plays only the missing deals (the identity replay
    /// aside) and prints the uncut run's tally.
    #[test]
    fn deal_save_resume_after_cut_prints_the_same_tally() {
        jackioh_cards::register_all();
        let a = entrant(&AgentSpec::Random).unwrap();
        let b = entrant(&AgentSpec::Random).unwrap();
        let full = deal_save_path("cut-full");
        let cut = deal_save_path("cut-cut");
        let _ = std::fs::remove_file(&full);
        let _ = std::fs::remove_file(&cut);
        let expected = deal_test_header("deal-save-cut", "", 4, true);

        let full_calls = std::sync::atomic::AtomicUsize::new(0);
        let full_counting = |games: &[ArenaGame]| -> anyhow::Result<Vec<ArenaOutcome>> {
            full_calls.fetch_add(games.len(), std::sync::atomic::Ordering::SeqCst);
            play_games(games)
        };
        let report = resume_deal_save(&full, &expected, "deal-save-cut", &a, &b, &full_counting).unwrap();
        assert_eq!(full_calls.load(std::sync::atomic::Ordering::SeqCst), 4);
        assert_eq!(read_deal_lines(&full).len(), 2);

        let text = std::fs::read_to_string(&full).unwrap();
        let mut kept = text.lines().take(2).collect::<Vec<_>>().join("\n");
        kept.push('\n');
        std::fs::write(&cut, &kept).unwrap();

        let resume_calls = std::sync::atomic::AtomicUsize::new(0);
        let resume_counting = |games: &[ArenaGame]| -> anyhow::Result<Vec<ArenaOutcome>> {
            resume_calls.fetch_add(games.len(), std::sync::atomic::Ordering::SeqCst);
            play_games(games)
        };
        let resumed = resume_deal_save(&cut, &expected, "deal-save-cut", &a, &b, &resume_counting).unwrap();
        // Deal 1's two games replay as the identity check, then deal 2's two play.
        assert_eq!(resume_calls.load(std::sync::atomic::Ordering::SeqCst), 4);
        assert_eq!(resumed.tally, report.tally);
        // Deal 1's saved line is untouched: the resume appends, never rewrites a finished deal.
        let resumed_text = std::fs::read_to_string(&cut).unwrap();
        assert_eq!(resumed_text.lines().nth(1), kept.lines().nth(1));
        // The new deal matches the uncut run's everywhere but its duel strings, which carry times.
        let (resumed_lines, full_lines) = (read_deal_lines(&cut), read_deal_lines(&full));
        assert_eq!(resumed_lines.len(), 2);
        for (resumed_line, full_line) in resumed_lines.iter().zip(full_lines.iter()) {
            assert_eq!(resumed_line.deal, full_line.deal);
            assert_eq!(line_without_duels(resumed_line), line_without_duels(full_line));
        }

        let _ = std::fs::remove_file(&full);
        let _ = std::fs::remove_file(&cut);
    }

    /// R4607000 generalized: a torn last line is dropped and healed, and its deal plays again.
    #[test]
    fn deal_save_a_torn_last_line_is_played_again() {
        jackioh_cards::register_all();
        let a = entrant(&AgentSpec::Random).unwrap();
        let b = entrant(&AgentSpec::Random).unwrap();
        let full = deal_save_path("torn-full");
        let torn = deal_save_path("torn-torn");
        let _ = std::fs::remove_file(&full);
        let _ = std::fs::remove_file(&torn);
        let expected = deal_test_header("deal-save-torn", "", 4, true);

        let report = resume_deal_save(&full, &expected, SHORT_DEAL_BASE, &a, &b, &play_games).unwrap();
        let text = std::fs::read_to_string(&full).unwrap();
        let kept: Vec<&str> = text.lines().collect();
        assert_eq!(kept.len(), 3);
        let mut torn_text = kept[..2].join("\n");
        torn_text.push('\n');
        torn_text.push_str(&kept[2][..kept[2].len().min(20)]);
        std::fs::write(&torn, &torn_text).unwrap();

        let calls = std::sync::atomic::AtomicUsize::new(0);
        let counting = |games: &[ArenaGame]| -> anyhow::Result<Vec<ArenaOutcome>> {
            calls.fetch_add(games.len(), std::sync::atomic::Ordering::SeqCst);
            play_games(games)
        };
        let resumed = resume_deal_save(&torn, &expected, SHORT_DEAL_BASE, &a, &b, &counting).unwrap();
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 4);
        assert_eq!(resumed.tally, report.tally);
        let healed = read_deal_lines(&torn);
        assert_eq!(healed.len(), 2);
        let full_lines = read_deal_lines(&full);
        for (healed_line, full_line) in healed.iter().zip(full_lines.iter()) {
            assert_eq!(healed_line.deal, full_line.deal);
            assert_eq!(line_without_duels(healed_line), line_without_duels(full_line));
        }

        let _ = std::fs::remove_file(&full);
        let _ = std::fs::remove_file(&torn);
    }

    /// R4607000 generalized: a rerun against the same file with different agents, flags or seed
    /// set is refused before any game plays.
    #[test]
    fn deal_save_resume_refuses_a_changed_header() {
        jackioh_cards::register_all();
        let a = entrant(&AgentSpec::Random).unwrap();
        let b = entrant(&AgentSpec::Random).unwrap();
        let path = deal_save_path("refuse");
        let _ = std::fs::remove_file(&path);
        let expected = deal_test_header("deal-save-refuse", "", 4, true);

        resume_deal_save(&path, &expected, SHORT_DEAL_BASE, &a, &b, &play_games).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        let mut kept = text.lines().take(2).collect::<Vec<_>>().join("\n");
        kept.push('\n');
        std::fs::write(&path, &kept).unwrap();
        let file = std::fs::read(&path).unwrap();
        assert_eq!(read_deal_lines(&path).len(), 1);

        let mut mutated: Vec<(SaveHeader, &str)> = Vec::new();
        let mut header = expected.clone();
        header.screen = "fork".to_string();
        mutated.push((header.clone(), "screen"));
        header = expected.clone();
        header.v += 1;
        mutated.push((header.clone(), "version"));
        header = expected.clone();
        header.set = "other-set".to_string();
        mutated.push((header.clone(), "set"));
        header = expected.clone();
        header.seed = "other-seed".to_string();
        mutated.push((header.clone(), "seed"));
        header = expected.clone();
        header.games = 99;
        mutated.push((header.clone(), "--games"));
        header = expected.clone();
        header.extend = true;
        mutated.push((header.clone(), "--extend"));
        header = expected.clone();
        header.paired = false;
        mutated.push((header.clone(), "--paired"));
        header = expected.clone();
        header.a_skill = 0.5;
        mutated.push((header.clone(), "--a-skill"));
        header = expected.clone();
        header.b_skill = 0.5;
        mutated.push((header.clone(), "--b-skill"));
        header = expected.clone();
        header.format = Format::ALL.first().copied();
        mutated.push((header.clone(), "format"));
        header = expected.clone();
        header.budget = SearchBudget {
            nodes: TEST_BUDGET.nodes + 1,
            ..TEST_BUDGET
        };
        mutated.push((header.clone(), "budget"));
        header = expected.clone();
        header.catalog = "0.0.0-test".to_string();
        mutated.push((header.clone(), "catalog"));
        header = expected.clone();
        header.a_label = "other".to_string();
        mutated.push((header.clone(), "candidate"));
        header = expected.clone();
        header.b_label = "other".to_string();
        mutated.push((header.clone(), "control"));
        header = expected.clone();
        header.a_info = Some(crate::agent::own_info());
        mutated.push((header.clone(), "candidate"));
        header = expected.clone();
        header.b_info = Some(crate::agent::own_info());
        mutated.push((header.clone(), "control"));
        for (saved, field) in mutated {
            let mut rewritten = serde_json::to_string(&saved).unwrap();
            rewritten.push('\n');
            for line in read_deal_lines(&path) {
                rewritten.push_str(&serde_json::to_string(&line).unwrap());
                rewritten.push('\n');
            }
            std::fs::write(&path, &rewritten).unwrap();
            let before = std::fs::read(&path).unwrap();
            let calls = std::sync::atomic::AtomicUsize::new(0);
            let counting = |games: &[ArenaGame]| -> anyhow::Result<Vec<ArenaOutcome>> {
                calls.fetch_add(games.len(), std::sync::atomic::Ordering::SeqCst);
                play_games(games)
            };
            let refused = resume_deal_save(&path, &expected, SHORT_DEAL_BASE, &a, &b, &counting).unwrap_err();
            assert!(refused.to_string().contains(field), "{field}: {refused}");
            assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
            assert_eq!(std::fs::read(&path).unwrap(), before);
            std::fs::write(&path, &file).unwrap();
        }
        assert_eq!(std::fs::read(&path).unwrap(), file);

        let _ = std::fs::remove_file(&path);
    }

    /// R4607000 generalized: with `--extend` the resume walks on in 100-deal batches, counting
    /// the saved deals' decided edges with the new ones'; no game plays here.
    #[test]
    fn deal_save_extend_batches_count_saved_and_new_decided_together() {
        use jackioh_engine::GameOverReason;
        fn line(deal: i32, edge: f64) -> DealSaveLine {
            let won = |seat| {
                Some(GameResult {
                    winner: Winner::from(seat),
                    reason: GameOverReason::HeroDeath,
                })
            };
            let (first, second) = match edge {
                1.0 => (won(PlayerId::P1), won(PlayerId::P2)),
                -1.0 => (won(PlayerId::P2), won(PlayerId::P1)),
                _ => (
                    Some(GameResult {
                        winner: Winner::Draw,
                        reason: GameOverReason::TurnCap,
                    }),
                    Some(GameResult {
                        winner: Winner::Draw,
                        reason: GameOverReason::TurnCap,
                    }),
                ),
            };
            DealSaveLine {
                deal,
                duels: vec![format!("duel {deal}a"), format!("duel {deal}b")],
                hashes: vec![format!("hash{deal}a"), format!("hash{deal}b")],
                results: vec![first, second],
                a_seats: vec![PlayerId::P1, PlayerId::P2],
                misses: vec![0, 0],
                records: vec![None, None],
            }
        }
        fn plan_of(map: &BTreeMap<i32, DealSaveLine>) -> Option<i32> {
            let decided_upto = |upto: i32| -> usize {
                let mut results = Vec::new();
                for deal in 1..=upto {
                    if let Some(line) = map.get(&deal) {
                        results.extend(
                            line.results
                                .iter()
                                .zip(line.a_seats.iter())
                                .map(|(result, seat)| (*result, *seat)),
                        );
                    }
                }
                decided_of(&deal_edges(&results)).0
            };
            plan_missing(|deal| map.contains_key(&deal), decided_upto, true, 2, 2)
        }
        // Two undecided deals saved: the resume continues at deal 3 with a 100-deal batch.
        let map: BTreeMap<i32, DealSaveLine> = [(1, line(1, 0.0)), (2, line(2, 0.0))].into_iter().collect();
        assert_eq!(plan_of(&map), Some(102));
        // 19 decided in the first 102: one more batch; 20 decided: the save is finished.
        let mut short: BTreeMap<i32, DealSaveLine> = (1..=102)
            .map(|deal| (deal, line(deal, if deal <= 19 { 1.0 } else { 0.0 })))
            .collect();
        assert_eq!(plan_of(&short), Some(202));
        short.insert(20, line(20, -1.0));
        assert_eq!(plan_of(&short), None);
    }

    /// R4607000 generalized: `--save` also covers an unpaired seed base, one game a line.
    #[test]
    fn deal_save_supports_an_unpaired_seed_base() {
        jackioh_cards::register_all();
        let a = entrant(&AgentSpec::Random).unwrap();
        let b = entrant(&AgentSpec::Random).unwrap();
        let path = deal_save_path("seed");
        let _ = std::fs::remove_file(&path);
        let expected = deal_test_header("", "deal-save-seed", 2, false);

        let report = resume_deal_save(&path, &expected, "deal-save-seed", &a, &b, &play_games).unwrap();
        assert_eq!(read_deal_lines(&path).len(), 2);
        for line in read_deal_lines(&path) {
            assert_eq!(line.duels.len(), 1);
        }
        assert_eq!(report.duels.len(), 2);
        assert!(!report.tally.contains("deals"), "{}", report.tally);

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn r4319000_extend_needs_a_seed_set() {
        let refused = series(&screen(Some("improve-try-3"), None, Some(60), false, true)).unwrap_err();
        assert!(refused.to_string().contains("--extend"), "{refused}");
        assert_eq!(
            series(&screen(None, Some(SeedSet::ImproveDev), None, false, true)).unwrap(),
            ("improve-dev".to_string(), true, SCREEN_GAMES)
        );
    }

    fn fake_outcome(result: Option<GameResult>, a_seat: PlayerId, hash: &str, n: i32) -> ArenaOutcome {
        ArenaOutcome {
            game: ArenaGame {
                n,
                seed: format!("r4319000:{n}"),
                decks: (Vec::new(), Vec::new()),
                seats: PerPlayer::new(AgentSpec::SelfAi, AgentSpec::Random),
                skills: PerPlayer::new(AI_SKILL_MAX, AI_SKILL_MAX),
                a_seat,
                labels: ("self".to_string(), "random".to_string()),
                paired: true,
                format: None,
                turn_actions: None,
                stop_unsettled: false,
                self_budget: TEST_BUDGET,
            },
            result,
            log: Vec::new(),
            hash: hash.to_string(),
            turns: 0,
            rejected: Vec::new(),
            thrown: Vec::new(),
            fallbacks: PerPlayer::new(0, 0),
            sim_panics: PerPlayer::new(0, 0),
            first_sim_panic: None,
            misses: PerPlayer::new(0, 0),
            times: PerPlayer::new(Vec::new(), Vec::new()),
        }
    }

    #[test]
    fn r4319000_decided_won_lost_and_diverged_come_from_edges_and_hashes() {
        let won = |seat: PlayerId| {
            Some(GameResult {
                winner: Winner::from(seat),
                reason: GameOverReason::HeroDeath,
            })
        };
        let draw = Some(GameResult {
            winner: Winner::Draw,
            reason: GameOverReason::TurnCap,
        });
        let outcomes = vec![
            fake_outcome(won(PlayerId::P1), PlayerId::P1, "same", 1),
            fake_outcome(won(PlayerId::P2), PlayerId::P2, "same", 2),
            fake_outcome(won(PlayerId::P1), PlayerId::P1, "split-a", 3),
            fake_outcome(won(PlayerId::P1), PlayerId::P2, "split-b", 4),
            fake_outcome(draw, PlayerId::P1, "draw-a", 5),
            fake_outcome(won(PlayerId::P2), PlayerId::P2, "draw-b", 6),
            fake_outcome(None, PlayerId::P1, "abort-a", 7),
            fake_outcome(won(PlayerId::P1), PlayerId::P2, "abort-b", 8),
            fake_outcome(won(PlayerId::P2), PlayerId::P1, "lost", 9),
            fake_outcome(won(PlayerId::P1), PlayerId::P2, "lost", 10),
        ];
        let totals = tally("self", "random", &outcomes, true, true);
        let paired = totals.paired.as_ref().unwrap();
        assert_eq!(paired.deals, 5);
        assert_eq!((paired.decided, paired.won_both, paired.lost_both), (4, 1, 1));
        assert_eq!(paired.diverged, 3);
        assert_eq!(paired.inconclusive, Some(true));
    }

    #[test]
    fn r4319000_a_short_screen_calls_itself_inconclusive() {
        let won = |seat: PlayerId| {
            Some(GameResult {
                winner: Winner::from(seat),
                reason: GameOverReason::HeroDeath,
            })
        };
        let both_won = |n: i32| {
            vec![
                fake_outcome(won(PlayerId::P1), PlayerId::P1, "h", n),
                fake_outcome(won(PlayerId::P2), PlayerId::P2, "h", n + 1),
            ]
        };
        let mut full: Vec<ArenaOutcome> = Vec::new();
        for d in 0..20 {
            full.extend(both_won(2 * d + 1));
        }
        let short = full[..38].to_vec();
        let json = serde_json::to_string(&tally("self", "random", &short, true, true)).unwrap();
        assert!(json.contains("\"inconclusive\":true"), "{json}");
        let json = serde_json::to_string(&tally("self", "random", &full, true, true)).unwrap();
        assert!(!json.contains("inconclusive"), "{json}");
        let json = serde_json::to_string(&tally("self", "random", &short, true, false)).unwrap();
        assert!(!json.contains("inconclusive"), "{json}");
    }

    #[test]
    fn r7673000_a_skill_screen_with_no_misses_is_inconclusive() {
        let won = |seat: PlayerId| {
            Some(GameResult {
                winner: Winner::from(seat),
                reason: GameOverReason::HeroDeath,
            })
        };
        let mut games: Vec<ArenaOutcome> = Vec::new();
        for d in 0..20 {
            games.push(fake_outcome(won(PlayerId::P1), PlayerId::P1, "h", 2 * d + 1));
            games.push(fake_outcome(won(PlayerId::P2), PlayerId::P2, "h", 2 * d + 2));
        }
        let at_full = games.clone();
        for outcome in &mut games {
            outcome.game.skills = PerPlayer::new(0.5, 0.5);
        }
        let json = |outcomes: &[ArenaOutcome], screen: bool| {
            serde_json::to_string(&tally("self", "random", outcomes, true, screen)).unwrap()
        };
        assert!(json(&games, true).contains("\"inconclusive\":true"));
        assert!(!json(&games, false).contains("inconclusive"));
        assert!(!json(&at_full, true).contains("inconclusive"));
        let mut missed = games.clone();
        missed[3].misses = PerPlayer::new(0, 2);
        assert!(!json(&missed, true).contains("inconclusive"));
    }

    #[test]
    fn r4319000_extend_stops_on_the_decided_count_alone() {
        assert!(screen_done(SCREEN_MIN_DECIDED, SCREEN_GAMES));
        assert!(!screen_done(SCREEN_MIN_DECIDED - 1, SCREEN_GAMES));
        assert!(screen_done(0, SCREEN_MAX_GAMES));
        assert!(!screen_done(0, SCREEN_MAX_GAMES - 2));
        // Two 200-deal lists with the same decided deals but opposite winners: 19 decided in the
        // first 100-deal batch, the 20th in the second.
        let decided_at = [
            3, 11, 23, 37, 41, 55, 59, 63, 71, 77, 80, 83, 89, 90, 93, 95, 96, 98, 99, 150,
        ];
        for sign in [1.0, -1.0] {
            let mut edges = vec![0.0; 200];
            for d in decided_at {
                edges[d] = sign;
            }
            let (decided_first, _, _) = decided_of(&edges[..100]);
            let (decided_both, _, _) = decided_of(&edges);
            assert_eq!((decided_first, decided_both), (19, 20));
            assert!(!screen_done(decided_first, 200));
            assert!(screen_done(decided_both, 400));
        }
    }

    #[test]
    fn r747000_arena_rejects_skill_outside_unit_range() {
        jackioh_cards::register_all();
        for skill in [-0.1, 1.1, f64::NAN, f64::INFINITY] {
            assert!(
                entrant_at(&AgentSpec::SelfAi, skill).is_err(),
                "{skill} is outside [0, 1]"
            );
        }
        for skill in [0.0, 0.5, 1.0] {
            assert!(entrant_at(&AgentSpec::SelfAi, skill).is_ok(), "{skill}");
        }
        assert!(entrant_at(&AgentSpec::Random, 0.5).is_err());
        assert!(entrant_at(&AgentSpec::Random, 1.0).is_ok());
    }

    #[test]
    fn r747000_entrant_label_names_nonfull_skill() {
        jackioh_cards::register_all();
        let skilled = entrant_at(&AgentSpec::SelfAi, 0.5).unwrap();
        assert_eq!(skilled.label, "self-s0.5");
        assert_eq!(skilled.skill, 0.5);
        assert_eq!(entrant_at(&AgentSpec::SelfAi, 0.25).unwrap().label, "self-s0.25");
        assert_eq!(entrant_at(&AgentSpec::SelfAi, 0.0).unwrap().label, "self-s0");
        let full = entrant_at(&AgentSpec::SelfAi, 1.0).unwrap();
        assert_eq!(full.label, "self");
        assert_eq!(full.skill, AI_SKILL_MAX);
        assert_eq!(entrant_at(&AgentSpec::Random, 1.0).unwrap().label, "random");

        // The label is in the record's id, so a skilled run's records are not the full-skill run's.
        let games = setups(&skilled, &full, 1, false, |n| format!("r747000-label:{n}"), None).unwrap();
        assert_eq!(
            record_id("0.2.0", &games[0]),
            "dev:0.2.0:arena:self-s0.5-vs-self:r747000-label:1"
        );
    }

    #[test]
    fn r747000_game_setup_carries_skills_to_seats() {
        jackioh_cards::register_all();
        let a = entrant_at(&AgentSpec::SelfAi, 0.25).unwrap();
        let b = entrant_at(&AgentSpec::SelfAi, 0.75).unwrap();
        let games = setups(&a, &b, 4, false, |n| format!("r747000-seats:{n}"), None).unwrap();
        for game in &games {
            assert_eq!(game.skills[game.a_seat], 0.25, "game {}", game.n);
            assert_eq!(game.skills[game.a_seat.opponent()], 0.75, "game {}", game.n);
        }
        assert_eq!(games[0].skills, PerPlayer::new(0.25, 0.75));
        assert_eq!(games[1].skills, PerPlayer::new(0.75, 0.25));

        let random = entrant(&AgentSpec::Random).unwrap();
        let games = setups(&a, &random, 2, false, |n| format!("r747000-seats:{n}"), None).unwrap();
        assert_eq!(games[0].skills, PerPlayer::new(0.25, AI_SKILL_MAX));
        assert_eq!(games[1].skills, PerPlayer::new(AI_SKILL_MAX, 0.25));
    }

    #[test]
    fn r2214000_a_zero_skill_agent_plays_the_miss_and_replays() {
        jackioh_cards::register_all();
        let zero = entrant_at(&AgentSpec::SelfAi, 0.0).unwrap();
        let random = entrant(&AgentSpec::Random).unwrap();
        let skilled = setups(&zero, &random, 2, false, |n| format!("r2214000-zero:{n}"), None).unwrap();
        let plain = setups(&random, &random, 2, false, |n| format!("r2214000-zero:{n}"), None).unwrap();
        let first = play_games(&skilled).unwrap();
        let second = play_games(&skilled).unwrap();
        let plain = play_games(&plain).unwrap();
        for ((first, second), plain) in first.iter().zip(&second).zip(&plain) {
            assert_eq!(first.log, second.log, "game {}", first.game.n);
            assert!(replays(first).unwrap(), "game {}", first.game.n);
            assert!(first.result.is_some());
            assert_eq!(first.thrown, Vec::<String>::new());
            assert_eq!(first.game.decks, plain.game.decks);
            assert_ne!(first.log, plain.log, "game {}", first.game.n);
        }
    }

    #[test]
    fn r747000_a_mid_skill_game_reproduces_and_replays() {
        jackioh_cards::register_all();
        let a = entrant_at(&AgentSpec::SelfAi, 0.5).unwrap();
        let b = entrant(&AgentSpec::Random).unwrap();
        let mut games = setups(&a, &b, 2, false, |n| format!("r747000-mid:{n}"), None).unwrap();
        for game in &mut games {
            game.self_budget = TEST_BUDGET;
        }
        let first = play_games(&games).unwrap();
        let second = play_games(&games).unwrap();
        for (first, second) in first.iter().zip(&second) {
            assert_eq!(first.hash, second.hash, "game {}", first.game.n);
            assert_eq!(first.log, second.log, "game {}", first.game.n);
            assert!(replays(first).unwrap(), "game {}", first.game.n);
            assert!(first.result.is_some());
            assert_eq!(first.thrown, Vec::<String>::new());
        }
    }

    /// R7673000: at skill 0.5 the `self` seat's misses run and are counted, never at full skill nor for
    /// `random`, and the two runs' records, on the same seeds, file apart.
    #[test]
    fn r7673000_a_half_skill_run_routes_misses_and_files_apart() {
        jackioh_cards::register_all();
        let random = entrant(&AgentSpec::Random).unwrap();
        let run = |skill: f64| {
            let a = entrant_at(&AgentSpec::SelfAi, skill).unwrap();
            let mut games = setups(&a, &random, 2, false, |n| format!("r7673000-route:{n}"), None).unwrap();
            for game in &mut games {
                game.self_budget = TEST_BUDGET;
            }
            play_games(&games).unwrap()
        };
        let (half, full) = (run(0.5), run(AI_SKILL_MAX));
        for (half, full) in half.iter().zip(&full) {
            let (own, other) = (half.game.a_seat, half.game.a_seat.opponent());
            assert_eq!(half.game.seed, full.game.seed);
            assert!(half.misses[own] > 0, "game {}: {:?}", half.game.n, half.misses);
            assert_eq!(full.misses[own], 0, "game {}", full.game.n);
            assert_eq!((half.misses[other], full.misses[other]), (0, 0));
            let line: Value = serde_json::from_str(&duel_line(half, true).unwrap()).unwrap();
            assert_eq!(line["misses"], json!(half.misses[own]));
        }
        let ids = |outcomes: &[ArenaOutcome]| -> Vec<String> {
            records_of(outcomes)
                .unwrap()
                .into_iter()
                .map(|record| record.id)
                .collect()
        };
        let (half_ids, full_ids) = (ids(&half), ids(&full));
        assert_eq!((half_ids.len(), full_ids.len()), (2, 2));
        for id in &half_ids {
            assert!(id.contains(":self-s0.5-vs-random:"), "{id}");
            assert!(!full_ids.contains(id), "{id} is filed by both runs");
        }
        assert!(
            full_ids.iter().all(|id| id.contains(":self-vs-random:")),
            "{full_ids:?}"
        );
    }

    /// R7673000: a `bin:` seat's miss is asked of the agent, so one that cannot answer throws.
    #[test]
    fn r7673000_a_bin_seat_that_misses_asks_the_bin() {
        jackioh_cards::register_all();
        let a = self_entrant();
        let game = setups(&a, &a, 1, false, |n| format!("r7673000-bin:{n}"), None)
            .unwrap()
            .remove(0);
        let options = CreateGameOptions {
            seed: game.seed.clone(),
            decks: game.decks.clone(),
            ..Default::default()
        };
        let state = begin_game(&create_game(&options)).state;
        let seat = seat_to_act(&state).unwrap();
        let mut rng = Rng::new("r7673000-bin", 0);
        let mut host = Live::SelfAi;
        let own = choose_for(
            &mut host,
            AI_SKILL_MIN,
            &state,
            seat,
            "r7673000-bin",
            &mut rng,
            TEST_BUDGET,
        );
        assert!(own.is_ok_and(|choice| choice.missed && choice.action.is_some()));
        let mut mute = Live::Bin(BinAgent::spawn(Path::new("true")).unwrap());
        let mut rng = Rng::new("r7673000-bin", 0);
        let asked = choose_for(
            &mut mute,
            AI_SKILL_MIN,
            &state,
            seat,
            "r7673000-bin",
            &mut rng,
            TEST_BUDGET,
        );
        assert!(asked.is_err(), "the miss was not asked of the bin");
        mute.finish();
    }

    /// R7673000, R7672000: a `bin:` seat's miss counts the probe panics its agent's `miss` answer tells.
    #[test]
    fn r7673000_a_bin_seats_miss_counts_the_panics_its_agent_tells() {
        use std::os::unix::fs::PermissionsExt;
        jackioh_cards::register_all();
        let a = self_entrant();
        let game = setups(&a, &a, 1, false, |n| format!("r7673000-told:{n}"), None)
            .unwrap()
            .remove(0);
        let options = CreateGameOptions {
            seed: game.seed.clone(),
            decks: game.decks.clone(),
            ..Default::default()
        };
        let state = begin_game(&create_game(&options)).state;
        let seat = seat_to_act(&state).unwrap();
        let dir = std::env::temp_dir().join(format!("r7673000-told-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("agent.sh");
        let answer = r#"{"action":null,"rngCursor":5,"stats":{"simPanics":2},"firstSimPanic":"boom"}"#;
        std::fs::write(&path, format!("#!/bin/sh\nread line\necho '{answer}'\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        // A spawn racing another test's fork can find the fresh file busy (ETXTBSY): try again.
        let bin = (0..5)
            .find_map(|_| BinAgent::spawn(&path).ok())
            .expect("the stand-in agent starts");
        let mut told = Live::Bin(bin);
        let mut rng = Rng::new("r7673000-told", 0);
        let choice = choose_for(
            &mut told,
            AI_SKILL_MIN,
            &state,
            seat,
            "r7673000-told",
            &mut rng,
            TEST_BUDGET,
        )
        .unwrap();
        told.finish();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(choice.missed && choice.action.is_none());
        assert_eq!(rng.cursor(), 5);
        assert_eq!(choice.sim_panics, 2);
        assert_eq!(choice.first_sim_panic.as_deref(), Some("boom"));
    }

    /// R7673000: an agent whose `info` lacks `skillMiss` (an older build) plays only at full skill.
    #[test]
    fn r7673000_an_agent_without_its_own_miss_is_refused_below_full_skill() {
        let path = Path::new("old-jackioh");
        let older: InfoAnswer =
            serde_json::from_str(r#"{"generation":7,"lane":"improve","shadowBan":["core-042"]}"#).unwrap();
        assert!(!older.skill_miss);
        let refused = check_own_miss(path, &older, 0.5).unwrap_err().to_string();
        assert!(
            refused.contains("old-jackioh") && refused.contains("rebuild"),
            "{refused}"
        );
        assert!(check_own_miss(path, &older, AI_SKILL_MAX).is_ok());
        let newer = InfoAnswer {
            skill_miss: true,
            ..older
        };
        assert!(check_own_miss(path, &newer, 0.5).is_ok());
    }

    /// R976000: an arena's two seats are dealt by one rule, whatever ban list their entrants carry.
    #[test]
    fn r976000_an_arenas_two_seats_are_dealt_by_one_rule() {
        jackioh_cards::register_all();
        let candidate = self_entrant();
        let mut parent = self_entrant();
        parent.spec = AgentSpec::Bin(PathBuf::from("parent-jackioh"));
        parent.label = "bin-gen11".to_string();
        parent.shadow_ban.push("core-001".to_string());
        assert_ne!(candidate.shadow_ban, parent.shadow_ban);
        let easy = AI_DIFFICULTY.easy;
        let dealt = |seed: &str, seat: PlayerId, banned: Option<Vec<String>>| {
            build_ai_deck(
                &mut Rng::new(&format!("{seed}:deck:{}", seat.as_str()), 0),
                easy.deck_size,
                &AiDeckOptions {
                    banned,
                    mana_cap: Some(easy.mana_cap),
                    ..Default::default()
                },
            )
        };
        let games = setups(&candidate, &parent, 8, false, |n| format!("r976000:{n}"), None).unwrap();
        for game in &games {
            let deck_at = |seat: PlayerId| {
                if seat == PlayerId::P1 {
                    &game.decks.0
                } else {
                    &game.decks.1
                }
            };
            let (own, other) = (game.a_seat, game.a_seat.opponent());
            assert_eq!(
                deck_at(own),
                &dealt(&game.seed, own, None),
                "game {}: the candidate's seat is not dealt as the gates deal",
                game.n
            );
            assert_eq!(
                deck_at(other),
                &dealt(&game.seed, other, Some(parent.shadow_ban.clone())),
                "game {}: the parent's seat is not dealt by the same rule",
                game.n
            );
        }
    }

    #[test]
    fn civil_dates_count_from_the_epoch() {
        let civil_date = |days: i64| utc_date_of(days * SECONDS_PER_DAY);
        assert_eq!(civil_date(0), "1970-01-01");
        assert_eq!(civil_date(19_723), "2024-01-01");
        assert_eq!(civil_date(19_782), "2024-02-29");
        assert_eq!(civil_date(-1), "1969-12-31");
    }

    #[test]
    fn r1489000_a_self_seat_starved_of_budget_counts_its_fallbacks_in_the_outcome() {
        jackioh_cards::register_all();
        let mut game = setups(
            &self_entrant(),
            &entrant(&AgentSpec::Random).unwrap(),
            1,
            false,
            |n| format!("r1489000-starved:{n}"),
            None,
        )
        .unwrap()
        .remove(0);
        assert_eq!(game.self_budget, AI_GATE_BUDGET);
        game.self_budget = SearchBudget {
            nodes: 0,
            lethal_nodes: 0,
            ..AI_GATE_BUDGET
        };
        let outcome = play_game(&game).unwrap();
        let own = game.a_seat;
        assert!(outcome.fallbacks[own] > 0, "{:?}", outcome.fallbacks);
        assert_eq!(outcome.fallbacks[own.opponent()], 0);
        assert_eq!(outcome.sim_panics, PerPlayer::new(0, 0));
        assert_eq!(outcome.first_sim_panic, None);
        assert!(
            outcome
                .faults()
                .contains(&format!("{}: {} fallbacks", own.as_str(), outcome.fallbacks[own])),
            "{:?}",
            outcome.faults()
        );
        let line: Value = serde_json::from_str(&duel_line(&outcome, true).unwrap()).unwrap();
        assert_eq!(line["fallbacks"], json!(outcome.fallbacks[own]));
        assert_eq!(line["simPanics"], json!(0));
    }

    #[test]
    fn r1489000_a_bin_agents_verbose_answer_tells_its_fallback_and_its_search_panics() {
        assert_eq!(
            told_of(
                &json!({"action":{"type":"endTurn"},"rngCursor":3,"reason":"fallback","line":[],"stats":{"nodes":0,"simPanics":2}})
            ),
            (true, 2)
        );
        assert_eq!(
            told_of(
                &json!({"action":{"type":"endTurn"},"rngCursor":3,"reason":"search","line":[],"stats":{"nodes":1,"simPanics":0}})
            ),
            (false, 0)
        );
        assert_eq!(told_of(&json!({"action":null,"rngCursor":0})), (false, 0));
        assert_eq!(
            told_of(
                &json!({"action":{"type":"endTurn"},"rngCursor":3,"reason":"search","line":[],"stats":{"nodes":1}})
            ),
            (false, 0)
        );
    }

    #[test]
    fn r7672000_an_arena_seats_skill_miss_counts_its_probe_panics_in_its_faults() {
        use jackioh_engine::testkit::{CardScripts, Script, hook, register_scripts, registered_scripts};
        const COIN_PANIC: &str = "arena-test R7672000: The Coin's play panicked";
        jackioh_cards::register_all();
        let missing = entrant_at(&AgentSpec::SelfAi, AI_SKILL_MIN).unwrap();
        let game = setups(
            &missing,
            &missing,
            1,
            false,
            |n| format!("r7672000-miss:{n}"),
            None,
        )
        .unwrap()
        .remove(0);
        assert_eq!(game.skills, PerPlayer::new(AI_SKILL_MIN, AI_SKILL_MIN));
        // The seat going second is dealt The Coin (R244), whose play now panics; `register_scripts` holds
        // for this thread only, and `play_game` plays on it.
        let script = Script {
            cry: Some(hook(|_ctx| -> Vec<jackioh_engine::Effect> {
                panic!("{COIN_PANIC}")
            })),
            ..Script::default()
        };
        let mut scripts = registered_scripts();
        scripts.insert(
            jackioh_engine::COIN_DEF_ID.to_string(),
            CardScripts {
                base: script.clone(),
                radiant: script,
            },
        );
        register_scripts(scripts);

        let outcome = play_game(&game).unwrap();
        assert!(
            outcome.sim_panics.p1 + outcome.sim_panics.p2 >= 1,
            "{:?}",
            outcome.sim_panics
        );
        let first = outcome
            .first_sim_panic
            .clone()
            .expect("the first panic keeps its message");
        assert_eq!(first.message, COIN_PANIC);
        assert!(
            outcome.faults().contains(&format!(
                "{}: {} search panics, the first: {COIN_PANIC}",
                first.seat.as_str(),
                outcome.sim_panics[first.seat]
            )),
            "{:?}",
            outcome.faults()
        );
        let line: Value = serde_json::from_str(&duel_line(&outcome, true).unwrap()).unwrap();
        assert_eq!(
            line["simPanics"],
            json!(outcome.sim_panics.p1 + outcome.sim_panics.p2)
        );
    }

    #[test]
    fn format_conflicts_with_set() {
        use clap::Parser;
        #[derive(Parser)]
        struct Cli {
            #[command(flatten)]
            args: Args,
        }
        let parse = |words: &[&str]| {
            Cli::try_parse_from(std::iter::once("arena").chain(words.iter().copied())).map(|cli| cli.args)
        };
        assert!(
            parse(&[
                "--a",
                "self",
                "--b",
                "random",
                "--format",
                "core",
                "--set",
                "improve-dev",
            ])
            .is_err(),
            "--format with --set is refused"
        );
        let args = parse(&[
            "--a", "self", "--b", "random", "--format", "core", "--seed", "x", "--games", "2",
        ])
        .unwrap();
        assert_eq!(args.format, Some(Format::Core));
        assert!(
            parse(&[
                "--a", "self", "--b", "random", "--format", "bogus", "--seed", "x", "--games", "2",
            ])
            .is_err(),
            "an unknown format names none of core, classic, meditative, stinkyscape"
        );
    }

    #[test]
    fn format_core_deals_only_core_cards() {
        jackioh_cards::register_all();
        let sets_of: std::collections::HashMap<&str, jackioh_engine::SetName> =
            jackioh_engine::query(&jackioh_engine::CatalogQueryArgs::default())
                .into_iter()
                .map(|def| (def.id.as_str(), def.set))
                .collect();
        let a = self_entrant();
        let b = entrant(&AgentSpec::Random).unwrap();
        let games = setups(
            &a,
            &b,
            4,
            true,
            |d| format!("format-core:{d}"),
            Some(Format::Core),
        )
        .unwrap();
        for game in &games {
            assert_eq!(game.format, Some(Format::Core));
            for deck in [&game.decks.0, &game.decks.1] {
                assert!(!deck.is_empty());
                for id in deck {
                    let set = sets_of
                        .get(id.as_str())
                        .copied()
                        .unwrap_or_else(|| panic!("{id} is no catalog card"));
                    assert!(Format::Core.holds(set), "{id} is of {set}, outside Core");
                }
            }
        }
        // A paired deal shares its decks across the seats' swap, and the two deals differ.
        assert_eq!(games[0].decks, games[1].decks);
        assert_eq!(games[2].decks, games[3].decks);
        assert_ne!(games[0].decks, games[2].decks);
        // The default path is unchanged: no format on the game.
        let plain = setups(&a, &b, 2, false, |n| format!("format-plain:{n}"), None).unwrap();
        assert!(plain.iter().all(|game| game.format.is_none()));
    }

    #[test]
    fn format_games_file_their_format() {
        jackioh_cards::register_all();
        let a = self_entrant();
        let b = entrant(&AgentSpec::Random).unwrap();
        let mut games = setups(
            &a,
            &b,
            1,
            false,
            |n| format!("format-record:{n}"),
            Some(Format::Core),
        )
        .unwrap();
        games.extend(setups(&a, &b, 1, false, |n| format!("plain-record:{n}"), None).unwrap());
        for game in &mut games {
            game.self_budget = TEST_BUDGET;
        }
        let outcomes = play_games(&games).unwrap();
        for outcome in &outcomes {
            assert!(outcome.result.is_some(), "{} has no result", outcome.game.seed);
        }
        let records = records_of(&outcomes).unwrap();
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].format, Some(Format::Core));
        assert_eq!(records[1].format, None);
        // R6369000: the live game and its fold play in the filed format, so mid-game pools prefer
        // its sets; the plain game and its fold play in none.
        for (outcome, want) in outcomes.iter().zip([Some(Format::Core), None]) {
            let args = fold_args(outcome).unwrap();
            assert_eq!(args.format, want, "{} folds in {want:?}", outcome.game.seed);
            assert_eq!(
                fold(&args).state.format,
                want,
                "{} plays in {want:?}",
                outcome.game.seed
            );
            assert!(replays(outcome).unwrap(), "{} replays", outcome.game.seed);
        }
        let text = records
            .iter()
            .map(jackioh_cards::versions::game_record_line)
            .collect::<Vec<_>>()
            .join("\n")
            + "\n";
        let rows: Vec<Value> = text
            .lines()
            .map(|line| serde_json::from_str(line).expect("a filed row parses"))
            .collect();
        assert_eq!(rows[0].get("format"), Some(&json!("core")));
        assert!(rows[1].get("format").is_none());
        let back = jackioh_cards::versions::read_game_record_lines(&text).expect("a mixed file reads");
        assert_eq!(back, records);
    }
}
