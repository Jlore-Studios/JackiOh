//! Fixtures for the field workstream (docs/classic-sets.md B3.1 Animated, B5 E20 Lock and Unlock, E21 backrow
//! piles and carriers, E22 Flicker), each a Classic or Classic+ card's shape, cut to the test. Ids `fd-` from
//! 9400 (BUILD §0).

#![expect(
    non_upper_case_globals,
    reason = "a fixture card's static is named as its card, as a value"
)]

use std::sync::LazyLock;

use jackioh_engine::effects::{
    animate, choose_target, damage, destroy_all, flicker, lock_lane, lock_played_zone, lock_random_zone,
    unlock_all,
};
use jackioh_engine::testkit::*;

use super::harness::{act, both, new_game};

/// A cost-1 Core Common printing `name`, `extra` over it.
fn def(name: &str, index: i32, type_: &str, extra: Value) -> CardDef {
    let mut card = json!({
        "id": format!("fd-{name}"),
        "index": index.to_string(),
        "name": format!("{name} (field fixture)"),
        "set": "Core",
        "type": type_,
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": 1,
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

/// A face as def-literal JSON.
fn face(attack: i32, health: i32, keywords: Value) -> Value {
    json!({ "attack": attack, "health": health, "keywords": keywords, "text": "" })
}

fn animated() -> Value {
    json!({ "kind": "Animated" })
}

fn on_your_turn() -> Value {
    json!({ "kind": "Animated on your turn" })
}

/// Classic #5 Tesla: 1/4 Animated Field Trap; zaps each arriving enemy Unit, then animates in Defense.
pub static tesla: LazyLock<CardDef> = LazyLock::new(|| {
    def(
        "tesla",
        9401,
        "Field Trap",
        json!({
            "cost": 2,
            "base": face(1, 4, json!([animated(), { "kind": "Lifesteal" }])),
            "radiant": face(2, 8, json!([animated(), { "kind": "Lifesteal" }])),
        }),
    )
});

/// Plain Animated Trap: fires once on an enemy play, then animates.
pub static springer: LazyLock<CardDef> = LazyLock::new(|| {
    def(
        "springer",
        9402,
        "Trap",
        json!({ "base": face(3, 3, json!([animated()])), "radiant": face(6, 6, json!([animated()])) }),
    )
});

/// Animated Field Trap asking before it animates: `[chooseTarget, animate]` (R113).
pub static asker: LazyLock<CardDef> = LazyLock::new(|| {
    def(
        "asker",
        9403,
        "Field Trap",
        json!({ "base": face(2, 2, json!([animated()])), "radiant": face(4, 4, json!([animated()])) }),
    )
});

/// Classic+ #12.8 Frostspatula: "Animated on your turn" Field Spell, Rush.
pub static spatula: LazyLock<CardDef> = LazyLock::new(|| {
    def(
        "spatula",
        9404,
        "Field Spell",
        json!({
            "cost": 2,
            "base": face(10, 3, json!([on_your_turn(), { "kind": "Rush" }])),
            "radiant": face(20, 6, json!([on_your_turn(), { "kind": "Rush" }])),
        }),
    )
});

/// Plain Animated Field Spell: animates on entering (B3.1 rule 4).
pub static golem: LazyLock<CardDef> = LazyLock::new(|| {
    def(
        "golem",
        9405,
        "Field Spell",
        json!({ "base": face(3, 3, json!([animated()])), "radiant": face(6, 6, json!([animated()])) }),
    )
});

/// Stat-less Animated Field Spell: never animates (R2280000, over R657).
pub static wisp: LazyLock<CardDef> = LazyLock::new(|| {
    def(
        "wisp",
        9406,
        "Field Spell",
        json!({
            "base": { "keywords": [animated()], "text": "wisp" },
            "radiant": { "keywords": [animated()], "text": "wisp" },
        }),
    )
});

/// Carrier whose aura gives its side Stack (Classic+ #33 Ivory Tower's old shape).
pub static tower: LazyLock<CardDef> =
    LazyLock::new(|| def("tower", 9407, "Field Spell", json!({ "cost": 2 })));

/// Classic+ #33 Ivory Tower now: a carrier taking one Unit a stay (R653).
pub static fuser: LazyLock<CardDef> =
    LazyLock::new(|| def("fuser", 9408, "Field Spell", json!({ "cost": 2 })));

/// Field Spell with Stack: tops an occupied backrow zone, no aura (B5 E21).
pub static cover: LazyLock<CardDef> = LazyLock::new(|| {
    def(
        "cover",
        9409,
        "Field Spell",
        json!({
            "base": { "keywords": [{ "kind": "Stack" }], "text": "Stack" },
            "radiant": { "keywords": [{ "kind": "Stack" }], "text": "Stack" },
        }),
    )
});

/// Field Spell, aura +2 attack to its side's units: off under a pile.
pub static banner: LazyLock<CardDef> = LazyLock::new(|| def("banner", 9410, "Field Spell", json!({})));

/// Face-down Trap noting each enemy play it answers: silent under a pile.
pub static watcher: LazyLock<CardDef> = LazyLock::new(|| def("watcher", 9411, "Trap", json!({})));

/// Field Trap (not Animated) noting every enemy play, each time.
pub static listener: LazyLock<CardDef> = LazyLock::new(|| def("listener", 9412, "Field Trap", json!({})));

/// Animated Field Trap noting every enemy play and animating: a `cardPlayed` turret.
pub static ears: LazyLock<CardDef> = LazyLock::new(|| {
    def(
        "ears",
        9413,
        "Field Trap",
        json!({ "base": face(1, 5, json!([animated()])), "radiant": face(2, 10, json!([animated()])) }),
    )
});

/// Spell: destroys its caster's backrow, then asks (a pause after a carrier is gone, R446).
pub static wrecker: LazyLock<CardDef> = LazyLock::new(|| def("wrecker", 9414, "Spell", json!({})));

/// Classic+ #34's first mode as a Spell: Lock a random enemy zone.
pub static leak: LazyLock<CardDef> = LazyLock::new(|| def("leak", 9415, "Spell", json!({})));

/// Classic #84 Lockdown: after either player plays a permanent, Lock its zone.
pub static lockdown: LazyLock<CardDef> =
    LazyLock::new(|| def("lockdown", 9416, "Field Spell", json!({ "cost": 2 })));

/// Classic+ #1 Doom Shroom: fires on an enemy play, Locks its own zone.
pub static doom: LazyLock<CardDef> = LazyLock::new(|| def("doom", 9417, "Trap", json!({})));

/// Classic #71 Lane Eater: Cry: Lock this lane (Radiant: its enemy side).
pub static eater: LazyLock<CardDef> = LazyLock::new(|| {
    def(
        "eater",
        9418,
        "Unit",
        json!({ "cost": 3, "base": face(4, 4, json!([])), "radiant": face(8, 8, json!([])) }),
    )
});

/// Field Spell noting every death it answers, but not the one uncovering it (R212).
pub static mourner: LazyLock<CardDef> = LazyLock::new(|| def("mourner", 9419, "Field Spell", json!({})));

/// Classic+ #77's Unlock half: Unlock every zone.
pub static unlocker: LazyLock<CardDef> = LazyLock::new(|| def("unlocker", 9420, "Spell", json!({})));

/// Classic #14's Radiant move as a Spell: flicker a chosen Unit, then pause to ask.
pub static blink: LazyLock<CardDef> = LazyLock::new(|| def("blink", 9421, "Spell", json!({})));

/// Stat-less Animated Trap noting every enemy play: fires, stays face-up in its zone (R2280000).
pub static mote: LazyLock<CardDef> = LazyLock::new(|| {
    def(
        "mote",
        9422,
        "Trap",
        json!({
            "base": { "keywords": [animated()], "text": "mote" },
            "radiant": { "keywords": [animated()], "text": "mote" },
        }),
    )
});

/// Attack and Health per Plague Counter on `bloom`.
pub const BLOOM_STATS: i32 = 3;

/// Stinkyscape+ #87 Frontier Flora: stat-less Animated Field Spell with stats only while it carries a Plague
/// Counter (R3542000).
pub static bloom: LazyLock<CardDef> = LazyLock::new(|| {
    def(
        "bloom",
        9423,
        "Field Spell",
        json!({
            "base": { "keywords": [animated()], "text": "bloom" },
            "radiant": { "keywords": [animated()], "text": "bloom" },
        }),
    )
});

pub static FIELD_DEFS: LazyLock<Vec<CardDef>> = LazyLock::new(|| {
    vec![
        tesla.clone(),
        springer.clone(),
        asker.clone(),
        spatula.clone(),
        golem.clone(),
        wisp.clone(),
        tower.clone(),
        fuser.clone(),
        cover.clone(),
        banner.clone(),
        watcher.clone(),
        listener.clone(),
        ears.clone(),
        wrecker.clone(),
        leak.clone(),
        lockdown.clone(),
        doom.clone(),
        eater.clone(),
        unlocker.clone(),
        blink.clone(),
        mourner.clone(),
        mote.clone(),
        bloom.clone(),
    ]
});

/// The running card's memory key `note` writes.
pub const NOTES: &str = "fdNotes";

/// Appends `name` to the running card's notes, in the state and the context's copy.
pub fn note(name: impl Into<String>) -> Effect {
    let name: String = name.into();
    Effect::new("fd:note", move |ctx| {
        let Some(id) = ctx.self_.as_ref().map(|card| card.id.clone()) else {
            return;
        };
        let mut written = match find_instance(ctx.state, &id) {
            Some(live) => notes_of(live),
            None => notes_of(ctx.self_.as_ref()),
        };
        written.push(name.clone());
        if let Some(live) = find_instance_mut(ctx.state, &id) {
            live.memory.insert(NOTES.to_string(), json!(written));
        }
        if let Some(own) = ctx.self_.as_mut() {
            own.memory.insert(NOTES.to_string(), json!(written));
        }
    })
}

/// A card's notes: pass `&card`, `Some(&card)` or `None`.
pub fn notes_of<'a>(card: impl Into<Option<&'a CardInstance>>) -> Vec<String> {
    match card
        .into()
        .and_then(|card| card.memory.get(NOTES))
        .and_then(Value::as_array)
    {
        Some(entries) => entries
            .iter()
            .filter_map(|entry| entry.as_str().map(str::to_string))
            .collect(),
        None => vec![],
    }
}

fn enemy_play(ctx: &mut EffectContext<'_>, event: &GameEvent) -> bool {
    matches!(event, GameEvent::CardPlayed { player, .. } if *player != ctx.controller)
}

fn tesla_face(amount: i32) -> Script {
    Script {
        triggers: vec![TriggerDef::new("fd-tesla-zap", &[GameEventType::Summoned], move |_ctx, event| {
            match event {
                GameEvent::Summoned { instance_id, .. } => vec![
                    damage(json_as(json!({ "to": { "of": "instance", "instanceId": instance_id }, "amount": amount }))),
                    animate(json_as(json!({ "position": "DEF" }))),
                ],
                _ => vec![],
            }
        })
        .with_when(|ctx, event| {
            matches!(event, GameEvent::Summoned { player, row: Row::Units, .. } if *player != ctx.controller)
        })],
        ..Script::default()
    }
}

fn enemy_play_noter(id: &'static str, entry: &'static str, animates: bool) -> Script {
    Script {
        triggers: vec![
            TriggerDef::new(id, &[GameEventType::CardPlayed], move |_ctx, _event| {
                let mut effects = vec![note(entry)];
                if animates {
                    effects.push(animate(Default::default()));
                }
                effects
            })
            .with_when(enemy_play),
        ],
        ..Script::default()
    }
}

pub static FIELD_SCRIPTS: LazyLock<IndexMap<String, CardScripts>> = LazyLock::new(|| {
    IndexMap::from([
        (
            tesla.id.clone(),
            CardScripts {
                base: tesla_face(4),
                radiant: tesla_face(8),
            },
        ),
        (springer.id.clone(), both(enemy_play_noter("fd-spring", "sprang", true))),
        (
            asker.id.clone(),
            both(Script {
                triggers: vec![TriggerDef::new("fd-ask", &[GameEventType::CardPlayed], |_ctx, _event| {
                    vec![
                        choose_target(json_as(json!({ "step": "hit", "scope": { "side": "enemy", "of": ["unit", "hero"] } }))),
                        note("tail"),
                        animate(Default::default()),
                    ]
                })
                .with_when(enemy_play)],
                resume: IndexMap::from([(
                    "hit",
                    hook(|_ctx| {
                        vec![
                            damage(json_as(json!({ "to": { "of": "chosen" }, "amount": 1 }))),
                            note("answered"),
                        ]
                    }),
                )]),
                ..Script::default()
            }),
        ),
        (
            spatula.id.clone(),
            both(Script {
                end_of_turn: Some(hook(|ctx| {
                    let where_ = match ctx.self_.as_ref().map(|card| &card.zone) {
                        Some(Zone::Field { row, .. }) => row.as_str(),
                        _ => "gone",
                    };
                    vec![note(where_)]
                })),
                ..Script::default()
            }),
        ),
        (
            tower.id.clone(),
            both(Script {
                static_flags: Some(StaticFlags {
                    carrier: Some(true),
                    ..StaticFlags::default()
                }),
                aura: Some(aura_hook(|a| {
                    let controller = a.self_.controller;
                    vec![AuraEntry {
                        applies: Box::new(move |card: &CardInstance| card.controller == controller),
                        mod_: StatMod {
                            keywords: Some(vec![Keyword::Stack]),
                            ..StatMod::default()
                        },
                    }]
                })),
                ..Script::default()
            }),
        ),
        (
            fuser.id.clone(),
            both(Script {
                static_flags: Some(StaticFlags {
                    fuses_carried: Some(true),
                    ..StaticFlags::default()
                }),
                ..Script::default()
            }),
        ),
        (wisp.id.clone(), both(Script::default())),
        (
            bloom.id.clone(),
            both(Script {
                stat_line_when: Some(read_hook(|args| plague_on(args.self_) > 0)),
                aura: Some(aura_hook(|args| {
                    let tokens = plague_on(args.self_);
                    if tokens == 0 {
                        return Vec::new();
                    }
                    let id = args.self_.id.clone();
                    vec![AuraEntry {
                        applies: Box::new(move |card: &CardInstance| card.id == id),
                        mod_: StatMod {
                            attack: Some(tokens * BLOOM_STATS),
                            max_health: Some(tokens * BLOOM_STATS),
                            ..StatMod::default()
                        },
                    }]
                })),
                ..Script::default()
            }),
        ),
        (
            banner.id.clone(),
            both(Script {
                aura: Some(aura_hook(|a| {
                    let controller = a.self_.controller;
                    vec![AuraEntry {
                        applies: Box::new(move |card: &CardInstance| {
                            card.controller == controller && card.zone.z() == ZoneName::Field
                        }),
                        mod_: StatMod {
                            attack: Some(2),
                            ..StatMod::default()
                        },
                    }]
                })),
                ..Script::default()
            }),
        ),
        (watcher.id.clone(), both(enemy_play_noter("fd-watch", "watched", false))),
        (listener.id.clone(), both(enemy_play_noter("fd-listen", "heard", false))),
        (ears.id.clone(), both(enemy_play_noter("fd-ears", "heard", true))),
        (mote.id.clone(), both(enemy_play_noter("fd-mote", "moted", true))),
        (
            wrecker.id.clone(),
            both(Script {
                cry: Some(hook(|_ctx| {
                    vec![
                        destroy_all(json_as(json!({ "side": "self", "rows": ["backrow"] }))),
                        choose_target(json_as(json!({ "step": "after", "scope": { "side": "enemy", "of": ["hero"] } }))),
                    ]
                })),
                resume: IndexMap::from([("after", hook(|_ctx| vec![]))]),
                ..Script::default()
            }),
        ),
        (
            leak.id.clone(),
            both(Script {
                cry: Some(hook(|_ctx| vec![lock_random_zone(json_as(json!({ "side": "enemy" })))])),
                ..Script::default()
            }),
        ),
        (
            lockdown.id.clone(),
            both(Script {
                triggers: vec![TriggerDef::new("fd-lockdown", &[GameEventType::CardPlayed], |_ctx, _event| {
                    vec![lock_played_zone(Default::default())]
                })],
                ..Script::default()
            }),
        ),
        (
            doom.id.clone(),
            both(Script {
                triggers: vec![TriggerDef::new("fd-doom", &[GameEventType::CardPlayed], |_ctx, _event| {
                    vec![note("doomed")]
                })
                .with_when(enemy_play)],
                ..Script::default()
            }),
        ),
        (
            eater.id.clone(),
            CardScripts {
                base: Script {
                    cry: Some(hook(|_ctx| vec![lock_lane(Default::default())])),
                    ..Script::default()
                },
                radiant: Script {
                    cry: Some(hook(|_ctx| vec![lock_lane(json_as(json!({ "side": "enemy" })))])),
                    ..Script::default()
                },
            },
        ),
        (
            unlocker.id.clone(),
            both(Script {
                cry: Some(hook(|_ctx| vec![unlock_all(Default::default())])),
                ..Script::default()
            }),
        ),
        (
            mourner.id.clone(),
            both(Script {
                triggers: vec![TriggerDef::new("fd-mourn", &[GameEventType::Destroyed], |_ctx, _event| {
                    vec![note("mourned")]
                })],
                ..Script::default()
            }),
        ),
        (
            blink.id.clone(),
            both(Script {
                targets: vec![TargetDecl::target(1, 1, Value::Null)],
                cry: Some(hook(|_ctx| {
                    vec![
                        flicker(json_as(json!({ "target": { "of": "chosen" } }))),
                        choose_target(json_as(json!({ "step": "then", "scope": { "side": "enemy", "of": ["hero"] } }))),
                    ]
                })),
                resume: IndexMap::from([("then", hook(|_ctx| vec![]))]),
                ..Script::default()
            }),
        ),
    ])
});

pub fn field_game(seed: &str) -> GameState {
    let state = new_game(seed, None);
    let mut defs: CardDefs = registered_catalog().clone();
    for card in FIELD_DEFS.iter() {
        defs.insert(card.id.clone(), card.clone());
    }
    register_catalog(defs);
    let mut merged: IndexMap<String, CardScripts> = registered_scripts().clone();
    merged.extend(FIELD_SCRIPTS.clone());
    register_scripts(merged);
    state
}

/// Both mulligans kept, in p1's turn-1 main phase.
pub fn playing(seed: &str) -> GameState {
    let mut state = begin_game(&field_game(seed)).state;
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

/// Sets a player's mana.
pub fn flush(state: &mut GameState, player: PlayerId, mana: i32) {
    state.players[player].mana.current = mana;
    state.players[player].mana.max = mana;
}
