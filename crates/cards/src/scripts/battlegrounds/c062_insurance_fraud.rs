//! SPEC §8.18 BG #62 Insurance Fraud (R9249052, R9254003, R61).
//! A card new to the mode. The combat only shows it, as its last Unit dies: its entry's rule pays the gold once
//! the combat is lost.

use jackioh_engine::prelude::*;

use crate::battlegrounds_traps::my_last_unit_died;

pub const ID: &str = "battlegrounds-062";

fn insurance_fraud() -> TriggerDef {
    TriggerDef::new("insurance-fraud", &[GameEventType::Destroyed], |_ctx, _event| Vec::new())
        .with_when(my_last_unit_died)
}

pub fn script() -> CardScripts {
    let base = Script {
        triggers: vec![insurance_fraud()],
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

    fn springs_with(radiant: bool, mine: &[&str]) -> usize {
        let mut s = staged(ID, radiant, mine, &["stand-in (1) 9/9"]);
        strike(&mut s, 1, 1);
        springs(&s)
    }

    #[test]
    fn base_reveals_as_the_last_unit_dies_and_no_sooner() {
        assert_eq!(springs_with(false, &[PREY]), 1);
        assert_eq!(springs_with(false, &[PREY, WALL]), 0);
    }

    #[test]
    fn radiant_does_the_same() {
        assert_eq!(springs_with(true, &[PREY]), 1);
    }
}
