//! SPEC §8.16 VG #77 Potion of Madness (R5865702, R81, R171, R174, R803, R4205000).
//! Steal a Unit whose Attack is at most `attack` (no open zone destroys it); it gains Rush for good, and goes
//! back to its owner at the end of the turn (R5865702).

use jackioh_engine::effects::{DelayArgs, delay, give_control, instance_of, steal};
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-077";

const WEAK_ENOUGH: &str = "madnessAttack";
const GIVE_BACK: &str = "giveBack";
const UNIT_KEY: &str = "instanceId";

fn weak_enough() -> TargetCheck {
    target_check(|args| {
        let limit = param(&args, "attack");
        args.candidate
            .and_then(|unit| current_stats(args.state, unit))
            .is_some_and(|stats| stats.attack <= limit)
    })
}

fn madness() -> Script {
    Script {
        targets: vec![TargetDecl::target(
            1,
            1,
            json!({ "side": "enemy", "of": ["unit"], "check": WEAK_ENOUGH }),
        )],
        target_checks: IndexMap::from([(WEAK_ENOUGH, weak_enough())]),
        cry: Some(hook(|ctx| {
            let Some(unit) = instance_of(ctx, &TargetSpec::Chosen { index: None }) else {
                return Vec::new();
            };
            let id = unit.id;
            vec![
                steal(json_as(json!({ "instanceId": id }))),
                grant_keyword(json_as(json!({
                    "target": { "of": "instance", "instanceId": id },
                    "keyword": { "kind": "Rush" },
                }))),
                delay(DelayArgs {
                    at: json_as(json!({ "phase": "end", "player": "turn" })),
                    step: GIVE_BACK.to_string(),
                    hook: None,
                    data: Some(IndexMap::from([(
                        UNIT_KEY.to_string(),
                        Value::String(id.clone()),
                    )])),
                    watch: Some(id),
                    next: None,
                    mark: None,
                    hand_watch: None,
                    turns: None,
                    label: None,
                }),
            ]
        })),
        // R5865702: only while it stands on its stealer's side.
        delayed: Some(hook(|ctx| {
            let Some(id) = ctx.data.get(UNIT_KEY).and_then(Value::as_str).map(str::to_string) else {
                return Vec::new();
            };
            let stolen = active_units_of(&*ctx.state, ctx.controller)
                .iter()
                .any(|unit| unit.id == id && unit.owner != ctx.controller);
            if stolen {
                vec![give_control(json_as(json!({ "instanceId": id })))]
            } else {
                Vec::new()
            }
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    // The faces differ in the declared `attack`.
    CardScripts {
        base: madness(),
        radiant: madness(),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const SMALL: &str = "stand-in (1) 2/5";
    const MID: &str = "stand-in (1) 4/5";
    const BIG: &str = "stand-in (1) 5/5";

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER] },
            "p2": { "hand": [FILLER], "field": [SMALL, MID, BIG] },
        }))
    }

    fn has_rush(s: &Scenario, unit: &CardInstance) -> bool {
        unit_has(s.state(), s.card(unit), KeywordKind::Rush)
    }

    #[test]
    fn r5865702_it_steals_a_2_attack_unit_with_rush_and_gives_it_back_at_end_of_turn() {
        let mut s = board(false);
        let small = s.unit_at(P2, 1);
        s.play(ID, json!({ "targets": pick::instance(&small) }));
        assert_eq!(s.card(&small).controller, P1);
        assert!(has_rush(&s, &small));
        s.end_turn();
        assert_eq!(s.card(&small).controller, P2);
        s.expect_in_zone(&small, "field");
    }

    #[test]
    fn r5865702_a_unit_above_the_limit_is_refused() {
        let mut s = board(false);
        let mid = s.unit_at(P2, 2);
        s.expect_refused(|s| s.play(ID, json!({ "targets": pick::instance(&mid) })));
    }

    #[test]
    fn r5865702_radiant_takes_a_4_attack_unit_but_not_a_5() {
        let mut s = board(true);
        let big = s.unit_at(P2, 3);
        s.expect_refused(|s| s.play(ID, json!({ "targets": pick::instance(&big) })));
        let mid = s.unit_at(P2, 2);
        s.play(ID, json!({ "targets": pick::instance(&mid) }));
        assert_eq!(s.card(&mid).controller, P1);
        assert!(has_rush(&s, &mid));
        s.end_turn();
        assert_eq!(s.card(&mid).controller, P2);
    }

    #[test]
    fn r5865702_the_stolen_unit_may_attack_with_rush() {
        let mut s = board(false);
        let small = s.unit_at(P2, 1);
        s.play(ID, json!({ "targets": pick::instance(&small) }));
        let mid = s.unit_at(P2, 2);
        s.attack(&small, &mid);
        s.expect_stats(&mid, json!({ "health": 3 }));
    }

    #[test]
    fn r5865702_the_rush_stays_after_the_return() {
        let mut s = board(false);
        let small = s.unit_at(P2, 1);
        s.play(ID, json!({ "targets": pick::instance(&small) }));
        s.end_turn();
        assert_eq!(s.card(&small).controller, P2);
        assert!(has_rush(&s, &small), "Rush for good");
    }

    #[test]
    fn r5865702_a_stolen_unit_gone_before_the_end_is_not_given_back() {
        use jackioh_engine::effects::{SacrificeArgs, TargetSpec, sacrifice};
        let mut s = board(false);
        let small = s.unit_at(P2, 1);
        s.play(ID, json!({ "targets": pick::instance(&small) }));
        let target = TargetSpec::Instance { instance_id: small.id.clone() };
        run_as(&mut s, sacrifice(SacrificeArgs { target, allow_enemy: None }), P1);
        s.expect_in_zone(&small, "graveyard");
        s.end_turn();
        s.expect_in_zone(&small, "graveyard");
        assert!(units_on_field_of(s.state(), P2).iter().all(|unit| unit.id != small.id));
    }

    #[test]
    fn r5865702_a_unit_its_owner_took_back_is_left_alone() {
        use jackioh_engine::effects::steal;
        let mut s = board(false);
        let small = s.unit_at(P2, 1);
        s.play(ID, json!({ "targets": pick::instance(&small) }));
        run_as(&mut s, steal(json_as(json!({ "instanceId": small.id }))), P2);
        assert_eq!(s.card(&small).controller, P2);
        s.end_turn();
        assert_eq!(s.card(&small).controller, P2, "no give-back flips it to its stealer");
        s.expect_in_zone(&small, "field");
    }
}
