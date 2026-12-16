//! SPEC §8.12 S+ #86 Astrophage (R1420, R3535000, R783005, R7619000).
//! A `cardPlayed` trigger of its own, the first time a stay an opponent's Unit has been played (`first_time`,
//! R7619000). "Each Unit" is every other Unit on both sides a harmful walk reaches (`cards_in_scope_aimed`,
//! `excludeSelf`; a Dormant card is passed by, R1839000), the Unit just played among them. It places one
//! Plague Counter on each (`place_plague_each`, R471), then steals the face's points from each (R3541000):
//! Attack while it has any, then Health, never the Health it needs to live; Astrophage gains what was
//! taken, stat for stat, in one buff after the thefts. A Unit with nothing to give still gets its Counter.

use jackioh_engine::prelude::*;

use crate::first_time::first_time;

pub const ID: &str = "stinkyscapeplus-086";

const BASE_POINTS: i32 = 1;

const PLAGUE_COUNTERS: i32 = 1;

fn each_other_unit() -> BoardScope {
    json_as(json!({ "side": "any", "rows": ["units"], "excludeSelf": true }))
}

/// R3541000: what a Unit gives up of `points`: Attack while it has any, then Health down to 1.
fn stolen_from(view: &UnitView, points: i32) -> (i32, i32) {
    let attack = view.attack.clamp(0, points);
    let health = (points - attack).clamp(0, (view.health - 1).max(0));
    (attack, health)
}

fn drain_each_unit(ctx: &EffectContext<'_>) -> Vec<Effect> {
    {
        let points = if ctx.radiant {
            param(ctx, "unit")
        } else {
            BASE_POINTS
        };
        let scope = each_other_unit();
        let mut effects = vec![place_plague_each(PlacePlagueEachArgs {
            scope: scope.clone(),
            amount: PLAGUE_COUNTERS,
        })];
        let (mut gained_attack, mut gained_health) = (0, 0);
        for victim in cards_in_scope_aimed(ctx, &scope, TargetAim::Harm) {
            let (attack, health) = stolen_from(&unit_view(ctx.state, &victim), points);
            if attack == 0 && health == 0 {
                continue;
            }
            effects.push(buff(json_as(json!({
                "target": { "of": "instance", "instanceId": victim.id },
                "attack": -attack,
                "health": -health,
            }))));
            gained_attack += attack;
            gained_health += health;
        }
        if gained_attack != 0 || gained_health != 0 {
            effects.push(buff(json_as(json!({
                "target": { "of": "self" },
                "attack": gained_attack,
                "health": gained_health,
            }))));
        }
        effects
    }
}

fn first_time_the_opponent_plays_a_unit() -> TriggerDef {
    TriggerDef::new(
        "drainOnOpposingUnit",
        &[GameEventType::CardPlayed],
        |ctx, event| {
            let GameEvent::CardPlayed { player, .. } = event else {
                return vec![];
            };
            if *player == ctx.controller {
                return vec![];
            }
            // R783005: the play as it counts, so a Unit set face-down by its Cloaked is a Trap play.
            let is_unit = played_type_of(&*ctx.state, event) == Some(CardType::Unit);
            if is_unit {
                first_time(ctx, drain_each_unit(ctx))
            } else {
                vec![]
            }
        },
    )
}

pub fn script() -> CardScripts {
    let base = Script {
        triggers: vec![first_time_the_opponent_plays_a_unit()],
        ..Script::default()
    };
    // One script: the face's points are `BASE_POINTS` or its declared `unit`.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

/// R767000: replays before issue #7619, whose script ran an Evolve text.
pub fn script_before_7619() -> CardScripts {
    before_7619::script()
}

mod before_7619 {
    use jackioh_engine::prelude::*;


    const BASE_POINTS: i32 = 1;

    const PLAGUE_COUNTERS: i32 = 1;

    fn each_other_unit() -> BoardScope {
        json_as(json!({ "side": "any", "rows": ["units"], "excludeSelf": true }))
    }

    /// R3541000: what a Unit gives up of `points`: Attack while it has any, then Health down to 1.
    fn stolen_from(view: &UnitView, points: i32) -> (i32, i32) {
        let attack = view.attack.clamp(0, points);
        let health = (points - attack).clamp(0, (view.health - 1).max(0));
        (attack, health)
    }

    fn drain_each_unit() -> Hook {
        hook(|ctx| {
            let points = if ctx.radiant {
                param(ctx, "unit")
            } else {
                BASE_POINTS
            };
            let scope = each_other_unit();
            let mut effects = vec![place_plague_each(PlacePlagueEachArgs {
                scope: scope.clone(),
                amount: PLAGUE_COUNTERS,
            })];
            let (mut gained_attack, mut gained_health) = (0, 0);
            for victim in cards_in_scope_aimed(ctx, &scope, TargetAim::Harm) {
                let (attack, health) = stolen_from(&unit_view(ctx.state, &victim), points);
                if attack == 0 && health == 0 {
                    continue;
                }
                effects.push(buff(json_as(json!({
                    "target": { "of": "instance", "instanceId": victim.id },
                    "attack": -attack,
                    "health": -health,
                }))));
                gained_attack += attack;
                gained_health += health;
            }
            if gained_attack != 0 || gained_health != 0 {
                effects.push(buff(json_as(json!({
                    "target": { "of": "self" },
                    "attack": gained_attack,
                    "health": gained_health,
                }))));
            }
            effects
        })
    }

    fn evolves_when_the_opponent_plays_a_unit() -> TriggerDef {
        TriggerDef::new(
            "evolveOnOpposingUnit",
            &[GameEventType::CardPlayed],
            |ctx, event| {
                let GameEvent::CardPlayed { player, .. } = event else {
                    return vec![];
                };
                if *player == ctx.controller {
                    return vec![];
                }
                // R783005: the play as it counts, so a Unit set face-down by its Cloaked is a Trap play.
                let is_unit = played_type_of(&*ctx.state, event) == Some(CardType::Unit);
                if is_unit {
                    vec![evolve(json_as(json!({ "target": { "of": "self" } })))]
                } else {
                    vec![]
                }
            },
        )
    }

    pub fn script() -> CardScripts {
        let base = Script {
            evolve: Some(drain_each_unit()),
            triggers: vec![evolves_when_the_opponent_plays_a_unit()],
            ..Script::default()
        };
        // One script: the face's points are `BASE_POINTS` or its declared `unit`.
        let radiant = base.clone();
        CardScripts { base, radiant }
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const TWO_TWO: &str = "stand-in (1) 2/2";
    const NO_ATTACK: &str = "stand-in (1) 0/3";
    const FRAGILE: &str = "stand-in (1) 0/1";
    const SPELL: &str = "stand-in (0) Spell";

    fn board(radiant: bool, mine: Vec<Value>, theirs: Vec<Value>, hand: &[&str]) -> Scenario {
        let mut field = vec![json!({ "def": ID, "radiant": radiant })];
        field.extend(mine);
        scenario(json!({
            "p1": { "hand": [VANILLA], "field": field, "library": crate::filler(4) },
            "p2": { "mana": 10, "hand": hand, "field": theirs, "library": crate::filler(4) },
        }))
    }

    fn plague_on(s: &Scenario, card: &CardInstance) -> i32 {
        s.card(card).counters.plague.unwrap_or(0)
    }

    mod base {
        use super::*;

        #[test]
        fn r3541000_opponent_unit_drains_attack_then_plagues() {
            let mut s = board(false, vec![json!(VANILLA)], vec![json!(VANILLA)], &[TWO_TWO]);
            let astrophage = s.unit_at(P1, 1);
            let mine = s.unit_at(P1, 2);
            let theirs = s.unit_at(P2, 1);
            s.end_turn();
            s.play(TWO_TWO, json!({}));
            let played = s.unit_at(P2, 2);
            assert!(first_time_spent(&s, &astrophage));
            // One Attack point from each of the three Units, the one just played among them.
            s.expect_stats(&mine, json!({ "attack": 3, "health": 4 }));
            s.expect_stats(&theirs, json!({ "attack": 3, "health": 4 }));
            s.expect_stats(&played, json!({ "attack": 1, "health": 2 }));
            s.expect_stats(&astrophage, json!({ "attack": 3, "health": 1 }));
            for victim in [&mine, &theirs, &played] {
                assert_eq!(
                    plague_on(&s, victim),
                    1,
                    "one Plague Counter on each Unit it drained"
                );
            }
            assert_eq!(plague_on(&s, &astrophage), 0, "never on itself");
            assert!(s.state().pending.is_none(), "it opens no prompt");
        }

        #[test]
        fn a_unit_with_no_attack_gives_a_health_point() {
            let mut s = board(false, vec![json!(NO_ATTACK)], vec![], &[VANILLA]);
            let astrophage = s.unit_at(P1, 1);
            let mine = s.unit_at(P1, 2);
            s.end_turn();
            s.play(VANILLA, json!({}));
            s.expect_stats(&mine, json!({ "attack": 0, "health": 2 }));
            // It took the Attack of the Unit just played, and a Health point from the one with none.
            s.expect_stats(&astrophage, json!({ "attack": 1, "health": 2 }));
        }

        #[test]
        fn a_unit_that_cannot_give_without_dying_gives_nothing_but_is_still_plagued() {
            let mut s = board(false, vec![json!(FRAGILE)], vec![], &[FRAGILE]);
            let astrophage = s.unit_at(P1, 1);
            let mine = s.unit_at(P1, 2);
            s.end_turn();
            s.play(FRAGILE, json!({}));
            let played = s.unit_at(P2, 1);
            s.expect_stats(&mine, json!({ "attack": 0, "health": 1 }));
            s.expect_stats(&played, json!({ "attack": 0, "health": 1 }));
            s.expect_stats(&astrophage, json!({ "attack": 0, "health": 1 }));
            assert_eq!(plague_on(&s, &mine), 1);
            assert_eq!(plague_on(&s, &played), 1);
            s.expect_in_zone(&mine, "field");
        }

        #[test]
        fn a_spell_the_opponent_plays_does_nothing() {
            let mut s = board(false, vec![json!(VANILLA)], vec![], &[SPELL]);
            let astrophage = s.unit_at(P1, 1);
            s.end_turn();
            s.play(SPELL, json!({}));
            assert!(!first_time_spent(&s, &astrophage));
        }

        #[test]
        fn r783005_a_unit_the_opponent_sets_face_down_by_its_cloaked_does_nothing() {
            let mut s = board(false, vec![json!(VANILLA)], vec![], &[crate::CLOAKED_UNIT]);
            let astrophage = s.unit_at(P1, 1);
            s.end_turn();
            crate::set_cloaked(&mut s, P2, crate::CLOAKED_UNIT, 1);
            assert!(!first_time_spent(&s, &astrophage));
        }

        #[test]
        fn a_unit_its_own_controller_plays_does_nothing() {
            let mut s = board(false, vec![], vec![], &[VANILLA]);
            let astrophage = s.unit_at(P1, 1);
            s.play(VANILLA, json!({}));
            assert!(!first_time_spent(&s, &astrophage));
        }

        #[test]
        fn the_first_time_only_a_second_unit_steals_nothing_more() {
            let mut s = board(false, vec![json!(VANILLA)], vec![], &[VANILLA, VANILLA]);
            let astrophage = s.unit_at(P1, 1);
            let mine = s.unit_at(P1, 2);
            s.end_turn();
            s.play(VANILLA, json!({}));
            s.expect_stats(&mine, json!({ "attack": 3, "health": 4 }));
            s.play(VANILLA, json!({}));
            s.expect_stats(&mine, json!({ "attack": 3, "health": 4 }));
            assert_eq!(plague_on(&s, &mine), 1);
            s.expect_stats(&astrophage, json!({ "attack": 2, "health": 1 }));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r3541000_radiant_drains_3_per_unit() {
            let mut s = board(true, vec![json!(TWO_TWO)], vec![json!(VANILLA)], &[NO_ATTACK]);
            let astrophage = s.unit_at(P1, 1);
            let mine = s.unit_at(P1, 2);
            let theirs = s.unit_at(P2, 1);
            s.expect_stats(&astrophage, json!({ "attack": 0, "health": 2 }));
            s.end_turn();
            s.play(NO_ATTACK, json!({}));
            let played = s.unit_at(P2, 2);
            assert!(first_time_spent(&s, &astrophage));
            // 2/2 gives its 2 Attack and 1 of the Health it can spare: 0/1.
            s.expect_stats(&mine, json!({ "attack": 0, "health": 1 }));
            // 4/4 gives 3 Attack: 1/4.
            s.expect_stats(&theirs, json!({ "attack": 1, "health": 4 }));
            // 0/3 gives 2 Health, keeping 1: 0/1.
            s.expect_stats(&played, json!({ "attack": 0, "health": 1 }));
            // 2 + 3 Attack and 1 + 2 Health, taken stat for stat.
            s.expect_stats(&astrophage, json!({ "attack": 5, "health": 5 }));
            for victim in [&mine, &theirs, &played] {
                assert_eq!(plague_on(&s, victim), 1);
            }
            assert_eq!(plague_on(&s, &astrophage), 0);
            assert!(s.state().pending.is_none());
        }
    }
}
