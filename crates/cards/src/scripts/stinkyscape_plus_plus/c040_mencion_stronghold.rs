//! Mencion Stronghold (S++ #40): Aura: your Units have its stance, changed each start of your turn.

use indexmap::IndexSet;
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-040";

const STANCE: &str = "stance";
const STEP: &str = "chooseStance";
const PROMPT: &str = "Choose a different stance";
const IMMUNE: &str = "Immune to Spells";
const ARMOR: &str = "Armor 10";
const INDESTRUCTIBLE: &str = "Indestructible";
const EVASIVE: &str = "Evasive";
const STANCES: [&str; 4] = [IMMUNE, ARMOR, INDESTRUCTIBLE, EVASIVE];
const STANCE_ARMOR: i32 = 10;

fn keyword_of(stance: &str) -> Keyword {
    match stance {
        ARMOR => Keyword::Armor { n: STANCE_ARMOR },
        INDESTRUCTIBLE => Keyword::Indestructible,
        EVASIVE => Keyword::Evasive,
        _ => Keyword::ImmuneToSpells,
    }
}

fn current(ctx: &EffectContext<'_>) -> String {
    recalled(ctx, STANCE)
        .and_then(|stance| stance.as_str().map(str::to_string))
        .unwrap_or_else(|| IMMUNE.to_string())
}

fn others(now: &str) -> Vec<&'static str> {
    STANCES.into_iter().filter(|stance| *stance != now).collect()
}

fn remember_stance(ctx: &EffectContext<'_>) -> Vec<Effect> {
    match chosen_options(ctx).into_iter().find(|picked| STANCES.contains(&picked.as_str())) {
        Some(stance) => vec![remember(json_as(json!({ "key": STANCE, "value": stance })))],
        None => vec![],
    }
}

fn stance_aura() -> AuraHook {
    aura_hook(|args: HookArgs<'_>| {
        let yours: IndexSet<String> =
            active_units_of(args.state, args.self_.controller).iter().map(|unit| unit.id.clone()).collect();
        let stance = args.self_.memory.get(STANCE).and_then(Value::as_str).unwrap_or(IMMUNE);
        vec![AuraEntry {
            applies: Box::new(move |unit: &CardInstance| yours.contains(&unit.id)),
            mod_: StatMod {
                keywords: Some(vec![keyword_of(stance)]),
                ..StatMod::default()
            },
        }]
    })
}

fn stronghold(start_of_turn: Hook) -> Script {
    Script {
        aura: Some(stance_aura()),
        start_of_turn: Some(start_of_turn),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    let base = stronghold(hook(|ctx| {
        vec![remember_random(json_as(json!({ "key": STANCE, "options": others(&current(ctx)) })))]
    }));
    let radiant = Script {
        modes: vec![ModeDecl {
            kind: PromptKind::Mode,
            options: STANCES.iter().map(|stance| stance.to_string()).collect(),
        }],
        cry: Some(hook(|ctx| remember_stance(ctx))),
        resume: IndexMap::from([(STEP, hook(|ctx| remember_stance(ctx)))]),
        ..stronghold(hook(|ctx| {
            vec![choose_mode(json_as(json!({
                "options": others(&current(ctx)),
                "step": STEP,
                "prompt": PROMPT,
            })))]
        }))
    };
    CardScripts { base, radiant }
}
