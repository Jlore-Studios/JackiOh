//! Issue #5888's card data (R5888009): the costs, stats and keywords no script reads.

use jackioh_cards::card_def;
use jackioh_engine::testkit::*;

fn stats(id: &str) -> [Option<i32>; 4] {
    let def = card_def(id);
    [def.base.attack, def.base.health, def.radiant.attack, def.radiant.health]
}

fn armor(face: &CardFace) -> Option<i32> {
    face.keywords.iter().find_map(|keyword| match keyword {
        Keyword::Armor { n } => Some(*n),
        _ => None,
    })
}

fn both_print(id: &str, kind: KeywordKind) -> bool {
    let def = card_def(id);
    [&def.base, &def.radiant].iter().all(|face| face.keywords.iter().any(|keyword| keyword.kind() == kind))
}

fn neither_prints(id: &str, kind: KeywordKind) -> bool {
    let def = card_def(id);
    [&def.base, &def.radiant].iter().all(|face| !face.keywords.iter().any(|keyword| keyword.kind() == kind))
}

#[test]
fn r5888009_the_new_costs() {
    jackioh_cards::register_all();
    for (id, cost) in [
        ("stinkyscape-067", 0),
        ("felinorsvshumans-058", 4),
        ("stinkyscapeplus-089", 4),
        ("stinkyscapeplus-082", 2),
        ("stinkyscape-159", 2),
    ] {
        assert_eq!(card_def(id).cost, CardCost::Fixed(cost), "{id}");
    }
}

#[test]
fn r5888009_the_new_stats() {
    jackioh_cards::register_all();
    for (id, want) in [
        // Foreshadow was 30/30 (60/60) until Vainglorious Balance Changes IV (issue #9131).
        ("stinkyscapeplus-072", [10, 10, 20, 20]),
        ("stinkyscape-067", [0, 1, 0, 2]),
        ("stinkyscapeplus-113", [7, 3, 14, 6]),
        ("felinorsvshumans-014", [6, 2, 12, 4]),
        ("felinorsvshumans-185", [3, 15, 6, 30]),
    ] {
        assert_eq!(stats(id), want.map(Some), "{id}");
    }
}

#[test]
fn r5888009_the_new_armor() {
    jackioh_cards::register_all();
    // Sceptumbra prints Scepter's Armor, the union of its two cards (R3565003).
    for id in ["stinkyscapeplus-113", "stinkyscapeplus-133-4", "felinorsvshumans-185"] {
        let def = card_def(id);
        assert_eq!((armor(&def.base), armor(&def.radiant)), (Some(3), Some(6)), "{id}");
    }
}

#[test]
fn r5888009_the_new_keywords() {
    jackioh_cards::register_all();
    // Foreshadow loses Indestructible and keeps Ranged.
    assert!(neither_prints("stinkyscapeplus-072", KeywordKind::Indestructible));
    assert!(both_print("stinkyscapeplus-072", KeywordKind::Ranged));
    // Fuse has no Cleave.
    assert!(neither_prints("stinkyscapeplus-107", KeywordKind::Cleave));
    // Right-house defender can't attack.
    assert!(both_print("core-003", KeywordKind::CantAttack));
    // Old Grum is Tradable again since issue #9131; Stinkyscape++ Balance Changes V had taken it off (R7867003).
    assert!(both_print("felinorsvshumans-037", KeywordKind::Tradable));
    // Animosity is Quickdraw.
    assert!(card_def("stinkyscapeplus-089").tags.contains(&Tag::Quickdraw));
}
