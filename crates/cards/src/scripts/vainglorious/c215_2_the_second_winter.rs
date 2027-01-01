//! SPEC §8.16 VG #215.2 The Second Winter (R453, R64, R129, R10742005, R767000).
//! `cast_new` of a base Coldsnap, then `summon` for the opponent, at `stats` on the Radiant face since #10742
//! (R10742005, `script_before_10742`).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-215-2";
const COLDSNAP: &str = "vainglorious-215-4";
const HRIMTHURR: &str = "vainglorious-215-6";

fn face(sets_stats: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let mut effects = vec![cast_new(CastNewArgs {
                def: CastNewDef::Def(CastDef {
                    def_id: COLDSNAP.to_string(),
                    radiant: Some(false),
                }),
                radiant: None,
                how: CastHow::default(),
            })];
            let stats = sets_stats.then(|| param(&*ctx, "stats"));
            effects.extend((0..param(&*ctx, "giants")).map(|_| {
                summon(SummonArgs {
                    def_id: Some(HRIMTHURR.to_string()),
                    player: Some(PlayerSpec::Enemy),
                    stats_override: stats.map(|n| json_as(json!({ "attack": n, "health": n }))),
                    ..SummonArgs::default()
                })
            }));
            effects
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

/// R767000: before #10742 the Radiant face's Hrimthurr kept its own stats.
pub fn script_before_10742() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const BODY: &str = "stand-in (1) 3/3";

    fn winter(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "field": [BODY], "library": filler(4), "mana": 10 },
            "p2": { "library": filler(4) },
        }));
        s.play(ID, json!({}));
        s
    }

    fn giants(s: &Scenario) -> usize {
        (1..=UNIT_ZONES).filter_map(|lane| s.unit(P2, lane)).filter(|unit| unit.def_id == HRIMTHURR).count()
    }

    #[test]
    fn r453_it_casts_coldsnap_for_its_caster() {
        let s = winter(false);
        assert!(s.unit(P1, 1).expect("p1's unit").frozen.is_some());
        assert_eq!(s.unit(P1, 1).expect("p1's unit").brittle.map(|b| b.count), Some(2), "a base Coldsnap");
    }

    /// The opponent's Hrimthurr, as printed and as it stands.
    fn giant_stats(radiant: bool) -> ((i32, i32), (i32, i32)) {
        let s = winter(radiant);
        assert_eq!(giants(&s), 1, "radiant {radiant}");
        let giant = (1..=UNIT_ZONES).filter_map(|lane| s.unit(P2, lane)).find(|unit| unit.def_id == HRIMTHURR);
        let giant = giant.expect("a Hrimthurr");
        let stats = s.stats(&giant);
        let printed = crate::card_def(HRIMTHURR).base;
        ((printed.attack.unwrap_or(0), printed.health.unwrap_or(0)), (stats.attack, stats.health))
    }

    #[test]
    fn r64_r10742005_one_hrimthurr_for_the_opponent_a_2_2_on_the_radiant_face() {
        let (printed, stands) = giant_stats(false);
        assert_eq!(stands, printed);
        let (printed, stands) = giant_stats(true);
        assert_ne!(printed, (2, 2));
        assert_eq!(stands, (2, 2));
        crate::under_kept(ID, script_before_10742(), || {
            let (printed, stands) = giant_stats(true);
            assert_eq!(stands, printed, "R767000: its own stats");
        });
    }

    #[test]
    fn r453_the_radiant_face_casts_a_base_coldsnap() {
        let s = winter(true);
        assert_eq!(s.unit(P1, 1).expect("p1's unit").brittle.map(|b| b.count), Some(2));
    }
}
