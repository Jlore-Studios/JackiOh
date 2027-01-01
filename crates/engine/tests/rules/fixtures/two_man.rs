//! Test-only cards for Two-Man (#10343, R10343020 to R10343024).

use jackioh_engine::effects::damage;
use jackioh_engine::testkit::*;

/// (0) Field Spell with Stack, Flexible and Two-Man-L.
pub const HAZE: &str = "two-man-haze";
/// (0) 1/9 Unit: an enemy Unit paired with a Haze holds `burn` Burn (`burns_duos_of`).
pub const STOKER: &str = "two-man-stoker";
/// `STOKER`'s Burn.
pub const STOKER_BURN: i32 = 3;
/// (0) 1/9 Unit: it deals 1 to the enemy hero as its turn starts, as it ends, and as a card is played.
pub const DRUMMER: &str = "two-man-drummer";

/// (0) Trap with Two-Man-R: it deals 1 to the enemy hero as their card is played.
pub const SNARE: &str = "two-man-snare";
/// (0) Spell: nothing.
pub const NOD: &str = "two-man-nod";

fn card(index: u32, id: &str, type_: &str, face: Value, params: Value) -> CardDef {
    json_as(json!({
        "id": id,
        "index": index.to_string(),
        "name": format!("{id} (Two-Man fixture)"),
        "set": "Core",
        "type": type_,
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": 0,
        "params": params,
        "base": face.clone(),
        "radiant": face,
    }))
}

/// `harness::setup_catalog` plus these.
pub fn register_two_man_fixtures() {
    super::harness::setup_catalog();
    let mut catalog: CardDefs = registered_catalog().clone();
    let haze = json!({ "keywords": [{ "kind": "Stack" }, { "kind": "Flexible" }, { "kind": "Two-Man-L" }], "text": HAZE });
    let burn = json!([{ "key": "burn", "base": STOKER_BURN, "radiant": STOKER_BURN, "better": "up", "step": 1, "min": 1 }]);
    let stoker = json!({ "attack": 1, "health": 9, "keywords": [], "text": "{burn}" });
    let drummer = json!({ "attack": 1, "health": 9, "keywords": [], "text": DRUMMER });
    let snare = json!({ "keywords": [{ "kind": "Two-Man-R" }], "text": SNARE });
    for def in [
        card(10_742_001, SNARE, "Trap", snare, json!([])),
        card(
            10_742_002,
            NOD,
            "Spell",
            json!({ "keywords": [], "text": NOD }),
            json!([]),
        ),
        card(10_343_001, HAZE, "Field Spell", haze, json!([])),
        card(10_343_002, STOKER, "Unit", stoker, burn),
        card(10_343_003, DRUMMER, "Unit", drummer, json!([])),
    ] {
        catalog.insert(def.id.clone(), def);
    }
    register_catalog(catalog);
    let mut merged: IndexMap<String, CardScripts> = registered_scripts().clone();
    let script = Script {
        static_flags: Some(StaticFlags {
            burns_duos_of: Some(HAZE.to_string()),
            ..StaticFlags::default()
        }),
        ..Script::default()
    };
    merged.insert(STOKER.to_string(), super::harness::both(script));
    let beat = || {
        vec![damage(json_as(
            json!({ "to": { "of": "enemyHero" }, "amount": 1 }),
        ))]
    };
    let script = Script {
        start_of_turn: Some(hook(move |_ctx| beat())),
        end_of_turn: Some(hook(move |_ctx| beat())),
        triggers: vec![TriggerDef::new(
            "drum",
            &[GameEventType::CardPlayed],
            move |_ctx, _event| beat(),
        )],
        ..Script::default()
    };
    merged.insert(DRUMMER.to_string(), super::harness::both(script));
    let script = Script {
        triggers: vec![
            TriggerDef::new("snare", &[GameEventType::CardPlayed], move |_ctx, _event| beat()).with_when(
                |ctx, event| matches!(event, GameEvent::CardPlayed { player, .. } if *player != ctx.controller),
            ),
        ],
        ..Script::default()
    };
    merged.insert(SNARE.to_string(), super::harness::both(script));
    register_scripts(merged);
}
