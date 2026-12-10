//! Stinkyscape #66 Miner mk5 (SPEC §8.10 row 66, R4285001, R1086, R1751000, R1852001, R1852000, R1840001).
//! R1872000: the Activate, its uses a turn (R384), gains one Resource rolled over every Resource the
//! catalog holds (R1840002) into the hand of the Unit's controller, a full hand burning it (R2250000).
//! Lucky 2 is catalog data: the Resource is rolled twice more, the rarest kept (`gain_lucky_resources`,
//! R5382003). `script_before_5382` keeps Activate 5 with no Lucky for replays through v0.7.0 (R767000).

use jackioh_engine::effects::{GainResourcesArgs, gain_lucky_resources, gain_resources};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-066";

/// Three uses a turn (R384).
const USES: i32 = 3;
/// Five uses a turn, through v0.7.0.
const USES_BEFORE_5382: i32 = 5;

/// R1872000: gain a random [Radiant] Resource, `uses` a turn; `lucky` keeps the rarest of the Miner's
/// Lucky rolls (R5382003).
fn mine(radiant: bool, uses: i32, lucky: bool) -> Script {
    let label = if radiant {
        "Gain a random Radiant Stinkyscape Resource"
    } else {
        "Gain a random Stinkyscape Resource"
    };
    let dig = ActivationDecl {
        id: "mine".to_string(),
        label: label.to_string(),
        uses: ActivationUses::Count(uses),
        cost: None,
        targets: Vec::new(),
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(move |_ctx| {
            let args = GainResourcesArgs {
                count: 1,
                radiant: radiant.then_some(true),
                ..GainResourcesArgs::default()
            };
            vec![if lucky { gain_lucky_resources(args) } else { gain_resources(args) }]
        }),
    };
    Script {
        activations: vec![dig],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: mine(false, USES, true),
        radiant: mine(true, USES, true),
    }
}

/// R767000: the scripts through v0.7.0, five uses a turn and one roll. `KEPT_SCRIPTS` folds those
/// replays under it.
pub fn script_before_5382() -> CardScripts {
    CardScripts {
        base: mine(false, USES_BEFORE_5382, false),
        radiant: mine(true, USES_BEFORE_5382, false),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::stinkyscape_family as fam;

    #[test]
    fn r1872000_r2250000_its_activate_gains_one_random_resource_into_the_hand() {
        fam::miner_gains_one(ID, "s066");
    }

    #[test]
    fn r1840001_r2250000_into_a_full_hand_the_resource_burns() {
        fam::miner_burns_when_full(ID, "s066");
    }

    #[test]
    fn r384_r5382003_3_uses_a_turn_then_refused_and_again_next_turn() {
        fam::miner_uses_limit(ID, "s066", super::USES);
    }

    #[test]
    fn r1086_r1872000_equipped_onto_a_unit_the_host_takes_the_activate() {
        fam::miner_equip(ID, "s066");
    }

    #[test]
    fn r5382003_its_lucky_keeps_the_rarer_resource() {
        fam::miner_lucky_keeps_the_rarer(ID, "s066", super::script_before_5382);
    }

    #[test]
    fn radiant_the_resource_is_radiant() {
        fam::miner_radiant_gain(ID, "s066");
    }
}
