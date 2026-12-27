//! VG+ S02's engine pieces (R9663030, R9663032, R9663035) on `vgp-s02-` fixtures.

use jackioh_engine::effects::{
    GrantCombatKeywordsArgs, PILE_MOVE_ABILITY, RAISE_FROM_PILE_ABILITY, ReturnToAttackArgs, TargetSpec,
    grant_combat_keywords_next_turn, pile_move_decl, random_pool_keywords, return_to_attack,
};
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;
use jackioh_engine::zones::{beneath_at, card_at};

use crate::rules::fixtures::harness::{both, setup_catalog};

const UNIT: &str = "vgp-s02-unit";
const STUCK: &str = "vgp-s02-stuck";
/// (0) 3/3 with Indestructible. Cry: every combat keyword to itself.
const IRON: &str = "vgp-s02-iron";
/// (0) Spell: return your first Unit to your hand to attack from there.
const RETURN: &str = "vgp-s02-return";
const MOVER: &str = "vgp-s02-mover";
const FRAGILE: &str = "vgp-s02-fragile";
const BLANK: &str = "vgp-s02-blank";

const MOVES: i32 = 2;

fn card(index: u32, id: &str, type_: &str, keywords: Value) -> CardDef {
    let mut face = json!({ "keywords": keywords, "text": id });
    if type_ == "Unit" {
        face["attack"] = json!(3);
        face["health"] = json!(3);
    }
    json_as(json!({
        "id": id,
        "index": index.to_string(),
        "name": format!("{id} (VG+ fixture)"),
        "set": "Core",
        "type": type_,
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": 0,
        "base": face.clone(),
        "radiant": face,
    }))
}

fn first_unit(ctx: &EffectContext<'_>) -> TargetSpec {
    let unit = jackioh_engine::zones::active_units_of(ctx.state, ctx.controller)[0];
    TargetSpec::Instance {
        instance_id: unit.id.clone(),
    }
}

fn register() {
    setup_catalog();
    let mut catalog: CardDefs = registered_catalog().clone();
    for def in [
        card(9663001, UNIT, "Unit", json!([])),
        card(9663002, STUCK, "Unit", json!([{ "kind": "Can't attack" }])),
        card(9663003, IRON, "Unit", json!([{ "kind": "Indestructible" }])),
        card(9663004, RETURN, "Spell", json!([])),
        card(9663006, MOVER, "Field Spell", json!([{ "kind": "Stack" }])),
        card(
            9663007,
            FRAGILE,
            "Field Spell",
            json!([{ "kind": "Durability", "n": 1 }]),
        ),
        card(9663008, BLANK, "Spell", json!([])),
    ] {
        catalog.insert(def.id.clone(), def);
    }
    register_catalog(catalog);
    let mut scripts: IndexMap<String, CardScripts> = registered_scripts().clone();
    for id in [UNIT, STUCK, FRAGILE, BLANK] {
        scripts.insert(id.to_string(), both(Script::default()));
    }
    scripts.insert(
        RETURN.to_string(),
        both(Script {
            cry: Some(hook(|ctx| {
                vec![return_to_attack(ReturnToAttackArgs {
                    target: first_unit(ctx),
                    radiant: None,
                })]
            })),
            ..Script::default()
        }),
    );
    scripts.insert(
        IRON.to_string(),
        both(Script {
            cry: Some(hook(|_ctx| {
                vec![grant_combat_keywords_next_turn(GrantCombatKeywordsArgs {
                    target: TargetSpec::SelfCard,
                })]
            })),
            ..Script::default()
        }),
    );
    scripts.insert(
        MOVER.to_string(),
        both(Script {
            activations: vec![pile_move_decl(MOVES)],
            ..Script::default()
        }),
    );
    register_scripts(scripts);
}

fn board(p1: Value) -> Scenario {
    register();
    let library = json!([BLANK, BLANK, BLANK, BLANK]);
    let mut side = json!({ "library": library });
    for (key, value) in p1.as_object().into_iter().flatten() {
        side[key] = value.clone();
    }
    let mut s = scenario(json!({
        "seed": "vgp-s02",
        "p1": side,
        "p2": { "library": library, "hand": [BLANK] },
    }));
    for player in [P1, P2] {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s
}

fn hand_attacks(s: &Scenario, id: &str) -> usize {
    s.offered(P1)
        .iter()
        .filter(|action| matches!(action, ActionBody::Attack { attacker_id, .. } if attacker_id == id))
        .count()
}

#[test]
fn r9663030_an_attack_from_the_hand_is_listed_spent_and_resummoned() {
    let mut s = board(json!({ "field": [{ "def": UNIT, "lane": 2 }], "hand": [RETURN, BLANK] }));
    let id = s.unit_at(P1, 2).id;
    s.play(RETURN, json!({}));
    assert_eq!(s.card(id.as_str()).zone, Zone::Hand { player: P1 });
    assert_eq!(hand_attacks(&s, &id), 1, "the enemy hero");
    let strike = ActionBody::Attack {
        attacker_id: id.clone(),
        target_id: "hero-p2".to_string(),
    };
    s.act(strike, P1, "attack from the hand");
    assert_eq!(s.unit_at(P1, 1).id, id, "the leftmost open zone (R64)");
    assert_eq!(hand_attacks(&s, &id), 0);
}

/// The forecast's monitor (I18) holds the attack to what `combat_forecast` said of it.
fn judged_attack(s: &mut Scenario, id: &str, target: &str) {
    let entry = combat_forecast(s.state(), P1)
        .attacks
        .into_iter()
        .find(|entry| entry.attacker_id == id && entry.target_id == target)
        .expect("a forecast attack");
    assert!(entry.survives, "nothing strikes back at a hand");
    let from = s.events().len();
    let strike = ActionBody::Attack {
        attacker_id: id.to_string(),
        target_id: target.to_string(),
    };
    s.act(strike, P1, "attack from the hand");
    let played = PlayedAttack::read(&s.events()[from..], s.state(), id, target, &[]);
    assert_eq!(played, PlayedAttack::forecast(&entry));
}

#[test]
fn r9663030_its_attack_does_what_the_forecast_says_with_no_zone_open_and_as_it_wins() {
    let full: Vec<Value> = (1..=5).map(|lane| json!({ "def": UNIT, "lane": lane })).collect();
    for lethal in [false, true] {
        let mut s = board(json!({ "field": full, "hand": [RETURN, BLANK] }));
        let id = s.unit_at(P1, 1).id;
        s.play(RETURN, json!({}));
        if lethal {
            s.state_mut().players[P2].hero.health = 1;
        } else {
            lock_zone(
                s.state_mut(),
                ZoneRef {
                    player: P1,
                    row: Row::Units,
                    lane: 1,
                },
            );
        }
        judged_attack(&mut s, &id, "hero-p2");
        assert_eq!(s.state().result.is_some(), lethal);
        assert_eq!(s.card(id.as_str()).zone, Zone::Hand { player: P1 });
    }
}

#[test]
fn r9663030_a_unit_that_cannot_attack_has_none_to_make() {
    let mut s = board(json!({ "field": [{ "def": STUCK, "lane": 1 }], "hand": [RETURN, BLANK] }));
    let id = s.unit_at(P1, 1).id;
    s.play(RETURN, json!({}));
    assert_eq!(hand_attacks(&s, &id), 0);
}

#[test]
fn r9663035_the_card_above_brings_it_back_and_spends_no_durability() {
    let mut s = board(json!({
        "backrow": [{ "def": FRAGILE, "lane": 1 }, { "def": MOVER, "lane": 1, "stack": true }],
        "hand": [BLANK],
    }));
    let slot = ZoneSlot {
        player: P1,
        row: Row::Backrow,
        lane: 1,
    };
    s.activate(MOVER, json!({ "ability": PILE_MOVE_ABILITY }));
    assert_eq!(
        card_at(s.state(), slot).map(|card| card.def_id.as_str()),
        Some(FRAGILE)
    );
    s.activate(FRAGILE, json!({ "ability": RAISE_FROM_PILE_ABILITY }));
    assert_eq!(
        card_at(s.state(), slot).map(|card| card.def_id.as_str()),
        Some(MOVER)
    );
    let under = &beneath_at(s.state(), slot)[0];
    assert_eq!(under.durability_spent, None);
    s.expect_refused(|s| s.activate(MOVER, json!({ "ability": PILE_MOVE_ABILITY })));
}

#[test]
fn r9663032_an_indestructible_unit_gains_every_one_but_taunt() {
    let mut s = board(json!({ "hand": [IRON, BLANK] }));
    s.play(IRON, json!({ "zone": 1 }));
    let held = s.stats(IRON).keywords;
    let missing: Vec<KeywordKind> = random_pool_keywords()
        .iter()
        .map(Keyword::kind)
        .filter(|kind| !has_keyword(&held, *kind))
        .collect();
    assert_eq!(missing, vec![KeywordKind::Taunt]);
}
