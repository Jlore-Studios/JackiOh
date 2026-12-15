//! `cargo jackioh comments diff` and `comments report` (#5312, tracker #5311): is a branch's change only
//! comments and whitespace, and how much of each crate and app is comment.
//!
//! **`diff --base <rev> [--paths <glob>]`** compares every file the branch changed, the working tree
//! against the merge base with `<rev>` (an uncommitted or untracked file counts), by what is left of it
//! once comments and whitespace are gone, and prints each as `comments-only` or `code changed`. Exit status
//! 1 if any is `code changed`. Doc comments are comments.
//!
//!  - Rust: the token streams `proc-macro2` lexes, with each `///`, `//!` and `#[doc = …]` left out. A file
//!    that does not lex is `code changed`.
//!  - TypeScript, JavaScript (`.ts .tsx .js .mjs .cjs .jsx .mts .cts`): `scripts/comments-ts.mjs`, a
//!    digest of `typescript`'s syntax-tree leaves. Needs `pnpm install`.
//!  - Go: `scripts/comments-go.go`, a digest of `go/scanner`'s tokens with comments skipped. Needs `go`. The
//!    script is here and not in `bot/`, which the night bot may not change.
//!  - Any other file is `code changed`.
//!
//! **`report [--paths <glob>] [--json]`** counts, for each unit (the first two path segments of a Rust or
//! TypeScript/JavaScript source under `crates/` or `apps/`: `crates/ai`, `apps/web`), the comment bytes, the
//! total bytes and their ratio, the density. A comment's bytes run from its opening `//` or `/*` to its end,
//! without the line break, so indentation does not count, and a block comment's interior lines count whole.
//! Generated files (`apps/web/src/wire/generated/`, or a first line that says so, `GENERATED_HEADERS`),
//! build output and dependencies are left out, and so is everything outside `crates/` and `apps/`
//! (`bot/`, `scripts/`, `e2e/`).
//!
//! The counters are lexers of their own, in plain Rust, not the tools above: the ratchet that reads the
//! report (`tests/acceptance.rs`) runs in CI jobs that have no `node_modules`. They are exact for Rust and,
//! for TypeScript, but for JSX text, whose `//` or apostrophe a lexer cannot tell from code: the damage
//! stops at the end of the line, and the count is the same on every run.
//!
//! **`report --lower-ceilings`** writes `crates/tools/comment-density.json`, each unit's ceiling in parts
//! per million, rounded up, as the lower of the file's and the tree's, and refuses while any unit is above
//! its ceiling. `tests/acceptance.rs` fails when a unit's density rises above its ceiling, so a change
//! that lowers one lowers the ceiling to match and the file only goes down.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail};
use proc_macro2::{Delimiter, Spacing, TokenStream, TokenTree};
use serde::Serialize;

use crate::patches::{git, repo_root};

/// `jackioh comments diff | report`.
#[derive(clap::Args)]
pub struct Args {
    #[command(subcommand)]
    pub command: CommentsCommand,
}

#[derive(clap::Subcommand)]
pub enum CommentsCommand {
    /// Each file the branch changed since the merge base, as `comments-only` or `code changed`; exits 1 if any changed more than comments and whitespace (#5312).
    Diff(DiffArgs),
    /// Comment bytes, total bytes and density per crate and app; `--lower-ceilings` writes the ratchet's ceilings (#5312).
    Report(ReportArgs),
    /// The ratchet (#5312): exits 1 naming each unit above its ceiling in `crates/tools/comment-density.json`,
    /// each with none and each ceiling of a unit that is gone. The bots' gates run it before they push.
    Check,
}

#[derive(clap::Args)]
pub struct DiffArgs {
    /// The base revision; the diff starts at its merge base with HEAD.
    #[arg(long, default_value = DEFAULT_BASE)]
    pub base: String,
    /// Only the files matching this glob (`*` and `?` stay within a path segment, `**` crosses them; a
    /// directory's glob takes everything under it).
    #[arg(long)]
    pub paths: Option<String>,
}

#[derive(clap::Args)]
pub struct ReportArgs {
    /// Only the files matching this glob (as in `diff`).
    #[arg(long)]
    pub paths: Option<String>,
    /// The report as JSON: `{"units": {"crates/ai": {"comment", "total", "ppm"}}}`.
    #[arg(long)]
    pub json: bool,
    /// Rewrite `crates/tools/comment-density.json` with the lower of each unit's ceiling and its density now.
    #[arg(long, conflicts_with_all = ["paths", "json"])]
    pub lower_ceilings: bool,
}

pub fn run(args: Args) -> Result<()> {
    let root = repo_root();
    match args.command {
        CommentsCommand::Diff(args) => run_diff(&root, &args.base, args.paths.as_deref()),
        CommentsCommand::Report(args) => run_report(&root, &args),
        CommentsCommand::Check => run_check(&root),
    }
}

/// The revision `diff` starts from when `--base` is not given: what a pull request merges into.
const DEFAULT_BASE: &str = "origin/main";

/// The ceilings the ratchet holds.
pub const CEILINGS_FILE: &str = "crates/tools/comment-density.json";

/// Densities are held in parts per million, so a ceiling is an integer.
const PPM: u128 = 1_000_000;

/// The directories under `crates/` and `apps/` that hold no source of ours, at any depth.
const SKIPPED_DIRS: &[&str] = &[
    "target",
    "node_modules",
    "dist",
    "coverage",
    ".vite",
    ".wrangler",
    ".stryker-tmp",
];

/// The one directory skipped by its path: the engine as WebAssembly.
const SKIPPED_PATH: &str = "apps/web/src/wasm/pkg";

/// Generated files, which no author comments: under this directory (ts-rs's output) or opening with one
/// of `GENERATED_HEADERS`.
const GENERATED_DIR: &str = "apps/web/src/wire/generated/";
const GENERATED_HEADERS: &[&str] = &["// GENERATED", "// Generated by", "// This file was generated"];

/* languages and scope */

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Lang {
    Rust,
    Ts,
    Go,
}

fn lang_of(path: &str) -> Option<Lang> {
    let extension = path.rsplit_once('.')?.1;
    match extension {
        "rs" => Some(Lang::Rust),
        "ts" | "tsx" | "js" | "mjs" | "cjs" | "jsx" | "mts" | "cts" => Some(Lang::Ts),
        "go" => Some(Lang::Go),
        _ => None,
    }
}

/// `path` matches `pattern`, or an ancestor directory of it does (`a/**/b` matches `a/b`).
fn glob_match(pattern: &str, path: &str) -> bool {
    let bytes = path.as_bytes();
    let ends = bytes
        .iter()
        .enumerate()
        .filter(|(_, byte)| **byte == b'/')
        .map(|(at, _)| at)
        .chain(std::iter::once(bytes.len()));
    ends.into_iter()
        .any(|end| glob_here(pattern.as_bytes(), &bytes[..end]))
}

fn glob_here(pattern: &[u8], text: &[u8]) -> bool {
    match pattern.first() {
        None => text.is_empty(),
        Some(b'*') if pattern.get(1) == Some(&b'*') => {
            let rest = &pattern[2..];
            let after_slash = rest.strip_prefix(b"/");
            (0..=text.len()).any(|at| {
                glob_here(rest, &text[at..]) || after_slash.is_some_and(|rest| glob_here(rest, &text[at..]))
            })
        }
        Some(b'*') => {
            let segment = text.iter().position(|byte| *byte == b'/').unwrap_or(text.len());
            (0..=segment).any(|at| glob_here(&pattern[1..], &text[at..]))
        }
        Some(b'?') => text.first().is_some_and(|byte| *byte != b'/') && glob_here(&pattern[1..], &text[1..]),
        Some(byte) => text.first() == Some(byte) && glob_here(&pattern[1..], &text[1..]),
    }
}

fn in_scope(paths: Option<&str>, path: &str) -> bool {
    paths.is_none_or(|glob| glob_match(glob, path))
}

/* Rust tokens */

/// The tokens of Rust source without comments or whitespace, one per line, a group's contents between
/// `g:<delimiter>` and `/g`. Doc comments, which the lexer reads as `#[doc = "…"]`, are left out too.
fn rust_tokens(src: &str) -> Result<String, String> {
    let stream: TokenStream = src
        .parse()
        .map_err(|error: proc_macro2::LexError| error.to_string())?;
    let mut out = String::new();
    write_tokens(stream, &mut out);
    Ok(out)
}

/// How many trees a doc comment takes, if one starts there: `#`, then `!` for an inner one, then a
/// bracket group opening `doc =`.
fn doc_comment_len(trees: &[TokenTree]) -> Option<usize> {
    let TokenTree::Punct(hash) = trees.first()? else {
        return None;
    };
    if hash.as_char() != '#' {
        return None;
    }
    let mut at = 1;
    if matches!(trees.get(at), Some(TokenTree::Punct(bang)) if bang.as_char() == '!') {
        at += 1;
    }
    let Some(TokenTree::Group(group)) = trees.get(at) else {
        return None;
    };
    if group.delimiter() != Delimiter::Bracket {
        return None;
    }
    let mut inside = group.stream().into_iter();
    let is_doc = matches!(inside.next(), Some(TokenTree::Ident(name)) if name == "doc")
        && matches!(inside.next(), Some(TokenTree::Punct(equals)) if equals.as_char() == '=');
    is_doc.then_some(at + 1)
}

fn write_tokens(stream: TokenStream, out: &mut String) {
    let trees: Vec<TokenTree> = stream.into_iter().collect();
    let mut at = 0;
    while at < trees.len() {
        if let Some(len) = doc_comment_len(&trees[at..]) {
            at += len;
            continue;
        }
        match &trees[at] {
            TokenTree::Ident(name) => {
                let _ = writeln!(out, "i:{name}");
            }
            TokenTree::Punct(punct) => {
                let spacing = if punct.spacing() == Spacing::Joint {
                    'j'
                } else {
                    'a'
                };
                let _ = writeln!(out, "p:{}:{spacing}", punct.as_char());
            }
            TokenTree::Literal(literal) => {
                let _ = writeln!(out, "l:{literal}");
            }
            TokenTree::Group(group) => {
                let _ = writeln!(out, "g:{:?}", group.delimiter());
                write_tokens(group.stream(), out);
                out.push_str("/g\n");
            }
        }
        at += 1;
    }
}

/* the scripts */

/// Each `(name, text)` through a script that reads `[{"name","text"}]` on stdin and prints one digest
/// (`null` for a file that does not parse) per entry; `None` is `null`.
fn script_digests(
    mut command: Command,
    tool: &str,
    items: &[(String, String)],
) -> Result<Vec<Option<String>>> {
    #[derive(Serialize)]
    struct Item<'a> {
        name: &'a str,
        text: &'a str,
    }
    let input = serde_json::to_vec(
        &items
            .iter()
            .map(|(name, text)| Item { name, text })
            .collect::<Vec<_>>(),
    )?;
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| format!("{tool} could not run: is it installed?"))?;
    // The scripts read all of stdin before they print, so writing it all first cannot fill a pipe.
    child.stdin.take().context("no stdin")?.write_all(&input)?;
    let output = child.wait_with_output()?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    if !output.status.success() {
        if stderr.contains("typescript") {
            bail!("{tool} could not load `typescript`: run `pnpm install`\n{stderr}");
        }
        bail!("{tool} failed ({}): {}", output.status, stderr.trim());
    }
    let digests: Vec<Option<String>> =
        serde_json::from_slice(&output.stdout).with_context(|| format!("{tool}'s output"))?;
    if digests.len() != items.len() {
        bail!(
            "{tool} answered {} digests for {} files",
            digests.len(),
            items.len()
        );
    }
    Ok(digests)
}

fn ts_digests(root: &Path, items: &[(String, String)]) -> Result<Vec<Option<String>>> {
    let mut command = Command::new("node");
    command
        .arg(root.join("scripts/comments-ts.mjs"))
        .current_dir(root);
    script_digests(command, "node scripts/comments-ts.mjs", items)
}

fn go_digests(root: &Path, items: &[(String, String)]) -> Result<Vec<Option<String>>> {
    let mut command = Command::new("go");
    command
        .arg("run")
        .arg(root.join("scripts/comments-go.go"))
        .current_dir(root);
    script_digests(command, "go run scripts/comments-go.go", items)
}

/* diff */

/// Every file changed since `merge_base`, in the working tree and untracked, sorted.
pub(crate) fn changed_files(root: &Path, merge_base: &str) -> Result<BTreeSet<String>> {
    let tracked = git(
        root,
        &["diff", "--no-renames", "--name-only", "-z", merge_base],
        &[],
    )?;
    let untracked = git(root, &["ls-files", "--others", "--exclude-standard", "-z"], &[])?;
    Ok(tracked
        .split('\0')
        .chain(untracked.split('\0'))
        .filter(|name| !name.is_empty())
        .map(str::to_string)
        .collect())
}

/// A file's name and one side's text, as the scripts read them.
type Source = (String, String);

/// `(path, comments_only)` for each file changed since the merge base of `base` and HEAD, within `paths`.
fn compare(root: &Path, base: &str, paths: Option<&str>) -> Result<Vec<(String, bool)>> {
    let merge_base = git(root, &["merge-base", base, "HEAD"], &[])
        .map_or_else(|_| base.to_string(), |out| out.trim().to_string());
    let files: Vec<String> = changed_files(root, &merge_base)?
        .into_iter()
        .filter(|path| in_scope(paths, path))
        .collect();
    let mut verdicts: BTreeMap<String, bool> = BTreeMap::new();
    let (mut ts, mut go): (Vec<Source>, Vec<Source>) = (Vec::new(), Vec::new());
    // Where each script entry goes: the file it is a side of, before then after.
    let (mut ts_files, mut go_files): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
    for path in &files {
        // A side that does not exist is empty; bytes that are not text are code.
        let before = crate::classify::show(root, &merge_base, path).unwrap_or_default();
        let after = match fs::read(root.join(path)) {
            Ok(bytes) => String::from_utf8(bytes).ok(),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Some(String::new()),
            Err(_) => None,
        };
        let Some(after) = after else {
            verdicts.insert(path.clone(), false);
            continue;
        };
        match lang_of(path) {
            None => {
                verdicts.insert(path.clone(), false);
            }
            Some(Lang::Rust) => {
                let same = match (rust_tokens(&before), rust_tokens(&after)) {
                    (Ok(before), Ok(after)) => before == after,
                    _ => false,
                };
                verdicts.insert(path.clone(), same);
            }
            Some(Lang::Ts) => {
                ts.push((path.clone(), before));
                ts.push((path.clone(), after));
                ts_files.push(path.clone());
            }
            Some(Lang::Go) => {
                go.push((path.clone(), before));
                go.push((path.clone(), after));
                go_files.push(path.clone());
            }
        }
    }
    for (items, names, digests) in [
        (
            &ts,
            &ts_files,
            if ts.is_empty() {
                Vec::new()
            } else {
                ts_digests(&repo_root(), &ts)?
            },
        ),
        (
            &go,
            &go_files,
            if go.is_empty() {
                Vec::new()
            } else {
                go_digests(&repo_root(), &go)?
            },
        ),
    ] {
        debug_assert_eq!(items.len(), digests.len());
        for (name, pair) in names.iter().zip(digests.chunks(2)) {
            verdicts.insert(name.clone(), pair[0].is_some() && pair[0] == pair[1]);
        }
    }
    Ok(verdicts.into_iter().collect())
}

fn run_diff(root: &Path, base: &str, paths: Option<&str>) -> Result<()> {
    let verdicts = compare(root, base, paths)?;
    if verdicts.is_empty() {
        println!("no changed files");
    }
    for (path, comments_only) in &verdicts {
        println!(
            "{}  {path}",
            if *comments_only {
                "comments-only"
            } else {
                "code changed  "
            }
        );
    }
    let changed = verdicts
        .iter()
        .filter(|(_, comments_only)| !comments_only)
        .count();
    if changed > 0 {
        bail!("{changed} file(s) changed more than comments and whitespace");
    }
    Ok(())
}

/* comment bytes */

fn is_ident_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'$' || byte >= 0x80
}

/// The bytes of a `//` comment from `at`, line break and a `\r` before it left out; `end` is the index of
/// the line break (or the end of the text).
fn line_comment_end(bytes: &[u8], at: usize) -> (usize, usize) {
    let mut end = at;
    while end < bytes.len() && bytes[end] != b'\n' {
        end += 1;
    }
    let counted = if end > at && bytes[end - 1] == b'\r' {
        end - 1
    } else {
        end
    };
    (counted, end)
}

/// Where the string opening at `at` ends (just past its closing quote), `\` escaping the next byte.
/// `stop_at_newline`: an unterminated TypeScript string ends at its line.
fn string_end(bytes: &[u8], at: usize, stop_at_newline: bool) -> usize {
    let quote = bytes[at];
    let mut i = at + 1;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            byte if byte == quote => return i + 1,
            b'\n' if stop_at_newline => return i,
            _ => i += 1,
        }
    }
    bytes.len()
}

/// The comment bytes of Rust source: `//` to the end of its line and `/* */`, nested, whole; doc comments
/// too. Strings, raw strings, byte strings and chars are skipped, a `'` that opens no char being a lifetime.
fn rust_comment_bytes(src: &str) -> u64 {
    let bytes = src.as_bytes();
    let n = bytes.len();
    let (mut i, mut total) = (0, 0_u64);
    while i < n {
        match bytes[i] {
            b'/' if bytes.get(i + 1) == Some(&b'/') => {
                let (counted, end) = line_comment_end(bytes, i);
                total += (counted - i) as u64;
                i = end;
            }
            b'/' if bytes.get(i + 1) == Some(&b'*') => {
                let start = i;
                let mut depth = 1;
                i += 2;
                while i < n && depth > 0 {
                    if bytes[i] == b'/' && bytes.get(i + 1) == Some(&b'*') {
                        depth += 1;
                        i += 2;
                    } else if bytes[i] == b'*' && bytes.get(i + 1) == Some(&b'/') {
                        depth -= 1;
                        i += 2;
                    } else {
                        i += 1;
                    }
                }
                total += (i.min(n) - start) as u64;
            }
            b'"' => i = string_end(bytes, i, false),
            b'r' | b'b' | b'c' if i == 0 || !is_ident_byte(bytes[i - 1]) => {
                let after_prefix = if bytes[i] == b'r' { i } else { i + 1 };
                if bytes.get(after_prefix) == Some(&b'r') {
                    let mut j = after_prefix + 1;
                    while bytes.get(j) == Some(&b'#') {
                        j += 1;
                    }
                    let hashes = j - after_prefix - 1;
                    if bytes.get(j) == Some(&b'"') {
                        i = j + 1;
                        while i < n {
                            if bytes[i] == b'"'
                                && bytes[i + 1..].iter().take(hashes).filter(|b| **b == b'#').count()
                                    == hashes
                            {
                                i += 1 + hashes;
                                break;
                            }
                            i += 1;
                        }
                        continue;
                    }
                    i += 1;
                } else if after_prefix > i && matches!(bytes.get(after_prefix), Some(b'"' | b'\'')) {
                    i = after_prefix;
                } else {
                    i += 1;
                }
            }
            b'\'' => {
                if bytes.get(i + 1) == Some(&b'\\') {
                    i += 3;
                    while i < n && bytes[i] != b'\'' {
                        i += 1;
                    }
                    i += 1;
                } else if let Some(next) = src.get(i + 1..).and_then(|rest| rest.chars().next()) {
                    if bytes.get(i + 1 + next.len_utf8()) == Some(&b'\'') {
                        i += 2 + next.len_utf8();
                    } else {
                        i += 1;
                    }
                } else {
                    i += 1;
                }
            }
            _ => i += 1,
        }
    }
    total
}

/// Words after which a `/` opens a regular expression and does not divide.
const REGEX_KEYWORDS: &[&str] = &[
    "return", "typeof", "case", "do", "else", "in", "of", "void", "delete", "throw", "new", "yield", "await",
];

/// The bytes before which a `/` opens a regular expression.
const REGEX_PRECEDERS: &[u8] = b"(,=:[!&|?{};+-*%<>~^";

/// Where a template literal's text ends, scanning from `at` (just past a backtick or a `}` closing a
/// `${`): the index past its closing backtick, or past the next `${` (the `true`).
fn template_text(bytes: &[u8], at: usize) -> (usize, bool) {
    let mut i = at;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b'`' => return (i + 1, false),
            b'$' if bytes.get(i + 1) == Some(&b'{') => return (i + 2, true),
            _ => i += 1,
        }
    }
    (bytes.len(), false)
}

/// Each comment's byte range in TypeScript or JavaScript source, from its opening `//` or `/*` to its end:
/// the shared scanner behind [`ts_comment_bytes`] and [`ts_without_comments`]. `//` runs to the end of
/// its line and `/* */` is not nested. Strings, template literals (code inside `${ }` is code again) and
/// regular expressions are skipped; a `/` starts a regular expression where `REGEX_PRECEDERS` or
/// `REGEX_KEYWORDS` say so, but not in `</` or `/>`. Inexact only where JSX text holds a quote or `//`.
fn ts_comment_ranges(src: &str) -> Vec<(usize, usize)> {
    let bytes = src.as_bytes();
    let n = bytes.len();
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    let mut i = 0;
    // The `{` still open in each `${ }` being read.
    let mut templates: Vec<u32> = Vec::new();
    // The last significant byte (`a` for a word or a number, 0 before any) and, for a word, the word.
    let (mut last, mut word) = (0_u8, "");
    while i < n {
        let byte = bytes[i];
        match byte {
            b' ' | b'\t' | b'\n' | b'\r' => i += 1,
            b'/' if bytes.get(i + 1) == Some(&b'/') => {
                let (counted, end) = line_comment_end(bytes, i);
                ranges.push((i, counted));
                i = end;
            }
            b'/' if bytes.get(i + 1) == Some(&b'*') => {
                let start = i;
                i += 2;
                while i < n && !(bytes[i] == b'*' && bytes.get(i + 1) == Some(&b'/')) {
                    i += 1;
                }
                i = (i + 2).min(n);
                ranges.push((start, i));
            }
            b'/' => {
                let regex = bytes.get(i + 1) != Some(&b'>')
                    && last != b'<'
                    && if last == b'a' {
                        REGEX_KEYWORDS.contains(&word)
                    } else {
                        last == 0 || REGEX_PRECEDERS.contains(&last)
                    };
                if regex {
                    let mut in_class = false;
                    i += 1;
                    while i < n && bytes[i] != b'\n' {
                        match bytes[i] {
                            b'\\' => i += 1,
                            b'[' => in_class = true,
                            b']' => in_class = false,
                            b'/' if !in_class => {
                                i += 1;
                                break;
                            }
                            _ => {}
                        }
                        i += 1;
                    }
                    last = b'"';
                } else {
                    last = b'/';
                    i += 1;
                }
            }
            b'\'' | b'"' => {
                i = string_end(bytes, i, true);
                last = b'"';
            }
            b'`' => {
                let (end, expression) = template_text(bytes, i + 1);
                i = end;
                if expression {
                    templates.push(0);
                }
                last = b'"';
            }
            b'{' => {
                if let Some(open) = templates.last_mut() {
                    *open += 1;
                }
                last = byte;
                i += 1;
            }
            b'}' => {
                last = byte;
                i += 1;
                match templates.last_mut() {
                    Some(0) => {
                        templates.pop();
                        let (end, expression) = template_text(bytes, i);
                        i = end;
                        if expression {
                            templates.push(0);
                        }
                        last = b'"';
                    }
                    Some(open) => *open -= 1,
                    None => {}
                }
            }
            _ if is_ident_byte(byte) => {
                let start = i;
                while i < n && is_ident_byte(bytes[i]) {
                    i += 1;
                }
                word = &src[start..i];
                last = b'a';
            }
            _ => {
                last = byte;
                i += 1;
            }
        }
    }
    ranges
}

/// The comment bytes of TypeScript or JavaScript source, summed over [`ts_comment_ranges`]: what
/// `comments report` counts, byte-identical by sharing the scanner.
fn ts_comment_bytes(src: &str) -> u64 {
    ts_comment_ranges(src)
        .iter()
        .map(|(start, end)| (end - start) as u64)
        .sum()
}

/// Each line of TypeScript or JavaScript source with its comments taken out, trimmed, blank ones left
/// out: what `classify` compares for a `.ts` or `.tsx` file (R5586000). Comment ranges start and end at
/// ASCII delimiters, so masking bytes never splits a multibyte character.
pub(crate) fn ts_without_comments(source: &str) -> Vec<String> {
    let bytes = source.as_bytes();
    let mut masked = vec![false; bytes.len()];
    for (start, end) in ts_comment_ranges(source) {
        for kept in &mut masked[start..end.min(bytes.len())] {
            *kept = true;
        }
    }
    let kept: Vec<u8> = bytes
        .iter()
        .zip(masked)
        .filter_map(|(byte, skip)| (!skip).then_some(*byte))
        .collect();
    let text = match String::from_utf8(kept) {
        Ok(text) => text,
        Err(bad) => String::from_utf8_lossy(bad.as_bytes()).into_owned(),
    };
    text.split('\n')
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect()
}

/* report */

/// A unit's comment bytes and total bytes.
type Counts = (u64, u64);

/// `ceil(comment / total)` in parts per million; 0 for a unit with no bytes.
fn density_ppm(comment: u64, total: u64) -> u64 {
    if total == 0 {
        return 0;
    }
    let ppm = (u128::from(comment) * PPM).div_ceil(u128::from(total));
    u64::try_from(ppm).unwrap_or(u64::MAX)
}

/// The unit of a repository-relative path: its first two segments, for a source one directory deeper.
fn unit_of(path: &str) -> Option<String> {
    let mut segments = path.split('/');
    let (top, name) = (segments.next()?, segments.next()?);
    (matches!(top, "crates" | "apps") && segments.next().is_some()).then(|| format!("{top}/{name}"))
}

fn is_generated(path: &str, text: &str) -> bool {
    path.starts_with(GENERATED_DIR) || GENERATED_HEADERS.iter().any(|header| text.starts_with(header))
}

/// Every Rust and TypeScript/JavaScript source under `dir` (repository-relative `rel`), sorted.
fn walk(root: &Path, rel: &str, out: &mut Vec<String>) -> Result<()> {
    let mut entries: Vec<_> = fs::read_dir(root.join(rel))
        .with_context(|| format!("reading {rel}"))?
        .collect::<std::io::Result<_>>()?;
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = format!("{rel}/{name}");
        let kind = entry.file_type()?;
        if kind.is_dir() {
            if !SKIPPED_DIRS.contains(&name.as_str()) && path != SKIPPED_PATH {
                walk(root, &path, out)?;
            }
        } else if kind.is_file() && matches!(lang_of(&path), Some(Lang::Rust | Lang::Ts)) {
            out.push(path);
        }
    }
    Ok(())
}

/// Each unit's counts over the sources within `paths`, a unit with none left out.
fn measure(root: &Path, paths: Option<&str>) -> Result<BTreeMap<String, Counts>> {
    let mut files = Vec::new();
    for top in ["crates", "apps"] {
        if root.join(top).is_dir() {
            walk(root, top, &mut files)?;
        }
    }
    let mut units: BTreeMap<String, Counts> = BTreeMap::new();
    for path in files {
        let Some(unit) = unit_of(&path).filter(|_| in_scope(paths, &path)) else {
            continue;
        };
        let Ok(text) = fs::read_to_string(root.join(&path)) else {
            continue;
        };
        if is_generated(&path, &text) {
            continue;
        }
        let comment = match lang_of(&path) {
            Some(Lang::Rust) => rust_comment_bytes(&text),
            _ => ts_comment_bytes(&text),
        };
        let counts = units.entry(unit).or_default();
        counts.0 += comment;
        counts.1 += text.len() as u64;
    }
    Ok(units)
}

#[derive(Serialize)]
struct UnitJson {
    comment: u64,
    total: u64,
    ppm: u64,
}

#[derive(Serialize)]
struct ReportJson {
    units: BTreeMap<String, UnitJson>,
}

fn render_json(units: &BTreeMap<String, Counts>) -> Result<String> {
    let units = units
        .iter()
        .map(|(unit, (comment, total))| {
            (
                unit.clone(),
                UnitJson {
                    comment: *comment,
                    total: *total,
                    ppm: density_ppm(*comment, *total),
                },
            )
        })
        .collect();
    Ok(serde_json::to_string_pretty(&ReportJson { units })?)
}

fn render_text(units: &BTreeMap<String, Counts>) -> String {
    let all = units
        .values()
        .fold((0, 0), |(comment, total), (c, t)| (comment + c, total + t));
    let mut rows: Vec<(String, Counts)> = units
        .iter()
        .map(|(unit, counts)| (unit.clone(), *counts))
        .collect();
    rows.push(("all".to_string(), all));
    let width = rows
        .iter()
        .map(|(unit, _)| unit.len())
        .max()
        .unwrap_or(0)
        .max("unit".len());
    let mut out = format!(
        "{:<width$}  {:>13}  {:>11}  {:>7}\n",
        "unit", "comment_bytes", "total_bytes", "density"
    );
    for (unit, (comment, total)) in rows {
        let density = density_ppm(comment, total) as f64 / 10_000.0;
        let _ = writeln!(out, "{unit:<width$}  {comment:>13}  {total:>11}  {density:>6.2}%");
    }
    out
}

/// The ceilings after `--lower-ceilings`: each unit's lower of its ceiling and its density now, or its
/// density if it had none. An error names each unit above its ceiling, which only removing comments lowers.
fn lowered(
    old: &BTreeMap<String, u64>,
    now: &BTreeMap<String, Counts>,
) -> Result<BTreeMap<String, u64>, String> {
    let mut out = BTreeMap::new();
    let mut above = Vec::new();
    for (unit, (comment, total)) in now {
        let ppm = density_ppm(*comment, *total);
        match old.get(unit) {
            Some(ceiling) if ppm > *ceiling => {
                above.push(format!("{unit}: {ppm} ppm is above its ceiling {ceiling}"))
            }
            Some(ceiling) => {
                out.insert(unit.clone(), (*ceiling).min(ppm));
            }
            None => {
                out.insert(unit.clone(), ppm);
            }
        }
    }
    if above.is_empty() {
        Ok(out)
    } else {
        Err(format!(
            "remove comments, not raise the ceiling: {}",
            above.join("; ")
        ))
    }
}

/// Where the densities `report` counts break the ceilings: a unit above its ceiling (compared exactly, not
/// in rounded parts per million), a unit with none and a ceiling of a unit that is gone.
pub fn excesses(report: &BTreeMap<String, Counts>, ceilings: &BTreeMap<String, u64>) -> Vec<String> {
    let mut out = Vec::new();
    for (unit, (comment, total)) in report {
        match ceilings.get(unit) {
            None => out.push(format!(
                "{unit} has no ceiling: run `cargo jackioh comments report --lower-ceilings`"
            )),
            Some(ceiling) if u128::from(*comment) * 1_000_000 > u128::from(*ceiling) * u128::from(*total) => {
                out.push(format!(
                    "{unit}: {comment} comment bytes of {total} are above the ceiling of {ceiling} ppm; remove comments, never raise the ceiling"
                ));
            }
            Some(_) => {}
        }
    }
    for unit in ceilings.keys().filter(|unit| !report.contains_key(*unit)) {
        out.push(format!(
            "{unit} has a ceiling but no sources: run `cargo jackioh comments report --lower-ceilings`"
        ));
    }
    out
}

fn run_check(root: &Path) -> Result<()> {
    let units = measure(root, None)?;
    let text =
        fs::read_to_string(root.join(CEILINGS_FILE)).with_context(|| format!("reading {CEILINGS_FILE}"))?;
    let ceilings: BTreeMap<String, u64> = serde_json::from_str(&text).context(CEILINGS_FILE)?;
    if units.len() <= MIN_UNITS {
        bail!("the report found only {:?}", units.keys().collect::<Vec<_>>());
    }
    let found = excesses(&units, &ceilings);
    if !found.is_empty() {
        bail!("comment density (#5312):\n{}", found.join("\n"));
    }
    println!("comment density: {} units under their ceilings", units.len());
    Ok(())
}

/// Fewer units than this means the counter missed the tree, not that it is clean.
const MIN_UNITS: usize = 10;

fn run_report(root: &Path, args: &ReportArgs) -> Result<()> {
    let units = measure(root, args.paths.as_deref())?;
    if args.lower_ceilings {
        let file = root.join(CEILINGS_FILE);
        let old: BTreeMap<String, u64> = match fs::read_to_string(&file) {
            Ok(text) => serde_json::from_str(&text).context(CEILINGS_FILE)?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => BTreeMap::new(),
            Err(error) => return Err(error).with_context(|| format!("reading {CEILINGS_FILE}")),
        };
        let new = lowered(&old, &units).map_err(anyhow::Error::msg)?;
        fs::write(&file, serde_json::to_string_pretty(&new)? + "\n")?;
        println!("{CEILINGS_FILE}: {} ceilings written", new.len());
        return Ok(());
    }
    if args.json {
        println!("{}", render_json(&units)?);
    } else {
        print!("{}", render_text(&units));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU32, Ordering};

    use super::*;

    fn tokens(src: &str) -> String {
        rust_tokens(src).expect("lexes")
    }

    #[test]
    fn the_ratchet_fails_when_a_density_rises() {
        let ceilings: BTreeMap<String, u64> = [("crates/a".to_string(), 100_000)].into();
        let report = |counts: Counts| BTreeMap::from([("crates/a".to_string(), counts)]);
        assert!(excesses(&report((100, 1000)), &ceilings).is_empty());
        assert!(excesses(&report((99, 1000)), &ceilings).is_empty());
        let above = excesses(&report((101, 1000)), &ceilings);
        assert_eq!(above.len(), 1, "{above:?}");
        assert!(above[0].contains("crates/a"), "{above:?}");
        let both = BTreeMap::from([
            ("crates/a".to_string(), (1, 1000)),
            ("crates/b".to_string(), (0, 5)),
        ]);
        assert_eq!(excesses(&both, &ceilings).len(), 1);
        assert_eq!(excesses(&BTreeMap::new(), &ceilings).len(), 1);
        let empty = BTreeMap::from([("crates/a".to_string(), (0, 0))]);
        assert!(excesses(&empty, &ceilings).is_empty());
        let huge = BTreeMap::from([("crates/a".to_string(), (u64::MAX / 10, u64::MAX))]);
        assert!(excesses(&huge, &BTreeMap::from([("crates/a".to_string(), 100_000)])).is_empty());
    }

    #[test]
    fn rust_comment_edit_passes() {
        let plain = "fn f(a: u8) -> u8 {\n    a + 1\n}\n";
        let commented = "//! The module.\n/// Adds one.\n#[doc = \"x\"]\nfn f(a: u8) -> u8 { // note\n    /* block */ a\n        + 1 /** doc */\n}\n";
        assert_eq!(tokens(plain), tokens(commented));
        assert_eq!(tokens(plain), tokens("fn  f( a:u8 )->u8{a+1}"));
        assert_eq!(tokens("//! a\nstruct S;\n"), tokens("struct S;"));
        assert_eq!(tokens("#![doc = \"inner\"]\nstruct S;"), tokens("struct S;"));
    }

    #[test]
    fn rust_code_change_fails() {
        let base = "fn f() {\n    let a = 1;\n    let b = \"x\";\n    g(a, b);\n}\n";
        assert_ne!(tokens(base), tokens(&base.replace("g(", "h(")));
        assert_ne!(tokens(base), tokens(&base.replace('1', "2")));
        assert_ne!(tokens(base), tokens(&base.replace("\"x\"", "\"y\"")));
        assert_ne!(
            tokens(base),
            tokens(&base.replace("let a = 1;\n    let b = \"x\";", "let b = \"x\";\n    let a = 1;"))
        );
        assert_ne!(tokens("fn f() { g(\"// a\") }"), tokens("fn f() { g(\"// b\") }"));
        assert!(rust_tokens("fn f( {").is_err());
    }

    #[test]
    fn rust_doc_attribute_form() {
        assert_ne!(tokens("#[doc(hidden)]\nstruct S;"), tokens("struct S;"));
        assert_ne!(
            tokens("#[cfg_attr(test, doc = \"x\")]\nstruct S;"),
            tokens("struct S;")
        );
        assert_ne!(tokens("#[derive(Debug)]\nstruct S;"), tokens("struct S;"));
    }

    fn go_items(texts: &[&str]) -> Vec<(String, String)> {
        texts
            .iter()
            .map(|text| ("a.go".to_string(), (*text).to_string()))
            .collect()
    }

    fn go(texts: &[&str]) -> Vec<Option<String>> {
        go_digests(&repo_root(), &go_items(texts)).expect("go runs")
    }

    #[test]
    fn go_comment_edit_passes() {
        let digests = go(&[
            "package a\n\nfunc f(x int) int {\n\treturn x + 1\n}\n",
            "// Package a.\npackage a\n\n/* f adds one. */\nfunc f(x int) int { // note\n\treturn x /* y */ + 1\n}\n",
            "package a\nfunc f(x int) int {\n\n\treturn x +\n\t\t1\n}",
        ]);
        assert!(digests[0].is_some());
        assert_eq!(digests[0], digests[1]);
        assert_eq!(digests[0], digests[2]);
    }

    #[test]
    fn go_code_change_fails() {
        let base = "package a\n\nfunc f() {\n\tx := 1\n\ty := \"a\"\n\tg(x, y)\n}\n";
        let digests = go(&[
            base,
            &base.replace("g(", "h("),
            &base.replace("1", "2"),
            &base.replace("\"a\"", "\"b\""),
            &base.replace("x := 1\n\ty := \"a\"", "y := \"a\"\n\tx := 1"),
            "package a\n\nvar s = \"unterminated\n",
        ]);
        assert!(digests[0].is_some());
        for changed in &digests[1..5] {
            assert_ne!(&digests[0], changed);
        }
        assert_eq!(digests[5], None);
    }

    #[test]
    fn glob_match_cases() {
        assert!(glob_match("crates/ai/src/lib.rs", "crates/ai/src/lib.rs"));
        assert!(glob_match("crates/*/src/lib.rs", "crates/ai/src/lib.rs"));
        assert!(glob_match("crates/*", "crates/ai/src/lib.rs"));
        assert!(!glob_match("crates/*/lib.rs", "crates/ai/src/lib.rs"));
        assert!(glob_match("crates/**/lib.rs", "crates/ai/src/lib.rs"));
        assert!(glob_match("crates/**/lib.rs", "crates/lib.rs"));
        assert!(glob_match("**/*.rs", "crates/ai/src/lib.rs"));
        assert!(!glob_match("*.rs", "crates/ai/src/lib.rs"));
        assert!(glob_match("crates/a?/src", "crates/ai/src/lib.rs"));
        assert!(!glob_match("crates/a?/src", "crates/a/src/lib.rs"));
        assert!(glob_match("crates/ai", "crates/ai/src/lib.rs"));
        assert!(!glob_match("crates/ai", "crates/ai2/src/lib.rs"));
        assert!(glob_match("apps/web/src", "apps/web/src/a/b.ts"));
        assert!(in_scope(None, "anything"));
        assert!(!in_scope(Some("crates/ai"), "crates/engine/src/lib.rs"));
    }

    /// A repository in a temp directory, removed when dropped.
    struct TempRepo(PathBuf);

    impl TempRepo {
        fn new() -> TempRepo {
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let path = std::env::temp_dir().join(format!(
                "jackioh-comments-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).expect("a temp dir");
            let repo = TempRepo(path);
            repo.git(&["init", "-q", "-b", "main"]);
            repo
        }

        fn git(&self, args: &[&str]) {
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
                "git {args:?}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
        }

        fn write(&self, path: &str, text: &str) {
            let file = self.0.join(path);
            fs::create_dir_all(file.parent().expect("a parent")).expect("a dir");
            fs::write(file, text).expect("a file");
        }
    }

    impl Drop for TempRepo {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn diff_in_a_scratch_repo() {
        let repo = TempRepo::new();
        repo.write("a.rs", "fn f() {\n    g();\n}\n");
        repo.write("sub/c.rs", "fn c() {}\n");
        repo.write("b.txt", "one\n");
        repo.git(&["add", "-A"]);
        repo.git(&["commit", "-q", "-m", "base"]);
        assert!(compare(&repo.0, "HEAD", None).expect("compares").is_empty());
        run_diff(&repo.0, "HEAD", None).expect("nothing changed");

        repo.write("a.rs", "// new\nfn f() {\n    g(); // call\n}\n");
        assert_eq!(
            compare(&repo.0, "HEAD", None).expect("compares"),
            [("a.rs".to_string(), true)]
        );
        run_diff(&repo.0, "HEAD", None).expect("a comment edit passes");

        repo.write("b.txt", "two\n");
        repo.write("sub/c.rs", "fn c() { d(); }\n");
        repo.write("new.rs", "// only a comment\n");
        let verdicts = compare(&repo.0, "HEAD", None).expect("compares");
        assert_eq!(
            verdicts,
            [
                ("a.rs".to_string(), true),
                ("b.txt".to_string(), false),
                ("new.rs".to_string(), true),
                ("sub/c.rs".to_string(), false),
            ]
        );
        let error = run_diff(&repo.0, "HEAD", None).expect_err("two files changed code");
        assert!(error.to_string().starts_with("2 file(s)"), "{error}");

        assert_eq!(
            compare(&repo.0, "HEAD", Some("a.rs")).expect("compares"),
            [("a.rs".to_string(), true)]
        );
        run_diff(&repo.0, "HEAD", Some("a.rs")).expect("only the comment edit is in scope");
        assert!(run_diff(&repo.0, "HEAD", Some("sub")).is_err());

        fs::remove_file(repo.0.join("sub/c.rs")).expect("removes");
        repo.write("a.rs", "fn f() {\n    g();\n}\n");
        fs::write(repo.0.join("bin.rs"), [0xff_u8, 0xfe]).expect("writes");
        let verdicts = compare(&repo.0, "HEAD", None).expect("compares");
        assert!(verdicts.contains(&("sub/c.rs".to_string(), false)));
        assert!(verdicts.contains(&("bin.rs".to_string(), false)));
    }

    #[test]
    fn rust_comment_bytes_cases() {
        assert_eq!(rust_comment_bytes("    // abc\nfn f() {}\n"), 6);
        assert_eq!(rust_comment_bytes("// abc\r\nx\r\n"), 6);
        assert_eq!(rust_comment_bytes("/// doc\n//! inner\n"), 7 + 9);
        assert_eq!(rust_comment_bytes("let a = 1; // x"), 4);
        assert_eq!(rust_comment_bytes("/* a /* b */ c */ x"), 17);
        assert_eq!(rust_comment_bytes("/* a\n   b */"), 12);
        assert_eq!(rust_comment_bytes("/* unterminated"), 15);
        assert_eq!(rust_comment_bytes("let s = \"// not\"; // yes"), 6);
        assert_eq!(rust_comment_bytes("let s = \"a \\\" // no\"; //y"), 3);
        assert_eq!(rust_comment_bytes("let s = r#\"a \" // no\"#; //y"), 3);
        assert_eq!(rust_comment_bytes("let s = br##\"a \"# // no\"##; //y"), 3);
        assert_eq!(rust_comment_bytes("let s = r\"// no\"; //y"), 3);
        assert_eq!(
            rust_comment_bytes("fn f<'a>(x: &'a str) -> &'a str { x } // y"),
            4
        );
        assert_eq!(rust_comment_bytes("let c = '\"'; // y"), 4);
        assert_eq!(rust_comment_bytes("let c = '/'; let d = '\\''; //y"), 3);
        assert_eq!(rust_comment_bytes("let c = b'\"'; //y"), 3);
        assert_eq!(rust_comment_bytes("let r = r#raw; // y"), 4);
        assert_eq!(rust_comment_bytes("let c = 'é'; // y"), 4);
        assert_eq!(rust_comment_bytes("for x in y {} // y"), 4);
    }

    #[test]
    fn ts_comment_bytes_cases() {
        assert_eq!(ts_comment_bytes("  // abc\nlet a = 1;\n"), 6);
        assert_eq!(ts_comment_bytes("/** doc */ let a = 1; /* b */"), 10 + 7);
        assert_eq!(ts_comment_bytes("/* a /* b */ c */"), 12);
        assert_eq!(ts_comment_bytes("let s = \"// not\"; // yes"), 6);
        assert_eq!(ts_comment_bytes("let s = 'it\\'s // no'; //y"), 3);
        assert_eq!(ts_comment_bytes("let s = 'unterminated\n// y"), 4);
        assert_eq!(
            ts_comment_bytes("let t = `a // b ${ /* c */ 1 } // d`; //e"),
            7 + 3
        );
        assert_eq!(
            ts_comment_bytes("let t = `a ${ { x: `// no ${1 /* c */}` }.x } // no`; //e"),
            7 + 3
        );
        assert_eq!(ts_comment_bytes("let r = /a\\/\\/b/g; // y"), 4);
        assert_eq!(ts_comment_bytes("let r = /[/']/; //y"), 3);
        assert_eq!(ts_comment_bytes("x = a / b; // y"), 4);
        assert_eq!(ts_comment_bytes("x = (a) / 2 / 3; // y"), 4);
        assert_eq!(ts_comment_bytes("return /'/.test(s); //y"), 3);
        assert_eq!(ts_comment_bytes("<a>x</a>; // y\n<b />; // z"), 4 + 4);
    }

    #[test]
    fn density_ppm_rounds_up() {
        assert_eq!(density_ppm(0, 0), 0);
        assert_eq!(density_ppm(0, 10), 0);
        assert_eq!(density_ppm(1, 3), 333_334);
        assert_eq!(density_ppm(1, 4), 250_000);
        assert_eq!(density_ppm(10, 10), 1_000_000);
        assert_eq!(density_ppm(u64::MAX, u64::MAX), 1_000_000);
    }

    #[test]
    fn lower_ceilings_never_raises() {
        let now: BTreeMap<String, Counts> = [
            ("crates/a".to_string(), (1, 4)),
            ("crates/b".to_string(), (1, 10)),
        ]
        .into();
        let old: BTreeMap<String, u64> =
            [("crates/a".to_string(), 300_000), ("crates/gone".to_string(), 5)].into();
        let new = lowered(&old, &now).expect("lowers");
        assert_eq!(
            new,
            BTreeMap::from([
                ("crates/a".to_string(), 250_000),
                ("crates/b".to_string(), 100_000)
            ])
        );
        let old: BTreeMap<String, u64> = [("crates/a".to_string(), 200_000)].into();
        let error = lowered(&old, &now).expect_err("above its ceiling");
        assert!(error.contains("crates/a"), "{error}");
        let old: BTreeMap<String, u64> = [("crates/a".to_string(), 250_000)].into();
        assert_eq!(lowered(&old, &now).expect("holds")["crates/a"], 250_000);
    }

    #[test]
    fn report_counts_a_scratch_tree() {
        let repo = TempRepo::new();
        repo.write("crates/x/src/lib.rs", "// ab\nfn f() {}\n");
        repo.write("crates/x/target/skip.rs", "// skipped\n");
        repo.write("crates/y/src/gen.rs", "// GENERATED\n// big\n");
        repo.write("apps/web/src/a.ts", "let a; // cd\n");
        repo.write("apps/web/src/wasm/pkg/b.js", "// skipped\n");
        repo.write("apps/web/src/wire/generated/c.ts", "// x\n");
        repo.write("apps/web/src/note.md", "// not source\n");
        repo.write("scripts/s.mjs", "// outside\n");
        let units = measure(&repo.0, None).expect("measures");
        assert_eq!(
            units,
            BTreeMap::from([
                ("apps/web".to_string(), (5, 13)),
                ("crates/x".to_string(), (5, 16))
            ])
        );
        let scoped = measure(&repo.0, Some("crates/x/src")).expect("measures");
        assert_eq!(scoped, BTreeMap::from([("crates/x".to_string(), (5, 16))]));
        assert!(render_text(&units).contains("all"));
        assert!(render_json(&units).expect("renders").contains("\"ppm\""));
    }
}
