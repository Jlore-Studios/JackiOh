//! BG2 and BG10: the phases, the clock's numbers, pairing, damage, places, and what a view leaves out.

use std::collections::BTreeSet;

use jackioh_engine::wire::Winner;

use super::combat::{CombatInput, Warband, WarbandUnit};
use super::testing::{Lobby, setup};
use super::{
    BgAction, BgFile, BgFoe, BgOutcome, BgPair, BgPhase, BgStep, bg_all_ready, bg_content, bg_create,
    bg_fold, bg_shop_seconds, bg_step, bg_view,
};
use crate::config::{BG_GOLD_MAX, BG_HERO_HEALTH, BG_HERO_OPTIONS, BG_ROUNDS_MAX};

/// Health enough to outlast a test's rounds, and the most a fight takes.
const STURDY: i32 = 99;

#[test]
fn bg13_a_lobby_has_two_to_eight_seats() {
    let content = bg_content();
    assert!(bg_create(&setup("s", 1), &content).is_err());
    assert!(bg_create(&setup("s", 9), &content).is_err());
    for seats in 2..=8 {
        let state = bg_create(&setup("s", seats), &content).expect("a lobby");
        for own in &state.seats {
            let offer: BTreeSet<&String> = own.hero_offer.iter().collect();
            assert_eq!(offer.len(), BG_HERO_OPTIONS);
            assert_eq!(own.health, BG_HERO_HEALTH);
        }
    }
}

#[test]
fn bg7_a_hero_is_picked_once_and_the_first_is_dealt_to_who_waited() {
    let content = bg_content();
    let state = bg_create(&setup("heroes", 2), &content).expect("a lobby");
    let act = |state: &super::BgState, action| bg_step(state, &content, &BgStep::Act { seat: 0, action });
    assert_eq!(
        act(&state, BgAction::Refresh).expect_err("no shop yet"),
        "The shop is closed."
    );
    let picked = act(&state, BgAction::PickHero { index: 2 }).expect("a pick");
    let hero = &picked.seats[0].hero_offer[2];
    assert_eq!(picked.seats[0].hero.as_ref(), Some(hero));
    assert_eq!(picked.seats[0].armor, content.heroes[hero].armor);
    assert_eq!(
        bg_view(&picked, &content, 1).seats[0].hero,
        None,
        "hidden while others choose"
    );
    assert!(act(&picked, BgAction::PickHero { index: 0 }).is_err());
    assert!(!bg_all_ready(&picked));
    let shop = bg_step(&picked, &content, &BgStep::EndPhase).expect("the first shop");
    assert_eq!(shop.seats[1].hero.as_ref(), Some(&shop.seats[1].hero_offer[0]));
    assert_eq!((shop.phase, shop.round), (BgPhase::Shop, 1));
}

#[test]
fn bg2_gold_grows_a_round_and_is_not_kept() {
    let mut lobby = Lobby::new("gold", 2);
    for round in 1..=12 {
        assert_eq!(lobby.state.round, round);
        assert_eq!(lobby.seat(0).gold, (2 + round).min(BG_GOLD_MAX));
        lobby.next_shop();
    }
}

#[test]
fn bg2_the_shops_clock_by_round() {
    let seconds: Vec<i32> = (1..=10).map(bg_shop_seconds).collect();
    assert_eq!(seconds, [35, 40, 60, 50, 55, 75, 65, 70, 90, 75]);
}

#[test]
fn bg2_a_ready_player_takes_it_back_by_acting() {
    let mut lobby = Lobby::new("ready", 2);
    lobby.act(0, BgAction::Ready);
    assert!(lobby.seat(0).ready && !bg_all_ready(&lobby.state));
    lobby.act(0, BgAction::Freeze);
    assert!(!lobby.seat(0).ready);
    lobby.act(0, BgAction::Ready);
    lobby.act(1, BgAction::Ready);
    assert!(bg_all_ready(&lobby.state));
}

#[test]
fn r9249007_the_loser_takes_the_tavern_and_the_survivors_up_to_the_rounds_cap() {
    let mut lobby = Lobby::new("damage", 6);
    let BgPair { a, b, .. } = lobby.state.pairs[0];
    lobby.seat_mut(a).tier = 2;
    lobby.seat_mut(b).armor = 2;
    lobby.field_strong(a);
    lobby.end();
    let fight = &lobby.state.fights[0];
    assert_eq!(
        (fight.result.winner, fight.damage),
        (Winner::P1, 5),
        "2 + 6 + 6 + 6 + 5 + 5, 5 at most on round 1"
    );
    assert_eq!(
        lobby.seat(b).health,
        BG_HERO_HEALTH,
        "nothing lands before the fight is watched"
    );
    lobby.end();
    assert_eq!(
        (lobby.seat(b).armor, lobby.seat(b).health),
        (0, BG_HERO_HEALTH - 3)
    );
    assert_eq!(lobby.seat(a).health, BG_HERO_HEALTH);
    assert_eq!((lobby.seat(a).streak, lobby.seat(b).streak), (1, -1));
    let result = lobby.seat(b).results[0];
    assert_eq!((result.outcome, result.damage), (BgOutcome::Lost, 5));
    // Everyone else had no Unit: a tie, which hurts nobody.
    let calm = (0..6).filter(|seat| ![a, b].contains(seat));
    for seat in calm {
        assert_eq!(lobby.seat(seat).health, BG_HERO_HEALTH);
        assert_eq!(lobby.seat(seat).results[0].outcome, BgOutcome::Tied);
    }
}

#[test]
fn bg10_with_four_alive_damage_has_no_cap() {
    let mut lobby = Lobby::new("uncapped", 4);
    let BgPair { a, .. } = lobby.state.pairs[0];
    lobby.field(a, "bg-siva-2", 1);
    lobby.field(a, "bg-siva-2", 2);
    lobby.end();
    assert_eq!(lobby.state.fights[0].damage, 1 + 12);
}

#[test]
fn r9249005_a_warband_is_whole_after_a_combat_and_only_knows_who_died() {
    let mut lobby = Lobby::new("died", 2);
    let BgPair { a, b, .. } = lobby.state.pairs[0];
    let fallen = lobby.field(a, "bg-plagiarized-scrap-prototype", 2);
    lobby.field_strong(b);
    let before = [a, b].map(|seat| lobby.seat(seat).board.clone());
    lobby.end();
    let fight = &lobby.state.fights[0];
    assert_eq!((fight.fell[0].clone(), fight.deaths), (vec![2], [1, 0]));
    lobby.end();
    assert_eq!(
        lobby.seat(b).board,
        before[1],
        "the winner's wounds and gains are the fight's alone"
    );
    let mut after = before[0].clone();
    let prototype = after[1].as_mut().expect("the prototype");
    prototype.died = true;
    // Its own text, at the shop's start.
    (prototype.attack, prototype.health) = (1, 1);
    assert_eq!(lobby.seat(a).board, after);
    assert_eq!(lobby.stats(a, fallen), (3, 3));
    assert_eq!(lobby.seat(a).foe_units.len(), 5);
}

#[test]
fn r9249006_everyone_meets_everyone_before_anyone_twice() {
    for seats in 2..=8 {
        let mut lobby = Lobby::new(&format!("robin-{seats}"), seats);
        let cycle = if seats % 2 == 0 { seats - 1 } else { seats };
        for own in &mut lobby.state.seats {
            own.health = STURDY;
        }
        lobby.reach(cycle as i32 + 1);
        for seat in 0..seats {
            let met: Vec<usize> = lobby
                .seat(seat)
                .results
                .iter()
                .filter(|result| !result.foe.ghost)
                .map(|result| result.foe.seat)
                .collect();
            let once: BTreeSet<usize> = met.iter().copied().collect();
            assert_eq!(
                (met.len(), once.len()),
                (seats - 1, seats - 1),
                "{seats} seats, seat {seat}: {met:?}"
            );
            assert_eq!(lobby.seat(seat).results.len(), cycle);
        }
    }
}

/// Some rematch is forced now and then (six alive whose last three rounds leave two threes), so the window is held
/// to a share and the last round's opponent is never met again.
#[test]
fn r9249006_a_past_opponent_and_a_ghost_are_avoided_while_they_can_be() {
    let (mut pairs, mut again) = (0, 0);
    for seed in 0..12 {
        let mut lobby = Lobby::new(&format!("rematch-{seed}"), 8);
        for own in &mut lobby.state.seats {
            own.health = STURDY;
        }
        for alive in (3..8usize).rev() {
            let out = lobby
                .state
                .seats
                .iter()
                .position(|own| own.alive())
                .expect("someone");
            lobby.act(out, BgAction::Concede);
            for _ in 0..4 {
                lobby.next_shop();
                let window = match alive {
                    3 => 1,
                    4 => 2,
                    _ => 3,
                };
                assert_eq!(lobby.state.pairs.len(), alive.div_ceil(2));
                assert_eq!(
                    lobby.state.pairs.iter().filter(|pair| pair.ghost).count(),
                    alive % 2
                );
                for pair in &lobby.state.pairs {
                    let mut back = lobby.seat(pair.a).results.iter().rev().take(window);
                    if pair.ghost {
                        assert_eq!(pair.b, out, "the last one out");
                        assert!(
                            !back.next().expect("a round").foe.ghost,
                            "{alive} alive: a ghost twice running"
                        );
                        continue;
                    }
                    let met = back.position(|result| !result.foe.ghost && result.foe.seat == pair.b);
                    assert_ne!(met, Some(0), "{alive} alive: {pair:?} again at once");
                    pairs += 1;
                    again += usize::from(met.is_some());
                }
            }
        }
    }
    assert!(
        again * 20 < pairs,
        "{again} of {pairs} pairs met inside the window"
    );
}

#[test]
fn bg10_a_ghost_deals_damage_and_takes_none() {
    let mut lobby = Lobby::new("ghost", 3);
    for lane in 1..=5 {
        lobby.field(0, "bg-siva-2", lane);
    }
    // Seat 0 leaves mid-shop: its opponent meets the warband it left, now.
    lobby.act(0, BgAction::Concede);
    assert_eq!(lobby.seat(0).place, Some(3));
    let foes: Vec<Option<BgFoe>> = (1..3)
        .map(|seat| bg_view(&lobby.state, &lobby.content, seat).next)
        .collect();
    assert!(foes.contains(&Some(BgFoe { seat: 0, ghost: true })), "{foes:?}");
    lobby.end();
    let fight = lobby
        .state
        .fights
        .iter()
        .find(|fight| fight.pair.b == 0)
        .expect("its ghost fights")
        .clone();
    assert_eq!((fight.result.winner, fight.damage), (Winner::P2, 1 + 5 * 6));
    lobby.end();
    assert_eq!(lobby.state.phase, BgPhase::Over);
    assert_eq!(
        (lobby.seat(fight.pair.a).place, lobby.seat(0).place),
        (Some(2), Some(3))
    );
    assert!(
        lobby.seat(0).results.is_empty(),
        "a ghost's fight is nobody's but its foe's"
    );
}

#[test]
fn r9249007_the_dead_of_a_round_rank_by_health_then_tiers() {
    let mut lobby = Lobby::new("places", 8);
    for (seat, health) in [(0, -7), (1, -2), (2, -2), (3, 9)] {
        lobby.seat_mut(seat).health = health;
    }
    lobby.seat_mut(1).fielded = Some(super::BgFielded {
        warband: Warband {
            units: vec![WarbandUnit {
                card: "stinkyscape-088".into(),
                lane: 1,
                ..WarbandUnit::default()
            }],
            ..Warband::default()
        },
        tier: 1,
    });
    lobby.state.phase = BgPhase::Combat;
    lobby.end();
    let places: Vec<Option<i32>> = (0..4).map(|seat| lobby.seat(seat).place).collect();
    assert_eq!(places, [Some(8), Some(6), Some(7), None]);
    assert!(lobby.seat(0).hand.is_empty() && lobby.seat(0).shop.units.is_empty());
    assert_eq!(lobby.refused(0, BgAction::Ready), "You are out of this game.");
}

#[test]
fn bg10_a_game_ends_at_the_round_cap() {
    let mut lobby = Lobby::new("cap", 5);
    lobby.state.round = BG_ROUNDS_MAX;
    for seat in 0..5 {
        lobby.seat_mut(seat).health = 10 + seat as i32;
    }
    lobby.end();
    lobby.end();
    assert_eq!(lobby.state.phase, BgPhase::Over);
    let places: Vec<i32> = lobby
        .state
        .seats
        .iter()
        .map(|own| own.place.expect("placed"))
        .collect();
    assert_eq!(places, [5, 4, 3, 2, 1]);
    assert_eq!(
        bg_step(&lobby.state, &lobby.content, &BgStep::EndPhase).expect_err("over"),
        "The game is over."
    );
}

#[test]
fn bg11_a_seat_changes_hands_and_keeps_its_game() {
    let mut lobby = Lobby::new("hands", 2);
    lobby.step(&BgStep::Seat {
        seat: 0,
        bot: Some(2),
    });
    assert_eq!(lobby.seat(0).bot, Some(2));
    assert!(super::bg_bot_step(&lobby.state, &lobby.content).is_some());
    lobby.step(&BgStep::Seat { seat: 0, bot: None });
    assert_eq!(super::bg_bot_step(&lobby.state, &lobby.content), None);
    assert!(
        bg_step(
            &lobby.state,
            &lobby.content,
            &BgStep::Seat {
                seat: 0,
                bot: Some(9)
            }
        )
        .is_err()
    );
}

#[test]
fn r9249000_what_is_left_open_takes_its_first_option_and_the_log_folds() {
    let content = bg_content();
    let setup = setup("left-open", 2);
    let mut state = bg_create(&setup, &content).expect("a lobby");
    let mut steps = Vec::new();
    // Nobody ever acts: every phase is ended by the host, through the first augment offer and a find.
    while state.round < 4 {
        let open = state.seats.clone();
        let phase = state.phase;
        state = bg_step(&state, &content, &BgStep::EndPhase).expect("an end");
        steps.push(BgStep::EndPhase);
        for (own, before) in state.seats.iter().zip(&open) {
            if phase == BgPhase::Hero {
                assert_eq!(own.hero.as_ref(), before.hero_offer.first());
            }
            if let Some(offer) = &before.offer {
                assert_eq!(own.augments.last().map(|held| &held.id), offer.options.first());
            }
            if phase == BgPhase::Shop {
                assert!(own.offer.is_none() && own.finds.is_empty());
                for find in &before.finds {
                    assert!(own.cards().any(|card| card.uid == find.options[0].uid));
                }
            }
        }
    }
    assert!(state.seats.iter().all(|own| own.augments.len() == 1));
    let file = BgFile { setup, steps };
    assert_eq!(bg_fold(&file, &content), Ok(state));
}

#[test]
fn a_file_folds_to_its_state_and_names_a_refused_step() {
    let content = bg_content();
    let mut file = BgFile {
        setup: setup("fold", 2),
        steps: vec![
            BgStep::EndPhase,
            BgStep::Act {
                seat: 0,
                action: BgAction::Freeze,
            },
        ],
    };
    let state = bg_fold(&file, &content).expect("a fold");
    let text = serde_json::to_string(&state).expect("json");
    assert_eq!(
        serde_json::from_str::<super::BgState>(&text).expect("a state"),
        state
    );
    file.steps.push(BgStep::Act {
        seat: 7,
        action: BgAction::Ready,
    });
    assert_eq!(
        bg_fold(&file, &content).expect_err("no seat 7"),
        "step 2: There is no such seat."
    );
    let action: BgStep =
        serde_json::from_str(r#"{"type":"act","seat":0,"action":{"type":"play","uid":3,"lane":2}}"#)
            .expect("the wire's shape");
    assert_eq!(
        action,
        BgStep::Act {
            seat: 0,
            action: BgAction::Play {
                uid: 3,
                lane: Some(2),
                target: None
            }
        }
    );
}

/// BG5, BG10: of the others a view says only what the table shows. Each card is planted in seat 1 and looked
/// for in seat 0's view.
#[test]
fn r9249009_a_view_never_shows_another_seats_hand_shop_board_or_backrow() {
    let mut lobby = Lobby::new("leak", 3);
    let planted = [
        "bg-siva-2",
        "bg-tyrants-monocle",
        "bg-glowy-jelly-bean",
        "bg-azoth",
        "bg-unan",
    ];
    lobby.field(1, planted[0], 1);
    let set = lobby.give(1, planted[1]);
    lobby.seat_mut(1).tier = 3;
    lobby.play(1, set, 1, None);
    lobby.give(1, planted[2]);
    lobby.show(1, planted[3]);
    lobby.with(|table| {
        let options = vec![table.take(planted[4])];
        table.seat_mut(1).finds = vec![super::BgFind { options }];
    });
    lobby.seat_mut(1).gold = 77;
    let seen =
        |lobby: &Lobby| serde_json::to_string(&bg_view(&lobby.state, &lobby.content, 0)).expect("json");
    let own = serde_json::to_string(&bg_view(&lobby.state, &lobby.content, 1)).expect("json");
    for card in planted {
        assert!(own.contains(card), "{card} is the seat's own to see");
        assert!(!seen(&lobby).contains(card), "{card} leaks");
    }
    let view = seen(&lobby);
    for hidden in ["77", "pool", "rngCursor", "seed", "augmentTiers", "bot"] {
        assert!(!view.contains(hidden), "{hidden} leaks");
    }
    // The board and the backrow stay unsaid once the shop has closed too: the fight's own input shows them.
    lobby.end();
    assert!(!seen(&lobby).contains(planted[0]) && !seen(&lobby).contains(planted[1]));
    assert_eq!(
        bg_view(&lobby.state, &lobby.content, 0).seats[1].tribe,
        Some(super::BgTribe::Human)
    );
}

/// A client is sent its fight's input: the lobby's own seed must not be in it.
#[test]
fn a_fights_seed_is_not_the_lobbys() {
    let mut lobby = Lobby::new("lobby-seed", 4);
    lobby.end();
    let seeds: Vec<&CombatInput> = lobby.state.fights.iter().map(|fight| &fight.input).collect();
    assert_eq!(seeds.len(), 2);
    assert!(seeds.iter().all(|input| !input.seed.contains("lobby-seed")));
    assert_ne!(seeds[0].seed, seeds[1].seed);
}
