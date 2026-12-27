//! Admin script: card win rates off the game records (SPEC §9.11, R377, R378).
//!
//! ```text
//! jackioh-server stats-cards [--source=live|dev|all] [--mode=bo1|bo3|random]
//!   [--patch=<version>] [--pilot=human|ai|unified] [--card=<id>] [--json] [--swing]
//! jackioh-server stats-cards --versions [--mode=bo1|bo3|random] [--pilot=human|ai|unified]
//!   [--card=<id>] [--past-lines] [--json]
//! ```
//!
//! Reads the totals every record is folded into as it is written (R1044000, migration 0041) through the
//! store (DATABASE_URL; R8150003: the development games from the site's statistics files when
//! `DEV_TOTALS_URL` names them), keeps the ones the filter names, and prints every card's four breakdowns with the
//! games behind them. With nothing named it reads every counted seat of live games of every mode and patch
//! (R807000's merged display); a development run's records need `--source=dev` or `--source=all` (R378).
//! Forced runs never reach the table (R1284000).
//!
//! R1367000: `--window[=<version>]` prints every card over its own window, as `GET /api/stats/cards`
//! reads it and as a match's win-rate snapshot is taken (R3049000). Only the totals hold every game a
//! window spans (R1044001 purges a record's detail after `GAME_RECORD_RAW_RETENTION_DAYS`).
//!
//! R4552001: `--swing` prints every card's play term, Board swing, Swing, raw RMS and Decisiveness.
//!
//! R4675001: `--versions` prints every deck card's play versions (R4675000) with their figures, the table
//! `GET /api/stats/versions` sends.
//!
//! R9533000: `--past-lines` cuts them, and the tokens' beside them, to the two major lines before the newest,
//! read against that span's own field: what `cargo jackioh winrates --top` ranks.
//!
//! R5368000: a rolled-up version keeps its whole tallies only folded into its play version, which
//! `--versions` reads as the route does; every other read has its breakdowns alone: no swing figures
//! (`--swing`) and no choices.
//!
//! The arithmetic is `card_stats_of` in `jackioh_engine::wire::stats`, as in the AI's development run.
//!
//! R4672003: with `--card`, the card's variants and outputs tables follow its other tables, and `--json`
//! carries them as the report's `choices`.

use anyhow::bail;
use serde::Serialize;

use jackioh_cards::top_win_rates::TOP_WIN_RATE_LINES;
use jackioh_engine::wire::{
    CardStatsFilter, CardStatsReport, DEFAULT_CARD_STATS_FILTER, GAME_MODES, GameMode, ModeFilter,
    PILOT_FILTERS, PilotFilter, PlayVersion, PlayVersionQuery, PlayVersionTable, SOURCE_FILTERS,
    SourceFilter, StatsTotals, SwingTally, WindowQuery, WindowRequest, WindowedReport, card_stats_of,
    format_card_choices, format_card_stats, format_play_versions, format_swing, past_line_versions,
    play_version_figures, swing_baseline, swing_report, swing_rows_of, windowed_card_stats,
};

use crate::api::stats::snapshot_filing;
use crate::cli::{connect_one, database_url};
use crate::db::stats_files::TotalsSource;
use crate::db::store::{CardRows, StatsTotalsQuery, StoreError};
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
                             --pilot and --card; not with --source, --patch or --window.
  --past-lines               R9533000: with --versions, the play versions of the two major lines before
                             the newest alone, cut to them, every token's too.";

#[derive(Clone, Debug, PartialEq)]
pub struct CardStatsOptions {
    pub filter: CardStatsFilter,
    pub card: Option<String>,
    pub json: bool,
    pub window: Option<String>,
    pub swing: bool,
    pub versions: bool,
    pub past_lines: bool,
}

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

/// The name and value of a `--name=value` argument, or `None` when it is not of that form.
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
    let mut past_lines = false;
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
        if arg == "--past-lines" {
            past_lines = true;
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
    if past_lines && !versions {
        bail!("--past-lines cuts the play versions; add --versions.\n\n{USAGE}");
    }
    filter.pilot = pilot.unwrap_or(PilotFilter::Unified);
    Ok(CardStatsOptions {
        filter,
        card,
        json,
        window,
        swing,
        versions,
        past_lines,
    })
}

/// R1367000: every card over its own window at `at`, off every patch's totals, as `GET /api/stats/cards`
/// reads them (`windowed_card_stats`), the live seats `options`' pilot names.
pub async fn card_stats_window(
    totals: impl Into<TotalsSource>,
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
    let totals = totals.into().load(&query).await?;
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
        report.created.retain(|card| &card.stats.card == only);
    }
    Ok(report)
}

/// R4675001: every deck card's play versions' figures off every patch's totals, as `GET /api/stats/versions`
/// reads them (`play_version_figures`), for the pilot and mode `options` names. SPEC §11 R5368000: the
/// totals are filed as the route files them (`snapshot_filing`), so a rolled-up version is read whole.
pub async fn card_stats_versions(
    totals: impl Into<TotalsSource>,
    options: &CardStatsOptions,
) -> Result<PlayVersionTable, StoreError> {
    let read = |cards| StatsTotalsQuery {
        source: SourceFilter::All,
        mode: None,
        patch: None,
        drills: false,
        cards,
    };
    let history = jackioh_cards::patch_history();
    let (versions, tokens) = if options.past_lines {
        let cut = |every: Vec<PlayVersion>| past_line_versions(&every, &history, TOP_WIN_RATE_LINES);
        (
            cut(jackioh_cards::deck_play_versions()),
            cut(jackioh_cards::token_play_versions()),
        )
    } else {
        (jackioh_cards::deck_play_versions(), Vec::new())
    };
    let every: Vec<PlayVersion> = versions.iter().chain(&tokens).cloned().collect();
    let source = totals.into();
    let records = source.load(&read(CardRows::None)).await?;
    let filing = snapshot_filing(&history, &records, &every, jackioh_cards::catalog_version());
    let totals = source.load(&read(CardRows::Filed(filing))).await?;
    let mut table = play_version_figures(
        &totals,
        &PlayVersionQuery {
            versions: &versions,
            tokens: &tokens,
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

async fn load_totals(
    totals: impl Into<TotalsSource>,
    options: &CardStatsOptions,
) -> Result<StatsTotals, StoreError> {
    let query = StatsTotalsQuery {
        source: options.filter.source,
        mode: options.filter.mode,
        patch: options.filter.patch.clone(),
        drills: false,
        cards: CardRows::All,
    };
    totals.into().load(&query).await
}

fn report_of(totals: &StatsTotals, options: &CardStatsOptions) -> CardStatsReport {
    let mut report = card_stats_of(totals, &options.filter);
    if let Some(only) = &options.card {
        report.cards.retain(|stats| &stats.card == only);
        report.created.retain(|stats| &stats.card == only);
        report.choices.retain(|row| &row.card == only);
    }
    report
}

/// R377: the report the options ask for, off the totals the store holds (R1044000). R2089000: the Created
/// table is filtered as the deck's is.
pub async fn card_stats_report(
    totals: impl Into<TotalsSource>,
    options: &CardStatsOptions,
) -> Result<CardStatsReport, StoreError> {
    Ok(report_of(&load_totals(totals, options).await?, options))
}

/// R4552001: `--swing`'s text, every card's figures read off the whole report, then the named card's alone.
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
    format!("{table}\n\n{}", format_card_choices(report, card, name_of))
}

pub async fn run(args: Vec<String>) -> anyhow::Result<()> {
    let options = parse_card_stats_args(&args)?;
    let connection_string = database_url()?;

    let catalog = &*jackioh_cards::CATALOG;
    let db = connect_one(&connection_string).await?;
    // R8150003: the development games from the site's files when `DEV_TOTALS_URL` names them.
    let totals = TotalsSource::with_env(db.clone());
    if let Some(at) = &options.window {
        let outcome = card_stats_window(totals, &options, at).await;
        db.close().await;
        println!("{}", serde_json::to_string_pretty(&outcome?)?);
        return Ok(());
    }
    if options.versions {
        let outcome = card_stats_versions(totals, &options).await;
        db.close().await;
        let table = outcome?;
        if options.json {
            println!("{}", serde_json::to_string_pretty(&table)?);
        } else {
            println!("{}", format_play_versions(&table));
        }
        return Ok(());
    }
    let outcome = load_totals(totals, &options).await;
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
