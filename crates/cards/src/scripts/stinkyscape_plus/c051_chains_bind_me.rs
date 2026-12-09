//! SPEC §8.12 S+ #51 Chains Bind Me (R1420, R3535000; R81, R3557002, R1839000, R1839001, R1181000, R174, §10.6).
//! Target: one Unit of either side (R81, R3557002; Dormant reaches no other card, R1839000).
//! `dormant_target` sleeps it `count` of its controller's turns (R1839001), and a delayed step is
//! armed for the start of their `count`th turn (R1181000), after that start's awakening (`turn.rs`:
//! Brittle, awaken, delayed effects). The step reads who controls it then: the caster's is Buffed,
//! another's Nerfed. A Unit gone by then is forgotten (R174).

use jackioh_engine::effects::{degrade, dormant_target, upgrade};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-051";

const AWAKENED: &str = "awakened";

fn chains() -> Script {
    Script {
        targets: vec![TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit"] }))],
        cry: Some(hook(|ctx| {
            let Some(Selection::Instance { instance_id }) = ctx.targets.first() else {
                return vec![];
            };
            let Some(unit) = find_instance(&*ctx.state, instance_id) else {
                return vec![];
            };
            let side = if unit.controller == ctx.controller { "self" } else { "enemy" };
            let turns = param(ctx, "count");
            vec![
                dormant_target(json_as(json!({ "target": { "of": "chosen" }, "turns": turns }))),
                delay(json_as(json!({
                    "at": { "phase": "start", "player": side },
                    "step": AWAKENED,
                    "hook": RESUME_HOOK,
                    "data": { "instanceId": instance_id },
                    "turns": turns,
                    "watch": instance_id,
                }))),
            ]
        })),
        resume: IndexMap::from([(
            AWAKENED,
            hook(|ctx| {
                let Some(id) = ctx.data.get("instanceId").and_then(Value::as_str) else {
                    return vec![];
                };
                let Some(unit) = find_instance(&*ctx.state, id) else {
                    return vec![];
                };
                if unit.controller == ctx.controller {
                    vec![upgrade(json_as(json!({ "instanceId": id, "times": param(ctx, "times") })))]
                } else {
                    vec![degrade(json_as(json!({ "instanceId": id, "times": param(ctx, "times2") })))]
                }
            }),
        )]),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    let base = chains();
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    const BODY: &str = "core-019";

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "seed": "chains-bind-me",
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "field": [BODY], "library": filler(6), "mana": 10 },
            "p2": { "hand": [FILLER], "field": [BODY], "library": filler(6) },
        }))
    }

    fn changes(events: &[GameEvent], id: &str, kind: &str) -> usize {
        events
            .iter()
            .filter(|event| event.event_type().as_str() == kind)
            .map(crate::js)
            .filter(|event| event["instanceId"] == id)
            .count()
    }

    fn slumber(s: &Scenario, id: &str) -> Option<i32> {
        jackioh_engine::slumber::slumber_turns_of(s.card(id))
    }

    #[test]
    fn r3557002_it_sleeps_two_turns_then_awakens_and_a_friendly_unit_is_buffed_twice() {
        crate::register_all();
        let mut s = board(false);
        let own = s.unit_at(P1, 1).id;
        s.play(ID, pick::targets(pick::id(&own)));
        assert_eq!(slumber(&s, &own), Some(2));
        s.end_turn();
        assert_eq!(slumber(&s, &own), Some(2), "the opponent's turn does not count");
        s.end_turn();
        assert_eq!(slumber(&s, &own), Some(1), "its controller's first turn");
        assert_eq!(changes(s.events(), &own, "upgraded"), 0);
        s.end_turn();
        s.end_turn();
        assert_eq!(slumber(&s, &own), None);
        assert_eq!(changes(s.last_events(), &own, "upgraded"), 2);
        let kinds: Vec<&str> = s.last_events().iter().map(|event| event.event_type().as_str()).collect();
        let awakened = kinds.iter().position(|kind| *kind == "awakened").unwrap_or(usize::MAX);
        let buffed = kinds.iter().position(|kind| *kind == "upgraded").unwrap_or(0);
        assert!(awakened < buffed, "the awakening comes before the Buffs");
    }

    #[test]
    fn r3557002_an_enemy_unit_is_nerfed_twice_when_it_awakens() {
        crate::register_all();
        let mut s = board(false);
        let enemy = s.unit_at(P2, 1).id;
        s.play(ID, pick::targets(pick::id(&enemy)));
        assert_eq!(slumber(&s, &enemy), Some(2));
        s.end_turn();
        assert_eq!(slumber(&s, &enemy), Some(1), "p2's first turn started");
        s.end_turn();
        s.end_turn();
        assert_eq!(slumber(&s, &enemy), None);
        assert_eq!(changes(s.last_events(), &enemy, "degraded"), 2);
        assert_eq!(changes(s.last_events(), &enemy, "upgraded"), 0);
    }

    #[test]
    fn the_radiant_face_changes_five_times() {
        crate::register_all();
        let mut s = board(true);
        let enemy = s.unit_at(P2, 1).id;
        s.play(ID, pick::targets(pick::id(&enemy)));
        s.end_turn().end_turn().end_turn();
        assert_eq!(changes(s.last_events(), &enemy, "degraded"), 5);
    }

    #[test]
    fn the_radiant_face_buffs_an_own_unit_five_times_and_nerfs_it_never() {
        crate::register_all();
        let mut s = board(true);
        let own = s.unit_at(P1, 1).id;
        s.play(ID, pick::targets(pick::id(&own)));
        s.end_turn().end_turn().end_turn().end_turn();
        assert_eq!(slumber(&s, &own), None);
        assert_eq!(changes(s.last_events(), &own, "upgraded"), 5);
        assert_eq!(changes(s.last_events(), &own, "degraded"), 0);
    }

    #[test]
    fn r174_a_unit_that_left_the_field_is_forgotten() {
        crate::register_all();
        let mut s = board(false);
        let enemy = s.unit_at(P2, 1).id;
        s.play(ID, pick::targets(pick::id(&enemy)));
        s.state_mut().players[P2].units[0] = None;
        s.end_turn().end_turn().end_turn();
        let all: usize = changes(s.events(), &enemy, "degraded") + changes(s.last_events(), &enemy, "degraded");
        assert_eq!(all, 0);
    }
}
