//! `cargo jackioh stats [--games N] [--from N] [--patch v] [--series name] [--force id] [--out file]`
//! (SPEC §9.11, R378; SURFACE §12): an internal AI development run of this checkout's build. It plays
//! AI-against-AI All Random games (`crates/ai/src/dev_run.rs`), writes each as a one-line JSON game record
//! and prints the run's card win rates. Records are tagged `source: "dev"` under the patch tested, so no
//! live figure counts them unless asked (`stats-cards --source=dev`).
//!
//! ```text
//! cargo jackioh stats                               AI_DEV_RUN.games games of the "dev" series,
//!                                                   tagged with the newest patch in patches.json
//! cargo jackioh stats --games 50 --from 51          games 51-100, a shard to run on another machine
//! cargo jackioh stats --patch v0.2.5 --out v0.2.5.jsonl
//!                                                   a pre-release run of v0.2.5, kept in a file
//! cargo jackioh stats --series tuning-a             another seed series: other games
//! cargo jackioh stats --from 1 --games 20000 --out-every 50 --out dir
//!                                                   each 50 games by number to
//!                                                   dir/<series>-<patch>-<first>.jsonl as soon as all
//!                                                   50 have finished (the gather lane's files)
//! cargo jackioh stats --force core-090 --out a.jsonl
//!                                                   core-090 in one seat's deck in every game, p1's in
//!                                                   odd games and p2's in even ones (R1284000)
//! cargo jackioh stats compare --before a.jsonl --after b.jsonl --card core-090
//!                                                   two such runs of the same seeds, on two builds,
//!                                                   compared on the seat that holds the card (R1284000)
//! ```
//!
//! `stats report <file>…` prints R377's card win rates over record files with no database, with
//! `stats-cards`' flags (the `analysis/` notebooks' figures are checked against these). `--games` prints
//! the game figures per patch, mode and source instead: the first seat's wins of the decided games with a
//! 95% Wilson interval (unknown when every game was drawn, R2567000), endings, lengths and R1256000's
//! counts, unknown (not zero) in a record older than them. A forced run files under `dev-force-<id>`, for
//! `compare` and `report`, never `stats-import` (R1284000). `sample-size` prints the games a gather run
//! needs at this build's deal pool (`sample_size.rs`, #2888). `report --versions` prints every deck card's
//! play versions with their figures (R4675000, R4675001), the table `GET /api/stats/versions` sends.

use std::collections::BTreeMap;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError, mpsc};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, anyhow};
use indexmap::{IndexMap, IndexSet};
use serde_json::Value;

use jackioh_ai::{
    AI_DEV_RUN, DEV_NEW_CARD_WEIGHT, DevRunOptions, EvenDeal, SHADOW_BAN, SHADOW_WATCH, dev_game_record,
};
use jackioh_engine::config::SWING_FIELD_MIN_ROWS;
use jackioh_engine::{
    CardChoicesRow, CardStats, CardStatsFilter, CardStatsReport, CardWindow, CatalogQueryArgs, CreatedStats,
    DEFAULT_CARD_STATS_FILTER, DEV_RECORD_ID_PREFIX, FORCED_SERIES_PREFIX, GAME_MODES, GameFigures,
    GameGroup, GameMode, GameRecord, GameReport, ModeFilter, PILOT_FILTERS, PatchStep, PilotFilter,
    PlayVersionQuery, PlayVersionTable, PlayerId, SOURCE_FILTERS, SourceFilter, StatsTotals, SwingFigures,
    SwingReport, SwingTally, Tally, WindowQuery, WindowRequest, WindowedCard, WindowedCreated,
    WindowedReport, Winner, adjusted_win_rate, card_family, card_stats, card_stats_of, card_window,
    created_played_delta, describe_filter, drawn_delta, format_card_choices, format_card_stats, format_delta,
    format_play_versions, format_swing, format_tally, game_report, newest_shipped_set, not_drawn,
    play_version_figures, query, record_matches, stats_field, swing_baseline, swing_report, swing_rows_of,
    windowed_card_stats,
};
use serde::Serialize;

use crate::arena::{SCREEN_MIN_DECIDED, decided_of, paired_interval, wilson_interval};
use crate::{golden, sample_size, win_probability};

const SECONDS_DECIMALS: usize = 1;

/// R1676000: the series the retired learn lane's exports were filed under; `--series` refuses one that
/// begins with it, as both databases still hold those records.
const SELFPLAY_SERIES_PREFIX: &str = "selfplay:";

const PERCENT_DECIMALS: usize = 1;

/// A mean or a per-set figure prints with this many decimals.
const MEAN_DECIMALS: usize = 2;

const PERCENT: f64 = 100.0;

/// `crates/cards/patches/patches.json`, the card patch history (R388).
const PATCHES_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../cards/patches/patches.json");

/// R388: the newest patch is the last one `patches.json` lists.
fn newest_patch(list: &Value) -> Result<String> {
    let newest = list.as_array().and_then(|entries| entries.last());
    match newest
        .and_then(|entry| entry.get("version"))
        .and_then(Value::as_str)
    {
        Some(version) if !version.is_empty() => Ok(version.to_string()),
        _ => Err(anyhow!("{PATCHES_PATH} names no newest patch (R388)")),
    }
}

/// A positive integer option (`--games`, `--from` and `--out-every`).
fn count(name: &str, raw: &str) -> Result<i32, String> {
    match raw.parse::<i32>() {
        Ok(value) if value >= 1 => Ok(value),
        _ => Err(format!(
            "--{name} must be a positive integer (got {}).",
            serde_json::to_string(raw).unwrap_or_default()
        )),
    }
}

fn games_count(raw: &str) -> Result<i32, String> {
    count("games", raw)
}

fn from_count(raw: &str) -> Result<i32, String> {
    count("from", raw)
}

fn out_every_count(raw: &str) -> Result<i32, String> {
    count("out-every", raw)
}

/// `cargo jackioh stats …` (TS `DevRunArgs`, read by clap where TS's `parseDevRunArgs` read
/// `--flag=value` by hand; clap takes `--games 50` and `--games=50` alike, and refuses an option it
/// does not know with exit 2).
#[derive(clap::Args, Debug, Clone, PartialEq)]
#[command(args_conflicts_with_subcommands = true)]
pub struct Args {
    /// How many games. Default AI_DEV_RUN.games.
    #[arg(long, value_parser = games_count)]
    pub games: Option<i32>,
    /// The first game's number, so shards of a run on other machines never overlap. Default 1.
    #[arg(long, value_parser = from_count, default_value_t = 1)]
    pub from: i32,
    /// The patch the run tests. Default: the newest in patches.json.
    #[arg(long, value_name = "VERSION")]
    pub patch: Option<String>,
    /// The seed series. Default AI_DEV_RUN.series ("dev"). Refused with --force (R1284000).
    #[arg(long, value_name = "NAME")]
    pub series: Option<String>,
    /// R1284000: deal this card to p1 in odd games and p2 in even ones; a token goes in through its card (R279).
    #[arg(long, value_name = "ID")]
    pub force: Option<String>,
    /// R9133000: deal every card about as often, and twice as often the newest set's and those changed
    /// since the day's patch. Needs a --series of its own, as its record ids would be a plain run's.
    #[arg(long, requires = "series", conflicts_with = "force")]
    pub even: bool,
    /// Write the records here, one JSON line per game (`stats-import` reads it). With --out-every, the
    /// directory the files go to.
    #[arg(long, value_name = "FILE")]
    pub out: Option<PathBuf>,
    /// Each N games by number, from --from, to a file of their own in --out,
    /// `<series>-<patch>-<first game>.jsonl`, as soon as every one of them has finished, so a slow game
    /// holds back only its own file (the gather lane files each as it appears).
    #[arg(long, value_name = "N", value_parser = out_every_count)]
    pub out_every: Option<i32>,
    /// R6019000: with --out-every, list each game here as it finishes (`played_line`).
    #[arg(long, value_name = "FILE", requires = "out_every")]
    pub played: Option<PathBuf>,
    /// R6019001: with --out-every, a deadline in Unix seconds. Past it no game that would begin a new
    /// file starts, the games of each file begun are played out, and the run ends, so the deadline
    /// leaves no file unwritten.
    #[arg(long, value_name = "UNIX_SECONDS", requires = "out_every")]
    pub stop_at: Option<u64>,
    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(clap::Subcommand, Debug, Clone, PartialEq)]
pub enum Command {
    /// R377's card win rates over record files, with no database, or with --games the game figures.
    Report(ReportArgs),
    /// R1284000: two forced runs compared: the holder's win rate before and after, and the paired difference.
    Compare(CompareArgs),
    /// #2888: the games a gather run needs for the card win rates at this build's deal pool.
    SampleSize(sample_size::Args),
    /// R4552000: the win probability's weights fit over record files' turn rows, to paste into
    /// crates/engine/src/config.rs.
    Calibrate(win_probability::Args),
}

/// `cargo jackioh stats compare --before <file>… --after <file>… --card <id>`: two runs of
/// `stats --force <id>` over the same seeds on two builds (R1284000).
#[derive(clap::Args, Debug, Clone, PartialEq)]
pub struct CompareArgs {
    /// The run on the build before the change: record files, read in the order named.
    #[arg(long, required = true, num_args = 1.., value_name = "FILE")]
    pub before: Vec<PathBuf>,
    /// The run on the build after it.
    #[arg(long, required = true, num_args = 1.., value_name = "FILE")]
    pub after: Vec<PathBuf>,
    /// The card both runs forced, read as it is written in the records' decks (a token is not resolved).
    #[arg(long, value_name = "ID")]
    pub card: String,
}

/// `cargo jackioh stats report <file>… [--source] [--mode] [--patch] [--pilot] [--card] [--games] [--json]`:
/// `jackioh-server stats-cards`' flags and defaults (R378: live games unless `--source` says
/// otherwise; R807000: every counted seat merged unless `--pilot` names a side), over record
/// files instead of the database.
#[derive(clap::Args, Debug, Clone, PartialEq)]
pub struct ReportArgs {
    /// Record files, one GameRecord per line, read in the order named.
    #[arg(required = true, value_name = "FILE")]
    pub files: Vec<PathBuf>,
    /// Live games (the default), an AI development run's, or both: live, dev or all.
    #[arg(long, value_parser = source_filter, default_value_t = DEFAULT_CARD_STATS_FILTER.source)]
    pub source: SourceFilter,
    /// One match type: bo1, bo3 or random. Default: every mode.
    #[arg(long, value_parser = game_mode)]
    pub mode: Option<GameMode>,
    /// One patch, as patches.json names it. Default: every patch.
    #[arg(long, value_name = "VERSION")]
    pub patch: Option<String>,
    /// The seats counted: human, ai or unified (every seat). Default: unified, every counted
    /// seat; human reads the people's sides only, ai the bots' (R807000).
    #[arg(long, value_parser = pilot_filter)]
    pub pilot: Option<PilotFilter>,
    /// One card's row only.
    #[arg(long, value_name = "ID")]
    pub card: Option<String>,
    /// The game figures instead of the card win rates (per patch, mode and source). Not with --card.
    #[arg(long, conflicts_with = "card")]
    pub games: bool,
    /// R1367000: each card over its own window at this version, as `/api/stats/cards` reads it
    /// (`windowed_card_stats`): live games once the window, or else its previous one, has
    /// `PUBLIC_STATS_MIN_LIVE_GAMES`, development games padding it otherwise. `--pilot` names a
    /// live game's seats counted. Not with --source, --mode, --patch or --games.
    #[arg(long, value_name = "VERSION", conflicts_with_all = ["source", "mode", "patch", "games"])]
    pub window: Option<String>,
    /// R4675001: every deck card's play versions (R4675000) with their figures, as `/api/stats/versions`
    /// sends them (`play_version_figures`): a version's live games once the live games on its span reach
    /// `PUBLIC_STATS_MIN_LIVE_GAMES`, live and development games together otherwise. `--mode` and `--pilot`
    /// name what it counts, `--card` one card's. Not with --source, --patch, --games or --window.
    #[arg(long, conflicts_with_all = ["source", "patch", "games", "window"])]
    pub versions: bool,
    /// The report as JSON, as `stats-cards --json` prints it.
    #[arg(long)]
    pub json: bool,
    /// R4552001: each card's play term, Board swing, Swing, raw RMS and Decisiveness (`swing_report`),
    /// each figure's split-half reliability (odd records against even ones) and the correlation of the
    /// deck cards' Swing with their adjusted win rate, after the table. Not with --games, --window or
    /// --json.
    #[arg(long, conflicts_with_all = ["games", "window", "json"])]
    pub swing: bool,
}

/// One of `allowed`, by the literal it is written as.
fn one_of<T: Copy + std::fmt::Display>(raw: &str, allowed: &[T]) -> Result<T, String> {
    if let Some(found) = allowed.iter().find(|value| value.to_string() == raw) {
        return Ok(*found);
    }
    let names: Vec<String> = allowed.iter().map(T::to_string).collect();
    Err(format!("must be one of {}", names.join(", ")))
}

fn source_filter(raw: &str) -> Result<SourceFilter, String> {
    one_of(raw, SOURCE_FILTERS)
}

fn game_mode(raw: &str) -> Result<GameMode, String> {
    one_of(raw, GAME_MODES)
}

fn pilot_filter(raw: &str) -> Result<PilotFilter, String> {
    one_of(raw, PILOT_FILTERS)
}

/// Every record of every file, in file order and line order. A line that is not a record is an error
/// naming its file and line.
pub fn read_records(files: &[PathBuf]) -> Result<Vec<GameRecord>> {
    let mut records = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(file).with_context(|| format!("reading {}", file.display()))?;
        // R1371000: a file written before the version retcon names its versions the old way.
        let read = jackioh_cards::versions::read_game_record_lines(&text)
            .map_err(|error| anyhow!("{}: {}", file.display(), error.message))?;
        records.extend(read);
    }
    Ok(records)
}

/// R807000: the seats a report with no `--pilot` counts, as `stats-cards` does: every counted seat.
pub fn default_pilot(_source: SourceFilter) -> PilotFilter {
    PilotFilter::Unified
}

/// The filter a report's flags name, with R378's and R807000's defaults.
fn filter_of(args: &ReportArgs) -> CardStatsFilter {
    CardStatsFilter {
        source: args.source,
        mode: args.mode,
        patch: args.patch.clone(),
        pilot: args.pilot.unwrap_or_else(|| default_pilot(args.source)),
    }
}

/// R377: the report the arguments ask for, over the records of the files they name.
pub fn report(args: &ReportArgs) -> Result<CardStatsReport> {
    let records = read_records(&args.files)?;
    let mut report = card_stats(&records, &filter_of(args));
    if let Some(only) = &args.card {
        report.cards.retain(|stats| &stats.card == only);
        // R2089000: the Created table is filtered as the deck's is (R4672003's choices too).
        report.created.retain(|stats| &stats.card == only);
        report.choices.retain(|row| &row.card == only);
    }
    Ok(report)
}

/// R2427000: one card's row of `stats report --json`: the report's figures plus the never-drawn tally and
/// the drawn delta.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CardRow<'a> {
    #[serde(flatten)]
    stats: &'a CardStats,
    not_drawn: Tally,
    drawn_delta: Option<f64>,
}

impl<'a> CardRow<'a> {
    fn of(stats: &'a CardStats) -> CardRow<'a> {
        CardRow {
            stats,
            not_drawn: not_drawn(stats),
            drawn_delta: drawn_delta(stats),
        }
    }
}

/// R2427000: `stats report --json`, in the field order of `CardStatsReport`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ReportJson<'a> {
    filter: &'a CardStatsFilter,
    games: i32,
    decks: i32,
    cards: Vec<CardRow<'a>>,
    created: &'a [CreatedStats],
    /// R4672003: the cards' variants, outputs and offers, absent when there are none.
    #[serde(skip_serializing_if = "<[CardChoicesRow]>::is_empty")]
    choices: &'a [CardChoicesRow],
}

/// R2427000: one card's row of `stats report --window --json`: the windowed row plus the never-drawn
/// tally and the drawn delta.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WindowedRow<'a> {
    #[serde(flatten)]
    card: &'a WindowedCard,
    not_drawn: Tally,
    drawn_delta: Option<f64>,
}

impl<'a> WindowedRow<'a> {
    fn of(card: &'a WindowedCard) -> WindowedRow<'a> {
        WindowedRow {
            card,
            not_drawn: not_drawn(&card.stats),
            drawn_delta: drawn_delta(&card.stats),
        }
    }
}

/// R2427000: `stats report --window --json`, in the field order of `WindowedReport`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WindowJson<'a> {
    at: &'a str,
    patch: &'a CardWindow,
    games: i64,
    decks: i64,
    cards: Vec<WindowedRow<'a>>,
    created: &'a [WindowedCreated],
}

pub fn render(
    report: &CardStatsReport,
    args: &ReportArgs,
    name_of: impl Fn(&str) -> Option<String>,
) -> String {
    if args.json {
        let json = ReportJson {
            filter: &report.filter,
            games: report.games,
            decks: report.decks,
            cards: report.cards.iter().map(CardRow::of).collect(),
            created: &report.created,
            choices: &report.choices,
        };
        // R5289000: a row a line, as `analysis/fixtures/dev-40.report.json` holds it; `println!` ends the line.
        return crate::patches::js::stringify_records(&json, crate::format_json::REPORT_DEPTH)
            .trim_end()
            .to_string();
    }
    let mut table = format_card_stats(report, &name_of);
    let Some(card) = &args.card else {
        return table;
    };
    if report.cards.is_empty() && report.created.is_empty() {
        table.push_str(&format!("\nNo deck the filter counts held {card}."));
    }
    // R4672003: the card's variants and outputs, after its other tables, as `stats-cards --card` prints them.
    format!("{table}\n\n{}", format_card_choices(report, card, name_of))
}

pub fn render_games(report: &GameReport, json: bool) -> String {
    if json {
        return serde_json::to_string_pretty(report).unwrap_or_default();
    }
    let mut lines = vec![format!("Games: {}.", describe_filter(&report.filter))];
    if report.groups.is_empty() {
        lines.push("No game the filter reads.".to_string());
    }
    for group in &report.groups {
        let GameGroup {
            patch,
            mode,
            source,
            figures,
        } = group;
        let GameFigures { games, .. } = figures;
        lines.push(String::new());
        lines.push(format!(
            "{patch} {mode} {source}: {games} games, {} drawn",
            figures.draws
        ));
        lines.push(match figures.first_share {
            Some(share) => format!(
                "  first seat won {} of {} decided: {}, 95% interval {} to {}",
                figures.first_wins,
                figures.games - figures.draws,
                percent(share),
                percent(figures.first_low),
                percent(figures.first_high)
            ),
            None => "  first seat: unknown, no game was won".to_string(),
        });
        let endings: Vec<String> = figures
            .reasons
            .iter()
            .filter(|(_, count)| **count > 0)
            .map(|(reason, count)| format!("{reason} {count}"))
            .collect();
        lines.push(format!("  endings: {}", endings.join(", ")));
        let [first, second, third] = figures.turn_quartiles;
        lines.push(format!("  turns, quartiles: {first}, {second}, {third}"));
        if figures.counted == 0 {
            lines.push(
                "  fatigue, traps, switches and upgrades: unknown, no record of these games carries R1256000's counts"
                    .to_string(),
            );
            continue;
        }
        lines.push(format!(
            "  fatigue: a draw from an empty library in {} of {} games ({}), {:.*} damage a game",
            figures.fatigue_games.unwrap_or_default(),
            figures.counted,
            percent(figures.fatigue_share.unwrap_or_default()),
            MEAN_DECIMALS,
            figures.fatigue_damage_mean.unwrap_or_default()
        ));
        lines.push(match figures.traps_fired_per_set {
            Some(per_set) => format!(
                "  traps: {} fired of {} set, {:.*} a set",
                figures.traps_fired.unwrap_or_default(),
                figures.traps_set.unwrap_or_default(),
                MEAN_DECIMALS,
                per_set
            ),
            None => "  traps: none set".to_string(),
        });
        lines.push(format!(
            "  position switches: {}, {:.*} a game",
            figures.position_switches.unwrap_or_default(),
            MEAN_DECIMALS,
            figures.position_switches_mean.unwrap_or_default()
        ));
        lines.push(format!(
            "  Radiant upgrades: {}, {:.*} a game",
            figures.radiant_upgrades.unwrap_or_default(),
            MEAN_DECIMALS,
            figures.radiant_upgrades_mean.unwrap_or_default()
        ));
        if figures.counted < *games {
            lines.push(format!(
                "  (fatigue, traps, switches and upgrades over the {} of {games} games whose records carry R1256000's counts)",
                figures.counted
            ));
        }
    }
    if report.other_sources > 0 {
        lines.push(String::new());
        lines.push(format!(
            "Left out: {} records of a source --source={} does not read (R378).",
            report.other_sources, report.filter.source
        ));
    }
    lines.join("\n")
}

/// R1367000: `stats report --window <version>`: every card over its own window at `at`, through
/// `/api/stats/cards`' function.
pub fn window_report(args: &ReportArgs, at: &str) -> Result<WindowedReport> {
    let mut totals = StatsTotals::default();
    for record in read_records(&args.files)? {
        totals.fold(&record, false);
    }
    let history = jackioh_cards::patch_history();
    let mut report = windowed_card_stats(
        &totals,
        &WindowQuery {
            history: &history,
            at,
            live_pilot: args.pilot.unwrap_or_else(|| default_pilot(args.source)),
            mode: ModeFilter::All,
            request: WindowRequest::Gated,
        },
    );
    if let Some(only) = &args.card {
        report.cards.retain(|card| &card.stats.card == only);
        report.created.retain(|card| &card.stats.card == only);
    }
    Ok(report)
}

/// R4675001: `stats report --versions`: every deck card's play versions' figures, through
/// `/api/stats/versions`' function.
pub fn versions_report(args: &ReportArgs) -> Result<PlayVersionTable> {
    let mut totals = StatsTotals::default();
    for record in read_records(&args.files)? {
        totals.fold(&record, false);
    }
    let versions = jackioh_cards::deck_play_versions();
    let history = jackioh_cards::patch_history();
    let mut table = play_version_figures(
        &totals,
        &PlayVersionQuery {
            versions: &versions,
            tokens: &[],
            history: &history,
            live_pilot: args.pilot.unwrap_or_else(|| default_pilot(args.source)),
            mode: args.mode.map_or(ModeFilter::All, ModeFilter::Only),
            min_sample: jackioh_shared::config::CARD_STATS_MIN_SAMPLE,
        },
    );
    if let Some(only) = &args.card {
        table.versions.retain(|row| &row.card == only);
    }
    Ok(table)
}

/// The windowed report as JSON, or as the table `stats report` prints with each card's window beside it.
pub fn render_window(
    report: &WindowedReport,
    args: &ReportArgs,
    name_of: impl Fn(&str) -> Option<String>,
) -> String {
    if args.json {
        let json = WindowJson {
            at: &report.at,
            patch: &report.patch,
            games: report.games,
            decks: report.decks,
            cards: report.cards.iter().map(WindowedRow::of).collect(),
            created: &report.created,
        };
        return serde_json::to_string_pretty(&json).unwrap_or_default();
    }
    let window = |window: &CardWindow| {
        format!(
            "from {} ({} live games), {} over {}",
            window.versions.first().map(String::as_str).unwrap_or_default(),
            window.live_games,
            serde_json::to_value(window.source)
                .ok()
                .and_then(|source| source.as_str().map(str::to_string))
                .unwrap_or_default(),
            window.counted.join(", ")
        )
    };
    let table = format_card_stats(
        &CardStatsReport {
            filter: CardStatsFilter {
                source: SourceFilter::All,
                mode: None,
                patch: Some(report.at.clone()),
                pilot: args.pilot.unwrap_or_else(|| default_pilot(args.source)),
            },
            games: i32::try_from(report.games).unwrap_or(i32::MAX),
            decks: i32::try_from(report.decks).unwrap_or(i32::MAX),
            cards: report.cards.iter().map(|card| card.stats.clone()).collect(),
            created: report.created.iter().map(|card| card.stats.clone()).collect(),
            choices: Vec::new(),
        },
        name_of,
    );
    let mut lines = vec![
        format!("Window at {}: {}", report.at, window(&report.patch)),
        table,
    ];
    for card in report.cards.iter().filter(|card| card.window != report.patch) {
        lines.push(format!("{}: {}", card.stats.card, window(&card.window)));
    }
    // R2089000: a Created card's window, when no deck row above named it.
    for card in report
        .created
        .iter()
        .filter(|card| card.window != report.patch && report.card(&card.stats.card).is_none())
    {
        lines.push(format!("{}: {}", card.stats.card, window(&card.window)));
    }
    lines.join("\n")
}

fn run_report(args: &ReportArgs) -> Result<()> {
    if args.versions {
        let table = versions_report(args)?;
        if args.json {
            println!("{}", serde_json::to_string_pretty(&table)?);
        } else {
            println!("{}", format_play_versions(&table));
        }
        return Ok(());
    }
    if let Some(at) = &args.window {
        jackioh_cards::register_all();
        let report = window_report(args, at)?;
        println!(
            "{}",
            render_window(&report, args, |card| jackioh_cards::CATALOG
                .get(card)
                .map(|def| def.name.clone()))
        );
        return Ok(());
    }
    if args.games {
        let report = game_report(&read_records(&args.files)?, &filter_of(args));
        println!("{}", render_games(&report, args.json));
        return Ok(());
    }
    jackioh_cards::register_all();
    let report = report(args)?;
    let name_of = |card: &str| jackioh_cards::CATALOG.get(card).map(|def| def.name.clone());
    println!("{}", render(&report, args, name_of));
    if args.swing {
        println!(
            "\n{}",
            swing_text(&read_records(&args.files)?, &filter_of(args), name_of)
        );
    }
    Ok(())
}

/// R4552001: one report's Swing and Decisiveness figures over some records (`swing_report`), as
/// `GET /api/stats/cards` reads them.
fn swing_of(records: &[GameRecord], filter: &CardStatsFilter) -> (CardStatsReport, SwingReport) {
    let mut totals = StatsTotals::default();
    for record in records.iter().filter(|record| record_matches(record, filter)) {
        totals.fold(record, false);
    }
    let report = card_stats_of(&totals, filter);
    let empty = SwingTally::default();
    let swing = swing_report(
        report
            .cards
            .iter()
            .map(|stats| (stats.card.as_str(), stats.swing.or(&empty))),
        report
            .created
            .iter()
            .map(|stats| (stats.card.as_str(), &stats.swing)),
        &swing_baseline(&swing_rows_of(&totals, filter)),
    );
    (report, swing)
}

/// R654's floor (`jackioh_shared::config::CARD_STATS_MIN_SAMPLE`, which this crate does not take): the
/// drawn games a card's lift needs to count toward the field `--swing` reads adjusted win rate against.
const ADJUSTED_FIELD_FLOOR: i32 = 20;

/// Pearson's r over pairs; `None` below three or with no spread.
fn pearson(pairs: &[(f64, f64)]) -> Option<f64> {
    if pairs.len() < 3 {
        return None;
    }
    let n = pairs.len() as f64;
    let (mx, my) = (
        pairs.iter().map(|(x, _)| x).sum::<f64>() / n,
        pairs.iter().map(|(_, y)| y).sum::<f64>() / n,
    );
    let (mut xy, mut xx, mut yy) = (0.0, 0.0, 0.0);
    for (x, y) in pairs {
        xy += (x - mx) * (y - my);
        xx += (x - mx) * (x - mx);
        yy += (y - my) * (y - my);
    }
    (xx > 0.0 && yy > 0.0).then(|| xy / (xx * yy).sqrt())
}

fn shown_r(r: Option<f64>, cards: usize) -> String {
    match r {
        Some(r) => format!("r = {r:.2} over {cards} cards"),
        None => format!("unknown over {cards} cards"),
    }
}

/// R4552001: `stats report --swing`'s text: the figures (`format_swing`), each figure's split-half
/// reliability (odd records against even, over the cards with `SWING_FIELD_MIN_ROWS` turns of its kind in
/// both halves) and the correlation of deck cards' Swing with adjusted win rate (R2777000).
pub fn swing_text(
    records: &[GameRecord],
    filter: &CardStatsFilter,
    name_of: impl Fn(&str) -> Option<String>,
) -> String {
    let (report, swing) = swing_of(records, filter);
    let mut lines = vec![format_swing(&swing, name_of)];
    let halves: Vec<Vec<GameRecord>> = (0..2)
        .map(|half| records.iter().skip(half).step_by(2).cloned().collect())
        .collect();
    let (_, odd) = swing_of(&halves[0], filter);
    let (_, even) = swing_of(&halves[1], filter);
    lines.push(String::new());
    lines.push("Split-half reliability (odd records against even ones):".to_string());
    type Figure = fn(&SwingFigures) -> Option<f64>;
    let figures: [(&str, Figure, Figure); 3] = [
        ("Swing", |f| f.swing, |f| Some(f.plays as f64)),
        ("Board swing", |f| f.board, |f| Some(f.acting as f64)),
        ("Decisiveness", |f| f.decisiveness, |f| Some(f.plays as f64)),
    ];
    for (name, figure, turns) in figures {
        let floor = SWING_FIELD_MIN_ROWS as f64;
        let pairs: Vec<(f64, f64)> = odd
            .cards
            .iter()
            .filter_map(|(card, first)| {
                let second = even.cards.get(card)?;
                (turns(first)? >= floor && turns(second)? >= floor).then_some(())?;
                Some((figure(first)?, figure(second)?))
            })
            .collect();
        lines.push(format!("  {name}: {}", shown_r(pearson(&pairs), pairs.len())));
    }
    let field = stats_field(report.cards.iter(), ADJUSTED_FIELD_FLOOR);
    let pairs: Vec<(f64, f64)> = report
        .cards
        .iter()
        .filter_map(|stats| {
            let figures = swing.cards.get(&stats.card)?;
            (figures.plays >= SWING_FIELD_MIN_ROWS).then_some(())?;
            Some((figures.swing?, adjusted_win_rate(stats, &field)?))
        })
        .collect();
    lines.push(format!(
        "Deck cards' Swing against their adjusted win rate: {}",
        shown_r(pearson(&pairs), pairs.len())
    ));
    lines.join("\n")
}

/// R1284000: whether the seat whose deck alone holds `card` won; `None` when no seat or both hold it. A
/// draw is not won.
fn holder_won(record: &GameRecord, card: &str) -> Option<bool> {
    let holders: Vec<PlayerId> = record
        .game
        .seats
        .iter()
        .filter(|(_, seat)| seat.deck.iter().any(|id| id == card))
        .map(|(player, _)| player)
        .collect();
    match holders.as_slice() {
        [holder] => Some(record.game.winner == Winner::from(*holder)),
        _ => None,
    }
}

/// R1284000: a development record's game, the seed its id ends with: one key for the same game on two
/// builds.
fn game_key(record: &GameRecord) -> &str {
    record
        .id
        .strip_prefix(&format!("{DEV_RECORD_ID_PREFIX}{}:", record.patch))
        .unwrap_or(&record.id)
}

/// R1284000: the win rate of the seat that holds the card over one side's records, with its 95% Wilson
/// interval (R850000's `wilson_interval`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HolderRate {
    /// Games in which exactly one seat holds the card.
    pub games: usize,
    pub wins: usize,
    pub share: f64,
    pub low: f64,
    pub high: f64,
    /// Games no seat or both seats hold the card in, which no rate counts.
    pub left_out: usize,
}

fn holder_rate(records: &[GameRecord], card: &str) -> HolderRate {
    let results: Vec<bool> = records
        .iter()
        .filter_map(|record| holder_won(record, card))
        .collect();
    let games = results.len();
    let wins = results.iter().filter(|won| **won).count();
    let (low, high) = wilson_interval(wins, games);
    HolderRate {
        games,
        wins,
        share: if games == 0 {
            0.0
        } else {
            wins as f64 / games as f64
        },
        low,
        high,
        left_out: records.len() - games,
    }
}

/// R1284000: the holder's result in each game both sides played, after less before (−1, 0 or 1), as a
/// mean with its 95% interval (R850000's `paired_interval`). R6291000: how many of those games the
/// change decided, split into the games it turned into wins (after won, before lost) and the games it
/// turned into losses (after lost, before won); the deal screen's `decided_of` names them by both
/// games won or lost, but here each pair is one seed on two builds, so they are named by what the
/// change did.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PairedDifference {
    pub games: usize,
    pub mean: f64,
    pub low: f64,
    pub high: f64,
    pub decided: usize,
    pub turned_to_wins: usize,
    pub turned_to_losses: usize,
}

/// The games on both sides, by `game_key`, each side's first record; `None` when no game is on both.
fn paired_difference(before: &[GameRecord], after: &[GameRecord], card: &str) -> Option<PairedDifference> {
    let mut before_won: IndexMap<&str, bool> = IndexMap::new();
    for record in before {
        if let Some(won) = holder_won(record, card) {
            before_won.entry(game_key(record)).or_insert(won);
        }
    }
    let mut seen: IndexSet<&str> = IndexSet::new();
    let mut edges: Vec<f64> = Vec::new();
    for record in after {
        let key = game_key(record);
        let (Some(after_won), Some(before_won)) = (holder_won(record, card), before_won.get(key)) else {
            continue;
        };
        if seen.insert(key) {
            edges.push(f64::from(u8::from(after_won)) - f64::from(u8::from(*before_won)));
        }
    }
    if edges.is_empty() {
        return None;
    }
    let (mean, low, high) = paired_interval(&edges);
    let (decided, turned_to_wins, turned_to_losses) = decided_of(&edges);
    Some(PairedDifference {
        games: edges.len(),
        mean,
        low,
        high,
        decided,
        turned_to_wins,
        turned_to_losses,
    })
}

/// R186, R390: the table that lists `card` and why, `SHADOW_BAN` before `SHADOW_WATCH`.
fn shadow_row(card: &str) -> Option<(&'static str, &'static str)> {
    let listed = |table: &'static [(&'static str, &'static str)]| {
        table
            .iter()
            .find(|(id, _)| *id == card)
            .map(|(_, reason)| *reason)
    };
    listed(SHADOW_BAN)
        .map(|reason| ("SHADOW_BAN", reason))
        .or_else(|| listed(SHADOW_WATCH).map(|reason| ("SHADOW_WATCH", reason)))
}

#[derive(Debug, Clone, PartialEq)]
pub struct Comparison {
    pub card: String,
    pub before: HolderRate,
    pub after: HolderRate,
    pub paired: Option<PairedDifference>,
    /// The table that lists the card and the reason it gives: the AI plays it badly or times out on it.
    pub shadow: Option<(&'static str, &'static str)>,
    /// R2089000: each side's Created figures for the card, over every seat that made a copy of it.
    pub created_before: Option<CreatedStats>,
    pub created_after: Option<CreatedStats>,
}

/// R2089000: the card's Created figures over every seat of `records`, if any seat made a copy of it.
fn created_of(records: &[GameRecord], card: &str) -> Option<CreatedStats> {
    let every = CardStatsFilter {
        source: SourceFilter::All,
        mode: None,
        patch: None,
        pilot: PilotFilter::Unified,
    };
    card_stats(records, &every)
        .created
        .into_iter()
        .find(|stats| stats.card == card)
}

pub fn compare(before: &[GameRecord], after: &[GameRecord], card: &str) -> Comparison {
    Comparison {
        card: card.to_string(),
        before: holder_rate(before, card),
        after: holder_rate(after, card),
        paired: paired_difference(before, after, card),
        shadow: shadow_row(card),
        created_before: created_of(before, card),
        created_after: created_of(after, card),
    }
}

pub fn comparison(args: &CompareArgs) -> Result<Comparison> {
    let before = read_records(&args.before)?;
    let after = read_records(&args.after)?;
    Ok(compare(&before, &after, &args.card))
}

fn percent(share: f64) -> String {
    format!("{:.*}%", PERCENT_DECIMALS, share * PERCENT)
}

fn points(share: f64) -> String {
    format!("{:+.*}", PERCENT_DECIMALS, share * PERCENT)
}

/// R1284000: the comparison as text lines, the card named with the catalog's `name` when it has one.
/// R6291000: the paired line carries the decided count and its split, and a comparison with fewer
/// than `SCREEN_MIN_DECIDED` games decided says it is inconclusive (R4319000), keeping the interval.
pub fn render_compare(comparison: &Comparison, name: Option<&str>) -> String {
    let card = &comparison.card;
    let named = match name {
        Some(name) => format!("{card} {name}"),
        None => card.clone(),
    };
    let mut lines = vec![format!(
        "{named}: the win rate of the seat whose deck alone holds it (R1284000)"
    )];
    for (label, rate) in [("before", &comparison.before), ("after", &comparison.after)] {
        lines.push(format!(
            "  {label:<6}  {} of {} games, 95% interval {} to {}",
            percent(rate.share),
            rate.games,
            percent(rate.low),
            percent(rate.high)
        ));
    }
    lines.push(match &comparison.paired {
        Some(paired) => format!(
            "  paired  {} points over the {} games on both sides, 95% interval {} to {}, {} decided ({} to wins, {} to losses)",
            points(paired.mean),
            paired.games,
            points(paired.low),
            points(paired.high),
            paired.decided,
            paired.turned_to_wins,
            paired.turned_to_losses
        ),
        None => "  paired  no game is on both sides".to_string(),
    });
    // R6291000: fewer than `SCREEN_MIN_DECIDED` games decided is inconclusive (R4319000), read like
    // the deal screen's: it neither keeps nor drops the change. The interval above still stands.
    if let Some(paired) = &comparison.paired
        && paired.decided < SCREEN_MIN_DECIDED
    {
        lines.push(format!(
            "  inconclusive: only {} of {} games decided (R4319000)",
            paired.decided, SCREEN_MIN_DECIDED
        ));
    }
    let (before_left, after_left) = (comparison.before.left_out, comparison.after.left_out);
    if before_left + after_left > 0 {
        lines.push(format!(
            "  left out: {before_left} game(s) before and {after_left} after, where no seat or both seats hold {card}"
        ));
    }
    // R2089000: the seats that made a Created copy of it, when a seat on either side did.
    if comparison.created_before.is_some() || comparison.created_after.is_some() {
        for (label, created) in [
            ("before", &comparison.created_before),
            ("after", &comparison.created_after),
        ] {
            lines.push(match created {
                Some(created) => format!(
                    "  created {label:<6}  used {}, not used {}, Created Δ {}",
                    format_tally(&created.created_played),
                    format_tally(&created.created_not_played),
                    format_delta(created_played_delta(created))
                ),
                None => format!("  created {label:<6}  no seat made one"),
            });
        }
    }
    if let Some((table, reason)) = comparison.shadow {
        lines.push(format!(
            "  {card} is in {table} ({reason}): its figures measure the AI as much as the card"
        ));
    }
    lines.join("\n")
}

fn run_compare(args: &CompareArgs) -> Result<()> {
    jackioh_cards::register_all();
    let compared = comparison(args)?;
    let name = jackioh_cards::CATALOG.get(&args.card).map(|def| def.name.clone());
    println!("{}", render_compare(&compared, name.as_deref()));
    Ok(())
}

/// R1284000: the options of the run `args` ask for, `patch` being the version tested. `--force`'s id
/// resolves as `golden record --force` does (a token goes in through its card; an unknown id or an
/// unshipped set's card is refused). A forced run files under its default series so its ids never collide
/// with a plain run's in `stats-import`; `--series` with `--force` is refused.
fn run_options(args: &Args, patch: String) -> Result<DevRunOptions> {
    if let Some(series) = &args.series
        && series.starts_with(SELFPLAY_SERIES_PREFIX)
    {
        return Err(anyhow!(
            "--series {series} is refused: a series beginning \"{SELFPLAY_SERIES_PREFIX}\" is the retired learn lane's exports', whose record ids a run under it would take (R1676000)"
        ));
    }
    let force = args.force.as_deref().map(golden::resolve_forced).transpose()?;
    if let (Some(series), Some(card)) = (&args.series, &force) {
        return Err(anyhow!(
            "--series {series} cannot go with --force: a forced run files under {FORCED_SERIES_PREFIX}{card}, for stats compare and stats report, never for stats-import (R1284000)"
        ));
    }
    let series = match &force {
        Some(card) => format!("{FORCED_SERIES_PREFIX}{card}"),
        None => args
            .series
            .clone()
            .unwrap_or_else(|| AI_DEV_RUN.series.to_string()),
    };
    let even = args.even.then(|| EvenDeal {
        new_cards: new_cards(&jackioh_cards::patch_history(), &patch),
    });
    Ok(DevRunOptions {
        series,
        patch,
        budget: None,
        force,
        even,
        commit: None,
    })
}

/// R9133000: the deckable cards an even run at `patch` deals twice as often: the newest shipped set's
/// (R1371), and those whose statistics window (R1367000) opened after the one every card shares.
fn new_cards(history: &[PatchStep], patch: &str) -> Vec<String> {
    let window =
        |family: Option<&str>| card_window(history, patch, family, WindowRequest::Dev, |_| 0).versions;
    let shared = window(None).len();
    query(&CatalogQueryArgs::default())
        .iter()
        .filter(|def| def.set == newest_shipped_set() || window(Some(card_family(&def.id))).len() < shared)
        .map(|def| def.id.clone())
        .collect()
}

/// The games played at once: one a rayon thread (the tests' `install` sets how many).
fn workers() -> usize {
    rayon::current_num_threads().max(1)
}

/// One played game; its wall seconds are for stderr only.
struct PlayedGame {
    n: i32,
    record: Option<GameRecord>,
    seconds: f64,
}

/// Game n played with `dev_game_record`, timed for stderr.
fn dev_play(options: &DevRunOptions) -> impl Fn(i32) -> PlayedGame + Sync {
    move |n| {
        let game_started = Instant::now();
        PlayedGame {
            n,
            record: dev_game_record(n, options),
            seconds: game_started.elapsed().as_secs_f64(),
        }
    }
}

/// Plays games `from..from + games` with `dev_game_record` and hands them to `sink` in game order
/// (`play_in_order`). A record is a pure function of its number and options, whatever the thread count.
fn play_chunks(
    from: i32,
    games: i32,
    options: &DevRunOptions,
    sink: impl FnMut(Vec<PlayedGame>) -> Result<()>,
) -> Result<()> {
    play_in_order(from, games, dev_play(options), sink)
}

/// Plays games `from..from + games` on `workers()` threads, each taking the next game as soon as it is
/// free, and hands `finished` each game in finishing order. When `finished` fails, the run stops once each
/// game in hand finishes. `stop_before(i)` is asked, as game `from + i` is about to start, whether it and
/// every later game are left unplayed (R6019001); once it says so, no thread starts another game.
fn play_games(
    from: i32,
    games: i32,
    play: impl Fn(i32) -> PlayedGame + Sync,
    stop_before: impl Fn(usize) -> bool + Sync,
    mut finished: impl FnMut(PlayedGame) -> Result<()>,
) -> Result<()> {
    let total = usize::try_from(games).unwrap_or(0);
    // The next game's offset, or None once the run starts no more: one lock decides both, so no
    // thread starts a game past the one `stop_before` stopped at.
    let next = Mutex::new(Some(0_usize));
    let (done, results) = mpsc::channel::<PlayedGame>();
    std::thread::scope(|scope| {
        for _ in 0..workers().min(total) {
            let (done, next, play, stop_before) = (done.clone(), &next, &play, &stop_before);
            // Until every game is taken or the run stopped, or `finished` failed and dropped `results`.
            scope.spawn(move || {
                loop {
                    let taken = {
                        let mut slot = next.lock().unwrap_or_else(PoisonError::into_inner);
                        match *slot {
                            Some(i) if i < total && !stop_before(i) => {
                                *slot = Some(i + 1);
                                Some(i)
                            }
                            _ => {
                                *slot = None;
                                None
                            }
                        }
                    };
                    let Some(offset) = taken.and_then(|i| i32::try_from(i).ok()) else {
                        break;
                    };
                    if done.send(play(from + offset)).is_err() {
                        break;
                    }
                }
            });
        }
        drop(done);
        for played in results {
            finished(played)?;
        }
        Ok(())
    })
}

/// `play_games`, handing `sink` each run of games as soon as every game before it has finished, in game
/// order, so a stopped run keeps the games in order up to the first unfinished one.
fn play_in_order(
    from: i32,
    games: i32,
    play: impl Fn(i32) -> PlayedGame + Sync,
    mut sink: impl FnMut(Vec<PlayedGame>) -> Result<()>,
) -> Result<()> {
    let mut waiting = BTreeMap::new();
    let mut due = from;
    play_games(
        from,
        games,
        play,
        |_| false,
        |played| {
            waiting.insert(played.n, played);
            let mut ready = Vec::new();
            while let Some(played) = waiting.remove(&due) {
                ready.push(played);
                due += 1;
            }
            if ready.is_empty() { Ok(()) } else { sink(ready) }
        },
    )
}

/// `play_games`, handing `sink` each group of `size` games by number from `from` (the last shorter when
/// `games` is not a multiple), whole and in game order, with its first game's number, as soon as the group
/// has finished, in finishing order (`--out-every`). `each` sees every game as it finishes, before the
/// sink sees its group (`--played`, R6019000). Once `past()` says the deadline has passed, no game that
/// would begin a group starts, so every group begun is played out and handed over whole (R6019001).
fn play_in_groups(
    from: i32,
    games: i32,
    size: i32,
    play: impl Fn(i32) -> PlayedGame + Sync,
    past: impl Fn() -> bool + Sync,
    mut each: impl FnMut(&PlayedGame) -> Result<()>,
    mut sink: impl FnMut(i32, Vec<PlayedGame>) -> Result<()>,
) -> Result<()> {
    let end = from + games;
    let size_offsets = usize::try_from(size).unwrap_or(1).max(1);
    let mut groups: BTreeMap<i32, Vec<PlayedGame>> = BTreeMap::new();
    let starts_a_group = move |i: usize| i.is_multiple_of(size_offsets);
    play_games(
        from,
        games,
        play,
        |i| starts_a_group(i) && past(),
        |played| {
            each(&played)?;
            let first = from + (played.n - from) / size * size;
            let group = groups.entry(first).or_default();
            group.push(played);
            if group.len() < size.min(end - first) as usize {
                return Ok(());
            }
            let Some(mut whole) = groups.remove(&first) else {
                return Ok(());
            };
            whole.sort_by_key(|played| played.n);
            sink(first, whole)
        },
    )
}

/// `--out-every`'s file for the group from game `first`, `<dir>/<series>-<patch>-<first>.jsonl`: its
/// records, one a line in game order, written under a `.partial` name and renamed into place so a lister
/// of `*.jsonl` sees only whole files. The same games on the same build write the same file, which
/// `stats-import --totals-only` claims once (R1976000).
fn write_group(dir: &Path, options: &DevRunOptions, first: i32, records: &[GameRecord]) -> Result<PathBuf> {
    let name = format!("{}-{}-{first}.jsonl", options.series, options.patch);
    let path = dir.join(&name);
    let partial = dir.join(format!("{name}.partial"));
    let text: String = records
        .iter()
        .map(|record| jackioh_cards::versions::game_record_line(record) + "\n")
        .collect();
    std::fs::write(&partial, text).with_context(|| format!("writing {}", partial.display()))?;
    std::fs::rename(&partial, &path).with_context(|| format!("renaming {}", partial.display()))?;
    Ok(path)
}

/// R6019001: the wall clock in whole Unix seconds, for `--stop-at` (0 before 1970, which never comes).
fn unix_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

/// R6019000: `--played`'s line for a finished game, and whether it left a record.
fn played_line(played: &PlayedGame) -> String {
    let kept = if played.record.is_some() {
        PLAYED_RECORD
    } else {
        PLAYED_NO_RECORD
    };
    format!("{} {kept}\n", played.n)
}

/// `played_line`'s two words.
const PLAYED_RECORD: &str = "record";
const PLAYED_NO_RECORD: &str = "none";

/// Each played game's line on stderr, and the records of the ones that finished.
fn finished_records(series: &str, games: Vec<PlayedGame>) -> Vec<GameRecord> {
    games
        .into_iter()
        .filter_map(|played| {
            let seconds = format!("{:.*}", SECONDS_DECIMALS, played.seconds);
            let Some(record) = played.record else {
                eprintln!(
                    "[ai:stats] {series}:{} did not finish; no record ({seconds}s)",
                    played.n
                );
                return None;
            };
            let outcome = match record.game.winner {
                Winner::Draw => "draw".to_string(),
                winner => format!("{winner} won"),
            };
            eprintln!(
                "[ai:stats] {series}:{} {outcome} by {} in {} turns ({seconds}s)",
                played.n, record.game.reason, record.game.turns
            );
            Some(record)
        })
        .collect()
}

pub fn run(args: Args) -> Result<()> {
    match &args.command {
        Some(Command::Report(report)) => return run_report(report),
        Some(Command::Compare(compared)) => return run_compare(compared),
        Some(Command::SampleSize(sized)) => return sample_size::run(sized),
        Some(Command::Calibrate(calibrate)) => return win_probability::run(calibrate),
        None => {}
    }
    let games = args.games.unwrap_or(AI_DEV_RUN.games);
    jackioh_cards::register_all();

    let patch = match args.patch.clone() {
        Some(patch) => patch,
        None => {
            let text =
                std::fs::read_to_string(PATCHES_PATH).with_context(|| format!("reading {PATCHES_PATH}"))?;
            newest_patch(&serde_json::from_str(&text).with_context(|| format!("parsing {PATCHES_PATH}"))?)?
        }
    };
    // Before `--out` is created, so a refused id writes no file.
    let options = DevRunOptions {
        // R1367000: each record files the build that played it.
        commit: crate::selfplay::build_commit(),
        ..run_options(&args, patch)?
    };
    let series = &options.series;
    if let Some(card) = &options.force {
        eprintln!("[ai:stats] {card} forced: p1's deck in odd games, p2's in even ({series})");
    }
    if let Some(even) = &options.even {
        eprintln!(
            "[ai:stats] dealt evenly, {} new cards {DEV_NEW_CARD_WEIGHT} times as often ({series})",
            even.new_cards.len()
        );
    }
    // A path the user typed means the directory they typed it in.
    let out = match &args.out {
        None => None,
        Some(path) => Some(std::env::current_dir()?.join(path)),
    };
    let mut records: Vec<GameRecord> = Vec::new();
    let started = Instant::now();
    let written = match (args.out_every, &out) {
        (Some(_), None) => return Err(anyhow!("--out-every needs --out, the directory its files go to")),
        (Some(every), Some(dir)) => {
            std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
            // Unbuffered: a line is on the disk's side of the process before `timeout` can stop it.
            let mut list = match &args.played {
                None => None,
                Some(path) => Some(
                    std::fs::File::create(path).with_context(|| format!("creating {}", path.display()))?,
                ),
            };
            let stop_at = args.stop_at;
            play_in_groups(
                args.from,
                games,
                every,
                dev_play(&options),
                move || stop_at.is_some_and(|at| unix_seconds() >= at),
                |played| match list.as_mut() {
                    None => Ok(()),
                    Some(file) => Ok(file.write_all(played_line(played).as_bytes())?),
                },
                |first, group| {
                    let finished = finished_records(series, group);
                    let path = write_group(dir, &options, first, &finished)?;
                    eprintln!("[ai:stats] {series}:{first}.. written to {}", path.display());
                    records.extend(finished);
                    Ok(())
                },
            )?;
            format!(", each {every} written to {}", dir.display())
        }
        (None, out) => {
            let mut file = match out {
                None => None,
                Some(path) => Some(
                    std::fs::File::create(path).with_context(|| format!("creating {}", path.display()))?,
                ),
            };
            play_chunks(args.from, games, &options, |ready| {
                let finished = finished_records(series, ready);
                if let Some(file) = file.as_mut() {
                    for record in &finished {
                        writeln!(file, "{}", jackioh_cards::versions::game_record_line(record))?;
                    }
                    file.flush()?;
                }
                records.extend(finished);
                Ok(())
            })?;
            match out {
                None => String::new(),
                Some(path) => format!(", written to {}", path.display()),
            }
        }
    };

    let elapsed = format!("{:.*}", SECONDS_DECIMALS, started.elapsed().as_secs_f64());
    eprintln!(
        "[ai:stats] {} of {games} games recorded in {elapsed}s{written}",
        records.len()
    );
    let report = card_stats(
        &records,
        &CardStatsFilter {
            source: SourceFilter::Dev,
            mode: Some(GameMode::Random),
            patch: Some(options.patch.clone()),
            pilot: PilotFilter::Ai,
        },
    );
    println!(
        "{}",
        format_card_stats(&report, |card| jackioh_cards::CATALOG
            .get(card)
            .map(|def| def.name.clone()))
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;
    use jackioh_engine::wire::parse_game_record_lines;
    use serde_json::Value;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// `Args` under a parser of its own, as `main.rs` mounts it.
    #[derive(Parser, Debug)]
    struct Cli {
        #[command(flatten)]
        args: Args,
    }

    fn parse(argv: &[&str]) -> Result<Args, clap::Error> {
        Cli::try_parse_from(std::iter::once("stats").chain(argv.iter().copied())).map(|cli| cli.args)
    }

    #[test]
    fn reads_the_runs_options_and_refuses_one_it_does_not_know() {
        assert_eq!(
            parse(&[]).unwrap(),
            Args {
                games: None,
                from: 1,
                patch: None,
                series: None,
                force: None,
                even: false,
                out: None,
                out_every: None,
                played: None,
                stop_at: None,
                command: None
            }
        );
        assert_eq!(
            parse(&[
                "--games=50",
                "--from=51",
                "--patch=v0.2.3",
                "--series=a",
                "--force=core-090",
                "--out=run.jsonl",
                "--out-every=50"
            ])
            .unwrap(),
            Args {
                games: Some(50),
                from: 51,
                patch: Some("v0.2.3".to_string()),
                series: Some("a".to_string()),
                force: Some("core-090".to_string()),
                even: false,
                out: Some(PathBuf::from("run.jsonl")),
                out_every: Some(50),
                played: None,
                stop_at: None,
                command: None,
            }
        );
        assert_eq!(parse(&["--games", "50"]).unwrap().games, Some(50));
        assert!(
            parse(&["--games=0"])
                .unwrap_err()
                .to_string()
                .contains("--games must be a positive integer")
        );
        assert!(
            parse(&["--from=1.5"])
                .unwrap_err()
                .to_string()
                .contains("--from must be a positive integer")
        );
        assert!(
            parse(&["--out-every=0"])
                .unwrap_err()
                .to_string()
                .contains("--out-every must be a positive integer")
        );
        assert!(parse(&["--budget=9"]).is_err());
        assert!(parse(&["50"]).is_err());
    }

    fn report_args(argv: &[&str]) -> Result<ReportArgs, clap::Error> {
        let cli = Cli::try_parse_from(["stats", "report"].into_iter().chain(argv.iter().copied()))?;
        match cli.args.command {
            Some(Command::Report(report)) => Ok(report),
            _ => panic!("`stats report` parsed as something else"),
        }
    }

    #[test]
    fn report_reads_stats_cards_flags_with_its_defaults_and_refuses_what_it_does_not_know() {
        let none = report_args(&["a.jsonl"]).unwrap();
        assert_eq!(
            none,
            ReportArgs {
                files: vec![PathBuf::from("a.jsonl")],
                source: SourceFilter::Live,
                mode: None,
                patch: None,
                pilot: None,
                card: None,
                games: false,
                window: None,
                versions: false,
                json: false,
                swing: false,
            }
        );
        let all = report_args(&[
            "a.jsonl",
            "b.jsonl",
            "--source=all",
            "--mode=random",
            "--patch=v0.2.3",
            "--pilot",
            "ai",
            "--card=core-001",
            "--json",
        ])
        .unwrap();
        assert_eq!(all.files, [PathBuf::from("a.jsonl"), PathBuf::from("b.jsonl")]);
        assert_eq!(
            (all.source, all.mode, all.pilot),
            (SourceFilter::All, Some(GameMode::Random), Some(PilotFilter::Ai))
        );
        assert_eq!(
            (all.patch.as_deref(), all.card.as_deref(), all.json),
            (Some("v0.2.3"), Some("core-001"), true)
        );

        assert!(report_args(&["a.jsonl", "--games"]).unwrap().games);
        assert!(report_args(&["a.jsonl", "--games", "--card=core-001"]).is_err());

        assert!(report_args(&[]).is_err());
        assert!(report_args(&["a.jsonl", "--games=3"]).is_err());
        let refused = report_args(&["a.jsonl", "--source=practice"])
            .unwrap_err()
            .to_string();
        assert!(refused.contains("must be one of live, dev, all"), "{refused}");
        assert!(report_args(&["a.jsonl", "--mode=bo5"]).is_err());
        assert!(report_args(&["a.jsonl", "--pilot=robot"]).is_err());
        assert!(parse(&["--games=3", "report", "a.jsonl"]).is_err());
        assert_eq!(parse(&["--games=3"]).unwrap().command, None);
    }

    #[test]
    fn sample_size_is_a_stats_subcommand() {
        assert_eq!(
            parse(&["sample-size", "--sigma", "0.03", "--explain"])
                .unwrap()
                .command,
            Some(Command::SampleSize(sample_size::Args {
                sigma: 0.03,
                rho: sample_size::DEFAULT_RHO,
                explain: true
            }))
        );
        assert!(parse(&["sample-size", "--games", "5"]).is_err());
    }

    /// A development game of random mode played by two AIs, first seat p1, as a line of JSON. `counts` is
    /// each seat's `[fatigueDraws, fatigueDamage, trapsSet, trapsFired, positionSwitches, radiantUpgrades]`
    /// (R1256000), or none for a record written before them.
    fn game_line(
        id: &str,
        patch: &str,
        winner: &str,
        reason: &str,
        turns: i32,
        counts: Option<[[i32; 6]; 2]>,
    ) -> String {
        let seat = |n: usize| {
            let mut seat =
                serde_json::json!({ "deck": ["core-001"], "opening": [], "drawn": [], "played": [] });
            if let Some(counts) = counts {
                let [
                    fatigue_draws,
                    fatigue_damage,
                    traps_set,
                    traps_fired,
                    switches,
                    upgrades,
                ] = counts[n];
                seat["fatigueDraws"] = fatigue_draws.into();
                seat["fatigueDamage"] = fatigue_damage.into();
                seat["trapsSet"] = traps_set.into();
                seat["trapsFired"] = traps_fired.into();
                seat["positionSwitches"] = switches.into();
                seat["radiantUpgrades"] = upgrades.into();
            }
            seat
        };
        serde_json::json!({
            "id": id,
            "source": "dev",
            "mode": "random",
            "patch": patch,
            "pilots": { "p1": "ai", "p2": "ai" },
            "game": {
                "first": "p1",
                "winner": winner,
                "reason": reason,
                "turns": turns,
                "seats": { "p1": seat(0), "p2": seat(1) }
            }
        })
        .to_string()
    }

    /// Four development games of two patches, one drawn, one at the turn cap, two without R1256000's
    /// counts, and one live game.
    fn game_lines() -> Vec<String> {
        vec![
            game_line(
                "dev:v0.2.3:dev:1",
                "v0.2.3",
                "p1",
                "hero-death",
                9,
                Some([[0, 0, 2, 1, 3, 1], [2, 3, 1, 0, 1, 2]]),
            ),
            game_line(
                "dev:v0.2.3:dev:2",
                "v0.2.3",
                "draw",
                "turn-cap",
                40,
                Some([[0; 6]; 2]),
            ),
            game_line("dev:v0.2.3:dev:3", "v0.2.3", "p2", "hero-death", 12, None),
            game_line("dev:v0.2.2b:dev:1", "v0.2.2b", "p1", "alt-win", 15, None),
            record_line("m1", "live", "bo1", "p1", &["core-002"]),
        ]
    }

    fn games_of(flags: &[&str]) -> GameReport {
        let args = report_args(&[&["a.jsonl", "--games"], flags].concat()).unwrap();
        game_report(
            &parse_game_record_lines(&game_lines().join("\n")).unwrap(),
            &filter_of(&args),
        )
    }

    #[test]
    fn games_report_json_counts_a_draw_a_turn_cap_and_a_record_written_before_the_counts() {
        let report = games_of(&["--source=dev"]);
        assert_eq!(
            render_games(&report, true),
            serde_json::to_string_pretty(&report).unwrap()
        );
        let reasons = |counts: &[(&str, i32)]| {
            let mut all = serde_json::json!({
                "hero-death": 0, "both-heroes-dead": 0, "concede": 0, "draw-accepted": 0, "turn-cap": 0,
                "disconnect": 0, "match-ceiling": 0, "voided": 0, "alt-win": 0, "won-by-effect": 0,
                "voted-out": 0, "both-voted-out": 0, "fled": 0, "fled-decisive": 0,
                "puzzle-submitted": 0, "valor": 0
            });
            for (reason, count) in counts {
                all[reason] = (*count).into();
            }
            all
        };
        assert_eq!(
            serde_json::to_value(&report).unwrap(),
            serde_json::json!({
                "filter": { "source": "dev", "mode": null, "patch": null, "pilot": "unified" },
                "otherSources": 1,
                "groups": [
                    {
                        "patch": "v0.2.3", "mode": "random", "source": "dev",
                        "games": 3, "draws": 1, "firstWins": 1,
                        "firstShare": 0.5, "firstLow": 0.095, "firstHigh": 0.905,
                        "reasons": reasons(&[("hero-death", 2), ("turn-cap", 1)]),
                        "turnQuartiles": [9, 12, 40],
                        "counted": 2, "fatigueGames": 1, "fatigueShare": 0.5, "fatigueDamageMean": 1.5,
                        "trapsSet": 3, "trapsFired": 1, "trapsFiredPerSet": 0.333,
                        "positionSwitches": 4, "positionSwitchesMean": 2.0, "radiantUpgrades": 3, "radiantUpgradesMean": 1.5
                    },
                    {
                        "patch": "v0.2.2b", "mode": "random", "source": "dev",
                        "games": 1, "draws": 0, "firstWins": 1,
                        "firstShare": 1.0, "firstLow": 0.207, "firstHigh": 1.0,
                        "reasons": reasons(&[("alt-win", 1)]),
                        "turnQuartiles": [15, 15, 15],
                        "counted": 0, "fatigueGames": null, "fatigueShare": null, "fatigueDamageMean": null,
                        "trapsSet": null, "trapsFired": null, "trapsFiredPerSet": null,
                        "positionSwitches": null, "positionSwitchesMean": null, "radiantUpgrades": null, "radiantUpgradesMean": null
                    }
                ]
            })
        );
    }

    #[test]
    fn games_report_text_names_the_filter_each_group_and_what_it_left_out() {
        let text = render_games(&games_of(&["--source=dev"]), false);
        let expected = [
            "Games: AI development runs, every mode, every patch, human and AI pilots (unified).",
            "",
            "v0.2.3 random dev: 3 games, 1 drawn",
            "  first seat won 1 of 2 decided: 50.0%, 95% interval 9.5% to 90.5%",
            "  endings: hero-death 2, turn-cap 1",
            "  turns, quartiles: 9, 12, 40",
            "  fatigue: a draw from an empty library in 1 of 2 games (50.0%), 1.50 damage a game",
            "  traps: 1 fired of 3 set, 0.33 a set",
            "  position switches: 4, 2.00 a game",
            "  Radiant upgrades: 3, 1.50 a game",
            "  (fatigue, traps, switches and upgrades over the 2 of 3 games whose records carry R1256000's counts)",
            "",
            "v0.2.2b random dev: 1 games, 0 drawn",
            "  first seat won 1 of 1 decided: 100.0%, 95% interval 20.7% to 100.0%",
            "  endings: alt-win 1",
            "  turns, quartiles: 15, 15, 15",
            "  fatigue, traps, switches and upgrades: unknown, no record of these games carries R1256000's counts",
            "",
            "Left out: 1 records of a source --source=dev does not read (R378).",
        ];
        assert_eq!(text, expected.join("\n"));
    }

    #[test]
    fn games_report_adds_both_seats_switches_and_upgrades_whichever_seat_holds_them() {
        let totals = |counts: [[i32; 6]; 2]| {
            let line = game_line("dev:v0.2.3:dev:1", "v0.2.3", "p1", "hero-death", 9, Some(counts));
            let report = game_report(
                &parse_game_record_lines(&line).unwrap(),
                &filter_of(&report_args(&["a.jsonl", "--games", "--source=dev"]).unwrap()),
            );
            let group = &report.groups[0].figures;
            (group.position_switches, group.radiant_upgrades)
        };
        let (p1, p2) = ([0, 0, 0, 0, 3, 1], [0, 0, 0, 0, 1, 2]);
        assert_eq!(totals([p1, p2]), (Some(4), Some(3)));
        assert_eq!(totals([p2, p1]), (Some(4), Some(3)));
    }

    #[test]
    fn games_report_counts_a_game_only_when_both_seats_carry_all_six_counts() {
        let mut partial: Value = serde_json::from_str(&game_line(
            "dev:v0.2.3:dev:4",
            "v0.2.3",
            "p1",
            "hero-death",
            10,
            Some([[1; 6]; 2]),
        ))
        .unwrap();
        partial["game"]["seats"]["p2"]
            .as_object_mut()
            .unwrap()
            .remove("positionSwitches");
        let mut lines = game_lines();
        lines.push(partial.to_string());
        let args = report_args(&["a.jsonl", "--games", "--source=dev"]).unwrap();
        let report = game_report(
            &parse_game_record_lines(&lines.join("\n")).unwrap(),
            &filter_of(&args),
        );
        let group = &report.groups[0].figures;
        assert_eq!((group.games, group.counted), (4, 2));
        assert_eq!(group.fatigue_games, Some(1));
        assert_eq!(
            (group.position_switches, group.radiant_upgrades),
            (Some(4), Some(3))
        );
        assert!(render_games(&report, false).contains(
            "  (fatigue, traps, switches and upgrades over the 2 of 4 games whose records carry R1256000's counts)"
        ));
    }

    #[test]
    fn r2567000_games_report_reads_the_first_seat_over_decided_games_and_unknown_when_all_drawn() {
        let lines = [
            game_line("dev:v0.2.3:dev:1", "v0.2.3", "draw", "turn-cap", 40, None),
            game_line("dev:v0.2.3:dev:2", "v0.2.3", "draw", "draw-accepted", 20, None),
        ];
        let report = game_report(
            &parse_game_record_lines(&lines.join("\n")).unwrap(),
            &filter_of(&report_args(&["a.jsonl", "--games", "--source=dev"]).unwrap()),
        );
        let figures = &report.groups[0].figures;
        assert_eq!((figures.games, figures.draws, figures.first_share), (2, 2, None));
        assert_eq!(
            serde_json::to_value(&report).unwrap()["groups"][0]["firstShare"],
            Value::Null
        );
        let text = render_games(&report, false);
        assert!(
            text.contains("v0.2.3 random dev: 2 games, 2 drawn\n  first seat: unknown, no game was won\n"),
            "{text}"
        );
    }

    #[test]
    fn r1994000_games_report_over_the_analysis_fixtures_is_their_committed_report() {
        let dev = PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../analysis/fixtures/dev-40.jsonl"
        ));
        let live = PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../analysis/fixtures/live-40.jsonl"
        ));
        let games = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../analysis/fixtures/games.report.json"
        );
        let counts = PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../analysis/fixtures/counts.jsonl"
        ));
        let counts_report = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../analysis/fixtures/counts.report.json"
        );
        let all = CardStatsFilter {
            source: SourceFilter::All,
            mode: None,
            patch: None,
            pilot: PilotFilter::Unified,
        };
        for (files, report) in [(vec![dev, live], games), (vec![counts], counts_report)] {
            let committed = std::fs::read_to_string(report).unwrap();
            let figures = game_report(&read_records(&files).unwrap(), &all);
            assert_eq!(render_games(&figures, true), committed.trim_end(), "{report}");
        }
    }

    #[test]
    fn games_report_reads_the_records_the_card_report_reads() {
        let groups = |flags: &[&str]| -> Vec<String> {
            games_of(flags)
                .groups
                .iter()
                .map(|group| format!("{} {} {}", group.patch, group.mode, group.source))
                .collect()
        };
        let both_dev = ["v0.2.3 random dev", "v0.2.2b random dev"];

        assert_eq!(groups(&[]), ["v0.2.3 bo1 live"]);
        assert_eq!(games_of(&[]).other_sources, 4);
        assert_eq!(
            groups(&["--source=all"]),
            ["v0.2.3 random dev", "v0.2.2b random dev", "v0.2.3 bo1 live"]
        );
        assert_eq!(
            groups(&["--source=all", "--patch=v0.2.2b"]),
            ["v0.2.2b random dev"]
        );
        assert_eq!(games_of(&["--source=all", "--patch=v0.2.2b"]).other_sources, 0);
        assert_eq!(groups(&["--source=all", "--mode=bo1"]), ["v0.2.3 bo1 live"]);
        assert_eq!(groups(&["--source=all", "--pilot=human"]), ["v0.2.3 bo1 live"]);
        assert_eq!(groups(&["--source=all", "--pilot=ai"]), both_dev);

        let none = games_of(&["--patch=v0.0.1"]);
        assert!(none.groups.is_empty());
        assert!(render_games(&none, false).contains("No game the filter reads."));
    }

    /// A game record as a line of JSON: the shape `--out` writes.
    fn record_line(id: &str, source: &str, mode: &str, winner: &str, deck_p2: &[&str]) -> String {
        let pilot = if source == "live" { "human" } else { "ai" };
        record_line_piloted(id, source, mode, winner, deck_p2, [pilot, pilot])
    }

    fn record_line_piloted(
        id: &str,
        source: &str,
        mode: &str,
        winner: &str,
        deck_p2: &[&str],
        pilots: [&str; 2],
    ) -> String {
        serde_json::json!({
            "id": id,
            "source": source,
            "mode": mode,
            "patch": "v0.2.3",
            "versions": 2,
            "pilots": { "p1": pilots[0], "p2": pilots[1] },
            "game": {
                "first": "p1",
                "winner": winner,
                "reason": "hero-death",
                "turns": 9,
                "seats": {
                    "p1": { "deck": ["core-001", "core-002"], "opening": ["core-001"], "drawn": ["core-002"],
                            "played": ["core-001"], "playedTurns": [2] },
                    "p2": { "deck": deck_p2, "opening": [], "drawn": ["core-002"], "played": [] }
                }
            }
        })
        .to_string()
    }

    /// A scratch directory of its own, holding the files given as (name, text).
    fn scratch(files: &[(&str, String)]) -> (PathBuf, Vec<PathBuf>) {
        static SCRATCH: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = SCRATCH.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("jackioh-stats-report-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let paths = files
            .iter()
            .map(|(name, text)| {
                let path = dir.join(name);
                std::fs::write(&path, text).unwrap();
                path
            })
            .collect();
        (dir, paths)
    }

    fn report_of(files: &[PathBuf], flags: &[&str]) -> (ReportArgs, CardStatsReport) {
        let named: Vec<&str> = files.iter().map(|path| path.to_str().unwrap()).collect();
        let args = report_args(&[named, flags.to_vec()].concat()).unwrap();
        let report = report(&args).unwrap();
        (args, report)
    }

    #[test]
    fn report_over_files_is_card_stats_over_their_records_in_the_order_named() {
        let live = record_line("m1", "live", "bo1", "p1", &["core-002", "core-003"]);
        let dev_a = record_line("dev:v0.2.3:dev:1", "dev", "random", "p2", &["core-002"]);
        let dev_b = record_line("dev:v0.2.3:dev:2", "dev", "random", "p1", &["core-003"]);
        let (dir, paths) = scratch(&[
            ("live.jsonl", format!("{live}\n")),
            ("dev.jsonl", format!("{dev_a}\n\n{dev_b}\n")),
        ]);
        let records = parse_game_record_lines(&format!("{live}\n{dev_a}\n{dev_b}\n")).unwrap();

        let (_, by_default) = report_of(&paths, &[]);
        assert_eq!(by_default.games, 1);
        let live_merged = CardStatsFilter {
            pilot: PilotFilter::Unified,
            ..DEFAULT_CARD_STATS_FILTER.clone()
        };
        assert_eq!(by_default, card_stats(&records, &live_merged));

        let (_, everything) = report_of(&paths, &["--source=all"]);
        assert_eq!(everything.games, 3);
        let all = CardStatsFilter {
            source: SourceFilter::All,
            ..DEFAULT_CARD_STATS_FILTER.clone()
        };
        assert_eq!(everything, card_stats(&records, &all));
        let reversed: Vec<PathBuf> = paths.iter().rev().cloned().collect();
        assert_eq!(report_of(&reversed, &["--source=all"]).1, everything);

        let (_, narrowed) = report_of(
            &paths,
            &["--source=dev", "--mode=random", "--patch=v0.2.3", "--pilot=ai"],
        );
        let filter = CardStatsFilter {
            source: SourceFilter::Dev,
            mode: Some(GameMode::Random),
            patch: Some("v0.2.3".to_string()),
            pilot: PilotFilter::Ai,
        };
        assert_eq!(narrowed, card_stats(&records, &filter));
        assert_eq!((narrowed.games, narrowed.decks), (2, 4));

        let (one_args, one) = report_of(&paths, &["--source=all", "--card=core-003"]);
        assert_eq!(
            one.cards
                .iter()
                .map(|stats| stats.card.as_str())
                .collect::<Vec<_>>(),
            ["core-003"]
        );
        let (none_args, none) = report_of(&paths, &["--card=core-099"]);
        assert!(render(&none, &none_args, |_| None).contains(
            "\nNo deck the filter counts held core-099.\n\nVariants of core-099:\nNo variant recorded."
        ));
        assert!(!render(&one, &one_args, |_| None).contains("No deck"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn r2427000_report_json_is_the_report_with_each_cards_never_drawn_tally_and_drawn_delta() {
        let (dir, paths) = scratch(&[(
            "a.jsonl",
            format!(
                "{}\n{}\n{}\n",
                record_line("m1", "live", "bo1", "p1", &["core-001"]),
                record_line("m2", "live", "bo1", "p1", &["core-001"]),
                record_line("m3", "live", "bo1", "p2", &["core-001"]),
            ),
        )]);
        let (args, report) = report_of(&paths, &["--json"]);
        assert_eq!((report.games, report.decks), (3, 6));
        let printed = render(&report, &args, |_| Some("never shown".to_string()));
        let parsed: Value = serde_json::from_str(&printed).unwrap();
        assert_eq!(
            parsed["filter"],
            serde_json::json!({ "source": "live", "mode": null, "patch": null, "pilot": "unified" })
        );
        assert_eq!((&parsed["games"], &parsed["decks"]), (&3.into(), &6.into()));
        let first = &parsed["cards"][0];
        assert_eq!(first["card"], "core-001");
        assert_eq!(
            first["inDeck"],
            serde_json::json!({ "games": 6, "wins": 3, "draws": 0 })
        );
        assert_eq!(
            first["notDrawn"],
            serde_json::json!({ "games": 3, "wins": 1, "draws": 0 })
        );
        let delta = first["drawnDelta"].as_f64().expect("core-001 has drawnDelta");
        assert!((delta - 1.0 / 3.0).abs() < 1e-12);
        assert_eq!(first["goingFirst"], first["played"]);
        assert_eq!(
            first["drawnNotPlayed"],
            serde_json::json!({ "games": 0, "wins": 0, "draws": 0 })
        );
        let second = &parsed["cards"][1];
        assert_eq!(second["card"], "core-002");
        assert_eq!(
            second["notDrawn"],
            serde_json::json!({ "games": 0, "wins": 0, "draws": 0 })
        );
        assert!(second["drawnDelta"].is_null());
        let mut bare = parsed.clone();
        for row in bare["cards"].as_array_mut().expect("rows") {
            row.as_object_mut().expect("a row").remove("notDrawn");
            row.as_object_mut().expect("a row").remove("drawnDelta");
        }
        assert_eq!(bare, serde_json::to_value(&report).unwrap());
        let table = render(&report, &ReportArgs { json: false, ..args }, |card| {
            (card == "core-001").then(|| "Alpha".to_string())
        });
        assert!(table.starts_with(
            "Card win rates: live games, every mode, every patch, human and AI pilots (unified)."
        ));
        assert!(table.contains("core-001 Alpha"));
        assert!(table.contains("Not drawn"));
        assert!(table.contains("Drawn Δ"));
        assert!(!table.contains("Played Δ"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    // R5289000: as `analysis/fixtures/dev-40.report.json` holds it, never in the two-space form; `println!`
    // ends the line the file holds.
    #[test]
    fn r5289000_report_json_prints_a_row_a_line() {
        let (dir, paths) = scratch(&[(
            "a.jsonl",
            format!(
                "{}\n{}\n",
                record_line("m1", "live", "bo1", "p1", &["core-001"]),
                record_line("m2", "live", "bo1", "p2", &["core-001"]),
            ),
        )]);
        let (args, report) = report_of(&paths, &["--json"]);
        assert!(!report.cards.is_empty());
        let file = format!("{}\n", render(&report, &args, |_| None));
        assert_eq!(
            crate::json_layout::layout(&file, crate::format_json::REPORT_DEPTH),
            file
        );
        let parsed = crate::patches::js::parse(&file).unwrap();
        assert_ne!(
            file,
            format!("{}\n", crate::patches::js::stringify_pretty(&parsed))
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn r2427000_report_window_json_adds_the_two_figures_to_each_cards_row() {
        let (dir, paths) = scratch(&[(
            "a.jsonl",
            format!(
                "{}\n{}\n{}\n",
                record_line("m1", "live", "bo1", "p1", &["core-001"]),
                record_line("m2", "live", "bo1", "p1", &["core-001"]),
                record_line("m3", "live", "bo1", "p2", &["core-001"]),
            ),
        )]);
        let named: Vec<&str> = paths.iter().map(|path| path.to_str().unwrap()).collect();
        let args = report_args(&[named, vec!["--window", "v0.2.3b", "--json"]].concat()).unwrap();
        let report = window_report(&args, "v0.2.3b").unwrap();
        let printed = render_window(&report, &args, |_| None);
        let parsed: Value = serde_json::from_str(&printed).unwrap();
        let first = parsed["cards"]
            .as_array()
            .expect("rows")
            .iter()
            .find(|row| row["stats"]["card"] == "core-001")
            .expect("core-001 has a row");
        assert_eq!(
            first["notDrawn"],
            serde_json::json!({ "games": 3, "wins": 1, "draws": 0 })
        );
        let delta = first["drawnDelta"].as_f64().expect("core-001 has drawnDelta");
        assert!((delta - 1.0 / 3.0).abs() < 1e-12);
        let mut bare = parsed.clone();
        for row in bare["cards"].as_array_mut().expect("rows") {
            let row = row.as_object_mut().expect("a row");
            row.remove("notDrawn");
            row.remove("drawnDelta");
        }
        assert_eq!(bare, serde_json::to_value(&report).unwrap());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn r807000_report_splits_human_bot_and_merged_and_displays_merged() {
        let bot_game = record_line_piloted("m1", "live", "bo1", "p2", &["core-003"], ["human", "ai"]);
        let dev = record_line("dev:v0.2.3:dev:1", "dev", "random", "p1", &["core-003"]);
        let (dir, paths) = scratch(&[("a.jsonl", format!("{bot_game}\n{dev}\n"))]);
        let held = |report: &CardStatsReport, card: &str| {
            report
                .cards
                .iter()
                .find(|stats| stats.card == card)
                .map(|stats| stats.in_deck.games)
        };

        let (_, by_default) = report_of(&paths, &[]);
        assert_eq!((by_default.games, by_default.decks), (1, 2));
        assert_eq!(by_default.filter.pilot, PilotFilter::Unified);
        assert_eq!(held(&by_default, "core-001"), Some(1));
        assert_eq!(held(&by_default, "core-003"), Some(1));
        let (_, people) = report_of(&paths, &["--pilot=human"]);
        assert_eq!((people.games, people.decks), (1, 1));
        assert_eq!(held(&people, "core-001"), Some(1));
        assert_eq!(held(&people, "core-003"), None);
        let (_, bots) = report_of(&paths, &["--pilot=ai"]);
        assert_eq!((bots.games, bots.decks), (1, 1));
        assert_eq!(held(&bots, "core-001"), None);
        assert_eq!(held(&bots, "core-003"), Some(1));
        let (_, dev_default) = report_of(&paths, &["--source=dev"]);
        assert_eq!(
            (dev_default.filter.pilot, dev_default.decks),
            (PilotFilter::Unified, 2)
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn r1367000_report_window_reads_each_card_over_its_own_window() {
        let on = |id: &str, patch: &str| {
            record_line(id, "live", "bo1", "p1", &["classic-055"])
                .replace("\"v0.2.3\"", &format!("\"{patch}\""))
        };
        let (dir, paths) = scratch(&[(
            "a.jsonl",
            format!("{}\n{}\n", on("m1", "v0.2.3"), on("m2", "v0.2.3b")),
        )]);
        let named: Vec<&str> = paths.iter().map(|path| path.to_str().unwrap()).collect();
        let args = report_args(&[named, vec!["--window", "v0.2.3b"]].concat()).unwrap();
        let report = window_report(&args, "v0.2.3b").unwrap();
        assert_eq!(report.patch.versions, ["v0.2.3", "v0.2.3b"]);
        let games = |card: &str| report.card(card).map(|card| card.stats.in_deck.games);
        assert_eq!(games("core-001"), Some(2));
        assert_eq!(games("classic-055"), Some(1));
        let micro = report.card("classic-055").unwrap();
        assert_eq!(micro.window.versions, ["v0.2.3b"]);
        assert_eq!(micro.window.source, jackioh_engine::WindowSource::Provisional);
        assert!(render_window(&report, &args, |_| None).contains("classic-055: from v0.2.3b"));
        assert!(report_args(&["a.jsonl", "--window=v0.2.3b", "--patch=v0.2.3"]).is_err());
        assert!(report_args(&["a.jsonl", "--window=v0.2.3b", "--games"]).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn r4675001_report_versions_reads_record_files_as_the_route_reads_totals() {
        let live = record_line("m1", "live", "bo1", "p1", &["core-003"]);
        let dev = record_line("dev:v0.2.3:dev:1", "dev", "random", "p2", &["core-003"]);
        let (dir, paths) = scratch(&[("a.jsonl", format!("{live}\n{dev}\n"))]);
        let named: Vec<&str> = paths.iter().map(|path| path.to_str().unwrap()).collect();
        let args = report_args(&[named.clone(), vec!["--versions", "--card", "core-001"]].concat()).unwrap();
        assert!(args.versions);
        let table = versions_report(&args).unwrap();

        let mut totals = StatsTotals::default();
        for record in read_records(&paths).unwrap() {
            totals.fold(&record, false);
        }
        let versions = jackioh_cards::deck_play_versions();
        let history = jackioh_cards::patch_history();
        let mut every = play_version_figures(
            &totals,
            &PlayVersionQuery {
                versions: &versions,
                tokens: &[],
                history: &history,
                live_pilot: PilotFilter::Unified,
                mode: ModeFilter::All,
                min_sample: jackioh_shared::config::CARD_STATS_MIN_SAMPLE,
            },
        );
        every.versions.retain(|row| row.card == "core-001");
        assert_eq!(
            serde_json::to_value(&table).unwrap(),
            serde_json::to_value(&every).unwrap()
        );
        assert_eq!(
            table.versions.len(),
            versions
                .iter()
                .filter(|version| version.card == "core-001")
                .count()
        );
        let spanning = versions
            .iter()
            .find(|version| version.card == "core-001" && version.versions.iter().any(|at| at == "v0.2.3"))
            .unwrap();
        let row = table.versions.iter().find(|row| row.id == spanning.id).unwrap();
        assert_eq!((row.games, row.has_enough_games), (2, false));
        assert!(format_play_versions(&table).contains(&format!("{} ", spanning.id)));
        let bo1 = report_args(&[named.clone(), vec!["--versions", "--card=core-001", "--mode=bo1"]].concat())
            .unwrap();
        let bo1 = versions_report(&bo1).unwrap();
        assert_eq!(
            bo1.versions
                .iter()
                .find(|row| row.id == spanning.id)
                .unwrap()
                .games,
            1
        );

        for refused in [
            &["--patch", "v0.2.3"][..],
            &["--source", "dev"],
            &["--games"],
            &["--window", "v0.2.3"],
        ] {
            assert!(
                report_args(&[named.clone(), vec!["--versions"], refused.to_vec()].concat()).is_err(),
                "{refused:?}"
            );
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn report_names_the_file_and_line_it_cannot_read() {
        let good = record_line("m1", "live", "bo1", "p1", &["core-002"]);
        let (dir, paths) = scratch(&[
            ("good.jsonl", format!("{good}\n")),
            ("bad.jsonl", format!("{good}\n{{\"id\":\"x\"}}\n")),
            ("garbled.jsonl", "not json\n".to_string()),
        ]);
        let named = |path: &PathBuf| path.display().to_string();
        let args = |files: &[PathBuf]| ReportArgs {
            files: files.to_vec(),
            ..report_args(&["x"]).unwrap()
        };

        let bad = report(&args(&[paths[0].clone(), paths[1].clone()]))
            .unwrap_err()
            .to_string();
        assert!(
            bad.starts_with(&format!("{}: line 2: ", named(&paths[1]))),
            "{bad}"
        );
        let garbled = report(&args(&paths[2..])).unwrap_err().to_string();
        assert!(
            garbled.starts_with(&format!("{}: line 1: ", named(&paths[2]))),
            "{garbled}"
        );
        let missing = dir.join("missing.jsonl");
        let absent = format!("{:#}", report(&args(std::slice::from_ref(&missing))).unwrap_err());
        assert!(
            absent.contains(&format!("reading {}", named(&missing))),
            "{absent}"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    fn options_of(argv: &[&str]) -> Result<DevRunOptions> {
        jackioh_cards::register_all();
        run_options(&parse(argv).unwrap(), "v0.2.3".to_string())
    }

    #[test]
    fn r1284000_force_takes_a_tokens_card_and_refuses_an_unknown_id_or_an_unshipped_sets_card() {
        let plain = options_of(&[]).unwrap();
        assert_eq!((plain.series.as_str(), plain.force), ("dev", None));
        assert_eq!(plain.patch, "v0.2.3");

        let forced = options_of(&["--force=core-090"]).unwrap();
        assert_eq!(
            (forced.series.as_str(), forced.force.as_deref()),
            ("dev-force-core-090", Some("core-090"))
        );
        let token = options_of(&["--force=core-t-felinor"]).unwrap();
        assert_eq!(
            (token.series.as_str(), token.force.as_deref()),
            ("dev-force-classic-032", Some("classic-032"))
        );
        let refused = options_of(&["--force=core-090", "--series=a"])
            .unwrap_err()
            .to_string();
        assert!(refused.contains("--series"), "{refused}");
        assert!(refused.contains("--force"), "{refused}");
        assert!(refused.contains("R1284000"), "{refused}");
        assert!(refused.contains("dev-force-core-090"), "{refused}");
        assert_eq!(options_of(&["--series=a"]).unwrap().series, "a");

        let unknown = options_of(&["--force=no-such-card"]).unwrap_err().to_string();
        assert!(unknown.contains("not in the catalog"), "{unknown}");
        let carried = options_of(&["--force=classic-t-glitch"]).unwrap_err().to_string();
        assert!(
            carried.contains("no deckable card's refs name this token"),
            "{carried}"
        );
        // R1420: no catalog set is unshipped today, so a card of the reserved Boss set is made from one.
        let mut unshipped = jackioh_cards::CATALOG["core-090"].clone();
        unshipped.set = jackioh_engine::SetName::Boss;
        let refused = golden::carrier_of("core-090", &unshipped)
            .unwrap_err()
            .to_string();
        assert!(refused.contains("has not shipped (R1420)"), "{refused}");
    }

    #[test]
    fn r1676000_a_run_under_a_selfplay_series_is_refused() {
        let refused = options_of(&["--series=selfplay:learned"])
            .unwrap_err()
            .to_string();
        assert!(refused.contains("R1676000"), "{refused}");
        assert!(refused.contains("selfplay:learned"), "{refused}");
        assert_eq!(options_of(&["--series=gather"]).unwrap().series, "gather");
        assert_eq!(options_of(&["--series=selfplay"]).unwrap().series, "selfplay");
        // R4702000: the subcommand is gone.
        assert!(parse(&["from-selfplay", "a.jsonl", "--out", "r.jsonl"]).is_err());
    }

    /// `compare`'s options as `main.rs` mounts the subcommand.
    fn compare_args(argv: &[&str]) -> Result<CompareArgs, clap::Error> {
        let cli = Cli::try_parse_from(["stats", "compare"].into_iter().chain(argv.iter().copied()))?;
        match cli.args.command {
            Some(Command::Compare(compared)) => Ok(compared),
            _ => panic!("`stats compare` parsed as something else"),
        }
    }

    #[test]
    fn r1284000_compare_reads_its_options() {
        assert_eq!(
            compare_args(&[
                "--before", "a.jsonl", "b.jsonl", "--after", "c.jsonl", "--card", "core-090"
            ])
            .unwrap(),
            CompareArgs {
                before: vec![PathBuf::from("a.jsonl"), PathBuf::from("b.jsonl")],
                after: vec![PathBuf::from("c.jsonl")],
                card: "core-090".to_string(),
            }
        );
        assert!(compare_args(&["--before", "a.jsonl", "--card=core-090"]).is_err());
        assert!(compare_args(&["--before=a.jsonl", "--after=c.jsonl"]).is_err());
        assert!(compare_args(&["--after=c.jsonl", "--card=core-090"]).is_err());
        assert!(
            compare_args(&[
                "--before=a.jsonl",
                "--after=c.jsonl",
                "--card=core-090",
                "--games=3"
            ])
            .is_err()
        );
    }

    /// A forced run's record line, `record_line_piloted`'s shape: game `n` of `patch`'s run, "test-card" in
    /// the deck of `holder` ("p1", "p2", "none" or "both"), `winner` the winner.
    fn forced_line(patch: &str, n: i32, holder: &str, winner: &str) -> String {
        let deck = |seat: &str| {
            let mut deck = vec!["core-001", "core-002"];
            if holder == seat || holder == "both" {
                deck.push("test-card");
            }
            deck
        };
        serde_json::json!({
            "id": format!("dev:{patch}:t:{n}"),
            "source": "dev",
            "mode": "random",
            "patch": patch,
            "pilots": { "p1": "ai", "p2": "ai" },
            "game": {
                "first": "p1",
                "winner": winner,
                "reason": "hero-death",
                "turns": 9,
                "seats": {
                    "p1": { "deck": deck("p1"), "opening": [], "drawn": [], "played": [] },
                    "p2": { "deck": deck("p2"), "opening": [], "drawn": [], "played": [] }
                }
            }
        })
        .to_string()
    }

    /// Game `n` of a forced run, the holder (p1 when n is odd) winning or losing.
    fn forced_game(patch: &str, n: i32, holder_wins: bool) -> String {
        let (holder, other) = if n % 2 == 1 { ("p1", "p2") } else { ("p2", "p1") };
        forced_line(patch, n, holder, if holder_wins { holder } else { other })
    }

    /// Before: the holder wins games 1-5, loses 6-10; game 11 has no holder. After: wins 1-7, loses 8-9,
    /// draws 10; wins 12 (only this side played); game 13 has two holders.
    fn forced_runs() -> (Vec<GameRecord>, Vec<GameRecord>) {
        let mut before: Vec<String> = (1..=10).map(|n| forced_game("v0.2.3", n, n <= 5)).collect();
        before.push(forced_line("v0.2.3", 11, "none", "p1"));
        let mut after: Vec<String> = (1..=9).map(|n| forced_game("v0.2.3b", n, n <= 7)).collect();
        after.push(forced_line("v0.2.3b", 10, "p2", "draw"));
        after.push(forced_game("v0.2.3b", 12, true));
        after.push(forced_line("v0.2.3b", 13, "both", "p1"));
        let parse = |lines: Vec<String>| parse_game_record_lines(&lines.join("\n")).unwrap();
        (parse(before), parse(after))
    }

    #[test]
    fn r1284000_compare_prints_each_sides_rate_the_paired_difference_and_what_it_left_out() {
        let (before, after) = forced_runs();
        let compared = compare(&before, &after, "test-card");
        assert_eq!(
            (
                compared.before.games,
                compared.before.wins,
                compared.before.left_out
            ),
            (10, 5, 1)
        );
        assert_eq!(
            (compared.after.games, compared.after.wins, compared.after.left_out),
            (11, 8, 1)
        );
        assert_eq!(compared.paired.map(|paired| paired.games), Some(10));
        assert_eq!(compared.shadow, None);
        assert_eq!(
            render_compare(&compared, Some("Alpha")),
            format!(
                "test-card Alpha: the win rate of the seat whose deck alone holds it (R1284000)\n\
                 \x20 before  50.0% of 10 games, 95% interval 23.7% to 76.3%\n\
                 \x20 after   72.7% of 11 games, 95% interval 43.4% to 90.3%\n\
                 \x20 paired  +20.0 points over the 10 games on both sides, 95% interval -6.1 to +46.1, 2 decided (2 to wins, 0 to losses)\n\
                 \x20 inconclusive: only 2 of {} games decided (R4319000)\n\
                 \x20 left out: 1 game(s) before and 1 after, where no seat or both seats hold test-card",
                SCREEN_MIN_DECIDED
            )
        );
        assert!(render_compare(&compared, None).starts_with("test-card: the win rate"));
    }

    #[test]
    fn r1284000_compare_pairs_a_game_by_its_seed_once_and_only_where_both_sides_have_a_holder() {
        let line = |patch: &str, n: i32, holder: &str, winner: &str| forced_line(patch, n, holder, winner);
        let before = parse_game_record_lines(
            &[
                line("v0.2.3", 1, "p1", "p1"),
                line("v0.2.3", 1, "p1", "p2"),
                line("v0.2.3", 2, "none", "p1"),
                line("v0.2.3", 3, "p1", "p1"),
            ]
            .join("\n"),
        )
        .unwrap();
        let after = parse_game_record_lines(
            &[
                line("v0.2.3b", 1, "p1", "p2"),
                line("v0.2.3b", 2, "p2", "p2"),
                line("v0.2.3b", 3, "none", "p2"),
            ]
            .join("\n"),
        )
        .unwrap();
        let paired = compare(&before, &after, "test-card").paired.unwrap();
        assert_eq!(
            (paired.games, paired.mean, paired.low, paired.high),
            (1, -1.0, -1.0, 1.0)
        );
        let apart = compare(&before[..1], &after[1..2], "test-card");
        assert_eq!(apart.paired, None);
        assert!(render_compare(&apart, None).contains("\n  paired  no game is on both sides"));
    }

    /// R6291000: 40 paired games, 4 turned from losses to wins and 36 level, read 4 decided with
    /// today's interval (mean +10.0, low just above zero) and an inconclusive line.
    #[test]
    fn r6291000_compare_calls_a_forced_comparison_inconclusive_under_the_decided_floor() {
        let before: Vec<String> = (1..=40).map(|n| forced_game("v0.2.3", n, false)).collect();
        let after: Vec<String> = (1..=40).map(|n| forced_game("v0.2.3b", n, n <= 4)).collect();
        let parse = |lines: Vec<String>| parse_game_record_lines(&lines.join("\n")).unwrap();
        let compared = compare(&parse(before), &parse(after), "test-card");
        let paired = compared.paired.expect("every game is on both sides");
        assert_eq!(
            (
                paired.games,
                paired.decided,
                paired.turned_to_wins,
                paired.turned_to_losses
            ),
            (40, 4, 4, 0)
        );
        assert!((paired.mean - 0.1).abs() < 1e-12, "mean {}", paired.mean);
        let text = render_compare(&compared, None);
        assert!(
            text.contains(
                "  paired  +10.0 points over the 40 games on both sides, 95% interval +0.6 to +19.4, 4 decided (4 to wins, 0 to losses)"
            ),
            "{text}"
        );
        assert!(text.contains("inconclusive"), "{text}");
        assert!(text.contains("(R4319000)"), "{text}");
    }

    /// R6291000: exactly `SCREEN_MIN_DECIDED` decided games print no inconclusive line; one fewer,
    /// with the last game drawn, does.
    #[test]
    fn r6291000_compare_prints_no_inconclusive_line_at_the_floor() {
        let floor = SCREEN_MIN_DECIDED;
        let parse = |lines: &[String]| parse_game_record_lines(&lines.join("\n")).unwrap();
        let before: Vec<String> = (1..=floor)
            .map(|n| forced_game("v0.2.3", n as i32, false))
            .collect();
        let after: Vec<String> = (1..=floor)
            .map(|n| forced_game("v0.2.3b", n as i32, true))
            .collect();
        let compared = compare(&parse(&before), &parse(&after), "test-card");
        let paired = compared.paired.expect("every game is on both sides");
        assert_eq!(
            (
                paired.games,
                paired.decided,
                paired.turned_to_wins,
                paired.turned_to_losses
            ),
            (floor, floor, floor, 0)
        );
        assert!(
            !render_compare(&compared, None).contains("inconclusive"),
            "{}",
            render_compare(&compared, None)
        );
        let mut short_after: Vec<String> = (1..floor)
            .map(|n| forced_game("v0.2.3b", n as i32, true))
            .collect();
        short_after.push(forced_line("v0.2.3b", floor as i32, "p2", "draw"));
        let short = compare(&parse(&before), &parse(&short_after), "test-card");
        let short_paired = short.paired.expect("every game is on both sides");
        assert_eq!(short_paired.decided, floor - 1);
        assert!(
            render_compare(&short, None).contains("inconclusive"),
            "{}",
            render_compare(&short, None)
        );
    }

    #[test]
    fn r2089000_compare_adds_the_card_s_created_figures_on_each_side() {
        let (before, after) = forced_runs();
        let plain = compare(&before, &after, "test-card");
        assert_eq!((&plain.created_before, &plain.created_after), (&None, &None));
        assert!(!render_compare(&plain, None).contains("created"));

        let made = |line: String, used: bool| {
            let mut value: Value = serde_json::from_str(&line).unwrap();
            let p1 = &mut value["game"]["seats"]["p1"];
            if used {
                p1["createdUsed"] = serde_json::json!([{ "card": "test-card", "turn": 2, "radiant": false }]);
            } else {
                p1["createdUnused"] = serde_json::json!(["test-card"]);
            }
            value.to_string()
        };
        let lines = [
            made(forced_game("v0.2.3b", 1, true), true),
            made(forced_game("v0.2.3b", 2, true), false),
        ];
        let after = parse_game_record_lines(&lines.join("\n")).unwrap();
        let compared = compare(&before, &after, "test-card");
        assert_eq!(compared.created_before, None);
        let made_after = compared.created_after.clone().expect("a seat made one after");
        assert_eq!(
            (made_after.created_played.games, made_after.created_played.wins),
            (1, 1)
        );
        assert_eq!(
            (
                made_after.created_not_played.games,
                made_after.created_not_played.wins
            ),
            (1, 0)
        );
        let text = render_compare(&compared, None);
        assert!(
            text.ends_with(
                "\n  created before  no seat made one\n  created after   used 100.0% (1), not used 0.0% (1), Created Δ +100.0"
            ),
            "{text}"
        );
    }

    #[test]
    fn r2089000_report_keeps_only_the_named_card_in_both_tables() {
        let mut value: Value =
            serde_json::from_str(&record_line("m1", "live", "bo1", "p1", &["core-002"])).unwrap();
        value["game"]["seats"]["p1"]["createdUsed"] = serde_json::json!([
            { "card": "core-t-rush", "turn": 2, "radiant": false },
            { "card": "core-001", "turn": 3, "radiant": true },
        ]);
        let (dir, paths) = scratch(&[("made.jsonl", format!("{value}\n"))]);
        let ids = |report: &CardStatsReport| -> (Vec<String>, Vec<String>) {
            (
                report.cards.iter().map(|stats| stats.card.clone()).collect(),
                report.created.iter().map(|stats| stats.card.clone()).collect(),
            )
        };

        let (args, every) = report_of(&paths, &[]);
        assert_eq!(
            ids(&every),
            (
                vec!["core-001".into(), "core-002".into()],
                vec!["core-001".into(), "core-t-rush".into()]
            )
        );
        assert!(render(&every, &args, |_| None).contains("\n\nCreated cards: "));
        let (rush_args, rush) = report_of(&paths, &["--card=core-t-rush"]);
        assert_eq!(ids(&rush), (vec![], vec!["core-t-rush".into()]));
        let text = render(&rush, &rush_args, |_| None);
        assert!(!text.contains("No deck"), "{text}");
        assert!(text.contains("core-t-rush"), "{text}");
        let (_, deck) = report_of(&paths, &["--card=core-002"]);
        assert_eq!(ids(&deck), (vec!["core-002".into()], vec![]));
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// R4672003: after the card's other tables, as `stats-cards --card` prints them.
    #[test]
    fn r4672003_report_card_prints_the_variants_and_outputs_tables_and_json_writes_them() {
        let mut value: Value =
            serde_json::from_str(&record_line("m1", "live", "bo1", "p1", &["core-002"])).unwrap();
        let made_by = serde_json::json!({ "card": "core-001", "radiant": false });
        let p1 = &mut value["game"]["seats"]["p1"];
        p1["playedRadiant"] = serde_json::json!([false]);
        p1["playedVariants"] = serde_json::json!([{ "x": 3 }]);
        p1["createdUnused"] = serde_json::json!(["core-t-rush"]);
        p1["createdUnusedSources"] = serde_json::json!([made_by]);
        let (dir, paths) = scratch(&[("choices.jsonl", format!("{value}\n"))]);

        let (args, one) = report_of(&paths, &["--card=core-001"]);
        assert_eq!(
            one.choices
                .iter()
                .map(|row| row.card.as_str())
                .collect::<Vec<_>>(),
            ["core-001"]
        );
        let text = render(&one, &args, |card| {
            (card == "core-001").then(|| "Big D Fender".to_owned())
        });
        let (tables, choices) = text
            .split_once("\n\nVariants of core-001 Big D Fender:\n")
            .expect("the variants follow the card's other tables");
        assert!(tables.contains("core-001 Big D Fender"), "{tables}");
        let lines: Vec<&str> = choices.split('\n').collect();
        let split_wide = |line: &str| -> Vec<String> {
            line.split("  ")
                .map(str::trim)
                .filter(|cell| !cell.is_empty())
                .map(str::to_string)
                .collect()
        };
        let variant = lines
            .iter()
            .find(|line| line.starts_with("X=3"))
            .expect("the X=3 row");
        assert_eq!(split_wide(variant), ["X=3", "— (0)", "100.0% (1)"]);
        assert!(
            choices.contains("\n\nOutputs of core-001 Big D Fender:\n"),
            "{choices}"
        );
        let output = lines
            .iter()
            .find(|line| line.starts_with("core-t-rush"))
            .expect("the Rush Token's row");
        assert_eq!(
            split_wide(output),
            ["core-t-rush", "— (0)", "100.0% (1)", "— (0)", "— (0)"]
        );
        let (every_args, every) = report_of(&paths, &[]);
        assert!(!render(&every, &every_args, |_| None).contains("Variants of"));

        let (json_args, _) = report_of(&paths, &["--card=core-001", "--json"]);
        let parsed: Value = serde_json::from_str(&render(&one, &json_args, |_| None)).unwrap();
        let won = serde_json::json!({ "games": 1, "wins": 1, "draws": 0 });
        assert_eq!(
            parsed["choices"],
            serde_json::json!([{
                "card": "core-001",
                "variants": { "X=3": { "normal": won } },
                "outputs": { "core-t-rush": { "normal": won } },
            }])
        );
        let (none_args, none) = report_of(&paths, &["--card=core-002", "--json"]);
        let parsed: Value = serde_json::from_str(&render(&none, &none_args, |_| None)).unwrap();
        assert!(parsed.get("choices").is_none(), "{parsed}");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn r1284000_compare_adds_the_shadow_ban_or_watch_line() {
        // The ids come from the tables, which every sweep rewrites, and a sweep may leave `SHADOW_BAN`
        // empty, so its line is rendered from a comparison that names it.
        for &(banned, why_banned) in SHADOW_BAN {
            assert_eq!(compare(&[], &[], banned).shadow, Some(("SHADOW_BAN", why_banned)));
        }
        let compared = Comparison {
            shadow: Some(("SHADOW_BAN", "timeout: hard: 1 decision(s) over 2000 ms")),
            ..compare(&[], &[], "test-card")
        };
        let text = render_compare(&compared, None);
        assert!(
            text.contains("test-card is in SHADOW_BAN (timeout: hard: "),
            "{text}"
        );
        assert!(
            text.ends_with("its figures measure the AI as much as the card"),
            "{text}"
        );

        let (watched, why_watched) = SHADOW_WATCH[0];
        let forced = |patch: &str, win: bool| {
            let lines: Vec<String> = (1..=2)
                .map(|n| {
                    forced_line(patch, n, "p1", if win { "p1" } else { "p2" }).replace("test-card", watched)
                })
                .collect();
            lines.join("\n") + "\n"
        };
        let (dir, paths) = scratch(&[
            ("before.jsonl", forced("v0.2.3", false)),
            ("after.jsonl", forced("v0.2.3b", true)),
        ]);
        let args = compare_args(&[
            "--before",
            paths[0].to_str().unwrap(),
            "--after",
            paths[1].to_str().unwrap(),
            "--card",
            watched,
        ])
        .unwrap();
        let compared = comparison(&args).unwrap();
        assert_eq!(compared.shadow, Some(("SHADOW_WATCH", why_watched)));
        assert_eq!(
            compared.paired.map(|paired| (paired.games, paired.mean)),
            Some((2, 1.0))
        );
        let text = render_compare(&compared, None);
        assert!(
            text.contains(&format!("{watched} is in SHADOW_WATCH (")),
            "{text}"
        );
        assert!(
            text.ends_with("its figures measure the AI as much as the card"),
            "{text}"
        );
        assert!(!text.contains("left out"), "{text}");

        let missing = dir.join("missing.jsonl");
        let refused = comparison(&CompareArgs {
            before: vec![missing.clone()],
            ..args
        })
        .unwrap_err();
        assert!(format!("{refused:#}").contains(&format!("reading {}", missing.display())));
        std::fs::remove_dir_all(dir).unwrap();
    }

    use jackioh_ai::SearchBudget;

    /// The small budget the tests play at: `QUICK`'s fields (`crates/ai/tests/ai/dev_run.rs`).
    const FEW: SearchBudget = SearchBudget {
        nodes: 30,
        lethal_nodes: 10,
        determinizations: 1,
        beam_width: 1,
        root_branching: 6,
        branching: 2,
        max_depth: 2,
        finalists: 1,
    };

    /// The finished records of `from..from + games` in game order, played in chunks.
    fn chunk_records(from: i32, games: i32, options: &DevRunOptions) -> Vec<GameRecord> {
        let mut all = Vec::new();
        play_chunks(from, games, options, |chunk| {
            all.extend(chunk.into_iter().filter_map(|played| played.record));
            Ok(())
        })
        .unwrap();
        all
    }

    /// The same games played one at a time, each as the line `--out` would hold.
    fn serial_lines(from: i32, games: i32, options: &DevRunOptions) -> Vec<String> {
        (from..from + games)
            .filter_map(|n| dev_game_record(n, options))
            .map(|record| serde_json::to_string(&record).unwrap())
            .collect()
    }

    /// Like `selfplay`'s R1006001 test: the same games on one thread and on four give byte-identical
    /// record lines, plain and forced, and the card figures over them are unchanged.
    #[test]
    #[ignore = "daily: the same games on one thread and four; selfplay's r1006001 holds the thread-count rule per pull request"]
    fn stats_chunks_match_a_serial_run_on_one_or_four_threads_plain_and_forced() {
        jackioh_cards::register_all();
        let one = rayon::ThreadPoolBuilder::new().num_threads(1).build().unwrap();
        let four = rayon::ThreadPoolBuilder::new().num_threads(4).build().unwrap();
        for options in [
            DevRunOptions {
                series: "dev".to_string(),
                patch: "v0.9.9-test".to_string(),
                budget: Some(FEW),
                force: None,
                even: None,
                commit: None,
            },
            DevRunOptions {
                series: "dev-force-core-090".to_string(),
                patch: "v0.9.9-test".to_string(),
                budget: Some(FEW),
                force: Some("core-090".to_string()),
                even: None,
                commit: None,
            },
        ] {
            let expected = serial_lines(1, 6, &options);
            assert!(!expected.is_empty(), "the serial run finished no game");
            let lines_of = |records: &[GameRecord]| -> Vec<String> {
                records
                    .iter()
                    .map(|record| serde_json::to_string(record).unwrap())
                    .collect()
            };
            assert_eq!(lines_of(&one.install(|| chunk_records(1, 6, &options))), expected);
            let on_four = four.install(|| chunk_records(1, 6, &options));
            assert_eq!(lines_of(&on_four), expected);
            let filter = CardStatsFilter {
                source: SourceFilter::Dev,
                mode: Some(GameMode::Random),
                patch: Some(options.patch.clone()),
                pilot: PilotFilter::Ai,
            };
            assert_eq!(
                card_stats(&one.install(|| chunk_records(1, 6, &options)), &filter),
                card_stats(&on_four, &filter)
            );
        }
    }

    /// The sink bails after the first games it is handed; what it kept parses and is the serial run's first
    /// games.
    #[test]
    fn stats_a_stopped_run_keeps_whole_records_in_game_order() {
        jackioh_cards::register_all();
        let options = DevRunOptions {
            series: "dev".to_string(),
            patch: "v0.9.9-test".to_string(),
            budget: Some(FEW),
            force: None,
            even: None,
            commit: None,
        };
        let four = rayon::ThreadPoolBuilder::new().num_threads(4).build().unwrap();
        let mut kept = String::new();
        let mut handed = Vec::new();
        let stopped = four.install(|| {
            play_chunks(1, 6, &options, |games| {
                for played in &games {
                    handed.push(played.n);
                    if let Some(record) = &played.record {
                        kept.push_str(&serde_json::to_string(record).unwrap());
                        kept.push('\n');
                    }
                }
                anyhow::bail!("stopped after the first games");
            })
        });
        assert!(stopped.is_err(), "the bailed sink ends the run");
        assert_eq!(
            handed,
            (1..=handed.len() as i32).collect::<Vec<_>>(),
            "handed in game order from the first"
        );
        parse_game_record_lines(&kept).unwrap();
        let kept_lines: Vec<&str> = kept.lines().collect();
        let first = serial_lines(1, handed.len() as i32, &options);
        assert_eq!(kept_lines, first.iter().map(String::as_str).collect::<Vec<_>>());
    }

    /// How long a test game waits for another before the test calls the run stuck.
    const STUCK_SECONDS: u64 = 20;

    /// On four threads game 1 holds its thread until game 6 has been played, which a run of four at a time
    /// never reaches; the sink still sees every game once, in order.
    #[test]
    fn stats_no_game_waits_for_a_slower_one() {
        let four = rayon::ThreadPoolBuilder::new().num_threads(4).build().unwrap();
        let (six_played, six) = mpsc::channel::<()>();
        let six = std::sync::Mutex::new(six);
        let first_waited = std::sync::atomic::AtomicBool::new(false);
        let play = |n: i32| {
            if n == 1 {
                let got = six
                    .lock()
                    .unwrap()
                    .recv_timeout(std::time::Duration::from_secs(STUCK_SECONDS));
                first_waited.store(got.is_ok(), Ordering::Relaxed);
            }
            if n == 6 {
                six_played.send(()).unwrap();
            }
            PlayedGame {
                n,
                record: None,
                seconds: 0.0,
            }
        };
        let mut handed = Vec::new();
        four.install(|| {
            play_in_order(1, 8, play, |games| {
                handed.extend(games.iter().map(|played| played.n));
                Ok(())
            })
        })
        .unwrap();
        assert!(
            first_waited.load(Ordering::Relaxed),
            "game 6 was not played while game 1 was"
        );
        assert_eq!(handed, (1..=8).collect::<Vec<_>>());
    }

    /// `--out-every`'s groups, the short last one included, in game order: game 2 waits until the group
    /// from game 5 has been handed over.
    #[test]
    fn stats_groups_arrive_whole_and_a_slow_game_holds_back_only_its_own() {
        let four = rayon::ThreadPoolBuilder::new().num_threads(4).build().unwrap();
        let (five_handed, five) = mpsc::channel::<()>();
        let five = std::sync::Mutex::new(five);
        let second_waited = std::sync::atomic::AtomicBool::new(false);
        let play = |n: i32| {
            if n == 2 {
                let got = five
                    .lock()
                    .unwrap()
                    .recv_timeout(std::time::Duration::from_secs(STUCK_SECONDS));
                second_waited.store(got.is_ok(), Ordering::Relaxed);
            }
            PlayedGame {
                n,
                record: None,
                seconds: 0.0,
            }
        };
        let mut handed: Vec<(i32, Vec<i32>)> = Vec::new();
        four.install(|| {
            play_in_groups(
                1,
                11,
                4,
                play,
                || false,
                |_| Ok(()),
                |first, group| {
                    if first == 5 {
                        five_handed.send(()).unwrap();
                    }
                    handed.push((first, group.iter().map(|played| played.n).collect()));
                    Ok(())
                },
            )
        })
        .unwrap();
        assert!(
            second_waited.load(Ordering::Relaxed),
            "game 2 never saw the group from game 5 handed over"
        );
        let at = |first: i32| handed.iter().position(|(group, _)| *group == first).unwrap();
        assert!(at(5) < at(1), "the group from game 5 came before game 2's");
        handed.sort();
        assert_eq!(
            handed,
            vec![(1, vec![1, 2, 3, 4]), (5, vec![5, 6, 7, 8]), (9, vec![9, 10, 11])]
        );
    }

    /// No `.partial` file is left, and the files together hold the serial run's records.
    #[test]
    fn stats_out_every_writes_each_group_to_a_whole_file_of_its_own() {
        jackioh_cards::register_all();
        let options = DevRunOptions {
            series: "dev".to_string(),
            patch: "v0.9.9-test".to_string(),
            budget: Some(FEW),
            force: None,
            even: None,
            commit: None,
        };
        let (dir, _) = scratch(&[]);
        let four = rayon::ThreadPoolBuilder::new().num_threads(4).build().unwrap();
        four.install(|| {
            play_in_groups(
                1,
                5,
                2,
                dev_play(&options),
                || false,
                |_| Ok(()),
                |first, group| {
                    let records: Vec<GameRecord> =
                        group.into_iter().filter_map(|played| played.record).collect();
                    write_group(&dir, &options, first, &records).map(|_| ())
                },
            )
        })
        .unwrap();
        let mut names: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(
            names,
            [
                "dev-v0.9.9-test-1.jsonl",
                "dev-v0.9.9-test-3.jsonl",
                "dev-v0.9.9-test-5.jsonl"
            ]
        );
        let written: String = names
            .iter()
            .map(|name| std::fs::read_to_string(dir.join(name)).unwrap())
            .collect();
        let serial: Vec<String> = (1..=5)
            .filter_map(|n| dev_game_record(n, &options))
            .map(|record| jackioh_cards::versions::game_record_line(&record))
            .collect();
        assert!(!serial.is_empty(), "the serial run finished no game");
        assert_eq!(written.lines().collect::<Vec<_>>(), serial);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// R6019000: a finished game is listed before its group is handed over: stopped after game 6,
    /// games 5 and 6 are listed and in no group.
    #[test]
    fn r6019000_each_finished_game_is_listed_before_its_file_so_what_a_deadline_discards_is_counted() {
        let one = rayon::ThreadPoolBuilder::new().num_threads(1).build().unwrap();
        let play = |n: i32| PlayedGame {
            n,
            record: None,
            seconds: 0.0,
        };
        let listed = std::sync::Mutex::new(Vec::<i32>::new());
        let mut handed: Vec<i32> = Vec::new();
        let stopped = one.install(|| {
            play_in_groups(
                1,
                12,
                4,
                play,
                || false,
                |played| {
                    listed.lock().unwrap().push(played.n);
                    if played.n == 6 {
                        Err(anyhow!("the deadline"))
                    } else {
                        Ok(())
                    }
                },
                |_, group| {
                    assert!(
                        group
                            .iter()
                            .all(|played| listed.lock().unwrap().contains(&played.n)),
                        "a group was handed over before its games were listed"
                    );
                    handed.extend(group.iter().map(|played| played.n));
                    Ok(())
                },
            )
        });
        assert!(stopped.is_err());
        assert_eq!(handed, [1, 2, 3, 4]);
        assert_eq!(*listed.lock().unwrap(), [1, 2, 3, 4, 5, 6]);
        assert_eq!(played_line(&play(7)), "7 none\n");
        // The list goes with --out-every's files.
        assert_eq!(
            parse(&["--played", "list"]).unwrap_err().kind(),
            clap::error::ErrorKind::MissingRequiredArgument
        );
        let args = parse(&["--out", "dir", "--out-every", "50", "--played", "list"]).unwrap();
        assert_eq!(args.played, Some(PathBuf::from("list")));
    }

    /// R6019000: a game that left a record is listed as one.
    #[test]
    fn r6019000_a_game_that_left_a_record_is_listed_as_one() {
        jackioh_cards::register_all();
        let options = DevRunOptions {
            series: "dev".to_string(),
            patch: "v0.9.9-test".to_string(),
            budget: Some(FEW),
            force: None,
            even: None,
            commit: None,
        };
        let recorded = (1..=5)
            .map(|n| dev_play(&options)(n))
            .find(|played| played.record.is_some())
            .expect("no game of five left a record");
        assert_eq!(played_line(&recorded), format!("{} record\n", recorded.n));
    }

    /// R6019001: past the deadline a part starts no game that would begin a new file, plays out the
    /// files it began and ends, so every game it listed is in a file. On one thread the deadline passes
    /// as game 6 starts: games 7 and 8 finish the file from game 5, and game 9 never starts.
    #[test]
    fn r6019001_past_its_deadline_a_part_starts_no_new_file_and_plays_out_the_ones_it_began() {
        let one = rayon::ThreadPoolBuilder::new().num_threads(1).build().unwrap();
        let started = AtomicUsize::new(0);
        let play = |n: i32| {
            started.fetch_add(1, Ordering::SeqCst);
            PlayedGame {
                n,
                record: None,
                seconds: 0.0,
            }
        };
        let mut listed: Vec<i32> = Vec::new();
        let mut handed: Vec<Vec<i32>> = Vec::new();
        one.install(|| {
            play_in_groups(
                1,
                20,
                4,
                play,
                || started.load(Ordering::SeqCst) >= 6,
                |played| {
                    listed.push(played.n);
                    Ok(())
                },
                |_, group| {
                    handed.push(group.iter().map(|played| played.n).collect());
                    Ok(())
                },
            )
        })
        .unwrap();
        assert_eq!(handed, [vec![1, 2, 3, 4], vec![5, 6, 7, 8]]);
        assert_eq!(listed, [1, 2, 3, 4, 5, 6, 7, 8]);

        // A deadline already past starts nothing.
        let mut none: Vec<i32> = Vec::new();
        one.install(|| {
            play_in_groups(
                1,
                20,
                4,
                play,
                || true,
                |played| {
                    none.push(played.n);
                    Ok(())
                },
                |_, _| Ok(()),
            )
        })
        .unwrap();
        assert!(none.is_empty());

        // The deadline goes with --out-every's files.
        assert_eq!(
            parse(&["--stop-at", "5"]).unwrap_err().kind(),
            clap::error::ErrorKind::MissingRequiredArgument
        );
        let args = parse(&["--out", "dir", "--out-every", "50", "--stop-at", "1765700000"]).unwrap();
        assert_eq!(args.stop_at, Some(1_765_700_000));
    }

    /// R6019001: on four threads, every game started past the deadline belongs to a file begun before
    /// it, so each file handed over is whole and no listed game is left out of one.
    #[test]
    fn r6019001_on_four_threads_every_game_a_part_lists_is_in_a_whole_file() {
        let four = rayon::ThreadPoolBuilder::new().num_threads(4).build().unwrap();
        let started = AtomicUsize::new(0);
        let play = |n: i32| {
            started.fetch_add(1, Ordering::SeqCst);
            PlayedGame {
                n,
                record: None,
                seconds: 0.0,
            }
        };
        let mut listed: Vec<i32> = Vec::new();
        let mut handed: Vec<(i32, Vec<i32>)> = Vec::new();
        four.install(|| {
            play_in_groups(
                1,
                400,
                5,
                play,
                || started.load(Ordering::SeqCst) >= 7,
                |played| {
                    listed.push(played.n);
                    Ok(())
                },
                |first, group| {
                    handed.push((first, group.iter().map(|played| played.n).collect()));
                    Ok(())
                },
            )
        })
        .unwrap();
        handed.sort();
        for (first, group) in &handed {
            assert_eq!(
                *group,
                (*first..*first + 5).collect::<Vec<_>>(),
                "a file was not whole"
            );
        }
        let mut kept: Vec<i32> = handed.into_iter().flat_map(|(_, group)| group).collect();
        kept.sort_unstable();
        listed.sort_unstable();
        assert_eq!(kept, listed, "a listed game was left out of every file");
        assert!(listed.len() >= 10 && listed.len() < 400, "{} games", listed.len());
    }

    #[test]
    fn r9133000_even_needs_a_series_of_its_own_and_goes_with_no_forced_card() {
        assert!(parse(&["--series", "gather", "--even"]).unwrap().even);
        assert!(!parse(&["--series", "gather"]).unwrap().even);
        assert!(parse(&["--even"]).is_err());
        assert!(parse(&["--series", "gather", "--even", "--force", "core-090"]).is_err());
        jackioh_cards::register_all();
        assert_eq!(options_of(&["--series", "gather"]).unwrap().even, None);
        assert!(
            options_of(&["--series", "gather", "--even"])
                .unwrap()
                .even
                .is_some()
        );
    }

    #[test]
    fn r9133000_the_new_cards_are_the_newest_sets_and_those_a_micro_changed_since_the_days_patch() {
        // It reads the pool's order (R380).
        let _unshifted = jackioh_engine::testkit::hold_pool_shift(0);
        jackioh_cards::register_all();
        let history = jackioh_cards::patch_history_of(
            r#"[{"version": "a", "tier": "major", "plays": []},
                {"version": "a2", "tier": "micro", "plays": ["core-002"]},
                {"version": "b", "tier": "patch", "plays": ["core-002"]},
                {"version": "b2", "tier": "micro", "plays": ["core-001"]},
                {"version": "b3", "tier": "micro", "plays": ["core-003"]}]"#,
        )
        .unwrap();
        let old_set = |patch: &str| -> Vec<String> {
            new_cards(&history, patch)
                .into_iter()
                .filter(|id| jackioh_cards::CATALOG[id].set != newest_shipped_set())
                .collect()
        };
        assert_eq!(old_set("b3"), ["core-001", "core-003"]);
        assert_eq!(old_set("b2"), ["core-001"]);
        // The day's patch opens every card's window, so it leaves only the newest set's cards new.
        assert!(old_set("b").is_empty());
        assert!(old_set("a version no history holds").is_empty());
        let newest = new_cards(&history, "b");
        assert!(!newest.is_empty());
        let set = query(&CatalogQueryArgs::default())
            .into_iter()
            .filter(|def| def.set == newest_shipped_set());
        assert!(set.map(|def| &def.id).eq(newest.iter()));
    }

    #[test]
    fn r388_the_newest_patch_is_the_last_one_patches_json_lists() {
        let list = serde_json::json!([{ "version": "v0.1.0" }, { "version": "v0.2.0" }]);
        assert_eq!(newest_patch(&list).unwrap(), "v0.2.0");
        assert!(
            newest_patch(&serde_json::json!([]))
                .unwrap_err()
                .to_string()
                .contains("names no newest patch (R388)")
        );
        assert!(newest_patch(&serde_json::json!([{ "version": "" }])).is_err());
        assert!(newest_patch(&serde_json::json!({})).is_err());
        // The checkout's own history names one, the version the cards crate compiled in.
        let text = std::fs::read_to_string(PATCHES_PATH).unwrap();
        assert_eq!(
            newest_patch(&serde_json::from_str(&text).unwrap()).unwrap(),
            jackioh_cards::catalog_version()
        );
    }
}
