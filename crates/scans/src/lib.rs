//! What the repository's text scans share (`tests/acceptance.rs`), with the tools' tests that scan too: a
//! scratch git repository, the walk over Rust sources, and the code of one with its comments or its test
//! items cut out. It links no JackiOh crate, so CI runs the scans on every change without compiling the
//! game (#9544).

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

// `script_code`, a card script's code lines as the cards' build counts them: the file is pure string work, and
// `crates/cards/build.rs` includes it the same way.
#[path = "../../cards/src/code_lines.rs"]
pub mod code_lines;
pub mod sentence_rules;
pub mod sentences;

/// A scratch git repository on `main`, removed on drop.
pub struct TempRepo(PathBuf);

impl TempRepo {
    pub fn new() -> TempRepo {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("jackioh-temprepo-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("a temp dir");
        let repo = TempRepo(path);
        repo.git(&["init", "-q", "-b", "main"]);
        repo
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn git(&self, args: &[&str]) {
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
            .env("GIT_TERMINAL_PROMPT", "0")
            .output()
            .expect("git runs");
        assert!(
            output.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    /// The output of `git args` in the repo, trimmed; `stdin` feeds the child's piped stdin.
    pub fn git_with_stdin(&self, args: &[&str], stdin: Option<&str>) -> String {
        let mut child = Command::new("git")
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
            .env("GIT_TERMINAL_PROMPT", "0")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("git runs");
        child
            .stdin
            .take()
            .expect("a stdin")
            .write_all(stdin.unwrap_or("").as_bytes())
            .expect("git reads");
        let output = child.wait_with_output().expect("git ends");
        assert!(
            output.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).expect("text").trim().to_string()
    }

    pub fn write(&self, rel: &str, text: &str) {
        let path = self.0.join(rel);
        fs::create_dir_all(path.parent().expect("a parent")).expect("a folder");
        fs::write(path, text).expect("a fixture file");
    }

    pub fn commit(&self, message: &str) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", message]);
    }
}

impl Default for TempRepo {
    fn default() -> TempRepo {
        TempRepo::new()
    }
}

impl Drop for TempRepo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn rust_sources(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if entry.file_name() != "target" {
                rust_sources(&path, out);
            }
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

pub fn without_line_comments(text: &str) -> String {
    text.lines()
        .map(|line| line.split("//").next().unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Where the item at the start of `code` ends: its `;`, or the `}` that closes its first `{`.
pub fn item_end(code: &str) -> usize {
    let mut brackets = 0_i32;
    let mut braces = 0_i32;
    for (at, c) in code.char_indices() {
        match c {
            '(' | '[' => brackets += 1,
            ')' | ']' => brackets -= 1,
            '{' => braces += 1,
            '}' => {
                braces -= 1;
                if braces == 0 {
                    return at + 1;
                }
            }
            ';' if brackets == 0 && braces == 0 => return at + 1,
            _ => {}
        }
    }
    code.len()
}

/// `code` without each item that follows an exact `#[cfg(test)]`, the lines kept as blanks so a line
/// number still counts. `#[cfg(any(test, …))]` compiles outside tests, so it stays.
pub fn without_test_items(code: &str) -> String {
    const ATTRIBUTE: &str = "#[cfg(test)]";
    let mut kept = String::new();
    let mut rest = code;
    while let Some(at) = rest.find(ATTRIBUTE) {
        kept.push_str(&rest[..at]);
        let item = &rest[at + ATTRIBUTE.len()..];
        let (skipped, after) = item.split_at(item_end(item));
        kept.push_str(&"\n".repeat(skipped.matches('\n').count()));
        rest = after;
    }
    kept.push_str(rest);
    kept
}

pub fn is_identifier(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// One string literal of a Rust source, outside its comments and test items (R10100000).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StringLiteral {
    pub line: usize,
    /// What it holds: escapes read, a `\` continuation joined.
    pub text: String,
    /// The source right before it, trimmed: at most `BEFORE_CHARS` characters.
    pub before: String,
    /// The field, JSON key, variable or constant it is given to, through the calls and the arms it stands in
    /// (`label: if radiant { format!("…") } else { … }`), and the text that says so.
    pub given_to: Option<GivenTo>,
    /// What opens each bracket it stands in, outermost first: `panic!`, `expect`, `#` for an attribute, or "".
    pub inside: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GivenTo {
    Field(String),
    /// A JSON object's key.
    Key(String),
    /// A `let`, a `const` or a `static`.
    Name(String),
}

const BEFORE_CHARS: usize = 60;

/// `code` with the inside of its comments, strings and char literals blanked, one character for one, and where
/// each string literal opens and ends with the text it holds.
fn blanked(code: &[char]) -> (Vec<char>, Vec<(usize, usize, String)>) {
    let mut out = code.to_vec();
    let mut found = Vec::new();
    let mut at = 0;
    let blank = |out: &mut [char], from: usize, to: usize| {
        for c in &mut out[from..to] {
            if *c != '\n' {
                *c = ' ';
            }
        }
    };
    while at < code.len() {
        let next = code.get(at + 1).copied();
        match code[at] {
            '/' if next == Some('/') => {
                let end = (at..code.len())
                    .find(|&to| code[to] == '\n')
                    .unwrap_or(code.len());
                blank(&mut out, at, end);
                at = end;
            }
            '/' if next == Some('*') => {
                let mut depth = 0;
                let mut end = at;
                while end < code.len() {
                    match (code[end], code.get(end + 1)) {
                        ('/', Some('*')) => {
                            depth += 1;
                            end += 2;
                        }
                        ('*', Some('/')) => {
                            depth -= 1;
                            end += 2;
                            if depth == 0 {
                                break;
                            }
                        }
                        _ => end += 1,
                    }
                }
                let end = end.min(code.len());
                blank(&mut out, at, end);
                at = end;
            }
            'r' if matches!(next, Some('"' | '#')) && raw_prefix(code, at) => {
                let hashes = code[at + 1..].iter().take_while(|&&c| c == '#').count();
                let from = at + 1 + hashes;
                if code.get(from) != Some(&'"') {
                    at += 1;
                    continue;
                }
                let end = (from + 1..code.len())
                    .find(|&to| {
                        code[to] == '"' && code[to + 1..].iter().take_while(|&&c| c == '#').count() >= hashes
                    })
                    .unwrap_or(code.len());
                found.push((at, end, code[from + 1..end].iter().collect()));
                blank(&mut out, from + 1, end);
                at = end + 1 + hashes;
            }
            '"' => {
                let mut text = String::new();
                let mut end = at + 1;
                while end < code.len() && code[end] != '"' {
                    if code[end] != '\\' {
                        text.push(code[end]);
                        end += 1;
                        continue;
                    }
                    end += 2;
                    match code.get(end - 1) {
                        Some('n') => text.push('\n'),
                        Some('t') => text.push('\t'),
                        Some('u') => {
                            let close = (end..code.len())
                                .find(|&to| code[to] == '}')
                                .unwrap_or(code.len());
                            let digits: String = code[(end + 1).min(close)..close].iter().collect();
                            text.extend(u32::from_str_radix(&digits, 16).ok().and_then(char::from_u32));
                            end = close + 1;
                        }
                        Some('\n') => {
                            while code.get(end).is_some_and(|c| c.is_whitespace()) {
                                end += 1;
                            }
                        }
                        Some(&other) => text.push(other),
                        None => {}
                    }
                }
                let end = end.min(code.len());
                found.push((at, end, text));
                blank(&mut out, at + 1, end);
                at = end + 1;
            }
            '\'' => {
                // A char literal, or a lifetime, which has no closing quote.
                let end = match next {
                    Some('\\') => (at + 3..code.len()).find(|&to| code[to] == '\''),
                    _ => Some(at + 2).filter(|&to| code.get(to) == Some(&'\'')),
                };
                match end {
                    Some(end) => {
                        blank(&mut out, at + 1, end);
                        at = end + 1;
                    }
                    None => at += 1,
                }
            }
            _ => at += 1,
        }
    }
    (out, found)
}

/// `source` with the inside of its comments, strings and char literals blanked, one character for one.
pub fn blank_code(source: &str) -> String {
    let code: Vec<char> = source.chars().collect();
    blanked(&code).0.into_iter().collect()
}

/// Whether the `r` at `at` opens a raw string, not the end of a name.
fn raw_prefix(code: &[char], at: usize) -> bool {
    at == 0
        || !is_identifier(code[at - 1])
        || (code[at - 1] == 'b' && !(at > 1 && is_identifier(code[at - 2])))
}

/// Every string literal of `source` outside its comments and the items under `#[cfg(test)]` or `#[cfg(all(test, …))]`.
pub fn string_literals(source: &str) -> Vec<StringLiteral> {
    const TEST_ITEMS: [&str; 2] = ["#[cfg(test)]", "#[cfg(all(test,"];
    let code: Vec<char> = source.chars().collect();
    let (blank, found) = blanked(&code);
    let mut tests = Vec::new();
    let markers = TEST_ITEMS.map(|marker| marker.chars().collect::<Vec<char>>());
    let mut at = 0;
    while at < blank.len() {
        if markers.iter().any(|marker| blank[at..].starts_with(marker)) {
            let from = (at..blank.len())
                .find(|&to| blank[to] == ']')
                .map_or(blank.len(), |to| to + 1);
            let item: String = blank[from..].iter().collect();
            let end = from + item[..item_end(&item)].chars().count();
            tests.push(at..end);
            at = end;
        } else {
            at += 1;
        }
    }
    let mut out = Vec::new();
    let mut inside: Vec<String> = Vec::new();
    let mut line = 1;
    let mut walked = 0;
    for (from, _, text) in found {
        for at in walked..from {
            match blank[at] {
                '\n' => line += 1,
                '(' | '[' | '{' => inside.push(opener(&blank, at)),
                ')' | ']' | '}' => {
                    inside.pop();
                }
                _ => {}
            }
        }
        walked = from;
        if tests.iter().any(|range| range.contains(&from)) {
            continue;
        }
        let before: String = code[from.saturating_sub(BEFORE_CHARS)..from].iter().collect();
        out.push(StringLiteral {
            line,
            text,
            before: before.trim().to_string(),
            given_to: given_to(&code, &blank, from),
            inside: inside.clone(),
        });
    }
    out
}

/// The calls that hand on what they are given, by `opener`'s name.
const HANDS_ON: [&str; 4] = ["format!", "Some", "from", "json!"];

/// Where the bracket that `close` ends opens.
fn opening(blank: &[char], close: usize) -> Option<usize> {
    let mut depth = 0;
    (0..=close).rev().find(|&at| {
        match blank[at] {
            ')' | ']' | '}' => depth += 1,
            '(' | '[' | '{' => depth -= 1,
            _ => {}
        }
        depth == 0
    })
}

/// Where the `if` or `match` starts whose arms the brace at `open` opens.
fn choice_start(blank: &[char], open: usize) -> Option<usize> {
    let mut at = open;
    while at > 0 {
        at -= 1;
        match blank[at] {
            ')' | ']' | '}' => at = opening(blank, at)?,
            '(' | '[' | '{' | ';' => return None,
            _ => {
                let word = |word: &str| {
                    blank[at..].iter().copied().take(word.len()).eq(word.chars())
                        && (at == 0 || !is_identifier(blank[at - 1]))
                        && !blank.get(at + word.len()).copied().is_some_and(is_identifier)
                };
                if word("if") || word("match") {
                    return Some(at);
                }
            }
        }
    }
    None
}

/// Where the text before `at` ends, whitespace and `&` aside.
fn end_before(blank: &[char], at: usize) -> usize {
    (0..at)
        .rev()
        .find(|&to| !blank[to].is_whitespace() && blank[to] != '&')
        .map_or(0, |to| to + 1)
}

/// The identifier that ends at `end`.
fn name_ending(code: &[char], end: usize) -> String {
    let from = (0..end)
        .rev()
        .find(|&at| !is_identifier(code[at]))
        .map_or(0, |at| at + 1);
    code[from..end].iter().collect()
}

fn given_to(code: &[char], blank: &[char], literal: usize) -> Option<GivenTo> {
    let mut at = literal;
    loop {
        let end = end_before(blank, at);
        let last = end.checked_sub(1)?;
        match blank[last] {
            '(' if HANDS_ON.contains(&opener(blank, last).as_str()) => {
                at = (0..last)
                    .rev()
                    .find(|&to| !is_identifier(blank[to]) && !matches!(blank[to], '!' | ':'))
                    .map_or(0, |to| to + 1);
            }
            '{' => {
                let before = end_before(blank, last);
                if name_ending(blank, before) == "else" {
                    // The arm before it, whose own `if` the next turn finds.
                    let arm = end_before(blank, before - "else".len()).checked_sub(1)?;
                    at = opening(blank, arm).filter(|_| blank[arm] == '}')? + 1;
                } else {
                    at = choice_start(blank, last)?;
                    let before = end_before(blank, at);
                    if name_ending(blank, before) == "else" {
                        let arm = end_before(blank, before - "else".len()).checked_sub(1)?;
                        at = opening(blank, arm).filter(|_| blank[arm] == '}')? + 1;
                    }
                }
            }
            '>' if last > 0 && blank[last - 1] == '=' => {
                let mut to = last - 1;
                loop {
                    to = to.checked_sub(1)?;
                    match blank[to] {
                        ')' | ']' | '}' => to = opening(blank, to)?,
                        '(' | '[' => return None,
                        '{' => break,
                        _ => {}
                    }
                }
                at = to + 1;
            }
            ':' if last > 0 && blank[last - 1] != ':' => {
                let end = end_before(blank, last);
                if code[end.checked_sub(1)?] != '"' {
                    return Some(GivenTo::Field(name_ending(blank, end)));
                }
                return Some(GivenTo::Key(name_ending(code, end - 1)));
            }
            '=' if last > 0 && !matches!(blank[last - 1], '=' | '!' | '<' | '>' | '+') => {
                let from = (0..last)
                    .rev()
                    .find(|&to| matches!(blank[to], ';' | '{' | '}'))
                    .map_or(0, |to| to + 1);
                let mut declared = blank[from..last].split(|c| *c == ':');
                let name = declared.next()?;
                return Some(GivenTo::Name(name_ending(name, end_before(name, name.len()))));
            }
            _ => return None,
        }
    }
}

/// The name a bracket at `at` follows, with a macro's `!`, a brace's when it is a type's; `#` for an attribute's; "" for any other.
fn opener(code: &[char], at: usize) -> String {
    let mut from = at;
    if from > 0 && code[from - 1] == '#' || from > 1 && code[from - 1] == '!' && code[from - 2] == '#' {
        return "#".to_string();
    }
    if code[at] == '{' {
        while from > 0 && code[from - 1] == ' ' {
            from -= 1;
        }
    } else if from > 0 && code[from - 1] == '!' {
        from -= 1;
    }
    let end = if code[at] == '{' { from } else { at };
    while from > 0 && is_identifier(code[from - 1]) {
        from -= 1;
    }
    // Only a type's name opens a struct's braces; a block's keyword or value says nothing.
    if code[at] == '{' && !code.get(from).is_some_and(char::is_ascii_uppercase) {
        return String::new();
    }
    code[from..end].iter().collect()
}
