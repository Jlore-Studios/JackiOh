//! SPEC §8.18 BG #77 Plagiarized: Ouroboros Engine (R9249052, R9249053, R9965000, R4589004).
//! FvH #175 that comes back itself, once a combat unless it is given Reborn again.

use jackioh_engine::prelude::*;

use crate::battlegrounds_lasting::{Kin, for_good};

pub const ID: &str = "battlegrounds-077";

fn on_its_return() -> TriggerDef {
    TriggerDef::new("ouroboros-engine", &[GameEventType::Summoned], |ctx, event| {
        let back = matches!(event, GameEvent::Summoned { instance_id, .. }
            if ctx.self_.as_ref().is_some_and(|me| me.id == *instance_id))
            && ctx.live_self().is_some_and(returned_by_reborn);
        if !back {
            return Vec::new();
        }
        let (attack, health) = (param(&*ctx, "attack"), param(&*ctx, "health"));
        for_good(ctx, Kin::Plagiarized, attack, health)
    })
}

pub fn script() -> CardScripts {
    let base = Script {
        triggers: vec![on_its_return()],
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::battlegrounds_lasting::stage::*;
    use crate::testing::*;

    const PROJECT: &str = "battlegrounds-025"; // Plagiarized: Group Project

    /// What p1 has gained once the Unit on `lane` died and came back, and keeps.
    fn returned(radiant: bool, lane: i32) -> (Vec<(i32, i32)>, (i32, i32)) {
        let mine = json!([card_spec(ID, radiant), "stand-in (1) 0/1 Reborn", PROJECT]);
        let mut s = fight(mine, json!(["stand-in (1) 30/90"]));
        strike(&mut s, P2, 1, lane);
        assert_eq!(units_of(&s, P1).len(), 3);
        (gained(&s), kept(&s, "Plagiarized"))
    }

    #[test]
    fn base_its_return_gives_your_plagiarized_units_2_1_for_good() {
        assert_eq!(returned(false, 1), (vec![(2, 1), (0, 0), (2, 1)], (2, 1)));
    }

    #[test]
    fn radiant_gives_them_4_2() {
        assert_eq!(returned(true, 1), (vec![(4, 2), (0, 0), (4, 2)], (4, 2)));
    }

    #[test]
    fn another_units_return_gives_nothing() {
        assert_eq!(returned(false, 2), (vec![(0, 0); 3], (0, 0)));
    }
}
