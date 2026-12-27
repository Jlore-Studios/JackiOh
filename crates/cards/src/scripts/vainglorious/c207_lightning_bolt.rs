//! SPEC §8.16 VG #207 Lightning Bolt (R5865100, R5382004, R9686008, §3.1).
//! One `damage` and, since #9686, a `splash` on each Unit adjacent to it, read before the hit, both raised by
//! Spell Damage (`script_before_9686` hits one, R767000); then Overload as `next_turn_mana`, waived on a card
//! added with no Overload (R5382004).

use jackioh_engine::effects::{BoardScope, adjacent_to_aimed};
use jackioh_engine::play_choices::overload_waived_on;
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-207";

/// R9686008.
fn splashes(ctx: &EffectContext<'_>) -> Vec<Effect> {
    let amount = param(ctx, "splash");
    adjacent_to_aimed(ctx, &TargetSpec::Chosen { index: None }, &BoardScope::default(), TargetAim::Harm)
        .into_iter()
        .map(|unit| damage(json_as(json!({ "to": { "of": "instance", "instanceId": unit.id }, "amount": amount }))))
        .collect()
}

pub fn script() -> CardScripts {
    bolt(true)
}

/// R767000.
pub fn script_before_9686() -> CardScripts {
    bolt(false)
}

fn bolt(splash: bool) -> CardScripts {
    let base = Script {
        targets: vec![TargetDecl {
            aim: Some(TargetAim::Harm),
            ..TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit", "hero"] }))
        }],
        cry: Some(hook(move |ctx| {
            let mut effects =
                vec![damage(json_as(json!({ "to": { "of": "chosen" }, "amount": param(&*ctx, "damage") })))];
            if splash {
                effects.extend(splashes(ctx));
            }
            if !ctx.self_.as_ref().is_some_and(overload_waived_on) {
                effects.push(next_turn_mana(json_as(json!({ "amount": -param(&*ctx, "overload") }))));
            }
            effects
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
    use jackioh_engine::play_choices::NO_OVERLOAD_KEY;

    const TOUGH: &str = "stand-in (1) 0/40";

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "library": filler(4), "mana": 5 },
            "p2": { "hand": [FILLER], "field": [TOUGH], "library": filler(4) },
        }))
    }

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

    /// The Health p2's Units in lanes 1, 2, 3 and 5 and p1's in lane 2 lose to a Bolt at lane 2, with `power`
    /// Spell Damage.
    fn splashed(radiant: bool, power: i32) -> [i32; 5] {
        let mut s = scenario(json!({
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "field": [{ "def": TOUGH, "lane": 2 }], "library": filler(4), "mana": 5 },
            "p2": {
                "hand": [FILLER],
                "field": [{ "def": TOUGH, "lane": 1 }, { "def": TOUGH, "lane": 2 }, { "def": TOUGH, "lane": 3 }, { "def": TOUGH, "lane": 5 }],
                "library": filler(4),
            },
        }));
        if power > 0 {
            let mine = s.unit_at(P1, 2);
            s.card_mut(&mine).granted_keywords.push(Keyword::SpellDamage { n: power });
        }
        let target = s.unit_at(P2, 2);
        s.play(ID, pick::targets(pick::instance(&target)));
        [(P2, 1), (P2, 2), (P2, 3), (P2, 5), (P1, 2)].map(|(player, lane)| s.unit_at(player, lane).damage)
    }

    #[test]
    fn r9686008_the_units_adjacent_to_its_target_take_the_splash() {
        assert_eq!(splashed(false, 0), [1, 3, 1, 0, 0]);
        assert_eq!(splashed(true, 0), [2, 6, 2, 0, 0]);
        crate::under_kept(ID, super::script_before_9686(), || {
            assert_eq!(splashed(false, 0), [0, 3, 0, 0, 0], "R767000");
        });
    }

    #[test]
    fn r9686008_spell_damage_raises_the_hit_and_the_splash() {
        assert_eq!(splashed(false, 2), [3, 5, 3, 0, 0]);
        assert_eq!(splashed(true, 2), [4, 8, 4, 0, 0]);
    }

    #[test]
    fn r9686008_a_target_it_kills_still_splashes() {
        let mut s = scenario(json!({
            "p1": { "hand": [ID, FILLER], "library": filler(4), "mana": 5 },
            "p2": { "hand": [FILLER], "field": [TOUGH, "stand-in (1) 1/1", TOUGH], "library": filler(4) },
        }));
        let target = s.unit_at(P2, 2);
        s.play(ID, pick::targets(pick::instance(&target)));
        assert!(s.unit(P2, 2).is_none());
        assert_eq!([1, 3].map(|lane| s.unit_at(P2, lane).damage), [1, 1]);
    }

    fn overloads(radiant: bool) {
        let mut s = board(radiant);
        s.play(ID, pick::targets(pick::hero("p2")));
        s.end_turn().end_turn();
        let p1 = &s.state().players.p1;
        assert_eq!(p1.mana.current, p1.mana.max - 1, "a mana less on the next turn");
    }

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
