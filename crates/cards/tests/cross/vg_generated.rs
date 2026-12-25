//! VG engine D (issue #7768): E19's pools (R7768000, R7768001) and E17's (R7768003).

use jackioh_cards::code_lines::rolls_with_luck;
use jackioh_cards::query::{
    benefit_from_luck, benefit_from_luck_before_8905, benefit_from_luck_before_9180,
    benefit_from_spell_damage, benefits_from_luck, benefits_from_spell_damage, changed_frequently,
    frequently_changed, luck_based, past_versions_of, query,
};
use jackioh_cards::{LUCK_ROLLERS, register_all, text_or_number_changes, text_or_number_changes_of};
use jackioh_engine::catalog::{deckable, past_card_of, past_ids_of, registered_catalog, split_past_id};
use jackioh_engine::config::FREQUENTLY_CHANGED_MIN;
use jackioh_engine::effects::{add_to_hand, discover_from_catalog, discovered_card};
use jackioh_engine::prelude::*;
use jackioh_engine::testkit::{register_scripts, scenario};
use jackioh_engine::{PlayerId, Zone, new_instance, scripts};

fn members(args: &CatalogQueryArgs) -> Vec<String> {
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
    let pool = members(&benefit_from_spell_damage());
    holds_exactly(&pool, benefits_from_spell_damage);
    assert!(pool.contains(&"core-044".to_string()), "True Strike, a damaging Spell");
    // A card that names Spell Damage: its keyword (C+ #38 Solarius), its text (C #23 Devil's Pact).
    assert!(pool.contains(&"classicplus-038".to_string()), "Solarius prints Spell Damage");
    assert!(pool.contains(&"classic-023".to_string()), "Devil's Pact names it");
    assert!(!pool.contains(&"felinorsvshumans-093".to_string()), "a damaging Unit is out");
    // R1420, R8144000: a held set's cards join once the set opens; Vainglorious's since its release.
    assert!(pool.contains(&"vainglorious-053".to_string()), "Crystal Bit prints Spell Damage +1");
}

#[test]
fn r7768001_the_luck_pool_is_the_cards_a_roll_of_which_reads_luck() {
    register_all();
    let pool = members(&benefit_from_luck());
    holds_exactly(&pool, benefits_from_luck);
    // R1444's: a coin flip.
    assert!(pool.contains(&"core-004".to_string()), "a coin flip");
    // R1444's pool is inside it.
    for id in members(&luck_based()) {
        assert!(pool.contains(&id), "{id}: R1444's luck-based card benefits from luck");
    }
    assert!(LUCK_ROLLERS.contains(&"stinkyscape-053"), "Flak mk3's script rolls with luck");
    assert!(pool.contains(&"stinkyscape-053".to_string()), "so it is in the pool");
    assert!(!members(&luck_based()).contains(&"stinkyscape-053".to_string()), "and not in R1444's");
    // A die (S #154 Dice of Doom), and not a plain Unit (Core #8).
    assert!(pool.contains(&"stinkyscape-154".to_string()), "a die");
    assert!(!pool.contains(&"core-008".to_string()), "a vanilla Unit");
    // A crit roll is luck-based (R5865003): VG #33 Glaive prints Crit, in the pool since the set ships (R8144000).
    assert!(pool.contains(&"vainglorious-033".to_string()), "Glaive prints Crit");
}

#[test]
fn r8905000_api_key_fishing_and_selective_breeding_join_the_luck_pool_and_the_kept_pool_leaves_them_out() {
    register_all();
    let now = members(&benefit_from_luck_before_9180());
    let before = members(&benefit_from_luck_before_8905());
    let added: Vec<&String> = now.iter().filter(|id| !before.contains(id)).collect();
    assert_eq!(added, ["core-042", "meditative-021"]);
    assert!(before.iter().all(|id| now.contains(id)), "it loses none");
}

#[test]
fn r9180000_the_four_join_the_luck_pool_and_both_kept_pools_leave_them_out() {
    register_all();
    let now = members(&benefit_from_luck());
    let before = members(&benefit_from_luck_before_9180());
    let added: Vec<&str> = now.iter().filter(|id| !before.contains(id)).map(String::as_str).collect();
    let four = ["classic-024", "meditative-081", "stinkyscape-046", "stinkyscape-158"];
    assert_eq!(added, four);
    assert!(before.iter().all(|id| now.contains(id)), "it loses none");
    let older = members(&benefit_from_luck_before_8905());
    assert!(four.iter().all(|id| !older.iter().any(|member| member == id)));
    // R8341001, R8341002: Transmutable Toxins and Patch Tuesday Exploit keep their uniform pick.
    for id in ["classicplus-053-5", "classicplus-004"] {
        assert!(!LUCK_ROLLERS.contains(&id), "{id}");
    }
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

#[test]
fn r7768003_a_version_counts_once_for_each_card_whose_text_or_numbers_its_lines_move() {
    let history = json!([
        { "version": "v1", "changes": [
            { "id": "a", "kind": "added" },
            { "id": "b", "kind": "changed", "fields": ["name", "flavor", "loc", "refs", "tags"] },
        ] },
        { "version": "v2", "changes": [
            { "id": "a", "kind": "changed", "fields": ["cost", "base.attack"] },
            { "id": "a", "kind": "changed", "fields": ["base.text"] },
        ] },
        { "version": "v3", "system": true, "changes": [
            { "id": "a", "kind": "changed", "fields": ["base.text"] },
        ] },
        { "version": "v4", "plays": ["a"], "changes": [] },
        { "version": "v5", "changes": [
            { "id": "a", "kind": "changed", "fields": ["radiant.keywords"] },
            { "id": "b", "kind": "changed", "fields": ["params"] },
        ] },
    ]);
    let counts = text_or_number_changes_of(&history.to_string()).expect("a history");
    assert_eq!(counts.get("a"), Some(&2), "v2 once, v5; not its add, a system's patch or a claimed play");
    assert_eq!(counts.get("b"), Some(&1), "its params; not its name, flavor, loc, references or tags");
}

#[test]
fn r7768003_the_pool_is_the_cards_changed_three_times_or_more_that_have_a_past_to_offer() {
    register_all();
    let pool = members(&frequently_changed());
    assert!(!pool.is_empty(), "the shipped history has such cards");
    holds_exactly(&pool, changed_frequently);
    for id in &pool {
        assert!(text_or_number_changes(id) >= FREQUENTLY_CHANGED_MIN, "{id}: changed often");
        assert!(!past_ids_of(id).is_empty(), "{id}: a past version to offer");
    }
    // A card the history changed less often is out.
    let rare = registered_catalog()
        .values()
        .find(|def| deckable(def) && text_or_number_changes(&def.id) < FREQUENTLY_CHANGED_MIN)
        .expect("a card changed less often");
    assert!(!pool.contains(&rare.id), "{}", rare.id);
    // Each member's second step offers its past versions alone.
    let card = &pool[0];
    let mut past = members(&past_versions_of(card));
    past.sort();
    let mut expected = past_ids_of(card);
    expected.sort();
    assert_eq!(past, expected, "{card}: its past versions");
}

/// The fixture Archive, as #217's script will be.
const ARCHIVE: &str = "vgd-archive";
const CARD: &str = "card";
const VERSION: &str = "version";

fn archive(radiant: bool) -> Script {
    Script {
        cry: Some(hook(|_ctx| {
            vec![discover_from_catalog(json_as(json!({
                "step": CARD,
                "count": 3,
                "query": frequently_changed(),
            })))]
        })),
        resume: IndexMap::from([
            (
                CARD,
                hook(|ctx| match discovered_card(ctx) {
                    Some(card) => vec![discover_from_catalog(json_as(json!({
                        "step": VERSION,
                        "count": 3,
                        "query": past_versions_of(&card),
                    })))],
                    None => vec![],
                }),
            ),
            (
                VERSION,
                hook(move |ctx| match discovered_card(ctx) {
                    Some(version) => {
                        vec![add_to_hand(json_as(json!({ "defId": version, "radiant": radiant })))]
                    }
                    None => vec![],
                }),
            ),
        ]),
        ..Script::default()
    }
}

#[test]
fn r7768003_the_archive_discovers_a_frequently_changed_card_then_one_of_its_past_versions() {
    register_all();
    let mut s = scenario(json!({
        "p1": { "hand": [], "mana": 10, "library": ["core-001", "core-002"] },
        "p2": { "library": ["core-001", "core-002"] },
    }));
    let def: CardDef = json_as(json!({
        "id": ARCHIVE, "index": ARCHIVE, "name": ARCHIVE, "set": "Core", "type": "Spell", "tags": [],
        "rarity": "Rare", "token": false, "cost": 0,
        "base": { "keywords": [], "text": ARCHIVE }, "radiant": { "keywords": [], "text": ARCHIVE },
    }));
    let state = s.state_mut();
    state.transient_defs.insert(ARCHIVE.to_string(), def);
    let mut all: IndexMap<String, CardScripts> = scripts::registered_scripts().clone();
    all.insert(ARCHIVE.to_string(), CardScripts { base: archive(false), radiant: archive(true) });
    register_scripts(all);
    let card = new_instance(state, ARCHIVE, PlayerId::P1, Zone::Hand { player: PlayerId::P1 });
    state.players[PlayerId::P1].hand.push(card.clone());
    s.play(card.id.as_str(), json!({}));

    let cards = s.prompt_modes();
    assert_eq!(cards.len(), 3, "three cards");
    let pool = members(&frequently_changed());
    for id in &cards {
        assert!(pool.contains(id), "{id}: changed frequently");
    }
    let chosen = cards[0].clone();
    s.answer(json!([chosen]));

    let versions = s.prompt_modes();
    assert!(!versions.is_empty() && versions.len() <= 3, "up to three past versions");
    for id in &versions {
        assert!(split_past_id(id).is_some(), "{id}: a past version");
        assert_eq!(past_card_of(id), chosen, "{id}: of the card chosen");
    }
    let version = versions[0].clone();
    s.answer(json!([version]));
    let hand: Vec<String> =
        s.state().players[PlayerId::P1].hand.iter().map(|card| card.def_id.clone()).collect();
    assert!(hand.contains(&version), "the card is added as that version: {hand:?}");
}
