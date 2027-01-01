//! Issue #6510's card data (R6510000): the costs, stats, keywords, numbers and tokens no script reads.

use jackioh_cards::card_def;
use jackioh_engine::testkit::*;

fn stats(id: &str) -> [Option<i32>; 4] {
    let def = card_def(id);
    [def.base.attack, def.base.health, def.radiant.attack, def.radiant.health]
}

/// Whether both faces print a keyword of `kind`.
fn both_print(id: &str, kind: KeywordKind) -> bool {
    let def = card_def(id);
    [&def.base, &def.radiant].iter().all(|face| face.keywords.iter().any(|keyword| keyword.kind() == kind))
}

/// Whether neither face prints a keyword of `kind`.
fn neither_prints(id: &str, kind: KeywordKind) -> bool {
    let def = card_def(id);
    [&def.base, &def.radiant].iter().all(|face| !face.keywords.iter().any(|keyword| keyword.kind() == kind))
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
fn r6510000_the_new_costs() {
    jackioh_cards::register_all();
    for (id, cost) in [
        ("stinkyscapeplus-023", 1),
        ("stinkyscapeplus-151", 3),
        ("stinkyscapeplusplus-038", 3),
        ("felinorsvshumans-137", 1),
        ("felinorsvshumans-151", 1),
    ] {
        assert_eq!(card_def(id).cost, CardCost::Fixed(cost), "{id}");
    }
    // Forced Propagation: this patch's (1), Embiggened from issue #9131 until #10343.
    assert_eq!(card_def("stinkyscapeplus-024").cost, CardCost::Fixed(1)); // #10742
}

#[test]
fn r6510000_the_new_stats() {
    jackioh_cards::register_all();
    for (id, want) in [
        ("stinkyscape-078", [1, 2, 2, 4]),
        ("stinkyscapeplus-151", [4, 1, 8, 2]),
        ("felinorsvshumans-158", [3, 6, 6, 12]),
        ("core-022", [4, 6, 8, 12]),
        ("stinkyscapeplusplus-033", [7, 4, 14, 8]),
        ("stinkyscapeplusplus-021", [2, 14, 4, 28]),
        ("traininggrounds-051", [1, 5, 2, 10]),
        // Orca was 1/3 (2/6) until Stinkyscape++ Balance Changes VI made it 4/4 (8/8).
        ("stinkyscape-079", [4, 4, 8, 8]),
    ] {
        assert_eq!(stats(id), want.map(Some), "{id}");
    }
}

#[test]
fn r6510000_the_new_keywords() {
    jackioh_cards::register_all();
    // Logic Bomb and Doomsday Clock can attack; Orca loses Flying.
    for (id, kind) in [
        ("felinorsvshumans-151", KeywordKind::CantAttack),
        ("felinorsvshumans-144", KeywordKind::CantAttack),
        ("stinkyscape-079", KeywordKind::Flying),
        ("core-026", KeywordKind::Tradable),
        ("core-026", KeywordKind::Flashback),
    ] {
        assert!(neither_prints(id, kind), "{id} {kind:?}");
    }
    // /fullsend and Pile On are Tradable.
    for id in ["core-078", "classic-060"] {
        assert!(both_print(id, KeywordKind::Tradable), "{id}");
    }
    // The Strip Miners are Unlucky 1 (R7203003).
    for id in ["stinkyscapeplusplus-015", "stinkyscapeplusplus-016"] {
        let def = card_def(id);
        for face in [&def.base, &def.radiant] {
            assert!(face.keywords.contains(&Keyword::Unlucky { n: 1 }), "{id}");
        }
    }
}

#[test]
fn r6510000_the_new_numbers() {
    jackioh_cards::register_all();
    // Forced Propagation shuffles 15 copies, Radiant 30, since issue #10343 (25 when Embiggened until issue #9131).
    assert_eq!(param_of("stinkyscapeplus-024", "copy"), Some((15, 30)));
    // Legacy: Glowy Jelly Bean declares no surcharge (R6510010).
    assert_eq!(param_of("traininggrounds-050", "surcharge"), None);
    // The numbers R6510001, R6510003, R6510006 and R6510007 read.
    assert_eq!(param_of("felinorsvshumans-191", "stats"), Some((3, 6)));
    // Dingleberry Droat has no Overload since issue #9131 (R6510003).
    assert_eq!(param_of("stinkyscapeplus-005", "mana"), None);
    assert_eq!(param_of("stinkyscape-158", "least"), Some((5, 5)));
    assert_eq!(param_of("stinkyscape-158", "most"), Some((8, 8)));
    assert_eq!(param_of("classicplus-050", "oppMana"), Some((1, 1)));
}

#[test]
fn r6510000_the_new_tokens_follow_their_cards() {
    jackioh_cards::register_all();
    for (card, token, want) in [
        ("stinkyscapeplusplus-006", "stinkyscapeplusplus-006-1", [3, 1, 6, 2]),
        ("felinorsvshumans-082", "felinorsvshumans-082-1", [8, 8, 13, 13]),
    ] {
        let def = card_def(token);
        assert!(def.token, "{token}");
        assert_eq!(stats(token), want.map(Some), "{token}");
        assert_eq!(card_def(card).refs, Some(vec![token.to_string()]), "{card}");
    }
}
