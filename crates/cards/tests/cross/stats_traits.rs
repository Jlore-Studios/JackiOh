//! R5694001: `card_traits` over the whole catalog.

use jackioh_cards::CATALOG;
use jackioh_engine::catalog::{casts_call_to_chaos, is_embiggen_card, is_luck_based, is_x_cost_card};
use jackioh_engine::wire::catalog_types::Tag;
use jackioh_engine::wire::stats::{CardTrait, card_traits};

fn holding(held: CardTrait) -> Vec<&'static str> {
    CATALOG
        .iter()
        .filter(|(_, def)| card_traits(def).contains(&held))
        .map(|(id, _)| id.as_str())
        .collect()
}

fn ids(keep: impl Fn(&jackioh_engine::CardDef) -> bool) -> Vec<&'static str> {
    CATALOG
        .iter()
        .filter(|(_, def)| keep(def))
        .map(|(id, _)| id.as_str())
        .collect()
}

#[test]
fn r5694001_each_trait_holds_the_cards_that_print_it() {
    let x = holding(CardTrait::XCost);
    assert!(x.contains(&"classic-087"));
    assert_eq!(x, ids(is_x_cost_card));
    let embiggen = holding(CardTrait::Embiggen);
    assert!(embiggen.contains(&"stinkyscape-079") && embiggen.contains(&"stinkyscape-154"));
    assert_eq!(embiggen, ids(is_embiggen_card));
    let choose = holding(CardTrait::ChooseOne);
    for id in ["core-017", "stinkyscape-112-1", "stinkyscape-026"] {
        assert!(choose.contains(&id), "{id}");
    }
    let chaos = holding(CardTrait::CallToChaos);
    for id in ids(|def| def.tags.contains(&Tag::CallToChaos)) {
        assert!(chaos.contains(&id), "{id}");
    }
    assert!(chaos.contains(&"felinorsvshumans-115"));
    assert!(!chaos.contains(&"stinkyscape-149"));
    assert_eq!(chaos, ids(casts_call_to_chaos));
    let dice = holding(CardTrait::DiceAndCoins);
    for id in ids(is_luck_based) {
        assert!(dice.contains(&id), "{id}");
    }
    for id in [
        "core-004",
        "classicplus-019-3",
        "stinkyscapeplus-020",
        "stinkyscape-154",
    ] {
        assert!(dice.contains(&id), "{id}");
    }
    assert!(!is_luck_based(&CATALOG["stinkyscape-154"]));
    assert_eq!(card_traits(&CATALOG["core-001"]), [CardTrait::OneOutcome]);
}

#[test]
fn r5694001_multiple_outcomes_and_one_outcome_split_every_card() {
    let several = [
        CardTrait::Embiggen,
        CardTrait::ChooseOne,
        CardTrait::CallToChaos,
        CardTrait::DiceAndCoins,
    ];
    for (id, def) in CATALOG.iter() {
        let traits = card_traits(def);
        let multiple = traits.contains(&CardTrait::MultipleOutcomes);
        assert_ne!(multiple, traits.contains(&CardTrait::OneOutcome), "{id}");
        assert_eq!(multiple, several.iter().any(|held| traits.contains(held)), "{id}");
        assert!(!traits.contains(&CardTrait::Choices) && !traits.contains(&CardTrait::Outputs));
    }
    assert!(card_traits(&CATALOG["classic-087"]).contains(&CardTrait::OneOutcome));
}
