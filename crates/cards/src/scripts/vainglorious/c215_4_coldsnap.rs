//! SPEC §8.16 VG #215.4 Coldsnap (R7781001, R1174000, R385).
//! A `freeze_all` of its caster's side, then Brittle {brittle} set on every card of their field (B3.3 rule 4,
//! R385). Only a Unit takes a Freeze (R1174000), so "your permanents" freezes their Units (R7781001).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-215-4";

fn face() -> Script {
    Script {
        cry: Some(hook(|ctx| {
            vec![
                freeze_all(json_as(json!({ "side": "self", "rows": ["units", "backrow"] }))),
                give_brittle(json_as(json!({
                    "scope": { "side": "self", "zones": ["field"] },
                    "n": param(&*ctx, "brittle"),
                }))),
            ]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    // One script: the Radiant face's Brittle 1 is the declared `brittle`.
    let base = face();
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const BODY: &str = "stand-in (1) 3/3";
    const WALL: &str = "stand-in (1) Trap";

    fn snap(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "hand": [{ "def": ID, "radiant": radiant }, FILLER],
                "field": [BODY],
                "backrow": [WALL],
                "library": filler(4),
            },
            "p2": { "field": [BODY], "library": filler(4) },
        }));
        s.play(ID, json!({}));
        s
    }

    fn brittle_of(s: &Scenario, player: PlayerId) -> Vec<Option<i32>> {
        let mut counts: Vec<Option<i32>> = s.unit(player, 1).into_iter().map(|card| card.brittle.map(|b| b.count)).collect();
        counts.extend(s.backrow(player, 1).map(|card| card.brittle.map(|b| b.count)));
        counts
    }

    #[test]
    fn r7781001_it_freezes_its_casters_units_and_no_enemy() {
        let s = snap(false);
        assert!(s.unit(P1, 1).expect("p1's unit").frozen.is_some());
        assert!(s.unit(P2, 1).expect("p2's unit").frozen.is_none());
    }

    #[test]
    fn r385_base_every_permanent_of_its_caster_has_brittle_2() {
        let s = snap(false);
        assert_eq!(brittle_of(&s, P1), vec![Some(2), Some(2)]);
        assert!(s.unit(P2, 1).expect("p2's unit").brittle.is_none());
    }

    #[test]
    fn r385_radiant_brittle_1() {
        let s = snap(true);
        assert_eq!(brittle_of(&s, P1), vec![Some(1), Some(1)]);
    }
}
