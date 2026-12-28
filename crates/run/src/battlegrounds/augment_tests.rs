//! BG8: what each augment does, one test an augment.

use jackioh_engine::catalog::registered_catalog;
use jackioh_engine::layers::unit_view;
use jackioh_engine::skirmish::fighters_of;
use jackioh_engine::state::find_instance;
use jackioh_engine::wire::{GameEvent, Keyword, KeywordKind, PLAYER_IDS, has_keyword};

use super::content::{BG_TRIBES, BgAugmentTier, BgTrigger, bg_content};
use super::hero_tests::{bodies, fielded, fight_of, rich, seen};
use super::rules::tribes_of;
use super::testing::Lobby;
use super::{BgAction, BgHeld, BgOffer, BgTribe, bg_view};
use crate::config::{BG_GOLD_START, BG_SHOP_UNITS};

/// A 4/2 Human with no text.
const BODY: &str = "bg-spikey-steven";
/// A 7/7 of no tribe with no text.
const SEVEN: &str = "bg-4-mana-7-7";
/// A 1/1 Beast with no text.
const RUNT: &str = "bg-runt";
/// A 6/16 Beast with Armor 3.
const CLAW: &str = "bg-blackclaw";
const RICH: i32 = 100;

fn hold(lobby: &mut Lobby, augment: &str) {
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

/// Seat 0 as it has just picked `augment` on `round`.
fn picked(augment: &str, round: i32) -> Lobby {
    let mut lobby = Lobby::new(augment, 2);
    lobby.reach(round);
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
    "honorary-member",
    "last-words",
    "right-of-way",
    "anti-oneshot-policy",
    "dual-citizenship",
    "reset-the-snare",
    "midlane-menace",
    "one-more-chance",
    "unification-mandate",
    "bunk-bed",
    "double-funeral",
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
fn bg8_stimmycheck_pays_now_and_next_shop() {
    let lobby = picked("bg-aug-stimmycheck", 3);
    assert_eq!(
        (lobby.seat(0).gold, lobby.seat(0).next_gold),
        (BG_GOLD_START + 2 + 3, 3)
    );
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
    let mut lobby = holding("bg-aug-bench-press");
    let hand = lobby.give(0, BODY);
    let board = lobby.field(0, SEVEN, 1);
    lobby.end();
    assert_eq!((lobby.stats(0, hand), lobby.stats(0, board)), ((5, 3), (7, 7)));
}

#[test]
fn bg8_crash_diet_costs_health_for_two_tier_three_units() {
    let lobby = picked("bg-aug-crash-diet", 3);
    let tiers: Vec<i32> = lobby
        .seat(0)
        .hand
        .iter()
        .map(|card| lobby.content.units[&card.id].tier)
        .collect();
    assert_eq!((lobby.seat(0).health, tiers), (30 - 8, vec![3, 3]));
}

#[test]
fn bg8_delivery_window_brings_a_radiant_in_four_rounds() {
    let mut lobby = picked("bg-aug-delivery-window", 3);
    lobby.reach(6);
    assert!(lobby.seat(0).hand.is_empty());
    lobby.next_shop();
    let gift = &lobby.seat(0).hand[0];
    assert!(gift.radiant && lobby.content.units[&gift.id].tier == 3);
    assert_eq!(gift.copies, 3);
}

#[test]
fn bg8_sore_loser_pays_for_a_loss_and_finds_a_unit_each_third() {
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
            BG_GOLD_START + loss + 1,
            "a gold more than the round's own"
        );
        assert_eq!(lobby.seat(0).finds.len(), finds, "loss {loss}");
    }
}

#[test]
fn bg8_rainy_day_jar_keeps_four_gold() {
    let mut lobby = holding("bg-aug-rainy-day-jar");
    lobby.next_shop();
    assert_eq!(lobby.seat(0).gold, BG_GOLD_START + 1 + 4);
    lobby.seat_mut(0).gold = 1;
    lobby.next_shop();
    assert_eq!(lobby.seat(0).gold, BG_GOLD_START + 2 + 1);
}

#[test]
fn bg8_the_usual_shows_a_unit_of_the_leftmosts_tribe_first() {
    let mut lobby = holding("bg-aug-the-usual");
    lobby.field(0, "bg-felinor-token", 2);
    lobby.field(0, BODY, 4);
    for _ in 0..12 {
        lobby.act(0, lobby.refresh());
        let first = &lobby.seat(0).shop.units[0];
        assert!(
            lobby.content.units[&first.id].tribes.contains(&BgTribe::Felinor),
            "{}",
            first.id
        );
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
    let mut lobby = holding("bg-aug-all-in-on-red");
    lobby.next_shop();
    let shop = &lobby.seat(0).shop;
    assert_eq!(shop.units.len() as i32, BG_SHOP_UNITS[0] - 2);
    assert!(shop.units.iter().all(|card| (card.attack, card.health) == (2, 2)));
}

#[test]
fn bg8_cull_finds_one_tier_six_unit_a_game() {
    let mut lobby = holding("bg-aug-cull");
    fire(&mut lobby, BgTrigger::EnemyDied, 24);
    assert!(lobby.seat(0).finds.is_empty());
    fire(&mut lobby, BgTrigger::EnemyDied, 1);
    let find = &lobby.seat(0).finds[0];
    assert!(
        find.options
            .iter()
            .all(|card| lobby.content.units[&card.id].tier == 6)
    );
    fire(&mut lobby, BgTrigger::EnemyDied, 25);
    assert_eq!(lobby.seat(0).finds.len(), 1);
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
    let mut lobby = holding("bg-aug-selective-breeding");
    for (id, lane) in [
        ("bg-group-leader", 1),
        ("bg-group-leader", 2),
        ("bg-joon-juicer", 3),
        ("bg-joon-juicer", 4),
    ] {
        lobby.field(0, id, lane);
    }
    lobby.act(0, BgAction::Freeze { on: true });
    let hand = &lobby.seat(0).hand;
    assert_eq!(
        (hand.len(), hand[0].copies, hand[0].id.as_str()),
        (1, 2, "bg-group-leader")
    );
    assert!(lobby.seat(0).board[2].is_some() && lobby.seat(0).board[3].is_some());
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
    let mut lobby = picked("bg-aug-closed-for-renovation", 6);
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
fn bg8_main_character_pays_on_a_winning_streak() {
    let mut lobby = holding("bg-aug-main-character");
    lobby.seat_mut(0).streak = 1;
    let plain = lobby.show(0, SEVEN);
    lobby.act(0, BgAction::Buy { uid: plain });
    assert_eq!(lobby.stats(0, plain), (7, 7));
    lobby.seat_mut(0).streak = 2;
    let large = lobby.show(0, SEVEN);
    lobby.act(0, BgAction::Buy { uid: large });
    assert_eq!(lobby.stats(0, large), (9, 9));
    let gold = lobby.seat(0).gold;
    for paid in [0, 0, 0, 1, 2] {
        lobby.act(0, lobby.refresh());
        assert_eq!(gold - lobby.seat(0).gold, paid);
    }
    lobby.next_shop();
    let gold = lobby.seat(0).gold;
    lobby.seat_mut(0).streak = 2;
    lobby.act(0, lobby.refresh());
    assert_eq!(lobby.seat(0).gold, gold, "each shop's first ones");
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
fn bg8_handyman_walls_the_first_empty_lane() {
    let mut lobby = holding("bg-aug-handyman");
    lobby.field(0, BODY, 1);
    lobby.field(0, BODY, 3);
    lobby.field(1, SEVEN, 1);
    let (_, boards) = seen(&fight_of(&mut lobby));
    let wall = boards
        .iter()
        .flat_map(|board| {
            fighters_of(board, PLAYER_IDS[0])
                .into_iter()
                .map(move |unit| (board, unit))
        })
        .find(|(_, unit)| registered_catalog()[&unit.def_id].name == "Wall of Bricks")
        .expect("a wall");
    let view = unit_view(wall.0, wall.1);
    assert_eq!((view.attack, view.health), (0, 5));
    assert!(has_keyword(&view.keywords, KeywordKind::Taunt));
    assert_eq!(bodies(wall.0, 0), [(4, 2), (0, 5), (4, 2)]);
}

#[test]
fn bg8_honorary_member_counts_the_leftmost_unit_as_every_tribe() {
    let mut lobby = holding("bg-aug-honorary-member");
    let first = lobby.field(0, RUNT, 2);
    let second = lobby.field(0, RUNT, 3);
    let of = |lobby: &Lobby, uid: u32| tribes_of(&lobby.content, lobby.seat(0), lobby.card(0, uid));
    assert_eq!(of(&lobby, first), BG_TRIBES);
    assert_eq!(of(&lobby, second), [BgTribe::Beast]);
    // Personal Trainer gives a Human +1/+1.
    let trainer = lobby.give(0, "bg-personal-trainer");
    lobby.play(0, trainer, 4, Some(first));
    assert_eq!(lobby.stats(0, first), (2, 2));
    let units = fielded(&mut lobby);
    assert_eq!((units[0].tags.len(), &units[0].kin), (3, &vec![BgTribe::Fleet]));
    assert!(units[1].tags.is_empty() && units[1].kin.is_empty());
}

#[test]
fn bg8_last_words_raises_the_neighbors_of_the_first_to_fall() {
    let mut lobby = holding("bg-aug-last-words");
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
        let more = i32::from(index.abs_diff(at) == 1);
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
    let mut lobby = holding("bg-aug-anti-oneshot-policy");
    let asleep = lobby.field(0, "bg-tubbs", 1);
    lobby.state.seats[0].board[0].as_mut().expect("it").dormant = 2;
    lobby.field(0, BODY, 2);
    lobby.field(0, BODY, 3);
    let units = fielded(&mut lobby);
    assert_eq!(
        units[0].keywords,
        [Keyword::DivineShield, Keyword::Armor { n: 2 }]
    );
    assert!(units.len() == 2 && units[1].keywords.is_empty());
    assert!(
        lobby.card(0, asleep).keywords.is_empty(),
        "a sleeper does not fight"
    );
}

#[test]
fn bg8_dual_citizenship_makes_one_of_two_tribes() {
    let mut lobby = holding("bg-aug-dual-citizenship");
    let units = [
        (RUNT, 1),
        (RUNT, 2),
        (BODY, 3),
        (BODY, 4),
        ("bg-felinor-token", 5),
    ]
    .map(|(id, lane)| lobby.field(0, id, lane));
    let tribes = units.map(|uid| tribes_of(&lobby.content, lobby.seat(0), lobby.card(0, uid)));
    assert_eq!(tribes[0], [BgTribe::Beast, BgTribe::Human]);
    assert_eq!(tribes[3], [BgTribe::Human, BgTribe::Beast]);
    assert_eq!(tribes[4], [BgTribe::Felinor]);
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
    let mut lobby = holding("bg-aug-midlane-menace");
    lobby.field(0, BODY, 2);
    lobby.field(0, BODY, 3);
    let units = fielded(&mut lobby);
    assert_eq!((units[0].buffs, units[0].keywords.len()), (None, 0));
    assert_eq!(
        units[1].buffs.map(|buffs| (buffs.attack, buffs.health)),
        Some((2, 2))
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
    let mut lobby = holding("bg-aug-unification-mandate");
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
