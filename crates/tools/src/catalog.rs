//! `cargo jackioh catalog check`, `cargo jackioh catalog loc <path>` and `cargo jackioh
//! catalog-version` (SURFACE §12).
//!
//! `catalog check` validates `crates/cards/catalog.json`'s shape and census against SPEC §5, §6.1, §7 and
//! §8 and patch v0.2.0's sets and fields (docs/classic-sets.md B2, B3.4, E36, E40), set by set (Core to
//! Stinkyscape+, R1857000, R2194000, R3535000): every card and token once, every enum value in the
//! engine's wire unions, stats only on Units and Animated backrow cards (B3.1, a whole line or none,
//! R2280000), each set's rarities as `jackioh_cards::census` carries them. It does NOT re-read the §8 cells
//! (`crates/cards/tests/cross/catalog.rs` does); the pending-fragment proof is `patches check`.
//!
//! `catalog loc <path>` prints a card script's lines of code (SURFACE §7.5): `loc` is frozen gameplay
//! data, so nothing recomputes it; a test holds each entry no snapshot carries as it stands to it (R8817001).
//!
//! `catalog-version` prints the newest entry of `crates/cards/patches/patches.json` (R388), read by the
//! list's order, never a comparison of strings (R105); it fails, printing nothing on stdout, with none.

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use anyhow::{anyhow, bail};
use indexmap::{IndexMap, IndexSet};
use jackioh_cards::census::{CENSUS, tag_count};
use jackioh_engine::wire::{
    CardType, Flavor, KEYWORD_KINDS, PrintedRarity, Rarity, SetName, Tag, param_placeholders, set_ships,
};

use crate::patches::js::{self, Json, Object};
use crate::patches::repo_root;

/* unions */

// The engine's `ALL` lists are the unions themselves, so they are exhaustive by construction.

fn card_types() -> Vec<&'static str> {
    CardType::ALL.iter().map(|each| each.as_str()).collect()
}

fn tags() -> Vec<&'static str> {
    Tag::ALL.iter().map(|each| each.as_str()).collect()
}

fn rarities() -> Vec<&'static str> {
    Rarity::ALL.iter().map(|each| each.as_str()).collect()
}

fn set_names() -> Vec<&'static str> {
    SetName::ALL.iter().map(|each| each.as_str()).collect()
}

/// `KEYWORD_KINDS`, as the literals a catalog writes.
fn keyword_kinds() -> Vec<&'static str> {
    KEYWORD_KINDS.iter().map(|each| each.as_str()).collect()
}

/// §6.1, R385, E6: the keywords that carry a number; every other kind is bare.
const NUMBERED_KEYWORDS: &[&str] = &[
    "Armor",
    "Lucky",
    "Brittle",
    "Spell Damage",
    "Burn",
    "Toxic",
    "Woozy",
    // R5236000, R5236020.
    "Durability",
    "Unlucky",
    // R5865000.
    "Crit",
];

/// R3566004: the keywords that may print a number but need none (Stinkyscape+ #6.2 Stinky Cheese's
/// "Temporary 2"; the engine's `Keyword::Temporary { n }`, R2179001, counts a bare one as 1).
const OPTIONALLY_NUMBERED_KEYWORDS: &[&str] = &["Temporary"];

/* expectations */

/// The id segment of each set the catalog holds (B2.2: `classicplus` holds no hyphen).
struct SetExpectation {
    set: &'static str,
    segment: &'static str,
    /// Non-token cards, indexed 1..cards but `unused`.
    cards: usize,
    /// R7758000: numbers the designer left unused, each no card.
    unused: &'static [usize],
    /// Non-token cards outside the set's numbers, indexed T-name (R1857001: Stinkyscape's Dormant Starship);
    /// each counts as a card beside `cards`.
    shared_cards: Vec<String>,
    /// Tokens a card defines, indexed N.k after card N.
    card_defined_tokens: Vec<String>,
    /// Tokens no one card defines, indexed T-name.
    shared_tokens: Vec<String>,
    rarities: &'static [(&'static str, usize)],
}

impl SetExpectation {
    /// R1420: whether the set ships. One that does not is checked for shape alone (each entry one of its
    /// listed indices, once; no rarity past its count) and counts toward no total or tag census.
    fn ships(&self) -> bool {
        SetName::ALL
            .iter()
            .find(|set| set.as_str() == self.set)
            .is_some_and(|set| set_ships(*set))
    }
}

fn texts(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_string()).collect()
}

/// The census's sets (`jackioh_cards::census`, where each set's counts are written once, #2581).
fn sets() -> Vec<SetExpectation> {
    CENSUS
        .iter()
        .map(|census| SetExpectation {
            set: census.set,
            segment: census.segment,
            cards: census.cards,
            unused: census.unused,
            shared_cards: texts(census.shared_cards),
            card_defined_tokens: texts(census.card_defined_tokens),
            shared_tokens: texts(census.shared_tokens),
            rarities: census.rarities,
        })
        .collect()
}

fn expected_indices(set: &SetExpectation) -> Vec<String> {
    let mut out: Vec<String> = (1..=set.cards)
        .filter(|n| !set.unused.contains(n))
        .map(|n| n.to_string())
        .collect();
    out.extend(set.shared_cards.iter().cloned());
    out.extend(set.card_defined_tokens.iter().cloned());
    out.extend(set.shared_tokens.iter().cloned());
    out
}

fn expected_tag_counts() -> Vec<(&'static str, usize)> {
    Tag::ALL
        .iter()
        .map(|tag| (tag.as_str(), tag_count(*tag)))
        .collect()
}

/// B2.5: a token's printed rarity is one a card could carry.
fn printed_rarities() -> Vec<&'static str> {
    PrintedRarity::ALL.iter().map(|each| each.as_str()).collect()
}

/// R9249053: what is wrong with `card`'s `lookOf`: only a Battlegrounds card has one, and it names a card
/// that wears its own look, of the same name, type, rarity and flavor.
fn look_problem(catalog: &Object, card: &Object) -> Option<String> {
    let look = card.get("lookOf")?;
    let of = |card: &Object, field: &str| card.get(field).and_then(Json::as_str).map(str::to_string);
    if of(card, "set").as_deref() != Some(SetName::Battlegrounds.as_str()) {
        return Some("`lookOf` is a Battlegrounds rewrite's alone (R9249053)".to_string());
    }
    let original = match look.as_str().and_then(|id| catalog.get(id)) {
        Some(Json::Object(original)) if original.get("lookOf").is_none() => original,
        _ => {
            return Some(format!(
                "`lookOf` must name a catalog card that wears its own look (got {})",
                describe(Some(look))
            ));
        }
    };
    let differs = ["name", "type", "rarity", "flavor"]
        .into_iter()
        .find(|field| of(original, field) != of(card, field))?;
    Some(format!(
        "`{differs}` must be the one of the card `lookOf` names (R9249053)"
    ))
}

/// R1437000: the names a flavor may take.
fn flavors() -> Vec<&'static str> {
    Flavor::ALL.iter().map(|each| each.as_str()).collect()
}

/// B3.1: a backrow card that becomes a Unit prints the Unit's attack and health.
const ANIMATED_KEYWORDS: &[&str] = &["Animated", "Animated on your turn"];

/* helpers */

fn fail(failures: &mut Vec<String>, at: &str, message: &str) {
    failures.push(format!("{at}: {message}"));
}

/// §5, B2.2: "43" → "core-043", "90.1" → "core-090-1", "T-rush" → "core-t-rush",
/// "T-AI-1" → "classicplus-t-ai-01" (a shared token's trailing number is two digits).
fn id_for_index(segment: &str, index: &str) -> String {
    if index.starts_with("T-") {
        let lower = index.to_lowercase();
        let name = match lower.rfind('-') {
            Some(cut) if js::is_digits(&lower[cut + 1..]) => {
                format!("{}-{:0>2}", &lower[..cut], &lower[cut + 1..])
            }
            _ => lower,
        };
        return format!("{segment}-{name}");
    }
    let mut parts = index.split('.');
    let main = parts.next().unwrap_or_default();
    let padded = format!("{main:0>3}");
    match parts.next() {
        None => format!("{segment}-{padded}"),
        Some(sub) => format!("{segment}-{padded}-{sub}"),
    }
}

fn is_plain_object(value: Option<&Json>) -> bool {
    matches!(value, Some(Json::Object(_)))
}

/// `JSON.stringify(value) ?? String(value)`: a missing value is `undefined`.
fn describe(value: Option<&Json>) -> String {
    match value {
        None => "undefined".to_string(),
        Some(value) => js::stringify(value),
    }
}

fn is_int(value: Option<&Json>) -> bool {
    value.is_some_and(Json::is_integer)
}

/// `/^[a-z][A-Za-z0-9]*$/`: a camelCase word.
fn is_camel_word(key: &str) -> bool {
    let mut bytes = key.bytes();
    bytes.next().is_some_and(|b| b.is_ascii_lowercase()) && bytes.all(|b| b.is_ascii_alphanumeric())
}

/// A text with every param placeholder removed (`PARAM_PLACEHOLDER`'s own pattern).
fn strip_placeholders(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for placeholder in js::placeholder_spans(text) {
        out.push_str(&text[at..placeholder.start]);
        at = placeholder.end;
    }
    out.push_str(&text[at..]);
    out
}

/// Whether a value repeats: scalars by value, objects and arrays by identity (never equal to another).
fn repeats_a_value(items: &[Json]) -> bool {
    let same = |a: &Json, b: &Json| match (a, b) {
        (Json::Null, Json::Null) => true,
        (Json::Bool(a), Json::Bool(b)) => a == b,
        (Json::Number(a), Json::Number(b)) => a == b || (a.is_nan() && b.is_nan()),
        (Json::String(a), Json::String(b)) => a == b,
        _ => false,
    };
    items
        .iter()
        .enumerate()
        .any(|(i, a)| items[i + 1..].iter().any(|b| same(a, b)))
}

/* faces */

fn validate_face(
    failures: &mut Vec<String>,
    at_card: &str,
    face_name: &str,
    face: Option<&Json>,
    card_type: Option<&Json>,
) {
    let at = format!("{at_card}.{face_name}");
    if !is_plain_object(face) {
        fail(
            failures,
            &at,
            &format!("face is not an object (got {})", describe(face)),
        );
        return;
    }
    let Some(Json::Object(face)) = face else {
        return;
    };

    // B2.7: a face may carry a type of its own, a CardType that differs from the card's.
    let face_type = face.get("type");
    if let Some(face_type) = face_type {
        match face_type.as_str() {
            Some(text) if card_types().contains(&text) => {
                if card_type.and_then(Json::as_str) == Some(text) {
                    fail(
                        failures,
                        &at,
                        &format!(
                            "`type` repeats the card's own type {}; leave it out",
                            describe(card_type)
                        ),
                    );
                }
            }
            _ => fail(
                failures,
                &at,
                &format!("`type` is not a CardType (got {})", describe(Some(face_type))),
            ),
        }
    }
    // `(faceType ?? cardType) === "Unit"`: a face's `null` type falls back like a missing one.
    let running_type = match face_type {
        None | Some(Json::Null) => card_type,
        some => some,
    };
    let running = running_type.and_then(Json::as_str);
    let is_unit = running == Some("Unit");
    let kinds_written: Vec<Option<&Json>> = match face.get("keywords") {
        Some(Json::Array(keywords)) => keywords
            .iter()
            .map(|keyword| keyword.as_object().and_then(|keyword| keyword.get("kind")))
            .collect(),
        _ => Vec::new(),
    };
    let animated = kinds_written.iter().any(|kind| {
        kind.and_then(Json::as_str)
            .is_some_and(|kind| ANIMATED_KEYWORDS.contains(&kind))
    });

    // R10014000: a Unit or a Field Spell prints Flexible, no other card, and it gives no face a stat line; only
    // Animated does.
    if !matches!(running, Some("Unit" | "Field Spell"))
        && kinds_written
            .iter()
            .any(|kind| kind.and_then(Json::as_str) == Some("Flexible"))
    {
        fail(
            failures,
            &at,
            "Flexible is a Unit's or a Field Spell's keyword; another face prints none (R10014000)",
        );
    }
    // R5936000: a GIGA takes both rows of its lanes as it enters (R3546000), so Flexible would do nothing.
    if kinds_written
        .iter()
        .any(|kind| kind.and_then(Json::as_str) == Some("GIGA"))
        && kinds_written
            .iter()
            .any(|kind| kind.and_then(Json::as_str) == Some("Flexible"))
    {
        fail(
            failures,
            &at,
            "a face that prints GIGA prints no Flexible, which would change nothing (R5936000)",
        );
    }
    let stat_line = animated;

    // Stats: on both faces of every Unit, on an Animated backrow card's as a whole line or none (B3.1,
    // R2280000: it becomes a Unit only with stats), absent on every other non-Unit (§5, §8).
    if !is_unit && stat_line && face.get("attack").is_some() != face.get("health").is_some() {
        fail(
            failures,
            &at,
            "an Animated face prints both `attack` and `health` or neither (R2280000)",
        );
    }
    for stat in ["attack", "health"] {
        let value = face.get(stat);
        if is_unit || (stat_line && value.is_some()) {
            if !is_int(value) {
                let what = if is_unit { "Unit" } else { "Animated" };
                fail(
                    failures,
                    &at,
                    &format!(
                        "{what} face must carry an integer `{stat}` (got {})",
                        describe(value)
                    ),
                );
            }
        } else if !stat_line && value.is_some() {
            fail(
                failures,
                &at,
                &format!("non-Unit face must not carry `{stat}` (got {})", describe(value)),
            );
        }
    }

    // B2.7: "[3X/3X]" stats — a Unit's positive multiples of X, its printed attack and health 0.
    if let Some(x_stats) = face.get("xStats") {
        if !is_unit {
            fail(failures, &at, "`xStats` is a Unit face's (B2.7)");
        }
        let well_formed = match x_stats {
            Json::Object(x_stats) => {
                let mut keys: Vec<&str> = x_stats.keys().map(String::as_str).collect();
                keys.sort();
                keys.join(",") == "attack,health"
                    && [x_stats.get("attack"), x_stats.get("health")]
                        .iter()
                        .all(|n| is_int(*n) && n.and_then(Json::as_f64).is_some_and(|n| n > 0.0))
            }
            _ => false,
        };
        if !well_formed {
            fail(
                failures,
                &at,
                &format!(
                    "`xStats` must be {{ attack, health }} of positive integers (got {})",
                    describe(Some(x_stats))
                ),
            );
        }
        let zero = Json::Number(0.0);
        if face.get("attack") != Some(&zero) || face.get("health") != Some(&zero) {
            fail(failures, &at, "a face with `xStats` prints 0/0 (B2.7)");
        }
    }

    if !matches!(face.get("text"), Some(Json::String(_))) {
        fail(
            failures,
            &at,
            &format!("`text` must be a string (got {})", describe(face.get("text"))),
        );
    }
    // R3806000: a card played face-down as a Trap runs no Cry at its play, so no Trap or Field Trap prints
    // one: an effect it has as it is set is written "When played face down:".
    if matches!(running_type.and_then(Json::as_str), Some("Trap" | "Field Trap"))
        && matches!(face.get("text"), Some(Json::String(text)) if text.contains("Cry:"))
    {
        fail(
            failures,
            &at,
            "a Trap or Field Trap prints no `Cry:`: an effect it has as it is set is written `When played face down:` (R3806000)",
        );
    }

    let Some(Json::Array(keywords)) = face.get("keywords") else {
        fail(
            failures,
            &at,
            &format!(
                "`keywords` must be an array (got {})",
                describe(face.get("keywords"))
            ),
        );
        return;
    };
    let kinds = keyword_kinds();
    for (i, keyword) in keywords.iter().enumerate() {
        let kw_at = format!("{at}.keywords[{i}]");
        let Json::Object(keyword) = keyword else {
            fail(
                failures,
                &kw_at,
                &format!("keyword must be an object (got {})", describe(Some(keyword))),
            );
            continue;
        };
        let kind = keyword.get("kind");
        let Some(kind_text) = kind.and_then(Json::as_str).filter(|kind| kinds.contains(kind)) else {
            fail(
                failures,
                &kw_at,
                &format!("`kind` is not a Keyword kind (got {})", describe(kind)),
            );
            continue;
        };
        let numbered = NUMBERED_KEYWORDS.contains(&kind_text);
        let n = keyword.get("n");
        if numbered && !is_int(n) {
            fail(
                failures,
                &kw_at,
                &format!("{kind_text} must carry an integer `n` (got {})", describe(n)),
            );
        }
        let optional = OPTIONALLY_NUMBERED_KEYWORDS.contains(&kind_text);
        if optional && n.is_some() && !is_int(n) {
            fail(
                failures,
                &kw_at,
                &format!("{kind_text} must carry an integer `n` (got {})", describe(n)),
            );
        }
        if !numbered && !optional && n.is_some() {
            fail(
                failures,
                &kw_at,
                &format!("{kind_text} must not carry `n` (got {})", describe(n)),
            );
        }
        let extra: Vec<&str> = keyword
            .keys()
            .map(String::as_str)
            .filter(|k| *k != "kind" && *k != "n")
            .collect();
        if !extra.is_empty() {
            fail(
                failures,
                &kw_at,
                &format!("unknown keyword field(s) {}", extra.join(", ")),
            );
        }
    }

    // ME-GRANT (MD-D13, R1107): the Death abilities a face grants, by key, each its quoted text.
    if let Some(grants) = face.get("grants") {
        let well_formed = match grants {
            Json::Object(grants) => {
                !grants.is_empty()
                    && grants
                        .values()
                        .all(|text| text.as_str().is_some_and(|text| !text.is_empty()))
            }
            _ => false,
        };
        if !well_formed {
            fail(
                failures,
                &at,
                &format!(
                    "`grants` must be a non-empty object of non-empty texts (got {})",
                    describe(Some(grants))
                ),
            );
        }
    }

    let unknown_fields: Vec<&str> = face
        .keys()
        .map(String::as_str)
        .filter(|k| !["type", "attack", "health", "xStats", "keywords", "text", "grants"].contains(k))
        .collect();
    if !unknown_fields.is_empty() {
        fail(
            failures,
            &at,
            &format!("unknown face field(s) {}", unknown_fields.join(", ")),
        );
    }
}

/// R3888001: the line openings that say when the number a line writes is read, each with its `read`
/// mark. "Combo N:" is a Combo too (`read_of_line`).
const READ_OPENINGS: &[(&str, &str)] = &[
    ("Cry:", "cry"),
    ("Combo:", "combo"),
    ("Cast on draw:", "castOnDraw"),
    ("When awoken:", "awaken"),
    ("When this awakens:", "awaken"),
    ("Evolve:", "evolve"),
    ("Evolves when", "evolve"),
    ("While in your hand or deck:", "handOrDeck"),
    ("In your hand or deck:", "handOrDeck"),
    ("While this is in your hand:", "handOrDeck"),
    ("While in your deck:", "handOrDeck"),
    // R3941000: the openings every hand or deck trigger prints since issue #3941.
    ("While this is in your hand or deck:", "handOrDeck"),
    ("While this is in your deck:", "handOrDeck"),
    ("While this is in your graveyard:", "graveyard"),
];

/// R3888001: the sentence openings inside a line that say the same, for a line that opens otherwise
/// (S #19 Imprisoned Cosmality's "Dormant for 2 turns. When this awakens, deal {damage} damage …").
const READ_SENTENCE_OPENINGS: &[(&str, &str)] = &[("When this awakens", "awaken")];

/// R3888001: every `read` mark, with the article and the noun a failure names its lines by.
const READ_MARKS: &[(&str, &str, &str)] = &[
    ("cry", "a", "Cry"),
    ("combo", "a", "Combo"),
    ("castOnDraw", "a", "Cast on draw line"),
    ("awaken", "an", "awakening"),
    ("evolve", "an", "Evolve line"),
    ("handOrDeck", "a", "hand-or-deck line"),
    ("graveyard", "a", "graveyard line"),
];

/// Whether `text` writes `{key}`.
fn writes_key(text: &str, key: &str) -> bool {
    param_placeholders(text)
        .iter()
        .any(|placeholder| placeholder.key == key)
}

/// R3888001: the `read` mark of one line that writes `{key}`: its opening's, a "Combo N:" line's, or the
/// one every sentence of it writing `{key}` opens with; `None` for a lasting line.
fn read_of_line(line: &str, key: &str) -> Option<&'static str> {
    if let Some((_, mark)) = READ_OPENINGS
        .iter()
        .find(|(opening, _)| line.starts_with(opening))
    {
        return Some(mark);
    }
    if let Some((head, _)) = line.split_once(':')
        && head
            .strip_prefix("Combo ")
            .is_some_and(|word| !word.is_empty() && !word.contains(' '))
    {
        return Some("combo");
    }
    let marks: Vec<Option<&'static str>> = line
        .split(". ")
        .filter(|sentence| writes_key(sentence, key))
        .map(|sentence| {
            READ_SENTENCE_OPENINGS
                .iter()
                .find(|(opening, _)| sentence.trim_start().starts_with(opening))
                .map(|(_, mark)| *mark)
        })
        .collect();
    match marks.first() {
        Some(Some(first)) if marks.iter().all(|mark| *mark == Some(*first)) => Some(first),
        _ => None,
    }
}

/// R3888001: one face's reading of `{key}`: `None` when it never writes it, `Some(Some(mark))` when
/// every line writing it has that mark, `Some(None)` otherwise.
fn face_reading(text: &str, key: &str) -> Option<Option<&'static str>> {
    let marks: Vec<Option<&'static str>> = text
        .lines()
        .map(str::trim)
        .filter(|line| writes_key(line, key))
        .map(|line| read_of_line(line, key))
        .collect();
    let first = *marks.first()?;
    Some(first.filter(|first| marks.iter().all(|mark| *mark == Some(*first))))
}

/// R3888001: what is wrong with a param's `read` and `readOn` against the faces' texts, if anything.
fn read_mark_failure(param: &Object, key: &str, texts: &[String]) -> Option<String> {
    let read = param.get("read");
    let read_on = param.get("readOn");
    let noun = |mark: &str| {
        READ_MARKS
            .iter()
            .find(|(name, _, _)| *name == mark)
            .map_or(String::new(), |(_, _, noun)| noun.to_string())
    };
    let words = |mark: &str| {
        READ_MARKS
            .iter()
            .find(|(name, _, _)| *name == mark)
            .map_or(String::new(), |(_, article, noun)| format!("{article} {noun}"))
    };
    let face_name = |face: &str| if face == "radiant" { "Radiant" } else { "base" };
    let marked = match read {
        None => None,
        Some(Json::String(mark)) if READ_MARKS.iter().any(|(name, _, _)| name == mark) => Some(mark.as_str()),
        Some(_) => {
            let marks: Vec<String> = READ_MARKS
                .iter()
                .map(|(name, _, _)| format!("\"{name}\""))
                .collect();
            return Some(format!(
                "`read` is one of {} when present (got {})",
                marks.join(", "),
                describe(read)
            ));
        }
    };
    let marked_on = match read_on {
        None => None,
        Some(Json::String(face)) if matches!(face.as_str(), "base" | "radiant") => Some(face.as_str()),
        Some(_) => {
            return Some(format!(
                "`readOn` is \"base\" or \"radiant\" when present (got {})",
                describe(read_on)
            ));
        }
    };
    if marked.is_none() && marked_on.is_some() {
        return Some("`readOn` names the face `read` holds on, so it needs `read`".to_string());
    }
    let wanted: Option<(&str, Option<&str>)> = match (
        face_reading(&texts[0], key),
        face_reading(&texts[1], key),
    ) {
        (Some(Some(base)), Some(Some(radiant))) if base != radiant => {
            return Some(format!(
                "the faces read {{{key}}} at different times ({} on the base face, {} on the Radiant face)",
                words(base),
                words(radiant)
            ));
        }
        (Some(Some(mark)), Some(None)) => Some((mark, Some("base"))),
        (Some(None), Some(Some(mark))) => Some((mark, Some("radiant"))),
        (Some(Some(mark)), _) | (_, Some(Some(mark))) => Some((mark, None)),
        _ => None,
    };
    let marked: Option<(&str, Option<&str>)> = marked.map(|mark| (mark, marked_on));
    if wanted == marked {
        return None;
    }
    Some(match (wanted, marked) {
        (Some((mark, None)), _) => format!(
            "every line that writes {{{key}}} is {}, so it is `read: \"{mark}\"`",
            words(mark)
        ),
        (Some((mark, Some(face))), _) => format!(
            "only the {} face's {} reads {{{key}}}, so it is `read: \"{mark}\"` with `readOn: \"{face}\"`",
            face_name(face),
            noun(mark)
        ),
        (None, Some((mark, None))) => format!(
            "`read: \"{mark}\"`, but a line that writes {{{key}}} is no {}",
            noun(mark)
        ),
        (None, Some((mark, Some(face)))) => format!(
            "`read: \"{mark}\"` with `readOn: \"{face}\"`, but the {} face's {} alone does not read {{{key}}}",
            face_name(face),
            noun(mark)
        ),
        (None, None) => return None,
    })
}

/// B3.4 rule 5: `params` holds distinct camelCase keys, integer values within [min, max], a direction and
/// a positive step, each written `{key}` in some face's text, and every `{key}` a text writes is declared.
/// A number one face alone writes is tuned on that face only (`tunedOn`, R749, R1431, R824000); one that
/// belongs to a power names its Activate ability's id (`power`, R1430); one read at one time or in one
/// place says so (`read`, `readOn`, R3888001).
fn validate_params(failures: &mut Vec<String>, at: &str, value: &Object) {
    let params = value.get("params");
    let texts: Vec<String> = ["base", "radiant"]
        .iter()
        .map(|face| match value.get(*face) {
            Some(Json::Object(face)) => face
                .get("text")
                .and_then(Json::as_str)
                .unwrap_or_default()
                .to_string(),
            _ => String::new(),
        })
        .collect();
    let writes = |text: &str, key: &str| {
        param_placeholders(text)
            .iter()
            .any(|placeholder| placeholder.key == key)
    };
    let mut declared: IndexSet<String> = IndexSet::new();
    if let Some(params) = params {
        let list = match params {
            Json::Array(list) if !list.is_empty() => list,
            _ => {
                fail(
                    failures,
                    at,
                    &format!(
                        "`params` must be a non-empty array when present (got {})",
                        describe(Some(params))
                    ),
                );
                return;
            }
        };
        for (i, param) in list.iter().enumerate() {
            let p_at = format!("{at}.params[{i}]");
            let Json::Object(param) = param else {
                fail(
                    failures,
                    &p_at,
                    &format!("param must be an object (got {})", describe(Some(param))),
                );
                continue;
            };
            let key_value = param.get("key");
            let Some(key) = key_value.and_then(Json::as_str).filter(|key| is_camel_word(key)) else {
                fail(
                    failures,
                    &p_at,
                    &format!("`key` must be a camelCase word (got {})", describe(key_value)),
                );
                continue;
            };
            if declared.contains(key) {
                fail(failures, &p_at, &format!("repeats the key \"{key}\""));
            }
            declared.insert(key.to_string());
            let (base, radiant) = (param.get("base"), param.get("radiant"));
            let (better, step) = (param.get("better"), param.get("step"));
            let (min, max, tuned_on) = (param.get("min"), param.get("max"), param.get("tunedOn"));
            if !is_int(base) || !is_int(radiant) {
                fail(
                    failures,
                    &p_at,
                    &format!("{key}: `base` and `radiant` must be integers"),
                );
            }
            if !matches!(better.and_then(Json::as_str), Some("up" | "down")) {
                fail(
                    failures,
                    &p_at,
                    &format!("{key}: `better` is \"up\" or \"down\" (got {})", describe(better)),
                );
            }
            if step.is_some()
                && (!is_int(step) || step.and_then(Json::as_f64).is_some_and(|step| step <= 0.0))
            {
                fail(
                    failures,
                    &p_at,
                    &format!("{key}: `step` must be a positive integer"),
                );
            }
            if min.is_some() && !is_int(min) {
                fail(failures, &p_at, &format!("{key}: `min` must be an integer"));
            }
            if max.is_some() && !is_int(max) {
                fail(failures, &p_at, &format!("{key}: `max` must be an integer"));
            }
            for n in [base, radiant] {
                let (Some(n), true) = (n.and_then(Json::as_f64), is_int(n)) else {
                    continue;
                };
                if let (Some(min), true) = (min.and_then(Json::as_f64), is_int(min))
                    && n < min
                {
                    let (n, min) = (js::number_string(n), js::number_string(min));
                    fail(failures, &p_at, &format!("{key}: {n} is below its min {min}"));
                }
                if let (Some(max), true) = (max.and_then(Json::as_f64), is_int(max))
                    && n > max
                {
                    let (n, max) = (js::number_string(n), js::number_string(max));
                    fail(failures, &p_at, &format!("{key}: {n} is above its max {max}"));
                }
            }
            // R749, R1431: a number tuned on one face only is one the other face does not print.
            let tuned_face = tuned_on.and_then(Json::as_str);
            if tuned_on.is_some() && !matches!(tuned_face, Some("radiant" | "base")) {
                fail(
                    failures,
                    &p_at,
                    &format!(
                        "{key}: `tunedOn` is \"radiant\" or \"base\" when present (got {})",
                        describe(tuned_on)
                    ),
                );
            }
            if tuned_face == Some("radiant") && writes(&texts[0], key) {
                fail(
                    failures,
                    &p_at,
                    &format!(
                        "{key}: tuned on the Radiant face only, but the base face's text writes {{{key}}}"
                    ),
                );
            }
            if tuned_face == Some("base") && writes(&texts[1], key) {
                fail(
                    failures,
                    &p_at,
                    &format!(
                        "{key}: tuned on the base face only, but the Radiant face's text writes {{{key}}}"
                    ),
                );
            }
            // R1431: a number only the base face prints is tuned on the base face only.
            if tuned_face != Some("base") && writes(&texts[0], key) && !writes(&texts[1], key) {
                fail(
                    failures,
                    &p_at,
                    &format!(
                        "{key}: only the base face's text writes {{{key}}}, so it is `tunedOn: \"base\"`"
                    ),
                );
            }
            // R824000: a number only the Radiant face prints is tuned on the Radiant face only.
            if tuned_face != Some("radiant") && writes(&texts[1], key) && !writes(&texts[0], key) {
                fail(
                    failures,
                    &p_at,
                    &format!(
                        "{key}: only the Radiant face's text writes {{{key}}}, so it is `tunedOn: \"radiant\"`"
                    ),
                );
            }
            // R1430: the power a number belongs to, named by its Activate ability's id.
            let power = param.get("power");
            if power.is_some() && !power.and_then(Json::as_str).is_some_and(is_camel_word) {
                fail(
                    failures,
                    &p_at,
                    &format!(
                        "{key}: `power` names an Activate ability by its id, a camelCase word (got {})",
                        describe(power)
                    ),
                );
            }
            // R3888001 (after R1748000, R2261001): a number every line writing it reads at one time (a Cry,
            // a Combo, a Cast on draw, an awakening, an Evolve) or in one place (a hand or deck, a graveyard)
            // is marked `read` with it, and only such a number is; one that only one face's such lines read,
            // while the other face's lasting text reads it too, also names that face (`readOn`).
            if let Some(message) = read_mark_failure(param, key, &texts) {
                fail(failures, &p_at, &format!("{key}: {message}"));
            }
            let extra: Vec<&str> = param
                .keys()
                .map(String::as_str)
                .filter(|k| {
                    ![
                        "key", "base", "radiant", "better", "step", "min", "max", "tunedOn", "power", "read",
                        "readOn",
                    ]
                    .contains(k)
                })
                .collect();
            if !extra.is_empty() {
                fail(
                    failures,
                    &p_at,
                    &format!("unknown param field(s) {}", extra.join(", ")),
                );
            }
            if !texts.iter().any(|text| writes(text, key)) {
                fail(
                    failures,
                    &p_at,
                    &format!("{key}: no face's text writes {{{key}}}"),
                );
            }
        }
    }
    for (i, text) in texts.iter().enumerate() {
        let t_at = format!("{at}.{}.text", if i == 0 { "base" } else { "radiant" });
        for placeholder in param_placeholders(text) {
            let key = &placeholder.key;
            if !declared.contains(key) {
                fail(failures, &t_at, &format!("{{{key}}} is not a declared param"));
            }
            // R482: `{key|singular|plural}` names two different, non-empty wordings.
            if let Some(one) = &placeholder.one
                && (one.is_empty() || Some(one) == placeholder.many.as_ref())
            {
                fail(
                    failures,
                    &t_at,
                    &format!("{{{key}|…}} needs a singular and a different plural wording"),
                );
            }
        }
        // A brace that is no placeholder is a typo in one.
        if strip_placeholders(text).contains(['{', '}']) {
            fail(failures, &t_at, "a brace that is not a param placeholder");
        }
    }
}

/// R349's fallback face, as `validate_fallback` holds a `radiantFallback` entry's `radiant` to it.
const RADIANT_FALLBACK_FACTOR: f64 = 2.0;

/// R1748001: `dealsDamage` marks a Spell or Field Spell whose text deals damage, so a Buff may give it
/// Pierce or Lifesteal. R1748002: `usesPlague` marks a Field Spell whose text names Plague Counters, so on
/// the field a Buff places one on it and a Nerf removes one. Each is `true` when present.
fn validate_buff_targets(failures: &mut Vec<String>, at: &str, value: &Object) {
    let card_type = value.get("type").and_then(Json::as_str).unwrap_or_default();
    let text: String = ["base", "radiant"]
        .iter()
        .filter_map(|face| match value.get(*face) {
            Some(Json::Object(face)) => face.get("text").and_then(Json::as_str),
            _ => None,
        })
        .collect::<Vec<&str>>()
        .join("\n");
    let marks: [(&str, &[&str], &str); 2] = [
        ("dealsDamage", &["Spell", "Field Spell"], "damage"),
        ("usesPlague", &["Field Spell"], "Plague Counter"),
    ];
    for (field, types, named) in marks {
        let Some(mark) = value.get(field) else {
            continue;
        };
        if mark != &Json::Bool(true) {
            fail(
                failures,
                at,
                &format!("`{field}` is `true` when present (got {})", describe(Some(mark))),
            );
        }
        if !types.contains(&card_type) {
            fail(
                failures,
                at,
                &format!("`{field}` marks a {}, not a {card_type}", types.join(" or a ")),
            );
        }
        if !text.contains(named) {
            fail(
                failures,
                at,
                &format!("`{field}`, but no face's text says \"{named}\""),
            );
        }
    }
}

/// R8393001: a Spell's damage number its face keeps printed, with why a raise would misstate it: (id, key,
/// reason). Every other `{key}` a Spell's text deals as damage is marked `spellDamage`.
const SPELL_DAMAGE_PRINTED: &[(&str, &str, &str)] = &[
    (
        "core-024",
        "damage",
        "one hit of the number times X: Spell Damage adds once to the product",
    ),
    (
        "core-074",
        "damage",
        "one hit of the number times X: Spell Damage adds once to the product",
    ),
    (
        "classic-001",
        "damage",
        "one hit of the number times their exile's size",
    ),
    (
        "classic-019",
        "extraDamage",
        "joins the one hit of `damage`, whose number shows the raise",
    ),
    (
        "classicplus-012-2",
        "amount",
        "the same number prints as a heal, which Spell Damage leaves alone",
    ),
    (
        "classicplus-065-2",
        "amount",
        "the same number prints as a heal, which Spell Damage leaves alone",
    ),
    (
        "classicplus-065-3",
        "amount",
        "the same number prints as a heal, which Spell Damage leaves alone",
    ),
    (
        "meditative-022",
        "damage",
        "dealt as its caster's next turn starts, Spell Damage read then",
    ),
    (
        "meditativeplus-004",
        "damage",
        "dealt turns later, Spell Damage read then",
    ),
    (
        "meditativeplus-004",
        "embiggenedDamage",
        "dealt turns later, Spell Damage read then",
    ),
    (
        "infiniteassault-065",
        "damage",
        "dealt at the end of the turn, times the mana left unspent",
    ),
    (
        "infiniteassault-072",
        "damage",
        "dealt at the end of the turn, Spell Damage read then",
    ),
];

/// R8393001: a damaging Spell whose damage is no declared number (a formula, X, another card's stat) or, for
/// the ten AI generated cards (R482), a printed literal: nothing on its face rises.
const SPELL_DAMAGE_UNNUMBERED: &[&str] = &[
    "core-031",
    "felinorsvshumans-091",
    "vainglorious-062-1",
    "stinkyscape-137-3",
    "classicplus-t-ai-06",
];

/// R482: the ten AI generated cards print their numbers and declare none.
const AI_GENERATED_ID: &str = "-t-ai-";

/// R8393001: the `{key}`s `text` writes as damage: directly before " damage" or " more damage", or either
/// bound of "{low} to {high} damage". A key with agreeing words (`{key|one|many}`) counts by its key.
fn damage_keys(text: &str) -> Vec<String> {
    let mut found: Vec<(usize, usize, String)> = Vec::new();
    let mut from = 0;
    while let Some(open) = text[from..].find('{').map(|at| from + at) {
        let Some(close) = text[open..].find('}').map(|at| open + at) else {
            break;
        };
        let inner = &text[open + 1..close];
        let key = inner.split('|').next().unwrap_or_default().to_string();
        found.push((open, close + 1, key));
        from = close + 1;
    }
    let mut keys: Vec<String> = Vec::new();
    let mut push = |key: &str| {
        if !keys.iter().any(|known| known == key) {
            keys.push(key.to_string());
        }
    };
    for (at, (_, end, key)) in found.iter().enumerate() {
        let rest = &text[*end..];
        if rest.starts_with(" damage") || rest.starts_with(" more damage") {
            push(key);
        } else if let Some((start, high_end, high)) = found.get(at + 1)
            && &text[*end..*start] == " to "
            && text[*high_end..].starts_with(" damage")
        {
            push(key);
            push(high);
        }
    }
    keys
}

/// R8393001: whether `text` prints a number as damage with digits ("Deal 1 damage").
fn prints_literal_damage(text: &str) -> bool {
    text.match_indices(" damage").any(|(at, _)| {
        let before = &text[..at];
        let digits = before.len() - before.trim_end_matches(|c: char| c.is_ascii_digit()).len();
        digits > 0 && !before[..before.len() - digits].ends_with('{')
    })
}

/// R8855001: the words of a card whose own numbers rise with Spell Damage while it stands.
const IMPROVED_BY_SPELL_DAMAGE: &str = "Improved by Spell Damage";

/// R8393001: `spellDamage` lists the declared numbers a Spell's face shows raised by Spell Damage (R8393000):
/// on a Spell, or a card R8855001 raises, each key a declared number, none twice. Every `{key}` a Spell's
/// text deals as damage is listed or kept printed for a reason (`SPELL_DAMAGE_PRINTED`); a damaging Spell
/// lists one, keeps one printed or deals no declared number (`SPELL_DAMAGE_UNNUMBERED`); and only the AI
/// generated cards print damage with digits (R482).
fn validate_spell_damage(failures: &mut Vec<String>, at: &str, id: &str, value: &Object) {
    let card_type = value.get("type").and_then(Json::as_str).unwrap_or_default();
    let params: Vec<&Object> = match value.get("params") {
        Some(Json::Array(params)) => params.iter().filter_map(Json::as_object).collect(),
        _ => Vec::new(),
    };
    let param = |key: &str| {
        params
            .iter()
            .find(|param| param.get("key").and_then(Json::as_str) == Some(key))
    };
    let texts: Vec<&str> = ["base", "radiant"]
        .iter()
        .filter_map(|face| match value.get(*face) {
            Some(Json::Object(face)) => face.get("text").and_then(Json::as_str),
            _ => None,
        })
        .collect();
    // R8855001: it acts from the field by its raised numbers.
    let improved = texts.iter().any(|text| text.contains(IMPROVED_BY_SPELL_DAMAGE));
    let mut listed: Vec<&str> = Vec::new();
    if let Some(marks) = value.get("spellDamage") {
        if card_type != "Spell" && !improved {
            fail(
                failures,
                at,
                &format!("`spellDamage` marks a Spell, not a {card_type}"),
            );
        }
        let keys: Vec<Option<&str>> = match marks {
            Json::Array(keys) if !keys.is_empty() => keys.iter().map(Json::as_str).collect(),
            _ => vec![None],
        };
        for key in keys {
            let Some(key) = key else {
                fail(
                    failures,
                    at,
                    &format!(
                        "`spellDamage` is a list of declared keys (got {})",
                        describe(Some(marks))
                    ),
                );
                break;
            };
            if listed.contains(&key) {
                fail(failures, at, &format!("`spellDamage` lists `{key}` twice"));
            }
            listed.push(key);
            if param(key).is_none() {
                fail(
                    failures,
                    at,
                    &format!("`spellDamage` lists `{key}`, which `params` does not declare"),
                );
            }
        }
    }
    if card_type != "Spell" {
        // One that declares no number has none to mark.
        if improved && listed.is_empty() && !params.is_empty() {
            fail(
                failures,
                at,
                "a card \"Improved by Spell Damage\" lists the numbers it raises in `spellDamage` (R8855001)",
            );
        }
        return;
    }
    let printed: Vec<&str> = SPELL_DAMAGE_PRINTED
        .iter()
        .filter(|(card, _, _)| *card == id)
        .map(|(_, key, _)| *key)
        .collect();
    let mut written: Vec<String> = Vec::new();
    for text in &texts {
        for key in damage_keys(text) {
            if !written.contains(&key) {
                written.push(key);
            }
        }
    }
    for key in &written {
        if param(key).is_some() && !listed.contains(&key.as_str()) && !printed.contains(&key.as_str()) {
            fail(
                failures,
                at,
                &format!(
                    "the text deals `{{{key}}}` as damage, but `spellDamage` does not list it nor `SPELL_DAMAGE_PRINTED` keep it printed (R8393001)"
                ),
            );
        }
    }
    for key in &printed {
        if listed.contains(key) {
            fail(
                failures,
                at,
                &format!("`spellDamage` lists `{key}`, which `SPELL_DAMAGE_PRINTED` keeps printed"),
            );
        }
        if param(key).is_none() {
            fail(
                failures,
                at,
                &format!("`SPELL_DAMAGE_PRINTED` keeps `{key}` printed, which `params` does not declare"),
            );
        }
    }
    let deals_damage = value.get("dealsDamage") == Some(&Json::Bool(true));
    if deals_damage && listed.is_empty() && printed.is_empty() && !SPELL_DAMAGE_UNNUMBERED.contains(&id) {
        fail(
            failures,
            at,
            "a damaging Spell lists its damage numbers in `spellDamage`, keeps them printed in `SPELL_DAMAGE_PRINTED` or deals none (`SPELL_DAMAGE_UNNUMBERED`) (R8393001)",
        );
    }
    if !id.contains(AI_GENERATED_ID) && texts.iter().any(|text| prints_literal_damage(text)) {
        fail(
            failures,
            at,
            "a Spell writes its damage as a declared `{key}`, not digits (R482, R8393001)",
        );
    }
}

fn validate_fallback(failures: &mut Vec<String>, at: &str, value: &Object) {
    if value.get("radiantFallback") != Some(&Json::Bool(true)) {
        fail(
            failures,
            at,
            &format!(
                "`radiantFallback` is `true` when present (got {})",
                describe(value.get("radiantFallback"))
            ),
        );
        return;
    }
    if value.get("type").and_then(Json::as_str) != Some("Unit") {
        fail(failures, at, "`radiantFallback` is a Unit's (R349)");
    }
    let (Some(Json::Object(base)), Some(Json::Object(radiant))) = (value.get("base"), value.get("radiant"))
    else {
        return;
    };
    // A stat the base face carries keeps its place, doubled when it is a number; one it lacks stays out.
    let mut expected = base.clone();
    for stat in ["attack", "health"] {
        if let Some(Json::Number(n)) = expected.get_mut(stat) {
            *n *= RADIANT_FALLBACK_FACTOR;
        }
    }
    let expected = Json::Object(expected);
    if js::stringify(radiant) != js::stringify(&expected) {
        fail(
            failures,
            at,
            &format!(
                "a `radiantFallback` card's radiant face is its base face doubled (R349): expected {}",
                describe(Some(&expected))
            ),
        );
    }
}

/* main */

/// What `catalog check` found: every failure, and the census it prints when there is none.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CatalogReport {
    pub failures: Vec<String>,
    pub entries: usize,
    pub non_token_count: usize,
    pub token_count: usize,
    /// R279: the entries that carry `refs`.
    pub refs_count: usize,
    pub param_count: usize,
    pub loc_count: usize,
    /// R1420: the entries of sets that do not ship yet, which no total counts.
    pub unshipped_count: usize,
}

/// The catalog check over a parsed catalog (an object keyed by card id).
pub fn check_catalog(catalog: &Object) -> CatalogReport {
    check_catalog_against(catalog, sets())
}

/// `check_catalog` against these set expectations: `sets()`, or in a test those and a stand-in set that
/// does not ship (R1420).
fn check_catalog_against(catalog: &Object, sets: Vec<SetExpectation>) -> CatalogReport {
    // R1420: the totals are the shipped catalog's.
    let expected_non_token: usize = sets
        .iter()
        .filter(|set| set.ships())
        .map(|set| set.cards - set.unused.len() + set.shared_cards.len())
        .sum();
    let expected_token: usize = sets
        .iter()
        .filter(|set| set.ships())
        .map(|set| set.card_defined_tokens.len() + set.shared_tokens.len())
        .sum();
    let expected_total = expected_non_token + expected_token;
    let (type_union, set_union, tag_union, rarity_union) = (card_types(), set_names(), tags(), rarities());
    let printed_union = printed_rarities();
    let flavor_union = flavors();
    let mut failures: Vec<String> = Vec::new();
    let entries = catalog.len();

    // 1. The census's entry total, R1420's unshipped sets aside (checked again after the loop).
    let unshipped_entries = catalog
        .values()
        .filter(|value| {
            let Json::Object(value) = value else {
                return false;
            };
            let set = value.get("set").and_then(Json::as_str);
            sets.iter()
                .find(|expectation| set == Some(expectation.set))
                .is_some_and(|expectation| !expectation.ships())
        })
        .count();
    let entries = entries - unshipped_entries;
    if entries != expected_total {
        fail(
            &mut failures,
            "catalog",
            &format!("expected {expected_total} entries, found {entries}"),
        );
    }

    let mut non_token_count = 0;
    let mut token_count = 0;
    let mut rarity_counts: IndexMap<String, IndexMap<String, usize>> = IndexMap::new();
    let mut tag_counts: IndexMap<String, usize> = IndexMap::new();
    let mut refs_by_card: IndexMap<&str, &Json> = IndexMap::new();
    // Per set: index -> the keys that carry it (an index is unique only within its set, B2.2).
    let mut seen_indices: IndexMap<&str, IndexMap<String, Vec<String>>> = IndexMap::new();
    let mut loc_count = 0;
    let mut param_count = 0;
    // R1420: the entries of sets that do not ship yet, counted apart from the totals.
    let mut unshipped_count = 0;

    for (key, value) in catalog {
        let at = format!("catalog[\"{key}\"]");
        let Json::Object(value) = value else {
            fail(
                &mut failures,
                &at,
                &format!("entry is not an object (got {})", describe(Some(value))),
            );
            continue;
        };

        let index = value.get("index");
        let id = value.get("id");

        // The object must be keyed by the card's own id (integration decision 1).
        match id {
            Some(Json::String(id)) if id != key => {
                fail(&mut failures, &at, &format!("key does not match `id` \"{id}\""))
            }
            Some(Json::String(_)) => {}
            _ => fail(
                &mut failures,
                &at,
                &format!("`id` must be a string (got {})", describe(id)),
            ),
        }

        // 4. `id` follows the index convention of its set (§5, B2.2).
        let set_value = value.get("set");
        let set_of = sets
            .iter()
            .find(|expectation| set_value.and_then(Json::as_str) == Some(expectation.set));
        // R1420: an entry of a set that does not ship counts toward no total and no tag.
        let counted = set_of.is_none_or(SetExpectation::ships);
        if !counted {
            unshipped_count += 1;
        }
        match (index.and_then(Json::as_str), set_of) {
            (None, _) => fail(
                &mut failures,
                &at,
                &format!("`index` must be a string (got {})", describe(index)),
            ),
            (Some(_), None) => {
                let shipping: Vec<&str> = sets.iter().map(|set| set.set).collect();
                fail(
                    &mut failures,
                    &at,
                    &format!(
                        "`set` {} is not a set the catalog holds ({})",
                        describe(set_value),
                        shipping.join(", ")
                    ),
                );
            }
            (Some(index), Some(set_of)) => {
                let expected_id = id_for_index(set_of.segment, index);
                if id.and_then(Json::as_str) != Some(expected_id.as_str()) {
                    fail(
                        &mut failures,
                        &at,
                        &format!(
                            "index \"{index}\" implies id \"{expected_id}\", found {}",
                            describe(id)
                        ),
                    );
                }
                seen_indices
                    .entry(set_of.set)
                    .or_default()
                    .entry(index.to_string())
                    .or_default()
                    .push(key.clone());
            }
        }

        let name = value.get("name");
        if !name.and_then(Json::as_str).is_some_and(|name| !name.is_empty()) {
            fail(
                &mut failures,
                &at,
                &format!("`name` must be a non-empty string (got {})", describe(name)),
            );
        }

        // 5. `type`, `tags`, `set`, `rarity` are in the unions the wire's catalog types declare.
        let card_type = value.get("type");
        if !card_type
            .and_then(Json::as_str)
            .is_some_and(|t| type_union.contains(&t))
        {
            fail(
                &mut failures,
                &at,
                &format!("`type` is not a CardType (got {})", describe(card_type)),
            );
        }

        if !set_value
            .and_then(Json::as_str)
            .is_some_and(|s| set_union.contains(&s))
        {
            fail(
                &mut failures,
                &at,
                &format!("`set` is not a SetName (got {})", describe(set_value)),
            );
        }

        let mut tag_list: Vec<String> = Vec::new();
        match value.get("tags") {
            Some(Json::Array(tags)) => {
                tag_list = tags.iter().map(|tag| js::to_js_string(Some(tag))).collect();
                if counted {
                    for tag in &tag_list {
                        *tag_counts.entry(tag.clone()).or_default() += 1;
                    }
                }
                for (i, tag) in tags.iter().enumerate() {
                    if !tag.as_str().is_some_and(|tag| tag_union.contains(&tag)) {
                        fail(
                            &mut failures,
                            &at,
                            &format!("tags[{i}] is not a Tag (got {})", describe(Some(tag))),
                        );
                    }
                }
                if tag_list.iter().collect::<IndexSet<_>>().len() != tag_list.len() {
                    fail(
                        &mut failures,
                        &at,
                        &format!("`tags` repeats a tag ({})", tag_list.join(", ")),
                    );
                }
            }
            other => fail(
                &mut failures,
                &at,
                &format!("`tags` must be an array (got {})", describe(other)),
            ),
        }

        let rarity = value.get("rarity");
        if !rarity
            .and_then(Json::as_str)
            .is_some_and(|r| rarity_union.contains(&r))
        {
            fail(
                &mut failures,
                &at,
                &format!("`rarity` is not a Rarity (got {})", describe(rarity)),
            );
        }

        // R1437000: every entry carries one since #1436's part 5.
        if !value
            .get("flavor")
            .and_then(Json::as_str)
            .is_some_and(|flavor| flavor_union.contains(&flavor))
        {
            fail(
                &mut failures,
                &at,
                &format!("`flavor` is not a Flavor (got {})", describe(value.get("flavor"))),
            );
        }

        // 8. token === (rarity === "Token"); 2. the token/non-token split.
        match value.get("token") {
            Some(Json::Bool(token)) => {
                let token = *token;
                if token != (rarity.and_then(Json::as_str) == Some("Token")) {
                    fail(
                        &mut failures,
                        &at,
                        &format!(
                            "token={token} but rarity={} (§5: rarity is \"Token\" for exactly the tokens)",
                            describe(rarity)
                        ),
                    );
                }
                let tagged_token = tag_list.iter().any(|tag| tag == "Token");
                if token {
                    if counted {
                        token_count += 1;
                    }
                    // 9. every token carries the Token tag (§5.1: random pools filter on it).
                    if !tagged_token {
                        let listed = if tag_list.is_empty() {
                            "none".to_string()
                        } else {
                            tag_list.join(", ")
                        };
                        fail(
                            &mut failures,
                            &at,
                            &format!("token is missing the \"Token\" tag (tags: {listed})"),
                        );
                    }
                } else {
                    if counted {
                        non_token_count += 1;
                    }
                    if tagged_token {
                        fail(&mut failures, &at, "non-token carries the \"Token\" tag");
                    }
                    if let (Some(rarity), Some(set)) =
                        (rarity.and_then(Json::as_str), set_value.and_then(Json::as_str))
                    {
                        *rarity_counts
                            .entry(set.to_string())
                            .or_default()
                            .entry(rarity.to_string())
                            .or_default() += 1;
                    }
                }
                // B2.5: a token may print the rarity the designer gave it, for display only; a card never.
                if let Some(printed) = value.get("printedRarity") {
                    if !token {
                        fail(&mut failures, &at, "`printedRarity` is a token's (B2.5)");
                    }
                    if !printed
                        .as_str()
                        .is_some_and(|printed| printed_union.contains(&printed))
                    {
                        fail(
                            &mut failures,
                            &at,
                            &format!(
                                "`printedRarity` is not a printed rarity (got {})",
                                describe(Some(printed))
                            ),
                        );
                    }
                }
            }
            other => fail(
                &mut failures,
                &at,
                &format!("`token` must be a boolean (got {})", describe(other)),
            ),
        }

        // §5: cost is 0..6, 100, "X", or {base, embiggen}.
        match value.get("cost") {
            Some(Json::Number(cost)) => {
                if !(cost.is_finite() && cost.fract() == 0.0) || *cost < 0.0 {
                    fail(
                        &mut failures,
                        &at,
                        &format!(
                            "numeric `cost` must be a non-negative integer (got {})",
                            js::number_string(*cost)
                        ),
                    );
                }
            }
            Some(Json::String(x)) if x == "X" => {
                // fine
            }
            Some(Json::Object(cost)) => {
                let numeric = |field: &str| matches!(cost.get(field), Some(Json::Number(_)));
                if !numeric("base") || !numeric("embiggen") {
                    fail(
                        &mut failures,
                        &at,
                        &format!(
                            "embiggen `cost` needs numeric `base` and `embiggen` (got {})",
                            describe(value.get("cost"))
                        ),
                    );
                }
                let extra: Vec<&str> = cost
                    .keys()
                    .map(String::as_str)
                    .filter(|k| *k != "base" && *k != "embiggen")
                    .collect();
                if !extra.is_empty() {
                    fail(
                        &mut failures,
                        &at,
                        &format!("unknown cost field(s) {}", extra.join(", ")),
                    );
                }
            }
            other => fail(
                &mut failures,
                &at,
                &format!("`cost` is not a CardCost (got {})", describe(other)),
            ),
        }

        // 6, 7. Faces: valid keywords, stats on Units (and Animated backrow cards) only.
        validate_face(&mut failures, &at, "base", value.get("base"), card_type);
        validate_face(&mut failures, &at, "radiant", value.get("radiant"), card_type);

        // B3.4 rule 5: the numbers Degrade, Upgrade and KY's Constant may move.
        validate_params(&mut failures, &at, value);
        if value.contains_key("params") {
            param_count += 1;
        }

        if let Some(problem) = look_problem(catalog, value) {
            fail(&mut failures, &at, &problem);
        }

        // E36: lines of code (`cargo jackioh catalog loc`, SURFACE §7.5), a non-negative integer.
        if let Some(loc) = value.get("loc") {
            loc_count += 1;
            if !loc.is_integer() || loc.as_f64().is_some_and(|loc| loc < 0.0) {
                fail(
                    &mut failures,
                    &at,
                    &format!(
                        "`loc` must be a non-negative integer (got {})",
                        describe(Some(loc))
                    ),
                );
            }
        }

        if let Some(refs) = value.get("refs") {
            refs_by_card.insert(key.as_str(), refs);
        }

        // R349: a card with no Radiant form carries `radiantFallback: true`, its `radiant` face the base face
        // with attack and health doubled, the same keywords and text.
        if value.contains_key("radiantFallback") {
            validate_fallback(&mut failures, &at, value);
        }

        // R1748001, R1748002: the Buff targets a card's data names.
        validate_buff_targets(&mut failures, &at, value);
        // R8393001: the numbers a Spell's face shows raised by Spell Damage.
        validate_spell_damage(&mut failures, &at, key, value);

        let known = [
            "id",
            "index",
            "name",
            "set",
            "type",
            "tags",
            "rarity",
            "printedRarity",
            "flavor",
            "token",
            "cost",
            "refs",
            "params",
            "dealsDamage",
            "spellDamage",
            "usesPlague",
            // R1840000: a Resource's rarity and prices (`CardDef.resource`).
            "resource",
            "loc",
            // R9249053: the card a Battlegrounds rewrite wears the look of (`CardDef.look_of`).
            "lookOf",
            "radiantFallback",
            "base",
            "radiant",
        ];
        let unknown_fields: Vec<&str> = value
            .keys()
            .map(String::as_str)
            .filter(|k| !known.contains(k))
            .collect();
        if !unknown_fields.is_empty() {
            fail(
                &mut failures,
                &at,
                &format!("unknown field(s) {}", unknown_fields.join(", ")),
            );
        }
    }

    // 1, 2. The totals: the census's sums over the sets that ship (R1420).
    if entries != expected_total {
        fail(
            &mut failures,
            "catalog",
            &format!("expected {expected_total} entries, found {entries}"),
        );
    }
    if non_token_count != expected_non_token {
        fail(
            &mut failures,
            "catalog",
            &format!("expected {expected_non_token} non-token cards, found {non_token_count}"),
        );
    }
    if token_count != expected_token {
        fail(
            &mut failures,
            "catalog",
            &format!("expected {expected_token} tokens, found {token_count}"),
        );
    }

    for expectation in &sets {
        // 3. Each set's indices each exactly once: 1..N plus its token indices.
        let indices = expected_indices(expectation);
        let empty = IndexMap::new();
        let seen = seen_indices.get(expectation.set).unwrap_or(&empty);
        for index in &indices {
            match seen.get(index) {
                // R1420: a set that has not shipped need not hold every card yet.
                None if !expectation.ships() => {}
                None => fail(
                    &mut failures,
                    expectation.set,
                    &format!("index \"{index}\" is missing"),
                ),
                Some(keys) if keys.len() > 1 => fail(
                    &mut failures,
                    expectation.set,
                    &format!(
                        "index \"{index}\" appears {} times ({})",
                        keys.len(),
                        keys.join(", ")
                    ),
                ),
                Some(_) => {}
            }
        }
        for index in seen.keys() {
            if !indices.contains(index) {
                fail(
                    &mut failures,
                    expectation.set,
                    &format!("unexpected index \"{index}\""),
                );
            }
        }

        // 10. The set's rarity distribution across its non-token cards (§8, B2.5).
        let no_counts = IndexMap::new();
        let counted = rarity_counts.get(expectation.set).unwrap_or(&no_counts);
        for (rarity, expected) in expectation.rarities {
            let found = counted.get(*rarity).copied().unwrap_or(0);
            // R1420: a set that has not shipped may hold fewer, never more.
            let wrong = if expectation.ships() {
                found != *expected
            } else {
                found > *expected
            };
            if wrong {
                fail(
                    &mut failures,
                    expectation.set,
                    &format!("expected {expected} {rarity} non-token cards, found {found}"),
                );
            }
        }
        for (rarity, found) in counted {
            if !expectation.rarities.iter().any(|(name, _)| name == rarity) {
                fail(
                    &mut failures,
                    expectation.set,
                    &format!(
                        "{found} non-token card(s) carry rarity \"{rarity}\", which the set does not distribute"
                    ),
                );
            }
        }
    }

    // 11. The tag census (R278).
    for (tag, expected) in expected_tag_counts() {
        let found = tag_counts.get(tag).copied().unwrap_or(0);
        if found != expected {
            fail(
                &mut failures,
                "catalog",
                &format!("expected {expected} entries tagged \"{tag}\", found {found}"),
            );
        }
    }

    // 12. R279: `refs` is a non-empty list of distinct catalog ids. That each is named in the card's text
    // and every named card listed is crates/cards/tests/cross/references.rs's to prove.
    for (key, refs) in &refs_by_card {
        let at = format!("catalog[\"{key}\"].refs");
        let refs = match refs {
            Json::Array(refs) if !refs.is_empty() => refs,
            other => {
                fail(
                    &mut failures,
                    &at,
                    &format!(
                        "must be a non-empty array of card ids when present (got {})",
                        describe(Some(*other))
                    ),
                );
                continue;
            }
        };
        if repeats_a_value(refs) {
            fail(
                &mut failures,
                &at,
                &format!("repeats an id ({})", js::join(refs, ", ")),
            );
        }
        for reference in refs {
            if !reference
                .as_str()
                .is_some_and(|reference| catalog.contains_key(reference))
            {
                fail(
                    &mut failures,
                    &at,
                    &format!("{} is not a catalog id", describe(Some(reference))),
                );
            }
        }
    }

    CatalogReport {
        failures,
        entries,
        non_token_count,
        token_count,
        refs_count: refs_by_card.len(),
        param_count,
        loc_count,
        unshipped_count,
    }
}

/* loc */

/// A `use` declaration's first line, visibility included (`use`, `pub use`, `pub(crate) use`).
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

/// SURFACE §7.5: the lines of code in one card script (every line that holds code once comments are
/// removed, bar a `use` declaration) above the file's `#[cfg(test)]`. Strings (plain, raw, byte) and
/// character literals are read as such, so a `//` inside a string is code; block comments nest.
pub fn count_loc(source: &str) -> usize {
    code_lines(source).len()
}

/// The first line after the `#[cfg(test)]` item whose attribute is `lines[attr]` (R5302000): the
/// attribute, those after it, and the one item it marks. A line ending in `;` or `,` or a braced item on
/// one line is the whole item; otherwise it runs to the first later line at the attribute's indent that
/// starts with `}` (rustfmt puts a braced item's closing brace there), or with `]` or `)` and ends in `;`
/// (a multi-line `const`). The search stops, dropping only the attribute, at a line at that indent that is
/// no continuation (`)`, `]`, `{`, `where`): it starts the next item. An item whose end is not found drops
/// only its attribute, so a misreading counts test code as code, never the other way.
fn test_item_end(lines: &[String], attr: usize) -> usize {
    let indent = |line: &str| line.len() - line.trim_start().len();
    let attr_indent = indent(&lines[attr]);
    let Some(first) = (attr + 1..lines.len()).find(|&at| {
        let code = lines[at].trim();
        !code.is_empty() && !code.starts_with("#[")
    }) else {
        return attr + 1;
    };
    let head = lines[first].trim_end();
    let braces = head.matches('{').count();
    if head.ends_with(';')
        || head.ends_with(',')
        || (head.ends_with('}') && braces > 0 && braces == head.matches('}').count())
    {
        return first + 1;
    }
    for (at, line) in lines.iter().enumerate().skip(first + 1) {
        if indent(line) != attr_indent {
            continue;
        }
        let code = line.trim();
        if code.starts_with('}') || ((code.starts_with(']') || code.starts_with(')')) && code.ends_with(';'))
        {
            return at + 1;
        }
        // rustfmt puts every following item at this indent: a line here that does not continue this one
        // starts the next item, so stop before swallowing it.
        if !code.is_empty() && !code.starts_with(['}', ']', ')', '{']) && !code.starts_with("where") {
            return attr + 1;
        }
    }
    attr + 1
}

/// The lines that hold code once comments are removed, each trimmed, blank ones left out, with each
/// `#[cfg(test)]` item left out and the code after it kept, its `use` declarations included: what
/// `classify` compares for a Rust or TypeScript file that is no card script, where an import can change
/// which code a call reaches (R2050000, R5302000). A card script's reading stops at its first
/// `#[cfg(test)]` (`script_lines`).
pub fn code_lines_with_uses(source: &str) -> Vec<String> {
    let lines = jackioh_cards::code_lines::without_comments(source);
    let mut out = Vec::new();
    let mut at = 0;
    while at < lines.len() {
        if lines[at].trim_start().starts_with("#[cfg(test)]") {
            at = test_item_end(&lines, at);
            continue;
        }
        let code = lines[at].trim();
        if !code.is_empty() {
            out.push(code.to_string());
        }
        at += 1;
    }
    out
}

/// A card script's code lines, each trimmed, above its first `#[cfg(test)]`, `use` declarations included:
/// the reading `count_loc` and the card metrics rest on (R1846000).
fn script_lines(source: &str) -> Vec<String> {
    jackioh_cards::code_lines::script_code(source).collect()
}

/// The lines `count_loc` counts, each trimmed: `script_lines` without its `use` declarations, what
/// `classify` compares to tell a change to a card script's code from one to its comments, tests, imports
/// or layout (R1365000).
pub fn code_lines(source: &str) -> Vec<String> {
    let mut code = Vec::new();
    let mut in_use = false;
    for line in script_lines(source) {
        if !in_use && starts_use(&line) {
            in_use = true;
        }
        if in_use {
            if line.ends_with(';') {
                in_use = false;
            }
            continue;
        }
        code.push(line);
    }
    code
}

/* catalog-version */

/// The newest version `patches.json` at `path` names: its last entry's `version`. The list's
/// order is the order of versions (R105, R388).
pub fn newest_version(path: &Path) -> anyhow::Result<String> {
    let list = fs::read_to_string(path)
        .map_err(anyhow::Error::from)
        .and_then(|text| js::parse(&text).map_err(anyhow::Error::from))
        .map_err(|cause| {
            anyhow!(
                "catalog-version: the patch list could not be read from {}: {cause}",
                path.display()
            )
        })?;
    let newest = match &list {
        Json::Array(entries) => entries
            .last()
            .and_then(Json::as_object)
            .and_then(|entry| entry.get("version")),
        _ => None,
    };
    match newest.and_then(Json::as_str) {
        Some(version) if !version.is_empty() => Ok(version.to_string()),
        _ => bail!(
            "catalog-version: the patch list at {} names no newest version (R388)",
            path.display()
        ),
    }
}

/* the CLI */

/// `cargo jackioh catalog …` (SURFACE §12).
#[derive(clap::Args)]
pub struct Args {
    #[command(subcommand)]
    pub command: CatalogCommand,
}

#[derive(clap::Subcommand)]
pub enum CatalogCommand {
    /// The catalog's data checks: census, unions, faces, params, refs.
    Check,
    /// Print a card script's lines of code (SURFACE §7.5), for a card added after v0.3.0.
    Loc {
        /// The card's `.rs` script file.
        path: PathBuf,
    },
    /// R5558000: each set's cards by complexity level (Simple, Standard, Involved, Complicated, Busted).
    Levels,
}

/// `cargo jackioh catalog-version [path/to/patches.json]` (SURFACE §12).
#[derive(clap::Args)]
pub struct VersionArgs {
    /// The patch list to read; `crates/cards/patches/patches.json` when left out.
    pub path: Option<PathBuf>,
}

pub fn run(args: Args) -> anyhow::Result<()> {
    match args.command {
        CatalogCommand::Check => run_check(),
        CatalogCommand::Loc { path } => {
            println!("{}", count_loc(&crate::card_lists::code_at(&path)?.body));
            Ok(())
        }
        CatalogCommand::Levels => {
            jackioh_cards::register_all();
            println!("catalog levels: each set's cards by complexity level (R5558000)");
            for (set, counts) in level_census(&jackioh_cards::CATALOG) {
                let counted: Vec<String> = jackioh_engine::Complexity::ALL
                    .iter()
                    .zip(counts)
                    .map(|(level, count)| format!("{count} {level}"))
                    .collect();
                println!("  {set}: {}", counted.join(", "));
            }
            Ok(())
        }
    }
}

/// R5558000: each set's cards (tokens left out), in the catalog's order of sets, counted by complexity level
/// (`complexity_of`) in `Complexity::ALL`'s order. A card with no level is in none.
fn level_census(catalog: &jackioh_engine::CardDefs) -> Vec<(String, [usize; 5])> {
    let mut census: IndexMap<String, [usize; 5]> = IndexMap::new();
    for def in catalog.values().filter(|def| !def.is_token()) {
        let counts = census.entry(def.set.as_str().to_string()).or_default();
        if let Some(level) = jackioh_engine::complexity_of(&def.id) {
            let at = jackioh_engine::Complexity::ALL
                .iter()
                .position(|listed| *listed == level)
                .unwrap_or_default();
            counts[at] += 1;
        }
    }
    census.into_iter().collect()
}

fn run_check() -> anyhow::Result<()> {
    let catalog_path = repo_root().join("crates/cards/catalog.json");
    let text =
        fs::read_to_string(&catalog_path).map_err(|error| anyhow!("{}: {error}", catalog_path.display()))?;
    let raw = js::parse(&text).map_err(|error| anyhow!("{}: {error}", catalog_path.display()))?;
    let Json::Object(catalog) = &raw else {
        bail!(
            "FAIL catalog.json: expected a JSON object keyed by card id, got {}",
            describe(Some(&raw))
        );
    };
    let report = check_catalog(catalog);

    if !report.failures.is_empty() {
        let mut message = format!(
            "validate-catalog: {} failure(s) in {}\n",
            report.failures.len(),
            catalog_path.display()
        );
        for failure in &report.failures {
            message.push_str(&format!("\n  FAIL {failure}"));
        }
        message.push('\n');
        bail!(message);
    }

    println!("validate-catalog: OK");
    println!(
        "  {} entries ({} cards + {} tokens)",
        report.entries, report.non_token_count, report.token_count
    );
    for expectation in sets() {
        let tokens = expectation.card_defined_tokens.len() + expectation.shared_tokens.len();
        let rarities: Vec<String> = expectation
            .rarities
            .iter()
            .map(|(r, n)| format!("{n} {r}"))
            .collect();
        let single_player = expectation
            .set
            .parse::<jackioh_engine::SetName>()
            .is_ok_and(|set| jackioh_engine::SINGLE_PLAYER_SETS.contains(&set));
        let shipped = if expectation.ships() {
            ""
        } else if single_player {
            // R1846001, R4597001: an open single-player set never ships; its enemies deal it.
            " (single-player, R1846001)"
        } else {
            " (not shipped yet, R1420)"
        };
        println!(
            "  {}{shipped}: {} cards + {tokens} tokens; rarities {}",
            expectation.set,
            expectation.cards - expectation.unused.len() + expectation.shared_cards.len(),
            rarities.join(", ")
        );
    }
    if report.unshipped_count > 0 {
        println!(
            "  {} entries of sets that have not shipped, outside the totals (R1420)",
            report.unshipped_count
        );
    }
    let tags: Vec<String> = expected_tag_counts()
        .iter()
        .map(|(tag, n)| format!("{n} {tag}"))
        .collect();
    println!(
        "  tags {}; refs on {} entries, params on {}, loc on {}",
        tags.join(", "),
        report.refs_count,
        report.param_count,
        report.loc_count
    );
    Ok(())
}

/// `catalog-version`: the newest patch, with no newline.
pub fn run_version(args: VersionArgs) -> anyhow::Result<()> {
    let path = args
        .path
        .unwrap_or_else(|| repo_root().join("crates/cards/patches/patches.json"));
    let newest = newest_version(&path)?;
    let mut stdout = std::io::stdout();
    stdout.write_all(newest.as_bytes())?;
    stdout.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use jackioh_cards::census::SetCensus;

    use super::*;

    /// R5558000: the census counts every card but a token once, on its level, and its Busted cards are
    /// the build's BUSTED list's.
    #[test]
    fn r5558000_the_level_census_counts_every_card_once() {
        jackioh_cards::register_all();
        let catalog = &jackioh_cards::CATALOG;
        let census = level_census(catalog);
        assert!(!census.is_empty());
        for (set, counts) in &census {
            let cards = catalog
                .values()
                .filter(|def| !def.is_token() && def.set.as_str() == set)
                .count();
            assert_eq!(counts.iter().sum::<usize>(), cards, "{set}");
        }
        let busted = jackioh_cards::BUSTED
            .iter()
            .filter(|id| !catalog[**id].is_token())
            .count();
        assert_eq!(census.iter().map(|(_, counts)| counts[4]).sum::<usize>(), busted);
        let simple = jackioh_cards::CODE_LINES
            .iter()
            .filter(|(id, lines)| {
                !catalog[*id].is_token() && *lines <= jackioh_engine::SIMPLE_LEVEL_CODE_LINES
            })
            .count();
        assert_eq!(census.iter().map(|(_, counts)| counts[0]).sum::<usize>(), simple);
    }

    fn shipped_catalog() -> Object {
        match js::parse(jackioh_cards::catalog_json()).expect("crates/cards/catalog.json") {
            Json::Object(catalog) => catalog,
            other => panic!("catalog.json is not an object: {}", js::stringify(&other)),
        }
    }

    fn parse_object(text: &str) -> Object {
        match js::parse(text).expect("JSON") {
            Json::Object(object) => object,
            other => panic!("not an object: {}", js::stringify(&other)),
        }
    }

    #[test]
    fn r9249053_a_look_names_a_card_of_the_same_name_type_rarity_and_flavor() {
        let catalog = shipped_catalog();
        let problem = |field: &str, value: &str| {
            let Json::Object(mut card) = catalog["battlegrounds-001"].clone() else {
                panic!("battlegrounds-001 is not an object");
            };
            card.insert(field.to_string(), Json::String(value.to_string()));
            look_problem(&catalog, &card).unwrap_or_default()
        };
        assert_eq!(problem("lookOf", "felinorsvshumans-120"), "");
        assert!(problem("lookOf", "nobody").contains("must name a catalog card"));
        assert!(problem("lookOf", "battlegrounds-001").contains("wears its own look"));
        assert!(problem("rarity", "Mythic").starts_with("`rarity`"));
        assert!(problem("name", "Dummy").starts_with("`name`"));
        assert!(problem("set", "Core").contains("a Battlegrounds rewrite's alone"));
    }

    #[test]
    fn the_shipped_catalog_passes_every_check() {
        let report = check_catalog(&shipped_catalog());
        assert_eq!(report.failures, Vec::<String>::new());
        let shipped = || CENSUS.iter().filter(|census| census.ships());
        let cards: usize = shipped().map(SetCensus::card_count).sum();
        let tokens: usize = shipped().map(SetCensus::token_count).sum();
        assert_eq!(
            (report.entries, report.non_token_count, report.token_count),
            (cards + tokens, cards, tokens)
        );
    }

    /// An entry of `set` made from Core #2's (a Common Unit): its id, index, name and set its own.
    fn fixture_entry(set: &str, index: &str, id: &str) -> Json {
        let Json::Object(mut entry) = shipped_catalog()["core-002"].clone() else {
            panic!("core-002 is an object");
        };
        entry.insert("id".to_string(), Json::from(id));
        entry.insert("index".to_string(), Json::from(index));
        entry.insert("name".to_string(), Json::from(format!("{set} fixture {index}")));
        entry.insert("set".to_string(), Json::from(set));
        Json::Object(entry)
    }

    /// The shipped catalog with one field of one entry written over.
    fn with_field(id: &str, field: &str, value: Json) -> Object {
        let mut catalog = shipped_catalog();
        let Some(Json::Object(entry)) = catalog.get_mut(id) else {
            panic!("{id} is an object");
        };
        entry.insert(field.to_string(), value);
        catalog
    }

    #[test]
    fn r1178000_holds_the_meditative_plus_set_to_every_count_since_it_shipped() {
        let shipped = check_catalog(&shipped_catalog());
        assert_eq!(shipped.failures, Vec::<String>::new());
        let held = shipped_catalog()
            .values()
            .filter(|entry| {
                let set = entry
                    .as_object()
                    .and_then(|entry| entry.get("set"))
                    .and_then(Json::as_str);
                !SetName::ALL
                    .iter()
                    .any(|known| Some(known.as_str()) == set && set_ships(*known))
            })
            .count();
        assert_eq!(shipped.unshipped_count, held);
        assert_eq!(check_catalog(&without_stinkyscape()).unshipped_count, held);

        let rarity = |name: &str| {
            CENSUS
                .iter()
                .find(|census| census.set == "Meditative+")
                .and_then(|census| census.rarities.iter().find(|(rarity, _)| *rarity == name))
                .map(|(_, count)| *count)
                .expect("the census counts Meditative+'s rarities")
        };
        let (common, epic) = (rarity("Common"), rarity("Epic"));
        let potions = tag_count(Tag::Potion);

        let mut missing = shipped_catalog();
        missing.shift_remove("meditativeplus-002");
        let failures = check_catalog(&missing).failures;
        for expected in [
            format!(
                "catalog: expected {} entries, found {}",
                shipped.entries,
                shipped.entries - 1
            ),
            "Meditative+: index \"2\" is missing".to_string(),
            format!(
                "Meditative+: expected {epic} Epic non-token cards, found {}",
                epic - 1
            ),
        ] {
            assert!(failures.contains(&expected), "{expected} in {failures:#?}");
        }

        assert_eq!(
            check_catalog(&with_field("meditativeplus-002", "rarity", Json::from("Common"))).failures,
            [
                format!(
                    "Meditative+: expected {common} Common non-token cards, found {}",
                    common + 1
                ),
                format!(
                    "Meditative+: expected {epic} Epic non-token cards, found {}",
                    epic - 1
                )
            ]
        );

        assert_eq!(
            check_catalog(&with_field("meditativeplus-011", "tags", Json::Array(Vec::new()))).failures,
            [format!(
                "catalog: expected {potions} entries tagged \"Potion\", found {}",
                potions - 1
            )]
        );

        // An unlisted index (#27; #1.7, as #1.6 Stasis Field is the sixth helper, #5720) or an id off
        // its index still fails.
        let mut wrong = shipped_catalog();
        for (index, id) in [
            ("27", "meditativeplus-027"),
            ("1.7", "meditativeplus-001-7"),
            ("3", "meditativeplus-x"),
        ] {
            wrong.insert(id.to_string(), fixture_entry("Meditative+", index, id));
        }
        let failures = check_catalog(&wrong).failures.join("\n");
        assert!(failures.contains("unexpected index \"27\""), "{failures}");
        assert!(failures.contains("unexpected index \"1.7\""), "{failures}");
        assert!(
            failures.contains("implies id \"meditativeplus-003\""),
            "{failures}"
        );
    }

    /// A token entry of `set` made from the Sheep Token's: its id, index, name and set its own.
    fn fixture_token(set: &str, index: &str, id: &str) -> Json {
        let Json::Object(mut entry) = shipped_catalog()["core-t-sheep"].clone() else {
            panic!("core-t-sheep is an object");
        };
        entry.insert("id".to_string(), Json::from(id));
        entry.insert("index".to_string(), Json::from(index));
        entry.insert("name".to_string(), Json::from(format!("{set} fixture {index}")));
        entry.insert("set".to_string(), Json::from(set));
        Json::Object(entry)
    }

    /// The shipped catalog without any Stinkyscape entry (#1857).
    fn without_stinkyscape() -> Object {
        let mut catalog = shipped_catalog();
        catalog.retain(|_, value| {
            value
                .as_object()
                .and_then(|entry| entry.get("set"))
                .and_then(Json::as_str)
                != Some("Stinkyscape")
        });
        catalog
    }

    #[test]
    fn r1857000_holds_the_stinkyscape_set_to_every_count_since_it_shipped() {
        let expectation = sets()
            .into_iter()
            .find(|set| set.set == "Stinkyscape")
            .expect("the catalog holds the Stinkyscape set");
        // R1857001's shape: 177 cards, the Dormant Starship, 30 tokens the cards define and 24 shared (Drone
        // Core XXX and the Map to the Ancient Fleet joined them, R8566018).
        assert_eq!(
            (
                expectation.cards,
                expectation.shared_cards.len(),
                expectation.card_defined_tokens.len(),
                expectation.shared_tokens.len()
            ),
            (177, 1, 30, 24)
        );
        assert_eq!(expected_indices(&expectation).len(), 232);
        assert_eq!(
            id_for_index("stinkyscape", "T-dormant-starship"),
            jackioh_engine::DORMANT_STARSHIP_DEF_ID
        );
        assert_eq!(id_for_index("stinkyscape", "T-AI-1"), "stinkyscape-t-ai-01");
        assert_eq!(id_for_index("stinkyscape", "137.4"), "stinkyscape-137-4");

        let shipped = check_catalog(&shipped_catalog());
        assert_eq!(shipped.failures, Vec::<String>::new());
        let held = shipped_catalog()
            .values()
            .filter(|entry| {
                let set = entry
                    .as_object()
                    .and_then(|entry| entry.get("set"))
                    .and_then(Json::as_str);
                !SetName::ALL
                    .iter()
                    .any(|known| Some(known.as_str()) == set && set_ships(*known))
            })
            .count();
        assert_eq!(shipped.unshipped_count, held);
        assert_eq!(check_catalog(&without_stinkyscape()).unshipped_count, held);

        let rarity = |name: &str| {
            CENSUS
                .iter()
                .find(|census| census.set == "Stinkyscape")
                .and_then(|census| census.rarities.iter().find(|(rarity, _)| *rarity == name))
                .map(|(_, count)| *count)
                .expect("the census counts Stinkyscape's rarities")
        };
        let (common, rare, epic) = (rarity("Common"), rarity("Rare"), rarity("Epic"));
        let drone_cores = tag_count(Tag::DroneCore);

        let mut missing = shipped_catalog();
        missing.shift_remove("stinkyscape-002");
        let failures = check_catalog(&missing).failures;
        for expected in [
            format!(
                "catalog: expected {} entries, found {}",
                shipped.entries,
                shipped.entries - 1
            ),
            "Stinkyscape: index \"2\" is missing".to_string(),
            format!(
                "Stinkyscape: expected {rare} Rare non-token cards, found {}",
                rare - 1
            ),
        ] {
            assert!(failures.contains(&expected), "{expected} in {failures:#?}");
        }

        assert_eq!(
            check_catalog(&with_field("stinkyscape-011", "rarity", Json::from("Common"))).failures,
            [
                format!(
                    "Stinkyscape: expected {common} Common non-token cards, found {}",
                    common + 1
                ),
                format!(
                    "Stinkyscape: expected {epic} Epic non-token cards, found {}",
                    epic - 1
                )
            ]
        );

        assert_eq!(
            check_catalog(&with_field("stinkyscape-027", "tags", Json::Array(Vec::new()))).failures,
            [format!(
                "catalog: expected {drone_cores} entries tagged \"Drone Core\", found {}",
                drone_cores - 1
            )]
        );

        // An unlisted index (#178; an off-numbers token; #4.7) or an id off its index still fails.
        let mut wrong = shipped_catalog();
        for (index, id) in [
            ("178", "stinkyscape-178"),
            ("4.7", "stinkyscape-004-7"),
            ("T-starship", "stinkyscape-t-starship"),
            ("3", "stinkyscape-x"),
        ] {
            wrong.insert(id.to_string(), fixture_entry("Stinkyscape", index, id));
        }
        wrong.insert(
            "stinkyscape-t-ai-1".to_string(),
            fixture_token("Stinkyscape", "T-AI-1", "stinkyscape-t-ai-1"),
        );
        let failures = check_catalog(&wrong).failures.join("\n");
        for expected in [
            "Stinkyscape: unexpected index \"178\"",
            "Stinkyscape: unexpected index \"4.7\"",
            "Stinkyscape: unexpected index \"T-starship\"",
            "implies id \"stinkyscape-003\"",
            "implies id \"stinkyscape-t-ai-01\"",
        ] {
            assert!(failures.contains(expected), "{expected} in {failures}");
        }
    }

    /// R1420's stand-in for a set being built, since the catalog holds none once Meditative+ ships
    /// (R1178000): `sets()` and the reserved Boss set, which `SHIPPED_SETS` does not list, with a brief of
    /// three cards (one Common, two Rare) and the token #1.1.
    fn with_a_held_set() -> Vec<SetExpectation> {
        let mut sets = sets();
        sets.push(SetExpectation {
            set: "Boss",
            segment: "boss",
            cards: 3,
            unused: &[],
            shared_cards: Vec::new(),
            card_defined_tokens: texts(&["1.1"]),
            shared_tokens: Vec::new(),
            rarities: &[("Common", 1), ("Rare", 2)],
        });
        sets
    }

    #[test]
    fn r1420_holds_a_set_being_built_to_its_shape_alone_outside_the_totals() {
        assert!(!set_ships(SetName::Boss));
        let shipped = check_catalog_against(&shipped_catalog(), with_a_held_set());
        assert_eq!(shipped.failures, Vec::<String>::new());

        let mut held = shipped_catalog();
        held.insert("boss-002".to_string(), fixture_entry("Boss", "2", "boss-002"));
        let report = check_catalog_against(&held, with_a_held_set());
        assert_eq!(report.failures, Vec::<String>::new());
        assert_eq!(
            (
                report.entries,
                report.non_token_count,
                report.token_count,
                report.unshipped_count
            ),
            (
                shipped.entries,
                shipped.non_token_count,
                shipped.token_count,
                shipped.unshipped_count + 1
            )
        );

        let mut commons = held.clone();
        commons.insert("boss-001".to_string(), fixture_entry("Boss", "1", "boss-001"));
        assert_eq!(
            check_catalog_against(&commons, with_a_held_set()).failures,
            ["Boss: expected 1 Common non-token cards, found 2"]
        );

        let mut wrong = held;
        wrong.insert("boss-004".to_string(), fixture_entry("Boss", "4", "boss-004"));
        wrong.insert("boss-x".to_string(), fixture_entry("Boss", "3", "boss-x"));
        wrong.insert(
            "meditative-150".to_string(),
            fixture_entry("Meditative", "150", "meditative-150"),
        );
        wrong.insert(
            "meditative-x".to_string(),
            fixture_entry("Meditative", "3", "meditative-x"),
        );
        let failures = check_catalog_against(&wrong, with_a_held_set())
            .failures
            .join("\n");
        assert!(failures.contains("Boss: unexpected index \"4\""), "{failures}");
        assert!(failures.contains("implies id \"boss-003\""), "{failures}");
        assert!(failures.contains("unexpected index \"150\""), "{failures}");
        assert!(failures.contains("implies id \"meditative-003\""), "{failures}");
    }

    #[test]
    fn id_for_index_follows_the_index_convention_of_its_set() {
        assert_eq!(id_for_index("core", "43"), "core-043");
        assert_eq!(id_for_index("core", "90.1"), "core-090-1");
        assert_eq!(id_for_index("core", "T-rush"), "core-t-rush");
        assert_eq!(id_for_index("classicplus", "T-AI-1"), "classicplus-t-ai-01");
        assert_eq!(id_for_index("classicplus", "12.8"), "classicplus-012-8");
    }

    #[test]
    fn a_broken_entry_fails_naming_the_entry_and_the_field() {
        let mut catalog = shipped_catalog();
        // TG #41 Legacy: Speciesist, a Unit that declares no numbers (Core #2 does since #4353).
        let mut entry = catalog["traininggrounds-041"]
            .as_object()
            .expect("traininggrounds-041")
            .clone();
        if let Some(Json::Object(base)) = entry.get_mut("base") {
            base.shift_remove("attack");
        }
        entry.insert(
            "params".to_string(),
            Json::Array(vec![Json::Object(parse_object(
                r#"{"key":"amount","base":1,"radiant":2,"better":"up"}"#,
            ))]),
        );
        entry.insert("color".to_string(), Json::from("red"));
        catalog.insert("traininggrounds-041".to_string(), Json::Object(entry));
        let failures = check_catalog(&catalog).failures;
        let at = "catalog[\"traininggrounds-041\"]";
        for expected in [
            format!("{at}.base: Unit face must carry an integer `attack` (got undefined)"),
            format!("{at}.params[0]: amount: no face's text writes {{amount}}"),
            format!("{at}: unknown field(s) color"),
        ] {
            assert!(failures.contains(&expected), "{expected} in {failures:#?}");
        }
        assert_eq!(failures.len(), 3, "{failures:#?}");
    }

    /// The base face's keywords of the shipped Temporary token Meditative #22.1, replaced by `keywords`.
    fn failures_with_keywords(id: &str, keywords: &str) -> Vec<String> {
        let mut catalog = shipped_catalog();
        let mut entry = catalog[id].as_object().expect(id).clone();
        if let Some(Json::Object(base)) = entry.get_mut("base") {
            base.insert(
                "keywords".to_string(),
                js::parse(keywords).expect("keywords JSON"),
            );
        }
        catalog.insert(id.to_string(), Json::Object(entry));
        check_catalog(&catalog).failures
    }

    #[test]
    fn r3566004_a_temporary_may_print_its_count() {
        let id = "meditative-022-1";
        assert_eq!(
            failures_with_keywords(id, r#"[{"kind":"Temporary","n":2}]"#),
            Vec::<String>::new()
        );
        assert_eq!(
            failures_with_keywords(id, r#"[{"kind":"Temporary"}]"#),
            Vec::<String>::new()
        );
        let wrong = failures_with_keywords(id, r#"[{"kind":"Temporary","n":"2"}]"#);
        assert!(
            wrong
                .iter()
                .any(|failure| failure.contains("Temporary must carry an integer `n`")),
            "{wrong:#?}"
        );
        let brittle = failures_with_keywords(id, r#"[{"kind":"Brittle"}]"#);
        assert!(
            brittle
                .iter()
                .any(|failure| failure.contains("Brittle must carry an integer `n`")),
            "{brittle:#?}"
        );
        let rush = failures_with_keywords(id, r#"[{"kind":"Rush","n":1}]"#);
        assert!(
            rush.iter()
                .any(|failure| failure.contains("Rush must not carry `n`")),
            "{rush:#?}"
        );
    }

    #[test]
    fn r10014000_a_field_spell_prints_flexible_which_gives_it_no_stat_line_and_a_trap_prints_none() {
        assert_eq!(check_catalog(&shipped_catalog()).failures, Vec::<String>::new());
        fn faced(type_: &str, keywords: &str, attack: Option<i32>, health: Option<i32>) -> Object {
            let mut catalog = shipped_catalog();
            let Some(Json::Object(entry)) = catalog.get_mut("core-006") else {
                panic!("core-006 is an object")
            };
            entry.insert("type".to_string(), Json::from(type_));
            let Some(Json::Object(base)) = entry.get_mut("base") else {
                panic!("a base face")
            };
            base.insert(
                "keywords".to_string(),
                js::parse(keywords).expect("keywords JSON"),
            );
            if let Some(attack) = attack {
                base.insert("attack".to_string(), Json::from(attack));
            }
            if let Some(health) = health {
                base.insert("health".to_string(), Json::from(health));
            }
            catalog
        }
        let flexible = r#"[{"kind": "Flexible"}]"#;
        let refused = "catalog[\"core-006\"].base: Flexible is a Unit's or a Field Spell's keyword; another face prints none (R10014000)";
        let stats = [
            "catalog[\"core-006\"].base: non-Unit face must not carry `attack` (got 0)",
            "catalog[\"core-006\"].base: non-Unit face must not carry `health` (got 6)",
        ];
        let failures =
            |type_, keywords, attack, health| check_catalog(&faced(type_, keywords, attack, health)).failures;
        // Over R3828000: a Field Spell may print it, still with no stats of its own.
        assert_eq!(
            failures("Field Spell", flexible, None, None),
            Vec::<String>::new()
        );
        assert_eq!(failures("Field Spell", flexible, Some(0), Some(6)), stats);
        assert_eq!(failures("Field Spell", "[]", Some(0), Some(6)), stats);
        for type_ in ["Trap", "Field Trap", "Spell"] {
            assert!(
                failures(type_, flexible, None, None)
                    .iter()
                    .any(|failure| failure == refused),
                "{type_}"
            );
        }
    }

    #[test]
    fn r5936000_no_face_prints_both_giga_and_flexible() {
        assert_eq!(check_catalog(&shipped_catalog()).failures, Vec::<String>::new());
        assert_eq!(
            failures_with_keywords("core-002", r#"[{"kind":"GIGA"},{"kind":"Flexible"}]"#),
            [
                "catalog[\"core-002\"].base: a face that prints GIGA prints no Flexible, which would change nothing (R5936000)"
            ]
        );
        assert_eq!(
            failures_with_keywords("core-002", r#"[{"kind":"GIGA"}]"#),
            Vec::<String>::new()
        );
        assert_eq!(
            failures_with_keywords("core-002", r#"[{"kind":"Flexible"}]"#),
            Vec::<String>::new()
        );
    }

    #[test]
    fn r2280000_an_animated_face_may_print_no_stats_but_not_half_a_line() {
        assert_eq!(check_catalog(&shipped_catalog()).failures, Vec::<String>::new());
        let mut catalog = shipped_catalog();
        let mut entry = catalog["classic-005"].as_object().expect("classic-005").clone();
        if let Some(Json::Object(base)) = entry.get_mut("base") {
            base.shift_remove("attack");
        }
        catalog.insert("classic-005".to_string(), Json::Object(entry));
        assert_eq!(
            check_catalog(&catalog).failures,
            [
                "catalog[\"classic-005\"].base: an Animated face prints both `attack` and `health` or neither (R2280000)"
            ]
        );
    }

    #[test]
    fn r3806000_a_trap_or_field_trap_face_that_prints_a_cry_fails() {
        assert_eq!(check_catalog(&shipped_catalog()).failures, Vec::<String>::new());
        let mut catalog = shipped_catalog();
        for (id, face) in [("core-041", "base"), ("classic-005", "radiant")] {
            let mut entry = catalog[id].as_object().expect("the entry").clone();
            if let Some(Json::Object(printed)) = entry.get_mut(face) {
                let text = printed.get("text").and_then(Json::as_str).unwrap_or_default();
                let cried = format!("{text}\nCry: Draw a card.");
                printed.insert("text".to_string(), Json::from(cried));
            }
            catalog.insert(id.to_string(), Json::Object(entry));
        }
        let rule = "a Trap or Field Trap prints no `Cry:`: an effect it has as it is set is written `When played face down:` (R3806000)";
        assert_eq!(
            check_catalog(&catalog).failures,
            [
                format!("catalog[\"core-041\"].base: {rule}"),
                format!("catalog[\"classic-005\"].radiant: {rule}"),
            ]
        );
    }

    // R1437000: a flavor is one of the fifteen names, and every entry carries one since
    // #1436's part 5.
    #[test]
    fn r1437000_a_flavor_is_one_of_the_fifteen_and_every_entry_carries_one() {
        assert_eq!(check_catalog(&shipped_catalog()).failures, Vec::<String>::new());
        for flavor in Flavor::ALL {
            let catalog = with_field("core-002", "flavor", Json::from(flavor.as_str()));
            assert_eq!(check_catalog(&catalog).failures, Vec::<String>::new(), "{flavor}");
        }
        for name in ["Water", "fire"] {
            let catalog = with_field("core-002", "flavor", Json::from(name));
            assert_eq!(
                check_catalog(&catalog).failures,
                vec![format!(
                    "catalog[\"core-002\"]: `flavor` is not a Flavor (got \"{name}\")"
                )]
            );
        }
        let mut catalog = shipped_catalog();
        match catalog.get_mut("core-002") {
            Some(Json::Object(entry)) => {
                entry.shift_remove("flavor");
            }
            _ => panic!("core-002 is an object"),
        }
        assert_eq!(
            check_catalog(&catalog).failures,
            ["catalog[\"core-002\"]: `flavor` is not a Flavor (got undefined)"]
        );
    }

    #[test]
    fn a_brace_that_is_no_placeholder_and_an_undeclared_placeholder_fail() {
        let value = parse_object(
            r#"{"base":{"text":"Deal {damage} damage. {oops"},"radiant":{"text":"Draw {draw|card|card}."}}"#,
        );
        let mut failures = Vec::new();
        validate_params(&mut failures, "x", &value);
        assert_eq!(
            failures,
            [
                "x.base.text: {damage} is not a declared param",
                "x.base.text: a brace that is not a param placeholder",
                "x.radiant.text: {draw} is not a declared param",
                "x.radiant.text: {draw|…} needs a singular and a different plural wording",
            ]
        );
    }

    /// `validate_params` on one card whose faces read `base` and `radiant` and declare `params`.
    fn params_failures(params: &str, base: &str, radiant: &str) -> Vec<String> {
        let value = parse_object(&format!(
            r#"{{"params":{params},"base":{{"text":"{base}"}},"radiant":{{"text":"{radiant}"}}}}"#
        ));
        let mut failures = Vec::new();
        validate_params(&mut failures, "x", &value);
        failures
    }

    #[test]
    fn r1431_a_number_only_the_base_face_writes_is_tuned_there_alone_and_one_the_radiant_face_writes_is_not()
    {
        let marked = r#"[{"key":"cards","base":1,"radiant":1,"better":"up","tunedOn":"base"}]"#;
        let unmarked = r#"[{"key":"cards","base":1,"radiant":1,"better":"up"}]"#;
        assert_eq!(
            params_failures(marked, "Exile {cards}.", "Exile every card of a cost."),
            Vec::<String>::new()
        );
        assert_eq!(
            params_failures(marked, "Exile {cards}.", "Exile {cards} twice."),
            ["x.params[0]: cards: tuned on the base face only, but the Radiant face's text writes {cards}"]
        );
        assert_eq!(
            params_failures(unmarked, "Exile {cards}.", "Exile every card of a cost."),
            ["x.params[0]: cards: only the base face's text writes {cards}, so it is `tunedOn: \"base\"`"]
        );
        assert_eq!(
            params_failures(unmarked, "Exile {cards}.", "Exile {cards} twice."),
            Vec::<String>::new()
        );
        assert_eq!(
            params_failures(
                r#"[{"key":"cards","base":1,"radiant":1,"better":"up","tunedOn":"both"}]"#,
                "Exile {cards}.",
                "Exile {cards} twice."
            ),
            ["x.params[0]: cards: `tunedOn` is \"radiant\" or \"base\" when present (got \"both\")"]
        );
    }

    #[test]
    fn r824000_a_number_only_the_radiant_face_writes_is_tuned_there_alone() {
        let marked = r#"[{"key":"discount","base":1,"radiant":1,"better":"up","tunedOn":"radiant"}]"#;
        let unmarked = r#"[{"key":"discount","base":1,"radiant":1,"better":"up"}]"#;
        let (plain, shining) = ("Discover a card.", "Discover a card. It costs ({discount}) less.");
        assert_eq!(params_failures(marked, plain, shining), Vec::<String>::new());
        assert_eq!(
            params_failures(unmarked, plain, shining),
            [
                "x.params[0]: discount: only the Radiant face's text writes {discount}, so it is `tunedOn: \"radiant\"`"
            ]
        );
        assert_eq!(params_failures(unmarked, shining, shining), Vec::<String>::new());
        assert_eq!(
            params_failures(marked, shining, shining),
            [
                "x.params[0]: discount: tuned on the Radiant face only, but the base face's text writes {discount}"
            ]
        );
    }

    #[test]
    fn r1430_a_number_names_the_power_it_belongs_to_by_its_activate_ability_s_id() {
        let with_power = |power: &str| {
            params_failures(
                &format!(r#"[{{"key":"shot","base":2,"radiant":4,"better":"up","power":{power}}}]"#),
                "Deal {shot} damage.",
                "Deal {shot} damage twice.",
            )
        };
        assert_eq!(with_power(r#""burn""#), Vec::<String>::new());
        for (power, shown) in [(r#""Steady Shot""#, "\"Steady Shot\""), ("3", "3")] {
            assert_eq!(
                with_power(power),
                [format!(
                    "x.params[0]: shot: `power` names an Activate ability by its id, a camelCase word (got {shown})"
                )]
            );
        }
    }

    #[test]
    fn r1748000_a_number_only_a_cry_writes_is_cry_and_a_cry_number_is_written_only_by_a_cry() {
        // R3888001: `cry: true` is `read: "cry"` since issue #3888.
        let marked = r#"[{"key":"draw","base":1,"radiant":2,"better":"up","read":"cry"}]"#;
        let unmarked = r#"[{"key":"draw","base":1,"radiant":2,"better":"up"}]"#;
        let (cry, cry_radiant) = ("Cry: Draw {draw}.", "Rush\\nCry: Draw {draw}.");
        let lasting = "Start of turn: Draw {draw}.";
        let both = "Cry: Draw {draw}.\\nStart of turn: Draw {draw}.";
        assert_eq!(params_failures(marked, cry, cry_radiant), Vec::<String>::new());
        assert_eq!(
            params_failures(unmarked, cry, cry_radiant),
            ["x.params[0]: draw: every line that writes {draw} is a Cry, so it is `read: \"cry\"`"]
        );
        assert_eq!(params_failures(unmarked, lasting, lasting), Vec::<String>::new());
        assert_eq!(params_failures(unmarked, both, both), Vec::<String>::new());
        assert_eq!(
            params_failures(marked, both, lasting),
            ["x.params[0]: draw: `read: \"cry\"`, but a line that writes {draw} is no Cry"]
        );
        assert_eq!(
            params_failures(
                r#"[{"key":"draw","base":1,"radiant":2,"better":"up","read":false}]"#,
                cry,
                cry_radiant
            ),
            [
                "x.params[0]: draw: `read` is one of \"cry\", \"combo\", \"castOnDraw\", \"awaken\", \"evolve\", \"handOrDeck\", \"graveyard\" when present (got false)"
            ]
        );
        assert_eq!(
            params_failures(
                r#"[{"key":"draw","base":1,"radiant":2,"better":"up","read":"cry","cry":true}]"#,
                cry,
                cry_radiant
            ),
            ["x.params[0]: unknown param field(s) cry"]
        );
    }

    #[test]
    fn r2261001_a_number_only_one_face_s_cry_reads_names_that_face() {
        let on = |mark: &str| format!(r#"[{{"key":"lucky","base":1,"radiant":1,"better":"up"{mark}}}]"#);
        let cry = "Cry: Give it Lucky {lucky}.";
        let activate = "Activate: Give it Lucky {lucky}.";
        assert_eq!(
            params_failures(&on(r#","read":"cry","readOn":"base""#), cry, activate),
            Vec::<String>::new()
        );
        assert_eq!(
            params_failures(&on(r#","read":"cry","readOn":"radiant""#), activate, cry),
            Vec::<String>::new()
        );
        let base_cry = "x.params[0]: lucky: only the base face's Cry reads {lucky}, so it is `read: \"cry\"` with `readOn: \"base\"`";
        assert_eq!(params_failures(&on(""), cry, activate), [base_cry]);
        assert_eq!(
            params_failures(&on(r#","read":"cry""#), cry, activate),
            [base_cry]
        );
        assert_eq!(
            params_failures(&on(r#","read":"cry","readOn":"radiant""#), cry, activate),
            [base_cry]
        );
        assert_eq!(
            params_failures(&on(r#","read":"cry","readOn":"base""#), cry, cry),
            ["x.params[0]: lucky: every line that writes {lucky} is a Cry, so it is `read: \"cry\"`"]
        );
        assert_eq!(
            params_failures(&on(r#","read":"cry","readOn":"radiant""#), activate, activate),
            [
                "x.params[0]: lucky: `read: \"cry\"` with `readOn: \"radiant\"`, but the Radiant face's Cry alone does not read {lucky}"
            ]
        );
        // R3888001: `readOn` is a face, and only beside `read`.
        assert_eq!(
            params_failures(&on(r#","readOn":"base""#), activate, activate),
            ["x.params[0]: lucky: `readOn` names the face `read` holds on, so it needs `read`"]
        );
        assert_eq!(
            params_failures(&on(r#","read":"cry","readOn":"both""#), cry, activate),
            ["x.params[0]: lucky: `readOn` is \"base\" or \"radiant\" when present (got \"both\")"]
        );
    }

    #[test]
    fn r3888001_each_one_time_line_opening_wants_its_read_mark() {
        let unmarked = r#"[{"key":"n","base":1,"radiant":1,"better":"up"}]"#;
        let marked =
            |mark: &str| format!(r#"[{{"key":"n","base":1,"radiant":1,"better":"up","read":"{mark}"}}]"#);
        for (line, mark, words) in [
            ("Cry: Draw {n}.", "cry", "a Cry"),
            ("Combo: Draw {n}.", "combo", "a Combo"),
            ("Combo 2: Draw {n}.", "combo", "a Combo"),
            ("Combo {n}: Draw a card.", "combo", "a Combo"),
            ("Cast on draw: Draw {n}.", "castOnDraw", "a Cast on draw line"),
            ("When awoken: Draw {n}.", "awaken", "an awakening"),
            (
                "Dormant for 2 turns. When this awakens, draw {n}.",
                "awaken",
                "an awakening",
            ),
            ("Evolve: Gain +{n}/+{n}.", "evolve", "an Evolve line"),
            (
                "Evolves when your hand has at least {n} cards.",
                "evolve",
                "an Evolve line",
            ),
            (
                "While in your hand or deck: After you play {n} Spells, summon this.",
                "handOrDeck",
                "a hand-or-deck line",
            ),
            (
                "In your hand or deck: Draw {n}.",
                "handOrDeck",
                "a hand-or-deck line",
            ),
            (
                "While this is in your hand: Draw {n}.",
                "handOrDeck",
                "a hand-or-deck line",
            ),
            (
                "While in your deck: Draw {n}.",
                "handOrDeck",
                "a hand-or-deck line",
            ),
            (
                "While this is in your hand or deck: After you play {n} Spells, summon this.",
                "handOrDeck",
                "a hand-or-deck line",
            ),
            (
                "While this is in your deck: Draw {n}.",
                "handOrDeck",
                "a hand-or-deck line",
            ),
            (
                "While this is in your graveyard: It costs ({n}).",
                "graveyard",
                "a graveyard line",
            ),
        ] {
            assert_eq!(
                params_failures(&marked(mark), line, line),
                Vec::<String>::new(),
                "{line}"
            );
            assert_eq!(
                params_failures(unmarked, line, line),
                [format!(
                    "x.params[0]: n: every line that writes {{n}} is {words}, so it is `read: \"{mark}\"`"
                )],
                "{line}"
            );
        }
        for line in [
            "Cry: Draw {n}.\\nEnd of turn: Draw {n}.",
            "Cry and when this attacks: Draw {n}.",
            "Cry & Death: Draw {n}.",
            "Dormant for 2 turns. Deal {n} damage.",
            "Combo two cards: Draw {n}.",
        ] {
            assert_eq!(
                params_failures(unmarked, line, line),
                Vec::<String>::new(),
                "{line}"
            );
        }
        assert_eq!(
            params_failures(&marked("evolve"), "Cry: Draw {n}.", "Cry: Draw {n}."),
            ["x.params[0]: n: every line that writes {n} is a Cry, so it is `read: \"cry\"`"]
        );
    }

    #[test]
    fn r3888001_two_faces_reading_a_number_at_different_times_fail() {
        let unmarked = r#"[{"key":"n","base":1,"radiant":1,"better":"up"}]"#;
        assert_eq!(
            params_failures(unmarked, "Cry: Draw {n}.", "Evolve: Draw {n}."),
            [
                "x.params[0]: n: the faces read {n} at different times (a Cry on the base face, an Evolve line on the Radiant face)"
            ]
        );
        // One face's mark and the other face's lasting text: that face's, as R2261001's Cry is.
        assert_eq!(
            params_failures(unmarked, "End of turn: Draw {n}.", "Cast on draw: Draw {n}."),
            [
                "x.params[0]: n: only the Radiant face's Cast on draw line reads {n}, so it is `read: \"castOnDraw\"` with `readOn: \"radiant\"`"
            ]
        );
        let tuned =
            r#"[{"key":"n","base":1,"radiant":1,"better":"up","tunedOn":"radiant","read":"graveyard"}]"#;
        assert_eq!(
            params_failures(
                tuned,
                "Cry: Draw a card.",
                "While this is in your graveyard: It costs ({n})."
            ),
            Vec::<String>::new()
        );
    }

    #[test]
    fn r1748001_deals_damage_marks_only_a_spell_or_field_spell_that_deals_damage() {
        let failures = |id: &str, value: Json| check_catalog(&with_field(id, "dealsDamage", value)).failures;
        assert_eq!(failures("core-035", Json::Bool(true)), Vec::<String>::new());
        assert_eq!(
            failures("core-006", Json::Bool(true)),
            ["catalog[\"core-006\"]: `dealsDamage`, but no face's text says \"damage\""]
        );
        assert_eq!(
            failures("core-002", Json::Bool(true)),
            [
                "catalog[\"core-002\"]: `dealsDamage` marks a Spell or a Field Spell, not a Unit",
                "catalog[\"core-002\"]: `dealsDamage`, but no face's text says \"damage\"",
            ]
        );
        assert_eq!(
            failures("core-035", Json::Bool(false)),
            ["catalog[\"core-035\"]: `dealsDamage` is `true` when present (got false)"]
        );
    }

    /// R8393001: the whole catalog marks every damage number a Spell's text writes, or keeps it printed for a
    /// reason, and each kept row names a Spell's declared number.
    #[test]
    fn r8393001_the_catalog_passes_and_each_kept_row_names_a_spells_number() {
        let catalog = shipped_catalog();
        let failures: Vec<String> = check_catalog(&catalog)
            .failures
            .into_iter()
            .filter(|failure| failure.contains("R8393001") || failure.contains("spellDamage"))
            .collect();
        assert_eq!(failures, Vec::<String>::new());
        for (id, key, reason) in SPELL_DAMAGE_PRINTED.iter().copied() {
            let Some(Json::Object(entry)) = catalog.get(id) else {
                panic!("{id} is in the catalog");
            };
            assert_eq!(entry.get("type").and_then(Json::as_str), Some("Spell"), "{id}");
            assert!(!reason.is_empty());
            let declared = match entry.get("params") {
                Some(Json::Array(params)) => params.iter().any(|param| {
                    param
                        .as_object()
                        .and_then(|p| p.get("key"))
                        .and_then(Json::as_str)
                        == Some(key)
                }),
                _ => false,
            };
            assert!(declared, "{id} declares {key}");
        }
        for id in SPELL_DAMAGE_UNNUMBERED.iter().copied() {
            let Some(Json::Object(entry)) = catalog.get(id) else {
                panic!("{id} is in the catalog");
            };
            assert_eq!(entry.get("type").and_then(Json::as_str), Some("Spell"), "{id}");
        }
    }

    /// R8393001: a damaging Spell that leaves a damage number unmarked fails, and so does one with no mark at
    /// all; the mark is a Spell's alone, of declared numbers.
    #[test]
    fn r8393001_an_unmarked_damage_number_fails() {
        let mut catalog = shipped_catalog();
        if let Some(Json::Object(entry)) = catalog.get_mut("core-035") {
            entry.shift_remove("spellDamage");
        }
        assert_eq!(
            check_catalog(&catalog).failures,
            [
                "catalog[\"core-035\"]: the text deals `{damage}` as damage, but `spellDamage` does not list it nor `SPELL_DAMAGE_PRINTED` keep it printed (R8393001)",
                "catalog[\"core-035\"]: a damaging Spell lists its damage numbers in `spellDamage`, keeps them printed in `SPELL_DAMAGE_PRINTED` or deals none (`SPELL_DAMAGE_UNNUMBERED`) (R8393001)",
            ]
        );
        let failures = |id: &str, value: Json| check_catalog(&with_field(id, "spellDamage", value)).failures;
        assert_eq!(
            failures("felinorsvshumans-072-2", Json::Array(vec![Json::from("damage")])),
            [
                "catalog[\"felinorsvshumans-072-2\"]: the text deals `{splash}` as damage, but `spellDamage` does not list it nor `SPELL_DAMAGE_PRINTED` keep it printed (R8393001)"
            ]
        );
        assert_eq!(
            failures("meditative-007", Json::Array(vec![Json::from("heal")])),
            ["catalog[\"meditative-007\"]: `spellDamage` marks a Spell, not a Field Spell"]
        );
        assert_eq!(
            failures(
                "core-035",
                Json::Array(vec![Json::from("damage"), Json::from("nope")])
            ),
            ["catalog[\"core-035\"]: `spellDamage` lists `nope`, which `params` does not declare"]
        );
        assert_eq!(
            failures("core-035", Json::Array(Vec::new()))
                .first()
                .map(String::as_str),
            Some("catalog[\"core-035\"]: `spellDamage` is a list of declared keys (got [])")
        );
        assert_eq!(
            failures("classicplus-012-2", Json::Array(vec![Json::from("amount")])),
            [
                "catalog[\"classicplus-012-2\"]: `spellDamage` lists `amount`, which `SPELL_DAMAGE_PRINTED` keeps printed"
            ]
        );
    }

    /// R8855001: "Improved by Spell Damage" and `spellDamage` come together on a card that is no Spell.
    #[test]
    fn r8855001_a_card_improved_by_spell_damage_marks_its_numbers() {
        const CRYSTAL: &str = "vainglorious-053";
        let marked = with_field(CRYSTAL, "spellDamage", Json::Array(vec![Json::from("damage")]));
        assert_eq!(check_catalog(&marked).failures, Vec::<String>::new());
        let mut bare = shipped_catalog();
        if let Some(Json::Object(entry)) = bare.get_mut(CRYSTAL) {
            entry.shift_remove("spellDamage");
        }
        assert_eq!(
            check_catalog(&bare).failures,
            [
                "catalog[\"vainglorious-053\"]: a card \"Improved by Spell Damage\" lists the numbers it raises in `spellDamage` (R8855001)"
            ]
        );
    }

    /// R8393001, R482: a Spell prints damage with digits only on an AI generated card.
    #[test]
    fn r8393001_a_literal_damage_number_fails() {
        let Some(Json::Object(base)) = shipped_catalog()["core-035"]
            .as_object()
            .and_then(|e| e.get("base"))
            .cloned()
        else {
            panic!("core-035 has a base face");
        };
        let mut face = base;
        face.insert(
            "text".to_string(),
            Json::from("Deal {damage} damage. Deal 2 damage to your hero."),
        );
        let failures = check_catalog(&with_field("core-035", "base", Json::Object(face))).failures;
        assert!(
            failures.contains(&"catalog[\"core-035\"]: a Spell writes its damage as a declared `{key}`, not digits (R482, R8393001)".to_string()),
            "{failures:?}"
        );
        assert!(!prints_literal_damage("Deal {damage} damage."));
        assert!(!prints_literal_damage("Deal {damage}X damage."));
        assert!(prints_literal_damage("Deal 1 damage to each hero."));
        assert_eq!(damage_keys("Deal {low} to {high} damage."), ["low", "high"]);
        assert_eq!(
            damage_keys("Deal {damage} damage and {extra} more damage, or heal {heal}."),
            ["damage", "extra"]
        );
        assert_eq!(damage_keys("Hit {missiles|time|times} damage"), ["missiles"]);
    }

    #[test]
    fn r1748002_uses_plague_marks_only_a_field_spell_that_names_plague_counters() {
        let failures = |id: &str| check_catalog(&with_field(id, "usesPlague", Json::Bool(true))).failures;
        assert_eq!(failures("classic-074"), Vec::<String>::new());
        assert_eq!(failures("classic-062"), Vec::<String>::new());
        assert_eq!(
            failures("core-006"),
            ["catalog[\"core-006\"]: `usesPlague`, but no face's text says \"Plague Counter\""]
        );
        assert_eq!(
            failures("classic-039"),
            ["catalog[\"classic-039\"]: `usesPlague` marks a Field Spell, not a Spell"]
        );
    }

    #[test]
    fn r1840000_catalog_check_admits_resource_data() {
        let resource = parse_object(
            r#"{"rarity":"Common","base":{"sellMin":1,"sellMax":3,"buy":3},"radiant":{"sellMin":10,"sellMax":20,"buy":20}}"#,
        );
        let catalog = with_field("core-t-coin", "resource", Json::Object(resource));
        assert_eq!(check_catalog(&catalog).failures, Vec::<String>::new());
        assert_eq!(
            check_catalog(&with_field("core-t-coin", "resourceTray", Json::Bool(true))).failures,
            ["catalog[\"core-t-coin\"]: unknown field(s) resourceTray"]
        );
    }

    #[test]
    fn count_loc_counts_code_above_the_tests_without_comments_blank_lines_or_use_declarations() {
        let source = r##"//! SPEC §8.1 #2 Speciesist.

use jackioh_engine::prelude::*;
use jackioh_engine::effects::{
    destroy,
    destroy_all,
};

pub const ID: &str = "core-002"; // the id
/* a block /* nested */ comment
   still a comment */
pub fn script() -> CardScripts {
    let url = "https://example.invalid"; // a `//` in a string is code
    let raw = r#"a "quoted" // string"#;
    let quote = '"';
    CardScripts::default()
}

#[cfg(test)]
mod tests {
    #[test]
    fn counted_never() {}
}
"##;
        assert_eq!(count_loc(source), 7);
    }

    #[test]
    fn r2050000_code_lines_with_uses_keeps_use_declarations_and_drops_comments_tests_and_blank_lines() {
        let source = "//! A module.\n\nuse crate::a::{\n    f,\n};\n\n/// It.\npub fn g() -> i32 {\n    f() // the call\n}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n}\n";
        assert_eq!(
            code_lines_with_uses(source),
            ["use crate::a::{", "f,", "};", "pub fn g() -> i32 {", "f()", "}"]
        );
        assert_eq!(code_lines(source), ["pub fn g() -> i32 {", "f()", "}"]);
    }

    #[test]
    fn r5302000_code_lines_with_uses_reads_past_a_cfg_test_item() {
        let reads = |source: &str| code_lines_with_uses(source);
        assert_eq!(
            reads("#[cfg(test)]\nmod helpers;\n\npub fn go() {\n    run()\n}\n"),
            ["pub fn go() {", "run()", "}"]
        );
        assert_eq!(
            reads("#[cfg(test)]\npub(crate) fn h() -> i32 {\n    1\n}\n\npub fn go() {}\n"),
            ["pub fn go() {}"]
        );
        assert_eq!(
            reads("#[cfg(test)]\npub(crate) fn h(\n    a: i32,\n) -> i32 {\n    a\n}\npub fn go() {}\n"),
            ["pub fn go() {}"]
        );
        assert_eq!(
            reads("#[cfg(test)]\nconst X: &[&str] = &[\n    \"a\",\n];\npub fn go() {}\n"),
            ["pub fn go() {}"]
        );
        assert_eq!(
            reads("#[cfg(test)]\n#[allow(dead_code)]\nmod x;\nfn a() {}\n"),
            ["fn a() {}"]
        );
        assert_eq!(reads("#[cfg(test)]\nfn h() {}\nfn a() {}\n"), ["fn a() {}"]);
        assert_eq!(
            reads("fn a() {}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n}\n"),
            ["fn a() {}"]
        );
        // An item broken before its value ends nowhere the search can see: the next item at the attribute's
        // indent stops it, and the production code after it is read.
        assert_eq!(
            reads(
                "#[cfg(test)]\npub const X: &str =\n    \"a\";\n\npub const N: usize = 5;\n\npub fn go() {\n    run()\n}\n"
            ),
            [
                "pub const X: &str =",
                "\"a\";",
                "pub const N: usize = 5;",
                "pub fn go() {",
                "run()",
                "}"
            ]
        );
        assert_eq!(
            reads(
                "fn f() {\n    #[cfg(test)]\n    let x = foo\n        .bar();\n    if a {\n        b();\n    }\n    c();\n}\n"
            ),
            [
                "fn f() {",
                "let x = foo",
                ".bar();",
                "if a {",
                "b();",
                "}",
                "c();",
                "}"
            ]
        );
        assert_eq!(
            reads("#[cfg(test)]\nmod t {\n    fn a() {}\n"),
            ["mod t {", "fn a() {}"]
        );
        let script = "#[cfg(test)]\nmod helpers;\npub fn go() {\n}\n";
        assert!(code_lines(script).is_empty());
        assert_eq!(count_loc(script), 0);
    }

    #[test]
    fn catalog_version_is_the_newest_patch() {
        let path = repo_root().join("crates/cards/patches/patches.json");
        assert_eq!(newest_version(&path).unwrap(), jackioh_cards::catalog_version());
    }

    /// One catalog entry's `loc` against SPEC §5 and SURFACE §7.5: every entry carries one, and one written
    /// since the newest shipped snapshot is its script's lines of code as `catalog loc` prints them,
    /// `counted`. A shipped `loc` is frozen: a refactor of its script leaves it as it is.
    fn loc_failure(
        id: &str,
        loc: Option<i32>,
        shipped: Option<Option<i32>>,
        counted: Option<usize>,
    ) -> Option<String> {
        let Some(loc) = loc else {
            return Some(format!("{id}: no `loc`"));
        };
        if shipped == Some(Some(loc)) {
            return None;
        }
        match counted {
            Some(counted) if usize::try_from(loc).ok() == Some(counted) => None,
            Some(counted) => Some(format!(
                "{id}: `loc` is {loc}, its script's lines of code {counted} (`cargo jackioh catalog loc`)"
            )),
            None => Some(format!(
                "{id}: no script under crates/cards/src/scripts/ has this `ID`"
            )),
        }
    }

    /// Every card script's lines of code (`count_loc`) by its `pub const ID`, read off
    /// `crates/cards/src/scripts/<set>/`.
    fn script_locs() -> IndexMap<String, usize> {
        let mut locs = IndexMap::new();
        let scripts = repo_root().join("crates/cards/src/scripts");
        for set in fs::read_dir(&scripts).expect("crates/cards/src/scripts reads") {
            let set = set.expect("a set directory").path();
            if !set.is_dir() {
                continue;
            }
            for file in fs::read_dir(&set).expect("a set directory reads") {
                let path = file.expect("a script").path();
                if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
                    continue;
                }
                let source = fs::read_to_string(&path).expect("a script reads");
                if let Some(id) = crate::classify::script_id(&source) {
                    let code = crate::card_lists::code_at(&path).expect("its code reads");
                    locs.insert(id, count_loc(&code.body));
                }
            }
        }
        locs
    }

    #[test]
    fn a_loc_written_since_the_newest_snapshot_is_its_scripts_count_and_a_shipped_one_is_frozen() {
        let wrong = |loc: i32, counted: usize| {
            Some(format!(
                "x-001: `loc` is {loc}, its script's lines of code {counted} (`cargo jackioh catalog loc`)"
            ))
        };
        assert_eq!(loc_failure("x-001", Some(7), None, Some(7)), None);
        assert_eq!(loc_failure("x-001", Some(8), None, Some(7)), wrong(8, 7));
        assert_eq!(
            loc_failure("x-001", None, None, Some(7)),
            Some("x-001: no `loc`".to_string())
        );
        assert_eq!(
            loc_failure("x-001", None, Some(Some(7)), Some(7)),
            Some("x-001: no `loc`".to_string())
        );
        assert_eq!(loc_failure("x-001", Some(10), Some(Some(10)), Some(23)), None);
        assert_eq!(
            loc_failure("x-001", Some(11), Some(Some(10)), Some(23)),
            wrong(11, 23)
        );
        assert_eq!(loc_failure("x-001", Some(23), Some(Some(10)), Some(23)), None);
        assert_eq!(loc_failure("x-001", Some(9), Some(None), Some(7)), wrong(9, 7));
        assert_eq!(
            loc_failure("x-001", Some(7), None, None),
            Some("x-001: no script under crates/cards/src/scripts/ has this `ID`".to_string())
        );
    }

    /// R8817001: the single-player sets are in no snapshot, so no `loc` of theirs is a frozen one.
    #[test]
    fn r8817001_a_held_sets_loc_follows_its_script_and_no_snapshot_carries_it() {
        let shipped = jackioh_cards::snapshot_defs_at(jackioh_cards::CATALOG_VERSION)
            .expect("the newest shipped catalog is carried");
        let locs = script_locs();
        let held: Vec<_> = jackioh_cards::CATALOG
            .iter()
            .filter(|(_, def)| def.set == SetName::InfiniteAssault)
            .collect();
        assert!(!held.is_empty(), "the Infinite Assault holds cards");
        for (id, def) in held {
            assert!(!shipped.contains_key(id), "{id}: a snapshot carries it");
            let loc = def.loc.and_then(|loc| usize::try_from(loc).ok());
            assert_eq!(loc, locs.get(id).copied(), "{id}: its script's count");
        }
    }

    #[test]
    fn every_catalog_entry_carries_a_loc_and_each_written_one_is_its_scripts_count() {
        let shipped = jackioh_cards::snapshot_defs_at(jackioh_cards::CATALOG_VERSION)
            .expect("the newest shipped catalog is carried");
        let locs = script_locs();
        for id in jackioh_cards::CATALOG.keys() {
            assert!(locs.contains_key(id), "{id}: its script was not read");
        }
        let failures: Vec<String> = jackioh_cards::CATALOG
            .iter()
            .filter_map(|(id, def)| {
                loc_failure(
                    id,
                    def.loc,
                    shipped.get(id).map(|old| old.loc),
                    locs.get(id).copied(),
                )
            })
            .collect();
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }
}
