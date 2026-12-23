//! R1846000: a card script's code lines, counted alike by `build.rs` (which `#[path]`-includes this
//! file) and the tools (`patches ship`, `classify`; R2173000, R5558000), plus the flags `build.rs`
//! lists: extra turn (#3116, R846), reads win rates of record (R3882000), rewrites text (#4609,
//! R4609000), and the code of a card of a series (R8784000). Pure string work (CLAUDE.md rule 4).

use std::collections::BTreeMap;

/// R2173000: what code spells when it reads the BUSTED or complicated lists (a catalog query's
/// `busted` or `complicated` field, or the engine's readers); R5558000: or the complexity levels or
/// simple cards (`complexity`, `complexity_of`, `is_simple`, R5239009).
const LIST_READS: [&str; 10] = [
    "\"busted\"",
    "\"complicated\"",
    "busted:",
    "complicated:",
    "is_busted(",
    "is_complicated(",
    "\"complexity\"",
    "complexity:",
    "complexity_of(",
    "is_simple(",
];

/// R5560000: a random fuse that draws its pool's simplest cards names `simplest` (the verbs' flag, a
/// builder's parameter, S+ #18's `simplest_smoothie`)…
const SIMPLEST_READ: &str = "simplest";
/// R5560000: …on a line that does not set it off, as M+ #2 NA Tech's does.
const SIMPLEST_OFF: &str = "\"simplest\": false";

/// R2173000, R1846000, R5558000: whether a card script's code (above its tests, without comments)
/// spells one of `LIST_READS`; R5560000: or `SIMPLEST_READ` on a line without `SIMPLEST_OFF`.
pub fn reads_card_lists(source: &str) -> bool {
    script_code(source).any(|code| {
        LIST_READS.iter().any(|read| code.contains(read))
            || (code.contains(SIMPLEST_READ) && !code.contains(SIMPLEST_OFF))
    })
}

/// R3882000: what code spells when it reads the win rates of record (R3538000): a query's `tier`
/// (R3538001), a scope's `winRateBelow` (R3538007), or the engine's readers.
const RECORD_READS: [&str; 5] = [
    "\"tier\"",
    "\"winRateBelow\"",
    "tier_of_record(",
    "win_rate_of_record(",
    "lower_win_rate(",
];

/// R3882000: whether code spells one of `RECORD_READS`; a refresh of the record claims these cards
/// (`cargo jackioh winrates --refresh`).
pub fn reads_win_rate_record(source: &str) -> bool {
    script_code(source).any(|code| RECORD_READS.iter().any(|read| code.contains(read)))
}

/// #3116, R846: the engine's only verb that owes an extra turn (`effects::take_extra_turn`).
const EXTRA_TURN_VERB: &str = "take_extra_turn";

/// #3116, R846: whether code names `take_extra_turn` as a whole word, in any hook (M #19.1, S #4.3,
/// S #4.4's resumed reveal step). A turn owed through another file's helper or card is not seen.
pub fn owes_extra_turn(source: &str) -> bool {
    script_code(source).any(|code| names_word(&code, EXTRA_TURN_VERB))
}

/// #4609, R4609000: the engine's verbs that rewrite a card's text, the ones Immutable stops (§6.1,
/// §6.3; R23, R386): Transform's, Vanilla's, Nerf's and Buff's, Set stats' (R1185002) and a Fuse's
/// onto a card (R1841002).
const TEXT_REWRITE_VERBS: [&str; 19] = [
    "transform",
    "transform_random",
    "transform_beneath",
    "transform_cost_step",
    "swap_book",
    "vanilla",
    "degrade",
    "upgrade",
    "degrade_secretly",
    "lose_keyword",
    "set_number",
    "discover_number",
    "set_stats",
    "set_stats_all",
    "fuse_cards",
    "fuse_random_into",
    "fuse_generated",
    "fuse_board_into",
    "equip_picks",
];

/// #4609, R4609000: whether code calls one of `TEXT_REWRITE_VERBS` as `verb(`, so a `"vanilla": true`
/// field or a `use` is not one.
pub fn rewrites_text(source: &str) -> bool {
    script_code(source).any(|code| TEXT_REWRITE_VERBS.iter().any(|verb| names_call(&code, verb)))
}

/// R7768001: the calls that roll with the running card's luck (R1438).
const LUCK_ROLL_CALLS: [&str; 11] = [
    "lucky_on",
    "luck_of",
    "flip_coin",
    "flip_coins",
    "flip_coin_keyword",
    "roll_die",
    "roll_die_highest",
    "gain_lucky_resources",
    "add_rolled",
    "add_rolled_grapes",
    "scan_for_anomaly",
];

/// R7768001: a verb's luck field (R5700050).
const LUCK_ROLL_FIELDS: [&str; 1] = ["\"luckyLowerStats\": true"];

/// R7768001: whether code calls one of `LUCK_ROLL_CALLS` or sets one of `LUCK_ROLL_FIELDS`.
pub fn rolls_with_luck(source: &str) -> bool {
    script_code(source).any(|code| {
        LUCK_ROLL_CALLS.iter().any(|verb| names_call(&code, verb))
            || LUCK_ROLL_FIELDS.iter().any(|field| code.contains(field))
    })
}

fn names_call(code: &str, word: &str) -> bool {
    code.match_indices(word).any(|(at, _)| {
        !code[..at].chars().next_back().is_some_and(is_ident_char)
            && code[at + word.len()..].trim_start().starts_with('(')
    })
}

fn names_word(code: &str, word: &str) -> bool {
    code.match_indices(word).any(|(at, _)| {
        !code[..at].chars().next_back().is_some_and(is_ident_char)
            && !code[at + word.len()..].chars().next().is_some_and(is_ident_char)
    })
}

fn is_ident_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// A raw string opening at `i` (`r"`, `r#"`, `br"`, `cr##"` …): its length up to and including
/// the quote, and its `#` count.
fn raw_string_open(chars: &[char], i: usize) -> Option<(usize, usize)> {
    if i > 0 && is_ident_char(chars[i - 1]) {
        return None;
    }
    let r_at = match (chars.get(i), chars.get(i + 1)) {
        (Some('r'), _) => i,
        (Some('b' | 'c'), Some('r')) => i + 1,
        _ => return None,
    };
    let hashes = chars[r_at + 1..].iter().take_while(|c| **c == '#').count();
    (chars.get(r_at + 1 + hashes) == Some(&'"')).then_some((r_at + 2 + hashes - i, hashes))
}

/// The lines of a script's code: above its `#[cfg(test)]` (its tests are not its code), without
/// comments, each trimmed, blank ones left out (`crates/tools`' `code_lines_with_uses` too).
pub fn script_code(source: &str) -> impl Iterator<Item = String> {
    without_comments(source)
        .into_iter()
        .map(|code| code.trim().to_string())
        .take_while(|code| !code.starts_with("#[cfg(test)]"))
        .filter(|code| !code.is_empty())
}

/// R8784000: the folder under `src/scripts/` whose files each hold one body several cards share.
pub const SERIES_FOLDER: &str = "series";

/// R8784000: how a card's code names its series: this path, then the series file's module.
const SERIES_PATH: &str = "scripts::series::";

/// R8784000: the series a script's code names (`use crate::scripts::series::beam;`), or `None`. An
/// error when it names two, or the folder with no one file (`series::{beam, cannon}`).
pub fn series_of(source: &str) -> Result<Option<String>, String> {
    let mut named: Option<String> = None;
    for code in script_code(source) {
        for (at, _) in code.match_indices(SERIES_PATH) {
            let name: String = code[at + SERIES_PATH.len()..]
                .chars()
                .take_while(|c| is_ident_char(*c))
                .collect();
            if name.is_empty() {
                return Err(format!("`{code}` names no one series file (R8784000)"));
            }
            if named.as_ref().is_some_and(|first| *first != name) {
                return Err(format!(
                    "it names two series, {} and {name} (R8784000)",
                    named.unwrap_or_default()
                ));
            }
            named = Some(name);
        }
    }
    Ok(named)
}

/// R8784000: a card's code as its count, code block and flags read it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardCode {
    /// What the count and the code block read: the script itself, or for a card of a series its
    /// file's constants, then the series file.
    pub body: String,
    /// What the flags read: the script itself, or for a card of a series all of its own code (so a call
    /// left there counts), then the series file.
    pub flagged: String,
}

/// R8784000: the code of the card whose script is `source`, `series` holding each series file's text by
/// its module name. An error when it names a series `series` lacks, or two.
pub fn card_code(source: &str, series: &BTreeMap<String, String>) -> Result<CardCode, String> {
    let Some(name) = series_of(source)? else {
        return Ok(CardCode {
            body: source.to_string(),
            flagged: source.to_string(),
        });
    };
    let shared = series
        .get(&name)
        .ok_or_else(|| format!("no src/scripts/{SERIES_FOLDER}/{name}.rs, the series it names (R8784000)"))?;
    let own: Vec<String> = script_code(source).collect();
    let constants = constant_lines(source);
    Ok(CardCode {
        body: format!("{}\n{shared}", constants.join("\n")),
        flagged: format!("{}\n{shared}", own.join("\n")),
    })
}

/// A script's top-level `const` items above its tests, each line as written, comments out.
fn constant_lines(source: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut inside = false;
    for code in without_comments(source) {
        if code.trim().starts_with("#[cfg(test)]") {
            break;
        }
        inside = inside || code.starts_with("const ") || code.starts_with("pub const ");
        if inside && !code.trim().is_empty() {
            inside = !code.trim_end().ends_with(';');
            lines.push(code);
        }
    }
    lines
}

/// R1846000: a script's code lines: those above `#[cfg(test)]` that hold code once comments are out,
/// `use` declarations included. A card of a series is counted on its `CardCode::body` (R8784000).
pub fn code_lines(source: &str) -> usize {
    script_code(source).count()
}

/// Each line of `source` with its comments taken out (the one `crates/tools`' `count_loc` and
/// `classify` read): `//` to the line's end and nested `/* */` blocks, while a string (plain or raw)
/// or a character literal is read as such, so a `//` inside one is code.
pub fn without_comments(source: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut block_depth = 0usize;
    // `Some(0)` inside a plain string, `Some(n + 1)` inside a raw string of `n` hashes.
    let mut quote: Option<usize> = None;
    for line in source.split('\n') {
        let chars: Vec<char> = line.chars().collect();
        let mut code = String::new();
        let mut i = 0;
        while i < chars.len() {
            let ch = chars[i];
            let next = chars.get(i + 1).copied();
            if block_depth > 0 {
                if ch == '*' && next == Some('/') {
                    block_depth -= 1;
                    i += 2;
                } else if ch == '/' && next == Some('*') {
                    block_depth += 1;
                    i += 2;
                } else {
                    i += 1;
                }
                continue;
            }
            match quote {
                Some(0) => {
                    code.push(ch);
                    if ch == '\\' {
                        if let Some(next) = next {
                            code.push(next);
                        }
                        i += 2;
                        continue;
                    }
                    if ch == '"' {
                        quote = None;
                    }
                    i += 1;
                    continue;
                }
                Some(raw) => {
                    let hashes = raw - 1;
                    code.push(ch);
                    let closes = ch == '"'
                        && chars.len() > i + hashes
                        && chars[i + 1..=i + hashes].iter().all(|c| *c == '#');
                    if closes {
                        code.extend(std::iter::repeat_n('#', hashes));
                        quote = None;
                        i += 1 + hashes;
                    } else {
                        i += 1;
                    }
                    continue;
                }
                None => {}
            }
            if ch == '/' && next == Some('/') {
                break;
            }
            if ch == '/' && next == Some('*') {
                block_depth += 1;
                i += 2;
                continue;
            }
            if ch == '"' {
                quote = Some(0);
                code.push(ch);
                i += 1;
                continue;
            }
            // A raw string, never one a name runs into: `classify` reads TypeScript through here too
            // (R2050000), where `bar"…"` is a name and a string.
            if let Some((length, hashes)) = raw_string_open(&chars, i) {
                code.extend(&chars[i..i + length]);
                quote = Some(hashes + 1);
                i += length;
                continue;
            }
            if ch == '\'' {
                // A character literal (`'x'`, `'\n'`) is one token; a lifetime is a quote and a name.
                // An escaped one closes after its escaped character, which may be a quote (`'\''`).
                let length = if next == Some('\\') {
                    chars
                        .get(i + 3..)
                        .and_then(|rest| rest.iter().position(|c| *c == '\''))
                        .map_or(1, |at| at + 4)
                } else if chars.get(i + 2) == Some(&'\'') {
                    3
                } else {
                    1
                };
                code.extend(&chars[i..(i + length).min(chars.len())]);
                i += length;
                continue;
            }
            code.push(ch);
            i += 1;
        }
        out.push(code);
    }
    out
}
