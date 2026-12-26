//! Test-only cards for ME-CRAFT (Meditative #17, R880–R883) without `crates/cards`: `pm-crafter` runs the
//! card's chain. Meditative+ (#1182): potion crafters open it in a potion frame (Jazakus and Jazakus Prime's
//! Cry, R1182000, R1182001); `pm-scratch-crafter` sets the from-scratch flag (Scratch Pad's, R1182002).

use std::sync::LazyLock;

use jackioh_engine::effects::{choose_craft, choose_number, chosen_number, chosen_recipe, craft_card};
use jackioh_engine::testkit::*;

/// The card's script: cost prompt, craft prompt, mint.
fn crafter_script(radiant: bool) -> Script {
    let open_editor: Hook = hook(move |ctx| match chosen_number(ctx) {
        Some(cost) => vec![choose_craft(json_as(json!({
            "step": "craft",
            "cost": cost,
            "radiant": radiant,
        })))],
        None => vec![],
    });
    let mint: Hook = hook(move |ctx| match chosen_recipe(ctx) {
        Some(recipe) => vec![craft_card(json_as(json!({
            "recipe": recipe,
            "radiant": radiant,
        })))],
        None => vec![],
    });
    Script {
        cry: Some(hook(|_ctx| {
            vec![choose_number(json_as(json!({
                "step": "cost",
                "from": 0,
                "to": CRAFT_MAX_COST,
                "prompt": "Choose the crafted card's Cost",
            })))]
        })),
        resume: IndexMap::from([("cost", open_editor), ("craft", mint)]),
        ..Script::default()
    }
}

/// A potion crafter's script: craft prompt in `mode`'s frame, mint (Meditative+ #16 and #16.1's Cry).
fn potion_crafter_script(mode: &'static str, radiant: bool) -> Script {
    let mint: Hook = hook(move |ctx| match chosen_recipe(ctx) {
        Some(recipe) => vec![craft_card(json_as(json!({
            "recipe": recipe,
            "radiant": radiant,
        })))],
        None => vec![],
    });
    Script {
        cry: Some(hook(move |_ctx| {
            vec![choose_craft(json_as(json!({
                "step": "craft",
                "mode": mode,
                "radiant": radiant,
            })))]
        })),
        resume: IndexMap::from([("craft", mint)]),
        ..Script::default()
    }
}

/// `pm-crafter`'s chain, its craft prompt from scratch (Meditative+ #26's).
fn scratch_crafter_script(radiant: bool) -> Script {
    let open_editor: Hook = hook(move |ctx| match chosen_number(ctx) {
        Some(cost) => vec![choose_craft(json_as(json!({
            "step": "craft",
            "cost": cost,
            "mode": "scratch",
            "radiant": radiant,
        })))],
        None => vec![],
    });
    let crafter = crafter_script(radiant);
    let mut resume = crafter.resume.clone();
    resume.insert("cost", open_editor);
    Script { resume, ..crafter }
}

/// A fixture Spell `id` at `index`, like `pm-crafter`.
fn fixture_spell(id: &str, index: &str, name: &str) -> CardDef {
    CardDef {
        id: id.to_string(),
        index: index.to_string(),
        name: name.to_string(),
        ..crafter()
    }
}

/// `pm-crafter`, the Spell the craft tests cast.
pub fn crafter() -> CardDef {
    json_as(json!({
        "id": "pm-crafter",
        "index": "3401",
        "name": "crafter (craft)",
        "set": "Core",
        "type": "Spell",
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": 0,
        "base": { "keywords": [], "text": "crafter" },
        "radiant": { "keywords": [], "text": "crafter" },
    }))
}

/// `pm-crafter-qd`: it with Quickdraw, so a replay deals it in the opening hand (as `prompts.rs`'s
/// `quickdraw_of`).
pub fn quickdraw_crafter() -> CardDef {
    CardDef {
        id: "pm-crafter-qd".to_string(),
        index: "3402".to_string(),
        name: "crafter (craft, quickdraw)".to_string(),
        ..crafter()
    }
}

/// The crafter's script, `quickdraw` on both faces.
fn quickdraw_crafter_script(radiant: bool) -> Script {
    let script = crafter_script(radiant);
    let mut flags = script.flags().clone();
    flags.quickdraw = Some(true);
    Script {
        static_flags: Some(flags),
        ..script
    }
}

static CRAFTER_SCRIPTS: LazyLock<IndexMap<String, CardScripts>> = LazyLock::new(|| {
    IndexMap::from([
        (
            "pm-crafter".to_string(),
            CardScripts {
                base: crafter_script(false),
                radiant: crafter_script(true),
            },
        ),
        (
            "pm-crafter-qd".to_string(),
            CardScripts {
                base: quickdraw_crafter_script(false),
                radiant: quickdraw_crafter_script(true),
            },
        ),
        (
            "pm-potion-crafter".to_string(),
            CardScripts {
                base: potion_crafter_script("potion", false),
                radiant: potion_crafter_script("potion", true),
            },
        ),
        (
            "pm-huge-potion-crafter".to_string(),
            CardScripts {
                base: potion_crafter_script("hugePotion", false),
                radiant: potion_crafter_script("hugePotion", true),
            },
        ),
        (
            "pm-scratch-crafter".to_string(),
            CardScripts {
                base: scratch_crafter_script(false),
                radiant: scratch_crafter_script(true),
            },
        ),
    ])
});

pub fn catalog() -> IndexMap<String, CardDef> {
    let potion = fixture_spell("pm-potion-crafter", "3403", "crafter (potion)");
    let huge = fixture_spell("pm-huge-potion-crafter", "3404", "crafter (HUGE potion)");
    let scratch = fixture_spell("pm-scratch-crafter", "3405", "crafter (from scratch)");
    IndexMap::from([
        (crafter().id.clone(), crafter()),
        (quickdraw_crafter().id.clone(), quickdraw_crafter()),
        (potion.id.clone(), potion),
        (huge.id.clone(), huge),
        (scratch.id.clone(), scratch),
    ])
}

pub fn scripts() -> IndexMap<String, CardScripts> {
    CRAFTER_SCRIPTS.clone()
}

/// Adds these over the harness's (`newGame` registers its own first).
pub fn register_craft_fixtures() {
    let mut all_defs = registered_catalog().clone();
    all_defs.extend(catalog());
    register_catalog(all_defs);
    let mut all_scripts = registered_scripts().clone();
    all_scripts.extend(scripts());
    register_scripts(all_scripts);
}
