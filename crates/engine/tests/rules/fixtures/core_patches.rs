//! Engine fixtures for Core patches and cosmetics: R429's play count (`timesPlayed`), a return's kept price
//! (R766, #557) and R437's mark. Ids `cp-` from 4400, clear of other files'.

#![expect(
    non_upper_case_globals,
    reason = "a fixture card's static is named as its card, as a value"
)]

use std::sync::LazyLock;

use jackioh_engine::effects::{damage, delay};
use jackioh_engine::testkit::*;

use super::harness::both;

/// A cost-1 Core Common, faces alike: a Unit is 1/1 unless `extra` sets `attack` or `health`, its other
/// keys over the def.
fn def(name: &str, index: i32, type_: &str, extra: Value) -> CardDef {
    let mut rest = if extra.is_object() { extra } else { json!({}) };
    let attack = rest
        .as_object_mut()
        .and_then(|object| object.remove("attack"))
        .and_then(|v| v.as_i64())
        .map_or(1, |n| n as i32);
    let health = rest
        .as_object_mut()
        .and_then(|object| object.remove("health"))
        .and_then(|v| v.as_i64())
        .map_or(1, |n| n as i32);
    let face = if type_ == "Unit" {
        json!({ "attack": attack, "health": health, "keywords": [], "text": name })
    } else {
        json!({ "keywords": [], "text": name })
    };
    let mut base = json!({
        "id": format!("cp-{name}"),
        "index": index.to_string(),
        "name": format!("{name} (core patches)"),
        "set": "Core",
        "type": type_,
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": 1,
        "base": face,
        "radiant": face,
    });
    if let (Some(target), Value::Object(rest)) = (base.as_object_mut(), rest) {
        for (key, value) in rest {
            target.insert(key, value);
        }
    }
    json_as(base)
}

/// A Spell whose plays the engine counts (R429).
pub static counted: LazyLock<CardDef> = LazyLock::new(|| def("counted", 4401, "Spell", json!({})));
/// A Spell that does not.
pub static uncounted: LazyLock<CardDef> = LazyLock::new(|| def("uncounted", 4402, "Spell", json!({})));
/// A Unit whose Cry marks an enemy permanent for a hit at its controller's next turn (R437).
pub static marker: LazyLock<CardDef> = LazyLock::new(|| def("marker", 4403, "Unit", json!({ "health": 3 })));
/// A blank Trap: a face-down card to mark (R33).
pub static quiet_trap: LazyLock<CardDef> = LazyLock::new(|| def("quiet-trap", 4404, "Trap", json!({})));
/// R429, R766: a Spell whose end-of-turn return keeps its played climb (`StaticFlags.returnKeepsPrice`, #31
/// KY's Math Equation's shape). Its return is empty, so the note's lifetime reads in the graveyard.
pub static priced_return: LazyLock<CardDef> =
    LazyLock::new(|| def("priced-return", 4405, "Spell", json!({})));
/// That return without the flag (#23 Reoccurring Dream's shape).
pub static plain_return: LazyLock<CardDef> = LazyLock::new(|| def("plain-return", 4406, "Spell", json!({})));

pub static CORE_PATCH_DEFS: LazyLock<Vec<CardDef>> = LazyLock::new(|| {
    vec![
        counted.clone(),
        uncounted.clone(),
        marker.clone(),
        quiet_trap.clone(),
        priced_return.clone(),
        plain_return.clone(),
    ]
});

pub fn core_patch_catalog() -> CardDefs {
    CORE_PATCH_DEFS
        .iter()
        .map(|card| (card.id.clone(), card.clone()))
        .collect()
}

/// R437: the mark `marker`'s delayed hit leaves.
pub const TEST_MARK: MarkSpec = MarkSpec {
    mark: "hit",
    color: "green",
};

const HIT: &str = "hit";

fn marker_script() -> Script {
    Script {
        targets: vec![TargetDecl::target(
            1,
            1,
            json!({ "side": "enemy", "of": ["unit", "backrow"] }),
        )],
        cry: Some(hook(|ctx| {
            let Some(Selection::Instance { instance_id }) = ctx.targets.first() else {
                return vec![];
            };
            vec![delay(json_as(json!({
                "at": { "phase": "start", "player": "self" },
                "step": HIT,
                "hook": RESUME_HOOK,
                "data": { "target": instance_id },
                "watch": instance_id,
                "mark": TEST_MARK,
            })))]
        })),
        resume: IndexMap::from([(
            HIT,
            hook(|ctx| match ctx.data.get("target").and_then(Value::as_str) {
                Some(target) => vec![damage(json_as(json!({
                    "to": { "of": "instance", "instanceId": target },
                    "amount": 1,
                })))],
                None => vec![],
            }),
        )]),
        ..Script::default()
    }
}

pub static CORE_PATCH_SCRIPTS: LazyLock<IndexMap<String, CardScripts>> = LazyLock::new(|| {
    IndexMap::from([
        (
            counted.id.clone(),
            both(Script {
                static_flags: Some(StaticFlags {
                    counts_plays: Some(true),
                    ..StaticFlags::default()
                }),
                cry: Some(hook(|_ctx| vec![])),
                ..Script::default()
            }),
        ),
        (
            uncounted.id.clone(),
            both(Script {
                cry: Some(hook(|_ctx| vec![])),
                ..Script::default()
            }),
        ),
        (marker.id.clone(), both(marker_script())),
        (quiet_trap.id.clone(), both(Script::default())),
        (
            priced_return.id.clone(),
            both(Script {
                static_flags: Some(StaticFlags {
                    return_keeps_price: Some(true),
                    ..StaticFlags::default()
                }),
                cry: Some(hook(|_ctx| vec![])),
                end_of_turn: Some(hook(|_ctx| vec![])),
                ..Script::default()
            }),
        ),
        (
            plain_return.id.clone(),
            both(Script {
                cry: Some(hook(|_ctx| vec![])),
                end_of_turn: Some(hook(|_ctx| vec![])),
                ..Script::default()
            }),
        ),
    ])
});
