//! Issue #5691's card data no script reads, held to the catalog (R5691005); the scripts hold their own
//! tests (R5691000 to R5691004, R5691006 to R5691009).

use jackioh_cards::card_def;
use jackioh_engine::testkit::*;

/// A declared number, base and Radiant.
fn number(id: &str, key: &str) -> (i32, i32) {
    let def = card_def(id);
    let found = def
        .params
        .as_ref()
        .and_then(|params| params.iter().find(|param| param.key == key))
        .unwrap_or_else(|| panic!("{id} declares {key}"));
    (found.base, found.radiant)
}

/// Both faces' Attack and Health.
fn stats(id: &str) -> [Option<i32>; 4] {
    let def = card_def(id);
    [
        def.base.attack,
        def.base.health,
        def.radiant.attack,
        def.radiant.health,
    ]
}

/// The face's printed number of a numbered keyword, if it prints it.
fn numbered(face: &CardFace, kind: KeywordKind) -> Option<i32> {
    face.keywords
        .iter()
        .find(|keyword| keyword.kind() == kind)
        .map(|keyword| match keyword {
            Keyword::Armor { n } | Keyword::Lucky { n } => *n,
            _ => 0,
        })
}

/// Whether both faces print `kind`.
fn both_print(id: &str, kind: KeywordKind) -> bool {
    let def = card_def(id);
    [&def.base, &def.radiant]
        .iter()
        .all(|face| face.keywords.iter().any(|keyword| keyword.kind() == kind))
}

#[test]
fn r5691005_the_new_costs() {
    jackioh_cards::register_all();
    for (id, cost) in [
        ("felinorsvshumans-109", 4),
        ("felinorsvshumans-018", 3),
        ("felinorsvshumans-050", 3),
        ("felinorsvshumans-170", 2),
        ("felinorsvshumans-189", 3),
        ("traininggrounds-037", 1),
        ("stinkyscapeplus-038", 1),
        ("core-090", 0),
    ] {
        assert_eq!(card_def(id).cost, CardCost::Fixed(cost), "{id}");
    }
}

#[test]
fn r5691005_the_new_stats() {
    jackioh_cards::register_all();
    for (id, stat) in [
        ("stinkyscapeplus-124", [3, 9, 6, 18]),
        ("meditativeplus-010", [2, 1, 4, 2]),
        ("stinkyscapeplus-122", [2, 7, 4, 14]),
        ("stinkyscapeplus-125", [5, 15, 10, 30]),
        ("felinorsvshumans-108", [6, 8, 12, 16]),
        ("traininggrounds-038", [4, 10, 8, 20]),
        ("stinkyscapeplus-038", [0, 2, 0, 4]),
        ("stinkyscapeplus-165", [3, 9, 6, 18]),
        ("stinkyscapeplus-015", [1, 8, 2, 16]),
    ] {
        assert_eq!(stats(id), stat.map(Some), "{id}");
    }
}

#[test]
fn r5691005_the_new_numbers() {
    jackioh_cards::register_all();
    assert_eq!(number("stinkyscapeplus-122", "heal"), (2, 4), "Quad");
    assert_eq!(number("stinkyscapeplus-122", "damage"), (2, 4), "Quad");
    assert_eq!(number("stinkyscapeplus-125", "damage"), (10, 20), "Omura");
    assert_eq!(number("stinkyscape-003", "damage"), (12, 12), "Meteor");
    assert_eq!(number("stinkyscapeplus-038", "damage2"), (1, 2), "Arc");
    assert_eq!(number("meditative-065", "keywords"), (4, 8), "Keymaster Keenus");
    assert_eq!(
        number("felinorsvshumans-018", "mana"),
        (3, 3),
        "Villa-D Moneybags' Overload"
    );
    assert_eq!(number("stinkyscape-086", "weapons"), (5, 5), "Prototype-X2");
}

#[test]
fn r5691005_sei_and_omura_print_their_lower_armor() {
    jackioh_cards::register_all();
    for (id, armor) in [("stinkyscapeplus-124", (2, 4)), ("stinkyscapeplus-125", (5, 10))] {
        let def = card_def(id);
        let printed = (
            numbered(&def.base, KeywordKind::Armor),
            numbered(&def.radiant, KeywordKind::Armor),
        );
        assert_eq!(printed, (Some(armor.0), Some(armor.1)), "{id}");
    }
}

#[test]
fn r5691005_the_new_keywords() {
    jackioh_cards::register_all();
    for (id, kind) in [
        ("traininggrounds-038", KeywordKind::Taunt),
        ("classicplus-041", KeywordKind::Tradable),
        ("classicplus-018", KeywordKind::Tradable),
        ("felinorsvshumans-172", KeywordKind::DivineShield),
        ("stinkyscape-074", KeywordKind::Evasive),
    ] {
        assert!(both_print(id, kind), "{id}: {kind:?}");
    }
}

#[test]
fn r5691005_r1352_jayaad_shawarma_law_and_horizon_breaker_are_rarer() {
    jackioh_cards::register_all();
    assert_eq!(card_def("stinkyscapeplus-061").rarity, Rarity::Legendary);
    assert_eq!(
        card_def("stinkyscapeplus-061-1").printed_rarity,
        Some(PrintedRarity::Legendary)
    );
    assert_eq!(card_def("stinkyscapeplus-156").rarity, Rarity::Mythic);
}

#[test]
fn r5691005_exotic_jelly_bean_is_renamed_and_sweet_essence_is_no_jelly_bean() {
    jackioh_cards::register_all();
    assert_eq!(card_def("stinkyscapeplus-069").name, "Exotic Jelly Bean");
    assert_eq!(card_def("stinkyscapeplus-069-1").tags, vec![Tag::Token]);
}
