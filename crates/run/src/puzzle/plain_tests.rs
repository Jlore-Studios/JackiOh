//! §17.4, R8445000: which of the catalog's cards are plain, and what each plain Spell is read to do.

use std::collections::BTreeSet;

use jackioh_engine::catalog::{find_def, registered_catalog};
use jackioh_engine::puzzle::{PuzzleStop, build_puzzle_game};
use jackioh_engine::scripts::face_ref;
use jackioh_engine::state::GameState;
use jackioh_engine::wire::{CardDef, CardType, KeywordKind};
use serde_json::json;

use super::generate::puzzle_pool;
use super::plain::{PlainSpell, Seat, never_played, plain_play, plain_spell, plain_unit};
use crate::config::{
    DEFENSE_ARMOR, PUZZLE_LAB_DEFENSE_ARMOR, SOLVER_PLAIN_ENEMY_KEYWORDS, SOLVER_PLAIN_SPELL_KEYWORDS,
    SOLVER_PLAIN_UNIT_KEYWORDS,
};

fn blank() -> GameState {
    jackioh_cards::register_all();
    let position = json!({ "seed": "plain", "turn": 9, "active": "p1", "p1": {}, "p2": {} });
    let position = serde_json::from_value(position).expect("a position");
    build_puzzle_game(&position, PuzzleStop::AfterSubmit).expect("the position builds")
}

fn def(id: &str) -> &'static CardDef {
    find_def(None, id).unwrap_or_else(|| panic!("{id} is a card"))
}

fn damage(n: i32, hero: bool, pierce: bool, lifesteal: bool) -> Option<PlainSpell> {
    Some(PlainSpell::Damage {
        n,
        hero,
        pierce,
        lifesteal,
    })
}

#[test]
fn r8445000_a_plain_spell_is_read_from_its_one_sentence() {
    let state = blank();
    let buff = Some(PlainSpell::Buff { attack: 5, health: 5 });
    let set = Some(PlainSpell::Set {
        attack: 10,
        health: 10,
    });
    let cases = [
        // Fireball; True Strike, which also exiles itself; Lightning Bolt hits the Units beside its target too.
        ("vainglorious-204", damage(6, true, false, false)),
        ("vainglorious-207", None),
        ("core-044", damage(4, true, true, false)),
        ("traininggrounds-011", damage(10, false, false, false)),
        ("classic-012", damage(4, false, false, true)),
        ("core-016", Some(PlainSpell::Destroy)),
        ("classicplus-057", buff),
        ("traininggrounds-034", set),
        ("felinorsvshumans-182", Some(PlainSpell::Double)),
        ("classic-003", Some(PlainSpell::Heal { n: 9 })),
        ("vainglorious-206", None),
        ("core-008", None),
    ];
    for (id, read) in cases {
        assert_eq!(plain_spell(&state, def(id)), read, "{id}");
    }
}

#[test]
fn r8445000_a_plain_unit_does_only_what_its_numbers_and_keywords_do() {
    let state = blank();
    let cases = [
        ("core-008", true, true, true),
        ("meditativeplus-021", true, true, false),
        // Tmack Trav's Frenzy would let the solver's own attack again.
        ("stinkyscape-094", false, true, false),
        // Corpse Eater attacks again by its text, and Coda Aeterna wins on its death.
        ("core-089", false, false, false),
        ("meditative-020", false, false, false),
    ];
    for (id, own, enemy, played) in cases {
        let read = (
            plain_unit(&state, def(id), Seat::Solver),
            plain_unit(&state, def(id), Seat::Enemy),
            plain_play(&state, def(id)),
        );
        assert_eq!(read, (own, enemy, played), "{id}");
    }
}

#[test]
fn r8445000_every_plain_card_is_quiet_and_an_unaffordable_one_may_say_anything() {
    let state = blank();
    let (mut spells, mut units) = (0, 0);
    for def in puzzle_pool(registered_catalog()) {
        let quiet = face_ref(&state, &def.id, false).is_quiet();
        if plain_spell(&state, def).is_some() {
            assert!(quiet && def.type_ == CardType::Spell, "{}", def.id);
            spells += 1;
        }
        if plain_unit(&state, def, Seat::Enemy) {
            assert!(quiet && def.type_ == CardType::Unit, "{}", def.id);
            units += 1;
        }
    }
    assert!(spells > 0 && units > 0, "{spells} Spells and {units} Units");
    // Speciesist, a quiet 2-cost Unit with a Cry: plain in a hand only where the mana never pays for it.
    let speciesist = def("core-002");
    let cost = jackioh_engine::catalog::query_cost(speciesist);
    assert!(never_played(&state, speciesist, cost - 1));
    assert!(!never_played(&state, speciesist, cost));
}

/// R8445000: the solver's plain-unit keyword list is held to its §17.4 row. The constant, the
/// restated list here and the row name the same set, so adding, removing or renaming a keyword
/// on one side without the others fails the build. Order is not behavior (`plain.rs` only calls
/// `contains`), so a reorder alone stays green; whole strings are compared, never substrings
/// (`Can't attack` shares its prefix with nothing here, and `Stack` stands alone).
#[test]
fn plain_unit_keywords_match_the_spec_row() {
    /// The `SOLVER_PLAIN_UNIT_KEYWORDS` row restated, one kind per line in the constant's order: an
    /// engine change that is not a spec change fails here.
    const EXPECTED: [KeywordKind; 13] = [
        KeywordKind::Taunt,
        KeywordKind::Armor,
        KeywordKind::DivineShield,
        KeywordKind::Lifesteal,
        KeywordKind::Pierce,
        KeywordKind::Rush,
        KeywordKind::Charge,
        KeywordKind::FirstStrike,
        KeywordKind::ImmuneToSpells,
        KeywordKind::CantAttack,
        KeywordKind::CantDefend,
        KeywordKind::Cleave,
        KeywordKind::Stack,
    ];
    assert_plain_keywords_match_the_spec_row(
        &EXPECTED,
        &SOLVER_PLAIN_UNIT_KEYWORDS,
        "`SOLVER_PLAIN_UNIT_KEYWORDS`",
    );
}

/// R8445000: the enemy's extra plain-unit keyword list is held to its §17.4 row, same bargain as
/// the unit list above.
#[test]
fn plain_enemy_keywords_match_the_spec_row() {
    /// The `SOLVER_PLAIN_ENEMY_KEYWORDS` row restated.
    const EXPECTED: [KeywordKind; 1] = [KeywordKind::Frenzy];
    assert_plain_keywords_match_the_spec_row(
        &EXPECTED,
        &SOLVER_PLAIN_ENEMY_KEYWORDS,
        "`SOLVER_PLAIN_ENEMY_KEYWORDS`",
    );
}

/// R8445000: the plain-spell keyword list is held to its §17.4 row, same bargain as above.
#[test]
fn plain_spell_keywords_match_the_spec_row() {
    /// The `SOLVER_PLAIN_SPELL_KEYWORDS` row restated.
    const EXPECTED: [KeywordKind; 2] = [KeywordKind::Pierce, KeywordKind::Lifesteal];
    assert_plain_keywords_match_the_spec_row(
        &EXPECTED,
        &SOLVER_PLAIN_SPELL_KEYWORDS,
        "`SOLVER_PLAIN_SPELL_KEYWORDS`",
    );
}

/// R8445001, R9689000, §4.1: the run's two Defense Armor constants equal the engine's grant, so a
/// change to any one of the three fails the build. Test-only import of the engine's constant: the
/// runtime keeps its own, so purity (CLAUDE.md rule 4) and replay behavior are untouched.
#[test]
fn defense_armor_matches_the_engine_grant() {
    assert_eq!(
        DEFENSE_ARMOR,
        jackioh_engine::config::DEFENSE_POSITION_ARMOR,
        "DEFENSE_ARMOR matches the engine's Defense Position grant"
    );
    assert_eq!(
        PUZZLE_LAB_DEFENSE_ARMOR,
        jackioh_engine::config::DEFENSE_POSITION_ARMOR,
        "PUZZLE_LAB_DEFENSE_ARMOR matches the engine's Defense Position grant"
    );
}

fn assert_plain_keywords_match_the_spec_row(
    expected: &[KeywordKind],
    constant: &[KeywordKind],
    row_name: &str,
) {
    /// SPEC §17.4 read at compile time (`include_str!`: CLAUDE.md rule 4).
    const NOTE: &str = include_str!("../../../../spec/17-puzzles.md");
    let held: BTreeSet<KeywordKind> = expected.iter().copied().collect();
    let held_constant: BTreeSet<KeywordKind> = constant.iter().copied().collect();
    assert_eq!(
        held.len(),
        expected.len(),
        "the restated list names no keyword twice"
    );
    assert_eq!(
        held_constant.len(),
        constant.len(),
        "the constant names no keyword twice"
    );
    assert_eq!(
        held, held_constant,
        "the constant and the restated list name the same keywords"
    );
    let row = NOTE
        .lines()
        .find(|line| line.starts_with(&format!("| {row_name} |")))
        .unwrap_or_else(|| panic!("the §17.4 {row_name} row"));
    let after_colon = row
        .split_once(':')
        .unwrap_or_else(|| panic!("the row names keywords after a colon"))
        .1;
    let cell = after_colon
        .split_once('|')
        .expect("the row's keyword cell ends")
        .0;
    let rowed: BTreeSet<&str> = cell
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .collect();
    let restated: BTreeSet<&str> = expected.iter().map(|kind| kind.as_str()).collect();
    assert_eq!(
        restated.len(),
        expected.len(),
        "no two kinds share a display spelling"
    );
    assert_eq!(
        rowed, restated,
        "the row and the restated list name the same keywords"
    );
}
