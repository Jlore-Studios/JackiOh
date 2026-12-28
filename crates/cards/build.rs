//! The card registry, generated at compile time (SURFACE §7.4).
//!
//! Walks `src/scripts/<set>/<file>.rs` (any set folder, so a new set adds only its folder, R3114000),
//! reads each file's `pub const ID`, and writes `$OUT_DIR/registry.rs`:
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
//! R8784000: the files of `src/scripts/series/` are no cards but bodies several cards share: they become
//! `scripts::series` and join no set, and a card's count, code block and flags read its series' body as
//! its own (`code_lines::card_code`).
//!
//! It fails the build, naming the path, for a card file without `ID`, an `ID` the catalog lacks, a
//! duplicate `ID`, a misplaced or misnamed file, a file outside its `ID`'s set's folder or whose name
//! starts with another card's number (`misfiled`), or a catalog id with no file.
//!
//! `JACKIOH_CATALOG_VERSION` is the `version` of the last entry of `patches/patches.json`.
//! `$OUT_DIR/catalog.json` is `catalog.json` without inter-token whitespace (the browser module's
//! size cap, `apps/web/src/wasm/size.test.ts`).
//!
//! R767000, R388: `$OUT_DIR/history.json` holds
//! `{ order, versions, cards, aliases, marked, fragments }` for replays and `GET /api/catalog/:version`.
//! `order` is every shipped version, oldest first; each of `versions` has indexes into
//! `history_win_rates.json` for its win-rate table (R1329000) and its records (`records`, R3882000) and
//! into `history_card_lists.json` for its BUSTED and complicated lists (R2173000). `cards` holds, for each
//! catalog id a snapshot (the fold of `patches/deltas/`, R5268000) lacks or holds differently, the places
//! where that changes: `[[at, place], …]`, `at` into `versions`, and `place`, which holds until the next, an
//! index into `history_patches.json`, `null` for `catalog.json`'s own entry or `ABSENT` for no entry. A card
//! no version changes adds nothing, so the file grows with the changes, not with cards times versions.
//! Each patch is `{ set, unset }`: the snapshot's top-level keys
//! whose value differs, and the keys only `catalog.json` has. R4779000: `fragments` holds, by version,
//! the stem of the pending fragment `patches ship` recorded, which a kept script's key names. `aliases` and
//! `marked` are the version retcon's maps (R1371000, R2532000).
//! `src/history.rs` reads each file on its own, the first time something in it is asked for.
//!
//! The browser's module (`wasm32`) carries only the versions from `BROWSER_CARRIED_FROM` on: it folds
//! only practice games, with the setup the worker keeps from those builds.
//!
//! R1183004: `$OUT_DIR/code_blocks.rs` holds every non-token card's code block, cut to the engine's
//! `CODE_BLOCK_MAX_LINES`, read off `crates/engine/src/config.rs` (CLAUDE.md rule 9).
//!
//! R1846000: `$OUT_DIR/card_metrics.rs` holds `CODE_LINES` (every script's code lines above its
//! `#[cfg(test)]`, tokens included) and `BUSTED` / `COMPLICATED` (over the engine's
//! `BUSTED_CODE_LINES` / `COMPLICATED_CODE_LINES`), sorted by id and recomputed every build. Also
//! `LIST_READERS`, the ids whose script reads the card lists or simple cards (`reads_card_lists`,
//! R2173000, R5558000), which the golden binary keeps its logs free of (R1846003); `EXTRA_TURN_CARDS`
//! (`owes_extra_turn`, #3116), for the AI's hand prices (R846); `TEXT_REWRITERS`
//! (`rewrites_text`, #4609), which the cross test plays at Immutable cards; and `LUCK_ROLLERS` (R7768001).
//!
//! A build script may read files although `clippy.toml` bans it: data reaches a pure crate at
//! compile time (SURFACE §3).
#![expect(
    clippy::disallowed_methods,
    reason = "a build script runs at compile time, where data may reach a pure crate (SURFACE §3)"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

// R1846000, R2173000: the code-line counter, shared with `jackioh_cards::code_lines` and the tools,
// so both count alike.
#[expect(
    dead_code,
    reason = "the build reads some of the counter; the crate and the tools read the rest"
)]
#[path = "src/code_lines.rs"]
mod code_lines;
use code_lines::{
    CardCode, SERIES_FOLDER, card_code, code_lines, owes_extra_turn, reads_card_lists, rewrites_text,
    rolls_with_luck, without_comments,
};

/// One card file: its set's folder under `src/scripts/` (SURFACE §4.1), module name, absolute path
/// `ID` and code (R8784000). Folders are read off the disk (R3114000), an unshipped set's too (R1420): a set's
/// folder is its id segment with `_` between words, which `home_of` holds every `ID` to.
struct CardFile {
    set: String,
    module: String,
    path: PathBuf,
    id: String,
    code: CardCode,
}

/// R8784000: one file of `src/scripts/series/`: its path and its text.
struct SeriesFile {
    path: PathBuf,
    text: String,
}

/// R767000: the oldest version the browser's module carries (the header). The worker kept no setup
/// before v0.3.7b's builds; carrying every version would add about 30 KB gzipped (cap in
/// `apps/web/src/wasm/size.test.ts`).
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
    let series = find_series(&scripts_dir.join(SERIES_FOLDER), &mut problems);
    let files = find_card_files(&scripts_dir, &series, &mut problems);
    let mut folders: Vec<&str> = files.iter().map(|file| file.set.as_str()).collect();
    folders.sort_unstable();
    folders.dedup();

    // Every ID names a catalog card, in its set's folder under its number; no two files share one.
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
    std::fs::write(
        out_dir.join("registry.rs"),
        render(&files, &by_id, &folders, &series),
    )
    .expect("write registry.rs");
    let catalog_text =
        std::fs::read_to_string(&catalog_path).unwrap_or_else(|e| panic!("{}: {e}", catalog_path.display()));
    std::fs::write(out_dir.join("catalog.json"), compact_json(&catalog_text)).expect("write catalog.json");
    let catalog = read_json(&catalog_path);
    let catalog = catalog
        .as_object()
        .unwrap_or_else(|| panic!("{}: not a JSON object", catalog_path.display()));
    let browser = std::env::var("CARGO_CFG_TARGET_ARCH").is_ok_and(|arch| arch == "wasm32");
    for (name, value) in history_files(&patches_dir, catalog, browser.then_some(BROWSER_CARRIED_FROM)) {
        std::fs::write(out_dir.join(name), value.to_string()).unwrap_or_else(|e| panic!("write {name}: {e}"));
    }
    std::fs::write(out_dir.join("deltas.rs"), deltas_rs(&patches_dir)).expect("write deltas.rs");

    // R1183004: every card's code block.
    let config_path = manifest.join("..").join("engine").join("src").join("config.rs");
    println!("cargo:rerun-if-changed={}", config_path.display());
    let max_lines = read_config_usize(&config_path, "CODE_BLOCK_MAX_LINES");
    std::fs::write(
        out_dir.join("code_blocks.rs"),
        render_code_blocks(&by_id, catalog, max_lines),
    )
    .expect("write code_blocks.rs");

    // R1846000: code lines, and the BUSTED and complicated cards.
    let busted_over = read_config_usize(&config_path, "BUSTED_CODE_LINES");
    let complicated_over = read_config_usize(&config_path, "COMPLICATED_CODE_LINES");
    std::fs::write(
        out_dir.join("card_metrics.rs"),
        render_card_metrics(&by_id, busted_over, complicated_over),
    )
    .expect("write card_metrics.rs");
}

/// One of the engine's `usize` constants, read off its `pub const NAME: usize = N;` line (rule 9):
/// `CODE_BLOCK_MAX_LINES` (R1183004), `BUSTED_CODE_LINES`, `COMPLICATED_CODE_LINES` (R1846000).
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

/// R1846000: `$OUT_DIR/card_metrics.rs` (the header): `CODE_LINES`, `BUSTED`, `COMPLICATED`,
/// `LIST_READERS` (R2173000), `EXTRA_TURN_CARDS` (#3116), `TEXT_REWRITERS` (#4609) and `LUCK_ROLLERS`
/// (R7768001), each sorted
/// by id (`by_id` is) for binary search.
fn render_card_metrics(
    by_id: &BTreeMap<&str, &CardFile>,
    busted_over: usize,
    complicated_over: usize,
) -> String {
    let mut readers: Vec<&str> = Vec::new();
    let mut extra_turns: Vec<&str> = Vec::new();
    let mut rewriters: Vec<&str> = Vec::new();
    let mut luck_rollers: Vec<&str> = Vec::new();
    let counts: Vec<(&str, usize)> = by_id
        .iter()
        .map(|(id, file)| {
            let source = &file.code.flagged;
            if reads_card_lists(source) {
                readers.push(id);
            }
            if owes_extra_turn(source) {
                extra_turns.push(id);
            }
            if rewrites_text(source) {
                rewriters.push(id);
            }
            if rolls_with_luck(source) {
                luck_rollers.push(id);
            }
            (*id, code_lines(&file.code.body))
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
    out.push_str(
        "\n/// The ids whose script rolls with its card's luck (`rolls_with_luck`), sorted by id (R7768001).\n",
    );
    out.push_str("pub static LUCK_ROLLERS: &[&str] = &[\n");
    for id in &luck_rollers {
        let _ = writeln!(out, "    {id:?},");
    }
    out.push_str("];\n");
    out
}

/// R1183004: `$OUT_DIR/code_blocks.rs`, `(id, code block)` sorted by id, tokens left out.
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
        let block = code_block(&file.code.body, id, name, max_lines);
        let _ = writeln!(out, "    ({id:?}, {block:?}),");
    }
    out.push_str("];\n");
    out
}

/// R1183004: a card's code block: its code lines as `cargo jackioh catalog loc` counts them, less
/// its `ID` line, the first `max_lines`, indented; its own id is written `ID`, its name `???`.
fn code_block(source: &str, id: &str, name: &str, max_lines: usize) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut in_use = false;
    for code in without_comments(source) {
        let trimmed = code.trim();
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

/// `json` without the whitespace outside its strings (the header); keys keep their order.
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

fn read_json(path: &Path) -> serde_json::Value {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// `history.json`'s place of a card its version lacks (the header).
const ABSENT: i64 = -1;

/// R767000: `$OUT_DIR/history.json` and the tables it indexes (the header), from `from` on when given.
fn history_files(
    patches_dir: &Path,
    catalog: &serde_json::Map<String, serde_json::Value>,
    from: Option<&str>,
) -> [(&'static str, serde_json::Value); 4] {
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
    // R4779000: each version's pending fragment, over every version: a kept script's key reads `order`.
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
    let mut cards: BTreeMap<&str, Vec<(usize, Option<i64>)>> = BTreeMap::new();
    let first = from.map_or(0, |from| {
        versions
            .iter()
            .position(|version| version == from)
            .unwrap_or_else(|| panic!("BROWSER_CARRIED_FROM {from} is not in {}", list.display()))
    });
    // R5268000: each snapshot folds from the first version whatever `from` is; `order.json` places ids.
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
    // The ids whose entry may have moved since the last carried version: every one before the first.
    let mut moved: BTreeSet<&str> = catalog.keys().map(String::as_str).collect();
    for (step, version) in versions.iter().enumerate() {
        let path = patches_dir.join("deltas").join(format!("{version}.json"));
        let delta = read_json(&path);
        if let Some(unset) = delta.get("unset").and_then(|unset| unset.as_array()) {
            for id in unset.iter().filter_map(|id| id.as_str()) {
                folded.remove(id);
                moved.extend(catalog.get_key_value(id).map(|(id, _)| id.as_str()));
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
            moved.extend(catalog.get_key_value(id).map(|(id, _)| id.as_str()));
        }
        if step < first {
            continue;
        }
        for id in std::mem::take(&mut moved) {
            let now = &catalog[id];
            let place = match folded.get(id) {
                None => Some(ABSENT),
                Some(old) if alike(old, now) => None,
                Some(old) => {
                    let patch = def_patch(old, now)
                        .unwrap_or_else(|| panic!("{}: \"{id}\" is not a JSON object", path.display()));
                    let at = *seen.entry(patch.to_string()).or_insert(patches.len());
                    if at == patches.len() {
                        patches.push(patch);
                    }
                    Some(i64::try_from(at).expect("a patch's index"))
                }
            };
            // Before its first place a card stands as `catalog.json` has it.
            let places = cards.entry(id).or_default();
            if places.last().and_then(|&(_, last)| last) != place {
                places.push((carried.len(), place));
            }
        }
        let mut entry = serde_json::json!({ "version": version });
        let table_path = table_file(&win_rates, &patches_dir.join("win_rates"), version);
        if table_path.exists() {
            let table = read_json(&table_path);
            let at = *seen_tables.entry(table.to_string()).or_insert(tables.len());
            if at == tables.len() {
                tables.push(table);
            }
            entry["winRates"] = serde_json::Value::from(at);
        }
        // R3882000: the win rates of record, an index into `winRates`.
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
    // R1371000: old names the version retcon renamed; R2532000: names a later retcon renamed, by scheme.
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
    cards.retain(|_, places| !places.is_empty());
    let history = serde_json::json!({
        "order": versions,
        "versions": carried,
        "cards": cards,
        "aliases": aliases,
        "marked": marked,
        "fragments": fragments,
    });
    [
        ("history.json", history),
        ("history_patches.json", patches.into()),
        ("history_win_rates.json", tables.into()),
        ("history_card_lists.json", card_lists.into()),
    ]
}

/// R5268001: a table folder's `versions.json`, version to file stem; none is empty.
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

/// R5268001: `version`'s table file in `folder`, through `map`.
fn table_file(map: &BTreeMap<String, String>, folder: &Path, version: &str) -> PathBuf {
    let stem = map.get(version).map_or(version, String::as_str);
    folder.join(format!("{stem}.json"))
}

/// R5268000: `$OUT_DIR/deltas.rs`, test-only (`src/snapshot_fold.rs`): `DELTAS` and `ORDER`.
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

/// R767000: whether two entries, or two values of one key, are equal, `grants` in the same order
/// included: `==` ignores key order, and `grants` is the one map a `CardDef` keeps in order.
fn alike(a: &serde_json::Value, b: &serde_json::Value) -> bool {
    let grants = |value: &serde_json::Value| {
        [
            value.get("grants"),
            value.pointer("/base/grants"),
            value.pointer("/radiant/grants"),
        ]
        .map(|grants| grants.map(ToString::to_string))
    };
    a == b && grants(a) == grants(b)
}

/// R767000: what turns `now` into `old`: `old`'s differing or missing keys (`set`), the keys only
/// `now` has (`unset`); `None` if either is not an object.
fn def_patch(old: &serde_json::Value, now: &serde_json::Value) -> Option<serde_json::Value> {
    let (old, now) = (old.as_object()?, now.as_object()?);
    let set: serde_json::Map<String, serde_json::Value> = old
        .iter()
        .filter(|(key, value)| now.get(*key).is_none_or(|held| !alike(held, value)))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    let unset: Vec<&String> = now.keys().filter(|key| !old.contains_key(*key)).collect();
    Some(serde_json::json!({ "set": set, "unset": unset }))
}

fn read_catalog_ids(path: &Path) -> Vec<String> {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let value: serde_json::Value =
        serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let object = value
        .as_object()
        .unwrap_or_else(|| panic!("{}: not a JSON object", path.display()));
    // The order is not used, only membership.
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
/// a `.rs` file is a problem, `series`' own files aside (R8784000).
fn find_card_files(
    scripts_dir: &Path,
    series: &BTreeMap<String, SeriesFile>,
    problems: &mut Vec<String>,
) -> Vec<CardFile> {
    let bodies: BTreeMap<String, String> = series
        .iter()
        .map(|(module, file)| (module.clone(), file.text.clone()))
        .collect();
    let mut files = Vec::new();
    if !scripts_dir.exists() {
        return files;
    }
    let mut stray = Vec::new();
    walk(scripts_dir, &mut stray);
    stray.retain(|path| !path.starts_with(scripts_dir.join(SERIES_FOLDER)));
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
            Some(id) => match card_code(&text, &bodies) {
                Ok(code) => files.push(CardFile {
                    set,
                    module,
                    path,
                    id,
                    code,
                }),
                Err(problem) => problems.push(format!("{}: {problem}", path.display())),
            },
            None => problems.push(format!(
                "{}: no `pub const ID: &str = \"…\";` line (SURFACE §7.1)",
                path.display()
            )),
        }
    }
    files
}

/// R8784000: every `src/scripts/series/<name>.rs` by its module name. One that claims an `ID`, names
/// another series or sits in a folder below is a problem.
fn find_series(dir: &Path, problems: &mut Vec<String>) -> BTreeMap<String, SeriesFile> {
    let mut series = BTreeMap::new();
    let mut paths = Vec::new();
    if dir.exists() {
        walk(dir, &mut paths);
    }
    for path in paths {
        let module = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        if path.parent() != Some(dir)
            || !is_identifier(&module)
            || read_id(&text).is_some()
            || code_lines::series_of(&text) != Ok(None)
        {
            problems.push(format!(
                "{}: a series file is src/scripts/{SERIES_FOLDER}/<name>.rs, with no `ID` and no other series in it (R8784000)",
                path.display()
            ));
            continue;
        }
        series.insert(module, SeriesFile { path, text });
    }
    series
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

/// CLAUDE.md rule 6: an id's home, its set's folder and number prefix: `core-051-1` → `core`,
/// `c051_1`. `None` when no folder in `folders` fits.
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

/// CLAUDE.md rule 6: a file sits in its `ID`'s set's folder, and its `ID` is that set's catalog id
/// with the longest prefix its name starts with (`c051_1_…` is #51.1's). The slug is free. The
/// problem, or `None` when filed right.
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

fn render(
    files: &[CardFile],
    by_id: &BTreeMap<&str, &CardFile>,
    folders: &[&str],
    series: &BTreeMap<String, SeriesFile>,
) -> String {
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
    let _ = writeln!(out, "    pub mod {SERIES_FOLDER} {{");
    for (module, file) in series {
        let _ = writeln!(
            out,
            "        #[path = {:?}]\n        pub mod {module};",
            file.path.to_string_lossy()
        );
    }
    out.push_str("    }\n");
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
