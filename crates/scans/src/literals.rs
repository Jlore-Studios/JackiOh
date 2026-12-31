//! The string literals of a Rust source (R10100000): what each holds, where it stands, and nothing of a comment
//! or a test.

use crate::{is_identifier, item_end};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StringLiteral {
    pub line: usize,
    /// What it holds: escapes read, a `\` continuation joined.
    pub text: String,
    /// The source right before it, trimmed: at most `BEFORE_CHARS` characters.
    pub before: String,
    /// What opens each bracket it stands in, outermost first: `panic!`, `expect`, `#` for an attribute, or "".
    pub inside: Vec<String>,
    /// The functions, constants and `impl`s it stands in, by name.
    pub items: Vec<String>,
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

/// The name of the item whose block opens at `open` (`fn words`, `impl Display for Rule`), or "" for any other block.
fn item_opened(blank: &[char], open: usize) -> String {
    let from = (0..open)
        .rev()
        .find(|&at| matches!(blank[at], ';' | '{' | '}'))
        .map_or(0, |at| at + 1);
    let head: String = blank[from..open].iter().collect();
    let mut words = head
        .split(|c: char| !is_identifier(c))
        .filter(|word| !word.is_empty());
    while let Some(word) = words.next() {
        match word {
            "fn" | "mod" => return words.next().unwrap_or_default().to_string(),
            "impl" => return words.next_back().unwrap_or_default().to_string(),
            _ => {}
        }
    }
    String::new()
}

/// The constant whose value holds `at`: the last `const NAME` or `static NAME` since a statement ended. What a
/// bracket closed before `at` holds (`[&str; 2]`, a closure's block) is no part of it.
fn constant_at(blank: &[char], at: usize) -> Option<String> {
    let mut head = Vec::new();
    let mut closed = 0;
    for &c in blank[..at].iter().rev() {
        match c {
            ']' | ')' | '}' => closed += 1,
            '[' | '(' | '{' if closed > 0 => closed -= 1,
            ';' if closed == 0 => break,
            _ if closed == 0 => head.push(c),
            _ => {}
        }
    }
    let head: String = head.into_iter().rev().collect();
    let words: Vec<&str> = head
        .split(|c: char| !is_identifier(c))
        .filter(|word| !word.is_empty())
        .collect();
    // `&'static str` and `const fn` name none: a constant's name is in capitals.
    let is_constant =
        |name: &str| name.chars().any(char::is_uppercase) && !name.chars().any(char::is_lowercase);
    words
        .windows(2)
        .rfind(|pair| matches!(pair[0], "const" | "static") && is_constant(pair[1]))
        .map(|pair| pair[1].to_string())
}

/// Every string literal of `source` outside its comments and the items under `#[cfg(test)]`, or
/// `#[cfg(all(test, ...))]`.
pub fn string_literals(source: &str) -> Vec<StringLiteral> {
    const TEST_ITEMS: [&str; 2] = ["#[cfg(test)]", "#[cfg(all(test,"];
    let code: Vec<char> = source.chars().collect();
    let (blank, found) = blanked(&code);
    let mut tests = Vec::new();
    let markers = TEST_ITEMS.map(|marker| marker.chars().collect::<Vec<char>>());
    let mut at = 0;
    while at < blank.len() {
        if blank[at] == '#' && markers.iter().any(|marker| blank[at..].starts_with(marker)) {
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
    // Each open bracket: what opens it, and the item its block is of.
    let mut open: Vec<(String, String)> = Vec::new();
    let mut line = 1;
    let mut walked = 0;
    for (from, _, text) in found {
        for at in walked..from {
            match blank[at] {
                '\n' => line += 1,
                '{' => open.push((opener(&blank, at), item_opened(&blank, at))),
                '(' | '[' => open.push((opener(&blank, at), String::new())),
                ')' | ']' | '}' => {
                    open.pop();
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
            inside: open.iter().map(|(opener, _)| opener.clone()).collect(),
            items: open
                .iter()
                .map(|(_, item)| item.clone())
                .filter(|item| !item.is_empty())
                .chain(constant_at(&blank, from))
                .collect(),
        });
    }
    out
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
        let end = from;
        if from > 0 && code[from - 1] == '!' {
            from -= 1;
            while from > 0 && is_identifier(code[from - 1]) {
                from -= 1;
            }
            return code[from..end].iter().collect();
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
