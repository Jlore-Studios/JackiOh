//! SPEC §8.18 BG #98 Normalization Module (R9249052, R9249053, R1852003, R9966007).
//! S+ #19 as a piece's "When launched". What an enemy Unit gained is its Buffs above 0, never a Starship's. A Buff back
//! takes them and leaves at least 1 Health, as Vanilla does (R781003).

use jackioh_engine::prelude::*;

use crate::battlegrounds_traps::{enemy_units, instance, strongest};

pub const ID: &str = "battlegrounds-098";

fn undone(state: &GameState, id: &str) -> Option<Effect> {
    let unit = find_instance(state, id)?;
    let spare = (unit_view(state, unit).health - 1).max(0);
    let (attack, health) = (unit.buffs.attack.max(0), unit.buffs.health.max(0).min(spare));
    let args = json!({ "target": instance(id), "attack": -attack, "health": -health });
    Some(buff(json_as(args)))
}

pub fn script() -> CardScripts {
    let base = Script {
        triggers: vec![when_launched("normalization-module", |ctx, _event| {
            let units = enemy_units(ctx).into_iter();
            let enemies: Vec<String> = units
                .filter(|id| find_instance(&*ctx.state, id).is_some_and(|unit| !is_launched_starship(unit)))
                .collect();
            let enemies = ctx.rng.shuffle(&enemies);
            let n = param(&*ctx, "units");
            strongest(&*ctx.state, enemies, n)
                .iter()
                .filter_map(|id| undone(&*ctx.state, id))
                .collect()
        })],
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::battlegrounds_traps::stage::*;
    use crate::testing::*;
    use jackioh_engine::skirmish::{Skirmish, launch_waiting};
    use jackioh_engine::state::StarshipPieceRecord;

    /// p2's Units once p1's Starship of this piece alone has launched. Each has gained +20/+20 and has 4 damage.
    fn left(radiant: bool) -> Vec<(i32, i32)> {
        let mut s = scenario(json!({
            "p1": { "field": [] },
            "p2": { "field": ["stand-in (1) 5/9", "stand-in (1) 7/3", "stand-in (1) 6/9"] },
        }));
        for unit in units_of(&s, P2) {
            let card = s.card_mut(&unit.id);
            card.buffs = AttackHealth { attack: 20, health: 20 };
            card.damage = 4;
        }
        let mut skirmish = Skirmish::default();
        skirmish.starships.p1.ready = true;
        skirmish.starships.p1.pieces = vec![StarshipPieceRecord {
            def_id: ID.into(),
            radiant: radiant.then_some(true),
            ..StarshipPieceRecord::default()
        }];
        s.state_mut().skirmish = Some(skirmish);
        assert!(launch_waiting(s.state_mut(), P1));
        stats(&s, P2)
    }

    #[test]
    fn r9966007_base_the_strongest_is_back_at_its_own_stats_and_alive() {
        assert_eq!(left(false), [(25, 25), (7, 1), (26, 25)]);
    }

    #[test]
    fn radiant_takes_the_2_strongest() {
        assert_eq!(left(true), [(25, 25), (7, 1), (6, 5)]);
    }
}
