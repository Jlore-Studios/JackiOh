//! Cards for Meditative+ batch 07 (#1185): `set_stats_all` (R1185002), `take_to_hand` from the field
//! (R1185003), `raise_times_played` (R429's count, R1185001), `fill_board`'s `chinese` rider and
//! `draw_priced`'s `fillWithCopies` (R1185004). Ids `b7-…` from 11850.

#![expect(
    non_upper_case_globals,
    reason = "a fixture card's static is named as its card, as a value"
)]

use std::sync::LazyLock;

use jackioh_engine::effects;
// Via the prelude (CLAUDE.md rule 5).
use jackioh_engine::prelude::{draw_priced, fill_board, raise_times_played, set_stats_all, take_to_hand};
use jackioh_engine::testkit::*;

use super::harness::both;

/// Harmony Spirit's 3/3.
pub const SET_TO: i32 = 3;
/// Plays the camp adds to a summit's count.
pub const RAISE_BY: i32 = 2;

fn card(index: u32, name: &str, type_: &str, stats: Option<(i32, i32)>, keywords: Value) -> CardDef {
    let (face, radiant) = match stats {
        Some((attack, health)) => (
            json!({ "attack": attack, "health": health, "keywords": keywords, "text": name }),
            json!({ "attack": 2 * attack, "health": 2 * health, "keywords": keywords, "text": name }),
        ),
        None => (
            json!({ "keywords": keywords, "text": name }),
            json!({ "keywords": keywords, "text": name }),
        ),
    };
    json_as(json!({
        "id": format!("b7-{name}"),
        "index": index.to_string(),
        "name": format!("{name} (batch 07 fixture)"),
        "set": "Core",
        "type": type_,
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": 0,
        "base": face,
        "radiant": radiant,
    }))
}

/// M+ #21's Cry: set every other Unit's Attack and Health to 3/3.
pub static harmony: LazyLock<CardDef> =
    LazyLock::new(|| card(11850, "harmony", "Unit", Some((2, 4)), json!([])));
/// Immutable (R23).
pub static stoic: LazyLock<CardDef> = LazyLock::new(|| {
    card(
        11851,
        "stoic",
        "Unit",
        Some((5, 5)),
        json!([{ "kind": "Immutable" }]),
    )
});
/// "Aura: Your other Units have +1/+1" (§10.4 layer 5).
pub static banner: LazyLock<CardDef> =
    LazyLock::new(|| card(11852, "banner", "Unit", Some((1, 1)), json!([])));
/// Ghoul Token: no own Radiant form; its Radiant face doubles its X/X (R349).
pub static ghoul: LazyLock<CardDef> = LazyLock::new(|| {
    json_as(json!({
        "id": "b7-ghoul",
        "index": "T-b7-ghoul",
        "name": "ghoul (batch 07 fixture)",
        "set": "Core",
        "type": "Unit",
        "tags": ["Token"],
        "rarity": "Token",
        "token": true,
        "cost": 0,
        "radiantFallback": true,
        "base": { "attack": 0, "health": 0, "keywords": [], "text": "X/X" },
        "radiant": { "attack": 0, "health": 0, "keywords": [], "text": "X/X" },
    }))
});
/// M+ #24 mode 2 as a Cry: put a chosen enemy Unit into your hand.
pub static kidnapper: LazyLock<CardDef> =
    LazyLock::new(|| card(11853, "kidnapper", "Unit", Some((2, 4)), json!([])));
/// "Put a chosen Unit into your hand. It costs (0)": either side, with a rider.
pub static snatch: LazyLock<CardDef> = LazyLock::new(|| card(11854, "snatch", "Spell", None, json!([])));
/// Counts its plays (`countsPlays`, R429), like a textless M #8 Reach the Summit.
pub static summit: LazyLock<CardDef> = LazyLock::new(|| card(11855, "summit", "Spell", None, json!([])));
/// M+ #1.1 Base Camp: every summit you own gets 2 more plays.
pub static camp: LazyLock<CardDef> = LazyLock::new(|| card(11856, "camp", "Spell", None, json!([])));
/// Counts no plays, so the camp passes it by.
pub static plain_spell: LazyLock<CardDef> =
    LazyLock::new(|| card(11857, "plain-spell", "Spell", None, json!([])));
/// M+ #21 Radiant: fill your board with Rush Tokens in Chinese.
pub static party: LazyLock<CardDef> = LazyLock::new(|| card(11858, "party", "Spell", None, json!([])));
/// M+ #24 mode 4: draw 1, then fill your hand with copies of it.
pub static xerox: LazyLock<CardDef> = LazyLock::new(|| card(11859, "xerox", "Spell", None, json!([])));
/// Cast on draw: 1 to the enemy hero, adding nothing to the hand (R58).
pub static spark: LazyLock<CardDef> = LazyLock::new(|| card(11860, "spark", "Spell", None, json!([])));

static SCRIPTS: LazyLock<IndexMap<String, CardScripts>> = LazyLock::new(|| {
    IndexMap::from([
        (
            harmony.id.clone(),
            both(Script {
                cry: Some(hook(|_ctx| {
                    vec![set_stats_all(json_as(json!({
                        "side": "any",
                        "excludeSelf": true,
                        "attack": SET_TO,
                        "health": SET_TO,
                    })))]
                })),
                ..Script::default()
            }),
        ),
        (
            banner.id.clone(),
            both(Script {
                aura: Some(aura_hook(|a| {
                    let controller = a.self_.controller;
                    let me = a.self_.id.clone();
                    vec![AuraEntry {
                        applies: Box::new(move |unit: &CardInstance| {
                            unit.controller == controller && unit.id != me && unit.zone.z() == ZoneName::Field
                        }),
                        mod_: StatMod {
                            attack: Some(1),
                            max_health: Some(1),
                            ..StatMod::default()
                        },
                    }]
                })),
                ..Script::default()
            }),
        ),
        (
            kidnapper.id.clone(),
            both(Script {
                targets: vec![TargetDecl::target(
                    1,
                    1,
                    json!({ "side": "enemy", "of": ["unit"] }),
                )],
                cry: Some(hook(|_ctx| {
                    vec![take_to_hand(json_as(json!({ "target": { "of": "chosen" } })))]
                })),
                ..Script::default()
            }),
        ),
        (
            snatch.id.clone(),
            both(Script {
                targets: vec![TargetDecl::target(1, 1, json!({ "of": ["unit"] }))],
                cry: Some(hook(|_ctx| {
                    vec![take_to_hand(json_as(
                        json!({ "target": { "of": "chosen" }, "costOverride": 0 }),
                    ))]
                })),
                ..Script::default()
            }),
        ),
        (
            summit.id.clone(),
            both(Script {
                static_flags: Some(StaticFlags {
                    counts_plays: Some(true),
                    ..StaticFlags::default()
                }),
                ..Script::default()
            }),
        ),
        (
            camp.id.clone(),
            both(Script {
                cry: Some(hook(|_ctx| {
                    vec![
                        raise_times_played(json_as(json!({ "defId": "b7-summit", "amount": RAISE_BY }))),
                        raise_times_played(json_as(json!({ "defId": "b7-plain-spell", "amount": RAISE_BY }))),
                    ]
                })),
                ..Script::default()
            }),
        ),
        (
            party.id.clone(),
            both(Script {
                cry: Some(hook(|_ctx| {
                    vec![fill_board(json_as(
                        json!({ "defId": "fx-token-rush", "chinese": true }),
                    ))]
                })),
                ..Script::default()
            }),
        ),
        (
            xerox.id.clone(),
            both(Script {
                cry: Some(hook(|_ctx| {
                    vec![draw_priced(json_as(json!({ "fillWithCopies": true })))]
                })),
                ..Script::default()
            }),
        ),
        (
            spark.id.clone(),
            both(Script {
                static_flags: Some(StaticFlags {
                    cast_on_draw: Some(true),
                    ..StaticFlags::default()
                }),
                cry: Some(hook(|_ctx| {
                    vec![effects::damage(json_as(
                        json!({ "to": { "of": "enemyHero" }, "amount": 1 }),
                    ))]
                })),
                ..Script::default()
            }),
        ),
    ])
});

pub static B07_DEFS: LazyLock<Vec<CardDef>> = LazyLock::new(|| {
    vec![
        harmony.clone(),
        stoic.clone(),
        banner.clone(),
        ghoul.clone(),
        kidnapper.clone(),
        snatch.clone(),
        summit.clone(),
        camp.clone(),
        plain_spell.clone(),
        party.clone(),
        xerox.clone(),
        spark.clone(),
    ]
});

pub fn register_b07_fixtures() {
    super::harness::setup_catalog();
    let mut defs: CardDefs = registered_catalog().clone();
    for def in B07_DEFS.iter() {
        defs.insert(def.id.clone(), def.clone());
    }
    register_catalog(defs);
    let mut merged: IndexMap<String, CardScripts> = registered_scripts().clone();
    merged.extend(SCRIPTS.clone());
    register_scripts(merged);
}
