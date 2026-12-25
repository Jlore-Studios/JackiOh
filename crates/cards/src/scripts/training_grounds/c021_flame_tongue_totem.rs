//! SPEC §8.11 TG #21 Flame Tongue Totem (R1420, R2194000, R2197001, R8975000, R767000).
//! An aura (§10.4 layer 5) over §3.1's adjacency of the Totem's own zones (R2197001): the lanes just outside
//! its own in its side and row, never itself; in the backrow (R1081000), the Units standing beside it. A GIGA
//! or wide Unit is in every lane it fills, on either side of the aura (R8975000). Only a pile's top projects
//! or gets an aura (`layers::aura_sources`, R13). `applies` reads zones only, so the aura follows the Totem
//! as it stands.

use jackioh_engine::giga::adjacent_slots;
use jackioh_engine::prelude::*;

pub const ID: &str = "traininggrounds-021";

type Beside = fn(&GameState, &CardInstance) -> Vec<ZoneSlot>;
type Lanes = fn(&CardInstance) -> Vec<i32>;

/// Whether a card is beside `a`'s Totem, whose zones beside are `zones`. TG #21's and PB #14's auras.
pub(crate) fn reach<'a>(a: HookArgs<'a>, zones: Beside, lanes: Lanes) -> impl Fn(&CardInstance) -> bool + 'a {
    let (totem, beside) = (a.self_, zones(a.state, a.self_));
    move |unit: &CardInstance| {
        unit.id != totem.id
            // The side and row first: auras run on every stat read, and `lanes` allocates.
            && slot_of(a.state, unit).is_some_and(|at| {
                beside.iter().any(|zone| {
                    (zone.player, zone.row) == (at.player, at.row) && lanes(unit).contains(&zone.lane)
                })
            })
            && in_units_row_or_standing(a.state, unit)
            && is_adjacent_card(a.state, totem, unit)
    }
}

fn totem_aura(beside: Beside, lanes: Lanes) -> AuraHook {
    aura_hook(move |a| {
        vec![AuraEntry {
            applies: Box::new(reach(a, beside, lanes)),
            mod_: StatMod {
                attack: Some(param(&a, "attack")),
                ..StatMod::default()
            },
        }]
    })
}

/// `history.rs` builds the script kept for replays from before #8975 over its own readers (R767000).
pub(crate) fn totem(beside: Beside, lanes: Lanes) -> CardScripts {
    // Same script on both faces.
    let base = Script {
        aura: Some(totem_aura(beside, lanes)),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

pub fn script() -> CardScripts {
    totem(adjacent_slots, lanes_of)
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const FARM: &str = "core-058"; // Rush Token Farm: a Field Spell
    const PRINTED: i32 = 4;
    const AURA: i32 = 3;
    const GIGA_BODY: &str = "stand-in (1) 4/4 GIGA R12/12";
    const MR_WIDE: &str = "vainglorious-071";

    fn bonus(radiant: bool) -> i32 {
        if radiant { 2 * AURA } else { AURA }
    }

    /// The Totem in `lane` beside p1's `others`, facing p2's `theirs`.
    fn totem_in(radiant: bool, lane: i32, others: Value, theirs: Value) -> Scenario {
        let mut field = vec![json!({ "def": ID, "radiant": radiant, "lane": lane })];
        field.extend(others.as_array().cloned().unwrap_or_default());
        crate::scenario(json!({
            "seed": "flame-tongue-totem-giga",
            "p1": { "field": field, "hand": [FILLER], "library": crate::filler(4) },
            "p2": { "field": theirs, "hand": [FILLER], "library": crate::filler(4) },
        }))
    }

    /// The Attack `id` has from the Totem in `lane`: what it loses as the Totem loses its text.
    fn from_totem(s: &mut Scenario, id: &str, lane: i32) -> i32 {
        let with = s.stats(id).attack;
        let totem = s.unit_at(P1, lane).id;
        s.card_mut(totem.as_str()).vanilla = true;
        let without = s.stats(id).attack;
        s.card_mut(totem.as_str()).vanilla = false;
        with - without
    }

    #[test]
    fn r8975000_a_giga_beside_the_totem_has_the_bonus_on_either_side() {
        for radiant in [false, true] {
            // In lanes 1 and 2 the Totem is beside its last lane; in lanes 4 and 5, its first.
            for anchor in [1, 4] {
                let giga = json!([{ "def": GIGA_BODY, "lane": anchor }]);
                let s = totem_in(radiant, 3, giga, json!([]));
                assert_eq!(attack_at(&s, P1, anchor), PRINTED + bonus(radiant), "anchor {anchor}");
            }
        }
    }

    #[test]
    fn r8975000_a_giga_totem_reaches_the_units_on_both_its_sides() {
        for radiant in [false, true] {
            let mut s = crate::scenario(json!({
                "seed": "flame-tongue-totem-is-giga",
                "p1": {
                    "hand": [{ "def": ID, "radiant": radiant }, FILLER],
                    "field": [
                        { "def": VANILLA, "lane": 1 },
                        { "def": VANILLA, "lane": 4 },
                        { "def": VANILLA, "lane": 5 },
                    ],
                    "library": crate::filler(4),
                    "mana": 10,
                },
                "p2": { "hand": [FILLER], "library": crate::filler(4) },
            }));
            let totem = s.card(ID).id.clone();
            crate::give_giga(&mut s, &totem);
            s.play(ID, json!({ "zone": 2 }));
            assert_eq!(s.card(&totem).giga, Some(true));
            for lane in [1, 4] {
                assert_eq!(attack_at(&s, P1, lane), PRINTED + bonus(radiant), "lane {lane}");
            }
            assert_eq!(attack_at(&s, P1, 5), PRINTED, "two lanes past its last");
            assert_eq!(s.stats(totem.as_str()).attack, 0, "never itself");
        }
    }

    #[test]
    fn r8975000_a_three_lane_unit_beside_the_totem_has_the_bonus_on_either_side() {
        for radiant in [false, true] {
            for (totem, wide) in [(4, 1), (1, 2)] {
                let others = json!([{ "def": MR_WIDE, "lane": wide }]);
                let mut s = totem_in(radiant, totem, others, json!([]));
                let id = s.unit_at(P1, wide).id;
                crate::stamp_wide(&mut s, &id);
                assert_eq!(from_totem(&mut s, &id, totem), bonus(radiant), "Totem in lane {totem}");
            }
        }
    }

    #[test]
    fn r8975000_an_enemy_giga_or_a_giga_two_lanes_away_gets_nothing() {
        for radiant in [false, true] {
            let theirs = json!([{ "def": GIGA_BODY, "lane": 1 }]);
            let s = totem_in(radiant, 3, json!([]), theirs);
            assert_eq!(attack_at(&s, P2, 1), PRINTED, "an enemy GIGA");
            for (totem, giga) in [(4, 1), (2, 4)] {
                let others = json!([{ "def": GIGA_BODY, "lane": giga }]);
                let s = totem_in(radiant, totem, others, json!([]));
                assert_eq!(attack_at(&s, P1, giga), PRINTED, "Totem in lane {totem}");
            }
            // Standing in the backrow (R1081000), it does not reach a GIGA from the front row (R3546001).
            let others = json!([{ "def": GIGA_BODY, "lane": 1 }]);
            let mut s = totem_in(radiant, 3, others, json!([]));
            let totem = s.unit_at(P1, 3).id;
            crate::stand_in_backrow(&mut s, &totem, 3);
            assert_eq!(attack_at(&s, P1, 1), PRINTED, "another row");
        }
    }

    #[test]
    fn r8975000_r767000_the_script_kept_from_before_it_reads_the_anchor_lane() {
        crate::under_kept(ID, crate::history::flame_tongue_totem_before_8975(), || {
            for (anchor, attack) in [(1, PRINTED), (4, PRINTED + AURA)] {
                let giga = json!([{ "def": GIGA_BODY, "lane": anchor }]);
                let s = totem_in(false, 3, giga, json!([]));
                assert_eq!(attack_at(&s, P1, anchor), attack, "anchor {anchor}");
            }
        });
    }

    fn board(radiant: bool) -> Scenario {
        crate::scenario(json!({
            "seed": "flame-tongue-totem",
            "p1": {
                "field": [
                    { "def": ID, "radiant": radiant, "lane": 3 },
                    { "def": VANILLA, "lane": 2 },
                    { "def": VANILLA, "lane": 4 },
                    { "def": VANILLA, "lane": 5 },
                ],
                "backrow": [{ "def": FARM, "lane": 3 }],
                "hand": [HIT_JOB, FILLER],
                "library": crate::filler(4),
                "mana": 10,
            },
            "p2": { "field": [{ "def": VANILLA, "lane": 3 }], "hand": [FILLER], "library": crate::filler(4) },
        }))
    }

    fn attack_at(s: &Scenario, player: PlayerId, lane: i32) -> i32 {
        s.stats(s.unit_at(player, lane).id.as_str()).attack
    }

    fn hit(s: &mut Scenario, id: &str) {
        s.play(HIT_JOB, json!({ "targets": [{ "pick": "instance", "instanceId": id }] }));
    }

    mod base {
        use super::*;

        #[test]
        fn r2197001_the_units_in_lanes_n_minus_1_and_n_plus_1_have_3_more_attack_and_the_same_health() {
            let s = board(false);
            for lane in [2, 4] {
                let view = s.stats(s.unit_at(P1, lane).id.as_str());
                assert_eq!((view.attack, view.max_health), (PRINTED + AURA, PRINTED), "lane {lane}");
            }
        }

        #[test]
        fn r2197001_the_totem_itself_reads_0_attack() {
            let s = board(false);
            let view = s.stats(s.unit_at(P1, 3).id.as_str());
            assert_eq!((view.attack, view.max_health), (0, 4));
        }

        #[test]
        fn r2197001_a_unit_two_lanes_away_an_enemy_unit_across_and_a_backrow_card_read_nothing() {
            let s = board(false);
            assert_eq!(attack_at(&s, P1, 5), PRINTED, "two lanes away");
            assert_eq!(attack_at(&s, P2, 3), PRINTED, "across, on the other side");
            let farm = s.backrow(P1, 3).expect("the Field Spell");
            assert_eq!(s.stats(farm.id.as_str()).attack, 0, "a backrow card, no Unit");
        }

        #[test]
        fn r2197001_r13_a_unit_beneath_a_stack_pile_beside_it_gets_nothing_and_the_top_does() {
            let mut s = crate::scenario(json!({
                "seed": "flame-tongue-totem-pile",
                "p1": {
                    "field": [
                        { "def": VANILLA, "lane": 2 },
                        { "def": FIENDER, "lane": 2, "stack": true },
                        { "def": ID, "lane": 3 },
                    ],
                    "hand": [HIT_JOB, FILLER],
                    "library": crate::filler(4),
                    "mana": 10,
                },
                "p2": idle(),
            }));
            let top = s.unit_at(P1, 2).id;
            assert_eq!(s.card(top.as_str()).def_id, FIENDER);
            let under = s.card(VANILLA).id.clone();
            let with_totem = s.stats(top.as_str()).attack;
            assert_eq!(s.stats(under.as_str()).attack, PRINTED, "a dormant card gets no aura");
            let totem = s.unit_at(P1, 3).id;
            hit(&mut s, &totem);
            assert_eq!(s.stats(top.as_str()).attack, with_totem - AURA, "the top had it");
        }

        #[test]
        fn r2197001_r1081000_standing_in_the_backrow_it_reaches_only_the_units_standing_beside_it() {
            let mut s = board(false);
            let totem = s.unit_at(P1, 3).id;
            let left = s.unit_at(P1, 2).id;
            crate::stand_in_backrow(&mut s, &totem, 2);
            crate::stand_in_backrow(&mut s, &left, 1);
            assert_eq!(s.stats(left.as_str()).attack, PRINTED + AURA, "standing beside it");
            assert_eq!(attack_at(&s, P1, 4), PRINTED, "another row");
            assert_eq!(s.stats(s.backrow(P1, 3).expect("the Field Spell").id.as_str()).attack, 0);
        }

        #[test]
        fn r2197001_the_bonus_leaves_with_the_totem() {
            let mut s = board(false);
            let totem = s.unit_at(P1, 3).id;
            hit(&mut s, &totem);
            s.expect_in_zone(totem.as_str(), "graveyard");
            assert_eq!(attack_at(&s, P1, 2), PRINTED);
            assert_eq!(attack_at(&s, P1, 4), PRINTED);
        }

        #[test]
        fn r2197001_the_bonus_leaves_a_neighbour_that_moves_away() {
            let mut s = board(false);
            let left = s.unit_at(P1, 2).id;
            crate::stand_in_backrow(&mut s, &left, 1);
            assert_eq!(s.stats(left.as_str()).attack, PRINTED);
            assert_eq!(s.card(left.as_str()).buffs, AttackHealth::default(), "nothing was stored on it");
        }

        #[test]
        fn s6_3_a_vanilla_totem_gives_nothing() {
            let mut s = board(false);
            let totem = s.unit_at(P1, 3).id;
            s.card_mut(totem.as_str()).vanilla = true;
            assert_eq!(attack_at(&s, P1, 2), PRINTED);
            assert_eq!(attack_at(&s, P1, 4), PRINTED);
        }

        #[test]
        fn attack_reads_through_param() {
            let mut s = board(false);
            let totem = s.unit_at(P1, 3).id;
            assert_eq!(crate::upgrade_number(&mut s, &totem, "attack"), AURA + 1);
            assert_eq!(attack_at(&s, P1, 2), PRINTED + AURA + 1);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r2197001_it_is_0_8_and_each_neighbour_has_6_more_attack() {
            let s = board(true);
            let view = s.stats(s.unit_at(P1, 3).id.as_str());
            assert_eq!((view.attack, view.max_health), (0, 8));
            assert_eq!(attack_at(&s, P1, 2), PRINTED + 6);
            assert_eq!(attack_at(&s, P1, 4), PRINTED + 6);
            assert_eq!(attack_at(&s, P1, 5), PRINTED);
        }
    }
}
