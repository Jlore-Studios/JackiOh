//! SPEC §8.14 FvH #176 Plagiarized: Privilege Escalation, a frozen copy of IA #131 (R2195003, R4577000, FV4;
//! §8.13, R5235001).
//! A copy, not a re-export, so later IA patches do not move it.
//! A declared enemy Unit under the face's cost cap (#49 Snom Bunny's shape, §6.3, R15, R65), stolen as
//! picked. The caps are fixed prices (`tests/cross/params.rs`, R1748003); text reworded to "(N) Cost or
//! less" (R432, IA11 rule 7). R6216001: Overload of the declared `mana` as it resolves, before the steal
//! (§6.3, `next_turn_mana`, as FvH #34 does); `script_before_6216` keeps the steal with none (R767000).

use jackioh_engine::effects::steal;
use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-176";

/// The cap, by R65's cost where the Unit stands.
const CAP: i32 = 2;
const RADIANT_CAP: i32 = 3;

fn targets() -> Vec<TargetDecl> {
    vec![TargetDecl {
        aim: Some(TargetAim::Harm),
        ..TargetDecl::target(
            1,
            1,
            json!({ "side": "enemy", "of": ["unit"], "check": "cost" }),
        )
    }]
}

fn escalation(cap: i32, overload: bool) -> Script {
    Script {
        targets: targets(),
        target_checks: IndexMap::from([(
            "cost",
            target_check(move |a| a.candidate.is_some_and(|unit| effective_cost(a.state, unit, Default::default()) <= param_or(&a, "costLimit", cap))),
        )]),
        cry: Some(hook(move |ctx| {
            let mut effects = Vec::new();
            if overload {
                effects.push(next_turn_mana(json_as(
                    json!({ "amount": -param(&*ctx, "mana") }),
                )));
            }
            effects.push(steal(json_as(json!({ "target": { "of": "chosen" } }))));
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: escalation(CAP, true),
        radiant: escalation(RADIANT_CAP, true),
    }
}

/// R767000: before #6216 it had no Overload (R6216001); `KEPT_SCRIPTS` folds those replays under it.
pub fn script_before_6216() -> CardScripts {
    CardScripts {
        base: escalation(CAP, false),
        radiant: escalation(RADIANT_CAP, false),
    }
}

// IA #131's tests (R432), on this card.
#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const CHEAP: &str = "stand-in (2) 3/3 R6/6";
    const PRICEY: &str = "stand-in (3) 6/6 R12/12";

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "seed": "privilege-escalation",
            "p1": { "hand": [card_spec(ID, radiant)], "mana": 10 },
            "p2": { "field": [CHEAP, PRICEY] },
        }))
    }

    /// R6216001: the mana its caster is short at their next refresh, after a steal of the cheap Unit.
    fn overloaded(radiant: bool) -> i32 {
        let mut s = scenario(json!({
            "seed": "privilege-escalation-overload",
            "p1": { "hand": [card_spec(ID, radiant)], "library": crate::filler(4), "mana": 10 },
            "p2": { "field": [CHEAP], "library": crate::filler(4) },
        }));
        let cheap = s.unit_at(P2, 1).id;
        s.play(ID, pick::targets(pick::id(&cheap)));
        crate::next_turn_of(&mut s, P1);
        let mana = &s.state().players[P1].mana;
        mana.max - mana.current
    }

    /// R6216001: Overload (2) on both faces; the kept script none.
    #[test]
    fn r6216001_it_overloads_2_on_both_faces_and_the_kept_script_none() {
        const OVERLOAD: i32 = 2;
        for radiant in [false, true] {
            assert_eq!(overloaded(radiant), OVERLOAD, "Radiant {radiant}");
            let kept = crate::under_kept(ID, super::script_before_6216(), || overloaded(radiant));
            assert_eq!(kept, 0, "kept, Radiant {radiant}");
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r432_a_3_cost_unit_is_no_legal_pick_a_2_cost_unit_is_stolen() {
            let mut s = board(false);
            let cheap = s.unit_at(P2, 1).id.clone();
            let pricey = s.unit_at(P2, 2).id.clone();
            let offered = pick::instance_ids(&s.play_targets(ID));
            assert_eq!(offered, vec![cheap.clone()]);
            s.play(ID, pick::targets(pick::id(&offered[0])));
            assert_eq!(s.card(cheap.as_str()).controller, P1, "stolen");
            assert_eq!(s.card(pricey.as_str()).controller, P2, "left alone");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r432_a_3_cost_unit_is_stolen() {
            let mut s = board(true);
            let pricey = s.unit_at(P2, 2).id.clone();
            let offered = pick::instance_ids(&s.play_targets(ID));
            assert!(offered.contains(&pricey), "offered on Radiant: {offered:?}");
            s.play(ID, pick::targets(pick::id(&pricey)));
            assert_eq!(s.card(pricey.as_str()).controller, P1, "stolen");
        }
    }
}
