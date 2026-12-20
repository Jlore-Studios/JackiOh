//! SPEC §8.16 VG #211 Unbalanced 5-Stack (R386, R7771000, R7771001, R7771004).
//! A ranked Field Spell (#209's helpers). At its controller's end of turn, their highest-ranked Unit (the
//! leftmost on a tie, `highest_ranked_unit`) is Nerfed once and its rank shifted down `RANK_SHIFT_STEP`; each
//! other ranked Unit of theirs is Buffed (Radiant: 3 times) and shifted up as much (`shift_rank`).

use jackioh_engine::effects::{rank_down, rank_up};
use jackioh_engine::prelude::*;

use crate::scripts::vainglorious::c209_skill_based_match_making::{boosted, ranked};

pub const ID: &str = "vainglorious-211";

const RADIANT_BUFFS: i32 = 3;

pub fn five_stack(buffs: i32) -> Hook {
    hook(move |ctx| {
        let buffs = if ctx.radiant { param_or(&*ctx, "buffs", buffs) } else { buffs };
        let mut ranked = units_by_rank(&*ctx.state, ctx.controller).into_iter();
        let Some((top, _)) = ranked.next() else {
            return vec![];
        };
        let mut effects = vec![
            degrade(json_as(json!({ "instanceId": top.id }))),
            rank_down(top.id.clone()),
        ];
        for (unit, _) in ranked {
            effects.push(upgrade(json_as(json!({ "instanceId": unit.id, "times": buffs }))));
            effects.push(rank_up(unit.id.clone()));
        }
        effects
    })
}

fn face(radiant: bool) -> Script {
    Script {
        end_of_turn: Some(five_stack(if radiant { RADIANT_BUFFS } else { 1 })),
        ..ranked(boosted(radiant))
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::scripts::vainglorious::c209_skill_based_match_making::tests::{rank, ranked_board, set_rank};
    use crate::testing::*;

    fn tuned(s: &Scenario, kind: &str, id: &str) -> usize {
        s.events()
            .iter()
            .map(js)
            .filter(|event| event["type"] == json!(kind) && event["instanceId"] == json!(id))
            .count()
    }

    pub(crate) fn check_five_stack(id: &str, radiant: bool, buffs: usize) {
        let mut s = ranked_board(id, radiant);
        let low = s.unit_at(P1, 1).id;
        let high = s.unit_at(P1, 2).id;
        set_rank(&mut s, &low, 3);
        set_rank(&mut s, &high, 6);
        let (low_before, high_before) = (rank(&s, &low), rank(&s, &high));
        s.end_turn();
        assert_eq!(rank(&s, &high), high_before.map(|rank| rank - RANK_SHIFT_STEP));
        assert_eq!(rank(&s, &low), low_before.map(|rank| rank + RANK_SHIFT_STEP));
        assert_eq!(tuned(&s, "degraded", &high), 1, "one Nerf on the highest");
        assert_eq!(tuned(&s, "upgraded", &low), buffs, "the Buffs on the others");
        assert_eq!(tuned(&s, "upgraded", &high), 0);
    }

    #[test]
    fn r7771004_its_highest_ranked_unit_is_nerfed_and_down_a_rank_the_rest_buffed_and_up() {
        check_five_stack(ID, false, 1);
    }

    #[test]
    fn r7771004_radiant_buffs_the_others_three_times() {
        check_five_stack(ID, true, 3);
    }

    #[test]
    fn r7771004_a_tie_nerfs_the_leftmost() {
        let mut s = ranked_board(ID, false);
        let left = s.unit_at(P1, 1).id;
        let right = s.unit_at(P1, 2).id;
        set_rank(&mut s, &left, 4);
        set_rank(&mut s, &right, 4);
        s.end_turn();
        assert_eq!(rank(&s, &left), Some(4));
        assert_eq!(rank(&s, &right), Some(6));
    }

    #[test]
    fn r7771001_its_controllers_units_are_boosted_one_rank_and_three_radiant() {
        assert_eq!((RANK_BOOST.base, RANK_BOOST.radiant), (1, 3));
        for (radiant, boost) in [(false, RANK_BOOST.base), (true, RANK_BOOST.radiant)] {
            let mut s = ranked_board(ID, radiant);
            let mine = s.unit_at(P1, 1).id;
            let theirs = s.unit_at(P2, 1).id;
            set_rank(&mut s, &mine, 4);
            set_rank(&mut s, &theirs, 4);
            assert_eq!(rank(&s, &mine), Some(4 + boost), "radiant {radiant}");
            assert_eq!(rank(&s, &theirs), Some(4), "the enemy's are not BOOSTED");
        }
    }
}
