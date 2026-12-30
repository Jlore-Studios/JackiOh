//! BG2 and BG10: the phases, the clock's numbers, pairing, damage, places, and what a view leaves out.

use std::collections::BTreeSet;

use jackioh_engine::wire::{PlayerId, Winner};

use super::combat::{CombatInput, Warband, WarbandUnit};
use super::rules::{Stream, Table};
use super::testing::{Lobby, SALT, STRONG, botted, entry, setup};
use super::{
    BgAction, BgDamageParts, BgEffect, BgEntry, BgFightView, BgFile, BgFilter, BgFoe, BgHeld, BgHeroLeft,
    BgOutcome, BgPace, BgPair, BgPhase, BgResult, BgRule, BgSelect, BgSetup, BgStep, BgTrigger, BgWatchTurn,
    BgWho, bg_all_ready, bg_content, bg_create, bg_fold, bg_shop_seconds, bg_step, bg_view, bg_watched,
};
use crate::config::{
    BG_ACTIONS_MAX, BG_GOLD_MAX, BG_GOLD_START, BG_GOLD_STEP, BG_HERO_HEALTH, BG_HERO_OPTIONS,
    BG_HERO_SECONDS, BG_RIVAL_RESULTS, BG_ROUNDS_MAX, BG_TOKEN_TIER,
};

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
    let act =
        |state: &super::BgState, action| bg_step(state, &content, &entry(1, BgStep::Act { seat: 0, action }));
    assert_eq!(
        act(&state, BgAction::Refresh { round: 0 }).expect_err("no shop yet"),
        "The shop is closed."
    );
    let hero = &state.seats[0].hero_offer[2];
    let picked = act(&state, BgAction::PickHero { id: hero.clone() }).expect("a pick");
    assert_eq!(picked.seats[0].hero.as_ref(), Some(hero));
    assert_eq!(picked.seats[0].armor, content.heroes[hero].armor);
    assert_eq!(
        bg_view(&picked, &content, 1).seats[0].hero,
        None,
        "hidden while others choose"
    );
    for id in [hero.clone(), state.seats[0].hero_offer[0].clone()] {
        assert!(
            act(&picked, BgAction::PickHero { id }).is_err(),
            "one pick, however often it comes"
        );
    }
    assert!(!bg_all_ready(&picked));
    let shop = bg_step(&picked, &content, &entry(2, BgStep::EndPhase)).expect("the first shop");
    assert_eq!(shop.seats[1].hero.as_ref(), Some(&shop.seats[1].hero_offer[0]));
    assert_eq!((shop.phase, shop.round), (BgPhase::Shop, 1));
}

#[test]
fn bg2_gold_grows_a_round_and_is_not_kept() {
    let mut lobby = Lobby::new("gold", 2);
    for round in 1..=12 {
        assert_eq!(lobby.state.round, round);
        assert_eq!(
            lobby.seat(0).gold,
            (BG_GOLD_START + BG_GOLD_STEP * (round - 1)).min(BG_GOLD_MAX)
        );
        lobby.next_shop();
    }
}

/// The owner's numbers (#9969).
#[test]
fn bg2_gold_starts_at_3_and_is_10_from_round_8() {
    let mut lobby = Lobby::new("gold", 2);
    for gold in [3, 4, 5, 6, 7, 8, 9, 10, 10, 10] {
        assert_eq!(lobby.seat(0).gold, gold, "round {}", lobby.state.round);
        lobby.next_shop();
    }
}

#[test]
fn bg2_the_shops_clock_by_round() {
    let seconds: Vec<i32> = (1..=10)
        .map(|round| bg_shop_seconds(round, BgPace::Normal))
        .collect();
    assert_eq!(seconds, [35, 40, 60, 50, 55, 75, 65, 70, 90, 75]);
}

#[test]
fn r9258001_pace_scales_the_shop_alone() {
    let at = |pace| -> Vec<i32> { [1, 3, 10].map(|round| bg_shop_seconds(round, pace)).into() };
    assert_eq!(at(BgPace::Slow), [52, 90, 112]);
    assert_eq!(at(BgPace::Fast), [21, 36, 45]);

    let content = botted("pace", 2).content;
    let mut lobby = setup("pace", 2);
    lobby.pace = BgPace::Slow;
    let heroes = bg_create(&lobby, &content).expect("a lobby");
    assert_eq!(bg_view(&heroes, &content, 0).seconds, BG_HERO_SECONDS);
    let shop = bg_step(&heroes, &content, &entry(1, BgStep::EndPhase)).expect("the first shop");
    assert_eq!(bg_view(&shop, &content, 0).seconds, 52);

    // The setup the browser's own lobby sends names no pace.
    let plain: BgSetup =
        serde_json::from_str(r#"{"seed":"s","seats":[{"name":"A"},{"name":"B"}]}"#).expect("a setup");
    assert_eq!(bg_create(&plain, &content).expect("a lobby").pace, BgPace::Normal);
}

#[test]
fn r9258002_only_a_bot_dealt_as_one_that_says_so_is_marked() {
    let content = botted("marks", 2).content;
    let mut lobby = setup("marks", 4);
    lobby.seats[1].bot = Some(2);
    lobby.seats[2].bot = Some(2);
    lobby.seats[2].says_bot = true;
    lobby.seats[3].says_bot = true;
    let dealt = bg_create(&lobby, &content).expect("a lobby");
    let taken = BgStep::Seat {
        seat: 0,
        bot: Some(3),
    };
    let state = bg_step(&dealt, &content, &entry(1, taken)).expect("a bot takes the person's seat");
    let view = bg_view(&state, &content, 0);
    let marks: Vec<bool> = view.seats.iter().map(|seat| seat.bot).collect();
    assert_eq!(marks, [false, false, true, false]);
    let sent = serde_json::to_value(&view).expect("json");
    for seat in [0, 1, 3] {
        assert!(sent["seats"][seat].get("bot").is_none(), "{sent}");
    }
}

#[test]
fn bg2_a_ready_player_takes_it_back_by_acting() {
    let mut lobby = Lobby::new("ready", 2);
    lobby.act(0, lobby.ready());
    assert!(lobby.seat(0).ready && !bg_all_ready(&lobby.state));
    lobby.act(0, BgAction::Freeze { on: true });
    assert!(!lobby.seat(0).ready);
    lobby.act(0, lobby.ready());
    lobby.act(1, lobby.ready());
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
fn r9264001_a_starship_left_standing_counts_as_its_owners_tavern_tier() {
    let mut lobby = Lobby::new("ship", 6);
    let BgPair { a, .. } = lobby.state.pairs[0];
    lobby.seat_mut(a).tier = 3;
    // The hero who starts a combat with a Starship; nobody is there to stop it.
    lobby.seat_mut(a).hero = Some("bg-hero-xxfreshjack".into());
    lobby.end();
    let parts = lobby.state.fights[0].parts.clone().expect("a won fight");
    assert_eq!((parts.tier, parts.survivors), (3, vec![3]));
}

#[test]
fn r9261001_the_damage_is_its_parts_up_to_the_cap() {
    // Capped, with Armor that takes some of it; the tie beside it has no parts.
    let mut lobby = Lobby::new("parts", 6);
    let BgPair { a, b, .. } = lobby.state.pairs[0];
    lobby.seat_mut(a).tier = 2;
    lobby.seat_mut(b).armor = 2;
    lobby.field_strong(a);
    lobby.end();
    let fight = lobby.state.fights[0].clone();
    let left = BgHeroLeft {
        armor: 0,
        health: BG_HERO_HEALTH - 3,
    };
    let parts = BgDamageParts {
        tier: 2,
        survivors: vec![6, 6, 6, 5, 5],
        cap: Some(5),
        left: Some(left),
    };
    assert_eq!((fight.damage, fight.parts.as_ref()), (5, Some(&parts)));
    for (seat, side) in [(a, PlayerId::P1), (b, PlayerId::P2)] {
        let seen = BgFightView::of(&lobby.state, seat).expect("its fight");
        assert_eq!(
            (seen.side, seen.damage, seen.parts),
            (side, 5, Some(parts.clone()))
        );
    }
    assert_eq!(
        (lobby.state.fights[1].damage, &lobby.state.fights[1].parts),
        (0, &None)
    );
    lobby.end();
    assert_eq!(
        BgHeroLeft {
            armor: lobby.seat(b).armor,
            health: lobby.seat(b).health
        },
        left,
        "what lands is what was shown"
    );

    // No cap with four alive, and a survivor of no entry counts as a token does.
    let mut lobby = Lobby::new("parts-uncapped", 4);
    let BgPair { a, .. } = lobby.state.pairs[0];
    lobby.field(a, STRONG[0], 1);
    lobby.with(|table| {
        for own in &mut table.state.seats {
            own.fielded = Some(super::BgFielded {
                tier: own.tier,
                ..Default::default()
            });
        }
        let fielded = table.field(a);
        let own = table.seat_mut(a);
        own.fielded = Some(fielded);
        let units = &mut own.fielded.as_mut().expect("just set").warband.units;
        units.push(WarbandUnit {
            card: "core-008".into(),
            lane: 2,
            ..WarbandUnit::default()
        });
        table.state.fights = table.fight();
    });
    assert_eq!(lobby.content.unit_of_def("core-008"), None, "a Unit of no entry");
    let fight = &lobby.state.fights[0];
    let parts = fight.parts.as_ref().expect("a win");
    assert_eq!(
        (parts.tier, &parts.survivors, parts.cap),
        (1, &vec![6, BG_TOKEN_TIER], None)
    );
    assert_eq!(fight.damage, 1 + 6 + BG_TOKEN_TIER);
}

#[test]
fn r9261001_a_beaten_ghost_is_left_with_nothing_said() {
    let mut lobby = Lobby::new("ghost", 3);
    lobby.act(0, BgAction::Concede);
    for seat in [1, 2] {
        lobby.field(seat, STRONG[0], 1);
    }
    lobby.end();
    let fight = lobby
        .state
        .fights
        .iter()
        .find(|fight| fight.pair.b == 0)
        .expect("one meets the ghost");
    let parts = fight.parts.as_ref().expect("a win over an empty board");
    assert_eq!((fight.damage, parts.left), (1 + 6, None));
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
    let mut before = [a, b].map(|seat| lobby.seat(seat).board.clone());
    lobby.end();
    let fight = &lobby.state.fights[0];
    assert_eq!((fight.fell[0].clone(), fight.deaths), (vec![2], [1, 0]));
    for lane in &fight.attacked[1] {
        before[1][*lane as usize - 1]
            .as_mut()
            .expect("it attacked")
            .attacked = true;
    }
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

/// A ghost fight is not meeting its player (SPEC §18.9): a seat whose only history against B is fighting B's
/// ghost copy still owes B a real meeting, so B stays due as its ghost template.
#[test]
fn r9249006_ghost_template_ignores_ghost_fights() {
    let mut lobby = Lobby::new("ghost-template", 5);
    // What round 1's combats append to each seat: its real foe, or for the seat meeting a copy, that ghost.
    // (The template lends its warband and fights its own normal bout too.)
    let mut coming = [(0, false); 5];
    for pair in &lobby.state.pairs {
        if pair.ghost {
            coming[pair.a] = (pair.b, true);
        } else {
            coming[pair.a] = (pair.b, false);
            coming[pair.b] = (pair.a, false);
        }
    }
    let real = |other: usize| BgResult {
        foe: BgFoe {
            seat: other,
            ghost: false,
        },
        ..BgResult::default()
    };
    let ghosted = |other: usize| BgResult {
        foe: BgFoe {
            seat: other,
            ghost: true,
        },
        ..BgResult::default()
    };
    // Bury B behind a ghost fight: real meetings with everyone else, plus a ghost of B. Under the old
    // predicate the ghost counts and an earlier real meeting stays due instead; under the fix B is the only
    // unmet seat either way, so no draw is left to the seed.
    let mut template_of = [0; 5];
    for seat in 0..5 {
        let (foe, ghost) = coming[seat];
        let rest: Vec<usize> = (0..5).filter(|other| *other != seat && *other != foe).collect();
        template_of[seat] = rest[0];
        let mut planted = vec![real(rest[1]), real(rest[2]), ghosted(rest[0])];
        if ghost {
            planted.insert(2, real(foe));
        }
        lobby.seat_mut(seat).results = planted;
    }
    lobby.next_shop();
    let ghosts: Vec<BgPair> = lobby
        .state
        .pairs
        .iter()
        .filter(|pair| pair.ghost)
        .copied()
        .collect();
    assert_eq!(ghosts.len(), 1);
    assert_eq!(ghosts[0].b, template_of[ghosts[0].a]);
}

/// BG10's window: how many of its last opponents a seat is kept from with `alive` left.
fn rematch_window(alive: usize) -> usize {
    match alive {
        0..=2 => 0,
        3 => 1,
        4 => 2,
        _ => 3,
    }
}

/// Whether `seat` may be drawn against `foe`, or against the ghost for `None`: not one of its last opponents, and no
/// ghost twice running. A ghost is a warband's copy, so to fight one is not to have met its player.
fn is_fresh(lobby: &Lobby, window: usize, seat: usize, foe: Option<usize>) -> bool {
    let past = &lobby.seat(seat).results;
    match foe {
        None => past.last().is_none_or(|result| !result.foe.ghost),
        Some(foe) => past[past.len().saturating_sub(window)..]
            .iter()
            .all(|result| result.foe.ghost || result.foe.seat != foe),
    }
}

/// Whether any pairing of the seats alive is fresh throughout, the ghost making them even. It asks every set of them,
/// the smaller first, and shares nothing with the search the draw does, which it is there to check.
fn a_fresh_pairing_exists(lobby: &Lobby) -> bool {
    let mut sides: Vec<Option<usize>> = (0..lobby.state.seats.len())
        .filter(|seat| lobby.seat(*seat).alive())
        .map(Some)
        .collect();
    let window = rematch_window(sides.len());
    if sides.len() % 2 == 1 {
        sides.push(None);
    }
    let mut paired = vec![false; 1 << sides.len()];
    paired[0] = true;
    for set in 1..paired.len() {
        paired[set] = (0..sides.len()).any(|a| {
            (a + 1..sides.len()).any(|b| {
                let pair = 1 << a | 1 << b;
                set & pair == pair
                    && paired[set ^ pair]
                    && sides[a].is_some_and(|seat| is_fresh(lobby, window, seat, sides[b]))
            })
        });
    }
    paired[paired.len() - 1]
}

/// Holds the round's pairs to BG10's "while that is possible", and says whether it was.
fn assert_fresh_if_possible(lobby: &Lobby) -> bool {
    let window = rematch_window(lobby.state.seats.iter().filter(|own| own.alive()).count());
    let possible = a_fresh_pairing_exists(lobby);
    let fresh = lobby
        .state
        .pairs
        .iter()
        .all(|pair| is_fresh(lobby, window, pair.a, (!pair.ghost).then_some(pair.b)));
    assert_eq!(
        fresh, possible,
        "round {}: {:?}",
        lobby.state.round, lobby.state.pairs
    );
    possible
}

#[test]
fn r9249006_no_rematch_is_drawn_while_a_pairing_without_one_exists() {
    let mut rounds = 0;
    for game in 0..16 {
        let mut lobby = botted(&format!("fresh-{game}"), 5 + game % 4);
        let mut drawn = 0;
        while lobby.bot_step() {
            let round = lobby.state.round;
            let out = lobby.state.seats.iter().any(|own| !own.alive());
            if lobby.state.phase == BgPhase::Shop && round > drawn && out {
                drawn = round;
                assert_fresh_if_possible(&lobby);
                rounds += 1;
            }
        }
    }
    assert!(rounds > 50, "only {rounds} rounds with somebody out");
}

/// Some rematch is forced now and then (six alive whose last three rounds leave two threes). Then it is not the last
/// round's opponent, and it stays rare.
#[test]
fn r9249006_a_past_opponent_and_a_ghost_are_avoided_while_they_can_be() {
    let (mut pairs, mut again, mut forced) = (0, 0, 0);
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
                let window = rematch_window(alive);
                forced += usize::from(!assert_fresh_if_possible(&lobby));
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
        forced > 0,
        "no rematch was ever forced, so nothing shows it is told apart"
    );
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
    assert_eq!(lobby.refused(0, lobby.ready()), "You are out of this game.");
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
        bg_step(&lobby.state, &lobby.content, &entry(0, BgStep::EndPhase)).expect_err("over"),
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
    for bot in [0, 6] {
        let step = BgStep::Seat {
            seat: 0,
            bot: Some(bot),
        };
        assert_eq!(
            bg_step(&lobby.state, &lobby.content, &entry(0, step)).expect_err("no such strength"),
            format!("There is no bot strength {bot}.")
        );
        let mut setup = setup("strengths", 2);
        setup.seats[1].bot = Some(bot);
        assert!(bg_create(&setup, &lobby.content).is_err());
    }
    // R9256001: what a bot was ready for, its person is not.
    lobby.state.seats[0].ready = true;
    lobby.step(&BgStep::Seat { seat: 0, bot: None });
    assert!(!lobby.seat(0).ready);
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
        steps.push(entry(steps.len(), BgStep::EndPhase));
        state = bg_step(&state, &content, &steps[steps.len() - 1]).expect("an end");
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
            entry(0, BgStep::EndPhase),
            entry(
                1,
                BgStep::Act {
                    seat: 0,
                    action: BgAction::Freeze { on: true },
                },
            ),
        ],
    };
    let state = bg_fold(&file, &content).expect("a fold");
    let text = serde_json::to_string(&state).expect("json");
    assert_eq!(
        serde_json::from_str::<super::BgState>(&text).expect("a state"),
        state
    );
    file.steps.push(entry(
        2,
        BgStep::Act {
            seat: 7,
            action: BgAction::Concede,
        },
    ));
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
        let options = vec![table.take(1, planted[4])];
        table.seat_mut(1).finds = vec![super::BgFind {
            options,
            ..super::BgFind::default()
        }];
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
    for hidden in ["77", "pool", "seed", "augmentTiers", "bot"] {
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

#[test]
fn r9261002_a_final_warband_is_shown_only_once_the_lobby_is_over() {
    let mut lobby = Lobby::new("finish", 3);
    lobby.field_strong(1);
    lobby.seat_mut(1).tier = 3;
    let set = lobby.give(1, "bg-tyrants-monocle");
    lobby.play(1, set, 1, None);
    let grown = lobby.seat_mut(1).board[0].as_mut().expect("the first of them");
    (grown.attack, grown.health) = (3, 4);
    grown.keywords = vec![jackioh_engine::wire::Keyword::Taunt];
    lobby.seat_mut(1).board[1].as_mut().expect("the second").radiant = true;
    lobby.seat_mut(1).augments.push(super::BgHeld {
        id: "bg-aug-extra-shelf".into(),
        ..Default::default()
    });
    lobby.act(0, BgAction::Concede);
    let finishes = |lobby: &Lobby, seat| {
        bg_view(&lobby.state, &lobby.content, seat)
            .seats
            .into_iter()
            .map(|seat| seat.finish)
            .collect::<Vec<_>>()
    };
    // One is out already, and its warband is the ghost somebody meets next.
    for _ in 0..2 {
        for seat in 0..3 {
            assert_eq!(finishes(&lobby, seat), [None, None, None]);
        }
        lobby.end();
    }
    lobby.act(2, BgAction::Concede);
    assert_eq!(lobby.state.phase, BgPhase::Over);
    let shown = finishes(&lobby, 2);
    assert_eq!(shown, finishes(&lobby, 1), "everyone sees the same");
    let winner = shown[1].as_ref().expect("the game is over");
    let units: Vec<&str> = winner.units.iter().map(|unit| unit.id.as_str()).collect();
    assert_eq!(units, STRONG);
    let entry = &lobby.content.units[STRONG[0]];
    assert_eq!(
        (winner.units[0].attack, winner.units[0].health),
        (entry.attack + 3, entry.health + 4)
    );
    let radiant = &lobby.content.units[STRONG[1]];
    assert_ne!(radiant.stats(true), radiant.stats(false));
    assert!(winner.units[1].radiant);
    assert_eq!(
        (winner.units[1].attack, winner.units[1].health),
        radiant.stats(true),
        "its Radiant face, with nothing gained"
    );
    assert_eq!(
        winner.units[0].keywords,
        [jackioh_engine::wire::Keyword::Taunt],
        "what it gained, not what its face says"
    );
    assert_eq!(winner.backrow[0].id, "bg-tyrants-monocle");
    assert_eq!(winner.augments, ["bg-aug-extra-shelf"]);
    assert!(shown[0].as_ref().expect("everyone's").units.is_empty());
}

/// A client is sent its fight's input: neither the lobby's seed nor the salt may be in it.
#[test]
fn a_fights_seed_is_not_the_lobbys() {
    let mut lobby = Lobby::new("lobby-seed", 4);
    lobby.end();
    let seeds: Vec<&CombatInput> = lobby.state.fights.iter().map(|fight| &fight.input).collect();
    assert_eq!(seeds.len(), 2);
    for input in &seeds {
        assert!(!input.seed.contains("lobby-seed") && !input.seed.contains(SALT));
    }
    assert_ne!(seeds[0].seed, seeds[1].seed);
}

/// Nothing a player has seen lets them work out what comes next: what an entry draws depends on its salt, no two
/// seats draw from one stream, and no view holds a seed, a salt or a step.
#[test]
fn r9249010_what_a_step_draws_depends_on_its_salt_and_is_its_seats_alone() {
    let salted = |salt: &str, step| BgEntry {
        salt: salt.into(),
        step,
    };
    let mut lobby = Lobby::new("salted", 8);
    lobby.seat_mut(0).tier = 4;
    let refresh = BgStep::Act {
        seat: 0,
        action: lobby.refresh(),
    };
    let after =
        |salt: &str| bg_step(&lobby.state, &lobby.content, &salted(salt, refresh.clone())).expect("a shop");
    let (one, same, other) = (after("one"), after("one"), after("other"));
    assert_eq!(one, same);
    assert_ne!(one.seats[0].shop, other.seats[0].shop);
    for seat in 1..8 {
        assert_eq!(one.seats[seat], other.seats[seat], "seat {seat}");
    }

    // Eight shops dealt in one step: alone in the lobby each seat would still have its own draws.
    let first = |table: &mut Table<'_>, stream| table.rng(stream).int(1_000_000_000);
    let mut table = Table::new(&lobby.state, &lobby.content, 9, "one");
    let mut drawn: BTreeSet<i32> = (0..8).map(|seat| first(&mut table, Stream::Seat(seat))).collect();
    drawn.extend((0..4).map(|fight| first(&mut table, Stream::Fight(fight))));
    drawn.insert(first(&mut table, Stream::Pairs));
    drawn.insert(first(&mut table, Stream::Places));
    assert_eq!(drawn.len(), 14);
    assert!(
        !drawn.contains(&first(&mut table, Stream::Seat(0))),
        "a stream goes on within its step"
    );
    for (steps, salt) in [(10, "one"), (9, "other")] {
        let mut table = Table::new(&lobby.state, &lobby.content, steps, salt);
        assert!(!drawn.contains(&first(&mut table, Stream::Seat(0))));
    }

    // Whole games: the log folds to the same lobby, and no view of it shows what it was drawn from.
    let mut lobby = botted("planted-seed", 3);
    while lobby.state.round < 4 {
        for seat in 0..3 {
            let view = serde_json::to_string(&bg_view(&lobby.state, &lobby.content, seat)).expect("json");
            for hidden in ["\"seed\"", "\"salt\"", "\"steps\"", "planted-seed", SALT] {
                assert!(!view.contains(hidden), "{hidden} leaks");
            }
        }
        lobby.bot_step();
    }
}

#[test]
fn a_seats_card_numbers_do_not_move_with_what_others_are_dealt() {
    let mut lobby = Lobby::new("numbers", 2);
    let before = lobby.seat(0).next_uid;
    lobby.seat_mut(1).gold = 50;
    for _ in 0..5 {
        lobby.act(1, lobby.refresh());
    }
    assert!(lobby.seat(1).next_uid > before);
    assert_eq!(lobby.seat(0).next_uid, before);
    lobby.act(0, lobby.refresh());
    let first = lobby.seat(0).shop.units[0].uid;
    assert_eq!(first, before + 1);
}

/// An action names what it acts on, so one that arrives late or twice is refused.
#[test]
fn an_action_that_comes_late_or_twice_is_refused() {
    let mut lobby = Lobby::new("late", 2);
    lobby.seat_mut(0).gold = 50;
    let (ready, refresh, tier_up) = (lobby.ready(), lobby.refresh(), lobby.tier_up(0));
    lobby.act(0, tier_up.clone());
    assert_eq!(lobby.refused(0, tier_up), "Your next tier is 3.");
    lobby.act(0, BgAction::Freeze { on: true });
    lobby.act(0, BgAction::Freeze { on: true });
    assert!(lobby.seat(0).shop.frozen, "twice is still on");
    lobby.act(0, BgAction::Freeze { on: false });
    lobby.end();
    assert_eq!(
        lobby.refused(0, ready.clone()),
        "That came too late: the game has moved on."
    );
    lobby.end();
    for late in [ready, refresh] {
        assert_eq!(
            lobby.refused(0, late),
            "That came too late: the game has moved on."
        );
    }
    assert!(!lobby.seat(0).ready);
    lobby.with(|table| {
        table.seat_mut(0).finds = (0..2)
            .map(|_| super::BgFind {
                options: vec![table.take(0, STRONG[0]), table.take(0, STRONG[1])],
                ..super::BgFind::default()
            })
            .collect();
    });
    let uid = lobby.seat(0).finds[0].options[1].uid;
    lobby.act(0, BgAction::PickFind { uid });
    assert_eq!(
        lobby.refused(0, BgAction::PickFind { uid }),
        "That is not one of the options.",
        "the second find is not the first one's to answer"
    );
}

#[test]
fn a_shop_takes_so_many_actions_and_ready_after_them() {
    let mut lobby = Lobby::new("many", 2);
    lobby.seat_mut(0).counts.actions = BG_ACTIONS_MAX - 1;
    lobby.act(0, BgAction::Freeze { on: true });
    assert_eq!(
        lobby.refused(0, BgAction::Freeze { on: false }),
        "You have done all that one shop has time for."
    );
    lobby.act(0, lobby.ready());
    assert!(lobby.seat(0).ready);
    lobby.next_shop();
    lobby.act(0, BgAction::Freeze { on: true });
}

/// The phase always ends: content the engine refuses costs its round, never the lobby.
#[test]
fn a_warband_the_engine_refuses_is_a_tie_and_the_round_goes_on() {
    let mut lobby = Lobby::new("refused", 4);
    let BgPair { a, b, .. } = lobby.state.pairs[0];
    let BgPair { a: other, .. } = lobby.state.pairs[1];
    lobby.field(a, STRONG[0], 1);
    lobby.field(b, STRONG[1], 1);
    lobby.field(other, STRONG[2], 1);
    lobby.content.units.get_mut(STRONG[0]).expect("a Unit").def = "no-such-card".into();
    lobby.end();
    assert_eq!(lobby.state.phase, BgPhase::Combat);
    let fight = &lobby.state.fights[0];
    assert!(fight.refused.is_some());
    assert_eq!(
        (fight.result.winner, fight.damage, fight.deaths),
        (Winner::Draw, 0, [0, 0])
    );
    assert_eq!(lobby.state.fights[1].refused, None);
    assert_eq!(lobby.state.fights[1].result.winner, Winner::P1);
    lobby.end();
    assert_eq!((lobby.state.phase, lobby.state.round), (BgPhase::Shop, 2));
    for seat in [a, b] {
        assert_eq!(lobby.seat(seat).results[0].outcome, BgOutcome::Tied);
        assert_eq!(lobby.seat(seat).health, BG_HERO_HEALTH);
    }
}

#[test]
fn an_augment_that_arms_a_trap_with_no_open_slot_is_still_picked() {
    let mut lobby = Lobby::new("armed", 2);
    let id = "bg-aug-extra-shelf".to_string();
    lobby.content.augments.get_mut(&id).expect("an augment").rules = vec![
        serde_json::from_value(serde_json::json!({
            "on": "picked",
            "effects": [{"type": "armTrap"}, {"type": "gold", "n": 2}]
        }))
        .expect("a rule"),
    ];
    let offer = super::BgOffer {
        options: vec![id.clone()],
        swapped: vec![false],
    };
    for seat in 0..2 {
        lobby.seat_mut(seat).offer = Some(offer.clone());
        lobby.with(|table| {
            let slots = super::shop::slots_at(table.seat(seat).tier);
            for at in 0..slots {
                let card = table.take(seat, "bg-tyrants-monocle");
                table.seat_mut(seat).backrow[at] = Some(card);
            }
        });
    }
    let (gold, backrow) = (lobby.seat(0).gold, lobby.seat(0).backrow.clone());
    lobby.act(0, BgAction::PickAugment { id: id.clone() });
    assert_eq!((lobby.seat(0).gold, &lobby.seat(0).backrow), (gold + 2, &backrow));
    assert_eq!(
        lobby.refused(0, BgAction::PickAugment { id: id.clone() }),
        "You have no augment to pick."
    );
    // Left open, it is picked as the shop closes, which goes on.
    lobby.end();
    assert_eq!(lobby.state.phase, BgPhase::Combat);
    assert_eq!(lobby.seat(1).augments[0].id, id);
}

#[test]
fn a_view_holds_every_result_of_its_own_and_the_last_few_of_the_rest() {
    let mut lobby = Lobby::new("results", 3);
    for own in &mut lobby.state.seats {
        own.health = STURDY;
    }
    lobby.reach(6);
    let view = bg_view(&lobby.state, &lobby.content, 1);
    assert_eq!(view.seats[1].results, lobby.seat(1).results);
    assert_eq!(view.seats[1].results.len(), 5);
    for seat in [0, 2] {
        assert_eq!(
            view.seats[seat].results,
            lobby.seat(seat).results[5 - BG_RIVAL_RESULTS..]
        );
    }
}

#[test]
fn r9250000_a_view_says_what_its_player_may_work_out() {
    let mut lobby = Lobby::new("own-side", 2);
    let spell = lobby.with(|table| {
        let card = table.take(0, "bg-fortify");
        table.seat_mut(0).shop.spell = Some(card.clone());
        card.uid
    });
    let own = |lobby: &Lobby| bg_view(&lobby.state, &lobby.content, 0).own;
    let shown = |lobby: &Lobby| own(lobby).shop.spell.expect("a spell").targets;
    assert_eq!(shown(&lobby), Some(Vec::new()), "no Unit to aim it at");
    let unit = lobby.field(0, "bg-sheeople", 1);
    assert_eq!(shown(&lobby), Some(vec![unit]));
    assert_eq!(own(&lobby).actions, 0);
    lobby.act(0, BgAction::Buy { uid: spell });
    assert_eq!(own(&lobby).actions, 1);
    assert_eq!(own(&lobby).hand[0].targets, Some(vec![unit]));
}

#[test]
fn a_seat_knows_the_first_of_its_units_that_fell_until_it_leaves() {
    let mut lobby = Lobby::new("first fallen", 2);
    let BgPair { a, b, .. } = lobby.state.pairs[0];
    let copies = BgRule {
        on: BgTrigger::Lost,
        when: Vec::new(),
        target: None,
        every: None,
        once: None,
        effects: vec![BgEffect::AddCopy {
            to: BgSelect {
                who: BgWho::FirstFallen,
                filter: BgFilter::default(),
                random: None,
            },
        }],
        in_shop: false,
        most: None,
    };
    let sore = lobby.content.augments.get_mut("bg-aug-sore-loser").expect("it");
    sore.rules = vec![copies];
    lobby.seat_mut(a).augments.push(BgHeld {
        id: "bg-aug-sore-loser".into(),
        ..BgHeld::default()
    });
    let units = ["bg-spikey-steven", "bg-felinorsvshumans-084"];
    let fielded = [1, 3].map(|lane| lobby.field(a, units[lane as usize / 2], lane));
    lobby.field_strong(b);
    lobby.seat_mut(a).health = STURDY;
    lobby.end();
    let fell = lobby.state.fights[0].fell[0].clone();
    assert_eq!(fell.len(), 2);
    let first = fell[0] as usize / 2;
    lobby.end();
    assert_eq!(lobby.seat(a).fallen, [fielded[first], fielded[1 - first]]);
    assert!(lobby.seat(b).fallen.is_empty());
    let hand = |lobby: &Lobby| -> Vec<String> {
        let hand = &lobby.seat(a).hand;
        hand.iter().map(|card| card.id.clone()).collect()
    };
    assert_eq!(hand(&lobby), [units[first]]);
    for uid in fielded {
        lobby.act(a, BgAction::Sell { uid });
    }
    lobby.next_shop();
    assert!(lobby.seat(a).fallen.is_empty(), "nobody fell");
    assert_eq!(hand(&lobby).len(), 1);
}

#[test]
fn r9939000_a_cycle_visits_every_living_seat_and_wraps() {
    let mut lobby = Lobby::new("watch", 6);
    for seat in [2, 0, 5] {
        lobby.act(seat, BgAction::Concede);
    }
    let turned = |now, turn| bg_watched(&lobby.state, 2, Some(now), Some(turn)).expect("someone");
    let round = |turn| {
        let mut now = 3;
        [(); 4].map(|()| {
            now = turned(now, turn);
            now
        })
    };
    assert_eq!(
        bg_watched(&lobby.state, 2, None, None),
        Some(3),
        "the next seat first"
    );
    assert_eq!(round(BgWatchTurn::Next), [4, 1, 3, 4]);
    assert_eq!(round(BgWatchTurn::Previous), [1, 4, 3, 1]);
}

#[test]
fn r9939000_a_dead_watched_seat_gives_way_to_a_living_one() {
    let mut lobby = Lobby::new("watch", 4);
    assert_eq!(
        bg_watched(&lobby.state, 0, None, None),
        None,
        "a living seat watches nobody"
    );
    assert_eq!(
        bg_watched(&lobby.state, 0, Some(1), Some(BgWatchTurn::Next)),
        None
    );
    assert_eq!(bg_watched(&lobby.state, 9, None, None), None, "no such seat");
    lobby.act(0, BgAction::Concede);
    assert_eq!(
        bg_watched(&lobby.state, 0, Some(3), None),
        Some(3),
        "kept while it lives"
    );
    lobby.act(3, BgAction::Concede);
    assert_eq!(
        bg_watched(&lobby.state, 0, Some(3), None),
        Some(1),
        "round, past the viewer"
    );
    assert_eq!(
        bg_watched(&lobby.state, 0, Some(3), Some(BgWatchTurn::Previous)),
        Some(2)
    );
    lobby.act(1, BgAction::Concede);
    assert_eq!(lobby.state.phase, BgPhase::Over);
    assert_eq!(bg_watched(&lobby.state, 0, Some(2), None), None);
}
