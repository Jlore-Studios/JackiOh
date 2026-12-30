//! Cards buried under a Stack pile, and what Reborn brings back (SPEC §3.2, §4.5, §6.2, §7, R13, R175).
//! Paths and testkit: docs/v0.3.0/SURFACE.md §4.1, §8.
//!  - §3.2, R13: a card dormant under a Stack is not on the field, so §4.5's check never collects it
//!    there; the top shields it, and it is judged when it resumes on top.
//!  - R175: a token summoned X/X comes back through Reborn with that X/X, its printed face (§7), at
//!    1 health, not as a printed 0/0 that dies again.
//!  - R212, R119: a card that resumes as its pile's top did not see what happened while dormant (§3.2,
//!    R153), so it answers neither the death that uncovered it nor the play resolving when it resumed.
//!    Kept against the one removal that uncovered it.

use jackioh_engine::collect_events;
use jackioh_engine::effects;
use jackioh_engine::testkit::*;

const VANILLA: &str = "core-008";
const HIT_JOB: &str = "core-016";
const MANA_FOR_FIENDER_AND_HIT_JOB: i32 = 5;
const BIG_FELINOR: &str = "core-043";
const RUSH_TOKEN_FARM: &str = "core-058";
const FIENDER: &str = "core-092";
const RUSH_TOKEN: &str = "core-t-rush";
const BREAD: &str = "core-t-bread";
const LIBRARY: [&str; 6] = [VANILLA, VANILLA, VANILLA, VANILLA, VANILLA, VANILLA];

use super::{register_fixture_script, scenario};

fn unit_id(g: &Scenario, player: PlayerId, lane: i32) -> Option<String> {
    g.unit(player, lane).map(|card| card.id.clone())
}

fn destroyed_ids(g: &Scenario) -> Vec<String> {
    collect_events!(g.events(), GameEvent::Destroyed { instance_id, .. } => instance_id.clone())
}

fn hits_from(events: &[GameEvent], source: &str) -> Vec<GameEvent> {
    events
        .iter()
        .filter(|event| matches!(event, GameEvent::Damage { source_id: Some(id), .. } if id == source))
        .cloned()
        .collect()
}

fn events_json(events: &[GameEvent]) -> String {
    serde_json::to_string(events).expect("events serialize")
}

fn fixture_def(id: &str, type_: CardType, face: Value) -> CardDef {
    json_as(json!({
        "id": id,
        "index": id,
        "name": id,
        "set": "Core",
        "type": type_,
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": 0,
        "base": face.clone(),
        "radiant": face,
    }))
}

fn place_on_p1_side(g: &mut Scenario, id: &str, lane: i32) -> CardInstance {
    let mut card = new_instance(g.state_mut(), id, PlayerId::P1, Zone::Hand { player: PlayerId::P1 });
    if !place_on_field(
        g.state_mut(),
        &mut card,
        ZoneSlot { player: PlayerId::P1, row: Row::Units, lane },
        Default::default(),
    ) {
        panic!("could not place the watcher");
    }
    let live = find_instance_mut(g.state_mut(), &card.id).expect("the placed watcher");
    live.summoned_turn = Some(0);
    live.clone()
}

mod r13_the_state_check_never_reaches_under_a_stack_pile {
    use super::*;

    #[test]
    fn r13_a_damaged_rush_token_that_radiant_rush_token_farm_keeps_alive_survives_being_buried_under_a_stack_and_resumes_when_the_top_leaves_3_2()
     {
        let mut g = scenario(json!({
            "p1": {
                "hand": [FIENDER, HIT_JOB],
                "mana": MANA_FOR_FIENDER_AND_HIT_JOB,
                "field": [{ "def": RUSH_TOKEN, "lane": 1, "damage": 4 }],
                "backrow": [{ "def": RUSH_TOKEN_FARM, "lane": 1, "radiant": true }],
                "library": LIBRARY,
            },
            "p2": { "hand": [VANILLA], "library": LIBRARY },
        }));
        let token = g.unit_at(PlayerId::P1, 1);
        g.expect_stats(&token.id, json!({ "attack": 6, "maxHealth": 6, "health": 2 }));

        g.play(FIENDER, json!({ "zone": 1 }));
        let fiender = g.unit_at(PlayerId::P1, 1);
        assert_eq!(fiender.def_id, FIENDER);
        assert!(!destroyed_ids(&g).contains(&token.id));
        g.expect_in_zone(&token.id, "field");

        g.play(HIT_JOB, json!({ "targets": pick::instance(&fiender) }));
        assert_eq!(unit_id(&g, PlayerId::P1, 1), Some(token.id.clone()));
        g.expect_stats(&token.id, json!({ "attack": 6, "maxHealth": 6, "health": 2 }));
    }

    #[test]
    fn r13_a_felinor_fiender_buried_under_a_second_fiender_is_not_killed_under_the_pile_when_the_felinor_feeding_it_dies_10_4_layer_2()
     {
        let mut g = scenario(json!({
            "p1": {
                "hand": [FIENDER, HIT_JOB],
                "mana": MANA_FOR_FIENDER_AND_HIT_JOB,
                "field": [{ "def": FIENDER, "lane": 1, "damage": 10 }, { "def": BIG_FELINOR, "lane": 2 }],
                "library": LIBRARY,
            },
            "p2": { "hand": [VANILLA], "library": LIBRARY },
        }));
        let buried = g.unit_at(PlayerId::P1, 1);
        let felinor = g.unit_at(PlayerId::P1, 2);
        g.expect_stats(&buried.id, json!({ "attack": 8, "maxHealth": 17, "health": 7 }));

        g.play(FIENDER, json!({ "zone": 1 }));
        assert_ne!(unit_id(&g, PlayerId::P1, 1), Some(buried.id.clone()));

        g.play(HIT_JOB, json!({ "targets": pick::instance(&felinor) }));
        g.expect_in_zone(&felinor.id, "graveyard");
        assert!(!destroyed_ids(&g).contains(&buried.id));
        g.expect_in_zone(&buried.id, "field");
    }

    #[test]
    fn r13_r47_r175_a_dormant_felinor_fiender_with_reborn_that_a_felinor_s_death_leaves_at_0_never_comes_back_on_top_of_the_card_acting_in_its_zone_3_2()
     {
        let mut g = scenario(json!({
            "p1": {
                "hand": [HIT_JOB, VANILLA],
                "field": [
                    { "def": FIENDER, "lane": 1, "damage": 10 },
                    { "def": BIG_FELINOR, "lane": 2 },
                    { "def": FIENDER, "lane": 1, "stack": true },
                ],
                "library": LIBRARY,
            },
            "p2": { "hand": [VANILLA], "library": LIBRARY },
        }));
        let pile = g.state().players.p1.units[0].clone().unwrap_or_default();
        let (Some(top), Some(buried)) = (pile.first().cloned(), pile.get(1).cloned()) else {
            panic!("setup: a two-card pile in lane 1");
        };
        find_instance_mut(g.state_mut(), &buried.id)
            .expect("the buried Fiender")
            .granted_keywords
            .push(Keyword::Reborn);
        let felinor = g.unit_at(PlayerId::P1, 2);

        g.play(HIT_JOB, json!({ "targets": pick::instance(&felinor) }));
        g.expect_in_zone(&felinor.id, "graveyard");

        // B is not on the field, so it neither dies nor returns; A still acts for lane 1 (R175).
        assert_eq!(unit_id(&g, PlayerId::P1, 1), Some(top.id.clone()));
        assert!(!destroyed_ids(&g).contains(&buried.id));
    }
}

mod r175_a_token_summoned_x_x_comes_back_through_reborn_as_that_x_x {
    use super::*;

    #[test]
    fn r175_a_bread_token_given_reborn_comes_back_at_1_health_with_its_x_x_rather_than_as_a_0_0_that_dies_again_4_5_step_4_7()
     {
        let mut g = scenario(json!({
            "p1": {
                "hand": [HIT_JOB, VANILLA],
                "field": [{ "def": BREAD, "lane": 1, "statsOverride": { "attack": 3, "health": 3 } }],
                "library": LIBRARY,
            },
            "p2": { "hand": [VANILLA], "library": LIBRARY },
        }));
        let bread = g.unit_at(PlayerId::P1, 1);
        let live = g.card(&bread.id).id.clone();
        find_instance_mut(g.state_mut(), &live)
            .expect("the Bread Token")
            .granted_keywords
            .push(Keyword::Reborn);
        assert_eq!(g.stats(&bread.id).max_health, 3);

        g.play(HIT_JOB, json!({ "targets": pick::instance(&bread) }));

        assert_eq!(unit_id(&g, PlayerId::P1, 1), Some(bread.id.clone()));
        g.expect_stats(&bread.id, json!({ "attack": 3, "maxHealth": 3, "health": 1 }));
        assert_eq!(
            g.events()
                .iter()
                .filter(|event| matches!(event, GameEvent::Destroyed { instance_id, .. } if *instance_id == bread.id))
                .count(),
            1
        );
    }
}

/// No Core unit watches another card's event from the field (#32 and #91 watch their own).
fn place_watcher(g: &mut Scenario, id: &str, lane: i32, on: GameEventType) -> CardInstance {
    let script = Script {
        triggers: vec![TriggerDef::new(format!("{id}:on-{on}"), &[on], |_ctx, _event| {
            vec![effects::damage(json_as(json!({ "to": { "of": "enemyHero" }, "amount": 1 })))]
        })],
        ..Script::default()
    };
    let face = json!({
        "attack": 1,
        "health": 5,
        "keywords": [],
        "text": format!("On {on}: deal 1 damage to the enemy hero"),
    });
    let def = fixture_def(id, CardType::Unit, face);
    g.state_mut().transient_defs.insert(id.to_string(), def);
    register_fixture_script(id, script);
    place_on_p1_side(g, id, lane)
}

mod r212_r119_a_card_that_resumes_on_top_of_its_pile_did_not_see_what_uncovered_it_3_2_r153 {
    use super::*;

    // When a pile's top leaves, the card beneath acts in that step with no event of its own (§3.2), so the
    // loop must not offer it the event that uncovered it: a resume records no move for R212.
    #[test]
    fn r212_r153_a_card_dormant_under_a_stack_does_not_answer_the_death_that_uncovers_it_3_2() {
        let mut g = scenario(json!({
            "p1": { "hand": [FIENDER, HIT_JOB], "mana": MANA_FOR_FIENDER_AND_HIT_JOB },
            "p2": { "field": ["core-011"], "health": 20 },
        }));
        let watcher = place_watcher(&mut g, "fixture:r10-death-watcher", 1, GameEventType::Destroyed);
        let fiender = g.card(FIENDER).clone();

        g.play(&fiender.id, json!({ "zone": 1 }));
        assert_eq!(
            g.state().players.p1.units[0]
                .as_ref()
                .map(|pile| pile.iter().map(|card| card.id.clone()).collect::<Vec<_>>()),
            Some(vec![fiender.id.clone(), watcher.id.clone()])
        );

        // #16 Hit Job destroys the Fiender; the watcher resumes as top (§3.2), dormant when it died, so it
        // registered nothing (R153): R212 answers an event "as the board stood when it happened".
        g.play(HIT_JOB, json!({ "targets": pick::instance(&fiender) }));
        assert_eq!(unit_id(&g, PlayerId::P1, 1), Some(watcher.id.clone()));
        let hits = hits_from(g.last_events(), &watcher.id);
        assert_eq!(hits, Vec::<GameEvent>::new(), "{}", events_json(g.last_events()));
        assert_eq!(g.state().players.p2.hero.health, 20);
    }

    #[test]
    fn r119_r153_a_card_a_play_uncovers_in_its_stack_pile_does_not_answer_that_play_s_card_resolved_3_2() {
        let mut g = scenario(json!({
            "p1": { "hand": [FIENDER, HIT_JOB], "mana": MANA_FOR_FIENDER_AND_HIT_JOB },
            "p2": { "field": ["core-011"], "health": 20 },
        }));
        let watcher = place_watcher(&mut g, "fixture:r10-resolve-watcher", 1, GameEventType::CardResolved);
        let fiender = g.card(FIENDER).clone();
        g.play(&fiender.id, json!({ "zone": 1 }));
        assert_eq!(g.state().players.p2.hero.health, 20);

        // Hit Job kills the Fiender inside its resolution, so the watcher resumes before step 7's
        // `cardResolved`: R119 counts it with the arrivals that names (R153), as a Reborn body.
        g.play(HIT_JOB, json!({ "targets": pick::instance(&fiender) }));
        assert_eq!(unit_id(&g, PlayerId::P1, 1), Some(watcher.id.clone()));
        let hits = hits_from(g.last_events(), &watcher.id);
        assert_eq!(hits, Vec::<GameEvent>::new(), "{}", events_json(g.last_events()));
        assert_eq!(g.state().players.p2.hero.health, 20);
    }
}

fn place_hit_watcher(g: &mut Scenario, id: &str, lane: i32) -> CardInstance {
    let script = Script {
        triggers: vec![TriggerDef::new(format!("{id}:on-damage"), &[GameEventType::Damage], |ctx, event| {
            let self_id = ctx.self_.as_ref().map(|card| card.id.clone());
            let another = match event {
                GameEvent::Damage { source_id, .. } => match (source_id, &self_id) {
                    (Some(source), Some(own)) => source != own,
                    _ => true,
                },
                _ => false,
            };
            if another {
                vec![effects::damage(json_as(json!({ "to": { "of": "enemyHero" }, "amount": 1 })))]
            } else {
                vec![]
            }
        })],
        ..Script::default()
    };
    let face = json!({
        "attack": 1,
        "health": 5,
        "keywords": [],
        "text": "Whenever another source deals damage, deal 1 to the enemy hero",
    });
    let def = fixture_def(id, CardType::Unit, face);
    g.state_mut().transient_defs.insert(id.to_string(), def);
    register_fixture_script(id, script);
    place_on_p1_side(g, id, lane)
}

fn spell_in_hand(g: &mut Scenario, id: &str, cry: Option<Hook>) -> CardInstance {
    let face = json!({ "keywords": [], "text": id });
    let def = fixture_def(id, CardType::Spell, face);
    g.state_mut().transient_defs.insert(id.to_string(), def);
    let script = match cry {
        None => Script::default(),
        Some(cry) => Script { cry: Some(cry), ..Script::default() },
    };
    register_fixture_script(id, script);
    let card = new_instance(g.state_mut(), id, PlayerId::P1, Zone::Hand { player: PlayerId::P1 });
    g.state_mut().players.p1.hand.push(card.clone());
    card
}

mod r212_a_resume_is_kept_against_the_removal_that_caused_it_and_no_later_move_3_2_r153 {
    use super::*;

    #[test]
    fn r212_a_card_that_resumed_under_a_stack_answers_a_later_hit_even_when_the_same_list_then_exiles_the_card_that_uncovered_it_from_the_graveyard()
     {
        let mut g = scenario(json!({
            "p1": { "hand": [FIENDER, HIT_JOB], "mana": MANA_FOR_FIENDER_AND_HIT_JOB },
            "p2": { "field": ["core-011"], "health": 20 },
        }));
        let watcher = place_hit_watcher(&mut g, "fixture:r11-hit-watcher", 1);
        let fiender = g.card(FIENDER).clone();
        g.play(&fiender.id, json!({ "zone": 1 }));
        g.play(HIT_JOB, json!({ "targets": pick::instance(&fiender) }));
        assert_eq!(unit_id(&g, PlayerId::P1, 1), Some(watcher.id.clone()));
        assert_eq!(g.state().players.p2.hero.health, 20);

        let spell = spell_in_hand(
            &mut g,
            "fixture:r11-hit-then-exile",
            Some(hook(|_ctx| {
                vec![
                    effects::damage(json_as(json!({ "to": { "of": "enemyHero" }, "amount": 1 }))),
                    effects::exile_matching(json_as(json!({ "zones": ["graveyard"] }))),
                ]
            })),
        );
        g.play(&spell.id, json!({}));
        assert!(g.last_events().iter().any(
            |event| matches!(event, GameEvent::Exiled { instance_id, .. } if *instance_id == fiender.id)
        ));
        let hits = hits_from(g.last_events(), &watcher.id);
        assert_eq!(hits.len(), 1, "{}", events_json(g.last_events()));
        assert_eq!(g.state().players.p2.hero.health, 18);
    }

    #[test]
    fn r212_a_card_still_dormant_when_a_hit_landed_does_not_answer_it_though_the_same_list_then_kills_the_card_above_it_and_exiles_that_card_from_the_graveyard()
     {
        let mut g = scenario(json!({
            "p1": { "hand": [FIENDER], "mana": 4 },
            "p2": { "field": ["core-011"], "health": 20 },
        }));
        let watcher = place_hit_watcher(&mut g, "fixture:r11-dormant-watcher", 1);
        let fiender = g.card(FIENDER).clone();
        g.play(&fiender.id, json!({ "zone": 1 }));

        let fiender_id = fiender.id.clone();
        let spell = spell_in_hand(
            &mut g,
            "fixture:r11-hit-sacrifice-exile",
            Some(hook(move |_ctx| {
                vec![
                    effects::damage(json_as(json!({ "to": { "of": "enemyHero" }, "amount": 1 }))),
                    effects::sacrifice(json_as(
                        json!({ "target": { "of": "instance", "instanceId": fiender_id } }),
                    )),
                    effects::exile_matching(json_as(json!({ "zones": ["graveyard"] }))),
                ]
            })),
        );
        g.play(&spell.id, json!({}));
        assert_eq!(unit_id(&g, PlayerId::P1, 1), Some(watcher.id.clone()));
        assert!(g.last_events().iter().any(
            |event| matches!(event, GameEvent::Exiled { instance_id, .. } if *instance_id == fiender.id)
        ));
        let hits = hits_from(g.last_events(), &watcher.id);
        assert_eq!(hits, Vec::<GameEvent>::new(), "{}", events_json(g.last_events()));
        assert_eq!(g.state().players.p2.hero.health, 19);
    }
}

mod r10178000_a_captured_unit_beneath_prison {
    use super::*;

    const PRISON: &str = "meditative-097-8";

    #[test]
    fn r10178000_a_unit_captured_under_prison_reads_to_both_seats() {
        let mut g = scenario(json!({
            "p1": { "hand": [VANILLA], "library": LIBRARY },
            "p2": { "field": [{ "def": PRISON, "lane": 2 }], "library": LIBRARY },
        }));
        // Its `chance` tuned up to 100%.
        jackioh_engine::params::set_param(g.card_mut(PRISON), "chance", 100);
        g.play(VANILLA, json!({ "zone": 1 }));
        let pile = g.state().players.p2.units[1].clone().unwrap_or_default();
        assert_eq!(pile.len(), 2, "setup: Prison captured the Unit");
        for viewer in PLAYER_IDS {
            let view = view_for(g.state(), viewer);
            let side = if viewer == PlayerId::P2 { view.you } else { view.opponent };
            let unit = side.units[1].clone().expect("Prison");
            assert_eq!((unit.def_id.as_str(), unit.buried), (PRISON, 1));
            let beneath = unit.beneath.unwrap_or_default();
            let [BackrowView::Public(captured)] = beneath.as_slice() else {
                panic!("{viewer}: {beneath:?}");
            };
            assert_eq!((&captured.instance_id, captured.def_id.as_str()), (&pile[1].id, VANILLA));
            // R12: still its owner's, now under Prison's controller.
            assert_eq!((captured.owner, captured.controller), (PlayerId::P1, PlayerId::P2));
        }
    }
}
