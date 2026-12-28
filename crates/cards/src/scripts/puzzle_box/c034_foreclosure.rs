//! SPEC §8.17 PB #34 Foreclosure (R9983009, R3546001).

use jackioh_engine::effects::unlock_all;
use jackioh_engine::prelude::*;
use jackioh_engine::zones::BOTH_ROWS;

pub const ID: &str = "puzzlebox-034";

/// The permanents that fill a Locked zone, each once.
fn in_locked_zones(state: &GameState, players: &[PlayerId]) -> Vec<String> {
    let mut met: Vec<String> = Vec::new();
    for player in players {
        for slot in BOTH_ROWS.into_iter().flat_map(|row| slots_of(*player, row)) {
            if is_locked(state, slot)
                && let Some(card) = card_at(state, slot).or_else(|| covering(state, slot))
                && !met.contains(&card.id)
            {
                met.push(card.id.clone());
            }
        }
    }
    met
}

fn foreclose(enemy_only: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let sides = active_first(&*ctx.state);
            let sides: Vec<PlayerId> =
                sides.into_iter().filter(|player| !enemy_only || *player != ctx.controller).collect();
            in_locked_zones(&*ctx.state, &sides)
                .into_iter()
                .map(|id| destroy(json_as(json!({ "target": { "of": "instance", "instanceId": id } }))))
                .chain([unlock_all(ZoneScope::default())])
                .collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: foreclose(false),
        radiant: foreclose(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    /// Lanes 1 and 4 Locked on both sides: what each side holds after, and the zones still Locked.
    fn foreclosed(radiant: bool) -> ([usize; 2], usize) {
        let side = json!({
            "field": ["stand-in (1) 1/1", "stand-in (1) 1/1", { "def": "felinorsvshumans-089", "lane": 3 }],
            "backrow": [{ "def": "puzzlebox-023", "faceUp": true }],
            "lockedUnits": [1],
            "lockedBackrow": [1, 4],
            "hand": [card_spec(ID, radiant), FILLER],
            "library": filler(2),
            "mana": 5,
        });
        let mut s = scenario(json!({ "p1": side, "p2": side }));
        s.play(ID, json!({}));
        let state = s.state();
        let held = [P1, P2].map(|player| {
            BOTH_ROWS
                .into_iter()
                .flat_map(|row| slots_of(player, row))
                .filter(|slot| card_at(state, *slot).is_some())
                .count()
        });
        let locked = PLAYER_IDS
            .into_iter()
            .flat_map(|player| BOTH_ROWS.map(|row| slots_of(player, row)).concat())
            .filter(|slot| is_locked(state, *slot))
            .count();
        (held, locked)
    }

    #[test]
    fn r9983009_every_permanent_in_a_locked_zone_falls_and_the_zones_open() {
        assert_eq!(foreclosed(false), ([1, 1], 0));
    }

    #[test]
    fn radiant_spares_your_own() {
        assert_eq!(foreclosed(true), ([4, 1], 0));
    }
}
