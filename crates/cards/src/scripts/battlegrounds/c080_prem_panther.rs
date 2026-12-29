//! SPEC §8.18 BG #80 Prem Panther (R9249052, R9249053, R42, R9965000).
//! Core #32 whose kills feed the pack, not the hand.

use jackioh_engine::prelude::*;

use crate::battlegrounds_lasting::{Kin, for_good, is_my_kill};

pub const ID: &str = "battlegrounds-080";

fn on_a_kill() -> TriggerDef {
    TriggerDef::new("prem-panther", &[GameEventType::Destroyed], |ctx, event| {
        if !is_my_kill(ctx, event) {
            return Vec::new();
        }
        let (attack, health) = (param(&*ctx, "attack"), param(&*ctx, "health"));
        for_good(ctx, Kin::Beast, attack, health)
    })
}

pub fn script() -> CardScripts {
    let base = Script {
        triggers: vec![on_a_kill()],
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

    /// What p1 has gained once the Unit on `lane` killed one, and keeps.
    fn hunted(radiant: bool, lane: i32) -> (Vec<(i32, i32)>, (i32, i32)) {
        let mut s = fight(json!([card_spec(ID, radiant), BEAST, HUMAN]), json!(["stand-in (1) 0/1"]));
        strike(&mut s, P1, lane, 1);
        (gained(&s), kept(&s, "Beast"))
    }

    #[test]
    fn base_its_kill_gives_your_beasts_2_1_for_good() {
        assert_eq!(hunted(false, 1), (vec![(2, 1), (2, 1), (0, 0)], (2, 1)));
    }

    #[test]
    fn radiant_gives_them_4_2() {
        assert_eq!(hunted(true, 1), (vec![(4, 2), (4, 2), (0, 0)], (4, 2)));
    }

    #[test]
    fn another_beasts_kill_gives_nothing() {
        assert_eq!(hunted(false, 2), (vec![(0, 0); 3], (0, 0)));
    }
}
