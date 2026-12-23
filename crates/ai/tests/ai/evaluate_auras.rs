//! #8787: one evaluation asks each aura's hook once (`AuraTable::with_units`), however many Units, crits,
//! Pierces and Taunts it reads.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

use jackioh_ai::{AI_EVAL, NextSwing, evaluate};
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, register_cards};

const COUNTED: &str = "ai-test-counted-aura";
/// VG #68 Angry Alex, a 4/1 Rush, Crit 50.
const CRIT: &str = "vainglorious-068";
/// C #67 Felinor Feeler, a 2/4 Pierce.
const PIERCE: &str = "classic-067";
/// C #73 Nurse Cleaver, a 2/4 Rush, Cleave, Lifesteal.
const CLEAVE: &str = "classic-073";
const VANILLA: &str = "core-008";

/// Both sides with a Crit, a Pierce and a Cleave attacker and a Taunt that strikes back, p1's field aura
/// giving every Unit +1 Attack and counting its calls.
fn board(calls: &Arc<AtomicUsize>, graveyard: &Value) -> GameState {
    register_cards();
    let face = json!({ "keywords": [], "text": "Aura: Every Unit has +1 Attack." });
    let mut catalog = registered_catalog().clone();
    catalog.insert(
        COUNTED.to_string(),
        json_as(json!({
            "id": COUNTED,
            "index": "ai-test-counted-aura-1",
            "name": "Counted Aura (AI test)",
            "set": "Core",
            "type": "Field Spell",
            "tags": [],
            "rarity": "Common",
            "token": false,
            "cost": 1,
            "base": face,
            "radiant": face,
        })),
    );
    register_catalog(catalog);
    let calls = Arc::clone(calls);
    let script = Script {
        aura: Some(aura_hook(move |_| {
            calls.fetch_add(1, SeqCst);
            vec![AuraEntry {
                applies: Box::new(|unit: &CardInstance| matches!(unit.zone, Zone::Field { .. })),
                mod_: StatMod {
                    attack: Some(1),
                    ..StatMod::default()
                },
            }]
        })),
        ..Script::default()
    };
    let mut scripts = registered_scripts().clone();
    scripts.insert(
        COUNTED.to_string(),
        CardScripts {
            base: script.clone(),
            radiant: script,
        },
    );
    register_scripts(scripts);
    let field = json!([CRIT, PIERCE, CLEAVE, { "def": VANILLA, "position": "DEF" }]);
    scenario(json!({
        "seed": "evaluate-auras",
        "p1": {
            "field": field,
            "backrow": [{ "def": COUNTED, "faceUp": true }],
            "graveyard": graveyard,
            "library": [VANILLA, VANILLA],
        },
        "p2": { "field": field, "graveyard": graveyard, "library": [VANILLA, VANILLA] },
    }))
    .state()
    .clone()
}

fn hook_calls(graveyard: &Value) -> Vec<usize> {
    let calls = Arc::new(AtomicUsize::new(0));
    let state = board(&calls, graveyard);
    let mut counts = Vec::new();
    for seat in [AI, HUMAN] {
        for next in [NextSwing::Enemy, NextSwing::Seat] {
            calls.store(0, SeqCst);
            evaluate(&state, seat, next, &AI_EVAL);
            counts.push(calls.load(SeqCst));
        }
    }
    counts
}

#[test]
fn one_evaluation_asks_each_aura_hook_once() {
    assert_eq!(hook_calls(&json!([])), [1; 4], "no graveyard card");
    // `playable_from_graveyard` reads each graveyard card alone (`has_flashback`), outside the table.
    assert_eq!(
        hook_calls(&json!([VANILLA, CRIT])),
        [5; 4],
        "two cards in each graveyard"
    );
}
