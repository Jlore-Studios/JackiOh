//! #90.1 Super-Virus (SPEC §8.5, §7, §4.4, §8, R57, R58, R70, R80, R316, R350).
//! A spell token (§7, R11) whose draw casts it free as a card played (R70) and caps the chain (R58). It
//! hits the drawer's own hero (R12) as damage, not "lose health" (R18): §4.4's pipeline, Pierce skipping
//! Armor; a hit reduced to 0 triggers nothing (R63) but the copies are owed. The copies wait for the end
//! of the turn it was cast on, whoever's (R350), at §2.2's delayed-effect point in R68's order; a cast
//! after those have begun is due at the next such point for the same player (R62). R275: both numbers scale.

use jackioh_engine::prelude::*;

pub const ID: &str = "core-090-1";

// No `mod tests`: #90 Super-Virus Injection's tests prove it (`c090_super_virus_injection.rs`).

/// R350, §10.6: the end-of-turn step.
const COPIES_STEP: &str = "copies";

/// Declared `damage` and `copies` (R386); less is better for the drawer.
fn virus() -> Script {
    Script {
        static_flags: Some(StaticFlags {
            cast_on_draw: Some(true),
            ..StaticFlags::default()
        }),
        cry: Some(hook(|ctx| {
            let amount = param(&*ctx, "damage");
            vec![
                damage(json_as(json!({ "to": { "of": "selfHero" }, "amount": amount }))),
                delay(json_as(json!({
                    "at": { "phase": "end", "player": THIS_TURN },
                    "step": COPIES_STEP,
                    "hook": RESUME_HOOK,
                }))),
            ]
        })),
        resume: IndexMap::from([(
            // R57: fresh copies with the flag of the face that was cast; R80 and R316 at a full library.
            COPIES_STEP,
            hook(|ctx| {
                let mut args = json!({
                    "defId": ID,
                    "count": param(&*ctx, "copies"),
                    "player": "self",
                    "radiant": ctx.radiant,
                });
                if let Some(this) = ctx.self_.as_ref() {
                    args["copyOf"] = json!(this.id);
                }
                vec![shuffle_into(json_as(args))]
            }),
        )]),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    let base = virus();
    let radiant = virus();
    CardScripts { base, radiant }
}
