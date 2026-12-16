//! SPEC §8.16 VG #92 Weapon Infusion (R5865100, R5865000).
//! The aura is §10.4 layer 5 on its controller's Units (R12): +`attack` Attack, First Strike and Crit of the
//! declared `crit`, summing with every other source's Crit (R5865000). Brittle 2 is catalog data.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-092";

fn aura() -> AuraHook {
    aura_hook(|a| {
        let controller = a.self_.controller;
        vec![AuraEntry {
            applies: Box::new(move |unit: &CardInstance| unit.controller == controller),
            mod_: StatMod {
                attack: Some(param(&a, "attack")),
                keywords: Some(vec![Keyword::FirstStrike, Keyword::Crit { n: param(&a, "crit") }]),
                ..StatMod::default()
            },
        }]
    })
}

pub fn script() -> CardScripts {
    let base = Script {
        aura: Some(aura()),
        ..Script::default()
    };
    // The same script: the Radiant face's +2 and Crit 50 are its declared `attack` and `crit`.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;
    use jackioh_engine::crit::crit_on;

    const BODY: &str = "stand-in (0) 2/2";
    /// VG #68 Angry Alex: Crit 50 printed (Radiant 100).
    const ALEX: &str = "vainglorious-068";

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": {
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true, "lane": 1 }],
                "field": [{ "def": BODY, "lane": 1 }, { "def": ALEX, "lane": 2 }],
                "hand": [FILLER],
                "library": filler(4),
            },
            "p2": { "field": [{ "def": BODY, "lane": 1 }], "hand": [FILLER], "library": filler(4) },
        }))
    }

    fn check(radiant: bool, attack: i32, crit: i32) {
        let s = board(radiant);
        let (mine, alex, theirs) = (s.unit_at(P1, 1), s.unit_at(P1, 2), s.unit_at(P2, 1));
        let view = s.stats(&mine.id);
        assert_eq!(view.attack, 2 + attack, "its controller's Units have +{attack} Attack");
        assert!(view.keywords.contains(&Keyword::FirstStrike), "and First Strike");
        assert_eq!(crit_on(s.state(), s.card(&mine.id)), crit, "and Crit {crit}");
        assert_eq!(crit_on(s.state(), s.card(&alex.id)), 50 + crit, "R5865000: it adds to a printed Crit");
        let enemy = s.stats(&theirs.id);
        assert_eq!(enemy.attack, 2, "not the enemy's");
        assert!(!enemy.keywords.contains(&Keyword::FirstStrike));
        assert_eq!(crit_on(s.state(), s.card(&theirs.id)), 0);
    }

    #[test]
    fn r5865000_base_your_units_have_1_attack_first_strike_and_crit_25() {
        check(false, 1, 25);
    }

    #[test]
    fn r5865000_radiant_your_units_have_2_attack_first_strike_and_crit_50() {
        check(true, 2, 50);
    }
}
