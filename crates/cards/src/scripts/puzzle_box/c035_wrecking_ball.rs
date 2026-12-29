//! SPEC §8.17 PB #35 Wrecking Ball (R9983010, R3546001, R89).

use jackioh_engine::prelude::*;
use jackioh_engine::zones::BOTH_ROWS;

pub const ID: &str = "puzzlebox-035";

pub fn script() -> CardScripts {
    let base = Script {
        death: Some(hook(|ctx| {
            let Some(me) = ctx.self_.as_ref() else {
                return vec![];
            };
            let (state, player) = (&*ctx.state, opponent_of(ctx.controller));
            let mut met: Vec<String> = Vec::new();
            for row in BOTH_ROWS {
                for lane in lanes_of(me) {
                    if let Some(card) = occupant_at(state, ZoneSlot { player, row, lane })
                        && !met.contains(&card.id)
                    {
                        met.push(card.id.clone());
                    }
                }
            }
            met.into_iter()
                .map(|id| destroy(json_as(json!({ "target": { "of": "instance", "instanceId": id } }))))
                .collect()
        })),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    #[test]
    fn r9983010_it_takes_both_rows_of_both_its_lanes() {
        for radiant in [false, true] {
            let toll = |lane: i32| json!({ "def": "puzzlebox-023", "faceUp": true, "lane": lane });
            let mut s = scenario(json!({
                "p1": {
                    "field": [{ "def": ID, "radiant": radiant, "lane": 2 }],
                    "hand": ["puzzlebox-020", FILLER],
                    "library": filler(2),
                    "mana": 1,
                },
                "p2": {
                    "field": (1..=4).map(|lane| json!({ "def": "stand-in (1) 1/1", "lane": lane })).collect::<Vec<_>>(),
                    "backrow": [toll(1), toll(3)],
                    "library": filler(2),
                },
            }));
            let ball = s.unit_at(P1, 2);
            s.play("puzzlebox-020", pick::targets(pick::instance(&ball)));
            let units: Vec<i32> = (1..=5).filter(|lane| s.unit(P2, *lane).is_some()).collect();
            assert_eq!(units, [1, 4]);
            let slot = |lane| ZoneSlot { player: P2, row: Row::Backrow, lane };
            assert!(card_at(s.state(), slot(1)).is_some() && card_at(s.state(), slot(3)).is_none());
        }
    }
}
