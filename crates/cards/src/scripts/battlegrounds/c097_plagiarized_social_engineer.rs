//! SPEC §8.18 BG #97 Plagiarized: Social Engineer (R9249052, R9249053, R9249020, R4590003, R9966008).
//! FvH #181 as combat starts. The mark goes with it, so it does not swap back in the other side's start.

use jackioh_engine::combat::stands_across;
use jackioh_engine::effects::swap_control;
use jackioh_engine::prelude::*;

use crate::battlegrounds_traps::{enemy_units, strongest};
use crate::first_time::first_time;

pub const ID: &str = "battlegrounds-097";

/// R9966008: the enemy Unit in this one's lane, of two the one in front.
fn across(ctx: &EffectContext<'_>) -> Option<String> {
    let me = ctx.live_self()?;
    let enemies = active_units_of(&*ctx.state, opponent_of(ctx.controller));
    let mut facing: Vec<&CardInstance> = enemies
        .into_iter()
        .filter(|unit| stands_across(&*ctx.state, me, unit))
        .collect();
    facing.sort_by_key(|unit| slot_of(&*ctx.state, unit).map(|slot| slot.row != Row::Units));
    facing.first().map(|unit| unit.id.clone())
}

fn swap(ctx: &EffectContext<'_>, with: Option<String>) -> Vec<Effect> {
    let Some(id) = with else {
        return Vec::new();
    };
    first_time(ctx, vec![swap_control(json_as(json!({ "instanceId": id })))])
}

pub fn script() -> CardScripts {
    let base = Script {
        start_of_turn: Some(hook(|ctx| {
            let with = across(ctx);
            swap(ctx, with)
        })),
        ..Script::default()
    };
    let radiant = Script {
        start_of_turn: Some(hook(|ctx| {
            let enemies = enemy_units(ctx);
            let enemies = ctx.rng.shuffle(&enemies);
            let with = strongest(&*ctx.state, enemies, 1).pop();
            swap(ctx, with)
        })),
        ..Script::default()
    };
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::battlegrounds_traps::stage::*;
    use crate::testing::*;

    fn started(radiant: bool, theirs: Value) -> Vec<[Vec<(i32, i32)>; 2]> {
        let mut s = scenario(json!({
            "active": "p2",
            "p1": { "field": [WALL, card_spec(ID, radiant)], "library": crate::filler(6) },
            "p2": { "field": theirs, "library": crate::filler(6) },
        }));
        (0..2)
            .map(|_| {
                s.end_turn();
                [stats(&s, P1), stats(&s, P2)]
            })
            .collect()
    }

    #[test]
    fn base_it_swaps_with_the_unit_across_once() {
        let foes = json!(["stand-in (1) 90/9", "stand-in (1) 30/8"]);
        let swapped = [vec![(0, 40), (30, 8)], vec![(90, 9), (4, 6)]];
        assert_eq!(started(false, foes), [swapped.clone(), swapped]);
    }

    #[test]
    fn radiant_it_swaps_with_the_most_attack() {
        let foes = json!(["stand-in (1) 90/9", "stand-in (1) 30/8"]);
        let swapped = [vec![(0, 40), (90, 9)], vec![(8, 12), (30, 8)]];
        assert_eq!(started(true, foes), [swapped.clone(), swapped]);
    }

    #[test]
    fn with_nobody_across_it_stays() {
        let alone = json!(["stand-in (1) 90/9"]);
        assert_eq!(started(false, alone)[1], [vec![(0, 40), (4, 6)], vec![(90, 9)]]);
    }

    #[test]
    fn r9966008_the_other_sides_engineer_does_not_swap_them_back() {
        let first = started(false, json!([WALL, ID, "stand-in (1) 7/7"]));
        assert_eq!(first[0], first[1]);
    }
}
