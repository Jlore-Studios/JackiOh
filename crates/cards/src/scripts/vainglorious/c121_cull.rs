//! SPEC §8.16 VG #121 Cull (R5865100, R7775006, R7769002, R1854000, R1854001, R78).
//! A one-stage Quest (R1854000) whose goal its own count completes (`byEffect`, R1854001): each Unit its
//! controller destroys (R7769002's killer) gives `credits` and heals their hero `heal`, and the `kills`th
//! completes it (R7775006). The reward gains `reward` Credits, then sacrifices it past Indestructible.

use jackioh_engine::effects::{GainMarketCreditsArgs, complete_this_quest, gain_market_credits, remember};
use jackioh_engine::market_auras::{destroyed_a_unit, destroyer_of};
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-121";

const KILLS: &str = "cullKills";
const GOAL: &str = "cull";

fn stages() -> Vec<QuestStage> {
    json_as(json!([{
        "name": "Cull",
        "goals": [{ "id": GOAL, "text": "Destroy Units", "goal": { "kind": "byEffect" } }],
        "reward": { "id": "culled", "text": "Gain Credits, then Tribute this" },
    }]))
}

fn kills(ctx: &EffectContext<'_>) -> i32 {
    recalled(ctx, KILLS)
        .and_then(|value| value.as_i64())
        .and_then(|value| i32::try_from(value).ok())
        .unwrap_or(0)
}

fn goal_open(me: &CardInstance) -> bool {
    subsystems::quest_memory_of(me)
        .is_some_and(|line| line.active.iter().any(|id| id == GOAL) && !line.met.iter().any(|id| id == GOAL))
}

fn on_kill() -> TriggerDef {
    TriggerDef::new("cull-kill", &[GameEventType::Destroyed], |ctx, _event| {
        let count = kills(ctx) + 1;
        let mut effects = vec![
            gain_market_credits(GainMarketCreditsArgs {
                amount: param(ctx, "credits"),
                player: None,
            }),
            heal(json_as(json!({ "target": { "of": "selfHero" }, "amount": param(ctx, "heal") }))),
            remember(json_as(json!({ "key": KILLS, "value": count }))),
        ];
        let goal = param(ctx, "kills");
        // Past the goal only its own open goal completes: fused, the same kill would complete another card's.
        if count == goal || (count > goal && MODE() && ctx.self_.as_ref().is_some_and(goal_open)) {
            effects.push(complete_this_quest());
        }
        effects
    })
    .with_when(|ctx, event| {
        destroyed_a_unit(ctx.state, event) && destroyer_of(ctx.state, event) == Some(ctx.controller)
    })
}

fn rewarded() -> TriggerDef {
    TriggerDef::new("cull-reward", &[GameEventType::QuestCompleted], |ctx, event| {
        if subsystems::completed_stage_of(ctx, event).is_none() {
            return vec![];
        }
        vec![
            gain_market_credits(GainMarketCreditsArgs {
                amount: param(ctx, "reward"),
                player: None,
            }),
            sacrifice(json_as(json!({ "target": { "of": "self" } }))),
        ]
    })
}

pub fn script() -> CardScripts {
    let base = Script {
        stages: stages(),
        triggers: vec![on_kill(), rewarded()],
        ..Script::default()
    };
    // The Radiant face's larger numbers are its params.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

thread_local!{pub static M: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };}
#[allow(non_snake_case)]
fn MODE()->bool{M.with(|m|m.get())}

#[cfg(test)]
mod tests {
    #[test]
    fn zz_diff() {
        use jackioh_engine::effects::fuse_cards;
        for other in ["classic-090","vainglorious-199","vainglorious-096","vainglorious-200","vainglorious-215","stinkyscape-112","stinkyscape-007",ID] {
            for kept_cull in [false,true] { for sweep in [false,true] { for rad in [false,true] {
                let mut outs=vec![];
                for mode in [false,true] {
                    super::M.with(|m|m.set(mode));
                    let mut s = scenario(json!({"seed":"d","p1":{"hand":[FLAME_STRIKE],"field":[BIG,BIG,BIG,BIG],"backrow":[card_spec(other,rad),card_spec(ID,rad)],"library":crate::filler(9),"mana":10},
                        "p2":{"field":[VANILLA,VANILLA,VANILLA,VANILLA],"library":crate::filler(9)}}));
                    let ids:Vec<String>=s.state().players[P1].backrow.iter().flatten().map(|c|c.id.clone()).collect();
                    let (k,o)=if kept_cull {(1,0)} else {(0,1)};
                    if ids.len()<2 {outs.push(format!("no backrow {ids:?}"));continue}
                    let effect = fuse_cards(json_as(json!({"targetInstanceId":ids[k],"instanceIds":[ids[o]]})));
                    crate::run_as(&mut s, effect, P1);
                    if let Some(c)=s.state_mut().players[P1].backrow.iter_mut().flatten().next() { c.memory.insert(KILLS.to_string(),json!(9)); }
                    let mut out=String::new();
                    let r=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||{
                        if sweep { s.play(FLAME_STRIKE,json!({})); }
                        else { for l in 1..=3 { let b=s.unit_at(P1,l).id; let t=s.unit_at(P2,l); s.attack(&b,t);
                          if s.state().pending.is_some() {break} } }
                    }));
                    let c=s.state().players[P1].backrow.iter().flatten().map(|c|format!("{} {:?}",c.def_id,c.memory)).collect::<Vec<_>>();
                    out+=&format!("ok={} credits={} {:?} pend={}",r.is_ok(),market_credits_of(s.state(),P1),c,s.state().pending.is_some());
                    outs.push(out);
                }
                println!("{} {other} keptcull={kept_cull} sweep={sweep} rad={rad}\n   {}\n   {}", if outs[0]==outs[1]{"SAME"}else{"DIFF"},outs[0],outs[1]);
            }}}
        }
    }

    use super::{ID, KILLS};
    use crate::testing::*;

    const BIG: &str = "stand-in (1) 9/9";
    const HEALTH: i32 = 20;
    /// 5 damage to each enemy Unit.
    const FLAME_STRIKE: &str = "stinkyscape-011-3";

    fn cull(radiant: bool, already: i32) -> Scenario {
        cull_against(radiant, already, json!([VANILLA]))
    }

    fn cull_against(radiant: bool, already: i32, enemies: Value) -> Scenario {
        let mut s = scenario(json!({
            "seed": "cull",
            "p1": {
                "hand": [card_spec(ID, radiant), HIT_JOB, FLAME_STRIKE, FILLER],
                "field": [BIG],
                "library": crate::filler(3),
                "mana": 10,
                "health": HEALTH,
            },
            "p2": { "hand": [FILLER], "field": enemies, "library": crate::filler(3) },
        }));
        s.play(ID, json!({}));
        let cull = s.card(ID).id.clone();
        if already > 0 {
            let card = s.state_mut().players[P1].backrow.iter_mut().flatten().find(|card| card.id == cull);
            card.expect("Cull stands").memory.insert(KILLS.to_string(), json!(already));
        }
        s
    }

    fn strike(s: &mut Scenario) {
        let big = s.unit_at(P1, 1).id;
        s.attack(&big, s.unit_at(P2, 1));
    }

    fn each_kill_pays(radiant: bool, credits: i32, heal: i32) {
        let mut s = cull(radiant, 0);
        s.state_mut().players[P1].hero.health = HEALTH - heal;
        strike(&mut s);
        assert_eq!(market_credits_of(s.state(), P1), credits);
        s.expect_health(P1, HEALTH);
        s.expect_in_zone(ID, "field");
    }

    fn the_tenth_kill_rewards_and_tributes_it(radiant: bool, credits: i32, reward: i32) {
        let mut s = cull(radiant, 9);
        strike(&mut s);
        assert_eq!(market_credits_of(s.state(), P1), credits + reward);
        s.expect_in_zone(ID, "graveyard");
    }

    #[test]
    fn r7775006_base_each_unit_you_destroy_gives_2_credits_and_heals_1() {
        each_kill_pays(false, 2, 1);
    }

    #[test]
    fn r7775006_radiant_each_unit_you_destroy_gives_5_credits_and_heals_2() {
        each_kill_pays(true, 5, 2);
    }

    #[test]
    fn r7775006_base_the_tenth_gives_50_credits_then_tributes_it() {
        the_tenth_kill_rewards_and_tributes_it(false, 2, 50);
    }

    #[test]
    fn r7775006_radiant_the_tenth_gives_120_credits_then_tributes_it() {
        the_tenth_kill_rewards_and_tributes_it(true, 5, 120);
    }

    #[test]
    fn r7775006_a_destroy_effect_is_no_ones_kill_and_counts_nothing() {
        let mut s = cull(false, 9);
        let unit = s.unit_at(P2, 1).id;
        s.play(HIT_JOB, pick::targets(pick::id(&unit)));
        assert_eq!(market_credits_of(s.state(), P1), 0);
        s.expect_in_zone(ID, "field");
    }

    #[test]
    fn r7775006_a_goal_lowered_to_the_count_completes_on_the_next_kill() {
        let mut s = cull(false, 9);
        step_param(s.card_mut(ID), "kills", -1);
        s.play(HIT_JOB, pick::targets(pick::id(&s.unit_at(P1, 1).id)));
        assert_eq!(market_credits_of(s.state(), P1), 0, "the lowered goal alone pays nothing");
        s.expect_in_zone(ID, "field");

        s.play(FLAME_STRIKE, json!({}));
        assert_eq!(market_credits_of(s.state(), P1), 2 + 50);
        s.expect_in_zone(ID, "graveyard");
    }

    #[test]
    fn r7775006_a_sweep_past_the_goal_pays_the_reward_once() {
        for steps in [0, -1] {
            let mut s = cull_against(false, 9, json!([VANILLA, VANILLA, VANILLA]));
            step_param(s.card_mut(ID), "kills", steps);
            s.play(FLAME_STRIKE, json!({}));
            assert!((1..=3).all(|lane| s.unit(P2, lane).is_none()), "PREMISE: all three die");
            assert_eq!(market_credits_of(s.state(), P1), 3 * 2 + 50, "each kill pays, the reward once ({steps})");
            s.expect_in_zone(ID, "graveyard");
        }
    }
}
