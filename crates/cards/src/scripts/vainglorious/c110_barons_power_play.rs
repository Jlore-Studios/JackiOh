//! SPEC §8.16 VG #110 Baron's Power Play (R5865100, R59, R5382004).
//! `damage_all` of the declared `damage` to every Unit of both sides (Radiant: the enemy's), each hit raised
//! by its caster's Spell Damage and all landing before one state check (R59); then Overload:
//! `next_turn_mana` of minus the declared `overload` on its caster, waived on a card added with no Overload
//! (R5382004).

use jackioh_engine::play_choices::overload_waived_on;
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-110";

fn face(side: &'static str) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let mut effects = vec![damage_all(json_as(json!({ "amount": param(&*ctx, "damage"), "side": side })))];
            if !ctx.self_.as_ref().is_some_and(overload_waived_on) {
                effects.push(next_turn_mana(json_as(json!({ "amount": -param(&*ctx, "overload") }))));
            }
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face("any"),
        radiant: face("enemy"),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const TOUGH: &str = "stand-in (1) 0/40";

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "field": [TOUGH], "library": filler(4), "mana": 5 },
            "p2": { "hand": [FILLER], "field": [TOUGH, TOUGH], "library": filler(4) },
        }))
    }

    /// Each enemy Unit takes the declared amount, and the caster's own takes `own`; the heroes take none.
    fn hits(radiant: bool, amount: i32, own: i32) {
        let mut s = board(radiant);
        let (heroes, mine) = ((s.state().players.p1.hero.health, s.state().players.p2.hero.health), s.unit_at(P1, 1));
        let theirs = [s.unit_at(P2, 1), s.unit_at(P2, 2)];
        s.play(ID, json!({}));
        for unit in &theirs {
            s.expect_stats(unit, json!({ "health": 40 - amount }));
        }
        s.expect_stats(&mine, json!({ "health": 40 - own }));
        assert_eq!((s.state().players.p1.hero.health, s.state().players.p2.hero.health), heroes);
    }

    /// Overload (1): its caster's next turn has a mana less than their max.
    fn overloads(radiant: bool) {
        let mut s = board(radiant);
        s.play(ID, json!({}));
        s.end_turn().end_turn();
        let p1 = &s.state().players.p1;
        assert_eq!(p1.mana.current, p1.mana.max - 1, "a mana less on the next turn");
    }

    mod base {
        use super::*;

        #[test]
        fn deals_10_to_every_unit_of_both_sides() {
            hits(false, 10, 10);
        }

        #[test]
        fn overload_1_takes_a_mana_off_its_casters_next_turn() {
            overloads(false);
        }

        /// R59: every hit lands before the state check, so two 10-Health Units both die.
        #[test]
        fn r59_every_unit_it_kills_dies_at_one_check() {
            let mut s = scenario(json!({
                "p1": { "hand": [ID, FILLER], "field": ["stand-in (1) 1/10"] },
                "p2": { "hand": [FILLER], "field": ["stand-in (1) 1/10"] },
            }));
            let (mine, theirs) = (s.unit_at(P1, 1), s.unit_at(P2, 1));
            s.play(ID, json!({}));
            s.expect_in_zone(&mine, "graveyard").expect_in_zone(&theirs, "graveyard");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn deals_20_to_every_enemy_unit_and_spares_its_casters() {
            hits(true, 20, 0);
        }

        #[test]
        fn overload_1_takes_a_mana_off_its_casters_next_turn() {
            overloads(true);
        }
    }
}
