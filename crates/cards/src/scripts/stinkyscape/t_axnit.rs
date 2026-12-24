//! S T-axnit Axnit (SPEC §7; §5, §6.3; R1840000, R2250000, R2250001, R81, R85, R386, R1840002, R4440000,
//! R1840001, R2521009, R8716002). A Resource (R1840000) played from hand at (0) for its Credits (R2250000,
//! R2250001). "An enemy" is a declared target picked with the play (R81). Lifesteal is its catalog keyword
//! (R8716002) and stays on the effect too (R85), as Core #93.1's does: one heal. The Radiant face prints
//! Echo 1 (`StaticFlags.echo`, §6.3): a second resolution, its target asked afresh.

use jackioh_engine::effects::damage;
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-t-axnit";

const RADIANT_ECHO: i32 = 1;

fn face(radiant: bool) -> Script {
    Script {
        static_flags: radiant.then(|| StaticFlags {
            echo: Some(RADIANT_ECHO),
            ..StaticFlags::default()
        }),
        targets: vec![TargetDecl::target(
            1,
            1,
            json!({ "side": "enemy", "of": ["unit", "hero"] }),
        )],
        cry: Some(hook(|ctx| {
            vec![damage(json_as(json!({
                "to": { "of": "chosen" },
                "amount": param(&*ctx, "damage"),
                "lifesteal": true,
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    const BODY: &str = "core-019";

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "health": 20 },
            "p2": { "field": [BODY] },
        }))
    }

    #[test]
    fn damage_and_lifesteal() {
        let mut s = board(false);
        play_resource(&mut s, P1, ID, json!([{ "pick": "hero", "player": "p2" }]));
        s.expect_health(P2, 27).expect_health(P1, 23);

        let mut s = board(false);
        let body = s.unit_at(P2, 1);
        play_resource(&mut s, P1, ID, pick::instance(&body));
        s.expect_stats(&body, json!({ "health": 6 }));
        s.expect_health(P1, 23);
    }

    /// Printed Lifesteal and the effect's own heal once, on both faces, and a Buff can't roll a second.
    #[test]
    fn r8716002_lifesteal_is_its_keyword_and_heals_once() {
        for radiant in [false, true] {
            let mut s = board(radiant);
            let card = crate::resources_in_hand(&s, P1)[0].clone();
            let kinds: Vec<KeywordKind> =
                s.stats(&card.id).keywords.iter().map(|keyword| keyword.kind()).collect();
            assert!(kinds.contains(&KeywordKind::Lifesteal), "radiant {radiant}: {kinds:?}");
            play_resource(&mut s, P1, ID, json!([{ "pick": "hero", "player": "p2" }]));
            s.expect_health(P2, 27).expect_health(P1, 23);
        }
    }

    #[test]
    fn an_own_hero_is_no_target() {
        let mut s = board(false);
        s.expect_refused(|s| play_resource(s, P1, ID, json!([{ "pick": "hero", "player": "p1" }])));
        s.expect_health(P1, 20);
    }

    #[test]
    fn damage_reads_through_param() {
        let mut s = board(false);
        let id = crate::resources_in_hand(&s, P1)[0].id.clone();
        set_param(s.card_mut(id.as_str()), "damage", 5);
        play_resource(&mut s, P1, ID, json!([{ "pick": "hero", "player": "p2" }]));
        s.expect_health(P2, 25).expect_health(P1, 25);
    }

    #[test]
    fn radiant_asks_again() {
        let mut s = board(true);
        let body = s.unit_at(P2, 1);
        play_resource(&mut s, P1, ID, json!([{ "pick": "hero", "player": "p2" }]));
        s.expect_health(P2, 27);
        assert!(s.state().pending.is_some(), "the Echo repeat asks its target");
        s.answer(pick::instance(&body));
        s.expect_stats(&body, json!({ "health": 6 }));
        s.expect_health(P1, 26);
    }
}
