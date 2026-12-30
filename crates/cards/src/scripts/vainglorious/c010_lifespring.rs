//! SPEC §8.16 VG #10 Lifespring (R5865100, R5865202, R5865801, R767000).
//! A Field Spell. At its controller's end of turn it heals their hero and each Unit undamaged since the
//! opponent's last turn began (A3's record): 60% of its missing health (Radiant: of its max), the
//! declared `percent` (R386). A heal of 0 is not made.

use jackioh_engine::damage::DamageTarget;
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-010";

/// The heals `percent`% of missing (Radiant: max) health makes, hero first, then Units in zone order; with
/// `only_undamaged`, only those undamaged since their last turn (R5865801: a heal of 0 is left out).
pub(crate) fn renewal(ctx: &EffectContext<'_>, of_max: bool, only_undamaged: bool) -> Vec<Effect> {
    let percent = param(ctx, "percent");
    let player = ctx.controller;
    let mut effects = Vec::new();
    let hero = DamageTarget::Hero { player };
    if !only_undamaged || undamaged_since_last_turn(ctx.state, &hero) {
        let base = if of_max {
            hero_max_health(ctx.state, player)
        } else {
            hero_missing_health(ctx.state, player)
        };
        let amount = percent_of(base, percent);
        if amount > 0 {
            effects.push(heal(json_as(
                json!({ "target": { "of": "selfHero" }, "amount": amount }),
            )));
        }
    }
    for unit in active_units_of(ctx.state, player) {
        let target = DamageTarget::Unit {
            instance: unit.clone(),
        };
        if only_undamaged && !undamaged_since_last_turn(ctx.state, &target) {
            continue;
        }
        let view = unit_view(ctx.state, unit);
        let base = if of_max {
            view.max_health
        } else {
            (view.max_health - view.health).max(0)
        };
        let amount = percent_of(base, percent);
        if amount > 0 {
            effects.push(heal(json_as(json!({
                "target": { "of": "instance", "instanceId": unit.id },
                "amount": amount,
            }))));
        }
    }
    effects
}

fn lifespring(radiant: bool) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            reads_damage_turns: Some(true),
            ..StaticFlags::default()
        }),
        end_of_turn: Some(hook(move |ctx| renewal(ctx, radiant, true))),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: lifespring(false),
        radiant: lifespring(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const UNIT: &str = "stand-in (1) 1/20";
    const HURT: i32 = 10;

    /// p1's turn with Lifespring set: the hero at 20 of 30, one hurt Unit untouched since p1's last turn
    /// and one hurt this turn.
    fn spring(radiant: bool) -> (Scenario, CardInstance, CardInstance) {
        let mut s = crate::scenario(json!({
            "seed": "lifespring",
            "p1": {
                "hand": [FILLER],
                "health": HERO_HEALTH - HURT,
                "field": [UNIT, UNIT],
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true }],
                "library": filler(4),
            },
            "p2": { "hand": [FILLER], "library": filler(4) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s.state_mut().damage_turns = Some(true);
        let rested = s.unit_at(P1, 1);
        let struck = s.unit_at(P1, 2);
        let turn = s.state().turn;
        for id in [&rested.id, &struck.id] {
            s.card_mut(id).damage = HURT;
        }
        s.card_mut(&struck).damaged_on_turn = Some(turn);
        (s, rested, struck)
    }

    #[test]
    fn base_heals_sixty_percent_of_missing_health_of_the_undamaged() {
        let (mut s, rested, struck) = spring(false);
        s.end_turn();
        s.expect_health(P1, HERO_HEALTH - HURT + HURT * 60 / 100);
        s.expect_stats(&rested, json!({ "health": 20 - HURT + HURT * 60 / 100 }));
        s.expect_stats(&struck, json!({ "health": 20 - HURT }));
    }

    #[test]
    fn radiant_heals_sixty_percent_of_max_health() {
        let (mut s, rested, struck) = spring(true);
        s.end_turn();
        // 60% of 30 is 18, more than the 10 missing: a hero heals uncapped (§3).
        s.expect_health(P1, HERO_HEALTH - HURT + HERO_HEALTH * 60 / 100);
        s.expect_stats(&rested, json!({ "health": 20 }));
        s.expect_stats(&struck, json!({ "health": 20 - HURT }));
    }

    #[test]
    fn r5865801_a_full_health_side_is_healed_nothing() {
        let (mut s, rested, struck) = spring(false);
        for id in [&rested.id, &struck.id] {
            s.card_mut(id).damage = 0;
        }
        s.state_mut().players[P1].hero.health = HERO_HEALTH;
        s.end_turn();
        let healed = s
            .events()
            .iter()
            .any(|event| matches!(event, GameEvent::Healed { .. }));
        assert!(!healed, "a heal of 0 is not made");
    }

    /// A hero damaged since the opponent's last turn began is passed over, as a struck Unit is.
    #[test]
    fn a_damaged_hero_is_passed_over() {
        for radiant in [false, true] {
            let (mut s, rested, _) = spring(radiant);
            let turn = s.state().turn;
            s.state_mut().players[P1].hero_damaged_on_turn = Some(turn);
            s.end_turn();
            s.expect_health(P1, HERO_HEALTH - HURT);
            let rested_health = s.stats(&rested).health;
            assert!(rested_health > 20 - HURT, "radiant {radiant}: the rested Unit is still healed");
        }
    }
}
