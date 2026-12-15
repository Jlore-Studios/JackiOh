//! SPEC §8.13 IA #13 Training Run (R4577000, R7239000).
//! S #89's Discover over the set-named pool (R1846001; this card and the tokens left out, R387, §5.1), the
//! pick added with `costMod` −`discount` (never below (0), R65). The Radiant face opens a second Discover
//! once the first is answered, as Core #99 chains its (§10.6), as many as its `discovers`.

use jackioh_engine::effects::{add_to_hand, chosen_options, discover_from_catalog};
use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-013";

const SET: &str = "Infinite Assault";

/// Resume steps: the first answer, and every one after it.
const FIRST: &str = "training-run";
const SECOND: &str = "training-run-again";

/// R7239000: the Discovers still to open after an answer, in the step's data only off the printed count.
const LEFT: &str = "left";
const DISCOVERS: i32 = 1;
const RADIANT_DISCOVERS: i32 = 2;

fn discover(step: &str, left: Option<i32>) -> Effect {
    let mut args = json!({
        "step": step,
        "query": { "set": SET },
        "prompt": "Discover an Infinite Assault card",
    });
    if let Some(left) = left {
        args["data"] = json!({ LEFT: left });
    }
    discover_from_catalog(json_as(args))
}

/// The pick, then the next Discover while any is left, picked or not (`otherwise`: the count absent from the data).
fn add_pick(ctx: &mut EffectContext<'_>, otherwise: i32) -> Vec<Effect> {
    let carried = ctx.data.get(LEFT).and_then(Value::as_i64);
    let left = carried.map_or(otherwise, |left| left as i32);
    let mut effects: Vec<Effect> = chosen_options(ctx)
        .into_iter()
        .take(1)
        .map(|picked| add_to_hand(json_as(json!({ "defId": picked, "costMod": -param(&*ctx, "discount") }))))
        .collect();
    if left > 0 {
        effects.push(discover(SECOND, (carried.is_some() || left > 1).then_some(left - 1)));
    }
    effects
}

fn training_run(printed: i32) -> Script {
    let mut resume: IndexMap<&'static str, Hook> = IndexMap::new();
    resume.insert(FIRST, hook(move |ctx| add_pick(ctx, printed - 1)));
    resume.insert(SECOND, hook(|ctx| add_pick(ctx, 0)));
    Script {
        cry: Some(hook(move |ctx| {
            let discovers = param_or(&*ctx, "discovers", printed);
            vec![discover(FIRST, (discovers != printed).then_some(discovers - 1))]
        })),
        resume,
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: training_run(DISCOVERS),
        radiant: training_run(RADIANT_DISCOVERS),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use jackioh_engine::catalog::def_of;
    use crate::testing::*;

    fn board(radiant: bool) -> Scenario {
        scenario(json!({ "seed": "training-run", "p1": { "hand": [{ "def": ID, "radiant": radiant }] } }))
    }

    /// Checks first that every option is an Infinite Assault card and no token.
    fn pick_first(s: &mut Scenario) -> String {
        let options = s.prompt_modes();
        for option in nonempty(options.clone(), "the Discover's options") {
            let def = def_of(Some(s.state()), &option);
            assert_eq!(def.set, SetName::InfiniteAssault, "{option}");
            assert!(!def.is_token(), "{option}");
        }
        let picked = options[0].clone();
        s.answer(pick::mode(&picked));
        picked
    }

    fn expect_discounted(s: &Scenario, picked: &str) {
        let card = s.hand(P1).into_iter().find(|card| card.def_id == picked).expect("the pick is in hand");
        let printed = query_cost(def_of(Some(s.state()), picked));
        assert_eq!(card.cost_mod, -2);
        assert_eq!(cost_now(s.state(), &card), (printed - 2).max(0));
    }

    mod base {
        use super::*;

        #[test]
        fn discovers_one_infinite_assault_card_that_costs_2_less() {
            let mut s = board(false);
            s.play(ID, json!({}));
            let picked = pick_first(&mut s);
            assert!(s.state().pending.is_none(), "one Discover");
            assert_eq!(s.hand(P1).len(), 1);
            expect_discounted(&s, &picked);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn discovers_twice_each_pick_costing_2_less() {
            let mut s = board(true);
            s.play(ID, json!({}));
            let first = pick_first(&mut s);
            let second = pick_first(&mut s);
            assert!(s.state().pending.is_none());
            assert_eq!(s.hand(P1).len(), 2);
            expect_discounted(&s, &first);
            expect_discounted(&s, &second);
        }

        #[test]
        fn r7239000_a_buffed_training_run_discovers_three_times() {
            let mut s = board(true);
            step_param(s.card_mut(ID), "discovers", 1);
            s.play(ID, json!({}));
            let picks: Vec<String> = (0..3).map(|_| pick_first(&mut s)).collect();
            assert!(s.state().pending.is_none());
            assert_eq!(s.hand(P1).len(), 3);
            for picked in &picks {
                expect_discounted(&s, picked);
            }
        }
    }
}
