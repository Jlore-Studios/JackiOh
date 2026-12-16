//! SPEC §8.16 VG #26 Tyrant's Monocle (R5865100, R5865000).
//! The aura is §10.4 layer 5: Crit of the declared `crit` on its controller's Units (R12), summing with
//! every other source's (R5865000: Lucky Strike's and Tyrant's Monocle's make one Crit).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-026";

fn aura() -> AuraHook {
    aura_hook(|a| {
        let controller = a.self_.controller;
        vec![AuraEntry {
            applies: Box::new(move |unit: &CardInstance| unit.controller == controller),
            mod_: StatMod {
                keywords: Some(vec![Keyword::Crit { n: param(&a, "crit") }]),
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
    // The same script: the Radiant face's Crit is its declared `crit`.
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

    fn crit_at(s: &Scenario, player: PlayerId, lane: i32) -> i32 {
        let unit = s.unit_at(player, lane);
        crit_on(s.state(), s.card(&unit.id))
    }

    fn check(radiant: bool, crit: i32) {
        let s = board(radiant);
        assert_eq!(crit_at(&s, P1, 1), crit, "its controller's Units");
        assert_eq!(crit_at(&s, P1, 2), 50 + crit, "R5865000: it adds to a printed Crit");
        assert_eq!(crit_at(&s, P2, 1), 0, "not the enemy's");
    }

    #[test]
    fn r5865000_base_your_units_have_crit_20() {
        check(false, 20);
    }

    #[test]
    fn r5865000_radiant_your_units_have_crit_50() {
        check(true, 50);
    }
}
