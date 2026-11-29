//! Issue #5382, "Humans vs Felinors Balance Patch I": the card data it changes that no script reads, held to
//! the catalog (R5382015). Each changed script's own file holds its tests (R5382001 to R5382014).

use jackioh_cards::card_def;
use jackioh_engine::testkit::*;

/// R5382015: the seven names the patch fixed a typo in, by id.
const RENAMED: [(&str, &str); 8] = [
    ("felinorsvshumans-041", "Icecream Vendor"),
    ("felinorsvshumans-043", "Dragon's Bane"),
    ("felinorsvshumans-105", "Maddened Felinor"),
    ("felinorsvshumans-053", "Jay Sharpshooter"),
    ("felinorsvshumans-051", "Scavenger's Ingenuity"),
    ("felinorsvshumans-054", "Intrepid Initiate"),
    ("felinorsvshumans-074", "Yile, Acceleration Supremacist"),
    ("felinorsvshumans-074-1", "Yile, Acceleration Supremacist Prime"),
];

fn has(id: &str, radiant: bool, kind: KeywordKind) -> bool {
    let def = card_def(id);
    let face = if radiant { &def.radiant } else { &def.base };
    face.keywords.iter().any(|keyword| keyword.kind() == kind)
}

#[test]
fn r5382015_the_seven_names_lose_their_typos() {
    jackioh_cards::register_all();
    for (id, name) in RENAMED {
        assert_eq!(card_def(id).name, name, "{id}");
    }
}

#[test]
fn r5382015_5pek_controller_mr_big_and_silence_are_tradable() {
    jackioh_cards::register_all();
    for id in ["core-048", "felinorsvshumans-012", "classicplus-009"] {
        for radiant in [false, true] {
            assert!(has(id, radiant, KeywordKind::Tradable), "{id} radiant {radiant}");
        }
    }
}

#[test]
fn r5382015_the_mindustrial_units_lose_their_drawbacks() {
    jackioh_cards::register_all();
    // Swarmer, Tsunami, Lancer, Arc, Scatter, Duo, Ripple and Foreshadow can defend; Lancer, Scatter and Ripple
    // can attack too; Arc and Spectre are Flexible.
    for id in [
        "stinkyscapeplus-108",
        "stinkyscapeplus-091",
        "stinkyscapeplus-109",
        "stinkyscapeplus-038",
        "stinkyscapeplus-035",
        "stinkyscapeplus-036",
        "stinkyscapeplus-073",
        "stinkyscapeplus-072",
    ] {
        for radiant in [false, true] {
            assert!(
                !has(id, radiant, KeywordKind::CantDefend),
                "{id} radiant {radiant}"
            );
        }
    }
    for id in [
        "stinkyscapeplus-109",
        "stinkyscapeplus-035",
        "stinkyscapeplus-073",
    ] {
        for radiant in [false, true] {
            assert!(
                !has(id, radiant, KeywordKind::CantAttack),
                "{id} radiant {radiant}"
            );
        }
    }
    for id in [
        "stinkyscapeplus-038",
        "stinkyscapeplus-106",
        "stinkyscapeplus-108",
    ] {
        for radiant in [false, true] {
            assert!(has(id, radiant, KeywordKind::Flexible), "{id} radiant {radiant}");
        }
    }
}

#[test]
fn r5382015_old_grum_cannot_defend_and_alnilam_has_windfury() {
    jackioh_cards::register_all();
    for radiant in [false, true] {
        assert!(
            has("felinorsvshumans-037", radiant, KeywordKind::CantDefend),
            "radiant {radiant}"
        );
        assert!(
            has("stinkyscapeplus-t-alnilam", radiant, KeywordKind::Windfury),
            "radiant {radiant}"
        );
        assert!(
            has("felinorsvshumans-016-2", radiant, KeywordKind::Taunt),
            "radiant {radiant}"
        );
    }
}

#[test]
fn r5382015_the_tags_it_moves() {
    jackioh_cards::register_all();
    assert!(!card_def("felinorsvshumans-015").tags.contains(&Tag::Human));
    for id in ["felinorsvshumans-046", "felinorsvshumans-099"] {
        assert!(card_def(id).tags.contains(&Tag::Human), "{id}");
    }
}
