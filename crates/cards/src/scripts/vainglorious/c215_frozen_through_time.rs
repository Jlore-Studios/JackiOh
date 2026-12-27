//! SPEC §8.16 VG #215 Frozen Through Time (R1854000, R1854001, R9022000, R7781005, R9455000, R9686009, R767000).
//! `stages`, each a `byEffect` goal met by its Winter's `cardResolved`, so The First Winter's transform lands first.

use jackioh_engine::effects::{complete_this_quest, next_stage};
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-215";

const FIRST_WINTER: &str = "vainglorious-215-1";
const SECOND_WINTER: &str = "vainglorious-215-2";
const THIRD_WINTER: &str = "vainglorious-215-3";
const FIMBULWINTER: &str = "vainglorious-215-7";

const WINTERS: [(&str, &str); 3] = [
    ("first-winter", FIRST_WINTER),
    ("second-winter", SECOND_WINTER),
    ("third-winter", THIRD_WINTER),
];

const FIRST_STAGE: u32 = 1;
const SECOND_STAGE: u32 = 2;
const LAST_STAGE: u32 = 3;

fn stages(radiant: bool) -> Vec<QuestStage> {
    json_as(json!([
        {
            "name": "The First Winter",
            "goals": [{ "id": WINTERS[0].0, "text": "Survive The First Winter by casting it", "goal": { "kind": "byEffect" } }],
            "reward": { "id": "second", "text": if radiant { "Add The Second Winter, Radiant, to your hand" } else { "Add The Second Winter to your hand" } },
        },
        {
            "name": "The Second Winter",
            "goals": [{ "id": WINTERS[1].0, "text": "Survive The Second Winter by casting it", "goal": { "kind": "byEffect" } }],
            "reward": { "id": "third", "text": if radiant { "Add The Third Winter, Radiant, to your hand" } else { "Add The Third Winter to your hand" } },
        },
        {
            "name": "The Third Winter",
            "goals": [{ "id": WINTERS[2].0, "text": "Survive The Third Winter by casting it", "goal": { "kind": "byEffect" } }],
            "reward": { "id": "fimbulwinter", "text": if radiant { "Tribute this and summon a Radiant Fimbulwinter in its place" } else { "Tribute this and summon Fimbulwinter in its place" } },
        },
    ]))
}

fn awaited(me: &CardInstance) -> Option<&'static str> {
    let line = subsystems::quest_memory_of(me)?;
    WINTERS
        .iter()
        .find(|(goal, _)| line.active.iter().any(|id| id == goal) && !line.met.iter().any(|id| id == goal))
        .map(|(_, winter)| *winter)
}

fn survives(ctx: &mut EffectContext<'_>, event: &GameEvent) -> bool {
    let GameEvent::CardResolved { player, def_id, .. } = event else {
        return false;
    };
    *player == ctx.controller && ctx.self_.as_ref().and_then(awaited) == Some(identity_of(def_id))
}

fn add(def_id: &str, radiant: bool) -> Effect {
    add_to_hand(AddToHandArgs {
        def_id: Some(def_id.to_string()),
        radiant: Some(radiant),
        ..AddToHandArgs::default()
    })
}

fn reward(ctx: &mut EffectContext<'_>, event: &GameEvent, radiant: bool) -> Vec<Effect> {
    match subsystems::completed_stage_of(ctx, event) {
        Some(FIRST_STAGE) => vec![add(SECOND_WINTER, radiant), next_stage()],
        Some(SECOND_STAGE) => vec![add(THIRD_WINTER, radiant), next_stage()],
        Some(LAST_STAGE) => {
            let Some(me) = ctx.self_.clone() else {
                return vec![];
            };
            let lane = slot_of(&*ctx.state, &me).map(|slot| slot.lane);
            vec![
                sacrifice(SacrificeArgs {
                    target: TargetSpec::SelfCard,
                    allow_enemy: None,
                }),
                summon(SummonArgs {
                    def_id: Some(FIMBULWINTER.to_string()),
                    lane,
                    radiant: Some(radiant),
                    ..SummonArgs::default()
                }),
            ]
        }
        _ => vec![],
    }
}

fn face(radiant: bool) -> Script {
    Script {
        stages: stages(radiant),
        cry: Some(hook(move |_ctx| vec![add(FIRST_WINTER, radiant)])),
        triggers: vec![
            TriggerDef::new("survived", &[GameEventType::CardResolved], |_ctx, _event| vec![complete_this_quest()])
                .with_when(survives),
            TriggerDef::new("winter-passes", &[GameEventType::QuestCompleted], move |ctx, event| {
                reward(ctx, event, radiant)
            }),
        ],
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
    use jackioh_engine::play_choices::tribute_cost_of;

    /// An attack open keeps the turn alive once the hand is Permafrost (§2.5).
    const KEEPS_THE_TURN: &str = "stand-in (1) 1/1 Rush";

    fn quest(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }], "field": [KEEPS_THE_TURN], "library": filler(8), "mana": 10 },
            "p2": { "hand": [FILLER], "library": filler(8) },
        }));
        s.play(ID, json!({}));
        s
    }

    fn holds(s: &Scenario, def_id: &str) -> Option<CardInstance> {
        s.hand(P1).into_iter().find(|card| card.def_id == def_id)
    }

    #[test]
    fn r9022000_the_radiant_stages_name_radiant_rewards() {
        for (radiant, named) in [(false, 0), (true, 3)] {
            let s = quest(radiant);
            let stages = crate::quest_seen(&s, P2, &s.card(ID).id).stages.expect("its stages");
            assert_eq!(stages.iter().filter(|stage| stage.reward.contains("Radiant")).count(), named, "{stages:?}");
        }
    }

    #[test]
    fn r1854000_base_its_cry_adds_the_first_winter() {
        let s = quest(false);
        let winter = holds(&s, FIRST_WINTER).expect("The First Winter in hand");
        assert!(!winter.radiant);
    }

    #[test]
    fn r7781005_casting_each_winter_adds_the_next() {
        let mut s = quest(false);
        s.play(FIRST_WINTER, json!({}));
        assert!(holds(&s, SECOND_WINTER).is_some(), "The Second Winter follows the First");
        s.play(SECOND_WINTER, json!({}));
        assert!(holds(&s, THIRD_WINTER).is_some(), "The Third Winter follows the Second");
    }

    #[test]
    fn r7781005_a_winter_out_of_turn_meets_nothing() {
        let mut s = scenario(json!({
            "p1": { "hand": [ID, SECOND_WINTER], "field": [KEEPS_THE_TURN], "library": filler(8), "mana": 10 },
            "p2": { "library": filler(8) },
        }));
        s.play(ID, json!({}));
        s.play(SECOND_WINTER, json!({}));
        assert!(holds(&s, THIRD_WINTER).is_none(), "the First stage awaits The First Winter");
    }

    #[test]
    fn r1854000_r9686009_the_third_winter_tributes_it_for_fimbulwinter_in_its_zone() {
        let mut s = quest(false);
        let lane = slot_of(s.state(), s.card(ID)).expect("on the field").lane;
        s.play(FIRST_WINTER, json!({}));
        s.play(SECOND_WINTER, json!({}));
        s.play(THIRD_WINTER, json!({}));
        let there = s.backrow(P1, lane).expect("Fimbulwinter in the quest's zone");
        assert_eq!(there.def_id, FIMBULWINTER);
        assert!(!there.radiant);
        assert_eq!(s.state().active, P2, "R9686009: the turn ends once the Quest is done");
        assert_eq!(def_ids(&s.pile(P1, "graveyard")).iter().filter(|id| **id == ID).count(), 1, "Tributed");
    }

    #[test]
    fn r7781005_radiant_its_winters_are_radiant() {
        let mut s = quest(true);
        assert!(holds(&s, FIRST_WINTER).expect("The First Winter").radiant);
        s.play(FIRST_WINTER, json!({}));
        assert!(holds(&s, SECOND_WINTER).expect("The Second Winter").radiant);
        s.play(SECOND_WINTER, json!({}));
        assert!(holds(&s, THIRD_WINTER).expect("The Third Winter").radiant);
    }

    #[test]
    fn r1854000_radiant_the_third_winter_tributes_it_for_a_radiant_fimbulwinter_in_its_zone() {
        let mut s = quest(true);
        let lane = slot_of(s.state(), s.card(ID)).expect("on the field").lane;
        s.play(FIRST_WINTER, json!({}));
        s.play(SECOND_WINTER, json!({}));
        s.play(THIRD_WINTER, json!({}));
        let there = s.backrow(P1, lane).expect("Fimbulwinter in the quest's zone");
        assert_eq!(there.def_id, FIMBULWINTER);
        assert!(there.radiant, "a Radiant Fimbulwinter");
        assert_eq!(def_ids(&s.pile(P1, "graveyard")).iter().filter(|id| **id == ID).count(), 1, "Tributed");
    }

    #[test]
    fn r9455000_r767000_the_kept_script_passes_by_a_fused_winter() {
        crate::under_kept(ID, crate::history::frozen_through_time_before_9455(), || {
            for fused in [false, true] {
                let mut s = quest(false);
                let winter = holds(&s, FIRST_WINTER).expect("The First Winter in hand").id;
                if fused {
                    s.fuse_in(winter.as_str(), MENACE);
                }
                s.play(winter.as_str(), json!({}));
                assert_eq!(holds(&s, SECOND_WINTER).is_none(), fused);
            }
        });
    }

    #[test]
    fn r9455000_a_fused_first_winter_moves_the_quest() {
        const LAB: &str = "classicplus-031"; // Fusion Lab
        let lab = |seed: i32, fused: bool| {
            let mut s = scenario(json!({
                "seed": format!("fused-winter-{seed}"),
                "p1": { "hand": [ID, LAB], "field": [KEEPS_THE_TURN], "library": filler(8), "mana": 20 },
                "p2": { "hand": [FILLER], "library": filler(8) },
            }));
            s.play(ID, json!({}));
            let winter = holds(&s, FIRST_WINTER).expect("The First Winter in hand").id;
            s.play(LAB, json!({}));
            if fused {
                s.activate(LAB, json!({ "targets": pick::id(&winter) }));
                assert_ne!(s.card(&winter).def_id, FIRST_WINTER);
            }
            (s, winter)
        };
        for fused in [false, true] {
            // The Lab may fuse in a card that asks for a Tribute, which this play does not pay.
            let (mut s, winter) = (0..20)
                .map(|seed| lab(seed, fused))
                .find(|(s, winter)| tribute_cost_of(s.state(), s.card(winter)) == 0)
                .expect("a Lab that fused in a card with no Tribute");
            s.play(winter.as_str(), json!({}));
            assert!(holds(&s, SECOND_WINTER).is_some(), "fused: {fused}");
        }
    }
}
