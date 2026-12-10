//! Cards for Meditative+ batch 03 (#1181): a delayed effect's countdown badge (`delay`'s `turns` and `label`,
//! R1181000), Mountaintop Garden's aura on embiggen prices (`embiggenGarden`, R1181002), an Embiggened-only
//! price (`embiggenCostOverride`, R1181003) and no Embiggen premium (`noEmbiggenPremium`, R4350000). Ids
//! `b3-…` from 11840.

use std::sync::LazyLock;

use jackioh_engine::effects;
use jackioh_engine::testkit::*;

use super::harness::both;

pub const LATER_TURNS: i32 = 3;
pub const LATER_DAMAGE: i32 = 2;
pub const LATER_LABEL: &str = "later";
/// Swell's prices: "2 embiggen 4".
pub const SWELL_BASE: i32 = 2;
pub const SWELL_EMBIGGEN: i32 = 4;
/// Garden's premium per face (Mountaintop Garden's).
pub const GARDEN_PREMIUM: i32 = 2;
pub const GARDEN_PREMIUM_RADIANT: i32 = 1;
/// Elder's Embiggened-only price (Enormous Elderberry's).
pub const ELDER_COST: i32 = 0;

const HIT: &str = "hit";

fn card(index: u32, name: &str, type_: &str, cost: Value) -> CardDef {
    json_as(json!({
        "id": format!("b3-{name}"),
        "index": index.to_string(),
        "name": format!("{name} (batch 03 fixture)"),
        "set": "Core",
        "type": type_,
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": cost,
        "base": { "keywords": [], "text": name },
        "radiant": { "keywords": [], "text": name },
    }))
}

/// M+ #4's Combat: in 3 turns, 2 damage to each enemy with Pierce and Lifesteal.
pub static LATER: LazyLock<CardDef> = LazyLock::new(|| card(11840, "later", "Spell", json!(0)));
/// A textless embiggen card the garden reaches.
pub static SWELL: LazyLock<CardDef> = LazyLock::new(|| {
    card(
        11841,
        "swell",
        "Field Spell",
        json!({ "base": SWELL_BASE, "embiggen": SWELL_EMBIGGEN }),
    )
});
/// M+ #22's aura: Embiggen cards play Embiggened at their normal price; for (2) more (Radiant: (1)), a
/// non-Radiant one is also played Radiant.
pub static GARDEN: LazyLock<CardDef> = LazyLock::new(|| card(11842, "garden", "Field Spell", json!(0)));
/// "Cast a swell" (R545's cast, beyond the garden).
pub static CASTER: LazyLock<CardDef> = LazyLock::new(|| card(11843, "caster", "Spell", json!(0)));
/// Add a swell to hand; its Embiggened version costs (0) (M+ #23's old shape).
pub static ELDER: LazyLock<CardDef> = LazyLock::new(|| card(11844, "elder", "Spell", json!(0)));
/// Add a swell to hand; its Embiggened version costs no extra mana (M+ #23 now).
pub static ELDER_LIVE: LazyLock<CardDef> = LazyLock::new(|| card(11845, "elder-live", "Spell", json!(0)));

fn garden(premium: i32) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            embiggen_garden: Some(premium),
            ..StaticFlags::default()
        }),
        ..Script::default()
    }
}

static SCRIPTS: LazyLock<IndexMap<String, CardScripts>> = LazyLock::new(|| {
    IndexMap::from([
        (
            LATER.id.clone(),
            both(Script {
                cry: Some(hook(|_ctx| {
                    vec![effects::delay(json_as(json!({
                        "at": { "phase": "start", "player": "self" },
                        "step": HIT,
                        "hook": RESUME_HOOK,
                        "turns": LATER_TURNS,
                        "label": LATER_LABEL,
                    })))]
                })),
                resume: IndexMap::from([(
                    HIT,
                    hook(|_ctx| {
                        vec![effects::damage_all(json_as(json!({
                            "amount": LATER_DAMAGE,
                            "side": "enemy",
                            "heroes": true,
                            "ignoreArmor": true,
                            "lifesteal": true,
                        })))]
                    }),
                )]),
                ..Script::default()
            }),
        ),
        (
            GARDEN.id.clone(),
            CardScripts {
                base: garden(GARDEN_PREMIUM),
                radiant: garden(GARDEN_PREMIUM_RADIANT),
            },
        ),
        (
            CASTER.id.clone(),
            both(Script {
                cry: Some(hook(|_ctx| {
                    vec![effects::cast_new(json_as(json!({ "def": SWELL.id })))]
                })),
                ..Script::default()
            }),
        ),
        (
            ELDER.id.clone(),
            both(Script {
                cry: Some(hook(|_ctx| {
                    vec![effects::add_to_hand(effects::AddToHandArgs {
                        def_id: Some(SWELL.id.clone()),
                        embiggen_cost_override: Some(ELDER_COST),
                        ..effects::AddToHandArgs::default()
                    })]
                })),
                ..Script::default()
            }),
        ),
        (
            ELDER_LIVE.id.clone(),
            both(Script {
                cry: Some(hook(|_ctx| {
                    vec![effects::add_to_hand(effects::AddToHandArgs {
                        def_id: Some(SWELL.id.clone()),
                        no_embiggen_premium: Some(true),
                        ..effects::AddToHandArgs::default()
                    })]
                })),
                ..Script::default()
            }),
        ),
    ])
});

pub static B03_DEFS: LazyLock<Vec<CardDef>> = LazyLock::new(|| {
    vec![
        LATER.clone(),
        SWELL.clone(),
        GARDEN.clone(),
        CASTER.clone(),
        ELDER.clone(),
        ELDER_LIVE.clone(),
    ]
});

pub fn register_b03_fixtures() {
    super::harness::setup_catalog();
    let mut defs: CardDefs = registered_catalog().clone();
    for def in B03_DEFS.iter() {
        defs.insert(def.id.clone(), def.clone());
    }
    register_catalog(defs);
    let mut merged: IndexMap<String, CardScripts> = registered_scripts().clone();
    merged.extend(SCRIPTS.clone());
    register_scripts(merged);
}
