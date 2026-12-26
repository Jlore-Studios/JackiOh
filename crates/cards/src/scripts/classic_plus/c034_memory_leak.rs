//! C+ #34 Memory Leak (SPEC §8.7 row 34; R60, R129, R175, R688, R783005, R2476000, R8341005, R9386000).
//! It prints no Crater since #4285; before, from #2521 through v0.6.7k, Crater (§6.1) Locked the backrow
//! zone it entered (R1850006), catalog data a replay folds under (R767000). The mode is declared with
//! the play (R81) and remembered on the instance (`memory.mode`). Since #8341
//! the first mode is an Activate once a turn (R384) Locking an enemy zone not Locked yet that its controller
//! picks (R8341005); `script_before_balance_vi` keeps "End of turn: Lock a random enemy zone". "Its zone" is where
//! the played card landed, Locked once it resolves (a cast counts, R70).

use jackioh_engine::effects::{LockArgs, ZoneSpec, chosen_options, lock, lock_played_zone, lock_random_zone, remember};
use jackioh_engine::prelude::*;
use jackioh_engine::zones::{ZoneSlot, is_locked};

pub const ID: &str = "classicplus-034";

const MODE: &str = "mode";
const END_OF_TURN: &str = "endOfTurn";
const AFTER_PLAY: &str = "afterPlay";
const LOCK: &str = "lock";
/// R8341005: the pick's check: an enemy zone not Locked yet.
const OPEN_ZONE: &str = "unlockedZone";

fn opponent_played_unit_or_field_spell(ctx: &EffectContext<'_>, event: &GameEvent) -> bool {
    let GameEvent::CardResolved { player, .. } = event else {
        return false;
    };
    // R2179002: a card cast on draw is no play.
    if *player == ctx.controller || cast_on_draw_event(event) {
        return false;
    }
    // R783005: the play as it counts, so a card set by its Cloaked is the Trap it was set as.
    matches!(played_type_of(&*ctx.state, event), Some(CardType::Unit | CardType::FieldSpell))
}

/// R8341005: Lock the picked zone.
fn lock_picked(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    ctx.targets
        .iter()
        .filter_map(|selection| match selection {
            Selection::Zone { row, lane, .. } => Some(lock(LockArgs {
                zone: ZoneSpec::Lane { row: *row, lane: *lane, player: Some(PlayerSpec::Enemy) },
            })),
            _ => None,
        })
        .collect()
}

/// R8341005: "Activate: Lock an enemy zone", held while `has` reads the mode.
fn lock_ability(has: HasHook) -> ActivationDecl {
    ActivationDecl {
        id: LOCK.to_string(),
        label: "Lock an enemy zone".to_string(),
        uses: ActivationUses::Count(1),
        cost: None,
        targets: vec![TargetDecl::zone(1, 1, json!({ "side": "enemy", "of": ["zone"], "anyZone": true, "check": OPEN_ZONE }))],
        modes: Vec::new(),
        can_activate: None,
        has: Some(has),
        run: hook(lock_picked),
    }
}

fn memory_leak<F>(has: F, activates: bool) -> Script
where
    F: Fn(&EffectContext<'_>, &str) -> bool + Clone + Send + Sync + 'static,
{
    let at_end = has.clone();
    Script {
        end_of_turn: (!activates).then(|| {
            hook(move |ctx| {
                if at_end(&*ctx, END_OF_TURN) {
                    vec![lock_random_zone(json_as(json!({ "side": "enemy" })))]
                } else {
                    vec![]
                }
            })
        }),
        target_checks: IndexMap::from([(
            OPEN_ZONE,
            target_check(|args| match args.selection {
                Selection::Zone { player, row, lane } => {
                    !is_locked(args.state, ZoneSlot { player: *player, row: *row, lane: *lane })
                }
                _ => false,
            }),
        )]),
        triggers: vec![TriggerDef::new("memory-leak", &[GameEventType::CardResolved], move |ctx, event| {
            // R2271000: the condition is read in `run`, not a `when`.
            if has(&*ctx, AFTER_PLAY) && opponent_played_unit_or_field_spell(&*ctx, event) {
                vec![lock_played_zone(json_as(json!({ "event": event })))]
            } else {
                vec![]
            }
        })],
        ..Script::default()
    }
}

const MODE_LINES: [(&str, &str); 2] = [
    (END_OF_TURN, "Activate: Lock an enemy zone"),
    (AFTER_PLAY, "After your opponent plays a Unit or Field Spell, Lock its zone"),
];

/// R2476000: the base face marks the line its play chose ("✓"), or, with none remembered (it reached the
/// field with no Cry), the dash after "Choose one". On the field only, to both seats: the mode was
/// chosen in a public play. R78 forgets it as it leaves.
fn preview() -> PreviewHook {
    condition_hook(|ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        if ctx.zone != ConditionZone::Field {
            return vec![];
        }
        let mode = ctx.self_.memory.get(MODE).and_then(Value::as_str);
        let chosen = MODE_LINES.iter().find(|(name, _)| Some(*name) == mode);
        vec![match chosen {
            Some((_, line)) => PreviewValue { label: (*line).to_string(), value: 1, display: Some("✓".to_string()), ids: None },
            None => PreviewValue {
                label: "Choose one".to_string(),
                value: 0,
                display: Some(NOTHING_REMEMBERED.to_string()),
                ids: None,
            },
        }]
    })
}

fn remembers(ctx: &EffectContext<'_>, mode: &str) -> bool {
    recalled(ctx, MODE).is_some_and(|value| value.as_str() == Some(mode))
}

pub fn script() -> CardScripts {
    let chose_lock: HasHook =
        Arc::new(|args: HookArgs<'_>| args.self_.memory.get(MODE).and_then(Value::as_str) == Some(END_OF_TURN));
    let base = Script {
        activations: vec![lock_ability(chose_lock)],
        ..faces(true)
    };
    let radiant = Script {
        activations: vec![lock_ability(Arc::new(|_args: HookArgs<'_>| true))],
        ..memory_leak(|_ctx, _mode| true, true)
    };
    CardScripts { base, radiant }
}

pub fn script_before_balance_vi() -> CardScripts {
    CardScripts {
        base: faces(false),
        radiant: memory_leak(|_ctx, _mode| true, false),
    }
}

fn faces(activates: bool) -> Script {
    Script {
        modes: vec![ModeDecl {
            kind: PromptKind::Mode,
            options: vec![END_OF_TURN.to_string(), AFTER_PLAY.to_string()],
        }],
        cry: Some(hook(|ctx| {
            let mode = chosen_options(ctx).into_iter().next();
            match mode.as_deref() {
                Some(mode) if mode == END_OF_TURN || mode == AFTER_PLAY => {
                    vec![remember(json_as(json!({ "key": MODE, "value": mode })))]
                }
                _ => vec![],
            }
        })),
        preview: Some(preview()),
        ..memory_leak(remembers, activates)
    }
}

// R1850006, R81, R129, R70, R175, R688: no Crater since #4285; all ten zones Locked do nothing and
// draw nothing random; a Locked unit zone takes a Reborn return there.
#[cfg(test)]
mod tests {
    use crate::testing::*;

    const LEAK: &str = "classicplus-034";
    const WARDRUM: &str = "classicplus-037";
    const BONE_STORM: &str = "classicplus-036-1"; // Bone Storm: 1 damage to each enemy
    const LUNAR_ECLIPSE: &str = "core-035"; // Lunar Eclipse: 3 damage to a target
    const BREAD: &str = "core-018"; // Bread and Butter: a Field Trap

    fn lane(row: &str, lane: i32) -> Value {
        json!({ "row": row, "lane": lane })
    }

    fn locked_of(s: &Scenario, player: PlayerId) -> Vec<Value> {
        let view = s.view(P1);
        let locks = if player == P1 { view.you.locks } else { view.opponent.locks };
        let units = locks.units.iter().enumerate().filter(|(_, on)| **on).map(|(i, _)| lane("units", i as i32 + 1));
        let backrow = locks.backrow.iter().enumerate().filter(|(_, on)| **on).map(|(i, _)| lane("backrow", i as i32 + 1));
        units.chain(backrow).collect()
    }

    fn leak(mode: Option<&str>, p2: Value) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "hand": [{ "def": LEAK, "radiant": mode.is_none() }, FILLER],
                "library": [FILLER, FILLER, FILLER, FILLER],
                "mana": 4,
            },
            "p2": {
                "hand": p2.get("hand").cloned().unwrap_or_else(|| json!([FILLER])),
                "field": p2.get("field").cloned().unwrap_or_else(|| json!([])),
                "backrow": p2.get("backrow").cloned().unwrap_or_else(|| json!([])),
                "library": [FILLER, FILLER, FILLER, FILLER],
            },
        }));
        let options = match mode {
            None => json!({}),
            Some(mode) => json!({ "modes": [mode] }),
        };
        s.play(LEAK, options);
        s
    }

    fn locked_events(events: &[GameEvent]) -> Vec<&GameEvent> {
        events.iter().filter(|event| matches!(event, GameEvent::Locked { .. })).collect()
    }

    /// The base face's after-play mode, and the Radiant face, which has both.
    #[test]
    fn r9386000_a_played_giga_locks_both_zones() {
        const GIGA_FELINOR: &str = "felinorsvshumans-089";
        const LASER_DRILL: &str = "stinkyscapeplus-053";
        crate::register_all();
        for mode in [Some("afterPlay"), None] {
            for (def, zones) in [
                (GIGA_FELINOR, ["p2 units 2", "p2 units 3"]),
                (LASER_DRILL, ["p2 backrow 2", "p2 backrow 3"]),
            ] {
                let mut s = leak(mode, json!({ "hand": [def, FILLER] }));
                s.end_turn();
                s.state_mut().players.p2.mana.current = 10;
                s.play(def, json!({ "zone": 2 }));
                assert_eq!(crate::lock_events(&s), zones, "{def}, {mode:?}");
                assert_eq!(crate::locked_zones(&s), zones, "{def}, {mode:?}");
            }
        }
    }

    mod c_n34_memory_leak {
        use super::*;

        mod base {
            use super::*;

            #[test]
            fn r81_declares_its_two_modes_and_keeps_the_chosen_one_on_the_instance() {
                crate::register_all();
                let s = leak(Some("endOfTurn"), json!({}));
                assert_eq!(s.card(LEAK).memory.get("mode"), Some(&json!("endOfTurn")));
                assert_eq!(s.card(LEAK).zone.z(), ZoneName::Field);
                assert_eq!(leak(Some("afterPlay"), json!({})).card(LEAK).memory.get("mode"), Some(&json!("afterPlay")));
            }

            #[test]
            fn issue_4285_it_has_no_crater_and_its_own_zone_stays_open() {
                crate::register_all();
                for mode in ["endOfTurn", "afterPlay"] {
                    let mut s = scenario(json!({
                        "p1": { "hand": [LEAK, FILLER], "library": [FILLER, FILLER], "mana": 4 },
                        "p2": { "hand": [FILLER], "library": [FILLER, FILLER] },
                    }));
                    let from = s.events().len();
                    s.play(LEAK, json!({ "modes": [mode], "zone": 3 }));
                    assert!(!has_keyword(&s.stats(LEAK).keywords, KeywordKind::Crater));
                    assert_eq!(locked_of(&s, P1).len(), 0);
                    assert_eq!(locked_of(&s, P2).len(), 0);
                    assert_eq!(s.backrow(P1, 3).map(|card| card.def_id).as_deref(), Some(LEAK));
                    assert!(locked_events(&s.events()[from..]).is_empty());
                }
            }

            fn activate_lock<'a>(s: &'a mut Scenario, row: &str, lane: i32) -> &'a mut Scenario {
                s.activate(LEAK, json!({ "ability": "lock", "targets": [{ "pick": "zone", "player": "p2", "row": row, "lane": lane }] }))
            }

            #[test]
            fn r8341005_its_activate_locks_the_enemy_zone_picked_once_a_turn_and_nothing_at_end_of_turn() {
                crate::register_all();
                let mut s = leak(Some("endOfTurn"), json!({ "field": [MENACE] }));
                activate_lock(&mut s, "units", 1);
                assert_eq!(locked_of(&s, P2), vec![lane("units", 1)]);
                assert_eq!(s.unit(P2, 1).map(|unit| unit.def_id).as_deref(), Some(MENACE), "a Lock evicts nothing");
                s.expect_refused(|s| activate_lock(s, "backrow", 2));
                s.end_turn();
                assert_eq!(locked_of(&s, P2), vec![lane("units", 1)], "no end-of-turn lock");
                s.end_turn();
                activate_lock(&mut s, "backrow", 2);
                assert_eq!(locked_of(&s, P2), vec![lane("units", 1), lane("backrow", 2)]);
            }

            #[test]
            fn r8341005_a_zone_locked_already_is_not_offered_and_your_own_never_is() {
                crate::register_all();
                let mut s = leak(Some("endOfTurn"), json!({}));
                s.state_mut().players.p2.locks.units[2] = true;
                s.expect_refused(|s| activate_lock(s, "units", 3));
                s.expect_refused(|s| {
                    s.activate(LEAK, json!({ "ability": "lock", "targets": [{ "pick": "zone", "player": "p1", "row": "units", "lane": 1 }] }))
                });
                assert_eq!(locked_of(&s, P1).len(), 0);
            }

            #[test]
            fn r8341005_the_after_play_mode_has_no_activate() {
                crate::register_all();
                let mut s = leak(Some("afterPlay"), json!({}));
                s.expect_refused(|s| activate_lock(s, "units", 1));
                assert_eq!(locked_of(&s, P2).len(), 0);
            }

            #[test]
            fn refuses_a_play_without_a_mode() {
                let mut s = scenario(json!({ "p1": { "hand": [LEAK, FILLER] }, "p2": { "hand": [FILLER] } }));
                s.expect_refused(|s| s.play(LEAK, json!({})));
            }

            #[test]
            fn r767000_kept_before_balance_vi_end_of_turn_locks_one_random_zone_of_the_opponent_s_at_each_end_of_your_turn() {
                crate::register_all();
                crate::under_kept(LEAK, crate::scripts::classic_plus::c034_memory_leak::script_before_balance_vi(), || {
                let mut s = leak(Some("endOfTurn"), json!({}));
                assert_eq!(locked_of(&s, P2).len(), 0);
                let own = locked_of(&s, P1);
                assert_eq!(own.len(), 0);
                let from = s.events().len();
                s.end_turn();
                assert_eq!(locked_of(&s, P2).len(), 1);
                assert_eq!(locked_of(&s, P1), own);
                s.end_turn();
                assert_eq!(locked_of(&s, P2).len(), 1);
                s.end_turn();
                assert_eq!(locked_of(&s, P2).len(), 2);
                assert!(
                    locked_events(&s.events()[from..])
                        .iter()
                        .all(|event| matches!(event, GameEvent::Locked { player, .. } if *player == P2))
                );
                });
            }

            #[test]
            fn r767000_r60_kept_the_zone_is_a_uniform_pick_among_the_ten_occupied_zones_included_a_lock_evicts_nothing() {
                crate::register_all();
                crate::under_kept(LEAK, crate::scripts::classic_plus::c034_memory_leak::script_before_balance_vi(), || {
                let mut seen: IndexSet<String> = IndexSet::new();
                for i in 0..16 {
                    let mut s = scenario(json!({
                        "seed": format!("leak-{i}"),
                        "p1": { "hand": [LEAK, FILLER], "library": [FILLER, FILLER], "mana": 4 },
                        "p2": { "hand": [FILLER], "field": [MENACE, MENACE, MENACE, MENACE, MENACE], "backrow": [MANA_WELL] },
                    }));
                    s.play(LEAK, json!({ "modes": ["endOfTurn"] }));
                    s.end_turn();
                    let lock = locked_of(&s, P2).first().cloned().expect("no lock");
                    seen.insert(format!("{}{}", lock["row"].as_str().unwrap_or_default(), lock["lane"]));
                    assert_eq!(s.pile(P2, "graveyard").len(), 0);
                    assert!(
                        (1..=5).all(|lane| s.unit(P2, lane).map(|unit| unit.def_id).as_deref() == Some(MENACE))
                    );
                }
                assert!(seen.len() > 3);
                assert!(seen.iter().any(|key| key.starts_with("units")));
                });
            }

            #[test]
            fn r767000_r129_kept_never_a_zone_that_is_locked_already_and_with_all_ten_locked_it_draws_nothing() {
                crate::register_all();
                crate::under_kept(LEAK, crate::scripts::classic_plus::c034_memory_leak::script_before_balance_vi(), || {
                let mut s = leak(Some("endOfTurn"), json!({}));
                {
                    let locks = &mut s.state_mut().players.p2.locks;
                    locks.units = locks.units.iter().map(|_| true).collect();
                    locks.backrow = locks.backrow.iter().enumerate().map(|(i, _)| i != 2).collect();
                }
                s.end_turn();
                assert_eq!(locked_of(&s, P2).len(), 10);
                let last = locked_events(s.events()).last().map(|event| js(*event)).unwrap_or(Value::Null);
                assert!(matches_object(&last, &json!({ "player": "p2", "row": "backrow", "lane": 3 })));

                let mut full = leak(Some("endOfTurn"), json!({}));
                {
                    let all = &mut full.state_mut().players.p2.locks;
                    all.units = all.units.iter().map(|_| true).collect();
                    all.backrow = all.backrow.iter().map(|_| true).collect();
                }
                let cursor = full.state().rng_cursor;
                let from = full.events().len();
                full.end_turn();
                assert!(locked_events(&full.events()[from..]).is_empty());
                // The cursor is untouched by the Leak.
                assert_eq!(full.state().rng_cursor, cursor);
                });
            }

            #[test]
            fn the_end_of_turn_mode_does_nothing_after_the_opponent_plays_a_unit() {
                crate::register_all();
                let mut s = leak(Some("endOfTurn"), json!({ "hand": [MENACE, FILLER] }));
                s.end_turn();
                let before = locked_of(&s, P2).len();
                s.play(MENACE, json!({}));
                assert_eq!(locked_of(&s, P2).len(), before);
            }

            /// R783005: a Unit set face-down by its Cloaked is a Trap play, no Unit played.
            #[test]
            fn r783005_after_play_a_unit_set_face_down_by_its_cloaked_locks_nothing() {
                crate::register_all();
                let mut s = leak(Some("afterPlay"), json!({ "hand": [crate::CLOAKED_UNIT, FILLER] }));
                s.end_turn();
                crate::set_cloaked(&mut s, P2, crate::CLOAKED_UNIT, 1);
                assert!(locked_of(&s, P2).is_empty(), "{:?}", locked_of(&s, P2));
            }

            #[test]
            fn after_play_the_opponent_s_unit_has_its_zone_locked_once_it_resolves_and_stays_in_it() {
                crate::register_all();
                let mut s = leak(Some("afterPlay"), json!({ "hand": [MENACE, FILLER] }));
                s.end_turn();
                s.play(MENACE, json!({ "zone": 3 }));
                assert_eq!(locked_of(&s, P2), vec![lane("units", 3)]);
                assert_eq!(s.unit(P2, 3).map(|unit| unit.def_id).as_deref(), Some(MENACE));
                let resolved = s
                    .events()
                    .iter()
                    .position(|event| matches!(event, GameEvent::CardResolved { def_id, .. } if def_id == MENACE))
                    .map(|at| at as i64)
                    .unwrap_or(-1);
                let locked = s
                    .events()
                    .iter()
                    .position(|event| matches!(event, GameEvent::Locked { player: P2, .. }))
                    .map(|at| at as i64)
                    .unwrap_or(-1);
                assert!(locked > resolved);
                s.end_turn();
                assert_eq!(locked_of(&s, P2).len(), 1);
            }

            #[test]
            fn after_play_a_field_spell_s_backrow_zone_is_locked() {
                crate::register_all();
                let mut s = leak(Some("afterPlay"), json!({ "hand": [MANA_WELL, FILLER] }));
                s.end_turn();
                s.play(MANA_WELL, json!({ "zone": 2 }));
                assert_eq!(locked_of(&s, P2), vec![lane("backrow", 2)]);
                assert_eq!(s.backrow(P2, 2).map(|card| card.def_id).as_deref(), Some(MANA_WELL));
            }

            #[test]
            fn after_play_a_spell_a_trap_or_a_field_trap_locks_nothing() {
                crate::register_all();
                let mut s = leak(Some("afterPlay"), json!({ "hand": [LUNAR_ECLIPSE, SHEEPISH, BREAD, FILLER] }));
                s.end_turn();
                s.play(LUNAR_ECLIPSE, json!({ "targets": [{ "pick": "hero", "player": "p1" }] }));
                s.play(SHEEPISH, json!({}));
                s.play(BREAD, json!({}));
                assert_eq!(locked_of(&s, P2).len(), 0);
            }

            #[test]
            fn after_play_your_own_plays_lock_nothing() {
                let mut s = scenario(json!({
                    "p1": { "hand": [LEAK, MENACE, FILLER], "library": [FILLER], "mana": 7 },
                    "p2": { "hand": [FILLER] },
                }));
                s.play(LEAK, json!({ "modes": ["afterPlay"], "zone": 1 }));
                s.play(MENACE, json!({}));
                assert_eq!(locked_of(&s, P1).len(), 0);
                assert_eq!(locked_of(&s, P2).len(), 0);
            }

            #[test]
            fn r70_a_cast_counts_the_opponent_s_wardrum_s_copy_of_their_field_spell_is_locked_too() {
                let mut s = scenario(json!({
                    "p1": { "hand": [{ "def": LEAK }, FILLER], "library": [FILLER, FILLER], "mana": 4 },
                    "p2": { "hand": [MANA_WELL, FILLER], "field": [{ "def": WARDRUM, "radiant": true }], "library": [FILLER, FILLER] },
                }));
                s.play(LEAK, json!({ "modes": ["afterPlay"] }));
                s.end_turn();
                s.play(MANA_WELL, json!({ "zone": 1 }));
                assert_eq!(locked_of(&s, P2), vec![lane("backrow", 1)]);
                s.end_turn(); // p2's end of turn: Wardrum casts a copy of Mana Well
                let wells: Vec<i64> = (1..=5)
                    .filter(|lane| s.backrow(P2, *lane).map(|card| card.def_id).as_deref() == Some(MANA_WELL))
                    .map(i64::from)
                    .collect();
                assert_eq!(wells.len(), 2);
                let mut lanes: Vec<i64> = locked_of(&s, P2).iter().filter_map(|lock| lock["lane"].as_i64()).collect();
                lanes.sort();
                assert_eq!(lanes, wells);
            }

            #[test]
            fn r175_r688_a_locked_unit_zone_takes_a_reborn_return_there_a_lock_refuses_plays_not_the_return() {
                let mut s = scenario(json!({
                    "p1": { "hand": [LEAK, BONE_STORM, BONE_STORM, FILLER], "library": [FILLER, FILLER], "mana": 4 },
                    "p2": { "hand": [DEFENDER, FILLER], "library": [FILLER, FILLER] },
                }));
                s.play(LEAK, json!({ "modes": ["afterPlay"] }));
                s.end_turn();
                s.play(DEFENDER, json!({ "zone": 2 }));
                assert_eq!(locked_of(&s, P2), vec![lane("units", 2)]);
                s.end_turn();
                // Two Bone Storms: the first takes the Divine Shield, the second the body.
                let storms: Vec<CardInstance> = s.hand(P1).into_iter().filter(|card| card.def_id == BONE_STORM).collect();
                let (first, second) = match (storms.first(), storms.get(1)) {
                    (Some(first), Some(second)) => (first.clone(), second.clone()),
                    _ => panic!("two Bone Storms in hand"),
                };
                s.play(&first, json!({}));
                s.play(&second, json!({}));
                assert_eq!(s.unit(P2, 2).map(|unit| unit.def_id).as_deref(), Some(DEFENDER));
                assert_eq!(locked_of(&s, P2), vec![lane("units", 2)]);
            }
        }

        mod radiant {
            use super::*;

            #[test]
            fn issue_4285_the_radiant_face_has_no_crater_either() {
                let mut s = scenario(json!({
                    "p1": { "hand": [{ "def": LEAK, "radiant": true }, FILLER], "library": [FILLER, FILLER], "mana": 4 },
                    "p2": { "hand": [FILLER], "library": [FILLER, FILLER] },
                }));
                s.play(LEAK, json!({ "zone": 4 }));
                assert!(!has_keyword(&s.stats(LEAK).keywords, KeywordKind::Crater));
                assert_eq!(locked_of(&s, P1).len(), 0);
                assert_eq!(locked_of(&s, P2).len(), 0);
                assert_eq!(s.backrow(P1, 4).map(|card| card.def_id).as_deref(), Some(LEAK));
            }

            #[test]
            fn r8341005_both_at_once_with_no_choice_its_activate_and_a_lock_after_each_unit_or_field_spell() {
                crate::register_all();
                let mut s = leak(None, json!({ "hand": [MENACE, FILLER] }));
                s.activate(LEAK, json!({ "ability": "lock", "targets": [{ "pick": "zone", "player": "p2", "row": "backrow", "lane": 5 }] }));
                s.end_turn();
                assert_eq!(locked_of(&s, P2), vec![lane("backrow", 5)]);
                s.play(MENACE, json!({ "zone": 2 }));
                assert_eq!(locked_of(&s, P2), vec![lane("units", 2), lane("backrow", 5)]);
            }

            #[test]
            fn r767000_kept_both_at_once_with_no_choice_an_end_of_turn_lock_and_a_lock_after_each_unit_or_field_spell() {
                crate::register_all();
                crate::under_kept(LEAK, crate::scripts::classic_plus::c034_memory_leak::script_before_balance_vi(), || {
                let mut s = leak(None, json!({ "hand": [MENACE, FILLER] }));
                assert!(s.card(LEAK).memory.get("mode").is_none());
                s.end_turn();
                let after = locked_of(&s, P2);
                assert_eq!(after.len(), 1);
                let free = (1..=5).find(|at| !after.iter().any(|lock| *lock == lane("units", *at)));
                s.play(MENACE, json!({ "zone": free }));
                let now = locked_of(&s, P2);
                assert_eq!(now.len(), 2);
                assert!(now.contains(&json!({ "row": "units", "lane": free })));
                });
            }
        }
    }

    #[test]
    fn r2476000_the_base_face_marks_the_mode_it_remembers() {
        for (mode, line) in [
            ("endOfTurn", "Activate: Lock an enemy zone"),
            ("afterPlay", "After your opponent plays a Unit or Field Spell, Lock its zone"),
        ] {
            crate::register_all();
            let s = leak(Some(mode), json!({}));
            let leak = s.card(LEAK).id.clone();
            let marked = vec![(line.to_string(), 1, Some("✓".to_string()))];
            assert_eq!(crate::preview_seen(&s, P1, &leak), marked, "{mode}");
            assert_eq!(crate::preview_seen(&s, P2, &leak), marked, "{mode}");
        }
    }
}
