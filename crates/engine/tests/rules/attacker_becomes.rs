//! R9254007: an attacker a Trap of its window named a new card for becomes it once its attack is over.

use jackioh_engine::effects;
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::combat_reactions::{BIG, PLAIN, THAWER, register_e6_fixtures};
use crate::rules::fixtures::harness::id_at;

/// "Reveals when an enemy Unit attacks: After the attack, transform the attacker into" a `THAWER`.
const SHEEPER: &str = "r9254007-sheeper";
/// The same, into a `BIG`, and "Cancel the attack".
const STOPPER: &str = "r9254007-stopper";
/// An Immutable 2/3.
const FIXED: &str = "r9254007-fixed";
/// A 9/30.
const KILLER: &str = "r9254007-killer";

fn card(id: &str, type_: &str, face: Value) -> CardDef {
    json_as(json!({
        "id": id, "index": id, "name": id, "set": "Core", "type": type_, "tags": [], "rarity": "Common",
        "token": false, "cost": 0, "base": face, "radiant": face,
    }))
}

fn trap(id: &'static str, run: fn() -> Vec<Effect>) -> CardScripts {
    let base = Script {
        triggers: vec![TriggerDef::new(
            id,
            &[GameEventType::AttackDeclared],
            move |_ctx, _event| run(),
        )],
        ..Script::default()
    };
    CardScripts {
        radiant: base.clone(),
        base,
    }
}

fn board(p1: Value, traps: Value) -> Scenario {
    register_e6_fixtures();
    let mut catalog: CardDefs = registered_catalog().clone();
    let text = |keywords: Value| json!({ "keywords": keywords, "text": "" });
    let body = |attack: i32, health: i32, keywords: Value| json!({ "attack": attack, "health": health, "keywords": keywords, "text": "" });
    for def in [
        card(SHEEPER, "Trap", text(json!([]))),
        card(STOPPER, "Trap", text(json!([]))),
        card(FIXED, "Unit", body(2, 3, json!([{ "kind": "Immutable" }]))),
        card(KILLER, "Unit", body(9, 30, json!([]))),
    ] {
        catalog.insert(def.id.clone(), def);
    }
    register_catalog(catalog);
    let mut scripts: IndexMap<String, CardScripts> = registered_scripts().clone();
    scripts.insert(
        SHEEPER.into(),
        trap(SHEEPER, || vec![effects::attacker_becomes(THAWER)]),
    );
    scripts.insert(
        STOPPER.into(),
        trap(STOPPER, || {
            vec![
                effects::attacker_becomes(BIG),
                effects::cancel_attack(Default::default()),
            ]
        }),
    );
    register_scripts(scripts);
    scenario(json!({
        "seed": "r9254007", "active": "p1",
        "p1": { "field": p1, "library": [PLAIN, PLAIN, PLAIN] },
        "p2": { "field": [BIG, KILLER], "backrow": traps, "library": [PLAIN, PLAIN, PLAIN] },
    }))
}

/// p1's first Unit attacks p2's in `lane`: what stands in its lane afterwards, and the damage it dealt.
fn after(attacker: &str, lane: i32, traps: Value) -> (Option<String>, i32) {
    let mut s = board(json!([attacker, PLAIN]), traps);
    let (from, to) = (id_at(&s, P1, 1), id_at(&s, P2, lane));
    s.attack(from.as_str(), to.as_str());
    let stands = s.unit(P1, 1).map(|unit| unit.def_id);
    (stands, s.card(to.as_str()).damage)
}

#[test]
fn r9254007_the_attacker_becomes_the_card_once_its_attack_is_over() {
    let becomes = |def: &str, dealt: i32| (Some(def.to_string()), dealt);
    assert_eq!(after(PLAIN, 1, json!([])), becomes(PLAIN, 2));
    assert_eq!(
        after(PLAIN, 1, json!([SHEEPER])),
        becomes(THAWER, 2),
        "it hit as what it was"
    );
    assert_eq!(
        after(PLAIN, 1, json!([STOPPER])),
        becomes(BIG, 0),
        "its attack ended without a hit"
    );
    assert_eq!(
        after(FIXED, 1, json!([SHEEPER])),
        becomes(FIXED, 2),
        "an Immutable Unit stays itself"
    );
    assert_eq!(
        after(PLAIN, 2, json!([SHEEPER])),
        (None, 2),
        "one that died stays dead"
    );
    assert_eq!(
        after(PLAIN, 1, json!([SHEEPER, STOPPER])),
        becomes(THAWER, 0),
        "the first has it"
    );
}

#[test]
fn r9254007_only_that_attacks_attacker_changes_and_its_next_attack_is_its_own() {
    let mut s = board(json!([PLAIN, PLAIN]), json!([SHEEPER]));
    let to = id_at(&s, P2, 1);
    for lane in [2, 1] {
        let from = id_at(&s, P1, lane);
        s.attack(from.as_str(), to.as_str());
    }
    let stands = [1, 2].map(|lane| s.unit(P1, lane).expect("it stands").def_id);
    assert_eq!(stands, [PLAIN, THAWER]);
    assert!(s.state().declared_attack.is_none());
}
