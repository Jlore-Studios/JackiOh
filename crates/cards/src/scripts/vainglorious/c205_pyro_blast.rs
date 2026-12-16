//! SPEC §8.16 VG #205 Pyro Blast (R5865100).
//! One character of either side declared with the play, Unit or hero (§8's Conventions), one `damage` of the
//! declared `damage` through §4.4, raised by its caster's Spell Damage.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-205";

pub fn script() -> CardScripts {
    let base = Script {
        targets: vec![TargetDecl {
            aim: Some(TargetAim::Harm),
            ..TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit", "hero"] }))
        }],
        cry: Some(hook(|ctx| {
            vec![damage(json_as(json!({ "to": { "of": "chosen" }, "amount": param(&*ctx, "damage") })))]
        })),
        ..Script::default()
    };
    // The same script: the Radiant face's 20 is its declared `damage`.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const TOUGH: &str = "stand-in (1) 0/40";

    fn board(radiant: bool, p1_field: Value) -> Scenario {
        scenario(json!({
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "field": p1_field },
            "p2": { "hand": [FILLER], "field": [TOUGH] },
        }))
    }

    /// The declared amount to an enemy Unit, then to the enemy hero, and Spell Damage +1 adds one.
    fn hits(radiant: bool, amount: i32) {
        let mut s = board(radiant, json!([]));
        let unit = s.unit_at(P2, 1);
        s.play(ID, pick::targets(pick::instance(&unit)));
        s.expect_stats(&unit, json!({ "health": 40 - amount }));

        let mut s = board(radiant, json!([]));
        let before = s.state().players.p2.hero.health;
        s.play(ID, pick::targets(pick::hero("p2")));
        s.expect_health(P2, before - amount);

        let mut s = board(radiant, json!(["stand-in (1) 1/1 Spell Damage 1"]));
        let unit = s.unit_at(P2, 1);
        s.play(ID, pick::targets(pick::instance(&unit)));
        s.expect_stats(&unit, json!({ "health": 40 - amount - 1 }));
    }

    /// §8's Conventions: any Unit or hero of either side, the caster's own included.
    fn aims_at_any_character(radiant: bool) {
        let mut s = board(radiant, json!([TOUGH]));
        let ids = pick::instance_ids(&s.play_targets(ID));
        let mine = s.unit_at(P1, 1);
        let theirs = s.unit_at(P2, 1);
        assert!(ids.contains(&mine.id) && ids.contains(&theirs.id), "{ids:?}");
        let before = s.state().players.p1.hero.health;
        s.play(ID, pick::targets(pick::hero("p1")));
        assert!(s.state().players.p1.hero.health < before, "its caster's own hero may be hit");
    }

    mod base {
        use super::*;

        #[test]
        fn deals_10_to_the_declared_character_raised_by_spell_damage() {
            hits(false, 10);
        }

        #[test]
        fn aims_at_any_unit_or_hero_of_either_side() {
            aims_at_any_character(false);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn deals_20_to_the_declared_character_raised_by_spell_damage() {
            hits(true, 20);
        }

        #[test]
        fn aims_at_any_unit_or_hero_of_either_side() {
            aims_at_any_character(true);
        }
    }
}
