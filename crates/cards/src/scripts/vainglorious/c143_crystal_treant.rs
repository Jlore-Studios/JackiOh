//! SPEC §8.16 VG #143 Crystal Treant (R5865100, R7775000, R5238002).
//! #141's Treant shape: its Death summons a VG #93 Crystal Infusion into the backrow of its controller's
//! opponent (base) or its controller (Radiant), R64's leftmost free zone; a full backrow summons nothing.

use jackioh_engine::prelude::*;

use super::c141_gold_treant::treant;

pub const ID: &str = "vainglorious-143";
const INFUSION: &str = "vainglorious-093";

/// R7775000: an Infusion summoned for `to`.
pub(crate) fn infusion(def_id: &'static str) -> impl Fn(PlayerSpec) -> Effect {
    move |to| {
        summon(SummonArgs {
            def_id: Some(def_id.to_string()),
            player: Some(to),
            ..SummonArgs::default()
        })
    }
}

fn reward(_ctx: &mut EffectContext<'_>, to: PlayerSpec) -> Vec<Effect> {
    vec![infusion(INFUSION)(to)]
}

pub fn script() -> CardScripts {
    CardScripts {
        base: treant(false, reward),
        radiant: treant(true, reward),
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, INFUSION};
    use crate::scripts::vainglorious::c141_gold_treant::tests::{played_and_killed, treant_board};
    use crate::testing::*;

    /// Who holds a Crystal Infusion in their backrow once the Treant, played on `side`, dies.
    fn infused(radiant: bool, side: PlayerId) -> Vec<PlayerId> {
        let mut s = treant_board(ID, radiant);
        played_and_killed(&mut s, ID, side);
        [P1, P2]
            .into_iter()
            .filter(|seat| s.state().players[*seat].backrow.iter().flatten().any(|card| card.def_id == INFUSION))
            .collect()
    }

    mod base {
        use super::*;

        #[test]
        fn r7775000_its_death_summons_a_crystal_infusion_for_your_opponent() {
            assert_eq!(infused(false, P1), vec![P2]);
        }

        #[test]
        fn r7775000_played_on_the_other_side_its_death_summons_it_for_you() {
            assert_eq!(infused(false, P2), vec![P1]);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn its_death_summons_a_crystal_infusion_for_you() {
            assert_eq!(infused(true, P1), vec![P1]);
        }
    }
}
