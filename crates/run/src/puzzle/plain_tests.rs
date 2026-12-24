//! §17.4, R8445000: which of the catalog's cards are plain, and what each plain Spell is read to do.

use jackioh_engine::catalog::{find_def, registered_catalog};
use jackioh_engine::puzzle::{PuzzleStop, build_puzzle_game};
use jackioh_engine::scripts::face_ref;
use jackioh_engine::state::GameState;
use jackioh_engine::wire::{CardDef, CardType};
use serde_json::json;

use super::generate::puzzle_pool;
use super::plain::{PlainSpell, Seat, never_played, plain_play, plain_spell, plain_unit};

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
        // Fireball; Lightning Bolt, whose Overload this turn never feels; True Strike, which also exiles itself.
        ("vainglorious-204", damage(6, true, false, false)),
        ("vainglorious-207", damage(3, true, false, false)),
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
