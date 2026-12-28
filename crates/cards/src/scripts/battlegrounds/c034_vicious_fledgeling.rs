//! SPEC §8.18 BG #34 Vicious Fledgeling (R9249052, R9249053, R42, R21).
//! FvH #111 fed by kills, there being no hero to hit: `keywords` of R21's combat keywords it lacks, by the seed.

use jackioh_engine::prelude::*;

pub const ID: &str = "battlegrounds-034";

fn on_kill() -> TriggerDef {
    TriggerDef::new("fledgeling-kill", &[GameEventType::Destroyed], |ctx, event| {
        let mine = match (event, ctx.self_.as_ref()) {
            (GameEvent::Destroyed { killer_id: Some(killer), .. }, Some(me)) => *killer == me.id,
            _ => false,
        };
        if !mine {
            return Vec::new();
        }
        vec![grant_random_keywords(GrantRandomKeywordsArgs {
            target: TargetSpec::SelfCard,
            count: Some(param(&*ctx, "keywords")),
        })]
    })
}

pub fn script() -> CardScripts {
    let base = Script {
        triggers: vec![on_kill()],
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    fn learned(radiant: bool) -> usize {
        let mut s = scenario(json!({
            "p1": { "field": [card_spec(ID, radiant)], "library": crate::filler(4) },
            "p2": { "field": ["stand-in (1) 0/1"], "library": crate::filler(4) },
        }));
        let (me, prey) = (s.unit_at(P1, 1).id, s.unit_at(P2, 1).id);
        s.attack(me.as_str(), prey.as_str());
        assert_no_prompt(&s);
        s.unit_at(P1, 1).granted_keywords.len()
    }

    #[test]
    fn base_a_kill_teaches_it_a_keyword() {
        assert_eq!(learned(false), 1);
    }

    #[test]
    fn radiant_a_kill_teaches_it_two() {
        assert_eq!(learned(true), 2);
    }
}
