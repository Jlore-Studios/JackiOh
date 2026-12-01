//! Cards for Classic+ #62 KY's Papaya's curve targeting (SPEC §8.7 row 62, R422; B5 E32) via the real
//! script's engine half: `curve` on the v0.4.0f rules most tests prove (`PAPAYA_RULES_V0_4_0F`: "done", the
//! exiles), `curve_now` on today's (R1704000: four Discovers, the destroys).

use std::sync::LazyLock;

use jackioh_engine::subsystems::papaya::{
    PAPAYA_RULES, PAPAYA_RULES_V0_4_0F, PAPAYA_STEP, papaya_answered_with, papaya_begin_with,
};
use jackioh_engine::testkit::*;

use super::harness::{both, spread};

fn def(id: &str, type_: &str, extra: Value) -> CardDef {
    json_as(spread(
        json!({
            "id": format!("pp-{id}"),
            "index": format!("pp-{id}"),
            "name": format!("{id} (papaya)"),
            "set": "Core",
            "type": type_,
            "tags": [],
            "rarity": "Common",
            "token": false,
            "cost": 1,
            "base": { "keywords": [], "text": id },
            "radiant": { "keywords": [], "text": id },
        }),
        extra,
    ))
}

/// The v0.4.0f curve: both faces one script, the running face picking the rows (R422).
pub fn curve() -> CardDef {
    def("curve", "Spell", json!({}))
}

/// R1704000: the curve Spell as it runs now.
pub fn curve_now() -> CardDef {
    def("curve-now", "Spell", json!({}))
}

/// A plain 2/2 for cells.
pub fn body() -> CardDef {
    def(
        "body",
        "Unit",
        json!({
            "base": { "attack": 2, "health": 2, "keywords": [], "text": "2/2" },
            "radiant": { "attack": 4, "health": 4, "keywords": [], "text": "4/4" },
        }),
    )
}

/// A textless face-down Trap.
pub fn snare() -> CardDef {
    def("snare", "Trap", json!({}))
}

/// A face-up Field Spell in the backrow.
pub fn field() -> CardDef {
    def("field", "Field Spell", json!({}))
}

/// A unit token, gone rather than exiled (R11).
pub fn token() -> CardDef {
    def(
        "token",
        "Unit",
        json!({
            "tags": ["Token"],
            "rarity": "Token",
            "token": true,
            "base": { "attack": 1, "health": 1, "keywords": [], "text": "1/1" },
            "radiant": { "attack": 2, "health": 2, "keywords": [], "text": "2/2" },
        }),
    )
}

/// Quickdraw, for a replayable game's opening hand (R225).
pub fn curve_quickdraw() -> CardDef {
    def("curve-qd", "Spell", json!({}))
}

fn curve_script() -> Script {
    Script {
        cry: Some(hook(|_ctx| papaya_begin_with(PAPAYA_RULES_V0_4_0F))),
        resume: IndexMap::from([(
            PAPAYA_STEP,
            hook(|ctx| papaya_answered_with(PAPAYA_RULES_V0_4_0F, ctx)),
        )]),
        ..Script::default()
    }
}

fn curve_now_script() -> Script {
    Script {
        cry: Some(hook(|_ctx| papaya_begin_with(PAPAYA_RULES))),
        resume: IndexMap::from([(PAPAYA_STEP, hook(|ctx| papaya_answered_with(PAPAYA_RULES, ctx)))]),
        ..Script::default()
    }
}

pub static PAPAYA_DEFS: LazyLock<Vec<CardDef>> = LazyLock::new(|| {
    vec![
        curve(),
        body(),
        snare(),
        field(),
        token(),
        curve_quickdraw(),
        curve_now(),
    ]
});

pub fn papaya_scripts() -> IndexMap<String, CardScripts> {
    let mut table = IndexMap::new();
    table.insert(curve().id, both(curve_script()));
    table.insert(curve_now().id, both(curve_now_script()));
    table.insert(
        curve_quickdraw().id,
        both(Script {
            static_flags: Some(StaticFlags {
                quickdraw: Some(true),
                ..StaticFlags::default()
            }),
            ..curve_script()
        }),
    );
    table
}

pub fn catalog() -> CardDefs {
    PAPAYA_DEFS
        .iter()
        .map(|card| (card.id.clone(), card.clone()))
        .collect()
}

pub fn scripts() -> IndexMap<String, CardScripts> {
    papaya_scripts()
}

pub fn register_papaya_fixtures() {
    let mut all_defs = registered_catalog().clone();
    all_defs.extend(catalog());
    register_catalog(all_defs);
    let mut all_scripts = registered_scripts().clone();
    all_scripts.extend(scripts());
    register_scripts(all_scripts);
}
