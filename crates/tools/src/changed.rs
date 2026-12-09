//! The cards a pull request changes, for `cargo jackioh fuzz`'s gate (#3113): the ids the gate deals
//! into both decks of a forced wave (#2387's `--cards`) and whose fused pairs it plays (#2381).
//! It also serves `cargo jackioh changed-cards` (#5099): the subcommand `shard-specs.mjs --smoke` reads
//! to add the e2e specs whose seeded games deal or name those cards.
//! It also names the fixture decks under `e2e/fixtures/decks/` a pull request adds or edits (#5924).
//!
//! `classify` names "the cards that play differently" (R1365000), but it needs the base's build and the
//! base's history, and the `rust (checks, fuzz 200)` job has a one-commit checkout and only the head's
//! binary. A card of a set that has not shipped is no change to it either (R1420), and a new card of such
//! a set is exactly what the gate should deal. So this reads the change itself, from two places:
//!
//!   1. The diff of the pull request, when `HEAD` is its merge commit (`rust (classify)` takes the base
//!      the same way, #3071): a card script whose code changed, as `catalog loc` counts it, and a
//!      catalog entry added or changed in a field that plays (`WORDING_FIELDS` is no change, a removed
//!      card has nothing to deal). Held sets count: no `ships` filter.
//!   2. The pending fragments' claims, `cards` and `plays` (R1366000): `classify --claims` (R1370000)
//!      holds those to what `classify` names, and `plays` carries the cards an engine change moves. With
//!      a base, a fragment it already held unchanged is an earlier pull request's, not this one's.
//!
//! Together that is a superset of what `classify` names. Nothing here fails the gate: a base the clone
//! lacks and cannot fetch is a warning, and the fragments' cards are played alone.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::claims::{PENDING_DIR, fragments_at};
use crate::classify::{CATALOG_PATH, WORDING_FIELDS, code_changed, script_id, show};
use crate::patches::patches_io::{Catalog, ChangeKind, NamedFragment, PendingFragment, diff_catalogs};
use crate::patches::{git, repo_root};

/// Where the card scripts live, whose diff names a card.
const SCRIPTS_DIR: &str = "crates/cards/src/scripts";

/// Where the e2e specs live, whose diff names a spec for the smoke run (#5562).
const SPECS_DIR: &str = "e2e/cypress/e2e";

/// Where the e2e fixture decks live, whose diff names the specs that play them for the smoke run (#5924).
const FIXTURES_DIR: &str = "e2e/fixtures/decks";

/// The characters of a commit's name a note shows.
const SHORT_SHA: usize = 7;

/// What a pull request changed, as the gate reads it.
#[derive(Debug, Default, PartialEq, Serialize)]
pub(crate) struct Changed {
    /// The changed catalog ids, sorted, none twice. Some may be no card a deck can hold (a token, a
    /// card the change removed): `Forcing::from_changed` leaves those out.
    pub ids: Vec<String>,
    /// The sorted file names under `e2e/cypress/e2e/` (e.g. `56-board-notices-overlay.cy.ts`)
    /// whose `.cy.ts` the pull request adds or code-changes (#5562).
    pub specs: Vec<String>,
    /// The sorted file names under `e2e/fixtures/decks/` (e.g. `08-reserves-a.json`) the pull request
    /// adds or modifies (#5924); `shard-specs.mjs` maps each to the specs quoting its deck id.
    pub fixtures: Vec<String>,
    /// Where they came from, one line each.
    pub notes: Vec<String>,
    /// Set when the base could not be read, so the diff's cards are missing.
    pub warning: Option<String>,
}

/// The cards the change at `root`'s `HEAD` touches: the fragments' claims, and with a base to read the
/// diff against, the scripts and catalog entries that moved. Where the base is known, a fragment it
/// already held and the pull request left alone is an earlier pull request's claim, which stands until
/// `patches ship` (R1370000), and is not this change's.
pub(crate) fn changed_cards(root: &Path) -> Changed {
    let mut fragments = fragments_in(root);
    let mut changed = Changed::default();
    let mut ids = BTreeSet::new();
    if let Some(base) = merge_base(root) {
        let short = &base[..base.len().min(SHORT_SHA)];
        match ensure_commit(root, &base)
            .and_then(|()| since_base(root, &base))
            .and_then(|diffed| specs_since_base(root, &base).map(|specs| (diffed, specs)))
            .and_then(|(diffed, specs)| {
                fixtures_since_base(root, &base).map(|fixtures| (diffed, specs, fixtures))
            }) {
            Ok((diffed, specs, fixtures)) => {
                changed
                    .notes
                    .push(format!("the base {short}: {} cards changed", diffed.len()));
                ids.extend(diffed);
                changed.specs = specs.into_iter().collect();
                changed.fixtures = fixtures.into_iter().collect();
                if let Ok(held) = fragments_at(root, &base) {
                    fragments.retain(|fragment| !held.contains(fragment));
                }
            }
            Err(error) => {
                changed.warning = Some(format!(
                    "could not read the base {base}: {error:#}; only the pending patches' cards are played"
                ));
            }
        }
    }
    let claimed: BTreeSet<String> = fragments
        .into_iter()
        .flat_map(|named| named.fragment.cards.into_iter().chain(named.fragment.plays))
        .collect();
    if !claimed.is_empty() {
        changed
            .notes
            .push(format!("the pending patches claim {}", claimed.len()));
    }
    ids.extend(claimed);
    changed.ids = ids.into_iter().collect();
    changed
}

const NOT_A_MERGE: &str = "HEAD is not a two-parent merge commit (a pull request's), so no card is named";

#[derive(clap::Args, Debug)]
pub struct Args {
    /// The repository root (default: the workspace this binary was built from).
    #[arg(long)]
    root: Option<PathBuf>,
    /// Print the cards, notes and warning as one JSON object.
    #[arg(long)]
    json: bool,
}

/// The cards a pull request changes, none unless `HEAD` is its merge commit and its base reads:
/// `changed_cards` alone falls back to every pending fragment's cards, which in the merge queue's
/// one-parent commit and on `main` no pull request changed (#5099).
pub(crate) fn pull_request_cards(root: &Path) -> Changed {
    if merge_base(root).is_none() {
        return Changed {
            notes: vec![NOT_A_MERGE.to_string()],
            ..Changed::default()
        };
    }
    let changed = changed_cards(root);
    if changed.warning.is_some() {
        return Changed {
            warning: changed.warning,
            ..Changed::default()
        };
    }
    changed
}

fn render(changed: &Changed, json: bool) -> anyhow::Result<String> {
    if json {
        return Ok(serde_json::to_string_pretty(changed)?);
    }
    let mut lines = vec![if changed.ids.is_empty() {
        "changed cards: none".to_string()
    } else {
        format!("changed cards: {}", changed.ids.join(", "))
    }];
    lines.push(if changed.specs.is_empty() {
        "changed specs: none".to_string()
    } else {
        format!("changed specs: {}", changed.specs.join(", "))
    });
    lines.push(if changed.fixtures.is_empty() {
        "changed fixtures: none".to_string()
    } else {
        format!("changed fixtures: {}", changed.fixtures.join(", "))
    });
    lines.extend(changed.notes.iter().cloned());
    lines.extend(
        changed
            .warning
            .iter()
            .map(|warning| format!("warning: {warning}")),
    );
    Ok(lines.join("\n"))
}

/// `jackioh changed-cards`: prints and exits 0 whatever it finds; shard-specs.mjs reads its `--json`.
pub fn run(args: Args) -> anyhow::Result<()> {
    let root = args.root.unwrap_or_else(repo_root);
    println!("{}", render(&pull_request_cards(&root), args.json)?);
    Ok(())
}

/// The pending fragments in the work tree, by file name. A file that is no fragment is passed over:
/// `patches check` names it.
fn fragments_in(root: &Path) -> Vec<NamedFragment> {
    let Ok(listing) = fs::read_dir(root.join(PENDING_DIR)) else {
        return Vec::new();
    };
    let mut fragments: Vec<NamedFragment> = listing
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !name.ends_with(".json") || name.starts_with('.') {
                return None;
            }
            let text = fs::read_to_string(entry.path()).ok()?;
            let fragment = serde_json::from_str::<PendingFragment>(&text).ok()?;
            Some(NamedFragment { name, fragment })
        })
        .collect();
    fragments.sort_by(|a, b| a.name.cmp(&b.name));
    fragments
}

/// The base of a pull request's merge commit: `HEAD`'s first parent, when it has exactly two. A push to
/// `main`, a merge queue's commit or a branch of one's own has none, and so reads the fragments alone.
/// `cat-file -p` names the parents even where the clone is shallow and does not hold them.
fn merge_base(root: &Path) -> Option<String> {
    let commit = git(root, &["cat-file", "-p", "HEAD"], &[]).ok()?;
    let parents: Vec<&str> = commit
        .lines()
        .take_while(|line| !line.is_empty())
        .filter_map(|line| line.strip_prefix("parent "))
        .collect();
    match parents.as_slice() {
        [first, _second] => Some((*first).to_string()),
        _ => None,
    }
}

/// Makes `sha` readable: a shallow checkout holds one commit, so the base is fetched, itself alone.
fn ensure_commit(root: &Path, sha: &str) -> anyhow::Result<()> {
    if git(root, &["cat-file", "-e", &format!("{sha}^{{commit}}")], &[]).is_ok() {
        return Ok(());
    }
    git(
        root,
        &["fetch", "--no-tags", "--depth=1", "origin", sha],
        &[("GIT_TERMINAL_PROMPT", "0")],
    )
    .map(|_| ())
}

/// The card ids whose script's code or whose catalog entry changed between `base` and `HEAD`.
fn since_base(root: &Path, base: &str) -> anyhow::Result<BTreeSet<String>> {
    let listing = git(
        root,
        &[
            "diff",
            "--no-renames",
            "--name-only",
            base,
            "HEAD",
            "--",
            SCRIPTS_DIR,
            CATALOG_PATH,
        ],
        &[],
    )?;
    let mut ids = BTreeSet::new();
    for path in listing.lines() {
        let (before, after) = (show(root, base, path), show(root, "HEAD", path));
        if path == CATALOG_PATH {
            ids.extend(catalog_changes(before.as_deref(), after.as_deref())?);
        } else if path.ends_with(".rs")
            && code_changed(path, before.as_deref(), after.as_deref())
            && let Some(id) = after.as_deref().and_then(script_id)
        {
            ids.insert(id);
        }
    }
    Ok(ids)
}

/// The file names under `e2e/cypress/e2e/` whose `.cy.ts` the pull request adds or whose
/// code changed between `base` and `HEAD` (#5562). `--diff-filter=AM` already leaves deletions
/// out, and `code_changed` leaves edits that only touch comments out. Matched by full file
/// name, never by two-letter prefix: two `56-` specs exist.
fn specs_since_base(root: &Path, base: &str) -> anyhow::Result<BTreeSet<String>> {
    let listing = git(
        root,
        &[
            "diff",
            "--no-renames",
            "--name-only",
            "--diff-filter=AM",
            base,
            "HEAD",
            "--",
            SPECS_DIR,
        ],
        &[],
    )?;
    let mut specs = BTreeSet::new();
    for path in listing.lines() {
        if !path.ends_with(".cy.ts") {
            continue;
        }
        let Some(name) = path.rsplit('/').next() else {
            continue;
        };
        let (before, after) = (show(root, base, path), show(root, "HEAD", path));
        if code_changed(path, before.as_deref(), after.as_deref()) {
            specs.insert(name.to_string());
        }
    }
    Ok(specs)
}

/// The file names under `e2e/fixtures/decks/` whose `.json` the pull request adds or modifies between
/// `base` and `HEAD` (#5924). `--diff-filter=AM` leaves deletions out. Any content change counts,
/// whitespace included: JSON has no comments. Matched by full file name, which `check-fixtures.mjs`
/// holds to the deck's `id`.
fn fixtures_since_base(root: &Path, base: &str) -> anyhow::Result<BTreeSet<String>> {
    let listing = git(
        root,
        &[
            "diff",
            "--no-renames",
            "--name-only",
            "--diff-filter=AM",
            base,
            "HEAD",
            "--",
            FIXTURES_DIR,
        ],
        &[],
    )?;
    Ok(listing
        .lines()
        .filter(|path| path.ends_with(".json"))
        .filter_map(|path| path.rsplit('/').next())
        .map(str::to_string)
        .collect())
}

/// The catalog entries `after` adds or changes in a field that plays, as `classify`'s stage 1 reads
/// them (R1365000): a removed entry has nothing to deal, and a wording field plays no differently.
fn catalog_changes(before: Option<&str>, after: Option<&str>) -> anyhow::Result<BTreeSet<String>> {
    let Some(after) = after else {
        return Ok(BTreeSet::new());
    };
    let parse = |text: &str| serde_json::from_str::<Catalog>(text);
    let before = before.map(parse).transpose()?;
    let after = parse(after)?;
    Ok(diff_catalogs(before.as_ref(), &after)
        .into_iter()
        .filter(|change| change.kind != ChangeKind::Removed)
        .filter(|change| match &change.fields {
            Some(fields) => fields
                .iter()
                .any(|field| !WORDING_FIELDS.contains(&field.as_str())),
            None => true,
        })
        .map(|change| change.id)
        .collect())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::process::Command;
    use std::sync::atomic::{AtomicU32, Ordering};

    use super::*;

    const CATALOG: &str = "crates/cards/catalog.json";
    const SCRIPT: &str = "crates/cards/src/scripts/core/c001.rs";
    const ZEROS: &str = "0000000000000000000000000000000000000000";

    /// A directory under the system temp dir, removed when dropped.
    struct TempRepo(PathBuf);

    impl TempRepo {
        fn new() -> TempRepo {
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!("jackioh-changed-{}-{n}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).expect("a temp dir");
            let repo = TempRepo(path);
            repo.git(&["init", "-q", "-b", "main"]);
            repo
        }

        fn path(&self) -> &Path {
            &self.0
        }

        /// `git args` in the repo, as a test author with no config of their own.
        fn git(&self, args: &[&str]) -> String {
            let output = Command::new("git")
                .args([
                    "-c",
                    "user.name=t",
                    "-c",
                    "user.email=t@t",
                    "-c",
                    "commit.gpgsign=false",
                ])
                .args(args)
                .current_dir(&self.0)
                .output()
                .expect("git runs");
            assert!(
                output.status.success(),
                "git {args:?} failed: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            String::from_utf8(output.stdout).expect("git prints text")
        }

        fn write(&self, rel: &str, text: &str) {
            let path = self.0.join(rel);
            fs::create_dir_all(path.parent().expect("a parent")).expect("a folder");
            fs::write(path, text).expect("a fixture file");
        }

        /// Commits everything as it stands and names the commit.
        fn commit(&self, message: &str) -> String {
            self.git(&["add", "-A"]);
            self.git(&["commit", "-q", "-m", message]);
            self.git(&["rev-parse", "HEAD"]).trim().to_string()
        }
    }

    impl Drop for TempRepo {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// One card's catalog entry, fields in the order a catalog writes them.
    fn entry(id: &str, cost: i32, flavor: &str) -> String {
        format!(r#""{id}": {{ "id": "{id}", "name": "Card {id}", "cost": {cost}, "flavor": "{flavor}" }}"#)
    }

    fn catalog(entries: &[String]) -> String {
        format!("{{\n{}\n}}\n", entries.join(",\n"))
    }

    fn script(id: &str, body: &str) -> String {
        format!(
            "use jackioh_engine::prelude::*;\n\npub const ID: &str = \"{id}\";\n\npub fn script() {{ {body} }}\n"
        )
    }

    /// A repo whose one commit holds Core #1's script and a catalog of it and one more card.
    fn base_repo() -> (TempRepo, String) {
        let repo = TempRepo::new();
        repo.write(
            CATALOG,
            &catalog(&[entry("core-001", 1, "a"), entry("core-002", 2, "b")]),
        );
        repo.write(SCRIPT, &script("core-001", "one()"));
        let base = repo.commit("base");
        (repo, base)
    }

    /// The ids `since_base` names for the work tree's next commit.
    fn named_after(repo: &TempRepo, base: &str) -> BTreeSet<String> {
        repo.commit("change");
        since_base(repo.path(), base).expect("the diff reads")
    }

    fn set(ids: &[&str]) -> BTreeSet<String> {
        ids.iter().map(|id| (*id).to_string()).collect()
    }

    /// A pending fragment's text claiming `cards` and `plays`, each a comma-separated list of quoted
    /// ids, or "".
    fn fragment(cards: &str, plays: &str) -> String {
        format!(r#"{{ "title": "t", "sources": "s", "notes": "n", "cards": [{cards}], "plays": [{plays}] }}"#)
    }

    fn pending(name: &str) -> String {
        format!("{PENDING_DIR}/{name}")
    }

    #[test]
    fn the_first_parent_of_a_two_parent_checkout_is_its_base_and_any_other_commit_has_none() {
        let (repo, base) = base_repo();
        assert_eq!(merge_base(repo.path()), None, "a root commit has no base");
        repo.git(&["checkout", "-q", "-b", "topic"]);
        repo.write("topic.txt", "topic");
        repo.commit("topic");
        assert_eq!(
            merge_base(repo.path()),
            None,
            "a commit with one parent is no pull request's merge"
        );
        repo.git(&["checkout", "-q", "main"]);
        repo.write("main.txt", "main");
        let main = repo.commit("main");
        repo.git(&["merge", "-q", "--no-ff", "-m", "merge", "topic"]);
        assert_eq!(
            merge_base(repo.path()).as_deref(),
            Some(main.as_str()),
            "the first parent of the merge, not the root {base}"
        );
    }

    #[test]
    fn a_merge_commit_names_the_cards_its_second_parent_changed_against_its_first() {
        let (repo, _base) = base_repo();
        repo.write(&pending("earlier.json"), &fragment(r#""core-002""#, ""));
        repo.commit("an earlier pull request's claim, merged and not yet shipped");
        repo.git(&["checkout", "-q", "-b", "topic"]);
        repo.write(SCRIPT, &script("core-001", "two()"));
        repo.write(&pending("new.json"), &fragment("", r#""held-003""#));
        repo.commit("topic");
        repo.git(&["checkout", "-q", "main"]);
        repo.write(
            CATALOG,
            &catalog(&[entry("core-001", 1, "a"), entry("core-002", 3, "b")]),
        );
        let main = repo.commit("main moves on");
        repo.git(&["merge", "-q", "--no-ff", "-m", "merge", "topic"]);
        let changed = changed_cards(repo.path());
        assert_eq!(
            changed.ids,
            ["core-001", "held-003"],
            "the script and this pull request's own claim, not main's change or an earlier claim"
        );
        assert_eq!(
            changed.notes,
            [
                format!("the base {}: 1 cards changed", &main[..SHORT_SHA]),
                "the pending patches claim 1".to_string()
            ]
        );
        assert_eq!(changed.warning, None);
    }

    #[test]
    fn a_changed_script_or_catalog_entry_names_its_card_and_a_reflow_or_a_flavor_names_none() {
        let (repo, base) = base_repo();
        repo.write(SCRIPT, &script("core-001", "two()"));
        assert_eq!(named_after(&repo, &base), set(&["core-001"]), "a code edit");

        let (repo, base) = base_repo();
        repo.write(
            SCRIPT,
            "use jackioh_engine::prelude::*;\nuse std::fmt;\n\npub const ID: &str = \"core-001\";\n\npub fn script() {\n    one()\n}\n",
        );
        assert_eq!(
            named_after(&repo, &base),
            set(&[]),
            "a reflow and a `use` line are no code"
        );

        let (repo, base) = base_repo();
        repo.write(
            CATALOG,
            &catalog(&[entry("core-001", 1, "a"), entry("core-002", 3, "b")]),
        );
        assert_eq!(named_after(&repo, &base), set(&["core-002"]), "a cost change");

        let (repo, base) = base_repo();
        repo.write(
            CATALOG,
            &catalog(&[entry("core-001", 1, "new"), entry("core-002", 2, "b")]),
        );
        assert_eq!(named_after(&repo, &base), set(&[]), "a flavor-only edit");

        let (repo, base) = base_repo();
        repo.write(
            CATALOG,
            &catalog(&[
                entry("core-001", 1, "a"),
                entry("core-002", 2, "b"),
                entry("held-003", 3, "c"),
            ]),
        );
        assert_eq!(named_after(&repo, &base), set(&["held-003"]), "a new card");

        let (repo, base) = base_repo();
        repo.write(CATALOG, &catalog(&[entry("core-001", 1, "a")]));
        assert_eq!(named_after(&repo, &base), set(&[]), "a removed card");
    }

    #[test]
    fn the_pending_patches_claims_join_the_changed_cards_and_a_bad_fragment_is_passed_over() {
        let (repo, _base) = base_repo();
        repo.write(
            &pending("a.json"),
            &fragment(r#""core-002""#, r#""core-001", "core-002""#),
        );
        repo.write(&pending("b.json"), &fragment("", r#""held-003""#));
        repo.write(&pending("c.json"), "{ not json");
        repo.write(&pending("d.json"), r#"{ "title": "no cards" }"#);
        repo.write(&pending("notes.txt"), "ignored");
        let changed = changed_cards(repo.path());
        assert_eq!(changed.ids, ["core-001", "core-002", "held-003"]);
        assert_eq!(changed.notes, ["the pending patches claim 3"]);
        assert_eq!(changed.warning, None);

        let none = changed_cards(TempRepo::new().path());
        assert_eq!(none, Changed::default());
    }

    fn core_077(health: i32) -> String {
        format!(
            r#""core-077": {{ "id": "core-077", "name": "Professor Curvature", "cost": 3, "health": {health} }}"#
        )
    }

    fn plant_merge_over_missing_base(repo: &TempRepo) {
        let tree = repo.git(&["rev-parse", "HEAD^{tree}"]);
        let head = repo.git(&["rev-parse", "HEAD"]);
        let head = head.trim();
        let planted = Command::new("git")
            .args(["hash-object", "-t", "commit", "-w", "--stdin", "--literally"])
            .current_dir(repo.path())
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .and_then(|mut child| {
                use std::io::Write;
                let text = format!(
                    "tree {}\nparent {ZEROS}\nparent {head}\nauthor t <t@t> 0 +0000\ncommitter t <t@t> 0 +0000\n\nplanted\n",
                    tree.trim()
                );
                child.stdin.take().expect("a stdin").write_all(text.as_bytes())?;
                child.wait_with_output()
            })
            .expect("git hash-object runs");
        let planted = String::from_utf8(planted.stdout).expect("a name");
        repo.git(&["checkout", "-q", "--detach", planted.trim()]);
    }

    #[test]
    fn a_base_the_clone_lacks_and_cannot_fetch_is_reported_not_fatal() {
        let (repo, _base) = base_repo();
        assert!(ensure_commit(repo.path(), ZEROS).is_err());
        let held = repo.git(&["rev-parse", "HEAD"]);
        assert!(
            ensure_commit(repo.path(), held.trim()).is_ok(),
            "a commit held needs no fetch"
        );

        plant_merge_over_missing_base(&repo);
        assert_eq!(merge_base(repo.path()).as_deref(), Some(ZEROS));
        let changed = changed_cards(repo.path());
        let warning = changed.warning.expect("a warning");
        assert!(warning.contains(ZEROS), "{warning}");
        assert!(warning.contains("only the pending patches' cards"), "{warning}");
        assert!(changed.ids.is_empty());
    }

    #[test]
    fn a_pull_requests_merge_names_the_card_whose_health_its_second_parent_changed() {
        let repo = TempRepo::new();
        repo.write(CATALOG, &catalog(&[entry("core-001", 1, "a"), core_077(3)]));
        repo.write(SCRIPT, &script("core-001", "one()"));
        repo.commit("base");
        repo.git(&["checkout", "-q", "-b", "topic"]);
        repo.write(CATALOG, &catalog(&[entry("core-001", 1, "a"), core_077(5)]));
        repo.commit("topic");
        repo.git(&["checkout", "-q", "main"]);
        repo.write("main.txt", "main");
        repo.commit("main moves on");
        repo.git(&["merge", "-q", "--no-ff", "-m", "merge", "topic"]);

        let cards = pull_request_cards(repo.path());
        assert_eq!(cards.ids, ["core-077"]);
        assert_eq!(cards.warning, None);

        let rendered = render(&cards, true).expect("renders json");
        let parsed: serde_json::Value = serde_json::from_str(&rendered).expect("valid json");
        assert_eq!(parsed["ids"], serde_json::json!(["core-077"]));
        assert!(parsed["warning"].is_null());
    }

    #[test]
    fn a_merge_commit_names_added_and_code_changed_specs_but_not_comment_only_or_deleted_ones() {
        const SPEC_56: &str = "e2e/cypress/e2e/56-board-notices-overlay.cy.ts";
        const SPEC_17: &str = "e2e/cypress/e2e/17-card-showcase-and-hovers.cy.ts";
        const SPEC_02: &str = "e2e/cypress/e2e/02-prompts.cy.ts";
        const SPEC_99: &str = "e2e/cypress/e2e/99-online-smoke.cy.ts";
        fn spec(seed: &str) -> String {
            format!(
                "import {{ seedFor }} from '../support/seed';\n\ndescribe('spec', () => {{\n  it('plays', () => {{\n    seedFor('{seed}');\n  }});\n}});\n"
            )
        }
        let repo = TempRepo::new();
        repo.write(SPEC_56, &spec("56-board-notices"));
        repo.write(SPEC_17, &spec("17-showcase"));
        repo.write(SPEC_02, &spec("02-prompts"));
        repo.commit("base");
        assert_eq!(
            pull_request_cards(repo.path()).specs,
            Vec::<String>::new(),
            "HEAD with one parent names no specs"
        );
        repo.git(&["checkout", "-q", "-b", "topic"]);
        repo.write(SPEC_99, &spec("99-smoke"));
        repo.write(SPEC_56, &spec("32-tribute-18"));
        repo.write(SPEC_17, &(spec("17-showcase") + "// a note about the showcase\n"));
        fs::remove_file(repo.path().join(SPEC_02)).expect("remove the deleted spec");
        repo.commit("topic");
        repo.git(&["checkout", "-q", "main"]);
        repo.git(&["merge", "-q", "--no-ff", "-m", "merge", "topic"]);
        let cards = pull_request_cards(repo.path());
        assert_eq!(
            cards.specs,
            ["56-board-notices-overlay.cy.ts", "99-online-smoke.cy.ts"],
            "an added spec and a code-changed one, not a comments-only edit or a deletion"
        );
        assert!(
            render(&cards, false)
                .expect("renders text")
                .contains("changed specs: 56-board-notices-overlay.cy.ts, 99-online-smoke.cy.ts")
        );
        let rendered = render(&cards, true).expect("renders json");
        let parsed: serde_json::Value = serde_json::from_str(&rendered).expect("valid json");
        assert_eq!(
            parsed["specs"],
            serde_json::json!(["56-board-notices-overlay.cy.ts", "99-online-smoke.cy.ts"])
        );
    }

    #[test]
    fn a_merge_commit_names_the_fixture_decks_it_adds_or_modifies_but_not_deleted_ones_or_other_files() {
        const FIX_A: &str = "e2e/fixtures/decks/08-reserves-a.json";
        const FIX_B: &str = "e2e/fixtures/decks/08-do-nothing-b.json";
        const FIX_C: &str = "e2e/fixtures/decks/01-aggro-a.json";
        const FIX_NEW: &str = "e2e/fixtures/decks/99-new.json";
        const OTHER: &str = "e2e/fixtures/decks/notes.txt";
        const OUTSIDE: &str = "e2e/fixtures/other.json";
        let repo = TempRepo::new();
        repo.write(FIX_A, r#"{"id":"08-reserves-a"}"#);
        repo.write(FIX_B, r#"{"id":"08-do-nothing-b"}"#);
        repo.write(FIX_C, r#"{"id":"01-aggro-a"}"#);
        repo.write(OTHER, "a note");
        repo.write(OUTSIDE, "{}");
        repo.commit("base");
        assert_eq!(
            pull_request_cards(repo.path()).fixtures,
            Vec::<String>::new(),
            "HEAD with one parent names no fixtures"
        );
        repo.git(&["checkout", "-q", "-b", "topic"]);
        repo.write(FIX_A, "{\n  \"id\": \"08-reserves-a\"\n}\n");
        repo.write(FIX_B, r#"{"id":"08-do-nothing-b","spec":"x"}"#);
        repo.write(FIX_NEW, r#"{"id":"99-new"}"#);
        fs::remove_file(repo.path().join(FIX_C)).expect("remove the deleted fixture");
        repo.write(OTHER, "another note");
        repo.write(OUTSIDE, r#"{"a":1}"#);
        repo.commit("topic");
        repo.git(&["checkout", "-q", "main"]);
        repo.git(&["merge", "-q", "--no-ff", "-m", "merge", "topic"]);
        let cards = pull_request_cards(repo.path());
        assert_eq!(
            cards.fixtures,
            ["08-do-nothing-b.json", "08-reserves-a.json", "99-new.json"],
            "an edit, a whitespace-only edit and an add, not a deletion, a non-json file or one outside decks/"
        );
        assert!(
            render(&cards, false)
                .expect("renders text")
                .contains("changed fixtures: 08-do-nothing-b.json, 08-reserves-a.json, 99-new.json")
        );
        let rendered = render(&cards, true).expect("renders json");
        let parsed: serde_json::Value = serde_json::from_str(&rendered).expect("valid json");
        assert_eq!(
            parsed["fixtures"],
            serde_json::json!(["08-do-nothing-b.json", "08-reserves-a.json", "99-new.json"])
        );
    }

    #[test]
    fn a_commit_that_is_no_merge_names_no_card_even_with_pending_patches() {
        let (repo, _base) = base_repo();
        repo.write(&pending("a.json"), &fragment(r#""core-002""#, ""));
        repo.commit("pending patch");

        assert_eq!(changed_cards(repo.path()).ids, ["core-002"]);
        assert_eq!(
            pull_request_cards(repo.path()),
            Changed {
                ids: vec![],
                specs: vec![],
                fixtures: vec![],
                notes: vec![NOT_A_MERGE.to_string()],
                warning: None,
            }
        );
        assert!(
            run(Args {
                root: Some(repo.path().to_path_buf()),
                json: true,
            })
            .is_ok()
        );
    }

    #[test]
    fn an_unreadable_base_names_no_card_even_with_pending_patches() {
        let (repo, _base) = base_repo();
        repo.write(&pending("a.json"), &fragment(r#""core-002""#, ""));
        repo.commit("pending patch");

        plant_merge_over_missing_base(&repo);
        let cards = pull_request_cards(repo.path());
        assert!(cards.ids.is_empty());
        assert!(cards.notes.is_empty());
        let warning = cards.warning.expect("a warning");
        assert!(warning.contains(ZEROS), "{warning}");
    }

    #[test]
    fn plain_output_lists_the_ids_the_notes_and_the_warning() {
        let changed = Changed {
            ids: vec!["core-077".to_string()],
            specs: vec!["56-board-notices-overlay.cy.ts".to_string()],
            fixtures: vec!["08-reserves-a.json".to_string()],
            notes: vec!["n".to_string()],
            warning: Some("w".to_string()),
        };
        assert_eq!(
            render(&changed, false).unwrap(),
            "changed cards: core-077\nchanged specs: 56-board-notices-overlay.cy.ts\nchanged fixtures: 08-reserves-a.json\nn\nwarning: w"
        );
        assert_eq!(
            render(&Changed::default(), false).unwrap(),
            "changed cards: none\nchanged specs: none\nchanged fixtures: none"
        );
    }
}
