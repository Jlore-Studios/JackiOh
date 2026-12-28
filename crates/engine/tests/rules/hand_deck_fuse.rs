//! Stinkyscape+ E8's hand, deck and fuse verbs (#3558) on the `hand_deck_fuse` fixture scripts, pinned before
//! a card uses them, so the engine never imports `crates/cards`; the cards' tests play the real scripts.

use jackioh_engine::config::DECK_CAST_ACTION_CAP;
use jackioh_engine::effects;
use jackioh_engine::hand_order::{MEET_MARK, MEET_MARK_COLOR};
use jackioh_engine::revealed_hand::hand_revealed_to;
use jackioh_engine::subsystems::fuse::fused_ingredients;
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::catalog::vanilla_deck;
use crate::rules::fixtures::hand_deck_fuse::*;
use crate::rules::fixtures::harness::{act, apply_now, hand_ids, hero_health, round_trip, run_as_p1};

fn board(p1: Value, p2: Value) -> Scenario {
    register_e8_fixtures();
    let mut s = scenario(json!({ "seed": "e8", "p1": p1, "p2": p2 }));
    for player in [P1, P2] {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s
}

fn hero_pick(player: PlayerId) -> Value {
    json!({ "pick": "hero", "player": player.as_str() })
}

fn instance_pick(id: &str) -> Value {
    json!({ "pick": "instance", "instanceId": id })
}

fn exile_count(state: &GameState, player: PlayerId) -> usize {
    state.players[player].exile.len()
}

/// R3558000: index 0 is the leftmost card; an add takes the named end.
#[test]
fn r3558000_hand_reads_and_adds_at_either_end() {
    let mut s = board(json!({ "hand": [ESSENCE, PAIR_L, PAIR_R] }), json!({}));
    let state = s.state();
    let ids = hand_ids(state, P1);
    assert_eq!(ids.len(), 3);
    assert_eq!(hand_index(state, &ids[1]), Some((P1, 1)));
    assert!(is_leftmost_in_hand(state, &ids[0]));
    assert!(!is_leftmost_in_hand(state, &ids[1]));
    assert!(hand_index(state, "c-nothing").is_none());

    apply_now(
        s.state_mut(),
        effects::add_to_hand(json_as(json!({ "defId": EXILER, "at": "left" }))),
    );
    apply_now(
        s.state_mut(),
        effects::add_to_hand(json_as(json!({ "defId": BOLT }))),
    );
    let ids = hand_ids(s.state(), P1);
    assert_eq!(ids.len(), 5);
    assert_eq!(s.card(&ids[0]).def_id, EXILER);
    assert_eq!(s.card(&ids[4]).def_id, BOLT);
    assert_eq!(s.card(&ids[1]).def_id, ESSENCE);
}

/// R3558001: the leftmost Essence lends its right neighbour Radiance and −1 cost.
#[test]
fn r3558001_leftmost_essence_lends_radiance_and_discount_until_it_moves() {
    let mut s = board(json!({ "hand": [ESSENCE, PAIR_L] }), json!({}));
    let lent = s.hand(P1)[1].id.clone();
    // The setup's settle synced the lends already.
    assert!(s.card(&lent).radiant);
    assert_eq!(
        s.state().radiance_lends.as_ref().map(|lends| lends.len()),
        Some(1)
    );
    assert_eq!(effective_cost(s.state(), s.card(&lent), Default::default()), 1);

    s.play(ESSENCE, json!({}));
    assert!(!s.card(&lent).radiant);
    assert_eq!(s.state().radiance_lends, None);
    assert!(s.events().iter().any(|event| matches!(
        event,
        GameEvent::Deradianted { instance_id, .. } if instance_id == &lent
    )));
    assert_eq!(effective_cost(s.state(), s.card(&lent), Default::default()), 2);
}

/// R3558001.
#[test]
fn r3558001_a_lent_card_played_stays_radiant() {
    let mut s = board(json!({ "hand": [ESSENCE, PAIR_L], "mana": 10 }), json!({}));
    let lent = s.hand(P1)[1].id.clone();
    assert!(s.card(&lent).radiant);
    s.play(&lent, json!({}));
    let field = s.unit(P1, 1).expect("the played unit");
    assert_eq!(field.id, lent);
    assert!(field.radiant);
    assert_eq!(s.state().radiance_lends, None);
    assert!(!s.events().iter().any(|event| matches!(
        event,
        GameEvent::Deradianted { instance_id, .. } if instance_id == &lent
    )));
}

/// R3558001: made Radiant on its own, a lent card is no longer lent.
#[test]
fn r3558001_make_radiant_keeps_a_lent_card_radiant() {
    let mut s = board(json!({ "hand": [ESSENCE, PAIR_L] }), json!({}));
    let lent = s.hand(P1)[1].id.clone();
    apply_now(
        s.state_mut(),
        effects::set_radiant(json_as(json!({ "instanceId": lent }))),
    );
    // The lend is forgotten, the face kept.
    assert!(s.card(&lent).radiant);
    assert_eq!(s.state().radiance_lends, None);
    s.play(ESSENCE, json!({}));
    assert!(s.card(&lent).radiant);
    assert!(!s.events().iter().any(|event| matches!(
        event,
        GameEvent::Deradianted { instance_id, .. } if instance_id == &lent
    )));
}

/// R3558002: a split pair meets once the middle leaves.
#[test]
fn r3558002_pair_meets_when_the_cards_between_leave_radiant_at_cost_0() {
    let mut s = board(json!({ "hand": [ESSENCE, SHIP], "mana": 10 }), json!({}));
    s.play(SHIP, json!({}));
    let ids = hand_ids(s.state(), P1);
    assert_eq!(ids.len(), 3);
    let left = ids[0].clone();
    let right = ids[2].clone();
    assert_eq!(s.card(&left).def_id, PAIR_L);
    assert_eq!(s.card(&right).def_id, PAIR_R);
    // Not adjacent yet: the meet waits.
    assert!(!s.card(&left).radiant);
    assert!(!s.card(&right).radiant);

    // Essence leaves: the pair is adjacent and meets at once.
    s.play(ESSENCE, json!({}));
    for id in [&left, &right] {
        assert!(s.card(id).radiant, "{id} met Radiant");
        assert_eq!(s.card(id).cost_override, Some(0));
        assert_eq!(effective_cost(s.state(), s.card(id), Default::default()), 0);
    }
    assert_eq!(s.state().hand_meets, None);
    assert_eq!(
        s.events()
            .iter()
            .filter(|event| matches!(event, GameEvent::RadiantSet { .. }))
            .count(),
        2
    );
}

/// R3558002.
#[test]
fn r3558002_pair_added_to_an_empty_hand_meets_at_once() {
    let mut s = board(json!({ "hand": [SHIP] }), json!({}));
    s.play(SHIP, json!({}));
    let ids = hand_ids(s.state(), P1);
    assert_eq!(ids.len(), 2);
    for id in &ids {
        assert!(s.card(id).radiant, "{id} met at once");
        assert_eq!(s.card(id).cost_override, Some(0));
    }
    assert_eq!(s.state().hand_meets, None);
}

/// R3558002.
#[test]
fn r3558002_leaving_the_hand_ends_the_meeting_and_only_the_owner_sees_the_mark() {
    let mut s = board(json!({ "hand": [ESSENCE, SHIP], "mana": 10 }), json!({}));
    s.play(SHIP, json!({}));
    let ids = hand_ids(s.state(), P1);
    let (left, mid, right) = (ids[0].clone(), ids[1].clone(), ids[2].clone());
    assert_eq!(s.card(&mid).def_id, ESSENCE);
    // The owner's view marks both waiting cards; the opponent reads no marked count.
    let marks_of = |view: PlayerView, id: &str| -> Vec<CardMark> {
        match view.you.hand {
            HandView::Cards(cards) => cards
                .into_iter()
                .find(|card| card.instance_id == id)
                .and_then(|card| card.marks)
                .unwrap_or_default(),
            HandView::Count { .. } => Vec::new(),
        }
    };
    let owner_marks = marks_of(s.view(P1), &left);
    assert!(owner_marks.iter().any(|mark| mark.mark == "meet"));
    assert!(owner_marks.iter().any(|mark| mark.color == "gold"));
    assert_eq!(s.view(P2).opponent.hand_marked, None);

    // The left card leaves: the meet ends unmet, at no meeting price. Essence, leftmost again, lends the
    // right card Radiance: a lend, not a meeting.
    s.play(&left, json!({}));
    assert_eq!(s.state().hand_meets, None);
    assert_eq!(s.card(&right).cost_override, None);
    assert!(s.card(&right).radiant);
    assert!(!s.card(&left).radiant);
}

/// `id`'s marks while `hand` lists its cards; `None` for a count or a missing card.
fn listed_marks(hand: &HandView, id: &str) -> Option<Vec<CardMark>> {
    match hand {
        HandView::Cards(cards) => cards
            .iter()
            .find(|card| card.instance_id == id)
            .map(|card| card.marks.clone().unwrap_or_default()),
        HandView::Count { .. } => None,
    }
}

/// Whether `marks` hold R3558002's gold meet mark.
fn wears_meet(marks: &[CardMark]) -> bool {
    marks
        .iter()
        .any(|mark| mark.mark == MEET_MARK && mark.color == MEET_MARK_COLOR)
}

/// R3558002, R4592003: a hand the opponent reads, through Ground Truth or once the game ends, lists its
/// cards without the meet mark; its owner's own view still marks the waiting pair gold.
#[test]
fn r3558002_a_hand_the_opponent_reads_shows_no_meet_mark() {
    let mut s = board(
        json!({ "hand": [ESSENCE, SHIP], "mana": 10 }),
        json!({ "hand": [BOLT], "field": [GROUND_TRUTH] }),
    );
    s.play(SHIP, json!({}));
    // P2 waits on a pair of its own, for P1 to read once the game ends (`apply_now`'s controller is P1).
    apply_now(
        s.state_mut(),
        effects::add_meeting_pair(json_as(
            json!({ "left": PAIR_L, "right": PAIR_R, "player": "enemy" }),
        )),
    );
    let p1_hand = hand_ids(s.state(), P1);
    let p2_hand = hand_ids(s.state(), P2);
    assert_eq!(p1_hand.len(), 3);
    assert_eq!(p2_hand.len(), 3);
    assert_eq!(
        s.state().hand_meets.as_ref().map(Vec::len),
        Some(2),
        "both pairs wait"
    );

    // Ground Truth lists P1's hand to P2 in full, the pair unmarked; P1 still sees its pair gold.
    assert!(hand_revealed_to(s.state(), P1, P2));
    let read = s.view(P2).opponent.hand;
    let HandView::Cards(cards) = &read else {
        panic!("Ground Truth lists P1's hand to P2");
    };
    let shown: Vec<&str> = cards.iter().map(|card| card.def_id.as_str()).collect();
    assert_eq!(shown, [PAIR_L, ESSENCE, PAIR_R]);
    for id in &p1_hand {
        let marks = listed_marks(&read, id).expect("listed");
        assert!(!wears_meet(&marks), "{id}: no meet mark in the opponent's read");
    }
    let own = s.view(P1).you.hand;
    for id in [&p1_hand[0], &p1_hand[2]] {
        assert!(
            wears_meet(&listed_marks(&own, id).expect("P1 reads its own hand")),
            "{id}"
        );
    }

    // Ground Truth gone, P1's hand is a count again.
    assert_eq!(
        s.unit(P2, 1).map(|unit| unit.def_id),
        Some(GROUND_TRUTH.to_string())
    );
    s.state_mut().players[P2].units[0] = None;
    assert!(!hand_revealed_to(s.state(), P1, P2));
    assert!(matches!(s.view(P2).opponent.hand, HandView::Count { count: 3 }));

    // Once the game ends both hands are listed to both seats, neither with the mark; each owner keeps its own.
    s.state_mut().result = Some(GameResult {
        winner: Winner::P1,
        reason: GameOverReason::HeroDeath,
    });
    for (viewer, owner, ids) in [(P2, P1, &p1_hand), (P1, P2, &p2_hand)] {
        let read = s.view(viewer).opponent.hand;
        for id in ids {
            let marks = listed_marks(&read, id).expect("a finished game lists both hands");
            assert!(!wears_meet(&marks), "{id}: no meet mark for {}", viewer.as_str());
        }
        let own = s.view(owner).you.hand;
        for id in [&ids[0], &ids[2]] {
            assert!(wears_meet(&listed_marks(&own, id).expect("own hand")), "{id}");
        }
    }
}

/// R3558003: a Smoothie is filled on arrival, its instance and cost kept.
#[test]
fn r3558003_smoothie_holds_two_fruits_keeps_instance_and_cost_and_asks_both_targets() {
    let mut s = board(json!({ "mana": 10 }), json!({ "field": [PAIR_L] }));
    let target = s.unit_at(P2, 1).id.clone();
    apply_now(
        s.state_mut(),
        effects::add_to_hand(json_as(json!({ "defId": SMOOTHIE }))),
    );
    let smoothie = hand_ids(s.state(), P1);
    assert_eq!(smoothie.len(), 1);
    let id = smoothie[0].clone();
    let ingredients = fused_ingredients(s.state(), &s.card(&id).def_id).expect("a filled Smoothie");
    assert_eq!(ingredients.len(), 3);
    assert!(ingredients.contains(&SMOOTHIE.to_string()));
    let fruits: Vec<&String> = ingredients.iter().filter(|def| *def != SMOOTHIE).collect();
    assert_eq!(fruits.len(), 2);
    for fruit in &fruits {
        let def = def_of(Some(s.state()), fruit);
        assert!(def.tags.contains(&Tag::Fruit));
        assert_eq!(def.type_, CardType::Spell);
    }
    assert_eq!(effective_cost(s.state(), s.card(&id), Default::default()), 3);

    // Each Fruit asks its own target: hero and unit each take 1.
    let before = hero_health(s.state(), P2);
    s.play(&id, json!({ "targets": [hero_pick(P2), instance_pick(&target)] }));
    assert_eq!(hero_health(s.state(), P2), before - 1);
    assert!(
        find_instance(s.state(), &target).is_none_or(|unit| !matches!(unit.zone, Zone::Field { .. })),
        "the unit took the other 1: {:?}",
        find_instance(s.state(), &target).map(|unit| (&unit.zone, unit.damage))
    );
}

/// R3558003: no second fill.
#[test]
fn r3558003_a_filled_smoothie_is_not_filled_again() {
    let mut s = board(json!({}), json!({}));
    apply_now(
        s.state_mut(),
        effects::add_to_hand(json_as(json!({ "defId": SMOOTHIE }))),
    );
    let id = hand_ids(s.state(), P1)[0].clone();
    let filled = s.card(&id).def_id.clone();
    assert!(fused_ingredients(s.state(), &filled).is_some());
    apply_now(
        s.state_mut(),
        effects::fuse_random_into(json_as(json!({
            "into": { "target": { "of": "instance", "instanceId": id } },
            "query": { "tags": ["Fruit"], "type": "Spell" },
            "count": 2,
            "unfusedOnly": true,
        }))),
    );
    assert_eq!(s.card(&id).def_id, filled);
}

/// R3558004: Droat's fuse; 2 is the fusion's cost in hand.
#[test]
fn r3558004_fuses_until_printed_costs_reach_5_and_costs_2() {
    let mut s = board(json!({ "hand": [DROAT], "mana": 10 }), json!({}));
    s.play(DROAT, json!({}));
    let fused = s
        .hand(P1)
        .into_iter()
        .find(|card| card.def_id != DROAT)
        .expect("the fused card");
    let ingredients = fused_ingredients(s.state(), &fused.def_id).expect("a fusion");
    assert!(ingredients.len() >= FUSE_MIN_INGREDIENTS);
    let costs: Vec<i32> = ingredients
        .iter()
        .map(|def| query_cost(def_of(Some(s.state()), def)))
        .collect();
    let sum: i32 = costs.iter().sum();
    assert!(sum >= FRUIT_COST_CAP, "printed costs reach 5: {costs:?}");
    assert!(
        sum - costs.last().copied().unwrap_or(0) < FRUIT_COST_CAP,
        "below 5 without the last pick: {costs:?}"
    );
    assert_eq!(fused.cost_override, Some(2));
    assert_eq!(effective_cost(s.state(), &fused, Default::default()), 2);
}

/// R3558004: 0-cost cards never reach the cost, so the fuse stops at the cards cap.
#[test]
fn r3558004_a_0_cost_pool_stops_at_fused_cards_cap() {
    let mut s = board(json!({}), json!({}));
    apply_now(
        s.state_mut(),
        effects::fuse_generated(json_as(json!({
            "query": { "defId": [ZERO_FRUIT] },
            "untilCost": FRUIT_COST_CAP,
            "toHand": "self",
        }))),
    );
    let fused = s.hand(P1).first().cloned().expect("the fused card");
    let ingredients = fused_ingredients(s.state(), &fused.def_id).expect("a fusion of 0-cost cards");
    assert_eq!(ingredients.len(), FUSED_CARDS_CAP);
}

/// R3558005: the fermented card fuses in a different Grape at its controller's End of Turn.
#[test]
fn r3558005_end_of_turn_fuses_a_different_grape_never_itself_or_apple() {
    let mut s = board(json!({ "hand": [FERMENTED] }), json!({}));
    let id = s.hand(P1)[0].id.clone();
    s.end_turn();
    let ingredients = fused_ingredients(s.state(), &s.card(&id).def_id).expect("a fused Grape");
    assert_eq!(ingredients.len(), 2);
    assert!(ingredients.contains(&FERMENTED.to_string()));
    let other = ingredients
        .iter()
        .find(|def| *def != FERMENTED)
        .cloned()
        .unwrap()
        .clone();
    assert!(
        [RED_GRAPE, GREEN_GRAPE].contains(&other.as_str()),
        "a different Grape, never itself or the Apple: {other}"
    );
}

/// R3558005: then the other Grape, then nothing.
#[test]
fn r3558005_next_end_of_turn_fuses_the_other_then_none() {
    let mut s = board(json!({ "hand": [FERMENTED] }), json!({}));
    let id = s.hand(P1)[0].id.clone();
    s.end_turn();
    let after_first = s.card(&id).def_id.clone();
    let first = fused_ingredients(s.state(), &after_first).expect("first fuse");
    let first_other = first
        .iter()
        .find(|def| def.as_str() != FERMENTED)
        .cloned()
        .unwrap();
    s.end_turn();
    s.end_turn();
    let after_second = s.card(&id).def_id.clone();
    assert_ne!(after_second, after_first, "the definition moved on");
    let second = fused_ingredients(s.state(), &after_second).expect("second fuse");
    let second_other = second
        .iter()
        .find(|def| def.as_str() != FERMENTED && def.as_str() != first_other)
        .cloned();
    assert!(
        second_other.is_some_and(|other| [RED_GRAPE, GREEN_GRAPE].contains(&other.as_str())),
        "the other Grape: {second:?}"
    );
    let done = after_second;
    s.end_turn();
    s.end_turn();
    assert_eq!(s.card(&id).def_id, done, "the pool is empty: nothing more fuses");
}

#[test]
fn r3558005_opponents_end_of_turn_fuses_nothing() {
    let mut s = board(json!({ "hand": [FERMENTED] }), json!({}));
    let id = s.hand(P1)[0].id.clone();
    s.end_turn();
    let fused = s.card(&id).def_id.clone();
    // The opponent's End of Turn: nothing fuses.
    s.end_turn();
    assert_eq!(s.card(&id).def_id, fused);
}

/// R3558006.
#[test]
fn r3558006_two_bottom_starters_end_last_in_either_order_across_seeds() {
    register_e8_fixtures();
    let mut orders: Vec<(String, String)> = Vec::new();
    for seed in 0..40 {
        let seed_text = format!("e8-bottom-{seed}");
        let mut p1: Vec<String> = vanilla_deck(DECK_SIZE, 1);
        p1[0] = BOTTOM_A.to_string();
        p1[1] = BOTTOM_B.to_string();
        let state = begin_game(&create_game(&CreateGameOptions {
            seed: seed_text,
            decks: (p1, vanilla_deck(DECK_SIZE, 21)),
            ..CreateGameOptions::default()
        }))
        .state;
        // P1 returns its whole hand; P2 keeps everything.
        let kept: Vec<String> = Vec::new();
        let after_p1 = act(
            &state,
            json!({ "type": "mulligan", "keep": kept, "playerId": P1 }),
        );
        let p2_hand = hand_ids(&after_p1, P2);
        let done = act(
            &after_p1,
            json!({ "type": "mulligan", "keep": p2_hand, "playerId": P2 }),
        );
        let library = &done.players[P1].library;
        let tail: Vec<String> = library
            .iter()
            .rev()
            .take(2)
            .map(|card| card.def_id.clone())
            .collect();
        assert!(
            tail.contains(&BOTTOM_A.to_string()) && tail.contains(&BOTTOM_B.to_string()),
            "the pair ends last: {tail:?}"
        );
        orders.push((tail[0].clone(), tail[1].clone()));
    }
    assert!(
        orders.contains(&(BOTTOM_A.to_string(), BOTTOM_B.to_string())),
        "A-then-B occurs"
    );
    assert!(
        orders.contains(&(BOTTOM_B.to_string(), BOTTOM_A.to_string())),
        "B-then-A occurs"
    );
}

/// R3558006: every card dealt, none lost.
#[test]
fn r3558006_no_bottom_starter_deals_as_before() {
    register_e8_fixtures();
    for seed in ["e8-plain-a", "e8-plain-b", "e8-plain-c"] {
        let deck = vanilla_deck(DECK_SIZE, 1);
        let state = begin_game(&create_game(&CreateGameOptions {
            seed: seed.to_string(),
            decks: (deck.clone(), vanilla_deck(DECK_SIZE, 21)),
            ..CreateGameOptions::default()
        }))
        .state;
        let p2_hand = hand_ids(&state, P2);
        let after_p1 = act(
            &state,
            json!({ "type": "mulligan", "keep": hand_ids(&state, P1), "playerId": P1 }),
        );
        let done = act(
            &after_p1,
            json!({ "type": "mulligan", "keep": p2_hand, "playerId": P2 }),
        );
        let mut dealt: Vec<String> = done.players[P1]
            .hand
            .iter()
            .chain(done.players[P1].library.iter())
            .map(|card| card.def_id.clone())
            .collect();
        let mut want = deck.clone();
        dealt.sort();
        want.sort();
        assert_eq!(dealt, want, "no card lost or doubled");
        // The opening draw, then turn 1's draw (§2.1 step 5, R10).
        assert_eq!(done.players[P1].hand.len() as i32, OPENING_DRAW[0] + 1);
    }
}

fn animosity_board() -> Scenario {
    board(
        json!({
            "hand": [EXILER, EXILER, EXILER, EXILER, EXILER],
            "graveyard": [BOTTOM_A, BOTTOM_A, BOTTOM_A, BOTTOM_A, BOTTOM_A],
            "library": [ANIMOSITY_FX, BOLT, BOLT],
            "mana": 10,
        }),
        json!({}),
    )
}

fn exile_one() -> Effect {
    effects::exile_random_from(json_as(json!({
        "player": "self",
        "from": "graveyard",
        "count": 1,
    })))
}

fn play_exiler(s: &mut Scenario) {
    let id = s.hand(P1)[0].id.clone();
    s.play(&id, json!({}));
}

/// R3558007: Animosity, deep in the deck: 2 to the enemy hero, once, then the graveyard.
#[test]
fn r3558007_fifth_exiled_card_casts_it_from_deep_in_the_deck() {
    let mut s = animosity_board();
    let before = hero_health(s.state(), P2);
    for _ in 0..4 {
        play_exiler(&mut s);
    }
    assert_eq!(exile_count(s.state(), P1), 4);
    assert_eq!(hero_health(s.state(), P2), before, "four exiled cast nothing");
    assert!(
        s.pile(P1, "library")
            .iter()
            .any(|card| card.def_id == ANIMOSITY_FX)
    );

    play_exiler(&mut s);
    assert_eq!(exile_count(s.state(), P1), 5);
    assert_eq!(hero_health(s.state(), P2), before - 2, "the fifth casts it");
    assert!(
        s.pile(P1, "graveyard")
            .iter()
            .any(|card| card.def_id == ANIMOSITY_FX)
    );
    assert!(
        !s.pile(P1, "library")
            .iter()
            .any(|card| card.def_id == ANIMOSITY_FX)
    );
    assert_eq!(
        s.events()
            .iter()
            .filter(|event| matches!(event, GameEvent::Damage { .. }))
            .count(),
        1,
        "cast once"
    );
}

/// R3920001: a deck cast is a cast, not a play, like a cast on draw (R2179002): no play count takes it, and
/// its `cardPlayed` and `cardResolved` carry `onDraw` (handicapped fuzz seed 4517).
#[test]
fn r3920001_a_deck_cast_is_no_play() {
    let mut s = animosity_board();
    for _ in 0..4 {
        play_exiler(&mut s);
    }
    assert_eq!(s.state().players[P1].turn_log.cards_played, 4);
    play_exiler(&mut s);
    assert!(
        s.pile(P1, "graveyard")
            .iter()
            .any(|card| card.def_id == ANIMOSITY_FX),
        "the fifth exile casts it"
    );
    assert_eq!(
        s.state().players[P1].turn_log.cards_played,
        5,
        "the five Exilers alone are plays"
    );
    let played: Vec<Option<bool>> = collect_events!(
        s.events(),
        GameEvent::CardPlayed { def_id, on_draw, .. } if def_id == ANIMOSITY_FX => *on_draw,
    );
    assert_eq!(played, vec![Some(true)]);
    let resolved: Vec<Option<bool>> = collect_events!(
        s.events(),
        GameEvent::CardResolved { def_id, on_draw, .. } if def_id == ANIMOSITY_FX => *on_draw,
    );
    assert_eq!(resolved, vec![Some(true)]);
}

/// R3558007: a self-replenishing deck cast stops at `DECK_CAST_ACTION_CAP` in one action.
#[test]
fn r3558007_a_deck_cast_loop_stops_at_the_cap() {
    let mut s = board(
        json!({
            "hand": [EXILER, EXILER, EXILER, EXILER, EXILER],
            "graveyard": [BOTTOM_A, BOTTOM_A, BOTTOM_A, BOTTOM_A, BOTTOM_A],
            "library": [DECK_LOOP],
            "mana": 10,
        }),
        json!({}),
    );
    let before = hero_health(s.state(), P2);
    for _ in 0..4 {
        play_exiler(&mut s);
    }
    assert_eq!(exile_count(s.state(), P1), 4);
    assert!(
        !s.events().iter().any(|event| matches!(
            event,
            GameEvent::CardPlayed { def_id, .. } if def_id == DECK_LOOP
        )),
        "four exiled cast nothing"
    );

    play_exiler(&mut s);
    assert_eq!(exile_count(s.state(), P1), 5);
    let looped: Vec<Option<bool>> = collect_events!(
        s.events(),
        GameEvent::CardPlayed { def_id, on_draw, .. } if def_id == DECK_LOOP => *on_draw,
    );
    assert_eq!(
        looped.len(),
        DECK_CAST_ACTION_CAP as usize,
        "the loop casts up to the cap, no further"
    );
    assert!(
        looped.iter().all(|on_draw| *on_draw == Some(true)),
        "every deck cast is a cast, not a play (R3920001)"
    );
    assert_eq!(
        s.state().players[P1].turn_log.cards_played,
        5,
        "the five Exilers alone are plays"
    );
    assert_eq!(
        s.pile(P1, "graveyard")
            .iter()
            .filter(|card| card.def_id == DECK_LOOP)
            .count(),
        DECK_CAST_ACTION_CAP as usize,
        "each cast rests in the graveyard"
    );
    assert_eq!(
        s.pile(P1, "library")
            .iter()
            .filter(|card| card.def_id == DECK_LOOP)
            .count(),
        1,
        "one fresh copy waits for the next action"
    );
    assert_eq!(hero_health(s.state(), P2), before, "the loop deals no damage");
    assert!(s.state().trigger_queue.is_empty(), "nothing left queued");
    assert!(s.state().pending.is_none(), "no prompt owed");
}

/// R3558007.
#[test]
fn r3558007_four_exiled_cast_nothing() {
    let mut s = animosity_board();
    let before = hero_health(s.state(), P2);
    for _ in 0..4 {
        play_exiler(&mut s);
    }
    assert_eq!(exile_count(s.state(), P1), 4);
    assert_eq!(hero_health(s.state(), P2), before);
    assert!(
        s.pile(P1, "library")
            .iter()
            .any(|card| card.def_id == ANIMOSITY_FX)
    );
}

/// R3558007: a JSON round trip between exiles gives the same fifth cast.
#[test]
fn r3558007_round_trip_casts_the_same() {
    let mut s = animosity_board();
    let before = hero_health(s.state(), P2);
    for _ in 0..4 {
        run_as_p1(s.state_mut(), exile_one());
    }
    assert_eq!(exile_count(s.state(), P1), 4);
    let revived = round_trip(s.state());
    assert_eq!(revived, *s.state());
    *s.state_mut() = revived;
    play_exiler(&mut s);
    assert_eq!(exile_count(s.state(), P1), 5);
    assert_eq!(hero_health(s.state(), P2), before - 2);
    assert!(
        s.pile(P1, "graveyard")
            .iter()
            .any(|card| card.def_id == ANIMOSITY_FX)
    );
}

/// R3558008: one card cast N times, each asking its own target.
#[test]
fn r3558008_each_cast_asks_its_own_target_first_resolving_before_the_second_asks() {
    let mut s = board(
        json!({ "hand": [TWICE], "mana": 10 }),
        json!({ "field": [PAIR_L, PAIR_R] }),
    );
    let p2_before = hero_health(s.state(), P2);
    s.play(TWICE, json!({}));
    assert!(s.state().pending.is_some(), "the first cast asks");
    s.answer(json!([hero_pick(P2)]));
    // The first resolved before the second asks.
    assert_eq!(hero_health(s.state(), P2), p2_before - 1);
    assert!(s.state().pending.is_some(), "the second cast asks");
    let target = s.unit_at(P2, 1).id.clone();
    s.answer(json!([instance_pick(&target)]));
    assert!(s.state().pending.is_none(), "nothing left to ask");
    assert!(s.unit(P2, 1).is_none(), "the unit took the second 1");
    assert_eq!(hero_health(s.state(), P2), p2_before - 1);
}

// R671 (Classic #55 Book of Wildfire): in hand, the Book becomes another at its controller's end of turn, not
// the opponent's, and goes on swapping.
mod r671_a_book_swaps_in_hand_at_its_controllers_end_of_turn {
    use super::*;
    use jackioh_engine::effects::transform::book_swap_source_of;

    const WILDFIRE: &str = "bs-wildfire";
    const BOOK_A: &str = "bs-book-a";
    const BOOK_B: &str = "bs-book-b";

    fn book(index: u32, id: &str) -> CardDef {
        json_as(json!({
            "id": id,
            "index": index.to_string(),
            "name": format!("{id} (book swap fixture)"),
            "set": "Core",
            "type": "Spell",
            "tags": ["Book"],
            "rarity": "Common",
            "token": false,
            "cost": 1,
            "base": { "keywords": [], "text": id },
            "radiant": { "keywords": [], "text": id },
        }))
    }

    /// The e8 catalog with three Books, the first printing the swap's hand trigger.
    fn board() -> Scenario {
        register_e8_fixtures();
        let mut catalog: CardDefs = registered_catalog().clone();
        for def in [book(36710, WILDFIRE), book(36711, BOOK_A), book(36712, BOOK_B)] {
            catalog.insert(def.id.clone(), def);
        }
        register_catalog(catalog);
        let swap = Script {
            hand_triggers: vec![book_swap_trigger()],
            ..Script::default()
        };
        let mut scripts = registered_scripts().clone();
        scripts.insert(
            WILDFIRE.to_string(),
            CardScripts {
                base: swap.clone(),
                radiant: swap,
            },
        );
        // Each other Book prints its own hand trigger, which the granted swap joins (R671).
        let own = Script {
            hand_triggers: vec![TriggerDef::new(
                "bs-own",
                &[GameEventType::TurnEnded],
                |_ctx, _event| vec![],
            )],
            ..Script::default()
        };
        for id in [BOOK_A, BOOK_B] {
            scripts.insert(
                id.to_string(),
                CardScripts {
                    base: own.clone(),
                    radiant: own.clone(),
                },
            );
        }
        register_scripts(scripts);
        let mut s = scenario(json!({ "seed": "book-swap", "p1": { "hand": [WILDFIRE] }, "p2": {} }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    /// The Book the swap started on: Wildfire, or the Book carrying Wildfire's swap.
    fn the_book(s: &Scenario) -> String {
        s.hand(P1)
            .iter()
            .find(|card| card.def_id == WILDFIRE || book_swap_source_of(card).as_deref() == Some(WILDFIRE))
            .map(|card| card.def_id.clone())
            .expect("the swapping Book is in p1's hand")
    }

    #[test]
    fn r671_it_swaps_at_its_controllers_end_of_turn_never_at_the_opponents() {
        let mut s = board();
        assert_eq!(the_book(&s), WILDFIRE);
        s.end_turn();
        let first = the_book(&s);
        assert_ne!(first, WILDFIRE, "a different Book at p1's end of turn");
        s.end_turn();
        assert_eq!(the_book(&s), first, "nothing at p2's end of turn");
        s.end_turn();
        let second = the_book(&s);
        assert!(
            second != first && second != WILDFIRE,
            "a different Book again: {second}"
        );
    }

    #[test]
    fn r9455000_a_fused_book_never_becomes_the_book_it_is() {
        for n in 0..12 {
            let mut s = board();
            s.state_mut().seed = format!("fused-book-{n}");
            let fused = s.fuse_in(WILDFIRE, BOOK_A).def_id;
            assert_ne!(fused, WILDFIRE);
            s.end_turn();
            let first = s.hand(P1)[0].clone();
            assert!(
                [BOOK_A, BOOK_B].contains(&first.def_id.as_str()),
                "{}",
                first.def_id
            );
            s.end_turn();
            let other = if first.def_id == BOOK_A { BOOK_B } else { BOOK_A };
            assert_ne!(s.fuse_in(first.id.as_str(), other).def_id, first.def_id);
            s.end_turn();
            assert_eq!(
                s.hand(P1)[0].def_id,
                other,
                "neither {} nor Wildfire",
                first.def_id
            );
        }
    }
}

/// R5560000: `simplest` narrows a random fuse's pool to its simplest level.
mod r5560000_random_fuses_draw_the_simplest_cards {
    use std::collections::BTreeSet;

    use super::*;

    const DRAWS: usize = 16;

    const FRUITS: [&str; 4] = [RED_GRAPE, GREEN_GRAPE, APPLE, ZERO_FRUIT];

    /// Each list's cards on its level; an unlisted card has none. After `board`.
    fn levels(simple: &[&str], standard: &[&str], involved: &[&str]) {
        let at = |ids: &[&str], lines: usize| -> Vec<(String, usize)> {
            ids.iter().map(|id| (id.to_string(), lines)).collect()
        };
        let mut lines = at(simple, SIMPLE_LEVEL_CODE_LINES);
        lines.extend(at(standard, SIMPLE_LEVEL_CODE_LINES + 1));
        lines.extend(at(involved, STANDARD_LEVEL_CODE_LINES + 1));
        register_code_lines(lines.iter().map(|(id, count)| (id.as_str(), *count)).collect());
    }

    /// The ingredients of the card `fuseGenerated` adds, taken back out of the hand.
    fn generate(s: &mut Scenario, args: Value) -> Option<Vec<String>> {
        let before = hand_ids(s.state(), P1);
        apply_now(s.state_mut(), effects::fuse_generated(json_as(args)));
        let made = s.hand(P1).into_iter().find(|card| !before.contains(&card.id))?;
        s.state_mut().players[P1].hand.retain(|card| card.id != made.id);
        fused_ingredients(s.state(), &made.def_id)
    }

    fn picks(s: &mut Scenario, args: Value) -> Vec<Vec<String>> {
        (0..DRAWS)
            .map(|_| generate(s, args.clone()).expect("a fusion"))
            .collect()
    }

    #[test]
    fn r5560000_a_pool_of_simple_and_standard_cards_draws_only_simple() {
        let mut s = board(json!({}), json!({}));
        levels(&[RED_GRAPE, GREEN_GRAPE], &[APPLE, ZERO_FRUIT], &[]);
        let args = json!({ "count": 2, "query": { "defId": FRUITS }, "simplest": true });
        for fused in picks(&mut s, args) {
            assert_eq!(fused.len(), 2, "{fused:?}");
            assert!(
                fused
                    .iter()
                    .all(|pick| [RED_GRAPE, GREEN_GRAPE].contains(&pick.as_str())),
                "only the Simple cards: {fused:?}"
            );
        }
    }

    #[test]
    fn r5560000_a_pool_with_no_simple_card_draws_standard_and_a_card_with_no_level_never() {
        let mut s = board(json!({}), json!({}));
        levels(&[], &[GREEN_GRAPE, APPLE], &[ZERO_FRUIT]);
        let args = json!({ "count": 2, "query": { "defId": FRUITS }, "simplest": true });
        let mut seen: BTreeSet<String> = BTreeSet::new();
        for fused in picks(&mut s, args) {
            assert!(
                fused
                    .iter()
                    .all(|pick| [GREEN_GRAPE, APPLE].contains(&pick.as_str())),
                "the Standard cards, the lowest level held: {fused:?}"
            );
            seen.extend(fused);
        }
        assert_eq!(seen.len(), 2, "{seen:?}");
    }

    #[test]
    fn r5560000_an_empty_pool_fuses_nothing_and_draws_nothing_r142() {
        let mut s = board(json!({ "hand": [APPLE] }), json!({}));
        levels(&[RED_GRAPE], &[APPLE], &[]);
        let levelless = json!({ "defId": [BOTTOM_A, BOTTOM_B] });
        let held = hand_ids(s.state(), P1)[0].clone();
        let cursor = s.state().rng_cursor;
        for args in [
            json!({ "count": 2, "query": levelless, "simplest": true }),
            json!({ "untilCost": FRUIT_COST_CAP, "query": levelless, "simplest": true }),
        ] {
            assert_eq!(generate(&mut s, args.clone()), None, "{args}");
        }
        apply_now(
            s.state_mut(),
            effects::fuse_random_into(json_as(json!({
                "into": { "target": { "of": "instance", "instanceId": held } },
                "query": levelless,
                "simplest": true,
            }))),
        );
        assert_eq!(s.card(&held).def_id, APPLE, "nothing fused into the held card");
        assert_eq!(s.state().rng_cursor, cursor, "and nothing was drawn");
        let pools = json!({
            "count": 2,
            "pools": [{ "defId": [RED_GRAPE] }, levelless],
            "simplest": true,
        });
        assert_eq!(generate(&mut s, pools), None);
    }

    #[test]
    fn r5560000_without_simplest_the_whole_pool_draws_as_before() {
        let mut s = board(json!({}), json!({}));
        levels(&[RED_GRAPE], &[GREEN_GRAPE, APPLE, ZERO_FRUIT], &[]);
        let args = json!({ "count": 3, "query": { "defId": FRUITS } });
        let mut absent = s.state().clone();
        let mut off = s.state().clone();
        apply_now(&mut absent, effects::fuse_generated(json_as(args.clone())));
        let mut set_off = args.clone();
        set_off["simplest"] = json!(false);
        apply_now(&mut off, effects::fuse_generated(json_as(set_off)));
        assert_eq!(
            hash_state(&absent),
            hash_state(&off),
            "`false` is the flag absent"
        );
        let seen: BTreeSet<String> = picks(&mut s, args.clone()).into_iter().flatten().collect();
        assert!(
            seen.iter().any(|pick| pick != RED_GRAPE),
            "the whole pool: {seen:?}"
        );
        register_code_lines(Vec::new());
        assert!(generate(&mut s, args).is_some());
    }

    #[test]
    fn r5560000_each_pools_entry_narrows_on_its_own() {
        let mut s = board(json!({}), json!({}));
        levels(&[RED_GRAPE], &[APPLE, GREEN_GRAPE], &[ZERO_FRUIT]);
        let args = json!({
            "count": 2,
            "pools": [{ "defId": [RED_GRAPE, APPLE] }, { "defId": [GREEN_GRAPE, ZERO_FRUIT] }],
            "simplest": true,
        });
        for fused in picks(&mut s, args) {
            let fused: BTreeSet<&str> = fused.iter().map(String::as_str).collect();
            assert_eq!(
                fused,
                BTreeSet::from([RED_GRAPE, GREEN_GRAPE]),
                "the first pool's Simple card, the second's Standard one"
            );
        }
    }

    #[test]
    fn r5560000_a_distinct_pick_steps_up_once_the_simple_cards_are_picked() {
        let mut s = board(json!({}), json!({}));
        levels(&[RED_GRAPE], &[GREEN_GRAPE, APPLE], &[]);
        let pool = json!({ "defId": [RED_GRAPE, GREEN_GRAPE, APPLE] });
        let args = json!({ "count": 2, "pools": [pool, pool], "distinct": true, "simplest": true });
        let mut seconds: BTreeSet<String> = BTreeSet::new();
        for fused in picks(&mut s, args) {
            assert_eq!(fused.len(), 2, "{fused:?}");
            let second = fused
                .iter()
                .find(|pick| *pick != RED_GRAPE)
                .cloned()
                .unwrap_or_default();
            assert!(
                fused.contains(&RED_GRAPE.to_string()),
                "the Simple card first: {fused:?}"
            );
            assert!([GREEN_GRAPE, APPLE].contains(&second.as_str()), "{fused:?}");
            seconds.insert(second);
        }
        assert_eq!(seconds.len(), 2, "either Standard card: {seconds:?}");
    }

    #[test]
    fn r5560000_until_cost_draws_from_the_narrowed_pool_at_most_fused_cards_cap() {
        let mut s = board(json!({}), json!({}));
        let args = json!({ "untilCost": FRUIT_COST_CAP, "query": { "defId": FRUITS }, "simplest": true });
        levels(&[ZERO_FRUIT], &[RED_GRAPE, GREEN_GRAPE, APPLE], &[]);
        let zeros = generate(&mut s, args.clone()).expect("a fusion of 0-cost cards");
        assert_eq!(zeros.len(), FUSED_CARDS_CAP);
        assert!(zeros.iter().all(|pick| pick == ZERO_FRUIT), "{zeros:?}");
        levels(&[RED_GRAPE], &[GREEN_GRAPE, APPLE, ZERO_FRUIT], &[]);
        let ones = generate(&mut s, args).expect("a fusion of (1) Grapes");
        assert_eq!(ones.len(), FRUIT_COST_CAP as usize, "{ones:?}");
        assert!(ones.iter().all(|pick| pick == RED_GRAPE), "{ones:?}");
    }

    #[test]
    fn r5560000_fuse_random_into_draws_its_count_from_the_one_narrowed_pool() {
        let hand = vec![BOTTOM_A; 8];
        let mut s = board(json!({ "hand": hand }), json!({}));
        levels(&[RED_GRAPE, GREEN_GRAPE], &[APPLE, ZERO_FRUIT], &[]);
        apply_now(
            s.state_mut(),
            effects::fuse_random_into(json_as(json!({
                "into": { "pile": "hand" },
                "query": { "defId": FRUITS },
                "count": 2,
                "simplest": true,
            }))),
        );
        let hand = s.hand(P1);
        assert_eq!(hand.len(), 8);
        for card in hand {
            let parts = fused_ingredients(s.state(), &card.def_id).expect("each hand card fused");
            let picks: Vec<&String> = parts.iter().filter(|part| *part != BOTTOM_A).collect();
            assert_eq!(picks.len(), 2, "{parts:?}");
            assert!(
                picks
                    .iter()
                    .all(|pick| [RED_GRAPE, GREEN_GRAPE].contains(&pick.as_str())),
                "{parts:?}"
            );
        }
    }
}

/// Four exiled, one exile to come, `DECK_UNIT` in the library, `field_lanes` held; `giga`: R5966000.
fn deck_unit_board(field_lanes: &[i32], giga: bool) -> Scenario {
    let field: Vec<Value> = field_lanes
        .iter()
        .map(|lane| json!({ "def": PAIR_L, "lane": lane }))
        .collect();
    let mut s = board(
        json!({
            "hand": [EXILER],
            "graveyard": [BOTTOM_A],
            "exile": [BOTTOM_B, BOTTOM_B, BOTTOM_B, BOTTOM_B],
            "library": [DECK_UNIT],
            "field": field,
            "mana": 10,
        }),
        json!({}),
    );
    if giga {
        s.state_mut().players.p1.mods.push(state::PlayerModifier {
            id: "lasting-giga".to_string(),
            expiry: state::ModifierExpiry::Never,
            kind: state::ModifierKind::GigaUnitsAndFieldSpells,
        });
    }
    s
}

fn deck_unit_in(s: &Scenario, zone: &str) -> bool {
    s.pile(P1, zone).iter().any(|card| card.def_id == DECK_UNIT)
}

fn deck_unit_cast_events(s: &Scenario) -> usize {
    s.events()
        .iter()
        .filter(|event| matches!(event, GameEvent::CardPlayed { def_id, .. } if def_id == DECK_UNIT))
        .count()
}

/// R6630000: a GIGA with no fit stays in the library, uncast.
#[test]
fn r6630000_a_deck_cast_giga_unit_with_no_fit_stays_in_the_library() {
    let mut s = deck_unit_board(&[1, 2, 3, 4], true);
    let before = hero_health(s.state(), P2);
    play_exiler(&mut s);
    assert_eq!(exile_count(s.state(), P1), 5, "the condition holds");
    assert!(
        deck_unit_in(&s, "library"),
        "no four zones fit: it stays in the library"
    );
    assert!(!deck_unit_in(&s, "graveyard"));
    assert_eq!(deck_unit_cast_events(&s), 0, "never cast");
    assert_eq!(hero_health(s.state(), P2), before, "no Cry");
}

/// R6630000: with a fit it is cast.
#[test]
fn r6630000_a_deck_cast_giga_unit_with_a_fit_is_cast() {
    let mut s = deck_unit_board(&[], true);
    let before = hero_health(s.state(), P2);
    play_exiler(&mut s);
    assert_eq!(exile_count(s.state(), P1), 5);
    assert!(!deck_unit_in(&s, "library"));
    assert_eq!(deck_unit_cast_events(&s), 1);
    assert_eq!(hero_health(s.state(), P2), before - 2, "its Cry fired");
}

/// R6630000: a non-GIGA needs one zone.
#[test]
fn r6630000_a_deck_cast_unit_takes_its_one_free_zone() {
    let mut s = deck_unit_board(&[1, 2, 3, 4], false);
    play_exiler(&mut s);
    assert!(!deck_unit_in(&s, "library"));
    assert_eq!(deck_unit_cast_events(&s), 1);
    assert!(
        s.unit(P1, 5).is_some_and(|card| card.def_id == DECK_UNIT),
        "in the last zone"
    );
}

/// R6630000: every zone held, it waits.
#[test]
fn r6630000_a_deck_cast_unit_with_every_zone_held_waits_in_the_library() {
    let mut s = deck_unit_board(&[1, 2, 3, 4, 5], false);
    let before = hero_health(s.state(), P2);
    play_exiler(&mut s);
    assert!(deck_unit_in(&s, "library"));
    assert_eq!(deck_unit_cast_events(&s), 0);
    assert_eq!(hero_health(s.state(), P2), before);
}
