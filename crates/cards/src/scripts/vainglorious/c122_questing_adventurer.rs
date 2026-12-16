//! SPEC §8.16 VG #122 Questing Adventurer (R7781006, R380, R64, R129, R1873003).
//! One `summon_random` from the Quests pool ([[CARDS#quests]]) into its controller's backrow (R64; with no
//! open zone, nothing, R129), then that Quest's Cry, run as itself (R1873003): the quest line opened as it
//! entered. The Radiant face's Quest is Radiant.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-122";

fn the_quest(ctx: &EffectContext<'_>) -> Vec<String> {
    summoned_so_far(ctx)
        .into_iter()
        .filter(|id| {
            find_instance(&*ctx.state, id)
                .is_some_and(|card| tags_of(&*ctx.state, card).contains(&Tag::Quest))
        })
        .take(1)
        .collect()
}

fn face(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |_ctx| {
            vec![
                summon_random(json_as(json!({
                    "query": crate::query::quests(),
                    "radiant": radiant,
                }))),
                for_each_card(ForEachCardArgs {
                    cards: Arc::new(|ctx: &mut EffectContext<'_>| the_quest(ctx)),
                    each: Arc::new(|instance_id: &str| trigger_cry(json_as(json!({ "instanceId": instance_id })))),
                }),
            ]
        })),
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

    const FROZEN_THROUGH_TIME: &str = "vainglorious-215";
    const FIRST_WINTER: &str = "vainglorious-215-1";

    fn embark_on(seed: &str, radiant: bool) -> (Scenario, Option<CardInstance>) {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [{ "def": ID, "radiant": radiant }], "library": filler(8) },
            "p2": { "library": filler(8) },
        }));
        s.play(ID, json!({}));
        let quest = (1..=UNIT_ZONES)
            .filter_map(|lane| s.backrow(P1, lane))
            .find(|card| tags_of(s.state(), card).contains(&Tag::Quest));
        (s, quest)
    }

    fn embark(radiant: bool) -> CardInstance {
        embark_on("questing", radiant).1.expect("a Quest in the backrow")
    }

    #[test]
    fn r7781006_base_it_summons_a_quest_from_the_pool() {
        let quest = embark(false);
        let pool = crate::query::pool_ids(&crate::query::quests());
        assert!(pool.contains(&quest.def_id), "{} is a Quest of the pool", quest.def_id);
        assert!(!quest.radiant);
        assert!(subsystems::quest_memory_of(&quest).is_some(), "its line opened as it entered");
    }

    #[test]
    fn r7781006_radiant_the_quest_is_radiant() {
        assert!(embark(true).radiant);
    }

    #[test]
    fn r1873003_it_runs_the_quests_cry() {
        let _held = preview_sets(&[SetName::Vainglorious]);
        let seed = seed_where("questing", |seed| {
            embark_on(seed, false).1.is_some_and(|quest| quest.def_id == FROZEN_THROUGH_TIME)
        });
        let (s, _) = embark_on(&seed, false);
        assert!(s.hand(P1).iter().any(|card| card.def_id == FIRST_WINTER), "Frozen Through Time's Cry ran");
    }

    #[test]
    fn r129_with_no_open_backrow_zone_nothing_is_summoned() {
        let walls: Vec<&str> = vec!["stand-in (1) Trap"; UNIT_ZONES as usize];
        let mut s = scenario(json!({
            "p1": { "hand": [ID], "backrow": walls, "library": filler(4) },
            "p2": { "library": filler(4) },
        }));
        s.play(ID, json!({}));
        let quests = (1..=UNIT_ZONES)
            .filter_map(|lane| s.backrow(P1, lane))
            .filter(|card| tags_of(s.state(), card).contains(&Tag::Quest))
            .count();
        assert_eq!(quests, 0);
    }
}
