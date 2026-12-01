//! Classic+ #42 KY's Test (docs/classic-sets.md B5 E31, SPEC §8.7 row 42, R420, R580): the Easy generator,
//! problems from a bank passed in (the engine never imports the cards crate), the reward roll and two
//! prompts, as plain-data steps (§9.3). One reward per difficulty (R129); `ask`'s `answer` prompt (R465)
//! keeps the right letter where no view reaches (§10.8); `grade` adds the reward from non-token cards of
//! every set (R380) via `addRandomFromCatalog`, never the running card (R387).

use std::sync::Arc;

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::config::{
    KY_TEST_DIFFICULTIES, KY_TEST_EASY_ADDENDS, KY_TEST_EASY_MISSES, KY_TEST_FOUR_DIGIT_MISSES,
    KY_TEST_FOUR_DIGIT_OPERANDS, KY_TEST_OPTIONS, KY_TEST_REWARDS, KyTestRewardCount,
};
use crate::prelude::json_as;
use crate::rng::Rng;
use crate::script::{Effect, Hook, hook};

pub use crate::config::KyTestDifficulty;

/// R420: one problem; `answer` is its right option.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct KyTestProblem {
    pub id: String,
    pub difficulty: KyTestDifficulty,
    pub statement: String,
    pub options: Vec<String>,
    pub answer: String,
}

/// Resume-data keys: rolled rewards, chosen difficulty.
const ROLLED: &str = "kyTestRewards";
const CHOSEN: &str = "kyTestDifficulty";

/// R420, R580: a + b, misses distinct (`KY_TEST_EASY_MISSES`).
pub fn easy_problem(rng: &mut Rng) -> KyTestProblem {
    let min = KY_TEST_EASY_ADDENDS.min;
    let max = KY_TEST_EASY_ADDENDS.max;
    let a = min + rng.int(max - min + 1);
    let b = min + rng.int(max - min + 1);
    let wrong = (KY_TEST_OPTIONS - 1).max(0) as usize;
    let misses: Vec<i32> = rng.shuffle(KY_TEST_EASY_MISSES).into_iter().take(wrong).collect();
    let sum = a + b;
    let mut options = vec![sum.to_string()];
    options.extend(misses.iter().map(|miss| (sum + miss).to_string()));
    KyTestProblem {
        id: format!("easy:{a}+{b}"),
        difficulty: KyTestDifficulty::Easy,
        statement: format!("{a} + {b} = ?"),
        options,
        answer: sum.to_string(),
    }
}

/// R2179003: a + b or a − b (larger first, never negative), misses distinct (`KY_TEST_FOUR_DIGIT_MISSES`).
pub fn four_digit_problem(rng: &mut Rng) -> KyTestProblem {
    let min = KY_TEST_FOUR_DIGIT_OPERANDS.min;
    let max = KY_TEST_FOUR_DIGIT_OPERANDS.max;
    let first = min + rng.int(max - min + 1);
    let second = min + rng.int(max - min + 1);
    let subtract = rng.coin();
    let (a, b) = if subtract && second > first {
        (second, first)
    } else {
        (first, second)
    };
    let (answer, sign, written) = if subtract {
        (a - b, "-", "−")
    } else {
        (a + b, "+", "+")
    };
    let wrong = (KY_TEST_OPTIONS - 1).max(0) as usize;
    let misses: Vec<i32> = rng
        .shuffle(KY_TEST_FOUR_DIGIT_MISSES)
        .into_iter()
        .take(wrong)
        .collect();
    let mut options = vec![answer.to_string()];
    options.extend(misses.iter().map(|miss| (answer + miss).to_string()));
    KyTestProblem {
        id: format!("easy:{a}{sign}{b}"),
        difficulty: KyTestDifficulty::Easy,
        statement: format!("{a} {written} {b} = ?"),
        options,
        answer: answer.to_string(),
    }
}

/// R2179003: the Easy problems generated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KyTestEasy {
    /// R580, through v0.5.2: two-digit sums.
    Sums,
    /// R2179003: four-digit sums or differences.
    FourDigits,
}

impl KyTestEasy {
    fn problem(self, rng: &mut Rng) -> KyTestProblem {
        match self {
            KyTestEasy::Sums => easy_problem(rng),
            KyTestEasy::FourDigits => four_digit_problem(rng),
        }
    }
}

/// The difficulty a string names.
fn is_difficulty(value: &str) -> Option<KyTestDifficulty> {
    let difficulty = value.parse::<KyTestDifficulty>().ok()?;
    KY_TEST_DIFFICULTIES.contains(&difficulty).then_some(difficulty)
}

/// The Cry and its prompts' steps by name.
#[derive(Clone)]
pub struct KyTestScript {
    pub cry: Hook,
    pub resume: IndexMap<&'static str, Hook>,
}

/// A reward pool as a catalog query.
fn pool_query(pool: Option<crate::config::KyTestRewardPool>) -> Value {
    let mut query = Map::new();
    if let Some(pool) = pool {
        if let Some(tags) = pool.tags {
            query.insert("tags".to_string(), json!(tags));
        }
        if let Some(rarity) = pool.rarity {
            query.insert("rarity".to_string(), json!(rarity));
        }
        if let Some(cost) = pool.cost {
            query.insert("cost".to_string(), json!(cost));
        }
    }
    Value::Object(query)
}

/// The card: `bank` holds Medium and Hard, `easy` the Easy kind (R2179003).
pub fn ky_test_script_with(bank: &[KyTestProblem], easy: KyTestEasy) -> KyTestScript {
    let bank: Arc<Vec<KyTestProblem>> = Arc::new(bank.to_vec());

    let offer = Effect::new("kyTestOffer", |ctx| {
        let mut rolled = Map::new();
        let mut labels = Map::new();
        for &difficulty in KY_TEST_DIFFICULTIES {
            let list = KY_TEST_REWARDS.of(difficulty);
            // R129: one entry, no draw
            let reward = if list.len() == 1 {
                list.first()
            } else {
                ctx.sink.rng.pick(list)
            };
            rolled.insert(
                difficulty.as_str().to_string(),
                json!(reward.map(|reward| reward.id).unwrap_or("")),
            );
            labels.insert(
                difficulty.as_str().to_string(),
                json!(format!(
                    "{}: {}",
                    difficulty.as_str(),
                    reward.map(|reward| reward.label).unwrap_or("")
                )),
            );
        }
        let options: Vec<&str> = KY_TEST_DIFFICULTIES
            .iter()
            .map(|difficulty| difficulty.as_str())
            .collect();
        let prompt = crate::effects::choose_mode(json_as(json!({
            "options": options,
            "labels": Value::Object(labels),
            "step": "ask",
            "prompt": "Choose a problem",
            "data": { ROLLED: Value::Object(rolled) }
        })));
        (prompt.apply)(ctx);
    });

    let ask = {
        let bank = Arc::clone(&bank);
        Effect::new("kyTestAsk", move |ctx| {
            let Some(difficulty) = crate::effects::chosen_options(ctx)
                .iter()
                .find_map(|option| is_difficulty(option))
            else {
                return;
            };
            let problems: Vec<&KyTestProblem> = bank
                .iter()
                .filter(|problem| problem.difficulty == difficulty)
                .collect();
            let problem: Option<KyTestProblem> = if difficulty == KyTestDifficulty::Easy {
                Some(easy.problem(&mut *ctx.sink.rng))
            } else if problems.len() == 1 {
                problems.first().map(|problem| (*problem).clone())
            } else {
                ctx.sink.rng.pick(&problems).map(|problem| (*problem).clone())
            };
            let Some(problem) = problem else {
                return;
            };
            let correct = problem
                .options
                .iter()
                .position(|option| *option == problem.answer)
                .map_or(-1, |at| at as i32);
            let question = crate::effects::choose_answer(json_as(json!({
                "step": "grade",
                "statement": problem.statement,
                "options": problem.options,
                "correct": correct,
                "data": { CHOSEN: difficulty, "kyTestProblem": problem.id }
            })));
            (question.apply)(ctx);
        })
    };

    let grade: Hook = hook(|ctx| {
        let difficulty = ctx
            .data
            .get(CHOSEN)
            .and_then(Value::as_str)
            .and_then(is_difficulty);
        let Some(difficulty) = difficulty.filter(|_| crate::effects::answered_correctly(ctx)) else {
            return vec![];
        };
        let id = ctx
            .data
            .get(ROLLED)
            .and_then(|rolled| rolled.get(difficulty.as_str()))
            .cloned();
        let Some(reward) = KY_TEST_REWARDS
            .of(difficulty)
            .iter()
            .find(|entry| id.as_ref().and_then(Value::as_str) == Some(entry.id))
        else {
            return vec![];
        };
        let count = match reward.count {
            KyTestRewardCount::Fill => {
                crate::query::room_in(ctx.sink.state, ctx.controller, crate::zones::OffFieldZone::Hand)
            }
            KyTestRewardCount::N(n) => n,
        };
        if count <= 0 {
            return vec![]; // R129: a full hand has no room to fill, and nothing is drawn
        }
        let mut riders = Map::new();
        riders.insert("radiant".to_string(), json!(ctx.radiant));
        if let Some(cost_override) = reward.cost_override {
            riders.insert("costOverride".to_string(), json!(cost_override));
        }
        if let Some(def_id) = reward.def_id {
            return (0..count)
                .map(|_| {
                    let mut args = riders.clone();
                    args.insert("defId".to_string(), json!(def_id));
                    crate::effects::add_to_hand(json_as(Value::Object(args)))
                })
                .collect();
        }
        let mut args = riders;
        args.insert("query".to_string(), pool_query(reward.pool));
        args.insert("count".to_string(), json!(count));
        vec![crate::effects::add_random_from_catalog(json_as(Value::Object(
            args,
        )))]
    });

    let mut resume: IndexMap<&'static str, Hook> = IndexMap::new();
    resume.insert("ask", hook(move |_ctx| vec![ask.clone()]));
    resume.insert("grade", grade);
    KyTestScript {
        cry: hook(move |_ctx| vec![offer.clone()]),
        resume,
    }
}
