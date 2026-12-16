//! SPEC §8.16 VG #62.1 Second Jolt (R5865904). A Spell token #62 makes, stamped (R5865303) with a Unit's cost
//! (its X, R1848003), Attack and Health: the stamped `damage` to a declared Unit or hero, either side, and the
//! stamped `heal` to its caster's hero (Radiant: twice both). Unstamped, its numbers are 0.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-062-1";

/// The Radiant face's "twice".
const RADIANT_TIMES: i32 = 2;

fn number(ctx: &EffectContext<'_>, key: &str) -> i32 {
    ctx.self_.as_ref().and_then(|card| stamped_number(card, key)).unwrap_or(0)
}

fn face(times: i32) -> Script {
    Script {
        targets: vec![TargetDecl::target(1, 1, json!({ "of": ["unit", "hero"] }))],
        cry: Some(hook(move |ctx| {
            let dealt = number(ctx, "damage") * times;
            let healed = number(ctx, "heal") * times;
            vec![
                damage(json_as(json!({ "to": { "of": "chosen" }, "amount": dealt }))),
                heal(json_as(json!({ "target": { "of": "selfHero" }, "amount": healed }))),
            ]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts { base: face(1), radiant: face(RADIANT_TIMES) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const SPELL: &str = "stand-in (1) Spell";
    const CURRENT: &str = "vainglorious-062";
    const FRIEND: &str = "stand-in (2) 3/5";
    const HERO: i32 = 30;
    const WOUND: i32 = 12;
    const ATTACK: i32 = 3;
    const HEALTH: i32 = 5;

    /// Alternating Current's Spell Damage +1 (Radiant +2) raises the Jolt's hit too, as any Spell's.
    fn jolted(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "hand": [SPELL],
                "field": [FRIEND],
                "backrow": [{ "def": CURRENT, "radiant": radiant, "faceUp": true }],
                "library": filler(6),
                "mana": 10,
            },
            "p2": { "hand": [SPELL], "library": filler(6) },
        }));
        let friend = s.unit_at(P1, 1);
        s.activate(CURRENT, json!({ "targets": pick::instance(&friend) }));
        run_as(&mut s, damage(json_as(json!({ "to": { "of": "selfHero" }, "amount": WOUND }))), P1);
        s
    }

    fn cast_at_hero(s: &mut Scenario) {
        let jolt = s.hand(P1).into_iter().find(|card| card.def_id == ID).expect("a Second Jolt in hand");
        s.play(&jolt, json!({ "targets": pick::hero(P2) }));
    }

    #[test]
    fn r5865904_it_costs_its_units_cost() {
        for radiant in [false, true] {
            let s = jolted(radiant);
            let jolt = s.hand(P1).into_iter().find(|card| card.def_id == ID).expect("in hand");
            assert_eq!(cost_now(s.state(), &jolt), 2);
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r5865904_it_deals_its_units_attack_and_heals_its_health() {
            let mut s = jolted(false);
            cast_at_hero(&mut s);
            s.expect_health(P2, HERO - ATTACK - 1);
            s.expect_health(P1, HERO - WOUND + HEALTH);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5865904_it_deals_and_heals_twice_as_much() {
            let mut s = jolted(true);
            cast_at_hero(&mut s);
            s.expect_health(P2, HERO - RADIANT_TIMES * ATTACK - 2);
            s.expect_health(P1, HERO - WOUND + RADIANT_TIMES * HEALTH);
        }
    }
}
