//! IA #232 Spaghettification (SPEC §8.13 row 232, R4577000, R4453000, R4594011, R9386000, R767000, §3.1).
//! Adjacent is §3.1 (same row, lanes ±1, no wrap, never the target). `exileAdjacentTo` over enemy
//! Units in the unit row and backrow (an Animated one included), then a plain `exile` of the
//! chosen Unit: adjacent first, while the target is still in its lane. Immune neighbours are
//! passed by (R4453000). Radiant first Locks every zone the chosen Unit and its neighbours fill in
//! the row; the lock persists.

use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-232";

fn scope() -> BoardScope {
    json_as(json!({ "side": "enemy", "rows": ["units", "backrow"], "types": ["Unit"] }))
}

fn spaghettification(radiant: bool) -> Script {
    Script {
        targets: vec![TargetDecl::target(1, 1, json!({ "side": "enemy", "of": ["unit"] }))],
        cry: Some(hook(move |ctx| {
            let scope = scope();
            let chosen = TargetSpec::Chosen { index: None };
            let mut effects = Vec::new();
            if radiant {
                // R9386000: every zone each of them fills in its row, the target's first.
                let mut struck: Vec<CardInstance> = instance_of(ctx, &chosen).into_iter().collect();
                struck.extend(adjacent_to_aimed(ctx, &chosen, &scope, TargetAim::Harm));
                for slot in struck.iter().flat_map(|unit| filled_slots(ctx.state, unit)) {
                    effects.push(lock(json_as(json!({
                        "zone": { "of": "lane", "row": slot.row, "lane": slot.lane, "player": "enemy" },
                    }))));
                }
            }
            effects.push(exile_adjacent_to(json_as(json!({
                "target": { "of": "chosen" },
                "side": "enemy",
                "rows": ["units", "backrow"],
                "types": ["Unit"],
            }))));
            effects.push(exile(json_as(json!({ "target": { "of": "chosen" } }))));
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts { base: spaghettification(false), radiant: spaghettification(true) }
}

/// R767000: before #9386 (R9386000), whose Radiant face Locked a GIGA's left zone alone.
pub fn script_before_9386() -> CardScripts {
    let mut scripts = script();
    let exiles = scripts.base.cry.clone().expect("the base face's Cry");
    scripts.radiant.cry = Some(hook(move |ctx| {
        let chosen = TargetSpec::Chosen { index: None };
        let mut struck: Vec<CardInstance> = instance_of(ctx, &chosen).into_iter().collect();
        struck.extend(adjacent_to_aimed(ctx, &chosen, &scope(), TargetAim::Harm));
        let mut effects: Vec<Effect> = struck
            .iter()
            .filter_map(|unit| slot_of(ctx.state, unit))
            .map(|slot| {
                lock(json_as(json!({
                    "zone": { "of": "lane", "row": slot.row, "lane": slot.lane, "player": "enemy" },
                })))
            })
            .collect();
        effects.extend(exiles(ctx));
        effects
    }));
    scripts
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    const VICTIM: &str = "core-008";
    const IMMUNE: &str = "infiniteassault-235"; // The Prime Generator: Immune to Spells.

    fn cast(radiant: bool, seed: &str, p2_field: Value, lane: i32) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [card_spec(ID, radiant), STOCKPILE], "library": crate::filler(4) },
            "p2": { "field": p2_field, "hand": [STOCKPILE], "library": crate::filler(4) },
        }));
        s.play(ID, json!({ "targets": pick::unit_at(&s, P2, lane) }));
        s
    }

    fn exiled(s: &Scenario) -> Vec<String> {
        s.pile(P2, "exile").into_iter().map(|card| card.def_id).collect()
    }

    mod base {
        use super::*;

        #[test]
        fn r4594011_three_adjacent_are_exiled() {
            // The middle Unit's neighbours are both sides.
            let s = cast(false, "spaghetti-three", json!([VICTIM, VICTIM, VICTIM]), 2);
            assert_eq!(exiled(&s).len(), 3, "the chosen and both neighbours");
        }

        #[test]
        fn r4594011_an_edge_and_a_gap_exile_two() {
            let s = cast(
                false,
                "spaghetti-gap",
                json!([VICTIM, VICTIM, { "def": VICTIM, "lane": 4 }]),
                1,
            );
            // Lane 1's neighbours are lane 2 alone; lane 4 is no neighbour.
            assert_eq!(exiled(&s).len(), 2);
        }

        #[test]
        fn r4594011_an_immune_neighbour_is_passed_by() {
            let s = cast(false, "spaghetti-immune", json!([VICTIM, IMMUNE]), 1);
            assert_eq!(exiled(&s), vec![VICTIM.to_string()]);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4594011_the_radiant_face_locks_the_emptied_zones() {
            let s = cast(true, "spaghetti-lock", json!([VICTIM, VICTIM]), 1);
            assert_eq!(exiled(&s).len(), 2);
            for lane in [1, 2] {
                assert!(
                    is_locked(
                        s.state(),
                        ZoneSlot { player: P2, row: Row::Units, lane }
                    ),
                    "lane {lane} stays locked"
                );
            }
        }

        /// The board at `field` with the Unit in `giga` GIGA, after the Radiant face takes the one in `target`.
        fn cast_over_a_giga(seed: &str, field: Value, giga: i32, target: i32) -> Scenario {
            let mut s = scenario(json!({
                "seed": seed,
                "p1": { "hand": [card_spec(ID, true), STOCKPILE], "library": crate::filler(4) },
                "p2": { "field": field, "hand": [STOCKPILE], "library": crate::filler(4) },
            }));
            let id = s.unit_at(P2, giga).id;
            crate::stamp_giga(&mut s, &id);
            s.play(ID, json!({ "targets": pick::unit_at(&s, P2, target) }));
            s
        }

        #[test]
        fn r9386000_radiant_locks_both_zones_of_a_giga_target() {
            let field = json!([{ "def": VICTIM, "lane": 2 }, { "def": VICTIM, "lane": 4 }]);
            let s = cast_over_a_giga("spaghetti-giga-target", field, 2, 2);
            assert_eq!(exiled(&s).len(), 2, "the GIGA and the Unit beside its right lane");
            assert_eq!(crate::lock_events(&s), ["p2 units 2", "p2 units 3", "p2 units 4"]);
            assert_eq!(crate::locked_zones(&s), ["p2 units 2", "p2 units 3", "p2 units 4"]);
        }

        #[test]
        fn r9386000_radiant_locks_both_zones_of_a_giga_neighbor() {
            let field = json!([{ "def": VICTIM, "lane": 2 }, { "def": VICTIM, "lane": 4 }]);
            let s = cast_over_a_giga("spaghetti-giga-neighbor", field, 2, 4);
            assert_eq!(exiled(&s).len(), 2, "the target and the GIGA met by its right lane");
            assert_eq!(crate::lock_events(&s), ["p2 units 4", "p2 units 2", "p2 units 3"]);
            assert_eq!(crate::locked_zones(&s), ["p2 units 2", "p2 units 3", "p2 units 4"]);
        }
    }
}
