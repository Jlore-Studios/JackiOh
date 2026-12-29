//! What a Battlegrounds seat's cards wear and when a receiver is told (`src/battlegrounds_loadout.rs`, SPEC §14.2,
//! §18.10; R9962000, R9962001).

use std::collections::BTreeSet;

use jackioh_cards::register_all;
use jackioh_engine::PlayerId;
use jackioh_engine::catalog::registered_catalog;
use jackioh_run::battlegrounds::combat::{CombatInput, Warband, WarbandCard, WarbandCast, WarbandUnit};
use jackioh_run::battlegrounds::{
    BgBackrowKind, BgCardView, BgEntry, BgFightView, BgFindView, BgFinish, BgFinishCard, BgPace, BgPhase,
    BgSeatSetup, BgSetup, BgState, bg_bot_step, bg_content, bg_create, bg_step, bg_view,
};
use jackioh_shared::battlegrounds_loadout::{
    SeatCard, cards_to_freeze, look_of, picks_due, shown_in_fight, shown_in_view,
};
use jackioh_shared::loadout::{CardPicks, Loadout};

const SEATS: usize = 4;

/// A lobby of bots at its first combat.
fn lobby() -> BgState {
    register_all();
    let seat = |n: usize| BgSeatSetup { name: format!("Bot {n}"), bot: Some(3), says_bot: false };
    let setup =
        BgSetup { seed: "r9962001".to_string(), seats: (0..SEATS).map(seat).collect(), pace: BgPace::Normal };
    let content = bg_content();
    let mut state = bg_create(&setup, &content).expect("a lobby");
    while state.phase != BgPhase::Combat {
        let step = bg_bot_step(&state, &content).expect("the bots' next step");
        state = bg_step(&state, &content, &BgEntry { salt: "s".to_string(), step }).expect("a step");
    }
    state
}

fn unit(n: usize) -> (String, String) {
    let content = bg_content();
    let entry = content.units.values().nth(n).expect("a Unit");
    (entry.id.clone(), look_of(&entry.def).to_string())
}

fn backrow(kind: BgBackrowKind) -> (String, String, String) {
    let content = bg_content();
    let entry = content.backrow.values().find(|entry| entry.kind == kind).expect("a backrow card");
    (entry.id.clone(), entry.def.clone(), look_of(&entry.def).to_string())
}

fn card(id: &str) -> BgCardView {
    BgCardView { id: Some(id.to_string()), ..BgCardView::default() }
}

fn seat_cards(cards: &[(usize, &String)]) -> BTreeSet<SeatCard> {
    cards.iter().map(|(seat, id)| (*seat, (*id).clone())).collect()
}

#[test]
fn r9962000_a_rewrite_wears_the_card_it_comes_from() {
    register_all();
    let rewrites: Vec<(&str, &str)> = registered_catalog()
        .iter()
        .filter_map(|(id, card)| Some((id.as_str(), card.look_of.as_deref()?)))
        .collect();
    assert!(!rewrites.is_empty());
    for (id, origin) in rewrites {
        assert_eq!(look_of(id), origin);
    }
    assert_eq!(look_of("core-001"), "core-001");
    assert_eq!(look_of("no-such-card"), "no-such-card");

    // Every card a seat may hold, once, by the card its picks are held under.
    let content = bg_content();
    let cards = cards_to_freeze(&content);
    let defs = content.units.values().map(|entry| &entry.def);
    let defs = defs.chain(content.spells.values().map(|entry| &entry.def));
    let defs = defs.chain(content.backrow.values().map(|entry| &entry.def));
    let wanted: BTreeSet<&str> = defs.map(|def| look_of(def)).collect();
    assert_eq!(cards.iter().map(String::as_str).collect::<Vec<_>>(), wanted.into_iter().collect::<Vec<_>>());
}

#[test]
fn r9962001_a_view_shows_its_own_cards_and_the_last_warbands() {
    let mut view = bg_view(&lobby(), &bg_content(), 1);
    let [(hand, hand_look), (board, board_look), (shop, _), (found, _), (last, last_look)] =
        [0, 1, 2, 3, 4].map(unit);
    let (trap, _, trap_look) = backrow(BgBackrowKind::Trap);
    view.own.hand = vec![card(&hand)];
    view.own.board = vec![None, Some(card(&board))];
    // One armed unseen has no id.
    view.own.backrow = vec![Some(BgCardView::default()), Some(card(&trap))];
    view.own.shop.units = vec![card(&shop)];
    view.own.finds = vec![BgFindView { options: vec![card(&found)], ..BgFindView::default() }];
    let own = seat_cards(&[(1, &hand_look), (1, &board_look), (1, &trap_look)]);
    assert_eq!(shown_in_view(&bg_content(), &view), own);

    let finished = |id: &String| BgFinishCard { id: id.clone(), ..BgFinishCard::default() };
    view.seats[3].finish =
        Some(BgFinish { units: vec![finished(&last)], backrow: vec![finished(&trap)], augments: Vec::new() });
    let over: BTreeSet<SeatCard> =
        own.union(&seat_cards(&[(3, &last_look), (3, &trap_look)])).cloned().collect();
    assert_eq!(shown_in_view(&bg_content(), &view), over);
}

#[test]
fn r9962001_a_fight_shows_both_sides_but_no_trap() {
    let mut fight = BgFightView::of(&lobby(), 0).expect("seat 0's fight");
    let foe = fight.foe.seat;
    let def = |n: usize| bg_content().units.values().nth(n).expect("a Unit").def.clone();
    let spell = bg_content().spells.values().next().expect("a Spell").def.clone();
    let (_, trap, _) = backrow(BgBackrowKind::Trap);
    let (_, field, field_look) = backrow(BgBackrowKind::FieldSpell);
    let (_, sprung, _) = backrow(BgBackrowKind::FieldTrap);
    let laid = |card: &String| WarbandCard { card: card.clone(), ..WarbandCard::default() };
    let warband = |unit: String| Warband {
        units: vec![WarbandUnit { card: unit, ..WarbandUnit::default() }],
        backrow: vec![laid(&trap), laid(&field), laid(&sprung)],
        opening: vec![WarbandCast { card: spell.clone(), radiant: false }],
        ..Warband::default()
    };
    for side in [PlayerId::P1, PlayerId::P2] {
        fight.side = side;
        let (mine, theirs) = (warband(def(0)), warband(def(1)));
        let (p1, p2) = if side == PlayerId::P1 { (mine, theirs) } else { (theirs, mine) };
        fight.input = CombatInput { p1, p2, ..CombatInput::default() };
        let look = look_of(&spell).to_string();
        let (mine, theirs) = (unit(0).1, unit(1).1);
        let wanted =
            [(0, &mine), (0, &look), (0, &field_look), (foe, &theirs), (foe, &look), (foe, &field_look)];
        assert_eq!(shown_in_fight(&bg_content(), 0, &fight), seat_cards(&wanted), "{side:?}");
    }
}

#[test]
fn r9962001_a_cards_picks_are_due_once_and_a_plain_card_sends_nothing() {
    let picks = |id: &str| CardPicks {
        card_id: id.to_string(),
        border: Some("border-bone".to_string()),
        ..CardPicks::default()
    };
    let worn =
        |cards: &[&str]| Loadout { cards: cards.iter().map(|id| picks(id)).collect(), ..Loadout::defaults() };
    let loadouts = [worn(&["a", "b"]), worn(&["a"])];
    let ids = ["a", "b", "c"].map(String::from);
    let mut sent = BTreeSet::new();
    let first = seat_cards(&[(0, &ids[0]), (1, &ids[0]), (1, &ids[2])]);
    let due = picks_due(&first, &loadouts, &mut sent);
    assert_eq!(due, [(0, vec![picks("a")]), (1, vec![picks("a")])]);
    assert_eq!(sent, first);
    let next = seat_cards(&[(0, &ids[0]), (0, &ids[1]), (1, &ids[1]), (7, &ids[0])]);
    assert_eq!(picks_due(&next, &loadouts, &mut sent), [(0, vec![picks("b")])]);
    assert_eq!(picks_due(&next, &loadouts, &mut sent), []);
}
