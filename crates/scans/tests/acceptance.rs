//! The v0.3.0 run's structural acceptance checks (docs/v0.3.0/SURFACE.md §0) that no crate's own
//! tests held, read off the repository itself, and the later ones beside them:
//!
//!  - V2: the pure crates (engine, cards, ai, run, shared) link nothing but serde, serde_json, indexmap
//!    and each other (none of them `jackioh-shared`), ts-rs only behind the optional `ts` features
//!    (CLAUDE.md rule 4); the five `clippy.toml`s are identical and every entry fires on
//!    `tests/fixtures/purity.rs`;
//!  - V23: no code under `apps/`, `crates/` or `e2e/` reads a Markdown file's prose (part 28's grep)
//!    but the two structural readers named below; V28: no source under `packages/`, `apps/server/` or
//!    `ladder/` (part 37);
//!  - CI scope (#751): `scripts/ci-scope.sh`'s `rust_<group>` lines follow `cargo metadata`'s crate
//!    graph: a change runs every `rust-test` group that tests its crate or one built on it, and no
//!    other; so does a file included, or read at run time (a literal joined to a root or the crate's
//!    manifest directory, #5723), from outside its crate's directory;
//!  - CI scope, db (#8554): every file under `crates/server/src` that runs SQL through sqlx turns on
//!    `db_store`, the store suite against Postgres; so does every source `round_trips.rs` counts (#10090);
//!  - CI scope, e2e (#4219): `crates/tools/src/replay.rs`, outside its `#[cfg(test)]` items, names no
//!    other module of the crate, since e2e runs only `replay` and `catalog-version`;
//!  - Daily: every `#[ignore]` under `crates/` reads `#[ignore = "daily: <why>"]`, and each test its reason
//!    cites runs per pull request (#8719);
//!  - Config (BUILD §2, #1640): every `pub const` of the engine's `config.rs` is named, outside
//!    comments, by a source file under `crates/*/src`, a `build.rs`, `tests/export_config.rs` or
//!    another constant;
//!  - README wasm bindings (#6728): `crates/wasm/README.md`'s binding table is `src/lib.rs`'s
//!    `#[wasm_bindgen]` exports;
//!  - Wasm bindgen pin (#6750): `scripts/build-wasm.sh`'s `WASM_BINDGEN_VERSION` is the workspace
//!    `Cargo.toml`'s `wasm-bindgen` pin;
//!  - README e2e specs (#4287): any end-to-end spec numbers cited in crates/tools/README.md's command
//!    table exist and exercise that command;
//!  - Helpers (#1777, #1826): each family of shared test helpers is defined once, in its home, and no
//!    file under the trees it covers defines its own (docs/ADDING_CARDS.md §2); no card script's test
//!    calls `register_all();` on the line above a `scenario(` (#2930);
//!  - Preview (R1420, #2257): every `preview_sets(&[…])` under `crates/` names a set `SHIPPED_SETS`
//!    does not list;
//!  - Held-guard (R1857000): no `#[test]` under `crates/` returns from an `if set_ships(…)`
//!    branch naming a set `SHIPPED_SETS` lists, nor returns from or wraps its whole body in an
//!    `if !set_ships(…)` guard naming one;
//!  - Briefs (#6054): a set brief under `docs/` whose sets `SHIPPED_SETS` lists says neither "proposal" nor
//!    "plan of record" in its first ten lines, and every brief there is in `SET_BRIEFS`.
//!  - Dungeon (DR14 B33, #2709): the tables of constants of spec §15 to §18 together have one row per
//!    `pub const` of `crates/run/src/config.rs`, and `spec/README.md` maps the four notes (#4584);
//!  - Jlore Jlards' pools (#10373): spec §19.3 lists `crates/engine/src/jlards/pool.rs`'s draft and Prophet
//!    pools, and a row's comment there starts with its card's name;
//!  - Jlore Jlards' constants (#10832): spec §19's constants table has one row per `JLARDS_*`
//!    `pub const` of `crates/engine/src/config.rs`, and `spec/README.md` maps the note;
//!  - Discards (#3914): no test under the card scripts or `crates/engine/tests` drops a noted value
//!    with a bare `let _ = <identifier>;`;
//!  - Shared tests (#4610): every Rust file directly under `crates/shared/tests` is declared by its
//!    one integration-test entry point;
//!  - Statics (#3063): the pure crates declare no `thread_local!`, `static mut` or static holding a
//!    `Cell`, `RefCell`, `UnsafeCell` or `Atomic*` but the ones CLAUDE.md rule 4 names
//!    (`RULE_4_STATICS`);
//!  - TS (#4426): `crates/wasm/core/Cargo.toml`'s `[dev-dependencies]` name `jackioh-run` and
//!    `jackioh-shared` with the `ts` feature, so ci.yml's V20 step holds their generated types;
//!  - No network (R4159000): `crates/ai` compiles no trained weights, learned evaluation or policy
//!    prior, and the WebAssembly modules export no `learned_parity`;
//!  - Random fuses (R5560000): every card script whose code calls `fuse_random_into(` or
//!    `fuse_generated(` names `simplest`, set or set off (CLAUDE.md rule 15);
//!  - Win pieces (R7053000): every card script whose code calls `win_game`, `flee` or `alt_win`, or sets
//!    `WIN_ON_PLAY_KEY`, and every Wincon or Losecon card (or a card it names), has a win piece in
//!    `apps/web/src/fx/wins/winCards.json` (CLAUDE.md rule 15);
//!  - Unique draws (R3563000, #5876, #5879, #5880): no card script says in its header
//!    that its random picks repeat while its code calls a draw R3563000 makes unique;
//!  - Core comments (#5880): a Core script cites the §8 note holding the card it names, and no card script
//!    names a token's only maker (§7's row lists them).
//!  - Row citations (#6149, #6589, #6651, #6716, #7550, #7694): every script of a set in `ROW_AUDITED_SETS` pairs with one
//!    row of its notes (the longest prefix, so sub-row 19.1 is `c019_1_`; token `T-AI-1` is `t_ai_01.rs` or
//!    `t_ai_01_…`), cites in its header each ruling the row's Engine cell links, and names no test for its
//!    build issue's item (`fn b5_…`); an unpaired `t_` script passes when its first line names `SPEC §7` and
//!    a token's index from `catalog.json` (§7's keys); every script's first line cites a `§8.<n>` row or
//!    `SPEC §7` (#7550).
//!  - Script tests (#6797): every card script holds `#[cfg(test)] mod tests` or names, in a `No mod tests`
//!    comment, the script file whose tests prove it.
//!  - Silent draws (R8856001): every card script that draws from the match rng and reports no roll has a row
//!    in `docs/stats-audit.md` saying why, and no other card has one.
//!  - Shell (#6298): the shell scripts pass `shellcheck --severity=warning`, and the fuzz slice
//!    refuses an empty seed count for either wave.
//!  - Ranges (#6524, #7244): no tracked file past `scripts/ci-scope.sh`'s skip list, `BUILD.md`
//!    or `spec/history/` names a stale invariant range (an `I1`-to-`I<n>` range in either dash,
//!    the list `testkit::invariants` keeps); the fuzz's help, READMEs and headers point there instead.
//!  - Fuzz row (#6660): `crates/tools/README.md`'s `fuzz` row names every check `testkit::invariants` lists, by id.
//!  - GIGA fit (#6477, R5966000): every `first_free_zone` gate on the unit row goes through
//!    the fit-aware path, the scorer's one-zone read the named exception.
//!  - Gate parity (#7183): every field of the 1v1 gate's game and matchup lines pairs with the Duos
//!    gate's, or is named one-sided with its reason, and both gates reach each shared emitter.
//!  - Trap types (#7584): no pure crate's code spells out the two kinds `TRAP_TYPES` lists but its home.
//!  - Backrow types (#7854): nor the three `BACKROW_TYPES` lists.
//!  - Row pair (#7970): no rules crate (engine, cards, run) spells out the Units-plus-Backrow pair but
//!    `BOTH_ROWS`' home.
//!  - Format coverage (#7930): every `Format::ALL` variant holds one `START_FIXTURE_LABELS` entry and
//!    one `START_FIXTURES` row, so the next format ships its golden fixture in the same patch.
//!  - AI catches (#7920): every `catch_unwind` under `crates/ai/src`, outside a `#[cfg(test)] mod`, has an
//!    `AI_CATCHES` entry for its `fn` naming the counting call its handler makes (CLAUDE.md rule 15).
//!  - One-shot drivers (#8030): every plain one-shot `Command::new(BIN)` under `crates/tools/tests`
//!    calls the shared `support::jackioh` runner instead of spelling out its own launch (CLAUDE.md rule 15).
//!  - Chrome pin (#8652, follow-up to #8639): each `e2e/cypress.config.ts` pin comment names every
//!    `BROKEN_CHROME_MAJORS` major as `Chrome <major>`, and no other major, so the reasons move with
//!    the list instead of going stale again (CLAUDE.md rule 15).
//!  - Record previews (R9023000): every card script that reads a player's record of earlier plays, deaths
//!    or turns declares a `preview`, or is in `RECORDS_WITH_NO_PREVIEW` with its reason.
//!  - Kept state (#8855, R8855000): every card script that writes its own memory declares a `preview` or
//!    `tallies`, or is in `MEMORY_WITH_NO_PREVIEW` with its reason.
//!  - Card asks (R9455000): no card script's live code compares a raw `def_id` with a card, which a fused card
//!    fails, but the files `RAW_CARD_ASKS` names with their reasons. Nor does the engine's, the run's or the rest
//!    of the cards crate's, but the asks `RAW_LIVE_ASKS` names, one by one, with theirs.
//!    Nor does the AI's ask one of a constant or a constant list.
//!  - Mutants halves (#9720): no simulation module reaches a file whose tools shards skip the
//!    simulations, and `scripts/mutants.sh` reads those files from `scripts/ci-scope.sh`; the shard split and the `--in-diff` skips behave.
//!  - Seeded folds (#9846): every end-to-end spec that seeds a hotseat game, by `seedGame` or by a
//!    `SEEDING_HELPERS` helper, folds one with `replayCheck` or is in `SPECS_WITH_NO_FOLD` with its
//!    reason (CLAUDE.md rule 15).
//!  - Frame probe (#9875): `e2e/scripts/frame-probe.sh` rebuilds the root's `target/release/jackioh`,
//!    which spec 50 folds with, before the client, and builds nothing on a busy port.
//!  - Drone lights (#10194): no brief in `docs/art-direction/groups/drones.json` says red, crimson or
//!    scarlet, as that swarm's lights are cyan and the red eyes are the war machines' (CLAUDE.md rule 15).
//!  - Sentences (R10100000): every sentence literal of the engine, a card's script and the face and log code has
//!    words in `crates/shared/data/zh-CN.json`, and every other language that is on has all of that file's
//!    keys (`src/sentences.rs`; CLAUDE.md rule 15).
//!  - Spec tables (#10473): every run of table rows under `spec/` opens with its header and dash rows, so no
//!    row sits outside its table (CLAUDE.md rule 15).

use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

use jackioh_scans::code_lines::script_code;
use jackioh_scans::sentence_rules::RULES;
use jackioh_scans::sentences::{Input, Report, Rules, WHOLE, languages_on, scan};
use jackioh_scans::{
    TempRepo, is_identifier, item_end, rust_sources, without_line_comments, without_test_items,
};
use serde_json::Value;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn linked_dependencies(manifest: &str) -> Vec<(String, String)> {
    let linked = |section: &str| section == "dependencies" || section == "build-dependencies";
    let mut out: Vec<(String, String)> = Vec::new();
    let mut in_linked = false;
    let mut depth = 0_i32;
    for raw in manifest.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if depth == 0 && line.starts_with('[') {
            let header = line.trim_matches(|c| c == '[' || c == ']');
            let parts: Vec<&str> = header.split('.').collect();
            in_linked = parts.last().is_some_and(|last| linked(last));
            if parts.len() >= 2 && linked(parts[parts.len() - 2]) {
                out.push((
                    parts[parts.len() - 1].trim_matches('"').to_string(),
                    String::new(),
                ));
            }
            continue;
        }
        if in_linked
            && depth == 0
            && let Some((key, value)) = line.split_once('=')
        {
            out.push((key.trim().trim_matches('"').to_string(), value.trim().to_string()));
        }
        depth += line.matches('{').count() as i32 - line.matches('}').count() as i32;
    }
    out
}

#[test]
fn v2_the_pure_crates_link_only_serde_serde_json_indexmap_and_each_other() {
    const ALLOWED: &[&str] = &[
        "serde",
        "serde_json",
        "indexmap",
        "jackioh-engine",
        "jackioh-cards",
        "jackioh-ai",
        "jackioh-run",
    ];
    for crate_dir in ["engine", "cards", "ai", "run", "shared"] {
        let path = repo().join("crates").join(crate_dir).join("Cargo.toml");
        let manifest =
            fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        let dependencies = linked_dependencies(&manifest);
        assert!(
            dependencies.iter().any(|(name, _)| name == "serde"),
            "{}: no [dependencies] read; the manifest's shape changed",
            path.display()
        );
        for (name, entry) in &dependencies {
            if matches!(crate_dir, "engine" | "run" | "shared") && name == "ts-rs" {
                assert!(
                    entry.contains("optional = true"),
                    "{}: ts-rs must stay optional, behind the `ts` feature",
                    path.display()
                );
                continue;
            }
            assert!(
                ALLOWED.contains(&name.as_str()),
                "{}: `{name}` is not one of the pure crates' dependencies (CLAUDE.md rule 4)",
                path.display()
            );
        }
    }
}

#[test]
fn v2_the_reader_sees_through_tables_and_inline_tables() {
    let manifest = "[package]\nname = \"x\"\n\n[dependencies]\nserde = { workspace = true }\nrand = {\n  version = \"1\",\n}\n\n[dev-dependencies]\ntokio = \"1\"\n\n[dependencies.regex]\nversion = \"1\"\n\n[target.'cfg(unix)'.dependencies]\nlibc = \"0.2\"\n";
    let names: Vec<String> = linked_dependencies(manifest)
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    assert_eq!(names, ["serde", "rand", "regex", "libc"]);
}

fn takes_workspace_lints(manifest: &str) -> bool {
    let mut in_lints = false;
    for raw in manifest.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.starts_with('[') {
            in_lints = line == "[lints]";
            continue;
        }
        if in_lints
            && let Some((key, value)) = line.split_once('=')
            && key.trim() == "workspace"
            && value.trim() == "true"
        {
            return true;
        }
    }
    false
}

#[test]
fn every_crate_takes_the_workspace_lints() {
    let metadata = metadata();
    let root = repo();
    let packages = workspace_packages(&metadata);
    assert!(!packages.is_empty(), "cargo metadata listed no workspace package");
    let missing: Vec<String> = packages
        .iter()
        .map(|package| format!("{}/Cargo.toml", package.dir))
        .filter(|path| {
            let manifest =
                fs::read_to_string(root.join(path)).unwrap_or_else(|error| panic!("{path}: {error}"));
            !takes_workspace_lints(&manifest)
        })
        .collect();
    assert!(
        missing.is_empty(),
        "these manifests lack `[lints]` with `workspace = true`, so the workspace's ban on suppressions without a reason (CLAUDE.md rule 15) does not reach them: {missing:?}"
    );
}

#[test]
fn every_crate_takes_the_workspace_lints_reader_names_only_the_bare_lints_table_opt_in() {
    let table = "[package]\nname = \"x\"\n\n[lints]\nworkspace = true # shared\n";
    assert!(takes_workspace_lints(table));
    assert!(takes_workspace_lints(
        "[lints]\nworkspace=true\n\n[dependencies]\n"
    ));
    assert!(!takes_workspace_lints("[package]\nname = \"x\"\n"));
    assert!(!takes_workspace_lints(
        "[package]\n\n[lints]\nworkspace = false\n"
    ));
    assert!(!takes_workspace_lints("[package]\nworkspace = true\n"));
    assert!(!takes_workspace_lints(
        "[dependencies]\nserde = { workspace = true }\nworkspace = true\n"
    ));
    assert!(!takes_workspace_lints("[lints.clippy]\nworkspace = true\n"));
    assert!(!takes_workspace_lints(
        "[lints]\nworkspace = true\n".replace("true", "\"true\"").as_str()
    ));
    assert!(!takes_workspace_lints("[lints]\n[package]\nworkspace = true\n"));
}

const PURITY_FIXTURE: &str = include_str!("fixtures/purity.rs");

fn banned_paths(toml: &str) -> Vec<String> {
    toml.lines()
        .filter_map(|line| line.split_once("path = \"")?.1.split_once('"'))
        .map(|(path, _)| path.to_string())
        .collect()
}

fn diverging(files: &[(&str, String)]) -> Vec<String> {
    let Some((_, first)) = files.first() else {
        return Vec::new();
    };
    files
        .iter()
        .filter(|(_, text)| text != first)
        .map(|(name, _)| name.to_string())
        .collect()
}

#[test]
fn v2_the_pure_crates_share_one_clippy_toml() {
    let files: Vec<(&str, String)> = ["engine", "cards", "ai", "run", "shared"]
        .into_iter()
        .map(|crate_dir| {
            let path = repo().join("crates").join(crate_dir).join("clippy.toml");
            let text =
                fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
            (crate_dir, text)
        })
        .collect();
    let diverging = diverging(&files);
    assert!(
        diverging.is_empty(),
        "these differ from crates/engine/clippy.toml; make one edit to all five pure crates' files (CLAUDE.md rule 4): {diverging:?}"
    );
}

#[test]
fn v2_the_parity_check_names_each_diverging_file() {
    let lint = "disallowed-types = []\n".to_string();
    let mut files = vec![("engine", lint.clone()), ("cards", lint.clone()), ("ai", lint)];
    assert!(diverging(&files).is_empty());
    files[2].1.push(' ');
    assert_eq!(diverging(&files), ["ai"]);
}

#[test]
fn v2_every_entry_of_the_pure_crates_clippy_toml_fires() {
    let conf = repo().join("crates/engine");
    let toml = fs::read_to_string(conf.join("clippy.toml")).expect("crates/engine/clippy.toml");
    let paths = banned_paths(&toml);
    assert!(
        paths.len() > 50,
        "only {} entries read; the file's shape changed: {paths:?}",
        paths.len()
    );
    let scratch = Scratch(std::env::temp_dir().join(format!(
        "jackioh-purity-{}-{}",
        std::process::id(),
        SCRATCH.fetch_add(1, Ordering::Relaxed)
    )));
    let dir = scratch.0.as_path();
    let _ = fs::remove_dir_all(dir);
    fs::create_dir_all(dir.join("src")).expect("a scratch crate");
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"purity-fixture\"\nversion = \"0.0.0\"\nedition = \"2024\"\npublish = false\n\n[workspace]\n",
    )
    .expect("its manifest");
    fs::write(dir.join("src/lib.rs"), PURITY_FIXTURE).expect("its lib.rs");
    let out = Command::new(env!("CARGO"))
        .args(["clippy", "--offline", "--quiet", "--color", "never"])
        .env("CLIPPY_CONF_DIR", &conf)
        .env("CARGO_TARGET_DIR", dir.join("target"))
        .current_dir(dir)
        .output()
        .expect("cargo clippy runs");
    drop(scratch);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        !stderr.contains("does not refer to"),
        "an entry clippy cannot resolve bans nothing: {stderr}"
    );
    let silent: Vec<&String> = paths
        .iter()
        .filter(|path| {
            !stderr.contains(&format!("use of a disallowed method `{path}`"))
                && !stderr.contains(&format!("use of a disallowed type `{path}`"))
        })
        .collect();
    assert!(
        silent.is_empty(),
        "entries the fixture did not trip (give each a use in crates/scans/tests/fixtures/purity.rs): {silent:?}\n{stderr}"
    );
}

/// The readers part 28 left standing, and those since: each reads structure, never prose.
const STRUCTURAL_READERS: &[&str] = &[
    // The audit's table of Radiant faces (R275).
    "crates/cards/tests/cross/radiant_standard.rs",
    // The audit's tables of numbers a Buff and a Nerf reach or leave (R8854001).
    "crates/cards/tests/cross/tune_audit.rs",
    // `docs/card-classes.md`'s table of cards and its tables of counts (R10929000).
    "crates/cards/tests/cross/classes.rs",
    // SPEC §7's table of tokens (R1177001).
    "crates/cards/tests/cross/catalog.rs",
    // SPEC §8's card tables, each row's Stats cell and its Radiant `A/B` (#3804).
    "crates/cards/tests/cross/radiant_stats.rs",
    // SPEC §17.4's `SOLVER_LANE_KEYWORDS` row, its keyword cell split on commas (R8353001).
    "crates/run/src/puzzle/solve_tests.rs",
    // SPEC §17.4's plain-keyword rows, their keyword cells split on commas (R8445000).
    "crates/run/src/puzzle/plain_tests.rs",
    // Names the patterns it looks for, and reads `crates/tools/README.md`'s command table (#1720)
    // and `crates/wasm/README.md`'s binding table with `crates/wasm/src/lib.rs`'s exports (#6728),
    // the tables of `spec/15-dungeon-run.md` and `spec/16-infinite-assault.md` (B33), the first ten
    // lines of each set brief under `docs/` for the two phrases a shipped set's banner may not hold
    // (#6054), the `[[R…]]` links in the last cell of each row of the notes `ROW_AUDITED_SETS`
    // names (#6149), and the backticked spec numbers of `e2e/README.md`'s list of specs (#7631).
    "crates/scans/tests/acceptance.rs",
    // Reads `crates/server/README.md`'s two route tables (Method/Path/Auth, Route/Auth) and the
    // WebSocket surface's backticked socket path literals, holding each served route to its
    // documented Auth level (#6562).
    "crates/server/tests/export_routes.rs",
];

const READERS: &[&str] = &["readFileSync(", "include_str!(", "read_to_string("];

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if path.is_dir() {
            if !matches!(
                name.as_str(),
                "node_modules" | "target" | "dist" | "pkg" | ".vite"
            ) {
                sources(&path, out);
            }
        } else if [".rs", ".ts", ".tsx", ".mjs", ".js"]
            .iter()
            .any(|ext| name.ends_with(ext))
        {
            out.push(path);
        }
    }
}

fn markdown_reads(text: &str) -> Vec<usize> {
    let mut lines = Vec::new();
    for reader in READERS {
        let mut from = 0;
        while let Some(found) = text[from..].find(reader) {
            let start = from + found + reader.len();
            let argument = text[start..].split(')').next().unwrap_or("");
            if argument.contains(".md") {
                lines.push(text[..start].matches('\n').count() + 1);
            }
            from = start;
        }
    }
    lines
}

#[test]
fn v23_no_code_reads_a_markdown_files_prose() {
    let root = repo();
    let mut files = Vec::new();
    for dir in ["apps", "crates", "e2e"] {
        sources(&root.join(dir), &mut files);
    }
    assert!(
        files.len() > 500,
        "only {} source files found under apps/, crates/ and e2e/",
        files.len()
    );
    let mut readers: Vec<String> = Vec::new();
    for file in &files {
        let relative = file
            .strip_prefix(&root)
            .unwrap_or(file)
            .to_string_lossy()
            .replace('\\', "/");
        let Ok(text) = fs::read_to_string(file) else {
            continue;
        };
        for line in markdown_reads(&text) {
            if !STRUCTURAL_READERS.contains(&relative.as_str()) {
                readers.push(format!("{relative}:{line}"));
            }
        }
    }
    assert!(
        readers.is_empty(),
        "code that reads a Markdown file (V23, #133): {readers:?}"
    );
}

#[test]
fn v23_the_scan_finds_each_reader() {
    let text = "a\nreadFileSync(join(HERE, \"SPEC.md\"), \"utf8\")\nconst X: &str = include_str!(\"../x.md\");\nfs::read_to_string(\"notes.json\")\n";
    assert_eq!(markdown_reads(text).len(), 2);
    assert!(markdown_reads(&text.replace(".md", ".json")).is_empty());
}

/// The comment tag of a skill #6043 removed. Its meaning lived only in that skill's Markdown, so the six
/// comments that carried it now say their ceiling in plain words, and no source names the tag again
/// (CLAUDE.md rule 15: a word no check holds is copied, not understood). Spelled in two parts so this
/// file is not the one place it is left.
const RETIRED_COMMENT_TAG: &str = concat!("maxi", "-tail");

/// The lines of `text` that name the retired tag, in any letter case.
fn retired_tag_lines(text: &str) -> Vec<usize> {
    text.lines()
        .enumerate()
        .filter(|(_, line)| line.to_lowercase().contains(RETIRED_COMMENT_TAG))
        .map(|(at, _)| at + 1)
        .collect()
}

#[test]
fn no_source_carries_the_removed_skills_comment_tag() {
    let root = repo();
    let mut files = Vec::new();
    for dir in ["apps", "crates", "e2e"] {
        sources(&root.join(dir), &mut files);
    }
    let mut tagged: Vec<String> = Vec::new();
    for file in &files {
        let relative = file
            .strip_prefix(&root)
            .unwrap_or(file)
            .to_string_lossy()
            .replace('\\', "/");
        let Ok(text) = fs::read_to_string(file) else {
            continue;
        };
        for line in retired_tag_lines(&text) {
            tagged.push(format!("{relative}:{line}"));
        }
    }
    assert!(
        tagged.is_empty(),
        "a comment carries the tag of the skill #6043 removed; say what the shortcut does not cover in plain words: {tagged:?}"
    );
}

#[test]
fn the_removed_tag_scan_finds_each_tagged_line() {
    let shouted = RETIRED_COMMENT_TAG.to_uppercase();
    let tagged = format!("fn a() {{}}\n// {RETIRED_COMMENT_TAG}: one page\n//! {shouted}: a counter\n");
    assert_eq!(retired_tag_lines(&tagged), [2, 3]);
    assert!(retired_tag_lines("// One page, GitHub's largest, is read.\n").is_empty());
}

/// R3563000's verbs: each draws through the run's tally, so its picks repeat only once the pool runs out.
const UNIQUE_DRAW_VERBS: &[&str] = &[
    "add_random_from_catalog(",
    "summon_random(",
    "fill_board_random(",
    "cast_random(",
    "shuffle_random_from_catalog(",
    "replace_hand_with_random(",
    "transform_random(",
    "swap_book(",
    "fuse_random_into(",
    "fuse_generated(",
    "gain_resources(",
];

/// What a header said of one effect's random picks before R3563000 made them unique until the pool runs out.
const REPEATING_PICKS: &[&str] = &["repeats allowed", "with replacement"];

/// Whether a script's `//!` header says its random picks repeat while its code calls a unique draw. The
/// verb gate keeps a true "repeats allowed" (a prompt's answers, a draw no tally reads) out of it.
fn says_repeats_but_draws_unique(text: &str) -> bool {
    let header = text
        .lines()
        .take_while(|line| line.starts_with("//!"))
        .collect::<Vec<_>>()
        .join(" ");
    REPEATING_PICKS.iter().any(|phrase| header.contains(phrase))
        && UNIQUE_DRAW_VERBS.iter().any(|verb| text.contains(verb))
}

#[test]
fn r3563000_no_audited_header_says_a_unique_draw_repeats() {
    let root = repo();
    let mut files = Vec::new();
    rust_sources(&root.join(CARD_SCRIPTS), &mut files);
    assert!(
        files.len() > CARD_SCRIPT_FILES,
        "only {} files found under {CARD_SCRIPTS}",
        files.len()
    );
    files.sort();
    let mut stale = Vec::new();
    for file in &files {
        let text = fs::read_to_string(file).unwrap_or_default();
        if says_repeats_but_draws_unique(&text) {
            stale.push(file.strip_prefix(&root).unwrap_or(file).display().to_string());
        }
    }
    assert!(
        stale.is_empty(),
        "R3563000 (#5876, #5879, #5880): these headers say the picks repeat, but their draws are unique until the pool runs out: {stale:?}"
    );
}

#[test]
fn r3563000_the_scan_finds_a_stale_header_and_passes_a_true_one() {
    let stale =
        "//! C #70 (R60).\n//! picks, repeats allowed (R60).\n\nfn f() { add_random_from_catalog(args) }\n";
    assert!(says_repeats_but_draws_unique(stale));
    assert!(!says_repeats_but_draws_unique(
        &stale.replace("repeats allowed", "no repeat")
    ));
    assert!(!says_repeats_but_draws_unique(
        "//! three questions, repeats allowed.\nfn f() { choose_mode(x) }\n"
    ));
    assert!(!says_repeats_but_draws_unique(
        "//! C #1.\n// repeats allowed\nfn f() { cast_random(x) }\n"
    ));
    assert!(says_repeats_but_draws_unique(
        "//! #54 (R60).\n//! R60: the two picks are draws with replacement.\nfn f() { add_random_from_catalog(x) }\n"
    ));
}

/// The script folders the row scan holds to their §8 notes (#6149); a set joins once its pass lands.
const ROW_AUDITED_SETS: &[(&str, &[&str])] = &[
    (
        "stinkyscape_plus_plus",
        &["spec/08-catalog/8.15-stinkyscape-plus-plus.md"],
    ),
    (
        "felinors_vs_humans",
        &["spec/08-catalog/8.14-felinors-vs-humans.md"],
    ),
    ("training_grounds", &["spec/08-catalog/8.11-training-grounds.md"]),
    ("meditative_plus", &["spec/08-catalog/8.9-meditative-plus.md"]),
    ("infinite_assault", &["spec/08-catalog/8.13-infinite-assault.md"]),
    ("classic", &["spec/08-catalog/8.6-classic.md"]),
    (
        "core",
        &[
            "spec/08-catalog/8.1-core-1-20.md",
            "spec/08-catalog/8.2-core-21-50.md",
            "spec/08-catalog/8.3-core-51-80.md",
            "spec/08-catalog/8.4-core-81-95.md",
            "spec/08-catalog/8.5-core-96-100.md",
        ],
    ),
    ("meditative", &["spec/08-catalog/8.8-meditative.md"]),
    ("stinkyscape", &["spec/08-catalog/8.10-stinkyscape.md"]),
    ("stinkyscape_plus", &["spec/08-catalog/8.12-stinkyscape-plus.md"]),
    ("classic_plus", &["spec/08-catalog/8.7-classic-plus.md"]),
    ("vainglorious", &["spec/08-catalog/8.16-vainglorious.md"]),
    (
        "vainglorious_plus",
        &["spec/08-catalog/8.19-vainglorious-plus.md"],
    ),
];

/// Each set and the §8 subsections that hold its rows (`spec/08-catalog/8.<n>-*.md`).
const SECTION_8_SETS: &[(&str, &[u32])] = &[
    ("Core", &[1, 2, 3, 4, 5]),
    ("Classic", &[6]),
    ("Classic+", &[7]),
    ("Meditative", &[8]),
    ("Meditative+", &[9]),
    ("Stinkyscape", &[10]),
    ("Training Grounds", &[11]),
    ("Stinkyscape+", &[12]),
    ("Infinite Assault", &[13]),
    ("Felinors vs Humans", &[14]),
    ("Stinkyscape++", &[15]),
    ("Vainglorious", &[16]),
    ("Puzzle Box", &[17]),
    ("Vainglorious+", &[19]),
];

/// A §8 row's Cost cell as `catalog.json`'s `cost` prints it: `2`, `X`, `2 embiggen 5`.
fn printed_cost(cost: &Value) -> String {
    match cost {
        Value::String(text) => text.clone(),
        Value::Object(both) => format!("{} embiggen {}", both["base"], both["embiggen"]),
        number => number.to_string(),
    }
}

/// The rows of a set's §8 `notes` whose Cost cell is not its card's, and how many rows were read.
fn row_cost_gaps(set: &str, notes: &str, catalog: &Value) -> (usize, Vec<String>) {
    let cards: Vec<&Value> = catalog
        .as_object()
        .expect("catalog.json maps ids to cards")
        .values()
        .filter(|card| card["set"] == *set)
        .collect();
    let mut read = 0;
    let mut gaps = Vec::new();
    for line in notes.lines() {
        let cells: Vec<&str> = line.split('|').map(str::trim).collect();
        let [_, index, name, _, cost, ..] = cells.as_slice() else {
            continue;
        };
        let plain = |text: &str| text.replace('\u{2019}', "'");
        let Some(card) = cards.iter().find(|card| {
            card["index"].as_str() == Some(*index)
                && plain(card["name"].as_str().unwrap_or_default()) == plain(name)
        }) else {
            continue;
        };
        read += 1;
        let printed = printed_cost(&card["cost"]);
        if *cost != printed {
            gaps.push(format!(
                "{set} #{index} {name}: its row says {cost}, its card costs {printed}"
            ));
        }
    }
    (read, gaps)
}

#[test]
fn every_section_8_row_gives_its_cards_cost() {
    let root = repo();
    let catalog = fs::read_to_string(root.join("crates/cards/catalog.json")).expect("catalog.json");
    let catalog: Value = serde_json::from_str(&catalog).expect("catalog.json");
    let files: Vec<(String, String)> = fs::read_dir(root.join("spec/08-catalog"))
        .expect("spec/08-catalog")
        .flatten()
        .map(|entry| {
            let text = fs::read_to_string(entry.path()).unwrap_or_default();
            (entry.file_name().to_string_lossy().to_string(), text)
        })
        .collect();
    let mut read_rows = 0;
    let mut gaps = Vec::new();
    for (set, sections) in SECTION_8_SETS {
        let notes: Vec<&str> = files
            .iter()
            .filter(|(name, _)| {
                sections
                    .iter()
                    .any(|section| name.starts_with(&format!("8.{section}-")))
            })
            .map(|(_, text)| text.as_str())
            .collect();
        assert_eq!(notes.len(), sections.len(), "{set}'s §8 notes");
        let notes = notes.join("\n");
        let (read, found) = row_cost_gaps(set, &notes, &catalog);
        assert!(read > 0, "no §8 row of {set} was read");
        read_rows += read;
        gaps.extend(found);
    }
    assert!(read_rows > 1700, "only {read_rows} rows were read");
    assert!(
        gaps.is_empty(),
        "§8 rows whose cost is not their card's (#9280):\n{}",
        gaps.join("\n")
    );
}

#[test]
fn the_row_cost_scan_finds_a_stale_cost() {
    let catalog = serde_json::json!({
        "core-001": { "set": "Core", "index": "1", "name": "One", "cost": 5 },
        "core-002": { "set": "Core", "index": "2", "name": "Two", "cost": { "base": 2, "embiggen": 4 } },
    });
    let notes = "| 1 | One | Token | 4 | Unit |\n| 2 | Two | Rare | 2 embiggen 4 | Spell |";
    let (read, gaps) = row_cost_gaps("Core", notes, &catalog);
    assert_eq!(read, 2);
    assert_eq!(gaps, ["Core #1 One: its row says 4, its card costs 5"]);
}

/// §19.3's table as `pool` (jlards/pool.rs) and the catalog give it: the draft pool by set, then the Prophet pool.
/// No cost is listed, so a balance patch leaves the table alone. Second, the rows whose comment does not start with their card's name.
fn jlards_pool_lines(pool: &str, catalog: &Value) -> (Vec<String>, Vec<String>) {
    let mut sets: Vec<(String, Vec<String>)> = Vec::new();
    let mut prophets = Vec::new();
    let mut unnamed = Vec::new();
    let (_, tables) = pool.split_once("pub const DRAFT_POOL").expect("the draft pool");
    let mut in_draft = true;
    for line in tables.lines() {
        in_draft &= !line.starts_with("];");
        let (row, comment) = line.split_once("//").unwrap_or((line, ""));
        let (row, comment) = (row.trim(), comment.trim());
        let Some(id) = row.split('"').nth(1) else {
            continue;
        };
        let card = &catalog[id];
        let (name, set) = (
            card["name"].as_str().unwrap_or_default(),
            card["set"].as_str().unwrap_or_default(),
        );
        if name.is_empty() || !(comment.is_empty() || comment.starts_with(name)) {
            unnamed.push(format!("{id}: \"{comment}\", for {name}"));
        }
        if in_draft && row.starts_with('"') {
            match sets.iter_mut().find(|(known, _)| known == set) {
                Some((_, cards)) => cards.push(name.to_string()),
                None => sets.push((set.to_string(), vec![name.to_string()])),
            }
        } else if let Some(args) = row.strip_prefix("prophet(") {
            let price = args
                .trim_end_matches([')', ','])
                .rsplit(' ')
                .next()
                .unwrap_or_default();
            prophets.push(format!("{name} [{price}]"));
        }
    }
    let mut lines = vec!["| Pool | Cards |".to_string(), "| --- | --- |".to_string()];
    for (set, cards) in sets {
        lines.push(format!("| {set} ({}) | {} |", cards.len(), cards.join(", ")));
    }
    lines.push(format!(
        "| Prophet ({}) | {} |",
        prophets.len(),
        prophets.join(", ")
    ));
    (lines, unnamed)
}

#[test]
fn jlards_pools_are_listed_in_the_spec() {
    let root = repo();
    let read = |path: &str| fs::read_to_string(root.join(path)).unwrap_or_else(|_| panic!("{path}"));
    let catalog: Value = serde_json::from_str(&read("crates/cards/catalog.json")).expect("catalog.json");
    let (lines, unnamed) = jlards_pool_lines(&read("crates/engine/src/jlards/pool.rs"), &catalog);
    assert!(
        unnamed.is_empty(),
        "pool.rs rows whose comment is not their card's name:\n{}",
        unnamed.join("\n")
    );
    assert!(lines.len() > 12, "the pools were not read: {lines:?}");
    let spec = read("spec/19-jlore-jlards.md");
    let (_, section) = spec.split_once("\n**The pools**").expect("§19.3's pools");
    let (section, _) = section.split_once("\n### ").expect("§19.4");
    let listed: Vec<&str> = section.lines().filter(|line| line.starts_with('|')).collect();
    assert!(
        listed == lines,
        "spec §19.3 does not list the pools of jlards/pool.rs; its table is:\n{}",
        lines.join("\n")
    );
}

/// R10807000: `levels.rs`'s lists of draft cards, each id with its level.
fn jlards_levels(source: &str) -> BTreeMap<String, u8> {
    let mut levels = BTreeMap::new();
    for level in 1..=3 {
        let (_, list) = source
            .split_once(&format!("const LEVEL_{level}: &[&str] = &["))
            .unwrap_or_else(|| panic!("levels.rs lists no LEVEL_{level}"));
        let (list, _) = list.split_once("];").expect("the list's end");
        levels.extend(
            list.split('"')
                .skip(1)
                .step_by(2)
                .map(|id| (id.to_string(), level)),
        );
    }
    levels
}

/// The draft pool's rows of `docs/jlore-jlards.md` JJ18: id, card name, level.
fn jlards_level_rows(doc: &str) -> Vec<(String, String, String)> {
    let (_, tables) = doc.split_once("\n## JJ18.").expect("JJ18");
    let (_, pool) = tables
        .split_once("\n**Draft pool**\n")
        .expect("JJ18's draft pool");
    let (pool, _) = pool
        .split_once("\n**Prophet pool**\n")
        .expect("JJ18's Prophet pool");
    pool.lines()
        .filter_map(|line| line.strip_prefix("| `"))
        .map(|row| {
            let mut cells = row.split(" | ");
            let mut next = || cells.next().unwrap_or_default().trim_end_matches('`').to_string();
            (next(), next(), next())
        })
        .collect()
}

#[test]
fn jlards_levels_are_listed_in_the_docs() {
    let root = repo();
    let read = |path: &str| fs::read_to_string(root.join(path)).unwrap_or_else(|_| panic!("{path}"));
    let catalog: Value = serde_json::from_str(&read("crates/cards/catalog.json")).expect("catalog.json");
    let levels = jlards_levels(&read("crates/engine/src/jlards/levels.rs"));
    let pool = read("crates/engine/src/jlards/pool.rs");
    let (_, pool) = pool
        .split_once("DRAFT_POOL: &[&str] = &[")
        .expect("the draft pool");
    let (pool, _) = pool.split_once("\n];").expect("the pool's end");
    let mut wanted: Vec<(String, String, String)> = pool
        .lines()
        .filter_map(|line| line.trim_start().strip_prefix('"')?.split_once('"'))
        .map(|(id, _)| {
            let level = levels.get(id).copied().unwrap_or(4);
            let name = catalog[id]["name"].as_str().unwrap_or_default();
            (id.to_string(), name.to_string(), level.to_string())
        })
        .collect();
    let mut listed = jlards_level_rows(&read("docs/jlore-jlards.md"));
    assert!(wanted.len() > 200, "the pool was not read");
    wanted.sort();
    listed.sort();
    let missing: Vec<_> = wanted.iter().filter(|row| !listed.contains(row)).collect();
    let extra: Vec<_> = listed.iter().filter(|row| !wanted.contains(row)).collect();
    assert!(
        missing.is_empty() && extra.is_empty() && listed.len() == wanted.len(),
        "docs/jlore-jlards.md JJ18 does not list levels.rs: missing {missing:?}, extra {extra:?}"
    );
}

#[test]
fn the_jlards_pool_scan_reads_both_pools_and_finds_a_misnamed_row() {
    let catalog = serde_json::json!({
        "core-001": { "set": "Core", "name": "One", "cost": 5 },
        "core-002": { "set": "Core", "name": "Two", "cost": { "base": 2, "embiggen": 4 } },
        "classic-001": { "set": "Classic", "name": "Three", "cost": 1 },
    });
    let pool = "pub const DRAFT_POOL: &[&str] = &[\n    // Core.\n    \"core-001\", // One: why\n    \
                \"core-002\", // Too\n];\npub const PROPHET_POOL: &[ProphetCard] = &[\n    \
                prophet(\"classic-001\", 7), // Three\n];";
    let (lines, unnamed) = jlards_pool_lines(pool, &catalog);
    assert_eq!(
        lines[2..],
        ["| Core (2) | One, Two |", "| Prophet (1) | Three [7] |"]
    );
    assert_eq!(unnamed, ["core-002: \"Too\", for Two"]);
}

/// Every token's index in `catalog.json`, §7's keys: R1177001 pairs each with a §7 row. A test reading
/// §7 itself would need a `ci-scope.sh` map change that `bot selftest` pins against.
fn token_keys(catalog: &str) -> Vec<String> {
    let cards: Value = serde_json::from_str(catalog).expect("catalog.json");
    let mut keys: Vec<String> = cards
        .as_object()
        .expect("catalog.json maps ids to cards")
        .values()
        .filter(|card| card["token"] == Value::Bool(true))
        .filter_map(|card| card["index"].as_str())
        .filter(|index| index.starts_with("T-"))
        .map(str::to_string)
        .collect();
    keys.sort();
    keys
}

/// Whether a header's first line names `SPEC §7` and one of `keys` whole (`T-AI-1` is not in `T-AI-10`).
fn names_a_token_row(header: &str, keys: &[String]) -> bool {
    let first = header
        .lines()
        .next()
        .filter(|line| line.starts_with("//!"))
        .unwrap_or_default();
    let names_section_7 = first
        .match_indices("SPEC §7")
        .any(|(at, found)| !first[at + found.len()..].starts_with(|next: char| next.is_ascii_digit()));
    let whole = |key: &String| {
        first.match_indices(key.as_str()).any(|(at, _)| {
            let joins = |next: Option<char>| next.is_some_and(|c| c.is_alphanumeric() || c == '-');
            !joins(first[..at].chars().next_back()) && !joins(first[at + key.len()..].chars().next())
        })
    };
    names_section_7 && keys.iter().any(whole)
}

/// A §8 note's card rows: the script file prefix each names (`c001_`, sub-row 19.1's `c019_1_`,
/// `t_water.`) and the R-ids its last cell, the Engine cell, links (`[[R64]]`). A token's stem is
/// its key lowercased with each number padded to two digits (`T-AI-1` is `t_ai_01.`), as
/// `crates/cards/README.md` names token files; `row_audit_gaps` lets it pair `t_ai_01_escort.rs` too.
fn row_rulings(note: &str) -> Vec<(String, Vec<String>)> {
    note.lines()
        .filter_map(|line| {
            let cells: Vec<&str> = line.split('|').map(str::trim).collect();
            let key = *cells.get(1)?;
            let sub_row = key
                .split_once('.')
                .and_then(|(row, sub)| Some((row.parse::<u32>().ok()?, sub.parse::<u32>().ok()?)));
            let prefix = match (key.parse::<u32>(), sub_row) {
                (Ok(number), _) => format!("c{number:03}_"),
                (_, Some((number, sub))) => format!("c{number:03}_{sub}_"),
                _ => {
                    let stem: Vec<String> = key
                        .strip_prefix("T-")?
                        .split('-')
                        .map(|part| match part.parse::<u32>() {
                            Ok(number) => format!("{number:02}"),
                            Err(_) => part.to_lowercase(),
                        })
                        .collect();
                    format!("t_{}.", stem.join("_"))
                }
            };
            let engine = cells.get(cells.len().checked_sub(2)?)?;
            let ids = engine
                .split("[[R")
                .skip(1)
                .filter_map(|rest| rest.split_once("]]").map(|(id, _)| format!("R{id}")))
                .collect();
            Some((prefix, ids))
        })
        .collect()
}

/// Whether `header` names `id` whole: `R64` in "(R64)", never in "R640" or "SR64".
fn cites(header: &str, id: &str) -> bool {
    header.match_indices(id).any(|(at, _)| {
        let before = header[..at].chars().next_back();
        let after = header[at + id.len()..].chars().next();
        !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(|next| next.is_ascii_digit())
    })
}

/// What a row-audited set's scripts lack against `note` (the `//!` bullet's list). A script pairs
/// with the row of the longest prefix it starts with, so `c019_1_wall.rs` is row 19.1's, not 19's;
/// a token row's `t_ai_01.` is `t_ai_01.rs` or `t_ai_01_…`, never `t_ai_010.rs`; an unpaired `t_`
/// script falls back to §7 through `token_keys`.
fn row_audit_gaps(note: &str, token_keys: &[String], scripts: &[(String, String)]) -> Vec<String> {
    let rows = row_rulings(note);
    let pairs = |name: &str, prefix: &str| match prefix.strip_suffix('.') {
        Some(stem) => name.starts_with(prefix) || name.starts_with(&format!("{stem}_")),
        None => name.starts_with(prefix),
    };
    let row_of = |name: &str| {
        rows.iter()
            .filter(|(prefix, _)| pairs(name, prefix))
            .max_by_key(|(prefix, _)| prefix.len())
            .map(|(prefix, _)| prefix.as_str())
    };
    let mut gaps = Vec::new();
    for (prefix, ids) in &rows {
        let paired: Vec<&(String, String)> = scripts
            .iter()
            .filter(|(name, _)| row_of(name) == Some(prefix.as_str()))
            .collect();
        let [(name, text)] = paired.as_slice() else {
            match paired.len() {
                0 => gaps.push(format!("row {prefix}: no script")),
                count => gaps.push(format!("row {prefix}: {count} scripts")),
            }
            continue;
        };
        let header = text
            .lines()
            .take_while(|line| line.starts_with("//!"))
            .collect::<Vec<_>>()
            .join(" ");
        for id in ids.iter().filter(|id| !cites(&header, id)) {
            gaps.push(format!("{name}: its header cites no {id}"));
        }
    }
    for (name, text) in scripts {
        let token_row = name.starts_with("t_") && names_a_token_row(text, token_keys);
        if row_of(name).is_none() && !token_row {
            gaps.push(format!("{name}: no row"));
        }
        for (index, line) in text.lines().enumerate() {
            let item = line
                .trim_start()
                .strip_prefix("fn b")
                .and_then(|rest| rest.split_once('_'));
            if item
                .is_some_and(|(digits, _)| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
            {
                gaps.push(format!("{name}:{}: a test named for a build item", index + 1));
            }
        }
    }
    gaps
}

/// The scripts whose first line cites no §8 row (`§8.<digits>`) nor `SPEC §7` (#7550): a design brief is
/// not the spec, and `SPEC §70` or a bare `§8` names no row.
fn first_line_gaps(scripts: &[(String, String)]) -> Vec<String> {
    let cites_the_spec = |text: &str| {
        let first = text
            .lines()
            .next()
            .filter(|line| line.starts_with("//!"))
            .unwrap_or_default();
        let names = |section: &str, digit_after: bool| {
            first.match_indices(section).any(|(at, found)| {
                first[at + found.len()..].starts_with(|next: char| next.is_ascii_digit()) == digit_after
            })
        };
        names("§8.", true) || names("SPEC §7", false)
    };
    scripts
        .iter()
        .filter(|(_, text)| !cites_the_spec(text))
        .map(|(name, _)| format!("{name}: its first line cites no §8 row nor SPEC §7"))
        .collect()
}

#[test]
fn row_audited_scripts_cite_their_rows_rulings_and_name_no_test_for_a_build_item() {
    let root = repo();
    let keys = token_keys(&fs::read_to_string(root.join("crates/cards/catalog.json")).expect("catalog.json"));
    for (set, notes) in ROW_AUDITED_SETS {
        let note_text = notes
            .iter()
            .map(|note| fs::read_to_string(root.join(note)).unwrap_or_else(|error| panic!("{note}: {error}")))
            .collect::<Vec<_>>()
            .join("\n");
        let dir = root.join("crates/cards/src/scripts").join(set);
        let mut scripts: Vec<(String, String)> = fs::read_dir(&dir)
            .unwrap_or_else(|error| panic!("{}: {error}", dir.display()))
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().to_string())
            .filter(|name| name.ends_with(".rs") && name != "mod.rs")
            .map(|name| {
                let text = fs::read_to_string(dir.join(&name)).unwrap_or_default();
                (name, text)
            })
            .collect();
        scripts.sort();
        assert!(!scripts.is_empty(), "no scripts in {set}");
        let mut gaps = row_audit_gaps(&note_text, &keys, &scripts);
        gaps.extend(first_line_gaps(&scripts));
        assert!(
            gaps.is_empty(),
            "#6149: {set}'s scripts against the rows of {}:\n{}",
            notes.join(", "),
            gaps.join("\n")
        );
    }
}

/// The cards with a declared number that neither their script nor a module it uses names, by the engine module
/// that reads it: a list the engine casts from (Heroic Power, a Call to Chaos), or a flag on the script.
const PARAMS_READ_BY_THE_ENGINE: &[(&str, &[&str])] = &[
    ("attack_summon.rs", &["meditative-091-1"]),
    ("card_on_card.rs", &["stinkyscape-016"]),
    (
        "combat.rs",
        &[
            "meditative-097-5",
            "stinkyscapeplus-107",
            "vainglorious-072",
            "vainglorious-151-1",
        ],
    ),
    (
        "damage.rs",
        &[
            "core-073",
            "core-084",
            "stinkyscapeplus-042",
            "stinkyscapeplus-123",
        ],
    ),
    (
        "damage_rules.rs",
        &["vainglorious-162", "vainglorious-194", "vaingloriousplus-022-3"],
    ),
    ("echo.rs", &["stinkyscapeplus-062", "stinkyscapeplus-063"]),
    (
        "effects/firewall.rs",
        &["felinorsvshumans-160", "infiniteassault-152"],
    ),
    ("exile_aura.rs", &["stinkyscape-113", "vainglorious-080-6"]),
    ("heroic.rs", &["vaingloriousplus-011"]),
    (
        "items.rs",
        &["vainglorious-028", "vainglorious-042", "vainglorious-061"],
    ),
    ("market_auras.rs", &["vainglorious-120"]),
    (
        "play_choices.rs",
        &["core-064", "core-t-sheep", "meditative-097-4"],
    ),
    ("play_steps.rs", &["meditative-097-1", "vainglorious-153-1"]),
    (
        "ranks.rs",
        &[
            "vainglorious-209",
            "vainglorious-210",
            "vainglorious-211",
            "vainglorious-212",
            "vainglorious-213",
        ],
    ),
    ("skirmish.rs", &["battlegrounds-031"]),
    (
        "slumber.rs",
        &[
            "stinkyscape-017",
            "stinkyscape-019",
            "stinkyscape-023",
            "stinkyscape-024",
            "stinkyscapeplus-056",
            "felinorsvshumans-062",
            "felinorsvshumans-155",
            "felinorsvshumans-197",
            "infiniteassault-199",
            "infiniteassault-200",
            "infiniteassault-213",
            "stinkyscapeplus-062",
            "stinkyscapeplus-063",
        ],
    ),
    (
        "subsystems/activate.rs",
        &["stinkyscapeplus-063", "stinkyscapeplus-125"],
    ),
    ("subsystems/call_to_chaos_fvh.rs", &["felinorsvshumans-100"]),
    (
        "subsystems/call_to_chaos_mindustrial_swarm.rs",
        &["stinkyscapeplus-142"],
    ),
    ("subsystems/hero_power.rs", &["core-098"]),
    (
        "subsystems/night_market.rs",
        &["meditative-042", "vainglorious-101"],
    ),
    ("subsystems/twice_forward.rs", &["classicplus-074"]),
];

/// `text` above its tests, without its comment lines, the functions that build a `PreviewHook` and a script's
/// `preview` field: what a number's key counts as read in. A preview only shows a number (Plagiarism Bot's cap
/// moved there alone).
fn read_code(text: &str) -> String {
    let code = text.split("#[cfg(test)]").next().unwrap_or(text);
    let mut kept = Vec::new();
    let mut in_preview = false;
    // The indent of the `preview` field being skipped, which its last line shares.
    let mut field: Option<usize> = None;
    for line in code.lines().filter(|line| !line.trim_start().starts_with("//")) {
        let indent = line.len() - line.trim_start().len();
        if line.starts_with("fn ") || line.starts_with("pub") {
            in_preview = line.contains("-> PreviewHook");
        }
        if line.trim_start().starts_with("preview: ") {
            field = Some(indent);
        }
        if !in_preview && field.is_none() {
            kept.push(line);
        }
        if field == Some(indent) && line.ends_with(',') {
            field = None;
        }
    }
    kept.join("\n")
}

#[test]
fn r8854001_the_read_scan_leaves_out_a_preview() {
    let script = "fn shown() -> PreviewHook {\n    \"a\"\n}\nfn face() -> Script {\n    preview: some(|ctx| {\n        \"b\",\n    }),\n    preview: one(\"c\"),\n    cry: \"d\",\n}";
    assert_eq!(read_code(script), "fn face() -> Script {\n    cry: \"d\",\n}");
}

/// The words of `code` that a module's name could be: what a script uses is one of them.
fn code_words(code: &str) -> BTreeSet<&str> {
    code.split(|at: char| !at.is_ascii_alphanumeric() && at != '_')
        .filter(|word| !word.is_empty())
        .collect()
}

/// `(card, key)` of each declared number that neither the card's script, nor a card-crate module it uses, nor
/// an engine module `by_engine` gives for the card, reads. `cards` holds the card crate's code by its path
/// without the extension: two sets may name a script alike.
fn unread_params(
    catalog: &Value,
    cards: &BTreeMap<String, String>,
    by_engine: &dyn Fn(&str, &str) -> bool,
) -> Vec<String> {
    // Built once: the modules that declare each `const ID`, and the modules each module names.
    let mut declares: BTreeMap<&str, Vec<&String>> = BTreeMap::new();
    let mut names: BTreeMap<&String, Vec<&String>> = BTreeMap::new();
    let mut stems: BTreeMap<&str, Vec<&String>> = BTreeMap::new();
    for path in cards.keys() {
        let stem = path.rsplit('/').next().unwrap_or(path);
        stems.entry(stem).or_default().push(path);
    }
    for (name, code) in cards {
        for after in code.split("const ID: &str = \"").skip(1) {
            if let Some((id, _)) = after.split_once('"') {
                declares.entry(id).or_default().push(name);
            }
        }
        let words = code_words(code).into_iter();
        let named = words.filter_map(|word| stems.get(word)).flatten().copied();
        names.insert(name, named.collect());
    }
    let mut unread = Vec::new();
    for (id, card) in catalog.as_object().expect("the catalog is an object") {
        let keys = card["params"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|param| param["key"].as_str());
        let mut open = declares.get(id.as_str()).cloned().unwrap_or_default();
        let mut reached: BTreeSet<&String> = BTreeSet::new();
        while let Some(name) = open.pop() {
            if reached.insert(name) {
                open.extend(&names[name]);
            }
        }
        for key in keys {
            let named = format!("\"{key}\"");
            if !by_engine(id, key) && !reached.iter().any(|name| cards[*name].contains(&named)) {
                unread.push(format!("{id} {key}"));
            }
        }
    }
    unread
}

/// R8854001: a number no script reads is one a Buff moves on the card's face and nowhere else.
#[test]
fn r8854001_every_declared_number_is_read_by_its_script_or_the_engine() {
    let root = repo();
    let catalog = fs::read_to_string(root.join("crates/cards/catalog.json")).expect("catalog.json");
    let catalog: Value = serde_json::from_str(&catalog).expect("the catalog parses");
    let mut files = Vec::new();
    sources(&root.join("crates/cards/src"), &mut files);
    let cards = files
        .iter()
        .filter_map(|path| {
            let name = path.with_extension("").to_string_lossy().to_string();
            Some((name, read_code(&fs::read_to_string(path).ok()?)))
        })
        .collect();
    let engine = |id: &str, key: &str| {
        PARAMS_READ_BY_THE_ENGINE
            .iter()
            .filter(|(_, ids)| ids.contains(&id))
            .any(|(module, _)| {
                let code = fs::read_to_string(root.join("crates/engine/src").join(module))
                    .expect("an engine module");
                read_code(&code).contains(&format!("\"{key}\""))
            })
    };
    let needed = unread_params(&catalog, &cards, &|_, _| false);
    let spare = PARAMS_READ_BY_THE_ENGINE.iter().flat_map(|(_, ids)| ids.iter());
    let spare: Vec<&&str> = spare
        .filter(|id| !needed.iter().any(|row| row.starts_with(&format!("{id} "))))
        .collect();
    assert!(
        spare.is_empty(),
        "the scripts of these read all their numbers: {spare:?}"
    );
    let unread = unread_params(&catalog, &cards, &engine);
    assert!(
        unread.is_empty(),
        "these declared numbers are read by nothing: {unread:?}"
    );
}

#[test]
fn r8854001_the_read_scan_finds_a_number_nothing_reads() {
    let catalog = serde_json::json!({ "set-001": { "params": [{ "key": "draw" }, { "key": "heal" }, { "key": "cap" }] } });
    let cards = |script: &str| {
        let shared = "param(ctx, \"heal\")".to_string();
        BTreeMap::from([
            ("one/c001".to_string(), script.to_string()),
            (
                "two/c001".to_string(),
                "const ID: &str = \"two-001\";".to_string(),
            ),
            ("shared".to_string(), shared),
        ])
    };
    let engine = |_: &str, key: &str| key == "cap";
    let own = "pub const ID: &str = \"set-001\"; use crate::shared::it; ";
    assert_eq!(unread_params(&catalog, &cards(own), &engine), ["set-001 draw"]);
    assert!(unread_params(&catalog, &cards(&format!("{own}param(ctx, \"draw\")")), &engine).is_empty());
    assert_eq!(
        read_code("// \"draw\"\nlet a = 1;\n#[cfg(test)]\n\"draw\""),
        "let a = 1;"
    );
    let shown = "fn preview() -> PreviewHook {\n    param(ctx, \"draw\")\n}\nfn script() {}";
    assert_eq!(read_code(shown), "fn script() {}");
}

#[test]
fn the_row_scan_finds_a_missing_ruling_a_build_item_name_and_an_unpaired_row() {
    let note = "| # | Name | Engine |\n| --- | --- | --- |\n| 1 | A | Activate ([[R384]]) into a zone ([[R64]]). |\n| T-water | W | Bounce ([[R692]]). |\n";
    let script = |header: &str| format!("{header}\n\nfn r64_lands() {{}}\n");
    let c001 = script("//! SPEC §8.15 S++ #1 A (R384, R64).");
    let water = script("//! SPEC §8.15 S++ T-water Water (R692).");
    let scripts = |c001: &str, water_name: &str| {
        vec![
            ("c001_a.rs".to_string(), c001.to_string()),
            (water_name.to_string(), water.clone()),
        ]
    };
    assert!(row_audit_gaps(note, &[], &scripts(&c001, "t_water.rs")).is_empty());
    assert_eq!(
        row_audit_gaps(note, &[], &scripts(&c001.replace("R64)", "R640)"), "t_water.rs")),
        vec!["c001_a.rs: its header cites no R64".to_string()]
    );
    assert_eq!(
        row_audit_gaps(
            note,
            &[],
            &scripts(&format!("{c001}\n    fn b5_lands() {{}}\n"), "t_water.rs")
        ),
        vec!["c001_a.rs:5: a test named for a build item".to_string()]
    );
    assert_eq!(
        row_audit_gaps(note, &[], &scripts(&c001, "t_ice.rs")),
        vec![
            "row t_water.: no script".to_string(),
            "t_ice.rs: no row".to_string()
        ]
    );
}

#[test]
fn the_row_scan_finds_a_header_whose_first_line_names_no_section_8_row() {
    let gaps = |first: &str| first_line_gaps(&[("c064_x.rs".to_string(), format!("{first}\n//! (R64).\n"))]);
    for cited in [
        "//! S++ #1 A (SPEC §8.15 row 1, R64).",
        "//! T-water Water (SPEC §7, R692).",
        "//! S+ T-warhero (SPEC §6.3, §8.12).",
    ] {
        assert!(gaps(cited).is_empty(), "{cited}");
    }
    for uncited in [
        "//! Meditative #64, X (docs/meditative-set.md M6).",
        "//! #64 X (SPEC §70).",
        "//! #64 X (SPEC §8, R64).",
        "//! X.\n//! Meditative #64 (SPEC §8.8 row 64).",
    ] {
        assert_eq!(
            gaps(uncited),
            vec!["c064_x.rs: its first line cites no §8 row nor SPEC §7".to_string()],
            "{uncited}"
        );
    }
}

#[test]
fn the_row_scan_pairs_a_sub_row_by_its_longest_prefix() {
    let full = "| 19 | T | [[R384]] [[R64]] |\n| 19.1 | W | [[R385]] |\n| 42 | Y | [[R638]] |\n| 112.1 | A | [[R64]] |\n| 112.10 | B | [[R385]] |\n";
    let scripts = |trowel: &str| {
        [
            ("c019_1_wall.rs", "//! #19.1 (R385)."),
            ("c019_trowel.rs", trowel),
            ("c042_5_year_plan.rs", "//! #42 (R638)."),
            ("c112_10_b.rs", "//! #112.10 (R385)."),
            ("c112_1_a.rs", "//! #112.1 (R64)."),
        ]
        .map(|(name, text)| (name.to_string(), text.to_string()))
    };
    assert!(row_audit_gaps(full, &[], &scripts("//! #19 (R384, R64).")).is_empty());
    assert_eq!(
        row_audit_gaps(full, &[], &scripts("//! #19 (R384).")),
        vec!["c019_trowel.rs: its header cites no R64".to_string()]
    );
    let no_sub_row = full.replace("| 19.1 | W | [[R385]] |\n", "");
    assert_eq!(
        row_audit_gaps(&no_sub_row, &[], &scripts("//! #19 (R384, R64).")),
        vec!["row c019_: 2 scripts".to_string()]
    );
}

#[test]
fn the_row_scan_pairs_a_numbered_token_row_with_its_padded_file() {
    let note = "| T-AI-1 | A | [[R64]] |\n| T-AI-10 | B | [[R385]] |\n| T-water | W | [[R692]] |\n";
    let scripts = |extra: &[&str]| {
        let mut all = vec![
            ("t_ai_01.rs", "//! T-AI-1 (R64)."),
            ("t_ai_10_salvage_protocol.rs", "//! T-AI-10 (R385)."),
            ("t_water.rs", "//! T-water (R692)."),
        ];
        all.extend(extra.iter().map(|name| (*name, "//! (R64).")));
        all.into_iter()
            .map(|(name, text)| (name.to_string(), text.to_string()))
            .collect::<Vec<_>>()
    };
    assert!(row_audit_gaps(note, &[], &scripts(&[])).is_empty());
    assert_eq!(
        row_audit_gaps(note, &[], &scripts(&["t_ai_1.rs"])),
        vec!["t_ai_1.rs: no row".to_string()]
    );
    assert_eq!(
        row_audit_gaps(note, &[], &scripts(&["t_ai_01_x.rs"])),
        vec!["row t_ai_01.: 2 scripts".to_string()]
    );
}

#[test]
fn the_row_scan_pairs_an_unpaired_token_with_its_section_7_key() {
    let note = "| 1 | A | [[R384]] |\n| T-water | W | [[R692]] |\n";
    let keys = |list: &[&str]| list.iter().map(|key| key.to_string()).collect::<Vec<_>>();
    let gaps = |keys: &[String], name: &str, header: &str| {
        let scripts = [
            ("c001_a.rs", "//! #1 A (R384)."),
            ("t_water.rs", "//! T-water W (SPEC §7, R692)."),
            (name, header),
        ]
        .map(|(name, text)| (name.to_string(), format!("{text}\nfn f() {{}}\n")));
        row_audit_gaps(note, keys, &scripts)
    };
    let rush = "//! T-rush Rush Token (SPEC §7, R275).";
    let no_row = vec!["t_rush.rs: no row".to_string()];
    assert!(gaps(&keys(&["T-rush"]), "t_rush.rs", rush).is_empty());
    assert_eq!(gaps(&keys(&["T-sheep"]), "t_rush.rs", rush), no_row);
    assert_eq!(
        gaps(&keys(&["T-rush"]), "t_rush.rs", "//! T-rush Rush (SPEC §8.1)."),
        no_row
    );
    assert_eq!(
        gaps(&keys(&["T-rush"]), "t_rush.rs", "//! T-rush Rush (SPEC §70)."),
        no_row
    );
    assert_eq!(
        gaps(
            &keys(&["T-rush"]),
            "t_rush.rs",
            "//! Rush (SPEC §7).\n//! T-rush."
        ),
        no_row
    );
    assert_eq!(
        gaps(&keys(&["T-AI-1"]), "t_rush.rs", "//! T-AI-10 (SPEC §7)."),
        no_row
    );
    assert_eq!(
        gaps(&keys(&["T-rush"]), "c002_x.rs", rush),
        vec!["c002_x.rs: no row".to_string()]
    );
    let paired = [
        ("c001_a.rs", "//! #1 A (R384)."),
        ("t_water.rs", "//! T-water W (SPEC §7)."),
    ]
    .map(|(name, text)| (name.to_string(), text.to_string()));
    assert_eq!(
        row_audit_gaps(note, &keys(&["T-water"]), &paired),
        vec!["t_water.rs: its header cites no R692".to_string()]
    );
}

#[test]
fn the_token_key_reader_takes_only_tokens() {
    let catalog = r#"{
        "core-t-rush": { "index": "T-rush", "token": true },
        "stinkyscape-t-dormant-starship": { "index": "T-dormant-starship", "token": false },
        "core-051-1": { "index": "51.1", "token": true },
        "core-001": { "index": "1" }
    }"#;
    assert_eq!(token_keys(catalog), vec!["T-rush".to_string()]);
}

#[test]
fn v28_no_typescript_is_left_where_the_rust_replaced_it() {
    let root = repo();
    let mut left = Vec::new();
    for dir in ["packages", "apps/server", "ladder"] {
        sources(&root.join(dir), &mut left);
    }
    assert!(
        left.is_empty(),
        "TypeScript the Rust replaced is still here (V28): {left:?}"
    );
}

/// ci.yml's `rust-test` groups (.github/ci/rust-test.toml) by their `scripts/ci-scope.sh` line, each
/// with its packages. The empty list is the last group's: every other package but `rust_sims` (#9719).
const RUST_GROUPS: &[(&str, &[&str])] = &[
    ("rust_engine_rules", &["jackioh-engine"]),
    ("rust_engine", &["jackioh-engine"]),
    ("rust_cards_lib", &["jackioh-cards"]),
    ("rust_cards", &["jackioh-cards"]),
    ("rust_server", &["jackioh-server"]),
    ("rust_ai", &["jackioh-ai"]),
    ("rust_ai_slow", &["jackioh-ai"]),
    ("rust_tools_wasm", &[]),
    ("rust_sims", &["jackioh-tools"]),
];

/// Crates no simulated game reaches, so `rust_sims` skips them (#9719).
const SIMS_SKIPPED_CRATES: &[&str] = &["jackioh-shared", "jackioh-scans"];

static SCRATCH: AtomicUsize = AtomicUsize::new(0);

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn scope_lines(files: &[(&str, &str)]) -> Vec<(String, bool)> {
    let tmp = TempRepo::new();
    let dir = tmp.path();
    tmp.write("README.md", "start\n");
    tmp.commit("start");
    tmp.git(&["tag", "base"]);
    for &(path, content) in files {
        tmp.write(path, content);
    }
    tmp.commit("change");
    let out = Command::new("sh")
        .arg(repo().join("scripts/ci-scope.sh"))
        .args(["base", "HEAD"])
        .current_dir(dir)
        .output()
        .expect("sh runs");
    drop(tmp);
    assert!(
        out.status.success(),
        "scripts/ci-scope.sh: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|line| {
            let (name, value) = line
                .split_once('=')
                .unwrap_or_else(|| panic!("not a `name=value` line: {line}"));
            (name.to_string(), value == "true")
        })
        .collect()
}

#[derive(Clone)]
struct Package {
    name: String,
    dir: String,
    deps: Vec<String>,
}

fn workspace_packages(metadata: &Value) -> Vec<Package> {
    let root = Path::new(metadata["workspace_root"].as_str().expect("workspace_root"));
    metadata["packages"]
        .as_array()
        .expect("packages")
        .iter()
        .map(|package| {
            let manifest = Path::new(package["manifest_path"].as_str().expect("manifest_path"));
            let dir = manifest
                .parent()
                .and_then(|dir| dir.strip_prefix(root).ok())
                .expect("a crate inside the workspace")
                .components()
                .map(|part| part.as_os_str().to_string_lossy().to_string())
                .collect::<Vec<_>>()
                .join("/");
            let mut deps: Vec<String> = Vec::new();
            for dependency in package["dependencies"].as_array().expect("dependencies") {
                let name = dependency["name"].as_str().expect("a dependency's name");
                if dependency["path"].is_string() && !deps.iter().any(|known| known == name) {
                    deps.push(name.to_string());
                }
            }
            Package {
                name: package["name"].as_str().expect("name").to_string(),
                dir,
                deps,
            }
        })
        .collect()
}

/// The scans run on every change in a CI job that compiles nothing else, so a JackiOh crate linked here
/// would put that crate's build back in front of every pull request (#9544).
#[test]
fn scans_links_no_jackioh_crate() {
    let packages = workspace_packages(&metadata());
    let scans = packages
        .iter()
        .find(|package| package.dir == "crates/scans")
        .expect("crates/scans");
    assert_eq!(
        scans.deps,
        Vec::<String>::new(),
        "crates/scans links a crate of this workspace"
    );
}

fn metadata() -> Value {
    let out = Command::new(env!("CARGO"))
        .args(["metadata", "--no-deps", "--format-version", "1", "--offline"])
        .current_dir(repo())
        .output()
        .expect("cargo metadata runs");
    assert!(
        out.status.success(),
        "cargo metadata: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).expect("cargo metadata's JSON")
}

fn tested_by(group: &[&str], packages: &[Package]) -> Vec<String> {
    if !group.is_empty() {
        return group.iter().map(|name| name.to_string()).collect();
    }
    packages
        .iter()
        .filter(|package| {
            !RUST_GROUPS
                .iter()
                .filter(|(line, _)| *line != "rust_sims")
                .any(|(_, named)| named.contains(&package.name.as_str()))
        })
        .map(|package| package.name.clone())
        .collect()
}

fn closure_for(line: &str, group: &[&str], packages: &[Package]) -> Vec<String> {
    let mut reached = tested_by(group, packages);
    let mut next = 0;
    while next < reached.len() {
        let name = reached[next].clone();
        next += 1;
        for package in packages.iter().filter(|package| package.name == name) {
            for dep in &package.deps {
                if line == "rust_sims" && SIMS_SKIPPED_CRATES.contains(&dep.as_str()) {
                    continue;
                }
                if !reached.contains(dep) {
                    reached.push(dep.clone());
                }
            }
        }
    }
    reached
}

fn rust_group_mismatches(packages: &[Package]) -> Vec<String> {
    let closures: Vec<Vec<String>> = RUST_GROUPS
        .iter()
        .map(|(line, group)| closure_for(line, group, packages))
        .collect();
    let mut mismatches = Vec::new();
    for package in packages {
        let expected: Vec<&str> = RUST_GROUPS
            .iter()
            .zip(&closures)
            .filter(|(_, reached)| reached.contains(&package.name))
            .map(|((line, _), _)| *line)
            .collect();
        let lines = scope_lines(&[(&format!("{}/src/lib.rs", package.dir), "x\n")]);
        let rust: Vec<&(String, bool)> = lines
            .iter()
            .filter(|(name, _)| name.starts_with("rust_"))
            .collect();
        assert_eq!(
            rust.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>(),
            RUST_GROUPS.iter().map(|(line, _)| *line).collect::<Vec<_>>(),
            "scripts/ci-scope.sh's Rust lines are not ci.yml's groups"
        );
        let actual: Vec<&str> = rust
            .iter()
            .filter(|(_, on)| *on)
            .map(|(name, _)| name.as_str())
            .collect();
        if actual != expected {
            mismatches.push(format!(
                "{}: scripts/ci-scope.sh turns on {actual:?} but the crate graph needs {expected:?}",
                package.dir
            ));
        }
    }
    mismatches
}

#[test]
fn ci_scope_runs_each_rust_group_for_every_crate_it_builds_on() {
    let packages = workspace_packages(&metadata());
    assert!(
        packages.iter().any(|package| package.dir == "crates/engine"),
        "cargo metadata named no crates/engine"
    );
    let mismatches = rust_group_mismatches(&packages);
    assert!(
        mismatches.is_empty(),
        "update the crate map in scripts/ci-scope.sh (and .github/ci/rust-test.toml's groups for a new crate): {mismatches:#?}"
    );
}

#[test]
fn ci_scope_check_finds_a_crate_or_a_path_dependency_the_map_lacks() {
    let packages = workspace_packages(&metadata());

    let mut with_crate = packages.clone();
    with_crate.push(Package {
        name: "jackioh-scratch".into(),
        dir: "crates/scratch".into(),
        deps: vec!["jackioh-engine".into()],
    });
    let mismatches = rust_group_mismatches(&with_crate);
    assert!(
        mismatches
            .iter()
            .any(|mismatch| mismatch.starts_with("crates/scratch:")),
        "{mismatches:#?}"
    );

    let mut with_dependency = packages;
    for package in &mut with_dependency {
        if package.name == "jackioh-server" {
            package.deps.push("jackioh-tools".into());
        }
    }
    let mismatches = rust_group_mismatches(&with_dependency);
    assert!(
        mismatches
            .iter()
            .any(|mismatch| mismatch.starts_with("crates/tools:")),
        "{mismatches:#?}"
    );
}

/// What `patches ship` wrote for v0.6.6d (#4089, #4094).
const SHIP_FILES: [&str; 7] = [
    "crates/cards/patches/card_metrics/v0.6.6d.json",
    "crates/cards/patches/patches.json",
    "crates/cards/patches/pending/tag-scan.json",
    "crates/cards/patches/shipped.json",
    "crates/cards/patches/deltas/v0.6.6d.json",
    "crates/cards/patches/order.json",
    "crates/server/.env.example",
];

fn scope_of(paths: &[&str]) -> Vec<(String, bool)> {
    let files: Vec<(&str, &str)> = paths.iter().map(|path| (*path, "x\n")).collect();
    scope_lines(&files)
}

fn line_is(lines: &[(String, bool)], name: &str) -> bool {
    lines
        .iter()
        .find(|(line, _)| line == name)
        .unwrap_or_else(|| panic!("no `{name}` line"))
        .1
}

#[test]
fn ci_scope_narrows_a_patches_ship_to_the_groups_that_read_what_it_writes() {
    let lines = scope_of(&SHIP_FILES);
    let on: Vec<&str> = lines
        .iter()
        .filter(|(_, value)| *value)
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(
        on,
        [
            "full",
            "rust_cards_lib",
            "rust_cards",
            "rust_server",
            "rust_tools_wasm",
            // On for every diff past the skip list (#6039, #9544).
            "scans",
            "jackioh_build",
            "jackioh_checks"
        ]
    );
    for name in ["e2e", "web", "db_deploy", "rust_ai_slow", "rust_sims", "clippy"] {
        assert!(!line_is(&lines, name), "{name}");
    }
}

#[test]
fn ci_scope_leaves_a_patches_ship_plus_an_unrelated_file_at_its_old_scope() {
    let mut paths = SHIP_FILES.to_vec();
    paths.push("crates/engine/src/state.rs");
    let lines = scope_of(&paths);
    for name in ["e2e", "web", "rust_ai_slow", "rust_engine", "db_deploy"] {
        assert!(line_is(&lines, name), "{name}");
    }
}

/// The file paths `text` includes: the literal after `include_str!(` or `include_bytes!(`, relative
/// to the file (`false`), or after `env!("CARGO_MANIFEST_DIR"),` in a `concat!`, relative to the
/// crate (`true`), each with its line. Any other argument names no path of its own.
fn outside_includes(text: &str) -> Vec<(usize, String, bool)> {
    let markers = [
        ("include_str!(", false),
        ("include_bytes!(", false),
        ("env!(\"CARGO_MANIFEST_DIR\"),", true),
    ];
    let mut out = Vec::new();
    for (marker, from_crate) in markers {
        let mut from = 0;
        while let Some(found) = text[from..].find(marker) {
            let start = from + found + marker.len();
            from = start;
            let rest = text[start..].trim_start();
            let Some(literal) = rest.strip_prefix('"') else {
                continue;
            };
            let Some(end) = literal.find('"') else {
                continue;
            };
            let at = text.len() - rest.len();
            out.push((
                text[..at].matches('\n').count() + 1,
                literal[..end].to_string(),
                from_crate,
            ));
        }
    }
    out
}

fn file_string_consts(text: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for line in text.lines() {
        let mut rest = line.trim_start();
        if let Some(after_pub) = rest.strip_prefix("pub")
            && (after_pub.is_empty()
                || !after_pub.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_'))
        {
            rest = after_pub.trim_start();
            if let Some(after_open) = rest.strip_prefix('(')
                && let Some(close) = after_open.find(')')
            {
                rest = after_open[close + 1..].trim_start();
            }
        }
        let Some(after_const) = rest.strip_prefix("const ") else {
            continue;
        };
        let name: String = after_const
            .chars()
            .take_while(|c| !c.is_whitespace() && !matches!(c, ':' | ';' | '='))
            .collect();
        if name.is_empty() {
            continue;
        }
        let Some((_, value)) = after_const[name.len()..].split_once('=') else {
            continue;
        };
        let value = value.trim_start();
        let Some(inner) = value.strip_prefix('"') else {
            continue;
        };
        let Some(end) = inner.find('"') else {
            continue;
        };
        out.insert(name, inner[..end].to_string());
    }
    out
}

/// The repository paths `text` reads at run time: the argument of `repo_root().join(…)` or
/// `repo().join(…)`, relative to the repository root (`false`), or of
/// `Path::new(env!("CARGO_MANIFEST_DIR")).join(…)` or `PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(…)`,
/// relative to the crate (`true`), each with its line: a string literal or a same-file const, with
/// chained `.join("…")` literals appended. A variable, or a const on any other receiver, reads no
/// path. A literal joined to any other receiver (a root passed in, #5723) reads from the repository
/// root (`false`) when it holds a directory and names a file under `root`, on a line no marker above
/// reads.
fn outside_runtime_reads(text: &str, root: &Path) -> Vec<(usize, String, bool)> {
    let consts = file_string_consts(text);
    let markers = [
        ("repo_root().join(", false),
        ("repo().join(", false),
        ("Path::new(env!(\"CARGO_MANIFEST_DIR\")).join(", true),
        ("PathBuf::from(env!(\"CARGO_MANIFEST_DIR\")).join(", true),
    ];
    let mut out = Vec::new();
    for (marker, from_crate) in markers {
        let mut from = 0;
        while let Some(found) = text[from..].find(marker) {
            let marker_at = from + found;
            from = marker_at + marker.len();
            let rest = text[from..].trim_start();
            let (mut joined, mut after) = if let Some(literal) = rest.strip_prefix('"') {
                let Some(end) = literal.find('"') else {
                    continue;
                };
                (literal[..end].to_string(), &literal[end + 1..])
            } else {
                let len = rest
                    .bytes()
                    .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
                    .count();
                if len == 0 {
                    continue;
                }
                let Some(value) = consts.get(&rest[..len]) else {
                    continue;
                };
                (value.clone(), &rest[len..])
            };
            let trimmed = after.trim_start();
            let Some(after_paren) = trimmed.strip_prefix(')') else {
                continue;
            };
            after = after_paren;
            loop {
                let chained = after.trim_start();
                let Some(inner) = chained.strip_prefix(".join(") else {
                    break;
                };
                let inner = inner.trim_start();
                let Some(literal) = inner.strip_prefix('"') else {
                    break;
                };
                let Some(end) = literal.find('"') else {
                    break;
                };
                let after_literal = literal[end + 1..].trim_start();
                let Some(after_close) = after_literal.strip_prefix(')') else {
                    break;
                };
                joined.push('/');
                joined.push_str(&literal[..end]);
                after = after_close;
            }
            out.push((text[..marker_at].matches('\n').count() + 1, joined, from_crate));
        }
    }
    let mut from = 0;
    while let Some(found) = text[from..].find(".join(\"") {
        let join_at = from + found;
        let start = join_at + ".join(\"".len();
        from = start;
        let Some(end) = text[start..].find('"') else {
            continue;
        };
        let literal = &text[start..start + end];
        if !literal.contains('/') || !text[start + end + 1..].trim_start().starts_with(')') {
            continue;
        }
        let line = text[..join_at].matches('\n').count() + 1;
        if out.iter().any(|(read, _, _)| *read == line) {
            continue;
        }
        let Some(path) = fold(Path::new(literal)) else {
            continue;
        };
        if !path.is_empty() && root.join(&path).is_file() {
            out.push((line, literal.to_string(), false));
        }
    }
    out
}

fn fold(path: &Path) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                parts.pop()?;
            }
            Component::Normal(part) => parts.push(part.to_string_lossy().to_string()),
            Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    Some(parts.join("/"))
}

/// The `.cy.ts`/`.cy.tsx` specs under a browser-helper tree (#8536).
fn ts_sources(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if entry.file_name() != "node_modules" {
                ts_sources(&path, out);
            }
        } else if path.extension().is_some_and(|ext| ext == "ts" || ext == "tsx") {
            out.push(path);
        }
    }
}

/// Files a crate's tests read that a `jackioh` command CI runs for every diff checks too, so a change to
/// one alone runs no test group for it (#9544).
const CHECKED_BY_COMMAND: &[&str] = &[
    // `jackioh patches check` reads it with the same `read_technical` (crates/tools/src/technical.rs).
    "crates/cards/patches/technical.json",
];

#[test]
fn ci_scope_runs_a_crates_groups_for_every_file_it_includes_from_outside_it() {
    let root = repo();
    let packages = workspace_packages(&metadata());
    let mut found: Vec<String> = Vec::new();
    let mut missed: Vec<String> = Vec::new();
    for package in &packages {
        let testing: Vec<&str> = RUST_GROUPS
            .iter()
            .filter(|(_, group)| tested_by(group, &packages).contains(&package.name))
            .map(|(line, _)| *line)
            .collect();
        let mut files = Vec::new();
        rust_sources(&root.join(&package.dir), &mut files);
        for file in files {
            let relative = fold(file.strip_prefix(&root).unwrap_or(&file)).unwrap_or_default();
            if relative == "crates/scans/tests/acceptance.rs" {
                continue;
            }
            if packages.iter().any(|other| {
                other.dir.len() > package.dir.len() && relative.starts_with(&format!("{}/", other.dir))
            }) {
                continue;
            }
            let Ok(text) = fs::read_to_string(&file) else {
                continue;
            };
            let mut check = |line: usize, literal: &str, base: &Path| {
                let Some(path) = fold(&base.join(literal.trim_start_matches('/'))) else {
                    missed.push(format!("{relative}:{line}: {literal} leaves the repository"));
                    return;
                };
                if path.is_empty() {
                    return;
                }
                if path.starts_with(&format!("{}/", package.dir)) {
                    return;
                }
                let ignored = Command::new("git")
                    .args(["check-ignore", "-q", &path])
                    .current_dir(&root)
                    .status()
                    .expect("git runs");
                // 0 is ignored, 1 is not; anything else is git's error (no repository, as in
                // cargo-mutants' copy of the tree).
                let ignored = match ignored.code() {
                    Some(0) => true,
                    Some(1) => false,
                    _ => !root.join(&path).exists(),
                };
                if ignored {
                    return;
                }
                found.push(path.clone());
                if CHECKED_BY_COMMAND.contains(&path.as_str()) {
                    return;
                }
                let check = if root.join(&path).is_dir() {
                    format!("{path}/lib.rs")
                } else {
                    path.clone()
                };
                let on = scope_lines(&[(check.as_str(), "x\n")]);
                if !on
                    .iter()
                    .any(|(name, on)| *on && testing.contains(&name.as_str()))
                {
                    missed.push(format!(
                        "{relative}:{line} includes {path}, but scripts/ci-scope.sh runs none of {testing:?} for it"
                    ));
                }
            };
            for (line, literal, from_crate) in outside_includes(&text) {
                let base = if from_crate {
                    PathBuf::from(&package.dir)
                } else {
                    Path::new(&relative)
                        .parent()
                        .unwrap_or(Path::new(""))
                        .to_path_buf()
                };
                check(line, &literal, &base);
            }
            for (line, literal, from_crate) in outside_runtime_reads(&text, &root) {
                let base = if from_crate {
                    PathBuf::from(&package.dir)
                } else {
                    PathBuf::new()
                };
                check(line, &literal, &base);
            }
        }
    }
    for expected in [
        "docs/radiant-audit.md",
        "e2e/support/config.ts",
        "crates/server/migrations/0068_v0_5_retcon.sql",
    ] {
        assert!(
            found.iter().any(|path| path == expected),
            "the scan found no include of {expected}: {found:?}"
        );
    }
    assert!(
        missed.is_empty(),
        "give each file its crate's groups in scripts/ci-scope.sh: {missed:#?}"
    );
}

#[test]
fn ci_scope_include_scan_finds_each_literal_path() {
    let text = "const A: &str = include_str!(\"../../docs/x.json\");\nconst B: &str = concat!(\n    env!(\"CARGO_MANIFEST_DIR\"),\n    \"/../../e2e/y.ts\"\n);\nconst C: &[u8] = include_bytes!(concat!(env!(\"OUT_DIR\"), \"/z\"));\n";
    assert_eq!(
        outside_includes(text),
        [
            (1, "../../docs/x.json".to_string(), false),
            (4, "/../../e2e/y.ts".to_string(), true),
        ]
    );
}

#[test]
fn ci_scope_runtime_scan_finds_each_repo_read() {
    let text = "const REL: &str = \"crates/server/migrations\";\nlet a = repo_root().join(REL).join(\"0068_v0_5_retcon.sql\");\nlet b = repo_root().join(\"crates/cards/catalog.json\");\nlet c = Path::new(env!(\"CARGO_MANIFEST_DIR\")).join(\"../../Cargo.lock\");\nlet d = PathBuf::from(env!(\"CARGO_MANIFEST_DIR\")).join(\"migrations\");\nlet e = repo().join(REL);\nlet f = root.join(REL);\nlet g = repo_root.join(REL);\nlet h = repo_root().join(&path);\nlet i = root.join(\"scripts/comments-go.go\");\nlet j = dir.join(\"README.md\");\nlet k = dir.join(\"src/lib.rs\");\n";
    assert_eq!(
        outside_runtime_reads(text, &repo()),
        [
            (
                2,
                "crates/server/migrations/0068_v0_5_retcon.sql".to_string(),
                false
            ),
            (3, "crates/cards/catalog.json".to_string(), false),
            (6, "crates/server/migrations".to_string(), false),
            (4, "../../Cargo.lock".to_string(), true),
            (5, "migrations".to_string(), true),
            (10, "scripts/comments-go.go".to_string(), false),
        ]
    );
}

/// `line` with the inside of each single-line string literal cut out, so a brace in a format string
/// is no block's.
fn without_string_contents(line: &str) -> String {
    let mut out = String::new();
    let mut in_string = false;
    let mut escaped = false;
    for c in line.chars() {
        if !in_string {
            out.push(c);
            in_string = c == '"';
        } else if escaped {
            escaped = false;
        } else if c == '\\' {
            escaped = true;
        } else if c == '"' {
            out.push(c);
            in_string = false;
        }
    }
    out
}

const OTHER_MODULES: [&str; 2] = ["crate::", "super::"];

/// The 1-based lines of `text` that name `OTHER_MODULES`, comments aside, outside its `#[cfg(test)]`
/// items: the code a shipped `jackioh replay` runs.
fn module_paths_outside_tests(text: &str) -> Vec<usize> {
    let mut found = Vec::new();
    let mut test_item: Option<(i32, bool)> = None;
    for (index, line) in without_line_comments(text).lines().enumerate() {
        let code = without_string_contents(line);
        match test_item {
            None if code.trim() == "#[cfg(test)]" => test_item = Some((0, false)),
            None => {
                if OTHER_MODULES.iter().any(|path| code.contains(path)) {
                    found.push(index + 1);
                }
            }
            Some((depth, opened)) => {
                let depth = depth
                    + code
                        .chars()
                        .map(|c| match c {
                            '{' => 1,
                            '}' => -1,
                            _ => 0,
                        })
                        .sum::<i32>();
                let opened = opened || code.contains('{');
                let ended = if opened {
                    depth <= 0
                } else {
                    code.trim_end().ends_with(';')
                };
                test_item = if ended { None } else { Some((depth, opened)) };
            }
        }
    }
    found
}

#[test]
fn ci_scope_e2e_replay_names_no_module_the_e2e_case_leaves_off() {
    let file = "crates/tools/src/replay.rs";
    let text = fs::read_to_string(repo().join(file)).expect(file);
    let lines = module_paths_outside_tests(&text);
    assert!(
        lines.is_empty(),
        "{file}:{lines:?}: `jackioh replay`, which e2e specs 01 and 13 run, now reaches another module of the crate, so a change to that module can change what e2e checks: add its file to the keep-on arm of scripts/ci-scope.sh's e2e case (`crates/tools/src/main.rs | replay.rs | catalog.rs | patches.rs`), which leaves e2e off for the rest of crates/tools/src/"
    );
}

#[test]
fn ci_scope_e2e_module_scan_finds_each_path_outside_tests() {
    let text = r#"use crate::fuzz::decks_for_seed;

/// A doc comment naming crate::duos_fuzz is no call.
pub fn run() {
    crate::classify::run();
    super::fuzz::run();
}

#[cfg(test)]
const SEEDS: u32 = 8;

#[cfg(test)]
pub(crate) fn helper() -> String {
    crate::fuzz::decks_for_seed(1);
    format!("{")
}

#[cfg(test)]
mod tests {
    use crate::fuzz::decks_for_seed;
}

pub fn after() {
    crate::patches::repo_root();
}
"#;
    assert_eq!(module_paths_outside_tests(text), [1, 5, 6, 24]);
}

/// The modules scripts/mutants.sh skips the simulations for: the files its first tools shard hands
/// cargo-mutants with `-f`, so the list the script itself read.
fn tools_no_sim_modules() -> BTreeSet<String> {
    let (tmp, script, log) = mutants_script_harness();
    let out = run_harness_script(&tmp, &script, &log, &["tools", "0"]);
    assert!(
        out.status.success(),
        "tools 0: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let run = logged_calls(&log, "--output");
    assert_eq!(run.len(), 1, "tools 0 ran no single shard: {run:?}");
    run[0]
        .windows(2)
        .filter(|pair| pair[0] == "-f")
        .map(|pair| {
            pair[1]
                .strip_prefix("crates/tools/src/")
                .and_then(|file| file.strip_suffix(".rs"))
                .unwrap_or_else(|| panic!("{} is no file of crates/tools/src", pair[1]))
                .to_string()
        })
        .collect()
}

#[test]
fn mutants_no_simulation_reaches_a_file_the_tools_shards_skip_them_for() {
    let list = tools_no_sim_modules();
    let source = |name: &str| fs::read_to_string(repo().join(format!("crates/tools/src/{name}.rs"))).ok();
    let valid = sim_module_names(&source("main").expect("crates/tools/src/main.rs"));
    let off: BTreeSet<String> = valid
        .iter()
        .filter(|name| {
            let path = format!("crates/tools/src/{name}.rs");
            !line_is(&scope_lines(&[(path.as_str(), "x\n")]), "rust_sims")
        })
        .cloned()
        .collect();
    assert_eq!(
        list, off,
        "scripts/mutants.sh's tools_no_sim (left) reads another list than the modules scripts/ci-scope.sh leaves rust_sims off for (right)"
    );
    let skipped_yet_reached = |get: &dyn Fn(&str) -> Option<String>| -> Vec<String> {
        let (reached, _) = sims_reachable(get, &valid);
        list.intersection(&reached).cloned().collect()
    };
    let bad = skipped_yet_reached(&source);
    assert!(
        bad.is_empty(),
        "a simulation reaches {bad:?}, which the tools shards skip the simulations for: take them out of scripts/ci-scope.sh's arm, or stop the reach"
    );
    // The same scan fails on a path planted in a simulation, or in a module (`gate`) one reaches.
    for host in ["fuzz", "gate"] {
        let planted = |name: &str| {
            let text = source(name)?;
            Some(if name == host {
                format!("{text}\nfn planted() {{\n    crate::spec::check();\n}}\n")
            } else {
                text
            })
        };
        let bad = skipped_yet_reached(&planted);
        assert!(
            bad.contains(&"spec".to_string()),
            "crate::spec:: planted in {host}.rs passes: {bad:?}"
        );
    }
}

#[test]
fn mutants_stops_when_ci_scope_lists_no_unreached_module() {
    let (tmp, script, log) = mutants_script_harness();
    tmp.write("scripts/ci-scope.sh", "#!/bin/sh\n");
    let out = run_harness_script(&tmp, &script, &log, &["tools", "0"]);
    assert!(!out.status.success(), "an empty list ran a shard");
    assert!(
        logged_calls(&log, "--output").is_empty(),
        "an empty list ran cargo-mutants"
    );
}

/// scripts/mutants.sh in a scratch repository with a stub `cargo` first on `PATH`: canned
/// `--list` answers (twelve `-f`, ten `-e`, twenty-two whole) and every call's args in the log.
fn mutants_script_harness() -> (TempRepo, PathBuf, PathBuf) {
    let tmp = TempRepo::new();
    tmp.write(
        "scripts/mutants.sh",
        &fs::read_to_string(repo().join("scripts/mutants.sh")).expect("scripts/mutants.sh reads"),
    );
    tmp.write(
        "scripts/ci-scope.sh",
        &fs::read_to_string(repo().join("scripts/ci-scope.sh")).expect("scripts/ci-scope.sh reads"),
    );
    tmp.write(
        ".cargo/mutants.toml",
        &fs::read_to_string(repo().join(".cargo/mutants.toml")).expect(".cargo/mutants.toml reads"),
    );
    let bin = tmp.path().join("bin");
    fs::create_dir_all(&bin).expect("a bin dir");
    tmp.write(
        "bin/cargo",
        "#!/bin/sh\nlog=\"$STUB_LOG\"\necho \"$@\" >>\"$log\"\ncase \" $* \" in\n*\" --list \"*)\ncase \" $* \" in\n*\" -f \"*) base=spec; count=12 ;;\n*\" -e \"*) base=fuzz; count=10 ;; \n*) base=whole; count=22 ;; \nesac\ni=1\nwhile [ \"$i\" -le \"$count\" ]; do\necho \"crates/tools/src/$base.rs:$i:1: replace + with - in run\"\ni=$((i + 1))\ndone\n;;\nesac\nexit 0\n",
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(tmp.path().join("bin/cargo"), fs::Permissions::from_mode(0o755))
            .expect("the stub cargo runs");
    }
    let log = tmp.path().join("stub.log");
    fs::write(&log, "").expect("a stub log");
    let script = tmp.path().join("scripts/mutants.sh");
    (tmp, script, log)
}

/// The lines of `log` holding `needle`, each as its words.
fn logged_calls(log: &Path, needle: &str) -> Vec<Vec<String>> {
    fs::read_to_string(log)
        .expect("the stub log reads")
        .lines()
        .filter(|line| line.contains(needle))
        .map(|line| line.split_whitespace().map(str::to_string).collect())
        .collect()
}

/// Runs `sh script tools…` with the stub `cargo` first on `PATH`; the log holds every call.
fn run_harness_script(tmp: &TempRepo, script: &Path, log: &Path, args: &[&str]) -> std::process::Output {
    fs::write(log, "").expect("a fresh stub log");
    let path = format!(
        "{}:{}",
        tmp.path().join("bin").display(),
        std::env::var("PATH").unwrap_or_default()
    );
    Command::new("sh")
        .arg(script)
        .args(args)
        .env("PATH", path)
        .env("STUB_LOG", log)
        .env("MUTANTS_SHARD_SIZE", "5")
        .current_dir(tmp.path())
        .output()
        .expect("sh runs")
}

#[test]
fn mutants_tools_shards_split_by_what_a_simulation_reaches() {
    let (tmp, script, log) = mutants_script_harness();
    let expected = [
        ("0/3", true),
        ("1/3", true),
        ("2/3", true),
        ("0/2", false),
        ("1/2", false),
    ];
    for (k, (shard, first)) in expected.iter().enumerate() {
        let out = run_harness_script(&tmp, &script, &log, &["tools", &k.to_string()]);
        assert!(
            out.status.success(),
            "tools {k}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let shard_calls = logged_calls(&log, &format!("--shard {shard}"));
        assert_eq!(
            shard_calls.len(),
            2,
            "tools {k} logged no half of its own (--shard {shard}): {}",
            fs::read_to_string(&log).unwrap_or_default()
        );
        let run = logged_calls(&log, "--output");
        assert_eq!(
            run.len(),
            1,
            "tools {k} ran no single shard: {}",
            fs::read_to_string(&log).unwrap_or_default()
        );
        let has = |word: &str| run[0].iter().any(|found| found == word);
        assert!(
            has("--shard") && has(shard),
            "tools {k}'s run carries no --shard {shard}: {:?}",
            run[0]
        );
        if *first {
            assert!(
                has("-f"),
                "tools {k}'s run is not the listed files' half: {:?}",
                run[0]
            );
            for skip in ["fuzz::", "selfplay::", "assault_sim::"] {
                assert!(has(skip), "tools {k}'s run skips no {skip}: {:?}", run[0]);
            }
        } else {
            assert!(has("-e"), "tools {k}'s run is not the rest's half: {:?}", run[0]);
            assert!(
                !has("--cargo-test-arg"),
                "tools {k}'s run skips the simulations outside the first half: {:?}",
                run[0]
            );
        }
    }
    drop(tmp);
}

#[test]
fn mutants_tools_run_without_a_shard_runs_whole_with_the_whole_suite() {
    let (tmp, script, log) = mutants_script_harness();
    let out = run_harness_script(&tmp, &script, &log, &["tools"]);
    assert!(
        out.status.success(),
        "tools without a k: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = fs::read_to_string(&log).unwrap_or_default();
    assert!(
        !text.contains("--shard"),
        "tools without a k shards its run: {text}"
    );
    assert!(
        !text.contains("--cargo-test-arg"),
        "tools without a k skips the simulations: {text}"
    );
    assert_eq!(
        logged_calls(&log, "--output").len(),
        1,
        "tools without a k runs no single whole run: {text}"
    );
    drop(tmp);
}

#[test]
fn mutants_in_diff_skips_the_simulations_only_for_unreached_files() {
    let (tmp, script, log) = mutants_script_harness();
    tmp.write("crates/tools/src/spec.rs", "pub fn check() {}\n");
    tmp.write("crates/tools/src/fuzz.rs", "pub fn run() {}\n");
    tmp.write("crates/tools/src/gate.rs", "pub fn run() {}\n");
    tmp.git(&["add", "-A"]);
    tmp.git(&["commit", "-q", "-m", "start"]);
    tmp.git(&["tag", "base"]);
    let in_diff = |message: &str| {
        let out = run_harness_script(&tmp, &script, &log, &["--in-diff", "base"]);
        assert!(
            out.status.success(),
            "{message}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let run = logged_calls(&log, "--in-diff");
        assert_eq!(
            run.len(),
            1,
            "{message} ran no single --in-diff: {}",
            fs::read_to_string(&log).unwrap_or_default()
        );
        run.into_iter().next().expect("one --in-diff run")
    };
    fs::write(
        tmp.path().join("crates/tools/src/spec.rs"),
        "pub fn check() -> bool {\n    true\n}\n",
    )
    .expect("a changed spec.rs");
    tmp.git(&["add", "-A"]);
    tmp.git(&["commit", "-q", "-m", "spec"]);
    let run = in_diff("spec.rs alone");
    let has = |word: &str| run.iter().any(|found| found == word);
    for skip in ["fuzz::", "selfplay::", "assault_sim::"] {
        assert!(has(skip), "spec.rs alone skips no {skip}: {run:?}");
    }
    fs::write(
        tmp.path().join("crates/tools/src/fuzz.rs"),
        "pub fn run() -> bool {\n    true\n}\n",
    )
    .expect("a changed fuzz.rs");
    tmp.git(&["add", "-A"]);
    tmp.git(&["commit", "-q", "-m", "fuzz"]);
    let run = in_diff("spec.rs with fuzz.rs");
    assert!(
        !run.iter().any(|word| word == "--cargo-test-arg"),
        "spec.rs with fuzz.rs skips the simulations: {run:?}"
    );
    let gate = tmp.path().join("crates/tools/src/gate.rs");
    fs::remove_file(&gate).expect("gate.rs deletes");
    tmp.git(&["rm", "-q", "crates/tools/src/gate.rs"]);
    tmp.git(&["commit", "-q", "-m", "drop gate"]);
    let run = in_diff("spec.rs with a deleted gate.rs");
    assert!(
        !run.iter().any(|word| word == "--cargo-test-arg"),
        "spec.rs with a deleted gate.rs skips the simulations: {run:?}"
    );
    drop(tmp);
}

/// Simulation roots (#9719): what `jackioh fuzz` and the other simulations run.
const SIM_ROOTS: &[&str] = &["fuzz", "duos_fuzz", "selfplay", "assault_sim"];

/// `jackioh_wasm_core` calls a simulation may make (#9719).
const SIM_WASM_FNS: &[&str] = &["assault_content", "assault_day_deck"];

/// Module names from `main.rs`'s `mod` lines.
fn sim_module_names(main: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for line in without_line_comments(main).lines() {
        let line = without_string_contents(line);
        let Some(at) = line.find("mod ") else {
            continue;
        };
        let after = line[at + 4..].trim_start();
        let name: String = after.chars().take_while(|c| is_identifier(*c)).collect();
        if !name.is_empty() && after[name.len()..].trim_start().starts_with(';') {
            out.insert(name);
        }
    }
    out
}

/// Code without comments or string contents, so neither names a module.
fn sim_code(text: &str) -> String {
    text.lines()
        .map(|line| {
            without_string_contents(line)
                .split("//")
                .next()
                .unwrap_or("")
                .to_string()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Top-level modules `code` names through `crate::` or `super::` (the crate root here).
fn sim_refs(code: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = code;
    loop {
        let next = match (rest.find("crate::"), rest.find("super::")) {
            (Some(a), Some(b)) if b < a => (b, 7),
            (Some(a), _) => (a, 7),
            (None, Some(b)) => (b, 7),
            (None, None) => break,
        };
        rest = &rest[next.0 + next.1..];
        let trimmed = rest.trim_start();
        if let Some(inner) = trimmed.strip_prefix('{') {
            let Some(end) = inner.find('}') else {
                break;
            };
            for part in inner[..end].split(',') {
                let first = part.trim().split(':').next().unwrap_or("").trim();
                if !first.is_empty()
                    && first.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                    && !matches!(first, "self" | "super" | "crate")
                {
                    out.push(first.to_string());
                }
            }
            rest = &inner[end + 1..];
        } else {
            let len = trimmed
                .bytes()
                .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
                .count();
            if len == 0 {
                continue;
            }
            out.push(trimmed[..len].to_string());
            rest = &trimmed[len..];
        }
    }
    out
}

/// `jackioh_wasm_core` functions `code` names, grouped uses included.
fn sim_wasm_refs(code: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = code;
    while let Some(at) = rest.find("jackioh_wasm_core::") {
        rest = &rest[at + "jackioh_wasm_core::".len()..];
        let trimmed = rest.trim_start();
        if let Some(inner) = trimmed.strip_prefix('{') {
            let Some(end) = inner.find('}') else {
                break;
            };
            for part in inner[..end].split(',') {
                let name = part.trim().split(':').next().unwrap_or("").trim();
                if !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
                    out.push(name.to_string());
                }
            }
            rest = &inner[end + 1..];
        } else {
            let len = trimmed
                .bytes()
                .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
                .count();
            if len == 0 {
                continue;
            }
            out.push(trimmed[..len].to_string());
            rest = &trimmed[len..];
        }
    }
    out
}

/// Crate edges a reached simulation module must not name (#9719).
fn sim_crate_edges(code: &str) -> Vec<String> {
    let mut bad = Vec::new();
    if code.contains("jackioh_shared") {
        bad.push("jackioh_shared".to_string());
    }
    if code.contains("jackioh_scans") {
        bad.push("jackioh_scans".to_string());
    }
    for name in sim_wasm_refs(code) {
        if !SIM_WASM_FNS.contains(&name.as_str()) {
            bad.push(format!("jackioh_wasm_core::{name}"));
        }
    }
    bad
}

/// Modules the simulations reach, with who reached each, over `get` (name to text).
fn sims_reachable(
    get: &dyn Fn(&str) -> Option<String>,
    valid: &BTreeSet<String>,
) -> (BTreeSet<String>, BTreeMap<String, String>) {
    let mut seen = BTreeSet::new();
    let mut parent = BTreeMap::new();
    let mut queue: Vec<String> = SIM_ROOTS
        .iter()
        .filter(|root| valid.contains(**root))
        .map(|root| root.to_string())
        .collect();
    for root in queue.clone() {
        seen.insert(root);
    }
    while let Some(name) = queue.pop() {
        let Some(text) = get(&name) else {
            continue;
        };
        for dep in sim_refs(&sim_code(&text)) {
            if !valid.contains(&dep) || dep == name {
                continue;
            }
            if seen.insert(dep.clone()) {
                parent.insert(dep.clone(), name.clone());
                queue.push(dep);
            }
        }
    }
    (seen, parent)
}

#[test]
fn ci_scope_sims_reach_no_module_or_crate_the_map_leaves_off() {
    let main = fs::read_to_string(repo().join("crates/tools/src/main.rs")).expect("crates/tools/src/main.rs");
    let valid = sim_module_names(&main);
    assert!(
        SIM_ROOTS.iter().all(|root| valid.contains(*root)),
        "main.rs names {SIM_ROOTS:?}: {valid:?}"
    );
    let get = |name: &str| fs::read_to_string(repo().join(format!("crates/tools/src/{name}.rs"))).ok();
    let (reached, parent) = sims_reachable(&get, &valid);
    for must in ["golden", "gate", "run_sim"] {
        assert!(reached.contains(must), "the walk reached no {must}: {reached:?}");
    }
    let mut bad = Vec::new();
    for name in &reached {
        let Some(text) = get(name) else {
            continue;
        };
        for edge in sim_crate_edges(&sim_code(&text)) {
            bad.push(format!("crates/tools/src/{name}.rs names {edge}"));
        }
    }
    assert!(
        bad.is_empty(),
        "a reached module names a crate the map leaves off (#9719): {bad:?}"
    );
    let mut off = Vec::new();
    for name in &reached {
        let path = format!("crates/tools/src/{name}.rs");
        if !line_is(&scope_lines(&[(path.as_str(), "x\n")]), "rust_sims") {
            let via = parent
                .get(name)
                .map(String::as_str)
                .unwrap_or("a simulation root");
            off.push(format!(
                "{path} (reached via {via}): give it the simulations back in scripts/ci-scope.sh"
            ));
        }
    }
    assert!(
        off.is_empty(),
        "the map leaves off a module a simulation reaches (#9719): {off:?}"
    );
}

#[test]
fn ci_scope_sims_walk_finds_each_planted_edge() {
    let valid: BTreeSet<String> = ["fuzz", "stats", "gate", "arena"]
        .into_iter()
        .map(str::to_string)
        .collect();
    for text in [
        "pub fn run() { crate::stats::report(); }\n",
        "use crate::{gate, stats};\n",
        "use crate::{\n    gate,\n    stats,\n};\n",
        "#[cfg(test)]\nmod tests {\n    use crate::stats::report;\n}\n",
        "pub fn run() { super::stats::report(); }\n",
    ] {
        assert!(sim_refs(&sim_code(text)).contains(&"stats".to_string()), "{text}");
    }
    for text in [
        "// crate::stats\npub fn run() {}\n",
        "pub fn run() { let s = \"crate::stats\"; }\n",
    ] {
        assert!(
            !sim_refs(&sim_code(text)).contains(&"stats".to_string()),
            "{text}"
        );
    }
    for edge in [
        "use jackioh_shared::config::X;\n",
        "use jackioh_scans::code_lines;\n",
    ] {
        assert!(!sim_crate_edges(&sim_code(edge)).is_empty(), "{edge}");
    }
    for allowed in [
        "let t = jackioh_wasm_core::assault_content()?;\n",
        "let t = jackioh_wasm_core::assault_day_deck(&d)?;\n",
        "use jackioh_wasm_core::{assault_content, assault_day_deck};\n",
    ] {
        assert!(sim_crate_edges(&sim_code(allowed)).is_empty(), "{allowed}");
    }
    for denied in [
        "let t = jackioh_wasm_core::assault_day()?;\n",
        "use jackioh_wasm_core::{assault_content, assault_day};\n",
    ] {
        assert!(!sim_crate_edges(&sim_code(denied)).is_empty(), "{denied}");
    }
    let base = "pub fn run() {}\n".to_string();
    let planted = "pub fn run() { crate::stats::report(); }\n".to_string();
    let get = |name: &str| {
        if name == "fuzz" {
            Some(planted.clone())
        } else {
            Some(base.clone())
        }
    };
    let (reached, _) = sims_reachable(&get, &valid);
    assert!(reached.contains("stats"), "{reached:?}");
    let clean = "// crate::stats\npub fn run() {}\n".to_string();
    let get = |_: &str| Some(clean.clone());
    let (reached, _) = sims_reachable(&get, &valid);
    assert!(!reached.contains("stats"), "{reached:?}");
}

/// True for a source that runs SQL through sqlx: a `sqlx::query*`, `sqlx::raw_sql` or
/// `sqlx::Executor` path, or a `use sqlx::…;` that imports one of them.
fn runs_sqlx_sql(text: &str) -> bool {
    let named = |word: &str| word.starts_with("query") || word == "raw_sql" || word == "Executor";
    if ["sqlx::query", "sqlx::raw_sql", "sqlx::Executor"]
        .iter()
        .any(|path| text.contains(path))
    {
        return true;
    }
    text.match_indices("use sqlx::").any(|(at, _)| {
        let rest = &text[at..];
        let statement = &rest[..rest.find(';').unwrap_or(rest.len())];
        statement
            .split(|c: char| !(c.is_alphanumeric() || c == '_'))
            .any(named)
    })
}

#[test]
fn ci_scope_runs_the_store_suite_for_every_server_source_with_sql() {
    let root = repo();
    let mut files = Vec::new();
    rust_sources(&root.join("crates/server/src"), &mut files);
    files.sort();
    let mut found: Vec<String> = Vec::new();
    let mut missed: Vec<String> = Vec::new();
    for file in files {
        let Ok(text) = fs::read_to_string(&file) else {
            continue;
        };
        if !runs_sqlx_sql(&text) {
            continue;
        }
        let relative = fold(file.strip_prefix(&root).unwrap_or(&file)).unwrap_or_default();
        let on = scope_lines(&[(relative.as_str(), "x\n")]);
        if !on.iter().any(|(name, on)| *on && name == "db_store") {
            missed.push(relative.clone());
        }
        found.push(relative);
    }
    for expected in ["crates/server/src/db/pg.rs", "crates/server/src/bot_api/store.rs"] {
        assert!(
            found.iter().any(|path| path == expected),
            "the scan found no SQL in {expected}: {found:?}"
        );
    }
    assert!(
        missed.is_empty(),
        "these server sources run SQL on Postgres, but scripts/ci-scope.sh leaves db_store off for them, so a pull request that changes their SQL never runs the store suite (#8554): add each to the db block's db_store case: {missed:#?}"
    );
}

/// `text` without its lines that are all comment. `without_line_comments` would cut a URL at its `//`.
fn without_comment_lines(text: &str) -> String {
    text.lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The server's source of a module path (`crate::daily::notify`), or None where it has none, as a re-export has.
fn server_module(module: &str) -> Option<String> {
    let path = module.trim_start_matches("crate::").replace("::", "/");
    [format!("{path}.rs"), format!("{path}/mod.rs")]
        .into_iter()
        .map(|file| format!("crates/server/src/{file}"))
        .find(|file| repo().join(file).is_file())
}

/// Each route of `app.rs`'s `ROUTES`: its path and the source of its handler.
fn server_routes(app: &str) -> Vec<(String, String)> {
    let code = without_comment_lines(app);
    let table = &code[code.find("pub static ROUTES").expect("app.rs's ROUTES")..];
    let table = &table[..table.find("\n];").expect("the end of ROUTES")];
    let mut routes = Vec::new();
    let mut entry = 0;
    for (at, _) in table.match_indices("h!(") {
        let handler = &table[at + 3..];
        let handler = &handler[..handler.find(')').expect("a handler")];
        let module = handler.rsplit_once("::").expect("a handler's module").0;
        let source = server_module(module).unwrap_or_else(|| panic!("no source for {handler}"));
        // `("GET", <path>, …`, the path a literal or a constant.
        let path = table[entry..at].split(',').find_map(|part| {
            let part = part.trim();
            if let Some(literal) = part.strip_prefix("\"/") {
                return Some(format!("/{}", literal.trim_end_matches('"')));
            }
            let (module, name) = part
                .rsplit_once("::")
                .filter(|(_, name)| name.ends_with("_PATH"))?;
            let text = fs::read_to_string(repo().join(server_module(module)?)).ok()?;
            let value = text.split_once(&format!("const {name}: &str = \""))?.1;
            Some(value.split('"').next()?.to_string())
        });
        routes.push((path.unwrap_or_else(|| panic!("no path for {handler}")), source));
        entry = at + 3;
    }
    routes
}

/// The paths a test file asks the server for, `{game}` at the start of one read from its `let game = `.
fn requested_paths(code: &str) -> Vec<String> {
    let literal = |at: usize| code[at..].split('"').next().unwrap_or("").to_string();
    let mut paths = Vec::new();
    for (quote, _) in code.match_indices('"') {
        let text = literal(quote + 1);
        let text = text.trim_start_matches("https://server.test");
        if text.starts_with('/') {
            paths.push(text.to_string());
        } else if let Some((name, rest)) = text.strip_prefix('{').and_then(|text| text.split_once("}/"))
            && let Some(set) = code[..quote].rfind(&format!("let {name} = "))
            && let Some(open) = code[set..].find('"')
        {
            paths.push(format!("{}/{rest}", literal(set + open + 1)));
        }
    }
    paths
}

/// The server's functions a test file names, by module path: `jackioh_server::api::results::record_result`, alone
/// or in a `use` list.
fn called_modules(code: &str) -> BTreeSet<String> {
    const CRATE: &str = "jackioh_server::";
    let mut modules = BTreeSet::new();
    for (at, _) in code.match_indices(CRATE) {
        let rest = &code[at + CRATE.len()..];
        let end = rest
            .find(|c: char| !(is_identifier(c) || c == ':'))
            .unwrap_or(rest.len());
        let (path, after) = rest.split_at(end);
        let (module, items) = match after.strip_prefix('{') {
            Some(list) => (path.trim_end_matches("::"), list.split('}').next().unwrap_or("")),
            None => match path.rsplit_once("::") {
                Some(split) => split,
                None => continue,
            },
        };
        let function = |item: &str| item.trim().starts_with(|c: char| c.is_ascii_lowercase());
        if !module.contains(|c: char| c.is_ascii_uppercase()) && items.split(',').any(function) {
            modules.insert(module.to_string());
        }
    }
    modules
}

/// Modules the pins call that run no statement.
const PIN_PLUMBING: [&str; 2] = ["actor::clock", "app"];

/// The server's sources that `code`'s requests and calls run first.
fn pinned_sources(code: &str, routes: &[(String, String)]) -> BTreeSet<String> {
    let code = without_comment_lines(code);
    let same = |asked: &str, route: &str| {
        let asked: Vec<&str> = asked.split('?').next().unwrap_or("").split('/').collect();
        let route: Vec<&str> = route.split('/').collect();
        asked.len() == route.len()
            && asked
                .iter()
                .zip(&route)
                .all(|(asked, route)| asked == route || (asked.starts_with('{') && route.starts_with(':')))
    };
    let mut sources = BTreeSet::new();
    for path in requested_paths(&code) {
        let served: Vec<&String> = routes
            .iter()
            .filter(|(route, _)| same(&path, route))
            .map(|(_, source)| source)
            .collect();
        assert!(
            !served.is_empty(),
            "round_trips.rs asks for {path}, which matches no route of app.rs"
        );
        sources.extend(served.into_iter().cloned());
    }
    let called = called_modules(&code);
    let counted = called
        .iter()
        .filter(|module| !PIN_PLUMBING.contains(&module.as_str()));
    sources.extend(counted.filter_map(|module| server_module(module)));
    sources
}

/// What the pins reach behind the routes and functions they name, which `pinned_sources` cannot see: the caller
/// lookup, and what an answer or a game's end runs in another source.
const PINNED_BEHIND: [&str; 9] = [
    "crates/server/src/api/game_records.rs",
    "crates/server/src/api/http.rs",
    "crates/server/src/battlegrounds/mod.rs",
    "crates/server/src/daily/told.rs",
    "crates/server/src/economy/grants.rs",
    "crates/server/src/economy/idempotency.rs",
    "crates/server/src/economy/rewards.rs",
    "crates/server/src/social/challenges.rs",
    "crates/server/src/social/mod.rs",
];

/// #10097, #10090: a read added to a source without SQL broke `pins_a_ranked_result`, and no pull request's CI saw it,
/// for the scan above asks nothing of such a source. The pins name most of theirs themselves, so a new one cannot
/// leave its source out.
#[test]
fn ci_scope_runs_the_store_suite_for_what_the_round_trip_pins_measure() {
    let read = |path: &str| fs::read_to_string(repo().join(path)).unwrap_or_else(|_| panic!("{path}"));
    let routes = server_routes(&read("crates/server/src/app.rs"));
    let mut sources = pinned_sources(&read("crates/server/tests/store/round_trips.rs"), &routes);
    for expected in [
        "crates/server/src/api/auth.rs",
        "crates/server/src/api/results.rs",
        "crates/server/src/battlegrounds/records.rs",
        "crates/server/src/daily/notify.rs",
        "crates/server/src/economy/packs.rs",
    ] {
        assert!(
            sources.contains(expected),
            "the scan found no pin of {expected}: {sources:?}"
        );
    }
    for path in PINNED_BEHIND {
        assert!(
            repo().join(path).is_file(),
            "{path} moved: name its new path here and in scripts/ci-scope.sh"
        );
        sources.insert(path.to_string());
    }
    let missed: Vec<&String> = sources
        .iter()
        .filter(|path| !line_is(&scope_lines(&[(path.as_str(), "x\n")]), "db_store"))
        .collect();
    assert!(
        missed.is_empty(),
        "scripts/ci-scope.sh leaves db_store off for these, whose statements crates/server/tests/store/round_trips.rs counts, so a pull request that adds one never runs the pin: add each to the db block's db_store case: {missed:#?}"
    );
}

#[test]
fn ci_scope_pin_scan_finds_each_way_a_pin_names_its_source() {
    let routes: Vec<(String, String)> = [
        ("/api/new", "new.rs"),
        ("/api/new/:id", "one.rs"),
        ("/api/new/:id/acts", "acts.rs"),
        ("/new-next", "next.rs"),
    ]
    .map(|(path, source)| (path.to_string(), source.to_string()))
    .to_vec();
    for (code, source) in [
        ("get(&app, \"/api/new?day=1\", &token)", "new.rs"),
        ("let path = format!(\"/api/new/{id}\");", "one.rs"),
        (
            "let game = format!(\"/api/new/{}\", id);\npost(&app, &format!(\"{game}/acts\"))",
            "acts.rs",
        ),
        (".uri(\"https://server.test/new-next\")", "next.rs"),
        (
            "use jackioh_server::api::results::record_result;",
            "crates/server/src/api/results.rs",
        ),
        (
            "use jackioh_server::battlegrounds::{Player, start_game};",
            "crates/server/src/battlegrounds/mod.rs",
        ),
        (
            "jackioh_server::social::live::serve(&app).await",
            "crates/server/src/social/live.rs",
        ),
    ] {
        let found = pinned_sources(code, &routes);
        assert!(found.contains(source), "{code}: {found:?}");
    }
    for code in [
        "// get(&app, \"/api/new\")",
        ".uri(format!(\"https://server.test{path}\"))",
        "use jackioh_server::economy::store::{JloreGrant, JloreReason};",
        "let now = jackioh_server::app::now_ms();",
        "jackioh_server::api::http::ApiError::internal(\"busy\")",
    ] {
        let found = pinned_sources(code, &routes);
        assert!(found.is_empty(), "{code}: {found:?}");
    }
}

#[test]
fn ci_scope_sql_scan_finds_each_way_to_run_sql() {
    for text in [
        "sqlx::query(\"delete from t\")",
        "sqlx::query_as::<_, Row>(SQL)",
        "sqlx::query_scalar(SQL)",
        "sqlx::raw_sql(SQL)",
        "sqlx::Executor::execute(&mut *conn, SQL)",
        "use sqlx::query;",
        "use sqlx::{\n    Row,\n    query_as,\n};",
        "use sqlx::{Connection, Executor};",
    ] {
        assert!(runs_sqlx_sql(text), "{text}");
    }
    for text in [
        "use sqlx::Row;\nuse sqlx::postgres::PgRow;",
        "let pool = sqlx::postgres::PgPoolOptions::new();",
        "fn parse_query(query: &str) {}",
    ] {
        assert!(!runs_sqlx_sql(text), "{text}");
    }
}

fn ignored_without_a_daily_reason(text: &str) -> Vec<usize> {
    text.lines()
        .enumerate()
        .filter(|(_, line)| {
            let line = line.trim_start();
            line.starts_with("#[ignore") && !line.starts_with("#[ignore = \"daily: ")
        })
        .map(|(index, _)| index + 1)
        .collect()
}

#[test]
fn daily_every_ignored_test_says_it_runs_daily() {
    let root = repo();
    let mut files = Vec::new();
    rust_sources(&root.join("crates"), &mut files);
    let mut bare = Vec::new();
    for file in files {
        let text = fs::read_to_string(&file).unwrap_or_default();
        for line in ignored_without_a_daily_reason(&text) {
            bare.push(format!(
                "{}:{line}",
                file.strip_prefix(&root).unwrap_or(&file).display()
            ));
        }
    }
    assert!(
        bare.is_empty(),
        "a test ignored without `#[ignore = \"daily: <why>\"]`, which super.yml's daily tests run and whose reason names what holds the rule per pull request: {bare:?}"
    );
}

#[test]
fn daily_the_scan_finds_each_bare_ignore() {
    let text = "#[test]\n#[ignore]\nfn a() {}\n    #[ignore = \"slow\"]\nfn b() {}\n#[ignore = \"daily: a sweep\"]\nfn c() {}\n";
    assert_eq!(ignored_without_a_daily_reason(text), [2, 4]);
}

/// The mark of a daily test, its reason up to the closing quote.
const DAILY_MARK: &str = "#[ignore = \"daily: ";

/// The name of the first `fn` in `text`.
fn first_fn(text: &str) -> Option<&str> {
    let rest = &text[text.find("fn ")? + "fn ".len()..];
    rest.split(|c: char| !c.is_alphanumeric() && c != '_').next()
}

/// Each daily test of `text`, by name, with its reason.
fn daily_reasons(text: &str) -> Vec<(&str, &str)> {
    text.match_indices(DAILY_MARK)
        .filter(|(at, _)| {
            text[..*at]
                .rsplit('\n')
                .next()
                .is_none_or(|line| line.trim().is_empty())
        })
        .filter_map(|(at, _)| {
            let (reason, after) = text[at + DAILY_MARK.len()..].split_once("\"]")?;
            Some((first_fn(after)?, reason))
        })
        .collect()
}

/// Whether `word` of a daily reason cites a test: a ruling's or a brief's id, or three underscores or
/// more in lower case (a constant's name is no test's).
fn cites_a_test(word: &str) -> bool {
    let id = word.split('_').next().unwrap_or_default();
    let numbered = id.len() > 2 && id.starts_with(['r', 'b']) && id[1..].chars().all(|c| c.is_ascii_digit());
    let constant = word.contains(|c: char| c.is_ascii_uppercase());
    !constant && (numbered || word.matches('_').count() >= 3)
}

/// #8719: what is wrong with each daily reason of `sources` (path, text): it says that nothing holds the rule
/// per pull request, or it cites a test, whole or by the start of its name, that none running there has.
fn daily_reasons_without_a_stand_in(sources: &[(String, String)]) -> Vec<String> {
    let daily: BTreeSet<&str> = sources
        .iter()
        .flat_map(|(_, text)| daily_reasons(text))
        .map(|(name, _)| name)
        .collect();
    let running: BTreeSet<&str> = sources
        .iter()
        .flat_map(|(_, text)| text.lines())
        .filter(|line| line.trim_start().starts_with("fn ") || line.trim_start().starts_with("async fn "))
        .filter_map(first_fn)
        .filter(|name| !daily.contains(name))
        .collect();
    let mut wrong = Vec::new();
    for (path, text) in sources {
        for (name, reason) in daily_reasons(text) {
            if reason.contains("no per-PR stand-in") || reason.contains("owner decision") {
                wrong.push(format!("{path}: {name} names no cheaper test"));
            }
            for word in reason.split(|c: char| !c.is_ascii_alphanumeric() && c != '_') {
                if cites_a_test(word) && !running.iter().any(|test| test.starts_with(word)) {
                    wrong.push(format!(
                        "{path}: {name} cites {word}, which no per-PR test is named"
                    ));
                }
            }
        }
    }
    wrong
}

#[test]
fn daily_every_reason_cites_only_tests_that_run_per_pull_request() {
    let root = repo();
    let mut files = Vec::new();
    rust_sources(&root.join("crates"), &mut files);
    let own = Path::new("crates/scans/tests/acceptance.rs");
    let sources: Vec<(String, String)> = files
        .iter()
        .filter_map(|file| {
            let path = file.strip_prefix(&root).unwrap_or(file);
            (path != own).then(|| {
                (
                    path.display().to_string(),
                    fs::read_to_string(file).unwrap_or_default(),
                )
            })
        })
        .collect();
    let wrong = daily_reasons_without_a_stand_in(&sources);
    assert!(
        wrong.is_empty(),
        "a test moves to the daily run only when a cheaper one, which its reason names, keeps its rule per pull request (CLAUDE.md, CI): {wrong:#?}"
    );
}

#[test]
fn daily_the_scan_finds_a_reason_with_no_running_stand_in() {
    let wrong = |reason: &str| {
        let text = format!(
            "#[test]\nfn r12_a_small_one_runs() {{}}\n#[test]\n#[ignore = \"daily: {reason}\"]\nfn r12_big() {{}}\n#[test]\n#[ignore = \"daily: a sweep\"]\nfn r13_big_too() {{}}\n"
        );
        daily_reasons_without_a_stand_in(&[("x.rs".to_string(), text)]).len()
    };
    assert_eq!(wrong("big; r12_a_small_one_runs plays one"), 0);
    assert_eq!(wrong("big; r12 holds it"), 0);
    assert_eq!(wrong("off per-PR CI, no per-PR stand-in"), 1);
    assert_eq!(wrong("big; r13 holds it"), 1, "r13 has only a daily test");
    assert_eq!(wrong("big; r12_a_small_one_ran plays one"), 1);
}

/// #5461: the 1-based lines of `text` that ask `kept_row` for the build's own version. A
/// `KEPT_SCRIPTS` row keyed by a pending fragment covers it only until `patches ship` (R4779000).
fn kept_rows_at_the_build_version(text: &str) -> Vec<usize> {
    const CALL: &str = "kept_row(";
    text.match_indices(CALL)
        .filter(|(at, _)| {
            let rest = &text[at + CALL.len()..];
            let args = &rest[..rest.find(')').unwrap_or(rest.len())];
            args.contains("CATALOG_VERSION") || args.contains("catalog_version(")
        })
        .map(|(at, _)| text[..at].matches('\n').count() + 1)
        .collect()
}

#[test]
fn kept_rows_no_test_asks_which_row_covers_the_build_version() {
    let root = repo();
    let mut files = Vec::new();
    rust_sources(&root.join("crates/cards/src"), &mut files);
    let mut asks = Vec::new();
    for file in files {
        let text = fs::read_to_string(&file).unwrap_or_default();
        for line in kept_rows_at_the_build_version(&text) {
            asks.push(format!(
                "{}:{line}",
                file.strip_prefix(&root).unwrap_or(&file).display()
            ));
        }
    }
    assert!(
        asks.is_empty(),
        "a kept row asked for at the build's own version, which a row keyed by a pending fragment covers only until `patches ship` ships it (#5461): assert over the shipped versions before and after the one it ships as, as history.rs's r5414000 test does: {asks:?}"
    );
}

#[test]
fn kept_rows_the_scan_finds_each_ask_at_the_build_version() {
    let text = "fn kept_row(version: &str, id: &str) {}\nkept_row(\"v0.7.0\", id);\nkept_row(crate::CATALOG_VERSION, id);\nlet a = (kept_row(\n    crate::catalog_version(),\n    id,\n), kept_row(version, id));\n";
    assert_eq!(kept_rows_at_the_build_version(text), [3, 4]);
}

fn token_count(code: &str, name: &str) -> usize {
    let is_ident = |c: char| c.is_ascii_alphanumeric() || c == '_';
    code.match_indices(name)
        .filter(|(at, _)| {
            !code[..*at].chars().next_back().is_some_and(is_ident)
                && !code[at + name.len()..].chars().next().is_some_and(is_ident)
        })
        .count()
}

fn config_code(config: &str) -> &str {
    config.split("\n#[cfg(test)]").next().unwrap_or(config)
}

fn config_constants(config: &str) -> Vec<String> {
    let mut names: Vec<String> = config_code(config)
        .lines()
        .filter_map(|line| line.strip_prefix("pub const "))
        .map(|rest| {
            rest.chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect::<String>()
        })
        .filter(|name| !name.is_empty() && name.as_str() != "fn")
        .collect();
    names.extend(config_reexports(&without_line_comments(config_code(config))));
    names
}

/// #6603: names `code` borrows through `pub use` (last segment; `as` alias counts).
fn config_reexports(code: &str) -> Vec<String> {
    let is_ident = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut names = Vec::new();
    let mut rest = code;
    while let Some(at) = rest.find("pub use") {
        let (before, after) = rest.split_at(at);
        rest = &after["pub use".len()..];
        if before.chars().next_back().is_some_and(is_ident) || rest.chars().next().is_some_and(is_ident) {
            continue;
        }
        let Some(end) = rest.find(';') else { break };
        let (item, tail) = rest.split_at(end);
        rest = &tail[1..];
        let members = match (item.find('{'), item.rfind('}')) {
            (Some(open), Some(close)) if open < close => item[open + 1..close].to_string(),
            _ => item.to_string(),
        };
        for member in members.split(',') {
            let member = member.trim();
            if member.is_empty() {
                continue;
            }
            let aliased = member.split_whitespace().collect::<Vec<_>>();
            let name = if aliased.len() >= 3 && aliased[aliased.len() - 2] == "as" {
                aliased[aliased.len() - 1]
            } else {
                member.rsplit("::").next().unwrap_or(member).trim()
            };
            let name: String = name.chars().take_while(|c| is_ident(*c)).collect();
            if !name.is_empty() {
                names.push(name);
            }
        }
    }
    names
}

/// #6603: `line` with `"..."` contents blanked (char literals kept), so generated text is no declaration.
fn without_inline_strings(line: &str) -> String {
    let chars: Vec<char> = line.chars().collect();
    let mut out = String::with_capacity(line.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\'' {
            let end = if i + 1 < chars.len() && chars[i + 1] == '\\' {
                i + 3
            } else {
                i + 2
            };
            if end < chars.len() && chars[end] == '\'' {
                out.extend(chars[i..=end].iter());
                i = end + 1;
                continue;
            }
            out.push(c);
            i += 1;
            continue;
        }
        if c != '"' {
            out.push(c);
            i += 1;
            continue;
        }
        out.push('"');
        i += 1;
        while i < chars.len() && chars[i] != '"' {
            if chars[i] == '\\' && i + 1 < chars.len() {
                out.push(' ');
                i += 1;
            }
            out.push(' ');
            i += 1;
        }
        if i < chars.len() {
            out.push('"');
            i += 1;
        }
    }
    out
}

/// #1640: the constants of `config` that no code reads (a constant built from another reads it).
fn unread_constants(config: &str, readers: &[String]) -> Vec<String> {
    let own = without_line_comments(config_code(config));
    let readers: Vec<String> = readers.iter().map(|text| without_line_comments(text)).collect();
    config_constants(config)
        .into_iter()
        .filter(|name| {
            token_count(&own, name) <= 1 && readers.iter().all(|code| token_count(code, name) == 0)
        })
        .collect()
}

#[test]
fn config_every_engine_constant_is_read_where_its_rule_is_played() {
    let root = repo();
    let config =
        fs::read_to_string(root.join("crates/engine/src/config.rs")).expect("the engine's config.rs");
    let mut files = vec![root.join("crates/engine/tests/export_config.rs")];
    for entry in fs::read_dir(root.join("crates"))
        .expect("crates/ lists")
        .flatten()
    {
        rust_sources(&entry.path().join("src"), &mut files);
        files.push(entry.path().join("build.rs"));
    }
    let readers: Vec<String> = files
        .iter()
        .filter(|file| !file.ends_with("crates/engine/src/config.rs"))
        .filter_map(|file| fs::read_to_string(file).ok())
        .collect();
    assert!(
        readers.len() > 500,
        "only {} files read under crates/",
        readers.len()
    );
    assert!(
        config_constants(&config).len() > 200,
        "only {} constants found in crates/engine/src/config.rs",
        config_constants(&config).len()
    );
    let unread = unread_constants(&config, &readers);
    assert!(
        unread.is_empty(),
        "constants in crates/engine/src/config.rs that no code reads (BUILD §2, #1640): read each where its rule is played, or assert there at compile time the one value that code plays: {unread:?}"
    );
}

#[test]
fn config_every_run_constant_is_read_where_its_rule_is_played() {
    let root = repo();
    let config = fs::read_to_string(root.join("crates/run/src/config.rs")).expect("the run's config.rs");
    let mut files = Vec::new();
    for entry in fs::read_dir(root.join("crates"))
        .expect("crates/ lists")
        .flatten()
    {
        rust_sources(&entry.path().join("src"), &mut files);
        files.push(entry.path().join("build.rs"));
    }
    let readers: Vec<String> = files
        .iter()
        .filter(|file| !file.ends_with("crates/run/src/config.rs"))
        .filter_map(|file| fs::read_to_string(file).ok())
        .collect();
    assert!(
        readers.len() > 500,
        "only {} files read under crates/",
        readers.len()
    );
    assert!(
        config_constants(&config).len() > 40,
        "only {} constants found in crates/run/src/config.rs",
        config_constants(&config).len()
    );
    let unread = unread_constants(&config, &readers);
    assert!(
        unread.is_empty(),
        "constants in crates/run/src/config.rs that no code reads (BUILD §2, #1640): read each where its rule is played, or assert there at compile time the one value that code plays: {unread:?}"
    );
}

#[test]
fn config_the_scan_finds_each_unread_constant() {
    let config = "\
/// READ_IN_CODE, and ONLY_IN_A_COMMENT, which nothing else names.
pub const READ_IN_CODE: i32 = 1;
pub const READ_BY_A_CONSTANT: i32 = 2;
pub const BUILT: i32 = READ_BY_A_CONSTANT * 2; // and READ_IN_A_STRING
pub const READ_IN_A_STRING: &str = \"x\";
pub const ONLY_IN_A_COMMENT: i32 = 3;
pub const SHORT: i32 = 4;
pub const ONLY_IN_TESTS: i32 = 5;
pub const fn helper() -> i32 {
    0
}

#[cfg(test)]
mod tests {
    const _: i32 = super::ONLY_IN_TESTS;
}
";
    let readers = [
        "let x = READ_IN_CODE + BUILT; // ONLY_IN_A_COMMENT\n/// SHORT\nlet y = SHORT_BUT_LONGER;\n"
            .to_string(),
        "line.strip_prefix(\"pub const READ_IN_A_STRING: &str =\")\n".to_string(),
    ];
    assert_eq!(
        config_constants(config),
        [
            "READ_IN_CODE",
            "READ_BY_A_CONSTANT",
            "BUILT",
            "READ_IN_A_STRING",
            "ONLY_IN_A_COMMENT",
            "SHORT",
            "ONLY_IN_TESTS"
        ]
    );
    assert_eq!(
        unread_constants(config, &readers),
        ["ONLY_IN_A_COMMENT", "SHORT", "ONLY_IN_TESTS"]
    );
}

/// #6485 (CLAUDE.md rule 9): a module's `const` declarations that reuse a name its crate's
/// `config.rs` declares, as (name, 1-based line). Only declarations trip: `use` imports name
/// constants without declaring them, and a longer name only holding one (`TRUE_CRAFT_POINTS_PERCENT`
/// beside `PERCENT`) is no copy. `const _` assertions are not declarations. #6603: nor is a
/// `const` inside a string, and `pub use` names count as declared ones.
fn redeclared_config_constants(config: &str, module: &str) -> Vec<(String, usize)> {
    let is_ident = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let declared: BTreeSet<String> = config_constants(config).into_iter().collect();
    let mut found = Vec::new();
    for (at, line) in without_line_comments(module).lines().enumerate() {
        let line = without_inline_strings(line);
        let mut rest = line.as_str();
        while let Some(pos) = rest.find("const") {
            let (before, after) = rest.split_at(pos);
            rest = &after["const".len()..];
            if before.chars().next_back().is_some_and(is_ident) || !rest.starts_with(|c: char| !is_ident(c)) {
                continue;
            }
            let name: String = rest.trim_start().chars().take_while(|c| is_ident(*c)).collect();
            if !name.is_empty() && name != "_" && declared.contains(&name) {
                found.push((name, at + 1));
            }
        }
    }
    found
}

/// #6485 (CLAUDE.md rule 9): every number lives once, in its crate's settings file, so no file
/// under `crates/{engine,run,shared,ai,server}/src` but that crate's own `config.rs` declares a
/// `const` of a name the `config.rs` holds. Test modules count: the rule has no test exemption.
#[test]
fn config_no_module_redeclares_a_config_constant() {
    let root = repo();
    let mut offenders = Vec::new();
    for krate in ["engine", "run", "shared", "ai", "server"] {
        let config_path = format!("crates/{krate}/src/config.rs");
        let config = fs::read_to_string(root.join(&config_path)).expect("the crate's config.rs");
        let mut files = Vec::new();
        rust_sources(&root.join(format!("crates/{krate}/src")), &mut files);
        for file in files {
            if file.ends_with("src/config.rs") {
                continue;
            }
            let module = fs::read_to_string(&file).expect("a source file reads");
            for (name, line) in redeclared_config_constants(&config, &module) {
                let relative = file
                    .strip_prefix(&root)
                    .unwrap_or(&file)
                    .to_string_lossy()
                    .into_owned();
                offenders.push(format!(
                    "{relative}:{line}: const {name} redeclares {config_path}'s (CLAUDE.md rule 9)"
                ));
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "modules redeclaring a constant their crate's config.rs holds: {offenders:?}"
    );
}

#[test]
fn config_the_redeclaration_scan_finds_each_copy() {
    let config = "pub const MS_PER_HOUR: i64 = 3_600_000;\npub const OTHER: i32 = 1;\n";
    assert_eq!(
        redeclared_config_constants(
            config,
            "use crate::config::MS_PER_HOUR;\n\nconst MS_PER_HOUR: i64 = 3_600_000;\n",
        ),
        [("MS_PER_HOUR".to_string(), 3)]
    );
    assert_eq!(
        redeclared_config_constants(config, "pub(crate) const OTHER: i32 = 2;\n"),
        [("OTHER".to_string(), 1)]
    );
    // An import alone is no declaration; neither are `const _` assertions, `const fn`
    // items, comments, or longer names only holding one.
    assert!(
        redeclared_config_constants(
            config,
            "use crate::config::MS_PER_HOUR;\n\
             const _: () = assert!(MS_PER_HOUR > 0);\n\
             pub const fn helper() -> i32 { 0 }\n\
             // const MS_PER_HOUR: i64 = 3_600_000;\n\
             const MS_PER_HOUR_ADJUSTED: i64 = 1;\n",
        )
        .is_empty()
    );
    // A `const MS_PER_HOUR` put back in `fallback.rs` fails the scan, naming file and line.
    let root = repo();
    let shared = fs::read_to_string(root.join("crates/shared/src/config.rs")).expect("the shared config.rs");
    let fallback =
        fs::read_to_string(root.join("crates/shared/src/bots/fallback.rs")).expect("fallback.rs reads");
    let planted = fallback + "\nconst MS_PER_HOUR: i64 = 3_600_000;\n";
    assert_eq!(
        redeclared_config_constants(&shared, &planted),
        [("MS_PER_HOUR".to_string(), planted.lines().count())]
    );
    // #6603: `pub use` names count too (alias counts, original does not).
    let borrowed = "pub use elsewhere::MS_PER_MINUTE;\n\
                    pub use elsewhere::{\n    MS_PER_HOUR,\n    OTHER as RENAMED,\n};\n";
    assert_eq!(
        config_constants(borrowed),
        ["MS_PER_MINUTE", "MS_PER_HOUR", "RENAMED"]
    );
    assert_eq!(
        redeclared_config_constants(borrowed, "const MS_PER_HOUR: i64 = 3_600_000;\n"),
        [("MS_PER_HOUR".to_string(), 1)]
    );
    assert_eq!(
        redeclared_config_constants(borrowed, "const RENAMED: i32 = 1;\n"),
        [("RENAMED".to_string(), 1)]
    );
    assert!(redeclared_config_constants(borrowed, "const OTHER: i32 = 1;\n").is_empty());
    // Generated text is no declaration.
    assert!(
        redeclared_config_constants(
            config,
            "format!(\"pub const MS_PER_HOUR: i64 = {generation};\\n\")\n",
        )
        .is_empty()
    );
    let server = fs::read_to_string(root.join("crates/server/src/config.rs")).expect("the server config.rs");
    let replays =
        fs::read_to_string(root.join("crates/server/src/api/replays.rs")).expect("replays.rs reads");
    let planted = replays + "\nconst MS_PER_MINUTE: i64 = 60_000;\n";
    assert_eq!(
        redeclared_config_constants(&server, &planted),
        [("MS_PER_MINUTE".to_string(), planted.lines().count())]
    );
}

/// One family of test helpers defined once, in its home, which every test under its trees takes
/// rather than copying (#1777, #1826, #1997, #2023, #2160, #2930, #3913).
struct SharedHelpers {
    home: &'static str,
    names: &'static [&'static str],
    /// The statics' names (#1997).
    statics: &'static [&'static str],
    /// The field lists of the structs defined once in `home`; no file under `dirs` but `home` may define a
    /// struct whose named fields are exactly one of them, in any order (#2024).
    structs: &'static [&'static [&'static str]],
    dirs: &'static [&'static str],
    more_than: usize,
}

/// The test trees that read the engine testkit, where none of `unit_at`, `must` and a one-pick
/// builder may be copied.
const KIT_READERS: &[&str] = &["crates/engine/tests", "crates/cards", "crates/ai/tests"];

/// The trees where a card test reads a prompt's Mode options through `Scenario::prompt_modes`, not by
/// matching `Selection::Mode` itself (#3796).
const MODE_READERS: &[&str] = &["crates/cards"];

/// The trees where a test reads one card's offered plays, targets, activations and attacks through the
/// testkit (#3913).
const PLAY_READERS: &[&str] = &[
    "crates/cards/src/scripts",
    "crates/cards/tests",
    "crates/engine/tests",
    "crates/ai/tests",
];

const PICK_READERS: &[&str] = &[
    "crates/cards/src/scripts",
    "crates/cards/tests",
    "crates/ai/tests",
];

const CARD_SCRIPTS: &str = "crates/cards/src/scripts";

const CARD_SCRIPT_FILES: usize = 700;

const SHARED_TEST_HELPERS: &[SharedHelpers] = &[
    SharedHelpers {
        home: "crates/engine/tests/rules/fixtures/harness.rs",
        names: &[
            "both",
            "spread",
            "next_nonce",
            "next_action",
            "act_result",
            "act_ok",
            "act",
            "act_logged",
            "act_with_nonce",
            "live",
            "live_mut",
            "run_effect",
            "sink_for",
            "ids_of",
            "types_of",
            "hand_ids",
            "run_as_p1",
            "run_with_options",
            "run_with_targets",
            "apply_now",
            "run_on_sink",
            "past_the_mulligans",
            "ids",
            "input",
            "by",
            "put_at",
            "unit_slot",
            "back_slot",
            "selection_ids",
            "panics_with",
            "cloak",
            "attack_targets_offered",
            "labels_of",
        ],
        statics: &["NONCE"],
        structs: &[&["events", "rng"]],
        dirs: &["crates/engine/tests/rules"],
        more_than: 200,
    },
    SharedHelpers {
        home: "crates/cards/src/lib.rs",
        names: &["ids"],
        statics: &[],
        structs: &[],
        dirs: &[CARD_SCRIPTS],
        more_than: CARD_SCRIPT_FILES,
    },
    SharedHelpers {
        home: "crates/engine/src/testkit/scenario.rs",
        names: &["unit_at", "must", "nonempty", "prompt_modes", "prompt_modes_of"],
        statics: &[],
        structs: &[],
        dirs: KIT_READERS,
        more_than: 800,
    },
    SharedHelpers {
        home: "crates/engine/src/testkit/scenario.rs",
        names: &[
            "plays_of",
            "can_play",
            "play_targets",
            "activations_of",
            "attacks_of",
            "plays_in",
            "is_play_of",
        ],
        statics: &[],
        structs: &[],
        dirs: PLAY_READERS,
        more_than: 1400,
    },
    SharedHelpers {
        home: "crates/engine/src/testkit/pick.rs",
        names: &["instance_ids"],
        statics: &[],
        structs: &[],
        dirs: PICK_READERS,
        more_than: 1000,
    },
    SharedHelpers {
        home: "crates/cards/tests/cross/mod.rs",
        names: &[
            "register_fixture_script",
            "fixture",
            "in_hand",
            "targets_of",
            "tributes_of",
            "ids",
        ],
        statics: &[],
        structs: &[],
        dirs: &["crates/cards/tests/cross"],
        more_than: 40,
    },
    SharedHelpers {
        home: "crates/cards/src/testing.rs",
        names: &["card_spec", "idle", "assert_no_prompt"],
        statics: &[],
        structs: &[],
        dirs: &[CARD_SCRIPTS],
        more_than: CARD_SCRIPT_FILES,
    },
    SharedHelpers {
        home: "crates/ai/tests/ai/support.rs",
        names: &["det", "ai_options", "js", "unit", "ids"],
        statics: &[],
        structs: &[],
        dirs: &["crates/ai/tests"],
        more_than: 40,
    },
    // #8536: the browser-helper homes `e2e/README.md` ("What `support/` owns", #8493) documents. Each
    // row names the home module and the helpers its specs import rather than redefine; same-named
    // locals with different bodies or values are left out on purpose (see `is_ts_home`'s callers).
    SharedHelpers {
        home: "e2e/support/pixels.ts",
        names: &["screenshot", "pixelAt", "differingShare", "pixelsOf"],
        statics: &[
            "SAMPLE_INSET_PX",
            "SAMPLE_PX",
            "CHANNEL_SLACK",
            "MIN_CHANGED_SHARE",
        ],
        structs: &[&["x", "y"], &["width", "height", "data", "scale"]],
        dirs: &[COMPONENT_SPECS],
        more_than: 80,
    },
    SharedHelpers {
        home: "e2e/support/artPages.tsx",
        names: &[
            "Page",
            "pagesOf",
            "heightFor",
            "viewportPagesOf",
            "faceArtOf",
            "radiantDiffers",
        ],
        statics: &["GAP_PX"],
        structs: &[&["label", "width", "height", "hand", "sheet"]],
        dirs: &[COMPONENT_SPECS],
        more_than: 80,
    },
    SharedHelpers {
        home: "e2e/support/fxLayer.tsx",
        names: &[
            "canvasLit",
            "waitLit",
            "waitLitByFrame",
            "litNear",
            "sampleFrames",
        ],
        statics: &["LIT_WAIT_MS", "SAMPLE_MS"],
        structs: &[],
        dirs: &[COMPONENT_SPECS],
        more_than: 80,
    },
    SharedHelpers {
        home: "e2e/support/layout.ts",
        names: &["must", "boxes", "overlaps"],
        statics: &[],
        structs: &[],
        dirs: &[COMPONENT_SPECS],
        more_than: 80,
    },
    SharedHelpers {
        home: "e2e/support/online.ts",
        names: &[
            "currentOf",
            "read",
            "browserHand",
            "seriesPicking",
            "seatTwoConcedes",
            "installed",
            "deckOf",
            "waitForMyTurn",
        ],
        statics: &["PAIRING_TIMEOUT_MS", "SEAT_TWO"],
        structs: &[
            &["ticketId", "status", "matchId", "seriesId", "mode"],
            &["matchId", "seriesId", "code", "seat", "mode"],
            &["currentMatchId", "currentSeriesId"],
        ],
        dirs: &[E2E_SPECS],
        more_than: 50,
    },
    SharedHelpers {
        home: "e2e/support/showcase.ts",
        names: &["ensureSeatWhenNamed"],
        statics: &["UNIT_DEF_IDS"],
        structs: &[&["id", "defId"]],
        dirs: &[E2E_SPECS],
        more_than: 50,
    },
    SharedHelpers {
        home: "e2e/support/hotseat.ts",
        names: &["ensureSeat", "passTurn", "advanceUntil"],
        statics: &[],
        structs: &[],
        dirs: &[E2E_SPECS],
        more_than: 50,
    },
    SharedHelpers {
        home: "e2e/support/commands.ts",
        names: &["peek", "mintId", "mintIds", "loadoutFrom"],
        statics: &["DECKS_STORAGE_KEY", "INSTALLED_DECK_NAMES", "INSTALLED_TRIO_NAME"],
        structs: &[
            &["id", "defId", "radiant", "costMod"],
            &[
                "hero",
                "mana",
                "hand",
                "library",
                "units",
                "backrow",
                "graveyard",
                "turnsStarted",
            ],
        ],
        dirs: &[E2E_SPECS],
        more_than: 50,
    },
    SharedHelpers {
        home: "e2e/support/cards.ts",
        names: &["cardId", "allCardIds", "tokenId"],
        statics: &["CARD_NAMES", "CORE_CARD_COUNT", "TOKEN_NAMES"],
        structs: &[],
        dirs: &[E2E_SPECS],
        more_than: 50,
    },
];

/// The trees the browser-helper rows cover (#8536): the component specs and the end-to-end specs.
const COMPONENT_SPECS: &str = "e2e/cypress/component";
const E2E_SPECS: &str = "e2e/cypress/e2e";

/// The engine testkit's one-pick builders and `targets`, their only home (#1826, #3827).
const PICK_HOME: &str = "crates/engine/src/testkit/pick.rs";

const PICK_HOME_BUILDERS: usize = 2;

const PICK_FORMS: &[(&str, &str)] = &[
    (r#"json!([{ "pick": "instance", "instanceId":"#, "}])"),
    (r#"json!([{ "pick": "hero", "player":"#, "}])"),
    (
        r#"json!({ "targets": [{ "pick": "instance", "instanceId":"#,
        "}] })",
    ),
    (r#"json!({ "targets": [{ "pick": "hero", "player":"#, "}] })"),
    (r#"json!({ "targets": pick::"#, " })"),
];

const LOOKUP_READERS: &[&str] = &["crates/engine/tests/rules"];

fn shared_helper_definitions(text: &str, names: &[&str]) -> Vec<usize> {
    if names.is_empty() {
        return Vec::new();
    }
    text.lines()
        .enumerate()
        .filter(|(_, line)| {
            let code = line.split("//").next().unwrap_or("");
            if !code.contains("fn") {
                return false;
            }
            let code: Vec<&str> = code.split_whitespace().collect();
            code.windows(2).any(|pair| {
                pair[0] == "fn"
                    && names.iter().any(|name| {
                        pair[1]
                            .strip_prefix(name)
                            .is_some_and(|rest| rest.starts_with(['(', '<']))
                    })
            })
        })
        .map(|(index, _)| index + 1)
        .collect()
}

/// The 1-based lines of `text` that read a prompt option's Mode string by hand: an arm
/// `Selection::Mode { option } => option.clone(),` (or `Some(option.clone())`, `Some(option)`,
/// `option`) with nothing after it but its comma and a one-line `match`'s `_ =>` arm; a `//` comment
/// aside. The same read from a prompt as JSON, `option["selection"]["option"]`, counts too.
fn mode_extraction_lines(text: &str) -> Vec<usize> {
    const ARM: &str = "Selection::Mode { option } =>";
    const JSON_READ: &str = r#"["selection"]["option"]"#;
    const BODIES: [&str; 4] = ["option.clone()", "Some(option.clone())", "Some(option)", "option"];
    text.lines()
        .enumerate()
        .filter(|(_, line)| {
            let code = line.split("//").next().unwrap_or("");
            code.contains(JSON_READ)
                || code.split_once(ARM).is_some_and(|(_, rest)| {
                    let body = rest.split(", _ =>").next().unwrap_or(rest);
                    BODIES.contains(&body.trim().trim_end_matches(',').trim())
                })
        })
        .map(|(index, _)| index + 1)
        .collect()
}

fn shared_static_declarations(text: &str, statics: &[&str]) -> Vec<usize> {
    if statics.is_empty() {
        return Vec::new();
    }
    text.lines()
        .enumerate()
        .filter(|(_, line)| {
            let code = line.split("//").next().unwrap_or("");
            if !code.contains("static") {
                return false;
            }
            let code: Vec<&str> = code.split_whitespace().collect();
            code.windows(2).any(|pair| {
                pair[0] == "static"
                    && statics
                        .iter()
                        .any(|name| pair[1].strip_suffix(':') == Some(*name))
            })
        })
        .map(|(index, _)| index + 1)
        .collect()
}

fn shared_struct_definitions(text: &str, field_sets: &[&[&str]]) -> Vec<usize> {
    if field_sets.is_empty() {
        return Vec::new();
    }
    let code: Vec<&str> = text
        .lines()
        .map(|line| line.split("//").next().unwrap_or(""))
        .collect();
    // Joined once, at the first `struct`: a declaration runs on from its line.
    let joined = OnceCell::new();
    (0..code.len())
        .filter(|&index| {
            if !code[index].contains("struct") || !code[index].split_whitespace().any(|word| word == "struct")
            {
                return false;
            }
            let start: usize = code[..index].iter().map(|line| line.len() + 1).sum();
            let rest = &joined.get_or_init(|| code.join("\n"))[start..];
            let Some((_, declaration)) = rest.split_once("struct") else {
                return false;
            };
            let Some(open) = declaration.find(['{', ';', '(']) else {
                return false;
            };
            if !declaration[open..].starts_with('{') {
                return false;
            }
            let body = declaration[open + 1..].split('}').next().unwrap_or("");
            let mut fields: Vec<&str> = body
                .split(',')
                .filter_map(|field| field.split_once(':'))
                .filter_map(|(name, _)| name.split_whitespace().last())
                .collect();
            fields.sort_unstable();
            field_sets.iter().any(|set| {
                let mut wanted = set.to_vec();
                wanted.sort_unstable();
                fields == wanted
            })
        })
        .map(|index| index + 1)
        .collect()
}

/// Whether a SHARED_TEST_HELPERS home is TypeScript (#8536): its trees hold `.cy.ts`/`.cy.tsx`
/// specs, and its rows are scanned with the `shared_ts_*` matchers below rather than the Rust ones.
fn is_ts_home(home: &str) -> bool {
    home.ends_with(".ts") || home.ends_with(".tsx")
}

/// Whether `word` defines `name`: exactly it, or it opening a generic (`read<T`), or it opening the
/// parameter list (`screenshot(`); a longer name (`screenshotOf`), a call (`cy.screenshot(`) and a
/// property are none (#8536).
fn ts_defines(word: &str, name: &str) -> bool {
    word == name
        || word
            .strip_prefix(name)
            .is_some_and(|rest| rest.starts_with(['(', '<']))
}

/// The 1-based lines of `text` that define one of `names` as a TypeScript function: `function name(`
/// or `function name<`, exported, async, nested or defaulted, with comments aside via
/// `strip_ts_comments` (#4287): its one pass keeps a `/*` inside a `//` comment from opening a
/// block that would swallow real code (as in 33-almanac.cy.ts:94), while newlines hold line
/// numbers. Only `function` declarations count: calls, imports, methods and `const name =` arrow
/// locals are none, so same-named locals that are no function copy stay out (#8536).
fn shared_ts_function_definitions(text: &str, names: &[&str]) -> Vec<usize> {
    if names.is_empty() {
        return Vec::new();
    }
    let stripped = strip_ts_comments(text);
    stripped
        .lines()
        .enumerate()
        .filter(|(_, line)| {
            let code: Vec<&str> = line.split_whitespace().collect();
            code.windows(2)
                .any(|pair| pair[0] == "function" && names.iter().any(|name| ts_defines(pair[1], name)))
        })
        .map(|(index, _)| index + 1)
        .collect()
}

/// The 1-based lines of `text` that declare one of `statics` as a TypeScript constant: `const NAME =`
/// or `const NAME: Type =`, exported, declared or nested, with comments aside. Imports,
/// destructuring (`const { NAME }`), uses and longer names are none (#8536).
fn shared_ts_const_declarations(text: &str, statics: &[&str]) -> Vec<usize> {
    if statics.is_empty() {
        return Vec::new();
    }
    let stripped = strip_ts_comments(text);
    stripped
        .lines()
        .enumerate()
        .filter(|(_, line)| {
            let code: Vec<&str> = line.split_whitespace().collect();
            code.windows(2).any(|pair| {
                pair[0] == "const"
                    && statics
                        .iter()
                        .any(|name| pair[1].strip_suffix(':').unwrap_or(pair[1]) == *name)
            })
        })
        .map(|(index, _)| index + 1)
        .collect()
}

/// The field names of a TypeScript object type body: its top-level entries' names before `:`, `?`
/// and `readonly` aside, nested bodies not descended into, so `hero?: { health: number }` is `hero`
/// and an index signature is no field (#8536).
fn ts_type_fields(body: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut depth = 0_i32;
    let mut current = String::new();
    let flush =
        |segment: &str, fields: &mut Vec<String>| {
            if let Some((name, _)) = segment.split_once(':') {
                let name = name.trim().trim_end_matches('?').trim();
                let name = name.strip_prefix("readonly ").unwrap_or(name).trim();
                if let Some(field) = name.split_whitespace().last().filter(|field| {
                    !field.is_empty() && field.chars().all(|c| c.is_alphanumeric() || c == '_')
                }) {
                    fields.push(field.to_string());
                }
            }
        };
    for c in body.chars() {
        match c {
            '{' | '(' | '[' => {
                depth += 1;
                current.push(c);
            }
            '}' | ')' | ']' => {
                depth -= 1;
                current.push(c);
            }
            ';' | ',' | '\n' if depth == 0 => {
                flush(&current, &mut fields);
                current.clear();
            }
            _ => current.push(c),
        }
    }
    flush(&current, &mut fields);
    fields
}

/// The 1-based lines of `text` that define a TypeScript `type` or interface whose field list is
/// exactly one of `field_sets`, in any order: a same-named, different-bodied local is none, and a
/// different-named, same-bodied copy is one. Aliases without a body (`type Viewport = …[number];`)
/// and comment-held declarations are none (#8536).
fn shared_ts_struct_definitions(text: &str, field_sets: &[&[&str]]) -> Vec<usize> {
    if field_sets.is_empty() {
        return Vec::new();
    }
    let stripped = strip_ts_comments(text);
    let code: Vec<&str> = stripped.lines().collect();
    (0..code.len())
        .filter(|&index| {
            let tokens: Vec<&str> = code[index].split_whitespace().collect();
            let Some(at) = tokens
                .iter()
                .position(|word| *word == "type" || *word == "interface")
            else {
                return false;
            };
            if tokens.get(at + 1).is_none() {
                return false;
            }
            let rest = tokens[at..].join(" ") + "\n" + &code[index + 1..].join("\n");
            let mut chars = rest.chars();
            let mut body = None;
            while let Some(c) = chars.next() {
                if c == '{' {
                    let mut depth = 1;
                    let mut collected = String::new();
                    for c in chars.by_ref() {
                        match c {
                            '{' => {
                                depth += 1;
                                collected.push(c);
                            }
                            '}' => {
                                depth -= 1;
                                if depth == 0 {
                                    break;
                                }
                                collected.push(c);
                            }
                            _ => collected.push(c),
                        }
                    }
                    body = Some(collected);
                    break;
                }
                if c == ';' {
                    break;
                }
            }
            body.is_some_and(|body| {
                let mut fields = ts_type_fields(&body);
                fields.sort_unstable();
                field_sets.iter().any(|set| {
                    let mut wanted = set.to_vec();
                    wanted.sort_unstable();
                    fields == wanted
                })
            })
        })
        .map(|index| index + 1)
        .collect()
}

/// The 1-based header lines of `text`'s one-pick builders: a function returning a `Value` whose body
/// holds one of PICK_FORMS on one line with no second key after its start.
fn pick_builder_definitions(text: &str) -> Vec<usize> {
    let code: Vec<&str> = text
        .lines()
        .map(|line| line.split("//").next().unwrap_or(""))
        .collect();
    let mut found = Vec::new();
    let mut open: Option<usize> = None;
    let mut index = 0;
    while index < code.len() {
        if code[index].contains("fn") && code[index].split_whitespace().any(|word| word == "fn") {
            let header = index;
            let mut signature = String::new();
            while index < code.len() {
                signature.push_str(code[index]);
                if code[index].contains(['{', ';']) {
                    break;
                }
                index += 1;
            }
            open = signature
                .split_once("->")
                .is_some_and(|(_, returns)| returns.contains("Value"))
                .then_some(header);
        }
        let builds_one = code.get(index).is_some_and(|line| {
            PICK_FORMS.iter().any(|(start, end)| {
                line.split_once(start)
                    .is_some_and(|(_, rest)| rest.contains(end) && !rest.contains("\":"))
            })
        });
        if let Some(header) = open.filter(|_| builds_one) {
            found.push(header + 1);
            open = None;
        }
        index += 1;
    }
    found
}

fn reference_to(ty: &str) -> Option<(bool, &str)> {
    let rest = ty.trim().strip_prefix('&')?.trim_start();
    let rest = if rest.starts_with('\'') {
        rest.split_once(char::is_whitespace)?.1.trim_start()
    } else {
        rest
    };
    Some(match rest.strip_prefix("mut ") {
        Some(rest) => (true, rest.trim()),
        None => (false, rest.trim()),
    })
}

/// Whether `signature` and `body` look a card up in a state: a `&GameState` and a `&str` in, a
/// `&CardInstance` back, the state and the card both `mut` or neither; also an owned `CardInstance`
/// back when the body calls `find_instance`. A reader of one pile is left alone on purpose: its panic
/// is the test's check of where the card lies (#5501).
fn is_state_lookup(signature: &str, body: &str) -> bool {
    let Some((params, returns)) = signature.split_once("->") else {
        return false;
    };
    let Some((params, _)) = params.split_once('(').and_then(|(_, rest)| rest.rsplit_once(')')) else {
        return false;
    };
    let mut params = params.split(',').map(str::trim).filter(|param| !param.is_empty());
    let (Some(state), Some(id), None) = (params.next(), params.next(), params.next()) else {
        return false;
    };
    let ty = |param: &str| param.split_once(':').map(|(_, ty)| ty.trim().to_string());
    let (Some(state), Some(id)) = (ty(state), ty(id)) else {
        return false;
    };
    let returns = returns.split('{').next().unwrap_or("");
    let by_reference = matches!(
        (reference_to(&state), reference_to(returns)),
        (Some((a, "GameState")), Some((b, "CardInstance"))) if a == b
    );
    let by_value = returns.trim() == "CardInstance"
        && reference_to(&state) == Some((false, "GameState"))
        && body.contains("find_instance(");
    reference_to(&id) == Some((false, "str")) && (by_reference || by_value)
}

/// The 1-based header lines of `text`'s state lookups (`is_state_lookup`): a copy of the harness's
/// `live` or `live_mut` under any name.
fn state_lookup_definitions(text: &str) -> Vec<usize> {
    let code: Vec<&str> = text
        .lines()
        .map(|line| line.split("//").next().unwrap_or(""))
        .collect();
    (0..code.len())
        .filter(|&index| {
            code[index].contains("fn") && code[index].split_whitespace().any(|word| word == "fn") && {
                let end = code[index..]
                    .iter()
                    .position(|line| line.contains(['{', ';']))
                    .map_or(code.len(), |offset| index + offset + 1);
                let indent = |line: &str| line.len() - line.trim_start().len();
                let body = if code[end - 1].trim_end().ends_with('}') {
                    code[end - 1].to_string()
                } else if !code[end - 1].contains('{') {
                    String::new()
                } else {
                    let close = (end..code.len())
                        .find(|&line| {
                            indent(code[line]) == indent(code[index])
                                && code[line].trim_start().starts_with('}')
                        })
                        .map_or(code.len(), |line| line + 1);
                    code[end..close].join("\n")
                };
                is_state_lookup(&code[index..end].concat(), &body)
            }
        })
        .map(|index| index + 1)
        .collect()
}

/// Every copy of a shared test helper under `root`, as `<path from root>:<line>`: a definition, a
/// static or a struct of a SHARED_TEST_HELPERS row outside its home (a function, a constant or a
/// type of a TypeScript row outside its home, #8536), a one-pick builder under
/// KIT_READERS, a state lookup under LOOKUP_READERS and a Mode extraction under MODE_READERS.
fn shared_helper_copies(root: &Path) -> Vec<String> {
    let at =
        |file: &Path, line: usize| format!("{}:{line}", file.strip_prefix(root).unwrap_or(file).display());
    let mut copies = Vec::new();
    for row in SHARED_TEST_HELPERS {
        for dir in row.dirs {
            if is_ts_home(row.home) {
                let mut files = Vec::new();
                ts_sources(&root.join(dir), &mut files);
                for file in files.iter().filter(|file| !file.ends_with(row.home)) {
                    let text = fs::read_to_string(file).unwrap_or_default();
                    let mut lines = shared_ts_function_definitions(&text, row.names);
                    lines.extend(shared_ts_const_declarations(&text, row.statics));
                    lines.extend(shared_ts_struct_definitions(&text, row.structs));
                    copies.extend(lines.into_iter().map(|line| at(file, line)));
                }
                continue;
            }
            let mut files = Vec::new();
            rust_sources(&root.join(dir), &mut files);
            for file in files.iter().filter(|file| !file.ends_with(row.home)) {
                let text = fs::read_to_string(file).unwrap_or_default();
                let mut lines = shared_helper_definitions(&text, row.names);
                lines.extend(shared_static_declarations(&text, row.statics));
                lines.extend(shared_struct_definitions(&text, row.structs));
                copies.extend(lines.into_iter().map(|line| at(file, line)));
            }
        }
    }
    for dir in KIT_READERS {
        let mut files = Vec::new();
        rust_sources(&root.join(dir), &mut files);
        for file in &files {
            let text = fs::read_to_string(file).unwrap_or_default();
            copies.extend(
                pick_builder_definitions(&text)
                    .into_iter()
                    .map(|line| at(file, line)),
            );
        }
    }
    for dir in LOOKUP_READERS {
        let mut files = Vec::new();
        rust_sources(&root.join(dir), &mut files);
        for file in &files {
            let text = fs::read_to_string(file).unwrap_or_default();
            copies.extend(
                state_lookup_definitions(&text)
                    .into_iter()
                    .map(|line| at(file, line)),
            );
        }
    }
    for dir in MODE_READERS {
        let mut files = Vec::new();
        rust_sources(&root.join(dir), &mut files);
        for file in &files {
            let text = fs::read_to_string(file).unwrap_or_default();
            copies.extend(
                mode_extraction_lines(&text)
                    .into_iter()
                    .map(|line| at(file, line)),
            );
        }
    }
    copies
}

#[test]
fn helpers_each_test_takes_its_shared_helpers_from_their_home() {
    let root = repo();
    for row in SHARED_TEST_HELPERS {
        if is_ts_home(row.home) {
            let mut files = Vec::new();
            for dir in row.dirs {
                ts_sources(&root.join(dir), &mut files);
            }
            assert!(
                files.len() > row.more_than,
                "only {} files found under {:?}",
                files.len(),
                row.dirs
            );
            let home = fs::read_to_string(root.join(row.home)).unwrap_or_default();
            for name in row.names {
                assert_eq!(
                    shared_ts_function_definitions(&home, &[name]).len(),
                    1,
                    "{} defines `{name}` once (#8536)",
                    row.home
                );
            }
            for name in row.statics {
                assert_eq!(
                    shared_ts_const_declarations(&home, &[name]).len(),
                    1,
                    "{} declares `const {name}` once (#8536)",
                    row.home
                );
            }
            for fields in row.structs {
                assert_eq!(
                    shared_ts_struct_definitions(&home, &[fields]).len(),
                    1,
                    "{} defines a type of exactly {fields:?} once (#8536)",
                    row.home
                );
            }
            continue;
        }
        let mut files = Vec::new();
        for dir in row.dirs {
            rust_sources(&root.join(dir), &mut files);
        }
        assert!(
            files.len() > row.more_than,
            "only {} files found under {:?}",
            files.len(),
            row.dirs
        );
        let home = fs::read_to_string(root.join(row.home)).unwrap_or_default();
        for name in row.names {
            assert_eq!(
                shared_helper_definitions(&home, &[name]).len(),
                1,
                "{} defines `{name}` once",
                row.home
            );
        }
        for name in row.statics {
            assert_eq!(
                shared_static_declarations(&home, &[name]).len(),
                1,
                "{} declares `static {name}` once",
                row.home
            );
        }
        for fields in row.structs {
            assert_eq!(
                shared_struct_definitions(&home, &[fields]).len(),
                1,
                "{} defines a struct of exactly {fields:?} once",
                row.home
            );
        }
    }
    let picks = fs::read_to_string(root.join(PICK_HOME)).unwrap_or_default();
    assert_eq!(
        pick_builder_definitions(&picks).len(),
        PICK_HOME_BUILDERS,
        "{PICK_HOME} builds the instance pick and the hero pick once each"
    );
    let copies = shared_helper_copies(&root);
    let homes: Vec<&str> = SHARED_TEST_HELPERS.iter().map(|row| row.home).collect();
    assert!(
        copies.is_empty(),
        "a test defines its own copy of a shared helper, nonce counter or sink bench, looks a card up in a state under a name of its own, or reads a prompt's Mode options by hand (#1777, #1826, #1997, #2023, #2024, #3796, #3827, #3913, #5501, #8536): import the one in {homes:?} or {PICK_HOME}, or give a helper whose body differs another name: {copies:?}"
    );
}

#[test]
fn helpers_the_scan_finds_each_local_copy() {
    let text = "fn both(script: Script) -> CardScripts {\n}\n    pub fn spread(mut base: Value, extra: Value) -> Value {\n}\npub(crate) fn both<T>(script: T) {}\nfn both_faces() {}\nfn spreads(x: i32) {}\n// fn both(script)\nlet scripts = both(script);\n";
    assert_eq!(shared_helper_definitions(text, &["both", "spread"]), [1, 3, 5]);
}

#[test]
fn helpers_the_ts_scan_finds_each_local_copy() {
    let text = [
        "export function screenshot(name: string): Shot {",
        "async function pixelsOf(uri: string): Promise<Uint8ClampedArray> {",
        "function differingShare<T>(shot: T, delta: number): number {",
        "  function nested(): void {}",
        "// function screenshot(name: string): Shot {",
        "/* function pixelsOf(uri: string): Promise<Uint8ClampedArray> { */",
        "/*",
        "function differingShare(shot: Shot): number {",
        "*/",
        "import { screenshot } from \"../support/pixels.ts\";",
        "const shot = screenshot(\"a\");",
        "cy.screenshot(\"a\");",
        "pixels.screenshot(\"a\");",
        "export const screenshot = (name: string): Shot => shot;",
        "function screenshotOf(shot: Shot): void {}",
    ]
    .join("\n");
    assert_eq!(
        shared_ts_function_definitions(&text, &["screenshot", "pixelsOf", "differingShare", "nested"]),
        [1, 2, 3, 4]
    );
}

#[test]
fn helpers_the_ts_scan_finds_each_local_const() {
    let text = [
        "export const SAMPLE_PX = 48;",
        "const SEAT_TWO: string = \"seat-two\";",
        "  const nested = 1;",
        "// const SAMPLE_PX = 48;",
        "/* const SEAT_TWO = \"seat-two\"; */",
        "import { SAMPLE_PX } from \"../support/pixels.ts\";",
        "const SAMPLE_PX_ADJUSTED = 1;",
        "expect(box.width).to.eq(SAMPLE_PX);",
        "const { SAMPLE_PX } = opts;",
    ]
    .join("\n");
    assert_eq!(
        shared_ts_const_declarations(&text, &["SAMPLE_PX", "SEAT_TWO", "nested"]),
        [1, 2, 3]
    );
}

#[test]
fn helpers_the_ts_scan_finds_each_local_struct() {
    let text = [
        "export type Shot = { width: number; height: number; data: Uint8ClampedArray; scale: number };",
        "type HandCard = {",
        "  id: string;",
        "  defId: string;",
        "};",
        "interface Alias { id: string; defId: string }",
        "type Other = { id: string; name: string };",
        "type Lookup = { [id: string]: string };",
        "// type Shot = { width: number; height: number; data: Uint8ClampedArray; scale: number };",
        "/* interface Alias { id: string; defId: string } */",
        "type Viewport = (typeof VIEWPORTS)[number];",
        "const shot: Shot = { width: 1, height: 1, data, scale: 1 };",
    ]
    .join("\n");
    assert_eq!(
        shared_ts_struct_definitions(&text, &[&["width", "height", "data", "scale"], &["id", "defId"]]),
        [1, 2, 6]
    );
}

#[test]
fn helpers_the_ts_scan_keeps_code_after_a_block_opener_inside_a_line_comment() {
    // A `/*` inside a `//` comment opens nothing, and a `//` inside a block stays inside it:
    // the old block-first stripper swallowed line 2 into a "block" ending at line 3's `*/`
    // (and to end of file when no later closer exists, as in 33-almanac.cy.ts:94) (#8536).
    let text = [
        "// R654: `/api/stats/*` is public and cacheable, with no later closer.",
        "export function screenshot(name: string): Shot {",
        "/* a block holding a // line-looking comment */",
        "export const SAMPLE_PX = 48;",
        "export type Shot = { width: number; height: number; data: Uint8ClampedArray; scale: number };",
    ]
    .join("\n");
    assert_eq!(shared_ts_function_definitions(&text, &["screenshot"]), [2]);
    assert_eq!(shared_ts_const_declarations(&text, &["SAMPLE_PX"]), [4]);
    assert_eq!(
        shared_ts_struct_definitions(&text, &[&["width", "height", "data", "scale"]]),
        [5]
    );
}

#[test]
fn helpers_the_mode_scan_finds_each_hand_written_extraction() {
    let text = [
        "x.filter_map(|o| match &o.selection { Selection::Mode { option } => Some(option.clone()), _ => None })",
        "    Selection::Mode { option } => option.clone(),",
        "    Selection::Mode { option } => option,",
        "    Selection::Mode { option } => Some(option),",
        "// Selection::Mode { option } => option.clone(),",
        "    Some(Selection::Mode { option }) => option.clone(),",
        "    [Selection::Mode { option }] => option.clone(),",
        "    Selection::Mode { option } => option.split_once(','),",
        "    if let Selection::Mode { option: x } = &y {",
        "    Selection::Mode { option } => option.clone(), // a comment after the arm",
        r#"    .map(|option| option["selection"]["option"].as_str().unwrap_or_default().to_string())"#,
        r#"    // option["selection"]["option"] in a comment"#,
    ]
    .join("\n");
    assert_eq!(mode_extraction_lines(&text), [1, 2, 3, 4, 10, 11]);
}

#[test]
fn helpers_the_scan_finds_each_nonce_static() {
    let text = "static NONCE: AtomicU32 = AtomicU32::new(0);\nthread_local! {\n    static NONCE: Cell<u32> = const { Cell::new(0) };\n}\npub static NONCE: u32 = 0;\nstatic NONCES: u32 = 0;\nstatic SEQ: AtomicU32 = AtomicU32::new(0);\n// static NONCE: u32 = 0;\nlet nonce = NONCE.with(|n| n.get());\n";
    assert_eq!(shared_static_declarations(text, &["NONCE"]), [1, 3, 5]);
}

#[test]
fn helpers_the_scan_finds_each_sink_bench() {
    let text = "struct Bench {\n    events: Vec<GameEvent>,\n    rng: Rng,\n}\npub struct Sink<'a> { pub rng: Rng, pub events: Vec<GameEvent> }\nstruct Held<'a> {\n    state: &'a mut GameState,\n    events: Vec<GameEvent>,\n    rng: Rng,\n}\nstruct Log {\n    events: Vec<GameEvent>,\n}\nstruct Pair(Vec<GameEvent>, Rng);\n// struct Bench { events: Vec<GameEvent>, rng: Rng }\nlet bench = Bench { events: Vec::new(), rng };\n";
    assert_eq!(shared_struct_definitions(text, &[&["events", "rng"]]), [1, 5]);
}

#[test]
fn helpers_the_pick_scan_finds_each_one_pick_builder() {
    let text = [
        r#"fn at(card: &CardInstance) -> Value {"#,
        r#"    json!([{ "pick": "instance", "instanceId": card.id }])"#,
        r#"}"#,
        r#"fn unit_pick(s: &Scenario, lane: i32) -> Value {"#,
        r#"    let Some(unit) = s.unit("p2", lane) else {"#,
        r#"        panic!("p2 should hold a unit in lane {lane}");"#,
        r#"    };"#,
        r#"    json!([{ "pick": "instance", "instanceId": unit.id }])"#,
        r#"}"#,
        r#"#[test]"#,
        r#"fn answers_with_one_pick() {"#,
        r#"    s.answer(json!([{ "pick": "instance", "instanceId": id }]));"#,
        r#"}"#,
        r#"fn both_picks(a: &str, b: &str) -> Value {"#,
        r#"    json!([{ "pick": "instance", "instanceId": a }, { "pick": "instance", "instanceId": b }])"#,
        r#"}"#,
        r#"fn targets(id: &str) -> Value {"#,
        r#"    json!({ "targets": [{ "pick": "instance", "instanceId": id }] })"#,
        r#"}"#,
        r#"// fn at(id: &str) -> Value {"#,
        r#"//     json!([{ "pick": "instance", "instanceId": id }])"#,
        r#"// }"#,
        r#"fn on(card: &CardInstance) -> Value {"#,
        r#"    json!({ "targets": pick::instance(card) })"#,
        r#"}"#,
        r#"fn at_foe() -> Value {"#,
        r#"    json!([{ "pick": "hero", "player": "p2" }])"#,
        r#"}"#,
        r#"fn at_hero(player: &str) -> Value {"#,
        r#"    json!({ "targets": [{ "pick": "hero", "player": player }] })"#,
        r#"}"#,
        r#"fn in_zone(card: &CardInstance) -> Value {"#,
        r#"    json!({ "targets": [{ "pick": "instance", "instanceId": card.id }], "zone": 1 })"#,
        r#"}"#,
        r#"fn in_lane(card: &CardInstance) -> Value {"#,
        r#"    json!({ "targets": pick::instance(card), "zone": 1 })"#,
        r#"}"#,
        r#"fn burn() -> Value {"#,
        r#"    json!({ "ability": "burn", "targets": [{ "pick": "hero", "player": "p2" }] })"#,
        r#"}"#,
        r#"fn hero_object(player: PlayerId) -> Value {"#,
        r#"    json!({ "pick": "hero", "player": player.as_str() })"#,
        r#"}"#,
    ]
    .join("\n");
    assert_eq!(pick_builder_definitions(&text), [1, 4, 17, 23, 26, 29]);
}

#[test]
fn helpers_the_lookup_scan_finds_each_state_lookup() {
    let text = [
        "fn by_id<'a>(state: &'a GameState, id: &str) -> &'a CardInstance {",
        r#"    find_instance(state, id).unwrap_or_else(|| panic!("no card {id}"))"#,
        "}",
        "pub fn trap_of_mut<'s>(s: &'s mut GameState, trap_id: &str) -> &'s mut CardInstance {",
        r#"    find_instance_mut(s, trap_id).expect("the trap")"#,
        "}",
        "fn card<'a>(",
        "    state: &'a GameState,",
        "    id: &str,",
        ") -> &'a CardInstance {",
        r#"    find_instance(state, id).expect("the card")"#,
        "}",
        "fn owned(state: &GameState, id: &str) -> CardInstance {",
        r#"    find_instance(state, id).cloned().unwrap_or_else(|| panic!("no card {id}"))"#,
        "}",
        "fn owned_wrapped(",
        "    state: &GameState,",
        "    id: &str,",
        ") -> CardInstance {",
        "    let found = find_instance(state, id);",
        r#"    found.cloned().expect("the card")"#,
        "}",
        "fn owned_inline(state: &GameState, id: &str) -> CardInstance { find_instance(state, id).cloned().unwrap() }",
        "    fn owned_nested(state: &GameState, id: &str) -> CardInstance {",
        r#"        find_instance(state, id).cloned().expect("the card")"#,
        "    }",
        "fn pile(state: &GameState, id: &str) -> CardInstance {",
        r#"    state.players.p1.graveyard.iter().find(|card| card.id == id).cloned().expect("in the graveyard")"#,
        "}",
        "fn owned_mut(state: &mut GameState, id: &str) -> CardInstance {",
        r#"    find_instance(state, id).cloned().expect("the card")"#,
        "}",
        "fn in_lane<'a>(state: &'a GameState, lane: i32) -> &'a CardInstance {",
        "fn mixed<'a>(state: &'a GameState, id: &str) -> &'a mut CardInstance {",
        "fn seat<'a>(state: &'a GameState, id: &str) -> &'a PlayerState {",
        "fn three<'a>(state: &'a GameState, id: &str, seat: &str) -> &'a CardInstance {",
        "// fn by_id<'a>(state: &'a GameState, id: &str) -> &'a CardInstance {",
        r#"    let card = by_id(&state, "c1");"#,
    ]
    .join("\n");
    assert_eq!(state_lookup_definitions(&text), [1, 4, 7, 13, 16, 23, 24]);
}

#[test]
fn helpers_the_check_refuses_a_copy_in_each_covered_directory() {
    let scratch = Scratch(std::env::temp_dir().join(format!(
        "jackioh-helpers-{}-{}",
        std::process::id(),
        SCRATCH.fetch_add(1, Ordering::Relaxed)
    )));
    let root = scratch.0.as_path();
    let _ = fs::remove_dir_all(root);
    let write = |path: &str, text: &str| {
        let path = root.join(path);
        fs::create_dir_all(path.parent().expect("a parent")).expect("its directory");
        fs::write(path, text).expect("the file");
    };
    let mut expected = Vec::new();
    for (i, row) in SHARED_TEST_HELPERS.iter().enumerate() {
        // #8536: a TypeScript row plants TypeScript definitions, which the `shared_ts_*` scans find.
        if is_ts_home(row.home) {
            let defs: String = row
                .names
                .iter()
                .map(|name| format!("export function {name}(): void {{}}\n"))
                .chain(
                    row.statics
                        .iter()
                        .map(|name| format!("export const {name}: number = 0;\n")),
                )
                .chain(row.structs.iter().enumerate().map(|(j, fields)| {
                    let fields: Vec<String> = fields.iter().map(|field| format!("{field}: number")).collect();
                    format!("export type Planted{j} = {{ {} }};\n", fields.join("; "))
                }))
                .collect();
            write(row.home, &defs);
            for dir in row.dirs {
                write(&format!("{dir}/copy_{i}.ts"), &defs);
                expected.extend(
                    (1..=row.names.len() + row.statics.len() + row.structs.len())
                        .map(|line| format!("{dir}/copy_{i}.ts:{line}")),
                );
            }
            continue;
        }
        let defs: String = row
            .names
            .iter()
            .map(|name| format!("pub fn {name}() {{}}\n"))
            .chain(
                row.statics
                    .iter()
                    .map(|name| format!("static {name}: u32 = 0;\n")),
            )
            .chain(row.structs.iter().enumerate().map(|(j, fields)| {
                let fields: Vec<String> = fields.iter().map(|field| format!("{field}: u32")).collect();
                format!("struct Planted{j} {{ {} }}\n", fields.join(", "))
            }))
            .collect();
        write(row.home, &defs);
        for dir in row.dirs {
            write(&format!("{dir}/copy_{i}.rs"), &defs);
            expected.extend(
                (1..=row.names.len() + row.statics.len() + row.structs.len())
                    .map(|line| format!("{dir}/copy_{i}.rs:{line}")),
            );
        }
    }
    let builders = [
        r#"fn at(id: &str) -> Value { json!([{ "pick": "instance", "instanceId": id }]) }"#,
        r#"fn on(id: &str) -> Value { json!({ "targets": [{ "pick": "instance", "instanceId": id }] }) }"#,
        r#"fn aim(card: &CardInstance) -> Value { json!({ "targets": pick::instance(card) }) }"#,
        r#"fn foe() -> Value { json!([{ "pick": "hero", "player": "p2" }]) }"#,
        r#"fn at_foe() -> Value { json!({ "targets": [{ "pick": "hero", "player": "p2" }] }) }"#,
    ]
    .join("\n");
    write(PICK_HOME, &builders);
    for dir in KIT_READERS {
        write(&format!("{dir}/pick_copy.rs"), &builders);
        expected.extend((1..=5).map(|line| format!("{dir}/pick_copy.rs:{line}")));
    }
    let lookups = [
        "fn found<'a>(state: &'a GameState, id: &str) -> &'a CardInstance { find(state, id) }",
        "fn found_mut<'a>(s: &'a mut GameState, wanted: &str) -> &'a mut CardInstance { find(s, wanted) }",
        "fn wrapped<'a>(",
        "    state: &'a GameState,",
        "    id: &str,",
        ") -> &'a CardInstance {",
        "    find(state, id)",
        "}",
        "fn owned_found(state: &GameState, id: &str) -> CardInstance {",
        r#"    find_instance(state, id).cloned().expect("the card")"#,
        "}",
        "fn pile(state: &GameState, id: &str) -> CardInstance {",
        r#"    state.players.p1.hand.iter().find(|card| card.id == id).cloned().expect("in hand")"#,
        "}",
    ]
    .join("\n");
    for dir in LOOKUP_READERS {
        write(&format!("{dir}/lookup_copy.rs"), &lookups);
        expected.extend([1, 2, 3, 9].map(|line| format!("{dir}/lookup_copy.rs:{line}")));
    }
    write(
        "crates/cards/mode_copy.rs",
        "fn m() { x.map(|o| match &o.selection { Selection::Mode { option } => Some(option.clone()), _ => None }); }\n",
    );
    expected.push("crates/cards/mode_copy.rs:1".to_string());
    let mut copies = shared_helper_copies(root);
    drop(scratch);
    copies.sort();
    expected.sort();
    assert_eq!(copies, expected);
}

/// The 1-based lines of `text` that call `register_all();` on the line above a `scenario(` call:
/// `crate::scenario` registers the shipped cards itself (#2930).
fn registers_before_scenario(text: &str) -> Vec<usize> {
    let code: Vec<&str> = text
        .lines()
        .map(|line| line.split("//").next().unwrap_or(""))
        .collect();
    code.windows(2)
        .enumerate()
        .filter(|(_, pair)| pair[0].contains("register_all();") && pair[1].contains("scenario("))
        .map(|(index, _)| index + 1)
        .collect()
}

/// The lines a card test writes in place of `use crate::testing::*;` (#5322): the prelude holds the
/// testkit, `crate::scenario`, both seats and the shared fillers.
const CARD_PRELUDE_COPIES: &[&str] = &[
    "use jackioh_engine::testkit::*;",
    "use crate::scenario;",
    "use crate::{filler, scenario};",
    "const P1: PlayerId = PlayerId::P1;",
    "const P2: PlayerId = PlayerId::P2;",
    "use jackioh_engine::testkit::PlayerId::{P1, P2};",
    "use jackioh_engine::testkit::PlayerId::P1;",
    "const VANILLA: &str = \"stand-in (1) 4/4 R12/12\";",
];

/// The 1-based lines of `text` that copy a line of `crate::testing` (CARD_PRELUDE_COPIES).
fn card_prelude_copies(text: &str) -> Vec<usize> {
    text.lines()
        .enumerate()
        .filter(|(_, line)| CARD_PRELUDE_COPIES.contains(&line.trim()))
        .map(|(index, _)| index + 1)
        .collect()
}

#[test]
fn helpers_card_tests_take_the_crate_scenario_rather_than_registering_first() {
    let root = repo();
    let mut files = Vec::new();
    rust_sources(&root.join(CARD_SCRIPTS), &mut files);
    assert!(
        files.len() > CARD_SCRIPT_FILES,
        "only {} files found under {CARD_SCRIPTS}",
        files.len()
    );
    let mut found = Vec::new();
    let mut prelude_copies = Vec::new();
    for file in &files {
        let text = fs::read_to_string(file).unwrap_or_default();
        let path = file.strip_prefix(&root).unwrap_or(file).display().to_string();
        found.extend(
            registers_before_scenario(&text)
                .into_iter()
                .map(|line| format!("{path}:{line}")),
        );
        prelude_copies.extend(
            card_prelude_copies(&text)
                .into_iter()
                .map(|line| format!("{path}:{line}")),
        );
    }
    assert!(
        found.is_empty(),
        "a card test registers the catalog on the line above a `scenario(` (#2930): `use crate::scenario;` registers it, so drop the `register_all();`: {found:?}"
    );
    assert!(
        prelude_copies.is_empty(),
        "a card test imports or declares what `use crate::testing::*;` already brings (#5322); use the prelude: {prelude_copies:?}"
    );
}

/// Whether a card script holds its own tests: `#[cfg(test)]` over `mod tests` (any visibility), outside comments.
fn holds_its_tests(text: &str) -> bool {
    let code: Vec<&str> = text
        .lines()
        .map(|line| line.split("//").next().unwrap_or("").trim())
        .filter(|line| !line.is_empty())
        .collect();
    code.windows(2).any(|pair| {
        let item = ["pub(crate) ", "pub "]
            .iter()
            .find_map(|visibility| pair[1].strip_prefix(visibility))
            .unwrap_or(pair[1]);
        pair[0] == "#[cfg(test)]"
            && item
                .strip_prefix("mod tests")
                .is_some_and(|rest| rest.is_empty() || rest.starts_with([' ', '{', ';']))
    })
}

/// The `.rs` file a script's waiver names as its prover: a `//` line saying `No mod tests` that names one.
fn waiver_prover(text: &str) -> Option<String> {
    text.lines()
        .filter_map(|line| line.trim().strip_prefix("//"))
        .map(|comment| comment.replace('`', ""))
        .find(|comment| comment.contains("No mod tests"))
        .and_then(|comment| {
            comment
                .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '.'))
                .find(|word| word.len() > ".rs".len() && word.ends_with(".rs"))
                .map(str::to_string)
        })
}

#[test]
fn scripts_the_scan_counts_cfg_test_mod_tests_and_a_proving_file_waiver() {
    assert!(holds_its_tests("fn script() {}\n#[cfg(test)]\nmod tests {\n}\n"));
    assert!(holds_its_tests("#[cfg(test)]\npub mod tests {}\n"));
    assert!(holds_its_tests("#[cfg(test)]\npub(crate) mod tests {\n}\n"));
    assert!(!holds_its_tests("// #[cfg(test)]\n// mod tests {\n"));
    assert!(!holds_its_tests("#[cfg(test)]\nmod testsuite {}\n"));
    assert!(!holds_its_tests("fn script() {}\n"));
    assert_eq!(
        waiver_prover(
            "// No `mod tests`: #90 Super-Virus Injection's tests prove it (`c090_super_virus_injection.rs`).\n"
        ),
        Some("c090_super_virus_injection.rs".to_string())
    );
    assert_eq!(waiver_prover("// No mod tests here.\n"), None);
    assert_eq!(waiver_prover("// see c001_x.rs\n"), None);
}

/// #6797, rule 6: see the header's Script tests line.
#[test]
fn scripts_every_card_file_holds_its_tests_or_names_its_prover() {
    let root = repo();
    let mut files = Vec::new();
    rust_sources(&root.join(CARD_SCRIPTS), &mut files);
    assert!(
        files.len() > CARD_SCRIPT_FILES,
        "only {} files found under {CARD_SCRIPTS}",
        files.len()
    );
    let names: BTreeSet<String> = files
        .iter()
        .filter_map(|file| file.file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .collect();
    let mut bare = Vec::new();
    for file in files
        .iter()
        .filter(|file| file.file_name().is_some_and(|name| name != "mod.rs"))
    {
        let text = fs::read_to_string(file).unwrap_or_default();
        if holds_its_tests(&text) {
            continue;
        }
        let path = file.strip_prefix(&root).unwrap_or(file).display().to_string();
        match waiver_prover(&text) {
            Some(prover) if names.contains(&prover) => {}
            Some(prover) => bare.push(format!(
                "{path}: its waiver names {prover}, which is no card script"
            )),
            None => bare.push(path),
        }
    }
    assert!(
        bare.is_empty(),
        "card scripts with no `#[cfg(test)] mod tests` and no `// No mod tests: … (<file>.rs)` waiver \
         (docs/ADDING_CARDS.md row 3):\n{}",
        bare.join("\n")
    );
}

const STATS_AUDIT: &str = "docs/stats-audit.md";
const SILENT_DRAWS: &str = "## Scripts that draw and report no roll";

/// Whether a script's own code, outside comments and tests, draws from the match rng and reports no roll.
fn draws_unreported(text: &str) -> bool {
    let code: String = text
        .split("#[cfg(test)]")
        .next()
        .unwrap_or("")
        .lines()
        .map(|line| line.split("//").next().unwrap_or(""))
        .collect::<String>()
        .split_whitespace()
        .collect();
    let draws = [
        "int(",
        "chance(",
        "coin(",
        "rare(",
        "pick(",
        "shuffle(",
        "lucky(",
        "lucky_coin(",
        "lucky_outcome(",
    ];
    let reports = [
        "report_chance(",
        "report_then(",
        "report_hit(",
        "report_rolls(",
        "report_die_hits(",
    ];
    draws.iter().any(|draw| code.contains(&format!("rng.{draw}")))
        && !reports.iter().any(|report| code.contains(report))
}

/// R8856001: `docs/stats-audit.md` lists exactly the scripts whose draws Extended stats is not told of.
#[test]
fn scripts_each_draw_is_reported_or_listed_in_the_stats_audit() {
    assert!(draws_unreported("let at = ctx\n    .rng\n    .pick(&pool);\n"));
    assert!(!draws_unreported(
        "let hit = ctx.rng.chance(odds);\nvec![report_chance(told)]\n"
    ));
    assert!(!draws_unreported(
        "// ctx.rng.int(2)\n#[cfg(test)]\nmod tests { rng.int(2) }\n"
    ));
    let root = repo();
    let mut files = Vec::new();
    rust_sources(&root.join(CARD_SCRIPTS), &mut files);
    let silent: BTreeSet<String> = files
        .iter()
        .map(|file| fs::read_to_string(file).unwrap_or_default())
        .filter(|text| draws_unreported(text))
        .filter_map(|text| {
            let id = text.split("pub const ID: &str = \"").nth(1)?;
            Some(id.split('"').next()?.to_string())
        })
        .collect();
    let audit = fs::read_to_string(root.join(STATS_AUDIT)).unwrap_or_default();
    let listed: BTreeSet<String> = audit
        .split(SILENT_DRAWS)
        .nth(1)
        .unwrap_or("")
        .lines()
        .filter_map(|line| line.strip_prefix("| ")?.split(" | ").next())
        .filter(|id| *id != "id")
        .map(str::to_string)
        .collect();
    let missing: Vec<&String> = silent.difference(&listed).collect();
    let stale: Vec<&String> = listed.difference(&silent).collect();
    assert!(
        missing.is_empty() && stale.is_empty(),
        "report the roll (`report_chance`) or give the card a row in {STATS_AUDIT}: {missing:?}; \
         rows whose script draws nothing unreported: {stale:?}"
    );
}

#[test]
fn helpers_the_scan_finds_each_register_above_a_scenario() {
    let text = "crate::register_all();\nlet mut s = scenario(json!({}));\ncrate::register_all();\n\nlet s = scenario(json!({}));\nregister_all();\nlet s = void_scenario(json!({}));\n// crate::register_all();\nlet s = scenario(json!({}));\ncrate::register_all();\nlet n = 1; // scenario(\n";
    assert_eq!(registers_before_scenario(text), [1, 6]);
    let copies = "mod tests {\n    use crate::testing::*;\n    use crate::scenario;\n    const P1: PlayerId = PlayerId::P1;\n    const FILLER: &str = \"stand-in (0) Spell\";\n        use jackioh_engine::testkit::*;\n}\n";
    assert_eq!(card_prelude_copies(copies), [3, 4, 6]);
}

/// The trees where no test may drop a noted value with a bare `let _ = <name>;` (#3914), each with the
/// fewest Rust files a scan of it should find.
const DISCARD_READERS: &[(&str, usize)] = &[(CARD_SCRIPTS, CARD_SCRIPT_FILES), ("crates/engine/tests", 300)];

/// The 1-based lines of `text` that are a bare `let _ = <identifier>;`; a call, a field, a reference
/// or a typed `let _: T = …;` is none.
fn bare_discards(text: &str) -> Vec<usize> {
    text.lines()
        .enumerate()
        .filter(|(_, line)| {
            let code = line.split("//").next().unwrap_or("").trim();
            let Some(rest) = code.strip_prefix("let _") else {
                return false;
            };
            let Some(rest) = rest.trim_start().strip_prefix('=') else {
                return false;
            };
            let Some(name) = rest.trim().strip_suffix(';') else {
                return false;
            };
            let name = name.trim();
            name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') && name.chars().all(is_identifier)
        })
        .map(|(index, _)| index + 1)
        .collect()
}

fn bare_discard_sites(root: &Path) -> Vec<String> {
    let mut sites = Vec::new();
    for (dir, _) in DISCARD_READERS {
        let mut files = Vec::new();
        rust_sources(&root.join(dir), &mut files);
        for file in &files {
            let text = fs::read_to_string(file).unwrap_or_default();
            let path = file.strip_prefix(root).unwrap_or(file).display().to_string();
            sites.extend(
                bare_discards(&text)
                    .into_iter()
                    .map(|line| format!("{path}:{line}")),
            );
        }
    }
    sites
}

#[test]
fn discards_no_test_notes_a_value_and_drops_it_with_a_bare_let() {
    let root = repo();
    for (dir, more_than) in DISCARD_READERS {
        let mut files = Vec::new();
        rust_sources(&root.join(dir), &mut files);
        assert!(
            files.len() > *more_than,
            "only {} files found under {dir}",
            files.len()
        );
    }
    let found = bare_discard_sites(&root);
    assert!(
        found.is_empty(),
        "a test notes a value and drops it with `let _ = <name>;` (#3914): compare it, or never capture it: {found:?}"
    );
}

#[test]
fn discards_the_scan_finds_each_bare_let() {
    let text = "let _ = before;\nlet _ = f();\n    let _ = max_before; // noted\nlet _ = s.events;\nlet _x = y;\nlet _: usize = z;\n// let _ = w;\nlet _ = &v;\nlet _ = 5;\nlet _  =  spaced ;\nlet _ = P2;\n";
    assert_eq!(bare_discards(text), [1, 3, 10, 11]);
}

#[test]
fn discards_the_check_refuses_a_planted_let_in_each_covered_tree() {
    let scratch = Scratch(std::env::temp_dir().join(format!(
        "jackioh-discards-{}-{}",
        std::process::id(),
        SCRATCH.fetch_add(1, Ordering::Relaxed)
    )));
    let root = scratch.0.as_path();
    let _ = fs::remove_dir_all(root);
    let mut expected = Vec::new();
    for (dir, _) in DISCARD_READERS {
        let path = root.join(dir).join("planted.rs");
        fs::create_dir_all(path.parent().expect("a parent")).expect("its directory");
        fs::write(&path, "fn t() {\n    let before = 1;\n    let _ = before;\n}\n").expect("the file");
        expected.push(format!("{dir}/planted.rs:3"));
    }
    let mut found = bare_discard_sites(root);
    found.sort();
    expected.sort();
    assert_eq!(found, expected);
}

/// R5966000 (#6477): the tree holding the unit-room gates: every `first_free_zone` call aimed
/// at the unit row must go through the fit-aware path, so a new single-zone gate fails loudly.
const UNIT_ROOM_GATE_ROOT: &str = "crates/engine/src";

/// R5966000 (#6477): the shared fit-aware room helper's home, as `(file, function)`: calls
/// inside it are the fit path itself, not gates around it. No such helper exists yet, so this
/// names the definition the gates fall back to (`zones::first_free_zone`); the helper's own
/// function joins this list when it lands, and nothing else ever does.
const FIT_HELPERS: &[(&str, &str)] = &[("crates/engine/src/zones.rs", "first_free_zone")];

/// R5966000 (#6477): the one deliberate single-zone unit read, as `(file, function)`: the
/// lethal scorer's one-zone read of a Charge Unit, whose Why keeps it.
const UNIT_ROOM_EXCEPTION: (&str, &str) = ("crates/engine/src/subsystems/scorer.rs", "has_room_to_play");

/// R5966000 (#6830): the one live card-script gate: `summon_one`, called solely by `script_v0_4_0f`.
const UNIT_ROOM_CARD_EXCEPTION: (&str, &str) = (
    "crates/cards/src/scripts/classic_plus/c007_the_house.rs",
    "summon_one",
);

/// The `fn` item `code` opens, if any: `fn`, `pub fn` or `pub(crate) fn` on its own line, as
/// rustfmt writes every item in the engine.
fn fn_item_name(code: &str) -> Option<String> {
    let mut line = code.trim_start();
    for prefix in ["pub(crate)", "pub(super)", "pub", "unsafe", "async"] {
        if let Some(rest) = line.strip_prefix(prefix) {
            line = rest.trim_start();
        }
    }
    let rest = line.strip_prefix("fn ")?;
    let name: String = rest
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect();
    if name.is_empty() || !rest[name.len()..].trim_start().starts_with('(') {
        return None;
    }
    Some(name)
}

/// R5966000 (#6477): each `first_free_zone` call in `text` that can serve the unit row while
/// reading a single open zone instead of the GIGA fit, as `path:line`. A call naming
/// `Row::Backrow` is no unit gate; a `row` variable counts when its function reads
/// `row_for_card` or `Row::Units` beside it. A gate is fit-aware when its function is a
/// `FIT_HELPERS` entry, the `UNIT_ROOM_EXCEPTION`, or reads the `entry_size` and takes the fit
/// (`first_anchor`) before falling to the single-zone read. `//` comments never count, `use`
/// lines never count, and a call split across lines counts once, at its opening line.
fn bare_unit_room_gates(path: &str, text: &str) -> Vec<String> {
    const CALL: &str = "first_free_zone";
    let code: Vec<String> = text
        .lines()
        .map(|line| line.split("//").next().unwrap_or("").to_string())
        .collect();
    let mut enclosing: Vec<String> = vec![String::new(); code.len()];
    let mut fn_start: Vec<Option<usize>> = vec![None; code.len()];
    let mut current = String::new();
    let mut start = None;
    for (index, line) in code.iter().enumerate() {
        if let Some(name) = fn_item_name(line) {
            current = name;
            start = Some(index);
        }
        enclosing[index] = current.clone();
        fn_start[index] = start;
    }
    let mut bare = Vec::new();
    let mut index = 0;
    let mut in_use = false;
    while index < code.len() {
        let line = code[index].clone();
        let trimmed = line.trim_start().to_string();
        if trimmed.starts_with("use ") || trimmed.starts_with("pub use ") {
            in_use = true;
        }
        if in_use {
            if line.contains(';') {
                in_use = false;
            }
            index += 1;
            continue;
        }
        let mut rest_from = 0;
        while let Some(found) = code[index][rest_from..].find(CALL) {
            let absolute = rest_from + found;
            let after = &code[index][absolute + CALL.len()..];
            if !after.trim_start().starts_with('(') {
                rest_from = absolute + CALL.len();
                continue;
            }
            // Join the call's lines until its parentheses balance.
            let mut depth = 0_i32;
            let mut opened = false;
            let mut args = String::new();
            let mut cursor = index;
            let mut column = absolute + CALL.len();
            let mut end_column = code[index].len();
            let mut closed_here = false;
            'call: while cursor < code.len() {
                let piece = &code[cursor][column..];
                for (offset, ch) in piece.char_indices() {
                    if ch == '(' {
                        depth += 1;
                        opened = true;
                    } else if ch == ')' {
                        depth -= 1;
                    }
                    args.push(ch);
                    if opened && depth == 0 {
                        if cursor == index {
                            end_column = column + offset + 1;
                            closed_here = true;
                        }
                        break 'call;
                    }
                }
                cursor += 1;
                column = 0;
            }
            let func = &enclosing[index];
            let unit_row = if args.contains("Row::Units") {
                true
            } else if args.contains("Row::Backrow") {
                false
            } else {
                fn_start[index].is_some_and(|first| {
                    code[first..index]
                        .iter()
                        .any(|before| before.contains("row_for_card") || before.contains("Row::Units"))
                })
            };
            if unit_row
                && !FIT_HELPERS
                    .iter()
                    .any(|(file, gate)| *file == path && *gate == func)
                && !(UNIT_ROOM_EXCEPTION.0 == path && UNIT_ROOM_EXCEPTION.1 == *func)
            {
                let guarded = fn_start[index].is_some_and(|first| {
                    let before = &code[first..index];
                    before
                        .iter()
                        .rposition(|line| line.contains("entry_size"))
                        .is_some_and(|check| before[check..].iter().any(|line| line.contains("first_anchor")))
                });
                if !guarded {
                    bare.push(format!("{path}:{}", index + 1));
                }
            }
            if closed_here {
                rest_from = end_column;
            } else {
                break;
            }
        }
        index += 1;
    }
    bare
}

/// R5966000 (#6477): each bare unit-room gate under `root`, as `path:line`, sorted.
fn bare_unit_room_gate_sites(root: &Path) -> Vec<String> {
    let mut files = Vec::new();
    rust_sources(&root.join(UNIT_ROOM_GATE_ROOT), &mut files);
    let mut sites = Vec::new();
    for file in &files {
        let text = fs::read_to_string(file).unwrap_or_default();
        let path = file.strip_prefix(root).unwrap_or(file).display().to_string();
        sites.extend(bare_unit_room_gates(&path, &text));
    }
    sites.sort();
    sites
}

/// R5966000 (#6830): the `fn` item holding line `line`, as `bare_unit_room_gates` tracks it.
fn enclosing_fn_name(code: &str, line: usize) -> String {
    let mut current = String::new();
    for text in code.lines().take(line) {
        let stripped = text.split("//").next().unwrap_or("").to_string();
        if let Some(name) = fn_item_name(&stripped) {
            current = name;
        }
    }
    current
}

/// R5966000 (#6830): one card script's bare gates as `path:line`, skipping kept (`script_kept_*`),
/// versioned (`script_v*`) and `#[cfg(test)]` lines, which stay blanked so line numbers hold.
fn live_card_unit_room_gates(path: &str, text: &str) -> Vec<String> {
    let live = without_test_items(text);
    bare_unit_room_gates(path, &live)
        .into_iter()
        .filter(|site| {
            let line: usize = site.rsplit(':').next().unwrap_or("0").parse().unwrap_or(0);
            let func = enclosing_fn_name(&live, line);
            !func.starts_with("script_kept_")
                && !func.starts_with("script_v")
                && !(UNIT_ROOM_CARD_EXCEPTION.0 == path && UNIT_ROOM_CARD_EXCEPTION.1 == func)
        })
        .collect()
}

/// R5966000 (#6830): the bare gates in live card-script text under `root` (`history.rs` never counts).
fn bare_card_unit_room_gate_sites(root: &Path) -> Vec<String> {
    let mut files = Vec::new();
    rust_sources(&root.join(CARD_SCRIPTS), &mut files);
    let mut sites = Vec::new();
    for file in &files {
        let text = fs::read_to_string(file).unwrap_or_default();
        let path = file.strip_prefix(root).unwrap_or(file).display().to_string();
        if path == "crates/cards/src/history.rs" {
            continue;
        }
        sites.extend(live_card_unit_room_gates(&path, &text));
    }
    sites.sort();
    sites
}

#[test]
fn giga_fit_every_unit_room_gate_goes_through_the_fit_path() {
    let root = repo();
    let mut files = Vec::new();
    rust_sources(&root.join(UNIT_ROOM_GATE_ROOT), &mut files);
    assert!(
        files.len() > 200,
        "only {} files found under {UNIT_ROOM_GATE_ROOT}",
        files.len()
    );
    let found = bare_unit_room_gate_sites(&root);
    assert_eq!(
        found,
        ["crates/engine/src/discard_cast.rs:17"],
        "a unit-room gate reads a single open zone without the fit-aware path (R5966000): \
         route it through the shared helper or document a deliberate exception with its ruling: \
         {found:?}"
    );
}

#[test]
fn giga_fit_the_scan_names_each_bare_gate() {
    let bare = "fn room_to_cast(state: &GameState, card: &CardInstance) -> bool {\n    needs_unit(state, card)\n        || crate::zones::first_free_zone(state, card.owner, Row::Units).is_some()\n}\n";
    assert_eq!(
        bare_unit_room_gates("crates/engine/src/discard_cast.rs", bare),
        ["crates/engine/src/discard_cast.rs:3"]
    );
    let guarded = "fn default_zone_for(state: &GameState, player: PlayerId, card: &CardInstance) -> Option<ZoneSlot> {\n    let row = row_for_card(state, card);\n    let size = crate::giga::entry_size(state, card, row);\n    if size != Size::One {\n        return size.first_anchor(player, row, |slot| crate::zones::is_open(state, slot));\n    }\n    crate::zones::first_free_zone(state, player, row)\n}\n";
    assert!(
        bare_unit_room_gates("crates/engine/src/play_choices.rs", guarded).is_empty(),
        "an entry_size else-branch with the fit is no bare gate"
    );
    let scorer = "fn has_room_to_play(state: &GameState, viewer: PlayerId, face: &CardFace) -> bool {\n    if crate::zones::first_free_zone(state, viewer, Row::Units).is_some() {\n        return true;\n    }\n    false\n}\n";
    assert!(
        bare_unit_room_gates("crates/engine/src/subsystems/scorer.rs", scorer).is_empty(),
        "the scorer's one-zone read is the named exception (R5966000)"
    );
    assert_eq!(
        bare_unit_room_gates("crates/engine/src/other.rs", scorer),
        ["crates/engine/src/other.rs:2"],
        "the exception names its file and function, not the shape"
    );
    let backrow =
        "fn f(state: &GameState) {\n    crate::zones::first_free_zone(state, player, Row::Backrow);\n}\n";
    assert!(
        bare_unit_room_gates("crates/engine/src/other.rs", backrow).is_empty(),
        "a backrow read is no unit gate"
    );
}

#[test]
fn giga_fit_the_check_refuses_a_planted_bare_gate() {
    let scratch = Scratch(std::env::temp_dir().join(format!(
        "jackioh-giga-fit-{}-{}",
        std::process::id(),
        SCRATCH.fetch_add(1, Ordering::Relaxed)
    )));
    let root = scratch.0.as_path();
    let _ = fs::remove_dir_all(root);
    let dir = root.join(UNIT_ROOM_GATE_ROOT);
    fs::create_dir_all(&dir).expect("the planted directory");
    fs::write(
        dir.join("planted.rs"),
        "fn room_to_cast(state: &GameState, player: PlayerId) -> bool {\n    let unit = true;\n    unit && crate::zones::first_free_zone(state, player, Row::Units).is_some()\n}\n",
    )
    .expect("the planted file");
    fs::write(
        dir.join("clean.rs"),
        "fn room_to_cast(state: &GameState, player: PlayerId, card: &CardInstance) -> bool {\n    let size = crate::giga::entry_size(state, card, Row::Units);\n    if size != Size::One {\n        return size.first_anchor(player, Row::Units, |slot| crate::zones::is_open(state, slot)).is_some();\n    }\n    crate::zones::first_free_zone(state, player, Row::Units).is_some()\n}\n",
    )
    .expect("a clean file");
    assert_eq!(
        bare_unit_room_gate_sites(root),
        [format!("{UNIT_ROOM_GATE_ROOT}/planted.rs:3")]
    );
}

#[test]
fn giga_fit_no_bare_gates_in_live_card_scripts() {
    let root = repo();
    let mut files = Vec::new();
    rust_sources(&root.join(CARD_SCRIPTS), &mut files);
    assert!(
        files.len() > CARD_SCRIPT_FILES,
        "only {} files found under {CARD_SCRIPTS}",
        files.len()
    );
    let found = bare_card_unit_room_gate_sites(&root);
    assert!(
        found.is_empty(),
        "a card script gates a Unit on a single open zone without the fit-aware path (R5966000): \
         route it through the shared helper or document a deliberate exception with its ruling: \
         {found:?}"
    );
}

#[test]
fn giga_fit_the_scan_skips_kept_and_test_gates() {
    let live = "fn can_play(state: &GameState, player: PlayerId) -> bool {\n    crate::zones::first_free_zone(state, player, Row::Units).is_some()\n}\n";
    assert_eq!(
        live_card_unit_room_gates("crates/cards/src/scripts/set/c999.rs", live),
        ["crates/cards/src/scripts/set/c999.rs:2"]
    );
    let kept = "pub fn script_kept_5380() -> CardScripts {\n    CardScripts {\n        base: the_house(false, |state, player, _| first_free_zone(state, player, Row::Units).is_some()),\n    }\n}\n";
    assert!(
        live_card_unit_room_gates("crates/cards/src/scripts/set/c999.rs", kept).is_empty(),
        "a kept script's gate pins a replay, not a live gate"
    );
    let versioned = "pub fn script_v0_4_0f() -> CardScripts {\n    scripts(|state, player| first_free_zone(state, player, Row::Units).is_some())\n}\n";
    assert!(
        live_card_unit_room_gates("crates/cards/src/scripts/set/c999.rs", versioned).is_empty(),
        "a versioned script's gate pins a replay, not a live gate"
    );
    let pinned = "fn summon_one() -> Hook {\n    hook(|ctx| {\n        if first_free_zone(ctx.state, ctx.controller, Row::Units).is_none() {\n            vec![]\n        } else {\n            vec![summon(json_as(json!({})))]\n        }\n    })\n}\n";
    assert!(
        live_card_unit_room_gates(UNIT_ROOM_CARD_EXCEPTION.0, pinned).is_empty(),
        "the card exception names its file and function, not the shape"
    );
    assert_eq!(
        live_card_unit_room_gates("crates/cards/src/scripts/set/c999.rs", pinned),
        ["crates/cards/src/scripts/set/c999.rs:3"],
        "the card exception names its file and function, not the shape"
    );
    let tested = "fn can_play(state: &GameState, player: PlayerId) -> bool {\n    true\n}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn refuses_without_room() {\n        assert!(first_free_zone(state, player, Row::Units).is_none());\n    }\n}\n";
    assert!(
        live_card_unit_room_gates("crates/cards/src/scripts/set/c999.rs", tested).is_empty(),
        "a test module's read is no live gate"
    );
}

#[test]
fn giga_fit_the_check_refuses_a_planted_card_gate() {
    let scratch = Scratch(std::env::temp_dir().join(format!(
        "jackioh-giga-fit-cards-{}-{}",
        std::process::id(),
        SCRATCH.fetch_add(1, Ordering::Relaxed)
    )));
    let root = scratch.0.as_path();
    let _ = fs::remove_dir_all(root);
    let dir = root.join(CARD_SCRIPTS);
    fs::create_dir_all(dir.join("set")).expect("the planted directory");
    fs::write(
        dir.join("set/c999.rs"),
        "fn can_play(state: &GameState, player: PlayerId) -> bool {\n    crate::zones::first_free_zone(state, player, Row::Units).is_some()\n}\n",
    )
    .expect("the planted file");
    fs::write(
        dir.join("set/c998.rs"),
        "pub fn script_kept_5380() -> CardScripts {\n    scripts(|state, player| first_free_zone(state, player, Row::Units).is_some())\n}\n",
    )
    .expect("a kept file");
    fs::write(
        dir.join("set/c997.rs"),
        "fn can_play(state: &GameState, player: PlayerId) -> bool {\n    true\n}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn refuses_without_room() {\n        assert!(first_free_zone(state, player, Row::Units).is_none());\n    }\n}\n",
    )
    .expect("a test file");
    assert_eq!(
        bare_card_unit_room_gate_sites(root),
        [format!("{CARD_SCRIPTS}/set/c999.rs:2")]
    );
}

/// REVIEW.md B1.7 (#5865's third review, D-4): what a card script outside its tests never writes. A side
/// is read through the engine's helpers (`turns_started_of`, `zone_cards`, `hero_of`), a pile changes only
/// by an effect, and no hook borrows the state to write it (rule 5).
const EFFECTS_ONLY_BANS: [&str; 7] = [
    ".players[",
    ".hand.push",
    ".library.push",
    ".library.insert",
    ".library.remove",
    ".graveyard.push",
    "&mut GameState",
];

/// REVIEW.md B1.7: one card script's breaches as `path:line`, its `#[cfg(test)]` items blanked so line
/// numbers hold. Comments count, as the review's own scan counts them.
fn effects_only_breaches(path: &str, text: &str) -> Vec<String> {
    without_test_items(text)
        .lines()
        .enumerate()
        .filter(|(_, line)| EFFECTS_ONLY_BANS.iter().any(|ban| line.contains(ban)))
        .map(|(at, _)| format!("{path}:{}", at + 1))
        .collect()
}

#[test]
fn b1_7_no_card_script_reaches_into_the_state_outside_its_tests() {
    let root = repo();
    let mut files = Vec::new();
    rust_sources(&root.join(CARD_SCRIPTS), &mut files);
    assert!(
        files.len() > CARD_SCRIPT_FILES,
        "only {} files found under {CARD_SCRIPTS}",
        files.len()
    );
    let mut found = Vec::new();
    for file in &files {
        let text = fs::read_to_string(file).unwrap_or_default();
        let path = file.strip_prefix(&root).unwrap_or(file).display().to_string();
        found.extend(effects_only_breaches(&path, &text));
    }
    assert!(
        found.is_empty(),
        "a card script reads a side straight or writes the state outside an effect (REVIEW.md B1.7, rule 5): \
         read it through the engine's helpers and return effects: {found:?}"
    );
}

#[test]
fn b1_7_the_scan_finds_each_ban_above_the_tests_and_none_in_them() {
    let path = "crates/cards/src/scripts/set/c999.rs";
    for ban in EFFECTS_ONLY_BANS {
        let live = format!("fn read(state: &GameState) -> i32 {{\n    let at = {ban};\n    0\n}}\n");
        assert_eq!(effects_only_breaches(path, &live), [format!("{path}:2")], "{ban}");
    }
    let tested = "fn read(state: &GameState) -> i32 {\n    turns_started_of(state, P1)\n}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn reads() {\n        let turns = s.state().players[P1].turns_started;\n    }\n}\n";
    assert!(
        effects_only_breaches(path, tested).is_empty(),
        "a test module's read is no breach"
    );
    let after = format!("{tested}\nfn write(state: &mut GameState) {{}}\n");
    assert_eq!(
        effects_only_breaches(path, &after),
        [format!("{path}:14")],
        "the code after a test module is still scanned"
    );
}

/// #5865's third review (D-3): §8.16 row 54 names Power Ballad's four songs as R5865456 decides them, so the
/// row says what the Activate plays, not only "the song their mix plays".
#[test]
fn vg_row_54_names_power_ballads_four_songs() {
    let root = repo();
    let note = fs::read_to_string(root.join("spec/08-catalog/8.16-vainglorious.md")).expect("§8.16");
    let row = note
        .lines()
        .find(|line| line.starts_with("| 54 |"))
        .expect("§8.16 row 54");
    let ruling = fs::read_to_string(root.join("spec/rulings/R5865456.md")).expect("R5865456");
    for song in ["Fleeting Song", "Tempo", "Dissonance", "Lullaby"] {
        assert!(ruling.contains(song), "R5865456 no longer names {song}");
        assert!(
            row.contains(song),
            "§8.16 row 54 does not name Power Ballad's {song}"
        );
    }
}

/// R783005 (#7249): the name `let name = ... def_of(` binds on `line`, if any: a later
/// `name.type_` read is the same definition read through a binding.
fn def_of_binding(line: &str) -> Option<String> {
    let code = line.split("//").next().unwrap_or("");
    let (head, _) = code.split_once("def_of(")?;
    let bound = head.trim_end().strip_suffix('=')?.trim();
    let name = bound
        .strip_prefix("let mut ")
        .or_else(|| bound.strip_prefix("let "))?;
    let name = name.trim();
    if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        Some(name.to_string())
    } else {
        None
    }
}

/// R783005 (#7249): whether `line` reads `.type_` off the `def_of(`-bound `name`, between
/// identifier edges.
fn bound_type_read(line: &str, name: &str) -> bool {
    let code = line.split("//").next().unwrap_or("");
    let needle = format!("{name}.type_");
    code.match_indices(&needle).any(|(at, _)| {
        let before = code[..at].chars().next_back();
        let after = code[at + needle.len()..].chars().next();
        !before.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
            && !after.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
    })
}

/// R783005 (#7249): whether `line` carries a `//` comment citing a ruling (`R<n>`), the waiver
/// a deliberate definition read names.
fn cites_ruling(line: &str) -> bool {
    let mut rest = line.split("//").nth(1).unwrap_or("");
    loop {
        let Some(at) = rest.find('R') else {
            return false;
        };
        rest = &rest[at + 1..];
        if rest.chars().next().is_some_and(|c| c.is_ascii_digit()) {
            return true;
        }
    }
}

/// R783005 (#7249): whether the definition read on `lines[index]` is waived: its line or the
/// line above cites the ruling that makes it right.
fn played_type_read_waived(lines: &[&str], index: usize) -> bool {
    cites_ruling(lines[index]) || (index > 0 && cites_ruling(lines[index - 1]))
}

/// R783005 (#7249): one card script's definition-typed plays as `path:line`: a `def_of(` read of
/// `.type_` on that call, a `card_type_of_face(` read, or a `.type_` read off a name bound to
/// `def_of(`, in a file whose live code answers `GameEventType::CardPlayed` or
/// `GameEventType::CardResolved`. A card that answers a play types it with `played_type_of`, so
/// a Cloaked set counts as the Trap it was set as; a deliberate definition read stays only with
/// a waiver comment citing its ruling. Kept (`script_kept_*`), versioned (`script_v*`) and
/// `#[cfg(test)]` lines never count, their lines blanked so line numbers hold.
fn live_played_type_off_definition_sites(path: &str, text: &str) -> Vec<String> {
    let live = without_test_items(text);
    let lines: Vec<&str> = live.lines().collect();
    let is_live = |index: usize| {
        let func = enclosing_fn_name(&live, index + 1);
        !func.starts_with("script_kept_") && !func.starts_with("script_v")
    };
    if !lines.iter().enumerate().any(|(index, line)| {
        (line.contains("GameEventType::CardPlayed") || line.contains("GameEventType::CardResolved"))
            && is_live(index)
    }) {
        return Vec::new();
    }
    let mut bound: Vec<String> = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        if let Some(name) = def_of_binding(line)
            && is_live(index)
        {
            bound.push(name);
        }
    }
    let mut sites = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let reads = line.contains("card_type_of_face(")
            || line.contains("def_of(") && line.contains(".type_")
            || bound.iter().any(|name| bound_type_read(line, name));
        if !reads || played_type_read_waived(&lines, index) || !is_live(index) {
            continue;
        }
        sites.push(format!("{path}:{}", index + 1));
    }
    sites
}

/// R783005 (#7249): each live definition-typed play in the card scripts under `root`, as
/// `path:line` (`history.rs` never counts).
fn played_type_off_definition_sites(root: &Path) -> Vec<String> {
    let mut files = Vec::new();
    rust_sources(&root.join(CARD_SCRIPTS), &mut files);
    let mut sites = Vec::new();
    for file in &files {
        let text = fs::read_to_string(file).unwrap_or_default();
        let path = file.strip_prefix(root).unwrap_or(file).display().to_string();
        if path == "crates/cards/src/history.rs" {
            continue;
        }
        sites.extend(live_played_type_off_definition_sites(&path, &text));
    }
    sites.sort();
    sites
}

#[test]
fn r783005_no_live_card_script_types_a_play_off_its_definition() {
    let root = repo();
    let mut files = Vec::new();
    rust_sources(&root.join(CARD_SCRIPTS), &mut files);
    assert!(
        files.len() > CARD_SCRIPT_FILES,
        "only {} files found under {CARD_SCRIPTS}",
        files.len()
    );
    let found = played_type_off_definition_sites(&root);
    assert!(
        found.is_empty(),
        "a card script types a play off its printed definition instead of `played_type_of`, so a Cloaked set counts as what it is, not the Trap it was set as (R783005): type the play, or waive a deliberate read with a comment citing its ruling: {found:?}"
    );
}

#[test]
fn r783005_the_scan_tells_a_waived_read_from_a_live_one() {
    let live = "fn when(ctx: &EffectContext<'_>, event: &GameEvent) -> bool {\n    let GameEvent::CardPlayed { player, def_id, .. } = event else { return false; };\n    GameEventType::CardPlayed;\n    def_of(Some(&*ctx.state), def_id).type_ == CardType::Spell\n}\n";
    assert_eq!(
        live_played_type_off_definition_sites("crates/cards/src/scripts/set/c999.rs", live),
        ["crates/cards/src/scripts/set/c999.rs:4"]
    );
    let waived_same = "fn when(ctx: &EffectContext<'_>, event: &GameEvent) -> bool {\n    let GameEvent::CardPlayed { player, def_id, .. } = event else { return false; };\n    GameEventType::CardPlayed;\n    def_of(Some(&*ctx.state), def_id).type_ == CardType::Spell // R783005: the play as it counts\n}\n";
    assert!(
        live_played_type_off_definition_sites("crates/cards/src/scripts/set/c999.rs", waived_same).is_empty(),
        "a waiver comment on the read's line counts"
    );
    let waived_above = "fn when(ctx: &EffectContext<'_>, event: &GameEvent) -> bool {\n    let GameEvent::CardPlayed { player, def_id, .. } = event else { return false; };\n    GameEventType::CardPlayed;\n    // R783005: the play as it counts.\n    def_of(Some(&*ctx.state), def_id).type_ == CardType::Spell\n}\n";
    assert!(
        live_played_type_off_definition_sites("crates/cards/src/scripts/set/c999.rs", waived_above)
            .is_empty(),
        "a waiver comment on the line above counts"
    );
    let bound = "fn when(ctx: &EffectContext<'_>, event: &GameEvent) -> bool {\n    let GameEvent::CardPlayed { player, def_id, .. } = event else { return false; };\n    GameEventType::CardPlayed;\n    let def = def_of(Some(&*ctx.state), def_id);\n    def.type_ != CardType::Trap\n}\n";
    assert_eq!(
        live_played_type_off_definition_sites("crates/cards/src/scripts/set/c999.rs", bound),
        ["crates/cards/src/scripts/set/c999.rs:5"]
    );
    let bare_comment = "fn when(ctx: &EffectContext<'_>, event: &GameEvent) -> bool {\n    let GameEvent::CardPlayed { player, def_id, .. } = event else { return false; };\n    GameEventType::CardPlayed;\n    // deliberate.\n    def_of(Some(&*ctx.state), def_id).type_ == CardType::Spell\n}\n";
    assert_eq!(
        live_played_type_off_definition_sites("crates/cards/src/scripts/set/c999.rs", bare_comment),
        ["crates/cards/src/scripts/set/c999.rs:5"],
        "a comment naming no ruling waives nothing"
    );
    let kept = "fn when(ctx: &EffectContext<'_>) -> bool {\n    GameEventType::CardPlayed;\n    true\n}\n\npub fn script_kept_5380() -> CardScripts {\n    CardScripts {\n        base: on_play(|ctx, event| def_of(Some(&*ctx.state), def_id).type_ == CardType::Spell),\n    }\n}\n";
    assert!(
        live_played_type_off_definition_sites("crates/cards/src/scripts/set/c999.rs", kept).is_empty(),
        "a kept script's read pins a replay, not a live play"
    );
    let versioned = "fn when(ctx: &EffectContext<'_>) -> bool {\n    GameEventType::CardPlayed;\n    true\n}\n\npub fn script_v0_4_0f() -> CardScripts {\n    scripts(|ctx, event| def_of(Some(&*ctx.state), def_id).type_ == CardType::Spell)\n}\n";
    assert!(
        live_played_type_off_definition_sites("crates/cards/src/scripts/set/c999.rs", versioned).is_empty(),
        "a versioned script's read pins a replay, not a live play"
    );
    let tested = "fn when(ctx: &EffectContext<'_>, event: &GameEvent) -> bool {\n    GameEventType::CardPlayed;\n    true\n}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn pinned() {\n        assert!(def_of(Some(s.state()), &id).type_ == CardType::Unit);\n    }\n}\n";
    assert!(
        live_played_type_off_definition_sites("crates/cards/src/scripts/set/c999.rs", tested).is_empty(),
        "a test module's read is no live play"
    );
    let deaf = "fn cry(ctx: &EffectContext<'_>) -> Vec<Effect> {\n    def_of(Some(&*ctx.state), def_id).type_ == CardType::Spell;\n    vec![]\n}\n";
    assert!(
        live_played_type_off_definition_sites("crates/cards/src/scripts/set/c999.rs", deaf).is_empty(),
        "a file that answers no play types none"
    );
}

#[test]
fn r783005_the_check_refuses_a_planted_played_type_read() {
    let scratch = Scratch(std::env::temp_dir().join(format!(
        "jackioh-played-type-{}-{}",
        std::process::id(),
        SCRATCH.fetch_add(1, Ordering::Relaxed)
    )));
    let root = scratch.0.as_path();
    let _ = fs::remove_dir_all(root);
    let dir = root.join(CARD_SCRIPTS);
    fs::create_dir_all(dir.join("set")).expect("the planted directory");
    fs::write(
        dir.join("set/c999.rs"),
        "fn when(ctx: &EffectContext<'_>, event: &GameEvent) -> bool {\n    GameEventType::CardPlayed;\n    def_of(Some(&*ctx.state), def_id).type_ == CardType::Spell\n}\n",
    )
    .expect("the planted file");
    fs::write(
        dir.join("set/c998.rs"),
        "fn when(ctx: &EffectContext<'_>, event: &GameEvent) -> bool {\n    GameEventType::CardPlayed;\n    let def = def_of(Some(&*ctx.state), def_id);\n    def.type_ != CardType::Trap && def.type_ != CardType::FieldTrap\n}\n",
    )
    .expect("a bound planted file");
    fs::write(
        dir.join("set/c997.rs"),
        "fn when(ctx: &EffectContext<'_>, event: &GameEvent) -> bool {\n    GameEventType::CardPlayed;\n    // R783005: the play as it counts.\n    def_of(Some(&*ctx.state), def_id).type_ == CardType::Spell\n}\n",
    )
    .expect("a waived file");
    fs::write(
        dir.join("set/c996.rs"),
        "fn when(ctx: &EffectContext<'_>) -> bool {\n    GameEventType::CardPlayed;\n    true\n}\n\npub fn script_kept_5380() -> CardScripts {\n    scripts(|ctx, event| def_of(Some(&*ctx.state), def_id).type_ == CardType::Spell)\n}\n",
    )
    .expect("a kept file");
    fs::write(
        dir.join("set/c995.rs"),
        "fn when(ctx: &EffectContext<'_>, event: &GameEvent) -> bool {\n    GameEventType::CardPlayed;\n    true\n}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn pinned() {\n        assert!(def_of(Some(s.state()), &id).type_ == CardType::Unit);\n    }\n}\n",
    )
    .expect("a test file");
    fs::write(
        dir.join("set/c994.rs"),
        "fn cry(ctx: &EffectContext<'_>) -> Vec<Effect> {\n    def_of(Some(&*ctx.state), def_id).type_ == CardType::Spell;\n    vec![]\n}\n",
    )
    .expect("a file that answers no play");
    assert_eq!(
        played_type_off_definition_sites(root),
        [
            format!("{CARD_SCRIPTS}/set/c998.rs:4"),
            format!("{CARD_SCRIPTS}/set/c999.rs:3"),
        ]
    );
}

const RANDOM_FUSE_CALLS: [&str; 2] = ["fuse_random_into(", "fuse_generated("];

/// R5560000: whether a card script's code calls a random fuse and never names `simplest`, the flag
/// that keeps a pool to its simplest cards.
fn fuses_without_simplest(source: &str) -> bool {
    let code: Vec<String> = script_code(source).collect();
    code.iter()
        .any(|line| RANDOM_FUSE_CALLS.iter().any(|call| line.contains(call)))
        && !code.iter().any(|line| line.contains("simplest"))
}

/// R5560000: each card script under `root`'s CARD_SCRIPTS that calls a random fuse without naming
/// `simplest`.
fn random_fuses_without_simplest(root: &Path) -> Vec<String> {
    let mut files = Vec::new();
    rust_sources(&root.join(CARD_SCRIPTS), &mut files);
    let mut found: Vec<String> = files
        .iter()
        .filter(|file| fuses_without_simplest(&fs::read_to_string(file).unwrap_or_default()))
        .map(|file| file.strip_prefix(root).unwrap_or(file).display().to_string())
        .collect();
    found.sort();
    found
}

#[test]
fn r5560000_every_card_script_that_calls_a_random_fuse_names_simplest() {
    let root = repo();
    let mut files = Vec::new();
    rust_sources(&root.join(CARD_SCRIPTS), &mut files);
    assert!(
        files.len() > CARD_SCRIPT_FILES,
        "only {} files found under {CARD_SCRIPTS}",
        files.len()
    );
    let found = random_fuses_without_simplest(&root);
    assert!(
        found.is_empty(),
        "a card script calls a random fuse without naming `simplest` (R5560000): set it true to draw the pool's simplest cards, or false with a comment saying why, as M+ #2 NA Tech does: {found:?}"
    );
}

#[test]
fn r5560000_the_scan_flags_a_random_fuse_without_simplest_and_passes_na_tech() {
    let call = "pub fn script() -> CardScripts {\n    let fused = fuse_generated(json_as(json!({ \"count\": 2 })));\n    CardScripts::default()\n}\n";
    assert!(fuses_without_simplest(call));
    assert!(
        fuses_without_simplest(&format!("// \"simplest\": true\n{call}")),
        "a comment names nothing"
    );
    let set = call.replace("\"count\": 2", "\"count\": 2, \"simplest\": true");
    assert!(!fuses_without_simplest(&set));
    let tested = "pub fn script() -> CardScripts {\n    CardScripts::default()\n}\n#[cfg(test)]\nmod tests {\n    fn t() {\n        let fused = fuse_random_into(json_as(json!({})));\n    }\n}\n";
    assert!(
        !fuses_without_simplest(tested),
        "a call in its tests is no script's"
    );
    let na_tech = fs::read_to_string(repo().join(CARD_SCRIPTS).join("meditative_plus/c002_na_tech.rs"))
        .expect("NA Tech's script");
    assert!(na_tech.contains("fuse_generated("));
    assert!(!fuses_without_simplest(&na_tech), "NA Tech sets it off");
    let scratch = Scratch(std::env::temp_dir().join(format!(
        "jackioh-random-fuses-{}-{}",
        std::process::id(),
        SCRATCH.fetch_add(1, Ordering::Relaxed)
    )));
    let root = scratch.0.as_path();
    let _ = fs::remove_dir_all(root);
    let planted = root.join(CARD_SCRIPTS).join("planted");
    fs::create_dir_all(&planted).expect("the planted directory");
    fs::write(planted.join("c000.rs"), call).expect("the planted script");
    fs::write(planted.join("c001.rs"), &set).expect("a script that names it");
    assert_eq!(
        random_fuses_without_simplest(root),
        [format!("{CARD_SCRIPTS}/planted/c000.rs")]
    );
}

/// R7053000: the web's manifest of win pieces, catalog id to win key.
const WIN_CARDS: &str = "apps/web/src/fx/wins/winCards.json";
/// R7053000: the cards that could win the game when the rule was made; the scan finds at least these.
const WIN_CARDS_TODAY: usize = 11;
/// R7053000: what a card script's code calls or sets to win (or lose) the game.
const WIN_VERBS: [&str; 4] = ["win_game", "flee", "alt_win", "WIN_ON_PLAY_KEY"];

/// Whether `line` names `word` whole: no identifier character on either side.
fn names_word(line: &str, word: &str) -> bool {
    let ident = |c: char| c.is_ascii_alphanumeric() || c == '_';
    line.match_indices(word).any(|(at, _)| {
        let before = line[..at].chars().next_back();
        let after = line[at + word.len()..].chars().next();
        !before.is_some_and(ident) && !after.is_some_and(ident)
    })
}

/// R7053000: a card script's catalog id, if its code can win or lose the game: it calls `win_game`,
/// `flee` or `alt_win`, or sets `WIN_ON_PLAY_KEY`, in its code (no comment, nothing under `#[cfg(test)]`).
fn win_card_of(source: &str) -> Option<String> {
    let code: Vec<String> = script_code(source).collect();
    if !code
        .iter()
        .any(|line| WIN_VERBS.iter().any(|verb| names_word(line, verb)))
    {
        return None;
    }
    code.iter().find_map(|line| {
        let rest = line.strip_prefix("pub const ID: &str = \"")?;
        rest.split('"').next().map(str::to_string)
    })
}

/// R7053000: the catalog ids of every card script under `root`'s CARD_SCRIPTS that can win the game.
fn win_cards_in(root: &Path) -> BTreeSet<String> {
    let mut files = Vec::new();
    rust_sources(&root.join(CARD_SCRIPTS), &mut files);
    files
        .iter()
        .filter_map(|file| win_card_of(&fs::read_to_string(file).unwrap_or_default()))
        .collect()
}

#[test]
fn r7053000_every_card_that_can_win_has_a_win_animation() {
    let root = repo();
    let manifest: Value =
        serde_json::from_str(&fs::read_to_string(root.join(WIN_CARDS)).expect("winCards.json"))
            .expect("its JSON");
    let manifest = manifest.as_object().expect("winCards.json maps ids to keys");
    let winners = win_cards_in(&root);
    assert!(
        winners.len() >= WIN_CARDS_TODAY,
        "the scan found only {} cards that can win: {winners:?}",
        winners.len()
    );
    let missing: Vec<&String> = winners.iter().filter(|id| !manifest.contains_key(*id)).collect();
    assert!(
        missing.is_empty(),
        "a card that can win the game has no win piece (R7053000): add it to {WIN_CARDS} with a key, spec and planner of its own in apps/web/src/fx/wins/: {missing:?}"
    );
    // A card tagged Wincon or Losecon has a piece, or names a card that has one (Alteran Reach's Edge of the Universe).
    let catalog: Value = serde_json::from_str(
        &fs::read_to_string(root.join("crates/cards/catalog.json")).expect("catalog.json"),
    )
    .expect("its JSON");
    let untagged: Vec<String> = catalog
        .as_object()
        .expect("catalog.json maps ids to cards")
        .iter()
        .filter(|(_, card)| {
            card["tags"]
                .as_array()
                .is_some_and(|tags| tags.iter().any(|tag| tag == "Wincon" || tag == "Losecon"))
        })
        .filter(|(id, card)| {
            !manifest.contains_key(*id)
                && !card["refs"].as_array().is_some_and(|refs| {
                    refs.iter()
                        .filter_map(Value::as_str)
                        .any(|r| manifest.contains_key(r))
                })
        })
        .map(|(id, _)| id.clone())
        .collect();
    assert!(
        untagged.is_empty(),
        "a Wincon or Losecon card has no win piece and names no card that has one (R7053000): {untagged:?}"
    );
}

#[test]
fn r7053000_the_win_scan_reads_code_not_tests_or_comments() {
    let win = "pub const ID: &str = \"set-001\";\npub fn script() -> CardScripts {\n    let won = win_game(json_as(json!({})));\n    CardScripts::default()\n}\n";
    assert_eq!(win_card_of(win).as_deref(), Some("set-001"));
    for verb in [
        "flee(json_as(json!({})))",
        "alt_win(args)",
        "card.memory.insert(WIN_ON_PLAY_KEY.into(), true.into())",
    ] {
        let other = win.replace("win_game(json_as(json!({})))", verb);
        assert_eq!(win_card_of(&other).as_deref(), Some("set-001"), "{verb}");
    }
    let commented = win.replace("    let won = win_game", "    // let won = win_game");
    assert_eq!(win_card_of(&commented), None, "a comment wins nothing");
    let tested = "pub const ID: &str = \"set-002\";\npub fn script() -> CardScripts {\n    CardScripts::default()\n}\n#[cfg(test)]\nmod tests {\n    fn t() {\n        let won = win_game(json_as(json!({})));\n    }\n}\n";
    assert_eq!(win_card_of(tested), None, "a call in its tests is no script's");
    let longer = win.replace("win_game(", "can_win_game(");
    assert_eq!(
        win_card_of(&longer),
        None,
        "another name holding the verb is not it"
    );
    let scratch = Scratch(std::env::temp_dir().join(format!(
        "jackioh-win-cards-{}-{}",
        std::process::id(),
        SCRATCH.fetch_add(1, Ordering::Relaxed)
    )));
    let root = scratch.0.as_path();
    let _ = fs::remove_dir_all(root);
    let planted = root.join(CARD_SCRIPTS).join("planted");
    fs::create_dir_all(&planted).expect("the planted directory");
    fs::write(planted.join("c001.rs"), win).expect("the planted script");
    fs::write(planted.join("c002.rs"), tested).expect("a script whose tests win");
    assert_eq!(win_cards_in(root), BTreeSet::from(["set-001".to_string()]));
}

/// The Core cards' scripts, one card or token a file (`cNNN_slug.rs`, `cNNN_k_slug.rs`, `t_slug.rs`).
const CORE_SCRIPTS: &str = "crates/cards/src/scripts/core";

/// The card numbers each Core note of §8 holds, read off its file name (`8.3-core-51-80.md` holds #51 to
/// #80), never its prose (V23).
fn core_notes(root: &Path) -> Vec<(char, u32, u32)> {
    let mut notes = Vec::new();
    for entry in fs::read_dir(root.join("spec/08-catalog"))
        .expect("spec/08-catalog")
        .flatten()
    {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(rest) = name.strip_prefix("8.") else {
            continue;
        };
        let mut parts = rest.trim_end_matches(".md").split('-');
        let (Some(note), Some("core"), Some(first), Some(last)) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        let (Ok(first), Ok(last), Some(digit)) = (first.parse(), last.parse(), note.chars().next()) else {
            continue;
        };
        if note.len() == 1 {
            notes.push((digit, first, last));
        }
    }
    notes.sort_unstable();
    notes
}

/// The leading number of `text` and what follows it.
fn leading_number(text: &str) -> Option<u32> {
    let digits: String = text.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

/// Each `§8.N` (a Core note) in a Core script that cites a note other than the one holding the card it
/// names (#5880): the card is the `row K` or `#K` right after it, else the last `#K` before it on its line
/// that is a Core card, else the file's own card.
fn misplaced_core_sections(file: &str, text: &str, notes: &[(char, u32, u32)]) -> Vec<String> {
    let note_of = |card: u32| {
        notes
            .iter()
            .find(|(_, first, last)| (*first..=*last).contains(&card))
            .map(|n| n.0)
    };
    let own = file.strip_prefix('c').and_then(leading_number);
    let mut found = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let mut from = 0;
        while let Some(at) = line[from..].find("§8.") {
            let start = from + at;
            let after = &line[start + "§8.".len()..];
            from = start + "§8.".len();
            let mut chars = after.chars();
            let (Some(cited), next) = (chars.next(), chars.next()) else {
                continue;
            };
            if !cited.is_ascii_digit()
                || next.is_some_and(|c| c.is_ascii_digit())
                || is_other_set(notes, cited)
            {
                continue;
            }
            let rest = after[1..].trim_start();
            let named = rest
                .strip_prefix("row ")
                .or_else(|| rest.strip_prefix('#'))
                .and_then(leading_number)
                .or_else(|| {
                    line[..start]
                        .split('#')
                        .skip(1)
                        .filter_map(leading_number)
                        .filter(|card| note_of(*card).is_some())
                        .last()
                })
                .or(own);
            if let Some(card) = named
                && let Some(holder) = note_of(card)
                && holder != cited
            {
                found.push(format!(
                    "{file}:{}: §8.{cited} for #{card}, which §8.{holder} holds",
                    index + 1
                ));
            }
        }
    }
    found
}

/// Whether `digit` names no Core note (`§8.6` and on are other sets').
fn is_other_set(notes: &[(char, u32, u32)], digit: char) -> bool {
    !notes.iter().any(|(note, _, _)| *note == digit)
}

fn core_script_texts(root: &Path) -> Vec<(String, String)> {
    let mut files = Vec::new();
    rust_sources(&root.join(CORE_SCRIPTS), &mut files);
    files.sort();
    files
        .iter()
        .map(|path| {
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            (name, fs::read_to_string(path).expect("a Core script"))
        })
        .collect()
}

/// Fewer Core scripts than this means the scan lost them: 100 cards and their tokens.
const CORE_SCRIPT_FILES: usize = 100;

#[test]
fn every_core_script_cites_the_section_note_that_holds_the_card_it_names() {
    let root = repo();
    let notes = core_notes(&root);
    assert_eq!(notes.len(), 5, "the Core notes of spec/08-catalog: {notes:?}");
    let scripts = core_script_texts(&root);
    assert!(
        scripts.len() > CORE_SCRIPT_FILES,
        "only {} Core scripts",
        scripts.len()
    );
    let found: Vec<String> = scripts
        .iter()
        .flat_map(|(file, text)| misplaced_core_sections(file, text, &notes))
        .collect();
    assert!(
        found.is_empty(),
        "a Core script cites the wrong note of §8 (#5880): {found:?}"
    );
}

#[test]
fn the_section_scan_reads_the_card_after_before_and_of_the_file() {
    let notes = [('1', 1, 20), ('2', 21, 50), ('4', 81, 95), ('5', 96, 100)];
    let header = "//! #88 Twisting Nether (SPEC §8.5, §8, R13).\n";
    assert_eq!(
        misplaced_core_sections("c088_twisting_nether.rs", header, &notes),
        ["c088_twisting_nether.rs:1: §8.5 for #88, which §8.4 holds"]
    );
    assert!(
        misplaced_core_sections("c088_twisting_nether.rs", &header.replace("§8.5", "§8.4"), &notes)
            .is_empty()
    );
    let cross =
        "// a radiant #19 is Taunt (§8.2), and #34 (§8.2 row 34), issue #4154 (§8.4 row 88), §8.10 row 5\n";
    assert_eq!(
        misplaced_core_sections("c099_craft_a_card.rs", cross, &notes),
        ["c099_craft_a_card.rs:1: §8.2 for #19, which §8.1 holds"]
    );
    assert_eq!(
        misplaced_core_sections(
            "c057_conjure_ky.rs",
            "(§8.1 #57, #1187)",
            &[('3', 51, 80), ('1', 1, 20)]
        ),
        ["c057_conjure_ky.rs:1: §8.1 for #57, which §8.3 holds"]
    );
}

/// Whether a script's line claims a token has one maker or none (#5880): §7's row lists every card that
/// makes it, and each such claim this replaced was wrong.
fn claims_a_sole_maker(line: &str) -> bool {
    let line = line.trim_end();
    line.contains("No card generates")
        || line.contains("only generator")
        || (line.contains("enerated by") && line.ends_with(" only."))
}

#[test]
fn no_card_script_claims_a_token_has_one_maker_or_none() {
    let root = repo();
    let mut files = Vec::new();
    rust_sources(&root.join(CARD_SCRIPTS), &mut files);
    assert!(
        files.len() > CARD_SCRIPT_FILES,
        "only {} card scripts",
        files.len()
    );
    let mut found = Vec::new();
    for path in &files {
        let text = fs::read_to_string(path).expect("a card script");
        for (index, _) in text
            .lines()
            .enumerate()
            .filter(|(_, line)| claims_a_sole_maker(line))
        {
            found.push(format!(
                "{}:{}",
                path.strip_prefix(&root).unwrap_or(path).display(),
                index + 1
            ));
        }
    }
    assert!(
        found.is_empty(),
        "a script names a token's only maker; §7's row lists them (#5880): {found:?}"
    );
}

#[test]
fn the_maker_scan_flags_each_claim_and_passes_a_pointer_to_section_7() {
    for claim in [
        "//! T-sheep Sheep Token (SPEC §7). Generated by #41 Sheepish only.",
        "//! No card generates it: §2.1 deals one to the seat going second.",
        "/// §7: the Sheep Token, whose only generator is this card.",
    ] {
        assert!(claims_a_sole_maker(claim), "{claim}");
    }
    for clean in [
        "//! T-sheep Sheep Token (SPEC §7). §7's row names the cards that make it.",
        "//! Generated by #41 Sheepish, among others.",
        "// only one copy is generated.",
    ] {
        assert!(!claims_a_sole_maker(clean), "{clean}");
    }
}

fn undeclared_shared_tests(root: &Path) -> Vec<String> {
    let tests = root.join("crates/shared/tests");
    let mut files = Vec::new();
    for entry in fs::read_dir(&tests).unwrap_or_else(|error| panic!("{}: {error}", tests.display())) {
        let entry = entry.expect("a shared test directory entry");
        let path = entry.path();
        if path.is_file() && path.extension().is_some_and(|extension| extension == "rs") {
            files.push(
                entry
                    .file_name()
                    .into_string()
                    .expect("a UTF-8 shared test file name"),
            );
        }
    }
    files.sort();

    let mut declared = BTreeSet::new();
    let entry = "shared.rs";
    let path = tests.join(entry);
    let text = fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    for line in text.lines() {
        if let Some(rest) = line.trim().strip_prefix("#[path = \"")
            && let Some((name, _)) = rest.split_once('"')
        {
            declared.insert(name.to_string());
        }
    }

    files
        .into_iter()
        .filter(|name| name != entry && !declared.contains(name))
        .map(|name| format!("crates/shared/tests/{name}"))
        .collect()
}

#[test]
fn shared_tests_every_file_is_declared_by_the_one_test_binary() {
    const MIN_SHARED_TEST_FILES: usize = 20;

    let root = repo();
    let tests = root.join("crates/shared/tests");
    assert!(
        tests.join("shared.rs").is_file(),
        "crates/shared/tests/shared.rs is the shared crate's test entry point (#4610)"
    );
    let rust_files = fs::read_dir(&tests)
        .expect("the shared tests directory")
        .map(|entry| entry.expect("a shared test directory entry"))
        .filter(|entry| {
            entry
                .path()
                .extension()
                .is_some_and(|extension| extension == "rs")
        })
        .count();
    assert!(
        rust_files > MIN_SHARED_TEST_FILES,
        "only {rust_files} Rust files found under crates/shared/tests"
    );

    let found = undeclared_shared_tests(&root);
    assert!(
        found.is_empty(),
        "jackioh-shared has autotests = false (#4610): add each test file to crates/shared/tests/shared.rs with a #[path] declaration: {found:?}"
    );
}

#[test]
fn shared_tests_the_check_refuses_a_planted_undeclared_file() {
    let scratch = Scratch(std::env::temp_dir().join(format!(
        "jackioh-shared-tests-{}-{}",
        std::process::id(),
        SCRATCH.fetch_add(1, Ordering::Relaxed)
    )));
    let root = scratch.0.as_path();
    let _ = fs::remove_dir_all(root);
    let tests = root.join("crates/shared/tests");
    fs::create_dir_all(&tests).expect("the shared tests directory");
    fs::write(tests.join("shared.rs"), "#[path = \"a.rs\"]\nmod a;\n").expect("the shared test entry point");
    fs::write(tests.join("a.rs"), "").expect("the declared test");
    fs::write(tests.join("planted.rs"), "").expect("the planted test");
    fs::write(tests.join("shared_planted.rs"), "").expect("the planted prefixed test");

    assert_eq!(
        undeclared_shared_tests(root),
        [
            "crates/shared/tests/planted.rs",
            "crates/shared/tests/shared_planted.rs",
        ]
    );

    fs::write(
        tests.join("shared.rs"),
        "#[path = \"a.rs\"]\nmod a;\n#[path = \"planted.rs\"]\nmod planted;\n#[path = \"shared_planted.rs\"]\nmod shared_planted;\n",
    )
    .expect("the shared test entry point");
    assert!(undeclared_shared_tests(root).is_empty());
}

/// Strip comments from TypeScript source, keeping string literals and newline structure, so comments
/// mentioning commands do not count as coverage (#4287).
fn strip_ts_comments(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let mut chars = src.chars().peekable();

    #[derive(Copy, Clone, PartialEq, Eq)]
    enum State {
        Code,
        SingleQuote,
        DoubleQuote,
        Template,
        LineComment,
        BlockComment,
    }

    let mut state = State::Code;
    let mut escape = false;

    while let Some(c) = chars.next() {
        match state {
            State::Code => {
                if c == '\'' {
                    state = State::SingleQuote;
                    out.push(c);
                } else if c == '"' {
                    state = State::DoubleQuote;
                    out.push(c);
                } else if c == '`' {
                    state = State::Template;
                    out.push(c);
                } else if c == '/' && chars.peek() == Some(&'/') {
                    chars.next();
                    state = State::LineComment;
                } else if c == '/' && chars.peek() == Some(&'*') {
                    chars.next();
                    state = State::BlockComment;
                } else {
                    out.push(c);
                }
            }
            State::SingleQuote => {
                out.push(c);
                if escape {
                    escape = false;
                } else if c == '\\' {
                    escape = true;
                } else if c == '\'' {
                    state = State::Code;
                }
            }
            State::DoubleQuote => {
                out.push(c);
                if escape {
                    escape = false;
                } else if c == '\\' {
                    escape = true;
                } else if c == '"' {
                    state = State::Code;
                }
            }
            State::Template => {
                out.push(c);
                if escape {
                    escape = false;
                } else if c == '\\' {
                    escape = true;
                } else if c == '`' {
                    state = State::Code;
                }
            }
            State::LineComment => {
                if c == '\n' {
                    out.push('\n');
                    state = State::Code;
                }
            }
            State::BlockComment => {
                if c == '\n' {
                    out.push('\n');
                } else if c == '*' && chars.peek() == Some(&'/') {
                    chars.next();
                    state = State::Code;
                }
            }
        }
    }
    out
}

/// Parse end-to-end spec numbers cited in a table row's description cell (#4287): "e2e spec(s) "
/// followed by spec numbers and an action verb.
fn parse_e2e_spec_citations(does: &str) -> Vec<String> {
    let mut citations = Vec::new();
    let mut remaining = does;
    while let Some(idx) = remaining.find("e2e spec") {
        let after = &remaining[idx + "e2e spec".len()..];
        let after_prefix = after.strip_prefix("s ").or_else(|| after.strip_prefix(' '));
        if let Some(rest) = after_prefix {
            let mut candidates = Vec::new();
            let mut found_verb = false;
            for word in rest.split_whitespace() {
                let clean = word.trim_matches(|c: char| !c.is_ascii_alphanumeric());
                if clean.is_empty() {
                    continue;
                }
                if clean == "and" || clean == "or" {
                    continue;
                }
                if clean.chars().all(|c| c.is_ascii_digit()) {
                    candidates.push(clean.to_string());
                } else {
                    let lower = clean.to_ascii_lowercase();
                    if matches!(
                        lower.as_str(),
                        "check"
                            | "checks"
                            | "verify"
                            | "verifies"
                            | "exercise"
                            | "exercises"
                            | "fold"
                            | "folds"
                            | "test"
                            | "tests"
                    ) {
                        found_verb = true;
                    }
                    break;
                }
            }
            if found_verb && !candidates.is_empty() {
                citations.extend(candidates);
            }
        }
        remaining = &remaining[idx + "e2e spec".len()..];
    }
    citations
}

fn spec_invokes_command(code: &str, cmd: &str) -> bool {
    let check_helper = format!("{cmd}Check");
    let hash_task = format!("{cmd}Hash");
    let task_call = format!("cy.task(\"{cmd}\"");
    let task_call_single = format!("cy.task('{cmd}'");
    let task_hash_call = format!("cy.task(\"{cmd}Hash\"");
    let task_hash_call_single = format!("cy.task('{cmd}Hash'");
    let jackioh_call = format!("jackioh {cmd}");

    code.contains(&check_helper)
        || code.contains(&hash_task)
        || code.contains(&task_call)
        || code.contains(&task_call_single)
        || code.contains(&task_hash_call)
        || code.contains(&task_hash_call_single)
        || code.contains(&jackioh_call)
}

fn split_table_row(row: &str) -> Vec<&str> {
    let trimmed = row.trim();
    if !trimmed.starts_with('|') {
        return Vec::new();
    }
    let inner = if trimmed.ends_with('|') && !trimmed.ends_with("\\|") {
        &trimmed[1..trimmed.len() - 1]
    } else {
        &trimmed[1..]
    };
    let mut cells = Vec::new();
    let mut last = 0;
    let bytes = inner.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'|' {
            let mut backslashes = 0;
            let mut j = i;
            while j > 0 && bytes[j - 1] == b'\\' {
                backslashes += 1;
                j -= 1;
            }
            if backslashes % 2 == 0 {
                cells.push(&inner[last..i]);
                last = i + 1;
            }
        }
        i += 1;
    }
    cells.push(&inner[last..]);
    cells
}

fn e2e_spec_files(e2e_dir: &Path, number: &str) -> Vec<PathBuf> {
    let mut matching_files: Vec<PathBuf> = Vec::new();
    if let Ok(entries) = fs::read_dir(e2e_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            if let Some(file_name) = path.file_name().and_then(|n| n.to_str()) {
                let alt = number.parse::<u32>().ok().map(|n| format!("{n:02}-"));
                if file_name.starts_with(&format!("{number}-"))
                    || alt.as_deref().is_some_and(|prefix| file_name.starts_with(prefix))
                {
                    matching_files.push(path);
                }
            }
        }
    }
    matching_files.sort();
    matching_files
}

fn table_e2e_citation_problems(readme: &str, e2e_dir: &Path) -> Vec<String> {
    let mut problems = Vec::new();
    let rows: Vec<&str> = readme
        .lines()
        .skip_while(|line| !line.starts_with("| Command |"))
        .skip(2)
        .take_while(|line| line.starts_with('|'))
        .collect();

    for row in rows {
        let cells = split_table_row(row);
        if cells.len() < 3 {
            continue;
        }
        let command_cell = cells[0].trim();
        let cmd = match command_cell
            .split('`')
            .nth(1)
            .and_then(|span| span.split_whitespace().next())
        {
            Some(c) => c,
            None => continue,
        };
        let does_cell = cells[2..].join("|");
        let cited_specs = parse_e2e_spec_citations(&does_cell);
        for number in cited_specs {
            let matching_files = e2e_spec_files(e2e_dir, &number);
            if matching_files.is_empty() {
                problems.push(format!(
                    "row `{cmd}` cites e2e spec {number}, but no spec file matching `{number}-*` exists in e2e/cypress/e2e"
                ));
            } else {
                let any_invokes = matching_files.iter().any(|path| {
                    if let Ok(content) = fs::read_to_string(path) {
                        let stripped = strip_ts_comments(&content);
                        spec_invokes_command(&stripped, cmd)
                    } else {
                        false
                    }
                });
                if !any_invokes {
                    let names: Vec<_> = matching_files
                        .iter()
                        .filter_map(|p| p.file_name().and_then(|n| n.to_str()))
                        .collect();
                    problems.push(format!(
                        "row `{cmd}` cites e2e spec {number}, but `{}` does not invoke the command or its task",
                        names.join(", ")
                    ));
                }
            }
        }
    }
    problems
}

#[test]
fn readme_the_command_table_cites_existing_e2e_specs_that_use_the_command() {
    let readme = fs::read_to_string(repo().join("crates/tools/README.md")).expect("the tools README");
    let problems = table_e2e_citation_problems(&readme, &repo().join("e2e/cypress/e2e"));
    assert!(
        problems.is_empty(),
        "crates/tools/README.md's command table cites stale, missing or unused e2e specs (#4287): {problems:#?}"
    );
}

#[test]
fn readme_e2e_spec_hold_catches_missing_and_unused_specs() {
    let e2e_dir = repo().join("e2e/cypress/e2e");

    assert_eq!(
        parse_e2e_spec_citations("e2e specs 01, 13 and 40 check the browser's hash with it."),
        ["01", "13", "40"]
    );
    assert_eq!(
        parse_e2e_spec_citations("e2e specs 01 and 13 check the browser's hash with it."),
        ["01", "13"]
    );
    assert_eq!(
        parse_e2e_spec_citations("e.g. e2e spec 13's PracticeDebug"),
        Vec::<String>::new()
    );

    let missing_spec_readme = "\
| Command | Module | Does |
| --- | --- | --- |
| `replay` | `replay.rs` | e2e specs 01, 13 and 40 check the browser's hash with it. |
";
    let problems_missing = table_e2e_citation_problems(missing_spec_readme, &e2e_dir);
    assert_eq!(
        problems_missing,
        ["row `replay` cites e2e spec 40, but no spec file matching `40-*` exists in e2e/cypress/e2e"]
    );

    let unused_spec_readme = "\
| Command | Module | Does |
| --- | --- | --- |
| `replay` | `replay.rs` | e2e spec 05 checks the browser's hash with it. |
";
    let problems_unused = table_e2e_citation_problems(unused_spec_readme, &e2e_dir);
    assert_eq!(
        problems_unused,
        ["row `replay` cites e2e spec 05, but `05-reconnect.cy.ts` does not invoke the command or its task"]
    );

    let comment_only_code = "/* cy.replayCheck(\"01\"); */\n// jackioh replay\nconst x = 1;";
    let stripped = strip_ts_comments(comment_only_code);
    assert!(!spec_invokes_command(&stripped, "replay"));
    let actual_code = "cy.replayCheck(\"01\");";
    assert!(spec_invokes_command(&strip_ts_comments(actual_code), "replay"));

    let valid_readme = "\
| Command | Module | Does |
| --- | --- | --- |
| `replay` | `replay.rs` | e2e specs 01 and 13 check the browser's hash with it. |
";
    let problems_valid = table_e2e_citation_problems(valid_readme, &e2e_dir);
    assert!(
        problems_valid.is_empty(),
        "unexpected problems: {problems_valid:#?}"
    );
}

/// #7631: `e2e/README.md`'s sentence listing the end-to-end specs against the spec files' stems. A file is
/// covered when its number is cited bare, inside a `NN`–`NN` range or as a cited stem's prefix; a cited
/// number or stem with no file is stale.
fn e2e_readme_spec_list_problems(sentence: &str, stems: &[&str]) -> Vec<String> {
    let is_number = |span: &str| span.len() == 2 && span.bytes().all(|b| b.is_ascii_digit());
    let mut numbers: Vec<String> = Vec::new();
    let mut cited_stems: Vec<String> = Vec::new();
    let mut previous: Option<String> = None;
    let mut parts = sentence.split('`');
    let mut between = parts.next().unwrap_or("");
    while let (Some(span), Some(after)) = (parts.next(), parts.next()) {
        if is_number(span) {
            let ranged = between.trim() == "–";
            match (ranged, previous.as_deref()) {
                (true, Some(from)) => {
                    let (from, to): (u32, u32) = (from.parse().unwrap_or(0), span.parse().unwrap_or(0));
                    numbers.extend((from + 1..=to).map(|n| format!("{n:02}")));
                }
                _ => numbers.push(span.to_string()),
            }
            previous = Some(span.to_string());
        } else if span.len() > 3 && span.get(..2).is_some_and(is_number) && span.as_bytes()[2] == b'-' {
            numbers.push(span[..2].to_string());
            cited_stems.push(span.to_string());
            previous = None;
        } else {
            previous = None;
        }
        between = after;
    }
    let mut problems = Vec::new();
    for stem in stems {
        if !numbers
            .iter()
            .any(|number| stem.starts_with(&format!("{number}-")))
        {
            problems.push(format!(
                "e2e/cypress/e2e/{stem}.cy.ts: e2e/README.md's spec list (line 3) cites neither its number nor its name"
            ));
        }
    }
    for stem in &cited_stems {
        if !stems.contains(&stem.as_str()) {
            problems.push(format!(
                "e2e/README.md's spec list cites `{stem}`, but e2e/cypress/e2e/{stem}.cy.ts does not exist"
            ));
        }
    }
    for number in &numbers {
        if !stems.iter().any(|stem| stem.starts_with(&format!("{number}-"))) {
            problems.push(format!(
                "e2e/README.md's spec list cites `{number}`, but no e2e/cypress/e2e/{number}-*.cy.ts exists"
            ));
        }
    }
    problems.dedup();
    problems
}

#[test]
fn readme_e2e_readme_names_every_spec() {
    let readme = fs::read_to_string(repo().join("e2e/README.md")).expect("the e2e README");
    let sentence = readme
        .lines()
        .find(|line| line.starts_with("The end-to-end specs are"))
        .and_then(|line| line.split(". The component specs").next())
        .expect("e2e/README.md lists its specs in a line that starts `The end-to-end specs are`");
    let mut stems: Vec<String> = fs::read_dir(repo().join("e2e/cypress/e2e"))
        .expect("e2e/cypress/e2e")
        .flatten()
        .filter_map(|entry| {
            entry
                .file_name()
                .to_str()?
                .strip_suffix(".cy.ts")
                .map(str::to_string)
        })
        .collect();
    stems.sort();
    assert!(stems.len() > 50, "only {} specs in e2e/cypress/e2e", stems.len());
    let stems: Vec<&str> = stems.iter().map(String::as_str).collect();
    let problems = e2e_readme_spec_list_problems(sentence, &stems);
    assert!(
        problems.is_empty(),
        "e2e/README.md's list of specs and e2e/cypress/e2e disagree (#7631): give each spec its phrase: {problems:#?}"
    );
}

#[test]
fn readme_e2e_spec_list_catches_an_uncited_and_a_deleted_spec() {
    let stems = ["01-a", "02-b", "03-c", "05-e", "05-f", "06-g"];
    let valid = "specs: `01`–`03`, the e's `05-e` and `05-f`, the g's `06`";
    assert!(e2e_readme_spec_list_problems(valid, &stems).is_empty());
    assert_eq!(
        e2e_readme_spec_list_problems("specs: `01`–`03`, the e's `05-e` and `05-f`", &stems),
        [
            "e2e/cypress/e2e/06-g.cy.ts: e2e/README.md's spec list (line 3) cites neither its number nor its name"
        ]
    );
    assert_eq!(
        e2e_readme_spec_list_problems(&format!("{valid} and the smoke's `99`"), &stems),
        ["e2e/README.md's spec list cites `99`, but no e2e/cypress/e2e/99-*.cy.ts exists"]
    );
    assert_eq!(
        e2e_readme_spec_list_problems(&format!("{valid}, the h's `07-h`"), &stems),
        [
            "e2e/README.md's spec list cites `07-h`, but e2e/cypress/e2e/07-h.cy.ts does not exist",
            "e2e/README.md's spec list cites `07`, but no e2e/cypress/e2e/07-*.cy.ts exists"
        ]
    );
}

/// #9889: whether a spec's code, comments aside, reaches the E2E server. Each marker is a call
/// the server alone answers: `apiUrl(` builds its URL, `server.http(`/`server.ws(` read its
/// addresses, `wsPlayer(` opens a seat's socket, `enqueue(` queues a networked match and
/// `freeAccount(` frees the server's accounts (`cy.freeAccount` holds it too). Local `cy.task`
/// names (`log`, `legibilityClip`, `tutorialLessons`, the replay hash) and a `cy.request` of a
/// static asset never match, and a `with no server` comment vanishes with the comments.
fn spec_touches_e2e_server(code: &str) -> bool {
    const MARKERS: &[&str] = &[
        "apiUrl(",
        "server.http(",
        "server.ws(",
        "wsPlayer(",
        "enqueue(",
        "freeAccount(",
    ];
    MARKERS.iter().any(|marker| code.contains(marker))
}

/// #9889: the bare spec numbers of `e2e/README.md`'s `# 2. the server` line, read off what
/// follows `for the networked specs`. The line holds no backticks, so the #7631 backtick parser
/// would cite nothing; the leading `# 2.` stays before the marker and is never cited.
fn parse_networked_spec_numbers(line: &str) -> Vec<String> {
    let Some((_, after)) = line.split_once("for the networked specs") else {
        return Vec::new();
    };
    after
        .split(|c: char| !c.is_ascii_digit())
        .filter(|token| !token.is_empty())
        .filter_map(|token| token.parse::<u32>().ok())
        .filter(|number| (1..=99).contains(number))
        .map(|number| format!("{number:02}"))
        .collect()
}

/// #9889: the two-digit number of a spec file's stem (`61-formats.cy.ts` is `61`), so one
/// citation covers each file sharing it (`56-play-hub`, `56-board-notices-overlay`).
fn e2e_spec_number(file_name: &str) -> Option<String> {
    let prefix = file_name.split('-').next()?;
    let number: u32 = prefix.parse().ok()?;
    (1..=99).contains(&number).then(|| format!("{number:02}"))
}

/// #10196: a spec's source, and after it that of each `e2e/support/` module it imports that declares
/// tests (`describe(`), as spec 46's two files play `menusFit.ts`'s. A module of helpers alone is left
/// out: importing one does not say the spec calls the server.
fn with_support_tests(source: &str, support: impl Fn(&str) -> Option<String>) -> String {
    let mut whole = source.to_string();
    for import in source.split("\"../../support/").skip(1) {
        let file = import.split('"').next().unwrap_or_default();
        if let Some(module) = support(file).filter(|module| strip_ts_comments(module).contains("describe(")) {
            whole.push('\n');
            whole.push_str(&module);
        }
    }
    whole
}

/// #9889: one line for each touching spec whose number `cited` names nowhere, and for each
/// cited number no touching spec file holds (no file, or files that reach the server nowhere).
fn networked_spec_gaps(cited: &[String], specs: &[(String, String)]) -> Vec<String> {
    let mut gaps = Vec::new();
    for (name, source) in specs {
        let Some(number) = e2e_spec_number(name) else {
            continue;
        };
        if spec_touches_e2e_server(&strip_ts_comments(source)) && !cited.iter().any(|cited| cited == &number)
        {
            gaps.push(format!(
                "e2e/cypress/e2e/{name}: touches the server but e2e/README.md's networked specs list cites no {number}"
            ));
        }
    }
    for number in cited {
        let covered = specs.iter().any(|(name, source)| {
            e2e_spec_number(name).as_deref() == Some(number.as_str())
                && spec_touches_e2e_server(&strip_ts_comments(source))
        });
        if !covered {
            gaps.push(format!(
                "e2e/README.md's networked specs list cites {number}, but no e2e/cypress/e2e/{number}-*.cy.ts touches the server"
            ));
        }
    }
    gaps
}

#[test]
fn readme_e2e_networked_specs_match_server_use() {
    let readme = fs::read_to_string(repo().join("e2e/README.md")).expect("the e2e README");
    let line = readme
        .lines()
        .find(|line| line.starts_with("# 2. the server"))
        .expect("e2e/README.md holds a `# 2. the server` line listing the networked specs");
    let cited = parse_networked_spec_numbers(line);
    assert!(
        cited.len() > 25,
        "only {} networked specs read off e2e/README.md's `# 2. the server` line; its shape changed: {cited:?}",
        cited.len()
    );
    let mut files = Vec::new();
    ts_sources(&repo().join(E2E_SPECS), &mut files);
    files.sort();
    assert!(files.len() > 50, "only {} specs in e2e/cypress/e2e", files.len());
    let specs: Vec<(String, String)> = files
        .iter()
        .map(|path| {
            let name = path.file_name().and_then(|name| name.to_str()).expect("a name");
            let source = fs::read_to_string(path).expect("a readable spec");
            let support = |file: &str| fs::read_to_string(repo().join("e2e/support").join(file)).ok();
            (name.to_string(), with_support_tests(&source, support))
        })
        .collect();
    let gaps = networked_spec_gaps(&cited, &specs);
    assert!(
        gaps.is_empty(),
        "e2e/README.md's networked specs list and e2e/cypress/e2e disagree (#9889): boot the server for every touching spec, cite every touched number: {gaps:?}"
    );
}

#[test]
fn readme_e2e_networked_spec_scan_follows_tests_kept_in_support() {
    let support = |file: &str| match file {
        "tests.ts" => Some("describe(\"46\", () => { cy.freeAccount(p1); });".to_string()),
        "helpers.ts" => Some("// describe( nothing\nexport const url = apiUrl(\"/x\");".to_string()),
        _ => None,
    };
    let touches = |file: &str| {
        let spec = format!("import {{ play }} from \"../../support/{file}\";\nplay(0);\n");
        spec_touches_e2e_server(&strip_ts_comments(&with_support_tests(&spec, support)))
    };
    assert!(touches("tests.ts"));
    assert!(
        !touches("helpers.ts"),
        "a module of helpers says nothing of the spec"
    );
    assert!(!touches("missing.ts"));
}

#[test]
fn readme_e2e_networked_spec_scan_finds_gaps() {
    assert_eq!(
        parse_networked_spec_numbers("# 2. the server, in E2E mode, for the networked specs 05, 06, 68"),
        ["05", "06", "68"]
    );
    assert!(parse_networked_spec_numbers("nothing to cite here").is_empty());
    for marker in [
        "apiUrl(",
        "server.http(",
        "server.ws(",
        "wsPlayer(",
        "enqueue(",
        "freeAccount(",
    ] {
        assert!(
            spec_touches_e2e_server(&strip_ts_comments(&format!("x{marker}y"))),
            "{marker} touches the server"
        );
    }
    for quiet in [
        "cy.visit(\"/\");\n",
        "cy.task(\"log\", \"done\");\n",
        "cy.task(\"legibilityClip\", name);\n",
        "// cy.freeAccount(accounts.p1());\ncy.visit(\"/\");\n",
        "/* apiUrl(\"/api/queue\") */\ncy.visit(\"/\");\n",
    ] {
        assert!(
            !spec_touches_e2e_server(&strip_ts_comments(quiet)),
            "touches nothing: {quiet:?}"
        );
    }
    let spec = |name: &str, source: &str| (name.to_string(), source.to_string());
    let offline = spec("13-offline.cy.ts", "cy.visit(\"/\");\n");
    let networked = spec(
        "61-formats.cy.ts",
        "cy.freeAccount(accounts.p1());\ncy.visit(\"/\");\n",
    );
    assert!(networked_spec_gaps(&["61".to_string()], std::slice::from_ref(&networked)).is_empty());
    assert!(networked_spec_gaps(&[], std::slice::from_ref(&offline)).is_empty());
    let touched = spec(
        "13-offline.cy.ts",
        "cy.visit(\"/\");\ncy.freeAccount(accounts.p1());\n",
    );
    assert_eq!(
        networked_spec_gaps(&["61".to_string()], &[touched, networked.clone()]),
        [
            "e2e/cypress/e2e/13-offline.cy.ts: touches the server but e2e/README.md's networked specs list cites no 13"
        ]
    );
    assert_eq!(
        networked_spec_gaps(
            &["61".to_string(), "65".to_string()],
            std::slice::from_ref(&networked)
        ),
        [
            "e2e/README.md's networked specs list cites 65, but no e2e/cypress/e2e/65-*.cy.ts touches the server"
        ]
    );
    let quiet_file = spec(
        "65-puzzles.cy.ts",
        "// apiUrl(E2E_RESEED_PATH)\ncy.visit(\"/\");\n",
    );
    assert_eq!(
        networked_spec_gaps(&["61".to_string(), "65".to_string()], &[networked, quiet_file]),
        [
            "e2e/README.md's networked specs list cites 65, but no e2e/cypress/e2e/65-*.cy.ts touches the server"
        ]
    );
}

/// The binding names of `crates/wasm/README.md`'s binding table (#6728): each backticked span of
/// the first cell, read as the identifier before `(` (`` `create_game(args)` `` is `create_game`,
/// a bare `` `find_instance` `` is itself). Only the first cell is read, so the `Answers` cells'
/// backticked JSON never becomes an expected binding.
fn wasm_table_bindings(readme: &str) -> Vec<String> {
    readme
        .lines()
        .skip_while(|line| !line.starts_with("| Binding |"))
        .skip(2)
        .take_while(|line| line.starts_with('|'))
        .flat_map(|row| {
            split_table_row(row)
                .into_iter()
                .next()
                .unwrap_or("")
                .split('`')
                .skip(1)
                .step_by(2)
                .map(|span| span.split('(').next().unwrap_or("").trim().to_string())
                .filter(|name| !name.is_empty())
                .collect::<Vec<_>>()
        })
        .collect()
}

/// Every `pub fn` whose item carries `#[wasm_bindgen]` in `crates/wasm/src/lib.rs` (#6728). The
/// attribute arms the next `pub fn` line, which names the binding even when its signature spans
/// lines (`ai_decide`, `choose_action`). The unannotated `fn js` helper never arms it, so it is
/// never listed.
fn wasm_exported_bindings(source: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut armed = false;
    for line in source.lines() {
        let trimmed = line.trim();
        if trimmed == "#[wasm_bindgen]" || trimmed.starts_with("#[wasm_bindgen(") {
            armed = true;
        } else if armed && let Some(rest) = trimmed.strip_prefix("pub fn ") {
            let name: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            if !name.is_empty() {
                names.push(name);
            }
            armed = false;
        } else if !(trimmed.starts_with("///")
            || trimmed.starts_with("//!")
            || trimmed.starts_with("//")
            || trimmed.is_empty()
            || trimmed.starts_with("#["))
        {
            armed = false;
        }
    }
    names
}

/// Where the wasm README's binding table and `src/lib.rs`'s `#[wasm_bindgen]` exports disagree
/// (#6728): every export in a row, every row naming an export.
fn wasm_binding_drift(table: &[String], exports: &[String]) -> Vec<String> {
    let mut problems = Vec::new();
    for export in exports {
        if !table.iter().any(|name| name == export) {
            problems.push(format!("`{export}` is in no row of the table"));
        }
    }
    for name in table {
        if !exports.iter().any(|export| export == name) {
            problems.push(format!(
                "`{name}` is in no `#[wasm_bindgen]` export of `src/lib.rs`"
            ));
        }
    }
    problems
}

#[test]
fn wasm_the_readme_binding_table_is_the_wasm_exports() {
    let readme = fs::read_to_string(repo().join("crates/wasm/README.md")).expect("the wasm README");
    let table = wasm_table_bindings(&readme);
    assert!(
        table.len() > 60,
        "only {} bindings read off crates/wasm/README.md's binding table; its shape changed: {table:?}",
        table.len()
    );
    let source = fs::read_to_string(repo().join("crates/wasm/src/lib.rs")).expect("lib.rs reads");
    let exports = wasm_exported_bindings(&source);
    assert!(
        exports.len() > 60,
        "only {} `#[wasm_bindgen]` exports read off crates/wasm/src/lib.rs; its shape changed: {exports:?}",
        exports.len()
    );
    let problems = wasm_binding_drift(&table, &exports);
    assert!(
        problems.is_empty(),
        "crates/wasm/README.md's binding table and `src/lib.rs`'s `#[wasm_bindgen]` exports disagree (#6728): fix the row, or the binding: {problems:#?}"
    );
}

#[test]
fn wasm_the_binding_drift_check_finds_each_disagreement() {
    let readme = "\
| Binding | Answers |
| --- | --- |
| `create_game(args)`, `begin_game(state)` | a `GameState`, then `{ state, events, error? }` |
| `last_board_for`, `seat_played_by`, `find_instance` | as the engine's |
";
    assert_eq!(
        wasm_table_bindings(readme),
        [
            "create_game",
            "begin_game",
            "last_board_for",
            "seat_played_by",
            "find_instance"
        ]
    );
    // The Answers cells' backticked JSON never becomes a binding, and neither does a backtick in
    // prose outside the table.
    let prose = "Nothing here.\n\n`reduce(state, action)` is named in prose.\n";
    assert!(wasm_table_bindings(prose).is_empty());

    let source = "\
fn js<T>(answer: Result<T, String>) -> Result<T, JsError> {
    unimplemented!()
}

/// Once, before any other binding.
#[wasm_bindgen]
pub fn init() {
}

/// The AI's move, answered with its best so far.
#[wasm_bindgen]
pub fn ai_decide(
    state_json: &str,
    seat: &str,
) -> Result<String, JsError> {
    unimplemented!()
}
";
    assert_eq!(wasm_exported_bindings(source), ["init", "ai_decide"]);

    let table = ["create_game".to_string(), "stale_row".to_string()];
    let exports = ["create_game".to_string(), "new_binding".to_string()];
    assert_eq!(
        wasm_binding_drift(&table, &exports),
        [
            "`new_binding` is in no row of the table",
            "`stale_row` is in no `#[wasm_bindgen]` export of `src/lib.rs`",
        ]
    );
    assert!(wasm_binding_drift(&table[..1], &exports[..1]).is_empty());
}

/// `index.ts` wraps each export as `normal.<export>(…)` in a camelCase function (#7579).
const WASM_WRAPPERS: &str = "apps/web/src/wasm/index.ts";
const WASM_CLIENT: &str = "apps/web/src";

/// Bindings the client never calls, each with its one-line reason (#7579). Empty.
const WASM_UNCALLED_EXEMPT: &[(&str, &str)] = &[];

/// `text` without its comments, quotes respected: a comment is no caller (#7579).
fn wasm_without_comments(text: &str) -> String {
    #[derive(Clone, Copy, PartialEq)]
    enum Mode {
        Code,
        Line,
        Block,
        Quote(char),
    }
    let mut out = String::with_capacity(text.len());
    let mut mode = Mode::Code;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match mode {
            Mode::Code => match (c, chars.peek().copied()) {
                ('/', Some('/')) => {
                    chars.next();
                    mode = Mode::Line;
                }
                ('/', Some('*')) => {
                    chars.next();
                    mode = Mode::Block;
                }
                ('"' | '\'' | '`', _) => {
                    mode = Mode::Quote(c);
                    out.push(c);
                }
                _ => out.push(c),
            },
            Mode::Line => {
                if c == '\n' {
                    mode = Mode::Code;
                    out.push(c);
                }
            }
            Mode::Block => {
                if c == '*' && chars.peek() == Some(&'/') {
                    chars.next();
                    mode = Mode::Code;
                } else if c == '\n' {
                    out.push(c);
                }
            }
            Mode::Quote(q) => {
                out.push(c);
                if c == '\\' {
                    if let Some(next) = chars.next() {
                        out.push(next);
                    }
                } else if c == q || (c == '\n' && q != '`') {
                    mode = Mode::Code;
                }
            }
        }
    }
    out
}

fn wasm_is_ident_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '$'
}

/// Whether `name` stands in `text` as a whole identifier, not inside a longer one.
fn wasm_names(text: &str, name: &str) -> usize {
    let mut count = 0;
    let mut from = 0;
    while let Some(found) = text[from..].find(name) {
        let start = from + found;
        let end = start + name.len();
        let before = text[..start].chars().next_back();
        let after = text[end..].chars().next();
        if !before.is_some_and(wasm_is_ident_char) && !after.is_some_and(wasm_is_ident_char) {
            count += 1;
        }
        from = end;
    }
    count
}

/// `path` with its `.` and `..` parts folded away.
fn wasm_normalized(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

/// Where `word` last stands in `text` as a whole identifier.
fn wasm_last_word(text: &str, word: &str) -> Option<usize> {
    let mut last = None;
    let mut from = 0;
    while let Some(found) = text[from..].find(word) {
        let start = from + found;
        let end = start + word.len();
        let before = text[..start].chars().next_back();
        let after = text[end..].chars().next();
        if !before.is_some_and(wasm_is_ident_char) && !after.is_some_and(wasm_is_ident_char) {
            last = Some(start);
        }
        from = end;
    }
    last
}

/// What the file at `path` takes from the module `wrapper_path`: the names in its `{ … }` import
/// (or re-export) lists, as the module spells them, and the namespaces it binds with `* as`.
fn wasm_imports_of(path: &str, text: &str, wrapper_path: &str) -> (Vec<String>, Vec<String>) {
    let dir = path.rsplit_once('/').map_or("", |(dir, _)| dir);
    let mut named = Vec::new();
    let mut spaces = Vec::new();
    let mut from = 0;
    while let Some(found) = text[from..].find("from") {
        let start = from + found;
        let end = start + "from".len();
        from = end;
        let before = text[..start].chars().next_back();
        if before.is_some_and(wasm_is_ident_char) {
            continue;
        }
        let rest = text[end..].trim_start();
        let Some(quote) = rest.chars().next().filter(|c| matches!(c, '"' | '\'')) else {
            continue;
        };
        let Some(spec) = rest[1..].split(quote).next() else {
            continue;
        };
        if !spec.starts_with('.')
            || wasm_normalized(&format!("{dir}/{spec}")) != wasm_normalized(wrapper_path)
        {
            continue;
        }
        let head = &text[..start];
        let keyword = ["import", "export"]
            .iter()
            .filter_map(|word| wasm_last_word(head, word))
            .max()
            .unwrap_or(0);
        let clause = &head[keyword..];
        if let Some(list) = clause.split_once('{').and_then(|(_, tail)| tail.split_once('}')) {
            for item in list.0.split(',') {
                let item = item.trim();
                let item = item.strip_prefix("type ").unwrap_or(item);
                let name = item.split_whitespace().next().unwrap_or("");
                if !name.is_empty() {
                    named.push(name.to_string());
                }
            }
        }
        if let Some((_, tail)) = clause.split_once("* as ") {
            let space: String = tail
                .trim_start()
                .chars()
                .take_while(|c| wasm_is_ident_char(*c))
                .collect();
            if !space.is_empty() {
                spaces.push(space);
            }
        }
    }
    (named, spaces)
}

/// Whether the file at `path` calls the wasm module's `wrapper`: it imports it by name, or names it
/// as a member of a namespace it imports. A name merely spelled in the file is no call: `face` and
/// `reduce` are everywhere (#7579).
fn wasm_file_uses(path: &str, text: &str, wrapper_path: &str, wrapper: &str) -> bool {
    let (named, spaces) = wasm_imports_of(path, text, wrapper_path);
    named.iter().any(|name| name == wrapper)
        || spaces
            .iter()
            .any(|space| wasm_names(text, &format!("{space}.{wrapper}")) > 0)
}

/// The functions of `wrapper_source` calling `normal.<export>`: name and whether exported.
fn wasm_wrappers_of(wrapper_source: &str, export: &str) -> Vec<(String, bool)> {
    let call = format!("normal.{export}");
    let mut current: Option<(String, bool)> = None;
    let mut found: Vec<(String, bool)> = Vec::new();
    for line in wrapper_source.lines() {
        let header = line
            .strip_prefix("export ")
            .map(|rest| (rest, true))
            .or(Some((line, false)));
        if let Some((rest, exported)) = header {
            let rest = rest.strip_prefix("async ").unwrap_or(rest);
            if let Some(after) = rest.strip_prefix("function ") {
                let name: String = after.chars().take_while(|c| wasm_is_ident_char(*c)).collect();
                if !name.is_empty() {
                    current = Some((name, exported));
                }
            }
        }
        if wasm_names(line, &call) > 0
            && let Some(wrapper) = &current
            && !found.contains(wrapper)
        {
            found.push(wrapper.clone());
        }
    }
    found
}

/// Every export no client code calls (#7579): none of its wrappers is imported from `wrapper_path`
/// by a file of `other_sources` (tests count), or, unexported, named past its definition there.
/// Also an export with no wrapper and a stale `exempt` entry. Blind spot: a call by a name built at
/// run time; `exempt` is the way out.
fn wasm_uncalled_bindings(
    exports: &[String],
    wrapper_path: &str,
    wrapper_source: &str,
    other_sources: &[(String, String)],
    exempt: &[(&str, &str)],
) -> Vec<String> {
    let wrappers = wasm_without_comments(wrapper_source);
    let others: Vec<(&str, String)> = other_sources
        .iter()
        .map(|(path, text)| (path.as_str(), wasm_without_comments(text)))
        .collect();
    let mut problems = Vec::new();
    for export in exports {
        let called = wasm_wrappers_of(&wrappers, export);
        let used = called.iter().any(|(name, exported)| {
            if *exported {
                others
                    .iter()
                    .any(|(path, text)| wasm_file_uses(path, text, wrapper_path, name))
            } else {
                wasm_names(&wrappers, name) > 1
            }
        });
        let reason = exempt.iter().find(|(name, _)| name == export);
        match (used, called.is_empty(), reason) {
            (true, _, None) => {}
            (true, _, Some(_)) => problems.push(format!(
                "`{export}` is exempt from the caller scan but is called: drop its exemption"
            )),
            (false, _, Some(_)) => {}
            (false, true, None) => problems.push(format!(
                "`{export}` has no wrapper in {WASM_WRAPPERS}: nothing calls `normal.{export}`"
            )),
            (false, false, None) => {
                let names: Vec<&str> = called.iter().map(|(name, _)| name.as_str()).collect();
                problems.push(format!(
                    "`{export}` is called nowhere in {WASM_CLIENT}: its wrapper {} is named in no other file",
                    names.join(", ")
                ));
            }
        }
    }
    for (name, _) in exempt {
        if !exports.iter().any(|export| export == name) {
            problems.push(format!(
                "`{name}` is exempt from the caller scan but is no `#[wasm_bindgen]` export"
            ));
        }
    }
    problems
}

/// Every `.ts`/`.tsx` under `dir` but `pkg` (generated glue naming every export) and `node_modules`.
fn wasm_client_sources(dir: &Path, out: &mut Vec<(String, String)>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if path.is_dir() {
            if !matches!(name.as_str(), "node_modules" | "pkg") {
                wasm_client_sources(&path, out);
            }
        } else if (name.ends_with(".ts") || name.ends_with(".tsx"))
            && let Ok(text) = fs::read_to_string(&path)
        {
            let relative = path.strip_prefix(repo()).unwrap_or(&path);
            out.push((relative.to_string_lossy().replace('\\', "/"), text));
        }
    }
}

#[test]
fn wasm_every_binding_has_a_caller() {
    let source = fs::read_to_string(repo().join("crates/wasm/src/lib.rs")).expect("lib.rs reads");
    let exports = wasm_exported_bindings(&source);
    assert!(
        exports.len() > 60,
        "only {} `#[wasm_bindgen]` exports read off crates/wasm/src/lib.rs; its shape changed",
        exports.len()
    );
    let wrappers = fs::read_to_string(repo().join(WASM_WRAPPERS)).expect("the wasm wrappers read");
    let mut sources = Vec::new();
    wasm_client_sources(&repo().join(WASM_CLIENT), &mut sources);
    sources.retain(|(path, _)| path != WASM_WRAPPERS);
    assert!(
        sources.len() > 100,
        "only {} client sources read under {WASM_CLIENT}; its layout changed",
        sources.len()
    );
    let problems = wasm_uncalled_bindings(&exports, WASM_WRAPPERS, &wrappers, &sources, WASM_UNCALLED_EXEMPT);
    assert!(
        problems.is_empty(),
        "wasm bindings no client code calls (#7579): drop the binding, or give it a reasoned entry in WASM_UNCALLED_EXEMPT: {problems:#?}"
    );
}

#[test]
fn wasm_the_uncalled_binding_check_finds_each_orphan() {
    let exports: Vec<String> = ["alpha", "beta", "beta_two", "gamma", "delta", "orphan", "shared"]
        .map(String::from)
        .to_vec();
    let wrappers = "\
// normal.orphan is only a comment here.
function ready(): void {
  normal.delta();
}
export function loadIt(): void {
  ready();
}
export function alpha(): string {
  return normal.alpha();
}
export function beta(): string {
  return normal.beta();
}
export async function betaTwo(): Promise<string> {
  return normal.beta_two();
}
export function gamma(): string {
  /* normal.orphan(); */
  return normal.gamma();
}
export function sharedOne(): string {
  return normal.shared();
}
export function sharedTwo(): string {
  return normal.shared();
}
";
    let w = WASM_WRAPPERS;
    let files = |texts: &[(&str, &str)]| -> Vec<(String, String)> {
        texts
            .iter()
            .map(|(path, text)| ((*path).to_string(), (*text).to_string()))
            .collect()
    };
    let sources = files(&[
        (
            "apps/web/src/game/a.ts",
            "import { alpha } from \"../wasm/index.ts\";\nalpha();",
        ),
        (
            "apps/web/src/wasm/b.test.ts",
            "import {\n  type Thing,\n  betaTwo as two,\n} from \"./index.ts\";\ntwo();",
        ),
        (
            "apps/web/src/game/c.ts",
            "import * as wasm from \"../wasm/index.ts\";\nwasm.sharedTwo();",
        ),
        (
            "apps/web/src/game/d.ts",
            "// gamma() is mentioned here\nconst gammaRay = 1; const s = \"/*\"; /* gamma() */",
        ),
        (
            "apps/web/src/game/e.ts",
            "const beta = [1].map((x) => x); beta.length; items.beta(); wasm.beta(); const gamma = 1;",
        ),
        (
            "apps/web/src/game/f.ts",
            "import { gamma } from \"../elsewhere/index.ts\";\nimport { beta } from \"../wasm/other.ts\";",
        ),
    ]);
    let problems = wasm_uncalled_bindings(&exports, w, wrappers, &sources, &[]);
    assert_eq!(
        problems,
        [
            "`beta` is called nowhere in apps/web/src: its wrapper beta is named in no other file",
            "`gamma` is called nowhere in apps/web/src: its wrapper gamma is named in no other file",
            "`orphan` has no wrapper in apps/web/src/wasm/index.ts: nothing calls `normal.orphan`",
        ]
    );
    let exempt = [("beta", "kept for the e2e driver"), ("orphan", "dev-only")];
    assert_eq!(
        wasm_uncalled_bindings(&exports, w, wrappers, &sources, &exempt),
        ["`gamma` is called nowhere in apps/web/src: its wrapper gamma is named in no other file"]
    );
    let stale = [("alpha", "called after all"), ("missing", "no such export")];
    let problems = wasm_uncalled_bindings(&exports, w, wrappers, &sources, &stale);
    assert!(
        problems.contains(
            &"`alpha` is exempt from the caller scan but is called: drop its exemption".to_string()
        )
    );
    assert!(problems.contains(
        &"`missing` is exempt from the caller scan but is no `#[wasm_bindgen]` export".to_string()
    ));
}

const BINDGEN_SCRIPT: &str = "scripts/build-wasm.sh";
const WORKSPACE_MANIFEST: &str = "Cargo.toml";

/// Where `scripts/build-wasm.sh`'s `WASM_BINDGEN_VERSION` and the workspace `Cargo.toml`'s
/// `wasm-bindgen` pin disagree (#6750): the script's header says the downloaded CLI must be the
/// very version of the crate, so the two literals move together. The manifest's `=` pin
/// (`"=0.2.129"`) is stripped before comparing against the script's bare version.
fn wasm_bindgen_version_drift(script: &str, manifest: &str) -> Vec<String> {
    let Some(script_version) = script.lines().find_map(|line| {
        line.strip_prefix("WASM_BINDGEN_VERSION=\"")
            .and_then(|rest| rest.strip_suffix('"'))
    }) else {
        return vec![format!(
            "{BINDGEN_SCRIPT} has no `WASM_BINDGEN_VERSION=\"…\"` line for {WORKSPACE_MANIFEST}'s `wasm-bindgen` pin to be held against"
        )];
    };
    let Some(manifest_version) = manifest.lines().find_map(|line| {
        let rest = line.trim().strip_prefix("wasm-bindgen")?.trim_start();
        let rest = rest.strip_prefix('=')?.trim_start();
        rest.split('"')
            .nth(1)
            .map(|pinned| pinned.trim_start_matches('='))
    }) else {
        return vec![format!(
            "{WORKSPACE_MANIFEST} has no `wasm-bindgen = …` pin for {BINDGEN_SCRIPT}'s `WASM_BINDGEN_VERSION` to be held against"
        )];
    };
    if script_version == manifest_version {
        Vec::new()
    } else {
        vec![format!(
            "{BINDGEN_SCRIPT} pins wasm-bindgen {script_version} but {WORKSPACE_MANIFEST} pins {manifest_version}: bump the two together"
        )]
    }
}

#[test]
fn wasm_the_bindgen_version_is_the_workspace_pin() {
    let script = fs::read_to_string(repo().join(BINDGEN_SCRIPT)).expect("the build script reads");
    let manifest = fs::read_to_string(repo().join(WORKSPACE_MANIFEST)).expect("the workspace manifest reads");
    let problems = wasm_bindgen_version_drift(&script, &manifest);
    assert!(
        problems.is_empty(),
        "{BINDGEN_SCRIPT}'s `WASM_BINDGEN_VERSION` and {WORKSPACE_MANIFEST}'s `wasm-bindgen` pin disagree (#6750): bump the two together: {problems:#?}"
    );
}

#[test]
fn wasm_a_drifted_bindgen_version_names_both_files() {
    let script = fs::read_to_string(repo().join(BINDGEN_SCRIPT)).expect("the build script reads");
    let manifest = fs::read_to_string(repo().join(WORKSPACE_MANIFEST)).expect("the workspace manifest reads");
    assert!(wasm_bindgen_version_drift(&script, &manifest).is_empty());
    let drifted = [
        (
            script.replacen(
                "WASM_BINDGEN_VERSION=\"0.2.129\"",
                "WASM_BINDGEN_VERSION=\"0.2.130\"",
                1,
            ),
            manifest.clone(),
            "the script's version bumped alone",
        ),
        (
            script.clone(),
            manifest.replacen(
                "wasm-bindgen = { version = \"=0.2.129\" }",
                "wasm-bindgen = { version = \"=0.2.130\" }",
                1,
            ),
            "the manifest's pin bumped alone",
        ),
        (
            script.replacen("WASM_BINDGEN_VERSION=\"", "WASM_BINDGEN_VERSION_PINNED=\"", 1),
            manifest.clone(),
            "the script's version line missing",
        ),
        (
            script.clone(),
            manifest.replacen(
                "wasm-bindgen = { version = \"=0.2.129\" }",
                "wasm-bindgen-old = { version = \"=0.2.129\" }",
                1,
            ),
            "the manifest's pin line missing",
        ),
    ];
    for (mutated_script, mutated_manifest, what) in &drifted {
        assert_ne!(
            (&script, &manifest),
            (mutated_script, mutated_manifest),
            "{what} no longer applies"
        );
        let problems = wasm_bindgen_version_drift(mutated_script, mutated_manifest);
        assert!(!problems.is_empty(), "{what} reports no drift");
        for problem in &problems {
            assert!(
                problem.contains(BINDGEN_SCRIPT) && problem.contains(WORKSPACE_MANIFEST),
                "{what} names neither file: {problem}"
            );
        }
    }
}

/// The variants of `SetName` that `SHIPPED_SETS` lists: the rows of the engine's set table (R3114000) whose
/// stage is `Shipped`, read as text so the scans compile no engine.
fn shipped_sets() -> Vec<String> {
    let file = "crates/engine/src/wire/catalog_types.rs";
    let text = fs::read_to_string(repo().join(file)).expect(file);
    let shipped = shipped_rows(&text);
    assert!(
        shipped.iter().any(|set| set == "Core") && shipped.len() > 5,
        "{file}: only {shipped:?} read as shipped; the shape of `set_table!`'s rows changed"
    );
    shipped
}

fn shipped_rows(text: &str) -> Vec<String> {
    let Some((_, table)) = text.split_once("\nset_table![\n") else {
        return Vec::new();
    };
    table
        .lines()
        .take_while(|line| *line != "];")
        .filter(|line| line.contains("{ stage: Shipped,"))
        .filter_map(|line| line.trim_start().split_once(" = "))
        .map(|(set, _)| set.to_string())
        .collect()
}

#[test]
fn shipped_rows_are_the_set_tables_rows_at_that_stage() {
    let text = "set_table![\n    Before = \"Before\" { stage: Shipped, segment: \"b\" },\n];\n\nset_table![\n    Core = \"Core\" { stage: Shipped, segment: \"core\" },\n    Boss = \"Boss\" { stage: SinglePlayer, segment: \"boss\" },\n    Next = \"Next\" { stage: Held, segment: \"next\" },\n];\n    After = \"After\" { stage: Shipped, segment: \"a\" },\n";
    let from_table = &text[text.find("\n\n").expect("a gap")..];
    assert_eq!(shipped_rows(from_table), ["Core"]);
    assert_eq!(shipped_rows("no table"), Vec::<String>::new());
}

/// The 1-based lines of `text` where a `preview_sets(&[…])` names only sets `SHIPPED_SETS` lists (R1420).
fn previews_of_shipped_sets_only(text: &str) -> Vec<usize> {
    const CALL: &str = "preview_sets(&[";
    let shipped = shipped_sets();
    let mut lines = Vec::new();
    let mut from = 0;
    while let Some(found) = text[from..].find(CALL) {
        let start = from + found + CALL.len();
        from = start;
        let list = text[start..].split(']').next().unwrap_or("");
        let shipped_only = list
            .split(',')
            .map(|set| set.trim().rsplit("::").next().unwrap_or(""))
            .filter(|name| !name.is_empty())
            .all(|name| shipped.iter().any(|set| set == name));
        if shipped_only {
            lines.push(text[..start].matches('\n').count() + 1);
        }
    }
    lines
}

#[test]
fn preview_no_test_previews_only_sets_that_ship() {
    let root = repo();
    let mut files = Vec::new();
    rust_sources(&root.join("crates"), &mut files);
    let mut calls = 0;
    let mut stale = Vec::new();
    for file in files {
        let relative = fold(file.strip_prefix(&root).unwrap_or(&file)).unwrap_or_default();
        if relative == "crates/scans/tests/acceptance.rs" {
            continue;
        }
        let text = fs::read_to_string(&file).unwrap_or_default();
        calls += text.matches("preview_sets(&[").count();
        for line in previews_of_shipped_sets_only(&text) {
            stale.push(format!("{relative}:{line}"));
        }
    }
    assert!(calls > 0, "the scan found no `preview_sets(&[…])` under crates/");
    assert!(
        stale.is_empty(),
        "a preview of sets that all ship opens nothing (R1420): delete it, or keep only the sets `SHIPPED_SETS` does not list: {stale:?}"
    );
}

/// The 1-based lines of `text` where a `#[test]` returns from an `if set_ships(…)` branch naming
/// a set `SHIPPED_SETS` lists (R1857000): a held-set test that outlived the hold, the same class
/// as a `preview_sets(&[…])` of only shipped sets (R1420). The negated guard is
/// `negated_guards_for_shipped_sets`.
fn early_returns_for_shipped_sets(text: &str) -> Vec<usize> {
    const GUARD: &str = "if set_ships(";
    let shipped = shipped_sets();
    let code: Vec<String> = without_line_comments(text)
        .lines()
        .map(without_string_contents)
        .collect();
    // Whether each line sits in a `#[test]` function, tracked like `module_paths_outside_tests`.
    let mut test_item: Option<(i32, bool)> = None;
    let mut lines = Vec::new();
    for (index, line) in code.iter().enumerate() {
        let trimmed = line.trim();
        let Some((depth, opened)) = test_item else {
            let attribute = trimmed
                .strip_prefix("#[")
                .and_then(|rest| rest.strip_suffix("]"))
                .map(|inner| inner.split(['(', '=']).next().unwrap_or("").trim());
            if attribute.is_some_and(|path| path == "test" || path.ends_with("::test")) {
                test_item = Some((0, false));
            }
            continue;
        };
        let depth = depth
            + line
                .chars()
                .map(|c| match c {
                    '{' => 1,
                    '}' => -1,
                    _ => 0,
                })
                .sum::<i32>();
        let opened = opened || line.contains('{');
        if opened && let Some(found) = line.find(GUARD) {
            let call = line[found + GUARD.len()..].split(')').next().unwrap_or("");
            let name = call.rsplit("::").next().unwrap_or("").trim();
            if shipped.iter().any(|set| set == name) {
                let mut statement = String::new();
                let mut nested = 0_i32;
                let mut started = false;
                for statement_line in code.iter().skip(index) {
                    nested += statement_line
                        .chars()
                        .map(|c| match c {
                            '{' => 1,
                            '}' => -1,
                            _ => 0,
                        })
                        .sum::<i32>();
                    started = started || statement_line.contains('{');
                    statement.push_str(statement_line);
                    statement.push('\n');
                    if started && nested <= 0 {
                        break;
                    }
                }
                let returns = statement
                    .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                    .any(|word| word == "return");
                if returns {
                    lines.push(index + 1);
                }
            }
        }
        test_item = if opened && depth <= 0 {
            None
        } else {
            Some((depth, opened))
        };
    }
    lines
}

#[test]
fn held_no_test_returns_early_for_a_set_that_ships() {
    let root = repo();
    let mut files = Vec::new();
    rust_sources(&root.join("crates"), &mut files);
    let mut guards = 0;
    let mut stale = Vec::new();
    for file in files {
        let relative = fold(file.strip_prefix(&root).unwrap_or(&file)).unwrap_or_default();
        if relative == "crates/scans/tests/acceptance.rs" {
            continue;
        }
        let text = fs::read_to_string(&file).unwrap_or_default();
        guards += text.matches("if set_ships(").count();
        for line in early_returns_for_shipped_sets(&text) {
            stale.push(format!("{relative}:{line}"));
        }
    }
    assert!(guards > 0, "the scan found no `if set_ships(…)` under crates/");
    assert!(
        stale.is_empty(),
        "a held-set test returns now that its set ships (R1857000): drop the early return and hold the shipped set to its counts, as R1178000's test does: {stale:?}"
    );
}

#[test]
fn held_the_scan_flags_an_early_return_and_passes_a_guarded_assert() {
    // The Stinkyscape test's early return before its release (#2178).
    let early = "#[test]
fn r1857000_holds_the_stinkyscape_set_to_its_shape_alone_until_it_ships() {
    if set_ships(SetName::Stinkyscape) {
        return;
    }
    assert!(true);
}
";
    assert_eq!(early_returns_for_shipped_sets(early), [3]);
    // `patches.rs` asserts in both branches instead of returning.
    let guarded = "#[test]
fn r1857000_a_patch_reads_the_catalog_without_the_stinkyscape_set_until_it_ships() {
    let view = crate::patches::shipped_text(&held).unwrap();
    if set_ships(SetName::Stinkyscape) {
        assert_eq!(view, held);
    } else {
        assert_eq!(view, json(&catalog));
    }
}
";
    assert_eq!(early_returns_for_shipped_sets(guarded), Vec::<usize>::new());
    // A set `SHIPPED_SETS` does not list may still guard.
    let unshipped = "#[test]
fn r4577000_infinite_assault_opens_as_a_single_player_set() {
    if set_ships(SetName::InfiniteAssault) {
        return;
    }
    assert!(true);
}
";
    assert_eq!(early_returns_for_shipped_sets(unshipped), Vec::<usize>::new());
}

/// The 1-based lines of `text` where a `#[test]` guards with `if !set_ships(…)` naming a set
/// `SHIPPED_SETS` lists and the guard leaves the test vacuous once the set ships (R1857000), the
/// mirror of `early_returns_for_shipped_sets`: the guard's block returns, or it wraps the whole body
/// (no `else`, nothing after it, no assertion outside it). A `continue` in a catalog loop, or a guard
/// followed by more assertions, still passes.
fn negated_guards_for_shipped_sets(text: &str) -> Vec<usize> {
    const GUARD: &str = "if !set_ships(";
    let shipped = shipped_sets();
    let code: Vec<String> = without_line_comments(text)
        .lines()
        .map(without_string_contents)
        .collect();
    let net = |line: &str| -> i32 {
        line.chars()
            .map(|c| match c {
                '{' => 1,
                '}' => -1,
                _ => 0,
            })
            .sum()
    };
    let words = |source: &str| -> Vec<String> {
        source
            .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .map(str::to_owned)
            .collect()
    };
    // Each `#[test]` function as its first line's index and its text, tracked like `module_paths_outside_tests`.
    let mut bodies: Vec<(usize, String)> = Vec::new();
    let mut test_item: Option<(i32, bool, usize)> = None;
    for (index, line) in code.iter().enumerate() {
        let Some((depth, opened, first)) = test_item else {
            let attribute = line
                .trim()
                .strip_prefix("#[")
                .and_then(|rest| rest.strip_suffix("]"))
                .map(|inner| inner.split(['(', '=']).next().unwrap_or("").trim());
            if attribute.is_some_and(|path| path == "test" || path.ends_with("::test")) {
                test_item = Some((0, false, index + 1));
            }
            continue;
        };
        let depth = depth + net(line);
        let opened = opened || line.contains('{');
        if opened && depth <= 0 {
            let body = code[first..=index].join("\n");
            bodies.push((first, body));
            test_item = None;
        } else {
            test_item = Some((depth, opened, first));
        }
    }
    let mut lines = Vec::new();
    for (first, text) in bodies {
        // The function body: between its first `{` and its last `}`.
        let (Some(open), Some(close)) = (text.find('{'), text.rfind('}')) else {
            continue;
        };
        if close <= open {
            continue;
        }
        let body = &text[open + 1..close];
        let mut from = 0;
        while let Some(found) = body[from..].find(GUARD) {
            let at = from + found;
            from = at + GUARD.len();
            let call = body[from..].split(')').next().unwrap_or("");
            let name = call.rsplit("::").next().unwrap_or("").trim();
            if !shipped.iter().any(|set| set == name) {
                continue;
            }
            let Some(block_open) = body[from..].find('{').map(|offset| from + offset) else {
                continue;
            };
            let mut nested = 0_i32;
            let mut block_close = None;
            for (offset, c) in body[block_open..].char_indices() {
                nested += match c {
                    '{' => 1,
                    '}' => -1,
                    _ => 0,
                };
                if nested == 0 {
                    block_close = Some(block_open + offset);
                    break;
                }
            }
            let Some(block_close) = block_close else {
                continue;
            };
            let inside = &body[block_open + 1..block_close];
            let after = &body[block_close + 1..];
            let returns = words(inside).iter().any(|word| word == "return");
            let wraps_body =
                after.trim().is_empty() && !words(&body[..at]).iter().any(|word| word.contains("assert"));
            if returns || wraps_body {
                // The line is the guard's: the function's first line plus the newlines before it.
                let before = &text[..open + 1 + at];
                lines.push(first + before.matches('\n').count() + 1);
            }
        }
    }
    lines
}

#[test]
fn held_no_test_guards_its_body_with_a_negated_set_that_ships() {
    let root = repo();
    let mut files = Vec::new();
    rust_sources(&root.join("crates"), &mut files);
    let mut guards = 0;
    let mut stale = Vec::new();
    for file in files {
        let relative = fold(file.strip_prefix(&root).unwrap_or(&file)).unwrap_or_default();
        if relative == "crates/scans/tests/acceptance.rs" {
            continue;
        }
        let text = fs::read_to_string(&file).unwrap_or_default();
        guards += text.matches("if !set_ships(").count();
        for line in negated_guards_for_shipped_sets(&text) {
            stale.push(format!("{relative}:{line}"));
        }
    }
    assert!(guards > 0, "the scan found no `if !set_ships(…)` under crates/");
    assert!(
        stale.is_empty(),
        "a test is switched off by `if !set_ships(…)` now that its set ships (R1857000): drop the guard and hold the shipped set to its counts: {stale:?}"
    );
}

#[test]
fn held_the_scan_flags_a_negated_guard_that_returns_or_wraps_the_body_and_passes_census_shapes() {
    // The planted shape: an early return when the set does not ship, then the real assertions.
    let returns = "#[test]
fn r1857000_holds_the_stinkyscape_set_to_its_shape() {
    if !set_ships(SetName::Stinkyscape) {
        return;
    }
    assert!(true);
}
";
    assert_eq!(negated_guards_for_shipped_sets(returns), [3]);
    // The whole body inside the guard, after a prelude.
    let wrapped = "#[test]
fn r1857000_holds_the_stinkyscape_set_to_its_shape() {
    register_all();
    if !set_ships(SetName::Stinkyscape) {
        assert!(true);
    }
}
";
    assert_eq!(negated_guards_for_shipped_sets(wrapped), [4]);
    // `activate_listed.rs`: a `continue` in a catalog loop.
    let census = "#[test]
fn every_listed_card_activates() {
    for def in catalog() {
        if !set_ships(def.set) {
            continue;
        }
        assert!(true);
    }
}
";
    assert_eq!(negated_guards_for_shipped_sets(census), Vec::<usize>::new());
    // A literal shipped set whose block only continues.
    let looped = "#[test]
fn every_listed_card_activates() {
    for def in catalog() {
        if !set_ships(SetName::Stinkyscape) {
            continue;
        }
        assert!(true);
    }
}
";
    assert_eq!(negated_guards_for_shipped_sets(looped), Vec::<usize>::new());
    // `query.rs`: a guarded assert in the middle of a test with more assertions after it.
    let middle = "#[test]
fn r1178001_the_embiggen_pool_is_the_eight_shipped_cards() {
    assert!(true);
    if !set_ships(SetName::MeditativePlus) {
        assert_eq!(1, 1);
    }
    assert!(true);
}
";
    assert_eq!(negated_guards_for_shipped_sets(middle), Vec::<usize>::new());
    // A set `SHIPPED_SETS` does not list may still guard.
    let unshipped = "#[test]
fn r4577000_infinite_assault_opens_as_a_single_player_set() {
    if !set_ships(SetName::InfiniteAssault) {
        return;
    }
    assert!(true);
}
";
    assert_eq!(negated_guards_for_shipped_sets(unshipped), Vec::<usize>::new());
    // A pool filter outside a `#[test]` function.
    let helper = "fn pool() -> Vec<u32> {
    if !set_ships(SetName::Stinkyscape) {
        return Vec::new();
    }
    vec![1]
}
";
    assert_eq!(negated_guards_for_shipped_sets(helper), Vec::<usize>::new());
}

/// #6054: each set brief under `docs/` and the sets it was the plan of; none for a set the catalog does
/// not name yet, whose brief is still its plan.
const SET_BRIEFS: &[(&str, &[&str])] = &[
    ("classic-sets.md", &["Classic", "ClassicPlus"]),
    ("meditative-set.md", &["Meditative"]),
    ("meditative-plus-set.md", &["MeditativePlus"]),
    ("stinkyscape-set.md", &["Stinkyscape"]),
    ("training-grounds-set.md", &["TrainingGrounds"]),
    ("stinkyscape-plus-set.md", &["StinkyscapePlus"]),
    ("felinors-vs-humans-set.md", &["FelinorsVsHumans"]),
    ("stinkyscape-plus-plus-set.md", &["StinkyscapePlusPlus"]),
    ("vainglorious-set.md", &["Vainglorious"]),
    ("vainglorious-plus-set.md", &["VaingloriousPlus"]),
];

/// #6054: how a brief's file name ends (`docs/*-set.md`, `docs/*-sets.md`).
const BRIEF_SUFFIXES: [&str; 2] = ["-set.md", "-sets.md"];

/// #6054: what the banner of a brief says while its set is a plan, and may not say once the set ships.
const PLAN_BANNERS: [&str; 2] = ["proposal", "plan of record"];

/// #6054: the lines from a brief's top its title, date and banner are in.
const BRIEF_BANNER_LINES: usize = 10;

/// The phrases of `PLAN_BANNERS` in `text`'s first `BRIEF_BANNER_LINES` lines, in any case.
fn plan_banners(text: &str) -> Vec<&'static str> {
    let top: Vec<&str> = text.lines().take(BRIEF_BANNER_LINES).collect();
    let top = top.join("\n").to_lowercase();
    PLAN_BANNERS
        .into_iter()
        .filter(|phrase| top.contains(phrase))
        .collect()
}

#[test]
fn briefs_a_shipped_sets_brief_does_not_read_as_a_plan() {
    let docs = repo().join("docs");
    let mut on_disk: Vec<String> = fs::read_dir(&docs)
        .unwrap_or_else(|error| panic!("{}: {error}", docs.display()))
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().to_string())
        .filter(|name| BRIEF_SUFFIXES.iter().any(|suffix| name.ends_with(suffix)))
        .collect();
    on_disk.sort();
    let mut listed: Vec<String> = SET_BRIEFS.iter().map(|(name, _)| (*name).to_string()).collect();
    listed.sort();
    assert_eq!(
        on_disk, listed,
        "docs/'s set briefs and `SET_BRIEFS` (add the brief and its sets)"
    );
    let mut stale = Vec::new();
    let shipped = shipped_sets();
    for (name, sets) in SET_BRIEFS {
        if sets.is_empty() || !sets.iter().all(|set| shipped.iter().any(|ships| ships == set)) {
            continue;
        }
        let text = fs::read_to_string(docs.join(name)).unwrap_or_else(|error| panic!("docs/{name}: {error}"));
        for phrase in plan_banners(&text) {
            stale.push(format!("docs/{name}: \"{phrase}\""));
        }
    }
    assert!(
        stale.is_empty(),
        "a brief whose set shipped says in its first {BRIEF_BANNER_LINES} lines that it is a plan; its banner says the set shipped, in which version, and that spec/ is the source of its rules (#6054): {stale:?}"
    );
}

#[test]
fn briefs_the_scan_finds_each_old_banner_and_passes_the_shipped_one() {
    let proposal = "# Classic and Classic+\n\n2026-09-30\n\n> **Status: a proposal, not the spec.** SPEC.md is still the only source of rules.\n";
    assert_eq!(plan_banners(proposal), ["proposal"]);
    let plan = "# Meditative\n\n2026-10-08\n\n> **Status: the brief, and the Plan of Record.** SPEC is still the only source of rules.\n";
    assert_eq!(plan_banners(plan), ["plan of record"]);
    let title = "# Stinkyscape++: the plan of record\n\n> A proposal.\n";
    assert_eq!(plan_banners(title), ["proposal", "plan of record"]);
    let shipped = "# Meditative\n\n2026-10-08\n\n> **Meditative shipped in v0.3.0.** `spec/` is the source of its rules.\n";
    assert_eq!(plan_banners(shipped), Vec::<&str>::new());
    // Past the banner the brief is the build's record, which may quote what it was.
    let below = format!("{}the plan of record\n", "line\n".repeat(BRIEF_BANNER_LINES));
    assert_eq!(plan_banners(&below), Vec::<&str>::new());
}

#[test]
fn preview_the_scan_finds_each_preview_of_shipped_sets_only() {
    let text = "let _a = preview_sets(&[SetName::Core]);\nlet _b = preview_sets(&[SetName::Boss]);\nlet _c = preview_sets(&[\n    SetName::Meditative,\n    jackioh_engine::SetName::Stinkyscape,\n]);\nlet _d = preview_sets(&[SetName::MeditativePlus, SetName::Boss]);\nlet _e = preview_every_set();\n";
    assert_eq!(previews_of_shipped_sets_only(text), [1, 3]);
}

fn spec_table_constants(section: &str) -> Vec<String> {
    section
        .lines()
        .filter_map(|line| line.strip_prefix("| `"))
        .filter_map(|rest| rest.split('`').next())
        .map(str::to_string)
        .collect()
}

// §8 is one note a subsection (`spec/08-catalog/`), and the cards' radiant_stats.rs reads them with
// `include_str!`, a list a pure crate's test cannot build from the folder (CLAUDE.md rule 4): this
// holds the list to the folder.
#[test]
fn every_catalog_note_is_read_by_the_radiant_stats_test() {
    let root = repo();
    let reader = fs::read_to_string(root.join("crates/cards/tests/cross/radiant_stats.rs"))
        .expect("crates/cards/tests/cross/radiant_stats.rs");
    let mut notes: Vec<String> = fs::read_dir(root.join("spec/08-catalog"))
        .expect("spec/08-catalog")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    notes.sort();
    assert!(notes.len() >= 13, "only {} notes in spec/08-catalog", notes.len());
    let unread: Vec<&String> = notes
        .iter()
        .filter(|note| !reader.contains(&format!("include_str!(\"../../../../spec/08-catalog/{note}\")")))
        .collect();
    assert!(
        unread.is_empty(),
        "crates/cards/tests/cross/radiant_stats.rs reads no {unread:?} of spec/08-catalog: add each to CATALOG_NOTE"
    );
}

// B33 (DR14, #2709): the dungeon run's, the Infinite Assault's and the puzzles' spec sections (§15, §16,
// #4584; §17, #8352) hold one row per `pub const` of the run's `config.rs`, and the spec's map links each.
// §17.8 (#8356), §17.10 (#8357) and §17.11 (#8358, #8359) table every `PUZZLE*`, `DAILY_PUZZLE*` and
// `RUSH_*` constant of the server's `config.rs` too, and §17.11 every `GHOST_*` of the shared logic's.
#[test]
fn dungeon_the_spec_section_tables_every_run_constant_and_the_map_links_it() {
    let root = repo();
    let config = fs::read_to_string(root.join("crates/run/src/config.rs")).expect("the run's config.rs");
    let server =
        fs::read_to_string(root.join("crates/server/src/config.rs")).expect("the server's config.rs");
    let shared =
        fs::read_to_string(root.join("crates/shared/src/config.rs")).expect("the shared logic's config.rs");
    let section = fs::read_to_string(root.join("spec/15-dungeon-run.md")).expect("spec/15-dungeon-run.md")
        + &fs::read_to_string(root.join("spec/16-infinite-assault.md")).expect("spec/16-infinite-assault.md")
        + &fs::read_to_string(root.join("spec/17-puzzles.md")).expect("spec/17-puzzles.md")
        + &fs::read_to_string(root.join("spec/18-battlegrounds.md")).expect("spec/18-battlegrounds.md");
    let map = fs::read_to_string(root.join("spec/README.md")).expect("spec/README.md");
    let run_constants = config_constants(&config);
    assert!(
        run_constants.len() > 40,
        "only {} constants found in crates/run/src/config.rs",
        run_constants.len()
    );
    let constants: BTreeSet<String> = run_constants
        .into_iter()
        .chain(config_constants(&server).into_iter().filter(|name| {
            ["PUZZLE", "DAILY_PUZZLE", "RUSH_"]
                .iter()
                .any(|start| name.starts_with(start))
        }))
        .chain(
            config_constants(&shared)
                .into_iter()
                .filter(|name| name.starts_with("GHOST_")),
        )
        .collect();
    let rows: BTreeSet<String> = spec_table_constants(&section).into_iter().collect();
    let missing: Vec<&String> = constants.difference(&rows).collect();
    let stale: Vec<&String> = rows.difference(&constants).collect();
    assert!(
        missing.is_empty() && stale.is_empty(),
        "spec/15-dungeon-run.md's, spec/16-infinite-assault.md's, spec/17-puzzles.md's and spec/18-battlegrounds.md's constants tables and crates/run/src/config.rs (with crates/server/src/config.rs's PUZZLE*, DAILY_PUZZLE* and RUSH_* constants, and crates/shared/src/config.rs's GHOST_*) disagree: rows to add {missing:?}, rows naming no constant {stale:?}"
    );
    for (id, note) in [
        ("§15", "15-dungeon-run.md"),
        ("§16", "16-infinite-assault.md"),
        ("§17", "17-puzzles.md"),
        ("§18", "18-battlegrounds.md"),
    ] {
        assert!(
            map.lines()
                .any(|line| line.starts_with(&format!("- [[{id}]]")) && line.contains(&format!("({note})"))),
            "spec/README.md does not map spec/{note}"
        );
    }
}

// Jlards constants (#10832): spec §19's constants table holds one row per `JLARDS_*` `pub const`
// of `crates/engine/src/config.rs`, and the spec's map links it. It stays a text read, so this
// crate still compiles no game crate (`scans_links_no_jackioh_crate`).
#[test]
fn jlards_the_spec_section_tables_every_jlards_constant() {
    let root = repo();
    let config =
        fs::read_to_string(root.join("crates/engine/src/config.rs")).expect("the engine's config.rs");
    let section = fs::read_to_string(root.join("spec/19-jlore-jlards.md")).expect("spec/19-jlore-jlards.md");
    let map = fs::read_to_string(root.join("spec/README.md")).expect("spec/README.md");
    let constants: BTreeSet<String> = config_constants(&config)
        .into_iter()
        .filter(|name| name.starts_with("JLARDS_"))
        .collect();
    assert!(
        constants.len() >= 29,
        "only {} JLARDS_* constants found in crates/engine/src/config.rs",
        constants.len()
    );
    let rows: BTreeSet<String> = spec_table_constants(&section).into_iter().collect();
    let missing: Vec<&String> = constants.difference(&rows).collect();
    let stale: Vec<&String> = rows.difference(&constants).collect();
    assert!(
        missing.is_empty() && stale.is_empty(),
        "spec/19-jlore-jlards.md's constants table and crates/engine/src/config.rs's JLARDS_* constants disagree: rows to add {missing:?}, rows naming no constant {stale:?}"
    );
    assert!(
        map.lines()
            .any(|line| line.starts_with("- [[§19]]") && line.contains("(19-jlore-jlards.md)")),
        "spec/README.md does not map spec/19-jlore-jlards.md"
    );
}

/// R8359003: whether the puzzles are open to players whose Terms do not say a Rush battle's opponent may be simulated.
/// `terms` is `terms.tsx`; only its "AI opponents" section counts.
fn rush_battles_undisclosed(server_config: &str, terms: &str) -> bool {
    let open = server_config.contains("pub const PUZZLES_OPEN: bool = true;");
    let disclosed = terms
        .split_once("id=\"terms-ai\"")
        .and_then(|(_, rest)| rest.split_once("</section>"))
        .is_some_and(|(section, _)| section.contains("Rush battle"));
    open && !disclosed
}

#[test]
fn r8359003_the_terms_name_rush_battles_before_puzzles_open() {
    let root = repo();
    let config =
        fs::read_to_string(root.join("crates/server/src/config.rs")).expect("the server's config.rs");
    let terms = fs::read_to_string(root.join("apps/web/src/routes/terms.tsx")).expect("terms.tsx");
    assert!(
        config.contains("pub const PUZZLES_OPEN: bool = "),
        "the scan reads PUZZLES_OPEN"
    );
    assert!(
        terms.contains("id=\"terms-ai\""),
        "the scan reads the Terms' AI section"
    );
    assert!(
        !rush_battles_undisclosed(&config, &terms),
        "PUZZLES_OPEN is on and apps/web/src/routes/terms.tsx's AI opponents section names no Rush battle: say that a rated Rush battle's opponent may be simulated, and move the Terms' version (R2614000, R8359003)"
    );

    let on = "pub const PUZZLES_OPEN: bool = true;\n";
    let silent = "<h2 id=\"terms-ai\">AI opponents</h2><p>Ranked.</p></section><p>Rush battle</p>";
    let told = "<h2 id=\"terms-ai\">AI opponents</h2><p>Ranked or a Rush battle.</p></section>";
    assert!(rush_battles_undisclosed(on, silent));
    assert!(!rush_battles_undisclosed(on, told));
    assert!(!rush_battles_undisclosed(
        "pub const PUZZLES_OPEN: bool = false;\n",
        silent
    ));
}

/// R9257005, R10375003: production's `switch` in `wrangler.jsonc`; from `"env"` on the file is staging's.
fn production_switch<'a>(wrangler: &'a str, switch: &str) -> Option<&'a str> {
    let (production, _) = wrangler.split_once("\n  \"env\": {")?;
    production
        .lines()
        .map(str::trim)
        .filter(|line| !line.starts_with("//"))
        .find_map(|line| line.strip_prefix(&format!("\"{switch}\": \"")))
        .and_then(|value| value.split_once('"'))
        .map(|(value, _)| value)
}

fn production_battlegrounds(wrangler: &str) -> Option<&str> {
    production_switch(wrangler, "BATTLEGROUNDS")
}

/// R9257005, R10375003: whether production's `switch` opens `mode` while the Terms' "AI opponents" section
/// does not name it.
fn mode_undisclosed(wrangler: &str, terms: &str, switch: &str, mode: &str) -> bool {
    let open = production_switch(wrangler, switch) != Some("off");
    let disclosed = terms
        .split_once("id=\"terms-ai\"")
        .and_then(|(_, rest)| rest.split_once("</section>"))
        .is_some_and(|(section, _)| section.contains(mode));
    open && !disclosed
}

fn battlegrounds_undisclosed(wrangler: &str, terms: &str) -> bool {
    mode_undisclosed(wrangler, terms, "BATTLEGROUNDS", "Battlegrounds")
}

#[test]
fn r9257005_the_terms_name_battlegrounds_before_it_opens() {
    let root = repo();
    let wrangler = fs::read_to_string(root.join("wrangler.jsonc")).expect("wrangler.jsonc");
    let terms = fs::read_to_string(root.join("apps/web/src/routes/terms.tsx")).expect("terms.tsx");
    assert!(
        matches!(production_battlegrounds(&wrangler), Some("on" | "off")),
        "the scan reads production's BATTLEGROUNDS"
    );
    assert!(
        terms.contains("id=\"terms-ai\""),
        "the scan reads the Terms' AI section"
    );
    assert!(
        !battlegrounds_undisclosed(&wrangler, &terms),
        "production's BATTLEGROUNDS is on in wrangler.jsonc and apps/web/src/routes/terms.tsx's AI opponents section does not name Battlegrounds: say that a seat in a ranked lobby may be an AI's, and move the Terms' version (docs/battlegrounds.md BG17, R9257005)"
    );

    let opened = wrangler.replacen("\"BATTLEGROUNDS\": \"off\"", "\"BATTLEGROUNDS\": \"on\"", 1);
    let silent = "<h2 id=\"terms-ai\">AI opponents</h2><p>Ranked.</p></section><p>Battlegrounds</p>";
    let told = "<h2 id=\"terms-ai\">AI opponents</h2><p>Ranked or Battlegrounds.</p></section>";
    assert_eq!(production_battlegrounds(&opened), Some("on"));
    assert!(battlegrounds_undisclosed(&opened, silent));
    assert!(!battlegrounds_undisclosed(&opened, told));

    // Staging's line opens nothing here; an unreadable file counts as open.
    let staging = "{\n  \"vars\": {\n    \"BATTLEGROUNDS\": \"off\"\n  },\n  \"env\": {\n    \"BATTLEGROUNDS\": \"on\"\n";
    assert!(!battlegrounds_undisclosed(staging, silent));
    assert!(battlegrounds_undisclosed("", silent));
}

#[test]
fn r10375003_the_terms_name_jlore_jlards_before_it_opens() {
    let root = repo();
    let wrangler = fs::read_to_string(root.join("wrangler.jsonc")).expect("wrangler.jsonc");
    let terms = fs::read_to_string(root.join("apps/web/src/routes/terms.tsx")).expect("terms.tsx");
    let undisclosed =
        |wrangler: &str, terms: &str| mode_undisclosed(wrangler, terms, "JLARDS", "Jlore Jlards");
    assert!(
        matches!(production_switch(&wrangler, "JLARDS"), Some("on" | "off")),
        "the scan reads production's JLARDS"
    );
    assert!(
        !undisclosed(&wrangler, &terms),
        "production's JLARDS is on in wrangler.jsonc and apps/web/src/routes/terms.tsx's AI opponents section does not name Jlore Jlards: say that an opponent in its ranked queue may be an AI, and move the Terms' version (docs/jlore-jlards.md JJ14, R10375003)"
    );

    let opened = wrangler.replacen("\"JLARDS\": \"off\"", "\"JLARDS\": \"on\"", 1);
    let silent = "<h2 id=\"terms-ai\">AI opponents</h2><p>Battlegrounds.</p></section><p>Jlore Jlards</p>";
    let told = "<h2 id=\"terms-ai\">AI opponents</h2><p>Ranked or Jlore Jlards.</p></section>";
    assert_eq!(production_switch(&opened, "JLARDS"), Some("on"));
    assert!(undisclosed(&opened, silent));
    assert!(!undisclosed(&opened, told));
}

/// R9265001: whether the mode's patch note stands in the wrong place: it waits in `held` while production is
/// closed and leaves it in the change that opens it.
fn battlegrounds_note_misplaced(wrangler: &str, held: bool) -> bool {
    let closed = production_battlegrounds(wrangler) == Some("off");
    closed != held
}

#[test]
fn r9265001_the_patch_note_waits_for_the_switch() {
    let root = repo();
    let wrangler = fs::read_to_string(root.join("wrangler.jsonc")).expect("wrangler.jsonc");
    let held = root.join("crates/cards/patches/held/battlegrounds.json").exists();
    assert!(
        !battlegrounds_note_misplaced(&wrangler, held),
        "the change that turns production's BATTLEGROUNDS on moves crates/cards/patches/held/battlegrounds.json to patches/pending/, and no other does (docs/battlegrounds.md BG17, R9265001)"
    );
    let on = "  \"vars\": {\n    \"BATTLEGROUNDS\": \"on\"\n  },\n  \"env\": {\n";
    let off = on.replace("\"on\"", "\"off\"");
    assert!(battlegrounds_note_misplaced(on, true) && !battlegrounds_note_misplaced(on, false));
    assert!(battlegrounds_note_misplaced(&off, false) && !battlegrounds_note_misplaced(&off, true));
}

#[test]
fn dungeon_the_table_scan_reads_each_rows_first_cell() {
    let section = "| Constant | What | Where |\n| --- | --- | --- |\n| `RUN_A` | One | [[§15.1]] |\n| `RUN_B` | Two, see `RUN_A` | [[§15.2]] |\nProse naming `RUN_C`.\n";
    assert_eq!(spec_table_constants(section), ["RUN_A", "RUN_B"]);
}

/// CLAUDE.md rule 4's list of statics, as (file from the repository's root, name): the only
/// `thread_local!` statics, `static mut`s and statics holding a `Cell`, `RefCell`, `UnsafeCell` or
/// `Atomic*` the pure crates may declare: the engine's two thread-locals, each set for one call and
/// put back after it (R767000, R2201001). Change rule 4 and this list in one pull request (#3063).
const RULE_4_STATICS: &[(&str, &str)] = &[
    ("crates/engine/src/catalog.rs", "FOLDING"),
    ("crates/engine/src/catalog.rs", "POOL_HOLD"),
];

const INTERIOR_TYPES: &[&str] = &["Cell", "RefCell", "UnsafeCell"];

/// The (1-based line, name) of each `static` in `code` that rule 4 lists: one inside a `thread_local!`,
/// a `static mut`, or one whose type names an INTERIOR_TYPES type or an `Atomic*`.
fn interior_statics(code: &str) -> Vec<(usize, String)> {
    let thread_locals: Vec<(usize, usize)> = code
        .match_indices("thread_local!")
        .map(|(at, _)| (at, at + item_end(&code[at..])))
        .collect();
    code.match_indices("static")
        .filter_map(|(at, _)| {
            if code[..at]
                .chars()
                .next_back()
                .is_some_and(|c| c == '\'' || is_identifier(c))
            {
                return None;
            }
            let rest = code[at + "static".len()..]
                .strip_prefix(char::is_whitespace)?
                .trim_start();
            let (is_mut, rest) = match rest.strip_prefix("mut ") {
                Some(after) => (true, after.trim_start()),
                None => (false, rest),
            };
            let name: String = rest.chars().take_while(|&c| is_identifier(c)).collect();
            let declared = rest[name.len()..].trim_start().strip_prefix(':')?;
            if name.is_empty() {
                return None;
            }
            let mut depth = 0_i32;
            let mut previous = ' ';
            let end = declared
                .char_indices()
                .find(|&(_, c)| {
                    let stop = match c {
                        '<' => {
                            depth += 1;
                            false
                        }
                        '>' if previous != '-' => {
                            depth -= 1;
                            false
                        }
                        '=' | ';' => depth <= 0,
                        _ => false,
                    };
                    previous = c;
                    stop
                })
                .map_or(declared.len(), |(end, _)| end);
            let interior = declared[..end].split(|c: char| !is_identifier(c)).any(|word| {
                INTERIOR_TYPES.contains(&word) || (word.starts_with("Atomic") && word.len() > "Atomic".len())
            });
            let in_thread_local = thread_locals.iter().any(|&(from, to)| from < at && at < to);
            (is_mut || in_thread_local || interior).then(|| (code[..at].matches('\n').count() + 1, name))
        })
        .collect()
}

/// What is wrong with the statics under `root`'s `crates/{engine,cards,ai,run,shared}/src`, against
/// `allowed`: each one it does not list, and each entry that names a static no longer declared.
fn static_problems(root: &Path, allowed: &[(&str, &str)]) -> Vec<String> {
    let mut found: Vec<(String, String)> = Vec::new();
    let mut problems = Vec::new();
    for crate_dir in ["engine", "cards", "ai", "run", "shared"] {
        let src = root.join("crates").join(crate_dir).join("src");
        let mut files = Vec::new();
        rust_sources(&src, &mut files);
        files.sort();
        for file in files {
            let stem = file.file_stem().and_then(|stem| stem.to_str()).unwrap_or("");
            if file
                .strip_prefix(&src)
                .is_ok_and(|inside| inside.starts_with("testkit"))
                || stem == "tests"
                || stem.ends_with("_tests")
            {
                continue;
            }
            let relative = file
                .strip_prefix(root)
                .unwrap_or(&file)
                .to_string_lossy()
                .replace('\\', "/");
            let text = fs::read_to_string(&file).unwrap_or_default();
            let code = without_test_items(&without_line_comments(&text));
            for (line, name) in interior_statics(&code) {
                if !allowed.contains(&(relative.as_str(), name.as_str())) {
                    problems.push(format!("{relative}:{line}: `{name}`"));
                }
                found.push((relative.clone(), name));
            }
        }
    }
    for (file, name) in allowed {
        if !found.iter().any(|(at, found)| at == file && found == name) {
            problems.push(format!(
                "RULE_4_STATICS lists `{name}` in {file}, which declares none"
            ));
        }
    }
    problems
}

fn static_failure(root: &Path, allowed: &[(&str, &str)]) -> Option<String> {
    let problems = static_problems(root, allowed);
    (!problems.is_empty()).then(|| {
        format!(
            "CLAUDE.md rule 4 allows the pure crates only the statics it names, and RULE_4_STATICS in crates/scans/tests/acceptance.rs mirrors them: a `thread_local!`, a `static mut` or a static holding a `Cell`, `RefCell`, `UnsafeCell` or `Atomic*` anywhere else can make a game depend on what ran before it (#3063). Change rule 4 and RULE_4_STATICS in one pull request, or take the static out: {problems:#?}"
        )
    })
}

#[test]
fn statics_the_pure_crates_hold_only_the_statics_rule_4_allows() {
    if let Some(message) = static_failure(&repo(), RULE_4_STATICS) {
        panic!("{message}");
    }
}

#[test]
fn statics_the_scan_finds_each_interior_static() {
    let text = [
        "thread_local! {",                                                                  // 1
        "    static A: Cell<u32> = const { Cell::new(0) };",                                // 2
        "    pub(crate) static B: Vm = Vm::new();",                                         // 3
        "}",                                                                                // 4
        "static mut C: u32 = 0;",                                                           // 5
        "static D: AtomicU32 = AtomicU32::new(0);",                                         // 6
        "pub static E: [AtomicBool; 2] = [AtomicBool::new(false), AtomicBool::new(true)];", // 7
        "static F: OnceLock<u32> = OnceLock::new();",                                       // 8
        "static G: LazyLock<Vec<u32>> = LazyLock::new(|| {",                                // 9
        "    let c = Cell::new(1);",                                                        // 10
        "    vec![c.get()]",                                                                // 11
        "});",                                                                              // 12
        "static H: [GridCell; 2] = [GridCell, GridCell];",                                  // 13
        "static I: LazyLock<Box<dyn Fn() -> u32 + Send + Sync>> = LazyLock::new(|| Box::new(|| 1));", // 14
        "fn f(x: &'static str) -> &'static mut u32 { todo!() }",                            // 15
        "let t = face.static_flags; let u = Static::new();",                                // 16
        "static J: &[AtomicU8] = &[];",                                                     // 17
        "std::thread_local!(static K: Cell<u32> = Cell::new(0));",                          // 18
    ]
    .join("\n");
    let found = interior_statics(&text);
    let names: Vec<&str> = found.iter().map(|(_, name)| name.as_str()).collect();
    assert_eq!(names, ["A", "B", "C", "D", "E", "J", "K"]);
    let lines: Vec<usize> = found.iter().map(|(line, _)| *line).collect();
    assert_eq!(lines, [2, 3, 5, 6, 7, 17, 18]);
}

#[test]
fn statics_the_scan_skips_test_items_and_keeps_the_lines() {
    let text = [
        "#[cfg(test)]",                                         // 1
        "use std::cell::Cell;",                                 // 2
        "thread_local! {",                                      // 3
        "    static KEPT: Cell<u32> = const { Cell::new(0) };", // 4
        "}",                                                    // 5
        "#[cfg(test)]",                                         // 6
        "mod tests {",                                          // 7
        "    static SKIPPED: AtomicU32 = AtomicU32::new(0);",   // 8
        "    fn f() -> [u8; 2] {",                              // 9
        "        [0; 2]",                                       // 10
        "    }",                                                // 11
        "}",                                                    // 12
        "static AFTER: AtomicU32 = AtomicU32::new(0);",         // 13
        "#[cfg(any(test, feature = \"testkit\"))]",             // 14
        "static GATED: AtomicU32 = AtomicU32::new(0);",         // 15
    ]
    .join("\n");
    assert_eq!(
        interior_statics(&without_test_items(&text)),
        [
            (4, "KEPT".to_string()),
            (13, "AFTER".to_string()),
            (15, "GATED".to_string())
        ]
    );
}

/// Each `CardType::` path (under any prefix) or `"Trap"`/`"Field Trap"`/`"Field Spell"` literal in `code`:
/// (start, end, kind).
fn trap_pair_items(code: &str) -> Vec<(usize, usize, String)> {
    let mut items: Vec<(usize, usize, String)> = code
        .match_indices("CardType::")
        .filter(|(at, _)| !code[..*at].chars().next_back().is_some_and(is_identifier))
        .map(|(at, found)| {
            let start = code[..at]
                .trim_end_matches(|c: char| is_identifier(c) || c == ':')
                .len();
            let variant: String = code[at + found.len()..]
                .chars()
                .take_while(|&c| is_identifier(c))
                .collect();
            let end = at + found.len() + variant.len();
            (start, end, variant)
        })
        .collect();
    for (literal, kind) in [
        ("\"Trap\"", "Trap"),
        ("\"Field Trap\"", "FieldTrap"),
        ("\"Field Spell\"", "FieldSpell"),
    ] {
        items.extend(
            code.match_indices(literal)
                .map(|(at, _)| (at, at + literal.len(), kind.to_string())),
        );
    }
    items.sort();
    items
}

fn collapsed(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The separator between two items of one run: `|`, `,`, `|| <operand> ==` or `&& <operand> !=`.
fn trap_pair_separator(between: &str) -> Option<String> {
    let between = collapsed(between);
    let chained = |join: &str, compare: &str| {
        between
            .strip_prefix(join)
            .and_then(|rest| rest.strip_suffix(compare))
            .is_some_and(|operand| !operand.is_empty())
    };
    (between == "|" || between == "," || chained("|| ", " ==") || chained("&& ", " !=")).then_some(between)
}

/// Whether the run's neighbors close it: no further item of its own separator before or after it.
fn trap_pair_closed(before: &str, separator: &str, after: &str) -> bool {
    let tail: String = before
        .chars()
        .rev()
        .take(200)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    let before = collapsed(&tail);
    let after = collapsed(&after.chars().take(200).collect::<String>());
    match separator {
        "|" => {
            !(before.ends_with('|') && !before.ends_with("||"))
                && !(after.starts_with('|') && !after.starts_with("||"))
        }
        "," => {
            !before.ends_with(',')
                && after
                    .strip_prefix(',')
                    .is_none_or(|rest| rest.trim_start().starts_with([']', ')', '}']))
        }
        _ => {
            let operand = &separator[3..];
            let start = before.len().saturating_sub(operand.len());
            before.ends_with(operand)
                && !before[..start]
                    .chars()
                    .next_back()
                    .is_some_and(|c| is_identifier(c) || c == '.' || c == ':')
                && !after.starts_with(separator)
        }
    }
}

/// The 1-based lines of `text` outside comments and `#[cfg(test)]` items that spell out exactly the two
/// kinds `TRAP_TYPES` lists, less each one a `// Not TRAP_TYPES: <reason>` waives on its line or above.
fn trap_pair_lines(text: &str) -> Vec<usize> {
    kind_set_lines(text, &["Trap", "FieldTrap"], "// Not TRAP_TYPES:")
}

/// `trap_pair_lines` for the three kinds `BACKROW_TYPES` lists, waived by `// Not BACKROW_TYPES: <reason>`.
fn backrow_triple_lines(text: &str) -> Vec<usize> {
    kind_set_lines(
        text,
        &["Trap", "FieldTrap", "FieldSpell"],
        "// Not BACKROW_TYPES:",
    )
}

fn kind_set_lines(text: &str, set: &[&str], waiver: &str) -> Vec<usize> {
    let code = without_test_items(&without_line_comments(text));
    let items = trap_pair_items(&code);
    let raw: Vec<&str> = text.lines().collect();
    let waived = |line: usize| {
        raw[line.saturating_sub(2)..line.min(raw.len())].iter().any(|at| {
            at.split_once(waiver)
                .is_some_and(|(_, reason)| !reason.trim().is_empty())
        })
    };
    let mut lines = Vec::new();
    let mut first = 0;
    while first + 1 < items.len() {
        let Some(separator) = trap_pair_separator(&code[items[first].1..items[first + 1].0]) else {
            first += 1;
            continue;
        };
        let mut last = first + 1;
        while last + 1 < items.len()
            && trap_pair_separator(&code[items[last].1..items[last + 1].0]).as_ref() == Some(&separator)
        {
            last += 1;
        }
        let kinds: BTreeSet<&str> = items[first..=last].iter().map(|item| item.2.as_str()).collect();
        if kinds == set.iter().copied().collect()
            && trap_pair_closed(&code[..items[first].0], &separator, &code[items[last].1..])
        {
            let line = code[..items[first].0].matches('\n').count() + 1;
            if !waived(line) {
                lines.push(line);
            }
        }
        first = last;
    }
    lines
}

/// The five pure crates, whose `src` the type-list scans read.
const PURE_CRATES: [&str; 5] = ["engine", "cards", "ai", "run", "shared"];

/// The `path:line` hits `scan` finds in the `src` of `crates`, `const_name`'s declaration in its home
/// (asserted there once) excepted.
fn pure_src_hits(crates: &[&str], home: &str, const_name: &str, scan: fn(&str) -> Vec<usize>) -> Vec<String> {
    let declaration = format!("pub const {const_name}");
    let root = repo();
    let mut read = 0;
    let mut hits = Vec::new();
    for crate_dir in crates {
        let mut files = Vec::new();
        rust_sources(&root.join("crates").join(crate_dir).join("src"), &mut files);
        files.sort();
        for file in files {
            let stem = file.file_stem().and_then(|stem| stem.to_str()).unwrap_or("");
            if stem == "tests" || stem.ends_with("_tests") {
                continue;
            }
            read += 1;
            let relative = file
                .strip_prefix(&root)
                .unwrap_or(&file)
                .to_string_lossy()
                .replace('\\', "/");
            let text = fs::read_to_string(&file).unwrap_or_default();
            let declared: Vec<usize> = text
                .lines()
                .enumerate()
                .filter(|(_, line)| line.starts_with(&declaration))
                .map(|(at, _)| at + 1)
                .collect();
            if relative == home {
                assert_eq!(declared.len(), 1, "{home} declares `{const_name}` once");
            }
            hits.extend(
                scan(&text)
                    .into_iter()
                    .filter(|line| relative != home || !declared.contains(line))
                    .map(|line| format!("{relative}:{line}")),
            );
        }
    }
    assert!(read > 1500, "only {read} files read under the pure crates' src");
    hits
}

#[test]
fn trap_types_no_pure_crate_spells_out_the_trap_pair() {
    const HOME: &str = "crates/engine/src/catalog.rs";
    let hits = pure_src_hits(&PURE_CRATES, HOME, "TRAP_TYPES", trap_pair_lines);
    assert!(
        hits.is_empty(),
        "a pure crate spells out the two trap kinds by hand (#7584): read `TRAP_TYPES` ({HOME}), or put `// Not TRAP_TYPES: <reason>` on the line or above it: {hits:#?}"
    );
}

#[test]
fn backrow_types_no_pure_crate_spells_out_the_backrow_triple() {
    const HOME: &str = "crates/engine/src/catalog.rs";
    let hits = pure_src_hits(&PURE_CRATES, HOME, "BACKROW_TYPES", backrow_triple_lines);
    assert!(
        hits.is_empty(),
        "a pure crate spells out the three backrow kinds by hand (#7854): read `BACKROW_TYPES` ({HOME}), or put `// Not BACKROW_TYPES: <reason>` on the line or above it: {hits:#?}"
    );
}

#[test]
fn trap_types_the_scan_finds_each_hand_written_pair_and_passes_supersets() {
    let text = [
        "matches!(t, CardType::Trap | CardType::FieldTrap)",
        "matches!(",
        "    t,",
        "    CardType::Trap",
        "        | CardType::FieldTrap",
        ")",
        "x.card_type_of(id) == Some(CardType::Trap | CardType::FieldTrap)",
        "matches!(t, CardType::FieldTrap | CardType::Trap)",
        "vec![CardType::Trap, CardType::FieldTrap]",
        "t == CardType::Trap || t == CardType::FieldTrap",
        "t != crate::wire::CardType::Trap && t != crate::wire::CardType::FieldTrap",
        r#"json!({ "type": ["Trap", "Field Trap"] })"#,
        "    Kind::A => CardType::Spell,",
        "    CardType::Trap | CardType::FieldTrap => 2,",
        "// Not TRAP_TYPES:",
        "matches!(t, CardType::Trap | CardType::FieldTrap)",
        "matches!(t, CardType::Spell | CardType::Trap | CardType::FieldTrap)",
        "[CardType::Unit, CardType::Spell, CardType::Trap, CardType::FieldTrap]",
        "const FOUR: &[CardType] = &[",
        "    CardType::Unit,",
        "    CardType::Spell,",
        "    CardType::Trap,",
        "    CardType::FieldTrap,",
        "];",
        r#"["Unit", "Field Spell", "Trap", "Field Trap"]"#,
        "x == CardType::FieldTrap || face_up != Some(true)",
        "// matches!(t, CardType::Trap | CardType::FieldTrap)",
        "// Not TRAP_TYPES: an exhaustive match fails to compile on a new kind",
        "    CardType::Trap | CardType::FieldTrap => 3,",
        "#[cfg(test)]",
        "mod tests {",
        "    const PAIR: [CardType; 2] = [CardType::Trap, CardType::FieldTrap];",
        "}",
    ]
    .join("\n");
    assert_eq!(trap_pair_lines(&text), [1, 4, 7, 8, 9, 10, 11, 12, 14, 16]);
}

#[test]
fn backrow_types_the_scan_finds_each_hand_written_triple_and_passes_supersets() {
    let text = [
        "    if matches!(",
        "        def.type_,",
        "        CardType::FieldSpell | CardType::Trap | CardType::FieldTrap",
        "    ) {",
        r#"    json!({ "type": ["Field Spell", "Trap", "Field Trap"] })"#,
        "vec![CardType::Trap, CardType::FieldTrap, CardType::FieldSpell]",
        "t == CardType::Trap || t == CardType::FieldTrap || t == CardType::FieldSpell",
        "matches!(t, CardType::Trap | CardType::FieldTrap)",
        "matches!(t, CardType::FieldSpell | CardType::FieldTrap)",
        "[CardType::Unit, CardType::FieldSpell, CardType::Trap, CardType::FieldTrap]",
        r#"["Unit", "Field Spell", "Trap", "Field Trap"]"#,
        "// matches!(t, CardType::FieldSpell | CardType::Trap | CardType::FieldTrap)",
        "// Not BACKROW_TYPES:",
        "matches!(t, CardType::FieldSpell | CardType::Trap | CardType::FieldTrap)",
        "// Not BACKROW_TYPES: an exhaustive match fails to compile on a new kind",
        "    CardType::FieldSpell | CardType::Trap | CardType::FieldTrap => 3,",
        "#[cfg(test)]",
        "mod tests {",
        "    const ALL: [CardType; 3] = [CardType::Trap, CardType::FieldTrap, CardType::FieldSpell];",
        "}",
    ]
    .join("\n");
    assert_eq!(backrow_triple_lines(&text), [3, 5, 6, 7, 14]);
}

/// The 1-based lines of `text` outside comments and `#[cfg(test)]` items that spell out the Units-plus-Backrow
/// pair, in either order, as a closed two-item list, less each one a `// Not BOTH_ROWS: <reason>` waives on
/// its line or above. A longer list, a lone `Row::Units` and a pair in a comment are no hit.
fn both_rows_pair_lines(text: &str) -> Vec<usize> {
    let code = without_test_items(&without_line_comments(text));
    let mut items: Vec<(usize, usize, &str)> = Vec::new();
    for variant in ["Units", "Backrow"] {
        let literal = format!("Row::{variant}");
        for (at, _) in code.match_indices(&literal) {
            let end = at + literal.len();
            let named_alone = !code[..at].chars().next_back().is_some_and(is_identifier)
                && !code[end..].chars().next().is_some_and(is_identifier);
            if named_alone {
                items.push((at, end, variant));
            }
        }
    }
    items.sort();
    // `,` alone, or `,` and the second item's path prefix (`crate::wire::`).
    let comma = |between: &str| {
        collapsed(between)
            .strip_prefix(',')
            .is_some_and(|rest| rest.trim().is_empty() || rest.trim().ends_with("::"))
    };
    let raw: Vec<&str> = text.lines().collect();
    let waived = |line: usize| {
        raw[line.saturating_sub(2)..line.min(raw.len())].iter().any(|at| {
            at.split_once("// Not BOTH_ROWS:")
                .is_some_and(|(_, reason)| !reason.trim().is_empty())
        })
    };
    let mut lines = Vec::new();
    let mut first = 0;
    while first + 1 < items.len() {
        if !comma(&code[items[first].1..items[first + 1].0]) {
            first += 1;
            continue;
        }
        let mut last = first + 1;
        while last + 1 < items.len() && comma(&code[items[last].1..items[last + 1].0]) {
            last += 1;
        }
        if last == first + 1
            && items[first].2 != items[last].2
            && trap_pair_closed(&code[..items[first].0], ",", &code[items[last].1..])
        {
            let line = code[..items[first].0].matches('\n').count() + 1;
            if !waived(line) {
                lines.push(line);
            }
        }
        first = last;
    }
    lines
}

#[test]
fn both_rows_no_rules_crate_spells_out_the_row_pair() {
    const HOME: &str = "crates/engine/src/zones.rs";
    // The AI's one occurrence (`crates/ai/src/simulate.rs`) belongs to the AI survey, not this scan.
    let hits = pure_src_hits(
        &["engine", "cards", "run"],
        HOME,
        "BOTH_ROWS",
        both_rows_pair_lines,
    );
    assert!(
        hits.is_empty(),
        "a rules crate spells out the Units-plus-Backrow pair by hand (#7970): read `BOTH_ROWS` ({HOME}), or put `// Not BOTH_ROWS: <reason>` on the line or above it: {hits:#?}"
    );
}

#[test]
fn both_rows_the_scan_finds_each_hand_written_pair_and_passes_supersets() {
    let text = [
        "for row in [Row::Units, Row::Backrow] {",
        "for row in [Row::Backrow, Row::Units] {",
        "let rows = [",
        "    Row::Units,",
        "    Row::Backrow,",
        "];",
        "let rows = vec![Row::Units, Row::Backrow];",
        "let rows = [crate::wire::Row::Units, jackioh_engine::Row::Backrow];",
        "let rows = [Row::Units, Row::Backrow,];",
        "// Not BOTH_ROWS: the backrow is tried first",
        "let rows = [Row::Backrow, Row::Units];",
        "// Not BOTH_ROWS:",
        "let rows = [Row::Backrow, Row::Units];",
        "let rows = [Row::Units, Row::Backrow]; // Not BOTH_ROWS: spelled for a reason",
        "let rows = [Row::Units, Row::Backrow, Row::Units];",
        "let rows = [Row::Backrow, Row::Units, Row::Backrow];",
        "let rows = [Row::Units, Row::Units];",
        "let at = Slot { row: Row::Units, lane: 1 };",
        "let at = (Row::Units, 2, Row::Backrow);",
        "let at = [MyRow::Units, MyRow::Backrow];",
        "// for row in [Row::Units, Row::Backrow] {",
        "#[cfg(test)]",
        "mod tests {",
        "    const ROWS: [Row; 2] = [Row::Units, Row::Backrow];",
        "}",
    ]
    .join("\n");
    assert_eq!(both_rows_pair_lines(&text), [1, 2, 4, 7, 8, 9, 13]);
}

#[test]
fn statics_the_check_refuses_an_unlisted_static_in_each_pure_crate() {
    let scratch = Scratch(std::env::temp_dir().join(format!(
        "jackioh-statics-{}-{}",
        std::process::id(),
        SCRATCH.fetch_add(1, Ordering::Relaxed)
    )));
    let root = scratch.0.as_path();
    let _ = fs::remove_dir_all(root);
    let write = |path: &str, text: &str| {
        let path = root.join(path);
        fs::create_dir_all(path.parent().expect("a parent")).expect("its directory");
        fs::write(path, text).expect("the file");
    };
    let local = "thread_local! {\n    static PLANTED: Cell<u32> = const { Cell::new(0) };\n}\n";
    let mut expected = Vec::new();
    for crate_dir in ["engine", "cards", "ai", "run", "shared"] {
        let src = format!("crates/{crate_dir}/src");
        write(
            &format!("{src}/counter.rs"),
            "static COUNTER: AtomicU32 = AtomicU32::new(0);\n",
        );
        write(&format!("{src}/mutable.rs"), "static mut PLANTED: u32 = 0;\n");
        write(&format!("{src}/planted.rs"), local);
        write(
            &format!("{src}/once.rs"),
            "static ONCE: OnceLock<u32> = OnceLock::new();\n",
        );
        write(
            &format!("{src}/held.rs"),
            &format!("fn held() {{}}\n\n#[cfg(test)]\nmod tests {{\n{local}}}\n"),
        );
        write(&format!("{src}/testkit/seam.rs"), local);
        write(&format!("{src}/walk_tests.rs"), local);
        expected.extend([
            format!("{src}/counter.rs:1: `COUNTER`"),
            format!("{src}/mutable.rs:1: `PLANTED`"),
            format!("{src}/planted.rs:2: `PLANTED`"),
        ]);
    }
    assert_eq!(static_problems(root, &[]), expected);
    let message = static_failure(root, &[]).expect("the planted statics fail the check");
    assert!(
        message.contains("CLAUDE.md rule 4") && message.contains("RULE_4_STATICS"),
        "{message}"
    );
    let listed = [
        ("crates/engine/src/planted.rs", "PLANTED"),
        ("crates/engine/src/gone.rs", "GONE"),
    ];
    let mut with_list = expected.clone();
    with_list.remove(2);
    with_list
        .push("RULE_4_STATICS lists `GONE` in crates/engine/src/gone.rs, which declares none".to_string());
    let problems = static_problems(root, &listed);
    drop(scratch);
    assert_eq!(problems, with_list);
}

/// R9991000: the functions of the engine and the cards that read a `GameState` and answer a fraction, as
/// (file, name): the judge, the scorer's reading of a card by the judge, and the crit chance, which is a rule.
/// Any other is a second opinion of a board: ask `subsystems::judge`, so the AI's next improvement reaches it.
const STATE_NUMBERS: &[(&str, &str)] = &[
    ("crates/engine/src/crit.rs", "crit_chance"),
    ("crates/engine/src/crit.rs", "crit_chance_in"),
    ("crates/engine/src/subsystems/judge.rs", "value"),
    ("crates/engine/src/subsystems/scorer.rs", "read_def"),
];

/// R9991000: the functions of the engine and the cards that read a `GameState` and answer an action to take, as
/// (file, name): the judge's, the autopilot that asks it, the random and the puzzles' policies, and prompts with
/// one way out. Any other is a second search: ask `subsystems::judge`'s `next_action`.
const STATE_CHOOSERS: &[(&str, &str)] = &[
    ("crates/engine/src/prompts.rs", "stop_answer"),
    ("crates/engine/src/subsystems/ai_policy.rs", "choose_action"),
    ("crates/engine/src/subsystems/ai_policy.rs", "choose_action_with"),
    ("crates/engine/src/subsystems/autopilot.rs", "best_of"),
    ("crates/engine/src/subsystems/autopilot.rs", "choose"),
    ("crates/engine/src/subsystems/judge.rs", "next_action"),
    ("crates/engine/src/subsystems/night_market.rs", "leave_answer"),
    ("crates/engine/src/subsystems/puzzle_policy.rs", "choose"),
    ("crates/engine/src/subsystems/puzzle_policy.rs", "choose_v1"),
    ("crates/engine/src/testkit/invariants.rs", "prompt_blocked_action"),
];

/// Names a hand-written score of a board or a card went by (R9991000).
const SECOND_SCORER_NAMES: &[&str] = &[
    concat!("SCORER", "_WEIGHTS"),
    concat!("SCORER", "_LOW_HEALTH"),
    concat!("struct Scorer", "Weights"),
    concat!("struct Scored", "Parts"),
];

/// Each function in `code` whose arguments name a `State` and whose answer `answers` passes, given its words.
fn state_readers(code: &str, answers: impl Fn(&[&str]) -> bool) -> Vec<String> {
    code.match_indices("fn ")
        .filter(|(at, _)| !code[..*at].chars().next_back().is_some_and(is_identifier))
        .filter_map(|(at, _)| {
            let signature = code[at + 3..].split(['{', ';']).next()?;
            let (taken, answer) = signature.rsplit_once("->")?;
            let words: Vec<&str> = answer.split(|c| !is_identifier(c)).collect();
            (taken.contains("State") && answers(&words))
                .then(|| taken.chars().take_while(|c| is_identifier(*c)).collect())
        })
        .collect()
}

/// Those that answer an `f64` or `f32`.
fn state_numbers(code: &str) -> Vec<String> {
    state_readers(code, |words| words.contains(&"f64") || words.contains(&"f32"))
}

/// Those that answer one action, or none: a list is no choice.
fn state_choosers(code: &str) -> Vec<String> {
    state_readers(code, |words| {
        words.contains(&"ActionBody") && !words.contains(&"Vec")
    })
}

#[test]
fn r9991000_only_the_judge_says_what_a_position_is_worth() {
    let root = repo();
    let mut files = Vec::new();
    for dir in ["crates/engine/src", "crates/cards/src"] {
        rust_sources(&root.join(dir), &mut files);
    }
    assert!(files.len() > 900, "the scan read only {} files", files.len());
    let mut found = Vec::new();
    let mut choosers = Vec::new();
    let mut named = Vec::new();
    for file in &files {
        let code = without_line_comments(&fs::read_to_string(file).expect("a source file"));
        let path = file
            .strip_prefix(&root)
            .expect("under the root")
            .display()
            .to_string();
        found.extend(state_numbers(&code).into_iter().map(|name| (path.clone(), name)));
        choosers.extend(state_choosers(&code).into_iter().map(|name| (path.clone(), name)));
        named.extend(
            SECOND_SCORER_NAMES
                .iter()
                .filter(|name| code.contains(**name))
                .map(|name| format!("{path} names `{name}`")),
        );
    }
    found.sort();
    choosers.sort();
    let listed = |rows: &[(&str, &str)]| -> Vec<(String, String)> {
        rows.iter()
            .map(|(file, name)| (file.to_string(), name.to_string()))
            .collect()
    };
    assert_eq!(
        choosers,
        listed(STATE_CHOOSERS),
        "a second search: ask `subsystems::judge` what a player would do next (R9991000)"
    );
    assert_eq!(
        found,
        listed(STATE_NUMBERS),
        "a second scorer: ask `subsystems::judge` what a position is worth (R9991000)"
    );
    assert_eq!(named, Vec::<String>::new(), "a retired scorer is back (R9991000)");

    let planted = "pub fn board_worth(state: &GameState, seat: PlayerId) -> f64 { 1.0 }\n\
                   fn odds(n: i32) -> f64 { 0.5 }\nfn count(state: &GameState) -> i32 { 1 }";
    assert_eq!(state_numbers(planted), ["board_worth"]);
    let planted = "fn best_line(state: &GameState, depth: i32) -> Option<ActionBody> { None }\n\
                   fn moves(state: &GameState) -> Vec<ActionBody> { vec![] }";
    assert_eq!(state_choosers(planted), ["best_line"]);
}

/// A retired thing its ruling's proving test holds gone: files that must not exist, words a file must not
/// hold, words no source under a directory names (past a floor of files proving the scan found it), and
/// words a file must keep.
struct Gone {
    /// The ruling's proving test.
    test: &'static str,
    /// What is back if the row fails, with its ruling.
    what: &'static str,
    absent: &'static [&'static str],
    not_in: &'static [(&'static str, &'static [&'static str])],
    unnamed: &'static [(&'static str, usize, &'static [&'static str])],
    kept: &'static [(&'static str, &'static str)],
}

/// A row's fields left empty.
const NOTHING: Gone = Gone {
    test: "",
    what: "",
    absent: &[],
    not_in: &[],
    unnamed: &[],
    kept: &[],
};

/// What only the retired network and prior used (R4159000).
const RETIRED_NETWORK_NAMES: &[&str] = &[
    "weights.json",
    "OUT_DIR",
    "FEATURES_READ_SINCE",
    "MoveOrder",
    "EvalKind",
    "learned_parity",
];

/// The unban lane's deck shaping and its refit's names (R4702001).
const DEALT_SHAPING_NAMES: &[&str] = &[
    concat!("DEALT", "_Q"),
    concat!("shaped", "_weight"),
    concat!("UNBANNED", "_PREFER"),
    concat!("DEAL_SHAPE", "_"),
    concat!("pub shape", ": bool"),
    concat!("Fit", "Dealt"),
    concat!("fit", "-dealt"),
    concat!("dealt", "_fit"),
];

/// What `row` finds back in the tree under `root`, one line each.
fn gone_problems(root: &Path, row: &Gone) -> Vec<String> {
    let read =
        |rel: &str| fs::read_to_string(root.join(rel)).unwrap_or_else(|error| panic!("{rel}: {error}"));
    let mut problems: Vec<String> = Vec::new();
    for rel in row.absent {
        if root.join(rel).exists() {
            problems.push(format!("{rel} is back"));
        }
    }
    for (rel, words) in row.not_in {
        let text = read(rel);
        problems.extend(
            words
                .iter()
                .filter(|w| text.contains(*w))
                .map(|w| format!("{rel}: `{w}`")),
        );
    }
    for (dir, floor, words) in row.unnamed {
        let mut files = Vec::new();
        sources(&root.join(dir), &mut files);
        assert!(
            files.len() > *floor,
            "{dir}: only {} source files found",
            files.len()
        );
        for file in &files {
            let text = fs::read_to_string(file).unwrap_or_default();
            let shown = file.strip_prefix(root).unwrap_or(file).display().to_string();
            problems.extend(
                words
                    .iter()
                    .filter(|w| text.contains(*w))
                    .map(|w| format!("{shown}: `{w}`")),
            );
        }
    }
    for (rel, word) in row.kept {
        if !read(rel).contains(word) {
            problems.push(format!("{rel} lost `{word}`, which stays"));
        }
    }
    problems
}

/// Every retired thing an "is gone" ruling holds gone, keyed by its proving test (one wrapper each below).
const GONE: &[Gone] = &[
    // R4702000: a training lane's promotion gate, `promote`, and CI's replay of it.
    Gone {
        test: "r4702000_r732001_r1012000_r1679000_the_tools_have_no_promotion_gate",
        what: "a training lane's promotion gate (R4702000)",
        absent: &["crates/tools/src/promote.rs"],
        not_in: &[
            ("crates/tools/src/main.rs", &["mod promote", "Promote("]),
            (".github/workflows/ci.yml", &["training-gate", "jackioh promote"]),
        ],
        ..NOTHING
    },
    // R4702000: no `positions` or `stats from-selfplay`. `selfplay` stays: `classify` plays it (R1365000).
    Gone {
        test: "r4702000_r1006003_r1006004_r1006006_r1171000_r3112002_r4070000_no_positions_command",
        what: "the `positions` command (R4702000)",
        absent: &[
            "crates/tools/src/positions.rs",
            "crates/tools/src/selfplay_records.rs",
        ],
        not_in: &[(
            "crates/tools/src/main.rs",
            &["mod positions", "Positions(", "mod selfplay_records"],
        )],
        kept: &[("crates/tools/src/main.rs", "mod selfplay;")],
        ..NOTHING
    },
    // R4702000: no feature extraction: the learned evaluation it fed is retired (R4159000).
    Gone {
        test: "r4702000_r1006000_r1012004_r3112000_the_ai_extracts_no_features",
        what: "the AI's feature extraction (R4702000)",
        absent: &["crates/ai/src/features.rs"],
        not_in: &[("crates/ai/src/lib.rs", &["mod features"])],
        ..NOTHING
    },
    // R4702001: the unban lane's deck shaping and `stats fit-dealt`, which fitted its table.
    Gone {
        test: "r4702001_the_unban_lanes_deck_shaping_and_its_refit_are_gone",
        what: "the unban lane's deck shaping (R4702001)",
        absent: &[concat!("crates/tools/src/dealt", "_fit.rs")],
        unnamed: &[
            ("crates/ai/src", 15, DEALT_SHAPING_NAMES),
            ("crates/tools/src", 30, DEALT_SHAPING_NAMES),
        ],
        ..NOTHING
    },
    // R4702003: the evaluation's two weight-0 terms and the read only they used.
    Gone {
        test: "r4702003_the_evaluations_zero_weight_terms_are_gone",
        what: "a zero-weight term of the evaluation (R4702003)",
        unnamed: &[(
            "crates/ai/src",
            15,
            &[
                concat!("enemy_face_down", "_per_cost"),
                concat!("fatigue", "_draw:"),
                concat!("fn shown", "_cost("),
            ],
        )],
        ..NOTHING
    },
    // R4608000: the lone-win rule ships with no switch.
    Gone {
        test: "r4608000_the_lone_win_switch_is_gone",
        what: "the lone-win switch (R4608000)",
        unnamed: &[(
            "crates/ai/src",
            15,
            &[concat!("confirm", "_lone_win"), concat!("confirm", ": bool")],
        )],
        ..NOTHING
    },
    // R4515000: the reply's spread order of visible tries ships with no switch.
    Gone {
        test: "r4515000_the_spread_switch_is_gone",
        what: "the spread switch (R4515000)",
        unnamed: &[(
            "crates/ai/src",
            15,
            &[concat!("spread", "_activations"), concat!("spread", ": bool")],
        )],
        ..NOTHING
    },
    // R5027000: the reply's open lethal ships on with no switch.
    Gone {
        test: "r5027000_the_open_lethal_switch_is_gone",
        what: "the open-lethal switch (R5027000)",
        unnamed: &[(
            "crates/ai/src",
            15,
            &[concat!("open", "_lethal"), concat!("simulate_reply", "_with")],
        )],
        ..NOTHING
    },
    // R4159000: `crates/ai` has no build script, `learned` or `policy` module or weights file, and no source
    // of the AI or WASM crates names what only they used.
    Gone {
        test: "r4159000_r1010000_r1010001_r1011000_r1171001_r3112001_the_ai_compiles_no_network_and_no_prior",
        what: "the retired network (R4159000)",
        absent: &[
            "crates/ai/build.rs",
            "crates/ai/src/learned.rs",
            "crates/ai/src/learned",
            "crates/ai/src/policy.rs",
            "crates/ai/src/policy",
        ],
        not_in: &[
            ("crates/ai/Cargo.toml", &["[build-dependencies]", "build ="]),
            ("crates/ai/src/lib.rs", &["mod learned", "mod policy"]),
        ],
        unnamed: &[
            ("crates/ai/src", 15, RETIRED_NETWORK_NAMES),
            ("crates/wasm/src", 0, RETIRED_NETWORK_NAMES),
            ("crates/wasm/core/src", 0, RETIRED_NETWORK_NAMES),
        ],
        ..NOTHING
    },
    // R4702002, R1085: the engine's verbs, reads and tables nothing reached, Keenus's old verb among them.
    Gone {
        test: "r4702002_r1085_the_engines_unreached_verbs_reads_and_tables_are_gone",
        what: "an item nothing reaches in the engine (R4702002)",
        unnamed: &[(
            "crates/engine/src",
            100,
            &[
                "fn convert_healing(",
                "fn lock_own_zone(",
                "fn grant_keywords_random_unit(",
                "fn swap_health(",
                "fn swap_board(",
                "fn steal_all(",
                "fn shuffle_copies_of_self(",
                "fn consume_modifier(",
                "fn drop_delayed(",
                "fn peek_work(",
                "fn is_owed(",
                "fn unpark_work(",
                "fn enchantments_of_kind(",
                "fn trigger_holders_for_event(",
                "fn grade_name_of(",
                "fn chaos_effect_by_name(",
                "fn card_drills_of(",
                "fn hand_leftmost(",
                "fn hand_rightmost(",
                "fn hand_neighbor(",
                "fn is_rightmost_in_hand(",
                "fn clone_state(",
                "fn ky_test_script(",
                "fn papaya_begin(",
                "fn papaya_answered(",
                "fn into_owned(",
                concat!("const ", "PORTRAITS:"),
                concat!("struct ", "PortraitEntry"),
                concat!("type ", "VoiceEmoteId"),
                concat!("const ", "PARAM_PLACEHOLDER"),
            ],
        )],
        ..NOTHING
    },
];

/// The ruling's proving test: its row of `GONE` finds nothing back.
fn stays_gone(test: &str) {
    let row = GONE
        .iter()
        .find(|row| row.test == test)
        .unwrap_or_else(|| panic!("no GONE row {test}"));
    let problems = gone_problems(&repo(), row);
    assert!(problems.is_empty(), "{} is back: {problems:?}", row.what);
}

#[test]
fn r4702000_r732001_r1012000_r1679000_the_tools_have_no_promotion_gate() {
    stays_gone("r4702000_r732001_r1012000_r1679000_the_tools_have_no_promotion_gate");
}

#[test]
fn r4702000_r1006003_r1006004_r1006006_r1171000_r3112002_r4070000_no_positions_command() {
    stays_gone("r4702000_r1006003_r1006004_r1006006_r1171000_r3112002_r4070000_no_positions_command");
}

#[test]
fn r4702000_r1006000_r1012004_r3112000_the_ai_extracts_no_features() {
    stays_gone("r4702000_r1006000_r1012004_r3112000_the_ai_extracts_no_features");
}

#[test]
fn r4702001_the_unban_lanes_deck_shaping_and_its_refit_are_gone() {
    stays_gone("r4702001_the_unban_lanes_deck_shaping_and_its_refit_are_gone");
}

#[test]
fn r4702003_the_evaluations_zero_weight_terms_are_gone() {
    stays_gone("r4702003_the_evaluations_zero_weight_terms_are_gone");
}

#[test]
fn r4608000_the_lone_win_switch_is_gone() {
    stays_gone("r4608000_the_lone_win_switch_is_gone");
}

#[test]
fn r4515000_the_spread_switch_is_gone() {
    stays_gone("r4515000_the_spread_switch_is_gone");
}

#[test]
fn r5027000_the_open_lethal_switch_is_gone() {
    stays_gone("r5027000_the_open_lethal_switch_is_gone");
}

#[test]
fn r4159000_r1010000_r1010001_r1011000_r1171001_r3112001_the_ai_compiles_no_network_and_no_prior() {
    stays_gone(
        "r4159000_r1010000_r1010001_r1011000_r1171001_r3112001_the_ai_compiles_no_network_and_no_prior",
    );
}

#[test]
fn r4702002_r1085_the_engines_unreached_verbs_reads_and_tables_are_gone() {
    stays_gone("r4702002_r1085_the_engines_unreached_verbs_reads_and_tables_are_gone");
}

/// Every `GONE` row has its wrapper above and finds a planted copy of what it holds gone: a row whose scan
/// broke would pass empty.
#[test]
fn every_gone_row_has_its_test_and_finds_what_is_back() {
    let this = fs::read_to_string(repo().join("crates/scans/tests/acceptance.rs")).expect("acceptance.rs");
    let scratch = Scratch(std::env::temp_dir().join(format!(
        "jackioh-gone-{}-{}",
        std::process::id(),
        SCRATCH.fetch_add(1, Ordering::Relaxed)
    )));
    let root = scratch.0.clone();
    let plant = |rel: &str, text: &str| {
        let path = root.join(rel);
        fs::create_dir_all(path.parent().expect("a parent")).expect("a dir");
        let old = fs::read_to_string(&path).unwrap_or_default();
        fs::write(&path, old + text + "\n").expect("planted");
    };
    let squeezed = this.split_whitespace().collect::<String>().replace(",)", ")");
    for row in GONE {
        let test = row.test;
        let wrapper = format!("#[test]fn{test}(){{stays_gone(\"{test}\");}}");
        assert!(
            squeezed.contains(&wrapper),
            "GONE row {test} has no test of its own"
        );
        let _ = fs::remove_dir_all(&root);
        for rel in row.absent {
            plant(rel, "");
        }
        for (rel, words) in row.not_in {
            plant(rel, words[0]);
        }
        for (dir, floor, words) in row.unnamed {
            for i in 0..=*floor {
                plant(&format!("{dir}/filler{i}.rs"), "");
            }
            plant(&format!("{dir}/planted.rs"), words[0]);
        }
        for (rel, _) in row.kept {
            plant(rel, "");
        }
        let problems = gone_problems(&root, row);
        let planted = row.absent.len() + row.not_in.len() + row.unnamed.len() + row.kept.len();
        assert_eq!(problems.len(), planted, "{test}: {problems:?}");
    }
}

fn dev_dependencies_missing_ts(manifest: &str) -> Vec<&'static str> {
    let mut in_dev = false;
    let mut entries: Vec<&str> = Vec::new();
    for raw in manifest.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.starts_with('[') {
            in_dev = line == "[dev-dependencies]";
        } else if in_dev && !line.is_empty() {
            entries.push(line);
        }
    }
    ["jackioh-run", "jackioh-shared"]
        .into_iter()
        .filter(|name| {
            !entries.iter().any(|entry| {
                entry
                    .strip_prefix(name)
                    .and_then(|rest| rest.trim_start().strip_prefix('='))
                    .is_some_and(|rest| rest.contains("features") && rest.contains("\"ts\""))
            })
        })
        .collect()
}

#[test]
fn ts_the_generated_types_are_written_by_the_ci_test_build() {
    let path = repo().join("crates/wasm/core/Cargo.toml");
    let manifest = fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    let missing = dev_dependencies_missing_ts(&manifest);
    assert!(
        missing.is_empty(),
        "crates/wasm/core/Cargo.toml's [dev-dependencies] no longer turn on `ts` for {missing:?}: CI no longer \
         holds `Run*.ts` and the shared types to the Rust (#4426); restore the `features = [\"ts\"]` lines"
    );
}

fn dev_dependency_missing_duos(manifest: &str) -> bool {
    let mut in_dev = false;
    for raw in manifest.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.starts_with('[') {
            in_dev = line == "[dev-dependencies]";
        } else if in_dev
            && !line.is_empty()
            && line
                .strip_prefix("jackioh-wasm-core")
                .and_then(|rest| rest.trim_start().strip_prefix('='))
                .is_some_and(|rest| rest.contains("features") && rest.contains("\"duos\""))
        {
            return false;
        }
    }
    true
}

/// #4542: crates/wasm's dev-dependency turns on `jackioh-wasm-core`'s `duos`.
#[test]
fn duos_the_wasm_test_build_compiles_the_duos_bodies() {
    let path = repo().join("crates/wasm/Cargo.toml");
    let manifest = fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    assert!(
        !dev_dependency_missing_duos(&manifest),
        "crates/wasm/Cargo.toml's [dev-dependencies] no longer turn on `duos` for \
         jackioh-wasm-core: no test build compiles the real Duos bodies (#4542); restore the \
         `features = [\"duos\"]` line"
    );
}

#[test]
fn duos_the_dev_dependency_scan_finds_a_dropped_feature() {
    let ok = "[dependencies]\njackioh-wasm-core = { path = \"../core\" }\n\n[dev-dependencies]\n\
              # a comment\njackioh-wasm-core = { path = \"../core\", features = [\"duos\"] }\n";
    assert!(!dev_dependency_missing_duos(ok));
    let no_features = "[dev-dependencies]\njackioh-wasm-core = { path = \"../core\" }\n";
    assert!(dev_dependency_missing_duos(no_features));
    let other_feature =
        "[dev-dependencies]\njackioh-wasm-core = { path = \"../core\", features = [\"serde\"] }\n";
    assert!(dev_dependency_missing_duos(other_feature));
    let commented =
        "[dev-dependencies]\n# jackioh-wasm-core = { path = \"../core\", features = [\"duos\"] }\n";
    assert!(dev_dependency_missing_duos(commented));
    let linked = "[dependencies]\njackioh-wasm-core = { path = \"../core\", features = [\"duos\"] }\n\n[dev-dependencies]\n";
    assert!(dev_dependency_missing_duos(linked));
    assert!(dev_dependency_missing_duos("[package]\nname = \"x\"\n"));
}

#[test]
fn ts_the_dev_dependency_scan_finds_a_dropped_feature() {
    let ok = "[dependencies]\njackioh-run = { workspace = true }\n\n[dev-dependencies]\n\
              # a comment\njackioh-run = { workspace = true, features = [\"ts\"] }\n\
              jackioh-shared = { workspace = true, features = [\"ts\"] }\n";
    assert!(dev_dependencies_missing_ts(ok).is_empty());
    let no_features = "[dev-dependencies]\njackioh-run = { workspace = true, features = [\"ts\"] }\n\
                       jackioh-shared = { workspace = true }\n";
    assert_eq!(dev_dependencies_missing_ts(no_features), ["jackioh-shared"]);
    let other_feature = "[dev-dependencies]\njackioh-run = { workspace = true, features = [\"serde\"] }\n\
                         jackioh-shared = { workspace = true, features = [\"ts\"] }\n";
    assert_eq!(dev_dependencies_missing_ts(other_feature), ["jackioh-run"]);
    let linked = "[dependencies]\njackioh-run = { workspace = true, features = [\"ts\"] }\n\
                  jackioh-shared = { workspace = true, features = [\"ts\"] }\n\n[dev-dependencies]\n";
    assert_eq!(
        dev_dependencies_missing_ts(linked),
        ["jackioh-run", "jackioh-shared"]
    );
    let commented = "[dev-dependencies]\n# jackioh-run = { workspace = true, features = [\"ts\"] }\n\
                     jackioh-shared = { workspace = true, features = [\"ts\"] }\n";
    assert_eq!(dev_dependencies_missing_ts(commented), ["jackioh-run"]);
    assert_eq!(
        dev_dependencies_missing_ts("[package]\nname = \"x\"\n"),
        ["jackioh-run", "jackioh-shared"]
    );
}

const PASSWORD_SCAN_ROOT: &str = "crates/server/src";
const PASSWORD_MACROS: &[&str] = &[
    "info!",
    "warn!",
    "error!",
    "debug!",
    "trace!",
    "event!",
    "format!",
    "panic!",
    "println!",
    "eprintln!",
    "print!",
    "eprint!",
    "write!",
    "writeln!",
    "unreachable!",
    "assert!",
    "assert_eq!",
    "anyhow!",
    "bail!",
];
const PASSWORD_CALLS: &[&str] = &[".expect(", ".bind("];
const PASSWORD: &str = "password";

/// The text inside the bracket at byte `open` up to its match, string and char literals skipped.
fn call_args(code: &str, open: usize) -> &str {
    let bytes = code.as_bytes();
    let (mut depth, mut i, mut in_string) = (0usize, open, false);
    while i < bytes.len() {
        match (in_string, bytes[i]) {
            (true, b'\\') => i += 1,
            (true, b'"') | (false, b'"') => in_string = !in_string,
            (false, b'\'') if bytes.get(i + 2) == Some(&b'\'') => i += 2,
            (false, b'\'') if bytes.get(i + 1) == Some(&b'\\') => i += 3,
            (false, b'(' | b'[' | b'{') => depth += 1,
            (false, b')' | b']' | b'}') => {
                depth -= 1;
                if depth == 0 {
                    return &code[open + 1..i];
                }
            }
            _ => {}
        }
        i += 1;
    }
    &code[(open + 1).min(code.len())..]
}

/// Whether `args` names `password` as code or as an inline `{password…}` format argument.
fn names_password(args: &str) -> bool {
    let chars: Vec<char> = args.chars().collect();
    let (mut i, mut in_string) = (0, false);
    while i < chars.len() {
        let c = chars[i];
        if in_string && c == '\\' {
            i += 2;
            continue;
        }
        if c == '"' {
            in_string = !in_string;
        } else if in_string && c == '{' {
            if chars.get(i + 1) == Some(&'{') {
                i += 2;
                continue;
            }
            let name: String = chars[i + 1..].iter().take_while(|c| is_identifier(**c)).collect();
            if name.eq_ignore_ascii_case(PASSWORD) {
                return true;
            }
        } else if !in_string && is_identifier(c) && (i == 0 || !is_identifier(chars[i - 1])) {
            let name: String = chars[i..].iter().take_while(|c| is_identifier(**c)).collect();
            if name.eq_ignore_ascii_case(PASSWORD) {
                return true;
            }
            i += name.chars().count();
            continue;
        }
        i += 1;
    }
    false
}

/// The 1-based lines of each braced struct deriving `Debug` with a `password` field.
fn derive_debug_structs_with_password(code: &str) -> Vec<usize> {
    let lines: Vec<&str> = code.lines().collect();
    let mut found = Vec::new();
    let mut offset = 0;
    for (index, line) in lines.iter().enumerate() {
        let start = offset;
        offset += line.len() + 1;
        let trimmed = line.trim_start();
        let item = trimmed
            .strip_prefix("pub(crate) ")
            .or_else(|| trimmed.strip_prefix("pub "))
            .unwrap_or(trimmed);
        if !item.starts_with("struct ") {
            continue;
        }
        let derives_debug = lines[..index]
            .iter()
            .rev()
            .take_while(|above| above.trim_start().starts_with("#["))
            .any(|above| above.contains("derive(") && token_count(above, "Debug") > 0);
        let rest = &code[start..];
        let Some(open) = rest.find(['{', '(', ';']) else {
            continue;
        };
        if derives_debug && rest[open..].starts_with('{') && names_password(call_args(rest, open)) {
            found.push(index + 1);
        }
    }
    found
}

/// The 1-based lines in `code` (comments and tests already cut) where a password may be copied (R5715000).
fn password_leaks(code: &str) -> Vec<usize> {
    let line_of = |at: usize| code[..at].matches('\n').count() + 1;
    let mut found = derive_debug_structs_with_password(code);
    let names = PASSWORD_MACROS.iter().chain(PASSWORD_CALLS);
    for name in names {
        for (at, _) in code.match_indices(name) {
            if name.starts_with('.') || !code[..at].chars().next_back().is_some_and(is_identifier) {
                let after = at + name.len() - usize::from(name.ends_with('('));
                let Some(open) = code[after..]
                    .find(|c: char| !c.is_whitespace())
                    .map(|skip| after + skip)
                else {
                    continue;
                };
                if matches!(code.as_bytes()[open], b'(' | b'[' | b'{')
                    && names_password(call_args(code, open))
                {
                    found.push(line_of(at));
                }
            }
        }
    }
    found.sort_unstable();
    found.dedup();
    found
}

/// `path:line` of every possible password copy in the server's source outside its tests.
fn password_leak_sites(root: &Path) -> Vec<String> {
    let mut files = Vec::new();
    rust_sources(&root.join(PASSWORD_SCAN_ROOT), &mut files);
    let mut sites = Vec::new();
    for file in files {
        let text = fs::read_to_string(&file).unwrap_or_else(|error| panic!("{}: {error}", file.display()));
        let shown = file
            .strip_prefix(root)
            .unwrap_or(&file)
            .to_string_lossy()
            .replace('\\', "/");
        for line in password_leaks(&without_test_items(&without_line_comments(&text))) {
            sites.push(format!("{shown}:{line}"));
        }
    }
    sites.sort();
    sites
}

#[test]
fn r5715000_no_password_reaches_a_log_a_message_a_bind_or_a_debug_print() {
    let mut files = Vec::new();
    rust_sources(&repo().join(PASSWORD_SCAN_ROOT), &mut files);
    assert!(files.len() > 50, "the scan found only {} files", files.len());
    let sites = password_leak_sites(&repo());
    assert!(
        sites.is_empty(),
        "R5715000 (#5715): name no password in a log or message macro, an `.expect` or a `.bind`, and hand-write \
         `Debug` (printing `<redacted>`) for a struct that holds one: {sites:#?}"
    );
}

/// The line numbers in `text` that hold a debugging leftover: a `dbg!` call or a string literal opening with
/// `DEBUG`, as the review of #5865 found in a card's test (`c029_serpent_mask.rs`).
fn debug_leftovers(text: &str) -> Vec<usize> {
    let call = concat!("dbg", "!(");
    let literal = concat!("\"DE", "BUG");
    text.lines()
        .enumerate()
        .filter(|(_, line)| line.contains(call) || line.contains(literal))
        .map(|(at, _)| at + 1)
        .collect()
}

#[test]
fn no_crate_keeps_a_debugging_leftover_a_dbg_call_or_a_debug_labelled_print() {
    let mut files = Vec::new();
    rust_sources(&repo().join("crates"), &mut files);
    assert!(files.len() > 500, "the scan found only {} files", files.len());
    let sites: Vec<String> = files
        .iter()
        .flat_map(|file| {
            let text = fs::read_to_string(file).unwrap_or_default();
            debug_leftovers(&text)
                .into_iter()
                .map(move |line| format!("{}:{line}", file.display()))
        })
        .collect();
    assert!(
        sites.is_empty(),
        "take out the debugging print before pushing (#5865 review): {sites:#?}"
    );
    assert_eq!(
        debug_leftovers(concat!("eprintln!(\n    \"DE", "BUG {:?}\",\n    x\n);")),
        [2]
    );
    assert_eq!(debug_leftovers(concat!("let y = ", "dbg", "!(x);")), [1]);
    assert!(debug_leftovers("eprintln!(\"debugging is fine to name\");").is_empty());
}

#[test]
fn r5715000_the_scan_finds_a_logged_password_and_passes_a_clean_tree() {
    for leak in [
        "tracing::warn!(event = \"x\", password = %password);",
        "tracing::info!(\"grant for {password}\");",
        "tracing::error!(\"{password:?}\")",
        "format!(\"{}\", Password)",
        "panic!(\"bad {}\", self.password)",
        "x.expect(&password)",
        "sqlx::query(\"select ( from\").bind(&password)",
        "warn!(\"a ) \\\" {}\", password)",
        "#[derive(Clone, Debug)]\nstruct A {\n    password: String,\n}",
        "#[derive(Debug)]\n#[serde(x)]\npub struct A {\n    password: String,\n}",
    ] {
        assert!(!password_leaks(leak).is_empty(), "missed: {leak}");
    }
    for clean in [
        "tracing::warn!(event = \"auth.username_signin_rejected\");",
        "format!(\"wrong password\")",
        "format!(\"{{password}}\")",
        ".bind(password_hash)",
        "#[derive(Clone)]\nstruct A {\n    password: String,\n}",
        "#[derive(Debug)]\nstruct A {\n    hash: String,\n}",
        "#[derive(Debug)]\nstruct A(String);\nstruct B {\n    password: String,\n}",
        "const AUTH_PASSWORD_MIN_LENGTH: usize = 12;",
        "eprintln!(\"{}\", password_grant)",
    ] {
        assert!(password_leaks(clean).is_empty(), "flagged: {clean}");
    }
    let scratch = Scratch(std::env::temp_dir().join(format!(
        "jackioh-passwords-{}-{}",
        std::process::id(),
        SCRATCH.fetch_add(1, Ordering::Relaxed)
    )));
    let root = scratch.0.as_path();
    let _ = fs::remove_dir_all(root);
    let server = root.join(PASSWORD_SCAN_ROOT);
    fs::create_dir_all(&server).expect("the planted directory");
    fs::write(
        server.join("planted.rs"),
        "// info!(password)\nfn grant(password: &str) {\n    tracing::info!(%password, \"grant\");\n}\n#[cfg(test)]\nmod tests {\n    fn t(password: &str) {\n        panic!(\"{password}\");\n    }\n}\n",
    )
    .expect("the planted file");
    fs::write(
        server.join("clean.rs"),
        "fn grant(password: &str) -> usize {\n    password.len()\n}\n",
    )
    .expect("a clean file");
    assert_eq!(
        password_leak_sites(root),
        [format!("{PASSWORD_SCAN_ROOT}/planted.rs:3")]
    );
}

/// The bots' and the workflows' own.
const SHELLCHECK_SKIPPED_DIRS: &[&str] = &["bot/", ".github/", ".harness/", ".squishy/"];
/// The scripts shellcheck flags, so `shell_scripts_pass_shellcheck` leaves them out (#6157,
/// #6701). None is left: `scripts/mutants-runner.sh` (#6701) and `scripts/mutants.sh` now pass
/// and the gate below covers every script. The list stays, empty, for the next exemption.
/// These tests read each of them, so none may join `scripts/ci-scope.sh`'s skip list (#7244).
const SHELLCHECK_SKIPPED: &[&str] = &[];

/// The `shellcheck --severity=warning` invocation both shellcheck tests share (#6701).
fn shellcheck_command() -> Command {
    let mut command = Command::new("shellcheck");
    command.args(["--severity=warning", "--format=gcc"]);
    command.current_dir(repo());
    command
}

/// The tree's files as `git ls-files` lists them, those whose name ends in `suffix` (every one for
/// ""), relative to the repository's root. In a copy of the tree without `.git`, where git answers
/// that there is no repository, they are the files on disk outside a `target/` and `node_modules/`:
/// cargo-mutants copies only what git does not ignore, and its copy is where a mutants run tests
/// this crate (#7162: the tools area measured nothing in week 2971 since both callers failed there).
fn tracked_files(suffix: &str) -> Vec<String> {
    let root = repo();
    let mut command = Command::new("git");
    command.arg("ls-files");
    if !suffix.is_empty() {
        command.arg(format!("*{suffix}"));
    }
    let listed = command.current_dir(&root).output().expect("git runs");
    let stderr = String::from_utf8_lossy(&listed.stderr);
    if listed.status.success() {
        return String::from_utf8_lossy(&listed.stdout)
            .lines()
            .map(str::to_string)
            .collect();
    }
    assert!(stderr.contains("not a git repository"), "git ls-files: {stderr}");
    let mut files = Vec::new();
    files_on_disk(&root, "", &mut files);
    files.retain(|path| path.ends_with(suffix));
    files.sort();
    files
}

fn files_on_disk(dir: &Path, prefix: &str, out: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let path = format!("{prefix}{name}");
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            if !matches!(name.as_str(), ".git" | "target" | "node_modules") {
                files_on_disk(&entry.path(), &format!("{path}/"), out);
            }
        } else if kind.is_file() {
            out.push(path);
        }
    }
}

#[test]
fn tracked_files_lists_the_trees_files_by_their_suffix() {
    let scripts = tracked_files(".sh");
    assert!(scripts.iter().any(|path| path == "scripts/mutants.sh"));
    assert!(scripts.iter().all(|path| path.ends_with(".sh")));
    let every = tracked_files("");
    assert!(every.iter().any(|path| path == "Cargo.toml"));
    assert!(
        every
            .iter()
            .any(|path| path == "crates/scans/tests/acceptance.rs")
    );
    assert!(
        !every
            .iter()
            .any(|path| path.starts_with("target/") || path.starts_with(".git/"))
    );
    assert!(scripts.len() < every.len());
}

#[test]
fn files_on_disk_skips_build_output_and_dependencies() {
    let root = std::env::temp_dir().join(format!("jackioh-files-on-disk-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    for path in [
        "a.sh",
        "b/c.rs",
        "target/d.rs",
        "b/node_modules/e.js",
        ".git/f",
        "b/target/g.rs",
    ] {
        let file = root.join(path);
        fs::create_dir_all(file.parent().expect("a parent")).expect("a directory");
        fs::write(&file, "x").expect("a file");
    }
    let mut found = Vec::new();
    files_on_disk(&root, "", &mut found);
    found.sort();
    fs::remove_dir_all(&root).expect("the scratch tree goes");
    assert_eq!(found, ["a.sh", "b/c.rs"]);
}

#[test]
fn shell_scripts_pass_shellcheck() {
    let scripts: Vec<String> = tracked_files(".sh")
        .into_iter()
        .filter(|path| !SHELLCHECK_SKIPPED_DIRS.iter().any(|dir| path.starts_with(dir)))
        .filter(|path| !SHELLCHECK_SKIPPED.contains(&path.as_str()))
        .collect();
    assert!(
        scripts.iter().any(|path| path == "scripts/fuzz-slice.sh"),
        "git ls-files listed no scripts/fuzz-slice.sh: {scripts:?}"
    );
    let out = shellcheck_command()
        .args(&scripts)
        .output()
        .unwrap_or_else(|err| panic!("shellcheck did not run ({err}): see crates/tools/README.md"));
    assert!(
        out.status.success(),
        "shellcheck --severity=warning:\n{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

/// A `SHELLCHECK_SKIPPED` entry shellcheck no longer flags is a stale exemption (#6701):
/// remove it from the list so `shell_scripts_pass_shellcheck` covers the script again.
#[test]
fn shellcheck_skip_list_has_no_clean_script() {
    for script in SHELLCHECK_SKIPPED {
        assert!(
            repo().join(script).is_file(),
            "{script} is on SHELLCHECK_SKIPPED but is no file: fix or remove the entry"
        );
    }
    let clean = clean_skipped_scripts(SHELLCHECK_SKIPPED, |script| {
        let out = shellcheck_command()
            .arg(script)
            .output()
            .unwrap_or_else(|err| panic!("shellcheck did not run ({err}): see crates/tools/README.md"));
        String::from_utf8_lossy(&out.stdout).into_owned()
    });
    assert!(
        clean.is_empty(),
        "these skipped scripts pass shellcheck now: remove them from SHELLCHECK_SKIPPED: {}",
        clean.join(", ")
    );
}

/// The `SHELLCHECK_SKIPPED` entries whose shellcheck output is empty, i.e. whose exemption
/// went stale (#6701).
fn clean_skipped_scripts(skipped: &[&str], findings: impl Fn(&str) -> String) -> Vec<String> {
    skipped
        .iter()
        .filter(|script| findings(script).trim().is_empty())
        .map(|script| script.to_string())
        .collect()
}

#[test]
fn a_clean_skipped_script_is_named_and_a_flagged_one_is_not() {
    let flagged = |script: &str| {
        if script == "scripts/clean.sh" {
            String::new()
        } else {
            "scripts/dirty.sh:1:1: warning: something [SC2086]\n".to_string()
        }
    };
    assert_eq!(
        clean_skipped_scripts(&["scripts/clean.sh", "scripts/dirty.sh"], flagged),
        ["scripts/clean.sh"]
    );
}

/// `scripts/ci-scope.sh`'s `skipped()`, read out of the script like ci-scope.test.ts's
/// `skipListed`: one `sh` run answers for every path, so the two never drift (#7244).
fn ci_scope_skip_listed(paths: &[&str]) -> Vec<String> {
    let script = fs::read_to_string(repo().join("scripts/ci-scope.sh")).expect("scripts/ci-scope.sh reads");
    let start = script
        .find("skipped() {")
        .expect("scripts/ci-scope.sh declares `skipped() {`");
    let rest = &script[start..];
    let end = rest
        .find("\n}")
        .expect("`skipped()` ends its closing brace at a line start")
        + "\n}".len();
    let function = &rest[..end];
    let program = format!(
        "{function}\nwhile IFS= read -r file; do if skipped \"$file\"; then echo \"$file\"; fi; done"
    );
    let mut child = Command::new("sh")
        .arg("-c")
        .arg(&program)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .current_dir(repo())
        .spawn()
        .expect("sh runs");
    child
        .stdin
        .as_mut()
        .expect("stdin pipes")
        .write_all(format!("{}\n", paths.join("\n")).as_bytes())
        .expect("paths write");
    let out = child.wait_with_output().expect("sh answers");
    assert!(
        out.status.success(),
        "skipped(): {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::to_string)
        .collect()
}

/// No script the shellcheck tests read may sit on `scripts/ci-scope.sh`'s skip list, or its diff
/// prints `full=false` and skips them (#7244). `SHELLCHECK_SKIPPED` counts
/// too: that list exempts them from shellcheck, not from the scope.
#[test]
fn shellcheck_covered_scripts_are_not_skip_listed() {
    let listed = Command::new("git")
        .args(["ls-files", "*.sh"])
        .current_dir(repo())
        .output()
        .expect("git runs");
    assert!(
        listed.status.success(),
        "git ls-files: {}",
        String::from_utf8_lossy(&listed.stderr)
    );
    let mut checked: Vec<String> = String::from_utf8_lossy(&listed.stdout)
        .lines()
        .filter(|path| !SHELLCHECK_SKIPPED_DIRS.iter().any(|dir| path.starts_with(dir)))
        .map(str::to_string)
        .collect();
    assert!(
        checked.iter().any(|path| path == "scripts/fuzz-slice.sh"),
        "git ls-files listed no scripts/fuzz-slice.sh: {checked:?}"
    );
    for script in SHELLCHECK_SKIPPED {
        if !checked.iter().any(|path| path == script) {
            checked.push(script.to_string());
        }
    }
    let refs: Vec<&str> = checked.iter().map(String::as_str).collect();
    let skip_listed = ci_scope_skip_listed(&refs);
    assert!(
        skip_listed.is_empty(),
        "these scripts the shellcheck tests read sit on scripts/ci-scope.sh's skip list: take them off in the same pull request (#7244): {skip_listed:?}"
    );
}

/// Whether `text` holds a stale invariant range (#6524): an `I1`-to-`I<n>` range in the tree's
/// en dash (U+2013) or the ASCII hyphen. It matches only a range that starts at `I1`, so single
/// ids and the module doc's own one-per-line list stay quiet.
fn names_invariant_range(text: &str) -> bool {
    for (at, _) in text.match_indices('I') {
        if text[..at].chars().next_back().is_some_and(char::is_alphanumeric) {
            continue;
        }
        let after = &text[at + 1..];
        let Some(second) = after
            .strip_prefix('1')
            .and_then(|rest| rest.strip_prefix('–').or_else(|| rest.strip_prefix('-')))
            .and_then(|rest| rest.strip_prefix('I'))
        else {
            continue;
        };
        if second.chars().next().is_some_and(|next| next.is_ascii_digit()) {
            return true;
        }
    }
    false
}

#[test]
fn the_invariant_range_scan_finds_a_stale_range_and_passes_a_true_one() {
    // The en dash is spelled as an escape so this file holds no literal range for the tree scan.
    assert!(names_invariant_range("the I1\u{2013}I23 invariants hold"));
    assert!(names_invariant_range(&format!(
        "the I1-{} invariants hold",
        "I23"
    )));
    assert!(!names_invariant_range("the I14 invariant holds"));
    assert!(!names_invariant_range("I1 holds and I28 holds"));
    assert!(!names_invariant_range(
        "//!   I1 no sick attack is offered.\n//!   I2 one declared attack per stint.\n"
    ));
    assert!(!names_invariant_range("nothing to do with invariants here"));
}

/// Whether the invariant-range scan reads `path`: past `skipped()`, only `BUILD.md` and
/// `spec/history/` stay out (#7244). Pure on the path string, so the unit test needs no git.
fn invariant_scan_reads(path: &str, skip_listed: impl Fn(&str) -> bool) -> bool {
    if path.ends_with("BUILD.md") || path.starts_with("spec/history/") {
        return false;
    }
    !skip_listed(path)
}

#[test]
fn invariant_scan_path_filter_skips_skip_listed_paths() {
    let skip_listed = |path: &str| path == "CLAUDE.md" || path.starts_with("bot/");
    assert!(invariant_scan_reads("docs/x.md", skip_listed));
    assert!(!invariant_scan_reads("CLAUDE.md", skip_listed));
    assert!(!invariant_scan_reads("bot/README.md", skip_listed));
    assert!(!invariant_scan_reads("BUILD.md", skip_listed));
    assert!(!invariant_scan_reads("spec/history/2026-01-01.md", skip_listed));
}

#[test]
fn no_tracked_file_names_an_invariant_range() {
    let root = repo();
    let paths = tracked_files("");
    let listed: Vec<&str> = paths.iter().map(String::as_str).collect();
    let skip_listed = ci_scope_skip_listed(&listed);
    let mut offenders = Vec::new();
    for path in &paths {
        if !invariant_scan_reads(path, |candidate| {
            skip_listed.iter().any(|known| known == candidate)
        }) {
            continue;
        }
        let Ok(text) = fs::read_to_string(root.join(path)) else {
            continue;
        };
        if names_invariant_range(&text) {
            offenders.push(path);
        }
    }
    assert!(
        offenders.is_empty(),
        "these tracked files name a stale invariant range (#6524): an `I1`-to-`I<n>` range in either dash. Reword each to the invariants `testkit::invariants` lists (crates/engine/src/testkit/invariants.rs), never to a new last number: {offenders:?}"
    );
}

/// Whether `text` names invariant `id` (`I29`) as a whole word (#6660): no digit follows it, so
/// `I2` is not read out of `I29`, and no letter or digit precedes it.
fn names_invariant_id(text: &str, id: &str) -> bool {
    text.match_indices(id).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + id.len()..].chars().next();
        !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(|c| c.is_ascii_digit())
    })
}

/// The ids of `//!   I<n> ` lines (the list head, three spaces) of the invariants module doc.
fn listed_invariant_ids(source: &str) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    for line in source.lines() {
        let Some(rest) = line.strip_prefix("//!   ") else {
            continue;
        };
        let Some(token) = rest.split(' ').next() else {
            continue;
        };
        let digits = token.strip_prefix('I').unwrap_or("");
        if rest.len() > token.len()
            && !digits.is_empty()
            && digits.chars().all(|c| c.is_ascii_digit())
            && !ids.iter().any(|id| id == token)
        {
            ids.push(token.to_string());
        }
    }
    ids
}

#[test]
fn the_invariant_id_matcher_finds_a_missing_id_and_reads_no_id_inside_another() {
    assert!(names_invariant_id("I29 holds, and I2 holds", "I2"));
    assert!(!names_invariant_id("only I29 and I12 hold", "I2"));
    assert!(!names_invariant_id("only I11 and I14 hold", "I1"));
    assert!(!names_invariant_id("the MI2 thing", "I2"));
    assert!(names_invariant_id("I14's branch, (I2), `I2`; I2.", "I2"));
    assert!(names_invariant_id("I14's branch", "I14"));
    let source = "//!   I1 no sick attack (R83).\n//!      continued I9 text\n//!   I2 one attack.\n//!   I14's prose\n//!   I2 again\n//!   Ix nope\n//!   I3\n";
    assert_eq!(listed_invariant_ids(source), ["I1", "I2"]);
}

#[test]
fn readme_the_fuzz_row_names_every_invariant() {
    let root = repo();
    let source = fs::read_to_string(root.join("crates/engine/src/testkit/invariants.rs"))
        .expect("invariants.rs reads");
    let ids = listed_invariant_ids(&source);
    assert!(
        !ids.is_empty(),
        "invariants.rs lists no `//!   I<n> ` line: its list was reworded (#6660)"
    );
    assert!(
        ids.iter().any(|id| id == "I1") && ids.iter().any(|id| id == "I29"),
        "invariants.rs's list lost I1 or I29: {ids:?}"
    );
    let readme = fs::read_to_string(root.join("crates/tools/README.md")).expect("README reads");
    let row = readme
        .lines()
        .find(|line| line.starts_with("| `fuzz"))
        .expect("crates/tools/README.md has a table row whose first cell starts with `fuzz");
    let missing: Vec<&String> = ids.iter().filter(|id| !names_invariant_id(row, id)).collect();
    assert!(
        missing.is_empty(),
        "crates/tools/README.md's `fuzz` row names none of {missing:?} (#6660): add a clause for each, in the pull request that adds the check, by its id (never as a range)"
    );
}

/// Whether `text` names `token` (`B11`, `wrong-seat`, `offerDraw`) as a whole word (#7643): no
/// letter or digit follows it and none precedes it, so `B1` is not read out of `B11`.
fn names_duos_check(text: &str, token: &str) -> bool {
    text.match_indices(token).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + token.len()..].chars().next();
        !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
    })
}

/// Every `pub const DUOS_GROWTH_<X>_BOUND` name `fuzz.rs` defines.
fn duos_growth_bounds(source: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for line in source.lines() {
        let Some(rest) = line.strip_prefix("pub const DUOS_GROWTH_") else {
            continue;
        };
        let Some((stem, _)) = rest.split_once(':') else {
            continue;
        };
        if stem.ends_with("_BOUND") {
            names.push(format!("DUOS_GROWTH_{stem}"));
        }
    }
    names
}

/// The `const <NAME>: &str = "<value>";` string of `name` in `source`, any visibility.
fn str_const_value(source: &str, name: &str) -> Option<String> {
    let head = format!("const {name}: &str = \"");
    source.lines().find_map(|line| {
        let rest = &line[line.find(&head)? + head.len()..];
        Some(rest[..rest.find('"')?].to_string())
    })
}

/// The `*_PROBE` names of `duos_fuzz.rs`'s `use crate::fuzz::{…}` list, and the one it defines itself.
fn duos_probe_names(duos_source: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    let mut in_list = false;
    for line in duos_source.lines() {
        if line.starts_with("use crate::fuzz::{") && !line.contains('}') {
            in_list = true;
        } else if in_list {
            if line.starts_with('}') {
                break;
            }
            names.extend(
                line.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                    .filter(|word| word.ends_with("_PROBE"))
                    .map(str::to_string),
            );
        }
    }
    names.extend(
        duos_source
            .lines()
            .filter_map(|line| line.strip_prefix("const "))
            .filter_map(|rest| rest.split_once(':'))
            .map(|(name, _)| name.to_string())
            .filter(|name| name.ends_with("_PROBE")),
    );
    names
}

/// The wire names (`offerDraw`) of the `ActionBody::<Variant>`s `wrapper_refused_bodies` builds.
fn wrapper_refused_wire_names(duos_source: &str) -> Vec<String> {
    let Some(at) = duos_source.find("fn wrapper_refused_bodies(") else {
        return Vec::new();
    };
    let body = &duos_source[at..];
    let body = &body[..body.find("\n}\n").unwrap_or(body.len())];
    let mut names: Vec<String> = Vec::new();
    for (at, _) in body.match_indices("ActionBody::") {
        let variant: String = body[at + "ActionBody::".len()..]
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric())
            .collect();
        let mut chars = variant.chars();
        if let Some(first) = chars.next() {
            let wire = format!("{}{}", first.to_ascii_lowercase(), chars.as_str());
            if !names.contains(&wire) {
                names.push(wire);
            }
        }
    }
    names
}

/// The `B<n>` rule ids `//` and `///` comment lines of `duos_fuzz.rs` cite, but for `B1` and `B2`,
/// which in that file are team B's seats (`A1, A2, B1, B2`), not rules.
fn duos_b_codes(duos_source: &str) -> Vec<String> {
    let mut codes: Vec<String> = Vec::new();
    for line in duos_source.lines() {
        if !line.trim_start().starts_with("//") {
            continue;
        }
        for (at, _) in line.match_indices('B') {
            let digits: String = line[at + 1..].chars().take_while(char::is_ascii_digit).collect();
            let code = format!("B{digits}");
            if !digits.is_empty()
                && !matches!(code.as_str(), "B1" | "B2")
                && names_duos_check(line, &code)
                && !codes.contains(&code)
            {
                codes.push(code);
            }
        }
    }
    codes
}

#[test]
fn the_duos_check_scan_reads_bounds_probes_bodies_and_b_codes_from_source_text() {
    assert!(names_duos_check("B11 and B9, `B37`.", "B9"));
    assert!(!names_duos_check("only B11 holds", "B1"));
    assert!(!names_duos_check("the XB9 row", "B9"));
    assert!(names_duos_check("an `offerDraw` body", "offerDraw"));
    assert!(!names_duos_check("an `offerDrawn` body", "offerDraw"));
    assert!(!names_duos_check("a wrong-seat probe", "wrong-seats"));

    let fuzz = "pub const DUOS_GROWTH_EVENTS_BOUND: i64 = 1;\npub const GROWTH_EVENTS_BOUND: i64 = 1;\npub const DUOS_GROWTH_X_BOUND: i64 = 1;\nconst DUOS_GROWTH_PRIVATE_BOUND: i64 = 1;\npub(crate) const WRONG_SEAT_PROBE: &str = \"wrong-seat\";\n";
    assert_eq!(
        duos_growth_bounds(fuzz),
        ["DUOS_GROWTH_EVENTS_BOUND", "DUOS_GROWTH_X_BOUND"]
    );
    assert_eq!(
        str_const_value(fuzz, "WRONG_SEAT_PROBE").as_deref(),
        Some("wrong-seat")
    );
    assert_eq!(str_const_value(fuzz, "NO_SUCH_PROBE"), None);

    let duos = "use crate::fuzz::{\n    A, WRONG_SEAT_PROBE, MEASURES,\n    PROMPT_OPEN_PROBE, blank,\n};\nconst WRAPPER_REFUSED_PROBE: &str = \"wrapper-refused\";\nconst OTHER: &str = \"x\";\n// A1, A2, B1, B2 seat; B9 and B10, B11 refusals.\n/// B37's channel, not B1's.\nlet s = \"B99\";\nfn wrapper_refused_bodies(seat: DuosSeat) -> Vec<ActionBody> {\n    vec![\n        ActionBody::Concede,\n        ActionBody::OfferDraw,\n        ActionBody::DisconnectExpired { player: 1 },\n        ActionBody::Concede,\n    ]\n}\nfn after() { ActionBody::Timeout }\n";
    assert_eq!(
        duos_probe_names(duos),
        ["WRONG_SEAT_PROBE", "PROMPT_OPEN_PROBE", "WRAPPER_REFUSED_PROBE"]
    );
    assert_eq!(
        wrapper_refused_wire_names(duos),
        ["concede", "offerDraw", "disconnectExpired"]
    );
    assert_eq!(duos_b_codes(duos), ["B9", "B10", "B11", "B37"]);
}

#[test]
fn readme_the_fuzz_row_names_every_duos_check() {
    let root = repo();
    let fuzz = fs::read_to_string(root.join("crates/tools/src/fuzz.rs")).expect("fuzz.rs reads");
    let duos = fs::read_to_string(root.join("crates/tools/src/duos_fuzz.rs")).expect("duos_fuzz.rs reads");
    let mut checks: Vec<String> = duos_growth_bounds(&fuzz);
    let bounds = checks.clone();
    for need in [
        "DUOS_GROWTH_EVENTS_BOUND",
        "DUOS_GROWTH_NUMBER_BOUND",
        "DUOS_GROWTH_INSTANCES_BOUND",
    ] {
        assert!(
            bounds.iter().any(|name| name == need),
            "fuzz.rs lost {need}, or its `pub const` line was reworded (#7643): {bounds:?}"
        );
    }
    let probe_names = duos_probe_names(&duos);
    let probes: Vec<String> = probe_names
        .iter()
        .map(|name| {
            str_const_value(&fuzz, name)
                .or_else(|| str_const_value(&duos, name))
                .unwrap_or_else(|| {
                    panic!("no `const {name}: &str = \"…\"` in fuzz.rs or duos_fuzz.rs (#7643)")
                })
        })
        .collect();
    for need in [
        "wrong-seat",
        "reused-nonce",
        "malformed-answer",
        "wrapper-refused",
    ] {
        assert!(
            probes.iter().any(|probe| probe == need),
            "duos_fuzz.rs's probe scan lost {need} (#7643): {probes:?}"
        );
    }
    let bodies = wrapper_refused_wire_names(&duos);
    assert!(
        bodies.iter().any(|name| name == "concede") && bodies.len() >= 2,
        "`wrapper_refused_bodies` was reworded past the scan (#7643): {bodies:?}"
    );
    let codes = duos_b_codes(&duos);
    assert!(
        ["B9", "B10", "B11", "B37", "B38"]
            .iter()
            .all(|need| codes.iter().any(|code| code == need)),
        "duos_fuzz.rs's comments lost a B-code the scan expects (#7643): {codes:?}"
    );
    checks.extend(probes);
    checks.extend(bodies);
    checks.extend(codes);

    let readme = fs::read_to_string(root.join("crates/tools/README.md")).expect("README reads");
    let row = readme
        .lines()
        .find(|line| line.starts_with("| `fuzz"))
        .expect("crates/tools/README.md has a table row whose first cell starts with `fuzz");
    let start = row
        .find("`--duos`:")
        .expect("the `fuzz` row has no `--duos`: paragraph (#7643)");
    let paragraph = &row[start..];
    let paragraph = &paragraph[..paragraph
        .find("`--regress` replays")
        .expect("the `fuzz` row's `--duos` paragraph no longer ends before `--regress` replays (#7643)")];
    let missing: Vec<&String> = checks
        .iter()
        .filter(|check| !names_duos_check(paragraph, check))
        .collect();
    assert!(
        missing.is_empty(),
        "crates/tools/README.md's `fuzz` row, in its `--duos` paragraph, names none of {missing:?} (#7643): add a clause for each, in the pull request that adds the check, by its name (a bound, a probe's string, a body's wire name or a B-code)"
    );
}

#[test]
fn fuzz_slice_refuses_an_empty_duos_seed_count() {
    let scratch = Scratch(std::env::temp_dir().join(format!(
        "jackioh-fuzz-slice-{}-{}",
        std::process::id(),
        SCRATCH.fetch_add(1, Ordering::Relaxed)
    )));
    let _ = fs::remove_dir_all(&scratch.0);
    let out_dir = scratch.0.join("out");
    let out = Command::new("bash")
        .arg(repo().join("scripts/fuzz-slice.sh"))
        .args(["play", "1", "1"])
        .env("SEEDS", "1")
        .env("DUOS_SEEDS", "")
        .env("BG_SEEDS", "1")
        .env("JACKIOH", scratch.0.join("no-such-jackioh"))
        .env("OUT", &out_dir)
        .output()
        .expect("bash runs");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "an empty DUOS_SEEDS passed: {stderr}");
    assert!(stderr.contains("DUOS_SEEDS"), "{stderr}");
    assert!(
        !out_dir.exists(),
        "the guard let the run start: {} exists",
        out_dir.display()
    );
}

#[test]
fn fuzz_slice_refuses_an_empty_seed_count() {
    let scratch = Scratch(std::env::temp_dir().join(format!(
        "jackioh-fuzz-slice-{}-{}",
        std::process::id(),
        SCRATCH.fetch_add(1, Ordering::Relaxed)
    )));
    let _ = fs::remove_dir_all(&scratch.0);
    let out_dir = scratch.0.join("out");
    let out = Command::new("bash")
        .arg(repo().join("scripts/fuzz-slice.sh"))
        .args(["play", "1", "1"])
        .env("SEEDS", "")
        .env("DUOS_SEEDS", "1")
        .env("BG_SEEDS", "1")
        .env("JACKIOH", scratch.0.join("no-such-jackioh"))
        .env("OUT", &out_dir)
        .output()
        .expect("bash runs");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "an empty SEEDS passed: {stderr}");
    assert!(
        stderr.contains("SEEDS, the seeds of the plain and handicapped waves"),
        "{stderr}"
    );
    assert!(!stderr.contains("DUOS_SEEDS"), "{stderr}");
    assert!(
        !out_dir.exists(),
        "the guard let the run start: {} exists",
        out_dir.display()
    );
}

fn fuzz_slice_play(
    seeds: &str,
    duos_seeds: &str,
    bg_seeds: &str,
) -> (std::process::Output, PathBuf, Scratch) {
    let scratch = Scratch(std::env::temp_dir().join(format!(
        "jackioh-fuzz-slice-{}-{}",
        std::process::id(),
        SCRATCH.fetch_add(1, Ordering::Relaxed)
    )));
    let _ = fs::remove_dir_all(&scratch.0);
    let out_dir = scratch.0.join("out");
    let out = Command::new("bash")
        .arg(repo().join("scripts/fuzz-slice.sh"))
        .args(["play", "1", "4"])
        .env("SEEDS", seeds)
        .env("DUOS_SEEDS", duos_seeds)
        .env("BG_SEEDS", bg_seeds)
        .env("JACKIOH", scratch.0.join("no-such-jackioh"))
        .env("OUT", &out_dir)
        .output()
        .expect("bash runs");
    (out, out_dir, scratch)
}

#[test]
fn fuzz_slice_refuses_a_zero_seed_count() {
    let (out, out_dir, _scratch) = fuzz_slice_play("0", "1", "1");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "SEEDS=0 should exit 2: {stderr}");
    assert!(
        stderr.contains("SEEDS must be a positive integer, got '0'"),
        "{stderr}"
    );
    assert!(!stderr.contains("DUOS_SEEDS"), "{stderr}");
    assert!(
        !out_dir.exists(),
        "the guard let the run start: {} exists",
        out_dir.display()
    );
}

#[test]
fn fuzz_slice_refuses_a_non_numeric_seed_count() {
    let (out, out_dir, _scratch) = fuzz_slice_play("abc", "1", "1");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "SEEDS=abc should exit 2: {stderr}");
    assert!(
        stderr.contains("SEEDS must be a positive integer, got 'abc'"),
        "{stderr}"
    );
    assert!(!stderr.contains("DUOS_SEEDS"), "{stderr}");
    assert!(
        !out_dir.exists(),
        "the guard let the run start: {} exists",
        out_dir.display()
    );
}

#[test]
fn fuzz_slice_refuses_a_zero_duos_seed_count() {
    let (out, out_dir, _scratch) = fuzz_slice_play("1", "0", "1");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "DUOS_SEEDS=0 should exit 2: {stderr}");
    assert!(
        stderr.contains("DUOS_SEEDS must be a positive integer, got '0'"),
        "{stderr}"
    );
    assert!(
        !out_dir.exists(),
        "the guard let the run start: {} exists",
        out_dir.display()
    );
}

#[test]
fn fuzz_slice_refuses_a_non_numeric_duos_seed_count() {
    let (out, out_dir, _scratch) = fuzz_slice_play("1", "abc", "1");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(
        out.status.code(),
        Some(2),
        "DUOS_SEEDS=abc should exit 2: {stderr}"
    );
    assert!(
        stderr.contains("DUOS_SEEDS must be a positive integer, got 'abc'"),
        "{stderr}"
    );
    assert!(
        !out_dir.exists(),
        "the guard let the run start: {} exists",
        out_dir.display()
    );
}

#[test]
fn fuzz_slice_refuses_a_battlegrounds_count_that_plays_nothing() {
    for (bad, code) in [("", 1), ("0", 2), ("abc", 2)] {
        let (out, out_dir, _scratch) = fuzz_slice_play("1", "1", bad);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(code), "BG_SEEDS={bad:?}: {stderr}");
        assert!(stderr.contains("BG_SEEDS"), "{stderr}");
        assert!(
            !out_dir.exists(),
            "the guard let the run start: {} exists",
            out_dir.display()
        );
    }
}

/// #7183: a struct's serialized fields in order, a `#[serde(skip)]` field left out and a
/// `#[serde(flatten)]` one returned apart, for the caller to expand.
fn gate_parity_fields(source: &str, name: &str) -> (Vec<String>, Vec<String>) {
    let code = without_line_comments(source);
    let start = code
        .match_indices(&format!("struct {name}"))
        .map(|(at, _)| at)
        .find(|at| {
            code[at + "struct ".len() + name.len()..]
                .chars()
                .next()
                .is_some_and(|c| c == ' ' || c == '<' || c == '{')
        })
        .unwrap_or_else(|| panic!("no `struct {name}`"));
    let body = &code[start..];
    let open = body
        .find('{')
        .unwrap_or_else(|| panic!("`struct {name}` has no body"));
    let close = body[open..].find("\n}").map(|at| at + open).unwrap_or(body.len());
    let mut fields: Vec<String> = Vec::new();
    let mut flattened: Vec<String> = Vec::new();
    let mut attributes = String::new();
    for raw in body[open + 1..close].lines() {
        let line = raw.trim();
        if line.starts_with("#[") {
            attributes.push_str(line);
            continue;
        }
        let line = line
            .strip_prefix("pub(crate) ")
            .or_else(|| line.strip_prefix("pub "))
            .unwrap_or(line);
        let Some((field, _)) = line.split_once(':') else {
            continue;
        };
        let named = !field.is_empty()
            && field
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
        if named && !attributes.contains("serde(skip)") {
            if attributes.contains("serde(flatten)") {
                flattened.push(field.to_string());
            } else {
                fields.push(field.to_string());
            }
        }
        attributes.clear();
    }
    (fields, flattened)
}

/// #7183: one line both gates print, the structs whose fields it serializes on each side, and how
/// those fields correspond.
struct GateParityLine {
    line: &'static str,
    one_v_one: &'static [(&'static str, &'static str)],
    duos: &'static [(&'static str, &'static str)],
    /// `(1v1 field, Duos field)` for the same fact.
    paired: &'static [(&'static str, &'static str)],
    /// A 1v1 field with no Duos counterpart, and why.
    one_v_one_only: &'static [(&'static str, &'static str)],
    /// A Duos field with no 1v1 counterpart, and why.
    duos_only: &'static [(&'static str, &'static str)],
}

const GATE_TIMING: &str = "crates/tools/src/gate_timing.rs";
const ONE_V_ONE_GATE: &str = "crates/tools/src/gate.rs";
const DUOS_GATE: &str = "crates/tools/src/duos_gate.rs";
const DUOS_AI: &str = "crates/ai/src/duos.rs";

const DUOS_MATCHUP_COUNTS: &str = "the matchup's counts: the 1v1 gate prints wins, draws and search panics on its \
     `[gate <matchup>]` summary line and fails on any refusal, thrown error, fallback or replay error in `check_clean`";
const POOL_LOSS: &str = "the pool loss (§13) is Duos's alone";
const PASSES: &str = "passing to a teammate (§13.5) is Duos's alone";

const GATE_PARITY_LINES: &[GateParityLine] = &[
    GateParityLine {
        line: "each game's line (`[gate <matchup> game]`, `[gate duos]`)",
        one_v_one: &[(GATE_TIMING, "GameLine")],
        duos: &[(DUOS_GATE, "TimedGame"), (DUOS_AI, "DuosGateGame")],
        paired: &[
            ("seed", "seed"),
            ("subject_seat", "subject"),
            ("won", "won"),
            ("drawn", "drawn"),
            ("reason", "reason"),
            ("actions", "actions"),
            ("rejected", "rejected"),
            ("fallbacks", "fallbacks"),
            ("sim_panics", "sim_panics"),
            ("first_sim_panic", "first_sim_panic"),
            ("flagged", "decisions"),
            ("decision_rows_cut", "decisions_cut"),
            ("replay_hash", "replay_hash"),
            ("replay_errors", "replay_errors"),
            ("first_thrown", "first_thrown"),
            ("timed_decisions", "timed_decisions"),
            ("slowest_decision_ms", "slowest_decision_ms"),
            ("slowest_decision_at", "slowest_decision_at"),
            ("slowest_decision_ordinal", "slowest_decision_ordinal"),
            ("slowest_decision", "slowest_decision"),
        ],
        one_v_one_only: &[
            (
                "decisions",
                "the subject's decision count: a Duos game counts its timed decisions and keeps its rows in `decisions`",
            ),
            (
                "first_rejected",
                "the first refusal by seat: a Duos game splits its refusals by team (`aiRejected`) and its verdict names the seed and team",
            ),
        ],
        duos_only: &[
            (
                "opponent",
                "the opponent team: a 1v1 game's matchup is in its line's `[gate <matchup> game]` prefix",
            ),
            (
                "ai_rejected",
                "the AI team's share of `rejected`: a 1v1 line names the first refusal's seat (`firstRejected`)",
            ),
            ("pool_panics", POOL_LOSS),
            ("first_pool_panic", POOL_LOSS),
            ("pass_panics", PASSES),
            ("first_pass_panic", PASSES),
            (
                "decision_ms_total",
                "a 1v1 game's total reaches only the matchup line's mean (`TimedGateGame::decision_ms_total`)",
            ),
        ],
    },
    GateParityLine {
        line: "each matchup's line (`[gate <matchup> slowest]`, `[gate duos]`)",
        one_v_one: &[(GATE_TIMING, "MatchupLine")],
        duos: &[(DUOS_GATE, "TimedReport"), (DUOS_AI, "DuosGateReport")],
        paired: &[
            ("mean_decision_ms", "mean_decision_ms"),
            ("seed", "slowest_decision_seed"),
            ("slowest_decision_ms", "slowest_decision_ms"),
        ],
        one_v_one_only: &[
            (
                "timed_decisions",
                "the count under the mean: the Duos report gives the mean alone",
            ),
            (
                "seat",
                "the slowest decision's seat: the Duos gate prints the slowest position whole on `[gate duos-slowest-position]`",
            ),
            (
                "at",
                "the slowest decision's action number: the Duos gate prints the slowest position whole on `[gate duos-slowest-position]`",
            ),
            (
                "row",
                "the slowest decision's row: the Duos gate prints the slowest position whole on `[gate duos-slowest-position]`",
            ),
            (
                "retimed",
                "the slowest re-timed: the Duos gate re-times it too (`retimed_slowest`) and fails on it rather than printing it (R6833000)",
            ),
        ],
        duos_only: &[
            (
                "opponent",
                "the opponent team: a 1v1 matchup is in its line's `[gate <matchup> slowest]` prefix",
            ),
            ("games", DUOS_MATCHUP_COUNTS),
            ("wins", DUOS_MATCHUP_COUNTS),
            ("draws", DUOS_MATCHUP_COUNTS),
            ("rejected", DUOS_MATCHUP_COUNTS),
            ("fallbacks", DUOS_MATCHUP_COUNTS),
            ("sim_panics", DUOS_MATCHUP_COUNTS),
            ("pool_panics", POOL_LOSS),
            ("pass_panics", PASSES),
            ("replay_errors", DUOS_MATCHUP_COUNTS),
            ("thrown", DUOS_MATCHUP_COUNTS),
        ],
    },
];

/// #7183: `(what both gates do, 1v1 file, its call, Duos file, its call)`, each call read outside comments
/// and the file's tests.
const GATE_PARITY_CALLS: &[(&str, &str, &str, &str, &str)] = &[
    (
        "print each game's line",
        ONE_V_ONE_GATE,
        "GameLine::of(",
        DUOS_GATE,
        "serde_json::to_string(game)",
    ),
    (
        "print each matchup's line",
        ONE_V_ONE_GATE,
        "matchup_line(",
        DUOS_GATE,
        "TimedReport::from_report(",
    ),
    (
        "re-time the slowest decision through the yardstick",
        GATE_TIMING,
        "time_decision(",
        DUOS_GATE,
        "time_with_yardstick(",
    ),
    (
        "name a failure's first search panic and its seat",
        ONE_V_ONE_GATE,
        "first_sim_panic",
        DUOS_GATE,
        "first_sim_panic",
    ),
    (
        "name a failure's thrown error",
        ONE_V_ONE_GATE,
        "record.thrown",
        DUOS_GATE,
        "first_thrown",
    ),
];

/// A field of one side that neither pairs nor is named one-sided.
fn gate_parity_unpaired(
    line: &str,
    one_v_one: &[String],
    duos: &[String],
    paired: &[(&str, &str)],
    one_v_one_only: &[(&str, &str)],
    duos_only: &[(&str, &str)],
) -> Vec<String> {
    let mut problems: Vec<String> = Vec::new();
    for field in one_v_one {
        let known =
            paired.iter().any(|(one, _)| one == field) || one_v_one_only.iter().any(|(one, _)| one == field);
        if !known {
            problems.push(format!(
                "{line}: the 1v1 gate's `{field}` has no Duos counterpart: add it to the Duos line, or name it in \
                 `one_v_one_only` with the reason"
            ));
        }
    }
    for field in duos {
        let known = paired.iter().any(|(_, other)| other == field)
            || duos_only.iter().any(|(other, _)| other == field);
        if !known {
            problems.push(format!(
                "{line}: the Duos gate's `{field}` has no 1v1 counterpart: add it to the 1v1 line, or name it in \
                 `duos_only` with the reason"
            ));
        }
    }
    problems
}

/// A table entry naming a field its side no longer has, or a one-sided entry with no reason.
fn gate_parity_stale(
    line: &str,
    one_v_one: &[String],
    duos: &[String],
    paired: &[(&str, &str)],
    one_v_one_only: &[(&str, &str)],
    duos_only: &[(&str, &str)],
) -> Vec<String> {
    let has = |fields: &[String], name: &str| fields.iter().any(|field| field == name);
    let mut problems: Vec<String> = Vec::new();
    for (one, other) in paired {
        if !has(one_v_one, one) || !has(duos, other) {
            problems.push(format!(
                "{line}: the pair `{one}` / `{other}` names a field its line no longer has"
            ));
        }
    }
    for (field, reason) in one_v_one_only {
        if !has(one_v_one, field) {
            problems.push(format!(
                "{line}: `one_v_one_only` names `{field}`, which the 1v1 line no longer has"
            ));
        }
        if has(duos, field) && !paired.iter().any(|(_, other)| other == field) {
            problems.push(format!(
                "{line}: `{field}` is on both lines now: pair it instead of naming it 1v1-only"
            ));
        }
        if reason.trim().is_empty() {
            problems.push(format!("{line}: `one_v_one_only`'s `{field}` gives no reason"));
        }
    }
    for (field, reason) in duos_only {
        if !has(duos, field) {
            problems.push(format!(
                "{line}: `duos_only` names `{field}`, which the Duos line no longer has"
            ));
        }
        if has(one_v_one, field) && !paired.iter().any(|(one, _)| one == field) {
            problems.push(format!(
                "{line}: `{field}` is on both lines now: pair it instead of naming it Duos-only"
            ));
        }
        if reason.trim().is_empty() {
            problems.push(format!("{line}: `duos_only`'s `{field}` gives no reason"));
        }
    }
    problems
}

/// One side's serialized fields, each flattened struct expanded by the next struct in `structs`.
fn gate_parity_side(root: &Path, structs: &[(&str, &str)]) -> Vec<String> {
    let mut fields: Vec<String> = Vec::new();
    let mut flattened = 0;
    for (path, name) in structs {
        let source = fs::read_to_string(root.join(path)).unwrap_or_else(|error| panic!("{path}: {error}"));
        let (own, flat) = gate_parity_fields(&source, name);
        fields.extend(own);
        flattened += flat.len();
    }
    assert_eq!(
        flattened + 1,
        structs.len(),
        "{structs:?}: each flattened field needs its struct named after it in the table (#7183)"
    );
    fields
}

fn gate_parity_code(root: &Path, path: &str) -> String {
    let source = fs::read_to_string(root.join(path)).unwrap_or_else(|error| panic!("{path}: {error}"));
    let code = source
        .split("\n#[cfg(test)]\nmod tests")
        .next()
        .unwrap_or(&source);
    without_line_comments(code)
}

#[test]
fn gate_parity_shared_output_lines_reach_both_gates() {
    let root = repo();
    let mut problems: Vec<String> = Vec::new();
    for line in GATE_PARITY_LINES {
        let one_v_one = gate_parity_side(&root, line.one_v_one);
        let duos = gate_parity_side(&root, line.duos);
        assert!(
            !one_v_one.is_empty() && !duos.is_empty(),
            "{}: a side reads no field",
            line.line
        );
        problems.extend(gate_parity_unpaired(
            line.line,
            &one_v_one,
            &duos,
            line.paired,
            line.one_v_one_only,
            line.duos_only,
        ));
    }
    for (what, one_path, one_call, duos_path, duos_call) in GATE_PARITY_CALLS {
        if !gate_parity_code(&root, one_path).contains(one_call) {
            problems.push(format!(
                "the 1v1 gate no longer does what the Duos gate does: {what} (`{one_call}` in {one_path})"
            ));
        }
        if !gate_parity_code(&root, duos_path).contains(duos_call) {
            problems.push(format!(
                "the Duos gate no longer does what the 1v1 gate does: {what} (`{duos_call}` in {duos_path})"
            ));
        }
    }
    assert!(
        problems.is_empty(),
        "the 1v1 and Duos gates' shared lines drifted (#7183):\n{}",
        problems.join("\n")
    );
}

#[test]
fn gate_parity_allowlist_has_no_stale_entry() {
    let root = repo();
    let mut problems: Vec<String> = Vec::new();
    for line in GATE_PARITY_LINES {
        problems.extend(gate_parity_stale(
            line.line,
            &gate_parity_side(&root, line.one_v_one),
            &gate_parity_side(&root, line.duos),
            line.paired,
            line.one_v_one_only,
            line.duos_only,
        ));
    }
    assert!(
        problems.is_empty(),
        "the gate parity table is stale (#7183):\n{}",
        problems.join("\n")
    );
}

#[test]
fn gate_parity_scanner_finds_a_one_sided_line_and_passes_a_paired_one() {
    let one = "#[derive(Serialize)]\npub(crate) struct Line<'a> {\n    /// The seed.\n    seed: &'a str,\n    #[serde(skip)]\n    kept: usize,\n    slowest_ms: Option<f64>, // timed\n}\n";
    let (fields, flattened) = gate_parity_fields(one, "Line");
    assert_eq!(fields, ["seed", "slowest_ms"]);
    assert!(flattened.is_empty());
    let other = "struct Lines {}\nstruct Timed {\n    #[serde(flatten)]\n    game: Game,\n    pub seed: String,\n    pub slowest_ms: Option<f64>,\n    pub pool: usize,\n}\n";
    let (duos, flattened) = gate_parity_fields(other, "Timed");
    assert_eq!(duos, ["seed", "slowest_ms", "pool"]);
    assert_eq!(flattened, ["game"]);

    let paired = [("seed", "seed"), ("slowest_ms", "slowest_ms")];
    let duos_only = [("pool", "Duos's alone")];
    assert!(gate_parity_unpaired("game", &fields, &duos, &paired, &[], &duos_only).is_empty());
    assert!(gate_parity_stale("game", &fields, &duos, &paired, &[], &duos_only).is_empty());

    let mut one_sided = fields.clone();
    one_sided.push("first_thrown".to_string());
    let problems = gate_parity_unpaired("game", &one_sided, &duos, &paired, &[], &duos_only);
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(
        problems[0].contains("`first_thrown`") && problems[0].contains("1v1"),
        "{problems:?}"
    );
    let problems = gate_parity_unpaired("game", &fields, &duos, &paired, &[], &[]);
    assert!(
        problems.len() == 1 && problems[0].contains("Duos gate's `pool`"),
        "{problems:?}"
    );

    let stale = gate_parity_stale(
        "game",
        &fields,
        &duos,
        &paired,
        &[("gone", "was 1v1's")],
        &duos_only,
    );
    assert!(stale.len() == 1 && stale[0].contains("`gone`"), "{stale:?}");
    let unreasoned = gate_parity_stale("game", &fields, &duos, &paired, &[], &[("pool", " ")]);
    assert!(
        unreasoned.len() == 1 && unreasoned[0].contains("no reason"),
        "{unreasoned:?}"
    );
    let converged = gate_parity_stale(
        "game",
        &fields,
        &duos,
        &[("seed", "seed")],
        &[("slowest_ms", "1v1's")],
        &duos_only,
    );
    assert!(
        converged.iter().any(|problem| problem.contains("on both lines")),
        "{converged:?}"
    );
}

/// The calls an `AI_CATCHES` entry may name: each counts or keeps the panic it is handed.
const AI_CATCH_CALLS: [&str; 3] = ["note_sim_panic(", "record_sim_panic(", "panic_message("];

/// (file under `crates/ai/src`, the `fn` holding its catches, how many, the call each handler makes, why).
const AI_CATCHES: &[(&str, &str, usize, &str, &str)] = &[
    (
        "decide.rs",
        "best_single_step",
        1,
        "note_sim_panic(",
        "a candidate whose step panics is skipped, counted on the decision's counter",
    ),
    (
        "decide.rs",
        "submitted",
        1,
        "note_sim_panic(",
        "a trial of the submitted action that panics is a refusal, counted (#1429)",
    ),
    (
        "decide.rs",
        "decide_checked",
        2,
        "note_sim_panic(",
        "a panic in the turn check or the plan is the fallback, counted (#7793)",
    ),
    (
        "duos.rs",
        "caught_pool_loss",
        1,
        "panic_message(",
        "the loss reads 0 and the message goes back to the caller, which reports it (B32, #1429)",
    ),
    (
        "duos.rs",
        "caught_passes",
        1,
        "panic_message(",
        "no pass, and the message goes back to the caller, which reports it (B32, #1429)",
    ),
    (
        "duos.rs",
        "ranked",
        1,
        "panic_message(",
        "cost order, and the message goes back to the caller as the ranking's panic",
    ),
    (
        "duos.rs",
        "best_step",
        1,
        "panic_message(",
        "the follow-up is skipped and its message kept in `panicked`",
    ),
    (
        "duos.rs",
        "duos_gate_game_capped",
        2,
        "panic_message(",
        "the AI or the policy that threw ends the game, its message kept as the game's `first_thrown`",
    ),
    (
        "duos.rs",
        "accept_or_replace",
        1,
        "panic_message(",
        "the reduce that threw is an `Err` carrying its message, which the gate game reports",
    ),
    (
        "evaluate.rs",
        "settled_raw",
        1,
        "note_sim_panic(",
        "a settle that panics reads as no state, counted on the counter",
    ),
    (
        "jlards_play.rs",
        "play_jlards_on_with_hook",
        2,
        "panic_message(",
        "the seat's move is replaced, its message kept in the game's `faults`, which fail the simulation (R10374003)",
    ),
    (
        "lethal.rs",
        "lethal_hint_counted",
        1,
        "note_sim_panic(",
        "the hint goes dark and the panic is counted on the tally (#7805)",
    ),
    (
        "match_.rs",
        "play_match_capped",
        2,
        "panic_message(",
        "a controller's or `reduce`'s panic ends the match as a `ThrownError` carrying its message",
    ),
    (
        "reply.rs",
        "reduce_for",
        1,
        "note_sim_panic(",
        "a reply step that panics is a failed step, counted",
    ),
    (
        "simulate.rs",
        "best_auto_answer",
        1,
        "note_sim_panic(",
        "an answer that panics is a failure, counted",
    ),
    (
        "simulate.rs",
        "own_prompt_answered",
        1,
        "note_sim_panic(",
        "a walk of the seat's own prompts that panics answers None, counted",
    ),
    (
        "simulate.rs",
        "simulate_answering",
        1,
        "note_sim_panic(",
        "a step that panics is a failed simulation, counted",
    ),
    (
        "sweep.rs",
        "play_sweep_game",
        2,
        "panic_message(",
        "a panic dealing or playing the game is one of the sweep's errors, its message kept",
    ),
    (
        "unstoppable.rs",
        "unstoppable_lethal_counted",
        1,
        "note_sim_panic(",
        "the concession check answers false and the panic is counted on the tally (#7920)",
    ),
];

/// `source` with comments, strings and char literals blanked to spaces, newlines kept.
fn ai_catch_blank(source: &str) -> Vec<char> {
    let chars: Vec<char> = source.chars().collect();
    let mut out = chars.clone();
    let ident = |c: char| c.is_alphanumeric() || c == '_';
    let wipe = |out: &mut Vec<char>, from: usize, to: usize| {
        for slot in out.iter_mut().take(to.min(chars.len())).skip(from) {
            if *slot != '\n' {
                *slot = ' ';
            }
        }
    };
    let at = |i: usize| chars.get(i).copied().unwrap_or('\0');
    let hashes = |i: usize| (i + 1..chars.len()).take_while(|&j| chars[j] == '#').count();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let starts = i == 0 || !ident(chars[i - 1]) || chars[i - 1] == 'b' && (i < 2 || !ident(chars[i - 2]));
        let end = if c == '/' && at(i + 1) == '/' {
            (i..chars.len())
                .find(|&j| chars[j] == '\n')
                .unwrap_or(chars.len())
        } else if c == '/' && at(i + 1) == '*' {
            let (mut j, mut depth) = (i + 2, 1);
            while j < chars.len() && depth > 0 {
                let pair = (chars[j], at(j + 1));
                depth = match pair {
                    ('/', '*') => depth + 1,
                    ('*', '/') => depth - 1,
                    _ => depth,
                };
                j += if matches!(pair, ('/', '*') | ('*', '/')) {
                    2
                } else {
                    1
                };
            }
            j
        } else if c == 'r' && starts && at(i + 1 + hashes(i)) == '"' {
            let hashes = hashes(i);
            let close: Vec<char> = std::iter::once('"')
                .chain(std::iter::repeat_n('#', hashes))
                .collect();
            let mut j = i + 2 + hashes;
            while j < chars.len() && chars[j..].get(..close.len()) != Some(&close[..]) {
                j += 1;
            }
            j + close.len()
        } else if c == '"' {
            let mut j = i + 1;
            while j < chars.len() && chars[j] != '"' {
                j += if chars[j] == '\\' { 2 } else { 1 };
            }
            j + 1
        } else if c == '\'' && starts && at(i + 1) == '\\' {
            (i + 3..chars.len())
                .find(|&j| chars[j] == '\'')
                .map_or(i + 1, |j| j + 1)
        } else if c == '\'' && starts && at(i + 2) == '\'' {
            i + 3
        } else {
            i += 1;
            continue;
        };
        wipe(&mut out, i, end);
        i = end.min(chars.len());
    }
    out
}

/// The index of each opening and closing delimiter's partner in blanked `code` (`{}`, `()`, `[]`).
fn ai_catch_partners(code: &[char]) -> BTreeMap<usize, usize> {
    let mut partners = BTreeMap::new();
    let mut open = Vec::new();
    for (i, c) in code.iter().enumerate() {
        match c {
            '{' | '(' | '[' => open.push(i),
            '}' | ')' | ']' => {
                if let Some(start) = open.pop() {
                    partners.insert(start, i);
                    partners.insert(i, start);
                }
            }
            _ => {}
        }
    }
    partners
}

fn ai_catch_word_at(code: &[char], at: usize, word: &str) -> bool {
    let ident = |c: &char| c.is_alphanumeric() || *c == '_';
    let len = word.chars().count();
    code.get(at..at + len)
        .is_some_and(|got| got.iter().copied().eq(word.chars()))
        && (at == 0 || !ident(&code[at - 1]))
        && code.get(at + len).is_none_or(|c| !ident(c))
}

fn ai_catch_skip_space(code: &[char], from: usize) -> usize {
    (from..code.len())
        .find(|&i| !code[i].is_whitespace())
        .unwrap_or(code.len())
}

fn ai_catch_ident(code: &[char], from: usize) -> String {
    code[from..]
        .iter()
        .take_while(|c| c.is_alphanumeric() || **c == '_')
        .collect()
}

/// Blanks each `#[cfg(test)]` module of blanked `code` (the attributes after it and its body included).
fn ai_catch_without_test_mods(code: &mut [char], partners: &BTreeMap<usize, usize>) {
    let attribute: Vec<char> = "#[cfg(test)]".chars().collect();
    let mut i = 0;
    while i < code.len() {
        if !code[i..].starts_with(&attribute) {
            i += 1;
            continue;
        }
        let mut at = ai_catch_skip_space(code, i + attribute.len());
        while code.get(at) == Some(&'#') && code.get(at + 1) == Some(&'[') {
            at = ai_catch_skip_space(
                code,
                partners.get(&(at + 1)).map_or(code.len(), |close| close + 1),
            );
        }
        if ai_catch_word_at(code, at, "mod") {
            let name = ai_catch_skip_space(code, at + 3);
            let body = ai_catch_skip_space(code, name + ai_catch_ident(code, name).len());
            if let Some(&close) = partners.get(&body).filter(|_| code.get(body) == Some(&'{')) {
                for slot in &mut code[i..=close] {
                    if *slot != '\n' {
                        *slot = ' ';
                    }
                }
                i = close;
            }
        }
        i += 1;
    }
}

/// The `fn`s of blanked `code` with a body: (name, its `{`, its `}`).
fn ai_catch_fns(code: &[char], partners: &BTreeMap<usize, usize>) -> Vec<(String, usize, usize)> {
    let mut fns = Vec::new();
    for at in (0..code.len()).filter(|&at| ai_catch_word_at(code, at, "fn")) {
        let name_at = ai_catch_skip_space(code, at + 2);
        let name = ai_catch_ident(code, name_at);
        if name.is_empty() {
            continue;
        }
        let mut j = name_at + name.len();
        while j < code.len() && code[j] != '{' && code[j] != ';' {
            j = if matches!(code[j], '(' | '[') {
                partners.get(&j).map_or(code.len(), |close| close + 1)
            } else {
                j + 1
            };
        }
        if let Some(&close) = partners.get(&j).filter(|_| code.get(j) == Some(&'{')) {
            fns.push((name, j, close));
        }
    }
    fns
}

/// One catch: its line, the `fn` holding it, and whether its handler names each of `AI_CATCH_CALLS`.
#[derive(Debug, PartialEq)]
struct AiCatch {
    line: usize,
    in_fn: String,
    calls: Vec<&'static str>,
}

/// The catches of `source` outside its `#[cfg(test)]` modules. A handler starts past the catch's call
/// and runs to the next catch or the close of the innermost block holding the catch; a block that is
/// itself the value of `let x = { … };` hands the catch's result on, so the handler runs past it.
fn ai_catch_sites(source: &str) -> Vec<AiCatch> {
    let mut code = ai_catch_blank(source);
    let partners = ai_catch_partners(&code);
    ai_catch_without_test_mods(&mut code, &partners);
    let fns = ai_catch_fns(&code, &partners);
    let starts: Vec<usize> = (0..code.len())
        .filter(|&at| ai_catch_word_at(&code, at, "catch_unwind"))
        .filter(|&at| {
            let next = ai_catch_skip_space(&code, at + "catch_unwind".len());
            code.get(next) == Some(&'(') || code[next..].starts_with(&[':', ':'])
        })
        .collect();
    let mut found = Vec::new();
    for (index, &start) in starts.iter().enumerate() {
        let open = (start..code.len())
            .find(|&j| code[j] == '(')
            .unwrap_or(code.len());
        let from = partners.get(&open).map_or(code.len(), |close| close + 1);
        let mut end = code.len();
        let mut depth = 0usize;
        let mut j = from;
        while j < code.len() {
            match code[j] {
                '{' => depth += 1,
                '}' if depth > 0 => depth -= 1,
                '}' => {
                    let opened = partners.get(&j).copied().unwrap_or(0);
                    let before = code[..opened].iter().rposition(|c| !c.is_whitespace());
                    let bound =
                        before.is_some_and(|b| code[b] == '=' && b > 0 && !"=!<>".contains(code[b - 1]));
                    if !(bound && code.get(ai_catch_skip_space(&code, j + 1)) == Some(&';')) {
                        end = j;
                        break;
                    }
                }
                _ => {}
            }
            j += 1;
        }
        let end = starts.get(index + 1).map_or(end, |&next| next.min(end));
        let handler = &code[from.min(end)..end];
        let in_fn = fns
            .iter()
            .filter(|(_, body, close)| *body < start && start < *close)
            .max_by_key(|(_, body, _)| *body)
            .map_or_else(String::new, |(name, _, _)| name.clone());
        found.push(AiCatch {
            line: code[..start].iter().filter(|c| **c == '\n').count() + 1,
            in_fn,
            calls: AI_CATCH_CALLS
                .into_iter()
                .filter(|call| {
                    (0..handler.len()).any(|at| {
                        ai_catch_word_at(handler, at, call.trim_end_matches('('))
                            && handler[at + call.len() - 1..].first() == Some(&'(')
                    })
                })
                .collect(),
        });
    }
    found
}

/// What `entries` miss on `files` ((path under `crates/ai/src`, source)): an unlisted or silent catch,
/// named `file:line: text`, an entry whose `fn` holds another number of catches, and a stale entry.
fn ai_catch_problems(files: &[(String, String)], entries: &[(&str, &str, usize, &str, &str)]) -> Vec<String> {
    let mut problems = Vec::new();
    let mut held: BTreeMap<(String, String), usize> = BTreeMap::new();
    for (file, source) in files {
        for site in ai_catch_sites(source) {
            let text = source.lines().nth(site.line - 1).unwrap_or("").trim();
            let named = format!("{file}:{}: {text}", site.line);
            let entry = entries
                .iter()
                .find(|(f, name, ..)| f == file && *name == site.in_fn);
            *held.entry((file.clone(), site.in_fn.clone())).or_default() += 1;
            match entry {
                None => problems.push(format!(
                    "{named}: no AI_CATCHES entry names `fn {}`; count what it swallows, then add one",
                    site.in_fn
                )),
                Some((.., call, _)) if !site.calls.contains(call) => {
                    problems.push(format!("{named}: its handler never calls `{call}`"));
                }
                Some(_) => {}
            }
        }
    }
    for (file, name, count, call, why) in entries {
        let found = held
            .get(&((*file).to_string(), (*name).to_string()))
            .copied()
            .unwrap_or(0);
        if found == 0 {
            problems.push(format!(
                "AI_CATCHES: `{file}` `fn {name}` holds no catch; drop the entry"
            ));
        } else if found != *count {
            problems.push(format!(
                "AI_CATCHES: `{file}` `fn {name}` holds {found} catches, not {count}"
            ));
        }
        if !AI_CATCH_CALLS.contains(call) || why.trim().is_empty() {
            problems.push(format!(
                "AI_CATCHES: `{file}` `fn {name}` names `{call}`: it must name one of {AI_CATCH_CALLS:?} and a reason"
            ));
        }
    }
    problems
}

fn ai_sources() -> Vec<(String, String)> {
    let root = repo().join("crates/ai/src");
    let mut paths = Vec::new();
    rust_sources(&root, &mut paths);
    paths.sort();
    paths
        .iter()
        .map(|path| {
            let file = path.strip_prefix(&root).unwrap_or(path);
            let file = file
                .components()
                .map(|part| part.as_os_str().to_string_lossy())
                .collect::<Vec<_>>()
                .join("/");
            let source = fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            (file, source)
        })
        .collect()
}

#[test]
fn ai_catches_every_catch_unwind_in_the_ai_counts_what_it_swallows() {
    let problems = ai_catch_problems(&ai_sources(), AI_CATCHES);
    assert!(
        problems.is_empty(),
        "AI catches that swallow a panic uncounted (#7920):\n{}",
        problems.join("\n")
    );
}

#[test]
fn ai_catches_the_scan_names_a_silent_catch_and_a_stale_entry() {
    let one = |text: &str| vec![("a.rs".to_string(), text.to_string())];
    let entry = |name, count, call| ("a.rs", name, count, call, "why");
    let site = |line, in_fn: &str, calls: Vec<&'static str>| AiCatch {
        line,
        in_fn: in_fn.to_string(),
        calls,
    };
    let (note, record, message) = (AI_CATCH_CALLS[0], AI_CATCH_CALLS[1], AI_CATCH_CALLS[2]);

    let files = ai_sources();
    let reply = &files
        .iter()
        .find(|(file, _)| file == "reply.rs")
        .expect("reply.rs")
        .1;
    let entries: Vec<_> = AI_CATCHES.iter().copied().filter(|e| e.0 == "reply.rs").collect();
    let sites = ai_catch_sites(reply);
    assert_eq!(sites.len(), 1, "{sites:?}");
    let reply_file = |text: &str| vec![("reply.rs".to_string(), text.to_string())];
    assert_eq!(
        ai_catch_problems(&reply_file(reply), &entries),
        Vec::<String>::new()
    );
    let caught_at: usize = reply.lines().take(sites[0].line).map(|line| line.len() + 1).sum();
    let counted_at = caught_at + reply[caught_at..].find(note).expect("reply.rs counts its catch");
    let silent = format!(
        "{}drop_the_count({}",
        &reply[..counted_at],
        &reply[counted_at + note.len()..]
    );
    let problems = ai_catch_problems(&reply_file(&silent), &entries);
    assert!(
        problems.len() == 1
            && problems[0].starts_with(&format!("reply.rs:{}: ", sites[0].line))
            && problems[0].ends_with(&format!("never calls `{note}`")),
        "{problems:?}"
    );

    let let_block = "fn f() {\n    let called = {\n        let x = 1;\n        catch_unwind(AssertUnwindSafe(|| g(x)))\n    };\n    if let Err(e) = called {\n        panic_message(e.as_ref());\n    }\n}\n";
    assert_eq!(ai_catch_sites(let_block), vec![site(4, "f", vec![message])]);
    let unbound = let_block.replace("    };\n", "    }\n");
    assert_eq!(ai_catch_sites(&unbound), vec![site(4, "f", vec![])]);

    let two = "fn f() {\n    match catch_unwind(AssertUnwindSafe(t)) {\n        Ok(_) => {}\n        Err(_) => return,\n    }\n    let o = catch_unwind(AssertUnwindSafe(p));\n    o.unwrap_or_else(|p| note_sim_panic(c, p.as_ref()));\n}\n";
    assert_eq!(
        ai_catch_sites(two),
        vec![site(2, "f", vec![]), site(6, "f", vec![note])]
    );
    let problems = ai_catch_problems(&one(two), &[entry("f", 2, note)]);
    assert!(
        problems.len() == 1 && problems[0].starts_with("a.rs:2: match catch_unwind("),
        "{problems:?}"
    );

    let inside = "fn f(a: [u8; 3]) -> bool {\n    let r = catch_unwind(AssertUnwindSafe(|| note_sim_panic(c, p)));\n    r.unwrap_or(false)\n}\n";
    assert_eq!(ai_catch_sites(inside), vec![site(2, "f", vec![])]);

    let lexed = "fn f<'x>(s: &'x str) {\n    let o = catch_unwind(AssertUnwindSafe(|| g()));\n    let b = '}';\n    let s = \"}} {index} note_sim_panic(\";\n    let r = r#\"} \"panic_message(\" }\"#;\n    // note_sim_panic(\n    /* } record_sim_panic( */\n    'outer: loop { break 'outer; }\n    o.unwrap_or_else(|p| record_sim_panic(&m))\n}\n";
    assert_eq!(ai_catch_sites(lexed), vec![site(2, "f", vec![record])]);
    let lexed_silent = lexed.replace("record_sim_panic(&m)", "false");
    assert_eq!(ai_catch_sites(&lexed_silent), vec![site(2, "f", vec![])]);

    let tests = "use std::panic::catch_unwind;\n#[cfg(test)]\nuse x::y;\nimpl S {\n    fn m(&self) -> i32 {\n        std::panic::catch_unwind(h).unwrap_or(0)\n    }\n}\n#[cfg(test)]\n#[expect(x, reason = \"y\")]\nmod tests {\n    fn t() { catch_unwind(f); }\n}\n";
    assert_eq!(ai_catch_sites(tests), vec![site(6, "m", vec![])]);

    let silent = "fn f() {\n    catch_unwind(AssertUnwindSafe(g)).unwrap_or(None);\n}\n";
    let problems = ai_catch_problems(&one(silent), &[]);
    assert!(
        problems.len() == 1 && problems[0].contains("a.rs:2: ") && problems[0].contains("names `fn f`"),
        "{problems:?}"
    );
    let problems = ai_catch_problems(&one(silent), &[entry("f", 1, note), entry("gone", 1, note)]);
    assert!(
        problems.len() == 2
            && problems[0].ends_with(&format!("never calls `{note}`"))
            && problems[1].contains("`fn gone` holds no catch"),
        "{problems:?}"
    );
    let problems = ai_catch_problems(&one(two), &[entry("f", 1, note)]);
    assert!(
        problems
            .iter()
            .any(|problem| problem.contains("holds 2 catches, not 1")),
        "{problems:?}"
    );
    let problems = ai_catch_problems(&one(let_block), &[entry("f", 1, "drop(")]);
    assert!(
        problems
            .iter()
            .any(|problem| problem.contains("must name one of")),
        "{problems:?}"
    );
}

/// #7930: the wire ids `format_table!` pins in `crates/engine/src/wire/catalog_types.rs`, one per
/// `Variant = "id"` row head, in order.
fn format_table_variants(source: &str) -> Vec<String> {
    let Some(table) = source.split("format_table![").nth(1) else {
        return Vec::new();
    };
    let table = table.split("];").next().unwrap_or("");
    table
        .lines()
        .filter_map(|line| {
            let (_, id) = line.split_once('=')?;
            let id = id.trim().strip_prefix('"')?;
            id.split_once('"').map(|(id, _)| id.to_string())
        })
        .collect()
}

/// #7930: the entries of `START_FIXTURE_LABELS` in `crates/tools/src/golden.rs`, in order.
fn start_fixture_labels(source: &str) -> Vec<String> {
    let Some(labels) = source.split("const START_FIXTURE_LABELS").nth(1) else {
        return Vec::new();
    };
    let Some(array) = labels.split("= [").nth(1) else {
        return Vec::new();
    };
    let array = array.split("];").next().unwrap_or("");
    array.split('"').skip(1).step_by(2).map(str::to_string).collect()
}

/// #7930: the `label:` of each `START_FIXTURES` row in `crates/tools/tests/golden.rs`, in order.
fn start_fixture_rows(source: &str) -> Vec<String> {
    let Some(rows) = source.split("const START_FIXTURES").nth(1) else {
        return Vec::new();
    };
    let Some(array) = rows.split("= [").nth(1) else {
        return Vec::new();
    };
    let array = array.split("];").next().unwrap_or("");
    array
        .lines()
        .filter_map(|line| {
            let (_, label) = line.split_once("label:")?;
            let label = label.trim().strip_prefix('"')?;
            label.split_once('"').map(|(label, _)| label.to_string())
        })
        .collect()
}

/// #7930: each format the golden fixtures do not pin exactly once. A format with no
/// `START_FIXTURE_LABELS` entry or no `START_FIXTURES` row runs daily with no golden pin, as Core
/// did; one wired twice folds twice.
fn format_coverage_gaps(formats: &[&str], labels: &[&str], rows: &[&str]) -> Vec<String> {
    let mut gaps = Vec::new();
    for name in formats.iter().copied() {
        let held = |list: &[&str]| list.iter().copied().filter(|entry| *entry == name).count();
        match held(labels) {
            1 => {}
            0 => gaps.push(format!(
                "format `{name}` holds no entry in `START_FIXTURE_LABELS` (crates/tools/src/golden.rs), so its games run with no golden pin (#7930)"
            )),
            n => gaps.push(format!(
                "format `{name}` holds {n} entries in `START_FIXTURE_LABELS` (crates/tools/src/golden.rs), not one (#7930)"
            )),
        }
        match held(rows) {
            1 => {}
            0 => gaps.push(format!(
                "format `{name}` holds no row in `START_FIXTURES` (crates/tools/tests/golden.rs), so its games run with no golden pin (#7930)"
            )),
            n => gaps.push(format!(
                "format `{name}` holds {n} rows in `START_FIXTURES` (crates/tools/tests/golden.rs), not one (#7930)"
            )),
        }
    }
    gaps
}

#[test]
fn every_format_holds_one_start_fixture_label_and_one_start_fixture_row() {
    let catalog = fs::read_to_string(repo().join("crates/engine/src/wire/catalog_types.rs"))
        .expect("crates/engine/src/wire/catalog_types.rs");
    let golden =
        fs::read_to_string(repo().join("crates/tools/src/golden.rs")).expect("crates/tools/src/golden.rs");
    let tests = fs::read_to_string(repo().join("crates/tools/tests/golden.rs"))
        .expect("crates/tools/tests/golden.rs");
    let formats = format_table_variants(&catalog);
    assert!(
        !formats.is_empty(),
        "the format table moved out of `format_table![...]` in crates/engine/src/wire/catalog_types.rs: update `format_table_variants`"
    );
    let labels = start_fixture_labels(&golden);
    let rows = start_fixture_rows(&tests);
    let formats: Vec<&str> = formats.iter().map(String::as_str).collect();
    let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
    let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
    let gaps = format_coverage_gaps(&formats, &labels, &rows);
    assert!(
        gaps.is_empty(),
        "a format with no golden fixture: each `Format::ALL` variant holds one `START_FIXTURE_LABELS` entry and one `START_FIXTURES` row (#7930): {gaps:#?}"
    );
}

#[test]
fn the_format_coverage_scan_finds_each_gap() {
    let table = "\
format_table![
    Core = \"core\" { name: \"Core\", sets: [Core] },
    Classic = \"classic\" { name: \"Classic\", sets: [Core, Classic, ClassicPlus] },
];
";
    assert_eq!(format_table_variants(table), ["core", "classic"]);
    assert!(format_table_variants("no table here").is_empty());
    let labels = "\
const START_FIXTURE_LABELS: [&str; 2] = [
    \"core\",
    \"classic\",
];
";
    assert_eq!(start_fixture_labels(labels), ["core", "classic"]);
    let rows = "\
const START_FIXTURES: [StartFixture; 2] = [
    StartFixture {
        label: \"core\",
        flags: &[\"--format\", \"core\"],
    },
    StartFixture {
        label: \"classic\",
        flags: &[\"--format\", \"classic\", \"--core\"],
    },
];
";
    assert_eq!(start_fixture_rows(rows), ["core", "classic"]);
    let formats = ["core", "classic"];
    let wired = ["core", "classic"];
    assert!(format_coverage_gaps(&formats, &wired, &wired).is_empty());
    let gaps = format_coverage_gaps(&formats, &["classic"], &wired);
    assert_eq!(gaps.len(), 1, "{gaps:?}");
    assert!(
        gaps[0].contains("`core`") && gaps[0].contains("START_FIXTURE_LABELS"),
        "{gaps:?}"
    );
    let gaps = format_coverage_gaps(&formats, &wired, &["classic"]);
    assert_eq!(gaps.len(), 1, "{gaps:?}");
    assert!(
        gaps[0].contains("`core`") && gaps[0].contains("START_FIXTURES"),
        "{gaps:?}"
    );
    let gaps = format_coverage_gaps(&["core", "fifth"], &["core"], &["core"]);
    assert_eq!(gaps.len(), 2, "{gaps:?}");
    assert!(gaps.iter().all(|gap| gap.contains("`fifth`")), "{gaps:?}");
    let gaps = format_coverage_gaps(&["core"], &["core", "core"], &["core"]);
    assert_eq!(gaps.len(), 1, "{gaps:?}");
    assert!(gaps[0].contains("not one"), "{gaps:?}");
}

/// #8559: each `fn with_drawn_<shape>(` in `crates/tools/src/fuzz.rs`, in order.
fn drawn_gate_shapes(source: &str) -> Vec<String> {
    source
        .split("fn with_drawn_")
        .skip(1)
        .filter_map(|rest| rest.split_once('(').map(|(shape, _)| shape.to_string()))
        .filter(|shape| !shape.is_empty() && shape.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '_'))
        .collect()
}

/// #8559: `GATE_SHAPE_FIXTURES`' rows in `crates/tools/src/golden.rs`: each shape and its fixtures' labels.
fn gate_shape_rows(source: &str) -> Vec<(String, Vec<String>)> {
    let Some(table) = source.split("const GATE_SHAPE_FIXTURES").nth(1) else {
        return Vec::new();
    };
    let Some(array) = table.split("= [").nth(1) else {
        return Vec::new();
    };
    // rustfmt breaks a long row's tuple over lines, its `]` and `)` apart.
    let array: String = array
        .split("];")
        .next()
        .unwrap_or("")
        .split_whitespace()
        .collect();
    array
        .replace("],),", "]),")
        .split("]),")
        .filter_map(|row| {
            let mut quoted = row.split('"').skip(1).step_by(2).map(str::to_string);
            let shape = quoted.next()?;
            Some((shape, quoted.collect()))
        })
        .collect()
}

/// #8559: the labels `golden check` prints: `report_fixture("<label>"`, `START_FIXTURE_LABELS` and
/// `("<label>", check_…)`.
fn golden_check_labels(source: &str) -> Vec<String> {
    let mut labels: Vec<String> = source
        .split("report_fixture(\"")
        .skip(1)
        .filter_map(|rest| rest.split_once('"').map(|(label, _)| label.to_string()))
        .collect();
    labels.extend(start_fixture_labels(source));
    labels.extend(source.split("(\"").skip(1).filter_map(|rest| {
        let (label, after) = rest.split_once('"')?;
        after
            .trim_start()
            .strip_prefix(',')?
            .trim_start()
            .starts_with("check_")
            .then(|| label.to_string())
    }));
    labels
}

/// #8559: the gate shapes that come from no `with_drawn_*`: the Duos and Jlards waves.
const UNDRAWN_GATE_SHAPES: [&str; 2] = ["duos", "jlards"];

/// #8559: each gate shape without exactly one row, each row for no shape, naming no fixture, or naming one
/// `golden check` does not fold or `crates/tools/tests/golden.rs` does not assert.
fn gate_shape_gaps(
    drawn: &[&str],
    rows: &[(String, Vec<String>)],
    checked: &[&str],
    tests: &str,
) -> Vec<String> {
    let mut gaps = Vec::new();
    let played: Vec<&str> = drawn.iter().chain(UNDRAWN_GATE_SHAPES.iter()).copied().collect();
    for shape in &played {
        match rows.iter().filter(|(row, _)| row == shape).count() {
            1 => {}
            0 => gaps.push(format!(
                "the gate plays shape `{shape}` but `GATE_SHAPE_FIXTURES` (crates/tools/src/golden.rs) holds no row for it, so it runs with no golden pin (#8559)"
            )),
            n => gaps.push(format!(
                "shape `{shape}` holds {n} rows in `GATE_SHAPE_FIXTURES` (crates/tools/src/golden.rs), not one (#8559)"
            )),
        }
    }
    for (shape, labels) in rows {
        if !played.contains(&shape.as_str()) {
            gaps.push(format!(
                "`GATE_SHAPE_FIXTURES` names shape `{shape}`, which no `fn with_drawn_{shape}` in crates/tools/src/fuzz.rs draws (#8559)"
            ));
        }
        if labels.is_empty() {
            gaps.push(format!(
                "shape `{shape}` names no fixture in `GATE_SHAPE_FIXTURES` (#8559)"
            ));
        }
        for label in labels {
            if !checked.contains(&label.as_str()) {
                gaps.push(format!(
                    "shape `{shape}`'s fixture `{label}` is not one `golden check` folds (crates/tools/src/golden.rs) (#8559)"
                ));
            }
            let row = format!("label: \"{label}\"");
            let line = format!("\"{label} fixture: folds to");
            if !tests.contains(&row) && !tests.contains(&line) {
                gaps.push(format!(
                    "shape `{shape}`'s fixture `{label}` is asserted by no test in crates/tools/tests/golden.rs (#8559)"
                ));
            }
        }
    }
    gaps
}

#[test]
fn every_gate_shape_holds_a_golden_fixture() {
    let fuzz = fs::read_to_string(repo().join("crates/tools/src/fuzz.rs")).expect("crates/tools/src/fuzz.rs");
    let golden =
        fs::read_to_string(repo().join("crates/tools/src/golden.rs")).expect("crates/tools/src/golden.rs");
    let tests = fs::read_to_string(repo().join("crates/tools/tests/golden.rs"))
        .expect("crates/tools/tests/golden.rs");
    let drawn = drawn_gate_shapes(&fuzz);
    assert!(
        drawn.len() >= 3,
        "the gate's `GameSetup::with_drawn_*` draws moved out of crates/tools/src/fuzz.rs: update `drawn_gate_shapes` ({drawn:?})"
    );
    let rows = gate_shape_rows(&golden);
    assert!(
        !rows.is_empty(),
        "`GATE_SHAPE_FIXTURES` moved out of crates/tools/src/golden.rs: update `gate_shape_rows`"
    );
    let checked = golden_check_labels(&golden);
    let drawn: Vec<&str> = drawn.iter().map(String::as_str).collect();
    let checked: Vec<&str> = checked.iter().map(String::as_str).collect();
    let gaps = gate_shape_gaps(&drawn, &rows, &checked, &tests);
    assert!(
        gaps.is_empty(),
        "a fuzz gate shape with no golden fixture: each `with_drawn_*`, the Duos wave and the Jlards wave hold one `GATE_SHAPE_FIXTURES` row naming fixtures `golden check` folds and a test asserts (#8559): {gaps:#?}"
    );
}

#[test]
fn the_gate_shape_scan_finds_each_gap() {
    let fuzz = "\
    fn with_drawn_start(self) -> GameSetup {
    fn with_drawn_endings(self) -> GameSetup {
    // a with_drawn_ in a comment names no fn
";
    assert_eq!(drawn_gate_shapes(fuzz), ["start", "endings"]);
    let golden = "\
const GATE_SHAPE_FIXTURES: [(&str, &[&str]); 4] = [
    (
        \"start\",
        &[\"dealt\", \"run-start\"],
    ),
    (\"endings\", &[\"endings\"]),
    (\"duos\", &[\"duos\"]),
    (\"jlards\", &[\"jlards\"]),
];
const START_FIXTURE_LABELS: [&str; 1] = [
    \"dealt\",
];
fn check_shape_fixtures() -> [(&'static str, Result<String, String>); 2] {
    [(\"endings\", check_endings()), (\"jlards\", check_jlards())]
}
    report_fixture(\"duos\", &duos);
    report_fixture(\"run-start\", &run_start);
";
    let rows = gate_shape_rows(golden);
    assert_eq!(rows.len(), 4, "{rows:?}");
    assert_eq!(
        rows[0],
        (
            "start".to_string(),
            vec!["dealt".to_string(), "run-start".to_string()]
        )
    );
    let mut checked = golden_check_labels(golden);
    checked.sort();
    assert_eq!(checked, ["dealt", "duos", "endings", "jlards", "run-start"]);
    let checked: Vec<&str> = checked.iter().map(String::as_str).collect();
    let tests = "\
        label: \"dealt\",
        \"run-start fixture: folds to {RUN_START_HASH}\"
        \"endings fixture: folds to {ENDINGS_HASH}\"
        \"duos fixture: folds to {DUOS_HASH}\"
        \"jlards fixture: folds to {JLARDS_HASH}\"
";
    let drawn = ["start", "endings"];
    assert!(gate_shape_gaps(&drawn, &rows, &checked, tests).is_empty());
    let gaps = gate_shape_gaps(&["start", "endings", "weather"], &rows, &checked, tests);
    assert_eq!(gaps.len(), 1, "{gaps:?}");
    assert!(
        gaps[0].contains("`weather`") && gaps[0].contains("no row"),
        "{gaps:?}"
    );
    // A draw removed while its row stays.
    let gaps = gate_shape_gaps(&["start"], &rows, &checked, tests);
    assert_eq!(gaps.len(), 1, "{gaps:?}");
    assert!(
        gaps[0].contains("`endings`") && gaps[0].contains("no `fn with_drawn_endings`"),
        "{gaps:?}"
    );
    let gaps = gate_shape_gaps(&drawn, &rows[..2], &checked, tests);
    assert_eq!(gaps.len(), 2, "{gaps:?}");
    assert!(gaps[0].contains("`duos`"), "{gaps:?}");
    assert!(gaps[1].contains("`jlards`"), "{gaps:?}");
    let gaps = gate_shape_gaps(&drawn, &rows[..3], &checked, tests);
    assert_eq!(gaps.len(), 1, "{gaps:?}");
    assert!(gaps[0].contains("`jlards`"), "{gaps:?}");
    let gaps = gate_shape_gaps(&drawn, &rows, &["dealt", "duos", "jlards", "run-start"], tests);
    assert_eq!(gaps.len(), 1, "{gaps:?}");
    assert!(
        gaps[0].contains("`endings`") && gaps[0].contains("golden check"),
        "{gaps:?}"
    );
    let gaps = gate_shape_gaps(&drawn, &rows, &checked, "label: \"dealt\",");
    assert_eq!(gaps.len(), 4, "{gaps:?}");
    assert!(gaps.iter().all(|gap| gap.contains("no test")), "{gaps:?}");
    let bare = vec![
        ("start".to_string(), Vec::new()),
        ("endings".to_string(), vec!["endings".to_string()]),
        ("endings".to_string(), vec!["endings".to_string()]),
        ("duos".to_string(), vec!["duos".to_string()]),
        ("jlards".to_string(), vec!["jlards".to_string()]),
    ];
    let gaps = gate_shape_gaps(&drawn, &bare, &checked, tests);
    assert_eq!(gaps.len(), 2, "{gaps:?}");
    assert!(
        gaps.iter().any(|gap| gap.contains("names no fixture")),
        "{gaps:?}"
    );
    assert!(gaps.iter().any(|gap| gap.contains("2 rows")), "{gaps:?}");
}

/// Whether `statement` passes a non-literal path to a singular `.arg(`: the arena `--out`
/// (`agent.rs`'s `zero_skill_hashes` passes `out: &Path`), beyond the literal args a one-shot
/// `support::jackioh` call takes. A `//` comment aside.
fn oneshot_has_extra_path_arg(statement: &str) -> bool {
    let mut tail = statement;
    while let Some(found) = tail.find(".arg(") {
        let arg = &tail[found + ".arg(".len()..];
        let mut depth = 1_usize;
        let mut end = arg.len();
        for (index, ch) in arg.char_indices() {
            if ch == '(' {
                depth += 1;
            } else if ch == ')' {
                depth -= 1;
                if depth == 0 {
                    end = index;
                    break;
                }
            }
        }
        if !arg[..end].trim_start().starts_with('"') {
            return true;
        }
        tail = &arg[end..];
    }
    false
}

/// The exact custom one-shot `Command::new(BIN)` drivers the scan excuses, as
/// (repo-relative path, enclosing `fn`): line numbers shift, so the key is the site, not
/// the line (#8103). A genuinely new driver shape adds one entry here with its reason;
/// anything else carrying piped stdin, `.env(` or an extra path `.arg(` fails until it
/// joins this list (CLAUDE.md rule 15).
const ONESHOT_ALLOWLIST: &[(&str, &str)] = &[
    // Piped-stdin children.
    ("crates/tools/tests/agent.rs", "spawn_agent"),
    ("crates/tools/tests/replay.rs", "replay"),
    ("crates/tools/tests/replay_check.rs", "replay_check"),
    // An extra root path plus `GIT_TERMINAL_PROMPT`: one statement, so one entry.
    ("crates/tools/tests/changed_cards.rs", "changed_cards_json"),
    // Stall, heartbeat and thread environments, driven from a closure inside this test.
    (
        "crates/tools/tests/fuzz_json.rs",
        "fuzz_json_stalled_wave_names_the_seed_and_exits_1",
    ),
    // An extra path for the arena `--out`.
    ("crates/tools/tests/agent.rs", "zero_skill_hashes"),
];

/// The nearest preceding `fn <name>` item before `before` (a `//`-stripped file
/// prefix ending at a `Command::new(BIN)` line): the enclosing function, which is what
/// makes a driver inside a closure (the `fuzz_json.rs` stalled wave's `stalled` closure
/// inside its test) matchable without parsing closures. Empty when no `fn` precedes it.
fn oneshot_enclosing_fn(before: &str) -> &str {
    let bytes = before.as_bytes();
    let mut last: Option<(usize, usize)> = None;
    let mut index = 0;
    while index + 3 <= bytes.len() {
        let is_fn = before[index..].starts_with("fn ")
            && (index == 0 || !(bytes[index - 1].is_ascii_alphanumeric() || bytes[index - 1] == b'_'));
        if is_fn {
            let rest = &before[index + 3..];
            let len = rest
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .unwrap_or(rest.len());
            if len > 0 {
                last = Some((index, len));
            }
            index += 3;
        } else {
            index += before[index..].chars().next().map_or(1, |c| c.len_utf8());
        }
    }
    match last {
        Some((start, len)) => &before[start + 3..start + 3 + len],
        None => "",
    }
}

/// Every one-shot `Command::new(BIN)` driver in the small binary-driving tests that the
/// shared runner does not cover, as `<path>:<line>` of its `Command::new(BIN)` line
/// (#8030, #8103): a statement to the next `;` that either could call the shared
/// `support::jackioh` runner (no piped stdin, no `.env(`, no extra path `.arg(`), or
/// carries one of those three custom shapes without an allowlist entry naming its
/// (file, enclosing `fn`). `support.rs` says each binary-driving test file includes the
/// shared module instead of carrying its own copies, so a `Command::new(BIN)` statement
/// in a file without `#[path = "support.rs"]` fails too: the next custom plumbing lands
/// in the helper or the allowlist, never in a third copy. Only `support.rs` (the shared
/// runner's definition, not a copy) is carved out by name.
fn oneshot_plain_drivers(path: &str, text: &str) -> Vec<String> {
    if Path::new(path)
        .file_name()
        .is_some_and(|name| name == "support.rs")
    {
        return Vec::new();
    }
    let has_marker = text.contains("#[path = \"support.rs\"]");
    let code: Vec<&str> = text
        .lines()
        .map(|line| line.split("//").next().unwrap_or(""))
        .collect();
    let joined = code.join("\n");
    const MARK: &str = "Command::new(BIN)";
    let mut drivers = Vec::new();
    let mut search = 0;
    while let Some(found) = joined[search..].find(MARK) {
        let start = search + found;
        let end = joined[start..]
            .find(';')
            .map_or(joined.len(), |semi| start + semi);
        let statement = &joined[start..end];
        search = end;
        let enclosing = oneshot_enclosing_fn(&joined[..start]);
        let custom = {
            let piped_stdin =
                statement.contains(".stdin(") && (statement.contains("piped") || statement.contains("Stdio"));
            piped_stdin || statement.contains(".env(") || oneshot_has_extra_path_arg(statement)
        };
        if custom && has_marker && ONESHOT_ALLOWLIST.contains(&(path, enclosing)) {
            continue;
        }
        let line = joined[..start].matches('\n').count() + 1;
        drivers.push(format!("{path}:{line}"));
    }
    drivers
}

#[test]
fn oneshot_each_plain_driver_uses_the_shared_runner() {
    let root = repo();
    let mut files = Vec::new();
    rust_sources(&root.join("crates/tools/tests"), &mut files);
    assert!(!files.is_empty(), "no test files found under crates/tools/tests");
    let mut drivers = Vec::new();
    for file in &files {
        let text = fs::read_to_string(file).unwrap_or_default();
        let path = file.strip_prefix(&root).unwrap_or(file).display().to_string();
        drivers.extend(oneshot_plain_drivers(&path, &text));
    }
    drivers.sort();
    assert!(
        drivers.is_empty(),
        "a one-shot `Command::new(BIN)` driver outside the shared runner (#8030, #8103): each binary-driving test file includes the shared module so the next change to that plumbing lands in one place; a genuinely new driver shape adds one allowlist entry (file, enclosing `fn`, reason) to `ONESHOT_ALLOWLIST`: {drivers:?}"
    );
}

#[test]
fn oneshot_the_scan_flags_a_plain_driver_and_passes_each_carve_out() {
    let module = "#[path = \"support.rs\"]\nmod support;\nuse support::BIN;\n";
    let plain = format!(
        "{module}#[test]\nfn planted() {{\n    let output = Command::new(BIN)\n        .args([\"fuzz\", \"--daily\", \"1/1\"])\n        .output()\n        .expect(\"jackioh runs\");\n}}\n"
    );
    // A custom shape outside the allowlist: an extra path `.arg(` in a new location.
    let unlisted_path_arg = format!(
        "{module}fn planted_extra(out: &std::path::Path) {{\n    let output = Command::new(BIN)\n        .args([\"arena\", \"--a\", \"self\"])\n        .arg(out)\n        .output()\n        .expect(\"jackioh runs\");\n}}\n"
    );
    // A `BIN` driver in a file that never adopted the shared module.
    let marker_less = "fn driving_without_support() {\n    let output = Command::new(BIN)\n        .args([\"fuzz\", \"--daily\", \"1/1\"])\n        .output()\n        .expect(\"jackioh runs\");\n}\n";
    let failing = [
        ("crates/tools/tests/fuzz_daily.rs", plain.as_str()),
        ("crates/tools/tests/fuzz_daily.rs", unlisted_path_arg.as_str()),
        ("crates/tools/tests/think.rs", marker_less),
    ];
    let mut drivers = Vec::new();
    for (path, text) in &failing {
        drivers.extend(oneshot_plain_drivers(path, text));
    }
    drivers.sort();
    assert_eq!(
        drivers,
        [
            "crates/tools/tests/fuzz_daily.rs:5",
            "crates/tools/tests/fuzz_daily.rs:6",
            "crates/tools/tests/think.rs:2",
        ],
        "the scan flags the planted plain driver, the planted extra-path driver outside the allowlist, and the marker-less `BIN` driver: {drivers:?}"
    );

    // Each of the six allowlisted sites passes unchanged, with the shared-module marker
    // present and its exact (file, enclosing `fn`).
    let spawn = format!(
        "{module}fn spawn_agent() -> Session {{\n    let mut child = Command::new(BIN)\n        .arg(\"agent\")\n        .stdin(Stdio::piped())\n        .stdout(Stdio::piped())\n        .spawn()\n        .expect(\"start `jackioh agent`\");\n}}\n"
    );
    let replay = format!(
        "{module}fn replay(stdin: &str) -> Output {{\n    let mut child = Command::new(BIN)\n        .arg(\"replay\")\n        .stdin(Stdio::piped())\n        .stdout(Stdio::piped())\n        .spawn()\n        .expect(\"start `jackioh replay`\");\n}}\n"
    );
    let replay_check = format!(
        "{module}fn replay_check(stdin: &str) -> Output {{\n    let mut child = Command::new(BIN)\n        .arg(\"replay-check\")\n        .stdin(Stdio::piped())\n        .stdout(Stdio::piped())\n        .spawn()\n        .expect(\"start `jackioh replay-check`\");\n}}\n"
    );
    let changed_cards = format!(
        "{module}fn changed_cards_json(root: &Path) -> Map<String, Value> {{\n    let output = Command::new(BIN)\n        .args([\"changed-cards\", \"--json\", \"--root\"])\n        .arg(root)\n        .env(\"GIT_TERMINAL_PROMPT\", \"0\")\n        .output()\n        .expect(\"jackioh runs\");\n}}\n"
    );
    let stalled = format!(
        "{module}fn fuzz_json_stalled_wave_names_the_seed_and_exits_1() {{\n    let stalled = || {{\n        let output: Output = Command::new(BIN)\n            .args([\"fuzz\", \"--from\", \"1\"])\n            .env(\"JACKIOH_SEED_STALL_BOUND_SECS\", \"0\")\n            .env(\"JACKIOH_SEED_HEARTBEAT_SECS\", \"0.01\")\n            .env(\"RAYON_NUM_THREADS\", \"2\")\n            .output()\n            .expect(\"jackioh runs\");\n    }};\n}}\n"
    );
    let hashes = format!(
        "{module}fn zero_skill_hashes(b: &str, out: &std::path::Path) -> Vec<Value> {{\n    let output = Command::new(BIN)\n        .args([\"arena\", \"--a\", \"self\", \"--b\", b])\n        .arg(out)\n        .output()\n        .expect(\"run `jackioh arena`\");\n}}\n"
    );
    let allowed = [
        ("crates/tools/tests/agent.rs", spawn.as_str()),
        ("crates/tools/tests/replay.rs", replay.as_str()),
        ("crates/tools/tests/replay_check.rs", replay_check.as_str()),
        ("crates/tools/tests/changed_cards.rs", changed_cards.as_str()),
        ("crates/tools/tests/fuzz_json.rs", stalled.as_str()),
        ("crates/tools/tests/agent.rs", hashes.as_str()),
    ];
    for (path, text) in &allowed {
        let drivers = oneshot_plain_drivers(path, text);
        assert!(
            drivers.is_empty(),
            "the allowlisted site `{path}` passes unchanged: {drivers:?}"
        );
    }

    assert!(oneshot_plain_drivers("crates/tools/tests/support.rs", &plain).is_empty());
}

/// The pin comments' drift (#8652, follow-up to #8639): `cypress.config.ts` once gave Chrome 155's
/// network-service crash as the reason `chrome` is pinned after the pin had moved to 158 and 159.
/// Each `setupNodeEvents` block above a `pinChrome(` call must name every major
/// `e2e/support/chrome-pin.ts` lists in `BROKEN_CHROME_MAJORS` as `Chrome <major>`, and no other
/// major, so the reasons move with the list. The pinned milestone never matches: the comments write
/// it `Chrome for Testing <milestone>`, without `Chrome <major>`.
fn broken_chrome_majors(pin_source: &str) -> Vec<u32> {
    let decl = pin_source
        .find("BROKEN_CHROME_MAJORS")
        .expect("chrome-pin.ts declares BROKEN_CHROME_MAJORS");
    let assigned = &pin_source[decl..];
    let assigned = &assigned[assigned
        .find('=')
        .expect("BROKEN_CHROME_MAJORS assigns its majors")
        + 1..];
    let listed = assigned
        .trim_start()
        .strip_prefix('[')
        .expect("BROKEN_CHROME_MAJORS lists its majors in [...]");
    let close = listed.find(']').expect("BROKEN_CHROME_MAJORS closes its list");
    listed[..close]
        .split(',')
        .map(|entry| {
            entry
                .trim()
                .parse::<u32>()
                .expect("each BROKEN_CHROME_MAJORS entry is a major")
        })
        .collect()
}

/// The `//` comment lines sitting directly above each `pinChrome(` call in `config`, in file order.
fn chrome_pin_comment_blocks(config: &str) -> Vec<String> {
    let lines: Vec<&str> = config.lines().collect();
    let mut blocks = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        if !line.contains("pinChrome(") {
            continue;
        }
        let mut block = Vec::new();
        let mut at = index;
        while at > 0 {
            at -= 1;
            let trimmed = lines[at].trim_start();
            if !trimmed.starts_with("//") {
                break;
            }
            block.push(trimmed);
        }
        block.reverse();
        blocks.push(block.join("\n"));
    }
    blocks
}

/// The majors a pin comment gives as pin reasons: each `Chrome <three-digit major>` it names.
fn chrome_pin_named_majors(block: &str) -> Vec<u32> {
    let mut named = Vec::new();
    let mut search = 0;
    while let Some(found) = block[search..].find("Chrome ") {
        let rest = &block[search + found + "Chrome ".len()..];
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        if digits.len() == 3
            && let Ok(major) = digits.parse::<u32>()
            && !named.contains(&major)
        {
            named.push(major);
        }
        search += found + "Chrome ".len();
    }
    named.sort_unstable();
    named
}

/// Every way `config`'s pin comments disagree with `broken`: the wrong block count, a listed major a
/// block does not name, or a major a block names that the list does not hold.
fn chrome_pin_comment_problems(config: &str, broken: &[u32]) -> Vec<String> {
    let mut want = broken.to_vec();
    want.sort_unstable();
    let mut problems = Vec::new();
    let blocks = chrome_pin_comment_blocks(config);
    if blocks.len() != 2 {
        problems.push(format!(
            "found {} `pinChrome(` pin comments, want 2 (the e2e and component `setupNodeEvents` blocks)",
            blocks.len()
        ));
    }
    for (n, block) in blocks.iter().enumerate() {
        let named = chrome_pin_named_majors(block);
        if named != want {
            problems.push(format!(
                "pin comment {} names Chrome majors {named:?} as pin reasons, but BROKEN_CHROME_MAJORS is {want:?}",
                n + 1
            ));
        }
    }
    problems
}

#[test]
fn e2e_chrome_pin_comments_name_every_broken_major() {
    let root = repo();
    let pin_source = fs::read_to_string(root.join("e2e/support/chrome-pin.ts")).expect("chrome-pin.ts");
    let broken = broken_chrome_majors(&pin_source);
    let config = fs::read_to_string(root.join("e2e/cypress.config.ts")).expect("cypress.config.ts");
    let problems = chrome_pin_comment_problems(&config, &broken);
    assert!(
        problems.is_empty(),
        "the pin comments drifted from BROKEN_CHROME_MAJORS (#8652): {problems:?}"
    );
}

#[test]
fn e2e_chrome_pin_comment_scan_finds_a_stale_wording_and_passes_a_true_one() {
    let broken = broken_chrome_majors("export const BROKEN_CHROME_MAJORS: readonly number[] = [158, 159];\n");
    assert_eq!(broken.as_slice(), [158, 159]);
    // The pre-#8652 wording: 155 given as a reason, 159 missing, in both blocks.
    let stale = "      // Chrome 155's network service dies under Cypress's DevTools interception and Chrome 158 fails every spec\n\
        // at its start, so on CI `chrome` is Chrome for Testing 154 (support/chrome-pin.ts).\n\
        config.browsers = await pinChrome(config.browsers, root);\n\
        // Same Chrome 155 network-service crash as the e2e block above: component specs fetch\n\
        // Vite modules through the same DevTools interception, and Chrome 158 fails them at their start\n\
        // the same way, so `chrome` is pinned the same way (support/chrome-pin.ts).\n\
        config.browsers = await pinChrome(config.browsers, root);\n";
    let problems = chrome_pin_comment_problems(stale, &broken);
    assert_eq!(
        problems.len(),
        2,
        "the stale wording names 155 and misses 159 in both blocks: {problems:?}"
    );
    // The #8652 wording: 158 and 159 as the reasons, 155 gone, the milestone untouched.
    let fresh = "      // Chrome 158 and Chrome 159 fail every spec at their start under Cypress's DevTools interception,\n\
        // so on CI `chrome` is Chrome for Testing 154 (support/chrome-pin.ts).\n\
        config.browsers = await pinChrome(config.browsers, root);\n\
        // Same Chrome 158 and Chrome 159 failure as the e2e block above: component specs fetch\n\
        // Vite modules through the same DevTools interception and fail at their start\n\
        // the same way, so `chrome` is pinned the same way (support/chrome-pin.ts).\n\
        config.browsers = await pinChrome(config.browsers, root);\n";
    assert!(
        chrome_pin_comment_problems(fresh, &broken).is_empty(),
        "the #8652 wording names exactly the listed majors"
    );
    // A config that lost a pin block says so, rather than passing on the one that is left.
    assert_eq!(
        chrome_pin_comment_problems("config.browsers = browsers;\n", &broken).len(),
        1
    );
}

/// R9023000: what a card script names to read a record of earlier events, beside the reads
/// `recursion_log.rs` offers: the engine's other reads, the effects that read one.
const RECORD_READS: &[&str] = &[
    "played_this_game_from_set",
    "played_this_game_with_tag",
    "played_ids_this_turn",
    "face_up_play_before",
    "last_face_up_played",
    "last_spell_played",
    "last_played_rank",
    "mana_discounted_this_game",
    "different_costs_played",
    "books_played",
    "subdued_count",
    "launch_count",
    "turns_started_of",
    "add_play_copies",
    "summon_played_copies",
    "summon_from_deaths",
    "cast_last_played",
    "snapshot_side",
    "RankMemory",
    "remembers",
];
/// R7760030, R5865401: Mighty's terms that count a record, on the line that sets the `mighty` flag.
const MIGHTY_RECORDS: [&str; 2] = ["\"books\":", "\"unlucky\":"];
const RECURSION_LOG: &str = "crates/engine/src/recursion_log.rs";
const PREVIEW_DECLARATION: &str = "preview:";
/// R9023000, R2476000's **Leaves alone**: the scripts that read a record and show no preview, each with why.
const RECORDS_WITH_NO_PREVIEW: &[(&str, &str)] = &[
    ("classic_plus/c064_mulch_muncher.rs", "its cost shows the count"),
    (
        "stinkyscape_plus/c163_accelerationist.rs",
        "its stats show the count",
    ),
    (
        "stinkyscape_plus/c082_endless_expedition.rs",
        "a rest-of-game badge shows it",
    ),
    ("vainglorious/c054_viola.rs", "the turns only time her Immune"),
];

/// The names of `recursion_log.rs`'s reads of one player's log.
fn recursion_reads(source: &str) -> Vec<String> {
    source
        .lines()
        .filter_map(|line| {
            line.strip_prefix("pub fn ")?
                .split_once("(state: &GameState, player: PlayerId")
        })
        .map(|(name, _)| name.to_string())
        .collect()
}

/// The first of `reads` a card script's code names while it declares no preview.
fn unshown_record(source: &str, reads: &[String]) -> Option<String> {
    let code: Vec<String> = script_code(source).collect();
    let names = |word: &str| code.iter().any(|line| names_word(line, word));
    if names(PREVIEW_DECLARATION) {
        return None;
    }
    let counted = |term: &str| {
        code.iter()
            .any(|line| names_word(line, "\"mighty\":") && names_word(line, term))
    };
    let term = MIGHTY_RECORDS.iter().find(|term| counted(term));
    reads
        .iter()
        .find(|read| names(read))
        .cloned()
        .or_else(|| term.map(|term| term.to_string()))
}

#[test]
fn r9023000_every_script_that_reads_a_record_previews_it_or_says_why() {
    let root = repo();
    let log = fs::read_to_string(root.join(RECURSION_LOG)).expect("the recursion log");
    let mut reads = recursion_reads(&log);
    assert!(reads.contains(&"deaths_this_game".to_string()), "{reads:?}");
    reads.extend(RECORD_READS.iter().map(|read| read.to_string()));
    let scripts = root.join(CARD_SCRIPTS);
    let mut files = Vec::new();
    rust_sources(&scripts, &mut files);
    assert!(files.len() > CARD_SCRIPT_FILES, "only {} files", files.len());
    let found: BTreeMap<String, String> = files
        .iter()
        .filter_map(|file| {
            let read = unshown_record(&fs::read_to_string(file).unwrap_or_default(), &reads)?;
            let path = file.strip_prefix(&scripts).unwrap_or(file).display().to_string();
            Some((path, read))
        })
        .collect();
    let excepted: BTreeSet<&str> = RECORDS_WITH_NO_PREVIEW.iter().map(|(path, _)| *path).collect();
    let missing: Vec<_> = found
        .iter()
        .filter(|(path, _)| !excepted.contains(path.as_str()))
        .collect();
    assert!(
        missing.is_empty(),
        "a card script reads a record its text turns on and shows it nowhere (R9023000): give it a `preview`, \
         or list it in RECORDS_WITH_NO_PREVIEW with the reason: {missing:?}"
    );
    let stale: Vec<_> = excepted
        .iter()
        .filter(|path| !found.contains_key(**path))
        .collect();
    assert!(
        stale.is_empty(),
        "RECORDS_WITH_NO_PREVIEW names a script that needs no exception: {stale:?}"
    );
}

#[test]
fn r9023000_the_scan_finds_a_reader_with_no_preview() {
    let log = "pub fn kept(state: &GameState) -> bool {\npub fn deaths_this_game(state: &GameState, player: PlayerId) -> Vec<DeathRecord> {\n";
    let mut reads = recursion_reads(log);
    assert_eq!(reads, ["deaths_this_game"]);
    reads.extend(RECORD_READS.iter().map(|read| read.to_string()));
    for read in &reads {
        let bare = format!(
            "fn face() -> Script {{\n    let read = json!({{ {read} 1 }});\n    Script::default()\n}}\n"
        );
        assert_eq!(unshown_record(&bare, &reads).as_ref(), Some(read));
        let shown = format!("{bare}fn shown() {{ Script {{ preview: Some(preview()) }} }}\n");
        assert_eq!(unshown_record(&shown, &reads), None);
        let other = format!("{bare}fn boards() {{ Script {{ mode_preview: None }} }}\n");
        assert_eq!(
            unshown_record(&other, &reads).as_ref(),
            Some(read),
            "another hook is no preview"
        );
        let aside = format!("// {read}\n#[cfg(test)]\nmod tests {{\n    fn t() {{ {read} }}\n}}\n");
        assert_eq!(
            unshown_record(&aside, &reads),
            None,
            "a comment and a test read nothing"
        );
    }
    let flag = "static_flags: json!({ \"mighty\": { \"tribute\": 1, \"books\": 3 } }),\n";
    assert_eq!(unshown_record(flag, &reads).as_deref(), Some("\"books\":"));
    assert_eq!(
        unshown_record("remember(json!({ \"books\": 3 }))\n", &reads),
        None,
        "its own memory"
    );
}

/// R8855000: how a card script writes its own memory.
const MEMORY_WRITES: [&str; 4] = ["remember", "remember_onto", "remember_random", "first_time"];

/// R8855000: how one shows it.
const STATE_SHOWN: [&str; 4] = ["preview:", "preview,", "tallies:", "tallies,"];

/// R8855000: the scripts whose memory no preview shows, with the reason (`docs/card-state-audit.md`).
const MEMORY_WITH_NO_PREVIEW: &[(&str, &str)] = &[
    (
        "battlegrounds/c097_plagiarized_social_engineer.rs",
        "the two Units it swapped show it",
    ),
    ("classic/c005_tesla.rs", "its fused text and copies show it"),
    ("classic/c028_second_wind.rs", "one resolution holds it"),
    (
        "classic/c065_ace_in_the_hole.rs",
        "it lasts to the end of the turn that wrote it",
    ),
    ("classic/c074_corpse_plantation.rs", "the cards it names light up"),
    ("classic/c079_risky_die.rs", "one resolution holds it"),
    ("classic_plus/c032_2_brawl.rs", "one resolution holds it"),
    (
        "felinors_vs_humans/c108_rush_token_boss.rs",
        "one resolution holds it",
    ),
    (
        "meditative/c004_juicy_kumquat_melon.rs",
        "one resolution holds it",
    ),
    ("meditative_plus/c003_wondrous_wand.rs", "one resolution holds it"),
    ("stinkyscape/c023_warp_disruptor.rs", "it answers no summon twice"),
    ("stinkyscape/c131_spacerace_stimulus.rs", "its copies show it"),
    ("stinkyscape/t_anomaly_found.rs", "one resolution holds it"),
    (
        "stinkyscape_plus/c006_2_stinky_cheese.rs",
        "its stats and keywords show it",
    ),
    (
        "stinkyscape_plus/c055_thorium_reactor.rs",
        "one resolution holds it",
    ),
    ("stinkyscape_plus/c120_crawler.rs", "a kept script's"),
    (
        "vainglorious/c054_viola.rs",
        "its keywords and its list of Notes show it",
    ),
    (
        "vainglorious/c080_3_mechanic_break_v1.rs",
        "its face prints the one effect",
    ),
    (
        "vainglorious/c081_3_mimicked_shadowreaper.rs",
        "its Activate button shows it",
    ),
    ("vainglorious/c096_heros_journey.rs", "its quest shows it"),
    ("vainglorious/c121_cull.rs", "its quest shows it"),
    (
        "vainglorious/c126_entrench.rs",
        "the Locked zones and its button show it",
    ),
    ("vainglorious/c153_rona.rs", "one resolution holds it"),
    (
        "vainglorious/c190_deal_with_the_devil.rs",
        "its text keeps the odds secret",
    ),
];

/// The write of its own memory a card script makes while it declares nothing to show it.
fn unshown_memory(source: &str) -> Option<&'static str> {
    let code: Vec<String> = script_code(source).collect();
    let writes = |word: &str| code.iter().any(|line| names_word(line, word));
    if STATE_SHOWN.iter().any(|shown| writes(shown)) {
        return None;
    }
    MEMORY_WRITES.into_iter().find(|write| writes(write))
}

#[test]
fn r8855000_every_script_that_keeps_something_shows_it_or_says_why() {
    let scripts = repo().join(CARD_SCRIPTS);
    let mut files = Vec::new();
    rust_sources(&scripts, &mut files);
    assert!(files.len() > CARD_SCRIPT_FILES, "only {} files", files.len());
    let silent: BTreeMap<String, &str> = files
        .iter()
        .filter_map(|file| {
            let write = unshown_memory(&fs::read_to_string(file).unwrap_or_default())?;
            let path = file.strip_prefix(&scripts).unwrap_or(file);
            Some((path.display().to_string(), write))
        })
        .collect();
    let excepted: BTreeSet<&str> = MEMORY_WITH_NO_PREVIEW.iter().map(|(path, _)| *path).collect();
    let missing: Vec<_> = silent
        .iter()
        .filter(|(path, _)| !excepted.contains(path.as_str()))
        .collect();
    assert!(
        missing.is_empty(),
        "a card script keeps something in its memory and shows it nowhere (R8855000): give it a `preview` \
         (crates/cards/src/live_counts.rs) or `tallies`, or list it in MEMORY_WITH_NO_PREVIEW with the \
         reason: {missing:?}"
    );
    let stale: Vec<_> = excepted
        .iter()
        .filter(|path| !silent.contains_key(**path))
        .collect();
    assert!(
        stale.is_empty(),
        "MEMORY_WITH_NO_PREVIEW names a script that needs no exception: {stale:?}"
    );
}

#[test]
fn r8855000_the_scan_finds_a_keeper_that_shows_nothing() {
    for write in MEMORY_WRITES {
        let bare =
            format!("fn face() -> Script {{\n    let kept = {write}(key);\n    Script::default()\n}}\n");
        assert_eq!(unshown_memory(&bare), Some(write));
        for shown in [
            "Script { preview: Some(p()) }",
            "Script { preview, ..s }",
            "Script { tallies: Some(t()) }",
        ] {
            assert_eq!(unshown_memory(&format!("{bare}fn shown() {{ {shown} }}\n")), None);
        }
        let other = format!("{bare}fn boards() {{ Script {{ mode_preview: None }} }}\n");
        assert_eq!(unshown_memory(&other), Some(write), "another hook is no preview");
        let aside = format!("// {write}\n#[cfg(test)]\nmod tests {{\n    fn t() {{ {write}(key); }}\n}}\n");
        assert_eq!(unshown_memory(&aside), None, "a comment and a test keep nothing");
    }
}

/// R1850000: each live `param_value` of a card script that names no definition, as `path:line`. It reads the
/// number off the card, which a copier of the text (S #20) does not declare, and panics.
fn undefined_param_reads(path: &str, text: &str) -> Vec<String> {
    let live = without_test_items(text);
    live.match_indices("param_value(")
        .filter(|(at, _)| {
            let call = live[*at..].split_once(';').map_or(&live[*at..], |(call, _)| call);
            call.contains("Options::default()")
                || call.contains("Default::default()")
                || call.contains("def_id: None")
        })
        .map(|(at, _)| format!("{path}:{}", live[..at].lines().count()))
        .collect()
}

#[test]
fn r1850000_no_card_script_reads_a_number_off_the_card_instead_of_its_text() {
    let root = repo();
    let mut files = Vec::new();
    rust_sources(&root.join(CARD_SCRIPTS), &mut files);
    assert!(
        files.len() > CARD_SCRIPT_FILES,
        "only {} files found under {CARD_SCRIPTS}",
        files.len()
    );
    let mut found = Vec::new();
    for file in &files {
        let text = fs::read_to_string(file).unwrap_or_default();
        let path = file.strip_prefix(&root).unwrap_or(file).display().to_string();
        found.extend(undefined_param_reads(&path, &text));
    }
    assert!(
        found.is_empty(),
        "a card script reads its number with `param_value` and no definition, which panics on a card that copied its text (R1850000): read it with `param(&args, key)`: {found:?}"
    );
}

#[test]
fn r1850000_the_scan_finds_a_read_off_the_card() {
    let read = |options: &str| {
        format!(
            "fn n(args: HookArgs<'_>) -> i32 {{\n    param_value(args.state, Some(args.self_), \"n\", {options});\n}}\n"
        )
    };
    for options in ["ParamValueOptions::default()", "Default::default()"] {
        assert_eq!(
            undefined_param_reads("c.rs", &read(options)),
            ["c.rs:2"],
            "{options}"
        );
        let tested = format!("#[cfg(test)]\nmod tests {{\n{}}}\n", read(options));
        assert!(undefined_param_reads("c.rs", &tested).is_empty(), "a test may");
    }
    assert!(undefined_param_reads("c.rs", &read("options")).is_empty());
    assert!(undefined_param_reads("c.rs", "fn n() -> i32 { param(&args, \"n\") }\n").is_empty());
}

/// R9455000: what a card script that asks a raw `def_id` of a named card on purpose is asking.
const RAW_CARD_ASKS: &[(&str, &str)] = &[
    (
        "classic/c088_siphon_squad.rs",
        "whether another card carries its text (R2500000), which a card fused into is",
    ),
    (
        "training_grounds/c030_floodgates.rs",
        "whether another card carries its text (R2197005), which a card fused into is",
    ),
    (
        "meditative_plus/c001_bobs_plan.rs",
        "a card picked from the catalog, which is never a fusion",
    ),
];

/// Whether `operand` is a `def_id` as it stands: a binding or a field, borrowed, unwrapped or in a `Some`, and
/// not the answer of a call (`identity_of(&card.def_id)`).
fn is_raw_def_id(operand: &str) -> bool {
    let mut left = operand.trim();
    while let Some(inner) = left
        .strip_prefix(['&', '*'])
        .or_else(|| {
            left.strip_prefix("Some(")
                .and_then(|inner| inner.strip_suffix(')'))
        })
        .or_else(|| {
            [".as_str()", ".as_ref()", ".clone()", ".to_string()"]
                .iter()
                .find_map(|call| left.strip_suffix(call))
        })
    {
        left = inner.trim();
    }
    left.rsplit('.').next().map(str::trim) == Some("def_id")
}

/// The operand `code` starts with (`forward`) or ends with, up to what closes or separates it.
fn operand_of(code: &str, forward: bool) -> &str {
    let mut depth = 0;
    let ends = |c: char| {
        let (opens, closes) = if forward { ("([", ")]") } else { (")]", "([") };
        if opens.contains(c) {
            depth += 1;
        } else if closes.contains(c) {
            depth -= 1;
        }
        depth < 0 || (depth == 0 && "{};,|=!".contains(c)) || (depth == 0 && c == '&' && !forward)
    };
    if forward {
        let code = code.trim_start();
        let borrows = code.len() - code.trim_start_matches(['&', '*']).len();
        let rest = &code[borrows..];
        let end = rest.find(ends).unwrap_or(rest.len());
        rest[..end].split("&&").next().unwrap_or("")
    } else {
        let start = code.rfind(ends).map_or(0, |at| at + 1);
        code[start..].trim().rsplit("if ").next().unwrap_or("")
    }
}

/// R9455000: the 1-based lines of a card script's live code that compare a raw `def_id` with a card: by `==` or
/// `!=` with anything but another `def_id` (which asks whether two definitions are the same), or by `contains`.
fn raw_card_asks(text: &str) -> Vec<usize> {
    let live = without_line_comments(&without_test_items(text));
    let mut found = BTreeSet::new();
    for operator in ["==", "!="] {
        for (at, _) in live.match_indices(operator) {
            let left = operand_of(&live[..at], false);
            let right = operand_of(&live[at + operator.len()..], true);
            if (is_raw_def_id(left) && !right.contains("def_id"))
                || (is_raw_def_id(right) && !left.contains("def_id"))
            {
                found.insert(live[..at].matches('\n').count() + 1);
            }
        }
    }
    for (at, call) in live.match_indices("contains(") {
        if is_raw_def_id(operand_of(&live[at + call.len()..], true)) {
            found.insert(live[..at].matches('\n').count() + 1);
        }
    }
    found.into_iter().collect()
}

/// A hidden card's placeholder, never fused into.
const RAW_AI_ID: &str = "HIDDEN_DEF_ID";

/// Whether `operand` is a constant or a field of one (`AI_SEARCH.discount_def_ids`), but `RAW_AI_ID`.
fn is_named_constant(operand: &str) -> bool {
    let head = operand.split('.').next().unwrap_or("").trim();
    let head = head.rsplit(|c: char| !is_identifier(c)).next().unwrap_or("");
    head != RAW_AI_ID
        && head.len() > 1
        && head.starts_with(|c: char| c.is_ascii_uppercase())
        && !head.contains(|c: char| c.is_ascii_lowercase())
}

/// R9455000: `raw_card_asks` for the AI, of constants alone: its price caches key on the raw id.
fn raw_ai_asks(text: &str) -> Vec<usize> {
    let live = without_line_comments(&without_test_items(text));
    let line_of = |at: usize| live[..at].matches('\n').count() + 1;
    let mut found = BTreeSet::new();
    for operator in ["==", "!="] {
        for (at, _) in live.match_indices(operator) {
            let left = operand_of(&live[..at], false);
            let right = operand_of(&live[at + operator.len()..], true);
            if (is_raw_def_id(left) && is_named_constant(right))
                || (is_raw_def_id(right) && is_named_constant(left))
            {
                found.insert(line_of(at));
            }
        }
    }
    for (at, call) in live.match_indices(".contains(") {
        if is_raw_def_id(operand_of(&live[at + call.len()..], true))
            && is_named_constant(operand_of(&live[..at], false))
        {
            found.insert(line_of(at));
        }
    }
    found.into_iter().collect()
}

/// R9665001: what a card script calls to rank a pool with the §10.7 scorer.
const RANKING_CALLS: &[&str] = &[
    "top_three(",
    "top_three_of(",
    "offered_three(",
    "rank_perfect_hand(",
    "deal_perfect_hand(",
    "replace_hand_with_perfect(",
    "helpful_cast(",
];

/// R9665001: the scripts whose ranking another card's price covers, each with why.
const RANKING_PRICED_ELSEWHERE: &[(&str, &str)] = &[(
    "vainglorious-190",
    "`blob_acts` ranks as Stinkyscape #147.2's Start of turn, which turn_scorer_def_ids prices",
)];

/// The card id of a script whose live code ranks a pool, if it does.
fn ranking_script(text: &str) -> Option<String> {
    let live = without_line_comments(&without_test_items(text));
    if !RANKING_CALLS.iter().any(|call| live.contains(call)) {
        return None;
    }
    let id = live.split("pub const ID: &str = \"").nth(1)?.split('"').next()?;
    Some(id.to_owned())
}

/// The ids `field` lists in `AI_SEARCH`.
fn ai_search_ids(config: &str, field: &str) -> String {
    config
        .split(&format!("\n    {field}: &["))
        .nth(1)
        .and_then(|rest| rest.split(']').next())
        .unwrap_or_else(|| panic!("AI_SEARCH.{field} moved"))
        .to_owned()
}

#[test]
fn r9665001_every_card_whose_script_ranks_a_pool_is_priced_for_the_search() {
    let mut files = Vec::new();
    rust_sources(&repo().join("crates/cards/src/scripts"), &mut files);
    let config = fs::read_to_string(repo().join("crates/ai/src/config.rs")).expect("the AI's constants");
    let priced = ai_search_ids(&config, "expensive_def_ids") + &ai_search_ids(&config, "turn_scorer_def_ids");
    let ranking: Vec<String> = files
        .iter()
        .filter_map(|file| ranking_script(&fs::read_to_string(file).expect("a card script")))
        .collect();
    assert!(
        ranking.contains(&"core-097".to_owned()),
        "the calls moved: {ranking:?}"
    );
    let missing: Vec<&String> = ranking
        .iter()
        .filter(|id| !priced.contains(&format!("\"{id}\"")))
        .filter(|id| !RANKING_PRICED_ELSEWHERE.iter().any(|(waived, _)| waived == id))
        .collect();
    assert!(
        missing.is_empty(),
        "each ranks a pool with the §10.7 scorer, about a hundred steps, and pays one node: list it in AI_SEARCH.expensive_def_ids or turn_scorer_def_ids: {missing:?}"
    );
}

#[test]
fn r9665001_the_scan_finds_a_script_that_ranks_a_pool() {
    let script = |body: &str| format!("pub const ID: &str = \"x-1\";\nfn cry() {{ {body} }}\n");
    assert_eq!(
        ranking_script(&script("subsystems::top_three_of(at.state, seat, &options, set)")),
        Some("x-1".to_owned())
    );
    assert_eq!(ranking_script(&script("draw(1) // top_three(state)")), None);
}

#[test]
fn r9455000_no_ai_list_is_asked_a_raw_def_id() {
    let sources = repo().join("crates/ai/src");
    let mut files = Vec::new();
    rust_sources(&sources, &mut files);
    assert!(
        files.iter().any(|file| file.ends_with("search.rs")),
        "the AI's sources moved: {files:?}"
    );
    let found: Vec<String> = files
        .iter()
        .filter_map(|file| {
            let lines = raw_ai_asks(&fs::read_to_string(file).expect("an AI source"));
            let path = file.strip_prefix(&sources).unwrap_or(file).display();
            (!lines.is_empty()).then(|| format!("{path}:{lines:?}"))
        })
        .collect();
    assert!(
        found.is_empty(),
        "a card with something fused into it is still the card an AI list names: ask `identity_of(&card.def_id)` (R9157000, R9455000): {found:?}"
    );
}

#[test]
fn r9455000_the_scan_finds_a_raw_ai_list_lookup() {
    let script = |ask: &str| format!("fn f() -> bool {{\n    {ask}\n}}\n");
    for ask in [
        "AI_HARMFUL_DRAWS.contains(&card.def_id.as_str())",
        "a && !AI_FLAT_HELD_EFFECTS.contains(&resume.def_id.as_str())",
        "AI_SEARCH\n        .activation_line_def_ids\n        .contains(&played.def_id.as_str())",
        "seat && (AI_SEARCH.discount_def_ids.contains(&def_id))",
        "config::AI_LANE_UNIT_HOOKS.contains(&def_id)",
        "card.def_id == AI_DEAL_CARD",
        "AI_ALTERNATE_EFFECT != resume.def_id",
        "card.def_id == config::GLITCH_DEF_ID\n        || other",
    ] {
        assert_eq!(raw_ai_asks(&script(ask)).len(), 1, "{ask}");
        let asked_if = format!("fn f() {{\n    if {ask} {{}}\n}}\n");
        assert_eq!(raw_ai_asks(&asked_if).len(), 1, "if {ask}");
        let tested = format!("#[cfg(test)]\nmod tests {{\n{}}}\n", script(ask));
        assert!(raw_ai_asks(&tested).is_empty(), "a test may: {ask}");
    }
    for ask in [
        "AI_HARMFUL_DRAWS.contains(&identity_of(&card.def_id))",
        "AI_SEARCH\n        .discount_def_ids\n        .contains(&identity_of(&pending.resume.def_id))",
        "identity_of(&card.def_id) == AI_DEAL_CARD",
        "card.def_id == HIDDEN_DEF_ID",
        "card.def_id != observe::HIDDEN_DEF_ID",
        "self.def_id == resume.def_id",
        "found.contains(&def_id)",
        "card.def_id == def_id && card.radiant == radiant",
        "true // card.def_id == AI_DEAL_CARD",
    ] {
        assert!(raw_ai_asks(&script(ask)).is_empty(), "{ask}");
    }
}

#[test]
fn r9455000_no_card_script_compares_a_raw_def_id_with_a_named_card() {
    let scripts = repo().join(CARD_SCRIPTS);
    let mut files = Vec::new();
    rust_sources(&scripts, &mut files);
    assert!(
        files.len() > CARD_SCRIPT_FILES,
        "only {} files found",
        files.len()
    );
    let mut found = Vec::new();
    let mut asked = BTreeSet::new();
    for file in &files {
        let path = file.strip_prefix(&scripts).unwrap_or(file).display().to_string();
        let lines = raw_card_asks(&fs::read_to_string(file).expect("a card script"));
        if lines.is_empty() {
            continue;
        }
        match RAW_CARD_ASKS.iter().find(|(exempt, _)| *exempt == path) {
            Some((exempt, _)) => {
                asked.insert(*exempt);
            }
            None => found.push(format!("{path}:{lines:?}")),
        }
    }
    assert!(
        found.is_empty(),
        "a card with something fused into it has an id of its own: compare `identity_of(&card.def_id)` (R9455000), or give the file its reason in RAW_CARD_ASKS: {found:?}"
    );
    let stale: Vec<&str> = RAW_CARD_ASKS
        .iter()
        .map(|(path, _)| *path)
        .filter(|path| !asked.contains(path))
        .collect();
    assert!(stale.is_empty(), "these no longer ask it: {stale:?}");
}

#[test]
fn r9455000_the_scan_finds_each_raw_comparison() {
    for ask in [
        "card.def_id != ID",
        "ID == card.def_id",
        "a && read.self_.def_id == ID && b",
        "zone_cards(state, player)[0].def_id == ID",
        "mine && heroic == Some(def_id.as_str())",
        "awaited(me) == Some(&card.def_id)",
        "lock.id == def_id || other",
        "*def_id == FIGMENT",
        "LIST.contains(&def_id)",
        "LIST.contains(&card.def_id.as_str())",
        "card\n        .def_id\n        == ID",
    ] {
        let script = format!("fn f() -> bool {{\n    {ask}\n}}\n");
        assert_eq!(raw_card_asks(&script).len(), 1, "{ask}");
        assert_eq!(
            raw_card_asks(&format!("fn f() {{\n    if {ask} {{}}\n}}\n")).len(),
            1,
            "if {ask}"
        );
        let tested = format!("#[cfg(test)]\nmod tests {{\n{script}}}\n");
        assert!(raw_card_asks(&tested).is_empty(), "a test may: {ask}");
    }
    for ask in [
        "identity_of(&card.def_id) == ID",
        "heroic == Some(identity_of(def_id))",
        "LIST.contains(&identity_of(&card.def_id))",
        "past_card_of(&def_id) == ID",
        "complexity_of(&card.def_id) == Some(Complexity::Simple)",
        "def_of(Some(state), &card.def_id).type_ == CardType::Unit",
        "one.def_id == other.def_id",
        "true // card.def_id == ID",
    ] {
        let script = format!("fn f() -> bool {{\n    {ask}\n}}\n");
        assert!(raw_card_asks(&script).is_empty(), "{ask}");
    }
}

/// R9455000: the crates' sources whose live code `raw_live_asks` reads, with the fewest live files each holds.
const LIVE_ASK_TREES: [(&str, usize); 3] = [
    ("crates/engine/src", 250),
    ("crates/run/src", 30),
    ("crates/cards/src", 15),
];

/// What `raw_live_asks` leaves out of them: the scripts have a scan of their own, and the testkit is no live code.
const NOT_LIVE_ASK_TREES: [&str; 2] = [CARD_SCRIPTS, "crates/engine/src/testkit"];

/// R9455000: each ask of a raw `def_id` in the live code of `LIVE_ASK_TREES` that is one on purpose, as its file,
/// its line of code and what it asks. An entry covers one ask, so another in the same file still fails.
const RAW_LIVE_ASKS: &[(&str, &str, &str)] = &[
    (
        "crates/engine/src/catalog.rs",
        "defs.iter().find(|(id, _)| *id == def_id).map(|(_, def)| def)",
        "a definition looked up by its exact id",
    ),
    (
        "crates/engine/src/catalog.rs",
        "if def.id == def_id {",
        "a past definition found by its exact id",
    ),
    (
        "crates/engine/src/catalog.rs",
        "return defs.iter().find(|def| def.id == def_id);",
        "a past definition looked up by its exact id",
    ),
    (
        "crates/engine/src/catalog.rs",
        "entry == def_id",
        "`names_card` itself, which asks the identity next",
    ),
    (
        "crates/engine/src/catalog.rs",
        "def_id == wanted || identity_of(def_id) == wanted",
        "`is_card` itself",
    ),
    (
        "crates/engine/src/draw.rs",
        "if instance.def_id == WARHERO_TOKEN_DEF_ID {",
        "a plain Warhero Token alone: the swap would lose a card fused into it (R8190005)",
    ),
    (
        "crates/engine/src/effects/last_board.rs",
        ".find(|candidate| picked.as_deref() == Some(candidate.def_id.as_str()));",
        "the option picked, against the candidate it was made from",
    ),
    (
        "crates/engine/src/jlards/levels.rs",
        ".find(|(_, ids)| ids.contains(&def_id))",
        "a printed card of the draft pool looked up in the levels' lists by its exact id",
    ),
    (
        "crates/engine/src/effects/played_copies.rs",
        "pool_refs.retain(|def| def.id != def_id);",
        "the definition just drawn, taken out of the pool it came from",
    ),
    (
        "crates/engine/src/game_summary.rs",
        ".find(|(_, play)| play.def_id == maker.card)?;",
        "two recorded ids of one running card, the maker's and the open play's",
    ),
    (
        "crates/engine/src/game_summary.rs",
        ".is_some_and(|card| crate::subsystems::unit_text::text_def_of(card).0 != def_id);",
        "whether the text a card runs is its own definition's",
    ),
    (
        "crates/engine/src/marketplace.rs",
        "ids.retain(|id| offers.iter().all(|offer| offer.def_id != *id));",
        "offers rolled from the catalog, never a fusion",
    ),
    (
        "crates/engine/src/marketplace.rs",
        ".find(|quote| quote.def_id == sold)?;",
        "`sold` is the card's identity",
    ),
    (
        "crates/engine/src/params.rs",
        "if card == def_id {",
        "whether an id names a past version (R3574001)",
    ),
    (
        "crates/engine/src/position.rs",
        "&& def != def_id",
        "two spellings of one field in a setup",
    ),
    (
        "crates/engine/src/recursion_log.rs",
        "if play.type_ == CardType::Unit && !seen.contains(&play.def_id) {",
        "distinct definitions, as R4594009 counts them",
    ),
    (
        "crates/engine/src/state.rs",
        "let held = seen.iter().filter(|id| **id == def_id).count() as i32;",
        "a deck list's copies of an id, never a fusion",
    ),
    (
        "crates/engine/src/subsystems/fuse.rs",
        "Some(_) if seen.contains(def_id) => crate::scripts::ScriptRef::Composed(Arc::new(Script::default())),",
        "whether composing a fusion is already inside that id",
    ),
    (
        "crates/engine/src/win_rates.rs",
        ".find(|row| row.id == def_id)",
        "a row of the testkit's table by its exact id",
    ),
    (
        "crates/cards/src/minions.rs",
        "MINION_ODDS.iter().any(|odds| odds.def_id == card)",
        "a row of the odds table, against each part of a fusion by `past_card_of`",
    ),
];

/// The files and directories of the modules `file` declares as `#[cfg(test)] mod x;`.
fn test_only_modules(file: &Path, text: &str) -> Vec<PathBuf> {
    let stem = file.file_stem().and_then(|stem| stem.to_str()).unwrap_or("");
    let home = if matches!(stem, "lib" | "main" | "mod") {
        file.with_file_name("")
    } else {
        file.with_extension("")
    };
    without_line_comments(text)
        .split("#[cfg(test)]")
        .skip(1)
        .filter_map(|item| {
            let (declared, _) = item.split_once(';')?;
            let name = declared.trim().rsplit_once("mod ")?.1.trim();
            name.chars().all(is_identifier).then(|| home.join(name))
        })
        .flat_map(|module| [module.with_extension("rs"), module])
        .collect()
}

/// R9455000: what `raw_card_asks` finds in the live code of each of `LIVE_ASK_TREES` under `root`, as the file,
/// the line and its code, with the live files read in each tree.
fn raw_live_asks(root: &Path) -> (Vec<(String, usize, String)>, Vec<usize>) {
    let mut asks = Vec::new();
    let mut read = Vec::new();
    for (tree, _) in LIVE_ASK_TREES {
        let mut files = Vec::new();
        rust_sources(&root.join(tree), &mut files);
        files.sort();
        let sources: Vec<(PathBuf, String)> = files
            .into_iter()
            .filter(|file| {
                !NOT_LIVE_ASK_TREES
                    .iter()
                    .any(|out| file.starts_with(root.join(out)))
            })
            .map(|file| {
                let text = fs::read_to_string(&file).expect("a source");
                (file, text)
            })
            .collect();
        let tests: Vec<PathBuf> = sources
            .iter()
            .flat_map(|(file, text)| test_only_modules(file, text))
            .collect();
        let live: Vec<_> = sources
            .iter()
            .filter(|(file, _)| !tests.iter().any(|test| file.starts_with(test)))
            .collect();
        read.push(live.len());
        for (file, text) in live {
            let path = file.strip_prefix(root).unwrap_or(file).to_string_lossy();
            let path = path.replace('\\', "/");
            for line in raw_card_asks(text) {
                let code = text.lines().nth(line - 1).unwrap_or("").trim();
                asks.push((path.clone(), line, code.to_string()));
            }
        }
    }
    (asks, read)
}

/// Each of `asks` that no entry of `exempt` covers, and each entry that covers none.
fn live_ask_problems(asks: &[(String, usize, String)], exempt: &[(&str, &str, &str)]) -> Vec<String> {
    let mut left = exempt.to_vec();
    let mut problems = Vec::new();
    for (path, line, code) in asks {
        match left.iter().position(|(file, ask, _)| file == path && ask == code) {
            Some(at) => {
                left.remove(at);
            }
            None => problems.push(format!("{path}:{line}: `{code}`")),
        }
    }
    problems.extend(
        left.iter()
            .map(|(file, ask, _)| format!("{file}: `{ask}` is asked no more: drop its entry")),
    );
    problems
}

#[test]
fn r9455000_no_live_code_compares_a_raw_def_id_with_a_named_card() {
    let (asks, read) = raw_live_asks(&repo());
    for ((tree, fewest), read) in LIVE_ASK_TREES.iter().zip(read) {
        assert!(read >= *fewest, "only {read} live files found under {tree}");
    }
    let problems = live_ask_problems(&asks, RAW_LIVE_ASKS);
    assert!(
        problems.is_empty(),
        "a card with something fused into it has an id of its own: ask `is_card(&card.def_id, ID)` or `identity_of(&card.def_id)` (R9157000, R9455000), or give the ask its reason in RAW_LIVE_ASKS: {problems:#?}"
    );
}

#[test]
fn r9455000_the_live_scan_finds_a_planted_ask_in_each_tree() {
    let scratch = Scratch(std::env::temp_dir().join(format!(
        "jackioh-live-asks-{}-{}",
        std::process::id(),
        SCRATCH.fetch_add(1, Ordering::Relaxed)
    )));
    let root = scratch.0.as_path();
    let _ = fs::remove_dir_all(root);
    let write = |path: &str, text: &str| {
        let file = root.join(path);
        fs::create_dir_all(file.parent().expect("a directory")).expect("the planted directory");
        fs::write(file, text).expect("the planted file");
    };
    let ask = "fn f(card: &CardInstance) -> bool {\n    card.def_id == ID\n}\n";
    let mut planted = Vec::new();
    for (tree, _) in LIVE_ASK_TREES {
        write(
            &format!("{tree}/lib.rs"),
            "mod live;\n#[cfg(test)]\npub(crate) mod helpers;\n#[cfg(test)]\nmod tests {\n    fn t() { card.def_id == ID; }\n}\n",
        );
        write(&format!("{tree}/helpers.rs"), ask);
        write(&format!("{tree}/helpers/more.rs"), ask);
        write(
            &format!("{tree}/live.rs"),
            &format!("{ask}#[cfg(test)]\nmod checks;\n"),
        );
        write(&format!("{tree}/live/checks.rs"), ask);
        write(&format!("{tree}/live/deep.rs"), ask);
        for live in ["live/deep.rs", "live.rs"] {
            planted.push((format!("{tree}/{live}"), 2, "card.def_id == ID".to_string()));
        }
    }
    for out in NOT_LIVE_ASK_TREES {
        write(&format!("{out}/planted.rs"), ask);
    }
    let (asks, read) = raw_live_asks(root);
    assert_eq!(asks, planted);
    assert_eq!(read, [3, 3, 3], "each tree's lib.rs, live.rs and live/deep.rs");
}

#[test]
fn r9455000_an_exemption_covers_one_ask_and_goes_stale() {
    let ask = |line: usize, code: &str| ("a.rs".to_string(), line, code.to_string());
    let exempt = [("a.rs", "card.def_id == ID", "a reason")];
    let known = ask(2, "card.def_id == ID");
    assert!(live_ask_problems(std::slice::from_ref(&known), &exempt).is_empty());
    assert_eq!(
        live_ask_problems(&[known.clone(), ask(9, "card.def_id == ID")], &exempt),
        ["a.rs:9: `card.def_id == ID`"]
    );
    assert_eq!(
        live_ask_problems(&[known, ask(5, "card.def_id != OTHER")], &exempt),
        ["a.rs:5: `card.def_id != OTHER`"]
    );
    assert_eq!(
        live_ask_problems(&[], &exempt),
        ["a.rs: `card.def_id == ID` is asked no more: drop its entry"]
    );
    for (file, code, reason) in RAW_LIVE_ASKS {
        assert!(!reason.trim().is_empty(), "{file}: `{code}` gives no reason");
    }
}

/// The `e2e/support` helpers that call `cy.seedGame`, so a spec calling one plays a seeded game, and
/// whether each folds its games with `cy.replayCheck` itself.
const SEEDING_HELPERS: &[(&str, &str, bool)] = &[
    ("e2e/support/busyBoard.ts", "setupBusyBoard", false),
    (
        "e2e/support/meditativePlayThrough.ts",
        "meditativePlayThrough",
        true,
    ),
];

/// The seeded specs that may end no game with `cy.replayCheck`, each with its reason.
const SPECS_WITH_NO_FOLD: &[(&str, &str)] = &[];

/// Whether a spec's code, comments aside, seeds a hotseat game, and whether it folds one.
fn seeds_and_folds(spec: &str) -> (bool, bool) {
    let code = strip_ts_comments(spec);
    let calls = |helper: &str| code.contains(&format!("{helper}("));
    let seeds = code.contains(".seedGame(") || SEEDING_HELPERS.iter().any(|(_, helper, _)| calls(helper));
    let folds = code.contains(".replayCheck(")
        || SEEDING_HELPERS
            .iter()
            .any(|(_, helper, folds)| *folds && calls(helper));
    (seeds, folds)
}

/// One line for each `(name, source)` spec that seeds a game and neither folds one nor is in
/// `exempt`, and for each `exempt` entry whose spec is gone, seeds none or folds one (#9846).
fn seeded_fold_gaps(specs: &[(String, String)], exempt: &[(&str, &str)]) -> Vec<String> {
    let mut gaps = Vec::new();
    for (name, source) in specs {
        let (seeds, folds) = seeds_and_folds(source);
        if seeds && !folds && !exempt.iter().any(|(file, _)| file == name) {
            gaps.push(format!("{name}: seeds a game and folds none"));
        }
    }
    for (file, _) in exempt {
        let needs_it = specs
            .iter()
            .any(|(name, source)| name == file && seeds_and_folds(source) == (true, false));
        if !needs_it {
            gaps.push(format!("{file}: stale exemption"));
        }
    }
    gaps
}

#[test]
fn e2e_seeded_specs_fold_a_game() {
    let mut files = Vec::new();
    ts_sources(&repo().join(E2E_SPECS), &mut files);
    files.sort();
    let specs: Vec<(String, String)> = files
        .iter()
        .map(|path| {
            let name = path.file_name().and_then(|name| name.to_str()).expect("a name");
            let source = fs::read_to_string(path).expect("a readable spec");
            (name.to_string(), source)
        })
        .collect();
    let seeded = specs
        .iter()
        .filter(|(_, source)| seeds_and_folds(source).0)
        .count();
    assert!(seeded >= 25, "only {seeded} seeded specs found under {E2E_SPECS}");

    let gaps = seeded_fold_gaps(&specs, SPECS_WITH_NO_FOLD);
    assert!(
        gaps.is_empty(),
        "end one of the spec's games with `cy.replayCheck(\"<file stem>\")`, so the native engine folds what the browser's played, or give it its reason in SPECS_WITH_NO_FOLD: {gaps:?}"
    );

    let mut support = Vec::new();
    ts_sources(&repo().join("e2e/support"), &mut support);
    let mut helpers: Vec<(String, bool)> = support
        .iter()
        .filter_map(|path| {
            let source = fs::read_to_string(path).expect("a readable support file");
            let code = strip_ts_comments(&source);
            let under = path.strip_prefix(repo()).expect("under the repository");
            code.contains(".seedGame(").then(|| {
                (
                    under.to_string_lossy().replace('\\', "/"),
                    code.contains(".replayCheck("),
                )
            })
        })
        .collect();
    helpers.sort();
    let known: Vec<(String, bool)> = SEEDING_HELPERS
        .iter()
        .map(|(file, _, folds)| (file.to_string(), *folds))
        .collect();
    assert_eq!(
        helpers, known,
        "name each e2e/support helper that calls `cy.seedGame` in SEEDING_HELPERS, and whether it calls `cy.replayCheck`, so its specs are held to a fold"
    );
}

#[test]
fn e2e_seeded_spec_scan_finds_a_missing_fold() {
    let spec = |name: &str, source: &str| (name.to_string(), source.to_string());
    let specs = [
        spec("bare.cy.ts", "cy.seedGame({ seed });\n"),
        spec(
            "comment.cy.ts",
            "cy.seedGame({ seed });\n// cy.replayCheck(\"comment\");\n",
        ),
        spec("helper.cy.ts", "setupBusyBoard();\n"),
        spec("folding-helper.cy.ts", "meditativePlayThrough(0);\n"),
        spec(
            "folded.cy.ts",
            "cy\n  .seedGame({ seed });\ncy.replayCheck(\"folded\");\n",
        ),
        spec("unseeded.cy.ts", "// cy.seedGame({ seed });\ncy.visit(\"/\");\n"),
    ];
    assert_eq!(
        seeded_fold_gaps(&specs, &[]),
        [
            "bare.cy.ts: seeds a game and folds none",
            "comment.cy.ts: seeds a game and folds none",
            "helper.cy.ts: seeds a game and folds none",
        ]
    );
    let exempt = [
        ("bare.cy.ts", "a reason"),
        ("comment.cy.ts", "a reason"),
        ("helper.cy.ts", "a reason"),
        ("folded.cy.ts", "it folds now"),
        ("unseeded.cy.ts", "it seeds none"),
        ("gone.cy.ts", "no such spec"),
    ];
    assert_eq!(
        seeded_fold_gaps(&specs, &exempt),
        [
            "folded.cy.ts: stale exemption",
            "unseeded.cy.ts: stale exemption",
            "gone.cy.ts: stale exemption",
        ]
    );
}

/// Runs scripts/frame-probe.sh with stub tools, `CARGO_TARGET_DIR` set elsewhere and a stale
/// `jackioh` in the checkout: the stub `cypress run` fails unless a build replaced it.
#[test]
fn frame_probe_builds_the_jackioh_binary_its_spec_folds_with() {
    let tmp = TempRepo::new();
    tmp.write(
        "checkout/e2e/scripts/frame-probe.sh",
        &fs::read_to_string(repo().join("e2e/scripts/frame-probe.sh")).expect("frame-probe.sh reads"),
    );
    tmp.write("checkout/target/release/jackioh", "stale\n");
    let stubs = [
        (
            "cargo",
            "echo \"cargo $*\" >>\"$STUB_LOG\"\ndir=${CARGO_TARGET_DIR:-target}\nwhile [ $# -gt 0 ]; do\nif [ \"$1\" = --target-dir ]; then dir=$2; fi\nshift\ndone\nmkdir -p \"$dir/release\" && echo fresh >\"$dir/release/jackioh\"\n",
        ),
        (
            "pnpm",
            "echo \"pnpm $*\" >>\"$STUB_LOG\"\ncase \" $* \" in\n*\" cypress run \"*) grep -qx fresh ../target/release/jackioh ;;\nesac\n",
        ),
        ("curl", "exit 0\n"),
        (
            "lsof",
            "if [ -n \"${STUB_HOLDER:-}\" ]; then echo \"$STUB_HOLDER\"; fi\n",
        ),
    ];
    for (name, body) in stubs {
        tmp.write(&format!("bin/{name}"), &format!("#!/bin/sh\n{body}"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let stub = tmp.path().join("bin").join(name);
            fs::set_permissions(stub, fs::Permissions::from_mode(0o755)).expect("a stub runs");
        }
    }
    let log = tmp.path().join("stub.log");
    let probe = |holder: &str| {
        fs::write(&log, "").expect("a fresh stub log");
        let path = format!(
            "{}:{}",
            tmp.path().join("bin").display(),
            std::env::var("PATH").unwrap_or_default()
        );
        let out = Command::new("sh")
            .arg(tmp.path().join("checkout/e2e/scripts/frame-probe.sh"))
            .env("PATH", path)
            .env("STUB_LOG", &log)
            .env("STUB_HOLDER", holder)
            .env("CARGO_TARGET_DIR", tmp.path().join("elsewhere"))
            .output()
            .expect("sh runs");
        (out, fs::read_to_string(&log).expect("the stub log reads"))
    };

    let (out, calls) = probe("");
    assert!(
        out.status.success(),
        "the probe failed: {}\n{calls}",
        String::from_utf8_lossy(&out.stderr)
    );
    let at = |needle: &str| {
        calls
            .lines()
            .position(|line| line.contains(needle))
            .unwrap_or_else(|| panic!("no `{needle}` call:\n{calls}"))
    };
    let native = at("cargo build --release -p jackioh-tools");
    let client = at("build:e2e");
    assert!(
        native < client && client < at("cypress run"),
        "out of order:\n{calls}"
    );

    let (out, calls) = probe("4321");
    assert_eq!(out.status.code(), Some(2), "a busy port:\n{calls}");
    assert!(
        !calls.contains("cargo ") && !calls.contains("build:e2e"),
        "a busy port still built:\n{calls}"
    );
}

/// The cards of an art-direction group whose brief holds `red`, `crimson` or `scarlet` as a whole
/// word, in any case.
fn red_briefs(group: &Value) -> Vec<String> {
    let cards = group["cards"].as_object().expect("the group's cards");
    cards
        .iter()
        .filter(|(_, card)| {
            let brief = card["brief"].as_str().expect("a card's brief");
            brief.split(|c: char| !c.is_alphabetic()).any(|word| {
                ["red", "crimson", "scarlet"]
                    .iter()
                    .any(|red| word.eq_ignore_ascii_case(red))
            })
        })
        .map(|(id, _)| id.clone())
        .collect()
}

#[test]
fn drone_briefs_ask_for_no_red_light() {
    let path = repo().join("docs/art-direction/groups/drones.json");
    let text = fs::read_to_string(&path).expect("drones.json");
    let group: Value = serde_json::from_str(&text).expect("drones.json parses");
    assert_eq!(
        red_briefs(&group),
        Vec::<String>::new(),
        "the drone swarm is cyan and the red eyes are the war machines': these briefs in \
         docs/art-direction/groups/drones.json ask for red (#10194)"
    );
}

#[test]
fn the_red_light_scan_finds_a_planted_red_eye() {
    let group = serde_json::json!({ "cards": {
        "eye": { "brief": "A drone with one red sensor eye." },
        "glow": { "brief": "Red underglow and black smoke." },
        "nebula": { "brief": "A CRIMSON nebula." },
        "hot": { "brief": "Scarlet-hot plating." },
        "cyan": { "brief": "A drone with one cyan light." },
        "word": { "brief": "Scattered, shredded parts, tired and bored." }
    } });
    let mut found = red_briefs(&group);
    found.sort();
    assert_eq!(found, ["eye", "glow", "hot", "nebula"]);
}

/// The keys of the JSON object at `path` under the root, or of the object `under` in it.
fn json_keys(path: &str, under: Option<&str>) -> BTreeSet<String> {
    let text = fs::read_to_string(repo().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
    let json: Value = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{path}: {e}"));
    let table = under.map_or(&json, |key| &json[key]);
    let table = table
        .as_object()
        .unwrap_or_else(|| panic!("{path}: a table of sentences"));
    table.keys().cloned().collect()
}

/// R10100000: a merge can leave a key twice, and JSON keeps the last one unsaid. A key is a line of the file.
#[test]
fn r10100000_the_chinese_table_writes_no_key_twice() {
    let path = "crates/shared/data/zh-CN.json";
    let text = fs::read_to_string(repo().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
    let lines: Vec<&str> = text
        .lines()
        .filter_map(|line| line.trim_start().split_once("\": \"").map(|(key, _)| key))
        .collect();
    assert!(
        lines.len() >= json_keys(path, None).len(),
        "{path}: a line holds two keys"
    );
    let mut seen = BTreeSet::new();
    let twice: Vec<&&str> = lines.iter().filter(|key| !seen.insert(**key)).collect();
    assert!(twice.is_empty(), "{path} writes a key twice: {twice:?}");
}

/// R10100000, the scan's own proof: each way a script hides a sentence, and each row that excuses one.
#[test]
fn r10100000_the_scan_names_a_literal_with_no_words() {
    const CARD: &str = r##"
const LABEL: &str = "Pay some mana";
fn script(radiant: bool) -> Script {
    let label = if radiant { "Draw two cards" } else { "Draw one card" };
    let reward = format!("Summon {n|one Rat|many Rats}");
    let id = "core-001";
    let known = "Heal your hero {amount}";
    let head = "Fuse them";
    let faults = "a fault its host reads";
    assert!(radiant, "a developer reads this");
}
string_union! { pub enum Kind { Field = "Field Spell" } }
fn report() -> &'static str { "Printed by a command" }
#[cfg(test)]
mod tests { const SAID: &str = "Only a test says so"; }
"##;
    const LOCALES: &str = "export const LOCALES = {\n  en: { name: \"English\" },\n  \"zh-CN\": { name: \"中文\" },\n  \
        es: { name: \"Español\" },\n  de: { name: \"Deutsch\", hidden: true },\n};";
    let on = languages_on(LOCALES);
    assert_eq!(on, ["zh-CN", "es"], "a hidden language owes nothing");
    let keys = |list: &[&str]| list.iter().map(ToString::to_string).collect::<BTreeSet<String>>();
    let card = |rules: Rules<'static>, chinese: &[&str], spanish: &[&str]| -> Report {
        scan(&Input {
            sources: vec![("crates/cards/src/card.rs".to_string(), CARD.to_string())],
            chinese: keys(chinese),
            others: on
                .iter()
                .filter(|tag| *tag != "zh-CN")
                .map(|tag| (tag.clone(), keys(spanish)))
                .collect(),
            previews: Vec::new(),
            rules,
        })
    };
    const EXEMPT: Rules<'static> = Rules {
        items: &[(
            "crates/cards/src/card.rs",
            &["report", "string_union!"],
            "a command and terms",
        )],
        literals: &[("crates/cards/src/card.rs", &["a fault its host reads"], "a fault")],
        composed: &[("crates/cards/src/card.rs", &["Fuse them"], &["Name: Fuse them"])],
    };
    let report = card(EXEMPT, &["Heal your hero {n}"], &[]);
    assert_eq!(
        report.missing,
        [
            r#"crates/cards/src/card.rs:2: "Pay some mana" has no words"#,
            r#"crates/cards/src/card.rs:4: "Draw two cards" has no words"#,
            r#"crates/cards/src/card.rs:4: "Draw one card" has no words"#,
            r#"crates/cards/src/card.rs:5: "Summon {n} one Rat" has no words"#,
            r#"crates/cards/src/card.rs:5: "Summon {n} many Rats" has no words"#,
            r#"crates/cards/src/card.rs:8: "Name: Fuse them" has no words"#,
            r#""Heal your hero {n}" has no es words"#,
        ]
    );
    assert!(report.stale.is_empty(), "{:?}", report.stale);
    let all = [
        "Heal your hero {n}",
        "Pay some mana",
        "Draw two cards",
        "Draw one card",
        "Summon {n} one Rat",
        "Summon {n} many Rats",
        "Name: Fuse them",
    ];
    assert_eq!(card(EXEMPT, &all, &all).missing, [""; 0]);
    // A row that excuses nothing is told, and so is one for the whole of a file that is not read.
    let stale = card(
        Rules {
            items: &[
                (
                    "crates/cards/src/card.rs",
                    &["report", "string_union!", "gone"],
                    "a command and terms",
                ),
                ("crates/cards/src/tests/", &[WHOLE], "tests"),
            ],
            literals: &[(
                "crates/cards/src/card.rs",
                &["a fault its host reads", "A fault no more"],
                "a fault",
            )],
            ..EXEMPT
        },
        &all,
        &all,
    );
    assert_eq!(
        stale.stale,
        [
            "crates/cards/src/card.rs: gone writes no sentence",
            "crates/cards/src/tests/: * writes no sentence",
            r#"crates/cards/src/card.rs: "A fault no more" is not written there"#,
        ]
    );
}

/// R10100000: `cargo jackioh translations --lang <tag>` lists the same sentences for a language still hidden.
#[test]
fn r10100000_every_engine_and_script_literal_has_words_in_each_language_that_is_on() {
    let root = repo();
    let mut sources = Vec::new();
    for dir in [
        "crates/engine/src",
        "crates/cards/src",
        "crates/shared/src/face",
        "crates/shared/src/log",
    ] {
        let mut files = Vec::new();
        rust_sources(&root.join(dir), &mut files);
        files.sort();
        for path in files {
            let name = path.strip_prefix(&root).expect("under the root");
            let text = fs::read_to_string(&path).expect("a source");
            sources.push((name.to_string_lossy().replace('\\', "/"), text));
        }
    }
    let i18n = fs::read_to_string(root.join("apps/web/src/i18n/i18n.ts")).expect("i18n.ts");
    let on = languages_on(&i18n);
    assert!(on.iter().any(|tag| tag == "zh-CN"), "LOCALES reads as {on:?}");
    let chinese = fs::read_to_string(root.join("crates/cards/chinese.json")).expect("chinese.json");
    let chinese: Value = serde_json::from_str(&chinese).expect("chinese.json is JSON");
    let previews = chinese
        .as_object()
        .expect("cards")
        .values()
        .filter_map(|card| card["previews"].as_object())
        .flat_map(|labels| labels.keys().cloned())
        .collect();
    let report = scan(&Input {
        sources,
        chinese: json_keys("crates/shared/data/zh-CN.json", None),
        others: on
            .into_iter()
            .filter(|tag| tag != "zh-CN")
            .map(|tag| {
                let keys = json_keys(&format!("crates/cards/languages/{tag}.json"), Some("sentences"));
                (tag, keys)
            })
            .collect(),
        previews,
        rules: RULES,
    });
    assert!(
        report.stale.is_empty(),
        "crates/scans/src/sentence_rules.rs names what is no longer written:\n{}",
        report.stale.join("\n")
    );
    assert!(
        report.missing.is_empty(),
        "{} sentences a player can read have no words in a language that is on (docs/ADDING_CARDS.md, row 11). Add \
         each to crates/shared/data/zh-CN.json and to `sentences` in every crates/cards/languages/<tag>.yaml that is on, \
         or, when no player reads it, to crates/scans/src/sentence_rules.rs with the reason:\n{}",
        report.missing.len(),
        report.missing.join("\n")
    );
    assert!(
        report.sentences >= 600,
        "only {} sentences found",
        report.sentences
    );
}

/// The first line of each run of `|` rows in `text`, outside code fences, whose second line is not the
/// dash row: Markdown shows those rows as raw text.
fn stray_table_rows(text: &str) -> Vec<usize> {
    let is_dash_row = |line: &str| line.contains('-') && line.chars().all(|c| "|-: ".contains(c));
    let lines: Vec<&str> = text.lines().map(str::trim_end).collect();
    let mut stray = Vec::new();
    let (mut fenced, mut in_rows) = (false, false);
    for (at, line) in lines.iter().enumerate() {
        fenced ^= line.trim_start().starts_with("```");
        let row = !fenced && line.starts_with('|');
        if row && !in_rows && !lines.get(at + 1).is_some_and(|next| is_dash_row(next)) {
            stray.push(at + 1);
        }
        in_rows = row;
    }
    stray
}

#[test]
fn every_spec_table_row_sits_in_its_table() {
    let root = repo();
    let (mut dirs, mut read) = (vec![root.join("spec")], 0);
    let mut stray: Vec<String> = Vec::new();
    while let Some(dir) = dirs.pop() {
        for entry in fs::read_dir(&dir).expect("a spec folder").flatten() {
            let path = entry.path();
            if path.is_dir() {
                dirs.push(path);
            } else if path.extension().is_some_and(|ext| ext == "md") {
                let text = fs::read_to_string(&path).expect("a spec note");
                let name = path.strip_prefix(&root).unwrap_or(&path).display();
                stray.extend(
                    stray_table_rows(&text)
                        .iter()
                        .map(|line| format!("{name}:{line}")),
                );
                read += 1;
            }
        }
    }
    assert!(read > 100, "only {read} notes found under spec/");
    assert!(
        stray.is_empty(),
        "table rows outside their table, which show as raw text; move each up into it: {stray:?}"
    );
}

#[test]
fn the_spec_table_scan_finds_a_row_after_the_closing_paragraph() {
    let table = "| Threat | Mitigation |\n| --- | :-: |\n| a | b |\n";
    let fence = "```\n| x | y |\n```\n";
    assert!(stray_table_rows(&format!("{table}\nClosing.\n{fence}")).is_empty());
    assert_eq!(stray_table_rows(&format!("{table}\nClosing.\n| c | d |\n")), [6]);
    assert_eq!(stray_table_rows(&format!("{table}\n| c | d |\n")), [5]);
}
