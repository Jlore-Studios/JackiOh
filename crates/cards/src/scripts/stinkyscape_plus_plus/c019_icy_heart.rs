//! Icy Heart (S++ #19): Activate, choose one: Freeze a Unit, or Allure a Frozen enemy Unit.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-019";

const FREEZE_MODE: &str = "Freeze a Unit";
const ALLURE_MODE: &str = "Allure a Frozen enemy Unit";
const FROZEN: &str = "frozen";
const USES: i32 = 1;
const RADIANT_USES: i32 = 2;

fn chill(ctx: &EffectContext<'_>) -> Vec<Effect> {
    match ctx.modes.first().map(String::as_str) {
        Some(FREEZE_MODE) => vec![freeze(json_as(json!({ "target": { "of": "chosen" } })))],
        Some(ALLURE_MODE) => match instance_of(ctx, &json_as(json!({ "of": "chosen" }))) {
            Some(unit) => vec![allure_unit(AllureUnitArgs {
                instance_id: Some(unit.id),
                random_enemy: None,
            })],
            None => vec![],
        },
        _ => vec![],
    }
}

fn for_mode(mode: &str, filter: Value) -> TargetDecl {
    TargetDecl {
        for_modes: Some(vec![mode.to_string()]),
        ..TargetDecl::target(1, 1, filter)
    }
}

fn face(uses: i32) -> Script {
    let ability = ActivationDecl {
        id: "chill".to_string(),
        label: "Choose one: Freeze a Unit, or Allure a Frozen enemy Unit".to_string(),
        uses: ActivationUses::Count(uses),
        cost: None,
        targets: vec![
            for_mode(FREEZE_MODE, json!({ "side": "any", "of": ["unit"] })),
            for_mode(ALLURE_MODE, json!({ "side": "enemy", "of": ["unit"], "check": FROZEN })),
        ],
        modes: vec![ModeDecl {
            kind: PromptKind::Mode,
            options: vec![FREEZE_MODE.to_string(), ALLURE_MODE.to_string()],
        }],
        can_activate: None,
        has: None,
        run: hook(|ctx| chill(&*ctx)),
    };
    Script {
        activations: vec![ability],
        target_checks: IndexMap::from([(
            FROZEN,
            target_check(|args| args.candidate.is_some_and(|unit| unit.frozen.is_some())),
        )]),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(USES),
        radiant: face(RADIANT_USES),
    }
}
