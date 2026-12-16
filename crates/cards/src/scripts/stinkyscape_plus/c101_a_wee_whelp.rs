//! SPEC §8.12 S+ #101 A Wee Whelp (R1420, R3535000, R2198000, R7619000).
//! Its own `destroyed` trigger whose killer is this card (R42): an attack's or a defending kill, Cleave and
//! Poisonous kills included. "After" is R2396000's timing: it answers only for a card still on the field,
//! so a Whelp that trades itself away in the same combat gains nothing (a "Whenever" would,
//! `even_if_gone`). The first time a stay (`first_time`, R7619000): a permanent `buff` of its own, the
//! declared `buff` on the base face and `buff2` on the Radiant (R1748003); buffs it had stay and damage
//! taken stays taken. R78's reset takes the buff off as it leaves the field. `script_before_7619` keeps
//! the Evolve and `script_v0_6_13h` the older one, which set stats to 10/10 (Radiant 20/20) (R767000).

use jackioh_engine::prelude::*;

use crate::first_time::first_time;

pub const ID: &str = "stinkyscapeplus-101";

/// R2396000: the trigger of a kill whose killer is this card, for a card still on the field.
fn first_time_it_destroys_a_unit(key: &'static str) -> TriggerDef {
    TriggerDef::new("gainOnKill", &[GameEventType::Destroyed], move |ctx, event| {
        let GameEvent::Destroyed { killer_id, .. } = event else {
            return vec![];
        };
        let mine = ctx
            .self_
            .as_ref()
            .is_some_and(|me| killer_id.as_deref() == Some(me.id.as_str()));
        if !mine {
            return vec![];
        }
        let amount = param(ctx, key);
        first_time(
            ctx,
            vec![buff(json_as(json!({
                "target": { "of": "self" },
                "attack": amount,
                "health": amount,
            })))],
        )
    })
}

pub fn script() -> CardScripts {
    CardScripts {
        base: Script {
            triggers: vec![first_time_it_destroys_a_unit("buff")],
            ..Script::default()
        },
        radiant: Script {
            triggers: vec![first_time_it_destroys_a_unit("buff2")],
            ..Script::default()
        },
    }
}

/// R767000: replays through v0.6.13h, whose Evolve set stats to 10/10 (Radiant 20/20) as literals.
pub fn script_v0_6_13h() -> CardScripts {
    before_7619::script_v0_6_13h()
}

/// R767000: replays before issue #7619, whose script ran an Evolve text.
pub fn script_before_7619() -> CardScripts {
    before_7619::script()
}

mod before_7619 {
    use jackioh_engine::prelude::*;


    /// v0.6.13h's base Attack and Health.
    const KEPT_BASE_SET: i32 = 10;

    /// v0.6.13h's Radiant face's.
    const KEPT_RADIANT_SET: i32 = 20;

    /// R3536001, R2396000: the trigger of a kill whose killer is this card, for a card still on the field.
    fn evolves_after_it_destroys_a_unit() -> TriggerDef {
        TriggerDef::new("evolveOnKill", &[GameEventType::Destroyed], |ctx, event| {
            let GameEvent::Destroyed { killer_id, .. } = event else {
                return vec![];
            };
            let mine = ctx
                .self_
                .as_ref()
                .is_some_and(|me| killer_id.as_deref() == Some(me.id.as_str()));
            if mine {
                vec![evolve(json_as(json!({ "target": { "of": "self" } })))]
            } else {
                vec![]
            }
        })
    }

    fn gain(key: &'static str) -> Hook {
        hook(move |ctx| {
            let amount = param(ctx, key);
            vec![buff(json_as(json!({
                "target": { "of": "self" },
                "attack": amount,
                "health": amount,
            })))]
        })
    }

    pub fn script() -> CardScripts {
        CardScripts {
            base: Script {
                evolve: Some(gain("buff")),
                triggers: vec![evolves_after_it_destroys_a_unit()],
                ..Script::default()
            },
            radiant: Script {
                evolve: Some(gain("buff2")),
                triggers: vec![evolves_after_it_destroys_a_unit()],
                ..Script::default()
            },
        }
    }

    /// v0.6.13h's Evolve: `set_stats` on this card, layer 1, so its buffs and the stat half of its tuning go
    /// and its damage is healed (R2198000, §10.4).
    fn kept_set_to(stats: i32) -> Hook {
        hook(move |_ctx| {
            vec![set_stats(json_as(json!({
                "target": { "of": "self" },
                "attack": stats,
                "health": stats,
            })))]
        })
    }

    /// R767000: replays through v0.6.13h, whose Evolve set stats to 10/10 (Radiant 20/20) as literals.
    pub(super) fn script_v0_6_13h() -> CardScripts {
        CardScripts {
            base: Script {
                evolve: Some(kept_set_to(KEPT_BASE_SET)),
                triggers: vec![evolves_after_it_destroys_a_unit()],
                ..Script::default()
            },
            radiant: Script {
                evolve: Some(kept_set_to(KEPT_RADIANT_SET)),
                triggers: vec![evolves_after_it_destroys_a_unit()],
                ..Script::default()
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, script_v0_6_13h};
    use crate::testing::*;

    const FRAGILE: &str = "stand-in (1) 0/1";
    const EQUAL: &str = "stand-in (1) 1/1";
    const WALL: &str = "stand-in (1) 0/3";

    fn board(radiant: bool, foe: &str) -> Scenario {
        scenario(json!({
            "p1": {
                "hand": [VANILLA],
                "field": [card_spec(ID, radiant)],
                "library": crate::filler(4),
            },
            "p2": { "hand": [VANILLA], "field": [foe], "library": crate::filler(4) },
        }))
    }

    mod base {
        use super::*;

        #[test]
        fn destroying_a_unit_gains_8_8() {
            let mut s = board(false, FRAGILE);
            let whelp = s.unit_at(P1, 1);
            let foe = s.unit_at(P2, 1);
            s.expect_stats(&whelp, json!({ "attack": 2, "health": 1 }));
            s.attack(&whelp, &foe);
            s.expect_in_zone(&foe, "graveyard");
            assert!(first_time_spent(&s, &whelp));
            s.expect_stats(&whelp, json!({ "attack": 10, "health": 9, "maxHealth": 9 }));
            assert_eq!(s.card(&whelp).buffs.attack, 8);
            assert_eq!(s.card(&whelp).buffs.health, 8);
            assert!(s.state().pending.is_none(), "it opens no prompt");
        }

        /// A gain, not a set: a buff it had before its first kill stays on top of the +8/+8.
        #[test]
        fn a_buff_it_had_before_stays() {
            let mut s = board(false, FRAGILE);
            let whelp = s.unit_at(P1, 1);
            s.card_mut(&whelp).buffs.attack += 3;
            s.attack(&whelp, s.unit_at(P2, 1));
            assert!(first_time_spent(&s, &whelp));
            s.expect_stats(&whelp, json!({ "attack": 13, "health": 9 }));
        }

        #[test]
        fn trading_itself_away_in_the_same_combat_gains_nothing() {
            let mut s = board(false, EQUAL);
            let whelp = s.unit_at(P1, 1);
            let foe = s.unit_at(P2, 1);
            s.attack(&whelp, &foe);
            s.expect_in_zone(&foe, "graveyard");
            s.expect_in_zone(&whelp, "graveyard");
            assert!(
                !first_time_spent(&s, &whelp),
                "After: only for a card still on the field"
            );
        }

        #[test]
        fn failing_to_kill_gains_nothing() {
            let mut s = board(false, WALL);
            let whelp = s.unit_at(P1, 1);
            s.attack(&whelp, s.unit_at(P2, 1));
            assert!(!first_time_spent(&s, &whelp));
            s.expect_stats(&whelp, json!({ "attack": 2, "health": 1 }));
        }

        #[test]
        fn the_first_time_only_a_second_kill_gains_nothing_again() {
            let mut s = scenario(json!({
                "p1": { "hand": [VANILLA], "field": [ID], "library": crate::filler(4) },
                "p2": { "hand": [VANILLA], "field": [FRAGILE, FRAGILE], "library": crate::filler(4) },
            }));
            let whelp = s.unit_at(P1, 1);
            s.attack(&whelp, s.unit_at(P2, 1));
            s.end_turn();
            s.end_turn();
            s.attack(&whelp, s.unit_at(P2, 2));
            s.expect_stats(&whelp, json!({ "attack": 10, "health": 9 }));
        }

        /// R42: the killer must be this card; an ally's kill beside it gains nothing, on either face.
        #[test]
        fn an_allys_kill_gains_nothing() {
            crate::register_all();
            for radiant in [false, true] {
                let mut s = scenario(json!({
                    "p1": {
                        "hand": [VANILLA],
                        "field": [card_spec(ID, radiant), VANILLA],
                        "library": crate::filler(4),
                    },
                    "p2": { "hand": [VANILLA], "field": [FRAGILE], "library": crate::filler(4) },
                }));
                let whelp = s.unit_at(P1, 1);
                let ally = s.unit_at(P1, 2);
                let foe = s.unit_at(P2, 1);
                s.attack(&ally, &foe);
                s.expect_in_zone(&foe, "graveyard");
                assert!(!first_time_spent(&s, &whelp), "radiant {radiant}");
                let (attack, health) = if radiant { (4, 2) } else { (2, 1) };
                s.expect_stats(&whelp, json!({ "attack": attack, "health": health }));
            }
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn destroying_a_unit_gains_16_16() {
            let mut s = board(true, FRAGILE);
            let whelp = s.unit_at(P1, 1);
            s.expect_stats(&whelp, json!({ "attack": 4, "health": 2 }));
            s.attack(&whelp, s.unit_at(P2, 1));
            assert!(first_time_spent(&s, &whelp));
            s.expect_stats(&whelp, json!({ "attack": 20, "health": 18, "maxHealth": 18 }));
        }

        #[test]
        fn a_kill_made_defending_counts_too_and_keeps_its_damage() {
            let mut s = board(true, EQUAL);
            let whelp = s.unit_at(P1, 1);
            let foe = s.unit_at(P2, 1);
            s.end_turn();
            // The attacker's 1 damage leaves a 4/2 Whelp standing; its strike back kills the 1/1.
            s.attack(&foe, &whelp);
            s.expect_in_zone(&foe, "graveyard");
            assert!(first_time_spent(&s, &whelp));
            s.expect_stats(&whelp, json!({ "attack": 20, "health": 17, "maxHealth": 18 }));
            assert_eq!(s.card(&whelp).damage, 1, "a gain heals nothing");
        }

        #[test]
        fn failing_to_kill_gains_nothing() {
            let mut s = board(true, "stand-in (1) 0/5");
            let whelp = s.unit_at(P1, 1);
            s.attack(&whelp, s.unit_at(P2, 1));
            assert!(!first_time_spent(&s, &whelp));
            s.expect_stats(&whelp, json!({ "attack": 4, "health": 2 }));
        }
    }

    /// R767000: the script kept for v0.6.13h.
    mod kept_v0_6_13h {
        use super::*;

        #[test]
        fn its_evolve_sets_the_stats_to_10_10_and_drops_a_buff() {
            crate::under_kept(ID, script_v0_6_13h(), || {
                let mut s = board(false, FRAGILE);
                let whelp = s.unit_at(P1, 1);
                s.card_mut(&whelp).buffs.attack += 3;
                s.attack(&whelp, s.unit_at(P2, 1));
                assert_eq!(s.card(&whelp).evolved, Some(true));
                s.expect_stats(&whelp, json!({ "attack": 10, "health": 10 }));
            });
        }

        #[test]
        fn its_radiant_evolve_sets_the_stats_to_20_20_and_heals() {
            crate::under_kept(ID, script_v0_6_13h(), || {
                let mut s = board(true, EQUAL);
                let whelp = s.unit_at(P1, 1);
                let foe = s.unit_at(P2, 1);
                s.end_turn();
                s.attack(&foe, &whelp);
                assert_eq!(s.card(&whelp).evolved, Some(true));
                s.expect_stats(&whelp, json!({ "attack": 20, "health": 20 }));
                assert_eq!(s.card(&whelp).damage, 0, "set stats heals it");
            });
        }
    }
}
