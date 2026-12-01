//! SPEC §8.14 FvH #106 Rock Addict (R5235000, R1, R317, §2.4).
//! Cry (R1): `add_to_hand` of M #39.3 Dud; the Radiant face then also M #39.1 Auspicious Rock. Both are
//! base faces. A full hand burns what does not fit (§2.4, R317).

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-106";

/// M #39.3 Dud.
const DUD: &str = "meditative-039-3";
/// M #39.1 Auspicious Rock.
const AUSPICIOUS_ROCK: &str = "meditative-039-1";

fn addict(adds: &'static [&'static str]) -> Script {
    Script {
        cry: Some(hook(move |_ctx| {
            adds.iter()
                .map(|def_id| add_to_hand(json_as(json!({ "defId": def_id }))))
                .collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: addict(&[DUD]),
        radiant: addict(&[DUD, AUSPICIOUS_ROCK]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::testkit::*;

    use crate::{filler, scenario};

    const P1: PlayerId = PlayerId::P1;

    const KEEPER: &str = "stand-in (0) 1/1"; // a play always open

    fn added(radiant: bool) -> Vec<CardInstance> {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, KEEPER], "library": filler(4) },
            "p2": { "hand": [KEEPER], "library": filler(4) },
        }));
        s.play(ID, json!({ "zone": 1 }));
        s.hand(P1).into_iter().filter(|card| card.def_id != KEEPER).collect()
    }

    mod base {
        use super::*;

        #[test]
        fn declares_no_tuned_numbers() {
            assert!(crate::card_def(ID).params.is_none());
        }

        #[test]
        fn its_cry_adds_a_dud() {
            let got = added(false);
            assert_eq!(crate::def_ids(&got), vec![DUD]);
            assert!(!got[0].radiant);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn its_cry_adds_a_dud_and_an_auspicious_rock_both_on_their_base_faces() {
            let got = added(true);
            assert_eq!(crate::def_ids(&got), vec![DUD, AUSPICIOUS_ROCK]);
            for card in nonempty(got, "the added cards") {
                assert!(!card.radiant, "{} is on its base face", card.def_id);
            }
        }
    }
}
