//! SPEC §8.16 VG #180.1 Stabby Minion (R7776001, R1840005, R5865100).
//! Its Death is `credits_on_death` (`crate::minions`); keywords and stats are catalog data.

use jackioh_engine::prelude::*;

use crate::minions::credits_on_death;

pub const ID: &str = "vainglorious-180-1";

pub fn script() -> CardScripts {
    let base = Script {
        death: Some(credits_on_death()),
        ..Script::default()
    };
    // The Radiant face's larger gain is its `credits` param.
    CardScripts { radiant: base.clone(), base }
}

/// R7776001: the four Minions' shared proof, each file's tests calling it with its own id.
#[cfg(test)]
pub(crate) mod proof {
    use crate::testing::*;

    pub(crate) fn credits_after_death(id: &str, radiant: bool) -> (i32, i32) {
        let mut s = scenario(json!({
            "p1": { "hand": [HIT_JOB], "library": filler(4), "mana": 10 },
            "p2": { "field": [{ "def": id, "radiant": radiant }], "hand": [FILLER], "library": filler(4) },
        }));
        let minion = s.card(id).clone();
        s.play(HIT_JOB, pick::targets(pick::instance(&minion)));
        (market_credits_of(s.state(), P2), market_credits_of(s.state(), P1))
    }

    pub(crate) fn credits_of(id: &str, radiant: bool) -> i32 {
        let def = card_def(id);
        let param = def.params.as_ref().and_then(|params| params.iter().find(|p| p.key == "credits")).expect("credits");
        if radiant { param.radiant } else { param.base }
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use super::proof::*;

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
