//! The checks of the repository's own files that need the built `jackioh` or the AI's lists. The rest of
//! the repository's scans compile no game crate and live in `crates/scans` (#9544):
//!
//!  - README (#1720): `crates/tools/README.md`'s command table is the built `jackioh`'s clap surface;
//!  - Help (#8494): each top-level line of `jackioh -h` names its command's subcommands;
//!  - Layout (R5289000): `jackioh format-json --check` passes on the tree and fails on a two-space copy;
//!  - Comments (#5312): `jackioh comments check`, the bots' gate, passes on the tree;
//!  - Held effects (R9127000): every card script whose live code calls `for_rest_of_game`, and each Call to
//!    Chaos whose engine entry does, is in exactly one of the AI's `AI_HELD_EFFECT_CARDS` and
//!    `HELD_EFFECT_WAIVED` (`crates/ai/src/config.rs`), and neither list names any other card.
//!
//! CI's `rust (checks)` runs the layout and the density on every change past the skip list, on the build it
//! already has, so a change no crate reads compiles nothing for them.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;

use jackioh_scans::{is_identifier, rust_sources, without_line_comments, without_test_items};
use serde_json::Value;

#[path = "support.rs"]
pub mod support;

use support::{jackioh, scratch};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Commands that parse their own arguments: clap sees one trailing list, so the words and flags a
/// row gives after the command's name are its parser's to check.
const HAND_PARSED: &[&str] = &["patches"];

const RECORD_PER_LINE_FILES: &[&str] = &[
    "crates/cards/catalog.json",
    "crates/cards/chinese.json",
    "crates/cards/flavour.json",
    "crates/cards/patches/patches.json",
    "crates/cards/patches/technical.json",
    "crates/cards/patches/index.json",
    "analysis/fixtures/dev-40.report.json",
    "apps/web/src/audio/voice-manifest.json",
];

const RECORD_PER_LINE_FOLDERS: &[&str] = &[
    "crates/cards/patches/deltas",
    "crates/cards/patches/records",
    "crates/cards/patches/win_rates",
    "crates/cards/patches/card_metrics",
];

const CARD_SCRIPTS: &str = "crates/cards/src/scripts";

const CARD_SCRIPT_FILES: usize = 700;

/// R9127000: the engine files whose live code starts a rest-of-game effect, with the card whose entry each
/// is; `effects/delay.rs` defines the verb.
const HELD_EFFECT_ENGINE_STARTERS: &[(&str, Option<&str>)] = &[
    ("crates/engine/src/effects/delay.rs", None),
    (
        "crates/engine/src/subsystems/call_to_chaos_meditative.rs",
        Some("meditative-095"),
    ),
    (
        "crates/engine/src/subsystems/call_to_chaos_scape.rs",
        Some("stinkyscape-151"),
    ),
    (
        "crates/engine/src/subsystems/call_to_chaos_training_grounds.rs",
        Some("traininggrounds-039"),
    ),
];

struct CliFlag {
    name: String,
    takes_value: bool,
    values: Vec<String>,
}

#[derive(Default)]
struct CliCommand {
    subcommands: Vec<String>,
    flags: Vec<CliFlag>,
}

fn cli_command(help: &str) -> CliCommand {
    let mut command = CliCommand::default();
    let mut section = "";
    for line in help.lines() {
        if !line.starts_with(' ') {
            section = line;
            continue;
        }
        let entry = line.trim_start();
        match section {
            "Commands:" if line.len() - entry.len() == 2 => {
                let name = entry.split_whitespace().next().unwrap_or_default();
                if name != "help" {
                    command.subcommands.push(name.to_string());
                }
            }
            "Options:" if entry.starts_with('-') => {
                let spec = entry.split("  ").next().unwrap_or_default();
                let values: Vec<String> = line
                    .split_once("[possible values: ")
                    .and_then(|(_, rest)| rest.split_once(']'))
                    .map(|(list, _)| list.split(", ").map(str::to_string).collect())
                    .unwrap_or_default();
                for word in spec.split([' ', ',']) {
                    if let Some(name) = word.strip_prefix("--")
                        && !matches!(name, "help" | "version")
                    {
                        command.flags.push(CliFlag {
                            name: name.to_string(),
                            takes_value: spec.contains('<'),
                            values: values.clone(),
                        });
                    }
                }
            }
            _ => {}
        }
    }
    command
}

fn cli_tree() -> BTreeMap<Vec<String>, CliCommand> {
    let mut tree = BTreeMap::new();
    let mut next: Vec<Vec<String>> = vec![Vec::new()];
    while let Some(path) = next.pop() {
        let mut args: Vec<&str> = path.iter().map(String::as_str).collect();
        args.push("-h");
        let out = jackioh(&args);
        assert!(
            out.status.success(),
            "jackioh {} -h: {}",
            path.join(" "),
            String::from_utf8_lossy(&out.stderr)
        );
        let command = cli_command(&String::from_utf8_lossy(&out.stdout));
        for name in &command.subcommands {
            next.push([path.clone(), vec![name.clone()]].concat());
        }
        tree.insert(path, command);
    }
    tree
}

fn table_usages(readme: &str) -> Vec<String> {
    readme
        .lines()
        .skip_while(|line| !line.starts_with("| Command |"))
        .skip(2)
        .take_while(|line| line.starts_with('|'))
        .flat_map(|row| {
            let cells = &row[1..];
            let end = cells
                .match_indices('|')
                .map(|(at, _)| at)
                .find(|&at| !cells[..at].ends_with('\\'))
                .unwrap_or(cells.len());
            cells[..end]
                .split('`')
                .skip(1)
                .step_by(2)
                .map(|usage| usage.replace("\\|", "|"))
                .collect::<Vec<_>>()
        })
        .collect()
}

fn is_command_word(token: &str) -> bool {
    token.starts_with(|c: char| c.is_ascii_lowercase())
        && token
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Where the table and the CLI disagree (#1720). Each usage is read as clap reads a command line: a
/// subcommand word descends, a `--flag` must be the reached command's, and the word after a valued
/// flag must be one of its possible values when clap lists them. Every command, flag and possible
/// value of the CLI must be named by some usage.
fn table_drift(usages: &[String], tree: &BTreeMap<Vec<String>, CliCommand>) -> Vec<String> {
    let shown = |path: &[String]| {
        if path.is_empty() {
            "jackioh".to_string()
        } else {
            format!("jackioh {}", path.join(" "))
        }
    };
    let hand_parsed = |path: &[String]| {
        path.first()
            .is_some_and(|name| HAND_PARSED.contains(&name.as_str()))
    };
    let mut problems = Vec::new();
    let mut reached: BTreeSet<Vec<String>> = BTreeSet::from([Vec::new()]);
    let mut named: BTreeSet<(Vec<String>, String)> = BTreeSet::new();
    for usage in usages {
        let mut path: Vec<String> = Vec::new();
        let mut value_of: Option<&CliFlag> = None;
        for word in usage.split_whitespace() {
            if hand_parsed(&path) {
                break;
            }
            let command = &tree[&path];
            let token = word.trim_matches(|c| matches!(c, '[' | ']' | '(' | ')' | '…'));
            if let Some(flag) = token.strip_prefix("--") {
                let name: String = flag
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '-')
                    .collect();
                value_of = command.flags.iter().find(|known| known.name == name);
                match value_of {
                    Some(_) => {
                        named.insert((path.clone(), name));
                    }
                    None => problems.push(format!("`{usage}`: `{}` has no --{name}", shown(&path))),
                }
                value_of = value_of.filter(|known| known.takes_value);
            } else if let Some(flag) = value_of.take() {
                for value in token.split('|').filter(|_| !flag.values.is_empty()) {
                    if flag.values.iter().any(|known| known == value) {
                        named.insert((path.clone(), format!("{}={value}", flag.name)));
                    } else {
                        problems.push(format!(
                            "`{usage}`: --{} takes no `{value}` (its values: {})",
                            flag.name,
                            flag.values.join(", ")
                        ));
                    }
                }
            } else if !command.subcommands.is_empty() && is_command_word(token) {
                if !command.subcommands.iter().any(|known| known == token) {
                    problems.push(format!(
                        "`{usage}`: `{}` has no subcommand `{token}`",
                        shown(&path)
                    ));
                    break;
                }
                path.push(token.to_string());
                reached.insert(path.clone());
            }
        }
    }
    for (path, command) in tree {
        if !reached.contains(path) {
            problems.push(format!("`{}` is in no row of the table", shown(path)));
        }
        if hand_parsed(path) {
            continue;
        }
        for flag in &command.flags {
            if !named.contains(&(path.clone(), flag.name.clone())) {
                problems.push(format!(
                    "`{} --{}` is in no row of the table",
                    shown(path),
                    flag.name
                ));
            }
            for value in &flag.values {
                if !named.contains(&(path.clone(), format!("{}={value}", flag.name))) {
                    problems.push(format!(
                        "`{} --{} {value}` is in no row of the table",
                        shown(path),
                        flag.name
                    ));
                }
            }
        }
    }
    problems
}

#[test]
fn readme_the_command_table_is_the_clis() {
    let tree = cli_tree();
    let commands = tree[&Vec::new()].subcommands.len();
    assert!(
        commands > 15,
        "only {commands} commands read off `jackioh -h`; clap's help format changed"
    );
    assert!(
        tree[&vec!["arena".to_string()]]
            .flags
            .iter()
            .any(|flag| flag.name == "set" && !flag.values.is_empty()),
        "no possible values read off `jackioh arena -h`; clap's help format changed"
    );
    for name in HAND_PARSED {
        let command = &tree[&vec![name.to_string()]];
        assert!(
            command.subcommands.is_empty() && command.flags.is_empty(),
            "`jackioh {name}` now has clap subcommands or flags: take it off HAND_PARSED so its rows are checked"
        );
    }
    let readme = fs::read_to_string(repo().join("crates/tools/README.md")).expect("the tools README");
    let usages = table_usages(&readme);
    assert!(
        usages.len() > 30,
        "only {} usages read off crates/tools/README.md's command table; its shape changed",
        usages.len()
    );
    let problems = table_drift(&usages, &tree);
    assert!(
        problems.is_empty(),
        "crates/tools/README.md's command table and `jackioh` disagree (#1720): fix the row, or the CLI: {problems:#?}"
    );
}

/// One top-level `Commands:` entry of `jackioh -h`: its command and its description, with
/// wrapped continuation lines joined (#8494).
fn top_level_entries(help: &str) -> Vec<(String, String)> {
    let mut entries = Vec::new();
    let mut section = "";
    for line in help.lines() {
        if !line.starts_with(' ') {
            section = line;
            continue;
        }
        if section != "Commands:" {
            continue;
        }
        let trimmed = line.trim_start();
        if line.len() - trimmed.len() == 2 {
            let name = trimmed.split_whitespace().next().unwrap_or_default().to_string();
            entries.push((name, trimmed.to_string()));
        } else if let Some((_, text)) = entries.last_mut() {
            text.push(' ');
            text.push_str(trimmed);
        }
    }
    entries
}

/// Each `<command> <word>` the help names: the word after `<command> `, leaving out placeholders.
fn help_command_words(help: &str, command: &str) -> Vec<String> {
    let prefix = format!("{command} ");
    let mut words = Vec::new();
    for chunk in help.split(&prefix).skip(1) {
        let token = chunk.split_whitespace().next().unwrap_or_default();
        if token.contains(['<', '>', '"', '\'']) {
            continue;
        }
        let word = token.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '-');
        if is_command_word(word) && !words.iter().any(|known| known == word) {
            words.push(word.to_string());
        }
    }
    words.sort();
    words
}

/// Every top-level line of `jackioh -h` names each of its subcommands as `<command> <subcommand>`,
/// and `patches`' line names every word of `jackioh patches --help` (#8494).
#[test]
fn help_names_every_subcommand() {
    let tree = cli_tree();
    let top = &tree[&Vec::new()];
    assert!(
        !tree.is_empty() && top.subcommands.len() > 15,
        "no CLI tree read off `jackioh -h`; clap's help format changed"
    );
    let out = jackioh(&["-h"]);
    assert!(
        out.status.success(),
        "jackioh -h: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let entries = top_level_entries(&String::from_utf8_lossy(&out.stdout));
    assert!(
        entries.len() > 15,
        "only {} top-level entries read off `jackioh -h`; clap's help format changed",
        entries.len()
    );
    let by_name: BTreeMap<&str, &str> = entries
        .iter()
        .map(|(name, text)| (name.as_str(), text.as_str()))
        .collect();
    for (path, command) in &tree {
        if path.len() != 1 {
            continue;
        }
        let name = path[0].as_str();
        if HAND_PARSED.contains(&name) || command.subcommands.is_empty() {
            continue;
        }
        let entry = by_name
            .get(name)
            .unwrap_or_else(|| panic!("`jackioh {name}` is in the CLI but has no top-level help line"));
        for sub in &command.subcommands {
            assert!(
                entry.contains(&format!("{name} {sub}")),
                "`jackioh -h`'s `{name}` line names no `{name} {sub}` (#8494)"
            );
        }
    }
    let entry = by_name.get("patches").expect("no `patches` top-level line");
    let out = jackioh(&["patches", "--help"]);
    assert!(
        out.status.success(),
        "jackioh patches --help: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let words = help_command_words(&String::from_utf8_lossy(&out.stdout), "patches");
    assert!(
        !words.is_empty(),
        "no command words read off `jackioh patches --help`; its format changed"
    );
    for word in &words {
        assert!(
            entry.contains(&format!("patches {word}")),
            "`jackioh -h`'s `patches` line names no `patches {word}` (#8494)"
        );
    }
    for word in help_command_words(entry, "patches") {
        assert!(
            words.contains(&word),
            "`jackioh -h`'s `patches` line names `patches {word}`, which `patches --help` does not"
        );
    }
}

#[test]
fn readme_the_drift_check_finds_each_disagreement() {
    let root = cli_command(
        "Tools\n\nUsage: jackioh <COMMAND>\n\nCommands:\n  run      Run it\n  patches  Its own parser\n  help     Print this message or the help of the given subcommand(s)\n\nOptions:\n  -h, --help     Print help\n  -V, --version  Print version\n",
    );
    assert_eq!(root.subcommands, ["run", "patches"]);
    assert!(root.flags.is_empty());
    let run = cli_command(
        "Run it\n\nUsage: jackioh run [OPTIONS] --lane <LANE> [FILES]...\n\nArguments:\n  [FILES]...  The files\n\nOptions:\n      --lane <LANE>  The lane [default: a] [possible values: a, b, c]\n      --dry-run      Write nothing\n  -h, --help         Print help\n",
    );
    let flags: Vec<_> = run
        .flags
        .iter()
        .map(|f| (f.name.as_str(), f.takes_value, f.values.clone()))
        .collect();
    assert_eq!(
        flags,
        [
            (
                "lane",
                true,
                vec!["a".to_string(), "b".to_string(), "c".to_string()]
            ),
            ("dry-run", false, Vec::new())
        ]
    );
    let tree = BTreeMap::from([
        (Vec::new(), root),
        (vec!["run".to_string()], run),
        (vec!["patches".to_string()], CliCommand::default()),
    ]);
    let drift = |rows: &str| {
        let readme = format!("# x\n\n| Command | Module | Does |\n| --- | --- | --- |\n{rows}\n\nAfter.\n");
        table_drift(&table_usages(&readme), &tree)
    };
    let row = "| `run --lane a\\|b\\|c [--dry-run] <files>…`, `patches retcon [--any]` | `run.rs` | `run --gone`, in prose, is not read |";
    let readme = format!("| Command | Module | Does |\n| --- | --- | --- |\n{row}\n");
    assert_eq!(
        table_usages(&readme),
        ["run --lane a|b|c [--dry-run] <files>…", "patches retcon [--any]"]
    );
    assert_eq!(drift(row), Vec::<String>::new());
    assert_eq!(
        drift(&row.replace("a\\|b\\|c", "a\\|b")),
        ["`jackioh run --lane c` is in no row of the table"]
    );
    assert_eq!(
        drift(&row.replace("a\\|b\\|c", "a\\|b\\|c\\|d")),
        ["`run --lane a|b|c|d [--dry-run] <files>…`: --lane takes no `d` (its values: a, b, c)"]
    );
    assert_eq!(
        drift(&row.replace(" [--dry-run]", "")),
        ["`jackioh run --dry-run` is in no row of the table"]
    );
    assert_eq!(
        drift(&row.replace("[--dry-run]", "[--dry-run] [--gone]")),
        ["`run --lane a|b|c [--dry-run] [--gone] <files>…`: `jackioh run` has no --gone"]
    );
    assert_eq!(
        drift(&row.replace("`patches retcon [--any]`", "`patches`, `walk`")),
        ["`walk`: `jackioh` has no subcommand `walk`"]
    );
    assert_eq!(
        drift(&row.replace("`patches retcon [--any]`", "`run`")),
        ["`jackioh patches` is in no row of the table"]
    );
}

fn format_json_check(root: &Path) -> Output {
    let root = root.to_str().expect("a UTF-8 path");
    jackioh(&["format-json", "--check", "--root", root])
}

#[test]
fn r5289000_format_json_check_passes_on_the_tree_and_fails_on_a_two_space_copy() {
    let root = repo();
    let tree = format_json_check(&root);
    assert!(
        tree.status.success(),
        "the card data JSON is not laid out a record per line (R5289000): run `cargo jackioh format-json`\n{}{}",
        String::from_utf8_lossy(&tree.stdout),
        String::from_utf8_lossy(&tree.stderr)
    );

    let copy = scratch("format-json", "two-space");
    let mut copied: Vec<String> = RECORD_PER_LINE_FILES.iter().map(|rel| rel.to_string()).collect();
    for folder in RECORD_PER_LINE_FOLDERS {
        let mut tables: Vec<String> = fs::read_dir(root.join(folder))
            .unwrap_or_else(|error| panic!("{folder}: {error}"))
            .map(|entry| entry.expect("an entry").file_name().to_string_lossy().to_string())
            .filter(|name| name.ends_with(".json") && name != "versions.json")
            .collect();
        tables.sort();
        let first = tables
            .first()
            .unwrap_or_else(|| panic!("{folder} holds no table"));
        copied.push(format!("{folder}/{first}"));
    }
    for rel in &copied {
        let text = fs::read_to_string(root.join(rel)).unwrap_or_else(|error| panic!("{rel}: {error}"));
        let value: Value = serde_json::from_str(&text).unwrap_or_else(|error| panic!("{rel}: {error}"));
        let path = copy.join(rel);
        fs::create_dir_all(path.parent().expect("a parent")).expect("its directory");
        fs::write(
            &path,
            format!("{}\n", serde_json::to_string_pretty(&value).expect("JSON")),
        )
        .expect("the two-space copy");
    }
    let out = format_json_check(&copy);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        !out.status.success(),
        "format-json --check passed two-space copies:\n{stdout}"
    );
    let named: BTreeSet<&str> = stdout
        .lines()
        .filter_map(|line| line.strip_prefix("not a record per line: "))
        .collect();
    let expected: BTreeSet<&str> = copied.iter().map(String::as_str).collect();
    assert_eq!(named, expected, "{stdout}");
}

/// The ratchet (#5312) is `comments check`, the bots' gate before they push: one rule, held here on the tree
/// and in `comments.rs`'s tests on its cases.
#[test]
fn comments_density_stays_under_each_ceiling() {
    let out = jackioh(&["comments", "check"]);
    assert!(
        out.status.success(),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

/// Whether `text`'s live code (no comment, no `#[cfg(test)]` item) calls `for_rest_of_game`.
fn starts_held_effect(text: &str) -> bool {
    let live = without_test_items(&without_line_comments(text));
    live.match_indices("for_rest_of_game").any(|(at, name)| {
        !live[..at].chars().next_back().is_some_and(is_identifier)
            && live[at + name.len()..].trim_start().starts_with('(')
    })
}

/// A card script's `pub const ID`.
fn script_id(text: &str) -> Option<&str> {
    text.lines()
        .find_map(|line| line.strip_prefix("pub const ID: &str = \""))?
        .split('"')
        .next()
}

/// What `listed` and `waived` get wrong about the cards `scripts` (path, text) and `engine` start effects on.
fn held_effect_list_problems(
    scripts: &[(String, String)],
    engine: &[&str],
    listed: &[&str],
    waived: &[(&str, &str)],
) -> Vec<String> {
    let mut starters: BTreeSet<String> = engine.iter().map(|id| (*id).to_string()).collect();
    let mut problems = Vec::new();
    for (path, text) in scripts.iter().filter(|(_, text)| starts_held_effect(text)) {
        match script_id(text) {
            Some(id) => {
                starters.insert(id.to_string());
            }
            None => problems.push(format!(
                "{path} starts a rest-of-game effect and has no `pub const ID`"
            )),
        }
    }
    for id in &starters {
        let lists = listed.iter().filter(|card| *card == id).count()
            + waived.iter().filter(|(card, _)| card == id).count();
        if lists != 1 {
            problems.push(format!(
                "{id} starts a rest-of-game effect and is in {lists} entries of the two lists"
            ));
        }
    }
    for id in listed.iter().chain(waived.iter().map(|(card, _)| card)) {
        if !starters.contains(*id) {
            problems.push(format!("{id} starts no rest-of-game effect: drop its entry"));
        }
    }
    for (id, reason) in waived {
        if reason.trim().is_empty() {
            problems.push(format!("{id} is waived with no reason"));
        }
    }
    problems
}

fn texts_under(dir: &str) -> Vec<(String, String)> {
    let root = repo();
    let mut files = Vec::new();
    rust_sources(&root.join(dir), &mut files);
    files
        .iter()
        .map(|file| {
            let path = file.strip_prefix(&root).unwrap_or(file).display().to_string();
            (path, fs::read_to_string(file).unwrap_or_default())
        })
        .collect()
}

#[test]
fn held_effect_starters_are_listed_or_waived() {
    let scripts = texts_under(CARD_SCRIPTS);
    assert!(
        scripts.len() > CARD_SCRIPT_FILES,
        "only {} scripts",
        scripts.len()
    );
    let mut engine: Vec<String> = texts_under("crates/engine/src")
        .into_iter()
        .filter(|(_, text)| starts_held_effect(text))
        .map(|(path, _)| path)
        .collect();
    engine.sort();
    let known: Vec<&str> = HELD_EFFECT_ENGINE_STARTERS
        .iter()
        .map(|(path, _)| *path)
        .collect();
    assert_eq!(
        engine, known,
        "the engine files that start a rest-of-game effect: name each new one's card in HELD_EFFECT_ENGINE_STARTERS"
    );
    let calls: Vec<&str> = HELD_EFFECT_ENGINE_STARTERS
        .iter()
        .filter_map(|(_, card)| *card)
        .collect();
    let problems = held_effect_list_problems(
        &scripts,
        &calls,
        jackioh_ai::AI_HELD_EFFECT_CARDS,
        jackioh_ai::HELD_EFFECT_WAIVED,
    );
    assert!(
        problems.is_empty(),
        "a card whose play starts a rest-of-game effect goes in AI_HELD_EFFECT_CARDS, any other that starts one \
         in HELD_EFFECT_WAIVED with why (R9127000, crates/ai/src/config.rs): {problems:?}"
    );
}

#[test]
fn held_effect_scan_names_a_card_in_neither_list() {
    let script = |id: &str, body: &str| {
        (
            format!("{id}.rs"),
            format!(
                "use jackioh_engine::effects::for_rest_of_game;\npub const ID: &str = \"{id}\";\n{body}\n"
            ),
        )
    };
    let scripts = [
        script("made-up-001", "fn cry() { for_rest_of_game(args) }"),
        script("made-up-002", "fn cry() { effects::for_rest_of_game(args) }"),
        script("made-up-003", "// for_rest_of_game(args)"),
        script(
            "made-up-004",
            "#[cfg(test)]\nmod tests { fn t() { for_rest_of_game(args) } }",
        ),
    ];
    let problems = |listed: &[&str], waived: &[(&str, &str)]| {
        held_effect_list_problems(&scripts, &["made-up-005"], listed, waived)
    };
    let waived = [("made-up-002", "its Death"), ("made-up-005", "one entry of ten")];
    assert!(problems(&["made-up-001"], &waived).is_empty());
    for (listed, waived, named) in [
        (&[][..], &waived[..], "made-up-001"),
        (&["made-up-001", "made-up-002"][..], &waived[..], "made-up-002"),
        (&["made-up-001", "made-up-003"][..], &waived[..], "made-up-003"),
        (&["made-up-001", "made-up-004"][..], &waived[..], "made-up-004"),
        (&["made-up-001"][..], &waived[..1], "made-up-005"),
        (
            &["made-up-001"][..],
            &[waived[0], ("made-up-005", " ")][..],
            "made-up-005",
        ),
    ] {
        let found = problems(listed, waived);
        assert!(found.len() == 1 && found[0].contains(named), "{named}: {found:?}");
    }
}
