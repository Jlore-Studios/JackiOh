//! M #21 API Key Fishing (SPEC §8.8 row 21, §2.3, §5.2, R12, R97, R153, R155, R386, R805, R1828000, R5700006,
//! R1175000, R767000, R387, R129, R8905000, R9663161). A success gives the opponent's whole hand: the cards become their taker's
//! (E2/E16), the hand cap burns the overflow into the taker's graveyard, and `stolen` is hidden per zone. The
//! `end_of_turn` hook works from the graveyard on the turn the card was played (the return flag) and returns this
//! card itself, as Core #23 does (R9663161); the kept scripts add a fresh copy while this one stays (R805,
//! R1828000). `chance` is rolled at the card's net luck (`lucky_on`,
//! R8905000), Embiggened with Lucky 2 more. Read through `param`.
//! A failed roll is an Unlucky outcome (R8907000).

use jackioh_engine::effects::{add_to_hand, give_from_hand};
use jackioh_engine::prelude::*;

pub const ID: &str = "meditative-021";

const PERCENT: i32 = 100;
const EMBIGGENED_LUCKY: i32 = 2;

/// §5.1 and R68, as Core #23 Reoccurring Dream reads them: at the end of the turn it was played on,
/// the spell returns from the graveyard.
fn returns_this_turn(ctx: &EffectContext<'_>) -> bool {
    let Some(self_) = ctx.live_self() else {
        return false;
    };
    if self_.return_to_hand_at_end_of_turn == Some(true) {
        return true;
    }
    was_played_this_turn(&*ctx.state, self_.controller, self_)
}

/// `adds` is the kept scripts' copy, Radiant or not, `None` returning this card; `paid_chance` and `net_luck`
/// off are the replaced rolls they run.
pub(crate) fn fishing(adds: Option<bool>, paid_chance: bool, net_luck: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            // R129: with no hand to steal, there is nothing to roll for.
            if zone_count(&*ctx.state, opponent_of(ctx.controller), OffFieldZone::Hand) == 0 {
                return vec![];
            }
            let key = if paid_chance && ctx.embiggened { "paidChance" } else { "chance" };
            let mut lucky = if ctx.embiggened && !paid_chance { EMBIGGENED_LUCKY } else { 0 };
            if net_luck {
                lucky += ctx.live_self().map_or(0, |me| lucky_on(&*ctx.state, me));
            }
            let odds = f64::from(param(&*ctx, key)) / f64::from(PERCENT);
            let hit = ctx.rng.lucky(lucky, |rng| rng.chance(odds), |a, b| a || b);
            let rolled = ChanceRoll::of(hit, odds, lucky, "Their whole hand", "Nothing");
            report_hit(rolled, vec![give_from_hand(json_as(json!({ "from": "enemy", "cards": "all" })))])
        })),
        end_of_turn: Some(hook(move |ctx| {
            match adds {
                _ if !returns_this_turn(ctx) => vec![],
                Some(radiant) => vec![add_to_hand(json_as(json!({ "defId": ID, "radiant": radiant })))],
                None => vec![bounce(json_as(json!({ "target": { "of": "self" } })))],
            }
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: fishing(None, false, true),
        radiant: fishing(None, false, true),
    }
}

pub fn script_before_5700() -> CardScripts {
    CardScripts {
        base: fishing(Some(false), true, false),
        radiant: fishing(Some(true), true, false),
    }
}

/// R767000: through v0.4.9 the Radiant face added a base copy; `KEPT_SCRIPTS` keeps it.
pub fn script_v0_4_9() -> CardScripts {
    CardScripts {
        base: fishing(Some(false), true, false),
        radiant: fishing(Some(false), true, false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const FISHING: &str = "meditative-021";
    const TIMMY: &str = "stand-in (1) 3/3 Rush, First Strike R6/6 Charge, First Strike";

    fn radiant_return() -> Scenario {
        scenario(json!({
            "seed": "meditative-021-radiant-return",
            "p1": { "hand": [card_spec(FISHING, true), TIMMY], "field": [TIMMY] },
            "p2": { "hand": [FILLER], "field": [TIMMY] },
        }))
    }

    fn hand_copies(s: &Scenario, def: &str) -> Vec<bool> {
        s.hand(P1).iter().filter(|card| card.def_id == def).map(|card| card.radiant).collect()
    }

    mod meditative_021 {
        use super::*;

        /// The seeds below came from this sweep: the paid roll takes the hand whenever the base roll does.
        #[test]
        fn r5700006_paid_odds_take_every_hand_the_base_odds_take() {
            crate::register_all();
            for n in 0..300 {
                let seed = format!("probe-{n}");
                let mut s = scenario(json!({
                    "seed": seed,
                    "p1": { "hand": [FISHING, TIMMY], "field": [TIMMY] },
                    "p2": { "hand": [FILLER, VANILLA], "field": [TIMMY] },
                }));
                s.play(FISHING, json!({}));
                let base_took = s.hand(P2).is_empty();
                let mut t = scenario(json!({
                    "seed": seed,
                    "p1": { "hand": [FISHING, TIMMY], "mana": 9, "field": [TIMMY] },
                    "p2": { "hand": [FILLER, VANILLA], "field": [TIMMY] },
                }));
                t.play(FISHING, json!({ "embiggen": true }));
                let paid_took = t.hand(P2).is_empty();
                assert!(!base_took || paid_took, "seed {seed}: the base roll took the hand, the paid one did not");
            }
        }

        #[test]
        fn a_success_takes_their_whole_hand() {
            let mut s = scenario(json!({
                // Passes the base 2%.
                "seed": "probe-32",
                "p1": { "hand": [FISHING, TIMMY], "field": [TIMMY] },
                "p2": { "hand": [FILLER, VANILLA], "field": [TIMMY] },
            }));

            s.play(FISHING, json!({}));

            assert!(s.hand(P2).is_empty());
            let taken = def_ids(&s.hand(P1));
            assert!(taken.contains(&FILLER.to_string()));
            assert!(taken.contains(&VANILLA.to_string()));
        }

        #[test]
        fn a_failure_takes_nothing() {
            let mut s = scenario(json!({
                // Fails the base 2%.
                "seed": "probe-0",
                "p1": { "hand": [FISHING, TIMMY], "field": [TIMMY] },
                "p2": { "hand": [FILLER, VANILLA], "field": [TIMMY] },
            }));

            s.play(FISHING, json!({}));

            assert_eq!(s.hand(P2).len(), 2);
            assert_eq!(s.hand(P1).len(), 1);
        }

        fn fished(seed: &str, cursor: u32, radiant: bool, embiggen: bool) -> (bool, u32) {
            let mut s = scenario(json!({
                "seed": seed,
                "p1": { "hand": [card_spec(FISHING, radiant), TIMMY], "mana": 9, "field": [TIMMY] },
                "p2": { "hand": [FILLER, VANILLA], "field": [TIMMY] },
            }));
            s.state_mut().rng_cursor = cursor;
            s.play(FISHING, json!({ "embiggen": embiggen }));
            (s.hand(P2).is_empty(), s.state().rng_cursor - cursor)
        }

        fn with_paid_chance(def: &mut CardDef) {
            let paid = json!({ "key": "paidChance", "base": 5, "radiant": 10, "better": "up", "step": 2, "min": 1, "max": 100 });
            def.params.get_or_insert_with(Vec::new).push(json_as(paid));
        }

        #[test]
        fn r5700006_embiggened_it_rolls_its_chance_with_lucky_2_keeping_a_success() {
            const SEED: &str = "meditative-021-lucky";
            assert!(crate::card_def(FISHING).params.iter().flatten().all(|param| param.key != "paidChance"));
            for (radiant, chance) in [(false, 0.02), (true, 0.04)] {
                let third_only = cursor_where(SEED, |cursor| {
                    let mut rng = Rng::new(SEED, cursor);
                    !rng.chance(chance) && !rng.chance(chance) && rng.chance(chance)
                });
                assert_eq!(fished(SEED, third_only, radiant, false), (false, 1));
                assert_eq!(fished(SEED, third_only, radiant, true), (true, 3));
                let none = cursor_where(SEED, |cursor| {
                    let mut rng = Rng::new(SEED, cursor);
                    (0..3).all(|_| !rng.chance(chance))
                });
                assert_eq!(fished(SEED, none, radiant, true), (false, 3));
            }
        }

        #[test]
        fn r5700006_r767000_the_kept_script_rolls_the_old_paid_chance_once() {
            crate::register_all();
            // Fails the base 2%, passes the paid 5%: one roll, two prices.
            crate::under_kept_as(FISHING, script_before_5700(), with_paid_chance, || {
                let mut s = scenario(json!({
                    "seed": "probe-5",
                    "p1": { "hand": [FISHING, TIMMY], "mana": 9, "field": [TIMMY] },
                    "p2": { "hand": [FILLER, VANILLA], "field": [TIMMY] },
                }));
                let cursor = s.state().rng_cursor;
                s.play(FISHING, json!({ "embiggen": true }));
                assert!(s.hand(P2).is_empty());
                assert_eq!(s.state().rng_cursor - cursor, 1);
                s.expect_mana(P1, 8);
            });
        }

        #[test]
        fn r9663161_at_end_of_turn_the_played_card_itself_returns_on_each_face() {
            for radiant in [false, true] {
                let mut s = scenario(json!({
                    "seed": "meditative-021-return",
                    "p1": { "hand": [card_spec(FISHING, radiant), TIMMY], "field": [TIMMY] },
                    "p2": { "hand": [FILLER], "field": [TIMMY] },
                }));
                let played = s.card(FISHING).id.clone();
                s.play(FISHING, json!({}));
                s.expect_in_zone(&played, "graveyard");

                s.end_turn();

                s.expect_in_zone(&played, "hand");
                assert_eq!(hand_copies(&s, FISHING), vec![radiant], "no second one");
            }
        }

        /// R9663161: a Lucky it gained for good (tuning) comes back with it; its price is the printed one again (R766).
        #[test]
        fn r9663161_it_returns_with_its_lucky_for_good_at_its_printed_price() {
            let mut s = scenario(json!({
                "seed": "meditative-021-kept",
                "p1": { "hand": [FISHING, TIMMY], "mana": 9, "field": [TIMMY] },
                "p2": { "hand": [FILLER], "field": [TIMMY] },
            }));
            let played = s.card(FISHING).id.clone();
            let card = s.card_mut(FISHING);
            card.cost_mod = 2;
            card.tuning.get_or_insert_with(Tuning::default).add_keywords = Some(vec![Keyword::Lucky { n: 1 }]);
            s.play(FISHING, json!({}));
            s.expect_mana(P1, 7);
            s.end_turn();
            s.expect_in_zone(&played, "hand");
            let back = s.card(FISHING).clone();
            assert_eq!(lucky_on(s.state(), &back), 1);
            assert_eq!(effective_cost(s.state(), &back, CostOptions::default()), 0);
        }

        #[test]
        fn r9663161_not_on_later_turns() {
            let mut s = scenario(json!({
                "seed": "meditative-021-once",
                "p1": { "hand": [FISHING, TIMMY], "field": [TIMMY] },
                "p2": { "hand": [FILLER], "field": [TIMMY] },
            }));
            s.play(FISHING, json!({}));
            let played = s.card(FISHING).clone();
            s.end_turn();
            // Discarded later, it stays where it is.
            let mut held = played.clone();
            let _ = jackioh_engine::zones::move_to_zone(
                s.state_mut(),
                &mut held,
                OffFieldZone::Graveyard,
                Default::default(),
            );

            s.end_turn();
            s.end_turn();

            s.expect_in_zone(&played.id, "graveyard");
        }

        /// R767000, R9663161: through v0.10.1c a fresh copy joined the hand, Radiant from the Radiant face, and the
        /// played card stayed in the graveyard (R805, R1828000).
        #[test]
        fn r805_r1828000_r767000_through_v0_10_1c_it_adds_a_copy_of_its_face_and_stays() {
            crate::register_all();
            jackioh_engine::with_shipped(crate::catalog_at("v0.10.1c"), || {
                for radiant in [false, true] {
                    let mut s = scenario(json!({
                        "seed": "meditative-021-return",
                        "p1": { "hand": [card_spec(FISHING, radiant), TIMMY], "field": [TIMMY] },
                        "p2": { "hand": [FILLER], "field": [TIMMY] },
                    }));
                    let played = s.card(FISHING).id.clone();
                    s.play(FISHING, json!({}));
                    s.end_turn();
                    assert_eq!(hand_copies(&s, FISHING), vec![radiant]);
                    assert!(s.hand(P1).iter().all(|card| card.id != played));
                    s.expect_in_zone(&played, "graveyard");
                }
            });
        }

        /// R1828000: Radiant rolls 4% (5% through v0.4.9); the kept script (R5700006) rolls 10% Embiggened (12%
        /// through v0.4.9). Each roll is pinned to a cursor, band `[lo, hi)`.
        #[test]
        fn r1828000_r5700006_the_radiant_face_rolls_4_and_10_embiggened_under_the_kept_script() {
            const SEED: &str = "meditative-021-radiant-odds";
            let band = |lo: f64, hi: f64| {
                cursor_where(SEED, |cursor| {
                    Rng::new(SEED, cursor).chance(hi) && !Rng::new(SEED, cursor).chance(lo)
                })
            };
            let takes = |cursor: u32, embiggen: bool| {
                let mut s = scenario(json!({
                    "seed": SEED,
                    "p1": { "hand": [card_spec(FISHING, true), TIMMY], "mana": 9, "field": [TIMMY] },
                    "p2": { "hand": [FILLER, VANILLA], "field": [TIMMY] },
                }));
                s.state_mut().rng_cursor = cursor;
                s.play(FISHING, json!({ "embiggen": embiggen }));
                s.hand(P2).is_empty()
            };
            assert!(takes(band(0.0, 0.04), false));
            assert!(!takes(band(0.04, 0.05), false), "v0.4.9's 5% is gone");
            crate::under_kept_as(FISHING, script_before_5700(), with_paid_chance, || {
                assert!(takes(band(0.05, 0.10), true));
                assert!(!takes(band(0.10, 0.12), true), "v0.4.9's 12% is gone");
            });
        }

        #[test]
        fn r767000_r1828000_a_game_on_v0_4_9_folds_under_the_kept_script_the_radiant_face_adds_a_base_copy() {
            crate::register_all();
            jackioh_engine::with_shipped(crate::catalog_at("v0.4.9"), || {
                let mut s = radiant_return();
                s.play(FISHING, json!({}));
                s.end_turn();

                assert_eq!(hand_copies(&s, FISHING), vec![false]);
            });
        }

        const FOOT: &str = "vainglorious-019";
        const INITIATE: &str = "vainglorious-105";
        const MECHANIC_BREAK: &str = "vainglorious-080-5";
        const LUCK_SEED: &str = "meditative-021-net-luck";

        fn cursor_hitting(chance: f64, rolls: u32, hits: impl Fn(u32) -> bool) -> u32 {
            cursor_where(LUCK_SEED, |cursor| {
                let mut rng = Rng::new(LUCK_SEED, cursor);
                (0..rolls).all(|roll| rng.chance(chance) == hits(roll))
            })
        }

        fn luck_board(radiant: bool, extra: Value, backrow: Value) -> Scenario {
            let mut hand = vec![card_spec(FISHING, radiant), json!(TIMMY)];
            hand.extend(extra.as_array().cloned().unwrap_or_default());
            scenario(json!({
                "seed": LUCK_SEED,
                "p1": { "hand": hand, "mana": 20, "backrow": backrow, "field": [TIMMY] },
                "p2": { "hand": [FILLER, VANILLA], "field": [TIMMY] },
            }))
        }

        /// Whether it took their hand, and the draws.
        fn fish_from(s: &mut Scenario, cursor: u32, embiggen: bool) -> (bool, u32) {
            s.state_mut().rng_cursor = cursor;
            s.play(FISHING, json!({ "embiggen": embiggen }));
            (s.hand(P2).is_empty(), s.state().rng_cursor - cursor)
        }

        #[test]
        fn r8905000_after_mechanic_breaks_luck_option_it_rolls_61_times() {
            // The first 30 rolls miss and a later one hits.
            let late = cursor_where(LUCK_SEED, |cursor| {
                let mut rng = Rng::new(LUCK_SEED, cursor);
                (0..30).all(|_| !rng.chance(0.02)) && (30..61).any(|_| rng.chance(0.02))
            });
            let mut s = scenario(json!({
                "seed": LUCK_SEED,
                "p1": { "hand": [card_spec(MECHANIC_BREAK, true), TIMMY], "mana": 20, "field": [TIMMY] },
                "p2": { "hand": [FILLER, VANILLA], "field": [TIMMY] },
            }));
            s.play(MECHANIC_BREAK, json!({ "modes": ["Infinite luck"] }));

            assert_eq!(fish_from(&mut s, late, false), (true, 61));
        }

        #[test]
        fn r8905000_each_use_of_minions_foot_rolls_once_more_and_embiggened_adds_2() {
            for uses in 1..=3_u32 {
                for embiggen in [false, true] {
                    let rolls = 1 + uses + if embiggen { 2 } else { 0 };
                    // Only the last roll hits.
                    let last = cursor_hitting(0.02, rolls, |roll| roll + 1 == rolls);
                    let mut s = luck_board(false, json!([]), json!([{ "def": FOOT, "faceUp": true }]));
                    for _ in 0..uses {
                        s.activate(FOOT, json!({}));
                    }
                    assert_eq!(fish_from(&mut s, last, embiggen), (true, rolls), "{uses} uses, {embiggen}");
                }
            }
        }

        #[test]
        fn r8905000_high_rolling_initiates_lucky_2_rolls_twice_more_and_keeps_a_success() {
            for (radiant, chance) in [(false, 0.02), (true, 0.04)] {
                for (embiggen, rolls) in [(false, 3), (true, 5)] {
                    let last = cursor_hitting(chance, rolls, |roll| roll + 1 == rolls);
                    let none = cursor_hitting(chance, rolls, |_| false);
                    for (cursor, takes) in [(last, true), (none, false)] {
                        let mut s = luck_board(radiant, json!([INITIATE]), json!([]));
                        s.play(INITIATE, json!({}));
                        assert_eq!(fish_from(&mut s, cursor, embiggen), (takes, rolls), "{radiant} {embiggen}");
                    }
                }
            }
        }

        #[test]
        fn r8905000_unlucky_1_rolls_twice_and_both_must_hit() {
            let unlucky = |radiant: bool| {
                let mut s = luck_board(radiant, json!([]), json!([]));
                s.card_mut(FISHING).granted_keywords.push(Keyword::Unlucky { n: 1 });
                s
            };
            for (radiant, chance) in [(false, 0.02), (true, 0.04)] {
                let first_only = cursor_hitting(chance, 2, |roll| roll == 0);
                assert_eq!(fish_from(&mut unlucky(radiant), first_only, false), (false, 2), "{radiant}");
                // Embiggened, the Lucky 2 nets Lucky 1: two rolls, a success kept.
                let second_only = cursor_hitting(chance, 2, |roll| roll == 1);
                assert_eq!(fish_from(&mut unlucky(radiant), second_only, true), (true, 2), "{radiant}");
            }
            let both = cursor_hitting(0.04, 2, |_| true);
            assert_eq!(fish_from(&mut unlucky(true), both, false), (true, 2));
        }

        #[test]
        fn r8905000_r767000_the_kept_script_ignores_given_lucky() {
            crate::register_all();
            crate::under_kept(FISHING, crate::history::api_key_fishing_before_8905(), || {
                for (embiggen, draws) in [(false, 1), (true, 3)] {
                    let none = cursor_hitting(0.02, 3, |_| false);
                    let mut s = luck_board(false, json!([INITIATE]), json!([]));
                    s.play(INITIATE, json!({}));
                    crate::give_lucky(&mut s, FISHING, 2);
                    assert_eq!(fish_from(&mut s, none, embiggen), (false, draws), "{embiggen}");
                }
            });
        }

        #[test]
        fn r805_an_empty_hand_rolls_nothing() {
            let mut s = scenario(json!({
                "seed": "meditative-021-empty",
                "p1": { "hand": [FISHING, TIMMY], "field": [TIMMY] },
                "p2": { "hand": [], "field": [TIMMY] },
            }));
            let cursor = s.state().rng_cursor;

            s.play(FISHING, json!({}));

            assert_eq!(s.state().rng_cursor, cursor);
            assert_eq!(s.hand(P1).len(), 1);
        }
    }
}
