//! Issue #5482's card data no script reads, held to the catalog (R5482008); the scripts hold their own
//! tests (R5482000 to R5482007).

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
    [def.base.attack, def.base.health, def.radiant.attack, def.radiant.health]
}

#[test]
fn r5482008_ripple_costs_4() {
    jackioh_cards::register_all();
    assert_eq!(card_def("stinkyscapeplus-073").cost, CardCost::Fixed(4));
}

#[test]
fn r5482008_the_cat_glyph_is_4_3_and_its_radiant_face_8_6() {
    jackioh_cards::register_all();
    // Issue #8566 made it 3/3, its Radiant face 6/6, from this patch's 3/1 and 6/2; issue #9131 made it 4/3 and 8/6.
    assert_eq!(stats("felinorsvshumans-084"), [Some(4), Some(3), Some(8), Some(6)]);
}

#[test]
fn r5482008_tommy_tempo_is_2_2_and_gains_3_3_a_mana_lost_its_radiant_face_4_4_and_6_6() {
    jackioh_cards::register_all();
    assert_eq!(stats("classicplus-026"), [Some(2), Some(2), Some(4), Some(4)]);
    assert_eq!(number("classicplus-026", "per"), (3, 6));
}

#[test]
fn r5482008_animosity_waits_for_7_exiled_cards_and_small_time_recruits_draws_2() {
    jackioh_cards::register_all();
    assert_eq!(number("stinkyscapeplus-089", "card"), (7, 7));
    assert_eq!(number("meditative-062", "cards"), (2, 2));
}

#[test]
fn r5482008_repeater_v4_deals_1_its_radiant_face_2_and_the_last_meow_costs_1_more_a_felinor() {
    jackioh_cards::register_all();
    assert_eq!(number("stinkyscape-055", "damage"), (1, 2));
    assert_eq!(number("felinorsvshumans-082", "surcharge"), (1, 1));
    assert_eq!(card_def("felinorsvshumans-082").cost, CardCost::Fixed(4), "The Last Meow's printed (4)");
}
