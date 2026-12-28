//! SPEC §8.16 VG #96 Hero's Journey (R1854000, R1854001, R9022000, R9652002, R7781007, R7781008, R9455000, R767000).
//! `stages`; it remembers the Disciple it added last, and `query::heroic_of` names the play each stage awaits.

use jackioh_engine::effects::{RememberArgs, complete_this_quest, next_stage, remember};
use jackioh_engine::prelude::*;

use crate::disciples::add_new;
use crate::query::{disciples_of, heroic_of, pool_ids};

pub const ID: &str = "vainglorious-096";
const THE_LAST_HERO: &str = "vainglorious-096-1";

const LAST_DISCIPLE_KEY: &str = "lastDisciple";

const GOALS: [&str; 3] = ["first-trial", "second-trial", "last-trial"];
const FIRST_STAGE: u32 = 1;
const SECOND_STAGE: u32 = 2;
const LAST_STAGE: u32 = 3;

fn stages(radiant: bool) -> Vec<QuestStage> {
    let goal = |id: &str| {
        json!({ "id": id, "text": "Play the Heroic card of the Disciple it added last", "goal": { "kind": "byEffect" } })
    };
    json_as(json!([
        { "name": "The First Trial", "goals": [goal(GOALS[0])],
          "reward": { "id": "epic", "text": if radiant { "Add a random Radiant Epic Disciple to your hand" } else { "Add a random Epic Disciple to your hand" } } },
        { "name": "The Second Trial", "goals": [goal(GOALS[1])],
          "reward": { "id": "legendary", "text": if radiant { "Add a random Radiant Legendary Disciple to your hand" } else { "Add a random Legendary Disciple to your hand" } } },
        { "name": "The Last Trial", "goals": [goal(GOALS[2])],
          "reward": { "id": "last-hero", "text": if radiant { "Add a Radiant The Last Hero to your hand" } else { "Add The Last Hero to your hand" } } },
    ]))
}

/// How a Disciple comes to hand: `add_new`, or `before_9652`'s `add_wherever`.
pub(crate) type AddCard = fn(&str, bool) -> Effect;

fn add_disciple(ctx: &mut EffectContext<'_>, rarity: Rarity, radiant: bool, add: AddCard) -> Vec<Effect> {
    let pool = pool_ids(&disciples_of(rarity));
    let Some(disciple) = ctx.rng.pick(&pool).cloned() else {
        return vec![];
    };
    let added = add(&disciple, radiant);
    vec![
        remember(RememberArgs {
            key: LAST_DISCIPLE_KEY.to_string(),
            value: json!(disciple),
        }),
        added,
    ]
}

fn goal_open(me: &CardInstance) -> bool {
    subsystems::quest_memory_of(me).is_some_and(|line| {
        GOALS
            .iter()
            .any(|goal| line.active.iter().any(|id| id == goal) && !line.met.iter().any(|id| id == goal))
    })
}

fn trial_passed(ctx: &mut EffectContext<'_>, event: &GameEvent) -> bool {
    let GameEvent::CardPlayed { player, def_id, .. } = event else {
        return false;
    };
    let heroic = recalled(ctx, LAST_DISCIPLE_KEY)
        .and_then(|value| value.as_str().and_then(heroic_of));
    *player == ctx.controller
        && ctx.self_.as_ref().is_some_and(goal_open)
        && heroic == Some(identity_of(def_id))
}

fn reward(ctx: &mut EffectContext<'_>, event: &GameEvent, radiant: bool, add: AddCard) -> Vec<Effect> {
    let mut effects = match subsystems::completed_stage_of(ctx, event) {
        Some(FIRST_STAGE) => add_disciple(ctx, Rarity::Epic, radiant, add),
        Some(SECOND_STAGE) => add_disciple(ctx, Rarity::Legendary, radiant, add),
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

pub(crate) fn face(radiant: bool, add: AddCard) -> Script {
    Script {
        stages: stages(radiant),
        cry: Some(hook(move |ctx| add_disciple(ctx, Rarity::Epic, radiant, add))),
        triggers: vec![
            TriggerDef::new("trial-passed", &[GameEventType::CardPlayed], |_ctx, _event| vec![complete_this_quest()])
                .with_when(trial_passed),
            TriggerDef::new("journey-goes-on", &[GameEventType::QuestCompleted], move |ctx, event| {
                reward(ctx, event, radiant, add)
            }),
        ],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false, add_new),
        radiant: face(true, add_new),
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

    fn pass_trial(s: &mut Scenario) {
        pass_trial_with(s, false);
    }

    /// `fused`: with a Midrange Menace fused into the Heroic card.
    fn pass_trial_with(s: &mut Scenario, fused: bool) {
        let heroic = heroic_of(&last_disciple(s)).expect("a Heroic card").to_string();
        let made = jackioh_engine::effects::add_to_hand(AddToHandArgs {
            def_id: Some(heroic.clone()),
            cost_override: Some(0),
            ..AddToHandArgs::default()
        });
        run_as(s, made, P1);
        let card = s.hand(P1).into_iter().rev().find(|card| card.def_id == heroic).expect("made in hand");
        if fused {
            assert_ne!(s.fuse_in(card.id.as_str(), MENACE).def_id, heroic);
        }
        let play = s.plays_of(card.id.as_str()).into_iter().next().expect("a legal play");
        s.act(play, P1, "the awaited Heroic card");
        // A built Heroic card's option may ask a follow-up (Lyra's zone); the trial takes the first offered.
        while let Some(pending) = s.state().pending.clone() {
            let first = pending.options.first().expect("an offered option").selection.clone();
            s.answer(serde_json::json!([first]));
        }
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
    fn r9652002_its_disciples_are_new_and_the_deck_keeps_its_own() {
        let library: Vec<&str> = crate::query::DISCIPLE_OF.iter().map(|(_, disciple)| *disciple).collect();
        let mut s = scenario(json!({
            "p1": { "hand": [ID], "library": library, "mana": 10 },
            "p2": { "library": filler(4) },
        }));
        s.play(ID, json!({}));
        assert_eq!(s.pile(P1, "library").len(), library.len());
        assert_eq!(disciples_in_hand(&s).iter().map(|card| card.created).collect::<Vec<_>>(), [Some(true)]);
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
            .map(|(heroic, _)| *heroic)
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
    fn r9022000_the_radiant_stages_name_radiant_rewards() {
        for (radiant, named) in [(false, 0), (true, 3)] {
            let s = journey(radiant);
            let stages = crate::quest_seen(&s, P2, &s.card(ID).id).stages.expect("its stages");
            assert_eq!(stages.iter().filter(|stage| stage.reward.contains("Radiant")).count(), named, "{stages:?}");
        }
    }

    #[test]
    fn r7781007_radiant_its_disciples_are_radiant() {
        let s = journey(true);
        assert!(disciples_in_hand(&s).iter().all(|card| card.radiant));
    }

    #[test]
    fn r7781007_radiant_each_trial_passed_adds_radiant_rewards_then_a_radiant_the_last_hero() {
        let mut s = journey(true);
        pass_trial(&mut s);
        let disciples = disciples_in_hand(&s);
        assert_eq!(disciples.len(), 2, "a second Epic Disciple");
        assert_eq!(crate::card_def(&last_disciple(&s)).rarity, Rarity::Epic);
        assert!(disciples.iter().all(|card| card.radiant), "a Radiant Epic Disciple: {disciples:?}");
        pass_trial(&mut s);
        let disciples = disciples_in_hand(&s);
        assert_eq!(crate::card_def(&last_disciple(&s)).rarity, Rarity::Legendary);
        assert!(disciples.iter().all(|card| card.radiant), "a Radiant Legendary Disciple: {disciples:?}");
        pass_trial(&mut s);
        let hero = s.hand(P1).into_iter().find(|card| card.def_id == THE_LAST_HERO).expect("The Last Hero added");
        assert!(hero.radiant, "a Radiant The Last Hero");
    }

    #[test]
    fn r9455000_r767000_the_kept_script_passes_by_a_fused_heroic_card() {
        crate::under_kept(ID, crate::history::heros_journey_before_9455(), || {
            for (fused, held) in [(false, 2), (true, 1)] {
                let mut s = journey(false);
                pass_trial_with(&mut s, fused);
                assert_eq!(disciples_in_hand(&s).len(), held, "fused: {fused}");
            }
        });
    }

    #[test]
    fn r9455000_a_fused_heroic_card_passes_the_trial() {
        for fused in [false, true] {
            let mut s = journey(false);
            pass_trial_with(&mut s, fused);
            assert_eq!(disciples_in_hand(&s).len(), 2, "fused: {fused}");
        }
    }
}
