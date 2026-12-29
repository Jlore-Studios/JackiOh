//! SPEC §8.18 BG #71 Life Mage (R9249052, R9249053, R9965000, §6.1 Divine Shield).
//! M+ #7 whose shield is the tribe's: its own counts.

use jackioh_engine::prelude::*;

use crate::battlegrounds_lasting::{Kin, first_times, first_times_preview, for_good};

pub const ID: &str = "battlegrounds-071";

fn on_a_lost_shield() -> TriggerDef {
    TriggerDef::new("life-mage", &[GameEventType::DivineShieldLost], |ctx, event| {
        let GameEvent::DivineShieldLost { instance_id } = event else {
            return Vec::new();
        };
        let ours = find_instance(ctx.state, instance_id).is_some_and(|unit| {
            unit.controller == ctx.controller && tags_of(ctx.state, unit).contains(&Tag::Human)
        });
        if !ours {
            return Vec::new();
        }
        let gain = param(&*ctx, "buff");
        first_times(ctx, 1, for_good(ctx, Kin::Human, gain, gain))
    })
}

pub fn script() -> CardScripts {
    let base = Script {
        triggers: vec![on_a_lost_shield()],
        preview: Some(first_times_preview("your Humans lose each combat", 1)),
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

    const SHIELDED: &str = "stand-in (1) 0/9 Divine Shield";
    const MAGE: &str = "meditativeplus-007"; // the original: a Human with Divine Shield

    /// What p1 has gained once p2 hit the Units on `lanes`, and keeps.
    fn hit(radiant: bool, lanes: &[i32]) -> (Vec<(i32, i32)>, (i32, i32)) {
        let foe = "stand-in (1) 1/90";
        let mine = json!([card_spec(ID, radiant), MAGE, SHIELDED, HUMAN]);
        let mut s = fight(mine, json!([foe, foe, foe]));
        for lane in lanes {
            strike(&mut s, P2, *lane, *lane);
        }
        (gained(&s), kept(&s, "Human"))
    }

    #[test]
    fn base_the_first_shield_your_humans_lose_gives_them_1_1_for_good() {
        let once = (vec![(1, 1), (1, 1), (0, 0), (1, 1)], (1, 1));
        assert_eq!(hit(false, &[2]), once);
        assert_eq!(hit(false, &[1, 2]), once, "its own counts, and the second gives nothing");
    }

    #[test]
    fn radiant_gives_them_2_2() {
        let once = (vec![(2, 2), (2, 2), (0, 0), (2, 2)], (2, 2));
        assert_eq!(hit(true, &[1]), once);
    }

    #[test]
    fn a_shield_of_no_human_lost_gives_nothing() {
        assert_eq!(hit(false, &[3]), (vec![(0, 0); 4], (0, 0)));
    }
}
