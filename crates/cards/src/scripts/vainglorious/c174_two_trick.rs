//! SPEC §8.16 VG #174 Two Trick (R5865100, R7779000, R7779004; §6.3, §2.4, R60).
//! VG #173's tricks, `units` of them (both faces 2: the list's Radiant "a Roll Locked units" read as its
//! base's two, VG4).

use jackioh_engine::prelude::*;

use super::c173_one_trick::tricks;

pub const ID: &str = "vainglorious-174";

pub fn script() -> CardScripts {
    CardScripts {
        base: Script {
            cry: Some(hook(|ctx| vec![tricks(param(ctx, "units"), None)])),
            ..Script::default()
        },
        radiant: Script {
            cry: Some(hook(|ctx| vec![tricks(param(ctx, "units"), Some(param_or(&*ctx, "setCost", 0)))])),
            ..Script::default()
        },
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::scripts::vainglorious::c173_one_trick::proof::*;

    const UNITS: usize = 2;

    mod base {
        use super::*;

        #[test]
        fn r7779004_adds_two_radiant_roll_lock_units() {
            adds_radiant_roll_lock_units(ID, false, UNITS);
        }

        #[test]
        fn r7779000_draws_from_every_roll_lock() {
            draws_from_every_roll_lock(ID);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r7779004_adds_two_radiant_roll_lock_units_costing_0() {
            adds_radiant_roll_lock_units(ID, true, UNITS);
        }
    }
}
