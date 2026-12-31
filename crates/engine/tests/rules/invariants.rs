//! The fuzz monitor's invariants (`testkit/invariants.rs`):
//!
//! I7: a live game with no prompt open owes no paused sequence (`work` empty, `work_cursor` 0; §9.3, §10.3,
//! R113), save under open mulligans (§10.6, R265) or a game over.
//!
//! I9 (#1719): each `turnStarted`, `turnEnded`, `turnAutoEnded`, `gameOver` and `manaChanged` says what its
//! state holds; each `fatigue` is its seat's next at `FATIGUE_DAMAGE` of its count and alone moves
//! `fatigue_count` (§2.4, R3, R315; #1902); a 1v1 hero's health moves only with a `damage`, `healthLost`,
//! `healed`, `healthSet` or `swapped` (§10.3, R2201000; #4025).
//!
//! I17 (#3773): a settled state has no unit at 0 health but R69's or R3539003's, none in Defense Position
//! that R2179000, R2657000, R3543002 or R1849006 switches out, and no hero at 0 that can lose (R2201000); no
//! state has mana or card damage below 0, or a `damage` below 1 (§2.3, §4.5, R63).
//!
//! I18 (#4111): a plain attack does what its seat's combat forecast said (R3100000, R4111000).
//!
//! I20 (#4478): a field card's stored damage moves only with its `damage` and `healed` (§4.4, §10.3, R78).
//!
//! I22 (#4540): no `target` pick aims at a Dormant card (R1839000), an Evasive card in play from a Spell or
//! Field Spell (R4353002) or one Immune to Spells from a Spell (R450), and none but a play's across the slash
//! from its source (R3554003), random draws included (R452's cast, R1200's Mayor); an effect's random pick is
//! no targeting.
//!
//! I23 (#4609): nothing changes an Immutable card's text, by the keyword or by Indestructible on a Unit card
//! (§6.1, R23, R386, R4353000), save the lawful changes (R4609001 to R4609003), a card Immutable for part of
//! the step and a Dormant, face-down or Indestructible Field Spell card (R4609000).
//!
//! I29 (#6540): a card lying on a unit zone, no Unit, is no attacker or target of a declared or listed attack,
//! takes no combat damage and switches no position (R4665000, §3.2); a card the step animates is a Unit.
//!
//! I34 (#10333): a dropped cause (R8517000) is found on I14's sampled branches, and once on a played step.

use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;
use jackioh_engine::wire::SwapWhat;

use crate::rules::fixtures::aura_deaths::{aura_board, register_sweeper, stack_on};
use crate::rules::fixtures::catalog::{spell_def, vanilla_deck};
use crate::rules::fixtures::combat::{big_body, cleaver, plain};
use crate::rules::fixtures::combat_reactions::{POOL, register_e6_fixtures};
use crate::rules::fixtures::giga::{
    GIGA_FIELD, GIGA_UNIT, GROWER, SIDE_UNIT, WIDE_UNIT, register_giga_fixtures,
};
use crate::rules::fixtures::harness::{
    act_ok, back_slot, both, in_hand, live_mut, new_game, put_at, setup_catalog, unit_slot,
};
use crate::rules::fixtures::stinkyscape_verbs::{WARP, register_stinkyscape_verbs};

fn playing(seed: &str) -> GameState {
    past_mulligans(&new_game(seed, None))
}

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
    // Open mulligans (§10.6, R265): owed work waits.
    let mut mulligan = begun.clone();
    mulligan.work.push(orphan());
    mulligan.work_cursor = 1;
    let mut monitor = create_invariant_monitor(&mulligan);
    assert_eq!(orphaned(&monitor.after(&[], &mulligan)), Vec::<&String>::new());

    // A prompt in `pending` (§10.6) resumes it once answered.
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
    // A definition only p1's library carries, unread by p2.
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
    // A face-up Unit whose hook began as `secret` (since changed by a Fuse or Transform), named only by its
    // marker (R2783000).
    let public = put_at(&mut state, "fx-30", unit_slot(P1, 1));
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
        causes: Vec::new(),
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

/// R9157001: Units fused together are a token, so S #135 taking it beneath a Sack ends it (R11), in sight of
/// both seats. It is judged by what it left as, not by the card it was before the Fuse.
#[test]
fn r9157001_a_fused_token_taken_beneath_a_card_was_public_as_it_went() {
    let mut state = playing("i6-held-token");
    let mut defs = catalog_override().expect("the fixture catalog").clone();
    let mut fused = defs["fx-30"].clone();
    fused.id = "fx-998".to_string();
    fused.token = true;
    defs.insert(fused.id.clone(), fused);
    register_catalog(defs);
    let mut found = |left_as: &str| {
        state.applied.push(AppliedAction {
            nonce: format!("i6-held-{left_as}"),
            events: vec![
                GameEvent::HookResolving {
                    source_id: "gone".to_string(),
                    def_id: "fx-30".to_string(),
                    controller: P1,
                    hook: HookKind::Cry,
                    hidden_from: None,
                },
                GameEvent::Held {
                    player: P1,
                    instance_id: "gone".to_string(),
                    def_id: left_as.to_string(),
                    holder_id: "holder".to_string(),
                },
            ],
            causes: Vec::new(),
        });
        let view = view_for(&state, P2);
        let legal = legal_actions(&state, P2);
        invariant("I6", hidden_information_violations(&state, P2, &view, &legal))
    };
    assert_eq!(found("fx-998"), Vec::<String>::new());
    // A card that is no token waits in `held`; one in no pile went unseen, and stays hidden.
    let hidden = found("fx-30");
    assert!(
        hidden.iter().any(|finding| finding.contains("\"gone\"")),
        "{hidden:?}"
    );
}

/// R1852005, R11: a Starship token a full library turned away was public as it went, whatever pieces its
/// `starshipFused` events name beside its id.
#[test]
fn i6_a_starship_that_ceased_at_a_full_library_is_judged_by_itself_not_by_its_pieces() {
    let mut state = playing("i6-overflowed-starship");
    let mut defs = catalog_override().expect("the fixture catalog").clone();
    let mut ship = defs["fx-30"].clone();
    ship.id = "fx-998".to_string();
    ship.token = true;
    defs.insert(ship.id.clone(), ship);
    register_catalog(defs);
    state.applied.push(AppliedAction {
        nonce: "i6-overflowed-starship".to_string(),
        events: vec![
            GameEvent::StarshipFused {
                player: P1,
                instance_id: "gone".to_string(),
                piece_id: "piece".to_string(),
                def_id: "fx-30".to_string(),
                pieces: 1,
                fresh: Some(true),
            },
            GameEvent::LibraryOverflow {
                player: P1,
                instance_id: "gone".to_string(),
                def_id: "fx-998".to_string(),
                outcome: LibraryOverflowOutcome::Ceased,
                radiant: None,
                copy_of: None,
            },
        ],
        causes: Vec::new(),
    });
    let view = view_for(&state, P2);
    let legal = legal_actions(&state, P2);
    let found = invariant("I6", hidden_information_violations(&state, P2, &view, &legal));
    assert!(
        !found.iter().any(|finding| finding.contains("\"gone\"")),
        "{found:?}"
    );
}

/// R9157001, R11: a Fused token that vanishes with no event of its own, as one crushed beneath a Stack card
/// does (R5238003), is judged by what its last Fuse made it, as the view judges it (R97).
#[test]
fn r9157001_a_fused_token_that_vanished_unreported_is_judged_by_what_its_fuse_made_it() {
    let mut state = playing("i6-vanished-fused");
    let mut defs = catalog_override().expect("the fixture catalog").clone();
    let mut fused = defs["fx-30"].clone();
    fused.id = "fx-998".to_string();
    fused.token = true;
    defs.insert(fused.id.clone(), fused);
    register_catalog(defs);
    let mut found = |made: &str| {
        state.applied.push(AppliedAction {
            nonce: format!("i6-vanished-{made}"),
            events: vec![
                GameEvent::HookResolving {
                    source_id: "gone".to_string(),
                    def_id: "fx-30".to_string(),
                    controller: P1,
                    hook: HookKind::Cry,
                    hidden_from: None,
                },
                GameEvent::Fused {
                    instance_ids: vec!["part".to_string(), "gone".to_string()],
                    result_instance_id: "gone".to_string(),
                    def_id: made.to_string(),
                },
            ],
            causes: Vec::new(),
        });
        let view = view_for(&state, P2);
        let legal = legal_actions(&state, P2);
        invariant("I6", hidden_information_violations(&state, P2, &view, &legal))
    };
    assert_eq!(found("fx-998"), Vec::<String>::new());
    let hidden = found("fx-30");
    assert!(
        hidden.iter().any(|finding| finding.contains("\"gone\"")),
        "{hidden:?}"
    );
}

// I12: a switch and an attack share exertion unless the Unit has Deft (§4.1, R49, R636)

fn exertion_state(seed: &str, attacker_def: &str) -> (GameState, String, String) {
    let mut state = playing(seed);
    let attacker = put_at(&mut state, attacker_def, unit_slot(P1, 1));
    let defender = put_at(&mut state, "fx-21", unit_slot(P2, 1));
    (state, attacker.id, defender.id)
}

/// `def_id`'s no-refresh `afterAttack`: I2/I12 hold its kill credit speculative until the settled state
/// proves a refresh.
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

/// `def_id`'s `afterAttack` refresh, whose settled exertion I12 may observe.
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
        token_face: None,
        killer_controller: None,
        fell: None,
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
                    // R20: a later effect switches it back with no second spend.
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

/// Fuzz seed 18 (#7276): forced attacks past the allowance count none, so a later Windfury leaves one.
#[test]
fn r7167000_i2_forced_attacks_past_the_allowance_leave_a_later_windfurys_attack() {
    let (mut state, attacker_id, defender_id) = exertion_state("i2-forced-past", "fx-1");
    live_mut(&mut state, attacker_id.as_str()).exertion.attacked = true;
    let mut monitor = create_invariant_monitor(&state);
    let forced = GameEvent::AttackDeclared {
        attacker_id: attacker_id.clone(),
        target_id: defender_id.clone(),
        forced: true,
        instead_of: None,
    };
    let _ = monitor.before(&state, P1, &ActionBody::EndTurn);
    let found = monitor.after(&[forced.clone(), forced.clone(), forced], &state);
    assert_eq!(invariant("I2", found), Vec::<String>::new());

    live_mut(&mut state, attacker_id.as_str())
        .granted_keywords
        .push(Keyword::Windfury);
    let attack = ActionBody::Attack {
        attacker_id: attacker_id.clone(),
        target_id: defender_id.clone(),
    };
    let _ = monitor.before(&state, P1, &attack);
    let declared = GameEvent::AttackDeclared {
        attacker_id: attacker_id.clone(),
        target_id: defender_id.clone(),
        forced: false,
        instead_of: None,
    };
    assert_eq!(
        invariant("I2", monitor.after(std::slice::from_ref(&declared), &state)),
        Vec::<String>::new()
    );
    // A third, past Windfury's two, is still extra.
    let _ = monitor.before(&state, P1, &attack);
    let found = invariant("I2", monitor.after(&[declared], &state));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].starts_with("I2 extra attack"), "{}", found[0]);
}

/// Fuzz seed 19828 (#7619): a Windfury Frenzy unit's first forced attack kills and refreshes it, its second
/// spends it again, and the attack it then declares is its second of two, not a third.
#[test]
fn r7619007_i2_a_forced_kills_refresh_spent_again_by_a_later_forced_attack_still_counts() {
    for (seed, refreshed, extra) in [
        ("i2-refresh-respent", true, false),
        ("i2-no-refresh", false, true),
    ] {
        let (mut state, attacker_id, defender_id) = exertion_state(seed, "fx-1");
        let other = put_at(&mut state, "fx-21", unit_slot(P2, 2)).id;
        live_mut(&mut state, attacker_id.as_str())
            .granted_keywords
            .extend([Keyword::Windfury, Keyword::Frenzy]);
        let mut monitor = create_invariant_monitor(&state);
        let _ = monitor.before(&state, P1, &ActionBody::EndTurn);
        // The field after the run: one attack spent past Frenzy's refresh, else both of Windfury's.
        let exertion = &mut live_mut(&mut state, attacker_id.as_str()).exertion;
        exertion.attacked = true;
        exertion.attacks = if refreshed { None } else { Some(2) };
        let found = monitor.after(
            &[
                forced_attack(&attacker_id, &defender_id),
                destroyed_by(&defender_id, &attacker_id),
                forced_attack(&attacker_id, &other),
            ],
            &state,
        );
        assert_eq!(invariant("I2", found), Vec::<String>::new());

        let attack = ActionBody::Attack {
            attacker_id: attacker_id.clone(),
            target_id: other.clone(),
        };
        let _ = monitor.before(&state, P1, &attack);
        let found = invariant(
            "I2",
            monitor.after(
                &[GameEvent::AttackDeclared {
                    attacker_id: attacker_id.clone(),
                    target_id: other,
                    forced: false,
                    instead_of: None,
                }],
                &state,
            ),
        );
        assert_eq!(found.len(), usize::from(extra), "{seed}: {found:?}");
    }
}

/// Handicapped fuzz seed 17644 (#9157): a Frenzy unit with one attack a turn made four forced ones, its first
/// and third kills refreshing it, and later gained Windfury, which leaves it one more attack, no second.
#[test]
fn r9157003_i2_forced_attacks_under_a_credit_taken_back_leave_a_later_windfurys_attack() {
    let (mut state, attacker_id, defender_id) = exertion_state("i2-credit-back", "fx-1");
    let other = put_at(&mut state, "fx-21", unit_slot(P2, 2)).id;
    live_mut(&mut state, attacker_id.as_str())
        .granted_keywords
        .push(Keyword::Frenzy);
    let mut monitor = create_invariant_monitor(&state);
    let _ = monitor.before(&state, P1, &ActionBody::EndTurn);
    live_mut(&mut state, attacker_id.as_str()).exertion.attacked = true;
    let found = monitor.after(
        &[
            forced_attack(&attacker_id, &defender_id),
            destroyed_by(&defender_id, &attacker_id),
            forced_attack(&attacker_id, "hero-p2"),
            forced_attack(&attacker_id, &other),
            destroyed_by(&other, &attacker_id),
            forced_attack(&attacker_id, "hero-p2"),
        ],
        &state,
    );
    assert_eq!(invariant("I2", found), Vec::<String>::new());

    live_mut(&mut state, attacker_id.as_str())
        .granted_keywords
        .push(Keyword::Windfury);
    let declared = GameEvent::AttackDeclared {
        attacker_id: attacker_id.clone(),
        target_id: "hero-p2".to_string(),
        forced: false,
        instead_of: None,
    };
    let attack = ActionBody::Attack {
        attacker_id,
        target_id: "hero-p2".to_string(),
    };
    for extra in [0, 1] {
        let _ = monitor.before(&state, P1, &attack);
        let found = invariant("I2", monitor.after(std::slice::from_ref(&declared), &state));
        assert_eq!(found.len(), extra, "{found:?}");
    }
}

#[test]
fn r7167000_i12_a_forced_kill_that_refreshes_nothing_does_not_forget_a_spent_switch() {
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
    // R7167000: the forced attacks spend the attack, so the field shows it spent.
    find_instance_mut(&mut state, &attacker_id)
        .expect("the attacker")
        .exertion
        .attacked = true;
    assert_eq!(
        invariant(
            "I12",
            monitor.after(
                &[
                    forced_attack(&attacker_id, &defender_id),
                    destroyed_by(&defender_id, &attacker_id),
                    // R53: a second forced attack spends no speculative refresh.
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

/// #7377 (fuzz seed 12414): an attack a step nests after the Unit's chosen switch (My Pawn's autopilot, R84)
/// is judged by the Deft its declaration was allowed with (R49); a grant for the turn is gone by the step's
/// end, where the switch and the attack both stand.
#[test]
fn i12_a_nested_attack_is_judged_by_the_deft_it_was_declared_with() {
    use jackioh_engine::testkit::seams::{AttackAllowance, RunStream, push_stream, start_run_record};
    let (mut state, attacker_id, _) = exertion_state("i12-nested-deft", "fx-1");
    let switch = ActionBody::SwitchPosition {
        instance_id: attacker_id.clone(),
    };
    let declared = GameEvent::AttackDeclared {
        attacker_id: attacker_id.clone(),
        target_id: "hero-p2".to_string(),
        forced: false,
        instead_of: None,
    };
    for deft in [true, false] {
        let mut monitor = create_invariant_monitor(&state);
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
        // The step's own action is another's (the attack My Pawn cancels); the Unit's attack is nested.
        let _ = monitor.before(&state, P1, &ActionBody::EndTurn);
        start_run_record();
        push_stream(
            RunStream::new(&state.seed, std::slice::from_ref(&declared))
                .with_allowances(&[AttackAllowance::new(&attacker_id, 0, 1).with_deft(deft)]),
        );
        let found = invariant("I12", monitor.after(std::slice::from_ref(&declared), &state));
        if deft {
            assert_eq!(found, Vec::<String>::new());
        } else {
            assert_eq!(found.len(), 1, "{found:?}");
            assert!(found[0].starts_with("I12 attack after switch"), "{}", found[0]);
        }
    }
}

/// R9131026 (fuzz seeds 11454, 15029): a Unit that arrived with a drawn Frenzy, killed and died in one action
/// is judged by the Frenzy it declared with; one that declared with none made an extra attack.
#[test]
fn r9131026_i2_reads_a_gone_attackers_frenzy_off_its_declaration() {
    use jackioh_engine::testkit::seams::{AttackAllowance, RunStream, push_stream, start_run_record};
    for (seed, frenzy) in [("i2-drawn-frenzy", true), ("i2-no-frenzy", false)] {
        let (mut state, attacker_id, defender_id) = exertion_state(seed, "fx-1");
        let mut monitor = create_invariant_monitor(&state);
        let mut gone = live_mut(&mut state, &attacker_id).clone();
        jackioh_engine::zones::cease_to_exist(&mut state, &mut gone);
        let declared = |target_id: &str| GameEvent::AttackDeclared {
            attacker_id: attacker_id.clone(),
            target_id: target_id.to_string(),
            forced: false,
            instead_of: None,
        };
        let events = [
            declared(&defender_id),
            destroyed_by(&defender_id, &attacker_id),
            declared("hero-p2"),
        ];
        start_run_record();
        push_stream(RunStream::new(&state.seed, &events).with_allowances(&[
            AttackAllowance::new(&attacker_id, 0, 1).with_frenzy(frenzy),
            AttackAllowance::new(&attacker_id, 2, 1).with_frenzy(frenzy),
        ]));
        let found = invariant("I2", monitor.after(&events, &state));
        if frenzy {
            assert_eq!(found, Vec::<String>::new());
        } else {
            assert_eq!(found.len(), 1, "{found:?}");
            assert!(found[0].starts_with("I2 extra attack"), "{}", found[0]);
        }
    }
}

#[test]
fn i12_a_confirmed_refresh_used_by_an_r1202_substitute_is_clean() {
    let (mut state, declarer_id, defender_id) = exertion_state("i12-r1202-refresh", "fx-1");
    let substitute = put_at(&mut state, "fx-2", unit_slot(P1, 2));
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

    // The forced kill's `mayAttackAgain` reset both halves; the declared attack spent the attack half. R1202
    // names the substitute `attacker_id`, the spent Unit `instead_of`.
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

/// `def_id`'s Death lets its controller's Units attack again, as PB #26 War Drum's does.
fn register_drum(def_id: &str) {
    let mut scripts = registered_scripts().clone();
    scripts.insert(
        def_id.to_string(),
        both(Script {
            death: Some(hook(|ctx| {
                active_units_of(ctx.state, ctx.controller)
                    .iter()
                    .map(|unit| {
                        effects::may_attack_again(json_as(
                            json!({ "target": { "of": "instance", "instanceId": unit.id } }),
                        ))
                    })
                    .collect()
            })),
            ..Script::default()
        }),
    );
    register_scripts(scripts);
}

/// `def_id`'s Death runs `other`'s where it stands, as PB #24 Live Wire's does its neighbor's.
fn register_wire(def_id: &str, other: &str) {
    let mut scripts = registered_scripts().clone();
    let other = other.to_string();
    scripts.insert(
        def_id.to_string(),
        both(Script {
            death: Some(hook(move |_ctx| {
                vec![effects::trigger_death(json_as(json!({ "instanceId": other })))]
            })),
            ..Script::default()
        }),
    );
    register_scripts(scripts);
}

/// Plays `body` for P1 under the monitor: the board it left and what I2 and I12 found.
fn judged(state: &GameState, monitor: &mut InvariantMonitor, body: ActionBody) -> (GameState, Vec<String>) {
    let _ = monitor.before(state, P1, &body);
    let mut input = serde_json::to_value(&body).expect("an action");
    input["playerId"] = json!("p1");
    let result = act_ok(state, input);
    let found = monitor
        .after(&result.events, &result.state)
        .into_iter()
        .filter(|finding| finding.starts_with("I2 ") || finding.starts_with("I12"))
        .collect();
    (result.state, found)
}

/// R9689002: a Unit another card's Death refreshed has its switch and one attack back, and I2 and I12 know it.
#[test]
fn r9689002_a_refresh_from_another_cards_death_is_credited_once() {
    let (mut state, spent, wall) = exertion_state("r9689002-refresh", "fx-1");
    let drum = put_at(&mut state, "fx-2", unit_slot(P1, 2)).id;
    let attack = |attacker_id: &str, target_id: &str| ActionBody::Attack {
        attacker_id: attacker_id.to_string(),
        target_id: target_id.to_string(),
    };
    let switch = || ActionBody::SwitchPosition {
        instance_id: spent.clone(),
    };
    register_drum("fx-2");
    for (first, then) in [
        (switch(), switch()),
        (switch(), attack(&spent, "hero-p2")),
        (attack(&spent, "hero-p2"), attack(&spent, "hero-p2")),
    ] {
        let mut monitor = create_invariant_monitor(&state);
        let mut board = state.clone();
        if matches!(
            (&first, &then),
            (ActionBody::SwitchPosition { .. }, ActionBody::Attack { .. })
        ) {
            // Its one switch takes it out of Defense Position, so it may attack once refreshed.
            live_mut(&mut board, &spent).position = Some(Position::Def);
        }
        for body in [first, attack(&drum, &wall), then.clone()] {
            let (left, found) = judged(&board, &mut monitor, body);
            assert_eq!(found, Vec::<String>::new());
            board = left;
        }
        let _ = monitor.before(&board, P1, &then);
        let again = match &then {
            ActionBody::SwitchPosition { instance_id } => GameEvent::PositionSwitched {
                instance_id: instance_id.clone(),
                position: Position::Def,
            },
            _ => GameEvent::AttackDeclared {
                attacker_id: spent.clone(),
                target_id: "hero-p2".to_string(),
                forced: false,
                instead_of: None,
            },
        };
        let found: Vec<String> = monitor
            .after(&[again], &board)
            .into_iter()
            .filter(|finding| finding.starts_with("I2 ") || finding.starts_with("I12 second switch"))
            .collect();
        assert_eq!(found.len(), 1, "{then:?}: {found:?}");
    }
}

/// R9689002: a Death set off where its card stands refreshes that card too.
#[test]
fn r9689002_a_drum_set_off_on_the_board_is_credited_its_own_refresh() {
    let (mut state, drum, wall) = exertion_state("r9689002-own-refresh", "fx-1");
    let wire = put_at(&mut state, "fx-2", unit_slot(P1, 2)).id;
    register_drum("fx-1");
    register_wire("fx-2", &drum);
    let switch = ActionBody::SwitchPosition { instance_id: drum };
    let attack = ActionBody::Attack {
        attacker_id: wire,
        target_id: wall,
    };
    let mut monitor = create_invariant_monitor(&state);
    for body in [switch.clone(), attack, switch] {
        let (left, found) = judged(&state, &mut monitor, body);
        assert_eq!(found, Vec::<String>::new());
        state = left;
    }
}

// I9: what an action announces is what it left (#1719)

fn wire_findings(start: &GameState, events: &[GameEvent], state: &GameState) -> Vec<String> {
    create_invariant_monitor(start)
        .after(events, state)
        .into_iter()
        .filter(|finding| finding.starts_with("I9"))
        .collect()
}

fn tampered(events: &[GameEvent], tamper: impl Fn(&GameEvent) -> Option<GameEvent>) -> Vec<GameEvent> {
    events
        .iter()
        .map(|event| tamper(event).unwrap_or_else(|| event.clone()))
        .collect()
}

/// p1 ends their first turn.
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
            GameEvent::GameOver { .. } => Some(GameEvent::GameOver {
                winner,
                reason,
                won_by: None,
            }),
            _ => None,
        });
        let found = wire_findings(&start, &events, &result.state);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].starts_with("I9 wrong game over"), "{}", found[0]);
    }
}

#[test]
fn r7053001_i9_holds_won_by_to_the_ending() {
    let start = playing("i9-won-by");
    let result = reduce(&start, &Action::new(ActionBody::Concede, P1, "i9-won-by"));
    assert!(result.error.is_none(), "{:?}", result.error);
    assert_eq!(
        wire_findings(&start, &result.events, &result.state),
        Vec::<String>::new()
    );
    let named = tampered(&result.events, |event| match event {
        GameEvent::GameOver { winner, reason, .. } => Some(GameEvent::GameOver {
            winner: *winner,
            reason: *reason,
            won_by: Some("fx-1".to_string()),
        }),
        _ => None,
    });
    let stray = wire_findings(&start, &named, &result.state);
    assert_eq!(stray.len(), 1, "{stray:?}");
    assert!(stray[0].starts_with("I9 stray wonBy"), "{}", stray[0]);

    let mut won = result.state.clone();
    won.result = Some(GameResult {
        winner: Winner::P2,
        reason: GameOverReason::WonByEffect,
    });
    let as_won = |won_by: Option<&str>| {
        result
            .events
            .iter()
            .map(|event| match event {
                GameEvent::GameOver { .. } => GameEvent::GameOver {
                    winner: Winner::P2,
                    reason: GameOverReason::WonByEffect,
                    won_by: won_by.map(str::to_string),
                },
                other => other.clone(),
            })
            .collect::<Vec<GameEvent>>()
    };
    assert_eq!(
        wire_findings(&start, &as_won(Some("fx-1")), &won),
        Vec::<String>::new()
    );
    let missing = wire_findings(&start, &as_won(None), &won);
    assert_eq!(missing.len(), 1, "{missing:?}");
    assert!(missing[0].starts_with("I9 missing wonBy"), "{}", missing[0]);
    let unknown = wire_findings(&start, &as_won(Some("no-such-card")), &won);
    assert_eq!(unknown.len(), 1, "{unknown:?}");
    assert!(unknown[0].starts_with("I9 unknown wonBy"), "{}", unknown[0]);
}

// I9: each fatigue draw is the seat's next, at its damage (#1902)

/// p1 ends their first turn into p2's draw from an empty library after `taken` fatigue draws: `fatigue` draw
/// `taken + 1` (§2.4, R3, R315).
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
    // R183: a Hard seat's start-of-turn draws from an empty library are two fatigue steps, N then N + 1, in
    // one endTurn (handicap.rs's case).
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
    // In one action, each seat's interleaved fatigue draws count on from its own last.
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
    // R676: the reset deals a new game; counts start at 0.
    let mut reset = playing("i9-fatigue-reset");
    reset.resets = Some(late.resets.unwrap_or(0) + 1);
    assert_eq!(reset.players[P1].fatigue_count, 0);
    assert_eq!(i9(monitor.after(&[], &reset)), Vec::<String>::new());
    // The new game's first fatigue draw is draw 1: the shadow restarts.
    let mut next = reset.clone();
    next.players[P1].fatigue_count = 1;
    assert_eq!(
        i9(monitor.after(&[fatigue(P1, 1, FATIGUE_DAMAGE(1))], &next)),
        Vec::<String>::new()
    );
    // With `resets` unmoved, the same drop to 0 is a silent move.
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
        crit: None,
    }
}

fn hero_healed(target_id: &str, amount: i32) -> GameEvent {
    GameEvent::Healed {
        target_id: target_id.to_string(),
        amount,
        via: None,
    }
}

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

    assert_eq!(
        hero_health_findings(&start, &[hero_healed("fx-1", 4)], &start),
        Vec::<String>::new()
    );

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
    // R676: the reset deals a new game; heroes start whole.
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
    // With `resets` unmoved, the same jump to 30 is a silent move.
    let mut jumped = late.clone();
    jumped.players[P1].hero.health = 30;
    let found = health(create_invariant_monitor(&late).after(&[], &jumped));
    assert_eq!(found.len(), 1, "{found:?}");
}

// I16: a card's own record agrees with the pile that holds it (§3.2, R78, R766)
fn i16(state: &GameState) -> Vec<String> {
    invariant("I16", create_invariant_monitor(state).after(&[], state))
}

#[track_caller]
fn only(found: &[String], id: &str, cites: &[&str]) {
    assert_eq!(found.len(), 1, "{found:?}");
    for want in std::iter::once(id).chain(cites.iter().copied()) {
        assert!(found[0].contains(want), "{}", found[0]);
    }
}

#[test]
fn i16_a_game_with_cards_in_every_pile_and_on_both_boards_is_clean() {
    let mut state = playing("i16-clean");
    put_at(&mut state, "fx-1", unit_slot(P1, 1));
    put_at(&mut state, "fx-21", unit_slot(P2, 2));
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
    let unit = put_at(&mut state, "fx-1", unit_slot(P1, 1));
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
    // A Buff on a hand card rides it onto the field (B5 E38); a price change stays (R386).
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
    // A copy carries its source's overrides to a hand or library (R57, R1242, R2198001).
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

/// R9157007 (handicapped fuzz seed 19895): a Tribute's Death ended the game while the card it paid for was
/// still in hand, holding the Embiggen chosen for it. In a game still on, that is a leftover.
#[test]
fn r9157007_i16_a_play_the_games_end_cut_off_leaves_its_choices_on_its_card() {
    let mut state = playing("i16-over");
    state.players[P1].hand[0].embiggened = Some(true);
    let id = state.players[P1].hand[0].id.clone();
    only(&i16(&state), &id, &["R78", "embiggened"]);
    state.result = Some(GameResult {
        winner: Winner::P1,
        reason: GameOverReason::HeroDeath,
    });
    assert_eq!(i16(&state), Vec::<String>::new());
    state.players[P1].hand[0].damage = 2;
    only(&i16(&state), &id, &["R78", "damage"]);
}

/// R3566004: a card evolved in its graveyard keeps its Evolve's buff, keywords and stats there for Flashback;
/// field damage stays a leftover (R78).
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

/// R3920000: a card evolved in a graveyard or exile pile drops its Evolve on reaching a hand or library
/// (handicapped fuzz seed 2788: S+ #6.2, back in hand by TG #55).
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

/// R7619005: a card holding gains it marked `PILE_GAINS_KEY` in its pile (S+ #6.2 since issue #7619) keeps
/// them there as an evolved one did, field damage staying a leftover, and drops them on reaching a hand or
/// library; unmarked, the same gains are R78 leftovers.
#[test]
fn r7619005_gains_marked_in_a_pile_are_kept_there_and_dropped_on_reaching_a_hand_or_a_library() {
    let ripe = |state: &mut GameState, pile: Zone, marked: bool| {
        let mut cheese = new_instance(state, "fx-2", P1, pile);
        if marked {
            cheese
                .memory
                .insert(jackioh_engine::zones::PILE_GAINS_KEY.to_string(), json!(true));
        }
        cheese.buffs = AttackHealth { attack: 5, health: 5 };
        cheese.granted_keywords = vec![json_as(json!({ "kind": "Flashback" }))];
        cheese.stats_override = Some(AttackHealth { attack: 0, health: 0 });
        cheese
    };
    let mut state = playing("r7619005");
    let unmarked = ripe(&mut state, Zone::Graveyard { player: P1 }, false);
    let unmarked_id = unmarked.id.clone();
    state.players[P1].graveyard.push(unmarked);
    only(&i16(&state), &unmarked_id, &["R78", "buffs"]);

    // A fused part's mark is keyed by its path (R102): fuzz seed 21047's Fuse holding a ripened Cheese.
    let mut state = playing("r7619005");
    let mut fused = ripe(&mut state, Zone::Graveyard { player: P1 }, false);
    fused.memory.insert(
        format!("{}@1.1", jackioh_engine::zones::PILE_GAINS_KEY),
        json!(true),
    );
    state.players[P1].graveyard.push(fused);
    assert_eq!(i16(&state), Vec::<String>::new());

    let mut state = playing("r7619005");
    let marked = ripe(&mut state, Zone::Graveyard { player: P1 }, true);
    let id = marked.id.clone();
    state.players[P1].graveyard.push(marked);
    assert_eq!(i16(&state), Vec::<String>::new());
    state.players[P1].graveyard.last_mut().expect("the card").damage = 2;
    only(&i16(&state), &id, &["R78", "damage"]);

    for from in [ZoneName::Graveyard, ZoneName::Exile] {
        for to in [OffFieldZone::Hand, OffFieldZone::Library] {
            let mut state = playing("r7619005");
            let pile = if from == ZoneName::Graveyard {
                Zone::Graveyard { player: P1 }
            } else {
                Zone::Exile { player: P1 }
            };
            let mut cheese = ripe(&mut state, pile, true);
            if from == ZoneName::Graveyard {
                state.players[P1].graveyard.push(cheese.clone());
            } else {
                state.players[P1].exile.push(cheese.clone());
            }
            move_to_zone(&mut state, &mut cheese, to, MoveToZoneOptions::default());
            let arrived = find_instance(&state, &cheese.id).expect("the card");
            let at = format!("{from:?} to {to:?}");
            assert_eq!(arrived.zone.z(), to.zone_name(), "{at}");
            assert!(arrived.memory.is_empty(), "{at}: the mark goes with the reset");
            assert_eq!(arrived.buffs, AttackHealth { attack: 0, health: 0 }, "{at}");
            assert!(arrived.granted_keywords.is_empty(), "{at}");
            assert_eq!(arrived.stats_override, None, "{at}");
            assert_eq!(i16(&state), Vec::<String>::new(), "{at}");
        }
    }
}

/// One field of R78's reset, given to a card.
type Give = fn(&mut CardInstance);

/// R78's reset clears these too (R3546000, R3554003, R3554007, R3536000): no hand card holds them.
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

/// R3548001: a Woozy draw is stamped before the hand and may carry the stamp, unread, into a library; R78's
/// reset drops it off the field and in a graveyard or exile pile.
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

/// What R78's reset changes yet an off-field card may keep anywhere: `memory` (a hand's R1841003
/// `tributeLowered`, a graveyard's R429 `@returnPrice`) and a spent Brittle count.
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

fn hurt(seed: &str, taken: i32) -> (GameState, String) {
    let mut state = playing(seed);
    let unit = put_at(&mut state, "fx-1", unit_slot(P1, 1));
    find_instance_mut(&mut state, &unit.id).expect("the unit").damage = taken;
    (state, unit.id)
}

/// p1's mulligan prompt left open in `pending` (§10.6).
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

/// R3539003: no health judges a Dormant card, so a 0/0 hull is settled.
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
    // A prompt in `pending` (§10.6): checked once answered.
    let (mut prompted, _) = hurt("i17-wait", 2);
    open_prompt(&mut prompted, "i17-wait");
    assert_eq!(i17(&prompted, &[]), Vec::<String>::new());

    // Open mulligans (§10.6, R265).
    let mut mulligan = begin_game(&new_game("i17-wait", None)).state;
    assert!(mulligan.mulligan.is_some());
    let unit = put_at(&mut mulligan, "fx-1", unit_slot(P1, 1));
    find_instance_mut(&mut mulligan, &unit.id)
        .expect("the unit")
        .damage = 2;
    assert_eq!(i17(&mulligan, &[]), Vec::<String>::new());

    // A game over (§2.5): nothing is checked.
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
    // Even behind an open prompt, no step leaves mana below 0.
    state.players[P2].mana.current = -1;
    open_prompt(&mut state, "i17-mana");
    only(&i17(&state, &[]), "p2", &["negative mana"]);

    // A 2/2 with damage -1 has 3 health: only the damage is wrong.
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
    // After `playing`: registering re-runs `setup_catalog`, adding the Warp fixture.
    register_stinkyscape_verbs();
    put_at(&mut state, WARP, back_slot(P1, 1));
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

/// p1's turn 4 main phase, p1's 3/3 facing p2's 5/10 in lane 1: forecast dealt 3, taken 5, no kill, the
/// attacker falls. R345 keeps p1's turn open after it, or R82 would end it in the step.
fn i18_board(seed: &str) -> (GameState, String, String) {
    let mut state = new_game(seed, None);
    state.turn = 4;
    state.active = P1;
    state.phase = Phase::Main;
    state.players[P1].auto_end_turn = Some(false);
    let attacker = put_at(&mut state, &plain.id, unit_slot(P1, 1));
    let defender = put_at(&mut state, &big_body.id, unit_slot(P2, 1));
    (state, attacker.id, defender.id)
}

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

fn drifted(events: &[GameEvent], target: &str) -> Vec<GameEvent> {
    tampered(events, |event| match event {
        GameEvent::Damage {
            source_id,
            target_id,
            amount,
            combat,
            absorbed,
            via,
            crit,
        } if target_id == target => Some(GameEvent::Damage {
            source_id: source_id.clone(),
            target_id: target_id.clone(),
            amount: amount + 1,
            combat: *combat,
            absorbed: *absorbed,
            via: *via,
            crit: *crit,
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

/// R5238001: an enemy unit in a secret grant's disguise reads to the seat as shown, so no attack on it is
/// judged; an own-side disguise is the truth to its seat, so that attack is.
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

/// `drifted`, its hit on `target` marked a crit as well (R5865000).
fn critted(events: &[GameEvent], target: &str) -> Vec<GameEvent> {
    tampered(&drifted(events, target), |event| match event {
        GameEvent::Damage {
            source_id,
            target_id,
            amount,
            combat,
            absorbed,
            via,
            ..
        } if target_id == target => Some(GameEvent::Damage {
            source_id: source_id.clone(),
            target_id: target_id.clone(),
            amount: *amount,
            combat: *combat,
            absorbed: *absorbed,
            via: *via,
            crit: Some(true),
        }),
        _ => None,
    })
}

#[test]
fn r5865607_i18_a_combat_with_a_crit_is_not_judged_against_the_forecast() {
    let (state, attacker, defender) = i18_board("r5865607-i18-crit");
    let (mut monitor, result) = i18_attack(&state, &attacker, &defender);
    assert_eq!(
        i18(&mut monitor, &critted(&result.events, &defender), &result.state),
        Vec::<String>::new()
    );
    assert_eq!(monitor.forecast_judged(), 0);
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
                crit: None,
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

/// R4221000 (fuzz seed 9561), R5453000: a "would die" replacement at the post-combat death check
/// (§4.5 step 1) runs with no `trapFired` or `hookResolving`, unforecast, so the engine reports it: here the
/// doomed attacker flickers home.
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

/// R4984000 (the fused pair stinkyscapeplus-160+classic-088), R5453000: a permanent's "When …, Tribute this"
/// (Classic #88's "When your opponent has no Units", R403) that combat's deaths make hold is sacrificed at
/// the post-combat state check, past the forecast (R4379000); the engine reports it, so I18 skips the attack,
/// else judges it.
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

/// R4604010 (fuzz seed 13680), R5453000: a "lethal hit" replacement (Classic #52 fused onto a Unit that stays
/// on the field) cancelling the blow that takes its hero to 0, then healing and drawing, runs unmarked and
/// unforecast; the engine reports it, so I18 skips the attack, else judges it.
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

fn judged_drift(state: &GameState, attacker: &str, defender: &str) -> (usize, Vec<String>) {
    let (mut monitor, result) = i18_attack(state, attacker, defender);
    let events = drifted(&result.events, defender);
    let found = i18(&mut monitor, &events, &result.state);
    (monitor.forecast_judged(), found)
}

// R5453000: I18 skips an attack when the engine reports an attack hook, replacement or Tribute ran in it, not
// when one is merely on the field.

#[derive(Clone, Copy)]
enum Aim {
    Unit,
    Hero,
    /// p2's hero at 3 health: the 3/3's blow is lethal (§4.4 step 4a).
    LethalHero,
}

#[derive(Clone, Copy)]
enum Holder {
    Attacker,
    Defender,
}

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

/// R5453000: p1's attack on `i18_aimed`'s board reports exactly `ran` (the holder's run, or none); I18 skips
/// it if so, else finds its planted drift.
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

/// R4221000's "would die" replacement: its holder flickers home.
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

/// R4604010's "lethal hit" replacement, cancelling a blow taking its hero to 0 (R1704001).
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

/// Attacking the hero, the attacker survives and its flicker idles; on the 5/10 it falls and the flicker
/// answers.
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

/// The 5/10's cancel answers only a blow lethal to its own hero, never an attack on it.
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

/// The 5/10's "When your opponent has no Units, Tribute this" (R403) holds only once the 3/3 falls.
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

/// "After one of your Units attacks" (R2199000) is read from the cards acting as combat's check closes: a
/// fallen attacker's answers nothing.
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

/// R3543003: a Frenzy kill's "this may attack again" goes through the "After this attacks" runner with no
/// card text, so no run is reported and I18 judges the attack.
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

/// R4221002 (fuzz seeds 4897 and 6161): a combatant whose leaving brings a card in at the post-combat state
/// check (one dormant beneath it, R1829000, or one it holds, R1850003), whose aura may exile a combatant
/// (Stinkyscape #115): the forecast stops at combat, so I18 skips it.
#[test]
fn r4221002_i18_an_attack_whose_combatant_has_a_card_beneath_or_held_is_not_judged() {
    let (mut state, attacker, _) = i18_board("r4221002-i18-beneath");
    let mut top = new_instance(&mut state, &plain.id, P2, Zone::Hand { player: P2 });
    assert!(place_on_field(
        &mut state,
        &mut top,
        unit_slot(P2, 1),
        json_as(json!({ "stack": true })),
    ));
    assert_eq!(
        beneath_at(&state, unit_slot(P2, 1)).len(),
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

/// R4221004 (fuzz seed 9305): a target whose side reflects what it takes onto the attacker's hero (Reflective
/// Plating's base face, R1849003), the attacker's side holding a damage pool (R3550004): the reflection
/// spends the pool before the strike back, so I18 skips the attack, judged with no pool.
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
    put_at(&mut state, POOL, back_slot(P1, 1));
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

/// R4555001 (fuzz seed 4338): an attacker reflecting what it takes onto the enemy hero (Reflective Plating,
/// either face, R1849003) deals its strike back again to the target's hero after any Trample excess,
/// unforecast: I18 skips its attack on a Unit.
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

/// R5865854: an attack whose damage is set aside (Vainglorious #66 Baron, R5865213) is not judged by I18,
/// nor one on a side that chains its Units (Vainglorious #61 Churnwalker, R5865211, R5865212).
#[test]
fn r5865854_i18_an_attack_on_new_vg_combat_is_not_judged() {
    for flags in [
        StaticFlags {
            delays_attack_damage: Some(true),
            ..StaticFlags::default()
        },
        StaticFlags {
            chains_allies: Some(AllySplit::Even),
            ..StaticFlags::default()
        },
    ] {
        let (state, attacker, defender) = i18_board("r5865854-i18-vg-combat");
        register_i18_script(
            &plain.id,
            Script {
                static_flags: Some(flags),
                ..Script::default()
            },
        );
        assert_eq!(judged_drift(&state, &attacker, &defender), (0, Vec::new()));
    }
}

/// R5344005 (fuzz seed 15235): a Prime's attack summons joiners from its side's hand and deck (R1203), one
/// of which may stay and change the combat by its aura, and the forecast reads no hand or deck, so I18 skips
/// it; the same attack with no joiners is judged.
#[test]
fn r5344005_i18_an_attack_that_summons_joiners_is_not_judged() {
    let (state, attacker, defender) = i18_board("r5344005-i18-joiners");
    let (judged, found) = judged_drift(&state, &attacker, &defender);
    assert_eq!(judged, 1, "the plain attack is judged");
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("I18 forecast drift"), "{}", found[0]);

    // With no hand and no deck the Prime draws no joiner: only its flag keeps I18 from judging it.
    let (mut state, _, defender) = i18_board("r5344005-i18-joiners");
    crate::rules::fixtures::mb22::register();
    state.players[P1].hand.clear();
    state.players[P1].library.clear();
    let prime = put_at(
        &mut state,
        &crate::rules::fixtures::mb22::prime.id,
        unit_slot(P1, 2),
    );
    assert_eq!(
        judged_drift(&state, &prime.id, &defender),
        (0, Vec::new()),
        "an attack that draws joiners from the hand and deck"
    );
}

/// R5865530 (fuzz seeds 65, 123, 200): a striking card's Crit rolls as the hit lands, and the forecast reads
/// no roll, so I18 skips a combat where the attacker or the Unit it attacks has Crit; the plain one is judged.
#[test]
fn r5865530_i18_a_combat_where_a_striking_card_has_crit_is_not_judged() {
    let (state, attacker, defender) = i18_board("r5865530-i18-crit");
    assert_eq!(
        judged_drift(&state, &attacker, &defender).0,
        1,
        "the plain attack is judged"
    );
    for crits in [0, 1] {
        let (mut state, attacker, defender) = i18_board("r5865530-i18-crit");
        let id = if crits == 0 { &attacker } else { &defender };
        find_instance_mut(&mut state, id)
            .expect("on the field")
            .granted_keywords
            .push(json_as(json!({ "kind": "Crit", "n": 25 })));
        assert_eq!(
            judged_drift(&state, &attacker, &defender),
            (0, Vec::new()),
            "a Crit on the {}",
            if crits == 0 { "attacker" } else { "defender" }
        );
    }
}

/// R4318000, R4379000: a Unit the post-combat state check takes off brings in the card dormant beneath it
/// (R1829000), whose aura may act on a combatant unseen by the forecast (R13), so I18 skips the attack (here
/// by a sweep's other hit: a Cleave neighbour's pile is R4221002's skip). With the pile's top standing, the
/// attack is judged.
#[test]
fn r4318000_r4379000_i18_an_attack_whose_settled_deaths_bring_a_card_in_is_not_judged() {
    for (seed, top, under, judged) in [
        ("r4379000-i18-pile-falls", &plain.id, &big_body.id, 0),
        ("r4379000-i18-pile-stands", &big_body.id, &plain.id, 1),
    ] {
        let (mut state, attacker, defender) = i18_board(seed);
        register_sweeper(&plain.id);
        put_at(&mut state, under, unit_slot(P2, 2));
        stack_on(&mut state, top, unit_slot(P2, 2));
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
/// R3554008, on a Unit or the hero) kills the Unit whose aura holds its target up is still judged, as is one
/// with that Unit out of reach: the forecast settles the post-combat state check, foretelling the target's
/// fall a pass later.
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

/// R4379000, §4.5 step 4: a Reborn Charger the Cleave kills is back with its aura before the next pass, so
/// the Big Body stands as forecast.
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

/// `i18_board` plus a 3/8 Cleave Trample Unit in p1's lane 2 facing a 3/3 hurt to 1, between 5/10s in p2's
/// lanes 1 and 3: the forecast splashes 3 on each 5/10 and overflows 2 onto p2's hero (R4290000). The ids of
/// the cleaver, the 3/1 and lane 3's 5/10.
fn i18_cleave_board(seed: &str) -> (GameState, String, String, String) {
    let (mut state, _, _) = i18_board(seed);
    let striker = put_at(&mut state, &cleaver.id, unit_slot(P1, 2));
    find_instance_mut(&mut state, &striker.id)
        .expect("on the field")
        .granted_keywords
        .push(Keyword::Trample);
    let target = put_at(&mut state, &plain.id, unit_slot(P2, 2));
    find_instance_mut(&mut state, &target.id)
        .expect("on the field")
        .damage = 2;
    let beside = put_at(&mut state, &big_body.id, unit_slot(P2, 3));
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
        crit: None,
    };

    // Reborn returns a destroyed unit under its own id (R83): on the field, yet it died.
    let returned = PlayedAttack::read(
        &[hit(&defender, 3), destroyed_by(&defender, &attacker)],
        &state,
        &attacker,
        &defender,
        &[],
    );
    assert!(returned.kills && returned.survives, "{returned}");

    // An exile on damage raises no `destroyed` (R1124): the unit is gone.
    let mut exiled = state.clone();
    find_instance_mut(&mut exiled, &defender)
        .expect("on the field")
        .zone = Zone::Exile { player: P2 };
    let read = PlayedAttack::read(&[hit(&defender, 3)], &exiled, &attacker, &defender, &[]);
    assert!(read.kills, "{read}");

    // A game won another way over a standing hero is no kill (R850).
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

/// R5359001: a `fused` whose kept card is `result_id`, of `def_id`.
fn fused_event(ingredient_id: &str, result_id: &str, def_id: &str) -> GameEvent {
    json_as(json!({
        "type": "fused",
        "instanceIds": [ingredient_id, result_id],
        "resultInstanceId": result_id,
        "defId": def_id,
    }))
}

fn bounced_event(id: &str, def_id: &str, owner: &str) -> GameEvent {
    json_as(json!({ "type": "bounced", "instanceId": id, "defId": def_id, "owner": owner }))
}

/// R5359000: a plain `fx-1` put in p1's unit zone `lane`, grown GIGA by a keeping Fuse: its id.
fn grown_giga(state: &mut GameState, lane: i32) -> String {
    let id = put_at(state, "fx-1", unit_slot(P1, lane)).id;
    find_instance_mut(state, &id).expect("the kept card").giga = Some(true);
    id
}

// I19: nothing reaches a Dormant card (§6.1 Dormant, §3.2, R1839000; #4454), on synthetic events, edited
// records and real steps over `fixtures/slumber.rs`'s Dormant cards.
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

    /// I19 of a fabricated step from `before` to `after`, as the fuzz reads it, the run record (R5432000,
    /// R5500000) the markers' (`RunStream::from_markers`) plus `inner`, a list's or game step's spans.
    fn i19_in(before: &GameState, events: &[GameEvent], after: &GameState, inner: &[RunSpan]) -> Vec<String> {
        let mut monitor = create_invariant_monitor(before);
        monitor.before(before, before.active, &ActionBody::EndTurn);
        push_stream(RunStream::from_markers(&after.seed, events).with_spans(inner));
        invariant("I19", monitor.after(events, after))
    }

    fn i19(before: &GameState, events: &[GameEvent], after: &GameState) -> Vec<String> {
        i19_in(before, events, after, &[])
    }

    /// I19 of `act`'s step on `s`, off the engine's run record (R5500000).
    fn i19_of(s: &mut Scenario, act: impl FnOnce(&mut Scenario)) -> Vec<String> {
        let before = s.state().clone();
        let mut monitor = create_invariant_monitor(&before);
        monitor.before(&before, before.active, &ActionBody::EndTurn);
        act(s);
        invariant("I19", monitor.after(s.last_events(), s.state()))
    }

    fn by_card(range: std::ops::Range<usize>, id: &str, def_id: &str) -> RunSpan {
        RunSpan::card(range, RunCard::named(id, def_id))
    }

    fn put_dormant(state: &mut GameState, def_id: &str, at: zones::ZoneSlot) -> String {
        let card = put_at(state, def_id, at);
        find_instance_mut(state, &card.id).expect("the permanent").slumber = Some(Slumber { turns: Some(2) });
        card.id
    }

    fn dormant_board(seed: &str) -> (GameState, String) {
        let mut state = playing(seed);
        let id = put_dormant(&mut state, "fx-21", unit_slot(P2, 1));
        (state, id)
    }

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
        // A real end of turn: p2's turn start ticks the Dormant card (R1839001).
        let ended = reduce(&state, &Action::new(ActionBody::EndTurn, P1, "i19-end"));
        assert!(ended.error.is_none(), "{:?}", ended.error);
        assert_eq!(i19(&state, &ended.events, &ended.state), Vec::<String>::new());
        // Each sweep passing a Dormant card by (R1839000), beside a Unit it reaches.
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
        // A mark aimed at it reaches it; one taken off with its waiting effect does not (R437).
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
        let twice = [damage_event(&id, 1), damage_event(&id, 2)];
        only(&i19(&state, &twice, &state), &id, &["I19 reached Dormant"]);
        let hit = [marker("fx-1"), damage_event(&id, 1)];
        only(&i19(&state, &hit, &state), &id, &["in fx-1's run"]);
    }

    #[test]
    fn i19_a_record_change_with_no_event_is_one_finding_naming_the_field() {
        let (state, id) = dormant_board("i19-record");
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
        // The countdown is its own (R1839001), as is a zone change along its side (R14).
        let mut after = state.clone();
        find_instance_mut(&mut after, &id)
            .expect("the Dormant card")
            .slumber = Some(Slumber { turns: Some(1) });
        assert_eq!(i19(&state, &[], &after), Vec::<String>::new());
    }

    /// An exile of one of `walk`'s cards on the match rng (The Maestro's pick before #4322).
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

    /// One effect step of `player`'s turn start, the Dormant countdowns (R1839001).
    fn count_down(state: &mut GameState, player: PlayerId) -> Vec<GameEvent> {
        let (mut events, mut rng) = events_and_rng(state);
        {
            let mut sink = EngineSink::new(state, &mut events, &mut rng);
            slumber::awaken_at_turn_start(&mut sink, player);
        }
        state.rng_cursor = rng.cursor();
        events
    }

    /// Silly Silas's rotation (R14) from the active seat.
    fn rotate(state: &mut GameState, direction: RotationDirection, radiant: bool) -> Vec<GameEvent> {
        let (mut events, mut rng) = events_and_rng(state);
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

    /// R4454000: a board swap or rotation carries a Dormant card whole, in the list that made it (a card
    /// hook's, which the record spans, R5500000).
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
        // Its countdown then counts its new controller's turns (R1839001).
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
        let mut hit = events.clone();
        hit.push(damage_event(&id, 1));
        only(
            &i19(&before, &hit, &swapped),
            &id,
            &["I19 reached Dormant", "damage"],
        );

        // A rotation carries it along its side or across the center, Dormant (R14).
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
        // The Radiant rotation bounces a card leaving its caster's side (R14) to its hand, status reset by
        // R78.
        let mut ends = playing("r4454000-radiant");
        let first = put_dormant(&mut ends, "fx-1", unit_slot(P1, 1));
        let last = put_dormant(&mut ends, "fx-2", unit_slot(P1, 5));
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

    /// R5359001: a Fuse's GIGA growth bounces what the kept card now covers, Dormant cards included: I19
    /// allows that bounce after the growing `fused` in its list (R5500000), not without it. A hull's
    /// `starshipFused` after a growth's bounces still frees its fuse (R1852000).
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

        let (before, hull) = dormant_board("r5359001-i19-hull");
        let mut after = before.clone();
        find_instance_mut(&mut after, &hull).expect("the hull").giga = Some(true);
        let other = put_at(&mut after, "fx-2", unit_slot(P1, 3)).id;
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
        // A fuse growing nothing has no bounces: the hull's own fuse is a reach again.
        find_instance_mut(&mut after, &hull).expect("the hull").giga = None;
        only(
            &i19(&before, &grown, &after),
            &hull,
            &["I19 reached Dormant", "fused"],
        );
    }

    /// R5575003 (Duos fuzz seed 1388): a hull's GIGA growth bounces what it covers before its
    /// `starshipFused`; I19 passes the bounces' landings, not another card's.
    #[test]
    fn r5575003_a_hull_s_fuse_frees_it_past_its_growth_s_bounces_and_their_landings() {
        let (before, hull) = dormant_board("r5575003-i19-hull");
        let mut after = before.clone();
        find_instance_mut(&mut after, &hull).expect("the hull").giga = Some(true);
        let other = put_at(&mut after, "fx-2", unit_slot(P1, 3)).id;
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

    /// R5575002 (fuzz seed 11151): an Equip's unspanned fuse growing its host GIGA may bounce a Dormant
    /// card until a span begins.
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
        only(
            &i19(&before, &[grows.clone(), marker("fx-1"), bounce.clone()], &after),
            &id,
            &["I19 reached Dormant", "bounced", "in fx-1's run"],
        );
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
        // p1's turn start: the Napper's countdown ends, the Imprisoned's ticks (R1839001).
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
        // The hull keeps its zone and status, becoming the fusion (R1852000): a new definition.
        let mut after = before.clone();
        find_instance_mut(&mut after, &id).expect("the hull").def_id = "fx-22".to_string();
        let hull = [fused(&id), starship_fused(&id)];
        assert_eq!(i19(&before, &hull, &after), Vec::<String>::new());
        // An Equip's or spell's fuse onto it has no `starshipFused` (R2260000, #4424).
        only(
            &i19(&before, &[fused(&id)], &after),
            &id,
            &["I19 reached Dormant", "fused"],
        );
        let elsewhere = [fused(&id), starship_fused("i19-other")];
        only(&i19(&before, &elsewhere, &after), &id, &["fused"]);
    }

    /// R4604013 (handicapped fuzz seed 12125): a sweep whose Cry first plays another Spell (a fused Call to
    /// Chaos and A Glimpse into the Endless Sea, R43) gets its run back once that Spell resolves: its span
    /// holds the inner Spell's (R5500000), so a Dormant card's exile after the inner list is the sweep's, one
    /// inside it the Spell's reach.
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
        // Another card's run, none, or a marker opened since the sweep's is a reach.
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
        let middle = put_dormant(&mut lane, "fx-21", unit_slot(P2, 3));
        let mut slashed = lane.clone();
        let events = run_effect(&mut slashed, slash_board(json_as(json!({}))), P1);
        assert!(slashed.players[P2].exile.iter().any(|card| card.id == middle));
        let marked: Vec<GameEvent> = std::iter::once(marker("stinkyscapeplus-078"))
            .chain(events.iter().cloned())
            .collect();
        assert_eq!(i19(&lane, &marked, &slashed), Vec::<String>::new());
        // The lane answer continues the slash's list unmarked (R2783000): the record names the slash
        // (R5500000).
        let answered = [by_card(0..events.len(), "i19-slash", "stinkyscapeplus-078")];
        assert_eq!(i19_in(&lane, &events, &slashed, &answered), Vec::<String>::new());
        let mut asked = lane.clone();
        open_prompt(&mut asked, "i19-slash-asked");
        asked.pending.as_mut().expect("a prompt").resume.def_id = "stinkyscapeplus-078".to_string();
        only(&i19(&asked, &events, &slashed), &middle, &["exiled", "no card"]);
        only(&i19(&lane, &events, &slashed), &middle, &["exiled"]);
    }

    /// R7905000: a hole swallowing Dormant piles exiles one as the state check opens it and at a pull, and
    /// steps another a lane closer; I19 allows all of it.
    #[test]
    fn r7905000_i19_allows_the_hole_exiling_and_pulling_a_dormant_pile() {
        let mut s = board("p1", json!([]), json!([]), json!([]), json!([]));
        let in_lane = put_dormant(s.state_mut(), "fx-21", unit_slot(P2, 3));
        let beside = put_dormant(s.state_mut(), "fx-21", unit_slot(P2, 4));
        let far = put_dormant(s.state_mut(), "fx-21", unit_slot(P2, 1));
        s.state_mut().black_hole = Some(jackioh_engine::geometry::BlackHole {
            swallows_dormant: Some(true),
            ..jackioh_engine::geometry::BlackHole::new(3, None)
        });
        let found = i19_of(&mut s, |s| {
            s.end_turn();
        });
        assert_eq!(found, Vec::<String>::new());
        for id in [&in_lane, &beside] {
            assert!(
                s.state().players[P2].exile.iter().any(|card| &card.id == id),
                "{id}"
            );
        }
        let stepped = find_instance(s.state(), &far).expect("on the field");
        assert_eq!(
            stepped.zone,
            Zone::Field {
                player: P2,
                row: Row::Units,
                lane: 2
            }
        );
        assert!(stepped.slumber.is_some(), "still Dormant");
    }

    /// R7905000: I19 allows a Dormant card's `exiled` only under the hole's own game step.
    #[test]
    fn r7905000_i19_still_flags_an_exile_of_a_dormant_card_outside_the_hole_span() {
        let (before, id, swept, exiled) = swept_board("r7905000-span");
        let hole = RunSpan::game(0..exiled.len(), GameStep::BlackHole);
        let checked = RunSpan::game(0..exiled.len(), GameStep::StateCheck);
        assert_eq!(i19_in(&before, &exiled, &swept, &[hole]), Vec::<String>::new());
        // The state check's step opens before the hole's and holds it: the innermost names the run.
        let turn_ended: GameEvent =
            json_as(json!({ "type": "turnEnded", "player": "p1", "turn": 1, "unspentMana": 0 }));
        let nested: Vec<GameEvent> = std::iter::once(turn_ended)
            .chain(exiled.iter().cloned())
            .collect();
        let spans = [
            RunSpan::game(0..nested.len(), GameStep::StateCheck),
            RunSpan::game(1..nested.len(), GameStep::BlackHole),
        ];
        assert_eq!(
            i19_in(&before, &nested, &swept, &spans),
            Vec::<String>::new(),
            "the hole's step nested in the state check's"
        );
        only(
            &i19_in(&before, &exiled, &swept, &[checked]),
            &id,
            &["exiled", "no card"],
        );
        only(&i19(&before, &exiled, &swept), &id, &["exiled", "no card"]);
        let other = [by_card(0..exiled.len(), "i19-other", "fx-1")];
        only(
            &i19_in(&before, &exiled, &swept, &other),
            &id,
            &["exiled", "in fx-1's run"],
        );
    }

    /// `dormant_board`, then p1 exiles p2's board (S+ #79's `exile_board`).
    fn swept_board(seed: &str) -> (GameState, String, GameState, Vec<GameEvent>) {
        let (before, id) = dormant_board(seed);
        let mut swept = before.clone();
        let exiled = run_effect(&mut swept, exile_board(json_as(json!({ "player": "enemy" }))), P1);
        assert!(swept.players[P2].exile.iter().any(|card| card.id == id));
        (before, id, swept, exiled)
    }

    /// R5500000: I19 reads which card's list pushed each change off the run record, not the markers: an exile
    /// inside a sweep's marker window from another card's unmarked list (a delayed effect, a prompt's
    /// continuation) is that card's reach, and one from a game step no card's.
    #[test]
    fn r5500000_an_exile_another_list_pushes_inside_a_sweep_s_marker_window_is_a_reach() {
        let (before, id, swept, exiled) = swept_board("r5500000-window");
        let behind: Vec<GameEvent> = std::iter::once(marker("stinkyscapeplus-079"))
            .chain(exiled)
            .collect();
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
    /// lawful once the record names the sweep, else a reach by no card.
    #[test]
    fn r5500000_a_sweep_s_exile_in_a_list_no_marker_opens_is_lawful() {
        let (before, id, swept, exiled) = swept_board("r5500000-unmarked");
        only(&i19(&before, &exiled, &swept), &id, &["exiled", "no card"]);
        let sweep = [by_card(0..exiled.len(), "i19-sweep", "stinkyscapeplus-079")];
        assert_eq!(i19_in(&before, &exiled, &swept, &sweep), Vec::<String>::new());
    }

    /// R5500000: a board move carries a Dormant card only in the list that made it (R4454000): a
    /// `controlChanged` the record gives another card's list, even in the swap's marker window, is that
    /// card's reach.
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
            // It lies beneath, Dormant and itself (R1839003).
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
        // Dormant only at the step's end: judged from the next.
        assert_eq!(
            i19(&awake, &[damage_event(&id, 1)], &dormant),
            Vec::<String>::new()
        );
        // Woken, then hit (R1839002).
        let woken_first = [awakened(&id), damage_event(&id, 1)];
        assert_eq!(i19(&dormant, &woken_first, &awake), Vec::<String>::new());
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
        let clean: Vec<String> = listed_refused(&state, P1, &[ActionBody::EndTurn], reduce)
            .into_iter()
            .filter(|finding| finding.contains("I19"))
            .collect();
        assert_eq!(clean, Vec::<String>::new());
    }

    #[test]
    fn i14_listed_findings_carry_the_branch_action_and_events() {
        // #5154: a finding names I14's action and its branch's events.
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
        // The monitor's seat loop gives both seats the same findings, `listed` their messages.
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

    /// `effect` applied as p1's and settled as a card's (§10.3): its events.
    fn settled(state: &mut GameState, effect: Effect) -> Vec<GameEvent> {
        let (mut events, mut rng) = events_and_rng(state);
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
        // Outside that world the same `radiantSet` is a reach, the face a record change.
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
        let held = put_dormant(&mut snapshotted, "fx-21", unit_slot(P2, 1));
        // Only this snapshot: the turn's own, of an empty board, would be found first.
        snapshotted.board_history = None;
        record_board_snapshot(&mut snapshotted);
        // Since the snapshot: a piece fused into the held card (R1852000), and a second Dormant card.
        let mut before = snapshotted.clone();
        find_instance_mut(&mut before, &held)
            .expect("the held card")
            .def_id = "fx-22".to_string();
        let later = put_dormant(&mut before, "fx-23", unit_slot(P2, 2));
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

    /// R4524001: after a restore, a card Dormant on a restored side may be reached for the rest of the step,
    /// as the snapshot may hold it awake (R4454002; handicapped seed 1573); not before the restore or on an
    /// unrestored side.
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

    /// R4524002: a Unit running a copied board sweep's text (Stinkyscape #20, R1850000) sweeps as the card it
    /// copies, Dormant cards included (R3539002); the sweep exiles the copier with its copy (R78), so I19
    /// reads each field card's copy as the step begins. A copy of no sweep, or none, sweeps nothing. (I19
    /// alone: other invariants would read the copied card's text, no fixture.)
    #[test]
    fn r4524002_a_unit_running_a_copied_board_sweep_is_read_as_a_sweep_as_the_step_begins() {
        let (mut state, _) = dormant_board("r4524002");
        let copier = put_at(&mut state, "fx-22", unit_slot(P2, 2)).id;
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
        let awake = put_at(&mut state, "fx-22", unit_slot(P2, 2)).id;
        let played = put_at(&mut state, "fx-1", unit_slot(P1, 1)).id;
        // Onto the Dormant card alone nothing happens, as onto an Immutable one (R23, R61).
        let mut onto = state.clone();
        let only_dormant = fuse_cards(json_as(json!({
            "instanceIds": [played],
            "targetInstanceIds": [dormant],
            "pick": "random",
        })));
        let events = run_effect(&mut onto, only_dormant, P2);
        assert!(events.is_empty(), "{events:?}");
        assert_eq!(onto, state, "nothing changed");
        // Beside an awake match the random pick draws the awake one.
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
        // As an ingredient it drops out, too few left to fuse.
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
        let id = put_at(&mut state, "fx-21", unit_slot(P2, 1)).id;
        find_instance_mut(&mut state, &id).expect("the card").brittle = Some(brittle);
        let mut dormant = state.clone();
        find_instance_mut(&mut dormant, &id).expect("the card").slumber = Some(Slumber { turns: Some(3) });
        // p2's turn start ticks no Dormant card's count, crumbling nothing.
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

        // A Burn waits on a Dormant card past its controller's turn end (R7203000), dealt once awake.
        let mut burning = playing("r4454004-burn");
        let id = put_at(&mut burning, "fx-21", unit_slot(P1, 1)).id;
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
            "awake, it burns (R4154000, R7203000)"
        );
    }

    #[test]
    fn r4454005_the_switch_out_of_defense_passes_a_dormant_card_by_until_it_awakens() {
        let mut state = playing("r4454005");
        let id = put_at(&mut state, "fx-21", unit_slot(P2, 1)).id;
        let card = find_instance_mut(&mut state, &id).expect("the card");
        card.position = Some(Position::Def);
        card.granted_keywords = vec![json_as(json!({ "kind": "Indestructible" }))];
        let mut dormant = state.clone();
        find_instance_mut(&mut dormant, &id).expect("the card").slumber = Some(Slumber { turns: Some(2) });
        let check = || Effect::new("r4454005-check", |_ctx| {});
        // The state check leaves the Dormant card in Defense Position, lawful to I17.
        let mut checked = dormant.clone();
        let events = settled(&mut checked, check());
        assert_eq!(
            find_instance(&checked, &id).expect("on the field").position,
            Some(Position::Def)
        );
        assert_eq!(i19(&dormant, &events, &checked), Vec::<String>::new());
        assert_eq!(i17(&checked, &events), Vec::<String>::new());
        // Awake, an Indestructible Unit in Defense Position switches to Attack (R2179000).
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
        assert!(invariant("I20", monitor.after(&[], &bumped)).is_empty());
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
        let id = put_at(&mut state, "fx-1", unit_slot(P1, 1)).id;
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
        // Reborn returns a card at max health less 1, as damage its `summoned` announces.
        let (fresh, id) = hurt("i20-reborn", 0);
        let reborn = with_damage(&fresh, &id, 1);
        assert!(i20(&fresh, &[summoned(&id, json!("Reborn"))], &reborn).is_empty());
        assert_eq!(i20(&fresh, &[summoned(&id, Value::Null)], &reborn).len(), 1);
        // A Glitch's reset (R676) restarts every tally.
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

// I21 (#4508): no Spell changes a Unit Immune to Spells on the field (§6.1, R4453000), on synthetic events,
// real Spells and Units, and the board verbs.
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

    /// I21 of a fabricated step from `before` to `after`, as the fuzz reads it, the run record (R5432000) the
    /// markers' (`RunStream::from_markers`) plus `inner`, a game step's spans, and its lists' destroy
    /// `marks`.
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

    fn i21(before: &GameState, events: &[GameEvent], after: &GameState) -> Vec<String> {
        i21_in(before, events, after, &[], &[])
    }

    /// I21 of `act`'s step on `s`, off the engine's run record (R5432000).
    fn i21_of(s: &mut Scenario, act: impl FnOnce(&mut Scenario)) -> Vec<String> {
        let before = s.state().clone();
        let mut monitor = create_invariant_monitor(&before);
        monitor.before(&before, before.active, &ActionBody::EndTurn);
        act(s);
        invariant("I21", monitor.after(s.last_events(), s.state()))
    }

    fn game(range: std::ops::Range<usize>, step: GameStep) -> RunSpan {
        RunSpan::game(range, step)
    }

    fn by_card(range: std::ops::Range<usize>, id: &str, def_id: &str) -> RunSpan {
        RunSpan::card(range, RunCard::named(id, def_id))
    }

    fn immune_board(seed: &str) -> (GameState, String) {
        let mut state = playing(seed);
        let id = put_at(&mut state, IMMUNE, unit_slot(P2, 1)).id;
        (state, id)
    }

    fn moved(state: &GameState, id: &str, to: OffFieldZone) -> GameState {
        let mut moved = state.clone();
        let mut card = find_instance(&moved, id).expect("the Unit").clone();
        move_to_zone(&mut moved, &mut card, to, MoveToZoneOptions::default());
        assert!(find_instance(&moved, id).is_some_and(|card| card.zone.z() != ZoneName::Field));
        moved
    }

    /// The marker of `def_id`'s hook resolving (R2783000).
    fn marker(def_id: &str) -> GameEvent {
        marker_of("i21-source", def_id)
    }

    fn marker_of(source_id: &str, def_id: &str) -> GameEvent {
        json_as(json!({
            "type": "hookResolving",
            "sourceId": source_id,
            "defId": def_id,
            "controller": "p1",
            "hook": "cry",
        }))
    }

    /// `effect` applied as p1's, cardless, and settled as a card's (§10.3).
    fn settled(state: &mut GameState, effect: Effect) -> Vec<GameEvent> {
        let (mut events, mut rng) = events_and_rng(state);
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
        let mut two = state.clone();
        let other = put_at(&mut two, IMMUNE, unit_slot(P1, 2)).id;
        let plain_id = put_at(&mut two, PLAIN, unit_slot(P2, 3)).id;
        let found = i21(
            &two,
            &[marker(SPELL), buffed(&id), buffed(&other), buffed(&plain_id)],
            &two,
        );
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(found[0].contains(&id) && found[1].contains(&other), "{found:?}");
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
        let trapped = [marker(SPELL), trap_fired(), buffed(&id)];
        assert_eq!(i21(&state, &trapped, &state), Vec::<String>::new());
        let ended: GameEvent =
            json_as(json!({ "type": "turnEnded", "player": "p1", "turn": state.turn, "unspentMana": 0 }));
        assert_eq!(
            i21(&state, &[marker(SPELL), ended, buffed(&id)], &state),
            Vec::<String>::new()
        );
        let after_unit = [marker(SPELL), marker(PLAIN), buffed(&id)];
        assert_eq!(i21(&state, &after_unit, &state), Vec::<String>::new());
        let after_spell = [marker(PLAIN), marker(SPELL), buffed(&id)];
        only(&i21(&state, &after_spell, &state), &id, &["I21", SPELL]);
    }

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
        let id = put_at(&mut before, PLAIN, unit_slot(P2, 1)).id;
        find_instance_mut(&mut before, &id)
            .expect("the Unit")
            .granted_keywords = vec![Keyword::ImmuneToSpells];
        let mut after = before.clone();
        find_instance_mut(&mut after, &id)
            .expect("the Unit")
            .granted_keywords = Vec::new();
        let hit = [marker(SPELL), buffed(&id)];
        assert_eq!(i21(&before, &hit, &after), Vec::<String>::new());
        only(&i21(&before, &hit, &before), &id, &["I21", "buffed"]);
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
        // In the nested play, before its marker, its arrival and unmarked hooks are no Spell's.
        let nested = [marker(SPELL), played.clone(), buffed(&id)];
        assert_eq!(i21(&state, &nested, &state), Vec::<String>::new());
        let resumed = [marker(SPELL), played.clone(), resolved.clone(), buffed(&id)];
        only(&i21(&state, &resumed, &state), &id, &["I21", "buffed", SPELL]);
        // A Unit's run a cast Spell interrupted goes on as the Unit's (a Cast on draw in a start-of-turn
        // hook): only the Spell's run is judged.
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
        // A Unit's hook marked the immune Unit destroyed (R59), then cast a Spell before any state check,
        // whose check collects the mark with no killer or marker. The record holds the death as the state
        // check's, the mark as the Unit's list's (R5432000).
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
        // Cast in a Spell's run, or played by a seat with no run open, the death is the Spell's.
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
        // A death naming its killer is a hit's, judged where it landed, not a collected mark.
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
        let card = put_at(&mut set, SPELL, back_slot(P1, 1));
        find_instance_mut(&mut set, &card.id)
            .expect("the set Spell")
            .set_as = Some(SetAs {
            reveal: RevealAt::Cloaked,
            set_turn: set.turn,
            echo: None,
            revealing: Some(true),
        });
        // Set as the step began, revealed in it (M #99's row, R3806000).
        let reveal = [marker_of(&card.id, SPELL), buffed(&id)];
        assert_eq!(i21(&set, &reveal, &set), Vec::<String>::new());
        // Set only at the step's end: it resolved set, under Paranoia.
        assert_eq!(i21(&before, &reveal, &set), Vec::<String>::new());
        // Fired as a trap in the step, in its graveyard at the end.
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
        let clean: Vec<String> = listed_refused(&state, P1, &[ActionBody::EndTurn], reduce)
            .into_iter()
            .filter(|finding| finding.contains("I21"))
            .collect();
        assert_eq!(clean, Vec::<String>::new());
    }

    /// R5359001: a Fuse's GIGA growth in a Spell's run (S+ Supernova's Alnilam) bounces what the kept card
    /// now covers, an immune Unit included: I21 allows that bounce after the growing `fused`, not without it.
    #[test]
    fn r5359001_a_giga_growth_bounces_an_immune_unit_and_i21_allows_it() {
        let mut state = playing("r5359001-i21");
        let id = put_at(&mut state, IMMUNE, unit_slot(P1, 2)).id;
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
        // A real restore to a snapshot from before the Unit arrived sends it to its hand.
        let mut snapshotted = playing("r4508001-restore");
        snapshotted.board_history = None;
        record_board_snapshot(&mut snapshotted);
        let mut restored_before = snapshotted.clone();
        let later = put_at(&mut restored_before, IMMUNE, unit_slot(P2, 1)).id;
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
        // The attack's window ends at the Spell's next marker: a buff there reaches.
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
        // §4.5 step 1: a Spell's run brings in a Defense bar; the state check switches the Unit out.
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
        // A Burn tick and its removal, and a Toxic tick, all sourceless (R4154000, R3540001).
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
        // A Burn cleared with no tick before it, and a sourced hit, are the Spell's.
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
        // The turn ends, a Spell's hand trigger runs (S #34's Float), a Burn or Toxic tick hits the immune
        // Unit, and the settle collects the kill, no killer or marker (fuzz Radiant rotation, seed 4 with C
        // #3, C #98, S #148, S #169).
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
        // The tick allows the kill alone, whatever the `destroyed`'s max health: a hit of 1 against max
        // health 4 keeps the layers' reading (R4599008) out of it.
        let poisoned = [marker(SPELL), tick(&id, "Toxic", 1, false), death(None)];
        assert_eq!(
            i21_in(&before, &poisoned, &after, &[game(1..3, GameStep::Turn)], &[]),
            Vec::<String>::new()
        );
        // A hit the tick never landed, a tick on another Unit, one before the Spell's marker and a death
        // credited to the running Spell (R4599001) leave the death the Spell's.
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
        // The record holds each tick as the turn end's, where the engine runs it (R5432000).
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

        // p1's "Evolves when all your unit zones are full" Unit, Immune to Spells, one zone short.
        let mut state = playing("r4623000");
        register_evolution_fixtures();
        let id = put_at(&mut state, FULL, unit_slot(P1, 1)).id;
        find_instance_mut(&mut state, &id)
            .expect("the evolving Unit")
            .granted_keywords
            .push(Keyword::ImmuneToSpells);
        let beside = put_at(&mut state, PLAIN, unit_slot(P1, 2)).id;
        for lane in 3..UNIT_ZONES {
            put_at(&mut state, PLAIN, unit_slot(P1, lane));
        }
        // A Spell's summon fills the row; the settled state check evolves the Unit by its own condition
        // (R3536001), its `evolved` unmarked in the Spell's run.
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
        // Its condition failing after the step, the `evolved` is the Spell's (its `evolve` verb).
        let opened = moved(&after, &beside, OffFieldZone::Graveyard);
        only(&i21(&state, &events, &opened), &id, &["I21", "evolved"]);
    }

    #[test]
    fn r5297000_an_immune_unit_s_own_evolve_text_after_the_state_check_evolved_it_is_no_spell_s() {
        use crate::rules::fixtures::evolution::{FULL, register_evolution_fixtures};

        // R4623000's board: p1's Immune to Spells "Evolves when all your unit zones are full" Unit, evolved
        // once a Spell's summon fills the row.
        let mut state = playing("r5297000");
        register_evolution_fixtures();
        let id = put_at(&mut state, FULL, unit_slot(P1, 1)).id;
        find_instance_mut(&mut state, &id)
            .expect("the evolving Unit")
            .granted_keywords
            .push(Keyword::ImmuneToSpells);
        for lane in 2..UNIT_ZONES {
            put_at(&mut state, PLAIN, unit_slot(P1, lane));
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
        // Its Evolve text runs unmarked (C+ #49's "Evolve: Gain Poisonous", fuzz seed 11717): its change to
        // its own card follows the `evolved` in the Spell's run.
        let gain = || -> GameEvent {
            json_as(json!({ "type": "keywordGranted", "instanceId": id, "keyword": { "kind": "Poisonous" } }))
        };
        let mut own = events.clone();
        own.insert(evolved + 1, gain());
        // The record: the state check's, the evolved Unit's list inside it (R5432000).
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
        // Before its `evolved`, or after another run's marker, the grant is the Spell's.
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
        let mut no_world = after.clone();
        no_world.radiant_world = None;
        only(&i21(&before, &events, &no_world), &id, &["I21", "radiantSet"]);
    }

    /// R4599001, R4599008: the immune stand-in's `destroyed`, at max health `max_health`.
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
        // The lethal hit was a Unit's (R42): judged where it landed.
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
        // A death with no killer at full health is the Spell's destroy; one credited to the running Spell,
        // its hit.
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
        // Set face-down and resolving set, the Spell runs as a Trap (R3806000) under its new id.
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
        // R62's tail follows the triggers answering `turnEnded`, unmarked.
        for kind in ["whenever", "endOfTurn"] {
            let tail = [ended.clone(), hook(kind), buffed(&id)];
            assert_eq!(
                i21_in(&state, &tail, &state, &[game(2..3, GameStep::Turn)], &[]),
                Vec::<String>::new(),
                "{kind}"
            );
        }
        // A cast at the turn's end is still a Spell's run, as is a standing trigger before it.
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
        // An aura's loss left its max health at its 3 damage, and the state check destroyed it.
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
        // A sourceless Burn tick in the step adds to its damage (R4508005).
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
        // Fuzz seed 14921: the autopilot's play paid its Tribute after a Spell's standing trigger in the deck
        // resolved unmarked (§10.5 steps 2 and 3).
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
        // With no announcement after it, or another run's marker between, it is the Spell's destroy.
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

    /// R4783000: `state` in p1's turn-start stage (paused by a prompt, R62), p1's Allure waiting on `id`
    /// (R963, Meditative #39.5's).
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
        // The Allure found no room: its entry resolved, its mark came off and the steal destroyed the Unit in
        // place (R4205000), after a Spell the paused start stage ran, unmarked.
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
        // Outside the Allurer's turn-start stage no Allure resolves.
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
        // It died in a Trap's run and came back (Reborn, same id); then a Spell hit it.
        let hit: GameEvent = json_as(json!({
            "type": "damage",
            "sourceId": "i21-source",
            "targetId": id,
            "amount": 1,
            "combat": false,
        }));
        let after_death = [trap_fired(), died(&id, None, 4), marker(SPELL), hit.clone()];
        assert_eq!(i21(&state, &after_death, &state), Vec::<String>::new());
        only(
            &i21(&state, &[marker(SPELL), hit], &state),
            &id,
            &["I21", "damage"],
        );
    }

    #[test]
    fn r4604003_a_card_resolved_unplayed_ends_its_run() {
        let (state, id) = immune_board("r4604003");
        // An answer step resumes a cast whose `cardPlayed` was an earlier step's: its `cardResolved` ends the
        // Spell's run.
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

    /// R5344006 (fuzz seed 2782): an answer step picks a Cast on draw Spell's target inside a Field Spell's
    /// start-of-turn hook; the Field Spell's hit after the cast's `cardResolved` is its own list's in the
    /// record (R5432000), so no Spell's. The Spell's own effects stay judged, in its play and after a nested
    /// one.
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
        let [played, resolved] = play("i21-source", SPELL);
        let inside = [played, marker(SPELL), buffed(&id), resolved];
        only(&i21(&asked, &inside, &state), &id, &["I21", "buffed", SPELL]);
        // A play nested in the resumed Spell's continuation: once it resolves, the Spell's list goes on.
        let [played, resolved] = play("i21-other", PLAIN);
        let nested = [played, resolved, buffed(&id)];
        let resumed = [by_card(0..3, "i21-source", SPELL)];
        only(
            &i21_in(&asked, &nested, &state, &resumed, &[]),
            &id,
            &["I21", "buffed", SPELL],
        );
    }

    /// R5344007 (fuzz seed 11575): FvH #100 casts a card Meditative #40 Feng Shui punishes, whose hit after
    /// the `cardResolved` (R983) lands on a Unit Immune to Spells. The record names the judge for it
    /// (`rules::feng_shui`'s `r5344007_…`), so it is the Field Spell's; one left in the Spell's list is the
    /// Spell's.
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

    /// R5928000 (fuzz seed 14243): a Spell draws from an empty library, and the fatigue hit (§2.4, from no
    /// source) is redirected onto an immune Shield Layer. The record names no card for the hit, so I21 never
    /// reads it as the Spell's; the `fatigue` before it is still the Spell's list's.
    #[test]
    fn r5928000_a_fatigue_hit_a_spell_s_draw_deals_is_no_card_s_in_the_run_record() {
        use jackioh_engine::effects::{DrawArgs, draw};
        use jackioh_engine::testkit::seams::{
            SpanBy, close_stream, open_stream, start_run_record, take_run_record,
        };

        let mut state = playing("r5928000");
        state.players[P1].library.clear();
        let spell = put_at(&mut state, SPELL, back_slot(P1, 1));
        let mut events: Vec<GameEvent> = Vec::new();
        let mut rng = Rng::new(&state.seed.clone(), state.rng_cursor);
        start_run_record();
        let depth = open_stream(&state.seed.clone(), &raw const events);
        {
            let mut sink = EngineSink::new(&mut state, &mut events, &mut rng);
            let options = HookOptions {
                controller: Some(P1),
                ..Default::default()
            };
            let mut ctx = make_context(&mut sink, Some(&spell), options);
            (draw(DrawArgs {
                count: 1,
                player: None,
            })
            .apply)(&mut ctx);
        }
        close_stream(depth, &events, true);
        let record = take_run_record().expect("the record opened above");
        let log = record.log_for(&state.seed, &events);
        let by_of = |at: usize| log.span_at(at).map(|span| &log.spans[span].by);
        let fatigue = events
            .iter()
            .position(|event| matches!(event, GameEvent::Fatigue { .. }))
            .expect("the empty library's fatigue");
        assert!(
            matches!(by_of(fatigue), Some(SpanBy::Card(card)) if card.def_id == SPELL),
            "{:?}",
            by_of(fatigue)
        );
        let hit = events
            .iter()
            .position(|event| matches!(event, GameEvent::Damage { .. }))
            .expect("the fatigue hit");
        assert!(
            matches!(by_of(hit), Some(SpanBy::Card(card))
                if card.instance_id.is_none() && card.def_id.is_empty()),
            "{:?}",
            by_of(hit)
        );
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
        // A card transformed into an exile-aura card arrives with it (S+ #104 turning a Drone into S #115),
        // gone by the step's end; not before it arrives.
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
        // Restored as the snapshot held it (no granted immunity, C+ #35's Rush Token), then exiled by a
        // Spell's next run: gone at the step's end, it is not judged by its starting keywords.
        let banished = moved(&before, &id, OffFieldZone::Exile);
        let restored =
            |side: &str| -> Vec<GameEvent> { vec![marker(SPELL), rolled(side), marker(SPELL), exiled(&id)] };
        assert_eq!(i21(&before, &restored("p2"), &banished), Vec::<String>::new());
        only(&i21(&before, &restored("p1"), &banished), &id, &["I21", "exiled"]);
        // One on the field and immune at the step's end is judged by what it holds then (R4508001).
        only(
            &i21(&before, &[marker(SPELL), rolled("p2"), buffed(&id)], &before),
            &id,
            &["I21", "buffed"],
        );
    }

    #[test]
    fn r4604007_a_black_hole_opened_in_the_step_pulls_at_its_turn_s_end_and_i21_allows_it() {
        use jackioh_engine::geometry::BlackHole;

        // The immune Unit is in p2's lane 1; a Black Hole cast in the step opens in lane 2, pulling at p2's
        // turn end in a Spell's run (R4440050).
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
        // After `turnEnded`, in a Spell's run, the Burn's removal with no hit of its own first (a tick of 0
        // shows nothing; a damage chain's echoes may come between).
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
        // A step resuming a turn's end, its `turnEnded` an earlier step's.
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
        // Once the next turn starts, or outside a turn's end, the removal is the Spell's.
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

    /// R4604012 (handicapped fuzz seed 3928): a Nerf in a Unit's run (Meditative #49.1's Cry) takes an immune
    /// Unit's Immune to Spells away, so a Spell's exile after is no reach. Without the Nerf the exile is a
    /// reach, and so is a Spell's own Nerf.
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

    /// R9157004 (handicapped fuzz seed 18430): Catherine (VG #44) Vanilla'd an immune Unit, in place, so a
    /// Spell's exile after is no reach. A Spell's own Vanilla of it is.
    #[test]
    fn r9157004_once_an_immune_unit_is_vanilla_d_a_spell_s_later_reach_is_lawful() {
        let (state, id) = immune_board("r9157004");
        let gone = moved(&state, &id, OffFieldZone::Exile);
        let vanilla: GameEvent = json_as(json!({
            "type": "transformed",
            "instanceId": id,
            "fromDefId": IMMUNE,
            "toDefId": IMMUNE,
            "newInstanceId": id,
        }));
        assert_eq!(
            i21(
                &state,
                &[marker(PLAIN), vanilla.clone(), marker(SPELL), exiled(&id)],
                &gone
            ),
            Vec::<String>::new()
        );
        only(
            &i21(&state, &[marker(SPELL), vanilla], &gone),
            &id,
            &["I21", "transformed"],
        );
    }

    /// R9157006 (handicapped fuzz seed 23078): Lyra's Bright Bulwark made an immune Unit beside her Vanilla,
    /// so a later Spell destroyed it. Before her Cry, or outside her zones, the reach is still a finding.
    #[test]
    fn r9157006_once_a_bulwark_makes_an_immune_unit_vanilla_a_spell_s_later_reach_is_lawful() {
        let (state, id) = immune_board("r9157006");
        let walled = |lane: i32| {
            let mut after = moved(&state, &id, OffFieldZone::Exile);
            let anchor = put_at(&mut after, PLAIN, unit_slot(P1, lane)).id;
            after.players[P1].bulwarks = Some(vec![json_as(json!({
                "anchorId": anchor, "turnsLeft": 3, "square": true,
            }))]);
            (after, marker_of(&anchor, PLAIN))
        };
        let lanes: Vec<bool> = (1..=5)
            .map(|lane| {
                let (after, cry) = walled(lane);
                i21(&state, &[cry, marker(SPELL), exiled(&id)], &after).is_empty()
            })
            .collect();
        assert!(lanes.contains(&true) && lanes.contains(&false), "{lanes:?}");
        let beside = 1 + lanes.iter().position(|lawful| *lawful).expect("a lane beside it") as i32;
        let (after, cry) = walled(beside);
        only(
            &i21(&state, &[marker(SPELL), exiled(&id), cry], &after),
            &id,
            &["I21", "exiled"],
        );
    }

    /// R9157006 (handicapped fuzz seed 1314): the bulwark's turns ran out before the step did, so none stands
    /// at its end; the zones around where Lyra arrived were Vanilla from her option on.
    #[test]
    fn r9157006_a_bulwark_spent_before_the_step_ends_frees_the_zones_around_it_too() {
        let (state, id) = immune_board("r9157006-spent");
        let slot = slot_of(&state, find_instance(&state, &id).expect("the Unit")).expect("its zone");
        let after = moved(&state, &id, OffFieldZone::Exile);
        let raised = |player: PlayerId, row: &str, lane: i32| -> [GameEvent; 2] {
            [
                json_as(json!({
                    "type": "summoned", "player": player, "instanceId": "lyra", "defId": PLAIN,
                    "row": row, "lane": lane,
                })),
                json_as(json!({
                    "type": "heroicOption", "player": player, "instanceId": "lyra", "defId": PLAIN,
                    "option": "brightBulwark",
                })),
            ]
        };
        let foe = if slot.player == P1 { P2 } else { P1 };
        for (player, row, lane, lawful) in [
            (slot.player, "units", slot.lane + 1, true),
            (slot.player, "backrow", slot.lane, true),
            (foe, "units", slot.lane + 1, true),
            (slot.player, "units", slot.lane + 2, false),
            (foe, "backrow", slot.lane, false),
        ] {
            let [arrives, option] = raised(player, row, lane);
            let found = i21(&state, &[arrives, option, marker(SPELL), exiled(&id)], &after);
            assert_eq!(found.is_empty(), lawful, "{player:?} {row} {lane}: {found:?}");
        }
        let [arrives, option] = raised(slot.player, "units", slot.lane + 1);
        only(
            &i21(&state, &[arrives, marker(SPELL), exiled(&id), option], &after),
            &id,
            &["I21", "exiled"],
        );
    }

    /// R5575004 (handicapped fuzz seed 2603): a Spell after the turn start ending a timed grant of Immune to
    /// Spells (FvH #7 Whimsy!) is no reach; before it, or on a Unit immune by its own keyword, it is.
    #[test]
    fn r5575004_once_a_turn_s_start_ends_a_timed_grant_of_immune_to_spells_a_spell_s_reach_is_lawful() {
        let immune = || vec![Keyword::ImmuneToSpells];
        let timed = |state: &GameState, turns: i32| jackioh_engine::TimedBuff {
            player: P1,
            until_turns_started: state.players[P1].turns_started + turns,
            attack: 0,
            keywords: immune(),
            through: None,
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
            let id = put_at(&mut state, def_id, unit_slot(P2, 1)).id;
            let buff = timed(&state, 1);
            find_instance_mut(&mut state, &id).expect("the Unit").timed_buffs = Some(vec![buff]);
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

    /// R5560001 (#5560): a Unit Immune to Spells through aura cards alone is free once every one has left the
    /// field, though a grant makes it immune again by the step's end; while one stands, a reach is a finding.
    #[test]
    fn r5560001_once_every_aura_card_giving_a_unit_its_immunity_leaves_a_spell_s_later_reach_is_lawful() {
        let mut state = playing("r5560001");
        register_run_record_fixtures();
        let shield = run_record::shield.id.as_str();
        let shields: Vec<String> = [1, 2]
            .map(|lane| put_at(&mut state, shield, back_slot(P2, lane)).id)
            .to_vec();
        let id = put_at(&mut state, PLAIN, unit_slot(P2, 1)).id;
        let mut after = state.clone();
        for card in &shields {
            after = moved(&after, card, OffFieldZone::Exile);
        }
        find_instance_mut(&mut after, &id)
            .expect("the Unit")
            .granted_keywords
            .push(Keyword::ImmuneToSpells);
        let gone = |card: &str| -> GameEvent {
            json_as(json!({ "type": "exiled", "instanceId": card, "defId": shield, "owner": "p2" }))
        };
        let both_gone = [marker(SPELL), gone(&shields[0]), gone(&shields[1]), buffed(&id)];
        assert_eq!(i21(&state, &both_gone, &after), Vec::<String>::new());
        let one_gone = [marker(SPELL), gone(&shields[0]), buffed(&id)];
        only(&i21(&state, &one_gone, &after), &id, &["I21", "buffed"]);
        // #9663: one transformed into another card is gone too; one given a new text in place is not.
        let turned = |into: &str| -> GameEvent {
            json_as(json!({
                "type": "transformed", "instanceId": shields[1], "fromDefId": shield, "toDefId": PLAIN,
                "newInstanceId": into,
            }))
        };
        let other = [marker(SPELL), gone(&shields[0]), turned("c-new"), buffed(&id)];
        assert_eq!(i21(&state, &other, &after), Vec::<String>::new());
        let same = [marker(SPELL), gone(&shields[0]), turned(&shields[1]), buffed(&id)];
        only(&i21(&state, &same, &after), &id, &["I21", "buffed"]);
        only(
            &i21(&state, &[marker(SPELL), buffed(&id)], &after),
            &id,
            &["I21", "buffed"],
        );
    }

    /// R5865909 (#5865's third review, D-5): a card summoned onto the zone an aura card stands on then stacks
    /// on it and frees the Units it alone made immune. A summon onto a zone holding no aura card frees none,
    /// nor does one onto the zone an aura card moved off in the step; one onto where it moved to does.
    #[test]
    fn r5865909_only_a_summon_onto_the_aura_card_s_zone_as_it_stands_frees_its_units() {
        let mut state = playing("r5865909");
        register_run_record_fixtures();
        let shield = run_record::shield.id.as_str();
        let aura = put_at(&mut state, shield, back_slot(P2, 1)).id;
        let id = put_at(&mut state, PLAIN, unit_slot(P2, 1)).id;
        let after = state.clone();
        let onto = |lane: i32| -> GameEvent {
            json_as(json!({
                "type": "summoned", "player": "p2", "instanceId": "c-stacked", "defId": shield,
                "row": "backrow", "lane": lane,
            }))
        };
        let step_aside: GameEvent = json_as(json!({
            "type": "unitMoved", "instanceId": aura, "player": "p2", "row": "backrow", "fromLane": 1, "toLane": 2,
        }));
        assert_eq!(
            i21(&state, &[marker(SPELL), onto(1), buffed(&id)], &after),
            Vec::<String>::new(),
            "buried where it stands"
        );
        only(
            &i21(&state, &[marker(SPELL), onto(2), buffed(&id)], &after),
            &id,
            &["I21", "buffed"],
        );
        only(
            &i21(
                &state,
                &[marker(SPELL), step_aside.clone(), onto(1), buffed(&id)],
                &after,
            ),
            &id,
            &["I21", "buffed"],
        );
        assert_eq!(
            i21(&state, &[marker(SPELL), step_aside, onto(2), buffed(&id)], &after),
            Vec::<String>::new(),
            "buried where it moved to"
        );
    }

    /// R5865909 (fuzz seed 30483): an aura card stolen in the step gives its former side's Units nothing, so a
    /// Spell then reaches the Unit it alone made immune. Before the steal, or once both stand on one side
    /// again, the reach is a finding; so is a Spell's own steal of the Unit.
    #[test]
    fn r5865909_an_aura_card_on_the_other_side_gives_a_unit_nothing() {
        let mut state = playing("r5865909-side");
        register_run_record_fixtures();
        let shield = run_record::shield.id.as_str();
        let aura = put_at(&mut state, shield, back_slot(P2, 1)).id;
        let id = put_at(&mut state, PLAIN, unit_slot(P2, 1)).id;
        let to_p1 = |card: &str, row: &str| -> GameEvent {
            json_as(json!({
                "type": "controlChanged", "instanceId": card, "controller": "p1", "row": row, "lane": 1,
            }))
        };
        // Immune again by a grant at the step's end, so the Unit is judged.
        let mut after = state.clone();
        find_instance_mut(&mut after, &id)
            .expect("the Unit")
            .granted_keywords
            .push(Keyword::ImmuneToSpells);
        let steals_aura = || to_p1(&aura, "backrow");
        let steals_unit = || to_p1(&id, "units");
        for reaches in [buffed(&id), steals_unit()] {
            assert_eq!(
                i21(&state, &[marker(SPELL), steals_aura(), reaches], &after),
                Vec::<String>::new(),
                "the aura card had changed sides"
            );
        }
        for (events, named) in [
            (vec![buffed(&id), steals_aura()], "buffed"),
            (vec![steals_aura(), steals_unit(), buffed(&id)], "buffed"),
            (vec![steals_unit(), steals_aura()], "controlChanged"),
        ] {
            let list: Vec<GameEvent> = std::iter::once(marker(SPELL)).chain(events).collect();
            only(&i21(&state, &list, &after), &id, &["I21", named]);
        }
    }

    // R5432000 (#5432): I21 reads the engine's run record, judging runs no marker opens, and a destroy a
    // Spell's list marks is the Spell's though the state check pushes it. Each `fixtures::run_record` card
    // gets past the engine's own immunity check.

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
        // A Unit's Cry leaving the same mark is no Spell's, though the same check collects it.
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
        put_at(s.state_mut(), &run_record::on_play.id, back_slot(P1, 1));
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
        // R4599007's recorded blind spot: from a turn's end, a Spell's standing trigger opened no run.
        let (mut s, id) = reach_board(json!([run_record::hand.id]));
        let found = i21_of(&mut s, |s| {
            s.end_turn();
        });
        only(&found, &id, &["I21", "buffed", run_record::hand.id.as_str()]);
    }

    #[test]
    fn r5432000_the_r5117000_crush_and_the_r4599000_switch_fail_i21_with_their_fixes_reverted() {
        // R5117000: a Spell's crush of the stand-in's zone, past the engine's check.
        let (mut s, id) = reach_board(json!([run_record::crush.id]));
        assert_eq!(run_record::CRUSHED_LANE, 1, "the stand-in's zone");
        let found = i21_of(&mut s, |s| {
            s.play(run_record::crush.id.as_str(), json!({}));
        });
        only(&found, &id, &["I21", "destroyed", run_record::crush.id.as_str()]);
        // R4599000 (#4867): Call to Chaos (Stinky Edition)'s switch to Attack, past its check.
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

    fn board(seed: &str) -> GameState {
        let mut state = past_mulligans(&with_play_a(new_game(seed, None)));
        for player in [P1, P2] {
            state.players[player].mana.current = 8;
            state.players[player].mana.max = 8;
            state.players[player].hand = vec![];
        }
        state
    }

    fn granted(state: &mut GameState, player: PlayerId, lane: i32, keyword: Keyword) -> CardInstance {
        let card = put_at(state, "fx-1", unit_slot(player, lane));
        let live = find_instance_mut(state, &card.id).expect("the unit");
        live.granted_keywords.push(keyword);
        live.clone()
    }

    fn dormant(state: &mut GameState, lane: i32) -> CardInstance {
        let card = put_at(state, "fx-21", unit_slot(P2, lane));
        let live = find_instance_mut(state, &card.id).expect("the unit");
        live.slumber = Some(Slumber { turns: Some(2) });
        live.clone()
    }

    fn at(card: &CardInstance) -> Selection {
        Selection::Instance {
            instance_id: card.id.clone(),
        }
    }

    fn one(state: &mut GameState, def_id: &str) -> CardInstance {
        in_hand(state, def_id, P1, 1).remove(0)
    }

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

    fn run(state: &mut GameState, effects: Vec<Effect>) -> Vec<GameEvent> {
        let (mut events, mut rng) = events_and_rng(state);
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
        let field = put_at(&mut state, &PA.field.id, back_slot(P1, 1));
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
        let trap = put_at(&mut state, &PA.hidden_trap.id, back_slot(P1, 1));
        let field_trap = put_at(&mut state, &PA.hidden_field_trap.id, back_slot(P1, 2));
        // An Animated Field Spell in a unit zone aims as the Unit it is there (R383).
        let mut animated = put_at(&mut state, &PA.field.id, back_slot(P1, 3));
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
        let bare = put_at(&mut state, "fx-1", unit_slot(P2, 1));
        let bolt = one(&mut state, &PA.bolt.id);
        // Out of play, Evasive protects nothing from targeting; face-down, its keywords sleep (R4353002).
        let held = in_hand(&mut state, "fx-1", P2, 1).remove(0);
        find_instance_mut(&mut state, &held.id)
            .expect("the hand card")
            .granted_keywords
            .push(Keyword::Evasive);
        let set = put_at(&mut state, &PA.hidden_trap.id, back_slot(P2, 1));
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
        record(&state);
        assert!(take_target_draws().is_empty());

        let mut monitor = create_invariant_monitor(&state);
        monitor.before(&state, P1, &ActionBody::EndTurn);
        record(&state);
        let found = invariant("I22", monitor.after(&[], &state));
        only(&found, &evasive.id, &["I22 unlawful random target", "R4353002"]);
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
            let bare = put_at(&mut state, "fx-1", unit_slot(P2, 2));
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

    fn draws_of(state: &mut GameState, effects: Vec<Effect>) -> Vec<TargetDraw> {
        start_target_draws();
        run(state, effects);
        take_target_draws()
    }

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
            put_at(&mut state, "fx-1", unit_slot(P2, 2));
            let cast = cast_random(json_as(json!({ "query": { "defId": PA.bolt.id }, "count": 1 })));
            let draws = draws_of(&mut state, vec![cast]);
            all_lawful(&draws, TargetDrawBy::RandomCast, &PA.bolt.id, &evasive);

            let zapper = put_at(&mut state, &PA.zapper.id, unit_slot(P1, 1));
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

    /// A Mayor's draws (R1200) are recorded: a play's declared target, a cast's and a triggered Cry's, off
    /// one board (a bolt may kill the Mayor).
    #[test]
    fn i22_a_mayors_declared_draws_are_recorded_and_lawful() {
        for seed in 1..=6 {
            let mut start = mb::playing(&format!("i22-mayor-{seed}"));
            register_play_a();
            put_at(&mut start, &mb::mayor.id, unit_slot(P1, 1));
            let zapper = put_at(&mut start, &PA.zapper.id, unit_slot(P1, 2));
            let bolt = one(&mut start, &mb::bolt.id);
            let evasive = granted(&mut start, P2, 1, Keyword::Evasive);
            put_at(&mut start, &mb::ally.id, unit_slot(P2, 2));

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

    fn listing_board() -> (GameState, [CardInstance; 5]) {
        let mut state = board("i22-listed");
        register_catalog(activate_catalog(registered_catalog().clone()));
        let mut scripts = registered_scripts().clone();
        for (id, script) in ACTIVATE_SCRIPTS.clone() {
            scripts.insert(id, script);
        }
        register_scripts(scripts);
        let evasive = granted(&mut state, P2, 1, Keyword::Evasive);
        let bare = put_at(&mut state, "fx-1", unit_slot(P2, 2));
        let bolt = one(&mut state, &PA.bolt.id);
        let zapper = one(&mut state, &PA.zapper.id);
        let ping = put_at(&mut state, &pinger.id, back_slot(P1, 1));
        (state, [evasive, bare, bolt, zapper, ping])
    }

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
        let bare = put_at(&mut state, "fx-1", unit_slot(P2, 2));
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

    /// The slash at lane 3: Left is lanes 1 and 2, Right lanes 4 and 5 (R3554003).
    const SLASH: i32 = 3;

    #[test]
    fn i22_a_listed_activation_naming_the_far_half_of_the_slash_is_flagged() {
        let (mut state, [_evasive, bare, bolt, _zapper, ping]) = listing_board();
        let far = put_at(&mut state, "fx-1", unit_slot(P2, 5));
        let asleep = dormant(&mut state, 4);
        let legal = legal_actions(&state, P1);
        let near = retargeted(&legal, &ping, &bare, &bare);
        let across = retargeted(&legal, &ping, &bare, &far);
        let to_dormant = retargeted(&legal, &ping, &bare, &asleep);
        let played = retargeted(&legal, &bolt, &bare, &far);
        let clean = |state: &GameState, body: &ActionBody| {
            listed_target_findings(state, P1, std::slice::from_ref(body)).is_empty()
        };
        assert!(clean(&state, &across), "no slash, no bar");

        state.slashed_lane = Some(SLASH);
        let found = listed_target_findings(&state, P1, std::slice::from_ref(&across));
        only(
            &found,
            &far.id,
            &["I22 unlawful listed target", "activation", &ping.id, "R3554003"],
        );
        assert!(clean(&state, &near), "lane 2 is the pinger's half");
        // A play takes its half as it resolves (R3554004): the slash does not judge its listing.
        assert!(clean(&state, &played));
        // Dormant bars first, one finding per pick (R1839000).
        let found = listed_target_findings(&state, P1, &[to_dormant]);
        only(&found, &asleep.id, &["I22 unlawful listed target", "R1839000"]);
        assert!(!found[0].contains("R3554003"), "{}", found[0]);
    }

    #[test]
    fn i22_an_open_target_prompt_offering_the_far_half_of_the_slash_is_flagged() {
        let mut state = board("i22-offered-slash");
        put_at(&mut state, "fx-1", unit_slot(P2, 2));
        let chooser = one(&mut state, &PA.chooser.id);
        let mut state = act_ok(
            &state,
            json!({ "type": "play", "instanceId": chooser.id, "playerId": "p1" }),
        )
        .state;
        let far = put_at(&mut state, "fx-1", unit_slot(P2, 5));
        state.slashed_lane = Some(SLASH);
        // The resolving Spell's half, as `cast_half_chosen` stamps it on a slashed board (R3554004).
        let stamp = |state: &mut GameState, half: Option<Half>| {
            find_instance_mut(state, &chooser.id)
                .expect("the resolving chooser")
                .half = half;
        };
        stamp(&mut state, Some(Half::Left));
        assert!(invariant("I22", create_invariant_monitor(&state).hidden(&state)).is_empty());

        let pending = state.pending.as_mut().expect("the chooser's prompt");
        assert_eq!(pending.kind, PromptKind::Target);
        let mut forged = pending.options[0].clone();
        forged.key = far.id.clone();
        forged.selection = at(&far);
        pending.options.push(forged);
        let found = invariant("I22", create_invariant_monitor(&state).hidden(&state));
        only(
            &found,
            &far.id,
            &["I22 unlawful target offered", &chooser.id, "R3554003"],
        );
        // A halfless cast reaches both halves.
        stamp(&mut state, None);
        assert!(invariant("I22", create_invariant_monitor(&state).hidden(&state)).is_empty());
    }

    #[test]
    fn i22_a_draw_across_the_slash_is_flagged_and_a_halfless_source_is_not() {
        let mut state = board("i22-drawn-slash");
        let source = put_at(&mut state, "fx-1", unit_slot(P1, 1));
        let near = put_at(&mut state, "fx-1", unit_slot(P2, 2));
        let far = put_at(&mut state, "fx-1", unit_slot(P2, 5));
        let asleep = dormant(&mut state, 4);
        let bolt = one(&mut state, &PA.bolt.id);
        let bys = [(TargetDrawBy::Mayor, "R1200"), (TargetDrawBy::RandomCast, "R452")];
        for (by, _) in bys {
            assert!(
                drawn(&state, Some(&source), by, &[at(&far)]).is_empty(),
                "no slash"
            );
        }

        state.slashed_lane = Some(SLASH);
        for (by, drawn_by) in bys {
            let found = drawn(&state, Some(&source), by, &[at(&far)]);
            only(
                &found,
                &far.id,
                &["I22 unlawful random target", "R3554003", drawn_by],
            );
            let found = drawn(&state, Some(&source), by, &[at(&asleep)]);
            only(&found, &asleep.id, &["R1839000", drawn_by]);
            assert!(!found[0].contains("R3554003"), "{}", found[0]);
            for (from, pick) in [
                (Some(&bolt), at(&far)),
                (None, at(&far)),
                (Some(&source), Selection::Hero { player: P2 }),
                (Some(&source), at(&near)),
            ] {
                let found = drawn(&state, from, by, std::slice::from_ref(&pick));
                assert!(found.is_empty(), "{pick:?}: {found:?}");
            }
        }
    }

    #[test]
    fn i22_runs_on_i14_s_branches() {
        let (mut state, [evasive, bare, bolt, _zapper, ping]) = listing_board();
        let legal = legal_actions(&state, P1);
        let near = retargeted(&legal, &ping, &bare, &bare);
        let asleep = dormant(&mut state, 4);
        let far = put_at(&mut state, "fx-1", unit_slot(P2, 5));
        let to_evasive = retargeted(&legal, &bolt, &bare, &evasive);
        let to_dormant = retargeted(&legal, &ping, &bare, &asleep);
        let across = retargeted(&legal, &ping, &bare, &far);
        state.slashed_lane = Some(SLASH);
        for (forged, rule) in [
            (&to_evasive, "R4353002"),
            (&to_dormant, "R1839000"),
            (&across, "R3554003"),
        ] {
            let found: Vec<String> = listed_refused(&state, P1, std::slice::from_ref(forged), reduce)
                .into_iter()
                .filter(|finding| finding.contains("I22"))
                .collect();
            assert_eq!(found.len(), 1, "{forged:?}: {found:?}");
            assert!(found[0].starts_with("I14 branch:"), "{}", found[0]);
            assert!(found[0].contains("I22 unlawful listed target"), "{}", found[0]);
            assert!(found[0].contains(rule), "{}", found[0]);
        }
        assert_eq!(
            listed_refused(&state, P1, std::slice::from_ref(&near), reduce),
            Vec::<String>::new()
        );
    }

    #[test]
    fn i22_i14_s_branch_leaving_an_unlawful_target_prompt_is_flagged() {
        let mut state = board("i22-branch-offered");
        let evasive = granted(&mut state, P2, 1, Keyword::Evasive);
        put_at(&mut state, "fx-1", unit_slot(P2, 2));
        let chooser = one(&mut state, &PA.chooser.id);
        let play = legal_actions(&state, P1)
            .into_iter()
            .find(|body| matches!(body, ActionBody::Play { instance_id, .. } if *instance_id == chooser.id))
            .expect("the chooser's play is listed");
        let branch = |state: &GameState, action: &Action| -> ReduceResult {
            let mut result = reduce(state, action);
            let pending = result.state.pending.as_mut().expect("the chooser's prompt");
            assert_eq!(pending.kind, PromptKind::Target);
            let mut forged = pending.options[0].clone();
            forged.key = evasive.id.clone();
            forged.selection = Selection::Instance {
                instance_id: evasive.id.clone(),
            };
            pending.options.push(forged);
            result
        };
        let found: Vec<String> = listed_refused(&state, P1, std::slice::from_ref(&play), branch)
            .into_iter()
            .filter(|finding| finding.contains("I22"))
            .collect();
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].starts_with("I14 branch:"), "{}", found[0]);
        assert!(found[0].contains("I22 unlawful target offered"), "{}", found[0]);
        assert!(found[0].contains(&evasive.id), "{}", found[0]);
        assert_eq!(
            listed_refused(&state, P1, std::slice::from_ref(&play), reduce),
            Vec::<String>::new()
        );
    }

    #[test]
    fn i22_i14_s_branch_lawful_random_draws_pass() {
        // R452: a random cast on a branch records its draws; lawful picks stay clean.
        let mut state = board("i22-branch-cast");
        granted(&mut state, P2, 1, Keyword::Evasive);
        put_at(&mut state, "fx-1", unit_slot(P2, 2));
        let cast = |state: &GameState, _: &Action| -> ReduceResult {
            let mut after = state.clone();
            let events = run(
                &mut after,
                vec![cast_random(json_as(
                    json!({ "query": { "defId": PA.chooser.id }, "count": 1 }),
                ))],
            );
            ReduceResult {
                state: after,
                events,
                error: None,
            }
        };
        assert_eq!(
            listed_refused(&state, P1, &[ActionBody::EndTurn], cast),
            Vec::<String>::new()
        );

        // R1200: a Mayor's declared draws on a branch stay clean, and its listing is no targeting.
        let mut start = mb::playing("i22-branch-mayor");
        register_play_a();
        put_at(&mut start, &mb::mayor.id, unit_slot(P1, 1));
        granted(&mut start, P2, 1, Keyword::Evasive);
        let asleep = put_at(&mut start, &mb::ally.id, unit_slot(P2, 2));
        find_instance_mut(&mut start, &asleep.id)
            .expect("the sleeper")
            .slumber = Some(Slumber { turns: Some(2) });
        let bolt = one(&mut start, &mb::bolt.id);
        let play = legal_actions(&start, P1)
            .into_iter()
            .find(|body| matches!(body, ActionBody::Play { instance_id, .. } if *instance_id == bolt.id))
            .expect("the bolt play is listed");
        let found = listed_refused(&start, P1, std::slice::from_ref(&play), reduce);
        assert!(found.iter().all(|finding| !finding.contains("I22")), "{found:?}");
        assert_eq!(found, Vec::<String>::new(), "{found:?}");
    }
}

mod i23 {
    use super::*;
    use jackioh_engine::effects;
    use jackioh_engine::effects::lanes::BULWARK_KEY;
    use jackioh_engine::subsystems::unit_text::UNIT_TEXT_KEY;
    use jackioh_engine::testkit::seams::{
        GameStep, RunCard, RunSpan, RunStream, close_stream, open_stream, push_stream, start_run_record,
        take_run_record,
    };

    const KEYWORD: &str = "stand-in (1) 4/4 Immutable";
    const INDESTRUCTIBLE: &str = "stand-in (1) 4/4 Indestructible";
    const PLAIN: &str = "stand-in (1) 4/4";
    const TRAP: &str = "stand-in (0) Trap";
    const FIELD_SPELL: &str = "stand-in (0) Field Spell";

    fn i23(before: &GameState, events: &[GameEvent], after: &GameState) -> Vec<String> {
        i23_with(before, events, after, &[])
    }

    /// I23 of a step with `streams` as its run record (R5432000), pushed after the monitor's `before`.
    fn i23_with(
        before: &GameState,
        events: &[GameEvent],
        after: &GameState,
        streams: &[RunStream],
    ) -> Vec<String> {
        let mut monitor = create_invariant_monitor(before);
        monitor.before(before, before.active, &ActionBody::EndTurn);
        for stream in streams {
            push_stream(stream.clone());
        }
        invariant("I23", monitor.after(events, after))
    }

    /// I23 of a fabricated step whose run record is `spans` over `events` (R6620000).
    fn i23_in(before: &GameState, events: &[GameEvent], after: &GameState, spans: &[RunSpan]) -> Vec<String> {
        i23_with(
            before,
            events,
            after,
            &[RunStream::new(&after.seed, events).with_spans(spans)],
        )
    }

    /// A span over events `range` run by `id`, a card of `def_id` (R6620000).
    fn run_by(range: std::ops::Range<usize>, id: &str, def_id: &str) -> RunSpan {
        RunSpan::card(range, RunCard::named(id, def_id))
    }

    /// `effect` applied as p1's, cardless, and settled as a card's (§10.3).
    fn settled(state: &mut GameState, effect: Effect) -> Vec<GameEvent> {
        settled_by(state, None, effect)
    }

    /// `effect` applied as `source`'s (none: p1's, cardless), settled as a card's (§10.3).
    fn settled_by(state: &mut GameState, source: Option<&CardInstance>, effect: Effect) -> Vec<GameEvent> {
        let (mut events, mut rng) = events_and_rng(state);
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

    /// `settled_by` with the engine's own run record of it (R5432000, R6620000), for `i23_with`.
    fn settled_recorded(
        state: &mut GameState,
        source: Option<&CardInstance>,
        effect: Effect,
    ) -> (Vec<GameEvent>, Vec<RunStream>) {
        let (mut events, mut rng) = events_and_rng(state);
        let seed = state.seed.clone();
        start_run_record();
        let depth = open_stream(&seed, &raw const events);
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
        close_stream(depth, &events, true);
        let record = take_run_record().expect("the record opened above");
        state.rng_cursor = rng.cursor();
        (events, record.streams)
    }

    fn in_hand(state: &mut GameState, def_id: &str, player: PlayerId) -> String {
        let card = new_instance(state, def_id, player, Zone::Hand { player });
        let id = card.id.clone();
        state.players[player].hand.push(card);
        id
    }

    fn holders(seed: &str) -> (GameState, [String; 3]) {
        let mut state = playing(seed);
        let keyword = put_at(&mut state, KEYWORD, unit_slot(P2, 1)).id;
        let indestructible = put_at(&mut state, INDESTRUCTIBLE, unit_slot(P2, 2)).id;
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

    type Edit = fn(&mut CardInstance);

    type Verb = fn(&str) -> Effect;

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
            // On the field a Transform is a Replace with a new instance, which both players read.
            if at < 2 {
                changes.push(("transformed", transformed(id, &def, PLAIN, "i23-new", None)));
            }
            for (kind, event) in changes {
                only(
                    &i23(&state, std::slice::from_ref(&event), &state),
                    id,
                    &["I23 Immutable text changed", kind, "§6.1", "R4353000"],
                );
                let twice = [event.clone(), event];
                assert_eq!(i23(&state, &twice, &state).len(), 1, "{kind} on {id}");
            }
        }
        let mut plain_board = state.clone();
        let plain_id = put_at(&mut plain_board, PLAIN, unit_slot(P1, 1)).id;
        assert_eq!(
            i23(
                &plain_board,
                &[degraded(&plain_id, PLAIN), fused_onto(&plain_id, PLAIN)],
                &plain_board
            ),
            Vec::<String>::new()
        );
        let mut unprimed = create_invariant_monitor(&state);
        assert_eq!(
            invariant("I23", unprimed.after(&[degraded(&ids[0], KEYWORD)], &state)),
            Vec::<String>::new()
        );
    }

    #[test]
    fn i23_a_record_change_with_no_event_is_one_finding_naming_the_field() {
        let mut before = playing("i23-record");
        let keyword = put_at(&mut before, PLAIN, unit_slot(P2, 1)).id;
        let indestructible = put_at(&mut before, PLAIN, unit_slot(P2, 2)).id;
        let held = in_hand(&mut before, PLAIN, P2);
        let before = granted(&before, &keyword, Keyword::Immutable);
        let before = granted(&before, &indestructible, Keyword::Indestructible);
        let before = granted(&before, &held, Keyword::Indestructible);
        let edits: [(&str, Edit); 8] = [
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
            // Another card's granted keyword (R5113000, R5226000): Taunt is foreign to every stand-in here.
            ("grantedKeywords", |card| {
                card.granted_keywords.push(Keyword::Taunt)
            }),
            // Another card's granted ability (R5653000): KEYWORD's hook, foreign to each PLAIN card's own.
            ("grants", |card| {
                card.grants
                    .get_or_insert_with(Vec::new)
                    .push(jackioh_engine::state::Grant {
                        grant: format!("{KEYWORD}#cry"),
                        radiant: false,
                        params: Default::default(),
                        on: None,
                    });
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
    fn r7770011_i23_a_bulwark_giving_the_text_back_is_no_record_change() {
        let mut before = playing("r7770011-i23");
        let id = put_at(&mut before, PLAIN, unit_slot(P2, 1)).id;
        let before = granted(&before, &id, Keyword::Immutable);
        let before = edited(&before, &id, |card| {
            card.vanilla = true;
            card.memory.insert(BULWARK_KEY.to_string(), json!(true));
        });
        let faded = edited(&before, &id, |card| {
            card.vanilla = false;
            card.memory.shift_remove(BULWARK_KEY);
        });
        assert_eq!(i23(&before, &[], &faded), Vec::<String>::new());
        let unmarked = edited(&before, &id, |card| card.vanilla = false);
        only(
            &i23(&before, &[], &unmarked),
            &id,
            &["I23 Immutable record changed", "vanilla"],
        );
    }

    #[test]
    fn r7770012_i23_a_timed_grant_lapsing_in_the_step_unjudges_its_card_though_it_ends_immutable() {
        let mut state = playing("r7770012-i23");
        let id = put_at(&mut state, PLAIN, unit_slot(P1, 1)).id;
        let turns = state.players[P1].turns_started;
        let before = edited(&state, &id, |card| {
            card.timed_buffs = Some(vec![jackioh_engine::TimedBuff {
                player: P1,
                until_turns_started: turns + 1,
                attack: 0,
                keywords: vec![Keyword::Indestructible],
                through: None,
            }]);
        });
        let hit = [degraded(&id, PLAIN)];
        let mut lapsed = granted(&before, &id, Keyword::Immutable);
        lapsed.players[P1].turns_started = turns + 1;
        assert_eq!(i23(&before, &hit, &lapsed), Vec::<String>::new());
        let held = granted(&before, &id, Keyword::Immutable);
        only(&i23(&before, &hit, &held), &id, &["I23", "degraded"]);
    }

    #[test]
    fn r4609000_a_card_is_judged_only_while_it_is_immutable_before_and_after_the_step() {
        let mut state = playing("r4609000");
        let id = put_at(&mut state, PLAIN, unit_slot(P2, 1)).id;
        let ungranted = state.clone();
        let immutable = granted(&state, &id, Keyword::Immutable);
        let hit = [degraded(&id, PLAIN)];
        // Held through the step, the Nerf is a finding; a grant lapsing or arising in it judges nothing
        // (R4353000: Immutable while Indestructible).
        only(&i23(&immutable, &hit, &immutable), &id, &["I23", "degraded"]);
        assert_eq!(i23(&immutable, &hit, &ungranted), Vec::<String>::new());
        assert_eq!(i23(&ungranted, &hit, &immutable), Vec::<String>::new());
        // A Nerf taking the card's own Indestructible away, or a Vanilla its printed one, is still judged:
        // its text as the step began makes it Immutable.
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
        let sleeper = put_at(&mut dormant, KEYWORD, unit_slot(P2, 1)).id;
        let dormant = edited(&dormant, &sleeper, |card| {
            card.slumber = Some(Slumber { turns: Some(2) })
        });
        assert_eq!(
            i23(&dormant, &[degraded(&sleeper, KEYWORD)], &dormant),
            Vec::<String>::new()
        );
        let mut backrow = playing("r4609000-backrow");
        let trap = put_at(&mut backrow, TRAP, back_slot(P2, 1)).id;
        let field_spell = put_at(&mut backrow, FIELD_SPELL, back_slot(P2, 2)).id;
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
        // An Indestructible Field Spell is no Unit card, so not Immutable (R4353000); one with the keyword
        // is.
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
        // Radiant is the card's own text (R23): a `radiantSet` and its flag are no finding.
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
        // A real Transform of the hand card replaces it (R35); a real Nerf leaves it be.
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

    /// R4783002: `id`'s move to an exile (`exiled`) or a graveyard (`enteredGraveyard`).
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
        // With no such move the public replace is a finding, as is one after the card came back.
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

    /// R4604011 (fuzz seed 7360): a card Immutable only by a grant (Stinkyscape+ #165) loses it in a
    /// graveyard (R78), so a later Buff of it is lawful; one with the printed keyword is still judged.
    #[test]
    fn r4604011_a_buff_of_a_card_the_move_to_a_graveyard_left_without_its_granted_immutable_is_lawful() {
        use jackioh_engine::zones::{MoveToZoneOptions, OffFieldZone, move_to_zone};
        let mut state = playing("r4604011");
        let lent = put_at(&mut state, PLAIN, unit_slot(P2, 1)).id;
        let printed = put_at(&mut state, KEYWORD, unit_slot(P2, 2)).id;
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

    /// R7619010 (fuzz seed 17260): a Unit Indestructible only "while" it stands somewhere (VG #37 Ardan in The
    /// Gauntlet) and Nerfed after that lapsed, then exiled, is judged by its own keywords in the exile, where
    /// the "while" does not hold: lawful. One printing Indestructible, Nerfed and exiled alike, is still judged.
    #[test]
    fn r7619010_a_card_immutable_only_while_on_the_field_nerfed_then_exiled_is_judged_where_it_now_is() {
        use jackioh_engine::zones::{MoveToZoneOptions, OffFieldZone, move_to_zone};
        const WHILE: &str = "stand-in (2) 3/3";
        let mut state = playing("r7619010");
        let mut scripts = registered_scripts().clone();
        scripts.insert(
            WHILE.to_string(),
            both(Script {
                conditional_keywords: Some(read_hook(|args| {
                    if args.self_.zone.z() == ZoneName::Field {
                        vec![Keyword::Indestructible]
                    } else {
                        Vec::new()
                    }
                })),
                ..Script::default()
            }),
        );
        register_scripts(scripts);
        let lapsed = put_at(&mut state, WHILE, unit_slot(P2, 1)).id;
        let printed = put_at(&mut state, INDESTRUCTIBLE, unit_slot(P2, 2)).id;
        for (id, def_id, judged) in [(&lapsed, WHILE, false), (&printed, INDESTRUCTIBLE, true)] {
            let mut after = state.clone();
            let mut card = find_instance(&after, id).expect("the Unit").clone();
            move_to_zone(
                &mut after,
                &mut card,
                OffFieldZone::Exile,
                MoveToZoneOptions::default(),
            );
            let events: [GameEvent; 2] = [
                degraded(id, def_id),
                json_as(json!({ "type": "exiled", "instanceId": id, "defId": def_id, "owner": "p2" })),
            ];
            let found = i23(&state, &events, &after);
            if judged {
                only(&found, id, &["I23", "degraded"]);
            } else {
                assert_eq!(found, Vec::<String>::new(), "{def_id}");
            }
        }
    }

    /// R7619010 (handicapped fuzz seed 16724): a Unit Indestructible only "while" another card stands (VG #37
    /// Ardan in The Gauntlet), transformed away in the step that first transformed that card away, is judged
    /// on the end state, where the "while" does not hold: lawful. Judged still: the same card with its gate
    /// standing at the end, and one printing Indestructible.
    #[test]
    fn r7619010_a_card_immutable_only_while_its_gate_stands_transformed_away_after_it_is_lawful() {
        use jackioh_engine::zones::remove_from_any_zone;
        const WHILE: &str = "stand-in (2) 3/3";
        let mut state = playing("r7619010-gone");
        let mut scripts = registered_scripts().clone();
        scripts.insert(
            WHILE.to_string(),
            both(Script {
                conditional_keywords: Some(read_hook(|args| {
                    let gated = jackioh_engine::state::every_instance(args.state)
                        .any(|card| card.def_id == PLAIN && card.zone.z() == ZoneName::Field);
                    if gated {
                        vec![Keyword::Indestructible]
                    } else {
                        Vec::new()
                    }
                })),
                ..Script::default()
            }),
        );
        register_scripts(scripts);
        let gate = put_at(&mut state, PLAIN, unit_slot(P2, 3)).id;
        let lapsed = put_at(&mut state, WHILE, unit_slot(P2, 1)).id;
        let printed = put_at(&mut state, INDESTRUCTIBLE, unit_slot(P2, 2)).id;
        let gone = |ids: &[&String]| {
            let mut after = state.clone();
            for id in ids {
                let mut card = find_instance(&after, id).expect("the Unit").clone();
                remove_from_any_zone(&mut after, &mut card);
            }
            after
        };
        let away = transformed(&gate, PLAIN, WHILE, "r7619010-new-gate", None);
        let found = i23(
            &state,
            &[
                away.clone(),
                transformed(&lapsed, WHILE, PLAIN, "r7619010-new", None),
            ],
            &gone(&[&gate, &lapsed]),
        );
        assert_eq!(found, Vec::<String>::new(), "the gate went first");
        let standing = i23(
            &state,
            &[transformed(&lapsed, WHILE, PLAIN, "r7619010-new", None)],
            &gone(&[&lapsed]),
        );
        let printing = i23(
            &state,
            &[
                away,
                transformed(&printed, INDESTRUCTIBLE, PLAIN, "r7619010-new", None),
            ],
            &gone(&[&gate, &printed]),
        );
        only(&standing, &lapsed, &["I23", "transformed"]);
        only(&printing, &printed, &["I23", "transformed"]);
    }

    /// R8245000 (handicapped fuzz seed 16724): a Unit Indestructible only "while" a Gauntlet acts on its lane
    /// (VG #37 Ardan), replaced in a step after that Gauntlet went (S+ #103 Transcend's replace, in order), is
    /// judged by what stands in its place after the step: lawful once no Gauntlet acts, a finding while one does.
    #[test]
    fn r8245000_a_while_immutable_unit_replaced_after_its_gauntlet_went_is_lawful() {
        use jackioh_engine::restrictions::{gauntlet_acts, in_gauntlet};
        use jackioh_engine::zones::remove_from_any_zone;
        const WHILE: &str = "stand-in (2) 3/3";
        const GAUNTLET: &str = "stand-in (5) 1/1";
        let mut state = playing("r8245000");
        let mut scripts = registered_scripts().clone();
        scripts.insert(
            WHILE.to_string(),
            both(Script {
                conditional_keywords: Some(read_hook(|args| {
                    if gauntlet_acts(args.state) && in_gauntlet(args.state, args.self_) {
                        vec![Keyword::Indestructible]
                    } else {
                        Vec::new()
                    }
                })),
                ..Script::default()
            }),
        );
        scripts.insert(
            GAUNTLET.to_string(),
            both(Script {
                static_flags: Some(StaticFlags {
                    gauntlet: Some(true),
                    ..StaticFlags::default()
                }),
                ..Script::default()
            }),
        );
        register_scripts(scripts);
        let held = put_at(&mut state, WHILE, unit_slot(P2, 2)).id;
        let gauntlet = put_at(&mut state, GAUNTLET, unit_slot(P2, 1)).id;
        for (gauntlet_stays, judged) in [(false, false), (true, true)] {
            let mut after = state.clone();
            let mut old = find_instance(&after, &held).expect("the Unit").clone();
            remove_from_any_zone(&mut after, &mut old);
            if !gauntlet_stays {
                let mut card = find_instance(&after, &gauntlet).expect("the Gauntlet").clone();
                remove_from_any_zone(&mut after, &mut card);
            }
            let new = put_at(&mut after, PLAIN, unit_slot(P2, 2)).id;
            let found = i23(&state, &[transformed(&held, WHILE, PLAIN, &new, None)], &after);
            if judged {
                only(&found, &held, &["I23", "transformed"]);
            } else {
                assert_eq!(found, Vec::<String>::new());
            }
        }
    }

    /// R9131023 (fuzz seed 14395): VG #185 Armory, Immutable while a friendly Unit shares its lane, may be
    /// Degraded and replaced once that Unit left, though another stands there as the step ends; not before.
    #[test]
    fn r9131023_a_while_immutable_unit_whose_neighbor_left_in_the_step_may_change() {
        use jackioh_engine::damage_rules::shares_lane_with_ally;
        use jackioh_engine::zones::remove_from_any_zone;
        const WHILE: &str = "stand-in (2) 3/3";
        const FLEXIBLE: &str = "stand-in (1) 4/4 Flexible";
        let mut state = playing("r9131023");
        let mut scripts = registered_scripts().clone();
        scripts.insert(
            WHILE.to_string(),
            both(Script {
                conditional_keywords: Some(read_hook(|args| {
                    if shares_lane_with_ally(args.state, args.self_) {
                        vec![Keyword::Indestructible]
                    } else {
                        Vec::new()
                    }
                })),
                ..Script::default()
            }),
        );
        register_scripts(scripts);
        let held = put_at(&mut state, WHILE, unit_slot(P2, 2)).id;
        let neighbor = put_at(&mut state, FLEXIBLE, back_slot(P2, 2)).id;
        let far = put_at(&mut state, PLAIN, unit_slot(P2, 4)).id;
        let swapped = |old: &str| {
            let mut after = state.clone();
            let mut card = find_instance(&after, old).expect("the Unit").clone();
            let slot = if old == neighbor {
                back_slot(P2, 2)
            } else {
                unit_slot(P2, 4)
            };
            remove_from_any_zone(&mut after, &mut card);
            put_at(&mut after, FLEXIBLE, slot);
            after
        };
        for (left, judged) in [(&neighbor, false), (&far, true)] {
            let after = edited(&swapped(left), &held, nerfed);
            let events = [moved_off("enteredGraveyard", left), degraded(&held, WHILE)];
            let found = i23(&state, &events, &after);
            if judged {
                only(&found, &held, &["I23", "degraded"]);
            } else {
                assert_eq!(found, Vec::<String>::new());
            }
            let [gone, change] = events;
            only(&i23(&state, &[change, gone], &after), &held, &["I23", "degraded"]);
        }
    }

    /// R9131023 (fuzz seed 10239): two S++ #40 Mencion Strongholds. The first turns off Indestructible, IA #203
    /// raises the Unit, and the second turns Indestructible on: lawful only once the first has turned.
    #[test]
    fn r9131023_a_unit_whose_indestructible_aura_turned_in_the_step_may_change() {
        const STANCED: &str = "stand-in (2) 3/3";
        const STANCE: &str = "stance";
        let mut state = playing("r9131023-aura");
        let mut scripts = registered_scripts().clone();
        scripts.insert(
            STANCED.to_string(),
            both(Script {
                aura: Some(aura_hook(|args| {
                    if args.self_.memory.get(STANCE) != Some(&json!(true)) {
                        return Vec::new();
                    }
                    let source = args.self_.id.clone();
                    vec![AuraEntry {
                        applies: Box::new(move |unit: &CardInstance| unit.id != source),
                        mod_: StatMod {
                            keywords: Some(vec![Keyword::Indestructible]),
                            ..StatMod::default()
                        },
                    }]
                })),
                ..Script::default()
            }),
        );
        register_scripts(scripts);
        let held = put_at(&mut state, PLAIN, unit_slot(P2, 1)).id;
        let first = put_at(&mut state, STANCED, unit_slot(P2, 3)).id;
        let second = put_at(&mut state, STANCED, unit_slot(P2, 5)).id;
        let stance = |state: &GameState, id: &str, on: bool| {
            edited(state, id, |card| {
                card.memory.insert(STANCE.to_string(), json!(on));
            })
        };
        let before = stance(&state, &first, true);
        let ran = |id: &str| -> GameEvent {
            json_as(json!({
                "type": "hookResolving",
                "sourceId": id,
                "defId": STANCED,
                "controller": "p2",
                "hook": "startOfTurn",
            }))
        };
        let after = edited(
            &stance(&stance(&before, &first, false), &second, true),
            &held,
            raised,
        );
        let turned = [ran(&first), buffed(&held, 1, 1), ran(&second)];
        assert_eq!(i23(&before, &turned, &after), Vec::<String>::new());
        // Raised before the aura turned, or by a step in which it never did: a finding.
        let early = [buffed(&held, 1, 1), ran(&first), ran(&second)];
        only(&i23(&before, &early, &after), &held, &["I23", "buffs"]);
        let kept = edited(&stance(&before, &second, true), &held, raised);
        only(&i23(&before, &turned, &kept), &held, &["I23", "buffs"]);
        let own = |state: &GameState| granted(state, &held, Keyword::Indestructible);
        only(
            &i23(&own(&before), &turned, &own(&after)),
            &held,
            &["I23", "buffs"],
        );
    }

    /// R9131023, R215 (fuzz seed 16539): a card Immutable by its printed keyword that a Counter sends back to a
    /// hand is reset there, so its grants go; a hand card that lost them with no Counter is a finding.
    #[test]
    fn r9131023_a_countered_play_is_reset_in_the_hand_it_lands_in() {
        let mut state = playing("r9131023-countered");
        let held = in_hand(&mut state, INDESTRUCTIBLE, P2);
        let before = granted(&state, &held, Keyword::Rush);
        let after = edited(&before, &held, |card| card.granted_keywords.clear());
        let countered: GameEvent = json_as(json!({
            "type": "countered",
            "player": "p2",
            "instanceId": held,
            "defId": INDESTRUCTIBLE,
            "byInstanceId": null,
            "to": "hand",
        }));
        assert_eq!(
            i23(&before, std::slice::from_ref(&countered), &after),
            Vec::<String>::new()
        );
        only(&i23(&before, &[], &after), &held, &["I23", "grantedKeywords"]);
        // Its text is still held: the printed keyword outlives the reset.
        let events = [
            countered,
            transformed(&held, INDESTRUCTIBLE, PLAIN, "i23-replaced", None),
        ];
        only(&i23(&before, &events, &after), &held, &["I23", "transformed"]);
    }

    /// R9131026: a card bounced (fuzz seed 20568), or exiled or discarded and given back to its hand (16567),
    /// is reset (R78): its grants go, and a later Nerf reaches it unless it prints Immutable.
    #[test]
    fn r9131026_a_card_bounced_or_given_back_to_its_hand_is_reset() {
        let mut state = playing("r9131026-hand");
        let lent = put_at(&mut state, PLAIN, unit_slot(P2, 1)).id;
        let printed = put_at(&mut state, KEYWORD, unit_slot(P2, 2)).id;
        // The text of an Immutable card it copied, which the reset takes away (R78).
        let before = edited(&state, &lent, |card| {
            card.memory.insert(
                UNIT_TEXT_KEY.to_string(),
                json!({ "defId": KEYWORD, "radiant": false }),
            );
        });
        let bounced = |id: &str, def_id: &str| -> GameEvent {
            json_as(json!({ "type": "bounced", "instanceId": id, "defId": def_id, "owner": "p2" }))
        };
        for (id, def_id, judged) in [(&lent, PLAIN, false), (&printed, KEYWORD, true)] {
            let mut after = before.clone();
            let mut card = find_instance(&after, id).expect("the Unit").clone();
            jackioh_engine::zones::move_to_zone(
                &mut after,
                &mut card,
                jackioh_engine::zones::OffFieldZone::Hand,
                jackioh_engine::zones::MoveToZoneOptions::default(),
            );
            let after = edited(&after, id, nerfed);
            let events = [bounced(id, def_id), degraded(id, def_id)];
            let found = i23(&before, &events, &after);
            if judged {
                only(&found, id, &["I23", "degraded"]);
            } else {
                assert_eq!(found, Vec::<String>::new());
            }
            // Nerfed before it left, it was still Immutable.
            let [bounce, nerf] = events;
            only(&i23(&before, &[nerf, bounce], &after), id, &["I23", "degraded"]);
        }

        let held = in_hand(&mut state, INDESTRUCTIBLE, P2);
        let before = granted(&state, &held, Keyword::Rush);
        let after = edited(&before, &held, |card| card.granted_keywords.clear());
        let moved = |kind: &str, more: Value| -> GameEvent {
            let mut event = json!({ "type": kind, "instanceId": held, "defId": INDESTRUCTIBLE });
            for (key, value) in more.as_object().expect("an object") {
                event[key] = value.clone();
            }
            json_as(event)
        };
        let back = || moved("addedToHand", json!({ "player": "p2" }));
        for zone in ["exiled", "enteredGraveyard"] {
            let away = moved(zone, json!({ "owner": "p2" }));
            assert_eq!(
                i23(&before, &[away.clone(), back()], &after),
                Vec::<String>::new()
            );
            let events = [
                away,
                back(),
                transformed(&held, INDESTRUCTIBLE, PLAIN, "i23-replaced", None),
            ];
            only(&i23(&before, &events, &after), &held, &["I23", "transformed"]);
        }
        only(
            &i23(&before, &[back()], &after),
            &held,
            &["I23", "grantedKeywords"],
        );
    }

    /// R5166001 (handicapped fuzz seed 5834): a card Immutable only by a grant (Stinkyscape+ #165) that an
    /// attack kills and Reborn returns comes back ungranted (R78), so a later Transform of it (S+ #33's, into
    /// a past version) is lawful; so is one of a granted hand card discarded and returned. Still judged: a
    /// printed-keyword card returned alike, the grant's card with no return first, and a granted hand card
    /// summoned straight from hand, keeping its grant.
    #[test]
    fn r5166001_a_transform_of_a_card_summoned_anew_without_its_granted_immutable_is_lawful() {
        use jackioh_engine::zones::{MoveToZoneOptions, OffFieldZone, move_to_zone};
        let mut state = playing("r5166001");
        let lent = put_at(&mut state, PLAIN, unit_slot(P2, 1)).id;
        let printed = put_at(&mut state, KEYWORD, unit_slot(P2, 2)).id;
        let held = in_hand(&mut state, PLAIN, P2);
        let before = granted(
            &granted(&state, &lent, Keyword::Immutable),
            &held,
            Keyword::Immutable,
        );
        // The step's end: the card transformed into a new instance, the old one in the graveyard.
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
        let fresh = put_at(&mut after, INDESTRUCTIBLE, unit_slot(P1, 1)).id;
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
    fn r6158000_past_a_restore_of_its_side_a_card_is_judged_by_its_printed_keywords_and_i23_allows_a_buff_again()
     {
        // Seed 18807: Rollback undid a Buff's Immutable, and the Buff came again.
        let (mut state, ids) = holders("r6158000");
        let printed = &ids[0];
        let bought = put_at(&mut state, FIELD_SPELL, back_slot(P2, 3)).id;
        let immutable = json!({ "addKeywords": [{ "kind": "Immutable" }] });
        let state = edited(&state, &bought, |card| card.tuning = Some(json_as(immutable)));
        let buff = tuned(
            "upgraded",
            &bought,
            FIELD_SPELL,
            json!({ "kind": "keyword", "keyword": { "kind": "Immutable" }, "added": true }),
        );
        let rolled_back = |side: &str| -> GameEvent {
            json_as(json!({ "type": "rolledBack", "player": "p1", "turnsAgo": 3, "sides": [side] }))
        };
        let glitched: GameEvent = json_as(json!({ "type": "glitched", "player": "p1", "outcome": "boards" }));
        for restore in [rolled_back("p2"), glitched] {
            assert_eq!(
                i23(&state, &[restore.clone(), buff.clone()], &state),
                Vec::<String>::new(),
                "{restore:?}"
            );
            only(
                &i23(&state, &[buff.clone(), restore.clone()], &state),
                &bought,
                &["I23 Immutable text changed", "upgraded"],
            );
            // Printed Immutable survives any (R23).
            only(
                &i23(&state, &[restore, degraded(printed, KEYWORD)], &state),
                printed,
                &["I23 Immutable text changed", "degraded"],
            );
        }
        only(
            &i23(&state, &[rolled_back("p1"), buff], &state),
            &bought,
            &["I23 Immutable text changed", "upgraded"],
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
        // The card's own grant (R5226000, R6620000): its own run pushed it.
        let own = [run_by(0..1, id, INDESTRUCTIBLE)];
        assert_eq!(
            i23_in(&state, std::slice::from_ref(&grant), &kept, &own),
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
            &i23_in(&state, std::slice::from_ref(&grant), &buffed, &own),
            id,
            &["I23 Immutable record changed", "tuning"],
        );
        // A real keyword kept for good, by the card's own text (R23, R1870007).
        let gift =
            || effects::gain_keyword_for_good(json_as(json!({ "keyword": flashback(), "instanceId": id })));
        let me = find_instance(&state, id).cloned().expect("the holder");
        let mut real = state.clone();
        let (events, streams) = settled_recorded(&mut real, Some(&me), gift());
        assert!(
            find_instance(&real, id).is_some_and(|card| card.tuning.is_some()),
            "{events:?}"
        );
        assert_eq!(i23_with(&state, &events, &real, &streams), Vec::<String>::new());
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
    fn i23_a_card_granting_itself_an_ability_or_keyword_stays_silent() {
        let (state, ids) = holders("i23-own-grant");
        let id = &ids[0];
        let def = def_of_id(&state, id);
        let me = find_instance(&state, id).cloned().expect("the holder");
        // Its own granted ability lands (R5653000, R23) and I23 stays silent.
        let mut real = state.clone();
        let events = settled_by(
            &mut real,
            Some(&me),
            effects::grant_ability(json_as(
                json!({ "instanceId": id, "grant": format!("{def}#cry") }),
            )),
        );
        assert!(
            find_instance(&real, id)
                .expect("still there")
                .grants
                .as_ref()
                .is_some_and(|grants| grants.iter().any(|grant| grant.grant == format!("{def}#cry"))),
            "{events:?}"
        );
        assert_eq!(i23(&state, &events, &real), Vec::<String>::new());
        // Its own granted keyword lands with its grant event and I23 stays silent.
        let mut granted = state.clone();
        let (events, streams) = settled_recorded(
            &mut granted,
            Some(&me),
            effects::grant_keyword(effects::GrantKeywordArgs {
                target: effects::TargetSpec::Instance {
                    instance_id: id.clone(),
                },
                keyword: Keyword::Taunt,
            }),
        );
        assert!(
            find_instance(&granted, id)
                .expect("still there")
                .granted_keywords
                .contains(&Keyword::Taunt),
            "{events:?}"
        );
        assert!(
            events.iter().any(|event| matches!(
                event,
                GameEvent::KeywordGranted { instance_id, .. } if instance_id == id
            )),
            "{events:?}"
        );
        // Its own run pushed the grant (R6620000).
        assert_eq!(
            i23_with(&state, &events, &granted, &streams),
            Vec::<String>::new()
        );
    }

    #[test]
    fn i23_secret_grant_marks_but_grants_nothing_audible_on_immutable_cards() {
        let (state, ids) = holders("i23-secret-grant");
        let (target, decoy) = (&ids[0], &ids[1]);
        let mut real = state.clone();
        let events = settled(
            &mut real,
            effects::secret_grant::grant_keyword_secretly(effects::SecretGrantArgs {
                target: effects::TargetSpec::Instance {
                    instance_id: target.clone(),
                },
                decoys: vec![decoy.clone()],
                keyword: Keyword::Taunt,
            }),
        );
        assert!(events.is_empty(), "{events:?}");
        // An Immutable target keeps its granted keywords: the refusal holds sourceless too.
        assert_eq!(
            find_instance(&real, target).expect("the target").granted_keywords,
            find_instance(&state, target).expect("the card").granted_keywords,
        );
        for id in [target, decoy] {
            assert!(
                find_instance(&real, id)
                    .expect("the marked card")
                    .shown_to_opponent
                    .as_ref()
                    .is_some_and(|shown| shown.contains(&Keyword::Taunt)),
                "{id}"
            );
        }
        // I23 reads the real step-end state only: marks are not in its record, so it stays silent.
        assert_eq!(i23(&state, &events, &real), Vec::<String>::new());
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
        let clean: Vec<String> = listed_refused(&state, P1, &[ActionBody::EndTurn], reduce)
            .into_iter()
            .filter(|finding| finding.contains("I23"))
            .collect();
        assert_eq!(clean, Vec::<String>::new());
    }

    const OTHER: &str = "i23-other";

    fn buffed(id: &str, attack: i32, health: i32) -> GameEvent {
        json_as(json!({ "type": "buffed", "instanceId": id, "attack": attack, "health": health }))
    }

    fn keyword_granted(id: &str, keyword: Value) -> GameEvent {
        json_as(json!({ "type": "keywordGranted", "instanceId": id, "keyword": keyword }))
    }

    fn raised(card: &mut CardInstance) {
        card.buffs.attack += 1;
        card.buffs.health += 1;
    }

    /// #5226's shape: another card's keyword on an Immutable card, announced, is a finding; its own passes.
    #[test]
    fn r6620000_another_card_s_keyword_on_an_immutable_card_fails_i23_and_its_own_passes() {
        let (state, ids) = holders("r6620000-keyword");
        let (field, held) = (&ids[0], &ids[2]);
        // Last Hurrah's Flashback kept for good on a hand card, and a Taunt on a field Unit.
        let flashback = edited(&state, held, |card| {
            card.tuning = Some(json_as(json!({ "addKeywords": [{ "kind": "Flashback" }] })));
        });
        let taunt = granted(&state, field, Keyword::Taunt);
        let cases = [
            (held, flashback, json!({ "kind": "Flashback" }), "tuning"),
            (field, taunt, json!({ "kind": "Taunt" }), "grantedKeywords"),
        ];
        for (id, after, keyword, field_name) in cases {
            let def = def_of_id(&state, id);
            let events = [keyword_granted(id, keyword)];
            let found = i23_in(&state, &events, &after, &[run_by(0..1, OTHER, PLAIN)]);
            only(
                &found,
                id,
                &[
                    "I23 Immutable record changed",
                    field_name,
                    "R6620000",
                    "stand-in (1) 4/4 (i23-other) pushed event 0",
                ],
            );
            assert_eq!(
                i23_in(&state, &events, &after, &[run_by(0..1, id, &def)]),
                Vec::<String>::new(),
                "{id}"
            );
        }
    }

    /// #5113's shape: Arg Arg Defender's +1/+1 (and Taunt) on Megabase is a finding; its own Cry's passes.
    #[test]
    fn r6620000_another_card_s_buff_on_an_immutable_unit_fails_i23_and_its_own_passes() {
        let (state, ids) = holders("r6620000-buff");
        for id in &ids {
            let def = def_of_id(&state, id);
            let after = edited(&state, id, raised);
            let events = [buffed(id, 1, 1)];
            only(
                &i23_in(&state, &events, &after, &[run_by(0..1, OTHER, PLAIN)]),
                id,
                &["I23 Immutable record changed", "buffs", "R5113000", "R6620000"],
            );
            assert_eq!(
                i23_in(&state, &events, &after, &[run_by(0..1, id, &def)]),
                Vec::<String>::new(),
                "{id}"
            );
            let both_halves = granted(&after, id, Keyword::Taunt);
            let events = [buffed(id, 1, 1), keyword_granted(id, json!({ "kind": "Taunt" }))];
            let found = i23_in(&state, &events, &both_halves, &[run_by(0..2, OTHER, PLAIN)]);
            only(&found, id, &["grantedKeywords", "buffs"]);
            assert_eq!(
                i23_in(&state, &events, &both_halves, &[run_by(0..2, id, &def)]),
                Vec::<String>::new(),
                "{id}"
            );
        }
    }

    #[test]
    fn r6620000_another_card_s_this_turn_or_n_turn_buff_or_set_attack_fails_i23() {
        let (state, ids) = holders("r6620000-turn");
        let edits: [(&str, Edit); 3] = [
            ("turnBuff", |card| {
                card.turn_buff = Some(json_as(json!({ "turn": 1, "attack": 2 })));
            }),
            ("timedBuffs", |card| {
                card.timed_buffs = Some(vec![json_as(json!({
                    "player": "p1",
                    "untilTurnsStarted": 9,
                    "attack": 2,
                }))]);
            }),
            ("attackThisTurn", |card| {
                card.attack_this_turn = Some(json_as(json!({ "turn": 1, "attack": 0 })));
            }),
        ];
        for id in &ids[..2] {
            let def = def_of_id(&state, id);
            let events = [buffed(id, 2, 0)];
            for (field, edit) in edits {
                let after = edited(&state, id, edit);
                only(
                    &i23_in(&state, &events, &after, &[run_by(0..1, OTHER, PLAIN)]),
                    id,
                    &["I23 Immutable record changed", field, "R6620000"],
                );
                let own = i23_in(&state, &events, &after, &[run_by(0..1, id, &def)]);
                if field == "attackThisTurn" {
                    // No event reports a set Attack, so nothing backs it.
                    only(&own, id, &[field]);
                } else {
                    assert_eq!(own, Vec::<String>::new(), "{field} on {id}");
                }
            }
            only(
                &i23(&state, &[], &edited(&state, id, raised)),
                id,
                &["I23 Immutable record changed", "buffs"],
            );
            let after = edited(&state, id, |card| {
                raised(card);
                raised(card);
            });
            let events = [buffed(id, 1, 1), buffed(id, 1, 1)];
            let spans = [run_by(0..1, id, &def), run_by(1..2, OTHER, PLAIN)];
            only(
                &i23_in(&state, &events, &after, &spans),
                id,
                &["buffs", "pushed event 1"],
            );
        }
    }

    /// I21's reading: an event no span covers, a game step's and a cardless run's are no card's own.
    #[test]
    fn r6620000_an_event_no_span_covers_or_a_game_step_pushed_backs_nothing() {
        let (state, ids) = holders("r6620000-uncovered");
        let id = &ids[0];
        let def = def_of_id(&state, id);
        let after = edited(&state, id, raised);
        let events = [buffed(id, 1, 1)];
        let gone = RunCard {
            instance_id: None,
            ..RunCard::named(id, &def)
        };
        let delayed = RunCard {
            instance_id: None,
            def_id: String::new(),
            ..RunCard::named(id, &def)
        };
        let cases: [(&[RunSpan], &str); 4] = [
            (&[], "no run"),
            (
                &[RunSpan::game(0..1, GameStep::StateCheck)],
                "the game's StateCheck",
            ),
            (&[RunSpan::card(0..1, gone)], "(gone)"),
            (&[RunSpan::card(0..1, delayed)], "a delayed effect"),
        ];
        for (spans, by) in cases {
            only(
                &i23_in(&state, &events, &after, spans),
                id,
                &["I23 Immutable record changed", "buffs", by],
            );
        }
        // The innermost span decides: its own run inside a game step's backs, a game step inside its own
        // does not.
        let own_inside = [RunSpan::game(0..3, GameStep::Combat), run_by(1..2, id, &def)];
        let three = [buffed(&ids[1], 0, 0), buffed(id, 1, 1), buffed(&ids[1], 0, 0)];
        assert_eq!(i23_in(&state, &three, &after, &own_inside), Vec::<String>::new());
        let game_inside = [run_by(0..3, id, &def), RunSpan::game(1..2, GameStep::StateCheck)];
        only(
            &i23_in(&state, &three, &after, &game_inside),
            id,
            &["buffs", "the game's StateCheck"],
        );
    }

    #[test]
    fn r6620000_the_engines_buff_verbs_agree_with_i23_on_an_immutable_card() {
        let (mut state, ids) = holders("r6620000-verbs");
        let other = put_at(&mut state, PLAIN, unit_slot(P1, 1));
        let target = |id: &str| effects::TargetSpec::Instance {
            instance_id: id.to_string(),
        };
        let verbs: [(&str, Verb); 4] = [
            ("buff", |id| {
                effects::buff(effects::BuffArgs {
                    target: effects::TargetSpec::Instance {
                        instance_id: id.to_string(),
                    },
                    attack: Some(1),
                    health: Some(1),
                })
            }),
            ("buff_this_turn", |id| {
                effects::buff_this_turn(effects::BuffThisTurnArgs {
                    target: effects::TargetSpec::Instance {
                        instance_id: id.to_string(),
                    },
                    attack: Some(2),
                    keywords: Some(vec![Keyword::Rush]),
                })
            }),
            ("grant_for_turns", |id| {
                effects::grant_for_turns(effects::GrantForTurnsArgs {
                    target: effects::TargetSpec::Instance {
                        instance_id: id.to_string(),
                    },
                    keywords: vec![Keyword::Taunt],
                    attack: Some(1),
                    turns: 1,
                })
            }),
            ("gain_keyword_for_good", |id| {
                effects::gain_keyword_for_good(json_as(
                    json!({ "keyword": { "kind": "Flashback" }, "instanceId": id }),
                ))
            }),
        ];
        let record = |card: &CardInstance| {
            (
                card.buffs,
                card.turn_buff.clone(),
                card.timed_buffs.clone(),
                card.tuning.clone(),
            )
        };
        for (name, verb) in verbs {
            // Layer 4's verbs on the field Units, the kept keyword on the hand card too.
            let reach: &[String] = if name == "gain_keyword_for_good" {
                &ids
            } else {
                &ids[..2]
            };
            for id in reach {
                let me = find_instance(&state, id).cloned().expect("the holder");
                let was = record(&me);
                let mut own = state.clone();
                let (events, streams) = settled_recorded(&mut own, Some(&me), verb(id));
                assert_ne!(
                    record(find_instance(&own, id).expect("still there")),
                    was,
                    "{name} on {id}: {events:?}"
                );
                assert_eq!(
                    i23_with(&state, &events, &own, &streams),
                    Vec::<String>::new(),
                    "{name} on {id}"
                );
                // Another card's is kept off it, reports nothing naming it, and I23 stays silent.
                let mut refused = state.clone();
                let (events, streams) = settled_recorded(&mut refused, Some(&other), verb(id));
                assert_eq!(
                    record(find_instance(&refused, id).expect("still there")),
                    was,
                    "{name} on {id}"
                );
                assert!(
                    !events.iter().any(|event| matches!(
                        event,
                        GameEvent::Buffed { instance_id, .. }
                            | GameEvent::KeywordGranted { instance_id, .. } if instance_id == id
                    )),
                    "{name} on {id}: {events:?}"
                );
                assert_eq!(
                    i23_with(&state, &events, &refused, &streams),
                    Vec::<String>::new(),
                    "{name} on {id}"
                );
            }
        }
        // Another card's set Attack this turn is kept off it too (R4591000).
        for id in &ids[..2] {
            let mut refused = state.clone();
            let (events, streams) = settled_recorded(
                &mut refused,
                Some(&other),
                effects::set_attack_this_turn(effects::SetAttackThisTurnArgs {
                    target: target(id),
                    attack: 0,
                }),
            );
            assert_eq!(
                find_instance(&refused, id).expect("still there").attack_this_turn,
                None
            );
            assert_eq!(
                i23_with(&state, &events, &refused, &streams),
                Vec::<String>::new()
            );
        }
    }

    #[test]
    fn r6620000_i14_s_branches_judge_an_immutable_card_s_stats() {
        let (state, ids) = holders("r6620000-i14");
        let id = ids[1].clone();
        let branch = |state: &GameState, action: &Action| -> ReduceResult {
            let mut result = reduce(state, action);
            result.events.push(buffed(&id, 1, 1));
            if let Some(card) = find_instance_mut(&mut result.state, &id) {
                raised(card);
            }
            result
        };
        let found: Vec<String> = listed_refused(&state, P1, &[ActionBody::EndTurn], branch)
            .into_iter()
            .filter(|finding| finding.contains("I23"))
            .collect();
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].starts_with("I14 branch:"), "{}", found[0]);
        for want in [
            "I23 Immutable record changed",
            "buffs",
            "R6620000",
            "no run",
            id.as_str(),
        ] {
            assert!(found[0].contains(want), "{}", found[0]);
        }
    }

    /// An N-turn grant (R5237001) of `keywords` and `attack` cast by p1, until p1 has started `until` turns.
    fn timed(until: i32, attack: i32, keywords: Value) -> TimedBuff {
        json_as(json!({ "player": "p1", "untilTurnsStarted": until, "attack": attack, "keywords": keywords }))
    }

    /// Handicapped fuzz seed 13399: a turn's Indestructible (FvH #7 Whimsy!) lapsed inside the step before
    /// FvH #8 Joy! and a second Whimsy! landed: no finding. A grant still live keeps it judged.
    #[test]
    fn r6620001_an_immutable_grant_lapsing_inside_the_step_leaves_the_card_unjudged() {
        let mut state = playing("r6620001-lapse");
        let id = put_at(&mut state, PLAIN, unit_slot(P2, 1)).id;
        let until = state.players[P1].turns_started + 1;
        let whimsy = json!([{ "kind": "Immune to Spells" }, { "kind": "Indestructible" }]);
        let joy = json!([{ "kind": "Cleave" }, { "kind": "Lifesteal" }, { "kind": "Pierce" }]);
        let state = edited(&state, &id, |card| {
            card.timed_buffs = Some(vec![timed(until, 0, whimsy.clone())]);
        });
        let regranted = |state: &GameState| {
            edited(state, &id, |card| {
                card.timed_buffs = Some(vec![
                    timed(until, 0, whimsy.clone()),
                    timed(until + 1, 0, joy.clone()),
                    timed(until + 1, 0, whimsy.clone()),
                ]);
            })
        };
        let events = [
            keyword_granted(&id, json!({ "kind": "Cleave" })),
            keyword_granted(&id, json!({ "kind": "Lifesteal" })),
            keyword_granted(&id, json!({ "kind": "Pierce" })),
            keyword_granted(&id, json!({ "kind": "Immune to Spells" })),
            keyword_granted(&id, json!({ "kind": "Indestructible" })),
        ];
        let spans = [
            run_by(0..3, "c-joy", "felinorsvshumans-008"),
            run_by(3..5, "c-whimsy", "felinorsvshumans-007"),
        ];
        // The step ran through p1's turn's start: the first Whimsy! lapsed before Joy! resolved.
        let mut lapsed = regranted(&state);
        lapsed.players[P1].turns_started = until;
        assert_eq!(i23_in(&state, &events, &lapsed, &spans), Vec::<String>::new());
        // Its first grant still live, it stayed Immutable all the step: Joy!'s keywords are a finding.
        only(
            &i23_in(&state, &events, &regranted(&state), &spans),
            &id,
            &[
                "I23 Immutable record changed",
                "timedBuffs",
                "felinorsvshumans-008 (c-joy)",
            ],
        );
        // Another card striking the live grant off leaves it judged by the grant it began with.
        only(
            &i23(&state, &[], &edited(&state, &id, |card| card.timed_buffs = None)),
            &id,
            &["I23 Immutable record changed", "timedBuffs"],
        );
    }
}

/// A planted play of `card` naming `zone`, by a player on their own side (I25, I27).
fn planted_play(card: &str, row: Row, lane: i32) -> PlayAction {
    PlayAction {
        instance_id: card.to_string(),
        zone: Some(ZoneChoice {
            row,
            lane,
            player: None,
        }),
        x: None,
        embiggen: None,
        equip: None,
        tributes: None,
        targets: None,
        modes: None,
        plague: None,
        face_down: None,
    }
}

/// A `playing` state on the GIGA fixtures, `defs` put in p1's hand: their ids, in order.
fn sized_hand(seed: &str, defs: &[&str]) -> (GameState, Vec<String>) {
    let mut state = playing(seed);
    register_giga_fixtures();
    state.players[P1].mana.current = 5;
    let ids = defs
        .iter()
        .map(|def| in_hand(&mut state, def, P1, 1).remove(0).id)
        .collect();
    (state, ids)
}

/// I25 (R3554000): a listed play into an open hole's lane is a finding.
mod i25_hole_plays {
    use super::*;
    use jackioh_engine::geometry::BlackHole;

    fn play_into(card: &str, lane: i32) -> ActionBody {
        ActionBody::Play {
            instance_id: card.to_string(),
            zone: Some(ZoneChoice {
                row: Row::Units,
                lane,
                player: None,
            }),
            x: None,
            embiggen: None,
            equip: None,
            tributes: None,
            targets: None,
            modes: None,
            plague: None,
            face_down: None,
        }
    }

    #[test]
    fn i25_a_listed_play_into_an_open_hole_is_flagged_and_none_without_one() {
        let mut state = playing("i25-planted");
        let card = state.players[P1].hand[0].clone();
        let listing = [
            play_into(&card.id, 3),
            play_into(&card.id, 2),
            ActionBody::EndTurn,
        ];
        assert_eq!(hole_play_findings(&state, P1, &listing), Vec::<String>::new());
        assert!(invariant("I25", create_invariant_monitor(&state).hidden(&state)).is_empty());

        state.black_hole = Some(BlackHole::new(3, None));
        let found = hole_play_findings(&state, P1, &listing);
        only(&found, &card.id, &["I25", "lane 3", "R3554000", &card.def_id]);
        assert!(!found[0].contains("lane 2"), "{}", found[0]);
        assert!(invariant("I25", create_invariant_monitor(&state).hidden(&state)).is_empty());
    }

    #[test]
    fn i25_a_wide_play_beside_the_hole_that_fills_its_lane_is_flagged() {
        let (mut state, ids) = sized_hand("i25-wide", &[WIDE_UNIT]);
        let listing = [
            ActionBody::from(planted_play(&ids[0], Row::Units, 1)),
            ActionBody::from(planted_play(&ids[0], Row::Units, 2)),
        ];
        assert_eq!(hole_play_findings(&state, P1, &listing), Vec::<String>::new());
        // Lane 1 spans lanes 1 to 3, clear of lane 4; lane 2 spans 2 to 4.
        state.black_hole = Some(BlackHole::new(4, None));
        only(
            &hole_play_findings(&state, P1, &listing),
            &ids[0],
            &["I25", "units lane 2", "filling lane 4", "R3554000", WIDE_UNIT],
        );
    }

    #[test]
    fn i25_a_giga_play_beside_the_hole_that_fills_its_lane_is_flagged() {
        let (mut state, ids) = sized_hand("i25-giga", &[GIGA_UNIT, GIGA_FIELD]);
        state.black_hole = Some(BlackHole::new(3, None));
        for (id, row, place) in [
            (&ids[0], Row::Units, "units lane 2"),
            (&ids[1], Row::Backrow, "backrow lane 2"),
        ] {
            let at = |lane| [ActionBody::from(planted_play(id, row, lane))];
            only(
                &hole_play_findings(&state, P1, &at(2)),
                id,
                &["I25", place, "filling lane 3", "R3554000"],
            );
            // A span runs right, so an anchor past the lane is as clear as one short of it.
            for clear in [1, 4] {
                assert_eq!(
                    hole_play_findings(&state, P1, &at(clear)),
                    Vec::<String>::new(),
                    "lane {clear}"
                );
            }
        }
    }

    #[test]
    fn i25_a_play_is_sized_at_the_price_it_names() {
        let (mut state, ids) = sized_hand("i25-price", &[GROWER]);
        state.black_hole = Some(BlackHole::new(3, None));
        let priced = |embiggen| {
            [ActionBody::from(PlayAction {
                embiggen: Some(embiggen),
                ..planted_play(&ids[0], Row::Units, 2)
            })]
        };
        only(
            &hole_play_findings(&state, P1, &priced(true)),
            &ids[0],
            &["I25", "units lane 2", "filling lane 3"],
        );
        assert_eq!(
            hole_play_findings(&state, P1, &priced(false)),
            Vec::<String>::new()
        );
    }

    #[test]
    fn i25_a_cloaked_giga_set_beside_the_hole_is_judged_at_its_size() {
        let (mut state, ids) = sized_hand("i25-cloaked", &[GIGA_UNIT]);
        state.black_hole = Some(BlackHole::new(3, None));
        let set = [ActionBody::from(PlayAction {
            face_down: Some(RevealAt::Cloaked),
            ..planted_play(&ids[0], Row::Backrow, 2)
        })];
        only(
            &hole_play_findings(&state, P1, &set),
            &ids[0],
            &["I25", "backrow lane 2", "filling lane 3"],
        );
    }

    #[test]
    fn i25_an_equip_a_replaced_or_a_wide_backrow_play_fills_only_its_own_zone() {
        let (mut state, ids) = sized_hand("i25-own-zone", &[GIGA_UNIT, WIDE_UNIT]);
        state.black_hole = Some(BlackHole::new(3, None));
        let plays = |lane| {
            [
                PlayAction {
                    equip: Some(true),
                    ..planted_play(&ids[0], Row::Units, lane)
                },
                PlayAction {
                    face_down: Some(RevealAt::Replaced),
                    ..planted_play(&ids[0], Row::Backrow, lane)
                },
                planted_play(&ids[1], Row::Backrow, lane),
            ]
        };
        for (beside, into) in plays(2).into_iter().zip(plays(3)) {
            let id = into.instance_id.clone();
            assert_eq!(
                hole_play_findings(&state, P1, &[beside.into()]),
                Vec::<String>::new()
            );
            only(
                &hole_play_findings(&state, P1, &[into.into()]),
                &id,
                &["I25", "lane 3"],
            );
        }
    }

    #[test]
    fn i25_i27_a_real_listing_beside_a_sealed_lane_is_clean() {
        let (open, ids) = sized_hand("i25-i27-real", &[WIDE_UNIT, GIGA_UNIT, SIDE_UNIT, GROWER]);
        for lane in [2, 3, 4] {
            let mut hole = open.clone();
            hole.black_hole = Some(BlackHole::new(lane, None));
            let mut void = open.clone();
            void.slashed_lane = Some(lane);
            for state in [hole, void] {
                let legal = legal_actions(&state, P1);
                assert!(
                    legal.iter().any(
                        |body| matches!(body, ActionBody::Play { instance_id, .. } if *instance_id == ids[1])
                    ),
                    "the GIGA still has an anchor with lane {lane} sealed"
                );
                assert_eq!(hole_play_findings(&state, P1, &legal), Vec::<String>::new());
                assert_eq!(void_play_findings(&state, P1, &legal), Vec::<String>::new());
            }
        }
    }
}

/// I26 (R3554000, R4524000, R7905000): a settled board holds no live card in an open hole's lane; a Dormant
/// pile stays unless the hole swallows them.
mod i26_hole_standing {
    use super::*;
    use jackioh_engine::geometry::BlackHole;

    const SPELL: &str = "stand-in (0) Spell";

    fn i26(state: &GameState) -> Vec<String> {
        invariant("I26", branch_state_findings(&[], state))
    }

    fn hole_state(seed: &str) -> GameState {
        let mut state = playing(seed);
        state.black_hole = Some(BlackHole::new(3, None));
        state
    }

    #[test]
    fn i26_a_dormant_pile_in_the_open_lane_passes_and_a_closed_hole_judges_nothing() {
        let mut state = hole_state("i26-dormant");
        let id = put_at(&mut state, "fx-1", unit_slot(P1, 3)).id;
        find_instance_mut(&mut state, &id).expect("the unit").slumber = Some(Slumber { turns: None });
        assert_eq!(i26(&state), Vec::<String>::new());
        // The same card live is a finding with the hole open and none once it is closed.
        find_instance_mut(&mut state, &id).expect("the unit").slumber = None;
        only(&i26(&state), &id, &["I26", "lane 3"]);
        state.black_hole = None;
        assert_eq!(i26(&state), Vec::<String>::new());
    }

    #[test]
    fn i26_a_grown_unit_in_the_open_lane_is_flagged_with_its_card_and_lane() {
        let mut state = hole_state("i26-grown");
        let id = put_at(&mut state, "fx-1", unit_slot(P2, 3)).id;
        let found = i26(&state);
        only(&found, &id, &["I26", "lane 3", "R3554000", "units"]);
        assert!(
            invariant("I26", create_invariant_monitor(&state).after(&[], &state)).len() == 1,
            "the monitor judges it after an action"
        );
    }

    #[test]
    fn i26_a_filled_backrow_in_the_open_lane_is_flagged() {
        let mut state = hole_state("i26-backrow");
        let id = put_at(&mut state, SPELL, back_slot(P1, 3)).id;
        only(&i26(&state), &id, &["I26", "backrow", "lane 3"]);
        let mut elsewhere = hole_state("i26-elsewhere");
        put_at(&mut elsewhere, SPELL, back_slot(P1, 2));
        put_at(&mut elsewhere, "fx-1", unit_slot(P2, 4));
        assert_eq!(i26(&elsewhere), Vec::<String>::new());
    }

    #[test]
    fn i26_a_giga_spanning_the_open_lane_is_flagged_once() {
        let mut state = hole_state("i26-giga");
        let id = put_at(&mut state, "fx-1", unit_slot(P1, 2)).id;
        find_instance_mut(&mut state, &id).expect("the unit").giga = Some(true);
        only(&i26(&state), &id, &["I26", "lane 3"]);
    }

    #[test]
    fn r7905000_i26_flags_a_dormant_pile_standing_under_a_swallowing_hole() {
        let mut state = hole_state("r7905000-i26");
        let id = put_at(&mut state, "fx-1", unit_slot(P1, 3)).id;
        find_instance_mut(&mut state, &id).expect("the unit").slumber = Some(Slumber { turns: None });
        assert_eq!(
            i26(&state),
            Vec::<String>::new(),
            "a hole without the flag passes it by"
        );
        state.black_hole = Some(BlackHole {
            swallows_dormant: Some(true),
            ..BlackHole::new(3, None)
        });
        only(&i26(&state), &id, &["I26", "lane 3", "R7905000"]);
    }

    #[test]
    fn i26_a_live_card_stacked_on_a_dormant_one_stays_with_its_pile() {
        let mut state = hole_state("i26-stack");
        let at = unit_slot(P2, 3);
        let under = put_at(&mut state, "fx-1", at).id;
        find_instance_mut(&mut state, &under).expect("the unit").slumber = Some(Slumber { turns: None });
        stack_on(&mut state, "fx-1", at);
        assert_eq!(i26(&state), Vec::<String>::new());
    }
}

/// I27 (R3554002): a listed play into the slashed void lane is a finding.
mod i27_void_plays {
    use super::*;

    fn play_into(card: &str, lane: i32) -> ActionBody {
        ActionBody::Play {
            instance_id: card.to_string(),
            zone: Some(ZoneChoice {
                row: Row::Units,
                lane,
                player: None,
            }),
            x: None,
            embiggen: None,
            equip: None,
            tributes: None,
            targets: None,
            modes: None,
            plague: None,
            face_down: None,
        }
    }

    #[test]
    fn i27_a_listed_play_into_the_void_lane_is_flagged_and_none_without_a_slash() {
        let mut state = playing("i27-planted");
        let card = state.players[P1].hand[0].clone();
        let listing = [
            play_into(&card.id, 3),
            play_into(&card.id, 2),
            ActionBody::EndTurn,
        ];
        assert_eq!(void_play_findings(&state, P1, &listing), Vec::<String>::new());
        assert!(invariant("I27", create_invariant_monitor(&state).hidden(&state)).is_empty());

        state.slashed_lane = Some(3);
        let found = void_play_findings(&state, P1, &listing);
        only(&found, &card.id, &["I27", "lane 3", "R3554002", &card.def_id]);
        assert!(!found[0].contains("lane 2"), "{}", found[0]);
        assert!(invariant("I27", create_invariant_monitor(&state).hidden(&state)).is_empty());

        // A slash elsewhere leaves lane 3 and lane 2 offers alone; a listing with no play judges nothing.
        state.slashed_lane = Some(4);
        assert_eq!(void_play_findings(&state, P1, &listing), Vec::<String>::new());
        state.slashed_lane = Some(3);
        assert_eq!(
            void_play_findings(&state, P1, &[ActionBody::EndTurn]),
            Vec::<String>::new()
        );
    }

    #[test]
    fn i27_a_wide_play_beside_the_void_that_fills_its_lane_is_flagged() {
        let (mut state, ids) = sized_hand("i27-wide", &[WIDE_UNIT]);
        let listing = [
            ActionBody::from(planted_play(&ids[0], Row::Units, 1)),
            ActionBody::from(planted_play(&ids[0], Row::Units, 2)),
        ];
        assert_eq!(void_play_findings(&state, P1, &listing), Vec::<String>::new());
        // Lane 1 spans lanes 1 to 3, clear of lane 4; lane 2 spans 2 to 4.
        state.slashed_lane = Some(4);
        only(
            &void_play_findings(&state, P1, &listing),
            &ids[0],
            &["I27", "units lane 2", "filling lane 4", "R3554002", WIDE_UNIT],
        );
    }

    #[test]
    fn i27_a_giga_play_beside_the_void_that_fills_its_lane_is_flagged() {
        let (mut state, ids) = sized_hand("i27-giga", &[GIGA_UNIT, GIGA_FIELD]);
        state.slashed_lane = Some(3);
        for (id, row, place) in [
            (&ids[0], Row::Units, "units lane 2"),
            (&ids[1], Row::Backrow, "backrow lane 2"),
        ] {
            let at = |lane| [ActionBody::from(planted_play(id, row, lane))];
            only(
                &void_play_findings(&state, P1, &at(2)),
                id,
                &["I27", place, "filling lane 3", "R3554002"],
            );
            // A span runs right, so an anchor past the lane is as clear as one short of it.
            for clear in [1, 4] {
                assert_eq!(
                    void_play_findings(&state, P1, &at(clear)),
                    Vec::<String>::new(),
                    "lane {clear}"
                );
            }
        }
    }
}

/// I28 (R3554002): a settled board holds no card in the slashed void lane, a Dormant one included.
mod i28_void_standing {
    use super::*;

    const SPELL: &str = "stand-in (0) Spell";

    fn i28(state: &GameState) -> Vec<String> {
        invariant("I28", branch_state_findings(&[], state))
    }

    /// `put_at` refuses a void slot, so a stranded card is placed first and the slash set after it.
    fn slash(state: &mut GameState) {
        state.slashed_lane = Some(3);
    }

    #[test]
    fn i28_a_live_unit_stranded_in_the_void_lane_is_flagged() {
        let mut state = playing("i28-unit");
        let id = put_at(&mut state, "fx-1", unit_slot(P1, 3)).id;
        slash(&mut state);
        let found = i28(&state);
        only(&found, &id, &["I28", "lane 3", "R3554002", "units"]);
        assert!(
            invariant("I28", create_invariant_monitor(&state).after(&[], &state)).len() == 1,
            "the monitor judges it after an action"
        );
    }

    #[test]
    fn i28_a_backrow_card_in_the_void_lane_is_flagged() {
        let mut state = playing("i28-backrow");
        let id = put_at(&mut state, SPELL, back_slot(P2, 3)).id;
        slash(&mut state);
        only(&i28(&state), &id, &["I28", "backrow", "lane 3"]);
    }

    #[test]
    fn i28_a_dormant_card_in_the_void_lane_is_flagged_unlike_the_hole() {
        let mut state = playing("i28-dormant");
        let id = put_at(&mut state, "fx-1", unit_slot(P1, 3)).id;
        slash(&mut state);
        find_instance_mut(&mut state, &id).expect("the unit").slumber = Some(Slumber { turns: None });
        only(&i28(&state), &id, &["I28", "lane 3", "Dormant"]);
    }

    #[test]
    fn i28_a_giga_anchored_left_of_the_void_covering_it_is_flagged_once() {
        let mut state = playing("i28-giga");
        let id = put_at(&mut state, "fx-1", unit_slot(P1, 2)).id;
        find_instance_mut(&mut state, &id).expect("the unit").giga = Some(true);
        slash(&mut state);
        only(&i28(&state), &id, &["I28", "lane 3"]);
    }

    #[test]
    fn i28_silent_with_no_slash_and_for_cards_off_the_void_lane() {
        let mut state = playing("i28-silent");
        put_at(&mut state, "fx-1", unit_slot(P1, 3));
        assert_eq!(i28(&state), Vec::<String>::new());
        // A slash at lane 3 with the cards in the lanes beside it, and the void lane empty.
        let mut beside = playing("i28-beside");
        put_at(&mut beside, "fx-1", unit_slot(P1, 2));
        put_at(&mut beside, "fx-1", unit_slot(P2, 4));
        put_at(&mut beside, SPELL, back_slot(P1, 4));
        slash(&mut beside);
        assert_eq!(i28(&beside), Vec::<String>::new());
    }
}

/// I29 (R4665000): a card lying on a unit zone, no Unit, takes no part in an attack, a combat hit or a switch.
mod i29_lying_cards {
    use super::*;

    const FIELD_SPELL: &str = "stand-in (2) Field Spell";

    /// A Unit at P2's lane 2 with a Field Spell lying on it, and a Unit beside it at lane 3; the ids of the
    /// lying card, the Unit under it and the Unit beside.
    fn board(seed: &str) -> (GameState, String, String, String) {
        let mut state = playing(seed);
        let under = put_at(&mut state, "fx-1", unit_slot(P2, 2)).id;
        let lying = stack_on(&mut state, FIELD_SPELL, unit_slot(P2, 2));
        lie_down(&mut state, &lying);
        let beside = put_at(&mut state, "fx-1", unit_slot(P2, 3)).id;
        put_at(&mut state, "fx-1", unit_slot(P1, 2));
        assert!(
            find_instance(&state, &lying)
                .expect("the card")
                .position
                .is_none()
        );
        (state, lying, under, beside)
    }

    fn judged(state: &GameState, events: &[GameEvent]) -> Vec<String> {
        let mut monitor = create_invariant_monitor(state);
        monitor.before(state, P1, &ActionBody::EndTurn);
        invariant("I29", monitor.after(events, state))
    }

    fn declared(attacker: &str, target: &str) -> GameEvent {
        GameEvent::AttackDeclared {
            attacker_id: attacker.to_string(),
            target_id: target.to_string(),
            forced: false,
            instead_of: None,
        }
    }

    fn hit(target: &str, combat: bool) -> GameEvent {
        GameEvent::Damage {
            source_id: None,
            target_id: target.to_string(),
            amount: 2,
            combat,
            absorbed: 0,
            via: None,
            crit: None,
        }
    }

    fn attack(attacker: &str, target: &str) -> ActionBody {
        ActionBody::Attack {
            attacker_id: attacker.to_string(),
            target_id: target.to_string(),
        }
    }

    #[test]
    fn i29_a_board_with_a_card_lying_and_nothing_wrong_is_clean() {
        let (state, lying, under, beside) = board("i29-clean");
        let mine = state.players[P1].units[1].as_ref().expect("a unit")[0].id.clone();
        let events = [
            declared(&mine, &beside),
            hit(&beside, true),
            hit(&lying, false),
            hit(&under, true),
        ];
        assert_eq!(judged(&state, &events), Vec::<String>::new());
        let listing = [attack(&mine, &beside), attack(&mine, &under), ActionBody::EndTurn];
        assert_eq!(lying_listing_findings(&state, P1, &listing), Vec::<String>::new());
        assert!(invariant("I29", create_invariant_monitor(&state).hidden(&state)).is_empty());
    }

    #[test]
    fn i29_an_attack_on_the_lying_card_is_one_finding_naming_card_zone_and_turn() {
        let (state, lying, _, _) = board("i29-target");
        let mine = state.players[P1].units[1].as_ref().expect("a unit")[0].id.clone();
        let found = judged(&state, &[declared(&mine, &lying)]);
        let turn = format!("turn {}", state.turn);
        only(&found, &lying, &["I29", "p2's unit zone 2", &turn, "R4665000"]);
    }

    #[test]
    fn i29_an_attack_by_the_lying_card_is_one_finding() {
        let (state, lying, _, beside) = board("i29-attacker");
        only(
            &judged(&state, &[declared(&lying, &beside)]),
            &lying,
            &["I29", "unit zone 2"],
        );
        assert_eq!(judged(&state, &[declared(&lying, &lying)]).len(), 1);
    }

    #[test]
    fn i29_a_combat_damage_on_the_lying_card_is_one_finding_and_effect_damage_none() {
        let (state, lying, under, _) = board("i29-splash");
        let found = judged(&state, &[hit(&lying, true), hit(&lying, true)]);
        only(&found, &lying, &["I29", "combat damage", "unit zone 2"]);
        assert_eq!(judged(&state, &[hit(&lying, false)]), Vec::<String>::new());
        assert_eq!(judged(&state, &[hit(&under, true)]), Vec::<String>::new());
    }

    #[test]
    fn i29_a_switch_of_the_lying_card_is_one_finding() {
        let (state, lying, _, beside) = board("i29-switch");
        let switched = |id: &str| GameEvent::PositionSwitched {
            instance_id: id.to_string(),
            position: Position::Def,
        };
        only(
            &judged(&state, &[switched(&lying)]),
            &lying,
            &["I29", "switches position"],
        );
        assert_eq!(judged(&state, &[switched(&beside)]).len(), 0);
    }

    #[test]
    fn i29_a_card_the_step_animates_is_a_unit_and_passes() {
        let (state, lying, _, _) = board("i29-animated");
        let animated = GameEvent::Animated {
            player: P2,
            instance_id: lying.clone(),
            def_id: "x".to_string(),
            backrow_lane: 2,
            unit_lane: 2,
            carried: None,
        };
        assert_eq!(
            judged(&state, &[animated, hit(&lying, true)]),
            Vec::<String>::new()
        );
    }

    #[test]
    fn i29_a_listed_attack_naming_the_lying_card_is_one_finding_per_role() {
        let (state, lying, _, beside) = board("i29-listed");
        let mine = state.players[P1].units[1].as_ref().expect("a unit")[0].id.clone();
        let listing = [
            attack(&mine, &lying),
            attack(&mine, &lying),
            attack(&mine, &beside),
        ];
        let found = lying_listing_findings(&state, P1, &listing);
        only(
            &found,
            &lying,
            &["I29", "target", "unit zone 2", &format!("turn {}", state.turn)],
        );
        let found = lying_listing_findings(&state, P1, &[attack(&lying, &beside)]);
        only(&found, &lying, &["I29", "attacker"]);
    }

    #[test]
    fn i29_i14_s_branches_judge_a_lying_card() {
        let (state, lying, under, _) = board("i29-branch");
        let mine = state.players[P1].units[1].as_ref().expect("a unit")[0].id.clone();
        let on_branch = |planted: Vec<GameEvent>| {
            let branch = |state: &GameState, action: &Action| -> ReduceResult {
                let mut result = reduce(state, action);
                result.events.extend(planted.iter().cloned());
                result
            };
            listed_refused(&state, P1, &[ActionBody::EndTurn], branch)
                .into_iter()
                .filter(|finding| finding.contains("I29"))
                .collect::<Vec<String>>()
        };
        let switched = GameEvent::PositionSwitched {
            instance_id: lying.clone(),
            position: Position::Def,
        };
        let found = on_branch(vec![declared(&mine, &lying), hit(&lying, true), switched]);
        assert_eq!(found.len(), 3, "{found:?}");
        for (finding, kind) in found.iter().zip([
            "is named in an attack",
            "takes combat damage",
            "switches position",
        ]) {
            assert!(finding.starts_with("I14 branch:"), "{finding}");
            for want in [lying.as_str(), "unit zone 2", "R4665000", kind] {
                assert!(finding.contains(want), "{finding}");
            }
        }
        assert_eq!(on_branch(Vec::new()), Vec::<String>::new());
        assert_eq!(on_branch(vec![hit(&lying, false)]), Vec::<String>::new());
        assert_eq!(on_branch(vec![hit(&under, true)]), Vec::<String>::new());
    }

    #[test]
    fn i29_a_card_that_is_a_unit_is_never_lying_even_with_no_position() {
        let mut state = playing("i29-unit");
        let bare = put_at(&mut state, "fx-1", unit_slot(P2, 2)).id;
        find_instance_mut(&mut state, &bare).expect("the unit").position = None;
        let mine = put_at(&mut state, "fx-1", unit_slot(P1, 2)).id;
        assert_eq!(
            judged(&state, &[declared(&mine, &bare), hit(&bare, true)]),
            Vec::<String>::new()
        );
        assert_eq!(
            lying_listing_findings(&state, P1, &[attack(&mine, &bare)]),
            Vec::<String>::new()
        );
    }
}

/// I18 on a Duos attack: each duel monitor holds it to its duel's full forecast, and the finding names the duel.
mod duos_i18 {
    use super::*;

    fn decks() -> DuosDecks {
        DuosDecks {
            a1: vanilla_deck(DECK_SIZE, 1),
            a2: vanilla_deck(DECK_SIZE, 21),
            b1: vanilla_deck(DECK_SIZE, 1),
            b2: vanilla_deck(DECK_SIZE, 21),
        }
    }

    /// Round 1 open with `plain` facing `big_body` in lane 1 of each duel (R345 keeps the turn open); returns
    /// the state, the seat acting in `duel`, and the attacker and defender ids.
    fn board(seed: &str, duel: usize) -> (DuosState, DuosSeat, String, String) {
        setup_catalog();
        let mut state = duos_scenario(seed, decks(), None);
        let seat = state.round_seats[duel];
        let mut ids = Vec::new();
        for (index, lane) in state.duels.iter_mut().enumerate() {
            lane.players[seat.player()].auto_end_turn = Some(false);
            let attacker = put_at(lane, &plain.id, unit_slot(seat.player(), 1));
            let defender = put_at(lane, &big_body.id, unit_slot(seat.player().opponent(), 1));
            if index == duel {
                ids = vec![attacker.id, defender.id];
            }
        }
        let defender = ids.pop().expect("a defender");
        let attacker = ids.pop().expect("an attacker");
        (state, seat, attacker, defender)
    }

    /// The attack through the Duos monitor's `before`, `duos_reduce` and the events as `events` tampers them.
    fn attack(
        state: &DuosState,
        seat: DuosSeat,
        attacker: &str,
        defender: &str,
        tamper: impl Fn(&[DuosEvent]) -> Vec<DuosEvent>,
    ) -> (DuosInvariantMonitor, Vec<String>) {
        let mut monitor = create_duos_invariant_monitor(state);
        let body = DuosActionBody::Duel {
            body: ActionBody::Attack {
                attacker_id: attacker.to_string(),
                target_id: defender.to_string(),
            },
        };
        // The planted cards have no entry events, so `before` holds I3 findings only: I18's start is silent.
        let started = monitor.before(state, seat, &body);
        assert_eq!(i18_findings(&started), Vec::<&String>::new());
        let result = duos_reduce(
            state,
            &DuosAction {
                seat,
                nonce: "i18-duos-attack".to_string(),
                body,
                judged: Vec::new(),
            },
        );
        assert!(result.error.is_none(), "{:?}", result.error);
        let found = monitor.after(&tamper(&result.events), &result.state);
        (monitor, found)
    }

    fn untouched(events: &[DuosEvent]) -> Vec<DuosEvent> {
        events.to_vec()
    }

    /// `drifted`, on each duel event.
    fn drift(target: &str) -> impl Fn(&[DuosEvent]) -> Vec<DuosEvent> + '_ {
        move |events| {
            events
                .iter()
                .map(|event| match event {
                    DuosEvent::Duel { duel, event } => DuosEvent::Duel {
                        duel: *duel,
                        event: drifted(std::slice::from_ref(event), target).remove(0),
                    },
                    other => other.clone(),
                })
                .collect()
        }
    }

    fn i18_findings(found: &[String]) -> Vec<&String> {
        found.iter().filter(|finding| finding.contains("I18")).collect()
    }

    #[test]
    fn i18_duos_an_attack_that_did_what_its_duel_forecast_said_is_judged_and_clean() {
        for duel in 0..DUOS_DUELS {
            let (state, seat, attacker, defender) = board(&format!("i18-duos-clean-{duel}"), duel);
            let (monitor, found) = attack(&state, seat, &attacker, &defender, untouched);
            assert_eq!(
                i18_findings(&found),
                Vec::<&String>::new(),
                "duel {duel}: {found:?}"
            );
            assert_eq!(monitor.forecast_judged(), 1, "duel {duel}");
        }
    }

    #[test]
    fn i18_duos_an_attack_that_drifts_from_its_duel_forecast_is_found_naming_its_duel() {
        for duel in 0..DUOS_DUELS {
            let (state, seat, attacker, defender) = board(&format!("i18-duos-drift-{duel}"), duel);
            let (mut monitor, found) = attack(&state, seat, &attacker, &defender, drift(&defender));
            let findings = i18_findings(&found);
            assert_eq!(findings.len(), 1, "duel {duel}: {found:?}");
            let finding = findings[0];
            assert!(
                finding.starts_with(&format!("duel {duel}: I18 forecast drift: ")),
                "{finding}"
            );
            for part in [
                attacker.as_str(),
                "cb-plain",
                defender.as_str(),
                "cb-big-body",
                "was forecast",
                "but did",
            ] {
                assert!(finding.contains(part), "{part:?} in {finding}");
            }
            assert_eq!(monitor.forecast_judged(), 1, "duel {duel}");
            assert_eq!(monitor.duel_monitor_mut(duel).forecast_judged(), 1, "duel {duel}");
            assert_eq!(
                monitor.duel_monitor_mut(1 - duel).forecast_judged(),
                0,
                "the other duel judged nothing"
            );
        }
    }
}

/// I14 on a Duos listing (R7358000): every action `duos_legal_actions` lists for a seat, `duos_reduce`
/// accepts, each branch held per duel it changes.
mod duos_i14 {
    use super::*;
    use jackioh_engine::testkit::seams::{TargetDrawBy, record_target_draw};

    use crate::rules::fixtures::catalog::vanilla_catalog;

    fn decks() -> DuosDecks {
        DuosDecks {
            a1: vanilla_deck(DECK_SIZE, 1),
            a2: vanilla_deck(DECK_SIZE, 2 * DECK_SIZE + 1),
            b1: vanilla_deck(DECK_SIZE, DECK_SIZE + 1),
            b2: vanilla_deck(DECK_SIZE, 3 * DECK_SIZE + 1),
        }
    }

    fn register() {
        register_catalog(vanilla_catalog(4 * DECK_SIZE, 1));
        register_scripts(IndexMap::new());
    }

    /// The four mulligans open.
    pub(super) fn mulligans(seed: &str) -> DuosState {
        register();
        duos_begin(&duos_create(&DuosCreateOptions {
            seed: seed.to_string(),
            decks: decks(),
            ..DuosCreateOptions::default()
        }))
        .state
    }

    /// Round 1 open, team A on `a`.
    fn round_one(seed: &str, a: DuosTeamRules) -> DuosState {
        register();
        duos_scenario(
            seed,
            decks(),
            Some(PerTeam {
                a,
                b: DUOS_HUMAN_TEAM,
            }),
        )
    }

    fn refusal(state: &DuosState) -> DuosReduceResult {
        DuosReduceResult {
            state: state.clone(),
            events: Vec::new(),
            error: Some(EngineError::new("planted refusal")),
        }
    }

    fn refuses_probed_pass(state: &DuosState, action: &DuosAction) -> DuosReduceResult {
        if action.nonce == I14_NONCE && matches!(action.body, DuosActionBody::Pass { .. }) {
            return refusal(state);
        }
        duos_reduce(state, action)
    }

    fn refuses_probed_concede(state: &DuosState, action: &DuosAction) -> DuosReduceResult {
        if action.nonce == I14_NONCE && action.body == DuosActionBody::Concede {
            return refusal(state);
        }
        duos_reduce(state, action)
    }

    const CONCEDE: &str = r#"{"kind":"concede"}"#;

    #[test]
    fn r7358000_a_duos_listing_duos_reduce_accepts_is_clean() {
        for state in [
            mulligans("r7358000-clean"),
            round_one("r7358000-clean", DUOS_HUMAN_TEAM),
        ] {
            for seat in DUOS_SEATS {
                let legal = duos_legal_actions(&state, seat);
                assert!(legal.contains(&DuosActionBody::Concede), "{seat}: {legal:?}");
                assert_eq!(
                    duos_listed_refused(&state, seat, &legal, duos_reduce),
                    Vec::<String>::new(),
                    "{seat} in round {}",
                    state.round
                );
            }
            assert_eq!(
                create_duos_invariant_monitor(&state).listed(&state, duos_reduce),
                Vec::<String>::new(),
                "round {}",
                state.round
            );
        }
        let mut over = round_one("r7358000-over", DUOS_HUMAN_TEAM);
        over = duos_reduce(
            &over,
            &DuosAction {
                seat: DuosSeat::A1,
                nonce: "r7358000-a1".to_string(),
                body: DuosActionBody::Concede,
                judged: Vec::new(),
            },
        )
        .state;
        over = duos_reduce(
            &over,
            &DuosAction {
                seat: DuosSeat::A2,
                nonce: "r7358000-a2".to_string(),
                body: DuosActionBody::Concede,
                judged: Vec::new(),
            },
        )
        .state;
        assert!(over.result.is_some());
        assert_eq!(
            create_duos_invariant_monitor(&over).listed(&over, refuses_probed_concede),
            Vec::<String>::new()
        );
    }

    #[test]
    fn r7358000_a_refused_listed_pass_is_found_naming_seat_and_action() {
        let state = round_one(
            "r7358000-pass",
            DuosTeamRules {
                pass_cost: 0,
                ..DUOS_HUMAN_TEAM
            },
        );
        let (seat, legal) = DUOS_SEATS
            .into_iter()
            .map(|seat| (seat, duos_legal_actions(&state, seat)))
            .find(|(_, legal)| {
                legal
                    .iter()
                    .any(|body| matches!(body, DuosActionBody::Pass { .. }))
            })
            .expect("a team A round seat lists a free pass");
        assert!(
            legal.len() <= I14_ACTION_CAP,
            "every listed action is sampled: {legal:?}"
        );
        let passes: Vec<&str> = legal
            .iter()
            .filter_map(|body| match body {
                DuosActionBody::Pass { instance_id } => Some(instance_id.as_str()),
                _ => None,
            })
            .collect();
        let found = duos_listed_refused(&state, seat, &legal, refuses_probed_pass);
        assert_eq!(found.len(), passes.len(), "{found:?}");
        for (finding, instance_id) in found.iter().zip(&passes) {
            assert!(
                finding.starts_with(&format!(
                    "duel {}: I14 listed action refused: {seat} sent ",
                    seat.duel()
                )),
                "{finding}"
            );
            assert!(
                finding.contains(&format!(r#"{{"kind":"pass","instanceId":"{instance_id}"}}"#)),
                "{finding}"
            );
            assert!(finding.contains("planted refusal"), "{finding}");
            assert!(finding.contains("round 1"), "{finding}");
        }
        // The monitor finds the same among every seat's, each a listed pass's refusal and nothing else.
        let listed = create_duos_invariant_monitor(&state).listed(&state, refuses_probed_pass);
        assert!(found.iter().all(|finding| listed.contains(finding)), "{listed:?}");
        assert!(
            listed
                .iter()
                .all(|finding| finding.contains(r#": I14 listed action refused: a"#)
                    && finding.contains(r#"sent {"kind":"pass","instanceId":"#)),
            "{listed:?}"
        );
        assert_eq!(
            duos_listed_refused(&state, seat, &legal, duos_reduce),
            Vec::<String>::new()
        );
    }

    #[test]
    fn r7358000_a_refused_listed_concede_is_found_for_every_seat() {
        let state = round_one("r7358000-concede", DUOS_HUMAN_TEAM);
        let found = create_duos_invariant_monitor(&state).listed(&state, refuses_probed_concede);
        assert_eq!(found.len(), DUOS_SEATS.len(), "{found:?}");
        for (finding, seat) in found.iter().zip(DUOS_SEATS) {
            assert!(
                finding.starts_with(&format!(
                    "duel {}: I14 listed action refused: {seat} sent {CONCEDE}",
                    seat.duel()
                )),
                "{finding}"
            );
        }
    }

    #[test]
    fn r7358000_a_panicking_reducer_is_a_finding_not_a_panic() {
        let state = round_one("r7358000-panic", DUOS_HUMAN_TEAM);
        let throws = |state: &DuosState, action: &DuosAction| -> DuosReduceResult {
            if action.body == DuosActionBody::Concede {
                panic!("planted panic");
            }
            duos_reduce(state, action)
        };
        let found = duos_listed_refused(&state, DuosSeat::B2, &[DuosActionBody::Concede], throws);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].starts_with(&format!("duel 1: I14 listed action panicked: b2 sent {CONCEDE}")),
            "{}",
            found[0]
        );
        assert!(found[0].contains("planted panic"), "{}", found[0]);
    }

    #[test]
    fn r7358000_a_branch_is_held_to_the_stateless_invariants_in_the_duel_it_changes() {
        let state = round_one("r7358000-branch", DUOS_HUMAN_TEAM);
        // Accepted, but leaves duel 1, which a duel-0 seat's concede never touches, with negative mana.
        let leaky = |state: &DuosState, action: &DuosAction| -> DuosReduceResult {
            let mut result = duos_reduce(state, action);
            result.state.duels[1].players[P1].mana.current = -1;
            result
        };
        let found = duos_listed_refused(&state, DuosSeat::A1, &[DuosActionBody::Concede], leaky);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].starts_with(&format!(
                "duel 1: I14 branch: after a1 sent {CONCEDE} (listed, not played)"
            )),
            "{}",
            found[0]
        );
        assert!(found[0].contains("I17 negative mana"), "{}", found[0]);
        // The pools too (§13.4), in the sender's duel.
        let drained = |state: &DuosState, action: &DuosAction| -> DuosReduceResult {
            let mut result = duos_reduce(state, action);
            result.state.teams[Team::B].pool = 0;
            result
        };
        let found = duos_listed_refused(&state, DuosSeat::A1, &[DuosActionBody::Concede], drained);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].starts_with("duel 0: I14 branch: after a1 sent"),
            "{}",
            found[0]
        );
        assert!(
            found[0].contains("pool bound: live game has team b pool 0"),
            "{}",
            found[0]
        );
    }

    #[test]
    fn r7358000_i19_runs_on_a_duos_branch() {
        let mut state = round_one("r7358000-i19", DUOS_HUMAN_TEAM);
        let id = put_at(&mut state.duels[1], "fx-1", unit_slot(P2, 1)).id;
        find_instance_mut(&mut state.duels[1], &id)
            .expect("the unit")
            .slumber = Some(Slumber { turns: Some(2) });
        let hit = damage_event(&id, 1);
        let branch = |state: &DuosState, action: &DuosAction| -> DuosReduceResult {
            let mut result = duos_reduce(state, action);
            result.events.push(DuosEvent::Duel {
                duel: 1,
                event: hit.clone(),
            });
            result
        };
        let found: Vec<String> =
            duos_listed_refused(&state, DuosSeat::A1, &[DuosActionBody::Concede], branch)
                .into_iter()
                .filter(|finding| finding.contains("I19"))
                .collect();
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].starts_with("duel 1: I14 branch: after a1 sent"),
            "{}",
            found[0]
        );
        assert!(found[0].contains("I19 reached Dormant"), "{}", found[0]);
        assert!(found[0].contains(&id), "{}", found[0]);
        let clean: Vec<String> = create_duos_invariant_monitor(&state)
            .listed(&state, duos_reduce)
            .into_iter()
            .filter(|finding| finding.contains("I19"))
            .collect();
        assert_eq!(clean, Vec::<String>::new());
    }

    #[test]
    fn r7358000_i29_runs_on_a_duos_branch() {
        let mut state = round_one("r7358000-i29", DUOS_HUMAN_TEAM);
        put_at(&mut state.duels[1], "fx-1", unit_slot(P2, 1));
        let lying = stack_on(&mut state.duels[1], "stand-in (2) Field Spell", unit_slot(P2, 1));
        lie_down(&mut state.duels[1], &lying);
        let attacker = put_at(&mut state.duels[1], "fx-1", unit_slot(P1, 1)).id;
        let declared = GameEvent::AttackDeclared {
            attacker_id: attacker,
            target_id: lying.clone(),
            forced: false,
            instead_of: None,
        };
        let branch = |state: &DuosState, action: &DuosAction| -> DuosReduceResult {
            let mut result = duos_reduce(state, action);
            result.events.push(DuosEvent::Duel {
                duel: 1,
                event: declared.clone(),
            });
            result
        };
        let found: Vec<String> =
            duos_listed_refused(&state, DuosSeat::A1, &[DuosActionBody::Concede], branch)
                .into_iter()
                .filter(|finding| finding.contains("I29"))
                .collect();
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].starts_with("duel 1: I14 branch: after a1 sent"),
            "{}",
            found[0]
        );
        assert!(found[0].contains("is named in an attack"), "{}", found[0]);
        assert!(found[0].contains(&lying), "{}", found[0]);
        let clean: Vec<String> = create_duos_invariant_monitor(&state)
            .listed(&state, duos_reduce)
            .into_iter()
            .filter(|finding| finding.contains("I29"))
            .collect();
        assert_eq!(clean, Vec::<String>::new());
    }

    #[test]
    fn i22_runs_on_duos_i14_branches() {
        let mut state = round_one("i22-duos-branch", DUOS_HUMAN_TEAM);
        let dormant = put_at(&mut state.duels[1], "fx-1", unit_slot(P2, 1));
        find_instance_mut(&mut state.duels[1], &dormant.id)
            .expect("the unit")
            .slumber = Some(Slumber { turns: Some(2) });
        let id = dormant.id.clone();
        let branch = |state: &DuosState, action: &DuosAction| -> DuosReduceResult {
            let result = duos_reduce(state, action);
            record_target_draw(
                &result.state.duels[1],
                None,
                P1,
                TargetDrawBy::Mayor,
                &[Selection::Instance {
                    instance_id: id.clone(),
                }],
            );
            result
        };
        let found: Vec<String> =
            duos_listed_refused(&state, DuosSeat::A1, &[DuosActionBody::Concede], branch)
                .into_iter()
                .filter(|finding| finding.contains("I22"))
                .collect();
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].starts_with("duel 1: I14 branch: after a1 sent"),
            "{}",
            found[0]
        );
        assert!(found[0].contains("I22 unlawful random target"), "{}", found[0]);
        assert!(found[0].contains(&dormant.id), "{}", found[0]);
        let clean: Vec<String> =
            duos_listed_refused(&state, DuosSeat::A1, &[DuosActionBody::Concede], duos_reduce)
                .into_iter()
                .filter(|finding| finding.contains("I22"))
                .collect();
        assert_eq!(clean, Vec::<String>::new());
    }
}

/// I14 branch listing (#8197): a branch result's own listing is held to I13, I15, I25, I27 and the I29
/// listing half, for 1v1 and per changed duel.
mod i14_branch_listing {
    use super::*;
    use jackioh_engine::geometry::BlackHole;

    use crate::rules::fixtures::combat::plain;
    use crate::rules::fixtures::field::{flush, playing as field_playing, tower};
    use crate::rules::fixtures::harness::in_hand;

    fn carrier_hole_state(seed: &str) -> (GameState, String) {
        let mut state = field_playing(seed);
        put_at(&mut state, &tower.id, back_slot(P1, 3));
        let cards = in_hand(&mut state, &plain.id, P1, 1);
        let card = cards.into_iter().next().expect("plain in hand");
        flush(&mut state, P1, 10);
        // Sanity: the carrier play is listed while the lane is open.
        let legal = legal_actions(&state, P1);
        assert!(
            legal.iter().any(
                |body| matches!(body, ActionBody::Play { instance_id, zone: Some(zone), .. }
                if instance_id == &card.id && zone.row == Row::Backrow && zone.lane == 3)
            ),
            "carrier play listed: {legal:?}"
        );
        assert_eq!(hole_play_findings(&state, P1, &legal), Vec::<String>::new());
        (state, card.id)
    }

    #[test]
    fn i14_branch_lists_a_play_into_an_open_hole() {
        let (state, card_id) = carrier_hole_state("i14-hole-branch");
        let branch = |state: &GameState, action: &Action| -> ReduceResult {
            let mut result = reduce(state, action);
            result.state.black_hole = Some(BlackHole::new(3, None));
            // Keep the actor to act so its carrier play stays listed on the branch.
            result.state.active = P1;
            result
        };
        let found: Vec<String> = listed_refused(&state, P1, &[ActionBody::EndTurn], branch)
            .into_iter()
            .filter(|finding| finding.contains("I25"))
            .collect();
        assert!(!found.is_empty(), "{found:?}");
        assert!(
            found.iter().any(|finding| finding.contains(&card_id)),
            "{found:?}"
        );
        for finding in &found {
            assert!(finding.starts_with("I14 branch:"), "{finding}");
            assert!(finding.contains("I25 play into the hole"), "{finding}");
            assert!(finding.contains("R3554000"), "{finding}");
            assert!(finding.contains("endTurn"), "{finding}");
            assert!(finding.contains("backrow lane 3"), "{finding}");
        }
        // The branch result's own listing reports it directly.
        let mut after = reduce(&state, &Action::new(ActionBody::EndTurn, P1, I14_NONCE)).state;
        after.black_hole = Some(BlackHole::new(3, None));
        after.active = P1;
        let direct = branch_listing_findings(&after)
            .into_iter()
            .filter(|finding| finding.contains("I25"))
            .collect::<Vec<_>>();
        assert!(!direct.is_empty(), "{direct:?}");
        assert!(
            direct.iter().any(|finding| finding.contains(&card_id)),
            "{direct:?}"
        );
        // Without the hole the branch is clean for I25.
        let clean: Vec<String> = listed_refused(&state, P1, &[ActionBody::EndTurn], reduce)
            .into_iter()
            .filter(|finding| finding.contains("I25"))
            .collect();
        assert_eq!(clean, Vec::<String>::new());
    }

    #[test]
    fn i14_branch_lists_a_play_into_the_void_lane() {
        let (mut state, card_id) = carrier_hole_state("i14-void-branch");
        state.black_hole = None;
        let branch = |state: &GameState, action: &Action| -> ReduceResult {
            let mut result = reduce(state, action);
            result.state.slashed_lane = Some(3);
            result.state.active = P1;
            result
        };
        let found: Vec<String> = listed_refused(&state, P1, &[ActionBody::EndTurn], branch)
            .into_iter()
            .filter(|finding| finding.contains("I27"))
            .collect();
        assert!(!found.is_empty(), "{found:?}");
        assert!(
            found.iter().any(|finding| finding.contains(&card_id)),
            "{found:?}"
        );
        for finding in &found {
            assert!(finding.starts_with("I14 branch:"), "{finding}");
            assert!(finding.contains("I27 play into the void"), "{finding}");
            assert!(finding.contains("R3554002"), "{finding}");
            assert!(finding.contains("endTurn"), "{finding}");
        }
        let mut after = reduce(&state, &Action::new(ActionBody::EndTurn, P1, I14_NONCE)).state;
        after.slashed_lane = Some(3);
        after.active = P1;
        let direct = branch_listing_findings(&after)
            .into_iter()
            .filter(|finding| finding.contains("I27"))
            .collect::<Vec<_>>();
        assert!(!direct.is_empty(), "{direct:?}");
        let clean: Vec<String> = listed_refused(&state, P1, &[ActionBody::EndTurn], reduce)
            .into_iter()
            .filter(|finding| finding.contains("I27"))
            .collect();
        assert_eq!(clean, Vec::<String>::new());
    }

    /// A lying card the branch makes a Unit (`became`) is listed as an attacker/target but flagged as
    /// lying (R4665000): `lying_cards` reads the printed type while `active_units_of` reads `became`.
    fn lying_branch_state(seed: &str) -> (GameState, String) {
        let mut state = playing(seed);
        put_at(&mut state, "fx-1", unit_slot(P1, 1));
        put_at(&mut state, "fx-1", unit_slot(P2, 2));
        let lying = stack_on(&mut state, "stand-in (2) Field Spell", unit_slot(P2, 2));
        lie_down(&mut state, &lying);
        (state, lying)
    }

    #[test]
    fn i14_branch_offers_a_lying_card_as_an_attacker_or_target() {
        use jackioh_engine::wire::CardType;
        let (state, lying) = lying_branch_state("i14-lying-branch");
        let legal = legal_actions(&state, P1);
        assert!(
            !legal.iter().any(
                |body| matches!(body, ActionBody::Attack { attacker_id, target_id }
                if attacker_id == &lying || target_id == &lying)
            ),
            "lying card unlisted while lying: {legal:?}"
        );
        assert_eq!(lying_listing_findings(&state, P1, &legal), Vec::<String>::new());
        let branch = |state: &GameState, action: &Action| -> ReduceResult {
            let mut result = reduce(state, action);
            if let Some(card) = find_instance_mut(&mut result.state, &lying) {
                card.became = Some(CardType::Unit);
            }
            result.state.active = P1;
            result
        };
        let found: Vec<String> = listed_refused(&state, P1, &[ActionBody::EndTurn], branch)
            .into_iter()
            .filter(|finding| finding.contains("I29 listed attack"))
            .collect();
        assert!(!found.is_empty(), "{found:?}");
        assert!(found.iter().any(|finding| finding.contains(&lying)), "{found:?}");
        for finding in &found {
            assert!(finding.starts_with("I14 branch:"), "{finding}");
            assert!(finding.contains("R4665000"), "{finding}");
            assert!(finding.contains("endTurn"), "{finding}");
        }
        // Directly: the became card is listed but lying.
        let mut after = reduce(&state, &Action::new(ActionBody::EndTurn, P1, I14_NONCE)).state;
        if let Some(card) = find_instance_mut(&mut after, &lying) {
            card.became = Some(CardType::Unit);
        }
        after.active = P1;
        let direct = branch_listing_findings(&after)
            .into_iter()
            .filter(|finding| finding.contains("I29 listed attack"))
            .collect::<Vec<_>>();
        assert!(!direct.is_empty(), "{direct:?}");
        let clean: Vec<String> = listed_refused(&state, P1, &[ActionBody::EndTurn], reduce)
            .into_iter()
            .filter(|finding| finding.contains("I29 listed attack"))
            .collect();
        assert_eq!(clean, Vec::<String>::new());
    }

    fn clear_play_reasons(view: &mut PlayerView) {
        if let HandView::Cards(cards) = &mut view.you.hand {
            for card in cards.iter_mut() {
                card.play_reason = None;
            }
        }
        for card in view.you.graveyard.iter_mut() {
            card.play_reason = None;
        }
    }

    fn stray_play_reason(view: &mut PlayerView) {
        let first = if let HandView::Cards(cards) = &mut view.you.hand {
            cards.first_mut()
        } else {
            None
        };
        if let Some(card) = first {
            card.play_reason = Some("stray reason".to_string());
        }
    }

    fn inject_usable_activation(view: &mut PlayerView) {
        let fake = ActivationView {
            ability: "fake-ability".to_string(),
            label: "Fake".to_string(),
            uses_left: None,
            usable: true,
            reason: None,
            cooldown_turns_left: None,
            durability_left: None,
            printed_on: None,
        };
        if let Some(unit) = view
            .you
            .units
            .iter_mut()
            .flatten()
            .chain(view.opponent.units.iter_mut().flatten())
            .next()
        {
            match &mut unit.activations {
                Some(list) => list.push(fake),
                None => unit.activations = Some(vec![fake]),
            }
            return;
        }
        if let Some(activations) = view
            .you
            .backrow
            .iter_mut()
            .flatten()
            .chain(view.opponent.backrow.iter_mut().flatten())
            .find_map(|back| match back {
                BackrowView::Public(card) => Some(&mut card.activations),
                BackrowView::FaceDown(_) => None,
            })
        {
            match activations {
                Some(list) => list.push(fake),
                None => *activations = Some(vec![fake]),
            }
        }
    }

    #[test]
    fn i14_branch_flags_a_silent_play_reason() {
        // No mana, so no hand play is listed and every hand card carries a reason; clearing
        // those reasons plants a silent card (R979000) a correct engine never lists.
        let mut state = playing("i14-silent-reason");
        state.players[P1].mana.current = 0;
        state.players[P2].mana.current = 0;
        let legal = legal_actions(&state, P1);
        assert!(
            !legal.iter().any(|body| matches!(body, ActionBody::Play { .. })),
            "no plays at 0 mana: {legal:?}"
        );
        let view = view_for(&state, P1);
        assert!(
            play_reason_violations(&state, P1, &view, &legal).is_empty(),
            "clean before tampering"
        );
        let branch = |state: &GameState, action: &Action| -> ReduceResult {
            let mut result = reduce(state, action);
            result.state.active = P1;
            result
        };
        let _hold = hold_branch_view_tamper(clear_play_reasons);
        let found: Vec<String> = listed_refused(&state, P1, &[ActionBody::EndTurn], branch)
            .into_iter()
            .filter(|finding| finding.contains("I13"))
            .collect();
        assert!(!found.is_empty(), "{found:?}");
        for finding in &found {
            assert!(finding.starts_with("I14 branch:"), "{finding}");
            assert!(finding.contains("I13 silent card"), "{finding}");
            assert!(finding.contains("R979000"), "{finding}");
        }
    }

    #[test]
    fn i14_branch_flags_a_stray_play_reason() {
        let mut state = playing("i14-stray-reason");
        state.players[P1].mana.current = 10;
        state.players[P1].mana.max = 10;
        let legal = legal_actions(&state, P1);
        assert!(
            legal.iter().any(|body| matches!(body, ActionBody::Play { .. })),
            "a play is listed at 10 mana: {legal:?}"
        );
        let _hold = hold_branch_view_tamper(stray_play_reason);
        let branch = |state: &GameState, action: &Action| -> ReduceResult {
            let mut result = reduce(state, action);
            result.state.active = P1;
            result
        };
        let found: Vec<String> = listed_refused(&state, P1, &[ActionBody::EndTurn], branch)
            .into_iter()
            .filter(|finding| finding.contains("I13 stray reason"))
            .collect();
        assert!(!found.is_empty(), "{found:?}");
        for finding in &found {
            assert!(finding.starts_with("I14 branch:"), "{finding}");
            assert!(finding.contains("R979000"), "{finding}");
        }
    }

    #[test]
    fn i14_branch_flags_a_stray_activation_reason() {
        let mut state = playing("i14-stray-activation");
        put_at(&mut state, "fx-1", unit_slot(P1, 1));
        let _hold = hold_branch_view_tamper(inject_usable_activation);
        let branch = |state: &GameState, action: &Action| -> ReduceResult {
            let mut result = reduce(state, action);
            result.state.active = P1;
            result
        };
        let found: Vec<String> = listed_refused(&state, P1, &[ActionBody::EndTurn], branch)
            .into_iter()
            .filter(|finding| finding.contains("I15"))
            .collect();
        assert!(!found.is_empty(), "{found:?}");
        for finding in &found {
            assert!(finding.starts_with("I14 branch:"), "{finding}");
            assert!(finding.contains("fake-ability"), "{finding}");
            assert!(finding.contains("R384"), "{finding}");
        }
    }

    // Duos: each duel a branch changes is held to the same branch listing in its own name.
    mod duos_branches {
        use super::super::*;
        use super::{clear_play_reasons, inject_usable_activation, stray_play_reason};
        use crate::rules::fixtures::catalog::vanilla_catalog;
        use crate::rules::fixtures::field::{FIELD_SCRIPTS, tower};
        use crate::rules::fixtures::harness::in_hand;

        fn decks() -> DuosDecks {
            DuosDecks {
                a1: vanilla_deck(DECK_SIZE, 1),
                a2: vanilla_deck(DECK_SIZE, 2 * DECK_SIZE + 1),
                b1: vanilla_deck(DECK_SIZE, DECK_SIZE + 1),
                b2: vanilla_deck(DECK_SIZE, 3 * DECK_SIZE + 1),
            }
        }

        fn register_with_tower() {
            let mut defs = vanilla_catalog(4 * DECK_SIZE, 1);
            defs.insert(tower.id.clone(), tower.clone());
            register_catalog(defs);
            let mut scripts = IndexMap::new();
            if let Some(script) = FIELD_SCRIPTS.get(&tower.id) {
                scripts.insert(tower.id.clone(), script.clone());
            }
            register_scripts(scripts);
        }

        fn round_one_with_tower(seed: &str) -> DuosState {
            register_with_tower();
            duos_scenario(
                seed,
                decks(),
                Some(PerTeam {
                    a: DUOS_HUMAN_TEAM,
                    b: DUOS_HUMAN_TEAM,
                }),
            )
        }

        fn round_one_vanilla(seed: &str) -> DuosState {
            register_catalog(vanilla_catalog(4 * DECK_SIZE, 1));
            register_scripts(IndexMap::new());
            duos_scenario(
                seed,
                decks(),
                Some(PerTeam {
                    a: DUOS_HUMAN_TEAM,
                    b: DUOS_HUMAN_TEAM,
                }),
            )
        }

        const CONCEDE: &str = r#"{"kind":"concede"}"#;

        #[test]
        fn duos_branch_lists_a_play_into_an_open_hole_per_changed_duel() {
            let mut state = round_one_with_tower("i14-duos-hole");
            put_at(&mut state.duels[1], &tower.id, back_slot(P1, 3));
            let cards = in_hand(&mut state.duels[1], "fx-1", P1, 1);
            let card_id = cards.into_iter().next().expect("fx-1 in hand").id;
            state.duels[1].players[P1].mana.current = 10;
            state.duels[1].players[P1].mana.max = 10;
            let branch = |state: &DuosState, action: &DuosAction| -> DuosReduceResult {
                let mut result = duos_reduce(state, action);
                result.state.duels[1].black_hole = Some(jackioh_engine::geometry::BlackHole::new(3, None));
                result.state.duels[1].active = P1;
                result
            };
            let found: Vec<String> =
                duos_listed_refused(&state, DuosSeat::A1, &[DuosActionBody::Concede], branch)
                    .into_iter()
                    .filter(|finding| finding.contains("I25"))
                    .collect();
            assert!(!found.is_empty(), "{found:?}");
            assert!(
                found.iter().any(|finding| finding.contains(&card_id)),
                "{found:?}"
            );
            for finding in &found {
                assert!(
                    finding.starts_with("duel 1: I14 branch: after a1 sent"),
                    "{finding}"
                );
                assert!(finding.contains("I25 play into the hole"), "{finding}");
                assert!(finding.contains("R3554000"), "{finding}");
                assert!(finding.contains(CONCEDE), "{finding}");
            }
            let clean: Vec<String> =
                duos_listed_refused(&state, DuosSeat::A1, &[DuosActionBody::Concede], duos_reduce)
                    .into_iter()
                    .filter(|finding| finding.contains("I25"))
                    .collect();
            assert_eq!(clean, Vec::<String>::new());
        }

        #[test]
        fn duos_branch_lists_a_play_into_the_void_lane_per_changed_duel() {
            let mut state = round_one_with_tower("i14-duos-void");
            put_at(&mut state.duels[1], &tower.id, back_slot(P1, 3));
            let cards = in_hand(&mut state.duels[1], "fx-1", P1, 1);
            let card_id = cards.into_iter().next().expect("fx-1 in hand").id;
            state.duels[1].players[P1].mana.current = 10;
            state.duels[1].players[P1].mana.max = 10;
            let branch = |state: &DuosState, action: &DuosAction| -> DuosReduceResult {
                let mut result = duos_reduce(state, action);
                result.state.duels[1].slashed_lane = Some(3);
                result.state.duels[1].active = P1;
                result
            };
            let found: Vec<String> =
                duos_listed_refused(&state, DuosSeat::A1, &[DuosActionBody::Concede], branch)
                    .into_iter()
                    .filter(|finding| finding.contains("I27"))
                    .collect();
            assert!(!found.is_empty(), "{found:?}");
            assert!(
                found.iter().any(|finding| finding.contains(&card_id)),
                "{found:?}"
            );
            for finding in &found {
                assert!(
                    finding.starts_with("duel 1: I14 branch: after a1 sent"),
                    "{finding}"
                );
                assert!(finding.contains("I27 play into the void"), "{finding}");
                assert!(finding.contains("R3554002"), "{finding}");
            }
            let clean: Vec<String> =
                duos_listed_refused(&state, DuosSeat::A1, &[DuosActionBody::Concede], duos_reduce)
                    .into_iter()
                    .filter(|finding| finding.contains("I27"))
                    .collect();
            assert_eq!(clean, Vec::<String>::new());
        }

        #[test]
        fn duos_branch_offers_a_lying_card_per_changed_duel() {
            use jackioh_engine::wire::CardType;
            let mut state = round_one_vanilla("i14-duos-lying");
            put_at(&mut state.duels[1], "fx-1", unit_slot(P1, 1));
            put_at(&mut state.duels[1], "fx-1", unit_slot(P2, 2));
            let lying = crate::rules::fixtures::aura_deaths::stack_on(
                &mut state.duels[1],
                "stand-in (2) Field Spell",
                unit_slot(P2, 2),
            );
            lie_down(&mut state.duels[1], &lying);
            let branch = |state: &DuosState, action: &DuosAction| -> DuosReduceResult {
                let mut result = duos_reduce(state, action);
                if let Some(card) = find_instance_mut(&mut result.state.duels[1], &lying) {
                    card.became = Some(CardType::Unit);
                }
                result.state.duels[1].active = P1;
                result
            };
            let found: Vec<String> =
                duos_listed_refused(&state, DuosSeat::A1, &[DuosActionBody::Concede], branch)
                    .into_iter()
                    .filter(|finding| finding.contains("I29 listed attack"))
                    .collect();
            assert!(!found.is_empty(), "{found:?}");
            assert!(found.iter().any(|finding| finding.contains(&lying)), "{found:?}");
            for finding in &found {
                assert!(
                    finding.starts_with("duel 1: I14 branch: after a1 sent"),
                    "{finding}"
                );
                assert!(finding.contains("R4665000"), "{finding}");
            }
            let clean: Vec<String> =
                duos_listed_refused(&state, DuosSeat::A1, &[DuosActionBody::Concede], duos_reduce)
                    .into_iter()
                    .filter(|finding| finding.contains("I29 listed attack"))
                    .collect();
            assert_eq!(clean, Vec::<String>::new());
        }

        #[test]
        fn duos_branch_flags_a_silent_play_reason_per_changed_duel() {
            // A free pass keeps the game live on a branch (Concede would end it and I13
            // judges nothing once `result` is set). Duel 1 starts with mana so the branch
            // setting it to 0 counts as changed; clearing reasons then plants I13 there.
            let pass_team = DuosTeamRules {
                pass_cost: 0,
                ..DUOS_HUMAN_TEAM
            };
            register_catalog(vanilla_catalog(4 * DECK_SIZE, 1));
            register_scripts(IndexMap::new());
            let mut live = duos_scenario(
                "i14-duos-silent",
                decks(),
                Some(PerTeam {
                    a: pass_team,
                    b: DUOS_HUMAN_TEAM,
                }),
            );
            live.duels[1].players[P1].mana.current = 1;
            live.duels[1].players[P2].mana.current = 1;
            let _hold = hold_branch_view_tamper(clear_play_reasons);
            // Find a seat in duel 0 that lists a free pass; the branch mutates duel 1 so
            // that duel is the one held to the branch listing.
            let (seat, legal) = DUOS_SEATS
                .into_iter()
                .map(|seat| (seat, duos_legal_actions(&live, seat)))
                .find(|(_, legal)| {
                    legal
                        .iter()
                        .any(|body| matches!(body, DuosActionBody::Pass { .. }))
                })
                .expect("a free pass is listed");
            let branch = |state: &DuosState, action: &DuosAction| -> DuosReduceResult {
                let mut result = duos_reduce(state, action);
                // Touch duel 1 so it counts as changed; the tamper plants I13 there.
                result.state.duels[1].players[P1].mana.current = 0;
                result
            };
            let found: Vec<String> = duos_listed_refused(&live, seat, &legal, branch)
                .into_iter()
                .filter(|finding| finding.contains("I13"))
                .collect();
            assert!(!found.is_empty(), "{found:?}");
            assert!(
                found
                    .iter()
                    .any(|finding| finding.starts_with("duel 1: I14 branch:")),
                "{found:?}"
            );
            for finding in found.iter().filter(|f| f.starts_with("duel 1:")) {
                assert!(finding.contains("I13 silent card"), "{finding}");
                assert!(finding.contains("R979000"), "{finding}");
            }
        }

        #[test]
        fn duos_branch_flags_a_stray_activation_reason_per_changed_duel() {
            let mut state = round_one_vanilla("i14-duos-activation");
            put_at(&mut state.duels[1], "fx-1", unit_slot(P1, 1));
            let _hold = hold_branch_view_tamper(inject_usable_activation);
            let branch = |state: &DuosState, action: &DuosAction| -> DuosReduceResult {
                let mut result = duos_reduce(state, action);
                result.state.duels[1].players[P1].mana.current = 10;
                result
            };
            let found: Vec<String> =
                duos_listed_refused(&state, DuosSeat::A1, &[DuosActionBody::Concede], branch)
                    .into_iter()
                    .filter(|finding| finding.contains("I15"))
                    .collect();
            assert!(!found.is_empty(), "{found:?}");
            assert!(
                found
                    .iter()
                    .any(|finding| finding.starts_with("duel 1: I14 branch:")),
                "{found:?}"
            );
            for finding in found.iter().filter(|f| f.starts_with("duel 1:")) {
                assert!(finding.contains("fake-ability"), "{finding}");
                assert!(finding.contains("R384"), "{finding}");
            }
        }

        #[test]
        fn duos_branch_flags_a_stray_play_reason_per_changed_duel() {
            let pass_team = DuosTeamRules {
                pass_cost: 0,
                ..DUOS_HUMAN_TEAM
            };
            register_catalog(vanilla_catalog(4 * DECK_SIZE, 1));
            register_scripts(IndexMap::new());
            let mut live = duos_scenario(
                "i14-duos-stray",
                decks(),
                Some(PerTeam {
                    a: pass_team,
                    b: DUOS_HUMAN_TEAM,
                }),
            );
            live.duels[1].players[P1].mana.current = 10;
            live.duels[1].players[P1].mana.max = 10;
            let _hold = hold_branch_view_tamper(stray_play_reason);
            let (seat, legal) = DUOS_SEATS
                .into_iter()
                .map(|seat| (seat, duos_legal_actions(&live, seat)))
                .find(|(_, legal)| {
                    legal
                        .iter()
                        .any(|body| matches!(body, DuosActionBody::Pass { .. }))
                })
                .expect("a free pass is listed");
            let branch = |state: &DuosState, action: &DuosAction| -> DuosReduceResult {
                let mut result = duos_reduce(state, action);
                result.state.duels[1].players[P1].mana.current = 10;
                result.state.duels[1].players[P1].mana.max = 10;
                result
            };
            let found: Vec<String> = duos_listed_refused(&live, seat, &legal, branch)
                .into_iter()
                .filter(|finding| finding.contains("I13 stray reason"))
                .collect();
            assert!(!found.is_empty(), "{found:?}");
            assert!(
                found
                    .iter()
                    .any(|finding| finding.starts_with("duel 1: I14 branch:")),
                "{found:?}"
            );
            for finding in found.iter().filter(|f| f.starts_with("duel 1:")) {
                assert!(finding.contains("R979000"), "{finding}");
            }
        }
    }
}

/// I34 (R8517000) on I14's sampled branches (#10333), and once on the played path.
mod i34_branches {
    use super::duos_i14::mulligans;
    use super::*;

    /// Drops the newest step's last cause, its events left as they were.
    fn drop_a_cause(state: &mut GameState) {
        let entry = state.applied.last_mut().expect("the step's applied entry");
        entry.causes.pop().expect("a step with events has causes");
    }

    fn i34(found: Vec<String>) -> Vec<String> {
        found
            .into_iter()
            .filter(|finding| finding.contains("I34"))
            .collect()
    }

    #[test]
    fn i34_runs_on_i14_s_sampled_branches() {
        let state = playing("i34-branches");
        let causeless = |state: &GameState, action: &Action| -> ReduceResult {
            let mut result = reduce(state, action);
            drop_a_cause(&mut result.state);
            result
        };
        let legal = vec![ActionBody::EndTurn; 2 * I14_LISTING_STRIDE + 1];
        assert!(legal.len() <= I14_ACTION_CAP);
        let found = i34(listed_refused(&state, P1, &legal, causeless));
        assert_eq!(found.len(), legal.len().div_ceil(I14_LISTING_STRIDE), "{found:?}");
        for finding in &found {
            assert!(finding.starts_with("I14 branch:"), "{finding}");
            assert!(finding.contains("I34 cause count"), "{finding}");
        }
        assert_eq!(
            i34(listed_refused(&state, P1, &legal, reduce)),
            Vec::<String>::new()
        );
    }

    #[test]
    fn i34_runs_on_a_duos_branch() {
        let state = mulligans("i34-duos-branch");
        for seat in DUOS_SEATS {
            let duel = seat.duel();
            let body = duos_legal_actions(&state, seat)
                .into_iter()
                .find(|body| matches!(body, DuosActionBody::Duel { .. }))
                .expect("a listed mulligan");
            let causeless = |state: &DuosState, action: &DuosAction| -> DuosReduceResult {
                let mut result = duos_reduce(state, action);
                drop_a_cause(&mut result.state.duels[duel]);
                result
            };
            let legal = [body];
            let found = i34(duos_listed_refused(&state, seat, &legal, causeless));
            assert_eq!(found.len(), 1, "{found:?}");
            assert!(
                found[0].starts_with(&format!("duel {duel}: I14 branch: after {seat} sent")),
                "{}",
                found[0]
            );
            assert!(found[0].contains("I34 cause count"), "{}", found[0]);
            assert_eq!(
                i34(duos_listed_refused(&state, seat, &legal, duos_reduce)),
                Vec::<String>::new()
            );
        }
    }

    #[test]
    fn i34_reports_a_played_fault_once() {
        let state = playing("i34-played");
        let mut monitor = create_invariant_monitor(&state);
        monitor.before(&state, P1, &ActionBody::EndTurn);
        let mut result = reduce(&state, &Action::new(ActionBody::EndTurn, P1, "i34-played"));
        drop_a_cause(&mut result.state);
        let found = i34(monitor.after(&result.events, &result.state));
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].starts_with("I34 cause count"), "{}", found[0]);
    }
}
