//! A play, and a cast, from §10.5 step 1 to step 8 (SPEC §2.3, §2.4, §4.5, §6.3 Sacrifice and
//! Tribute, §3.2, §9.3, §10.5, R17, R34, R57, R59, R65, R70, R210).
//!  - R70: a cast is a play, so it runs §10.5's steps and is whole, state check included (§4.5, R59).
//!  - R17: Unstable Clone Machine copies the face that resolved even when the card ceased to exist (R34, R57).
//!  - R65: X is a play-time choice, so an X-cost Spell back in hand costs 0.
//!  - R210: the zone a play names is held while its Tribute is paid; a tributed Reborn unit returns (§6.1).
//!  - R217, R58, §10.3: a cast's draw continues its chain; the loop's cap bounds every trigger.
//!  - R2067000: one action casts at most 60 cast-on-draw cards over all its chains.

use jackioh_cards::register_all;
use jackioh_engine::effects;
use jackioh_engine::testkit::*;
use jackioh_engine::wire::PlayerId::{P1, P2};

const RAPID_REPLENISH: &str = "core-010";
const BOOK_OF_HEAL: &str = "classic-003";
const HEALING_FLASK: &str = "vainglorious-056";
const RIGHT_HOUSE: &str = "core-003";
const STOCKPILE: &str = "core-005";
const VANILLA: &str = "core-008";
const TIMMY: &str = "core-011";
const HINDER: &str = "core-021";
const DIVIDEND: &str = "core-024";
/// A Unit for Efficiency Dividend's damage to name (R5691009).
const WALL: &str = "stand-in (1) 1/30";
const BLOOD_RIDDEN: &str = "core-027";
const CLONE_MACHINE: &str = "core-033";
const QUICKSTRIKER: &str = "core-038";
const SHEEPISH: &str = "core-041";
const RENO: &str = "core-053";
const GIFTED: &str = "core-064";
const ROCK: &str = "core-066";
const FULLSEND: &str = "core-078";
const TWINSPELL: &str = "core-079";
const INFINITE_RESERVES: &str = "core-075";
const GOING_LONG: &str = "core-084";
const SUPER_VIRUS: &str = "core-090-1";
const LIBRARY: &[&str] =
    &[VANILLA, VANILLA, VANILLA, VANILLA, VANILLA, VANILLA, VANILLA, VANILLA, VANILLA, VANILLA];

fn find_index(events: &[GameEvent], matches: impl Fn(&GameEvent) -> bool) -> i64 {
    events.iter().position(matches).map_or(-1, |at| at as i64)
}

/// The client reads a play from the hand off its payment (`apps/web/src/fx/memory.ts`, `paidPlay`).
#[test]
fn r10184000_a_0_cost_play_reports_its_mana_before_its_announce_and_an_activates_cast_does_not() {
    register_all();
    let mut g = scenario(json!({
        "p1": {
            "hand": [RAPID_REPLENISH],
            "backrow": [{ "def": HEALING_FLASK, "faceUp": true }],
            "library": LIBRARY,
        },
        "p2": { "library": LIBRARY },
    }));
    let paid_before = |events: &[GameEvent], def: &str| -> bool {
        let announced = events
            .iter()
            .position(|event| matches!(event, GameEvent::CardAnnounced { def_id, cost_paid: 0, .. } if def_id == def))
            .expect("announced at 0");
        events[..announced].iter().any(|event| matches!(event, GameEvent::ManaChanged { player: P1, .. }))
    };

    let from = g.events().len();
    g.play(RAPID_REPLENISH, json!({}));
    assert!(paid_before(&g.events()[from..], RAPID_REPLENISH));

    let from = g.events().len();
    g.activate(HEALING_FLASK, json!({ "ability": "pour", "targets": [{ "pick": "hero", "player": "p1" }] }));
    assert!(!paid_before(&g.events()[from..], BOOK_OF_HEAL));
}

mod r70_a_cast_on_draw_card_is_cast_through_10_5_s_steps_and_is_whole_before_the_draw_repeats {
    use super::*;

    #[test]
    fn r70_a_cast_on_draw_spell_s_echo_repeat_resolves_before_the_draw_repeats_2_4_10_5_step_6() {
        register_all();
        // p1 activates Twinspell (R3044000), then plays #75, whose Cry's draw casts #27 Blood Ridden
        // (R70: a cast takes the grant); its resolution and Echo repeat (§10.5 step 6) find no card
        // to make Radiant; only then does the draw repeat (§2.4).
        let mut g = scenario(json!({
            "p1": {
                "hand": [TWINSPELL, INFINITE_RESERVES],
                "field": [{ "def": VANILLA, "lane": 1 }],
                "library": [BLOOD_RIDDEN, VANILLA, VANILLA],
            },
            "p2": { "field": [{ "def": VANILLA, "lane": 1 }], "library": [VANILLA, VANILLA] },
        }));

        g.play(TWINSPELL, json!({}));
        g.activate(TWINSPELL, json!({}));
        g.play(INFINITE_RESERVES, json!({})); // its Cry's draw casts Blood Ridden

        // Both resolutions ran: 7 health each (R18), the grant spent.
        g.expect_health(P1, 16);
        g.expect_in_zone(BLOOD_RIDDEN, "graveyard");
        let drawn_after: Vec<CardInstance> =
            g.hand(P1).iter().filter(|card| card.def_id == VANILLA).cloned().collect();
        assert_eq!(drawn_after.len(), 1);
        assert_eq!(drawn_after.first().map(|card| card.radiant), Some(false));

        let resolved_at = find_index(
            g.events(),
            |event| matches!(event, GameEvent::CardResolved { def_id, .. } if def_id == BLOOD_RIDDEN),
        );
        let next_draw_at = find_index(
            g.events(),
            |event| matches!(event, GameEvent::Drawn { player, def_id, .. } if *player == P1 && def_id == VANILLA),
        );
        assert!(resolved_at >= 0);
        assert!(next_draw_at > resolved_at);
    }

    #[test]
    fn r59_the_state_check_runs_after_each_cast_on_draw_cast_so_a_hero_at_0_ends_the_game_before_the_draw_repeats_4_5_2_4()
     {
        register_all();
        // §4.5: the check runs after one cast-on-draw cast: p1 dies there and the draw never repeats.
        let mut g = scenario(json!({
            "active": "p2",
            "turn": 8,
            "p1": { "health": 7, "field": [{ "def": VANILLA, "lane": 1 }], "library": [BLOOD_RIDDEN, VANILLA, VANILLA] },
            "p2": { "field": [{ "def": VANILLA, "lane": 1 }], "library": [VANILLA, VANILLA] },
        }));

        g.end_turn(); // p2 → p1: the draw casts Blood Ridden

        assert_eq!(g.state().result.as_ref().map(|result| result.winner), Some(Winner::P2));
        assert_eq!(g.hand(P1).iter().filter(|card| card.def_id == VANILLA).count(), 0);
        assert_eq!(g.pile(P1, "library").len(), 2);
    }

    #[test]
    fn r2179002_quickstriker_s_x_counts_no_cast_on_draw_so_a_chain_of_two_hinders_deals_nothing_8_38() {
        register_all();
        // The draw casts Hinder twice, then reaches Mr. Vanilla (§2.4, R58). A cast on draw is no
        // play (R2179002), so §8 #38's X is 0 for both.
        let mut g = scenario(json!({
            "active": "p2",
            "turn": 8,
            "p1": { "backrow": [QUICKSTRIKER], "field": [{ "def": VANILLA, "lane": 1 }], "library": [HINDER, HINDER, VANILLA] },
            "p2": { "field": [{ "def": VANILLA, "lane": 1 }], "library": [RENO, RENO] },
        }));

        g.end_turn(); // p2 → p1: the draw chain casts both Hinders

        assert_eq!(g.state().active, P1);
        assert_eq!(g.state().players.p1.turn_log.cards_played, 0);
        g.expect_health(P2, 30);
    }

    #[test]
    fn r2179002_gifted_program_passes_a_cast_on_draw_card_by_and_makes_the_first_card_played_radiant_10_5_step_3()
     {
        register_all();
        // Gifted Program (§8 #64): Hinder cast on draw is no play (R2179002), so it stays base.
        let mut g = scenario(json!({
            "active": "p2",
            "turn": 8,
            "p1": { "backrow": [GIFTED], "field": [{ "def": VANILLA, "lane": 1 }], "library": [HINDER, VANILLA, VANILLA] },
            "p2": { "field": [{ "def": VANILLA, "lane": 1 }], "library": [RENO, RENO] },
        }));

        g.end_turn(); // p2 → p1: the draw casts Hinder

        assert_eq!(g.state().active, P1);
        let hinder = g.card(HINDER).clone();
        g.expect_in_zone(&hinder.id, "graveyard");
        assert!(!hinder.radiant);
        let drawn = g
            .hand(P1)
            .into_iter()
            .find(|card| card.def_id == VANILLA)
            .map(|card| card.id)
            .expect("the drawn Mr. Vanilla");
        g.play(&drawn, json!({ "zone": 2 }));
        assert!(g.card(&drawn).radiant);
    }

    #[test]
    fn r70_r2179002_fullsend_s_granted_combo_draw_1_also_fires_for_a_cast_on_draw_card_that_is_no_play_10_5_step_5()
     {
        register_all();
        // Mr. Vanilla's Combo draws Hinder (a cast, no play, R2179002), so its granted Combo draws a
        // Reno; the Cry's random discard (R682) eats it and the repeating draw (§2.4) brings the other.
        let mut g = scenario(json!({
            "p1": { "hand": [{ "def": FULLSEND, "radiant": true }, VANILLA], "library": [HINDER, RENO, RENO, RENO, RENO] },
            "p2": { "field": [{ "def": VANILLA, "lane": 1 }], "library": [RENO, RENO] },
        }));

        g.play(FULLSEND, json!({}));
        g.play(VANILLA, json!({}));

        assert_eq!(g.state().players.p1.turn_log.cards_played, 2);
        g.expect_in_zone(HINDER, "graveyard");
        assert_eq!(g.hand(P1).iter().filter(|card| card.def_id == RENO).count(), 1);
        assert_eq!(g.pile(P1, "library").len(), 2);
    }
}

mod r2179002_a_card_answering_a_play_passes_a_cast_on_draw_by {
    use super::*;

    const HONEYPOT: &str = "core-060";
    const ZAO_GAO: &str = "core-080";
    const TOMMY: &str = "classicplus-026";
    const TRUTHER: &str = "vainglorious-003";
    /// #9116: Sheepish, Explosive Runes, Cognitive Dissonance and Overfitting, each on a played Unit.
    const UNIT_TRAPS: [&str; 4] =
        [SHEEPISH, "traininggrounds-014", "infiniteassault-043", "infiniteassault-188"];

    fn set_trap(trap: &str, radiant: bool) -> Value {
        json!({ "def": trap, "radiant": radiant, "faceUp": false, "lane": 1 })
    }

    fn traps_fired(g: &Scenario) -> Vec<String> {
        g.events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::TrapFired { def_id, .. } => Some(def_id.clone()),
                _ => None,
            })
            .collect()
    }

    /// The trap in `owner`'s backrow is still set, and `unit`, cast on draw or on discard, stands as it
    /// was cast. `resolved` proves the trap was asked: its `cardResolved` went out, reporting `onDraw`.
    fn assert_passed_by(g: &Scenario, trap: &str, owner: PlayerId, unit: &str, radiant: bool) {
        let resolved = g.events().iter().any(|event| {
            matches!(event, GameEvent::CardResolved { def_id, on_draw: Some(true), .. } if def_id == unit)
        });
        assert!(resolved, "{trap} radiant={radiant}: {unit} was cast and resolved");
        assert_eq!(traps_fired(g), Vec::<String>::new(), "{trap} radiant={radiant}");
        let set = g.backrow(owner, 1).expect("the trap's zone");
        assert_eq!((set.def_id.as_str(), set.face_up), (trap, Some(false)), "radiant={radiant}");
        let caster = if owner == P1 { P2 } else { P1 };
        assert!(
            [1, 2, 3, 4, 5]
                .into_iter()
                .filter_map(|lane| g.unit(caster, lane))
                .any(|card| card.def_id == unit && card.damage == 0),
            "{trap} radiant={radiant}: {unit} stands"
        );
    }

    #[test]
    fn r2179002_unstable_clone_machine_copies_no_card_cast_on_draw_and_copies_the_next_card_played() {
        register_all();
        // Hinder cast on draw is no play: Clone Machine copies nothing of it.
        let mut g = scenario(json!({
            "active": "p2",
            "turn": 8,
            "p1": { "backrow": [CLONE_MACHINE], "field": [{ "def": VANILLA, "lane": 1 }], "library": [HINDER, VANILLA, VANILLA] },
            "p2": { "field": [{ "def": VANILLA, "lane": 1 }], "library": [RENO, RENO] },
        }));

        g.end_turn(); // p2 → p1: the draw casts Hinder

        assert_eq!(g.state().active, P1);
        assert!(!g.pile(P1, "library").iter().any(|card| card.def_id == HINDER));
        let drawn = g
            .hand(P1)
            .into_iter()
            .find(|card| card.def_id == VANILLA)
            .map(|card| card.id)
            .expect("the drawn Mr. Vanilla");
        let library = g.pile(P1, "library").len();
        g.play(&drawn, json!({ "zone": 2 }));
        assert_eq!(g.pile(P1, "library").len(), library + 3);
    }

    #[test]
    fn r2179002_bear_honeypot_does_not_reveal_on_a_card_its_opponent_casts_on_draw() {
        register_all();
        let mut g = scenario(json!({
            "active": "p2",
            "turn": 8,
            "p1": { "field": [{ "def": VANILLA, "lane": 1 }], "library": [{ "def": HINDER, "radiant": true }, VANILLA, VANILLA] },
            "p2": { "backrow": [{ "def": HONEYPOT, "faceUp": false, "lane": 1 }], "library": [RENO, RENO] },
        }));

        g.end_turn(); // p2 → p1: the draw casts Hinder

        assert_eq!(g.state().active, P1);
        assert!(g.events().iter().any(|event| matches!(event, GameEvent::CardPlayed { def_id, on_draw: Some(true), .. } if def_id == HINDER)));
        assert!(!g.events().iter().any(|event| matches!(event, GameEvent::TrapFired { .. })));
        assert_eq!(g.card(HONEYPOT).face_up, Some(false));
    }

    #[test]
    fn r2179002_a_trap_on_a_played_unit_stays_set_on_a_unit_cast_on_draw() {
        register_all();
        for trap in UNIT_TRAPS {
            for radiant in [false, true] {
                let mut g = scenario(json!({
                    "active": "p2",
                    "turn": 8,
                    "p1": { "library": [TOMMY, VANILLA, VANILLA] },
                    "p2": { "backrow": [set_trap(trap, radiant)], "hand": [VANILLA], "library": [RENO, RENO] },
                }));

                g.end_turn(); // p2 → p1: the draw casts Tommy Tempo, which ends p1's turn

                assert_passed_by(&g, trap, P2, TOMMY, radiant);
            }
        }
    }

    #[test]
    fn r2179002_r5865010_a_trap_on_a_played_unit_stays_set_on_a_unit_cast_on_discard() {
        register_all();
        for trap in UNIT_TRAPS {
            for radiant in [false, true] {
                // A Spell discards, so no play of a Unit is made: 3-Mans Truther is the hand's one card left.
                let mut g = scenario(json!({
                    "p1": { "hand": [ZAO_GAO, TRUTHER], "library": LIBRARY, "mana": 10 },
                    "p2": { "backrow": [set_trap(trap, radiant)], "library": LIBRARY },
                }));

                g.play(ZAO_GAO, json!({}));

                assert_passed_by(&g, trap, P2, TRUTHER, radiant);
            }
        }
    }

    #[test]
    fn r2179002_r70_the_same_traps_still_spring_on_a_unit_played_from_hand_and_on_one_cast_by_a_card() {
        register_all();
        const CASTER: &str = "r2179002-cast-a-unit";
        for trap in UNIT_TRAPS {
            for radiant in [false, true] {
                for cast in [false, true] {
                    let mut g = scenario(json!({
                        "p1": { "hand": [VANILLA, STOCKPILE], "library": LIBRARY, "mana": 10 },
                        "p2": { "backrow": [set_trap(trap, radiant)], "library": LIBRARY },
                    }));

                    if cast {
                        super::super::fixture(
                            &mut g,
                            CASTER,
                            CardType::Spell,
                            Script {
                                cry: Some(hook(|_ctx| {
                                    vec![effects::cast_new(effects::CastNewArgs {
                                        def: effects::CastNewDef::Id(VANILLA.to_string()),
                                        radiant: None,
                                        how: effects::CastHow::default(),
                                    })]
                                })),
                                ..Script::default()
                            },
                            None,
                        );
                        let spell = super::super::in_hand(&mut g, CASTER, P1);
                        g.play(&spell.id, json!({}));
                    } else {
                        g.play(VANILLA, json!({ "zone": 1 }));
                    }

                    assert_eq!(traps_fired(&g), vec![trap.to_string()], "radiant={radiant} cast={cast}");
                }
            }
        }
    }
}

mod r17_unstable_clone_machine_copies_the_card_after_it_resolves {
    use super::*;

    #[test]
    fn r17_unstable_clone_machine_shuffles_its_copies_in_after_the_played_spell_resolves_not_before_10_5_step_7()
     {
        register_all();
        // R17, §10.5 step 7: the Machine fires after the card resolves, so Stockpile's two draws find
        // the library empty (fatigue 1, then 2, §2.4) and only then do the 3 copies go in.
        let mut g = scenario(json!({
            "p1": { "hand": [STOCKPILE], "backrow": [CLONE_MACHINE], "library": [] },
            "p2": { "field": [{ "def": VANILLA, "lane": 1 }], "library": [RENO] },
        }));

        g.play(STOCKPILE, json!({}));

        assert_eq!(g.hand(P1).len(), 0);
        let library: Vec<String> = g.pile(P1, "library").iter().map(|card| card.def_id.clone()).collect();
        assert_eq!(library, vec![STOCKPILE, STOCKPILE, STOCKPILE]);
        assert_eq!(g.state().players.p1.fatigue_count, 2);
        g.expect_health(P1, 30 - 1 - 2 + 5);
    }

    #[test]
    fn r57_unstable_clone_machine_copies_a_radiant_tempo_timmy_that_sheepish_turned_into_a_sheep_as_radiant_r34()
     {
        register_all();
        let mut g = scenario(json!({
            "p1": {
                "hand": [{ "def": TIMMY, "radiant": true }, VANILLA],
                "backrow": [{ "def": CLONE_MACHINE, "lane": 1 }],
                "library": LIBRARY,
            },
            "p2": { "hand": [VANILLA], "backrow": [{ "def": SHEEPISH, "lane": 1 }], "library": LIBRARY },
        }));
        let timmy = g.card(TIMMY).clone();
        g.play(TIMMY, json!({ "zone": 1 }));
        assert!(g.events().iter().any(
            |event| matches!(event, GameEvent::Transformed { instance_id, .. } if *instance_id == timmy.id)
        ));

        let copies: Vec<CardInstance> =
            g.pile(P1, "library").iter().filter(|card| card.def_id == TIMMY).cloned().collect();
        assert_eq!(copies.len(), 3);
        assert_eq!(copies.iter().map(|card| card.radiant).collect::<Vec<_>>(), vec![true, true, true]);
    }
}

mod r65_x_is_chosen_for_one_play {
    use super::*;

    #[test]
    fn r65_efficiency_dividend_returned_at_end_of_turn_does_not_keep_the_x_it_was_played_for_2_3() {
        register_all();
        let mut g = scenario(json!({
            "p1": { "hand": [DIVIDEND, VANILLA], "library": LIBRARY },
            "p2": { "hand": [VANILLA], "field": [WALL], "library": LIBRARY },
        }));
        let dividend = g.card(DIVIDEND).clone();
        // R5691009: the damage names a Unit.
        let wall = g.card(WALL).id.clone();
        g.play(
            DIVIDEND,
            json!({ "x": 3, "modes": ["damage"], "targets": [{ "pick": "instance", "instanceId": wall }] }),
        );
        g.end_turn();
        g.expect_in_zone(&dividend.id, "hand");
        assert_eq!(effective_cost(g.state(), g.card(&dividend.id), CostOptions::default()), 0);
        let hand = g.view(P1).you.hand;
        let in_view = match &hand {
            HandView::Cards(cards) => cards.iter().find(|card| card.instance_id == dividend.id).cloned(),
            HandView::Count { .. } => None,
        };
        assert_eq!(in_view.map(|card| card.cost), Some(0));
    }
}

mod r210_the_tribute_a_play_pays {
    use super::*;

    #[test]
    fn r210_a_right_house_defender_tributed_to_the_rock_returns_through_reborn_since_a_sacrifice_is_a_death_6_1_6_3()
     {
        register_all();
        let mut g = scenario(json!({
            "p1": { "hand": [ROCK, VANILLA], "field": [{ "def": RIGHT_HOUSE, "lane": 1 }], "library": LIBRARY },
            "p2": { "hand": [VANILLA], "library": LIBRARY },
        }));
        let guard = g.card(RIGHT_HOUSE).clone();
        // Can't Defend leaves no Defense switch to keep the turn going, so the Rock's cost may end it.
        let turn = g.state().turn;
        g.play(ROCK, json!({ "zone": 2, "tributes": [guard.id] }));

        g.expect_in_zone(&guard.id, "field");
        assert_eq!(g.unit(P1, 1).map(|card| card.id.clone()), Some(guard.id.clone()));
        assert_eq!(g.card(&guard.id).reborn_spent, Some(true));
        assert_eq!(g.card(&guard.id).summoned_turn, Some(turn));
    }

    #[test]
    fn r210_the_rock_tributing_a_radiant_right_house_defender_still_lands_in_the_zone_it_named() {
        register_all();
        let mut g = scenario(json!({
            "p1": {
                "hand": [ROCK, VANILLA],
                "field": [{ "def": RIGHT_HOUSE, "radiant": true, "lane": 2 }],
                "library": LIBRARY,
            },
            "p2": { "hand": [VANILLA], "library": LIBRARY },
        }));
        let guard = g.card(RIGHT_HOUSE).clone();
        let rock = g.card(ROCK).clone();
        // Step 2's tribute fires the radiant Death (R64); lane 1 is held for The Rock, so the summon takes lane 3.
        g.play(ROCK, json!({ "zone": 1, "tributes": [guard.id] }));

        g.expect_in_zone(&rock.id, "field");
        assert_eq!(g.unit(P1, 1).map(|card| card.id.clone()), Some(rock.id.clone()));
        let units: Vec<CardInstance> =
            g.state().players.p1.units.iter().flat_map(|pile| pile.iter().flatten()).cloned().collect();
        assert!(units.iter().any(|card| card.def_id == RIGHT_HOUSE && card.id != guard.id));
    }
}

mod r449_a_replacing_card_is_announced_where_it_lands {
    use super::*;

    #[test]
    fn r449_r210_a_replaced_tribute_play_is_announced_in_the_zone_it_lands_in() {
        register_all();
        let mut g = scenario(json!({
            "p1": { "hand": [ROCK], "field": [{ "def": VANILLA, "lane": 2 }], "library": LIBRARY },
            "p2": { "hand": [VANILLA], "library": LIBRARY },
        }));
        let fed = g.unit(P1, 2).expect("the tribute");
        let turn = g.state().turn;
        g.state_mut().players.p1.mods.push(PlayerModifier {
            id: "m-r449".to_string(),
            expiry: ModifierExpiry::ThisTurn { turn },
            kind: ModifierKind::ReplacePlays { def_id: VANILLA.to_string(), radiant: false },
        });
        g.play(ROCK, json!({ "zone": 1, "tributes": [fed.id] }));
        let lane_of = |kind: &str| {
            g.last_events_of(kind)
                .first()
                .map(|event| serde_json::to_value(event).unwrap_or_default()["lane"].clone())
        };
        let announced = lane_of("cardAnnounced");
        assert!(announced.is_some(), "the replacement is announced");
        assert_eq!(announced, lane_of("summoned"), "and lands where it was announced");
    }
}

mod r217_a_draw_a_cast_makes_continues_its_chain {
    use super::*;

    #[test]
    fn r217_a_super_virus_cast_under_fullsend_s_combo_draw_is_one_chain_bounded_by_r58_s_cap_2_4_r70_9_3() {
        register_all();
        // /fullsend makes every card p1 plays Combo: draw 1, a cast included (R70).
        let mut g = scenario(json!({
            "p1": {
                "hand": [{ "def": FULLSEND, "radiant": true }, VANILLA],
                "backrow": [GOING_LONG, INFINITE_RESERVES],
                "library": [SUPER_VIRUS],
                "mana": 4,
            },
            "p2": { "hand": [VANILLA], "field": [VANILLA], "library": [VANILLA, VANILLA] },
        }));
        g.play(FULLSEND, json!({}));

        g.play(VANILLA, json!({}));
        assert!(g.state().pending.is_none());
        let casts = g
            .last_events()
            .iter()
            .filter(|event| matches!(event, GameEvent::CardPlayed { def_id, .. } if def_id == SUPER_VIRUS))
            .count();
        assert!(casts > 0);
        assert!(casts as i32 <= CAST_ON_DRAW_CHAIN_CAP);
        assert_eq!(g.state().cast_chain, None);
    }
}

const RECYCLER: &str = "classic-064";
const ALUNETH: &str = "meditative-080";

mod r2067000_one_action_casts_at_most_cast_on_draw_action_cap_cards {
    use super::*;

    #[test]
    fn r2067000_r2179002_an_end_turn_s_hinders_beside_both_players_recyclers_stop_at_the_actions_cap() {
        register_all();
        // Fuzz seed 9688: a cast on draw is no play (R2179002), so a library runs dry first; p1's end
        // of turn casts Hinders in chains of 20 (R58, R217) and the same action starts p2's turn;
        // the cap counts either side's casts.
        let mut s = scenario(json!({
            "p1": {
                "hand": [VANILLA, VANILLA],
                "backrow": [ALUNETH, RECYCLER, CLONE_MACHINE],
                "library": vec![HINDER; LIBRARY_CAP as usize],
            },
            "p2": {
                "hand": [VANILLA, VANILLA],
                "backrow": [RECYCLER],
                "library": vec![HINDER; LIBRARY_CAP as usize],
            },
        }));

        s.end_turn();
        assert!(s.state().pending.is_none());
        assert_eq!(s.state().active, P2);
        let casts = |player| {
            s.last_events()
                .iter()
                .filter(|event| {
                    matches!(event, GameEvent::CardPlayed { def_id, player: by, .. } if def_id == HINDER && *by == player)
                })
                .count() as i32
        };
        assert_eq!(casts(P1) + casts(P2), CAST_ON_DRAW_ACTION_CAP);
        assert!(casts(P2) > 0, "the cap spans the turn the action ends");
        assert!(!s.last_events().iter().any(|event| matches!(event, GameEvent::ShuffledIn { .. })));
        assert!(s.state().players[P1].library.is_empty());
        assert_eq!(s.state().cast_chain, None);
        assert!(s.hand(P2).iter().any(|card| card.def_id == HINDER));
    }
}

const CHAOS: &str = "core-095";
const MENACE: &str = "core-019";

/// #95's roll is the first rng draw of its play; `chaos_cursor_for` finds the cursor for the effect
/// the test needs, so the seed is arbitrary.
const CHAOS_SEED: &str = "chaos-card";
fn chaos_cursor_for(effect: &str) -> u32 {
    cursor_where(CHAOS_SEED, |cursor| {
        subsystems::roll_chaos_effects(
            &mut Rng::new(CHAOS_SEED, cursor),
            false,
            Some(subsystems::CHAOS_EFFECTS),
        )
        .first()
        .is_some_and(|rolled| rolled.name == effect)
    })
}

mod r58_10_3_the_resolution_loop_runs_until_the_rules_say_it_is_done {
    // A random game filled p2's library with #90's Super-Viruses beside p1's #33, and p2's #95 threw
    // out of `reduce`: "draw your whole library" is one draw per card (R58), each casting at most 20
    // (R58, R217), every cast a play #33 answers (R70). R350 holds a virus's copies to the end of the turn.
    use super::*;

    #[test]
    fn r58_r350_a_call_to_chaos_that_draws_a_library_of_55_super_viruses_beside_unstable_clone_machine_resolves_instead_of_throwing_10_3_r217_r70()
     {
        register_all();
        let mut s = scenario(json!({
            "seed": CHAOS_SEED,
            "p1": {
                "hand": [CHAOS, MENACE],
                "mana": 8,
                "backrow": [GOING_LONG, CLONE_MACHINE],
                "library": vec![SUPER_VIRUS; 55],
            },
        }));
        s.state_mut().rng_cursor = chaos_cursor_for("draw");

        s.play(CHAOS, json!({}));
        assert!(s.state().pending.is_none());
        let casts = s
            .events()
            .iter()
            .filter(|event| matches!(event, GameEvent::CardPlayed { def_id, .. } if def_id == SUPER_VIRUS))
            .count();
        assert!(casts > 0);
        assert!(casts <= 55);
        assert!(!s.events().iter().any(|event| matches!(event, GameEvent::ShuffledIn { .. })));
        assert_eq!(
            s.state().result,
            Some(GameResult { winner: Winner::P2, reason: GameOverReason::HeroDeath })
        );
    }
}
