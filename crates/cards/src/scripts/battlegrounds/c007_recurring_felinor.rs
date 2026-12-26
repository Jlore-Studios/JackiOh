//! SPEC §8.18 BG #7 Recurring Felinor (R9249052, R9249053, R68, R64, R129, R2657001).
//! C #47's graveyard trigger, resummoning where it returned to hand: a combat plays no hand. Every Trap of its
//! owner's that reveals brings it back, a Field Trap's later firings left out (R2657001); with no zone it stays.

use jackioh_engine::prelude::*;

pub const ID: &str = "battlegrounds-007";

fn recur() -> TriggerDef {
    TriggerDef::new("recurring-felinor", &[GameEventType::TrapFired], |ctx, event| match event {
        GameEvent::TrapFired { controller, again, .. }
            if *controller == ctx.controller && *again != Some(true) =>
        {
            vec![summon(json_as(json!({ "instance": { "of": "self" } })))]
        }
        _ => Vec::new(),
    })
}

pub fn script() -> CardScripts {
    let base = Script {
        graveyard_triggers: vec![recur()],
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const VANILLA: &str = "core-008";

    /// It lies in p1's graveyard as p2 springs `owner`'s only Trap; whether it stands again.
    fn returned(radiant: bool, trapped: bool) -> Option<bool> {
        let backrow = if trapped { json!([{ "def": SHEEPISH, "faceUp": false }]) } else { json!([]) };
        let mut s = scenario(json!({
            "p1": { "backrow": backrow, "graveyard": [card_spec(ID, radiant)], "library": crate::filler(4) },
            "p2": { "hand": [VANILLA, FILLER], "library": crate::filler(4) },
            "active": "p2",
        }));
        s.play(VANILLA, json!({}));
        units_of(&s, P1).into_iter().find(|unit| unit.def_id == ID).map(|unit| unit.radiant)
    }

    #[test]
    fn base_a_trap_of_yours_that_reveals_resummons_it() {
        assert_eq!(returned(false, true), Some(false));
    }

    #[test]
    fn radiant_returns_radiant() {
        assert_eq!(returned(true, true), Some(true));
    }

    #[test]
    fn with_no_trap_it_stays() {
        assert_eq!(returned(false, false), None);
    }
}
