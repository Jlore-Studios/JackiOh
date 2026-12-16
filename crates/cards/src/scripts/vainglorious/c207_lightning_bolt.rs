//! SPEC §8.16 VG #207 Lightning Bolt (R5865100, R5382004).
//! One character of either side declared with the play, Unit or hero (§8's Conventions), one `damage` of the
//! declared `damage` through §4.4, then Overload: `next_turn_mana` of minus the declared `overload` on its
//! caster, waived on a card added with no Overload (R5382004).

use jackioh_engine::play_choices::overload_waived_on;
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-207";

pub fn script() -> CardScripts {
    let base = Script {
        targets: vec![TargetDecl {
            aim: Some(TargetAim::Harm),
            ..TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit", "hero"] }))
        }],
        cry: Some(hook(|ctx| {
            let mut effects =
                vec![damage(json_as(json!({ "to": { "of": "chosen" }, "amount": param(&*ctx, "damage") })))];
            if !ctx.self_.as_ref().is_some_and(overload_waived_on) {
                effects.push(next_turn_mana(json_as(json!({ "amount": -param(&*ctx, "overload") }))));
            }
            effects
        })),
        ..Script::default()
    };
    // The same script: the Radiant face's 6 is its declared `damage`.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;
    use jackioh_engine::play_choices::NO_OVERLOAD_KEY;

    const TOUGH: &str = "stand-in (1) 0/40";

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "library": filler(4), "mana": 5 },
            "p2": { "hand": [FILLER], "field": [TOUGH], "library": filler(4) },
        }))
    }

    /// The declared amount to the declared Unit or hero.
    fn hits(radiant: bool, amount: i32) {
        let mut s = board(radiant);
        let unit = s.unit_at(P2, 1);
        s.play(ID, pick::targets(pick::instance(&unit)));
        s.expect_stats(&unit, json!({ "health": 40 - amount }));

        let mut s = board(radiant);
        let before = s.state().players.p2.hero.health;
        s.play(ID, pick::targets(pick::hero("p2")));
        s.expect_health(P2, before - amount);
    }

    /// Overload (1): its caster's next turn has a mana less than their max.
    fn overloads(radiant: bool) {
        let mut s = board(radiant);
        s.play(ID, pick::targets(pick::hero("p2")));
        s.end_turn().end_turn();
        let p1 = &s.state().players.p1;
        assert_eq!(p1.mana.current, p1.mana.max - 1, "a mana less on the next turn");
    }

    /// R5382004: a card added with no Overload pays none.
    fn waived(radiant: bool) {
        let mut s = board(radiant);
        let bolt = s.hand(P1).into_iter().find(|card| card.def_id == ID).map(|card| card.id).unwrap_or_default();
        s.card_mut(&bolt).memory.insert(NO_OVERLOAD_KEY.to_string(), json!(true));
        s.play(&bolt, pick::targets(pick::hero("p2")));
        s.end_turn().end_turn();
        let p1 = &s.state().players.p1;
        assert_eq!(p1.mana.current, p1.mana.max, "no Overload");
    }

    mod base {
        use super::*;

        #[test]
        fn deals_3_to_the_declared_character() {
            hits(false, 3);
        }

        #[test]
        fn overload_1_takes_a_mana_off_its_casters_next_turn() {
            overloads(false);
        }

        #[test]
        fn r5382004_added_with_no_overload_it_pays_none() {
            waived(false);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn deals_6_to_the_declared_character() {
            hits(true, 6);
        }

        #[test]
        fn overload_1_takes_a_mana_off_its_casters_next_turn() {
            overloads(true);
        }
    }
}
