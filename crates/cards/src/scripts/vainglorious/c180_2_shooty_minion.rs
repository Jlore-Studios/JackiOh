//! SPEC §8.16 VG #180.2 Shooty Minion (R7776001, R1840005, R5865100).
//! Its Death is `credits_on_death` (`crate::minions`); keywords and stats are catalog data.

use jackioh_engine::prelude::*;

use crate::minions::credits_on_death;

pub const ID: &str = "vainglorious-180-2";

pub fn script() -> CardScripts {
    let base = Script {
        death: Some(credits_on_death()),
        ..Script::default()
    };
    // The Radiant face's larger gain is its `credits` param.
    CardScripts { radiant: base.clone(), base }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::scripts::vainglorious::c180_1_stabby_minion::proof::*;

    #[test]
    fn r7776001_base_its_death_gains_its_controller_its_credits() {
        assert_eq!(credits_after_death(ID, false), (credits_of(ID, false), 0));
    }

    #[test]
    fn r7776001_radiant_its_death_gains_twice_the_credits() {
        assert_eq!(credits_of(ID, true), 2 * credits_of(ID, false));
        assert_eq!(credits_after_death(ID, true), (credits_of(ID, true), 0));
    }
}
