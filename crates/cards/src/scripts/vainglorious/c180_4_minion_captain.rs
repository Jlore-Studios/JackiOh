//! SPEC §8.16 VG #180.4 Minion Captain (R7776001, R1840005, R923, R5865100).
//! Its Death is `credits_on_death` and its aura `minion_aura` of the other Minions (`crate::minions`).

use jackioh_engine::prelude::*;

use crate::minions::{credits_on_death, minion_aura};

pub const ID: &str = "vainglorious-180-4";

pub fn script() -> CardScripts {
    let base = Script {
        death: Some(credits_on_death()),
        aura: Some(minion_aura(true)),
        ..Script::default()
    };
    // The Radiant face's larger gain is its `credits` param.
    CardScripts { radiant: base.clone(), base }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const STABBY: &str = "vainglorious-180-1";
    /// Neither a Minion nor the Captain's.
    const BODY: &str = "stand-in (1) 1/1";

    fn param(key: &str, radiant: bool) -> i32 {
        let def = card_def(ID);
        let param = def.params.as_ref().and_then(|params| params.iter().find(|p| p.key == key)).expect(key);
        if radiant { param.radiant } else { param.base }
    }

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": { "field": [{ "def": ID, "radiant": radiant }, STABBY, BODY], "hand": [HIT_JOB], "library": filler(4), "mana": 10 },
            "p2": { "field": [STABBY], "hand": [FILLER], "library": filler(4) },
        }))
    }

    fn attack_health(s: &Scenario, player: PlayerId, lane: i32) -> (i32, i32) {
        let unit = s.unit(player, lane).expect("a unit");
        let stats = s.stats(&unit.id);
        (stats.attack, stats.health)
    }

    #[test]
    fn r7776001_its_aura_gives_its_other_minions_alone_plus_one() {
        for radiant in [false, true] {
            let s = board(radiant);
            let buff = param("buff", radiant);
            let printed = card_def(STABBY).base.attack.zip(card_def(STABBY).base.health).expect("stats");
            assert_eq!(attack_health(&s, P1, 2), (printed.0 + buff, printed.1 + buff), "its Minion");
            assert_eq!(attack_health(&s, P1, 3), (1, 1), "not a Minion");
            assert_eq!(attack_health(&s, P2, 1), printed, "the enemy's Minion");
            let own = card_def(ID);
            let face = if radiant { &own.radiant } else { &own.base };
            assert_eq!(attack_health(&s, P1, 1), (face.attack.unwrap_or(0), face.health.unwrap_or(0)), "not itself");
        }
    }

    #[test]
    fn r7776001_two_captains_each_buff_the_other() {
        let s = scenario(json!({
            "p1": { "field": [ID, ID], "hand": [FILLER], "library": filler(4) },
            "p2": idle(),
        }));
        let printed = card_def(ID);
        let buff = param("buff", false);
        let expected = (printed.base.attack.unwrap_or(0) + buff, printed.base.health.unwrap_or(0) + buff);
        assert_eq!(attack_health(&s, P1, 1), expected);
        assert_eq!(attack_health(&s, P1, 2), expected);
    }

    #[test]
    fn r7776001_its_death_gains_its_controller_its_credits() {
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": { "hand": [HIT_JOB], "library": filler(4), "mana": 10 },
                "p2": { "field": [{ "def": ID, "radiant": radiant }], "hand": [FILLER], "library": filler(4) },
            }));
            let minion = s.card(ID).clone();
            s.play(HIT_JOB, pick::targets(pick::instance(&minion)));
            assert_eq!(market_credits_of(s.state(), P2), param("credits", radiant));
            assert_eq!(market_credits_of(s.state(), P1), 0);
        }
    }
}
