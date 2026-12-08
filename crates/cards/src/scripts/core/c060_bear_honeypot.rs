//! #60 Bear Honeypot (SPEC §8.3; §8 Conventions, R277).
//! Trap window (§4.2 step 4) after play resolves (§10.5; R68, R89); empty zone check (R64, §3.2): an empty
//! Locked zone is one, since the tokens enter it (R688, R5380002); under FvH #100's lasting GIGA a token's
//! whole fit, its four zones (R5966000). Tokens attack the played Unit if still on the field (R174, R350).

use jackioh_engine::effects::{fill_board, forced_attacks, summon};
use jackioh_engine::prelude::*;

pub const ID: &str = "core-060";

/// §7's shared Rush Token, 3/3 with Rush.
const RUSH_TOKEN: &str = "core-t-rush";
/// What it printed before it declared `tokens` (#2657).
const PRINTED_TOKENS: i32 = 2;

#[derive(Clone, Debug)]
struct ResolvedPlay {
    instance_id: String,
    played_as: CardType,
    permanent: bool,
}

/// Whether a token has room: its whole fit (R5966000), or the kept scripts' zone (R5380002, `first_free_zone`).
type Room = fn(&GameState, PlayerId) -> bool;

/// Returns the play when the trap answers this event and `None` when it must stay armed.
fn match_(ctx: &EffectContext, event: &GameEvent, any_cost: bool, room: Room) -> Option<ResolvedPlay> {
    let GameEvent::CardResolved {
        player,
        instance_id,
        permanent,
        cost_paid,
        ..
    } = event
    else {
        return None;
    };
    // The trap's own controller setting it off is no trigger, nor is a card cast on draw (R2179002).
    if *player == ctx.controller || cast_on_draw_event(event) {
        return None;
    }
    if !any_cost && *cost_paid > param(ctx, "costLimit") {
        return None;
    }
    // R430, R5380002: "if you have an empty unit zone" — an empty, unreserved one, Locked or not (R688);
    // R5966000: a GIGA token's four zones.
    if !room(ctx.state, ctx.controller) {
        return None;
    }
    Some(ResolvedPlay {
        instance_id: instance_id.clone(),
        played_as: played_type_of(&*ctx.state, event)?,
        permanent: *permanent,
    })
}

/// Summons the tokens, then, if the played card was a Unit, "they attack it" with only the tokens this trap
/// summoned (`summonedThisScript`). The Unit test reads the play as it counts (`played_type_of`, R783005), so
/// a unit that died in its own resolution still counts and a Unit set by its Cloaked is never attacked; once
/// `permanent` says the card left the field nothing attacks, even if Reborn brought a new body back
/// (`traps.rs` reads the flag again for each trap).
fn tokens_and_attack(ctx: &EffectContext, played: &ResolvedPlay, fill: bool) -> Vec<Effect> {
    let mut tokens: Vec<Effect> = if fill {
        vec![fill_board(json_as(json!({ "defId": RUSH_TOKEN })))]
    } else {
        // R2657006: the declared `tokens`, 2 as printed before #2657 (`param_or`).
        (0..param_or(ctx, "tokens", PRINTED_TOKENS))
            .map(|_| summon(json_as(json!({ "defId": RUSH_TOKEN }))))
            .collect()
    };

    if played.played_as != CardType::Unit || !played.permanent {
        return tokens;
    }
    tokens.push(forced_attacks(json_as(json!({
        "attackers": { "side": "self", "defId": RUSH_TOKEN, "summonedThisScript": true },
        "target": { "instanceId": played.instance_id },
    }))));
    tokens
}

/// The whole condition lives in the `when` predicate (R99, R61); `run` is reached only once the trap fires.
fn honeypot(any_cost: bool, fill: bool, room: Room) -> TriggerDef {
    TriggerDef::new("bear-honeypot", &[GameEventType::CardResolved], move |ctx, event| {
        match match_(ctx, event, any_cost, room) {
            None => vec![],
            Some(played) => tokens_and_attack(ctx, &played, fill),
        }
    })
    .with_when(move |ctx, event| match_(ctx, event, any_cost, room).is_some())
}

/// R662, R430, R5966000: armed while its controller has room for the tokens.
fn condition_met(room: Room) -> ConditionHook {
    condition_hook(move |ctx| {
        ctx.zone == ConditionZone::Field && room(ctx.state, ctx.controller)
    })
}

fn scripts(room: Room) -> CardScripts {
    CardScripts {
        base: Script {
            triggers: vec![honeypot(false, false, room)],
            condition_met: Some(condition_met(room)),
            ..Script::default()
        },
        radiant: Script {
            triggers: vec![honeypot(true, true, room)],
            condition_met: Some(condition_met(room)),
            ..Script::default()
        },
    }
}

/// Both faces summon base tokens, so the room is a base token's.
pub fn script() -> CardScripts {
    scripts(|state, player| summon_lands_for(state, player, RUSH_TOKEN, false))
}

/// R767000: the scripts before issue #5380, waiting while only a Locked unit zone stood empty;
/// `KEPT_SCRIPTS` folds those replays under them.
pub fn script_kept_5380() -> CardScripts {
    scripts(|state, player| first_free_zone(state, player, Row::Units).is_some())
}

/// R767000: the scripts before issue #5966, one entry zone room even for a GIGA token (R5966000).
pub fn script_kept_5966() -> CardScripts {
    scripts(|state, player| first_entry_zone(state, player, Row::Units).is_some())
}

// #60 Bear Honeypot (SPEC §8.3, §10.3, §5.1; R11, R17, R53, R56, R64, R70, R427, R430, R662, R1136000, #41).
#[cfg(test)]
mod tests {
    use crate::js;
    use crate::merged;
    use jackioh_engine::testkit::*;

    use crate::scenario;

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;

    fn armed(radiant: bool) -> Value {
        let mut card = json!({ "def": "core-060", "faceUp": false, "lane": 3 });
        if radiant {
            card["radiant"] = json!(true);
        }
        card
    }

    fn units_of(g: &Scenario, player: PlayerId) -> Vec<String> {
        (1..=5)
            .filter_map(|lane| g.unit(player, lane).map(|unit| unit.def_id))
            .collect()
    }

    fn count_of(g: &Scenario, kind: &str) -> usize {
        g.events()
            .iter()
            .filter(|event| event.event_type().as_str() == kind)
            .count()
    }

    /// p1 needs no hand (not their turn); p2 keeps a spare card so R82 never auto-ends the turn.
    fn spare() -> Value {
        json!({ "hand": ["core-005"], "library": ["core-011", "core-016"] })
    }

    fn face_up_at(g: &Scenario, player: PlayerId, lane: i32) -> Option<bool> {
        g.backrow(player, lane).and_then(|card| card.face_up)
    }

    fn def_at(g: &Scenario, player: PlayerId, lane: i32) -> Option<String> {
        g.unit(player, lane).map(|unit| unit.def_id)
    }

    #[test]
    fn r386_an_upgrade_answers_a_2_cost_play_and_a_degrade_finds_the_limit_at_its_floor_of_1() {
        let mut g = scenario(json!({
            "active": "p2",
            "p1": { "backrow": [armed(false)] },
            "p2": merged(spare(), json!({ "hand": ["core-020", "core-005"] })),
        }));
        assert!(!crate::can_degrade_number(&g, "core-060", "costLimit"));
        assert_eq!(crate::upgrade_number(&mut g, "core-060", "costLimit"), 2);

        g.play("core-020", json!({ "zone": 1 }));

        assert_eq!(count_of(&g, "trapFired"), 1);
    }

    mod base_when_it_fires {
        use super::*;

        #[test]
        fn r56_fires_on_the_opponent_s_1_cost_play_and_summons_2_rush_tokens() {
            let mut g = scenario(json!({
                "active": "p2",
                "p1": { "backrow": [armed(false)] },
                "p2": merged(spare(), json!({ "hand": ["core-015", "core-005"] })),
            }));

            g.play("core-015", json!({ "zone": 1 }));

            g.expect_events(json!(["cardPlayed", "trapFired", "summoned"]));
            assert_eq!(units_of(&g, P1), ["core-t-rush", "core-t-rush"]);
        }

        #[test]
        fn r56_a_2_cost_play_does_not_fire_it_the_trap_stays_armed_and_face_down() {
            let mut g = scenario(json!({
                "active": "p2",
                "p1": { "backrow": [armed(false)] },
                "p2": merged(spare(), json!({ "hand": ["core-020", "core-005"] })),
            }));

            g.play("core-020", json!({ "zone": 1 }));

            assert_eq!(count_of(&g, "trapFired"), 0);
            assert!(units_of(&g, P1).is_empty());
            g.expect_in_zone("core-060", "field");
            assert_eq!(face_up_at(&g, P1, 3), Some(false));
        }

        #[test]
        fn r2179002_a_card_cast_on_draw_is_no_play_so_it_never_sets_it_off() {
            let mut g = scenario(json!({
                "active": "p2",
                "p1": { "backrow": [armed(false)] },
                // #21 Hinder is cast on draw for 0 (§2.4, R58): no play (R2179002), and its Radiant face asks nothing (R431).
                "p2": { "hand": ["core-005"], "library": [{ "def": "core-021", "radiant": true }, "core-011"] },
            }));

            g.start_turn();

            assert!(!g.events().iter().any(|event| event.event_type() == GameEventType::TrapFired));
            assert!(units_of(&g, P1).is_empty());
        }

        #[test]
        fn the_opponent_plays_the_trap_s_own_controller_never_sets_it_off() {
            let mut g = scenario(json!({
                "p1": merged(spare(), json!({ "backrow": [armed(false)], "hand": ["core-011", "core-005"] })),
                "p2": spare(),
            }));

            g.play("core-011", json!({ "zone": 1 }));

            assert_eq!(count_of(&g, "trapFired"), 0);
            g.expect_in_zone("core-060", "field");
        }

        #[test]
        fn s5_1_a_trap_is_consumed_when_it_fires_and_goes_to_its_owner_s_graveyard() {
            let mut g = scenario(json!({
                "active": "p2",
                "p1": { "backrow": [armed(false)] },
                "p2": merged(spare(), json!({ "hand": ["core-005", "core-011"] })),
            }));

            g.play("core-005", json!({}));

            g.expect_events(json!(["trapFired", "enteredGraveyard"]))
                .expect_in_zone("core-060", "graveyard");
            assert_eq!(count_of(&g, "trapFired"), 1);
        }
    }

    mod r430_only_with_an_empty_unit_zone {
        use super::*;

        fn row(except: &[i32]) -> Value {
            Value::Array(
                (1..=5)
                    .filter(|lane| !except.contains(lane))
                    .map(|lane| json!({ "def": "core-019", "lane": lane }))
                    .collect(),
            )
        }

        #[test]
        fn r430_a_full_unit_row_the_1_cost_play_resolves_and_the_trap_neither_fires_nor_is_consumed() {
            let mut g = scenario(json!({
                "active": "p2",
                "p1": { "backrow": [armed(false)], "field": row(&[]) },
                "p2": merged(spare(), json!({ "hand": ["core-015", "core-005"] })),
            }));

            g.play("core-015", json!({ "zone": 1 }));

            assert_eq!(count_of(&g, "trapFired"), 0);
            assert_eq!(count_of(&g, "attackDeclared"), 0);
            g.expect_in_zone("core-060", "field");
            assert_eq!(face_up_at(&g, P1, 3), Some(false));
            assert_eq!(units_of(&g, P2), ["core-015", "core-t-rush"]);
        }

        #[test]
        fn r5380002_an_empty_locked_zone_is_an_empty_unit_zone_so_the_trap_fires_into_it() {
            let mut g = scenario(json!({
                "active": "p2",
                "p1": { "backrow": [armed(true)], "field": row(&[5]) },
                "p2": merged(spare(), json!({ "hand": ["core-006", "core-005"] })),
            }));
            let locked = ZoneSlot { player: P1, row: Row::Units, lane: 5 };
            lock_zone(g.state_mut(), locked);

            g.play("core-006", json!({ "zone": 1 }));

            assert_eq!(count_of(&g, "trapFired"), 1);
            assert_eq!(
                units_of(&g, P1),
                ["core-019", "core-019", "core-019", "core-019", "core-t-rush"]
            );
            assert!(is_locked(g.state(), locked), "the Lock outlasts the token");
        }

        #[test]
        fn r430_r64_a_zone_a_dying_reborn_unit_holds_is_not_an_empty_unit_zone_either() {
            let mut g = scenario(json!({
                "active": "p2",
                "p1": { "backrow": [armed(false)], "field": row(&[5]) },
                "p2": merged(spare(), json!({ "hand": ["core-015", "core-005"] })),
            }));
            g.state_mut().reserved.push(ZoneRef {
                player: P1,
                row: Row::Units,
                lane: 5,
            });

            g.play("core-015", json!({ "zone": 1 }));

            assert_eq!(count_of(&g, "trapFired"), 0);
            g.expect_in_zone("core-060", "field");
        }

        #[test]
        fn r430_r64_one_empty_zone_is_enough_it_fires_the_one_token_that_fits_arrives_and_attacks_the_other_fizzles() {
            let mut g = scenario(json!({
                "active": "p2",
                "p1": { "backrow": [armed(false)], "field": row(&[4]) },
                "p2": merged(spare(), json!({ "hand": ["core-015", "core-005"] })),
            }));

            g.play("core-015", json!({ "zone": 1 }));

            assert_eq!(count_of(&g, "trapFired"), 1);
            assert_eq!(def_at(&g, P1, 4).as_deref(), Some("core-t-rush"));
            assert_eq!(units_of(&g, P1).iter().filter(|def_id| *def_id == "core-t-rush").count(), 1);
            g.expect_in_zone("core-060", "graveyard");
            assert_ne!(def_at(&g, P2, 1).as_deref(), Some("core-015"));
        }

        /// p2's turn with p1's Units in every lane but `except` and the trap set at backrow 3, then FvH #100's
        /// lasting GIGA on p1 (R5700060), so the Units standing keep one zone.
        fn giga_board(radiant: bool, except: &[i32]) -> Scenario {
            let mut g = scenario(json!({
                "active": "p2",
                "p1": { "backrow": [armed(radiant)], "field": row(except) },
                "p2": merged(spare(), json!({ "hand": ["core-005", "core-011"] })),
            }));
            crate::hold_lasting_giga(&mut g, P1);
            g
        }

        #[test]
        fn r5966000_under_the_lasting_giga_with_no_fit_it_stays_set_and_with_one_it_fires_one_giga_token() {
            for radiant in [false, true] {
                let mut g = giga_board(radiant, &[5]);
                g.play("core-005", json!({}));
                assert_eq!(count_of(&g, "trapFired"), 0, "radiant {radiant}");
                g.expect_in_zone("core-060", "field");
                assert_eq!(face_up_at(&g, P1, 3), Some(false), "radiant {radiant}");
                assert!(!units_of(&g, P1).iter().any(|def_id| def_id == "core-t-rush"), "radiant {radiant}");
            }

            let mut g = giga_board(false, &[4, 5]);
            g.play("core-005", json!({}));
            assert_eq!(count_of(&g, "trapFired"), 1);
            let token = g.unit(P1, 4).expect("a token at lane 4");
            assert_eq!(token.def_id, "core-t-rush");
            assert_eq!(token.giga, Some(true));
            let tokens = g
                .events()
                .iter()
                .filter(|event| matches!(event, GameEvent::Summoned { def_id, .. } if def_id == "core-t-rush"))
                .count();
            assert_eq!(tokens, 1, "one token fits; the other finds no room");
            g.expect_in_zone("core-060", "graveyard");
        }

        #[test]
        fn r5966000_r767000_the_script_kept_before_5966_fires_with_one_open_zone() {
            let kept = crate::scripts::core::c060_bear_honeypot::script_kept_5966();
            crate::under_kept("core-060", kept, || {
                let mut g = giga_board(false, &[5]);
                g.play("core-005", json!({}));
                assert_eq!(count_of(&g, "trapFired"), 1);
            });
        }

        #[test]
        fn r430_a_trap_that_waited_fires_on_a_later_play_once_a_zone_is_free() {
            let mut g = scenario(json!({
                "active": "p2",
                "p1": { "backrow": [armed(false)], "field": row(&[]) },
                "p2": merged(spare(), json!({ "hand": ["core-015", "core-016", "core-005", "core-011"], "mana": 10 })),
            }));
            g.play("core-015", json!({ "zone": 1 }));
            assert_eq!(count_of(&g, "trapFired"), 0);

            let menace = g.unit(P1, 2);
            assert!(menace.is_some());
            let menace_id = menace.map(|unit| unit.id).unwrap_or_default();
            g.play("core-016", json!({ "targets": [{ "pick": "instance", "instanceId": menace_id }] }));
            assert_eq!(count_of(&g, "trapFired"), 0);

            // #5 Stockpile (1) now finds the room: the trap fires, one token fits, and a Spell is attacked by nothing.
            g.play("core-005", json!({}));

            assert_eq!(count_of(&g, "trapFired"), 1);
            assert_eq!(def_at(&g, P1, 2).as_deref(), Some("core-t-rush"));
            assert_eq!(count_of(&g, "attackDeclared"), 0);
            g.expect_in_zone("core-060", "graveyard");
        }

        #[test]
        fn r430_the_radiant_face_waits_on_a_full_row_too() {
            let mut g = scenario(json!({
                "active": "p2",
                "p1": { "backrow": [armed(true)], "field": row(&[]) },
                "p2": merged(spare(), json!({ "hand": ["core-020", "core-005"] })),
            }));

            g.play("core-020", json!({ "zone": 1 }));

            assert_eq!(count_of(&g, "trapFired"), 0);
            g.expect_in_zone("core-060", "field");
            assert_eq!(face_up_at(&g, P1, 3), Some(false));
        }
    }

    mod base_r17_s_timing {
        use super::*;

        #[test]
        fn r17_fires_after_the_played_card_has_resolved_so_its_cry_has_already_happened() {
            let mut g = scenario(json!({
                "active": "p2",
                "p1": { "backrow": [armed(false)] },
                // #15 Me and Mr Token is a 1-cost Unit whose Cry summons a Rush Token for ITS controller.
                "p2": merged(spare(), json!({ "hand": ["core-015", "core-005"] })),
            }));

            g.play("core-015", json!({ "zone": 1 }));

            // cardPlayed → Mr Token summoned → its Cry's token summoned → only then trapFired.
            g.expect_events(json!(["cardPlayed", "summoned", "summoned", "trapFired", "summoned"]));
            assert!(units_of(&g, P2).iter().any(|def_id| def_id == "core-t-rush"));
        }

        #[test]
        fn the_engine_cell_the_played_unit_is_on_the_field_when_the_tokens_arrive() {
            let mut g = scenario(json!({
                "active": "p2",
                "p1": { "backrow": [armed(false)] },
                "p2": merged(spare(), json!({ "hand": ["core-015", "core-005"] })),
            }));

            g.play("core-015", json!({ "zone": 1 }));

            g.expect_events(json!(["trapFired", "attackDeclared"]));
        }
    }

    mod base_the_forced_attacks_r53 {
        use super::*;

        #[test]
        fn r53_each_forced_attack_is_its_own_combat_and_the_second_token_does_not_attack_a_dead_target() {
            let mut g = scenario(json!({
                "active": "p2",
                "p1": { "backrow": [armed(false)] },
                "p2": merged(spare(), json!({ "hand": ["core-015", "core-005"] })),
            }));

            g.play("core-015", json!({ "zone": 1 }));

            assert_eq!(count_of(&g, "attackDeclared"), 1);
            g.expect_in_zone("core-015", "graveyard");
            assert_eq!(units_of(&g, P1), ["core-t-rush", "core-t-rush"]);
        }

        /// R783005: a Unit set face-down by its Cloaked is a Trap play: the Radiant face, which answers any
        /// card, fires on it, but no Unit was played, so its tokens attack nothing.
        #[test]
        fn r783005_radiant_fires_on_a_unit_set_face_down_by_its_cloaked_but_attacks_nothing() {
            let mut g = scenario(json!({
                "active": "p2",
                "p1": { "backrow": [armed(true)] },
                "p2": merged(spare(), json!({ "hand": [crate::CLOAKED_UNIT, "core-005"], "mana": 10 })),
            }));

            crate::set_cloaked(&mut g, P2, crate::CLOAKED_UNIT, 1);

            assert_eq!(count_of(&g, "trapFired"), 1);
            assert_eq!(count_of(&g, "attackDeclared"), 0);
            assert_eq!(g.backrow(P2, 1).map(|card| card.def_id).as_deref(), Some(crate::CLOAKED_UNIT));
        }

        #[test]
        fn r53_the_target_still_strikes_back() {
            let mut g = scenario(json!({
                "active": "p2",
                "p1": { "backrow": [armed(false)] },
                "p2": merged(spare(), json!({ "hand": ["core-015", "core-005"] })),
            }));

            g.play("core-015", json!({ "zone": 1 }));

            let first = g.unit(P1, 1);
            let second = g.unit(P1, 2);
            assert!(first.is_some());
            assert!(second.is_some());
            let (Some(first), Some(second)) = (first, second) else {
                return;
            };

            g.expect_stats(&first, json!({ "health": 2, "maxHealth": 3 }));
            g.expect_stats(&second, json!({ "health": 3, "maxHealth": 3 }));
        }

        #[test]
        fn r53_a_forced_attack_spends_no_exertion_and_ignores_summoning_sickness() {
            let mut g = scenario(json!({
                "active": "p2",
                "p1": { "backrow": [armed(false)] },
                "p2": merged(spare(), json!({ "hand": ["core-015", "core-005"] })),
            }));

            g.play("core-015", json!({ "zone": 1 }));

            // The tokens attacked the turn they were summoned (sickness skipped) at no exertion (§4.1).
            let first = g.unit(P1, 1);
            assert_eq!(
                first.map(|unit| js(&unit.exertion)),
                Some(json!({ "attacked": false, "switched": false }))
            );
        }

        #[test]
        fn r53_a_token_that_dies_to_the_strike_back_ceases_to_exist_r11_and_the_run_stops() {
            let mut g = scenario(json!({
                "active": "p2",
                "p1": { "backrow": [armed(false)] },
                // Pointmaster (7/2 First Strike, 2-cost) kills the first token, but only the radiant face reaches it;
                // Tempo Timmy, 1-cost 3/3 First Strike, strikes first and takes nothing back (§4.3).
                "p2": merged(spare(), json!({ "hand": ["core-011", "core-005"] })),
            }));

            g.play("core-011", json!({ "zone": 1 }));

            let survivors = units_of(&g, P1);
            assert_eq!(count_of(&g, "attackDeclared"), 2);
            assert!(survivors.is_empty());
            g.expect_in_zone("core-011", "field")
                .expect_stats("core-011", json!({ "health": 3, "maxHealth": 3 }));
        }

        #[test]
        fn a_played_spell_summons_the_tokens_and_nothing_attacks() {
            let mut g = scenario(json!({
                "active": "p2",
                "p1": { "backrow": [armed(false)] },
                "p2": merged(spare(), json!({ "hand": ["core-005", "core-011"] })),
            }));

            g.play("core-005", json!({}));

            assert_eq!(units_of(&g, P1), ["core-t-rush", "core-t-rush"]);
            assert_eq!(count_of(&g, "attackDeclared"), 0);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn any_card_a_3_cost_play_fires_it() {
            let mut g = scenario(json!({
                "active": "p2",
                "p1": { "backrow": [armed(true)] },
                "p2": merged(spare(), json!({ "hand": ["stand-in (3) Field Spell", "core-005"] })),
            }));

            g.play("stand-in (3) Field Spell", json!({ "zone": 1 }));

            g.expect_events(json!(["cardPlayed", "trapFired", "summoned"]));
            assert_eq!(count_of(&g, "attackDeclared"), 0);
        }

        #[test]
        fn r64_fills_your_board_every_empty_unlocked_unit_zone_left_to_right() {
            let mut g = scenario(json!({
                "active": "p2",
                "p1": { "backrow": [armed(true)] },
                "p2": merged(spare(), json!({ "hand": ["core-006", "core-005"] })),
            }));

            g.play("core-006", json!({ "zone": 1 }));

            assert_eq!(units_of(&g, P1), vec!["core-t-rush"; 5]);
            for lane in [1, 2, 3, 4, 5] {
                assert_eq!(def_at(&g, P1, lane).as_deref(), Some("core-t-rush"));
            }
        }

        #[test]
        fn r64_fills_only_the_empty_zones_leaving_what_is_already_there() {
            let mut g = scenario(json!({
                "active": "p2",
                "p1": { "backrow": [armed(true)], "field": [{ "def": "core-008", "lane": 1 }] },
                "p2": merged(spare(), json!({ "hand": ["core-006", "core-005"] })),
            }));

            g.play("core-006", json!({ "zone": 1 }));

            assert_eq!(
                units_of(&g, P1),
                ["core-008", "core-t-rush", "core-t-rush", "core-t-rush", "core-t-rush"]
            );
        }

        #[test]
        fn r1136000_r430_one_open_zone_sets_it_off_and_the_fill_takes_the_locked_ones_too() {
            let mut g = scenario(json!({
                "active": "p2",
                "p1": { "backrow": [armed(true)] },
                "p2": merged(spare(), json!({ "hand": ["core-006", "core-005"] })),
            }));
            let unit_zone = |lane| ZoneSlot { player: P1, row: Row::Units, lane };
            for lane in 2..=5 {
                lock_zone(g.state_mut(), unit_zone(lane));
            }

            g.play("core-006", json!({ "zone": 1 }));

            assert_eq!(count_of(&g, "trapFired"), 1);
            assert_eq!(units_of(&g, P1), vec!["core-t-rush"; 5]);
            for lane in 2..=5 {
                assert!(is_locked(g.state(), unit_zone(lane)), "lane {lane} stays Locked");
            }
        }

        #[test]
        fn s8_conventions_same_a_played_unit_is_still_attacked_one_combat_at_a_time_r53() {
            let mut g = scenario(json!({
                "active": "p2",
                "p1": { "backrow": [armed(true)] },
                // Big D-fender (2-cost 0/8): R63 makes its 0-attack strike-back no damage instance, so every token survives.
                "p2": merged(spare(), json!({ "hand": ["core-001", "core-005"] })),
            }));

            g.play("core-001", json!({ "zone": 1 }));

            // Combats 1 and 2 leave it at 2 health, combat 3 kills it, and tokens 4 and 5 never attack
            // because the target has left the field (R53's last clause).
            assert_eq!(count_of(&g, "attackDeclared"), 3);
            g.expect_in_zone("core-001", "graveyard");
            assert_eq!(units_of(&g, P1), vec!["core-t-rush"; 5]);
        }

        #[test]
        fn s4_3_first_strike_on_the_target_kills_each_forced_attacker_before_it_lands_its_hit() {
            let mut g = scenario(json!({
                "active": "p2",
                "p1": { "backrow": [armed(true)] },
                // Pointmaster (2-cost 7/1 First Strike): "if D is destroyed here it deals nothing", so all five tokens die.
                "p2": merged(spare(), json!({ "hand": ["core-020", "core-005"] })),
            }));

            g.play("core-020", json!({ "zone": 1 }));

            assert_eq!(count_of(&g, "attackDeclared"), 5);
            assert!(units_of(&g, P1).is_empty());
            g.expect_in_zone("core-020", "field")
                .expect_stats("core-020", json!({ "health": 1, "maxHealth": 1 }));
        }

        #[test]
        fn r56_the_radiant_face_keeps_no_threshold_but_still_only_answers_the_opponent() {
            let mut g = scenario(json!({
                "p1": merged(spare(), json!({ "backrow": [armed(true)], "hand": ["core-006", "core-005"] })),
                "p2": spare(),
            }));

            g.play("core-006", json!({ "zone": 1 }));

            assert_eq!(count_of(&g, "trapFired"), 0);
            g.expect_in_zone("core-060", "field");
        }

        #[test]
        fn s5_1_the_radiant_face_is_still_a_trap_not_a_field_trap_it_is_consumed() {
            let mut g = scenario(json!({
                "active": "p2",
                "p1": { "backrow": [armed(true)] },
                "p2": merged(spare(), json!({ "hand": ["core-006", "core-005"] })),
            }));

            g.play("core-006", json!({ "zone": 1 }));

            g.expect_in_zone("core-060", "graveyard");
        }
    }

    mod glows_while_its_controller_has_an_open_unit_zone_r662_r430 {
        use super::*;

        const VANILLA: &str = "core-008"; // Mr. Vanilla
        const FULL: [&str; 5] = [VANILLA, VANILLA, VANILLA, VANILLA, VANILLA];

        fn face(radiant: bool) -> &'static str {
            if radiant { "radiant" } else { "base" }
        }

        /// R662: with an open zone it glows for its controller only.
        fn glows_with_an_open_zone(radiant: bool) {
            let mut s = scenario(json!({
                "seed": format!("r662-060-{}-on", face(radiant)),
                "active": "p2",
                "p1": { "backrow": [{ "def": "core-060", "radiant": radiant }] },
                "p2": { "hand": [VANILLA, "core-010"] },
            }));
            assert!(backrow_glows(&s, 1, P1));
            assert!(!opponent_sees_glow(&s, 1, P1));

            s.play(VANILLA, json!({}));
            assert!(s.events().iter().any(|event| event.event_type() == GameEventType::TrapFired));
        }

        /// R662: with every unit zone taken it does not glow, and the play leaves it armed (R430).
        fn dark_with_every_zone_taken(radiant: bool) {
            let mut s = scenario(json!({
                "seed": format!("r662-060-{}-off", face(radiant)),
                "active": "p2",
                "p1": { "backrow": [{ "def": "core-060", "radiant": radiant }], "field": FULL },
                "p2": { "hand": [VANILLA, "core-010"] },
            }));
            assert!(!backrow_glows(&s, 1, P1));

            s.play(VANILLA, json!({}));
            assert!(!s.events().iter().any(|event| event.event_type() == GameEventType::TrapFired));
            assert_eq!(s.backrow(P1, 1).map(|card| card.def_id).as_deref(), Some("core-060"));
        }

        #[test]
        fn r5966000_under_the_lasting_giga_with_no_fit_it_does_not_glow() {
            for radiant in [false, true] {
                let mut s = scenario(json!({
                    "seed": format!("r5966000-060-{}", face(radiant)),
                    "active": "p2",
                    "p1": { "backrow": [{ "def": "core-060", "radiant": radiant }], "field": [VANILLA, VANILLA, VANILLA, VANILLA] },
                    "p2": { "hand": [VANILLA, "core-010"] },
                }));
                assert!(backrow_glows(&s, 1, P1), "radiant {radiant}: one open zone is room without it");
                crate::hold_lasting_giga(&mut s, P1);
                assert!(!backrow_glows(&s, 1, P1), "radiant {radiant}");
            }
        }

        #[test]
        fn r662_base_with_an_open_zone_it_glows_for_its_controller_only_and_the_opponent_s_cheap_play_sets_it_off() {
            glows_with_an_open_zone(false);
        }

        #[test]
        fn r662_radiant_with_an_open_zone_it_glows_for_its_controller_only_and_the_opponent_s_cheap_play_sets_it_off() {
            glows_with_an_open_zone(true);
        }

        #[test]
        fn r662_base_with_every_unit_zone_taken_it_does_not_glow_and_the_play_leaves_it_armed_r430() {
            dark_with_every_zone_taken(false);
        }

        #[test]
        fn r662_radiant_with_every_unit_zone_taken_it_does_not_glow_and_the_play_leaves_it_armed_r430() {
            dark_with_every_zone_taken(true);
        }
    }
}
