//! R9259001 and R9259002: what a placed seat leaves its host.

use std::collections::BTreeSet;

use super::testing::{Lobby, QUIET_HERO, STRONG, botted};
use super::{BG_TRIBES, BgAction, BgCardCount, BgSeatRecord, BgSeen, BgStatKind, BgStep, BgTribe, bg_record};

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
fn r9259001_a_seat_leaves_its_place_its_warband_and_a_count_a_card() {
    let mut lobby = Lobby::new("record", 8);
    lobby.seat_mut(0).hero_offer = vec![QUIET_HERO.into(), "bg-hero-other".into()];
    lobby.seat_mut(0).seen_augments = vec!["bg-aug-extra-shelf".into(), "bg-aug-left".into()];
    lobby.seat_mut(0).augments = vec![super::BgHeld {
        id: "bg-aug-extra-shelf".into(),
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
    lobby.cast(0, &backrow, None);
    lobby.cast(0, &spell, None);
    lobby.seat_mut(0).seen.insert(
        "bg-krul".into(),
        BgSeen {
            offers: 3,
            picks: 2,
            played: false,
        },
    );
    assert_eq!(bg_record(&lobby.state, &lobby.content, 0), None, "it still plays");
    lobby.end();
    let tribe = lobby.seat(0).tribe;
    lobby.end();
    lobby.act(0, BgAction::Concede);

    let left = record(&lobby, 0);
    assert_eq!((left.place, left.rounds, left.by_bot), (8, 1, false));
    assert_eq!(left.hero.as_deref(), Some(QUIET_HERO));
    assert_eq!(left.finish.augments, ["bg-aug-extra-shelf"]);
    let fielded: Vec<&str> = left.finish.units.iter().map(|unit| unit.id.as_str()).collect();
    assert_eq!(fielded, [STRONG[0], STRONG[1], &token, STRONG[0]]);

    assert_eq!(count(&left, BgStatKind::Hero, QUIET_HERO), Some((true, 1, 1)));
    assert_eq!(
        count(&left, BgStatKind::Hero, "bg-hero-other"),
        Some((false, 1, 0))
    );
    assert_eq!(
        count(&left, BgStatKind::Augment, "bg-aug-extra-shelf"),
        Some((true, 1, 1))
    );
    assert_eq!(
        count(&left, BgStatKind::Augment, "bg-aug-left"),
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

#[test]
fn r9259002_only_the_rounds_its_own_person_played_count() {
    let mut lobby = Lobby::new("rounds", 8);
    lobby.next_shop();
    lobby.step(&taken(0));
    lobby.next_shop();
    lobby.step(&BgStep::Seat { seat: 0, bot: None });
    lobby.next_shop();
    assert_eq!((lobby.seat(0).rounds, lobby.seat(1).rounds), (2, 3));
    lobby.step(&taken(0));
    lobby.seat_mut(0).health = 0;
    lobby.seat_mut(0).armor = 0;
    lobby.next_shop();
    let left = record(&lobby, 0);
    assert_eq!((left.rounds, left.by_bot, left.is_public()), (2, true, false));
}

#[test]
fn r9259001_every_count_names_an_entry_and_the_kinds_name_themselves() {
    let mut lobby = botted("whole", 8);
    while lobby.bot_step() {}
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
