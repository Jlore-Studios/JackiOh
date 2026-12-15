//! SPEC §8.16 VG #78 Otherworldly Potions (R5865100, R4).
//! Three `add_to_hand`s in the order the text names them: VG #78.1, #78.3, #78.2; a full hand burns the
//! rest (R4). The Radiant face adds them Radiant.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-078";

/// Blastcrystal, Greater Healing and Volcanic Potion.
const POTIONS: [&str; 3] = ["vainglorious-078-1", "vainglorious-078-3", "vainglorious-078-2"];

fn potions(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |_ctx| {
            POTIONS
                .iter()
                .map(|potion| add_to_hand(json_as(json!({ "defId": potion, "radiant": radiant }))))
                .collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts { base: potions(false), radiant: potions(true) }
}

#[cfg(test)]
mod tests {
    use super::{ID, POTIONS};
    use crate::testing::*;

    fn adds_the_three(radiant: bool) {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "mana": 10 },
            "p2": { "hand": [FILLER] },
        }));
        s.play(ID, json!({}));
        let added: Vec<CardInstance> = s.hand(P1).into_iter().filter(|card| card.def_id != FILLER).collect();
        let ids: Vec<&str> = added.iter().map(|card| card.def_id.as_str()).collect();
        assert_eq!(ids, POTIONS.to_vec());
        assert!(added.iter().all(|card| card.radiant == radiant), "radiant {radiant}");
    }

    mod base {
        use super::*;

        #[test]
        fn adds_a_blastcrystal_a_greater_healing_and_a_volcanic_potion() {
            adds_the_three(false);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn adds_the_three_potions_radiant() {
            adds_the_three(true);
        }
    }
}
