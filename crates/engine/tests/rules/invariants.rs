//! The fuzz monitor's I7 (`testkit/invariants.rs`): a live game with no prompt open owes no paused
//! sequence, so `work` is empty and `work_cursor` is 0 (§9.3, §10.3, R113). A prompt, the open
//! mulligans (§10.6, R265) or a game over each excuse what is still owed.
//!
//! And its I9 (#1719): each `turnStarted`, `turnEnded`, `turnAutoEnded`, `gameOver` and `manaChanged`
//! an action announces says what the state it left holds. Each `fatigue` is its seat's next fatigue draw
//! at `FATIGUE_DAMAGE` of its count, and each seat's `fatigue_count` moves only with one (§2.4, R3, R315;
//! #1902). Each check is proved by tampering with one payload of a real action's events; the untampered
//! events are clean. And each 1v1 hero's health moves only with a `damage`, `healthLost`, `healed`,
//! `healthSet` or health `swapped` (§10.3, R2201000; #4025), proved on synthetic events and an edited state.
//!
//! And its I17 (#3773): what the state check leaves on a settled state (no unit at 0 health but R69's or
//! R3539003's, no unit in Defense Position that R2179000, R2657000, R3543002 or R1849006 switches out of
//! it, no hero at 0 that can lose, R2201000) and, on every state, no mana or card damage below 0
//! and no `damage` event of 0 or less (§2.3, §4.5, R63).
//!
//! And its I18 (#4111): a plain attack does what the combat forecast its seat was shown said
//! (R3100000, R4111000). Each check is proved by tampering with one payload of a real attack's events;
//! the untampered events are clean, and a step or a board the forecast cannot foretell is not judged.
//!
//! And its I20 (#4478): a field card's stored damage moves only with its `damage` and `healed` events
//! (§4.4, §10.3, R78), proved on synthetic events, edited states, real effects and a planted bump.
//!
//! And its I22 (#4540): every `target` pick is one its source may aim at, no Dormant card (R1839000),
//! no Evasive card in play from a Spell or Field Spell (R4353002), no card Immune to Spells from a Spell
//! (R450). Proved on hand-made random draws (R452's cast, R1200's Mayor), on the record a real random
//! cast and a Mayor's play leave between `before` and `after`, on a listed play or activation retargeted
//! and on an open prompt given one more option; a random pick an effect makes is no targeting.
//!
//! And its I23 (#4609): nothing changes the text of an Immutable card, by the keyword or by Indestructible
//! on a Unit card (§6.1, R23, R386, R4353000): a planted `transformed`, Vanilla, `degraded`, `upgraded` and
//! Fuse-onto each fail on a keyword-Immutable Unit, an Indestructible one and an Indestructible card in a
//! hand, and a record changed with no event fails naming its field; the lawful changes (R4609001 to
//! R4609003), a card Immutable only for part of the step, a Dormant, face-down or Indestructible Field
//! Spell card (R4609000) and the engine's own refusals are clean.

use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;
use jackioh_engine::wire::SwapWhat;

use crate::rules::fixtures::aura_deaths::{aura_board, register_sweeper, stack_on};
use crate::rules::fixtures::catalog::{spell_def, vanilla_deck};
use crate::rules::fixtures::combat::{big_body, cleaver, plain};
use crate::rules::fixtures::combat_reactions::{POOL, register_e6_fixtures};
use crate::rules::fixtures::harness::{act_ok, both, new_game, put, setup_catalog, slot};
use crate::rules::fixtures::stinkyscape_verbs::{WARP, register_stinkyscape_verbs};

/// Past both mulligans, in the main phase of p1's first turn: nothing owed, no prompt open.
fn playing(seed: &str) -> GameState {
    past_mulligans(&new_game(seed, None))
}

/// `game` begun and both mulligans kept whole.
fn past_mulligans(game: &GameState) -> GameState {
    let mut state = begin_game(game).state;
    for player in [P1, P2] {
        let keep: Vec<String> = state.players[player]
            .hand
            .iter()
            .map(|card| card.id.clone())
            .collect();
        let action = Action::new(ActionBody::Mulligan { keep }, player, format!("i7-{player}"));
        let result = reduce(&state, &action);
        assert!(result.error.is_none(), "{:?}", result.error);
        state = result.state;
    }
    state
}

/// A paused sequence nothing will resume: no fixture script has the hook.
fn orphan() -> WorkItem {
    WorkItem {
        id: "w-orphan".to_string(),
        seq: 0,
        owner: P1,
        resume: Resume {
            def_id: "fx-1".to_string(),
            hook: "resume".to_string(),
            step: "orphaned".to_string(),
            radiant: false,
            instance_id: None,
            data: IndexMap::new(),
        },
    }
}

fn orphaned(found: &[String]) -> Vec<&String> {
    found
        .iter()
        .filter(|finding| finding.starts_with("I7 orphaned work"))
        .collect()
}

fn invariant(id: &str, found: Vec<String>) -> Vec<String> {
    found
        .into_iter()
        .filter(|finding| finding.starts_with(id))
        .collect()
}

#[test]
fn i7_a_settled_game_with_no_prompt_open_owes_nothing_and_the_monitor_is_clean() {
    let state = playing("i7-clean");
    assert!(state.pending.is_none() && state.mulligan.is_none() && state.result.is_none());
    assert!(state.work.is_empty());
    assert_eq!(state.work_cursor, 0);
    let mut monitor = create_invariant_monitor(&state);
    assert_eq!(monitor.after(&[], &state), Vec::<String>::new());
}

#[test]
fn i7_a_work_item_left_with_no_prompt_open_is_orphaned_work() {
    let mut state = playing("i7-item");
    state.work.push(orphan());
    let mut monitor = create_invariant_monitor(&state);
    let found = monitor.after(&[], &state);
    let i7 = orphaned(&found);
    assert_eq!(i7.len(), 1, "{found:?}");
    assert!(i7[0].contains("w-orphan"), "{}", i7[0]);
    assert!(i7[0].contains("R113"), "{}", i7[0]);
}

#[test]
fn i7_a_work_cursor_left_off_zero_with_nothing_owed_is_orphaned_work() {
    let mut state = playing("i7-cursor");
    state.work_cursor = 1;
    let mut monitor = create_invariant_monitor(&state);
    let found = monitor.after(&[], &state);
    assert_eq!(orphaned(&found).len(), 1, "{found:?}");
}

#[test]
fn i7_work_owed_behind_an_open_prompt_is_not_orphaned() {
    let begun = begin_game(&new_game("i7-prompt", None)).state;
    // The mulligans are open (§10.6, R265): owed work waits for them.
    let mut mulligan = begun.clone();
    mulligan.work.push(orphan());
    mulligan.work_cursor = 1;
    let mut monitor = create_invariant_monitor(&mulligan);
    assert_eq!(orphaned(&monitor.after(&[], &mulligan)), Vec::<&String>::new());

    // A prompt in `pending` (§10.6): the answer resumes the work.
    let mut prompted = playing("i7-prompt");
    let prompt = begun.mulligan.as_ref().expect("the mulligans are open")[P1]
        .prompt
        .clone();
    prompted.pending = Some(prompt);
    prompted.work.push(orphan());
    prompted.work_cursor = 1;
    let mut monitor = create_invariant_monitor(&prompted);
    assert_eq!(orphaned(&monitor.after(&[], &prompted)), Vec::<&String>::new());
}

#[test]
fn i7_work_a_game_over_left_owed_is_not_orphaned() {
    let mut state = playing("i7-over");
    state.result = Some(GameResult {
        winner: Winner::P1,
        reason: GameOverReason::Concede,
    });
    state.work.push(orphan());
    let mut monitor = create_invariant_monitor(&state);
    assert_eq!(orphaned(&monitor.after(&[], &state)), Vec::<&String>::new());
}

// I11: Unit tokens never persist off the field (§3, §3.2, R11)

#[test]
fn i11_unit_tokens_in_graveyard_exile_or_held_are_flagged_and_a_spell_token_in_graveyard_is_allowed() {
    let mut graveyard = playing("i11-graveyard");
    let token = new_instance(
        &mut graveyard,
        "fx-token-rush",
        P1,
        Zone::Graveyard { player: P1 },
    );
    graveyard.players[P1].graveyard.push(token);
    let found = invariant("I11", create_invariant_monitor(&graveyard).after(&[], &graveyard));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("p1's graveyard"), "{}", found[0]);

    let mut exile = playing("i11-exile");
    let token = new_instance(&mut exile, "fx-token-rush", P2, Zone::Exile { player: P2 });
    exile.players[P2].exile.push(token);
    let found = invariant("I11", create_invariant_monitor(&exile).after(&[], &exile));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("p2's exile"), "{}", found[0]);

    let mut held = playing("i11-held");
    let token = new_instance(&mut held, "fx-token-rush", P1, Zone::Gone { player: P1 });
    held.held = Some(vec![HeldCard {
        holder_id: "i11-holder".to_string(),
        holder_mark: 0,
        to: P1,
        card: token,
        exile_on_release: None,
        at_death: None,
    }]);
    let found = invariant("I11", create_invariant_monitor(&held).after(&[], &held));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("in held"), "{}", found[0]);

    let mut spell = playing("i11-spell-token");
    let mut defs = catalog_override().expect("the fixture catalog").clone();
    let spell_token = spell_def(999, json!({ "token": true, "rarity": "Token" }));
    defs.insert(spell_token.id.clone(), spell_token);
    register_catalog(defs);
    let token = new_instance(&mut spell, "fx-999", P1, Zone::Graveyard { player: P1 });
    spell.players[P1].graveyard.push(token);
    assert_eq!(
        invariant("I11", create_invariant_monitor(&spell).after(&[], &spell)),
        Vec::<String>::new()
    );
}

#[test]
fn i6_a_hook_marker_naming_a_readable_card_s_former_definition_hides_nothing() {
    let mut state = playing("i6-hook-marker");
    // A definition no card p2 reads carries: its one card lies in p1's library.
    let secret = state.players[P1]
        .library
        .iter()
        .map(|card| card.def_id.clone())
        .find(|def| {
            !state.players[P2]
                .hand
                .iter()
                .chain(&state.players[P2].library)
                .any(|card| &card.def_id == def)
        })
        .expect("a p1 library card p2 holds no copy of");
    // A face-up Unit both seats read, whose hook began while it was `secret` (a Fuse or a Transform has
    // since given it another definition): its marker is the only event in the window naming it (R2783000).
    let public = put(&mut state, "fx-30", slot(P1, Row::Units, 1), json!({}));
    assert_ne!(public.def_id, secret);
    state.applied.push(AppliedAction {
        nonce: "i6-hook-marker".to_string(),
        events: vec![GameEvent::HookResolving {
            source_id: public.id.clone(),
            def_id: secret.clone(),
            controller: P1,
            hook: HookKind::Cry,
            hidden_from: None,
        }],
    });
    let view = view_for(&state, P2);
    assert!(
        serde_json::to_string(&view.events)
            .expect("events serialize")
            .contains(&secret),
        "the marker reaches p2 naming {secret}"
    );
    let legal = legal_actions(&state, P2);
    assert_eq!(
        invariant("I6", hidden_information_violations(&state, P2, &view, &legal)),
        Vec::<String>::new()
    );
}

// I12: a switch and an attack share exertion unless the Unit has Deft (§4.1, R49, R636)

fn exertion_state(seed: &str, attacker_def: &str) -> (GameState, String, String) {
    let mut state = playing(seed);
    let attacker = put(&mut state, attacker_def, slot(P1, Row::Units, 1), json!({}));
    let defender = put(&mut state, "fx-21", slot(P2, Row::Units, 1), json!({}));
    (state, attacker.id, defender.id)
}

/// Give `def_id` an `afterAttack` hook that does not refresh exertion. I2/I12 must treat its kill
/// credit as speculative until the settled state proves a refresh happened.
fn register_no_refresh_after_attack(def_id: &str) {
    let mut scripts = registered_scripts().clone();
    scripts.insert(
        def_id.to_string(),
        both(Script {
            after_attack: Some(hook(|_ctx| vec![])),
            ..Script::default()
        }),
    );
    register_scripts(scripts);
}

/// Give `def_id` the `afterAttack` refresh whose settled exertion I12 is allowed to observe.
fn register_refresh_after_attack(def_id: &str) {
    let mut scripts = registered_scripts().clone();
    scripts.insert(
        def_id.to_string(),
        both(Script {
            after_attack: Some(hook(|_ctx| {
                vec![effects::may_attack_again(json_as(
                    json!({ "target": { "of": "self" } }),
                ))]
            })),
            ..Script::default()
        }),
    );
    register_scripts(scripts);
}

fn forced_attack(attacker_id: &str, target_id: &str) -> GameEvent {
    GameEvent::AttackDeclared {
        attacker_id: attacker_id.to_string(),
        target_id: target_id.to_string(),
        forced: true,
        instead_of: None,
    }
}

fn destroyed_by(instance_id: &str, killer_id: &str) -> GameEvent {
    GameEvent::Destroyed {
        instance_id: instance_id.to_string(),
        def_id: "fx-21".to_string(),
        owner: P2,
        controller: P2,
        attack: 1,
        max_health: 1,
        killer_id: Some(killer_id.to_string()),
        radiant: None,
        animated: None,
        died_as: None,
        via: None,
    }
}

#[test]
fn i12_a_non_deft_unit_that_switched_cannot_declare_an_attack_but_deft_can() {
    for (seed, attacker_def, violates) in [
        ("i12-plain", "fx-1", true),
        ("i12-deft", "cb-deft-duelist", false),
    ] {
        let (state, attacker_id, defender_id) = exertion_state(seed, attacker_def);
        let mut monitor = create_invariant_monitor(&state);
        let switch = ActionBody::SwitchPosition {
            instance_id: attacker_id.clone(),
        };
        let _ = monitor.before(&state, P1, &switch);
        assert_eq!(
            invariant(
                "I12",
                monitor.after(
                    &[GameEvent::PositionSwitched {
                        instance_id: attacker_id.clone(),
                        position: Position::Def,
                    }],
                    &state,
                ),
            ),
            Vec::<String>::new()
        );

        let attack = ActionBody::Attack {
            attacker_id: attacker_id.clone(),
            target_id: defender_id.clone(),
        };
        let _ = monitor.before(&state, P1, &attack);
        let found = invariant(
            "I12",
            monitor.after(
                &[GameEvent::AttackDeclared {
                    attacker_id,
                    target_id: defender_id,
                    forced: false,
                    instead_of: None,
                }],
                &state,
            ),
        );
        assert_eq!(found.len(), usize::from(violates), "{found:?}");
        if violates {
            assert!(found[0].starts_with("I12 attack after switch"), "{}", found[0]);
            assert!(found[0].contains("fx-1"), "{}", found[0]);
        }
    }
}

#[test]
fn i12_a_windfury_unit_that_attacked_once_cannot_switch() {
    let (state, attacker_id, defender_id) = exertion_state("i12-windfury", "cb-windfurier");
    let mut monitor = create_invariant_monitor(&state);
    let attack = ActionBody::Attack {
        attacker_id: attacker_id.clone(),
        target_id: defender_id.clone(),
    };
    let _ = monitor.before(&state, P1, &attack);
    assert_eq!(
        invariant(
            "I12",
            monitor.after(
                &[GameEvent::AttackDeclared {
                    attacker_id: attacker_id.clone(),
                    target_id: defender_id,
                    forced: false,
                    instead_of: None,
                }],
                &state,
            ),
        ),
        Vec::<String>::new()
    );

    let switch = ActionBody::SwitchPosition {
        instance_id: attacker_id.clone(),
    };
    let _ = monitor.before(&state, P1, &switch);
    let found = invariant(
        "I12",
        monitor.after(
            &[GameEvent::PositionSwitched {
                instance_id: attacker_id,
                position: Position::Def,
            }],
            &state,
        ),
    );
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].starts_with("I12 switch after attack"), "{}", found[0]);
    assert!(found[0].contains("R636"), "{}", found[0]);
}

#[test]
fn i12_effect_switches_and_forced_attacks_spend_nothing() {
    let (state, attacker_id, defender_id) = exertion_state("i12-effects", "fx-1");
    let mut monitor = create_invariant_monitor(&state);
    let switch = ActionBody::SwitchPosition {
        instance_id: attacker_id.clone(),
    };
    let _ = monitor.before(&state, P1, &switch);
    assert_eq!(
        invariant(
            "I12",
            monitor.after(
                &[
                    GameEvent::PositionSwitched {
                        instance_id: attacker_id.clone(),
                        position: Position::Def,
                    },
                    // R20: a later effect in the reduction switches it back without another spend.
                    GameEvent::PositionSwitched {
                        instance_id: attacker_id.clone(),
                        position: Position::Atk,
                    },
                ],
                &state,
            ),
        ),
        Vec::<String>::new()
    );

    let _ = monitor.before(&state, P1, &ActionBody::EndTurn);
    assert_eq!(
        invariant(
            "I12",
            monitor.after(
                &[GameEvent::AttackDeclared {
                    attacker_id,
                    target_id: defender_id,
                    forced: true,
                    instead_of: None,
                }],
                &state,
            ),
        ),
        Vec::<String>::new()
    );
}

#[test]
fn i12_a_forced_kill_that_refreshes_nothing_does_not_forget_a_spent_switch() {
    let (mut state, attacker_id, defender_id) = exertion_state("i12-forced-no-refresh", "fx-1");
    register_no_refresh_after_attack("fx-1");
    let mut monitor = create_invariant_monitor(&state);
    let switch = ActionBody::SwitchPosition {
        instance_id: attacker_id.clone(),
    };
    let _ = monitor.before(&state, P1, &switch);
    let _ = monitor.after(
        &[GameEvent::PositionSwitched {
            instance_id: attacker_id.clone(),
            position: Position::Def,
        }],
        &state,
    );
    find_instance_mut(&mut state, &attacker_id)
        .expect("the attacker")
        .exertion
        .switched = true;

    let _ = monitor.before(&state, P1, &ActionBody::EndTurn);
    assert_eq!(
        invariant(
            "I12",
            monitor.after(
                &[
                    forced_attack(&attacker_id, &defender_id),
                    destroyed_by(&defender_id, &attacker_id),
                    // R53: another forced attack does not consume the speculative refresh.
                    forced_attack(&attacker_id, "hero-p2"),
                ],
                &state,
            ),
        ),
        Vec::<String>::new()
    );

    let attack = ActionBody::Attack {
        attacker_id: attacker_id.clone(),
        target_id: "hero-p2".to_string(),
    };
    let _ = monitor.before(&state, P1, &attack);
    let found = invariant(
        "I12",
        monitor.after(
            &[GameEvent::AttackDeclared {
                attacker_id,
                target_id: "hero-p2".to_string(),
                forced: false,
                instead_of: None,
            }],
            &state,
        ),
    );
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].starts_with("I12 attack after switch"), "{}", found[0]);
}

#[test]
fn i12_a_declaration_after_a_noop_kill_hook_does_not_erase_a_spent_switch() {
    let (mut state, attacker_id, defender_id) = exertion_state("i12-noop-refresh", "fx-1");
    register_no_refresh_after_attack("fx-1");
    let mut monitor = create_invariant_monitor(&state);
    let switch = ActionBody::SwitchPosition {
        instance_id: attacker_id.clone(),
    };
    let _ = monitor.before(&state, P1, &switch);
    let _ = monitor.after(
        &[GameEvent::PositionSwitched {
            instance_id: attacker_id.clone(),
            position: Position::Def,
        }],
        &state,
    );
    let exertion = &mut find_instance_mut(&mut state, &attacker_id)
        .expect("the attacker")
        .exertion;
    exertion.attacked = true;
    exertion.switched = true;

    let _ = monitor.before(&state, P1, &ActionBody::EndTurn);
    let found = invariant(
        "I12",
        monitor.after(
            &[
                forced_attack(&attacker_id, &defender_id),
                destroyed_by(&defender_id, &attacker_id),
                GameEvent::AttackDeclared {
                    attacker_id,
                    target_id: "hero-p2".to_string(),
                    forced: false,
                    instead_of: None,
                },
            ],
            &state,
        ),
    );
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].starts_with("I12 attack after switch"), "{}", found[0]);
}

#[test]
fn i12_a_confirmed_refresh_used_by_an_r1202_substitute_is_clean() {
    let (mut state, declarer_id, defender_id) = exertion_state("i12-r1202-refresh", "fx-1");
    let substitute = put(&mut state, "fx-2", slot(P1, Row::Units, 2), json!({}));
    register_refresh_after_attack("fx-1");
    let mut monitor = create_invariant_monitor(&state);
    let switch = ActionBody::SwitchPosition {
        instance_id: declarer_id.clone(),
    };
    let _ = monitor.before(&state, P1, &switch);
    let _ = monitor.after(
        &[GameEvent::PositionSwitched {
            instance_id: declarer_id.clone(),
            position: Position::Def,
        }],
        &state,
    );

    // The forced kill's `mayAttackAgain` reset both halves before the later declared attack spent
    // only the attack half. R1202 emits the physical substitute as `attacker_id` and the Unit whose
    // exertion was spent as `instead_of`.
    let exertion = &mut find_instance_mut(&mut state, &declarer_id)
        .expect("the declarer")
        .exertion;
    exertion.attacked = true;
    exertion.switched = false;
    let _ = monitor.before(&state, P1, &ActionBody::EndTurn);
    let found = invariant(
        "I12",
        monitor.after(
            &[
                forced_attack(&declarer_id, &defender_id),
                destroyed_by(&defender_id, &declarer_id),
                GameEvent::AttackDeclared {
                    attacker_id: substitute.id,
                    target_id: "hero-p2".to_string(),
                    forced: false,
                    instead_of: Some(declarer_id),
                },
            ],
            &state,
        ),
    );
    assert_eq!(found, Vec::<String>::new());
}

// I9: what an action announces is what it left (#1719)

/// The I9 findings of a monitor started on `start` and fed one action's `events`, which left `state`.
fn wire_findings(start: &GameState, events: &[GameEvent], state: &GameState) -> Vec<String> {
    create_invariant_monitor(start)
        .after(events, state)
        .into_iter()
        .filter(|finding| finding.starts_with("I9"))
        .collect()
}

/// `events`, each one `tamper` returns a replacement for replaced by it.
fn tampered(events: &[GameEvent], tamper: impl Fn(&GameEvent) -> Option<GameEvent>) -> Vec<GameEvent> {
    events
        .iter()
        .map(|event| tamper(event).unwrap_or_else(|| event.clone()))
        .collect()
}

/// p1 ends their first turn: `turnEnded` (p1, 1), then `turnStarted` (p2, 2) and p2's refresh to 1/1.
fn ended(seed: &str) -> (GameState, ReduceResult) {
    let start = playing(seed);
    let result = reduce(&start, &Action::new(ActionBody::EndTurn, P1, "i9-end"));
    assert!(result.error.is_none(), "{:?}", result.error);
    (start, result)
}

#[test]
fn i9_an_end_turn_s_announcements_are_the_state_it_left() {
    let (start, result) = ended("i9-clean");
    assert_eq!(
        wire_findings(&start, &result.events, &result.state),
        Vec::<String>::new()
    );
}

#[test]
fn i9_a_turn_started_that_names_another_turn_or_player_than_the_state_holds_is_flagged() {
    let (start, result) = ended("i9-turn-started");
    let (turn, active) = (result.state.turn, result.state.active);
    for (player, turn) in [(active, turn + 1), (opponent_of(active), turn)] {
        let events = tampered(&result.events, |event| match event {
            GameEvent::TurnStarted { extra, .. } => Some(GameEvent::TurnStarted {
                player,
                turn,
                extra: *extra,
            }),
            _ => None,
        });
        let found = wire_findings(&start, &events, &result.state);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].starts_with("I9 wrong turn start"), "{}", found[0]);
    }
}

#[test]
fn i9_a_turn_ended_that_names_another_turn_or_player_than_the_one_under_way_is_flagged() {
    let (start, result) = ended("i9-turn-ended");
    for (player, turn) in [(P1, start.turn + 1), (P2, start.turn)] {
        let events = tampered(&result.events, |event| match event {
            GameEvent::TurnEnded { unspent_mana, .. } => Some(GameEvent::TurnEnded {
                player,
                turn,
                unspent_mana: *unspent_mana,
            }),
            _ => None,
        });
        let found = wire_findings(&start, &events, &result.state);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].starts_with("I9 wrong turn end"), "{}", found[0]);
    }
}

#[test]
fn i9_a_turn_auto_ended_that_names_another_turn_or_player_than_the_one_under_way_is_flagged() {
    let state = playing("i9-auto-ended");
    let clean = [GameEvent::TurnAutoEnded {
        player: P1,
        turn: state.turn,
    }];
    assert_eq!(wire_findings(&state, &clean, &state), Vec::<String>::new());
    for (player, turn) in [(P1, state.turn + 1), (P2, state.turn)] {
        let found = wire_findings(&state, &[GameEvent::TurnAutoEnded { player, turn }], &state);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].starts_with("I9 wrong turn end"), "{}", found[0]);
    }
}

#[test]
fn i9_a_seat_s_last_mana_changed_that_is_not_its_mana_is_flagged() {
    let (start, result) = ended("i9-mana");
    let mana = result.state.players[P2].mana;
    for (current, max) in [(mana.current + 1, mana.max), (mana.current, mana.max + 1)] {
        let events = tampered(&result.events, |event| match event {
            GameEvent::ManaChanged { player: P2, .. } => Some(GameEvent::ManaChanged {
                player: P2,
                current,
                max,
            }),
            _ => None,
        });
        let found = wire_findings(&start, &events, &result.state);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].starts_with("I9 wrong mana"), "{}", found[0]);
    }
}

#[test]
fn i9_a_game_over_that_is_not_the_result_is_flagged() {
    let start = playing("i9-game-over");
    let result = reduce(&start, &Action::new(ActionBody::Concede, P1, "i9-concede"));
    assert!(result.error.is_none(), "{:?}", result.error);
    assert_eq!(
        result.state.result,
        Some(GameResult {
            winner: Winner::P2,
            reason: GameOverReason::Concede
        })
    );
    assert_eq!(
        wire_findings(&start, &result.events, &result.state),
        Vec::<String>::new()
    );
    for (winner, reason) in [
        (Winner::P1, GameOverReason::Concede),
        (Winner::P2, GameOverReason::HeroDeath),
    ] {
        let events = tampered(&result.events, |event| match event {
            GameEvent::GameOver { .. } => Some(GameEvent::GameOver { winner, reason }),
            _ => None,
        });
        let found = wire_findings(&start, &events, &result.state);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].starts_with("I9 wrong game over"), "{}", found[0]);
    }
}

// I9: each fatigue draw is the seat's next, at its damage (#1902)

/// p1 ends their first turn into p2's draw from an empty library, p2 having taken `taken` fatigue
/// draws before it: one `fatigue` for p2's draw `taken + 1` (§2.4, R3, R315).
fn fatigued(seed: &str, taken: i32) -> (GameState, ReduceResult) {
    let mut start = playing(seed);
    start.players[P2].library.clear();
    start.players[P2].fatigue_count = taken;
    let result = reduce(&start, &Action::new(ActionBody::EndTurn, P1, "i9-fatigue"));
    assert!(result.error.is_none(), "{:?}", result.error);
    (start, result)
}

fn fatigue(player: PlayerId, count: i32, amount: i32) -> GameEvent {
    GameEvent::Fatigue {
        player,
        count,
        amount,
    }
}

#[test]
fn i9_a_fatigue_draw_s_announcement_is_the_seat_s_next_count_at_its_damage() {
    let (start, result) = fatigued("i9-fatigue", 2);
    let announced: Vec<&GameEvent> = result
        .events
        .iter()
        .filter(|event| matches!(event, GameEvent::Fatigue { .. }))
        .collect();
    assert_eq!(announced, vec![&fatigue(P2, 3, FATIGUE_DAMAGE(3))]);
    assert_eq!(result.state.players[P2].fatigue_count, 3);
    assert_eq!(
        wire_findings(&start, &result.events, &result.state),
        Vec::<String>::new()
    );
}

#[test]
fn i9_a_fatigue_that_repeats_or_skips_a_count_is_flagged() {
    let (start, result) = fatigued("i9-fatigue-count", 2);
    for count in [2, 4] {
        let events = tampered(&result.events, |event| match event {
            GameEvent::Fatigue { player, .. } => Some(fatigue(*player, count, FATIGUE_DAMAGE(count))),
            _ => None,
        });
        let found = wire_findings(&start, &events, &result.state);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].starts_with("I9 wrong fatigue count"), "{}", found[0]);
    }
}

#[test]
fn i9_a_fatigue_whose_amount_is_not_fatigue_damage_of_its_count_is_flagged() {
    let (start, result) = fatigued("i9-fatigue-damage", 2);
    for amount in [FATIGUE_DAMAGE(3) - 1, FATIGUE_DAMAGE(3) + 1] {
        let events = tampered(&result.events, |event| match event {
            GameEvent::Fatigue { player, count, .. } => Some(fatigue(*player, *count, amount)),
            _ => None,
        });
        let found = wire_findings(&start, &events, &result.state);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].starts_with("I9 wrong fatigue damage"), "{}", found[0]);
    }
}

#[test]
fn i9_a_fatigue_count_that_moves_without_its_event_or_an_event_without_its_move_is_flagged() {
    let (start, result) = fatigued("i9-fatigue-silent", 2);
    let unannounced: Vec<GameEvent> = result
        .events
        .iter()
        .filter(|event| !matches!(event, GameEvent::Fatigue { .. }))
        .cloned()
        .collect();
    let mut unmoved = result.state.clone();
    unmoved.players[P2].fatigue_count -= 1;
    let mut other = result.state.clone();
    other.players[P1].fatigue_count += 1;
    for (events, state, seat) in [
        (&unannounced, &result.state, P2),
        (&result.events, &unmoved, P2),
        (&result.events, &other, P1),
    ] {
        let found = wire_findings(&start, events, state);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].starts_with(&format!("I9 silent fatigue: {seat}")),
            "{}",
            found[0]
        );
    }
}

#[test]
fn i9_a_hard_seat_s_two_fatigue_draws_in_one_turn_are_its_next_two() {
    // R183: a Hard seat's start-of-turn draws are two fatigue steps from an empty library, N and then
    // N + 1, inside p1's one endTurn (handicap.rs's fatigue case, through the reducer and the monitor).
    setup_catalog();
    let mut start = past_mulligans(&create_game(&CreateGameOptions {
        seed: "i9-fatigue-hard".to_string(),
        decks: (
            vanilla_deck(DECK_SIZE, 1),
            vanilla_deck(AI_DIFFICULTY.hard.deck_size, 1),
        ),
        handicaps: Some(PerPlayerOpt {
            p1: None,
            p2: Some(AI_DIFFICULTY.hard),
        }),
        ..CreateGameOptions::default()
    }));
    assert_eq!(start.active, P1);
    start.players[P2].library.clear();
    start.players[P2].fatigue_count = 2;
    let result = reduce(&start, &Action::new(ActionBody::EndTurn, P1, "i9-fatigue-hard"));
    assert!(result.error.is_none(), "{:?}", result.error);
    let announced: Vec<&GameEvent> = result
        .events
        .iter()
        .filter(|event| matches!(event, GameEvent::Fatigue { .. }))
        .collect();
    assert_eq!(
        announced,
        vec![
            &fatigue(P2, 3, FATIGUE_DAMAGE(3)),
            &fatigue(P2, 4, FATIGUE_DAMAGE(4))
        ]
    );
    assert_eq!(result.state.players[P2].fatigue_count, 4);
    assert_eq!(
        wire_findings(&start, &result.events, &result.state),
        Vec::<String>::new()
    );
}

#[test]
fn i9_each_seat_counts_its_own_fatigue_draws_on_from_the_last_within_one_action() {
    // Two seats' fatigue draws in one action, interleaved, are each counted on from that seat's last.
    let start = playing("i9-fatigue-two");
    let mut state = start.clone();
    state.players[P1].fatigue_count = 2;
    state.players[P2].fatigue_count = 1;
    let events = [
        fatigue(P1, 1, FATIGUE_DAMAGE(1)),
        fatigue(P2, 1, FATIGUE_DAMAGE(1)),
        fatigue(P1, 2, FATIGUE_DAMAGE(2)),
    ];
    assert_eq!(wire_findings(&start, &events, &state), Vec::<String>::new());
}

#[test]
fn i9_a_glitch_reset_starts_the_fatigue_count_again() {
    let i9 = |found: Vec<String>| -> Vec<String> {
        found
            .into_iter()
            .filter(|finding| finding.starts_with("I9"))
            .collect()
    };
    let mut late = playing("i9-fatigue-reset");
    late.players[P1].fatigue_count = 3;
    let mut monitor = create_invariant_monitor(&late);
    // R676: the reset deals a new game, whose counts start at 0.
    let mut reset = playing("i9-fatigue-reset");
    reset.resets = Some(late.resets.unwrap_or(0) + 1);
    assert_eq!(reset.players[P1].fatigue_count, 0);
    assert_eq!(i9(monitor.after(&[], &reset)), Vec::<String>::new());
    // The new game's first fatigue draw is draw 1: the shadow started again.
    let mut next = reset.clone();
    next.players[P1].fatigue_count = 1;
    assert_eq!(
        i9(monitor.after(&[fatigue(P1, 1, FATIGUE_DAMAGE(1))], &next)),
        Vec::<String>::new()
    );
    // The control: with `resets` unmoved, the same drop to 0 is a silent move.
    let found = i9(create_invariant_monitor(&late).after(&[], &playing("i9-fatigue-reset")));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].starts_with("I9 silent fatigue"), "{}", found[0]);
}

fn hero_health_findings(start: &GameState, events: &[GameEvent], state: &GameState) -> Vec<String> {
    create_invariant_monitor(start)
        .after(events, state)
        .into_iter()
        .filter(|finding| finding.starts_with("I9 silent hero health"))
        .collect()
}

fn hero_damage(seat: PlayerId, amount: i32) -> GameEvent {
    GameEvent::Damage {
        source_id: None,
        target_id: format!("hero-{seat}"),
        amount,
        combat: false,
        absorbed: 0,
        via: None,
    }
}

fn hero_healed(target_id: &str, amount: i32) -> GameEvent {
    GameEvent::Healed {
        target_id: target_id.to_string(),
        amount,
        via: None,
    }
}

/// A started game with p1 at 30 and p2 at 20.
fn health_start(seed: &str) -> GameState {
    let mut start = playing(seed);
    start.players[P1].hero.health = 30;
    start.players[P2].hero.health = 20;
    start
}

#[test]
fn i9_a_hero_s_damage_heal_set_and_health_swap_with_their_events_are_clean() {
    let start = health_start("i9-health-clean");
    let none = Vec::<String>::new();

    let mut hit = start.clone();
    hit.players[P1].hero.health = 25;
    assert_eq!(hero_health_findings(&start, &[hero_damage(P1, 5)], &hit), none);

    let mut healed = hit.clone();
    healed.players[P1].hero.health = 28;
    assert_eq!(
        hero_health_findings(&hit, &[hero_healed("hero-p1", 3)], &healed),
        none
    );

    let mut set = start.clone();
    set.players[P2].hero.health = 7;
    let set_event = GameEvent::HealthSet {
        player: P2,
        health: 7,
        source_id: None,
    };
    assert_eq!(hero_health_findings(&start, &[set_event], &set), none);

    let mut lost = start.clone();
    lost.players[P2].hero.health = 17;
    let lost_event = GameEvent::HealthLost {
        player: P2,
        amount: 3,
    };
    assert_eq!(hero_health_findings(&start, &[lost_event], &lost), none);

    let mut swapped = start.clone();
    swapped.players[P1].hero.health = 20;
    swapped.players[P2].hero.health = 30;
    let swap_event = GameEvent::Swapped {
        what: SwapWhat::Health,
    };
    assert_eq!(hero_health_findings(&start, &[swap_event], &swapped), none);
}

#[test]
fn i9_a_hero_s_health_that_moves_without_its_event_or_an_event_without_its_move_is_flagged() {
    let start = health_start("i9-health-silent");
    let only_one = |found: Vec<String>, prefix: &str| {
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].starts_with(prefix), "{}", found[0]);
    };

    let mut drop = start.clone();
    drop.players[P1].hero.health -= 1;
    only_one(
        hero_health_findings(&start, &[], &drop),
        "I9 silent hero health: p1",
    );

    let mut rise = start.clone();
    rise.players[P2].hero.health += 1;
    only_one(
        hero_health_findings(&start, &[], &rise),
        "I9 silent hero health: p2",
    );

    only_one(
        hero_health_findings(&start, &[hero_damage(P1, 5)], &start),
        "I9 silent hero health: p1",
    );

    let mut wrong = start.clone();
    wrong.players[P1].hero.health -= 4;
    only_one(
        hero_health_findings(&start, &[hero_damage(P1, 5)], &wrong),
        "I9 silent hero health: p1",
    );

    // A unit's heal names a unit, not a hero: it moves no tally.
    assert_eq!(
        hero_health_findings(&start, &[hero_healed("fx-1", 4)], &start),
        Vec::<String>::new()
    );

    // One silent move is one finding: the tally then follows the state.
    let mut monitor = create_invariant_monitor(&start);
    let count = |found: Vec<String>| {
        found
            .iter()
            .filter(|finding| finding.starts_with("I9 silent hero health"))
            .count()
    };
    assert_eq!(count(monitor.after(&[], &drop)), 1);
    assert_eq!(count(monitor.after(&[], &drop)), 0);
}

#[test]
fn i9_a_floored_hero_s_hit_past_its_floor_reads_the_floor() {
    let mut start = health_start("i9-health-floor");
    start.players[P1].handicap = Some(TUTORIAL_HUMAN);
    let floor = TUTORIAL_HERO_FLOOR;
    let mut at_floor = start.clone();
    at_floor.players[P1].hero.health = floor;
    assert_eq!(
        hero_health_findings(&start, &[hero_damage(P1, 40)], &at_floor),
        Vec::<String>::new()
    );
    let mut below = start.clone();
    below.players[P1].hero.health = floor - 1;
    assert_eq!(
        hero_health_findings(&start, &[hero_damage(P1, 40)], &below).len(),
        1
    );
}

#[test]
fn i9_a_glitch_reset_starts_the_hero_health_tally_again() {
    let mut late = playing("i9-health-reset");
    late.players[P1].hero.health = 12;
    let mut monitor = create_invariant_monitor(&late);
    // R676: the reset deals a new game, whose heroes start whole.
    let mut reset = playing("i9-health-reset");
    reset.players[P1].hero.health = 30;
    reset.resets = Some(late.resets.unwrap_or(0) + 1);
    let health = |found: Vec<String>| -> Vec<String> {
        found
            .into_iter()
            .filter(|finding| finding.starts_with("I9 silent hero health"))
            .collect()
    };
    assert_eq!(health(monitor.after(&[], &reset)), Vec::<String>::new());
    let mut next = reset.clone();
    next.players[P1].hero.health = 25;
    assert_eq!(
        health(monitor.after(&[hero_damage(P1, 5)], &next)),
        Vec::<String>::new()
    );
    // The control: with `resets` unmoved, the same jump to 30 is a silent move.
    let mut jumped = late.clone();
    jumped.players[P1].hero.health = 30;
    let found = health(create_invariant_monitor(&late).after(&[], &jumped));
    assert_eq!(found.len(), 1, "{found:?}");
}

// I16: a card's own record agrees with the pile that holds it (§3.2, R78, R766)
fn i16(state: &GameState) -> Vec<String> {
    invariant("I16", create_invariant_monitor(state).after(&[], state))
}

/// The one finding, naming `id` and citing each of `cites`.
fn only(found: &[String], id: &str, cites: &[&str]) {
    assert_eq!(found.len(), 1, "{found:?}");
    for want in std::iter::once(id).chain(cites.iter().copied()) {
        assert!(found[0].contains(want), "{}", found[0]);
    }
}

#[test]
fn i16_a_game_with_cards_in_every_pile_and_on_both_boards_is_clean() {
    let mut state = playing("i16-clean");
    put(&mut state, "fx-1", slot(P1, Row::Units, 1), json!({}));
    put(&mut state, "fx-21", slot(P2, Row::Units, 2), json!({}));
    let dead = new_instance(&mut state, "fx-2", P1, Zone::Graveyard { player: P1 });
    state.players[P1].graveyard.push(dead);
    let gone = new_instance(&mut state, "fx-22", P2, Zone::Exile { player: P2 });
    state.players[P2].exile.push(gone);
    assert_eq!(i16(&state), Vec::<String>::new());
}

#[test]
fn i16_a_hand_card_whose_zone_says_graveyard_is_one_zone_drift() {
    let mut state = playing("i16-zone");
    state.players[P1].hand[0].zone = Zone::Graveyard { player: P1 };
    let id = state.players[P1].hand[0].id.clone();
    only(&i16(&state), &id, &["zone drift", "p1's hand", "§3.2"]);
}

#[test]
fn i16_a_field_card_controlled_from_the_other_seat_is_one_controller_drift() {
    let mut state = playing("i16-controller");
    let unit = put(&mut state, "fx-1", slot(P1, Row::Units, 1), json!({}));
    find_instance_mut(&mut state, &unit.id)
        .expect("the unit")
        .controller = P2;
    only(&i16(&state), &unit.id, &["controller drift", "§3.2"]);
}

#[test]
fn i16_a_graveyard_card_with_two_damage_is_one_field_state_leftover() {
    let mut state = playing("i16-damage");
    let mut dead = new_instance(&mut state, "fx-2", P1, Zone::Graveyard { player: P1 });
    dead.damage = 2;
    let id = dead.id.clone();
    state.players[P1].graveyard.push(dead);
    only(&i16(&state), &id, &["R78", "damage", "p1's graveyard"]);
}

#[test]
fn i16_a_graveyard_card_with_a_cost_mod_of_minus_one_is_one_kept_price() {
    let mut state = playing("i16-price");
    let mut dead = new_instance(&mut state, "fx-2", P1, Zone::Graveyard { player: P1 });
    dead.cost_mod = -1;
    let id = dead.id.clone();
    state.players[P1].graveyard.push(dead);
    only(&i16(&state), &id, &["R766", "costMod"]);
}

#[test]
fn i16_a_hand_card_holding_buffs_and_a_cost_mod_is_clean_but_not_one_holding_position() {
    let mut state = playing("i16-hand");
    // A Buff lands on a hand card and rides it onto the field (B5 E38); a price change stays there (R386).
    state.players[P1].hand[0].buffs = AttackHealth { attack: 2, health: 1 };
    state.players[P1].hand[0].cost_mod = -1;
    assert_eq!(i16(&state), Vec::<String>::new());
    state.players[P1].hand[1].position = Some(Position::Atk);
    let id = state.players[P1].hand[1].id.clone();
    only(&i16(&state), &id, &["R78", "position"]);
}

#[test]
fn i16_a_hand_or_library_copy_may_carry_stats_and_armor_overrides_but_a_graveyard_card_may_not() {
    let mut state = playing("i16-overrides");
    // A copy carries its source's overrides into a hand or a library (R57, R1242, R2198001).
    let overrides = |card: &mut CardInstance| {
        card.stats_override = Some(AttackHealth { attack: 7, health: 7 });
        card.armor_override = Some(3);
    };
    overrides(&mut state.players[P1].hand[0]);
    overrides(&mut state.players[P2].library[0]);
    assert_eq!(i16(&state), Vec::<String>::new());
    let mut dead = new_instance(&mut state, "fx-2", P1, Zone::Graveyard { player: P1 });
    dead.stats_override = Some(AttackHealth { attack: 7, health: 7 });
    let id = dead.id.clone();
    state.players[P1].graveyard.push(dead);
    only(&i16(&state), &id, &["R78", "statsOverride"]);
}

/// R3566004: a card that evolved in its graveyard keeps its Evolve's buff, keywords and stat line there,
/// for its Flashback play; damage it could only have brought from the field is still a leftover (R78).
#[test]
fn r3566004_i16_a_card_evolved_in_its_graveyard_keeps_what_its_evolve_gave() {
    let mut state = playing("i16-evolved");
    let mut cheese = new_instance(&mut state, "fx-2", P1, Zone::Graveyard { player: P1 });
    cheese.evolved = Some(true);
    cheese.buffs = AttackHealth { attack: 5, health: 5 };
    cheese.granted_keywords = vec![json_as(json!({ "kind": "Flashback" }))];
    cheese.stats_override = Some(AttackHealth { attack: 0, health: 0 });
    let id = cheese.id.clone();
    state.players[P1].graveyard.push(cheese);
    assert_eq!(i16(&state), Vec::<String>::new());
    let held = state.players[P1].graveyard.last_mut().expect("the card");
    held.damage = 2;
    only(&i16(&state), &id, &["R78", "damage"]);
}

/// R3920000: a card that evolved in a graveyard or an exile pile and goes on to a hand or a library leaves
/// its Evolve behind, so what arrives is the printed card and I16 finds nothing (handicapped fuzz seed 2788:
/// S+ #6.2 Stinky Cheese, evolved in the graveyard, back in the hand by TG #55 Reminisce).
#[test]
fn r3920000_a_card_evolved_in_a_pile_reaches_a_hand_or_a_library_as_its_printed_card() {
    for from in [ZoneName::Graveyard, ZoneName::Exile] {
        for to in [OffFieldZone::Hand, OffFieldZone::Library] {
            let mut state = playing("r3920000");
            let pile = if from == ZoneName::Graveyard {
                Zone::Graveyard { player: P1 }
            } else {
                Zone::Exile { player: P1 }
            };
            let mut cheese = new_instance(&mut state, "fx-2", P1, pile);
            cheese.evolved = Some(true);
            cheese.buffs = AttackHealth { attack: 5, health: 5 };
            cheese.granted_keywords = vec![json_as(json!({ "kind": "Flashback" }))];
            cheese.stats_override = Some(AttackHealth { attack: 0, health: 0 });
            if from == ZoneName::Graveyard {
                state.players[P1].graveyard.push(cheese.clone());
            } else {
                state.players[P1].exile.push(cheese.clone());
            }
            move_to_zone(&mut state, &mut cheese, to, MoveToZoneOptions::default());
            let arrived = find_instance(&state, &cheese.id).expect("the card");
            let at = format!("{from:?} to {to:?}");
            assert_eq!(arrived.zone.z(), to.zone_name(), "{at}");
            assert_eq!(arrived.evolved, None, "{at}");
            assert_eq!(arrived.buffs, AttackHealth { attack: 0, health: 0 }, "{at}");
            assert!(arrived.granted_keywords.is_empty(), "{at}");
            assert_eq!(arrived.stats_override, None, "{at}");
            assert_eq!(i16(&state), Vec::<String>::new(), "{at}");
        }
    }
}

/// One field of R78's reset, given to a card.
type Give = fn(&mut CardInstance);

/// R78's reset clears these too (R3546000, R3554003, R3554007, R3536000), so a hand card holds none of them.
#[test]
fn i16_a_hand_card_holding_giga_a_half_a_damage_chain_or_evolved_is_one_leftover_each() {
    let cases: [(&str, Give); 5] = [
        ("giga", |card| card.giga = Some(true)),
        ("half", |card| card.half = Some(Half::Left)),
        ("sharedChain", |card| card.shared_chain = Some(1)),
        ("splitChain", |card| card.split_chain = Some(1)),
        ("evolved", |card| card.evolved = Some(true)),
    ];
    for (name, give) in cases {
        let mut state = playing("i16-missed");
        give(&mut state.players[P1].hand[0]);
        let id = state.players[P1].hand[0].id.clone();
        let found = i16(&state);
        only(&found, &id, &["R78", "p1's hand"]);
        assert!(
            found[0].contains(&format!("still holds {name} on turn")),
            "{}",
            found[0]
        );
    }
}

/// R3548001: a card drawn while Woozy is up is stamped before it reaches the hand and may carry the stamp
/// into a library, where nothing reads it; R78's reset takes it as the card leaves the field or reaches a
/// graveyard or an exile pile.
#[test]
fn i16_a_hand_or_library_card_may_hold_a_woozy_stamp_but_a_graveyard_or_exile_card_may_not() {
    let stamp = WoozyStamp {
        player: P1,
        level: 2,
        turn: 1,
    };
    let mut state = playing("i16-woozy");
    state.players[P1].hand[0].woozy = Some(stamp);
    state.players[P2].library[0].woozy = Some(stamp);
    assert_eq!(i16(&state), Vec::<String>::new());
    for zone in [Zone::Graveyard { player: P1 }, Zone::Exile { player: P1 }] {
        let mut state = playing("i16-woozy-gone");
        let mut gone = new_instance(&mut state, "fx-2", P1, zone.clone());
        gone.woozy = Some(stamp);
        let id = gone.id.clone();
        match zone {
            Zone::Graveyard { .. } => state.players[P1].graveyard.push(gone),
            _ => state.players[P1].exile.push(gone),
        }
        let found = i16(&state);
        only(&found, &id, &["R78"]);
        assert!(found[0].contains("still holds tipsy on turn"), "{}", found[0]);
    }
}

/// What R78's reset changes and a card off the field may keep in every pile: `memory` (a hand's R1841003
/// `tributeLowered`, a graveyard's R429 `@returnPrice`) and a spent Brittle count, which the reset alone drops.
#[test]
fn i16_a_card_off_the_field_may_keep_its_memory_and_a_spent_brittle_count() {
    let mut state = playing("i16-kept");
    let mut dead = new_instance(&mut state, "fx-2", P1, Zone::Graveyard { player: P1 });
    dead.memory.insert("@returnPrice".to_string(), json!(2));
    dead.brittle = Some(BrittleCounter {
        count: 0,
        since: 1,
        printed: None,
    });
    state.players[P1].graveyard.push(dead);
    let hand = &mut state.players[P2].hand[0];
    hand.memory.insert("tributeLowered".to_string(), json!(1));
    hand.brittle = Some(BrittleCounter {
        count: 0,
        since: 1,
        printed: None,
    });
    assert_eq!(i16(&state), Vec::<String>::new());
}

#[test]
fn i16_a_library_card_owned_by_the_other_seat_is_one_owner_drift() {
    let mut state = playing("i16-owner");
    state.players[P1].library[0].owner = P2;
    let id = state.players[P1].library[0].id.clone();
    only(&i16(&state), &id, &["owner drift", "R747"]);
}

// I17: the state check ran and the numbers are in range (§2.3, §4.4, §4.5, R63, R69, R2201000)
fn i17(state: &GameState, events: &[GameEvent]) -> Vec<String> {
    invariant("I17", create_invariant_monitor(state).after(events, state))
}

/// p1's first main phase with a 2/2 `fx-1` in p1's unit zone 1 holding `taken` damage, and its id.
fn hurt(seed: &str, taken: i32) -> (GameState, String) {
    let mut state = playing(seed);
    let unit = put(&mut state, "fx-1", slot(P1, Row::Units, 1), json!({}));
    find_instance_mut(&mut state, &unit.id).expect("the unit").damage = taken;
    (state, unit.id)
}

/// p1's mulligan prompt left open in `pending` (§10.6), as I7's test opens one.
fn open_prompt(state: &mut GameState, seed: &str) {
    let begun = begin_game(&new_game(seed, None)).state;
    state.pending = Some(
        begun.mulligan.as_ref().expect("the mulligans are open")[P1]
            .prompt
            .clone(),
    );
}

fn damage_event(target_id: &str, amount: i32) -> GameEvent {
    json_as(json!({
        "type": "damage",
        "sourceId": null,
        "targetId": target_id,
        "amount": amount,
        "combat": false,
    }))
}

#[test]
fn i17_a_settled_board_with_a_hurt_unit_no_mana_left_and_a_hit_of_1_is_clean() {
    let (mut state, _) = hurt("i17-clean", 1);
    state.players[P1].mana.current = 0;
    assert_eq!(i17(&state, &[damage_event("hero-p2", 1)]), Vec::<String>::new());
    // A real action's state and events.
    let (_, result) = ended("i17-clean");
    assert_eq!(i17(&result.state, &result.events), Vec::<String>::new());
}

#[test]
fn i17_a_unit_at_0_health_or_less_on_a_settled_board_is_one_dead_unit_left_standing() {
    for taken in [2, 3] {
        let (state, id) = hurt("i17-dead", taken);
        only(&i17(&state, &[]), &id, &["dead unit left standing", "§4.5"]);
    }
}

#[test]
fn i17_an_indestructible_unit_at_0_health_stands_while_its_max_health_is_above_0() {
    let (mut state, id) = hurt("i17-indestructible", 2);
    find_instance_mut(&mut state, &id)
        .expect("the unit")
        .granted_keywords = vec![json_as::<Keyword>(json!({ "kind": "Indestructible" }))];
    assert_eq!(i17(&state, &[]), Vec::<String>::new());
    // R69: at max health 0 even an Indestructible unit dies.
    find_instance_mut(&mut state, &id).expect("the unit").buffs = AttackHealth {
        attack: 0,
        health: -2,
    };
    only(&i17(&state, &[]), &id, &["dead unit left standing", "R69"]);
}

/// R3539003: no health judges a Dormant card, so a 0/0 hull stands on a settled board.
#[test]
fn i17_a_dormant_unit_at_0_health_stands() {
    let (mut state, id) = hurt("i17-dormant", 2);
    find_instance_mut(&mut state, &id).expect("the unit").slumber = Some(Slumber { turns: None });
    assert_eq!(i17(&state, &[]), Vec::<String>::new());
    find_instance_mut(&mut state, &id).expect("the unit").slumber = None;
    only(&i17(&state, &[]), &id, &["dead unit left standing"]);
}

#[test]
fn i17_a_dead_unit_waits_for_an_open_prompt_the_mulligans_and_a_game_over() {
    // A prompt in `pending` (§10.6): the state check runs once it is answered.
    let (mut prompted, _) = hurt("i17-wait", 2);
    open_prompt(&mut prompted, "i17-wait");
    assert_eq!(i17(&prompted, &[]), Vec::<String>::new());

    // The mulligans are open (§10.6, R265).
    let mut mulligan = begin_game(&new_game("i17-wait", None)).state;
    assert!(mulligan.mulligan.is_some());
    let unit = put(&mut mulligan, "fx-1", slot(P1, Row::Units, 1), json!({}));
    find_instance_mut(&mut mulligan, &unit.id)
        .expect("the unit")
        .damage = 2;
    assert_eq!(i17(&mulligan, &[]), Vec::<String>::new());

    // A game over (§2.5): nothing is checked after it.
    let (mut over, _) = hurt("i17-wait", 2);
    over.result = Some(GameResult {
        winner: Winner::P1,
        reason: GameOverReason::Concede,
    });
    assert_eq!(i17(&over, &[]), Vec::<String>::new());
}

#[test]
fn i17_a_hero_at_0_that_can_lose_is_one_live_hero_and_a_floored_one_is_not() {
    let mut state = playing("i17-hero");
    state.players[P2].hero.health = 0;
    only(&i17(&state, &[]), "p2's hero", &["live hero at 0", "R2201000"]);

    // R2201000: a seat held at a floor cannot lose.
    state.players[P2].handicap = Some(TUTORIAL_HUMAN);
    assert!(!state::can_lose(&state, P2));
    for health in [TUTORIAL_HERO_FLOOR, 0] {
        state.players[P2].hero.health = health;
        assert_eq!(i17(&state, &[]), Vec::<String>::new());
    }

    // A prompt in `pending`: the hero check waits for it, as the dead-unit check does.
    let mut prompted = playing("i17-hero");
    prompted.players[P1].hero.health = 0;
    open_prompt(&mut prompted, "i17-hero");
    assert_eq!(i17(&prompted, &[]), Vec::<String>::new());
}

#[test]
fn i17_mana_below_0_and_a_card_with_negative_damage_are_flagged_on_every_state() {
    let mut state = playing("i17-mana");
    let mana = state.players[P1].mana;
    state.players[P1].mana.current = -1;
    only(&i17(&state, &[]), "p1", &["negative mana", "§2.3"]);
    state.players[P1].mana = mana;
    state.players[P1].mana.max = -1;
    only(&i17(&state, &[]), "p1", &["negative mana", "§2.3"]);
    state.players[P1].mana = mana;
    // Behind an open prompt too: no step may leave mana below 0.
    state.players[P2].mana.current = -1;
    open_prompt(&mut state, "i17-mana");
    only(&i17(&state, &[]), "p2", &["negative mana"]);

    // A 2/2 holding damage -1 is at 3 health: only the damage is wrong.
    let (state, id) = hurt("i17-damage", -1);
    only(&i17(&state, &[]), &id, &["negative damage", "§4.4"]);
}

#[test]
fn i17_a_damage_event_of_0_or_less_is_one_empty_damage() {
    let state = playing("i17-event");
    for amount in [0, -1] {
        only(
            &i17(&state, &[damage_event("hero-p2", amount)]),
            "hero-p2",
            &["empty damage", "R63"],
        );
    }
}

/// `hurt`'s unit, unhurt, standing in Defense Position, granted `keyword` when one is named.
fn defending(seed: &str, keyword: Option<&str>) -> (GameState, String) {
    let (mut state, id) = hurt(seed, 0);
    let unit = find_instance_mut(&mut state, &id).expect("the unit");
    unit.position = Some(Position::Def);
    if let Some(kind) = keyword {
        unit.granted_keywords = vec![json_as::<Keyword>(json!({ "kind": kind }))];
    }
    (state, id)
}

#[test]
fn i17_an_indestructible_can_t_defend_or_evasive_unit_in_defense_on_a_settled_board_is_one_forbidden_defense()
{
    for (kind, rule) in [
        ("Indestructible", "R2179000"),
        ("Can't Defend", "R2657000"),
        ("Evasive", "R3543002"),
    ] {
        let (state, id) = defending("i17-defense", Some(kind));
        only(&i17(&state, &[]), &id, &["forbidden Defense", rule]);
    }
}

#[test]
fn i17_a_unit_in_defense_while_an_aura_bars_it_is_one_forbidden_defense() {
    let (mut state, id) = defending("i17-defense-warp", None);
    // After `playing`: registering re-runs `setup_catalog`, and adds the Warp fixture to it.
    register_stinkyscape_verbs();
    put(&mut state, WARP, slot(P1, Row::Backrow, 1), json!({}));
    only(&i17(&state, &[]), &id, &["forbidden Defense", "R1849006"]);
}

#[test]
fn i17_a_unit_in_defense_that_may_stand_there_or_waits_for_an_open_prompt_is_clean() {
    let (state, _) = defending("i17-defense-clean", None);
    assert_eq!(i17(&state, &[]), Vec::<String>::new());
    let (mut prompted, _) = defending("i17-defense-prompt", Some("Indestructible"));
    open_prompt(&mut prompted, "i17-defense-prompt");
    assert_eq!(i17(&prompted, &[]), Vec::<String>::new());
}

// I18: a plain attack does what its seat's forecast said (R3100000, R4111000; #4111)

/// p1's main phase on turn 4, a 3/3 in p1's lane 1 facing a 5/10 in p2's: the forecast is dealt 3,
/// taken 5, no kill and the attacker falls. R345: p1's turn stays open after the attack, or R82 would
/// end it inside the step.
fn i18_board(seed: &str) -> (GameState, String, String) {
    let mut state = new_game(seed, None);
    state.turn = 4;
    state.active = P1;
    state.phase = Phase::Main;
    state.players[P1].auto_end_turn = Some(false);
    let attacker = put(&mut state, &plain.id, slot(P1, Row::Units, 1), json!({}));
    let defender = put(&mut state, &big_body.id, slot(P2, Row::Units, 1), json!({}));
    (state, attacker.id, defender.id)
}

/// A monitor that saw p1 choose `attacker` on `target` on `state`, and the reducer's attack.
fn i18_attack(state: &GameState, attacker: &str, target: &str) -> (InvariantMonitor, ReduceResult) {
    let mut monitor = create_invariant_monitor(state);
    let action = ActionBody::Attack {
        attacker_id: attacker.to_string(),
        target_id: target.to_string(),
    };
    monitor.before(state, P1, &action);
    let result = act_ok(
        state,
        json!({ "type": "attack", "playerId": "p1", "attackerId": attacker, "targetId": target }),
    );
    (monitor, result)
}

/// `events` with each `damage` into `target` one more than it was.
fn drifted(events: &[GameEvent], target: &str) -> Vec<GameEvent> {
    tampered(events, |event| match event {
        GameEvent::Damage {
            source_id,
            target_id,
            amount,
            combat,
            absorbed,
            via,
        } if target_id == target => Some(GameEvent::Damage {
            source_id: source_id.clone(),
            target_id: target_id.clone(),
            amount: amount + 1,
            combat: *combat,
            absorbed: *absorbed,
            via: *via,
        }),
        _ => None,
    })
}

fn i18(monitor: &mut InvariantMonitor, events: &[GameEvent], state: &GameState) -> Vec<String> {
    invariant("I18", monitor.after(events, state))
}

#[test]
fn r4111000_i18_an_attack_that_did_what_its_forecast_said_is_clean_and_counted() {
    let (state, attacker, defender) = i18_board("r4111000-i18-clean");
    let (mut monitor, result) = i18_attack(&state, &attacker, &defender);
    assert_eq!(
        i18(&mut monitor, &result.events, &result.state),
        Vec::<String>::new()
    );
    assert_eq!(monitor.forecast_judged(), 1);
}

/// R5238001: a unit of the other side in a secret grant's disguise reads to the seat as it is shown, not as
/// it is, so an attack on it is judged by no forecast: one that drifted from it is no finding, and none is
/// counted. A disguise of the attacker's own side is the truth to its seat, and its attack is judged.
#[test]
fn r5238001_i18_judges_no_attack_on_a_disguised_unit_of_the_other_side() {
    let (mut state, attacker, defender) = i18_board("r5238001-i18-disguise");
    find_instance_mut(&mut state, &defender)
        .expect("the defender")
        .shown_to_opponent = Some(vec![Keyword::Fragile]);
    let (mut monitor, result) = i18_attack(&state, &attacker, &defender);
    assert_eq!(
        i18(&mut monitor, &drifted(&result.events, &defender), &result.state),
        Vec::<String>::new()
    );
    assert_eq!(monitor.forecast_judged(), 0);

    let (mut own, attacker, defender) = i18_board("r5238001-i18-own-disguise");
    find_instance_mut(&mut own, &attacker)
        .expect("the attacker")
        .shown_to_opponent = Some(vec![Keyword::Fragile]);
    let (mut monitor, result) = i18_attack(&own, &attacker, &defender);
    assert_eq!(
        i18(&mut monitor, &result.events, &result.state),
        Vec::<String>::new()
    );
    assert_eq!(monitor.forecast_judged(), 1);
}

#[test]
fn r4111000_i18_a_hit_one_off_the_forecast_names_both_cards_the_turn_and_both_sets_of_numbers() {
    let (state, attacker, defender) = i18_board("r4111000-i18-drift");
    let (mut monitor, result) = i18_attack(&state, &attacker, &defender);
    let found = i18(&mut monitor, &drifted(&result.events, &defender), &result.state);
    assert_eq!(found.len(), 1, "{found:?}");
    let finding = &found[0];
    assert!(finding.starts_with("I18 forecast drift: "), "{finding}");
    for part in [
        attacker.as_str(),
        "cb-plain",
        "Plain Body (combat fixture)",
        defender.as_str(),
        "cb-big-body",
        "Big Body (combat fixture)",
        "on turn 4",
        "was forecast dealt 3, taken 5, no kill, attacker falls, no shield pop but did dealt 4, taken 5, \
         no kill, attacker falls, no shield pop",
        "(R3100000)",
    ] {
        assert!(finding.contains(part), "{part:?} in {finding}");
    }
}

#[test]
fn r4111000_i18_a_strike_back_or_a_shield_the_forecast_did_not_foretell_is_drift() {
    let (state, attacker, defender) = i18_board("r4111000-i18-back");
    let (mut monitor, result) = i18_attack(&state, &attacker, &defender);
    let found = i18(
        &mut monitor,
        &tampered(&result.events, |event| match event {
            GameEvent::Damage {
                source_id,
                target_id,
                combat,
                absorbed,
                via,
                ..
            } if *target_id == attacker => Some(GameEvent::Damage {
                source_id: source_id.clone(),
                target_id: target_id.clone(),
                amount: 4,
                combat: *combat,
                absorbed: *absorbed,
                via: *via,
            }),
            _ => None,
        }),
        &result.state,
    );
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("but did dealt 3, taken 4,"), "{}", found[0]);

    let (mut monitor, result) = i18_attack(&state, &attacker, &defender);
    let mut popped = result.events.clone();
    popped.push(GameEvent::DivineShieldLost {
        instance_id: defender.clone(),
    });
    let found = i18(&mut monitor, &popped, &result.state);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].ends_with("pops the shield (R3100000)"), "{}", found[0]);
}

#[test]
fn r4111000_i18_a_step_that_ran_a_hook_met_a_trap_or_a_redirect_or_ended_the_turn_is_not_judged() {
    let (state, attacker, defender) = i18_board("r4111000-i18-skipped");
    let declared = |forced: bool, instead_of: Option<String>| GameEvent::AttackDeclared {
        attacker_id: attacker.clone(),
        target_id: defender.clone(),
        forced,
        instead_of,
    };
    let appended: Vec<(&str, GameEvent)> = vec![
        (
            "a hook ran (R2783000)",
            GameEvent::HookResolving {
                source_id: defender.clone(),
                def_id: big_body.id.clone(),
                controller: P2,
                hook: HookKind::Whenever,
                hidden_from: None,
            },
        ),
        (
            "a trap fired (R3477000)",
            GameEvent::TrapFired {
                instance_id: "x-trap".to_string(),
                def_id: "fx-trap".to_string(),
                controller: P2,
                row: Row::Backrow,
                lane: 1,
                again: None,
                attacker_id: None,
            },
        ),
        (
            "the attack was called off",
            GameEvent::AttackCancelled {
                attacker_id: attacker.clone(),
                target_id: defender.clone(),
                by_instance_id: "x-trap".to_string(),
            },
        ),
        (
            "a hit was redirected (§4.4 step 4a)",
            GameEvent::Redirected {
                what: RedirectWhat::Damage,
                from_id: defender.clone(),
                to_id: "hero-p2".to_string(),
                by_instance_id: None,
            },
        ),
        (
            "the turn ended (R82)",
            GameEvent::TurnAutoEnded { player: P1, turn: 4 },
        ),
        ("a second declaration", declared(false, None)),
    ];
    for (why, event) in appended {
        let (mut monitor, result) = i18_attack(&state, &attacker, &defender);
        let mut events = drifted(&result.events, &defender);
        events.push(event);
        assert_eq!(
            i18(&mut monitor, &events, &result.state),
            Vec::<String>::new(),
            "{why}"
        );
        assert_eq!(monitor.forecast_judged(), 0, "{why}");
    }

    let declarations: Vec<(&str, GameEvent)> = vec![
        ("a forced attack (R53)", declared(true, None)),
        (
            "a substitute's attack (R1202)",
            declared(false, Some("x-windfast".to_string())),
        ),
    ];
    for (why, replacement) in declarations {
        let (mut monitor, result) = i18_attack(&state, &attacker, &defender);
        let events = tampered(&drifted(&result.events, &defender), |event| {
            matches!(event, GameEvent::AttackDeclared { .. }).then(|| replacement.clone())
        });
        assert_eq!(
            i18(&mut monitor, &events, &result.state),
            Vec::<String>::new(),
            "{why}"
        );
        assert_eq!(monitor.forecast_judged(), 0, "{why}");
    }

    let (mut monitor, result) = i18_attack(&state, &attacker, &defender);
    let mut prompted = result.state.clone();
    open_prompt(&mut prompted, "r4111000-i18-prompt");
    let events = drifted(&result.events, &defender);
    assert_eq!(
        i18(&mut monitor, &events, &prompted),
        Vec::<String>::new(),
        "an answer is still to come (R3477000)"
    );
    assert_eq!(monitor.forecast_judged(), 0);
}

/// `script` registered for `def_id`, over the scripts already registered.
fn register_i18_script(def_id: &str, script: Script) {
    let mut scripts = registered_scripts().clone();
    scripts.insert(def_id.to_string(), both(script));
    register_scripts(scripts);
}

#[test]
fn r4111000_i18_an_attack_the_forecast_cannot_see_from_the_board_is_not_judged() {
    let unjudged = |state: &GameState, attacker: &str, defender: &str, why: &str| {
        let (mut monitor, result) = i18_attack(state, attacker, defender);
        let events = drifted(&result.events, defender);
        assert_eq!(
            i18(&mut monitor, &events, &result.state),
            Vec::<String>::new(),
            "{why}"
        );
        assert_eq!(monitor.forecast_judged(), 0, "{why}");
    };

    let (mut state, attacker, defender) = i18_board("r4111000-i18-split");
    find_instance_mut(&mut state, &attacker)
        .expect("on the field")
        .split_chain = Some(1);
    unjudged(&state, &attacker, &defender, "a split damage chain (R3554007)");

    let (mut state, attacker, defender) = i18_board("r4111000-i18-shared");
    find_instance_mut(&mut state, &defender)
        .expect("on the field")
        .shared_chain = Some(1);
    unjudged(&state, &attacker, &defender, "a shared damage chain (R3554007)");

    let (state, attacker, defender) = i18_board("r4111000-i18-when-attacks");
    register_i18_script(
        &plain.id,
        Script {
            when_attacks: Some(hook(|_ctx| vec![])),
            ..Script::default()
        },
    );
    unjudged(&state, &attacker, &defender, "When this attacks (R2285000)");

    let (state, attacker, defender) = i18_board("r4111000-i18-reflects");
    register_i18_script(
        &big_body.id,
        Script {
            static_flags: Some(StaticFlags {
                reflects_to_attacker: Some(true),
                ..StaticFlags::default()
            }),
            ..Script::default()
        },
    );
    unjudged(
        &state,
        &attacker,
        &defender,
        "a reflection onto the attacker (R1849003)",
    );
}

/// R4221000 (fuzz seed 9561), R5453000: a "would die" replacement that answers the death check after the
/// combat (§4.5 step 1) does so with no `trapFired` or `hookResolving`, and the forecast projects none, so
/// the engine reports it ran: here the attacker, foretold to fall, flickers home instead.
#[test]
fn r4221000_i18_an_attack_a_would_die_replacement_can_answer_is_not_judged() {
    let (state, attacker, defender) = i18_board("r4221000-i18-would-die");
    register_i18_script(
        &plain.id,
        Script {
            replacements: vec![ReplacementDef {
                id: "step".into(),
                on: ReplacementMoment::WouldDie,
                where_: None,
                when: None,
                instead: json_as(json!({ "flicker": "yours" })),
                then: None,
                by: None,
            }],
            ..Script::default()
        },
    );
    let (mut monitor, result) = i18_attack(&state, &attacker, &defender);
    assert!(
        result.events.iter().any(|event| matches!(
            event,
            GameEvent::Flickered { instance_id, .. } if *instance_id == attacker
        )),
        "the attacker flickered instead of dying"
    );
    let played = PlayedAttack::read(&result.events, &result.state, &attacker, &defender, &[]);
    assert!(played.survives, "{played}");
    assert_eq!(
        i18(&mut monitor, &result.events, &result.state),
        Vec::<String>::new()
    );
    assert_eq!(monitor.forecast_judged(), 0);
}

/// R4984000 (the fused pair stinkyscapeplus-160+classic-088), R5453000: a permanent with a "When …, Tribute
/// this" (Classic #88 Siphon Squad's "When your opponent has no Units", R403) whose condition the combat's
/// deaths make hold is sacrificed at the state check after the combat, which the forecast does not model
/// (R4379000), and the engine reports the Tribute, so I18 does not judge the attack; with no such text, the
/// same attack is judged.
#[test]
fn r4984000_i18_an_attack_beside_a_tribute_condition_is_not_judged() {
    let (state, attacker, defender) = i18_board("r4984000-i18-tribute-when");
    let (judged, found) = judged_drift(&state, &attacker, &defender);
    assert_eq!(judged, 1, "the plain attack is judged");
    assert!(
        found.iter().any(|finding| finding.contains("I18 forecast drift")),
        "{found:?}"
    );

    let (state, attacker, defender) = i18_board("r4984000-i18-tribute-when");
    register_i18_script(
        &big_body.id,
        Script {
            tribute_when: Some(read_hook(|args| {
                active_units_of(args.state, opponent_of(args.self_.controller)).is_empty()
            })),
            ..Script::default()
        },
    );
    assert_eq!(
        judged_drift(&state, &attacker, &defender),
        (0, Vec::new()),
        "a Tribute condition on the target"
    );
}

/// R4604010 (fuzz seed 13680), R5453000: a "lethal hit" replacement (Classic #52 Final Gambit fused onto a
/// Unit, which stays on the field) that cancels the blow bringing its hero to 0, then heals and draws, does
/// so with no `trapFired` or `hookResolving`, which the forecast does not project, and the engine reports
/// it answered, so I18 does not judge the attack; with no such replacement, the same attack is judged.
#[test]
fn r4604010_i18_an_attack_a_lethal_hit_replacement_answers_is_not_judged() {
    let (state, attacker, defender) = i18_board("r4604010-i18-lethal-hit");
    let (judged, found) = judged_drift(&state, &attacker, &defender);
    assert_eq!(judged, 1, "the plain attack is judged");
    assert!(
        found.iter().any(|finding| finding.contains("I18 forecast drift")),
        "{found:?}"
    );

    let (state, attacker, target, _) = i18_aimed(
        "r4604010-i18-lethal-hit",
        Aim::LethalHero,
        Holder::Defender,
        gambit_script(),
    );
    assert_eq!(
        judged_drift(&state, &attacker, &target),
        (0, Vec::new()),
        "a lethal-hit replacement on the defending side cancels the blow"
    );
}

/// I18 on `attacker`'s attack on `defender`, its `damage` into the defender drifted one more than the
/// forecast: how many attacks it judged, and what it found.
fn judged_drift(state: &GameState, attacker: &str, defender: &str) -> (usize, Vec<String>) {
    let (mut monitor, result) = i18_attack(state, attacker, defender);
    let events = drifted(&result.events, defender);
    let found = i18(&mut monitor, &events, &result.state);
    (monitor.forecast_judged(), found)
}

// R5453000: I18 skips an attack because the engine reports an attack hook, a "would die" or "lethal hit"
// replacement or a Tribute ran in it, not because one is on the field.

/// What p1's 3/3 aims at on `i18_aimed`'s board.
#[derive(Clone, Copy)]
enum Aim {
    /// p2's 5/10, which strikes back and kills it.
    Unit,
    /// p2's hero, at full health.
    Hero,
    /// p2's hero at 3 health, so the 3/3's blow is lethal (§4.4 step 4a).
    LethalHero,
}

/// Which side's Unit `i18_aimed` gives the script.
#[derive(Clone, Copy)]
enum Holder {
    /// p1's 3/3 (`plain`).
    Attacker,
    /// p2's 5/10 (`big_body`).
    Defender,
}

/// `i18_board` with `script` on `holder`'s Unit, registered after `new_game` has reset the registry: the
/// state, the attacker, the target `aim` names and the holder.
fn i18_aimed(seed: &str, aim: Aim, holder: Holder, script: Script) -> (GameState, String, String, String) {
    let (mut state, attacker, defender) = i18_board(seed);
    let (def_id, holder_id) = match holder {
        Holder::Attacker => (&plain.id, attacker.clone()),
        Holder::Defender => (&big_body.id, defender.clone()),
    };
    register_i18_script(def_id, script);
    let target = match aim {
        Aim::Unit => defender,
        Aim::Hero => "hero-p2".to_string(),
        Aim::LethalHero => {
            state.players[P2].hero.health = 3;
            "hero-p2".to_string()
        }
    };
    (state, attacker, target, holder_id)
}

/// R5453000: p1's attack on `i18_aimed`'s board reports exactly `ran` (the holder's run, or none), and I18
/// skips the attack where it ran; where it did not, I18 judges it and finds its planted drift.
fn assert_i18_by_run(seed: &str, holder: Holder, script: Script, aim: Aim, ran: Option<HookRunKind>) {
    let (state, attacker, target, holder_id) = i18_aimed(seed, aim, holder, script);
    start_hook_runs();
    act_ok(
        &state,
        json!({ "type": "attack", "playerId": "p1", "attackerId": attacker, "targetId": target }),
    );
    let expected: Vec<HookRun> = ran
        .into_iter()
        .map(|kind| HookRun {
            card_id: holder_id.clone(),
            kind,
        })
        .collect();
    assert_eq!(take_hook_runs(), expected, "{seed}: the runs the engine reports");
    let (judged, found) = judged_drift(&state, &attacker, &target);
    if ran.is_some() {
        assert_eq!((judged, found), (0, Vec::new()), "{seed}: a reaction ran");
    } else {
        assert_eq!((judged, found.len()), (1, 1), "{seed}: {found:?}");
        assert!(found[0].contains("I18 forecast drift"), "{seed}: {}", found[0]);
    }
}

/// R4221000's "would die" replacement: its holder flickers home instead of dying.
fn flicker_script() -> Script {
    Script {
        replacements: vec![ReplacementDef {
            id: "step".into(),
            on: ReplacementMoment::WouldDie,
            where_: None,
            when: None,
            instead: json_as(json!({ "flicker": "yours" })),
            then: None,
            by: None,
        }],
        ..Script::default()
    }
}

/// R4604010's "lethal hit" replacement: it cancels a blow that would bring its hero to 0 (R1704001).
fn gambit_script() -> Script {
    Script {
        replacements: vec![ReplacementDef {
            id: "gambit".into(),
            on: ReplacementMoment::LethalHit,
            where_: None,
            when: None,
            instead: json_as(json!({ "cancel": true })),
            then: None,
            by: None,
        }],
        ..Script::default()
    }
}

/// The attacker's flicker stays idle on an attack on the hero, which it survives; on the 5/10 it falls,
/// and the flicker answers.
#[test]
fn r5453000_i18_would_die_replacement_is_skipped_only_where_it_answers() {
    assert_i18_by_run(
        "r5453000-would-die-idle",
        Holder::Attacker,
        flicker_script(),
        Aim::Hero,
        None,
    );
    assert_i18_by_run(
        "r5453000-would-die-runs",
        Holder::Attacker,
        flicker_script(),
        Aim::Unit,
        Some(HookRunKind::WouldDie),
    );
}

/// The 5/10's cancel answers only a blow lethal to its own hero: an attack on the 5/10 never asks it.
#[test]
fn r5453000_i18_lethal_hit_replacement_is_skipped_only_where_it_answers() {
    assert_i18_by_run(
        "r5453000-lethal-hit-idle",
        Holder::Defender,
        gambit_script(),
        Aim::Unit,
        None,
    );
    assert_i18_by_run(
        "r5453000-lethal-hit-runs",
        Holder::Defender,
        gambit_script(),
        Aim::LethalHero,
        Some(HookRunKind::LethalHit),
    );
}

/// The 5/10's "When your opponent has no Units, Tribute this" (R403) holds only once the 3/3 has fallen.
#[test]
fn r5453000_i18_tribute_condition_is_skipped_only_where_it_holds() {
    let tribute = || Script {
        tribute_when: Some(read_hook(|args| {
            active_units_of(args.state, opponent_of(args.self_.controller)).is_empty()
        })),
        ..Script::default()
    };
    assert_i18_by_run(
        "r5453000-tribute-idle",
        Holder::Defender,
        tribute(),
        Aim::Hero,
        None,
    );
    assert_i18_by_run(
        "r5453000-tribute-runs",
        Holder::Defender,
        tribute(),
        Aim::Unit,
        Some(HookRunKind::TributeWhen),
    );
}

/// "When this attacks" (R2285000) runs for the attacker alone.
#[test]
fn r5453000_i18_when_attacks_is_skipped_only_where_it_runs() {
    let when_attacks = || Script {
        when_attacks: Some(hook(|_ctx| vec![])),
        ..Script::default()
    };
    assert_i18_by_run(
        "r5453000-when-attacks-idle",
        Holder::Defender,
        when_attacks(),
        Aim::Unit,
        None,
    );
    assert_i18_by_run(
        "r5453000-when-attacks-runs",
        Holder::Attacker,
        when_attacks(),
        Aim::Unit,
        Some(HookRunKind::AttackHook(WHEN_ATTACKS_WORK)),
    );
}

/// "After this attacks" (R2285001) does nothing for an attacker the strike back killed.
#[test]
fn r5453000_i18_after_attack_is_skipped_only_where_it_runs() {
    let after_attack = || Script {
        after_attack: Some(hook(|_ctx| vec![])),
        ..Script::default()
    };
    assert_i18_by_run(
        "r5453000-after-attack-idle",
        Holder::Attacker,
        after_attack(),
        Aim::Unit,
        None,
    );
    assert_i18_by_run(
        "r5453000-after-attack-runs",
        Holder::Attacker,
        after_attack(),
        Aim::Hero,
        Some(HookRunKind::AttackHook(AFTER_ATTACK_WORK)),
    );
}

/// "After this is attacked" (MD-C26) runs for the Unit target alone.
#[test]
fn r5453000_i18_after_attacked_is_skipped_only_where_it_runs() {
    let after_attacked = || Script {
        after_attacked: Some(hook(|_ctx| vec![])),
        ..Script::default()
    };
    assert_i18_by_run(
        "r5453000-after-attacked-idle",
        Holder::Defender,
        after_attacked(),
        Aim::Hero,
        None,
    );
    assert_i18_by_run(
        "r5453000-after-attacked-runs",
        Holder::Defender,
        after_attacked(),
        Aim::Unit,
        Some(HookRunKind::AttackHook(AFTER_ATTACKED_WORK)),
    );
}

/// "After one of your Units attacks" (R2199000) is read from the cards acting as the combat's check
/// closes, so an attacker that holds it and fell answers nothing.
#[test]
fn r5453000_i18_ally_attack_is_skipped_only_where_it_runs() {
    let ally_attack = || Script {
        ally_attack: Some(hook(|_ctx| vec![])),
        ..Script::default()
    };
    assert_i18_by_run(
        "r5453000-ally-attack-idle",
        Holder::Attacker,
        ally_attack(),
        Aim::Unit,
        None,
    );
    assert_i18_by_run(
        "r5453000-ally-attack-runs",
        Holder::Attacker,
        ally_attack(),
        Aim::Hero,
        Some(HookRunKind::AttackHook(ALLY_ATTACK_WORK)),
    );
}

/// R3543003: a Frenzy kill's "this may attack again" is the engine's own step, run through the "After this
/// attacks" runner with no text of the card's, so it reports no run and I18 judges the attack.
#[test]
fn r5453000_i18_a_frenzy_kill_reports_no_run_and_is_judged() {
    use super::fixtures::flexible_evasive_frenzy::{FRAIL, FRENZIED, GRUNT, register_fef_fixtures};
    register_fef_fixtures();
    let mut s = scenario(json!({
        "seed": "r5453000-frenzy",
        "active": "p1",
        "p1": { "field": [{ "def": FRENZIED, "lane": 1 }], "library": [GRUNT, GRUNT, GRUNT] },
        "p2": {
            "field": [{ "def": FRAIL, "lane": 1 }, { "def": FRAIL, "lane": 2 }],
            "library": [GRUNT, GRUNT, GRUNT],
        },
    }));
    s.state_mut().players[P1].auto_end_turn = Some(false);
    let state = s.state().clone();
    let attacker = s.unit(P1, 1).expect("the frenzied Unit").id;
    let target = s.unit(P2, 1).expect("the first frail").id;

    start_hook_runs();
    let result = act_ok(
        &state,
        json!({ "type": "attack", "playerId": "p1", "attackerId": attacker, "targetId": target }),
    );
    assert_eq!(take_hook_runs(), Vec::new(), "Frenzy runs no text of the card's");
    assert!(
        !find_instance(&result.state, &attacker)
            .expect("the frenzied Unit survives")
            .exertion
            .attacked,
        "the kill freed a second attack (R3543003)"
    );

    let (mut monitor, result) = i18_attack(&state, &attacker, &target);
    assert_eq!(
        i18(&mut monitor, &result.events, &result.state),
        Vec::<String>::new()
    );
    assert_eq!(monitor.forecast_judged(), 1, "the Frenzy kill is judged");
}

/// "When one of your Units is attacked" (R1849008) has no holder for an attack on a hero.
#[test]
fn r5453000_i18_ally_attacked_is_skipped_only_where_it_runs() {
    let ally_attacked = || Script {
        ally_attacked: Some(hook(|_ctx| vec![])),
        ..Script::default()
    };
    assert_i18_by_run(
        "r5453000-ally-attacked-idle",
        Holder::Defender,
        ally_attacked(),
        Aim::Hero,
        None,
    );
    assert_i18_by_run(
        "r5453000-ally-attacked-runs",
        Holder::Defender,
        ally_attacked(),
        Aim::Unit,
        Some(HookRunKind::AttackHook(ALLY_ATTACKED_WORK)),
    );
}

/// R4221002 (fuzz seeds 4897 and 6161): a combatant whose leaving brings a card in at the state check
/// after the combat (one dormant beneath it in its pile, R1829000, or one it holds, R1850003), which
/// may exile a combatant by its aura (Stinkyscape #115 Scornboi): the forecast foretells nothing past
/// the combat, so I18 does not judge the attack.
#[test]
fn r4221002_i18_an_attack_whose_combatant_has_a_card_beneath_or_held_is_not_judged() {
    let (mut state, attacker, _) = i18_board("r4221002-i18-beneath");
    let mut top = new_instance(&mut state, &plain.id, P2, Zone::Hand { player: P2 });
    assert!(place_on_field(
        &mut state,
        &mut top,
        slot(P2, Row::Units, 1),
        json_as(json!({ "stack": true })),
    ));
    assert_eq!(
        beneath_at(&state, slot(P2, Row::Units, 1)).len(),
        1,
        "the 5/10 lies beneath the new top"
    );
    assert_eq!(
        judged_drift(&state, &attacker, &top.id),
        (0, Vec::new()),
        "a card dormant beneath the target (R1829000)"
    );

    let (mut state, attacker, defender) = i18_board("r4221002-i18-held");
    let card = new_instance(&mut state, &plain.id, P2, Zone::Gone { player: P2 });
    state.held = Some(vec![HeldCard {
        holder_id: defender.clone(),
        holder_mark: 0,
        to: P2,
        card,
        exile_on_release: None,
        at_death: None,
    }]);
    assert_eq!(
        judged_drift(&state, &attacker, &defender),
        (0, Vec::new()),
        "a card the target holds (R1850003)"
    );
}

/// R4221004 (fuzz seed 9305): a target whose side reflects what it takes onto the attacker's hero
/// (Reflective Plating's base face, R1849003) while the attacker's side has a damage pool (R3550004):
/// the reflected hit spends the pool before the strike back lands, so I18 does not judge the attack;
/// with no pool on the attacker's side, the same attack is judged.
#[test]
fn r4221004_i18_an_attack_on_a_reflector_into_the_attacker_s_pool_is_not_judged() {
    let reflector = || {
        register_i18_script(
            &big_body.id,
            Script {
                static_flags: Some(StaticFlags {
                    reflects_damage: Some(true),
                    ..StaticFlags::default()
                }),
                ..Script::default()
            },
        );
    };

    let (mut state, attacker, defender) = i18_board("r4221004-i18-pool");
    register_e6_fixtures();
    put(&mut state, POOL, slot(P1, Row::Backrow, 1), json!({}));
    reflector();
    assert_eq!(
        judged_drift(&state, &attacker, &defender),
        (0, Vec::new()),
        "the reflection spends the attacker's side's pool first"
    );

    let (state, attacker, defender) = i18_board("r4221004-i18-no-pool");
    reflector();
    let (judged, found) = judged_drift(&state, &attacker, &defender);
    assert_eq!(judged, 1, "with no pool to spend, the attack is judged");
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("I18 forecast drift"), "{}", found[0]);
}

/// R4555001 (fuzz seed 4338): an attacker that reflects what it takes onto the enemy hero (Reflective
/// Plating, either face, R1849003) deals its strike back again to the target's hero, after any Trample
/// excess, which the forecast does not project, so I18 does not judge its attack on a Unit.
#[test]
fn r4555001_i18_an_attack_on_a_unit_by_a_reflector_is_not_judged() {
    let (state, attacker, defender) = i18_board("r4555001-i18-reflecting-attacker");
    register_i18_script(
        &plain.id,
        Script {
            static_flags: Some(StaticFlags {
                reflects_damage: Some(true),
                ..StaticFlags::default()
            }),
            ..Script::default()
        },
    );
    let (_, result) = i18_attack(&state, &attacker, &defender);
    assert!(
        result.events.iter().any(|event| matches!(
            event,
            GameEvent::Damage { source_id: Some(source), target_id, combat: false, .. }
                if *source == attacker && target_id == "hero-p2"
        )),
        "the attacker reflects its strike back onto p2's hero: {:?}",
        result.events
    );
    assert_eq!(
        judged_drift(&state, &attacker, &defender),
        (0, Vec::new()),
        "the reflection onto the target's hero is not projected"
    );
}

/// R5344005 (fuzz seed 15235 of the handicapped wave): an attacker whose attack summons joiners from its
/// side's hand and deck (a Prime's `attack_joiners`, R1203) may leave one on the field that cannot attack,
/// whose aura changes the combat (Stinkyscape+ #123 Oct's damage pool), and the forecast reads no hand or
/// deck, so I18 does not judge its attack; the same attack with no joiners is judged.
#[test]
fn r5344005_i18_an_attack_that_summons_joiners_is_not_judged() {
    let (state, attacker, defender) = i18_board("r5344005-i18-joiners");
    let (judged, found) = judged_drift(&state, &attacker, &defender);
    assert_eq!(judged, 1, "the plain attack is judged");
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("I18 forecast drift"), "{}", found[0]);

    // With no hand and no deck the Prime draws no joiner, so its combat is the plain one the forecast
    // foretold, and only its flag keeps I18 from judging it.
    let (mut state, _, defender) = i18_board("r5344005-i18-joiners");
    crate::rules::fixtures::mb22::register();
    state.players[P1].hand.clear();
    state.players[P1].library.clear();
    let prime = put(
        &mut state,
        &crate::rules::fixtures::mb22::prime.id,
        slot(P1, Row::Units, 2),
        json!({}),
    );
    assert_eq!(
        judged_drift(&state, &prime.id, &defender),
        (0, Vec::new()),
        "an attack that draws joiners from the hand and deck"
    );
}

/// R4318000, R4379000: a Unit the state check after the combat takes off with a card dormant beneath it
/// (R1829000) brings that card in, which may act on a combatant by its aura, and the forecast is not
/// shown it (R13), so I18 does not judge the attack; a sweep's other hit here, since a Cleave
/// neighbour's pile is R4221002's skip already. With the pile's top left standing, nothing comes in
/// and the attack is judged.
#[test]
fn r4318000_r4379000_i18_an_attack_whose_settled_deaths_bring_a_card_in_is_not_judged() {
    for (seed, top, under, judged) in [
        ("r4379000-i18-pile-falls", &plain.id, &big_body.id, 0),
        ("r4379000-i18-pile-stands", &big_body.id, &plain.id, 1),
    ] {
        let (mut state, attacker, defender) = i18_board(seed);
        register_sweeper(&plain.id);
        put(&mut state, under, slot(P2, Row::Units, 2), json!({}));
        stack_on(&mut state, top, slot(P2, Row::Units, 2));
        let (count, found) = judged_drift(&state, &attacker, &defender);
        assert_eq!(count, judged, "{seed}: {found:?}");
        assert_eq!(found.len(), judged, "{seed}: {found:?}");
        assert!(
            found.iter().all(|finding| finding.contains("I18 forecast drift")),
            "{seed}: {found:?}"
        );
    }
}

/// R4379000 (fuzz seed 6180): an attack whose other hit (a Cleave neighbour's, §4.4 step 10; a sweep's,
/// R3554008, on a Unit or the hero) kills the Unit whose aura holds its target up is judged again: the
/// forecast settles the state check after the combat, so it foretells the target's fall a pass later,
/// and a drift is still found. With the aura's Unit out of reach, the same attack is judged too.
#[test]
fn r4379000_i18_judges_an_attack_whose_other_hits_take_away_a_combatant_s_aura() {
    for (seed, sweeps, aimed_at_hero) in [
        ("r4379000-i18-cleave", false, false),
        ("r4379000-i18-sweep", true, false),
        ("r4379000-i18-sweep-hero", true, true),
    ] {
        let attacker_def = if sweeps { &plain.id } else { &cleaver.id };
        let (state, attacker, defender, _) = aura_board(seed, attacker_def, 2);
        if sweeps {
            register_sweeper(&plain.id);
        }
        let target = if aimed_at_hero {
            "hero-p2".to_string()
        } else {
            defender.clone()
        };
        let (mut monitor, result) = i18_attack(&state, &attacker, &target);
        assert!(
            result.events.iter().any(|event| matches!(
                event,
                GameEvent::Destroyed { instance_id, .. } if *instance_id == defender
            )),
            "{seed}: the aura's Unit died, and the Big Body with it"
        );
        assert_eq!(
            i18(&mut monitor, &result.events, &result.state),
            Vec::<String>::new(),
            "{seed}"
        );
        assert_eq!(monitor.forecast_judged(), 1, "{seed}");
        if !aimed_at_hero {
            let (judged, found) = judged_drift(&state, &attacker, &defender);
            assert_eq!((judged, found.len()), (1, 1), "{seed}: {found:?}");
            assert!(found[0].contains("I18 forecast drift"), "{seed}: {}", found[0]);
        }
    }

    let (state, attacker, defender, _) = aura_board("r4379000-i18-out-of-reach", &cleaver.id, 3);
    let (judged, found) = judged_drift(&state, &attacker, &defender);
    assert_eq!(
        judged, 1,
        "with the aura's Unit out of reach, the attack is judged"
    );
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("I18 forecast drift"), "{}", found[0]);
}

/// R4379000, §4.5 step 4: a Reborn Charger the Cleave kills is back with its aura before the next pass,
/// so the Big Body stands, as the forecast says; I18 judges the attack and finds it clean.
#[test]
fn r4379000_i18_judges_an_attack_past_a_reborn_return() {
    let (mut state, attacker, defender, aura) = aura_board("r4379000-i18-reborn", &cleaver.id, 2);
    find_instance_mut(&mut state, &aura)
        .expect("on the field")
        .granted_keywords
        .push(Keyword::Reborn);
    let (mut monitor, result) = i18_attack(&state, &attacker, &defender);
    assert_eq!(
        i18(&mut monitor, &result.events, &result.state),
        Vec::<String>::new()
    );
    assert_eq!(monitor.forecast_judged(), 1);
}

/// `i18_board` with a 3/8 Cleave Unit with Trample in p1's lane 2, facing a 3/3 hurt to 1 health in
/// p2's lane 2, between `i18_board`'s 5/10 in lane 1 and another in lane 3. The forecast's splash is 3
/// on each 5/10 and its overflow the blow's 2 past the 3/1 onto p2's hero (R4290000). The ids of the
/// cleaver, the 3/1 and the 5/10 in lane 3.
fn i18_cleave_board(seed: &str) -> (GameState, String, String, String) {
    let (mut state, _, _) = i18_board(seed);
    let striker = put(&mut state, &cleaver.id, slot(P1, Row::Units, 2), json!({}));
    find_instance_mut(&mut state, &striker.id)
        .expect("on the field")
        .granted_keywords
        .push(Keyword::Trample);
    let target = put(&mut state, &plain.id, slot(P2, Row::Units, 2), json!({}));
    find_instance_mut(&mut state, &target.id)
        .expect("on the field")
        .damage = 2;
    let beside = put(&mut state, &big_body.id, slot(P2, Row::Units, 3), json!({}));
    (state, striker.id, target.id, beside.id)
}

#[test]
fn r4290000_i18_holds_a_cleave_s_splash_and_a_trample_s_overflow() {
    let (state, striker, target, beside) = i18_cleave_board("r4290000-i18");
    let (mut monitor, result) = i18_attack(&state, &striker, &target);
    assert_eq!(
        i18(&mut monitor, &result.events, &result.state),
        Vec::<String>::new()
    );
    assert_eq!(monitor.forecast_judged(), 1);

    for (drifted_onto, what) in [(beside.as_str(), "the splash"), ("hero-p2", "the overflow")] {
        let (mut monitor, result) = i18_attack(&state, &striker, &target);
        let found = i18(
            &mut monitor,
            &drifted(&result.events, drifted_onto),
            &result.state,
        );
        assert_eq!(found.len(), 1, "{what}: {found:?}");
        assert!(found[0].contains("I18 forecast drift"), "{what}: {}", found[0]);
    }
}

#[test]
fn r4290000_i18_does_not_judge_a_cleave_beside_a_chained_unit() {
    let (mut state, striker, target, beside) = i18_cleave_board("r4290000-i18-chained");
    find_instance_mut(&mut state, &beside)
        .expect("on the field")
        .shared_chain = Some(1);
    let (mut monitor, result) = i18_attack(&state, &striker, &target);
    assert_eq!(
        i18(&mut monitor, &drifted(&result.events, &beside), &result.state),
        Vec::<String>::new(),
        "a shared damage chain beside the target (R3554007)"
    );
    assert_eq!(monitor.forecast_judged(), 0);
}

#[test]
fn r4111000_played_attack_reads_a_return_and_an_exile_as_gone_and_an_alternative_win_as_no_kill() {
    let (state, attacker, defender) = i18_board("r4111000-played");
    let hit = |target: &str, amount: i32| GameEvent::Damage {
        source_id: Some(attacker.clone()),
        target_id: target.to_string(),
        amount,
        combat: true,
        absorbed: 0,
        via: None,
    };

    // Reborn returns a destroyed unit with its own id (R83): the field still holds it, but it died.
    let returned = PlayedAttack::read(
        &[hit(&defender, 3), destroyed_by(&defender, &attacker)],
        &state,
        &attacker,
        &defender,
        &[],
    );
    assert!(returned.kills && returned.survives, "{returned}");

    // An exile on damage raises no `destroyed` (R1124): the unit is simply off the field.
    let mut exiled = state.clone();
    find_instance_mut(&mut exiled, &defender)
        .expect("on the field")
        .zone = Zone::Exile { player: P2 };
    let read = PlayedAttack::read(&[hit(&defender, 3)], &exiled, &attacker, &defender, &[]);
    assert!(read.kills, "{read}");

    // A game won another way over a hero still standing is no kill of it (R850).
    let mut alt_win = state.clone();
    alt_win.players[P2].hero.health = 5;
    alt_win.result = Some(GameResult {
        winner: Winner::P1,
        reason: GameOverReason::AltWin,
    });
    let read = PlayedAttack::read(&[hit("hero-p2", 3)], &alt_win, &attacker, "hero-p2", &[]);
    assert_eq!(
        read,
        PlayedAttack {
            dealt: 3,
            taken: 0,
            kills: false,
            survives: true,
            pops: false,
            splash: Vec::new(),
            overflow: None,
        }
    );

    let mut hero_death = alt_win.clone();
    hero_death.players[P2].hero.health = 0;
    hero_death.result = Some(GameResult {
        winner: Winner::P1,
        reason: GameOverReason::HeroDeath,
    });
    assert!(PlayedAttack::read(&[hit("hero-p2", 3)], &hero_death, &attacker, "hero-p2", &[]).kills);
}

/// R5359001: a `fused` whose kept card `result_id` is, by its definition `def_id`.
fn fused_event(ingredient_id: &str, result_id: &str, def_id: &str) -> GameEvent {
    json_as(json!({
        "type": "fused",
        "instanceIds": [ingredient_id, result_id],
        "resultInstanceId": result_id,
        "defId": def_id,
    }))
}

/// A `bounced` of `id` to `owner`'s hand.
fn bounced_event(id: &str, def_id: &str, owner: &str) -> GameEvent {
    json_as(json!({ "type": "bounced", "instanceId": id, "defId": def_id, "owner": owner }))
}

/// R5359000: `state` with a plain `fx-1` Unit in p1's unit zone `lane`, GIGA as a Fuse that kept it grew
/// it: its id.
fn grown_giga(state: &mut GameState, lane: i32) -> String {
    let id = put(state, "fx-1", slot(P1, Row::Units, lane), json!({})).id;
    find_instance_mut(state, &id).expect("the kept card").giga = Some(true);
    id
}

// I19: nothing reaches a Dormant card (§6.1 Dormant, §3.2, R1839000; #4454). Proved on synthetic events
// for each kind that names a card, on edited records, and on real steps over `fixtures/slumber.rs`'s
// Dormant cards and the engine's own board verbs (a swap, a rotation, a board exile, a slash).
mod i19 {
    use super::*;
    use jackioh_engine::effects::{SwapArgs, exile_board, fuse_cards, make_all_radiant, slash_board, swap};
    use jackioh_engine::subsystems::board_history::{
        RollBackArgs, RollBackSides, record_board_snapshot, roll_back,
    };
    use jackioh_engine::subsystems::rotation::{RotationArgs, RotationDirection, rotate_rings};
    use jackioh_engine::testkit::seams::{GameStep, RunCard, RunSpan, RunStream, push_stream};

    use crate::rules::fixtures::combat::stacker;
    use crate::rules::fixtures::harness::run_effect;
    use crate::rules::fixtures::slumber::{
        LAUNCH, cheer, copycat, flood, frost, heist, imprisoned, napper, quake, register_slumber_fixtures,
        rouse, starship, void, wipe,
    };

    /// I19 of one fabricated step from `before` to `after`, read as the fuzz reads it, with the run record
    /// the engine would keep of it (R5432000, R5500000): the one its markers stand for
    /// (`RunStream::from_markers`), with the `inner` spans a list or a game step would add over it.
    fn i19_in(before: &GameState, events: &[GameEvent], after: &GameState, inner: &[RunSpan]) -> Vec<String> {
        let mut monitor = create_invariant_monitor(before);
        monitor.before(before, before.active, &ActionBody::EndTurn);
        push_stream(RunStream::from_markers(&after.seed, events).with_spans(inner));
        invariant("I19", monitor.after(events, after))
    }

    /// `i19_in` with the record the markers stand for alone.
    fn i19(before: &GameState, events: &[GameEvent], after: &GameState) -> Vec<String> {
        i19_in(before, events, after, &[])
    }

    /// I19 of the step `act` takes on `s`, read off the run record the engine kept of it (R5500000).
    fn i19_of(s: &mut Scenario, act: impl FnOnce(&mut Scenario)) -> Vec<String> {
        let before = s.state().clone();
        let mut monitor = create_invariant_monitor(&before);
        monitor.before(&before, before.active, &ActionBody::EndTurn);
        act(s);
        invariant("I19", monitor.after(s.last_events(), s.state()))
    }

    /// The record of `def_id`'s list, run by the card `id`, over `range` of a fabricated list.
    fn by_card(range: std::ops::Range<usize>, id: &str, def_id: &str) -> RunSpan {
        RunSpan::card(range, RunCard::named(id, def_id))
    }

    /// `def_id` put at `at`, Dormant with two turns left: its id.
    fn put_dormant(state: &mut GameState, def_id: &str, at: zones::ZoneSlot) -> String {
        let card = put(state, def_id, at, json!({}));
        find_instance_mut(state, &card.id).expect("the permanent").slumber = Some(Slumber { turns: Some(2) });
        card.id
    }

    /// p1's first main phase with an `fx-21` Dormant in p2's unit zone 1, and its id.
    fn dormant_board(seed: &str) -> (GameState, String) {
        let mut state = playing(seed);
        let id = put_dormant(&mut state, "fx-21", slot(P2, Row::Units, 1));
        (state, id)
    }

    /// slumber.rs's board: `active`'s turn with the given hands and fields over the Dormant fixtures.
    fn board(active: &str, p1_hand: Value, p1_field: Value, p2_hand: Value, p2_field: Value) -> Scenario {
        register_slumber_fixtures();
        let library = json!([plain.id, plain.id, plain.id, plain.id, plain.id, plain.id]);
        scenario(json!({
            "seed": "i19",
            "active": active,
            "p1": { "hand": p1_hand, "field": p1_field, "library": library },
            "p2": { "hand": p2_hand, "field": p2_field, "library": library },
        }))
    }

    fn awakened(id: &str) -> GameEvent {
        json_as(json!({ "type": "awakened", "player": "p2", "instanceId": id, "defId": "fx-21" }))
    }

    fn marker(def_id: &str) -> GameEvent {
        json_as(json!({
            "type": "hookResolving",
            "sourceId": "i19-source",
            "defId": def_id,
            "controller": "p1",
            "hook": "cry",
        }))
    }

    fn fused(id: &str) -> GameEvent {
        json_as(json!({
            "type": "fused",
            "instanceIds": [id, "i19-piece"],
            "resultInstanceId": id,
            "defId": "fx-21",
        }))
    }

    fn starship_fused(id: &str) -> GameEvent {
        json_as(json!({
            "type": "starshipFused",
            "player": "p2",
            "instanceId": id,
            "pieceId": "i19-piece",
            "defId": "fx-2",
            "pieces": 1,
        }))
    }

    /// Every event kind that changes a card and names it, each naming `card`, by its wire name.
    fn reaching(card: &CardInstance) -> Vec<(&'static str, GameEvent)> {
        let id = card.id.as_str();
        let zone = serde_json::to_value(&card.zone).expect("a zone serializes");
        vec![
            ("damage", damage_event(id, 1)),
            (
                "healed",
                json_as(json!({ "type": "healed", "targetId": id, "amount": 1 })),
            ),
            (
                "buffed",
                json_as(json!({ "type": "buffed", "instanceId": id, "attack": 1, "health": 1 })),
            ),
            (
                "keywordGranted",
                json_as(
                    json!({ "type": "keywordGranted", "instanceId": id, "keyword": { "kind": "Taunt" } }),
                ),
            ),
            (
                "counterChanged",
                json_as(
                    json!({ "type": "counterChanged", "instanceId": id, "counter": "plague", "value": 1 }),
                ),
            ),
            (
                "costChanged",
                json_as(json!({ "type": "costChanged", "instanceId": id, "cost": 1 })),
            ),
            (
                "radiantSet",
                json_as(json!({ "type": "radiantSet", "instanceId": id, "defId": "fx-21", "zone": zone })),
            ),
            (
                "transformed",
                json_as(json!({
                    "type": "transformed",
                    "instanceId": id,
                    "fromDefId": "fx-21",
                    "toDefId": "fx-22",
                    "newInstanceId": "i19-new",
                })),
            ),
            (
                "bounced",
                json_as(json!({ "type": "bounced", "instanceId": id, "defId": "fx-21", "owner": "p2" })),
            ),
            (
                "stolen",
                json_as(json!({
                    "type": "stolen",
                    "instanceId": id,
                    "defId": "fx-21",
                    "from": "p2",
                    "to": "p1",
                    "zone": "field",
                })),
            ),
            (
                "controlChanged",
                json_as(json!({
                    "type": "controlChanged",
                    "instanceId": id,
                    "controller": "p1",
                    "row": "units",
                    "lane": 1,
                })),
            ),
            (
                "positionSwitched",
                json_as(json!({ "type": "positionSwitched", "instanceId": id, "position": "DEF" })),
            ),
            ("fused", fused(id)),
            (
                "held",
                json_as(json!({
                    "type": "held",
                    "player": "p2",
                    "instanceId": id,
                    "defId": "fx-21",
                    "holderId": "i19-holder",
                })),
            ),
            (
                "destroyed",
                json_as(json!({
                    "type": "destroyed",
                    "instanceId": id,
                    "defId": "fx-21",
                    "owner": "p2",
                    "controller": "p2",
                    "attack": 2,
                    "maxHealth": 2,
                })),
            ),
            (
                "exiled",
                json_as(json!({ "type": "exiled", "instanceId": id, "defId": "fx-21", "owner": "p2" })),
            ),
        ]
    }

    #[test]
    fn i19_a_step_that_reaches_no_dormant_card_is_clean() {
        let (state, _) = dormant_board("i19-quiet");
        assert_eq!(i19(&state, &[], &state), Vec::<String>::new());
        // A real end of turn: p2's turn start counts the Dormant card down (R1839001).
        let ended = reduce(&state, &Action::new(ActionBody::EndTurn, P1, "i19-end"));
        assert!(ended.error.is_none(), "{:?}", ended.error);
        assert_eq!(i19(&state, &ended.events, &ended.state), Vec::<String>::new());
        // Every sweep that passes a Dormant card by (R1839000), beside a Unit it reaches.
        for spell in [&quake, &wipe, &void, &flood, &frost, &cheer, &heist] {
            let mut s = board(
                "p1",
                json!([spell.id, plain.id]),
                json!([]),
                json!([plain.id]),
                json!([
                    { "def": imprisoned.id, "lane": 1, "slumber": { "turns": 2 } },
                    { "def": plain.id, "lane": 2 },
                ]),
            );
            let found = i19_of(&mut s, |s| {
                s.play(spell.id.as_str(), json!({}));
            });
            assert_eq!(found, Vec::<String>::new(), "{}", spell.id);
            assert!(!s.last_events().is_empty(), "{} reached the plain Unit", spell.id);
        }
    }

    #[test]
    fn i19_each_event_that_names_a_dormant_card_is_one_finding() {
        let (state, id) = dormant_board("i19-events");
        let card = find_instance(&state, &id).expect("the Dormant card").clone();
        for (kind, event) in reaching(&card) {
            assert_eq!(event.event_type().as_str(), kind);
            let found = i19(&state, &[event], &state);
            only(&found, &id, &["I19 reached Dormant", kind, "§6.1", "R1839000"]);
        }
        // A mark aimed at it reaches it; a mark taken off, its waiting effect gone, does not (R437).
        let mark = |added: bool| -> GameEvent {
            json_as(
                json!({ "type": "marked", "instanceId": id, "mark": "steal", "color": "purple", "added": added }),
            )
        };
        only(
            &i19(&state, &[mark(true)], &state),
            &id,
            &["I19 reached Dormant", "marked"],
        );
        assert_eq!(i19(&state, &[mark(false)], &state), Vec::<String>::new());
        // A card is one finding however often it is reached.
        let twice = [damage_event(&id, 1), damage_event(&id, 2)];
        only(&i19(&state, &twice, &state), &id, &["I19 reached Dormant"]);
        // The running card is named.
        let hit = [marker("fx-1"), damage_event(&id, 1)];
        only(&i19(&state, &hit, &state), &id, &["in fx-1's run"]);
    }

    #[test]
    fn i19_a_record_change_with_no_event_is_one_finding_naming_the_field() {
        let (state, id) = dormant_board("i19-record");
        /// A record field's JSON name and an edit that changes only it.
        type RecordEdit = (&'static str, fn(&mut CardInstance));
        let edits: Vec<RecordEdit> = vec![
            ("damage", |card| card.damage = 1),
            ("buffs", |card| card.buffs = AttackHealth { attack: 1, health: 1 }),
            ("grantedKeywords", |card| {
                card.granted_keywords = vec![json_as(json!({ "kind": "Taunt" }))]
            }),
            ("counters", |card| card.counters.plague = Some(1)),
            ("frozen", |card| card.frozen = Some(1)),
            ("costMod", |card| card.cost_mod = -1),
            ("position", |card| card.position = Some(Position::Def)),
            ("radiant", |card| card.radiant = true),
            ("controller", |card| card.controller = P1),
            ("markedDestroyed", |card| card.marked_destroyed = Some(true)),
            ("defId", |card| card.def_id = "fx-22".to_string()),
        ];
        for (field, edit) in edits {
            let mut after = state.clone();
            edit(find_instance_mut(&mut after, &id).expect("the Dormant card"));
            only(
                &i19(&state, &[], &after),
                &id,
                &["I19 Dormant record changed", field, "§6.1", "R1839000"],
            );
        }
        // The countdown is its own (R1839001), and the zone a move along its side changes (R14).
        let mut after = state.clone();
        find_instance_mut(&mut after, &id)
            .expect("the Dormant card")
            .slumber = Some(Slumber { turns: Some(1) });
        assert_eq!(i19(&state, &[], &after), Vec::<String>::new());
    }

    /// An exile of one card of `walk`'s, drawn on the match rng: The Maestro's field pick before #4322.
    fn random_exile(walk: fn(&GameState) -> Vec<CardInstance>) -> Effect {
        Effect::new("i19-random-exile", move |ctx| {
            let pool = walk(ctx.state);
            if let Some(card) = ctx.rng.pick(&pool).cloned() {
                zones::exile_to_pile(&mut ctx.sink, card);
            }
        })
    }

    #[test]
    fn i19_a_random_exile_drawn_from_a_walk_that_keeps_dormant_cards_is_flagged() {
        let (before, id) = dormant_board("i19-maestro");
        let mut state = before.clone();
        let keeps = random_exile(|state| zones::units_on_field_of(state, P2).into_iter().cloned().collect());
        let events = run_effect(&mut state, keeps, P1);
        assert!(
            state.players[P2].exile.iter().any(|card| card.id == id),
            "the Dormant card is the only pick"
        );
        only(
            &i19(&before, &events, &state),
            &id,
            &["I19 reached Dormant", "exiled", "§6.1", "R1839000"],
        );
        // Drawn from the permanents an effect reaches (R4322000), the pick finds nothing.
        let mut state = before.clone();
        let reaches = random_exile(|state| {
            plague::reachable_permanents_on_field(state, P2)
                .into_iter()
                .cloned()
                .collect()
        });
        let events = run_effect(&mut state, reaches, P1);
        assert!(events.is_empty(), "{events:?}");
        assert_eq!(i19(&before, &events, &state), Vec::<String>::new());
    }

    /// One effect step of `player`'s turn start: the Dormant countdowns (R1839001).
    fn count_down(state: &mut GameState, player: PlayerId) -> Vec<GameEvent> {
        let mut events: Vec<GameEvent> = Vec::new();
        let mut rng = Rng::new(&state.seed, state.rng_cursor);
        {
            let mut sink = EngineSink::new(state, &mut events, &mut rng);
            slumber::awaken_at_turn_start(&mut sink, player);
        }
        state.rng_cursor = rng.cursor();
        events
    }

    /// Silly Silas's rotation (R14) from the active player's seat.
    fn rotate(state: &mut GameState, direction: RotationDirection, radiant: bool) -> Vec<GameEvent> {
        let mut events: Vec<GameEvent> = Vec::new();
        let mut rng = Rng::new(&state.seed, state.rng_cursor);
        let perspective = state.active;
        {
            let mut sink = EngineSink::new(state, &mut events, &mut rng);
            rotate_rings(
                &mut sink,
                &RotationArgs {
                    direction,
                    perspective,
                    radiant: Some(radiant),
                },
            );
        }
        state.rng_cursor = rng.cursor();
        events
    }

    /// R4454000: a board swap or a rotation carries a Dormant card whole, in the list that made it (each
    /// list here marked by a card's hook, so the record spans it, R5500000).
    #[test]
    fn r4454000_a_board_swap_and_a_rotation_carry_a_dormant_card_and_i19_allows_it() {
        let (before, id) = dormant_board("r4454000-swap");
        let mut swapped = before.clone();
        let events: Vec<GameEvent> = std::iter::once(marker("fx-1"))
            .chain(run_effect(
                &mut swapped,
                swap(SwapArgs {
                    what: Some(SwapWhat::Board),
                }),
                P1,
            ))
            .collect();
        let card = find_instance(&swapped, &id).expect("still on the field");
        assert_eq!(
            card.zone,
            Zone::Field {
                player: P1,
                row: Row::Units,
                lane: 1
            }
        );
        assert_eq!(card.controller, P1);
        assert_eq!(card.slumber, Some(Slumber { turns: Some(2) }), "still Dormant");
        assert_eq!(i19(&before, &events, &swapped), Vec::<String>::new());
        // Its countdown then counts its new controller's turns, not its owner's (R1839001).
        let mut theirs = swapped.clone();
        count_down(&mut theirs, P2);
        assert_eq!(
            find_instance(&theirs, &id).expect("on the field").slumber,
            Some(Slumber { turns: Some(2) })
        );
        let mut mine = swapped.clone();
        let counted = count_down(&mut mine, P1);
        assert_eq!(
            find_instance(&mine, &id).expect("on the field").slumber,
            Some(Slumber { turns: Some(1) })
        );
        assert_eq!(i19(&swapped, &counted, &mine), Vec::<String>::new());
        // A hit inside the swap's list is still a reach.
        let mut hit = events.clone();
        hit.push(damage_event(&id, 1));
        only(
            &i19(&before, &hit, &swapped),
            &id,
            &["I19 reached Dormant", "damage"],
        );

        // A rotation carries it along its side or across the center line, still Dormant (R14).
        for direction in [RotationDirection::Left, RotationDirection::Right] {
            let mut rotated = before.clone();
            let events: Vec<GameEvent> = std::iter::once(marker("fx-1"))
                .chain(rotate(&mut rotated, direction, false))
                .collect();
            let card = find_instance(&rotated, &id).expect("still on the field");
            assert_ne!(
                card.zone,
                Zone::Field {
                    player: P2,
                    row: Row::Units,
                    lane: 1
                }
            );
            assert_eq!(card.slumber, Some(Slumber { turns: Some(2) }), "{direction:?}");
            assert_eq!(
                i19(&before, &events, &rotated),
                Vec::<String>::new(),
                "{direction:?}"
            );
        }
        // The Radiant rotation bounces a card leaving its caster's side (R14): to its hand, its status
        // gone with R78's reset.
        let mut ends = playing("r4454000-radiant");
        let first = put_dormant(&mut ends, "fx-1", slot(P1, Row::Units, 1));
        let last = put_dormant(&mut ends, "fx-2", slot(P1, Row::Units, 5));
        for direction in [RotationDirection::Left, RotationDirection::Right] {
            let mut rotated = ends.clone();
            let events: Vec<GameEvent> = std::iter::once(marker("fx-1"))
                .chain(rotate(&mut rotated, direction, true))
                .collect();
            let in_hand: Vec<&CardInstance> = rotated.players[P1]
                .hand
                .iter()
                .filter(|card| card.id == first || card.id == last)
                .collect();
            assert_eq!(in_hand.len(), 1, "{direction:?}");
            assert_eq!(in_hand[0].slumber, None);
            assert_eq!(
                i19(&ends, &events, &rotated),
                Vec::<String>::new(),
                "{direction:?}"
            );
        }
    }

    /// R5359001: a Fuse's GIGA growth bounces what the kept card now covers, a Dormant card among it, and
    /// I19 allows the bounce after the growing `fused` in the same list (R5500000); with no growth before
    /// it, the bounce is a reach. A hull's `starshipFused` after a growth's bounces still frees the hull's
    /// own fuse (R1852000).
    #[test]
    fn r5359001_a_giga_growth_bounces_a_dormant_card_and_i19_allows_it() {
        let (before, id) = dormant_board("r5359001-i19");
        let mut after = before.clone();
        let mut card = find_instance(&after, &id).expect("the Dormant card").clone();
        move_to_zone(
            &mut after,
            &mut card,
            OffFieldZone::Hand,
            MoveToZoneOptions::default(),
        );
        let kept = grown_giga(&mut after, 1);
        let bounce = bounced_event(&id, "fx-21", "p2");
        assert_eq!(
            i19(
                &before,
                &[
                    marker("fx-1"),
                    fused_event("i19-gone", &kept, "fx-1"),
                    bounce.clone()
                ],
                &after
            ),
            Vec::<String>::new()
        );
        only(
            &i19(&before, &[bounce], &after),
            &id,
            &["I19 reached Dormant", "bounced"],
        );

        // A Dormant hull a growth makes GIGA: its `starshipFused` follows the growth's bounces.
        let (before, hull) = dormant_board("r5359001-i19-hull");
        let mut after = before.clone();
        find_instance_mut(&mut after, &hull).expect("the hull").giga = Some(true);
        let other = put(&mut after, "fx-2", slot(P1, Row::Units, 3), json!({})).id;
        let docked: GameEvent = json_as(json!({
            "type": "starshipFused",
            "player": "p2",
            "instanceId": hull,
            "pieceId": "i19-piece",
            "defId": "fx-3",
            "pieces": 1,
        }));
        let grown = [
            fused_event("i19-piece", &hull, "fx-21"),
            bounced_event(&other, "fx-2", "p1"),
            docked.clone(),
        ];
        assert_eq!(i19(&before, &grown, &after), Vec::<String>::new());
        // A fuse that grows nothing has no bounces to pass: the hull's own fuse is a reach again.
        find_instance_mut(&mut after, &hull).expect("the hull").giga = None;
        only(
            &i19(&before, &grown, &after),
            &hull,
            &["I19 reached Dormant", "fused"],
        );
    }

    /// R5575003 (issue #5575, Duos fuzz seed 1388): a piece docking into a Dormant hull that the fusion
    /// grows GIGA bounces what the hull now covers, each bounced card landing in its hand (`addedToHand`)
    /// or burning on a full one, before the hull's `starshipFused`: I19 passes those landings to find it,
    /// and a landing of a card no growth bounced still hides the fuse's `starshipFused`.
    #[test]
    fn r5575003_a_hull_s_fuse_frees_it_past_its_growth_s_bounces_and_their_landings() {
        let (before, hull) = dormant_board("r5575003-i19-hull");
        let mut after = before.clone();
        find_instance_mut(&mut after, &hull).expect("the hull").giga = Some(true);
        let other = put(&mut after, "fx-2", slot(P1, Row::Units, 3), json!({})).id;
        let docked: GameEvent = json_as(json!({
            "type": "starshipFused",
            "player": "p2",
            "instanceId": hull,
            "pieceId": "i19-piece",
            "defId": "fx-3",
            "pieces": 1,
        }));
        let landed = |kind: &str, id: &str| -> GameEvent {
            match kind {
                "addedToHand" => json_as(json!({
                    "type": "addedToHand", "player": "p1", "instanceId": id, "defId": "fx-2",
                })),
                _ => json_as(json!({ "type": kind, "instanceId": id, "defId": "fx-2", "owner": "p1" })),
            }
        };
        for landing in [
            vec![landed("addedToHand", &other)],
            vec![landed("burned", &other), landed("enteredGraveyard", &other)],
        ] {
            let grown: Vec<GameEvent> = [
                fused_event("i19-piece", &hull, "fx-21"),
                bounced_event(&other, "fx-2", "p1"),
            ]
            .into_iter()
            .chain(landing)
            .chain([docked.clone()])
            .collect();
            assert_eq!(i19(&before, &grown, &after), Vec::<String>::new());
        }
        // A card no growth bounced landing in a hand stands between the fuse and its `starshipFused`.
        let stray = [
            fused_event("i19-piece", &hull, "fx-21"),
            bounced_event(&other, "fx-2", "p1"),
            landed("addedToHand", "i19-drawn"),
            docked,
        ];
        only(
            &i19(&before, &stray, &after),
            &hull,
            &["I19 reached Dormant", "fused"],
        );
    }

    /// R5575002 (issue #5575, fuzz seed 11151): an Equip's fuse into its host runs on the play itself,
    /// which no span covers (FvH #11 Ban Hammer onto FvH #37 Old Grum), and when it grows the host GIGA,
    /// I19 allows the bounce of a Dormant card it covers in the events after it, as in a list's; a span
    /// that begins ends the window, and with no growth before it the bounce is still a reach.
    #[test]
    fn r5575002_a_giga_growth_no_span_covers_bounces_a_dormant_card_and_i19_allows_it() {
        let (before, id) = dormant_board("r5575002-i19");
        let mut after = before.clone();
        let mut card = find_instance(&after, &id).expect("the Dormant card").clone();
        move_to_zone(
            &mut after,
            &mut card,
            OffFieldZone::Hand,
            MoveToZoneOptions::default(),
        );
        let kept = grown_giga(&mut after, 1);
        let grows = fused_event("i19-equip", &kept, "fx-1");
        let bounce = bounced_event(&id, "fx-21", "p2");
        let added: GameEvent = json_as(json!({
            "type": "addedToHand",
            "player": "p2",
            "instanceId": "i19-other",
            "defId": "fx-1",
        }));
        assert_eq!(
            i19(&before, &[grows.clone(), added.clone(), bounce.clone()], &after),
            Vec::<String>::new()
        );
        // A span between the growth and the bounce ends the growth's window.
        only(
            &i19(&before, &[grows.clone(), marker("fx-1"), bounce.clone()], &after),
            &id,
            &["I19 reached Dormant", "bounced", "in fx-1's run"],
        );
        // A fuse no span covers that grows nothing opens none.
        find_instance_mut(&mut after, &kept).expect("the kept card").giga = None;
        only(
            &i19(&before, &[grows, bounce], &after),
            &id,
            &["I19 reached Dormant", "bounced", "in no card's run"],
        );
    }

    #[test]
    fn i19_the_countdown_awaken_and_a_dormant_card_s_own_launch_are_lawful() {
        let mut s = board(
            "p2",
            json!([rouse.id, plain.id]),
            json!([
                { "def": napper.id, "lane": 1, "slumber": { "turns": 1 } },
                { "def": imprisoned.id, "lane": 2, "slumber": { "turns": 2 } },
                { "def": starship.id, "lane": 3, "slumber": {} },
            ]),
            json!([plain.id]),
            json!([]),
        );
        let ids: Vec<String> = (1..=3)
            .map(|lane| s.unit(P1, lane).expect("a Dormant card").id)
            .collect();
        // p1's turn start: the Napper's countdown ends and the Imprisoned's counts (R1839001).
        assert_eq!(
            i19_of(&mut s, |s| {
                s.end_turn();
            }),
            Vec::<String>::new()
        );
        assert_eq!(s.card(ids[0].as_str()).slumber, None);
        assert_eq!(s.card(ids[1].as_str()).slumber, Some(Slumber { turns: Some(1) }));
        // The Starship's own Activate awakens it (R1839002).
        let launch = i19_of(&mut s, |s| {
            s.activate(ids[2].as_str(), json!({ "ability": LAUNCH }));
        });
        assert_eq!(launch, Vec::<String>::new());
        assert_eq!(s.card(ids[2].as_str()).slumber, None);
        // The Awaken verb from another card (R1839002).
        assert_eq!(
            i19_of(&mut s, |s| {
                s.play(rouse.id.as_str(), json!({}));
            }),
            Vec::<String>::new()
        );
        assert_eq!(s.card(ids[1].as_str()).slumber, None);
    }

    #[test]
    fn i19_a_hull_fuse_is_lawful_and_any_other_fuse_onto_a_dormant_card_is_not() {
        let (before, id) = dormant_board("i19-hull");
        // The hull keeps its zone and status and becomes the fusion (R1852000): a new definition.
        let mut after = before.clone();
        find_instance_mut(&mut after, &id).expect("the hull").def_id = "fx-22".to_string();
        let hull = [fused(&id), starship_fused(&id)];
        assert_eq!(i19(&before, &hull, &after), Vec::<String>::new());
        // An Equip's or a spell's fuse onto it has no `starshipFused` (R2260000, #4424).
        only(
            &i19(&before, &[fused(&id)], &after),
            &id,
            &["I19 reached Dormant", "fused"],
        );
        // Nor does a `starshipFused` naming another ship lend it one.
        let elsewhere = [fused(&id), starship_fused("i19-other")];
        only(&i19(&before, &elsewhere, &after), &id, &["fused"]);
    }

    /// R4604013 (handicapped fuzz seed 12125): a sweep whose Cry first plays another Spell (a fused Call to
    /// Chaos and A Glimpse into the Endless Sea, R43) has its run back once that Spell resolves, so its
    /// exile of a Dormant card is the sweep's; before the Spell resolves, the exile is the Spell's reach.
    /// The record settles it (R5500000): the sweep's span holds the inner Spell's, so an exile after the
    /// Spell's list ended is the sweep's, and one inside it the Spell's.
    #[test]
    fn r4604013_a_spell_a_sweep_played_resolving_gives_the_run_back_to_the_sweep() {
        let (before, id) = dormant_board("r4604013");
        let mut swept = before.clone();
        let exiled = run_effect(&mut swept, exile_board(json_as(json!({ "player": "enemy" }))), P1);
        let hook = |source: &str, def_id: &str| -> GameEvent {
            json_as(json!({
                "type": "hookResolving",
                "sourceId": source,
                "defId": def_id,
                "controller": "p1",
                "hook": "cry",
            }))
        };
        let resolved: GameEvent = json_as(json!({
            "type": "cardResolved",
            "player": "p1",
            "instanceId": "i19-inner",
            "defId": "fx-1",
            "permanent": false,
            "costPaid": 0,
            "radiant": false,
        }));
        let step = |between: &[GameEvent]| -> Vec<GameEvent> {
            [
                hook("i19-outer", "stinkyscapeplus-079"),
                hook("i19-inner", "fx-1"),
            ]
            .into_iter()
            .chain(between.iter().cloned())
            .chain(exiled.iter().cloned())
            .collect()
        };
        // The sweep's own list, from its marker to the step's end, around the inner Spell's.
        let outer = |events: &[GameEvent]| by_card(1..events.len(), "i19-outer", "stinkyscapeplus-079");
        let resolved = step(&[resolved]);
        assert_eq!(
            i19_in(&before, &resolved, &swept, &[outer(&resolved)]),
            Vec::<String>::new()
        );
        let unresolved = step(&[]);
        only(
            &i19_in(&before, &unresolved, &swept, &[outer(&unresolved)]),
            &id,
            &["exiled", "fx-1"],
        );
    }

    #[test]
    fn i19_an_exile_inside_a_board_sweep_s_run_is_lawful_and_outside_it_is_not() {
        let (before, id) = dormant_board("i19-sweep");
        let mut swept = before.clone();
        let exiled = run_effect(&mut swept, exile_board(json_as(json!({ "player": "enemy" }))), P1);
        assert!(swept.players[P2].exile.iter().any(|card| card.id == id));
        let behind = |markers: &[GameEvent]| -> Vec<GameEvent> {
            markers.iter().chain(exiled.iter()).cloned().collect()
        };
        // S+ #79, #80 and #81's sweeps (R3539002).
        for sweep in [
            "stinkyscapeplus-079",
            "stinkyscapeplus-080",
            "stinkyscapeplus-081",
        ] {
            assert_eq!(
                i19(&before, &behind(&[marker(sweep)]), &swept),
                Vec::<String>::new(),
                "{sweep}"
            );
        }
        // Any other card's run, none, or another card's marker opened since the sweep's is a reach.
        only(
            &i19(&before, &behind(&[marker("fx-1")]), &swept),
            &id,
            &["exiled", "fx-1"],
        );
        only(&i19(&before, &exiled, &swept), &id, &["exiled", "no card"]);
        let interrupted = behind(&[marker("stinkyscapeplus-080"), marker("fx-1")]);
        only(&i19(&before, &interrupted, &swept), &id, &["exiled"]);

        // S+ #78's slash exiles lane 3, Dormant cards included (R3554002).
        let mut lane = playing("i19-slash");
        let middle = put_dormant(&mut lane, "fx-21", slot(P2, Row::Units, 3));
        let mut slashed = lane.clone();
        let events = run_effect(&mut slashed, slash_board(json_as(json!({}))), P1);
        assert!(slashed.players[P2].exile.iter().any(|card| card.id == middle));
        let marked: Vec<GameEvent> = std::iter::once(marker("stinkyscapeplus-078"))
            .chain(events.iter().cloned())
            .collect();
        assert_eq!(i19(&lane, &marked, &slashed), Vec::<String>::new());
        // The lane answer continues the slash's list with no marker of its own (R2783000): the record
        // names the slash running it (R5500000).
        let answered = [by_card(0..events.len(), "i19-slash", "stinkyscapeplus-078")];
        assert_eq!(i19_in(&lane, &events, &slashed, &answered), Vec::<String>::new());
        // The prompt it answers names no card's list: only the record does.
        let mut asked = lane.clone();
        open_prompt(&mut asked, "i19-slash-asked");
        asked.pending.as_mut().expect("a prompt").resume.def_id = "stinkyscapeplus-078".to_string();
        only(&i19(&asked, &events, &slashed), &middle, &["exiled", "no card"]);
        only(&i19(&lane, &events, &slashed), &middle, &["exiled"]);
    }

    /// p1's first main phase with an `fx-21` Dormant in p2's unit zone 1, its id, and the state after an
    /// effect list of p1's exiles p2's board (S+ #79's `exile_board`), with the events it pushed.
    fn swept_board(seed: &str) -> (GameState, String, GameState, Vec<GameEvent>) {
        let (before, id) = dormant_board(seed);
        let mut swept = before.clone();
        let exiled = run_effect(&mut swept, exile_board(json_as(json!({ "player": "enemy" }))), P1);
        assert!(swept.players[P2].exile.iter().any(|card| card.id == id));
        (before, id, swept, exiled)
    }

    /// R5500000: I19 reads which card's effect list pushed each change off the run record, not off the
    /// markers. An exile that another card's list pushes inside a sweep's marker window (a list that marks
    /// no `hookResolving` of its own: a delayed effect, a prompt's continuation) is that card's reach, and
    /// one a game step pushes there is no card's; the marker walk gave both to the sweep.
    #[test]
    fn r5500000_an_exile_another_list_pushes_inside_a_sweep_s_marker_window_is_a_reach() {
        let (before, id, swept, exiled) = swept_board("r5500000-window");
        let behind: Vec<GameEvent> = std::iter::once(marker("stinkyscapeplus-079"))
            .chain(exiled)
            .collect();
        // The sweep's own list, as its marker stands for it.
        assert_eq!(i19(&before, &behind, &swept), Vec::<String>::new());
        let other = [by_card(1..behind.len(), "i19-other", "fx-1")];
        only(
            &i19_in(&before, &behind, &swept, &other),
            &id,
            &["I19 reached Dormant", "exiled", "in fx-1's run"],
        );
        let checked = [RunSpan::game(1..behind.len(), GameStep::StateCheck)];
        only(
            &i19_in(&before, &behind, &swept, &checked),
            &id,
            &["exiled", "no card"],
        );
    }

    /// R5500000: a sweep's exile in a list no `hookResolving` marks (a continuation, a standing trigger) is
    /// lawful once the record names the sweep running it; with no record of the list it is no card's, and
    /// a reach. The marker walk reported it either way.
    #[test]
    fn r5500000_a_sweep_s_exile_in_a_list_no_marker_opens_is_lawful() {
        let (before, id, swept, exiled) = swept_board("r5500000-unmarked");
        only(&i19(&before, &exiled, &swept), &id, &["exiled", "no card"]);
        let sweep = [by_card(0..exiled.len(), "i19-sweep", "stinkyscapeplus-079")];
        assert_eq!(i19_in(&before, &exiled, &swept, &sweep), Vec::<String>::new());
    }

    /// R5500000: a board move carries a Dormant card only in the effect list that made it (R4454000): a
    /// `controlChanged` the record gives to another card's list, though it follows the swap inside the
    /// swap's marker window, is that card's reach.
    #[test]
    fn r5500000_a_board_move_carries_a_dormant_card_only_in_the_list_that_made_it() {
        let (before, id) = dormant_board("r5500000-move");
        let mut swapped = before.clone();
        let events: Vec<GameEvent> = std::iter::once(marker("fx-1"))
            .chain(run_effect(
                &mut swapped,
                swap(SwapArgs {
                    what: Some(SwapWhat::Board),
                }),
                P1,
            ))
            .collect();
        assert_eq!(i19(&before, &events, &swapped), Vec::<String>::new());
        let at = events
            .iter()
            .position(
                |event| matches!(event, GameEvent::ControlChanged { instance_id, .. } if *instance_id == id),
            )
            .expect("the swap moves the Dormant card");
        let other = [by_card(at..at + 1, "i19-other", "fx-2")];
        only(
            &i19_in(&before, &events, &swapped, &other),
            &id,
            &["controlChanged", "fx-2"],
        );
    }

    #[test]
    fn i19_a_stack_card_laid_onto_a_dormant_card_is_clean() {
        for top in [&stacker, &copycat] {
            let mut s = board(
                "p1",
                json!([top.id, plain.id]),
                json!([{ "def": imprisoned.id, "lane": 1, "slumber": { "turns": 2 } }]),
                json!([plain.id]),
                json!([]),
            );
            let dormant = s.unit(P1, 1).expect("the Dormant card").id;
            let found = i19_of(&mut s, |s| {
                s.play(top.id.as_str(), json!({ "zone": 1 }));
            });
            assert_eq!(found, Vec::<String>::new(), "{}", top.id);
            // It lies beneath, still Dormant and still itself (R1839003).
            assert_eq!(s.unit(P1, 1).expect("the top").def_id, top.id);
            assert_eq!(s.card(dormant.as_str()).def_id, imprisoned.id);
            assert_eq!(s.card(dormant.as_str()).slumber, Some(Slumber { turns: Some(2) }));
        }
    }

    #[test]
    fn i19_a_card_dormant_only_after_the_step_began_or_woken_before_the_hit_is_clean() {
        let (dormant, id) = dormant_board("i19-timing");
        let mut awake = dormant.clone();
        find_instance_mut(&mut awake, &id).expect("the card").slumber = None;
        // Dormant only by the step's end: it is judged from the next step.
        assert_eq!(
            i19(&awake, &[damage_event(&id, 1)], &dormant),
            Vec::<String>::new()
        );
        // Woken, then hit (R1839002).
        let woken_first = [awakened(&id), damage_event(&id, 1)];
        assert_eq!(i19(&dormant, &woken_first, &awake), Vec::<String>::new());
        // Hit, then woken.
        let hit_first = [damage_event(&id, 1), awakened(&id)];
        only(
            &i19(&dormant, &hit_first, &awake),
            &id,
            &["I19 reached Dormant", "damage"],
        );
        // Launched, then hit (R1852003); its own Activate, then hit (R1839002).
        let launched: GameEvent = json_as(json!({
            "type": "starshipLaunched",
            "player": "p2",
            "instanceId": id,
            "defId": "fx-21",
            "name": "i19",
            "pieces": [],
        }));
        let activated: GameEvent = json_as(json!({
            "type": "activated",
            "player": "p2",
            "instanceId": id,
            "defId": "fx-21",
            "ability": "launch",
        }));
        for first in [launched, activated] {
            let hits = [first, damage_event(&id, 1)];
            assert_eq!(i19(&dormant, &hits, &awake), Vec::<String>::new());
        }
        // An `after` with no `before` judges nothing.
        let mut unprimed = create_invariant_monitor(&dormant);
        assert_eq!(
            invariant("I19", unprimed.after(&[damage_event(&id, 1)], &dormant)),
            Vec::<String>::new()
        );
    }

    #[test]
    fn i19_runs_on_i14_s_branches() {
        let (state, id) = dormant_board("i19-i14");
        let hit = damage_event(&id, 1);
        let branch = |state: &GameState, action: &Action| -> ReduceResult {
            let mut result = reduce(state, action);
            result.events.push(hit.clone());
            result
        };
        let found: Vec<String> = listed_refused(&state, P1, &[ActionBody::EndTurn], branch)
            .into_iter()
            .filter(|finding| finding.contains("I19"))
            .collect();
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].starts_with("I14 branch:"), "{}", found[0]);
        assert!(found[0].contains("I19 reached Dormant"), "{}", found[0]);
        assert!(found[0].contains(&id), "{}", found[0]);
        // The plain reducer's branch reaches nothing.
        let clean: Vec<String> = listed_refused(&state, P1, &[ActionBody::EndTurn], reduce)
            .into_iter()
            .filter(|finding| finding.contains("I19"))
            .collect();
        assert_eq!(clean, Vec::<String>::new());
    }

    #[test]
    fn i14_listed_findings_carry_the_branch_action_and_events() {
        // #5154: a finding names the action I14 sent and the events its branch emitted.
        let (state, id) = dormant_board("i14-findings");
        let hit = damage_event(&id, 1);
        let branch = |state: &GameState, action: &Action| -> ReduceResult {
            let mut result = reduce(state, action);
            result.events.push(hit.clone());
            result
        };
        let legal = [ActionBody::EndTurn];
        let found = listed_findings(&state, P1, &legal, branch);
        let messages: Vec<String> = listed_refused(&state, P1, &legal, branch);
        assert_eq!(
            found.iter().map(|f| f.message.clone()).collect::<Vec<_>>(),
            messages
        );
        let finding = found
            .iter()
            .find(|finding| finding.message.contains("I19"))
            .expect("I19's branch finding");
        assert_eq!(finding.action.body, ActionBody::EndTurn);
        assert_eq!(finding.action.player_id, P1);
        assert_eq!(finding.action.nonce, I14_NONCE);
        let probed = {
            let mut copy = state.clone();
            copy.applied = Vec::new();
            reduce(&copy, &finding.action)
        };
        let mut expected = probed.events;
        expected.push(hit.clone());
        assert_eq!(finding.events, expected);
        // The monitor's seat loop returns the same findings for both seats, and `listed` their messages.
        let monitor = create_invariant_monitor(&state);
        assert_eq!(
            monitor.listed(&state, branch),
            monitor
                .listed_findings(&state, branch)
                .into_iter()
                .map(|f| f.message)
                .collect::<Vec<_>>()
        );
    }

    /// `effect` applied as p1's and settled, as a card's effect is (§10.3): the events it emitted.
    fn settled(state: &mut GameState, effect: Effect) -> Vec<GameEvent> {
        let mut events: Vec<GameEvent> = Vec::new();
        let mut rng = Rng::new(&state.seed.clone(), state.rng_cursor);
        {
            let mut sink = EngineSink::new(state, &mut events, &mut rng);
            {
                let mut ctx = make_context(&mut sink, None, by_p1());
                (effect.apply)(&mut ctx);
            }
            settle(&mut sink, SettleOptions::default());
        }
        state.rng_cursor = rng.cursor();
        events
    }

    fn by_p1() -> HookOptions {
        HookOptions {
            controller: Some(P1),
            ..Default::default()
        }
    }

    fn radiant_set(card: &CardInstance) -> GameEvent {
        json_as(json!({
            "type": "radiantSet",
            "instanceId": card.id,
            "defId": card.def_id,
            "zone": serde_json::to_value(&card.zone).expect("a zone serializes"),
        }))
    }

    #[test]
    fn r4454001_tears_of_the_kwzki_tree_s_world_makes_a_dormant_card_radiant_and_i19_allows_it() {
        let (before, id) = dormant_board("r4454001");
        let mut after = before.clone();
        let events = settled(&mut after, make_all_radiant());
        let card = find_instance(&after, &id).expect("still on the field");
        assert!(card.radiant, "Radiant with every other card (R3569000)");
        assert_eq!(card.slumber, Some(Slumber { turns: Some(2) }), "still Dormant");
        assert!(
            events.iter().any(
                |event| matches!(event, GameEvent::RadiantSet { instance_id, .. } if *instance_id == id)
            ),
            "{events:?}"
        );
        assert_eq!(i19(&before, &events, &after), Vec::<String>::new());
        // Outside that world the same `radiantSet` is a reach, and the face a record change.
        let mut no_world = after.clone();
        no_world.radiant_world = None;
        only(
            &i19(&before, &events, &no_world),
            &id,
            &["I19 reached Dormant", "radiantSet"],
        );
        only(
            &i19(&before, &[], &no_world),
            &id,
            &["I19 Dormant record changed", "radiant"],
        );
    }

    #[test]
    fn r4454002_a_board_restore_takes_a_dormant_card_back_with_the_board_and_i19_allows_it() {
        let mut snapshotted = playing("r4454002");
        let held = put_dormant(&mut snapshotted, "fx-21", slot(P2, Row::Units, 1));
        // The only snapshot is this one: the turn's own, of an empty board, would be found first.
        snapshotted.board_history = None;
        record_board_snapshot(&mut snapshotted);
        // Since the snapshot: a piece fused into the held card (R1852000), and a second Dormant card.
        let mut before = snapshotted.clone();
        find_instance_mut(&mut before, &held)
            .expect("the held card")
            .def_id = "fx-22".to_string();
        let later = put_dormant(&mut before, "fx-23", slot(P2, Row::Units, 2));
        let mut after = before.clone();
        let rollback = roll_back(RollBackArgs {
            turns_ago: 0,
            sides: RollBackSides::Both,
        });
        let events = run_effect(&mut after, rollback, P1);
        let back = find_instance(&after, &held).expect("back on the field");
        assert_eq!(back.def_id, "fx-21", "as the snapshot holds it");
        assert_eq!(back.slumber, Some(Slumber { turns: Some(2) }), "still Dormant");
        let returned = find_instance(&after, &later).expect("in a hand");
        assert_eq!(
            returned.zone,
            Zone::Hand { player: P2 },
            "not in the snapshot: to its hand (R419)"
        );
        assert_eq!(returned.slumber, None, "its status gone with R78's reset");
        assert_eq!(i19(&before, &events, &after), Vec::<String>::new());
        // Without its `rolledBack` the same step reaches both.
        let unmarked: Vec<GameEvent> = events
            .iter()
            .filter(|event| !matches!(event, GameEvent::RolledBack { .. }))
            .cloned()
            .collect();
        let found = i19(&before, &unmarked, &after);
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(
            found
                .iter()
                .any(|finding| finding.contains(&later) && finding.contains("bounced"))
        );
        assert!(
            found
                .iter()
                .any(|finding| finding.contains(&held) && finding.contains("defId"))
        );
        // Bogos Binted's Radiant face rebuilds its side Radiant (R3550007).
        let restored: GameEvent = json_as(json!({
            "type": "rolledBack",
            "player": "p2",
            "turnsAgo": 1,
            "sides": ["p2"],
        }));
        let card = find_instance(&before, &held).expect("the held card").clone();
        let mut radiant = before.clone();
        find_instance_mut(&mut radiant, &held)
            .expect("the held card")
            .radiant = true;
        let rebuilt = [restored, radiant_set(&card)];
        assert_eq!(i19(&before, &rebuilt, &radiant), Vec::<String>::new());
        only(
            &i19(&before, &[radiant_set(&card)], &radiant),
            &held,
            &["radiantSet"],
        );
    }

    /// R4524001: after a restore, a card that stood Dormant on a restored side may be reached for the rest
    /// of the step, since the snapshot may hold it awake (R4454002): the fuzz's handicapped seed 1573 shot
    /// one awake with the same activation's next damage. One reached before the restore, or on the side
    /// no restore rebuilt, is still a finding.
    #[test]
    fn r4524001_after_a_restore_its_sides_dormant_cards_may_be_reached_for_the_rest_of_the_step() {
        let (before, id) = dormant_board("r4524001");
        let restored: GameEvent = json_as(json!({
            "type": "rolledBack", "player": "p2", "turnsAgo": 3, "sides": ["p2"],
        }));
        let shot: GameEvent = json_as(json!({
            "type": "damage", "sourceId": "c1", "targetId": id, "amount": 3, "combat": false,
        }));
        assert_eq!(
            i19(&before, &[restored.clone(), shot.clone()], &before),
            Vec::<String>::new()
        );
        only(
            &i19(&before, &[shot.clone(), restored], &before),
            &id,
            &["I19 reached Dormant", "damage"],
        );
        let elsewhere: GameEvent = json_as(json!({
            "type": "rolledBack", "player": "p1", "turnsAgo": 3, "sides": ["p1"],
        }));
        only(&i19(&before, &[elsewhere, shot], &before), &id, &["damage"]);
    }

    /// R4524002: a Unit that runs a copied board sweep's text (Stinkyscape #20 Tnack Trav, R1850000)
    /// sweeps as the card it copies, Dormant cards included (R3539002), though the sweep exiles the
    /// copier with its copy (R78), so I19 reads each field card's copy as the step begins. A copy of no
    /// sweep, or none, is no sweep. (Read alone: the copied card is no fixture, and the other invariants
    /// would read its text.)
    #[test]
    fn r4524002_a_unit_running_a_copied_board_sweep_is_read_as_a_sweep_as_the_step_begins() {
        let (mut state, _) = dormant_board("r4524002");
        let copier = put(&mut state, "fx-22", slot(P2, Row::Units, 2), json!({})).id;
        let copying = |state: &mut GameState, copy: Option<&str>| -> bool {
            let card = find_instance_mut(state, &copier).expect("the copier");
            card.memory.clear();
            if let Some(def_id) = copy {
                card.memory.insert(
                    jackioh_engine::subsystems::unit_text::UNIT_TEXT_KEY.to_string(),
                    json!({ "defId": def_id, "radiant": false }),
                );
            }
            let card = find_instance(state, &copier).expect("the copier").clone();
            runs_a_copied_sweep(state, &card)
        };
        assert!(!copying(&mut state, None), "no copy");
        assert!(
            copying(&mut state, Some("stinkyscapeplus-081")),
            "S+ #81 Doomsayer's sweep"
        );
        assert!(!copying(&mut state, Some("fx-21")), "a copy of no sweep");
    }

    #[test]
    fn r4454003_a_fuse_passes_a_dormant_ingredient_or_target_by() {
        let (before, dormant) = dormant_board("r4454003");
        let mut state = before.clone();
        let awake = put(&mut state, "fx-22", slot(P2, Row::Units, 2), json!({})).id;
        let played = put(&mut state, "fx-1", slot(P1, Row::Units, 1), json!({})).id;
        // Onto the Dormant card alone: nothing happens, as onto an Immutable one (R23, R61).
        let mut onto = state.clone();
        let only_dormant = fuse_cards(json_as(json!({
            "instanceIds": [played],
            "targetInstanceIds": [dormant],
            "pick": "random",
        })));
        let events = run_effect(&mut onto, only_dormant, P2);
        assert!(events.is_empty(), "{events:?}");
        assert_eq!(onto, state, "nothing changed");
        // Beside an awake match, the random pick draws only the awake one.
        for seed in 0..8 {
            let mut picked = state.clone();
            picked.seed = format!("r4454003-{seed}");
            let either = fuse_cards(json_as(json!({
                "instanceIds": [played],
                "targetInstanceIds": [dormant, awake],
                "pick": "random",
            })));
            let events = run_effect(&mut picked, either, P2);
            let dormant_card = find_instance(&picked, &dormant).expect("still on the field");
            assert_eq!(dormant_card.def_id, "fx-21", "seed {seed}");
            assert_ne!(
                find_instance(&picked, &awake).expect("fused").def_id,
                "fx-22",
                "seed {seed}"
            );
            assert_eq!(i19(&state, &events, &picked), Vec::<String>::new(), "seed {seed}");
        }
        // As an ingredient it drops out, leaving too few to fuse.
        let mut into = state.clone();
        let from_dormant = fuse_cards(json_as(json!({
            "instanceIds": [dormant],
            "targetInstanceIds": [awake],
        })));
        assert!(run_effect(&mut into, from_dormant, P2).is_empty());
        assert_eq!(into, state, "nothing changed");
    }

    #[test]
    fn r4454004_a_dormant_card_s_brittle_count_waits_until_it_awakens() {
        let brittle = BrittleCounter {
            count: 1,
            since: -10,
            printed: None,
        };
        let mut state = playing("r4454004");
        let id = put(&mut state, "fx-21", slot(P2, Row::Units, 1), json!({})).id;
        find_instance_mut(&mut state, &id).expect("the card").brittle = Some(brittle);
        let mut dormant = state.clone();
        find_instance_mut(&mut dormant, &id).expect("the card").slumber = Some(Slumber { turns: Some(3) });
        // p2's turn start ticks no count of a Dormant card's, and crumbles nothing.
        let ended = reduce(
            &dormant,
            &Action::new(ActionBody::EndTurn, P1, "r4454004-dormant"),
        );
        assert!(ended.error.is_none(), "{:?}", ended.error);
        let card = find_instance(&ended.state, &id).expect("still on the field");
        assert_eq!(
            card.brittle.map(|brittle| brittle.count),
            Some(1),
            "its count waits"
        );
        assert_eq!(
            card.slumber,
            Some(Slumber { turns: Some(2) }),
            "its countdown counts"
        );
        assert_eq!(i19(&dormant, &ended.events, &ended.state), Vec::<String>::new());
        // Awake, the same count ticks to 0 and crumbles it (R385).
        let ended = reduce(&state, &Action::new(ActionBody::EndTurn, P1, "r4454004-awake"));
        assert!(ended.error.is_none(), "{:?}", ended.error);
        assert!(
            ended
                .events
                .iter()
                .any(|event| matches!(event, GameEvent::Crumbled { instance_id, .. } if *instance_id == id)),
            "{:?}",
            ended.events
        );
        assert!(ended.state.players[P2].graveyard.iter().any(|card| card.id == id));

        // A Burn waits on a Dormant card through the turn's end, and is dealt and removed once awake.
        let mut burning = playing("r4454004-burn");
        let id = put(&mut burning, "fx-21", slot(P2, Row::Units, 1), json!({})).id;
        find_instance_mut(&mut burning, &id)
            .expect("the card")
            .counters
            .burn = Some(1);
        let mut dormant = burning.clone();
        find_instance_mut(&mut dormant, &id).expect("the card").slumber = Some(Slumber { turns: Some(3) });
        let ended = reduce(
            &dormant,
            &Action::new(ActionBody::EndTurn, P1, "r4454004-burn-dormant"),
        );
        assert!(ended.error.is_none(), "{:?}", ended.error);
        let card = find_instance(&ended.state, &id).expect("still on the field");
        assert_eq!((card.counters.burn, card.damage), (Some(1), 0), "its Burn waits");
        assert_eq!(i19(&dormant, &ended.events, &ended.state), Vec::<String>::new());
        let ended = reduce(
            &burning,
            &Action::new(ActionBody::EndTurn, P1, "r4454004-burn-awake"),
        );
        assert!(ended.error.is_none(), "{:?}", ended.error);
        let card = find_instance(&ended.state, &id).expect("still on the field");
        assert_eq!(
            (card.counters.burn, card.damage),
            (None, 1),
            "awake, it burns (R4154000)"
        );
    }

    #[test]
    fn r4454005_the_switch_out_of_defense_passes_a_dormant_card_by_until_it_awakens() {
        let mut state = playing("r4454005");
        let id = put(&mut state, "fx-21", slot(P2, Row::Units, 1), json!({})).id;
        let card = find_instance_mut(&mut state, &id).expect("the card");
        card.position = Some(Position::Def);
        card.granted_keywords = vec![json_as(json!({ "kind": "Indestructible" }))];
        let mut dormant = state.clone();
        find_instance_mut(&mut dormant, &id).expect("the card").slumber = Some(Slumber { turns: Some(2) });
        let check = || Effect::new("r4454005-check", |_ctx| {});
        // The state check leaves the Dormant card in Defense Position, and I17 holds it lawful there.
        let mut checked = dormant.clone();
        let events = settled(&mut checked, check());
        assert_eq!(
            find_instance(&checked, &id).expect("on the field").position,
            Some(Position::Def)
        );
        assert_eq!(i19(&dormant, &events, &checked), Vec::<String>::new());
        assert_eq!(i17(&checked, &events), Vec::<String>::new());
        // Awake, an Indestructible Unit in Defense Position is switched to Attack Position (R2179000).
        let mut checked = state.clone();
        let events = settled(&mut checked, check());
        assert_eq!(
            find_instance(&checked, &id).expect("on the field").position,
            Some(Position::Atk)
        );
        assert!(events.iter().any(
            |event| matches!(event, GameEvent::PositionSwitched { instance_id, .. } if *instance_id == id)
        ));
    }
}

mod i20 {
    use super::*;
    use jackioh_engine::effects;
    use jackioh_engine::zones::{MoveToZoneOptions, OffFieldZone, move_to_zone};

    use crate::rules::fixtures::harness::run_effect;

    fn i20(start: &GameState, events: &[GameEvent], state: &GameState) -> Vec<String> {
        invariant("I20", create_invariant_monitor(start).after(events, state))
    }

    /// `state` with `id`'s stored damage set to `damage`.
    fn with_damage(state: &GameState, id: &str, damage: i32) -> GameState {
        let mut out = state.clone();
        find_instance_mut(&mut out, id).expect("the unit").damage = damage;
        out
    }

    fn healed(id: &str, amount: i32) -> GameEvent {
        json_as(json!({ "type": "healed", "targetId": id, "amount": amount }))
    }

    fn summoned(id: &str, via: Value) -> GameEvent {
        json_as(json!({
            "type": "summoned", "player": "p1", "instanceId": id, "defId": "fx-1",
            "row": "units", "lane": 1, "via": via,
        }))
    }

    #[test]
    fn i20_a_unit_s_damage_and_heal_events_with_their_moves_are_clean() {
        let (start, id) = hurt("i20-clean", 2);
        let mut monitor = create_invariant_monitor(&start);
        let hit = with_damage(&start, &id, 3);
        assert!(invariant("I20", monitor.after(&[damage_event(&id, 1)], &hit)).is_empty());
        let mended = with_damage(&start, &id, 1);
        assert!(invariant("I20", monitor.after(&[healed(&id, 2)], &mended)).is_empty());
    }

    #[test]
    fn i20_stored_damage_that_moves_with_no_event_is_flagged_once() {
        let (start, id) = hurt("i20-silent", 0);
        let bumped = with_damage(&start, &id, 1);
        let mut monitor = create_invariant_monitor(&start);
        only(
            &invariant("I20", monitor.after(&[], &bumped)),
            &id,
            &["I20 silent card damage", "§4.4", "R78"],
        );
        // Reported once: the tally then follows the state.
        assert!(invariant("I20", monitor.after(&[], &bumped)).is_empty());
        // An event with no move is as silent.
        only(
            &i20(&start, &[damage_event(&id, 1)], &start),
            &id,
            &["I20 silent card damage"],
        );
    }

    #[test]
    fn i20_an_overheal_that_emits_no_healed_and_changes_nothing_is_clean() {
        let (mut state, id) = hurt("i20-overheal", 1);
        let start = state.clone();
        assert!(i20(&start, &[], &start).is_empty());
        let events = run_effect(
            &mut state,
            effects::heal(json_as(json!({
                "target": { "of": "instance", "instanceId": id },
                "amount": 20,
            }))),
            P1,
        );
        assert_eq!(find_instance(&state, &id).expect("the unit").damage, 0);
        assert!(i20(&start, &events, &state).is_empty());
        // Healed again at 0 damage: no `healed`, no move.
        let again = state.clone();
        let events = run_effect(
            &mut state,
            effects::heal(json_as(json!({
                "target": { "of": "instance", "instanceId": id },
                "amount": 20,
            }))),
            P1,
        );
        assert!(events.is_empty(), "{events:?}");
        assert!(i20(&again, &events, &state).is_empty());
    }

    #[test]
    fn i20_a_fresh_summon_anchors_at_zero() {
        let start = playing("i20-summon");
        let mut state = start.clone();
        let id = put(&mut state, "fx-1", slot(P1, Row::Units, 1), json!({})).id;
        let arrival = summoned(&id, Value::Null);
        assert!(i20(&start, std::slice::from_ref(&arrival), &state).is_empty());
        let hurt_on_arrival = with_damage(&state, &id, 2);
        only(
            &i20(&start, std::slice::from_ref(&arrival), &hurt_on_arrival),
            &id,
            &["I20 silent card damage"],
        );
        let hit = with_damage(&state, &id, 1);
        assert!(i20(&start, &[arrival, damage_event(&id, 1)], &hit).is_empty());
    }

    #[test]
    fn i20_vanilla_s_one_health_write_passes_through_the_transformed_re_anchor() {
        let (mut state, id) = hurt("i20-vanilla", 3);
        find_instance_mut(&mut state, &id).expect("the unit").buffs.health = 2;
        let start = state.clone();
        let events = run_effect(
            &mut state,
            effects::vanilla(json_as(json!({ "instanceId": id }))),
            P1,
        );
        assert_eq!(find_instance(&state, &id).expect("the unit").damage, 1);
        assert!(
            events
                .iter()
                .any(|event| matches!(event, GameEvent::Transformed { .. }))
        );
        assert!(i20(&start, &events, &state).is_empty());
        only(&i20(&start, &[], &state), &id, &["I20 silent card damage"]);
    }

    #[test]
    fn i20_a_card_that_leaves_the_field_drops_its_entry() {
        let (start, id) = hurt("i20-leaves", 2);
        let mut gone = start.clone();
        let mut card = find_instance(&gone, &id).expect("the unit").clone();
        move_to_zone(
            &mut gone,
            &mut card,
            OffFieldZone::Hand,
            MoveToZoneOptions::default(),
        );
        assert!(find_instance(&gone, &id).is_some_and(|c| c.zone.z() != ZoneName::Field));
        let mut monitor = create_invariant_monitor(&start);
        assert!(invariant("I20", monitor.after(&[], &gone)).is_empty());
        // Back on the field at 0 with no event: the old tally of 2 did not survive.
        assert!(
            invariant(
                "I20",
                monitor.after(&[], &{
                    let mut back = start.clone();
                    find_instance_mut(&mut back, &id).expect("the unit").damage = 0;
                    back
                })
            )
            .is_empty()
        );
    }

    #[test]
    fn i20_set_stats_a_reborn_return_a_flicker_a_rollback_and_a_glitch_reset_re_anchor() {
        let (start, id) = hurt("i20-anchors", 2);
        let cleared = with_damage(&start, &id, 0);
        let number: GameEvent = json_as(json!({
            "type": "numberChanged", "instanceId": id, "defId": "fx-1", "key": "health", "value": 5,
        }));
        let rolled: GameEvent = json_as(json!({
            "type": "rolledBack", "player": "p1", "turnsAgo": 1, "sides": ["p1"],
        }));
        let flicker: GameEvent = json_as(json!({
            "type": "flickered", "player": "p1", "instanceId": id, "defId": "fx-1",
            "row": "units", "lane": 1,
        }));
        for (name, events) in [
            ("numberChanged", vec![number]),
            ("rolledBack", vec![rolled]),
            ("flickered", vec![flicker]),
        ] {
            assert!(i20(&start, &events, &cleared).is_empty(), "{name}");
            assert_eq!(i20(&start, &[], &cleared).len(), 1, "{name} without its event");
        }
        // Reborn returns a card with its maximum health less 1 as damage, announced by its `summoned`.
        let (fresh, id) = hurt("i20-reborn", 0);
        let reborn = with_damage(&fresh, &id, 1);
        assert!(i20(&fresh, &[summoned(&id, json!("Reborn"))], &reborn).is_empty());
        assert_eq!(i20(&fresh, &[summoned(&id, Value::Null)], &reborn).len(), 1);
        // A Glitch's reset (R676) starts every tally again.
        let mut reset = cleared.clone();
        reset.resets = Some(start.resets.unwrap_or(0) + 1);
        assert!(i20(&start, &[], &reset).is_empty());
    }

    #[test]
    fn i20_a_planted_stored_damage_bump_is_caught_on_a_real_step() {
        let (start, id) = hurt("i20-plant", 1);
        let result = reduce(&start, &Action::new(ActionBody::EndTurn, P1, "i20-end"));
        assert!(result.error.is_none(), "{:?}", result.error);
        assert!(i20(&start, &result.events, &result.state).is_empty());
        let mut planted = result.state.clone();
        find_instance_mut(&mut planted, &id).expect("the unit").damage += 1;
        only(
            &i20(&start, &result.events, &planted),
            &id,
            &["I20 silent card damage", "§4.4"],
        );
    }
}

// I21 (#4508): no Spell changes a Unit Immune to Spells on the field (§6.1, R4453000), proved on
// synthetic events over a stand-in immune Unit, real Spells and Units, and the engine's board verbs.
mod i21 {
    use super::*;
    use jackioh_engine::effects::{SwapArgs, make_all_radiant, swap};
    use jackioh_engine::subsystems::board_history::{
        RollBackArgs, RollBackSides, record_board_snapshot, roll_back,
    };
    use jackioh_engine::testkit::seams::{DestroyMark, GameStep, RunCard, RunSpan, RunStream, push_stream};

    use jackioh_engine::zones::{MoveToZoneOptions, OffFieldZone, move_to_zone};

    use crate::rules::fixtures::freeze::{blizzard, frost, goad, register_freeze_fixtures, warded};
    use crate::rules::fixtures::harness::run_effect;
    use crate::rules::fixtures::run_record::{self, register_run_record_fixtures};

    const IMMUNE: &str = "stand-in (1) 4/4 Immune to Spells";
    const PLAIN: &str = "stand-in (1) 4/4";
    const SPELL: &str = "stand-in (0) Spell";
    const FIELD_SPELL: &str = "stand-in (0) Field Spell";

    /// I21 of one fabricated step from `before` to `after`, read as the fuzz reads it, with the run record
    /// the engine would keep of it (R5432000): the one its markers stand for (`RunStream::from_markers`),
    /// with the `inner` spans a game step would add over it and the destroy `marks` its lists would leave.
    fn i21_in(
        before: &GameState,
        events: &[GameEvent],
        after: &GameState,
        inner: &[RunSpan],
        marks: &[DestroyMark],
    ) -> Vec<String> {
        let mut monitor = create_invariant_monitor(before);
        monitor.before(before, before.active, &ActionBody::EndTurn);
        push_stream(
            RunStream::from_markers(&after.seed, events)
                .with_spans(inner)
                .with_marks(marks),
        );
        invariant("I21", monitor.after(events, after))
    }

    /// `i21_in` with the record the markers stand for alone.
    fn i21(before: &GameState, events: &[GameEvent], after: &GameState) -> Vec<String> {
        i21_in(before, events, after, &[], &[])
    }

    /// I21 of the step `act` takes on `s`, read off the run record the engine kept of it (R5432000).
    fn i21_of(s: &mut Scenario, act: impl FnOnce(&mut Scenario)) -> Vec<String> {
        let before = s.state().clone();
        let mut monitor = create_invariant_monitor(&before);
        monitor.before(&before, before.active, &ActionBody::EndTurn);
        act(s);
        invariant("I21", monitor.after(s.last_events(), s.state()))
    }

    /// The record of a game step over `range` of a fabricated list.
    fn game(range: std::ops::Range<usize>, step: GameStep) -> RunSpan {
        RunSpan::game(range, step)
    }

    /// The record of `def_id`'s list, run by the card `id`, over `range` of a fabricated list.
    fn by_card(range: std::ops::Range<usize>, id: &str, def_id: &str) -> RunSpan {
        RunSpan::card(range, RunCard::named(id, def_id))
    }

    /// p1's first main phase with an immune stand-in in p2's unit zone 1, and its id.
    fn immune_board(seed: &str) -> (GameState, String) {
        let mut state = playing(seed);
        let id = put(&mut state, IMMUNE, slot(P2, Row::Units, 1), json!({})).id;
        (state, id)
    }

    /// `state` with `id` moved off the field to `to`.
    fn moved(state: &GameState, id: &str, to: OffFieldZone) -> GameState {
        let mut moved = state.clone();
        let mut card = find_instance(&moved, id).expect("the Unit").clone();
        move_to_zone(&mut moved, &mut card, to, MoveToZoneOptions::default());
        assert!(find_instance(&moved, id).is_some_and(|card| card.zone.z() != ZoneName::Field));
        moved
    }

    /// The marker of `def_id`'s hook beginning to resolve (R2783000).
    fn marker(def_id: &str) -> GameEvent {
        marker_of("i21-source", def_id)
    }

    /// The marker of the card `source_id`'s hook, running `def_id`'s text.
    fn marker_of(source_id: &str, def_id: &str) -> GameEvent {
        json_as(json!({
            "type": "hookResolving",
            "sourceId": source_id,
            "defId": def_id,
            "controller": "p1",
            "hook": "cry",
        }))
    }

    /// `effect` applied as p1's with no card of its own and settled, as a card's effect is (§10.3).
    fn settled(state: &mut GameState, effect: Effect) -> Vec<GameEvent> {
        let mut events: Vec<GameEvent> = Vec::new();
        let mut rng = Rng::new(&state.seed.clone(), state.rng_cursor);
        {
            let mut sink = EngineSink::new(state, &mut events, &mut rng);
            {
                let options = HookOptions {
                    controller: Some(P1),
                    ..Default::default()
                };
                let mut ctx = make_context(&mut sink, None, options);
                (effect.apply)(&mut ctx);
            }
            settle(&mut sink, SettleOptions::default());
        }
        state.rng_cursor = rng.cursor();
        events
    }

    fn buffed(id: &str) -> GameEvent {
        json_as(json!({ "type": "buffed", "instanceId": id, "attack": 1, "health": 1 }))
    }

    fn trap_fired() -> GameEvent {
        json_as(json!({
            "type": "trapFired",
            "instanceId": "i21-trap",
            "defId": "stand-in (0) Trap",
            "controller": "p2",
            "row": "backrow",
            "lane": 1,
        }))
    }

    fn control_changed(id: &str) -> GameEvent {
        json_as(json!({
            "type": "controlChanged",
            "instanceId": id,
            "controller": "p1",
            "row": "units",
            "lane": 1,
        }))
    }

    #[test]
    fn i21_a_spell_s_change_to_an_immune_field_unit_is_one_finding_per_unit() {
        let (state, id) = immune_board("i21-spell");
        // A buff and a hit in one Spell's run: one finding, naming the Unit, the event and the Spell.
        let hit = [marker(SPELL), buffed(&id), damage_event(&id, 1)];
        only(
            &i21(&state, &hit, &state),
            &id,
            &[
                "I21 Spell reached Immune to Spells",
                "buffed",
                SPELL,
                "§6.1",
                "R4453000",
            ],
        );
        // Each other kind of change, alone.
        let changes: [(&str, GameEvent); 3] = [
            (
                "keywordGranted",
                json_as(
                    json!({ "type": "keywordGranted", "instanceId": id, "keyword": { "kind": "Taunt" } }),
                ),
            ),
            (
                "counterChanged",
                json_as(
                    json!({ "type": "counterChanged", "instanceId": id, "counter": "plague", "value": 1 }),
                ),
            ),
            (
                "transformed",
                json_as(json!({
                    "type": "transformed",
                    "instanceId": id,
                    "fromDefId": IMMUNE,
                    "toDefId": PLAIN,
                    "newInstanceId": "i21-new",
                })),
            ),
        ];
        for (kind, event) in changes {
            only(
                &i21(&state, &[marker(SPELL), event], &state),
                &id,
                &["I21 Spell reached Immune to Spells", kind],
            );
        }
        // Two immune Units reached are two findings; a plain Unit reached is none.
        let mut two = state.clone();
        let other = put(&mut two, IMMUNE, slot(P1, Row::Units, 2), json!({})).id;
        let plain_id = put(&mut two, PLAIN, slot(P2, Row::Units, 3), json!({})).id;
        let found = i21(
            &two,
            &[marker(SPELL), buffed(&id), buffed(&other), buffed(&plain_id)],
            &two,
        );
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(found[0].contains(&id) && found[1].contains(&other), "{found:?}");
        // An `after` with no `before` judges nothing.
        let mut unprimed = create_invariant_monitor(&state);
        assert_eq!(
            invariant("I21", unprimed.after(&hit, &state)),
            Vec::<String>::new()
        );
    }

    #[test]
    fn i21_a_unit_s_cry_a_field_spell_s_and_a_trap_s_change_are_clean() {
        let (state, id) = immune_board("i21-clean");
        assert_eq!(
            i21(&state, &[buffed(&id)], &state),
            Vec::<String>::new(),
            "no card running"
        );
        for runner in [PLAIN, FIELD_SPELL] {
            assert_eq!(
                i21(&state, &[marker(runner), buffed(&id)], &state),
                Vec::<String>::new(),
                "{runner}"
            );
        }
        // A trap fired inside a Spell's run runs its own effects.
        let trapped = [marker(SPELL), trap_fired(), buffed(&id)];
        assert_eq!(i21(&state, &trapped, &state), Vec::<String>::new());
        // A turn edge ends the Spell's run.
        let ended: GameEvent =
            json_as(json!({ "type": "turnEnded", "player": "p1", "turn": state.turn, "unspentMana": 0 }));
        assert_eq!(
            i21(&state, &[marker(SPELL), ended, buffed(&id)], &state),
            Vec::<String>::new()
        );
        // A Unit's marker after the Spell's ends its run, and a Spell's after a Unit's begins one.
        let after_unit = [marker(SPELL), marker(PLAIN), buffed(&id)];
        assert_eq!(i21(&state, &after_unit, &state), Vec::<String>::new());
        let after_spell = [marker(PLAIN), marker(SPELL), buffed(&id)];
        only(&i21(&state, &after_spell, &state), &id, &["I21", SPELL]);
    }

    /// freeze.rs's board: `active`'s turn with the given hands and fields over the freeze fixtures.
    fn freeze_board(p1_hand: Value, p1_field: Value, p2_field: Value) -> Scenario {
        register_freeze_fixtures();
        let library = json!([plain.id, plain.id, plain.id, plain.id]);
        scenario(json!({
            "seed": "i21-freeze",
            "active": "p1",
            "p1": { "hand": p1_hand, "field": p1_field, "library": library },
            "p2": { "hand": [plain.id], "field": p2_field, "library": library },
        }))
    }

    #[test]
    fn i21_a_real_spell_passes_an_immune_unit_by_and_a_unit_s_cry_reaches_it() {
        let mut s = freeze_board(
            json!([blizzard.id, frost.id]),
            json!([]),
            json!([{ "def": plain.id, "lane": 4 }, { "def": warded.id, "lane": 5 }]),
        );
        let (exposed, immune) = (
            s.unit(P2, 4).expect("the plain Unit").id,
            s.unit(P2, 5).expect("the warded Unit").id,
        );
        let found = i21_of(&mut s, |s| {
            s.play(blizzard.id.as_str(), json!({}));
        });
        assert_eq!(found, Vec::<String>::new());
        assert!(
            s.card(exposed.as_str()).frozen.is_some(),
            "the Spell froze the plain Unit"
        );
        assert!(
            s.card(immune.as_str()).frozen.is_none(),
            "and passed the immune one by"
        );
        let found = i21_of(&mut s, |s| {
            s.play(frost.id.as_str(), json!({ "zone": 1 }));
        });
        assert_eq!(found, Vec::<String>::new());
        assert!(
            s.card(immune.as_str()).frozen.is_some(),
            "a Unit's Cry reaches it"
        );
    }

    #[test]
    fn i21_a_spell_s_buff_on_an_immune_card_in_a_hand_is_clean() {
        let mut state = playing("i21-hand");
        let held = new_instance(&mut state, IMMUNE, P2, Zone::Hand { player: P2 });
        let id = held.id.clone();
        state.players[P2].hand.push(held);
        assert_eq!(
            i21(&state, &[marker(SPELL), buffed(&id)], &state),
            Vec::<String>::new()
        );
    }

    #[test]
    fn i21_a_unit_whose_immunity_the_step_took_is_not_judged() {
        let mut before = playing("i21-taken");
        let id = put(&mut before, PLAIN, slot(P2, Row::Units, 1), json!({})).id;
        find_instance_mut(&mut before, &id)
            .expect("the Unit")
            .granted_keywords = vec![Keyword::ImmuneToSpells];
        let mut after = before.clone();
        find_instance_mut(&mut after, &id)
            .expect("the Unit")
            .granted_keywords = Vec::new();
        let hit = [marker(SPELL), buffed(&id)];
        assert_eq!(i21(&before, &hit, &after), Vec::<String>::new());
        // With it kept, the buff is a reach.
        only(&i21(&before, &hit, &before), &id, &["I21", "buffed"]);
        // Immune only as the step ends is not judged either: it was not immune as it began.
        assert_eq!(i21(&after, &hit, &before), Vec::<String>::new());
    }

    #[test]
    fn i21_a_unit_gone_from_the_field_is_judged_by_its_own_immunity() {
        let (before, id) = immune_board("i21-gone");
        let after = moved(&before, &id, OffFieldZone::Graveyard);
        let destroyed: GameEvent = json_as(json!({
            "type": "destroyed",
            "instanceId": id,
            "defId": IMMUNE,
            "owner": "p2",
            "controller": "p2",
            "attack": 4,
            "maxHealth": 4,
        }));
        only(
            &i21(&before, &[marker(SPELL), destroyed], &after),
            &id,
            &["I21", "destroyed"],
        );
    }

    #[test]
    fn i21_a_card_played_inside_a_spell_s_run_runs_its_own_play() {
        let (state, id) = immune_board("i21-played");
        let played: GameEvent = json_as(json!({
            "type": "cardPlayed",
            "player": "p1",
            "instanceId": "i21-played",
            "defId": PLAIN,
            "costPaid": 1,
        }));
        let resolved: GameEvent = json_as(json!({
            "type": "cardResolved",
            "player": "p1",
            "instanceId": "i21-played",
            "defId": PLAIN,
            "permanent": true,
            "costPaid": 1,
        }));
        // Inside the nested play, before its own marker: its arrival and unmarked hooks are no Spell's.
        let nested = [marker(SPELL), played.clone(), buffed(&id)];
        assert_eq!(i21(&state, &nested, &state), Vec::<String>::new());
        // Once it resolves, the Spell's run goes on.
        let resumed = [marker(SPELL), played.clone(), resolved.clone(), buffed(&id)];
        only(&i21(&state, &resumed, &state), &id, &["I21", "buffed", SPELL]);
        // A Unit's run that a cast Spell interrupted goes on as the Unit's (a Cast on draw inside a
        // start-of-turn hook): the Spell's own run is judged, the Unit's after it is not.
        let cast: GameEvent = json_as(json!({
            "type": "cardPlayed",
            "player": "p1",
            "instanceId": "i21-cast",
            "defId": SPELL,
            "costPaid": 0,
        }));
        let cast_resolved: GameEvent = json_as(json!({
            "type": "cardResolved",
            "player": "p1",
            "instanceId": "i21-cast",
            "defId": SPELL,
            "permanent": false,
            "costPaid": 0,
        }));
        let inside_unit = [
            marker(PLAIN),
            cast.clone(),
            marker_of("i21-cast", SPELL),
            cast_resolved.clone(),
            damage_event(&id, 1),
        ];
        assert_eq!(i21(&state, &inside_unit, &state), Vec::<String>::new());
        let reached = [
            marker(PLAIN),
            cast,
            marker_of("i21-cast", SPELL),
            buffed(&id),
            cast_resolved,
        ];
        only(&i21(&state, &reached, &state), &id, &["I21", "buffed", SPELL]);
    }

    #[test]
    fn r4863000_a_killerless_death_in_a_play_a_unit_cast_is_its_casting_card_s_mark_and_i21_allows_it() {
        let (before, id) = immune_board("r4863000");
        let after = moved(&before, &id, OffFieldZone::Graveyard);
        let death = |killer: Option<&str>| -> GameEvent {
            json_as(json!({
                "type": "destroyed",
                "instanceId": id,
                "defId": IMMUNE,
                "owner": "p2",
                "controller": "p2",
                "attack": 4,
                "maxHealth": 4,
                "killerId": killer,
            }))
        };
        let cast: GameEvent = json_as(json!({
            "type": "cardPlayed",
            "player": "p1",
            "instanceId": "i21-cast",
            "defId": SPELL,
            "costPaid": 0,
        }));
        let cast_resolved: GameEvent = json_as(json!({
            "type": "cardResolved",
            "player": "p1",
            "instanceId": "i21-cast",
            "defId": SPELL,
            "permanent": false,
            "costPaid": 0,
        }));
        let inside = |outer: Option<&str>, killer: Option<&str>| -> Vec<GameEvent> {
            outer
                .map(marker)
                .into_iter()
                .chain([
                    cast.clone(),
                    marker_of("i21-cast", SPELL),
                    death(killer),
                    cast_resolved.clone(),
                ])
                .collect()
        };
        // A Unit's hook marked the immune Unit destroyed (R59), then cast a Spell before any state check:
        // the Spell's state check collects the Unit's mark, with no killer and no marker of its own. The
        // record holds the death as the state check's, and the mark as the Unit's list's (R5432000).
        assert_eq!(
            i21_in(
                &before,
                &inside(Some(PLAIN), None),
                &after,
                &[game(3..4, GameStep::StateCheck)],
                &[DestroyMark::new(&id, 1, RunCard::named("i21-source", PLAIN))],
            ),
            Vec::<String>::new()
        );
        // Cast inside a Spell's run, or played by a seat with no run open, the death is the Spell's.
        only(
            &i21(&before, &inside(Some(SPELL), None), &after),
            &id,
            &["I21", "destroyed", SPELL],
        );
        only(
            &i21(&before, &inside(None, None), &after),
            &id,
            &["I21", "destroyed", SPELL],
        );
        // A death that names its killer is a hit's, judged where the hit landed, not a collected mark.
        only(
            &i21(&before, &inside(Some(PLAIN), Some("i21-cast")), &after),
            &id,
            &["I21", "destroyed", SPELL],
        );
    }

    #[test]
    fn i21_a_spell_set_face_down_runs_as_a_trap_as_it_is_set_and_as_it_reveals() {
        let (before, id) = immune_board("i21-set");
        let mut set = before.clone();
        let card = put(&mut set, SPELL, slot(P1, Row::Backrow, 1), json!({}));
        find_instance_mut(&mut set, &card.id)
            .expect("the set Spell")
            .set_as = Some(SetAs {
            reveal: RevealAt::Cloaked,
            set_turn: set.turn,
            echo: None,
            revealing: Some(true),
        });
        // Set as the step began, and revealing in it (M #99's row, R3806000).
        let reveal = [marker_of(&card.id, SPELL), buffed(&id)];
        assert_eq!(i21(&set, &reveal, &set), Vec::<String>::new());
        // Set only as the step ends: resolved as it was set, under Paranoia.
        assert_eq!(i21(&before, &reveal, &set), Vec::<String>::new());
        // Fired as a trap in the step, and gone to its graveyard by its end.
        let fired: GameEvent = json_as(json!({
            "type": "trapFired",
            "instanceId": card.id,
            "defId": SPELL,
            "controller": "p1",
            "row": "backrow",
            "lane": 1,
        }));
        let revealed = [fired, marker_of(&card.id, SPELL), buffed(&id)];
        assert_eq!(i21(&before, &revealed, &before), Vec::<String>::new());
        // The same Spell face-up is a Spell.
        let mut face_up = set.clone();
        find_instance_mut(&mut face_up, &card.id)
            .expect("the Spell")
            .set_as = None;
        only(&i21(&face_up, &reveal, &face_up), &id, &["I21", "buffed"]);
    }

    #[test]
    fn i21_runs_on_i14_s_branches() {
        let (state, id) = immune_board("i21-i14");
        let hit = [marker(SPELL), buffed(&id)];
        let branch = |state: &GameState, action: &Action| -> ReduceResult {
            let mut result = reduce(state, action);
            result.events.extend(hit.iter().cloned());
            push_stream(RunStream::from_markers(&state.seed, &result.events));
            result
        };
        let found: Vec<String> = listed_refused(&state, P1, &[ActionBody::EndTurn], branch)
            .into_iter()
            .filter(|finding| finding.contains("I21"))
            .collect();
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].starts_with("I14 branch:"), "{}", found[0]);
        assert!(
            found[0].contains("I21 Spell reached Immune to Spells"),
            "{}",
            found[0]
        );
        assert!(found[0].contains(&id), "{}", found[0]);
        // The plain reducer's branch reaches nothing.
        let clean: Vec<String> = listed_refused(&state, P1, &[ActionBody::EndTurn], reduce)
            .into_iter()
            .filter(|finding| finding.contains("I21"))
            .collect();
        assert_eq!(clean, Vec::<String>::new());
    }

    /// R5359001: a Fuse's GIGA growth in a Spell's run (S+ Supernova's Alnilam) bounces what the kept card
    /// now covers, an immune Unit among it, and I21 allows the bounce after the growing `fused`; with no
    /// growth before it, the Spell's bounce is a reach.
    #[test]
    fn r5359001_a_giga_growth_bounces_an_immune_unit_and_i21_allows_it() {
        let mut state = playing("r5359001-i21");
        let id = put(&mut state, IMMUNE, slot(P1, Row::Units, 2), json!({})).id;
        let before = state.clone();
        let mut after = moved(&before, &id, OffFieldZone::Hand);
        let kept = grown_giga(&mut after, 1);
        let bounce = bounced_event(&id, IMMUNE, "p1");
        assert_eq!(
            i21(
                &before,
                &[
                    marker(SPELL),
                    fused_event("i21-gone", &kept, "fx-1"),
                    bounce.clone()
                ],
                &after
            ),
            Vec::<String>::new()
        );
        only(
            &i21(&before, &[marker(SPELL), bounce], &after),
            &id,
            &["I21", "bounced"],
        );
    }

    #[test]
    fn r4508001_a_board_swap_a_rotation_and_a_restore_carry_an_immune_unit_and_i21_allows_it() {
        let (before, id) = immune_board("r4508001");
        // A Spell's board swap carries it to p1's side, immune still.
        let mut swapped = before.clone();
        let mut events = vec![marker(SPELL)];
        events.extend(run_effect(
            &mut swapped,
            swap(SwapArgs {
                what: Some(SwapWhat::Board),
            }),
            P1,
        ));
        let card = find_instance(&swapped, &id).expect("still on the field");
        assert_eq!(card.controller, P1);
        assert!(
            events.iter().any(
                |event| matches!(event, GameEvent::ControlChanged { instance_id, .. } if *instance_id == id)
            ),
            "{events:?}"
        );
        assert_eq!(i21(&before, &events, &swapped), Vec::<String>::new());
        // A rotation's carry and a restore's bounce, inside their windows.
        let rotated: GameEvent = json_as(json!({ "type": "rotated", "direction": "left" }));
        assert_eq!(
            i21(&before, &[marker(SPELL), rotated, control_changed(&id)], &swapped),
            Vec::<String>::new()
        );
        let bounced: GameEvent =
            json_as(json!({ "type": "bounced", "instanceId": id, "defId": IMMUNE, "owner": "p2" }));
        let rolled: GameEvent =
            json_as(json!({ "type": "rolledBack", "player": "p1", "turnsAgo": 0, "sides": ["p2"] }));
        let back = moved(&before, &id, OffFieldZone::Hand);
        assert_eq!(
            i21(&before, &[marker(SPELL), rolled, bounced.clone()], &back),
            Vec::<String>::new()
        );
        // A real restore of the board as a snapshot held it, before the Unit arrived: to its hand.
        let mut snapshotted = playing("r4508001-restore");
        snapshotted.board_history = None;
        record_board_snapshot(&mut snapshotted);
        let mut restored_before = snapshotted.clone();
        let later = put(&mut restored_before, IMMUNE, slot(P2, Row::Units, 1), json!({})).id;
        let mut restored = restored_before.clone();
        let rollback = roll_back(RollBackArgs {
            turns_ago: 0,
            sides: RollBackSides::Both,
        });
        let mut events = vec![marker(SPELL)];
        events.extend(run_effect(&mut restored, rollback, P1));
        assert_eq!(
            find_instance(&restored, &later).expect("in a hand").zone,
            Zone::Hand { player: P2 }
        );
        assert_eq!(i21(&restored_before, &events, &restored), Vec::<String>::new());
        // A bare carry, and one after the Spell's next marker, are reaches.
        only(
            &i21(&before, &[marker(SPELL), control_changed(&id)], &swapped),
            &id,
            &["I21", "controlChanged"],
        );
        let rotated: GameEvent = json_as(json!({ "type": "rotated", "direction": "left" }));
        only(
            &i21(
                &before,
                &[marker(SPELL), rotated, marker(SPELL), control_changed(&id)],
                &swapped,
            ),
            &id,
            &["I21", "controlChanged"],
        );
        // A restore's window lets no buff through.
        let rolled: GameEvent =
            json_as(json!({ "type": "rolledBack", "player": "p1", "turnsAgo": 0, "sides": ["p2"] }));
        only(
            &i21(&before, &[marker(SPELL), rolled, buffed(&id)], &before),
            &id,
            &["I21", "buffed"],
        );
    }

    #[test]
    fn r4508002_a_spell_s_forced_attack_a_melee_and_the_ai_s_turn_are_attacks_and_i21_allows_them() {
        // A real Spell's forced attack: the immune Unit attacks the enemy hero (R53).
        let mut s = freeze_board(
            json!([goad.id]),
            json!([{ "def": warded.id, "lane": 1 }]),
            json!([]),
        );
        let attacker = s.unit(P1, 1).expect("the warded Unit").id;
        let health = s.state().players.p2.hero.health;
        let found = i21_of(&mut s, |s| {
            s.play(goad.id.as_str(), json!({}));
        });
        assert!(
            s.last_events().iter().any(|event| matches!(
                event,
                GameEvent::AttackDeclared { attacker_id, forced: true, .. } if *attacker_id == attacker
            )),
            "{:?}",
            s.last_events()
        );
        assert!(
            s.state().players.p2.hero.health < health,
            "the forced attack happened"
        );
        assert_eq!(found, Vec::<String>::new());
        // As the target of a forced attack, struck and destroyed by the attacking Unit.
        let (state, id) = immune_board("r4508002");
        let declared: GameEvent = json_as(json!({
            "type": "attackDeclared",
            "attackerId": "i21-attacker",
            "targetId": id,
            "forced": true,
        }));
        let destroyed: GameEvent = json_as(json!({
            "type": "destroyed",
            "instanceId": id,
            "defId": IMMUNE,
            "owner": "p2",
            "controller": "p2",
            "attack": 4,
            "maxHealth": 4,
        }));
        let struck = [marker(SPELL), declared.clone(), damage_event(&id, 4), destroyed];
        assert_eq!(
            i21_in(&state, &struck, &state, &[game(1..4, GameStep::Combat)], &[]),
            Vec::<String>::new()
        );
        // The AI's turn (M+ #18) plays its own actions, a switch among them.
        let engaged: GameEvent =
            json_as(json!({ "type": "autopilotEngaged", "player": "p1", "turn": state.turn }));
        let switched: GameEvent =
            json_as(json!({ "type": "positionSwitched", "instanceId": id, "position": "DEF" }));
        assert_eq!(
            i21(&state, &[marker(SPELL), engaged, switched], &state),
            Vec::<String>::new()
        );
        // The attack's window ends at the Spell's next marker: a buff there is a reach.
        only(
            &i21_in(
                &state,
                &[marker(SPELL), declared, marker(SPELL), buffed(&id)],
                &state,
                &[game(1..2, GameStep::Combat)],
                &[],
            ),
            &id,
            &["I21", "buffed"],
        );
    }

    #[test]
    fn r4508005_the_state_check_s_switch_out_of_defense_and_an_affliction_s_tick_are_no_spell_s_and_i21_allows_them()
     {
        let (state, id) = immune_board("r4508005");
        // §4.5 step 1: a Spell's run brings in what bars Defense, and the state check switches the Unit out.
        let switched: GameEvent =
            json_as(json!({ "type": "positionSwitched", "instanceId": id, "position": "ATK" }));
        let mut barred = state.clone();
        find_instance_mut(&mut barred, &id)
            .expect("the immune Unit")
            .granted_keywords
            .push(Keyword::CantDefend);
        assert_eq!(
            i21_in(
                &state,
                &[marker(SPELL), switched.clone()],
                &barred,
                &[game(1..2, GameStep::StateCheck)],
                &[],
            ),
            Vec::<String>::new()
        );
        // With nothing barring Defense, the switch is the Spell's.
        only(
            &i21(&state, &[marker(SPELL), switched], &state),
            &id,
            &["I21", "positionSwitched"],
        );
        // A Burn tick and the Burn's removal, and a Toxic tick, sourceless (R4154000, R3540001).
        let tick = |via: &str, absorbed: bool| -> GameEvent {
            if absorbed {
                json_as(json!({
                    "type": "damageAbsorbed",
                    "sourceId": null,
                    "targetId": id,
                    "absorbed": 1,
                    "combat": false,
                    "via": via,
                }))
            } else {
                json_as(json!({
                    "type": "damage",
                    "sourceId": null,
                    "targetId": id,
                    "amount": 1,
                    "combat": false,
                    "via": via,
                }))
            }
        };
        let cleared: GameEvent =
            json_as(json!({ "type": "counterChanged", "instanceId": id, "counter": "burn", "value": 0 }));
        for absorbed in [false, true] {
            let burn = [marker(SPELL), tick("Burn", absorbed), cleared.clone()];
            assert_eq!(
                i21_in(&state, &burn, &state, &[game(1..3, GameStep::Turn)], &[]),
                Vec::<String>::new(),
                "{absorbed}"
            );
            let toxic = [marker(SPELL), tick("Toxic", absorbed)];
            assert_eq!(
                i21_in(&state, &toxic, &state, &[game(1..2, GameStep::Turn)], &[]),
                Vec::<String>::new(),
                "{absorbed}"
            );
        }
        // A Burn cleared with no tick before it, and a hit with a source, are the Spell's.
        only(
            &i21(&state, &[marker(SPELL), cleared], &state),
            &id,
            &["I21", "counterChanged"],
        );
        let sourced: GameEvent = json_as(json!({
            "type": "damage",
            "sourceId": "i21-source",
            "targetId": id,
            "amount": 1,
            "combat": false,
            "via": "Burn",
        }));
        only(
            &i21(&state, &[marker(SPELL), sourced], &state),
            &id,
            &["I21", "damage"],
        );
    }

    #[test]
    fn r4828001_the_settle_collecting_an_affliction_s_kill_is_no_spell_s_and_i21_allows_it() {
        let (before, id) = immune_board("r4828001");
        let after = moved(&before, &id, OffFieldZone::Graveyard);
        // The turn ends, a Spell's hand trigger runs (S #34 Drone Core VIII's Float), then Burn or
        // Toxic ticks on the immune Unit and the settle after it collects the kill, with no killer
        // and no marker of its own (fuzz Radiant rotation, seed 4 with C #3, C #98, S #148, S #169).
        let ended: GameEvent =
            json_as(json!({ "type": "turnEnded", "player": "p1", "turn": before.turn, "unspentMana": 0 }));
        let hand_trigger: GameEvent = json_as(json!({
            "type": "hookResolving",
            "sourceId": "i21-held",
            "defId": SPELL,
            "controller": "p1",
            "hook": "whenever",
        }));
        let tick = |target: &str, via: &str, amount: i32, absorbed: bool| -> GameEvent {
            if absorbed {
                json_as(json!({
                    "type": "damageAbsorbed",
                    "sourceId": null,
                    "targetId": target,
                    "absorbed": amount,
                    "combat": false,
                    "via": via,
                }))
            } else {
                json_as(json!({
                    "type": "damage",
                    "sourceId": null,
                    "targetId": target,
                    "amount": amount,
                    "combat": false,
                    "via": via,
                }))
            }
        };
        let cleared: GameEvent =
            json_as(json!({ "type": "counterChanged", "instanceId": id, "counter": "burn", "value": 0 }));
        let death = |killer: Option<&str>| -> GameEvent {
            json_as(json!({
                "type": "destroyed",
                "instanceId": id,
                "defId": IMMUNE,
                "owner": "p2",
                "controller": "p2",
                "attack": 4,
                "maxHealth": 4,
                "killerId": killer,
            }))
        };
        let burned = [
            ended.clone(),
            hand_trigger.clone(),
            tick(&id, "Burn", 5, false),
            cleared.clone(),
            death(None),
        ];
        assert_eq!(
            i21_in(&before, &burned, &after, &[game(2..5, GameStep::Turn)], &[]),
            Vec::<String>::new()
        );
        // The tick's reading allows the kill alone, whatever the `destroyed`'s max health reads: a
        // hit of 1 against a max health of 4 leaves the layers' reading (R4599008) out of it.
        let poisoned = [marker(SPELL), tick(&id, "Toxic", 1, false), death(None)];
        assert_eq!(
            i21_in(&before, &poisoned, &after, &[game(1..3, GameStep::Turn)], &[]),
            Vec::<String>::new()
        );
        // A hit the tick never landed, a tick on another Unit, a tick before the Spell's own marker
        // and a death credited to the running Spell (R4599001) leave the death the Spell's.
        let absorbed = [
            hand_trigger.clone(),
            tick(&id, "Burn", 5, true),
            cleared,
            death(None),
        ];
        let elsewhere = [
            hand_trigger.clone(),
            tick("i21-other", "Burn", 5, false),
            death(None),
        ];
        let earlier = [tick(&id, "Toxic", 1, false), hand_trigger.clone(), death(None)];
        let killed = [hand_trigger, tick(&id, "Burn", 5, false), death(Some("i21-held"))];
        // The record holds each tick as the turn's end's, where the engine runs it (R5432000).
        let turn_end: [&[RunSpan]; 4] = [
            &[game(1..3, GameStep::Turn)],
            &[],
            &[],
            &[game(1..2, GameStep::Turn)],
        ];
        for (events, inner) in [&absorbed[..], &elsewhere, &earlier, &killed]
            .into_iter()
            .zip(turn_end)
        {
            only(
                &i21_in(&before, events, &after, inner, &[]),
                &id,
                &["I21", "destroyed", SPELL],
            );
        }
    }

    #[test]
    fn r4623000_the_state_check_s_evolution_of_an_immune_unit_is_no_spell_s_and_i21_allows_it() {
        use crate::rules::fixtures::evolution::{FULL, register_evolution_fixtures};

        // p1's "Evolves when all your unit zones are full" Unit, Immune to Spells, one zone short of full.
        let mut state = playing("r4623000");
        register_evolution_fixtures();
        let id = put(&mut state, FULL, slot(P1, Row::Units, 1), json!({})).id;
        find_instance_mut(&mut state, &id)
            .expect("the evolving Unit")
            .granted_keywords
            .push(Keyword::ImmuneToSpells);
        let beside = put(&mut state, PLAIN, slot(P1, Row::Units, 2), json!({})).id;
        for lane in 3..UNIT_ZONES {
            put(&mut state, PLAIN, slot(P1, Row::Units, lane), json!({}));
        }
        // A Spell's summon fills the row, and the settled state check evolves the Unit by its own
        // condition (R3536001): its `evolved` lands in the Spell's run, before any marker of its own.
        let mut after = state.clone();
        let mut events = vec![marker(SPELL)];
        events.extend(settled(
            &mut after,
            effects::summon(json_as(json!({ "defId": PLAIN }))),
        ));
        assert_eq!(
            find_instance(&after, &id).and_then(|card| card.evolved),
            Some(true)
        );
        let evolved = events
            .iter()
            .position(|event| matches!(event, GameEvent::Evolved { instance_id, .. } if *instance_id == id))
            .expect("the state check evolved it");
        assert!(
            !events[1..evolved]
                .iter()
                .any(|event| matches!(event, GameEvent::HookResolving { .. })),
            "{events:?}"
        );
        assert_eq!(
            i21_in(
                &state,
                &events,
                &after,
                &[game(evolved..events.len(), GameStep::StateCheck)],
                &[]
            ),
            Vec::<String>::new()
        );
        // With its condition not holding after the step, the `evolved` is the Spell's (its `evolve` verb).
        let opened = moved(&after, &beside, OffFieldZone::Graveyard);
        only(&i21(&state, &events, &opened), &id, &["I21", "evolved"]);
    }

    #[test]
    fn r5297000_an_immune_unit_s_own_evolve_text_after_the_state_check_evolved_it_is_no_spell_s() {
        use crate::rules::fixtures::evolution::{FULL, register_evolution_fixtures};

        // R4623000's board: p1's "Evolves when all your unit zones are full" Unit, Immune to Spells, one
        // zone short of full; a Spell's summon fills the row and the settled state check evolves it.
        let mut state = playing("r5297000");
        register_evolution_fixtures();
        let id = put(&mut state, FULL, slot(P1, Row::Units, 1), json!({})).id;
        find_instance_mut(&mut state, &id)
            .expect("the evolving Unit")
            .granted_keywords
            .push(Keyword::ImmuneToSpells);
        for lane in 2..UNIT_ZONES {
            put(&mut state, PLAIN, slot(P1, Row::Units, lane), json!({}));
        }
        let mut after = state.clone();
        let mut events = vec![marker(SPELL)];
        events.extend(settled(
            &mut after,
            effects::summon(json_as(json!({ "defId": PLAIN }))),
        ));
        let evolved = events
            .iter()
            .position(|event| matches!(event, GameEvent::Evolved { instance_id, .. } if *instance_id == id))
            .expect("the state check evolved it");
        // Its Evolve text runs with no marker of its own (C+ #49 Jay Fungus's "Evolve: Gain Poisonous",
        // fuzz seed 11717), so what it does to its own card follows the `evolved` in the Spell's run.
        let gain = || -> GameEvent {
            json_as(json!({ "type": "keywordGranted", "instanceId": id, "keyword": { "kind": "Poisonous" } }))
        };
        let mut own = events.clone();
        own.insert(evolved + 1, gain());
        // The record: the state check's, and inside it the evolved Unit's own list (R5432000).
        assert_eq!(
            i21_in(
                &state,
                &own,
                &after,
                &[
                    by_card(evolved + 1..evolved + 2, &id, FULL),
                    game(evolved..own.len(), GameStep::StateCheck),
                ],
                &[]
            ),
            Vec::<String>::new()
        );
        // Before its `evolved`, or after another run's marker, the same grant is the Spell's.
        let mut early = events.clone();
        early.insert(evolved, gain());
        only(
            &i21(&state, &early, &after),
            &id,
            &["I21", "keywordGranted", SPELL],
        );
        let mut marked = events.clone();
        marked.insert(evolved + 1, marker(SPELL));
        marked.insert(evolved + 2, gain());
        only(
            &i21_in(
                &state,
                &marked,
                &after,
                &[game(evolved..evolved + 1, GameStep::StateCheck)],
                &[],
            ),
            &id,
            &["I21", "keywordGranted", SPELL],
        );
    }

    #[test]
    fn r4508003_tears_of_the_kwzki_tree_s_world_makes_an_immune_unit_radiant_and_i21_allows_it() {
        let (before, id) = immune_board("r4508003");
        let mut after = before.clone();
        let mut events = vec![marker(SPELL)];
        events.extend(settled(&mut after, make_all_radiant()));
        assert!(find_instance(&after, &id).expect("on the field").radiant);
        assert!(
            events.iter().any(
                |event| matches!(event, GameEvent::RadiantSet { instance_id, .. } if *instance_id == id)
            ),
            "{events:?}"
        );
        assert_eq!(after.radiant_world, Some(true));
        assert_eq!(i21(&before, &events, &after), Vec::<String>::new());
        // Outside that world the same `radiantSet` is a reach.
        let mut no_world = after.clone();
        no_world.radiant_world = None;
        only(&i21(&before, &events, &no_world), &id, &["I21", "radiantSet"]);
    }

    /// R4599001, R4599008: the `destroyed` of the immune stand-in, its max health at death `max_health`.
    fn died(id: &str, killer: Option<&str>, max_health: i32) -> GameEvent {
        json_as(json!({
            "type": "destroyed",
            "instanceId": id,
            "defId": IMMUNE,
            "owner": "p2",
            "controller": "p2",
            "attack": 4,
            "maxHealth": max_health,
            "killerId": killer,
        }))
    }

    #[test]
    fn r4599001_a_death_naming_its_killer_in_a_spell_s_run_is_the_hit_s_and_i21_allows_it() {
        let (state, id) = immune_board("r4599001");
        let gone = moved(&state, &id, OffFieldZone::Graveyard);
        // The lethal hit was credited to a Unit (R42): it is judged where it landed.
        assert_eq!(
            i21_in(
                &state,
                &[marker(SPELL), died(&id, Some("i21-killer"), 4)],
                &gone,
                &[game(1..2, GameStep::StateCheck)],
                &[],
            ),
            Vec::<String>::new()
        );
        // A death naming no killer, at full health, is the Spell's destroy, and one credited to the
        // running Spell is its own hit.
        for killer in [None, Some("i21-source")] {
            only(
                &i21(&state, &[marker(SPELL), died(&id, killer, 4)], &gone),
                &id,
                &["I21", "destroyed"],
            );
        }
    }

    #[test]
    fn r4599002_a_card_announced_face_down_in_the_step_runs_as_a_trap_for_i21() {
        let (state, id) = immune_board("r4599002");
        let announced = |face_down: bool| -> GameEvent {
            json_as(json!({
                "type": "cardAnnounced",
                "player": "p1",
                "instanceId": "i21-set",
                "defId": SPELL,
                "cardType": "Spell",
                "costPaid": 0,
                "targets": [],
                "faceDown": face_down,
            }))
        };
        let played: GameEvent = json_as(json!({
            "type": "cardPlayed",
            "player": "p1",
            "instanceId": "i21-played",
            "defId": SPELL,
            "costPaid": 0,
            "formerId": "i21-set",
        }));
        let run = |face_down: bool| {
            [
                announced(face_down),
                played.clone(),
                marker_of("i21-played", SPELL),
                buffed(&id),
            ]
        };
        // Set face-down and resolving as it is set, the Spell runs as a Trap (R3806000) under its new id.
        assert_eq!(i21(&state, &run(true), &state), Vec::<String>::new());
        only(&i21(&state, &run(false), &state), &id, &["I21", "buffed"]);
    }

    #[test]
    fn r4599007_from_a_turn_s_end_a_spell_s_standing_trigger_opens_no_run_i21_reads() {
        let (state, id) = immune_board("r4599007");
        let ended: GameEvent =
            json_as(json!({ "type": "turnEnded", "player": "p1", "turn": 1, "unspentMana": 0 }));
        let hook = |kind: &str| -> GameEvent {
            json_as(json!({
                "type": "hookResolving",
                "sourceId": "i21-source",
                "defId": SPELL,
                "controller": "p1",
                "hook": kind,
            }))
        };
        // R62's tail follows the triggers answering the `turnEnded` with no marker of its own.
        for kind in ["whenever", "endOfTurn"] {
            let tail = [ended.clone(), hook(kind), buffed(&id)];
            assert_eq!(
                i21_in(&state, &tail, &state, &[game(2..3, GameStep::Turn)], &[]),
                Vec::<String>::new(),
                "{kind}"
            );
        }
        // A cast at the turn's end is still a Spell's run, and so is a standing trigger before it.
        only(
            &i21(&state, &[ended.clone(), hook("cry"), buffed(&id)], &state),
            &id,
            &["I21", "buffed"],
        );
        only(
            &i21(&state, &[hook("whenever"), buffed(&id), ended], &state),
            &id,
            &["I21", "buffed"],
        );
    }

    #[test]
    fn r4599008_a_killerless_death_its_damage_meets_is_the_layers_and_i21_allows_it() {
        let (mut state, id) = immune_board("r4599008");
        find_instance_mut(&mut state, &id)
            .expect("the immune Unit")
            .damage = 3;
        let gone = moved(&state, &id, OffFieldZone::Graveyard);
        // An aura's loss left its max health at the 3 damage it held, and the state check destroyed it.
        assert_eq!(
            i21_in(
                &state,
                &[marker(SPELL), died(&id, None, 3)],
                &gone,
                &[game(1..2, GameStep::StateCheck)],
                &[],
            ),
            Vec::<String>::new()
        );
        // A sourceless Burn tick in the step adds to the damage held (R4508005).
        let tick: GameEvent = json_as(json!({
            "type": "damage",
            "sourceId": null,
            "targetId": id,
            "amount": 2,
            "combat": false,
            "via": "Burn",
        }));
        assert_eq!(
            i21_in(
                &state,
                &[marker(SPELL), tick, died(&id, None, 5)],
                &gone,
                &[game(1..3, GameStep::Turn)],
                &[],
            ),
            Vec::<String>::new()
        );
        // With health to spare, the death is the Spell's destroy.
        only(
            &i21(&state, &[marker(SPELL), died(&id, None, 4)], &gone),
            &id,
            &["I21", "destroyed"],
        );
    }

    /// R5166000: the immune stand-in entering p2's graveyard.
    fn to_graveyard(id: &str) -> GameEvent {
        json_as(json!({ "type": "enteredGraveyard", "instanceId": id, "defId": IMMUNE, "owner": "p2" }))
    }

    /// R5166000: p2's play of a Unit, announced (§10.5 step 3) once its Tribute is paid (step 2).
    fn announced() -> GameEvent {
        json_as(json!({
            "type": "cardAnnounced",
            "player": "p2",
            "instanceId": "i21-titan",
            "defId": PLAIN,
            "cardType": "Unit",
            "costPaid": 2,
            "targets": [],
            "row": "units",
            "lane": 5,
        }))
    }

    #[test]
    fn r5166000_a_tribute_paid_before_a_play_is_announced_is_the_play_s_and_i21_allows_it() {
        let (state, id) = immune_board("r5166000");
        let gone = moved(&state, &id, OffFieldZone::Graveyard);
        // Fuzz seed 14921: the autopilot's play paid its Tribute after a Spell's standing trigger in the
        // deck resolved, with no marker of its own (§10.5 steps 2 and 3).
        assert_eq!(
            i21_in(
                &state,
                &[marker(SPELL), died(&id, None, 4), to_graveyard(&id), announced()],
                &gone,
                &[game(1..4, GameStep::Playout)],
                &[],
            ),
            Vec::<String>::new()
        );
        // With no announcement after it, or another run's marker between, the death is the Spell's destroy.
        only(
            &i21(
                &state,
                &[marker(SPELL), died(&id, None, 4), to_graveyard(&id)],
                &gone,
            ),
            &id,
            &["I21", "destroyed"],
        );
        only(
            &i21(
                &state,
                &[
                    marker(SPELL),
                    died(&id, None, 4),
                    to_graveyard(&id),
                    marker(SPELL),
                    announced(),
                ],
                &gone,
            ),
            &id,
            &["I21", "destroyed"],
        );
    }

    /// R4783000: `state` in p1's turn's start stage (a prompt paused it, R62), with an Allure of p1's
    /// waiting on `id` (R963, Meditative #39.5 Jade Beauty's).
    fn allured(mut state: GameState, id: &str) -> GameState {
        state.phase = Phase::Start;
        state.delayed.push(json_as(json!({
            "id": "d-allure",
            "seq": 1,
            "owner": "p1",
            "at": { "phase": "start", "player": "p1" },
            "resume": {
                "defId": PLAIN,
                "hook": "@delayedAllure",
                "step": "unit",
                "radiant": false,
                "data": { "instanceId": id },
            },
            "watch": id,
        })));
        state
    }

    /// R4783000: `id`'s Allure mark coming off (R437).
    fn allure_off(id: &str) -> GameEvent {
        json_as(
            json!({ "type": "marked", "instanceId": id, "mark": "allure", "color": "pink", "added": false }),
        )
    }

    #[test]
    fn r4783000_an_allure_the_start_stage_resolves_after_a_spell_is_the_allure_s_and_i21_allows_it() {
        let (state, id) = immune_board("r4783000");
        let state = allured(state, &id);
        // The Allure found no room: its entry resolved, its mark came off and the steal destroyed the Unit
        // where it stood (R4205000), after a Spell the paused start stage ran. No marker parts them.
        let gone = moved(&state, &id, OffFieldZone::Graveyard);
        assert!(gone.delayed.is_empty(), "the entry went with its Unit");
        assert_eq!(
            i21_in(
                &state,
                &[marker(SPELL), allure_off(&id), died(&id, None, 4)],
                &gone,
                &[game(1..3, GameStep::Turn)],
                &[],
            ),
            Vec::<String>::new()
        );
        // Or it found room and took the Unit.
        let mut taken = state.clone();
        taken.delayed.clear();
        assert_eq!(
            i21_in(
                &state,
                &[marker(SPELL), allure_off(&id), control_changed(&id)],
                &taken,
                &[game(1..3, GameStep::Turn)],
                &[],
            ),
            Vec::<String>::new()
        );
        // A Spell's destroy names the Unit before its entry drops and its mark comes off.
        only(
            &i21(
                &state,
                &[marker(SPELL), died(&id, None, 4), allure_off(&id)],
                &gone,
            ),
            &id,
            &["I21", "destroyed"],
        );
        // Out of the Allurer's turn's start stage, no Allure resolves.
        let mut main = state.clone();
        main.phase = Phase::Main;
        only(
            &i21(
                &main,
                &[marker(SPELL), allure_off(&id), died(&id, None, 4)],
                &gone,
            ),
            &id,
            &["I21", "destroyed"],
        );
        // The steal is one event: a Spell's destroy after it is the Spell's.
        only(
            &i21_in(
                &state,
                &[
                    marker(SPELL),
                    allure_off(&id),
                    control_changed(&id),
                    died(&id, None, 4),
                ],
                &gone,
                &[game(1..3, GameStep::Turn)],
                &[],
            ),
            &id,
            &["I21", "destroyed"],
        );
    }

    /// R4599010, R4599014: the immune stand-in's `exiled`.
    fn exiled(id: &str) -> GameEvent {
        json_as(json!({ "type": "exiled", "instanceId": id, "defId": IMMUNE, "owner": "p2" }))
    }

    #[test]
    fn r4599010_an_exile_after_a_board_restore_in_a_spell_s_run_is_the_restore_s_and_i21_allows_it() {
        let (state, id) = immune_board("r4599010");
        let gone = moved(&state, &id, OffFieldZone::Exile);
        let restored: GameEvent =
            json_as(json!({ "type": "rolledBack", "player": "p1", "turnsAgo": 1, "sides": ["p1", "p2"] }));
        assert_eq!(
            i21(&state, &[marker(SPELL), restored, exiled(&id)], &gone),
            Vec::<String>::new()
        );
        only(
            &i21(&state, &[marker(SPELL), exiled(&id)], &gone),
            &id,
            &["I21", "exiled"],
        );
    }

    #[test]
    fn r4599014_a_board_replacement_s_exile_in_a_spell_s_run_takes_the_side_whole_and_i21_allows_it() {
        let (state, id) = immune_board("r4599014");
        let gone = moved(&state, &id, OffFieldZone::Exile);
        let replaced: GameEvent = json_as(json!({ "type": "boardReplaced", "player": "p2" }));
        assert_eq!(
            i21(&state, &[marker(SPELL), replaced, exiled(&id)], &gone),
            Vec::<String>::new()
        );
    }

    #[test]
    fn r4599015_once_the_step_moves_a_unit_off_the_field_a_later_event_naming_its_id_is_no_reach() {
        let (state, id) = immune_board("r4599015");
        // It died in a Trap's run and came back (a Reborn's return under the same id), then a Spell hit it.
        let hit: GameEvent = json_as(json!({
            "type": "damage",
            "sourceId": "i21-source",
            "targetId": id,
            "amount": 1,
            "combat": false,
        }));
        let after_death = [trap_fired(), died(&id, None, 4), marker(SPELL), hit.clone()];
        assert_eq!(i21(&state, &after_death, &state), Vec::<String>::new());
        // With no departure before it, the hit is the Spell's reach.
        only(
            &i21(&state, &[marker(SPELL), hit], &state),
            &id,
            &["I21", "damage"],
        );
    }

    #[test]
    fn r4604003_a_card_resolved_unplayed_ends_its_run() {
        let (state, id) = immune_board("r4604003");
        // An answer step resumes a cast whose `cardPlayed` was an earlier step's: its `cardResolved` ends
        // the Spell's run, and what follows is no Spell's.
        let resolved: GameEvent = json_as(json!({
            "type": "cardResolved",
            "player": "p1",
            "instanceId": "i21-source",
            "defId": SPELL,
            "permanent": false,
            "costPaid": 0,
        }));
        assert_eq!(
            i21(&state, &[marker(SPELL), resolved, buffed(&id)], &state),
            Vec::<String>::new()
        );
        only(
            &i21(&state, &[marker(SPELL), buffed(&id)], &state),
            &id,
            &["I21", "buffed"],
        );
    }

    /// R5344006 (fuzz seed 2782 of the handicapped wave, issue #5344): an answer step picks the target a
    /// Cast on draw's Spell asked for, inside a Field Spell's start-of-turn hook; the Field Spell's hit
    /// after the cast's `cardResolved` is its own list's in the record (R5432000), so no Spell's. The
    /// Spell's own effects stay judged: inside its play, and in a list of its own that a nested play of
    /// another card comes before.
    #[test]
    fn r5344006_a_play_its_own_prompt_announced_ends_the_run_once_it_resolves() {
        let (state, id) = immune_board("r5344006");
        let mut asked = state.clone();
        open_prompt(&mut asked, "r5344006-asked");
        let resume = &mut asked.pending.as_mut().expect("a prompt").resume;
        resume.def_id = SPELL.to_string();
        resume.instance_id = Some("i21-source".to_string());
        let play = |instance_id: &str, def_id: &str| -> [GameEvent; 2] {
            [
                json_as(json!({
                    "type": "cardPlayed",
                    "player": "p1",
                    "instanceId": instance_id,
                    "defId": def_id,
                    "costPaid": 0,
                })),
                json_as(json!({
                    "type": "cardResolved",
                    "player": "p1",
                    "instanceId": instance_id,
                    "defId": def_id,
                    "permanent": false,
                    "costPaid": 0,
                })),
            ]
        };
        let [played, resolved] = play("i21-source", SPELL);
        let own = [played, marker(SPELL), resolved, damage_event(&id, 1)];
        let field_spell = [by_card(3..4, "i21-field", FIELD_SPELL)];
        assert_eq!(
            i21_in(&asked, &own, &state, &field_spell, &[]),
            Vec::<String>::new()
        );
        let spells = [by_card(3..4, "i21-source", SPELL)];
        only(
            &i21_in(&asked, &own, &state, &spells, &[]),
            &id,
            &["I21", "damage", SPELL],
        );
        // The Spell's own run is still judged inside its play.
        let [played, resolved] = play("i21-source", SPELL);
        let inside = [played, marker(SPELL), buffed(&id), resolved];
        only(&i21(&asked, &inside, &state), &id, &["I21", "buffed", SPELL]);
        // Another card's play nested in the resumed Spell's continuation: once it resolves, the Spell's list
        // goes on.
        let [played, resolved] = play("i21-other", PLAIN);
        let nested = [played, resolved, buffed(&id)];
        let resumed = [by_card(0..3, "i21-source", SPELL)];
        only(
            &i21_in(&asked, &nested, &state, &resumed, &[]),
            &id,
            &["I21", "buffed", SPELL],
        );
    }

    /// R5344007 (fuzz seed 11575 of the third quarter's plain wave): FvH #100 Call to Chaos casts a card
    /// Meditative #40 Feng Shui punishes, whose hit, after the cast's `cardResolved` (R983), is redirected
    /// onto a Shield Layer Immune to Spells. The engine's record names the judge for the hit
    /// (`rules::feng_shui`'s `r5344007_…`), so it is the Field Spell's, though the Spell's list goes on
    /// around it; a hit the record leaves in the Spell's list is still the Spell's.
    #[test]
    fn r5344007_a_feng_shui_s_hit_after_a_punished_play_resolves_is_no_spell_s() {
        let (state, id) = immune_board("r5344007");
        let judged = |outcome: &str| -> GameEvent {
            json_as(json!({
                "type": "fengShui",
                "instanceId": "i21-cast",
                "sourceId": "i21-judge",
                "player": "p1",
                "outcome": outcome,
            }))
        };
        let played: GameEvent = json_as(json!({
            "type": "cardPlayed",
            "player": "p1",
            "instanceId": "i21-cast",
            "defId": PLAIN,
            "costPaid": 0,
        }));
        let resolved: GameEvent = json_as(json!({
            "type": "cardResolved",
            "player": "p1",
            "instanceId": "i21-cast",
            "defId": PLAIN,
            "permanent": false,
            "costPaid": 0,
        }));
        let hit = |source_id: &str| -> GameEvent {
            json_as(json!({
                "type": "damage",
                "sourceId": source_id,
                "targetId": id,
                "amount": 1,
                "combat": false,
            }))
        };
        let cast = |verdict: Option<&str>, after: &[GameEvent]| -> Vec<GameEvent> {
            let mut events = vec![marker(SPELL)];
            events.extend(verdict.map(judged));
            events.extend([played.clone(), resolved.clone()]);
            events.extend_from_slice(after);
            events
        };
        let punished = cast(Some("negative"), &[hit("i21-judge")]);
        let at = punished.len() - 1;
        let judges = [by_card(at..at + 1, "i21-judge", FIELD_SPELL)];
        assert_eq!(
            i21_in(&state, &punished, &state, &judges, &[]),
            Vec::<String>::new()
        );
        only(&i21(&state, &punished, &state), &id, &["I21", "damage", SPELL]);
    }

    #[test]
    fn r4604004_a_burn_tick_on_a_divine_shield_and_an_exile_aura_arriving_by_a_transform_are_no_spell_s() {
        use crate::rules::fixtures::card_on_card::{register_card_on_card, tag_exiler};

        let (before, id) = immune_board("r4604004");
        // A Burn tick a Divine Shield takes: its `divineShieldLost`, then the Burn's removal.
        let shield_lost: GameEvent = json_as(json!({ "type": "divineShieldLost", "instanceId": id }));
        let cleared: GameEvent =
            json_as(json!({ "type": "counterChanged", "instanceId": id, "counter": "burn", "value": 0 }));
        assert_eq!(
            i21_in(
                &before,
                &[marker(SPELL), shield_lost.clone(), cleared],
                &before,
                &[game(1..3, GameStep::Turn)],
                &[],
            ),
            Vec::<String>::new()
        );
        only(
            &i21(&before, &[marker(SPELL), shield_lost], &before),
            &id,
            &["I21", "divineShieldLost"],
        );
        // A card transformed into one laying an exile aura arrives with it (S+ #104 Tireless Cultivation
        // turning a Drone into S #115 Scornboi), gone again by the step's end; not before that arrival.
        register_card_on_card();
        let banished = moved(&before, &id, OffFieldZone::Exile);
        let transformed: GameEvent = json_as(json!({
            "type": "transformed",
            "instanceId": "i21-drone",
            "fromDefId": PLAIN,
            "toDefId": tag_exiler().id,
            "newInstanceId": "i21-exiler",
        }));
        assert_eq!(
            i21_in(
                &before,
                &[marker(SPELL), transformed.clone(), exiled(&id)],
                &banished,
                &[game(2..3, GameStep::StateCheck)],
                &[],
            ),
            Vec::<String>::new()
        );
        only(
            &i21(&before, &[marker(SPELL), exiled(&id), transformed], &banished),
            &id,
            &["I21", "exiled"],
        );
    }

    #[test]
    fn r4604005_a_restored_side_s_units_are_new_to_i21() {
        let (before, id) = immune_board("r4604005");
        let rolled = |side: &str| -> GameEvent {
            json_as(json!({ "type": "rolledBack", "player": "p1", "turnsAgo": 0, "sides": [side] }))
        };
        // Restored as the snapshot held it (without a granted immunity, C+ #35 Rollback's Rush Token) and
        // then exiled by a Spell's next run: gone by the step's end, it is no longer judged by the
        // keywords it began the step with.
        let banished = moved(&before, &id, OffFieldZone::Exile);
        let restored =
            |side: &str| -> Vec<GameEvent> { vec![marker(SPELL), rolled(side), marker(SPELL), exiled(&id)] };
        assert_eq!(i21(&before, &restored("p2"), &banished), Vec::<String>::new());
        // A restore of the other side leaves it judged.
        only(&i21(&before, &restored("p1"), &banished), &id, &["I21", "exiled"]);
        // One still on the field and immune as the step ends is judged by what it holds then (R4508001).
        only(
            &i21(&before, &[marker(SPELL), rolled("p2"), buffed(&id)], &before),
            &id,
            &["I21", "buffed"],
        );
    }

    #[test]
    fn r4604007_a_black_hole_opened_in_the_step_pulls_at_its_turn_s_end_and_i21_allows_it() {
        use jackioh_engine::geometry::BlackHole;

        // The immune Unit stands in p2's lane 1; a Black Hole cast in the step opens beside it, in lane 2,
        // and pulls at the end of p2's turn, inside a Spell's run (R4440050).
        let (before, id) = immune_board("r4604007");
        let banished = moved(&before, &id, OffFieldZone::Exile);
        let turn_ended: GameEvent =
            json_as(json!({ "type": "turnEnded", "player": "p2", "turn": 1, "unspentMana": 0 }));
        let pull = [turn_ended, marker(SPELL), exiled(&id)];
        let holed = |lane: i32| {
            let mut after = banished.clone();
            after.black_hole = Some(BlackHole {
                at_end: Some(true),
                ..BlackHole::new(lane, None)
            });
            after
        };
        assert_eq!(
            i21_in(&before, &pull, &holed(2), &[game(2..3, GameStep::Turn)], &[]),
            Vec::<String>::new()
        );
        // No hole, or one two lanes away that the pull cannot reach it from: the Spell's exile, a reach.
        only(&i21(&before, &pull, &banished), &id, &["I21", "exiled"]);
        only(&i21(&before, &pull, &holed(3)), &id, &["I21", "exiled"]);
    }

    #[test]
    fn r4604008_a_burn_s_removal_at_a_turn_s_end_is_its_tick_s_and_i21_allows_it() {
        let (state, id) = immune_board("r4604008");
        let cleared: GameEvent =
            json_as(json!({ "type": "counterChanged", "instanceId": id, "counter": "burn", "value": 0 }));
        let turn_ended: GameEvent =
            json_as(json!({ "type": "turnEnded", "player": "p1", "turn": 1, "unspentMana": 0 }));
        let turn_started: GameEvent = json_as(json!({ "type": "turnStarted", "player": "p2", "turn": 2 }));
        // After the turn's `turnEnded`, inside a Spell's run, the Burn's removal with no hit of its own
        // before it (a tick of 0 shows nothing; a damage chain's echoes may come between).
        assert_eq!(
            i21_in(
                &state,
                &[turn_ended.clone(), marker(SPELL), cleared.clone()],
                &state,
                &[game(2..3, GameStep::Turn)],
                &[],
            ),
            Vec::<String>::new()
        );
        // A step that resumes a turn's end, its `turnEnded` an earlier step's.
        let mut ending = state.clone();
        ending.phase = Phase::End;
        assert_eq!(
            i21_in(
                &ending,
                &[marker(SPELL), cleared.clone()],
                &ending,
                &[game(1..2, GameStep::Turn)],
                &[],
            ),
            Vec::<String>::new()
        );
        // Once the next turn has started, or outside a turn's end, the removal is the Spell's.
        only(
            &i21(
                &state,
                &[turn_ended, turn_started, marker(SPELL), cleared.clone()],
                &state,
            ),
            &id,
            &["I21", "counterChanged"],
        );
        only(
            &i21(&state, &[marker(SPELL), cleared], &state),
            &id,
            &["I21", "counterChanged"],
        );
    }

    /// R4604012 (handicapped fuzz seed 3928): a Nerf in a Unit's run (Meditative #49.1 YileGPT Prime's Cry)
    /// takes an immune Unit's Immune to Spells away, and a Spell then exiles it: no reach. Without the
    /// Nerf the exile is the Spell's reach, and a Spell's own Nerf of the immune Unit is one too.
    #[test]
    fn r4604012_once_a_nerf_takes_a_unit_s_immune_to_spells_away_a_spell_s_later_reach_is_lawful() {
        let (state, id) = immune_board("r4604012");
        let gone = moved(&state, &id, OffFieldZone::Exile);
        let nerf: GameEvent = json_as(json!({
            "type": "degraded",
            "instanceId": id,
            "defId": IMMUNE,
            "change": { "kind": "keyword", "keyword": { "kind": "Immune to Spells" }, "added": false },
        }));
        assert_eq!(
            i21(
                &state,
                &[marker(PLAIN), nerf.clone(), marker(SPELL), exiled(&id)],
                &gone
            ),
            Vec::<String>::new()
        );
        only(
            &i21(&state, &[marker(SPELL), exiled(&id)], &gone),
            &id,
            &["I21", "exiled"],
        );
        only(
            &i21(&state, &[marker(SPELL), nerf], &state),
            &id,
            &["I21", "degraded"],
        );
    }

    /// R5575004 (handicapped fuzz seed 2603): p1's FvH #7 Whimsy! held p2's Unit Immune to Spells until
    /// p1's next turn; that turn starts inside the step, which ends the grant though no event says so,
    /// and a Spell then grants the Unit its keywords again: no reach. The same Spell before the turn's
    /// start, after the other player's, or on a Unit immune by its own keyword too, is a reach; a "this
    /// turn" grant ends at either player's turn start.
    #[test]
    fn r5575004_once_a_turn_s_start_ends_a_timed_grant_of_immune_to_spells_a_spell_s_reach_is_lawful() {
        let immune = || vec![Keyword::ImmuneToSpells];
        let timed = |state: &GameState, turns: i32| jackioh_engine::TimedBuff {
            player: P1,
            until_turns_started: state.players[P1].turns_started + turns,
            attack: 0,
            keywords: immune(),
        };
        let turn_started = |player: &str| -> GameEvent {
            json_as(json!({ "type": "turnStarted", "player": player, "turn": 2 }))
        };
        let granted = |id: &str| -> GameEvent {
            json_as(
                json!({ "type": "keywordGranted", "instanceId": id, "keyword": { "kind": "Immune to Spells" } }),
            )
        };
        let board = |def_id: &str, seed: &str| {
            let mut state = playing(seed);
            let id = put(&mut state, def_id, slot(P2, Row::Units, 1), json!({})).id;
            let buff = timed(&state, 1);
            find_instance_mut(&mut state, &id).expect("the Unit").timed_buffs = Some(vec![buff]);
            // As the step ends, p1's turn has started and the Spell's new grant holds the Unit immune.
            let mut after = state.clone();
            after.players[P1].turns_started += 1;
            let again = timed(&after, 1);
            find_instance_mut(&mut after, &id).expect("the Unit").timed_buffs = Some(vec![again]);
            (state, after, id)
        };
        let (before, after, id) = board(PLAIN, "r5575004");
        assert!(
            unit_has(
                &before,
                find_instance(&before, &id).expect("the Unit"),
                KeywordKind::ImmuneToSpells
            ),
            "the timed grant holds the Unit immune as the step begins"
        );
        assert_eq!(
            i21(
                &before,
                &[turn_started("p1"), marker(SPELL), granted(&id)],
                &after
            ),
            Vec::<String>::new()
        );
        only(
            &i21(
                &before,
                &[marker(SPELL), granted(&id), turn_started("p1")],
                &after,
            ),
            &id,
            &["I21", "keywordGranted"],
        );
        only(
            &i21(
                &before,
                &[turn_started("p2"), marker(SPELL), granted(&id)],
                &after,
            ),
            &id,
            &["I21", "keywordGranted"],
        );
        let (before, after, id) = board(IMMUNE, "r5575004-own");
        only(
            &i21(
                &before,
                &[turn_started("p1"), marker(SPELL), granted(&id)],
                &after,
            ),
            &id,
            &["I21", "keywordGranted"],
        );
        // "This turn": either player's turn start ends it.
        let (mut before, mut after, id) = board(PLAIN, "r5575004-turn");
        for state in [&mut before, &mut after] {
            let card = find_instance_mut(state, &id).expect("the Unit");
            card.timed_buffs = None;
        }
        let this_turn = jackioh_engine::TurnBuff {
            turn: before.turn,
            attack: 0,
            keywords: immune(),
        };
        find_instance_mut(&mut before, &id).expect("the Unit").turn_buff = Some(this_turn.clone());
        after.turn = before.turn + 1;
        find_instance_mut(&mut after, &id).expect("the Unit").turn_buff = Some(jackioh_engine::TurnBuff {
            turn: after.turn,
            ..this_turn
        });
        assert_eq!(
            i21(
                &before,
                &[turn_started("p2"), marker(SPELL), granted(&id)],
                &after
            ),
            Vec::<String>::new()
        );
        only(
            &i21(&before, &[marker(SPELL), granted(&id)], &after),
            &id,
            &["I21", "keywordGranted"],
        );
    }

    // R5432000 (#5432): I21 reads the engine's run record, so it judges the runs no marker opens, and a
    // destroy a Spell's list marks is the Spell's though the state check pushes its `destroyed`. Each card
    // of `fixtures::run_record` reaches past the engine's own immunity check.

    /// p1's main phase with `p1_hand`, 10 mana and nothing that ends its turn by itself; p2's immune
    /// stand-in in its unit zone 1, and its id.
    fn reach_board(p1_hand: Value) -> (Scenario, String) {
        register_run_record_fixtures();
        let library = json!([plain.id, plain.id, plain.id, plain.id]);
        let mut s = scenario(json!({
            "seed": "r5432000",
            "active": "p1",
            "p1": { "hand": p1_hand, "mana": 10, "library": library },
            "p2": { "hand": [plain.id], "field": [{ "def": IMMUNE, "lane": 1 }], "library": library },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        let id = s.unit(P2, 1).expect("the immune stand-in").id;
        (s, id)
    }

    #[test]
    fn r5432000_a_destroy_a_spell_marks_and_the_state_check_collects_names_the_spell() {
        let (mut s, id) = reach_board(json!([run_record::mark.id]));
        let found = i21_of(&mut s, |s| {
            s.play(run_record::mark.id.as_str(), json!({}));
        });
        only(&found, &id, &["I21", "destroyed", run_record::mark.id.as_str()]);
        // A Unit's Cry leaving the same mark is no Spell's, though the same state check collects it.
        let (mut s, id) = reach_board(json!([run_record::mark_unit.id]));
        let found = i21_of(&mut s, |s| {
            s.play(run_record::mark_unit.id.as_str(), json!({ "zone": 2 }));
        });
        assert_eq!(found, Vec::<String>::new());
        assert!(
            find_instance(s.state(), &id).is_none_or(|card| card.zone.z() != ZoneName::Field),
            "the Unit's mark destroyed the stand-in"
        );
    }

    #[test]
    fn r5432000_a_spell_s_delayed_step_reaches_an_immune_unit() {
        let (mut s, id) = reach_board(json!([run_record::later.id]));
        let found = i21_of(&mut s, |s| {
            s.play(run_record::later.id.as_str(), json!({}));
        });
        assert_eq!(found, Vec::<String>::new());
        let found = i21_of(&mut s, |s| {
            s.end_turn();
        });
        only(&found, &id, &["I21", "buffed", run_record::later.id.as_str()]);
    }

    #[test]
    fn r5432000_a_spell_s_on_play_hook_reaches_an_immune_unit() {
        let (mut s, id) = reach_board(json!([plain.id]));
        put(
            s.state_mut(),
            &run_record::on_play.id,
            slot(P1, Row::Backrow, 1),
            json!({}),
        );
        let found = i21_of(&mut s, |s| {
            s.play(plain.id.as_str(), json!({ "zone": 2 }));
        });
        only(&found, &id, &["I21", "buffed", run_record::on_play.id.as_str()]);
    }

    #[test]
    fn r5432000_a_spell_s_continuation_after_its_prompt_reaches_an_immune_unit() {
        let (mut s, id) = reach_board(json!([run_record::ask.id]));
        let found = i21_of(&mut s, |s| {
            s.play(run_record::ask.id.as_str(), json!({}));
        });
        assert_eq!(found, Vec::<String>::new());
        assert!(s.state().pending.is_some(), "the Spell asks");
        let found = i21_of(&mut s, |s| {
            s.answer(json!([{ "pick": "hero", "player": "p2" }]));
        });
        only(&found, &id, &["I21", "buffed", run_record::ask.id.as_str()]);
    }

    #[test]
    fn r5432000_a_spell_s_standing_trigger_at_a_turn_s_end_reaches_an_immune_unit() {
        // The blind spot R4599007 recorded: from a turn's end, a Spell's standing trigger opened no run.
        let (mut s, id) = reach_board(json!([run_record::hand.id]));
        let found = i21_of(&mut s, |s| {
            s.end_turn();
        });
        only(&found, &id, &["I21", "buffed", run_record::hand.id.as_str()]);
    }

    #[test]
    fn r5432000_the_r5117000_crush_and_the_r4599000_switch_fail_i21_with_their_fixes_reverted() {
        // R5117000: a Spell's crush of the immune stand-in's zone, the engine's check undone.
        let (mut s, id) = reach_board(json!([run_record::crush.id]));
        assert_eq!(run_record::CRUSHED_LANE, 1, "the stand-in's zone");
        let found = i21_of(&mut s, |s| {
            s.play(run_record::crush.id.as_str(), json!({}));
        });
        only(&found, &id, &["I21", "destroyed", run_record::crush.id.as_str()]);
        // R4599000 (#4867): Call to Chaos (Stinky Edition)'s switch to Attack, its check undone.
        let (mut s, id) = reach_board(json!([run_record::switch.id]));
        find_instance_mut(s.state_mut(), &id)
            .expect("the immune stand-in")
            .position = Some(Position::Def);
        let found = i21_of(&mut s, |s| {
            s.play(run_record::switch.id.as_str(), json!({}));
        });
        only(
            &found,
            &id,
            &["I21", "positionSwitched", run_record::switch.id.as_str()],
        );
    }
}

mod i22 {
    use super::*;
    use jackioh_engine::effects::{buff_random_unit, cast_random, trigger_cry};
    use jackioh_engine::testkit::seams::{record_target_draw, start_target_draws, take_target_draws};

    use crate::rules::fixtures::activate::{ACTIVATE_SCRIPTS, activate_catalog, pinger};
    use crate::rules::fixtures::harness::{act_result, in_hand, run_effect};
    use crate::rules::fixtures::mb22 as mb;
    use crate::rules::fixtures::play_pipeline_a::{PA, register_play_a, with_play_a};

    /// p1's first main phase over play pipeline A's fixtures, both seats at 8 mana with empty hands.
    fn board(seed: &str) -> GameState {
        let mut state = past_mulligans(&with_play_a(new_game(seed, None)));
        for player in [P1, P2] {
            state.players[player].mana.current = 8;
            state.players[player].mana.max = 8;
            state.players[player].hand = vec![];
        }
        state
    }

    /// An `fx-1` put at `player`'s unit zone `lane`, granted `keyword`.
    fn granted(state: &mut GameState, player: PlayerId, lane: i32, keyword: Keyword) -> CardInstance {
        let card = put(state, "fx-1", slot(player, Row::Units, lane), json!({}));
        let live = find_instance_mut(state, &card.id).expect("the unit");
        live.granted_keywords.push(keyword);
        live.clone()
    }

    /// An `fx-21` put at p2's unit zone `lane`, Dormant with two turns left.
    fn dormant(state: &mut GameState, lane: i32) -> CardInstance {
        let card = put(state, "fx-21", slot(P2, Row::Units, lane), json!({}));
        let live = find_instance_mut(state, &card.id).expect("the unit");
        live.slumber = Some(Slumber { turns: Some(2) });
        live.clone()
    }

    fn at(card: &CardInstance) -> Selection {
        Selection::Instance {
            instance_id: card.id.clone(),
        }
    }

    /// One `def_id` in p1's hand.
    fn one(state: &mut GameState, def_id: &str) -> CardInstance {
        in_hand(state, def_id, P1, 1).remove(0)
    }

    /// I22 of one draw for p1 on `state`.
    fn drawn(
        state: &GameState,
        source: Option<&CardInstance>,
        by: TargetDrawBy,
        picks: &[Selection],
    ) -> Vec<String> {
        target_draw_findings(&TargetDraw {
            state: state.clone(),
            source: source.cloned(),
            seat: P1,
            by,
            picks: picks.to_vec(),
        })
    }

    /// Apply effects as p1's own, then run the resolution loop as a Cry's list is; its events.
    fn run(state: &mut GameState, effects: Vec<Effect>) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let mut rng = Rng::new(&state.seed, state.rng_cursor);
        {
            let mut sink = EngineSink::new(state, &mut events, &mut rng);
            let mut ctx = make_context(
                &mut sink,
                None,
                HookOptions {
                    controller: Some(P1),
                    ..Default::default()
                },
            );
            apply_effects(&effects, &mut ctx);
            settle(&mut ctx.sink, Default::default());
        }
        state.rng_cursor = rng.cursor();
        events
    }

    #[test]
    fn i22_a_spell_draw_of_an_evasive_unit_in_play_is_flagged() {
        let mut state = board("i22-evasive");
        let evasive = granted(&mut state, P2, 1, Keyword::Evasive);
        let bolt = one(&mut state, &PA.bolt.id);
        let found = drawn(&state, Some(&bolt), TargetDrawBy::RandomCast, &[at(&evasive)]);
        only(
            &found,
            &evasive.id,
            &["I22 unlawful random target", &bolt.id, "R4353002", "R452"],
        );
    }

    #[test]
    fn i22_a_field_spell_draw_of_an_evasive_unit_is_flagged_and_of_an_immune_one_is_not() {
        let mut state = board("i22-field-spell");
        let evasive = granted(&mut state, P2, 1, Keyword::Evasive);
        let immune = granted(&mut state, P2, 2, Keyword::ImmuneToSpells);
        let field = put(&mut state, &PA.field.id, slot(P1, Row::Backrow, 1), json!({}));
        let found = drawn(&state, Some(&field), TargetDrawBy::Mayor, &[at(&evasive)]);
        only(&found, &evasive.id, &[&field.id, "R4353002", "R1200"]);
        assert!(drawn(&state, Some(&field), TargetDrawBy::Mayor, &[at(&immune)]).is_empty());
    }

    #[test]
    fn i22_a_spell_draw_of_a_card_immune_to_spells_is_flagged() {
        let mut state = board("i22-immune");
        let immune = granted(&mut state, P2, 1, Keyword::ImmuneToSpells);
        let bolt = one(&mut state, &PA.bolt.id);
        let found = drawn(&state, Some(&bolt), TargetDrawBy::RandomCast, &[at(&immune)]);
        only(
            &found,
            &immune.id,
            &["I22 unlawful random target", &bolt.id, "R450"],
        );
    }

    #[test]
    fn i22_a_draw_of_a_dormant_card_is_flagged_whatever_its_source() {
        let mut state = board("i22-dormant");
        let asleep = dormant(&mut state, 1);
        let bolt = one(&mut state, &PA.bolt.id);
        let zapper = one(&mut state, &PA.zapper.id);
        for source in [Some(&bolt), Some(&zapper), None] {
            let found = drawn(&state, source, TargetDrawBy::Mayor, &[at(&asleep)]);
            only(&found, &asleep.id, &["I22 unlawful random target", "R1839000"]);
        }
    }

    #[test]
    fn i22_a_unit_or_trap_source_may_aim_at_an_evasive_card() {
        let mut state = board("i22-unit-trap");
        let evasive = granted(&mut state, P2, 1, Keyword::Evasive);
        let immune = granted(&mut state, P2, 2, Keyword::ImmuneToSpells);
        let zapper = one(&mut state, &PA.zapper.id);
        let trap = put(
            &mut state,
            &PA.hidden_trap.id,
            slot(P1, Row::Backrow, 1),
            json!({}),
        );
        let field_trap = put(
            &mut state,
            &PA.hidden_field_trap.id,
            slot(P1, Row::Backrow, 2),
            json!({}),
        );
        // An Animated Field Spell standing in a unit zone aims as the Unit it is there (R383).
        let mut animated = put(&mut state, &PA.field.id, slot(P1, Row::Backrow, 3), json!({}));
        animated.zone = Zone::Field {
            player: P1,
            row: Row::Units,
            lane: 4,
        };
        for source in [&zapper, &trap, &field_trap, &animated] {
            let found = drawn(&state, Some(source), TargetDrawBy::Mayor, &[at(&evasive)]);
            assert!(found.is_empty(), "{}: {found:?}", source.def_id);
        }
        assert!(drawn(&state, Some(&zapper), TargetDrawBy::Mayor, &[at(&immune)]).is_empty());
    }

    #[test]
    fn i22_a_lawful_draw_is_clean() {
        let mut state = board("i22-lawful");
        let bare = put(&mut state, "fx-1", slot(P2, Row::Units, 1), json!({}));
        let bolt = one(&mut state, &PA.bolt.id);
        // Out of play, Evasive protects nothing from targeting; face-down, its keywords sleep (R4353002).
        let held = in_hand(&mut state, "fx-1", P2, 1).remove(0);
        find_instance_mut(&mut state, &held.id)
            .expect("the hand card")
            .granted_keywords
            .push(Keyword::Evasive);
        let set = put(
            &mut state,
            &PA.hidden_trap.id,
            slot(P2, Row::Backrow, 1),
            json!({}),
        );
        find_instance_mut(&mut state, &set.id)
            .expect("the set card")
            .granted_keywords
            .push(Keyword::Evasive);
        let picks = [at(&bare), Selection::Hero { player: P2 }, at(&held), at(&set)];
        for pick in picks {
            let found = drawn(
                &state,
                Some(&bolt),
                TargetDrawBy::RandomCast,
                std::slice::from_ref(&pick),
            );
            assert!(found.is_empty(), "{pick:?}: {found:?}");
        }
    }

    #[test]
    fn i22_the_monitor_judges_only_the_draws_made_between_before_and_after() {
        let mut state = board("i22-window");
        let evasive = granted(&mut state, P2, 1, Keyword::Evasive);
        let bolt = one(&mut state, &PA.bolt.id);
        let record = |state: &GameState| {
            record_target_draw(state, Some(&bolt), P1, TargetDrawBy::RandomCast, &[at(&evasive)]);
        };
        // No record is open: the draw is kept nowhere.
        record(&state);
        assert!(take_target_draws().is_empty());

        let mut monitor = create_invariant_monitor(&state);
        monitor.before(&state, P1, &ActionBody::EndTurn);
        record(&state);
        let found = invariant("I22", monitor.after(&[], &state));
        only(&found, &evasive.id, &["I22 unlawful random target", "R4353002"]);
        // `after` took the record and closed it.
        record(&state);
        assert!(invariant("I22", monitor.after(&[], &state)).is_empty());
    }

    #[test]
    fn i22_a_random_pick_made_by_an_effect_is_not_judged() {
        let mut state = board("i22-effect-pick");
        let evasive = granted(&mut state, P2, 1, Keyword::Evasive);
        let mut monitor = create_invariant_monitor(&state);
        monitor.before(&state, P1, &ActionBody::EndTurn);
        // "A random enemy Unit gets +1/+1" may land on an Evasive one (R4353002): no targeting.
        let events = run_effect(
            &mut state,
            buff_random_unit(json_as(json!({ "player": "enemy", "attack": 1, "health": 1 }))),
            P1,
        );
        assert!(
            events.iter().any(
                |event| matches!(event, GameEvent::Buffed { instance_id, .. } if *instance_id == evasive.id)
            ),
            "{events:?}"
        );
        assert!(invariant("I22", monitor.after(&events, &state)).is_empty());
    }

    #[test]
    fn i22_a_random_casts_prompt_draw_is_recorded_and_lawful() {
        for seed in 1..=6 {
            let mut state = board(&format!("i22-cast-{seed}"));
            granted(&mut state, P2, 1, Keyword::Evasive);
            let bare = put(&mut state, "fx-1", slot(P2, Row::Units, 2), json!({}));
            start_target_draws();
            run(
                &mut state,
                vec![cast_random(json_as(
                    json!({ "query": { "defId": PA.chooser.id }, "count": 1 }),
                ))],
            );
            let draws = take_target_draws();
            assert!(!draws.is_empty(), "seed {seed}: the cast's prompt drew");
            for draw in &draws {
                assert_eq!(draw.by, TargetDrawBy::RandomCast, "seed {seed}");
                assert_eq!(
                    draw.source.as_ref().map(|card| card.def_id.as_str()),
                    Some(PA.chooser.id.as_str()),
                    "seed {seed}"
                );
                assert_eq!(draw.picks, vec![at(&bare)], "seed {seed}");
                assert!(target_draw_findings(draw).is_empty(), "seed {seed}");
            }
        }
    }

    /// The random `target` draws `effects`, run as p1's, make on `state`.
    fn draws_of(state: &mut GameState, effects: Vec<Effect>) -> Vec<TargetDraw> {
        start_target_draws();
        run(state, effects);
        take_target_draws()
    }

    /// There is a draw, and each of `draws` is `by`'s, from `source_def`, never names `barred` and is clean.
    fn all_lawful(draws: &[TargetDraw], by: TargetDrawBy, source_def: &str, barred: &CardInstance) {
        assert!(!draws.is_empty(), "{source_def} drew");
        for draw in draws {
            assert_eq!(draw.by, by, "{draw:?}");
            assert_eq!(
                draw.source.as_ref().map(|card| card.def_id.as_str()),
                Some(source_def)
            );
            assert!(!draw.picks.contains(&at(barred)), "{:?}", draw.picks);
            assert!(target_draw_findings(draw).is_empty(), "{:?}", draw.picks);
        }
    }

    /// A random cast's declared targets (`play_steps`' cast choices) and a random Cry's (`cry_trigger`,
    /// R1855001) are recorded: the Spell never draws the Evasive unit, and a Unit's draws are clean.
    #[test]
    fn i22_a_random_casts_and_a_random_crys_declared_draws_are_recorded_and_lawful() {
        for seed in 1..=6 {
            let mut state = board(&format!("i22-declared-{seed}"));
            let evasive = granted(&mut state, P2, 1, Keyword::Evasive);
            put(&mut state, "fx-1", slot(P2, Row::Units, 2), json!({}));
            let cast = cast_random(json_as(json!({ "query": { "defId": PA.bolt.id }, "count": 1 })));
            let draws = draws_of(&mut state, vec![cast]);
            all_lawful(&draws, TargetDrawBy::RandomCast, &PA.bolt.id, &evasive);

            let zapper = put(&mut state, &PA.zapper.id, slot(P1, Row::Units, 1), json!({}));
            let cry = trigger_cry(json_as(json!({ "instanceId": zapper.id, "random": true })));
            let draws = draws_of(&mut state, vec![cry]);
            assert!(!draws.is_empty(), "seed {seed}: the Cry drew");
            for draw in &draws {
                assert_eq!(draw.by, TargetDrawBy::RandomCast, "seed {seed}");
                assert_eq!(draw.source.as_ref().map(|card| &card.id), Some(&zapper.id));
                assert!(target_draw_findings(draw).is_empty(), "seed {seed}");
            }
        }
    }

    /// A Mayor's draws (R1200) are recorded: a play's declared target, a cast's and a triggered Cry's,
    /// each from the same board (a bolt may kill the Mayor).
    #[test]
    fn i22_a_mayors_declared_draws_are_recorded_and_lawful() {
        for seed in 1..=6 {
            let mut start = mb::playing(&format!("i22-mayor-{seed}"));
            register_play_a();
            put(&mut start, &mb::mayor.id, slot(P1, Row::Units, 1), json!({}));
            let zapper = put(&mut start, &PA.zapper.id, slot(P1, Row::Units, 2), json!({}));
            let bolt = one(&mut start, &mb::bolt.id);
            let evasive = granted(&mut start, P2, 1, Keyword::Evasive);
            put(&mut start, &mb::ally.id, slot(P2, Row::Units, 2), json!({}));

            start_target_draws();
            let result = act_result(
                &start,
                json!({ "type": "play", "instanceId": bolt.id, "playerId": "p1" }),
            );
            assert!(result.error.is_none(), "seed {seed}: {:?}", result.error);
            all_lawful(&take_target_draws(), TargetDrawBy::Mayor, &mb::bolt.id, &evasive);

            let cast = cast_random(json_as(json!({ "query": { "defId": mb::bolt.id }, "count": 1 })));
            let draws = draws_of(&mut start.clone(), vec![cast]);
            all_lawful(&draws, TargetDrawBy::Mayor, &mb::bolt.id, &evasive);

            let cry = trigger_cry(json_as(json!({ "instanceId": zapper.id })));
            let draws = draws_of(&mut start.clone(), vec![cry]);
            assert!(!draws.is_empty(), "seed {seed}: the Cry drew");
            assert!(
                draws
                    .iter()
                    .all(|draw| draw.by == TargetDrawBy::Mayor && target_draw_findings(draw).is_empty()),
                "seed {seed}: {draws:?}"
            );
        }
    }

    /// `board` with `pinger` (a Field Spell whose Activate deals 1 to a declared target) in p1's
    /// backrow, a bolt and a zapper in p1's hand, and an Evasive and a bare unit on p2's side.
    fn listing_board() -> (GameState, [CardInstance; 5]) {
        let mut state = board("i22-listed");
        register_catalog(activate_catalog(registered_catalog().clone()));
        let mut scripts = registered_scripts().clone();
        for (id, script) in ACTIVATE_SCRIPTS.clone() {
            scripts.insert(id, script);
        }
        register_scripts(scripts);
        let evasive = granted(&mut state, P2, 1, Keyword::Evasive);
        let bare = put(&mut state, "fx-1", slot(P2, Row::Units, 2), json!({}));
        let bolt = one(&mut state, &PA.bolt.id);
        let zapper = one(&mut state, &PA.zapper.id);
        let ping = put(&mut state, &pinger.id, slot(P1, Row::Backrow, 1), json!({}));
        (state, [evasive, bare, bolt, zapper, ping])
    }

    /// The listed action of `card` whose targets are exactly `[at(bare)]`, retargeted at `evasive`.
    fn retargeted(
        legal: &[ActionBody],
        card: &CardInstance,
        bare: &CardInstance,
        evasive: &CardInstance,
    ) -> ActionBody {
        let mut action = legal
            .iter()
            .find(|body| match body {
                ActionBody::Play {
                    instance_id,
                    targets: Some(targets),
                    ..
                }
                | ActionBody::Activate {
                    instance_id,
                    targets: Some(targets),
                    ..
                } => *instance_id == card.id && *targets == vec![at(bare)],
                _ => false,
            })
            .cloned()
            .unwrap_or_else(|| panic!("{} is listed at {}: {legal:?}", card.def_id, bare.id));
        match &mut action {
            ActionBody::Play { targets, .. } | ActionBody::Activate { targets, .. } => {
                *targets = Some(vec![at(evasive)]);
            }
            _ => unreachable!(),
        }
        action
    }

    #[test]
    fn i22_a_listed_target_declaration_offering_an_unlawful_card_is_flagged() {
        let (state, [evasive, bare, bolt, zapper, ping]) = listing_board();
        let legal = legal_actions(&state, P1);
        assert_eq!(listed_target_findings(&state, P1, &legal), Vec::<String>::new());
        assert!(invariant("I22", create_invariant_monitor(&state).hidden(&state)).is_empty());

        for (card, verb) in [(&bolt, "play"), (&ping, "activation")] {
            let forged = retargeted(&legal, card, &bare, &evasive);
            let found = listed_target_findings(&state, P1, &[forged]);
            only(
                &found,
                &evasive.id,
                &["I22 unlawful listed target", verb, &card.id, "R4353002"],
            );
        }
        // A Unit's declaration may name an Evasive card (R4353002).
        let forged = retargeted(&legal, &zapper, &bare, &evasive);
        assert_eq!(
            listed_target_findings(&state, P1, &[forged]),
            Vec::<String>::new()
        );
    }

    #[test]
    fn i22_an_open_target_prompt_offering_an_unlawful_card_is_flagged() {
        let mut state = board("i22-offered");
        let evasive = granted(&mut state, P2, 1, Keyword::Evasive);
        let bare = put(&mut state, "fx-1", slot(P2, Row::Units, 2), json!({}));
        let chooser = one(&mut state, &PA.chooser.id);
        let mut state = act_ok(
            &state,
            json!({ "type": "play", "instanceId": chooser.id, "playerId": "p1" }),
        )
        .state;
        let pending = state.pending.as_ref().expect("the chooser's prompt");
        assert_eq!(pending.kind, PromptKind::Target);
        let offered: Vec<&Selection> = pending.options.iter().map(|option| &option.selection).collect();
        assert_eq!(offered, vec![&at(&bare)]);
        assert!(invariant("I22", create_invariant_monitor(&state).hidden(&state)).is_empty());

        let pending = state.pending.as_mut().expect("the chooser's prompt");
        let mut forged = pending.options[0].clone();
        forged.key = evasive.id.clone();
        forged.selection = at(&evasive);
        pending.options.push(forged);
        let found = invariant("I22", create_invariant_monitor(&state).hidden(&state));
        only(
            &found,
            &evasive.id,
            &["I22 unlawful target offered", &chooser.id, "R4353002"],
        );
    }
}

mod i23 {
    use super::*;
    use jackioh_engine::effects;
    use jackioh_engine::subsystems::unit_text::UNIT_TEXT_KEY;

    const KEYWORD: &str = "stand-in (1) 4/4 Immutable";
    const INDESTRUCTIBLE: &str = "stand-in (1) 4/4 Indestructible";
    const PLAIN: &str = "stand-in (1) 4/4";
    const TRAP: &str = "stand-in (0) Trap";
    const FIELD_SPELL: &str = "stand-in (0) Field Spell";

    /// I23 of one step from `before` to `after`, read as the fuzz reads it.
    fn i23(before: &GameState, events: &[GameEvent], after: &GameState) -> Vec<String> {
        let mut monitor = create_invariant_monitor(before);
        monitor.before(before, before.active, &ActionBody::EndTurn);
        invariant("I23", monitor.after(events, after))
    }

    /// `effect` applied as p1's with no card of its own and settled, as a card's effect is (§10.3).
    fn settled(state: &mut GameState, effect: Effect) -> Vec<GameEvent> {
        settled_by(state, None, effect)
    }

    /// `effect` applied as `source`'s, under its controller (none: p1's with no card of its own), and
    /// settled, as a card's effect is (§10.3).
    fn settled_by(state: &mut GameState, source: Option<&CardInstance>, effect: Effect) -> Vec<GameEvent> {
        let mut events: Vec<GameEvent> = Vec::new();
        let mut rng = Rng::new(&state.seed.clone(), state.rng_cursor);
        {
            let mut sink = EngineSink::new(state, &mut events, &mut rng);
            {
                let options = HookOptions {
                    controller: Some(source.map_or(P1, |card| card.controller)),
                    ..Default::default()
                };
                let mut ctx = make_context(&mut sink, source, options);
                (effect.apply)(&mut ctx);
            }
            settle(&mut sink, SettleOptions::default());
        }
        state.rng_cursor = rng.cursor();
        events
    }

    /// `def_id` made in `player`'s hand.
    fn in_hand(state: &mut GameState, def_id: &str, player: PlayerId) -> String {
        let card = new_instance(state, def_id, player, Zone::Hand { player });
        let id = card.id.clone();
        state.players[player].hand.push(card);
        id
    }

    /// p1's first main phase with the three Immutable stand-ins: one with the keyword in p2's unit zone 1,
    /// an Indestructible one in its unit zone 2 and an Indestructible one in its hand.
    fn holders(seed: &str) -> (GameState, [String; 3]) {
        let mut state = playing(seed);
        let keyword = put(&mut state, KEYWORD, slot(P2, Row::Units, 1), json!({})).id;
        let indestructible = put(&mut state, INDESTRUCTIBLE, slot(P2, Row::Units, 2), json!({})).id;
        let held = in_hand(&mut state, INDESTRUCTIBLE, P2);
        (state, [keyword, indestructible, held])
    }

    fn def_of_id(state: &GameState, id: &str) -> String {
        find_instance(state, id).expect("the card").def_id.clone()
    }

    fn transformed(id: &str, from: &str, to: &str, new_id: &str, hidden_from: Option<&[&str]>) -> GameEvent {
        let mut event = json!({
            "type": "transformed",
            "instanceId": id,
            "fromDefId": from,
            "toDefId": to,
            "newInstanceId": new_id,
        });
        if let Some(players) = hidden_from {
            event["hiddenFrom"] = json!(players);
        }
        json_as(event)
    }

    fn tuned(kind: &str, id: &str, def_id: &str, change: Value) -> GameEvent {
        json_as(json!({ "type": kind, "instanceId": id, "defId": def_id, "change": change }))
    }

    fn degraded(id: &str, def_id: &str) -> GameEvent {
        tuned(
            "degraded",
            id,
            def_id,
            json!({ "kind": "stats", "attack": -1, "health": -3 }),
        )
    }

    fn fused_onto(id: &str, def_id: &str) -> GameEvent {
        json_as(json!({
            "type": "fused",
            "instanceIds": ["i23-piece"],
            "resultInstanceId": id,
            "defId": def_id,
        }))
    }

    /// An edit of a card's record.
    type Edit = fn(&mut CardInstance);

    /// An effect on the card an id names.
    type Verb = fn(&str) -> Effect;

    /// `state` with `edit` made to the card `id`.
    fn edited(state: &GameState, id: &str, edit: impl FnOnce(&mut CardInstance)) -> GameState {
        let mut edited = state.clone();
        edit(find_instance_mut(&mut edited, id).expect("the card"));
        edited
    }

    fn granted(state: &GameState, id: &str, keyword: Keyword) -> GameState {
        edited(state, id, |card| card.granted_keywords.push(keyword))
    }

    fn nerfed(card: &mut CardInstance) {
        card.tuning = Some(json_as(json!({ "attack": -1, "health": -3 })));
    }

    #[test]
    fn i23_a_planted_change_of_each_kind_fails_on_each_immutable_card() {
        let (state, ids) = holders("i23-planted");
        for (at, id) in ids.iter().enumerate() {
            let def = def_of_id(&state, id);
            let mut changes: Vec<(&str, GameEvent)> = vec![
                ("transformed", transformed(id, &def, PLAIN, id, None)),
                ("transformed", transformed(id, &def, &def, id, None)),
                ("degraded", degraded(id, &def)),
                (
                    "upgraded",
                    tuned(
                        "upgraded",
                        id,
                        &def,
                        json!({ "kind": "stats", "attack": 3, "health": 1 }),
                    ),
                ),
                ("fused", fused_onto(id, &def)),
            ];
            // On the field, a Transform is a Replace with a new instance, readable to both players.
            if at < 2 {
                changes.push(("transformed", transformed(id, &def, PLAIN, "i23-new", None)));
            }
            for (kind, event) in changes {
                only(
                    &i23(&state, std::slice::from_ref(&event), &state),
                    id,
                    &["I23 Immutable text changed", kind, "§6.1", "R4353000"],
                );
                // Twice in one step is one finding.
                let twice = [event.clone(), event];
                assert_eq!(i23(&state, &twice, &state).len(), 1, "{kind} on {id}");
            }
        }
        // The same changes on a plain card are clean.
        let mut plain_board = state.clone();
        let plain_id = put(&mut plain_board, PLAIN, slot(P1, Row::Units, 1), json!({})).id;
        assert_eq!(
            i23(
                &plain_board,
                &[degraded(&plain_id, PLAIN), fused_onto(&plain_id, PLAIN)],
                &plain_board
            ),
            Vec::<String>::new()
        );
        // An `after` with no `before` judges nothing.
        let mut unprimed = create_invariant_monitor(&state);
        assert_eq!(
            invariant("I23", unprimed.after(&[degraded(&ids[0], KEYWORD)], &state)),
            Vec::<String>::new()
        );
    }

    #[test]
    fn i23_a_record_change_with_no_event_is_one_finding_naming_the_field() {
        let mut before = playing("i23-record");
        let keyword = put(&mut before, PLAIN, slot(P2, Row::Units, 1), json!({})).id;
        let indestructible = put(&mut before, PLAIN, slot(P2, Row::Units, 2), json!({})).id;
        let held = in_hand(&mut before, PLAIN, P2);
        let before = granted(&before, &keyword, Keyword::Immutable);
        let before = granted(&before, &indestructible, Keyword::Indestructible);
        let before = granted(&before, &held, Keyword::Indestructible);
        let edits: [(&str, Edit); 6] = [
            ("defId", |card| card.def_id = "stand-in (1) 5/5".to_string()),
            ("vanilla", |card| card.vanilla = true),
            ("tuning", nerfed),
            ("hiddenNerfs", |card| card.hidden_nerfs = Some(1)),
            // §6.3 Set stats: Immutable stops it (R23, R1185002).
            ("statsOverride", |card| {
                card.stats_override = Some(json_as(json!({ "attack": 1, "health": 1 })));
            }),
            ("unitText", |card| {
                card.memory.insert(
                    UNIT_TEXT_KEY.to_string(),
                    json!({ "defId": PLAIN, "radiant": false }),
                );
            }),
        ];
        for id in [&keyword, &indestructible, &held] {
            assert_eq!(i23(&before, &[], &before), Vec::<String>::new());
            for (field, edit) in edits {
                let after = edited(&before, id, edit);
                only(
                    &i23(&before, &[], &after),
                    id,
                    &["I23 Immutable record changed", field, "§6.1"],
                );
            }
        }
    }

    #[test]
    fn r4609000_a_card_is_judged_only_while_it_is_immutable_before_and_after_the_step() {
        let mut state = playing("r4609000");
        let id = put(&mut state, PLAIN, slot(P2, Row::Units, 1), json!({})).id;
        let ungranted = state.clone();
        let immutable = granted(&state, &id, Keyword::Immutable);
        let hit = [degraded(&id, PLAIN)];
        // Held through the step, the Nerf is a finding; a grant that lapses in the step, or one that
        // arises in it, judges nothing (R4353000: Immutable for as long as it is Indestructible).
        only(&i23(&immutable, &hit, &immutable), &id, &["I23", "degraded"]);
        assert_eq!(i23(&immutable, &hit, &ungranted), Vec::<String>::new());
        assert_eq!(i23(&ungranted, &hit, &immutable), Vec::<String>::new());
        // A Nerf that took the card's own Indestructible away, or a Vanilla its printed one, is judged
        // still: its text as the step began is what makes it Immutable.
        let (holders, ids) = holders("r4609000-own");
        let stripped = edited(&holders, &ids[1], |card| {
            card.tuning = Some(json_as(json!({ "removeKeywords": ["Indestructible"] })));
        });
        only(
            &i23(&holders, &[degraded(&ids[1], INDESTRUCTIBLE)], &stripped),
            &ids[1],
            &["I23", "degraded"],
        );
        let vanilla = edited(&holders, &ids[1], |card| card.vanilla = true);
        only(&i23(&holders, &[], &vanilla), &ids[1], &["I23", "vanilla"]);
        // A Dormant card is not read (I19's ground, R1839000).
        let mut dormant = playing("r4609000-dormant");
        let sleeper = put(&mut dormant, KEYWORD, slot(P2, Row::Units, 1), json!({})).id;
        let dormant = edited(&dormant, &sleeper, |card| {
            card.slumber = Some(Slumber { turns: Some(2) })
        });
        assert_eq!(
            i23(&dormant, &[degraded(&sleeper, KEYWORD)], &dormant),
            Vec::<String>::new()
        );
        // A face-down Trap's text is dormant; a face-up one is read.
        let mut backrow = playing("r4609000-backrow");
        let trap = put(&mut backrow, TRAP, slot(P2, Row::Backrow, 1), json!({})).id;
        let field_spell = put(&mut backrow, FIELD_SPELL, slot(P2, Row::Backrow, 2), json!({})).id;
        let face_down = granted(&backrow, &trap, Keyword::Immutable);
        assert_eq!(
            face_down.players[P2].backrow[0].as_ref().map(|card| card.face_up),
            Some(None)
        );
        assert_eq!(
            i23(&face_down, &[degraded(&trap, TRAP)], &face_down),
            Vec::<String>::new()
        );
        let face_up = edited(&face_down, &trap, |card| card.face_up = Some(true));
        only(
            &i23(&face_up, &[degraded(&trap, TRAP)], &face_up),
            &trap,
            &["I23", "degraded"],
        );
        // An Indestructible Field Spell is no Unit card, so it is not Immutable (R4353000); one with the
        // keyword is.
        let indestructible = granted(&backrow, &field_spell, Keyword::Indestructible);
        assert_eq!(
            i23(
                &indestructible,
                &[degraded(&field_spell, FIELD_SPELL)],
                &indestructible
            ),
            Vec::<String>::new()
        );
        let keyword = granted(&backrow, &field_spell, Keyword::Immutable);
        only(
            &i23(&keyword, &[degraded(&field_spell, FIELD_SPELL)], &keyword),
            &field_spell,
            &["I23", "degraded"],
        );
        // Radiant is the card's own text (R23): a `radiantSet` and the flag it sets are no finding.
        let radiant = edited(&holders, &ids[0], |card| card.radiant = true);
        let zone = serde_json::to_value(&find_instance(&holders, &ids[0]).expect("the card").zone)
            .expect("a zone serializes");
        let set: GameEvent =
            json_as(json!({ "type": "radiantSet", "instanceId": ids[0], "defId": KEYWORD, "zone": zone }));
        assert_eq!(i23(&holders, &[set], &radiant), Vec::<String>::new());
    }

    #[test]
    fn r4609001_a_replace_off_the_field_and_a_none_cue_are_lawful_and_i23_allows_them() {
        let (state, ids) = holders("r4609001");
        let held = &ids[2];
        let mut library = state.clone();
        let deep = new_instance(&mut library, INDESTRUCTIBLE, P2, Zone::Library { player: P2 });
        let deep_id = deep.id.clone();
        library.players[P2].library.push(deep);
        let mut replaced = library.clone();
        replaced.players[P2].hand.retain(|card| card.id != *held);
        replaced.players[P2].library.retain(|card| card.id != deep_id);
        let replaces = [
            transformed(held, INDESTRUCTIBLE, PLAIN, "i23-new", Some(&["p1"])),
            transformed(&deep_id, INDESTRUCTIBLE, PLAIN, "i23-deep", Some(&["p1", "p2"])),
        ];
        assert_eq!(i23(&library, &replaces, &replaced), Vec::<String>::new());
        // R440's cue on a card nothing could change.
        let cue = tuned("degraded", &ids[0], KEYWORD, json!({ "kind": "none" }));
        assert_eq!(i23(&state, &[cue], &state), Vec::<String>::new());
        // A real Transform of the hand card replaces it (R35); a real Nerf leaves it as it is.
        let mut real = state.clone();
        let events = settled(
            &mut real,
            effects::transform(json_as(json!({ "instanceId": held, "defId": PLAIN }))),
        );
        assert!(find_instance(&real, held).is_none(), "{events:?}");
        assert_eq!(i23(&state, &events, &real), Vec::<String>::new());
        let mut real = state.clone();
        let events = settled(
            &mut real,
            effects::degrade(json_as(json!({ "instanceId": held }))),
        );
        assert_eq!(i23(&state, &events, &real), Vec::<String>::new());
        assert_eq!(
            find_instance(&real, held).map(|card| card.tuning.clone()),
            Some(None)
        );
        // A Replace on the field, and a Transform in place in a hand, are findings.
        only(
            &i23(
                &state,
                &[transformed(&ids[0], KEYWORD, PLAIN, "i23-new", None)],
                &state,
            ),
            &ids[0],
            &["I23", "transformed"],
        );
        only(
            &i23(
                &state,
                &[transformed(
                    held,
                    INDESTRUCTIBLE,
                    INDESTRUCTIBLE,
                    held,
                    Some(&["p1"]),
                )],
                &state,
            ),
            held,
            &["I23", "transformed"],
        );
    }

    /// R4783002: the event of `id`'s move to an exile (`exiled`) or a graveyard (`enteredGraveyard`).
    fn moved_off(kind: &str, id: &str) -> GameEvent {
        json_as(json!({ "type": kind, "instanceId": id, "defId": INDESTRUCTIBLE, "owner": "p2" }))
    }

    #[test]
    fn r4783002_a_replace_in_an_exile_or_a_graveyard_the_step_sent_the_card_to_is_lawful_and_i23_allows_it() {
        let (state, ids) = holders("r4783002");
        let held = &ids[2];
        let mut gone = state.clone();
        gone.players[P2].hand.retain(|card| card.id != *held);
        // Played, exiled in its own resolution, then replaced there in public (IA #43, R427).
        for kind in ["exiled", "enteredGraveyard"] {
            let events = [
                moved_off(kind, held),
                transformed(held, INDESTRUCTIBLE, PLAIN, "i23-replaced", None),
            ];
            assert_eq!(i23(&state, &events, &gone), Vec::<String>::new(), "{kind}");
        }
        // With no such move, the public replace is a finding, and so is one after the card came back.
        only(
            &i23(
                &state,
                &[transformed(held, INDESTRUCTIBLE, PLAIN, "i23-replaced", None)],
                &gone,
            ),
            held,
            &["I23", "transformed"],
        );
        let back: GameEvent = json_as(json!({
            "type": "summoned",
            "player": "p2",
            "instanceId": held,
            "defId": INDESTRUCTIBLE,
            "row": "units",
            "lane": 3,
        }));
        only(
            &i23(
                &state,
                &[
                    moved_off("exiled", held),
                    back,
                    transformed(held, INDESTRUCTIBLE, PLAIN, "i23-replaced", None),
                ],
                &gone,
            ),
            held,
            &["I23", "transformed"],
        );
    }

    /// R4604011 (fuzz seed 7360): a card Immutable by a grant alone (Stinkyscape+ #165 Shadiris) that the
    /// step sends to a graveyard keeps no grant there (R78), so a Buff of it afterwards is lawful; a card
    /// Immutable by its own printed keyword, sent there the same way, is still judged.
    #[test]
    fn r4604011_a_buff_of_a_card_the_move_to_a_graveyard_left_without_its_granted_immutable_is_lawful() {
        use jackioh_engine::zones::{MoveToZoneOptions, OffFieldZone, move_to_zone};
        let mut state = playing("r4604011");
        let lent = put(&mut state, PLAIN, slot(P2, Row::Units, 1), json!({})).id;
        let printed = put(&mut state, KEYWORD, slot(P2, Row::Units, 2), json!({})).id;
        let before = granted(&state, &lent, Keyword::Immutable);
        let buff = json!({ "kind": "stats", "attack": 4, "health": 0 });
        for (id, def_id, judged) in [(&lent, PLAIN, false), (&printed, KEYWORD, true)] {
            let mut after = before.clone();
            let mut card = find_instance(&after, id).expect("the Unit").clone();
            move_to_zone(
                &mut after,
                &mut card,
                OffFieldZone::Graveyard,
                MoveToZoneOptions::default(),
            );
            if let Some(gone) = find_instance_mut(&mut after, id) {
                gone.granted_keywords.clear();
            }
            let events: [GameEvent; 2] = [
                json_as(
                    json!({ "type": "enteredGraveyard", "instanceId": id, "defId": def_id, "owner": "p2" }),
                ),
                tuned("upgraded", id, def_id, buff.clone()),
            ];
            let found = i23(&before, &events, &after);
            if judged {
                only(&found, id, &["I23", "upgraded"]);
            } else {
                assert_eq!(found, Vec::<String>::new(), "{def_id}");
            }
        }
    }

    /// R5166001 (handicapped fuzz seed 5834): a card Immutable by a grant alone (Stinkyscape+ #165
    /// Shadiris) that an attack kills and Reborn returns comes back with no grant (R78), so a Transform of
    /// it afterwards (S+ #33 True Conservative's, into a past version) is lawful, and so is one of a hand
    /// card granted Immutable that the step discards and Reborn returns. A card Immutable by its own
    /// printed keyword, returned the same way, is still judged; so is the grant's card with no return
    /// before the Transform, and a hand card granted Immutable that the step summons straight from the
    /// hand, which keeps its grant (no reset).
    #[test]
    fn r5166001_a_transform_of_a_card_summoned_anew_without_its_granted_immutable_is_lawful() {
        use jackioh_engine::zones::{MoveToZoneOptions, OffFieldZone, move_to_zone};
        let mut state = playing("r5166001");
        let lent = put(&mut state, PLAIN, slot(P2, Row::Units, 1), json!({})).id;
        let printed = put(&mut state, KEYWORD, slot(P2, Row::Units, 2), json!({})).id;
        let held = in_hand(&mut state, PLAIN, P2);
        let before = granted(
            &granted(&state, &lent, Keyword::Immutable),
            &held,
            Keyword::Immutable,
        );
        // The step's end: the card transformed into a new instance, its old one gone to the graveyard.
        let gone = |id: &str| {
            let mut after = before.clone();
            let mut card = find_instance(&after, id).expect("the Unit").clone();
            move_to_zone(
                &mut after,
                &mut card,
                OffFieldZone::Graveyard,
                MoveToZoneOptions::default(),
            );
            after
        };
        let destroyed = |id: &str, def_id: &str| -> GameEvent {
            json_as(json!({
                "type": "destroyed",
                "instanceId": id,
                "defId": def_id,
                "owner": "p2",
                "controller": "p2",
                "attack": 4,
                "maxHealth": 4,
                "killerId": "i23-attacker",
            }))
        };
        let discarded = |id: &str, def_id: &str| -> GameEvent {
            json_as(json!({
                "type": "enteredGraveyard",
                "instanceId": id,
                "defId": def_id,
                "owner": "p2",
            }))
        };
        let summoned = |id: &str, def_id: &str, via: Option<&str>| -> GameEvent {
            let mut event = json!({
                "type": "summoned",
                "player": "p2",
                "instanceId": id,
                "defId": def_id,
                "row": "units",
                "lane": 3,
            });
            if let Some(via) = via {
                event["via"] = json!(via);
            }
            json_as(event)
        };
        let rows: [(&str, &str, Vec<GameEvent>, bool); 4] = [
            (
                &lent,
                PLAIN,
                vec![destroyed(&lent, PLAIN), summoned(&lent, PLAIN, Some("Reborn"))],
                false,
            ),
            (
                &printed,
                KEYWORD,
                vec![
                    destroyed(&printed, KEYWORD),
                    summoned(&printed, KEYWORD, Some("Reborn")),
                ],
                true,
            ),
            (&held, PLAIN, vec![summoned(&held, PLAIN, None)], true),
            (
                &held,
                PLAIN,
                vec![discarded(&held, PLAIN), summoned(&held, PLAIN, Some("Reborn"))],
                false,
            ),
        ];
        for (id, def_id, mut events, judged) in rows {
            events.push(transformed(id, def_id, PLAIN, "i23-older", None));
            let found = i23(&before, &events, &gone(id));
            if judged {
                only(&found, id, &["I23", "transformed"]);
            } else {
                assert_eq!(found, Vec::<String>::new(), "{id} {events:?}");
            }
        }
        only(
            &i23(
                &before,
                &[transformed(&lent, PLAIN, PLAIN, "i23-older", None)],
                &gone(&lent),
            ),
            &lent,
            &["I23", "transformed"],
        );
    }

    #[test]
    fn r4609002_a_fuse_onto_a_card_the_step_made_a_reset_in_place_and_a_restore_are_lawful_and_i23_allows_them()
     {
        // R4353003: the kept card of a Fuse the step made for it.
        let before = playing("r4609002");
        let mut after = before.clone();
        let fresh = put(&mut after, INDESTRUCTIBLE, slot(P1, Row::Units, 1), json!({})).id;
        assert_eq!(
            i23(&before, &[fused_onto(&fresh, INDESTRUCTIBLE)], &after),
            Vec::<String>::new()
        );
        // A record changed beside a restore, a Glitch, or a reset of the card in place.
        let (state, ids) = holders("r4609002-reset");
        let id = &ids[0];
        let changed = edited(&state, id, nerfed);
        only(
            &i23(&state, &[], &changed),
            id,
            &["I23 Immutable record changed", "tuning"],
        );
        let lane = json!({ "player": "p2", "instanceId": id, "defId": KEYWORD, "row": "units", "lane": 1 });
        let mut flickered = lane.clone();
        flickered["type"] = json!("flickered");
        let mut summoned = lane;
        summoned["type"] = json!("summoned");
        let restores: [GameEvent; 4] = [
            json_as(json!({ "type": "rolledBack", "player": "p1", "turnsAgo": 0, "sides": ["p2"] })),
            json_as(json!({ "type": "glitched", "player": "p1", "outcome": "boards" })),
            json_as(flickered),
            json_as(summoned),
        ];
        for event in restores {
            assert_eq!(
                i23(&state, std::slice::from_ref(&event), &changed),
                Vec::<String>::new(),
                "{event:?}"
            );
        }
        // R676: a Glitch's reset counts itself.
        let mut glitched = changed.clone();
        glitched.resets = Some(glitched.resets.unwrap_or(0) + 1);
        assert_eq!(i23(&state, &[], &glitched), Vec::<String>::new());
        // A reset releases the record, never an event after it.
        let flicker: GameEvent = json_as(json!({
            "type": "flickered", "player": "p2", "instanceId": id, "defId": KEYWORD, "row": "units", "lane": 1,
        }));
        only(
            &i23(&state, &[flicker, degraded(id, KEYWORD)], &changed),
            id,
            &["I23 Immutable text changed", "degraded"],
        );
    }

    #[test]
    fn r4609003_a_keyword_kept_for_good_is_no_buff_and_i23_allows_it() {
        let (state, ids) = holders("r4609003");
        let id = &ids[2];
        let flashback = || -> Keyword { json_as(json!({ "kind": "Flashback" })) };
        let kept = edited(&state, id, |card| {
            card.tuning = Some(json_as(json!({ "addKeywords": [{ "kind": "Flashback" }] })));
        });
        let grant: GameEvent =
            json_as(json!({ "type": "keywordGranted", "instanceId": id, "keyword": flashback() }));
        assert_eq!(
            i23(&state, std::slice::from_ref(&grant), &kept),
            Vec::<String>::new()
        );
        // Without its grant, or with a Buff's stats beside it, the tuning is a finding.
        only(
            &i23(&state, &[], &kept),
            id,
            &["I23 Immutable record changed", "tuning"],
        );
        let buffed = edited(&kept, id, |card| {
            card.tuning.as_mut().expect("the tuning").attack = Some(2);
        });
        only(
            &i23(&state, std::slice::from_ref(&grant), &buffed),
            id,
            &["I23 Immutable record changed", "tuning"],
        );
        // A real keyword kept for good, by the card's own text (R23, R1870007).
        let gift =
            || effects::gain_keyword_for_good(json_as(json!({ "keyword": flashback(), "instanceId": id })));
        let me = find_instance(&state, id).cloned().expect("the holder");
        let mut real = state.clone();
        let events = settled_by(&mut real, Some(&me), gift());
        assert!(
            find_instance(&real, id).is_some_and(|card| card.tuning.is_some()),
            "{events:?}"
        );
        assert_eq!(i23(&state, &events, &real), Vec::<String>::new());
        // Another card's is kept off the Immutable card (R5226000).
        let mut refused = state.clone();
        let events = settled(&mut refused, gift());
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, GameEvent::KeywordGranted { .. })),
            "{events:?}"
        );
        assert_eq!(
            find_instance(&refused, id).map(|card| &card.tuning),
            find_instance(&state, id).map(|card| &card.tuning)
        );
        assert_eq!(i23(&state, &events, &refused), Vec::<String>::new());
    }

    #[test]
    fn i23_the_engines_own_refusals_leave_each_immutable_card_clean() {
        let (state, ids) = holders("i23-refusals");
        let verbs: [(&str, Verb); 5] = [
            ("vanilla", |id| {
                effects::vanilla(json_as(json!({ "instanceId": id })))
            }),
            ("transform", |id| {
                effects::transform(json_as(json!({ "instanceId": id, "defId": PLAIN })))
            }),
            ("degrade", |id| {
                effects::degrade(json_as(json!({ "instanceId": id })))
            }),
            ("upgrade", |id| {
                effects::upgrade(json_as(json!({ "instanceId": id })))
            }),
            ("set_stats", |id| {
                effects::set_stats(json_as(json!({
                    "target": { "of": "instance", "instanceId": id },
                    "attack": 1,
                    "health": 1,
                })))
            }),
        ];
        for (name, verb) in verbs {
            for id in &ids[..2] {
                let mut after = state.clone();
                let events = settled(&mut after, verb(id));
                assert_eq!(
                    i23(&state, &events, &after),
                    Vec::<String>::new(),
                    "{name} on {id}"
                );
                let card = find_instance(&after, id).expect("still there");
                let was = find_instance(&state, id).expect("the card");
                assert_eq!(
                    (&card.def_id, card.vanilla, &card.tuning, card.stats_override),
                    (&was.def_id, was.vanilla, &was.tuning, was.stats_override),
                    "{name} on {id}"
                );
            }
        }
        let mut after = state.clone();
        let events = settled(
            &mut after,
            effects::vanilla(json_as(json!({ "instanceId": ids[2] }))),
        );
        assert_eq!(i23(&state, &events, &after), Vec::<String>::new());
        assert!(!find_instance(&after, &ids[2]).expect("in the hand").vanilla);
    }

    #[test]
    fn i23_runs_on_i14_s_branches() {
        let (state, ids) = holders("i23-i14");
        let hit = [degraded(&ids[1], INDESTRUCTIBLE)];
        let branch = |state: &GameState, action: &Action| -> ReduceResult {
            let mut result = reduce(state, action);
            result.events.extend(hit.iter().cloned());
            result
        };
        let found: Vec<String> = listed_refused(&state, P1, &[ActionBody::EndTurn], branch)
            .into_iter()
            .filter(|finding| finding.contains("I23"))
            .collect();
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].starts_with("I14 branch:"), "{}", found[0]);
        assert!(found[0].contains("I23 Immutable text changed"), "{}", found[0]);
        assert!(found[0].contains(&ids[1]), "{}", found[0]);
        // The plain reducer's branch changes no Immutable card's text.
        let clean: Vec<String> = listed_refused(&state, P1, &[ActionBody::EndTurn], reduce)
            .into_iter()
            .filter(|finding| finding.contains("I23"))
            .collect();
        assert_eq!(clean, Vec::<String>::new());
    }
}
