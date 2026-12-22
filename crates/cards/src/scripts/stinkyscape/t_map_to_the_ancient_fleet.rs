//! S T-map-to-the-ancient-fleet Map to the Ancient Fleet (SPEC §7 row T-map-to-the-ancient-fleet;
//! Also R8190008.
//! §2.4, R8566017, R8566018). Rule-made (R8566018): a dealt starscape node is the Ancient Fleet once in
//! `STARSCAPE_ANCIENT_FLEET_ODDS_DENOMINATOR` (R8566017), and traveling it adds this. It adds a Drone Core
//! XXX, Radiant on its Radiant face; a full hand burns it (§2.4).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-t-map-to-the-ancient-fleet";

fn face(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |_| {
            vec![add_to_hand(json_as(json!({ "defId": DRONE_CORE_XXX_DEF_ID, "radiant": radiant })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    fn cast(radiant: bool) -> Vec<bool> {
        let mut s = scenario(json!({
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "library": filler(4) },
            "p2": idle(),
        }));
        s.play(ID, json!({}));
        s.hand(P1)
            .into_iter()
            .filter(|card| card.def_id == DRONE_CORE_XXX_DEF_ID)
            .map(|card| card.radiant)
            .collect()
    }

    #[test]
    fn r8566018_it_adds_a_drone_core_xxx() {
        assert_eq!(cast(false), vec![false]);
    }

    #[test]
    fn r8566018_radiant_it_adds_a_radiant_drone_core_xxx() {
        assert_eq!(cast(true), vec![true]);
    }

    #[test]
    fn r8566018_it_is_rule_made() {
        assert!(jackioh_engine::RULE_MADE_DEF_IDS.contains(&ID));
        assert_eq!(ANCIENT_FLEET_MAP_DEF_ID, ID);
    }
}
