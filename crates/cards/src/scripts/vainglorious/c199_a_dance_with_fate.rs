//! SPEC §8.16 VG #199 A Dance with Fate (R7781009, R7781011, R5865000, R1854000, R9022000, R384).
//! Its misses and streak are counted on it from its controller's `critRolled`; a one-stage `byEffect` quest.
//! R8686001 (R2476000): its next miss's damage shows after "take {damage} damage"; its streak is the quest's
//! count (R9022000).

use jackioh_engine::effects::{RememberArgs, complete_this_quest, remember};
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-199";

const FATED_CRIT: i32 = 100;
const RADIANT_LUCKY: i32 = 1;
const RAMP: i32 = 1;

const MISSES_KEY: &str = "misses";
const STREAK_KEY: &str = "streak";
const FATED_KEY: &str = "fated";

const GOAL: &str = "dance";

fn count(ctx: &EffectContext<'_>, key: &str) -> i32 {
    recalled(ctx, key).and_then(|value| value.as_i64()).unwrap_or(0) as i32
}

fn note(key: &str, value: Value) -> Effect {
    remember(RememberArgs {
        key: key.to_string(),
        value,
    })
}

fn fated(card: &CardInstance) -> bool {
    card.memory.get(FATED_KEY) == Some(&Value::Bool(true))
}

fn aura(radiant: bool) -> AuraHook {
    aura_hook(move |a| {
        let controller = a.self_.controller;
        let crit = if fated(a.self_) { FATED_CRIT } else { param(&a, "crit") };
        let mut keywords = vec![Keyword::Crit { n: crit }];
        if radiant {
            keywords.push(Keyword::Lucky { n: param_or(&a, "lucky", RADIANT_LUCKY) });
        }
        let state = a.state;
        vec![AuraEntry {
            // Its Units alone: never itself, whose own hit on its hero takes no roll.
            applies: Box::new(move |unit: &CardInstance| {
                unit.controller == controller && in_units_row_or_standing(state, unit)
            }),
            mod_: StatMod {
                keywords: Some(keywords),
                ..StatMod::default()
            },
        }]
    })
}

fn stages() -> Vec<QuestStage> {
    json_as(json!([{
        "name": "A Dance with Fate",
        "goals": [{ "id": GOAL, "text": "Crit {streak|time|times} in a row",
                    "goal": { "kind": "byEffect", "counted": { "remembered": STREAK_KEY, "param": "streak" } } }],
        "reward": { "id": "fate", "text": "Your Units' Crit from this becomes 100" },
    }]))
}

fn goal_open(me: &CardInstance) -> bool {
    subsystems::quest_memory_of(me)
        .is_some_and(|line| line.active.iter().any(|id| id == GOAL) && !line.met.iter().any(|id| id == GOAL))
}

fn theirs(ctx: &mut EffectContext<'_>, event: &GameEvent) -> bool {
    matches!(event, GameEvent::CritRolled { player, .. } if *player == ctx.controller)
}

fn dance(ctx: &mut EffectContext<'_>, event: &GameEvent) -> Vec<Effect> {
    let GameEvent::CritRolled { crit, .. } = event else {
        return vec![];
    };
    if !*crit {
        let misses = count(ctx, MISSES_KEY);
        let amount = param(&*ctx, "damage") + misses * param_or(&*ctx, "ramp", RAMP);
        return vec![
            damage(json_as(json!({ "to": { "of": "selfHero" }, "amount": amount }))),
            note(MISSES_KEY, json!(misses + 1)),
            note(STREAK_KEY, json!(0)),
        ];
    }
    let streak = count(ctx, STREAK_KEY) + 1;
    let mut effects = vec![note(STREAK_KEY, json!(streak))];
    if streak >= param(&*ctx, "streak") && ctx.self_.as_ref().is_some_and(goal_open) {
        effects.push(complete_this_quest());
    }
    effects
}

fn tribute_this() -> ActivationDecl {
    ActivationDecl {
        id: "tribute".to_string(),
        label: "Tribute this".to_string(),
        uses: ActivationUses::Count(1),
        cost: None,
        targets: vec![],
        modes: vec![],
        can_activate: None,
        has: None,
        run: hook(|_ctx| vec![sacrifice(json_as(json!({ "target": { "of": "self" } })))]),
    }
}

/// R8686001: what its next miss deals.
fn preview() -> PreviewHook {
    condition_hook(|ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        if ctx.zone != ConditionZone::Field {
            return vec![];
        }
        let misses = ctx.self_.memory.get(MISSES_KEY).and_then(Value::as_i64).unwrap_or(0) as i32;
        let damage = param(&ctx, "damage");
        vec![
            count_preview(&format!("take {damage} damage"), damage + misses * param_or(&ctx, "ramp", RAMP)),
        ]
    })
}

fn face(radiant: bool) -> Script {
    Script {
        preview: Some(preview()),
        aura: Some(aura(radiant)),
        stages: stages(),
        triggers: vec![
            TriggerDef::new("dance", &[GameEventType::CritRolled], dance).with_when(theirs),
            TriggerDef::new("fate", &[GameEventType::QuestCompleted], |ctx, event| {
                if subsystems::completed_stage_of(ctx, event).is_some() {
                    vec![note(FATED_KEY, json!(true))]
                } else {
                    vec![]
                }
            }),
        ],
        activations: vec![tribute_this()],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const BODY: &str = "stand-in (1) 3/3";

    fn dancing(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": {
                "field": [BODY, BODY],
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true }],
                "hand": [FILLER],
                "library": filler(6),
            },
            "p2": { "field": [BODY, BODY, BODY], "library": filler(6) },
        }))
    }

    fn keyword_n(s: &Scenario, unit: &CardInstance, kind: KeywordKind) -> i32 {
        unit_view(s.state(), unit)
            .keywords
            .iter()
            .filter_map(|keyword| match (keyword, kind) {
                (Keyword::Crit { n }, KeywordKind::Crit) | (Keyword::Lucky { n }, KeywordKind::Lucky) => Some(*n),
                _ => None,
            })
            .sum()
    }

    fn rolls(s: &Scenario) -> Vec<bool> {
        s.events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::CritRolled { crit, .. } => Some(*crit),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn r5865000_base_its_units_have_crit_50() {
        let s = dancing(false);
        let unit = s.unit(P1, 1).expect("a unit");
        assert_eq!(keyword_n(&s, &unit, KeywordKind::Crit), 50);
        assert_eq!(keyword_n(&s, &unit, KeywordKind::Lucky), 0);
        let enemy = s.unit(P2, 1).expect("an enemy");
        assert_eq!(keyword_n(&s, &enemy, KeywordKind::Crit), 0, "only its controller's Units");
    }

    #[test]
    fn r5865000_radiant_its_units_have_lucky_1_too() {
        let s = dancing(true);
        let unit = s.unit(P1, 1).expect("a unit");
        assert_eq!(keyword_n(&s, &unit, KeywordKind::Crit), 50);
        assert_eq!(keyword_n(&s, &unit, KeywordKind::Lucky), 1);
    }

    fn attack_with(seed: &str, field: Value, lanes: &[i32]) -> (Scenario, i32) {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "field": field, "backrow": [{ "def": ID, "faceUp": true }], "hand": [FILLER], "library": filler(6) },
            "p2": { "library": filler(6) },
        }));
        let before = hero_of(s.state(), P1).health;
        for lane in lanes {
            let attacker = s.unit(P1, *lane).expect("a unit").id;
            s.attack(attacker.as_str(), "hero");
        }
        (s, before)
    }

    #[test]
    fn r7781011_each_miss_hurts_its_hero_one_more_than_the_last() {
        const RUSHER: &str = "stand-in (1) 3/3 Rush";
        let field = json!([RUSHER, RUSHER]);
        let seed = seed_where("dance-miss", |seed| {
            let (s, _) = attack_with(seed, field.clone(), &[1, 2]);
            rolls(&s) == vec![false, false]
        });
        let (s, before) = attack_with(&seed, field, &[1, 2]);
        assert_eq!(before - hero_of(s.state(), P1).health, 1 + 2, "1, then 2");
        assert_eq!(s.card(ID).memory.get(MISSES_KEY).and_then(Value::as_i64), Some(2));
    }

    #[test]
    fn r7781009_each_roll_of_its_controllers_reports_critrolled() {
        const SURE: &str = "stand-in (1) 3/3 Rush, Crit 50";
        let (s, _) = attack_with("dance-report", json!([SURE]), &[1]);
        let attacker = s.unit(P1, 1).expect("a unit").id;
        let reported = s.events().iter().any(|event| {
            matches!(event, GameEvent::CritRolled { player: PlayerId::P1, instance_id, crit: true, .. } if *instance_id == attacker)
        });
        assert!(reported);
    }

    #[test]
    fn r7781011_its_own_hit_on_its_hero_takes_no_roll() {
        let seed = seed_where("dance-own", |seed| {
            let (s, _) = attack_with(seed, json!(["stand-in (1) 3/3 Rush"]), &[1]);
            rolls(&s) == vec![false]
        });
        let (s, before) = attack_with(&seed, json!(["stand-in (1) 3/3 Rush"]), &[1]);
        assert_eq!(rolls(&s), vec![false], "one roll, the attack's");
        assert_eq!(before - hero_of(s.state(), P1).health, 1);
    }

    #[test]
    fn r7781011_a_crit_hurts_nothing() {
        const SURE: &str = "stand-in (1) 3/3 Rush, Crit 50";
        let (s, before) = attack_with("dance-sure", json!([SURE]), &[1]);
        assert_eq!(rolls(&s), vec![true]);
        assert_eq!(hero_of(s.state(), P1).health, before);
    }

    #[test]
    fn r1854000_three_crits_in_a_row_make_its_crit_100() {
        // Crit 50 printed and 50 from the aura: every roll is sure (R5865001).
        const SURE: &str = "stand-in (1) 3/3 Rush, Crit 50";
        let (s, _) = attack_with("dance-streak", json!([SURE, SURE, SURE]), &[1, 2, 3]);
        assert_eq!(rolls(&s), vec![true, true, true]);
        assert_eq!(s.card(ID).memory.get(FATED_KEY), Some(&Value::Bool(true)), "the quest is done");
        let unit = s.unit(P1, 1).expect("a unit");
        assert_eq!(keyword_n(&s, &unit, KeywordKind::Crit), 50 + FATED_CRIT);
    }

    fn shown(s: &Scenario) -> (String, i32, i32) {
        let id = &s.card(ID).id;
        let line = crate::quest_seen(s, P1, id);
        assert_eq!(line, crate::quest_seen(s, P2, id), "both seats see it");
        (line.open[0].text.clone(), line.open[0].progress, line.open[0].goal)
    }

    #[test]
    fn r9022000_two_crits_show_2_of_3_and_a_miss_0_of_3() {
        const RUSHER: &str = "stand-in (1) 3/3 Rush";
        let field = json!([RUSHER, RUSHER, RUSHER]);
        let seed = seed_where("dance-count", |seed| {
            rolls(&attack_with(seed, field.clone(), &[1, 2, 3]).0) == vec![true, true, false]
        });
        let words = "Crit 3 times in a row".to_string();
        assert_eq!(shown(&attack_with(&seed, field.clone(), &[1, 2]).0), (words.clone(), 2, 3));
        assert_eq!(shown(&attack_with(&seed, field, &[1, 2, 3]).0), (words, 0, 3));
    }

    #[test]
    fn r9022000_a_tuned_streak_shows_in_its_words_and_goal() {
        let mut s = dancing(false);
        step_param(s.card_mut(ID), "streak", -1);
        assert_eq!(shown(&s), ("Crit 2 times in a row".to_string(), 0, 2));
        step_param(s.card_mut(ID), "streak", -1);
        assert_eq!(shown(&s), ("Crit 1 time in a row".to_string(), 0, 1));
    }

    #[test]
    fn r384_its_activate_tributes_it() {
        let mut s = dancing(false);
        s.activate(ID, json!({}));
        assert!(def_ids(&s.pile(P1, "graveyard")).contains(&ID.to_string()));
    }

    mod r8686001_shows_what_it_remembers {
        use super::*;
        fn board(def: Value) -> Scenario {
            scenario(json!({
                "seed": "remembered",
                "p1": { "backrow": [def], "hand": [FILLER, FILLER], "library": crate::filler(4), "mana": 10 },
                "p2": idle(),
            }))
        }

        fn values(s: &Scenario, viewer: PlayerId, id: &str) -> Vec<i32> {
            crate::preview_seen(s, viewer, id).iter().map(|(_, value, _)| *value).collect()
        }

        #[test]
        fn r8686001_it_shows_its_next_misss_damage() {
            let mut s = board(json!({ "def": super::super::ID, "faceUp": true }));
            let id = s.card(super::super::ID).id.clone();
            let seen = crate::preview_seen(&s, P1, &id);
            assert!(seen.len() == 1 && seen[0].0.starts_with("take ") && seen[0].0.ends_with(" damage"), "{seen:?}");
            let first = seen[0].1;
            crate::remembering(&mut s, &id, super::super::MISSES_KEY, json!(2));
            crate::remembering(&mut s, &id, super::super::STREAK_KEY, json!(1));
            assert_eq!(values(&s, P2, &id), vec![first + 2 * super::super::RAMP]);
        }
    }
}
