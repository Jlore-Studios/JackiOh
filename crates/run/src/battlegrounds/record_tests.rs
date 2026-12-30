//! R9259001 and R9259002: what a placed seat leaves its host.

use std::collections::BTreeSet;

use super::testing::{Lobby, QUIET_HERO, STRONG, botted};
use super::{
    BG_TRIBES, BgAction, BgCard, BgCardCount, BgPhase, BgSeatRecord, BgSeen, BgStatKind, BgStep, BgTribe,
    bg_bot_action, bg_record,
};
use crate::config::BG_AUGMENT_ROUNDS;

const OTHER_HERO: &str = "bg-hero-ky";
const AUGMENT: &str = "bg-aug-extra-shelf";
const OTHER_AUGMENT: &str = "bg-aug-window-shopping";

fn record(lobby: &Lobby, seat: usize) -> BgSeatRecord {
    bg_record(&lobby.state, &lobby.content, seat).expect("a placed seat")
}

fn count(record: &BgSeatRecord, kind: BgStatKind, id: &str) -> Option<(bool, i32, i32)> {
    let mut found = record
        .counts
        .iter()
        .filter(|count| count.kind == kind && count.id == id);
    let count = found.next().map(|count| (count.used, count.offers, count.picks));
    assert!(found.next().is_none(), "{id} counted once");
    count
}

fn taken(seat: usize) -> BgStep {
    BgStep::Seat { seat, bot: Some(3) }
}

#[test]
fn r9259001_a_shop_counts_what_it_deals_and_what_is_bought_and_a_kept_one_counts_once() {
    let mut lobby = Lobby::new("shop", 8);
    let dealt = |lobby: &Lobby| -> i32 { lobby.seat(0).seen.values().map(|seen| seen.offers).sum() };
    let shown = |lobby: &Lobby| lobby.seat(0).shop.units.len() as i32 + 2;
    let first = shown(&lobby);
    assert_eq!(dealt(&lobby), first);
    let unit = lobby.seat(0).shop.units[0].clone();
    lobby.act(0, BgAction::Buy { uid: unit.uid });
    let seen = lobby.seat(0).seen[&unit.id];
    assert_eq!((seen.picks, seen.played), (1, false));
    lobby.act(0, BgAction::Freeze { on: true });
    let kept = lobby.seat(0).shop.units.len() as i32 + 2;
    lobby.next_shop();
    assert_eq!(dealt(&lobby), first + shown(&lobby) - kept);
    let before = dealt(&lobby);
    lobby.seat_mut(0).gold = 10;
    lobby.act(0, lobby.refresh());
    assert_eq!(dealt(&lobby), before + shown(&lobby));
}

#[test]
fn r9259001_nothing_counts_while_a_bot_has_the_seat() {
    let mut lobby = Lobby::new("away", 8);
    lobby.step(&taken(0));
    let before = lobby.seat(0).seen.clone();
    lobby.next_shop();
    let unit = lobby.seat(0).shop.units[0].clone();
    lobby.act(0, BgAction::Buy { uid: unit.uid });
    assert_eq!(lobby.seat(0).seen, before);
    let kept = lobby.seat(0).shop.units[0].clone();
    lobby.step(&BgStep::Seat { seat: 0, bot: None });
    lobby.seat_mut(0).gold = 10;
    lobby.act(0, BgAction::Buy { uid: kept.uid });
    lobby.act(0, BgAction::Concede);
    let (_, offers, picks) = count(&record(&lobby, 0), BgStatKind::Unit, &kept.id).expect("bought");
    assert!(picks == 1 && offers >= picks, "never picked more than offered");
}

#[test]
fn r9259001_a_seat_leaves_its_place_its_warband_and_a_count_a_card() {
    let mut lobby = Lobby::new("record", 8);
    lobby.seat_mut(0).augments = vec![super::BgHeld {
        id: AUGMENT.into(),
        ..super::BgHeld::default()
    }];
    let token = lobby
        .content
        .units
        .values()
        .find(|unit| unit.token)
        .expect("a token");
    let token = token.id.clone();
    for (id, lane) in [STRONG[0], STRONG[1], &token, STRONG[0]].into_iter().zip(1..) {
        lobby.field(0, id, lane);
    }
    let backrow = lobby.content.backrow.keys().next().expect("a card").clone();
    let spell = lobby
        .content
        .spells
        .values()
        .find(|spell| spell.rules.iter().all(|rule| rule.target.is_none()))
        .expect("a spell with no target");
    let spell = spell.id.clone();
    lobby.seat_mut(0).seen.clear();
    let uid = lobby.give(0, &backrow);
    lobby.play(0, uid, 1, None);
    lobby.cast(0, &spell, None);
    lobby.seat_mut(0).seen.insert(
        "bg-krul".into(),
        BgSeen {
            offers: 3,
            picks: 2,
            played: false,
        },
    );
    // "bg-gone" is an id a game kept from an older build.
    for (id, picks) in [
        (QUIET_HERO, 1),
        (OTHER_HERO, 0),
        (AUGMENT, 1),
        (OTHER_AUGMENT, 0),
        ("bg-gone", 0),
    ] {
        let seen = BgSeen {
            offers: 1,
            picks,
            played: false,
        };
        lobby.seat_mut(0).seen.insert(id.into(), seen);
    }
    assert_eq!(bg_record(&lobby.state, &lobby.content, 0), None, "it still plays");
    lobby.act(0, lobby.ready());
    lobby.end();
    let tribe = lobby.seat(0).tribe;
    lobby.end();
    lobby.act(0, BgAction::Concede);

    let left = record(&lobby, 0);
    assert_eq!((left.place, left.rounds, left.by_bot), (8, 1, false));
    assert_eq!(left.hero.as_deref(), Some(QUIET_HERO));
    assert_eq!(left.finish.augments, [AUGMENT]);
    let fielded: Vec<&str> = left.finish.units.iter().map(|unit| unit.id.as_str()).collect();
    assert_eq!(fielded, [STRONG[0], STRONG[1], &token, STRONG[0]]);

    assert_eq!(count(&left, BgStatKind::Hero, QUIET_HERO), Some((true, 1, 1)));
    assert_eq!(count(&left, BgStatKind::Hero, OTHER_HERO), Some((false, 1, 0)));
    assert_eq!(count(&left, BgStatKind::Augment, AUGMENT), Some((true, 1, 1)));
    assert_eq!(
        count(&left, BgStatKind::Augment, OTHER_AUGMENT),
        Some((false, 1, 0))
    );
    assert!(count(&left, BgStatKind::Unit, STRONG[0]).expect("fielded").0);
    assert_eq!(
        count(&left, BgStatKind::Unit, "bg-krul"),
        Some((false, 3, 2)),
        "not at the end"
    );
    assert_eq!(
        count(&left, BgStatKind::Unit, &token),
        None,
        "a token is no card of the shop"
    );
    assert!(count(&left, BgStatKind::Backrow, &backrow).expect("set").0);
    assert!(count(&left, BgStatKind::Spell, &spell).expect("cast").0);
    assert!(
        left.counts.iter().all(|count| count.id != "bg-gone"),
        "no entry of this build's"
    );
    let tribes: Vec<&BgCardCount> = left
        .counts
        .iter()
        .filter(|count| count.kind == BgStatKind::Tribe)
        .collect();
    assert_eq!(tribes.len(), usize::from(tribe.is_some()));
    assert!(tribes.iter().all(|count| count.used && count.offers == 0));
}

#[test]
fn r9259001_who_leaves_a_shop_leaves_the_tribe_of_the_board_they_leave() {
    let mut lobby = Lobby::new("tribe", 8);
    let human = lobby
        .content
        .units
        .values()
        .find(|unit| unit.tribes == [BgTribe::Human] && !unit.token)
        .expect("a Human");
    let human = human.id.clone();
    lobby.field(0, &human, 1);
    lobby.act(0, BgAction::Concede);
    let left = record(&lobby, 0);
    assert_eq!(count(&left, BgStatKind::Tribe, "Human"), Some((true, 0, 0)));
    assert_eq!(left.finish.units[0].id, human);
    assert_eq!((left.rounds, left.is_public()), (0, false), "it played no round");
}

/// R9946000: an all-All final warband counts its place under All, in a row of its own.
#[test]
fn r9946000_an_all_all_warband_counts_its_place_under_all() {
    let mut lobby = Lobby::new("all", 8);
    lobby.field(0, "bg-tatches-the-totem", 1);
    lobby.field(0, "bg-genn", 2);
    lobby.act(0, BgAction::Concede);
    let left = record(&lobby, 0);
    assert_eq!(left.finish.units.len(), 2);
    assert_eq!(count(&left, BgStatKind::Tribe, "All"), Some((true, 0, 0)));
    let tribes: Vec<&BgCardCount> = left
        .counts
        .iter()
        .filter(|count| count.kind == BgStatKind::Tribe)
        .collect();
    assert_eq!(tribes.len(), 1, "not in all five");
}

#[test]
fn r9259001_a_pick_the_clock_or_a_bot_makes_is_nobodys() {
    // The heroes: one picks, one lets the clock do it, one a bot has.
    let mut lobby = botted("heroes", 8);
    for seat in [0, 1] {
        lobby.step(&BgStep::Seat { seat, bot: None });
    }
    for seat in [0, 2] {
        let id = lobby.seat(seat).hero_offer[1].clone();
        lobby.act(seat, BgAction::PickHero { id });
    }
    lobby.end();
    let offered = |lobby: &Lobby, seat: usize, ids: &[String]| -> Vec<(i32, i32)> {
        let seen = |id| {
            lobby
                .seat(seat)
                .seen
                .get(id)
                .map(|seen| (seen.offers, seen.picks))
        };
        ids.iter().filter_map(seen).collect()
    };
    let heroes = lobby.seat(0).hero_offer.clone();
    let mut wanted = vec![(1, 0); heroes.len()];
    wanted[1].1 = 1;
    assert_eq!(offered(&lobby, 0, &heroes), wanted);
    for seat in [1, 2] {
        let heroes = lobby.seat(seat).hero_offer.clone();
        assert!(offered(&lobby, seat, &heroes).is_empty());
    }

    // The augments, whose bot goes before the game does.
    let mut lobby = Lobby::new("augments", 8);
    lobby.reach(BG_AUGMENT_ROUNDS[0]);
    lobby.step(&taken(2));
    let options = |lobby: &Lobby, seat: usize| lobby.seat(seat).offer.clone().expect("an offer").options;
    let first = options(&lobby, 0);
    lobby.act(0, BgAction::SwapAugment { id: first[0].clone() });
    let mut shown = options(&lobby, 0);
    lobby.act(0, BgAction::PickAugment { id: shown[0].clone() });
    shown.push(first[0].clone());
    let clocks = options(&lobby, 1);
    let mut bots = options(&lobby, 2);
    lobby.act(2, BgAction::SwapAugment { id: bots[0].clone() });
    bots.extend(options(&lobby, 2));
    lobby.act(
        2,
        BgAction::PickAugment {
            id: options(&lobby, 2)[0].clone(),
        },
    );
    lobby.step(&BgStep::Seat { seat: 2, bot: None });
    lobby.next_shop();
    let mut wanted = vec![(1, 0); shown.len()];
    wanted[0].1 = 1;
    assert_eq!(offered(&lobby, 0, &shown), wanted);
    assert!(offered(&lobby, 1, &clocks).is_empty());
    assert!(offered(&lobby, 2, &bots).is_empty());
    for seat in [1, 2] {
        lobby.act(seat, BgAction::Concede);
        let held = lobby.seat(seat).augments[0].id.clone();
        let count = count(&record(&lobby, seat), BgStatKind::Augment, &held);
        assert_eq!(count, Some((true, 0, 0)), "its place counts, being held");
    }
}

#[test]
fn r9259002_a_round_counts_once_its_own_person_did_something_in_its_shop() {
    let mut lobby = Lobby::new("rounds", 8);
    let shop = |lobby: &mut Lobby, acting: &[usize]| {
        for seat in acting {
            lobby.act(*seat, lobby.ready());
        }
        lobby.next_shop();
    };
    shop(&mut lobby, &[0, 1]);
    // Seat 2 never did a thing, and a bot has it from here on.
    lobby.step(&taken(0));
    lobby.step(&taken(2));
    shop(&mut lobby, &[0, 1, 2]);
    lobby.step(&BgStep::Seat { seat: 0, bot: None });
    let unit = lobby.seat(1).shop.units[0].uid;
    lobby.act(1, BgAction::Buy { uid: unit });
    shop(&mut lobby, &[0, 1]);
    // However much was done in one, and nothing for one only sat through or for a fight watched.
    lobby.end();
    lobby.act(1, lobby.ready());
    lobby.end();
    assert_eq!([0, 1, 2, 3].map(|seat| lobby.seat(seat).rounds), [2, 3, 0, 0]);
    for seat in [0, 1, 2, 3] {
        lobby.act(seat, BgAction::Concede);
    }
    let left = [0, 1, 2, 3].map(|seat| record(&lobby, seat));
    assert_eq!(
        left.each_ref().map(|left| left.by_bot),
        [false, false, true, false]
    );
    assert_eq!(
        left.each_ref().map(BgSeatRecord::is_public),
        [true, true, false, false]
    );
}

#[test]
fn r9259001_every_count_names_an_entry_and_the_kinds_name_themselves() {
    let mut lobby = Lobby::new("whole", 8);
    while lobby.state.phase != BgPhase::Over {
        let act = |seat| Some((seat, bg_bot_action(&lobby.state, &lobby.content, seat, 3)?));
        match (0..8).find_map(act) {
            Some((seat, action)) => lobby.act(seat, action),
            None => lobby.end(),
        }
    }
    let mut places = BTreeSet::new();
    for seat in 0..lobby.state.seats.len() {
        let left = record(&lobby, seat);
        places.insert(left.place);
        for count in &left.counts {
            let content = &lobby.content;
            let known = match count.kind {
                BgStatKind::Hero => content.heroes.contains_key(&count.id),
                BgStatKind::Unit => content.units.contains_key(&count.id),
                BgStatKind::Backrow => content.backrow.contains_key(&count.id),
                BgStatKind::Spell => content.spells.contains_key(&count.id),
                BgStatKind::Augment => content.augments.contains_key(&count.id),
                BgStatKind::Tribe => BG_TRIBES
                    .iter()
                    .chain([BgTribe::All].iter())
                    .any(|tribe| serde_json::to_value(tribe).expect("json") == count.id.as_str()),
            };
            assert!(known, "{count:?}");
            assert!(count.used || count.offers > 0, "{count:?}");
            assert!((0..=count.offers).contains(&count.picks), "{count:?}");
        }
    }
    assert_eq!(places, (1..=8).collect());
    for kind in BgStatKind::ALL {
        assert_eq!(serde_json::to_value(kind).expect("json"), kind.as_str());
    }
}

/// Seat 0 of a lobby of two with `hero`, rich, and nothing counted yet.
fn with_hero(hero: &str) -> Lobby {
    let mut lobby = Lobby::new("hero", 2);
    assert!(lobby.content.heroes.contains_key(hero), "{hero}");
    let own = lobby.seat_mut(0);
    own.hero = Some(hero.into());
    own.gold = 100;
    own.seen.clear();
    lobby
}

/// What seat 0's person was offered of `id`, and took.
fn counted(lobby: &Lobby, id: &str) -> Option<(i32, i32)> {
    let seen = lobby.seat(0).seen.get(id)?;
    Some((seen.offers, seen.picks))
}

#[test]
fn r9259001_a_unit_traded_with_the_shop_counts_once_each_way() {
    const GIVEN: &str = "bg-arm-of-the-jempire";
    for clock in [false, true] {
        let mut lobby = with_hero("bg-hero-silly-silas");
        let token = lobby.field(0, "bg-runt", 1);
        let given = lobby.field(0, GIVEN, 2);
        lobby.with(|table| {
            for card in std::mem::take(&mut table.seat_mut(0).shop.units) {
                table.give_back(&card);
            }
        });
        let shown = ["bg-direwolf", "bg-lone-drifter"];
        for id in shown {
            lobby.show(0, id);
        }
        lobby.seat_mut(0).seen = shown
            .map(|id| {
                let seen = BgSeen {
                    offers: 1,
                    ..BgSeen::default()
                };
                (id.to_string(), seen)
            })
            .into();
        lobby.act(0, lobby.power(Some(given)));
        let taken = lobby.seat(0).finds[0].options[0].clone();
        let other = shown.into_iter().find(|id| *id != taken.id).expect("the other");
        if clock {
            lobby.end();
            assert_eq!(counted(&lobby, &taken.id), Some((1, 0)), "the clock's pick");
            continue;
        }
        lobby.act(0, BgAction::PickFind { uid: taken.uid });
        assert_eq!(counted(&lobby, &taken.id), Some((1, 1)));
        assert_eq!(
            counted(&lobby, other),
            Some((1, 0)),
            "back in the shop, no new offer"
        );
        assert_eq!(counted(&lobby, GIVEN), Some((1, 0)));
        lobby.act(0, BgAction::Buy { uid: given });
        assert_eq!(counted(&lobby, GIVEN), Some((1, 1)));

        // A token stands in a shop only this way.
        let own = lobby.seat_mut(0);
        (own.power_uses, own.power_round) = (0, 0);
        lobby.show(0, "bg-spikey-steven");
        lobby.act(0, lobby.power(Some(token)));
        let uid = lobby.seat(0).finds[0].options[0].uid;
        lobby.act(0, BgAction::PickFind { uid });
        lobby.act(0, BgAction::Buy { uid: token });
        assert_eq!(counted(&lobby, "bg-runt"), Some((1, 1)));
        lobby.act(0, BgAction::Concede);
        assert_eq!(count(&record(&lobby, 0), BgStatKind::Unit, "bg-runt"), None);
    }
}

#[test]
fn r9259001_a_potion_cast_as_it_is_picked_counts_for_nothing() {
    let mut lobby = with_hero("bg-hero-jazakus");
    lobby.act(0, lobby.power(None));
    let uid = lobby.seat(0).finds[0].options[0].uid;
    lobby.act(0, BgAction::PickFind { uid });
    // Nor does a token spell cast from the hand.
    let unit = lobby.field(0, STRONG[0], 1);
    lobby.cast(0, "bg-normal-grape", Some(unit));
    lobby.end();
    lobby.act(0, BgAction::Concede);
    let left = record(&lobby, 0);
    assert_eq!(left.rounds, 1);
    assert!(
        left.counts.iter().all(|count| count.kind != BgStatKind::Spell),
        "{:?}",
        left.counts
    );
}

#[test]
fn r9259002_a_hero_power_is_an_action_and_what_the_lobby_does_is_none() {
    let mut lobby = with_hero("bg-hero-jazakus");
    lobby.act(0, lobby.power(None));
    // Its find is left for the clock.
    lobby.end();
    assert_eq!([0, 1].map(|seat| lobby.seat(seat).rounds), [1, 0]);

    // Rules that work on their own, and picks the clock settles: an augment's and a find's.
    let mut lobby = with_hero("bg-hero-gary");
    lobby.reach(BG_AUGMENT_ROUNDS[0]);
    lobby.seat_mut(0).seen.clear();
    let pick = super::content::BgPick {
        kind: super::content::BgKind::Unit,
        tiers: super::content::BgTiers::Tavern,
        filter: super::content::BgFilter::default(),
        perfect: false,
    };
    lobby.with(|table| table.find(0, &pick));
    lobby.end();
    assert!(lobby.seat(0).offer.is_none() && lobby.seat(0).finds.is_empty());
    assert_eq!(lobby.seat(0).rounds, 0);
    assert!(lobby.seat(0).seen.is_empty(), "{:?}", lobby.seat(0).seen);
}

#[test]
fn r9259001_a_unit_the_bunk_bed_lends_is_the_last_warbands_sixth() {
    const LENT: &str = "bg-spikey-steven";
    let mut lobby = with_hero(QUIET_HERO);
    lobby.seat_mut(0).augments = vec![super::BgHeld {
        id: "bg-aug-bunk-bed".into(),
        ..super::BgHeld::default()
    }];
    lobby.field_strong(0);
    let board = lobby.seat(0).board.iter().flatten().count();
    assert_eq!(board, 5);
    lobby.give(0, LENT);
    lobby.act(0, lobby.ready());
    lobby.end();
    lobby.end();
    lobby.act(0, BgAction::Concede);
    let left = record(&lobby, 0);
    assert_eq!(left.finish.units.len(), 6);
    assert_eq!(left.finish.units.iter().filter(|unit| unit.id == LENT).count(), 1);
    assert_eq!(count(&left, BgStatKind::Unit, LENT), Some((true, 0, 0)));
}

/// What the backrow and the tavern spells do to a shop, a price or a hand (issue #9254): `(offers, picks)` of `id`.
#[test]
fn r9259001_a_kept_a_cheaper_and_a_copied_card_count_as_any_other() {
    let seen = |lobby: &Lobby, id: &str| {
        let seen = lobby.seat(0).seen.get(id).copied().unwrap_or_default();
        (seen.offers, seen.picks)
    };
    let mut lobby = Lobby::new("rain check", 2);
    lobby.seat_mut(0).health = 40;
    lobby.seat_mut(0).gold = 90;
    // Rain Check: shown once, though it is in this shop, the refreshed one and the next.
    let kept = lobby.seat(0).shop.units[0].clone();
    lobby.seat_mut(0).seen.clear();
    lobby.cast(0, "bg-rain-check", Some(kept.uid));
    assert_eq!(
        seen(&lobby, "bg-rain-check"),
        (0, 0),
        "given and not bought, then cast"
    );
    assert!(lobby.seat(0).seen["bg-rain-check"].played);
    lobby.seat_mut(0).seen.clear();
    let mut others = BTreeSet::new();
    let mut look = |lobby: &Lobby| {
        let named = |card: &&BgCard| card.id == kept.id && card.uid != kept.uid;
        others.extend(lobby.seat(0).shop.units.iter().filter(named).map(|card| card.uid));
        assert_eq!(
            seen(lobby, &kept.id),
            (others.len() as i32, 0),
            "only the others are new"
        );
    };
    lobby.act(0, lobby.refresh());
    look(&lobby);
    lobby.next_shop();
    look(&lobby);
    lobby.seat_mut(0).gold = 90;
    lobby.act(0, BgAction::Buy { uid: kept.uid });
    assert_eq!(seen(&lobby, &kept.id).1, 1, "for less gold");

    // A backrow card for less gold and a spell, each shown once and bought once.
    lobby.seat_mut(0).seen.clear();
    lobby.act(0, lobby.refresh());
    lobby.seat_mut(0).backrow_less = 1;
    let shop = &lobby.seat(0).shop;
    for card in [&shop.backrow, &shop.spell].map(|card| card.clone().expect("it is dealt")) {
        assert_eq!(seen(&lobby, &card.id), (1, 0), "{}", card.id);
        lobby.act(0, BgAction::Buy { uid: card.uid });
        assert_eq!(seen(&lobby, &card.id), (1, 1), "{}", card.id);
    }

    // What Shadowstep adds after the fight, and what a spell's find shows and gives, are neither.
    let mut lobby = Lobby::new("copies", 2);
    lobby.seat_mut(0).health = 40;
    lobby.seat_mut(0).tier = 3;
    lobby.field_strong(1);
    let human = lobby.field(0, "bg-spikey-steven", 1);
    let step = lobby.give(0, "bg-shadowstep");
    lobby.play(0, step, 1, None);
    lobby.seat_mut(0).seen.clear();
    lobby.with(|table| table.seat_mut(0).shop.frozen = true);
    lobby.next_shop();
    assert_eq!(lobby.seat(0).hand[0].id, "bg-spikey-steven");
    assert_eq!(seen(&lobby, "bg-spikey-steven"), (0, 0));
    lobby.seat_mut(0).seen.clear();
    lobby.cast(0, "bg-kys-private-tutor", Some(human));
    let found = lobby.seat(0).finds[0].options[0].clone();
    lobby.act(0, BgAction::PickFind { uid: found.uid });
    let counted: Vec<&String> = lobby.seat(0).seen.keys().collect();
    assert_eq!(counted, ["bg-kys-private-tutor"], "cast, and no more");
}
