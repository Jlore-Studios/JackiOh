//! SPEC §8.18 BG #76 Big Felinor (R9249052, R9249053, R9965000).
//! Core #43 that feeds the pack on its own: a Token's death counts too.

use jackioh_engine::prelude::*;

use crate::battlegrounds_lasting::{Kin, first_times, first_times_preview, for_good};

pub const ID: &str = "battlegrounds-076";

fn on_a_death() -> TriggerDef {
    TriggerDef::new("big-felinor", &[GameEventType::Destroyed], |ctx, event| {
        let GameEvent::Destroyed {
            instance_id,
            def_id,
            controller,
            ..
        } = event
        else {
            return Vec::new();
        };
        let felinor = find_instance(ctx.state, instance_id).map_or_else(
            || def_of(Some(&*ctx.state), def_id).tags.contains(&Tag::Felinor),
            |dead| tags_of(ctx.state, dead).contains(&Tag::Felinor),
        );
        if *controller != ctx.controller || !felinor {
            return Vec::new();
        }
        let gain = param(&*ctx, "buff");
        first_times(ctx, param(&*ctx, "times"), for_good(ctx, Kin::Felinor, gain, gain))
    })
}

pub fn script() -> CardScripts {
    let base = Script {
        triggers: vec![on_a_death()],
        preview: Some(first_times_preview("one of your Felinors dies each combat", 3)),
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

    /// What it has gained, and p1 keeps, after `deaths` of the Units beside it died.
    fn fed(radiant: bool, dies: &str, deaths: i32) -> ((i32, i32), (i32, i32)) {
        let mut s = fight(
            json!([card_spec(ID, radiant), dies, dies, dies, dies]),
            json!(["stand-in (1) 30/90"]),
        );
        for lane in 2..2 + deaths {
            strike(&mut s, P2, 1, lane);
        }
        (gained(&s)[0], kept(&s, "Felinor"))
    }

    #[test]
    fn base_the_first_3_felinors_that_die_give_1_1_each() {
        assert_eq!(fed(false, FELINOR, 1), ((1, 1), (1, 1)));
        assert_eq!(fed(false, FELINOR, 4), ((3, 3), (3, 3)));
    }

    #[test]
    fn radiant_the_first_6_do() {
        assert_eq!(fed(true, FELINOR, 4), ((4, 4), (4, 4)));
    }

    #[test]
    fn a_humans_death_gives_nothing() {
        assert_eq!(fed(false, HUMAN, 1), ((0, 0), (0, 0)));
    }
}
