//! BG11's bots: what they read, and the choices a person would call sensible.

use jackioh_engine::effects::buff::skirmish_pool_keywords;
use jackioh_engine::wire::Keyword;

use super::bot::chosen;
use super::content::{BgEffect, BgTrigger};
use super::testing::{Lobby, QUIET_HERO, STRONG, botted};
use super::{
    BgAction, BgAugmentTier, BgCard, BgPhase, BgState, bg_bot_action, bg_bot_lean, bg_bot_step, bg_view,
};
use crate::config::{
    BG_BOT_GIANT, BG_BOT_GOLD, BG_BOT_NOISE, BG_BOT_SHOP_BUDGET, BG_BOT_STAT, BG_BOT_TASTE_TRIBE,
    BG_BOT_TIER_ROUNDS, BG_HAND_MAX, BG_LANES, BG_ROUNDS_MAX, BG_TIER_MAX,
};

const BEST: usize = BG_BOT_NOISE.len();

/// The bot plays seat 0's phase out, and what it did.
fn plays(lobby: &mut Lobby, strength: usize) -> Vec<BgAction> {
    let mut done = Vec::new();
    while let Some(action) = bg_bot_action(&lobby.state, &lobby.content, 0, strength) {
        lobby.act(0, action.clone());
        done.push(action);
        assert!(done.len() as i32 <= BG_BOT_SHOP_BUDGET + 1);
    }
    assert!(matches!(done.last(), Some(BgAction::Ready { .. })), "{done:?}");
    done
}

/// Seat 0 at `tier` with `gold` and an empty shop.
fn bare(seed: &str, tier: i32, gold: i32) -> Lobby {
    let mut lobby = Lobby::new(seed, 2);
    lobby.with(|table| {
        let shop = std::mem::take(&mut table.seat_mut(0).shop);
        for card in &shop.units {
            table.give_back(card);
        }
        let own = table.seat_mut(0);
        (own.tier, own.gold) = (tier, gold);
    });
    lobby
}

fn lane(lobby: &Lobby, uid: u32) -> usize {
    super::rules::lane_of(&lobby.seat(0).board, uid).expect("on the board")
}

/// Everything `seat` cannot see, changed.
fn behind_its_back(state: &BgState, seat: usize) -> BgState {
    let mut other = state.clone();
    other.seed = "another".into();
    other.steps += 7;
    other.pool.values_mut().for_each(|left| *left = 1);
    if other.seats[seat].offer.is_none() {
        other.augment_tiers = [BgAugmentTier::Prismatic; 3];
    }
    for (index, own) in other.seats.iter_mut().enumerate() {
        if index == seat {
            own.foe_units = vec![STRONG[0].into()];
            own.later.clear();
            own.next_gold += 3;
            own.next_uid += 9;
            for held in own.backrow.iter_mut().flatten().filter(|held| held.hidden) {
                held.id = "bg-pocket-peptides".into();
            }
        } else {
            own.gold += 5;
            own.hand = vec![BgCard {
                uid: 900,
                id: STRONG[1].into(),
                ..BgCard::default()
            }];
            own.board.rotate_left(1);
            own.backrow.fill(None);
            own.shop.units.clear();
            own.finds.clear();
            own.offer = None;
            own.augments.clear();
            own.fielded = None;
        }
    }
    other
}

#[test]
fn r9250000_the_same_view_gives_the_same_action_whatever_is_hidden() {
    for game in 0..3 {
        let mut lobby = botted(&format!("hidden-{game}"), 5);
        loop {
            for seat in 0..lobby.state.seats.len() {
                let own = lobby.seat(seat);
                if !own.alive() || own.ready || lobby.state.phase != BgPhase::Shop {
                    continue;
                }
                let other = behind_its_back(&lobby.state, seat);
                let view = bg_view(&lobby.state, &lobby.content, seat);
                assert_eq!(bg_view(&other, &lobby.content, seat), view);
                for strength in 1..=BEST {
                    let action = bg_bot_action(&other, &lobby.content, seat, strength);
                    assert_eq!(
                        action,
                        chosen(&view, &lobby.content, strength, BG_BOT_TASTE_TRIBE)
                    );
                    assert_eq!(
                        action,
                        bg_bot_action(&lobby.state, &lobby.content, seat, strength)
                    );
                }
            }
            if !lobby.bot_step() {
                break;
            }
        }
    }
}

#[test]
fn a_bot_swaps_only_what_can_be_swapped() {
    let mut lobby = Lobby::new("swaps", 2);
    lobby.reach(3);
    let swaps = |lobby: &Lobby| {
        let mut lobby = Lobby {
            state: lobby.state.clone(),
            content: lobby.content.clone(),
        };
        let done = plays(&mut lobby, BEST);
        assert_eq!(lobby.seat(0).augments.len(), 1);
        done.iter()
            .filter(|action| matches!(action, BgAction::SwapAugment { .. }))
            .count()
    };
    assert!(swaps(&lobby) >= 2, "all but the one it likes");
    let shown = lobby.seat(0).offer.clone().expect("an offer").options;
    lobby.content.augments.retain(|id, _| shown.contains(id));
    let offer = bg_view(&lobby.state, &lobby.content, 0)
        .own
        .offer
        .expect("an offer");
    assert_eq!(offer.swappable, vec![false; offer.options.len()]);
    let id = offer.options[0].clone();
    assert_eq!(
        lobby.refused(0, BgAction::SwapAugment { id }),
        "There is no other augment left to swap to."
    );
    assert_eq!(swaps(&lobby), 0);
}

#[test]
fn a_bot_arms_no_trap_without_a_slot() {
    let arms = |action: &BgAction| matches!(action, BgAction::HeroPower { .. });
    let armed = |change: &dyn Fn(&mut Lobby)| {
        let mut lobby = bare("arms", 2, 2);
        lobby.seat_mut(0).hero = Some("bg-hero-zoomerbin".into());
        lobby
            .content
            .spells
            .get_mut("bg-the-coin")
            .expect("a spell")
            .rules = vec![
            serde_json::from_value(serde_json::json!({
                "on": "cast", "effects": [{"type": "armTrap"}]
            }))
            .expect("a rule"),
        ];
        change(&mut lobby);
        let coin = lobby.give(0, "bg-the-coin");
        let done = plays(&mut lobby, BEST);
        let cast = done
            .iter()
            .any(|action| matches!(action, BgAction::Play { uid, .. } if *uid == coin));
        (cast, done.iter().any(arms))
    };
    assert_eq!(armed(&|_| {}), (true, true));
    let full = |lobby: &mut Lobby| {
        lobby.with(|table| {
            for at in 0..2 {
                let card = table.take(0, "bg-mana-well");
                table.seat_mut(0).backrow[at] = Some(card);
            }
        });
    };
    assert_eq!(armed(&full), (false, false));
    // The one Trap there is may be the one it cannot see.
    let one = |lobby: &mut Lobby| {
        let only = "bg-plagiarized-false-positive";
        lobby.content.backrow.retain(|id, _| id == only);
        lobby.with(|table| {
            let mut trap = table.take(0, only);
            trap.hidden = true;
            table.seat_mut(0).backrow[0] = Some(trap);
        });
    };
    assert_eq!(armed(&one), (false, false));
}

#[test]
fn a_bot_aims_and_lines_up() {
    let mut lobby = bare("lines", 4, 0);
    // Level with it, so it sends no small one ahead (R9966001).
    lobby.seat_mut(1).tier = 4;
    let token = lobby.field(0, "bg-sheep-token", 1);
    let taunt = lobby.field(0, "bg-plagiarized-mirror-firewall", 2);
    let ogre = lobby.field(0, "bg-gargantuar", 3);
    let juicer = lobby.field(0, "bg-joon-juicer", 4);
    let cleaver = lobby.field(0, "bg-nurse-cleaver", 5);
    let spell = lobby.give(0, "bg-book-of-stats");
    let done = plays(&mut lobby, BEST);
    let aimed = done.iter().find_map(|action| match action {
        BgAction::Play { uid, target, .. } if *uid == spell => *target,
        _ => None,
    });
    assert_eq!(aimed, Some(cleaver), "each point of Attack counts twice there");
    assert_eq!(lane(&lobby, cleaver), 0);
    assert_eq!(lane(&lobby, taunt), lane(&lobby, juicer) + 1);
    assert!(lane(&lobby, ogre) < lane(&lobby, token));
    let moves = done
        .iter()
        .filter(|action| matches!(action, BgAction::Move { .. }))
        .count();
    assert!((1..5).contains(&moves), "{done:?}");
    // Woken again it has nothing left to move.
    lobby.seat_mut(0).ready = false;
    assert_eq!(plays(&mut lobby, BEST).len(), 1);
}

#[test]
fn r9968000_a_bot_gives_no_random_keyword_to_a_unit_with_all_of_them() {
    for with_plain in [true, false] {
        let mut lobby = bare("random", 4, 0);
        let surgery = lobby.content.spells.get_mut("bg-plastic-surgery");
        let effects = &mut surgery.expect("a spell").rules[0].effects;
        effects.retain(|effect| matches!(effect, BgEffect::RandomKeyword { .. }));
        assert_eq!(effects.len(), 1);
        let full = lobby.field(0, "bg-gargantuar", 1);
        lobby.with(|table| table.change(0, full, 0, 0, &skirmish_pool_keywords()));
        let plain = with_plain.then(|| lobby.field(0, "bg-gargantuar", 2));
        let spell = lobby.give(0, "bg-plastic-surgery");
        let aimed = plays(&mut lobby, BEST)
            .into_iter()
            .find_map(|action| match action {
                BgAction::Play { uid, target, .. } if uid == spell => target,
                _ => None,
            });
        assert_eq!(aimed, plain);
    }
}

#[test]
fn a_bot_sells_its_weakest_for_a_better_unit() {
    let mut lobby = bare("sells", 6, 0);
    for (id, lane) in STRONG.into_iter().take(4).zip(1..) {
        lobby.field(0, id, lane);
    }
    let token = lobby.field(0, "bg-sheep-token", 5);
    fill_backrow(&mut lobby);
    let better = lobby.give(0, "bg-gargantuar");
    let done = plays(&mut lobby, BEST);
    assert_eq!(done[0], BgAction::Sell { uid: token });
    assert!(
        lobby
            .seat(0)
            .board
            .iter()
            .flatten()
            .any(|card| card.uid == better)
    );
}

/// Seat 0 with four of `STRONG` and a token, a gold short of a hero power of `price` with that rule: the lobby and the
/// token.
fn short_of_a_power(seed: &str, tier: i32, price: i32, rule: serde_json::Value) -> (Lobby, u32) {
    let (mut lobby, token) = four_and_a_token(seed, tier, price - 1);
    let hero = lobby.content.heroes.get_mut(QUIET_HERO).expect("a hero");
    hero.power.price = Some(price);
    hero.power.rules = vec![serde_json::from_value(rule).expect("a rule")];
    (lobby, token)
}

fn four_and_a_token(seed: &str, tier: i32, gold: i32) -> (Lobby, u32) {
    let mut lobby = bare(seed, tier, gold);
    for (id, lane) in STRONG.into_iter().take(BG_LANES - 1).zip(1..) {
        lobby.field(0, id, lane);
    }
    let token = lobby.field(0, "bg-sheep-token", BG_LANES as i32);
    (lobby, token)
}

/// +5/+5 for the whole board, `on` a use.
fn feast(on: &str) -> serde_json::Value {
    serde_json::json!({
        "on": on, "effects": [{"type": "buff", "to": {"who": "board"}, "attack": 5, "health": 5}]
    })
}

#[test]
fn a_bot_sells_its_weakest_for_a_hero_power() {
    let (mut lobby, token) = short_of_a_power("sells-power", 6, 3, feast("power"));
    let power = lobby.power(None);
    let done = plays(&mut lobby, BEST);
    assert_eq!(done[..2], [BgAction::Sell { uid: token }, power], "{done:?}");
}

/// A dead aimed shop spell: +4/+4 for an unfielded tribe.
fn dead_aimed_buff(lobby: &mut Lobby, price: i32) -> u32 {
    let id = "bg-book-of-stats";
    let entry = lobby.content.spells.get_mut(id).expect("a spell");
    entry.price = price;
    entry.rules = vec![
        serde_json::from_value(serde_json::json!({
            "on": "cast", "target": {"tribe": "Beast"},
            "effects": [{"type": "buff", "to": {"who": "target"}, "attack": 4, "health": 4}]
        }))
        .expect("a rule"),
    ];
    lobby.with(|table| {
        let card = table.take(0, id);
        let uid = card.uid;
        table.seat_mut(0).shop.spell = Some(card);
        uid
    })
}

/// A bot holds a dead aimed shop spell with spare gold and room, not over a better Unit.
#[test]
fn a_bot_buys_a_tavern_spell_it_cannot_cast_yet() {
    let mut lobby = bare("holds-spell", 1, 3);
    let spell = dead_aimed_buff(&mut lobby, 3);
    let done = plays(&mut lobby, BEST);
    assert_eq!(done[0], BgAction::Buy { uid: spell }, "{done:?}");
    assert!(
        !done
            .iter()
            .any(|action| matches!(action, BgAction::Play { uid, .. } if *uid == spell)),
        "{done:?}"
    );

    let mut lobby = bare("holds-spell-open", 1, 3);
    let spell = dead_aimed_buff(&mut lobby, 3);
    lobby.content.units.get_mut(STRONG[0]).expect("a Unit").price = Some(3);
    let unit = lobby.show(0, STRONG[0]);
    let done = plays(&mut lobby, BEST);
    assert_eq!(done[0], BgAction::Buy { uid: unit }, "{done:?}");
    assert!(!done.contains(&BgAction::Buy { uid: spell }), "{done:?}");
}

/// With a full hand the same dead spell is left alone.
#[test]
fn a_bot_leaves_a_dead_spell_with_a_full_hand() {
    let mut lobby = bare("holds-spell-full", 1, 3);
    let spell = dead_aimed_buff(&mut lobby, 3);
    for _ in 0..BG_HAND_MAX {
        lobby.give(0, "bg-rewind");
    }
    let done = plays(&mut lobby, BEST);
    assert!(!done.contains(&BgAction::Buy { uid: spell }), "{done:?}");
}

fn dead_trap_setter(lobby: &mut Lobby, price: i32, buff: bool) -> u32 {
    let id = "bg-the-coin";
    let entry = lobby.content.spells.get_mut(id).expect("a spell");
    entry.price = price;
    let arm = serde_json::from_value(serde_json::json!({
        "on": "cast", "effects": [{"type": "armTrap"}]
    }))
    .expect("a rule");
    entry.rules = vec![arm];
    if buff {
        entry
            .rules
            .push(serde_json::from_value(feast("cast")).expect("a rule"));
    }
    lobby.with(|table| {
        let card = table.take(0, id);
        let uid = card.uid;
        table.seat_mut(0).shop.spell = Some(card);
        uid
    })
}

/// A bot holds a trap setter with no open slot, selling its token when a gold short.
#[test]
fn a_bot_holds_a_trap_setter_with_no_open_slot() {
    let mut lobby = bare("holds-trap", 1, 1);
    fill_backrow(&mut lobby);
    let spell = dead_trap_setter(&mut lobby, 1, false);
    let done = plays(&mut lobby, BEST);
    assert_eq!(done[0], BgAction::Buy { uid: spell }, "{done:?}");
    assert!(
        !done
            .iter()
            .any(|action| matches!(action, BgAction::Play { uid, .. } if *uid == spell)),
        "{done:?}"
    );

    let (mut lobby, token) = three_and_a_token("holds-trap-short", 6, 2);
    fill_backrow(&mut lobby);
    let spell = dead_trap_setter(&mut lobby, 3, true);
    let done = plays(&mut lobby, BEST);
    assert_eq!(
        done[..2],
        [BgAction::Sell { uid: token }, BgAction::Buy { uid: spell }],
        "{done:?}"
    );
    assert!(
        !done
            .iter()
            .any(|action| matches!(action, BgAction::Play { uid, .. } if *uid == spell)),
        "{done:?}"
    );
}

/// Sells `token`, then buys the card and plays it.
fn sells_then_plays(done: &[BgAction], token: u32, card: u32) {
    assert_eq!(
        done[..2],
        [BgAction::Sell { uid: token }, BgAction::Buy { uid: card }],
        "{done:?}"
    );
    assert!(
        matches!(done[2], BgAction::Play { uid, .. } if uid == card),
        "{done:?}"
    );
}

#[test]
fn a_bot_sells_its_weakest_for_a_tavern_spell() {
    let id = "bg-book-of-stats";
    let (mut lobby, token) = four_and_a_token("sells-spell", 6, 2);
    let entry = lobby.content.spells.get_mut(id).expect("a spell");
    entry.price = 3;
    entry.rules = vec![serde_json::from_value(feast("cast")).expect("a rule")];
    let spell = lobby.with(|table| {
        let card = table.take(0, id);
        let uid = card.uid;
        table.seat_mut(0).shop.spell = Some(card);
        uid
    });
    sells_then_plays(&plays(&mut lobby, BEST), token, spell);
}

#[test]
fn a_bot_sells_its_weakest_for_a_backrow_card() {
    let id = "bg-double-counting";
    let (mut lobby, token) = four_and_a_token("sells-backrow", 6, 0);
    lobby.seat_mut(0).gold = lobby.content.backrow[id].price - 1;
    let field = lobby.with(|table| {
        let card = table.take(0, id);
        let uid = card.uid;
        table.seat_mut(0).shop.backrow = Some(card);
        uid
    });
    sells_then_plays(&plays(&mut lobby, BEST), token, field);
}

/// Seat 0 with one empty lane, `STRONG` short of one, and a token: the lobby and the token.
fn three_and_a_token(seed: &str, tier: i32, gold: i32) -> (Lobby, u32) {
    let mut lobby = bare(seed, tier, gold);
    for (id, lane) in STRONG.into_iter().take(BG_LANES - 2).zip(1..) {
        lobby.field(0, id, lane);
    }
    let token = lobby.field(0, "bg-sheep-token", (BG_LANES - 1) as i32);
    (lobby, token)
}

#[test]
fn a_bot_with_an_empty_lane_sells_for_a_tavern_spell() {
    let id = "bg-book-of-stats";
    let (mut lobby, token) = three_and_a_token("sells-spell-open", 6, 2);
    let entry = lobby.content.spells.get_mut(id).expect("a spell");
    entry.price = 3;
    entry.rules = vec![serde_json::from_value(feast("cast")).expect("a rule")];
    let spell = lobby.with(|table| {
        let card = table.take(0, id);
        let uid = card.uid;
        table.seat_mut(0).shop.spell = Some(card);
        uid
    });
    sells_then_plays(&plays(&mut lobby, BEST), token, spell);
}

#[test]
fn a_bot_with_an_empty_lane_sells_for_a_hero_power() {
    let (mut lobby, token) = three_and_a_token("sells-power-open", 6, 2);
    let hero = lobby.content.heroes.get_mut(QUIET_HERO).expect("a hero");
    hero.power.price = Some(3);
    hero.power.rules = vec![serde_json::from_value(feast("power")).expect("a rule")];
    let power = lobby.power(None);
    let done = plays(&mut lobby, BEST);
    assert_eq!(done[..2], [BgAction::Sell { uid: token }, power], "{done:?}");
}

/// What the power is good for is the Unit that would pay for it.
#[test]
fn a_bot_keeps_the_unit_its_power_needs() {
    let rule = serde_json::json!({
        "on": "power", "target": {"tierMax": 1},
        "effects": [{"type": "buff", "to": {"who": "target"}, "attack": 20, "health": 20}]
    });
    let (lobby, token) = short_of_a_power("keeps", 6, 3, rule);
    let targets = bg_view(&lobby.state, &lobby.content, 0).own.power_targets;
    assert_eq!(targets, Some(vec![token]));
    let first = bg_bot_action(&lobby.state, &lobby.content, 0, BEST);
    assert!(!matches!(first, Some(BgAction::Sell { .. })), "{first:?}");
}

/// Nor does it sell the one Unit a shop spell could be aimed at, to hold that spell dead.
#[test]
fn a_bot_keeps_the_unit_its_tavern_spell_needs() {
    let id = "bg-book-of-stats";
    let (mut lobby, token) = three_and_a_token("keeps-spell", 6, 2);
    let entry = lobby.content.spells.get_mut(id).expect("a spell");
    entry.price = 3;
    entry.rules = vec![
        serde_json::from_value(serde_json::json!({
            "on": "cast", "target": {"tierMax": 1},
            "effects": [{"type": "buff", "to": {"who": "target"}, "attack": 20, "health": 20}]
        }))
        .expect("a rule"),
    ];
    lobby.with(|table| {
        let card = table.take(0, id);
        table.seat_mut(0).shop.spell = Some(card);
    });
    let shop = bg_view(&lobby.state, &lobby.content, 0).own.shop;
    assert_eq!(shop.spell.expect("a spell").targets, Some(vec![token]));
    let first = bg_bot_action(&lobby.state, &lobby.content, 0, BEST);
    assert!(!matches!(first, Some(BgAction::Sell { .. })), "{first:?}");
}

/// It counts the board the sale leaves: a power worth its price on five Units and not on four is not sold for.
#[test]
fn a_bot_prices_a_power_on_the_board_after_the_sale() {
    let sells = |price: i32| {
        let rule = serde_json::json!({
            "on": "power", "effects": [{"type": "buff", "to": {"who": "board"}, "attack": 6, "health": 6}]
        });
        let (lobby, token) = short_of_a_power("counts", 6, price, rule);
        let first = bg_bot_action(&lobby.state, &lobby.content, 0, BEST);
        first == Some(BgAction::Sell { uid: token })
    };
    // What 12 points on each of so many Units are worth in gold.
    let worth = |units: usize| 12 * units as i32 * BG_BOT_STAT / BG_BOT_GOLD;
    assert!(!sells(worth(BG_LANES - 1)), "a wash on the four that stay");
    assert!(sells(worth(BG_LANES - 2)));
}

/// The gold a sale brings would go to the next tier first, and the power still wait.
#[test]
fn a_bot_does_not_sell_into_its_next_tier() {
    let first = |round: i32| {
        let mut lobby = bare("tier", 1, 0);
        lobby.state.round = round;
        let view = bg_view(&lobby.state, &lobby.content, 0);
        let price = view.own.shop.tier_up_price.expect("a next tier");
        let (mut lobby, token) = short_of_a_power("tier", 1, price, feast("power"));
        lobby.state.round = round;
        let first = bg_bot_action(&lobby.state, &lobby.content, 0, BEST);
        first == Some(BgAction::Sell { uid: token })
    };
    let due = BG_BOT_TIER_ROUNDS[0];
    assert!(first(due - 1), "not due yet, so the power is next");
    assert!(!first(due));
}

/// Selling the least-missed Unit for a due tier moved no strength past chance over 4000 paired lobbies (#10560),
/// so a bot keeps it: due and one sale short, a round early, further short than a sale, and at the top tier.
#[test]
fn a_bot_does_not_sell_for_its_next_tier() {
    let due = BG_BOT_TIER_ROUNDS[1];
    let cases = [
        (2, due, 0),
        (2, due - 1, 0),
        (2, due, 1),
        (BG_TIER_MAX, BG_BOT_TIER_ROUNDS[4], 0),
    ];
    for (tier, round, further) in cases {
        let mut lobby = bare("tier-short", tier, 0);
        lobby.state.round = round;
        lobby.seat_mut(0).hero = Some("bg-hero-big-d-fender".into());
        for (id, lane) in STRONG.into_iter().take(BG_LANES - 1).zip(1..) {
            lobby.field(0, id, lane);
        }
        let token = lobby.field(0, "bg-sheep-token", BG_LANES as i32);
        lobby.with(|table| {
            let shop = &mut table.seat_mut(0).shop;
            let mut cards = std::mem::take(&mut shop.units);
            cards.extend(shop.spell.take());
            cards.extend(shop.backrow.take());
            for card in &cards {
                table.give_back(card);
            }
        });
        let own = bg_view(&lobby.state, &lobby.content, 0).own;
        assert_eq!(own.shop.tier_up_price.is_none(), tier == BG_TIER_MAX);
        let mut board = own.board.iter().flatten();
        let sale = board.find(|card| card.uid == token).expect("the token").gold;
        lobby.seat_mut(0).gold = own.shop.tier_up_price.map_or(0, |price| price - sale - further);
        let first = bg_bot_action(&lobby.state, &lobby.content, 0, BEST);
        assert!(
            !matches!(first, Some(BgAction::Sell { .. })),
            "tier {tier}, round {round}: {first:?}"
        );
    }
}

/// Field Spells on every slot, so no Unit has room there.
fn fill_backrow(lobby: &mut Lobby) {
    lobby.with(|table| {
        let set = [(); BG_LANES].map(|()| Some(table.take(0, "bg-double-counting")));
        table.seat_mut(0).backrow = set.to_vec();
    });
}

/// R9948000: with every lane taken, a Unit the backrow takes goes there, over a Trap if it must, and one it does not
/// take has the lane of one that steps back.
#[test]
fn a_bot_fields_units_in_the_backrow() {
    let whelp = "bg-a-wee-whelp";
    let full = |middle: &str| {
        let mut lobby = bare("behind", 6, 0);
        for (lane, id) in (1..).zip(["bg-krul", "bg-siva-2", middle, "bg-4-mana-7-7", "bg-jilliax"]) {
            lobby.field(0, id, lane);
        }
        lobby
    };
    let behind = |lobby: &Lobby| -> Vec<u32> {
        let row = lobby.seat(0).backrow.iter().flatten();
        row.map(|card| card.uid).collect()
    };

    let mut lobby = full("bg-gargantuar");
    let small = lobby.give(0, whelp);
    plays(&mut lobby, BEST);
    assert_eq!(behind(&lobby), [small]);

    let mut lobby = full("bg-radiant-saintess");
    let back = lobby.seat(0).board[2].as_ref().expect("the Saintess").uid;
    let next = lobby.give(0, "bg-gargantuar");
    let done = plays(&mut lobby, BEST);
    let step = BgAction::Move {
        uid: back,
        lane: BG_LANES as i32 + 1,
    };
    assert_eq!(done[0], step, "{done:?}");
    assert_eq!(behind(&lobby), [back]);
    assert!(lobby.seat(0).board.iter().flatten().any(|card| card.uid == next));

    let mut lobby = full("bg-gargantuar");
    lobby.seat_mut(0).tier = 1;
    lobby.with(|table| {
        let trap = table.take(0, "bg-plagiarized-false-positive");
        table.seat_mut(0).backrow[0] = Some(trap);
    });
    let small = lobby.give(0, "bg-radiant-saintess");
    plays(&mut lobby, BEST);
    assert_eq!(behind(&lobby), [small], "worth more than a Trap");
}

/// The bot orders the Units behind too: of two backrow fighters in the worse lane order, the harder hitter
/// moves to the smaller lane, where combat has it attack first.
#[test]
fn backrow_wrong_order_moves_toward_best() {
    let mut lobby = bare("backrow-order", 6, 0);
    let (weak, strong) = lobby.with(|table| {
        let (weak, strong) = (table.take(0, "bg-litter-runt"), table.take(0, "bg-spikey-steven"));
        let uids = (weak.uid, strong.uid);
        table.seat_mut(0).backrow[0] = Some(weak);
        table.seat_mut(0).backrow[1] = Some(strong);
        uids
    });
    let done = plays(&mut lobby, BEST);
    let step = done.iter().find(|action| matches!(action, BgAction::Move { .. }));
    assert_eq!(
        step,
        Some(&BgAction::Move {
            uid: strong,
            lane: BG_LANES as i32 + 1,
        }),
        "{weak} should stay behind {strong}: {done:?}"
    );
}

/// A warband already standing in its best order, in front and behind, is left alone.
#[test]
fn backrow_best_order_stays_ready() {
    let mut lobby = bare("backrow-best", 6, 0);
    lobby.field(0, "bg-gargantuar", 1);
    lobby.with(|table| {
        let (strong, weak) = (table.take(0, "bg-a-wee-whelp"), table.take(0, "bg-litter-runt"));
        table.seat_mut(0).backrow[0] = Some(strong);
        table.seat_mut(0).backrow[1] = Some(weak);
    });
    let done = plays(&mut lobby, BEST);
    assert_eq!(done, [lobby.ready()], "{done:?}");
}

/// A Trap keeps its slot, so the best order behind can leave a slot empty that a Unit stands on: the bot still
/// moves the one out of place, whichever of the two it is.
#[test]
fn backrow_order_steps_over_a_trap_between_two_units() {
    // The Juicer buffs the Unit to its right, so the two belong together past the Trap.
    let (juicer, whelp) = ("bg-joon-juicer", "bg-a-wee-whelp");
    for (seated, slot) in [([(juicer, 0), (whelp, 3)], 2), ([(whelp, 0), (juicer, 2)], 3)] {
        let mut lobby = bare("backrow-trap", 5, 0);
        let uids = lobby.with(|table| {
            let trap = table.take(0, "bg-plagiarized-false-positive");
            table.seat_mut(0).backrow[1] = Some(trap);
            seated.map(|(id, at)| {
                let mut card = table.take(0, id);
                card.keywords = vec![Keyword::Flexible];
                let uid = card.uid;
                table.seat_mut(0).backrow[at] = Some(card);
                uid
            })
        });
        let done = plays(&mut lobby, BEST);
        let step = BgAction::Move {
            uid: uids[0],
            lane: (BG_LANES + slot) as i32 + 1,
        };
        assert_eq!(done, [step, lobby.ready()], "{seated:?}");
        let row = lobby.seat(0).backrow.iter();
        let stands: Vec<Option<&str>> = row
            .map(|card| card.as_ref().map(|card| card.id.as_str()))
            .collect();
        assert_eq!(
            stands[..4],
            [
                None,
                Some("bg-plagiarized-false-positive"),
                Some(juicer),
                Some(whelp)
            ]
        );
    }
}

/// R9249002: the last copy of a set is worth its Radiant Unit and its find, whatever the others came from.
#[test]
fn a_bot_counts_a_created_copy_towards_a_set() {
    for (held, wanted) in [("bg-spikey-steven", true), ("bg-the-trickster", false)] {
        let mut lobby = bare("set", 4, 3);
        for lane in [1, 2] {
            lobby.field(0, held, lane);
            lobby.seat_mut(0).board[lane as usize - 1]
                .as_mut()
                .expect("fielded")
                .created = true;
        }
        let third = lobby.show(0, "bg-spikey-steven");
        lobby.show(0, "bg-4-mana-7-7");
        let bought = plays(&mut lobby, BEST)
            .into_iter()
            .find_map(|action| match action {
                BgAction::Buy { uid } => Some(uid),
                _ => None,
            });
        assert_eq!(bought == Some(third), wanted, "beside {held}");
    }
}

/// R9941000: with no slot free, a much better backrow card in the shop is bought, and the weakest Field Spell is sold
/// for its slot. One no better, or one there is no gold for, leaves the backrow as it is.
#[test]
fn a_bot_sells_a_field_spell_it_replaces() {
    let (aura, better) = ("bg-suppressive-aura", "bg-double-counting");
    for (shown, short, replaces) in [(better, 0, true), (better, 1, false), (aura, 0, false)] {
        let mut lobby = bare("replaces", 6, 0);
        lobby.field_strong(0);
        let gold = lobby.content.backrow[shown].price - short;
        let (weak, offered) = lobby.with(|table| {
            let auras = [(); BG_LANES].map(|()| table.take(0, aura));
            let weak = auras[0].uid;
            let card = table.take(0, shown);
            let offered = card.uid;
            let own = table.seat_mut(0);
            own.backrow = auras.map(Some).to_vec();
            own.shop.backrow = Some(card);
            own.gold = gold;
            (weak, offered)
        });
        let done = plays(&mut lobby, BEST);
        let slot = BgAction::Play {
            uid: offered,
            lane: Some(1),
            target: None,
        };
        let swap = [BgAction::Buy { uid: offered }, BgAction::Sell { uid: weak }, slot];
        if replaces {
            assert_eq!(done[..3], swap, "{done:?}");
        } else {
            assert!(
                swap.iter().all(|action| !done.contains(action)),
                "{shown}, {short} short: {done:?}"
            );
        }
    }
}

/// Seat 0 in a close fight with `set` on its backrow, `held` in hand, and `shown` for sale with the gold.
fn backrow_shop(seed: &str, set: &[&str], held: &[&str], shown: &str) -> (Lobby, u32) {
    let mut lobby = bare(seed, BG_TIER_MAX, 0);
    lobby.field_strong(0);
    lobby.seat_mut(1).tier = BG_TIER_MAX;
    // Its power takes no gold.
    lobby.seat_mut(0).hero = Some("bg-hero-big-d-fender".into());
    for id in held {
        lobby.give(0, id);
    }
    let gold = lobby.content.backrow[shown].price;
    let offered = lobby.with(|table| {
        for (slot, id) in set.iter().enumerate() {
            let card = table.take(0, id);
            table.seat_mut(0).backrow[slot] = Some(card);
        }
        let card = table.take(0, shown);
        let offered = card.uid;
        let own = table.seat_mut(0);
        (own.shop.backrow, own.gold) = (Some(card), gold);
        offered
    });
    (lobby, offered)
}

/// A held Trap whose twin is set keeps no slot from a card that can be set.
#[test]
fn a_bot_buys_a_field_spell_past_a_trap_it_cannot_set() {
    let (trap, aura) = ("bg-plagiarized-false-positive", "bg-suppressive-aura");
    let set = [trap, aura, aura, aura];
    let (mut lobby, offered) = backrow_shop("past-a-trap", &set, &[trap], "bg-double-counting");
    let done = plays(&mut lobby, BEST);
    let slot = BgAction::Play {
        uid: offered,
        lane: Some(5),
        target: None,
    };
    assert_eq!(done[..2], [BgAction::Buy { uid: offered }, slot], "{done:?}");
    let hand: Vec<&str> = lobby.seat(0).hand.iter().map(|card| card.id.as_str()).collect();
    assert_eq!(hand, [trap]);
}

/// A Trap never doubles, free slot or not.
#[test]
fn a_bot_never_buys_a_second_copy_of_a_set_trap() {
    let (trap, aura) = ("bg-plagiarized-false-positive", "bg-suppressive-aura");
    let cases: [(&str, &[&str], bool); 3] = [(trap, &[], false), (trap, &[trap], false), (aura, &[], true)];
    for (first, held, wanted) in cases {
        let (mut lobby, offered) = backrow_shop("second-trap", &[first, aura, aura, aura], held, trap);
        let done = plays(&mut lobby, BEST);
        let bought = done.contains(&BgAction::Buy { uid: offered });
        assert_eq!(bought, wanted, "beside {first}, holding {held:?}: {done:?}");
    }
}

/// With no slot free and a backrow card waiting, no Field Spell is sold for a better one.
#[test]
fn a_bot_with_no_slot_keeps_its_field_spells_while_a_card_waits() {
    let (trap, aura) = ("bg-plagiarized-false-positive", "bg-suppressive-aura");
    let set = [trap, aura, aura, aura, aura];
    let (mut lobby, offered) = backrow_shop("card-waits", &set, &[trap], "bg-double-counting");
    let before = lobby.seat(0).backrow.clone();
    let done = plays(&mut lobby, BEST);
    assert!(!done.contains(&BgAction::Buy { uid: offered }), "{done:?}");
    assert_eq!(lobby.seat(0).backrow, before, "{done:?}");
}

/// R9966001: by round 12 the 2/2 that removes what it hits is worth more than a body several times its size.
#[test]
fn r9966001_a_trick_is_worth_more_as_the_enemies_grow() {
    let bought = |round| {
        let mut lobby = bare("tricks", 3, 3);
        lobby.state.round = round;
        let body = lobby.show(0, "bg-gargantuar");
        let trick = lobby.show(0, "bg-the-banisher");
        let first = plays(&mut lobby, BEST).into_iter().next();
        [body, trick].map(|uid| first == Some(BgAction::Buy { uid }))
    };
    assert_eq!(bought(1), [true, false]);
    assert_eq!(bought(12), [false, true]);
}

/// R9966001: a Trap that ignores size is bought by a seat that is behind and not by one that is ahead.
#[test]
fn r9966001_a_trap_that_is_a_trick_is_for_the_seat_behind() {
    let buys = |ours: i32, theirs: i32| {
        let mut lobby = bare("behind", ours, 2);
        lobby.field_strong(0);
        // A round before either would rather have the next tier.
        lobby.state.round = 6;
        // One whose power takes no gold, which the Trap needs.
        lobby.seat_mut(0).hero = Some("bg-hero-big-d-fender".into());
        lobby.seat_mut(1).tier = theirs;
        let trap = lobby.with(|table| {
            let card = table.take(0, "bg-traitorous-blood");
            let uid = card.uid;
            table.seat_mut(0).shop.backrow = Some(card);
            uid
        });
        let done = plays(&mut lobby, BEST);
        (done.contains(&BgAction::Buy { uid: trap }), done)
    };
    for (ours, theirs, wanted) in [(3, 6, true), (4, 4, true), (6, 3, false)] {
        let (bought, done) = buys(ours, theirs);
        assert_eq!(bought, wanted, "tier {ours} against {theirs}: {done:?}");
    }
}

/// R9966001: the giant table runs to the last round, and never falls.
#[test]
fn r9966001_the_giant_table_runs_to_the_last_round() {
    assert_eq!(BG_BOT_GIANT.len(), BG_ROUNDS_MAX as usize);
    assert!(
        BG_BOT_GIANT.windows(2).all(|pair| pair[0] <= pair[1]),
        "{BG_BOT_GIANT:?}"
    );
}

/// R9966001: past round 16 a Poisonous Unit is worth more than a much bigger body.
#[test]
fn r9966001_poisonous_is_worth_more_past_round_16() {
    let bought = |round| {
        let mut lobby = bare("poison", 6, 3);
        lobby.state.round = round;
        let body = lobby.show(0, "bg-4-mana-7-7");
        let poison = lobby.show(0, "bg-gargantuar");
        for card in &mut lobby.seat_mut(0).shop.units {
            if card.uid == body {
                (card.attack, card.health) = (50, 50);
            } else if card.uid == poison {
                card.keywords = vec![Keyword::Poisonous];
            }
        }
        let first = plays(&mut lobby, BEST).into_iter().next();
        [body, poison].map(|uid| first == Some(BgAction::Buy { uid }))
    };
    assert_eq!(bought(16), [true, false]);
    assert_eq!(bought(BG_ROUNDS_MAX), [false, true]);
}

#[test]
fn r9966001_a_seat_that_is_ahead_sends_its_smallest_unit_first() {
    let first = |ours: i32, theirs: i32, strength: usize| {
        let mut lobby = bare("bait", ours, 0);
        let big = lobby.field(0, "bg-gargantuar", 1);
        let small = lobby.field(0, "bg-sheep-token", 2);
        lobby.seat_mut(1).tier = theirs;
        plays(&mut lobby, strength);
        if lane(&lobby, small) < lane(&lobby, big) {
            "small"
        } else {
            "big"
        }
    };
    assert_eq!(first(6, 3, BEST), "small");
    assert_eq!(
        first(6, 3, BEST - 2),
        "big",
        "a middling bot does not think of it"
    );
    assert_eq!(first(3, 6, BEST), "big");
}

/// R9253000: a piece fights again in its Starship, so of two bodies as big it is worth the more.
#[test]
fn a_bot_prices_a_starship_pieces_second_life() {
    let bought = |ids: [&'static str; 2]| {
        let mut lobby = bare("pieces", 1, 3);
        let shown = ids.map(|id| lobby.show(0, id));
        // The 2/2 piece gained the +1/+1 that makes it as big as the 4/2 body.
        for card in &mut lobby.seat_mut(0).shop.units {
            let gain = i32::from(card.id == "bg-more-padding");
            (card.attack, card.health) = (gain, gain);
        }
        let first = plays(&mut lobby, BEST).into_iter().next();
        shown
            .into_iter()
            .position(|uid| first == Some(BgAction::Buy { uid }))
            .map(|at| ids[at])
    };
    let (body, piece) = ("bg-spikey-steven", "bg-more-padding");
    assert_eq!(bought([body, piece]), Some(piece));
    assert_eq!(bought([piece, body]), Some(piece));
}

#[test]
fn a_bot_freezes_for_a_pair() {
    let mut lobby = bare("freezes", 3, 0);
    lobby.field(0, "bg-direwolf", 1);
    lobby.show(0, "bg-direwolf");
    let freeze = BgAction::Freeze { on: true };
    assert_eq!(plays(&mut lobby, BEST)[0], freeze);
    let mut lobby = bare("lets-go", 3, 0);
    lobby.field(0, "bg-direwolf", 1);
    lobby.show(0, "bg-sheeople");
    assert!(!plays(&mut lobby, BEST).contains(&freeze));
}

/// Its budget runs out on refreshes that cost nothing, and it still ends ready with every pick made.
#[test]
fn r9250001_a_shop_ends_within_its_budget() {
    let mut lobby = bare("budget", 1, 0);
    lobby.seat_mut(0).counts.free_refreshes = 1000;
    let rule = serde_json::json!({
        "on": "refreshed",
        "effects": [{"type": "find", "pick": {"kind": "unit", "tiers": "tavern"}, "times": 4}]
    });
    let mut augment = lobby.content.augments["bg-aug-extra-shelf"].clone();
    augment.id = "bg-aug-test".into();
    augment.rules = vec![serde_json::from_value(rule).expect("a rule")];
    assert_eq!(augment.rules[0].on, BgTrigger::Refreshed);
    lobby.content.augments.insert(augment.id.clone(), augment);
    lobby.seat_mut(0).augments.push(super::BgHeld {
        id: "bg-aug-test".into(),
        ..Default::default()
    });
    plays(&mut lobby, BEST);
    assert!(lobby.seat(0).finds.is_empty());
    assert!(lobby.seat(0).counts.actions <= BG_BOT_SHOP_BUDGET);
    lobby.seat_mut(1).bot = Some(1);
    assert!(bg_bot_step(&lobby.state, &lobby.content).is_some());
}

/// Whether the best bot plays Rain Check on the one Unit shown before it first refreshes, with 4 gold and `STRONG` on
/// its lanes.
fn keeps_before_refreshing(shown: &str, price: Option<i32>) -> bool {
    let mut lobby = bare("keeps before a refresh", 5, 4);
    lobby.field_strong(0);
    lobby.content.units.get_mut(shown).expect("a Unit").price = price;
    let unit = lobby.show(0, shown);
    let spell = lobby.give(0, "bg-rain-check");
    let done = plays(&mut lobby, BEST);
    let refresh = lobby.refresh();
    let first = done.iter().position(|action| *action == refresh);
    let first = first.unwrap_or_else(|| panic!("no refresh: {done:?}"));
    let keep = BgAction::Play {
        uid: spell,
        lane: None,
        target: Some(unit),
    };
    done[..first].contains(&keep)
}

/// A Unit worth buying that costs more than its gold is kept while the shop still shows it.
#[test]
fn a_bot_keeps_a_unit_it_cannot_pay_for_before_it_refreshes() {
    assert!(keeps_before_refreshing("bg-gargantuar", Some(5)));
}

/// A Unit it does not want is not kept first, within its gold or past it.
#[test]
fn a_bot_keeps_no_unit_it_passed_over_before_it_refreshes() {
    assert!(!keeps_before_refreshing("bg-sheep-token", None));
    assert!(!keeps_before_refreshing("bg-sheep-token", Some(5)));
}

/// With no refresh coming the shop stays, so the keep waits until the cheaper buys are made.
#[test]
fn a_bot_with_no_refresh_coming_buys_before_it_keeps() {
    let mut lobby = bare("no refresh coming", 5, 3);
    lobby.field_strong(0);
    let hero = lobby.content.heroes.get_mut(QUIET_HERO).expect("a hero");
    hero.power.price = Some(1);
    let rule = serde_json::json!({
        "on": "power", "effects": [{"type": "buff", "to": {"who": "board"}, "attack": 1}]
    });
    hero.power.rules = vec![serde_json::from_value(rule).expect("a rule")];
    lobby
        .content
        .units
        .get_mut("bg-gargantuar")
        .expect("a Unit")
        .price = Some(5);
    let unit = lobby.show(0, "bg-gargantuar");
    let spell = lobby.give(0, "bg-rain-check");
    let power = lobby.power(None);
    let keep = BgAction::Play {
        uid: spell,
        lane: None,
        target: Some(unit),
    };
    let done = plays(&mut lobby, BEST);
    assert_eq!(done[..2], [power, keep], "{done:?}");
}

/// Every effect the backrow's part added has a worth: a bot with nothing better to do uses each card that has one.
#[test]
fn a_bot_uses_what_the_rest_of_the_backrow_brought() {
    for id in [
        "bg-rain-check",
        "bg-freeze-ray",
        "bg-friend-of-felinors",
        "bg-scandalous-top-hat",
        "bg-kys-private-tutor",
        "bg-hit-job",
        "bg-joint-filing",
        "bg-double-counting",
        "bg-frequent-buyer-card",
        "bg-plagiarized-compute-cluster",
        "bg-insurance-fraud",
        "bg-shadowstep",
        "bg-explosive-trap",
    ] {
        let mut lobby = bare("the rest of the backrow", 5, 0);
        lobby.field(0, "bg-duplicating-felinors", 1);
        lobby.field(0, "bg-plagiarized-group-project", 2);
        lobby.show(0, STRONG[0]);
        let uid = lobby.give(0, id);
        let done = plays(&mut lobby, BEST);
        let used = done
            .iter()
            .any(|action| matches!(action, BgAction::Play { uid: played, .. } if *played == uid));
        assert!(used, "{id}: {done:?}");
    }
}

#[test]
fn a_bot_trades_its_worst_unit_and_drinks_with_a_full_hand() {
    let mut lobby = bare("silas", 5, 1);
    lobby.seat_mut(0).hero = Some("bg-hero-silly-silas".into());
    lobby.field(0, "bg-nurse-cleaver", 1);
    let worst = lobby.field(0, "bg-miss-mrow", 2);
    lobby.show(0, "bg-nurse-cleaver");
    let done = plays(&mut lobby, BEST);
    assert!(
        matches!(done[..], [BgAction::HeroPower { target, .. }, BgAction::PickFind { .. }, ..] if target == Some(worst)),
        "{done:?}"
    );

    let mut lobby = bare("jazakus", 1, 1);
    lobby.seat_mut(0).hero = Some("bg-hero-jazakus".into());
    lobby.field(0, "bg-spikey-steven", 1);
    lobby.act(0, lobby.power(None));
    // Full of cards it can neither play nor sell.
    while lobby.seat(0).hand.len() < BG_HAND_MAX {
        lobby.give(0, "bg-rewind");
    }
    let done = plays(&mut lobby, BEST);
    assert!(matches!(done[0], BgAction::PickFind { .. }), "{done:?}");
}

/// The augment the best bot takes in each of a lobby's 8 seats, all offered the same with nothing to swap to.
fn taken(seed: &str) -> Vec<String> {
    let mut lobby = Lobby::new(seed, 8);
    lobby.reach(3);
    let mut offer = lobby.seat(0).offer.clone().expect("an offer");
    offer.swapped.fill(true);
    (0..8)
        .map(|seat| {
            let own = lobby.seat_mut(seat);
            own.offer = Some(offer.clone());
            match bg_bot_action(&lobby.state, &lobby.content, seat, BEST) {
                Some(BgAction::PickAugment { id }) => id,
                other => panic!("no pick: {other:?}"),
            }
        })
        .collect()
}

#[test]
fn r9264000_the_best_bots_do_not_all_like_the_same() {
    let alike = (0..8).filter(|game| {
        let taken = taken(&format!("taste-{game}"));
        taken.iter().all(|id| *id == taken[0])
    });
    assert!(alike.count() <= 2);
    assert_eq!(taken("taste-0"), taken("taste-0"));
}

/// R10483000: a find is never worth less than nothing, so the Scarab's low-tier find never counts against it.
#[test]
fn r10483000_a_find_is_never_worth_less_than_nothing() {
    // Jewel Scarab Cries a find of a tier-1 tavern spell, which prices below zero from tavern tier 3.
    // Of a Scarab and its vanilla twin the bot buys the true one first exactly when the Cry is worth
    // zero or more: `best` keeps the first of equals.
    let bought = |tier: i32, radiant: bool, cry_first: bool| {
        let mut lobby = bare("scarab", tier, 3);
        // A round before the next tier is due, and a hero whose power takes no gold, so the purchase
        // comes first.
        lobby.state.round = 6;
        lobby.seat_mut(0).hero = Some("bg-hero-big-d-fender".into());
        let cry = lobby.show(0, "bg-jewelosco-scarab");
        let plain = lobby.show(0, "bg-jewelosco-scarab");
        let shop = &mut lobby.seat_mut(0).shop.units;
        shop.sort_by_key(|card| card.uid != if cry_first { cry } else { plain });
        for card in shop.iter_mut() {
            card.radiant = radiant;
            card.vanilla = card.uid == plain;
        }
        (plays(&mut lobby, BEST).into_iter().next(), cry)
    };
    for tier in 3..=6 {
        let (first, cry) = bought(tier, false, true);
        assert_eq!(first, Some(BgAction::Buy { uid: cry }), "tier {tier}");
        let (first, cry) = bought(tier, true, true);
        assert_eq!(first, Some(BgAction::Buy { uid: cry }), "tier {tier}, Radiant");
    }
    // At tier 1 the find is worth something outright, so it wins outright even shown second.
    let (first, cry) = bought(1, false, false);
    assert_eq!(first, Some(BgAction::Buy { uid: cry }), "tier 1, shown second");
}

#[test]
fn r9264000_a_bot_leans_to_one_tribe_all_game() {
    let mut lobby = botted("lean", 5);
    let mut leans = Vec::new();
    while lobby.bot_step() {
        if lobby.state.phase == BgPhase::Shop {
            leans.push([0, 1, 2, 3, 4, 5, 6, 7].map(|seat| bg_bot_lean(&lobby.state, seat)));
        }
    }
    assert!(leans.windows(2).all(|pair| pair[0] == pair[1]));
    assert!(
        leans[0].iter().any(|tribe| *tribe != leans[0][0]),
        "not all to one"
    );
}
