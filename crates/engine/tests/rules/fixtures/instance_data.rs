//! Instance-data fixtures (docs/classic-sets.md B2.7, B3.3, B3.4, E38, E39): Classic and Classic+ card shapes
//! via the effects library (BUILD §0), registered by `instance_game`.

#![expect(
    non_upper_case_globals,
    reason = "a fixture card's static is named as its card, as a value"
)]

use std::sync::LazyLock;

use jackioh_engine::effects::{
    buff_cards, choose_mode, choose_target, chosen_tuning_number, damage, degrade, discover_number, draw,
    enchant, gain_brittle, give_brittle, grant_keyword_cards, remember, set_number, transform_random,
    translate, upgrade,
};
use jackioh_engine::testkit::*;

use super::catalog::vanilla_deck;
use super::harness::{both, setup_catalog};

fn def(name: &str, index: i32, overrides: Value) -> CardDef {
    let mut card = json!({
        "id": format!("id-{name}"),
        "index": index.to_string(),
        "name": format!("{name} (instance-data fixture)"),
        "set": "Core",
        "type": "Unit",
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": 1,
        "base": { "attack": 2, "health": 2, "keywords": [], "text": name },
        "radiant": { "attack": 4, "health": 4, "keywords": [], "text": name },
    });
    if let (Some(target), Value::Object(overrides)) = (card.as_object_mut(), overrides) {
        for (key, value) in overrides {
            target.insert(key, value);
        }
    }
    json_as(card)
}

/// Classic+ #74's printed Brittle, on a Unit.
pub static brittle_unit: LazyLock<CardDef> = LazyLock::new(|| {
    def(
        "brittle-unit",
        4401,
        json!({
            "base": { "attack": 2, "health": 3, "keywords": [{ "kind": "Brittle", "n": 2 }], "text": "Brittle 2" },
            "radiant": { "attack": 4, "health": 6, "keywords": [{ "kind": "Brittle", "n": 4 }], "text": "Brittle 4" },
        }),
    )
});

/// Classic+ #74 Twice Forward One Step Backwards: a Brittle Field Trap (never fired here).
pub static brittle_trap: LazyLock<CardDef> = LazyLock::new(|| {
    def(
        "brittle-trap",
        4402,
        json!({
            "type": "Field Trap",
            "cost": 2,
            "base": { "keywords": [{ "kind": "Brittle", "n": 3 }], "text": "Brittle 3" },
            "radiant": { "keywords": [{ "kind": "Brittle", "n": 6 }], "text": "Brittle 6" },
        }),
    )
});

/// The same as a plain Trap: set face-down, its Brittle counts only once revealed (R687).
pub static brittle_set_trap: LazyLock<CardDef> = LazyLock::new(|| {
    def(
        "brittle-set-trap",
        4470,
        json!({
            "type": "Trap",
            "cost": 2,
            "base": { "keywords": [{ "kind": "Brittle", "n": 3 }], "text": "Brittle 3" },
            "radiant": { "keywords": [{ "kind": "Brittle", "n": 6 }], "text": "Brittle 6" },
        }),
    )
});

/// R4817000: S #135.1 Sack's shape, Brittle on Radiant only.
pub static brittle_radiant_only: LazyLock<CardDef> = LazyLock::new(|| {
    def(
        "brittle-radiant-only",
        4471,
        json!({
            "base": { "attack": 0, "health": 4, "keywords": [], "text": "Sack shape" },
            "radiant": { "attack": 0, "health": 8, "keywords": [{ "kind": "Brittle", "n": 1 }], "text": "Brittle 1" },
        }),
    )
});

/// R4817000: S #9 Ticketed's shape on a Unit, Brittle on base only.
pub static brittle_base_only: LazyLock<CardDef> = LazyLock::new(|| {
    def(
        "brittle-base-only",
        4472,
        json!({
            "base": { "attack": 2, "health": 2, "keywords": [{ "kind": "Brittle", "n": 3 }], "text": "Brittle 3" },
            "radiant": { "attack": 4, "health": 4, "keywords": [], "text": "Ticketed shape" },
        }),
    )
});

/// A plain body: room on every menu row but the keyword add.
pub static body: LazyLock<CardDef> = LazyLock::new(|| {
    def(
        "body",
        4403,
        json!({
            "cost": 2,
            "base": { "attack": 3, "health": 4, "keywords": [], "text": "3/4" },
            "radiant": { "attack": 6, "health": 8, "keywords": [], "text": "6/8" },
        }),
    )
});

/// Its Death asks, so a crumble's death pauses the settle (R113).
pub static asker: LazyLock<CardDef> = LazyLock::new(|| {
    def(
        "asker",
        4404,
        json!({
            "base": { "attack": 1, "health": 1, "keywords": [], "text": "Death: choose" },
            "radiant": { "attack": 2, "health": 2, "keywords": [], "text": "Death: choose" },
        }),
    )
});

/// Numbered `Keyword`s (B3.4 rule 3's X row).
pub static numbered_body: LazyLock<CardDef> = LazyLock::new(|| {
    def(
        "numbered",
        4405,
        json!({
            "base": {
                "attack": 2,
                "health": 2,
                "keywords": [{ "kind": "Armor", "n": 2 }, { "kind": "Lucky", "n": 1 }, { "kind": "Spell Damage", "n": 1 }, { "kind": "Taunt" }],
                "text": "Armor 2, Lucky 1, Spell Damage +1, Taunt",
            },
            "radiant": {
                "attack": 4,
                "health": 4,
                "keywords": [{ "kind": "Armor", "n": 4 }, { "kind": "Lucky", "n": 2 }, { "kind": "Spell Damage", "n": 2 }, { "kind": "Taunt" }],
                "text": "Armor 4, Lucky 2, Spell Damage +2, Taunt",
            },
        }),
    )
});

/// Declared numbers (B3.4 rule 5) at their default steps: `big` 2 then 4, `huge` a quarter (5, then 10),
/// never above 22 on the base face; `threshold` never below 2. Cry: deal {damage} to the enemy hero.
pub static numbered: LazyLock<CardDef> = LazyLock::new(|| {
    def(
        "params",
        4406,
        json!({
            "type": "Spell",
            "cost": 2,
            "params": [
                { "key": "damage", "base": 2, "radiant": 4, "better": "up" },
                { "key": "threshold", "base": 3, "radiant": 3, "better": "down", "min": 2 },
                { "key": "big", "base": 8, "radiant": 16, "better": "up" },
                { "key": "huge", "base": 20, "radiant": 40, "better": "up", "max": 44 },
            ],
            "base": { "keywords": [], "text": "Deal {damage} damage. {threshold} {big} {huge}" },
            "radiant": { "keywords": [], "text": "Deal {damage} damage. {threshold} {big} {huge}" },
        }),
    )
});

/// Classic+ #69 Buff Billy; Cry: Upgrade this X (2X) times.
pub static billy: LazyLock<CardDef> = LazyLock::new(|| {
    def(
        "billy",
        4407,
        json!({
            "cost": "X",
            "base": { "attack": 0, "health": 0, "xStats": { "attack": 3, "health": 3 }, "keywords": [], "text": "This is a 3X/3X." },
            "radiant": { "attack": 0, "health": 0, "xStats": { "attack": 7, "health": 7 }, "keywords": [], "text": "This is a 7X/7X." },
        }),
    )
});

/// Deals X to the enemy hero, so its tuned X shows at resolution (B3.4 rule 3).
pub static x_bolt: LazyLock<CardDef> = LazyLock::new(|| {
    def(
        "x-bolt",
        4408,
        json!({
            "type": "Spell",
            "cost": "X",
            "base": { "keywords": [], "text": "Deal X." },
            "radiant": { "keywords": [], "text": "Deal X." },
        }),
    )
});

/// Echo 1 (§6.1): 1 to the enemy hero per resolution.
pub static echo_bolt: LazyLock<CardDef> = LazyLock::new(|| {
    def(
        "echo-bolt",
        4409,
        json!({
            "type": "Spell",
            "cost": 1,
            "base": { "keywords": [], "text": "Echo 1. Deal 1." },
            "radiant": { "keywords": [], "text": "Echo 1. Deal 1." },
        }),
    )
});

/// "Tribute 2" (§6.3) as a static flag.
pub static tributer: LazyLock<CardDef> = LazyLock::new(|| {
    def(
        "tributer",
        4410,
        json!({
            "cost": 3,
            "base": { "attack": 5, "health": 5, "keywords": [], "text": "Tribute 2" },
            "radiant": { "attack": 10, "health": 10, "keywords": [], "text": "Tribute 2" },
        }),
    )
});

/// "Activate 2: deal 1 damage" (B3.2).
pub static activator: LazyLock<CardDef> = LazyLock::new(|| {
    def(
        "activator",
        4411,
        json!({
            "base": { "attack": 1, "health": 1, "keywords": [], "text": "Activate 2" },
            "radiant": { "attack": 2, "health": 2, "keywords": [], "text": "Activate 2" },
        }),
    )
});

/// Classic+ #22 Blood Moon: Radiant is a Field Trap (B2.7).
pub static blood_moon: LazyLock<CardDef> = LazyLock::new(|| {
    def(
        "blood-moon",
        4412,
        json!({
            "type": "Trap",
            "base": { "keywords": [], "text": "Trap" },
            "radiant": { "type": "Field Trap", "keywords": [], "text": "Field Trap" },
        }),
    )
});

/// Classic #5 Tesla: an Animated Field Trap with a unit face (B3.1).
pub static tesla: LazyLock<CardDef> = LazyLock::new(|| {
    def(
        "tesla",
        4413,
        json!({
            "type": "Field Trap",
            "base": { "attack": 1, "health": 4, "keywords": [{ "kind": "Animated" }], "text": "Animated" },
            "radiant": { "attack": 2, "health": 8, "keywords": [{ "kind": "Animated" }], "text": "Animated" },
        }),
    )
});

/// Immutable (§6.1, R23): no Degrade or Upgrade changes it (B3.4 rule 2).
pub static stoic: LazyLock<CardDef> = LazyLock::new(|| {
    def(
        "stoic",
        4414,
        json!({
            "base": { "attack": 3, "health": 3, "keywords": [{ "kind": "Immutable" }], "text": "Immutable" },
            "radiant": { "attack": 6, "health": 6, "keywords": [{ "kind": "Immutable" }], "text": "Immutable" },
        }),
    )
});

/// Bodies for the cost row's two bounds (B3.4 rule 3).
pub static free_body: LazyLock<CardDef> = LazyLock::new(|| def("free", 4415, json!({ "cost": 0 })));
pub static dear_body: LazyLock<CardDef> = LazyLock::new(|| def("dear", 4416, json!({ "cost": 4 })));

/// A Degrade may take its Rush, never its "Can't attack".
pub static shackled: LazyLock<CardDef> = LazyLock::new(|| {
    def(
        "shackled",
        4417,
        json!({
            "base": { "attack": 2, "health": 2, "keywords": [{ "kind": "Can't attack" }, { "kind": "Rush" }], "text": "Can't attack, Rush" },
            "radiant": { "attack": 4, "health": 4, "keywords": [{ "kind": "Can't attack" }, { "kind": "Rush" }], "text": "Can't attack, Rush" },
        }),
    )
});

/// Classic+ #72 Book of Nerf: a target prompt, then the Degrades.
pub static nerfer: LazyLock<CardDef> = LazyLock::new(|| {
    def(
        "nerfer",
        4418,
        json!({
            "type": "Spell",
            "params": [{ "key": "times", "base": 3, "radiant": 5, "better": "up" }],
            "base": { "keywords": [], "text": "Choose a unit. Degrade it {times} times." },
            "radiant": { "keywords": [], "text": "Choose a unit. Degrade it {times} times." },
        }),
    )
});

/// Classic+ #41 KY's Constant: a hand card, then one of its numbers set to 3.
pub static constant: LazyLock<CardDef> = LazyLock::new(|| {
    def(
        "constant",
        4419,
        json!({
            "type": "Spell",
            "base": { "keywords": [], "text": "Change a random number to 3." },
            "radiant": { "keywords": [], "text": "Discover a number and change it to 3." },
        }),
    )
});

/// Classic+ #8 Withering Storm.
pub static withering: LazyLock<CardDef> = LazyLock::new(|| {
    def(
        "withering",
        4420,
        json!({
            "type": "Spell",
            "cost": 2,
            "params": [{ "key": "cards", "base": 4, "radiant": 4, "better": "up" }],
            "base": { "keywords": [], "text": "Degrade {cards} random cards in your opponent's deck. Draw 1." },
            "radiant": { "keywords": [], "text": "Degrade every card in your opponent's deck. Draw 1." },
        }),
    )
});

/// Classic+ #70 Chaos Machine: each start and end of your turn, Upgrade one of yours, Degrade one of theirs.
pub static chaos_machine: LazyLock<CardDef> = LazyLock::new(|| {
    def(
        "chaos-machine",
        4421,
        json!({
            "type": "Field Spell",
            "cost": 2,
            "base": { "keywords": [], "text": "Chaos" },
            "radiant": { "keywords": [], "text": "Chaos" },
        }),
    )
});

/// Classic+ #23 Dropshipping, cut down to its Brittle.
pub static dropship: LazyLock<CardDef> = LazyLock::new(|| {
    def(
        "dropship",
        4422,
        json!({
            "type": "Spell",
            "params": [{ "key": "brittle", "base": 2, "radiant": 2, "better": "up" }],
            "base": { "keywords": [], "text": "Give each card in your hand Brittle {brittle}." },
            "radiant": { "keywords": [], "text": "Give each card in your hand Brittle {brittle}." },
        }),
    )
});

/// Classic+ #40 Appropriations' Military: your Units on field, in hand and deck get +2 Attack and Rush.
pub static military: LazyLock<CardDef> = LazyLock::new(|| {
    def(
        "military",
        4423,
        json!({
            "type": "Spell",
            "cost": 2,
            "base": { "keywords": [], "text": "Military" },
            "radiant": { "keywords": [], "text": "Military" },
        }),
    )
});

/// Classic+ #40's Education: your hand gains Cast on draw (an enchantment).
pub static educator: LazyLock<CardDef> = LazyLock::new(|| {
    def(
        "educator",
        4424,
        json!({
            "type": "Spell",
            "base": { "keywords": [], "text": "Education" },
            "radiant": { "keywords": [], "text": "Education" },
        }),
    )
});

/// R749 (Classic #46 Divine Favor, #54 Rewind): a number only the Radiant face prints, tuned there only.
pub static radiant_number: LazyLock<CardDef> = LazyLock::new(|| {
    def(
        "radiant-number",
        4425,
        json!({
            "type": "Spell",
            "params": [{ "key": "times", "base": 1, "radiant": 2, "better": "up", "tunedOn": "radiant" }],
            "base": { "keywords": [], "text": "Do it." },
            "radiant": { "keywords": [], "text": "Do it {times|time|times}." },
        }),
    )
});

/// R1431, the mirror (Classic #11 Mind Melt): a number only the base face prints and tunes.
pub static base_number: LazyLock<CardDef> = LazyLock::new(|| {
    def(
        "base-number",
        4426,
        json!({
            "type": "Spell",
            "params": [{ "key": "cards", "base": 2, "radiant": 2, "better": "up", "tunedOn": "base" }],
            "base": { "keywords": [], "text": "Exile {cards|card|cards}." },
            "radiant": { "keywords": [], "text": "Exile them all." },
        }),
    )
});

/// ME-CN, R1300: Meditative #32's "Get ready to learn Chinese": both hands and decks show in Chinese from now
/// on.
pub static translator: LazyLock<CardDef> = LazyLock::new(|| {
    def(
        "translator",
        4427,
        json!({
            "type": "Spell",
            "base": { "keywords": [], "text": "Translate" },
            "radiant": { "keywords": [], "text": "Translate" },
        }),
    )
});

/// MD-B18, R925: a Unit translating itself on entering a hand.
pub static greeter: LazyLock<CardDef> = LazyLock::new(|| {
    def(
        "greeter",
        4428,
        json!({
            "base": { "keywords": [], "text": "When this enters your hand: translate it." },
            "radiant": { "keywords": [], "text": "When this enters your hand: translate it." },
        }),
    )
});

/// MD-B18, R925: a Unit remembering being dealt: its start-of-game clause runs on arrival (R151).
pub static opener: LazyLock<CardDef> = LazyLock::new(|| {
    def(
        "opener",
        4429,
        json!({
            "base": { "keywords": [], "text": "Opened." },
            "radiant": { "keywords": [], "text": "Opened." },
        }),
    )
});

/// MD-B18, R925: Meditative #37, a Spell replacing itself in hand with a random Radiant (0) Chinese card,
/// which runs its own arrival hooks.
pub static bottle: LazyLock<CardDef> = LazyLock::new(|| {
    def(
        "bottle",
        4430,
        json!({
            "type": "Spell",
            "base": { "keywords": [], "text": "When this enters your hand: replace it." },
            "radiant": { "keywords": [], "text": "When this enters your hand: replace it." },
        }),
    )
});

/// R1160 (Meditative #84 Volatility): Buffs and Nerfs count twice (Radiant: Buffs thrice, Nerfs once).
pub static volatile: LazyLock<CardDef> = LazyLock::new(|| {
    def(
        "volatile",
        4431,
        json!({
            "cost": 2,
            "base": {
                "attack": 3,
                "health": 4,
                "keywords": [{ "kind": "Taunt" }, { "kind": "Rush" }, { "kind": "Armor", "n": 3 }, { "kind": "Can't attack" }],
                "text": "Buffs and Nerfs are twice as effective on this.",
            },
            "radiant": {
                "attack": 6,
                "health": 8,
                "keywords": [{ "kind": "Taunt" }, { "kind": "Rush" }, { "kind": "Armor", "n": 3 }, { "kind": "Can't attack" }],
                "text": "Buffs are three times as effective on this.",
            },
        }),
    )
});

pub static INSTANCE_DEFS: LazyLock<Vec<CardDef>> = LazyLock::new(|| {
    vec![
        brittle_unit.clone(),
        brittle_trap.clone(),
        brittle_set_trap.clone(),
        brittle_radiant_only.clone(),
        brittle_base_only.clone(),
        body.clone(),
        asker.clone(),
        numbered_body.clone(),
        numbered.clone(),
        billy.clone(),
        x_bolt.clone(),
        echo_bolt.clone(),
        tributer.clone(),
        activator.clone(),
        blood_moon.clone(),
        tesla.clone(),
        stoic.clone(),
        free_body.clone(),
        dear_body.clone(),
        shackled.clone(),
        nerfer.clone(),
        constant.clone(),
        withering.clone(),
        chaos_machine.clone(),
        dropship.clone(),
        military.clone(),
        educator.clone(),
        radiant_number.clone(),
        base_number.clone(),
        translator.clone(),
        greeter.clone(),
        opener.clone(),
        bottle.clone(),
        volatile.clone(),
    ]
});

/// `asker`'s Death step, re-entered by the answer.
pub const ASKER_STEP: &str = "asked";
/// `nerfer`'s target-prompt step.
pub const NERF_STEP: &str = "nerf";
/// `constant`'s Radiant Discover step.
pub const CONSTANT_STEP: &str = "picked";

fn to_enemy_hero(amount: i32) -> Effect {
    damage(json_as(json!({ "to": { "of": "enemyHero" }, "amount": amount })))
}

fn constant_targets() -> Vec<TargetDecl> {
    vec![TargetDecl::hand(1, 1, json!({ "of": ["hand"] }))]
}

fn chaos_turn() -> Hook {
    hook(|_ctx| {
        vec![
            upgrade(json_as(
                json!({ "scope": { "side": "self", "zones": ["hand", "field"] }, "random": 1 }),
            )),
            degrade(json_as(
                json!({ "scope": { "side": "enemy", "zones": ["hand", "field"] }, "random": 1 }),
            )),
        ]
    })
}

pub static INSTANCE_SCRIPTS: LazyLock<IndexMap<String, CardScripts>> = LazyLock::new(|| {
    IndexMap::from([
        (
            asker.id.clone(),
            both(Script {
                death: Some(hook(|_ctx| {
                    vec![choose_mode(json_as(
                        json!({ "options": ["one", "two"], "step": ASKER_STEP }),
                    ))]
                })),
                resume: IndexMap::from([(
                    ASKER_STEP,
                    hook(|ctx| {
                        let two = matches!(ctx.targets.first(), Some(Selection::Mode { option }) if option == "two");
                        vec![to_enemy_hero(if two { 2 } else { 1 })]
                    }),
                )]),
                ..Script::default()
            }),
        ),
        (
            numbered.id.clone(),
            both(Script {
                cry: Some(hook(|ctx| vec![to_enemy_hero(param(&*ctx, "damage"))])),
                ..Script::default()
            }),
        ),
        (
            billy.id.clone(),
            CardScripts {
                base: Script {
                    cry: Some(hook(|ctx| {
                        vec![upgrade(json_as(
                            json!({ "target": { "of": "self" }, "times": ctx.x }),
                        ))]
                    })),
                    ..Script::default()
                },
                radiant: Script {
                    cry: Some(hook(|ctx| {
                        vec![upgrade(json_as(
                            json!({ "target": { "of": "self" }, "times": 2 * ctx.x }),
                        ))]
                    })),
                    ..Script::default()
                },
            },
        ),
        (
            x_bolt.id.clone(),
            both(Script {
                cry: Some(hook(|ctx| vec![to_enemy_hero(ctx.x)])),
                ..Script::default()
            }),
        ),
        (
            echo_bolt.id.clone(),
            both(Script {
                static_flags: Some(StaticFlags {
                    echo: Some(1),
                    ..StaticFlags::default()
                }),
                cry: Some(hook(|_ctx| vec![to_enemy_hero(1)])),
                ..Script::default()
            }),
        ),
        (
            tributer.id.clone(),
            both(Script {
                static_flags: Some(StaticFlags {
                    tribute: Some(2),
                    ..StaticFlags::default()
                }),
                ..Script::default()
            }),
        ),
        (
            activator.id.clone(),
            both(Script {
                activations: vec![ActivationDecl {
                    id: "ping".to_string(),
                    label: "Deal 1 damage".to_string(),
                    uses: ActivationUses::Count(2),
                    cost: None,
                    targets: vec![],
                    modes: vec![],
                    can_activate: None,
                    has: None,
                    run: hook(|_ctx| vec![to_enemy_hero(1)]),
                }],
                ..Script::default()
            }),
        ),
        (
            nerfer.id.clone(),
            both(Script {
                cry: Some(hook(|_ctx| {
                    vec![choose_target(json_as(
                        json!({ "step": NERF_STEP, "scope": { "side": "any" } }),
                    ))]
                })),
                resume: IndexMap::from([(
                    NERF_STEP,
                    hook(|ctx| {
                        let times = param(&*ctx, "times");
                        vec![degrade(json_as(
                            json!({ "target": { "of": "chosen" }, "times": times }),
                        ))]
                    }),
                )]),
                ..Script::default()
            }),
        ),
        (
            constant.id.clone(),
            CardScripts {
                base: Script {
                    targets: constant_targets(),
                    cry: Some(hook(|_ctx| {
                        vec![set_number(json_as(
                            json!({ "target": { "of": "chosen" }, "which": "random", "value": 3 }),
                        ))]
                    })),
                    ..Script::default()
                },
                radiant: Script {
                    targets: constant_targets(),
                    cry: Some(hook(|_ctx| {
                        vec![discover_number(json_as(json!({
                            "target": { "of": "chosen" },
                            "value": 3,
                            "count": 3,
                            "step": CONSTANT_STEP,
                        })))]
                    })),
                    resume: IndexMap::from([(
                        CONSTANT_STEP,
                        hook(|ctx| match chosen_tuning_number(&*ctx) {
                            None => vec![],
                            Some(chosen) => vec![set_number(json_as(json!({
                                "instanceId": chosen.instance_id,
                                "which": chosen.which,
                                "value": 3,
                            })))],
                        }),
                    )]),
                    // R2739000: as C+ #41's, the numbers and their count are read off a hand card.
                    secret_option_counts: true,
                    ..Script::default()
                },
            },
        ),
        (
            withering.id.clone(),
            CardScripts {
                base: Script {
                    cry: Some(hook(|ctx| {
                        let cards = param(&*ctx, "cards");
                        vec![
                            degrade(json_as(
                                json!({ "scope": { "side": "enemy", "zones": ["library"] }, "random": cards }),
                            )),
                            draw(json_as(json!({ "count": 1 }))),
                        ]
                    })),
                    ..Script::default()
                },
                radiant: Script {
                    cry: Some(hook(|_ctx| {
                        vec![
                            degrade(json_as(
                                json!({ "scope": { "side": "enemy", "zones": ["library"] } }),
                            )),
                            draw(json_as(json!({ "count": 1 }))),
                        ]
                    })),
                    ..Script::default()
                },
            },
        ),
        (
            chaos_machine.id.clone(),
            both(Script {
                start_of_turn: Some(chaos_turn()),
                end_of_turn: Some(chaos_turn()),
                ..Script::default()
            }),
        ),
        (
            dropship.id.clone(),
            both(Script {
                cry: Some(hook(|ctx| {
                    let n = param(&*ctx, "brittle");
                    vec![
                        give_brittle(json_as(json!({ "scope": { "zones": ["hand"] }, "n": n }))),
                        gain_brittle(json_as(json!({ "scope": { "zones": ["field"] }, "n": 1 }))),
                    ]
                })),
                ..Script::default()
            }),
        ),
        (
            military.id.clone(),
            both(Script {
                cry: Some(hook(|_ctx| {
                    vec![
                        buff_cards(json_as(json!({
                            "scope": { "zones": ["field", "hand", "library"], "types": ["Unit"] },
                            "attack": 2,
                        }))),
                        grant_keyword_cards(json_as(json!({
                            "scope": { "zones": ["field", "hand", "library"], "types": ["Unit"] },
                            "keyword": { "kind": "Rush" },
                        }))),
                    ]
                })),
                ..Script::default()
            }),
        ),
        (
            educator.id.clone(),
            both(Script {
                cry: Some(hook(|_ctx| {
                    vec![enchant(json_as(
                        json!({ "scope": { "zones": ["hand"] }, "enchantment": { "kind": "castOnDraw" } }),
                    ))]
                })),
                ..Script::default()
            }),
        ),
        (
            translator.id.clone(),
            both(Script {
                cry: Some(hook(|_ctx| {
                    vec![translate(json_as(
                        json!({ "scope": { "side": "any", "zones": ["hand", "library"] } }),
                    ))]
                })),
                ..Script::default()
            }),
        ),
        (
            greeter.id.clone(),
            both(Script {
                enters_hand: Some(hook(|_ctx| {
                    vec![translate(json_as(json!({ "target": { "of": "self" } })))]
                })),
                ..Script::default()
            }),
        ),
        (
            opener.id.clone(),
            both(Script {
                start_of_game: Some(hook(|_ctx| {
                    vec![remember(json_as(json!({ "key": "opened", "value": true })))]
                })),
                ..Script::default()
            }),
        ),
        (
            bottle.id.clone(),
            both(Script {
                enters_hand: Some(hook(|_ctx| {
                    vec![transform_random(json_as(json!({
                        "target": { "of": "self" },
                        "query": { "defId": ["id-opener"] },
                        "radiant": true,
                        "chinese": true,
                        "costOverride": 0,
                        "arrives": true,
                    })))]
                })),
                ..Script::default()
            }),
        ),
        (
            volatile.id.clone(),
            CardScripts {
                base: Script {
                    static_flags: Some(StaticFlags {
                        tune_multiplier: Some(TuneMultiplier {
                            upgrade: Some(VOLATILITY_TUNE_MULTIPLIER),
                            degrade: Some(VOLATILITY_TUNE_MULTIPLIER),
                        }),
                        ..StaticFlags::default()
                    }),
                    ..Script::default()
                },
                radiant: Script {
                    static_flags: Some(StaticFlags {
                        tune_multiplier: Some(TuneMultiplier {
                            upgrade: Some(VOLATILITY_RADIANT_BUFF_MULTIPLIER),
                            degrade: None,
                        }),
                        ..StaticFlags::default()
                    }),
                    ..Script::default()
                },
            },
        ),
    ])
});

pub fn register_instance_fixtures() -> CardDefs {
    setup_catalog();
    let mut defs: CardDefs = registered_catalog().clone();
    for card in INSTANCE_DEFS.iter() {
        defs.insert(card.id.clone(), card.clone());
    }
    register_catalog(defs.clone());
    let mut merged: IndexMap<String, CardScripts> = registered_scripts().clone();
    merged.extend(INSTANCE_SCRIPTS.clone());
    register_scripts(merged);
    defs
}

pub fn instance_game(seed: &str, decks: Option<(Vec<String>, Vec<String>)>) -> GameState {
    register_instance_fixtures();
    create_game(&CreateGameOptions {
        seed: seed.to_string(),
        decks: decks.unwrap_or_else(|| (vanilla_deck(DECK_SIZE, 1), vanilla_deck(DECK_SIZE, 21))),
        ..CreateGameOptions::default()
    })
}

/// p1's turn-5 main phase of `instance_game`, where the effect tests start.
pub fn instance_main_phase(seed: &str) -> GameState {
    let mut state = instance_game(seed, None);
    state.turn = 5;
    state.active = PlayerId::P1;
    state.phase = Phase::Main;
    state
}

/// A DECK_SIZE deck of these fixtures and vanilla fillers for the replay games.
pub fn instance_deck(player: PlayerId) -> Vec<String> {
    let mut own: Vec<String> = [
        &*brittle_unit,
        &*body,
        &*asker,
        &*numbered_body,
        &*numbered,
        &*billy,
        &*x_bolt,
        &*echo_bolt,
        &*nerfer,
        &*constant,
        &*withering,
        &*chaos_machine,
        &*dropship,
        &*military,
        &*educator,
        &*brittle_trap,
        &*stoic,
        &*shackled,
    ]
    .iter()
    .map(|card| card.id.clone())
    .collect();
    let filler = vanilla_deck(
        DECK_SIZE - own.len() as i32,
        if player == PlayerId::P1 { 1 } else { 21 },
    );
    own.extend(filler);
    own
}
