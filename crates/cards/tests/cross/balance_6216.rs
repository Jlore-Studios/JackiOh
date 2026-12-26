//! Issue #6216's card data (R6216000): the costs, stats, keywords, numbers and prices no script reads.

use jackioh_cards::card_def;
use jackioh_engine::testkit::*;

fn stats(id: &str) -> [Option<i32>; 4] {
    let def = card_def(id);
    [def.base.attack, def.base.health, def.radiant.attack, def.radiant.health]
}

fn both_print(id: &str, kind: KeywordKind) -> bool {
    let def = card_def(id);
    [&def.base, &def.radiant].iter().all(|face| face.keywords.iter().any(|keyword| keyword.kind() == kind))
}

/// `key`'s base and Radiant numbers.
fn param_of(id: &str, key: &str) -> Option<(i32, i32)> {
    card_def(id)
        .params
        .unwrap_or_default()
        .into_iter()
        .find(|param| param.key == key)
        .map(|param| (param.base, param.radiant))
}

#[test]
fn r6216000_the_new_costs() {
    jackioh_cards::register_all();
    for (id, cost) in [
        ("felinorsvshumans-176", 2),
        ("felinorsvshumans-156", 1),
        ("felinorsvshumans-174", 2),
        ("stinkyscapeplus-017", 4),
        ("stinkyscapeplus-018", 4),
    ] {
        assert_eq!(card_def(id).cost, CardCost::Fixed(cost), "{id}");
    }
}

#[test]
fn r6216000_the_new_stats() {
    jackioh_cards::register_all();
    for (id, want) in [("stinkyscape-077", [2, 3, 4, 6]), ("felinorsvshumans-174", [2, 6, 4, 12])] {
        assert_eq!(stats(id), want.map(Some), "{id}");
    }
}

#[test]
fn r6216000_the_new_keywords() {
    jackioh_cards::register_all();
    // Yuma gains Ranged, keeping Flying.
    assert!(both_print("stinkyscape-077", KeywordKind::Ranged));
    assert!(both_print("stinkyscape-077", KeywordKind::Flying));
    // Mana Well is Tradable.
    assert!(both_print("core-006", KeywordKind::Tradable));
}

#[test]
fn r6216000_the_new_numbers() {
    jackioh_cards::register_all();
    // Human Golem's aura is +4/+4 (Radiant +8/+8).
    assert_eq!(param_of("felinorsvshumans-100-2", "buff"), Some((4, 8)));
    // The Overloads R6216001 and R6216002 pay; Smoothie has printed none since issue #9280.
    assert_eq!(param_of("felinorsvshumans-176", "mana"), Some((2, 2)));
    assert_eq!(param_of("stinkyscapeplus-017", "mana"), None);
    assert_eq!(param_of("stinkyscapeplus-018", "mana"), Some((2, 2)));
}

#[test]
fn r6216000_the_waters_sell_over_a_range() {
    jackioh_cards::register_all();
    for (id, base, radiant) in [
        ("stinkyscapeplusplus-t-water", (6, 8, 7), (12, 16, 14)),
        ("stinkyscapeplusplus-t-heavy-water", (9, 13, 11), (18, 26, 22)),
    ] {
        let resource = card_def(id).resource.expect("a Resource");
        assert_eq!((resource.base.sell_min, resource.base.sell_max, resource.base.buy), base, "{id}");
        assert_eq!(
            (resource.radiant.sell_min, resource.radiant.sell_max, resource.radiant.buy),
            radiant,
            "{id} Radiant"
        );
    }
}
