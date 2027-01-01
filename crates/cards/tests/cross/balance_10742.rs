//! Issue #10742's card data: the costs, stats and keywords no card's own test pins.

use jackioh_cards::card_def;
use jackioh_engine::testkit::*;

const COSTS: [(&str, i32); 25] = [
    ("stinkyscape-160", 2),
    ("traininggrounds-031", 4),
    ("stinkyscapeplus-024", 1),
    ("stinkyscapeplus-053", 4),
    ("stinkyscapeplus-099", 1),
    ("stinkyscapeplus-135", 5),
    ("felinorsvshumans-083", 2),
    ("vainglorious-035", 3),
    ("vainglorious-044", 5),
    ("vainglorious-054-1", 2),
    ("vainglorious-054-2", 2),
    ("vainglorious-079", 3),
    ("vainglorious-089", 2),
    ("vainglorious-163", 5),
    ("vainglorious-164", 5),
    ("vainglorious-165", 5),
    ("vainglorious-166", 5),
    ("vainglorious-167", 5),
    ("vainglorious-212", 0),
    ("vainglorious-215", 0),
    ("vainglorious-215-1", 0),
    ("vainglorious-215-2", 0),
    ("vainglorious-215-3", 0),
    ("vaingloriousplus-004", 5),
    ("vaingloriousplus-015", 1),
];

/// Attack and Health, base then Radiant.
const STATS: [(&str, [i32; 4]); 4] = [
    ("felinorsvshumans-083", [2, 3, 4, 6]),
    ("vainglorious-069", [7, 7, 14, 14]),
    ("vaingloriousplus-012", [3, 2, 6, 4]),
    ("vaingloriousplus-015", [3, 2, 6, 4]),
];

#[test]
fn issue_10742_costs() {
    for (id, cost) in COSTS {
        assert_eq!(card_def(id).cost, CardCost::Fixed(cost), "{id}");
    }
}

#[test]
fn issue_10742_stats() {
    for (id, [attack, health, radiant_attack, radiant_health]) in STATS {
        let def = card_def(id);
        assert_eq!((def.base.attack, def.base.health), (Some(attack), Some(health)), "{id}");
        let radiant = (def.radiant.attack, def.radiant.health);
        assert_eq!(radiant, (Some(radiant_attack), Some(radiant_health)), "{id}");
    }
}

#[test]
fn issue_10742_keywords_and_numbers() {
    let on_both = |id: &str, kind: KeywordKind| {
        let def = card_def(id);
        [&def.base, &def.radiant].iter().all(|face| has_keyword(&face.keywords, kind))
    };
    assert!(on_both("vaingloriousplus-015", KeywordKind::Poisonous));
    assert!(on_both("vaingloriousplus-010", KeywordKind::Tradable));
    let miner = card_def("stinkyscape-066");
    for face in [&miner.base, &miner.radiant] {
        assert!(face.keywords.contains(&json_as(json!({ "kind": "Lucky", "n": 1 }))), "{:?}", face.keywords);
    }
    let overload =
        card_def("core-039").params.unwrap_or_default().into_iter().find(|param| param.key == "overload");
    assert_eq!(overload.map(|param| (param.base, param.radiant)), Some((2, 2)));
}
