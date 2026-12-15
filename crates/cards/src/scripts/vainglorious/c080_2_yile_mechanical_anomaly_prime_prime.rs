//! SPEC §8.16 VG #80.2 Yile, Mechanical Anomaly Prime Prime (R5865100, R4, R5865304).
//! A Unit token of #80.1, #80's builder (`c080_yile_mechanical_anomaly::yile`) with no Death: the Cry adds a
//! Mechanic Break mk3 (#80.5), one of its four effects fixed at random as it is made on the base face
//! (R5865304), Radiant on the Radiant face.

use jackioh_engine::prelude::*;

use super::c080_5_mechanic_break_v3::MODES;
use super::c080_yile_mechanical_anomaly::yile;

pub const ID: &str = "vainglorious-080-2";

const BREAK: &str = "vainglorious-080-5";

pub fn script() -> CardScripts {
    CardScripts {
        base: yile(false, BREAK, MODES.len(), None),
        radiant: yile(true, BREAK, MODES.len(), None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::c080_yile_mechanical_anomaly::tests::play_and_kill;

    mod base {
        use super::*;

        #[test]
        fn r5865304_its_cry_adds_a_stamped_v3_and_it_has_no_death() {
            play_and_kill(ID, false, BREAK, MODES.len() as i32, None);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn its_cry_adds_a_radiant_v3() {
            play_and_kill(ID, true, BREAK, MODES.len() as i32, None);
        }
    }
}
