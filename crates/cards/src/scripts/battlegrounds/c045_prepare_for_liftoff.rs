//! SPEC §8.18 BG #45 Prepare For Liftoff (R9249052, R9249053, R9253000).
//! In a skirmish a dead Starship Piece waits off the board and no `starshipFused` is told, so it answers the
//! death itself; the launch comes with the next step and is that side's only one.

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

fn liftoff() -> TriggerDef {
    TriggerDef::new(
        "prepare-for-liftoff",
        &[GameEventType::Destroyed],
        |_ctx, _event| vec![launch_waiting_starship()],
    )
    .with_when(piece_died)
}

pub fn script() -> CardScripts {
    let base = Script {
        triggers: vec![liftoff()],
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

    const PIECE: &str = "stinkyscapeplusplus-028";

    /// Whether p1's ship launches with a Unit still standing, after its Unit in lane 1 dies.
    fn launches(radiant: bool, dies: &str) -> bool {
        let mut s = staged(ID, radiant, &[dies, WALL], &["stand-in (1) 90/90"]);
        s.state_mut().skirmish = Some(Skirmish::default());
        strike(&mut s, 1, 1);
        assert_eq!(springs(&s), usize::from(dies == PIECE));
        let mut state = s.state().clone();
        launch_waiting(&mut state, P1) && launched_starship_of(&state, P1).is_some()
    }

    #[test]
    fn base_a_dead_piece_launches_the_ship_while_a_unit_stands() {
        assert!(launches(false, PIECE));
    }

    #[test]
    fn radiant_does_the_same() {
        assert!(launches(true, PIECE));
    }

    #[test]
    fn another_units_death_leaves_it_set() {
        assert!(!launches(false, PREY));
    }
}
