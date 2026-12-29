//! Whole lobbies of bots: nothing refused, every place once, the pool whole at each step, and the log folds back.

use std::collections::BTreeSet;

use super::content::BgContent;
use super::rules::Table;
use super::testing::{SALT, assert_whole, entry};
use super::{
    BgAction, BgFile, BgPhase, BgSeatSetup, BgSetup, BgState, BgStep, bg_bot_step, bg_content, bg_create,
    bg_fold, bg_offer_of_tier, bg_offer_stands, bg_step,
};
use crate::config::{
    BG_AUGMENT_ROUNDS, BG_BOT_NOISE, BG_BOT_SHOP_BUDGET, BG_HAND_MAX, BG_ROUNDS_MAX, BG_SEATS_MAX,
    BG_SEATS_MIN, BG_WALK_DAILY_GAMES, BG_WALK_FOLD_EACH, BG_WALK_GAMES, BG_WALK_SHARDS,
};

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

/// Deals each seat alive with room for it one of the cards no lobby has used yet.
fn deal_the_unused(state: &BgState, content: &BgContent, unused: &[&String]) -> BgState {
    let mut table = Table::new(state, content, state.steps, SALT);
    let mut cards = unused.iter().cycle().skip(state.round as usize);
    for seat in 0..state.seats.len() {
        let own = &state.seats[seat];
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

/// Every backrow card fights and every tavern spell is cast in one of them. Some are folded again from their logs,
/// which costs a game as much as playing it; the others are dealt what the bots did not come by.
fn walk(games: impl Iterator<Item = usize>) {
    jackioh_cards::register_all();
    let content = bg_content();
    let mut unused: BTreeSet<String> = content
        .backrow
        .keys()
        .chain(content.spells.keys())
        .cloned()
        .collect();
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
        let mut steps = Vec::new();
        let folds = game % BG_WALK_FOLD_EACH < BG_WALK_SHARDS;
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
            for id in used_by(&state, &content, &step, &after) {
                unused.remove(&id);
            }
            state = after;
            if !folds && step == BgStep::EndPhase && state.phase == BgPhase::Shop && !unused.is_empty() {
                state = deal_the_unused(&state, &content, &unused.iter().collect::<Vec<_>>());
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
#[ignore = "daily: a thousand whole lobbies; r9249001_the_pool_stays_whole_while_bots_play_out keeps the rule per pull request"]
fn many_lobbies_of_bots_play_out() {
    walk(BG_WALK_GAMES..BG_WALK_GAMES + BG_WALK_DAILY_GAMES);
}
