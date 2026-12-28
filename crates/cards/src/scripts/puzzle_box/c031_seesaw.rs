//! SPEC §8.17 PB #31 Seesaw (R9983005, R9983002, R3546001).

use jackioh_engine::prelude::*;
use jackioh_engine::query::is_unit_death;

pub const ID: &str = "puzzlebox-031";

/// The Units across from the lanes a Unit died in.
fn across(ctx: &EffectContext<'_>, event: &GameEvent, friendly_only: bool) -> Vec<String> {
    let GameEvent::Destroyed { controller, fell: Some(fell), .. } = event else {
        return vec![];
    };
    let state = &*ctx.state;
    if fell.row != Row::Units
        || (friendly_only && *controller != ctx.controller)
        || !is_unit_death(state, event)
    {
        return vec![];
    }
    let player = opponent_of(*controller);
    let mut met: Vec<String> = (fell.first..=fell.last)
        .filter_map(|lane| occupant_at(state, ZoneSlot { player, row: Row::Units, lane }))
        .map(|unit| unit.id.clone())
        .collect();
    met.dedup();
    met
}

fn seesaw(friendly_only: bool) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            tells_death_places: Some(true),
            ..StaticFlags::default()
        }),
        triggers: vec![
            TriggerDef::new("seesaw", &[GameEventType::Destroyed], move |ctx, event| {
                across(ctx, event, friendly_only)
                    .into_iter()
                    .map(|id| destroy(json_as(json!({ "target": { "of": "instance", "instanceId": id } }))))
                    .collect()
            })
            .with_when(move |ctx, event| !across(ctx, event, friendly_only).is_empty()),
        ],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: seesaw(false),
        radiant: seesaw(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    /// p1's lane 1 kills p2's lane 1 or dies to it; lanes 1 and 3 of each side, still held.
    fn rocked(radiant: bool, mine: &str, theirs: &str) -> [bool; 4] {
        let mut s = scenario(json!({
            "p1": {
                "field": [mine, FILLER_UNIT, { "def": "stand-in (1) 1/9", "lane": 3 }],
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true }],
                "hand": [FILLER],
                "library": filler(2),
            },
            "p2": {
                "field": [{ "def": "stand-in (1) 1/9", "lane": 1 }, { "def": theirs, "lane": 3 }],
                "library": filler(2),
            },
        }));
        s.state_mut().players[P1].auto_end_turn = Some(false);
        let unit = s.unit_at(P1, 1);
        s.attack(&unit, s.unit_at(P2, 3));
        [(P1, 1), (P1, 3), (P2, 1), (P2, 3)].map(|(player, lane)| s.unit(player, lane).is_some())
    }

    const FILLER_UNIT: &str = "stand-in (1) 1/9";

    #[test]
    fn r9983005_the_unit_across_from_the_dead_falls() {
        assert_eq!(rocked(false, "stand-in (1) 9/9", "stand-in (1) 1/1"), [true, false, true, false]);
        assert_eq!(rocked(false, "stand-in (1) 1/1", "stand-in (1) 9/9"), [false, true, false, true]);
    }

    #[test]
    fn r9983002_a_death_tells_its_place_only_while_a_card_asks() {
        for asked in [true, false] {
            let mut s = scenario(json!({
                "p1": {
                    "field": [{ "def": "stand-in (1) 9/9", "lane": 2 }],
                    "backrow": if asked { json!([{ "def": ID, "faceUp": true }]) } else { json!([]) },
                    "library": filler(2),
                },
                "p2": { "field": [{ "def": "stand-in (1) 1/1", "lane": 4 }], "library": filler(2) },
            }));
            s.state_mut().players[P1].auto_end_turn = Some(false);
            s.attack(s.unit_at(P1, 2), s.unit_at(P2, 4));
            let told: Vec<Option<DeathPlace>> = s
                .events()
                .iter()
                .filter_map(|event| match event {
                    GameEvent::Destroyed { fell, .. } => Some(*fell),
                    _ => None,
                })
                .collect();
            let place = DeathPlace { row: Row::Units, first: 4, last: 4 };
            assert_eq!(told, [asked.then_some(place)]);
        }
    }

    #[test]
    fn radiant_answers_your_dead_alone() {
        assert_eq!(rocked(true, "stand-in (1) 9/9", "stand-in (1) 1/1"), [true, true, true, false]);
        assert_eq!(rocked(true, "stand-in (1) 1/1", "stand-in (1) 9/9"), [false, true, false, true]);
    }
}
