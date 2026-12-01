//! Test-only cards for ME-MARKET (Meditative #42 CN Flea Market, R1000–R1002): `nm-market` runs the card's
//! night market (`subsystems::night_market`) over fixture shelves of priced CN lots and the Rock under its
//! real id.

use std::sync::LazyLock;

use jackioh_engine::subsystems::night_market::{MarketShelf, night_market_script};
use jackioh_engine::testkit::*;

use super::harness::spread;

/// The Auspicious Rock's real id (M #39.1), named by the market.
pub const ROCK: &str = "meditative-039-1";

fn def(index: u32, id: &str, extra: Value) -> CardDef {
    json_as(spread(
        json!({
            "id": id,
            "index": index.to_string(),
            "name": id,
            "set": "Core",
            "type": "Spell",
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

/// The real card's yuan.
fn yuan_params() -> Value {
    json!([{ "key": "yuan", "base": 50, "radiant": 80, "better": "up", "step": 10, "min": 10 }])
}

/// A CN Spell, so the stall's CN pool must leave it out (R387).
pub fn market() -> CardDef {
    def(
        3411,
        "nm-market",
        json!({ "tags": ["CN"], "rarity": "Legendary", "cost": 0, "params": yuan_params() }),
    )
}

/// Quickdraw: a replayed game deals it in the opening hand.
pub fn market_qd() -> CardDef {
    def(
        3412,
        "nm-market-qd",
        json!({ "rarity": "Legendary", "cost": 0, "params": yuan_params() }),
    )
}

/// Priced 15 yuan.
pub fn cn_one() -> CardDef {
    def(3413, "nm-cn-1", json!({ "tags": ["CN"], "cost": 1 }))
}

/// Priced 30 yuan.
pub fn cn_two() -> CardDef {
    def(
        3414,
        "nm-cn-2",
        json!({ "tags": ["CN"], "rarity": "Rare", "cost": 2 }),
    )
}

/// Priced 60 yuan, over the base market's 50.
pub fn cn_four() -> CardDef {
    def(
        3415,
        "nm-cn-4",
        json!({ "tags": ["CN"], "rarity": "Legendary", "cost": 4 }),
    )
}

/// X counts 0 out of play (R65), so 15 yuan.
pub fn cn_x() -> CardDef {
    def(
        3416,
        "nm-cn-x",
        json!({ "tags": ["CN"], "rarity": "Epic", "cost": "X" }),
    )
}

/// The Rock stand-in, 10 yuan.
pub fn rock() -> CardDef {
    def(
        3417,
        ROCK,
        json!({
            "tags": ["CN", "Token"], "rarity": "Token", "printedRarity": "Rare", "token": true, "cost": 0,
        }),
    )
}

/// No printed rarity: ranked Common, so 15 yuan.
pub fn ai_card() -> CardDef {
    def(
        3418,
        "nm-ai",
        json!({ "tags": ["AI", "Token"], "rarity": "Token", "token": true, "cost": 1 }),
    )
}

fn defs() -> Vec<CardDef> {
    vec![
        market(),
        market_qd(),
        cn_one(),
        cn_two(),
        cn_four(),
        cn_x(),
        rock(),
        ai_card(),
    ]
}

/// The card's shelves, as the cards crate's #42 names them.
pub fn shelves() -> Vec<MarketShelf> {
    vec![
        MarketShelf::Pool {
            query: Box::new(json_as(json!({ "tags": ["CN"] }))),
            count: NIGHT_MARKET_CN_LOTS,
        },
        MarketShelf::Named {
            def_id: ROCK.to_string(),
            count: NIGHT_MARKET_ROCK_LOTS,
        },
        MarketShelf::Pool {
            query: Box::new(json_as(json!({ "tags": ["AI"], "token": true }))),
            count: NIGHT_MARKET_AI_LOTS,
        },
    ]
}

static SCRIPTS: LazyLock<IndexMap<String, CardScripts>> = LazyLock::new(|| {
    let made = night_market_script(&shelves());
    let script = Script {
        cry: Some(made.cry.clone()),
        resume: made.resume.clone(),
        ..Script::default()
    };
    let quick = Script {
        static_flags: Some(StaticFlags {
            quickdraw: Some(true),
            ..StaticFlags::default()
        }),
        ..script.clone()
    };
    IndexMap::from([
        (
            market().id,
            CardScripts {
                base: script.clone(),
                radiant: script,
            },
        ),
        (
            market_qd().id,
            CardScripts {
                base: quick.clone(),
                radiant: quick,
            },
        ),
    ])
});

pub fn catalog() -> CardDefs {
    defs().into_iter().map(|card| (card.id.clone(), card)).collect()
}

pub fn scripts() -> IndexMap<String, CardScripts> {
    SCRIPTS.clone()
}

pub fn register_night_market_fixtures() {
    let mut all_defs = registered_catalog().clone();
    all_defs.extend(catalog());
    register_catalog(all_defs);
    let mut all_scripts = registered_scripts().clone();
    all_scripts.extend(scripts());
    register_scripts(all_scripts);
}
