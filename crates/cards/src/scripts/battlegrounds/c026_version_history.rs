//! SPEC §8.18 BG #26 Plagiarized: Version History (R9249052, R4589004, R9965000).
//! Each friendly return by Reborn counts, its own too, and the Unit that returned gains with the rest.

use jackioh_engine::prelude::*;

use crate::battlegrounds_lasting::{Kin, for_good};

pub const ID: &str = "battlegrounds-026";

fn on_a_return() -> TriggerDef {
    TriggerDef::new("version-history", &[GameEventType::Summoned], |ctx, event| {
        let GameEvent::Summoned { instance_id, player, .. } = event else {
            return vec![];
        };
        let back = find_instance(ctx.state, instance_id).is_some_and(returned_by_reborn);
        if *player != ctx.controller || !back {
            return vec![];
        }
        let gain = param(&*ctx, "buff");
        for_good(ctx, Kin::Plagiarized, gain, gain)
    })
}

pub fn script() -> CardScripts {
    let base = Script {
        triggers: vec![on_a_return()],
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const REVENANT: &str = "stand-in (1) 1/1 Reborn";
    const DUMMY: &str = "battlegrounds-001";

    /// What each of p1's Units gained in Attack as the Unit on `lane` of `side` died.
    fn gains(radiant: bool, side: PlayerId, lane: i32) -> Vec<i32> {
        let mut s = scenario(json!({
            "p1": {
                "field": [card_spec(ID, radiant), DUMMY, REVENANT, "stand-in (1) 1/1"],
                "hand": [HIT_JOB], "mana": 10, "library": crate::filler(4),
            },
            "p2": { "field": [REVENANT], "library": crate::filler(4) },
        }));
        let attack = |s: &Scenario| -> Vec<i32> {
            units_of(s, P1).iter().map(|unit| s.stats(unit).attack).collect()
        };
        let before = attack(&s);
        let victim = s.unit_at(side, lane);
        s.play(HIT_JOB, pick::targets(pick::instance(&victim)));
        before.iter().zip(attack(&s)).map(|(was, is)| is - was).collect()
    }

    #[test]
    fn base_gives_plagiarized_units_1_as_a_friendly_unit_returns() {
        assert_eq!(gains(false, P1, 3), [1, 1, 0, 0]);
        assert_eq!(gains(false, P2, 1), [0; 4], "an enemy's return is not its");
        assert_eq!(gains(false, P1, 4), [0; 3], "a death alone is no return");
    }

    #[test]
    fn radiant_gives_them_2() {
        assert_eq!(gains(true, P1, 3), [2, 2, 0, 0]);
    }
}
