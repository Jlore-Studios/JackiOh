//! SPEC §8.14 FvH #161 Plagiarized: Replica Hatchery, a frozen copy of IA #86 (R2195003, R4577000, FV4;
//! §8.13, R5235001).
//! A copy, not a re-export, so later IA patches do not move it.
//! Each end of turn one of its controller's Units, picked at random (R10742014), is copied as R57 copies; the copy
//! is given Brittle, read off `summoned_so_far` as IA #15 reads its Drones. Its own Brittle is catalog data.
//! `script_before_10742` copies the cheapest (R4588001), its copy Brittle 1 on the base face alone (R767000).

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-161";

const BRITTLE: i32 = 1;

fn replica_hatchery(extreme: UnitExtreme, gives_brittle: bool) -> Script {
    Script {
        end_of_turn: Some(hook(move |ctx| {
            let n = param_or(&*ctx, "brittleGain", BRITTLE);
            let mut effects = vec![for_extreme_unit(ForExtremeUnitArgs {
                extreme,
                player: None,
                each: Arc::new(|instance_id: &str| {
                    summon_copy(json_as(json!({
                        "of": { "of": "instance", "instanceId": instance_id },
                        "player": "self",
                    })))
                }),
            })];
            if gives_brittle {
                effects.push(for_each_card(ForEachCardArgs {
                    cards: Arc::new(|ctx| summoned_so_far(ctx)),
                    each: Arc::new(move |instance_id: &str| {
                        give_brittle(json_as(json!({ "instanceId": instance_id, "n": n })))
                    }),
                }));
            }
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: replica_hatchery(UnitExtreme::Any, true),
        radiant: replica_hatchery(UnitExtreme::Any, true),
    }
}

/// R767000: before #10742.
pub fn script_before_10742() -> CardScripts {
    CardScripts {
        base: replica_hatchery(UnitExtreme::Cheapest, true),
        radiant: replica_hatchery(UnitExtreme::Cheapest, false),
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, script_before_10742};
    use crate::testing::*;
    use jackioh_engine::brittle_count::active_brittle_count;

    const CHEAP: &str = "stand-in (1) 2/2";
    const BIG: &str = "stand-in (3) 5/5";
    /// Enough for both Units to be picked.
    const SEEDS: usize = 12;

    fn after_end_of_turn(seed: &str, radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": {
                "field": [CHEAP, BIG],
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true, "lane": 1 }],
                "library": crate::filler(2),
            },
            "p2": { "library": crate::filler(2) },
        }));
        s.end_turn();
        s
    }

    /// The one copy made: its card and its Brittle.
    fn the_copy(s: &Scenario) -> (String, Option<i32>) {
        let units = active_units_of(s.state(), P1);
        assert_eq!(units.len(), 3, "one Unit is copied");
        let copy = units[2];
        for original in &units[..2] {
            assert_eq!(active_brittle_count(original), None, "never the original");
        }
        (copy.def_id.clone(), active_brittle_count(copy))
    }

    fn copies_any_unit_with_brittle(radiant: bool, count: i32) {
        let mut copied = IndexSet::new();
        for n in 0..SEEDS {
            let (def_id, brittle) = the_copy(&after_end_of_turn(&format!("hatchery-{n}"), radiant));
            assert_eq!(brittle, Some(count));
            copied.insert(def_id);
        }
        assert_eq!(copied.len(), 2, "either Unit may be picked: {copied:?}");
    }

    #[test]
    fn r10742014_base_copies_a_random_friendly_unit_with_brittle_2() {
        copies_any_unit_with_brittle(false, 2);
    }

    #[test]
    fn r10742014_radiant_copies_a_random_friendly_unit_with_brittle_4() {
        copies_any_unit_with_brittle(true, 4);
    }

    #[test]
    fn r10742014_it_has_brittle_4_itself() {
        crate::register_all();
        let def = crate::card_def(ID);
        for face in [&def.base, &def.radiant] {
            assert!(face.keywords.contains(&Keyword::Brittle { n: 4 }));
        }
    }

    #[test]
    fn r4588001_r767000_before_10742_it_copied_the_cheapest() {
        crate::register_all();
        crate::under_kept(ID, script_before_10742(), || {
            for n in 0..SEEDS {
                let seed = format!("hatchery-{n}");
                let (def_id, brittle) = the_copy(&after_end_of_turn(&seed, false));
                assert_eq!((def_id.as_str(), brittle.is_some()), (CHEAP, true));
                assert_eq!(the_copy(&after_end_of_turn(&seed, true)), (CHEAP.to_string(), None));
            }
        });
    }
}
