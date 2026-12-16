//! SPEC §8.16 VG #131 Brazen Billy (R5865100, R5865000, R380, R382).
//! A Unit (VG1). The aura is §10.4 layer 5 on its controller's Units, Billy included (R12): Can't Defend and
//! Crit of the declared `crit`, summing with every other source's Crit (R5865000). Its Cry adds one random
//! non-token card carrying the Power-Item tag from the pool's sets (R380, R382); Radiant: made Radiant.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-131";

fn aura() -> AuraHook {
    aura_hook(|a| {
        let controller = a.self_.controller;
        vec![AuraEntry {
            applies: Box::new(move |unit: &CardInstance| unit.controller == controller),
            mod_: StatMod {
                keywords: Some(vec![Keyword::CantDefend, Keyword::Crit { n: param(&a, "crit") }]),
                ..StatMod::default()
            },
        }]
    })
}

fn face(radiant: bool) -> Script {
    Script {
        aura: Some(aura()),
        cry: Some(hook(move |_ctx| {
            vec![add_random_from_catalog(json_as(json!({
                "query": { "tags": ["Power-Item"] },
                "count": 1,
                "radiant": radiant,
            })))]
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
    use jackioh_engine::SetName;
    use jackioh_engine::crit::crit_on;

    const BODY: &str = "stand-in (0) 2/2";

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": {
                "field": [{ "def": ID, "radiant": radiant, "lane": 1 }, { "def": BODY, "lane": 2 }],
                "hand": [FILLER],
                "library": filler(4),
            },
            "p2": { "field": [{ "def": BODY, "lane": 1 }], "hand": [FILLER], "library": filler(4) },
        }))
    }

    fn aura_reaches_its_side(radiant: bool, crit: i32) {
        let s = board(radiant);
        for unit in [s.unit_at(P1, 1), s.unit_at(P1, 2)] {
            assert!(s.stats(&unit.id).keywords.contains(&Keyword::CantDefend), "{}", unit.def_id);
            assert_eq!(crit_on(s.state(), s.card(&unit.id)), crit, "{}", unit.def_id);
        }
        let theirs = s.unit_at(P2, 1);
        assert!(!s.stats(&theirs.id).keywords.contains(&Keyword::CantDefend), "not the enemy's");
        assert_eq!(crit_on(s.state(), s.card(&theirs.id)), 0);
    }

    fn cry_adds_a_power_item(radiant: bool) {
        for n in 0..6 {
            let _held = preview_sets(&[SetName::Vainglorious]);
            let mut s = scenario(json!({
                "seed": format!("brazen-billy-{radiant}-{n}"),
                "p1": { "hand": [card_spec(ID, radiant)], "library": filler(4), "mana": 10 },
                "p2": { "hand": [FILLER], "library": filler(4) },
            }));
            s.play(ID, json!({}));
            let hand = s.hand(P1);
            assert_eq!(hand.len(), 1);
            let def = card_def(&hand[0].def_id);
            assert!(def.tags.contains(&Tag::PowerItem) && !def.token, "{}", def.id);
            assert_eq!(hand[0].radiant, radiant, "{}", def.id);
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r5865000_your_units_have_cant_defend_and_crit_10() {
            aura_reaches_its_side(false, 10);
        }

        #[test]
        fn its_cry_adds_a_random_power_item() {
            cry_adds_a_power_item(false);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5865000_your_units_have_cant_defend_and_crit_20() {
            aura_reaches_its_side(true, 20);
        }

        #[test]
        fn its_cry_adds_a_random_radiant_power_item() {
            cry_adds_a_power_item(true);
        }
    }
}
