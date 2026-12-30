//! Issue #10343's card data: the wear-out keywords (R10343001), the printed caps (R10343000) and the numbers no
//! card's own test pins.

use jackioh_cards::card_def;
use jackioh_engine::testkit::*;

const P1: PlayerId = PlayerId::P1;

/// The Field Spells whose only work is an Activate.
const DURABLE: [&str; 11] = [
    "core-059",
    "classic-020",
    "classic-078",
    "classic-081",
    "classicplus-060",
    "classicplus-078",
    "meditative-044",
    "stinkyscapeplus-057",
    "vainglorious-170",
    "vainglorious-201",
    "vainglorious-202",
];

/// The Field Spells that work without one.
const BRITTLE: [&str; 15] = [
    "core-033",
    "classic-058",
    "meditative-009",
    "meditative-010",
    "meditative-011",
    "meditative-038",
    "meditative-054",
    "stinkyscape-125",
    "traininggrounds-019",
    "traininggrounds-020",
    "stinkyscapeplus-128",
    "stinkyscapeplus-129",
    "stinkyscapeplus-130",
    "stinkyscapeplus-131",
    "felinorsvshumans-164",
];

/// The numbers of `kind` the two faces print.
fn printed(id: &str, kind: KeywordKind) -> [Option<i32>; 2] {
    let def = card_def(id);
    [&def.base, &def.radiant].map(|face| {
        face.keywords.iter().find(|keyword| keyword.kind() == kind).map(|keyword| match keyword {
            Keyword::Durability { n, .. } | Keyword::Brittle { n, .. } => *n,
            other => panic!("{id} prints {other:?}"),
        })
    })
}

fn param_of(id: &str, key: &str) -> Option<(i32, i32)> {
    card_def(id)
        .params
        .unwrap_or_default()
        .into_iter()
        .find(|param| param.key == key)
        .map(|param| (param.base, param.radiant))
}

#[test]
fn r10343001_each_listed_field_spell_wears_out_by_its_activates_or_by_its_turns() {
    jackioh_cards::register_all();
    for id in DURABLE {
        assert_eq!(printed(id, KeywordKind::Durability), [Some(3), Some(4)], "{id}");
        assert_eq!(printed(id, KeywordKind::Brittle), [None; 2], "{id}");
    }
    for id in BRITTLE {
        assert_eq!(printed(id, KeywordKind::Brittle), [Some(3), Some(5)], "{id}");
        assert_eq!(printed(id, KeywordKind::Durability), [None; 2], "{id}");
        let def = card_def(id);
        for face in [&def.base, &def.radiant] {
            assert!(
                face.keywords.iter().all(|keyword| keyword.kind() != KeywordKind::Indestructible),
                "{id} at Brittle 0 must be destroyed (R46)"
            );
        }
    }
}

#[test]
fn r10343001_double_header_leaves_at_its_third_tick() {
    jackioh_cards::register_all();
    let mut s = scenario(json!({
        "p1": { "backrow": [{ "def": "meditative-011", "faceUp": true }], "library": ["15", "15", "15", "15", "15"] },
        "p2": { "library": ["15", "15", "15", "15", "15"] },
    }));
    let header = s.card("meditative-011").clone();
    for tick in 1..=3 {
        s.expect_in_zone(&header, "field");
        s.end_turn();
        s.end_turn();
        assert_eq!(s.backrow(P1, 1).is_some(), tick < 3, "tick {tick}");
    }
    s.expect_in_zone(&header, "graveyard");
}

#[test]
fn r10343001_cn_jade_well_leaves_after_its_third_activate() {
    jackioh_cards::register_all();
    let mut s = scenario(json!({
        "p1": { "backrow": [{ "def": "meditative-044", "faceUp": true }], "library": ["15", "15", "15", "15", "15"] },
        "p2": { "library": ["15", "15", "15", "15", "15"] },
    }));
    for used in 1..=3 {
        s.activate("meditative-044", json!({}));
        assert_eq!(s.backrow(P1, 1).is_some(), used < 3, "Activate {used}");
        if used < 3 {
            s.end_turn();
            s.end_turn();
        }
    }
}

#[test]
fn r10343000_the_cards_that_print_a_cap_print_5() {
    jackioh_cards::register_all();
    for id in ["stinkyscape-012-3", "stinkyscapeplusplus-t-heavy-water", "vainglorious-059"] {
        assert_eq!(param_of(id, "costLimit"), Some((5, 5)), "{id}");
    }
    assert!(card_def("core-031").base.text.contains("(5)"));
}

#[test]
fn issue_10343_the_new_numbers() {
    jackioh_cards::register_all();
    for (id, key, want) in [
        ("vainglorious-010", "percent", (60, 60)),
        ("vainglorious-020", "heal", (1, 3)),
        ("vainglorious-026", "crit", (35, 80)),
        ("vainglorious-087", "reforgers", (1, 1)),
        ("vainglorious-154", "seeds", (3, 3)),
        ("classicplus-065", "grapes", (2, 2)),
        ("classicplus-066", "grapes", (5, 5)),
        ("stinkyscape-155", "resources", (4, 4)),
        ("core-039", "overload", (3, 3)),
    ] {
        assert_eq!(param_of(id, key), Some(want), "{id} {key}");
    }
}

#[test]
fn issue_10343_the_new_costs() {
    jackioh_cards::register_all();
    for (id, cost) in [
        ("core-039", 0),
        ("classic-009", 4),
        ("classicplus-002", 5),
        ("classicplus-037", 3),
        ("classicplus-052", 4),
        ("meditative-004", 4),
        ("meditative-034", 5),
        ("meditative-098", 0),
        ("stinkyscape-044", 4),
        ("stinkyscape-126", 4),
        ("traininggrounds-057", 2),
        ("stinkyscapeplus-082", 2),
        ("stinkyscapeplus-095", 5),
        ("stinkyscapeplus-132", 4),
        ("stinkyscapeplus-166", 4),
        ("felinorsvshumans-147", 1),
        ("stinkyscapeplusplus-008", 5),
        ("vainglorious-008", 3),
        ("vainglorious-023", 5),
        ("vainglorious-055", 5),
        ("vainglorious-139", 5),
        ("vainglorious-177", 5),
        ("vainglorious-178", 2),
        ("vainglorious-187", 25),
        ("vainglorious-194", 2),
        ("vainglorious-197", 2),
        ("vainglorious-213", 5),
    ] {
        assert_eq!(card_def(id).cost, CardCost::Fixed(cost), "{id}");
    }
}
