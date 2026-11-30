//! Script-less defs for engine tests (BUILD §0), JSON overrides (`json!({ "cost": 3 })`) laid over the
//! defaults by key. Surface: docs/v0.3.0/SURFACE.md §4.1, §8.

use jackioh_engine::testkit::*;

use super::harness::spread;

fn take(overrides: &mut Value, key: &str) -> Option<Value> {
    overrides.as_object_mut().and_then(|object| object.remove(key))
}

/// A vanilla Unit `fx-<index>`, 2/2 unless `overrides` sets `attack`/`health` (Radiant doubles them); its
/// `keywords` go on both faces.
pub fn unit_def(index: i32, overrides: Value) -> CardDef {
    let mut rest = if overrides.is_object() {
        overrides
    } else {
        json!({})
    };
    let attack = take(&mut rest, "attack")
        .and_then(|v| v.as_i64())
        .map_or(2, |n| n as i32);
    let health = take(&mut rest, "health")
        .and_then(|v| v.as_i64())
        .map_or(2, |n| n as i32);
    let keywords = take(&mut rest, "keywords").unwrap_or_else(|| json!([]));
    json_as(spread(
        json!({
            "id": format!("fx-{index}"),
            "index": index.to_string(),
            "name": format!("Fixture Unit {index}"),
            "set": "Core",
            "type": "Unit",
            "tags": [],
            "rarity": "Common",
            "token": false,
            "cost": 1,
            "base": { "attack": attack, "health": health, "keywords": keywords, "text": "vanilla" },
            "radiant": { "attack": attack * 2, "health": health * 2, "keywords": keywords, "text": "vanilla" },
        }),
        rest,
    ))
}

/// A do-nothing Spell `fx-<index>`, `overrides` over it.
pub fn spell_def(index: i32, overrides: Value) -> CardDef {
    json_as(spread(
        json!({
            "id": format!("fx-{index}"),
            "index": index.to_string(),
            "name": format!("Fixture Spell {index}"),
            "set": "Core",
            "type": "Spell",
            "tags": [],
            "rarity": "Common",
            "token": false,
            "cost": 1,
            "base": { "keywords": [], "text": "does nothing" },
            "radiant": { "keywords": [], "text": "does nothing" },
        }),
        overrides,
    ))
}

/// A 3/3 Rush unit token `fx-token-<name>`.
pub fn token_def(name: &str, tags: impl Into<Vec<Tag>>) -> CardDef {
    let tags: Vec<Tag> = tags.into();
    json_as(json!({
        "id": format!("fx-token-{name}"),
        "index": format!("T-{name}"),
        "name": format!("Fixture {name} Token"),
        "set": "Core",
        "type": "Unit",
        "tags": tags,
        "rarity": "Token",
        "token": true,
        "cost": 1,
        "base": { "attack": 3, "health": 3, "keywords": [{ "kind": "Rush" }], "text": "token" },
        // §7: a distinct radiant face (like the real Rush Token's), so a test tells it from the base.
        "radiant": { "attack": 6, "health": 6, "keywords": [{ "kind": "Rush" }], "text": "token" },
    }))
}

/// `count` distinct vanilla units, indexed from `from`.
pub fn vanilla_catalog(count: i32, from: i32) -> CardDefs {
    let mut defs = CardDefs::new();
    for i in from..from + count {
        let def = unit_def(i, json!({}));
        defs.insert(def.id.clone(), def);
    }
    let token = token_def("rush", [Tag::Token]);
    defs.insert(token.id.clone(), token);
    defs
}

/// The first `size` ids of a vanilla catalog: a legal deck.
pub fn vanilla_deck(size: i32, from: i32) -> Vec<String> {
    (0..size).map(|i| format!("fx-{}", from + i)).collect()
}
