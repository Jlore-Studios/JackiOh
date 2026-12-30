//! BG8: what each augment does, one test an augment.

use std::collections::BTreeMap;

use jackioh_engine::catalog::registered_catalog;
use jackioh_engine::layers::unit_view;
use jackioh_engine::skirmish::fighters_of;
use jackioh_engine::state::{CardInstance, find_instance};
use jackioh_engine::wire::{AttackHealth, GameEvent, Keyword, KeywordKind, PLAYER_IDS, has_keyword};

use super::content::{
    BG_TRIBES, BgAugmentCategory, BgAugmentTier, BgEffect, BgGrowth, BgTiers, BgTrigger, bg_content,
};
use super::hero_tests::{bodies, fielded, fight_of, rich, seen};
use super::rules::tribes_of;
use super::testing::Lobby;
use super::{BgAction, BgCardView, BgFind, BgFindTo, BgHeld, BgOffer, BgOutcome, BgResult, BgTribe, bg_view};
use crate::config::{BG_AUGMENT_ROUNDS, BG_GOLD_START, BG_SHOP_UNITS, BG_TIER_MAX};

/// A 4/2 Human with no text.
const BODY: &str = "bg-spikey-steven";
/// A 7/7 of no tribe with no text.
const SEVEN: &str = "bg-4-mana-7-7";
/// A 1/1 Beast with no text.
const RUNT: &str = "bg-runt";
/// A 6/16 Beast with Armor 3.
const CLAW: &str = "bg-blackclaw";
const RICH: i32 = 100;

pub(super) fn hold(lobby: &mut Lobby, augment: &str) {
    assert!(lobby.content.augments.contains_key(augment), "{augment}");
    lobby.seat_mut(0).augments.push(BgHeld {
        id: augment.into(),
        ..BgHeld::default()
    });
}

/// Two seats, the first with 100 gold and `augment`.
fn holding(augment: &str) -> Lobby {
    let mut lobby = rich(augment);
    hold(&mut lobby, augment);
    lobby
}

/// `holding` with the tavern at `tier`.
fn holding_at(augment: &str, tier: i32) -> Lobby {
    let mut lobby = holding(augment);
    lobby.seat_mut(0).tier = tier;
    lobby
}

/// Seat 0 as it has just picked `augment` on `round`, its tavern at `tier`.
fn picked(augment: &str, round: i32, tier: i32) -> Lobby {
    let mut lobby = Lobby::new(augment, 2);
    lobby.reach(round);
    lobby.seat_mut(0).tier = tier;
    lobby.seat_mut(0).offer = Some(BgOffer {
        options: vec![augment.into()],
        swapped: vec![false],
    });
    lobby.act(0, BgAction::PickAugment { id: augment.into() });
    lobby
}

fn fire(lobby: &mut Lobby, on: BgTrigger, times: usize) {
    lobby.with(|table| (0..times).for_each(|_| table.fire(0, on, None)));
}

fn attackers(events: &[GameEvent]) -> Vec<&String> {
    let attacks = events.iter().filter_map(|event| match event {
        GameEvent::AttackDeclared { attacker_id, .. } => Some(attacker_id),
        _ => None,
    });
    attacks.collect()
}

const AUGMENTS: [&str; 36] = [
    "stimmycheck",
    "toe-insurance",
    "window-shopping",
    "extra-shelf",
    "bench-press",
    "crash-diet",
    "delivery-window",
    "sore-loser",
    "rainy-day-jar",
    "the-usual",
    "bulk-discount",
    "all-in-on-red",
    "cull",
    "recycling-initiative",
    "hot-hand",
    "severance-package",
    "hostile-takeover",
    "gifted-program",
    "the-back-room",
    "selective-breeding",
    "deal-with-the-devil",
    "closed-for-renovation",
    "main-character",
    "opening-gambit",
    "handyman",
    "last-words",
    "right-of-way",
    "anti-oneshot-policy",
    "reset-the-snare",
    "midlane-menace",
    "one-more-chance",
    "unification-mandate",
    "bunk-bed",
    "double-funeral",
    "star-pupil",
    "punch-card",
];

#[test]
fn bg8_there_are_twelve_augments_a_tier_each_with_a_test() {
    let content = bg_content();
    let here = include_str!("augment_tests.rs");
    for augment in AUGMENTS {
        assert!(
            here.contains(&format!("fn bg8_{}_", augment.replace('-', "_"))),
            "{augment}"
        );
        assert!(
            content.augments.contains_key(&format!("bg-aug-{augment}")),
            "{augment}"
        );
    }
    for tier in [
        BgAugmentTier::Silver,
        BgAugmentTier::Gold,
        BgAugmentTier::Prismatic,
    ] {
        let of = content.augments.values().filter(|augment| augment.tier == tier);
        assert_eq!(of.count(), 12, "{tier:?}");
    }
}

#[test]
fn bg8_stimmycheck_pays_now_and_next_shop_by_the_tier() {
    for (tier, n) in [(1, 2), (2, 3), (6, 7)] {
        let lobby = picked("bg-aug-stimmycheck", 3, tier);
        assert_eq!(
            (lobby.seat(0).gold, lobby.seat(0).next_gold),
            (BG_GOLD_START + 2 + n, n)
        );
    }
}

#[test]
fn bg8_toe_insurance_gives_each_shops_first_trap() {
    let mut lobby = holding("bg-aug-toe-insurance");
    let trap = "bg-pocket-peptides";
    let price = lobby.content.backrow[trap].price;
    for paid in [0, price] {
        let gold = lobby.seat(0).gold;
        let uid = lobby.with(|table| {
            let card = table.take(0, trap);
            let uid = card.uid;
            table.seat_mut(0).shop.backrow = Some(card);
            uid
        });
        lobby.act(0, BgAction::Buy { uid });
        assert_eq!(gold - lobby.seat(0).gold, paid);
    }
}

#[test]
fn bg8_window_shopping_gives_two_refreshes_a_shop() {
    let mut lobby = holding("bg-aug-window-shopping");
    lobby.next_shop();
    let gold = lobby.seat(0).gold;
    for paid in [0, 0, 1] {
        lobby.act(0, lobby.refresh());
        assert_eq!(gold - lobby.seat(0).gold, paid);
    }
}

#[test]
fn bg8_extra_shelf_shows_one_more_unit() {
    let mut lobby = holding("bg-aug-extra-shelf");
    lobby.next_shop();
    assert_eq!(lobby.seat(0).shop.units.len() as i32, BG_SHOP_UNITS[0] + 1);
}

#[test]
fn bg8_bench_press_trains_the_hand_and_not_the_board() {
    for (tier, n) in [(1, 1), (3, 2), (6, 3)] {
        let mut lobby = holding_at("bg-aug-bench-press", tier);
        let hand = lobby.give(0, BODY);
        let board = lobby.field(0, SEVEN, 1);
        lobby.end();
        assert_eq!(
            (lobby.stats(0, hand), lobby.stats(0, board)),
            ((4 + n, 2 + n), (7, 7))
        );
    }
}

#[test]
fn bg8_crash_diet_costs_health_for_two_units_a_tier_above() {
    for (tier, of) in [(1, 2), (3, 4), (6, 6)] {
        let lobby = picked("bg-aug-crash-diet", 3, tier);
        let hand = lobby.seat(0).hand.iter();
        let tiers: Vec<i32> = hand.map(|card| lobby.content.units[&card.id].tier).collect();
        assert_eq!((lobby.seat(0).health, tiers), (30 - 8, vec![of, of]));
    }
}

#[test]
fn bg8_delivery_window_brings_a_radiant_of_the_tier_it_finds() {
    let mut lobby = picked("bg-aug-delivery-window", 3, 2);
    lobby.reach(6);
    assert!(lobby.seat(0).hand.is_empty());
    lobby.seat_mut(0).tier = 4;
    lobby.next_shop();
    let gift = &lobby.seat(0).hand[0];
    assert!(gift.radiant && lobby.content.units[&gift.id].tier == 4);
    assert_eq!(gift.copies, 3);
}

#[test]
fn bg8_sore_loser_pays_by_the_losses_in_a_row_and_finds_a_unit_each_third() {
    let mut lobby = holding("bg-aug-sore-loser");
    lobby.field_strong(1);
    // Armor, which no fight reads: a board is refused with more Health than a hero can have.
    lobby.seat_mut(0).armor = 1000;
    for (loss, finds) in [(1, 0), (2, 0), (3, 1)] {
        lobby.end();
        lobby.end();
        assert_eq!(lobby.seat(0).streak, -loss);
        assert_eq!(
            lobby.seat(0).gold,
            BG_GOLD_START + loss + loss,
            "a gold a loss more than the round's own"
        );
        assert_eq!(lobby.seat(0).finds.len(), finds, "loss {loss}");
    }
}

#[test]
fn bg8_rainy_day_jar_keeps_gold_by_the_tier() {
    for (tier, kept) in [(1, 3), (4, 6)] {
        let mut lobby = holding_at("bg-aug-rainy-day-jar", tier);
        lobby.next_shop();
        assert_eq!(lobby.seat(0).gold, BG_GOLD_START + 1 + kept);
        lobby.seat_mut(0).gold = 1;
        lobby.next_shop();
        assert_eq!(lobby.seat(0).gold, BG_GOLD_START + 2 + 1);
    }
}

#[test]
fn bg8_the_usual_shows_a_unit_of_the_leftmosts_tribe_first_for_a_gold_less() {
    let mut lobby = holding("bg-aug-the-usual");
    lobby.field(0, "bg-felinor-token", 2);
    lobby.field(0, BODY, 4);
    for _ in 0..12 {
        lobby.act(0, lobby.refresh());
        let first = &lobby.seat(0).shop.units[0];
        assert!(
            BgTribe::expand(&lobby.content.units[&first.id].tribes).contains(&BgTribe::Felinor),
            "{}",
            first.id
        );
        let less: Vec<i32> = lobby.seat(0).shop.units.iter().map(|card| card.less).collect();
        assert_eq!(less, [1, 0, 0]);
    }
}

#[test]
fn bg8_bulk_discount_gives_the_third_unit() {
    let mut lobby = holding("bg-aug-bulk-discount");
    for spent in [3, 6, 6] {
        let uid = lobby.seat(0).shop.units[0].uid;
        lobby.act(0, BgAction::Buy { uid });
        assert_eq!(RICH - lobby.seat(0).gold, spent);
    }
}

#[test]
fn bg8_all_in_on_red_shows_fewer_and_larger_units() {
    for (tier, n) in [(1, 1), (3, 2), (6, 4)] {
        let mut lobby = holding_at("bg-aug-all-in-on-red", tier);
        lobby.next_shop();
        let shop = &lobby.seat(0).shop;
        assert_eq!(shop.units.len() as i32, BG_SHOP_UNITS[tier as usize - 1] - 2);
        assert!(shop.units.iter().all(|card| (card.attack, card.health) == (n, n)));
    }
}

#[test]
fn bg8_cull_finds_a_unit_a_tier_above_each_fifteenth_time() {
    for (tier, of) in [(2, 3), (6, 6)] {
        let mut lobby = holding_at("bg-aug-cull", tier);
        for (deaths, finds) in [(14, 0), (1, 1), (15, 2)] {
            fire(&mut lobby, BgTrigger::EnemyDied, deaths);
            assert_eq!(lobby.seat(0).finds.len(), finds);
        }
        let mut options = lobby.seat(0).finds.iter().flat_map(|find| &find.options);
        assert!(options.all(|card| lobby.content.units[&card.id].tier == of));
    }
}

#[test]
fn bg8_recycling_initiative_pays_a_spell_each_fifth_death() {
    let mut lobby = holding("bg-aug-recycling-initiative");
    for (deaths, spells) in [(4, 0), (1, 1), (5, 2)] {
        fire(&mut lobby, BgTrigger::FriendDied, deaths);
        assert_eq!(lobby.seat(0).hand.len(), spells);
    }
    assert!(
        lobby
            .seat(0)
            .hand
            .iter()
            .all(|card| lobby.content.spells.contains_key(&card.id))
    );
}

#[test]
fn bg8_hot_hand_pays_by_the_wins_in_a_row() {
    for (before, paid) in [(0, 1), (1, 2), (2, 3), (6, 3)] {
        let mut lobby = holding("bg-aug-hot-hand");
        lobby.field_strong(0);
        lobby.seat_mut(0).streak = before;
        lobby.next_shop();
        assert_eq!(lobby.seat(0).gold, BG_GOLD_START + 1 + paid, "after {before}");
    }
}

#[test]
fn bg8_severance_package_pays_the_first_sale_by_its_tier() {
    let mut lobby = holding("bg-aug-severance-package");
    let (one, two) = (
        lobby.field(0, "bg-joon-juicer", 1),
        lobby.field(0, "bg-joon-juicer", 2),
    );
    lobby.act(0, BgAction::Sell { uid: one });
    lobby.act(0, BgAction::Sell { uid: two });
    assert_eq!(lobby.seat(0).gold, RICH + 5 + 1);
}

#[test]
fn bg8_hostile_takeover_takes_a_copy_after_a_win() {
    let mut lobby = holding("bg-aug-hostile-takeover");
    lobby.field_strong(0);
    lobby.field(1, RUNT, 1);
    lobby.field(1, SEVEN, 2);
    lobby.next_shop();
    let taken: Vec<&str> = lobby.seat(0).hand.iter().map(|card| card.id.as_str()).collect();
    assert_eq!(taken, [RUNT], "the 7/7 is above this tavern");
}

#[test]
fn bg8_gifted_program_makes_field_cards_radiant_and_no_trap() {
    let mut lobby = holding("bg-aug-gifted-program");
    lobby.seat_mut(0).tier = 2;
    for (slot, id) in [(1, "bg-tyrants-monocle"), (2, "bg-pocket-peptides")] {
        let uid = lobby.give(0, id);
        lobby.play(0, uid, slot, None);
    }
    lobby.end();
    let backrow = &lobby.seat(0).fielded.as_ref().expect("a warband").warband.backrow;
    assert_eq!(
        backrow.iter().map(|card| card.radiant).collect::<Vec<_>>(),
        [true, false]
    );
}

#[test]
fn r10318000_gifted_program_shows_field_cards_radiant_wherever_the_shop_has_them() {
    let shown = |lobby: &Lobby| {
        let own = bg_view(&lobby.state, &lobby.content, 0).own;
        let of = |card: Option<&BgCardView>| {
            let card = card.expect("a card");
            (card.radiant, card.gold)
        };
        [
            of(own.backrow[0].as_ref()),
            of(own.backrow[1].as_ref()),
            of(own.hand.first()),
            of(own.shop.backrow.as_ref()),
            of(own.finds[0].options.first()),
            of(own.board[0].as_ref()),
        ]
    };
    let mut lobby = holding("bg-aug-gifted-program");
    lobby.seat_mut(0).tier = 2;
    for (slot, id) in [(1, "bg-tyrants-monocle"), (2, "bg-pocket-peptides")] {
        let uid = lobby.give(0, id);
        lobby.play(0, uid, slot, None);
    }
    lobby.give(0, "bg-suppressive-aura");
    lobby.field(0, RUNT, 1);
    let own = lobby.seat_mut(0);
    let field = own.hand[0].clone();
    own.shop.backrow = Some(field.clone());
    own.finds.push(BgFind {
        options: vec![field],
        to: BgFindTo::Hand,
    });
    let with = shown(&lobby);
    assert_eq!(
        with.map(|(radiant, _)| radiant),
        [true, false, true, true, true, false]
    );
    let held = &lobby.seat(0).hand[0];
    assert!(
        !held.radiant,
        "its look alone: the card is the one that was bought"
    );

    lobby.seat_mut(0).augments.clear();
    let without = shown(&lobby);
    assert_eq!(without.map(|(radiant, _)| radiant), [false; 6]);
    assert_eq!(
        with.map(|(_, gold)| gold),
        without.map(|(_, gold)| gold),
        "at the same price"
    );
}

#[test]
fn bg8_the_back_room_shows_one_unit_a_tier_above() {
    let mut lobby = holding("bg-aug-the-back-room");
    lobby.next_shop();
    let tiers = |lobby: &Lobby| -> Vec<i32> {
        let units = lobby.seat(0).shop.units.iter();
        units.map(|card| lobby.content.units[&card.id].tier).collect()
    };
    assert_eq!(tiers(&lobby).iter().filter(|tier| **tier == 2).count(), 1);
}

#[test]
fn bg8_selective_breeding_fuses_low_units_from_two() {
    let mut lobby = holding_at("bg-aug-selective-breeding", 5);
    for (id, lane) in [
        ("bg-arm-of-the-jempire", 1),
        ("bg-arm-of-the-jempire", 2),
        ("bg-joon-juicer", 3),
        ("bg-joon-juicer", 4),
    ] {
        lobby.field(0, id, lane);
    }
    lobby.act(0, BgAction::Freeze { on: true });
    let hand = &lobby.seat(0).hand;
    assert_eq!(
        (hand.len(), hand[0].copies, hand[0].id.as_str()),
        (1, 2, "bg-arm-of-the-jempire")
    );
    assert!(lobby.seat(0).board[2].is_some() && lobby.seat(0).board[3].is_some());
    lobby.seat_mut(0).tier = 6;
    lobby.act(0, BgAction::Freeze { on: true });
    let ids: Vec<&str> = lobby.seat(0).hand.iter().map(|card| card.id.as_str()).collect();
    assert_eq!(
        ids,
        ["bg-arm-of-the-jempire", "bg-joon-juicer"],
        "Tier 4 too, by then"
    );
}

#[test]
fn bg8_deal_with_the_devil_halves_health_for_two_tiers() {
    let mut lobby = Lobby::new("devil", 2);
    lobby.reach(3);
    lobby.seat_mut(0).health = 25;
    lobby.seat_mut(0).offer = Some(BgOffer {
        options: vec!["bg-aug-deal-with-the-devil".into()],
        swapped: vec![false],
    });
    let id = "bg-aug-deal-with-the-devil".into();
    lobby.act(0, BgAction::PickAugment { id });
    assert_eq!((lobby.seat(0).tier, lobby.seat(0).health), (3, 13));
}

#[test]
fn bg8_closed_for_renovation_closes_a_shop_for_two_tier_six_units() {
    let mut lobby = picked("bg-aug-closed-for-renovation", 6, 1);
    // This round's shop stays open: it is the next that is closed.
    assert!(!lobby.seat(0).shop.units.is_empty());
    assert!(!bg_view(&lobby.state, &lobby.content, 0).own.shop.closed);
    lobby.act(0, lobby.refresh());
    let uid = lobby.seat(0).shop.units[0].uid;
    lobby.act(0, BgAction::Buy { uid });
    lobby.act(0, BgAction::Sell { uid });
    lobby.next_shop();
    assert!(lobby.seat(0).shop.units.is_empty() && lobby.seat(0).shop.spell.is_none());
    assert!(bg_view(&lobby.state, &lobby.content, 0).own.shop.closed);
    assert_eq!(lobby.refused(0, lobby.refresh()), "You have no shop this round.");
    lobby.next_shop();
    assert!(!lobby.seat(0).shop.units.is_empty());
    let tiers: Vec<i32> = lobby
        .seat(0)
        .hand
        .iter()
        .map(|card| lobby.content.units[&card.id].tier)
        .collect();
    assert_eq!(tiers, [6, 6]);
}

#[test]
fn bg8_main_character_grows_by_the_wins_and_refreshes_on_a_streak() {
    for (wins, n) in [(0, 1), (3, 2), (6, 3), (9, 3)] {
        let mut lobby = holding("bg-aug-main-character");
        lobby.seat_mut(0).results = [BgOutcome::Won, BgOutcome::Lost]
            .into_iter()
            .flat_map(|outcome| {
                let result = BgResult {
                    outcome,
                    ..BgResult::default()
                };
                std::iter::repeat_n(result, wins)
            })
            .collect();
        lobby.next_shop();
        let mut shown = lobby.seat(0).shop.units.iter();
        assert!(
            shown.all(|card| (card.attack, card.health) == (n, n)),
            "{wins} wins"
        );
    }
    let mut lobby = holding("bg-aug-main-character");
    for (streak, prices) in [(1, vec![1, 1]), (2, vec![0, 0, 0, 1])] {
        lobby.next_shop();
        lobby.seat_mut(0).streak = streak;
        for paid in prices {
            let gold = lobby.seat(0).gold;
            lobby.act(0, lobby.refresh());
            assert_eq!(gold - lobby.seat(0).gold, paid, "each shop's first ones");
        }
    }
}

#[test]
fn bg8_opening_gambit_strikes_first_from_both_ends() {
    let mut lobby = holding("bg-aug-opening-gambit");
    lobby.field(0, BODY, 1);
    lobby.field(0, BODY, 4);
    lobby.field(1, BODY, 3);
    let (_, boards) = seen(&fight_of(&mut lobby));
    let last = boards.last().expect("a board");
    assert_eq!(
        bodies(last, 0),
        [(4, 2), (4, 2)],
        "the one enemy never struck back"
    );
}

#[test]
fn bg8_handyman_walls_the_lane_of_the_first_to_fall() {
    for (tier, health) in [(1, 4), (4, 16)] {
        let mut lobby = holding_at("bg-aug-handyman", tier);
        lobby.field(0, RUNT, 2);
        lobby.field(0, RUNT, 4);
        lobby.field(1, SEVEN, 1);
        let (_, boards) = seen(&fight_of(&mut lobby));
        let units = |board| fighters_of(board, PLAYER_IDS[0]);
        let is_wall = |unit: &&CardInstance| registered_catalog()[&unit.def_id].name == "Wall of Bricks";
        let walls = |board| units(board).into_iter().filter(is_wall).count();
        let up = boards.iter().position(|board| walls(board) == 1).expect("a wall");
        let wall = units(&boards[up]).into_iter().find(is_wall).expect("it");
        let view = unit_view(&boards[up], wall);
        assert_eq!((view.attack, view.health), (0, health));
        assert!(has_keyword(&view.keywords, KeywordKind::Taunt));
        let fallen = units(&boards[0]).into_iter().find(|unit| {
            let left = units(&boards[up]);
            left.iter().all(|other| other.id != unit.id)
        });
        assert_eq!(wall.zone, fallen.expect("one of them").zone);
        assert!(boards.iter().all(|board| walls(board) < 2), "once each combat");
    }
}

#[test]
fn bg8_last_words_raises_the_neighbors_of_the_first_to_fall() {
    let mut lobby = holding("bg-aug-last-words");
    lobby.seat_mut(0).tier = 5;
    let units = [RUNT, BODY, "bg-felinor-token", "bg-sheep-token", "bg-a-wee-whelp"];
    let units: Vec<u32> = units
        .into_iter()
        .zip(1..)
        .map(|(id, lane)| lobby.field(0, id, lane))
        .collect();
    lobby.field_strong(1);
    let before: Vec<_> = units.iter().map(|uid| lobby.stats(0, *uid)).collect();
    lobby.next_shop();
    let fallen = lobby.seat(0).fallen[0];
    let at = units.iter().position(|uid| *uid == fallen).expect("one of them");
    for (index, uid) in units.iter().enumerate() {
        let more = 2 * i32::from(index.abs_diff(at) == 1);
        let (attack, health) = before[index];
        assert_eq!(
            lobby.stats(0, *uid),
            (attack + more, health + more),
            "lane {}",
            index + 1
        );
    }
}

#[test]
fn bg8_right_of_way_lets_the_first_attacker_attack_again() {
    let mut lobby = holding("bg-aug-right-of-way");
    lobby.field(0, CLAW, 1);
    lobby.field(0, RUNT, 2);
    lobby.field(0, RUNT, 3);
    lobby.field(1, CLAW, 1);
    let input = fight_of(&mut lobby);
    let (events, boards) = seen(&input);
    let claw = &fighters_of(&boards[0], PLAYER_IDS[0])[0].id;
    let attackers = attackers(&events);
    assert_eq!(attackers[..2], [claw, claw]);
    assert_ne!(attackers[2], claw);
}

#[test]
fn bg8_anti_oneshot_policy_shields_the_leftmost_unit() {
    let mut lobby = holding_at("bg-aug-anti-oneshot-policy", 5);
    let asleep = lobby.field(0, "bg-tubbs", 1);
    lobby.state.seats[0].board[0].as_mut().expect("it").dormant = 2;
    lobby.field(0, BODY, 2);
    lobby.field(0, BODY, 3);
    let units = fielded(&mut lobby);
    assert_eq!(
        units[0].keywords,
        [Keyword::DivineShield, Keyword::Armor { n: 3 }]
    );
    assert!(units.len() == 2 && units[1].keywords.is_empty());
    assert!(
        lobby.card(0, asleep).keywords.is_empty(),
        "a sleeper does not fight"
    );
}

#[test]
fn bg8_reset_the_snare_springs_the_first_trap_twice() {
    for (augment, sprung) in [(true, 2), (false, 1)] {
        let mut lobby = rich("snare");
        if augment {
            hold(&mut lobby, "bg-aug-reset-the-snare");
        }
        lobby.seat_mut(0).tier = 2;
        let trap = lobby.give(0, "bg-plagiarized-honeypot-protocol");
        lobby.play(0, trap, 1, None);
        lobby.field(0, CLAW, 1);
        for lane in 1..=4 {
            lobby.field(1, CLAW, lane);
        }
        let (events, _) = seen(&fight_of(&mut lobby));
        let fired = events
            .iter()
            .filter(|event| matches!(event, GameEvent::TrapFired { .. }));
        assert_eq!(fired.count(), sprung);
        lobby.end();
        assert!(lobby.seat(0).backrow[0].is_none(), "for that combat");
    }
}

#[test]
fn bg8_midlane_menace_arms_the_unit_in_lane_three() {
    let mut lobby = holding_at("bg-aug-midlane-menace", 4);
    lobby.field(0, BODY, 2);
    lobby.field(0, BODY, 3);
    let units = fielded(&mut lobby);
    assert_eq!((units[0].buffs, units[0].keywords.len()), (None, 0));
    assert_eq!(
        units[1].buffs.map(|buffs| (buffs.attack, buffs.health)),
        Some((3, 3))
    );
    assert_eq!(units[1].keywords, [Keyword::Cleave]);
}

#[test]
fn bg8_one_more_chance_brings_the_first_dead_back_once() {
    let mut lobby = holding("bg-aug-one-more-chance");
    let first = lobby.field(0, BODY, 1);
    lobby.state.seats[0].board[0].as_mut().expect("it").attack = 3;
    lobby.field(1, CLAW, 1);
    lobby.field(1, CLAW, 2);
    let (_, boards) = seen(&fight_of(&mut lobby));
    let standing: Vec<Vec<(i32, i32)>> = boards.iter().map(|board| bodies(board, 0)).collect();
    let gone = standing.iter().position(Vec::is_empty).expect("it died");
    assert_eq!(
        standing[gone + 1],
        [lobby.stats(0, first)],
        "back, with its gains"
    );
    assert!(standing.last().expect("a board").is_empty(), "and only once");
}

#[test]
fn bg8_unification_mandate_counts_every_unit_as_every_tribe() {
    let mut lobby = holding_at("bg-aug-unification-mandate", 5);
    let units = [
        lobby.field(0, RUNT, 1),
        lobby.field(0, SEVEN, 2),
        lobby.give(0, BODY),
    ];
    for uid in units {
        assert_eq!(
            tribes_of(&lobby.content, lobby.seat(0), lobby.card(0, uid)),
            BG_TRIBES
        );
    }
    let shown = lobby.show(0, RUNT);
    let own = lobby.seat(0);
    let shown = own
        .shop
        .units
        .iter()
        .find(|card| card.uid == shown)
        .expect("it is shown");
    assert_eq!(tribes_of(&lobby.content, own, shown), [BgTribe::Beast]);
    assert_eq!(lobby.stats(0, units[0]), (1, 1), "only in combat");
    let fought = fielded(&mut lobby);
    let more = Some(AttackHealth { attack: 0, health: 2 });
    assert!(fought.len() == 2 && fought.iter().all(|unit| unit.buffs == more));
}

#[test]
fn bg8_bunk_bed_fights_on_with_a_unit_from_the_hand() {
    let mut lobby = holding("bg-aug-bunk-bed");
    lobby.field(0, RUNT, 1);
    lobby.give(0, "bg-tubbs");
    lobby.give(0, BODY);
    lobby.give(0, SEVEN);
    lobby.field(1, CLAW, 1);
    let input = fight_of(&mut lobby);
    let units: Vec<(i32, bool)> = input
        .p1
        .units
        .iter()
        .map(|unit| (unit.lane, unit.stack))
        .collect();
    assert_eq!(units, [(1, false), (1, true)]);
    let (_, boards) = seen(&input);
    assert_eq!(bodies(&boards[0], 0), [(1, 1)], "the Unit beneath waits");
    assert!(
        boards.iter().any(|board| bodies(board, 0) == [(4, 2)]),
        "then it fights"
    );
    lobby.end();
    assert_eq!(lobby.seat(0).hand.len(), 3);
}

#[test]
fn bg8_double_funeral_triggers_the_first_death_twice_more() {
    let mut lobby = holding("bg-aug-double-funeral");
    let dummy = "bg-plagiarized-crash-test-dummy";
    lobby.field(0, dummy, 1);
    lobby.field(0, dummy, 2);
    lobby.field(1, CLAW, 1);
    let (events, boards) = seen(&fight_of(&mut lobby));
    let dummies: Vec<String> = fighters_of(&boards[0], PLAYER_IDS[0])
        .iter()
        .map(|unit| unit.id.clone())
        .collect();
    let mut deaths: Vec<usize> = dummies
        .iter()
        .map(|id| {
            let hits = events.iter().filter(|event| match event {
                GameEvent::Damage {
                    source_id, combat, ..
                }
                | GameEvent::DamageAbsorbed {
                    source_id, combat, ..
                } => source_id.as_ref() == Some(id) && !combat,
                _ => false,
            });
            hits.count()
        })
        .collect();
    deaths.sort_unstable();
    assert_eq!(deaths, [1, 3]);
    assert!(find_instance(boards.last().expect("a board"), &dummies[0]).is_some());
}

#[test]
fn bg8_star_pupil_raises_the_leftmost_unit_for_good() {
    for (tier, n) in [(1, 1), (5, 2)] {
        let mut lobby = holding_at("bg-aug-star-pupil", tier);
        let first = lobby.field(0, SEVEN, 2);
        let second = lobby.field(0, SEVEN, 3);
        lobby.next_shop();
        lobby.next_shop();
        assert_eq!(lobby.stats(0, first), (7 + 2 * n, 7 + 2 * n));
        assert_eq!(lobby.stats(0, second), (7, 7));
    }
}

#[test]
fn bg8_punch_card_adds_a_unit_for_each_fourth_bought() {
    let mut lobby = holding("bg-aug-punch-card");
    lobby.next_shop();
    lobby.seat_mut(0).gold = RICH;
    lobby.seat_mut(0).tier = 3;
    let spell = lobby.seat(0).shop.spell.as_ref().expect("a spell").uid;
    lobby.act(0, BgAction::Buy { uid: spell });
    for (bought, gifts) in [(1, 0), (2, 0), (3, 0), (4, 1)] {
        let uid = lobby.show(0, SEVEN);
        lobby.act(0, BgAction::Buy { uid });
        let hand = lobby.seat(0).hand.iter();
        let units = hand.filter(|card| lobby.content.units.contains_key(&card.id));
        let others: Vec<i32> = units
            .filter(|card| card.uid != uid && (card.id != SEVEN || card.uid > uid))
            .map(|card| lobby.content.units[&card.id].tier)
            .collect();
        assert_eq!(others, vec![3; gifts], "after {bought}");
        lobby.act(0, BgAction::Sell { uid });
    }
}

/// R9949000: what grows says its number, and has one that does something and never falls.
#[test]
fn r9949000_every_number_a_text_says_grows() {
    let content = bg_content();
    for augment in content.augments.values() {
        let id = &augment.id;
        let rules = augment.rules.iter().flat_map(|rule| &rule.effects);
        let above = |effect: &BgEffect| {
            matches!(effect,
                BgEffect::Find { pick, .. } | BgEffect::AddRandom { pick, .. }
                    if matches!(pick.tiers, BgTiers::Above(1..)))
        };
        if rules.into_iter().any(above) {
            assert!(augment.text.contains("tavern, up to Tier 6"), "{id}");
        }
        let Some(scale) = &augment.scale else {
            assert!(!augment.text.contains("{n}"), "{id}");
            continue;
        };
        assert!(scale.n.is_sorted() && scale.n[0] > 0, "{id}: {:?}", scale.n);
        assert!(scale.n.first() < scale.n.last(), "{id} does not grow");
        assert!(
            scale.with != BgGrowth::Tier || scale.n.len() == BG_TIER_MAX as usize,
            "{id}: a number a tier"
        );
        assert!(
            augment.rules_at(Some(2)) != augment.rules_at(Some(1))
                || augment.passives_at(Some(2)) != augment.passives_at(Some(1)),
            "{id}: its number does nothing"
        );
    }
}

/// R9949000: a seat sees what the numbers of its own augments, and of those it is offered, are now.
#[test]
fn r9949000_the_view_says_the_numbers_now() {
    let mut lobby = holding_at("bg-aug-midlane-menace", 2);
    hold(&mut lobby, "bg-aug-extra-shelf");
    lobby.seat_mut(0).offer = Some(BgOffer {
        options: vec!["bg-aug-rainy-day-jar".into()],
        swapped: vec![false],
    });
    let numbers = |lobby: &Lobby, seat| bg_view(&lobby.state, &lobby.content, seat).own.augment_numbers;
    let both = |menace, jar| {
        let pair = [("bg-aug-midlane-menace", menace), ("bg-aug-rainy-day-jar", jar)];
        BTreeMap::from(pair.map(|(id, n)| (id.to_string(), n)))
    };
    assert_eq!(numbers(&lobby, 0), both(1, 4));
    lobby.seat_mut(0).tier = 6;
    assert_eq!(numbers(&lobby, 0), both(5, 8));
    assert!(numbers(&lobby, 1).is_empty());
}

/// R9949001: at most a third of seats meet a tribe augment in a game, even of those that swap every option.
#[test]
fn r9949001_a_tribe_augment_is_rare() {
    let games = 100;
    let mut met = [0, 0];
    for game in 0..games {
        let mut lobby = Lobby::new(&format!("tribes-{game}"), 8);
        for (seat, swaps) in (0..8).map(|seat| (seat, seat % 2 == 1)) {
            lobby.field(seat, BODY, 1);
            for round in BG_AUGMENT_ROUNDS {
                lobby.state.round = round;
                lobby.with(|table| {
                    table.offer_augments(seat);
                    let options = table.seat(seat).offer.clone().expect("an offer").options;
                    for id in options.iter().filter(|_| swaps) {
                        table.swap_augment(seat, id).expect("a swap");
                    }
                });
            }
            lobby.state.round = 1;
            let mut seen = lobby.seat(seat).seen_augments.iter();
            let tribe = seen.any(|id| lobby.content.augments[id].category == BgAugmentCategory::Tribe);
            met[usize::from(swaps)] += i32::from(tribe);
        }
    }
    let share = met.map(|met| 100 * met / (4 * games));
    assert!(share[0] < share[1] && share[1] <= 33, "{share:?}% of seats");
    assert!(share[0] >= 5, "and still there: {share:?}%");
}
