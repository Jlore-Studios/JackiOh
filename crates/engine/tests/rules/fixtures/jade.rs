//! ME-JADE and ME-ALLURE fixtures (Meditative #39.2 Jade, #39.4 Red Jade, #39.5 Jade Beauty;
//! docs/meditative-set.md M5). The engine never imports `jackioh-cards`, so the Jade Beauty and three rolled
//! tokens are stand-ins, CN-tagged Tokens like the real ones.

#![expect(
    non_upper_case_globals,
    reason = "a fixture card's static is named as its card, as a value"
)]

use std::sync::LazyLock;

use jackioh_engine::effects::allure_enemy_units;
use jackioh_engine::testkit::*;

use super::catalog::{spell_def, unit_def};

/// A rolled-token stand-in: a CN Spell token (§7).
fn rolled_def(def_id: &str, at: i32) -> CardDef {
    spell_def(
        920 + at,
        json!({
            "id": def_id,
            "index": format!("39.{}", at + 2),
            "name": format!("Fixture Rolled {}", at + 2),
            "set": "Meditative",
            "tags": ["CN", "Token"],
            "rarity": "Token",
            "token": true,
            "cost": 0,
        }),
    )
}

/// Jade Beauty: a scriptless 20/20 (Radiant 40/40) CN Unit token, as ME-JADE summons it with no Cry (R64).
fn beauty_def() -> CardDef {
    unit_def(
        930,
        json!({
            "id": JADE_BEAUTY_DEF_ID,
            "index": "39.5",
            "name": "Fixture Jade Beauty",
            "set": "Meditative",
            "tags": ["CN", "Token"],
            "rarity": "Token",
            "token": true,
            "cost": 10,
            "attack": 20,
            "health": 20,
        }),
    )
}

/// Jade Beauty's Allure as a Spell (ME-ALLURE without the counter): "Allure every enemy Unit".
pub static jade_allure: LazyLock<CardDef> = LazyLock::new(|| {
    spell_def(
        931,
        json!({
            "id": "fx-jade-allure",
            "name": "Fixture Jade Allure",
            "cost": 0,
        }),
    )
});

/// `base` plus the stand-ins (`JADE_BEAUTY_DEF_ID`, then `AUSPICIOUS_ROCK_ODDS`' ids in order) and the
/// fixture above.
pub fn jade_catalog(base: CardDefs) -> CardDefs {
    let mut defs = base;
    defs.insert(JADE_BEAUTY_DEF_ID.to_string(), beauty_def());
    for (at, odds) in AUSPICIOUS_ROCK_ODDS.iter().enumerate() {
        defs.insert(odds.def_id.to_string(), rolled_def(odds.def_id, at as i32));
    }
    defs.insert(jade_allure.id.clone(), jade_allure.clone());
    defs
}

pub static JADE_SCRIPTS: LazyLock<IndexMap<String, CardScripts>> = LazyLock::new(|| {
    IndexMap::from([(
        jade_allure.id.clone(),
        CardScripts {
            base: Script {
                cry: Some(hook(|_ctx| vec![allure_enemy_units()])),
                ..Script::default()
            },
            radiant: Script {
                cry: Some(hook(|_ctx| vec![allure_enemy_units()])),
                ..Script::default()
            },
        },
    )])
});
