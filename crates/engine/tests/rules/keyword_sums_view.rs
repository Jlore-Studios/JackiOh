//! R8396000: a keyword that sums across sources is viewed once, at its sum, on `ks-` fixtures. The layers still
//! keep the entries apart, so `crit_on` and the rolls read the same sum.

use jackioh_engine::crit::crit_on;
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::harness::{live, live_mut, setup_catalog};

/// A (0) 1/5 Unit printing Crit 5.
const CRITTER: &str = "ks-critter";
/// A (0) 1/5 Unit printing Armor 2.
const ARMORED: &str = "ks-armored";
/// A (0) 1/5 Unit printing Durability 3.
const WORN: &str = "ks-worn";
/// A (0) 1/5 Unit printing Lucky 1.
const LUCKY: &str = "ks-lucky";
/// A (0) 1/5 Unit printing Unlucky 1.
const JINXED: &str = "ks-jinxed";
/// A (0) 1/5 Unit printing Spell Damage +1.
const SPELLY: &str = "ks-spelly";
/// A (0) 1/5 Unit printing Taunt, Crit 5, Rush and Armor 1.
const MIXED: &str = "ks-mixed";
/// A Field Spell printing Durability 2.
const FIELD: &str = "ks-field";
/// A Field Spell holding Durability and Armor, so the backrow fold has an Armor to sum.
const FIELD_ARMORED: &str = "ks-field-armored";

const PRINTED_CRIT: i32 = 5;
const GIVEN_CRIT: i32 = 5;
const AURA_CRIT: i32 = 50;
const SUMMED_CRIT: i32 = PRINTED_CRIT + GIVEN_CRIT + AURA_CRIT;
const PRINTED_ARMOR: i32 = 2;
const GIVEN_ARMOR: i32 = 3;
const PRINTED_DURABILITY: i32 = 3;
const GIVEN_DURABILITY: i32 = 2;
const FIELD_DURABILITY: i32 = 2;
const PRINTED_LUCK: i32 = 1;
const GIVEN_LUCK: i32 = 2;
const PRINTED_SPELL_DAMAGE: i32 = 1;
const GIVEN_SPELL_DAMAGE: i32 = 2;

fn card(index: u32, id: &str, type_: &str, printed: Vec<Value>) -> CardDef {
    let face = if type_ == "Unit" {
        json!({ "attack": 1, "health": 5, "keywords": printed, "text": id })
    } else {
        json!({ "keywords": printed, "text": id })
    };
    json_as(json!({
        "id": id,
        "index": index.to_string(),
        "name": format!("{id} (summed keyword fixture)"),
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

fn numbered(kind: &str, n: i32) -> Value {
    json!({ "kind": kind, "n": n })
}

fn defs() -> Vec<CardDef> {
    vec![
        card(8396200, CRITTER, "Unit", vec![numbered("Crit", PRINTED_CRIT)]),
        card(8396201, ARMORED, "Unit", vec![numbered("Armor", PRINTED_ARMOR)]),
        card(
            8396202,
            WORN,
            "Unit",
            vec![numbered("Durability", PRINTED_DURABILITY)],
        ),
        card(8396203, LUCKY, "Unit", vec![numbered("Lucky", PRINTED_LUCK)]),
        card(8396204, JINXED, "Unit", vec![numbered("Unlucky", PRINTED_LUCK)]),
        card(
            8396205,
            SPELLY,
            "Unit",
            vec![numbered("Spell Damage", PRINTED_SPELL_DAMAGE)],
        ),
        card(
            8396206,
            MIXED,
            "Unit",
            vec![
                json!({ "kind": "Taunt" }),
                numbered("Crit", PRINTED_CRIT),
                json!({ "kind": "Rush" }),
                numbered("Armor", 1),
            ],
        ),
        card(
            8396207,
            FIELD,
            "Field Spell",
            vec![numbered("Durability", FIELD_DURABILITY)],
        ),
        card(
            8396208,
            FIELD_ARMORED,
            "Field Spell",
            vec![
                numbered("Durability", FIELD_DURABILITY),
                numbered("Armor", PRINTED_ARMOR),
            ],
        ),
    ]
}

fn board(seed: &str, p1: Value) -> Scenario {
    setup_catalog();
    let mut catalog: CardDefs = registered_catalog().clone();
    for def in defs() {
        catalog.insert(def.id.clone(), def);
    }
    register_catalog(catalog);
    let mut p1 = p1;
    p1["library"] = json!([]);
    if p1.get("hand").is_none() {
        p1["hand"] = json!([]);
    }
    let mut s = scenario(json!({
        "seed": seed,
        "active": "p1",
        "p1": p1,
        "p2": { "hand": [], "library": [] },
    }));
    for player in [P1, P2] {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s
}

fn shown(s: &Scenario) -> Vec<Keyword> {
    let id = s.unit_at(P1, 1).id;
    s.view(P1)
        .you
        .units
        .iter()
        .flatten()
        .find(|unit| unit.instance_id == id)
        .map(|unit| unit.keywords.clone())
        .unwrap_or_else(|| panic!("the view shows no Unit {id}"))
}

fn give(s: &mut Scenario, keyword: Keyword) {
    let id = s.unit_at(P1, 1).id;
    live_mut(s.state_mut(), id.as_str())
        .granted_keywords
        .push(keyword);
}

fn lend(s: &mut Scenario, keyword: Keyword) {
    s.state_mut().players.p1.mods.push(PlayerModifier {
        id: "r8396000".to_string(),
        expiry: ModifierExpiry::Never,
        kind: ModifierKind::UnitsHaveKeyword {
            keyword,
            from_spell: None,
        },
    });
}

fn count_of(keywords: &[Keyword], kind: KeywordKind) -> usize {
    keywords.iter().filter(|keyword| keyword.kind() == kind).count()
}

#[test]
fn r8396000_a_unit_views_its_crit_once_summed() {
    let mut s = board("r8396000-crit", json!({ "field": [CRITTER] }));
    give(&mut s, Keyword::Crit { n: GIVEN_CRIT });
    lend(&mut s, Keyword::Crit { n: AURA_CRIT });
    let keywords = shown(&s);
    assert_eq!(count_of(&keywords, KeywordKind::Crit), 1, "{keywords:?}");
    assert!(
        keywords.contains(&Keyword::Crit { n: SUMMED_CRIT }),
        "{keywords:?}"
    );
    let id = s.unit_at(P1, 1).id;
    assert_eq!(crit_on(s.state(), &live(s.state(), id.as_str())), SUMMED_CRIT);
}

#[test]
fn r8396000_the_sum_sits_at_the_first_entrys_place_and_the_rest_keep_theirs() {
    let mut s = board("r8396000-place", json!({ "field": [MIXED] }));
    give(&mut s, Keyword::Crit { n: GIVEN_CRIT });
    give(&mut s, Keyword::Armor { n: 1 });
    let keywords = shown(&s);
    let kinds: Vec<KeywordKind> = keywords.iter().map(Keyword::kind).collect();
    assert_eq!(
        kinds,
        vec![
            KeywordKind::Taunt,
            KeywordKind::Crit,
            KeywordKind::Rush,
            KeywordKind::Armor
        ],
        "{keywords:?}"
    );
    assert_eq!(
        keywords[1],
        Keyword::Crit {
            n: PRINTED_CRIT + GIVEN_CRIT
        }
    );
    assert_eq!(keywords[3], Keyword::Armor { n: 2 });
}

#[test]
fn r8396000_a_unit_views_its_armor_once_summed() {
    let mut s = board("r8396000-armor", json!({ "field": [ARMORED] }));
    give(&mut s, Keyword::Armor { n: GIVEN_ARMOR });
    let keywords = shown(&s);
    assert_eq!(count_of(&keywords, KeywordKind::Armor), 1, "{keywords:?}");
    assert!(
        keywords.contains(&Keyword::Armor {
            n: PRINTED_ARMOR + GIVEN_ARMOR
        }),
        "{keywords:?}"
    );
}

#[test]
fn r8396000_a_unit_views_its_durability_once_with_the_count_left() {
    let mut s = board("r8396000-durability", json!({ "field": [WORN] }));
    give(&mut s, Keyword::Durability { n: GIVEN_DURABILITY });
    let all = PRINTED_DURABILITY + GIVEN_DURABILITY;
    assert!(shown(&s).contains(&Keyword::Durability { n: all }));
    let id = s.unit_at(P1, 1).id;
    live_mut(s.state_mut(), id.as_str()).durability_spent = Some(1);
    let keywords = shown(&s);
    assert_eq!(count_of(&keywords, KeywordKind::Durability), 1, "{keywords:?}");
    assert!(
        keywords.contains(&Keyword::Durability { n: all - 1 }),
        "{keywords:?}"
    );
}

#[test]
fn r8396000_a_spent_out_durability_still_shows_its_zero() {
    let mut s = board("r8396000-spent", json!({ "field": [WORN] }));
    let id = s.unit_at(P1, 1).id;
    live_mut(s.state_mut(), id.as_str()).durability_spent = Some(PRINTED_DURABILITY);
    assert!(shown(&s).contains(&Keyword::Durability { n: 0 }));
}

#[test]
fn r8396000_lucky_and_unlucky_each_fold_into_themselves() {
    let mut s = board("r8396000-lucky", json!({ "field": [LUCKY] }));
    give(&mut s, Keyword::Lucky { n: GIVEN_LUCK });
    let keywords = shown(&s);
    assert_eq!(count_of(&keywords, KeywordKind::Lucky), 1, "{keywords:?}");
    assert!(
        keywords.contains(&Keyword::Lucky {
            n: PRINTED_LUCK + GIVEN_LUCK
        }),
        "{keywords:?}"
    );
    let mut s = board("r8396000-unlucky", json!({ "field": [JINXED] }));
    give(&mut s, Keyword::Unlucky { n: GIVEN_LUCK });
    let keywords = shown(&s);
    assert_eq!(count_of(&keywords, KeywordKind::Unlucky), 1, "{keywords:?}");
    assert!(
        keywords.contains(&Keyword::Unlucky {
            n: PRINTED_LUCK + GIVEN_LUCK
        }),
        "{keywords:?}"
    );
    assert_eq!(count_of(&keywords, KeywordKind::Lucky), 0, "{keywords:?}");
}

#[test]
fn r8396000_a_unit_views_its_spell_damage_once_summed() {
    let mut s = board("r8396000-spell-damage", json!({ "field": [SPELLY] }));
    give(
        &mut s,
        Keyword::SpellDamage {
            n: GIVEN_SPELL_DAMAGE,
        },
    );
    let keywords = shown(&s);
    assert_eq!(count_of(&keywords, KeywordKind::SpellDamage), 1, "{keywords:?}");
    assert!(
        keywords.contains(&Keyword::SpellDamage {
            n: PRINTED_SPELL_DAMAGE + GIVEN_SPELL_DAMAGE
        }),
        "{keywords:?}"
    );
}

#[test]
fn r8396000_a_sum_of_zero_shows_nothing() {
    let mut s = board("r8396000-zero", json!({ "field": [CRITTER] }));
    give(&mut s, Keyword::Crit { n: -PRINTED_CRIT });
    let keywords = shown(&s);
    assert_eq!(count_of(&keywords, KeywordKind::Crit), 0, "{keywords:?}");
    let id = s.unit_at(P1, 1).id;
    assert_eq!(crit_on(s.state(), &live(s.state(), id.as_str())), 0);
}

#[test]
fn r8396000_a_hand_card_views_its_crit_once_summed() {
    let mut s = board("r8396000-hand", json!({ "hand": [CRITTER] }));
    let id = s.state().players.p1.hand[0].id.clone();
    live_mut(s.state_mut(), id.as_str())
        .granted_keywords
        .push(Keyword::Crit { n: GIVEN_CRIT });
    let HandView::Cards(hand) = s.view(P1).you.hand else {
        panic!("the viewer's own hand is shown in full");
    };
    let keywords = hand
        .iter()
        .find(|card| card.instance_id == id)
        .and_then(|card| card.keywords.clone())
        .unwrap_or_else(|| panic!("the hand card names its keywords"));
    assert_eq!(
        keywords,
        vec![Keyword::Crit {
            n: PRINTED_CRIT + GIVEN_CRIT
        }]
    );
}

#[test]
fn r8396000_a_face_up_backrow_card_views_its_durability_once() {
    let mut s = board(
        "r8396000-backrow",
        json!({ "backrow": [{ "def": FIELD, "faceUp": true }] }),
    );
    let id = s
        .backrow(P1, 1)
        .unwrap_or_else(|| panic!("setup: no Field Spell in p1's backrow lane 1"))
        .id;
    live_mut(s.state_mut(), id.as_str())
        .granted_keywords
        .push(Keyword::Durability { n: GIVEN_DURABILITY });
    let view = s.view(P1);
    let keywords = view
        .you
        .backrow
        .iter()
        .flatten()
        .find_map(|entry| match entry {
            BackrowView::Public(shown) if shown.instance_id == id => shown.keywords.clone(),
            _ => None,
        })
        .unwrap_or_else(|| panic!("the view shows no keywords on {id}"));
    assert_eq!(
        keywords,
        vec![Keyword::Durability {
            n: FIELD_DURABILITY + GIVEN_DURABILITY
        }]
    );
}

#[test]
fn r8396000_a_face_up_backrow_card_views_its_summed_armor_once() {
    let mut s = board(
        "r8396000-backrow-armor",
        json!({ "backrow": [{ "def": FIELD_ARMORED, "faceUp": true }] }),
    );
    let id = s
        .backrow(P1, 1)
        .unwrap_or_else(|| panic!("setup: no Field Spell in p1's backrow lane 1"))
        .id;
    live_mut(s.state_mut(), id.as_str())
        .granted_keywords
        .push(Keyword::Armor { n: GIVEN_ARMOR });
    let view = s.view(P1);
    let keywords = view
        .you
        .backrow
        .iter()
        .flatten()
        .find_map(|entry| match entry {
            BackrowView::Public(shown) if shown.instance_id == id => shown.keywords.clone(),
            _ => None,
        })
        .unwrap_or_else(|| panic!("the view shows no keywords on {id}"));
    assert_eq!(count_of(&keywords, KeywordKind::Armor), 1, "{keywords:?}");
    assert_eq!(
        keywords,
        vec![
            Keyword::Durability { n: FIELD_DURABILITY },
            Keyword::Armor {
                n: PRINTED_ARMOR + GIVEN_ARMOR
            },
        ]
    );
}
