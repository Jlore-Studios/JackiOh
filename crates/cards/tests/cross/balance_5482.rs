//! Issue #5482, "Felinors vs Humans Balance Changes II": the card data it changes that no script reads, held to
//! the catalog (R5482008). Each changed script's own file holds its tests (R5482000 to R5482007).

use jackioh_cards::card_def;
use jackioh_engine::testkit::*;

/// A declared number's printed value on the base and Radiant faces.
fn number(id: &str, key: &str) -> (i32, i32) {
    let def = card_def(id);
    let found = def
        .params
        .as_ref()
        .and_then(|params| params.iter().find(|param| param.key == key))
        .unwrap_or_else(|| panic!("{id} declares {key}"));
    (found.base, found.radiant)
}

/// The base and Radiant faces' Attack and Health.
fn stats(id: &str) -> [Option<i32>; 4] {
    let def = card_def(id);
    [
        def.base.attack,
        def.base.health,
        def.radiant.attack,
        def.radiant.health,
    ]
}

#[test]
fn r5482008_villa_d_moneybags_and_ripple_cost_4() {
    jackioh_cards::register_all();
    for id in ["felinorsvshumans-018", "stinkyscapeplus-073"] {
        assert_eq!(card_def(id).cost, CardCost::Fixed(4), "{id}");
    }
}

#[test]
fn r5482008_quad_is_3_9_and_its_radiant_face_6_18() {
    jackioh_cards::register_all();
    assert_eq!(
        stats("stinkyscapeplus-122"),
        [Some(3), Some(9), Some(6), Some(18)]
    );
}

#[test]
fn r5482008_the_cat_glyph_is_3_1_and_its_radiant_face_6_2() {
    jackioh_cards::register_all();
    assert_eq!(
        stats("felinorsvshumans-084"),
        [Some(3), Some(1), Some(6), Some(2)]
    );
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
    assert_eq!(
        card_def("felinorsvshumans-082").cost,
        CardCost::Fixed(4),
        "The Last Meow's printed (4)"
    );
}
