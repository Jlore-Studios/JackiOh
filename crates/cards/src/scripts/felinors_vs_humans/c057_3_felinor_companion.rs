//! FvH #57.3 Felinor Companion (SPEC §8.14 row 57.3; §6.3 Summon, R60, R64, R129, R5355001, R8190001).
//! R8190001: one roll of the match rng in the hook, a number below `FELINOR_COMPANION_ODDS_DENOMINATOR`
//! (200): the top value, 199, summons FvH #89 GIGA Felinor, 198 a Felinor Token, and the rest one `summonRandom` over FvH
//! #57.4, #57.5 and #57.6 by id, one uniform pick drawn as it applies (R60), into the leftmost open unit
//! zone (R64); with no zone open nothing is summoned (R129), the roll drawn all the same. Radiant: the one
//! summoned is Radiant (R5355001, Radiant before each).

use jackioh_engine::prelude::*;

use crate::scripts::felinors_vs_humans::{c057_4_wide_felinor, c057_5_narrow_felinor, c057_6_square_felinor};

pub const ID: &str = "felinorsvshumans-057-3";

const COMPANIONS: [&str; 3] = [c057_4_wide_felinor::ID, c057_5_narrow_felinor::ID, c057_6_square_felinor::ID];

fn summon_one_of(ids: &[&str], radiant: bool) -> Effect {
    summon_random(json_as(json!({
        "query": { "defId": ids },
        "radiant": radiant,
    })))
}

fn companion(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            // Counted down from the top value, as every rare roll is (R8190000).
            let roll = ctx.rng.int(FELINOR_COMPANION_ODDS_DENOMINATOR);
            let from_top = usize::try_from(FELINOR_COMPANION_ODDS_DENOMINATOR - 1 - roll).unwrap_or(usize::MAX);
            let ids = match FELINOR_COMPANION_RARE_DEF_IDS.get(from_top) {
                Some(rare) => vec![*rare],
                None => COMPANIONS.to_vec(),
            };
            vec![summon_one_of(&ids, radiant)]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: companion(false),
        radiant: companion(true),
    }
}

/// R767000: the script #8190 replaced, the uniform pick with no rare roll.
pub fn script_kept_8190() -> CardScripts {
    let kept = |radiant: bool| Script {
        cry: Some(hook(move |_ctx| vec![summon_one_of(&COMPANIONS, radiant)])),
        ..Script::default()
    };
    CardScripts {
        base: kept(false),
        radiant: kept(true),
    }
}

// FvH #57.3 Felinor Companion — SPEC §8.14 row 57.3 (R60, R64, R129).
#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const WIDE: &str = "felinorsvshumans-057-4";
    const NARROW: &str = "felinorsvshumans-057-5";
    const SQUARE: &str = "felinorsvshumans-057-6";
    const BODY: &str = "stand-in (1) 1/1";
    const FILLER: &str = "stand-in (0) Spell";
    const GIGA_FELINOR: &str = "felinorsvshumans-089";
    const FELINOR_TOKEN: &str = "core-t-felinor";

    fn cast(radiant: bool, field: Value) -> Scenario {
        cast_on("felinor-companion", radiant, field)
    }

    fn cast_on(seed: &str, radiant: bool, field: Value) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "field": field },
            "p2": { "hand": [FILLER] },
        }));
        s.play(ID, json!({}));
        s
    }

    fn summoned(s: &Scenario) -> Vec<String> {
        collect_events!(s.events(), GameEvent::Summoned { def_id, .. } => def_id.clone())
    }

    mod base {
        use super::*;

        #[test]
        fn r60_r64_summons_one_of_the_three_felinors_into_the_leftmost_open_zone() {
            let s = cast(false, json!([{ "def": BODY, "lane": 1 }]));
            let landed = summoned(&s);
            assert_eq!(landed.len(), 1, "one Felinor: {landed:?}");
            assert!([WIDE, NARROW, SQUARE].contains(&landed[0].as_str()), "{} is a companion", landed[0]);
            let felinor = s.unit_at(P1, 2);
            assert_eq!(felinor.def_id, landed[0]);
            assert!(!felinor.radiant);
        }

        #[test]
        fn r129_with_no_zone_open_nothing_is_summoned() {
            let s = cast(false, json!([BODY, BODY, BODY, BODY, BODY]));
            assert!(summoned(&s).is_empty());
        }
    }

    mod rare_rolls {
        use super::*;

        fn landing(def_id: &str, radiant: bool) -> Scenario {
            let seed = seed_where("r8190001-companion", |seed| summoned(&cast_on(seed, radiant, json!([]))) == [def_id]);
            cast_on(&seed, radiant, json!([]))
        }

        #[test]
        fn r8190001_a_rare_roll_summons_giga_felinor() {
            let s = landing(GIGA_FELINOR, false);
            assert!(!s.unit_at(P1, 1).radiant);
        }

        #[test]
        fn r8190001_a_rare_roll_summons_a_felinor_token_radiant_on_the_radiant_face() {
            let s = landing(FELINOR_TOKEN, true);
            assert!(s.unit_at(P1, 1).radiant, "the token is Radiant");
        }

        #[test]
        fn r8190001_the_kept_script_never_rolls_a_rare_one() {
            crate::under_kept(ID, super::super::script_kept_8190(), || {
                for n in 0..400 {
                    let landed = summoned(&cast_on(&format!("r8190001-kept-{n}"), false, json!([])));
                    assert!([WIDE, NARROW, SQUARE].contains(&landed[0].as_str()), "{landed:?}");
                }
            });
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn summons_a_radiant_one_of_the_three() {
            let s = cast(true, json!([]));
            let landed = summoned(&s);
            assert_eq!(landed.len(), 1, "one Felinor: {landed:?}");
            assert!([WIDE, NARROW, SQUARE].contains(&landed[0].as_str()), "{} is a companion", landed[0]);
            let felinor = s.unit_at(P1, 1);
            assert_eq!(felinor.def_id, landed[0]);
            assert!(felinor.radiant, "the companion is Radiant");
        }
    }
}
