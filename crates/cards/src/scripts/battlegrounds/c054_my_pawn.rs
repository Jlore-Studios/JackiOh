//! SPEC §8.18 BG #54 My Pawn (R9249052, R9249053, R9254001, R4588001).
//! It steals the most Attack as shown, a tie by the seed; what is stolen fights on for its thief.

use jackioh_engine::prelude::*;

use crate::battlegrounds_traps::{enemy_units, my_last_unit_died, strongest};

pub const ID: &str = "battlegrounds-054";

fn my_pawn(more: bool) -> TriggerDef {
    TriggerDef::new("my-pawn", &[GameEventType::Destroyed], move |ctx, _event| {
        let n = if more { param(&*ctx, "units") } else { 1 };
        let enemies = enemy_units(ctx);
        let enemies = ctx.rng.shuffle(&enemies);
        let taken = strongest(&*ctx.state, enemies, n).into_iter();
        taken
            .map(|id| steal(json_as(json!({ "instanceId": id }))))
            .collect()
    })
    .with_when(|ctx, event| my_last_unit_died(ctx, event) && !enemy_units(ctx).is_empty())
}

pub fn script() -> CardScripts {
    let face = |radiant| Script {
        triggers: vec![my_pawn(radiant)],
        ..Script::default()
    };
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::battlegrounds_traps::stage::*;
    use crate::testing::*;

    type Sides = [Vec<(i32, i32)>; 2];

    fn boards(radiant: bool, mine: &[&str], theirs: &[&str]) -> Sides {
        let mut s = staged(ID, radiant, mine, theirs);
        strike(&mut s, 1, 1);
        [P1, P2].map(|player| stats(&s, player))
    }

    const FOES: [&str; 3] = ["stand-in (1) 2/9", "stand-in (1) 6/3", "stand-in (1) 1/5"];

    #[test]
    fn base_steals_the_highest_attack_as_the_last_unit_dies() {
        assert_eq!(
            boards(false, &[PREY], &FOES),
            [vec![(6, 3)], vec![(2, 9), (1, 5)]]
        );
    }

    #[test]
    fn radiant_steals_the_2_highest_or_the_one_there_is() {
        let mut both = boards(true, &[PREY], &FOES);
        both[0].sort_unstable();
        assert_eq!(both, [vec![(2, 9), (6, 3)], vec![(1, 5)]]);
        assert_eq!(boards(true, &[PREY], &FOES[..1]), [vec![(2, 9)], vec![]]);
    }

    #[test]
    fn it_stays_set_with_one_standing_and_with_nothing_to_steal() {
        assert_eq!(
            boards(false, &[PREY, WALL], &FOES),
            [vec![(0, 40)], vec![(2, 9), (6, 3), (1, 5)]]
        );
        let mut s = staged(ID, false, &["stand-in (1) 9/1"], &["stand-in (1) 1/1"]);
        strike(&mut s, 1, 1);
        assert_eq!(springs(&s), 0);
    }
}
