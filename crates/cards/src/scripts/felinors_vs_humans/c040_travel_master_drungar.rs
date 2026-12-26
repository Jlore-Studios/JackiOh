//! SPEC §8.14 FvH #40 Travel Master Drungar (R5235000, R767000).
//! Tribute 1 (`StaticFlags.tribute`, R101, R2261000). The Cry (R1) runs one `recruit` per shipped set
//! (`SHIPPED_SETS`, Core included, in that order) with `RecruitFilter { type: Unit, set }` (R5238005), each
//! scan reading the board the last left; no Unit of the set in the deck, or a full row, recruits nothing
//! (R129, R4238000). Then, before #9280, the Overload, folded into the Cry (R4353021, R4751000): `next_turn_mana` of minus
//! `mana`, which a summon (no Cry) never pays. `mana` is read by its Cry (R1748000).

use jackioh_engine::effects::{next_turn_mana, recruit};
use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-040";

/// §6.3.
const TRIBUTE_COST: i32 = 1;

fn recruit_from(set: SetName, radiant: bool) -> Effect {
    let mut filter: RecruitFilter = json_as(json!({ "type": "Unit" }));
    filter.set = Some(OneOrMany::One(set));
    let mut args: RecruitArgs = json_as(json!({}));
    args.filter = Some(filter);
    if radiant {
        args.radiant = Some(true);
    }
    recruit(args)
}

fn drungar(radiant: bool, overload: bool) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            tribute: Some(TRIBUTE_COST),
            ..StaticFlags::default()
        }),
        cry: Some(hook(move |ctx| {
            let mut effects: Vec<Effect> = SHIPPED_SETS
                .iter()
                .map(|set| recruit_from(*set, radiant))
                .collect();
            // R4353021: the Overload is the Cry's, paid whatever the Recruits find.
            if overload {
                effects.push(next_turn_mana(json_as(json!({ "amount": -param(ctx, "mana") }))));
            }
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: drungar(false, false),
        radiant: drungar(true, false),
    }
}

pub fn script_before_9280() -> CardScripts {
    CardScripts {
        base: drungar(false, true),
        radiant: drungar(true, true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const BODY: &str = "stand-in (1) 1/1"; // the Tribute
    const CORE_UNIT: &str = "core-008"; // Mr. Vanilla: a Core Unit with no text
    const CORE_OTHER: &str = "stand-in (1) 2/2"; // a second Core Unit
    const TG_UNIT: &str = "traininggrounds-001"; // Spikey Steven: a Training Grounds Unit with no text

    /// The declared `mana` of each face, its Overload until issue #9280.
    const LOSS: i32 = 4;
    const RADIANT_LOSS: i32 = 2;

    fn as_printed_before_9280(def: &mut CardDef) {
        def.cost = CardCost::Fixed(4);
        def.params.get_or_insert_default().push(json_as(json!({
            "key": "mana", "base": LOSS, "radiant": RADIANT_LOSS, "better": "down", "step": 1, "min": 1, "read": "cry",
        })));
    }

    fn before_9280<T>(run: impl FnOnce() -> T) -> T {
        crate::under_kept_as(ID, super::script_before_9280(), as_printed_before_9280, run)
    }

    fn board(radiant: bool, library: Value) -> Scenario {
        scenario(json!({
            "seed": "travel-master-drungar",
            "p1": {
                "hand": [card_spec(ID, radiant), FILLER],
                "field": [BODY],
                "library": library,
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "library": crate::filler(3) },
        }))
    }

    fn play(s: &mut Scenario) {
        let tribute = s.unit_at(P1, 1).id;
        s.play(ID, json!({ "tributes": [tribute] }));
    }

    fn on_field(s: &Scenario, def_id: &str) -> Vec<CardInstance> {
        (1..=UNIT_ZONES)
            .filter_map(|lane| s.unit(P1, lane))
            .filter(|unit| unit.def_id == def_id)
            .collect()
    }

    fn in_library(s: &Scenario, def_id: &str) -> usize {
        s.pile(P1, "library")
            .iter()
            .filter(|card| card.def_id == def_id)
            .count()
    }

    #[test]
    fn r101_it_asks_a_tribute_of_one() {
        let mut s = board(false, json!([CORE_UNIT, FILLER]));
        s.expect_refused(|s| s.play(ID, json!({})));
        play(&mut s);
        s.expect_in_zone(ID, "field");
    }

    #[test]
    fn r4353021_a_summoned_drungar_runs_no_cry_and_loses_nothing() {
        let summoned = || {
            let mut s = board(false, json!([CORE_UNIT, TG_UNIT, FILLER]));
            crate::run_as(
                &mut s,
                jackioh_engine::effects::summon(json_as(json!({ "defId": ID }))),
                P1,
            );
            assert_eq!(s.state().players.p1.mana.next_turn_mod, 0);
            assert_eq!(in_library(&s, CORE_UNIT), 1, "no Recruit");
        };
        summoned();
        before_9280(summoned);
    }

    #[test]
    fn issue_9280_neither_face_overloads() {
        for radiant in [false, true] {
            let mut s = board(radiant, json!([CORE_UNIT, FILLER]));
            play(&mut s);
            assert_eq!(s.state().players.p1.mana.next_turn_mod, 0, "radiant {radiant}");
        }
    }

    /// Training Grounds' Unit on top of the deck, Core's under it: Core recruits first, as `SHIPPED_SETS`
    /// lists it, so its Unit takes the lower lane.
    fn recruits_in_shipped_sets_order(radiant: bool) {
        let mut s = board(radiant, json!([TG_UNIT, CORE_UNIT, FILLER]));
        play(&mut s);
        let lane_of = |def_id: &str| {
            must(
                (1..=UNIT_ZONES).find(|lane| s.unit(P1, *lane).is_some_and(|unit| unit.def_id == def_id)),
                def_id,
            )
        };
        assert!(
            lane_of(CORE_UNIT) < lane_of(TG_UNIT),
            "radiant {radiant}: Core before Training Grounds"
        );
        let order: Vec<String> = s
            .events_of("summoned")
            .into_iter()
            .filter_map(|event| match event {
                GameEvent::Summoned { def_id, .. } if def_id == CORE_UNIT || def_id == TG_UNIT => {
                    Some(def_id)
                }
                _ => None,
            })
            .collect();
        assert_eq!(order, [CORE_UNIT, TG_UNIT], "radiant {radiant}");
    }

    #[test]
    fn r5238005_it_recruits_in_shipped_sets_order_on_both_faces() {
        let core = SHIPPED_SETS.iter().position(|set| *set == SetName::Core);
        let tg = SHIPPED_SETS
            .iter()
            .position(|set| *set == SetName::TrainingGrounds);
        assert!(core < tg, "Core is listed before Training Grounds");
        for radiant in [false, true] {
            recruits_in_shipped_sets_order(radiant);
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r5238005_recruits_one_unit_of_each_set_the_deck_holds() {
            let mut s = board(false, json!([FILLER, CORE_UNIT, CORE_OTHER, TG_UNIT, FILLER]));
            play(&mut s);
            assert_eq!(on_field(&s, CORE_UNIT).len(), 1, "Core's first Unit, top down");
            assert_eq!(in_library(&s, CORE_OTHER), 1, "one Unit a set");
            let steven = on_field(&s, TG_UNIT);
            assert_eq!(steven.len(), 1, "Training Grounds' Unit");
            assert!(!steven[0].radiant);
            assert_eq!(in_library(&s, FILLER), 2, "no Spell is recruited");
        }

        #[test]
        fn r129_a_deck_with_no_unit_recruits_nothing() {
            let mut s = board(false, json!([FILLER, FILLER]));
            play(&mut s);
            // R64, R391: Drungar takes the leftmost open zone (lane 2), so it is the only Unit standing.
            let standing: Vec<String> = (1..=UNIT_ZONES)
                .filter_map(|lane| s.unit(P1, lane))
                .map(|unit| unit.def_id)
                .collect();
            assert_eq!(standing, [ID], "nothing is recruited beside it");
            assert_eq!(in_library(&s, FILLER), 2);
        }

        #[test]
        fn r4353021_the_cry_overloads_4_and_the_turn_after_is_whole_before_9280() {
            before_9280(|| {
                let mut s = board(false, json!([CORE_UNIT, FILLER, FILLER, FILLER]));
                play(&mut s);
                assert_eq!(s.state().players.p1.mana.next_turn_mod, -LOSS);
                assert_eq!(s.state().players.p2.mana.next_turn_mod, 0, "its own side");
                crate::next_turn_of(&mut s, P1);
                let side = &s.state().players.p1;
                assert_eq!(side.mana.current, (side.mana.max - LOSS).max(0));
                assert_eq!(side.mana.next_turn_mod, 0);
                crate::next_turn_of(&mut s, P1);
                let side = &s.state().players.p1;
                assert_eq!(side.mana.current, side.mana.max, "the turn after is whole");
            });
        }

        #[test]
        fn r1748000_the_overload_reads_through_param_before_9280() {
            before_9280(|| {
                let mut s = board(false, json!([FILLER]));
                let loss = crate::upgrade_number(&mut s, ID, "mana");
                assert_eq!(loss, LOSS - 1);
                play(&mut s);
                assert_eq!(s.state().players.p1.mana.next_turn_mod, -loss);
            });
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r101_it_asks_a_tribute_of_one() {
            let mut s = board(true, json!([CORE_UNIT, FILLER]));
            s.expect_refused(|s| s.play(ID, json!({})));
            play(&mut s);
            s.expect_in_zone(ID, "field");
        }

        #[test]
        fn r5238005_recruits_one_unit_of_each_set_and_makes_them_radiant() {
            let mut s = board(true, json!([CORE_UNIT, TG_UNIT, FILLER]));
            play(&mut s);
            for def_id in [CORE_UNIT, TG_UNIT] {
                let recruited = on_field(&s, def_id);
                assert_eq!(recruited.len(), 1, "{def_id}");
                assert!(recruited[0].radiant, "{def_id} is Radiant");
            }
        }

        #[test]
        fn r4353021_the_cry_overloads_2_before_9280() {
            before_9280(|| {
                let mut s = board(true, json!([CORE_UNIT, FILLER]));
                play(&mut s);
                assert_eq!(s.state().players.p1.mana.next_turn_mod, -RADIANT_LOSS);
            });
        }
    }
}
