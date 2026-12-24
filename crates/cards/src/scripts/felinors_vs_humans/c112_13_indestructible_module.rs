//! FvH #112.13 Indestructible Module (SPEC §8.14 row 112.13; R69, §6.1, R8853000).

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-112-13";

pub fn script() -> CardScripts {
    let base = Script::default();
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    const CRUSHER: &str = "stand-in (1) 40/40";

    fn survives(radiant: bool) {
        let mut s = scenario(json!({
            "p1": { "hand": ["core-005"], "field": [card_spec(ID, radiant)] },
            "p2": { "hand": ["core-005"], "field": [CRUSHER] },
        }));
        let module = s.unit_at(P1, 1);
        let crusher = s.unit_at(P2, 1);
        s.attack(&module, &crusher);
        s.expect_in_zone(module.id.as_str(), "field");
    }

    #[test]
    fn r8853000_the_radiant_face_is_6_6_three_times_the_base() {
        for (radiant, size) in [(false, 2), (true, 6)] {
            let mut s = scenario(json!({ "p1": { "field": [card_spec(ID, radiant)] }, "p2": {} }));
            let module = s.unit_at(P1, 1);
            s.expect_stats(&module, json!({ "attack": size, "health": size }));
        }
    }

    #[test]
    fn its_card_declares_no_numbers() {
        crate::register_all();
        assert!(card_def(ID).params.is_none());
    }

    #[test]
    fn r69_the_base_face_survives_a_lethal_hit() {
        survives(false);
    }

    #[test]
    fn r69_the_radiant_face_survives_a_lethal_hit() {
        survives(true);
    }
}
