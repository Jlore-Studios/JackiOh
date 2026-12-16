//! SPEC §8.16 VG #147 Treant Summoning (R5865100, R7775000, R7775001, R7775002).
//! #146's summon of each Treant (R7775001) for its caster; the Radiant face's are Radiant, its "for your
//! opponent" read as for its caster (R7775002, VG4).

use jackioh_engine::prelude::*;

use super::c146_living_forest::each_treant;

pub const ID: &str = "vainglorious-147";

fn summoning(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |_ctx| each_treant(PlayerSpec::SelfSide, radiant, &[]))),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: summoning(false),
        radiant: summoning(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::query::TREANTS;
    use crate::scripts::vainglorious::c146_living_forest::tests::{cast, treants_on};
    use crate::testing::*;

    fn summons_each_treant_for_you(radiant: bool) {
        let s = cast(ID, radiant, json!([]));
        let mine = treants_on(&s, P1);
        assert_eq!(def_ids(&mine), TREANTS.to_vec(), "one of each, in index order");
        assert!(treants_on(&s, P2).is_empty());
        for treant in &mine {
            assert_eq!(treant.radiant, radiant, "{}", treant.def_id);
            assert_eq!(treant.controller, P1);
        }
    }

    #[test]
    fn base_summons_each_treant_for_you() {
        summons_each_treant_for_you(false);
    }

    #[test]
    fn r7775002_radiant_summons_each_radiant_treant_for_you() {
        summons_each_treant_for_you(true);
    }
}
