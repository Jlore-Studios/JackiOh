//! Tribute, an additional cost of a play (SPEC §6.3's Tribute row, §3.2, §10.5 steps 1-2, R81, R41).
//!
//! §6.3: Tribute X sacrifices X of your units; a card whose own text tributes (Carnivorous Cube) takes what
//! it names, any other permanent of yours, backrow too (R41). The validator owns the cost; the choice rides
//! in the play action (R81). `tb-` fixtures above index 1550 (BUILD §0); the Sheep is `T-sheep`.

use jackioh_engine::effects::{damage, draw as draw_effect, lose_health, sacrifice};
use jackioh_engine::play_choices::equip_onto_at;
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::combat::plain;
use crate::rules::fixtures::harness::{
    act, act_result, both, events_of_type, ids, in_hand, live, matches_object, new_game, put_at, set_library,
    sink_for, slot, spread,
};

fn def(name: &str, type_: &str, index: i32, extra: Value) -> CardDef {
    json_as(spread(
        json!({
            "id": format!("tb-{name}"),
            "index": index.to_string(),
            "name": format!("{name} (tribute)"),
            "set": "Core",
            "type": type_,
            "tags": [],
            "rarity": "Common",
            "token": false,
            "cost": 0,
            "base": { "keywords": [], "text": name },
            "radiant": { "keywords": [], "text": name },
        }),
        extra,
    ))
}

fn unit(name: &str, attack: i32, health: i32, index: i32, extra: Value) -> CardDef {
    def(
        name,
        "Unit",
        index,
        spread(
            json!({
                "base": { "attack": attack, "health": health, "keywords": [], "text": name },
                "radiant": { "attack": attack * 2, "health": health * 2, "keywords": [], "text": name },
            }),
            extra,
        ),
    )
}

/// §7's Sheep Token: "worth 2 Tributes while on the field" (§3.2) by `tributeWorth`; gone off it (R11).
fn sheep() -> CardDef {
    unit(
        "sheep",
        1,
        1,
        1551,
        json!({ "index": SHEEP_TOKEN_INDEX, "tags": ["Token"], "rarity": "Token", "token": true, "cost": 1 }),
    )
}

/// C #82 Sheeople's shape: a declared `worth` 2 (Radiant 3) that Degrade/Upgrade move (B3.4 rule 5, R386).
fn worthy() -> CardDef {
    unit(
        "worthy",
        1,
        1,
        1552,
        json!({ "params": [{ "key": "worth", "base": 2, "radiant": 3, "better": "up", "step": 1, "min": 1 }] }),
    )
}

/// #66 The Rock's shape: Tribute 1 on a big body.
fn tribute_one() -> CardDef {
    unit("tribute-one", 10, 10, 1553, json!({ "cost": 4 }))
}
/// Tribute 2, which one Sheep alone pays (§3.2).
fn tribute_two() -> CardDef {
    unit("tribute-two", 8, 8, 1554, json!({ "cost": 3 }))
}
/// #55 Lava Golem's shape: Tribute 3 that may pick enemy units.
fn lava_golem() -> CardDef {
    unit("lava-golem", 10, 5, 1555, json!({ "cost": 3 }))
}
/// A Death hook shows "the tribute counts as a death" (§6.3 Sacrifice).
fn death_pinger() -> CardDef {
    unit("death-pinger", 2, 2, 1556, json!({}))
}
/// #22 Carnivorous Cube's shape: its text tributes a permanent, so no Tribute cost (R41).
fn cube() -> CardDef {
    unit("cube", 4, 6, 1557, json!({ "cost": 3 }))
}
/// A backrow permanent for the Cube; never a Tribute X's (§6.3, R41).
fn field_card() -> CardDef {
    def("field-card", "Field Spell", 1558, json!({}))
}

/// #55's base face: paid with an enemy unit, it is summoned for the opponent (R360).
fn hand_over_golem() -> CardDef {
    unit("hand-over-golem", 10, 5, 1559, json!({ "cost": 3 }))
}
/// §8 #52 Silly Silas's base face: always summoned for the opponent, no Tribute (R3837000).
fn summoned_for_opponent() -> CardDef {
    unit("summoned-for-opponent", 2, 2, 1561, json!({ "cost": 1 }))
}
/// Reborn: its tributed body returns into the zone it reserved (§4.5 step 4, R64).
fn reborn_body() -> CardDef {
    unit(
        "reborn-body",
        1,
        1,
        1560,
        json!({
            "base": { "attack": 1, "health": 1, "keywords": [{ "kind": "Reborn" }], "text": "Reborn" },
            "radiant": { "attack": 2, "health": 2, "keywords": [{ "kind": "Reborn" }], "text": "Reborn" },
        }),
    )
}
/// S #16 Rod of Ages's lending (R1869000): lends Equip, so any Unit card of its controller's plays onto it.
fn lender() -> CardDef {
    unit("lender", 2, 2, 1562, json!({ "cost": 1 }))
}

/// Tribute 1 on an Embiggen price: its play stamps the card Embiggened before the tribute is paid (R5865400).
fn embiggened_tribute() -> CardDef {
    unit(
        "embiggened-tribute",
        6,
        6,
        1563,
        json!({ "cost": { "base": 3, "embiggen": 4 } }),
    )
}

/// A Death hook that draws, so a tribute's death casts what comes up (R58).
fn death_drawer() -> CardDef {
    unit("death-drawer", 2, 2, 1564, json!({}))
}
/// A Spell cast on draw whose Cry costs its caster the game.
fn doom() -> CardDef {
    def("doom", "Spell", 1565, json!({}))
}

fn defs() -> Vec<CardDef> {
    vec![
        death_drawer(),
        doom(),
        embiggened_tribute(),
        sheep(),
        worthy(),
        tribute_one(),
        tribute_two(),
        lava_golem(),
        death_pinger(),
        cube(),
        field_card(),
        hand_over_golem(),
        reborn_body(),
        summoned_for_opponent(),
        lender(),
    ]
}

fn flags(value: Value) -> Option<StaticFlags> {
    Some(json_as(value))
}

/// #55 "may tribute enemy units", the shape the engine reads.
fn lava_golem_flags() -> Option<StaticFlags> {
    flags(json!({ "tribute": 3, "tributeEnemies": true }))
}

fn scripts() -> IndexMap<String, CardScripts> {
    let mut scripts = IndexMap::new();
    // §3.2, §7: the Sheep's worth is its face text, the flag its script declares.
    scripts.insert(
        sheep().id,
        CardScripts {
            base: Script {
                static_flags: flags(json!({ "tributeWorth": SHEEP_TRIBUTE_VALUE })),
                ..Script::default()
            },
            radiant: Script {
                static_flags: flags(json!({ "tributeWorth": RADIANT_SHEEP_TRIBUTE_VALUE })),
                ..Script::default()
            },
        },
    );
    scripts.insert(
        worthy().id,
        CardScripts {
            base: Script {
                static_flags: flags(json!({ "tributeWorth": 2 })),
                ..Script::default()
            },
            radiant: Script {
                static_flags: flags(json!({ "tributeWorth": 3 })),
                ..Script::default()
            },
        },
    );
    scripts.insert(
        tribute_one().id,
        both(Script {
            static_flags: flags(json!({ "tribute": 1 })),
            ..Script::default()
        }),
    );
    scripts.insert(
        embiggened_tribute().id,
        both(Script {
            static_flags: flags(json!({ "tribute": 1 })),
            ..Script::default()
        }),
    );
    scripts.insert(
        death_drawer().id,
        both(Script {
            death: Some(hook(|_ctx| vec![draw_effect(json_as(json!({ "count": 1 })))])),
            ..Script::default()
        }),
    );
    scripts.insert(
        doom().id,
        both(Script {
            static_flags: flags(json!({ "castOnDraw": true })),
            cry: Some(hook(|_ctx| {
                vec![lose_health(json_as(json!({ "player": "self", "amount": 99 })))]
            })),
            ..Script::default()
        }),
    );
    scripts.insert(
        tribute_two().id,
        both(Script {
            static_flags: flags(json!({ "tribute": 2 })),
            ..Script::default()
        }),
    );
    scripts.insert(
        lava_golem().id,
        both(Script {
            static_flags: lava_golem_flags(),
            ..Script::default()
        }),
    );
    // R360: only the base face hands itself over; the Radiant keeps just the permission.
    scripts.insert(
        hand_over_golem().id,
        CardScripts {
            base: Script {
                static_flags: flags(
                    json!({ "tribute": 3, "tributeEnemies": true, "enemyTributeHandsOver": true }),
                ),
                ..Script::default()
            },
            radiant: Script {
                static_flags: flags(json!({ "tribute": 3, "tributeEnemies": true })),
                ..Script::default()
            },
        },
    );
    // R3837000: every play lands on the opponent's side.
    scripts.insert(
        summoned_for_opponent().id,
        both(Script {
            static_flags: flags(json!({ "summonForOpponent": true })),
            ..Script::default()
        }),
    );
    scripts.insert(
        death_pinger().id,
        both(Script {
            death: Some(hook(|_ctx| {
                vec![damage(json_as(
                    json!({ "to": { "of": "enemyHero" }, "amount": 3 }),
                ))]
            })),
            ..Script::default()
        }),
    );
    // #22: the Cube's text names its sacrifice: a target, not a Tribute.
    scripts.insert(
        cube().id,
        both(Script {
            targets: vec![TargetDecl::target(
                1,
                1,
                json!({ "side": "ally", "of": ["unit", "backrow"], "excludeSelf": true }),
            )],
            cry: Some(hook(|_ctx| {
                vec![sacrifice(json_as(json!({ "target": { "of": "chosen" } })))]
            })),
            ..Script::default()
        }),
    );
    scripts.insert(
        lender().id,
        both(Script {
            static_flags: flags(json!({ "lendsEquip": true })),
            ..Script::default()
        }),
    );
    scripts
}

/// p1's main phase, fixtures registered, 4 mana.
fn playing(seed: &str) -> GameState {
    let mut state = begin_game(&new_game(seed, None)).state;
    let keep = ids(&state.players.p1.hand);
    state = act(
        &state,
        json!({ "type": "mulligan", "keep": keep, "playerId": "p1" }),
    );
    let keep = ids(&state.players.p2.hand);
    state = act(
        &state,
        json!({ "type": "mulligan", "keep": keep, "playerId": "p2" }),
    );
    let mut catalog = registered_catalog().clone();
    for card in defs() {
        catalog.insert(card.id.clone(), card);
    }
    register_catalog(catalog);
    let mut all = registered_scripts().clone();
    all.extend(scripts());
    register_scripts(all);
    state.players.p1.mana = ManaState {
        current: 4,
        max: 4,
        next_turn_mod: 0,
        perm_mod: 0,
    };
    state
}

fn only<T: Clone>(items: &[T]) -> T {
    items.first().cloned().expect("expected at least one item")
}

fn hand_card(state: &mut GameState, def_id: &str, player: PlayerId) -> CardInstance {
    only(&in_hand(state, def_id, player, 1))
}

fn unit_ids(state: &GameState, player: PlayerId) -> Vec<String> {
    active_units_of(state, player)
        .iter()
        .map(|card| card.id.clone())
        .collect()
}

/// `why_choices_refused`'s message for p1's play of `card` into a units lane.
fn refused(
    state: &GameState,
    card: &CardInstance,
    lane: i32,
    tributes: &[&str],
    targets: Option<Value>,
) -> Option<String> {
    let mut play = json!({
        "type": "play",
        "instanceId": card.id,
        "zone": { "row": "units", "lane": lane },
        "tributes": tributes,
    });
    if let Some(targets) = targets {
        play["targets"] = targets;
    }
    let play: PlayAction = json_as(play);
    why_choices_refused(state, P1, card, &play)
        .err()
        .map(|error| error.message)
}

fn says(refusal: &Option<String>, text: &str) -> bool {
    refusal.as_deref().is_some_and(|message| message.contains(text))
}

fn field_of(events: &[GameEvent], kind: GameEventType, field: &str) -> Vec<Value> {
    events_of_type(events, kind)
        .into_iter()
        .map(|event| serde_json::to_value(event).expect("an event serializes")[field].clone())
        .collect()
}

fn of_type(events: &[GameEvent], kind: GameEventType) -> Value {
    Value::Array(
        events_of_type(events, kind)
            .into_iter()
            .map(|event| serde_json::to_value(event).expect("an event serializes"))
            .collect(),
    )
}

fn top(pile: &Option<Pile>) -> Option<&CardInstance> {
    pile.as_ref().and_then(|cards| cards.first())
}

mod r81_tribute_as_an_additional_cost_of_a_play_6_3_3_2 {
    use super::*;

    #[test]
    fn section_6_3_refuses_a_play_whose_tributes_fall_short_of_its_tribute_x_and_refuses_a_board_that_cannot_pay()
     {
        let mut state = playing("tribute-short");
        let card = hand_card(&mut state, &tribute_two().id, P1);
        assert_eq!(tribute_cost_of(&state, &card), 2);

        // An empty board cannot pay Tribute 2: refused outright (§10.5 step 1).
        assert!(says(&refused(&state, &card, 3, &[], None), "needs Tribute 2"));

        // One body pays 1 of 2: unpayable, whatever the play names.
        let one = put_at(&mut state, &plain.id, slot(P1, Row::Units, 1));
        assert!(says(&refused(&state, &card, 3, &[], None), "needs Tribute 2"));
        assert!(says(
            &refused(&state, &card, 3, &[&one.id], None),
            "needs Tribute 2"
        ));

        let two = put_at(&mut state, &plain.id, slot(P1, Row::Units, 2));
        assert_eq!(refused(&state, &card, 3, &[&one.id, &two.id], None), None);
        assert!(says(
            &refused(&state, &card, 3, &[&one.id], None),
            "needs Tribute 2"
        ));
        // One unit named twice is one: Tribute takes X separate units (§6.3).
        assert!(says(
            &refused(&state, &card, 3, &[&one.id, &one.id], None),
            "same unit twice"
        ));
        // Exact cost: a third unit is not "sacrifice X of your units".
        let three = put_at(&mut state, &plain.id, slot(P1, Row::Units, 4));
        assert!(says(
            &refused(&state, &card, 3, &[&one.id, &two.id, &three.id], None),
            "tributes 2, no more"
        ));
        // Not the chooser's unit.
        let theirs = put_at(&mut state, &plain.id, slot(P2, Row::Units, 1));
        assert!(says(
            &refused(&state, &card, 3, &[&one.id, &theirs.id], None),
            "cannot be tributed"
        ));

        // No Tribute cost, no tributes (R90's "declared nothing" reading).
        let free = hand_card(&mut state, &death_pinger().id, P1);
        assert_eq!(tribute_cost_of(&state, &free), 0);
        assert!(says(
            &refused(&state, &free, 5, &[&one.id], None),
            "needs no Tribute"
        ));
    }

    #[test]
    fn r386_a_unit_that_declares_its_worth_is_worth_what_a_degrade_or_an_upgrade_left_it() {
        let mut state = playing("worth-tuned");
        let base = put_at(&mut state, &worthy().id, slot(P1, Row::Units, 1));
        let shining = put_at(&mut state, &worthy().id, slot(P1, Row::Units, 2));
        find_instance_mut(&mut state, &shining.id)
            .expect("shining")
            .radiant = true;
        assert_eq!(tribute_value_of(&state, &live(&state, &base)), 2);
        assert_eq!(tribute_value_of(&state, &live(&state, &shining)), 3);

        step_param(find_instance_mut(&mut state, &base.id).expect("base"), "worth", 1);
        step_param(
            find_instance_mut(&mut state, &shining.id).expect("shining"),
            "worth",
            -1,
        );
        assert_eq!(tribute_value_of(&state, &live(&state, &base)), 3);
        assert_eq!(tribute_value_of(&state, &live(&state, &shining)), 2);
    }

    #[test]
    fn section_3_2_a_sheep_token_counts_2_toward_a_tribute_cost_so_one_sheep_alone_pays_tribute_2() {
        let mut state = playing("sheep-counts-two");
        let woolly = put_at(&mut state, &sheep().id, slot(P1, Row::Units, 1));
        let ordinary = put_at(&mut state, &plain.id, slot(P1, Row::Units, 2));

        assert_eq!(tribute_value_of(&state, &woolly), 2);
        assert_eq!(tribute_value_of(&state, &ordinary), 1);

        let card = hand_card(&mut state, &tribute_two().id, P1);

        // One Sheep pays; Sheep plus body overpays; a body alone underpays.
        assert_eq!(refused(&state, &card, 3, &[&woolly.id], None), None);
        assert!(says(
            &refused(&state, &card, 3, &[&ordinary.id], None),
            "needs Tribute 2"
        ));
        assert!(says(
            &refused(&state, &card, 3, &[&woolly.id, &ordinary.id], None),
            "tributes 2, no more"
        ));

        let sets = legal_tribute_sets(&state, P1, &card);
        assert!(sets.contains(&vec![woolly.id.clone()]));
        assert!(!sets.contains(&vec![ordinary.id.clone()]));
        let third = put_at(&mut state, &plain.id, slot(P1, Row::Units, 4));
        assert!(legal_tribute_sets(&state, P1, &card).contains(&vec![ordinary.id.clone(), third.id.clone()]));

        // Tribute 1 takes the Sheep too: 2 is "at least 1", nothing smaller exists (§3.2).
        let cheap = hand_card(&mut state, &tribute_one().id, P1);
        assert_eq!(refused(&state, &cheap, 5, &[&woolly.id], None), None);
    }

    #[test]
    fn section_6_3_sacrifices_the_tributed_units_which_counts_as_a_death_rather_than_destroying_them() {
        // §6.3: Tribute pays by Sacrifice, which "counts as a death": the counter, `destroyed` and the Death
        // trigger (R78).
        let mut direct = playing("tribute-sacrifice-primitive");
        let doomed = put_at(&mut direct, &death_pinger().id, slot(P1, Row::Units, 1));
        let before = direct.counters.destroyed;
        let events = {
            let mut sink = sink_for(&mut direct);
            let mut ctx = make_context(
                &mut sink,
                None,
                HookOptions {
                    controller: Some(P1),
                    targets: Some(vec![Selection::Instance {
                        instance_id: doomed.id.clone(),
                    }]),
                    ..Default::default()
                },
            );
            apply_effects(
                &[sacrifice(json_as(json!({ "target": { "of": "chosen" } })))],
                &mut ctx,
            );
            drop(ctx);
            sink.events.clone()
        };
        assert_eq!(direct.counters.destroyed, before + 1);
        assert_eq!(
            field_of(&events, GameEventType::Destroyed, "instanceId"),
            vec![json!(doomed.id)]
        );
        assert!(
            direct
                .players
                .p1
                .graveyard
                .iter()
                .any(|card| card.id == doomed.id)
        );
        assert_eq!(direct.players.p2.hero.health, HERO_HEALTH - 3); // its Death hook fired

        // The play pays alike: sacrificed at §10.5 step 2, unmarked (§6.3 Destroy vs Sacrifice).
        let mut state = playing("tribute-sacrifice-play");
        let food = put_at(&mut state, &death_pinger().id, slot(P1, Row::Units, 1));
        let card = hand_card(&mut state, &tribute_one().id, P1);
        let played = act_result(
            &state,
            json!({ "type": "play", "instanceId": card.id, "playerId": "p1", "zone": { "row": "units", "lane": 2 }, "tributes": [food.id] }),
        );
        assert_eq!(played.error, None);
        assert_eq!(unit_ids(&played.state, P1), vec![card.id.clone()]);
        assert!(
            played
                .state
                .players
                .p1
                .graveyard
                .iter()
                .any(|held| held.id == food.id)
        );
        assert_eq!(played.state.counters.destroyed, state.counters.destroyed + 1);
        assert_eq!(
            field_of(&played.events, GameEventType::Destroyed, "instanceId"),
            vec![json!(food.id)]
        );
        // Immediate: nothing left marked for the state check.
        assert!(
            !played
                .state
                .players
                .p1
                .units
                .iter()
                .flatten()
                .flatten()
                .any(|unit| unit.marked_destroyed == Some(true))
        );
        // "Counts as a death": the Death hook ran.
        assert_eq!(played.state.players.p2.hero.health, HERO_HEALTH - 3);
    }

    #[test]
    fn r78_a_game_ended_by_a_tributes_death_leaves_the_played_card_in_hand_unstamped() {
        // The Tribute's Death hook draws a Spell cast on draw whose Cry ends the game, before the play
        // reaches the field: the card stays in p1's hand, where no Embiggened stamp may remain (R78).
        let mut state = playing("tribute-game-over");
        let food = put_at(&mut state, &death_drawer().id, slot(P1, Row::Units, 1));
        let card = hand_card(&mut state, &embiggened_tribute().id, P1);
        set_library(&mut state, P1, &[doom().id]);
        let played = act_result(
            &state,
            json!({ "type": "play", "instanceId": card.id, "playerId": "p1", "zone": { "row": "units", "lane": 2 }, "embiggen": true, "tributes": [food.id] }),
        );
        assert_eq!(played.error, None);
        assert!(
            played.state.result.is_some(),
            "the cast Spell's Cry ended the game"
        );
        let held = played
            .state
            .players
            .p1
            .hand
            .iter()
            .find(|held| held.id == card.id)
            .expect("the card is still in hand");
        assert_eq!(held.embiggened, None);
    }

    #[test]
    fn r81_carries_the_tribute_choice_in_the_play_actions_tributes_and_never_opens_a_prompt_for_it() {
        let mut state = playing("tribute-travels");
        let a = put_at(&mut state, &plain.id, slot(P1, Row::Units, 1));
        let b = put_at(&mut state, &plain.id, slot(P1, Row::Units, 2));
        let card = hand_card(&mut state, &tribute_two().id, P1);

        assert_eq!(
            legal_tribute_sets(&state, P1, &card),
            vec![vec![a.id.clone(), b.id.clone()]]
        );

        let plays: Vec<ActionBody> = plays_in(&state, P1, &card.id);
        assert!(!plays.is_empty());
        for play in &plays {
            let ActionBody::Play { tributes, .. } = play else {
                continue;
            };
            assert_eq!(tributes.as_ref(), Some(&vec![a.id.clone(), b.id.clone()]));
            let as_play: PlayAction = json_as(serde_json::to_value(play).expect("a play serializes"));
            assert!(why_choices_refused(&state, P1, &card, &as_play).is_ok());
        }

        // §10.6: "No Core card opens an `x`, `embiggen`, `zone`, `tribute` or `direction` prompt".
        let played = act_result(
            &state,
            json!({ "type": "play", "instanceId": card.id, "playerId": "p1", "zone": { "row": "units", "lane": 3 }, "tributes": [a.id, b.id] }),
        );
        assert_eq!(played.error, None);
        assert_eq!(played.state.pending, None);
        assert!(
            !played
                .events
                .iter()
                .any(|event| event.event_type() == GameEventType::PromptOpened)
        );
        assert_eq!(unit_ids(&played.state, P1), vec![card.id.clone()]);
    }

    #[test]
    fn r41_section_6_3_treats_a_tribute_a_cards_script_writes_as_an_ordinary_sacrifice_where_the_sheeps_2_never_applies()
     {
        let mut state = playing("script-tribute");
        let woolly = put_at(&mut state, &sheep().id, slot(P1, Row::Units, 1));
        let backrow = put_at(&mut state, &field_card().id, slot(P1, Row::Backrow, 1));
        let card = hand_card(&mut state, &cube().id, P1);

        // #22 has no Tribute cost: the play takes a target, not `tributes`.
        assert_eq!(tribute_cost_of(&state, &card), 0);
        assert!(says(
            &refused(
                &state,
                &card,
                2,
                &[&woolly.id],
                Some(json!([{ "pick": "instance", "instanceId": woolly.id }]))
            ),
            "needs no Tribute"
        ));

        // R41: the script reaches any other permanent of yours, backrow too; Tribute X is "X of your units".
        let rock = hand_card(&mut state, &tribute_one().id, P1);
        assert_eq!(
            legal_tribute_units(&state, P1, &rock)
                .iter()
                .map(|unit| unit.id.clone())
                .collect::<Vec<_>>(),
            vec![woolly.id.clone()]
        );
        let played = act_result(
            &state,
            json!({
                "type": "play",
                "instanceId": card.id,
                "playerId": "p1",
                "zone": { "row": "units", "lane": 2 },
                "targets": [{ "pick": "instance", "instanceId": backrow.id }],
            }),
        );
        assert_eq!(played.error, None);
        assert!(played.state.players.p1.backrow[0].is_none());
        assert_eq!(played.state.counters.destroyed, state.counters.destroyed + 1);

        // On the Sheep it takes one permanent: 2 is a Tribute value only (§6.3).
        let mut on_sheep = playing("script-tribute-sheep");
        let woolly2 = put_at(&mut on_sheep, &sheep().id, slot(P1, Row::Units, 1));
        let other = put_at(&mut on_sheep, &plain.id, slot(P1, Row::Units, 2));
        let cube2 = hand_card(&mut on_sheep, &cube().id, P1);
        let eaten = act_result(
            &on_sheep,
            json!({
                "type": "play",
                "instanceId": cube2.id,
                "playerId": "p1",
                "zone": { "row": "units", "lane": 3 },
                "targets": [{ "pick": "instance", "instanceId": woolly2.id }],
            }),
        );
        assert_eq!(eaten.error, None);
        assert_eq!(eaten.state.counters.destroyed, on_sheep.counters.destroyed + 1);
        // R11: the token ceases to exist, no graveyard; the other unit stays.
        assert!(
            !eaten
                .state
                .players
                .p1
                .graveyard
                .iter()
                .any(|held| held.id == woolly2.id)
        );
        assert_eq!(
            unit_ids(&eaten.state, P1),
            vec![other.id.clone(), cube2.id.clone()]
        );
    }

    #[test]
    fn section_8_55_counts_both_sides_for_a_tribute_that_may_pick_enemy_units_where_a_sheep_is_still_2() {
        let mut state = playing("lava-golem");
        let mine = put_at(&mut state, &plain.id, slot(P1, Row::Units, 1));
        let their_sheep = put_at(&mut state, &sheep().id, slot(P2, Row::Units, 1));
        let their_body = put_at(&mut state, &plain.id, slot(P2, Row::Units, 2));
        let card = hand_card(&mut state, &lava_golem().id, P1);
        assert_eq!(tribute_cost_of(&state, &card), 3);

        // #55 counts both sides' units, the enemy Sheep worth 2 there too.
        let offered: Vec<String> = legal_tribute_units(&state, P1, &card)
            .iter()
            .map(|unit| unit.id.clone())
            .collect();
        assert_eq!(
            offered,
            vec![mine.id.clone(), their_sheep.id.clone(), their_body.id.clone()]
        );

        assert_eq!(
            refused(&state, &card, 2, &[&mine.id, &their_sheep.id], None),
            None
        ); // 1 + 2 = 3
        assert!(says(
            &refused(&state, &card, 2, &[&mine.id, &their_body.id], None),
            "needs Tribute 3"
        )); // 1 + 1 = 2
        assert_eq!(
            refused(&state, &card, 2, &[&their_sheep.id, &their_body.id], None),
            None
        ); // 2 + 1 = 3, all enemy
        assert!(
            legal_tribute_sets(&state, P1, &card).contains(&vec![mine.id.clone(), their_sheep.id.clone()])
        );

        // Other Tribute cards stay on their own side (§6.3: "X of *your* units").
        let ordinary = hand_card(&mut state, &tribute_two().id, P1);
        assert_eq!(
            legal_tribute_units(&state, P1, &ordinary)
                .iter()
                .map(|unit| unit.id.clone())
                .collect::<Vec<_>>(),
            vec![mine.id.clone()]
        );
    }
}

mod r360_a_tribute_that_takes_an_opposing_unit_summons_55s_base_face_for_the_opponent {
    use super::*;

    #[test]
    fn r360_lands_it_in_the_opponents_zone_in_the_lane_the_play_named_under_their_control_still_the_players_play_and_card()
     {
        let mut state = playing("hand-over-same-lane");
        let mine = put_at(&mut state, &plain.id, slot(P1, Row::Units, 1));
        let mine2 = put_at(&mut state, &plain.id, slot(P1, Row::Units, 2));
        let theirs = put_at(&mut state, &plain.id, slot(P2, Row::Units, 1));
        let card = hand_card(&mut state, &hand_over_golem().id, P1);

        let result = act_result(
            &state,
            json!({
                "type": "play",
                "instanceId": card.id,
                "zone": { "row": "units", "lane": 3 },
                "tributes": [mine.id, mine2.id, theirs.id],
                "playerId": "p1",
            }),
        );
        assert_eq!(result.error, None);
        let after = &result.state;
        let golem = top(&after.players.p2.units[2]);
        assert_eq!(golem.map(|unit| unit.id.clone()), Some(card.id.clone()));
        assert_eq!(golem.map(|unit| unit.controller), Some(P2));
        assert_eq!(golem.map(|unit| unit.owner), Some(P1));
        assert!(after.players.p1.units[2].is_none());
        // p1's play (p2's Sheepish answers it) lands on p2's side.
        assert!(matches_object(
            &of_type(&result.events, GameEventType::CardPlayed),
            &json!([{ "player": "p1", "instanceId": card.id }])
        ));
        assert!(matches_object(
            &of_type(&result.events, GameEventType::Summoned),
            &json!([{ "player": "p2", "instanceId": card.id, "lane": 3 }])
        ));
    }

    #[test]
    fn r360_r15_takes_the_opponents_leftmost_open_zone_when_that_lane_is_taken_there() {
        let mut state = playing("hand-over-leftmost");
        let mine = put_at(&mut state, &plain.id, slot(P1, Row::Units, 1));
        let theirs = put_at(&mut state, &plain.id, slot(P2, Row::Units, 1));
        let theirs2 = put_at(&mut state, &plain.id, slot(P2, Row::Units, 2));
        put_at(&mut state, &plain.id, slot(P2, Row::Units, 4));
        let card = hand_card(&mut state, &hand_over_golem().id, P1);

        let after = act(
            &state,
            json!({
                "type": "play",
                "instanceId": card.id,
                "zone": { "row": "units", "lane": 4 },
                "tributes": [mine.id, theirs.id, theirs2.id],
                "playerId": "p1",
            }),
        );
        // Lane 4 taken: p2's leftmost open zone, lane 1, the Tribute freed.
        assert_eq!(
            top(&after.players.p2.units[0]).map(|unit| unit.id.clone()),
            Some(card.id.clone())
        );
        assert_eq!(
            top(&after.players.p2.units[0]).map(|unit| unit.controller),
            Some(P2)
        );
    }

    #[test]
    fn r360_stays_with_the_player_when_every_tributed_unit_was_their_own() {
        let mut state = playing("hand-over-own");
        let own: Vec<CardInstance> = [1, 2, 4]
            .into_iter()
            .map(|lane| put_at(&mut state, &plain.id, slot(P1, Row::Units, lane)))
            .collect();
        put_at(&mut state, &plain.id, slot(P2, Row::Units, 3));
        let card = hand_card(&mut state, &hand_over_golem().id, P1);

        let after = act(
            &state,
            json!({
                "type": "play",
                "instanceId": card.id,
                "zone": { "row": "units", "lane": 3 },
                "tributes": ids(&own),
                "playerId": "p1",
            }),
        );
        assert_eq!(
            top(&after.players.p1.units[2]).map(|unit| unit.id.clone()),
            Some(card.id.clone())
        );
        assert_eq!(
            top(&after.players.p1.units[2]).map(|unit| unit.controller),
            Some(P1)
        );
    }

    #[test]
    fn r360_the_radiant_face_keeps_the_permission_and_stays_with_the_player() {
        let mut state = playing("hand-over-radiant");
        let theirs: Vec<CardInstance> = [1, 2, 3]
            .into_iter()
            .map(|lane| put_at(&mut state, &plain.id, slot(P2, Row::Units, lane)))
            .collect();
        let card = hand_card(&mut state, &hand_over_golem().id, P1);
        find_instance_mut(&mut state, &card.id)
            .expect("the golem")
            .radiant = true;

        let after = act(
            &state,
            json!({
                "type": "play",
                "instanceId": card.id,
                "zone": { "row": "units", "lane": 3 },
                "tributes": ids(&theirs),
                "playerId": "p1",
            }),
        );
        assert_eq!(
            top(&after.players.p1.units[2]).map(|unit| unit.id.clone()),
            Some(card.id.clone())
        );
        assert!(after.players.p2.units.iter().all(Option::is_none));
    }

    #[test]
    fn r360_stays_with_the_player_when_the_opponents_row_has_no_open_zone_once_the_tribute_is_paid() {
        let mut state = playing("hand-over-full");
        let mine = put_at(&mut state, &plain.id, slot(P1, Row::Units, 1));
        let mine2 = put_at(&mut state, &plain.id, slot(P1, Row::Units, 2));
        // p2's row is full; their tributed unit returns by Reborn to its zone.
        let phoenix = put_at(&mut state, &reborn_body().id, slot(P2, Row::Units, 1));
        for lane in [2, 3, 4, 5] {
            put_at(&mut state, &plain.id, slot(P2, Row::Units, lane));
        }
        let card = hand_card(&mut state, &hand_over_golem().id, P1);

        let after = act(
            &state,
            json!({
                "type": "play",
                "instanceId": card.id,
                "zone": { "row": "units", "lane": 3 },
                "tributes": [mine.id, mine2.id, phoenix.id],
                "playerId": "p1",
            }),
        );
        assert_eq!(
            top(&after.players.p2.units[0]).map(|unit| unit.def_id.clone()),
            Some(reborn_body().id)
        );
        assert_eq!(
            top(&after.players.p1.units[2]).map(|unit| unit.id.clone()),
            Some(card.id.clone())
        );
        assert_eq!(
            top(&after.players.p1.units[2]).map(|unit| unit.controller),
            Some(P1)
        );
    }
}

mod r4834000_an_equip_play_whose_card_is_handed_to_the_opponent_fuses_nothing {
    use super::*;

    /// A lender in p1's zone 1, two plain p1 Units (the Tribute's picks), #55's base face in hand.
    fn lending(seed: &str) -> (GameState, CardInstance, [CardInstance; 2], CardInstance) {
        let mut state = playing(seed);
        let host = put_at(&mut state, &lender().id, slot(P1, Row::Units, 1));
        let mine2 = put_at(&mut state, &plain.id, slot(P1, Row::Units, 2));
        let mine3 = put_at(&mut state, &plain.id, slot(P1, Row::Units, 3));
        let card = hand_card(&mut state, &hand_over_golem().id, P1);
        (state, host, [mine2, mine3], card)
    }

    /// p1's Equip play onto the zone-1 lender.
    fn equip_play(card: &CardInstance, tributes: &[&str]) -> Value {
        json!({
            "type": "play",
            "instanceId": card.id,
            "zone": { "row": "units", "lane": 1 },
            "equip": true,
            "tributes": tributes,
            "playerId": "p1",
        })
    }

    #[test]
    fn r4834000_the_card_lands_on_the_opponents_side_and_its_host_is_left_unfused_and_still_lends() {
        let (mut state, host, [mine2, mine3], card) = lending("equip-hand-over");
        let theirs = put_at(&mut state, &plain.id, slot(P2, Row::Units, 1));
        // Listed, as R360 and R1869000 allow.
        assert!(
            plays_in(&state, P1, &card.id).iter().any(|play| matches!(
                play,
                ActionBody::Play { zone: Some(zone), equip: Some(true), tributes: Some(paid), .. }
                    if zone.row == Row::Units && zone.lane == 1 && paid.contains(&theirs.id)
            )),
            "an Equip play onto the lender paid with the opposing unit is listed"
        );

        let result = act_result(&state, equip_play(&card, &[&mine2.id, &mine3.id, &theirs.id]));
        assert_eq!(result.error, None);
        let after = &result.state;
        let golem = top(&after.players.p2.units[0]);
        assert_eq!(golem.map(|unit| unit.id.clone()), Some(card.id.clone()));
        assert_eq!(golem.map(|unit| unit.controller), Some(P2));
        let pile = after.players.p1.units[0].as_ref().expect("the lender's pile");
        assert_eq!(pile.len(), 1, "nothing stands on the lender");
        assert_eq!(pile[0].id, host.id);
        assert_eq!(pile[0].def_id, lender().id, "the lender holds no fusion");
        assert!(events_of_type(&result.events, GameEventType::Fused).is_empty());
        assert!(matches_object(
            &of_type(&result.events, GameEventType::Summoned),
            &json!([{ "player": "p2", "instanceId": card.id, "lane": 1 }])
        ));
        // The lender still takes a plain Unit's Equip play (R1869000).
        let mut next = after.clone();
        let another = hand_card(&mut next, &plain.id, P1);
        assert_eq!(
            equip_onto_at(&next, P1, &another, &slot(P1, Row::Units, 1), &[]),
            Some(host.id.clone())
        );
    }

    #[test]
    fn r4834000_with_no_open_zone_on_the_opponents_side_it_lands_on_its_host_as_the_play_named_and_fuses() {
        let (mut state, host, [mine2, mine3], card) = lending("equip-hand-over-full");
        // p2's row is full; their tributed unit is Reborn.
        let phoenix = put_at(&mut state, &reborn_body().id, slot(P2, Row::Units, 1));
        for lane in [2, 3, 4, 5] {
            put_at(&mut state, &plain.id, slot(P2, Row::Units, lane));
        }

        let result = act_result(&state, equip_play(&card, &[&mine2.id, &mine3.id, &phoenix.id]));
        assert_eq!(result.error, None);
        let after = &result.state;
        assert_eq!(events_of_type(&result.events, GameEventType::Fused).len(), 1);
        assert!(
            find_instance(after, &card.id).is_none(),
            "the Golem fused into the lender"
        );
        let kept = top(&after.players.p1.units[0]);
        assert_eq!(kept.map(|unit| unit.id.clone()), Some(host.id.clone()));
        assert_eq!(kept.map(|unit| unit.controller), Some(P1));
        assert_eq!(
            top(&after.players.p2.units[0]).map(|unit| unit.def_id.clone()),
            Some(reborn_body().id)
        );
    }
}

mod r3837000_a_card_that_says_so_is_summoned_for_the_opponent {
    use super::*;

    #[test]
    fn r3837000_it_lands_in_the_opponents_leftmost_open_unit_zone_under_their_control_still_the_players_play_and_card()
     {
        let mut state = playing("summoned-for-opponent");
        put_at(&mut state, &plain.id, slot(P2, Row::Units, 1));
        let card = hand_card(&mut state, &summoned_for_opponent().id, P1);

        let result = act_result(
            &state,
            json!({
                "type": "play",
                "instanceId": card.id,
                "zone": { "row": "units", "lane": 3 },
                "playerId": "p1",
            }),
        );
        assert_eq!(result.error, None);
        let after = &result.state;
        // Not lane 3, the one named, as #55 takes (R360): p2's leftmost open one.
        let landed = top(&after.players.p2.units[1]);
        assert_eq!(landed.map(|unit| unit.id.clone()), Some(card.id.clone()));
        assert_eq!(landed.map(|unit| unit.controller), Some(P2));
        assert_eq!(landed.map(|unit| unit.owner), Some(P1));
        assert!(after.players.p1.units.iter().all(Option::is_none));
        assert!(after.players.p2.units[2].is_none());
        assert!(matches_object(
            &of_type(&result.events, GameEventType::CardPlayed),
            &json!([{ "player": "p1", "instanceId": card.id }])
        ));
        assert!(matches_object(
            &of_type(&result.events, GameEventType::Summoned),
            &json!([{ "player": "p2", "instanceId": card.id, "lane": 2 }])
        ));
    }

    #[test]
    fn r3837001_with_no_open_zone_on_the_opponents_side_it_lands_where_the_play_named() {
        let mut state = playing("summoned-for-opponent-full");
        for lane in 1..=5 {
            put_at(&mut state, &plain.id, slot(P2, Row::Units, lane));
        }
        let card = hand_card(&mut state, &summoned_for_opponent().id, P1);

        let after = act(
            &state,
            json!({
                "type": "play",
                "instanceId": card.id,
                "zone": { "row": "units", "lane": 3 },
                "playerId": "p1",
            }),
        );
        let landed = top(&after.players.p1.units[2]);
        assert_eq!(landed.map(|unit| unit.id.clone()), Some(card.id.clone()));
        assert_eq!(landed.map(|unit| unit.controller), Some(P1));
        assert!(
            after
                .players
                .p2
                .units
                .iter()
                .all(|pile| top(pile).is_some_and(|unit| unit.def_id == plain.id))
        );
    }
}

mod r6383000_a_giga_card_summoned_for_the_opponent_needs_its_four_zones_there {
    use super::*;

    /// R5700060's lasting GIGA on p1: every Unit p1 controls enters GIGA, the simplest way to make one so.
    fn hold_lasting_giga(state: &mut GameState) {
        state.players.p1.mods.push(state::PlayerModifier {
            id: "lasting-giga".to_string(),
            expiry: state::ModifierExpiry::Never,
            kind: state::ModifierKind::GigaUnitsAndFieldSpells,
        });
    }

    /// p1 plays the handed-over card naming its own units lane 1.
    fn play_naming_lane_one(state: &GameState, card: &CardInstance) -> ReduceResult {
        let result = act_result(
            state,
            json!({
                "type": "play",
                "instanceId": card.id,
                "zone": { "row": "units", "lane": 1 },
                "playerId": "p1",
            }),
        );
        assert_eq!(result.error, None);
        result
    }

    #[test]
    fn r6383000_a_giga_card_summoned_for_the_opponent_takes_their_leftmost_anchor_with_four_open_zones() {
        let mut state = playing("giga-summoned-for-opponent");
        // p2's leftmost open unit zone is lane 2, but its backrow zone is taken: lane 3 is the first fit.
        put_at(&mut state, &plain.id, slot(P2, Row::Units, 1));
        put_at(&mut state, &field_card().id, slot(P2, Row::Backrow, 2));
        hold_lasting_giga(&mut state);
        let card = hand_card(&mut state, &summoned_for_opponent().id, P1);

        let result = play_naming_lane_one(&state, &card);
        let after = &result.state;
        let landed = top(&after.players.p2.units[2]);
        assert_eq!(landed.map(|unit| unit.id.clone()), Some(card.id.clone()));
        assert_eq!(landed.and_then(|unit| unit.giga), Some(true));
        assert_eq!(landed.map(|unit| unit.controller), Some(P2));
        assert_eq!(landed.map(|unit| unit.owner), Some(P1));
        assert!(after.players.p2.units[1].is_none());
        assert!(after.players.p1.units.iter().all(Option::is_none));
        assert!(after.players.p1.graveyard.iter().all(|gone| gone.id != card.id));
        assert!(matches_object(
            &of_type(&result.events, GameEventType::Summoned),
            &json!([{ "player": "p2", "instanceId": card.id, "lane": 3 }])
        ));
    }

    #[test]
    fn r6383000_with_no_four_zone_fit_on_their_side_it_lands_where_the_play_named() {
        // Three open unit zones, none beside another; then a whole open unit row over a backrow with no fit.
        let boards: [&[(Row, i32)]; 2] = [
            &[(Row::Units, 1), (Row::Units, 3), (Row::Units, 5)],
            &[(Row::Backrow, 2), (Row::Backrow, 4)],
        ];
        for (index, board) in boards.into_iter().enumerate() {
            let mut state = playing(&format!("giga-summoned-for-opponent-no-fit-{index}"));
            for &(row, lane) in board {
                let def = if row == Row::Units {
                    plain.id.clone()
                } else {
                    field_card().id
                };
                put_at(&mut state, &def, slot(P2, row, lane));
            }
            hold_lasting_giga(&mut state);
            let card = hand_card(&mut state, &summoned_for_opponent().id, P1);

            let result = play_naming_lane_one(&state, &card);
            let after = &result.state;
            let landed = top(&after.players.p1.units[0]);
            assert_eq!(
                landed.map(|unit| unit.id.clone()),
                Some(card.id.clone()),
                "board {index}"
            );
            assert_eq!(landed.and_then(|unit| unit.giga), Some(true), "board {index}");
            assert_eq!(landed.map(|unit| unit.controller), Some(P1), "board {index}");
            assert!(
                after.players.p1.graveyard.iter().all(|gone| gone.id != card.id),
                "board {index}: never the graveyard (R3837001)"
            );
            assert!(matches_object(
                &of_type(&result.events, GameEventType::Summoned),
                &json!([{ "player": "p1", "instanceId": card.id, "lane": 1 }])
            ));
        }
    }
}
