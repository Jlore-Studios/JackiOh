//! What `viewFor` hands each seat about cards it may not read (SPEC §9.1, §10.8, R33, R35, R60, R97, R119, R177,
//! R222, R223, R224, R242, R243, R265; SURFACE §4.1, §8).

use std::sync::atomic::{AtomicU32, Ordering};

use jackioh_engine::effects::{choose_mode, remember};
use jackioh_engine::subsystems::fuse::{FuseArgs, fuse};
use jackioh_engine::subsystems::hero_power::power_of;
use jackioh_engine::testkit::*;

/// A seed on which a base #95's one roll is the 2-less discount in the game `game` builds (R28); searched, as the roll's place in the effect table moves.
fn discount_seed(game: impl Fn(&str) -> Scenario) -> String {
    let label = jackioh_engine::subsystems::CHAOS_EFFECTS
        .iter()
        .find(|effect| effect.name == "discount")
        .map(|effect| effect.label)
        .unwrap_or_default();
    seed_where("chaos-discount", |seed| {
        game(seed)
            .events()
            .iter()
            .find_map(|event| match event {
                GameEvent::ChaosRolled { effects, .. } => Some(effects.iter().all(|rolled| rolled == label)),
                _ => None,
            })
            .unwrap_or(false)
    })
}

const HIDDEN: &str = "hidden";

const GARY: &str = "core-004";
const STOCKPILE: &str = "core-005";
const HIT_JOB: &str = "core-016";
const MENACE: &str = "core-019";
const MATH_EQUATION: &str = "core-031";
const SHEEPISH: &str = "core-041";
const SPEK: &str = "core-048";
const OUTBREAK: &str = "classic-039";
const TWINSPELL: &str = "core-079";
const SEVEN_SEVEN: &str = "core-025";
const LUNAR_ECLIPSE: &str = "core-035";
const MAGIC_JAMMED: &str = "core-036";
const SELECTIVE_BREEDING: &str = "core-042";
const MR_VANILLA: &str = "core-008";
const SPECIESIST: &str = "core-002";
const TRANSMOGULATE: &str = "core-083";
const UNLICENSED: &str = "core-085";
const COLLATERAL: &str = "core-034";
const CORPSE_EATER: &str = "core-089";
const COMBO_INDEX: &str = "core-093";
const CALL_TO_CHAOS: &str = "core-095";
const MY_PAWN: &str = "core-096";
const GLOWY: &str = "core-026";
const GIGA: &str = "core-029";
const GIFTED: &str = "core-064";
const SORCERER: &str = "core-068";
const MASK: &str = "core-065";
const HONEYPOT: &str = "core-060";
const PILE_ON: &str = "classic-060";
const CALL_TO_ARMS: &str = "core-069";
const MOTHS: &str = "core-009";
const BLOOD_RIDDEN: &str = "core-027";
const ZEPHYRS: &str = "core-097";
const HEROIC_POWER: &str = "core-098";
const DREAM: &str = "core-023";
const KNOCKOFF: &str = "core-028";

fn events_of(view: &PlayerView, type_: GameEventType) -> Vec<GameEvent> {
    view.events
        .iter()
        .filter(|event| event.event_type() == type_)
        .cloned()
        .collect()
}

/// R1074000: the game as one duel of a Duos match sees it, both sides on Duos life (§13.4), where a hand card can leave by a pass (B20).
fn as_a_duel(s: &mut Scenario) {
    for player in PLAYER_IDS {
        s.state_mut().players[player].duos = Some(DuosLife {
            pool: DUOS_POOL_HEALTH,
            pool_cap: DUOS_POOL_HEALTH,
            spent: false,
            own_start: None,
        });
    }
}

fn indistinguishable(viewer: PlayerId, a: &Scenario, b: &Scenario) {
    let types = |s: &Scenario| -> Vec<GameEventType> {
        s.view(viewer).events.iter().map(GameEvent::event_type).collect()
    };
    assert_eq!(types(b), types(a));
    assert_eq!(b.view(viewer), a.view(viewer));
}

fn json_of(value: &impl serde::Serialize) -> Value {
    serde_json::to_value(value).expect("a view serializes")
}

fn json_text(value: &impl serde::Serialize) -> String {
    serde_json::to_string(value).expect("a view serializes")
}

fn matches_any(text: &str, alternatives: &[&str]) -> bool {
    alternatives.iter().any(|alternative| text.contains(alternative))
}

fn prompt_for_viewer(pending: Option<PendingView>, what: &str, refusal: &str) -> PendingPromptView {
    match must(pending, what) {
        PendingView::ForYou(prompt) => prompt,
        PendingView::Elsewhere(_) => panic!("{refusal}"),
    }
}

mod r177_a_prompt_option_that_offers_a_face_down_card {
    use super::*;

    #[test]
    fn r177_r33_an_echo_repeats_target_prompt_names_an_enemy_face_down_trap_by_id_only_no_def_id_and_no_name_in_its_label_or_key()
     {
        jackioh_cards::register_all();
        let mut s = scenario(json!({
            // Arbitrary seed: nothing random decides this test (#848).
            "seed": "hunt-l10-echo",
            "p1": { "hand": [TWINSPELL, OUTBREAK, STOCKPILE], "mana": 10, "library": [HIT_JOB, HIT_JOB] },
            "p2": {
                "field": [MENACE],
                "backrow": [
                    { "def": MY_PAWN, "lane": 1 },
                    { "def": SHEEPISH, "lane": 2 },
                ],
                "hand": [STOCKPILE],
                "library": [HIT_JOB],
            },
        }));
        let pawn = must(s.backrow("p2", 1), "p2's lane-1 trap");
        let sheep = must(s.backrow("p2", 2), "p2's lane-2 trap");
        let menace = must(s.unit("p2", 1), "p2's unit");

        s.play(TWINSPELL, json!({}));
        s.activate(TWINSPELL, json!({}));
        s.play(
            OUTBREAK,
            json!({ "targets": [{ "pick": "instance", "instanceId": menace.id }] }),
        );

        // The Echo repeat asks again (R81) and offers p2's two face-down traps.
        let view = s.view("p1");
        assert_eq!(
            json_of(&view.opponent.backrow[0]),
            json!({ "faceDown": true, "cost": 1 })
        );
        let pending = prompt_for_viewer(
            view.pending.clone(),
            "p1's Echo prompt",
            "the Echo prompt should be p1's",
        );
        let trap_options: Vec<&PendingOption> = pending
            .options
            .iter()
            .filter(|option| {
                option.instance_id.as_deref() == Some(pawn.id.as_str())
                    || option.instance_id.as_deref() == Some(sheep.id.as_str())
            })
            .collect();
        assert_eq!(trap_options.len(), 2);
        for option in &trap_options {
            assert!(option.def_id.is_none());
            assert!(!matches_any(&option.label, &["Pawn", "Sheepish", "core-0"]));
            assert!(!matches_any(&option.key, &["Pawn", "Sheepish", "core-0"]));
        }
        s.answer(json!([{ "pick": "instance", "instanceId": sheep.id }]));
        assert_eq!(s.card(&sheep).controller, PlayerId::P1);
    }
}

mod r177_a_card_replaced_where_the_viewer_cannot_see_it {
    use super::*;

    #[test]
    fn r177_r35_transmogulates_transformed_events_name_no_replaced_library_card_or_face_down_trap() {
        jackioh_cards::register_all();
        let mut s = scenario(json!({
            "seed": "hunt-l10-transmogulate",
            "p1": {
                "hand": [TRANSMOGULATE, STOCKPILE],
                "backrow": [{ "def": SHEEPISH, "lane": 1 }],
                "library": ["core-025", "core-002", "core-030"],
            },
            "p2": { "hand": [STOCKPILE], "library": [HIT_JOB] },
        }));

        s.play(TRANSMOGULATE, json!({ "embiggen": true }));

        // p2's view: those three, the trap, and p1's Stockpile, which Transmogulate replaces too (R365).
        let expect_hidden = PerPlayer {
            p1: 3usize,
            p2: 5usize,
        };
        for viewer in [PlayerId::P1, PlayerId::P2] {
            let into_hidden: Vec<(String, String)> = events_of(&s.view(viewer), GameEventType::Transformed)
                .into_iter()
                .filter_map(|event| match event {
                    GameEvent::Transformed {
                        instance_id,
                        from_def_id,
                        new_instance_id,
                        ..
                    } if new_instance_id == HIDDEN => Some((instance_id, from_def_id)),
                    _ => None,
                })
                .collect();
            assert_eq!(into_hidden.len(), expect_hidden[viewer]);
            for (instance_id, from_def_id) in &into_hidden {
                assert_eq!((instance_id.as_str(), from_def_id.as_str()), (HIDDEN, HIDDEN));
            }
        }
        let own = events_of(&s.view("p1"), GameEventType::Transformed)
            .into_iter()
            .filter(|event| matches!(event, GameEvent::Transformed { from_def_id, .. } if from_def_id == SHEEPISH))
            .count();
        assert_eq!(own, 1);
    }
}

mod r177_a_cost_change_on_a_card_the_viewer_may_not_read {
    use super::*;

    fn combo_index_game(held: &[&str]) -> Scenario {
        let mut hand = vec![SPEK];
        hand.extend_from_slice(held);
        let mut s = scenario(json!({
            "seed": "hunt-l10-combo",
            "p1": { "backrow": [COMBO_INDEX], "hand": hand, "library": [HIT_JOB, HIT_JOB] },
            "p2": { "hand": [STOCKPILE], "library": [HIT_JOB, HIT_JOB] },
        }));
        s.play(SPEK, json!({})).end_turn();
        s
    }

    #[test]
    fn r177_grade_ds_discount_does_not_tell_the_opponent_what_p1s_hidden_hand_cards_cost() {
        jackioh_cards::register_all();
        let a = combo_index_game(&["core-025", "core-030"]);
        let b = combo_index_game(&["core-020", "core-011"]);

        assert_eq!(events_of(&a.view("p2"), GameEventType::CostChanged).len(), 2);
        assert_eq!(events_of(&b.view("p2"), GameEventType::CostChanged).len(), 2);
        assert_eq!(b.view("p2"), a.view("p2"));
        assert!(
            events_of(&a.view("p1"), GameEventType::CostChanged)
                .iter()
                .all(|event| matches!(event, GameEvent::CostChanged { instance_id, cost, .. } if instance_id != HIDDEN && *cost >= 0))
        );
    }

    /// A game on a seed whose #95 rolls the 2-less discount.
    fn chaos_discount_game(library: &[&str]) -> Scenario {
        let seed = discount_seed(|seed| discount_game_on(seed, library));
        discount_game_on(&seed, library)
    }

    fn discount_game_on(seed: &str, library: &[&str]) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [CALL_TO_CHAOS, STOCKPILE], "mana": 10, "library": library },
            "p2": { "hand": [STOCKPILE], "library": [HIT_JOB] },
        }));
        s.play(CALL_TO_CHAOS, json!({}));
        s
    }

    #[test]
    fn r177_call_to_chaoss_library_discount_does_not_reveal_the_librarys_order_to_either_player() {
        jackioh_cards::register_all();
        let a = chaos_discount_game(&["core-025", "core-002"]);
        let b = chaos_discount_game(&["core-002", "core-025"]);

        assert_eq!(events_of(&a.view("p1"), GameEventType::CostChanged).len(), 3);
        assert_eq!(b.view("p1"), a.view("p1"));
        assert_eq!(b.view("p2"), a.view("p2"));
    }
}

mod r177_identities_an_event_carries_outside_its_redacted_fields {
    use super::*;

    #[test]
    fn r177_r97_destroyed_killer_id_does_not_name_a_killer_that_now_sits_in_the_opponents_hand() {
        jackioh_cards::register_all();
        let mut s = scenario(json!({
            "seed": "hunt-r2-hidden-killer",
            "p1": { "hand": [MATH_EQUATION, STOCKPILE], "library": [HIT_JOB, HIT_JOB] },
            "p2": { "field": [GARY], "hand": [STOCKPILE], "library": [HIT_JOB, HIT_JOB] },
        }));
        let gary = must(s.unit("p2", 1), "p2's Gary");
        let math = must(
            s.hand("p1").into_iter().find(|card| card.def_id == MATH_EQUATION),
            "p1's Math Equation",
        );

        s.play(
            &math,
            json!({ "targets": [{ "pick": "instance", "instanceId": gary.id }] }),
        );
        s.expect_in_zone(&gary, "graveyard");
        s.end_turn();
        s.expect_in_zone(&math, "hand");

        let view = s.view("p2");
        let hit = must(
            events_of(&view, GameEventType::Damage)
                .into_iter()
                .find_map(|event| match event {
                    GameEvent::Damage {
                        source_id, target_id, ..
                    } if target_id == gary.id => Some(source_id),
                    _ => None,
                }),
            "the damage event",
        );
        assert_eq!(hit.as_deref(), Some(HIDDEN));
        let death = must(
            events_of(&view, GameEventType::Destroyed)
                .into_iter()
                .find_map(|event| match event {
                    GameEvent::Destroyed {
                        instance_id,
                        killer_id,
                        ..
                    } if instance_id == gary.id => Some(killer_id),
                    _ => None,
                }),
            "Gary's destroyed event",
        );
        assert_eq!(death.as_deref(), Some(HIDDEN));
    }
}

mod r177_a_card_that_ceased_to_exist_in_a_hidden_zone_stays_hidden_in_earlier_events {
    use super::*;

    #[test]
    fn r177_r33_r35_r97_after_transmogulate_replaces_a_face_down_trap_its_earlier_card_played_does_not_name_it_to_the_opponent()
     {
        jackioh_cards::register_all();
        let mut s = scenario(json!({
            "seed": "hunt-r2-transmogulated-trap",
            "p1": { "hand": [SHEEPISH, TRANSMOGULATE, STOCKPILE], "mana": 10, "library": [HIT_JOB, HIT_JOB] },
            "p2": { "hand": [STOCKPILE], "library": [HIT_JOB] },
        }));
        let sheep = must(
            s.hand("p1").into_iter().find(|card| card.def_id == SHEEPISH),
            "p1's Sheepish",
        );

        s.play(&sheep, json!({ "zone": 1 }));
        assert_eq!(
            json_of(&s.view("p2").opponent.backrow[0]),
            json!({ "faceDown": true, "cost": 1 })
        );
        assert!(!json_text(&s.view("p2")).contains(SHEEPISH));

        s.play(TRANSMOGULATE, json!({}));
        s.expect_in_zone(&sheep, "gone");

        let view = s.view("p2");
        let played = events_of(&view, GameEventType::CardPlayed)
            .into_iter()
            .filter(|event| {
                matches!(
                    event,
                    GameEvent::CardPlayed {
                        player: PlayerId::P1,
                        ..
                    }
                )
            })
            .count();
        assert!(played >= 2);
        assert!(!json_text(&view).contains(SHEEPISH));
        assert!(!json_text(&view.events).contains(&format!("\"{}\"", sheep.id)));
    }

    fn chaos_then_transmogulate(library: &[&str]) -> Scenario {
        let seed = discount_seed(|seed| transmogulate_game_on(seed, library));
        transmogulate_game_on(&seed, library)
    }

    fn transmogulate_game_on(seed: &str, library: &[&str]) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [CALL_TO_CHAOS, TRANSMOGULATE, STOCKPILE], "mana": 10, "library": library },
            "p2": { "hand": [STOCKPILE], "library": [HIT_JOB] },
        }));
        s.play(CALL_TO_CHAOS, json!({}));
        s.play(TRANSMOGULATE, json!({}));
        s
    }

    #[test]
    fn r177_after_transmogulate_replaces_the_library_call_to_chaoss_cost_changes_still_do_not_spell_out_its_old_order()
     {
        jackioh_cards::register_all();
        let a = chaos_then_transmogulate(&["core-025", "core-002"]);
        let b = chaos_then_transmogulate(&["core-002", "core-025"]);

        assert!(events_of(&a.view("p1"), GameEventType::CostChanged).len() >= 3);
        assert!(events_of(&a.view("p1"), GameEventType::Transformed).len() >= 2);
        assert_eq!(b.view("p2"), a.view("p2"));
        assert_eq!(b.view("p1"), a.view("p1"));
    }
}

mod r177_a_hidden_hand_cards_buff {
    use super::*;

    fn eater_game(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "seed": "hunt-r3-hidden-eater",
            "p1": { "hand": [HIT_JOB, STOCKPILE], "library": [HIT_JOB, HIT_JOB] },
            "p2": {
                "field": [MR_VANILLA],
                "hand": [{ "def": CORPSE_EATER, "radiant": radiant }, STOCKPILE],
                "library": [HIT_JOB, HIT_JOB],
            },
        }));
        let vanilla = must(s.unit("p2", 1), "p2's Mr. Vanilla");
        s.play(
            HIT_JOB,
            json!({ "targets": [{ "pick": "instance", "instanceId": vanilla.id }] }),
        );
        s.expect_in_zone(&vanilla, "graveyard");
        s
    }

    fn eater_of(s: &Scenario) -> CardInstance {
        must(
            s.hand("p2").into_iter().find(|card| card.def_id == CORPSE_EATER),
            "p2's Eater",
        )
    }

    #[test]
    fn r177_r97_a_corpse_eaters_gain_in_hand_does_not_tell_the_opponent_whether_it_is_radiant() {
        jackioh_cards::register_all();
        let base = eater_game(false);
        let radiant = eater_game(true);

        assert_eq!(eater_of(&base).buffs, AttackHealth { attack: 4, health: 4 });
        assert_eq!(eater_of(&radiant).buffs, AttackHealth { attack: 8, health: 8 });

        // p2's hand is a count to p1 (§10.8), and a hidden card's buff size is the card's: p1 cannot tell the games apart.
        assert_eq!(
            json_of(&events_of(&base.view("p1"), GameEventType::Buffed)),
            json!([{ "type": "buffed", "instanceId": HIDDEN, "attack": 0, "health": 0 }])
        );
        assert_eq!(radiant.view("p1"), base.view("p1"));
        let attacks: Vec<i32> = events_of(&radiant.view("p2"), GameEventType::Buffed)
            .into_iter()
            .filter_map(|event| match event {
                GameEvent::Buffed { attack, .. } => Some(attack),
                _ => None,
            })
            .collect();
        assert_eq!(attacks, vec![8]);
    }
}

mod r177_a_card_that_ceased_to_exist_where_the_viewer_could_not_read_it_stays_unread {
    use super::*;

    #[test]
    fn r177_r33_r35_a_face_down_trap_transmogulate_replaced_stays_hidden_after_its_replacement_reaches_the_graveyard()
     {
        jackioh_cards::register_all();
        let setup = |seed: &str| {
            let s = scenario(json!({
                "seed": seed,
                "p1": {
                    "hand": [TRANSMOGULATE],
                    "backrow": [{ "def": SHEEPISH, "lane": 1 }],
                    "mana": 10,
                    "library": [HIT_JOB],
                },
                "p2": { "hand": [MAGIC_JAMMED, STOCKPILE], "library": [HIT_JOB] },
            }));
            let sheep = must(s.backrow("p1", 1), "p1's Sheepish");
            (s, sheep)
        };
        // Transmogulate's trap pick is a random Legendary Trap of every set (R35, R380): search a seed where it is #85.
        let seed = seed_where("hunt-r3-transmog-trap", |seed| {
            let (mut s, _) = setup(seed);
            s.play(TRANSMOGULATE, json!({ "embiggen": true }));
            s.backrow("p1", 1).is_some_and(|card| card.def_id == UNLICENSED)
        });
        let (mut s, sheep) = setup(&seed);

        s.play(TRANSMOGULATE, json!({ "embiggen": true }));
        s.expect_in_zone(&sheep, "gone");
        let replacement = must(s.backrow("p1", 1), "the replacement trap");
        assert_eq!(replacement.def_id, UNLICENSED);

        // p2 destroys p1's face-down replacement (a hand card would have been replaced too, R365); it reaches p1's public graveyard.
        if s.state().active == PlayerId::P1 {
            s.end_turn();
        }
        s.play(
            MAGIC_JAMMED,
            json!({ "targets": [{ "pick": "instance", "instanceId": replacement.id }] }),
        );
        s.expect_in_zone(&replacement, "graveyard");

        let view = s.view("p2");
        assert!(!events_of(&view, GameEventType::Transformed).is_empty());
        assert!(!json_text(&view).contains(SHEEPISH));
        assert!(!json_text(&view.events).contains(&format!("\"{}\"", sheep.id)));
        assert!(
            events_of(&s.view("p1"), GameEventType::Transformed)
                .iter()
                .any(|event| matches!(
                    event,
                    GameEvent::Transformed { instance_id, from_def_id, .. }
                        if *instance_id == sheep.id && from_def_id == SHEEPISH
                ))
        );
        assert!(!json_text(&s.view("p1").events).contains("hiddenFrom"));
    }

    /// p1's one library card is replaced, then p2's Collateral Damage exiles the replacement into public view.
    fn library_game(card: &str) -> Scenario {
        let mut s = scenario(json!({
            "seed": "hunt-r3-transmog-library",
            "p1": { "hand": [TRANSMOGULATE], "mana": 10, "library": [card] },
            "p2": { "hand": [COLLATERAL, STOCKPILE], "field": [{ "def": GARY, "lane": 1 }], "library": [HIT_JOB] },
        }));
        s.play(TRANSMOGULATE, json!({}));
        if s.state().active == PlayerId::P1 {
            s.end_turn();
        }
        let gary = must(s.unit("p2", 1), "p2's Gary");
        s.play(
            COLLATERAL,
            json!({ "targets": [{ "pick": "instance", "instanceId": gary.id }] }),
        );
        s
    }

    #[test]
    fn r177_r35_a_library_card_transmogulate_replaced_stays_hidden_after_its_replacement_is_exiled() {
        jackioh_cards::register_all();
        let a = library_game(SEVEN_SEVEN);
        let b = library_game(SPECIESIST);

        assert_eq!(a.pile("p1", "exile").len(), 1);
        assert_eq!(
            a.pile("p1", "exile").first().map(|card| card.def_id.clone()),
            b.pile("p1", "exile").first().map(|card| card.def_id.clone())
        );

        // p1's library held a card that has ceased to exist (R35): games differing only in it look the same to both.
        assert_eq!(b.view("p2"), a.view("p2"));
        assert_eq!(b.view("p1"), a.view("p1"));
    }

    fn immutable_library_game(first: Value) -> Scenario {
        let mut s = scenario(json!({
            "seed": "hunt-r3-transmog-immutable",
            "p1": { "hand": [TRANSMOGULATE, STOCKPILE], "mana": 10, "library": [first, HIT_JOB] },
            "p2": { "hand": [STOCKPILE], "library": [HIT_JOB] },
        }));
        s.play(TRANSMOGULATE, json!({}));
        s
    }

    #[test]
    fn r35_r23_transmogulate_replaces_an_immutable_library_card_too_so_the_opponent_cannot_count_the_librarys_immutable_cards()
     {
        jackioh_cards::register_all();
        let with_immutable = immutable_library_game(json!({ "def": MENACE, "radiant": true }));
        let without = immutable_library_game(json!(STOCKPILE));

        // Immutable stays only on the board, where the Replace is a Transform (R23, §8 #83): the library is replaced whole.
        let library: Vec<String> = with_immutable
            .pile("p1", "library")
            .into_iter()
            .map(|card| card.def_id)
            .collect();
        assert!(!library.contains(&MENACE.to_string()));
        assert_eq!(with_immutable.view("p2"), without.view("p2"));
    }
}

mod r177_a_number_the_view_carries_is_never_taken_by_a_hidden_card {
    use super::*;

    fn modifier_game(p2_hand: &str) -> Scenario {
        let mut s = scenario(json!({
            "seed": "hunt-r3-seq",
            "p1": { "hand": [HIT_JOB, LUNAR_ECLIPSE, STOCKPILE], "library": [HIT_JOB, HIT_JOB] },
            "p2": { "field": ["T-rush"], "hand": [p2_hand, STOCKPILE], "library": [HIT_JOB, HIT_JOB] },
        }));
        let token = must(s.unit("p2", 1), "p2's Rush Token");
        s.play(
            HIT_JOB,
            json!({ "targets": [{ "pick": "instance", "instanceId": token.id }] }),
        );
        s.expect_in_zone(&token, "gone");
        s.play(
            LUNAR_ECLIPSE,
            json!({ "targets": [{ "pick": "hero", "player": "p2" }] }),
        );
        s
    }

    #[test]
    fn r177_r169_a_modifiers_id_does_not_tell_the_opponent_that_p2_holds_a_corpse_eater() {
        jackioh_cards::register_all();
        let eater = modifier_game(CORPSE_EATER);
        let plain = modifier_game(SEVEN_SEVEN);

        assert!(events_of(&eater.view("p1"), GameEventType::Buffed).is_empty());
        assert_eq!(eater.view("p1").you.modifiers.len(), 1);
        assert_eq!(eater.view("p1"), plain.view("p1"));
    }
}

mod r177_make_radiant_on_a_hidden_card_that_is_already_radiant {
    use super::*;

    #[test]
    fn r177_r97_29_giga_and_26_glowy_jelly_bean_do_not_tell_the_opponent_which_hidden_hand_cards_were_already_radiant()
     {
        jackioh_cards::register_all();
        // #29: both hands end wholly Radiant, so the games differ only in the face p1's 7/7 had.
        fn giga(radiant: bool) -> Scenario {
            let mut s = scenario(json!({
                "seed": "hunt-r4-giga",
                "p1": { "hand": [GIGA, { "def": SEVEN_SEVEN, "radiant": radiant }, SPECIESIST], "mana": 10, "library": [HIT_JOB] },
                "p2": { "hand": [STOCKPILE], "library": [HIT_JOB] },
            }));
            s.play(GIGA, json!({}));
            s
        }
        let giga_base = giga(false);
        let giga_radiant = giga(true);
        assert!(giga_base.hand("p1").iter().all(|card| card.radiant));
        assert!(giga_radiant.hand("p1").iter().all(|card| card.radiant));
        indistinguishable(PlayerId::P2, &giga_base, &giga_radiant);

        fn glowy(radiant: bool) -> Scenario {
            let mut s = scenario(json!({
                "seed": "hunt-r4-glowy",
                "p1": { "hand": [GLOWY, { "def": SEVEN_SEVEN, "radiant": radiant }, SPECIESIST], "mana": 10, "library": [HIT_JOB] },
                "p2": { "hand": [STOCKPILE], "library": [HIT_JOB] },
            }));
            let chosen = must(
                s.hand("p1").into_iter().find(|card| card.def_id == SEVEN_SEVEN),
                "p1's 7/7",
            );
            s.play(
                GLOWY,
                json!({ "targets": [{ "pick": "instance", "instanceId": chosen.id }] }),
            );
            assert!(s.card(&chosen).radiant);
            s
        }
        indistinguishable(PlayerId::P2, &glowy(false), &glowy(true));
    }

    #[test]
    fn r177_r33_r97_r213_64_gifted_program_does_not_tell_the_opponent_that_a_face_down_trap_was_already_radiant()
     {
        jackioh_cards::register_all();
        // p1's first card costing 1 or less this turn, so §10.5 step 3 makes it Radiant (R213) in both games.
        fn game(radiant: bool) -> Scenario {
            let mut s = scenario(json!({
                "seed": "hunt-r4-gifted",
                "p1": {
                    "backrow": [GIFTED],
                    "hand": [{ "def": SHEEPISH, "radiant": radiant }, STOCKPILE],
                    "mana": 4,
                    "library": [HIT_JOB],
                },
                "p2": { "hand": [STOCKPILE], "library": [HIT_JOB] },
            }));
            s.play(SHEEPISH, json!({ "zone": 2 }));
            s
        }
        let base = game(false);
        let radiant = game(true);
        assert_eq!(base.backrow("p1", 2).map(|card| card.radiant), Some(true));
        assert_eq!(radiant.backrow("p1", 2).map(|card| card.radiant), Some(true));
        assert_eq!(
            json_of(&base.view("p2").opponent.backrow[1]),
            json!({ "faceDown": true, "cost": 1 })
        );
        indistinguishable(PlayerId::P2, &base, &radiant);
    }
}

mod r177_selective_breeding_radiant_roll_over_a_hidden_library {
    use super::*;

    /// Selective Breeding exiles every card costing (2) or less (§8 #42, R831014), leaving the 7/7, which the Radiant face
    /// then makes Radiant; the games differ only in whether that unreadable library card (§9.1) was Radiant already.
    fn selective_breeding_game(left_card_radiant: bool) -> Scenario {
        let library: Vec<Value> = (0..8)
            .map(|at| {
                if at == 5 {
                    json!({ "def": SEVEN_SEVEN, "radiant": left_card_radiant })
                } else {
                    json!(STOCKPILE)
                }
            })
            .collect();
        let mut s = scenario(json!({
            "seed": "r5-selective-breeding-7",
            "p1": { "hand": [{ "def": SELECTIVE_BREEDING, "radiant": true }, STOCKPILE], "mana": 10, "library": library },
            "p2": { "hand": [STOCKPILE], "library": [STOCKPILE] },
        }));
        s.play(SELECTIVE_BREEDING, json!({}));
        s
    }

    #[test]
    fn r177_r97_42_rolls_every_remaining_library_card_so_its_cues_do_not_count_the_ones_already_radiant() {
        jackioh_cards::register_all();
        let base = selective_breeding_game(false);
        let radiant = selective_breeding_game(true);

        let ids =
            |s: &Scenario| -> Vec<String> { s.pile("p1", "exile").into_iter().map(|card| card.id).collect() };
        assert_eq!(ids(&base), ids(&radiant));
        assert!(base.pile("p1", "exile").iter().all(|card| !card.radiant));
        let faces =
            |s: &Scenario| -> Vec<bool> { s.pile("p1", "library").iter().map(|card| card.radiant).collect() };
        assert_eq!(faces(&base), vec![true]);
        assert_eq!(faces(&radiant), vec![true]);

        // The already-Radiant card is rolled like any other (§8 #42), and a success on an unreadable card is cued whether or not its flag changed (R177).
        indistinguishable(PlayerId::P2, &base, &radiant);
        indistinguishable(PlayerId::P1, &base, &radiant);
    }
}

mod r177_a_number_taken_by_a_face_down_trap_owed_an_event {
    use super::*;

    /// p1's Twisted Sorcerer swings for lethal; p2's lane-1 My Pawn cancels it and the AI plays out p1's turn (R44).
    /// p2's turn starts inside that playout and Masochism Mask asks p2 (§8 #65), so the trap window stops with a
    /// prompt open; the games differ only in p2's face-down lane-2 card. p2 answers, then plays Lunar Eclipse (R169).
    fn pawn_game(lane_two: &str) -> Scenario {
        let mut s = scenario(json!({
            "seed": "r5-owed-window",
            "p1": { "field": [SORCERER], "library": [GIGA, GIGA, GIGA] },
            "p2": {
                "health": 5,
                "hand": [LUNAR_ECLIPSE, STOCKPILE],
                "backrow": [
                    { "def": MY_PAWN, "lane": 1, "faceUp": false },
                    { "def": lane_two, "lane": 2, "faceUp": false },
                    { "def": MASK, "lane": 3 },
                ],
                "library": [GIGA, GIGA, GIGA],
            },
        }));
        s.attack(SORCERER, "hero");
        s.answer(json!("lose 3"));
        s.play(
            LUNAR_ECLIPSE,
            json!({ "targets": [{ "pick": "hero", "player": "p1" }] }),
        );
        s
    }

    #[test]
    fn r177_r33_r169_p1_cannot_tell_from_a_modifiers_id_that_p2s_other_face_down_trap_is_a_second_my_pawn() {
        jackioh_cards::register_all();
        let two_pawns = pawn_game(MY_PAWN);
        let pawn_and_sheep = pawn_game(SHEEPISH);
        let pawn_and_honeypot = pawn_game(HONEYPOT);

        for s in [&two_pawns, &pawn_and_sheep, &pawn_and_honeypot] {
            assert_eq!(s.state().turn, 10);
            assert_eq!(s.state().active, PlayerId::P2);
            assert_eq!(
                json_of(&s.view("p1").opponent.backrow[1]),
                json!({ "faceDown": true, "cost": 1 })
            );
            assert_eq!(s.view("p1").opponent.modifiers.len(), 1);
        }

        // p2's face-down card must not reach p1 (R33), even through the number the counter hands the next modifier (R177).
        indistinguishable(PlayerId::P1, &pawn_and_sheep, &two_pawns);
        indistinguishable(PlayerId::P1, &pawn_and_honeypot, &two_pawns);
    }
}

fn offered_to(s: &Scenario, viewer: PlayerId) -> Vec<String> {
    let Some(PendingView::ForYou(pending)) = s.view(viewer).pending else {
        panic!("no prompt open for {viewer}");
    };
    let mut offered: Vec<String> = pending
        .options
        .iter()
        .map(|option| option.def_id.clone().unwrap_or_else(|| option.key.clone()))
        .collect();
    offered.sort();
    offered
}

mod r222_97_zephyrs_dry_run_and_hidden_information {
    use super::*;

    /// p1 casts Zephyrs against p2's 1/14 Moths, which no affordable attack kills, so a candidate clears the board (§10.7)
    /// only through its text. p2's lane-1 face-down card is Sheepish or My Pawn.
    fn zephyrs_against(trap: &str) -> Scenario {
        let mut s = scenario(json!({
            "seed": "r6-zephyrs-trap",
            "p1": { "hand": [ZEPHYRS, STOCKPILE], "library": [HIT_JOB, HIT_JOB] },
            "p2": { "field": [MOTHS], "backrow": [{ "def": trap, "lane": 1 }], "hand": [STOCKPILE], "library": [HIT_JOB] },
        }));
        s.play(ZEPHYRS, json!({}));
        s
    }

    #[test]
    fn r222_r33_the_cards_97_offers_do_not_tell_p1_what_p2s_face_down_trap_is() {
        jackioh_cards::register_all();
        let sheep = zephyrs_against(SHEEPISH);
        let pawn = zephyrs_against(MY_PAWN);

        assert_eq!(
            json_of(&sheep.view("p1").opponent.backrow[0]),
            json!({ "faceDown": true, "cost": 1 })
        );
        assert_eq!(
            json_of(&pawn.view("p1").opponent.backrow[0]),
            json!({ "faceDown": true, "cost": 1 })
        );
        assert_eq!(offered_to(&sheep, PlayerId::P1).len(), 3);

        // The scorer ranks for p1 (§10.7, R29), who reads the same in both games, so its three offers must match.
        assert_eq!(offered_to(&sheep, PlayerId::P1), offered_to(&pawn, PlayerId::P1));
        indistinguishable(PlayerId::P1, &pawn, &sheep);
    }

    /// p1 is at 5 health, so §10.7's heal priority applies; the games differ only in p1's own library order, which nobody may read (§3, §9.1, §10.8).
    fn zephyrs_over_library(library: &[&str]) -> Scenario {
        let mut s = scenario(json!({
            "seed": "r6-zephyrs-library",
            "p1": { "hand": [ZEPHYRS, STOCKPILE], "health": 5, "library": library },
            "p2": { "hand": [STOCKPILE], "library": [HIT_JOB] },
        }));
        s.play(ZEPHYRS, json!({}));
        s
    }

    #[test]
    fn r222_the_cards_97_offers_do_not_tell_p1_the_order_of_its_own_library() {
        jackioh_cards::register_all();
        let on_top = zephyrs_over_library(&[BLOOD_RIDDEN, HIT_JOB, HIT_JOB]);
        let at_bottom = zephyrs_over_library(&[HIT_JOB, HIT_JOB, BLOOD_RIDDEN]);

        assert_eq!(offered_to(&on_top, PlayerId::P1).len(), 3);
        assert_eq!(on_top.view("p1").you.library_count, 3);

        // The rest of the library stays hidden (§10.8): an offer moving with its order tells p1 what is on top.
        assert_eq!(
            offered_to(&on_top, PlayerId::P1),
            offered_to(&at_bottom, PlayerId::P1)
        );
        assert!(events_of(&on_top.view("p1"), GameEventType::Drawn).is_empty());
        indistinguishable(PlayerId::P1, &at_bottom, &on_top);
    }
}

mod r177_a_library_cards_place_in_a_library_wide_event_sequence {
    use super::*;

    /// A #95 seed rolling the 2-less discount: one `costChanged` per hand card then per library card, top first; #69 then recruits p1's one Unit out of the library.
    fn chaos_then_recruit(library: &[&str]) -> Scenario {
        let seed = discount_seed(|seed| recruit_game_on(seed, library));
        recruit_game_on(&seed, library)
    }

    fn recruit_game_on(seed: &str, library: &[&str]) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [CALL_TO_CHAOS, CALL_TO_ARMS, STOCKPILE], "mana": 10, "library": library },
            "p2": { "hand": [STOCKPILE], "library": [HIT_JOB] },
        }));
        s.play(CALL_TO_CHAOS, json!({}));
        s.play(CALL_TO_ARMS, json!({}));
        s
    }

    fn place_of_recruited(s: &Scenario, viewer: PlayerId) -> i64 {
        let gary = match s.unit("p1", 1) {
            Some(gary) if gary.def_id == GARY => gary,
            _ => panic!("Call to Arms recruited no Gary"),
        };
        events_of(&s.view(viewer), GameEventType::CostChanged)
            .iter()
            .position(|event| matches!(event, GameEvent::CostChanged { instance_id, .. } if *instance_id == gary.id))
            .map_or(-1, |at| at as i64)
    }

    fn discounts(s: &Scenario, viewer: PlayerId) -> Vec<GameEvent> {
        events_of(&s.view(viewer), GameEventType::CostChanged)
    }

    #[test]
    fn r177_r97_a_discount_made_while_a_card_lay_in_the_library_stays_unread_once_the_card_reads_openly_so_its_place_says_nothing()
     {
        jackioh_cards::register_all();
        let on_top = chaos_then_recruit(&[GARY, HIT_JOB, HIT_JOB]);
        let second = chaos_then_recruit(&[HIT_JOB, GARY, HIT_JOB]);

        for s in [&on_top, &second] {
            assert!(events_of(&s.view("p2"), GameEventType::CostChanged).len() >= 5);
            let library: Vec<String> = s
                .pile("p1", "library")
                .into_iter()
                .map(|card| card.def_id)
                .collect();
            assert_eq!(library, vec![HIT_JOB.to_string(), HIT_JOB.to_string()]);
        }

        // §9.1 hides library order, so R97 blanks `shuffledIn.position` and R177 hides a library card's cost. The discount went out
        // one event per card in library order, read openly once Gary did its place would say how deep he lay; it was made unread (§3).
        for viewer in [PlayerId::P1, PlayerId::P2] {
            assert_eq!(place_of_recruited(&on_top, viewer), -1);
            assert_eq!(place_of_recruited(&second, viewer), -1);
            assert_eq!(discounts(&second, viewer), discounts(&on_top, viewer));
        }
    }
}

mod r223_instance_ids_and_the_order_a_deck_was_submitted_in {
    use super::*;

    // The store hands `createGame` each deck ordered by card id, numbered in that order before §2.1 shuffles, so this plays the engine's own
    // path (`createGame` → `beginGame` → mulligans → turns). p2's deck is 23 cheap cards, #98 and one never shown: #1 (sorts first) or #100 (last).
    const P1_DECK: [&str; DECK_SIZE as usize] = [
        "core-003", "core-004", "core-005", "core-007", "core-008", "core-010", "core-011", "core-015",
        "core-018", "core-023", "core-031", "core-035", "core-036", "core-039", "core-041", "core-044",
        "core-048", "core-050", "core-060", "core-062", "core-063", "core-067", "core-072", "core-081",
        "core-082",
    ];
    const P2_SHARED: [&str; DECK_SIZE as usize - 1] = [
        "core-003",
        "core-004",
        "core-005",
        "core-007",
        "core-008",
        "core-011",
        "core-015",
        "core-023",
        "core-031",
        "core-035",
        "core-036",
        "core-044",
        "core-050",
        "core-062",
        "core-063",
        "core-081",
        "core-082",
        "core-086",
        "core-010",
        "core-051",
        "core-067",
        "core-072",
        "core-097",
        HEROIC_POWER,
    ];

    fn sorted_deck(ids: &[&str]) -> Vec<String> {
        let mut deck: Vec<String> = ids.iter().map(|id| id.to_string()).collect();
        deck.sort();
        deck
    }

    fn deck_options(seed: &str, hidden: &str) -> CreateGameOptions {
        let mut p2 = P2_SHARED.to_vec();
        p2.push(hidden);
        json_as(json!({ "seed": seed, "decks": [sorted_deck(&P1_DECK), sorted_deck(&p2)] }))
    }

    fn heroic_power_of(state: &GameState) -> Option<String> {
        state
            .players
            .p2
            .backrow
            .iter()
            .flatten()
            .find(|card| card.def_id == HEROIC_POWER)
            .map(|card| card.id.clone())
    }

    fn act(state: &mut GameState, nonce: &mut u32, player: PlayerId, body: ActionBody) {
        let result = reduce(state, &Action::new(body.clone(), player, format!("r6-{nonce}")));
        *nonce += 1;
        if let Some(error) = result.error {
            panic!("{player} {}: {error}", body.action_type());
        }
        *state = result.state;
    }

    fn game_with_hidden(hidden: &str) -> GameState {
        let mut state = begin_game(&create_game(&deck_options("r6-deck-order", hidden))).state;
        let mut nonce = 0;
        let keep: Vec<String> = state.players.p1.hand.iter().map(|card| card.id.clone()).collect();
        act(
            &mut state,
            &mut nonce,
            PlayerId::P1,
            ActionBody::Mulligan { keep },
        );
        let keep: Vec<String> = state.players.p2.hand.iter().map(|card| card.id.clone()).collect();
        act(
            &mut state,
            &mut nonce,
            PlayerId::P2,
            ActionBody::Mulligan { keep },
        );
        for _guard in 0..16 {
            if heroic_power_of(&state).is_some() {
                break;
            }
            if state.result.is_some() || state.pending.is_some() {
                break;
            }
            if state.active == PlayerId::P1 {
                act(&mut state, &mut nonce, PlayerId::P1, ActionBody::EndTurn);
                continue;
            }
            let power = state
                .players
                .p2
                .hand
                .iter()
                .find(|card| card.def_id == HEROIC_POWER)
                .map(|card| card.id.clone());
            let play = power.and_then(|power| plays_in(&state, PlayerId::P2, &power).into_iter().next());
            act(
                &mut state,
                &mut nonce,
                PlayerId::P2,
                play.unwrap_or(ActionBody::EndTurn),
            );
        }
        // R3134002: the Heroic Power's Cry Discovers its power; p1's view of the hero panel names it once held.
        if let Some(pending) = state.pending.clone() {
            let selection = pending
                .options
                .iter()
                .take(1)
                .map(|option| option.selection.clone())
                .collect();
            act(
                &mut state,
                &mut nonce,
                pending.player_id,
                ActionBody::Answer {
                    choice_id: pending.id.clone(),
                    selection,
                },
            );
        }
        state
    }

    fn power_id_at(seed: &str, hidden: &str) -> Option<String> {
        create_game(&deck_options(seed, hidden))
            .players
            .p2
            .library
            .iter()
            .find(|card| card.def_id == HEROIC_POWER)
            .map(|card| card.id.clone())
    }

    fn seeds() -> Vec<String> {
        (0..200).map(|at| format!("r6-deck-order-{at}")).collect()
    }

    #[test]
    fn r223_r97_a_cards_instance_id_does_not_tell_the_opponent_where_it_sorts_in_its_owners_deck() {
        jackioh_cards::register_all();
        let game = game_with_hidden("core-100");
        let id = must(heroic_power_of(&game), "p2's Heroic Power on the field");
        assert_eq!(
            view_for(&game, PlayerId::P1)
                .opponent
                .hero
                .powers
                .first()
                .map(|power| power.instance_id.clone()),
            Some(id)
        );

        // §9.1 asks that the id tell p1 nothing. Numbered in the store's sort order the power's id was its rank (c50 or c49); the seed
        // ordering the numbers is as hidden as the shuffle's (§2.1), so whatever id p1 reads, the other game shows it under some seed.
        let seeds = seeds();
        for hidden in ["core-001", "core-100"] {
            let other = if hidden == "core-001" {
                "core-100"
            } else {
                "core-001"
            };
            let seen = power_id_at(seeds.first().map_or("", String::as_str), hidden);
            assert!(
                seeds.iter().any(|seed| power_id_at(seed, other) == seen),
                "{} is possible either way",
                seen.as_deref().unwrap_or("undefined")
            );
            let ids: IndexSet<Option<String>> = seeds.iter().map(|seed| power_id_at(seed, hidden)).collect();
            assert!(ids.len() > 1);
        }
    }
}

const RAPID: &str = "core-010";
const TUTOR: &str = "core-051";

fn id_number(id: &str) -> i64 {
    let digits = id.strip_prefix('c').unwrap_or(id);
    digits
        .parse::<i64>()
        .unwrap_or_else(|_| panic!("not an instance id: {id}"))
}

mod r177_a_random_make_radiant_over_a_hidden_hand {
    use super::*;

    /// p1 plays Stockpile; its first draw is #27, which makes a random non-Radiant hand card Radiant (R60): both hand cards Radiant or both not (§9.1, §10.8).
    fn blood_ridden_game(hand_radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "seed": "hunt-r7-blood-ridden",
            "p1": {
                "hand": [STOCKPILE, { "def": HIT_JOB, "radiant": hand_radiant }, { "def": RAPID, "radiant": hand_radiant }],
                "library": [BLOOD_RIDDEN, SEVEN_SEVEN, SEVEN_SEVEN, SEVEN_SEVEN],
            },
            "p2": { "hand": [STOCKPILE], "library": [HIT_JOB, HIT_JOB] },
        }));
        s.play(STOCKPILE, json!({}));
        s
    }

    #[test]
    fn r177_r60_27s_cue_does_not_tell_the_opponent_whether_p1s_hidden_hand_was_already_all_radiant() {
        jackioh_cards::register_all();
        let plain = blood_ridden_game(false);
        let radiant = blood_ridden_game(true);

        for s in [&plain, &radiant] {
            assert!(events_of(&s.view("p2"), GameEventType::CardPlayed).iter().any(
                |event| matches!(event, GameEvent::CardPlayed { def_id, .. } if def_id == BLOOD_RIDDEN)
            ));
        }
        assert_eq!(radiant.view("p2").opponent.hand, plain.view("p2").opponent.hand);

        // R177: R60 narrows the pick to non-Radiant cards, so a cue only for a changed card would tell p2 whether any hidden card was non-Radiant.
        indistinguishable(PlayerId::P2, &plain, &radiant);
    }
}

mod r223_instance_ids_transmogulate_gives_a_library {
    use super::*;

    #[test]
    fn r223_the_ids_transmogulate_mints_for_p1s_library_do_not_tell_p1_where_a_revealed_library_card_lies() {
        jackioh_cards::register_all();
        let sixteen_hit_jobs = [HIT_JOB; 16];
        let mut s = scenario(json!({
            "seed": "hunt-r7-transmog-ids",
            "p1": {
                "hand": [TRANSMOGULATE, RAPID],
                // A unit that can still switch keeps §2.5's auto-end away.
                "field": [SEVEN_SEVEN],
                "library": sixteen_hit_jobs,
                "graveyard": [HIT_JOB],
            },
            "p2": { "hand": [STOCKPILE], "library": [HIT_JOB, HIT_JOB] },
        }));

        s.play(TRANSMOGULATE, json!({}));
        // The Tutor comes to hand only now: one held during Transmogulate would have been replaced (R365).
        let tutor = new_instance(
            s.state_mut(),
            TUTOR,
            PlayerId::P1,
            Zone::Hand { player: PlayerId::P1 },
        );
        s.state_mut().players.p1.hand.push(tutor);

        // p1 reads the graveyard card's replacement as public, the library as a count. R35 walks hand, library, then graveyard (R365): the library's ids sit just below.
        let after_replace = s.view("p1");
        let gy_replacement = must(
            events_of(&after_replace, GameEventType::Transformed)
                .into_iter()
                .find_map(|event| match event {
                    GameEvent::Transformed { new_instance_id, .. } if new_instance_id != HIDDEN => {
                        Some(new_instance_id)
                    }
                    _ => None,
                }),
            "the graveyard card's public replacement",
        );
        let library_count = after_replace.you.library_count;
        let first_library_id = id_number(&gy_replacement) - i64::from(library_count);

        s.play(TUTOR, json!({}));
        let library = s.pile("p1", "library");
        let type_prompt = must(s.state().pending.clone(), "the type prompt");
        let best_type = most_matching(&type_prompt, |want| {
            library
                .iter()
                .filter(|card| type_matches(s.state(), &card.def_id, want))
                .count()
        });
        s.answer(json!(best_type));
        let bracket_prompt = must(s.state().pending.clone(), "the bracket prompt");
        let best_bracket = most_matching(&bracket_prompt, |want| {
            library
                .iter()
                .filter(|card| {
                    type_matches(s.state(), &card.def_id, &best_type)
                        && in_bracket(effective_cost(s.state(), card, Default::default()), want)
                })
                .count()
        });
        s.answer(json!(best_bracket));

        let reveal = prompt_for_viewer(
            s.view("p1").pending,
            "p1's reveal prompt",
            "the reveal should be p1's",
        );
        let revealed: Vec<String> = reveal
            .options
            .iter()
            .filter_map(|option| option.instance_id.clone())
            .collect();
        assert!(revealed.len() >= 2);

        // §9.1, §10.8: the rest of the library stays hidden, order included, even from its owner (§3). R223: an instance id
        // says nothing of where its card came from, so an option's id must not give a revealed card's real place.
        let ids: Vec<String> = s.pile("p1", "library").into_iter().map(|card| card.id).collect();
        let read_off_the_id: Vec<i64> = revealed
            .iter()
            .map(|id| id_number(id) - first_library_id)
            .collect();
        let actual: Vec<i64> = revealed
            .iter()
            .map(|id| ids.iter().position(|at| at == id).map_or(-1, |at| at as i64))
            .collect();
        assert_ne!(read_off_the_id, actual);
    }
}

fn type_matches(state: &GameState, def_id: &str, want: &str) -> bool {
    let type_ = def_of(Some(state), def_id).type_;
    if want == "Trap" {
        type_ == CardType::Trap || type_ == CardType::FieldTrap
    } else {
        type_.as_str() == want
    }
}

fn most_matching(pending: &PendingChoice, count: impl Fn(&str) -> usize) -> String {
    let mut options = prompt_modes_of(pending);
    options.sort_by_key(|option| std::cmp::Reverse(count(option.as_str())));
    must(options.into_iter().next(), "a mode option")
}

fn in_bracket(cost: i32, bracket: &str) -> bool {
    if bracket == "0-1" {
        return cost <= 1;
    }
    if bracket == "4+" {
        return cost >= 4;
    }
    bracket.parse::<i32>().is_ok_and(|n| cost == n)
}

// #28: where a hidden Make Radiant landed.
mod r177_where_a_random_make_radiant_over_hidden_zones_landed {
    use super::*;

    /// p1 plays #28 (R60): its hand holds one Hit Job, Radiant or not, its library three 7/7s, none Radiant, nothing on the field; unreadable by p2 (§9.1).
    fn knockoff_game(hand_radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "seed": "r8-l10-knockoff-0",
            "p1": {
                "hand": [KNOCKOFF, { "def": HIT_JOB, "radiant": hand_radiant }],
                "library": [SEVEN_SEVEN, SEVEN_SEVEN, SEVEN_SEVEN],
            },
            "p2": { "hand": [STOCKPILE], "library": [HIT_JOB] },
        }));
        s.play(KNOCKOFF, json!({}));
        s
    }

    #[test]
    fn r177_r60_28s_cues_do_not_tell_p2_whether_p1s_hidden_hand_card_was_already_radiant() {
        jackioh_cards::register_all();
        let plain = knockoff_game(false);
        let radiant = knockoff_game(true);

        for s in [&plain, &radiant] {
            let cues = events_of(&s.view("p2"), GameEventType::RadiantSet);
            assert_eq!(cues.len(), 2);
            assert!(must(s.hand("p1").into_iter().next(), "p1's Hit Job").radiant);
        }

        // R177: a cue on an unreadable card must not count p1's hidden Radiant cards: a `radiantSet` zone would tell p2 the hand held a non-Radiant card.
        indistinguishable(PlayerId::P2, &plain, &radiant);
    }

    /// The same pick over "field" (§8 #28): p1's lane-2 Sheepish is face-down (R33); the base-face trap is one of the picks (R242 draws the owner's hidden share by group sizes alone).
    fn trap_game(trap_radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "seed": "r8-l10-knockoff-trap-5",
            "p1": {
                "hand": [KNOCKOFF, STOCKPILE],
                "backrow": [{ "def": SHEEPISH, "lane": 2, "radiant": trap_radiant }],
                "library": [SEVEN_SEVEN, SEVEN_SEVEN, SEVEN_SEVEN],
            },
            "p2": { "hand": [STOCKPILE], "library": [HIT_JOB] },
        }));
        s.play(KNOCKOFF, json!({}));
        s
    }

    #[test]
    fn r177_r33_r60_28s_cues_do_not_tell_p2_whether_p1s_face_down_trap_was_already_radiant() {
        jackioh_cards::register_all();
        let plain = trap_game(false);
        let radiant = trap_game(true);

        for s in [&plain, &radiant] {
            assert_eq!(
                json_of(&s.view("p2").opponent.backrow[1]),
                json!({ "faceDown": true, "cost": 1 })
            );
            assert_eq!(events_of(&s.view("p2"), GameEventType::RadiantSet).len(), 2);
            assert!(must(s.backrow("p1", 2), "p1's trap").radiant);
        }

        // The owner's share lands by face (R60, R242), so a cue whose zone named the trap's lane would tell p2 the trap was base-face, which R33 keeps from p2.
        indistinguishable(PlayerId::P2, &plain, &radiant);
    }
}

// #23: the roll on an all-Radiant hand.
mod r177_23s_chance_on_a_hidden_hand {
    use super::*;

    fn dream_game(hand_radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "seed": "r8-l10-dream-8",
            "p1": { "hand": [DREAM, { "def": HIT_JOB, "radiant": hand_radiant }], "library": [SEVEN_SEVEN] },
            "p2": { "hand": [STOCKPILE], "library": [HIT_JOB] },
        }));
        s.play(DREAM, json!({}));
        s
    }

    #[test]
    fn r177_r60_r129_23s_cue_does_not_tell_p2_whether_p1s_hidden_hand_was_already_all_radiant() {
        jackioh_cards::register_all();
        let plain = dream_game(false);
        let radiant = dream_game(true);

        assert!(
            must(
                plain.hand("p1").into_iter().find(|card| card.def_id == HIT_JOB),
                "p1's Hit Job"
            )
            .radiant
        );
        assert!(
            plain
                .view("p2")
                .events
                .iter()
                .any(|event| event.event_type() == GameEventType::RadiantSet)
        );

        // R177 cues #23's unmade picks on the zone's Radiant cards; #23 skips its roll when nothing could change, so it never cues then, and a cue would tell p2 the hand held a non-Radiant card.
        indistinguishable(PlayerId::P2, &plain, &radiant);
    }
}

// R119's bookkeeping on `cardResolved`.
mod r119_the_arrivals_a_plays_card_resolved_names_stay_the_engines {
    use super::*;

    #[test]
    fn r119_r33_r97_card_resolveds_arrived_during_which_can_name_a_face_down_trap_the_plays_recruit_set_reaches_neither_seats_view()
     {
        jackioh_cards::register_all();
        // Classic #60's Radiant face recruits every permanent in the deck: a Recruit that sets a trap as it resolves.
        let mut s = scenario(json!({
            "seed": "edge-r8-hp-honeypot",
            "p1": {
                "hand": [{ "def": PILE_ON, "radiant": true }, MR_VANILLA],
                "library": [HONEYPOT, STOCKPILE, STOCKPILE],
                "mana": 8,
            },
            "p2": {
                "hand": [MR_VANILLA],
                "library": [MR_VANILLA, MR_VANILLA, MR_VANILLA, MR_VANILLA, MR_VANILLA, MR_VANILLA],
            },
        }));
        let power = must(s.hand("p1").into_iter().next(), "p1's Pile On");

        s.play(&power, json!({}));

        let honeypot = must(
            (1..=5)
                .filter_map(|lane| s.backrow("p1", lane))
                .find(|card| card.def_id == HONEYPOT),
            "the recruited Bear Honeypot",
        );
        assert_ne!(honeypot.face_up, Some(true));
        let resolved: Vec<Option<Vec<String>>> = s
            .events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::CardResolved {
                    instance_id,
                    arrived_during,
                    ..
                } if *instance_id == power.id => Some(arrived_during.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(resolved, vec![Some(vec![honeypot.id.clone()])]);

        for seat in [PlayerId::P1, PlayerId::P2] {
            assert!(!events_of(&s.view(seat), GameEventType::CardResolved).is_empty());
            assert!(!json_text(&s.view(seat).events).contains("arrivedDuring"));
        }
        assert!(!json_text(&s.view("p2").events).contains(&format!("\"{}\"", honeypot.id)));
    }
}

fn fixture_def(id: &str, type_: CardType) -> CardDef {
    let face = if type_ == CardType::Unit {
        json!({ "attack": 2, "health": 2, "keywords": [], "text": id })
    } else {
        json!({ "keywords": [], "text": id })
    };
    json_as(json!({
        "id": id,
        "index": id,
        "name": id,
        "set": "Core",
        "type": type_.as_str(),
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": 0,
        "base": face.clone(),
        "radiant": face,
    }))
}

static SETUP_NONCE: AtomicU32 = AtomicU32::new(0);

fn act_as(state: &GameState, player: PlayerId, body: ActionBody) -> GameState {
    let nonce = SETUP_NONCE.fetch_add(1, Ordering::SeqCst) + 1;
    let result = reduce(state, &Action::new(body, player, format!("edge-r9-view-{nonce}")));
    if let Some(error) = result.error {
        panic!("{error}");
    }
    result.state
}

fn named(event: &GameEvent) -> Vec<String> {
    let mut out = Vec::new();
    if let Value::Object(fields) = json_of(event) {
        for (key, value) in fields {
            if let Value::String(text) = &value
                && (key.ends_with("Id") || key.ends_with("Ids"))
            {
                out.push(text.clone());
            }
            if let Value::Array(items) = &value
                && key.ends_with("Ids")
            {
                out.extend(items.iter().filter_map(|item| item.as_str().map(str::to_string)));
            }
        }
    }
    out
}

fn registered_scripts_now() -> IndexMap<String, CardScripts> {
    match scripts_override() {
        Some(scripts) => scripts.clone(),
        None => registered_scripts().clone(),
    }
}

const ASKING: &str = "edge-r9-view-asks";

/// A card whose start-of-game clause asks as it arrives in a hand (R151), once: §2.1 step 4 runs it again. Setup draws no cast-on-draw card (R635), so this is what makes setup wait (R224).
fn asking(state: &mut GameState) {
    state
        .transient_defs
        .insert(ASKING.to_string(), fixture_def(ASKING, CardType::Spell));
    let script = Script {
        start_of_game: Some(hook(|ctx| {
            let asked = ctx
                .live_self()
                .and_then(|card| card.memory.get("asked"))
                .and_then(Value::as_bool)
                == Some(true);
            if asked {
                vec![]
            } else {
                vec![
                    remember(json_as(json!({ "key": "asked", "value": true }))),
                    choose_mode(json_as(json!({
                        "options": ["ok"],
                        "step": "ok",
                        "prompt": "the clause's question",
                    }))),
                ]
            }
        })),
        resume: [("ok", hook(|_ctx| vec![]))].into_iter().collect(),
        ..Script::default()
    };
    let mut scripts = registered_scripts_now();
    scripts.insert(
        ASKING.to_string(),
        CardScripts {
            base: script.clone(),
            radiant: script,
        },
    );
    register_scripts(scripts);
}

fn setup_p1_deck() -> Vec<String> {
    (1..=DECK_SIZE + 1)
        .map(|at| format!("core-{at:03}"))
        .filter(|id| id != "core-021")
        .collect()
}

fn setup_p2_deck() -> Vec<String> {
    (0..DECK_SIZE).map(|at| format!("core-{:03}", at + 30)).collect()
}

mod r224_r97_a_card_the_mulligan_returned_while_setup_waits {
    use super::*;

    #[test]
    fn r224_r97_r5710000_p2s_returned_opening_card_stays_unread_by_p1_while_p2s_replacements_clause_asks() {
        jackioh_cards::register_all();
        // p1's opening draw hits an asking card, so p2's opening deal happens inside p1's answer: its `drawn` events are in p1's view, redacted (R97).
        let mut begun: Option<GameState> = None;
        for at in 0..300 {
            let candidate = format!("edge-r9-view-deal-{at}");
            let mut game: GameState = create_game(&json_as(
                json!({ "seed": candidate, "decks": [setup_p1_deck(), setup_p2_deck()] }),
            ));
            asking(&mut game);
            let asker = new_instance(
                &mut game,
                ASKING,
                PlayerId::P1,
                Zone::Library { player: PlayerId::P1 },
            );
            game.players.p1.library[0] = asker;
            let state = begin_game(&game).state;
            if state
                .pending
                .as_ref()
                .is_some_and(|pending| pending.kind == PromptKind::Mode && pending.player_id == PlayerId::P1)
            {
                begun = Some(state);
                break;
            }
        }
        let mut state = must(begun, "a seed whose opening draw reaches the asking card");
        let first = must(state.pending.clone(), "p1's question");
        state = act_as(
            &state,
            PlayerId::P1,
            ActionBody::Answer {
                choice_id: first.id.clone(),
                selection: vec![Selection::Mode {
                    option: "ok".to_string(),
                }],
            },
        );
        assert_eq!(mulligan_owed(&state), vec![PlayerId::P1, PlayerId::P2]);
        assert!(!state.players.p2.hand.is_empty());

        let keep: Vec<String> = state.players.p1.hand.iter().map(|card| card.id.clone()).collect();
        state = act_as(&state, PlayerId::P1, ActionBody::Mulligan { keep });
        assert_eq!(mulligan_owed(&state), vec![PlayerId::P2]);

        // p2 returns one card and its replacement draw is the asking card, so setup waits (R224) with the returned card in no pile.
        let returned = must(state.players.p2.hand.first().cloned(), "a card for p2 to return");
        let cod = new_instance(
            &mut state,
            ASKING,
            PlayerId::P2,
            Zone::Library { player: PlayerId::P2 },
        );
        state.players.p2.library.insert(0, cod);
        let keep: Vec<String> = state
            .players
            .p2
            .hand
            .iter()
            .skip(1)
            .map(|card| card.id.clone())
            .collect();
        state = act_as(&state, PlayerId::P2, ActionBody::Mulligan { keep });
        assert_eq!(
            state.pending.as_ref().map(|pending| pending.kind),
            Some(PromptKind::Mode)
        );
        assert_eq!(
            state.pending.as_ref().map(|pending| pending.player_id),
            Some(PlayerId::P2)
        );

        let view = view_for(&state, PlayerId::P1);
        let deal = view
            .events
            .iter()
            .filter(|event| {
                matches!(
                    event,
                    GameEvent::Drawn {
                        player: PlayerId::P2,
                        ..
                    }
                )
            })
            .count();
        assert!(deal > 0);

        // §9.1: p2's hand is hidden from p1, and the card is on its way back to p2's hidden library.
        let leaks: Vec<&GameEvent> = view
            .events
            .iter()
            .filter(|event| {
                let names = named(event);
                names.contains(&returned.id) || names.contains(&returned.def_id)
            })
            .collect();
        assert!(leaks.is_empty(), "{}", json_text(&leaks));
    }
}

/// p2's view of the `radiantSet` events #28's play made, with their order.
fn knockoff_cues(seed: &str, hand_radiant: bool) -> (Vec<String>, Vec<GameEvent>) {
    let mut s = scenario(json!({
        "seed": seed,
        "p1": {
            "mana": 2,
            "hand": ["core-028", { "def": "core-016", "radiant": hand_radiant }],
            "library": [],
            "field": ["core-025"],
        },
    }));
    s.play("core-028", json!({}));
    let unit_id = must(s.unit("p1", 1), "p1's unit").id;
    let events = events_of(&s.view("p2"), GameEventType::RadiantSet);
    let order = events
        .iter()
        .filter_map(|event| match event {
            GameEvent::RadiantSet { instance_id, .. } => Some(if *instance_id == unit_id {
                "unit".to_string()
            } else {
                instance_id.clone()
            }),
            _ => None,
        })
        .collect();
    (order, events)
}

mod r177_r60_28s_cues_keep_the_hidden_faces_hidden {
    use super::*;

    #[test]
    fn r177_r60_28s_cue_on_an_all_radiant_hand_can_come_in_any_order_a_pick_could() {
        jackioh_cards::register_all();
        // Two worlds p2 cannot tell apart: p1's one hidden hand card is base-face (A) or Radiant (B). Either way #28's picks make p1's public unit Radiant and cue one hidden hand card, since R177 cues the pick R60 could not make.
        let seeds: Vec<String> = (0..40).map(|at| format!("edge-r9-view-28-{at}")).collect();
        let orders = |radiant: bool| -> IndexSet<String> {
            seeds
                .iter()
                .map(|seed| json_text(&knockoff_cues(seed, radiant).0))
                .collect()
        };
        let in_a = orders(false);
        let in_b = orders(true);
        for order in in_a.iter().chain(in_b.iter()) {
            let mut parsed: Vec<String> = serde_json::from_str(order).expect("an order is a JSON list");
            parsed.sort();
            assert_eq!(parsed, vec![HIDDEN_ID.to_string(), "unit".to_string()]);
        }
        let only_in_a: Vec<&String> = in_a.iter().filter(|order| !in_b.contains(*order)).collect();
        assert!(
            only_in_a.is_empty(),
            "A {} B {}",
            json_text(&in_a.iter().collect::<Vec<_>>()),
            json_text(&in_b.iter().collect::<Vec<_>>())
        );
    }

    #[test]
    fn r177_r60_28s_cue_for_a_pick_it_could_not_make_lands_where_its_owner_cannot_read_it_either() {
        jackioh_cards::register_all();
        // §3, §9.1: p1 must not learn which world it is in; cues to p1's own hand cards would spell out how many library cards were base-face.
        fn cues_for(library_radiant: bool) -> Vec<GameEvent> {
            let mut s = scenario(json!({
                "seed": "edge-r9-view-28-owner",
                "p1": {
                    "mana": 2,
                    "hand": ["core-028", { "def": "core-016", "radiant": true }, { "def": "core-005", "radiant": true }],
                    "library": [{ "def": "core-010", "radiant": library_radiant }],
                    "field": [],
                },
            }));
            s.play("core-028", json!({}));
            events_of(&s.view("p1"), GameEventType::RadiantSet)
        }
        let world_a = cues_for(false);
        let world_b = cues_for(true);
        fn shape(events: &[GameEvent]) -> Vec<String> {
            let mut shape: Vec<String> = events
                .iter()
                .map(|event| match event {
                    GameEvent::RadiantSet {
                        instance_id, zone, ..
                    } => format!(
                        "{}:{}",
                        zone.z(),
                        if instance_id == HIDDEN_ID {
                            "unread"
                        } else {
                            "read"
                        }
                    ),
                    _ => String::new(),
                })
                .collect();
            shape.sort();
            shape
        }
        assert_eq!(world_a.len(), 2);
        assert_eq!(
            shape(&world_b),
            shape(&world_a),
            "A {}\nB {}",
            json_text(&world_a),
            json_text(&world_b)
        );
    }
}

// R242, R243: a random pick over public and hidden cards.
const TEMPO_TIMMY: &str = "core-011";

mod r242_28s_pick_over_public_and_hidden_cards {
    use super::*;

    /// p1 plays #28 with one card left in hand and two in the library, all base-face in world A and all Radiant in world B, plus one public unit.
    fn odds_game(seed: &str, hidden_radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": {
                "mana": 2,
                "hand": [KNOCKOFF, { "def": HIT_JOB, "radiant": hidden_radiant }],
                "library": [
                    { "def": SEVEN_SEVEN, "radiant": hidden_radiant },
                    { "def": SEVEN_SEVEN, "radiant": hidden_radiant },
                ],
                "field": [TEMPO_TIMMY],
            },
            "p2": { "hand": [HIT_JOB], "library": [HIT_JOB] },
        }));
        s.play(KNOCKOFF, json!({}));
        s
    }

    fn outcome(s: &Scenario) -> String {
        let unit = must(
            s.view("p2").opponent.units.first().cloned().flatten(),
            "p1's unit",
        );
        let cues: Vec<String> = events_of(&s.view("p2"), GameEventType::RadiantSet)
            .iter()
            .filter_map(|event| match event {
                GameEvent::RadiantSet {
                    instance_id, zone, ..
                } => Some(if instance_id == HIDDEN_ID {
                    format!("hidden@{}", zone.z())
                } else {
                    "unit".to_string()
                }),
                _ => None,
            })
            .collect();
        json_text(&json!({ "unitRadiant": unit.radiant, "cues": cues }))
    }

    #[test]
    fn r242_r60_r177_28_picking_p1s_public_unit_or_not_does_not_tell_p2_whether_p1s_hidden_cards_were_radiant()
     {
        jackioh_cards::register_all();
        let seeds: Vec<String> = (0..24).map(|at| format!("r10-l10-knockoff-odds-{at}")).collect();
        let world_a: IndexSet<String> = seeds
            .iter()
            .map(|seed| outcome(&odds_game(seed, false)))
            .collect();
        let world_b: IndexSet<String> = seeds.iter().map(|seed| outcome(&odds_game(seed, true))).collect();
        // R177's cues make an all-Radiant hidden pile look like one the pick changed: every outcome p2 sees in world A is producible in world B.
        let only_in_a: Vec<&String> = world_a.iter().filter(|seen| !world_b.contains(*seen)).collect();
        assert!(
            only_in_a.is_empty(),
            "A {}\nB {}",
            json_text(&world_a.iter().collect::<Vec<_>>()),
            json_text(&world_b.iter().collect::<Vec<_>>())
        );
        assert!(world_a.iter().any(|seen| {
            serde_json::from_str::<Value>(seen).expect("an outcome is JSON")["unitRadiant"] == json!(false)
        }));
    }

    /// Exactly one hidden card is base-face: the Hit Job in world A, the trap in world B; #28's two picks end both worlds with the same faces.
    fn order_game(trap_base: bool) -> Scenario {
        let mut s = scenario(json!({
            "seed": "r10-l10-knockoff-order",
            "p1": {
                "mana": 2,
                "hand": [KNOCKOFF, { "def": HIT_JOB, "radiant": trap_base }],
                "field": [TEMPO_TIMMY],
                "backrow": [{ "def": SHEEPISH, "lane": 2, "radiant": !trap_base }],
                "library": [],
            },
            "p2": { "hand": [HIT_JOB], "library": [HIT_JOB] },
        }));
        s.play(KNOCKOFF, json!({}));
        s
    }

    #[test]
    fn r242_r33_r177_28s_event_order_does_not_tell_p2_whether_its_hidden_pick_was_p1s_hand_card_or_p1s_face_down_trap()
     {
        jackioh_cards::register_all();
        let hand_pick = order_game(false);
        let trap_pick = order_game(true);
        for s in [&hand_pick, &trap_pick] {
            assert!(must(s.unit("p1", 1), "Timmy").radiant);
            assert!(must(s.backrow("p1", 2), "Sheepish").radiant);
            assert!(must(s.hand("p1").into_iter().next(), "Hit Job").radiant);
            assert_eq!(
                json_of(&s.view("p2").opponent.backrow[1]),
                json!({ "faceDown": true, "cost": 1 })
            );
        }
        // Both worlds end all Radiant; which hidden card was base-face is what R33 and §9.1 keep from p2. The backrow follows the unit row, so a hidden pick after the public unit's could only be the trap; R242 sends public events first.
        indistinguishable(PlayerId::P2, &hand_pick, &trap_pick);
    }
}

mod r243_what_the_view_carries_of_a_card_beyond_its_printed_face {
    use super::*;

    fn hand_entry(view: &PlayerView, id: &str) -> Value {
        let HandView::Cards(hand) = &view.you.hand else {
            panic!("expected the viewer's own hand in full");
        };
        json_of(must(
            hand.iter().find(|card| card.instance_id == id),
            &format!("{id} in the viewer's hand"),
        ))
    }

    #[test]
    fn r243_a_corpse_eater_that_fed_in_its_owners_hand_shows_its_owner_the_stats_it_now_has() {
        jackioh_cards::register_all();
        let mut g = scenario(json!({
            "p1": {
                "hand": [CORPSE_EATER, "core-021"],
                "field": [{ "def": SEVEN_SEVEN, "lane": 1 }],
                "library": [MR_VANILLA, MR_VANILLA],
            },
            "p2": { "hand": ["core-021"], "field": [{ "def": TEMPO_TIMMY, "lane": 1 }], "library": [MR_VANILLA] },
        }));
        let eater = g.card(CORPSE_EATER).clone();
        g.attack(SEVEN_SEVEN, TEMPO_TIMMY);
        g.expect_in_zone(TEMPO_TIMMY, "graveyard");
        assert_eq!(g.card(&eater).buffs, AttackHealth { attack: 3, health: 3 });

        let entry = hand_entry(&g.view("p1"), &eater.id);
        assert_eq!(entry["attack"], json!(5), "the hand card's attack in p1's view");
        assert_eq!(entry["health"], json!(5), "the hand card's health in p1's view");
        assert_eq!(g.view("p2").opponent.hand, HandView::Count { count: 2 });
    }

    #[test]
    fn r243_r43_r151_a_heroic_power_in_its_owners_hand_shows_the_power_it_rolled_which_its_cost_alone_does_not_name()
     {
        jackioh_cards::register_all();
        let mut g = scenario(json!({
            "p1": { "hand": ["core-021"], "library": [HEROIC_POWER, MR_VANILLA, MR_VANILLA] },
            "p2": { "hand": ["core-021"], "library": [MR_VANILLA] },
        }));
        // The Heroic Power in hand holds no power until its Cry Discovers one (R3134002; the kept script rolled one on arrival through v0.5.11r, R151), so its view names none, and one it does hold is named.
        g.start_turn();
        let power = must(
            g.hand("p1").into_iter().find(|card| card.def_id == HEROIC_POWER),
            "the drawn Heroic Power",
        );
        assert!(power_of(&power).is_none());
        assert!(hand_entry(&g.view("p1"), &power.id).get("power").is_none());
        g.card_mut(&power.id).memory.insert(
            jackioh_engine::subsystems::hero_power::POWER_KEY.to_string(),
            json!("burn"),
        );
        let power = g.card(&power.id).clone();
        let rolled = must(power_of(&power), "a power on the Heroic Power");
        let entry = hand_entry(&g.view("p1"), &power.id);
        // The card costs (1) whatever power it holds (R752).
        assert_eq!(entry["cost"], json!(1));
        assert_eq!(
            entry["power"],
            json!(rolled.name.to_string()),
            "p1's view of the card names its power"
        );
    }

    #[test]
    fn r243_r77_r179_a_card_craft_a_card_fused_into_its_owners_hand_can_be_read_from_the_view_its_name_and_summed_stats_and_still_not_by_the_other_seat()
     {
        jackioh_cards::register_all();
        let mut g = scenario(json!({
            "p1": { "hand": ["core-092", "core-066", "core-021"], "library": [MR_VANILLA, MR_VANILLA] },
            "p2": { "hand": ["core-021"], "library": [MR_VANILLA] },
        }));
        let ingredients: Vec<CardInstance> = vec![g.card("core-092").clone(), g.card("core-066").clone()];
        let mut rng = create_rng(&g.state().seed, g.state().rng_cursor);
        let mut events: Vec<GameEvent> = Vec::new();
        let crafted = {
            let mut sink = EngineSink::new(g.state_mut(), &mut events, &mut rng);
            must(
                fuse(
                    &mut sink,
                    FuseArgs {
                        ingredients,
                        to_hand: Some(PlayerId::P1),
                        ..Default::default()
                    },
                ),
                "the crafted card",
            )
        };
        let def = must(
            g.state().transient_defs.get(&crafted.def_id).cloned(),
            "the fused definition in match state",
        );
        assert_eq!(def.name, "Felinor Fiender + The Rock");
        assert_eq!([def.base.attack, def.base.health], [Some(15), Some(17)]);

        // The definition exists only in match state (R179): the view is the only place its owner can read it.
        let own = g.view("p1");
        assert_eq!(
            own.defs
                .as_ref()
                .and_then(|defs| defs.get(&crafted.def_id))
                .map(|crafted_def| crafted_def.name.clone()),
            Some(def.name.clone())
        );
        assert_eq!(hand_entry(&own, &crafted.id)["attack"], json!(15));
        assert!(!json_text(&g.view("p2")).contains(&def.name));
        assert!(
            g.view("p2")
                .defs
                .as_ref()
                .and_then(|defs| defs.get(&crafted.def_id))
                .is_none()
        );
    }
}

mod r227_r177_a_card_set_face_down_takes_a_fresh_id {
    use super::*;

    const REMINISCE: &str = "core-072";
    const RENO: &str = "core-053";

    fn reset_sheepish() -> (Scenario, String, String) {
        let mut s = scenario(json!({
            "seed": "r227-reset-sheepish",
            "active": "p2",
            "p1": { "hand": [MR_VANILLA, RENO], "mana": 4, "library": [MR_VANILLA, MR_VANILLA, MR_VANILLA] },
            "p2": { "hand": [REMINISCE, RENO], "graveyard": [SHEEPISH], "mana": 4, "library": [MR_VANILLA, MR_VANILLA] },
        }));
        let old_id = must(
            s.state().players.p2.graveyard.first().map(|card| card.id.clone()),
            "Sheepish in p2's graveyard",
        );
        s.play(REMINISCE, json!({}));
        s.answer(json!(SHEEPISH));
        let back = must(
            s.state()
                .players
                .p2
                .hand
                .iter()
                .find(|card| card.id == old_id)
                .cloned(),
            "Sheepish back in p2's hand",
        );
        s.play(back, json!({}));
        let new_id = must(s.backrow("p2", 1), "Sheepish set face-down").id;
        (s, old_id, new_id)
    }

    #[test]
    fn r227_the_setters_own_events_carry_the_old_id_as_former_id_so_its_client_can_find_the_hand_card() {
        jackioh_cards::register_all();
        let (s, old_id, new_id) = reset_sheepish();
        assert_ne!(new_id, old_id);

        let played: Vec<(String, Option<String>)> = events_of(&s.view("p2"), GameEventType::CardPlayed)
            .into_iter()
            .filter_map(|event| match event {
                GameEvent::CardPlayed {
                    instance_id,
                    def_id,
                    former_id,
                    ..
                } if def_id == SHEEPISH => Some((instance_id, former_id)),
                _ => None,
            })
            .collect();
        assert_eq!(played, vec![(new_id.clone(), Some(old_id.clone()))]);
        let summoned: Vec<(String, Option<String>)> = events_of(&s.view("p2"), GameEventType::Summoned)
            .into_iter()
            .filter_map(|event| match event {
                GameEvent::Summoned {
                    instance_id,
                    def_id,
                    former_id,
                    ..
                } if def_id == SHEEPISH => Some((instance_id, former_id)),
                _ => None,
            })
            .collect();
        assert_eq!(summoned, vec![(new_id, Some(old_id))]);
    }

    #[test]
    fn r227_the_other_seat_sees_neither_id_while_the_card_is_face_down_and_no_former_id_at_all() {
        jackioh_cards::register_all();
        let (s, old_id, new_id) = reset_sheepish();
        let view = json_text(&s.view("p1"));
        assert!(!view.contains(&format!("\"{old_id}\"")));
        assert!(!view.contains(&format!("\"{new_id}\"")));
        assert!(!view.contains("formerId"));
        let returned: Vec<GameEvent> = s
            .view("p1")
            .events
            .into_iter()
            .filter(|event| json_of(event).get("defId").and_then(Value::as_str) == Some(SHEEPISH))
            .collect();
        assert!(returned.is_empty(), "{returned:?}");
    }

    #[test]
    fn r227_r97_once_the_trap_fires_and_is_public_the_events_that_named_its_old_id_read_openly_again() {
        jackioh_cards::register_all();
        let (mut s, old_id, _new_id) = reset_sheepish();
        s.end_turn();
        assert_eq!(s.state().active, PlayerId::P1);
        s.play(MR_VANILLA, json!({}));
        assert!(
            s.state()
                .players
                .p2
                .graveyard
                .iter()
                .any(|card| card.def_id == SHEEPISH)
        );

        let naming: Vec<GameEvent> = s
            .view("p1")
            .events
            .into_iter()
            .filter(|event| json_text(event).contains(&format!("\"{old_id}\"")))
            .collect();
        assert!(naming.iter().any(|event| json_text(event).contains(SHEEPISH)));
    }

    /// R1074000: in a duel a card in no pile last seen in a hand was passed out of it, but a face-down card left its hand under its old id (R227), so once the trap fires its return reads openly as in 1v1.
    #[test]
    fn r1074000_r227_in_a_duel_a_card_set_from_a_hand_is_judged_where_it_went_not_as_passed() {
        jackioh_cards::register_all();
        let (mut s, old_id, _new_id) = reset_sheepish();
        as_a_duel(&mut s);
        s.end_turn();
        s.play(MR_VANILLA, json!({}));
        let returned = s.view("p1").events.into_iter().any(|event| {
            matches!(&event, GameEvent::AddedToHand { instance_id, def_id, .. }
                if *instance_id == old_id && def_id == SHEEPISH)
        });
        assert!(returned, "p1 reads the fired trap's return to hand by its old id");
    }
}

/// R1074000: a card in no pile last shown in a hand was passed out of it, but a unit token bounced off the field ceases to exist on its way (R11), so it reached none:
mod r1074000_r11_a_unit_token_bounced_in_a_duel_reached_no_hand {
    use super::*;

    const FLOOD: &str = "core-017";
    const RUSH_TOKEN: &str = "core-t-rush";

    #[test]
    fn r1074000_r11_both_seats_read_a_unit_token_flood_bounced_off_the_field() {
        jackioh_cards::register_all();
        let mut s = scenario(json!({
            "seed": "r1074000-flood",
            "p1": { "hand": [FLOOD], "mana": 4, "library": [MR_VANILLA, MR_VANILLA] },
            "p2": { "field": [{ "def": RUSH_TOKEN, "lane": 1 }], "library": [MR_VANILLA, MR_VANILLA] },
        }));
        as_a_duel(&mut s);
        let token = must(s.unit("p2", 1), "p2's Rush Token").id;
        s.play(FLOOD, json!({}));
        assert!(
            find_instance(s.state(), &token).is_none(),
            "the token ceased to exist (R11)"
        );

        for seat in PLAYER_IDS {
            let bounced = events_of(&s.view(seat), GameEventType::Bounced)
                .into_iter()
                .any(|event| {
                    matches!(&event, GameEvent::Bounced { instance_id, def_id, .. }
                        if *instance_id == token && def_id == RUSH_TOKEN)
                });
            assert!(bounced, "{seat} reads the bounced token");
        }
        assert_eq!(
            create_invariant_monitor(s.state()).hidden(s.state()),
            Vec::<String>::new()
        );
    }
}
