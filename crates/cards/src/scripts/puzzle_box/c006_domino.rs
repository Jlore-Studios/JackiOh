//! SPEC §8.17 PB #6 Domino (R8363000, R8363002, R3546001).
//! Its Death reads the lane it died in from `self_`, the card as it died (R89), and marks the Units standing
//! next to it on the right of its own side: another Domino there falls in the next check, and so on along
//! the row.

use jackioh_engine::prelude::*;

pub const ID: &str = "puzzlebox-006";

const BASE_REACH: i32 = 1;

const RADIANT_REACH: i32 = 2;

fn domino(printed: i32) -> Script {
    Script {
        death: Some(hook(move |ctx| {
            let Some((me, at)) = ctx.self_.as_ref().and_then(|me| Some((me, slot_of(&*ctx.state, me)?))) else {
                return vec![];
            };
            // R1081000: a Domino that died standing in the backrow had no lane neighbours.
            if at.row != Row::Units {
                return vec![];
            }
            let reach = param_or(&*ctx, "units", printed);
            let last = lanes_of(me).last().copied().unwrap_or(at.lane);
            let mut next: Vec<&str> = (last + 1..=UNIT_ZONES.min(last + reach))
                .filter_map(|lane| occupant_at(&*ctx.state, ZoneSlot { lane, ..at }))
                .map(|unit| unit.id.as_str())
                .collect();
            next.dedup();
            next.into_iter()
                .map(|id| destroy(json_as(json!({ "target": { "of": "instance", "instanceId": id } }))))
                .collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts { base: domino(BASE_REACH), radiant: domino(RADIANT_REACH) }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    /// `row` stands from lane 1, and lane 1's Unit attacks a wall and dies to it.
    fn topple(row: Value) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "field": row, "hand": [FILLER], "library": crate::filler(2) },
            "p2": { "field": ["stand-in (1) 9/9", VANILLA, VANILLA], "library": crate::filler(2) },
        }));
        let first = s.unit_at(P1, 1);
        s.attack(&first, s.unit_at(P2, 1));
        s
    }

    fn standing(s: &Scenario) -> Vec<i32> {
        (1..=5).filter(|lane| s.unit(P1, *lane).is_some()).collect()
    }

    #[test]
    fn r8363002_base_death_destroys_the_unit_to_its_right_alone() {
        let s = topple(json!([card_spec(ID, false), VANILLA, VANILLA]));
        assert_eq!(standing(&s), vec![3]);
        assert!((1..=3).all(|lane| s.unit(P2, lane).is_some()), "the other side stands");
    }

    #[test]
    fn r8363002_a_row_of_dominoes_falls_in_a_chain() {
        let s = topple(json!([card_spec(ID, false), card_spec(ID, false), card_spec(ID, false), VANILLA, VANILLA]));
        assert_eq!(standing(&s), vec![5]);
    }

    #[test]
    fn r8363002_an_empty_zone_stops_the_chain() {
        let s = topple(json!([card_spec(ID, false), { "def": VANILLA, "lane": 3 }]));
        assert_eq!(standing(&s), vec![3]);
    }

    #[test]
    fn r8363002_radiant_death_destroys_the_next_two_units_to_its_right() {
        let s = topple(json!([card_spec(ID, true), VANILLA, VANILLA, VANILLA]));
        assert_eq!(standing(&s), vec![4]);
    }
}
