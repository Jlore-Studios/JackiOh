//! R6368000: which format picks pair and the format a pair plays (`jackioh_shared::formats`, §9.9).

use indexmap::IndexSet;
use jackioh_engine::{Format, FormatPick, SetName};
use jackioh_shared::formats::{formats_pair, resolve_format};

/// Every pick: `all`, `random`, then each format in table order.
fn picks() -> Vec<FormatPick> {
    let mut picks = vec![FormatPick::All, FormatPick::Random];
    picks.extend(Format::ALL.iter().copied().map(FormatPick::Format));
    picks
}

fn pick(text: &str) -> FormatPick {
    serde_json::from_value(serde_json::json!(text)).unwrap_or_else(|error| panic!("{text}: {error}"))
}

#[test]
fn r6368000_formats_pair_answers_every_pair_of_picks() {
    let order = ["all", "random", "core", "classic", "meditative", "stinkyscape", "vainglorious"];
    let table: [[bool; 7]; 7] = [
        [true, false, false, false, false, false, false],
        [false, true, true, true, true, true, true],
        [false, true, true, false, false, false, false],
        [false, true, false, true, false, false, false],
        [false, true, false, false, true, false, false],
        [false, true, false, false, false, true, false],
        [false, true, false, false, false, false, true],
    ];
    assert_eq!(picks(), order.map(pick).to_vec(), "the table's order is every pick's");
    let mut answered = 0;
    for (row, a) in order.iter().enumerate() {
        for (column, b) in order.iter().enumerate() {
            let (a, b) = (pick(a), pick(b));
            assert_eq!(formats_pair(a, b), table[row][column], "{a:?} with {b:?}");
            assert_eq!(formats_pair(a, b), formats_pair(b, a), "{a:?} with {b:?} is symmetric");
            answered += 1;
        }
    }
    assert_eq!(answered, 49);
}

#[test]
fn r10232000_the_vainglorious_format_holds_the_two_vainglorious_sets_alone_and_is_the_tables_last() {
    let vainglorious = [SetName::Vainglorious, SetName::VaingloriousPlus];
    assert_eq!(Format::Vainglorious.sets(), vainglorious);
    assert_eq!(Format::Vainglorious.row().name, "Vainglorious");
    assert_eq!(Format::Vainglorious.newest_set(), Some(SetName::VaingloriousPlus));
    assert_eq!(Format::ALL.last(), Some(&Format::Vainglorious));
    assert_eq!(pick("vainglorious"), FormatPick::Format(Format::Vainglorious));
}

#[test]
fn r6368000_resolve_format_plays_the_format_a_pair_agrees_on_and_none_for_one_that_does_not_pair() {
    for a in picks() {
        for b in picks() {
            let resolved = resolve_format(a, b, "r6368000:resolve");
            if !formats_pair(a, b) {
                assert_eq!(resolved, None, "{a:?} with {b:?}");
                continue;
            }
            let expected = match (a, b) {
                (FormatPick::All, FormatPick::All) => Some(FormatPick::All),
                (FormatPick::Format(format), _) | (_, FormatPick::Format(format)) => {
                    Some(FormatPick::Format(format))
                }
                _ => resolved.filter(|played| matches!(played, FormatPick::Format(_))),
            };
            assert!(resolved.is_some(), "{a:?} with {b:?} pairs but plays nothing");
            assert_eq!(resolved, expected, "{a:?} with {b:?}");
            assert_eq!(resolved, resolve_format(b, a, "r6368000:resolve"), "{a:?} with {b:?}");
        }
    }
    let stinkyscape = FormatPick::Format(Format::Stinkyscape);
    assert_eq!(resolve_format(stinkyscape, FormatPick::Random, "any"), Some(stinkyscape));
    assert_eq!(resolve_format(FormatPick::All, FormatPick::Random, "any"), None);
    assert_eq!(
        resolve_format(FormatPick::Format(Format::Core), FormatPick::Format(Format::Classic), "any"),
        None
    );
}

#[test]
fn r6368000_two_random_picks_reach_every_format_over_seeds_the_same_for_the_same_seed_and_never_all() {
    let mut reached: IndexSet<Format> = IndexSet::new();
    for n in 0..200 {
        let seed = format!("r6368000:random:{n}");
        let played = resolve_format(FormatPick::Random, FormatPick::Random, &seed);
        let Some(FormatPick::Format(format)) = played else {
            panic!("{seed}: two random picks played {played:?}");
        };
        reached.insert(format);
        for _ in 0..3 {
            assert_eq!(resolve_format(FormatPick::Random, FormatPick::Random, &seed), played, "{seed}");
        }
    }
    let every: IndexSet<Format> = Format::ALL.iter().copied().collect();
    assert_eq!(reached.len(), every.len(), "reached {reached:?}");
    assert!(reached.iter().all(|format| every.contains(format)));
    let seed = "r6368000:stream";
    let drawn = jackioh_engine::Rng::new(&format!("{seed}:format"), 0).pick(Format::ALL).copied();
    assert_eq!(resolve_format(FormatPick::Random, FormatPick::Random, seed), drawn.map(FormatPick::Format));
}
