//! R8517000: every event's cause, kept beside it in its action's `applied` entry. R8517001: a view's causes.

use jackioh_engine::config::VIEW_EVENT_LIMIT;
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::harness::{act, act_ok, both, hand_ids, new_game, put_at, slot};

fn def(name: &str, index: u32, type_: &str, extra: Value) -> CardDef {
    let mut literal = json!({
        "id": format!("ec-{name}"),
        "index": index.to_string(),
        "name": format!("{name} (event causes)"),
        "set": "Core",
        "type": type_,
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": 0,
        "base": { "keywords": [], "text": name },
        "radiant": { "keywords": [], "text": name },
    });
    if let (Some(into), Some(from)) = (literal.as_object_mut(), extra.as_object()) {
        for (key, value) in from {
            into.insert(key.clone(), value.clone());
        }
    }
    json_as(literal)
}

/// A Unit whose Cry hits the enemy hero for 1.
fn crier() -> CardDef {
    def(
        "crier",
        85170,
        "Unit",
        json!({
            "base": { "attack": 2, "health": 4, "keywords": [], "text": "crier" },
            "radiant": { "attack": 4, "health": 8, "keywords": [], "text": "crier" },
        }),
    )
}

/// A Unit whose hand trigger hits the enemy hero for 1 whenever a Unit is summoned, from a hidden hand.
fn sneak() -> CardDef {
    def(
        "sneak",
        85171,
        "Unit",
        json!({
            "base": { "attack": 1, "health": 1, "keywords": [], "text": "sneak" },
            "radiant": { "attack": 2, "health": 2, "keywords": [], "text": "sneak" },
        }),
    )
}

fn hit_enemy_hero() -> Effect {
    effects::damage(json_as(json!({ "to": { "of": "enemyHero" }, "amount": 1 })))
}

/// A Unit whose hand trigger destroys every enemy Unit whenever one is summoned, from a hidden hand.
fn assassin() -> CardDef {
    def(
        "assassin",
        85172,
        "Unit",
        json!({
            "base": { "attack": 1, "health": 1, "keywords": [], "text": "assassin" },
            "radiant": { "attack": 2, "health": 2, "keywords": [], "text": "assassin" },
        }),
    )
}

/// A Unit whose Death makes its side attack the enemy hero, then draws a card.
fn provoker() -> CardDef {
    def(
        "provoker",
        85173,
        "Unit",
        json!({
            "base": { "attack": 1, "health": 1, "keywords": [], "text": "provoker" },
            "radiant": { "attack": 2, "health": 2, "keywords": [], "text": "provoker" },
        }),
    )
}

/// A Unit whose Cry destroys every Unit in the enemy's lane 1, a Stack to its bottom.
fn crusher() -> CardDef {
    def(
        "crusher",
        85174,
        "Unit",
        json!({
            "base": { "attack": 1, "health": 1, "keywords": [], "text": "crusher" },
            "radiant": { "attack": 2, "health": 2, "keywords": [], "text": "crusher" },
        }),
    )
}

fn playing(seed: &str) -> GameState {
    let state = new_game(&format!("event-causes-{seed}"), None);
    let mut catalog = registered_catalog().clone();
    for def in [crier(), sneak(), assassin(), provoker(), crusher()] {
        catalog.insert(def.id.clone(), def);
    }
    register_catalog(catalog);
    let mut registry = registered_scripts().clone();
    registry.insert(
        crier().id,
        both(Script {
            cry: Some(hook(|_ctx| vec![hit_enemy_hero()])),
            ..Script::default()
        }),
    );
    registry.insert(
        sneak().id,
        both(Script {
            hand_triggers: vec![TriggerDef::new(
                "ec-sneak",
                &[GameEventType::Summoned],
                |_ctx, _event| vec![hit_enemy_hero()],
            )],
            ..Script::default()
        }),
    );
    registry.insert(
        assassin().id,
        both(Script {
            hand_triggers: vec![TriggerDef::new(
                "ec-assassin",
                &[GameEventType::Summoned],
                |_ctx, _event| vec![effects::destroy_all(json_as(json!({ "side": "enemy" })))],
            )],
            ..Script::default()
        }),
    );
    registry.insert(
        crusher().id,
        both(Script {
            cry: Some(hook(|_ctx| {
                vec![effects::crush(json_as(json!({ "player": "enemy", "lane": 1 })))]
            })),
            ..Script::default()
        }),
    );
    registry.insert(
        provoker().id,
        both(Script {
            death: Some(hook(|_ctx| {
                vec![
                    effects::forced_attacks_on(json_as(
                        json!({ "target": { "of": "enemyHero" }, "attackers": "self" }),
                    )),
                    effects::draw(json_as(json!({ "count": 1 }))),
                ]
            })),
            ..Script::default()
        }),
    );
    register_scripts(registry);
    let mut state = begin_game(&state).state;
    for player in [P1, P2] {
        state = act(
            &state,
            json!({ "type": "mulligan", "keep": hand_ids(&state, player), "playerId": player }),
        );
    }
    state
}

fn newest_causes(state: &GameState) -> Vec<EventCause> {
    let entry = state.applied.last().expect("an action was remembered");
    assert_eq!(entry.causes.len(), entry.events.len(), "one cause per event");
    entry.causes.clone()
}

/// Each parent lies before its child, and each depth is its parent's plus one (0 at a root).
fn assert_tree(causes: &[EventCause]) {
    for (at, cause) in causes.iter().enumerate() {
        match cause.parent {
            Some(parent) => {
                let parent = parent as usize;
                assert!(parent < at, "event {at}'s parent {parent} comes after it");
                assert_eq!(cause.depth, causes[parent].depth + 1, "event {at}'s depth");
            }
            None => assert_eq!(cause.depth, 0, "root {at}'s depth"),
        }
    }
}

fn cause(source: Option<&str>, parent: Option<u32>, depth: u32) -> EventCause {
    EventCause {
        source_id: source.map(str::to_string),
        parent,
        depth,
    }
}

#[test]
fn r8517000_step_events_name_no_source_and_the_hash_is_unmoved() {
    let mut state = playing("steps");
    let card = new_instance(&mut state, &crier().id, P1, Zone::Hand { player: P1 });
    state.players[P1].hand.push(card.clone());
    let played = act_ok(
        &state,
        json!({ "type": "play", "instanceId": card.id, "playerId": "p1", "zone": { "row": "units", "lane": 1 } }),
    );
    let causes = newest_causes(&played.state);
    assert_tree(&causes);
    // The play's `cardPlayed` is a root, the action's own; the Cry's hit hangs under it, the crier's.
    let announced = played
        .events
        .iter()
        .position(
            |event| matches!(event, GameEvent::CardPlayed { instance_id, .. } if *instance_id == card.id),
        )
        .expect("the play is announced");
    assert_eq!(causes[announced], EventCause::default());
    let hit = played
        .events
        .iter()
        .position(
            |event| matches!(event, GameEvent::Damage { source_id: Some(source), .. } if *source == card.id),
        )
        .expect("the Cry hits");
    assert_eq!(causes[hit], cause(Some(&card.id), Some(announced as u32), 1));

    let ended = act_ok(&played.state, json!({ "type": "endTurn", "playerId": "p1" }));
    let causes = newest_causes(&ended.state);
    assert_tree(&causes);
    let mut stages = 0;
    for (event, cause) in ended.events.iter().zip(&causes) {
        if matches!(event, GameEvent::TurnEnded { .. } | GameEvent::TurnStarted { .. }) {
            assert_eq!(cause.source_id, None, "{event:?}");
            stages += 1;
        }
    }
    assert!(stages >= 2, "the turn ended and the next began");

    // No hash and no event's text moves: the causes live beside the events alone.
    let mut uncaused = ended.state.clone();
    for entry in &mut uncaused.applied {
        entry.causes.clear();
    }
    assert_eq!(hash_state(&ended.state), hash_state(&uncaused));
    for event in &ended.events {
        let text = serde_json::to_value(event).unwrap();
        for key in ["cause", "causes", "parent", "depth"] {
            assert!(text.get(key).is_none(), "{key} in {text}");
        }
    }
}

#[test]
fn r8517000_an_uncaused_applied_entry_serializes_as_before() {
    let entry = AppliedAction {
        nonce: "n1".into(),
        events: vec![GameEvent::DrawOffered { player: P1 }],
        causes: Vec::new(),
    };
    assert_eq!(
        serde_json::to_value(&entry).unwrap(),
        json!({ "nonce": "n1", "events": [{ "type": "drawOffered", "player": "p1" }] })
    );
    // An older state's entry reads back with none.
    let read: AppliedAction = serde_json::from_value(json!({ "nonce": "n1", "events": [] })).unwrap();
    assert!(read.causes.is_empty());
    assert_eq!(serde_json::to_value(EventCause::default()).unwrap(), json!({}));
    assert_eq!(
        serde_json::to_value(cause(Some("c7"), Some(2), 1)).unwrap(),
        json!({ "sourceId": "c7", "parent": 2, "depth": 1 })
    );
    let caused = AppliedAction {
        causes: vec![cause(None, None, 0)],
        ..entry
    };
    let text = serde_json::to_value(&caused).unwrap();
    assert_eq!(text["causes"], json!([{}]));
    assert_eq!(serde_json::from_value::<AppliedAction>(text).unwrap(), caused);
}

#[test]
fn r8517001_a_hidden_source_shows_no_cause_to_the_seat_that_cannot_read_it() {
    let mut state = playing("hidden");
    let hidden = new_instance(&mut state, &sneak().id, P2, Zone::Hand { player: P2 });
    state.players[P2].hand.push(hidden.clone());
    let card = new_instance(&mut state, &crier().id, P1, Zone::Hand { player: P1 });
    state.players[P1].hand.push(card.clone());
    let played = act_ok(
        &state,
        json!({ "type": "play", "instanceId": card.id, "playerId": "p1", "zone": { "row": "units", "lane": 1 } }),
    );
    let causes = newest_causes(&played.state);
    assert_tree(&causes);
    let summoned = played
        .events
        .iter()
        .position(|event| matches!(event, GameEvent::Summoned { instance_id, .. } if *instance_id == card.id))
        .expect("the crier is summoned");
    let hit = played
        .events
        .iter()
        .position(|event| matches!(event, GameEvent::Damage { source_id: Some(source), .. } if *source == hidden.id))
        .expect("the hidden hand card's trigger hits");
    assert_eq!(causes[hit].source_id.as_deref(), Some(hidden.id.as_str()));
    assert_eq!(
        causes[hit].parent,
        Some(summoned as u32),
        "the trigger answers the summon"
    );

    // Each view's own place for the hit: the newest action's `damage` on p1's hero.
    let view_hit = |viewer: PlayerId| -> (PlayerView, usize) {
        let view = view_for(&played.state, viewer);
        let at = view
            .events
            .iter()
            .rposition(|event| matches!(event, GameEvent::Damage { target_id, .. } if target_id == "hero-p1"))
            .expect("the hit is in the window");
        (view, at)
    };
    let (mine, at) = view_hit(P2);
    assert_eq!(mine.causes.len(), mine.events.len());
    assert_eq!(mine.causes[at].source_id.as_deref(), Some(hidden.id.as_str()));
    let parent = mine.causes[at].parent.expect("the owner sees the link") as usize;
    assert!(matches!(&mine.events[parent], GameEvent::Summoned { .. }));
    let (theirs, at) = view_hit(P1);
    assert!(
        theirs
            .causes
            .get(at)
            .is_none_or(|cause| *cause == EventCause::default()),
        "{:?}",
        theirs.causes.get(at)
    );
    let text = serde_json::to_string(&theirs).unwrap();
    assert!(!text.contains(&hidden.id), "p1's view names the hidden hand card");
    let monitor = create_invariant_monitor(&played.state);
    let i6: Vec<String> = monitor
        .hidden(&played.state)
        .into_iter()
        .filter(|found| found.starts_with("I6"))
        .collect();
    assert_eq!(i6, Vec::<String>::new());
}

#[test]
fn r8517001_view_causes_line_up_with_events_and_remap_parents_into_the_window() {
    let mut state = playing("window");
    let unit = put_at(&mut state, &crier().id, slot(P1, Row::Units, 1));
    let offer = || GameEvent::DrawOffered { player: P1 };
    // An older action longer than the window, its last event hanging under its first, which falls out.
    let older = VIEW_EVENT_LIMIT + 4;
    let mut older_causes = vec![EventCause::default(); older];
    older_causes[older - 1] = cause(Some(&unit.id), Some(0), 1);
    state.applied.push(AppliedAction {
        nonce: "older".into(),
        events: (0..older).map(|_| offer()).collect(),
        causes: older_causes,
    });
    // The newest: a root, its child and its grandchild, all the public unit's.
    state.applied.push(AppliedAction {
        nonce: "newest".into(),
        events: vec![offer(), offer(), offer()],
        causes: vec![
            EventCause::default(),
            cause(Some(&unit.id), Some(0), 1),
            cause(Some(&unit.id), Some(1), 2),
        ],
    });
    for viewer in [P1, P2] {
        let view = view_for(&state, viewer);
        let len = view.events.len();
        assert_eq!(view.causes.len(), len, "index for index");
        assert!(
            len < older + 3,
            "the window leaves the older action's first event out"
        );
        assert_eq!(view.causes[len - 3], EventCause::default());
        assert_eq!(
            view.causes[len - 2],
            cause(Some(&unit.id), Some((len - 3) as u32), 1)
        );
        assert_eq!(
            view.causes[len - 1],
            cause(Some(&unit.id), Some((len - 2) as u32), 2)
        );
        // A parent before the window goes: the child keeps its source and shows as a root.
        assert_eq!(view.causes[len - 4], cause(Some(&unit.id), None, 0));
    }
    let mut bare = state.clone();
    for entry in &mut bare.applied {
        entry.causes = vec![EventCause::default(); entry.events.len()];
    }
    assert!(view_for(&bare, P1).causes.is_empty());
}

/// The death a hidden hand card's Destroy causes names it to its owner, and nobody at all to the other seat.
#[test]
fn r8519005_a_destroys_death_names_its_card_and_no_hidden_one() {
    let mut state = playing("destroyer");
    let hidden = new_instance(&mut state, &assassin().id, P2, Zone::Hand { player: P2 });
    state.players[P2].hand.push(hidden.clone());
    let card = new_instance(&mut state, &crier().id, P1, Zone::Hand { player: P1 });
    state.players[P1].hand.push(card.clone());
    let played = act_ok(
        &state,
        json!({ "type": "play", "instanceId": card.id, "playerId": "p1", "zone": { "row": "units", "lane": 1 } }),
    );
    let died = |events: &[GameEvent]| {
        events
            .iter()
            .rposition(
                |event| matches!(event, GameEvent::Destroyed { instance_id, .. } if *instance_id == card.id),
            )
            .expect("the crier is destroyed")
    };
    let causes = newest_causes(&played.state);
    assert_tree(&causes);
    let at = died(&played.events);
    assert_eq!(causes[at].source_id.as_deref(), Some(hidden.id.as_str()));
    let summoned = causes[at].parent.expect("it answers the summon") as usize;
    assert!(matches!(&played.events[summoned], GameEvent::Summoned { .. }));

    let mine = view_for(&played.state, P2);
    assert_eq!(
        mine.causes[died(&mine.events)].source_id.as_deref(),
        Some(hidden.id.as_str())
    );
    let theirs = view_for(&played.state, P1);
    let shown = theirs.causes.get(died(&theirs.events));
    assert!(
        shown.is_none_or(|cause| *cause == EventCause::default()),
        "{shown:?}"
    );
}

/// What a Death forces is that card's doing, not its killer's: the attack its side makes, the fatigue of its
/// draw. A player's own attack is no card's.
#[test]
fn r8519005_a_forced_attack_and_a_draws_fatigue_name_the_card_that_did_it() {
    let mut state = playing("provoker");
    state.players[P1].library.clear();
    let doomed = put_at(&mut state, &provoker().id, slot(P1, Row::Units, 1));
    let ally = put_at(&mut state, &crier().id, slot(P1, Row::Units, 2));
    let wall = put_at(&mut state, &crier().id, slot(P2, Row::Units, 1));
    let fought = act_ok(
        &state,
        json!({ "type": "attack", "attackerId": doomed.id, "targetId": wall.id, "playerId": "p1" }),
    );
    let causes = newest_causes(&fought.state);
    assert_tree(&causes);
    let find = |matching: &dyn Fn(&GameEvent) -> bool| {
        fought
            .events
            .iter()
            .position(matching)
            .expect("the event is there")
    };
    let declared_by = |id: &str| {
        find(&|event| matches!(event, GameEvent::AttackDeclared { attacker_id, .. } if attacker_id == id))
    };
    assert_eq!(
        causes[declared_by(&doomed.id)],
        EventCause::default(),
        "the player's own attack"
    );
    let died =
        find(&|event| matches!(event, GameEvent::Destroyed { instance_id, .. } if *instance_id == doomed.id));
    let forced = declared_by(&ally.id);
    let depth = causes[died].depth + 1;
    assert_eq!(causes[forced], cause(Some(&doomed.id), Some(died as u32), depth));
    let hit = find(
        &|event| matches!(event, GameEvent::Damage { source_id: Some(source), combat: true, .. } if *source == ally.id),
    );
    assert_eq!(causes[hit], cause(None, Some(forced as u32), depth + 1));
    let fatigue = find(
        &|event| matches!(event, GameEvent::Damage { source_id: None, target_id, .. } if target_id == "hero-p1"),
    );
    assert_eq!(causes[fatigue], cause(Some(&doomed.id), Some(died as u32), depth));
}

/// A card a Destroy marked under a Stack dies once it is on top, still by the card that marked it.
#[test]
fn r8519005_a_destroyed_stack_names_its_destroyer_to_the_bottom() {
    let mut state = playing("crusher");
    let top = put_at(&mut state, &crier().id, slot(P2, Row::Units, 1));
    let mut under = new_instance(&mut state, &crier().id, P2, Zone::Hand { player: P2 });
    under.zone = top.zone.clone();
    state.players[P2].units[0]
        .as_mut()
        .expect("lane 1 is held")
        .push(under.clone());
    let card = new_instance(&mut state, &crusher().id, P1, Zone::Hand { player: P1 });
    state.players[P1].hand.push(card.clone());
    let played = act_ok(
        &state,
        json!({ "type": "play", "instanceId": card.id, "playerId": "p1", "zone": { "row": "units", "lane": 1 } }),
    );
    let causes = newest_causes(&played.state);
    for dead in [&top.id, &under.id] {
        let died = played
            .events
            .iter()
            .position(
                |event| matches!(event, GameEvent::Destroyed { instance_id, .. } if instance_id == dead),
            )
            .expect("the whole pile falls");
        assert_eq!(
            causes[died].source_id.as_deref(),
            Some(card.id.as_str()),
            "{dead}"
        );
    }
}
