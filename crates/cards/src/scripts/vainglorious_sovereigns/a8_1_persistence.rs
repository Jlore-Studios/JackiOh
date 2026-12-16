//! SPEC §8.16 VS #A8.1 Persistence, an Artifact (R6063404, R6063203, R4423000, R11, §2.4).
//! A trigger on every `destroyed` that is a Unit's death (`is_unit_death`, R4423000) of a Unit its seat
//! controlled as it died, tokens included: it keeps the dead, by catalog id and whether each died Radiant, on
//! itself (`dead`). At each `deaths`th (5) it adds a copy of one of them, drawn at random by match rng
//! (`do_random_entries`), to its seat's hand and the count starts again (R6063404). The copy wears the face its
//! card died on, Radiant always on the Radiant face; a Unit token's copy may sit in a hand (R11), and a full hand
//! burns it (§2.4).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorioussovereigns-a8-1";

/// The Units counted since the last copy, `{ defId, radiant }` each.
const DEAD: &str = "dead";

fn dead_so_far(ctx: &EffectContext<'_>) -> Vec<Value> {
    recalled(ctx, DEAD)
        .and_then(|dead| dead.as_array().cloned())
        .unwrap_or_default()
}

/// A Unit its seat controlled, dying.
fn yours_died(ctx: &mut EffectContext<'_>, event: &GameEvent) -> bool {
    matches!(event, GameEvent::Destroyed { controller, .. } if *controller == ctx.controller)
        && is_unit_death(&*ctx.state, event)
}

fn persistence(radiant: bool) -> Script {
    Script {
        triggers: vec![
            TriggerDef::new("persist", &[GameEventType::Destroyed], move |ctx, event| {
                let GameEvent::Destroyed {
                    def_id,
                    radiant: died_radiant,
                    ..
                } = event
                else {
                    return vec![];
                };
                let mut dead = dead_so_far(ctx);
                dead.push(json!({ "defId": def_id, "radiant": *died_radiant == Some(true) }));
                let needed = usize::try_from(param(&*ctx, "deaths").max(1)).unwrap_or(1);
                if dead.len() < needed {
                    return vec![remember(RememberArgs {
                        key: DEAD.to_string(),
                        value: json!(dead),
                    })];
                }
                let entries = dead
                    .iter()
                    .filter_map(|card| {
                        let def_id = card["defId"].as_str()?.to_string();
                        let copy_radiant = radiant || card["radiant"].as_bool() == Some(true);
                        Some(RandomEntry {
                            label: def_of(Some(&*ctx.state), &def_id).name.clone(),
                            effects: vec![add_to_hand(AddToHandArgs {
                                def_id: Some(def_id),
                                radiant: Some(copy_radiant),
                                ..AddToHandArgs::default()
                            })],
                        })
                    })
                    .collect();
                vec![
                    remember(RememberArgs {
                        key: DEAD.to_string(),
                        value: json!([]),
                    }),
                    do_random_entries(DoRandomEntriesArgs { entries, count: 1 }),
                ]
            })
            .with_when(yours_died),
        ],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: persistence(false),
        radiant: persistence(true),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::P1;
    use jackioh_engine::testkit::*;

    use super::{DEAD, ID};
    use crate::scenario;

    /// Twisting Nether: "Destroy all permanents."
    const NETHER: &str = "core-088";
    const VANILLA: &str = "core-008";
    const RAT: &str = "vainglorioussovereigns-008-1";
    const DINO: &str = "vainglorioussovereigns-001-1";

    /// p1 holds Persistence and these Units, p2 three of its own, and p1 casts Twisting Nether.
    fn nethered(radiant: bool, units: &[&str]) -> Scenario {
        let field: Vec<Value> = units
            .iter()
            .enumerate()
            .map(|(at, def)| json!({ "def": def, "lane": at + 1 }))
            .collect();
        let mut s = scenario(json!({
            "seed": "persistence",
            "p1": {
                "hand": [NETHER],
                "library": crate::filler(4),
                "field": field,
                "artifacts": [{ "def": ID, "radiant": radiant }],
                "mana": 10,
            },
            "p2": { "library": crate::filler(4), "field": [VANILLA, VANILLA, VANILLA] },
        }));
        s.play(NETHER, json!({}));
        s
    }

    fn counted(s: &Scenario) -> usize {
        artifacts_of(s.state(), P1)[0]
            .memory
            .get(DEAD)
            .and_then(Value::as_array)
            .map_or(0, Vec::len)
    }

    mod base {
        use super::*;

        #[test]
        fn r6063404_the_fifth_death_adds_a_copy_of_one_of_the_five() {
            let mut s = nethered(false, &[VANILLA, RAT, DINO, VANILLA, RAT]);
            let hand = s.hand(P1);
            assert_eq!(hand.len(), 1, "one copy");
            assert!([VANILLA, RAT, DINO].contains(&hand[0].def_id.as_str()), "{}", hand[0].def_id);
            assert!(!hand[0].radiant);
            assert_eq!(counted(&s), 0, "the count starts again");
            s.expect_in_zone(hand[0].id.as_str(), "hand");
        }

        #[test]
        fn r6063404_four_deaths_add_nothing_and_the_opponents_never_count() {
            let s = nethered(false, &[VANILLA, RAT, DINO, VANILLA]);
            assert!(s.hand(P1).is_empty());
            assert_eq!(counted(&s), 4, "p2's three are not its seat's");
        }

        #[test]
        fn r6063404_the_pick_spans_the_five() {
            // Over seeds, a lone Dino among four Rats is sometimes the copy, the Rats other times.
            let mut picked = std::collections::BTreeSet::new();
            for seed in 0..30 {
                let field: Vec<Value> = [DINO, RAT, RAT, RAT, RAT]
                    .iter()
                    .enumerate()
                    .map(|(at, def)| json!({ "def": def, "lane": at + 1 }))
                    .collect();
                let mut s = scenario(json!({
                    "seed": format!("persistence-{seed}"),
                    "p1": {
                        "hand": [NETHER],
                        "library": crate::filler(4),
                        "field": field,
                        "artifacts": [{ "def": ID }],
                        "mana": 10,
                    },
                    "p2": { "library": crate::filler(4) },
                }));
                s.play(NETHER, json!({}));
                picked.insert(s.hand(P1)[0].def_id.clone());
            }
            assert_eq!(picked.len(), 2, "{picked:?}");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r6063404_the_copy_is_radiant() {
            let s = nethered(true, &[VANILLA, RAT, DINO, VANILLA, RAT]);
            let hand = s.hand(P1);
            assert_eq!(hand.len(), 1);
            assert!(hand[0].radiant);
        }
    }
}
