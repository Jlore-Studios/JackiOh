//! R366: words and shape of printed card text (R432, R1175000; CLAUDE.md rule 7). Hand-written matchers over
//! catalog text (pure crate, SURFACE §3).

use indexmap::{IndexMap, IndexSet};
use jackioh_cards::{CATALOG, catalog_json, chinese_json, chinese_terms_json};
use jackioh_engine::{CardDef, FaceKind, Keyword, KeywordKind, fill_params};
use serde_json::{Map, Value, json};

fn entries() -> Vec<&'static CardDef> {
    CATALOG.values().collect()
}

struct Face {
    card: &'static CardDef,
    face: FaceKind,
    text: String,
    keywords: Vec<Keyword>,
}

fn faces_of(cards: &[&'static CardDef]) -> Vec<Face> {
    cards
        .iter()
        .copied()
        .flat_map(|card| {
            [FaceKind::Base, FaceKind::Radiant].into_iter().map(move |face| Face {
                card,
                face,
                text: fill_params(card, face, None),
                keywords: card.face(face).keywords.clone(),
            })
        })
        .collect()
}

fn keyword_label(keyword: &Keyword) -> String {
    let Some(n) = keyword.n() else {
        return keyword.kind().as_str().to_string();
    };
    if keyword.kind() == KeywordKind::SpellDamage {
        return format!("Spell Damage +{n}");
    }
    if keyword.kind() == KeywordKind::Armor && n == 0 {
        "Armor X".to_string()
    } else {
        format!("{} {n}", keyword.kind().as_str())
    }
}

/// The labels that start a line of their own (R366; Activate is B3.2's, Quest Classic #90's): the Embiggen
/// premium labels (R1175000, R5109001) and a Heroic card's Mighty ones (R5865551), S #79 Orca's and "Activate
/// 3:" to "Activate 6:" (R1857003). "Cry & Death:" labels one line both hooks run: its "Death:" is no second label.
pub(super) const LABELS: &[&str] = &[
    "Cry:",
    "Death:",
    "Cry & Death:",
    "Start of turn:",
    "End of turn:",
    "Aura:",
    "Embiggened (+1):",
    "Embiggened (+2):",
    "Embiggened (+3):",
    "Mighty (+1):",
    "Mighty (+2):",
    "Mighty (+3):",
    "Activate:",
    "Activate 2:",
    "Activate 3:",
    "Activate 4:",
    "Activate 5:",
    "Activate 6:",
    "Activate ♾️:",
    "Alt-Attack:",
    "Cast on draw:",
    "Quest:",
];

/// R746: Bounce is a permanent's return from the field (R692); these faces return a card to hand from
/// elsewhere and say "Return … to hand".
const RETURNS_OFF_THE_FIELD: &[&str] = &[
    "core-023 base",
    "core-023 radiant",
    "core-024 base",
    "core-024 radiant",
    "core-031 base",
    "core-031 radiant",
    "core-037 base",
    "classic-034 base",
    "classic-034 radiant",
    "classic-047 base",
    "classic-047 radiant",
    "classicplus-014 base",
    "classicplus-014 radiant",
    "classicplus-021 radiant",
    "meditative-096-1 base",
    "meditative-096-1 radiant",
    "meditative-008 base",
    "meditative-008 radiant",
    // R9663161: M #21 returns from the graveyard at the end of the turn, as Core #23 does.
    "meditative-021 base",
    "meditative-021 radiant",
    "meditative-057 base",
    "meditative-057 radiant",
    // R2195003: Core #23's snapshot, TG #49.
    "traininggrounds-049 base",
    "traininggrounds-049 radiant",
    // R3557004: S+ #104 returns from the graveyard at the end of the turn, as Core #23 does.
    "stinkyscapeplus-104 base",
    "stinkyscapeplus-104 radiant",
    // R746: IA #101 returns Spells from its graveyard, never off the field.
    "infiniteassault-101 base",
    "infiniteassault-101 radiant",
    // R9663094: VG+ #21 returns from the graveyard at the end of the turn, as Core #23 does.
    "vaingloriousplus-021 base",
    "vaingloriousplus-021 radiant",
];

fn tails_the_lines_label(line: &str, index: usize, label: &str) -> bool {
    LABELS.iter().any(|longer| {
        *longer != label
            && longer.ends_with(label)
            && line.starts_with(longer)
            && longer.len() == index + label.len()
    })
}

fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn boundary(text: &[u8], at: usize) -> bool {
    let before = at > 0 && text.get(at - 1).is_some_and(|b| is_word(*b));
    let after = text.get(at).is_some_and(|b| is_word(*b));
    before != after
}

fn folded(text: &str, insensitive: bool) -> String {
    if insensitive { text.to_ascii_lowercase() } else { text.to_string() }
}

fn every_start(text: &str, needle: &str) -> Vec<usize> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(offset) = text[from..].find(needle) {
        let at = from + offset;
        out.push(at);
        from = at + text[at..].chars().next().map_or(1, char::len_utf8);
    }
    out
}

fn has_words(text: &str, phrase: &str, insensitive: bool) -> bool {
    let hay = folded(text, insensitive);
    let needle = folded(phrase, insensitive);
    let bytes = hay.as_bytes();
    every_start(&hay, &needle).into_iter().any(|at| boundary(bytes, at) && boundary(bytes, at + needle.len()))
}

fn has_word_start(text: &str, phrase: &str, insensitive: bool) -> bool {
    let hay = folded(text, insensitive);
    let needle = folded(phrase, insensitive);
    let bytes = hay.as_bytes();
    every_start(&hay, &needle).into_iter().any(|at| boundary(bytes, at))
}

fn has_text(text: &str, phrase: &str) -> bool {
    text.to_ascii_lowercase().contains(&phrase.to_ascii_lowercase())
}

fn says_library(text: &str) -> bool {
    has_text(text, "library") || has_text(text, "libraries")
}

fn says_sacrifice(text: &str) -> bool {
    has_text(text, "sacrific")
}

fn run_start(bytes: &[u8], end: usize, class: impl Fn(u8) -> bool) -> usize {
    let mut start = end;
    while start > 0 && class(bytes[start - 1]) {
        start -= 1;
    }
    start
}

fn digits_dash_cost(text: &str) -> bool {
    let hay = text.to_ascii_lowercase();
    let bytes = hay.as_bytes();
    every_start(&hay, "-cost").into_iter().any(|at| {
        let start = run_start(bytes, at, |b| b.is_ascii_digit());
        start < at && boundary(bytes, start) && boundary(bytes, at + "-cost".len())
    })
}

fn cost_then_digit(text: &str) -> bool {
    let hay = text.to_ascii_lowercase();
    let bytes = hay.as_bytes();
    every_start(&hay, "cost").into_iter().any(|at| {
        if !boundary(bytes, at) {
            return false;
        }
        let rest = &hay[at + "cost".len()..];
        ["s ", "ing ", " "].iter().any(|tail| {
            rest.strip_prefix(tail)
                .is_some_and(|after| after.bytes().next().is_some_and(|b| b.is_ascii_digit()))
        })
    })
}

fn bracket_then_lowercase_cost(text: &str) -> bool {
    let bytes = text.as_bytes();
    for (open, _) in text.match_indices('(') {
        let mut at = open + 1;
        while at < bytes.len() && !bytes[at].is_ascii_whitespace() {
            if bytes[at] == b')' && at > open + 1 {
                let after = &text[at + 1..];
                for tail in ["+ cost", " cost"] {
                    if let Some(rest) = after.strip_prefix(tail)
                        && !rest.bytes().next().is_some_and(is_word)
                    {
                        return true;
                    }
                }
            }
            at += 1;
        }
    }
    false
}

fn word_dash_cost(text: &str) -> bool {
    let bytes = text.as_bytes();
    every_start(text, "-cost").into_iter().any(|at| {
        let start = run_start(bytes, at, |b| b.is_ascii_alphabetic());
        start < at && boundary(bytes, start) && boundary(bytes, at + "-cost".len())
    })
}

fn paid_then_digit(text: &str) -> bool {
    let hay = text.to_ascii_lowercase();
    every_start(&hay, "(paid ")
        .into_iter()
        .any(|at| hay[at + "(paid ".len()..].bytes().next().is_some_and(|b| b.is_ascii_digit()))
}

fn return_word_end(bytes: &[u8], at: usize) -> Option<usize> {
    if !boundary(bytes, at) {
        return None;
    }
    let end = at + "return".len();
    if bytes.get(end) == Some(&b's') {
        boundary(bytes, end + 1).then_some(end + 1)
    } else {
        boundary(bytes, end).then_some(end)
    }
}

fn segment_end(bytes: &[u8], from: usize, stop: impl Fn(u8) -> bool) -> usize {
    (from..bytes.len()).find(|at| stop(bytes[*at])).unwrap_or(bytes.len())
}

fn return_to_hand_in_a_sentence(text: &str) -> bool {
    let hay = text.to_ascii_lowercase();
    let bytes = hay.as_bytes();
    every_start(&hay, "return").into_iter().any(|at| {
        let Some(end) = return_word_end(bytes, at) else {
            return false;
        };
        let stop = segment_end(bytes, end, |b| b == b'.' || b == b'\n');
        let segment = &hay[..stop];
        every_start(segment, "to")
            .into_iter()
            .filter(|to| *to >= end && boundary(bytes, *to) && boundary(bytes, *to + 2))
            .any(|to| {
                every_start(segment, "hand")
                    .into_iter()
                    .any(|hand| hand >= to + 2 && boundary(bytes, hand) && boundary(bytes, hand + 4))
            })
    })
}

fn return_to_your_hand(text: &str) -> bool {
    let hay = text.to_ascii_lowercase();
    let bytes = hay.as_bytes();
    every_start(&hay, "return").into_iter().any(|at| {
        let end = at + "return".len();
        if !boundary(bytes, at) || !boundary(bytes, end) {
            return false;
        }
        let stop = segment_end(bytes, end, |b| b == b'.' || b == b'\n');
        let segment = &hay[..stop];
        every_start(segment, "to your hand")
            .into_iter()
            .any(|to| to >= end && boundary(bytes, to) && boundary(bytes, to + "to your hand".len()))
    })
}

fn returns_then_to(text: &str, tails: &[&str]) -> bool {
    let hay = text.to_ascii_lowercase();
    let bytes = hay.as_bytes();
    every_start(&hay, "return").into_iter().any(|at| {
        if !boundary(bytes, at) {
            return false;
        }
        let after = &hay[at + "return".len()..];
        let start = if after.starts_with("s ") {
            at + "returns ".len()
        } else if after.starts_with(' ') {
            at + "return ".len()
        } else {
            return false;
        };
        let stop = segment_end(bytes, start, |b| b == b'.');
        let segment = &hay[..stop];
        every_start(segment, "to ").into_iter().filter(|to| *to >= start && boundary(bytes, *to)).any(|to| {
            tails.iter().any(|tail| {
                let end = to + "to ".len() + tail.len();
                segment[to + "to ".len()..].starts_with(tail) && end <= stop && boundary(bytes, end)
            })
        })
    })
}

fn says_bounce_or_bounced(text: &str) -> bool {
    let bytes = text.as_bytes();
    every_start(text, "Bounce").into_iter().any(|at| {
        if !boundary(bytes, at) {
            return false;
        }
        let end = at + "Bounce".len();
        if bytes.get(end) == Some(&b'd') { boundary(bytes, end + 1) } else { boundary(bytes, end) }
    })
}

fn your_turn_trigger(text: &str) -> bool {
    [
        "at the start of your turn",
        "at the end of your turn",
        "at the start and end of your turn",
        "at the end and end of your turn",
        "start of your turn",
        "end of your turn",
    ]
    .iter()
    .any(|phrase| has_words(text, phrase, true))
}

/// R4747000: the fixed display order of a card's keyword line (§6.1), in `KEYWORD_LINE_ORDER`'s sequence; that
/// lives in `jackioh-shared`, which this pure crate may not depend on (CLAUDE.md rule 4), so it is restated
/// here and `jackioh-shared`'s completeness test guards it.
const EXPECTED_ORDER: &[&str] = &[
    "Tradable",
    "Disenchant",
    "Flashback",
    "Temporary",
    "Cloaked",
    "Equip",
    "Stack",
    "Flexible",
    "GIGA",
    "Wide",
    "Woozy",
    "Spell Damage",
    "Lucky",
    "Unlucky",
    "Indestructible",
    "Immutable",
    "Immune to Spells",
    "Untributable",
    "Evasive",
    "Can't attack",
    "Can't Defend",
    "Brittle",
    "Fragile",
    "Durability",
    "Crater",
    "Animated",
    "Animated on your turn",
    "Starship Piece",
    "Starship",
    "Charge",
    "Rush",
    "Windfury",
    "Frenzy",
    "Deft",
    "Taunt",
    "Flying",
    "Ranged",
    "First Strike",
    "Pierce",
    "Crit",
    "Trample",
    "Cleave",
    "Poisonous",
    "Toxic",
    "Burn",
    "Lifesteal",
    "Divine Shield",
    "Armor",
    "Reborn",
];

/// R4747000: `item`'s place on the keyword line: a Tribute count, an Echo count, then its kind's place in
/// `EXPECTED_ORDER` (a numbered item ranks by kind: "Armor 3" as Armor).
fn keyword_line_rank(
    item: &str,
    keywords: &[Keyword],
    labels: &[String],
    is_count: impl Fn(&str) -> Option<u8>,
) -> (u8, usize) {
    if let Some(tier) = is_count(item) {
        return (tier, 0);
    }
    let kind = keywords
        .iter()
        .zip(labels.iter())
        .find(|(_, label)| label.as_str() == item)
        .map(|(keyword, _)| keyword.kind());
    match kind.and_then(|kind| EXPECTED_ORDER.iter().position(|name| *name == kind.as_str())) {
        Some(rank) => (2, rank),
        None => (2, usize::MAX),
    }
}

fn keyword_line_ordered(rank: impl Fn(&str) -> (u8, usize), lead: &[&str]) -> bool {
    let ranks: Vec<(u8, usize)> = lead.iter().map(|item| rank(item)).collect();
    let mut sorted = ranks.clone();
    sorted.sort();
    ranks == sorted
}

fn is_tribute_or_echo_count(item: &str) -> bool {
    if let Some(n) = item.strip_prefix("Echo ") {
        return !n.is_empty() && (n == "X" || n.bytes().all(|b| b.is_ascii_digit()));
    }
    // R7203032: S #86's chosen "Tribute X".
    item.strip_prefix("Tribute ")
        .is_some_and(|n| !n.is_empty() && (n == "X" || n.bytes().all(|b| b.is_ascii_digit())))
}

fn ends_with_a_full_stop(line: &str) -> bool {
    line.ends_with('.') || line.ends_with(".\"") || line.ends_with(".\u{201d}")
}

/// R1445: whether the text before a label ends on an opening double quote, so it opens a quoted granted ability.
fn opens_a_quote(before: &str) -> bool {
    before.ends_with('\u{201c}') || (before.ends_with('"') && before.matches('"').count() % 2 == 1)
}

fn failures(face: &Face) -> Vec<String> {
    let text = face.text.as_str();
    let keywords = &face.keywords;
    // R988: a face in English that names the element glyphs (Meditative #40) is R366's English shape; a face is
    // Chinese when punctuated so (R1302), not when it merely names a glyph.
    if text.chars().any(is_cjk_punctuation) {
        return cjk_failures(text, keywords);
    }
    let mut out: Vec<String> = Vec::new();
    if says_library(text) {
        out.push("says library, not deck".to_string());
    }
    if says_sacrifice(text) {
        out.push("says sacrifice, not Tribute".to_string());
    }
    if digits_dash_cost(text) || cost_then_digit(text) {
        out.push("writes a cost without (N)".to_string());
    }
    // R432: "(N) Cost" is the noun — never the old "Cost (N)", never a lowercase "(N) cost".
    if has_word_start(text, "Cost (", false) {
        out.push("writes the noun as \"Cost (N)\", not \"(N) Cost\"".to_string());
    }
    if bracket_then_lowercase_cost(text) {
        out.push("writes the noun \"(N) cost\" without its capital".to_string());
    }
    if has_word_start(text, "costing (", false) {
        out.push("writes a price as \"costing (N)\", not \"costs (N)\"".to_string());
    }
    if has_word_start(text, "that costs (", true) {
        out.push("writes \"that costs (N)\", not \"(N) Cost\"".to_string());
    }
    if word_dash_cost(text) {
        out.push("writes a kind of cost as \"odd-cost\", not \"odd Cost\"".to_string());
    }
    if paid_then_digit(text) {
        out.push(
            "writes an embiggen card's Embiggened version as \"(paid N\", not \"Embiggened (+N):\""
                .to_string(),
        );
    }
    // R1175000: "Paid (N):" is retired.
    if has_word_start(text, "Paid (", false) {
        out.push(
            "writes an embiggen card's Embiggened version as \"Paid (N):\", not \"Embiggened (+N):\""
                .to_string(),
        );
    }
    // Vocabulary (R692): a face returning a permanent from the field says Bounce; only faces returning a card
    // from elsewhere keep "Return … to hand" (R746).
    if return_to_hand_in_a_sentence(text)
        && !RETURNS_OFF_THE_FIELD.contains(&format!("{} {}", face.card.id, face.face).as_str())
    {
        out.push("says \"Return … to hand\", not Bounce".to_string());
    }
    if has_words(text, "backrow zone", true) {
        out.push("says backrow zone, not backrow".to_string());
    }
    if your_turn_trigger(text) {
        out.push("writes turn trigger as (Start|End) of your turn, not (Start|End) of turn:".to_string());
    }
    if has_words(text, "Start of Game", false) {
        out.push("writes \"Start of Game\", not \"Start of game\"".to_string());
    }
    if has_words(text, "Once per Turn", false) {
        out.push("writes \"Once per Turn\", not \"Once per turn\"".to_string());
    }
    if has_words(text, "Cannot be in Defense Position", true) {
        out.push(
            "writes \"Cannot be in Defense Position\", not \"Can't be in Defense Position\"".to_string(),
        );
    }
    if has_words(text, "Trigger the Cry", true) {
        out.push("writes \"Trigger the Cry\", not \"Trigger a Cry\"".to_string());
    }
    if has_words(text, "Set a hero's health", true) {
        out.push("writes \"Set a hero's health\", not \"Set health\"".to_string());
    }
    if has_words(text, "End your turn", true) {
        out.push("writes \"End your turn\", not \"End the turn\"".to_string());
    }
    if return_to_your_hand(text) {
        out.push("writes \"to your hand\", not \"to hand\"".to_string());
    }
    let lines: Vec<&str> = if text.is_empty() { Vec::new() } else { text.split('\n').collect() };
    // The keyword list: the first line, when every item is a printed keyword or Tribute cost; a face with
    // keywords leads with them.
    let labels: Vec<String> = keywords.iter().map(keyword_label).collect();
    let list_item = |item: &str| labels.iter().any(|label| label == item) || is_tribute_or_echo_count(item);
    let lead: Vec<&str> = lines.first().copied().unwrap_or("").split(", ").collect();
    let has_list = !lines.is_empty() && lead.iter().copied().all(list_item);
    if has_list
        && !keyword_line_ordered(
            |item| {
                keyword_line_rank(item, keywords, &labels, |item| {
                    is_tribute_or_echo_count(item).then_some(if item.starts_with("Tribute") { 0 } else { 1 })
                })
            },
            &lead,
        )
    {
        out.push(format!(
            "prints its keyword line out of order: \"{}\"",
            lines.first().copied().unwrap_or("")
        ));
    }
    for label in &labels {
        if !has_list || !lead.contains(&label.as_str()) {
            out.push(format!("does not lead with its keyword {label}"));
        }
    }
    for (at, line) in lines.iter().enumerate() {
        if at == 0 && has_list {
            if line.ends_with('.') {
                out.push("ends its keyword line with a full stop".to_string());
            }
            continue;
        }
        if !ends_with_a_full_stop(line) {
            out.push(format!("does not end the line \"{line}\" with a full stop"));
        }
        for label in LABELS {
            // R1445: a label that opens a double-quoted ability the card grants stays in its sentence.
            if line.match_indices(label).any(|(index, _)| {
                index > 0 && !opens_a_quote(&line[..index]) && !tails_the_lines_label(line, index, label)
            }) {
                out.push(format!("does not start \"{label}\" on a line of its own"));
            }
        }
    }
    out
}

// R1302 (MD-B13, ME-CN): a Chinese face (Meditative #32's Radiant face, every face of `chinese.rs`'s table) is
// R366's shape in Chinese punctuation: keyword list joined with "，" on its own line, no full stop; a labeled
// ability ("战吼：") starts its own sentence; every other line ends "。"; a cost stays "(N)".

/// R988: a Chinese-face punctuation character (U+3000–U+303F, U+FF00–U+FFEF).
pub(super) fn is_cjk_punctuation(c: char) -> bool {
    matches!(c, '\u{3000}'..='\u{303f}' | '\u{ff00}'..='\u{ffef}')
}

pub(super) fn chinese_terms() -> Value {
    serde_json::from_str(chinese_terms_json()).expect("crates/cards/chinese-terms.json is JSON")
}

pub(super) fn chinese_keyword_label(keyword: &Keyword, terms: &Value) -> String {
    let word = terms["keywords"][keyword.kind().as_str()]
        .as_str()
        .unwrap_or_else(|| panic!("chinese-terms.json has no keyword {}", keyword.kind().as_str()));
    match keyword.n() {
        None => word.to_string(),
        Some(n) if keyword.kind() == KeywordKind::SpellDamage => format!("{word}+{n}"),
        Some(0) if keyword.kind() == KeywordKind::Armor => format!("{word}X"),
        Some(n) => format!("{word}{n}"),
    }
}

/// `/^(献祭\d+|回响(\d+|X))$/`: as `is_tribute_or_echo_count` (Echo X, R802, prints "回响X").
fn is_chinese_tribute_or_echo_count(item: &str) -> bool {
    if let Some(n) = item.strip_prefix("回响") {
        return !n.is_empty() && (n == "X" || n.bytes().all(|b| b.is_ascii_digit()));
    }
    // R7203032: S #86's chosen "献祭X", as its English "Tribute X".
    item.strip_prefix("献祭")
        .is_some_and(|n| !n.is_empty() && (n == "X" || n.bytes().all(|b| b.is_ascii_digit())))
}

fn ends_with_a_chinese_full_stop(line: &str) -> bool {
    line.ends_with('。') || line.ends_with("。”") || line.ends_with("。」")
}

/// Every R1302 check a Chinese face fails, by name; `keywords` are those its first line must list.
pub(super) fn cjk_failures(text: &str, keywords: &[Keyword]) -> Vec<String> {
    let terms = chinese_terms();
    let ability_labels: Vec<&str> = LABELS
        .iter()
        .map(|label| {
            terms["labels"][*label]
                .as_str()
                .unwrap_or_else(|| panic!("chinese-terms.json has no label {label}"))
        })
        .collect();
    let mut out: Vec<String> = Vec::new();
    let lines: Vec<&str> = if text.is_empty() { Vec::new() } else { text.split('\n').collect() };
    let labels: Vec<String> = keywords.iter().map(|keyword| chinese_keyword_label(keyword, &terms)).collect();
    let list_item =
        |item: &str| labels.iter().any(|label| label == item) || is_chinese_tribute_or_echo_count(item);
    let lead: Vec<&str> = lines.first().copied().unwrap_or("").split('，').collect();
    let has_list = !lines.is_empty() && lead.iter().copied().all(list_item);
    if has_list
        && !keyword_line_ordered(
            |item| {
                keyword_line_rank(item, keywords, &labels, |item| {
                    is_chinese_tribute_or_echo_count(item).then_some(if item.starts_with("献祭") {
                        0
                    } else {
                        1
                    })
                })
            },
            &lead,
        )
    {
        out.push(format!(
            "prints its keyword line out of order: \"{}\"",
            lines.first().copied().unwrap_or("")
        ));
    }
    for label in &labels {
        if !has_list || !lead.contains(&label.as_str()) {
            out.push(format!("does not lead with its keyword {label}"));
        }
    }
    for (at, line) in lines.iter().enumerate() {
        if let Some(mark) = line.chars().find(|c| matches!(c, '.' | ',' | ';' | ':')) {
            out.push(format!("writes the ASCII \"{mark}\" in \"{line}\""));
        }
        if line.contains(['（', '）']) {
            out.push(format!("writes a full-width bracket in \"{line}\", not \"(N)\""));
        }
        if at == 0 && has_list {
            if line.ends_with('。') {
                out.push("ends its keyword line with a full stop".to_string());
            }
            continue;
        }
        if !ends_with_a_chinese_full_stop(line) {
            out.push(format!("does not end the line \"{line}\" with \"。\""));
        }
        for label in &ability_labels {
            for (index, _) in line.match_indices(label) {
                if line[..index].ends_with(['。', '；']) {
                    out.push(format!("does not start \"{label}\" on a line of its own"));
                }
            }
        }
    }
    out
}

fn described(face: &Face) -> String {
    format!("{} {}: {}", face.card.id, face.face, face.text)
}

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_string()).collect()
}

fn sorted(mut values: Vec<String>) -> Vec<String> {
    values.sort();
    values
}

// The patch history (B4.2, R388, R646): `crates/cards/patches/`, compiled in.

type Entry = IndexMap<String, Value>;

type Catalog = IndexMap<String, Entry>;

/// R5268000: each shipped snapshot as `patches/deltas/` folds to it.
#[path = "../../src/snapshot_fold.rs"]
mod snapshot_fold;

const PATCHES_JSON: &str = include_str!("../../patches/patches.json");

fn read_snapshot(version: &str) -> Catalog {
    snapshot_fold::snapshot(version)
}

fn shipped_versions() -> Vec<String> {
    let patches: Vec<Value> = serde_json::from_str(PATCHES_JSON).expect("patches.json is a list of patches");
    patches
        .iter()
        .filter_map(|patch| patch.get("version").and_then(Value::as_str).map(str::to_string))
        .collect()
}

fn current_catalog() -> Catalog {
    serde_json::from_str(catalog_json()).expect("catalog.json is a catalog")
}

fn stringify<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_string(value).expect("a catalog entry serializes")
}

fn face_of<'a>(entry: &'a Entry, face: &str) -> &'a Map<String, Value> {
    match entry.get(face).and_then(Value::as_object) {
        Some(object) => object,
        None => panic!("an entry's {face} face is an object"),
    }
}

fn set_or_remove<K: Into<String>>(object: &mut IndexMap<String, Value>, key: K, value: Option<&Value>) {
    let key = key.into();
    match value {
        Some(value) => {
            object.insert(key, value.clone());
        }
        None => {
            object.shift_remove(&key);
        }
    }
}

fn set_or_remove_in(object: &mut Map<String, Value>, key: &str, value: Option<&Value>) {
    match value {
        Some(value) => {
            object.insert(key.to_string(), value.clone());
        }
        None => {
            object.remove(key);
        }
    }
}

fn without_text(card: &Entry) -> Entry {
    let mut out = card.clone();
    for face in ["base", "radiant"] {
        let mut printed = face_of(card, face).clone();
        printed.insert("text".to_string(), Value::from(""));
        out.insert(face.to_string(), Value::Object(printed));
    }
    out
}

fn restore_face_fields(current: &Entry, prior: &Entry, fields: &[&str]) -> Entry {
    let mut out = current.clone();
    for face in ["base", "radiant"] {
        let mut printed = face_of(current, face).clone();
        let before = face_of(prior, face);
        for field in fields {
            set_or_remove_in(&mut printed, field, before.get(*field));
        }
        out.insert(face.to_string(), Value::Object(printed));
    }
    out
}

fn face_field<'a>(entry: &'a Entry, face: &str, field: &str) -> Option<&'a Value> {
    face_of(entry, face).get(field)
}

fn face_text(catalog: &Catalog, id: &str, face: &str) -> String {
    catalog
        .get(id)
        .and_then(|entry| face_field(entry, face, "text"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

/// readSnapshot(version) : CATALOG` — a patch pending until `patches ship` promotes it
/// (R646) is the current catalog until then, its snapshot after.
fn after_patch(version: &str) -> (bool, Catalog) {
    let shipped = shipped_versions().iter().any(|shipped| shipped == version);
    let after = if shipped { read_snapshot(version) } else { current_catalog() };
    (shipped, after)
}

mod r366_the_words_a_card_s_text_uses_spec_11_patch_v0_1_1 {
    use super::*;

    fn swept() -> Vec<Face> {
        faces_of(&entries())
    }

    #[test]
    fn r366_calls_the_library_the_deck_and_a_tribute_a_tribute_on_every_face() {
        let wrong: Vec<String> = swept()
            .iter()
            .filter(|face| says_library(&face.text) || says_sacrifice(&face.text))
            .map(described)
            .collect();
        assert_eq!(wrong, Vec::<String>::new());
    }

    #[test]
    fn r432_writes_a_specific_cost_as_the_noun_n_cost_a_price_as_the_verb_costs_n_and_an_embiggened_version_as_embiggened_n()
     {
        let wrong: Vec<String> = swept()
            .iter()
            .filter(|face| failures(face).iter().any(|why| why.contains("cost") || why.contains("embiggen")))
            .map(described)
            .collect();
        assert_eq!(wrong, Vec::<String>::new());
    }

    #[test]
    fn r366_leads_with_the_face_s_printed_keywords_on_a_line_of_their_own_starts_each_labeled_ability_on_its_own_line_and_ends_every_other_line_with_a_full_stop()
     {
        let wrong: Vec<String> = swept()
            .iter()
            .flat_map(|face| {
                failures(face)
                    .into_iter()
                    .map(|why| format!("{} {} {why}: {}", face.card.id, face.face, face.text))
                    .collect::<Vec<_>>()
            })
            .collect();
        assert_eq!(wrong, Vec::<String>::new());
    }

    #[test]
    fn r1445_a_label_may_open_a_double_quoted_granted_ability_inside_a_line_and_only_the_granting_faces_quote_one()
     {
        let dummy_card = entries()[0];
        let check = |text: &str| -> Vec<String> {
            failures(&Face {
                card: dummy_card,
                face: FaceKind::Base,
                text: text.to_string(),
                keywords: Vec::new(),
            })
        };
        let inside = "does not start \"Death:\" on a line of its own";
        assert_eq!(
            check("Cry: Summon a random (1) Cost Unit. It gains \"Death: Add 1 random Book to your hand.\""),
            Vec::<String>::new()
        );
        assert_eq!(
            check("Cry: Summon a Unit. It gains \u{201c}Death: Draw 1.\u{201d}"),
            Vec::<String>::new()
        );
        assert!(check("Cry: Summon a Unit. Death: Draw 1.").iter().any(|why| why == inside));
        assert!(check("Cry: Say \"hi.\"Death: Draw 1.").iter().any(|why| why == inside));
        assert!(check("Cry: Summon a Unit. It gains 'Death: Draw 1.'").iter().any(|why| why == inside));
        // Faces that quote a label: the two granting a Death (R1107), Meditative+ #9's Embiggened Cry, S #26
        // ZolarKeth's granted Activate, S+ #93's granted line, and FvH #21's granted Death and #79's granted
        // end of turn (R5235000), on both faces.
        let quoting: Vec<String> = swept()
            .iter()
            .filter(|face| {
                face.text.split('\n').any(|line| {
                    LABELS.iter().any(|label| {
                        line.match_indices(label).any(|(index, _)| index > 0 && opens_a_quote(&line[..index]))
                    })
                })
            })
            .map(|face| format!("{} {}", face.card.id, face.face))
            .collect();
        assert_eq!(
            sorted(quoting),
            strings(&[
                "felinorsvshumans-021 base",
                "felinorsvshumans-021 radiant",
                "felinorsvshumans-079 base",
                "felinorsvshumans-079 radiant",
                "meditative-058 base",
                "meditative-058 radiant",
                "meditative-059 base",
                "meditative-059 radiant",
                "meditativeplus-009 base",
                "meditativeplus-009 radiant",
                "stinkyscape-026 base",
                "stinkyscape-026 radiant",
                "stinkyscapeplus-093 base",
                "stinkyscapeplus-093 radiant",
                // R5865100: VG #54 Viola and #69 Yates grant their options' abilities.
                "vainglorious-054 base",
                "vainglorious-054 radiant",
                "vainglorious-069 base",
                "vainglorious-069 radiant",
                // Vainglorious #72 Ringo's Embiggened Activate, as Meditative+ #9's Cry.
                "vainglorious-072 base",
                "vainglorious-072 radiant",
                // VG #80.4's granted end of turn (R5237006).
                "vainglorious-080-4 base",
                "vainglorious-080-4 radiant",
                // R7758000: VG #200's granted Activate.
                "vainglorious-200 base",
                "vainglorious-200 radiant",
                "vaingloriousplus-010 base",
                "vaingloriousplus-010 radiant",
            ])
        );
    }

    #[test]
    fn r692_prints_bounce_for_a_permanent_s_return_to_hand_from_the_field_and_no_other_face_says_return_to_hand()
     {
        let faces = faces_of(&entries());
        let stale: Vec<String> = faces
            .iter()
            .filter(|f| {
                returns_then_to(&f.text, &["its owner's hand", "their owner's hand", "your hand", "hand"])
                    && !RETURNS_OFF_THE_FIELD.contains(&format!("{} {}", f.card.id, f.face).as_str())
            })
            .map(described)
            .collect();
        assert_eq!(stale, Vec::<String>::new());
        let bouncing: &[(&str, FaceKind)] = &[
            ("core-017", FaceKind::Base),
            ("core-017", FaceKind::Radiant),
            ("core-052", FaceKind::Radiant),
            ("classic-014", FaceKind::Base),
            ("classic-022", FaceKind::Base),
            ("classic-022", FaceKind::Radiant),
            ("classic-066", FaceKind::Base),
            ("classic-066", FaceKind::Radiant),
        ];
        for (id, face) in bouncing {
            let text = faces
                .iter()
                .find(|f| f.card.id == *id && f.face == *face)
                .map(|f| f.text.clone())
                .unwrap_or_default();
            assert!(says_bounce_or_bounced(&text), "{id} {face}");
        }
    }

    #[test]
    fn r746_says_return_to_hand_never_bounce_where_a_card_returns_from_the_graveyard_exile_or_a_resolved_spell_issue_354()
     {
        let faces = faces_of(&entries());
        let returning: Vec<String> = faces
            .iter()
            .filter(|f| returns_then_to(&f.text, &["hand"]))
            .map(|f| format!("{} {}", f.card.id, f.face))
            .collect();
        assert_eq!(sorted(returning), sorted(strings(RETURNS_OFF_THE_FIELD)));
        for key in RETURNS_OFF_THE_FIELD {
            let text = faces
                .iter()
                .find(|f| format!("{} {}", f.card.id, f.face) == *key)
                .map(|f| f.text.clone())
                .unwrap_or_default();
            assert!(!has_word_start(&text, "Bounce", false), "{key}");
        }
    }

    #[test]
    fn r366_patch_v0_2_1_only_changes_base_text_and_radiant_text_between_v0_2_0_and_v0_2_1() {
        let before = read_snapshot("v0.2.0");
        let after = read_snapshot("v0.2.0b");
        let mut differing_cards: Vec<String> = Vec::new();
        for (id, current_card) in &after {
            let prior_card = before.get(id);
            assert!(prior_card.is_some(), "card {id} existed in v0.2.0");
            let Some(prior_card) = prior_card else { continue };

            let prior_non_text = without_text(prior_card);
            let current_non_text = without_text(current_card);
            assert_eq!(current_non_text, prior_non_text, "non-text fields of {id}");

            if stringify(prior_card) != stringify(current_card) {
                differing_cards.push(id.clone());
            }
        }
        assert_eq!(
            differing_cards,
            strings(&[
                "core-017",
                "core-023",
                "core-024",
                "core-031",
                "core-067",
                "classic-010",
                "classic-014",
                "classic-022",
                "classic-025",
                "classic-029",
                "classic-034",
                "classic-047",
                "classic-054",
                "classic-063",
                "classic-065",
                "classic-066",
                "classicplus-014",
                "classicplus-019-5",
                "classicplus-021",
                "classicplus-026",
                "classicplus-034",
                "classicplus-052",
            ])
        );
    }

    #[test]
    fn r366_patch_v0_2_2_changes_only_its_mechanics_cards_between_v0_2_1_and_v0_2_2() {
        let before = read_snapshot("v0.2.0b");
        let after = read_snapshot("v0.2.1");
        let mut non_text_changed: IndexMap<String, Vec<String>> = IndexMap::new();
        let mut differing_cards: Vec<String> = Vec::new();
        for (id, current_card) in &after {
            let prior_card = before.get(id);
            assert!(prior_card.is_some(), "card {id} existed in v0.2.0b");
            let Some(prior_card) = prior_card else { continue };

            let prior_non_text = without_text(prior_card);
            let current_non_text = without_text(current_card);
            let fields: IndexSet<&String> = prior_non_text.keys().chain(current_non_text.keys()).collect();
            let changed: Vec<String> = fields
                .into_iter()
                .filter(|field| prior_non_text.get(*field) != current_non_text.get(*field))
                .cloned()
                .collect();
            if !changed.is_empty() {
                non_text_changed.insert(id.clone(), changed);
            }

            if stringify(prior_card) != stringify(current_card) {
                differing_cards.push(id.clone());
            }
        }
        let expected_fields: &[(&str, &[&str])] = &[
            ("core-091", &["tags"]),
            ("classic-010", &["params"]),
            ("classic-027", &["tags"]),
            ("classic-039", &["tags"]),
            ("classic-042", &["tags"]),
            ("classic-043", &["tags"]),
            ("classic-053", &["tags"]),
            ("classic-059", &["tags"]),
            ("classic-061", &["tags"]),
            ("classic-062", &["tags"]),
            ("classic-063", &["tags"]),
            ("classic-069", &["tags"]),
            ("classic-070", &["tags"]),
            ("classic-074", &["tags"]),
            ("classic-076", &["tags"]),
            ("classic-078", &["tags"]),
            ("classic-087", &["tags"]),
            ("classicplus-003", &["tags"]),
            ("classicplus-032-3", &["refs"]),
            ("classicplus-050", &["params", "loc"]),
            ("classicplus-070", &["loc"]),
        ];
        let expected: IndexMap<String, Vec<String>> =
            expected_fields.iter().map(|(id, fields)| ((*id).to_string(), strings(fields))).collect();
        assert_eq!(non_text_changed, expected);
        assert_eq!(
            differing_cards,
            strings(&[
                "core-091",
                "classic-010",
                "classic-027",
                "classic-033",
                "classic-039",
                "classic-042",
                "classic-043",
                "classic-053",
                "classic-059",
                "classic-061",
                "classic-062",
                "classic-063",
                "classic-069",
                "classic-070",
                "classic-074",
                "classic-076",
                "classic-078",
                "classic-087",
                "classicplus-003",
                "classicplus-032-3",
                "classicplus-050",
                "classicplus-070",
            ])
        );
    }

    const ANIMATED_IN_V0_2_3: &[&str] = &[
        "core-014",
        "core-033",
        "core-038",
        "core-065",
        "core-073",
        "classic-004",
        "classic-007",
        "classic-062",
        "classic-064",
        "classic-087",
        "classicplus-007",
        "classicplus-012-5",
        "classicplus-012-7",
        "classicplus-031",
        "classicplus-061",
        "classicplus-063",
        "classicplus-070",
        "classicplus-078",
    ];

    fn is_number(value: Option<&Value>) -> bool {
        value.is_some_and(Value::is_number)
    }

    #[test]
    fn r366_patch_v0_2_3_only_animates_eighteen_field_spells_rewords_ivory_tower_and_moves_final_gambit_s_loc_between_v0_2_2_and_v0_2_3()
     {
        let before = read_snapshot("v0.2.1");
        let after = read_snapshot("v0.2.2");
        let animated: IndexSet<&str> = ANIMATED_IN_V0_2_3.iter().copied().collect();
        let mut changed: Vec<String> = Vec::new();
        for (id, current_card) in &after {
            let prior_card = before.get(id);
            assert!(prior_card.is_some(), "card {id} existed in v0.2.1");
            let Some(prior_card) = prior_card else { continue };
            if stringify(prior_card) != stringify(current_card) {
                changed.push(id.clone());
            }

            if animated.contains(id.as_str()) {
                for face in ["base", "radiant"] {
                    assert!(
                        face_field(prior_card, face, "attack").is_none(),
                        "{id} {face} had no stats before v0.2.2"
                    );
                    assert!(
                        face_field(prior_card, face, "health").is_none(),
                        "{id} {face} had no stats before v0.2.2"
                    );
                    assert_eq!(
                        face_field(prior_card, face, "keywords"),
                        Some(&json!([])),
                        "{id} {face} had no keywords before v0.2.2"
                    );
                    assert_eq!(
                        face_field(current_card, face, "keywords"),
                        Some(&json!([{ "kind": "Animated" }])),
                        "{id} {face} gains Animated"
                    );
                    assert!(is_number(face_field(current_card, face, "attack")), "{id} {face} gains attack");
                    assert!(is_number(face_field(current_card, face, "health")), "{id} {face} gains health");
                    let prior_text =
                        face_field(prior_card, face, "text").and_then(Value::as_str).unwrap_or_default();
                    assert_eq!(
                        face_field(current_card, face, "text").and_then(Value::as_str),
                        Some(format!("Animated\n{prior_text}").as_str()),
                        "{id} {face} prints Animated"
                    );
                }
                assert_eq!(
                    restore_face_fields(current_card, prior_card, &["attack", "health", "keywords", "text"]),
                    *prior_card,
                    "only Animated fields differ on {id}"
                );
            } else if id == "classicplus-033" {
                // Ivory Tower: the Stack aura is replaced by the fusion text; no stats.
                for face in ["base", "radiant"] {
                    assert_eq!(
                        face_field(current_card, face, "keywords"),
                        Some(&json!([])),
                        "{id} {face} gains no keywords"
                    );
                    assert!(face_field(current_card, face, "attack").is_none(), "{id} {face} gains no stats");
                    assert!(face_field(current_card, face, "health").is_none(), "{id} {face} gains no stats");
                }
                assert_eq!(
                    face_field(current_card, "base", "text").and_then(Value::as_str),
                    Some("The first Unit you stack onto this is fused into it.")
                );
                assert_eq!(
                    face_field(current_card, "radiant", "text").and_then(Value::as_str),
                    Some("The first Unit you stack onto this becomes Radiant and is fused into it.")
                );
                let mut restored = restore_face_fields(current_card, prior_card, &["text"]);
                set_or_remove(&mut restored, "loc", prior_card.get("loc"));
                assert_eq!(restored, *prior_card, "only text and loc differ on {id}");
            } else if id == "classic-052" {
                // Final Gambit's follow-up gained its R216 guard: only the script's loc moves.
                let mut restored = current_card.clone();
                set_or_remove(&mut restored, "loc", prior_card.get("loc"));
                assert_eq!(restored, *prior_card, "only loc differs on {id}");
            } else {
                assert_eq!(current_card, prior_card, "card {id} unchanged by v0.2.2");
            }
        }
        let mut expected = strings(ANIMATED_IN_V0_2_3);
        expected.extend(strings(&["classicplus-033", "classic-052"]));
        assert_eq!(sorted(changed), sorted(expected));
    }

    #[test]
    fn r366_patch_v0_2_4_aims_solarius_prime_and_appropriations_keywords_deft_duelist_and_moves_two_locs_between_v0_2_3_and_v0_2_4()
     {
        let before = read_snapshot("v0.2.2");
        let (_, after) = after_patch("v0.2.2b");
        let five: IndexSet<&str> =
            ["classic-003", "classicplus-010", "classicplus-038-1", "classicplus-040", "core-045"]
                .into_iter()
                .collect();
        let mut changed: Vec<String> = Vec::new();
        for (id, current_card) in &after {
            let prior_card = before.get(id);
            assert!(prior_card.is_some(), "card {id} existed in v0.2.2");
            let Some(prior_card) = prior_card else { continue };
            if stringify(prior_card) != stringify(current_card) {
                changed.push(id.clone());
            }
        }
        // Another pending fragment's cards differ too (R646), so the diff is read on this patch's claims.
        let claimed: Vec<String> = changed.into_iter().filter(|id| five.contains(id.as_str())).collect();
        assert_eq!(sorted(claimed), sorted(five.iter().map(|id| (*id).to_string()).collect()));
        // Deft Duelist prints the Deft keyword on both faces (R49).
        assert_eq!(face_text(&after, "core-045", "base"), "Charge, Deft");
        assert_eq!(face_text(&after, "core-045", "radiant"), "Charge, Armor 1, Deft");
        // The aimed casts say so on the face (R656).
        for face in ["base", "radiant"] {
            assert!(
                face_text(&after, "classicplus-038-1", face)
                    .contains("Each aims at enemies when it harms and at your side when it helps.")
            );
            assert!(
                face_text(&after, "classicplus-040", face)
                    .contains("aim at enemies when they harm and at your side when they help.")
            );
        }
        for id in ["classic-003", "classicplus-010"] {
            let prior_card = &before[id];
            let mut restored = after[id].clone();
            set_or_remove(&mut restored, "loc", prior_card.get("loc"));
            assert_eq!(restored, *prior_card, "{id}");
        }
    }

    #[test]
    fn r366_patch_v0_2_10_issue_88_changes_exactly_the_balance_patch_cards_against_the_patch_before_it() {
        // v0.2.10 (made as v0.2.15, renumbered by R743) ships after v0.2.9: its baseline is the newest shipped
        // snapshot while pending, the patch before it once shipped.
        let versions = shipped_versions();
        let at = versions.iter().position(|version| version == "v0.2.5");
        let baseline = match at {
            None => versions.last().cloned().expect("a shipped patch"),
            Some(at) => versions[at - 1].clone(),
        };
        let before = read_snapshot(&baseline);
        let after = if at.is_none() { current_catalog() } else { read_snapshot("v0.2.5") };
        // The top-level fields each balance card may move; every other field restores the baseline.
        let allowed_fields: &[(&str, &[&str])] = &[
            ("core-017", &["base", "radiant"]),
            ("core-021", &["loc"]),
            ("core-023", &["base", "radiant"]),
            ("core-024", &["base", "radiant"]),
            ("core-031", &["base", "radiant"]),
            ("core-032", &["base", "radiant"]),
            ("core-052", &["radiant"]),
            ("classic-004", &["tags", "loc", "base"]),
            ("classic-008", &["loc"]),
            ("classic-010", &["cost"]),
            ("classic-014", &["base"]),
            ("classic-015", &["base", "radiant"]),
            ("classic-018", &["loc", "base"]),
            ("classic-020", &["loc"]),
            ("classic-021", &["base", "radiant"]),
            ("classic-022", &["params", "loc", "base", "radiant"]),
            ("classic-023", &["loc"]),
            ("classic-025", &["loc", "base"]),
            ("classic-026", &["loc"]),
            ("classic-028", &["base"]),
            ("classic-033", &["radiant"]),
            ("classic-034", &["loc", "base", "radiant"]),
            ("classic-037", &["cost"]),
            ("classic-038", &["base", "radiant"]),
            ("classic-043", &["cost"]),
            ("classic-046", &["base"]),
            ("classic-047", &["base", "radiant"]),
            ("classic-048", &["radiant"]),
            ("classic-054", &["base"]),
            ("classic-064", &["loc"]),
            ("classic-065", &["loc", "radiant"]),
            ("classic-066", &["base", "radiant"]),
            ("classic-074", &["loc", "base", "radiant"]),
            ("classic-075", &["cost"]),
            ("classic-080", &["base", "radiant"]),
            ("classic-083", &["params", "base", "radiant"]),
            ("classic-088", &["loc", "base", "radiant"]),
            ("classic-090", &["base", "radiant"]),
            ("classicplus-007", &["base"]),
            ("classicplus-012-6", &["type", "base", "radiant"]),
            ("classicplus-014", &["params", "loc", "base", "radiant"]),
            ("classicplus-019", &["loc"]),
            ("classicplus-021", &["radiant"]),
            ("classicplus-030", &["cost"]),
            ("classicplus-031", &["base", "radiant"]),
            ("classicplus-038", &["params", "loc", "base", "radiant"]),
            ("classicplus-039", &["params", "loc", "base", "radiant"]),
            ("classicplus-040", &["base", "radiant"]),
            ("classicplus-042", &["refs", "base", "radiant"]),
            ("classicplus-042-1", &["loc"]),
            ("classicplus-046", &["params", "loc", "base", "radiant"]),
            ("classicplus-053", &["params", "loc", "base", "radiant"]),
            ("classicplus-056", &["loc"]),
            ("classicplus-060", &["loc", "base", "radiant"]),
            ("classicplus-063", &["params", "loc", "base", "radiant"]),
            ("classicplus-065", &["refs", "params", "base", "radiant"]),
            ("classicplus-065-2", &["params", "base", "radiant"]),
            ("classicplus-065-4", &["radiant"]),
            ("classicplus-066", &["refs", "base", "radiant"]),
            ("classicplus-073-1", &["loc", "base", "radiant"]),
            ("classicplus-074", &["base", "radiant"]),
            ("classicplus-078", &["params", "loc", "base", "radiant"]),
        ];
        let allowed: IndexMap<&str, &[&str]> = allowed_fields.iter().copied().collect();
        let mut changed: Vec<String> = Vec::new();
        for (id, current_card) in &after {
            let prior_card = before.get(id);
            assert!(prior_card.is_some(), "card {id} is not new in v0.2.5");
            let Some(prior_card) = prior_card else { continue };
            if stringify(prior_card) != stringify(current_card) {
                changed.push(id.clone());
            }
            let Some(fields) = allowed.get(id.as_str()) else {
                assert_eq!(current_card, prior_card, "card {id} unchanged by v0.2.5");
                continue;
            };
            let mut restored = current_card.clone();
            for field in *fields {
                set_or_remove(&mut restored, *field, prior_card.get(*field));
            }
            assert_eq!(restored, *prior_card, "only {} differ on {id}", fields.join(", "));
        }
        assert_eq!(sorted(changed), sorted(allowed.keys().map(|id| (*id).to_string()).collect()));
    }

    #[test]
    fn r366_patch_v0_2_5_removes_animated_from_the_eighteen_v0_2_3_field_spells_between_v0_2_3_and_v0_2_5() {
        let before = read_snapshot("v0.2.2");
        let (_, after) = after_patch("v0.2.3");
        let unanimated: IndexSet<&str> = ANIMATED_IN_V0_2_3.iter().copied().collect();
        let mut changed: Vec<String> = Vec::new();
        for (id, current_card) in &after {
            let prior_card = before.get(id);
            assert!(prior_card.is_some(), "card {id} existed in v0.2.2");
            let Some(prior_card) = prior_card else { continue };
            if stringify(prior_card) != stringify(current_card) {
                changed.push(id.clone());
            }
            if !unanimated.contains(id.as_str()) {
                continue;
            }

            for face in ["base", "radiant"] {
                assert!(face_field(current_card, face, "attack").is_none(), "{id} {face} loses its stats");
                assert!(face_field(current_card, face, "health").is_none(), "{id} {face} loses its stats");
                assert_eq!(
                    face_field(current_card, face, "keywords"),
                    Some(&json!([])),
                    "{id} {face} loses Animated"
                );
                assert_eq!(
                    face_field(prior_card, face, "keywords"),
                    Some(&json!([{ "kind": "Animated" }])),
                    "{id} {face} printed Animated"
                );
                assert!(is_number(face_field(prior_card, face, "attack")), "{id} {face} printed attack");
                assert!(is_number(face_field(prior_card, face, "health")), "{id} {face} printed health");
                let current_text =
                    face_field(current_card, face, "text").and_then(Value::as_str).unwrap_or_default();
                assert_eq!(
                    face_field(prior_card, face, "text").and_then(Value::as_str),
                    Some(format!("Animated\n{current_text}").as_str()),
                    "{id} {face} printed Animated"
                );
            }
            assert_eq!(
                restore_face_fields(current_card, prior_card, &["attack", "health", "keywords", "text"]),
                *prior_card,
                "only Animated fields differ on {id}"
            );
        }
        let claimed: Vec<String> =
            changed.into_iter().filter(|id| unanimated.contains(id.as_str())).collect();
        assert_eq!(sorted(claimed), sorted(strings(ANIMATED_IN_V0_2_3)));
    }

    #[test]
    fn r366_patch_v0_2_7_takes_craft_a_card_s_radiant_draw_off_and_moves_plague_chalice_s_loc_between_v0_2_6_and_v0_2_7()
     {
        let before = read_snapshot("v0.2.3b");
        let (shipped, after) = after_patch("v0.2.3c");
        // The current catalog also carries other pending patches' claims (R646), theirs to prove: a pure crate's
        // test cannot list `patches/pending/` (SURFACE §3); `cargo jackioh patches check` proves them. v0.2.7
        // has shipped, so its snapshot holds none.
        assert!(
            shipped,
            "v0.2.3c is pending: its baseline needs the other pending fragments' claims, which `cargo jackioh patches check` reads"
        );
        let others: IndexSet<String> = IndexSet::new();
        let changed: Vec<String> = after
            .iter()
            .filter(|(id, _)| !others.contains(id.as_str()))
            .filter(|(id, card)| before.get(id.as_str()).map(stringify) != Some(stringify(card)))
            .map(|(id, _)| id.clone())
            .collect();
        assert_eq!(sorted(changed), strings(&["classic-087", "core-099"]));
        let craft_before = &before["core-099"];
        assert_eq!(
            face_text(&after, "core-099", "radiant"),
            "Discover 3 Units. Fuse them and add the result to your hand. It costs (0)."
        );
        assert_eq!(after["core-099"].get("base"), craft_before.get("base"));
        // Plague Chalice moves only its script's loc (R667's `wouldCounter`).
        let chalice_before = &before["classic-087"];
        let mut restored = after["classic-087"].clone();
        set_or_remove(&mut restored, "loc", chalice_before.get("loc"));
        assert_eq!(restored, *chalice_before);
    }

    #[test]
    fn r366_patch_v0_2_1_no_printed_face_uses_any_word_the_vocabulary_table_retired() {
        let wrong: Vec<String> = swept()
            .iter()
            .filter(|face| {
                failures(face).iter().any(|why| {
                    why.contains("not Bounce")
                        || why.contains("backrow zone")
                        || why.contains("turn trigger")
                        || why.contains("that costs")
                        || why.contains("Start of Game")
                        || why.contains("Once per Turn")
                        || why.contains("Defense Position")
                        || why.contains("Trigger the Cry")
                        || why.contains("Set a hero")
                        || why.contains("End your turn")
                        || why.contains("to your hand")
                })
            })
            .map(described)
            .collect();
        assert_eq!(wrong, Vec::<String>::new());
    }

    #[test]
    fn r366_patch_v0_2_1_the_failure_detector_catches_retired_vocabulary_terms() {
        let dummy_card = entries()[0];
        let check = |text: &str| -> Vec<String> {
            failures(&Face {
                card: dummy_card,
                face: FaceKind::Base,
                text: text.to_string(),
                keywords: Vec::new(),
            })
        };
        let has = |found: Vec<String>, why: &str| found.iter().any(|reason| reason == why);
        let turn = "writes turn trigger as (Start|End) of your turn, not (Start|End) of turn:";
        assert!(has(check("Return a target Unit to hand."), "says \"Return … to hand\", not Bounce"));
        assert_eq!(check("Bounce a target Unit."), Vec::<String>::new());
        assert!(has(check("Destroy a backrow zone."), "says backrow zone, not backrow"));
        assert!(has(check("Start of your turn: Draw 1."), turn));
        assert!(has(check("End of your turn: Deal 1 damage."), turn));
        assert!(has(check("At the start of your turn, Draw 1."), turn));
        assert!(has(check("At the end of your turn, Draw 1."), turn));
        assert!(has(check("At the start and end of your turn, this attacks."), turn));
        assert!(has(
            check("Discover a Spell that costs (1)."),
            "writes \"that costs (N)\", not \"(N) Cost\""
        ));
        assert!(has(check("Start of Game: Draw 1."), "writes \"Start of Game\", not \"Start of game\""));
        assert!(has(check("Once per Turn: Gain 1 mana."), "writes \"Once per Turn\", not \"Once per turn\""));
        assert!(has(
            check("Cannot be in Defense Position."),
            "writes \"Cannot be in Defense Position\", not \"Can't be in Defense Position\""
        ));
        assert!(has(
            check("Trigger the Cry of a Unit."),
            "writes \"Trigger the Cry\", not \"Trigger a Cry\""
        ));
        assert!(has(
            check("Set a hero's health to 13."),
            "writes \"Set a hero's health\", not \"Set health\""
        ));
        assert!(has(check("Cast on draw: End your turn."), "writes \"End your turn\", not \"End the turn\""));
        assert!(has(
            check("End of turn: Return this to your hand."),
            "writes \"to your hand\", not \"to hand\""
        ));
        assert!(!has(check("End of turn: Return this to hand."), "writes \"to your hand\", not \"to hand\""));
        assert!(!has(check("Add a card to your hand."), "writes \"to your hand\", not \"to hand\""));
        assert_eq!(check("Cry: Add 2 random Units to your hand. They cost (1)."), Vec::<String>::new());
    }
}

// R1175000: a card with two prices is an embiggen card: its Embiggened version (played at the dearer price)
// is labeled "Embiggened (+N): …", N its premium (R5109001); a Heroic card's, which declares `MIGHTY`, is its
// Mighty version, "Mighty (+N): …" (R5865020, R5865551).

mod r4747000_one_fixed_order_for_every_card_s_keyword_line {
    use super::*;

    fn out_of_order(face: &Face) -> Vec<String> {
        failures(face).into_iter().filter(|why| why.contains("out of order")).collect()
    }

    #[test]
    fn r4747000_a_keyword_line_out_of_order_fails_and_an_ordered_one_passes() {
        let dummy_card = entries()[0];
        let face = |text: &str, keywords: Vec<Keyword>| Face {
            card: dummy_card,
            face: FaceKind::Base,
            text: text.to_string(),
            keywords,
        };
        // Core #3 today: Taunt before Can't Defend is out of order (§6.1 prints Can't Defend first).
        assert_eq!(
            out_of_order(&face(
                "Taunt, Divine Shield, Reborn, Can't Defend",
                vec![Keyword::Taunt, Keyword::DivineShield, Keyword::Reborn, Keyword::CantDefend,],
            )),
            vec!["prints its keyword line out of order: \"Taunt, Divine Shield, Reborn, Can't Defend\""]
        );
        assert_eq!(
            out_of_order(&face(
                "Can't Defend, Taunt, Divine Shield, Reborn",
                vec![Keyword::Taunt, Keyword::DivineShield, Keyword::Reborn, Keyword::CantDefend,],
            )),
            Vec::<String>::new()
        );
        // Tribute and Echo counts keep the head, in that order; numbered items rank by kind.
        assert_eq!(
            out_of_order(&face(
                "Ranged, Flying, Can't Defend, Tribute 2",
                vec![Keyword::Ranged, Keyword::Flying, Keyword::CantDefend,],
            )),
            vec!["prints its keyword line out of order: \"Ranged, Flying, Can't Defend, Tribute 2\""]
        );
        assert!(
            out_of_order(&face(
                "Tribute 2, Can't Defend, Flying, Ranged",
                vec![Keyword::Ranged, Keyword::Flying, Keyword::CantDefend,],
            ))
            .is_empty()
        );
        assert!(out_of_order(&face("Cry: Draw 1 card.", vec![Keyword::Rush])).is_empty());
    }

    #[test]
    fn r4747000_a_chinese_keyword_line_out_of_order_fails_and_an_ordered_one_passes() {
        // 飞行 (Flying) prints before 远程 (Ranged), as the English faces do.
        assert_eq!(
            cjk_failures("远程，飞行\n造成1点伤害。", &[Keyword::Ranged, Keyword::Flying]),
            vec!["prints its keyword line out of order: \"远程，飞行\""]
        );
        assert_eq!(
            cjk_failures("飞行，远程\n造成1点伤害。", &[Keyword::Ranged, Keyword::Flying]),
            Vec::<String>::new()
        );
    }

    #[test]
    fn r4747000_every_face_prints_its_keyword_line_in_the_fixed_order_in_english_and_chinese() {
        let table: Value = serde_json::from_str(chinese_json()).expect("crates/cards/chinese.json is JSON");
        let mut wrong: Vec<String> = Vec::new();
        for face in faces_of(&entries()) {
            for why in out_of_order(&face) {
                wrong.push(format!("{} {} {why}: {}", face.card.id, face.face, face.text));
            }
            let chinese = table[face.card.id.as_str()][face.face.as_str()].as_str().unwrap_or_default();
            for why in cjk_failures(chinese, &face.keywords) {
                if why.contains("out of order") {
                    wrong.push(format!("{} {} {why}: {chinese}", face.card.id, face.face));
                }
            }
        }
        assert_eq!(wrong, Vec::<String>::new());
    }
}

mod r1175000_an_embiggen_card_labels_its_embiggened_version_issue_1175 {
    use super::*;
    use jackioh_engine::CardCost;
    use jackioh_engine::heroic::MIGHTY;

    /// R5865551: the cards whose play declares `MIGHTY` (`heroic::heroic_modes`), on either face: the Heroic cards.
    fn mighty_cards() -> IndexSet<String> {
        jackioh_cards::scripts_of()
            .into_iter()
            .filter(|(_, scripts)| {
                [&scripts.base, &scripts.radiant].iter().any(|script| {
                    script.modes.iter().any(|decl| decl.options.iter().any(|option| option == MIGHTY))
                })
            })
            .map(|(id, _)| id)
            .collect()
    }

    /// The word a card's dearer version is labelled by, and its Chinese: Mighty for a Heroic card (R5865551).
    fn premium_word(card: &CardDef, mighty: &IndexSet<String>) -> (&'static str, &'static str) {
        if mighty.contains(&card.id) { ("Mighty", "强力") } else { ("Embiggened", "加码") }
    }

    /// R5109001: the label names the Embiggen premium, B − A (R5109000), never the price.
    fn embiggened_label(card: &CardDef, mighty: &IndexSet<String>) -> Option<String> {
        let (word, _) = premium_word(card, mighty);
        card.cost.embiggen_premium().map(|premium| format!("{word} (+{premium}):"))
    }

    /// `chinese.json`'s text of one face (R1303).
    fn chinese_face(table: &Value, id: &str, face: FaceKind) -> String {
        table[id][face.as_str()].as_str().unwrap_or_default().to_string()
    }

    #[test]
    fn r1175000_r5109001_every_embiggen_card_starts_a_line_with_embiggened_plus_n_its_premium_on_both_faces_in_english_and_chinese()
     {
        let terms = chinese_terms();
        let mighty = mighty_cards();
        let table: Value = serde_json::from_str(chinese_json()).expect("crates/cards/chinese.json is JSON");
        let mut wrong: Vec<String> = Vec::new();
        let mut cards: IndexSet<&str> = IndexSet::new();
        for face in faces_of(&entries()) {
            let Some(label) = embiggened_label(face.card, &mighty) else {
                continue;
            };
            cards.insert(face.card.id.as_str());
            if !face.text.split('\n').any(|line| line.starts_with(&format!("{label} "))) {
                wrong.push(format!("does not start a line with {label}: {}", described(&face)));
            }
            if !LABELS.contains(&label.as_str()) {
                wrong.push(format!("LABELS has no {label}"));
            }
            let chinese_label = terms["labels"][label.as_str()].as_str().unwrap_or_default();
            let chinese = chinese_face(&table, &face.card.id, face.face);
            if chinese_label.is_empty() || !chinese.split('\n').any(|line| line.starts_with(chinese_label)) {
                wrong.push(format!(
                    "{} {}: the Chinese face does not start a line with {label}'s \"{chinese_label}\": {chinese}",
                    face.card.id, face.face
                ));
            }
        }
        assert_eq!(wrong, Vec::<String>::new());
        // The embiggen cards: Meditative+ #3, #4, #5, #19, #23, #9, Core #83, Classic #35, plus the shipped
        // sets' (R1857000): S #79, #127–#129, #154; S+ #64–#67, #96 (R4353023), #138, #139; FvH #16; S++ #12
        // (R5677000); VG #72, #79.1 and #82 (R8144000); VG+ #10 (R9663141). Every face above is held to the label, a held set's too.
        let shipped: Vec<String> = cards
            .into_iter()
            .filter(|id| CATALOG.get(*id).is_some_and(|card| jackioh_engine::set_ships(card.set)))
            .map(str::to_string)
            .collect();
        assert_eq!(
            sorted(shipped),
            strings(&[
                "classic-035",
                "classicplus-036",
                "core-046",
                "core-056",
                "core-059",
                "core-083",
                "core-084",
                "felinorsvshumans-016",
                // Issue #8566: Plagiarized: Callback's Embiggened (+1): Reborn.
                "felinorsvshumans-139",
                "meditative-021",
                "meditative-046",
                "meditative-081",
                "meditativeplus-003",
                "meditativeplus-004",
                "meditativeplus-005",
                "meditativeplus-009",
                "meditativeplus-019",
                "meditativeplus-023",
                "stinkyscape-079",
                "stinkyscape-127",
                "stinkyscape-128",
                "stinkyscape-129",
                "stinkyscape-154",
                "stinkyscapeplus-064",
                "stinkyscapeplus-065",
                "stinkyscapeplus-066",
                "stinkyscapeplus-067",
                "stinkyscapeplus-096",
                "stinkyscapeplus-138",
                "stinkyscapeplus-139",
                "stinkyscapeplusplus-012",
                "vainglorious-072",
                "vainglorious-079-1",
                "vainglorious-082",
                "vaingloriousplus-010",
            ])
        );
    }

    #[test]
    fn r1175000_only_an_embiggen_card_says_embiggened_and_no_face_says_paid_n_in_english_or_chinese() {
        let table: Value = serde_json::from_str(chinese_json()).expect("crates/cards/chinese.json is JSON");
        let mighty = mighty_cards();
        let wrong: Vec<String> = faces_of(&entries())
            .iter()
            .filter(|face| {
                let labelled = embiggened_label(face.card, &mighty).is_some();
                let heroic = mighty.contains(&face.card.id);
                face.text.contains("Embiggened (") != (labelled && !heroic)
                    || face.text.contains("Mighty (") != (labelled && heroic)
                    || face.text.contains("Paid (")
                    || chinese_face(&table, &face.card.id, face.face).contains("已支付")
            })
            .map(described)
            .collect();
        assert_eq!(wrong, Vec::<String>::new());
        let dummy_card = entries()[0];
        let check = |text: &str| -> Vec<String> {
            failures(&Face {
                card: dummy_card,
                face: FaceKind::Base,
                text: text.to_string(),
                keywords: Vec::new(),
            })
        };
        assert_eq!(
            check("Aura: Draw 1.\nPaid (4): Draw 2 instead."),
            strings(&[
                "writes an embiggen card's Embiggened version as \"Paid (N):\", not \"Embiggened (+N):\""
            ])
        );
        assert_eq!(check("Aura: Draw 1.\nEmbiggened (+2): Draw 2 instead."), Vec::<String>::new());
        assert_eq!(
            check("Aura: Draw 1. Embiggened (+2): Draw 2 instead."),
            strings(&["does not start \"Embiggened (+2):\" on a line of its own"])
        );
    }

    /// R5109001: every Embiggened line names its premium (at least (1)), never its price, in English and Chinese.
    #[test]
    fn r5109001_every_embiggen_cards_label_is_its_premium_of_at_least_1_never_its_price() {
        let table: Value = serde_json::from_str(chinese_json()).expect("crates/cards/chinese.json is JSON");
        let mighty = mighty_cards();
        let mut wrong: Vec<String> = Vec::new();
        for face in faces_of(&entries()) {
            let CardCost::Embiggen { embiggen, .. } = face.card.cost else {
                continue;
            };
            let premium = face.card.cost.embiggen_premium();
            if premium < Some(1) {
                wrong.push(format!("{} has a premium of {premium:?} below 1", face.card.id));
            }
            let Some(label) = embiggened_label(face.card, &mighty) else {
                continue;
            };
            let (word, chinese_word) = premium_word(face.card, &mighty);
            let price_label = format!("{word} ({embiggen}):");
            if !face.text.contains(&label) || face.text.contains(&price_label) {
                wrong.push(format!("does not print {label} in place of {price_label}: {}", described(&face)));
            }
            let chinese = chinese_face(&table, &face.card.id, face.face);
            if chinese.contains(&format!("{chinese_word}({embiggen})：")) {
                wrong.push(format!(
                    "{} {}: the Chinese face prints the price, not the premium: {chinese}",
                    face.card.id, face.face
                ));
            }
        }
        assert_eq!(wrong, Vec::<String>::new());
    }

    /// R5865551: a Heroic card's dearer version is its Mighty one, labelled "Mighty (+N):" by its premium, a label
    /// that starts its own line in English and Chinese, where an embiggen card's says "Embiggened (+N):".
    #[test]
    fn r5865551_a_heroic_cards_dearer_version_is_labelled_mighty_plus_n_on_a_line_of_its_own_in_both_languages()
     {
        let terms = chinese_terms();
        let dummy_card = entries()[0];
        let check = |text: &str| -> Vec<String> {
            failures(&Face {
                card: dummy_card,
                face: FaceKind::Base,
                text: text.to_string(),
                keywords: Vec::new(),
            })
        };
        for premium in 1..=3 {
            let label = format!("Mighty (+{premium}):");
            assert!(LABELS.contains(&label.as_str()), "LABELS has no {label}");
            assert_eq!(
                terms["labels"][label.as_str()].as_str(),
                Some(format!("强力(+{premium})：").as_str())
            );
            assert_eq!(check(&format!("Aura: Draw 1.\n{label} Draw 2.")), Vec::<String>::new());
            assert_eq!(
                check(&format!("Aura: Draw 1. {label} Draw 2.")),
                vec![format!("does not start \"{label}\" on a line of its own")]
            );
        }
        let card = CATALOG["meditativeplus-003"].clone();
        let premium = card.cost.embiggen_premium().expect("Meditative+ #3 is an embiggen card");
        let mut heroic: IndexSet<String> = IndexSet::new();
        heroic.insert(card.id.clone());
        assert_eq!(embiggened_label(&card, &heroic), Some(format!("Mighty (+{premium}):")));
        assert_eq!(embiggened_label(&card, &IndexSet::new()), Some(format!("Embiggened (+{premium}):")));
        // An embiggen card that declares no `MIGHTY` is no Heroic card.
        assert!(!mighty_cards().contains("meditativeplus-003"));
    }
}

/// R1857003: the Stinkyscape set's five labels: "Activate 3:" to "Activate 6:" (R1751000) and S #79 Orca's
/// "Embiggened (+1):" (R5109001), each starting a line as R366's do, in English and Chinese.
mod r1857003_five_labels_the_stinkyscape_set_prints {
    use super::*;

    const STINKYSCAPE_LABELS: &[(&str, &str)] = &[
        ("Activate 3:", "激活3："),
        ("Activate 4:", "激活4："),
        ("Activate 5:", "激活5："),
        ("Activate 6:", "激活6："),
        ("Embiggened (+1):", "加码(+1)："),
    ];

    #[test]
    fn r1857003_r5109001_activate_3_to_6_and_orcas_embiggened_label_are_labels_in_both_languages() {
        let terms = chinese_terms();
        let dummy_card = entries()[0];
        let check = |text: &str| -> Vec<String> {
            failures(&Face {
                card: dummy_card,
                face: FaceKind::Base,
                text: text.to_string(),
                keywords: Vec::new(),
            })
        };
        for (label, chinese) in STINKYSCAPE_LABELS {
            assert!(LABELS.contains(label), "LABELS has no {label}");
            assert_eq!(terms["labels"][*label].as_str(), Some(*chinese), "{label}");
            assert_eq!(check(&format!("Aura: Draw 1.\n{label} Draw 2.")), Vec::<String>::new());
            assert_eq!(
                check(&format!("Aura: Draw 1. {label} Draw 2.")),
                vec![format!("does not start \"{label}\" on a line of its own")],
                "{label}"
            );
            assert_eq!(
                cjk_failures(&format!("光环：抽一张牌。\n{chinese}抽两张牌。"), &[]),
                Vec::<String>::new()
            );
            assert_eq!(
                cjk_failures(&format!("光环：抽一张牌。{chinese}抽两张牌。"), &[]),
                vec![format!("does not start \"{chinese}\" on a line of its own")],
                "{chinese}"
            );
        }
    }
}

mod patch_v0_2_9_wording_issue_44 {
    use super::*;

    fn swept() -> Vec<Face> {
        faces_of(&entries())
    }

    #[test]
    fn r740_no_printed_face_says_plague_token_every_counter_a_player_reads_is_a_plague_counter() {
        let wrong: Vec<String> =
            swept().iter().filter(|face| has_text(&face.text, "Plague Token")).map(described).collect();
        assert_eq!(wrong, Vec::<String>::new());
    }

    #[test]
    fn r741_no_trap_fires_by_activating_every_trap_condition_reads_reveals() {
        let wrong: Vec<String> = swept()
            .iter()
            .filter(|face| {
                ["activate when", "activates when", "this activates", "has activated", "Traps activates"]
                    .iter()
                    .any(|phrase| has_text(&face.text, phrase))
            })
            .map(described)
            .collect();
        assert_eq!(wrong, Vec::<String>::new());
    }

    #[test]
    fn r751_no_printed_face_names_a_target_it_picks() {
        // Core was swept as Classic and Classic+ were: "Deal 3 damage.", "Destroy a Unit.", "Steal an enemy
        // permanent." "Heal a target N" stays, and so does "target" the verb (R394), which no pattern reads.
        let wrong: Vec<String> = swept()
            .iter()
            .filter(|face| {
                [
                    "to a target",
                    "to any target",
                    "target enemy",
                    "target Unit",
                    "target permanent",
                    "target backrow",
                    "target card",
                ]
                .iter()
                .any(|phrase| has_words(&face.text, phrase, true))
                    || has_text(&face.text, "targets are highlighted")
            })
            .map(described)
            .collect();
        assert_eq!(wrong, Vec::<String>::new());
    }
}

mod r1302_a_face_printed_in_chinese {
    use super::*;

    fn face(id: &str, text: &str, keywords: Vec<Keyword>) -> Face {
        Face { card: &CATALOG[id], face: FaceKind::Base, text: text.to_string(), keywords }
    }

    #[test]
    fn r1302_a_face_printed_in_chinese_is_read_by_chinese_punctuation() {
        // Meditative #32's Radiant face, the first printed in Chinese.
        let printed = "随机一项效果：准备好学中文；将你手牌中的每张牌变形为同一张随机的光辉中国牌，它们的法力值消耗为(0)；召唤{units}个随机的光辉中国单位。";
        assert_eq!(failures(&face("core-005", printed, vec![])), Vec::<String>::new());
        let lead = "嘲讽，护甲7\n亡语：抽一张牌。";
        let keywords = vec![Keyword::Taunt, Keyword::Armor { n: 7 }];
        assert_eq!(failures(&face("core-005", lead, keywords.clone())), Vec::<String>::new());
        assert_eq!(cjk_failures("战吼和回合开始时：召唤一个单位。", &[]), Vec::<String>::new());
        // R802's computed Echo X leads its list as an Echo count does (Meditative #5).
        assert_eq!(cjk_failures("回响X，吸血\n造成1点伤害。", &[Keyword::Lifesteal]), Vec::<String>::new());
        for wrong in [
            "抽两张牌.",
            "抽一张牌。战吼：抽一张牌。",
            "法力值消耗为（0）。",
            "抽一张牌",
            "抽一张牌，然后,弃一张牌。",
            "嘲讽，护甲7。\n亡语：抽一张牌。",
        ] {
            assert_ne!(failures(&face("core-005", wrong, keywords.clone())), Vec::<String>::new(), "{wrong}");
        }
        assert!(cjk_failures("亡语：抽一张牌。", &keywords).iter().any(|why| why.contains("嘲讽")));
        assert!(
            failures(&face("core-005", "Draw a card", vec![])).iter().any(|why| why.contains("full stop"))
        );
    }

    #[test]
    fn r988_an_english_face_that_names_the_element_glyphs_is_read_as_english() {
        // Meditative #40 names the five glyphs but is punctuated in English (R366): both faces read as English.
        let faces: Vec<Face> =
            faces_of(&entries()).into_iter().filter(|face| face.card.id == "meditative-040").collect();
        assert_eq!(faces.len(), 2);
        for face in &faces {
            assert_eq!(failures(face), Vec::<String>::new(), "{}", face.text);
        }
        assert!(failures(&face("core-005", "抽一张牌,水。", vec![])).iter().any(|why| why.contains("ASCII")));
    }
}

mod the_hand_written_patterns_read_as_their_regular_expressions {
    use super::*;

    #[test]
    fn the_cost_patterns() {
        assert!(digits_dash_cost("a 2-cost card"));
        assert!(!digits_dash_cost("a x2-cost card"));
        assert!(!digits_dash_cost("a 2-costly card"));
        assert!(cost_then_digit("it costs 2 less"));
        assert!(cost_then_digit("costing 3"));
        assert!(cost_then_digit("Cost 4"));
        assert!(!cost_then_digit("costs (2)"));
        assert!(!cost_then_digit("recost 2"));
        assert!(has_word_start("a Cost (1) card", "Cost (", false));
        assert!(bracket_then_lowercase_cost("a (4)+ cost card"));
        assert!(bracket_then_lowercase_cost("a (1) cost card"));
        assert!(!bracket_then_lowercase_cost("a (1) Cost card"));
        assert!(!bracket_then_lowercase_cost("a ( ) cost card"));
        assert!(word_dash_cost("an odd-cost card"));
        assert!(!word_dash_cost("a 3odd-cost card"));
        assert!(paid_then_digit("(Paid 4: draw)"));
        assert!(!paid_then_digit("Paid (4): draw"));
        assert!(!paid_then_digit("Embiggened (+2): draw"));
    }

    #[test]
    fn the_return_patterns() {
        assert!(return_to_hand_in_a_sentence("Return it to its owner's hand."));
        assert!(!return_to_hand_in_a_sentence("Return it. Then to hand."));
        assert!(!return_to_hand_in_a_sentence("Returned to hand."));
        assert!(return_to_your_hand("Return this to your hand."));
        assert!(!return_to_your_hand("Returns this to your hand."));
        assert!(returns_then_to("Returns it\nto hand.", &["hand"]));
        assert!(!returns_then_to("Return it. To hand.", &["hand"]));
        assert!(returns_then_to("Return it to their owner's hand.", &["their owner's hand", "hand"]));
        assert!(says_bounce_or_bounced("Bounced units"));
        assert!(!says_bounce_or_bounced("Bouncer"));
    }

    #[test]
    fn the_line_patterns() {
        assert!(is_tribute_or_echo_count("Tribute 2"));
        assert!(is_tribute_or_echo_count("Tribute X"));
        assert!(!is_tribute_or_echo_count("Tribute Y"));
        assert!(is_tribute_or_echo_count("Echo X"));
        assert!(is_chinese_tribute_or_echo_count("献祭X"));
        assert!(!is_chinese_tribute_or_echo_count("献祭Y"));
        assert!(ends_with_a_full_stop("He said \"go.\""));
        assert!(ends_with_a_full_stop("He said \u{201c}go.\u{201d}"));
        assert!(!ends_with_a_full_stop("Draw 1"));
        assert!(your_turn_trigger("At the start and end of your turn, this attacks."));
        assert!(!your_turn_trigger("Start of turn: draw."));
    }
}

/// R1320: players read Nerf for Degrade and Buff for Upgrade (`degrade`, `upgrade`, `tune_once` and the events
/// keep their names, as R373 kept `library`). Every entry of every set is read, unshipped ones too.
mod r1320_players_read_nerf_and_buff_issue_543 {
    use super::*;

    fn says_degrade_or_upgrade(text: &str) -> bool {
        has_text(text, "degrad") || has_text(text, "upgrad")
    }

    const RENAMED: &[(&str, FaceKind, &[&str])] = &[
        ("classicplus-008", FaceKind::Base, &["Nerf"]),
        ("classicplus-008", FaceKind::Radiant, &["Nerf"]),
        ("classicplus-069", FaceKind::Base, &["Buff"]),
        ("classicplus-069", FaceKind::Radiant, &["Buff"]),
        ("classicplus-070", FaceKind::Base, &["Buff", "Nerf"]),
        ("classicplus-070", FaceKind::Radiant, &["Buff", "Nerf"]),
        ("classicplus-071", FaceKind::Base, &["Buff"]),
        ("classicplus-071", FaceKind::Radiant, &["Buff"]),
        ("classicplus-072", FaceKind::Base, &["Nerf"]),
        ("classicplus-072", FaceKind::Radiant, &["Nerf"]),
        ("classicplus-073", FaceKind::Base, &["Buff", "Nerf"]),
        ("classicplus-073", FaceKind::Radiant, &["Buff", "Nerf"]),
        ("classicplus-t-ai-10", FaceKind::Base, &["Buff"]),
        ("classicplus-t-ai-10", FaceKind::Radiant, &["Buff"]),
    ];

    /// Core #98's Steady Shot raises its own damage (R754), which is no Buff: its Radiant face says so
    /// in words that are no keyword's (R1320).
    #[test]
    fn r1320_steady_shot_says_its_raise_in_plain_words() {
        let card = CATALOG.get("core-098").expect("the catalog has Heroic Power");
        let text = fill_params(card, FaceKind::Radiant, None);
        assert!(text.contains("This permanently deals 2 more damage."), "{text}");
        assert!(!has_words(&text, "Buff", false), "{text}");
    }

    #[test]
    fn r1320_no_face_and_no_name_of_any_entry_says_degrade_or_upgrade() {
        let wrong: Vec<String> = faces_of(&entries())
            .iter()
            .filter(|face| says_degrade_or_upgrade(&face.text))
            .map(described)
            .collect();
        assert_eq!(wrong, Vec::<String>::new());
        let named: Vec<String> = entries()
            .iter()
            .filter(|card| says_degrade_or_upgrade(&card.name))
            .map(|card| format!("{} {}", card.id, card.name))
            .collect();
        assert_eq!(named, Vec::<String>::new());
    }

    #[test]
    fn r1320_the_renamed_faces_print_nerf_and_buff_as_whole_words() {
        for (id, face, words) in RENAMED {
            let card = CATALOG.get(*id).unwrap_or_else(|| panic!("the catalog has no {id}"));
            let text = fill_params(card, *face, None);
            for word in *words {
                assert!(has_words(&text, word, false), "{id} {face}: {word} in {text}");
            }
        }
    }

    #[test]
    fn r1320_the_guard_flags_the_old_words_in_any_form_and_passes_the_new_ones() {
        assert!(says_degrade_or_upgrade("Degrade a permanent 5 times."));
        assert!(says_degrade_or_upgrade("Cry: Upgrade this X times."));
        assert!(says_degrade_or_upgrade("It was upgraded."));
        assert!(!says_degrade_or_upgrade("Nerf a permanent 5 times."));
        assert!(!says_degrade_or_upgrade("Cry: Buff this X times."));
        assert!(!says_degrade_or_upgrade("go up a grade and trigger every step"));
    }
}

/// R3941000: the printed-text conventions of §5.4 a sweep can hold every English face to, beyond R366's
/// shape: terms print as their label (R910000 bolds only the label's spelling), lines open with a capital,
/// lasting turn effects and set costs ("It costs (0)."; a Call to Chaos list's clauses are its rolls' labels,
/// R436), hand and deck triggers (§6.2), "+N Attack", and three retired wordings (`RETIRED`).
mod r3941000_printed_text_conventions_issue_3941 {
    use super::*;

    /// The §6.2 timing words, beyond the keyword kinds' labels.
    const TERMS: &[&str] = &["End of turn", "Start of turn", "When this awakens", "Cast on draw"];

    const RETIRED: &[(&str, &str)] = &[
        ("its owner's turn", "\"For the rest of the game.\" and a \"Start of turn:\" line, or \"your turn\""),
        ("When awoken", "When this awakens"),
        ("One of the following random effects", "One random effect"),
    ];

    /// A cost spliced onto the card it is set on; a Call to Chaos list keeps each clause as printed (R436).
    const SPLICED_COSTS: &[&str] = &["to your hand, it cost", "to your hand, they cost"];

    const HAND_AND_DECK_OPENINGS: &[&str] = &["While in your ", "In your hand", "In your deck"];

    fn terms() -> Vec<&'static str> {
        jackioh_engine::KEYWORD_KINDS.iter().map(|kind| kind.as_str()).chain(TERMS.iter().copied()).collect()
    }

    fn miscased(text: &str, term: &str) -> Vec<String> {
        let hay = text.to_ascii_lowercase();
        let needle = term.to_ascii_lowercase();
        let bytes = hay.as_bytes();
        every_start(&hay, &needle)
            .into_iter()
            .filter(|at| boundary(bytes, *at) && boundary(bytes, at + needle.len()))
            .map(|at| &text[at..at + term.len()])
            .filter(|found| found[1..] != term[1..])
            .map(str::to_string)
            .collect()
    }

    fn lowercase_stat(text: &str) -> bool {
        let bytes = text.as_bytes();
        every_start(text, "+").into_iter().any(|at| {
            let digits = bytes[at + 1..].iter().take_while(|b| b.is_ascii_digit()).count();
            let rest = &text[at + 1 + digits..];
            digits > 0 && (rest.starts_with(" attack") || rest.starts_with(" health"))
        })
    }

    pub(super) fn conventions_failures(text: &str) -> Vec<String> {
        if text.chars().any(is_cjk_punctuation) {
            return Vec::new();
        }
        let mut out: Vec<String> = Vec::new();
        for line in text.split('\n') {
            if line.bytes().next().is_some_and(|b| b.is_ascii_lowercase()) {
                out.push(format!("opens the line \"{line}\" without a capital"));
            }
            if line.contains(':') && HAND_AND_DECK_OPENINGS.iter().any(|opening| line.starts_with(*opening)) {
                out.push(format!(
                    "opens a hand or deck trigger as \"{line}\", not \"While this is in your …\""
                ));
            }
            if line.starts_with("Evolve: When") {
                out.push("writes \"Evolve: When …\", not \"Evolves when …\"".to_string());
            }
            if !line.contains(';') && SPLICED_COSTS.iter().any(|spliced| has_text(line, spliced)) {
                out.push(format!(
                    "splices a cost on in \"{line}\", not a sentence of its own (\"It costs (N).\")"
                ));
            }
        }
        for term in terms() {
            for found in miscased(text, term) {
                out.push(format!("prints \"{found}\", not the term \"{term}\""));
            }
        }
        for (retired, instead) in RETIRED {
            if has_text(text, retired) {
                out.push(format!("says \"{retired}\", not {instead}"));
            }
        }
        if lowercase_stat(text) {
            out.push(
                "writes a stat gained as \"+N attack\" or \"+N health\", not \"+N Attack\" or \"+N Health\""
                    .to_string(),
            );
        }
        out
    }

    #[test]
    fn r3941000_every_english_face_prints_its_terms_as_their_labels_and_one_wording_per_clause() {
        let wrong: Vec<String> = faces_of(&entries())
            .iter()
            .flat_map(|face| {
                conventions_failures(&face.text)
                    .into_iter()
                    .map(|why| format!("{} {} {why}: {}", face.card.id, face.face, face.text))
                    .collect::<Vec<_>>()
            })
            .collect();
        assert_eq!(wrong, Vec::<String>::new());
    }

    #[test]
    fn r3941000_the_checks_catch_each_retired_wording_and_pass_its_replacement() {
        let caught = [
            "end of its owner's turn: add a Phase Fabric to your hand, it costs (0).",
            "Third Shawarma eaten gain Can't defend and Brittle 2.",
            "Give a Unit Immutable, Immune to spells and Evasive.",
            "When awoken: Gain infinite mana.",
            "One of the following random effects: add a card to your hand, they cost (0).",
            "Evolve: When your opponent plays a Unit.",
            "In your hand or deck: After another Spell of yours resolves, cast this.",
            "Give a Unit +2 health and Divine Shield.",
            "Give a Unit Divine shield.",
        ];
        for text in caught {
            assert!(!conventions_failures(text).is_empty(), "{text}");
        }
        let passed = [
            "End of turn: Add a Phase Fabric to your hand. It costs (0).",
            "Third Shawarma: It gains Can't Defend and Brittle 2.",
            "Give a Unit Immutable, Immune to Spells and Evasive.",
            "When this awakens: Gain infinite mana.",
            "One random effect: Add 2 random cards to your hand, which cost (0); draw a card.",
            "Evolves when your opponent plays a Unit.",
            "While this is in your hand or deck: After another Spell of yours resolves, cast this.",
            "Give a Unit +2 Health and Divine Shield.",
            "Your Units can't attack this turn.",
            "Divine Shield, Taunt",
            "One random effect: Add 3 random cards to your hand, they cost (0), replenish 2 mana; draw a card.",
        ];
        for text in passed {
            assert_eq!(conventions_failures(text), Vec::<String>::new(), "{text}");
        }
    }
}

/// R5038000: a face whose script answers from where the card waits prints that trigger as §6.2 writes it,
/// "While this is in your <zone>: …", naming exactly the zones the script answers from; R3941000's sweep
/// knows only the retired openings (S+ #89 Animosity and Core #89 Corpse Eater failed this). Float, a discard
/// and a Spell's turn hook name their moment without the zone.
mod r5038000_a_trigger_from_where_the_card_waits_reads_while_this_is_in_your {
    use super::*;
    use jackioh_engine::CardType;
    use jackioh_engine::script::{ReplacementWhere, Script};

    const OPENING: &str = "While this is in your ";
    const FLOAT_TERM: &str = "Float reduces ";
    /// R7760020, R7778002: a Disenchant's own trigger names its moment as a discard's does.
    const DISCARDS: &[&str] = &["discard this", "this is discarded", "When Disenchanted"];
    const TURN_HOOKS: &[&str] = &["End of turn:", "Start of turn:"];

    /// The zones `script` answers from, in the order a face names them.
    fn zones_answered(script: &Script) -> Vec<&'static str> {
        let mut zones = Vec::new();
        let from_hand =
            script.replacements.iter().any(|replacement| replacement.where_ == Some(ReplacementWhere::Hand));
        let cast_from_hand = script.flags().deck_cast_from_hand == Some(true);
        if !script.hand_triggers.is_empty() || from_hand || cast_from_hand {
            zones.push("hand");
        }
        if !script.deck_triggers.is_empty() || script.cast_from_deck_when.is_some() {
            zones.push("deck");
        }
        if !script.graveyard_triggers.is_empty() {
            zones.push("graveyard");
        }
        zones
    }

    fn zones_printed(text: &str) -> Vec<String> {
        text.split('\n')
            .filter_map(|line| line.strip_prefix(OPENING)?.split_once(':'))
            .map(|(zone, _)| zone.to_string())
            .collect()
    }

    /// Whether `text`, on a card of type `card_type`, names the moment of a trigger answered from `zones`
    /// another way §6.2 prints: the Float term, a discard, or a Spell's turn hook.
    fn named_another_way(text: &str, card_type: CardType, zones: &[&str]) -> bool {
        let lines = || text.split('\n');
        match zones {
            ["hand"] => {
                lines().any(|line| line.starts_with(FLOAT_TERM))
                    || (card_type == CardType::Spell
                        && lines().any(|line| TURN_HOOKS.iter().any(|hook| line.starts_with(hook))))
            }
            ["graveyard"] => DISCARDS.iter().any(|discard| text.contains(discard)),
            _ => false,
        }
    }

    #[test]
    fn r5038000_the_other_printings_are_only_the_float_term_a_discard_and_a_spell_s_turn_hook() {
        assert!(named_another_way("Float reduces cost.\nSteal an enemy card.", CardType::Unit, &["hand"]));
        assert!(named_another_way(
            "Deal 4 damage.\nEnd of turn: Become a random other Book.",
            CardType::Spell,
            &["hand"]
        ));
        assert!(named_another_way(
            "When you discard this, take all three penalties.",
            CardType::Spell,
            &["graveyard"]
        ));
        assert!(named_another_way(
            "Disenchant\nWhen Disenchanted, your opponent discards 2 random cards.",
            CardType::Unit,
            &["graveyard"]
        ));
        // A Unit waits on the field too, so its "End of turn:" is a field hook, never its hand's.
        assert!(!named_another_way("End of turn: Return this to hand.", CardType::Unit, &["hand"]));
        assert!(!named_another_way(
            "When your exile has 5 cards, cast this, wherever in your deck it is.",
            CardType::Spell,
            &["deck"]
        ));
        assert!(!named_another_way(
            "While this is in your hand, it gains the attack and health of each Unit that dies.",
            CardType::Unit,
            &["hand"]
        ));
        assert_eq!(
            zones_printed(
                "While this is in your hand, it gains the attack and health of each Unit that dies."
            ),
            Vec::<String>::new(),
            "an aura's comma is no trigger's colon"
        );
    }

    #[test]
    fn r5038000_every_face_prints_its_waiting_trigger_as_while_this_is_in_your_zone() {
        jackioh_cards::register_all();
        let scripts = jackioh_engine::registered_scripts();
        let mut wrong: Vec<String> = Vec::new();
        let mut checked = 0;
        for face in faces_of(&entries()) {
            let Some(card_scripts) = scripts.get(&face.card.id) else {
                continue;
            };
            let script = match face.face {
                FaceKind::Base => &card_scripts.base,
                FaceKind::Radiant => &card_scripts.radiant,
            };
            let answered = zones_answered(script);
            if answered.is_empty() {
                continue;
            }
            checked += 1;
            let printed = zones_printed(&face.text);
            if printed.is_empty() && named_another_way(&face.text, face.card.type_, &answered) {
                continue;
            }
            if printed != [answered.join(" or ")] {
                wrong.push(format!(
                    "{} {} answers from {answered:?} but prints {printed:?}: {}",
                    face.card.id, face.face, face.text
                ));
            }
        }
        assert_eq!(wrong, Vec::<String>::new());
        assert!(checked > 0, "PREMISE: some face answers from where it waits");
    }
}

/// R8716000: one wording for each clause of §5.4's table, and the attack and rider wordings that name a rule
/// checked against the script that runs it (R2396000, R4783001, R5239007).
mod r8716000_one_wording_for_each_clause {
    use super::*;
    use jackioh_engine::Tag;
    use jackioh_engine::script::Script;

    /// A retired wording, any case, and what §5.4 prints instead.
    const RETIRED: &[(&str, &str)] = &[
        ("damage with pierce", "\"Deal N Pierce damage\""),
        ("damage, with pierce", "\"Deal N Pierce damage\""),
        ("damage, with lifesteal", "\"Deal N damage with Lifesteal\""),
        ("affected by spell damage", "\"Improved by Spell Damage.\""),
        ("this's ", "\"its\""),
        ("this one's ", "\"its\""),
        ("draw a card.", "\"Draw 1.\""),
        ("winrate", "\"win rate\""),
        ("spell that deals damage", "\"damaging Spell\""),
        ("most expensive", "\"highest Cost\""),
        ("dearest", "\"highest Cost\""),
        ("pricier", "\"higher Cost\""),
        ("cheapest", "\"lowest Cost\""),
        ("reduce the cost", "\"costs (N) less\""),
        ("damage to each enemy", "\"all enemies\" or \"all enemy Units\""),
        ("damage to every", "\"all enemies\" or \"all enemy Units\""),
        ("every enemy unit", "\"all enemy Units\""),
        ("is equipped into this", "\"Equip it into this.\""),
        ("; equip", "\"Equip it into this.\""),
        ("each is temporary", "\"Give them Temporary N.\""),
        ("they're temporary", "\"Give them Temporary N.\""),
        ("it has brittle", "\"Give it Brittle N.\""),
        ("each has brittle", "\"Give them Brittle N.\""),
        ("unit of yours", "\"friendly Unit\""),
        ("units of yours", "\"your Units\""),
        ("one of your units", "\"a friendly Unit\""),
        ("damage dealt also", "\"Damage Burns.\""),
        ("damage also burns", "\"Damage Burns.\""),
        ("damage also applies", "\"Damage applies Toxic.\""),
        ("split randomly", "\"randomly split among\""),
        (", two times", "\", twice\""),
        // R9511000: these reach Units alone.
        ("freeze a permanent", "\"Freeze a Unit\""),
        ("freeze every enemy permanent", "\"Freeze all enemy Units\""),
        ("freeze all your permanents", "\"Freeze your Units\""),
        ("frozen permanent", "\"Frozen Unit\""),
        ("freeze a random permanent", "\"Freeze a random Unit\""),
        ("freeze a random enemy permanent", "\"Freeze a random enemy Unit\""),
        ("make a permanent dormant", "\"Make a Unit Dormant\""),
        ("permanents adjacent to it dormant", "\"Units adjacent to it Dormant\""),
    ];

    /// Retired wordings read with their case, where the lower-case word is the one kept.
    const RETIRED_CASED: &[(&str, &str)] = &[
        ("Immune to damage", "\"immune to damage\", which is no keyword"),
        ("a random Embiggen", "\"embiggen card\""),
        ("random Luck-based", "\"luck-based\""),
        ("restore ", "\"Heal\""),
        (" health", "\"Health\""),
        ("highest cost", "\"highest Cost\""),
        ("lowest cost", "\"lowest Cost\""),
    ];

    /// `(card, retired wording, why it stays)`.
    const EXEMPT: &[(&str, &str, &str)] = &[
        ("core-098", "reduce the cost", "each line is its power's label, word for word (R752)"),
        ("classic-029", " health", "\"Set health\" is the glossary's term (§6.3)"),
        ("classic-054", "one of your units", "its Unit may be in the graveyard, where none is friendly"),
        ("stinkyscape-053", "damage to each enemy", "each Unit takes its own random roll"),
        ("stinkyscape-057", "damage to each enemy", "each Unit takes its own random roll"),
        ("stinkyscape-061", "damage to each enemy", "each Unit takes its own random roll"),
        ("stinkyscape-115", "every enemy unit", "a condition read on each Unit alone"),
    ];

    /// "Draw 2 cards.": a drawing effect prints its number alone.
    fn draws_n_cards(text: &str) -> bool {
        let text = text.to_ascii_lowercase();
        every_start(&text, "draw ").into_iter().any(|at| {
            let rest = &text[at + "draw ".len()..];
            let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
            let rest = &rest[digits..];
            digits > 0 && (rest.starts_with(" card.") || rest.starts_with(" cards."))
        })
    }

    /// "Each costs (0).": a cost set on every card of a group is "They cost (0)."; "Each costs (1) less." is a
    /// change to each card's own Cost.
    fn each_costs_n(text: &str) -> bool {
        every_start(text, "Each costs (").into_iter().any(|at| {
            let rest = &text[at..];
            rest.find(')').is_some_and(|close| rest[close + 1..].starts_with('.'))
        })
    }

    fn retired(id: &str, text: &str) -> Vec<String> {
        let folded = text.to_ascii_lowercase();
        let mut out: Vec<String> = RETIRED
            .iter()
            .filter(|(old, _)| folded.contains(old))
            .chain(RETIRED_CASED.iter().filter(|(old, _)| text.contains(old)))
            .filter(|(old, _)| !EXEMPT.iter().any(|(card, wording, _)| *card == id && wording == old))
            .map(|(old, new)| format!("says \"{old}\", not {new}"))
            .collect();
        if draws_n_cards(text) {
            out.push("says \"Draw N cards.\", not \"Draw N.\"".to_string());
        }
        if each_costs_n(text) {
            out.push("says \"Each costs (N).\", not \"They cost (N).\"".to_string());
        }
        out
    }

    /// A Call to Chaos list keeps each clause as its edition prints it (R436).
    fn read_faces() -> Vec<Face> {
        let cards: Vec<&'static CardDef> =
            entries().into_iter().filter(|card| !card.tags.contains(&Tag::CallToChaos)).collect();
        faces_of(&cards)
    }

    #[test]
    fn r8716000_no_face_prints_a_retired_wording() {
        let wrong: Vec<String> = read_faces()
            .iter()
            .flat_map(|face| {
                retired(&face.card.id, &face.text)
                    .into_iter()
                    .map(|why| format!("{} {} {why}: {}", face.card.id, face.face, face.text))
                    .collect::<Vec<_>>()
            })
            .collect();
        assert_eq!(wrong, Vec::<String>::new());
        for (id, wording, why) in EXEMPT {
            assert!(
                read_faces()
                    .iter()
                    .any(|face| face.card.id == *id && face.text.to_ascii_lowercase().contains(wording)),
                "{id} is exempt ({why}) but no longer prints \"{wording}\""
            );
        }
    }

    #[test]
    fn r8716000_the_sweep_catches_each_retired_wording() {
        for (old, _) in RETIRED.iter().chain(RETIRED_CASED) {
            assert_eq!(retired("", &format!("Cry: X {old} Y.")).len(), 1, "{old}");
        }
        for text in [
            "Draw 1 card.",
            "Cry: Draw 2 cards.",
            "Add 2 random Spells to your hand. Each costs (0).",
            "Deal 3 damage, with Pierce.",
            "Destroy every enemy Unit.",
        ] {
            assert_eq!(retired("", text).len(), 1, "{text}");
        }
        for text in [
            "Draw 2.",
            "Whenever your opponent draws a card, draw 1.",
            "Add 2 random Spells to your hand. They cost (0).",
            "Discover an Infinite Assault card twice. Each costs (1) less.",
            "Deal 3 Pierce damage.",
            "Deal 3 damage with Lifesteal to an enemy.",
            "Destroy all enemy Units.",
            "Summon an Instance for each enemy Unit.",
            "Give them Temporary 1.",
            "Set its Health to 1.",
        ] {
            assert_eq!(retired("", text), Vec::<String>::new(), "{text}");
        }
        // An exemption is one card's for one wording.
        assert_eq!(retired("classic-054", "Heal one of your Units."), Vec::<String>::new());
        assert_eq!(retired("classic-055", "Heal one of your Units.").len(), 1);
    }

    fn script_faces() -> Vec<(Face, Script)> {
        jackioh_cards::register_all();
        let scripts = jackioh_engine::registered_scripts();
        faces_of(&entries())
            .into_iter()
            .filter_map(|face| {
                let card = scripts.get(&face.card.id)?;
                let script = match face.face {
                    FaceKind::Base => card.base.clone(),
                    FaceKind::Radiant => card.radiant.clone(),
                };
                Some((face, script))
            })
            .collect()
    }

    /// R2396000's three timings: the wordings `script` runs, "When this attacks" before the damage,
    /// "Whenever" after it even for an attacker gone, "After" only for one still there.
    fn attack_timing_is_wrong(text: &str, script: &Script) -> Vec<&'static str> {
        let joins = script.flags().attack_joiners == Some(true);
        let mut out = Vec::new();
        if text.to_ascii_lowercase().contains("when this attacks") && script.when_attacks.is_none() && !joins
        {
            out.push("When this attacks");
        }
        let after = script.after_attack.is_some();
        if text.contains("Whenever this attacks") && !(after && script.after_attack_even_if_gone) {
            out.push("Whenever this attacks");
        }
        if text.contains("After this attacks") && (!after || script.after_attack_even_if_gone) {
            out.push("After this attacks");
        }
        out
    }

    #[test]
    fn r8716000_when_whenever_and_after_match_the_script() {
        let mut wrong = Vec::new();
        let mut checked = [0; 3];
        for (face, script) in script_faces() {
            for (n, wording) in
                ["hen this attacks", "Whenever this attacks", "After this attacks"].iter().enumerate()
            {
                checked[n] += usize::from(face.text.contains(wording));
            }
            for wording in attack_timing_is_wrong(&face.text, &script) {
                wrong.push(format!("{} {} says \"{wording}\": {}", face.card.id, face.face, face.text));
            }
        }
        assert_eq!(wrong, Vec::<String>::new());
        assert!(checked.iter().all(|n| *n > 0), "PREMISE: every wording is printed: {checked:?}");
        // A planted mismatch fails: a face with no attack hook at all.
        for text in
            ["When this attacks, draw 1.", "Whenever this attacks, draw 1.", "After this attacks, draw 1."]
        {
            assert_eq!(attack_timing_is_wrong(text, &Script::default()).len(), 1, "{text}");
        }
    }

    /// The two rider lines a face may print, each with whether `script` runs that rider, as large as the
    /// damage (R4783001, R5239007, R9131007).
    fn riders(script: &Script) -> [(&'static str, bool); 2] {
        let flags = script.flags();
        [
            ("Damage Burns.", flags.damage_also_burns == Some(true)),
            ("Damage applies Toxic.", flags.damage_also_toxic == Some(true)),
        ]
    }

    #[test]
    fn r8716000_r9131007_a_rider_prints_the_one_line_of_the_rider_its_script_runs() {
        let mut wrong = Vec::new();
        let mut seen = [0; 2];
        for (face, script) in script_faces() {
            let flags = script.flags();
            if flags.burns_on_damage.is_some() || flags.toxic_on_damage.is_some() {
                wrong.push(format!("{} {}: no wording stands for a fixed rider", face.card.id, face.face));
            }
            for (n, (rider, runs)) in riders(&script).into_iter().enumerate() {
                seen[n] += usize::from(runs);
                if face.text.contains(rider) != runs {
                    let id = &face.card.id;
                    wrong.push(format!(
                        "{id} {}: its script runs \"{rider}\" ({runs}): {}",
                        face.face, face.text
                    ));
                }
            }
        }
        assert_eq!(wrong, Vec::<String>::new());
        assert!(seen.iter().all(|n| *n > 0), "PREMISE: a card runs each rider: {seen:?}");
    }

    /// The cards whose Freeze or Dormant reaches Units alone (R9511000).
    const UNITS_ALONE: [&str; 7] = [
        "felinorsvshumans-010",
        "stinkyscapeplus-051",
        "vainglorious-012",
        "vainglorious-215-3",
        "vainglorious-215-4",
        "vainglorious-215-5",
        "vainglorious-215-6",
    ];

    const COLDSNAP: &str = "vainglorious-215-4";

    /// S++ #9: its Dormant reaches face-up backrow cards too (R5681000).
    const CIRCLE_BACK: &str = "stinkyscapeplusplus-009";

    /// The languages in which a sentence about a Freeze or a Dormant names a permanent. Chinese 永久 alone is
    /// "forever"; the permanent is 永久物 or 永久牌.
    fn freezes_or_sleeps_a_permanent(english: &str, chinese: &str) -> Vec<&'static str> {
        let mut out = Vec::new();
        if english.to_ascii_lowercase().split(['.', '\n']).any(|sentence| {
            ["freeze", "frozen", "dormant"].iter().any(|word| sentence.contains(word))
                && sentence.contains("permanent")
        }) {
            out.push("English");
        }
        if chinese.split(['。', '\n']).any(|sentence| {
            ["冻结", "休眠"].iter().any(|word| sentence.contains(word))
                && ["永久物", "永久牌"].iter().any(|word| sentence.contains(word))
        }) {
            out.push("Chinese");
        }
        out
    }

    fn faces_and_chinese(ids: &[&str]) -> Vec<(Face, String)> {
        let table: Value = serde_json::from_str(chinese_json()).expect("crates/cards/chinese.json is JSON");
        let cards: Vec<&'static CardDef> =
            entries().into_iter().filter(|card| ids.contains(&card.id.as_str())).collect();
        assert_eq!(cards.len(), ids.len(), "PREMISE: every card is in the catalog");
        faces_of(&cards)
            .into_iter()
            .map(|face| {
                let chinese = table[face.card.id.as_str()][face.face.as_str()].as_str();
                let chinese = chinese.expect("a Chinese face").to_string();
                (face, chinese)
            })
            .collect()
    }

    #[test]
    fn r9511000_a_freeze_or_dormant_that_reaches_only_units_says_unit() {
        for (face, chinese) in faces_and_chinese(&UNITS_ALONE) {
            let id = face.card.id.as_str();
            assert_eq!(
                freezes_or_sleeps_a_permanent(&face.text, &chinese),
                Vec::<&str>::new(),
                "{id} {}\n{}\n{chinese}",
                face.face,
                face.text
            );
            // Coldsnap's Brittle reaches the backrow (R385).
            if id == COLDSNAP {
                assert!(face.text.contains("Give your permanents Brittle"), "{}", face.text);
                assert!(chinese.contains("使你的所有永久物获得易碎"), "{chinese}");
            }
        }
        for (face, chinese) in faces_and_chinese(&[CIRCLE_BACK]) {
            assert!(face.text.contains("permanents Dormant"), "{}", face.text);
            assert!(chinese.contains("永久物休眠"), "{chinese}");
        }

        // The words two of the seven printed before fail in both languages, and "forever" is no permanent.
        assert_eq!(
            freezes_or_sleeps_a_permanent("Freeze a permanent forever.", "永久冻结一个永久牌。"),
            vec!["English", "Chinese"]
        );
        assert_eq!(
            freezes_or_sleeps_a_permanent(
                "Cry: Make a permanent Dormant for 2 turns.",
                "战吼：使一个永久物休眠2个回合。"
            ),
            vec!["English", "Chinese"]
        );
        assert_eq!(
            freezes_or_sleeps_a_permanent("Freeze a Unit forever.", "永久冻结一个单位。"),
            Vec::<&str>::new()
        );
    }

    #[test]
    fn r9511000_the_sweep_catches_each_old_face() {
        // Each old face, with how many retired wordings it holds.
        for (old, wordings) in [
            ("Cry: Make a permanent Dormant for 2 turns.", 1),
            ("Cry: Make a permanent and the permanents adjacent to it Dormant for 2 turns.", 1),
            (
                "Make a permanent Dormant for 2 turns. When it awakens, Buff it 2 times if it's yours, or Nerf it 2 times if it's an enemy's.",
                1,
            ),
            (
                "Aura: Your hero and Units have +2 Armor.\nActivate 2: Freeze a permanent. Has an extra turn cooldown.",
                1,
            ),
            (
                "Freeze your hero: you can take no action until the end of your next turn. Freeze every enemy permanent.",
                1,
            ),
            ("Freeze all your permanents and give them Brittle 2.", 1),
            ("End of turn: This costs (1) less.\nFreeze a permanent forever.", 1),
            (
                "Can't be Frozen.\nHas Armor +2 for each Frozen permanent.\nEnd of turn: Freeze a random permanent.",
                2,
            ),
            (
                "Can't be Frozen.\nHas Armor +4 for each Frozen permanent.\nEnd of turn: Freeze a random enemy permanent.",
                2,
            ),
        ] {
            assert_eq!(retired("", old).len(), wordings, "{old}");
        }
        let kept: Vec<&str> = UNITS_ALONE.iter().copied().chain([CIRCLE_BACK]).collect();
        for (face, _) in faces_and_chinese(&kept) {
            let id = face.card.id.as_str();
            assert_eq!(retired(id, &face.text), Vec::<String>::new(), "{id} {}", face.face);
        }
    }
}

/// R8716001: the pools read printed words (R1444, R5694001, R7768000), so a rewording could move a card out
/// of one and change play. Each list is what the match held when issue #8716's pass began; a new card may join.
mod r8716001_a_rewording_moves_no_card_out_of_a_text_pool {
    use super::*;
    use jackioh_cards::query::SPELL_DAMAGE_WORDS;
    use jackioh_engine::catalog::{
        CALL_TO_CHAOS_WORDS, CAST_WORD, CHOOSE_ONE_WORDS, COIN_FLIP_WORDS, DIE_ROLL_WORDS,
    };

    const COIN_FLIP: &[&str] = &[
        "core-004",
        "classic-065",
        "classicplus-016",
        "classicplus-019-3",
        "meditative-054",
        "stinkyscapeplus-020",
        "vainglorious-004-3",
    ];

    const CHOOSE_ONE: &[&str] = &[
        "core-017",
        "core-024",
        "core-030",
        "core-048",
        "core-065",
        "core-087",
        "core-088",
        "classic-020",
        "classic-070",
        "classic-081",
        "classicplus-034",
        "classicplus-040",
        "meditative-020",
        "meditative-054",
        "meditativeplus-004",
        "meditativeplus-024",
        "stinkyscape-006",
        "stinkyscape-026",
        "stinkyscape-079",
        "stinkyscape-112-1",
        // Not "stinkyscape-116": Megabase's Activate has no choice since issue #9131 (R9131015).
        "stinkyscape-157",
        "stinkyscapeplus-007",
        "stinkyscapeplus-132",
        "felinorsvshumans-041",
        "felinorsvshumans-046",
        "felinorsvshumans-060",
        "stinkyscapeplusplus-019",
        "vainglorious-022",
        "vainglorious-023",
        "vainglorious-080-3",
        "vainglorious-080-4",
        "vainglorious-080-5",
        "vainglorious-190",
    ];

    const DIE_ROLL: &[&str] = &["stinkyscape-154", "stinkyscapeplusplus-038"];

    const CHAOS_CAST: &[&str] = &[
        "core-095",
        "classicplus-073",
        "meditative-095",
        "stinkyscape-004-6",
        "stinkyscape-150",
        "stinkyscape-151",
        "traininggrounds-039",
        "stinkyscapeplus-142",
        "stinkyscapeplus-154",
        "felinorsvshumans-100",
        "felinorsvshumans-115",
        "vainglorious-192",
        "vainglorious-193",
    ];

    const SPELL_DAMAGE: &[&str] = &[
        "classic-023",
        "classicplus-038",
        "classicplus-038-1",
        "meditativeplus-008",
        "meditativeplus-009",
        "meditativeplus-011",
        "stinkyscape-136",
        "felinorsvshumans-096",
        "vainglorious-053",
        "vainglorious-054",
        "vainglorious-054-1",
        "vainglorious-055",
        "vainglorious-057",
        "vainglorious-058",
        "vainglorious-059",
        "vainglorious-060",
        "vainglorious-062",
        "vainglorious-065",
        "vainglorious-073",
        "vainglorious-093",
        "vainglorious-103",
        "vainglorious-104",
        "vainglorious-117",
        "vainglorious-118",
        "vainglorious-201",
    ];

    fn left(held: &[&str], matches: impl Fn(&str) -> bool) -> Vec<String> {
        held.iter()
            .filter(|id| {
                let card = CATALOG.get(**id).unwrap_or_else(|| panic!("no card {id}"));
                ![&card.base, &card.radiant].iter().any(|face| matches(&face.text.to_lowercase()))
            })
            .map(|id| (*id).to_string())
            .collect()
    }

    fn casts_chaos(text: &str) -> bool {
        text.split('.').any(|sentence| sentence.contains(CAST_WORD) && sentence.contains(CALL_TO_CHAOS_WORDS))
    }

    #[test]
    fn r8716001_no_card_leaves_a_text_pool() {
        let none = Vec::<String>::new();
        assert_eq!(left(COIN_FLIP, |text| text.contains(COIN_FLIP_WORDS)), none, "{COIN_FLIP_WORDS}");
        assert_eq!(left(CHOOSE_ONE, |text| text.contains(CHOOSE_ONE_WORDS)), none, "{CHOOSE_ONE_WORDS}");
        assert_eq!(left(DIE_ROLL, |text| text.contains(DIE_ROLL_WORDS)), none, "{DIE_ROLL_WORDS}");
        assert_eq!(left(CHAOS_CAST, casts_chaos), none, "{CAST_WORD} … {CALL_TO_CHAOS_WORDS}");
        assert_eq!(
            left(SPELL_DAMAGE, |text| text.contains(SPELL_DAMAGE_WORDS)),
            none,
            "{SPELL_DAMAGE_WORDS}"
        );
        // A card that lost the words is named.
        assert_eq!(left(&["core-008"], |text| text.contains(COIN_FLIP_WORDS)), vec!["core-008"]);
    }
}

/// R9388000: a death trigger that skips Tokens prints "non-Token", and one that counts them does not. What a
/// script does is read by playing a card's death and a Token's, never from its words.
mod r9388000_a_death_trigger_that_skips_tokens_says_non_token {
    use super::*;
    use jackioh_engine::PlayerId::P1;
    use jackioh_engine::testkit::{GameEvent, pick};

    const EATER: &str = "core-089";
    const LEGACY_EATER: &str = "traininggrounds-056";
    const RECYCLER: &str = "traininggrounds-035";
    const VANILLA: &str = "core-008";
    const HIT_JOB: &str = "core-016";
    const FELINOR_TOKEN: &str = "core-t-felinor";
    const RUSH_TOKEN: &str = "core-t-rush";

    /// Whether the death of `dead` sets `card`'s trigger off: an Eater in hand grows, the Recycler summons.
    fn answers(card: &str, face: FaceKind, dead: &str) -> bool {
        let radiant = face == FaceKind::Radiant;
        let mut p1 = json!({ "hand": [VANILLA], "field": [{ "def": dead, "lane": 1 }] });
        if card == RECYCLER {
            p1["backrow"] = json!([{ "def": card, "radiant": radiant, "faceUp": true, "lane": 1 }]);
        } else {
            p1["hand"] = json!([{ "def": card, "radiant": radiant }]);
        }
        let mut g = super::super::scenario(json!({
            "seed": "r9388000",
            "active": "p2",
            "p1": p1,
            "p2": { "hand": [HIT_JOB, VANILLA], "mana": 10 },
        }));
        let unit = g.unit_at(P1, 1);
        let held = (card != RECYCLER).then(|| {
            let id = g.card(card).id.clone();
            let attack = g.stats(&id).attack;
            (id, attack)
        });

        g.play(HIT_JOB, json!({ "targets": pick::instance(&unit) }));

        assert!(
            g.events().iter().any(
                |event| matches!(event, GameEvent::Destroyed { instance_id, .. } if *instance_id == unit.id)
            ),
            "PREMISE: {dead} dies"
        );
        match held {
            Some((id, attack)) => g.stats(&id).attack > attack,
            None => g
                .events()
                .iter()
                .any(|event| matches!(event, GameEvent::Summoned { def_id, .. } if def_id == RUSH_TOKEN)),
        }
    }

    /// The languages whose face does not say what the script does.
    fn wording_failures(english: &str, chinese: &str, skips_tokens: bool) -> Vec<&'static str> {
        let mut out = Vec::new();
        if english.contains("non-Token Unit dies") != skips_tokens {
            out.push("English");
        }
        if chinese.contains("非衍生物单位死亡") != skips_tokens {
            out.push("Chinese");
        }
        out
    }

    #[test]
    fn r9388000_a_death_trigger_that_skips_tokens_says_non_token() {
        let table: Value = serde_json::from_str(chinese_json()).expect("crates/cards/chinese.json is JSON");
        let cards: Vec<&'static CardDef> = entries()
            .into_iter()
            .filter(|card| [EATER, LEGACY_EATER, RECYCLER].contains(&card.id.as_str()))
            .collect();
        let faces = faces_of(&cards);
        assert_eq!(faces.len(), 6, "PREMISE: three cards, two faces each");

        for face in faces {
            let id = face.card.id.as_str();
            assert!(answers(id, face.face, VANILLA), "PREMISE: {id} {} answers a card's death", face.face);
            let skips_tokens = !answers(id, face.face, FELINOR_TOKEN);
            let chinese = table[id][face.face.as_str()].as_str().expect("a Chinese face");
            assert_eq!(
                wording_failures(&face.text, chinese, skips_tokens),
                Vec::<&str>::new(),
                "{id} {} skips Tokens: {skips_tokens}\n{}\n{chinese}",
                face.face,
                face.text
            );
        }

        // The sentence both Eaters printed before issue #9388 fails in both languages.
        assert_eq!(
            wording_failures(
                "While this is in your hand: When a Unit dies, gain its Attack and Health.",
                "当这张牌在你的手牌中时：当一个单位死亡时，这张牌获得其攻击力和生命值。",
                true,
            ),
            vec!["English", "Chinese"]
        );
    }
}
