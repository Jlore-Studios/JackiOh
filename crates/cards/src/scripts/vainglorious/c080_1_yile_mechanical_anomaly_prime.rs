//! SPEC §8.16 VG #80.1 Yile, Mechanical Anomaly Prime (R5865100, R4, R80, R172, R5865304).
//! A Unit token of #80, #80's builder (`c080_yile_mechanical_anomaly::yile`): the Cry adds a Mechanic Break mk2
//! (#80.4), its effect fixed at random as it is made on the base face (R5865304; one of the three built,
//! #80.4's note), Radiant on the Radiant face; the Death shuffles a Yile, Mechanical Anomaly Prime Prime
//! (#80.2) into its controller's deck, Radiant on the Radiant face.

use jackioh_engine::prelude::*;

use super::c080_4_mechanic_break_v2::BUILT;
use super::c080_yile_mechanical_anomaly::yile;

pub const ID: &str = "vainglorious-080-1";

const BREAK: &str = "vainglorious-080-4";
const PRIME: &str = "vainglorious-080-2";

pub fn script() -> CardScripts {
    CardScripts {
        base: yile(false, BREAK, BUILT.len(), Some(PRIME)),
        radiant: yile(true, BREAK, BUILT.len(), Some(PRIME)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::c080_yile_mechanical_anomaly::tests::play_and_kill;

    mod base {
        use super::*;

        #[test]
        fn r5865304_its_cry_adds_a_stamped_v2_and_its_death_shuffles_a_prime_prime() {
            play_and_kill(ID, false, BREAK, BUILT.len() as i32, Some(PRIME));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn its_cry_adds_a_radiant_v2_and_its_death_a_radiant_prime_prime() {
            play_and_kill(ID, true, BREAK, BUILT.len() as i32, Some(PRIME));
        }
    }
}
