//! Meditative+ #20 KY's Competition (SPEC §8.9 row 20, R1184000, R1184001): C+ #42's `answer` prompt (R420,
//! R465) repeated per right answer, the streak in resume data (`KY_COMPETITION_STREAK`, §9.3, `work.rs`); a
//! miss or Stop (a timeout's, R1184001) summons the Kenny with X the streak (R1184003). Questions are
//! rng-rolled, options rng-shuffled, the right letter hidden (R465).

use indexmap::IndexMap;
use serde_json::{Value, json};

use crate::config::{
    IntRange, KY_COMPETITION_EASY_MISSES, KY_COMPETITION_EASY_OPERANDS, KY_COMPETITION_MAX,
    KY_COMPETITION_MISSES, KY_COMPETITION_OPERANDS, KY_TEST_OPTIONS,
};
use crate::effects::{ChooseAnswerArgs, SummonArgs, answered_correctly, choose_answer, summon};
use crate::rng::Rng;
use crate::script::{Effect, Hook, hook};

/// Resume-data key: the right answers in a row.
pub const KY_COMPETITION_STREAK: &str = "kyCompetitionStreak";

const GRADED: &str = "graded";

/// R1184000: the two operations, equally likely; the minus is Unicode's (§8.7).
const PLUS: &str = "+";
const MINUS: &str = "−";
const OPERATIONS: [&str; 2] = [PLUS, MINUS];

/// R1184000: a statement and its options, the answer first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KyCompetitionQuestion {
    pub statement: String,
    pub options: Vec<String>,
}

fn operand(rng: &mut Rng, range: IntRange) -> i32 {
    range.min + rng.int(range.max - range.min + 1)
}

/// R1184000: `a + b` or `a − b`, a ≥ b (smaller if `easy`), three distinct non-negative misses.
pub fn competition_question(rng: &mut Rng, easy: bool) -> KyCompetitionQuestion {
    let (range, misses) = if easy {
        (KY_COMPETITION_EASY_OPERANDS, KY_COMPETITION_EASY_MISSES)
    } else {
        (KY_COMPETITION_OPERANDS, KY_COMPETITION_MISSES)
    };
    let first = operand(rng, range);
    let second = operand(rng, range);
    let operation = rng.pick(&OPERATIONS).copied().unwrap_or(PLUS);
    let (a, b, answer) = if operation == MINUS {
        let (a, b) = (first.max(second), first.min(second));
        (a, b, a - b)
    } else {
        (first, second, first + second)
    };
    let wrong = (KY_TEST_OPTIONS - 1).max(0) as usize;
    let mut options = vec![answer.to_string()];
    options.extend(
        rng.shuffle(misses)
            .into_iter()
            .map(|miss| answer + miss)
            .filter(|option| *option >= 0)
            .take(wrong)
            .map(|option| option.to_string()),
    );
    KyCompetitionQuestion {
        statement: format!("{a} {operation} {b} = ?"),
        options,
    }
}

/// R1184002: the AI's answer, worked from the shown `a + b = ?` or `a − b = ?`, never the key (R465); `None`
/// otherwise.
pub fn worked_answer(statement: &str) -> Option<i32> {
    let sum = statement.strip_suffix(" = ?")?;
    OPERATIONS.iter().find_map(|operation| {
        let (a, b) = sum.split_once(&format!(" {operation} "))?;
        let (a, b) = (a.parse::<i32>().ok()?, b.parse::<i32>().ok()?);
        if *operation == MINUS {
            a.checked_sub(b)
        } else {
            a.checked_add(b)
        }
    })
}

/// The carried streak (0 for the cry).
fn streak_of(data: &IndexMap<String, Value>) -> i32 {
    data.get(KY_COMPETITION_STREAK)
        .and_then(Value::as_i64)
        .and_then(|streak| i32::try_from(streak).ok())
        .unwrap_or(0)
}

/// The next question, rolled when asked.
fn ask(streak: i32) -> Effect {
    Effect::new("kyCompetitionAsk", move |ctx| {
        let question = competition_question(&mut *ctx.sink.rng, ctx.radiant);
        let mut data = IndexMap::new();
        data.insert(KY_COMPETITION_STREAK.to_string(), json!(streak));
        let asked = choose_answer(ChooseAnswerArgs {
            step: GRADED.to_string(),
            statement: question.statement,
            options: question.options,
            correct: 0,
            streak: Some(streak),
            data: Some(data),
            ..ChooseAnswerArgs::default()
        });
        (asked.apply)(ctx);
    })
}

/// The Cry and its prompts' step.
#[derive(Clone)]
pub struct KyCompetitionScript {
    pub cry: Hook,
    pub resume: IndexMap<&'static str, Hook>,
}

/// The whole card; `kenny` is the token summoned with X the streak (Meditative+ #20.1).
pub fn ky_competition_script(kenny: &'static str) -> KyCompetitionScript {
    let graded: Hook = hook(move |ctx| {
        // Wrong and Stop alike end it.
        let right = answered_correctly(ctx);
        let streak = streak_of(&ctx.data) + i32::from(right);
        if right && streak < KY_COMPETITION_MAX {
            return vec![ask(streak)];
        }
        if streak <= 0 {
            return vec![];
        }
        vec![summon(SummonArgs {
            def_id: Some(kenny.to_string()),
            x: Some(streak),
            radiant: ctx.radiant.then_some(true),
            ..SummonArgs::default()
        })]
    });
    let mut resume: IndexMap<&'static str, Hook> = IndexMap::new();
    resume.insert(GRADED, graded);
    KyCompetitionScript {
        cry: hook(|_ctx| vec![ask(0)]),
        resume,
    }
}
