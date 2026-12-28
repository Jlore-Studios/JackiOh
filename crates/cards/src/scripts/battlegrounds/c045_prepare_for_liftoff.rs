//! SPEC §8.18 BG #45 Prepare For Liftoff (R9249052, R9249053, R9253000, R9264003).
//! In a skirmish a dead Starship Piece waits off the board and no `starshipFused` is told, so it answers the
//! death itself; the launch comes with the next step, a copy's, and the pieces wait on for the side's own.

use jackioh_engine::prelude::*;

use crate::battlegrounds_traps::mine_died;
use jackioh_engine::skirmish::starship_waits;

pub const ID: &str = "battlegrounds-045";

fn piece_died(ctx: &mut EffectContext<'_>, event: &GameEvent) -> bool {
    let GameEvent::Destroyed { def_id, radiant, .. } = event else {
        return false;
    };
    let def = def_of(Some(&*ctx.state), def_id);
    let face = if *radiant == Some(true) {
        &def.radiant
    } else {
        &def.base
    };
    let piece = face
        .keywords
        .iter()
        .any(|keyword| keyword.kind() == KeywordKind::StarshipPiece);
    piece && mine_died(ctx, event) && starship_waits(ctx.state, ctx.controller)
}

fn liftoff(burns: bool) -> TriggerDef {
    TriggerDef::new(
        "prepare-for-liftoff",
        &[GameEventType::Destroyed],
        move |ctx, _event| {
            let launch = std::iter::once(launch_waiting_starship());
            let burn = burns.then(|| {
                damage_all(json_as(
                    json!({ "amount": param(&*ctx, "damage"), "side": "enemy", "heroes": false }),
                ))
            });
            launch.chain(burn).collect()
        },
    )
    .with_when(piece_died)
}

pub fn script() -> CardScripts {
    let face = |radiant| Script {
        triggers: vec![liftoff(radiant)],
        ..Script::default()
    };
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::battlegrounds_traps::stage::*;
    use crate::testing::*;
    use jackioh_engine::skirmish::{Skirmish, launch_waiting};

    /// A 3/3: it hits back for 3 as it dies.
    const PIECE: &str = "stinkyscapeplusplus-028";

    /// Whether p1's ship launches with a Unit still standing, after its Unit in lane 1 dies, and p2's Unit then.
    fn launches(radiant: bool, dies: &str) -> (bool, Vec<(i32, i32)>) {
        let mut s = staged(ID, radiant, &[dies, WALL], &["stand-in (1) 90/90"]);
        s.state_mut().skirmish = Some(Skirmish::default());
        strike(&mut s, 1, 1);
        assert_eq!(springs(&s), usize::from(dies == PIECE));
        let mut state = s.state().clone();
        let launched = launch_waiting(&mut state, P1) && launched_starship_of(&state, P1).is_some();
        (launched, stats(&s, P2))
    }

    #[test]
    fn r9264003_base_a_dead_piece_launches_a_copy_of_the_ship_while_a_unit_stands() {
        assert_eq!(launches(false, PIECE), (true, vec![(90, 87)]));
    }

    #[test]
    fn radiant_deals_3_to_every_enemy_too() {
        assert_eq!(launches(true, PIECE), (true, vec![(90, 84)]));
    }

    #[test]
    fn another_units_death_leaves_it_set() {
        assert_eq!(launches(true, PREY), (false, vec![(90, 90)]));
    }
}
