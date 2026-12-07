//! M #21 API Key Fishing (SPEC §8.8 row 21, §2.3, §5.2, R12, R97, R153, R155, R386, R805, R1828000, R5700006).
//! A success gives the opponent's whole hand: the cards become their taker's (E2/E16), the hand cap
//! burns the overflow into the taker's graveyard, and `stolen` is hidden per zone. The `end_of_turn`
//! hook works from the graveyard on the turn the card was played (the return flag) and adds a fresh
//! copy while this one stays: base from the base face (a generated card isn't Radiant unless said,
//! R805), Radiant from the Radiant face (R1828000). Embiggened, Lucky 2 on `chance`. Read through `param`.

use jackioh_engine::effects::{add_to_hand, give_from_hand};
use jackioh_engine::prelude::*;

pub const ID: &str = "meditative-021";

const PERCENT: i32 = 100;
const EMBIGGENED_LUCKY: i32 = 2;

/// §5.1 and R68, as Core #23 Reoccurring Dream reads them: at the end of the turn it was played on,
/// the spell adds its copy from the graveyard.
fn returns_this_turn(ctx: &EffectContext<'_>) -> bool {
    let Some(self_) = ctx.live_self() else {
        return false;
    };
    if self_.return_to_hand_at_end_of_turn == Some(true) {
        return true;
    }
    was_played_this_turn(&*ctx.state, self_.controller, self_)
}

fn fishing(adds_radiant: bool, paid_chance: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            // R129: with no hand to steal, there is nothing to roll for.
            if zone_count(&*ctx.state, opponent_of(ctx.controller), OffFieldZone::Hand) == 0 {
                return vec![];
            }
            let key = if paid_chance && ctx.embiggened { "paidChance" } else { "chance" };
            let lucky = if ctx.embiggened && !paid_chance { EMBIGGENED_LUCKY } else { 0 };
            let odds = f64::from(param(&*ctx, key)) / f64::from(PERCENT);
            if ctx.rng.lucky(lucky, |rng| rng.chance(odds), |a, b| a || b) {
                vec![give_from_hand(json_as(json!({ "from": "enemy", "cards": "all" })))]
            } else {
                vec![]
            }
        })),
        end_of_turn: Some(hook(move |ctx| {
            if returns_this_turn(ctx) {
                vec![add_to_hand(json_as(json!({ "defId": ID, "radiant": adds_radiant })))]
            } else {
                vec![]
            }
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: fishing(false, false),
        radiant: fishing(true, false),
    }
}

pub fn script_before_5700() -> CardScripts {
    CardScripts {
        base: fishing(false, true),
        radiant: fishing(true, true),
    }
}

/// R767000: through v0.4.9 the Radiant face added a base copy; `KEPT_SCRIPTS` keeps it.
pub fn script_v0_4_9() -> CardScripts {
    CardScripts {
        base: fishing(false, true),
        radiant: fishing(false, true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::def_ids;
    use jackioh_engine::testkit::*;

    use crate::scenario;

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;

    const FISHING: &str = "meditative-021";
    const FILLER: &str = "core-005"; // Stockpile
    const VANILLA: &str = "stand-in (1) 4/4 R12/12";
    const TIMMY: &str = "stand-in (1) 3/3 Rush, First Strike R6/6 Charge, First Strike";

    fn radiant_return() -> Scenario {
        scenario(json!({
            "seed": "meditative-021-radiant-return",
            "p1": { "hand": [{ "def": FISHING, "radiant": true }, TIMMY], "field": [TIMMY] },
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
                // Fails the base 2% and the paid 5%.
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
                "p1": { "hand": [{ "def": FISHING, "radiant": radiant }, TIMMY], "mana": 9, "field": [TIMMY] },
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
        fn r805_at_end_of_turn_adds_a_base_copy_and_stays_in_the_graveyard() {
            let mut s = scenario(json!({
                "seed": "meditative-021-return",
                "p1": { "hand": [FISHING, TIMMY], "field": [TIMMY] },
                "p2": { "hand": [FILLER], "field": [TIMMY] },
            }));
            let played = s.card(FISHING).id.clone();
            s.play(FISHING, json!({}));
            s.expect_in_zone(&played, "graveyard");

            s.end_turn();

            // The played card, named by its id, stays in the graveyard; the new one is in hand.
            assert_eq!(hand_copies(&s, FISHING), vec![false]);
            assert!(s.hand(P1).iter().all(|card| card.id != played));
            s.expect_in_zone(&played, "graveyard");
        }

        #[test]
        fn r805_not_on_later_turns() {
            let mut s = scenario(json!({
                "seed": "meditative-021-once",
                "p1": { "hand": [FISHING, TIMMY], "field": [TIMMY] },
                "p2": { "hand": [FILLER], "field": [TIMMY] },
            }));
            s.play(FISHING, json!({}));
            s.end_turn();
            assert_eq!(hand_copies(&s, FISHING).len(), 1);

            s.end_turn();
            s.end_turn();

            assert_eq!(hand_copies(&s, FISHING).len(), 1);
        }

        #[test]
        fn r1828000_the_radiant_face_adds_a_radiant_copy_and_stays_in_the_graveyard() {
            let mut s = radiant_return();
            let played = s.card(FISHING).id.clone();
            s.play(FISHING, json!({}));
            s.end_turn();

            assert_eq!(hand_copies(&s, FISHING), vec![true]);
            assert!(s.hand(P1).iter().all(|card| card.id != played));
            s.expect_in_zone(&played, "graveyard");
        }

        /// R1828000: Radiant rolls 4%, 10% Embiggened; each roll is pinned to a cursor, band `[lo, hi)`.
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
                    "p1": { "hand": [{ "def": FISHING, "radiant": true }, TIMMY], "mana": 9, "field": [TIMMY] },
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
