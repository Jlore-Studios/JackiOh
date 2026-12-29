//! SPEC §8.18 BG #83 The Kraken (R9249052, R9249053, R42, R9965000).
//! VG #149 let off its chain: what it kills it takes in, `times` of them.

use jackioh_engine::prelude::*;

use crate::battlegrounds_lasting::{first_times, first_times_preview, gain_for_good, is_my_kill};

pub const ID: &str = "battlegrounds-083";

fn on_a_kill() -> TriggerDef {
    TriggerDef::new("the-kraken", &[GameEventType::Destroyed], |ctx, event| {
        let GameEvent::Destroyed {
            attack, max_health, ..
        } = event
        else {
            return Vec::new();
        };
        if !is_my_kill(ctx, event) {
            return Vec::new();
        }
        let meal = gain_for_good(ctx, (*attack).max(0), *max_health);
        first_times(ctx, param(&*ctx, "times"), meal)
    })
}

pub fn script() -> CardScripts {
    let base = Script {
        triggers: vec![on_a_kill()],
        preview: Some(first_times_preview("this destroys a Unit each combat", 1)),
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

    /// What it has gained after it killed a 3/4, a 1/2 and a 5/6.
    fn swallowed(radiant: bool) -> (i32, i32) {
        let mut s = fight(
            json!([card_spec(ID, radiant)]),
            json!(["stand-in (1) 3/4", "stand-in (1) 1/2", "stand-in (1) 5/6"]),
        );
        let me = s.unit_at(P1, 1).id;
        for lane in 1..=3 {
            strike(&mut s, P1, 1, lane);
        }
        assert!(units_of(&s, P2).is_empty());
        let own = s.unit_at(P1, 1).buffs;
        let [kept] = lasting(&s) else { panic!("{:?}", lasting(&s)) };
        assert_eq!((kept.player, &kept.to), (P1, &LastingTo::Unit { instance_id: me }));
        assert_eq!((kept.gained.attack, kept.gained.health), (own.attack, own.health));
        (own.attack, own.health)
    }

    #[test]
    fn base_the_first_unit_it_destroys_gives_it_its_stats_for_good() {
        assert_eq!(swallowed(false), (3, 4));
    }

    #[test]
    fn radiant_the_first_2_do() {
        assert_eq!(swallowed(true), (4, 6));
    }
}
