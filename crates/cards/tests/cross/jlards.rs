//! Jlore Jlards (§19): its rules one by one, then random games played to the end, each replayed from its log.

use std::collections::{BTreeMap, BTreeSet};

use jackioh_cards::CATALOG;
use jackioh_cards::query::{CardQuery, query};
use jackioh_engine::catalog::{deckable, query_cost};
use jackioh_engine::jlards::deal::{Band, band_of, is_backrow_type};
use jackioh_engine::jlards::shop::radiant_price_of;
use jackioh_engine::jlards::{JlardsSetup, Pile, PileKind, buys_of, prophet_of, valor_of};
use jackioh_engine::mana::{CostOptions, effective_cost};
use jackioh_engine::prelude::{
    ChoosePileArgs, Effect, GainCardArgs, GainTo, JlardsAmountArgs, LockPileArgs, PlayerSpec, Script,
    StealValorArgs, TakeFromPileArgs, choose_pile, discount_next_buy, gain_buys, gain_card, hook, lock_pile,
    next_buy_to_hand, steal_valor, take_from_pile,
};
use jackioh_engine::testkit::*;
use jackioh_engine::{
    Action, CreateGameOptions, GameState, PlayerId, ReplayInput, begin_game, create_game, fold, hash_state,
    legal_actions, reduce, seat_to_act, set_ships,
};

use super::scenario;

const COPPER: &str = "jlorejlards-001";
const SILVER: &str = "jlorejlards-002";
const TIX: &str = "jlorejlards-005";
const ROBUX: &str = "jlorejlards-006";
const JLORE: &str = "jlorejlards-007";
const BANK_ROBBERY: &str = "jlorejlards-027";
const ACOLYTE: &str = "jlorejlards-008";
const INJECTION: &str = "jlorejlards-010";
const PIG: &str = "jlorejlards-013";
const COIN: &str = "core-t-coin";
/// Cards of the card game, by the duty they have here.
const MIND_CONTROL: &str = "core-049";
const JADE_BEAUTY: &str = "meditative-039-5";
/// Targets one backrow card of either side.
const JAMMED: &str = "core-036";
const TRAP: &str = "core-096";
const DRONE_CORE_X: &str = "stinkyscape-036";
const LONG_GAME: &str = "felinorsvshumans-197";
const UNIT: &str = "stand-in (1) 2/2";
const SPELL: &str = "stand-in (1) Spell";

const P1: PlayerId = PlayerId::P1;
const P2: PlayerId = PlayerId::P2;

/// A new game of the mode, begun.
fn begun(seed: &str) -> GameState {
    jackioh_cards::register_all();
    begin_game(&create_game(&options(seed))).state
}

pub(super) fn piles(state: &GameState) -> &[Pile] {
    &state.jlards.as_ref().expect("a game of the mode").piles
}

fn count_of(cards: &[CardInstance], def_id: &str) -> usize {
    cards.iter().filter(|card| card.def_id == def_id).count()
}

/// How many of `seat`'s own cards are anywhere.
fn deck_size(state: &GameState, seat: PlayerId) -> usize {
    jackioh_engine::jlards::owned_cards_of(state, seat).len()
}

/// A game of the mode around `setup`, `Scenario::jlards`.
pub(super) fn game(setup: Value) -> Scenario {
    let mut s = scenario(setup);
    s.jlards();
    s
}

/// The current and max mana of the active player.
fn mana_of(s: &Scenario) -> (i32, i32) {
    let mana = &s.state().players[s.state().active].mana;
    (mana.current, mana.max)
}

// The set

#[test]
fn r10370000_only_a_pool_that_names_the_set_reaches_its_cards() {
    jackioh_cards::register_all();
    let of_set = |ask: &CardQuery| query(ask).iter().filter(|def| def.set == SetName::JloreJlards).count();
    assert!(!set_ships(SetName::JloreJlards));
    let every = CardQuery { every_set: Some(true), with_tokens: Some(true), ..CardQuery::default() };
    assert_eq!(of_set(&CardQuery::default()), 0);
    assert_eq!(of_set(&every), 0);
    let named: CardQuery = serde_json::from_value(json!({ "set": "Jlore Jlards" })).expect("a query");
    let set: Vec<&CardDef> = CATALOG.values().filter(|def| def.set == SetName::JloreJlards).collect();
    assert!(!set.is_empty());
    assert_eq!(of_set(&named), set.len());
    assert!(set.iter().all(|def| !deckable(def)), "no deck may hold one");
}

// Setup (§19.1)

#[test]
fn s19_1_both_decks_are_seven_coppers_and_three_acolytes_and_the_second_player_has_the_coin() {
    let state = begun("setup");
    for seat in PLAYER_IDS {
        let own = jackioh_engine::jlards::owned_cards_of(&state, seat);
        let count = |def_id: &str| own.iter().filter(|card| card.def_id == def_id).count();
        assert_eq!((count(COPPER), count(ACOLYTE)), (7, 3), "{seat:?}");
        assert_eq!(count(COIN), usize::from(seat == P2), "{seat:?}");
        // The Coppers of the five drawn are cast already: their mana is the first turn's.
        let coppers = count_of(&state.players[seat].graveyard, COPPER) as i32;
        assert_eq!(state.players[seat].library.len(), 5, "{seat:?}");
        assert_eq!(state.players[seat].mana.current, coppers, "{seat:?}");
        assert_eq!(state.players[seat].mana.max, coppers, "{seat:?}");
        assert_eq!(buys_of(&state, seat), 1);
    }
    assert_eq!((state.active, state.phase, state.turn), (P1, Phase::Main, 1), "no mulligan is asked");
}

#[test]
fn s19_1_the_shop_is_dealt_from_the_seed_and_moves_no_other_draw() {
    let (one, two) = (begun("seed-a"), begun("seed-a"));
    assert_eq!(hash_state(&one), hash_state(&two));
    assert_ne!(piles(&one), piles(&begun("seed-b")), "another seed, another shop");
}

#[test]
fn s19_1_a_game_that_brings_a_deck_or_another_edition_is_refused() {
    jackioh_cards::register_all();
    let refused = |change: fn(&mut CreateGameOptions)| {
        let mut options = options("refused");
        change(&mut options);
        std::panic::catch_unwind(|| create_game(&options)).is_err()
    };
    assert!(refused(|options| options.jlards = Some(JlardsSetup { edition: 0, ..JlardsSetup::default() })));
    assert!(refused(|options| options.decks.0 = vec!["core-001".to_string()]));
    assert!(!refused(|_| {}));
}

// The turn (§19.1)

#[test]
fn s19_1_a_turn_that_ends_clears_the_hand_without_discarding_and_draws_five() {
    let mut s = game(json!({
        "p1": { "hand": [UNIT, SPELL], "library": [SPELL, SPELL, SPELL, SPELL, SPELL, SPELL], "mana": 7 },
        "p2": { "hand": [UNIT] },
    }));
    s.end_turn();
    let side = &s.state().players[P1];
    assert_eq!((side.hand.len(), side.library.len(), side.graveyard.len()), (5, 1, 2));
    assert_eq!(side.mana.current, 0, "unspent mana is lost");
    assert_eq!(s.count("discarded"), 0);
    assert_eq!(s.count("handCleared"), 1);
    // The opponent's turn starts with no draw.
    assert_eq!((s.state().active, s.hand("p2").len()), (P2, 1));
}

#[test]
fn s19_1_an_empty_library_takes_the_graveyard_back_but_for_token_cards() {
    let mut s = game(json!({
        "p1": { "hand": [UNIT, COIN], "library": [SPELL], "graveyard": [SPELL, SPELL, SPELL, SPELL, SPELL] },
    }));
    s.end_turn();
    let side = &s.state().players[P1];
    assert_eq!(side.hand.len(), 5);
    assert_eq!(side.library.len(), 2, "one drawn, then six shuffled in and four of them drawn");
    assert_eq!(side.graveyard.iter().map(|card| card.def_id.as_str()).collect::<Vec<_>>(), [COIN]);
    assert_eq!(s.count("libraryRecycled"), 1);
}

#[test]
fn s19_1_with_nothing_left_to_draw_nothing_happens() {
    let mut s = game(json!({ "p1": { "hand": [], "library": [], "health": 1 } }));
    s.end_turn();
    assert!(s.hand("p1").is_empty());
    assert_eq!(s.count("fatigue"), 0);
    s.expect_health("p1", 1);
}

#[test]
fn r10379000_both_heroes_start_at_the_modes_health() {
    let mode = begun("health");
    for player in [P1, P2] {
        assert_eq!(mode.players[player].hero.health, JLARDS_HERO_HEALTH);
        assert_eq!(starting_health_of(&mode, player), JLARDS_HERO_HEALTH);
    }
    let duel = scenario(json!({}));
    assert_eq!(duel.state().players[P1].hero.health, HERO_HEALTH);
    assert_eq!(starting_health_of(duel.state(), P1), HERO_HEALTH);
}

#[test]
fn r10379000_a_scenario_keeps_the_health_it_was_given() {
    let mut s = scenario(json!({ "p1": { "health": 1 } }));
    s.jlards().expect_health("p1", 1).expect_health("p2", JLARDS_HERO_HEALTH);
}

#[test]
fn r10370002_a_stolen_unit_and_a_reward_go_to_their_owners_deck() {
    let mut s = game(json!({
        "p1": { "hand": [MIND_CONTROL], "mana": 5 },
        "p2": { "field": [{ "def": UNIT, "lane": 1 }, { "def": "stand-in (1) 9/9", "lane": 2 }] },
    }));
    let stolen = s.unit_at("p2", 1).id;
    let before = deck_size(s.state(), P2);
    s.play(MIND_CONTROL, json!({ "targets": [{ "pick": "instance", "instanceId": stolen }] }));
    assert_eq!(s.card(stolen.as_str()).controller, P1);
    assert_eq!(deck_size(s.state(), P2), before, "a stolen card is still in its owner's deck");
    s.end_turn().attack("stand-in (1) 9/9", stolen.as_str());
    assert_eq!(count_of(&s.pile("p2", "graveyard"), UNIT), 1);
    assert_eq!(count_of(&s.pile("p1", "graveyard"), UNIT), 0);
}

#[test]
fn r10370003_the_next_hand_is_drawn_as_the_turn_ends_with_its_mana_and_its_buy() {
    let mut s = game(json!({
        "p1": { "mana": 3, "hand": [SPELL], "library": [COPPER, SILVER, UNIT, UNIT, UNIT, UNIT] },
    }));
    s.stock(SILVER, 3).buy(SILVER, false);
    assert_eq!(buys_of(s.state(), P1), 0);
    s.end_turn();
    // Seen by both players before the opponent plays: the two Currency cards are cast and not replaced.
    assert_eq!(s.hand("p1").len(), 3);
    assert_eq!(s.state().players[P1].mana.current, 3);
    assert_eq!(buys_of(s.state(), P1), 1);
    s.end_turn();
    assert_eq!(s.state().active, P1);
    assert_eq!(mana_of(&s), (3, 3), "the turn's start neither refreshes nor empties it");
}

// Mana (§19.2)

#[test]
fn r10370001_replenish_gives_back_what_the_hand_gave_and_no_more() {
    let mut s = game(json!({
        "p1": { "library": [SILVER, SILVER, INJECTION, SPELL, SPELL] },
    }));
    s.end_turn().end_turn();
    assert_eq!(mana_of(&s), (4, 4));
    s.play(INJECTION, Value::Null);
    assert_eq!(mana_of(&s), (4, 4), "3 spent, and up to 3 given back");
    s.play(SPELL, Value::Null);
    assert_eq!(mana_of(&s), (3, 4));
}

#[test]
fn r10370001_other_mana_raises_current_mana_alone() {
    let mut s = game(json!({ "p1": { "hand": [COIN], "mana": 0 } }));
    let max = mana_of(&s).1;
    s.play(COIN, Value::Null);
    assert_eq!(mana_of(&s), (1, max));
}

// The shop (§19.3)

#[test]
fn s19_3_a_shop_has_its_piles_its_prices_and_its_mix_of_cards() {
    let mut drafts: BTreeSet<Vec<String>> = BTreeSet::new();
    for seed in 0..30 {
        let state = begun(&format!("shop-{seed}"));
        let of = |kind: PileKind| -> Vec<&Pile> {
            piles(&state).iter().filter(|pile| pile.kind == kind).collect()
        };
        let stock = |kind| of(kind).iter().map(|pile| (pile.left, pile.price)).collect::<Vec<_>>();
        assert_eq!(stock(PileKind::Resource), [(30, 0), (24, 1), (18, 2), (12, 4)]);
        assert_eq!(stock(PileKind::Valor), [(16, 2), (12, 4), (12, 7)]);
        assert_eq!(of(PileKind::Prophet).len(), 2);
        let draft: Vec<&CardDef> = of(PileKind::Draft).iter().map(|pile| &CATALOG[&pile.def_id]).collect();
        let banded = |band: Band| draft.iter().filter(move |def| band_of(query_cost(def)) == band);
        assert_eq!(banded(Band::Cheap).count(), 4, "seed {seed}");
        assert_eq!(banded(Band::Middling).count(), 4, "seed {seed}");
        assert_eq!(banded(Band::Dear).count(), 2, "seed {seed}");
        let typed = |wanted: &dyn Fn(CardType) -> bool| draft.iter().filter(|def| wanted(def.type_)).count();
        assert!(typed(&|kind| kind == CardType::Unit) >= 4, "seed {seed}");
        assert!(typed(&|kind| kind == CardType::Spell) >= 2, "seed {seed}");
        assert!(typed(&is_backrow_type) >= 1, "seed {seed}");
        let ids: BTreeSet<&str> = piles(&state).iter().map(|pile| pile.id.as_str()).collect();
        assert_eq!(ids.len(), piles(&state).len(), "seed {seed}: no card is sold twice");
        drafts.insert(draft.iter().map(|def| def.id.clone()).collect());
    }
    assert!(drafts.len() > 20, "shops differ: {}", drafts.len());
}

#[test]
fn s19_3_a_purchase_costs_a_buy_and_its_price_and_goes_to_the_graveyard() {
    let mut s = game(json!({ "p1": { "hand": [SPELL], "mana": 5 } }));
    s.stock(UNIT, 2);
    s.buy(UNIT, false);
    s.expect_mana("p1", 4);
    assert_eq!(buys_of(s.state(), P1), 0);
    assert_eq!(count_of(&s.pile("p1", "graveyard"), UNIT), 1);
    assert_eq!(s.count("bought"), 1);
    assert_eq!(s.count("cardPlayed"), 0, "buying is no play");
    let bought = &s.state().jlards.as_ref().expect("the mode").sides[P1].bought;
    assert_eq!((bought.len(), bought[0].def_id.as_str(), bought[0].radiant), (1, UNIT, false));
    assert_eq!(s.view("p2").jlards.expect("the mode").piles.last().map(|pile| pile.left), Some(1));
    s.expect_refused_with(|s| s.buy(UNIT, false), "no Buys left");
}

#[test]
fn s19_3_a_purchase_is_refused_by_name() {
    let mut s = game(json!({ "p1": { "mana": 1 } }));
    s.stock(UNIT, 0).stock(SILVER, 3).stock(JLORE, 1).stock(COPPER, 1);
    s.expect_refused_with(|s| s.buy(UNIT, false), "this pile is empty");
    s.expect_refused_with(|s| s.buy("core-t-coin", false), "no pile");
    s.expect_refused_with(|s| s.buy(JLORE, false), "it costs (7) and you have 1 mana");
    s.expect_refused_with(|s| s.buy(SILVER, true), "it costs (4) and you have 1 mana");
    s.state_mut().jlards.as_mut().expect("the mode").piles.last_mut().expect("a pile").locked_through =
        Some(9);
    s.expect_refused_with(|s| s.buy(COPPER, false), "Locked");
    s.expect_refused_with(
        |s| s.act(ActionBody::Buy { pile: SILVER.to_string(), radiant: None }, P2, "buy out of turn"),
        "turn",
    );
    // The offer and the refusal are one check.
    let offered = s.offered("p1").into_iter().filter(|action| action.action_type() == ActionType::Buy);
    assert!(
        offered.clone().all(|action| !matches!(action, ActionBody::Buy { ref pile, .. } if pile == COPPER))
    );
    assert!(offered.count() > 0);
}

#[test]
fn s19_3_a_lock_ends_with_the_turn_it_names() {
    let mut s = game(json!({ "p1": { "mana": 1 }, "p2": { "mana": 1 } }));
    s.stock(COPPER, 5);
    let turn = s.state().turn;
    s.state_mut().jlards.as_mut().expect("the mode").piles.last_mut().expect("a pile").locked_through =
        Some(turn + 1);
    s.end_turn();
    s.expect_refused_with(|s| s.buy(COPPER, false), "Locked");
    s.end_turn();
    s.buy(COPPER, false);
}

#[test]
fn s19_3_a_radiant_copy_costs_twice_the_price_and_at_least_three_more() {
    assert_eq!([0, 1, 2, 3, 4, 5].map(radiant_price_of), [3, 4, 5, 6, 8, 10]);
    let mut s = game(json!({ "p1": { "hand": [SPELL], "mana": 9 } }));
    s.stock(SILVER, 1).buy(SILVER, true);
    s.expect_mana("p1", 5);
    assert!(s.pile("p1", "graveyard")[0].radiant);
}

#[test]
fn s19_3_what_the_next_purchase_was_given_goes_with_it_or_with_the_turn() {
    let give = |s: &mut Scenario| {
        let side = &mut s.state_mut().jlards.as_mut().expect("the mode").sides[P1];
        side.buys = 2;
        side.next_buy.discount = 2;
        side.next_buy.to_hand = true;
    };
    let mut s = game(json!({ "p1": { "mana": 13, "library": [SPELL, SPELL, SPELL, SPELL, SPELL] } }));
    s.stock(JLORE, 5).stock(UNIT, 5);
    give(&mut s);
    s.buy(JLORE, false);
    s.expect_mana("p1", 8);
    assert_eq!(count_of(&s.hand("p1"), JLORE), 1, "to the hand, and not cast: it was not drawn");
    assert_eq!(valor_of(s.state(), P1), 0);
    s.buy(UNIT, false);
    // Enough for the Jlore in hand, so the turn does not end by itself.
    s.expect_mana("p1", 7);
    assert_eq!(count_of(&s.pile("p1", "graveyard"), UNIT), 1);
    give(&mut s);
    s.end_turn();
    let side = &s.state().jlards.as_ref().expect("the mode").sides[P1];
    assert_eq!((side.buys, side.next_buy.discount, side.next_buy.to_hand), (1, 0, false));
}

#[test]
fn s19_3_a_prophet_pile_costs_prophet_alone_and_gives_the_card_to_the_hand() {
    let mut s = game(json!({ "p1": { "mana": 0 } }));
    let (pile, price) = {
        let pile =
            piles(s.state()).iter().find(|pile| pile.kind == PileKind::Prophet).expect("a Prophet pile");
        (pile.id.clone(), pile.price)
    };
    s.set_valor(P1, 0, price - 1);
    s.expect_refused_with(|s| s.buy(&pile, false), "Prophet");
    s.set_valor(P1, 0, price + 1);
    let mana = mana_of(&s).0;
    s.buy(&pile, false);
    assert_eq!(count_of(&s.hand("p1"), &pile), 1);
    assert_eq!((prophet_of(s.state(), P1), buys_of(s.state(), P1), mana_of(&s).0), (1, 1, mana));
}

#[test]
fn r10372001_a_card_taken_from_a_pile_is_not_bought_and_a_locked_pile_gives_none() {
    const CULT_LEADER: &str = "jlorejlards-031";
    const AMBUSH_BID: &str = "jlorejlards-036";
    let mut s = game(json!({
        "p1": { "hand": [CULT_LEADER, CULT_LEADER], "mana": 11 },
        "p2": { "backrow": [AMBUSH_BID], "field": [{ "def": UNIT, "lane": 2 }], "library": [UNIT] },
    }));
    for pile in &mut s.state_mut().jlards.as_mut().expect("the mode").piles {
        pile.left = 0;
    }
    s.stock(UNIT, 1).stock(SPELL, 1);
    for pile in &mut s.state_mut().jlards.as_mut().expect("the mode").piles {
        pile.locked_through = (pile.id == SPELL).then_some(9);
    }
    let leader = s.hand("p1")[0].id.clone();
    s.play(leader.as_str(), json!({ "zone": 1 }));
    assert_eq!(s.prompt_modes(), [UNIT], "the Locked pile is not offered");
    s.answer(pick::mode(UNIT));
    let side = &s.state().jlards.as_ref().expect("the mode").sides[P1];
    assert_eq!((side.buys, side.bought.len(), s.count("bought")), (1, 0, 0));
    assert!(s.backrow("p2", 1).is_some(), "no Trap answers it");
    assert_eq!(mana_of(&s).0, 6, "only the Unit was paid for");
    // The pile is empty, so the enemy's copies come too, but for the one on the field.
    assert_eq!(count_of(&s.hand("p1"), UNIT), 2);
    assert_eq!(deck_size(s.state(), P2), 2, "their Trap and their Unit on the field");
    let second = s.hand("p1").iter().find(|card| card.def_id == CULT_LEADER).expect("held").id.clone();
    s.play(second.as_str(), json!({ "zone": 2 }));
    assert!(s.state().pending.is_none(), "nothing is left to take");
}

// Valor and Glory (§19.4)

/// The Valor a Valor card gives as it is drawn.
fn valor_given(def_id: &str, radiant: bool) -> i32 {
    let param =
        CATALOG[def_id].params.iter().flatten().find(|param| param.key == "valor").expect("its Valor");
    if radiant { param.radiant } else { param.base }
}

/// Player 1's turn starts with the Valor of the reward at `place` after a turn in which a Tix took them there.
fn glory_turn(place: usize) -> Scenario {
    let valor = JLARDS_GLORY_THRESHOLDS[place];
    let mut s = game(json!({
        "p1": { "library": [TIX, SPELL, SPELL, SPELL, SPELL], "hand": [] },
    }));
    s.set_valor(P1, valor - valor_given(TIX, false), 0);
    let paid = place as i32;
    let side = &mut s.state_mut().jlards.as_mut().expect("the mode").sides[P1];
    (side.glory, side.glory_paid) = (paid, paid);
    s.end_turn();
    assert_eq!(valor_of(s.state(), P1), valor);
    assert!(s.state().pending.is_none(), "nothing is paid before the turn");
    s.end_turn();
    s
}

#[test]
fn r10370004_the_first_reward_discovers_a_card_that_costs_nothing_this_turn() {
    let mut s = glory_turn(0);
    assert_eq!(s.prompt_modes().len(), 3);
    let pick = s.prompt_modes()[0].clone();
    assert_eq!(query_cost(&CATALOG[&pick]), 4);
    s.answer(json!([pick.as_str()]));
    assert_eq!((s.state().active, s.state().phase), (P1, Phase::Main));
    let card = s.hand("p1").into_iter().find(|card| card.def_id == pick).expect("in hand");
    assert_eq!(effective_cost(s.state(), &card, CostOptions::default()), 0);
    assert_eq!(s.hand("p1").len(), 5, "beside the four cards left of the hand");
    s.end_turn();
    let card = s.card(card.id.as_str()).clone();
    assert_eq!(card.cost_override, None, "it is in the deck, at its own cost");
    // Paid once: falling under the threshold and passing it again owes nothing.
    s.state_mut().players[P1].library.clear();
    s.end_turn();
    assert!(s.state().pending.is_none());
    let mut events = Vec::new();
    let mut state = s.state().clone();
    let mut rng = jackioh_engine::rng::Rng::new(&state.seed, state.rng_cursor);
    let mut sink = jackioh_engine::script::EngineSink::new(&mut state, &mut events, &mut rng);
    let valor = valor_of(sink.state, P1);
    jackioh_engine::jlards::glory::change_valor(&mut sink, P1, JLARDS_GLORY_THRESHOLDS[0] - 1 - valor);
    jackioh_engine::jlards::glory::change_valor(&mut sink, P1, 2);
    let side = &state.jlards.as_ref().expect("the mode").sides[P1];
    assert_eq!((side.valor, side.glory, side.glory_paid), (JLARDS_GLORY_THRESHOLDS[0] + 1, 1, 1));
}

#[test]
fn r10370004_the_second_and_third_rewards_offer_the_prizes() {
    let mut s = glory_turn(1);
    assert_eq!(s.prompt_modes(), [JADE_BEAUTY, DRONE_CORE_X]);
    s.answer(json!([DRONE_CORE_X]));
    let card = s.hand("p1").into_iter().find(|card| card.def_id == DRONE_CORE_X).expect("in hand");
    assert!(!card.radiant);
    assert_eq!(effective_cost(s.state(), &card, CostOptions::default()), 0);

    let mut s = glory_turn(2);
    assert_eq!(s.prompt_modes().len(), 3);
    s.answer(json!([JADE_BEAUTY]));
    assert!(s.hand("p1").iter().any(|card| card.def_id == JADE_BEAUTY && card.radiant));

    let mut s = glory_turn(2);
    s.answer(json!(["callsToChaos"]));
    assert!(
        s.state().players.iter().all(|(_, side)| side.graveyard.iter().all(|card| {
            !CATALOG.get(&card.def_id).is_some_and(|def| def.tags.contains(&Tag::CallToChaos))
        })),
        "the casts join no deck"
    );
}

#[test]
fn r10370004_rewards_owed_together_are_paid_lowest_first() {
    let mut s = glory_turn(2);
    s.answer(json!([DRONE_CORE_X]));
    let mut s2 = game(json!({ "p1": { "library": [JLORE, SPELL, SPELL, SPELL, SPELL] } }));
    s2.set_valor(P1, JLARDS_GLORY_THRESHOLDS[2] - 1, 0).end_turn().end_turn();
    let first = s2.prompt_modes();
    assert!(!first.contains(&JADE_BEAUTY.to_string()), "the Discover: {first:?}");
    s2.answer(json!([first[0].as_str()]));
    assert_eq!(s2.prompt_modes().len(), 2);
    s2.answer(json!([JADE_BEAUTY]));
    assert_eq!(s2.prompt_modes().len(), 3);
    s2.answer(json!([DRONE_CORE_X]));
    assert!(s2.state().pending.is_none());
    let free = &s2.state().jlards.as_ref().expect("the mode").sides[P1].free;
    assert_eq!(free.len(), 3);
}

#[test]
fn r10379001_the_glory_rewards_are_owed_at_the_new_thresholds() {
    assert_eq!(JLARDS_GLORY_THRESHOLDS, [25, 50, 75]);
    let mut state = begun("glory");
    let mut events = Vec::new();
    let mut rng = jackioh_engine::rng::Rng::new(&state.seed, state.rng_cursor);
    let mut sink = jackioh_engine::script::EngineSink::new(&mut state, &mut events, &mut rng);
    let mut owed = Vec::new();
    for valor in [24, 25, 49, 50, 74, 75] {
        let held = valor_of(sink.state, P1);
        jackioh_engine::jlards::glory::change_valor(&mut sink, P1, valor - held);
        owed.push(sink.state.jlards.as_ref().expect("the mode").sides[P1].glory);
    }
    assert_eq!(owed, [0, 1, 1, 2, 2, 3]);
}

#[test]
fn r10379001_the_valor_cards_cost_and_give_what_the_shop_says() {
    let state = begun("prices");
    for (def_id, price, valor) in [(TIX, 2, 3), (ROBUX, 4, 8), (JLORE, 7, 18)] {
        let pile = piles(&state).iter().find(|pile| pile.def_id == def_id).expect("in every shop");
        assert_eq!((pile.price, valor_given(def_id, false)), (price, valor), "{def_id}");
        assert_eq!(valor_given(def_id, true), 2 * valor, "{def_id}: Radiant");
    }
    assert_eq!(query_cost(&CATALOG[BANK_ROBBERY]), 4, "it gives a Robux and a Tix");
}

#[test]
fn r10370004_a_reward_that_is_dormant_keeps_its_price_until_a_turn_it_ends_awake() {
    let mut s = game(json!({ "p1": { "hand": [LONG_GAME] } }));
    let id = s.hand("p1")[0].id.clone();
    s.state_mut().players[P1].hand[0].cost_override = Some(0);
    s.state_mut().jlards.as_mut().expect("the mode").sides[P1].free.push(id.clone());
    s.play(LONG_GAME, json!({ "lane": 1 }));
    let slumbering = |s: &Scenario| jackioh_engine::slumber::is_slumbering(s.card(id.as_str()));
    let mut ends = 0;
    while slumbering(&s) {
        s.end_turn();
        ends += 1;
        assert!(ends < 10, "it never woke");
        assert_eq!(s.card(id.as_str()).cost_override, Some(0), "after {ends} turns");
    }
    assert!(ends > 1, "it slept through the end of the turn it was played");
    s.end_turn();
    assert_eq!(s.card(id.as_str()).cost_override, None);
}

#[test]
fn s19_4_valor_is_never_below_zero() {
    let mut s = game(json!({ "p1": { "library": [PIG, SPELL, SPELL, SPELL, SPELL] } }));
    s.end_turn();
    assert_eq!(valor_of(s.state(), P1), 0);
    assert_eq!(s.count("valorChanged"), 0, "nothing changed");
}

// The end of a game (§19.5)

#[test]
fn r10370005_a_hundred_valor_wins_and_a_fallen_hero_loses_first() {
    let won = |mine: i32, theirs: i32| {
        let mut s = game(json!({ "p1": { "library": [TIX, SPELL, SPELL, SPELL, SPELL] } }));
        s.set_valor(P1, mine - valor_given(TIX, false), 0).set_valor(P2, theirs, 0).end_turn();
        s.state().result
    };
    assert_eq!(won(99, 0), None);
    let result = won(100, 0).expect("a win");
    assert_eq!((result.winner, result.reason), (Winner::from(P1), GameOverReason::Valor));
    assert_eq!(won(101, 140).expect("a win").winner, Winner::from(P2), "the one with more");

    let mut s = game(Value::Null);
    s.set_valor(P1, 100, 0).set_valor(P2, 100, 0).end_turn();
    let drawn = s.state().result.expect("a draw");
    assert_eq!((drawn.winner, drawn.reason), (Winner::Draw, GameOverReason::Valor));

    let mut s = game(json!({
        "p1": { "field": [{ "def": UNIT, "lane": 1 }] },
        "p2": { "health": 1 },
    }));
    s.set_valor(P2, 100, 0).attack(UNIT, "hero");
    let result = s.state().result.expect("a win");
    assert_eq!(result.winner, Winner::from(P1), "a fallen hero loses whatever its Valor");
    assert_ne!(result.reason, GameOverReason::Valor);
}

#[test]
fn r10370005_the_turn_limit_is_decided_by_valor() {
    let at_limit = |mine: i32, theirs: i32| {
        let mut s = game(json!({ "turn": jackioh_engine::config::TURN_CAP_PLAYER_TURNS }));
        s.set_valor(P1, mine, 0).set_valor(P2, theirs, 0).end_turn();
        let result = s.state().result.expect("over");
        (result.winner, result.reason)
    };
    assert_eq!(at_limit(7, 3), (Winner::from(P1), GameOverReason::Valor));
    assert_eq!(at_limit(3, 7), (Winner::from(P2), GameOverReason::Valor));
    assert_eq!(at_limit(5, 5).0, Winner::Draw);
    assert_ne!(at_limit(5, 5).1, GameOverReason::Valor);
}

// What a player sees (§19.6)

#[test]
fn s19_6_a_seat_sees_the_shop_and_its_own_deck_and_not_the_opponents() {
    let s = game(json!({
        "p1": { "hand": [UNIT], "library": [SPELL] },
        "p2": { "hand": [MIND_CONTROL], "library": [INJECTION] },
    }));
    let view = s.view("p1");
    let jlards = view.jlards.as_ref().expect("the mode");
    assert_eq!(jlards.piles.len(), 19);
    let deck = jlards.you.deck.as_ref().expect("the viewer's own deck");
    assert!(deck.iter().any(|row| row.def_id == UNIT && row.zone == ZoneName::Hand && row.count == 1));
    assert!(jlards.opponent.deck.is_none());
    let text = serde_json::to_string(&view).expect("a view");
    let sold = |def_id: &str| piles(s.state()).iter().any(|pile| pile.def_id == def_id);
    for hidden in [MIND_CONTROL, INJECTION] {
        assert!(sold(hidden) || !text.contains(hidden), "{hidden} is the opponent's secret");
    }
    assert!(s.view("p1").jlards.is_some() && jlards.premoves.is_none(), "it is the viewer's turn");
}

/// `viewer`'s own deck as their view lists it.
fn deck_seen(state: &GameState, viewer: PlayerId) -> Vec<JlardsDeckCard> {
    view_for(state, viewer).jlards.expect("the mode").you.deck.expect("the viewer's own deck")
}

#[test]
fn s19_6_r310_the_deck_list_says_nothing_of_the_order_it_is_drawn_in() {
    let s = game(json!({ "p1": { "hand": [UNIT], "library": [JLORE, COPPER, SILVER, COPPER, TIX] } }));
    let drawn = s.state();
    let in_library = |row: &&JlardsDeckCard| row.zone == ZoneName::Library;
    assert_eq!(deck_seen(drawn, P1).iter().filter(in_library).map(|row| row.count).sum::<i32>(), 5);
    let mut turned = drawn.clone();
    for _ in 0..drawn.players[P1].library.len() {
        turned.players[P1].library.rotate_left(1);
        assert_eq!(view_for(&turned, P1), view_for(drawn, P1));
    }
    turned.players[P1].library.reverse();
    assert_eq!(view_for(&turned, P1), view_for(drawn, P1), "the whole view, whatever is drawn next");
}

#[test]
fn s19_6_the_deck_list_holds_a_card_buried_in_the_backrow() {
    let s = game(json!({ "p1": { "backrow": [{ "def": TRAP, "lane": 2 }] } }));
    let on_top = s.state();
    for side in PLAYER_IDS {
        // Under whatever is played on it next, on its owner's side or the other.
        let mut buried = on_top.clone();
        let mut card = buried.players[P1].backrow[1].take().expect("the trap");
        card.zone = Zone::Field { player: side, row: Row::Backrow, lane: 2 };
        buried.players[side].backrow_piles = Some(vec![vec![], vec![card], vec![], vec![], vec![]]);
        assert_eq!(deck_size(&buried, P1), deck_size(on_top, P1));
        let listed =
            deck_seen(&buried, P1).iter().any(|row| row.def_id == TRAP && row.zone == ZoneName::Field);
        assert_eq!(listed, side == P1, "face-down on the other side, it is that player's secret");
    }
}

#[test]
fn s19_6_the_premoves_are_what_the_waiting_player_could_do_next_turn() {
    let mut s = game(json!({
        "p1": { "field": [{ "def": UNIT, "lane": 1 }], "library": [SILVER, UNIT, UNIT, UNIT, UNIT] },
    }));
    s.stock(SILVER, 1).attack(UNIT, "hero").end_turn();
    let premoves = s.view("p1").jlards.expect("the mode").premoves.expect("the other player's turn");
    let has = |kind: ActionType| premoves.iter().any(|action| action.action_type() == kind);
    assert!(has(ActionType::Attack), "its Unit is rested again");
    assert!(has(ActionType::Play) && has(ActionType::Buy) && has(ActionType::EndTurn), "{premoves:?}");
    assert!(!has(ActionType::Concede));
    assert!(s.view("p2").jlards.expect("the mode").premoves.is_none());
    // Each holds when the turn comes, if nothing changed.
    s.end_turn();
    let now = s.offered("p1");
    assert!(premoves.iter().all(|action| now.contains(action)));
}

/// Player 1 waits with #36 Magic Jammed in hand; player 2 set `TRAP` in backrow lane 2.
fn waiting_on_a_trap() -> (Scenario, CardInstance) {
    let mut s = game(json!({
        "p1": { "library": [JAMMED, SILVER, SILVER, SILVER, SILVER, UNIT] },
        "p2": { "hand": [SPELL], "library": [SPELL], "backrow": [{ "def": TRAP, "lane": 2 }] },
    }));
    s.end_turn();
    assert_eq!(s.state().active, P2);
    let trap = s.state().players[P2].backrow[1].clone().expect("the trap");
    (s, trap)
}

/// The ids `view`'s premoves declare as targets.
fn premove_targets(view: &mut PlayerView) -> Vec<&mut String> {
    let premoves = view.jlards.as_mut().and_then(|jlards| jlards.premoves.as_mut()).expect("the premoves");
    premoves
        .iter_mut()
        .filter_map(|action| match action {
            ActionBody::Play { targets, .. } => targets.as_mut(),
            _ => None,
        })
        .flatten()
        .filter_map(|target| match target {
            Selection::Instance { instance_id } => Some(instance_id),
            _ => None,
        })
        .collect()
}

#[test]
fn r10370006_the_waiting_player_s_view_names_the_zone_of_a_face_down_card_a_premove_targets() {
    let (mut s, trap) = waiting_on_a_trap();
    let mut view = s.view("p1");
    assert!(premove_targets(&mut view).iter().any(|id| **id == trap.id), "a premove targets the trap");
    let zone = ZoneRef { player: P2, row: Row::Backrow, lane: 2 };
    let named = vec![HiddenTargetView { instance_id: trap.id.clone(), zone }];
    assert_eq!(view.hidden_targets, Some(named.clone()));
    let seen = serde_json::to_string(&view).expect("the view");
    assert!(!seen.contains(&format!("\"{TRAP}\"")), "and nothing else of it");
    let found = hidden_information_violations(s.state(), P1, &view, &s.offered("p1"));
    assert_eq!(found, Vec::<String>::new());
    // The trap is its owner's to read, and no premove is theirs now.
    assert_eq!(s.view("p2").hidden_targets, None);
    // The turn that comes offers it by the same id and zone.
    s.end_turn();
    assert_eq!(s.view("p1").hidden_targets, Some(named));
}

#[test]
fn r10370006_i6_still_fires_on_any_other_hidden_card_a_premove_names() {
    let (s, trap) = waiting_on_a_trap();
    let honest = s.view("p1");
    let fires_on = |id: &str, change: &dyn Fn(&mut PlayerView)| {
        let mut view = honest.clone();
        change(&mut view);
        let found = hidden_information_violations(s.state(), P1, &view, &s.offered("p1"));
        assert!(
            found.iter().any(|line| line.contains("in the view") && line.contains(&format!("\"{id}\""))),
            "{id}: {found:?}"
        );
    };
    let rival = &s.state().players[P2];
    for hidden in [&rival.hand[0].id, &rival.library[0].id, &s.state().players[P1].library[0].id] {
        // Named by a premove alone, then by `hiddenTargets` as well.
        fires_on(hidden, &|view| *premove_targets(view)[0] = hidden.clone());
        fires_on(hidden, &|view| {
            *premove_targets(view)[0] = hidden.clone();
            let named = view.hidden_targets.as_mut().expect("the trap");
            let zone = named[0].zone;
            named.push(HiddenTargetView { instance_id: hidden.clone(), zone });
        });
    }
    // The trap itself: with no entry, with another zone, in an entry no premove needs, and elsewhere in a move.
    fires_on(&trap.id, &|view| view.hidden_targets = None);
    fires_on(&trap.id, &|view| view.hidden_targets.as_mut().expect("the trap")[0].zone.lane = 1);
    fires_on(&trap.id, &|view| view.jlards.as_mut().expect("the mode").premoves = None);
    fires_on(&trap.id, &|view| {
        let attack = ActionBody::Attack { attacker_id: trap.id.clone(), target_id: "hero".to_string() };
        view.jlards.as_mut().and_then(|jlards| jlards.premoves.as_mut()).expect("premoves").push(attack);
    });
}

#[test]
fn s19_a_duel_has_none_of_it() {
    let mut s = scenario(json!({ "p1": { "mana": 5 } }));
    assert!(s.view("p1").jlards.is_none());
    s.expect_refused_with(|s| s.buy(COPPER, false), "no shop");
}

// The verbs of the mode's cards (`effects/jlards.rs`)

/// Player 1's turn with a free Spell that does `cry`, played; its `lock` step Locks the pile it asked for.
fn cast(cry: impl Fn() -> Vec<Effect> + Send + Sync + 'static) -> Scenario {
    const VERB: &str = "jlards-verb";
    let script = Script {
        cry: Some(hook(move |_| cry())),
        resume: indexmap::IndexMap::from([(
            "lock",
            hook(|_| vec![lock_pile(LockPileArgs { pile: None, turns: 1 })]),
        )]),
        ..Script::default()
    };
    let mut s = game(json!({ "p1": { "hand": [SPELL], "library": [SPELL], "mana": 9 } }));
    super::fixture(&mut s, VERB, CardType::Spell, script, None);
    super::in_hand(&mut s, VERB, P1);
    s.set_valor(P1, 1, 0).set_valor(P2, 3, 0).play(VERB, Value::Null);
    s
}

fn amount(amount: i32) -> JlardsAmountArgs {
    JlardsAmountArgs { amount, player: None }
}

#[test]
fn s19_3_a_card_gives_buys_a_cheaper_purchase_and_one_to_the_hand() {
    let mut s = cast(|| {
        vec![
            gain_buys(amount(2)),
            discount_next_buy(amount(1)),
            discount_next_buy(amount(1)),
            next_buy_to_hand(),
        ]
    });
    assert_eq!(buys_of(s.state(), P1), 3);
    s.stock(JLORE, 2);
    let pile = |s: &Scenario| s.view("p1").jlards.expect("the mode").piles.pop().expect("a pile");
    assert_eq!((pile(&s).price, pile(&s).radiant_price), (5, Some(12)));
    s.buy(JLORE, false).expect_mana("p1", 4);
    assert_eq!(count_of(&s.hand("p1"), JLORE), 1);
    assert_eq!(pile(&s).price, 7, "the next one costs what it did");
}

#[test]
fn s19_3_a_card_locks_the_pile_its_player_picks_until_the_enemys_turn_has_ended() {
    let mut s = cast(|| {
        let step = "lock".to_string();
        vec![choose_pile(ChoosePileArgs { step, ..ChoosePileArgs::default() })]
    });
    assert_eq!(s.prompt_modes().len(), 19, "every pile that holds copies");
    s.answer(json!([SILVER]));
    assert_eq!(s.count("pileLocked"), 1);
    s.expect_refused_with(|s| s.buy(SILVER, false), "Locked");
    s.end_turn();
    s.state_mut().players[P2].mana.current = 5;
    s.expect_refused_with(|s| s.buy(SILVER, false), "Locked");
    s.end_turn();
    s.state_mut().players[P1].mana.current = 5;
    s.buy(SILVER, false);
}

#[test]
fn s19_4_a_card_steals_no_more_valor_than_there_is() {
    let s = cast(|| vec![steal_valor(StealValorArgs { amount: 5 })]);
    assert_eq!((valor_of(s.state(), P1), valor_of(s.state(), P2)), (4, 0));
}

#[test]
fn s19_1_a_card_gains_cards_into_a_graveyard_a_hand_or_the_top_of_a_library() {
    let s = cast(|| {
        let gain = |to: GainTo, player: Option<PlayerSpec>| {
            gain_card(GainCardArgs { def_id: PIG.to_string(), radiant: None, player, to })
        };
        vec![
            gain(GainTo::Graveyard, None),
            gain(GainTo::Hand, None),
            gain(GainTo::LibraryTop, None),
            gain(GainTo::Graveyard, Some(PlayerSpec::Enemy)),
        ]
    });
    let pigs = |player: &str, zone: &str| count_of(&s.pile(player, zone), PIG);
    assert_eq!((pigs("p1", "graveyard"), pigs("p1", "hand"), pigs("p1", "library")), (1, 1, 1));
    assert_eq!(pigs("p2", "graveyard"), 1);
    assert_eq!(s.pile("p1", "library")[0].def_id, PIG);
}

// The shop's wholeness (I36, R10743000)

/// Turn 1 with a free take verb for `pile` in hand: played, it takes `copies` without buying.
fn take_setup(pile: &str, copies: i32) -> Scenario {
    const VERB: &str = "jlards-take-verb";
    let pile = pile.to_string();
    let mut s = game(json!({ "p1": { "hand": [SPELL], "library": [SPELL], "mana": 9 } }));
    super::fixture(
        &mut s,
        VERB,
        CardType::Spell,
        Script {
            cry: Some(hook(move |_| {
                vec![take_from_pile(TakeFromPileArgs {
                    pile: Some(pile.clone()),
                    copies,
                    steal_the_rest: None,
                })]
            })),
            ..Script::default()
        },
        None,
    );
    super::in_hand(&mut s, VERB, P1);
    s
}

/// The I36 findings of one monitored step.
fn pile_findings(monitor: &mut InvariantMonitor, s: &Scenario) -> Vec<String> {
    monitor
        .after(s.last_events(), s.state())
        .into_iter()
        .filter(|message| message.starts_with("I36"))
        .collect()
}

/// The I36 findings of the I14 branches off `s`.
fn branch_pile_findings(monitor: &InvariantMonitor, s: &Scenario) -> Vec<String> {
    monitor
        .listed_findings(s.state(), reduce)
        .into_iter()
        .map(|finding| finding.message)
        .filter(|message| message.contains(": I36 "))
        .collect()
}

#[test]
fn r10743000_scripted_buy_and_take_hold_the_piles() {
    let mut s = take_setup(SILVER, 2);
    let mut monitor = create_invariant_monitor(s.state());
    s.play("jlards-take-verb", Value::Null);
    assert_eq!(s.count("pileTaken"), 1, "the take is recorded");
    assert_eq!(count_of(&s.pile("p1", "hand"), SILVER), 2, "the copies are in hand");
    assert_eq!(monitor.hidden(s.state()), Vec::<String>::new(), "the take names only its public pile (I6)");
    assert_eq!(pile_findings(&mut monitor, &s), Vec::<String>::new(), "the take holds the piles");
    s.buy(COPPER, false);
    assert_eq!(pile_findings(&mut monitor, &s), Vec::<String>::new(), "the buy holds the piles");
    assert!(!legal_actions(s.state(), P1).is_empty(), "there are branches to probe");
    assert_eq!(branch_pile_findings(&monitor, &s), Vec::<String>::new(), "I14 branches hold the piles");
}

#[test]
fn r10743000_a_reset_deals_the_piles_again_and_its_takes_are_forgotten() {
    let mut s = take_setup(SILVER, 2);
    let mut monitor = create_invariant_monitor(s.state());
    let left_of =
        |s: &Scenario| piles(s.state()).iter().find(|pile| pile.id == SILVER).expect("a silver pile").left;
    let dealt = left_of(&s);
    s.play("jlards-take-verb", Value::Null);
    assert_eq!(pile_findings(&mut monitor, &s), Vec::<String>::new());
    assert_eq!(left_of(&s), dealt - 2);
    // R676: a Glitch's reset goes once the next action settles, in each I14 branch and on the played path.
    // A scenario's opening record is a card game's, so it borrows a real game's of the mode.
    s.state_mut().opening = create_game(&options("i36-reset")).opening;
    s.state_mut().reset_owed = Some(true);
    assert!(!legal_actions(s.state(), P1).is_empty(), "there are branches to probe");
    assert_eq!(branch_pile_findings(&monitor, &s), Vec::<String>::new(), "a branch that resets is whole");
    s.buy(COPPER, false);
    assert_eq!(s.state().resets, Some(1), "the match was reset");
    assert_eq!(left_of(&s), dealt, "the shop was dealt again");
    assert_eq!(pile_findings(&mut monitor, &s), Vec::<String>::new(), "the reset shop is whole");
}

#[test]
fn r10743000_tampered_left_fails_naming_the_pile() {
    let mut s = take_setup(SILVER, 2);
    let mut monitor = create_invariant_monitor(s.state());
    s.play("jlards-take-verb", Value::Null);
    assert_eq!(pile_findings(&mut monitor, &s), Vec::<String>::new());
    s.buy(COPPER, false);
    assert_eq!(pile_findings(&mut monitor, &s), Vec::<String>::new());
    let left_of =
        |s: &Scenario| piles(s.state()).iter().find(|pile| pile.id == SILVER).expect("a silver pile").left;
    let set_left = |s: &mut Scenario, left: i32| {
        let pile =
            s.state_mut().jlards.as_mut().expect("the mode").piles.iter_mut().find(|pile| pile.id == SILVER);
        pile.expect("a silver pile").left = left;
    };
    let whole = left_of(&s);
    set_left(&mut s, whole + 1);
    let found = pile_findings(&mut monitor, &s);
    assert_eq!(found.len(), 1, "one pile up is one finding");
    assert!(found[0].contains(SILVER), "it names the pile: {}", found[0]);
    set_left(&mut s, whole - 1);
    let found = pile_findings(&mut monitor, &s);
    assert_eq!(found.len(), 1, "one pile down is one finding");
    assert!(found[0].contains(SILVER), "it names the pile: {}", found[0]);
    set_left(&mut s, -1);
    let found = pile_findings(&mut monitor, &s);
    assert_eq!(found.len(), 1, "below none is one finding");
    assert!(found[0].contains(SILVER), "it names the pile: {}", found[0]);
}

// Whole games

/// More actions than any random game takes; a game past it never ends.
const ACTION_LIMIT: usize = 6_000;
/// Out of ten moves with a purchase on offer, how many are one.
const BUYS_IN_TEN: usize = 6;

/// The test's own draws, apart from the game's.
pub(super) struct Dice(pub(super) u64);

impl Dice {
    pub(super) fn below(&mut self, count: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) as usize) % count
    }
}

pub(super) fn options(seed: &str) -> CreateGameOptions {
    options_at(seed, JlardsSetup::default().complexity)
}

pub(super) fn options_at(seed: &str, complexity: u8) -> CreateGameOptions {
    CreateGameOptions {
        seed: seed.to_string(),
        jlards: Some(JlardsSetup::at(complexity)),
        ..CreateGameOptions::default()
    }
}

pub(super) fn picked(state: &GameState, seat: PlayerId, dice: &mut Dice) -> ActionBody {
    let offered: Vec<ActionBody> = legal_actions(state, seat)
        .into_iter()
        .filter(|action| {
            !matches!(
                action.action_type(),
                ActionType::Concede | ActionType::OfferDraw | ActionType::AnswerDraw | ActionType::Emote
            )
        })
        .collect();
    assert!(!offered.is_empty(), "nothing to do for {seat:?} on turn {}", state.turn);
    let buys: Vec<&ActionBody> =
        offered.iter().filter(|action| action.action_type() == ActionType::Buy).collect();
    if !buys.is_empty() && dice.below(10) < BUYS_IN_TEN {
        return buys[dice.below(buys.len())].clone();
    }
    offered[dice.below(offered.len())].clone()
}

/// The game of `seed` played to its end; panics on a refusal or a game that does not end.
fn played(seed: usize) -> GameState {
    played_at(seed, JlardsSetup::default().complexity, &|_| {})
}

/// `played` at a level, `each` reading every state of the game.
pub(super) fn played_at(seed: usize, complexity: u8, each: &dyn Fn(&GameState)) -> GameState {
    jackioh_cards::register_all();
    let setup = options_at(&format!("jlards-{seed}"), complexity);
    let mut dice = Dice(seed as u64 + 1);
    let mut state = begin_game(&create_game(&setup)).state;
    let mut log: Vec<Action> = Vec::new();
    while state.result.is_none() {
        assert!(log.len() < ACTION_LIMIT, "seed {seed}: no end by turn {}", state.turn);
        let seat = seat_to_act(&state).expect("a live game waits for a seat");
        let action = Action::new(picked(&state, seat, &mut dice), seat, format!("a{}", log.len()));
        let done = reduce(&state, &action);
        assert!(
            done.error.is_none(),
            "seed {seed}, turn {}: {action:?} refused: {:?}",
            state.turn,
            done.error
        );
        log.push(action);
        state = done.state;
        each(&state);
    }
    let folded =
        fold(&ReplayInput { seed: setup.seed.clone(), jlards: setup.jlards, log, ..ReplayInput::default() });
    assert_eq!(hash_state(&folded.state), hash_state(&state), "seed {seed} replays to itself");
    state
}

/// Games of a pull request's run.
const GAMES: usize = 40;
/// Games of the daily sweep.
const DAILY_GAMES: usize = 1_000;

/// Plays `seeds` and answers how they ended.
fn sweep(seeds: std::ops::Range<usize>) -> BTreeMap<String, usize> {
    let mut reasons: BTreeMap<String, usize> = BTreeMap::new();
    for seed in seeds {
        let state = played(seed);
        let result = state.result.expect("the game ended");
        *reasons.entry(result.reason.as_str().to_string()).or_default() += 1;
    }
    reasons
}

#[test]
fn s19_random_games_end_and_replay_to_the_same_hash() {
    let reasons = sweep(0..GAMES);
    assert_eq!(reasons.values().sum::<usize>(), GAMES, "{reasons:?}");
    assert!(reasons.contains_key("valor"), "no game was won by Valor: {reasons:?}");
}

#[test]
#[ignore = "daily: a thousand games; s19_random_games_end_and_replay_to_the_same_hash plays forty of them"]
fn s19_a_thousand_random_games_end_and_replay_to_the_same_hash() {
    let reasons = sweep(GAMES..GAMES + DAILY_GAMES);
    assert_eq!(reasons.values().sum::<usize>(), DAILY_GAMES, "{reasons:?}");
}
