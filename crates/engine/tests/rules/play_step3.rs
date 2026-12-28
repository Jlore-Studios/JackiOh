//! §10.5 step 3's two rules (R449): a play replaced by another card (Classic #23 Devil's Pact), and plays
//! made Radiant by tag (Classic+ #68 Organic Produce: R213's rule by tag, read at step 1 as R214 reads
//! Gifted Program).
//!
//! R449: a live `replacePlays` modifier replaces each card its player plays, casts included (R70), by a
//! new instance of the named definition (Radiant per the modifier). The old card, which paid the price,
//! ceases to exist; the new one makes its own choices as a cast does, before the announce, so a Counter
//! reads them, and takes its zone at step 4 by R64.

use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::harness::{
    Bench, events_json, in_hand, matches_object, new_game, put_at, reduce_ok, slot,
};
use crate::rules::fixtures::play_pipeline_a::{PA, with_play_a};

fn game(seed: &str) -> GameState {
    let mut ready = begin_game(&with_play_a(new_game(seed, None))).state;
    for player in PLAYER_IDS {
        let keep: Vec<String> = ready.players[player]
            .hand
            .iter()
            .map(|card| card.id.clone())
            .collect();
        ready = reduce_ok(&ready, player, json!({ "type": "mulligan", "keep": keep })).state;
    }
    for player in PLAYER_IDS {
        ready.players[player].mana.current = 8;
        ready.players[player].mana.max = 8;
    }
    ready
}

/// A card put in `player`'s hand with the face asked for; answers its copy as it stands.
fn one(state: &mut GameState, player: PlayerId, def_id: &str, radiant: bool) -> CardInstance {
    let card = in_hand(state, def_id, player, 1)
        .into_iter()
        .next()
        .expect("no card");
    find_instance_mut(state, &card.id)
        .expect("the card is in the hand")
        .radiant = radiant;
    find_instance(state, &card.id)
        .cloned()
        .expect("the card is in the hand")
}

const ENEMY_HERO: Selection = Selection::Hero { player: P2 };

/// p1 has played a Devil's Pact this turn (its modifier live): the state after.
fn pacted(seed: &str, radiant: bool) -> GameState {
    let mut state = game(seed);
    let pact = one(&mut state, P1, &PA.pact.id, radiant);
    reduce_ok(&state, P1, json!({ "type": "play", "instanceId": pact.id })).state
}

/// The field of the first event of a type, `Null` if none.
fn first_field(events: &[GameEvent], kind: &str, field: &str) -> Value {
    events_json(events, kind)
        .first()
        .map(|event| event[field].clone())
        .unwrap_or(Value::Null)
}

/// One field of each event, as JSON.
fn pluck(events: &[Value], field: &str) -> Vec<Value> {
    events.iter().map(|event| event[field].clone()).collect()
}

fn pending_id(state: &GameState) -> String {
    state
        .pending
        .as_ref()
        .map(|pending| pending.id.clone())
        .unwrap_or_default()
}

fn cast_and_settle(state: &mut GameState, card: &CardInstance) -> Vec<GameEvent> {
    let mut sink = Bench::new(state);
    sink.run(state, |s| {
        resolve::cast_card(s, card, CastOptions::default());
        triggers::settle(s, SettleOptions::default());
    });
    sink.events
}

mod r449_a_play_replaced_at_step_3_classic_c23_devils_pact {
    use super::*;

    #[test]
    fn r449_the_card_played_becomes_the_named_card_which_asks_its_target_and_resolves_as_that_play() {
        let mut state = pacted("r449-replace", false);
        let crier = one(&mut state, P1, &PA.crier.id, false);
        let mana = state.players.p1.mana.current;

        let played = reduce_ok(
            &state,
            P1,
            json!({ "type": "play", "instanceId": crier.id, "zone": { "row": "units", "lane": 3 } }),
        );
        let (asked, events) = (played.state, played.events);

        let replaced = events_json(&events, "transformed")
            .first()
            .cloned()
            .unwrap_or(Value::Null);
        assert!(
            matches_object(
                &replaced,
                &json!({ "instanceId": crier.id, "fromDefId": PA.crier.id, "toDefId": PA.book.id, "hiddenFrom": ["p2"] })
            ),
            "{replaced}"
        );
        let book_id = replaced["newInstanceId"].as_str().unwrap_or("").to_string();
        // The old card paid and has ceased to exist.
        assert_eq!(asked.players.p1.mana.current, mana - 1);
        assert!(!asked.players.p1.hand.iter().any(|card| card.id == crier.id));
        // The Book of Flame asks its target now, before the announce.
        assert_eq!(
            asked.pending.as_ref().map(|pending| pending.kind),
            Some(PromptKind::Target)
        );
        assert!(
            asked
                .pending
                .as_ref()
                .is_some_and(|pending| pending.prompt.contains("Play:"))
        );
        assert_eq!(events_json(&events, "cardAnnounced"), Vec::<Value>::new());
        let resolving: Vec<String> = asked
            .players
            .p1
            .resolving
            .iter()
            .map(|card| card.id.clone())
            .collect();
        assert_eq!(resolving, vec![book_id.clone()]);

        let answered = reduce_ok(
            &asked,
            P1,
            json!({ "type": "answer", "choiceId": pending_id(&asked), "selection": [ENEMY_HERO] }),
        );
        let (after, resolved) = (answered.state, answered.events);
        let announced = events_json(&resolved, "cardAnnounced")
            .first()
            .cloned()
            .unwrap_or(Value::Null);
        assert!(
            matches_object(
                &announced,
                &json!({
                    "instanceId": book_id,
                    "defId": PA.book.id,
                    "cardType": "Spell",
                    "costPaid": 1,
                    "targets": ["hero-p2"],
                })
            ),
            "{announced}"
        );
        let played: Vec<Value> = events_json(&resolved, "cardPlayed")
            .iter()
            .map(|event| json!([event["instanceId"], event["costPaid"]]))
            .collect();
        assert_eq!(Value::Array(played), json!([[book_id, 1]]));
        assert_eq!(after.players.p2.hero.health, HERO_HEALTH - 4);
        assert!(zones::card_at(&after, slot(P1, Row::Units, 3)).is_none());
        assert_eq!(
            json!(after.players.p1.turn_log.played_by_type),
            json!({ "Spell": 2 })
        );
        assert!(after.players.p1.graveyard.iter().any(|card| card.id == book_id));
    }

    #[test]
    fn r449_r177_the_other_player_never_reads_the_card_that_was_replaced_in_the_hand() {
        let mut state = pacted("r449-hidden", false);
        let crier = one(&mut state, P1, &PA.crier.id, false);
        let asked = reduce_ok(&state, P1, json!({ "type": "play", "instanceId": crier.id })).state;
        let theirs = view_for(&asked, P2).events;
        assert_eq!(first_field(&theirs, "transformed", "fromDefId"), json!(HIDDEN_ID));
        let text = serde_json::to_string(&view_for(&asked, P2).events).expect("the events serialize");
        assert!(!text.contains(PA.crier.id.as_str()), "{text}");
    }

    #[test]
    fn r449_the_radiant_modifier_replaces_with_the_radiant_card() {
        let mut state = pacted("r449-radiant", true);
        let ping = one(&mut state, P1, &PA.ping.id, false);
        let asked = reduce_ok(&state, P1, json!({ "type": "play", "instanceId": ping.id })).state;
        let after = reduce_ok(
            &asked,
            P1,
            json!({ "type": "answer", "choiceId": pending_id(&asked), "selection": [ENEMY_HERO] }),
        )
        .state;
        assert_eq!(after.players.p2.hero.health, HERO_HEALTH - 8);
        assert_eq!(
            after.last_spell,
            Some(PlayRecord {
                def_id: PA.book.id.clone(),
                radiant: true,
            })
        );
    }

    #[test]
    fn r449_r70_a_cast_is_a_play_and_is_replaced_too() {
        let mut state = pacted("r449-cast", false);
        let ping = new_instance(&mut state, &PA.ping.id, P1, Zone::Hand { player: P1 });
        let events = cast_and_settle(&mut state, &ping);
        assert_eq!(first_field(&events, "transformed", "toDefId"), json!(PA.book.id));
        assert!(
            state
                .pending
                .as_ref()
                .is_some_and(|pending| pending.prompt.contains("Cast:"))
        );
        let after = reduce_ok(
            &state,
            P1,
            json!({ "type": "answer", "choiceId": pending_id(&state), "selection": [ENEMY_HERO] }),
        )
        .state;
        assert_eq!(after.players.p2.hero.health, HERO_HEALTH - 4);
    }

    #[test]
    fn r449_the_named_card_itself_is_not_replaced_by_itself() {
        let mut state = pacted("r449-self", false);
        let book = one(&mut state, P1, &PA.book.id, false);
        let played = reduce_ok(
            &state,
            P1,
            json!({ "type": "play", "instanceId": book.id, "targets": [ENEMY_HERO] }),
        );
        assert_eq!(events_json(&played.events, "transformed"), Vec::<Value>::new());
        assert_eq!(
            pluck(&events_json(&played.events, "cardPlayed"), "instanceId"),
            vec![json!(book.id)]
        );
        assert_eq!(played.state.players.p2.hero.health, HERO_HEALTH - 4);
    }

    #[test]
    fn r449_r64_a_replacement_that_is_a_permanent_takes_the_leftmost_open_zone_at_step_4() {
        let mut state = game("r449-permanent");
        put_at(&mut state, "fx-1", slot(P1, Row::Units, 1));
        let turn = state.turn;
        state.players.p1.mods.push(PlayerModifier {
            id: "m-test".to_string(),
            expiry: ModifierExpiry::ThisTurn { turn },
            kind: ModifierKind::ReplacePlays {
                def_id: PA.crier.id.clone(),
                radiant: false,
            },
        });
        let ping = one(&mut state, P1, &PA.ping.id, false);
        let after = reduce_ok(&state, P1, json!({ "type": "play", "instanceId": ping.id })).state;
        assert_eq!(
            zones::card_at(&after, slot(P1, Row::Units, 2)).map(|card| card.def_id.clone()),
            Some(PA.crier.id.clone())
        );
        assert_eq!(after.players.p2.hero.health, HERO_HEALTH - 3);
    }

    #[test]
    fn r449_the_modifier_lasts_this_turn_only() {
        let state = pacted("r449-expiry", false);
        let mut after = reduce_ok(&state, P1, json!({ "type": "endTurn" })).state;
        after = reduce_ok(&after, P2, json!({ "type": "endTurn" })).state;
        after.players.p1.mana.current = 8;
        let ping = one(&mut after, P1, &PA.ping.id, false);
        let played = reduce_ok(&after, P1, json!({ "type": "play", "instanceId": ping.id }));
        assert_eq!(events_json(&played.events, "transformed"), Vec::<Value>::new());
        assert!(
            !after
                .players
                .p1
                .mods
                .iter()
                .any(|modifier| matches!(modifier.kind, ModifierKind::ReplacePlays { .. }))
        );
    }

    #[test]
    fn r449_the_replacements_own_question_pauses_the_play_json_round_trip_and_replay_agree() {
        /// `{ paused, done, revived }`: hashes of the paused state, the live answer and the round-tripped
        /// state's answer.
        fn run() -> (String, String, String) {
            let mut state = pacted("r449-pause", false);
            let crier = one(&mut state, P1, &PA.crier.id, false);
            let asked = reduce_ok(&state, P1, json!({ "type": "play", "instanceId": crier.id })).state;
            let action: Action = json_as(json!({
                "type": "answer",
                "choiceId": pending_id(&asked),
                "selection": [ENEMY_HERO],
                "playerId": "p1",
                "nonce": "pause-answer",
            }));
            let round: GameState =
                serde_json::from_value(serde_json::to_value(&asked).expect("the state serializes"))
                    .expect("the state parses back");
            let live = reduce(&asked, &action);
            let revived = reduce(&round, &action);
            (
                hash_state(&asked),
                hash_state(&live.state),
                hash_state(&revived.state),
            )
        }
        let first = run();
        let second = run();
        assert_eq!(first.2, first.1);
        assert_eq!(second, first);
    }

    #[test]
    fn r449_a_counter_reads_the_replacements_announce_and_cancels_it() {
        let mut state = pacted("r449-counter", false);
        put_at(&mut state, &PA.refusal.id, slot(P2, Row::Backrow, 1));
        let mine = put_at(&mut state, "fx-1", slot(P2, Row::Units, 1));
        let ping = one(&mut state, P1, &PA.ping.id, false);
        let asked = reduce_ok(&state, P1, json!({ "type": "play", "instanceId": ping.id })).state;
        let answered = reduce_ok(
            &asked,
            P1,
            json!({
                "type": "answer",
                "choiceId": pending_id(&asked),
                "selection": [{ "pick": "instance", "instanceId": mine.id }],
            }),
        );
        assert_eq!(
            first_field(&answered.events, "countered", "defId"),
            json!(PA.book.id)
        );
        assert_eq!(
            zones::card_at(&answered.state, slot(P2, Row::Units, 1)).map(|card| card.damage),
            Some(0)
        );
    }
}

mod r449_r213_by_tag_plays_made_radiant_at_step_3_classic_plus_c68_organic_produce {
    use super::*;

    #[test]
    fn r449_every_fruit_its_controller_plays_becomes_radiant_as_it_is_played_and_nothing_else_does() {
        let mut state = game("r213-produce");
        put_at(&mut state, &PA.produce.id, slot(P1, Row::Backrow, 1));
        let pear = one(&mut state, P1, &PA.pear.id, false);
        let ping = one(&mut state, P1, &PA.ping.id, false);

        let first = reduce_ok(&state, P1, json!({ "type": "play", "instanceId": pear.id }));
        assert_eq!(
            pluck(&events_json(&first.events, "radiantSet"), "instanceId"),
            vec![json!(pear.id)]
        );
        assert_eq!(
            zones::card_at(&first.state, slot(P1, Row::Units, 1)).map(|card| card.radiant),
            Some(true)
        );
        let second = reduce_ok(&first.state, P1, json!({ "type": "play", "instanceId": ping.id }));
        assert_eq!(events_json(&second.events, "radiantSet"), Vec::<Value>::new());
    }

    #[test]
    fn r449_r214_step_1_reads_the_radiant_face_so_the_play_carries_that_faces_choices() {
        let mut state = game("r214-produce");
        put_at(&mut state, &PA.produce.id, slot(P1, Row::Backrow, 1));
        let apple = one(&mut state, P1, &PA.apple.id, false);
        assert!(play_choices::resolving_face(&state, P1, &apple, 1).radiant);
        let plays = play_choices::play_actions_for(&state, P1, &apple);
        assert!(
            plays
                .iter()
                .all(|play| play.targets.as_ref().map_or(0, |targets| targets.len()) == 1)
        );
        let wanted: ActionBody =
            json_as(json!({ "type": "play", "instanceId": apple.id, "targets": [ENEMY_HERO] }));
        assert!(legal_actions(&state, P1).contains(&wanted));
        let after = reduce_ok(
            &state,
            P1,
            json!({ "type": "play", "instanceId": apple.id, "targets": [ENEMY_HERO] }),
        )
        .state;
        assert_eq!(after.players.p2.hero.health, HERO_HEALTH - 3);
    }

    #[test]
    fn r449_r70_the_opponents_organic_produce_does_nothing_for_this_player_and_a_cast_fruit_is_radiant_too() {
        let mut state = game("r213-produce-theirs");
        put_at(&mut state, &PA.produce.id, slot(P2, Row::Backrow, 1));
        let pear = one(&mut state, P1, &PA.pear.id, false);
        let mut after = reduce_ok(&state, P1, json!({ "type": "play", "instanceId": pear.id })).state;
        assert_eq!(
            zones::card_at(&after, slot(P1, Row::Units, 1)).map(|card| card.radiant),
            Some(false)
        );

        put_at(&mut after, &PA.produce.id, slot(P1, Row::Backrow, 2));
        let cast = new_instance(&mut after, &PA.pear.id, P1, Zone::Hand { player: P1 });
        let events = cast_and_settle(&mut after, &cast);
        assert_eq!(
            pluck(&events_json(&events, "radiantSet"), "instanceId"),
            vec![json!(cast.id)]
        );
    }
}

mod r9067000_radiant_plays_makes_each_play_radiant_at_step_3_vainglorious_190 {
    use super::*;

    /// p1 holds the modifier Radiant Midas's Touch leaves.
    fn midas(seed: &str) -> GameState {
        let mut state = game(seed);
        state.players[P1].mods.push(json_as(json!({
            "id": "m-midas",
            "expiry": { "until": "never" },
            "kind": "radiantPlays",
        })));
        state
    }

    fn cued(events: &[GameEvent]) -> Vec<Value> {
        pluck(&events_json(events, "radiantSet"), "instanceId")
    }

    #[test]
    fn r9067000_each_play_is_radiant_and_a_card_already_radiant_is_not_cued_again() {
        let mut state = midas("r9067000-plays");
        let held = state.players[P1].mods.clone();
        for (radiant, lane) in [(false, 1), (true, 2), (false, 3)] {
            let pear = one(&mut state, P1, &PA.pear.id, radiant);
            assert!(play_choices::resolving_face(&state, P1, &pear, 1).radiant);
            let played = reduce_ok(&state, P1, json!({ "type": "play", "instanceId": pear.id }));
            let wanted: Vec<Value> = if radiant { Vec::new() } else { vec![json!(pear.id)] };
            assert_eq!(cued(&played.events), wanted);
            state = played.state;
            assert_eq!(
                zones::card_at(&state, slot(P1, Row::Units, lane)).map(|card| card.radiant),
                Some(true)
            );
        }
        assert_eq!(state.players[P1].mods, held, "no play spends it");
    }

    #[test]
    fn r9067000_r177_a_trap_is_cued_on_either_face() {
        for radiant in [false, true] {
            let mut state = midas("r9067000-trap");
            let trap = one(&mut state, P1, &PA.hidden_trap.id, radiant);
            let played = reduce_ok(&state, P1, json!({ "type": "play", "instanceId": trap.id }));
            assert_eq!(cued(&played.events), vec![json!(trap.id)], "Radiant {radiant}");
        }
    }

    #[test]
    fn r9067000_a_cast_and_the_opponents_play_keep_their_faces() {
        let mut state = midas("r9067000-cast");
        let cast = new_instance(&mut state, &PA.pear.id, P1, Zone::Hand { player: P1 });
        let events = cast_and_settle(&mut state, &cast);
        assert_eq!(cued(&events), Vec::<Value>::new());
        assert_eq!(
            zones::card_at(&state, slot(P1, Row::Units, 1)).map(|card| card.radiant),
            Some(false)
        );
        let theirs = one(&mut state, P2, &PA.pear.id, false);
        assert!(!play_choices::resolving_face(&state, P2, &theirs, 1).radiant);
    }
}
