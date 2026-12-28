//! Cards for Meditative+ MP5 (#1183, docs/meditative-plus-set.md), each cut to one property: the two-pick
//! fuse (R1183001, M+ #2), the autopilot (R1183002, R1183003, M+ #18), the code-block Discover (R1183005,
//! M+ #25). Ids `od-…` from 11830.

#![expect(
    non_upper_case_globals,
    reason = "a fixture card's static is named as its card, as a value"
)]

use std::sync::LazyLock;

use jackioh_engine::effects::{
    add_to_hand, autopilot, choose_mode, choose_target, damage, discover_from_catalog, discovered_code_card,
    fuse_generated, gain_hero_armor,
};
use jackioh_engine::testkit::*;

use super::harness::{both, setup_catalog};

/// The fuse and code fixtures' vanilla units.
pub const FIRST_UNIT: &str = "fx-1";
pub const SECOND_UNIT: &str = "fx-2";

fn spell(name: &str, index: i32, cost: i32, extra: Value) -> CardDef {
    let mut card = json!({
        "id": format!("od-{name}"),
        "index": index.to_string(),
        "name": format!("{name} (outside data)"),
        "set": "Core",
        "type": "Spell",
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": cost,
        "base": { "keywords": [], "text": name },
        "radiant": { "keywords": [], "text": name },
    });
    if let (Some(target), Value::Object(extra)) = (card.as_object_mut(), extra) {
        for (key, value) in extra {
            target.insert(key, value);
        }
    }
    json_as(card)
}

/// M+ #18's last clause: "the AI plays the rest of your turn" (R1183002).
pub static offload: LazyLock<CardDef> = LazyLock::new(|| spell("offload", 11830, 1, json!({})));

/// Cast on draw (§2.4), like M+ #18.
pub static offload_on_draw: LazyLock<CardDef> =
    LazyLock::new(|| spell("offload-on-draw", 11831, 1, json!({})));

/// Adds another of itself to hand: the turn never runs out of plays (`AUTOPILOT_MAX_ACTIONS`, R1183003).
pub static refill: LazyLock<CardDef> = LazyLock::new(|| spell("refill", 11832, 0, json!({})));

/// 3 to a Unit or hero its caster picks (R1183003).
pub static zap: LazyLock<CardDef> = LazyLock::new(|| spell("zap", 11833, 1, json!({})));

/// Asks the opponent (`choose_mode`'s `by: enemy`): the autopilot waits (R1183002).
pub static ask_enemy: LazyLock<CardDef> = LazyLock::new(|| spell("ask-enemy", 11834, 1, json!({})));

/// Fuses the two vanilla units, distinct, at (2) (R1183001).
pub static fuse_two: LazyLock<CardDef> = LazyLock::new(|| spell("fuse-two", 11835, 0, json!({})));

/// Distinct two-pick fuse over one card: the second pick has none (R1183001).
pub static fuse_same: LazyLock<CardDef> = LazyLock::new(|| spell("fuse-same", 11836, 0, json!({})));

/// Code Discover over the catalog, the pick Radiant (R1183005).
pub static code_seer: LazyLock<CardDef> = LazyLock::new(|| spell("code-seer", 11837, 1, json!({})));

/// `zap`'s and `code_seer`'s resume step.
const PICKED: &str = "picked";

pub static OUTSIDE_DATA_SCRIPTS: LazyLock<Vec<(String, CardScripts)>> = LazyLock::new(|| {
    vec![
        (
            offload.id.clone(),
            both(Script {
                cry: Some(hook(|_ctx| vec![autopilot()])),
                ..Script::default()
            }),
        ),
        (
            offload_on_draw.id.clone(),
            both(Script {
                static_flags: Some(StaticFlags {
                    cast_on_draw: Some(true),
                    ..StaticFlags::default()
                }),
                cry: Some(hook(|_ctx| vec![autopilot()])),
                ..Script::default()
            }),
        ),
        (
            refill.id.clone(),
            both(Script {
                cry: Some(hook(|_ctx| {
                    vec![
                        gain_hero_armor(json_as(json!({ "amount": 1 }))),
                        add_to_hand(json_as(json!({ "defId": "od-refill" }))),
                    ]
                })),
                ..Script::default()
            }),
        ),
        (
            zap.id.clone(),
            both(Script {
                cry: Some(hook(|_ctx| {
                    vec![choose_target(json_as(json!({
                        "step": PICKED,
                        "scope": { "side": "any", "of": ["unit", "hero"] },
                    })))]
                })),
                resume: IndexMap::from([(
                    PICKED,
                    hook(|_ctx| vec![damage(json_as(json!({ "to": { "of": "chosen" }, "amount": 3 })))]),
                )]),
                ..Script::default()
            }),
        ),
        (
            ask_enemy.id.clone(),
            both(Script {
                cry: Some(hook(|_ctx| {
                    vec![
                        // Worth playing, so the autopilot does (R9991000).
                        damage(json_as(json!({ "to": { "of": "enemyHero" }, "amount": 3 }))),
                        choose_mode(json_as(json!({
                            "options": ["left", "right"],
                            "step": PICKED,
                            "by": "enemy",
                        }))),
                    ]
                })),
                resume: IndexMap::from([(PICKED, hook(|_ctx| vec![]))]),
                ..Script::default()
            }),
        ),
        (
            fuse_two.id.clone(),
            both(Script {
                cry: Some(hook(|_ctx| {
                    vec![fuse_generated(json_as(json!({
                        "count": 2,
                        "pools": [{ "defId": [FIRST_UNIT, SECOND_UNIT] }, { "defId": [FIRST_UNIT, SECOND_UNIT] }],
                        "distinct": true,
                        "costOverride": 2,
                    })))]
                })),
                ..Script::default()
            }),
        ),
        (
            fuse_same.id.clone(),
            both(Script {
                cry: Some(hook(|_ctx| {
                    vec![fuse_generated(json_as(json!({
                        "count": 2,
                        "pools": [{ "defId": [FIRST_UNIT] }, { "defId": [FIRST_UNIT] }],
                        "distinct": true,
                    })))]
                })),
                ..Script::default()
            }),
        ),
        (
            code_seer.id.clone(),
            both(Script {
                cry: Some(hook(|_ctx| {
                    vec![discover_from_catalog(json_as(
                        json!({ "step": PICKED, "offer": "code" }),
                    ))]
                })),
                resume: IndexMap::from([(
                    PICKED,
                    hook(|ctx| match discovered_code_card(ctx) {
                        Some(picked) => {
                            vec![add_to_hand(json_as(json!({ "defId": picked, "radiant": true })))]
                        }
                        None => vec![],
                    }),
                )]),
                ..Script::default()
            }),
        ),
    ]
});

pub fn register_outside_data() {
    jackioh_ai::register_judge();
    setup_catalog();
    let mut defs: CardDefs = registered_catalog().clone();
    for card in [
        &*offload,
        &*offload_on_draw,
        &*refill,
        &*zap,
        &*ask_enemy,
        &*fuse_two,
        &*fuse_same,
        &*code_seer,
    ] {
        defs.insert(card.id.clone(), card.clone());
    }
    register_catalog(defs);
    let mut scripts: IndexMap<String, CardScripts> = registered_scripts().clone();
    scripts.extend(OUTSIDE_DATA_SCRIPTS.clone());
    register_scripts(scripts);
}
