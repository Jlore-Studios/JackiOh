//! SPEC §8.13 IA #143 Zero-Click (R4577000, R9386000, R767000).
//! Two declared enemy Units (R81, R279: the named plural), each replaced by IA #143.1 where it
//! stands (S C+ T-AI-8's shape, §6.3 Transform); Radiant locks their zones first, so the Processes
//! arrive in locked zones (M #98 Showdown's shape, R15).

use jackioh_engine::effects::{LockArgs, ZoneSpec, lock, transform};
use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-143";

const TOKEN: &str = "infiniteassault-143-1";

fn targets() -> Vec<TargetDecl> {
    vec![TargetDecl {
        aim: Some(TargetAim::Harm),
        ..TargetDecl::target(2, 2, json!({ "side": "enemy", "of": ["unit"] }))
    }]
}

fn zero_click(radiant: bool) -> Script {
    Script {
        targets: targets(),
        cry: Some(hook(move |_ctx| {
            let mut effects = Vec::new();
            if radiant {
                // R9386000: every zone each chosen Unit fills, both picks before either transforms.
                for index in 0..2 {
                    effects.push(lock(LockArgs { zone: ZoneSpec::Chosen { index: Some(index) } }));
                }
            }
            for index in 0..2 {
                effects.push(transform(json_as(json!({
                    "target": { "of": "chosen", "index": index },
                    "defId": TOKEN,
                }))));
            }
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: zero_click(false),
        radiant: zero_click(true),
    }
}

/// R767000: before #9386 (R9386000), whose Radiant face Locked a GIGA's left zone alone.
pub fn script_before_9386() -> CardScripts {
    let mut scripts = script();
    let transforms = scripts.base.cry.clone().expect("the base face's Cry");
    scripts.radiant.cry = Some(hook(move |ctx| {
        let anchors = ctx.targets.iter().filter_map(|pick| match pick {
            Selection::Instance { instance_id } => slot_of(ctx.state, find_instance(ctx.state, instance_id)?),
            _ => None,
        });
        let mut effects: Vec<Effect> = anchors
            .map(|slot| {
                let player = if slot.player == ctx.controller { "self" } else { "enemy" };
                lock(json_as(json!({
                    "zone": { "of": "lane", "row": slot.row, "lane": slot.lane, "player": player },
                })))
            })
            .collect();
        effects.extend(transforms(ctx));
        effects
    }));
    scripts
}

#[cfg(test)]
mod tests {
    use super::{ID, TOKEN};
    use crate::testing::*;

    fn board(radiant: bool, seed: &str) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": { "hand": [card_spec(ID, radiant)], "mana": 10 },
            "p2": { "hand": ["core-005"], "field": [VANILLA, VANILLA] },
        }))
    }

    fn both(s: &Scenario) -> (CardInstance, CardInstance) {
        (s.unit_at(P2, 1), s.unit_at(P2, 2))
    }

    fn cast(s: &mut Scenario) {
        let (first, second) = both(s);
        s.play(
            ID,
            json!({ "targets": [
                { "pick": "instance", "instanceId": first.id },
                { "pick": "instance", "instanceId": second.id },
            ] }),
        );
    }

    fn locked(s: &Scenario, lane: i32) -> bool {
        jackioh_engine::zones::is_locked(s.state(), ZoneSlot { player: P2, row: Row::Units, lane })
    }

    mod base {
        use super::*;

        #[test]
        fn transforms_two_enemy_units_into_corrupted_processes() {
            let mut s = board(false, "zero-click");
            cast(&mut s);
            let (first, second) = both(&s);
            assert_eq!(first.def_id, TOKEN);
            assert_eq!(second.def_id, TOKEN);
            assert!(!locked(&s, 1), "the base face locks nothing");
            assert!(!locked(&s, 2));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn locks_both_zones_and_transforms_both_units() {
            let mut s = board(true, "zero-click-radiant");
            cast(&mut s);
            let (first, second) = both(&s);
            assert_eq!(first.def_id, TOKEN);
            assert_eq!(second.def_id, TOKEN);
            assert!(locked(&s, 1), "their zones lock first");
            assert!(locked(&s, 2));
        }

        #[test]
        fn r9386000_radiant_locks_both_zones_of_a_giga() {
            let mut s = scenario(json!({
                "seed": "zero-click-giga",
                "p1": { "hand": [card_spec(ID, true)], "mana": 10 },
                "p2": { "hand": ["core-005"], "field": [{ "def": VANILLA, "lane": 1 }, { "def": VANILLA, "lane": 3 }] },
            }));
            let (plain, giga) = (s.unit_at(P2, 1), s.unit_at(P2, 3));
            crate::stamp_giga(&mut s, &giga.id);
            s.play(
                ID,
                json!({ "targets": [
                    { "pick": "instance", "instanceId": giga.id },
                    { "pick": "instance", "instanceId": plain.id },
                ] }),
            );
            assert_eq!(s.unit_at(P2, 1).def_id, TOKEN);
            assert_eq!(s.unit_at(P2, 3).def_id, TOKEN);
            assert_eq!(crate::lock_events(&s), ["p2 units 1", "p2 units 3", "p2 units 4"]);
            assert_eq!(crate::locked_zones(&s), ["p2 units 1", "p2 units 3", "p2 units 4"]);
        }
    }
}
