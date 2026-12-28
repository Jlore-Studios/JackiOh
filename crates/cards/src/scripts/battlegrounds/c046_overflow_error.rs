//! SPEC §8.18 BG #46 Plagiarized: Overflow Error (R9249052, R9249053, R4589001).
//! A combat is one turn, so the turn's deaths are the combat's; Units that die together count together.

use jackioh_engine::prelude::*;

use crate::battlegrounds_traps::mine_died;
use crate::live_counts::on_field;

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
        preview: Some(on_field(|ctx| {
            let deaths = deaths_this_turn(ctx.state, ctx.controller).len();
            [count_preview("your third Unit dies in a combat", deaths as i32)]
        })),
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
    fn its_controller_alone_reads_the_deaths_so_far() {
        let mut s = staged(ID, false, &[PREY, WALL], &["stand-in (1) 1/20"]);
        strike(&mut s, 1, 1);
        let trap = s.backrow(P1, 1).expect("the Trap");
        assert_eq!(
            braced(&s, P1, trap.clone()),
            "your third Unit dies in a combat {1}"
        );
        assert_eq!(braced(&s, P2, trap), "");
    }

    #[test]
    fn radiant_deals_6() {
        assert_eq!(after_each(true), [40, 40, 34]);
    }
}
