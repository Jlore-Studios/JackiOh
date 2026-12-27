//! `cargo jackioh winrates --refresh <report.json>` (R3882000): the win rates of record, refreshed from
//! production's windowed card figures once per patch, so the tier pools (R3538001) and KPIs (R3538007) read
//! this patch's figures.
//!
//! Its input is the report `jackioh-server stats-cards --window --json` prints off production's totals
//! (R1367000, R3049000). A refresh is due when the report is at the newest shipped version, no pending
//! fragment carries win rates of record, no version of the report's patch window (the X a major or a patch
//! opens, R1365000) shipped any, and at least one card has `WIN_RATE_RECORD_MIN_GAMES` games. It then
//! writes a pending fragment carrying the table (`records`: each card's in-deck wins and games over its own
//! window, rows under that floor left out, R3538000), and claims through `plays` every card whose script
//! reads the record. It claims no catalog card, so `patches ship` names it a micro, which stays inside the
//! X; it is not due again until a major or a patch opens the next. When not due it says why and writes
//! nothing.
//!
//! `cargo jackioh winrates --top <versions.json>` (R9533000): the ten cards Stinkyscape #109 xxFreshJack casts
//! from, off `jackioh-server stats-cards --versions --past-lines --json`. Due once a major, when no table of
//! `crates/cards/top_win_rates.json` reads the two major lines before the newest and the report holds exactly
//! those; it adds the table and a pending fragment that claims xxFreshJack.
//!
//! `.github/workflows/winrates-refresh.yml` runs both daily and opens the pull request. M #50 CN Tech
//! and M+ #2 NA Tech still read each game's snapshot, never this table.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, bail};
use jackioh_cards::FRAGMENT_KEY;
use jackioh_cards::top_win_rates::{TOP_WIN_RATE_CARDS, TOP_WIN_RATE_LINES, TopCard, TopTable};
use jackioh_engine::catalog::RULE_MADE_DEF_IDS;
use jackioh_engine::config::WIN_RATE_RECORD_MIN_GAMES;
use jackioh_engine::win_rates::win_rates_from_report;
use jackioh_engine::wire::stats::PatchTier;
use jackioh_engine::wire::stats::WindowedReport;

use crate::card_lists;
use crate::patches::patches_io::{
    PendingFragment, PlayerNote, fragment_name, fragment_stem, read_fragments, read_patches, records_path,
    write_json,
};
use crate::patches::{patch_paths, read_catalog, repo_root};

fn title(at: &str) -> String {
    format!("Patch: the tier cards and KPIs read the win rates at {at}")
}

/// Refresh the win rates of record when a refresh is due (R3882000).
#[derive(clap::Args)]
pub struct Args {
    /// The windowed card report `jackioh-server stats-cards --window --json` printed.
    #[arg(long, value_name = "REPORT", required_unless_present = "top")]
    pub refresh: Option<PathBuf>,
    /// The play versions `jackioh-server stats-cards --versions --past-lines --json` printed.
    #[arg(long, value_name = "VERSIONS", conflicts_with = "refresh")]
    pub top: Option<PathBuf>,
}

#[derive(Debug, PartialEq)]
pub enum Refresh {
    Written {
        fragment: String,
        rows: usize,
        plays: Vec<String>,
    },
    NotDue(String),
}

pub fn run(args: Args) -> Result<()> {
    if let Some(path) = &args.top {
        let text = fs::read_to_string(path).with_context(|| format!("{} cannot be read", path.display()))?;
        let rows: VersionRows = serde_json::from_str(&text)
            .with_context(|| format!("{} is not a table of play versions", path.display()))?;
        match top(&repo_root(), &rows.versions)? {
            Top::Written { fragment, table } => {
                println!(
                    "Due: pending/{fragment} and top_win_rates.json hold {}:",
                    table.lines.join(" and ")
                );
                for card in &table.cards {
                    println!("  {} at {}: {:.1}%", card.card, card.at, card.rate * 100.0);
                }
            }
            Top::NotDue(why) => println!("Not due: {why}"),
        }
        return Ok(());
    }
    let Some(path) = &args.refresh else {
        bail!("--refresh or --top names a report");
    };
    let text = fs::read_to_string(path).with_context(|| format!("{} cannot be read", path.display()))?;
    let report: WindowedReport = serde_json::from_str(&text)
        .with_context(|| format!("{} is not a windowed card report", path.display()))?;
    match refresh(&repo_root(), &report)? {
        Refresh::Written {
            fragment,
            rows,
            plays,
        } => println!(
            "Due: pending/{fragment} carries {rows} cards' win rates of record at {} and claims {}.",
            report.at,
            plays.join(", ")
        ),
        Refresh::NotDue(why) => println!("Not due: {why}"),
    }
    Ok(())
}

pub fn refresh(repo_root: &Path, report: &WindowedReport) -> Result<Refresh> {
    let paths = patch_paths(repo_root);
    let patches = read_patches(&paths.patches_json)?;
    let Some(newest) = patches.last() else {
        bail!("patches.json holds no shipped patch");
    };
    if report.at != newest.version {
        return Ok(Refresh::NotDue(format!(
            "the report is at {}, but the newest shipped version is {}",
            report.at, newest.version
        )));
    }
    if let Some(held) = read_fragments(&paths.pending_dir)?
        .into_iter()
        .find(|held| held.fragment.records.is_some())
    {
        return Ok(Refresh::NotDue(format!(
            "pending/{} already carries win rates of record",
            held.name
        )));
    }
    for version in &report.patch.versions {
        if records_path(version, &paths.dir)?.exists() {
            return Ok(Refresh::NotDue(format!(
                "{version} shipped win rates of record, and the patch window {} holds it",
                report.patch.versions.join(", ")
            )));
        }
    }
    let mut table = win_rates_from_report(report);
    table.cards.retain(|row| row.games >= WIN_RATE_RECORD_MIN_GAMES);
    if table.cards.is_empty() {
        return Ok(Refresh::NotDue(format!(
            "no card has {WIN_RATE_RECORD_MIN_GAMES} games in its window"
        )));
    }

    let catalog = read_catalog(&paths.catalog)?;
    let readers = card_lists::working(repo_root, &catalog)?.record_readers;
    let plays: Vec<String> = catalog
        .keys()
        .filter(|id| readers.contains(*id))
        .cloned()
        .collect();
    let names: Vec<String> = plays
        .iter()
        .map(|id| {
            catalog[id]
                .get("name")
                .and_then(|name| name.as_str())
                .unwrap_or(id)
                .to_string()
        })
        .collect();
    let rows = table.cards.len();
    let title = title(&report.at);
    let name = fragment_name(&title);
    let fragment = PendingFragment {
        version: None,
        title,
        sources: format!(
            "winrates-refresh.yml: production's windowed card figures at {} (R3882000)",
            report.at
        ),
        notes: format!(
            "The win rates of record refresh from the card statistics at {}: {rows} cards with at least {WIN_RATE_RECORD_MIN_GAMES} games over their own windows ({} figures). The tier pools and KPIs read them from this version on (R3538000, R3538001); earlier versions keep theirs, and CN Tech and NA Tech still read each game's snapshot (R3049000).",
            report.at,
            table.source.as_str()
        ),
        player: PlayerNote {
            title: "Win rates refreshed".to_string(),
            changes: vec![format!(
                "{} now read the win rates of this patch's games.",
                listed(&names)
            )],
            ..PlayerNote::default()
        },
        plays: plays.clone(),
        records: Some(table),
        ..PendingFragment::default()
    };
    fs::create_dir_all(&paths.pending_dir)
        .with_context(|| format!("{} cannot be created", paths.pending_dir.display()))?;
    write_json(&paths.pending_dir.join(&name), &fragment)?;
    Ok(Refresh::Written {
        fragment: name,
        rows,
        plays,
    })
}

/// What `--top` reads of a `PlayVersionTable`.
#[derive(serde::Deserialize)]
struct VersionRows {
    versions: Vec<VersionRow>,
}

#[derive(serde::Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct VersionRow {
    pub card: String,
    pub first: String,
    pub last: String,
    pub adjusted_win_rate: Option<f64>,
    pub has_enough_games: bool,
}

#[derive(Debug, PartialEq)]
pub enum Top {
    Written { fragment: String, table: TopTable },
    NotDue(String),
}

/// The card `--top` ranks for.
const TOP_READER: &str = "stinkyscape-109";

/// The table's path, from the repository's root.
const TOP_FILE: &str = "crates/cards/top_win_rates.json";

/// A table's rates are kept to four decimals, so every build reads back the ones it wrote.
const TOP_RATE_PARTS: f64 = 10_000.0;

/// R9533000: the last two major lines' ten, when the newest major has no table of them.
pub fn top(repo_root: &Path, rows: &[VersionRow]) -> Result<Top> {
    let paths = patch_paths(repo_root);
    let history = jackioh_cards::patch_history_of(&fs::read_to_string(&paths.patches_json)?)?;
    let majors: Vec<usize> = (0..history.len())
        .filter(|&at| history[at].tier == PatchTier::Major)
        .collect();
    let Some(read) = majors
        .len()
        .checked_sub(TOP_WIN_RATE_LINES + 1)
        .map(|from| &majors[from..])
    else {
        return Ok(Top::NotDue(format!(
            "fewer than {TOP_WIN_RATE_LINES} major lines came before the newest"
        )));
    };
    let place = |version: &str| history.iter().position(|step| step.version == version);
    let line_name = |at: usize| history[at].version.trim_end_matches(".0").to_string();
    let lines: Vec<String> = read[..TOP_WIN_RATE_LINES]
        .iter()
        .map(|&at| line_name(at))
        .collect();
    let file = repo_root.join(TOP_FILE);
    let mut tables: Vec<TopTable> = serde_json::from_str(&fs::read_to_string(&file)?)?;
    if tables.iter().any(|table| table.lines == lines) {
        return Ok(Top::NotDue(format!(
            "top_win_rates.json has the table of {}",
            lines.join(" and ")
        )));
    }
    // Production can run a build from before the newest major, whose last two lines are older ones.
    let span = read[0]..read[TOP_WIN_RATE_LINES];
    let inside = |version: &str| place(version).is_some_and(|at| span.contains(&at));
    let reaches_newest_line = rows
        .iter()
        .any(|row| place(&row.last).is_some_and(|at| at >= read[TOP_WIN_RATE_LINES - 1]));
    if !reaches_newest_line || !rows.iter().all(|row| inside(&row.first) && inside(&row.last)) {
        return Ok(Top::NotDue(format!(
            "the report does not hold {} alone",
            lines.join(" and ")
        )));
    }

    let catalog = read_catalog(&paths.catalog)?;
    let mut ranked: Vec<TopCard> = rows
        .iter()
        .filter(|row| row.has_enough_games && row.card != TOP_READER && catalog.contains_key(&row.card))
        .filter(|row| !RULE_MADE_DEF_IDS.contains(&row.card.as_str()))
        .filter_map(|row| {
            row.adjusted_win_rate.map(|rate| TopCard {
                card: row.card.clone(),
                at: row.last.clone(),
                rate: (rate * TOP_RATE_PARTS).round() / TOP_RATE_PARTS,
            })
        })
        .collect();
    ranked.sort_by(|a, b| b.rate.total_cmp(&a.rate).then_with(|| a.card.cmp(&b.card)));
    let mut cards: Vec<TopCard> = Vec::new();
    for top in ranked {
        if cards.len() < TOP_WIN_RATE_CARDS && cards.iter().all(|held| held.card != top.card) {
            cards.push(top);
        }
    }
    if cards.len() < TOP_WIN_RATE_CARDS {
        return Ok(Top::NotDue(format!(
            "only {} cards have enough games",
            cards.len()
        )));
    }

    let title = format!(
        "Patch: xxFreshJack casts from the top win rates of {}",
        lines.join(" and ")
    );
    let name = fragment_name(&title);
    let table = TopTable {
        since: format!("{FRAGMENT_KEY}{}", fragment_stem(&name)),
        lines,
        cards,
    };
    let fragment = PendingFragment {
        title,
        sources: "winrates-refresh.yml: production's play versions (R9533000)".to_string(),
        notes: format!(
            "xxFreshJack's ten are the highest adjusted win rates of {} from this version on (R9533000); a game before it keeps its own ten (R9533001).",
            table.lines.join(" and ")
        ),
        player: PlayerNote {
            title: "xxFreshJack's new ten".to_string(),
            changes: vec![format!(
                "xxFreshJack now casts one of the 10 cards, tokens included, with the highest win rates in {}.",
                table.lines.join(" and ")
            )],
            ..PlayerNote::default()
        },
        plays: vec![TOP_READER.to_string()],
        ..PendingFragment::default()
    };
    tables.push(table.clone());
    write_json(&file, &tables)?;
    fs::create_dir_all(&paths.pending_dir)
        .with_context(|| format!("{} cannot be created", paths.pending_dir.display()))?;
    write_json(&paths.pending_dir.join(&name), &fragment)?;
    Ok(Top::Written {
        fragment: name,
        table,
    })
}

fn listed(names: &[String]) -> String {
    match names {
        [] => "No card".to_string(),
        [only] => only.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::patches::patches_io::{CheckFragmentsArgs, check_fragments, player_note_problems};
    use crate::patches::reused_fragment_problems;
    use crate::scratch::ScratchDir;

    fn write(root: &Path, rel: &str, text: &str) {
        let path = root.join(rel);
        fs::create_dir_all(path.parent().expect("a parent")).expect("the folder");
        fs::write(path, text).expect("written");
    }

    const READER: &str = "pub const ID: &str = \"core-001\";\n\nfn pool() -> Value {\n    json!({ \"tier\": \"S\" })\n}\n\n#[cfg(test)]\nmod tests {}\n";
    const OTHER: &str = "pub const ID: &str = \"core-002\";\n\nfn pool() -> Value {\n    json!({ \"cost\": 1 })\n}\n\n#[cfg(test)]\nmod tests {\n    const POOL: &str = \"\\\"tier\\\"\";\n}\n";

    fn tree() -> ScratchDir {
        let temp = ScratchDir::new("jackioh-winrates");
        let root = temp.path();
        let catalog = json!({
            "core-001": { "id": "core-001", "name": "Reader" },
            "core-002": { "id": "core-002", "name": "Other" },
        });
        let patches = json!([{
            "version": "v0.1.1", "date": "2026-11-01", "title": "t", "source": "s", "notes": "n",
            "player": { "title": "t", "changes": ["A card changed."] },
        }]);
        write(root, "crates/cards/patches/patches.json", &patches.to_string());
        // R5268000: the history keeps v0.1.1 as its delta.
        write(
            root,
            "crates/cards/patches/deltas/v0.1.1.json",
            &json!({ "set": catalog }).to_string(),
        );
        write(
            root,
            "crates/cards/patches/order.json",
            &json!(["core-001", "core-002"]).to_string(),
        );
        write(root, "crates/cards/catalog.json", &catalog.to_string());
        write(root, "crates/cards/src/scripts/core/c001_reader.rs", READER);
        write(root, "crates/cards/src/scripts/core/c002_other.rs", OTHER);
        write(
            root,
            "crates/engine/src/config.rs",
            "pub const BUSTED_CODE_LINES: usize = 100;\npub const COMPLICATED_CODE_LINES: usize = 60;\n",
        );
        temp
    }

    fn window(versions: &[&str]) -> Value {
        json!({
            "versions": versions, "liveGames": 0, "source": "provisional",
            "counted": versions, "countedLiveGames": 0,
        })
    }

    fn report(at: &str, versions: &[&str], rows: &[(&str, i32, i32)]) -> WindowedReport {
        let tally = |games: i32, wins: i32| json!({ "games": games, "wins": wins, "draws": 0 });
        let cards: Vec<Value> = rows
            .iter()
            .map(|&(id, wins, games)| {
                json!({
                    "window": window(versions),
                    "stats": {
                        "card": id, "inDeck": tally(games, wins), "openingHand": tally(0, 0),
                        "goingFirst": tally(0, 0), "goingSecond": tally(0, 0), "played": tally(0, 0),
                        "drawnNotPlayed": tally(0, 0),
                    },
                    "games": games,
                    "decks": games,
                })
            })
            .collect();
        serde_json::from_value(json!({
            "at": at, "patch": window(versions), "games": 100, "decks": 200, "cards": cards,
        }))
        .expect("a windowed report")
    }

    #[test]
    fn r3882000_a_due_refresh_writes_the_record_and_claims_the_cards_that_read_it() {
        let temp = tree();
        let root = temp.path();
        let thin = WIN_RATE_RECORD_MIN_GAMES - 1;
        let at = report(
            "v0.1.1",
            &["v0.1.1"],
            &[
                ("core-001", 30, 40),
                ("core-002", 1, thin),
                ("stinkyscapeplus-001", 12, 20),
            ],
        );
        let fragment = "the-tier-cards-and-kpis-read-the-win-rates-at-v0-1-1.json".to_string();
        assert_eq!(
            refresh(root, &at).unwrap(),
            Refresh::Written {
                fragment: fragment.clone(),
                rows: 2,
                plays: vec!["core-001".to_string()],
            }
        );
        let held = read_fragments(&root.join("crates/cards/patches/pending")).unwrap();
        assert_eq!(held.len(), 1);
        let written = &held[0].fragment;
        let table = written.records.as_ref().expect("the record");
        let rows: Vec<(&str, i32, i32)> = table
            .cards
            .iter()
            .map(|row| (row.id.as_str(), row.wins, row.games))
            .collect();
        assert_eq!(rows, [("core-001", 30, 40), ("stinkyscapeplus-001", 12, 20)]);
        assert_eq!(table.patch, "v0.1.1");
        assert!(written.cards.is_empty(), "no catalog card: a micro");
        assert_eq!(
            written.player.changes,
            ["Reader now read the win rates of this patch's games."]
        );
        assert!(player_note_problems(&written.player).is_empty());
        let catalog = read_catalog(&root.join("crates/cards/catalog.json")).unwrap();
        assert_eq!(
            check_fragments(&CheckFragmentsArgs {
                files: &held,
                catalog: &catalog,
                newest: &catalog,
            }),
            Vec::<String>::new()
        );
    }

    #[test]
    fn r3882000_r4779000_a_refresh_is_due_once_per_patch_window_under_a_title_of_its_own() {
        let temp = tree();
        let root = temp.path();
        let pending = root.join("crates/cards/patches/pending");
        let patches_json = root.join("crates/cards/patches/patches.json");
        let rows = [("core-001", 30, 40)];
        let not_due = |report: &WindowedReport| matches!(refresh(root, report).unwrap(), Refresh::NotDue(_));
        let written = |report: &WindowedReport| match refresh(root, report).unwrap() {
            Refresh::Written { fragment, .. } => fragment,
            Refresh::NotDue(why) => panic!("a refresh is due, not: {why}"),
        };
        assert!(not_due(&report("v0.1.0", &["v0.1.0"], &rows)));
        assert!(not_due(&report("v0.1.1", &["v0.1.1"], &[("core-001", 1, 2)])));
        assert!(!pending.exists());
        let due = report("v0.1.1", &["v0.1.1"], &rows);
        let first = written(&due);
        assert!(not_due(&due));
        // It ships as the micro v0.1.2, which records the fragment it shipped from (R4779000).
        fs::remove_dir_all(&pending).unwrap();
        let mut shipped = json!([
            { "version": "v0.1.1", "date": "2026-11-01", "title": "t", "source": "s", "notes": "n" },
            { "version": "v0.1.2", "date": "2026-11-02", "title": "t", "source": "s", "notes": "n",
              "fragment": fragment_stem(&first) },
        ]);
        write(root, "crates/cards/patches/patches.json", &shipped.to_string());
        write(root, "crates/cards/patches/records/v0.1.2.json", "{}");
        assert!(not_due(&report("v0.1.2", &["v0.1.1", "v0.1.2"], &rows)));
        // A version past the window is due again, and passes `patches check`'s R4779000 check.
        shipped.as_array_mut().unwrap().push(
            json!({ "version": "v0.1.3", "date": "2026-11-03", "title": "t", "source": "s", "notes": "n" }),
        );
        write(root, "crates/cards/patches/patches.json", &shipped.to_string());
        let second = written(&report("v0.1.3", &["v0.1.3"], &rows));
        assert_ne!(second, first);
        assert_eq!(
            reused_fragment_problems(
                &read_patches(&patches_json).unwrap(),
                &read_fragments(&pending).unwrap()
            ),
            Vec::<String>::new()
        );
    }

    /// A tree of four major lines and twelve cards, its table file empty.
    fn top_tree() -> ScratchDir {
        let temp = tree();
        let root = temp.path();
        let mut cards: Vec<String> = (1..=12).map(|n| format!("core-{n:03}")).collect();
        cards.extend([TOP_READER.to_string(), RULE_MADE_DEF_IDS[0].to_string()]);
        let catalog: serde_json::Map<String, Value> = cards
            .iter()
            .map(|id| (id.clone(), json!({ "id": id, "name": id })))
            .collect();
        write(
            root,
            "crates/cards/catalog.json",
            &Value::Object(catalog).to_string(),
        );
        ship(root, &["v0.1.0", "v0.2.0", "v0.2.1", "v0.3.0", "v0.4.0"]);
        write(root, TOP_FILE, "[]");
        temp
    }

    fn ship(root: &Path, versions: &[&str]) {
        let patches: Vec<Value> = versions
            .iter()
            .map(|version| {
                let tier = if version.ends_with(".0") { "major" } else { "micro" };
                json!({
                    "version": version, "date": "2026-11-01", "title": "t", "source": "s", "notes": "n",
                    "tier": tier,
                })
            })
            .collect();
        write(
            root,
            "crates/cards/patches/patches.json",
            &json!(patches).to_string(),
        );
    }

    fn row(card: &str, first: &str, last: &str, rate: f64) -> VersionRow {
        VersionRow {
            card: card.to_string(),
            first: first.to_string(),
            last: last.to_string(),
            adjusted_win_rate: Some(rate),
            has_enough_games: true,
        }
    }

    /// Eleven cards of the two lines, core-001 the lowest.
    fn eleven() -> Vec<VersionRow> {
        (1..=11)
            .map(|n| {
                row(
                    &format!("core-{n:03}"),
                    "v0.2.0",
                    "v0.3.0",
                    0.4 + f64::from(n) / 100.0,
                )
            })
            .collect()
    }

    fn ids(table: &TopTable) -> Vec<&str> {
        table.cards.iter().map(|top| top.card.as_str()).collect()
    }

    #[test]
    fn r9533000_the_top_ten_ranks_each_card_once_at_its_best_and_leaves_out_what_cannot_be_cast() {
        let temp = top_tree();
        let root = temp.path();
        let mut rows = eleven();
        rows.push(row("core-005", "v0.2.0", "v0.2.1", 0.9));
        rows.push(row(TOP_READER, "v0.2.0", "v0.3.0", 0.99));
        rows.push(row(RULE_MADE_DEF_IDS[0], "v0.2.0", "v0.3.0", 0.99));
        rows.push(row("gone-001", "v0.2.0", "v0.3.0", 0.99));
        rows.push(VersionRow {
            has_enough_games: false,
            ..row("core-012", "v0.2.0", "v0.3.0", 0.99)
        });
        let Top::Written { fragment, table } = top(root, &rows).unwrap() else {
            panic!("due");
        };
        assert_eq!(table.lines, ["v0.2", "v0.3"]);
        assert_eq!(
            ids(&table),
            [
                "core-005", "core-011", "core-010", "core-009", "core-008", "core-007", "core-006",
                "core-004", "core-003", "core-002"
            ]
        );
        assert_eq!(table.cards[0].at, "v0.2.1", "as it stood at its best");
        assert_eq!(table.since, format!("{FRAGMENT_KEY}{}", fragment_stem(&fragment)));
        let kept: Vec<TopTable> =
            serde_json::from_str(&fs::read_to_string(root.join(TOP_FILE)).unwrap()).unwrap();
        assert_eq!(kept, [table]);

        let held = read_fragments(&root.join("crates/cards/patches/pending")).unwrap();
        assert_eq!(held.len(), 1);
        assert_eq!(held[0].fragment.plays, [TOP_READER]);
        assert!(player_note_problems(&held[0].fragment.player).is_empty());
        let catalog = read_catalog(&root.join("crates/cards/catalog.json")).unwrap();
        assert_eq!(
            check_fragments(&CheckFragmentsArgs {
                files: &held,
                catalog: &catalog,
                newest: &catalog,
            }),
            Vec::<String>::new()
        );
    }

    #[test]
    fn r9533000_the_top_ten_is_due_once_a_major_off_a_report_of_its_two_lines() {
        let temp = top_tree();
        let root = temp.path();
        let not_due = |rows: &[VersionRow]| matches!(top(root, rows).unwrap(), Top::NotDue(_));
        assert!(not_due(&[]));
        assert!(not_due(&eleven()[2..]), "nine cards");
        let older: Vec<VersionRow> = (1..=11)
            .map(|n| row(&format!("core-{n:03}"), "v0.1.0", "v0.2.1", 0.5))
            .collect();
        assert!(
            not_due(&older),
            "production runs a build from before the newest major"
        );
        assert_eq!(
            fs::read_to_string(root.join(TOP_FILE)).unwrap(),
            "[]",
            "not due writes nothing"
        );
        assert!(matches!(top(root, &eleven()).unwrap(), Top::Written { .. }));
        assert!(not_due(&eleven()), "once a major");

        ship(
            root,
            &["v0.1.0", "v0.2.0", "v0.2.1", "v0.3.0", "v0.4.0", "v0.5.0"],
        );
        assert!(not_due(&eleven()), "a report of the last major's lines");
        let next: Vec<VersionRow> = (1..=11)
            .map(|n| row(&format!("core-{n:03}"), "v0.3.0", "v0.4.0", 0.5))
            .collect();
        let Top::Written { table, .. } = top(root, &next).unwrap() else {
            panic!("the next major's");
        };
        assert_eq!(table.lines, ["v0.3", "v0.4"]);
        ship(root, &["v0.1.0", "v0.2.0"]);
        assert!(not_due(&eleven()), "one line came before the newest");
    }
}
