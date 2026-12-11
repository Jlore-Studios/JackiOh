//! Test-only cards for Stinkyscape+ E8 (#3558, R3558000–R3558008), the hand, deck and fuse verbs, via the
//! engine's verbs and flags (it never imports `crates/cards`). Ids `e8-` from 35580.

use jackioh_engine::effects;
use jackioh_engine::testkit::*;

use super::harness::both;

/// ESSENCE's lend to the right while leftmost: Radiance and −1 cost.
const ESSENCE_RIGHT_COST: i32 = -1;
/// ESSENCE's lend to the left, and each lend's price step.
const ESSENCE_LEFT_COST: i32 = -1;
/// The total cost DROAT fuses Fruits up to (`untilCost`).
pub const FRUIT_COST_CAP: i32 = 5;

/// Sweet Essence: (0) Spell lending its neighbours while leftmost.
pub const ESSENCE: &str = "e8-essence";
/// Doomed Ship: (0) Spell adding the pair to the hand's two ends.
pub const SHIP: &str = "e8-ship";
/// The pair's left card: (2) 1/1 vanilla Unit.
pub const PAIR_L: &str = "e8-pair-l";
/// The pair's right card: (2) 1/1 vanilla Unit.
pub const PAIR_R: &str = "e8-pair-r";
/// Smoothie: (3) Fruit Spell, filled once with two random Fruits on arrival.
pub const SMOOTHIE: &str = "e8-smoothie";
/// Dingleberry Droat: a Unit whose Cry fuses Fruits until they cost 5+.
pub const DROAT: &str = "e8-droat";
/// Fine Fermented Grape: (1) Spell fusing a different Grape into itself at End of Turn.
pub const FERMENTED: &str = "e8-fermented";
/// (1) Fruit Spell: 1 damage to a chosen target.
pub const RED_GRAPE: &str = "e8-red-grape";
/// (2) Fruit Spell: 1 damage to a chosen target.
pub const GREEN_GRAPE: &str = "e8-green-grape";
/// (3) Fruit Spell: 1 damage to a chosen target.
pub const APPLE: &str = "e8-apple";
/// (0) Fruit Spell: 1 damage to a chosen target.
pub const ZERO_FRUIT: &str = "e8-zero-fruit";
/// A bottom starter: (1) textless Spell.
pub const BOTTOM_A: &str = "e8-bottom-a";
/// Another bottom starter.
pub const BOTTOM_B: &str = "e8-bottom-b";
/// Animosity: (2) Spell, 2 to the enemy hero, cast from the deck at 5 exiled.
pub const ANIMOSITY_FX: &str = "e8-animosity";
/// Deck-cast loop: (2) Spell, cast from the deck at 5 exiled, reshuffling a copy of itself.
pub const DECK_LOOP: &str = "e8-loop";
/// (2) 2/2 Unit; its Cry hits the enemy hero for 2, and it is cast from the deck like `ANIMOSITY_FX` (R6630000).
pub const DECK_UNIT: &str = "e8-deck-unit";
/// The owner's exile size at which Animosity casts itself.
pub const EXILE_TO_CAST: i32 = 5;
/// (1) Spell exiling a random card of its owner's graveyard.
pub const EXILER: &str = "e8-exiler";
/// (1) Spell, 1 to a chosen target: the repeated cast.
pub const BOLT: &str = "e8-bolt";
/// Shadiris: a Unit whose Cry casts BOLT twice.
pub const TWICE: &str = "e8-twice";
/// Ground Truth's stand-in: a (1) 1/1 Unit revealing the opponent's hand to its controller while it acts
/// (R4592003).
pub const GROUND_TRUTH: &str = "e8-ground-truth";

fn spell(index: u32, id: &str, name: &str, tags: Value, cost: i32) -> CardDef {
    json_as(json!({
        "id": id,
        "index": index.to_string(),
        "name": format!("{name} (e8 fixture)"),
        "set": "Core",
        "type": "Spell",
        "tags": tags,
        "rarity": "Common",
        "token": false,
        "cost": cost,
        "base": { "keywords": [], "text": id },
        "radiant": { "keywords": [], "text": id },
    }))
}

fn unit(index: u32, id: &str, name: &str, cost: i32, attack: i32, health: i32) -> CardDef {
    json_as(json!({
        "id": id,
        "index": index.to_string(),
        "name": format!("{name} (e8 fixture)"),
        "set": "Core",
        "type": "Unit",
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": cost,
        "base": { "attack": attack, "health": health, "keywords": [], "text": id },
        "radiant": { "attack": attack * 2, "health": health * 2, "keywords": [], "text": id },
    }))
}

fn flags(value: Value) -> Option<StaticFlags> {
    Some(json_as(value))
}

fn chosen_target() -> Vec<TargetDecl> {
    vec![TargetDecl::target(
        1,
        1,
        json!({ "side": "any", "of": ["unit", "hero"] }),
    )]
}

fn deal_one_to_chosen() -> Vec<Effect> {
    vec![effects::damage(json_as(json!({
        "to": { "of": "chosen" },
        "amount": 1,
    })))]
}

/// The right neighbour Radiant at −1 while this is leftmost; the left one −1 while beside it.
fn essence() -> Script {
    Script {
        hand_aura: Some(hand_aura_hook(|args| {
            let mut lends = vec![HandAura {
                to: HandSide::Left,
                radiant: false,
                cost: ESSENCE_LEFT_COST,
            }];
            if is_leftmost_in_hand(args.state, &args.self_.id) {
                lends.push(HandAura {
                    to: HandSide::Right,
                    radiant: true,
                    cost: ESSENCE_RIGHT_COST,
                });
            }
            lends
        })),
        ..Script::default()
    }
}

/// The pair to the hand's two ends, meeting at 0.
fn ship() -> Script {
    Script {
        cry: Some(hook(|_ctx| {
            vec![effects::add_meeting_pair(json_as(json!({
                "left": PAIR_L,
                "right": PAIR_R,
                "meetCost": 0,
            })))]
        })),
        ..Script::default()
    }
}

/// Two random Fruits fused in on arrival, never again.
fn smoothie() -> Script {
    Script {
        enters_hand: Some(hook(|_ctx| {
            vec![effects::fuse_random_into(json_as(json!({
                "into": { "target": { "of": "self" } },
                "query": { "tags": ["Fruit"], "type": "Spell" },
                "count": 2,
                "unfusedOnly": true,
            })))]
        })),
        ..Script::default()
    }
}

/// Fuse Fruits until they cost 5+, the fusion costing 2 in hand.
fn droat() -> Script {
    Script {
        cry: Some(hook(|_ctx| {
            vec![effects::fuse_generated(json_as(json!({
                "query": { "tags": ["Fruit"] },
                "untilCost": FRUIT_COST_CAP,
                "costOverride": 2,
                "toHand": "self",
            })))]
        })),
        ..Script::default()
    }
}

/// At its controller's End of Turn, fuse a different Grape in.
fn fermented() -> Script {
    Script {
        hand_triggers: vec![
            TriggerDef::new("e8-fermented-fuse", &[GameEventType::TurnEnded], |_ctx, _event| {
                vec![effects::fuse_random_into(json_as(json!({
                    "into": { "target": { "of": "self" } },
                    "query": { "nameContains": "grape" },
                })))]
            })
            .with_when(|ctx, event| {
                matches!(event, GameEvent::TurnEnded { player, .. } if *player == ctx.controller)
            }),
        ],
        ..Script::default()
    }
}

/// 2 to the enemy hero; cast from the deck once the owner's exile holds 5.
fn animosity() -> Script {
    Script {
        cry: Some(hook(|_ctx| {
            vec![effects::damage(json_as(json!({
                "to": { "of": "enemyHero" },
                "amount": 2,
            })))]
        })),
        cast_from_deck_when: Some(read_hook(|args| {
            args.state.players[args.self_.owner].exile.len() as i32 >= EXILE_TO_CAST
        })),
        ..Script::default()
    }
}

/// A Unit gated like Animosity: its Cry is Animosity's, so a Cry that fired shows in the enemy hero's health.
fn deck_unit() -> Script {
    Script {
        cast_from_deck_when: animosity().cast_from_deck_when,
        ..animosity()
    }
}

/// Gated like Animosity; its Cry re-arms the next cast, so only `DECK_CAST_ACTION_CAP` ends the loop.
fn deck_cast_loop() -> Script {
    Script {
        cry: Some(hook(|_ctx| {
            vec![effects::shuffle_into(json_as(json!({
                "defId": DECK_LOOP,
                "count": 1,
            })))]
        })),
        cast_from_deck_when: Some(read_hook(|args| {
            args.state.players[args.self_.owner].exile.len() as i32 >= EXILE_TO_CAST
        })),
        ..Script::default()
    }
}

fn exiler() -> Script {
    Script {
        cry: Some(hook(|_ctx| {
            vec![effects::exile_random_from(json_as(json!({
                "player": "self",
                "from": "graveyard",
                "count": 1,
            })))]
        })),
        ..Script::default()
    }
}

/// Each cast asks its own target.
fn twice() -> Script {
    Script {
        cry: Some(hook(|_ctx| {
            let (args, times) = twice_args();
            effects::cast_new_times(args, times)
        })),
        ..Script::default()
    }
}

/// R4592003: the flag on both of Ground Truth's faces.
fn ground_truth() -> Script {
    Script {
        static_flags: flags(json!({ "revealsOpponentsHand": true })),
        ..Script::default()
    }
}

fn fruit_script() -> Script {
    Script {
        targets: chosen_target(),
        cry: Some(hook(|_ctx| deal_one_to_chosen())),
        ..Script::default()
    }
}

fn twice_args() -> (effects::CastNewArgs, i32) {
    (
        effects::CastNewArgs {
            def: effects::CastNewDef::Id(BOLT.to_string()),
            radiant: None,
            how: effects::CastHow::default(),
        },
        2,
    )
}

pub fn scripts() -> IndexMap<String, CardScripts> {
    let mut all: IndexMap<String, CardScripts> = IndexMap::new();
    all.insert(ESSENCE.to_string(), both(essence()));
    all.insert(SHIP.to_string(), both(ship()));
    all.insert(SMOOTHIE.to_string(), both(smoothie()));
    all.insert(FERMENTED.to_string(), both(fermented()));
    all.insert(ANIMOSITY_FX.to_string(), both(animosity()));
    all.insert(DECK_LOOP.to_string(), both(deck_cast_loop()));
    all.insert(DECK_UNIT.to_string(), both(deck_unit()));
    all.insert(EXILER.to_string(), both(exiler()));
    all.insert(TWICE.to_string(), both(twice()));
    all.insert(GROUND_TRUTH.to_string(), both(ground_truth()));
    for id in [RED_GRAPE, GREEN_GRAPE, APPLE, ZERO_FRUIT, BOLT] {
        all.insert(id.to_string(), both(fruit_script()));
    }
    all.insert(DROAT.to_string(), both(droat()));
    for id in [PAIR_L, PAIR_R] {
        all.insert(id.to_string(), both(Script::default()));
    }
    // R3558006: the flag on both faces.
    for id in [BOTTOM_A, BOTTOM_B] {
        all.insert(
            id.to_string(),
            both(Script {
                static_flags: flags(json!({ "startsAtBottom": true })),
                ..Script::default()
            }),
        );
    }
    all
}

pub fn defs() -> Vec<CardDef> {
    vec![
        spell(35580, ESSENCE, "Sweet Essence", json!([]), 0),
        spell(35581, SHIP, "Doomed Ship", json!([]), 0),
        unit(35582, PAIR_L, "Kwzki", 2, 1, 1),
        unit(35583, PAIR_R, "Shockwave447", 2, 1, 1),
        spell(35584, SMOOTHIE, "Smoothie", json!(["Fruit"]), 3),
        unit(35585, DROAT, "Dingleberry Droat", 1, 4, 2),
        // No Fruit tag, so the Smoothie pool stays the four damage Fruits and the filled card asks two
        // targets (R3558003); its name makes it a Grape (R3558005).
        spell(35586, FERMENTED, "Fermented Grape", json!([]), 1),
        spell(35587, RED_GRAPE, "Red Grape", json!(["Fruit"]), 1),
        spell(35588, GREEN_GRAPE, "Green Grape", json!(["Fruit"]), 2),
        spell(35589, APPLE, "Apple", json!(["Fruit"]), 3),
        spell(35590, ZERO_FRUIT, "Zero Fruit", json!(["Fruit"]), 0),
        spell(35591, BOTTOM_A, "Animosity Watcher A", json!([]), 1),
        spell(35592, BOTTOM_B, "Animosity Watcher B", json!([]), 1),
        spell(35593, ANIMOSITY_FX, "Animosity", json!([]), 2),
        spell(35594, EXILER, "Exiler", json!([]), 1),
        spell(35595, BOLT, "Shadiris Visions", json!([]), 1),
        unit(35596, TWICE, "Shadiris", 1, 6, 26),
        unit(35597, GROUND_TRUTH, "Ground Truth", 1, 1, 1),
        spell(35598, DECK_LOOP, "Deck Loop", json!([]), 2),
        unit(35599, DECK_UNIT, "Deck Unit", 2, 2, 2),
    ]
}

/// `harness::setup_catalog` plus these.
pub fn register_e8_fixtures() {
    super::harness::setup_catalog();
    let mut catalog: CardDefs = registered_catalog().clone();
    for def in defs() {
        catalog.insert(def.id.clone(), def);
    }
    register_catalog(catalog);
    let mut merged: IndexMap<String, CardScripts> = registered_scripts().clone();
    merged.extend(scripts());
    register_scripts(merged);
}
