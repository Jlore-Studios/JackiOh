//! Vainglorious engine D (issue #7768): the pieces its generated cards read, E16 to E19
//! (`docs/vainglorious-set.md` VG3). E19: the two pools by what a card reads, "cards that benefit from
//! Spell Damage" (R7768000) and "luck-based cards" (R7768001).

use jackioh_cards::code_lines::rolls_with_luck;
use jackioh_cards::query::{
    benefit_from_luck, benefit_from_spell_damage, benefits_from_luck, benefits_from_spell_damage, luck_based,
    query,
};
use jackioh_cards::{LUCK_ROLLERS, register_all};
use jackioh_engine::catalog::{deckable, registered_catalog};
use jackioh_engine::testkit::preview_sets;
use jackioh_engine::{CatalogQueryArgs, SetName};

fn ids(args: &CatalogQueryArgs) -> Vec<String> {
    query(args).into_iter().map(|def| def.id.clone()).collect()
}

/// Every deckable card `keep` passes is in the pool, and no other card.
fn holds_exactly(pool: &[String], keep: fn(&jackioh_engine::CardDef) -> bool) {
    for def in registered_catalog().values() {
        assert_eq!(
            pool.contains(&def.id),
            deckable(def) && keep(def),
            "{}: in the pool exactly when deckable and it reads so",
            def.id
        );
    }
}

#[test]
fn r7768000_the_spell_damage_pool_is_the_damaging_spells_and_the_cards_that_name_spell_damage() {
    register_all();
    let pool = ids(&benefit_from_spell_damage());
    holds_exactly(&pool, benefits_from_spell_damage);
    // A damaging Spell, which §4.4 step 0 raises.
    assert!(pool.contains(&"core-044".to_string()), "True Strike, a damaging Spell");
    // A card that names Spell Damage: its keyword (C+ #38 Solarius), its text (C #23 Devil's Pact).
    assert!(pool.contains(&"classicplus-038".to_string()), "Solarius prints Spell Damage");
    assert!(pool.contains(&"classic-023".to_string()), "Devil's Pact names it");
    // A Unit's damage is not raised by Spell Damage (§4.4): FvH #93 Twin Tyrant deals damage, as a Unit.
    assert!(!pool.contains(&"felinorsvshumans-093".to_string()), "a damaging Unit is out");
    // R1420: a held set's cards join once the set opens.
    assert!(!pool.contains(&"vainglorious-053".to_string()), "Crystal Bit is held");
    let _open = preview_sets(&[SetName::Vainglorious]);
    assert!(
        ids(&benefit_from_spell_damage()).contains(&"vainglorious-053".to_string()),
        "Crystal Bit prints Spell Damage +1"
    );
}

#[test]
fn r7768001_the_luck_pool_is_the_cards_a_roll_of_which_reads_luck() {
    register_all();
    let pool = ids(&benefit_from_luck());
    holds_exactly(&pool, benefits_from_luck);
    // R1444's: a coin flip.
    assert!(pool.contains(&"core-004".to_string()), "a coin flip");
    // R1444's pool is inside it.
    for id in ids(&luck_based()) {
        assert!(pool.contains(&id), "{id}: R1444's luck-based card benefits from luck");
    }
    // A script that rolls with luck though its text prints no Lucky: S #53 Flak mk3's random damage.
    assert!(LUCK_ROLLERS.contains(&"stinkyscape-053"), "Flak mk3's script rolls with luck");
    assert!(pool.contains(&"stinkyscape-053".to_string()), "so it is in the pool");
    assert!(!ids(&luck_based()).contains(&"stinkyscape-053".to_string()), "and not in R1444's");
    // A die (S #154 Dice of Doom), and not a plain Unit (Core #8).
    assert!(pool.contains(&"stinkyscape-154".to_string()), "a die");
    assert!(!pool.contains(&"core-008".to_string()), "a vanilla Unit");
    // A crit roll is luck-based (R5865003): VG #33 Glaive prints Crit, held until the set opens.
    assert!(!pool.contains(&"vainglorious-033".to_string()), "Glaive is held");
    let _open = preview_sets(&[SetName::Vainglorious]);
    assert!(ids(&benefit_from_luck()).contains(&"vainglorious-033".to_string()), "Glaive prints Crit");
}

#[test]
fn r7768001_a_script_rolls_with_luck_once_its_code_calls_a_luck_reader_above_its_tests() {
    let calls = r#"
pub fn script() -> CardScripts {
    hook(|ctx| { let lucky = lucky_on(&*ctx.state, card); vec![flip_coins (args)] })
}
"#;
    assert!(rolls_with_luck(calls), "a reader, and a verb spaced from its paren");
    let field =
        "pub fn script() -> CardScripts { transform_random(json_as(json!({ \"luckyLowerStats\": true }))) }";
    assert!(rolls_with_luck(field), "a verb's luck field");
    let none = r#"
use jackioh_engine::prelude::lucky_on;
// lucky_on(state, card) in a comment
pub fn script() -> CardScripts { let unlucky_one = 1; my_lucky_on(1); CardScripts::default() }
#[cfg(test)]
mod tests { fn plays() { lucky_on(state, card); } }
"#;
    assert!(!rolls_with_luck(none), "a use, a comment, a longer name and a test's call");
    let mut sorted = LUCK_ROLLERS.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(LUCK_ROLLERS, sorted.as_slice(), "sorted by id, each once");
}
