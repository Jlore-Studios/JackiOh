//! The card registry, generated at compile time (SURFACE §7.4). Replaces `gen-registry.ts`,
//! `_generated.ts`, `missing-tests.ts` and `registry.test.ts`'s completeness checks.
//!
//! Walks `src/scripts/<set>/<file>.rs` (`<set>` a set's folder, its id segment with `_` between its
//! words: `core`, `classic_plus`, `training_grounds`; whichever folders are there, so a new set adds
//! its folder and nothing here, R3114000), reads each file's `pub const ID: &str = "…";` line, and
//! writes `$OUT_DIR/registry.rs`:
//!
//! ```text
//! pub mod scripts {
//!     pub mod core { #[path = "<abs>/src/scripts/core/c001_big_d_fender.rs"] pub mod c001_big_d_fender; … }
//!     pub mod classic { … }
//!     pub mod classic_plus { … }
//!     pub mod meditative { … }
//!     pub mod meditative_plus { … }
//!     pub mod stinkyscape { … }
//! }
//! pub static REGISTRY: &[(&str, fn() -> jackioh_engine::CardScripts)] = &[ (ID, script), … ];  // sorted by ID
//! ```
//!
//! It fails the build, naming the path, for a card file without `ID`, an `ID` the catalog lacks, a
//! duplicate `ID`, a file outside `<set>/`, a file name that is not a Rust identifier, a file outside
//! its `ID`'s set's folder or whose name starts with another card's number (`misfiled`), or a catalog
//! id with no file (all 318 are written; part 33 made the last one an error).
//!
//! It also compiles the catalog version in: the `version` of the last entry of
//! `patches/patches.json` (the newest shipped patch), as `JACKIOH_CATALOG_VERSION`.
//!
//! `$OUT_DIR/catalog.json` is `catalog.json` with the whitespace between its tokens taken out, which
//! `lib.rs`'s `catalog_json()` compiles in: the same JSON, keys in the same order, without the
//! indentation, which cost the browser's module about 2.7 KB gzipped against #442 L12's cap
//! (`apps/web/src/wasm/size.test.ts`).
//!
//! R767000, R388: and every shipped version, for the replays of games played on it and for `GET
//! /api/catalog/:version`. `$OUT_DIR/history.json` holds `{ order, patches, winRates, versions }`:
//! `order` is every shipped version, oldest first; each of `versions` is one shipped version, with
//! the catalog ids its snapshot (the fold of `patches/deltas/` up to it, R5268000) lacks (`absent`), for each id whose entry
//! differs from `catalog.json`'s, an index into `patches` (`changed`), and, when it has a win-rate
//! table file (`patches/win_rates/<version>.json`, R1329000), an index into `winRates`, which holds
//! each table once; when it has a file of the win rates of record (`patches/records/<version>.json`,
//! R3882000), an index into the same `winRates` (`records`); and, when it has a card-lists file
//! (`patches/card_metrics/<version>.json`, R2173000), an index into `cardLists`, which holds each
//! version's BUSTED and complicated lists once. Each patch is `{ set, unset }`: the snapshot's top-level keys whose value
//! differs, with that value, and the keys only `catalog.json`'s entry has. An id the catalog no longer
//! has is not carried. `src/history.rs` reads it. R4779000: `fragments` holds, by version, the stem of
//! the pending fragment `patches ship` recorded each shipped from, which a kept script's key names.
//!
//! The browser's module (a `wasm32` target) carries only the versions from `BROWSER_CARRIED_FROM` on:
//! it folds only practice games, and a practice game folds on a carried version only with the setup
//! it was dealt, which the worker keeps from the builds that carry this. The server and the tools
//! carry every version, for the online games the retention purge has not taken yet.
//!
//! R1183004: `$OUT_DIR/code_blocks.rs` holds every card's code block but a token's (Meditative+ #25
//! KY's Intuition): its script's lines of code, cut to the engine's `CODE_BLOCK_MAX_LINES`, which
//! this script reads off `crates/engine/src/config.rs` so the number is stated once (CLAUDE.md
//! rule 9). `lib.rs` includes it and `register_all` hands it to the engine beside the catalog.
//!
//! R1846000: `$OUT_DIR/card_metrics.rs` holds the card metrics: every script's code lines (`CODE_LINES`,
//! the lines above its `#[cfg(test)]` that hold code once its comments are taken out, a token's
//! included), and the two lists they make, `BUSTED` (more than the engine's `BUSTED_CODE_LINES`) and
//! `COMPLICATED` (more than its `COMPLICATED_CODE_LINES`), both numbers read off
//! `crates/engine/src/config.rs` as `CODE_BLOCK_MAX_LINES` is. Each is sorted by id, and computed
//! anew on every build, so both lists grow with the catalog; `register_all` hands them to the engine.
//! Beside them, `LIST_READERS`: the ids whose script reads the two lists, the complexity levels or the
//! simple cards (`reads_card_lists`, R2173000, R5558000),
//! which the engine's golden binary holds its committed logs free of (R1846003), and `EXTRA_TURN_CARDS`,
//! the ids whose script owes an extra turn (`owes_extra_turn`, #3116), which `register_all` hands to the
//! engine for the AI's hand prices (R846), and `TEXT_REWRITERS`, the ids whose script calls a verb that
//! rewrites a card's text (`rewrites_text`, #4609), which the cross test plays at Immutable cards.
//!
//! The crate's `clippy.toml` bans file and environment reads (CLAUDE.md rule 4); a build script runs
//! at compile time, which is exactly where data may reach a pure crate (SURFACE §3), so it may read.
#![expect(
    clippy::disallowed_methods,
    reason = "a build script runs at compile time, where data may reach a pure crate (SURFACE §3)"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

// R1846000, R2173000: the code-line counter, shared with the crate (`jackioh_cards::code_lines`) and
// through it the tools, so the lists a build compiles in and the ones `patches ship` keeps per version
// are counted alike.
#[expect(
    dead_code,
    reason = "the build reads some of the counter; the crate and the tools read the rest"
)]
#[path = "src/code_lines.rs"]
mod code_lines;
use code_lines::{code_lines, owes_extra_turn, reads_card_lists, rewrites_text, without_comments};

/// One card file: its set's folder under `src/scripts/` (SURFACE §4.1), its module name, its absolute
/// path and its `ID`. A set that has not shipped yet (R1420) has its folder too: its cards are built,
/// tested and registered like any other. The folders are read off the disk, not listed here
/// (R3114000): a set's folder is its id segment (the set table's, `catalog_types.rs`) with `_`
/// between its words, which `home_of` holds every file's `ID` to.
struct CardFile {
    set: String,
    module: String,
    path: PathBuf,
    id: String,
}

/// R767000: the oldest version the browser's module carries (the header). The worker kept no setup
/// before v0.3.7b's builds, so the browser needs no version before v0.3.7b; v0.3.7, the one before it,
/// is carried as well so that the browser carries a version from its first build and its tests fold
/// through one. Carrying every version would add about 30 KB to the gzipped module, against #442
/// L12's cap (`apps/web/src/wasm/size.test.ts`).
const BROWSER_CARRIED_FROM: &str = "v0.3.0c";

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let scripts_dir = manifest.join("src").join("scripts");
    let catalog_path = manifest.join("catalog.json");
    let patches_path = manifest.join("patches").join("patches.json");

    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={}", catalog_path.display());
    println!("cargo:rerun-if-changed={}", patches_path.display());
    println!("cargo:rerun-if-changed={}", scripts_dir.display());
    println!(
        "cargo:rerun-if-changed={}",
        manifest.join("src").join("code_lines.rs").display()
    );
    let patches_dir = manifest.join("patches");
    println!("cargo:rerun-if-changed={}", patches_dir.display());

    let catalog_ids = read_catalog_ids(&catalog_path);
    let version = read_catalog_version(&patches_path);
    println!("cargo:rustc-env=JACKIOH_CATALOG_VERSION={version}");
    println!("cargo:rustc-env=JACKIOH_PAST_FROM={BROWSER_CARRIED_FROM}");

    let mut problems: Vec<String> = Vec::new();
    let files = find_card_files(&scripts_dir, &mut problems);
    let mut folders: Vec<&str> = files.iter().map(|file| file.set.as_str()).collect();
    folders.sort_unstable();
    folders.dedup();

    // Every ID names a catalog card, its file sits in its set's folder under its number, and no two
    // files claim one.
    let mut by_id: BTreeMap<&str, &CardFile> = BTreeMap::new();
    for file in &files {
        if !catalog_ids.iter().any(|id| id == &file.id) {
            problems.push(format!(
                "{}: ID \"{}\" is not in crates/cards/catalog.json: a script names a catalog card",
                file.path.display(),
                file.id
            ));
        } else if let Some(problem) = misfiled(file, &catalog_ids, &folders) {
            problems.push(problem);
        }
        if let Some(first) = by_id.insert(&file.id, file) {
            problems.push(format!(
                "{} and {} both claim \"{}\": one card, one script file (CLAUDE.md rule 6)",
                first.path.display(),
                file.path.display(),
                file.id
            ));
        }
    }

    // Every catalog id has a file.
    let missing: Vec<&String> = catalog_ids
        .iter()
        .filter(|id| !by_id.contains_key(id.as_str()))
        .collect();
    if !missing.is_empty() {
        let shown: Vec<&str> = missing.iter().take(5).map(|id| id.as_str()).collect();
        let message = format!(
            "{} catalog id(s) have no script file under src/scripts/ ({}{})",
            missing.len(),
            shown.join(", "),
            if missing.len() > shown.len() { ", …" } else { "" }
        );
        problems.push(message);
    }

    if !problems.is_empty() {
        for problem in &problems {
            println!("cargo:warning={problem}");
        }
        panic!("the card registry is broken:\n  {}", problems.join("\n  "));
    }

    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    std::fs::write(out_dir.join("registry.rs"), render(&files, &by_id, &folders)).expect("write registry.rs");
    let catalog_text =
        std::fs::read_to_string(&catalog_path).unwrap_or_else(|e| panic!("{}: {e}", catalog_path.display()));
    std::fs::write(out_dir.join("catalog.json"), compact_json(&catalog_text)).expect("write catalog.json");
    let catalog = read_json(&catalog_path);
    let catalog = catalog
        .as_object()
        .unwrap_or_else(|| panic!("{}: not a JSON object", catalog_path.display()));
    let browser = std::env::var("CARGO_CFG_TARGET_ARCH").is_ok_and(|arch| arch == "wasm32");
    let history = history_json(&patches_dir, catalog, browser.then_some(BROWSER_CARRIED_FROM));
    std::fs::write(out_dir.join("history.json"), history).expect("write history.json");
    std::fs::write(out_dir.join("deltas.rs"), deltas_rs(&patches_dir)).expect("write deltas.rs");

    // R1183004: every card's code block, cut to the engine's `CODE_BLOCK_MAX_LINES`.
    let config_path = manifest.join("..").join("engine").join("src").join("config.rs");
    println!("cargo:rerun-if-changed={}", config_path.display());
    let max_lines = read_config_usize(&config_path, "CODE_BLOCK_MAX_LINES");
    std::fs::write(
        out_dir.join("code_blocks.rs"),
        render_code_blocks(&by_id, catalog, max_lines),
    )
    .expect("write code_blocks.rs");

    // R1846000: every script's code lines, and the BUSTED and complicated cards they make.
    let busted_over = read_config_usize(&config_path, "BUSTED_CODE_LINES");
    let complicated_over = read_config_usize(&config_path, "COMPLICATED_CODE_LINES");
    std::fs::write(
        out_dir.join("card_metrics.rs"),
        render_card_metrics(&by_id, busted_over, complicated_over),
    )
    .expect("write card_metrics.rs");
}

/// One of the engine's `usize` constants (CLAUDE.md rule 9: the number lives in
/// `crates/engine/src/config.rs` alone), read off its `pub const NAME: usize = N;` line:
/// `CODE_BLOCK_MAX_LINES` (R1183004), `BUSTED_CODE_LINES` and `COMPLICATED_CODE_LINES` (R1846000).
fn read_config_usize(path: &Path, name: &str) -> usize {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let head = format!("pub const {name}: usize =");
    text.lines()
        .find_map(|line| {
            let rest = line.trim().strip_prefix(head.as_str())?;
            rest.trim().strip_suffix(';')?.trim().parse::<usize>().ok()
        })
        .unwrap_or_else(|| panic!("{}: no `pub const {name}: usize = N;` line", path.display()))
}

/// R1846000: `$OUT_DIR/card_metrics.rs`: `CODE_LINES`, every catalog entry's script's code lines,
/// and `BUSTED` and `COMPLICATED`, the ids with more than `busted_over` and `complicated_over`;
/// `LIST_READERS` (R2173000), `EXTRA_TURN_CARDS` (#3116) and `TEXT_REWRITERS` (#4609), each sorted by id
/// (`by_id` is), so the engine finds an id by binary search.
fn render_card_metrics(
    by_id: &BTreeMap<&str, &CardFile>,
    busted_over: usize,
    complicated_over: usize,
) -> String {
    let mut readers: Vec<&str> = Vec::new();
    let mut extra_turns: Vec<&str> = Vec::new();
    let mut rewriters: Vec<&str> = Vec::new();
    let counts: Vec<(&str, usize)> = by_id
        .iter()
        .map(|(id, file)| {
            let source = std::fs::read_to_string(&file.path)
                .unwrap_or_else(|e| panic!("{}: {e}", file.path.display()));
            if reads_card_lists(&source) {
                readers.push(id);
            }
            if owes_extra_turn(&source) {
                extra_turns.push(id);
            }
            if rewrites_text(&source) {
                rewriters.push(id);
            }
            (*id, code_lines(&source))
        })
        .collect();
    let mut out = String::new();
    out.push_str("// Generated by crates/cards/build.rs (R1846000). Do not edit.\n\n");
    out.push_str("/// Every catalog entry's script's code lines, by catalog id, sorted by id (R1846000).\n");
    out.push_str("pub static CODE_LINES: &[(&str, usize)] = &[\n");
    for (id, count) in &counts {
        let _ = writeln!(out, "    ({id:?}, {count}),");
    }
    out.push_str("];\n");
    for (name, over, what) in [
        ("BUSTED", busted_over, "BUSTED_CODE_LINES"),
        ("COMPLICATED", complicated_over, "COMPLICATED_CODE_LINES"),
    ] {
        let _ = writeln!(
            out,
            "\n/// The ids whose script has more code lines than `{what}` ({over}), sorted by id (R1846000)."
        );
        let _ = writeln!(out, "pub static {name}: &[&str] = &[");
        for (id, count) in &counts {
            if *count > over {
                let _ = writeln!(out, "    {id:?},");
            }
        }
        out.push_str("];\n");
    }
    out.push_str(
        "\n/// The ids whose script reads the BUSTED or complicated lists, the levels or the simple cards, sorted by id (R2173000, R5558000).\n",
    );
    out.push_str("pub static LIST_READERS: &[&str] = &[\n");
    for id in &readers {
        let _ = writeln!(out, "    {id:?},");
    }
    out.push_str("];\n");
    out.push_str(
        "\n/// The ids whose script owes an extra turn (`owes_extra_turn`), sorted by id (#3116, R846).\n",
    );
    out.push_str("pub static EXTRA_TURN_CARDS: &[&str] = &[\n");
    for id in &extra_turns {
        let _ = writeln!(out, "    {id:?},");
    }
    out.push_str("];\n");
    out.push_str(
        "\n/// The ids whose script calls a verb that rewrites a card's text (`rewrites_text`), sorted by id \
         (#4609, R4609000).\n",
    );
    out.push_str("pub static TEXT_REWRITERS: &[&str] = &[\n");
    for id in &rewriters {
        let _ = writeln!(out, "    {id:?},");
    }
    out.push_str("];\n");
    out
}

/// R1183004: `$OUT_DIR/code_blocks.rs`, `CODE_BLOCKS`: every card's `(id, code block)` but a
/// token's, sorted by id (`by_id` is), so the engine finds one by binary search.
fn render_code_blocks(
    by_id: &BTreeMap<&str, &CardFile>,
    catalog: &serde_json::Map<String, serde_json::Value>,
    max_lines: usize,
) -> String {
    let mut out = String::new();
    out.push_str("// Generated by crates/cards/build.rs (R1183004). Do not edit.\n\n");
    out.push_str("/// Every card's code block but a token's, by catalog id, sorted by id (R1183004).\n");
    out.push_str("pub static CODE_BLOCKS: &[(&str, &str)] = &[\n");
    for (id, file) in by_id {
        let Some(entry) = catalog.get(*id) else {
            continue;
        };
        if entry.get("token").and_then(|token| token.as_bool()) == Some(true) {
            continue;
        }
        let name = entry.get("name").and_then(|name| name.as_str()).unwrap_or("");
        let source =
            std::fs::read_to_string(&file.path).unwrap_or_else(|e| panic!("{}: {e}", file.path.display()));
        let block = code_block(&source, id, name, max_lines);
        let _ = writeln!(out, "    ({id:?}, {block:?}),");
    }
    out.push_str("];\n");
    out
}

/// R1183004: a card's code block — its script's lines of code as `cargo jackioh catalog loc` counts
/// them (above `#[cfg(test)]`, comments, blank lines and `use` declarations left out), less its `ID`
/// line, the first `max_lines` of them, each keeping its indentation; its own id is written `ID` and
/// its own name `???` wherever the code spells them, so the block names neither.
fn code_block(source: &str, id: &str, name: &str, max_lines: usize) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut in_use = false;
    for code in without_comments(source) {
        let trimmed = code.trim();
        // A card's tests sit below its script and are not its code.
        if trimmed.starts_with("#[cfg(test)]") {
            break;
        }
        if trimmed.is_empty() {
            continue;
        }
        if !in_use && starts_use(trimmed) {
            in_use = true;
        }
        if in_use {
            in_use = !trimmed.ends_with(';');
            continue;
        }
        if trimmed.starts_with("pub const ID") {
            continue;
        }
        let mut line = code.trim_end().replace(id, "ID");
        if !name.is_empty() {
            line = line.replace(name, "???");
        }
        lines.push(line);
        if lines.len() == max_lines {
            break;
        }
    }
    lines.join("\n")
}

/// A `use` declaration's first line, visibility included (`crates/tools`' `starts_use`).
fn starts_use(code: &str) -> bool {
    let mut rest = code;
    if let Some(after) = rest.strip_prefix("pub") {
        let after = after.trim_start();
        rest = match after.strip_prefix('(') {
            Some(inner) => match inner.find(')') {
                Some(close) => inner[close + 1..].trim_start(),
                None => return false,
            },
            None => after,
        };
    }
    rest.strip_prefix("use")
        .is_some_and(|tail| tail.is_empty() || tail.starts_with(|c: char| c.is_whitespace() || c == '{'))
}

/// `json` without the whitespace outside its strings (the header): every other character kept, in
/// order, so it parses to the same value with its keys in the same order.
fn compact_json(json: &str) -> String {
    let mut out = String::with_capacity(json.len());
    let (mut in_string, mut escaped) = (false, false);
    for c in json.chars() {
        if in_string {
            out.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
            }
        } else if c == '"' {
            in_string = true;
            out.push(c);
        } else if !matches!(c, ' ' | '\n' | '\r' | '\t') {
            out.push(c);
        }
    }
    out
}

/// A JSON file, parsed; one that cannot be read or parsed fails the build, naming it.
fn read_json(path: &Path) -> serde_json::Value {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// R767000, R388: `$OUT_DIR/history.json` (the header): every shipped version, or with
/// `from` those from `from` on, as its snapshot differs from `catalog`.
fn history_json(
    patches_dir: &Path,
    catalog: &serde_json::Map<String, serde_json::Value>,
    from: Option<&str>,
) -> String {
    let list = patches_dir.join("patches.json");
    let shipped = read_json(&list);
    let shipped = shipped
        .as_array()
        .unwrap_or_else(|| panic!("{}: not a JSON array", list.display()));
    let versions: Vec<String> = shipped
        .iter()
        .map(|patch| {
            patch
                .get("version")
                .and_then(|version| version.as_str())
                .unwrap_or_else(|| panic!("{}: an entry with no string \"version\"", list.display()))
                .to_string()
        })
        .collect();
    // R4779000: the pending fragment each version shipped from, by version, wherever `patches ship`
    // recorded it, over every version (not only the carried ones) since a kept script's key reads `order`.
    let fragments: serde_json::Map<String, serde_json::Value> = shipped
        .iter()
        .zip(&versions)
        .filter_map(|(patch, version)| {
            let stem = patch.get("fragment")?.as_str()?;
            Some((version.clone(), serde_json::Value::from(stem)))
        })
        .collect();
    let mut patches: Vec<serde_json::Value> = Vec::new();
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    let mut tables: Vec<serde_json::Value> = Vec::new();
    let mut seen_tables: BTreeMap<String, usize> = BTreeMap::new();
    let mut card_lists: Vec<serde_json::Value> = Vec::new();
    let mut seen_lists: BTreeMap<String, usize> = BTreeMap::new();
    let mut carried: Vec<serde_json::Value> = Vec::new();
    let first = from.map_or(0, |from| {
        versions
            .iter()
            .position(|version| version == from)
            .unwrap_or_else(|| panic!("BROWSER_CARRIED_FROM {from} is not in {}", list.display()))
    });
    // R5268000: each snapshot is the fold of its version's delta and every one before it, so the fold
    // starts at the first version whatever `from` is; `order.json` places every id a delta sets.
    let order_path = patches_dir.join("order.json");
    let order = read_json(&order_path);
    let order: Vec<&str> = order
        .as_array()
        .unwrap_or_else(|| panic!("{}: not a JSON array", order_path.display()))
        .iter()
        .map(|id| {
            id.as_str()
                .unwrap_or_else(|| panic!("{}: an id that is not a string", order_path.display()))
        })
        .collect();
    let placed: BTreeSet<&str> = order.iter().copied().collect();
    // R5268001: a table that did not change is kept once; each folder's `versions.json` names it.
    let win_rates = table_map(&patches_dir.join("win_rates"));
    let card_metrics = table_map(&patches_dir.join("card_metrics"));
    let mut folded = serde_json::Map::new();
    for (step, version) in versions.iter().enumerate() {
        let path = patches_dir.join("deltas").join(format!("{version}.json"));
        let delta = read_json(&path);
        if let Some(unset) = delta.get("unset").and_then(|unset| unset.as_array()) {
            for id in unset.iter().filter_map(|id| id.as_str()) {
                folded.remove(id);
            }
        }
        let set = delta
            .get("set")
            .and_then(|set| set.as_object())
            .unwrap_or_else(|| panic!("{}: no \"set\" object", path.display()));
        for (id, entry) in set {
            assert!(
                placed.contains(id.as_str()),
                "{}: \"{id}\" has no place in order.json",
                path.display()
            );
            folded.insert(id.clone(), entry.clone());
        }
        if step < first {
            continue;
        }
        // The ids in the map's own order, as when each snapshot was a file this read whole.
        let snapshot = &folded;
        let absent: Vec<&String> = catalog
            .keys()
            .filter(|id| !folded.contains_key(id.as_str()))
            .collect();
        let mut changed = serde_json::Map::new();
        for (id, old) in snapshot {
            let Some(now) = catalog.get(id) else {
                continue;
            };
            if old == now {
                continue;
            }
            let patch = def_patch(old, now)
                .unwrap_or_else(|| panic!("{}: \"{id}\" is not a JSON object", path.display()));
            let at = *seen.entry(patch.to_string()).or_insert(patches.len());
            if at == patches.len() {
                patches.push(patch);
            }
            changed.insert(id.clone(), serde_json::Value::from(at));
        }
        let mut entry = serde_json::json!({ "version": version, "absent": absent, "changed": changed });
        let table_path = table_file(&win_rates, &patches_dir.join("win_rates"), version);
        if table_path.exists() {
            let table = read_json(&table_path);
            let at = *seen_tables.entry(table.to_string()).or_insert(tables.len());
            if at == tables.len() {
                tables.push(table);
            }
            entry["winRates"] = serde_json::Value::from(at);
        }
        // R3882000: the win rates of record it shipped with (`patches/records/<version>.json`), an
        // index into the same `winRates`, which only the record reads.
        let record_path = patches_dir.join("records").join(format!("{version}.json"));
        if record_path.exists() {
            let table = read_json(&record_path);
            let at = *seen_tables.entry(table.to_string()).or_insert(tables.len());
            if at == tables.len() {
                tables.push(table);
            }
            entry["records"] = serde_json::Value::from(at);
        }
        let lists_path = table_file(&card_metrics, &patches_dir.join("card_metrics"), version);
        if lists_path.exists() {
            let lists = read_json(&lists_path);
            let at = *seen_lists.entry(lists.to_string()).or_insert(card_lists.len());
            if at == card_lists.len() {
                card_lists.push(lists);
            }
            entry["cardLists"] = serde_json::Value::from(at);
        }
        carried.push(entry);
    }
    // R1371000: the old names the version retcon renamed, which a reader of an unmarked file maps;
    // R2532000: and, by the scheme an older marked file names, the names a later retcon renamed.
    let aliases_path = patches_dir.join("aliases.json");
    let (aliases, marked) = if aliases_path.exists() {
        let file = read_json(&aliases_path);
        (
            file["aliases"].clone(),
            file.get("marked").cloned().unwrap_or(serde_json::json!({})),
        )
    } else {
        (serde_json::json!({}), serde_json::json!({}))
    };
    serde_json::json!({
        "order": versions,
        "patches": patches,
        "winRates": tables,
        "cardLists": card_lists,
        "versions": carried,
        "aliases": aliases,
        "marked": marked,
        "fragments": fragments,
    })
    .to_string()
}

/// R5268001: a table folder's `versions.json`, each version to the stem of the file holding its
/// table; none is the empty map.
fn table_map(folder: &Path) -> BTreeMap<String, String> {
    let path = folder.join("versions.json");
    if !path.exists() {
        return BTreeMap::new();
    }
    let map = read_json(&path);
    map.as_object()
        .unwrap_or_else(|| panic!("{}: not a JSON object", path.display()))
        .iter()
        .map(|(version, stem)| {
            let stem = stem
                .as_str()
                .unwrap_or_else(|| panic!("{}: \"{version}\" names no file", path.display()));
            (version.clone(), stem.to_string())
        })
        .collect()
}

/// R5268001: the file in `folder` holding `version`'s table, through `map`; a version with none
/// names a file that is not there.
fn table_file(map: &BTreeMap<String, String>, folder: &Path, version: &str) -> PathBuf {
    let stem = map.get(version).map_or(version, String::as_str);
    folder.join(format!("{stem}.json"))
}

/// R5268000: `$OUT_DIR/deltas.rs`, which only tests include (`src/snapshot_fold.rs`): `DELTAS`, each
/// shipped version's delta in `patches.json`'s order, and `ORDER`, `order.json`.
fn deltas_rs(patches_dir: &Path) -> String {
    let list = patches_dir.join("patches.json");
    let shipped = read_json(&list);
    let mut out = String::from("pub const DELTAS: &[(&str, &str)] = &[\n");
    for patch in shipped.as_array().into_iter().flatten() {
        let version = patch
            .get("version")
            .and_then(|version| version.as_str())
            .unwrap_or_else(|| panic!("{}: an entry with no string \"version\"", list.display()));
        let path = patches_dir.join("deltas").join(format!("{version}.json"));
        writeln!(
            out,
            "    ({version:?}, include_str!({:?})),",
            path.display().to_string()
        )
        .expect("a String");
    }
    let order = patches_dir.join("order.json");
    writeln!(
        out,
        "];\npub const ORDER: &str = include_str!({:?});",
        order.display().to_string()
    )
    .expect("a String");
    out
}

/// R767000: what turns `now`'s entry back into `old`'s: `old`'s top-level keys whose value differs
/// or is missing, with `old`'s value (`set`), and the keys only `now` has (`unset`). `None` when
/// either is not an object.
fn def_patch(old: &serde_json::Value, now: &serde_json::Value) -> Option<serde_json::Value> {
    let (old, now) = (old.as_object()?, now.as_object()?);
    let set: serde_json::Map<String, serde_json::Value> = old
        .iter()
        .filter(|(key, value)| now.get(*key) != Some(*value))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    let unset: Vec<&String> = now.keys().filter(|key| !old.contains_key(*key)).collect();
    Some(serde_json::json!({ "set": set, "unset": unset }))
}

/// The catalog's ids, in `catalog.json`'s order.
fn read_catalog_ids(path: &Path) -> Vec<String> {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let value: serde_json::Value =
        serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let object = value
        .as_object()
        .unwrap_or_else(|| panic!("{}: not a JSON object", path.display()));
    // serde_json without `preserve_order` sorts keys; the order is not used, only membership.
    object.keys().cloned().collect()
}

/// The `version` of `patches.json`'s last entry: the newest shipped patch (SURFACE §7.4, §11.3).
fn read_catalog_version(path: &Path) -> String {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let value: serde_json::Value =
        serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    value
        .as_array()
        .and_then(|patches| patches.last())
        .and_then(|patch| patch.get("version"))
        .and_then(|version| version.as_str())
        .unwrap_or_else(|| panic!("{}: no last entry with a string \"version\"", path.display()))
        .to_string()
}

/// Every `src/scripts/<set>/<file>.rs`, sorted by path; anything else under `src/scripts/` that is
/// a `.rs` file is a problem.
fn find_card_files(scripts_dir: &Path, problems: &mut Vec<String>) -> Vec<CardFile> {
    let mut files = Vec::new();
    if !scripts_dir.exists() {
        return files;
    }
    let mut stray = Vec::new();
    walk(scripts_dir, &mut stray);
    stray.sort();
    for path in stray {
        let relative = path.strip_prefix(scripts_dir).expect("under src/scripts");
        let parts: Vec<String> = relative
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect();
        let set = match parts.as_slice() {
            [set, _file] if is_identifier(set) => Some(set.clone()),
            _ => None,
        };
        let Some(set) = set else {
            problems.push(format!(
                "{}: a card file lives at src/scripts/<set>/<file>.rs, <set> its set's id segment with `_` between its words (`classic_plus`)",
                path.display()
            ));
            continue;
        };
        let module = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        if !is_identifier(&module) {
            problems.push(format!(
                "{}: the file name must be a Rust identifier (SURFACE §4.1: `012-1-devour.ts` → `c012_1_devour.rs`)",
                path.display()
            ));
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        match read_id(&text) {
            Some(id) => files.push(CardFile {
                set,
                module,
                path,
                id,
            }),
            None => problems.push(format!(
                "{}: no `pub const ID: &str = \"…\";` line (SURFACE §7.1)",
                path.display()
            )),
        }
    }
    files
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let entries = std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    for entry in entries {
        let path = entry.unwrap_or_else(|e| panic!("{}: {e}", dir.display())).path();
        if path.is_dir() {
            walk(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

/// The string of the file's `pub const ID: &str = "…";` line.
fn read_id(text: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let rest = line.trim().strip_prefix("pub const ID")?.trim_start();
        let rest = rest
            .strip_prefix(':')?
            .trim_start()
            .strip_prefix("&str")?
            .trim_start();
        let rest = rest.strip_prefix('=')?.trim_start().strip_prefix('"')?;
        let (id, tail) = rest.split_once('"')?;
        (tail.trim_start().starts_with(';') && !id.is_empty()).then(|| id.to_string())
    })
}

fn is_identifier(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// CLAUDE.md rule 6: where a card's file is filed, its `ID`'s set's folder and the prefix its number
/// spells: `core-051-1` → `core`, `c051_1`; `classicplus-t-ai-01` → `classic_plus`, `t_ai_01`. An id
/// spells its set's folder without the underscore (`classicplus-…`). `None` for an id whose set has no
/// folder among `folders`.
fn home_of<'a>(id: &str, folders: &[&'a str]) -> Option<(&'a str, String)> {
    let (segment, number) = id.split_once('-')?;
    let set = folders
        .iter()
        .copied()
        .find(|set| set.replace('_', "") == segment)?;
    let stem = number.replace('-', "_");
    let prefix = if number.starts_with("t-") {
        stem
    } else {
        format!("c{stem}")
    };
    Some((set, prefix))
}

/// CLAUDE.md rule 6: a card file sits in its `ID`'s set's folder, and of that set's catalog ids the
/// one with the longest prefix its name starts with is its `ID` (`c051_1_…` is #51.1's, not #51's;
/// `c025_4_mana_7_7` is #25's, as no `core-025-4` exists). The slug after the prefix is free: some
/// differ from the card's name on purpose (`core/c097_zephyrs.rs` for Zephrys). The problem, naming
/// where the file belongs, or `None` when it is filed right.
fn misfiled(file: &CardFile, catalog_ids: &[String], folders: &[&str]) -> Option<String> {
    let Some((set, prefix)) = home_of(&file.id, folders) else {
        return Some(format!(
            "{}: ID \"{}\" names no set with a folder under src/scripts/ ({})",
            file.path.display(),
            file.id,
            folders.join(", ")
        ));
    };
    let carries = |stem: &str| file.module == stem || file.module.starts_with(&format!("{stem}_"));
    let owner = catalog_ids
        .iter()
        .filter_map(|id| home_of(id, folders).map(|home| (id, home)))
        .filter(|(_, (folder, stem))| *folder == file.set && carries(stem))
        .max_by_key(|(_, (_, stem))| stem.len())
        .map(|(id, _)| id.as_str());
    (set != file.set || owner != Some(file.id.as_str())).then(|| {
        format!(
            "{}: ID \"{}\" belongs in src/scripts/{set}/, in a file named `{prefix}.rs` or `{prefix}_<slug>.rs` (CLAUDE.md rule 6)",
            file.path.display(),
            file.id
        )
    })
}

fn render(files: &[CardFile], by_id: &BTreeMap<&str, &CardFile>, folders: &[&str]) -> String {
    let mut out = String::new();
    out.push_str("// Generated by crates/cards/build.rs (SURFACE §7.4). Do not edit.\n\n");
    out.push_str("pub mod scripts {\n");
    for &set in folders {
        let _ = writeln!(out, "    pub mod {set} {{");
        for file in files.iter().filter(|file| file.set == set) {
            let _ = writeln!(
                out,
                "        #[path = {:?}]\n        pub mod {};",
                file.path.to_string_lossy(),
                file.module
            );
        }
        out.push_str("    }\n");
    }
    out.push_str("}\n\n");
    out.push_str("/// A card file's `script` (SURFACE §7.1).\n");
    out.push_str("pub type ScriptFn = fn() -> jackioh_engine::CardScripts;\n\n");
    out.push_str("/// Every card file's `(ID, script)`, sorted by `ID` (SURFACE §7.4).\n");
    out.push_str("pub static REGISTRY: &[(&str, ScriptFn)] = &[\n");
    for (id, file) in by_id {
        let _ = writeln!(
            out,
            "    ({id:?}, scripts::{}::{}::script),",
            file.set, file.module
        );
    }
    out.push_str("];\n");
    out
}
