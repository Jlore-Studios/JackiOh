//! Disciple (R7760010, R7760011) on `vg-disc-` fixtures: a Heroic card is Mighty in hand or on the field, and
//! "Add X to your hand" takes X from the deck, then the graveyard, else makes one.

use jackioh_engine::heroic::{HeroicMemory, heroic_modes};
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::harness::{both, setup_catalog};

/// (4) Heroic Unit, Mighty after `UNLUCKY_NEED` Unlucky outcomes in hand, as Miho #38.
const HERO: &str = "vg-disc-hero";
/// (1) Unit, Disciple of the Hero: Cry: add the Hero to your hand (Radiant on its Radiant face).
const DISCIPLE: &str = "vg-disc-disciple";
/// (1) Spell with no text.
const PLAIN: &str = "vg-disc-plain";

const UNLUCKY_NEED: i32 = 2;
const MANA: i32 = 10;
const OPTIONS: [&str; 3] = ["one", "two", "three"];

fn def(index: u32, id: &str, type_: &str, cost: i32) -> CardDef {
    let face = if type_ == "Unit" {
        json!({ "attack": 1, "health": 1, "keywords": [], "text": id })
    } else {
        json!({ "keywords": [], "text": id })
    };
    json_as(json!({
        "id": id,
        "index": index.to_string(),
        "name": format!("{id} (Disciple fixture)"),
        "set": "Core",
        "type": type_,
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": cost,
        "base": face.clone(),
        "radiant": face,
    }))
}

fn register() {
    setup_catalog();
    let mut catalog: CardDefs = registered_catalog().clone();
    for entry in [
        def(7760010, HERO, "Unit", 4),
        def(7760011, DISCIPLE, "Unit", 1),
        def(7760012, PLAIN, "Spell", 1),
    ] {
        catalog.insert(entry.id.clone(), entry);
    }
    register_catalog(catalog);
    let mut scripts: IndexMap<String, CardScripts> = registered_scripts().clone();
    scripts.insert(
        HERO.to_string(),
        both(Script {
            modes: vec![heroic_modes(&OPTIONS)],
            static_flags: Some(json_as(json!({ "mighty": { "unlucky": UNLUCKY_NEED } }))),
            ..Script::default()
        }),
    );
    scripts.insert(
        DISCIPLE.to_string(),
        both(Script {
            cry: Some(hook(|ctx| {
                vec![add_wherever(AddWhereverArgs {
                    def_id: HERO.to_string(),
                    radiant: ctx.radiant.then_some(true),
                })]
            })),
            ..Script::default()
        }),
    );
    scripts.insert(PLAIN.to_string(), both(Script::default()));
    register_scripts(scripts);
}

fn board(p1: Value) -> Scenario {
    register();
    let mut side = p1;
    side["mana"] = json!(MANA);
    if side.get("library").is_none() {
        side["library"] = json!([PLAIN, PLAIN]);
    }
    scenario(json!({
        "seed": "vg-disc",
        "p1": side,
        "p2": { "hand": [HERO], "field": [HERO], "library": [PLAIN, PLAIN] },
    }))
}

fn ids_with_def(cards: &[CardInstance], def: &str) -> Vec<String> {
    cards
        .iter()
        .filter(|card| card.def_id == def)
        .map(|card| card.id.clone())
        .collect()
}

fn mark(s: &mut Scenario, id: &str, memory: HeroicMemory) {
    let card = find_instance_mut(s.state_mut(), id).expect("the Hero");
    card.heroic = Some(memory);
}

fn play_disciple(s: &mut Scenario) {
    let id = ids_with_def(&s.hand(P1), DISCIPLE).remove(0);
    s.play(&id, json!({}));
}

/// R7760010: in hand, Mighty once its terms are met there (R5865401), or marked Mighty.
#[test]
fn r7760010_a_heroic_card_is_mighty_in_hand_by_its_terms() {
    let mut s = board(json!({ "hand": [HERO] }));
    let hero = ids_with_def(&s.hand(P1), HERO).remove(0);
    assert!(!heroic_mighty(s.state(), P1, HERO), "its terms are unmet");
    mark(
        &mut s,
        &hero,
        HeroicMemory {
            unlucky: Some(UNLUCKY_NEED),
            ..HeroicMemory::default()
        },
    );
    assert!(
        heroic_mighty(s.state(), P1, HERO),
        "its Unlucky outcomes opened it"
    );
    mark(
        &mut s,
        &hero,
        HeroicMemory {
            mighty: Some(true),
            ..HeroicMemory::default()
        },
    );
    assert!(heroic_mighty(s.state(), P1, HERO), "marked Mighty");
}

/// R7760010: on the field, Mighty when it resolved Mighty; in a graveyard or deck it is not counted, and the
/// opponent's Mighty copy is not the player's.
#[test]
fn r7760010_on_the_field_when_it_resolved_mighty_and_nowhere_else() {
    let mut s = board(json!({ "field": [HERO], "graveyard": [HERO], "library": [HERO, PLAIN] }));
    let on_field = ids_with_def(
        &s.state().players[P1]
            .units
            .iter()
            .flatten()
            .flatten()
            .cloned()
            .collect::<Vec<_>>(),
        HERO,
    )
    .remove(0);
    assert!(
        !heroic_mighty(s.state(), P1, HERO),
        "it resolved at its normal price"
    );
    let dead = ids_with_def(&s.pile(P1, "graveyard"), HERO).remove(0);
    let decked = ids_with_def(&s.pile(P1, "library"), HERO).remove(0);
    for id in [&dead, &decked] {
        mark(
            &mut s,
            id,
            HeroicMemory {
                mighty: Some(true),
                ..HeroicMemory::default()
            },
        );
    }
    assert!(
        !heroic_mighty(s.state(), P1, HERO),
        "a graveyard or deck does not count"
    );
    for id in ids_with_def(&s.hand(P2), HERO) {
        mark(
            &mut s,
            &id,
            HeroicMemory {
                mighty: Some(true),
                ..HeroicMemory::default()
            },
        );
    }
    assert!(!heroic_mighty(s.state(), P1, HERO), "the opponent's is theirs");
    assert!(heroic_mighty(s.state(), P2, HERO));
    mark(
        &mut s,
        &on_field,
        HeroicMemory {
            mighty: Some(true),
            ..HeroicMemory::default()
        },
    );
    assert!(heroic_mighty(s.state(), P1, HERO));
}

/// R7760011: from the deck first, its topmost copy, though the graveyard holds one too.
#[test]
fn r7760011_add_takes_the_topmost_copy_from_the_deck_first() {
    let mut s = board(json!({
        "hand": [DISCIPLE],
        "library": [PLAIN, HERO, HERO],
        "graveyard": [HERO],
    }));
    let top = ids_with_def(&s.pile(P1, "library"), HERO).remove(0);
    play_disciple(&mut s);
    assert_eq!(
        ids_with_def(&s.hand(P1), HERO),
        vec![top],
        "the deck's topmost copy"
    );
    assert_eq!(ids_with_def(&s.pile(P1, "library"), HERO).len(), 1);
    assert_eq!(
        ids_with_def(&s.pile(P1, "graveyard"), HERO).len(),
        1,
        "the graveyard's stays"
    );
}

/// R7760011: else the graveyard's newest copy.
#[test]
fn r7760011_then_the_newest_copy_in_the_graveyard() {
    let mut s = board(json!({ "hand": [DISCIPLE], "graveyard": [HERO, PLAIN, HERO] }));
    let newest = ids_with_def(&s.pile(P1, "graveyard"), HERO)
        .pop()
        .expect("two in the graveyard");
    play_disciple(&mut s);
    assert_eq!(ids_with_def(&s.hand(P1), HERO), vec![newest]);
    assert_eq!(ids_with_def(&s.pile(P1, "graveyard"), HERO).len(), 1);
}

/// R7760011: in neither, one is made; the Radiant Disciple's is Radiant, as is a copy it takes.
#[test]
fn r7760011_else_one_is_made_and_radiant_when_asked() {
    let mut s = board(json!({ "hand": [DISCIPLE] }));
    play_disciple(&mut s);
    let made: Vec<CardInstance> = s
        .hand(P1)
        .into_iter()
        .filter(|card| card.def_id == HERO)
        .collect();
    assert_eq!(made.len(), 1, "made");
    assert!(!made[0].radiant);

    let mut s = board(json!({ "hand": [{ "def": DISCIPLE, "radiant": true }], "library": [HERO, PLAIN] }));
    play_disciple(&mut s);
    let taken: Vec<CardInstance> = s
        .hand(P1)
        .into_iter()
        .filter(|card| card.def_id == HERO)
        .collect();
    assert_eq!(taken.len(), 1);
    assert!(taken[0].radiant, "the copy taken from the deck turns Radiant");
    assert!(ids_with_def(&s.pile(P1, "library"), HERO).is_empty());
}
