//! SPEC §8.18 BG #19 Midrange Menace (R9249052, R9249053, R9249004, R7619000).
//! S+ #27's reading of "falls below half": its own `damage`, once the hit has landed and left it alive, at under
//! half of its max Health. It counts its heals in its memory, up to the declared `times` a stay.

use crate::live_counts::{of_goal, on_field};
use jackioh_engine::prelude::*;

pub const ID: &str = "battlegrounds-019";

const HEALS: &str = "heals";

fn fell_below_half(ctx: &EffectContext<'_>) -> bool {
    ctx.live_self().is_some_and(|me| {
        let view = unit_view(ctx.state, me);
        acts_on_field(ctx.state, me)
            && me.marked_destroyed != Some(true)
            && view.health > 0
            && view.health * 2 < view.max_health
    })
}

fn heal_below_half() -> TriggerDef {
    TriggerDef::new("menaceBelowHalf", &[GameEventType::Damage], |ctx, event| {
        let hit = matches!(event, GameEvent::Damage { target_id, .. }
            if ctx.self_.as_ref().is_some_and(|me| me.id == *target_id));
        let healed = recalled(ctx, HEALS).and_then(|n| n.as_i64()).unwrap_or(0);
        if !hit || healed >= i64::from(param(&*ctx, "times")) || !fell_below_half(ctx) {
            return vec![];
        }
        vec![
            remember(RememberArgs {
                key: HEALS.to_string(),
                value: json!(healed + 1),
            }),
            heal(json_as(json!({ "target": { "of": "self" }, "toFull": true }))),
        ]
    })
}

pub fn script() -> CardScripts {
    let base = Script {
        triggers: vec![heal_below_half()],
        preview: Some(on_field(|ctx| {
            let healed = ctx.self_.memory.get(HEALS).and_then(|n| n.as_i64()).unwrap_or(0);
            [of_goal("heal it to full", healed as i32, param(ctx, "times"))]
        })),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    /// Its Health after each of p1's three attacks into it.
    fn hits(radiant: bool, attack: i32) -> Vec<i32> {
        let foe = format!("stand-in (1) {attack}/90");
        let mut s = scenario(json!({
            "p1": { "field": [foe, foe, foe], "library": crate::filler(4) },
            "p2": { "field": [card_spec(ID, radiant)], "library": crate::filler(4) },
        }));
        let me = s.unit_at(P2, 1);
        let mut left = Vec::new();
        for lane in 1..=3 {
            s.attack(s.unit_at(P1, lane), &me);
            left.push(s.stats(&me).health);
        }
        let (healed, spent) = if radiant { (2, "2/2") } else { (1, "1/1") };
        let shown = ("heal it to full".to_string(), healed, Some(spent.to_string()));
        if !units_of(&s, P2).is_empty() {
            assert_eq!(crate::preview_seen(&s, P2, &me.id), [shown]);
        }
        left
    }

    #[test]
    fn base_heals_the_first_time_only() {
        assert_eq!(hits(false, 2), [3, 5, 3], "3 of 5 is no less than half");
        assert_eq!(hits(false, 3)[..1], [5]);
    }

    #[test]
    fn radiant_heals_the_first_2_times() {
        assert_eq!(hits(true, 6), [10, 10, 4]);
    }
}
