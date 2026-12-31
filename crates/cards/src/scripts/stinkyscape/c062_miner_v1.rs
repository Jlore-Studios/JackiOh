//! Stinkyscape #62 Miner mk1 (SPEC §8.10 row 62, R4285001, R1086, R1751000, R1852001, R1852000, R1840001,
//! R5680001, R77, R102, R482, R767000). R1872000: the Activate, once a turn (R384), extra turn cooldown
//! (R1841000), gains one Resource rolled over every Resource the catalog holds (R1840002) into the hand of
//! the Unit's controller, a full hand burning it (R2250000).

use jackioh_engine::effects::{GainResourcesArgs, gain_resources};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-062";

/// R1872000: gain a random [Radiant] Resource.
fn mine(radiant: bool) -> Script {
    let label = if radiant {
        "Gain a random Radiant Stinkyscape Resource"
    } else {
        "Gain a random Stinkyscape Resource"
    };
    let dig = ActivationDecl {
        id: "mine".to_string(),
        label: label.to_string(),
        uses: ActivationUses::Count(1),
        cost: Some(ActivationCost {
            extra_turn_cooldown: Some(true),
            ..ActivationCost::default()
        }),
        targets: Vec::new(),
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(move |_ctx| {
            vec![gain_resources(GainResourcesArgs {
                count: 1,
                radiant: radiant.then_some(true),
                ..GainResourcesArgs::default()
            })]
        }),
    };
    Script {
        activations: vec![dig],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: mine(false),
        radiant: mine(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::stinkyscape_family as fam;

    #[test]
    fn r1872000_r2250000_its_activate_gains_one_random_resource_into_the_hand() {
        fam::miner_gains(ID, "s062", 1);
    }

    #[test]
    fn r1840001_r2250000_into_a_full_hand_the_resource_burns() {
        fam::miner_burns_when_full(ID, "s062");
    }

    #[test]
    fn r1841000_once_a_turn_then_cooling_down_then_back() {
        fam::miner_cooldown(ID, "s062");
    }

    #[test]
    fn r1086_r1872000_equipped_onto_a_unit_the_host_takes_the_activate() {
        fam::miner_equip(ID, "s062", 1);
    }

    #[test]
    fn radiant_the_resource_is_radiant() {
        fam::miner_radiant_gain(ID, "s062", 1);
    }
}
