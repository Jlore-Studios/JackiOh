//! SPEC §8.18 BG #46 Plagiarized: Overflow Error (R9249052, R9249053, R4589001).
//! A combat is one turn, so the turn's deaths are the combat's; Units that die together count together.

use jackioh_engine::prelude::*;

use crate::battlegrounds_traps::mine_died;

pub const ID: &str = "battlegrounds-046";

const NTH_DEATH: usize = 3;

fn overflow() -> TriggerDef {
    TriggerDef::new("overflow-error", &[GameEventType::Destroyed], |ctx, _event| {
        vec![damage_all(json_as(
            json!({ "amount": param(&*ctx, "damage"), "side": "enemy", "heroes": false }),
        ))]
    })
    .with_when(|ctx, event| {
        mine_died(ctx, event) && deaths_this_turn(&*ctx.state, ctx.controller).len() >= NTH_DEATH
    })
}

pub fn script() -> CardScripts {
    let base = Script {
        triggers: vec![overflow()],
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

    /// The Health of p2's untouched Unit after each of three deaths.
    fn after_each(radiant: bool) -> [i32; 3] {
        let killer = "stand-in (1) 1/20";
        let mut s = staged(ID, radiant, &[PREY, PREY, PREY], &[killer, killer, killer, WALL]);
        [1, 2, 3].map(|lane| {
            strike(&mut s, lane, lane);
            s.stats(s.unit_at(P2, 4)).health
        })
    }

    #[test]
    fn base_the_third_death_deals_3_to_all_of_theirs() {
        assert_eq!(after_each(false), [40, 40, 37]);
    }

    #[test]
    fn radiant_deals_6() {
        assert_eq!(after_each(true), [40, 40, 34]);
    }
}
