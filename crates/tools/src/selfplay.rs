//! `cargo jackioh selfplay`: self-play game logs (#1006), which `classify` plays on two builds and
//! compares (R1365000). The AI plays itself at `AI_GATE_BUDGET`, the browser's budget, on a development
//! run's deals (R258), through `arena::play_game`, each seat seeing only `redact` (R185). Game `n`'s seed
//! is `<base>:<n>`, and a log replays exactly from its seed.
//!
//! Each game is one JSON line (`SelfplayGame`) in game order, so the file is byte-identical for the same
//! base and games whatever `RAYON_NUM_THREADS` says (R1006001). A turn over `SELFPLAY_TURN_ACTIONS`
//! actions ends its game without a result (R1006005), as does a search that runs a board to a settle cap
//! (§10.3, R1006007). A game with a refused action, a fallback or a caught panic is marked with `faults`
//! (R1489000). A base naming a training gate's hold-out deals (`arena::is_gate_seed_base`, R850001) or
//! the improve lane's dev set is refused, so no game repeats a gate's or screen's deal (R1006002).

use std::io::{BufWriter, Write};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Instant;

use anyhow::{Context, bail};
use jackioh_ai::{AI_GATE_BUDGET, SearchBudget, ai_generation, dev_game_config};
use jackioh_engine::{Action, GameResult, PerPlayer, PlayerId};
use serde::{Deserialize, Serialize};

use crate::arena::{AgentSpec, ArenaGame, ArenaOutcome, SeedSet, play_game};
use rayon::prelude::*;

#[derive(clap::Args, Debug)]
pub struct Args {
    /// Games to play: `--from` to `--from + games − 1`.
    #[arg(long)]
    pub games: i32,
    /// The first game's number (game n's seed is `<base>:<n>`), so shards of one export never overlap.
    #[arg(long, default_value_t = 1)]
    pub from: i32,
    /// The seed base. Never a training gate's (`improve`, `unban`, …) nor the dev set's (`improve-dev`).
    #[arg(long)]
    pub seed: String,
    /// The directory the log file goes to: `<out>/selfplay-<base>-<first>-<last>.jsonl`.
    #[arg(long)]
    pub out: PathBuf,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SelfplayGame {
    pub seed: String,
    pub decks: (Vec<String>, Vec<String>),
    pub log: Vec<Action>,
    pub hash: String,
    pub result: Option<GameResult>,
    pub turns: i32,
    /// The catalog version played on (R767000), under which the log replays.
    pub catalog: String,
    pub commit: String,
    /// R1367000: the AI generation (`crates/ai/generation.json`) that played both seats; absent before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ai_generation: Option<i32>,
    /// R1371000: the scheme `catalog` is named by (`VERSIONS_SCHEME`); absent before the version retcon;
    /// an older one (R2532000) is read through `patches/aliases.json`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub versions: Option<u32>,
    /// R1489000: the game's faults (`ArenaOutcome::faults`); absent from a clean or older game.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub faults: Vec<String>,
}

/// R1006005: the most actions one turn may take. A whole game takes about 60, so only an endless combo
/// reaches it (#1006), which would run to `ARENA_MAX_ACTIONS`. Such a game ends without a result.
pub(crate) const SELFPLAY_TURN_ACTIONS: usize = 100;

/// R1006002: whether a base names deals a screen or gate plays: a gate's hold-out deals or the improve
/// lane's dev set (`--set improve-dev`).
pub(crate) fn refused_base(base: &str) -> Option<String> {
    if crate::arena::is_gate_seed_base(base) {
        return Some(format!(
            "selfplay: the seed base \"{base}\" names a training gate's hold-out deals (R850001, R1006002)"
        ));
    }
    let dev = SeedSet::ImproveDev.base();
    if base
        .strip_prefix(dev)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(':'))
    {
        return Some(format!(
            "selfplay: the seed base \"{base}\" names the improve lane's dev set, which the screens play (R1006002)"
        ));
    }
    None
}

fn setups(base: &str, from: i32, games: i32) -> Vec<ArenaGame> {
    (from..from + games)
        .map(|n| {
            let config = dev_game_config(n, base, Some(AI_GATE_BUDGET));
            ArenaGame {
                n,
                seed: config.seed,
                decks: config.decks,
                seats: PerPlayer::new(AgentSpec::SelfAi, AgentSpec::SelfAi),
                skills: PerPlayer::new(jackioh_ai::AI_SKILL_MAX, jackioh_ai::AI_SKILL_MAX),
                a_seat: PlayerId::P1,
                labels: ("self".to_string(), "self".to_string()),
                paired: false,
                format: None,
                turn_actions: Some(SELFPLAY_TURN_ACTIONS),
                stop_unsettled: true,
                self_budget: AI_GATE_BUDGET,
            }
        })
        .collect()
}

pub(crate) const UNKNOWN_COMMIT: &str = "unknown";

fn commit() -> String {
    build_commit().unwrap_or_else(|| UNKNOWN_COMMIT.to_string())
}

/// R1367000: the commit this tool was built from, filed as the games' build: `$GITHUB_SHA` on CI, else
/// `HEAD`; `None` without git. Read once per run.
pub(crate) fn build_commit() -> Option<String> {
    static COMMIT: OnceLock<Option<String>> = OnceLock::new();
    COMMIT
        .get_or_init(|| {
            if let Ok(sha) = std::env::var("GITHUB_SHA")
                && !sha.is_empty()
            {
                return Some(sha);
            }
            std::process::Command::new("git")
                .args(["rev-parse", "HEAD"])
                .current_dir(env!("CARGO_MANIFEST_DIR"))
                .output()
                .ok()
                .filter(|out| out.status.success())
                .and_then(|out| String::from_utf8(out.stdout).ok())
                .map(|text| text.trim().to_string())
                .filter(|text| !text.is_empty())
        })
        .clone()
}

fn game_of(outcome: ArenaOutcome, catalog: &str, commit: &str) -> SelfplayGame {
    let faults = outcome.faults();
    SelfplayGame {
        seed: outcome.game.seed,
        decks: outcome.game.decks,
        log: outcome.log,
        hash: outcome.hash,
        result: outcome.result,
        turns: outcome.turns,
        catalog: catalog.to_string(),
        commit: commit.to_string(),
        versions: Some(jackioh_engine::config::VERSIONS_SCHEME),
        ai_generation: ai_generation(),
        faults,
    }
}

pub(crate) fn file_name(base: &str, from: i32, games: i32) -> String {
    let safe: String = base
        .chars()
        .map(|c| if c == ':' || c == '/' || c == '\\' { '_' } else { c })
        .collect();
    format!("selfplay-{safe}-{from}-{}.jsonl", from + games - 1)
}

const CHUNK_GAMES: i32 = 64;

const SLOW_GAME_SECONDS: f64 = 60.0;

pub(crate) fn play_chunks(
    base: &str,
    from: i32,
    games: i32,
    commit: &str,
    sink: impl FnMut(&[SelfplayGame]) -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    play_chunks_at(base, from, games, commit, AI_GATE_BUDGET, sink)
}

fn play_chunks_at(
    base: &str,
    from: i32,
    games: i32,
    commit: &str,
    budget: SearchBudget,
    mut sink: impl FnMut(&[SelfplayGame]) -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    jackioh_cards::register_all();
    let catalog = jackioh_cards::catalog_version();
    let end = from + games;
    let mut start = from;
    while start < end {
        let count = CHUNK_GAMES.min(end - start);
        eprintln!(
            "{}",
            serde_json::json!({ "selfplay": "chunk", "from": start, "to": start + count - 1, "of": end - 1 })
        );
        let mut batch = setups(base, start, count);
        for game in &mut batch {
            game.self_budget = budget;
        }
        let played: Vec<(ArenaOutcome, f64)> = batch
            .par_iter()
            .map(|game| {
                let clock = Instant::now();
                play_game(game).map(|outcome| (outcome, clock.elapsed().as_secs_f64()))
            })
            .collect::<anyhow::Result<_>>()?;
        let mut lines = Vec::with_capacity(played.len());
        for (outcome, seconds) in played {
            if seconds > SLOW_GAME_SECONDS {
                eprintln!(
                    "{}",
                    serde_json::json!({
                        "selfplay": "slow game", "seed": outcome.game.seed, "seconds": seconds.round(),
                        "turns": outcome.turns, "actions": outcome.log.len(), "result": outcome.result.is_some(),
                    })
                );
            }
            lines.push(game_of(outcome, catalog, commit));
        }
        sink(&lines)?;
        start += count;
    }
    Ok(())
}

#[cfg(test)]
pub(crate) fn play_at(
    base: &str,
    from: i32,
    games: i32,
    commit: &str,
    budget: SearchBudget,
) -> anyhow::Result<Vec<SelfplayGame>> {
    let mut all = Vec::new();
    play_chunks_at(base, from, games, commit, budget, |chunk| {
        all.extend_from_slice(chunk);
        Ok(())
    })?;
    Ok(all)
}

pub fn run(args: Args) -> anyhow::Result<()> {
    if let Some(refusal) = refused_base(&args.seed) {
        bail!("{refusal}");
    }
    if args.games < 1 {
        bail!("selfplay: --games must be at least 1, not {}", args.games);
    }
    if args.from < 1 {
        bail!("selfplay: --from must be at least 1, not {}", args.from);
    }
    let path = args.out.join(file_name(&args.seed, args.from, args.games));
    std::fs::create_dir_all(&args.out)
        .with_context(|| format!("selfplay: cannot create {}", args.out.display()))?;
    let file = std::fs::File::create(&path)
        .with_context(|| format!("selfplay: cannot create {}", path.display()))?;
    let mut writer = BufWriter::new(file);
    let (mut played, mut finished, mut faulted, mut turns, mut catalog) =
        (0usize, 0usize, 0usize, 0i64, None::<String>);
    play_chunks(&args.seed, args.from, args.games, &commit(), |chunk| {
        for game in chunk {
            serde_json::to_writer(&mut writer, game)?;
            writer.write_all(
                b"
",
            )?;
            played += 1;
            finished += usize::from(game.result.is_some());
            faulted += usize::from(!game.faults.is_empty());
            turns += i64::from(game.turns);
            catalog.get_or_insert_with(|| game.catalog.clone());
        }
        writer
            .flush()
            .with_context(|| format!("selfplay: cannot write {}", path.display()))
    })?;
    println!(
        "{}",
        serde_json::json!({
            "out": path.display().to_string(),
            "games": played,
            "finished": finished,
            "faulted": faulted,
            "turns": turns,
            "catalog": catalog,
        })
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arena::TEST_BUDGET;

    #[test]
    fn r1006002_a_gate_or_dev_set_base_is_refused_and_any_other_is_not() {
        for base in [
            "improve",
            "improve:abc",
            "unban",
            "unban:1",
            "improve-dev",
            "improve-dev:7",
        ] {
            assert!(refused_base(base).is_some(), "{base} should be refused");
        }
        for base in ["learned", "learned:1", "improvement", "dev", "export-2026-10-16"] {
            assert!(refused_base(base).is_none(), "{base} should be allowed");
        }
    }

    #[test]
    fn r1367000_the_build_commit_is_a_full_hash() {
        let built = build_commit().expect("CI names the commit, and a checkout has a HEAD");
        assert!(
            built.len() == 40 && built.bytes().all(|byte| byte.is_ascii_hexdigit()),
            "{built}"
        );
        assert_eq!(commit(), built);
    }

    #[test]
    fn r1006005_a_turn_past_the_ceiling_ends_the_game_without_a_result() {
        jackioh_cards::register_all();
        let mut game = setups("selfplay-ceiling", 1, 1).remove(0);
        assert_eq!(game.turn_actions, Some(SELFPLAY_TURN_ACTIONS));
        game.turn_actions = Some(1);
        let outcome = play_game(&game).unwrap();
        assert_eq!(outcome.result, None);
        assert!(
            outcome.thrown.iter().any(|why| why.contains("R1006005")),
            "{:?}",
            outcome.thrown
        );
        assert!(outcome.turns <= 2, "it ended in its first turn");
        assert!(game.stop_unsettled, "R1006007");
        let line = game_of(outcome, jackioh_cards::catalog_version(), "test");
        assert_eq!(line.result, None);
    }

    /// R1006007: watched work gives its value past any panic that is not a settle cap's, and its watcher
    /// stops waiting at a cap's first panic.
    #[test]
    fn r1006007_the_watcher_stops_waiting_at_a_settle_caps_first_panic() {
        use crate::arena::watch_unsettled;
        use std::panic::catch_unwind;
        assert_eq!(watch_unsettled(|| 7), Some(7));
        assert_eq!(
            watch_unsettled(|| catch_unwind(|| panic!("an endTurn's opponent draw threw")).is_err()),
            Some(true),
            "another panic is the work's own"
        );
        let (release, wait) = std::sync::mpsc::channel::<()>();
        let watched = watch_unsettled(move || {
            let _ = catch_unwind(|| panic!("the resolution loop did not settle in 3 passes (§10.3)"));
            let _ = wait.recv();
            7
        });
        assert_eq!(watched, None);
        drop(release);
    }

    #[test]
    fn r1006007_every_settle_cap_panics_with_the_counted_words() {
        let sources = [
            include_str!("../../engine/src/triggers.rs"),
            include_str!("../../engine/src/state_check.rs"),
            include_str!("../../engine/src/effects/combat.rs"),
        ];
        let caps: Vec<&str> = sources
            .iter()
            .flat_map(|source| source.lines())
            .filter(|line| line.contains("panic!(") && line.contains("passes"))
            .collect();
        assert!(caps.len() >= 4, "{caps:?}");
        for cap in caps {
            assert!(cap.contains(crate::arena::UNSETTLED_PANIC), "{cap}");
        }
    }

    #[test]
    fn the_file_name_names_the_base_and_the_range() {
        assert_eq!(file_name("export:a", 101, 50), "selfplay-export_a-101-150.jsonl");
    }

    #[test]
    #[ignore = "daily: six games at TEST_BUDGET; r1006001_two_small_games_give_byte_identical_lines_on_one_or_two_threads plays four smaller per pull request"]
    fn r1006001_the_same_base_and_count_give_byte_identical_lines_on_one_or_four_threads() {
        lines_are_identical_on(4, 3, TEST_BUDGET);
    }

    /// The search is cut to a few nodes: the rule is the fan-out's order, not the AI's play.
    #[test]
    fn r1006001_two_small_games_give_byte_identical_lines_on_one_or_two_threads() {
        lines_are_identical_on(
            2,
            2,
            SearchBudget {
                nodes: 10,
                lethal_nodes: 5,
                ..TEST_BUDGET
            },
        );
    }

    fn lines_are_identical_on(threads: usize, games: i32, budget: SearchBudget) {
        let one = rayon::ThreadPoolBuilder::new().num_threads(1).build().unwrap();
        let many = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap();
        let text = |games: Vec<SelfplayGame>| -> String {
            games
                .iter()
                .map(|game| serde_json::to_string(game).unwrap())
                .collect::<Vec<_>>()
                .join("\n")
        };
        let a = one.install(|| play_at("selfplay-test", 1, games, "test", budget).unwrap());
        let b = many.install(|| play_at("selfplay-test", 1, games, "test", budget).unwrap());
        assert_eq!(a.len(), games as usize);
        assert_eq!(text(a), text(b));
    }

    #[test]
    fn r1489000_a_game_with_a_fallback_is_marked_with_its_faults() {
        jackioh_cards::register_all();
        let mut game = setups("selfplay-starved", 1, 1).remove(0);
        game.self_budget = jackioh_ai::SearchBudget {
            nodes: 0,
            lethal_nodes: 0,
            ..AI_GATE_BUDGET
        };
        let outcome = play_game(&game).unwrap();
        assert!(outcome.result.is_some(), "the starved game still finishes");
        let build = jackioh_cards::catalog_version();
        let line = game_of(outcome, build, "test");
        assert!(
            line.faults.iter().any(|fault| fault.ends_with(" fallbacks")),
            "{:?}",
            line.faults
        );
        let mut clean = line.clone();
        clean.faults.clear();
        let text = serde_json::to_string(&clean).unwrap();
        assert!(!text.contains("\"faults\""), "{text}");
        assert_eq!(serde_json::from_str::<SelfplayGame>(&text).unwrap(), clean);
    }
}
