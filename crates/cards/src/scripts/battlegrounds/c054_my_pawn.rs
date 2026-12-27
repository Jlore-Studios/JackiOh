//! SPEC §8.18 BG #54 My Pawn (R9249052, R9249053, R9254001, R4588001).
//! The Unit stolen is the enemy's with the most Attack as shown, a tie by the seed; it fights on for its thief.

use jackioh_engine::prelude::*;

use crate::battlegrounds_traps::my_last_unit_died;

pub const ID: &str = "battlegrounds-054";

fn my_pawn() -> TriggerDef {
    TriggerDef::new("my-pawn", &[GameEventType::Destroyed], |_ctx, _event| {
        vec![for_extreme_unit(ForExtremeUnitArgs {
            extreme: UnitExtreme::HighestAttack,
            player: Some(PlayerSpec::Enemy),
            each: Arc::new(|id: &str| steal(json_as(json!({ "instanceId": id })))),
        })]
    })
    .with_when(|ctx, event| {
        my_last_unit_died(ctx, event) && !active_units_of(&*ctx.state, opponent_of(ctx.controller)).is_empty()
    })
}

pub fn script() -> CardScripts {
    let base = Script {
        triggers: vec![my_pawn()],
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::battlegrounds_traps::stage::*;
    use crate::testing::*;

    fn boards(radiant: bool, mine: &[&str], theirs: &[&str]) -> (Vec<(i32, i32)>, Vec<(i32, i32)>) {
        let mut s = staged(ID, radiant, mine, theirs);
        strike(&mut s, 1, 1);
        (stats(&s, P1), stats(&s, P2))
    }

    const FOES: [&str; 2] = ["stand-in (1) 1/9", "stand-in (1) 6/3"];

    #[test]
    fn base_steals_the_highest_attack_as_the_last_unit_dies() {
        assert_eq!(boards(false, &[PREY], &FOES), (vec![(6, 3)], vec![(1, 9)]));
    }

    #[test]
    fn radiant_does_the_same() {
        assert_eq!(boards(true, &[PREY], &FOES), (vec![(6, 3)], vec![(1, 9)]));
    }

    #[test]
    fn it_stays_set_with_one_standing_and_with_nothing_to_steal() {
        assert_eq!(
            boards(false, &[PREY, WALL], &FOES),
            (vec![(0, 40)], vec![(1, 9), (6, 3)])
        );
        let mut s = staged(ID, false, &["stand-in (1) 9/1"], &["stand-in (1) 1/1"]);
        strike(&mut s, 1, 1);
        assert_eq!(springs(&s), 0);
    }
}
