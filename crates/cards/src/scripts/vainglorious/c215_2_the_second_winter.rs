//! SPEC §8.16 VG #215.2 The Second Winter (R453, R64, R129).
//! A `cast_new` of VG #215.4 Coldsnap for its caster (its base face on either face, as printed), then
//! {giants} VG #215.6 Hrimthurrs summoned for the opponent into R64's zones; with no zone left, no more.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-215-2";
const COLDSNAP: &str = "vainglorious-215-4";
const HRIMTHURR: &str = "vainglorious-215-6";

fn face() -> Script {
    Script {
        cry: Some(hook(|ctx| {
            let mut effects = vec![cast_new(CastNewArgs {
                def: CastNewDef::Def(CastDef {
                    def_id: COLDSNAP.to_string(),
                    radiant: Some(false),
                }),
                radiant: None,
                how: CastHow::default(),
            })];
            effects.extend((0..param(&*ctx, "giants")).map(|_| {
                summon(SummonArgs {
                    def_id: Some(HRIMTHURR.to_string()),
                    player: Some(PlayerSpec::Enemy),
                    ..SummonArgs::default()
                })
            }));
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    // One script: the Radiant face's one Hrimthurr is the declared `giants`.
    let base = face();
    let radiant = base.clone();
    CardScripts { base, radiant }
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

    #[test]
    fn r64_base_three_hrimthurrs_for_the_opponent() {
        let s = winter(false);
        assert_eq!(giants(&s), 3);
    }

    #[test]
    fn r64_radiant_one_hrimthurr_and_a_base_coldsnap() {
        let s = winter(true);
        assert_eq!(giants(&s), 1);
        assert_eq!(s.unit(P1, 1).expect("p1's unit").brittle.map(|b| b.count), Some(2));
    }
}
