//! R667, R10176000: a hand card view's counter and Allure warnings (`counter_warning.rs`, `view_for`) on `cw-`
//! fixtures above 1480 (BUILD §0); Classic #87 Plague Chalice's and Stinkyscape #37 Kwzka's tests have the
//! real cards.

use jackioh_engine::subsystems::fuse::{FuseArgs, fuse};
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::harness::{act_result, both, in_hand, new_game, put_at, slot};

fn def(name: &str, type_: &str, cost: i32, index: i32) -> CardDef {
    json_as(json!({
        "id": format!("cw-{name}"),
        "index": index.to_string(),
        "name": format!("{name} (counterWarning)"),
        "set": "Core",
        "type": type_,
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": cost,
        "base": { "keywords": [], "text": name },
        "radiant": { "keywords": [], "text": name },
    }))
}

/// Counters every play at cost 2, anyone's: a Plague Chalice at 2.
fn counter_field() -> CardDef {
    def("counter-field", "Field Spell", 1, 1481)
}

/// The same as a Trap, answering through `traps.rs`: no warning.
fn counter_trap() -> CardDef {
    def("counter-trap", "Trap", 1, 1482)
}

/// Counters only its controller's opponent at cost 2: a Radiant Chalice.
fn opponents_only() -> CardDef {
    def("opponents-only", "Field Spell", 1, 1483)
}

fn two() -> CardDef {
    def("two", "Spell", 2, 1484)
}

fn one() -> CardDef {
    def("one", "Spell", 1, 1485)
}

fn defs() -> Vec<CardDef> {
    vec![counter_field(), counter_trap(), opponents_only(), two(), one()]
}

/// A never-firing counter on `cardAnnounced`: the warning reads its zone, not its run.
fn announced() -> TriggerDef {
    TriggerDef::new(
        "cw-counter",
        &[GameEventType::CardAnnounced],
        |_ctx, _event| vec![],
    )
    .with_when(|_ctx, _event| false)
}

fn counter(opponent_only: bool) -> Script {
    Script {
        triggers: vec![announced()],
        would_counter: Some(would_counter_hook(move |args| {
            args.cost_paid == 2 && !(opponent_only && args.player == args.controller)
        })),
        ..Script::default()
    }
}

fn scripts() -> IndexMap<String, CardScripts> {
    let mut scripts = IndexMap::new();
    scripts.insert(counter_field().id, both(counter(false)));
    scripts.insert(counter_trap().id, both(counter(false)));
    scripts.insert(opponents_only().id, both(counter(true)));
    scripts.insert(
        two().id,
        both(Script {
            cry: Some(hook(|_ctx| vec![])),
            ..Script::default()
        }),
    );
    scripts.insert(
        one().id,
        both(Script {
            cry: Some(hook(|_ctx| vec![])),
            ..Script::default()
        }),
    );
    scripts
}

/// p1's main phase, each hand holding a (2) and a (1) Spell.
fn playing(seed: &str) -> GameState {
    let mut state = begin_game(&new_game(seed, None)).state;
    let keep: Vec<String> = state.players.p1.hand.iter().map(|c| c.id.clone()).collect();
    state = act_result(
        &state,
        json!({ "type": "mulligan", "keep": keep, "playerId": "p1" }),
    )
    .state;
    let keep: Vec<String> = state.players.p2.hand.iter().map(|c| c.id.clone()).collect();
    state = act_result(
        &state,
        json!({ "type": "mulligan", "keep": keep, "playerId": "p2" }),
    )
    .state;
    let mut catalog = registered_catalog().clone();
    for card in defs() {
        catalog.insert(card.id.clone(), card);
    }
    register_catalog(catalog);
    let mut all = registered_scripts().clone();
    all.extend(scripts());
    register_scripts(all);
    for player in [P1, P2] {
        in_hand(&mut state, &two().id, player, 1);
        in_hand(&mut state, &one().id, player, 1);
    }
    state
}

/// The definitions `player`'s view marks `counteredOnPlay`.
fn warned(view: &PlayerView) -> Vec<String> {
    match &view.you.hand {
        HandView::Cards(hand) => hand
            .iter()
            .filter(|card| card.countered_on_play == Some(true))
            .map(|card| card.def_id.clone())
            .collect(),
        HandView::Count { .. } => vec![],
    }
}

mod r667_the_counter_warning_on_the_viewers_hand {
    use super::*;

    #[test]
    fn r667_marks_each_seats_own_hand_cards_that_a_field_card_would_counter_at_every_price_and_no_others() {
        let mut state = playing("r658-field");
        put_at(&mut state, &counter_field().id, slot(P2, Row::Backrow, 1));

        assert_eq!(warned(&view_for(&state, P1)), vec![two().id]);
        assert_eq!(warned(&view_for(&state, P2)), vec![two().id]);
        // Never `false`: a card it would not counter has no key.
        let HandView::Cards(hand) = view_for(&state, P1).you.hand else {
            panic!("p1 reads its own hand");
        };
        assert!(
            hand.iter()
                .filter(|card| card.def_id != two().id)
                .all(|card| card.countered_on_play.is_none())
        );
        // R97: the opponent's hand is a bare count.
        assert_eq!(
            view_for(&state, P1).opponent.hand,
            HandView::Count {
                count: state.players.p2.hand.len() as i32
            }
        );
    }

    #[test]
    fn r667_a_counter_that_covers_only_its_controllers_opponent_warns_only_them() {
        let mut state = playing("r658-opponent");
        put_at(&mut state, &opponents_only().id, slot(P1, Row::Backrow, 1));

        assert_eq!(warned(&view_for(&state, P1)), Vec::<String>::new());
        assert_eq!(warned(&view_for(&state, P2)), vec![two().id]);
    }

    #[test]
    fn r667_nothing_warns_while_no_card_on_the_field_would_counter_none_at_all_one_in_a_hand_or_a_trap() {
        let none = playing("r658-none");
        assert_eq!(countered_hand_cards(&none, P1).len(), 0);

        let mut held = playing("r658-held");
        in_hand(&mut held, &counter_field().id, P2, 1);
        assert_eq!(warned(&view_for(&held, P1)), Vec::<String>::new());

        // A Trap answers through `traps.rs`, not the trigger dispatch, and face-down is unreadable (R97).
        let mut trapped = playing("r658-trap");
        put_at(&mut trapped, &counter_trap().id, slot(P2, Row::Backrow, 1));
        assert_eq!(warned(&view_for(&trapped, P1)), Vec::<String>::new());
    }

    #[test]
    fn r667_the_warning_is_the_viewers_own_it_is_asked_for_one_hand_and_lists_that_hands_ids() {
        let mut state = playing("r658-ids");
        put_at(&mut state, &counter_field().id, slot(P1, Row::Backrow, 2));
        let ids = |state: &GameState, player: PlayerId| -> Vec<String> {
            state.players[player]
                .hand
                .iter()
                .filter(|card| card.def_id == two().id)
                .map(|card| card.id.clone())
                .collect()
        };

        assert_eq!(
            countered_hand_cards(&state, P1)
                .into_iter()
                .collect::<Vec<String>>(),
            ids(&state, P1)
        );
        assert_eq!(
            countered_hand_cards(&state, P2)
                .into_iter()
                .collect::<Vec<String>>(),
            ids(&state, P2)
        );
    }
}

mod r10176000_the_allure_warning_on_the_viewers_hand {
    use super::*;

    fn field(name: &str, type_: &str, index: i32) -> CardDef {
        def(name, type_, 1, index)
    }

    fn unit(name: &str, cost: Value, index: i32) -> CardDef {
        let mut card = serde_json::to_value(def(name, "Unit", 0, index)).expect("a definition is JSON");
        card["cost"] = cost;
        for face in ["base", "radiant"] {
            card[face]["attack"] = json!(1);
            card[face]["health"] = json!(1);
        }
        json_as(card)
    }

    /// Allures its controller's opponent's Units played for less than `limit`, as Kwzka at that cost.
    fn allurer(limit: i32) -> Script {
        Script {
            triggers: vec![
                TriggerDef::new("cw-allure", &[GameEventType::CardPlayed], |_ctx, _event| vec![])
                    .with_when(|_ctx, _event| false),
            ],
            would_allure: Some(would_allure_hook(move |args| {
                args.player != args.controller
                    && card_type_of(args.state, args.card) == CardType::Unit
                    && args.cost_paid < limit
            })),
            ..Script::default()
        }
    }

    fn under_three() -> CardDef {
        field("under-three", "Field Spell", 1486)
    }

    fn under_two() -> CardDef {
        field("under-two", "Field Spell", 1487)
    }

    fn under_five() -> CardDef {
        field("under-five", "Field Spell", 1488)
    }

    fn allure_trap() -> CardDef {
        field("allure-trap", "Trap", 1489)
    }

    fn unit_two() -> CardDef {
        unit("unit-two", json!(2), 1490)
    }

    fn swell() -> CardDef {
        unit("swell", json!({ "base": 2, "embiggen": 4 }), 1491)
    }

    fn dealt(seed: &str) -> GameState {
        let mut state = playing(seed);
        let mut catalog = registered_catalog().clone();
        for card in [
            under_three(),
            under_two(),
            under_five(),
            allure_trap(),
            unit_two(),
            swell(),
        ] {
            catalog.insert(card.id.clone(), card);
        }
        register_catalog(catalog);
        let mut all = registered_scripts().clone();
        all.insert(under_three().id, both(allurer(3)));
        all.insert(under_two().id, both(allurer(2)));
        all.insert(under_five().id, both(allurer(5)));
        all.insert(allure_trap().id, both(allurer(5)));
        register_scripts(all);
        for player in [P1, P2] {
            // The dealt hand has cheap Units of its own.
            state.players[player]
                .hand
                .retain(|card| card.def_id.starts_with("cw-"));
            in_hand(&mut state, &unit_two().id, player, 1);
        }
        state
    }

    fn hand(state: &GameState, player: PlayerId) -> Vec<CardView> {
        match view_for(state, player).you.hand {
            HandView::Cards(hand) => hand,
            HandView::Count { .. } => panic!("{player:?} reads its own hand"),
        }
    }

    fn allured(state: &GameState, player: PlayerId) -> Vec<String> {
        hand(state, player)
            .into_iter()
            .filter(|card| card.allured_on_play == Some(true))
            .map(|card| card.def_id)
            .collect()
    }

    #[test]
    fn r10176000_marks_only_the_viewers_own_hand_and_the_key_is_absent_otherwise() {
        let mut state = dealt("r10176000-own");
        assert_eq!(allured_hand_cards(&state, P1).len(), 0);
        put_at(&mut state, &under_three().id, slot(P2, Row::Backrow, 1));

        assert_eq!(allured(&state, P1), vec![unit_two().id]);
        assert_eq!(allured(&state, P2), Vec::<String>::new());
        assert!(
            hand(&state, P1)
                .iter()
                .filter(|card| card.def_id != unit_two().id)
                .all(|card| card.allured_on_play.is_none())
        );
        // R97: the opponent's hand is a bare count, whoever looks.
        assert_eq!(
            view_for(&state, P2).opponent.hand,
            HandView::Count {
                count: state.players.p1.hand.len() as i32
            }
        );
    }

    #[test]
    fn r10176000_a_price_a_counter_would_take_is_not_an_allured_price() {
        let mut state = dealt("r10176000-counter");
        in_hand(&mut state, &swell().id, P1, 1);
        put_at(&mut state, &under_five().id, slot(P2, Row::Backrow, 1));
        assert_eq!(allured(&state, P1), vec![unit_two().id, swell().id]);

        // Countered at (2), its one price for `unit_two` and one of `swell`'s two.
        put_at(&mut state, &counter_field().id, slot(P2, Row::Backrow, 2));
        assert_eq!(allured(&state, P1), Vec::<String>::new());
        let countered = warned(&view_for(&state, P1));
        assert!(countered.contains(&unit_two().id));
        assert!(!countered.contains(&swell().id));
    }

    #[test]
    fn r10176000_a_holder_in_a_hand_or_face_down_marks_nothing() {
        let mut held = dealt("r10176000-held");
        in_hand(&mut held, &under_five().id, P2, 1);
        assert_eq!(allured(&held, P1), Vec::<String>::new());

        let mut trapped = dealt("r10176000-trap");
        put_at(&mut trapped, &allure_trap().id, slot(P2, Row::Backrow, 1));
        assert_eq!(allured(&trapped, P1), Vec::<String>::new());

        // R783004: a Field Spell set face-down is as unreadable (R97).
        let mut set = dealt("r10176000-set");
        let id = put_at(&mut set, &under_five().id, slot(P2, Row::Backrow, 1)).id;
        assert_eq!(allured(&set, P1), vec![unit_two().id]);
        find_instance_mut(&mut set, &id).expect("on the field").set_as = Some(SetAs {
            reveal: RevealAt::Cloaked,
            set_turn: 1,
            echo: None,
            revealing: None,
        });
        assert_eq!(allured(&set, P1), Vec::<String>::new());
    }

    #[test]
    fn r10176000_a_fusion_warns_when_an_ingredient_would() {
        for (kept, ingredient) in [(under_two(), under_three()), (under_three(), under_two())] {
            let mut state = dealt("r10176000-fused");
            let target = put_at(&mut state, &kept.id, slot(P2, Row::Backrow, 1));
            let phantom = new_instance(&mut state, &ingredient.id, P2, Zone::Gone { player: P2 });
            let mut events = Vec::new();
            let mut rng = Rng::new(&state.seed, state.rng_cursor);
            fuse(
                &mut EngineSink::new(&mut state, &mut events, &mut rng),
                FuseArgs {
                    ingredients: vec![phantom],
                    target: Some(target),
                    ..FuseArgs::default()
                },
            )
            .expect("the fusion");
            assert_eq!(allured(&state, P1), vec![unit_two().id], "kept {}", kept.id);
        }
    }
}
