//! Stinkyscape Marketplace cards and a table (#1853, R1853000–R1853005; #2250, R2250002; #3047,
//! R3047000–R3047004; #7580, R7580001–R7580003): the Boss-X set's four, so a set lot draws among them (a roll's
//! four offers each draw, R3047000); `MARKET_TABLE` in the set's shape (S21); a card per cost (0) to (8) for
//! the price curve; a Spell with a declared number for each Buff's before and after (Resources:
//! `fixtures/resources.rs`). Ids `fx-mkt-…` from 18530 (Credits payer 18610, cost cards 18540, the number
//! 75800).

use std::sync::LazyLock;

use jackioh_engine::testkit::*;

use super::catalog::{spell_def, unit_def};

/// The Marketplace's lowest price.
pub const FREE: &str = "fx-mkt-free";
/// A (4) 4/4: 40 Credits.
pub const FOUR: &str = "fx-mkt-four";
/// A (5) 5/5: 45 Credits.
pub const FIVE: &str = "fx-mkt-five";
/// The lot Call to Chaos (Scape Edition) adds.
pub const CHAOS: &str = "fx-mkt-chaos";
/// That lot's fixed price.
pub const CHAOS_PRICE: i32 = 20;
/// The Boss-X set.
pub const MARKET_CARDS: [&str; 4] = [FREE, FOUR, FIVE, CHAOS];

pub static MARKET_DEFS: LazyLock<Vec<CardDef>> = LazyLock::new(|| {
    vec![
        spell_def(
            18530,
            json!({ "id": FREE, "name": "Fixture Free", "set": "Boss-X", "cost": 0 }),
        ),
        unit_def(
            18531,
            json!({ "id": FOUR, "name": "Fixture Four", "set": "Boss-X", "cost": 4, "attack": 4, "health": 4 }),
        ),
        unit_def(
            18532,
            json!({ "id": FIVE, "name": "Fixture Five", "set": "Boss-X", "cost": 5, "attack": 5, "health": 5 }),
        ),
        spell_def(
            18533,
            json!({ "id": CHAOS, "name": "Fixture Chaos", "set": "Boss-X", "cost": 1 }),
        ),
    ]
});

/// R3047000: a card per printed cost (0) to (8), in no lot's set nor any `MARKET_TABLE` roll.
pub const COST_CARDS: [&str; 9] = [
    "fx-mkt-cost-0",
    "fx-mkt-cost-1",
    "fx-mkt-cost-2",
    "fx-mkt-cost-3",
    "fx-mkt-cost-4",
    "fx-mkt-cost-5",
    "fx-mkt-cost-6",
    "fx-mkt-cost-7",
    "fx-mkt-cost-8",
];

/// R3047000: one lot of the nine cost cards, pricing each cost.
pub static COST_TABLE: &[MarketLot] = &[MarketLot {
    pool: MarketPool::Ids(&COST_CARDS),
    count: 1,
}];

/// R3047002, R7580002: the (4) Unit alone, so a roll is one offer whose draws are told apart: lot, card,
/// Radiance, Buffs, each Buff's Upgrade, spread.
pub static ONE_CARD_TABLE: &[MarketLot] = &[MarketLot {
    pool: MarketPool::Ids(&[FOUR]),
    count: 1,
}];

pub static COST_DEFS: LazyLock<Vec<CardDef>> = LazyLock::new(|| {
    COST_CARDS
        .iter()
        .zip(18540..)
        .zip(0..)
        .map(|((id, index), cost)| {
            spell_def(
                index,
                json!({ "id": id, "name": format!("Fixture Cost {cost}"), "set": "Core", "cost": cost }),
            )
        })
        .collect()
});

/// R7580003: a (3) Spell whose one declared number, Damage 2 (Radiant 3), stepping by 1, is its only row to
/// Buff in hand, in no lot's set nor any `MARKET_TABLE` roll.
pub const NUMBERED: &str = "fx-mkt-numbered";

pub static NUMBERED_DEF: LazyLock<CardDef> = LazyLock::new(|| {
    spell_def(
        75800,
        json!({
            "id": NUMBERED,
            "name": "Fixture Numbered",
            "set": "Core",
            "cost": 3,
            "params": [{ "key": "damage", "base": 2, "radiant": 3, "better": "up", "step": 1 }],
            "base": { "keywords": [], "text": "Deal {damage} damage." },
            "radiant": { "keywords": [], "text": "Deal {damage} damage." },
        }),
    )
});

/// R7580003: that Spell alone.
pub static NUMBERED_TABLE: &[MarketLot] = &[MarketLot {
    pool: MarketPool::Ids(&[NUMBERED]),
    count: 1,
}];

pub fn marketplace_catalog(base: CardDefs) -> CardDefs {
    let mut defs = base;
    defs.insert(NUMBERED.to_string(), NUMBERED_DEF.clone());
    for def in MARKET_DEFS.iter().chain(COST_DEFS.iter()) {
        defs.insert(def.id.clone(), def.clone());
    }
    defs
}

/// Weights: the named three 2, the (4) Unit alone 1, the Boss-X set 1 (R2250002).
pub static MARKET_TABLE: &[MarketLot] = &[
    MarketLot {
        pool: MarketPool::Ids(&[FREE, FOUR, FIVE]),
        count: 2,
    },
    MarketLot {
        pool: MarketPool::Ids(&[FOUR]),
        count: 1,
    },
    MarketLot {
        pool: MarketPool::Set(SetName::BossX),
        count: 1,
    },
];

/// R4410000: a (1) Spell paying Credits like a Resource on play or discard (`paysCredits`), as
/// Stinkyscape #89 Spice; out of `MARKET_DEFS` so table tests quote the Resources alone.
pub const PAYS_CREDITS: &str = "fx-mkt-pays-credits";

pub static PAYS_CREDITS_DEF: LazyLock<CardDef> = LazyLock::new(|| {
    spell_def(
        18610,
        json!({ "id": PAYS_CREDITS, "name": "Fixture Pays Credits", "set": "Core", "cost": 1 }),
    )
});

pub static PAYS_CREDITS_SCRIPTS: LazyLock<IndexMap<String, CardScripts>> = LazyLock::new(|| {
    let face = || Script {
        static_flags: Some(StaticFlags {
            pays_credits: Some(true),
            ..StaticFlags::default()
        }),
        ..Script::default()
    };
    IndexMap::from([(
        PAYS_CREDITS.to_string(),
        CardScripts {
            base: face(),
            radiant: face(),
        },
    )])
});
