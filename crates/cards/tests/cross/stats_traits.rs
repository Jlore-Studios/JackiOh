//! R5694001: the Traits filter's traits of a card's definition (`card_traits`), each read over the whole catalog: a
//! new card is in a trait by what it prints, never by a list of ids.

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
    // X cost: every X-cost card, Plague Chalice (C #87) among them.
    let x = holding(CardTrait::XCost);
    assert!(x.contains(&"classic-087"));
    assert_eq!(x, ids(is_x_cost_card));
    // Embiggen: every card with two prices, Orca (S #79) and Dice of Doom (S #154) among them.
    let embiggen = holding(CardTrait::Embiggen);
    assert!(embiggen.contains(&"stinkyscape-079") && embiggen.contains(&"stinkyscape-154"));
    assert_eq!(embiggen, ids(is_embiggen_card));
    // Choose one: a declared mode, Flood (#17) and Paycheck (S #112.1), or a pick as it resolves, ZolarKeth (S #26).
    let choose = holding(CardTrait::ChooseOne);
    for id in ["core-017", "stinkyscape-112-1", "stinkyscape-026"] {
        assert!(choose.contains(&id), "{id}");
    }
    // Call to Chaos: every edition and every card that casts one, the Vending Machine (FvH #115) among them; a card
    // that only adds one to a hand (Wildar, S #149) is not.
    let chaos = holding(CardTrait::CallToChaos);
    for id in ids(|def| def.tags.contains(&Tag::CallToChaos)) {
        assert!(chaos.contains(&id), "{id}");
    }
    assert!(chaos.contains(&"felinorsvshumans-115"));
    assert!(!chaos.contains(&"stinkyscape-149"));
    assert_eq!(chaos, ids(casts_call_to_chaos));
    // Dice and coins: every luck-based card (R1444), Gary the Gambler (#4), Mid Loser (C+ #19.3) and B-Patch
    // (S+ #20) among them, and every card that rolls a die, Dice of Doom.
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
    // A card with none of them is in no trait but One outcome.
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
        // X cost alone is no several outcomes: Plague Chalice is X and One outcome.
        assert!(!traits.contains(&CardTrait::Choices) && !traits.contains(&CardTrait::Outputs));
    }
    assert!(card_traits(&CATALOG["classic-087"]).contains(&CardTrait::OneOutcome));
}
