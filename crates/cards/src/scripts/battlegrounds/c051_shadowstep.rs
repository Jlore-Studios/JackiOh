//! SPEC §8.18 BG #51 Shadowstep (R9249052, R9249053, R9254003, R61).
//! The combat only shows it: its entry's rules add the copies once the combat is over.

use jackioh_engine::prelude::*;

use crate::battlegrounds_traps::my_card_died;

pub const ID: &str = "battlegrounds-051";

fn shadowstep() -> TriggerDef {
    TriggerDef::new("shadowstep", &[GameEventType::Destroyed], |_ctx, _event| {
        Vec::new()
    })
    .with_when(|ctx, event| my_card_died(ctx, event).is_some())
}

pub fn script() -> CardScripts {
    let base = Script {
        triggers: vec![shadowstep()],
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

    fn springs_for(radiant: bool, mine: &str) -> usize {
        let mut s = staged(ID, radiant, &[mine, WALL], &["stand-in (1) 9/9"]);
        strike(&mut s, 1, 1);
        assert_eq!(s.hand(P1).len(), 0, "the shop pays it");
        springs(&s)
    }

    #[test]
    fn r9254003_base_reveals_when_a_friendly_card_dies_and_not_for_a_token() {
        assert_eq!([PREY, RUSH_TOKEN].map(|mine| springs_for(false, mine)), [1, 0]);
    }

    #[test]
    fn radiant_does_the_same() {
        assert_eq!([PREY, RUSH_TOKEN].map(|mine| springs_for(true, mine)), [1, 0]);
    }
}
