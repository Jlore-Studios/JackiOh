//! SPEC §8.16 VS #68 Lightstick Ocean (R6063100, §6.2, R1081000).
//! An Aura (§6.2) on the Human Harbinger's shape (FvH #78): every Unit of its controller's with the Human tag
//! in a unit zone or standing in the backrow (R1081000) has +`aura`/+`aura` and Lifesteal while the Field
//! Spell holds. Both faces' scripts are one, the Radiant face's 4 its declared `aura`.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorioussovereigns-068";

fn ocean() -> AuraHook {
    aura_hook(|ctx| {
        let amount = param(&ctx, "aura");
        vec![AuraEntry {
            applies: Box::new(move |unit: &CardInstance| {
                unit.controller == ctx.self_.controller
                    && in_units_row_or_standing(ctx.state, unit)
                    && tags_of(ctx.state, unit).contains(&Tag::Human)
            }),
            mod_: StatMod {
                attack: Some(amount),
                max_health: Some(amount),
                keywords: Some(vec![Keyword::Lifesteal]),
                ..StatMod::default()
            },
        }]
    })
}

pub fn script() -> CardScripts {
    let base = Script {
        aura: Some(ocean()),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::scenario;

    const STOCKPILE: &str = "core-005"; // Stockpile
    const HUMAN: &str = "core-008"; // Mr. Vanilla: a 4/4 Human
    const OTHER: &str = "stand-in (1) 4/4"; // no tag

    fn ocean(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": {
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true }],
                "field": [HUMAN, OTHER],
                "hand": [STOCKPILE],
                "library": crate::filler(4),
            },
            "p2": { "field": [HUMAN], "hand": [STOCKPILE], "library": crate::filler(4) },
        }))
    }

    fn lifesteal(s: &Scenario, unit: &CardInstance) -> bool {
        unit_view(s.state(), unit)
            .keywords
            .iter()
            .any(|keyword| keyword.kind() == KeywordKind::Lifesteal)
    }

    fn check(radiant: bool, bonus: i32) {
        let s = ocean(radiant);
        let (human, other, enemy) = (s.unit_at(P1, 1), s.unit_at(P1, 2), s.unit_at(P2, 1));
        let view = unit_view(s.state(), &human);
        assert_eq!((view.attack, view.health), (4 + bonus, 4 + bonus));
        assert!(lifesteal(&s, &human));
        let plain = unit_view(s.state(), &other);
        assert_eq!((plain.attack, plain.health), (4, 4), "a Unit with no Human tag");
        assert!(!lifesteal(&s, &other));
        let theirs = unit_view(s.state(), &enemy);
        assert_eq!((theirs.attack, theirs.health), (4, 4), "an enemy Human");
        assert!(!lifesteal(&s, &enemy));
    }

    mod base {
        use super::*;

        #[test]
        fn your_humans_have_2_2_and_lifesteal() {
            check(false, 2);
        }

        #[test]
        fn the_lifesteal_heals_your_hero_by_the_damage_dealt() {
            let mut s = scenario(json!({
                "p1": {
                    "backrow": [{ "def": ID, "faceUp": true }],
                    "field": [HUMAN],
                    "hand": [STOCKPILE],
                    "health": 20,
                    "library": crate::filler(4),
                },
                "p2": { "hand": [STOCKPILE], "library": crate::filler(4) },
            }));
            s.attack(HUMAN, "hero");
            s.expect_health(P2, HERO_HEALTH - 6);
            s.expect_health(P1, 26);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn your_humans_have_4_4_and_lifesteal() {
            check(true, 4);
        }
    }
}
