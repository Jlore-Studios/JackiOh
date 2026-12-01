//! Test-only cards for the fuzz monitor's run record (#5432, R5432000), so I21 has something to catch:
//! Spells reaching an enemy Unit Immune to Spells past `restrictions::unaffected_by` through a run no
//! `hookResolving` marks (delayed, `onPlayHook`, a prompt's continuation, a turn-end hand trigger), two
//! undoing a fixed bug (R5117000's crush, R4599000's switch), and an aura of the immunity (R5560001). Ids
//! `rr-` from 54321.

#![expect(
    non_upper_case_globals,
    reason = "a fixture card's static is named as its card, as a value"
)]

use std::sync::LazyLock;

use jackioh_engine::effects::{choose_target, crushed_in, delay};
use jackioh_engine::testkit::seams::record_destroy_mark;
use jackioh_engine::testkit::*;
use jackioh_engine::zones::{ZoneSlot, active_units_of};

use super::harness::both;

/// The enemy zone `crush_past_immunity`'s card crushes.
pub const CRUSHED_LANE: i32 = 1;

fn def(index: u32, name: &str, type_: &str) -> CardDef {
    let face = if type_ == "Unit" {
        json!({ "attack": 1, "health": 1, "keywords": [], "text": name })
    } else {
        json!({ "keywords": [], "text": name })
    };
    json_as(json!({
        "id": format!("rr-{name}"),
        "index": index.to_string(),
        "name": format!("{name} (run record fixture)"),
        "set": "Core",
        "type": type_,
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": 0,
        "base": face,
        "radiant": face,
    }))
}

/// A Spell: "Give every enemy Unit +1/+1", past Immune to Spells.
pub static reach: LazyLock<CardDef> = LazyLock::new(|| def(54321, "reach", "Spell"));
/// A Spell: "At the end of your turn, give every enemy Unit +1/+1".
pub static later: LazyLock<CardDef> = LazyLock::new(|| def(54322, "later", "Spell"));
/// A Spell: "Whenever you play a card, give every enemy Unit +1/+1".
pub static on_play: LazyLock<CardDef> = LazyLock::new(|| def(54323, "on-play", "Spell"));
/// A Spell: "Choose the enemy hero, then give every enemy Unit +1/+1".
pub static ask: LazyLock<CardDef> = LazyLock::new(|| def(54324, "ask", "Spell"));
/// A Spell: "In your hand, at the end of your turn, give every enemy Unit +1/+1".
pub static hand: LazyLock<CardDef> = LazyLock::new(|| def(54325, "hand", "Spell"));
/// A Spell: "Destroy every enemy Unit", marking past Immune to Spells.
pub static mark: LazyLock<CardDef> = LazyLock::new(|| def(54326, "mark", "Spell"));
/// A 1/1 Unit: "Cry: destroy every enemy Unit", the same mark from a Unit.
pub static mark_unit: LazyLock<CardDef> = LazyLock::new(|| def(54327, "mark-unit", "Unit"));
/// A Spell: "Crush the enemy zone 1" with R5117000's fix undone.
pub static crush: LazyLock<CardDef> = LazyLock::new(|| def(54328, "crush", "Spell"));
/// A Spell: "Switch every enemy Unit to Attack Position" with R4599000's fix undone.
pub static switch: LazyLock<CardDef> = LazyLock::new(|| def(54329, "switch", "Spell"));
/// A Field Spell: "Aura: your Units are Immune to Spells" (R5560001).
pub static shield: LazyLock<CardDef> = LazyLock::new(|| def(54330, "shield", "Field Spell"));

/// The Units opposing `ctx`'s controller.
fn enemy_units(ctx: &EffectContext<'_>) -> Vec<String> {
    active_units_of(ctx.state, ctx.controller.opponent())
        .into_iter()
        .map(|unit| unit.id.clone())
        .collect()
}

/// A `buffed` of every enemy Unit, never asking `restrictions::unaffected_by`.
fn reach_past_immunity() -> Effect {
    Effect::new("rr-reach", |ctx| {
        for id in enemy_units(ctx) {
            ctx.events.push(json_as(
                json!({ "type": "buffed", "instanceId": id, "attack": 1, "health": 1 }),
            ));
        }
    })
}

/// §6.3 Destroy's mark on every enemy Unit (with `lane`, those `effects::crush` takes there), never asking
/// `restrictions::unaffected_by`; the state check collects them.
fn mark_past_immunity(lane: Option<i32>) -> Effect {
    Effect::new("rr-mark", move |ctx| {
        let ids = match lane {
            Some(lane) => {
                let slot = ZoneSlot {
                    player: ctx.controller.opponent(),
                    row: Row::Units,
                    lane,
                };
                crushed_in(ctx.state, slot)
                    .into_iter()
                    .map(|card| card.id)
                    .collect()
            }
            None => enemy_units(ctx),
        };
        for id in ids {
            let Some(card) = find_instance_mut(ctx.state, &id) else {
                continue;
            };
            card.marked_destroyed = Some(true);
            card.last_damaged_by = None;
            record_destroy_mark(ctx, &id);
        }
    })
}

/// Every enemy Defense Position Unit switched to Attack, never asking `restrictions::unaffected_by`.
fn switch_past_immunity() -> Effect {
    Effect::new("rr-switch", |ctx| {
        for id in enemy_units(ctx) {
            let Some(card) = find_instance_mut(ctx.state, &id) else {
                continue;
            };
            if card.position != Some(Position::Def) {
                continue;
            }
            card.position = Some(Position::Atk);
            ctx.events.push(GameEvent::PositionSwitched {
                instance_id: id,
                position: Position::Atk,
            });
        }
    })
}

static SCRIPTS: LazyLock<IndexMap<String, CardScripts>> = LazyLock::new(|| {
    IndexMap::from([
        (
            reach.id.clone(),
            both(Script {
                cry: Some(hook(|_ctx| vec![reach_past_immunity()])),
                ..Script::default()
            }),
        ),
        (
            later.id.clone(),
            both(Script {
                cry: Some(hook(|_ctx| {
                    vec![delay(json_as(json!({
                        "at": { "phase": "end", "player": "self" },
                        "step": "reach",
                    })))]
                })),
                delayed: Some(hook(|_ctx| vec![reach_past_immunity()])),
                ..Script::default()
            }),
        ),
        (
            on_play.id.clone(),
            both(Script {
                on_play_hook: Some(hook(|_ctx| vec![reach_past_immunity()])),
                ..Script::default()
            }),
        ),
        (
            ask.id.clone(),
            both(Script {
                cry: Some(hook(|_ctx| {
                    vec![choose_target(json_as(json!({
                        "step": "reach",
                        "scope": { "side": "enemy", "of": ["hero"] },
                    })))]
                })),
                resume: IndexMap::from([("reach", hook(|_ctx| vec![reach_past_immunity()]))]),
                ..Script::default()
            }),
        ),
        (
            hand.id.clone(),
            both(Script {
                hand_triggers: vec![
                    TriggerDef::new("rr-hand", &[GameEventType::TurnEnded], |_ctx, _event| {
                        vec![reach_past_immunity()]
                    })
                    .with_when(|ctx, event| {
                        matches!(event, GameEvent::TurnEnded { player, .. } if *player == ctx.controller)
                    }),
                ],
                ..Script::default()
            }),
        ),
        (
            mark.id.clone(),
            both(Script {
                cry: Some(hook(|_ctx| vec![mark_past_immunity(None)])),
                ..Script::default()
            }),
        ),
        (
            mark_unit.id.clone(),
            both(Script {
                cry: Some(hook(|_ctx| vec![mark_past_immunity(None)])),
                ..Script::default()
            }),
        ),
        (
            crush.id.clone(),
            both(Script {
                cry: Some(hook(|_ctx| vec![mark_past_immunity(Some(CRUSHED_LANE))])),
                ..Script::default()
            }),
        ),
        (
            switch.id.clone(),
            both(Script {
                cry: Some(hook(|_ctx| vec![switch_past_immunity()])),
                ..Script::default()
            }),
        ),
        (
            shield.id.clone(),
            both(Script {
                aura: Some(aura_hook(|args: HookArgs<'_>| {
                    let controller = args.self_.controller;
                    vec![AuraEntry {
                        applies: Box::new(move |unit: &CardInstance| unit.controller == controller),
                        mod_: StatMod {
                            keywords: Some(vec![Keyword::ImmuneToSpells]),
                            ..StatMod::default()
                        },
                    }]
                })),
                ..Script::default()
            }),
        ),
    ])
});

pub static RUN_RECORD_DEFS: LazyLock<Vec<CardDef>> = LazyLock::new(|| {
    vec![
        reach.clone(),
        later.clone(),
        on_play.clone(),
        ask.clone(),
        hand.clone(),
        mark.clone(),
        mark_unit.clone(),
        crush.clone(),
        switch.clone(),
        shield.clone(),
    ]
});

/// The fixture catalog (`harness::setup_catalog`) plus these cards and scripts.
pub fn register_run_record_fixtures() {
    super::harness::setup_catalog();
    let mut defs: CardDefs = registered_catalog().clone();
    for card in RUN_RECORD_DEFS.iter() {
        defs.insert(card.id.clone(), card.clone());
    }
    register_catalog(defs);
    let mut merged: IndexMap<String, CardScripts> = registered_scripts().clone();
    merged.extend(SCRIPTS.clone());
    register_scripts(merged);
}
