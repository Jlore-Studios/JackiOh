//! Destroy and Sacrifice (SPEC §6.3, §4.5, R11, R12, R46, R78, R2618000, BUILD M3-T1). Fixture defs
//! register here over the shared catalog (CLAUDE.md, BUILD §0).

use jackioh_engine::effects::damage;
use jackioh_engine::effects::destroy::{destroy, sacrifice};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::catalog::token_def;
use crate::rules::fixtures::combat::indestructible;
use crate::rules::fixtures::harness::{
    Bench, both, events_of_type, ids, live, live_mut, new_game, put, slot,
};

// Fixture cards.

fn unit_def_of(name: &str, index: u32, overrides: Value) -> CardDef {
    let mut def = json!({
        "id": format!("ds-{name}"),
        "index": index.to_string(),
        "name": format!("{name} (destroy)"),
        "set": "Core",
        "type": "Unit",
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": 1,
        "base": { "attack": 2, "health": 2, "keywords": [], "text": name },
        "radiant": { "attack": 4, "health": 4, "keywords": [], "text": format!("{name} radiant") },
    });
    if let Value::Object(fields) = overrides {
        for (key, value) in fields {
            def[key.as_str()] = value;
        }
    }
    json_as(def)
}

/// A 2/2 whose Death pings the enemy hero, so "counts as a death" shows.
fn dier() -> CardDef {
    unit_def_of("dier", 751, json!({}))
}

/// Indestructible with a Death: Sacrifice bypasses the ward, so the ping lands.
fn warded_dier() -> CardDef {
    unit_def_of(
        "warded-dier",
        752,
        json!({
            "base": { "attack": 4, "health": 4, "keywords": [{ "kind": "Indestructible" }], "text": "warded" },
            "radiant": { "attack": 8, "health": 8, "keywords": [{ "kind": "Indestructible" }], "text": "warded" },
        }),
    )
}

/// #22-style: its Death reads what it remembered on the field (R78).
fn rememberer() -> CardDef {
    unit_def_of("rememberer", 753, json!({}))
}

/// §4.5 step 1: a backrow card is collected only once marked destroyed.
fn field_spell() -> CardDef {
    unit_def_of(
        "field-spell",
        754,
        json!({
            "type": "Field Spell",
            "base": { "keywords": [], "text": "field spell" },
            "radiant": { "keywords": [], "text": "field spell" },
        }),
    )
}

/// A face-down Trap that answers a `summoned` by pinging the enemy hero, so a firing shows (R2618000).
fn watcher() -> CardDef {
    unit_def_of(
        "watcher",
        755,
        json!({
            "type": "Trap",
            "base": { "keywords": [], "text": "watcher" },
            "radiant": { "keywords": [], "text": "watcher" },
        }),
    )
}

fn rush_token() -> CardDef {
    token_def("rush", [Tag::Token])
}

fn defs() -> Vec<CardDef> {
    vec![dier(), warded_dier(), rememberer(), field_spell(), watcher()]
}

fn ping_enemy_hero() -> Script {
    Script {
        death: Some(hook(|_ctx| {
            vec![damage(json_as(
                json!({ "to": { "of": "enemyHero" }, "amount": 3 }),
            ))]
        })),
        ..Script::default()
    }
}

fn scripts() -> IndexMap<String, CardScripts> {
    let mut scripts: IndexMap<String, CardScripts> = IndexMap::new();
    scripts.insert(dier().id, both(ping_enemy_hero()));
    scripts.insert(warded_dier().id, both(ping_enemy_hero()));
    scripts.insert(
        rememberer().id,
        both(Script {
            death: Some(hook(|ctx| {
                let amount = ctx
                    .self_
                    .as_ref()
                    .and_then(|card| card.memory.get("meal"))
                    .and_then(Value::as_i64);
                match amount {
                    Some(amount) => vec![damage(json_as(
                        json!({ "to": { "of": "enemyHero" }, "amount": amount }),
                    ))],
                    None => vec![],
                }
            })),
            ..Script::default()
        }),
    );
    scripts.insert(
        watcher().id,
        both(Script {
            triggers: vec![TriggerDef::new(
                "ds-watcher",
                &[GameEventType::Summoned],
                |_ctx, _event| {
                    vec![damage(json_as(
                        json!({ "to": { "of": "enemyHero" }, "amount": 3 }),
                    ))]
                },
            )],
            ..Script::default()
        }),
    );
    scripts
}

fn game(seed: &str) -> GameState {
    let mut state = new_game(seed, None);
    let mut catalog = registered_catalog().clone();
    for def in defs() {
        catalog.insert(def.id.clone(), def);
    }
    register_catalog(catalog);
    let mut registry = registered_scripts().clone();
    registry.extend(scripts());
    register_scripts(registry);
    state.turn = 3;
    state
}

fn default_game() -> GameState {
    game("effects-destroy")
}

#[derive(Default)]
struct RunOptions {
    controller: Option<PlayerId>,
    self_: Option<CardInstance>,
}

/// `effect` run on the bench's sink, so an effect and then `check` share events; the state is lent to
/// each call, readable in between.
fn apply(
    runner: &mut Bench,
    state: &mut GameState,
    effect: Effect,
    target: Option<&CardInstance>,
    options: RunOptions,
) {
    let targets: Vec<Selection> = match target {
        None => vec![],
        Some(target) => vec![Selection::Instance {
            instance_id: target.id.clone(),
        }],
    };
    {
        let mut sink = runner.sink(state);
        let mut ctx = make_context(
            &mut sink,
            options.self_.as_ref(),
            HookOptions {
                controller: Some(options.controller.unwrap_or(PlayerId::P1)),
                targets: Some(targets),
                ..Default::default()
            },
        );
        (effect.apply)(&mut ctx);
    }
    state.rng_cursor = runner.rng.cursor();
}

fn check(runner: &mut Bench, state: &mut GameState) {
    let mut sink = runner.sink(state);
    state_check(&mut sink);
}

fn chosen() -> Value {
    json!({ "of": "chosen" })
}

fn id_at(state: &GameState, at: ZoneSlot) -> Option<String> {
    card_at(state, at).map(|card| card.id.clone())
}

/// A hand-built `summoned` for `card`, which a Trap watching it wakes (R17).
fn summoned(card: &CardInstance) -> GameEvent {
    json_as(json!({
        "type": "summoned",
        "player": card.controller,
        "instanceId": card.id,
        "defId": card.def_id,
        "row": "units",
        "lane": 1,
    }))
}

fn pluck<T: serde::Serialize>(events: &T, key: &str) -> Vec<Value> {
    match serde_json::to_value(events).expect("events serialize") {
        Value::Array(items) => items
            .into_iter()
            .map(|item| item.get(key).cloned().unwrap_or(Value::Null))
            .collect(),
        other => panic!("expected a list of events, got {other}"),
    }
}

// destroy

mod destroy_m3_t1 {
    use super::*;

    #[test]
    fn marks_the_card_and_leaves_it_on_the_field_until_the_state_check_moves_it() {
        let mut state = default_game();
        let victim = put(
            &mut state,
            &dier().id,
            slot(PlayerId::P1, Row::Units, 2),
            json!({}),
        );
        let mut run = Bench::new(&state);

        apply(
            &mut run,
            &mut state,
            destroy(json_as(json!({ "target": chosen() }))),
            Some(&victim),
            RunOptions::default(),
        );

        assert_eq!(live(&state, &victim.id).marked_destroyed, Some(true));
        assert_eq!(
            id_at(&state, slot(PlayerId::P1, Row::Units, 2)),
            Some(victim.id.clone())
        );
        assert_eq!(run.events, Vec::<GameEvent>::new());

        check(&mut run, &mut state);

        assert_eq!(id_at(&state, slot(PlayerId::P1, Row::Units, 2)), None);
        assert_eq!(
            ids(&state.players[PlayerId::P1].graveyard),
            vec![victim.id.clone()]
        );
        assert_eq!(
            pluck(
                &events_of_type(&run.events, GameEventType::Destroyed),
                "instanceId"
            ),
            vec![json!(victim.id)]
        );
        assert_eq!(
            pluck(
                &events_of_type(&run.events, GameEventType::EnteredGraveyard),
                "instanceId"
            ),
            vec![json!(victim.id)]
        );
    }

    /// R59.
    #[test]
    fn r59_two_cards_marked_by_one_effect_die_in_the_same_state_check() {
        let mut state = default_game();
        let first = put(&mut state, "fx-1", slot(PlayerId::P1, Row::Units, 1), json!({}));
        let second = put(&mut state, "fx-2", slot(PlayerId::P2, Row::Units, 1), json!({}));
        let mut run = Bench::new(&state);

        apply(
            &mut run,
            &mut state,
            destroy(json_as(json!({ "target": chosen() }))),
            Some(&first),
            RunOptions::default(),
        );
        apply(
            &mut run,
            &mut state,
            destroy(json_as(json!({ "target": chosen() }))),
            Some(&second),
            RunOptions::default(),
        );
        check(&mut run, &mut state);

        assert_eq!(
            pluck(
                &events_of_type(&run.events, GameEventType::Destroyed),
                "instanceId"
            ),
            vec![json!(first.id), json!(second.id)]
        );
        assert_eq!(state.players[PlayerId::P1].graveyard.len(), 1);
        assert_eq!(state.players[PlayerId::P2].graveyard.len(), 1);
    }

    #[test]
    fn r46_an_indestructible_unit_ignores_a_destroy_mark_and_stays_on_the_field() {
        let mut state = default_game();
        let warded = put(
            &mut state,
            &indestructible.id,
            slot(PlayerId::P1, Row::Units, 1),
            json!({}),
        );
        live_mut(&mut state, &warded.id).position = Some(Position::Def);
        let mut run = Bench::new(&state);

        apply(
            &mut run,
            &mut state,
            destroy(json_as(json!({ "target": chosen() }))),
            Some(&warded),
            RunOptions::default(),
        );
        check(&mut run, &mut state);

        assert_eq!(
            id_at(&state, slot(PlayerId::P1, Row::Units, 1)),
            Some(warded.id.clone())
        );
        assert_eq!(live(&state, &warded.id).marked_destroyed, Some(false));
        assert_eq!(live(&state, &warded.id).position, Some(Position::Atk));
        assert_eq!(state.players[PlayerId::P1].graveyard.len(), 0);
    }

    #[test]
    fn marks_a_backrow_card_which_the_state_check_collects_too() {
        let mut state = default_game();
        let card = put(
            &mut state,
            &field_spell().id,
            slot(PlayerId::P1, Row::Backrow, 3),
            json!({}),
        );
        let mut run = Bench::new(&state);

        apply(
            &mut run,
            &mut state,
            destroy(json_as(json!({ "target": chosen() }))),
            Some(&card),
            RunOptions::default(),
        );
        check(&mut run, &mut state);

        assert_eq!(id_at(&state, slot(PlayerId::P1, Row::Backrow, 3)), None);
        assert_eq!(ids(&state.players[PlayerId::P1].graveyard), vec![card.id.clone()]);
    }

    #[test]
    fn r2618000_a_stolen_unit_destroyed_goes_to_its_controller_s_graveyard_as_theirs() {
        let mut state = default_game();
        let mut theirs = new_instance(
            &mut state,
            "fx-4",
            PlayerId::P2,
            Zone::Hand { player: PlayerId::P2 },
        );
        assert!(place_on_field(
            &mut state,
            &mut theirs,
            slot(PlayerId::P1, Row::Units, 1),
            Default::default()
        ));
        let theirs = live(&state, &theirs.id).clone();
        let mut run = Bench::new(&state);

        apply(
            &mut run,
            &mut state,
            destroy(json_as(json!({ "target": chosen() }))),
            Some(&theirs),
            RunOptions::default(),
        );
        check(&mut run, &mut state);

        // It died on p1's side: p1's graveyard, as p1's own, both events saying so.
        assert_eq!(
            ids(&state.players[PlayerId::P1].graveyard),
            vec![theirs.id.clone()]
        );
        assert_eq!(state.players[PlayerId::P2].graveyard.len(), 0);
        let buried = &state.players[PlayerId::P1].graveyard[0];
        assert_eq!((buried.owner, buried.controller), (PlayerId::P1, PlayerId::P1));
        assert_eq!(
            serde_json::to_value(events_of_type(&run.events, GameEventType::Destroyed)).expect("serializes")
                [0]["owner"],
            json!("p1")
        );
        assert_eq!(
            serde_json::to_value(events_of_type(&run.events, GameEventType::EnteredGraveyard))
                .expect("serializes")[0]["owner"],
            json!("p1")
        );
    }

    #[test]
    fn r2618000_a_stolen_backrow_card_destroyed_goes_to_its_controller_s_graveyard() {
        let mut state = default_game();
        let mut theirs = new_instance(
            &mut state,
            &field_spell().id,
            PlayerId::P2,
            Zone::Hand { player: PlayerId::P2 },
        );
        assert!(place_on_field(
            &mut state,
            &mut theirs,
            slot(PlayerId::P1, Row::Backrow, 2),
            Default::default()
        ));
        let theirs = live(&state, &theirs.id).clone();
        let mut run = Bench::new(&state);

        apply(
            &mut run,
            &mut state,
            destroy(json_as(json!({ "target": chosen() }))),
            Some(&theirs),
            RunOptions::default(),
        );
        check(&mut run, &mut state);

        assert_eq!(id_at(&state, slot(PlayerId::P1, Row::Backrow, 2)), None);
        assert_eq!(
            ids(&state.players[PlayerId::P1].graveyard),
            vec![theirs.id.clone()]
        );
        assert_eq!(state.players[PlayerId::P1].graveyard[0].owner, PlayerId::P1);
        assert_eq!(state.players[PlayerId::P2].graveyard.len(), 0);
    }

    #[test]
    fn r2618000_a_stolen_trap_that_fires_goes_to_its_controller_s_graveyard_as_theirs() {
        let mut state = default_game();
        // p2's Trap, face-down on p1's backrow as a steal, a swap or a rotation leaves it (R33).
        let mut theirs = new_instance(
            &mut state,
            &watcher().id,
            PlayerId::P2,
            Zone::Hand { player: PlayerId::P2 },
        );
        assert!(place_on_field(
            &mut state,
            &mut theirs,
            slot(PlayerId::P1, Row::Backrow, 2),
            Default::default()
        ));
        let theirs = live(&state, &theirs.id).clone();
        assert_eq!((theirs.owner, theirs.controller), (PlayerId::P2, PlayerId::P1));
        // The unit whose arrival wakes it.
        let arrival = put(&mut state, "fx-1", slot(PlayerId::P2, Row::Units, 1), json!({}));
        let p2_health = state.players[PlayerId::P2].hero.health;
        let mut run = Bench::new(&state);
        run.events.push(summoned(&arrival));

        settle(&mut run.sink(&mut state), SettleOptions::default());

        // It fired once, answering for p1 (R212), and hit p2's hero.
        assert_eq!(
            pluck(
                &events_of_type(&run.events, GameEventType::TrapFired),
                "instanceId"
            ),
            vec![json!(theirs.id)]
        );
        assert_eq!(state.players[PlayerId::P2].hero.health, p2_health - 3);
        // Spent: its zone is empty, and it is in p1's graveyard as p1's own card; p2's holds nothing.
        assert_eq!(id_at(&state, slot(PlayerId::P1, Row::Backrow, 2)), None);
        assert_eq!(
            ids(&state.players[PlayerId::P1].graveyard),
            vec![theirs.id.clone()]
        );
        let buried = &state.players[PlayerId::P1].graveyard[0];
        assert_eq!((buried.owner, buried.controller), (PlayerId::P1, PlayerId::P1));
        assert_eq!(state.players[PlayerId::P2].graveyard.len(), 0);
        // The event names p1.
        let landed = events_of_type(&run.events, GameEventType::EnteredGraveyard);
        assert_eq!(pluck(&landed, "instanceId"), vec![json!(theirs.id)]);
        assert_eq!(pluck(&landed, "owner"), vec![json!("p1")]);
    }

    #[test]
    fn r11_a_destroyed_unit_token_vanishes_and_reaches_no_graveyard() {
        let mut state = default_game();
        let token = put(
            &mut state,
            &rush_token().id,
            slot(PlayerId::P1, Row::Units, 1),
            json!({}),
        );
        let mut run = Bench::new(&state);

        apply(
            &mut run,
            &mut state,
            destroy(json_as(json!({ "target": chosen() }))),
            Some(&token),
            RunOptions::default(),
        );
        check(&mut run, &mut state);

        assert_eq!(id_at(&state, slot(PlayerId::P1, Row::Units, 1)), None);
        assert_eq!(state.players[PlayerId::P1].graveyard.len(), 0);
        assert!(events_of_type(&run.events, GameEventType::EnteredGraveyard).is_empty());
    }

    #[test]
    fn marks_nothing_for_a_card_that_is_not_on_the_field() {
        let mut state = default_game();
        let card = new_instance(
            &mut state,
            "fx-1",
            PlayerId::P1,
            Zone::Hand { player: PlayerId::P1 },
        );
        state.players[PlayerId::P1].hand.push(card.clone());
        let mut run = Bench::new(&state);

        apply(
            &mut run,
            &mut state,
            destroy(json_as(json!({ "target": chosen() }))),
            Some(&card),
            RunOptions::default(),
        );
        check(&mut run, &mut state);

        assert_eq!(live(&state, &card.id).marked_destroyed, None);
        assert_eq!(ids(&state.players[PlayerId::P1].hand), vec![card.id.clone()]);
    }
}

// sacrifice

mod sacrifice_m3_t1 {
    use super::*;

    #[test]
    fn moves_your_own_unit_from_the_field_to_the_graveyard_at_once_with_no_state_check() {
        let mut state = default_game();
        let victim = put(&mut state, "fx-1", slot(PlayerId::P1, Row::Units, 2), json!({}));
        let mut run = Bench::new(&state);

        apply(
            &mut run,
            &mut state,
            sacrifice(json_as(json!({ "target": chosen() }))),
            Some(&victim),
            RunOptions::default(),
        );

        assert_eq!(id_at(&state, slot(PlayerId::P1, Row::Units, 2)), None);
        assert_eq!(
            ids(&state.players[PlayerId::P1].graveyard),
            vec![victim.id.clone()]
        );
        assert_eq!(
            pluck(
                &events_of_type(&run.events, GameEventType::Destroyed),
                "instanceId"
            ),
            vec![json!(victim.id)]
        );
        assert_eq!(
            pluck(
                &events_of_type(&run.events, GameEventType::EnteredGraveyard),
                "instanceId"
            ),
            vec![json!(victim.id)]
        );
    }

    #[test]
    fn counts_as_a_death_the_destroyed_counter_rises_and_the_death_trigger_fires() {
        let mut state = default_game();
        let victim = put(
            &mut state,
            &dier().id,
            slot(PlayerId::P1, Row::Units, 1),
            json!({}),
        );
        let mut run = Bench::new(&state);

        apply(
            &mut run,
            &mut state,
            sacrifice(json_as(json!({ "target": chosen() }))),
            Some(&victim),
            RunOptions::default(),
        );

        assert_eq!(state.counters.destroyed, 1);
        assert_eq!(state.players[PlayerId::P2].hero.health, HERO_HEALTH - 3);
        assert_eq!(
            pluck(&events_of_type(&run.events, GameEventType::Damage), "amount"),
            vec![json!(3)]
        );
    }

    #[test]
    fn bypasses_indestructible_which_a_destroy_mark_cannot() {
        let mut state = default_game();
        let warded = put(
            &mut state,
            &warded_dier().id,
            slot(PlayerId::P1, Row::Units, 1),
            json!({}),
        );
        let mut run = Bench::new(&state);

        apply(
            &mut run,
            &mut state,
            sacrifice(json_as(json!({ "target": chosen() }))),
            Some(&warded),
            RunOptions::default(),
        );

        assert_eq!(id_at(&state, slot(PlayerId::P1, Row::Units, 1)), None);
        assert_eq!(
            ids(&state.players[PlayerId::P1].graveyard),
            vec![warded.id.clone()]
        );
        assert_eq!(state.players[PlayerId::P2].hero.health, HERO_HEALTH - 3);
    }

    #[test]
    fn r78_the_death_hook_reads_the_card_as_it_was_just_before_it_left_the_field() {
        let mut state = default_game();
        let victim = put(
            &mut state,
            &rememberer().id,
            slot(PlayerId::P1, Row::Units, 1),
            json!({}),
        );
        live_mut(&mut state, &victim.id)
            .memory
            .insert("meal".to_string(), json!(7));
        let victim = live(&state, &victim.id).clone();
        let mut run = Bench::new(&state);

        apply(
            &mut run,
            &mut state,
            sacrifice(json_as(json!({ "target": chosen() }))),
            Some(&victim),
            RunOptions::default(),
        );

        assert_eq!(state.players[PlayerId::P2].hero.health, HERO_HEALTH - 7);
        // R78: the instance is wiped on the way out; the hook read a snapshot.
        assert_eq!(live(&state, &victim.id).memory, IndexMap::<String, Value>::new());
    }

    #[test]
    fn r11_a_sacrificed_unit_token_vanishes_and_enters_no_graveyard() {
        let mut state = default_game();
        let token = put(
            &mut state,
            &rush_token().id,
            slot(PlayerId::P1, Row::Units, 1),
            json!({}),
        );
        let mut run = Bench::new(&state);

        apply(
            &mut run,
            &mut state,
            sacrifice(json_as(json!({ "target": chosen() }))),
            Some(&token),
            RunOptions::default(),
        );

        assert_eq!(id_at(&state, slot(PlayerId::P1, Row::Units, 1)), None);
        assert_eq!(state.players[PlayerId::P1].graveyard.len(), 0);
        assert_eq!(state.players[PlayerId::P1].exile.len(), 0);
        assert_eq!(
            pluck(
                &events_of_type(&run.events, GameEventType::Destroyed),
                "instanceId"
            ),
            vec![json!(token.id)]
        );
        assert!(events_of_type(&run.events, GameEventType::EnteredGraveyard).is_empty());
    }

    #[test]
    fn refuses_an_enemy_unit_unless_a_tribute_allows_it_55() {
        let mut state = default_game();
        let theirs = put(&mut state, "fx-4", slot(PlayerId::P2, Row::Units, 1), json!({}));
        let mut run = Bench::new(&state);

        apply(
            &mut run,
            &mut state,
            sacrifice(json_as(json!({ "target": chosen() }))),
            Some(&theirs),
            RunOptions {
                controller: Some(PlayerId::P1),
                ..Default::default()
            },
        );

        assert_eq!(
            id_at(&state, slot(PlayerId::P2, Row::Units, 1)),
            Some(theirs.id.clone())
        );
        assert_eq!(run.events, Vec::<GameEvent>::new());

        let theirs = live(&state, &theirs.id).clone();
        apply(
            &mut run,
            &mut state,
            sacrifice(json_as(json!({ "target": chosen(), "allowEnemy": true }))),
            Some(&theirs),
            RunOptions {
                controller: Some(PlayerId::P1),
                ..Default::default()
            },
        );

        assert_eq!(id_at(&state, slot(PlayerId::P2, Row::Units, 1)), None);
        assert_eq!(
            ids(&state.players[PlayerId::P2].graveyard),
            vec![theirs.id.clone()]
        );
    }

    #[test]
    fn r2618000_a_sacrificed_stolen_unit_goes_to_its_controller_s_graveyard_as_theirs() {
        let mut state = default_game();
        let mut theirs = new_instance(
            &mut state,
            "fx-4",
            PlayerId::P2,
            Zone::Hand { player: PlayerId::P2 },
        );
        assert!(place_on_field(
            &mut state,
            &mut theirs,
            slot(PlayerId::P1, Row::Units, 1),
            Default::default()
        ));
        let theirs = live(&state, &theirs.id).clone();
        let mut run = Bench::new(&state);

        apply(
            &mut run,
            &mut state,
            sacrifice(json_as(json!({ "target": chosen() }))),
            Some(&theirs),
            RunOptions {
                controller: Some(PlayerId::P1),
                ..Default::default()
            },
        );

        assert_eq!(
            ids(&state.players[PlayerId::P1].graveyard),
            vec![theirs.id.clone()]
        );
        assert_eq!(state.players[PlayerId::P1].graveyard[0].owner, PlayerId::P1);
        assert_eq!(state.players[PlayerId::P2].graveyard.len(), 0);
    }

    #[test]
    fn does_nothing_for_a_card_that_is_not_on_the_field() {
        let mut state = default_game();
        let card = new_instance(
            &mut state,
            &dier().id,
            PlayerId::P1,
            Zone::Hand { player: PlayerId::P1 },
        );
        state.players[PlayerId::P1].hand.push(card.clone());
        let mut run = Bench::new(&state);

        apply(
            &mut run,
            &mut state,
            sacrifice(json_as(json!({ "target": chosen() }))),
            Some(&card),
            RunOptions::default(),
        );

        assert_eq!(ids(&state.players[PlayerId::P1].hand), vec![card.id.clone()]);
        assert_eq!(state.counters.destroyed, 0);
        assert_eq!(run.events, Vec::<GameEvent>::new());
    }
}

// R2618000: where a card its owner does not hold lands after death.

mod r2618000_landings {
    use super::*;
    use jackioh_engine::zones::{OffFieldZone, move_to_zone};

    #[test]
    fn r2618000_a_card_leaving_a_player_s_resolving_zone_lands_in_that_player_s_graveyard_as_theirs() {
        let mut state = default_game();
        let mut card = new_instance(
            &mut state,
            &dier().id,
            PlayerId::P2,
            Zone::Resolving { player: PlayerId::P1 },
        );
        // p1 casts it: a cast of an existing card makes its caster controller (R453).
        card.controller = PlayerId::P1;
        state.players[PlayerId::P1].resolving.push(card.clone());

        move_to_zone(&mut state, &mut card, OffFieldZone::Graveyard, Default::default());

        assert!(state.players[PlayerId::P1].resolving.is_empty());
        assert_eq!(ids(&state.players[PlayerId::P1].graveyard), vec![card.id.clone()]);
        assert_eq!(state.players[PlayerId::P1].graveyard[0].owner, PlayerId::P1);
        assert_eq!(state.players[PlayerId::P2].graveyard.len(), 0);
    }

    #[test]
    fn r2618000_a_stolen_unit_exiled_from_the_field_still_goes_to_its_owner_s_exile() {
        let mut state = default_game();
        let mut theirs = new_instance(
            &mut state,
            "fx-4",
            PlayerId::P2,
            Zone::Hand { player: PlayerId::P2 },
        );
        assert!(place_on_field(
            &mut state,
            &mut theirs,
            slot(PlayerId::P1, Row::Units, 1),
            Default::default()
        ));
        let mut theirs = live(&state, &theirs.id).clone();

        move_to_zone(&mut state, &mut theirs, OffFieldZone::Exile, Default::default());

        assert_eq!(ids(&state.players[PlayerId::P2].exile), vec![theirs.id.clone()]);
        assert_eq!(state.players[PlayerId::P2].exile[0].owner, PlayerId::P2);
        assert_eq!(state.players[PlayerId::P1].exile.len(), 0);
    }
}
