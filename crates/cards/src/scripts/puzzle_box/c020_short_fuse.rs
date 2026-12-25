//! SPEC §8.17 PB #20 Short Fuse (R9269004, R4154205).
//! The declared target (R81) is a Unit with a Death, of either side: that Death runs where the Unit stands,
//! under its own controller, and the Unit does not die of it (`trigger_death`). A second run (Radiant) finds
//! nothing if the first killed it.

use jackioh_engine::effects::{TriggerDeathArgs, trigger_death};
use jackioh_engine::grants::has_death_ability;
use jackioh_engine::prelude::*;

pub const ID: &str = "puzzlebox-020";

pub fn script() -> CardScripts {
    let base = Script {
        targets: vec![TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit"], "check": "hasDeath" }))],
        target_checks: IndexMap::from([(
            "hasDeath",
            target_check(|args| args.candidate.is_some_and(|unit| has_death_ability(args.state, unit))),
        )]),
        cry: Some(hook(|ctx| {
            let Some(unit) = instance_of(ctx, &TargetSpec::Chosen { index: None }) else {
                return vec![];
            };
            (0..param(&*ctx, "repeats"))
                .map(|_| trigger_death(TriggerDeathArgs { instance_id: unit.id.clone() }))
                .collect()
        })),
        ..Script::default()
    };
    // The same script: the numbers are catalog data.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    /// PB #5 Lever: its Death deals 2 to the enemy hero.
    const LEVER: &str = "puzzlebox-005";
    /// PB #17 Powder Keg: its Death deals 5 to its own side.
    const KEG: &str = "puzzlebox-017";

    fn board(radiant: bool, enemy: Value) -> Scenario {
        scenario(json!({
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "field": [LEVER], "library": crate::filler(2), "health": 10 },
            "p2": { "field": enemy, "library": crate::filler(2), "health": 10 },
        }))
    }

    fn light(s: &mut Scenario, player: PlayerId) {
        let unit = s.unit_at(player, 1);
        s.play(ID, pick::targets(pick::instance(&unit)));
    }

    #[test]
    fn r9269004_base_runs_a_death_and_the_unit_stands() {
        let mut s = board(false, json!([VANILLA]));
        light(&mut s, P1);
        s.expect_health(P2, 8);
        assert!(s.unit(P1, 1).is_some());
    }

    #[test]
    fn r9269004_an_enemy_death_is_run_for_its_own_side() {
        let mut s = board(false, json!([LEVER]));
        light(&mut s, P2);
        s.expect_health(P1, 8);
        s.expect_health(P2, 10);
    }

    #[test]
    fn r9269004_a_keg_lit_breaks_on_its_own_blast_and_goes_off_again() {
        let mut s = board(false, json!([KEG, "stand-in (1) 1/11"]));
        light(&mut s, P2);
        assert!(s.unit(P2, 1).is_none());
        let wall = s.unit_at(P2, 2);
        assert_eq!(unit_view(s.state(), &wall).health, 1);
    }

    #[test]
    fn r9269004_a_unit_without_a_death_is_no_target() {
        let s = board(false, json!([VANILLA]));
        let fuse = s.hand(P1).into_iter().find(|card| card.def_id == ID).expect("in hand");
        assert_eq!(s.play_targets(&fuse).len(), 1, "the Lever alone");
    }

    #[test]
    fn radiant_runs_a_death_twice() {
        let mut s = board(true, json!([VANILLA]));
        light(&mut s, P1);
        s.expect_health(P2, 6);
    }
}
