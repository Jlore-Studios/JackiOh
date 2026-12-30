//! SPEC §8.18 BG #90 Anime Armor (R9249052, R9249053, R9966003, R125).
//! C+ #11's cap (§4.4 step 3) on itself alone, for its first `hits` hits: one a Divine Shield
//! stops is none. R78 clears the count, so Reborn starts it over.

use jackioh_engine::prelude::*;

use crate::live_counts::{of_goal, on_field};

pub const ID: &str = "battlegrounds-090";

const TAKEN: &str = "hitsTaken";

fn counted(memory: Option<&Value>) -> i32 {
    memory.and_then(Value::as_i64).unwrap_or(0) as i32
}

fn hits_me(ctx: &EffectContext<'_>, event: &GameEvent) -> bool {
    let GameEvent::Damage { target_id, amount, .. } = event else {
        return false;
    };
    *amount > 0 && ctx.self_.as_ref().is_some_and(|me| me.id == *target_id)
}

pub fn script() -> CardScripts {
    let base = Script {
        hero_guard: Some(read_hook(|args| {
            if counted(args.self_.memory.get(TAKEN)) >= param(&args, "hits") {
                return Vec::new();
            }
            vec![HeroGuard {
                cap: Some(param(&args, "cap")),
                self_only: Some(true),
                ..HeroGuard::default()
            }]
        })),
        triggers: vec![
            TriggerDef::new("anime-armor", &[GameEventType::Damage], |ctx, event| {
                if !hits_me(ctx, event) {
                    return Vec::new();
                }
                let taken = counted(recalled(ctx, TAKEN).as_ref()) + 1;
                vec![remember(RememberArgs {
                    key: TAKEN.to_string(),
                    value: json!(taken),
                })]
            })
            .with_when(|ctx, event| hits_me(ctx, event)),
        ],
        preview: Some(on_field(|ctx| {
            let hits = param(ctx, "hits");
            [of_goal("hits on this", counted(ctx.self_.memory.get(TAKEN)).min(hits), hits)]
        })),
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

    fn after(radiant: bool, attackers: &[&str]) -> Vec<i32> {
        let mut s = scenario(json!({
            "active": "p2",
            "p1": { "field": [card_spec(ID, radiant), WALL], "library": crate::filler(4) },
            "p2": { "field": attackers, "library": crate::filler(4) },
        }));
        (1..=attackers.len() as i32)
            .map(|lane| {
                strike(&mut s, lane, 1);
                units_of(&s, P1).first().map_or(0, |unit| unit.damage)
            })
            .collect()
    }

    const GIANT: &str = "stand-in (1) 40/90";

    #[test]
    fn base_the_first_2_hits_deal_1() {
        assert_eq!(after(false, &[GIANT, GIANT]), [1, 2]);
        // R8855000: it shows the hits it has counted.
        let mut s = scenario(json!({
            "active": "p2",
            "p1": { "field": [ID], "library": crate::filler(4) },
            "p2": { "field": [GIANT], "library": crate::filler(4) },
        }));
        strike(&mut s, 1, 1);
        let me = units_of(&s, P1)[0].id.clone();
        let shown = ("hits on this".to_string(), 1, Some("1/2".to_string()));
        assert_eq!(crate::preview_seen(&s, P1, &me), [shown]);
        let mut s = scenario(json!({
            "active": "p2",
            "p1": { "field": [ID], "library": crate::filler(4) },
            "p2": { "field": [GIANT, GIANT, GIANT], "library": crate::filler(4) },
        }));
        for lane in 1..=3 {
            strike(&mut s, lane, 1);
        }
        assert!(units_of(&s, P1).is_empty());
    }

    #[test]
    fn radiant_the_first_4_hits_deal_1() {
        let foes = [GIANT, GIANT, GIANT, GIANT];
        assert_eq!(after(true, &foes), [1, 2, 3, 4]);
    }

    #[test]
    fn r9966003_it_guards_itself_alone() {
        let mut s = scenario(json!({
            "active": "p2",
            "p1": { "field": [ID, WALL], "library": crate::filler(4) },
            "p2": { "field": ["stand-in (1) 9/90"], "library": crate::filler(4) },
        }));
        strike(&mut s, 1, 2);
        assert_eq!(hurt(&s, P1), [0, 9]);
    }
}
