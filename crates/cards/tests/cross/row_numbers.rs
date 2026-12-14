//! R6216000: a §8 row's Base effect cell prints the numbers its card prints. A balance patch that moves a
//! param (Human Golem's `buff`, 5 to 4) leaves the spec's effect cell on the old number unless something
//! compares the two; `catalog.rs` holds a row's name, cost, stats and tags, `radiant_stats.rs` the spec
//! against itself, and `aura_label.rs` the word "Aura:". This holds every integer of the base face's filled
//! text (`fill_params`) to the cell: as digits, as a number word, or as a `{key}` placeholder whose param
//! holds it. Base faces only: Radiant cells are written as differences ("Same", "3 of each").
//!
//! A row that says the same thing in other words is listed in `PARAPHRASED` with its reason.

use std::collections::BTreeSet;

use jackioh_engine::{FaceKind, fill_params, fill_text};

use super::aura_label::section_eight_rows;
use super::radiant_stats::{CATALOG_NOTE, TABLE_HEADER};

/// Rows whose Base effect cell words a number its card prints as a digit, each with why.
const PARAPHRASED: &[(&str, &str)] = &[
    ("core-099", "\"Discover a Unit, then Discover another\" for \"Discover 2 Units\""),
    ("classic-079", "\"(1) or more\" for \"more than (0)\""),
    ("meditative-008", "\"6 to 9\" for the climb's steps 6, 7, 8 and 9"),
    ("stinkyscape-137-3", "\"damage equal to your Starship's Attack\" for \"1× your Starship's Attack\""),
    ("stinkyscapeplusplus-042", "the cell lists the five years in order, the card numbers them (\"Year 4\")"),
];

/// The value a number word stands for in a cell.
fn word_value(word: &str) -> Option<u32> {
    Some(match word.to_ascii_lowercase().as_str() {
        "a" | "an" | "one" | "another" | "additional" => 1,
        "two" | "twice" | "double" | "doubled" | "halved" => 2,
        "three" => 3,
        "four" => 4,
        "five" => 5,
        "six" => 6,
        "seven" => 7,
        "eight" => 8,
        "nine" => 9,
        "ten" => 10,
        _ => return None,
    })
}

/// Every whole digit run of `text` (`10` is ten, not one and zero).
fn integers(text: &str) -> BTreeSet<u32> {
    let mut found = BTreeSet::new();
    let mut digits = String::new();
    for c in text.chars().chain(std::iter::once(' ')) {
        if c.is_ascii_digit() {
            digits.push(c);
        } else if !digits.is_empty() {
            if let Ok(number) = digits.parse() {
                found.insert(number);
            }
            digits.clear();
        }
    }
    found
}

/// `text` without its `{key|one|many}` placeholders: the noun's form carries that count ("1 card" is
/// printed "card", "{n} cards" is not), so the card's text needs no digit for it.
fn without_word_placeholders(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open..];
        match after.find('}') {
            Some(close) if after[..close].contains('|') => rest = &after[close + 1..],
            _ => {
                out.push('{');
                rest = &after[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Every number a Base effect cell prints: digit runs, number words, and `{key}` placeholders as their
/// param's base value (the spec escapes the bars of a `{key|one|many}` one as `\|`).
fn printed_numbers(cell: &str, def: &jackioh_engine::CardDef) -> BTreeSet<u32> {
    let filled = fill_text(&cell.replace("\\|", "|"), def, FaceKind::Base, None);
    let mut found = integers(&filled);
    found.extend(
        filled
            .split(|c: char| !c.is_ascii_alphabetic())
            .filter(|word| !word.is_empty())
            .filter_map(word_value),
    );
    found
}

/// Rows of `note`'s §8 tables whose Base effect cell lacks a number its card's filled base text prints
/// (`<id>: …`), and rows naming no catalog entry. `paraphrased` rows are left out.
fn section_eight_number_mismatches(note: &str, paraphrased: &[(&str, &str)]) -> Vec<String> {
    let (rows, mut problems) = section_eight_rows(note);
    for (id, def, base) in rows {
        if base == "—" || paraphrased.iter().any(|(listed, _)| *listed == id) {
            continue;
        }
        let mut plain = def.clone();
        plain.base.text = without_word_placeholders(&def.base.text);
        let wanted = integers(&fill_params(&plain, FaceKind::Base, None));
        let printed = printed_numbers(&base, def);
        let missing: Vec<String> =
            wanted.iter().filter(|n| !printed.contains(n)).map(u32::to_string).collect();
        if !missing.is_empty() {
            problems.push(format!(
                "{id}: the catalog's base text prints {} that its §8 row's Base effect cell does not (\"{base}\")",
                missing.join(", ")
            ));
        }
    }
    problems
}

#[test]
fn r6216000_every_section_eight_base_cell_prints_its_cards_numbers() {
    let problems = section_eight_number_mismatches(CATALOG_NOTE, PARAPHRASED);
    assert!(
        problems.is_empty(),
        "§8 rows whose Base effect cell lacks a number catalog.json prints:\n{}",
        problems.join("\n")
    );
}

#[test]
fn r6216000_a_human_golem_row_left_at_five_fails_the_number_check() {
    let row =
        CATALOG_NOTE.lines().find(|line| line.starts_with("| 100.2 |")).expect("§8.14 has Human Golem's row");
    let cells: Vec<&str> = row.trim_matches('|').split(" | ").map(str::trim).collect();
    let base = cells[6];
    assert!(base.contains("+4/+4"), "the row prints the aura as +4/+4: {base}");
    let old = row.replacen(base, &base.replacen("+4/+4", "+5/+5", 1), 1);
    assert_ne!(old, row);
    let problems = section_eight_number_mismatches(&format!("{TABLE_HEADER}\n| --- |\n{old}"), PARAPHRASED);
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(problems[0].starts_with("felinorsvshumans-100-2: "), "{problems:?}");
}

#[test]
fn r6216000_every_paraphrased_row_still_needs_its_entry() {
    let problems = section_eight_number_mismatches(CATALOG_NOTE, &[]);
    let mut unneeded = Vec::new();
    for (id, reason) in PARAPHRASED {
        if !problems.iter().any(|problem| problem.starts_with(&format!("{id}: "))) {
            unneeded.push(format!("{id} is in PARAPHRASED ({reason}) but its row prints its card's numbers"));
        }
    }
    assert!(unneeded.is_empty(), "R6216000: every listed row still differs:\n{}", unneeded.join("\n"));
}
