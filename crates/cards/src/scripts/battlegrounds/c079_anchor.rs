//! SPEC §8.18 BG #79 Anchor (R9249052, R9249053, R9253000, R9965002).
//! S++ #34 that attacks, and grows the ship its Pieces become.

use jackioh_engine::prelude::*;

use crate::battlegrounds_lasting::{my_piece_died};

pub const ID: &str = "battlegrounds-079";

fn on_a_piece() -> TriggerDef {
    TriggerDef::new("anchor", &[GameEventType::Destroyed], |ctx, event| {
        if !my_piece_died(ctx, event) {
            return Vec::new();
        }
        let gain = param(&*ctx, "buff");
        vec![grow_starship(AttackHealth {
            attack: gain,
            health: gain,
        })]
    })
}

pub fn script() -> CardScripts {
    let base = Script {
        triggers: vec![on_a_piece()],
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

    use jackioh_engine::effects::LastingTo;

    const PADDING: &str = "stinkyscapeplusplus-028"; // More Padding: a Starship Piece

    /// What p1's Starship has gained once the Unit on `lane` died.
    fn grown(radiant: bool, lane: i32, beside: Value) -> i32 {
        let mut s = fight(json!([card_spec(ID, radiant), beside]), json!(["stand-in (1) 90/90"]));
        strike(&mut s, P2, 1, lane);
        let ship = s.state().skirmish.as_ref().expect("a skirmish").starships.p1.gained;
        assert_eq!(ship.attack, ship.health);
        match lasting(&s) {
            [] => assert_eq!(ship.attack, 0),
            [one] => assert_eq!((one.player, &one.to, one.gained), (P1, &LastingTo::Starship, ship)),
            more => panic!("{more:?}"),
        }
        ship.attack
    }

    #[test]
    fn base_a_piece_that_dies_gives_your_starship_1_1_for_good() {
        assert_eq!(grown(false, 2, json!(PADDING)), 1);
        assert_eq!(grown(false, 1, json!(PADDING)), 0, "its own finds it gone");
        assert_eq!(grown(false, 2, json!("stand-in (1) 0/1 Starship Piece")), 1);
    }

    #[test]
    fn radiant_gives_it_2_2() {
        assert_eq!(grown(true, 2, json!(PADDING)), 2);
    }

    #[test]
    fn a_unit_that_is_no_piece_gives_nothing() {
        assert_eq!(grown(false, 2, json!(HUMAN)), 0);
    }
}
