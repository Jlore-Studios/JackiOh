//! SPEC §8.16 VG #81.5 Mimicked Bloodreaver (R5865100, R1, R5865310, R384, R85).
//! A Field Spell token of #81; Indestructible and Immutable are catalog data. Cry (R1, run as the Field Spell
//! is played): `summon_from_deaths` (R5865310): one of its controller's Units that died this game per open unit
//! zone, left to right, each death used once, on the face it died with; the base face's at random, the Radiant
//! face's strongest first, each given the declared `buff` (+2/+2). Activate (R384, once a turn, no cost): the
//! declared `damage` (3, Radiant 6) to one character of either side, its controller healed by what it dealt
//! (R85's stated Lifesteal).

use jackioh_engine::effects::{SummonFromDeathsArgs, summon_from_deaths};
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-081-5";

const ABILITY: &str = "drain";

fn drain() -> ActivationDecl {
    ActivationDecl {
        id: ABILITY.to_string(),
        label: "Deal damage. Lifesteal".to_string(),
        uses: ActivationUses::Count(1),
        cost: None,
        targets: vec![TargetDecl {
            aim: Some(TargetAim::Harm),
            ..TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit", "hero"] }))
        }],
        modes: vec![],
        can_activate: None,
        has: None,
        run: hook(|ctx| {
            vec![damage(json_as(json!({
                "to": { "of": "chosen" },
                "amount": param(&*ctx, "damage"),
                "lifesteal": true,
            })))]
        }),
    }
}

fn reaver(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let args = if radiant {
                let buff = param(&*ctx, "buff");
                SummonFromDeathsArgs {
                    strongest: Some(true),
                    buff: Some(AttackHealth {
                        attack: buff,
                        health: buff,
                    }),
                }
            } else {
                SummonFromDeathsArgs::default()
            };
            vec![summon_from_deaths(args)]
        })),
        activations: vec![drain()],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: reaver(false),
        radiant: reaver(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const SMALL: &str = "stand-in (1) 1/1";
    const BIG: &str = "stand-in (1) 5/5";
    const TOUGH: &str = "stand-in (1) 0/40";

    /// P1's two Units die first, one by one, to Hit Job; the log is kept unasked (R5865969).
    fn board(radiant: bool, seed: &str) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": {
                "hand": [{ "def": ID, "radiant": radiant }, HIT_JOB, HIT_JOB, FILLER],
                "field": [SMALL, BIG],
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "field": [TOUGH] },
        }));
        for lane in [1, 2] {
            let unit = s.unit_at(P1, lane).id;
            s.play(HIT_JOB, pick::targets(pick::id(&unit)));
            s.expect_in_zone(unit.as_str(), "graveyard");
        }
        s
    }

    fn mine(s: &Scenario) -> Vec<CardInstance> {
        active_units_of(s.state(), P1).into_iter().cloned().collect()
    }

    fn activate_drains(radiant: bool, amount: i32) {
        let mut s = board(radiant, "vg-081-5-drain");
        s.play(ID, json!({}));
        s.state_mut().players.p1.hero.health = 10;
        let tough = s.unit_at(P2, 1).id;
        s.activate(ID, json!({ "targets": pick::id(&tough) }));
        assert_eq!(s.card(&tough).damage, amount);
        assert_eq!(s.state().players.p1.hero.health, 10 + amount);
    }

    mod base {
        use super::*;

        #[test]
        fn its_cry_brings_back_the_units_that_died() {
            let mut s = board(false, "vg-081-5-cry");
            s.play(ID, json!({}));
            let mut back: Vec<String> = mine(&s).iter().map(|card| card.def_id.clone()).collect();
            back.sort();
            let mut want = vec![SMALL.to_string(), BIG.to_string()];
            want.sort();
            assert_eq!(back, want, "each death once");
            assert!(mine(&s).iter().all(|card| card.buffs.attack == 0));
        }

        #[test]
        fn its_activate_deals_3_with_lifesteal() {
            activate_drains(false, 3);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn its_cry_brings_back_the_strongest_first_with_2_2() {
            let mut s = board(true, "vg-081-5-rcry");
            s.play(ID, json!({}));
            let back = mine(&s);
            assert_eq!(back.len(), 2);
            assert_eq!(back[0].def_id, BIG, "the strongest takes the leftmost zone");
            assert!(back.iter().all(|card| card.buffs.attack == 2 && card.buffs.health == 2));
        }

        #[test]
        fn its_activate_deals_6_with_lifesteal() {
            activate_drains(true, 6);
        }
    }
}
