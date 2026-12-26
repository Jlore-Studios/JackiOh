//! M #81 Deadman's Hand (R8853000; SPEC §8.8 row 81, §2.3, §6.3, R57, R80, R387, R1144, R311, R129, R386, R1175000,
//! R767000, R9180000). Copies: per card in this player's hand in hand order, then this card on the face it
//! was played with, a library copy (`shuffle_into { copyOf }`, R57's riders) at a random position, R80's
//! cap turning the rest away; a copy is not generation (R387). Roll (R1144): played embiggened
//! (`ctx.embiggened`), each copy whose card is not already Radiant rolls `chance` on the match rng once
//! before it goes in, so it goes in on the face it rolled (R311); unembiggened none rolls, and a Radiant
//! card's copy is Radiant without a roll (R129). R9180000: each copy's roll is its own, at this card's net
//! luck (`lucky_on` plus `luck_of`), and counts no Unlucky outcome; the kept scripts roll plain. Draw:
//! `draw` cards after the copies, read through `param` (R386); `script_v0_5_11o` keeps the Radiant-only
//! one-card draw. Hidden (R311): the owner's library list names the copies' faces; the opponent reads a
//! count.

use jackioh_engine::effects::shuffle_into;
use jackioh_engine::prelude::*;

pub const ID: &str = "meditative-081";

const PERCENT: i32 = 100;

/// `base_draws`: whether the base face draws too (the Radiant face always did).
/// `net_luck` off is the plain roll the kept scripts run.
pub(crate) fn deadmans_hand(radiant: bool, base_draws: bool, net_luck: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let odds = f64::from(param(&*ctx, "chance")) / f64::from(PERCENT);
            let lucky = ctx.live_self().map_or(0, |me| lucky_on(&*ctx.state, me)) + luck_of(&*ctx.state, ctx.controller);
            let lucky = if net_luck { lucky } else { 0 };
            // (instance id, definition, whether that card is Radiant), the hand first, then this.
            let mut sources: Vec<(String, String, bool)> = zone_cards(ctx.state, ctx.controller, OffFieldZone::Hand)
                .into_iter()
                .map(|card| (card.id, card.def_id, card.radiant))
                .collect();
            if let Some(this) = ctx.self_.as_ref() {
                sources.push((this.id.clone(), this.def_id.clone(), ctx.radiant));
            }
            let mut effects: Vec<Effect> = Vec::new();
            for (id, def_id, already) in sources {
                let rolls = !already && ctx.embiggened;
                let radiant_copy = already || (rolls && ctx.rng.lucky(lucky, |rng| rng.chance(odds), |a, b| a || b));
                if rolls {
                    let told = ChanceRoll::of(radiant_copy, odds, lucky, "Made Radiant", "Unchanged");
                    effects.push(report_chance(told));
                }
                effects.push(shuffle_into(json_as(json!({
                    "defId": def_id,
                    "count": 1,
                    "radiant": radiant_copy,
                    "copyOf": id,
                }))));
            }
            if radiant || base_draws {
                effects.push(draw(json_as(json!({ "count": param(&*ctx, "draw") }))));
            }
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: deadmans_hand(false, true, true),
        radiant: deadmans_hand(true, true, true),
    }
}

/// R767000: through v0.5.11r only the Radiant face drew, one card.
pub fn script_v0_5_11o() -> CardScripts {
    CardScripts {
        base: deadmans_hand(false, false, false),
        radiant: deadmans_hand(true, false, false),
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, PERCENT, script_v0_5_11o};
    use crate::testing::*;

    const VANILLA: &str = "core-008";
    const FILLER: &str = "core-016";

    /// p1 holds Deadman's Hand and `hand`, with a deck of `deck` fillers.
    fn holding(seed: &str, radiant: bool, hand: Value, deck: usize) -> Scenario {
        let mut cards = vec![json!(card_spec(ID, radiant))];
        cards.extend(hand.as_array().cloned().unwrap_or_default());
        crate::scenario(json!({
            "seed": seed,
            "p1": { "hand": cards, "library": vec![FILLER; deck] },
            "p2": { "hand": [FILLER], "library": [FILLER, FILLER] },
        }))
    }

    fn paid(embiggen: bool) -> Value {
        if embiggen { json!({ "embiggen": true }) } else { json!({}) }
    }

    fn copies(s: &Scenario) -> Vec<CardInstance> {
        collect_events!(s.events(), GameEvent::ShuffledIn { instance_id, .. } => s.card(instance_id.as_str()).clone())
    }

    fn view(s: &Scenario, seat: PlayerId) -> Value {
        crate::js(&s.view(seat))
    }

    mod m81_deadmans_hand {
        use super::*;

        mod base {
            use super::*;

            #[test]
            fn copies_hand_then_itself_hand_kept_and_then_draws_1() {
                let mut s = holding("deadman-copies", false, json!([VANILLA, FILLER]), 3);
                let hand: Vec<String> = s.hand(P1).iter().skip(1).map(|card| card.id.clone()).collect();
                s.play(ID, json!({}));
                let defs: Vec<String> = copies(&s).into_iter().map(|card| card.def_id).collect();
                assert_eq!(defs, vec![VANILLA.to_string(), FILLER.to_string(), ID.to_string()]);
                // The hand is kept and a card drawn after the copies went in.
                let kept: Vec<String> = s.hand(P1).iter().map(|card| card.id.clone()).collect();
                assert_eq!(kept[..hand.len()], hand[..]);
                assert_eq!(kept.len(), hand.len() + 1);
                assert_eq!(s.pile(P1, "library").len(), 5);
                assert_eq!(s.pile(P1, "graveyard").iter().filter(|card| card.def_id == ID).count(), 1);
            }

            #[test]
            fn r1144_the_draw_follows_the_last_copy() {
                let mut s = holding("deadman-order", false, json!([VANILLA]), 2);
                s.play(ID, json!({}));
                let events = s.events();
                let last_copy = events
                    .iter()
                    .rposition(|event| matches!(event, GameEvent::ShuffledIn { .. }))
                    .expect("the copies went in");
                let drawn = events
                    .iter()
                    .position(|event| matches!(event, GameEvent::Drawn { player: P1, .. }))
                    .expect("the card was drawn");
                assert!(last_copy < drawn);
            }

            #[test]
            fn r1144_unpaid_none_rolls() {
                for n in 0..8 {
                    let mut s = holding(&format!("deadman-free-{n}"), false, json!([VANILLA, FILLER, VANILLA]), 3);
                    s.play(ID, json!({}));
                    assert!(copies(&s).iter().all(|card| !card.radiant), "deadman-free-{n}");
                }
            }

            #[test]
            fn r1144_paid_rolls_per_copy_25_percent_and_60_radiant() {
                // Each copy rolls once before it goes in, in hand order then this card's, whose own copy is
                // Radiant with no roll on that face; over these seeds both outcomes occur on each.
                for (radiant, chance) in [(false, 25), (true, 60)] {
                    let mut rolled = Vec::new();
                    for n in 0..16 {
                        let seed = format!("deadman-{n}");
                        let mut s = holding(&seed, radiant, json!([VANILLA, FILLER, VANILLA]), 9);
                        let mut rng = Rng::new(&s.state().seed, s.state().rng_cursor);
                        let mut roll = || rng.chance(f64::from(chance) / f64::from(PERCENT));
                        let rolls = [roll(), roll(), roll(), radiant || roll()];
                        s.play(ID, paid(true));
                        let faces: Vec<bool> = copies(&s).iter().map(|card| card.radiant).collect();
                        assert_eq!(faces, rolls, "{seed}, Radiant {radiant}");
                        rolled.extend_from_slice(&rolls[..3]);
                    }
                    assert!(rolled.contains(&true) && rolled.contains(&false), "Radiant {radiant}");
                }
            }

            #[test]
            fn r1144_radiant_source_copy_radiant() {
                let mut s = holding("deadman-radiant-source", false, json!([card_spec(VANILLA, true), FILLER]), 3);
                s.play(ID, json!({}));
                let faces: Vec<bool> = copies(&s).iter().map(|card| card.radiant).collect();
                assert_eq!(faces, vec![true, false, false]);
            }

            #[test]
            fn chance_reads_through_param() {
                let mut s = holding("deadman-param", false, json!([VANILLA, FILLER]), 3);
                set_param(s.card_mut(ID), "chance", 100);
                s.play(ID, paid(true));
                assert!(copies(&s).iter().all(|card| card.radiant));
            }

            #[test]
            fn r311_owner_lists_faces_opponent_a_count() {
                // The draw takes the top of a deck the copies were shuffled into at random: take a seed whose draw
                // is the dealt Filler, so the two copies are what the deck holds.
                for n in 0..60 {
                    let mut s = holding(&format!("deadman-r311-{n}"), false, json!([card_spec(VANILLA, true)]), 1);
                    s.play(ID, json!({}));
                    if s.hand(P1).last().map(|card| card.def_id.as_str()) != Some(FILLER) {
                        continue;
                    }
                    let mine = view(&s, P1);
                    let list = &mine["you"]["ownLibrary"];
                    assert_eq!(list["unknown"], json!(0));
                    let cards = list["cards"].as_array().expect("the owner's library list has cards");
                    // Copies are fresh cards, so Created (R943); the dealt card is not.
                    let vanilla = json!({ "defId": VANILLA, "radiant": true, "created": true, "count": 1 });
                    let this = json!({ "defId": ID, "radiant": false, "created": true, "count": 1 });
                    assert!(cards.contains(&vanilla));
                    assert!(cards.contains(&this));
                    assert_eq!(cards.len(), 2);
                    let theirs = view(&s, P2);
                    assert!(theirs["opponent"]["ownLibrary"].is_null());
                    assert_eq!(theirs["opponent"]["libraryCount"], json!(2));
                    let shuffled: Vec<Value> = theirs["events"]
                        .as_array()
                        .expect("events")
                        .iter()
                        .filter(|event| event["type"] == "shuffledIn")
                        .cloned()
                        .collect();
                    assert_eq!(shuffled.len(), 2);
                    assert!(shuffled.iter().all(|event| event["defId"] == json!(HIDDEN_ID)));
                    return;
                }
                panic!("no seed drew the dealt Filler");
            }

            #[test]
            fn r80_a_full_deck_turns_the_rest_away() {
                let mut s = holding("deadman-full", false, json!([VANILLA, FILLER]), LIBRARY_CAP as usize - 1);
                s.play(ID, json!({}));
                // The deck was full but for one place: the first copy fits, then the card drawn leaves.
                assert_eq!(s.pile(P1, "library").len() as i32, LIBRARY_CAP - 1);
                assert_eq!(copies(&s).iter().map(|card| card.def_id.clone()).collect::<Vec<String>>(), vec![VANILLA]);
                let refused = s
                    .events()
                    .iter()
                    .filter(|event| event.event_type() == GameEventType::LibraryOverflow)
                    .count();
                assert_eq!(refused, 2);
            }
        }

        mod radiant {
            use super::*;

            #[test]
            fn radiant_paid_then_draws_3_and_its_own_copy_is_radiant() {
                let mut s = holding("deadman-radiant", true, json!([VANILLA, FILLER]), 0);
                s.play(ID, paid(true));
                let copied = copies(&s);
                assert_eq!(copied.len(), 3);
                assert!(copied.iter().any(|card| card.def_id == ID && card.radiant));
                assert_eq!(s.hand(P1).len(), 5);
                assert_eq!(s.pile(P1, "library").len(), 0);
                assert_eq!(s.state().players[P1].fatigue_count, 0);
            }

            #[test]
            fn radiant_unpaid_rolls_nothing_and_copies_this_radiant() {
                let mut s = holding("deadman-radiant-free", true, json!([VANILLA]), 2);
                s.play(ID, json!({}));
                let faces: Vec<bool> = copies(&s).iter().map(|card| card.radiant).collect();
                assert_eq!(faces, vec![false, true]);
                assert_eq!(s.hand(P1).len(), 4, "the hand card and three drawn");
            }
        }

        mod price_and_draw {
            use super::*;

            fn paid_for(s: &Scenario) -> i32 {
                s.events()
                    .iter()
                    .find_map(|event| match event {
                        GameEvent::CardPlayed { cost_paid, .. } => Some(*cost_paid),
                        _ => None,
                    })
                    .expect("the play is announced")
            }

            #[test]
            fn its_embiggened_version_costs_1_and_the_normal_one_nothing() {
                crate::register_all();
                assert_eq!(crate::card_def(ID).cost, CardCost::Embiggen { base: 0, embiggen: 1 });
                for radiant in [false, true] {
                    let mut s = holding("deadman-price", radiant, json!([VANILLA]), 3);
                    s.state_mut().players.p1.mana.current = 0;
                    s.play(ID, json!({}));
                    assert_eq!(paid_for(&s), 0, "radiant {radiant}");

                    let mut s = holding("deadman-price-embiggened", radiant, json!([VANILLA]), 3);
                    s.state_mut().players.p1.mana.current = 1;
                    s.play(ID, paid(true));
                    assert_eq!(paid_for(&s), 1, "radiant {radiant}");
                    assert_eq!(s.state().players.p1.mana.current, 0);
                }
            }

            #[test]
            fn its_embiggened_version_is_refused_without_that_mana() {
                let mut s = holding("deadman-price-short", false, json!([VANILLA]), 3);
                s.state_mut().players.p1.mana.current = 0;
                s.expect_refused(|s| s.play(ID, paid(true)));
            }

            #[test]
            fn r386_the_draw_is_tuned_on_both_faces_one_card_more_from_an_upgrade() {
                for (radiant, draws) in [(false, 1), (true, 3)] {
                    let mut s = holding("deadman-draw", radiant, json!([VANILLA]), 6);
                    assert!(crate::can_upgrade_number(&s, ID, "draw"), "radiant {radiant}");
                    assert_eq!(crate::upgrade_number(&mut s, ID, "draw"), draws + 1, "radiant {radiant}");
                    s.play(ID, json!({}));
                    assert_eq!(s.hand(P1).len(), 1 + draws as usize + 1, "radiant {radiant}");
                }
            }

            /// R767000: through v0.5.11r the Radiant face alone drew, one card, and the Embiggened version cost (2).
            #[test]
            fn r767000_a_game_on_v0_5_11o_draws_on_the_radiant_face_alone_and_one_card() {
                let through_v0_5_11o = |def: &mut CardDef| {
                    def.cost = CardCost::Embiggen { base: 0, embiggen: 2 };
                    for param in def.params.iter_mut().flatten().filter(|param| param.key == "draw") {
                        param.radiant = 1;
                        param.tuned_on = Some(ParamTunedOn::Radiant);
                    }
                };
                for (radiant, hand) in [(false, 1), (true, 2)] {
                    crate::under_kept_as(ID, script_v0_5_11o(), through_v0_5_11o, || {
                        let mut s = holding("deadman-kept", radiant, json!([VANILLA]), 4);
                        s.play(ID, json!({}));
                        assert_eq!(s.hand(P1).len(), hand, "radiant {radiant}");
                    });
                }
            }
        }
    }

    mod r9180000_net_luck {
        use super::*;

        const INITIATE: &str = "vainglorious-105";
        const MECHANIC_BREAK: &str = "vainglorious-080-5";
        const SEED: &str = "meditative-081-net-luck";
        /// p1 holds Deadman's Hand, a plain card and `extra`.
        fn board(radiant: bool, extra: Value) -> Scenario {
            let mut hand = vec![card_spec(ID, radiant), json!(VANILLA)];
            hand.extend(extra.as_array().cloned().unwrap_or_default());
            crate::scenario(json!({
                "seed": SEED,
                "p1": { "hand": hand, "mana": 20, "library": [FILLER, FILLER, FILLER] },
                "p2": { "hand": [FILLER], "library": [FILLER, FILLER] },
            }))
        }

        /// The copies' faces, and the draws their rolls took: the play's less those of the unembiggened
        /// play of the same board, which rolls none.
        fn play_from(set_up: impl Fn() -> Scenario, cursor: u32) -> (Vec<bool>, u32) {
            let play = |embiggen: bool| {
                let mut s = set_up();
                s.state_mut().rng_cursor = cursor;
                s.play(ID, paid(embiggen));
                let faces: Vec<bool> = copies(&s).iter().map(|card| card.radiant).collect();
                (faces, s.state().rng_cursor - cursor)
            };
            let (faces, draws) = play(true);
            (faces, draws - play(false).1)
        }

        /// The first cursor whose rolls, `per` a copy, come out as `hits(copy, roll)` says: two copies at
        /// 25%, on the Radiant face one at 60% (its own copy rolls none).
        fn cursor_rolling(radiant: bool, per: u32, hits: impl Fn(u32, u32) -> bool) -> u32 {
            let (rolling, chance) = if radiant { (1, 0.6) } else { (2, 0.25) };
            cursor_where(SEED, |cursor| {
                let mut rng = Rng::new(SEED, cursor);
                (0..rolling).all(|copy| (0..per).all(|roll| rng.chance(chance) == hits(copy, roll)))
            })
        }

        fn given(radiant: bool, keyword: Keyword) -> impl Fn() -> Scenario {
            move || {
                let mut s = board(radiant, json!([]));
                s.card_mut(ID).granted_keywords.push(keyword.clone());
                s
            }
        }

        fn with_initiate(radiant: bool) -> impl Fn() -> Scenario {
            move || {
                let mut s = board(radiant, json!([INITIATE]));
                s.play(INITIATE, json!({}));
                s
            }
        }

        #[test]
        fn r9180000_given_lucky_keeps_the_better_roll() {
            for (radiant, rolls) in [(false, 6), (true, 3)] {
                let last = cursor_rolling(radiant, 3, |_, roll| roll == 2);
                let rolled = play_from(given(radiant, Keyword::Lucky { n: 2 }), last);
                assert_eq!(rolled, (vec![true, true], rolls), "radiant {radiant}");
            }
        }

        #[test]
        fn r9180000_high_rolling_initiates_lucky_2_rolls_twice_more() {
            for (radiant, rolls) in [(false, 6), (true, 3)] {
                let last = cursor_rolling(radiant, 3, |_, roll| roll == 2);
                assert_eq!(play_from(with_initiate(radiant), last), (vec![true, true], rolls), "radiant {radiant}");
            }
        }

        #[test]
        fn r9180000_unlucky_1_keeps_the_worse_roll() {
            // The first copy hits one of its two rolls; the second hits both, or is Radiant already.
            for (radiant, rolls) in [(false, 4), (true, 2)] {
                let cursor = cursor_rolling(radiant, 2, |copy, roll| copy == 1 || roll == 0);
                let rolled = play_from(given(radiant, Keyword::Unlucky { n: 1 }), cursor);
                assert_eq!(rolled, (vec![false, true], rolls), "radiant {radiant}");
            }
        }

        #[test]
        fn r9180000_infinite_luck_rolls_120_more() {
            for radiant in [false, true] {
                let set_up = || {
                    let mut s = board(radiant, json!([card_spec(MECHANIC_BREAK, true)]));
                    s.play(MECHANIC_BREAK, json!({ "modes": ["Infinite luck"] }));
                    s
                };
                // Mechanic Break adds cards to the hand: each card not Radiant, and no other, rolls 121 times.
                let plain: Vec<bool> = set_up()
                    .hand(P1)
                    .iter()
                    .filter(|card| card.def_id != ID)
                    .map(|card| card.radiant)
                    .chain([radiant])
                    .collect();
                let rolling = u32::try_from(plain.iter().filter(|radiant| !**radiant).count()).expect("few");
                assert!(rolling > 0, "radiant {radiant}");
                let (faces, rolled) = play_from(set_up, 0);
                assert!(faces.iter().all(|face| *face), "radiant {radiant}: {faces:?}");
                assert_eq!(rolled, 121 * rolling, "radiant {radiant}");
            }
        }

        #[test]
        fn r9180000_r767000_with_no_luck_it_plays_as_the_kept_script() {
            crate::register_all();
            let kept = crate::history::deadmans_hand_before_9180;
            for n in 0..24 {
                for radiant in [false, true] {
                    let run = |lucky: i32| {
                        let seed = format!("deadman-kept-9180-{n}");
                        let mut s = holding(&seed, radiant, json!([VANILLA, FILLER]), 3);
                        crate::give_lucky(&mut s, ID, lucky);
                        s.play(ID, paid(true));
                        let faces: Vec<bool> = copies(&s).iter().map(|card| card.radiant).collect();
                        (faces, s.state().rng_cursor)
                    };
                    let live = run(0);
                    assert_eq!(crate::under_kept(ID, kept(), || run(0)), live, "{n} {radiant}");
                    assert_eq!(crate::under_kept(ID, kept(), || run(2)), live, "{n} {radiant} Lucky");
                }
            }
        }
    }
}
