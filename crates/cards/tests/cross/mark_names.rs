//! R5519000: a card of a series of marks is named `<Name> mk<N>`, a lowercase `mk` and a numeral with no
//! space, every card of the series its mark included (S+ #14 Hull Repairer mk1 beside #15 Hull Repairer
//! mk2); the texts that name one, and its Chinese name and texts, write the mark the same way (issue #5519).

use indexmap::IndexSet;
use jackioh_cards::{CATALOG, chinese_json};

use super::sidecar;

/// Whether `c` joins the word before it: an ASCII letter or digit. A Han character does not, so the
/// `v3` of a Chinese name, written straight after it (光束炮v3), starts a word.
fn joins(c: char) -> bool {
    c.is_ascii_alphanumeric()
}

/// Every mark in `text` not written `mk<N>`, as it is written: `v3`, `Mk1`, `MK2`, `Mk.II`, `mk 2`,
/// `mk.2`, `Mark 1`. A version (`v0.6.1`) is no mark, nor a `v` inside a word (Shockwave447, 1v1).
fn odd_marks(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let at = |i: usize| chars.get(i).copied();
    let digits_from = |mut i: usize| {
        while at(i).is_some_and(|c| c.is_ascii_digit()) {
            i += 1;
        }
        i
    };
    let shown = |i: usize| chars[i..chars.len().min(i + 6)].iter().collect::<String>();
    let mut odd = Vec::new();
    for i in 0..chars.len() {
        if i > 0 && joins(chars[i - 1]) {
            continue;
        }
        let lower: String = chars[i..chars.len().min(i + 5)]
            .iter()
            .collect::<String>()
            .to_lowercase();
        if lower.starts_with("mk") {
            let next = at(i + 2);
            let spaced = next == Some(' ') && at(i + 3).is_some_and(|c| c.is_ascii_digit());
            if next.is_some_and(|c| c.is_ascii_digit() || c == '.') || spaced {
                let end = digits_from(i + 2);
                let lowercase = chars[i] == 'm' && chars[i + 1] == 'k';
                // A full stop that ends the sentence ("… a Paragon mk1.") is no part of the mark.
                let dotted = at(end) == Some('.') && at(end + 1).is_some_and(joins);
                if !lowercase || end == i + 2 || dotted {
                    odd.push(shown(i));
                }
            }
        } else if lower.starts_with("mark ") && at(i + 5).is_some_and(|c| c.is_ascii_digit()) {
            odd.push(shown(i));
        } else if matches!(chars[i], 'v' | 'V') && at(i + 1).is_some_and(|c| c.is_ascii_digit()) {
            let end = digits_from(i + 1);
            let version = at(end) == Some('.') && at(end + 1).is_some_and(|c| c.is_ascii_digit());
            let word_ends = at(end).is_none_or(|c| !joins(c) || c == 's');
            if word_ends && !version {
                odd.push(shown(i));
            }
        }
    }
    odd
}

/// The name a marked name is a mark of, `Hull Repairer` for `Hull Repairer mk2` (船体修复器 for
/// 船体修复器mk2), or `None` for a name that ends in no mark.
fn stem_of(name: &str) -> Option<&str> {
    let digits = name.trim_end_matches(|c: char| c.is_ascii_digit());
    let stem = digits.strip_suffix("mk")?;
    (digits.len() < name.len() && !stem.is_empty()).then_some(stem.trim_end())
}

/// The cards whose name is the stem of another card's marked name, the first of a series left unmarked.
fn unmarked_stems<'a>(names: impl Iterator<Item = (&'a str, &'a str)>) -> Vec<String> {
    let names: Vec<(&str, &str)> = names.collect();
    let stems: IndexSet<&str> = names.iter().filter_map(|(_, name)| stem_of(name)).collect();
    names
        .iter()
        .filter(|(_, name)| stems.contains(name))
        .map(|(id, name)| format!("{id} {name:?}"))
        .collect()
}

/// The Chinese sidecar's names and faces, by id.
fn chinese() -> Vec<(String, String, Vec<String>)> {
    sidecar(chinese_json(), "chinese.json")
        .into_iter()
        .map(|(id, entry)| {
            let text = |key: &str| {
                entry
                    .get(key)
                    .and_then(|value| value.as_str())
                    .map(str::to_string)
            };
            let name = text("name").unwrap_or_default();
            let faces = ["base", "radiant"].into_iter().filter_map(text).collect();
            (id, name, faces)
        })
        .collect()
}

#[test]
fn r5519000_the_check_refuses_each_old_spelling_of_a_mark_and_passes_a_name_that_holds_none() {
    for odd in [
        "Beam v3",
        "Paragon Mk1",
        "Heavy Lifter Mk.II",
        "Hull Repairer MK2",
        "Miner mk 2",
        "Flak mk.2",
        "Flak mk1.2",
        "Probe Mark 1",
        "光束炮v3",
        "典范Mk1",
        "重型举升机Mk.II",
        "Add 2 Scanning Probe Mk1s to your hand.",
    ] {
        assert!(
            !odd_marks(odd).is_empty(),
            "{odd:?} spells a mark otherwise than mk<N>"
        );
    }
    for fine in [
        "Beam mk3",
        "Hull Repairer mk1",
        "Add 2 Scanning Probe mk1s to your hand.",
        "Summon a Paragon mk1.",
        "光束炮mk3",
        "Shockwave447",
        "1v1 Terminus",
        "Drone Core IX",
        "Paragon-X",
        "through v0.6.5b",
    ] {
        assert_eq!(
            odd_marks(fine),
            Vec::<String>::new(),
            "{fine:?} holds no odd mark"
        );
    }
    assert_eq!(stem_of("Hull Repairer mk2"), Some("Hull Repairer"));
    assert_eq!(stem_of("船体修复器mk2"), Some("船体修复器"));
    assert_eq!(stem_of("Hull Repairer"), None);
    assert_eq!(stem_of("mk2"), None);
    let line = [("a", "Hull Repairer"), ("b", "Hull Repairer mk2")];
    assert_eq!(
        unmarked_stems(line.into_iter()),
        vec!["a \"Hull Repairer\"".to_string()]
    );
}

#[test]
fn r5519000_every_card_name_and_text_writes_a_mark_as_mk_n() {
    let mut odd = Vec::new();
    for def in CATALOG.values() {
        let marks = odd_marks(&def.name);
        if !marks.is_empty() {
            odd.push(format!("{} name {:?}: {marks:?}", def.id, def.name));
        }
        for (face, text) in [("base", &def.base.text), ("radiant", &def.radiant.text)] {
            let marks = odd_marks(text);
            if !marks.is_empty() {
                odd.push(format!("{} {face} text: {marks:?}", def.id));
            }
        }
    }
    assert_eq!(
        odd,
        Vec::<String>::new(),
        "marks written otherwise than `mk<N>` (R5519000)"
    );
}

#[test]
fn r5519000_no_card_of_a_series_of_marks_goes_unmarked() {
    let names = CATALOG.values().map(|def| (def.id.as_str(), def.name.as_str()));
    assert_eq!(
        unmarked_stems(names),
        Vec::<String>::new(),
        "a card named as another's stem, beside its marks: name it `<Name> mk1` (R5519000)"
    );
    assert_eq!(
        CATALOG.get("stinkyscapeplus-014").map(|def| def.name.as_str()),
        Some("Hull Repairer mk1"),
        "S+ #14, the first of the Hull Repairers"
    );
}

#[test]
fn r5519000_every_chinese_name_and_text_writes_a_mark_as_mk_n() {
    let entries = chinese();
    let mut odd = Vec::new();
    for (id, name, faces) in &entries {
        for text in std::iter::once(name).chain(faces) {
            let marks = odd_marks(text);
            if !marks.is_empty() {
                odd.push(format!("{id} {text:?}: {marks:?}"));
            }
        }
    }
    assert_eq!(
        odd,
        Vec::<String>::new(),
        "Chinese marks written otherwise than `mk<N>` (R5519000)"
    );
    let names = entries.iter().map(|(id, name, _)| (id.as_str(), name.as_str()));
    assert_eq!(
        unmarked_stems(names),
        Vec::<String>::new(),
        "a Chinese name left without its mark"
    );
}
