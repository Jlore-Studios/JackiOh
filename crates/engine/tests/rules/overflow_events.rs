//! The three overflows of SPEC §2.4 as the event stream reports them, and what each seat reads of
//! them (§10.3, §10.8): a draw from an empty library (`fatigue`, R315), a card a full library turns
//! away (`libraryOverflow`, R316), and a card a full hand burns (`burned`, R317). The client animates
//! each one on both seats (R318), so the proofs here are about the stream: the event exists, it
//! comes in the order the board plays it, and `viewFor` gives each seat exactly what R97 allows.

use jackioh_engine::testkit::*;

use crate::rules::fixtures::harness::{
    Bench, hand_ids, in_hand, new_game, next_nonce, put, set_library, slot,
};
use crate::rules::fixtures::scripts::{infinite_reserves, super_virus};

const TOKEN: &str = "fx-token-rush";

/// One action (`body` carries its `playerId`), refused loudly.
fn step(state: &GameState, body: Value) -> (GameState, Vec<GameEvent>) {
    let mut body = body;
    let kind = body["type"].clone();
    body["nonce"] = json!(next_nonce());
    let result = reduce(state, &json_as::<Action>(body));
    if let Some(error) = &result.error {
        panic!("{kind} refused: {error}");
    }
    (result.state, result.events)
}

/// Both mulligans kept whole: turn 1, p1's main phase.
fn started(seed: &str) -> GameState {
    let mut state = begin_game(&new_game(seed, None)).state;
    let keep = hand_ids(&state, PlayerId::P1);
    state = step(
        &state,
        json!({ "type": "mulligan", "keep": keep, "playerId": "p1" }),
    )
    .0;
    let keep = hand_ids(&state, PlayerId::P2);
    state = step(
        &state,
        json!({ "type": "mulligan", "keep": keep, "playerId": "p2" }),
    )
    .0;
    state
}

/// Events as JSON, so literals compare key for key.
fn values(events: &[GameEvent]) -> Vec<Value> {
    events
        .iter()
        .map(|event| serde_json::to_value(event).expect("an event serializes"))
        .collect()
}

/// The events of one type, as JSON.
fn of_type(events: &[Value], kind: &str) -> Vec<Value> {
    events
        .iter()
        .filter(|event| event["type"] == kind)
        .cloned()
        .collect()
}

/// The first `kind` event's `field`: `Null` when there is no such event.
fn first_field(events: &[Value], kind: &str, field: &str) -> Value {
    of_type(events, kind)
        .first()
        .map(|event| event[field].clone())
        .unwrap_or(Value::Null)
}

/// The events both seats' views carry, with the view's window holding exactly `events`.
fn seen(state: &mut GameState, events: &[GameEvent]) -> PerPlayer<Vec<Value>> {
    state.applied = vec![AppliedAction {
        nonce: "overflow".to_string(),
        events: events.to_vec(),
    }];
    PerPlayer {
        p1: values(&view_for(state, PlayerId::P1).events),
        p2: values(&view_for(state, PlayerId::P2).events),
    }
}

fn lib(def_ids: &[&str]) -> Vec<String> {
    def_ids.iter().map(|id| id.to_string()).collect()
}

mod r315_fatigue {
    use super::*;

    #[test]
    fn r315_reports_a_fatigue_draw_as_fatigue_with_its_owner_its_count_and_its_hit_just_before_the_hit_to_both_seats()
     {
        let mut state = started("r315");
        state.players.p2.library.clear();
        let (after, events) = step(&state, json!({ "type": "endTurn", "playerId": "p1" }));
        state = after;
        let events = values(&events);

        let at = events
            .iter()
            .position(|event| event["type"] == "fatigue")
            .expect("p2's turn-start draw from an empty library reports fatigue");
        assert_eq!(
            events[at],
            json!({ "type": "fatigue", "player": "p2", "count": 1, "amount": FATIGUE_DAMAGE(1) })
        );
        // The hit follows at once, so the board shows the empty library and then the hero taking it.
        assert_eq!(
            events[at + 1],
            json!({ "type": "damage", "sourceId": null, "targetId": "hero-p2", "amount": 1, "combat": false })
        );
        // No card was drawn, so there is no `drawn` for it (R3).
        let p2_drawn: Vec<Value> = of_type(&events, "drawn")
            .into_iter()
            .filter(|event| event["player"] == "p2")
            .collect();
        assert_eq!(p2_drawn, Vec::<Value>::new());

        // Public on both seats: it names a player and two numbers, and the fatigue count is in the view.
        for viewer in PLAYER_IDS {
            let view = view_for(&state, viewer);
            assert_eq!(
                of_type(&values(&view.events), "fatigue"),
                vec![json!({ "type": "fatigue", "player": "p2", "count": 1, "amount": 1 })]
            );
        }
    }

    #[test]
    fn r315_counts_each_fatigue_draw_of_a_draw_n_on_1_2_3() {
        let mut state = new_game("r315-count", None);
        set_library(&mut state, PlayerId::P1, &[] as &[&str]);
        let mut sink = Bench::new(&state);
        let _ = sink.run(&mut state, |s| draw::draw(s, PlayerId::P1, 3));
        let events = values(&sink.events);
        let pairs: Vec<Value> = of_type(&events, "fatigue")
            .iter()
            .map(|event| json!([event["count"], event["amount"]]))
            .collect();
        assert_eq!(
            Value::Array(pairs),
            json!([
                [1, FATIGUE_DAMAGE(1)],
                [2, FATIGUE_DAMAGE(2)],
                [3, FATIGUE_DAMAGE(3)]
            ])
        );
        // Each report is followed by its own hit.
        let order: Vec<Value> = events
            .iter()
            .filter(|event| event["type"] == "fatigue" || event["type"] == "damage")
            .map(|event| event["type"].clone())
            .collect();
        assert_eq!(
            Value::Array(order),
            json!(["fatigue", "damage", "fatigue", "damage", "fatigue", "damage"])
        );
    }

    /// R240's report is the pipeline's `damageAbsorbed` (R1362).
    #[test]
    fn r315_r240_r1362_still_reports_a_fatigue_draw_whose_whole_hit_armor_absorbs_ahead_of_the_report() {
        let mut state = new_game("r315-armor", None);
        set_library(&mut state, PlayerId::P1, &[] as &[&str]);
        state.players.p1.hero.armor = 3;
        let mut sink = Bench::new(&state);
        let outcome = sink.run(&mut state, |s| draw::draw_one(s, PlayerId::P1, None));
        assert!(matches!(outcome, DrawOutcome::Fatigue));
        assert_eq!(
            Value::Array(values(&sink.events)),
            json!([
                { "type": "fatigue", "player": "p1", "count": 1, "amount": 1 },
                { "type": "damageAbsorbed", "sourceId": null, "targetId": "hero-p1", "absorbed": 1, "combat": false },
                // R5183000: then the wear of the Armor that took it.
                { "type": "armorWorn", "player": "p1", "armor": 2 },
            ])
        );
    }

    /// "R315 reports no fatigue for a draw #75 Infinite Reserves replaces with a Rush Token card"
    #[test]
    fn r315_reports_no_fatigue_for_a_draw_c75_infinite_reserves_replaces_with_a_rush_token_card() {
        let mut state = new_game("r315-reserves", None);
        set_library(&mut state, PlayerId::P1, &[] as &[&str]);
        put(
            &mut state,
            &infinite_reserves().id,
            slot(PlayerId::P1, Row::Backrow, 1),
            json!({}),
        );
        let mut sink = Bench::new(&state);
        let outcome = sink.run(&mut state, |s| draw::draw_one(s, PlayerId::P1, None));
        assert!(matches!(outcome, DrawOutcome::Token));
        let events = values(&sink.events);
        assert_eq!(of_type(&events, "fatigue"), Vec::<Value>::new());
        let drawn: Vec<Value> = of_type(&events, "drawn")
            .iter()
            .map(|event| event["defId"].clone())
            .collect();
        assert_eq!(drawn, vec![json!(TOKEN)]);
        assert_eq!(state.players.p1.fatigue_count, 0);
    }

    /// R4353020 (S+ #79's "You are immune to fatigue damage"): a fatigue-immune player's draws from an
    /// empty library are counted and announced as any are, each `fatigue` naming its nominal hit, and deal
    /// their hero nothing: no `damage`, no `damageAbsorbed`. The other player's fatigue still hits.
    #[test]
    fn r4353020_a_fatigue_immune_players_fatigue_draws_are_counted_and_announced_and_deal_no_damage() {
        let mut state = new_game("r4353020", None);
        set_library(&mut state, PlayerId::P1, &[] as &[&str]);
        set_library(&mut state, PlayerId::P2, &[] as &[&str]);
        state.players.p1.mods.push(PlayerModifier {
            id: "fatigue-immune".to_string(),
            expiry: ModifierExpiry::Never,
            kind: ModifierKind::FatigueImmune,
        });
        let health = state.players.p1.hero.health;
        let mut sink = Bench::new(&state);
        let _ = sink.run(&mut state, |s| draw::draw(s, PlayerId::P1, 2));
        let events = values(&sink.events);
        let pairs: Vec<Value> = of_type(&events, "fatigue")
            .iter()
            .map(|event| json!([event["player"], event["count"], event["amount"]]))
            .collect();
        assert_eq!(
            Value::Array(pairs),
            json!([["p1", 1, FATIGUE_DAMAGE(1)], ["p1", 2, FATIGUE_DAMAGE(2)]])
        );
        assert_eq!(of_type(&events, "damage"), Vec::<Value>::new());
        assert_eq!(of_type(&events, "damageAbsorbed"), Vec::<Value>::new());
        assert_eq!(state.players.p1.fatigue_count, 2);
        assert_eq!(state.players.p1.hero.health, health);

        // The immunity is its holder's alone: p2's empty library still hits p2's hero.
        let mut sink = Bench::new(&state);
        let outcome = sink.run(&mut state, |s| draw::draw_one(s, PlayerId::P2, None));
        assert!(matches!(outcome, DrawOutcome::Fatigue));
        assert_eq!(
            first_field(&values(&sink.events), "damage", "targetId"),
            json!("hero-p2")
        );
    }
}

mod r316_library_overflow {
    use super::*;

    fn full_library(seed: &str) -> GameState {
        let mut state = new_game(seed, None);
        set_library(
            &mut state,
            PlayerId::P1,
            &vec!["fx-1".to_string(); LIBRARY_CAP as usize],
        );
        state
    }

    #[test]
    fn r316_reports_a_copy_a_full_library_refuses_as_library_overflow_not_created_public_to_both_seats() {
        let mut state = full_library("r316-new");
        let mut sink = Bench::new(&state);
        let mut fresh = new_instance(
            &mut state,
            "fx-2",
            PlayerId::P1,
            Zone::Library { player: PlayerId::P1 },
        );
        let outcome = sink.run(&mut state, |s| {
            draw::shuffle_into_library(s, &mut fresh, false, None)
        });
        assert!(matches!(outcome, ShuffleInOutcome::Dropped));

        let refused = json!({
            "type": "libraryOverflow", "player": "p1", "instanceId": fresh.id, "defId": "fx-2", "outcome": "notCreated"
        });
        assert_eq!(values(&sink.events), vec![refused.clone()]);
        // Never created, so it was never anywhere hidden: both seats read what was turned away.
        let views = seen(&mut state, &sink.events);
        assert_eq!(views.p1, vec![refused.clone()]);
        assert_eq!(views.p2, vec![refused]);
    }

    #[test]
    fn r316_reports_an_existing_card_a_full_library_sends_to_the_graveyard_as_graveyard_then_its_entered_graveyard()
     {
        let mut state = full_library("r316-existing");
        let mut card = in_hand(&mut state, "fx-2", PlayerId::P1, 1)
            .into_iter()
            .next()
            .expect("no card");
        let mut sink = Bench::new(&state);
        let outcome = sink.run(&mut state, |s| {
            draw::shuffle_into_library(s, &mut card, true, None)
        });
        assert!(matches!(outcome, ShuffleInOutcome::Dropped));

        assert_eq!(
            Value::Array(values(&sink.events)),
            json!([
                { "type": "libraryOverflow", "player": "p1", "instanceId": card.id, "defId": "fx-2", "outcome": "graveyard" },
                { "type": "enteredGraveyard", "instanceId": card.id, "defId": "fx-2", "owner": "p1" },
            ])
        );
        // It left p1's hand for a public graveyard, so the opponent reads it too (R97: judged by where
        // the card is now).
        let views = seen(&mut state, &sink.events);
        assert_eq!(first_field(&views.p2, "libraryOverflow", "defId"), json!("fx-2"));
    }

    #[test]
    fn r316_reports_an_existing_unit_token_card_a_full_library_turns_away_as_ceased_with_no_graveyard() {
        let mut state = full_library("r316-token");
        let mut token = put(&mut state, TOKEN, slot(PlayerId::P1, Row::Units, 1), json!({}));
        let mut sink = Bench::new(&state);
        let outcome = sink.run(&mut state, |s| {
            draw::shuffle_into_library(s, &mut token, true, None)
        });
        assert!(matches!(outcome, ShuffleInOutcome::Dropped));

        assert_eq!(
            values(&sink.events),
            vec![
                json!({ "type": "libraryOverflow", "player": "p1", "instanceId": token.id, "defId": TOKEN, "outcome": "ceased" })
            ]
        );
        assert_eq!(token.zone.z(), ZoneName::Gone);
        let theirs = seen(&mut state, &sink.events).p2;
        assert_eq!(
            first_field(&theirs, "libraryOverflow", "instanceId"),
            json!(token.id)
        );
    }

    #[test]
    fn r316_judges_a_copy_that_was_never_made_by_the_card_it_copies_a_face_down_traps_copy_names_nothing_to_the_other_seat()
     {
        // #33 copies whatever its controller plays, a Trap set face-down included (R17, R34).
        let trap: CardDef = json_as(json!({
            "id": "ov-secret-trap",
            "index": "1401",
            "name": "Secret Trap (overflow)",
            "set": "Core",
            "type": "Trap",
            "tags": [],
            "rarity": "Common",
            "token": false,
            "cost": 1,
            "base": { "keywords": [], "text": "secret" },
            "radiant": { "keywords": [], "text": "secret" },
        }));
        let mut state = full_library("r316-copy-of-trap");
        let mut catalog = registered_catalog().clone();
        catalog.insert(trap.id.clone(), trap.clone());
        register_catalog(catalog);
        let mut set = put(
            &mut state,
            &trap.id,
            slot(PlayerId::P1, Row::Backrow, 2),
            json!({}),
        );
        let mut sink = Bench::new(&state);
        let effect =
            effects::shuffle_into(json_as(json!({ "defId": trap.id, "count": 1, "copyOf": set.id })));
        sink.run(&mut state, |s| {
            let mut ctx = make_context(
                s,
                None,
                HookOptions {
                    controller: Some(PlayerId::P1),
                    ..Default::default()
                },
            );
            (effect.apply)(&mut ctx);
        });

        let events = values(&sink.events);
        let refused: Vec<Value> = of_type(&events, "libraryOverflow")
            .iter()
            .map(|event| json!([event["defId"], event["outcome"], event["copyOf"]]))
            .collect();
        assert_eq!(Value::Array(refused), json!([[trap.id, "notCreated", set.id]]));
        let views = seen(&mut state, &sink.events);
        // Its controller reads the trap, and so reads its copy; the other seat reads neither.
        assert_eq!(first_field(&views.p1, "libraryOverflow", "defId"), json!(trap.id));
        assert_eq!(
            of_type(&views.p2, "libraryOverflow"),
            vec![
                json!({ "type": "libraryOverflow", "player": "p1", "instanceId": HIDDEN_ID, "defId": HIDDEN_ID, "outcome": "notCreated" })
            ]
        );
        // `copyOf` is bookkeeping: it names the face-down card's id, so no view carries it.
        for viewer in PLAYER_IDS {
            let text = serde_json::to_string(&views[viewer]).expect("the view serializes");
            assert!(!text.contains("copyOf"), "{viewer}: {text}");
        }

        // Once the trap is public (fired into its graveyard), the copy it would have made is too.
        zones::move_to_zone(
            &mut state,
            &mut set,
            OffFieldZone::Graveyard,
            MoveToZoneOptions::default(),
        );
        let theirs = seen(&mut state, &sink.events).p2;
        assert_eq!(first_field(&theirs, "libraryOverflow", "defId"), json!(trap.id));
    }

    #[test]
    fn r316_carries_a_refused_radiant_copys_face_with_its_identity_and_hides_both_together() {
        let mut state = full_library("r316-radiant");
        let mut sink = Bench::new(&state);
        let mut fresh = new_instance(
            &mut state,
            "fx-2",
            PlayerId::P1,
            Zone::Library { player: PlayerId::P1 },
        );
        fresh.radiant = true;
        let _ = sink.run(&mut state, |s| {
            draw::shuffle_into_library(s, &mut fresh, false, None)
        });
        assert_eq!(
            first_field(&values(&sink.events), "libraryOverflow", "radiant"),
            json!(true)
        );
        let theirs = seen(&mut state, &sink.events).p2;
        assert_eq!(first_field(&theirs, "libraryOverflow", "radiant"), json!(true));

        // Copying a face-down trap: the other seat reads neither the card nor its face.
        let mut hidden = full_library("r316-radiant-hidden");
        let mut trap = put(&mut hidden, "fx-2", slot(PlayerId::P1, Row::Units, 1), json!({}));
        let mut hidden_sink = Bench::new(&hidden);
        let mut copy = new_instance(
            &mut hidden,
            "fx-2",
            PlayerId::P1,
            Zone::Library { player: PlayerId::P1 },
        );
        copy.radiant = true;
        zones::move_to_zone(
            &mut hidden,
            &mut trap,
            OffFieldZone::Hand,
            MoveToZoneOptions::default(),
        );
        let trap_id = trap.id.clone();
        let _ = hidden_sink.run(&mut hidden, |s| {
            draw::shuffle_into_library(s, &mut copy, false, Some(&trap_id))
        });
        let theirs = seen(&mut hidden, &hidden_sink.events).p2;
        let theirs = of_type(&theirs, "libraryOverflow")
            .first()
            .cloned()
            .unwrap_or(Value::Null);
        assert_eq!(
            theirs,
            json!({ "type": "libraryOverflow", "player": "p1", "instanceId": HIDDEN_ID, "defId": HIDDEN_ID, "outcome": "notCreated" })
        );
    }

    #[test]
    fn r316_reports_nothing_below_the_cap_and_a_super_virus_chain_at_the_cap_turns_its_second_copy_away() {
        let mut roomy = new_game("r316-roomy", None);
        set_library(&mut roomy, PlayerId::P1, &lib(&["fx-1"]));
        let mut roomy_sink = Bench::new(&roomy);
        let mut fresh = new_instance(
            &mut roomy,
            "fx-2",
            PlayerId::P1,
            Zone::Library { player: PlayerId::P1 },
        );
        let _ = roomy_sink.run(&mut roomy, |s| {
            draw::shuffle_into_library(s, &mut fresh, false, None)
        });
        assert_eq!(
            of_type(&values(&roomy_sink.events), "libraryOverflow"),
            Vec::<Value>::new()
        );

        // A full library with a Super-Virus on top: the draw takes it (59 left), the cast shuffles two
        // copies in, the first fills the library to 60 and the second is never created.
        let mut state = new_game("r316-virus", None);
        let mut library = vec![super_virus().id];
        library.extend(vec!["fx-1".to_string(); (LIBRARY_CAP - 1) as usize]);
        set_library(&mut state, PlayerId::P1, &library);
        let mut sink = Bench::new(&state);
        let _ = sink.run(&mut state, |s| draw::draw_one(s, PlayerId::P1, None));
        let events = values(&sink.events);
        assert_eq!(of_type(&events, "shuffledIn").len(), 1);
        let refused: Vec<Value> = of_type(&events, "libraryOverflow")
            .iter()
            .map(|event| json!([event["player"], event["defId"], event["outcome"]]))
            .collect();
        assert_eq!(
            Value::Array(refused),
            json!([["p1", super_virus().id, "notCreated"]])
        );
        assert!(state.players.p1.library.len() <= LIBRARY_CAP as usize);
    }
}

mod r4821000_token_into_a_library_with_room {
    use super::*;

    #[test]
    fn r4821000_a_unit_token_into_a_library_with_room_ceases_reported_ceased_never_shuffled_in() {
        let mut state = new_game("r4821000-room", None);
        let before = state.players.p1.library.len();
        assert!(query::room_in(&state, PlayerId::P1, OffFieldZone::Library) > 0);
        let mut token = put(&mut state, TOKEN, slot(PlayerId::P1, Row::Units, 1), json!({}));
        let mut sink = Bench::new(&state);
        let outcome = sink.run(&mut state, |s| {
            draw::shuffle_into_library(s, &mut token, true, None)
        });
        assert!(matches!(outcome, ShuffleInOutcome::Dropped));

        let ceased = json!({
            "type": "libraryOverflow", "player": "p1", "instanceId": token.id, "defId": TOKEN, "outcome": "ceased"
        });
        // R11 ended it on the way in: no `shuffledIn` names it, since it is in no library (R1838001).
        assert_eq!(values(&sink.events), vec![ceased]);
        assert_eq!(token.zone.z(), ZoneName::Gone);
        assert_eq!(state.players.p1.library.len(), before);
        assert!(!state.players.p1.library.iter().any(|card| card.id == token.id));
        let views = seen(&mut state, &sink.events);
        assert_eq!(
            first_field(&views.p1, "libraryOverflow", "instanceId"),
            json!(token.id)
        );
        assert_eq!(
            first_field(&views.p2, "libraryOverflow", "instanceId"),
            json!(token.id)
        );
    }

    #[test]
    fn r4821000_a_unit_token_card_from_a_hand_through_the_trades_funnel_ceases_the_same_way() {
        let mut state = new_game("r4821000-hand", None);
        set_library(&mut state, PlayerId::P1, &[] as &[&str]);
        let mut card = in_hand(&mut state, TOKEN, PlayerId::P1, 1)
            .into_iter()
            .next()
            .expect("no card");
        let mut sink = Bench::new(&state);
        let outcome = sink.run(&mut state, |s| draw::shuffle_into_library_below_top(s, &mut card));
        assert!(matches!(outcome, ShuffleInOutcome::Dropped));

        assert_eq!(
            values(&sink.events),
            vec![json!({
                "type": "libraryOverflow", "player": "p1", "instanceId": card.id, "defId": TOKEN, "outcome": "ceased"
            })]
        );
        assert!(state.players.p1.library.is_empty());
        assert!(!state.players.p1.hand.iter().any(|held| held.id == card.id));
        assert_eq!(card.zone.z(), ZoneName::Gone);
    }
}

mod r317_a_full_hand_burns {
    use super::*;

    #[test]
    fn r317_burns_the_card_a_full_hand_cannot_take_and_both_seats_read_it_drawn_burned_then_its_graveyard() {
        let mut state = started("r317");
        // p2's hand is full, so the draw at the start of p2's turn is burned.
        state.players.p2.hand.clear();
        in_hand(&mut state, "fx-30", PlayerId::P2, HAND_CAP);
        let top = state
            .players
            .p2
            .library
            .first()
            .cloned()
            .expect("p2 has no library");
        let (after, events) = step(&state, json!({ "type": "endTurn", "playerId": "p1" }));
        state = after;

        let mine: Vec<Value> = values(&events)
            .into_iter()
            .filter(|event| {
                (event["type"] == "drawn" || event["type"] == "burned" || event["type"] == "enteredGraveyard")
                    && event["instanceId"] == top.id.as_str()
            })
            .map(|event| event["type"].clone())
            .collect();
        assert_eq!(Value::Array(mine), json!(["drawn", "burned", "enteredGraveyard"]));
        assert_eq!(state.players.p2.hand.len(), HAND_CAP as usize);
        assert!(state.players.p2.graveyard.iter().any(|card| card.id == top.id));

        // It never reached the hand: it sits in a public graveyard, so the opponent reads the card that
        // burned as well as its owner does, the draw included (R97).
        for viewer in PLAYER_IDS {
            let seen_events = values(&view_for(&state, viewer).events);
            assert_eq!(
                of_type(&seen_events, "burned"),
                vec![json!({ "type": "burned", "instanceId": top.id, "defId": top.def_id, "owner": "p2" })],
                "{viewer}"
            );
            let drawn: Vec<Value> = of_type(&seen_events, "drawn")
                .into_iter()
                .filter(|event| event["instanceId"] == top.id.as_str())
                .map(|event| event["defId"].clone())
                .collect();
            assert_eq!(drawn, vec![json!(top.def_id)], "{viewer}");
        }
    }

    #[test]
    fn r317_hides_a_burned_card_from_the_opponent_once_it_returns_to_its_owners_hand() {
        let mut state = new_game("r317-returned", None);
        set_library(&mut state, PlayerId::P1, &lib(&["fx-2"]));
        in_hand(&mut state, "fx-30", PlayerId::P1, HAND_CAP);
        let mut sink = Bench::new(&state);
        let outcome = sink.run(&mut state, |s| draw::draw_one(s, PlayerId::P1, None));
        assert!(matches!(outcome, DrawOutcome::Burned));
        let mut card = state
            .players
            .p1
            .graveyard
            .first()
            .cloned()
            .expect("nothing burned");

        // #72 Reminisce's move: graveyard to hand. R97 judges the card by where it is now.
        state.players.p1.hand.remove(0);
        zones::move_to_zone(
            &mut state,
            &mut card,
            OffFieldZone::Hand,
            MoveToZoneOptions::default(),
        );
        let views = seen(&mut state, &sink.events);
        assert_eq!(first_field(&views.p1, "burned", "defId"), json!("fx-2"));
        assert_eq!(
            of_type(&views.p2, "burned"),
            vec![json!({ "type": "burned", "instanceId": HIDDEN_ID, "defId": HIDDEN_ID, "owner": "p1" })]
        );
    }

    #[test]
    fn r317_burns_a_unit_token_card_out_of_existence_public_and_no_graveyard() {
        let mut state = new_game("r317-token", None);
        set_library(&mut state, PlayerId::P1, &[] as &[&str]);
        put(
            &mut state,
            &infinite_reserves().id,
            slot(PlayerId::P1, Row::Backrow, 1),
            json!({}),
        );
        in_hand(&mut state, "fx-30", PlayerId::P1, HAND_CAP);
        let mut sink = Bench::new(&state);
        let outcome = sink.run(&mut state, |s| draw::draw_one(s, PlayerId::P1, None));
        assert!(matches!(outcome, DrawOutcome::Token));
        let events = values(&sink.events);
        let burned: Vec<Value> = of_type(&events, "burned")
            .iter()
            .map(|event| event["defId"].clone())
            .collect();
        assert_eq!(burned, vec![json!(TOKEN)]);
        assert_eq!(of_type(&events, "enteredGraveyard"), Vec::<Value>::new());
        let theirs = seen(&mut state, &sink.events).p2;
        assert_eq!(first_field(&theirs, "burned", "defId"), json!(TOKEN));
    }
}

mod r5355000_a_burned_radiant_card {
    use super::*;

    /// A fresh `fx-2` into p1's full hand, Radiant when `radiant`: the burn's events.
    fn burn(seed: &str, radiant: bool) -> (GameState, Vec<GameEvent>) {
        let mut state = new_game(seed, None);
        in_hand(&mut state, "fx-30", PlayerId::P1, HAND_CAP);
        let mut sink = Bench::new(&state);
        let mut fresh = new_instance(
            &mut state,
            "fx-2",
            PlayerId::P1,
            Zone::Hand { player: PlayerId::P1 },
        );
        fresh.radiant = radiant;
        let outcome = sink.run(&mut state, |s| draw::add_to_hand(s, &mut fresh));
        assert!(matches!(outcome, jackioh_engine::draw::AddToHandOutcome::Burned));
        (state, sink.events)
    }

    #[test]
    fn r5355000_carries_a_burned_radiant_cards_face_to_both_seats_and_never_to_the_rules() {
        let (mut state, events) = burn("r5355000", true);
        assert_eq!(first_field(&values(&events), "burned", "radiant"), json!(true));
        // It burned into a public graveyard, so both seats read its face as they read the card (R317).
        let views = seen(&mut state, &events);
        assert_eq!(first_field(&views.p1, "burned", "radiant"), json!(true));
        assert_eq!(first_field(&views.p2, "burned", "radiant"), json!(true));
        // The face is the board's notice's: the trigger loop holds the event without it, so no state
        // hash moves for it (R768).
        let burned = events
            .iter()
            .find(|event| matches!(event, GameEvent::Burned { .. }))
            .expect("nothing burned");
        let read = serde_json::to_value(burned.as_rules_read()).expect("an event serializes");
        assert!(read.get("radiant").is_none(), "{read}");
    }

    #[test]
    fn r5355000_a_burned_base_card_carries_no_radiant() {
        let (_, events) = burn("r5355000-base", false);
        let burned = of_type(&values(&events), "burned");
        assert_eq!(burned.len(), 1);
        assert!(burned[0].get("radiant").is_none(), "{}", burned[0]);
    }

    #[test]
    fn r5355000_hides_a_burned_radiant_cards_face_with_its_identity_once_it_returns_to_its_owners_hand() {
        let (mut state, events) = burn("r5355000-returned", true);
        let mut card = state
            .players
            .p1
            .graveyard
            .first()
            .cloned()
            .expect("nothing burned");
        // #72 Reminisce's move: graveyard to hand. R97 judges the card by where it is now.
        state.players.p1.hand.remove(0);
        zones::move_to_zone(
            &mut state,
            &mut card,
            OffFieldZone::Hand,
            MoveToZoneOptions::default(),
        );
        let views = seen(&mut state, &events);
        assert_eq!(first_field(&views.p1, "burned", "radiant"), json!(true));
        assert_eq!(
            of_type(&views.p2, "burned"),
            vec![json!({ "type": "burned", "instanceId": HIDDEN_ID, "defId": HIDDEN_ID, "owner": "p1" })]
        );
    }
}
