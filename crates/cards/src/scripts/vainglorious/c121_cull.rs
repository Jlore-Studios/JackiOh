//! SPEC §8.16 VG #121 Cull (R5865100, R7775006, R7769002, R8974001, R1854000, R1854001, R9022000, R78,
//! R767000). A one-stage Quest (R1854000) whose goal its own count completes (`byEffect`, R1854001): each
//! Unit its controller destroys (R7769002's killer, a token that died killing it included, R8974001) gives
//! `credits` and heals their hero `heal`, and the `kills`th completes it (R7775006); the view shows the
//! count (R9022000). The reward gains `reward` Credits, then sacrifices it past Indestructible.
//! `history::cull_before_8974` keeps the killer's reading before #8974 for replays.

use jackioh_engine::effects::{GainMarketCreditsArgs, complete_this_quest, gain_market_credits, remember};
use jackioh_engine::market_auras::{destroyed_a_unit, destroyer_of};
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-121";

const KILLS: &str = "cullKills";
const GOAL: &str = "cull";

fn stages() -> Vec<QuestStage> {
    json_as(json!([{
        "name": "Cull",
        "goals": [{ "id": GOAL, "text": "Destroy {kills|Unit|Units}", "goal": { "kind": "byEffect", "counted": { "remembered": KILLS, "param": "kills" } } }],
        "reward": { "id": "culled", "text": "Gain {reward} Credits, then Tribute this" },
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
        if count == goal || (count > goal && ctx.self_.as_ref().is_some_and(goal_open)) {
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
    use jackioh_engine::effects::fuse_cards;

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

    /// A 1/1 unit token.
    const TOKEN: &str = "core-t-felinor";

    /// P1's `mine` attacks P2's `theirs` with Cull out one kill in and P1 hurt; both die. P1's Credits, healing
    /// and kills counted since.
    fn traded(radiant: bool, mine: &str, theirs: &str) -> (i32, i32, i64) {
        let mut s = scenario(json!({
            "seed": "cull-trade",
            "p1": {
                "hand": [card_spec(ID, radiant), FILLER],
                "field": [mine],
                "library": crate::filler(3),
                "mana": 10,
                "health": HEALTH,
            },
            "p2": { "hand": [FILLER], "field": [theirs], "library": crate::filler(3) },
        }));
        s.play(ID, json!({}));
        s.card_mut(ID).memory.insert(KILLS.to_string(), json!(1));
        s.state_mut().players[P1].hero.health = HEALTH - 5;
        for seat in [P1, P2] {
            let id = s.unit_at(seat, 1).id;
            s.card_mut(&id).damage = s.stats(&id).health - 1;
        }
        strike(&mut s);
        assert!([P1, P2].iter().all(|seat| s.unit(*seat, 1).is_none()), "PREMISE: both die");
        let counted = s.card(ID).memory[KILLS].as_i64().expect("a count") - 1;
        let healed = s.state().players[P1].hero.health - (HEALTH - 5);
        (market_credits_of(s.state(), P1), healed, counted)
    }

    #[test]
    fn r8974001_a_tokens_last_kill_pays_heals_and_counts() {
        assert_eq!(traded(false, TOKEN, TOKEN), (2, 1, 1));
        assert_eq!(traded(true, TOKEN, TOKEN), (5, 2, 1));
        assert_eq!(traded(false, VANILLA, VANILLA), (2, 1, 1), "as an ordinary trade does");
    }

    #[test]
    fn r8974001_the_opponents_tokens_last_kill_pays_you_only_for_your_own() {
        // Theirs kills yours and dies to it: only your Unit's kill is yours.
        assert_eq!(traded(false, VANILLA, TOKEN), (2, 1, 1));
    }

    #[test]
    fn r8974001_r767000_the_kept_script_plays_as_before() {
        for radiant in [false, true] {
            crate::under_kept(ID, crate::history::cull_before_8974(), || {
                assert_eq!(traded(radiant, TOKEN, TOKEN), (0, 0, 0));
            });
        }
        crate::under_kept(ID, crate::history::cull_before_8974(), || {
            assert_eq!(traded(false, VANILLA, VANILLA), (2, 1, 1));
        });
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

    #[test]
    fn r7775006_a_fused_cull_past_its_goal_completes_no_other_cards_quest() {
        const IN_TOO_DEEP: &str = "classic-090";
        // The tenth kill completes the open quest, whosever it is (R1854001); a later one completes none.
        for (already, done) in [(9, 1), (10, 0)] {
            let up = |def: &str| json!({ "def": def, "faceUp": true });
            let mut s = scenario(json!({
                "seed": "cull-fused",
                "p1": { "field": [BIG], "backrow": [up(IN_TOO_DEEP), up(ID)], "library": crate::filler(3) },
                "p2": { "field": [VANILLA], "library": crate::filler(3) },
            }));
            let (kept, onto) = (s.card(IN_TOO_DEEP).id.clone(), s.card(ID).id.clone());
            let fuse = fuse_cards(json_as(json!({ "targetInstanceId": kept, "instanceIds": [onto] })));
            crate::run_as(&mut s, fuse, P1);
            // R102: Cull is the fused card's first part, and counts under its own key.
            s.card_mut(&kept).memory.insert(format!("{KILLS}@0"), json!(already));
            strike(&mut s);
            assert_eq!(market_credits_of(s.state(), P1), 2, "PREMISE: Cull counted the kill");
            let line = subsystems::quest_memory_of(s.card(&kept)).expect("In Too Deep's quests");
            assert_eq!(line.done.len(), done, "from {already} kills");
        }
    }

    /// The open quest's words, progress and goal, the same to both seats, and its reward's.
    fn shown(s: &Scenario, id: &str) -> (String, i32, i32, String) {
        let line = crate::quest_seen(s, P1, id);
        assert_eq!(line, crate::quest_seen(s, P2, id), "both seats see it");
        let stage = line.stages.as_ref().and_then(|stages| stages.iter().find(|stage| stage.name == "Cull"));
        let stage = stage.expect("Cull's stage");
        let open = &line.open[0];
        assert_eq!((&stage.goals, &stage.reward), (&vec![open.text.clone()], &open.rewards[0].text));
        (open.text.clone(), open.progress, open.goal, stage.reward.clone())
    }

    #[test]
    fn r9022000_seven_kills_show_7_of_10_to_both_seats() {
        for (radiant, reward) in [(false, 50), (true, 120)] {
            let s = cull(radiant, 7);
            let reward = format!("Gain {reward} Credits, then Tribute this");
            assert_eq!(shown(&s, &s.card(ID).id), ("Destroy 10 Units".to_string(), 7, 10, reward));
        }
    }

    #[test]
    fn r9022000_a_tuned_goal_shows_everywhere_and_caps_the_count() {
        let mut s = cull(false, 10);
        step_param(s.card_mut(ID), "kills", -1);
        step_param(s.card_mut(ID), "reward", 1);
        let reward = "Gain 51 Credits, then Tribute this".to_string();
        assert_eq!(shown(&s, &s.card(ID).id), ("Destroy 9 Units".to_string(), 9, 9, reward));
        s.expect_in_zone(ID, "field");
        step_param(s.card_mut(ID), "kills", -9);
        assert_eq!(shown(&s, &s.card(ID).id).0, "Destroy 1 Unit");
    }

    #[test]
    fn r9022000_a_fused_cull_shows_its_own_count_however_deep() {
        const OTHERS: [&str; 2] = ["classic-023", "core-046"];
        let up = |def: &str| json!({ "def": def, "faceUp": true });
        let mut s = scenario(json!({
            "seed": "cull-fused-count",
            "p1": { "field": [BIG, BIG, BIG], "backrow": [up(ID), up(OTHERS[0]), up(OTHERS[1])], "library": crate::filler(3) },
            "p2": { "field": [VANILLA, VANILLA, VANILLA], "library": crate::filler(3) },
        }));
        let id = s.card(ID).id.clone();
        let others = OTHERS.map(|def| s.card(def).id.clone());
        step_param(s.card_mut(&id), "kills", -1);
        for lane in 1..=3 {
            let big = s.unit_at(P1, lane).id;
            s.attack(&big, s.unit_at(P2, lane));
            let reward = "Gain 50 Credits, then Tribute this".to_string();
            assert_eq!(shown(&s, &id), ("Destroy 9 Units".to_string(), lane, 9, reward), "{}", s.card(&id).def_id);
            if let Some(other) = others.get(lane as usize - 1) {
                let fuse = fuse_cards(json_as(json!({ "targetInstanceId": id, "instanceIds": [other] })));
                crate::run_as(&mut s, fuse, P1);
                assert!(s.card(&id).memory.keys().any(|key| key.starts_with("cullKills@")), "PREMISE: fused");
            }
        }
    }

    #[test]
    fn r9022000_the_opening_report_agrees_with_the_badge() {
        let s = cull(false, 0);
        let reports: Vec<(i32, i32)> = s
            .events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::QuestProgressed { progress, goal, .. } => Some((*progress, *goal)),
                _ => None,
            })
            .collect();
        assert_eq!(reports, vec![(0, 10)]);
    }
}
