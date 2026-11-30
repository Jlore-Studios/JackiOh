//! Stinkyscape #66 Miner mk5 (SPEC §8.10 row 66). Unit 0/8 → 0/16, cost 4, Legendary.
//!   Base:    "Starship Piece, Lucky 2
//!            Activate 3: Gain a random Stinkyscape Resource."
//!   Radiant: "Starship Piece, Lucky 2
//!            Activate 3: Gain a random Radiant Stinkyscape Resource."
//!
//! Starship Piece is a catalog keyword the engine plays, and Equip was one through v0.6.7k (R4285001): Equipped onto one of your Units it
//! fuses into it (R1086), which then takes the Activate (R1751000) and is a piece only if it was one
//! (R1852001); played alone, its death fuses a copy into its owner's Dormant Starship (R1852000).
//! R1872000: the Activate, its uses a turn (R384), gains one Resource rolled over every Resource the
//! catalog holds (R1840002) into the hand of the controller of the Unit it is on, a full hand burning
//! it (R2250000); the Radiant face's Resource is Radiant.
//! Since issue #5382 (R5382003) it is Activate 3 (three uses a turn) and prints Lucky 2, catalog data: the
//! Resource is rolled 2 more times and the rarest kept (`gain_lucky_resources`). Through v0.7.0 it was
//! Activate 5 with no Lucky (`script_before_5382`, R767000).

use jackioh_engine::effects::{GainResourcesArgs, gain_lucky_resources, gain_resources};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-066";

/// "Activate 3": three uses a turn (R384), since issue #5382.
const USES: i32 = 3;
/// "Activate 5": five uses a turn, through v0.7.0.
const USES_BEFORE_5382: i32 = 5;

/// R1872000: "Gain a random [Radiant] Stinkyscape Resource", `uses` a turn; `lucky` rolls it with the Miner's
/// Lucky, keeping the rarest (R5382003), as since issue #5382.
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

/// R767000: the scripts through v0.7.0, five uses a turn and one roll (issue #5382). `KEPT_SCRIPTS`
/// folds those replays under it.
pub fn script_before_5382() -> CardScripts {
    CardScripts {
        base: mine(false, USES_BEFORE_5382, false),
        radiant: mine(true, USES_BEFORE_5382, false),
    }
}

// Stinkyscape #66 Miner mk5 — SPEC §8.10 row 66, BUILD M12 row S 66 (R1840001, R1840002, R2250000).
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
