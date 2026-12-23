//! S #170 Medium Asteroid (SPEC §8.10 row 170; §4.1, §4.4, §6.2, §6.3; R1840006, R2657000, R384, R1840000,
//! R2250000, R1840002, R386, R1431, R767000, R1855002, R2476000).

use crate::scripts::series::asteroid;
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-170";

pub fn script() -> CardScripts {
    asteroid::script()
}

pub fn script_v0_5_9f() -> CardScripts {
    asteroid::script_v0_5_9f()
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::stinkyscape_family as fam;

    const SELF_DAMAGE: i32 = 3;
    const RESOURCES: usize = 2;

    #[test]
    fn r1840006_activate_damages_then_tributes_and_pays() {
        fam::asteroid_activate_pays(ID, SELF_DAMAGE, RESOURCES);
    }

    #[test]
    fn destroyed_in_combat_or_by_twisting_nether_it_pays() {
        fam::asteroid_death_pays(ID, RESOURCES);
    }

    #[test]
    fn never_attacks_or_switches() {
        fam::asteroid_never_attacks(ID);
    }

    #[test]
    fn resources_and_self_damage_read_through_param() {
        fam::asteroid_params(ID);
    }

    #[test]
    fn radiant_no_damage_radiant_resources() {
        fam::asteroid_radiant(ID, RESOURCES);
    }

    /// R2476000, R1855002: no rider previews nothing; an Anomaly board's rider names the pool to both
    /// seats, and its Death's Resources come from it alone.
    #[test]
    fn r2476000_it_names_the_resource_pool_its_rider_holds() {
        fam::asteroid_rider_pool(ID);
    }
}
