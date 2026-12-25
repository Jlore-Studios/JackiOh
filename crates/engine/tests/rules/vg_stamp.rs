//! VG stamped numbers and Spell Damage (B6, B8, B12; R5865303, R5865304, R5865308).

use jackioh_engine::effects::{
    self, AddLibraryCopiesArgs, AddPlayCopiesArgs, AddToHandArgs, PlayerSpec, ShuffleIntoArgs, StampArgs,
    StampRandom, TargetSpec, copied_numbers,
};
use jackioh_engine::query::{improved_by_spell_damage, stamped_number};
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::harness::{Bench, both, setup_catalog};

const JOLT: &str = "vg-stamp-jolt";
const SAGE: &str = "vg-stamp-sage";
/// An X-cost Spell, as VG #62.1 is, and one whose effect is drawn as it enters a hand, as VG #75's is.
const BOLT: &str = "vg-stamp-x-bolt";
const POTION: &str = "vg-stamp-potion";

const MANA: i32 = 10;
const DAMAGE: i32 = 3;
const HEAL: i32 = 2;
const EFFECTS: i32 = 4;
const BASE_STEP: i32 = 1;

fn card(index: u32, id: &str, type_: &str, keywords: Value) -> CardDef {
    let face = if type_ == "Unit" {
        json!({ "attack": 1, "health": 9, "keywords": keywords, "text": id })
    } else {
        json!({ "keywords": keywords, "text": id })
    };
    json_as(json!({
        "id": id,
        "index": index.to_string(),
        "name": format!("{id} (VG stamp fixture)"),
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

fn register() {
    setup_catalog();
    let mut catalog: CardDefs = registered_catalog().clone();
    for def in [
        card(5865303, JOLT, "Spell", json!([])),
        card(5865304, SAGE, "Unit", json!([{ "kind": "Spell Damage", "n": 1 }])),
        card(8973000, POTION, "Spell", json!([])),
    ] {
        catalog.insert(def.id.clone(), def);
    }
    let mut bolt = card(8973001, BOLT, "Spell", json!([]));
    bolt.cost = jackioh_engine::wire::CardCost::X;
    catalog.insert(BOLT.to_string(), bolt);
    register_catalog(catalog);
    let mut scripts: IndexMap<String, CardScripts> = registered_scripts().clone();
    for id in [JOLT, SAGE, BOLT] {
        scripts.insert(id.to_string(), both(Script::default()));
    }
    let potion = Script {
        enters_hand: Some(hook(|_ctx| {
            vec![effects::stamp(StampArgs {
                random: Some(StampRandom {
                    key: "effect".to_string(),
                    count: EFFECTS,
                }),
                ..Default::default()
            })]
        })),
        ..Script::default()
    };
    scripts.insert(POTION.to_string(), both(potion));
    register_scripts(scripts);
}

fn board(seed: &str, field: Value) -> Scenario {
    register();
    let mut s = scenario(json!({
        "seed": seed,
        "p1": { "field": field, "library": [JOLT, JOLT, JOLT], "mana": MANA },
        "p2": { "library": [JOLT, JOLT, JOLT], "mana": MANA },
    }));
    for player in [P1, P2] {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s
}

/// One effect for P1 outside any card, then settle; returns the rng draws it made.
fn run(s: &mut Scenario, effect: Effect) -> u32 {
    let state = s.state_mut();
    let before = state.rng_cursor;
    let mut bench = Bench::new(state);
    {
        let mut engine = bench.sink(state);
        {
            let mut ctx = make_context(
                &mut engine,
                None,
                HookOptions {
                    controller: Some(P1),
                    ..Default::default()
                },
            );
            (effect.apply)(&mut ctx);
        }
        settle(&mut engine, Default::default());
    }
    state.rng_cursor = bench.rng.cursor();
    state.rng_cursor - before
}

fn numbers(pairs: &[(&str, i32)]) -> IndexMap<String, i32> {
    pairs
        .iter()
        .map(|(key, value)| ((*key).to_string(), *value))
        .collect()
}

fn newest_in_hand(s: &Scenario) -> String {
    s.hand(P1).last().expect("a card in hand").id.clone()
}

mod r5865303_numbers_printed_as_a_card_is_made {
    use super::*;

    #[test]
    fn r5865303_the_made_card_carries_its_numbers_and_its_owner_sees_them() {
        let mut s = board("vg-stamp-made", json!([]));
        run(
            &mut s,
            effects::add_to_hand(AddToHandArgs {
                def_id: Some(JOLT.to_string()),
                stamped: Some(numbers(&[("damage", DAMAGE), ("heal", HEAL)])),
                ..Default::default()
            }),
        );
        let id = newest_in_hand(&s);
        assert_eq!(stamped_number(s.card(&id), "damage"), Some(DAMAGE));
        assert_eq!(stamped_number(s.card(&id), "heal"), Some(HEAL));
        assert_eq!(stamped_number(s.card(&id), "cost"), None);
        let HandView::Cards(hand) = s.view(P1).you.hand else {
            panic!("the owner reads their hand");
        };
        let shown = hand.iter().find(|card| card.instance_id == id).expect("shown");
        assert_eq!(
            shown.stamped,
            Some(numbers(&[("damage", DAMAGE), ("heal", HEAL)]))
        );
        assert!(matches!(s.view(P2).opponent.hand, HandView::Count { .. }));
    }

    #[test]
    fn r5865303_a_copy_keeps_the_numbers() {
        let mut s = board("vg-stamp-copy", json!([]));
        run(
            &mut s,
            effects::add_to_hand(AddToHandArgs {
                def_id: Some(JOLT.to_string()),
                stamped: Some(numbers(&[("damage", DAMAGE)])),
                ..Default::default()
            }),
        );
        let original = newest_in_hand(&s);
        run(
            &mut s,
            effects::add_to_hand(AddToHandArgs {
                copy_of: Some(original.clone()),
                ..Default::default()
            }),
        );
        let copy = newest_in_hand(&s);
        assert_ne!(copy, original);
        assert_eq!(stamped_number(s.card(&copy), "damage"), Some(DAMAGE));
    }

    #[test]
    fn r5865303_an_unstamped_card_serializes_without_the_field() {
        let mut s = board("vg-stamp-none", json!([]));
        run(
            &mut s,
            effects::add_to_hand(AddToHandArgs {
                def_id: Some(JOLT.to_string()),
                ..Default::default()
            }),
        );
        let id = newest_in_hand(&s);
        let json = serde_json::to_value(s.card(&id)).expect("serializes");
        assert!(json.get("stamped").is_none());
    }
}

mod r5865304_an_effect_fixed_at_random_as_the_card_is_made {
    use super::*;

    fn made_with_random(seed: &str) -> (Scenario, String, u32) {
        let mut s = board(seed, json!([]));
        let draws = run(
            &mut s,
            effects::add_to_hand(AddToHandArgs {
                def_id: Some(JOLT.to_string()),
                stamp_random: Some(StampRandom {
                    key: "effect".to_string(),
                    count: EFFECTS,
                }),
                ..Default::default()
            }),
        );
        let id = newest_in_hand(&s);
        (s, id, draws)
    }

    #[test]
    fn r5865304_one_of_the_effects_is_printed_and_the_same_seed_prints_the_same() {
        let (s, id, _) = made_with_random("vg-stamp-random");
        let pick = stamped_number(s.card(&id), "effect").expect("fixed");
        assert!((0..EFFECTS).contains(&pick));
        let (again, again_id, _) = made_with_random("vg-stamp-random");
        assert_eq!(stamped_number(again.card(&again_id), "effect"), Some(pick));
    }

    #[test]
    fn r5865304_a_later_stamp_does_not_roll_again() {
        let (mut s, id, _) = made_with_random("vg-stamp-kept");
        let pick = stamped_number(s.card(&id), "effect");
        let draws = run(
            &mut s,
            effects::stamp(StampArgs {
                target: Some(TargetSpec::Instance {
                    instance_id: id.clone(),
                }),
                random: Some(StampRandom {
                    key: "effect".to_string(),
                    count: EFFECTS,
                }),
                ..Default::default()
            }),
        );
        assert_eq!(draws, 0);
        assert_eq!(stamped_number(s.card(&id), "effect"), pick);
    }

    #[test]
    fn r5865304_an_unstamped_card_is_fixed_when_stamped_later_and_one_effect_draws_nothing() {
        let mut s = board("vg-stamp-late", json!([]));
        run(
            &mut s,
            effects::add_to_hand(AddToHandArgs {
                def_id: Some(JOLT.to_string()),
                ..Default::default()
            }),
        );
        let id = newest_in_hand(&s);
        let draws = run(
            &mut s,
            effects::stamp(StampArgs {
                target: Some(TargetSpec::Instance {
                    instance_id: id.clone(),
                }),
                random: Some(StampRandom {
                    key: "effect".to_string(),
                    count: 1,
                }),
                ..Default::default()
            }),
        );
        assert_eq!(draws, 0);
        assert_eq!(stamped_number(s.card(&id), "effect"), Some(0));
    }
}

mod r5865308_improved_by_spell_damage_beyond_damage {
    use super::*;

    #[test]
    fn r5865308_a_number_rises_by_its_players_spell_damage() {
        let s = board("vg-stamp-sd", json!([SAGE, SAGE]));
        assert_eq!(improved_by_spell_damage(s.state(), P1, BASE_STEP), BASE_STEP + 2);
        assert_eq!(improved_by_spell_damage(s.state(), P2, BASE_STEP), BASE_STEP);
    }

    #[test]
    fn r5865308_never_below_zero() {
        let s = board("vg-stamp-zero", json!([]));
        assert_eq!(improved_by_spell_damage(s.state(), P1, -BASE_STEP), 0);
    }
}

mod r8973000_a_copy_keeps_the_numbers_printed_on_its_card {
    use super::*;
    use jackioh_engine::play_counts::record_play;
    use jackioh_engine::recursion_log::RecursionLog;
    use jackioh_engine::subsystems::combo_index::step_e;
    use jackioh_engine::{ShippedCatalog, with_shipped};

    const COST: i32 = 4;
    const EFFECT: i32 = 2;
    /// A hand's cap (§2.4).
    const FULL: usize = 10;

    fn bolt_numbers() -> IndexMap<String, i32> {
        numbers(&[("cost", COST), ("damage", DAMAGE)])
    }

    /// A card of P1's hand with `stamped` printed on it; its X is unset, so a copy's comes from the stamp.
    fn held(s: &mut Scenario, def_id: &str, stamped: Option<IndexMap<String, i32>>) -> String {
        run(
            s,
            effects::add_to_hand(AddToHandArgs {
                def_id: Some(def_id.to_string()),
                ..Default::default()
            }),
        );
        let id = newest_in_hand(s);
        s.card_mut(&id).stamped = stamped;
        id
    }

    fn numbers_and_x(card: &CardInstance) -> (Option<IndexMap<String, i32>>, Option<i32>) {
        (card.stamped.clone(), card.fixed_x)
    }

    fn copy_of(id: &str) -> AddToHandArgs {
        AddToHandArgs {
            copy_of: Some(id.to_string()),
            ..Default::default()
        }
    }

    fn by_definition(s: &Scenario, id: &str) -> AddToHandArgs {
        let def_id = s.card(id).def_id.clone();
        AddToHandArgs {
            copied_stamp: copied_numbers(s.state(), id, &def_id),
            def_id: Some(def_id),
            ..Default::default()
        }
    }

    /// P1's face-up play of `card`, logged as a game that keeps the recursion log does (R4589000).
    fn log_play(s: &mut Scenario, id: &str) {
        let card = s.card(id).clone();
        let state = s.state_mut();
        state.players[P1]
            .recursion
            .get_or_insert_with(RecursionLog::default);
        state.players[P1].turn_log.played_ids.push(card.id.clone());
        record_play(state, P1, &card);
    }

    #[test]
    fn r8973000_a_hand_copy_takes_the_stamped_cost_as_its_x() {
        let mut s = board("vg-numbers-hand", json!([]));
        let id = held(&mut s, BOLT, Some(bolt_numbers()));
        for args in [copy_of(&id), by_definition(&s, &id)] {
            run(&mut s, effects::add_to_hand(args.clone()));
            let copy = s.card(newest_in_hand(&s)).clone();
            assert_eq!(numbers_and_x(&copy), (Some(bolt_numbers()), Some(COST)));
            assert_eq!(effective_cost(s.state(), &copy, Default::default()), COST);
            let plays: Vec<Value> = legal_actions(s.state(), P1)
                .iter()
                .map(|action| serde_json::to_value(action).expect("JSON"))
                .filter(|action| action["type"] == "play" && action["instanceId"] == json!(copy.id))
                .collect();
            assert!(!plays.is_empty());
            assert!(plays.iter().all(|play| play.get("x").is_none()), "{plays:?}");

            // A stated price is the copy's price: no X is set.
            run(
                &mut s,
                effects::add_to_hand(AddToHandArgs {
                    cost_override: Some(0),
                    ..args
                }),
            );
            let priced = s.card(newest_in_hand(&s)).clone();
            assert_eq!(numbers_and_x(&priced), (Some(bolt_numbers()), None));
        }
    }

    #[test]
    fn r8973000_a_copy_by_definition_keeps_the_numbers_and_draws_nothing() {
        let mut s = board("vg-numbers-potion", json!([]));
        let id = held(&mut s, POTION, Some(numbers(&[("effect", EFFECT)])));
        let args = by_definition(&s, &id);
        assert_eq!(run(&mut s, effects::add_to_hand(args)), 0, "no effect drawn");
        assert_eq!(stamped_number(s.card(newest_in_hand(&s)), "effect"), Some(EFFECT));
        // The card named is no longer that definition: nothing to keep.
        assert_eq!(copied_numbers(s.state(), &id, JOLT), None);
        assert_eq!(copied_numbers(s.state(), "gone", POTION), None);
    }

    #[test]
    fn r8973000_a_burned_copy_keeps_the_numbers_and_no_x() {
        let mut s = board("vg-numbers-burned", json!([]));
        let id = held(&mut s, BOLT, Some(bolt_numbers()));
        while s.hand(P1).len() < FULL {
            held(&mut s, JOLT, None);
        }
        for args in [copy_of(&id), by_definition(&s, &id)] {
            run(&mut s, effects::add_to_hand(args));
            assert_eq!(s.hand(P1).len(), FULL);
            let pile = s.pile(P1, "graveyard");
            let burned = pile.last().expect("burned");
            assert_eq!(numbers_and_x(burned), (Some(bolt_numbers()), None));
        }
    }

    #[test]
    fn r8973000_a_copy_shuffled_into_a_deck_keeps_the_numbers() {
        let mut s = board("vg-numbers-shuffled", json!([]));
        let id = held(&mut s, BOLT, Some(bolt_numbers()));
        for by_id in [true, false] {
            let args = ShuffleIntoArgs {
                def_id: BOLT.to_string(),
                count: 1,
                copy_of: by_id.then(|| id.clone()),
                copied_stamp: (!by_id).then(bolt_numbers),
                position: Some(jackioh_engine::ownership::LibraryEnd::Top),
                ..Default::default()
            };
            run(&mut s, effects::shuffle_into(args));
            let shuffled = s.pile(P1, "library").first().cloned().expect("on top");
            assert_eq!(numbers_and_x(&shuffled), (Some(bolt_numbers()), Some(COST)));
            run(&mut s, effects::draw(json_as(json!({ "count": 1 }))));
            let drawn = s.card(&shuffled.id).clone();
            assert_eq!(drawn.zone, Zone::Hand { player: P1 });
            assert_eq!(numbers_and_x(&drawn), (Some(bolt_numbers()), Some(COST)));
        }
    }

    #[test]
    fn r8973000_a_copy_of_a_card_in_a_deck_keeps_the_numbers() {
        let mut s = board("vg-numbers-library", json!([]));
        run(
            &mut s,
            effects::shuffle_into(ShuffleIntoArgs {
                def_id: BOLT.to_string(),
                count: 1,
                copied_stamp: Some(bolt_numbers()),
                ..Default::default()
            }),
        );
        let every = i32::try_from(s.pile(P1, "library").len()).expect("small");
        run(
            &mut s,
            effects::add_library_copies(AddLibraryCopiesArgs {
                of: PlayerSpec::SelfSide,
                count: every,
                brittle: None,
                cost_mod: None,
            }),
        );
        let copy = s
            .hand(P1)
            .into_iter()
            .find(|card| card.def_id == BOLT)
            .expect("copied");
        assert_eq!(numbers_and_x(&copy), (Some(bolt_numbers()), Some(COST)));
    }

    fn last_play() -> Effect {
        effects::add_play_copies(AddPlayCopiesArgs {
            of: PlayerSpec::SelfSide,
            last: Some(1),
            last_turn: None,
            copies: None,
            cost_mod: None,
        })
    }

    #[test]
    fn r8973000_a_copy_from_the_play_log_keeps_the_numbers() {
        let mut s = board("vg-numbers-log", json!([]));
        let id = held(&mut s, BOLT, Some(bolt_numbers()));
        log_play(&mut s, &id);
        run(&mut s, last_play());
        assert_eq!(
            numbers_and_x(s.card(newest_in_hand(&s))),
            (Some(bolt_numbers()), Some(COST))
        );
        let last = jackioh_engine::query::last_face_up_played(s.state(), P1).expect("recorded");
        assert_eq!(last.stamped, Some(bolt_numbers()));
    }

    #[test]
    fn r8973000_combo_index_copies_the_numbers() {
        let mut s = board("vg-numbers-combo", json!([]));
        let id = held(&mut s, BOLT, Some(bolt_numbers()));
        log_play(&mut s, &id);
        run(&mut s, step_e());
        let copy = newest_in_hand(&s);
        assert_ne!(copy, id);
        assert_eq!(numbers_and_x(s.card(&copy)), (Some(bolt_numbers()), Some(COST)));
    }

    #[test]
    fn r8973000_an_unstamped_play_logs_no_field() {
        let mut s = board("vg-numbers-plain", json!([]));
        let id = held(&mut s, JOLT, None);
        log_play(&mut s, &id);
        let side = serde_json::to_value(&s.state().players[P1]).expect("JSON");
        for record in [
            &side["recursion"]["played"][0],
            &side["gameLog"]["lastFaceUpPlay"],
        ] {
            assert_eq!(record["defId"], JOLT);
            assert!(record.get("stamped").is_none());
        }
    }

    #[test]
    fn r8973000_a_set_x_without_a_stamp_is_still_dropped() {
        let mut s = board("vg-numbers-set-x", json!([]));
        let id = held(&mut s, BOLT, None);
        s.card_mut(&id).fixed_x = Some(COST);
        for args in [copy_of(&id), by_definition(&s, &id)] {
            run(&mut s, effects::add_to_hand(args));
            assert_eq!(numbers_and_x(s.card(newest_in_hand(&s))), (None, None));
        }
        // Numbers with no `cost` name no X.
        let id = held(&mut s, BOLT, Some(numbers(&[("damage", DAMAGE)])));
        run(&mut s, effects::add_to_hand(copy_of(&id)));
        assert_eq!(s.card(newest_in_hand(&s)).fixed_x, None);
    }

    /// R767000: only `copyOf`'s hand copy carried them, without the X.
    #[test]
    fn r8973000_an_older_catalog_folds_without_the_numbers() {
        register();
        let older: &'static ShippedCatalog = Box::leak(Box::new(
            ShippedCatalog::new(
                "v-before-8973",
                registered_catalog().clone(),
                registered_scripts().clone(),
            )
            .with_copies_dropping_numbers(),
        ));
        with_shipped(Some(older), || {
            let mut s = board("vg-numbers-older", json!([]));
            let id = held(&mut s, BOLT, Some(bolt_numbers()));
            assert_eq!(copied_numbers(s.state(), &id, BOLT), None);
            run(&mut s, effects::add_to_hand(copy_of(&id)));
            assert_eq!(
                numbers_and_x(s.card(newest_in_hand(&s))),
                (Some(bolt_numbers()), None)
            );
            run(
                &mut s,
                effects::shuffle_into(ShuffleIntoArgs {
                    def_id: BOLT.to_string(),
                    count: 1,
                    copy_of: Some(id.clone()),
                    ..Default::default()
                }),
            );
            let pile = s.pile(P1, "library");
            let shuffled = pile.iter().find(|card| card.def_id == BOLT).expect("shuffled in");
            assert_eq!(numbers_and_x(shuffled), (None, None));
            log_play(&mut s, &id);
            assert!(
                !serde_json::to_string(&s.state().players[P1].recursion)
                    .expect("JSON")
                    .contains("stamped")
            );
            assert!(
                !serde_json::to_string(&s.state().players[P1].game_log)
                    .expect("JSON")
                    .contains("stamped")
            );
            for effect in [last_play(), step_e()] {
                run(&mut s, effect);
                assert_eq!(numbers_and_x(s.card(newest_in_hand(&s))), (None, None));
            }
        });
    }
}
