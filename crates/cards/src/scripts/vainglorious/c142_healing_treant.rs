//! SPEC §8.16 VG #142 Healing Treant (R5865100, R7775000, R7767008).
//! #141's Treant shape: its Death casts a new VG #32 Halcyon Potion (`cast_new`) for its controller's opponent
//! (base, R7767008: their card, their hero) or its controller (Radiant).

use jackioh_engine::effects::{CastHow, CastNewArgs, cast_new};
use jackioh_engine::prelude::*;

use super::c141_gold_treant::treant;

pub const ID: &str = "vainglorious-142";
const POTION: &str = "vainglorious-032";

fn reward(_ctx: &mut EffectContext<'_>, to: PlayerSpec) -> Vec<Effect> {
    vec![cast_new(CastNewArgs {
        def: POTION.into(),
        radiant: None,
        how: CastHow {
            caster: Some(to),
            ..CastHow::default()
        },
    })]
}

pub fn script() -> CardScripts {
    CardScripts {
        base: treant(false, reward),
        radiant: treant(true, reward),
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, POTION};
    use crate::scripts::vainglorious::c141_gold_treant::tests::{played_and_killed, treant_board};
    use crate::testing::*;

    const HURT: i32 = 20;

    /// Each hero's Health and Armor once the Treant, played on `side`, dies, both heroes hurt to `HURT`.
    fn healed(radiant: bool, side: PlayerId) -> [(i32, i32); 2] {
        let mut s = treant_board(ID, radiant);
        for seat in [P1, P2] {
            s.state_mut().players[seat].hero.health = HURT;
        }
        played_and_killed(&mut s, ID, side);
        [P1, P2].map(|seat| (s.state().players[seat].hero.health, s.state().players[seat].hero.armor))
    }

    fn potion_in(s: &Scenario, seat: PlayerId) -> bool {
        s.state().players[seat].graveyard.iter().any(|card| card.def_id == POTION)
    }

    mod base {
        use super::*;

        #[test]
        fn r7775000_its_death_casts_a_halcyon_potion_for_your_opponent() {
            let [mine, theirs] = healed(false, P1);
            assert_eq!(mine, (HURT, 0));
            assert_eq!(theirs, (HURT + 5, 1));
        }

        #[test]
        fn r7775000_played_on_the_other_side_its_death_casts_it_for_you() {
            let [mine, theirs] = healed(false, P2);
            assert_eq!(mine, (HURT + 5, 1));
            assert_eq!(theirs, (HURT, 0));
        }

        #[test]
        fn r7767008_the_potion_is_the_opponents_card() {
            let mut s = treant_board(ID, false);
            played_and_killed(&mut s, ID, P1);
            assert!(potion_in(&s, P2) && !potion_in(&s, P1));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn its_death_casts_a_halcyon_potion_for_you() {
            let [mine, theirs] = healed(true, P1);
            assert_eq!(mine, (HURT + 5, 1));
            assert_eq!(theirs, (HURT, 0));
        }
    }
}
