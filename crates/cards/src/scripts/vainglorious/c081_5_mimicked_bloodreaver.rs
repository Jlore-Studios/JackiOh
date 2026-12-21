//! SPEC §8.16 VG #81.5 Mimicked Bloodreaver (R5865100, R1, R5865310, R384, R85).
//! A Field Spell token of #81. Cry: `summon_from_deaths`, a Unit of its controller's that died this game per
//! open zone, each death once, on its face (base: at random; Radiant: strongest first, +2/+2). Activate, once
//! a turn: 3 damage (Radiant 6) to any character, its controller healed by what it dealt (R85's Lifesteal).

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

    #[test]
    fn either_face_is_indestructible_and_immutable() {
        for radiant in [false, true] {
            let mut s = board(radiant, "vg-081-5-keywords");
            s.play(ID, json!({}));
            let keywords = jackioh_engine::layers::keywords_of(s.state(), s.card(ID));
            assert!(has_keyword(&keywords, KeywordKind::Indestructible));
            assert!(has_keyword(&keywords, KeywordKind::Immutable));
        }
    }

    fn mine(s: &Scenario) -> Vec<CardInstance> {
        active_units_of(s.state(), P1).into_iter().cloned().collect()
    }

    /// Seven Units of P1's that died this game, in the recursion log, and an empty board.
    const DEAD: [&str; 7] = [
        "stand-in (1) 1/1",
        "stand-in (1) 2/2",
        "stand-in (1) 3/3",
        "stand-in (1) 4/4",
        "stand-in (1) 5/5",
        "stand-in (1) 6/6",
        "stand-in (1) 7/7",
    ];

    fn graveyard_of_seven(radiant: bool, seed: &str) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "library": DEAD, "mana": 10 },
            "p2": { "hand": [FILLER] },
        }));
        let deaths = DEAD
            .iter()
            .map(|def_id| DeathRecord {
                def_id: (*def_id).to_string(),
                radiant: false,
                turn: 0,
            })
            .collect();
        s.state_mut().players.p1.recursion = Some(RecursionLog {
            deaths,
            ..RecursionLog::default()
        });
        s
    }

    /// The fill stops at the open unit zones: five of the seven, each a different death.
    fn fills_five_distinct(s: &Scenario) -> Vec<String> {
        let back: Vec<String> = mine(s).iter().map(|card| card.def_id.clone()).collect();
        assert_eq!(back.len() as i32, UNIT_ZONES, "one per unit zone, no more");
        let distinct: IndexSet<&String> = back.iter().collect();
        assert_eq!(distinct.len(), back.len(), "each death once");
        assert!(back.iter().all(|def| DEAD.contains(&def.as_str())));
        back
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
        fn its_cry_fills_only_the_open_unit_zones_and_picks_at_random() {
            let mut picks: IndexSet<Vec<String>> = IndexSet::new();
            for seed in 0..8 {
                let mut s = graveyard_of_seven(false, &format!("vg-081-5-random-{seed}"));
                s.play(ID, json!({}));
                picks.insert(fills_five_distinct(&s));
            }
            assert!(picks.len() > 1, "the base face draws its deaths at random: {picks:?}");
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
        fn its_cry_fills_the_open_zones_with_the_five_strongest() {
            let mut s = graveyard_of_seven(true, "vg-081-5-rstrongest");
            s.play(ID, json!({}));
            let back = fills_five_distinct(&s);
            assert_eq!(back, DEAD[2..].iter().rev().map(|def| def.to_string()).collect::<Vec<_>>());
        }

        #[test]
        fn its_activate_deals_6_with_lifesteal() {
            activate_drains(true, 6);
        }
    }
}
