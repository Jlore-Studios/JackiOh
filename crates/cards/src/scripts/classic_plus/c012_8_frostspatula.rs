//! C+ #12.8 Frostspatula (SPEC §8.7 row 12.8, R409, R383, R1062, R2476000, R2271000, R688, R572, R83, R78, R42, R11, R1, §2.2, §3.2, §4.5, R171, R64, R8817000, R767000).
//! Animated on your turn and Rush are catalog keywords the engine runs (B3.1). It remembers each Unit it
//! killed (R42's killer) by definition and face, in memory, which its animations keep (R383); its Death,
//! as a Unit or destroyed in the backrow, summons a fresh copy of each, tokens included, until the board
//! is full, with no Cry (R1). The originals stay put (R409). Both moves keep damage, buffs and memory.

use jackioh_engine::effects::{remember, summon};
use jackioh_engine::prelude::*;
use serde::{Deserialize, Serialize};

pub const ID: &str = "classicplus-012-8";

const KILLS: &str = "kills";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
struct Kill {
    id: String,
    #[serde(flatten)]
    copy: DeadCopy,
}

fn kills_of(ctx: &EffectContext) -> Vec<Kill> {
    kills_in(recalled(ctx, KILLS).as_ref())
}

fn kills_in(stored: Option<&Value>) -> Vec<Kill> {
    match stored {
        Some(Value::Array(kills)) => kills
            .iter()
            .filter_map(|kill| serde_json::from_value::<Kill>(kill.clone()).ok())
            .collect(),
        _ => Vec::new(),
    }
}

/// R2476000: how many kills it remembers, shown to both seats (kills are public; R78 forgets them as it
/// leaves). A kill in the pass of its own death isn't remembered yet, so no value can foresee it.
fn preview() -> PreviewHook {
    condition_hook(|ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        if ctx.zone != ConditionZone::Field {
            return vec![];
        }
        vec![count_preview("every Unit this destroyed", kills_in(ctx.self_.memory.get(KILLS)).len() as i32)]
    })
}

/// `faces`: whether a token's summoned X/X is remembered (R8817000).
fn kill_in(ctx: &EffectContext, event: &GameEvent, faces: bool) -> Option<Kill> {
    let GameEvent::Destroyed {
        instance_id,
        killer_id,
        ..
    } = event
    else {
        return None;
    };
    let me = ctx.self_.as_ref()?;
    if killer_id.as_deref() != Some(me.id.as_str()) {
        return None;
    }
    let mut copy = DeadCopy::of_event(event)?;
    copy.token_face = copy.token_face.filter(|_| faces);
    Some(Kill {
        id: instance_id.clone(),
        copy,
    })
}

fn frostspatula(radiant: bool, faces: bool) -> Script {
    Script {
        triggers: vec![TriggerDef::new(
            "frostspatula-kill",
            &[GameEventType::Destroyed],
            // The condition is read in `run`, as a `when` would be for a trigger that is no trap (R2271000).
            move |ctx, event| {
                let view: &EffectContext = ctx;
                match kill_in(view, event, faces) {
                    None => Vec::new(),
                    Some(kill) => {
                        let mut kills = kills_of(view);
                        kills.push(kill);
                        vec![remember(json_as(json!({ "key": KILLS, "value": kills })))]
                    }
                }
            },
        )],
        preview: Some(preview()),
        death: Some(hook(move |ctx| {
            let view: &EffectContext = ctx;
            // A kill in the same pass as its own death never reached the trigger: read it off this action's events.
            let known = kills_of(view);
            let late: Vec<Kill> = view
                .events
                .iter()
                .filter_map(|event| kill_in(view, event, faces))
                .filter(|kill| !known.iter().any(|seen| seen.id == kill.id))
                .collect();
            known
                .iter()
                .chain(late.iter())
                .map(|kill| summon(kill.copy.clone().or_radiant(radiant).summon_args()))
                .collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: frostspatula(false, true),
        radiant: frostspatula(true, true),
    }
}

/// R767000: before issue #8817 a token's copy was its printed 0/0 (R8817000).
pub fn script_before_8817() -> CardScripts {
    CardScripts {
        base: frostspatula(false, false),
        radiant: frostspatula(true, false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const SPATULA: &str = "classicplus-012-8";
    const TOKENS: &str = "core-015";
    const RUSH: &str = "core-t-rush";
    const MAGIC_JAMMED: &str = "core-036";
    const POWDER: &str = "classicplus-012-4";
    const MOTHER: &str = "classicplus-012";
    const SURGERY: &str = "core-063";
    const WASTES: &str = "classicplus-012-6";
    const MROW: &str = "core-086";
    const DECK: [&str; 6] = [FILLER, FILLER, FILLER, FILLER, FILLER, FILLER];

    fn played(radiant: bool, lane: i32, p1: Value, p2: Value) -> Scenario {
        let mut s = scenario(json!({
            "p1": merged(json!({ "hand": [card_spec(SPATULA, radiant), FILLER, FILLER], "library": DECK, "mana": 8 }), p1),
            "p2": merged(json!({ "hand": [FILLER], "library": DECK, "field": [TOKENS] }), p2),
        }));
        s.play(SPATULA, json!({ "zone": lane }));
        s
    }

    fn spatula_id(s: &Scenario) -> String {
        s.card(SPATULA).id.clone()
    }

    fn count_of(events: &[GameEvent], kind: GameEventType) -> usize {
        events.iter().filter(|event| event.event_type() == kind).count()
    }

    mod base {
        use super::*;

        #[test]
        fn r383_played_on_your_turn_it_animates_at_once_into_its_own_lanes_unit_zone_its_backrow_zone_reserved() {
            let mut s = played(false, 2, json!({}), json!({}));
            assert_eq!(s.unit(P1, 2).map(|card| card.id), Some(spatula_id(&s)));
            assert_eq!(js(&s.view(P1))["you"]["reserved"]["backrow"][1], json!(true));
            assert_eq!(count_of(s.events(), GameEventType::Animated), 1);
            assert!(s.view(P2).events.iter().any(|event| event.event_type() == GameEventType::Animated));
            s.expect_stats(SPATULA, json!({ "attack": 7, "health": 3 }));
        }

        #[test]
        fn r383_with_its_lanes_unit_zone_taken_it_goes_to_the_leftmost_open_one_with_none_it_stays_in_the_backrow() {
            let taken = played(false, 2, json!({ "field": [{ "def": MENACE, "lane": 2 }] }), json!({}));
            assert_eq!(taken.unit(P1, 1).map(|card| card.id), Some(spatula_id(&taken)));
            let full = played(false, 2, json!({ "field": [MENACE, MENACE, MENACE, MENACE, MENACE] }), json!({}));
            assert_eq!(full.backrow(P1, 2).map(|card| card.id), Some(spatula_id(&full)));
        }

        #[test]
        fn r2476000_it_previews_the_units_it_has_destroyed() {
            for radiant in [false, true] {
                let mut s = played(radiant, 1, json!({}), json!({}));
                let spatula = spatula_id(&s);
                let label = "every Unit this destroyed".to_string();
                assert_eq!(crate::preview_seen(&s, P1, &spatula), vec![(label.clone(), 0, None)], "radiant {radiant}");
                s.attack(SPATULA, TOKENS);
                assert!(s.pile(P2, "graveyard").iter().any(|card| card.def_id == TOKENS));
                assert_eq!(crate::preview_seen(&s, P1, &spatula), vec![(label.clone(), 1, None)], "radiant {radiant}");
                assert_eq!(crate::preview_seen(&s, P2, &spatula), vec![(label, 1, None)], "radiant {radiant}");
            }
        }

        #[test]
        fn r83_summoning_sick_on_arrival_its_rush_reaches_units_never_the_hero() {
            let mut s = played(false, 1, json!({}), json!({}));
            s.expect_refused(|s| s.attack(SPATULA, "hero"));
            s.attack(SPATULA, TOKENS);
            assert!(s.pile(P2, "graveyard").iter().any(|card| card.def_id == TOKENS));
        }

        /// R383 it returns to its backrow zone at your cleanup, keeping its damage; on the opponent's turn it hides there
        #[test]
        fn r383_it_returns_to_its_backrow_zone_at_your_cleanup_keeping_its_damage_on_the_opponents_turn_it_hides_there() {
            let mut s = played(false, 2, json!({}), json!({ "hand": [POWDER, FILLER] }));
            s.attack(SPATULA, TOKENS); // takes 1 damage
            s.end_turn();
            assert_eq!(s.backrow(P1, 2).map(|card| card.id), Some(spatula_id(&s)));
            assert!(s.unit(P1, 2).is_none());
            assert_eq!(count_of(s.events(), GameEventType::Deanimated), 1);
            // The opponent can't attack it, and their "all Units" sweep skips it.
            s.play(POWDER, json!({}));
            assert!(matches_object(&js(&s.card(SPATULA).zone), &json!({ "z": "field", "row": "backrow" })));
            assert_eq!(s.card(SPATULA).damage, 1);
            s.end_turn();
            assert_eq!(s.unit(P1, 2).map(|card| card.id), Some(spatula_id(&s)));
            s.expect_stats(SPATULA, json!({ "health": 2 }));
        }

        #[test]
        fn r383_r688_a_home_zone_locked_meanwhile_still_takes_the_return_at_cleanup_a_lock_refuses_plays_not_the_return() {
            let mut s = played(false, 2, json!({}), json!({}));
            // A Lock on its reserved backrow zone, as Lock effects leave one (§3.2).
            lock_zone(
                s.state_mut(),
                ZoneSlot {
                    player: P1,
                    row: Row::Backrow,
                    lane: 2,
                },
            );
            s.end_turn();
            assert_eq!(s.backrow(P1, 2).map(|card| card.id), Some(spatula_id(&s)));
            assert!(s.unit(P1, 2).is_none());
            assert_eq!(count_of(s.events(), GameEventType::Deanimated), 1);
        }

        #[test]
        fn backrow_effects_reach_it_on_the_opponents_turn() {
            let mut s = played(false, 2, json!({}), json!({ "hand": [MAGIC_JAMMED, FILLER] }));
            s.end_turn();
            let id = spatula_id(&s);
            s.play(MAGIC_JAMMED, json!({ "targets": pick::id(&id) }));
            s.expect_in_zone(SPATULA, "graveyard");
        }

        #[test]
        fn r409_it_remembers_each_unit_it_killed_and_its_death_summons_a_fresh_copy_of_each_for_you_with_no_cry() {
            let mut s = played(false, 1, json!({}), json!({ "hand": [MAGIC_JAMMED, FILLER] }));
            let victim = s.card(TOKENS).id.clone();
            s.attack(SPATULA, TOKENS);
            let kills = s.card(SPATULA).memory.get("kills").cloned().unwrap_or(Value::Null);
            assert!(matches_object(&kills, &json!([{ "defId": TOKENS, "radiant": false }])));
            s.end_turn();
            let id = spatula_id(&s);
            s.play(MAGIC_JAMMED, json!({ "targets": pick::id(&id) }));
            // Destroyed in the backrow: its Death fires. A fresh Me and Mr Token for p1, no Cry (no Rush Token).
            let copies: Vec<CardInstance> = (1..=5)
                .filter_map(|lane| s.unit(P1, lane))
                .filter(|unit| unit.def_id == TOKENS)
                .collect();
            assert_eq!(copies.len(), 1);
            assert_ne!(copies[0].id, victim);
            assert_eq!(s.card(&victim).zone.z(), ZoneName::Graveyard);
            assert_eq!(s.card(&victim).owner, P2);
            assert!(
                !s.events()
                    .iter()
                    .any(|event| matches!(event, GameEvent::Summoned { def_id, .. } if def_id == RUSH))
            );
        }

        #[test]
        fn r409_r572_tokens_included_and_a_kill_in_the_same_pass_as_its_own_death_counts() {
            let mut s = played(false, 1, json!({}), json!({ "field": [RUSH] }));
            let id = spatula_id(&s);
            s.attack(SPATULA, RUSH); // 7 kills the 3/3; the 3/3 kills the 7/3
            s.expect_in_zone(&id, "gone");
            assert_eq!(s.unit(P1, 1).map(|card| card.def_id).as_deref(), Some(RUSH));
        }

        #[test]
        fn r409_a_remembered_kill_and_a_kill_in_the_pass_of_its_own_death_each_give_a_copy() {
            let mut s = played(false, 1, json!({}), json!({ "field": [TOKENS, RUSH] }));
            let id = spatula_id(&s);
            let first = s.unit(P2, 1).map(|card| card.id).unwrap_or_default();
            s.attack(SPATULA, &first); // takes 1 damage, remembers the kill
            assert_eq!(s.card(&id).memory.get("kills").and_then(Value::as_array).map(Vec::len), Some(1));
            s.end_turn().end_turn();
            let rush = s.unit(P2, 2).map(|card| card.id).unwrap_or_default();
            s.attack(SPATULA, &rush); // 7 kills the 3/3; the 3/3 kills the 7/2
            s.expect_in_zone(&id, "gone");
            let mut copies: Vec<String> = (1..=5).filter_map(|lane| s.unit(P1, lane)).map(|unit| unit.def_id).collect();
            copies.sort();
            assert_eq!(copies, vec![TOKENS.to_string(), RUSH.to_string()]);
        }

        #[test]
        fn r409_the_copies_go_in_until_your_board_is_full() {
            let mut s = played(
                false,
                1,
                json!({ "field": [{ "def": MENACE, "lane": 2 }, { "def": MENACE, "lane": 3 }, { "def": MENACE, "lane": 4 }, { "def": MENACE, "lane": 5 }] }),
                json!({ "field": [RUSH] }),
            );
            s.attack(SPATULA, RUSH);
            // Its own zone opened as it died: one copy fits.
            assert_eq!(s.unit(P1, 1).map(|card| card.def_id).as_deref(), Some(RUSH));
        }

        #[test]
        fn its_kills_survive_its_moves_between_the_rows_r383_memory_is_kept() {
            let mut s = played(false, 1, json!({}), json!({ "field": [TOKENS, TOKENS] }));
            let first = s.unit(P2, 1).map(|card| card.id).unwrap_or_default();
            s.attack(SPATULA, &first);
            s.end_turn().end_turn();
            let second = s.unit(P2, 2).map(|card| card.id).unwrap_or_default();
            s.attack(SPATULA, &second);
            assert_eq!(
                s.card(SPATULA).memory.get("kills").and_then(Value::as_array).map(Vec::len),
                Some(2)
            );
        }

        #[test]
        fn r1062_r383_animated_again_at_your_next_start_of_turn_it_is_not_summoning_sick_and_its_rush_reaches_the_hero() {
            let mut s = played(false, 1, json!({}), json!({}));
            s.expect_refused(|s| s.attack(SPATULA, "hero"));
            s.expect_health(P2, HERO_HEALTH);
            s.end_turn().end_turn();
            assert_eq!(s.unit(P1, 1).map(|card| card.id), Some(spatula_id(&s)));
            s.attack(SPATULA, "hero");
            s.expect_health(P2, HERO_HEALTH - 7);
        }

        #[test]
        fn s2_2_r383_it_returns_after_your_end_of_turn_steps_and_animates_after_your_mana_refresh_before_your_draw() {
            let mut s = played(false, 2, json!({ "field": [MOTHER] }), json!({}));
            s.end_turn();
            let added = s
                .events()
                .iter()
                .position(|event| matches!(event, GameEvent::AddedToHand { player, .. } if *player == P1))
                .expect("an addedToHand for p1");
            let home = s
                .events()
                .iter()
                .position(|event| event.event_type() == GameEventType::Deanimated)
                .expect("a deanimated");
            assert!(home > added);
            assert!(s.view(P2).events.iter().any(|event| event.event_type() == GameEventType::Deanimated));

            s.end_turn();
            let start = s.last_events().to_vec();
            let refresh = start
                .iter()
                .position(|event| matches!(event, GameEvent::ManaChanged { player, .. } if *player == P1))
                .expect("a manaChanged for p1");
            let animated = start
                .iter()
                .position(|event| event.event_type() == GameEventType::Animated)
                .expect("an animated");
            let drawn = start
                .iter()
                .position(|event| event.event_type() == GameEventType::Drawn)
                .expect("a drawn");
            assert!(animated > refresh);
            assert!(drawn > animated);
        }

        #[test]
        fn r383_both_moves_keep_its_buffs() {
            let mut s = played(false, 2, json!({ "hand": [{ "def": SPATULA }, SURGERY, FILLER] }), json!({}));
            let id = spatula_id(&s);
            s.play(SURGERY, json!({ "targets": pick::id(&id) }));
            s.expect_stats(SPATULA, json!({ "attack": 10, "maxHealth": 6 }));
            s.end_turn();
            assert_eq!(s.backrow(P1, 2).map(|card| card.id), Some(spatula_id(&s)));
            s.end_turn();
            assert_eq!(s.unit(P1, 2).map(|card| card.id), Some(spatula_id(&s)));
            s.expect_stats(SPATULA, json!({ "attack": 10, "maxHealth": 6 }));
        }

        #[test]
        fn r383_on_the_opponents_turn_an_all_units_destroy_skips_it_in_the_backrow() {
            let mut s = played(false, 2, json!({}), json!({ "hand": [WASTES, FILLER], "mana": 8 }));
            s.end_turn();
            s.play(WASTES, json!({}));
            assert!(matches_object(
                &js(&s.card(SPATULA).zone),
                &json!({ "z": "field", "row": "backrow", "lane": 2 })
            ));
            s.expect_in_zone(TOKENS, "graveyard");
        }

        #[test]
        fn r383_a_stack_over_it_keeps_it_a_unit_dormant_through_your_cleanup_its_backrow_zone_still_held() {
            let mut s = played(false, 2, json!({ "hand": [{ "def": SPATULA }, FIENDER, FILLER] }), json!({}));
            s.play(FIENDER, json!({ "zone": 2 }));
            assert_eq!(s.unit(P1, 2).map(|card| card.def_id).as_deref(), Some(FIENDER));
            s.end_turn();
            assert!(matches_object(
                &js(&s.card(SPATULA).zone),
                &json!({ "z": "field", "row": "units", "lane": 2 })
            ));
            assert!(s.backrow(P1, 2).is_none());
            assert_eq!(js(&s.view(P1))["you"]["reserved"]["backrow"][1], json!(true));
            assert_eq!(count_of(s.events(), GameEventType::Deanimated), 0);
        }

        #[test]
        fn r383_a_new_controller_keeps_it_a_unit_until_its_own_cleanup_then_it_goes_to_their_leftmost_open_backrow_zone() {
            // It kills "Miss" Mrow, whose Death hands it to p2 on p1's turn.
            let mut s = played(
                false,
                2,
                json!({}),
                json!({ "field": [{ "def": MROW, "lane": 3 }], "backrow": [{ "def": MANA_WELL, "lane": 1 }] }),
            );
            s.attack(SPATULA, MROW);
            assert_eq!(s.card(SPATULA).controller, P2);
            s.end_turn(); // p1's cleanup: not its controller's, so it stays a Unit
            assert!(matches_object(
                &js(&s.card(SPATULA).zone),
                &json!({ "z": "field", "player": "p2", "row": "units" })
            ));
            s.end_turn(); // p2's cleanup: no home on p2's side, so p2's leftmost open backrow zone
            assert_eq!(s.backrow(P2, 2).map(|card| card.id), Some(spatula_id(&s)));
            assert_eq!(js(&s.view(P1))["you"]["reserved"]["backrow"][1], json!(false));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn fourteen_6_and_the_copies_are_radiant() {
            let mut s = played(true, 1, json!({}), json!({ "hand": [MAGIC_JAMMED, FILLER] }));
            s.expect_stats(SPATULA, json!({ "attack": 14, "health": 6 }));
            s.attack(SPATULA, TOKENS);
            s.end_turn();
            let id = spatula_id(&s);
            s.play(MAGIC_JAMMED, json!({ "targets": pick::id(&id) }));
            let copy = (1..=5).filter_map(|lane| s.unit(P1, lane)).find(|unit| unit.def_id == TOKENS);
            assert_eq!(copy.map(|unit| unit.radiant), Some(true));
        }
    }

    /// The Spatula kills p2's 2/2 Bread Token and lives, then dies in the backrow on p2's turn.
    fn bread_killed_then_jammed() -> (Scenario, String) {
        let mut s = played(
            false,
            1,
            json!({}),
            json!({ "field": [x_x(BREAD, 2)], "hand": [MAGIC_JAMMED, FILLER] }),
        );
        let dead = s.unit_at(P2, 1).id;
        s.attack(SPATULA, &dead);
        s.end_turn();
        let id = spatula_id(&s);
        s.play(MAGIC_JAMMED, json!({ "targets": pick::id(&id) }));
        s.expect_in_zone(&id, "graveyard");
        (s, dead)
    }

    #[test]
    fn r8817000_a_dead_x_x_token_s_copy_keeps_its_x_x() {
        let (s, dead) = bread_killed_then_jammed();
        expect_x_x_copy(&s, P1, BREAD, &dead, 2);
    }

    #[test]
    fn r8817000_so_does_the_copy_of_one_killed_in_the_pass_of_its_own_death() {
        let mut s = played(false, 1, json!({}), json!({ "field": [x_x(BREAD, 6)] }));
        let (id, dead) = (spatula_id(&s), s.unit_at(P2, 1).id);
        s.attack(SPATULA, &dead); // 7 kills the 6/6; the 6/6 kills the 7/3
        s.expect_in_zone(&id, "gone");
        expect_x_x_copy(&s, P1, BREAD, &dead, 6);
    }

    #[test]
    fn r767000_r8817000_the_script_before_8817_summons_the_printed_0_0() {
        crate::under_kept(ID, script_before_8817(), || {
            let (s, _) = bread_killed_then_jammed();
            let summoned = |event: &GameEvent| matches!(event, GameEvent::Summoned { def_id, .. } if def_id == BREAD);
            assert!(s.events().iter().any(summoned), "the copy was summoned");
            assert!(active_units_of(s.state(), P1).is_empty(), "and died at once");
        });
    }
}
