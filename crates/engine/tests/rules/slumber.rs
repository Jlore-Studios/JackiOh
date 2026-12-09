// R1839000–R1839003 (#1839): Dormant (SPEC §6.1), its §6.2 trigger "When this awakens" and §6.3 verb
// Awaken. A Dormant card fills its zone, but nothing reaches it (`zones::active_units_of`,
// `zones::acts_on_field`, `restrictions::unaffected_by`) and its lasting text is off
// (`preview::lasting_text_off`) until it wakes: at its countdown's end, after the Brittle tick at its
// controller's turn start (`slumber::awaken_at_turn_start`), or by its Activate
// (`StaticFlags.slumber.wakesBy`).
// It never sleeps again (R3039000). Proved on `fixtures/slumber.rs`.

use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::combat::{plain, stacker};
use crate::rules::fixtures::slumber::*;

/// p1's or p2's turn 9, main phase; both libraries hold cards, so no turn ends by itself (§2.5).
fn board(active: &str, p1_hand: Value, p1_field: Value, p2_hand: Value, p2_field: Value) -> Scenario {
    register_slumber_fixtures();
    let library = json!([plain.id, plain.id, plain.id, plain.id, plain.id, plain.id]);
    scenario(json!({
        "seed": "r1839000",
        "active": active,
        "p1": { "hand": p1_hand, "field": p1_field, "library": library },
        "p2": { "hand": p2_hand, "field": p2_field, "library": library },
    }))
}

fn id_at(s: &Scenario, player: PlayerId, lane: i32) -> String {
    s.unit(player, lane)
        .unwrap_or_else(|| panic!("no unit at {player:?}'s lane {lane}"))
        .id
}

fn slumber_of(s: &Scenario, id: &str) -> Option<Slumber> {
    s.card(id).slumber
}

fn dormant_for(turns: i32) -> Option<Slumber> {
    Some(Slumber { turns: Some(turns) })
}

fn awakened_ids(events: &[GameEvent]) -> Vec<String> {
    collect_events!(events, GameEvent::Awakened { instance_id, .. } => instance_id.clone())
}

fn health_of(s: &Scenario, player: PlayerId) -> i32 {
    s.state().players[player].hero.health
}

/// The reducer refuses `body` with the Dormant reason, the state unchanged.
fn refused_dormant(s: &Scenario, body: ActionBody, player: PlayerId, nonce: &str) {
    let before = hash_state(s.state());
    let result = reduce(
        s.state(),
        &ActionInput {
            body,
            player_id: player,
        }
        .with_nonce(nonce),
    );
    assert_eq!(result.error.as_deref(), Some(SLUMBER_REFUSAL), "{nonce}");
    assert!(result.events.is_empty(), "{nonce}: a refusal emits nothing");
    assert_eq!(
        hash_state(&result.state),
        before,
        "{nonce}: a refusal changes nothing"
    );
}

/// Whether a legal action of `player` names `id` in any role.
fn acts_through(s: &Scenario, player: PlayerId, id: &str) -> bool {
    legal_actions(s.state(), player).iter().any(|action| {
        let json = serde_json::to_string(action).expect("serializes");
        json.contains(&format!("\"{id}\""))
    })
}

mod r1839000_a_dormant_card_fills_its_zone_and_nothing_reaches_it {
    use super::*;

    #[test]
    fn r1839000_it_enters_the_field_dormant_played_or_summoned_and_the_view_shows_it_on_both_seats() {
        let mut s = board(
            "p1",
            json!([imprisoned.id, call.id, plain.id]),
            json!([{ "def": imprisoned.id, "lane": 1, "slumber": { "turns": 2 } }]),
            json!([plain.id]),
            json!([]),
        );
        // Laid down Dormant by the setup.
        let placed = id_at(&s, P1, 1);
        assert_eq!(slumber_of(&s, &placed), dormant_for(2));
        // Played from hand, it enters Dormant by its text.
        s.play(imprisoned.id.as_str(), json!({ "zone": 2 }));
        let played = id_at(&s, P1, 2);
        assert_eq!(slumber_of(&s, &played), dormant_for(2));
        // Summoned, the same.
        s.play(call.id.as_str(), json!({}));
        assert_eq!(slumber_of(&s, &id_at(&s, P1, 3)), dormant_for(2));
        // A card without it enters awake.
        s.play(plain.id.as_str(), json!({ "zone": 4 }));
        assert_eq!(slumber_of(&s, &id_at(&s, P1, 4)), None);
        // Public on both seats with its countdown; it can never act.
        for viewer in [P1, P2] {
            let view = s.view(viewer);
            let side = if viewer == P1 { &view.you } else { &view.opponent };
            let unit = side.units[0].as_ref().expect("lane 1 shows the Dormant card");
            assert_eq!(unit.slumber, dormant_for(2), "{viewer:?}");
            assert!(!unit.can_act, "{viewer:?}");
            assert_eq!(side.units[3].as_ref().and_then(|unit| unit.slumber), None);
        }
    }

    #[test]
    fn r1839000_it_neither_attacks_nor_switches_and_legal_actions_the_reducer_and_the_view_agree() {
        let s = board(
            "p1",
            json!([plain.id]),
            json!([{ "def": imprisoned.id, "lane": 1, "slumber": { "turns": 2 } }, { "def": plain.id, "lane": 2 }]),
            json!([plain.id]),
            json!([{ "def": plain.id, "lane": 1 }]),
        );
        let dormant = id_at(&s, P1, 1);
        let enemy = id_at(&s, P2, 1);
        assert!(
            !acts_through(&s, P1, &dormant),
            "no action of its controller's names it"
        );
        refused_dormant(
            &s,
            ActionBody::Attack {
                attacker_id: dormant.clone(),
                target_id: "hero-p2".into(),
            },
            P1,
            "attack the hero",
        );
        refused_dormant(
            &s,
            ActionBody::Attack {
                attacker_id: dormant.clone(),
                target_id: enemy,
            },
            P1,
            "attack a unit",
        );
        refused_dormant(
            &s,
            ActionBody::SwitchPosition {
                instance_id: dormant.clone(),
            },
            P1,
            "switch",
        );
        assert_eq!(
            why_cannot_declare(s.state(), s.card(&dormant))
                .err()
                .map(|e| e.message)
                .as_deref(),
            Some(SLUMBER_REFUSAL)
        );
    }

    #[test]
    fn r1839000_it_is_never_attacked_and_its_taunt_binds_nobody() {
        let s = board(
            "p2",
            json!([plain.id]),
            json!([{ "def": imprisoned.id, "lane": 1, "slumber": { "turns": 2 } }]),
            json!([plain.id]),
            json!([{ "def": plain.id, "lane": 1 }]),
        );
        let dormant = id_at(&s, P1, 1);
        let attacker = id_at(&s, P2, 1);
        assert!(!acts_through(&s, P2, &dormant), "no attack on it is offered");
        // Its Taunt binds nobody while it sleeps.
        assert!(legal_actions(s.state(), P2).iter().any(|action| matches!(
            action,
            ActionBody::Attack { attacker_id, target_id } if *attacker_id == attacker && target_id == "hero-p1"
        )));
        refused_dormant(
            &s,
            ActionBody::Attack {
                attacker_id: attacker,
                target_id: dormant,
            },
            P2,
            "attack it",
        );
    }

    #[test]
    fn r1839000_no_declared_target_offers_it_and_a_play_naming_it_is_refused() {
        let mut s = board(
            "p2",
            json!([plain.id]),
            json!([{ "def": imprisoned.id, "lane": 1, "slumber": { "turns": 2 } }, { "def": plain.id, "lane": 2 }]),
            json!([snipe.id, plain.id]),
            json!([]),
        );
        let dormant = id_at(&s, P1, 1);
        let awake = id_at(&s, P1, 2);
        assert!(
            !acts_through(&s, P2, &dormant),
            "the Spell's pick never offers it"
        );
        assert!(
            acts_through(&s, P2, &awake),
            "the awake Unit beside it is offered"
        );
        s.expect_refused(|s| s.play(snipe.id.as_str(), pick::targets(pick::id(&dormant))));
        assert_eq!(s.card(&dormant).damage, 0);
    }

    /// Every board-wide verb p2 casts reaches p1's awake plain in lane 2 and leaves the Dormant card in
    /// lane 1 as it was.
    #[test]
    fn r1839000_every_verb_passes_it_by_damage_destroy_exile_bounce_freeze_buff_steal_transform_allure() {
        for verb in [
            quake.id.as_str(),
            wipe.id.as_str(),
            void.id.as_str(),
            flood.id.as_str(),
            frost.id.as_str(),
            cheer.id.as_str(),
            heist.id.as_str(),
            morph.id.as_str(),
            lure.id.as_str(),
        ] {
            let mut s = board(
                "p2",
                json!([plain.id]),
                json!([{ "def": imprisoned.id, "lane": 1, "slumber": { "turns": 2 } }, { "def": plain.id, "lane": 2 }]),
                json!([verb, plain.id]),
                json!([]),
            );
            let dormant = s.card(id_at(&s, P1, 1).as_str()).clone();
            let awake = s.card(id_at(&s, P1, 2).as_str()).clone();
            s.play(verb, json!({}));
            assert_eq!(
                s.card(&dormant.id),
                &dormant,
                "{verb}: the Dormant card is untouched"
            );
            assert!(
                s.state()
                    .delayed
                    .iter()
                    .all(|effect| effect.watch.as_deref() != Some(dormant.id.as_str())),
                "{verb}: nothing waits on it"
            );
            let reached = match find_instance(s.state(), &awake.id) {
                Some(now) => {
                    now != &awake
                        || s.state()
                            .delayed
                            .iter()
                            .any(|e| e.watch.as_deref() == Some(awake.id.as_str()))
                }
                None => true,
            };
            assert!(reached, "{verb}: the awake plain beside it was reached");
        }
    }

    #[test]
    fn r1839000_its_aura_and_its_triggers_are_off_and_no_aura_reaches_it() {
        let mut s = board(
            "p1",
            json!([plain.id]),
            json!([{ "def": imprisoned.id, "lane": 1, "slumber": { "turns": 2 } }, { "def": plain.id, "lane": 2 }, { "def": banner.id, "lane": 3 }]),
            json!([plain.id]),
            json!([]),
        );
        let dormant = id_at(&s, P1, 1);
        let awake = id_at(&s, P1, 2);
        // The banner's +1/+1 reaches the plain only; the Dormant card's +1 Attack reaches nobody.
        s.expect_stats(&dormant, json!({ "attack": 3, "health": 3 }));
        s.expect_stats(&awake, json!({ "attack": 4, "health": 4 }));
        // Its start-of-turn hook sleeps too.
        s.end_turn();
        s.end_turn();
        assert_eq!(s.state().active, P1);
        assert_eq!(slumber_of(&s, &dormant), dormant_for(1));
        assert_eq!(
            health_of(&s, P2),
            HERO_HEALTH,
            "no start-of-turn damage from a Dormant card"
        );
    }

    #[test]
    fn r1839000_it_fills_its_zone_for_board_space_but_is_no_unit_to_count_or_tribute() {
        let mut s = board(
            "p1",
            json!([swarm.id, census.id, plain.id]),
            json!([{ "def": imprisoned.id, "lane": 1, "slumber": { "turns": 2 } }, { "def": plain.id, "lane": 2 }]),
            json!([plain.id]),
            json!([]),
        );
        let dormant = id_at(&s, P1, 1);
        // "Count your Units": the awake plain alone.
        s.play(census.id.as_str(), json!({}));
        assert_eq!(health_of(&s, P2), HERO_HEALTH - 1);
        // A play's zone choice never offers its zone…
        let plain_in_hand = s
            .hand(P1)
            .into_iter()
            .find(|card| card.def_id == plain.id)
            .expect("a plain in hand");
        let zones: Vec<i32> = s
            .plays_of(&plain_in_hand)
            .iter()
            .filter_map(|action| match action {
                ActionBody::Play { zone: Some(zone), .. } => Some(zone.lane),
                _ => None,
            })
            .collect();
        assert!(!zones.is_empty() && !zones.contains(&1), "{zones:?}");
        // …and "fill your board" fills every zone but its own.
        s.play(swarm.id.as_str(), json!({}));
        for lane in 3..=UNIT_ZONES {
            assert_eq!(
                s.unit(P1, lane).map(|unit| unit.def_id),
                Some(plain.id.clone()),
                "lane {lane}"
            );
        }
        assert_eq!(id_at(&s, P1, 1), dormant);
        assert_eq!(
            s.state().players.p1.units[0].as_ref().map(Vec::len),
            Some(1),
            "nothing stacked on it"
        );
        assert_eq!(slumber_of(&s, &dormant), dormant_for(2));
    }

    /// Hearthstone's Magtheridon: played Dormant, it runs its Cry.
    #[test]
    fn r1839000_its_cry_runs_as_it_is_played_and_passes_it_by() {
        let mut s = board(
            "p1",
            json!([napper.id, plain.id]),
            json!([]),
            json!([plain.id]),
            json!([]),
        );
        s.play(napper.id.as_str(), json!({ "zone": 1 }));
        let napper_id = id_at(&s, P1, 1);
        assert_eq!(slumber_of(&s, &napper_id), dormant_for(1));
        assert_eq!(health_of(&s, P2), HERO_HEALTH - CRY_DAMAGE);
        assert_eq!(s.card(&napper_id).buffs, AttackHealth { attack: 0, health: 0 });
    }

    /// R4816000: a Transform's new card (S+ #103 making S #19) starts the Dormant it prints and answers "When
    /// this awakens" at the countdown's end.
    #[test]
    fn r4816000_a_unit_a_transform_turns_into_one_that_prints_dormant_enters_dormant_and_awakens_on_its_countdown()
     {
        use crate::rules::fixtures::harness::apply_now;
        use jackioh_engine::effects;

        let mut s = board(
            "p1",
            json!([plain.id]),
            json!([{ "def": plain.id, "lane": 1 }]),
            json!([plain.id]),
            json!([]),
        );
        let old = id_at(&s, P1, 1);
        apply_now(
            s.state_mut(),
            effects::transform(json_as(json!({ "instanceId": old, "defId": imprisoned.id }))),
        );
        let id = id_at(&s, P1, 1);
        assert_ne!(id, old, "a new card stands in the lane");
        assert_eq!(s.card(&id).def_id, imprisoned.id);
        assert_eq!(slumber_of(&s, &id), dormant_for(2), "its printed Dormant starts");
        assert_eq!(
            s.card(&id).awakened,
            None,
            "a Transform is a new card without the mark"
        );
        assert!(
            !active_units_of(s.state(), P1).iter().any(|unit| unit.id == id),
            "Dormant, it is no Unit"
        );
        // Its controller's second turn: it awakens and answers.
        s.end_turn().end_turn().end_turn().end_turn();
        assert_eq!(s.state().active, P1);
        assert_eq!(slumber_of(&s, &id), None);
        assert_eq!(s.card(&id).awakened, Some(true));
        assert_eq!(
            health_of(&s, P2),
            HERO_HEALTH - AWAKENING_DAMAGE - START_OF_TURN_DAMAGE
        );
    }
}

mod r1839001_dormant_for_n_turns_counts_its_controllers_turns {
    use super::*;

    #[test]
    fn r1839001_r2259000_it_awakens_at_the_start_of_its_controllers_nth_turn_sick_its_trigger_first() {
        let mut s = board(
            "p1",
            json!([imprisoned.id, plain.id]),
            json!([]),
            json!([plain.id, plain.id]),
            json!([]),
        );
        s.play(imprisoned.id.as_str(), json!({ "zone": 1 }));
        let id = id_at(&s, P1, 1);
        assert_eq!(slumber_of(&s, &id), dormant_for(2));
        // The opponent's turn counts nothing.
        s.end_turn();
        assert_eq!(s.state().active, P2);
        assert_eq!(slumber_of(&s, &id), dormant_for(2));
        assert_eq!(
            s.view(P2).opponent.units[0]
                .as_ref()
                .and_then(|unit| unit.slumber),
            dormant_for(2)
        );
        // Its controller's first turn counts one down.
        s.end_turn();
        assert_eq!(s.state().active, P1);
        assert_eq!(slumber_of(&s, &id), dormant_for(1));
        assert!(awakened_ids(s.last_events()).is_empty());
        s.end_turn();
        assert_eq!(slumber_of(&s, &id), dormant_for(1));
        // Its controller's second turn: it awakens before the start-of-turn triggers, so "When this awakens"
        // answers first.
        s.end_turn();
        assert_eq!(s.state().active, P1);
        assert_eq!(slumber_of(&s, &id), None);
        assert_eq!(awakened_ids(s.last_events()), vec![id.clone()]);
        assert_eq!(
            health_of(&s, P2),
            HERO_HEALTH - AWAKENING_DAMAGE - START_OF_TURN_DAMAGE
        );
        let awakened = s
            .last_events()
            .iter()
            .position(|event| matches!(event, GameEvent::Awakened { .. }))
            .expect("awakened");
        let drawn = s
            .last_events()
            .iter()
            .position(|event| matches!(event, GameEvent::Drawn { .. }))
            .expect("the turn's draw");
        assert!(
            awakened < drawn,
            "it awakens at the start of the turn, before the draw"
        );
        // Awake, it is a Unit, summoning sick for the turn it awakened in (R2259000).
        let attacks_hero = |s: &Scenario| {
            legal_actions(s.state(), P1).iter().any(
                |action| matches!(action, ActionBody::Attack { attacker_id, target_id } if *attacker_id == id && target_id == "hero-p2"),
            )
        };
        assert_eq!(s.card(&id).summoned_turn, Some(s.state().turn));
        assert!(!attacks_hero(&s));
        assert_eq!(
            s.view(P2).opponent.units[0]
                .as_ref()
                .and_then(|unit| unit.slumber),
            None
        );
        // Its controller's next turn, it may attack.
        s.end_turn();
        s.end_turn();
        assert_eq!(s.state().active, P1);
        assert!(attacks_hero(&s));
    }

    #[test]
    fn r1839001_dormant_for_1_turn_wakes_at_its_controllers_next_turn_and_a_game_without_one_emits_nothing() {
        let mut s = board(
            "p1",
            json!([napper.id, plain.id]),
            json!([]),
            json!([plain.id, plain.id]),
            json!([]),
        );
        s.play(napper.id.as_str(), json!({ "zone": 1 }));
        let id = id_at(&s, P1, 1);
        s.end_turn();
        assert!(
            awakened_ids(s.last_events()).is_empty(),
            "the opponent's turn start wakes nothing"
        );
        s.end_turn();
        assert_eq!(awakened_ids(s.last_events()), vec![id.clone()]);
        assert_eq!(slumber_of(&s, &id), None);
        s.expect_stats(&id, json!({ "attack": 2, "health": 2 }));
    }
}

mod r1839002_awakening_by_its_own_activate_and_the_awaken_verb {
    use super::*;

    fn activation(id: &str, ability: &str) -> ActionBody {
        ActionBody::Activate {
            instance_id: id.to_string(),
            ability: Some(ability.to_string()),
            targets: None,
            modes: None,
            tributes: None,
        }
    }

    fn offers(s: &Scenario, id: &str, ability: &str) -> bool {
        legal_actions(s.state(), P1).iter().any(|action| {
            matches!(action, ActionBody::Activate { instance_id, ability: Some(named), .. }
                if instance_id == id && named == ability)
        })
    }

    #[test]
    fn r1839002_r2259000_a_dormant_card_keeps_only_its_wake_ability_which_awakens_it_sick_this_turn() {
        let mut s = board(
            "p1",
            json!([starship.id, plain.id]),
            json!([]),
            json!([plain.id]),
            json!([]),
        );
        s.play(starship.id.as_str(), json!({ "zone": 1 }));
        let id = id_at(&s, P1, 1);
        assert_eq!(slumber_of(&s, &id), Some(Slumber { turns: None }));
        assert!(
            offers(&s, &id, LAUNCH),
            "its wake ability is offered while it sleeps"
        );
        assert!(!offers(&s, &id, ZAP), "no other ability is");
        refused_any(&s, activation(&id, ZAP));
        let mana = s.state().players.p1.mana.current;
        s.activate(&id, json!({ "ability": LAUNCH }));
        assert_eq!(slumber_of(&s, &id), None);
        assert_eq!(awakened_ids(s.last_events()), vec![id.clone()]);
        assert_eq!(s.state().players.p1.mana.current, mana - LAUNCH_MANA);
        // Awake, it is sick this turn (R2259000); its other ability wakes too.
        let attacks = |s: &Scenario| {
            legal_actions(s.state(), P1)
                .iter()
                .any(|action| matches!(action, ActionBody::Attack { attacker_id, .. } if *attacker_id == id))
        };
        assert!(!attacks(&s));
        assert!(offers(&s, &id, ZAP));
        s.end_turn();
        s.end_turn();
        assert!(attacks(&s), "it attacks on its controller's next turn");
    }

    fn refused_any(s: &Scenario, body: ActionBody) {
        let result = reduce(
            s.state(),
            &ActionInput { body, player_id: P1 }.with_nonce("refused"),
        );
        assert!(result.error.is_some(), "refused");
    }

    #[test]
    fn r1839002_the_awaken_verb_names_a_dormant_card_by_id_and_does_nothing_to_an_awake_one() {
        let mut s = board(
            "p1",
            json!([rouse.id, plain.id]),
            json!([{ "def": imprisoned.id, "lane": 1, "slumber": { "turns": 2 } }, { "def": plain.id, "lane": 2 }]),
            json!([plain.id]),
            json!([]),
        );
        let dormant = id_at(&s, P1, 1);
        s.play(rouse.id.as_str(), json!({}));
        assert_eq!(slumber_of(&s, &dormant), None);
        assert_eq!(
            awakened_ids(s.last_events()),
            vec![dormant.clone()],
            "one awakening, the Dormant card's"
        );
        assert_eq!(
            health_of(&s, P2),
            HERO_HEALTH - AWAKENING_DAMAGE,
            "its \"When this awakens\" answered once"
        );
        s.expect_stats(id_at(&s, P1, 2).as_str(), json!({ "attack": 4, "health": 3 }));
    }
}

/// R5984000: an awakening card's exertion is fresh, as an entering card's is: whatever it spent before it
/// went Dormant does not carry over, whichever way it wakes.
mod r5984000_an_awakening_card_has_a_fresh_exertion {
    use super::*;
    use jackioh_engine::state::Exertion;

    const SPENT: Exertion = Exertion {
        attacked: true,
        switched: true,
        attacks: Some(1),
    };

    #[test]
    fn r5984000_the_awaken_verb_clears_a_spent_exertion() {
        let mut s = board(
            "p1",
            json!([rouse.id, plain.id]),
            json!([{ "def": imprisoned.id, "lane": 1, "slumber": { "turns": 2 } }, { "def": plain.id, "lane": 2 }]),
            json!([plain.id]),
            json!([]),
        );
        let dormant = id_at(&s, P1, 1);
        s.card_mut(dormant.as_str()).exertion = SPENT;
        s.play(rouse.id.as_str(), json!({}));
        assert_eq!(awakened_ids(s.last_events()), vec![dormant.clone()]);
        assert_eq!(
            s.card(dormant.as_str()).exertion,
            Exertion::default(),
            "nothing spent before it slept carries over"
        );
        assert_eq!(
            s.card(dormant.as_str()).summoned_turn,
            Some(s.state().turn),
            "and it entered this turn (R2259000)"
        );
    }

    #[test]
    fn r5984000_a_backrow_card_awakening_at_its_turn_start_has_a_fresh_exertion() {
        register_slumber_fixtures();
        let library = json!([plain.id, plain.id, plain.id, plain.id, plain.id, plain.id]);
        let mut s = scenario(json!({
            "seed": "r5984000",
            "active": "p2",
            "p1": {
                "backrow": [{ "def": lamp.id, "lane": 1, "slumber": { "turns": 1 } }],
                "library": library,
            },
            "p2": { "library": library },
        }));
        let sleeper = s
            .backrow(P1, 1)
            .unwrap_or_else(|| panic!("p1's lamp in backrow lane 1"))
            .id;
        assert_eq!(slumber_of(&s, &sleeper), dormant_for(1));
        // The turn-start reset passes a backrow card that is no standing Unit (§4.1, R1081000), so only its
        // awakening can clear what it spent.
        s.card_mut(sleeper.as_str()).exertion = SPENT;
        s.end_turn();
        assert_eq!(s.state().active, P1);
        assert_eq!(awakened_ids(s.last_events()), vec![sleeper.clone()]);
        assert_eq!(slumber_of(&s, &sleeper), None);
        assert_eq!(s.card(sleeper.as_str()).exertion, Exertion::default());
    }
}

mod r1839003_a_stack_card_onto_a_dormant_one {
    use super::*;

    #[test]
    fn r1839003_the_stack_card_tops_the_pile_the_dormant_card_beneath_keeps_its_status_and_count_and_resumes_dormant()
     {
        let mut s = board(
            "p1",
            json!([stacker.id, plain.id]),
            json!([{ "def": imprisoned.id, "lane": 1, "slumber": { "turns": 2 } }]),
            json!([wipe.id, plain.id]),
            json!([]),
        );
        let dormant = id_at(&s, P1, 1);
        s.play(stacker.id.as_str(), json!({ "zone": 1 }));
        let top = id_at(&s, P1, 1);
        assert_eq!(s.card(&top).def_id, stacker.id);
        assert_eq!(
            slumber_of(&s, &dormant),
            dormant_for(2),
            "beneath, it is still Dormant"
        );
        // Beneath a Stack pile its countdown waits.
        s.end_turn();
        s.end_turn();
        assert_eq!(s.state().active, P1);
        assert_eq!(slumber_of(&s, &dormant), dormant_for(2));
        // When the top leaves it resumes on top, still Dormant and not destroyed.
        s.end_turn();
        s.play(wipe.id.as_str(), json!({}));
        assert_eq!(id_at(&s, P1, 1), dormant);
        assert_eq!(slumber_of(&s, &dormant), dormant_for(2));
        s.end_turn();
        assert_eq!(
            slumber_of(&s, &dormant),
            dormant_for(1),
            "on top again, it counts again"
        );
    }

    #[test]
    fn r1839003_a_stack_cards_transform_of_the_cards_beneath_passes_a_dormant_one_by() {
        let mut s = board(
            "p1",
            json!([copycat.id, plain.id]),
            json!([{ "def": imprisoned.id, "lane": 1, "slumber": { "turns": 2 } }]),
            json!([plain.id]),
            json!([]),
        );
        let dormant = s.card(id_at(&s, P1, 1).as_str()).clone();
        s.play(copycat.id.as_str(), json!({ "zone": 1 }));
        assert_eq!(s.card(&dormant.id).def_id, imprisoned.id, "not made a copy");
        assert_eq!(slumber_of(&s, &dormant.id), dormant_for(2));
    }
}

mod r3039000_an_awakened_card_is_never_dormant_again {
    use super::*;
    use crate::rules::fixtures::harness::apply_now;
    use jackioh_engine::effects;

    /// p1's turn, an Imprisoned Dormant in lane 1 a Rouse awakens at once, `hand` held: returns its id.
    fn awakened_imprisoned(hand: Value) -> (Scenario, String) {
        let mut cards = vec![json!(rouse.id)];
        cards.extend(hand.as_array().cloned().unwrap_or_default());
        cards.push(json!(plain.id));
        let mut s = board(
            "p1",
            json!(cards),
            json!([{ "def": imprisoned.id, "lane": 1, "slumber": { "turns": 2 } }]),
            json!([plain.id]),
            json!([]),
        );
        let id = id_at(&s, P1, 1);
        assert_eq!(s.card(&id).awakened, None, "a Dormant card is not marked");
        s.play(rouse.id.as_str(), json!({}));
        assert_eq!(slumber_of(&s, &id), None);
        assert_eq!(s.card(&id).awakened, Some(true), "its awakening marks it");
        (s, id)
    }

    fn destroy(s: &mut Scenario, id: &str) {
        apply_now(
            s.state_mut(),
            effects::destroy(json_as(
                json!({ "target": { "of": "instance", "instanceId": id } }),
            )),
        );
    }

    fn play_into(id: &str, lane: i32) -> ActionBody {
        ActionBody::Play {
            instance_id: id.to_string(),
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

    /// Awake on the field, a Unit on both seats.
    fn awake_on_field(s: &Scenario, id: &str, lane: i32) {
        assert_eq!(id_at(s, P1, lane), id);
        assert_eq!(slumber_of(s, id), None, "not Dormant");
        for viewer in [P1, P2] {
            let view = s.view(viewer);
            let side = if viewer == P1 { &view.you } else { &view.opponent };
            let unit = side.units[lane as usize - 1].as_ref().expect("the lane shows it");
            assert_eq!(unit.slumber, None, "{viewer:?}");
        }
        assert!(
            active_units_of(s.state(), P1).iter().any(|unit| unit.id == id),
            "a Unit again"
        );
    }

    #[test]
    fn r3039000_every_awakening_marks_it_its_countdown_its_activate_and_the_awaken_verb() {
        // Its countdown's end.
        let mut s = board(
            "p1",
            json!([napper.id, plain.id]),
            json!([]),
            json!([plain.id]),
            json!([]),
        );
        s.play(napper.id.as_str(), json!({ "zone": 1 }));
        let napped = id_at(&s, P1, 1);
        s.end_turn().end_turn();
        assert_eq!(slumber_of(&s, &napped), None);
        assert_eq!(s.card(&napped).awakened, Some(true), "its countdown's end");
        // Its own Activate.
        let mut s = board(
            "p1",
            json!([starship.id, plain.id]),
            json!([]),
            json!([plain.id]),
            json!([]),
        );
        s.play(starship.id.as_str(), json!({ "zone": 1 }));
        let ship = id_at(&s, P1, 1);
        s.activate(&ship, json!({ "ability": LAUNCH }));
        assert_eq!(s.card(&ship).awakened, Some(true), "its Activate");
        // The Awaken verb, by another card; an awake card is not marked.
        let mut s = board(
            "p1",
            json!([rouse.id, plain.id]),
            json!([{ "def": imprisoned.id, "lane": 1, "slumber": { "turns": 2 } }, { "def": plain.id, "lane": 2 }]),
            json!([plain.id]),
            json!([]),
        );
        let (dormant, awake) = (id_at(&s, P1, 1), id_at(&s, P1, 2));
        s.play(rouse.id.as_str(), json!({}));
        assert_eq!(s.card(&dormant).awakened, Some(true), "the Awaken verb");
        assert_eq!(s.card(&awake).awakened, None, "a card that never slept");
    }

    #[test]
    fn r3039000_played_again_from_its_graveyard_it_enters_awake() {
        let (mut s, id) = awakened_imprisoned(json!([]));
        destroy(&mut s, &id);
        s.expect_in_zone(id.as_str(), "graveyard");
        assert_eq!(
            s.card(&id).awakened,
            Some(true),
            "kept through R78's and R766's resets"
        );
        // A granted Flashback plays it from there (R783012).
        s.card_mut(id.as_str()).granted_keywords.push(Keyword::Flashback);
        s.act(play_into(&id, 2), P1, "play the Imprisoned from the graveyard");
        awake_on_field(&s, &id, 2);
    }

    #[test]
    fn r3039000_reborn_it_returns_awake() {
        let (mut s, id) = awakened_imprisoned(json!([]));
        s.card_mut(id.as_str()).granted_keywords.push(Keyword::Reborn);
        destroy(&mut s, &id);
        assert_eq!(s.card(&id).reborn_spent, Some(true), "back by its Reborn");
        awake_on_field(&s, &id, 1);
    }

    #[test]
    fn r3039000_returned_to_its_hand_and_played_again_it_enters_awake() {
        let (mut s, id) = awakened_imprisoned(json!([flood.id]));
        s.play(flood.id.as_str(), json!({}));
        s.expect_in_zone(id.as_str(), "hand");
        assert_eq!(s.card(&id).awakened, Some(true), "kept in the hand");
        s.play(id.as_str(), json!({ "zone": 3 }));
        awake_on_field(&s, &id, 3);
    }

    #[test]
    fn r3039000_summoned_again_from_its_graveyard_it_enters_awake_and_a_new_one_is_dormant() {
        let (mut s, id) = awakened_imprisoned(json!([call.id]));
        destroy(&mut s, &id);
        apply_now(
            s.state_mut(),
            effects::summon(json_as(
                json!({ "instance": { "of": "instance", "instanceId": id } }),
            )),
        );
        awake_on_field(&s, &id, 1);
        // A summon by its definition makes a new, Dormant card.
        s.play(call.id.as_str(), json!({}));
        let fresh = id_at(&s, P1, 2);
        assert_ne!(fresh, id);
        assert_eq!(slumber_of(&s, &fresh), dormant_for(2));
        assert_eq!(s.card(&fresh).awakened, None);
    }

    #[test]
    fn r3039000_a_card_that_left_the_field_before_it_awakened_is_dormant_again() {
        let mut s = board(
            "p1",
            json!([plain.id]),
            json!([{ "def": imprisoned.id, "lane": 1, "slumber": { "turns": 1 } }]),
            json!([plain.id]),
            json!([]),
        );
        let id = id_at(&s, P1, 1);
        // No effect reaches a Dormant card (R1839000), so it moves to hand as a rule would.
        let mut card = s.card(&id).clone();
        move_to_zone(
            s.state_mut(),
            &mut card,
            OffFieldZone::Hand,
            MoveToZoneOptions::default(),
        );
        s.expect_in_zone(id.as_str(), "hand");
        assert_eq!(s.card(&id).slumber, None, "R78's reset took the status off");
        assert_eq!(s.card(&id).awakened, None, "it never awakened");
        s.play(id.as_str(), json!({ "zone": 1 }));
        assert_eq!(
            slumber_of(&s, &id),
            dormant_for(2),
            "Dormant again, its printed countdown afresh"
        );
    }
}

mod r3556000_a_dormant_field_spell {
    use super::*;

    /// p1's dozer in hand, a plain body on each side for the aura.
    fn dozer_board() -> Scenario {
        board(
            "p1",
            json!([dozer.id]),
            json!([{ "def": plain.id, "lane": 1 }]),
            json!([plain.id]),
            json!([{ "def": plain.id, "lane": 1 }]),
        )
    }

    fn attack_of(s: &Scenario, player: PlayerId, lane: i32) -> i32 {
        let id = id_at(s, player, lane);
        jackioh_engine::layers::unit_view(s.state(), s.card(&id)).attack
    }

    fn backrow_slumber(s: &Scenario, viewer: PlayerId) -> Option<Slumber> {
        let view = s.view(viewer);
        let side = if viewer == P1 { &view.you } else { &view.opponent };
        match side.backrow.first() {
            Some(Some(BackrowView::Public(public))) => public.slumber,
            other => panic!("lane 1 shows the Dormant dozer, got {other:?}"),
        }
    }

    #[test]
    fn r3556000_a_field_spell_printing_dormant_is_dormant_played_from_hand_and_both_views_show_it() {
        let mut s = dozer_board();
        s.play(dozer.id.as_str(), json!({ "zone": 1 }));
        let id = s.card(dozer.id.as_str()).id.clone();
        assert_eq!(slumber_of(&s, &id), dormant_for(2));
        // Public on both seats, with its countdown.
        for viewer in [P1, P2] {
            assert_eq!(backrow_slumber(&s, viewer), dormant_for(2), "{viewer:?}");
        }
    }

    #[test]
    fn r3556000_its_trigger_and_aura_are_off_until_it_awakens_on_its_controllers_second_turn() {
        let mut s = dozer_board();
        s.play(dozer.id.as_str(), json!({ "zone": 1 }));
        let id = s.card(dozer.id.as_str()).id.clone();
        // Its controller's end of turn: trigger and aura off.
        s.end_turn();
        assert_eq!(health_of(&s, P2), HERO_HEALTH);
        assert_eq!(attack_of(&s, P1, 1), 3);
        assert_eq!(attack_of(&s, P2, 1), 3);
        // Its controller's next turn: counted down, still off.
        s.end_turn();
        assert_eq!(s.state().active, P1);
        assert_eq!(slumber_of(&s, &id), dormant_for(1));
        assert_eq!(health_of(&s, P2), HERO_HEALTH);
        assert_eq!(attack_of(&s, P1, 1), 3);
        // Its controller's second turn: it awakens, then its trigger fires and aura applies.
        s.end_turn();
        s.end_turn();
        assert_eq!(s.state().active, P1);
        assert_eq!(slumber_of(&s, &id), None);
        assert_eq!(health_of(&s, P2), HERO_HEALTH - START_OF_TURN_DAMAGE);
        assert_eq!(attack_of(&s, P1, 1), 4);
        assert_eq!(attack_of(&s, P2, 1), 4);
    }

    /// R4816000: a face-up Field Spell a Transform turns Dormant (S+ #103 making S+ #62) arrives Dormant, its
    /// aura off until it wakes.
    #[test]
    fn r4816000_a_field_spell_a_transform_turns_into_one_that_prints_dormant_enters_dormant_with_its_aura_off()
     {
        use crate::rules::fixtures::harness::apply_now;
        use jackioh_engine::effects;

        let mut s = board(
            "p1",
            json!([lamp.id, plain.id]),
            json!([{ "def": plain.id, "lane": 1 }]),
            json!([plain.id]),
            json!([{ "def": plain.id, "lane": 1 }]),
        );
        s.play(lamp.id.as_str(), json!({ "zone": 1 }));
        let old = s.card(lamp.id.as_str()).id.clone();
        apply_now(
            s.state_mut(),
            effects::transform(json_as(json!({ "instanceId": old, "defId": dozer.id }))),
        );
        let id = s.card(dozer.id.as_str()).id.clone();
        assert_ne!(id, old, "a new card lies in the zone");
        assert_eq!(slumber_of(&s, &id), dormant_for(2), "its printed Dormant starts");
        for viewer in [P1, P2] {
            assert_eq!(backrow_slumber(&s, viewer), dormant_for(2), "{viewer:?}");
        }
        assert_eq!(attack_of(&s, P1, 1), 3, "its aura is off");
        assert_eq!(attack_of(&s, P2, 1), 3, "its aura is off");
    }
}

mod r6202000_a_dormant_cards_freeze_waits_for_it_to_wake {
    use super::*;

    fn thaws_of(s: &Scenario, id: &str) -> usize {
        s.events()
            .iter()
            .filter(|event| {
                matches!(event, GameEvent::Marked { instance_id, mark, added: false, .. }
                    if instance_id == id && mark == FROZEN_MARK.mark)
            })
            .count()
    }

    /// Handicapped seed 2701 (#6202): a Unit frozen before it fell Dormant, buried under a Stack pile.
    #[test]
    fn r6202000_no_cleanup_thaws_a_dormant_card_beneath_a_stack_pile_or_on_top() {
        let mut s = board(
            "p1",
            json!([stacker.id, plain.id]),
            json!([
                { "def": imprisoned.id, "lane": 1, "slumber": { "turns": 2 } },
                { "def": imprisoned.id, "lane": 2, "slumber": { "turns": 2 } },
            ]),
            json!([plain.id]),
            json!([]),
        );
        let buried = id_at(&s, P1, 1);
        let top = id_at(&s, P1, 2);
        let due = s.state().turn;
        s.card_mut(buried.as_str()).frozen = Some(due);
        s.card_mut(top.as_str()).frozen = Some(due);
        s.play(stacker.id.as_str(), json!({ "zone": 1 }));
        assert_eq!(s.card(&id_at(&s, P1, 1)).def_id, stacker.id);
        s.end_turn();
        for id in [&buried, &top] {
            assert_eq!(slumber_of(&s, id), dormant_for(2), "{id} sleeps on");
            assert_eq!(s.card(id.as_str()).frozen, Some(due), "{id}: its freeze waits");
            assert_eq!(thaws_of(&s, id), 0, "{id}: no thaw names it");
        }
    }
}
