//! R7599000: a card in the opponent's hand that a player has seen (a prompt's option, a hand reveal) stays
//! face up to that player where it sits in that hand until it leaves it, kept as `revealedHandCards` (R5865300).

use jackioh_engine::effects;
use jackioh_engine::effects::targets::TargetSpec;
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;
use jackioh_engine::zones::{MoveToZoneOptions, OffFieldZone, move_to_zone, remove_from_any_zone};

use crate::rules::fixtures::combat_reactions::{SOUL_READ, register_e6_fixtures};
use crate::rules::fixtures::harness::{Bench, both, hand_ids};

/// Classic #11 Mind Melt's shape: the base face exiles a card picked from the opponent's hand, the Radiant
/// face every card of a cost picked from its groups.
const MELT: &str = "seen-hand-melt";
/// IA #121 Packet Sniffer's shape: a look at the opponent's hand with nothing to pick.
const LOOK: &str = "seen-hand-look";
/// IA #191 Ground Truth's shape: its side reads the opponent's hand while it stands.
const SPY: &str = "seen-hand-spy";
const PAWN: &str = "seen-hand-pawn";
const BLANK: &str = "seen-hand-blank";
/// A cost the Radiant Melt picks, which only PAWN has.
const PAWN_COST: i32 = 1;
const BUFF: i32 = 2;
const NEW_COST: i32 = 7;

fn card(index: u32, id: &str, type_: &str, cost: i32) -> CardDef {
    let face = if type_ == "Unit" {
        json!({ "attack": 1, "health": 1, "keywords": [], "text": id })
    } else {
        json!({ "keywords": [], "text": id })
    };
    json_as(json!({
        "id": id,
        "index": index.to_string(),
        "name": format!("{id} (seen hand fixture)"),
        "set": "Core",
        "type": type_,
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": cost,
        "base": face.clone(),
        "radiant": face,
    }))
}

fn melt() -> CardScripts {
    CardScripts {
        base: Script {
            cry: Some(hook(|_ctx| {
                vec![effects::choose_from_hand(json_as(json!({
                    "of": "enemy",
                    "step": "exile",
                    "prompt": "Exile a card from their hand",
                })))]
            })),
            resume: IndexMap::from([(
                "exile",
                hook(|_ctx| vec![effects::exile(json_as(json!({ "target": { "of": "chosen" } })))]),
            )]),
            ..Script::default()
        },
        radiant: Script {
            cry: Some(hook(|_ctx| {
                vec![effects::choose_cost_in_hand(json_as(json!({ "step": "cost" })))]
            })),
            resume: IndexMap::from([(
                "cost",
                hook(|ctx| match effects::chosen_number(ctx) {
                    None => vec![],
                    Some(cost) => vec![effects::exile_matching(json_as(json!({
                        "zones": ["hand"],
                        "player": "enemy",
                        "cost": cost,
                    })))],
                }),
            )]),
            ..Script::default()
        },
    }
}

fn register() {
    register_e6_fixtures();
    let mut catalog: CardDefs = registered_catalog().clone();
    for def in [
        card(7599000, MELT, "Spell", 0),
        card(7599001, LOOK, "Spell", 0),
        card(7599002, SPY, "Unit", 0),
        card(7599003, PAWN, "Unit", PAWN_COST),
        card(7599004, BLANK, "Spell", 0),
    ] {
        catalog.insert(def.id.clone(), def);
    }
    register_catalog(catalog);
    let mut scripts: IndexMap<String, CardScripts> = registered_scripts().clone();
    scripts.insert(MELT.to_string(), melt());
    scripts.insert(
        LOOK.to_string(),
        both(Script {
            cry: Some(hook(|_ctx| {
                vec![effects::choose_from_hand(json_as(json!({
                    "of": "enemy",
                    "min": 0,
                    "max": 0,
                    "step": "look",
                    "prompt": "Look at your opponent's hand",
                })))]
            })),
            resume: IndexMap::from([("look", hook(|_ctx| vec![]))]),
            ..Script::default()
        }),
    );
    scripts.insert(
        SPY.to_string(),
        both(Script {
            static_flags: Some(StaticFlags {
                reveals_opponents_hand: Some(true),
                ..StaticFlags::default()
            }),
            ..Script::default()
        }),
    );
    scripts.insert(PAWN.to_string(), both(Script::default()));
    scripts.insert(BLANK.to_string(), both(Script::default()));
    register_scripts(scripts);
}

fn board(seed: &str, p1: Value, p2: Value) -> Scenario {
    register();
    let mut p1 = p1;
    let mut p2 = p2;
    for side in [&mut p1, &mut p2] {
        if side.get("library").is_none() {
            side["library"] = json!([BLANK, BLANK, BLANK, BLANK]);
        }
    }
    let mut s = scenario(json!({ "seed": seed, "active": "p1", "p1": p1, "p2": p2 }));
    for player in [P1, P2] {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s
}

fn first_in_hand(s: &Scenario, player: PlayerId, def: &str) -> String {
    s.hand(player)
        .iter()
        .find(|card| card.def_id == def)
        .map(|card| card.id.clone())
        .unwrap_or_else(|| panic!("no {def} in {player:?}'s hand"))
}

/// The opponent's cards `viewer` reads face up in a hand that is a count: (place, instance id).
fn seen_in_view(s: &Scenario, viewer: PlayerId) -> Vec<(i32, String)> {
    let view = s.view(viewer);
    assert!(
        matches!(view.opponent.hand, HandView::Count { .. }),
        "the opponent's hand stays a count"
    );
    view.opponent
        .revealed_hand
        .unwrap_or_default()
        .into_iter()
        .map(|shown| (shown.index, shown.card.instance_id))
        .collect()
}

/// One effect for `controller` outside any card, settled, its events kept as an applied action's (§9.3).
fn run(s: &mut Scenario, effect: Effect, controller: PlayerId) {
    let state = s.state_mut();
    let mut bench = Bench::new(state);
    {
        let mut engine = bench.sink(state);
        {
            let mut ctx = make_context(
                &mut engine,
                None,
                HookOptions {
                    controller: Some(controller),
                    ..Default::default()
                },
            );
            (effect.apply)(&mut ctx);
        }
        settle(&mut engine, Default::default());
    }
    state.rng_cursor = bench.rng.cursor();
    let nonce = format!("seen-hand-{}", state.applied.len());
    state.applied.push(AppliedAction {
        nonce,
        events: bench.events,
        causes: Vec::new(),
    });
}

/// Moves one card as an engine call does (a discard, a shuffle in, a bounce), settled.
fn move_card(s: &mut Scenario, id: &str, zone: OffFieldZone) {
    let state = s.state_mut();
    let mut card = find_instance(state, id).cloned().expect("the card");
    let _ = move_to_zone(state, &mut card, zone, MoveToZoneOptions::default());
}

/// Takes `id` into `thief`'s hand, as a steal does (R466): its owner changes, then the move.
fn steal(s: &mut Scenario, id: &str, thief: PlayerId) {
    let state = s.state_mut();
    let mut bench = Bench::new(state);
    let card = find_instance(state, id).cloned().expect("the card");
    bench.run(state, |sink| {
        jackioh_engine::ownership::change_owner(sink, &card, thief);
    });
    let mut card = find_instance(state, id).cloned().expect("the card");
    remove_from_any_zone(state, &mut card);
    card.zone = Zone::Hand { player: thief };
    state.players[thief].hand.push(card);
}

/// R6: no hidden-information finding in `viewer`'s view.
fn clean(s: &Scenario, viewer: PlayerId) {
    let view = s.view(viewer);
    let found = hidden_information_violations(s.state(), viewer, &view, &legal_actions(s.state(), viewer));
    assert!(found.is_empty(), "{viewer:?}: {found:?}");
}

/// What `viewer` reads of the opponent's side once their record of seen cards is wiped: the opponent's own
/// view of a hand never says which cards were seen.
fn as_if_unseen(s: &Scenario, holder: PlayerId) -> PlayerView {
    let mut state = s.state().clone();
    state.players[holder].revealed_hand_cards = None;
    view_for(&state, holder)
}

#[test]
fn r7599000_a_look_that_exiles_one_card_leaves_the_rest_seen_where_they_sit() {
    let mut s = board(
        "r7599000-melt",
        json!({ "hand": [MELT] }),
        json!({ "hand": [PAWN, BLANK, PAWN] }),
    );
    let theirs = hand_ids(s.state(), P2);
    s.play(first_in_hand(&s, P1, MELT).as_str(), json!({}));
    s.answer(json!([theirs[1].clone()]));
    assert_eq!(
        hand_ids(s.state(), P2),
        vec![theirs[0].clone(), theirs[2].clone()]
    );
    assert_eq!(
        seen_in_view(&s, P1),
        vec![(0, theirs[0].clone()), (1, theirs[2].clone())],
        "the cards shown and kept are face up at their places"
    );
    assert_eq!(seen_in_view(&s, P2), vec![], "p1's own hand is not seen");
    assert_eq!(
        serde_json::to_value(s.view(P2)).expect("a view"),
        serde_json::to_value(as_if_unseen(&s, P2)).expect("a view"),
        "the holder is not told which of their cards were seen"
    );
    clean(&s, P1);
    clean(&s, P2);
}

#[test]
fn r7599000_a_look_with_no_pick_leaves_the_whole_hand_seen() {
    let mut s = board(
        "r7599000-look",
        json!({ "hand": [LOOK] }),
        json!({ "hand": [PAWN, BLANK] }),
    );
    let theirs = hand_ids(s.state(), P2);
    s.play(first_in_hand(&s, P1, LOOK).as_str(), json!({}));
    s.answer(json!([]));
    assert!(s.state().pending.is_none());
    assert_eq!(
        seen_in_view(&s, P1),
        vec![(0, theirs[0].clone()), (1, theirs[1].clone())]
    );
    clean(&s, P1);
}

#[test]
fn r7599000_the_radiant_cost_groups_show_every_card_and_the_unexiled_stay_seen() {
    let mut s = board(
        "r7599000-melt-radiant",
        json!({ "hand": [{ "def": MELT, "radiant": true }] }),
        json!({ "hand": [BLANK, PAWN, BLANK] }),
    );
    let theirs = hand_ids(s.state(), P2);
    s.play(first_in_hand(&s, P1, MELT).as_str(), json!({}));
    assert_eq!(
        seen_in_view(&s, P1).len(),
        theirs.len(),
        "the open groups name every card"
    );
    s.answer(json!([PAWN_COST.to_string()]));
    assert_eq!(
        hand_ids(s.state(), P2),
        vec![theirs[0].clone(), theirs[2].clone()]
    );
    assert_eq!(
        seen_in_view(&s, P1),
        vec![(0, theirs[0].clone()), (1, theirs[2].clone())]
    );
    assert_eq!(seen_in_view(&s, P2), vec![]);
    clean(&s, P1);
}

#[test]
fn r7599000_soul_reads_cards_stay_seen_by_its_owner_alone_and_the_pick_reaches_no_view() {
    let mut first = board(
        "r7599000-soul-read",
        json!({ "hand": [SOUL_READ] }),
        json!({ "hand": [PAWN, BLANK] }),
    );
    let mut second = board(
        "r7599000-soul-read",
        json!({ "hand": [SOUL_READ] }),
        json!({ "hand": [PAWN, BLANK] }),
    );
    let theirs = hand_ids(first.state(), P2);
    for s in [&mut first, &mut second] {
        let trap = first_in_hand(s, P1, SOUL_READ);
        s.play(trap.as_str(), json!({ "zone": 1 }));
    }
    first.answer(json!([theirs[0].clone()]));
    second.answer(json!([theirs[1].clone()]));
    for s in [&first, &second] {
        assert_eq!(
            seen_in_view(s, P1),
            vec![(0, theirs[0].clone()), (1, theirs[1].clone())]
        );
        assert_eq!(
            serde_json::to_value(s.view(P2)).expect("a view"),
            serde_json::to_value(as_if_unseen(s, P2)).expect("a view"),
            "the opponent learns nothing"
        );
        clean(s, P1);
        clean(s, P2);
    }
    for viewer in [P1, P2] {
        assert_eq!(
            serde_json::to_value(first.view(viewer)).expect("a view"),
            serde_json::to_value(second.view(viewer)).expect("a view"),
            "no {viewer:?} view tells which card was picked"
        );
    }
}

#[test]
fn r7599000_ground_truth_leaves_the_cards_it_showed_seen_and_a_later_draw_unseen() {
    let mut s = board(
        "r7599000-ground-truth",
        json!({ "hand": [BLANK, BLANK], "field": [SPY] }),
        json!({ "hand": [PAWN, BLANK] }),
    );
    let theirs = hand_ids(s.state(), P2);
    assert!(
        matches!(s.view(P1).opponent.hand, HandView::Cards(_)),
        "the spy reveals the hand"
    );
    s.play(first_in_hand(&s, P1, BLANK).as_str(), json!({}));
    // The spy leaves the field.
    for slot in s.state_mut().players[P1].units.iter_mut() {
        if slot
            .as_ref()
            .is_some_and(|pile| pile.iter().any(|unit| unit.def_id == SPY))
        {
            *slot = None;
        }
    }
    assert_eq!(
        seen_in_view(&s, P1),
        vec![(0, theirs[0].clone()), (1, theirs[1].clone())],
        "what the spy showed stays seen"
    );
    s.end_turn();
    assert_eq!(s.hand(P2).len(), theirs.len() + 1, "p2 drew");
    s.play(first_in_hand(&s, P2, PAWN).as_str(), json!({}));
    assert_eq!(
        seen_in_view(&s, P1),
        vec![(0, theirs[1].clone())],
        "the draw made after the spy left is a card back"
    );
    clean(&s, P1);
}

#[test]
fn r7599000_a_seen_card_that_leaves_the_hand_any_way_is_unseen_when_it_comes_back() {
    let mut s = board(
        "r7599000-leaves",
        json!({ "hand": [LOOK, BLANK, BLANK] }),
        json!({ "hand": [PAWN, BLANK, BLANK, BLANK, BLANK] }),
    );
    let theirs = hand_ids(s.state(), P2);
    s.play(first_in_hand(&s, P1, LOOK).as_str(), json!({}));
    s.answer(json!([]));
    assert_eq!(seen_in_view(&s, P1).len(), theirs.len());
    let seen = |s: &Scenario, id: &str| {
        s.state().players[P2]
            .revealed_hand_cards
            .iter()
            .flatten()
            .any(|seen| seen == id)
    };

    // Discarded, then bounced back.
    move_card(&mut s, &theirs[1], OffFieldZone::Graveyard);
    assert!(!seen(&s, &theirs[1]));
    move_card(&mut s, &theirs[1], OffFieldZone::Hand);
    assert!(s.hand(P2).iter().any(|card| card.id == theirs[1]));
    assert!(!seen(&s, &theirs[1]), "back in the hand, it is a card back");
    // Shuffled into the deck.
    move_card(&mut s, &theirs[2], OffFieldZone::Library);
    assert!(!seen(&s, &theirs[2]));
    // Stolen: in p1's own hand it is p1's card, and none of p1's hand is seen.
    steal(&mut s, &theirs[3], P1);
    assert!(!seen(&s, &theirs[3]));
    assert_eq!(s.state().players[P1].revealed_hand_cards, None);
    // Played.
    s.end_turn();
    s.play(theirs[0].as_str(), json!({}));
    assert!(!seen(&s, &theirs[0]));
    assert_eq!(
        seen_in_view(&s, P1)
            .into_iter()
            .map(|(_, id)| id)
            .collect::<Vec<_>>(),
        vec![theirs[4].clone()]
    );
    // IA #48 Ego Death swaps the hands whole.
    run(&mut s, effects::swap_hands(json_as(json!({}))), P2);
    for player in [P1, P2] {
        assert_eq!(s.state().players[player].revealed_hand_cards, None);
        clean(&s, player);
    }
}

#[test]
fn r7599000_a_seen_card_shows_its_buff_and_cost_now_and_its_events_read() {
    let mut s = board(
        "r7599000-buff",
        json!({ "hand": [LOOK] }),
        json!({ "hand": [PAWN, PAWN] }),
    );
    let theirs = hand_ids(s.state(), P2);
    s.play(first_in_hand(&s, P1, LOOK).as_str(), json!({}));
    s.answer(json!([]));
    // The second PAWN leaves and comes back: unseen.
    move_card(&mut s, &theirs[1], OffFieldZone::Graveyard);
    move_card(&mut s, &theirs[1], OffFieldZone::Hand);
    for id in &theirs {
        let target = TargetSpec::Instance {
            instance_id: id.clone(),
        };
        run(
            &mut s,
            effects::buff(effects::BuffArgs {
                target: target.clone(),
                attack: Some(BUFF),
                health: Some(BUFF),
            }),
            P2,
        );
        run(
            &mut s,
            effects::set_cost_override(effects::SetCostOverrideArgs {
                target: Some(target),
                cost: NEW_COST,
                in_hand_only: None,
            }),
            P2,
        );
    }
    let view = s.view(P1);
    let shown = view.opponent.revealed_hand.clone().unwrap_or_default();
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].card.instance_id, theirs[0]);
    assert_eq!(shown[0].card.attack, Some(1 + BUFF));
    assert_eq!(shown[0].card.health, Some(1 + BUFF));
    assert_eq!(shown[0].card.cost, NEW_COST);
    let buffed: Vec<String> = view
        .events
        .iter()
        .filter_map(|event| match event {
            GameEvent::Buffed { instance_id, .. } => Some(instance_id.clone()),
            _ => None,
        })
        .collect();
    assert!(
        buffed.contains(&theirs[0]),
        "the seen card's buff reads: {buffed:?}"
    );
    assert!(
        !buffed.contains(&theirs[1]),
        "the unseen card's buff names no id: {buffed:?}"
    );
    clean(&s, P1);
}

#[test]
fn r7599000_a_seen_card_transformed_in_the_hand_stays_seen_as_its_new_card() {
    let mut s = board(
        "r7599000-transform",
        json!({ "hand": [LOOK] }),
        json!({ "hand": [BLANK, PAWN] }),
    );
    let theirs = hand_ids(s.state(), P2);
    s.play(first_in_hand(&s, P1, LOOK).as_str(), json!({}));
    s.answer(json!([]));
    run(
        &mut s,
        effects::transform(json_as(json!({ "instanceId": theirs[0], "defId": PAWN }))),
        P2,
    );
    let now = hand_ids(s.state(), P2);
    assert_ne!(now[0], theirs[0], "a Transform makes a new card");
    let view = s.view(P1);
    let shown: Vec<(i32, String, String)> = view
        .opponent
        .revealed_hand
        .unwrap_or_default()
        .into_iter()
        .map(|shown| (shown.index, shown.card.instance_id, shown.card.def_id))
        .collect();
    assert_eq!(
        shown,
        vec![
            (0, now[0].clone(), PAWN.to_string()),
            (1, theirs[1].clone(), PAWN.to_string())
        ]
    );
    clean(&s, P1);
}

#[test]
fn r7599000_r1141_the_marked_count_leaves_out_seen_cards() {
    let mut s = board(
        "r7599000-marked",
        json!({ "hand": [LOOK] }),
        json!({ "hand": [PAWN, PAWN] }),
    );
    let theirs = hand_ids(s.state(), P2);
    s.play(first_in_hand(&s, P1, LOOK).as_str(), json!({}));
    s.answer(json!([]));
    move_card(&mut s, &theirs[1], OffFieldZone::Graveyard);
    move_card(&mut s, &theirs[1], OffFieldZone::Hand);
    // Both carry a mark (R1140's hand watch, R437).
    run(
        &mut s,
        effects::delay(json_as(json!({
            "at": { "phase": "start", "player": "self" },
            "step": "pocket",
            "hook": "resume",
            "handWatch": theirs,
            "mark": { "mark": "steal", "color": "purple" },
        }))),
        P1,
    );
    assert_eq!(
        s.view(P1).opponent.hand_marked,
        Some(1),
        "only the unseen marked card counts"
    );
}

#[test]
fn r7599000_a_prompt_asked_off_turn_marks_nothing() {
    let mut s = board(
        "r7599000-off-turn",
        json!({ "hand": [] }),
        json!({ "hand": [PAWN, BLANK] }),
    );
    s.state_mut().active = P2;
    run(
        &mut s,
        effects::choose_from_hand(json_as(json!({
            "of": "enemy",
            "min": 0,
            "max": 0,
            "step": "look",
        }))),
        P1,
    );
    let pending = s.state().pending.clone().expect("the look is open");
    assert_eq!(pending.player_id, P1);
    assert_eq!(s.state().players[P2].revealed_hand_cards, None);
}

#[test]
fn r7599000_a_seen_mark_on_a_card_out_of_the_hand_is_an_i16_finding() {
    let mut s = board("r7599000-i16", json!({ "hand": [] }), json!({ "hand": [PAWN] }));
    let pawn = first_in_hand(&s, P2, PAWN);
    let state = s.state_mut();
    state.players[P2].revealed_hand_cards = Some(vec![pawn.clone()]);
    assert!(
        create_invariant_monitor(state)
            .after(&[], state)
            .iter()
            .all(|finding| !finding.starts_with("I16")),
        "a seen card in the hand is clean"
    );
    let mut card = find_instance(state, &pawn).cloned().expect("the pawn");
    remove_from_any_zone(state, &mut card);
    card.zone = Zone::Graveyard { player: P2 };
    state.players[P2].graveyard.push(card);
    state.players[P2].revealed_hand_cards = Some(vec![pawn.clone()]);
    let found: Vec<String> = create_invariant_monitor(state)
        .after(&[], state)
        .into_iter()
        .filter(|finding| finding.starts_with("I16"))
        .collect();
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].contains(&pawn) && found[0].contains("R7599000"),
        "{}",
        found[0]
    );
}

/// R7599000: every mark writer stores each id once, the marked first and the new after them in order, keeps an
/// unmarked side at `None`, and `remark` marks a card put back before it is in the hand (R4990000).
#[test]
fn r7599000_the_mark_writers_store_each_id_once_in_order_and_none_when_empty() {
    use jackioh_engine::revealed_hand::{mark_seen, remark, reveal_hand_now};
    let mut s = board(
        "r7599000-writers",
        json!({ "hand": [] }),
        json!({ "hand": [BLANK, PAWN, BLANK] }),
    );
    let ids = hand_ids(s.state(), P2);
    let state = s.state_mut();
    let lifted = state.players[P2].hand.remove(1);
    remark(state, P2, &ids[1]);
    state.players[P2].hand.insert(1, lifted);
    assert_eq!(state.players[P2].revealed_hand_cards, Some(vec![ids[1].clone()]));
    remark(state, P2, &ids[1]);
    assert_eq!(state.players[P2].revealed_hand_cards, Some(vec![ids[1].clone()]));
    reveal_hand_now(state, P2);
    assert_eq!(
        state.players[P2].revealed_hand_cards,
        Some(vec![ids[1].clone(), ids[0].clone(), ids[2].clone()])
    );
    reveal_hand_now(state, P1);
    assert_eq!(state.players[P1].revealed_hand_cards, None);
    state.players[P2].revealed_hand_cards = None;
    mark_seen(state, P1, []);
    mark_seen(state, P1, ["not-in-the-hand"]);
    assert_eq!(state.players[P2].revealed_hand_cards, None);
    mark_seen(
        state,
        P1,
        [
            ids[2].as_str(),
            ids[2].as_str(),
            "not-in-the-hand",
            ids[0].as_str(),
        ],
    );
    assert_eq!(
        state.players[P2].revealed_hand_cards,
        Some(vec![ids[2].clone(), ids[0].clone()])
    );
}
