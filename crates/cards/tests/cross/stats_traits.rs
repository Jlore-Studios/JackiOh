//! R5694001: `card_traits` over the whole catalog.

use jackioh_cards::CATALOG;
use jackioh_engine::catalog::{
    casts_call_to_chaos, is_embiggen_card, is_luck_based, is_x_cost_card, rolls_outcomes,
};
use jackioh_engine::wire::catalog_types::Tag;
use jackioh_engine::wire::stats::{CardTrait, card_traits};

fn matching(keep: impl Fn(&jackioh_engine::CardDef) -> bool) -> Vec<&'static str> {
    CATALOG.iter().filter(|(_, def)| keep(def)).map(|(id, _)| id.as_str()).collect()
}

fn with_trait(held: CardTrait) -> Vec<&'static str> {
    matching(|def| card_traits(def).contains(&held))
}

#[test]
fn r5694001_each_trait_holds_the_cards_that_print_it() {
    let x = with_trait(CardTrait::XCost);
    assert!(x.contains(&"classic-087"));
    assert_eq!(x, matching(is_x_cost_card));
    let embiggen = with_trait(CardTrait::Embiggen);
    assert!(embiggen.contains(&"stinkyscape-079") && embiggen.contains(&"stinkyscape-154"));
    assert_eq!(embiggen, matching(is_embiggen_card));
    let choose = with_trait(CardTrait::ChooseOne);
    for id in ["core-017", "stinkyscape-112-1", "stinkyscape-026"] {
        assert!(choose.contains(&id), "{id}");
    }
    let chaos = with_trait(CardTrait::CallToChaos);
    for id in matching(|def| def.tags.contains(&Tag::CallToChaos)) {
        assert!(chaos.contains(&id), "{id}");
    }
    assert!(chaos.contains(&"felinorsvshumans-115"));
    assert!(!chaos.contains(&"stinkyscape-149"));
    assert_eq!(chaos, matching(casts_call_to_chaos));
    let dice = with_trait(CardTrait::DiceAndCoins);
    for id in matching(is_luck_based) {
        assert!(dice.contains(&id), "{id}");
    }
    for id in ["core-004", "classicplus-019-3", "stinkyscapeplus-020", "stinkyscape-154"] {
        assert!(dice.contains(&id), "{id}");
    }
    assert!(!is_luck_based(&CATALOG["stinkyscape-154"]));
    assert_eq!(card_traits(&CATALOG["core-001"]), [CardTrait::OneOutcome]);
}

#[test]
fn r5694001_multiple_outcomes_and_one_outcome_split_every_card() {
    let several =
        [CardTrait::Embiggen, CardTrait::ChooseOne, CardTrait::CallToChaos, CardTrait::DiceAndCoins];
    for (id, def) in CATALOG.iter() {
        let traits = card_traits(def);
        let multiple = traits.contains(&CardTrait::MultipleOutcomes);
        assert_ne!(multiple, traits.contains(&CardTrait::OneOutcome), "{id}");
        // R8850000: a printed Crit has two outcomes a hit; R8856001: so has a chance the record is told of.
        let several = several.iter().any(|held| traits.contains(held)) || rolls_outcomes(def);
        assert_eq!(multiple, several, "{id}");
        assert!(!traits.contains(&CardTrait::Choices) && !traits.contains(&CardTrait::Outputs));
    }
    assert!(card_traits(&CATALOG["classic-087"]).contains(&CardTrait::OneOutcome));
}

#[test]
fn r8850003_the_cards_that_roll_outcomes_are_read_off_their_definitions() {
    let rolls = matching(rolls_outcomes);
    // Call to Chaos, a coin, a die, a printed Crit.
    for id in ["core-095", "core-004", "stinkyscape-154", "stinkyscapeplusplus-038", "vainglorious-068"] {
        assert!(rolls.contains(&id), "{id}");
    }
    // A Vanilla, a card that only casts a Call to Chaos, and Lucky with nothing the statistics read.
    for id in ["core-008", "felinorsvshumans-115", "stinkyscape-064"] {
        assert!(!rolls.contains(&id), "{id}");
    }
}
