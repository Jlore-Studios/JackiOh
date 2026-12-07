//! FvH #112.7 Heavy Module (SPEC §8.14 row 112.7).

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-112-7";

pub fn script() -> CardScripts {
    let base = Script::default();
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::{card_def, scenario};

    fn hits_for(radiant: bool, attack: i32) {
        let mut s = scenario(json!({
            "p1": { "hand": ["core-005"], "field": [{ "def": ID, "radiant": radiant }] },
            "p2": { "hand": ["core-005"] },
        }));
        let heavy = s.unit_at(P1, 1);
        s.attack(&heavy, "hero");
        s.expect_health(P2, HERO_HEALTH - attack);
        assert_eq!(s.count("summoned"), 0);
    }

    #[test]
    fn its_card_declares_no_numbers() {
        crate::register_all();
        assert!(card_def(ID).params.is_none());
    }

    #[test]
    fn r5700001_the_base_face_plays_as_a_vanilla_4_4() {
        hits_for(false, 4);
    }

    #[test]
    fn r5700001_the_radiant_face_plays_as_a_vanilla_12_12() {
        hits_for(true, 12);
    }
}
