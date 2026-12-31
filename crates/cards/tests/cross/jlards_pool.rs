//! Jlore Jlards' pools (§19.3): which cards a shop may sell, how one is dealt, and every card of both
//! pools bought and played in a game of the mode, on both faces.

use std::collections::BTreeSet;

use jackioh_engine::catalog::{find_def, query_cost};
use jackioh_engine::config::{
    JLARDS_DRAFT_CHEAP_PILES, JLARDS_DRAFT_DEAR_PILES, JLARDS_DRAFT_MIDDLING_PILES, JLARDS_DRAFT_OWN_MIN,
    JLARDS_DRAFT_PERMANENT_MIN, JLARDS_DRAFT_PILES, JLARDS_DRAFT_SPELL_MIN, JLARDS_DRAFT_UNIT_MIN,
    JLARDS_GLORY_DISCOVER_COST, JLARDS_PROPHET_LOW_PILES, JLARDS_PROPHET_LOW_PRICE_MAX, JLARDS_PROPHET_PILES,
};
use jackioh_engine::jlards::PileKind;
use jackioh_engine::jlards::deal::{Band, band_of, is_backrow_type};
use jackioh_engine::jlards::pool::{DRAFT_POOL, PROPHET_POOL, draft_copies_of, prophet_copies_of};
use jackioh_engine::testkit::*;
use jackioh_engine::{Action, PlayerId, create_game, legal_actions, reduce, seat_to_act, set_ships};

use super::in_hand;
use super::jlards::{Dice, game, options, picked, piles};

const P1: PlayerId = PlayerId::P1;
const ACOLYTE: &str = "jlorejlards-008";
const SILVER: &str = "jlorejlards-002";
const COPPER: &str = "jlorejlards-001";
const MANA_WELL: &str = "core-006";
const SHEEPISH: &str = "core-041";
const UNIT: &str = "stand-in (1) 2/2";
const SPELL: &str = "stand-in (1) Spell";

/// The issue asks for at least this many cards of the card game in the draft pool.
const DRAFT_FROM_THE_GAME_MIN: usize = 150;
/// The prices a card of the card game may have in a Prophet pile: what a typical game invokes. The mode's own
/// may cost more.
const PROPHET_PRICES: std::ops::RangeInclusive<i32> = 3..=12;
/// The copies a Prophet pile may hold.
const PROPHET_COPIES: std::ops::RangeInclusive<i32> = 1..=2;
/// Shops dealt: enough that every card of both pools is in one.
const SHOPS: usize = 3_000;

fn def(def_id: &str) -> &'static CardDef {
    jackioh_cards::register_all();
    find_def(None, def_id).unwrap_or_else(|| panic!("the pools name {def_id}, which is no card"))
}

/// Every card of both pools.
fn every_pool_card() -> Vec<&'static str> {
    DRAFT_POOL.iter().copied().chain(PROPHET_POOL.iter().map(|row| row.def_id)).collect()
}

#[test]
fn r10373000_the_pools_hold_shipped_cards_and_the_modes_own_each_once() {
    let all = every_pool_card();
    assert_eq!(all.iter().collect::<BTreeSet<_>>().len(), all.len(), "a card is in the pools twice");
    let mut from_the_game = 0;
    for def_id in DRAFT_POOL {
        let card = def(def_id);
        assert!(!card.token, "{def_id} is a token");
        assert!(set_ships(card.set) || card.set == SetName::JloreJlards, "{def_id} is of {:?}", card.set);
        from_the_game += usize::from(set_ships(card.set));
    }
    assert!(from_the_game >= DRAFT_FROM_THE_GAME_MIN, "{from_the_game}");
    for row in PROPHET_POOL {
        let card = def(row.def_id);
        assert!(!card.token && (set_ships(card.set) || card.set == SetName::JloreJlards), "{}", row.def_id);
        let own = card.set == SetName::JloreJlards;
        assert!(own || PROPHET_PRICES.contains(&row.price), "{} costs {}", row.def_id, row.price);
        assert!(PROPHET_COPIES.contains(&prophet_copies_of(card.rarity)), "{}", row.def_id);
    }
    let discovered =
        DRAFT_POOL.iter().filter(|def_id| query_cost(def(def_id)) == JLARDS_GLORY_DISCOVER_COST).count();
    assert!(discovered >= 3, "the first Glory reward offers three: {discovered}");
}

/// What a hand that is never kept, a deck that comes around and cast-on-draw money make useless or endless.
#[test]
fn r10373000_no_pool_card_reads_what_the_mode_does_not_have() {
    const LEFT_OUT: &[&str] = &[
        "reduces cost",
        "for the rest of the game",
        "cast on draw",
        "draw your deck",
        "max mana",
        "fatigue",
        "win the game",
        "lose the game",
        "end the turn",
        "credit",
        "starship",
    ];
    for def_id in every_pool_card() {
        let card = def(def_id);
        if card.set == SetName::JloreJlards {
            continue;
        }
        for face in [&card.base, &card.radiant] {
            let text = face.text.to_lowercase();
            let found: Vec<_> = LEFT_OUT.iter().filter(|words| text.contains(**words)).collect();
            assert!(found.is_empty(), "{def_id} {}: {found:?}", card.name);
        }
    }
}

#[test]
fn r10373001_every_shop_keeps_the_dealing_rules() {
    jackioh_cards::register_all();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for shop in 0..SHOPS {
        let state = create_game(&options(&format!("shop-{shop}")));
        let ids: BTreeSet<&str> = piles(&state).iter().map(|pile| pile.id.as_str()).collect();
        assert_eq!(ids.len(), piles(&state).len(), "shop {shop}: two piles of one card");

        let draft: Vec<_> = piles(&state).iter().filter(|pile| pile.kind == PileKind::Draft).collect();
        let cards: Vec<&CardDef> = draft.iter().map(|pile| def(&pile.def_id)).collect();
        let count = |wanted: &dyn Fn(&CardDef) -> bool| cards.iter().filter(|card| wanted(card)).count();
        let of_band = |band: Band| count(&|card| band_of(query_cost(card)) == band);
        assert_eq!(cards.len(), JLARDS_DRAFT_PILES, "shop {shop}");
        assert_eq!(
            (of_band(Band::Cheap), of_band(Band::Middling), of_band(Band::Dear)),
            (JLARDS_DRAFT_CHEAP_PILES, JLARDS_DRAFT_MIDDLING_PILES, JLARDS_DRAFT_DEAR_PILES),
            "shop {shop}: {ids:?}"
        );
        assert!(count(&|card| card.type_ == CardType::Unit) >= JLARDS_DRAFT_UNIT_MIN, "shop {shop}: {ids:?}");
        assert!(
            count(&|card| card.type_ == CardType::Spell) >= JLARDS_DRAFT_SPELL_MIN,
            "shop {shop}: {ids:?}"
        );
        assert!(
            count(&|card| is_backrow_type(card.type_)) >= JLARDS_DRAFT_PERMANENT_MIN,
            "shop {shop}: {ids:?}"
        );
        assert!(
            count(&|card| card.set == SetName::JloreJlards) >= JLARDS_DRAFT_OWN_MIN,
            "shop {shop}: {ids:?}"
        );
        for (pile, card) in draft.iter().zip(&cards) {
            assert_eq!(
                (pile.price, pile.left),
                (query_cost(card), draft_copies_of(card.rarity)),
                "{}",
                card.id
            );
        }

        let prophets: Vec<_> = piles(&state).iter().filter(|pile| pile.kind == PileKind::Prophet).collect();
        assert_eq!(prophets.len(), JLARDS_PROPHET_PILES);
        let low = prophets.iter().filter(|pile| pile.price <= JLARDS_PROPHET_LOW_PRICE_MAX).count();
        assert_eq!(low, JLARDS_PROPHET_LOW_PILES, "shop {shop}: {ids:?}");

        seen.extend(ids.into_iter().map(str::to_string));
    }
    let never: Vec<_> = every_pool_card().into_iter().filter(|def_id| !seen.contains(*def_id)).collect();
    assert!(never.is_empty(), "in none of {SHOPS} shops: {never:?}");
}

/// The mana a tested player has: the dearest Radiant copy, and the dearest card played, fit in it.
const PURSE: i32 = 40;
/// The questions one action may ask in a row before a card counts as never done asking.
const ANSWERS_IN_A_ROW: usize = 80;

/// `def_id` bought from its own kind of pile, brought around by the deck, drawn and played by a listed action, every
/// question it asks answered from the listed answers; then `moves` random moves by both players.
fn bought_and_played(def_id: &str, radiant: bool, roll: u64, moves: usize) {
    let name = format!("{def_id} (Radiant: {radiant}, roll {roll})");
    let prophet = PROPHET_POOL.iter().any(|row| row.def_id == def_id);
    // Room for a GIGA in lanes 4 and 5, three Humans to Tribute, and something of each kind to aim at.
    let mut s = game(json!({
        "seed": format!("pool-{def_id}-{radiant}-{roll}"),
        "p1": {
            "field": [{ "def": ACOLYTE, "lane": 1 }, { "def": ACOLYTE, "lane": 2 }, { "def": ACOLYTE, "lane": 3 }],
            "backrow": [{ "def": MANA_WELL, "lane": 1 }],
            "mana": PURSE,
        },
        "p2": {
            "field": [{ "def": ACOLYTE, "lane": 1 }, { "def": UNIT, "lane": 2 }, { "def": UNIT, "lane": 4 }],
            "backrow": [{ "def": MANA_WELL, "lane": 1 }, { "def": SHEEPISH, "lane": 2 }],
            "hand": [UNIT, SPELL],
            "library": [COPPER, SILVER, UNIT, SPELL, COPPER, UNIT, SPELL, UNIT],
        },
    }));
    s.stock(def_id, 2);
    if prophet {
        let pile = s
            .state_mut()
            .jlards
            .as_mut()
            .and_then(|jlards| jlards.piles.iter_mut().find(|pile| pile.id == def_id))
            .expect("the pile just stocked");
        pile.kind = PileKind::Prophet;
        s.set_valor(P1, 0, PURSE);
    }
    s.buy(def_id, radiant);
    if !prophet {
        // Nothing else is in the deck, so the next hand is the bought card, off the graveyard.
        s.end_turn().end_turn();
        s.state_mut().players[P1].mana.current = PURSE;
    }
    for spare in [UNIT, SPELL] {
        in_hand(&mut s, spare, P1);
    }
    let bought = s
        .hand("p1")
        .into_iter()
        .find(|card| card.def_id == def_id)
        .unwrap_or_else(|| panic!("{name}: the bought card is not in the hand"));
    assert_eq!(bought.radiant, radiant, "{name}");

    let plays: Vec<ActionBody> = legal_actions(s.state(), P1)
        .into_iter()
        .filter(|action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == bought.id))
        .collect();
    assert!(!plays.is_empty(), "{name}: no way to play it");
    let mut dice = Dice(roll);
    let mut state = s.state().clone();
    let mut next = Some(plays[dice.below(plays.len())].clone());
    let (mut taken, mut answers) = (0, 0);
    while state.result.is_none() && (taken <= moves || state.pending.is_some()) {
        let seat = seat_to_act(&state).unwrap_or_else(|| panic!("{name}: nobody may act"));
        let body = next.take().unwrap_or_else(|| picked(&state, seat, &mut dice));
        answers = if state.pending.is_some() { answers + 1 } else { 0 };
        assert!(answers <= ANSWERS_IN_A_ROW, "{name}: it never stops asking: {:?}", state.pending);
        let done = reduce(&state, &Action::new(body.clone(), seat, format!("pool-{taken}-{answers}")));
        assert!(done.error.is_none(), "{name}: {body:?} refused: {:?}", done.error);
        if taken == 0 && answers == 0 {
            let played = done
                .events
                .iter()
                .any(|event| matches!(event, GameEvent::CardPlayed { def_id: id, .. } if id == def_id));
            assert!(played, "{name}: the play played nothing");
        }
        state = done.state;
        taken += usize::from(answers == 0);
    }
}

/// Random moves after the play: per pull request, and daily with this many different plays of each card.
const MOVES: usize = 6;
const DAILY_MOVES: usize = 120;
const DAILY_ROLLS: u64 = 12;

/// The shares the pools are swept in, so that the sweep runs on as many threads.
const PARTS: usize = 4;

/// Every failure of the share is reported, not the first alone.
fn play_part(part: usize, rolls: std::ops::Range<u64>, moves: usize) {
    let mut failed = Vec::new();
    for def_id in every_pool_card().into_iter().skip(part).step_by(PARTS) {
        for radiant in [false, true] {
            for roll in rolls.clone() {
                let run = std::panic::AssertUnwindSafe(|| bought_and_played(def_id, radiant, roll, moves));
                if std::panic::catch_unwind(run).is_err() {
                    failed.push(format!("{def_id} (Radiant: {radiant}, roll {roll})"));
                }
            }
        }
    }
    assert!(failed.is_empty(), "each panic is printed above: {failed:#?}");
}

#[test]
fn s19_3_every_pool_card_is_bought_and_played_part_1() {
    play_part(0, 0..1, MOVES);
}

#[test]
fn s19_3_every_pool_card_is_bought_and_played_part_2() {
    play_part(1, 0..1, MOVES);
}

#[test]
fn s19_3_every_pool_card_is_bought_and_played_part_3() {
    play_part(2, 0..1, MOVES);
}

#[test]
fn s19_3_every_pool_card_is_bought_and_played_part_4() {
    play_part(3, 0..1, MOVES);
}

#[test]
#[ignore = "daily: DAILY_ROLLS games of DAILY_MOVES a face; s19_3_every_pool_card_is_bought_and_played_part_1 plays one of MOVES"]
fn s19_3_every_pool_card_survives_many_games_part_1() {
    play_part(0, 1..DAILY_ROLLS + 1, DAILY_MOVES);
}

#[test]
#[ignore = "daily: DAILY_ROLLS games of DAILY_MOVES a face; s19_3_every_pool_card_is_bought_and_played_part_2 plays one of MOVES"]
fn s19_3_every_pool_card_survives_many_games_part_2() {
    play_part(1, 1..DAILY_ROLLS + 1, DAILY_MOVES);
}

#[test]
#[ignore = "daily: DAILY_ROLLS games of DAILY_MOVES a face; s19_3_every_pool_card_is_bought_and_played_part_3 plays one of MOVES"]
fn s19_3_every_pool_card_survives_many_games_part_3() {
    play_part(2, 1..DAILY_ROLLS + 1, DAILY_MOVES);
}

#[test]
#[ignore = "daily: DAILY_ROLLS games of DAILY_MOVES a face; s19_3_every_pool_card_is_bought_and_played_part_4 plays one of MOVES"]
fn s19_3_every_pool_card_survives_many_games_part_4() {
    play_part(3, 1..DAILY_ROLLS + 1, DAILY_MOVES);
}
