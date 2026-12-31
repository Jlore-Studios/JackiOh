//! BG3 to BG8 in one seat's shop: the pool, prices, Cries, triples, the backrow, spells, powers and augments.

use jackioh_engine::config::SKIRMISH_KEYWORD_POOL;
use jackioh_engine::wire::{Keyword, KeywordKind};

use super::content::{BgAugment, BgAugmentCategory, BgAugmentTier, BgFilter, BgTrigger};
use super::offers::augments_left;
use super::rules::Source;
use super::testing::{Lobby, entry};
use super::{
    BgAction, BgHeld, BgOffer, BgPassive, BgStanding, BgStep, BgTribe, bg_bot_action, bg_offer_of_tier,
    bg_offer_stands, bg_step, bg_view,
};
use crate::config::{
    BG_AUGMENT_ROUNDS, BG_AUGMENT_TIER_WEIGHTS, BG_BACKROW_SLOTS, BG_GOLD_START, BG_HAND_MAX, BG_LANES,
    BG_SHOP_UNITS, BG_TIER_COST, BG_TIER_MAX, BG_UNIT_PRICE,
};

/// A plain body with no rule.
const BODY: &str = "bg-spikey-steven";
const RICH: i32 = 100;
/// Its Cry summons a Created copy of itself.
const CAT: &str = "bg-duplicating-felinors";

fn rich(seed: &str) -> Lobby {
    let mut lobby = Lobby::new(seed, 2);
    lobby.seat_mut(0).gold = RICH;
    lobby
}

fn hold(lobby: &mut Lobby, augment: &str) {
    assert!(lobby.content.augments.contains_key(augment), "{augment}");
    lobby.seat_mut(0).augments.push(BgHeld {
        id: augment.into(),
        ..BgHeld::default()
    });
}

fn make_created(lobby: &mut Lobby, uid: u32) {
    let card = super::rules::card_mut(lobby.seat_mut(0), uid);
    card.expect("it is held").created = true;
}

fn has(lobby: &Lobby, uid: u32, keyword: KeywordKind) -> bool {
    super::rules::shows(&lobby.content, lobby.card(0, uid), keyword)
}

#[test]
fn bg3_a_shop_shows_its_tiers_units_one_spell_and_one_backrow_card() {
    let mut lobby = rich("shop");
    for tier in 1..=BG_TIER_MAX {
        lobby.seat_mut(0).tier = tier;
        for _ in 0..5 {
            lobby.seat_mut(0).gold = RICH;
            lobby.act(0, lobby.refresh());
            let shop = &lobby.seat(0).shop;
            assert_eq!(shop.units.len() as i32, BG_SHOP_UNITS[tier as usize - 1]);
            assert!(
                shop.units
                    .iter()
                    .all(|card| lobby.content.units[&card.id].tier <= tier && card.copies == 1)
            );
            let spell = shop.spell.as_ref().expect("a spell");
            assert!(lobby.content.spells[&spell.id].tier <= tier);
            let backrow = shop.backrow.as_ref().expect("a backrow card");
            assert!(lobby.content.backrow[&backrow.id].tier <= tier);
        }
    }
}

#[test]
fn bg3_buying_refreshing_and_selling_move_gold_and_copies() {
    let mut lobby = Lobby::new("trade", 2);
    lobby.seat_mut(0).gold = BG_UNIT_PRICE;
    let unit = lobby.seat(0).shop.units[0].clone();
    let left = lobby.state.pool[&unit.id];
    lobby.act(0, BgAction::Buy { uid: unit.uid });
    assert_eq!((lobby.seat(0).gold, lobby.seat(0).hand.len()), (0, 1));
    assert_eq!(lobby.state.pool[&unit.id], left, "the shop held the copy already");
    let other = lobby.seat(0).shop.units[0].uid;
    assert_eq!(
        lobby.refused(0, BgAction::Buy { uid: other }),
        "Not enough gold: this costs 3."
    );
    assert_eq!(
        lobby.refused(0, lobby.refresh()),
        "Not enough gold: this costs 1."
    );
    lobby.play(0, unit.uid, 3, None);
    lobby.act(0, BgAction::Sell { uid: unit.uid });
    assert_eq!(lobby.seat(0).gold, 1);
    assert_eq!(lobby.state.pool[&unit.id], left + 1);
    lobby.act(0, lobby.refresh());
    assert_eq!(lobby.seat(0).gold, 0);
    assert_eq!(
        lobby.refused(0, BgAction::Sell { uid: unit.uid }),
        "That card is not there anymore."
    );
}

#[test]
fn bg3_a_full_hand_buys_nothing_and_loses_what_it_is_given() {
    let mut lobby = rich("full");
    for _ in 0..BG_HAND_MAX {
        lobby.give(0, "bg-the-coin");
    }
    let uid = lobby.seat(0).shop.units[0].uid;
    assert_eq!(lobby.refused(0, BgAction::Buy { uid }), "Your hand is full.");
    let left = lobby.state.pool[BODY];
    lobby.give(0, BODY);
    assert_eq!(
        (lobby.seat(0).hand.len(), lobby.state.pool[BODY]),
        (BG_HAND_MAX, left)
    );
}

#[test]
fn bg3_a_frozen_shop_stays_a_round_and_fills_what_was_bought() {
    let mut lobby = Lobby::new("freeze", 2);
    let bought = lobby.seat(0).shop.units[0].uid;
    lobby.act(0, BgAction::Buy { uid: bought });
    lobby.act(0, BgAction::Freeze { on: true });
    let kept: Vec<u32> = lobby.seat(0).shop.units.iter().map(|card| card.uid).collect();
    lobby.next_shop();
    let shop = &lobby.seat(0).shop;
    assert!(
        kept.iter()
            .all(|uid| shop.units.iter().any(|card| card.uid == *uid))
    );
    assert_eq!(shop.units.len() as i32, BG_SHOP_UNITS[0]);
    assert!(!shop.frozen, "one round only");
    let kept: Vec<u32> = shop.units.iter().map(|card| card.uid).collect();
    lobby.next_shop();
    assert!(
        lobby
            .seat(0)
            .shop
            .units
            .iter()
            .all(|card| !kept.contains(&card.uid))
    );
}

/// The owner's numbers (#9969).
#[test]
fn bg3_tiers_2_to_6_cost_5_7_9_10_11() {
    let mut lobby = Lobby::new("prices", 2);
    for (tier, cost) in (1..).zip([5, 7, 9, 10, 11]) {
        let own = lobby.seat_mut(0);
        (own.tier, own.gold) = (tier, cost);
        let shop = bg_view(&lobby.state, &lobby.content, 0).own.shop;
        assert_eq!(shop.tier_up_price, Some(cost), "tier {}", tier + 1);
        lobby.act(0, lobby.tier_up(0));
        assert_eq!((lobby.seat(0).tier, lobby.seat(0).gold), (tier + 1, 0));
    }
}

#[test]
fn bg3_the_next_tier_gets_cheaper_each_round_it_waits() {
    let mut lobby = Lobby::new("tier", 2);
    let price = |lobby: &Lobby| bg_view(&lobby.state, &lobby.content, 0).own.shop.tier_up_price;
    assert_eq!(price(&lobby), Some(BG_TIER_COST[0]));
    assert_eq!(
        lobby.refused(0, lobby.tier_up(0)),
        "Not enough gold: this costs 5."
    );
    lobby.next_shop();
    assert_eq!(price(&lobby), Some(BG_TIER_COST[0] - 1));
    lobby.act(0, lobby.tier_up(0));
    assert_eq!(
        (lobby.seat(0).tier, lobby.seat(0).gold),
        (2, BG_GOLD_START + 1 - (BG_TIER_COST[0] - 1))
    );
    assert_eq!(price(&lobby), Some(BG_TIER_COST[1]));
    lobby.seat_mut(0).tier = BG_TIER_MAX;
    assert_eq!(price(&lobby), None);
    assert_eq!(
        lobby.refused(0, lobby.tier_up(0)),
        "Your tavern is at the top tier."
    );
}

#[test]
fn bg3_units_move_between_lanes_and_change_places() {
    let mut lobby = Lobby::new("lanes", 2);
    let (a, b) = (lobby.field(0, BODY, 1), lobby.field(0, "bg-more-padding", 2));
    lobby.act(0, BgAction::Move { uid: a, lane: 2 });
    let at = |lobby: &Lobby, lane: usize| lobby.seat(0).board[lane - 1].as_ref().map(|card| card.uid);
    assert_eq!((at(&lobby, 1), at(&lobby, 2)), (Some(b), Some(a)));
    lobby.act(0, BgAction::Move { uid: a, lane: 5 });
    assert_eq!((at(&lobby, 2), at(&lobby, 5)), (None, Some(a)));
    assert_eq!(
        lobby.refused(
            0,
            BgAction::Move {
                uid: a,
                lane: 2 * BG_LANES as i32 + 1
            }
        ),
        "There is no such lane."
    );
    let taken = lobby.give(0, BODY);
    let play = BgAction::Play {
        uid: taken,
        lane: Some(5),
        target: None,
    };
    assert_eq!(lobby.refused(0, play), "That lane is taken.");
}

#[test]
fn r9249002_three_copies_fuse_into_a_radiant_with_its_buffs_and_a_find() {
    let mut lobby = Lobby::new("triple", 2);
    let one = lobby.field(0, BODY, 1);
    let two = lobby.field(0, BODY, 2);
    lobby.with(|table| {
        table.change(0, one, 1, 2, &[Keyword::Taunt]);
        table.change(0, two, 3, 0, &[]);
    });
    lobby.give(0, BODY);
    lobby.seat_mut(0).tier = 2;
    lobby.act(0, BgAction::Freeze { on: true });
    let hand = &lobby.seat(0).hand;
    assert_eq!(hand.len(), 1);
    let fused = hand[0].clone();
    assert!(fused.radiant && lobby.seat(0).board.iter().all(Option::is_none));
    assert_eq!((fused.copies, fused.find_tier), (3, Some(3)));
    assert_eq!(lobby.stats(0, fused.uid), (2 * 4 + 4, 2 * 3 + 2));
    assert!(has(&lobby, fused.uid, KeywordKind::Taunt));

    // The find's tier was fixed as it fused, whatever the tavern is by now.
    lobby.seat_mut(0).tier = 5;
    lobby.play(0, fused.uid, 1, None);
    let find = lobby.seat(0).finds[0].clone();
    assert_eq!(find.options.len(), 3);
    assert!(
        find.options
            .iter()
            .all(|card| lobby.content.units[&card.id].tier == 3 && card.copies == 1)
    );
    lobby.act(
        0,
        BgAction::PickFind {
            uid: find.options[1].uid,
        },
    );
    assert_eq!(lobby.seat(0).hand[0].uid, find.options[1].uid);
    assert!(lobby.seat(0).finds.is_empty());

    // Sold, it pays 1 and gives its three copies back.
    let (gold, left) = (lobby.seat(0).gold, lobby.state.pool[BODY]);
    lobby.act(0, BgAction::Sell { uid: fused.uid });
    assert_eq!((lobby.seat(0).gold, lobby.state.pool[BODY]), (gold + 1, left + 3));
}

#[test]
fn r9260000_a_shop_card_says_it_completes_a_set() {
    let mut lobby = rich("completes");
    let shown = lobby.show(0, BODY);
    let completes = |lobby: &Lobby| {
        let view = bg_view(&lobby.state, &lobby.content, 0).own;
        assert!(
            view.hand
                .iter()
                .chain(view.board.iter().flatten())
                .all(|card| !card.completes)
        );
        let card = view.shop.units.iter().find(|card| card.uid == shown);
        card.expect("it is on show").completes
    };
    lobby.give(0, BODY);
    assert!(!completes(&lobby));
    // A Radiant copy is none to fuse with.
    let radiant = lobby.field(0, BODY, 2);
    super::rules::card_mut(lobby.seat_mut(0), radiant)
        .expect("made")
        .radiant = true;
    assert!(!completes(&lobby));
    // Two are enough where an augment says so.
    let pair = lobby.content.augments.values().find(|augment| {
        let fuses = |passive: &BgPassive| matches!(passive, BgPassive::FuseFrom { copies: 2, .. });
        augment.passives.iter().any(fuses)
    });
    let pair = pair.expect("an augment that fuses pairs").id.clone();
    let held = lobby.seat(0).augments.clone();
    hold(&mut lobby, &pair);
    assert!(completes(&lobby));
    lobby.seat_mut(0).augments = held;
    assert!(!completes(&lobby));
    // A Created copy counts, held or for sale.
    let made = lobby.field(0, BODY, 1);
    make_created(&mut lobby, made);
    assert!(completes(&lobby));
    let units = &mut lobby.seat_mut(0).shop.units;
    let sold = units.iter_mut().find(|card| card.uid == shown);
    let sold = sold.expect("it is on show");
    let copies = std::mem::take(&mut sold.copies);
    sold.created = true;
    *lobby.state.pool.get_mut(BODY).expect("it has a pool") += copies;
    assert!(completes(&lobby));
    lobby.act(0, BgAction::Buy { uid: shown });
    let fused = |card: &&super::BgCard| card.radiant && card.id == BODY;
    assert_eq!(lobby.seat(0).hand.iter().filter(fused).count(), 1);
}

#[test]
fn r9249002_two_duplicating_felinors_make_a_radiant_one() {
    for bought in [false, true] {
        let mut lobby = rich("two cats");
        assert_eq!(lobby.content.units[CAT].tier, 2);
        let left = lobby.state.pool[CAT];
        let first = lobby.give(0, CAT);
        if bought {
            lobby.play(0, first, 1, None);
            let second = lobby.show(0, CAT);
            assert_eq!(lobby.seat(0).board.iter().flatten().count(), 2);
            lobby.act(0, BgAction::Buy { uid: second });
        } else {
            lobby.give(0, CAT);
            lobby.play(0, first, 1, None);
        }
        let own = lobby.seat(0);
        assert!(own.board.iter().all(Option::is_none), "bought {bought}");
        assert_eq!(own.hand.len(), 1);
        let fused = own.hand[0].clone();
        assert!(fused.radiant && !fused.created);
        assert_eq!((fused.copies, lobby.state.pool[CAT]), (2, left - 2));

        // Its own Cry makes another Radiant one, and Radiant copies never fuse.
        lobby.play(0, fused.uid, 1, None);
        assert_eq!(lobby.seat(0).finds.len(), 1);
        let third = lobby.field(0, CAT, 3);
        super::rules::card_mut(lobby.seat_mut(0), third)
            .expect("fielded")
            .radiant = true;
        lobby.act(0, BgAction::Freeze { on: true });
        let board = &lobby.seat(0).board;
        assert_eq!(board.iter().flatten().filter(|card| card.radiant).count(), 3);
        lobby.whole();
    }
}

#[test]
fn r9249002_three_of_each_token_fuse() {
    for token in ["bg-felinor-token", "bg-sheep-token", "bg-runt"] {
        for created in 0..=3 {
            let mut lobby = rich("tokens");
            let held = [
                lobby.field(0, token, 1),
                lobby.field(0, token, 2),
                lobby.give(0, token),
            ];
            for uid in &held[..created] {
                make_created(&mut lobby, *uid);
            }
            lobby.act(0, BgAction::Freeze { on: true });
            let own = lobby.seat(0);
            assert!(
                own.board.iter().all(Option::is_none),
                "{token}, {created} Created"
            );
            assert_eq!(own.hand.len(), 1);
            let fused = own.hand[0].clone();
            assert!(fused.radiant && !fused.created && fused.id == token);
            assert_eq!(fused.copies, 0);
            assert_eq!(lobby.stats(0, fused.uid), (2, 2));
            lobby.play(0, fused.uid, 1, None);
            assert_eq!(lobby.seat(0).finds.len(), 1);
            lobby.whole();
        }
    }
}

#[test]
fn r9249002_bought_and_created_copies_fuse_and_the_pool_stays_exact() {
    let mut lobby = rich("mixed");
    let left = lobby.state.pool[CAT];
    let uid = lobby.give(0, CAT);
    lobby.play(0, uid, 4, None);
    let copy = lobby.seat(0).board[0].clone().expect("the first empty lane");
    assert!(copy.created && copy.id == CAT);
    assert_eq!(
        lobby.state.pool[CAT],
        left - 1,
        "a Created copy is none of the pool's"
    );
    let shown = lobby.show(0, CAT);
    lobby.act(0, BgAction::Buy { uid: shown });
    let fused = lobby.seat(0).hand[0].clone();
    assert!(fused.radiant);
    let gold = lobby.seat(0).gold;
    lobby.act(0, BgAction::Sell { uid: fused.uid });
    assert_eq!((lobby.seat(0).gold, lobby.state.pool[CAT]), (gold + 1, left));
    lobby.whole();
}

#[test]
fn r9249002_selective_breeding_fuses_a_unit_with_its_own_created_copy() {
    let mut lobby = rich("bred");
    hold(&mut lobby, "bg-aug-selective-breeding");
    lobby.seat_mut(0).tier = 4;
    let uid = lobby.give(0, CAT);
    lobby.play(0, uid, 1, None);
    let own = lobby.seat(0);
    assert!(own.board.iter().all(Option::is_none));
    assert!(own.hand.len() == 1 && own.hand[0].radiant);
    assert_eq!(own.hand[0].copies, 1);
}

#[test]
fn bg4_a_radiant_copy_never_fuses() {
    let mut lobby = rich("created");
    let left = lobby.state.pool[CAT];
    let uid = lobby.give(0, CAT);
    lobby.play(0, uid, 4, None);
    let copy = lobby.seat(0).board[0].clone().expect("the first empty lane");
    // R9941000: a Created copy sells for 1, and its copies were never the pool's.
    let gold = lobby.seat(0).gold;
    lobby.act(0, BgAction::Sell { uid: copy.uid });
    assert_eq!((lobby.seat(0).gold, lobby.state.pool[CAT]), (gold + 1, left - 1));
    for lane in [1, 2, 3] {
        let uid = lobby.field(0, BODY, lane);
        super::rules::card_mut(lobby.seat_mut(0), uid)
            .expect("fielded")
            .radiant = true;
    }
    lobby.act(0, BgAction::Freeze { on: true });
    assert_eq!(lobby.seat(0).board.iter().take(3).flatten().count(), 3);
}

#[test]
fn bg4_a_cry_aims_only_where_it_may_and_waits_for_no_one() {
    let mut lobby = rich("cry");
    let trainer = "bg-personal-trainer";
    // Nobody to choose: it is played all the same.
    let first = lobby.give(0, trainer);
    lobby.play(0, first, 1, None);
    assert_eq!(lobby.stats(0, first), (2, 3));
    let ship = lobby.field(0, "bg-more-padding", 5);
    let second = lobby.give(0, trainer);
    let play = |target| BgAction::Play {
        uid: second,
        lane: Some(2),
        target,
    };
    for target in [None, Some(ship), Some(second)] {
        assert_eq!(lobby.refused(0, play(target)), "Pick one of your Human Units.");
    }
    assert_eq!(
        bg_view(&lobby.state, &lobby.content, 0).own.hand[0].targets,
        Some(vec![first])
    );
    lobby.act(0, play(Some(first)));
    assert_eq!(lobby.stats(0, first), (3, 4));
}

#[test]
fn bg4_each_shop_rule_unit_does_what_its_text_says() {
    let mut lobby = rich("units");
    // Arg Arg Defender: its neighbors.
    let (left, right) = (lobby.field(0, BODY, 1), lobby.field(0, BODY, 3));
    let arg = lobby.give(0, "bg-arg-arg-defender");
    lobby.play(0, arg, 2, None);
    for uid in [left, right] {
        assert_eq!(lobby.stats(0, uid), (5, 4));
        assert!(has(&lobby, uid, KeywordKind::Taunt));
    }
    // Right-Hand Felinor: itself and the Unit to its left.
    let hand = lobby.give(0, "bg-right-hand-felinor");
    lobby.play(0, hand, 4, None);
    assert_eq!((lobby.stats(0, hand), lobby.stats(0, right)), ((4, 4), (7, 6)));
    // Bloodforged Crusader: every Human, now and later.
    let crusader = lobby.give(0, "bg-bloodforged-crusader");
    lobby.play(0, crusader, 5, None);
    assert_eq!(lobby.stats(0, crusader), (5, 7));
    let later = lobby.give(0, BODY);
    assert_eq!(lobby.stats(0, later), (5, 4));
    assert_eq!(
        lobby.seat(0).standing,
        [BgStanding {
            tribe: BgTribe::Human,
            also: Vec::new(),
            attack: 1,
            health: 1
        }]
    );
    // Sheeople, sold.
    lobby.act(0, BgAction::Sell { uid: hand });
    let sheeople = lobby.field(0, "bg-sheeople", 4);
    lobby.act(0, BgAction::Sell { uid: sheeople });
    let token = lobby.seat(0).hand.last().expect("a token").clone();
    assert_eq!(
        (token.id.as_str(), token.copies, token.created),
        ("bg-sheep-token", 0, false)
    );
    // The Trickster, and Overparameterized's price.
    let trickster = lobby.give(0, "bg-the-trickster");
    lobby.play(0, trickster, 4, None);
    assert_eq!(lobby.seat(0).backrow_less, 1);
    let card = lobby.seat(0).shop.backrow.clone().expect("a backrow card");
    let price = lobby.content.backrow[&card.id].price;
    let gold = lobby.seat(0).gold;
    lobby.act(0, BgAction::Buy { uid: card.uid });
    assert_eq!(
        (lobby.seat(0).gold, lobby.seat(0).backrow_less),
        (gold - price + 1, 0)
    );
}

#[test]
fn bg4_plagiarized_units_fuse_and_get_cheaper_together() {
    let mut lobby = rich("fuse");
    let dummy = lobby.field(0, "bg-plagiarized-mirror-firewall", 1);
    lobby.field(0, "bg-plagiarized-seedling-mind", 2);
    let model = lobby.show(0, "bg-plagiarized-overparameterized");
    let shown = lobby.seat(0).shop.units.last().expect("the shop's");
    assert_eq!(
        (
            shown.uid,
            super::shop::price_of(&lobby.content, lobby.seat(0), shown)
        ),
        (model, 1)
    );
    let left = lobby.state.pool["bg-plagiarized-mirror-firewall"];
    let gestalt = lobby.give(0, "bg-plagiarized-gestalt");
    lobby.play(0, gestalt, 5, Some(dummy));
    assert_eq!(lobby.stats(0, gestalt), (3 + 2, 6 + 5));
    assert!(has(&lobby, gestalt, KeywordKind::Taunt) && lobby.seat(0).board[0].is_none());
    assert_eq!(lobby.state.pool["bg-plagiarized-mirror-firewall"], left + 1);
}

#[test]
fn r9249004_end_of_turn_is_the_shops_close() {
    let mut lobby = rich("end-of-turn");
    let seedling = lobby.field(0, "bg-plagiarized-seedling-mind", 1);
    let juicer = lobby.field(0, "bg-joon-juicer", 2);
    let beside = lobby.field(0, BODY, 3);
    let mind = lobby.field(0, "bg-plagiarized-emergent-mind", 5);
    lobby.cast(0, "bg-the-coin", None);
    lobby.cast(0, "bg-the-coin", None);
    lobby.end();
    assert_eq!(lobby.stats(0, seedling), (2, 3));
    assert_eq!(lobby.stats(0, juicer), (5, 6));
    assert_eq!(lobby.stats(0, beside), (6, 5));
    assert_eq!(lobby.stats(0, mind), (4, 4), "two cards played this shop");
}

#[test]
fn bg4_azoth_sets_off_its_neighbors_cries() {
    let mut lobby = rich("azoth");
    let trainer = lobby.field(0, "bg-personal-trainer", 1);
    lobby.field(0, "bg-azoth", 2);
    let friend = lobby.field(0, BODY, 5);
    lobby.end();
    assert_eq!(
        (lobby.stats(0, trainer), lobby.stats(0, friend)),
        ((2, 3), (5, 4))
    );
}

#[test]
fn bg4_a_first_time_happens_once() {
    let mut lobby = rich("first-time");
    let initiate = lobby.field(0, "bg-intrepid-initiate", 1);
    lobby.cast(0, "bg-the-coin", None);
    assert_eq!(lobby.stats(0, initiate), (4, 2));
    assert!(has(&lobby, initiate, KeywordKind::DivineShield));
    lobby.cast(0, "bg-the-coin", None);
    assert_eq!(lobby.stats(0, initiate), (4, 2));
}

#[test]
fn a_dormant_unit_holds_its_lane_and_sits_its_rounds_out() {
    let mut lobby = Lobby::new("dormant", 2);
    let machine = lobby.give(0, "bg-plagiarized-patient-machine");
    lobby.play(0, machine, 2, None);
    let other = lobby.give(0, BODY);
    let play = BgAction::Play {
        uid: other,
        lane: Some(2),
        target: None,
    };
    assert_eq!(lobby.refused(0, play), "That lane is taken.");
    lobby.end();
    assert!(
        lobby.state.fights[0].input.p1.units.is_empty() && lobby.state.fights[0].input.p2.units.is_empty()
    );
    lobby.end();
    lobby.end();
    let fielded = lobby.seat(0).fielded.as_ref().expect("a warband");
    assert_eq!(fielded.warband.units.len(), 1);
}

#[test]
fn r9249003_a_trap_is_gone_after_its_combat_and_a_field_spell_stays() {
    let mut lobby = rich("backrow");
    lobby.seat_mut(0).tier = 2;
    let trap = lobby.give(0, "bg-plagiarized-false-positive");
    let well = lobby.give(0, "bg-mana-well");
    lobby.play(0, trap, 1, None);
    let twin = lobby.give(0, "bg-plagiarized-false-positive");
    let play = |lane| BgAction::Play {
        uid: twin,
        lane: Some(lane),
        target: None,
    };
    assert_eq!(
        lobby.refused(0, play(2)),
        "Plagiarized: False Positive is already set: one of each Trap at a time."
    );
    assert_eq!(
        lobby.refused(0, play(3)),
        "That backrow slot opens at a higher tavern tier."
    );
    lobby.act(0, play(1));
    lobby.play(0, well, 2, None);
    lobby.end();
    assert!(
        lobby.seat(0).backrow[0].is_some(),
        "armed until its combat is over"
    );
    assert_eq!(
        lobby
            .seat(0)
            .fielded
            .as_ref()
            .expect("a warband")
            .warband
            .backrow
            .len(),
        2
    );
    lobby.end();
    assert!(lobby.seat(0).backrow[0].is_none());
    assert_eq!(lobby.seat(0).backrow[1].as_ref().map(|card| card.uid), Some(well));
    assert_eq!(lobby.seat(0).gold, BG_GOLD_START + 1 + 1, "Mana Well");
    // R9941000: a Field Spell sells for 1 from the backrow.
    lobby.act(0, BgAction::Sell { uid: well });
    assert_eq!(lobby.seat(0).gold, BG_GOLD_START + 1 + 1 + 1);
    assert!(lobby.seat(0).backrow[1].is_none());
    assert_eq!(BG_BACKROW_SLOTS[BG_TIER_MAX as usize - 1], BG_LANES);
}

#[test]
fn bg6_every_tavern_spell_can_be_cast_and_says_when_it_cannot() {
    let base = {
        let mut lobby = rich("spells");
        lobby.seat_mut(0).tier = 3;
        lobby.seat_mut(0).foe_units = vec![BODY.into()];
        lobby
    };
    for id in base.content.spells.keys() {
        let mut lobby = Lobby {
            state: base.state.clone(),
            content: base.content.clone(),
        };
        let uid = lobby.give(0, id);
        let aimed = super::rules::targets_of(
            &lobby.content,
            lobby.seat(0),
            &Source::Spell(id.clone()),
            BgTrigger::Cast,
        )
        .is_some();
        let cast = |target| BgAction::Play {
            uid,
            lane: None,
            target,
        };
        if !aimed {
            lobby.act(0, cast(None));
            continue;
        }
        let in_shop = lobby.content.spells[id].rules.iter().any(|rule| rule.in_shop);
        let wanted = lobby.content.spells[id]
            .rules
            .iter()
            .find_map(|rule| rule.target.as_ref())
            .and_then(super::shop::wanted_of);
        let shown = in_shop.then(|| std::mem::take(&mut lobby.seat_mut(0).shop.units));
        let refusal = lobby.refused(0, cast(None));
        if let Some(units) = shown {
            lobby.seat_mut(0).shop.units = units;
        }
        let none = if in_shop {
            "The shop has no Unit to use this on."
        } else {
            "You have no Unit to use this on."
        };
        let pick = wanted.as_ref().map(|wanted| wanted.pick.as_str());
        assert_eq!(
            refusal,
            wanted.as_ref().map_or(none, |wanted| wanted.none.as_str()),
            "{id}"
        );
        let beasts = id == "bg-release-a-beast";
        let unit = lobby.field(
            0,
            if beasts {
                "bg-a-wee-whelp"
            } else {
                "bg-the-trickster"
            },
            1,
        );
        let first = lobby.seat(0).shop.units[0].uid;
        let (unit, other) = if in_shop { (first, unit) } else { (unit, first) };
        assert_eq!(
            lobby.refused(0, cast(None)),
            pick.unwrap_or("Choose a Unit first."),
            "{id}"
        );
        assert_eq!(
            lobby.refused(0, cast(Some(other))),
            pick.unwrap_or("That Unit cannot be chosen for this."),
            "{id}"
        );
        // Less what every cast changes.
        let mut before = lobby.seat(0).clone();
        lobby.act(0, cast(Some(unit)));
        before.hand.retain(|card| card.uid != uid);
        before.counts = lobby.seat(0).counts;
        before.spells_cast = lobby.seat(0).spells_cast;
        assert_ne!(before, *lobby.seat(0), "{id} changed nothing");
    }
}

#[test]
fn r10354000_a_card_that_wants_a_kind_of_unit_says_which() {
    let mut lobby = rich("rewind");
    let rewind = lobby.give(0, "bg-rewind");
    let cast = |target| BgAction::Play {
        uid: rewind,
        lane: None,
        target,
    };
    let silent = lobby.field(0, "bg-more-padding", 1);
    assert_eq!(lobby.refused(0, cast(None)), "You have no Unit with a Cry.");
    assert_eq!(
        lobby.refused(0, cast(Some(silent))),
        "You have no Unit with a Cry."
    );
    let cry = lobby.field(0, "bg-personal-trainer", 2);
    assert_eq!(lobby.refused(0, cast(None)), "Pick one of your Units with a Cry.");
    assert_eq!(
        lobby.refused(0, cast(Some(silent))),
        "Pick one of your Units with a Cry."
    );
    lobby.act(0, cast(Some(cry)));
}

#[test]
fn r10354000_every_kind_of_unit_the_content_aims_at_has_its_words() {
    let content = super::bg_content();
    let units = content
        .units
        .values()
        .flat_map(|unit| unit.rules.iter().chain(unit.radiant_rules.iter().flatten()));
    let spells = content.spells.values().flat_map(|spell| &spell.rules);
    let powers = content.heroes.values().flat_map(|hero| &hero.power.rules);
    let aimed = units.chain(spells).chain(powers);
    let of_a_kind: Vec<_> = aimed
        .filter(|rule| rule.target.is_some_and(|filter| filter != BgFilter::default()))
        .collect();
    assert!(of_a_kind.len() > 8, "{of_a_kind:?}");
    for rule in of_a_kind {
        let words = rule.target.as_ref().and_then(super::shop::wanted_of);
        assert!(words.is_some() && !rule.in_shop, "{rule:?}");
    }
    assert!(super::shop::wanted_of(&BgFilter::default()).is_none());
}

#[test]
fn r9254004_a_rain_checked_unit_is_in_the_next_shop_for_less() {
    let mut lobby = rich("rain check");
    let shown: Vec<u32> = lobby.seat(0).shop.units.iter().map(|card| card.uid).collect();
    let kept = shown[0];
    lobby.cast(0, "bg-rain-check", Some(kept));
    let price = |lobby: &Lobby| {
        let view = bg_view(&lobby.state, &lobby.content, 0);
        let unit = view.own.shop.units.iter().find(|card| card.uid == kept);
        unit.map(|card| (card.gold, card.kept))
    };
    assert_eq!(price(&lobby), Some((3, true)), "less in the next shop alone");
    let again = lobby.give(0, "bg-rain-check");
    let twice = BgAction::Play {
        uid: again,
        lane: None,
        target: Some(kept),
    };
    assert_eq!(lobby.refused(0, twice), "That Unit cannot be chosen for this.");
    lobby.act(0, lobby.refresh());
    let units = &lobby.seat(0).shop.units;
    assert_eq!(
        units.len() as i32,
        BG_SHOP_UNITS[0],
        "it takes a place of the shop"
    );
    assert!(
        units
            .iter()
            .all(|card| card.uid == kept || !shown.contains(&card.uid))
    );
    lobby.next_shop();
    assert_eq!(lobby.seat(0).shop.units.len() as i32, BG_SHOP_UNITS[0]);
    assert_eq!(price(&lobby), Some((2, false)));
    let gold = lobby.seat(0).gold;
    lobby.act(0, BgAction::Buy { uid: kept });
    assert_eq!(gold - lobby.seat(0).gold, 2);
    let bought = lobby.card(0, kept);
    assert_eq!(
        (bought.less, bought.kept),
        (0, None),
        "a card like any other in hand"
    );
    // One it is not bought in lets it go, its copy back in the pool (`Lobby::whole`).
    let mut lobby = rich("rain check");
    lobby.cast(0, "bg-rain-check", Some(kept));
    lobby.next_shop();
    lobby.next_shop();
    assert_eq!(price(&lobby), None);
    // In a frozen shop it is there with the others, and still for less.
    let mut lobby = rich("rain check");
    lobby.cast(0, "bg-rain-check", Some(kept));
    lobby.act(0, BgAction::Freeze { on: true });
    lobby.next_shop();
    assert_eq!(price(&lobby), Some((2, false)));
    assert!(
        shown
            .iter()
            .all(|uid| lobby.seat(0).shop.units.iter().any(|card| card.uid == *uid))
    );
}

#[test]
fn r9254005_cries_and_ends_of_turn_trigger_again() {
    let set = |lobby: &mut Lobby, id: &str, radiant: bool| {
        lobby.seat_mut(0).tier = BG_TIER_MAX;
        let uid = lobby.give(0, id);
        lobby.play(0, uid, 1, None);
        lobby.seat_mut(0).backrow[0].as_mut().expect("it").radiant = radiant;
    };
    // Intrepid Initiate stands for any body: what Adorable Infestation and the like give is a spell's, and once.
    for (radiant, times) in [(false, 2), (true, 3)] {
        let mut lobby = rich("again");
        set(&mut lobby, "bg-double-counting", radiant);
        let trainer = lobby.give(0, "bg-personal-trainer");
        let body = lobby.field(0, BODY, 2);
        let plain = lobby.stats(0, body);
        let targets = {
            let source = Source::Unit(trainer);
            super::rules::targets_of(&lobby.content, lobby.seat(0), &source, BgTrigger::Cry)
        };
        lobby.play(0, trainer, 1, targets.map(|_| body));
        let more = lobby.stats(0, body);
        let mut once = rich("again");
        let trainer = once.give(0, "bg-personal-trainer");
        let body = once.field(0, BODY, 2);
        let targets = {
            let source = Source::Unit(trainer);
            super::rules::targets_of(&once.content, once.seat(0), &source, BgTrigger::Cry)
        };
        once.play(0, trainer, 1, targets.map(|_| body));
        let one = once.stats(0, body);
        let gain = (one.0 - plain.0, one.1 - plain.1);
        assert_ne!(gain, (0, 0));
        assert_eq!(
            (more.0 - plain.0, more.1 - plain.1),
            (gain.0 * times, gain.1 * times)
        );
    }
    // The end of a turn, a backrow card's too, and each time draws anew.
    for (radiant, times) in [(false, 2), (true, 3)] {
        let mut lobby = rich("ends");
        set(&mut lobby, "bg-joint-filing", radiant);
        let cluster = lobby.give(0, "bg-plagiarized-compute-cluster");
        lobby.play(0, cluster, 2, None);
        // Three of one Unit would fuse.
        let bodies = [(1, BODY), (3, BODY), (5, "bg-felinorsvshumans-084")];
        let bodies = bodies.map(|(lane, id)| lobby.field(0, id, lane));
        lobby.end();
        let total: i32 = bodies.iter().map(|uid| lobby.card(0, *uid).attack).sum();
        assert_eq!(total, 2 * times, "2 Units each time");
    }
    // What a hero power or an augment does is no card's.
    let mut lobby = rich("not a power's");
    set(&mut lobby, "bg-joint-filing", false);
    let own = lobby.seat(0).clone();
    lobby.with(|table| assert_eq!(table.more_times(0, BgTrigger::ShopEnd), 1));
    assert_eq!(own.hero.as_deref(), Some(super::testing::QUIET_HERO));
}

#[test]
fn r9254006_a_unit_wears_one_top_hat() {
    let mut lobby = rich("top hat");
    lobby.seat_mut(0).tier = BG_TIER_MAX;
    let unit = lobby.field(0, BODY, 1);
    let hat = "bg-scandalous-top-hat";
    lobby.cast(0, hat, Some(unit));
    lobby.cast(0, hat, Some(unit));
    let (attack, health) = lobby.stats(0, unit);
    assert_eq!((attack, health), (6, 5), "each gives its +1/+1");
    let view = bg_view(&lobby.state, &lobby.content, 0);
    let shown = view.own.board[0].as_ref().expect("it");
    assert_eq!(shown.will.as_deref(), Some(hat));
    lobby.field_strong(1);
    let hats = |lobby: &Lobby| lobby.seat(0).hand.iter().filter(|card| card.id == hat).count();
    // Of two seats, a loss has no cap.
    let lose = |lobby: &mut Lobby| {
        lobby.seat_mut(0).health = 40;
        lobby.next_shop();
    };
    lose(&mut lobby);
    assert_eq!(hats(&lobby), 1, "one hat, however many it was given");
    lose(&mut lobby);
    assert_eq!(hats(&lobby), 2, "it wears it still, and died again");
    let counting = lobby.give(0, "bg-double-counting");
    lobby.play(0, counting, 1, None);
    lose(&mut lobby);
    assert_eq!(hats(&lobby), 4, "its Death effects trigger an additional time");
    // Alone it lives, and leaves nothing.
    let mut lobby = rich("top hat");
    let unit = lobby.field(0, BODY, 1);
    lobby.cast(0, hat, Some(unit));
    lobby.next_shop();
    assert_eq!(hats(&lobby), 0);
}

#[test]
fn bg5_every_fifth_unit_bought_adds_one_and_every_third_when_radiant() {
    for (radiant, every) in [(false, 5), (true, 3)] {
        let mut lobby = rich("frequent");
        lobby.seat_mut(0).tier = 2;
        let card = lobby.give(0, "bg-frequent-buyer-card");
        lobby.play(0, card, 1, None);
        lobby.seat_mut(0).backrow[0].as_mut().expect("it").radiant = radiant;
        let spell = lobby.seat(0).shop.spell.as_ref().expect("a spell").uid;
        lobby.act(0, BgAction::Buy { uid: spell });
        lobby.seat_mut(0).hand.clear();
        for bought in 1..=10 {
            let uid = lobby.show(0, BODY);
            lobby.act(0, BgAction::Buy { uid });
            let hand = std::mem::take(&mut lobby.seat_mut(0).hand);
            let extra = usize::from(bought % every == 0);
            assert_eq!(hand.len(), 1 + extra, "Unit {bought}: a spell does not count");
            assert!(hand.iter().all(|card| lobby.content.units[&card.id].tier <= 2));
            lobby.with(|table| hand.iter().for_each(|card| table.give_back(card)));
        }
    }
}

#[test]
fn bg6_the_tutor_finds_the_targets_tribe() {
    let mut lobby = rich("tutor");
    lobby.seat_mut(0).tier = 3;
    let tutor = lobby.give(0, "bg-kys-private-tutor");
    let cast = |target| BgAction::Play {
        uid: tutor,
        lane: None,
        target: Some(target),
    };
    let tribeless = lobby
        .content
        .units
        .values()
        .find(|unit| unit.tribes.is_empty() && !unit.token);
    let tribeless = tribeless.expect("one").id.clone();
    let plain = lobby.field(0, &tribeless, 1);
    assert_eq!(
        lobby.refused(0, cast(plain)),
        "You have no Unit that has a tribe."
    );
    let cat = lobby.field(0, "bg-duplicating-felinors", 2);
    lobby.act(0, cast(cat));
    let options = &lobby.seat(0).finds[0].options;
    assert_eq!(options.len(), crate::config::BG_FIND_OPTIONS);
    for card in options {
        let unit = &lobby.content.units[&card.id];
        assert!(
            unit.tribes.contains(&BgTribe::Felinor) && unit.tier <= 3,
            "{}",
            card.id
        );
    }
}

#[test]
fn bg6_spells_do_what_they_say() {
    let mut lobby = rich("spell-by-spell");
    lobby.seat_mut(0).tier = 4;
    let unit = lobby.field(0, BODY, 1);
    lobby.cast(0, "bg-fortify", Some(unit));
    assert_eq!(lobby.stats(0, unit), (4, 6));
    lobby.cast(0, "bg-rapid-replenish", None);
    for _ in 0..3 {
        lobby.act(0, lobby.refresh());
    }
    assert_eq!(lobby.seat(0).gold, RICH);
    lobby.act(0, lobby.refresh());
    assert_eq!(lobby.seat(0).gold, RICH - 1);
    // One tier up, its gains kept and its copy swapped.
    let left = lobby.state.pool[BODY];
    lobby.cast(0, "bg-tireless-cultivation", Some(unit));
    let card = lobby.card(0, unit).clone();
    assert_eq!(
        (lobby.content.units[&card.id].tier, card.health, card.copies),
        (2, 3, 1)
    );
    assert_eq!(lobby.state.pool[BODY], left + 1);
    // Radiant without a triple: no find, and only the one copy back.
    let plain = lobby.field(0, BODY, 2);
    lobby.cast(0, "bg-jelly-bean-crumb", Some(plain));
    assert_eq!(
        (lobby.card(0, plain).radiant, lobby.card(0, plain).copies),
        (true, 1)
    );
    // The loan: 3 now, 4 less next round.
    lobby.seat_mut(0).gold = 0;
    lobby.cast(0, "bg-short-term-loan", None);
    assert_eq!(lobby.seat(0).gold, 3);
    lobby.next_shop();
    assert_eq!(lobby.seat(0).gold, BG_GOLD_START + 1 - 4);
    // A perfect find completes a pair or shares a tribe.
    lobby.cast(0, "bg-zephrys", None);
    let own = lobby.seat(0);
    assert!(own.finds[0].options.iter().all(|card| {
        let unit = &lobby.content.units[&card.id];
        own.board.iter().flatten().any(|held| {
            held.id == unit.id
                || lobby.content.units[&held.id]
                    .tribes
                    .iter()
                    .any(|tribe| unit.tribes.contains(tribe))
        })
    }));
}

/// Its Unit has no tribe, so nothing but the copy makes it the perfect one.
#[test]
fn bg6_a_perfect_find_counts_a_created_copy() {
    let mut lobby = rich("perfect");
    lobby.seat_mut(0).tier = 2;
    let sun = "bg-chosen-by-the-sun";
    let held = lobby.field(0, sun, 1);
    make_created(&mut lobby, held);
    for _ in 0..4 {
        lobby.cast(0, "bg-zephrys", None);
    }
    let finds = &lobby.seat(0).finds;
    assert_eq!(finds.len(), 4);
    assert!(
        finds
            .iter()
            .all(|find| find.options.iter().any(|card| card.id == sun))
    );
}

#[test]
fn a_spell_in_a_spell_ends() {
    let mut lobby = rich("nested");
    lobby.seat_mut(0).tier = 5;
    lobby.field(0, "bg-duplicating-felinors", 1);
    // A pool of only this: each cast would set off four more.
    lobby.content.spells.retain(|id, _| id == "bg-joggs-box");
    lobby.cast(0, "bg-joggs-box", None);
}

fn with_hero(seed: &str, hero: &str) -> Lobby {
    let mut lobby = rich(seed);
    assert!(lobby.content.heroes.contains_key(hero), "{hero}");
    lobby.seat_mut(0).hero = Some(hero.into());
    lobby
}

#[test]
fn bg7_a_hero_power_costs_its_gold_once_a_round() {
    let mut lobby = with_hero("gary", "bg-hero-gary");
    assert_eq!(
        lobby.refused(0, lobby.power(None)),
        "You have no Unit to use this on."
    );
    let unit = lobby.field(0, BODY, 1);
    lobby.act(0, lobby.power(Some(unit)));
    let (attack, health) = lobby.stats(0, unit);
    assert_eq!((attack - 4) + (health - 3), 4, "a flip is one or the other");
    assert_eq!(lobby.seat(0).gold, RICH - 1);
    assert_eq!(
        lobby.refused(0, lobby.power(Some(unit))),
        "You can use your hero power again next round."
    );
    lobby.next_shop();
    lobby.act(0, lobby.power(Some(unit)));
}

#[test]
fn r9249005_a_combat_rule_changes_the_warband_and_nothing_in_the_shop() {
    let mut lobby = with_hero("fender", "bg-hero-big-d-fender");
    let taunt = lobby.field(0, "bg-midrange-menace", 1);
    lobby.field(0, BODY, 2);
    lobby.with(|table| {
        table.seat_mut(0).next_combat = vec![super::BgEffect::Buff {
            to: super::BgSelect {
                who: super::BgWho::Board,
                filter: Default::default(),
                random: None,
            },
            attack: 2,
            health: 0,
            keywords: Vec::new(),
            per_card_played: false,
        }]
    });
    lobby.end();
    let units = &lobby.seat(0).fielded.as_ref().expect("a warband").warband.units;
    assert_eq!(units[0].buffs.map(|buffs| buffs.attack), Some(5));
    assert_eq!(units[0].keywords, [Keyword::Armor { n: 1 }]);
    assert_eq!(units[1].buffs.map(|buffs| buffs.attack), Some(2));
    assert_eq!(lobby.stats(0, taunt), (4, 5));
    assert!(lobby.seat(0).next_combat.is_empty());
}

#[test]
fn r9249008_an_offer_comes_on_rounds_3_6_and_9_and_never_shows_one_picked() {
    for seed in 0..20 {
        let mut lobby = Lobby::new(&format!("offers-{seed}"), 4);
        for own in &mut lobby.state.seats {
            own.health = 99;
        }
        for round in 2..=10 {
            lobby.next_shop();
            assert_eq!(
                lobby.seat(0).offer.is_some(),
                [3, 6, 9].contains(&round),
                "round {round}"
            );
            let Some(offer) = lobby.seat(0).offer.clone() else {
                continue;
            };
            let tier = lobby.state.augment_tiers[round as usize / 3 - 1];
            for seat in 0..4 {
                let offer = lobby.seat(seat).offer.clone().expect("everyone picks at once");
                assert_eq!(offer.options.len(), 3);
                assert!(
                    round > 3 || bg_offer_stands(&lobby.content, &offer.options),
                    "{:?}",
                    offer.options
                );
                for id in &offer.options {
                    assert!(lobby.content.augments[id].rounds.contains(&round));
                    assert_eq!(lobby.content.augments[id].tier, tier);
                }
            }
            let id = offer.options[0].clone();
            lobby.act(0, BgAction::SwapAugment { id: id.clone() });
            assert_eq!(
                lobby.refused(0, BgAction::SwapAugment { id }),
                "That is not one of the options.",
                "twice swaps no other"
            );
            let options = lobby.seat(0).offer.as_ref().expect("still open").options.clone();
            assert_ne!(
                lobby.seat(0).offer.as_ref().expect("still open").options[0],
                offer.options[0]
            );
            assert_eq!(
                lobby.refused(
                    0,
                    BgAction::SwapAugment {
                        id: options[0].clone()
                    }
                ),
                "You have swapped that one already."
            );
            let picked = lobby.seat(0).augments.iter().map(|held| held.id.clone());
            let mut once: Vec<String> = match round {
                9 => picked.chain(options.clone()).collect(),
                _ => lobby.seat(0).seen_augments.clone(),
            };
            let shown = once.len();
            once.sort();
            once.dedup();
            assert_eq!(once.len(), shown, "round {round}");
            lobby.act(
                0,
                BgAction::PickAugment {
                    id: options[2].clone(),
                },
            );
        }
        assert_eq!(lobby.seat(0).augments.len(), 3);
        assert_eq!(
            lobby.seat(1).augments.len(),
            3,
            "an offer left open is its first option"
        );
    }
}

#[test]
fn r9249008_every_option_and_every_swap_is_of_the_rounds_tier() {
    for (at, (tiers, _)) in BG_AUGMENT_TIER_WEIGHTS.into_iter().enumerate() {
        for (seed, fields) in [(0, true), (1, false), (2, true), (3, false)] {
            let mut lobby = Lobby::new(&format!("tier-{at}-{seed}"), 2);
            lobby.state.augment_tiers = tiers;
            if fields {
                lobby.field(0, BODY, 1);
            }
            for (round, tier) in BG_AUGMENT_ROUNDS.into_iter().zip(tiers) {
                for own in &mut lobby.state.seats {
                    own.health = 99;
                }
                lobby.reach(round);
                let options = |lobby: &Lobby| lobby.seat(0).offer.clone().expect("an offer").options;
                let holds = |lobby: &Lobby, options: &[String]| {
                    assert!(bg_offer_of_tier(&lobby.state, &lobby.content, options));
                    for (at, id) in options.iter().enumerate() {
                        assert_eq!(lobby.content.augments[id].tier, tier, "round {round}: {id}");
                        assert!(!options[at + 1..].contains(id), "{options:?}");
                        assert!(lobby.seat(0).augments.iter().all(|held| held.id != *id), "{id}");
                    }
                };
                holds(&lobby, &options(&lobby));
                for option in 0..3 {
                    let id = options(&lobby)[option].clone();
                    lobby.act(0, BgAction::SwapAugment { id: id.clone() });
                    let options = options(&lobby);
                    holds(&lobby, &options);
                    assert!(!options.contains(&id), "{id} for itself");
                }
                let id = options(&lobby)[seed % 3].clone();
                lobby.act(0, BgAction::PickAugment { id });
            }
        }
    }
}

/// What is left to draw as each best one is picked, down to none: a made-up set of augments, all of one round.
#[test]
fn r9249008_the_guards_give_way_before_the_tier_does() {
    use BgAugmentCategory::{Board, Economy, Quest, Shop, Streak};
    let mut lobby = Lobby::new("gives-way", 2);
    lobby.reach(3);
    lobby.state.augment_tiers[0] = BgAugmentTier::Gold;
    let plain = lobby.content.augments.values().next().expect("one").clone();
    lobby.content.augments = [
        ("kept-1", Economy),
        ("kept-2", Shop),
        ("going", Board),
        ("new-1", Quest),
        ("new-2", Quest),
        ("new-shop", Shop),
        ("new-streak", Streak),
        ("old", Quest),
        ("old-shop", Shop),
        ("old-streak", Streak),
        ("gone", Quest),
        ("silver", Quest),
    ]
    .into_iter()
    .map(|(id, category)| {
        let augment = BgAugment {
            id: id.into(),
            category,
            tier: match id {
                "silver" => BgAugmentTier::Silver,
                _ => BgAugmentTier::Gold,
            },
            rounds: vec![3],
            tribe: None,
            ..plain.clone()
        };
        (augment.id.clone(), augment)
    })
    .collect();
    let named = |ids: &[&str]| ids.iter().map(|id| id.to_string()).collect::<Vec<_>>();
    let offer = BgOffer {
        options: named(&["kept-1", "kept-2", "going"]),
        swapped: vec![true, false, false],
    };
    // "gone" was swapped for "kept-1".
    lobby.seat_mut(0).seen_augments = named(&[
        "old",
        "old-shop",
        "old-streak",
        "gone",
        "kept-2",
        "going",
        "kept-1",
    ]);
    lobby.seat_mut(0).augments.clear();
    for expected in [
        &["new-1", "new-2"][..],
        &["new-shop"],
        &["new-streak"],
        &["old"],
        &["old-shop"],
        &["old-streak"],
        &["gone"],
        &[],
    ] {
        let left = augments_left(&lobby.state, &lobby.content, lobby.seat(0), &offer, 2);
        let left: Vec<String> = left.into_iter().map(|(id, _)| id).collect();
        assert_eq!(left, expected);
        for id in left {
            lobby.seat_mut(0).augments.push(BgHeld {
                id,
                ..BgHeld::default()
            });
        }
    }
}

/// Every option of every offer swapped, so the guards are asked of what a swap brings too.
#[test]
fn r9249008_no_offer_and_no_swap_breaks_a_guard() {
    let stands_beside = |lobby: &Lobby, id: &String, others: &[String]| {
        others
            .iter()
            .all(|other| bg_offer_stands(&lobby.content, &[id.clone(), other.clone()]))
    };
    // Drawn as the last of what the seat had seen by then: `before` ids came before it.
    let holds = |lobby: &Lobby, before: usize, id: &String, others: &[String]| {
        if stands_beside(lobby, id, others) {
            return;
        }
        let round = lobby.state.round;
        assert!(round > 3, "{id} beside {others:?}");
        let tier = lobby.content.augments[id].tier;
        let mut unseen = lobby.content.augments.values().filter(|augment| {
            augment.tier == tier
                && augment.rounds.contains(&round)
                && !lobby.seat(0).seen_augments[..before].contains(&augment.id)
        });
        assert!(
            unseen.all(|augment| !stands_beside(lobby, &augment.id, others)),
            "round {round}: {id} beside {others:?}"
        );
    };
    for seed in 0..40 {
        let mut lobby = Lobby::new(&format!("guard-{seed}"), 2);
        lobby.field(0, BODY, 1);
        for round in BG_AUGMENT_ROUNDS {
            for own in &mut lobby.state.seats {
                own.health = 99;
            }
            lobby.reach(round);
            let options = lobby.seat(0).offer.clone().expect("an offer").options;
            let before = lobby.seat(0).seen_augments.len() - options.len();
            for (at, id) in options.iter().enumerate() {
                holds(&lobby, before + at, id, &options[..at]);
            }
            for option in 0..3 {
                let options = lobby.seat(0).offer.clone().expect("an offer").options;
                let id = options[option].clone();
                lobby.act(0, BgAction::SwapAugment { id });
                let mut options = lobby.seat(0).offer.clone().expect("still open").options;
                let id = options.remove(option);
                holds(&lobby, lobby.seat(0).seen_augments.len() - 1, &id, &options);
            }
            let id = lobby.seat(0).offer.clone().expect("an offer").options[0].clone();
            lobby.act(0, BgAction::PickAugment { id });
        }
    }
    let content = super::bg_content();
    let stands = |ids: &[&str]| {
        let ids: Vec<String> = ids.iter().map(|id| format!("bg-aug-{id}")).collect();
        bg_offer_stands(&content, &ids)
    };
    assert!(stands(&["stimmycheck", "handyman", "last-words"]));
    assert!(
        !stands(&["stimmycheck", "handyman", "sore-loser"]),
        "economy beside streak"
    );
    assert!(
        !stands(&["extra-shelf", "handyman", "window-shopping"]),
        "one category twice"
    );
}

#[test]
fn bg8_one_tier_sequence_a_lobby_by_its_weights() {
    let mut firsts = [0; 3];
    for seed in 0..1000 {
        let mut lobby = Lobby::new("tiers", 2);
        lobby.state.seed = format!("tiers-{seed}");
        let tiers = lobby.with(|table| table.draw_augment_tiers());
        firsts[match tiers[0] {
            BgAugmentTier::Silver => 0,
            BgAugmentTier::Gold => 1,
            BgAugmentTier::Prismatic => 2,
        }] += 1;
        if seed == 0 {
            lobby.whole();
        }
    }
    // 28, 71 and 9 of 109 by the weights.
    assert!(
        (200..320).contains(&firsts[0]) && (580..720).contains(&firsts[1]) && (40..130).contains(&firsts[2]),
        "{firsts:?}"
    );
}

#[test]
fn r9249001_a_dry_pool_shows_less_and_a_named_unit_holds_no_copy() {
    let mut lobby = rich("dry");
    for left in lobby.state.pool.values_mut() {
        *left = 0;
    }
    let shown: Vec<_> = lobby
        .state
        .seats
        .iter()
        .flat_map(|own| own.shop.units.clone())
        .collect();
    let next = bg_step(
        &lobby.state,
        &lobby.content,
        &entry(
            0,
            BgStep::Act {
                seat: 0,
                action: lobby.refresh(),
            },
        ),
    )
    .expect("a refresh of what is left");
    // Only what the shop itself gave back is there to draw.
    assert!(next.seats[0].shop.units.len() <= shown.len());
    // A card that names a Unit still gives it, made of no copy.
    let named = super::rules::Table::new(&lobby.state, &lobby.content, 1, "").take(0, BODY);
    assert_eq!((named.id.as_str(), named.copies, named.created), (BODY, 0, false));
}

#[test]
fn fusing_adds_the_armor_of_its_copies_up() {
    let mut lobby = Lobby::new("armor", 2);
    let (one, two) = (lobby.field(0, BODY, 1), lobby.field(0, BODY, 2));
    lobby.with(|table| {
        for uid in [one, two] {
            table.change(0, uid, 0, 0, &[Keyword::Armor { n: 1 }, Keyword::Taunt]);
        }
    });
    lobby.give(0, BODY);
    lobby.act(0, BgAction::Freeze { on: true });
    assert_eq!(
        lobby.seat(0).hand[0].keywords,
        [Keyword::Armor { n: 2 }, Keyword::Taunt]
    );
}

/// A rule of a sale runs once the Unit is out: its reward has the place it leaves, and all it holds goes back.
#[test]
fn a_sold_units_reward_takes_its_place() {
    let mut lobby = rich("sold");
    lobby.content.units.get_mut(BODY).expect("a Unit").rules = vec![
        serde_json::from_value(serde_json::json!({
            "on": "sold",
            "effects": [
                {"type": "add", "card": "bg-the-coin"},
                {"type": "buff", "to": {"who": "adjacent"}, "attack": 1}
            ]
        }))
        .expect("a rule"),
    ];
    for _ in 0..BG_HAND_MAX - 1 {
        lobby.give(0, "bg-the-coin");
    }
    let uid = lobby.give(0, BODY);
    let left = lobby.state.pool[BODY];
    lobby.act(0, BgAction::Sell { uid });
    let hand = &lobby.seat(0).hand;
    assert_eq!(hand.len(), BG_HAND_MAX);
    assert!(hand.iter().all(|card| card.id == "bg-the-coin"));
    assert_eq!(lobby.state.pool[BODY], left + 1);
    // From the board its rule still knows who stood beside it.
    let sold = lobby.field(0, BODY, 2);
    let beside = lobby.field(0, "bg-duplicating-felinors", 3);
    let (attack, health) = lobby.stats(0, beside);
    lobby.act(0, BgAction::Sell { uid: sold });
    assert_eq!(lobby.stats(0, beside), (attack + 1, health));
}

/// BG3: a rule of the one combat that draws from the pool leaves it whole.
#[test]
fn r9249005_a_next_combats_effects_leave_the_pool_as_it_was() {
    let mut lobby = rich("next-combat");
    lobby.seat_mut(0).next_combat = serde_json::from_value(serde_json::json!([
        {"type": "add", "card": BODY, "n": 3},
        {"type": "tierUp", "n": 1}
    ]))
    .expect("effects");
    let (pool, own) = (lobby.state.pool.clone(), lobby.seat(0).clone());
    lobby.with(|table| table.field(0));
    assert_eq!((&lobby.state.pool, lobby.seat(0)), (&pool, &own));
    lobby.end();
}

/// A spell this shop refuses is passed over: a bot remembers no refusal, so it would offer it for ever.
#[test]
fn bg11_a_bot_plays_on_past_a_spell_that_is_refused() {
    let mut lobby = rich("stuck");
    lobby
        .content
        .spells
        .get_mut("bg-the-coin")
        .expect("a spell")
        .rules = vec![
        serde_json::from_value(serde_json::json!({"on": "cast", "effects": [{"type": "armTrap"}]}))
            .expect("a rule"),
    ];
    lobby.with(|table| {
        for at in 0..super::shop::slots_at(table.seat(0).tier) {
            let card = table.take(0, "bg-tyrants-monocle");
            table.seat_mut(0).backrow[at] = Some(card);
        }
    });
    // With no gold it finds no Unit to field, which could take a slot and empty another (R9948000).
    lobby.seat_mut(0).gold = 0;
    let uid = lobby.give(0, "bg-the-coin");
    let cast = BgAction::Play {
        uid,
        lane: None,
        target: None,
    };
    assert_eq!(lobby.refused(0, cast), "Your backrow has no empty slot.");
    while let Some(action) = bg_bot_action(&lobby.state, &lobby.content, 0, 5) {
        lobby.act(0, action);
    }
    assert!(lobby.seat(0).ready && lobby.seat(0).hand.iter().any(|card| card.uid == uid));
}

const GRAPE: &str = "bg-normal-grape";

/// `seat`'s Grapes in hand.
fn grapes(lobby: &Lobby, seat: usize) -> usize {
    let hand = &lobby.seat(seat).hand;
    hand.iter().filter(|card| card.id == GRAPE).count()
}

#[test]
fn r9251005_a_forager_that_died_brings_one_grape() {
    for (radiant, brought) in [(false, 1), (true, 2)] {
        let mut lobby = rich("forager");
        let forager = lobby.field(0, "bg-felinor-forager", 1);
        let own = super::rules::card_mut(lobby.seat_mut(0), forager).expect("fielded");
        own.radiant = radiant;
        // Reborn: it dies twice and brings no more for it.
        own.keywords.push(Keyword::Reborn);
        lobby.next_shop();
        assert_eq!(grapes(&lobby, 0), 0, "nobody killed it");
        lobby.field_strong(1);
        lobby.next_shop();
        assert_eq!(grapes(&lobby, 0), brought);

        let grape = lobby
            .seat(0)
            .hand
            .iter()
            .find(|card| card.id == GRAPE)
            .expect("a Grape")
            .uid;
        let (gold, (attack, health)) = (lobby.seat(0).gold, lobby.stats(0, forager));
        lobby.act(
            0,
            BgAction::Play {
                uid: grape,
                lane: None,
                target: Some(forager),
            },
        );
        assert_eq!(lobby.stats(0, forager), (attack, health + 1));
        assert_eq!(lobby.seat(0).gold, gold);
    }
}

#[test]
fn r9251005_no_shop_sells_a_token_spell() {
    let mut lobby = rich("tokens");
    let tokens: Vec<String> = lobby
        .content
        .spells
        .values()
        .filter(|spell| spell.token)
        .map(|spell| spell.id.clone())
        .collect();
    let potions = ["bg-blastcrystal-potion", "bg-greater-healing-potion"];
    assert_eq!(tokens, [potions[0], potions[1], GRAPE, "bg-volcanic-potion"]);
    let pick = super::BgPick {
        kind: super::BgKind::Spell,
        tiers: super::BgTiers::Tavern,
        filter: Default::default(),
        perfect: false,
    };
    let spells = lobby
        .content
        .spells
        .values()
        .filter(|spell| spell.tier == 1 && !spell.token);
    let sold: std::collections::BTreeSet<String> = spells.map(|spell| spell.id.clone()).collect();
    let mut drawn = std::collections::BTreeSet::new();
    lobby.with(|table| {
        for _ in 0..500 {
            drawn.extend(table.draw(0, &pick, &[]));
        }
    });
    assert_eq!(drawn, sold);
}

#[test]
fn bg_the_accountant_pays_every_ninth_death() {
    for (radiant, pay) in [(false, 2), (true, 4)] {
        let mut lobby = rich("accountant");
        let accountant = lobby.field(0, "bg-nine-lives-accountant", 1);
        super::rules::card_mut(lobby.seat_mut(0), accountant)
            .expect("fielded")
            .radiant = radiant;
        let cat = lobby.field(0, "bg-felinorsvshumans-084", 2);
        let human = lobby.field(0, BODY, 3);
        lobby.field_strong(1);
        let was = [accountant, cat, human].map(|uid| lobby.stats(0, uid));
        let mut deaths = 0;
        // Its count carries over the combats: fewer than nine die in each.
        while deaths < 9 {
            for seat in [0, 1] {
                lobby.seat_mut(seat).health = crate::config::BG_HERO_HEALTH;
            }
            lobby.end();
            let fight = &lobby.state.fights[0];
            let fell = fight.deaths[usize::from(fight.pair.b == 0)];
            assert!((1..9).contains(&fell), "{fell} died");
            let before = deaths;
            deaths += fell;
            lobby.end();
            let paid = if deaths / 9 > before / 9 { pay } else { 0 };
            let gained = [paid, paid, 0];
            for ((uid, (attack, health)), gained) in [accountant, cat, human].into_iter().zip(was).zip(gained)
            {
                assert_eq!(
                    lobby.stats(0, uid),
                    (attack + gained, health + gained),
                    "after {deaths}"
                );
            }
        }
    }
}

const EARS: &str = "bg-sentient-cat-ears";
const KEENUS: &str = "bg-keymaster-keenus";

fn make_radiant(lobby: &mut Lobby, uid: u32) {
    super::rules::card_mut(lobby.seat_mut(0), uid)
        .expect("it is there")
        .radiant = true;
}

/// The Units the view lets a card in hand join.
fn hosts(lobby: &Lobby, uid: u32) -> Option<Vec<u32>> {
    let view = bg_view(&lobby.state, &lobby.content, 0);
    let own = view.own.hand.iter().find(|card| card.uid == uid);
    own.expect("in hand").hosts.clone()
}

#[test]
fn r9252000_equip_joins_a_unit_and_leaves_with_it() {
    let mut lobby = rich("equip");
    let host = lobby.field(0, BODY, 2);
    // A Felinor's standing gain is the host's once it counts as one, and only once.
    lobby.seat_mut(0).standing.push(BgStanding {
        tribe: BgTribe::Felinor,
        also: Vec::new(),
        attack: 5,
        health: 5,
    });
    let ears = lobby.give(0, EARS);
    let spare = lobby.give(0, BODY);
    assert_eq!(hosts(&lobby, ears), Some(vec![host]));
    assert_eq!(hosts(&lobby, spare), None);
    let on_it = |uid| BgAction::Play {
        uid,
        lane: Some(2),
        target: None,
    };
    assert_eq!(lobby.refused(0, on_it(spare)), "That lane is taken.");
    let pool = lobby.state.pool[EARS];
    lobby.act(0, on_it(ears));
    assert_eq!(lobby.stats(0, host), (4 + 4 + 5, 3 + 5 + 5));
    assert!(!has(&lobby, host, KeywordKind::Equip));
    let own = lobby.seat(0);
    let tribes = super::rules::tribes_of(&lobby.content, own, lobby.card(0, host));
    assert_eq!(tribes, [BgTribe::Human, BgTribe::Felinor]);
    assert_eq!((own.counts.played, own.hand.len()), (1, 1));
    assert_eq!(lobby.state.pool[EARS], pool, "the host holds the copy");
    lobby.act(0, BgAction::Sell { uid: host });
    assert_eq!(lobby.state.pool[EARS], pool + 1);
}

#[test]
fn r9252000_an_equip_unit_is_a_body_on_an_empty_lane() {
    let mut lobby = rich("body");
    lobby.field(0, BODY, 1);
    let ears = lobby.give(0, EARS);
    lobby.play(0, ears, 2, None);
    assert_eq!(lobby.stats(0, ears), (4, 5));
    assert!(lobby.card(0, ears).worn.is_empty());
}

#[test]
fn r9252000_no_dormant_unit_is_joined() {
    let mut lobby = rich("asleep");
    let sleeper = lobby.field(0, "bg-plagiarized-patient-machine", 1);
    let paragon = lobby.field(0, "bg-paragon-x", 2);
    let own = lobby.seat_mut(0);
    super::rules::card_mut(own, sleeper).expect("fielded").dormant = 1;
    let ears = lobby.give(0, EARS);
    // Its card prints Immutable, which nothing is here (R9944000).
    assert_eq!(hosts(&lobby, ears), Some(vec![paragon]));
    let play = BgAction::Play {
        uid: ears,
        lane: Some(1),
        target: None,
    };
    assert_eq!(
        lobby.refused(0, play),
        "That Unit is Dormant: equip it once it wakes."
    );
    lobby.play(0, ears, 2, None);
    assert_eq!(lobby.card(0, paragon).worn.len(), 1);
}

/// What `keywords` of a Unit that prints none are, each of the mode's list and none twice.
fn rolled(keywords: &[Keyword]) -> Vec<&'static str> {
    let kinds: Vec<&str> = keywords.iter().map(|keyword| keyword.kind().as_str()).collect();
    assert!(
        kinds.iter().all(|kind| SKIRMISH_KEYWORD_POOL.contains(kind)),
        "{kinds:?}"
    );
    let different: std::collections::BTreeSet<&&str> = kinds.iter().collect();
    assert_eq!(different.len(), kinds.len(), "{kinds:?}");
    kinds
}

#[test]
fn r9944000_r9968000_a_shop_rolls_every_keyword_of_the_list_and_no_other() {
    let mut surgery = std::collections::BTreeSet::new();
    let mut keenus = std::collections::BTreeSet::new();
    for seed in 0..60 {
        let mut lobby = rich(&format!("rolls-{seed}"));
        let unit = lobby.field(0, BODY, 1);
        for _ in 0..3 {
            lobby.cast(0, "bg-plastic-surgery", Some(unit));
        }
        let gained = rolled(&lobby.card(0, unit).keywords);
        assert_eq!(gained.len(), 3);
        surgery.extend(gained);
        // Keenus joins the Unit that has three, and gives it only others.
        let equip = lobby.give(0, KEENUS);
        if seed % 2 == 0 {
            make_radiant(&mut lobby, equip);
        }
        lobby.play(0, equip, 1, None);
        let gained = rolled(&lobby.card(0, unit).keywords);
        assert_eq!(gained.len(), if seed % 2 == 0 { 6 } else { 5 });
        keenus.extend(gained[3..].iter().copied());
        // With all six, one more gives nothing.
        for _ in 0..2 {
            lobby.cast(0, "bg-plastic-surgery", Some(unit));
        }
        assert_eq!(rolled(&lobby.card(0, unit).keywords).len(), 6);
    }
    let every: std::collections::BTreeSet<&str> = SKIRMISH_KEYWORD_POOL.iter().copied().collect();
    assert_eq!(surgery, every);
    assert_eq!(keenus, every);
}

#[test]
fn r9252000_what_a_host_wears_goes_where_it_goes() {
    let mut lobby = rich("fused");
    for lane in [1, 2] {
        lobby.field(0, BODY, lane);
        let ears = lobby.give(0, EARS);
        if lane == 2 {
            lobby.give(0, BODY);
        }
        lobby.play(0, ears, lane, None);
    }
    let fused = lobby.seat(0).hand.last().expect("the fused one").clone();
    assert!(fused.radiant);
    assert_eq!(fused.worn.len(), 2);
    assert_eq!(lobby.stats(0, fused.uid), (8 + 8, 6 + 10));
    lobby.play(0, fused.uid, 1, None);
    let pool = lobby.state.pool[EARS];
    lobby.act(0, BgAction::Sell { uid: fused.uid });
    assert_eq!(lobby.state.pool[EARS], pool + 2);
}

#[test]
fn r9252000_what_an_equip_card_wears_joins_the_host_with_it() {
    let mut lobby = rich("nested");
    let host = lobby.field(0, BODY, 1);
    lobby.field(0, KEENUS, 2);
    for _ in 0..2 {
        lobby.give(0, KEENUS);
    }
    let ears = lobby.give(0, EARS);
    lobby.play(0, ears, 2, None);
    let fused = lobby.seat(0).hand.last().expect("the fused one").clone();
    assert_eq!((fused.id.as_str(), fused.worn.len()), (KEENUS, 1));
    let (body, brought) = (lobby.stats(0, host), lobby.stats(0, fused.uid));
    lobby.play(0, fused.uid, 1, None);
    lobby.whole();
    assert_eq!(lobby.stats(0, host), (body.0 + brought.0, body.1 + brought.1));
    let worn = lobby.card(0, host).worn.iter();
    let worn: Vec<_> = worn.map(|worn| (worn.id.as_str(), worn.copies)).collect();
    assert_eq!(worn, [(KEENUS, 3), (EARS, 1)]);
    let tribes = super::rules::tribes_of(&lobby.content, lobby.seat(0), lobby.card(0, host));
    assert_eq!(tribes, [BgTribe::Human, BgTribe::Felinor]);
    let pool = lobby.state.pool.clone();
    lobby.act(0, BgAction::Sell { uid: host });
    assert_eq!(lobby.state.pool[KEENUS], pool[KEENUS] + 3);
    assert_eq!(lobby.state.pool[EARS], pool[EARS] + 1);
    lobby.whole();
}

#[test]
fn r9252000_a_radiant_one_still_gives_its_find() {
    let mut lobby = rich("found");
    let host = lobby.field(0, BODY, 1);
    let ears = lobby.give(0, EARS);
    make_radiant(&mut lobby, ears);
    super::rules::card_mut(lobby.seat_mut(0), ears)
        .expect("in hand")
        .find_tier = Some(2);
    lobby.play(0, ears, 1, None);
    assert_eq!(lobby.stats(0, host), (4 + 8, 3 + 10));
    assert_eq!(lobby.seat(0).finds.len(), 1);
}

#[test]
fn r9252000_r9968001_keenus_gives_its_keywords_to_what_it_joins() {
    for (radiant, given) in [(false, 2), (true, 3)] {
        for seed in 0..8 {
            let mut lobby = rich(&format!("keenus-{seed}"));
            let host = lobby.field(0, BODY, 1);
            for lane in [1, 2] {
                let keenus = lobby.give(0, KEENUS);
                if radiant {
                    make_radiant(&mut lobby, keenus);
                }
                let on = if lane == 1 { host } else { keenus };
                lobby.play(0, keenus, lane, None);
                let gained = &lobby.card(0, on).keywords;
                assert_eq!(gained.len(), given, "{gained:?}");
                rolled(gained);
            }
        }
    }
}

#[test]
fn r9249005_spark_plug_pays_only_after_a_combat_it_attacked_in() {
    for (radiant, gold) in [(false, 1), (true, 2)] {
        let mut seen = [false; 2];
        for seed in 0..12 {
            let mut lobby = rich(&format!("spark-{seed}"));
            let spark = lobby.field(0, "bg-plagiarized-spark-plug", 1);
            if radiant {
                make_radiant(&mut lobby, spark);
            }
            lobby.field(0, BODY, 2);
            // With no enemy there is no attack.
            if seed % 2 == 0 {
                lobby.field(1, "bg-4-mana-7-7", 1);
            }
            lobby.next_shop();
            let attacked = lobby.card(0, spark).attacked;
            seen[usize::from(attacked)] = true;
            let paid = if attacked { gold } else { 0 };
            assert_eq!(lobby.seat(0).gold, lobby.seat(1).gold + paid);
            assert!(!attacked || seed % 2 == 0);
            assert_eq!(
                lobby.seat(1).board.iter().flatten().any(|card| card.attacked),
                seed % 2 == 0
            );
        }
        assert_eq!(seen, [true; 2]);
    }
}

#[test]
fn group_project_raises_the_others() {
    for (radiant, gain) in [(false, 1), (true, 2)] {
        let mut lobby = rich("group");
        let group = lobby.field(0, "bg-plagiarized-group-project", 1);
        if radiant {
            make_radiant(&mut lobby, group);
        }
        let dummy = lobby.field(0, "bg-plagiarized-crash-test-dummy", 2);
        let human = lobby.field(0, BODY, 3);
        let was = lobby.stats(0, group);
        lobby.end();
        assert_eq!(lobby.stats(0, group), was);
        assert_eq!(lobby.stats(0, dummy), (1 + 2 * gain, 3 + gain));
        assert_eq!(lobby.stats(0, human), (4, 3));
    }
}

#[test]
fn coupon_clipper_grows_with_each_tavern_spell() {
    for (radiant, base) in [(false, (2, 3)), (true, (4, 6))] {
        let mut lobby = rich("coupon");
        let clipper = lobby.field(0, "bg-coupon-clipper", 1);
        if radiant {
            make_radiant(&mut lobby, clipper);
        }
        let by = if radiant { 2 } else { 1 };
        for casts in 1..=2 {
            lobby.cast(0, "bg-the-coin", None);
            assert_eq!(
                lobby.stats(0, clipper),
                (base.0 + by * casts, base.1 + 2 * by * casts)
            );
        }
    }
}

#[test]
fn exchange_student_raises_one_unit_of_each_tribe() {
    for (radiant, gain) in [(false, 2), (true, 4)] {
        let mut lobby = rich("exchange");
        let student = lobby.field(0, "bg-exchange-student", 1);
        if radiant {
            make_radiant(&mut lobby, student);
        }
        let own = lobby.stats(0, student);
        let humans = [lobby.field(0, BODY, 2), lobby.field(0, "bg-ravager", 3)];
        let both = lobby.field(0, "bg-felinor-fiender", 4);
        let dummy = lobby.field(0, "bg-plagiarized-crash-test-dummy", 5);
        let all = [student, humans[0], humans[1], both, dummy];
        let was = all.map(|uid| lobby.stats(0, uid).0);
        lobby.end();
        let gained: Vec<i32> = all
            .iter()
            .zip(was)
            .map(|(uid, was)| lobby.stats(0, *uid).0 - was)
            .collect();
        assert_eq!(lobby.stats(0, student), own, "it is of no tribe");
        // The Felinor is the Fiender, a Human too, so it may take both gains.
        assert_eq!(gained[1] + gained[2] + gained[3], 2 * gain);
        assert!(gained[3] >= gain);
        assert_eq!(gained[4], gain);
    }
}

const CUBE: &str = "bg-carnivorous-cube";
/// 4/2, and its card prints another size.
const WOLF: &str = "bg-direwolf";

#[test]
fn r9253004_the_cube_eats_a_unit_and_its_death_brings_two_back() {
    for (radiant, back) in [(false, 2), (true, BG_LANES)] {
        let mut lobby = rich("cube");
        let wolf = lobby.field(0, WOLF, 1);
        lobby.with(|table| table.change(0, wolf, 5, 5, &[]));
        let left = lobby.state.pool[WOLF];
        let cube = lobby.give(0, CUBE);
        make_radiant(&mut lobby, cube);
        if !radiant {
            super::rules::card_mut(lobby.seat_mut(0), cube)
                .expect("given")
                .radiant = false;
        }
        let play = BgAction::Play {
            uid: cube,
            lane: Some(2),
            target: None,
        };
        assert_eq!(lobby.refused(0, play), "Choose a Unit first.");
        lobby.play(0, cube, 2, Some(wolf));
        assert!(lobby.seat(0).board[0].is_none());
        assert_eq!(lobby.state.pool[WOLF], left + 1, "its copy is the pool's again");
        let shown = bg_view(&lobby.state, &lobby.content, 0).own.board[1].clone();
        let meal = shown.expect("the Cube").eaten.expect("a meal");
        assert_eq!((meal.id.as_str(), meal.radiant), (WOLF, false));

        // It brings them back in each combat, at the entry's stats and without what the eaten one had gained.
        lobby.field_strong(1);
        for _ in 0..2 {
            lobby.end();
            let wolves = |state: &jackioh_engine::state::GameState| {
                jackioh_engine::state::every_instance(state)
                    .filter(|card| card.def_id == "felinorsvshumans-014")
                    .map(|card| {
                        let view = jackioh_engine::layers::unit_view(state, card);
                        assert_eq!(view.attack, 4);
                        card.id.clone()
                    })
                    .collect::<Vec<_>>()
            };
            let mut seen = std::collections::BTreeSet::new();
            let input = lobby.state.fights[0].input.clone();
            super::combat::watch_combat(&input, &mut |state| seen.extend(wolves(state))).expect("a fight");
            assert_eq!(seen.len(), back);
            lobby.end();
            lobby.seat_mut(0).health = crate::config::BG_HERO_HEALTH;
        }
    }
    // With nobody else there it eats nothing.
    let mut lobby = rich("alone");
    let cube = lobby.give(0, CUBE);
    lobby.play(0, cube, 1, None);
    assert_eq!(lobby.card(0, cube).eaten, None);
}

#[test]
fn r9253004_a_fused_cube_keeps_its_meal() {
    let mut lobby = rich("cubes");
    let wolf = lobby.field(0, WOLF, 1);
    make_radiant(&mut lobby, wolf);
    let fed = lobby.give(0, CUBE);
    lobby.play(0, fed, 2, Some(wolf));
    lobby.field(0, CUBE, 3);
    lobby.give(0, CUBE);
    lobby.act(0, BgAction::Freeze { on: true });
    let fused = lobby.seat(0).hand[0].clone();
    assert!(fused.radiant && fused.id == CUBE);
    let meal = fused.eaten.clone().expect("the one meal among them");
    assert_eq!((meal.id.as_str(), meal.radiant), (WOLF, true));
    // Its own Cry's meal takes the place of that one.
    let body = lobby.field(0, BODY, 1);
    lobby.play(0, fused.uid, 2, Some(body));
    let meal = lobby.card(0, fused.uid).eaten.clone().expect("another");
    assert_eq!((meal.id.as_str(), meal.radiant), (BODY, false));
}

#[test]
fn r9253005_mulch_muncher_counts_every_spell_of_the_game() {
    let mut lobby = rich("muncher");
    let body = lobby.field(0, BODY, 1);
    lobby.cast(0, GRAPE, Some(body));
    lobby.cast(0, "bg-the-coin", None);
    // One it was not there for, and the next round's too.
    let plain = lobby.give(0, "bg-mulch-muncher");
    let radiant = lobby.field(0, "bg-mulch-muncher", 2);
    make_radiant(&mut lobby, radiant);
    assert_eq!((lobby.stats(0, plain), lobby.stats(0, radiant)), ((3, 3), (6, 6)));
    lobby.next_shop();
    lobby.cast(0, GRAPE, Some(body));
    assert_eq!((lobby.stats(0, plain), lobby.stats(0, radiant)), ((4, 4), (8, 8)));
    // Neither one refused, one cast at random nor another player's.
    let grape = lobby.give(0, GRAPE);
    lobby.refused(
        0,
        BgAction::Play {
            uid: grape,
            lane: None,
            target: None,
        },
    );
    let coin = lobby.give(1, "bg-the-coin");
    lobby.act(
        1,
        BgAction::Play {
            uid: coin,
            lane: None,
            target: None,
        },
    );
    assert_eq!(lobby.seat(0).spells_cast, 3);
    // The combat has what the shop shows.
    let unit = lobby.with(|table| table.field(0).warband.units[1].clone());
    let buffs = unit.buffs.expect("it gained");
    assert_eq!((buffs.attack, buffs.health), (6, 6));
    // One that casts four others at random is one spell.
    let four = lobby.content.spells.values().find(|spell| {
        let casts = |effect: &super::BgEffect| matches!(effect, super::BgEffect::CastRandom { .. });
        spell.rules.iter().flat_map(|rule| &rule.effects).any(casts)
    });
    let four = four.expect("a spell that casts spells").id.clone();
    lobby.cast(0, &four, None);
    assert_eq!(lobby.seat(0).spells_cast, 4);
}

#[test]
fn alphas_understudy_grows_only_with_a_beast() {
    for (radiant, gain) in [(false, 1), (true, 2)] {
        let mut lobby = rich("understudy");
        let understudy = lobby.field(0, "bg-alphas-understudy", 1);
        if radiant {
            make_radiant(&mut lobby, understudy);
        }
        let own = lobby.stats(0, understudy);
        let human = lobby.give(0, BODY);
        lobby.play(0, human, 2, None);
        assert_eq!((lobby.stats(0, understudy), lobby.stats(0, human)), (own, (4, 3)));
        let ogre = lobby.give(0, "bg-boulder-fist-ogre");
        lobby.play(0, ogre, 3, None);
        assert_eq!(lobby.stats(0, understudy), (own.0 + 2 * gain, own.1 + 2 * gain));
        assert_eq!(lobby.stats(0, ogre), (4 + 2 * gain, 6 + 2 * gain));
    }
}

#[test]
fn starport_and_salvage_tug_give_only_pieces() {
    let piece = |lobby: &Lobby, id: &str| {
        let unit = &lobby.content.units[id];
        jackioh_engine::wire::has_keyword(&unit.keywords, KeywordKind::StarshipPiece) && unit.tier <= 3
    };
    for (radiant, given) in [(false, 1), (true, 2)] {
        for round in 0..8 {
            let mut lobby = rich(&format!("pieces-{round}"));
            lobby.seat_mut(0).tier = 3;
            let port = lobby.field(0, "bg-starport", 1);
            if radiant {
                make_radiant(&mut lobby, port);
            }
            lobby.end();
            let hand = &lobby.seat(0).hand;
            assert_eq!(hand.len(), given);
            assert!(hand.iter().all(|card| piece(&lobby, &card.id) && !card.radiant));
            lobby.end();

            lobby.seat_mut(0).hand.clear();
            let mut lobby = rich(&format!("tug-{round}"));
            lobby.seat_mut(0).tier = 3;
            let tug = lobby.give(0, "bg-salvage-tug");
            if radiant {
                make_radiant(&mut lobby, tug);
            }
            lobby.play(0, tug, 1, None);
            let finds = &lobby.seat(0).finds;
            assert_eq!(finds.len(), given);
            for find in finds {
                assert!(find.options.iter().all(|card| piece(&lobby, &card.id)));
            }
        }
    }
}

#[test]
fn rr_5000_gains_its_attack_as_the_shop_closes() {
    for (radiant, gain) in [(false, 2), (true, 4)] {
        let mut lobby = rich("rr");
        let gun = lobby.field(0, "bg-rr-5000", 1);
        if radiant {
            make_radiant(&mut lobby, gun);
        }
        let own = lobby.stats(0, gun);
        lobby.next_shop();
        lobby.next_shop();
        assert_eq!(
            lobby.stats(0, gun),
            (own.0 + 2 * gain, own.1),
            "for good, each round"
        );
    }
}

fn vanilla(lobby: &mut Lobby, lane: usize) {
    lobby.state.seats[0].board[lane - 1]
        .as_mut()
        .expect("a Unit")
        .vanilla = true;
}

#[test]
fn r9255002_a_vanilla_unit_keeps_its_gains_and_loses_its_text() {
    let mut lobby = rich("vanilla");
    let loop_ = lobby.field(0, "bg-plagiarized-seedling-mind", 1);
    let gifted = lobby.field(0, "bg-ravager", 2);
    lobby.cast(0, "bg-new-wraps", Some(gifted));
    lobby.cast(0, "bg-book-of-stats", Some(gifted));
    vanilla(&mut lobby, 1);
    vanilla(&mut lobby, 2);
    assert_eq!(lobby.stats(0, gifted), (4 + 4, 6 + 4));
    assert!(has(&lobby, gifted, KeywordKind::Reborn), "given, not printed");
    assert!(!has(&lobby, gifted, KeywordKind::Charge));
    lobby.cast(0, "bg-book-of-stats", Some(gifted));
    assert_eq!(lobby.stats(0, gifted), (4 + 8, 6 + 8), "it still gains");
    let before = lobby.stats(0, loop_);
    lobby.next_shop();
    assert_eq!(lobby.stats(0, loop_), before, "its end of turn is gone");
    lobby.seat_mut(0).gold = RICH;

    // No Cry when it is played, and none to trigger again.
    lobby.state.seats[0].board[2] = None;
    let trainer = lobby.give(0, "bg-personal-trainer");
    lobby.state.seats[0].hand.last_mut().expect("it").vanilla = true;
    lobby.play(0, trainer, 3, None);
    assert_eq!(lobby.stats(0, gifted), (12, 14));
    lobby.with(|table| {
        for lane in [0, 1] {
            let gone = table.seat_mut(0).board[lane].take().expect("a Unit");
            table.give_back(&gone);
        }
    });
    let rewind = lobby.give(0, "bg-rewind");
    let play = |target| BgAction::Play {
        uid: rewind,
        lane: None,
        target,
    };
    assert!(!lobby.refused(0, play(Some(trainer))).is_empty());

    // Transformed, it is the new Unit, text and all.
    lobby.cast(0, "bg-tireless-cultivation", Some(trainer));
    assert!(!lobby.seat(0).board[2].as_ref().expect("a Unit").vanilla);
}

#[test]
fn r9255002_copies_of_a_vanilla_unit_fuse_into_one_with_its_text() {
    let mut lobby = rich("vanilla-fuse");
    lobby.field(0, "bg-ravager", 1);
    lobby.field(0, "bg-ravager", 2);
    vanilla(&mut lobby, 1);
    vanilla(&mut lobby, 2);
    lobby.give(0, "bg-ravager");
    lobby.with(|table| table.fuse_sets(0));
    let fused = &lobby.seat(0).hand[0];
    assert!(fused.radiant && !fused.vanilla);
    let fused = fused.uid;
    assert!(has(&lobby, fused, KeywordKind::Charge));
}

#[test]
fn r9255003_given_tribes_count_everywhere_but_in_a_shop() {
    let mut lobby = rich("tribes");
    let runt = lobby.field(0, "bg-runt", 1);
    let shown = lobby.show(0, "bg-runt");
    let beasts = |lobby: &Lobby| super::rules::fielded_of(&lobby.content, lobby.seat(0), BgTribe::Beast);
    let human = |lobby: &Lobby| super::rules::fielded_of(&lobby.content, lobby.seat(0), BgTribe::Human);
    assert_eq!((beasts(&lobby), human(&lobby)), (1, 0));
    hold(&mut lobby, "bg-aug-unification-mandate");
    assert_eq!((beasts(&lobby), human(&lobby)), (1, 1));
    let view = bg_view(&lobby.state, &lobby.content, 0);
    let on_board = view.own.board[0].as_ref().expect("the runt");
    let in_shop = view
        .own
        .shop
        .units
        .iter()
        .find(|card| card.uid == shown)
        .expect("shown");
    assert_eq!((on_board.uid, on_board.tribes.len()), (runt, 5));
    assert_eq!(in_shop.tribes, [BgTribe::Beast]);
    lobby.act(0, BgAction::Buy { uid: shown });
    let bought = lobby.card(0, shown);
    assert_eq!(
        super::rules::tribes_of(&lobby.content, lobby.seat(0), bought).len(),
        5
    );
    lobby.next_shop();
    // R9946000: the lone runt's Mandate tribes make it All, so the others see All.
    assert_eq!(
        lobby.seat(0).tribe,
        Some(BgTribe::All),
        "the others see what it is"
    );
}

fn power_of(hero: &str, seed: &str) -> Lobby {
    let mut lobby = rich(seed);
    lobby.seat_mut(0).hero = Some(hero.into());
    lobby
}

#[test]
fn r9255004_a_potion_is_cast_as_it_is_picked() {
    let mut lobby = power_of("bg-hero-jazakus", "potion");
    while lobby.seat(0).hand.len() < BG_HAND_MAX {
        lobby.give(0, "bg-the-coin");
    }
    let cast = lobby.seat(0).spells_cast;
    lobby.act(0, lobby.power(None));
    let uid = lobby.seat(0).finds[0].options[0].uid;
    lobby.act(0, BgAction::PickFind { uid });
    assert_eq!(
        (lobby.seat(0).hand.len(), lobby.seat(0).next_combat.len()),
        (BG_HAND_MAX, 1)
    );
    assert_eq!(lobby.seat(0).spells_cast, cast, "it is no spell from the hand");

    // Left open, its first is drunk as the shop closes, a full hand or not.
    lobby.next_shop();
    lobby.field(0, BODY, 1);
    lobby.act(0, lobby.power(None));
    lobby.end();
    let units = &lobby.seat(0).fielded.as_ref().expect("a warband").warband.units;
    assert_eq!(units[0].buffs.map(|buffs| buffs.attack), Some(2));
}

#[test]
fn r9255004_what_silas_passes_over_returns_to_the_shop() {
    let mut lobby = power_of("bg-hero-silly-silas", "silas");
    let units = |lobby: &Lobby| -> Vec<u32> {
        let mut uids: Vec<u32> = lobby.seat(0).shop.units.iter().map(|card| card.uid).collect();
        uids.sort_unstable();
        uids
    };
    let unit = lobby.field(0, "bg-ravager", 1);
    let shown = units(&lobby);
    lobby.act(0, lobby.power(Some(unit)));
    assert_eq!(units(&lobby), [unit], "the shop's three are the options");
    lobby.act(0, BgAction::PickFind { uid: shown[1] });
    assert_eq!(units(&lobby), {
        let mut left = vec![shown[0], shown[2], unit];
        left.sort_unstable();
        left
    });

    // The shop dealt anew, nothing goes back into it; `whole` holds the pool to it.
    lobby.next_shop();
    lobby.seat_mut(0).gold = RICH;
    let other = lobby.field(0, "bg-azoth", 2);
    lobby.act(0, lobby.power(Some(other)));
    let options = lobby.seat(0).finds[0].options.clone();
    lobby.act(0, lobby.refresh());
    let dealt = units(&lobby);
    lobby.act(0, BgAction::PickFind { uid: options[0].uid });
    assert_eq!(units(&lobby), dealt);

    // Left open, the first is taken and the rest wait in a frozen shop.
    lobby.next_shop();
    lobby.seat_mut(0).gold = RICH;
    let last = lobby.field(0, "bg-high-evolutionary", 3);
    lobby.act(0, lobby.power(Some(last)));
    lobby.act(0, BgAction::Freeze { on: true });
    let options = lobby.seat(0).finds[0].options.clone();
    lobby.next_shop();
    let hand: Vec<u32> = lobby.seat(0).hand.iter().map(|card| card.uid).collect();
    assert!(hand.contains(&options[0].uid));
    assert!(options[1..].iter().all(|card| units(&lobby).contains(&card.uid)));
}

#[test]
fn r9941000_created_tokens_and_field_spells_sell_for_1() {
    let mut lobby = rich("r9941000 prices");
    let mut gold = RICH;
    // A bought Unit sells for 1, its copy back in the pool (the shop held it already).
    let unit = lobby.seat(0).shop.units[0].clone();
    let left = lobby.state.pool[&unit.id];
    lobby.act(0, BgAction::Buy { uid: unit.uid });
    lobby.act(0, BgAction::Sell { uid: unit.uid });
    gold += 1 - BG_UNIT_PRICE;
    assert_eq!(lobby.seat(0).gold, gold);
    assert_eq!(lobby.state.pool[&unit.id], left + 1);
    // A token sells for 1; tokens are no part of the pool.
    assert!(!lobby.state.pool.contains_key("bg-sheep-token"));
    let token = lobby.give(0, "bg-sheep-token");
    lobby.act(0, BgAction::Sell { uid: token });
    gold += 1;
    assert_eq!(lobby.seat(0).gold, gold);
    assert!(!lobby.state.pool.contains_key("bg-sheep-token"));
    // A Cry-summoned Created copy sells for 1, taking nothing from the pool.
    let cat = lobby.give(0, "bg-duplicating-felinors");
    let left = lobby.state.pool["bg-duplicating-felinors"];
    lobby.play(0, cat, 1, None);
    let copy = lobby
        .seat(0)
        .board
        .iter()
        .flatten()
        .find(|card| card.created)
        .expect("a Created copy")
        .uid;
    assert_eq!(lobby.state.pool["bg-duplicating-felinors"], left);
    lobby.act(0, BgAction::Sell { uid: copy });
    gold += 1;
    assert_eq!(lobby.seat(0).gold, gold);
    assert_eq!(lobby.state.pool["bg-duplicating-felinors"], left);
    // A Radiant copy sells for 1.
    let radiant = lobby.field(0, BODY, 5);
    lobby.with(|table| {
        super::rules::card_mut(table.seat_mut(0), radiant)
            .expect("fielded")
            .radiant = true;
    });
    let left = lobby.state.pool[BODY];
    lobby.act(0, BgAction::Sell { uid: radiant });
    gold += 1;
    assert_eq!(lobby.seat(0).gold, gold);
    assert_eq!(lobby.state.pool[BODY], left + 1);
    // A Field Spell sells for 1, from the backrow and from the hand; backrow cards hold no pool copies.
    assert!(!lobby.state.pool.contains_key("bg-mana-well"));
    let well = lobby.give(0, "bg-mana-well");
    lobby.play(0, well, 1, None);
    lobby.act(0, BgAction::Sell { uid: well });
    gold += 1;
    assert_eq!(lobby.seat(0).gold, gold);
    assert!(lobby.seat(0).backrow[0].is_none());
    let held = lobby.give(0, "bg-mana-well");
    lobby.act(0, BgAction::Sell { uid: held });
    gold += 1;
    assert_eq!(lobby.seat(0).gold, gold);
    // A Trap and a Field Trap still cannot be sold.
    for id in ["bg-plagiarized-false-positive", "bg-motion-sensor"] {
        let uid = lobby.give(0, id);
        assert_eq!(
            lobby.refused(0, BgAction::Sell { uid }),
            "Only Units and Field Spells can be sold.",
            "{id}"
        );
    }
    // Severance Package still pays the first Unit sale by its tier, and a Field-Spell sale neither takes nor
    // consumes it.
    let mut lobby = rich("r9941000 severance");
    let mut gold = RICH;
    hold(&mut lobby, "bg-aug-severance-package");
    let free = lobby.give(0, "bg-mana-well");
    lobby.act(0, BgAction::Sell { uid: free });
    gold += 1;
    assert_eq!((lobby.seat(0).gold, lobby.seat(0).counts.units_sold), (gold, 0));
    let (one, two) = (
        lobby.field(0, "bg-joon-juicer", 2),
        lobby.field(0, "bg-joon-juicer", 3),
    );
    lobby.act(0, BgAction::Sell { uid: one });
    gold += 5;
    assert_eq!(lobby.seat(0).gold, gold, "tier 4 + 1");
    lobby.act(0, BgAction::Sell { uid: two });
    gold += 1;
    assert_eq!(lobby.seat(0).gold, gold);
}

#[test]
fn r9941000_no_sale_loop_prints_gold() {
    let mut lobby = rich("r9941000 loops");
    let body = lobby.field(0, BODY, 1);
    let start = 30;
    lobby.seat_mut(0).gold = start;
    let spell = |lobby: &mut Lobby, id: &str| {
        lobby.with(|table| {
            let card = table.take(0, id);
            table.seat_mut(0).shop.spell = Some(card);
        });
        lobby.seat(0).shop.spell.as_ref().expect("the spell").uid
    };
    let sell = |lobby: &mut Lobby, uid: u32| {
        let gold = lobby.seat(0).gold;
        lobby.act(0, BgAction::Sell { uid });
        assert_eq!(lobby.seat(0).gold, gold + 1, "one sale pays 1");
    };
    // Adorable Infestation: 1 gold buys it, its Felinor Token sells for 1.
    for _ in 0..3 {
        let offered = spell(&mut lobby, "bg-adorable-infestation");
        lobby.act(0, BgAction::Buy { uid: offered });
        let bought = lobby
            .seat(0)
            .hand
            .iter()
            .find(|card| card.id == "bg-adorable-infestation")
            .expect("bought")
            .uid;
        lobby.act(
            0,
            BgAction::Play {
                uid: bought,
                lane: None,
                target: Some(body),
            },
        );
        let token = lobby
            .seat(0)
            .hand
            .iter()
            .find(|card| card.id == "bg-felinor-token")
            .expect("a token")
            .uid;
        sell(&mut lobby, token);
    }
    // Duplicating Felinors: its Cry-summoned copy sells for 1. Each played
    // cat is sold with its copy: three copies would fuse instead (R9249002).
    for lane in [2, 4] {
        let shown = lobby.show(0, "bg-duplicating-felinors");
        lobby.act(0, BgAction::Buy { uid: shown });
        let bought = lobby
            .seat(0)
            .hand
            .iter()
            .find(|card| card.id == "bg-duplicating-felinors")
            .expect("bought")
            .uid;
        lobby.play(0, bought, lane, None);
        let copy = lobby
            .seat(0)
            .board
            .iter()
            .flatten()
            .find(|card| card.created)
            .expect("a Created copy")
            .uid;
        sell(&mut lobby, copy);
        sell(&mut lobby, bought);
    }
    // Rewind needs a Cry standing: play one cat and keep it.
    let shown = lobby.show(0, "bg-duplicating-felinors");
    lobby.act(0, BgAction::Buy { uid: shown });
    let cried = lobby
        .seat(0)
        .hand
        .iter()
        .find(|card| card.id == "bg-duplicating-felinors")
        .expect("bought")
        .uid;
    lobby.play(0, cried, 2, None);
    let copy = lobby
        .seat(0)
        .board
        .iter()
        .flatten()
        .find(|card| card.created)
        .expect("a Created copy")
        .uid;
    sell(&mut lobby, copy);
    // Rewind re-triggers the Cry, and that copy sells for 1 too.
    for _ in 0..2 {
        let offered = spell(&mut lobby, "bg-rewind");
        lobby.act(0, BgAction::Buy { uid: offered });
        let bought = lobby
            .seat(0)
            .hand
            .iter()
            .find(|card| card.id == "bg-rewind")
            .expect("bought")
            .uid;
        let cried = lobby
            .seat(0)
            .board
            .iter()
            .flatten()
            .find(|card| card.id == "bg-duplicating-felinors")
            .expect("a Cry")
            .uid;
        lobby.act(
            0,
            BgAction::Play {
                uid: bought,
                lane: None,
                target: Some(cried),
            },
        );
        let copy = lobby
            .seat(0)
            .board
            .iter()
            .flatten()
            .find(|card| card.created)
            .expect("a Created copy")
            .uid;
        sell(&mut lobby, copy);
    }
    assert!(
        lobby.seat(0).gold <= start,
        "no card or pair of cards makes gold without end in one shop"
    );
}
