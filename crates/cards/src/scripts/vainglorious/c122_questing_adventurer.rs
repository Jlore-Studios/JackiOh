//! SPEC §8.16 VG #122 Questing Adventurer (R7781006, R380, R64, R129, R1873003).
//! `summon_random` from [[CARDS#quests]], then `trigger_cry` on what landed.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-122";

fn the_quest(ctx: &EffectContext<'_>, before: &[String]) -> Vec<String> {
    summoned_so_far(ctx)
        .into_iter()
        .filter(|id| {
            !before.contains(id)
                && find_instance(&*ctx.state, id)
                    .is_some_and(|card| tags_of(&*ctx.state, card).contains(&Tag::Quest))
        })
        .take(1)
        .collect()
}

/// R7781006: "Embark on a quest" (Radiant: a Radiant quest), which S #6 Tylannt's base face does too (R7867000).
pub(crate) fn embark(radiant: bool) -> Vec<Effect> {
    embark_after(radiant, Vec::new())
}

/// R7782009: `embark` late in a run that may have summoned a Quest already (VG #193's entry 8): `before`
/// names what it had summoned, so only the Quest summoned here runs its Cry.
pub(crate) fn embark_after(radiant: bool, before: Vec<String>) -> Vec<Effect> {
    vec![
        summon_random(json_as(json!({
            "query": crate::query::quests(),
            "radiant": radiant,
        }))),
        for_each_card(ForEachCardArgs {
            cards: Arc::new(move |ctx: &mut EffectContext<'_>| the_quest(ctx, &before)),
            each: Arc::new(|instance_id: &str| trigger_cry(json_as(json!({ "instanceId": instance_id })))),
        }),
    ]
}

fn face(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |_ctx| embark(radiant))),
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
