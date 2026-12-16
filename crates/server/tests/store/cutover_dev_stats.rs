//! `cutover.yml`'s `dev-stats` step copies staging's development statistics into JackiOh-Production
//! (R1933001): the development rows of every table holding live and development totals. #5366 put a
//! card's tallies in a table of their own (`card_tallies`, R5366000) and the step kept copying only
//! the tables it named before (#5367, open question 3). This holds the step's two lists, the tables
//! it copies and the tables whose columns it compares, to the migrations: a new totals table fails
//! here until the step copies it.

use std::collections::BTreeSet;
use std::path::PathBuf;

/// The tables with a live or development `source` that the step leaves alone: the records, whose
/// development rows each database files for itself (R1933001 copies the totals alone).
const NOT_COPIED: &[&str] = &["game_records"];

const SOURCE_CHECK: &str = "_source_check check (source in ('live', 'dev'))";

fn manifest() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn totals_tables() -> BTreeSet<String> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(manifest().join("migrations"))
        .expect("the migrations directory")
        .map(|entry| entry.expect("a migration").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "sql"))
        .collect();
    paths.sort();
    let mut tables = BTreeSet::new();
    for path in paths {
        let text = std::fs::read_to_string(&path).expect("a migration reads");
        for line in text.lines() {
            let line = line.trim();
            if let Some(table) = line
                .strip_suffix(&format!("{SOURCE_CHECK},"))
                .or_else(|| line.strip_suffix(SOURCE_CHECK))
                .and_then(|head| head.strip_prefix("constraint "))
            {
                tables.insert(table.to_string());
            }
            for dropped in ["drop table if exists public.", "drop table public."] {
                if let Some(rest) = line.strip_prefix(dropped) {
                    let name: String =
                        rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
                    tables.remove(&name);
                }
            }
        }
    }
    tables
}

fn dev_stats_step() -> String {
    let path = manifest().join("../../.github/workflows/cutover.yml");
    let text = std::fs::read_to_string(&path).expect("cutover.yml reads");
    let start = text.find("if: ${{ inputs.step == 'dev-stats' }}").expect("cutover.yml has a dev-stats step");
    let rest = &text[start..];
    let end = rest.find("\n      - name:").unwrap_or(rest.len());
    rest[..end].to_string()
}

fn copied(step: &str) -> BTreeSet<String> {
    let line = step
        .lines()
        .map(str::trim)
        .find(|line| line.starts_with("tables=("))
        .expect("the step lists its tables");
    line.trim_start_matches("tables=(").trim_end_matches(')').split_whitespace().map(str::to_string).collect()
}

fn compared(step: &str) -> BTreeSet<String> {
    let start = step.find("table_name in (").expect("the step compares the tables' columns")
        + "table_name in (".len();
    let list = &step[start..start + step[start..].find(')').expect("the list closes")];
    list.split(',').map(|name| name.trim().trim_matches('\'').to_string()).collect()
}

#[test]
fn cutover_dev_stats_copies_every_totals_table_the_migrations_create() {
    let tables = totals_tables();
    assert!(
        tables.contains("card_totals") && tables.contains("card_tallies"),
        "the scan finds the totals tables by their source check: {tables:?}"
    );
    let step = dev_stats_step();
    let (copied, compared) = (copied(&step), compared(&step));
    assert_eq!(
        copied, compared,
        "cutover.yml's dev-stats step compares the columns of exactly the tables it copies"
    );
    let missing: Vec<&String> = tables
        .iter()
        .filter(|table| !NOT_COPIED.contains(&table.as_str()) && !copied.contains(*table))
        .collect();
    assert!(
        missing.is_empty(),
        "cutover.yml's dev-stats step copies no development rows of {missing:?}: add each to its `tables=(…)` \
         and to its column check's `table_name in (…)`, or to NOT_COPIED with the reason"
    );
}

/// R7809000: the step replaces rows outside a fold, so it bumps the totals' generation in the same
/// transaction, or a running server would renew its held figures past them.
#[test]
fn r7809000_cutover_dev_stats_bumps_the_totals_generation_with_its_load() {
    let step = dev_stats_step();
    let bump = step
        .lines()
        .map(str::trim)
        .find(|line| line.starts_with("load+=(") && line.contains("stats_totals_generation"))
        .expect("cutover.yml's dev-stats step loads rows without bumping the totals' generation");
    assert!(
        bump.contains("generation = public.stats_totals_generation.generation + 1"),
        "the dev-stats step's generation line does not add one: {bump}"
    );
    let single = step
        .lines()
        .find(|line| line.contains("--single-transaction") && line.contains("\"${load[@]}\""))
        .is_some();
    assert!(single, "the dev-stats step no longer runs its load, the bump among it, in one transaction");
}
