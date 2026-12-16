//! SPEC §8.16 VG #121 Cull (R5865100, R7775006, R7769002, R1854000, R1854001, R78).
//! A one-stage Quest (R1854000) whose goal its own count completes (`byEffect`, R1854001): each Unit its
//! controller destroys (R7769002's killer) gives `credits` and heals their hero `heal`, and the `kills`th
//! completes it (R7775006). The reward gains `reward` Credits, then sacrifices it past Indestructible.

use jackioh_engine::effects::{GainMarketCreditsArgs, complete_this_quest, gain_market_credits, remember};
use jackioh_engine::market_auras::{destroyed_a_unit, destroyer_of};
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-121";

/// Its memory key: the Units its controller has destroyed while it stood (R78).
const KILLS: &str = "cullKills";

fn stages() -> Vec<QuestStage> {
    json_as(json!([{
        "name": "Cull",
        "goals": [{ "id": "cull", "text": "Destroy Units", "goal": { "kind": "byEffect" } }],
        "reward": { "id": "culled", "text": "Gain Credits, then Tribute this" },
    }]))
}

fn kills(ctx: &EffectContext<'_>) -> i32 {
    recalled(ctx, KILLS)
        .and_then(|value| value.as_i64())
        .and_then(|value| i32::try_from(value).ok())
        .unwrap_or(0)
}

/// R7775006: a Unit its controller destroys.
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
        if count == param(ctx, "kills") {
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

#[cfg(test)]
mod tests {
    use super::{ID, KILLS};
    use crate::testing::*;

    const BIG: &str = "stand-in (1) 9/9";
    const HEALTH: i32 = 20;

    /// p1's Cull stands, p1's 9/9 is ready and p2 holds a 4/4; p1 has destroyed `already` Units.
    fn cull(radiant: bool, already: i32) -> Scenario {
        let mut s = scenario(json!({
            "seed": "cull",
            "p1": {
                "hand": [card_spec(ID, radiant), HIT_JOB, FILLER],
                "field": [BIG],
                "library": crate::filler(3),
                "mana": 10,
                "health": HEALTH,
            },
            "p2": { "hand": [FILLER], "field": [VANILLA], "library": crate::filler(3) },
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
}
