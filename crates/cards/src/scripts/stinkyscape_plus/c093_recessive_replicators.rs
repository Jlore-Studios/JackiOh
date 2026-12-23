//! SPEC §8.12 S+ #93 Recessive Replicators (R1420, R3535000, R3542002, R4423000, R2476000, R7619000, R8394000).
//! R3542002: "it" is the first friendly card that died as a Unit this stay (R4423000, superseding R3542002's
//! "whose definition is a Unit"; a token included), remembered with its face behind the first-time mark
//! (`first_time`, R7619000). A Unit set face-down by its Cloaked and destroyed before it reveals died as a
//! Field Trap and counts for nothing; an Animated Field Spell or Trap killed in a unit zone died as a Unit,
//! and is resummoned as its printed card, which a summon places in the backrow. A later death, or this
//! dying in the same pass as the Unit, remembers nothing more. It gains the Death (`gainedDeaths`, under a
//! part key once fused), read as it dies (R78), which resummons a fresh copy of that Unit (`summon`, R1: no Cry, R64's zone), Radiant when
//! that Unit died Radiant and always on the Radiant face, a token at its summoned X/X (R8817000). The
//! preview names that Unit on the field to both seats: the death was public (R2476000).
//! `script_before_7619` keeps the Evolve, and `script_v0_6_9i` its reading of the definition's type, for
//! v0.6.9l and before (R767000). Row: R3536001, R3536003.

use jackioh_engine::effects::{remember, summon};
use jackioh_engine::prelude::*;

use crate::first_time::first_time;

pub const ID: &str = "stinkyscapeplus-093";

const THAT_UNIT: &str = "thatUnit";
const GAINED: &str = "gainedDeaths";
const THAT_UNIT_LABEL: &str = "that Unit";

fn that_unit_in(stored: Option<&Value>) -> Option<DeadCopy> {
    serde_json::from_value(stored?.clone()).ok()
}

fn gained_in(stored: Option<&Value>) -> Vec<DeadCopy> {
    match stored {
        Some(Value::Array(list)) => list.iter().filter_map(|unit| that_unit_in(Some(unit))).collect(),
        _ => Vec::new(),
    }
}

/// R8394000: whether any memory entry of the Death holds a unit: the plain key, or the key a Fuse moved under
/// its ingredient's path (`gainedDeaths@0`, `gainedDeaths@0.1`), which the condition cannot read by path.
fn has_gained(memory: &IndexMap<String, Value>) -> bool {
    memory.iter().any(|(key, stored)| {
        let is_gained = key == GAINED || key.strip_prefix(GAINED).is_some_and(|rest| rest.starts_with('@'));
        is_gained && !gained_in(Some(stored)).is_empty()
    })
}

/// R2476000: the preview, on the field only.
fn preview() -> PreviewHook {
    condition_hook(|ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        if ctx.zone != ConditionZone::Field {
            return vec![];
        }
        let unit = that_unit_in(ctx.self_.memory.get(THAT_UNIT));
        vec![card_preview(
            ctx.state,
            THAT_UNIT_LABEL,
            unit.as_ref().map(|unit| (unit.def_id.as_str(), unit.radiant)),
        )]
    })
}

fn replicators(radiant: bool, keeps_face: bool) -> Script {
    Script {
        triggers: vec![TriggerDef::new(
            "replicators-mourn",
            &[GameEventType::Destroyed],
            // The condition is read in `run`, as a non-trap trigger's `when` (R2271000).
            move |ctx, event| {
                let view: &EffectContext = ctx;
                let GameEvent::Destroyed {
                    instance_id, controller, ..
                } = event
                else {
                    return Vec::new();
                };
                let Some(this) = view.live_self() else {
                    return Vec::new();
                };
                if *controller != view.controller || *instance_id == this.id || !is_unit_death(&*view.state, event) {
                    return Vec::new();
                }
                let Some(unit) = DeadCopy::of_event(event) else {
                    return Vec::new();
                };
                let unit = unit.keeping_face(keeps_face);
                first_time(
                    view,
                    vec![
                        remember(json_as(json!({ "key": THAT_UNIT, "value": unit }))),
                        remember(json_as(json!({ "key": GAINED, "value": [unit] }))),
                    ],
                )
            },
        )],
        death: Some(hook(move |ctx| {
            let view: &EffectContext = ctx;
            gained_in(recalled(view, GAINED).as_ref())
                .into_iter()
                .map(|unit| summon(unit.or_radiant(radiant).summon_args()))
                .collect()
        })),
        // R8394000: the Death once it remembers one.
        death_when: Some(read_hook(|args| has_gained(&args.self_.memory))),
        preview: Some(preview()),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: replicators(false, true),
        radiant: replicators(true, true),
    }
}

/// R767000: before #8817 an X/X token came back as its printed 0/0.
pub fn script_before_8817() -> CardScripts {
    CardScripts {
        base: replicators(false, false),
        radiant: replicators(true, false),
    }
}

/// R767000: replays through v0.6.9l, reading a death by the dead card's definition (R4423000).
pub fn script_v0_6_9i() -> CardScripts {
    before_7619::script_v0_6_9i()
}

/// R767000: replays before issue #7619, whose script ran an Evolve text.
pub fn script_before_7619() -> CardScripts {
    before_7619::script()
}

mod before_7619 {
    use jackioh_engine::effects::{remember, summon};
    use jackioh_engine::prelude::*;
    use serde::{Deserialize, Serialize};


    const THAT_UNIT: &str = "thatUnit";
    const GAINED: &str = "gainedDeaths";
    const THAT_UNIT_LABEL: &str = "that Unit";

    #[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
    #[serde(rename_all = "camelCase")]
    struct ThatUnit {
        def_id: String,
        radiant: bool,
    }

    fn that_unit_in(stored: Option<&Value>) -> Option<ThatUnit> {
        serde_json::from_value(stored?.clone()).ok()
    }

    fn gained_in(stored: Option<&Value>) -> Vec<ThatUnit> {
        match stored {
            Some(Value::Array(list)) => list.iter().filter_map(|unit| that_unit_in(Some(unit))).collect(),
            _ => Vec::new(),
        }
    }

    /// R8394000: as the file's own, for the kept script.
    fn has_gained(memory: &IndexMap<String, Value>) -> bool {
        memory.iter().any(|(key, stored)| {
            let is_gained = key == GAINED || key.strip_prefix(GAINED).is_some_and(|rest| rest.starts_with('@'));
            is_gained && !gained_in(Some(stored)).is_empty()
        })
    }

    fn preview() -> PreviewHook {
        condition_hook(|ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
            if ctx.zone != ConditionZone::Field {
                return vec![];
            }
            let unit = that_unit_in(ctx.self_.memory.get(THAT_UNIT));
            vec![card_preview(
                ctx.state,
                THAT_UNIT_LABEL,
                unit.as_ref().map(|unit| (unit.def_id.as_str(), unit.radiant)),
            )]
        })
    }

    fn replicators(radiant: bool, by_print: bool) -> Script {
        Script {
            triggers: vec![TriggerDef::new(
                "replicators-mourn",
                &[GameEventType::Destroyed],
                move |ctx, event| {
                    let view: &EffectContext = ctx;
                    let GameEvent::Destroyed {
                        instance_id,
                        def_id,
                        controller,
                        radiant,
                        ..
                    } = event
                    else {
                        return Vec::new();
                    };
                    let Some(this) = view.live_self() else {
                        return Vec::new();
                    };
                    let unit = if by_print {
                        def_of(Some(&*view.state), def_id).type_ == CardType::Unit
                    } else {
                        is_unit_death(&*view.state, event)
                    };
                    if *controller != view.controller || *instance_id == this.id || this.evolved == Some(true) || !unit
                    {
                        return Vec::new();
                    }
                    let unit = ThatUnit {
                        def_id: def_id.clone(),
                        radiant: *radiant == Some(true),
                    };
                    vec![
                        remember(json_as(json!({ "key": THAT_UNIT, "value": unit }))),
                        evolve(json_as(json!({ "target": { "of": "self" } }))),
                    ]
                },
            )],
            evolve: Some(hook(|ctx| {
                let view: &EffectContext = ctx;
                let Some(unit) = that_unit_in(recalled(view, THAT_UNIT).as_ref()) else {
                    return Vec::new();
                };
                let mut gained = gained_in(recalled(view, GAINED).as_ref());
                gained.push(unit);
                vec![remember(json_as(json!({ "key": GAINED, "value": gained })))]
            })),
            death: Some(hook(move |ctx| {
                let view: &EffectContext = ctx;
                gained_in(recalled(view, GAINED).as_ref())
                    .iter()
                    .map(|unit| {
                        summon(json_as(json!({ "defId": unit.def_id, "radiant": radiant || unit.radiant })))
                    })
                    .collect()
            })),
            death_when: Some(read_hook(|args| has_gained(&args.self_.memory))),
            preview: Some(preview()),
            ..Script::default()
        }
    }

    pub fn script() -> CardScripts {
        CardScripts {
            base: replicators(false, false),
            radiant: replicators(true, false),
        }
    }

    pub fn script_v0_6_9i() -> CardScripts {
        CardScripts {
            base: replicators(false, true),
            radiant: replicators(true, true),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, THAT_UNIT_LABEL};
    use crate::testing::*;

    const MAGIC_JAMMED: &str = "core-036"; // Magic Jammed: destroy target backrow card
    const FIELD_SPELL: &str = "stand-in (1) Field Spell";
    const OTHER: &str = "stand-in (2) 5/5 R10/10";

    fn board(seed: &str, radiant: bool, field: Value, hand: Value) -> Scenario {
        let mut units = vec![json!(card_spec(ID, radiant))];
        units.extend(field.as_array().cloned().unwrap_or_default());
        let mut hand = hand.as_array().cloned().unwrap_or_default();
        hand.extend([json!(HIT_JOB), json!(HIT_JOB), json!(HIT_JOB)]);
        scenario(json!({
            "seed": seed,
            "p1": { "mana": 10, "hand": hand, "field": units, "library": crate::filler(6) },
            "p2": { "hand": crate::filler(1), "field": [VANILLA], "library": crate::filler(4) },
        }))
    }

    fn kill(s: &mut Scenario, player: PlayerId, lane: i32) {
        let target = pick::unit_at(s, player, lane);
        s.play(HIT_JOB, json!({ "targets": target }));
    }

    fn units_of(s: &Scenario, def: &str) -> Vec<CardInstance> {
        (1..=5).filter_map(|lane| s.unit(P1, lane)).filter(|unit| unit.def_id == def).collect()
    }

    fn summoned(s: &Scenario) -> usize {
        s.events().iter().filter(|event| matches!(event, GameEvent::Summoned { .. })).count()
    }

    mod base {
        use super::*;

        fn shows_death(s: &Scenario) -> Option<bool> {
            view_for(s.state(), P2).opponent.units[0].as_ref().expect("the Replicators in lane 1").has_death
        }

        #[test]
        fn r8394000_its_view_marks_a_death_only_once_a_friendly_death_gave_it() {
            let mut s = board("s093-icon", false, json!([VANILLA]), json!([]));
            assert_eq!(shows_death(&s), None, "no Death before a friendly Unit dies");
            kill(&mut s, P1, 2);
            assert_eq!(shows_death(&s), Some(true), "it gained the Death");
        }

        /// p1's Replicators fused as the kept card with a Vanilla phantom ingredient, at `index` among them.
        fn fuse_replicators(s: &mut Scenario, index: usize) -> CardInstance {
            let kept = s.card(s.unit_at(P1, 1).id.as_str()).clone();
            let seed = s.state().seed.clone();
            let cursor = s.state().rng_cursor;
            let mut events: Vec<GameEvent> = Vec::new();
            let mut rng = Rng::new(&seed, cursor);
            let state = s.state_mut();
            let phantom = new_instance(state, VANILLA, P1, Zone::Gone { player: P1 });
            let mut ingredients = vec![phantom];
            ingredients.insert(index, kept.clone());
            let mut sink = EngineSink::new(state, &mut events, &mut rng);
            let fused = subsystems::fuse(
                &mut sink,
                subsystems::FuseArgs { ingredients, target: Some(kept), ..subsystems::FuseArgs::default() },
            );
            fused.expect("the fusion")
        }

        #[test]
        fn r8394000_a_fused_one_that_gained_a_death_still_shows_it() {
            for index in [0, 1] {
                let mut s = board("s093-fused-icon", false, json!([VANILLA]), json!([]));
                kill(&mut s, P1, 2);
                let fused = fuse_replicators(&mut s, index);
                let key = format!("gainedDeaths@{index}");
                let memory = &s.card(fused.id.as_str()).memory;
                assert!(memory.contains_key(&key), "the Fuse moved the memory under {key}");
                assert!(!memory.contains_key("gainedDeaths"), "no plain key is left");
                assert_eq!(shows_death(&s), Some(true), "ingredient {index} gained the Death");
            }
        }

        #[test]
        fn r8394000_a_fused_one_that_gained_nothing_shows_no_death() {
            let mut s = board("s093-fused-none", false, json!([VANILLA]), json!([]));
            fuse_replicators(&mut s, 0);
            assert_eq!(shows_death(&s), None, "no friendly Unit died, so no Death");
        }

        #[test]
        fn r3542002_a_friendly_death_is_remembered_and_its_death_resummons_that_unit() {
            let mut s = board("s093-base", false, json!([VANILLA]), json!([]));
            let replicators = s.unit_at(P1, 1);
            let dead = s.unit_at(P1, 2);
            kill(&mut s, P1, 2);
            assert!(first_time_spent(&s, &replicators));
            assert!(units_of(&s, VANILLA).is_empty(), "the Unit stays dead until the Replicators dies");

            kill(&mut s, P1, 1);
            s.expect_in_zone(&replicators, "graveyard");
            let copies = units_of(&s, VANILLA);
            assert_eq!(copies.len(), 1, "one Death gained: one fresh copy");
            assert_ne!(copies[0].id, dead.id, "a copy, not the dead instance itself");
            assert!(!copies[0].radiant);
            assert!(!first_time_spent(&s, &copies[0].id));
            assert_eq!(s.unit_at(P1, 1).id, copies[0].id, "R64: the leftmost open zone");
            assert_eq!(summoned(&s), 1);
        }

        #[test]
        fn r3542002_a_radiant_unit_returns_radiant_on_the_base_face() {
            let mut s = board("s093-radiant-unit", false, json!([card_spec(VANILLA, true)]), json!([]));
            kill(&mut s, P1, 2);
            kill(&mut s, P1, 1);
            let copies = units_of(&s, VANILLA);
            assert_eq!(copies.len(), 1);
            assert!(copies[0].radiant, "that Unit died Radiant");
        }

        #[test]
        fn r3542002_only_the_first_death_is_remembered() {
            let mut s = board("s093-first", false, json!([VANILLA, OTHER]), json!([]));
            let replicators = s.unit_at(P1, 1).id;
            kill(&mut s, P1, 2);
            kill(&mut s, P1, 3);
            let first = def_of(Some(s.state()), VANILLA).name.clone();
            assert_eq!(
                preview_seen(&s, P1, &replicators),
                vec![(THAT_UNIT_LABEL.to_string(), 1, Some(first))],
                "still the first Unit"
            );
            kill(&mut s, P1, 1);
            assert_eq!(units_of(&s, VANILLA).len(), 1);
            assert!(units_of(&s, OTHER).is_empty(), "the second death counted for nothing and was forgotten");
        }

        #[test]
        fn r3542002_an_enemy_death_counts_for_nothing() {
            let mut s = board("s093-enemy", false, json!([]), json!([]));
            let replicators = s.unit_at(P1, 1);
            kill(&mut s, P2, 1);
            assert!(!first_time_spent(&s, &replicators));
        }

        #[test]
        fn r3542002_one_that_dies_in_the_same_pass_remembers_nothing() {
            let mut s = board("s093-same-pass", false, json!([VANILLA]), json!([NETHER]));
            let replicators = s.unit_at(P1, 1);
            s.play(NETHER, json!({}));
            s.expect_in_zone(&replicators, "graveyard");
            assert!(!first_time_spent(&s, &replicators));
            assert_eq!(summoned(&s), 0);
        }
    }

    #[test]
    fn r3542002_a_friendly_card_that_is_no_unit_by_its_definition_counts_for_nothing() {
        let mut s = scenario(json!({
            "seed": "s093-field-spell",
            "p1": {
                "mana": 10,
                "hand": [MAGIC_JAMMED],
                "field": [ID],
                "backrow": [{ "def": FIELD_SPELL, "lane": 3 }],
                "library": crate::filler(6),
            },
            "p2": { "hand": crate::filler(1), "library": crate::filler(4) },
        }));
        let replicators = s.unit_at(P1, 1);
        let spell = s.backrow(P1, 3).expect("the Field Spell");
        s.play(MAGIC_JAMMED, json!({ "targets": pick::instance(&spell) }));
        assert!(
            s.events().iter().any(|event| matches!(event, GameEvent::Destroyed { def_id, .. } if def_id == FIELD_SPELL)),
            "it died"
        );
        assert!(!first_time_spent(&s, &replicators));
    }

    mod radiant {
        use super::*;

        #[test]
        fn r3542002_the_copy_is_radiant() {
            let mut s = board("s093-radiant", true, json!([VANILLA]), json!([]));
            kill(&mut s, P1, 2);
            kill(&mut s, P1, 1);
            let copies = units_of(&s, VANILLA);
            assert_eq!(copies.len(), 1);
            assert!(copies[0].radiant, "Make it Radiant");
            s.expect_stats(&copies[0], json!({ "attack": 12, "health": 12 }));
        }
    }

    /// R2476000: a Radiant one as Radiant; the dash before a death.
    #[test]
    fn r2476000_it_names_that_unit_on_the_field_to_both_seats() {
        let mut s = board("s093-preview", false, json!([card_spec(VANILLA, true)]), json!([]));
        let replicators = s.unit_at(P1, 1).id;
        let dash = vec![(THAT_UNIT_LABEL.to_string(), 0, Some("—".to_string()))];
        assert_eq!(preview_seen(&s, P1, &replicators), dash);
        let name = def_of(Some(s.state()), VANILLA).name.clone();
        kill(&mut s, P1, 2);
        let named = vec![(THAT_UNIT_LABEL.to_string(), 1, Some(format!("Radiant {name}")))];
        assert_eq!(preview_seen(&s, P1, &replicators), named);
        assert_eq!(preview_seen(&s, P2, &replicators), named);
    }

    mod r4423000_what_it_died_as {
        use super::*;

        const FILLER: &str = "core-005";

        /// p1's Cloaked Toe Cracker, set and destroyed by Magic Jammed before it reveals.
        fn jammed() -> (Scenario, String, String) {
            let mut s = scenario(json!({
                "seed": "s093-cloaked",
                "p1": {
                    "mana": 10,
                    "hand": [crate::CLOAKED_UNIT, MAGIC_JAMMED, FILLER],
                    "field": [ID],
                    "library": crate::filler(6),
                },
                "p2": { "hand": crate::filler(1), "library": crate::filler(4) },
            }));
            let replicators = s.unit_at(P1, 1).id;
            let set = crate::set_cloaked(&mut s, P1, crate::CLOAKED_UNIT, 2);
            s.play(MAGIC_JAMMED, json!({ "targets": pick::id(&set) }));
            (s, replicators, set)
        }

        #[test]
        fn r4423000_a_set_cloaked_unit_destroyed_before_it_reveals_is_no_unit_death_for_it() {
            let (s, replicators, set) = jammed();
            assert_eq!(crate::died_as_of(&s, &set), Some(CardType::FieldTrap));
            assert!(!first_time_spent(&s, replicators.as_str()));
        }

        /// p2's Hit Job kills p1's animated Catnip in its unit zone: the Death resummons the Field Trap.
        #[test]
        fn r4423000_an_animated_field_trap_killed_in_a_unit_zone_is_a_unit_death_for_it() {
            let mut s = scenario(json!({
                "seed": "s093-animated",
                "active": "p2",
                "p1": {
                    "hand": [FILLER],
                    "field": [ID],
                    "backrow": [{ "def": crate::ANIMATED_TRAP, "faceUp": false, "lane": 2 }],
                    "library": crate::filler(6),
                },
                "p2": { "mana": 10, "hand": [FILLER, HIT_JOB, HIT_JOB, FILLER], "library": crate::filler(4) },
            }));
            let replicators = s.unit_at(P1, 1).id;
            s.play(FILLER, json!({}));
            let catnip = s.card(crate::ANIMATED_TRAP).id.clone();
            assert_eq!(s.unit_at(P1, 2).id, catnip, "Catnip animated");
            s.play(HIT_JOB, json!({ "targets": pick::id(&catnip) }));

            assert_eq!(crate::died_as_of(&s, &catnip), Some(CardType::Unit));
            assert!(first_time_spent(&s, replicators.as_str()));
            assert_eq!(s.card(replicators.as_str()).memory["thatUnit"]["defId"], crate::ANIMATED_TRAP);

            s.play(HIT_JOB, json!({ "targets": pick::id(&replicators) }));
            s.expect_in_zone(&replicators, "graveyard");
            let back = (1..=5).filter_map(|lane| s.backrow(P1, lane)).find(|card| card.def_id == crate::ANIMATED_TRAP);
            assert!(back.is_some_and(|card| card.id != catnip), "a fresh Catnip in p1's backrow");
        }

        /// R767000: v0.6.9l and before evolved it on the set card's death, by the definition's type.
        #[test]
        fn r767000_the_script_kept_for_v0_6_9i_counts_a_set_cloaked_unit_s_death() {
            crate::under_kept(ID, super::super::script_v0_6_9i(), || {
                let (s, replicators, _) = jammed();
                assert_eq!(s.card(replicators.as_str()).evolved, Some(true));
            });
        }
    }

    fn token_mourned(radiant: bool) -> Vec<(i32, i32)> {
        let mut s = board("s093-xx-token", radiant, json!([xx_token(BREAD, 6)]), json!([]));
        kill(&mut s, P1, 2);
        kill(&mut s, P1, 1);
        standing(&s, P1, BREAD)
    }

    #[test]
    fn r8817000_a_dead_x_x_token_s_copy_keeps_its_x_x() {
        for radiant in [false, true] {
            assert_eq!(token_mourned(radiant), vec![(6, 6)], "radiant {radiant}");
        }
    }

    #[test]
    fn r8817000_the_kept_scripts_still_make_the_printed_0_0() {
        for kept in [super::script_before_7619(), super::script_before_8817()] {
            crate::under_kept(ID, kept, || assert!(token_mourned(false).is_empty()));
        }
    }

    #[test]
    fn r8817000_what_it_remembers_of_an_ordinary_unit_is_shaped_as_before() {
        let mut s = board("s093-shape", false, json!([VANILLA]), json!([]));
        kill(&mut s, P1, 2);
        let unit = json!({ "defId": VANILLA, "radiant": false });
        assert_eq!(s.card(ID).memory.get("thatUnit"), Some(&unit));
        assert_eq!(s.card(ID).memory.get("gainedDeaths"), Some(&json!([unit])));
    }
}
