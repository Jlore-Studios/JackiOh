//! SPEC §8.16 VG #193 Call to Chaos (Glorious Edition) (R5865100, R7758000, R7782000, R7782008, R7782009;
//! R8513000, R28, R87, R423, R436, R452, R453, R1748003).
//! Subsystem call_to_chaos (Core #95) with `CHAOS_GLORIOUS_EFFECTS`: one of ten (Radiant: three different, list
//! order, R423), announced (R436), its recursion under R28's cap. Each entry is a part built as it is reached
//! (`lazy_part`, R87): the counts it fills read the board then.

use jackioh_engine::effects::{
    AddRandomFromCatalogArgs, CHAOS_CRIT_WATCH_HOOK, WatchCritsArgs, add_random_from_catalog, cast_random,
    watch_crits,
};
use jackioh_engine::prelude::*;
use jackioh_engine::query::zone_count;
use jackioh_engine::zones::{OffFieldZone, card_at, slots_of};
use jackioh_engine::{EffectPart, lazy_part};

use crate::query::{BACKROW_TYPES, disciples, heroic_cards};

pub const ID: &str = "vainglorious-193";

const BREAKING_POINT: &str = "vainglorious-024";
const KRUL: &str = "vainglorious-017";
const TYLANNT: &str = "stinkyscape-006";
/// "They cost (0)".
const FREE: i32 = 0;
const DISCIPLES: i32 = 2;
/// Entry 7's "costs (5) or more".
const BIG_COST: i32 = 5;
/// Entry 9's Crit.
const CHAOS_CRIT: i32 = 10;
const CRIT_STEP: &str = "critChaos";
/// R169: entry 9's badge.
const CRIT_LABEL: &str = "For the rest of the game, your cards have Crit +10, and when you crit, cast a random Call to Chaos";

fn part(kind: &'static str, build: fn(&mut EffectContext<'_>) -> Vec<Effect>) -> Effect {
    lazy_part(kind, move |ctx, _memo| EffectPart { effects: build(ctx), memo: None })
}

fn free_heroic(radiant: bool, mighty: bool) -> Effect {
    add_random_from_catalog(AddRandomFromCatalogArgs {
        query: Some(heroic_cards()),
        radiant: radiant.then_some(true),
        cost_override: Some(FREE),
        embiggen_cost_override: mighty.then_some(FREE),
        mighty: mighty.then_some(true),
        ..AddRandomFromCatalogArgs::default()
    })
}

/// 1. R7782008: a Heroic card marked Mighty, both its prices (0).
fn build_mighty() -> Effect {
    free_heroic(false, true)
}

/// R767000, R8513000.
fn build_mighty_before_8513() -> Effect {
    add_random_from_catalog(AddRandomFromCatalogArgs {
        query: Some(heroic_cards()),
        cost_override: Some(FREE),
        embiggen_cost_override: Some(FREE),
        mighty_unforced: Some(true),
        ..AddRandomFromCatalogArgs::default()
    })
}

/// 2. A Radiant Heroic card at (0).
fn build_radiant() -> Effect {
    free_heroic(true, false)
}

/// 3. Two Disciples at (0).
fn build_disciples() -> Effect {
    add_random_from_catalog(AddRandomFromCatalogArgs {
        query: Some(disciples()),
        count: Some(DISCIPLES),
        cost_override: Some(FREE),
        ..AddRandomFromCatalogArgs::default()
    })
}

/// 4. A backrow Item summoned for each open backrow zone (VG2's "summon a random Item").
fn build_items() -> Effect {
    part("callToChaosGlorious:items", |ctx| {
        let open = slots_of(ctx.controller, Row::Backrow).into_iter().filter(|slot| card_at(ctx.state, slot).is_none()).count();
        (0..open)
            .map(|_| {
                summon_random(json_as(json!({ "query": { "tags": ["Item"], "type": BACKROW_TYPES } })))
            })
            .collect()
    })
}

/// 5. Breaking Point and Krul, one of the two drawn Radiant.
fn build_pair() -> Effect {
    part("callToChaosGlorious:pair", |ctx| {
        let radiant_krul = ctx.rng.pick(&[false, true]).copied().unwrap_or(false);
        vec![
            summon(json_as(json!({ "defId": BREAKING_POINT, "radiant": !radiant_krul }))),
            summon(json_as(json!({ "defId": KRUL, "radiant": radiant_krul }))),
        ]
    })
}

/// 6. Radiant Consumable-Items at (0) until the hand is full.
fn build_consumables() -> Effect {
    part("callToChaosGlorious:consumables", |ctx| {
        let room = jackioh_engine::query::hand_cap_of(ctx.state, ctx.controller)
            - zone_count(ctx.state, ctx.controller, OffFieldZone::Hand);
        if room <= 0 {
            return vec![];
        }
        vec![add_random_from_catalog(json_as(json!({
            "query": { "tags": ["Consumable-Item"] },
            "count": room,
            "radiant": true,
            "costOverride": FREE,
        })))]
    })
}

/// 7. A Cast of a random Vainglorious card printed at (5) or more (R452, R453).
fn build_cast() -> Effect {
    cast_random(json_as(json!({
        "query": { "set": "Vainglorious", "costRange": { "min": BIG_COST } },
        "count": 1,
    })))
}

/// 8. A random Quest summoned, and Tylannt to hand.
fn build_quest() -> Effect {
    part("callToChaosGlorious:quest", |_ctx| {
        vec![
            summon_random(json_as(json!({ "query": { "tags": ["Quest"], "type": "Field Spell" } }))),
            add_to_hand(json_as(json!({ "defId": TYLANNT }))),
        ]
    })
}

/// 9. R7782009: Crit +10 on its caster's cards for good, and a crit watcher casting a random Call to Chaos.
fn build_other_chaos() -> Effect {
    part("callToChaosGlorious:otherChaos", |_ctx| {
        vec![
            add_player_modifier(json_as(json!({
                "mod": {
                    "expiry": { "until": "never" },
                    "kind": "cardsHaveKeyword",
                    "keyword": { "kind": "Crit", "n": CHAOS_CRIT },
                    "fromSpell": true,
                },
            }))),
            watch_crits(WatchCritsArgs {
                step: CRIT_STEP.to_string(),
                label: CRIT_LABEL.to_string(),
                hook: Some(CHAOS_CRIT_WATCH_HOOK.to_string()),
                data: None,
            }),
        ]
    })
}

/// The ten entries in the order the card prints them; each `label` is the clause `chaosRolled` names (R436).
pub const CHAOS_GLORIOUS_EFFECTS: &[subsystems::ChaosEffectDef] = &EFFECTS;

/// R767000, R8513000.
const EFFECTS_BEFORE_8513: [subsystems::ChaosEffectDef; 10] = {
    let mut effects = EFFECTS;
    effects[0].build = build_mighty_before_8513;
    effects
};

const EFFECTS: [subsystems::ChaosEffectDef; 10] = [
    subsystems::ChaosEffectDef {
        name: "mightyHeroic",
        group: subsystems::ChaosGroup::Unique,
        label: "Add a Heroic card to your hand. It is Mighty and costs (0)",
        build: build_mighty,
    },
    subsystems::ChaosEffectDef {
        name: "radiantHeroic",
        group: subsystems::ChaosGroup::Unique,
        label: "Add a Heroic card to your hand. It is Radiant and costs (0)",
        build: build_radiant,
    },
    subsystems::ChaosEffectDef {
        name: "disciples",
        group: subsystems::ChaosGroup::Unique,
        label: "Add 2 Disciples to your hand. They cost (0)",
        build: build_disciples,
    },
    subsystems::ChaosEffectDef {
        name: "items",
        group: subsystems::ChaosGroup::Unique,
        label: "Fill your backrow with Items",
        build: build_items,
    },
    subsystems::ChaosEffectDef {
        name: "pair",
        group: subsystems::ChaosGroup::Unique,
        label: "Summon a Breaking Point and a Krul, one of them Radiant",
        build: build_pair,
    },
    subsystems::ChaosEffectDef {
        name: "consumables",
        group: subsystems::ChaosGroup::Unique,
        label: "Fill your hand with Radiant Consumable-Items. They cost (0)",
        build: build_consumables,
    },
    subsystems::ChaosEffectDef {
        name: "cast",
        group: subsystems::ChaosGroup::Unique,
        label: "Cast a Vainglorious card that costs (5) or more",
        build: build_cast,
    },
    subsystems::ChaosEffectDef {
        name: "quest",
        group: subsystems::ChaosGroup::Unique,
        label: "Embark on a quest, and add a Tylannt to your hand",
        build: build_quest,
    },
    subsystems::ChaosEffectDef {
        name: "otherChaos",
        group: subsystems::ChaosGroup::More,
        label: "For the rest of the game, your cards have Crit +10, and when you crit, cast a random Call to Chaos",
        build: build_other_chaos,
    },
    subsystems::ChaosEffectDef {
        name: "recast",
        group: subsystems::ChaosGroup::Other,
        label: "Cast a random Call to Chaos",
        build: subsystems::cast_random_call_to_chaos,
    },
];

fn face(radiant: bool, table: &'static [subsystems::ChaosEffectDef]) -> Script {
    Script {
        cry: Some(hook(move |_ctx| {
            vec![subsystems::call_to_chaos(subsystems::CallToChaosArgs {
                radiant: Some(radiant),
                table: Some(table),
            })]
        })),
        chaos_table: Some(table),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false, CHAOS_GLORIOUS_EFFECTS),
        radiant: face(true, CHAOS_GLORIOUS_EFFECTS),
    }
}

/// R767000, R8513000.
pub fn script_before_8513() -> CardScripts {
    CardScripts {
        base: face(false, &EFFECTS_BEFORE_8513),
        radiant: face(true, &EFFECTS_BEFORE_8513),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const SEED: &str = "chaos-glorious";
    const CRITTER: &str = "stand-in (1) 1/9 Crit 100";

    fn rolled_names(seed: &str, cursor: u32, radiant: bool) -> Vec<&'static str> {
        let mut rng = Rng::new(seed, cursor);
        subsystems::roll_chaos_effects(&mut rng, radiant, Some(CHAOS_GLORIOUS_EFFECTS))
            .iter()
            .map(|effect| effect.name)
            .collect()
    }

    fn chaos(entry: &str, field: Vec<Value>) -> Scenario {
        let cursor = cursor_where(SEED, |cursor| rolled_names(SEED, cursor, false).first() == Some(&entry));
        let mut s = scenario(json!({
            "seed": SEED,
            "p1": { "hand": [{ "def": ID }, VANILLA], "field": field, "library": filler(6), "mana": 10 },
            "p2": { "library": filler(6) },
        }));
        s.state_mut().rng_cursor = cursor;
        s.play(ID, json!({}));
        s
    }

    fn cost_of(s: &Scenario, card: &CardInstance) -> i32 {
        jackioh_engine::mana::effective_cost(s.state(), card, Default::default())
    }

    fn added(s: &Scenario) -> Vec<CardInstance> {
        s.hand(P1).into_iter().filter(|card| card.def_id != VANILLA).collect()
    }

    #[test]
    fn r7782009_radiant_rolls_three_different_entries() {
        let names = rolled_names(SEED, 0, true);
        assert_eq!(names.len(), 3);
        let mut unique = names.clone();
        unique.dedup();
        assert_eq!(unique.len(), 3);
    }

    #[test]
    fn r7782008_entry_1_adds_a_mighty_heroic_card_at_0() {
        let s = chaos("mightyHeroic", vec![]);
        let cards = added(&s);
        assert_eq!(cards.len(), 1);
        let heroic = &cards[0];
        assert!(card_def(&heroic.def_id).tags.contains(&Tag::Heroic));
        assert!(jackioh_engine::is_mighty(s.state(), heroic), "Mighty in hand");
        assert!(heroic_mighty(s.state(), P1, &heroic.def_id));
        assert!(mighty_open(s.state(), heroic), "its terms held met");
        assert_eq!(cost_of(&s, heroic), 0);
        assert_eq!(heroic.embiggen_cost_override, Some(0));
    }

    #[test]
    fn r8513000_entry_1_marks_a_forced_mighty_card() {
        let s = chaos("mightyHeroic", vec![]);
        let heroic = added(&s).remove(0);
        let memory = heroic.heroic.clone().expect("marked");
        assert_eq!((memory.mighty, memory.forced), (Some(true), Some(true)));
        let premium = jackioh_engine::heroic::mighty_terms(s.state(), &heroic)
            .is_some_and(|terms| terms.tribute.is_some() || terms.discard_hand == Some(true));
        assert_eq!(mighty_forced(s.state(), &heroic), !premium, "{}", heroic.def_id);
        if !premium {
            assert_eq!(embiggens_in(s.state(), P1, &heroic.id), vec![true], "{}: only the Mighty play", heroic.def_id);
        }
        use super::super::{c038_miho, c069_yates, c096_1_the_last_hero, c106_lyra, c177_malene};
        let kept = vec![
            (ID, script_before_8513()),
            (c038_miho::ID, crate::history::miho_before_8513()),
            (c069_yates::ID, c069_yates::script_before_8513()),
            (c096_1_the_last_hero::ID, c096_1_the_last_hero::script_before_8513()),
            (c106_lyra::ID, c106_lyra::script_before_8513()),
            (c177_malene::ID, c177_malene::script_before_8513()),
        ];
        crate::under_kept_all(kept, || {
            let s = chaos("mightyHeroic", vec![]);
            let heroic = added(&s).remove(0);
            let memory = heroic.heroic.clone().expect("marked");
            assert_eq!((memory.mighty, memory.forced), (Some(true), None));
            assert!(!mighty_forced(s.state(), &heroic));
            assert!(embiggens_in(s.state(), P1, &heroic.id).contains(&false), "{}: a normal play", heroic.def_id);
        });
    }

    #[test]
    fn r7782000_entry_2_adds_a_radiant_heroic_card_at_0() {
        let s = chaos("radiantHeroic", vec![]);
        let cards = added(&s);
        assert_eq!(cards.len(), 1);
        assert!(card_def(&cards[0].def_id).tags.contains(&Tag::Heroic) && cards[0].radiant);
        assert_eq!(cost_of(&s, &cards[0]), 0);
    }

    #[test]
    fn r7782000_entry_3_adds_two_disciples_at_0() {
        let s = chaos("disciples", vec![]);
        let cards = added(&s);
        assert_eq!(cards.len(), 2);
        for card in &cards {
            assert!(card_def(&card.def_id).tags.contains(&Tag::Disciple), "{}", card.def_id);
            assert_eq!(cost_of(&s, card), 0);
        }
    }

    #[test]
    fn r7782009_entry_4_fills_the_backrow_with_items() {
        let s = chaos("items", vec![]);
        for card in s.state().players[P1].backrow.iter() {
            let card = card.as_ref().expect("every backrow zone filled");
            assert!(card_def(&card.def_id).tags.contains(&Tag::Item), "{}", card.def_id);
        }
    }

    #[test]
    fn r7782009_entry_5_summons_breaking_point_and_krul_one_radiant() {
        let s = chaos("pair", vec![]);
        let point = s.state().players[P1].backrow.iter().flatten().find(|c| c.def_id == BREAKING_POINT).cloned();
        let krul = s.state().players[P1].units.iter().flatten().filter_map(|pile| pile.last()).find(|c| c.def_id == KRUL).cloned();
        let (point, krul) = (point.expect("Breaking Point"), krul.expect("Krul"));
        assert!(point.radiant != krul.radiant, "one of them Radiant");
    }

    #[test]
    fn r7782009_entry_6_fills_the_hand_with_free_radiant_consumables() {
        let s = chaos("consumables", vec![]);
        assert_eq!(s.hand(P1).len() as i32, jackioh_engine::query::hand_cap_of(s.state(), P1));
        for card in nonempty(added(&s), "a Consumable-Item") {
            assert!(card_def(&card.def_id).tags.contains(&Tag::ConsumableItem) && card.radiant);
            assert_eq!(cost_of(&s, &card), 0);
        }
    }

    #[test]
    fn r7782009_entry_8_embarks_on_a_quest_and_adds_tylannt() {
        let s = chaos("quest", vec![]);
        assert!(added(&s).iter().any(|card| card.def_id == TYLANNT));
        let quest = s.state().players[P1].backrow.iter().flatten().find(|c| card_def(&c.def_id).tags.contains(&Tag::Quest));
        assert!(quest.is_some(), "a Quest stands in the backrow");
    }

    /// R436: each announced roll, its card's def and its labels, in order.
    fn rolls(s: &Scenario) -> Vec<(String, Vec<String>)> {
        s.events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::ChaosRolled { def_id, effects, .. } => Some((def_id.clone(), effects.clone())),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn r7782009_entry_7_casts_a_vainglorious_card_of_5_or_more() {
        let s = chaos("cast", vec![]);
        let casts: Vec<CardDef> = s
            .events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::CardResolved { def_id, cost_paid: 0, .. } => Some(card_def(def_id)),
                _ => None,
            })
            .collect();
        assert!(
            nonempty(casts, "a cast resolved")
                .iter()
                .any(|def| def.set == SetName::Vainglorious && jackioh_engine::query_cost(def) >= BIG_COST),
            "a Vainglorious card printed at (5) or more"
        );
    }

    #[test]
    fn r7782009_entry_10_casts_a_random_call_to_chaos() {
        let s = chaos("recast", vec![]);
        let rolls = rolls(&s);
        assert_eq!(rolls.first().map(|(def_id, _)| def_id.as_str()), Some(ID), "its own roll first");
        let (cast, _) = must(rolls.get(1), "a second roll, by the cast Call to Chaos");
        assert!(card_def(cast).tags.contains(&Tag::CallToChaos), "{cast}");
    }

    #[test]
    fn r423_the_radiant_face_resolves_three_different_entries_in_list_order() {
        let calm = |names: &[&str]| !names.iter().any(|name| ["cast", "recast", "otherChaos"].contains(name));
        let cursor = cursor_where(SEED, |cursor| {
            let names = rolled_names(SEED, cursor, true);
            names.contains(&"disciples") && calm(&names)
        });
        let names = rolled_names(SEED, cursor, true);
        let mut s = scenario(json!({
            "seed": SEED,
            "p1": { "hand": [{ "def": ID, "radiant": true }, VANILLA], "library": filler(6), "mana": 10 },
            "p2": { "library": filler(6) },
        }));
        s.state_mut().rng_cursor = cursor;
        s.play(ID, json!({}));
        let labels: Vec<String> = names
            .iter()
            .filter_map(|name| CHAOS_GLORIOUS_EFFECTS.iter().find(|entry| entry.name == *name))
            .map(|entry| entry.label.to_string())
            .collect();
        assert_eq!(labels.len(), 3);
        assert_eq!(rolls(&s).first(), Some(&(ID.to_string(), labels)), "the Radiant face's three, announced");
        let disciples = s
            .hand(P1)
            .iter()
            .filter(|card| find_def(Some(s.state()), &card.def_id).is_some_and(|def| def.tags.contains(&Tag::Disciple)))
            .count();
        assert!(disciples >= 2, "entry 3 resolved: {disciples} Disciples");
    }

    fn crit_watches(s: &Scenario) -> usize {
        s.state().players[P1].mods.iter().filter(|m| matches!(m.kind, ModifierKind::CritWatch { .. })).count()
    }

    #[test]
    fn r7782009_entry_9_a_crit_casts_a_random_call_to_chaos() {
        let mut s = chaos("otherChaos", vec![json!(CRITTER)]);
        assert_eq!(crit_watches(&s), 1);
        assert!(s.state().players[P1].mods.iter().any(|m| matches!(
            &m.kind,
            ModifierKind::CardsHaveKeyword { keyword: Keyword::Crit { n }, .. } if *n == CHAOS_CRIT
        )));
        let critter = s.unit_at(P1, 1);
        let before = s.count("chaosRolled");
        s.attack(&critter.id, "hero");
        assert!(s.count("chaosRolled") > before, "its crit cast a Call to Chaos");
    }

    #[test]
    fn r7782009_a_crit_watch_answers_no_more_than_its_turns_cap() {
        let mut s = chaos("otherChaos", vec![json!(CRITTER)]);
        let turn = s.state().turn;
        for modifier in s.state_mut().players[P1].mods.iter_mut() {
            if let ModifierKind::CritWatch { turn: on, answered, .. } = &mut modifier.kind {
                *on = Some(turn);
                *answered = Some(jackioh_engine::config::CRIT_WATCH_ANSWERS_PER_TURN);
            }
        }
        let critter = s.unit_at(P1, 1);
        let before = s.count("chaosRolled");
        s.attack(&critter.id, "hero");
        assert_eq!(s.count("chaosRolled"), before, "spent for the turn");
    }
}
