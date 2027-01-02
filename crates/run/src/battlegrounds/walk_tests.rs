//! Whole lobbies of bots: nothing refused, every place once, the pool whole at each step, and the log folds back.

use std::collections::BTreeSet;

use super::content::BgContent;
use super::offers::augments_left;
use super::rules::Table;
use super::testing::{SALT, assert_whole, botted, entry};
use super::{
    BgAction, BgFile, BgOffer, BgPhase, BgSeatSetup, BgSetup, BgState, BgStep, bg_bot_step, bg_content,
    bg_create, bg_fold, bg_offer_of_tier, bg_offer_stands, bg_step,
};
use crate::config::{
    BG_AUGMENT_ROUNDS, BG_BOT_NOISE, BG_BOT_SHOP_BUDGET, BG_HAND_MAX, BG_ROUNDS_MAX, BG_SEATS_MAX,
    BG_SEATS_MIN, BG_WALK_DAILY_GAMES, BG_WALK_FOLD_EACH, BG_WALK_GAMES, BG_WALK_SHARDS,
};

/// What no walked lobby has used yet: backrow and spell ids by card, hero ids, augment ids, and
/// non-token Unit ids.
#[derive(Debug, Default)]
struct Unused {
    cards: BTreeSet<String>,
    heroes: BTreeSet<String>,
    augments: BTreeSet<String>,
    units: BTreeSet<String>,
}

impl Unused {
    fn new(content: &BgContent) -> Self {
        Self {
            cards: content
                .backrow
                .keys()
                .chain(content.spells.keys())
                .cloned()
                .collect(),
            heroes: content.heroes.keys().cloned().collect(),
            augments: content.augments.keys().cloned().collect(),
            units: content
                .units
                .values()
                .filter(|unit| !unit.token)
                .map(|unit| unit.id.clone())
                .collect(),
        }
    }

    fn is_empty(&self) -> bool {
        self.cards.is_empty() && self.heroes.is_empty() && self.augments.is_empty() && self.units.is_empty()
    }
}

/// The tavern spell `step` casts, or the backrow cards of the fights it starts.
fn used_by(state: &BgState, content: &BgContent, step: &BgStep, after: &BgState) -> Vec<String> {
    match step {
        BgStep::Act {
            seat,
            action: BgAction::Play { uid, .. },
        } => {
            let hand = state.seats[*seat].hand.iter();
            hand.filter(|card| card.uid == *uid && content.spells.contains_key(&card.id))
                .map(|card| card.id.clone())
                .collect()
        }
        BgStep::EndPhase if after.phase == BgPhase::Combat => {
            let fielded = after.seats.iter().filter_map(|own| own.fielded.as_ref());
            let set: BTreeSet<&str> = fielded
                .flat_map(|fielded| &fielded.warband.backrow)
                .map(|card| card.card.as_str())
                .collect();
            let cards = content.backrow.values();
            cards
                .filter(|card| set.contains(card.def.as_str()))
                .map(|card| card.id.clone())
                .collect()
        }
        _ => Vec::new(),
    }
}

/// A pick the bots took: a hero or an augment id leaves its own set, a bought or fielded Unit id the
/// Units' one, a card id the cards' one.
fn mark_used(state: &BgState, content: &BgContent, step: &BgStep, after: &BgState, unused: &mut Unused) {
    match step {
        BgStep::Act {
            action: BgAction::PickHero { id },
            ..
        } => {
            unused.heroes.remove(id);
        }
        BgStep::Act {
            action: BgAction::PickAugment { id },
            ..
        } => {
            unused.augments.remove(id);
        }
        BgStep::Act {
            seat,
            action: BgAction::Buy { uid },
        } => {
            let bought = state
                .seats
                .get(*seat)
                .and_then(|own| {
                    own.shop
                        .units
                        .iter()
                        .chain(&own.shop.spell)
                        .chain(&own.shop.backrow)
                        .find(|card| card.uid == *uid)
                })
                .map(|card| card.id.clone());
            if let Some(id) = bought.filter(|id| content.units.contains_key(id)) {
                unused.units.remove(&id);
            }
        }
        BgStep::EndPhase if after.phase == BgPhase::Combat => {
            for id in used_by(state, content, step, after) {
                unused.cards.remove(&id);
            }
            for own in after.seats.iter().filter_map(|own| own.fielded.as_ref()) {
                for unit in &own.warband.units {
                    if let Some(entry) = content.unit_of_def(&unit.card) {
                        unused.units.remove(&entry.id);
                    }
                }
            }
        }
        _ => {
            for id in used_by(state, content, step, after) {
                unused.cards.remove(&id);
            }
        }
    }
}

/// Each seat is offered a different hero no lobby has picked yet; seats left over keep what they drew.
fn rig_heroes(state: &mut BgState, unused: &BTreeSet<String>) {
    let mut ids = unused.iter();
    for own in state.seats.iter_mut() {
        let Some(id) = ids.next() else {
            break;
        };
        own.hero_offer = vec![id.clone()];
    }
}

/// Each seat whose offer is open is offered a different augment no lobby has taken yet that is legal
/// for it. Legality is what `augments_left` says, asked with no offer and nothing seen so it names
/// every legal augment instead of only the best rank.
fn rig_augments(state: &mut BgState, content: &BgContent, unused: &BTreeSet<String>) {
    let mut taken: BTreeSet<String> = BTreeSet::new();
    for seat in 0..state.seats.len() {
        if state.seats[seat].offer.is_none() {
            continue;
        }
        let mut probe = state.seats[seat].clone();
        probe.offer = None;
        probe.seen_augments = Vec::new();
        let legal = augments_left(state, content, &probe, &BgOffer::default(), 0);
        let pick = legal
            .into_iter()
            .map(|(id, _)| id)
            .find(|id| unused.contains(id) && !taken.contains(id));
        if let Some(id) = pick {
            taken.insert(id.clone());
            let own = &mut state.seats[seat];
            own.offer = Some(BgOffer {
                options: vec![id.clone()],
                swapped: vec![false],
            });
            own.seen_augments.push(id);
        }
    }
}

/// Offers each living seat one Unit no lobby has used yet that its tavern tier allows, out of the pool.
/// A Unit of a higher tier than the seat never lands in its shop (SPEC §18.2), and a seat with no legal
/// unused Unit left keeps the shop it drew.
fn rig_units(state: &BgState, content: &BgContent, unused: &BTreeSet<String>) -> BgState {
    let mut table = Table::new(state, content, state.steps, SALT);
    let mut remaining: Vec<String> = unused.iter().cloned().collect();
    for seat in 0..table.state.seats.len() {
        if !table.state.seats[seat].alive() {
            continue;
        }
        let round = table.state.round;
        if table.state.seats[seat].is_closed(round) {
            continue;
        }
        let tier = table.state.seats[seat].tier;
        let Some(at) = remaining.iter().position(|id| {
            content.units.get(id).is_some_and(|unit| unit.tier <= tier)
                && table.state.pool.get(id).copied().unwrap_or(0) > 0
        }) else {
            continue;
        };
        let id = remaining.remove(at);
        let card = table.offer(seat, &id);
        table.state.seats[seat].shop.units.push(card);
    }
    table.done()
}

/// Deals each seat alive with room for it one of the cards or Units no lobby has used yet: a Unit
/// dealt to a hand is played from there, and the fielded sweep marks it, whatever its tier.
fn deal_the_unused(state: &BgState, content: &BgContent, unused: &[&String]) -> BgState {
    let mut table = Table::new(state, content, state.steps, SALT);
    let mut cards = unused.iter().cycle().skip(state.round as usize);
    for (seat, own) in state.seats.iter().enumerate() {
        if own.alive() && own.hand.len() + 1 < BG_HAND_MAX {
            let Some(id) = cards.next() else {
                break;
            };
            let card = table.take(seat, id);
            table.deal(seat, card);
        }
    }
    table.done()
}

/// Every backrow card fights, every tavern spell is cast, every hero is picked, every augment taken and
/// every Unit bought or fielded in one of the lobbies. Some are folded again from their logs, which costs
/// a game as much as playing it; the others are dealt or offered what the bots did not come by. Returns
/// what is left unused, so a test can read it without the emptiness assertion.
fn run_walk(games: impl Iterator<Item = usize>) -> Unused {
    jackioh_cards::register_all();
    let content = bg_content();
    let mut unused = Unused::new(&content);
    for game in games {
        let seats = BG_SEATS_MIN + game % (BG_SEATS_MAX - BG_SEATS_MIN + 1);
        let setup = BgSetup {
            seed: format!("walk-{game}"),
            seats: (0..seats)
                .map(|seat| BgSeatSetup {
                    name: format!("Bot {seat}"),
                    bot: Some((game + seat) % BG_BOT_NOISE.len() + 1),
                    ..BgSeatSetup::default()
                })
                .collect(),
            ..BgSetup::default()
        };
        let mut state = bg_create(&setup, &content).expect("a lobby");
        let folds = game % BG_WALK_FOLD_EACH < BG_WALK_SHARDS;
        if !folds {
            rig_heroes(&mut state, &unused.heroes);
        }
        let mut steps = Vec::new();
        while let Some(step) = bg_bot_step(&state, &content) {
            if step == BgStep::EndPhase && state.phase == BgPhase::Shop {
                for own in state.seats.iter().filter(|own| own.alive()) {
                    let sells = own.hand.iter().any(|card| content.units.contains_key(&card.id));
                    let room = own.hand.len() < BG_HAND_MAX || sells;
                    assert!(
                        own.offer.is_none() && (own.finds.is_empty() || !room),
                        "walk-{game}: a pick left open: {own:?}"
                    );
                }
            }
            let entry = entry(steps.len(), step.clone());
            let after = bg_step(&state, &content, &entry)
                .unwrap_or_else(|error| panic!("walk-{game}, round {}: {step:?}: {error}", state.round));
            mark_used(&state, &content, &step, &after, &mut unused);
            state = after;
            if !folds && step == BgStep::EndPhase && state.phase == BgPhase::Shop {
                if !unused.augments.is_empty() {
                    rig_augments(&mut state, &content, &unused.augments);
                }
                if !unused.cards.is_empty() || !unused.units.is_empty() {
                    let ids: Vec<&String> = unused.cards.iter().chain(unused.units.iter()).collect();
                    state = deal_the_unused(&state, &content, &ids);
                }
                if !unused.units.is_empty() {
                    state = rig_units(&state, &content, &unused.units);
                }
            }
            assert_whole(&state, &content);
            for own in &state.seats {
                let options = own.offer.as_ref().map_or(&[][..], |offer| &offer.options);
                let first = state.round == BG_AUGMENT_ROUNDS[0];
                assert!(
                    (options.is_empty() || bg_offer_of_tier(&state, &content, options))
                        && (!first || bg_offer_stands(&content, options)),
                    "walk-{game}, round {}: {options:?}",
                    state.round
                );
                assert!(
                    own.gold >= 0 && own.hand.len() <= BG_HAND_MAX,
                    "walk-{game}: {own:?}"
                );
                assert!(
                    own.counts.actions <= BG_BOT_SHOP_BUDGET,
                    "walk-{game}: a bot is stuck"
                );
            }
            if step == BgStep::EndPhase && state.phase == BgPhase::Shop {
                let paired: BTreeSet<usize> = state
                    .pairs
                    .iter()
                    .flat_map(|pair| {
                        if pair.ghost {
                            vec![pair.a]
                        } else {
                            vec![pair.a, pair.b]
                        }
                    })
                    .collect();
                let alive: BTreeSet<usize> = (0..seats).filter(|seat| state.seats[*seat].alive()).collect();
                assert_eq!(paired, alive, "walk-{game}: everyone alive fights once");
            }
            assert!(
                state.fights.iter().all(|fight| fight.refused.is_none()),
                "walk-{game}"
            );
            steps.push(entry);
        }
        assert_eq!(state.phase, BgPhase::Over, "walk-{game}");
        assert!(state.round <= BG_ROUNDS_MAX);
        let mut places: Vec<i32> = state.seats.iter().map(|own| own.place.expect("placed")).collect();
        places.sort_unstable();
        assert_eq!(places, (1..=seats as i32).collect::<Vec<i32>>(), "walk-{game}");
        if folds {
            let file = BgFile { setup, steps };
            assert_eq!(bg_fold(&file, &content).as_ref(), Ok(&state), "walk-{game}");
        }
    }
    unused
}

/// Every backrow card fights, every tavern spell is cast, every hero is picked, every augment taken and
/// every Unit bought or fielded in one of them. Some are folded again from their logs, which costs a game
/// as much as playing it; the others are dealt or offered what the bots did not come by.
fn walk(games: impl Iterator<Item = usize>) {
    let unused = run_walk(games);
    assert!(unused.is_empty(), "never used: {unused:?}");
}

/// One of `BG_WALK_SHARDS` equal parts of the walk, so its tests share the cores.
fn shard(index: usize) {
    walk((index..BG_WALK_GAMES).step_by(BG_WALK_SHARDS));
}

#[test]
fn r9249001_the_pool_stays_whole_while_bots_play_out() {
    shard(0);
}

#[test]
fn whole_lobbies_of_bots_play_out_1() {
    shard(1);
}

#[test]
fn whole_lobbies_of_bots_play_out_2() {
    shard(2);
}

#[test]
fn whole_lobbies_of_bots_play_out_3() {
    shard(3);
}

#[test]
fn the_rig_has_the_bots_pick_what_no_lobby_has() {
    jackioh_cards::register_all();
    let content = bg_content();
    let unused_heroes: BTreeSet<String> = content.heroes.keys().cloned().collect();
    let mut lobby = botted("rig-picks", 8);
    rig_heroes(&mut lobby.state, &unused_heroes);
    let mut rigged: Vec<String> = Vec::new();
    for own in &lobby.state.seats {
        assert_eq!(
            own.hero_offer.len(),
            1,
            "a rig holds one option: {:?}",
            own.hero_offer
        );
        rigged.push(own.hero_offer[0].clone());
    }
    let mut distinct = rigged.clone();
    distinct.sort_unstable();
    distinct.dedup();
    assert_eq!(
        distinct.len(),
        rigged.len(),
        "each seat a different unused hero: {rigged:?}"
    );
    for id in &rigged {
        assert!(unused_heroes.contains(id), "{id} was unused");
    }
    while lobby.state.phase == BgPhase::Hero {
        assert!(lobby.bot_step(), "heroes settle");
    }
    let mut picked: Vec<String> = Vec::new();
    for (seat, id) in rigged.iter().enumerate() {
        let hero = lobby.seat(seat).hero.clone().expect("a hero");
        assert_eq!(&hero, id, "seat {seat} takes what it was offered");
        picked.push(hero);
    }
    picked.sort_unstable();
    picked.dedup();
    assert_eq!(picked.len(), 8, "the bots pick 8 different heroes");
    while !(lobby.state.round == BG_AUGMENT_ROUNDS[0] && lobby.state.phase == BgPhase::Shop) {
        assert!(lobby.bot_step(), "round 3 opens");
    }
    let unused_augments: BTreeSet<String> = content.augments.keys().cloned().collect();
    rig_augments(&mut lobby.state, &lobby.content, &unused_augments);
    let mut offered: Vec<String> = Vec::new();
    for own in &lobby.state.seats {
        let offer = own.offer.as_ref().expect("round 3 offers");
        assert_eq!(
            offer.options.len(),
            1,
            "a rig holds one option: {:?}",
            offer.options
        );
        assert_eq!(offer.swapped.len(), 1, "the offer keeps its shape");
        assert!(unused_augments.contains(&offer.options[0]), "it was unused");
        assert!(
            bg_offer_of_tier(&lobby.state, &lobby.content, &offer.options),
            "it is legal: {:?}",
            offer.options
        );
        offered.push(offer.options[0].clone());
    }
    let mut distinct = offered.clone();
    distinct.sort_unstable();
    distinct.dedup();
    assert_eq!(
        distinct.len(),
        offered.len(),
        "each seat a different unused augment: {offered:?}"
    );
    while lobby.state.seats.iter().any(|own| own.offer.is_some()) {
        assert!(lobby.bot_step(), "augments are taken");
        assert_eq!(lobby.state.phase, BgPhase::Shop, "before the shop closes");
    }
    for (seat, id) in offered.iter().enumerate() {
        assert!(
            lobby.seat(seat).augments.iter().any(|held| &held.id == id),
            "seat {seat} takes {id}"
        );
    }
    // Units want empty boards, so a fresh lobby: round 1's shops, every seat at tier 1, nothing dealt
    // but the rigged Unit, frozen so no refresh takes it.
    let mut lobby = botted("rig-units", 8);
    while lobby.state.phase == BgPhase::Hero {
        assert!(lobby.bot_step(), "heroes settle");
    }
    assert_eq!(lobby.state.round, 1);
    assert_eq!(lobby.state.phase, BgPhase::Shop);
    let unused_units: BTreeSet<String> = lobby
        .content
        .units
        .values()
        .filter(|unit| !unit.token)
        .map(|unit| unit.id.clone())
        .collect();
    for seat in 0..lobby.state.seats.len() {
        let gold = lobby.seat(seat).gold.max(10);
        lobby.seat_mut(seat).gold = gold;
    }
    lobby.with(|table| {
        for seat in 0..table.state.seats.len() {
            let mut shop = std::mem::take(&mut table.state.seats[seat].shop);
            for card in shop.units.drain(..) {
                table.give_back(&card);
            }
            for card in shop.spell.take().into_iter().chain(shop.backrow.take()) {
                table.give_back(&card);
            }
            table.state.seats[seat].shop = shop;
        }
    });
    lobby.state = rig_units(&lobby.state, &lobby.content, &unused_units);
    let mut rigged_units: Vec<String> = Vec::new();
    for (seat, own) in lobby.state.seats.iter().enumerate() {
        assert_eq!(
            own.shop.units.len(),
            1,
            "seat {seat} is offered one unused Unit: {:?}",
            own.shop.units
        );
        let id = own.shop.units.last().expect("a rigged Unit").id.clone();
        assert!(unused_units.contains(&id), "{id} was unused");
        let tier = lobby.content.units.get(&id).expect("a Unit").tier;
        assert!(
            tier <= own.tier,
            "seat {seat} at tier {} is offered tier {tier} {id}",
            own.tier
        );
        rigged_units.push(id);
    }
    let mut distinct = rigged_units.clone();
    distinct.sort_unstable();
    distinct.dedup();
    assert_eq!(
        distinct.len(),
        rigged_units.len(),
        "each seat a different unused Unit: {rigged_units:?}"
    );
    lobby.whole();
    for seat in 0..lobby.state.seats.len() {
        lobby.act(seat, BgAction::Freeze { on: true });
    }
    let mut bought = vec![false; rigged_units.len()];
    for _ in 0..500 {
        if bought.iter().all(|bought| *bought) {
            break;
        }
        assert!(lobby.bot_step(), "shops play out");
        assert_eq!(lobby.state.phase, BgPhase::Shop, "before the shop closes");
        for (seat, id) in rigged_units.iter().enumerate() {
            if bought[seat] {
                continue;
            }
            let own = lobby.seat(seat);
            let holds = own
                .hand
                .iter()
                .chain(own.board.iter().flatten())
                .chain(own.backrow.iter().flatten())
                .any(|card| &card.id == id);
            bought[seat] = holds;
        }
    }
    assert!(
        bought.iter().all(|bought| *bought),
        "the bots buy their rigged Units: {rigged_units:?}"
    );
}

#[test]
fn a_walk_names_the_heroes_and_augments_nobody_picked() {
    let unused = run_walk(0..1);
    assert!(
        unused.heroes.len() >= 14,
        "lobby 0 seats 2, so at least 14 heroes are left: {unused:?}"
    );
    assert!(
        unused.augments.len() >= 30,
        "lobby 0 seats 2, so at least 30 augments are left: {unused:?}"
    );
    assert!(
        !unused.units.is_empty(),
        "lobby 0 seats 2 leaves Units unreached: {unused:?}"
    );
    let report = format!("{unused:?}");
    for id in unused
        .heroes
        .iter()
        .chain(unused.augments.iter())
        .chain(unused.units.iter())
    {
        assert!(report.contains(id), "{id} is named in {report}");
    }
}

#[test]
#[ignore = "daily: a thousand whole lobbies; r9249001_the_pool_stays_whole_while_bots_play_out keeps the rule per pull request"]
fn many_lobbies_of_bots_play_out() {
    walk(BG_WALK_GAMES..BG_WALK_GAMES + BG_WALK_DAILY_GAMES);
}
