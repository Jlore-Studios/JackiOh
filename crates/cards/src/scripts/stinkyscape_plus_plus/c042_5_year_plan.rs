//! 5 Year Plan (S++ #42): Overload, then one year at the start of each of the caster's next five turns.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-042";

const MANA_WELL: &str = "core-006";
const FIGHTER: &str = "stinkyscapeplusplus-043";

const YEAR_1: &str = "year1";
const YEAR_2: &str = "year2";
const YEAR_3: &str = "year3";
const YEAR_4: &str = "year4";
const YEAR_5: &str = "year5";

const YEARS: [(&str, &str); 5] = [
    (YEAR_1, "5 Year Plan, Year 1: Welfare"),
    (YEAR_2, "5 Year Plan, Year 2: Agricultural"),
    (YEAR_3, "5 Year Plan, Year 3: Economy"),
    (YEAR_4, "5 Year Plan, Year 4: Innovation"),
    (YEAR_5, "5 Year Plan, Year 5: Security"),
];

const FRUITS_KEY: &str = "fruits";

const FUSED_COSTS: [i32; 2] = [1, 2];
const RADIANT_FUSED_COSTS: [i32; 2] = [2, 3];

fn stored_fruits(ctx: &EffectContext<'_>) -> Option<i32> {
    ctx.data
        .get(FRUITS_KEY)
        .and_then(Value::as_i64)
        .and_then(|value| i32::try_from(value).ok())
}

fn plan(radiant: bool) -> Script {
    let [low, high] = if radiant { RADIANT_FUSED_COSTS } else { FUSED_COSTS };
    Script {
        cry: Some(hook(|ctx| {
            let fruits = param(&*ctx, "fruits");
            let mut effects = vec![next_turn_mana(json_as(json!({ "amount": -param(&*ctx, "mana") })))];
            for (turns, (step, label)) in (1..).zip(YEARS) {
                effects.push(delay(json_as(json!({
                    "at": { "phase": "start", "player": "self" },
                    "step": step,
                    "hook": RESUME_HOOK,
                    "turns": turns,
                    "label": label,
                    "data": { FRUITS_KEY: fruits },
                }))));
            }
            effects
        })),
        resume: IndexMap::from([
            (
                YEAR_1,
                hook(move |_ctx| {
                    vec![add_to_hand(json_as(json!({ "defId": COIN_DEF_ID, "radiant": radiant })))]
                }),
            ),
            (
                YEAR_2,
                hook(move |ctx| {
                    let Some(fruits) = stored_fruits(ctx) else {
                        return Vec::new();
                    };
                    vec![add_random_from_catalog(json_as(json!({
                        "query": { "tags": ["Fruit"] },
                        "count": fruits,
                        "radiant": radiant,
                    })))]
                }),
            ),
            (
                YEAR_3,
                hook(move |_ctx| vec![summon(json_as(json!({ "defId": MANA_WELL, "radiant": radiant })))]),
            ),
            (
                YEAR_4,
                hook(move |_ctx| {
                    vec![fuse_generated(json_as(json!({
                        "pools": [{ "type": "Unit", "cost": low }, { "type": "Unit", "cost": high }],
                        "radiant": true,
                        "handPrice": "fused",
                    })))]
                }),
            ),
            (
                YEAR_5,
                hook(move |_ctx| vec![summon(json_as(json!({ "defId": FIGHTER, "radiant": radiant })))]),
            ),
        ]),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: plan(false),
        radiant: plan(true),
    }
}
