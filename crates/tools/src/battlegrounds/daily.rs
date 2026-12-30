//! `cargo jackioh battlegrounds daily DAYS --out DIR` (#9956): what `.github/workflows/battlegrounds.yml` says of the
//! days it has played, together: which cards and comps are broken, how sure that is, and since when.
//!
//! `DAYS` holds a folder a run, `<date>-<run number>`, of files that `sim --save` wrote. The newest is the one reported.
//! The games of the others are added to its own, each kind of run to its like, where nothing a shop or a fight reads
//! differed (R9956000). `DIR` gets `summary.md`, `issue.md` and `figures.json`, which the next report reads (`--before`).
//! With `--trial` the newest folder is a branch's, set beside `--before`'s figures, and no issue is written.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::path::{Path, PathBuf};

use anyhow::{Context, bail};
use serde::{Deserialize, Serialize};

use super::comps::{CompRow, Comps, Kind};
use super::saved::{Header, join, kind, read};
use super::tables::{Report, Row, report};
use super::targets::{CARD_APART, COMP_APART, SEATS_MIN, TARGETS, TIES_FROM, Targets, missed};
use super::{Gift, SimArgs};
use crate::sample_size::normal_quantile;

/// The rows a table of the summary holds at most.
const ROWS: usize = 12;
/// Those of what is broken: GitHub cuts an issue at 65,536 characters.
const BROKEN_ROWS: usize = 60;
/// The chance that luck alone moves any row of a trial's table.
const LUCK: f64 = 0.05;

const NOWHERE_ELSE: &str = "These are bots' games on GitHub's machines, kept as files of the workflow's runs alone. None reaches the mode's statistics page, a database or a player's rating: that page shows people's ranked games.";

#[derive(clap::Args, Debug)]
pub struct DailyArgs {
    /// A folder for each run, `<date>-<run number>`, of what `sim --save` wrote.
    days: PathBuf,
    /// Where summary.md, issue.md and figures.json go.
    #[arg(long)]
    out: PathBuf,
    /// The figures.json of the report before; with `--trial`, `main`'s.
    #[arg(long)]
    before: Option<PathBuf>,
    /// The branch the newest folder measures.
    #[arg(long)]
    trial: Option<String>,
    /// The commit the newest folder was played on.
    #[arg(long, default_value = "")]
    commit: String,
    /// The address of the workflow's run.
    #[arg(long, default_value = "")]
    run: String,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
enum Way {
    Dealt,
    Own,
    Units,
    Backrow,
    Spells,
}

impl Way {
    fn of(args: &SimArgs) -> Way {
        match args.gift {
            Some(Gift::Unit) => Way::Units,
            Some(Gift::Backrow) => Way::Backrow,
            Some(Gift::Spell) => Way::Spells,
            None if args.deal => Way::Dealt,
            None => Way::Own,
        }
    }

    fn title(self) -> &'static str {
        match self {
            Way::Dealt => "Dealt at random",
            Way::Own => "The bots' own choice",
            Way::Units => "Units given",
            Way::Backrow => "Backrow cards given",
            Way::Spells => "Spells given",
        }
    }
}

/// How many places better than its like the seats with something finished; `error` is one standard error.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
struct Figure {
    better: f64,
    error: f64,
    seats: u32,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
struct Outside {
    what: String,
    how: String,
    sure: String,
    since: String,
}

/// The games of one kind, over all their days.
#[derive(Serialize, Deserialize, Clone, Debug)]
struct Part {
    way: Way,
    games: usize,
    rounds: f64,
    /// Of the fights from round `TIES_FROM`, as the target counts them (R9969000).
    ties: f64,
    days: Vec<String>,
    /// What plays the newest day's again.
    commands: Vec<String>,
    faults: Vec<String>,
    outside: usize,
    rows: BTreeMap<String, Figure>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
struct Figures {
    day: String,
    /// `Header::mark`.
    content: String,
    /// The days held of other content, which count no more.
    other_days: Vec<String>,
    parts: Vec<Part>,
    outside: Vec<Outside>,
}

struct Day {
    date: String,
    number: u64,
    files: Vec<PathBuf>,
}

fn days(from: &Path) -> anyhow::Result<Vec<Day>> {
    let mut days = Vec::new();
    for entry in std::fs::read_dir(from).with_context(|| format!("reading {}", from.display()))? {
        let path = entry?.path();
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let parts = name.rsplit_once('-').filter(|(date, _)| date.len() == 10);
        let Some((date, number)) = parts.and_then(|(date, number)| Some((date, number.parse().ok()?))) else {
            bail!("{} is not named <date>-<run number>", path.display());
        };
        let mut files = Vec::new();
        for file in std::fs::read_dir(&path)? {
            files.push(file?.path());
        }
        files.sort();
        days.push(Day {
            date: date.to_string(),
            number,
            files,
        });
    }
    days.sort_by_key(|day| day.number);
    Ok(days)
}

/// The figures of the newest of `days`, its own games and those of the older ones that add to them.
fn figures(days: &[Day]) -> anyhow::Result<Figures> {
    let (newest, older) = days.split_last().context("no day of games to report")?;
    let own: Vec<(&PathBuf, Header)> = newest
        .files
        .iter()
        .map(|file| Ok((file, Header::read(file)?)))
        .collect::<anyhow::Result<_>>()?;
    let content = own.first().context("the newest day holds no games")?.1.mark();
    if own.iter().any(|(_, header)| header.mark() != content) {
        bail!("the newest day's files were played on different content");
    }
    // What a build that wrote other lines left cannot be read, so it is of other content too.
    let older: Vec<(&Day, Vec<(&PathBuf, Header)>)> = older
        .iter()
        .map(|day| {
            let read = day
                .files
                .iter()
                .filter_map(|file| Some((file, Header::read(file).ok()?)));
            (day, read.filter(|(_, header)| header.mark() == content).collect())
        })
        .collect();
    let mut kinds: Vec<SimArgs> = Vec::new();
    for (_, header) in &own {
        let kind = kind(&header.args);
        if !kinds.contains(&kind) {
            kinds.push(kind);
        }
    }
    kinds.sort_by_key(Way::of);
    let mut parts = Vec::new();
    let mut outside = Vec::new();
    for wanted in kinds {
        let mut runs = Vec::new();
        let mut on = BTreeSet::new();
        let mut commands = Vec::new();
        for (file, header) in own.iter().filter(|(_, header)| kind(&header.args) == wanted) {
            runs.push(read(file)?);
            on.insert(newest.date.clone());
            commands.push(command(&header.args));
        }
        for (day, files) in &older {
            for (file, _) in files.iter().filter(|(_, header)| kind(&header.args) == wanted) {
                runs.push(read(file)?);
                on.insert(day.date.clone());
            }
        }
        let (args, on_content, played) = join(runs)?;
        let report = report(&args, &on_content, &played);
        let way = Way::of(&args);
        let rows = rows(way, &report);
        let out = out_of(way, &report, &rows);
        parts.push(Part {
            way,
            games: report.games,
            rounds: report.average_rounds,
            ties: report.later_ties,
            days: on.into_iter().collect(),
            commands,
            faults: report.faults,
            outside: out.len(),
            rows,
        });
        outside.extend(out);
    }
    let left = older.iter().filter(|(_, files)| files.is_empty());
    Ok(Figures {
        day: newest.date.clone(),
        content,
        other_days: left.map(|(day, _)| day.date.clone()).collect(),
        parts,
        outside,
    })
}

/// What plays `args`' games again.
fn command(args: &SimArgs) -> String {
    let mut line = format!(
        "cargo jackioh battlegrounds sim --quick --games {} --from {} --seed {}",
        args.games, args.from, args.seed
    );
    if args.deal {
        line.push_str(" --deal");
    }
    if let Some(lean) = args.lean {
        let _ = write!(line, " --lean {lean}");
    }
    if let Some(gift) = args.gift {
        let _ = write!(line, " --gift {}", format!("{gift:?}").to_lowercase());
    }
    line
}

/// What a row of `comps` is called here.
fn named(row: &CompRow) -> String {
    let what = match row.kind {
        Kind::Unit => "Unit",
        Kind::Backrow => "backrow card",
        Kind::Pair | Kind::Three => "Units",
        Kind::WithBackrow => "Unit and backrow card",
        Kind::Tribe => "a warband with",
    };
    format!("{what} {}", row.name)
}

fn rows(way: Way, report: &Report) -> BTreeMap<String, Figure> {
    let middle = (report.seats as f64 + 1.0) / 2.0;
    let beside = |what: &'static str, rows: &[Row]| -> Vec<(String, Figure)> {
        let of = |row: &Row| Figure {
            better: middle - row.evened,
            error: row.error,
            seats: row.seats,
        };
        rows.iter()
            .map(|row| (format!("{what} {}", row.name), of(row)))
            .collect()
    };
    let gifts = match way {
        Way::Units => beside("Unit", &report.gifts),
        Way::Backrow => beside("backrow card", &report.gifts),
        Way::Spells => beside("spell", &report.gifts),
        Way::Dealt | Way::Own => {
            let cards = report.comps.cards.iter();
            let comps = report.comps.listed.iter().map(|one| &one.row);
            let of = |row: &CompRow| Figure {
                better: -row.apart,
                error: row.error,
                seats: row.seats,
            };
            let mut all: Vec<_> = cards.chain(comps).map(|row| (named(row), of(row))).collect();
            all.extend(beside("hero", &report.heroes));
            all.extend(beside("augment", &report.augments));
            all.extend(beside("tribe", &report.leans));
            all
        }
    };
    gifts.into_iter().collect()
}

/// The cards and comps that finish further before their like than `CARD_APART` and `COMP_APART` allow (R9956001).
fn too_strong(comps: &Comps) -> Vec<Outside> {
    let strong = comps.listed.iter().filter(|one| one.strong).map(|one| &one.row);
    strong
        .filter_map(|row| {
            let most = if row.kind.is_card() {
                CARD_APART
            } else {
                COMP_APART
            };
            (-row.apart - TARGETS.errors * row.error > most).then(|| Outside {
                what: named(row),
                how: format!("{:.2} places better than its like, {most} at most", -row.apart),
                sure: sure(row.error, row.seats),
                since: String::new(),
            })
        })
        .collect()
}

/// `TARGETS`, each share let past its line by what luck moves it over `report`'s games: one that sits on its line
/// would open and close the issue from day to day.
fn with_luck(report: &Report) -> Targets {
    let luck = |share: f64, of: f64| TARGETS.errors * (share * (1.0 - share) / of.max(1.0)).sqrt();
    let games = report.games as f64;
    let warbands: u32 = report.tribes.iter().map(|row| row.seats).sum();
    Targets {
        ties: TARGETS.ties + luck(TARGETS.ties, games * report.average_rounds),
        met: TARGETS.met - luck(TARGETS.met, f64::from(warbands)),
        comp_errors: TARGETS.errors,
        unit: TARGETS.unit + luck(TARGETS.unit, games),
        traps: TARGETS.traps - luck(TARGETS.traps, games),
        fields: TARGETS.fields - luck(TARGETS.fields, games),
        alike: TARGETS.alike + luck(TARGETS.alike, games),
        ..TARGETS
    }
}

/// What of `report` is outside the targets (R9264004, R9956001). A gift changes the games it is given in, so nothing
/// is held to those.
fn out_of(way: Way, report: &Report, rows: &BTreeMap<String, Figure>) -> Vec<Outside> {
    let mut out = match way {
        Way::Dealt => too_strong(&report.comps),
        Way::Own => Vec::new(),
        Way::Units | Way::Backrow | Way::Spells => return Vec::new(),
    };
    let parted = |miss: &str| {
        let (what, how) = miss.rsplit_once(": ").unwrap_or((miss, ""));
        (what.to_string(), how.to_string())
    };
    let sure_of: BTreeSet<String> = missed(report, &with_luck(report), way == Way::Dealt)
        .iter()
        .map(|miss| parted(miss).0)
        .collect();
    let misses = report.misses.iter().map(|miss| parted(miss.as_str()));
    out.extend(
        misses
            .filter(|(what, _)| sure_of.contains(what))
            .map(|(what, how)| {
                let figure = rows.get(&what).filter(|_| way == Way::Dealt);
                Outside {
                    what,
                    how,
                    sure: figure.map_or_else(
                        || format!("over {} games", count(report.games)),
                        |figure| sure(figure.error, figure.seats),
                    ),
                    since: String::new(),
                }
            }),
    );
    out
}

fn sure(error: f64, seats: u32) -> String {
    format!(
        "give or take {:.2}, over {} seats",
        TARGETS.errors * error,
        count(seats as usize)
    )
}

/// 12345 as 12,345.
fn count(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// `text` where Markdown reads it: nothing in it ends a cell, calls a person or opens a tag.
fn plain(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '@' | '`' | '|' | '<' | '>' | '\\' | '[' | ']' | '\n' | '\r' => ' ',
            c => c,
        })
        .collect()
}

fn things(n: usize) -> String {
    match n {
        0 => "nothing is".into(),
        1 => "1 thing is".into(),
        n => format!("{n} things are"),
    }
}

fn table(out: &mut String, head: &[&str], rows: impl IntoIterator<Item = Vec<String>>) {
    let _ = writeln!(
        out,
        "\n| {} |\n|{}",
        head.join(" | "),
        " --- |".repeat(head.len())
    );
    for row in rows {
        let cells: Vec<String> = row.iter().map(|cell| plain(cell)).collect();
        let _ = writeln!(out, "| {} |", cells.join(" | "));
    }
    out.push('\n');
}

fn broken(out: &mut String, figures: &Figures) {
    let rows = figures.outside.iter().take(BROKEN_ROWS).map(|one| {
        let one = one.clone();
        vec![one.what, one.how, one.sure, one.since]
    });
    table(out, &["What", "How far out", "How sure", "Since"], rows);
    if figures.outside.len() > BROKEN_ROWS {
        let _ = writeln!(out, "And {} more.\n", figures.outside.len() - BROKEN_ROWS);
    }
}

/// Each kind of run by its side.
fn parts(out: &mut String, figures: &Figures) {
    let each = |what: &str, of: &dyn Fn(&Part) -> String| {
        let mut row = vec![what.to_string()];
        row.extend(figures.parts.iter().map(of));
        row
    };
    let held = |part: &Part| matches!(part.way, Way::Dealt | Way::Own);
    let mut head = vec![""];
    head.extend(figures.parts.iter().map(|part| part.way.title()));
    let rows = [
        each("Games", &|part| count(part.games)),
        each("Days", &|part| match part.days.as_slice() {
            [one] => format!("1: {one}"),
            [first, .., last] => format!("{}: {first} to {last}", part.days.len()),
            [] => String::new(),
        }),
        each("Rounds a game", &|part| format!("{:.1}", part.rounds)),
        each(&format!("Fights tied from round {TIES_FROM} on"), &|part| {
            format!("{:.1}%", 100.0 * part.ties)
        }),
        each("Outside the targets", &|part| {
            if held(part) {
                part.outside.to_string()
            } else {
                "not held to them".into()
            }
        }),
        each("Games that broke", &|part| part.faults.len().to_string()),
    ];
    table(out, &head, rows);
}

/// The rows furthest out where all was dealt, with what the other runs say of each.
fn side_by_side(out: &mut String, figures: &Figures) {
    let Some(first) = figures.parts.first() else {
        return;
    };
    let mut rows: Vec<(&String, &Figure)> = first
        .rows
        .iter()
        .filter(|(_, figure)| figure.better.abs() > 2.0 * TARGETS.errors * figure.error)
        .collect();
    rows.sort_by(|(_, a), (_, b)| b.better.total_cmp(&a.better));
    let weak = rows.split_off(rows.partition_point(|(_, figure)| figure.better > 0.0));
    let mut head = vec!["What"];
    head.extend(figures.parts.iter().map(|part| part.way.title()));
    let line = |(name, _): (&String, &Figure)| {
        let mut row = vec![name.clone()];
        row.extend(
            figures
                .parts
                .iter()
                .map(|part| part.rows.get(name).map_or(String::new(), places)),
        );
        row
    };
    for (title, rows) in [
        ("The strongest", rows.into_iter().take(ROWS).collect::<Vec<_>>()),
        ("The weakest", weak.into_iter().rev().take(ROWS).collect()),
    ] {
        let _ = writeln!(out, "**{title}**, in places better than seats like them:");
        table(out, &head, rows.into_iter().map(line));
    }
}

fn places(figure: &Figure) -> String {
    format!("{:+.2} ± {:.2}", figure.better, TARGETS.errors * figure.error)
}

fn played(out: &mut String, figures: &Figures, commit: &str) {
    out.push_str("### Play them again\n\n");
    if !commit.is_empty() {
        let _ = writeln!(out, "On commit {}:\n", plain(commit));
    }
    out.push_str("```\n");
    for command in figures.parts.iter().flat_map(|part| &part.commands) {
        let _ = writeln!(out, "{}", plain(command));
    }
    out.push_str("```\n\n");
    for fault in figures.parts.iter().flat_map(|part| &part.faults).take(ROWS) {
        let _ = writeln!(out, "- A game broke: {}", plain(fault));
    }
}

const READ_IT: &str = "A card or a comp is held against seats of the same strength and tavern tier in the round it first stood whole, in games whose heroes, augments and tribes were dealt at random. \"Give or take\" is two standard errors. The bots play some cards badly, so a weak card is a question; a strong one is better evidence.";

fn summary(figures: &Figures, before: Option<&Figures>, commit: &str) -> String {
    let mut out = format!(
        "## Battlegrounds, {}: {} broken\n",
        figures.day,
        things(figures.outside.len())
    );
    if figures.outside.is_empty() {
        out.push_str("\nEvery target of the balance pass is met.\n\n");
    } else {
        broken(&mut out, figures);
        out.push_str("Broken is outside the targets of the balance pass (R9264004, R9956001) by more than luck explains. \"Since\" is the first report that said so without a break.\n\n");
    }
    out.push_str("### The runs side by side\n");
    parts(&mut out, figures);
    side_by_side(&mut out, figures);
    let _ = writeln!(out, "{READ_IT}\n");
    out.push_str("### The days in these numbers\n\n");
    if !figures.other_days.is_empty() {
        let _ = writeln!(
            out,
            "The mode's content changed, so the numbers started again: {} left out.",
            figures.other_days.join(", ")
        );
    }
    let gone = dropped(figures, before);
    if !gone.is_empty() {
        let _ = writeln!(out, "Dropped as the oldest: {}.", gone.join(", "));
    }
    out.push_str("The newest days are kept; the oldest go first.\n\n");
    played(&mut out, figures, commit);
    let _ = writeln!(out, "{NOWHERE_ELSE}");
    out
}

/// The days the report before had, on this content, and this one has no more.
fn dropped(figures: &Figures, before: Option<&Figures>) -> Vec<String> {
    let of = |figures: &Figures| -> BTreeSet<String> {
        figures
            .parts
            .iter()
            .flat_map(|part| part.days.iter().cloned())
            .collect()
    };
    let Some(before) = before.filter(|before| before.content == figures.content) else {
        return Vec::new();
    };
    of(before).difference(&of(figures)).cloned().collect()
}

fn issue(figures: &Figures, run: &str) -> String {
    let mut out = String::from(
        "Bots play Battlegrounds every day (`.github/workflows/battlegrounds.yml`, #9956), and their games are held to the targets of the balance pass (R9264004, R9956001).\n\n",
    );
    let _ = writeln!(
        out,
        "**{}: {} outside them.**",
        figures.day,
        things(figures.outside.len())
    );
    if figures.outside.is_empty() {
        out.push_str("\nThis issue opens again when something is.\n\n");
    } else {
        broken(&mut out, figures);
        let _ = writeln!(out, "{READ_IT}\n");
        out.push_str("To try a number, change it with `cargo jackioh battlegrounds sim --games 2000 --deal --lean 80 --try change.json`, or start the workflow by hand on a branch, which sets the branch beside `main` (`crates/tools/README.md`).\n\n");
    }
    if !run.is_empty() {
        let _ = writeln!(out, "[The day's report]({}) has every number.\n", plain(run));
    }
    out.push_str("This text is written anew each day, and the issue closes by itself when nothing is outside. What a person has to say goes in a comment.\n");
    out
}

/// The rows of one kind of run that differ by more than luck between two reports.
fn moved(branch: &Figures, main: &Figures) -> Vec<Vec<String>> {
    let mut pairs = Vec::new();
    for part in &branch.parts {
        let Some(other) = main.parts.iter().find(|other| other.way == part.way) else {
            continue;
        };
        for (name, now) in &part.rows {
            if let Some(was) = other
                .rows
                .get(name)
                .filter(|was| was.seats.min(now.seats) >= SEATS_MIN)
            {
                let error = now.error.hypot(was.error);
                pairs.push((
                    part.way,
                    name,
                    now,
                    was,
                    (now.better - was.better) / error.max(f64::MIN_POSITIVE),
                ));
            }
        }
    }
    let errors = normal_quantile(1.0 - LUCK / 2.0 / pairs.len().max(1) as f64);
    pairs.retain(|(.., by)| by.abs() > errors);
    pairs.sort_by(|a, b| b.4.abs().total_cmp(&a.4.abs()));
    pairs
        .into_iter()
        .take(2 * ROWS)
        .map(|(way, name, now, was, _)| {
            vec![
                name.clone(),
                way.title().to_string(),
                places(now),
                places(was),
                format!("{:+.2}", now.better - was.better),
            ]
        })
        .collect()
}

fn trial(branch: &str, figures: &Figures, main: Option<&Figures>, commit: &str) -> String {
    let mut out = format!(
        "## Battlegrounds on `{}`: {} broken\n\n",
        plain(branch),
        things(figures.outside.len())
    );
    if let Some(main) = main {
        let _ = writeln!(
            out,
            "On `main`, in its figures of {}, {} broken.",
            main.day,
            things(main.outside.len())
        );
        if main.content == figures.content {
            out.push_str(
                "Nothing a shop or a fight reads differs between them, so what differs below is luck.\n",
            );
        }
        let names: BTreeSet<&String> = [figures, main]
            .iter()
            .flat_map(|of| &of.outside)
            .map(|one| &one.what)
            .collect();
        let say = |of: &Figures, what: &String| {
            let found: Vec<String> = of
                .outside
                .iter()
                .filter(|one| one.what == *what)
                .map(|one| format!("{} ({})", one.how, one.sure))
                .collect();
            if found.is_empty() {
                "inside".to_string()
            } else {
                found.join("; ")
            }
        };
        if !names.is_empty() {
            table(
                &mut out,
                &["What", "The branch", "main"],
                names
                    .into_iter()
                    .map(|what| vec![what.clone(), say(figures, what), say(main, what)]),
            );
        }
        out.push_str("### Moved by more than luck, in places better than seats like them\n");
        let moved = moved(figures, main);
        if moved.is_empty() {
            out.push_str("\nNothing.\n\n");
        } else {
            table(
                &mut out,
                &["What", "In the games", "The branch", "main", "Change"],
                moved,
            );
        }
    } else {
        out.push_str("`main` has no figures yet to set it beside.\n");
        broken(&mut out, figures);
    }
    out.push_str("### The runs side by side\n");
    parts(&mut out, figures);
    side_by_side(&mut out, figures);
    let _ = writeln!(out, "{READ_IT}\n");
    played(&mut out, figures, commit);
    let _ = writeln!(
        out,
        "Neither the daily figures nor their issue is changed by this run. {NOWHERE_ELSE}"
    );
    out
}

/// Each thing outside in both reports has been since the first of them.
fn carry_since(figures: &mut Figures, before: Option<&Figures>) {
    let was: BTreeMap<&str, &str> = before
        .into_iter()
        .flat_map(|before| &before.outside)
        .map(|one| (one.what.as_str(), one.since.as_str()))
        .collect();
    let day = figures.day.clone();
    for one in &mut figures.outside {
        one.since = was
            .get(one.what.as_str())
            .map_or_else(|| day.clone(), |since| since.to_string());
    }
}

pub fn daily(args: &DailyArgs) -> anyhow::Result<()> {
    let before: Option<Figures> = match &args.before {
        // Another build's figures may be of another shape, which is no reason to stop.
        Some(path) => {
            let text =
                std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
            serde_json::from_str(&text)
                .inspect_err(|error| eprintln!("{} is left out: {error}", path.display()))
                .ok()
        }
        None => None,
    };
    let mut now = figures(&days(&args.days)?)?;
    std::fs::create_dir_all(&args.out)?;
    let put = |name: &str, text: String| {
        let path = args.out.join(name);
        std::fs::write(&path, text).with_context(|| format!("writing {}", path.display()))
    };
    if let Some(branch) = &args.trial {
        put("summary.md", trial(branch, &now, before.as_ref(), &args.commit))?;
    } else {
        carry_since(&mut now, before.as_ref());
        put("summary.md", summary(&now, before.as_ref(), &args.commit))?;
        put("issue.md", issue(&now, &args.run))?;
    }
    put("figures.json", serde_json::to_string(&now)?)
}

#[cfg(test)]
mod tests {
    use jackioh_run::battlegrounds::{BgContent, bg_content};

    use super::super::comps::{Stood, comps};
    use super::super::saved::lines;
    use super::super::{Finish, play_all};
    use super::*;

    /// A folder of days, gone with it.
    struct Kept(PathBuf);

    impl Drop for Kept {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    impl Kept {
        fn new(tag: &str) -> Kept {
            jackioh_cards::register_all();
            let dir = std::env::temp_dir().join(format!("jackioh-daily-{tag}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            Kept(dir)
        }

        fn play(&self, day: &str, name: &str, args: &SimArgs, content: &BgContent, rules: &str) {
            let args = SimArgs {
                games: 2,
                seed: format!("{day}-{name}"),
                quick: true,
                ..args.clone()
            };
            let text =
                lines(&args, content, rules.into(), &play_all(&args, content)).expect("they serialize");
            self.write(day, name, &text);
        }

        fn write(&self, day: &str, name: &str, text: &str) {
            let day = self.0.join("days").join(day);
            std::fs::create_dir_all(&day).expect("a folder");
            std::fs::write(day.join(name), text).expect("a file");
        }

        fn report(&self, before: Option<&str>, trial: Option<&str>) -> (Figures, String) {
            let out = self.0.join("out");
            daily(&DailyArgs {
                days: self.0.join("days"),
                out: out.clone(),
                before: before.map(|name| self.0.join(name)),
                trial: trial.map(String::from),
                commit: "abc".into(),
                run: "https://run".into(),
            })
            .expect("it reports");
            let read = |name: &str| std::fs::read_to_string(out.join(name)).expect("it is written");
            (
                serde_json::from_str(&read("figures.json")).expect("figures"),
                read("summary.md"),
            )
        }
    }

    fn own() -> SimArgs {
        SimArgs::default()
    }

    fn dealt() -> SimArgs {
        SimArgs {
            deal: true,
            lean: Some(80),
            ..own()
        }
    }

    #[test]
    fn r9956000_days_add_up_until_the_content_changes() {
        let kept = Kept::new("days");
        let content = bg_content();
        let mut words = content.clone();
        words.units.get_mut("bg-krul").expect("a Unit").text = "Other words".into();
        let mut stronger = content.clone();
        stronger.units.get_mut("bg-krul").expect("a Unit").health += 1;
        kept.play("2026-12-25-8", "own", &own(), &words, "rules");
        kept.play("2026-12-26-9", "own", &own(), &stronger, "rules");
        kept.play("2026-12-27-10", "own", &own(), &content, "other rules");
        kept.write("2026-12-28-11", "own", "{}\n");
        kept.play("2026-12-29-12", "own", &own(), &content, "rules");
        kept.play("2026-12-30-13", "own", &own(), &content, "rules");
        kept.play("2026-12-30-13", "dealt", &dealt(), &content, "rules");
        let (figures, summary) = kept.report(None, None);
        let parts: Vec<_> = figures
            .parts
            .iter()
            .map(|part| (part.way, part.games, part.days.len()))
            .collect();
        assert_eq!(parts, [(Way::Dealt, 2, 1), (Way::Own, 4, 2)]);
        assert_eq!(
            figures.other_days,
            ["2026-12-25", "2026-12-26", "2026-12-27", "2026-12-28"]
        );
        assert!(summary.contains("the numbers started again"), "{summary}");
        for command in [
            "--games 2 --from 0 --seed 2026-12-30-13-own\n",
            "--games 2 --from 0 --seed 2026-12-30-13-dealt --deal --lean 80\n",
        ] {
            assert!(summary.contains(command), "{summary}");
        }
    }

    #[test]
    fn a_day_let_go_is_named_and_a_thing_keeps_the_day_it_was_first_seen() {
        let kept = Kept::new("since");
        let content = bg_content();
        for day in ["2026-12-28-1", "2026-12-29-2"] {
            kept.play(day, "own", &own(), &content, "rules");
        }
        let (first, _) = kept.report(None, None);
        std::fs::remove_dir_all(kept.0.join("days/2026-12-28-1")).expect("the oldest day goes");
        kept.play("2026-12-30-3", "own", &own(), &content, "rules");
        let text = serde_json::to_string(&first).expect("figures");
        std::fs::write(kept.0.join("before.json"), text).expect("a file");
        let (_, summary) = kept.report(Some("before.json"), None);
        assert!(
            summary.contains("Dropped as the oldest: 2026-12-28."),
            "{summary}"
        );
        std::fs::write(kept.0.join("before.json"), "{}").expect("a file");
        let (_, summary) = kept.report(Some("before.json"), None);
        assert!(!summary.contains("Dropped"), "{summary}");
        let before = figures_of(1.2, "a", &["Unit A"]);
        let mut now = figures_of(1.2, "a", &["Unit A", "Unit B"]);
        now.day = "2026-12-30".into();
        carry_since(&mut now, Some(&before));
        let since: Vec<&str> = now.outside.iter().map(|one| one.since.as_str()).collect();
        assert_eq!(since, ["2026-12-28", "2026-12-30"]);
    }

    #[test]
    fn a_share_on_its_line_is_luck_and_one_well_past_it_is_not() {
        jackioh_cards::register_all();
        let content = bg_content();
        let args = SimArgs {
            games: 2,
            quick: true,
            ..own()
        };
        let mut told = report(&args, &content, &play_all(&args, &content));
        told.games = 4000;
        told.average_rounds = 13.5;
        told.misses = vec!["fights tied from round 2 on: 8.1%, 8% at most".into()];
        let mut named = |ties: f64| {
            told.later_ties = ties;
            let out = out_of(Way::Own, &told, &BTreeMap::new());
            out.into_iter()
                .map(|one| (one.what, one.how, one.sure))
                .collect::<Vec<_>>()
        };
        assert_eq!(named(0.081), []);
        let [what, how, sure] = [
            "fights tied from round 2 on",
            "8.1%, 8% at most",
            "over 4,000 games",
        ]
        .map(String::from);
        assert_eq!(named(0.084), [(what, how, sure)]);
    }

    fn figures_of(better: f64, content: &str, outside: &[&str]) -> Figures {
        let figure = |better| Figure {
            better,
            error: 0.05,
            seats: 1234,
        };
        let one = |what: &&str| Outside {
            what: what.to_string(),
            how: "1.20 places better".into(),
            sure: sure(0.05, 1234),
            since: "2026-12-28".into(),
        };
        Figures {
            day: "2026-12-29".into(),
            content: content.into(),
            other_days: Vec::new(),
            parts: vec![Part {
                way: Way::Dealt,
                games: 6000,
                rounds: 12.0,
                ties: 0.05,
                days: vec!["2026-12-28".into(), "2026-12-29".into()],
                commands: Vec::new(),
                faults: Vec::new(),
                outside: outside.len(),
                rows: [
                    ("Unit Krul".to_string(), figure(better)),
                    ("Unit Same".into(), figure(0.1)),
                ]
                .into(),
            }],
            outside: outside.iter().map(one).collect(),
        }
    }

    #[test]
    fn a_branch_is_set_beside_main() {
        let main = figures_of(1.2, "a", &["Unit Krul"]);
        let branch = figures_of(0.2, "b", &[]);
        let told = trial("claude/x|y`@z", &branch, Some(&main), "abc");
        for part in [
            "on `claude/x y  z`: nothing is broken",
            "in its figures of 2026-12-29, 1 thing is broken",
            "| Unit Krul | inside | 1.20 places better (give or take 0.10, over 1,234 seats) |",
            "| Unit Krul | Dealt at random | +0.20 ± 0.10 | +1.20 ± 0.10 | -1.00 |",
        ] {
            assert!(told.contains(part), "{part}: {told}");
        }
        assert!(
            !told.contains("| Unit Same | Dealt at random |") && !told.contains("is luck"),
            "{told}"
        );
        assert!(trial("x", &main, Some(&main), "").contains("what differs below is luck"));
        assert!(trial("x", &main, None, "").contains("no figures yet"));
    }

    #[test]
    fn the_issue_says_what_is_broken_and_calls_nobody() {
        let told = issue(&figures_of(1.2, "a", &["Unit @someone | <b>"]), "https://run");
        assert!(
            told.contains("**2026-12-29: 1 thing is outside them.**"),
            "{told}"
        );
        assert!(told.contains("| 1.20 places better | give or take 0.10, over 1,234 seats | 2026-12-28 |"));
        assert!(!told.contains('@') && !told.contains("<b>"), "{told}");
        let many: Vec<String> = (0..500)
            .map(|at| format!("Units {at} + {}", "a long name ".repeat(8)))
            .collect();
        let many: Vec<&str> = many.iter().map(String::as_str).collect();
        let told = issue(&figures_of(1.2, "a", &many), "");
        assert!(
            told.contains("And 440 more.") && told.len() < 60_000,
            "{}",
            told.len()
        );
        assert!(issue(&figures_of(0.0, "a", &[]), "").contains("nothing is outside them"));
    }

    /// Seats that fielded `units` and finished at each of `places`, in turn.
    fn seats(units: &[&str], places: &[i32]) -> Vec<Finish> {
        let stood = Stood {
            round: 1,
            tier: 1,
            units: units.iter().map(|name| name.to_string()).collect(),
            ..Stood::default()
        };
        let seat = |place: &i32| Finish {
            place: *place,
            warbands: vec![stood.clone()],
            ..Finish::default()
        };
        places.iter().cycle().take(2000).map(seat).collect()
    }

    #[test]
    fn r9956001_a_card_or_a_comp_far_before_its_like_is_outside_and_a_weak_one_is_not() {
        let mut all = seats(&["Strong"], &[2, 3, 4]);
        all.extend(seats(&["A", "B"], &[2, 2, 3]));
        all.extend(seats(&["A"], &[7, 7, 8]));
        all.extend(seats(&["B"], &[7, 7, 8]));
        all.extend(seats(&["Better"], &[4, 5, 5]));
        all.extend(seats(&["Weak"], &[6]));
        let comps = comps(&all.iter().collect::<Vec<_>>(), 8, true);
        let listed: Vec<&str> = comps.listed.iter().map(|one| one.row.name.as_str()).collect();
        assert!(
            ["Better", "Weak"].iter().all(|name| listed.contains(name)),
            "{listed:?}"
        );
        let told: Vec<String> = too_strong(&comps).into_iter().map(|one| one.what).collect();
        assert_eq!(told, ["Unit Strong", "Units A + B"]);
    }

    #[test]
    fn thousands_are_parted() {
        assert_eq!(
            [0, 999, 1000, 1_234_567].map(count),
            ["0", "999", "1,000", "1,234,567"]
        );
    }
}
