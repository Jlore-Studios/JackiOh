//! Meditative batch 22 fixtures (#538), each its user's shape: Mayor Medinamogger's random targets
//! (ME-RANDOMTARGETS, R1200, R1201), Windfast's and Windfurious Prime's attack summons (ME-ATTACKSUMMON,
//! R1202, R1203), Unan's lethal guard (ME-LETHALGUARD, R1204). Ids `mb22-…` from 9200.

#![expect(
    non_upper_case_globals,
    reason = "a fixture card's static is named as its card, as a value"
)]

use std::sync::LazyLock;

use jackioh_engine::effects::{damage, destroy, forced_attacks_on};
use jackioh_engine::testkit::*;

use super::damage_combat::note;
use super::harness::{act, both, new_game, next_action};

fn def(name: &str, index: i32, type_: &str, extra: Value) -> CardDef {
    let mut card = json!({
        "id": format!("mb22-{name}"),
        "index": index.to_string(),
        "name": format!("{name} (meditative batch 22)"),
        "set": "Core",
        "type": type_,
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": 0,
        "base": { "keywords": [], "text": name },
        "radiant": { "keywords": [], "text": name },
    });
    if let (Some(target), Value::Object(extra)) = (card.as_object_mut(), extra) {
        for (key, value) in extra {
            target.insert(key, value);
        }
    }
    json_as(card)
}

fn unit(
    name: &str,
    index: i32,
    attack: i32,
    health: i32,
    keywords: Value,
    radiant_keywords: Value,
) -> CardDef {
    def(
        name,
        index,
        "Unit",
        json!({
            "base": { "attack": attack, "health": health, "keywords": keywords, "text": name },
            "radiant": { "attack": attack * 2, "health": health * 2, "keywords": radiant_keywords, "text": name },
        }),
    )
}

fn plain_unit(name: &str, index: i32, attack: i32, health: i32) -> CardDef {
    unit(name, index, attack, health, json!([]), json!([]))
}

fn both_of(base: Script, radiant: Script) -> CardScripts {
    CardScripts { base, radiant }
}

fn replacement(id: &str, on: ReplacementMoment, instead: Value) -> ReplacementDef {
    ReplacementDef {
        id: id.to_string(),
        on,
        where_: None,
        when: None,
        instead: json_as(instead),
        then: None,
        by: None,
    }
}

fn any_target() -> Vec<TargetDecl> {
    vec![TargetDecl::target(1, 1, json!({ "of": ["unit", "hero"] }))]
}

// ME-RANDOMTARGETS (R1200, R1201)

/// Meditative #86: while this acts, declared targets, `target` prompts and attack targets are random.
pub static mayor: LazyLock<CardDef> = LazyLock::new(|| {
    unit(
        "mayor",
        9200,
        2,
        2,
        json!([]),
        json!([{ "kind": "Lucky", "n": 1 }]),
    )
});

/// 10 damage to a declared target.
pub static bolt: LazyLock<CardDef> = LazyLock::new(|| def("bolt", 9201, "Spell", json!({})));

/// 30 damage to a declared hero.
pub static smite: LazyLock<CardDef> = LazyLock::new(|| def("smite", 9202, "Spell", json!({})));

/// Cry: a `target` question (one "nothing" answer) to its controller, noted.
pub static asker: LazyLock<CardDef> = LazyLock::new(|| plain_unit("asker", 9203, 1, 1));

/// A declared target, a hand pick and two modes; the last two stay choices under a Mayor.
pub static tricky: LazyLock<CardDef> = LazyLock::new(|| def("tricky", 9204, "Spell", json!({})));

// ME-ATTACKSUMMON (R1202, R1203)

/// Meditative #91: a Unit from hand makes each attack instead, bounced after.
pub static windfast: LazyLock<CardDef> = LazyLock::new(|| {
    unit(
        "windfast",
        9205,
        1,
        1,
        json!([{ "kind": "Windfury" }]),
        json!([{ "kind": "Windfury" }]),
    )
});

/// Meditative #91.1: `joiners` Units from hand and deck attack first.
pub static prime: LazyLock<CardDef> = LazyLock::new(|| {
    def(
        "prime",
        9206,
        "Unit",
        json!({
            "params": [{ "key": "joiners", "base": 2, "radiant": 2, "better": "up", "step": 1, "min": 1 }],
            "base": { "attack": 5, "health": 10, "keywords": [], "text": "prime" },
            "radiant": { "attack": 10, "health": 20, "keywords": [], "text": "prime" },
        }),
    )
});

/// Destroys the attack's target in the window, before combat.
pub static snapper: LazyLock<CardDef> = LazyLock::new(|| def("snapper", 9207, "Trap", json!({})));

// ME-LETHALGUARD (R1204)

/// Meditative #92: a lethal hit on a friendly ally goes to this instead.
pub static guard: LazyLock<CardDef> = LazyLock::new(|| {
    unit(
        "guard",
        9208,
        1,
        5,
        json!([{ "kind": "Armor", "n": 3 }]),
        json!([{ "kind": "Armor", "n": 3 }]),
    )
});

/// A second guard, taking a hit lethal to the first.
pub static guard2: LazyLock<CardDef> = LazyLock::new(|| {
    unit(
        "guard2",
        9209,
        1,
        5,
        json!([{ "kind": "Armor", "n": 3 }]),
        json!([{ "kind": "Armor", "n": 3 }]),
    )
});

pub static ally: LazyLock<CardDef> = LazyLock::new(|| plain_unit("ally", 9210, 1, 4));
/// An ally no 10-damage hit kills.
pub static wall: LazyLock<CardDef> = LazyLock::new(|| plain_unit("wall", 9211, 1, 20));
/// Only a Unit in its lane may attack it (E35), barring a substitute in another lane.
pub static lane_locked: LazyLock<CardDef> = LazyLock::new(|| plain_unit("lane_locked", 9217, 1, 4));
/// R2248000: a summon into a full unit row stands it in the backrow.
pub static flier: LazyLock<CardDef> = LazyLock::new(|| {
    unit(
        "flier",
        9218,
        1,
        4,
        json!([{ "kind": "Flying" }]),
        json!([{ "kind": "Flying" }]),
    )
});
/// Moths to the Flame, lane-locked (E35): only a Unit in its lane may attack it; every enemy Unit does at its
/// controller's start of turn (R53).
pub static lane_lure: LazyLock<CardDef> = LazyLock::new(|| plain_unit("lane_lure", 9219, 1, 4));
/// Its shield takes the hit first, so no window opens.
pub static screen: LazyLock<CardDef> = LazyLock::new(|| {
    unit(
        "screen",
        9212,
        2,
        2,
        json!([{ "kind": "Divine Shield" }]),
        json!([{ "kind": "Divine Shield" }]),
    )
});
/// Indestructible: takes nothing, so no window opens.
pub static bastion: LazyLock<CardDef> = LazyLock::new(|| {
    unit(
        "bastion",
        9213,
        2,
        2,
        json!([{ "kind": "Indestructible" }]),
        json!([{ "kind": "Indestructible" }]),
    )
});
pub static skirmisher: LazyLock<CardDef> = LazyLock::new(|| plain_unit("skirmisher", 9214, 3, 2));
/// Taunt: under a Mayor, every drawn attack target is this.
pub static palisade: LazyLock<CardDef> = LazyLock::new(|| {
    unit(
        "palisade",
        9215,
        2,
        6,
        json!([{ "kind": "Taunt" }]),
        json!([{ "kind": "Taunt" }]),
    )
});
/// Its excess reaches the hero through whoever caught the hit.
pub static ram: LazyLock<CardDef> = LazyLock::new(|| {
    unit(
        "ram",
        9216,
        10,
        10,
        json!([{ "kind": "Trample" }]),
        json!([{ "kind": "Trample" }]),
    )
});

pub static MB22_DEFS: LazyLock<Vec<CardDef>> = LazyLock::new(|| {
    vec![
        mayor.clone(),
        bolt.clone(),
        smite.clone(),
        asker.clone(),
        tricky.clone(),
        windfast.clone(),
        prime.clone(),
        snapper.clone(),
        guard.clone(),
        guard2.clone(),
        ally.clone(),
        wall.clone(),
        screen.clone(),
        bastion.clone(),
        skirmisher.clone(),
        palisade.clone(),
        ram.clone(),
        lane_locked.clone(),
        flier.clone(),
        lane_lure.clone(),
    ]
});

/// A one-answer `target` prompt answers at once, so the asker enters with no prompt open.
fn ask_then_note() -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let resume = resume_self(&*ctx, "asked", Default::default());
            let player = ctx.controller;
            vec![Effect::new("mb22:ask", move |ctx| {
                let resume = resume.clone();
                open_prompt(
                    ctx,
                    json_as(json!({
                        "player": player,
                        "kind": "target",
                        "prompt": "the card asks its controller",
                        "options": [{ "key": "none", "label": "nothing", "selection": { "pick": "none" } }],
                        "resume": resume,
                    })),
                );
            })]
        })),
        resume: IndexMap::from([("asked", hook(|_| vec![Effect::new("mb22:asked", |_| {})]))]),
        ..Script::default()
    }
}

pub static MB22_SCRIPTS: LazyLock<IndexMap<String, CardScripts>> = LazyLock::new(|| {
    IndexMap::from([
        (
            mayor.id.clone(),
            both_of(
                Script {
                    static_flags: Some(StaticFlags {
                        random_targets: Some(true),
                        ..Default::default()
                    }),
                    ..Script::default()
                },
                Script {
                    static_flags: Some(StaticFlags {
                        random_targets: Some(true),
                        ..Default::default()
                    }),
                    ..Script::default()
                },
            ),
        ),
        (
            bolt.id.clone(),
            both(Script {
                targets: any_target(),
                cry: Some(hook(|_| {
                    vec![damage(json_as(json!({ "to": { "of": "chosen" }, "amount": 10 })))]
                })),
                ..Script::default()
            }),
        ),
        (
            smite.id.clone(),
            both(Script {
                targets: vec![TargetDecl::target(1, 1, json!({ "of": ["hero"] }))],
                cry: Some(hook(|_| {
                    vec![damage(json_as(json!({ "to": { "of": "chosen" }, "amount": 30 })))]
                })),
                ..Script::default()
            }),
        ),
        (asker.id.clone(), both(ask_then_note())),
        (
            tricky.id.clone(),
            both(Script {
                targets: vec![
                    TargetDecl::target(1, 1, json!({ "of": ["unit", "hero"] })),
                    TargetDecl::hand(1, 1, json!({ "of": ["hand"] })),
                ],
                modes: vec![ModeDecl {
                    kind: PromptKind::Mode,
                    options: vec!["red".to_string(), "blue".to_string()],
                }],
                cry: Some(hook(|_| vec![note("tricky:ran")])),
                ..Script::default()
            }),
        ),
        (
            windfast.id.clone(),
            both(Script {
                static_flags: Some(StaticFlags {
                    attack_from_hand: Some(true),
                    bounce_attacker: Some(true),
                    ..Default::default()
                }),
                ..Script::default()
            }),
        ),
        (
            prime.id.clone(),
            both(Script {
                static_flags: Some(StaticFlags {
                    attack_joiners: Some(true),
                    ..Default::default()
                }),
                ..Script::default()
            }),
        ),
        (
            lane_locked.id.clone(),
            both(Script {
                static_flags: Some(StaticFlags {
                    attacked_only_from_lane: Some(true),
                    ..Default::default()
                }),
                ..Script::default()
            }),
        ),
        (
            lane_lure.id.clone(),
            both(Script {
                static_flags: Some(StaticFlags {
                    attacked_only_from_lane: Some(true),
                    ..Default::default()
                }),
                start_of_turn: Some(hook(|_ctx| {
                    vec![forced_attacks_on(json_as(
                        json!({ "target": { "of": "self" }, "attackers": "enemy" }),
                    ))]
                })),
                ..Script::default()
            }),
        ),
        (
            snapper.id.clone(),
            both(Script {
                triggers: vec![
                    TriggerDef::new(
                        "snap",
                        &[GameEventType::AttackDeclared],
                        |_ctx, event| match event {
                            GameEvent::AttackDeclared { target_id, .. } => {
                                vec![destroy(json_as(json!({
                                    "target": { "of": "instance", "instanceId": target_id },
                                })))]
                            }
                            _ => vec![],
                        },
                    )
                    .with_when(|_ctx, event| {
                        matches!(event, GameEvent::AttackDeclared { forced: false, .. })
                    }),
                ],
                ..Script::default()
            }),
        ),
        (
            guard.id.clone(),
            both(Script {
                replacements: vec![replacement(
                    "guard",
                    ReplacementMoment::LethalHit,
                    json!({ "redirect": "self" }),
                )],
                ..Script::default()
            }),
        ),
        (
            guard2.id.clone(),
            both(Script {
                replacements: vec![replacement(
                    "guard2",
                    ReplacementMoment::LethalHit,
                    json!({ "redirect": "self" }),
                )],
                ..Script::default()
            }),
        ),
    ])
});

// Harness

pub fn register() {
    let mut defs: CardDefs = registered_catalog().clone();
    for card in MB22_DEFS.iter() {
        defs.insert(card.id.clone(), card.clone());
    }
    register_catalog(defs);
    let mut merged: IndexMap<String, CardScripts> = registered_scripts().clone();
    merged.extend(MB22_SCRIPTS.clone());
    register_scripts(merged);
}

/// Past both mulligans, in p1's first main phase.
pub fn playing(seed: &str) -> GameState {
    let created = new_game(seed, None);
    register();
    let mut state = begin_game(&created).state;
    let keep: Vec<String> = state.players.p1.hand.iter().map(|card| card.id.clone()).collect();
    state = act(
        &state,
        json!({ "type": "mulligan", "keep": keep, "playerId": "p1" }),
    );
    let keep: Vec<String> = state.players.p2.hand.iter().map(|card| card.id.clone()).collect();
    state = act(
        &state,
        json!({ "type": "mulligan", "keep": keep, "playerId": "p2" }),
    );
    state
}

/// §9.3: the live game and its replay agree.
pub fn replays_to(start: &GameState, log: &[Action], live: &GameState) -> bool {
    let mut state = start.clone();
    for action in log {
        let result = reduce(&state, action);
        if let Some(error) = &result.error {
            panic!("replay rejected {}: {error}", action.action_type());
        }
        state = result.state;
    }
    hash_state(&state) == hash_state(live)
}

/// Logs every action it plays, for a test to replay.
#[derive(Clone, Debug)]
pub struct Recorder {
    current: GameState,
    pub log: Vec<Action>,
}

impl Recorder {
    pub fn state(&self) -> &GameState {
        &self.current
    }

    pub fn play(&mut self, body: impl serde::Serialize) -> ReduceResult {
        let action = next_action(body);
        let result = reduce(&self.current, &action);
        if let Some(error) = &result.error {
            panic!("{error}");
        }
        self.log.push(action);
        self.current = result.state.clone();
        result
    }
}

pub fn recorder(start: &GameState) -> Recorder {
    Recorder {
        current: start.clone(),
        log: Vec::new(),
    }
}
