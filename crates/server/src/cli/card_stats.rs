//! Admin script: card win rates off the game records (SPEC §9.11, R377, R378).
//!
//! ```text
//! jackioh-server stats-cards [--source=live|dev|all] [--mode=bo1|bo3|random]
//!   [--patch=<version>] [--pilot=human|ai|unified] [--card=<id>] [--json] [--swing]
//! jackioh-server stats-cards --versions [--mode=bo1|bo3|random] [--pilot=human|ai|unified]
//!   [--card=<id>] [--json]
//! ```
//!
//! Reads the totals every record is folded into as it is written (R1044000, migration 0041) through the
//! store (DATABASE_URL), keeps the ones the filter names, and prints every card's four breakdowns, each with
//! the games behind it. With nothing named it reads every counted seat of live games of every mode and patch
//! (R807000's merged display): a development run's records are read only with `--source=dev` or
//! `--source=all` (R378). Forced runs never reach the table, as `stats-import` refuses their records whole
//! (R1284000).
//!
//! R1367000: `--window[=<version>]` prints every card over its own window, as `GET /api/stats/cards`
//! reads it and as a match's win-rate snapshot is taken (R3049000). Only the totals hold every game a window spans (R1044001 purges a record's detail after
//! `GAME_RECORD_RAW_RETENTION_DAYS`, so a `stats-export` file undercounts it).
//!
//! R4552001: `--swing` prints every card's play term, Board swing, Swing, raw RMS and Decisiveness after
//! the table (`swing_report`), the figures `GET /api/stats/cards` keeps to itself but for Decisiveness.
//!
//! R4675001: `--versions` prints every deck card's play versions (R4675000) with their figures, the table
//! `GET /api/stats/versions` sends, and with `--json` that table as JSON.
//!
//! R5368000: a version rolled up keeps its whole tallies only folded into its play version, which
//! `--versions` reads as the route does. Every other read here keeps each total under its own patch, so a
//! rolled version's rows there are its breakdowns alone: no swing figures (`--swing`) and no choices.
//!
//! The arithmetic is `card_stats_of` in `jackioh_engine::wire::stats`, which the AI's development run prints
//! its own games with too, so a pre-release run and the live games after it compare figure for figure: run
//! both with the same `--patch`.
//!
//! R4672003: with `--card`, the card's variants table and its outputs table follow its other tables
//! (`format_card_choices`), and `--json` carries them as the report's `choices`.

use anyhow::bail;
use serde::Serialize;

use jackioh_engine::wire::{
    CardStatsFilter, CardStatsReport, DEFAULT_CARD_STATS_FILTER, GAME_MODES, GameMode, ModeFilter,
    PILOT_FILTERS, PilotFilter, PlayVersionQuery, PlayVersionTable, SOURCE_FILTERS, SourceFilter,
    StatsTotals, SwingTally, WindowQuery, WindowRequest, WindowedReport, card_stats_of, format_card_choices,
    format_card_stats, format_play_versions, format_swing, play_version_figures, swing_baseline,
    swing_report, swing_rows_of, windowed_card_stats,
};

use crate::api::stats::snapshot_filing;
use crate::cli::{connect_one, database_url};
use crate::db::store::{CardRows, Db, StatsTotalsQuery, StoreError};
use crate::env::quoted;

const USAGE: &str = "Usage: jackioh-server stats-cards [options]

  --source=live|dev|all      Live games (the default), an AI development run's, or both.
  --mode=bo1|bo3|random      One match type. Default: every mode.
  --patch=<version>          One patch, as patches.json names it. Default: every patch.
  --pilot=human|ai|unified   The seats counted. Default: unified, every counted seat;
                             human reads the people's sides only, ai the bots'.
  --card=<id>                One card's row only, then its variants and its outputs.
  --json                     The report as JSON.
  --swing                    R4552001: each card's play term, Board swing, Swing, raw RMS and
                             Decisiveness after the table. Not with --json or --window.
  --window[=<version>]       R1367000: every card over its own window at the version (default the
                             newest shipped), as GET /api/stats/cards reads it and a match's
                             win-rate snapshot is taken (R3049000), printed as JSON. Not with
                             --source, --mode or --patch.
  --versions                 R4675001: every play version of every deck card with its figures, as
                             GET /api/stats/versions sends them; with --json, as JSON. Takes --mode,
                             --pilot and --card; not with --source, --patch or --window.";

#[derive(Clone, Debug, PartialEq)]
pub struct CardStatsOptions {
    pub filter: CardStatsFilter,
    /// One card's row, or `None` for every card.
    pub card: Option<String>,
    pub json: bool,
    /// R1367000: the version to read every card's window at, instead of the filter's report.
    pub window: Option<String>,
    /// R4552001: the Swing and Decisiveness figures after the table.
    pub swing: bool,
    /// R4675001: every play version's figures, instead of the filter's report.
    pub versions: bool,
}

/// The literal a string-union value serializes as (`"live"`, `"bo1"`, …): what the flag's value is
/// compared with and what the refusal lists.
pub(crate) fn literal<T: Serialize>(value: &T) -> String {
    match serde_json::to_value(value) {
        Ok(serde_json::Value::String(text)) => text,
        _ => String::new(),
    }
}

pub(crate) fn one_of<T: Copy + Serialize>(
    name: &str,
    raw: &str,
    allowed: &[T],
    usage: &str,
) -> anyhow::Result<T> {
    if let Some(found) = allowed.iter().find(|value| literal(*value) == raw) {
        return Ok(*found);
    }
    let names: Vec<String> = allowed.iter().map(literal).collect();
    bail!(
        "--{name} must be one of {} (got {}).\n\n{usage}",
        names.join(", "),
        quoted(raw)
    )
}

/// `/^--(?<name>[a-z]+)=(?<value>.+)$/u`: the name, then the value, or `None` when the argument
/// is not of that form. `.` matches anything but a line terminator, so a value holding one does not
/// match either.
pub(crate) fn flag(arg: &str) -> Option<(&str, &str)> {
    let rest = arg.strip_prefix("--")?;
    let (name, value) = rest.split_once('=')?;
    if name.is_empty() || !name.bytes().all(|byte| byte.is_ascii_lowercase()) {
        return None;
    }
    if value.is_empty()
        || value
            .chars()
            .any(|ch| matches!(ch, '\n' | '\r' | '\u{2028}' | '\u{2029}'))
    {
        return None;
    }
    Some((name, value))
}

pub fn parse_card_stats_args(argv: &[String]) -> anyhow::Result<CardStatsOptions> {
    let mut filter: CardStatsFilter = DEFAULT_CARD_STATS_FILTER.clone();
    let mut card: Option<String> = None;
    let mut json = false;
    let mut swing = false;
    let mut pilot: Option<PilotFilter> = None;
    let mut window: Option<String> = None;
    let mut versions = false;
    let mut filtered = false;
    let mut sourced = false;

    for arg in argv {
        if arg == "--json" {
            json = true;
            continue;
        }
        if arg == "--swing" {
            swing = true;
            continue;
        }
        if arg == "--versions" {
            versions = true;
            continue;
        }
        if arg == "--window" {
            window = Some(jackioh_cards::catalog_version().to_owned());
            continue;
        }
        let Some((name, raw)) = flag(arg) else {
            bail!("Unrecognized argument {}.\n\n{USAGE}", quoted(arg));
        };
        match name {
            "source" => {
                filter.source = one_of::<SourceFilter>(name, raw, SOURCE_FILTERS, USAGE)?;
                filtered = true;
                sourced = true;
            }
            "mode" => {
                filter.mode = Some(one_of::<GameMode>(name, raw, GAME_MODES, USAGE)?);
                filtered = true;
            }
            "patch" => {
                filter.patch = Some(raw.to_owned());
                filtered = true;
                sourced = true;
            }
            "window" => window = Some(raw.to_owned()),
            "pilot" => pilot = Some(one_of::<PilotFilter>(name, raw, PILOT_FILTERS, USAGE)?),
            "card" => card = Some(raw.to_owned()),
            _ => bail!("Unrecognized option --{name}.\n\n{USAGE}"),
        }
    }

    if swing && (json || window.is_some()) {
        bail!("--swing prints a table; drop --json and --window.\n\n{USAGE}");
    }
    if window.is_some() && filtered {
        bail!(
            "--window reads every source, mode and patch its windows hold; drop --source, --mode and --patch.\n\n{USAGE}"
        );
    }
    if versions && (sourced || window.is_some()) {
        bail!(
            "--versions reads every patch each play version spans, live games or else live and development together; drop --source, --patch and --window.\n\n{USAGE}"
        );
    }
    // R807000: every counted seat merged unless the query names a side.
    filter.pilot = pilot.unwrap_or(PilotFilter::Unified);
    Ok(CardStatsOptions {
        filter,
        card,
        json,
        window,
        swing,
        versions,
    })
}

/// R1367000: every card over its own window at `at`, off every patch's totals, as
/// `GET /api/stats/cards` reads them (`windowed_card_stats`, the shipped history compiled in), the
/// live seats `options`' pilot names.
pub async fn card_stats_window(
    db: &Db,
    options: &CardStatsOptions,
    at: &str,
) -> Result<WindowedReport, StoreError> {
    let query = StatsTotalsQuery {
        source: SourceFilter::All,
        mode: None,
        patch: None,
        drills: false,
        cards: CardRows::All,
    };
    let mut tx = db.begin(None).await?;
    let totals = tx.stats_totals_load(&query).await?;
    tx.commit().await?;
    let history = jackioh_cards::patch_history();
    let mut report = windowed_card_stats(
        &totals,
        &WindowQuery {
            history: &history,
            at,
            live_pilot: options.filter.pilot,
            mode: ModeFilter::All,
            request: WindowRequest::Gated,
        },
    );
    if let Some(only) = &options.card {
        report.cards.retain(|card| &card.stats.card == only);
        // R2089000: the Created table is filtered as the deck's is.
        report.created.retain(|card| &card.stats.card == only);
    }
    Ok(report)
}

/// R4675001: every deck card's play versions' figures off every patch's totals, as
/// `GET /api/stats/versions` reads them (`play_version_figures`, the play versions compiled in), the
/// live seats `options`' pilot names and the mode it names, or every mode; `--card` keeps that card's.
/// SPEC §11 R5368000: the totals filed as the route files them (`snapshot_filing`), so a version rolled
/// up is read whole from `card_rollups`, its swing tallies (Decisiveness) among them.
pub async fn card_stats_versions(
    db: &Db,
    options: &CardStatsOptions,
) -> Result<PlayVersionTable, StoreError> {
    let read = |cards| StatsTotalsQuery {
        source: SourceFilter::All,
        mode: None,
        patch: None,
        drills: false,
        cards,
    };
    let versions = jackioh_cards::deck_play_versions();
    let history = jackioh_cards::patch_history();
    let mut tx = db.begin(None).await?;
    let records = tx.stats_totals_load(&read(CardRows::None)).await?;
    let filing = snapshot_filing(&history, &records, &versions, jackioh_cards::catalog_version());
    let totals = tx.stats_totals_load(&read(CardRows::Filed(filing))).await?;
    tx.commit().await?;
    let mut table = play_version_figures(
        &totals,
        &PlayVersionQuery {
            versions: &versions,
            history: &history,
            live_pilot: options.filter.pilot,
            mode: options.filter.mode.map_or(ModeFilter::All, ModeFilter::Only),
            min_sample: crate::config::CARD_STATS_MIN_SAMPLE,
        },
    );
    if let Some(only) = &options.card {
        table.versions.retain(|row| &row.card == only);
    }
    Ok(table)
}

/// The totals the options' filter reads (R1044000), the records folded as they were written.
async fn load_totals(db: &Db, options: &CardStatsOptions) -> Result<StatsTotals, StoreError> {
    let query = StatsTotalsQuery {
        source: options.filter.source,
        mode: options.filter.mode,
        patch: options.filter.patch.clone(),
        drills: false,
        cards: CardRows::All,
    };
    let mut tx = db.begin(None).await?;
    let totals = tx.stats_totals_load(&query).await?;
    tx.commit().await?;
    Ok(totals)
}

/// R377: the report the options ask for, off the totals the store holds.
fn report_of(totals: &StatsTotals, options: &CardStatsOptions) -> CardStatsReport {
    let mut report = card_stats_of(totals, &options.filter);
    if let Some(only) = &options.card {
        report.cards.retain(|stats| &stats.card == only);
        // R2089000: the Created table is filtered as the deck's is, and R4672003's choices.
        report.created.retain(|stats| &stats.card == only);
        report.choices.retain(|row| &row.card == only);
    }
    report
}

/// R377: the report the options ask for, off the totals the store holds (R1044000), the records
/// folded as they were written.
pub async fn card_stats_report(db: &Db, options: &CardStatsOptions) -> Result<CardStatsReport, StoreError> {
    Ok(report_of(&load_totals(db, options).await?, options))
}

/// R4552001: `--swing`'s text, every card's figures read off the whole report (each field holds every
/// card, whichever one `--card` names), then the named card's alone.
pub fn swing_text(
    totals: &StatsTotals,
    options: &CardStatsOptions,
    name_of: &dyn Fn(&str) -> Option<String>,
) -> String {
    let every = card_stats_of(totals, &options.filter);
    let empty = SwingTally::default();
    let mut swing = swing_report(
        every
            .cards
            .iter()
            .map(|stats| (stats.card.as_str(), stats.swing.or(&empty))),
        every
            .created
            .iter()
            .map(|stats| (stats.card.as_str(), &stats.swing)),
        &swing_baseline(&swing_rows_of(totals, &options.filter)),
    );
    if let Some(only) = &options.card {
        swing.cards.retain(|card, _| card == only);
        swing.created.retain(|card, _| card == only);
    }
    format_swing(&swing, name_of)
}

pub fn render_card_stats(
    report: &CardStatsReport,
    options: &CardStatsOptions,
    name_of: &dyn Fn(&str) -> Option<String>,
) -> String {
    if options.json {
        return serde_json::to_string_pretty(report).unwrap_or_default();
    }
    let mut table = format_card_stats(report, name_of);
    let Some(card) = &options.card else {
        return table;
    };
    if report.cards.is_empty() && report.created.is_empty() {
        table.push_str(&format!("\nNo deck the filter counts held {card}."));
    }
    // R4672003: the card's variants and outputs, after its other tables.
    format!("{table}\n\n{}", format_card_choices(report, card, name_of))
}

pub async fn run(args: Vec<String>) -> anyhow::Result<()> {
    let options = parse_card_stats_args(&args)?;
    let connection_string = database_url()?;

    let catalog = &*jackioh_cards::CATALOG;
    let db = connect_one(&connection_string).await?;
    if let Some(at) = &options.window {
        let outcome = card_stats_window(&db, &options, at).await;
        db.close().await;
        println!("{}", serde_json::to_string_pretty(&outcome?)?);
        return Ok(());
    }
    if options.versions {
        let outcome = card_stats_versions(&db, &options).await;
        db.close().await;
        let table = outcome?;
        if options.json {
            println!("{}", serde_json::to_string_pretty(&table)?);
        } else {
            println!("{}", format_play_versions(&table));
        }
        return Ok(());
    }
    let outcome = load_totals(&db, &options).await;
    db.close().await;
    let totals = outcome?;
    let report = report_of(&totals, &options);
    let name_of = |card: &str| catalog.get(card).map(|def| def.name.clone());
    println!("{}", render_card_stats(&report, &options, &name_of));
    if options.swing {
        println!("\n{}", swing_text(&totals, &options, &name_of));
    }
    Ok(())
}
