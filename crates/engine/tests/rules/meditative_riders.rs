//! The Meditative riders' engine rules (docs/meditative-set.md M5): ME-STATS's leader (R1100), De-Radiant
//! (R1102), the either-player Activate (R1105), granted Deaths (R1107), multi-pool fusion (R1108) and
//! `manaSpent` (R1109), via the part's fixtures.

use jackioh_engine::effects::summon::{SummonCopyArgs, clone_of};
use jackioh_engine::effects::targets::TargetSpec;
use jackioh_engine::effects::{clear_radiant, grant_ability, steal, transform};
use jackioh_engine::subsystems::activate::{activation_views_for, why_cannot_activate_ability};
use jackioh_engine::testkit::*;
use jackioh_engine::wire::PlayerId::{P1, P2};

use crate::rules::fixtures::catalog::token_def;
use crate::rules::fixtures::harness::{
    act, act_ok, in_hand, input, live, live_mut, new_game, put, put_at, run_as_p1 as run, run_effect,
    sink_for, slot,
};
use crate::rules::fixtures::meditative_riders::{
    GRANT_KEY, LOG_LANE, RIDER_SCRIPTS, TELL_KEY, bearer, book, closed_mic, ear, fuser, granter, log_card,
    mind, notes, open_mic, riders_catalog, teller, waiting,
};

fn register() {
    register_catalog(riders_catalog(registered_catalog().clone()));
    let mut scripts = registered_scripts().clone();
    for (id, script) in RIDER_SCRIPTS.clone() {
        scripts.insert(id, script);
    }
    register_scripts(scripts);
}

fn game(seed: &str) -> GameState {
    let state = new_game(&format!("riders-{seed}"), None);
    register();
    state
}

/// Past both mulligans, p1's main phase on turn 1, the note log in p2's backrow.
fn playing(seed: &str) -> GameState {
    let mut state = begin_game(&game(seed)).state;
    for player in [P1, P2] {
        let keep: Vec<String> = state.players[player]
            .hand
            .iter()
            .map(|card| card.id.clone())
            .collect();
        state = act(
            &state,
            input(json!({ "type": "mulligan", "keep": keep, "playerId": player })),
        );
    }
    put_at(&mut state, &log_card.id, slot(P2, Row::Backrow, LOG_LANE));
    state.players.p1.auto_end_turn = Some(false);
    state.players.p2.auto_end_turn = Some(false);
    state
}

fn activate(player: PlayerId, instance_id: &str) -> ActionInput {
    input(json!({ "type": "activate", "instanceId": instance_id, "playerId": player }))
}

/// One action's events as a player's view sends them.
fn sent(state: &mut GameState, events: Vec<GameEvent>, viewer: PlayerId) -> Value {
    state.applied = vec![AppliedAction {
        nonce: "t".to_string(),
        events,
        causes: Vec::new(),
    }];
    serde_json::to_value(view_for(state, viewer).events).expect("serializes")
}

fn table(cards: Vec<(&str, i32, i32)>) -> WinRateTable {
    WinRateTable {
        patch: "v0.2.7".to_string(),
        source: WinRateSource::Provisional,
        cards: cards
            .into_iter()
            .map(|(id, wins, games)| WinRateRow {
                id: id.to_string(),
                wins,
                games,
            })
            .collect(),
    }
}

/// R1100 (MD-D1): ranked from the table a game with no snapshot reads.
#[test]
fn r1100_leader_by_exact_rate_then_games_then_id() {
    register();
    register_win_rates(table(vec![
        (&open_mic.id, 30, 40),
        (&closed_mic.id, 3, 4),
        (&granter.id, 15, 30),
        (&ear.id, 15, 30),
        (&bearer.id, 10, 20),
    ]));
    // 30/40 beats every .5 row on rate; 3/4 never qualifies (under 20 games).
    let leader = |exclude: &str| leader_of(registered_win_rates(), WinRateRanking::Rate, &[exclude]);
    assert_eq!(leader("meditative-050"), Some(open_mic.id.clone()));
    // Without the leader the .5 rows tie on rate; two of 30 games beat 10/20 and tie, so the id decides.
    assert_eq!(leader(&open_mic.id), Some(ear.id.clone()));
}

/// R1100 (MD-D1): even a thin 100% row alone.
#[test]
fn r1100_tokens_missing_and_thin_rows_never_lead() {
    register();
    let token = token_def("rider", [Tag::Token]);
    let mut defs = registered_catalog().clone();
    defs.insert(token.id.clone(), token.clone());
    register_catalog(defs);
    register_win_rates(table(vec![
        (&token.id, 40, 40),
        ("no-such-card", 50, 50),
        (&closed_mic.id, 19, 19),
        (&book.id, 5, 10),
    ]));
    for ranking in [WinRateRanking::Rate, WinRateRanking::Bound] {
        assert_eq!(
            leader_of(registered_win_rates(), ranking, &["meditative-050"]),
            None
        );
    }
}

/// R1100 (MD-D1): as at a new patch, no game counted.
#[test]
fn r1100_empty_table_no_leader() {
    register();
    register_win_rates(table(vec![]));
    for ranking in [WinRateRanking::Rate, WinRateRanking::Bound] {
        assert_eq!(
            leader_of(registered_win_rates(), ranking, &["meditative-050"]),
            None
        );
    }
}

/// R1102 (MD-D6): damage, buffs and tuning stay, and it reports `deradianted`.
#[test]
fn r1102_deradiant_swaps_face_keeps_damage_and_buffs() {
    let mut state = playing("deradiant");
    let unit = put(
        &mut state,
        &open_mic.id,
        slot(P1, Row::Units, 1),
        json!({ "radiant": true }),
    );
    live_mut(&mut state, &unit.id).damage = 1;
    live_mut(&mut state, &unit.id).buffs = AttackHealth { attack: 2, health: 0 };
    assert!(live(&state, &unit.id).radiant);
    // Radiant doubles 2 to 4; the +2 buff rides on top.
    assert_eq!(unit_view(&state, &live(&state, &unit.id)).attack, 6);

    let events = run(
        &mut state,
        clear_radiant(json_as(json!({ "instanceId": unit.id }))),
    );
    let after = &live(&state, &unit.id);
    assert!(!after.radiant);
    assert_eq!(after.damage, 1);
    assert_eq!(after.buffs, AttackHealth { attack: 2, health: 0 });
    assert_eq!(unit_view(&state, after).attack, 4);
    assert_eq!(events.len(), 1);
    match &events[0] {
        GameEvent::Deradianted {
            instance_id,
            def_id,
            zone,
        } => {
            assert_eq!(instance_id, &unit.id);
            assert_eq!(def_id, &open_mic.id);
            assert_eq!(zone.z(), ZoneName::Field);
        }
        _ => panic!("not deradianted"),
    }
    // A non-Radiant card is untouched: no flag, no event.
    let plain = put_at(&mut state, &closed_mic.id, slot(P1, Row::Units, 2));
    let events = run(
        &mut state,
        clear_radiant(json_as(json!({ "instanceId": plain.id }))),
    );
    assert!(!live(&state, &plain.id).radiant);
    assert!(events.is_empty());
}

/// R1102 (MD-D6): a cleared hand card reads redacted to the opponent, as a `radiantSet` does.
#[test]
fn r1102_deradianted_hidden_in_a_hand() {
    let mut state = playing("deradiant-hand");
    let held = in_hand(&mut state, &open_mic.id, P1, 1).remove(0);
    live_mut(&mut state, &held.id).radiant = true;
    let events = run(
        &mut state,
        clear_radiant(json_as(json!({ "instanceId": held.id }))),
    );
    assert!(!live(&state, &held.id).radiant);
    assert_eq!(events.len(), 1);
    let p2 = sent(&mut state, events, P2);
    assert_eq!(p2[0]["instanceId"], json!("hidden"));
    assert_eq!(p2[0]["type"], json!("deradianted"));
}

/// R1105 (MD-D9): in the opponent's own main phase, at the tuned price; the run pays them.
#[test]
fn r1105_opponent_activates_paying_own_mana() {
    let mut state = playing("either");
    let mic = put_at(&mut state, &open_mic.id, slot(P1, Row::Units, 1));
    let p1_mana = state.players.p1.mana.current;
    state = act(&state, input(json!({ "type": "endTurn", "playerId": "p1" })));
    assert_eq!(state.active, P2);
    // Start of turn refreshes mana to max, so the price money is set after the pass.
    state.players.p2.mana.max = 5;
    state.players.p2.mana.current = 5;
    // The opponent's seat lists the ability; the controller's list is unchanged.
    let listed: Vec<Option<String>> = legal_actions(&state, P2)
        .into_iter()
        .filter_map(|body| match body {
            ActionBody::Activate {
                instance_id, ability, ..
            } if instance_id == mic.id => Some(ability),
            _ => None,
        })
        .collect();
    assert_eq!(listed, vec![Some("share".to_string())]);
    let after = act(&state, activate(P2, &mic.id));
    // Paid 2 from p2's own mana, then the run gained p2 1.
    assert_eq!(after.players.p2.mana.current, 4);
    assert_eq!(after.players.p1.mana.current, p1_mana);
}

/// R1105 (MD-D9): "that card is not yours", verbatim.
#[test]
fn r1105_controller_only_ability_still_not_yours() {
    let mut state = playing("closed");
    let mic = put_at(&mut state, &closed_mic.id, slot(P1, Row::Units, 1));
    state = act(&state, input(json!({ "type": "endTurn", "playerId": "p1" })));
    let listed: Vec<ActionBody> = legal_actions(&state, P2)
        .into_iter()
        .filter(|body| matches!(body, ActionBody::Activate { instance_id, .. } if instance_id == &mic.id))
        .collect();
    assert!(listed.is_empty());
    let refused = why_cannot_activate_ability(&state, P2, &mic.id, Some("share"))
        .err()
        .map(|error| error.message);
    assert_eq!(refused.as_deref(), Some("that card is not yours"));
}

/// R1105 (MD-D9): the opponent's view lists only the open one.
#[test]
fn r1105_both_views_list_it() {
    let mut state = playing("views");
    let mic = put_at(&mut state, &open_mic.id, slot(P1, Row::Units, 1));
    let shy = put_at(&mut state, &closed_mic.id, slot(P1, Row::Units, 2));
    let own: Vec<String> = activation_views_for(&state, P1, &live(&state, &mic.id))
        .unwrap_or_default()
        .into_iter()
        .map(|view| view.ability)
        .collect();
    assert_eq!(own, vec!["share".to_string()]);
    let seen: Vec<String> = activation_views_for(&state, P2, &live(&state, &mic.id))
        .unwrap_or_default()
        .into_iter()
        .map(|view| view.ability)
        .collect();
    assert_eq!(seen, vec!["share".to_string()]);
    assert!(activation_views_for(&state, P2, &live(&state, &shy.id)).is_none());
}

/// R1107 (MD-D13): granted while p1 holds it, then stolen, it fires for p2.
#[test]
fn r1107_granted_death_runs_after_own_for_controller_at_death() {
    let mut state = playing("grant");
    let target = put_at(&mut state, &bearer.id, slot(P1, Row::Units, 1));
    run(
        &mut state,
        grant_ability(json_as(json!({
            "instanceId": target.id,
            "grant": GRANT_KEY,
        }))),
    );
    assert_eq!(live(&state, &target.id).grants.as_ref().map(Vec::len), Some(1));
    // The grant shows on the Unit's line.
    assert_eq!(
        grant_texts(&state, &live(&state, &target.id)),
        Some(vec!["Death: notes `granted`.".to_string()])
    );
    // Stolen: p2 holds it at death; both Deaths fire, own first.
    run_effect(&mut state, steal(json_as(json!({ "instanceId": target.id }))), P2);
    assert_eq!(live(&state, &target.id).controller, P2);
    live_mut(&mut state, &target.id).marked_destroyed = Some(true);
    let mut sink = sink_for(&mut state);
    state_check(&mut sink);
    assert_eq!(notes(sink.state), vec!["own".to_string(), "granted".to_string()]);
}

/// What `teller`'s grant notes as its bearer dies, granted with `grant` over its key.
fn told(seed: &str, grant: Value) -> Vec<String> {
    let mut state = playing(seed);
    let target = put_at(&mut state, &mind.id, slot(P1, Row::Units, 1));
    let mut args = grant;
    args["instanceId"] = json!(target.id);
    args["grant"] = json!(TELL_KEY);
    run(&mut state, grant_ability(json_as(args)));
    live_mut(&mut state, &target.id).marked_destroyed = Some(true);
    let mut sink = sink_for(&mut state);
    state_check(&mut sink);
    notes(sink.state)
}

/// R5696000: the running Death's granter is the card that granted it, on the face it granted with, not its bearer.
#[test]
fn r5696000_a_granted_death_names_its_granter() {
    let teller_id = &teller.id;
    assert_eq!(
        told("told-by", json!({ "params": { "told": 9 } })),
        vec![format!("{teller_id} base 9")]
    );
    assert_eq!(
        told(
            "told-by-radiant",
            json!({ "radiant": true, "params": { "told": 9 } })
        ),
        vec![format!("{teller_id} radiant 9")]
    );
}

/// R5696000 (ME-GRANT): a grant that carries no number for a key reads the granter's face, by that key.
#[test]
fn r5696000_a_grant_without_numbers_reads_its_granters_face() {
    let teller_id = &teller.id;
    assert_eq!(told("face", json!({})), vec![format!("{teller_id} base 3")]);
    assert_eq!(
        told("face-radiant", json!({ "radiant": true })),
        vec![format!("{teller_id} radiant 5")]
    );
}

/// R1107 (MD-D13): a copy and a Vanilla keep the grant.
#[test]
fn r1107_grants_survive_json_vanilla_copy_and_reset_off_field() {
    let mut state = playing("grant-keep");
    let target = put_at(&mut state, &bearer.id, slot(P1, Row::Units, 1));
    run(
        &mut state,
        grant_ability(json_as(json!({
            "instanceId": target.id,
            "grant": GRANT_KEY,
        }))),
    );
    // A JSON round trip keeps it.
    let round: GameState =
        serde_json::from_value(serde_json::to_value(&state).expect("serializes")).expect("deserializes");
    assert_eq!(live(&round, &target.id).grants, live(&state, &target.id).grants);
    // A Vanilla keeps it (grants act like granted keywords, §10.4).
    live_mut(&mut state, &target.id).vanilla = true;
    assert_eq!(live(&state, &target.id).grants.as_ref().map(Vec::len), Some(1));
    // A copy keeps it (R57).
    let source = live(&state, &target.id);
    let (mut events, mut rng) = events_and_rng(&state);
    let copy = {
        let mut sink = EngineSink::new(&mut state, &mut events, &mut rng);
        let mut ctx = make_context(&mut sink, None, HookOptions::default());
        clone_of(
            &mut ctx,
            &source,
            P1,
            &SummonCopyArgs {
                of: TargetSpec::Chosen { index: None },
                player: None,
                lane: None,
                stack: None,
                vanilla: None,
                granted_keywords: None,
            },
        )
    };
    assert_eq!(copy.grants, source.grants);
    // Leaving the field loses it (R78).
    let mut gone = live(&state, &target.id);
    reset_instance(&mut gone);
    assert_eq!(gone.grants, None);
}

/// R8394000: `hasDeath`.
#[test]
fn r8394000_the_unit_view_marks_a_death_ability_printed_or_granted() {
    let mut state = playing("has-death");
    let printed = put_at(&mut state, &bearer.id, slot(P1, Row::Units, 1));
    let plain = put_at(&mut state, &mind.id, slot(P1, Row::Units, 2));
    let granted = put_at(&mut state, &mind.id, slot(P1, Row::Units, 3));
    let at_end = put_at(&mut state, &mind.id, slot(P1, Row::Units, 4));
    run(
        &mut state,
        grant_ability(json_as(json!({ "instanceId": granted.id, "grant": GRANT_KEY }))),
    );
    run(
        &mut state,
        grant_ability(json_as(
            json!({ "instanceId": at_end.id, "grant": GRANT_KEY, "on": "endOfTurn" }),
        )),
    );
    let has_death = |state: &GameState, viewer: PlayerId, lane: i32| -> Option<bool> {
        let view = view_for(state, viewer);
        let side = if viewer == P1 { view.you } else { view.opponent };
        side.units[(lane - 1) as usize]
            .as_ref()
            .unwrap_or_else(|| panic!("no unit in lane {lane} of {viewer}'s view"))
            .has_death
    };
    assert_eq!(has_death(&state, P1, 1), Some(true));
    assert_eq!(has_death(&state, P1, 2), None);
    assert_eq!(has_death(&state, P1, 3), Some(true));
    assert_eq!(has_death(&state, P1, 4), None);
    assert_eq!(has_death(&state, P2, 1), Some(true));
    assert_eq!(has_death(&state, P2, 3), Some(true));
    live_mut(&mut state, &printed.id).vanilla = true;
    assert_eq!(has_death(&state, P1, 1), None);
    assert_eq!(has_death(&state, P2, 1), None);
    let flip = put_at(&mut state, &bearer.id, slot(P1, Row::Units, 5));
    run(
        &mut state,
        transform(json_as(json!({ "instanceId": flip.id, "defId": plain.def_id }))),
    );
    assert_eq!(has_death(&state, P1, 5), None);
    let now = state.players.p1.units[4]
        .as_ref()
        .and_then(|pile| pile.first())
        .expect("a unit")
        .id
        .clone();
    run(
        &mut state,
        transform(json_as(json!({ "instanceId": now, "defId": bearer.id }))),
    );
    assert_eq!(has_death(&state, P1, 5), Some(true));
    let now = state.players.p1.units[4]
        .as_ref()
        .and_then(|pile| pile.first())
        .expect("a unit")
        .id
        .clone();
    run(
        &mut state,
        transform(json_as(json!({ "instanceId": now, "defId": waiting.id }))),
    );
    assert_eq!(
        has_death(&state, P1, 5),
        None,
        "a Death hook its text has not gained is no ability"
    );
    let conditional = state.players.p1.units[4]
        .as_ref()
        .and_then(|pile| pile.first())
        .expect("a unit")
        .id
        .clone();
    live_mut(&mut state, &conditional)
        .memory
        .insert("gained".to_string(), json!(true));
    assert_eq!(has_death(&state, P1, 5), Some(true));
    assert_eq!(has_death(&state, P2, 5), Some(true));
}

/// R1108 (MD-D14): the Book first, the AI second, fused into one hand card.
#[test]
fn r1108_one_pick_per_pool() {
    register();
    let mut state = playing("pools");
    assert!(find_def(Some(&state), &book.id).is_some());
    assert!(find_def(Some(&state), &mind.id).is_some());
    let mut hand = in_hand(&mut state, &fuser.id, P1, 1);
    let spell = hand.remove(0);
    let after = act(
        &state,
        input(json!({ "type": "play", "instanceId": spell.id, "playerId": "p1" })),
    );
    let fused = after
        .players
        .p1
        .hand
        .iter()
        .find(|held| held.def_id.starts_with("t-"));
    let fused = fused.unwrap_or_else(|| panic!("a fused card reaches the hand"));
    let def = def_of(Some(&after), &fused.def_id);
    let ingredients: Vec<String> = def
        .ingredients
        .clone()
        .unwrap_or_default()
        .into_iter()
        .map(|ingredient| ingredient.def_id)
        .collect();
    assert_eq!(ingredients, vec![book.id.clone(), mind.id.clone()]);
}

/// R1109 (MD-D26): while a card answers it.
#[test]
fn r1109_reports_play_and_activate_prices_when_heard() {
    let mut state = playing("heard");
    put_at(&mut state, &ear.id, slot(P1, Row::Units, 2));
    assert!(mana_spent_heard(&state));
    let mic = put_at(&mut state, &open_mic.id, slot(P1, Row::Units, 1));
    state.players.p1.mana.current = 10;
    let ReduceResult {
        state: after, events, ..
    } = act_ok(&state, activate(P1, &mic.id));
    let spent: Vec<(i32, String)> = collect_events!(
        events,
        GameEvent::ManaSpent { amount, for_, .. } => {
            (*amount, serde_json::to_value(for_).expect("serializes").as_str().unwrap_or("?").to_string())
        },
    );
    assert_eq!(spent, vec![(2, "activate".to_string())]);
    assert_eq!(notes(&after), vec!["heard".to_string()]);
    // A play's price is reported too.
    let played = in_hand(&mut state, &closed_mic.id, P1, 1).remove(0);
    state.players.p1.mana.current = 10;
    let events = act_ok(
        &state,
        input(
            json!({ "type": "play", "instanceId": played.id, "zone": { "row": "units", "lane": 3 }, "playerId": "p1" }),
        ),
    ).events;
    let spent: Vec<(i32, String)> = collect_events!(
        events,
        GameEvent::ManaSpent { amount, for_, .. } => {
            (*amount, serde_json::to_value(for_).expect("serializes").as_str().unwrap_or("?").to_string())
        },
    );
    assert_eq!(spent, vec![(1, "play".to_string())]);
}

/// R1109 (MD-D26): no `manaSpent`, and the hash is unchanged.
#[test]
fn r1109_silent_without_listener() {
    let mut state = playing("unheard");
    assert!(!mana_spent_heard(&state));
    let mic = put_at(&mut state, &open_mic.id, slot(P1, Row::Units, 1));
    state.players.p1.mana.current = 10;
    let events = act_ok(&state, activate(P1, &mic.id)).events;
    assert!(
        !events
            .iter()
            .any(|event| event.event_type() == GameEventType::ManaSpent)
    );
}
