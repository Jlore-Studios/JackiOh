//! SPEC §8.18 BG #43 Keel Layer (R9249052, R9253000).
//! A card new to the mode, all of it the flag a skirmish reads as a piece is set aside.

use jackioh_engine::prelude::*;

pub const ID: &str = "battlegrounds-043";

fn keeps(times: i32) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            keeps_piece_gains: Some(times),
            ..StaticFlags::default()
        }),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: keeps(1),
        radiant: keeps(2),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;
    use jackioh_engine::skirmish::{Skirmish, attack};

    /// What waits of a More Padding given +5/+2 that an enemy destroyed beside `unit`.
    fn aside(unit: Value) -> AttackHealth {
        aside_given(unit, 5, 2)
    }

    fn aside_given(unit: Value, attack_gained: i32, health_gained: i32) -> AttackHealth {
        let buffs = json!({ "attack": attack_gained, "health": health_gained });
        let padding = json!({ "def": "stinkyscapeplusplus-028", "buffs": buffs });
        let s = scenario(json!({
            "p1": { "field": [padding, unit] },
            "p2": { "field": ["stand-in (1) 30/90"] },
        }));
        let (piece, foe) = (s.unit_at(P1, 1).id, s.unit_at(P2, 1).id);
        let mut state = s.state().clone();
        state.skirmish = Some(Skirmish::default());
        attack(&mut state, &foe, &piece).expect("an attack");
        state.skirmish.expect("a skirmish").starships.p1.pieces[0]
            .stats
            .expect("its share")
    }

    #[test]
    fn base_keeps_a_pieces_gains() {
        // The Padding's 3/3 comes as 2/2 (R9264002).
        let stats = AttackHealth { attack: 2 + 5, health: 2 + 2 };
        assert_eq!(aside(card_spec(ID, false)), stats);
        let own = AttackHealth { attack: 2, health: 2 };
        assert_eq!(aside(json!("stand-in (1) 0/40")), own, "without it they are lost");
    }

    #[test]
    fn radiant_keeps_them_twice_over() {
        let stats = AttackHealth { attack: 2 + 10, health: 2 + 4 };
        assert_eq!(aside(card_spec(ID, true)), stats);
    }

    #[test]
    fn neither_face_keeps_what_a_piece_lost() {
        for (radiant, times) in [(false, 1), (true, 2)] {
            let keel = || card_spec(ID, radiant);
            assert_eq!(aside_given(keel(), -2, -2), AttackHealth { attack: 2, health: 2 });
            let stats = AttackHealth { attack: 2 + times * 5, health: 2 };
            assert_eq!(aside_given(keel(), 5, -2), stats);
        }
    }
}
