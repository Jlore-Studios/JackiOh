//! SPEC §8.17 PB #9 Fuse Box (R8363000, R8364000).
//! One trigger per hit it takes (R63), answered with a hit on every other Unit, both sides: another Fuse Box
//! hit so answers in turn, until none is left to take damage.

use jackioh_engine::prelude::*;

pub const ID: &str = "puzzlebox-009";

fn is_hit_on_self(ctx: &mut EffectContext<'_>, event: &GameEvent) -> bool {
    let Some(me) = ctx.self_.as_ref() else {
        return false;
    };
    matches!(event, GameEvent::Damage { target_id, .. } if *target_id == me.id)
}

pub fn script() -> CardScripts {
    let base = Script {
        triggers: vec![
            TriggerDef::new("fuse-box", &[GameEventType::Damage], |ctx, event| {
                if !is_hit_on_self(ctx, event) {
                    return vec![];
                }
                vec![damage_all(json_as(json!({
                    "amount": param(&*ctx, "damage"),
                    "side": "any",
                    "excludeSelf": true,
                })))]
            })
            .with_when(is_hit_on_self),
        ],
        ..Script::default()
    };
    // The same script: the numbers are catalog data.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const WALL: &str = "stand-in (1) 1/9";

    /// Lane 1's Unit attacks the wall across from it, which deals it 1 back.
    fn trip(own: Value) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "field": own, "hand": [FILLER], "library": crate::filler(2) },
            "p2": { "field": [WALL, WALL], "library": crate::filler(2) },
        }));
        let first = s.unit_at(P1, 1);
        s.attack(&first, s.unit_at(P2, 1));
        s
    }

    fn health(s: &Scenario, player: PlayerId, lane: i32) -> i32 {
        let unit = s.unit_at(player, lane);
        unit_view(s.state(), &unit).health
    }

    #[test]
    fn base_a_hit_on_it_deals_1_to_every_other_unit() {
        let s = trip(json!([card_spec(ID, false), WALL]));
        assert_eq!(health(&s, P1, 1), 3);
        assert_eq!(health(&s, P1, 2), 8);
        // The attack's 1, then the pulse.
        assert_eq!(health(&s, P2, 1), 7);
        assert_eq!(health(&s, P2, 2), 8);
    }

    #[test]
    fn r8364000_two_of_them_answer_each_other_until_one_is_spent() {
        let s = trip(json!([card_spec(ID, false), card_spec(ID, false), WALL]));
        assert!(s.unit(P1, 1).is_none(), "4 Health: the hit back and three answers");
        assert!(health(&s, P1, 3) < 8, "each answer hits the rest of the board too");
    }

    #[test]
    fn radiant_a_hit_on_it_deals_2_to_every_other_unit() {
        let s = trip(json!([card_spec(ID, true), WALL]));
        assert_eq!(health(&s, P1, 1), 7);
        assert_eq!(health(&s, P1, 2), 7);
        assert_eq!(health(&s, P2, 2), 7);
    }
}
