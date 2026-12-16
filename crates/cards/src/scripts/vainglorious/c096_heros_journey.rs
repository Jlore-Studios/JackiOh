//! SPEC §8.16 VG #96 Hero's Journey (R1854000, R1854001, R7760011, R7781007, R7781008).
//! A staged quest (S #112's `stages`). Each Disciple it adds is drawn from [[CARDS#disciples]] of the stage's
//! rarity, added by E5's "take it from wherever" (R7760011), and remembered; a stage's `byEffect` goal is met
//! when its controller plays or casts a copy of the Heroic card that Disciple is Disciple of
//! (`query::heroic_of`, R7781008). The rewards: an Epic Disciple, a Legendary Disciple, then VG #96.1 The
//! Last Hero, which closes the line. The Radiant face's cards are Radiant.

use jackioh_engine::effects::{RememberArgs, complete_this_quest, next_stage, remember};
use jackioh_engine::prelude::*;

use crate::query::{disciples_of, heroic_of, pool_ids};

pub const ID: &str = "vainglorious-096";
const THE_LAST_HERO: &str = "vainglorious-096-1";

/// The Disciple added last, by catalog id.
const LAST_DISCIPLE_KEY: &str = "lastDisciple";

const GOALS: [&str; 3] = ["first-trial", "second-trial", "last-trial"];
const FIRST_STAGE: u32 = 1;
const SECOND_STAGE: u32 = 2;
const LAST_STAGE: u32 = 3;

fn stages() -> Vec<QuestStage> {
    let goal = |id: &str| {
        json!({ "id": id, "text": "Play the Heroic card of the Disciple it added last", "goal": { "kind": "byEffect" } })
    };
    json_as(json!([
        { "name": "The First Trial", "goals": [goal(GOALS[0])],
          "reward": { "id": "epic", "text": "Add a random Epic Disciple to your hand" } },
        { "name": "The Second Trial", "goals": [goal(GOALS[1])],
          "reward": { "id": "legendary", "text": "Add a random Legendary Disciple to your hand" } },
        { "name": "The Last Trial", "goals": [goal(GOALS[2])],
          "reward": { "id": "last-hero", "text": "Add The Last Hero to your hand" } },
    ]))
}

/// R7781007: one Disciple of `rarity`, drawn, remembered and added (R7760011); none in the pool, nothing.
fn add_disciple(ctx: &mut EffectContext<'_>, rarity: Rarity, radiant: bool) -> Vec<Effect> {
    let pool = pool_ids(&disciples_of(rarity));
    let Some(disciple) = ctx.rng.pick(&pool).cloned() else {
        return vec![];
    };
    vec![
        remember(RememberArgs {
            key: LAST_DISCIPLE_KEY.to_string(),
            value: json!(disciple),
        }),
        add_wherever(AddWhereverArgs {
            def_id: disciple,
            radiant: Some(radiant),
        }),
    ]
}

fn goal_open(me: &CardInstance) -> bool {
    subsystems::quest_memory_of(me).is_some_and(|line| {
        GOALS
            .iter()
            .any(|goal| line.active.iter().any(|id| id == goal) && !line.met.iter().any(|id| id == goal))
    })
}

/// R7781008: its controller's play or cast of the Heroic card of the Disciple it added last.
fn trial_passed(ctx: &mut EffectContext<'_>, event: &GameEvent) -> bool {
    let GameEvent::CardPlayed { player, def_id, .. } = event else {
        return false;
    };
    let heroic = recalled(ctx, LAST_DISCIPLE_KEY)
        .and_then(|value| value.as_str().and_then(heroic_of));
    *player == ctx.controller
        && ctx.self_.as_ref().is_some_and(goal_open)
        && heroic == Some(def_id.as_str())
}

fn reward(ctx: &mut EffectContext<'_>, event: &GameEvent, radiant: bool) -> Vec<Effect> {
    let mut effects = match subsystems::completed_stage_of(ctx, event) {
        Some(FIRST_STAGE) => add_disciple(ctx, Rarity::Epic, radiant),
        Some(SECOND_STAGE) => add_disciple(ctx, Rarity::Legendary, radiant),
        Some(LAST_STAGE) => vec![add_to_hand(AddToHandArgs {
            def_id: Some(THE_LAST_HERO.to_string()),
            radiant: Some(radiant),
            ..AddToHandArgs::default()
        })],
        _ => return vec![],
    };
    effects.push(next_stage());
    effects
}

fn face(radiant: bool) -> Script {
    Script {
        stages: stages(),
        cry: Some(hook(move |ctx| add_disciple(ctx, Rarity::Epic, radiant))),
        triggers: vec![
            TriggerDef::new("trial-passed", &[GameEventType::CardPlayed], |_ctx, _event| vec![complete_this_quest()])
                .with_when(trial_passed),
            TriggerDef::new("journey-goes-on", &[GameEventType::QuestCompleted], move |ctx, event| {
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

    fn journey(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }], "library": filler(8), "mana": 10 },
            "p2": { "hand": [FILLER], "library": filler(8) },
        }));
        s.play(ID, json!({}));
        s
    }

    fn last_disciple(s: &Scenario) -> String {
        s.card(ID).memory.get(LAST_DISCIPLE_KEY).and_then(Value::as_str).expect("a Disciple remembered").to_string()
    }

    fn disciples_in_hand(s: &Scenario) -> Vec<CardInstance> {
        s.hand(P1).into_iter().filter(|card| heroic_of(&card.def_id).is_some()).collect()
    }

    /// Plays the Heroic card the quest awaits, made in hand at (0).
    fn pass_trial(s: &mut Scenario) {
        let heroic = heroic_of(&last_disciple(s)).expect("a Heroic card").to_string();
        let made = jackioh_engine::effects::add_to_hand(AddToHandArgs {
            def_id: Some(heroic.clone()),
            cost_override: Some(0),
            ..AddToHandArgs::default()
        });
        run_as(s, made, P1);
        let card = s.hand(P1).into_iter().rev().find(|card| card.def_id == heroic).expect("made in hand");
        let play = s.plays_of(card.id.as_str()).into_iter().next().expect("a legal play");
        s.act(play, P1, "the awaited Heroic card");
    }

    #[test]
    fn r7781007_base_its_cry_adds_an_epic_disciple() {
        let s = journey(false);
        let added = disciples_in_hand(&s);
        assert_eq!(added.len(), 1);
        assert_eq!(crate::card_def(&added[0].def_id).rarity, Rarity::Epic);
        assert!(!added[0].radiant);
        assert_eq!(added[0].def_id, last_disciple(&s));
    }

    #[test]
    fn r7781008_each_trial_passed_adds_the_next_reward_then_the_last_hero() {
        let mut s = journey(false);
        pass_trial(&mut s);
        assert_eq!(disciples_in_hand(&s).len(), 2, "a second Epic Disciple");
        assert_eq!(crate::card_def(&last_disciple(&s)).rarity, Rarity::Epic);
        pass_trial(&mut s);
        assert_eq!(crate::card_def(&last_disciple(&s)).rarity, Rarity::Legendary);
        pass_trial(&mut s);
        assert!(s.hand(P1).iter().any(|card| card.def_id == THE_LAST_HERO));
    }

    #[test]
    fn r7781008_another_heroic_card_passes_no_trial() {
        let mut s = journey(false);
        let awaited = heroic_of(&last_disciple(&s)).expect("a Heroic card");
        let other = crate::query::DISCIPLE_OF
            .iter()
            .map(|(_, heroic)| *heroic)
            .find(|heroic| *heroic != awaited && *heroic != THE_LAST_HERO)
            .expect("another Heroic card");
        run_as(
            &mut s,
            jackioh_engine::effects::add_to_hand(AddToHandArgs {
                def_id: Some(other.to_string()),
                cost_override: Some(0),
                ..AddToHandArgs::default()
            }),
            P1,
        );
        let card = s.hand(P1).into_iter().rev().find(|card| card.def_id == other).expect("made");
        let play = s.plays_of(card.id.as_str()).into_iter().next().expect("a legal play");
        s.act(play, P1, "another Heroic card");
        assert_eq!(disciples_in_hand(&s).len(), 1, "no reward");
    }

    #[test]
    fn r7781007_radiant_its_disciples_are_radiant() {
        let s = journey(true);
        assert!(disciples_in_hand(&s).iter().all(|card| card.radiant));
    }
}
