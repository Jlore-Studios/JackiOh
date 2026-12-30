//! SPEC §8.18 BG #75 Make-a-Wish Felinor (R9249052, R9249053, R9965000).
//! VG #83 whose wish is for the others, and for its own next combats.

use jackioh_engine::prelude::*;

use crate::battlegrounds_lasting::{Kin, for_good};

pub const ID: &str = "battlegrounds-075";

pub fn script() -> CardScripts {
    let base = Script {
        death: Some(hook(|ctx| {
            let (attack, health) = (param(&*ctx, "attack"), param(&*ctx, "health"));
            for_good(ctx, Kin::Felinor, attack, health)
        })),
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

    fn wished(radiant: bool) -> (Vec<(i32, i32)>, (i32, i32)) {
        let mut s = fight(json!([card_spec(ID, radiant), FELINOR, HUMAN]), json!(["stand-in (1) 9/90"]));
        strike(&mut s, P2, 1, 1);
        (gained(&s), kept(&s, "Felinor"))
    }

    #[test]
    fn base_its_death_gives_your_felinors_2_1_for_good() {
        assert_eq!(wished(false), (vec![(2, 1), (0, 0)], (2, 1)));
    }

    #[test]
    fn radiant_gives_them_4_2() {
        assert_eq!(wished(true), (vec![(4, 2), (0, 0)], (4, 2)));
    }
}
