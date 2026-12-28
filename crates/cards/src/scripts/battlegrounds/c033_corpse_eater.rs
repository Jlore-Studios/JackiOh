//! SPEC §8.18 BG #33 Corpse Eater (R9249052, R9249053, R9253003, R89).
//! C #89's idea, on the field.

use jackioh_engine::prelude::*;

use crate::battlegrounds_beasts::is_beast;

pub const ID: &str = "battlegrounds-033";

fn feed() -> TriggerDef {
    TriggerDef::new("corpse-eater", &[GameEventType::Destroyed], |ctx, event| {
        let GameEvent::Destroyed {
            instance_id,
            def_id,
            controller,
            ..
        } = event
        else {
            return Vec::new();
        };
        let me = ctx.self_.as_ref().is_some_and(|me| me.id == *instance_id);
        if me || *controller != ctx.controller || !is_beast(ctx.state, instance_id, def_id) {
            return Vec::new();
        }
        let gain = param(&*ctx, "buff");
        vec![buff(json_as(
            json!({ "target": { "of": "self" }, "attack": gain, "health": gain }),
        ))]
    })
}

pub fn script() -> CardScripts {
    let base = Script {
        triggers: vec![feed()],
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const SHEEP: &str = "core-t-sheep";
    const HUMAN: &str = "traininggrounds-001"; // Spikey Steven

    /// What it gained as `dead` died on `side`.
    fn fed(radiant: bool, side: PlayerId, dead: &str) -> (i32, i32) {
        let mut s = scenario(json!({
            "p1": { "field": [card_spec(ID, radiant), dead], "hand": [HIT_JOB], "mana": 10, "library": crate::filler(4) },
            "p2": { "field": [HUMAN, dead], "library": crate::filler(4) },
        }));
        let (me, dead) = (s.unit_at(P1, 1), s.unit_at(side, 2));
        let was = s.stats(&me);
        s.play(HIT_JOB, pick::targets(pick::instance(&dead)));
        let is = s.stats(&me);
        (is.attack - was.attack, is.max_health - was.max_health)
    }

    #[test]
    fn base_a_friendly_beasts_death_gives_2_2() {
        assert_eq!(fed(false, P1, SHEEP), (2, 2));
    }

    #[test]
    fn radiant_gives_4_4() {
        assert_eq!(fed(true, P1, SHEEP), (4, 4));
    }

    #[test]
    fn r9253003_an_enemy_beast_or_a_friendly_human_gives_nothing() {
        assert_eq!(fed(false, P2, SHEEP), (0, 0));
        assert_eq!(fed(false, P1, HUMAN), (0, 0));
    }
}
