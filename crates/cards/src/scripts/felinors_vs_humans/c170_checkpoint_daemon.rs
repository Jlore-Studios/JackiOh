//! SPEC §8.14 FvH #170 Plagiarized: Checkpoint Daemon, a frozen copy of IA #106 (R2195003, R4577000, FV4;
//! §8.13, R5235001, R5691005, R767000, R2476000, R8686001).
//! A copy, not a re-export, so later IA patches do not move it.
//! `remember` keeps the hero's Health and the Death reads it back with `recalled` (latest wins, R4589005).
//! Since #8566 the snapshot is taken by its Cry, once, as it is played, not at each of its end of turns;
//! `script_before_balance_vg_ii` keeps the end-of-turn snapshots (R767000). With no snapshot (it reached the
//! field without its Cry) the Death sets nothing, though the Radiant face still gains its Armor; `set_health`
//! may lower Health.

use jackioh_engine::effects::{gain_hero_armor, remember, set_health};
use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-170";

const SNAPSHOT_KEY: &str = "@checkpointHealth";

fn snapshot() -> Hook {
    hook(|ctx| {
        let view: &EffectContext = ctx;
        vec![remember(json_as(json!({
            "key": SNAPSHOT_KEY,
            "value": hero_of(&*view.state, view.controller).health,
        })))]
    })
}

/// `on_cry`: the snapshot is its Cry's (since #8566), else its end of turn's.
fn daemon(radiant: bool, on_cry: bool) -> Script {
    Script {
        cry: on_cry.then(snapshot),
        end_of_turn: (!on_cry).then(snapshot),
        death: Some(hook(move |ctx| {
            let view: &EffectContext = ctx;
            let mut effects = Vec::new();
            if let Some(snapshot) = recalled(view, SNAPSHOT_KEY) {
                effects.push(set_health(json_as(json!({
                    "to": { "of": "selfHero" },
                    "value": snapshot,
                }))));
            }
            if radiant {
                effects.push(gain_hero_armor(json_as(json!({ "amount": param(view, "armor") }))));
            }
            effects
        })),
        preview: Some(preview()),
        ..Script::default()
    }
}

/// R8686001: the Health its last end snapshot.
fn preview() -> PreviewHook {
    condition_hook(|ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        if ctx.zone != ConditionZone::Field {
            return vec![];
        }
        let snapshot = ctx.self_.memory.get(SNAPSHOT_KEY).and_then(Value::as_i64).map(|health| health as i32);
        vec![PreviewValue {
            label: "that snapshot".to_string(),
            value: snapshot.unwrap_or(0),
            display: Some(snapshot.map_or_else(|| NOTHING_REMEMBERED.to_string(), |health| health.to_string())),
            ids: None,
        }]
    })
}

pub fn script() -> CardScripts {
    CardScripts {
        base: daemon(false, true),
        radiant: daemon(true, true),
    }
}

/// R767000: through #8566 it snapped at each of its end of turns.
pub fn script_before_balance_vg_ii() -> CardScripts {
    CardScripts {
        base: daemon(false, false),
        radiant: daemon(true, false),
    }
}

// IA #106's tests (R4589005), on this card.
#[cfg(test)]
mod tests {
    use super::{ID, script_before_balance_vg_ii};
    use crate::testing::*;

    fn snapped(radiant: bool, health: i32) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "hand": [card_spec(ID, radiant)],
                "library": crate::filler(3),
                "mana": 10,
                "health": 30,
            },
            "p2": { "hand": [HIT_JOB], "library": crate::filler(3), "mana": 10 },
        }));
        s.play(ID, json!({ "zone": 1 }));
        s.end_turn();
        s.state_mut().players[P1].hero.health = health;
        let daemon = s.unit_at(P1, 1);
        s.play(HIT_JOB, pick::targets(pick::instance(&daemon)));
        s
    }

    mod base {
        use super::*;

        #[test]
        fn r4589005_death_restores_the_snapshot() {
            let mut s = snapped(false, 20);
            s.expect_health(P1, 30);
            assert_eq!(s.state().players[P1].hero.armor, 0);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4589005_death_restores_the_snapshot_and_gains_armor() {
            let mut s = snapped(true, 20);
            s.expect_health(P1, 30);
            assert_eq!(s.state().players[P1].hero.armor, 5);
        }

        #[test]
        fn its_cry_snapshots_so_a_death_before_any_end_of_turn_restores() {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [card_spec(ID, true), HIT_JOB],
                    "library": crate::filler(3),
                    "mana": 10,
                    "health": 30,
                },
                "p2": { "library": crate::filler(3) },
            }));
            s.state_mut().players[P1].hero.health = 20;
            s.play(ID, json!({ "zone": 1 }));
            s.state_mut().players[P1].hero.health = 12;
            let daemon = s.unit_at(P1, 1);
            s.play(HIT_JOB, pick::targets(pick::instance(&daemon)));
            s.expect_health(P1, 20);
            assert_eq!(s.state().players[P1].hero.armor, 5);
        }

        #[test]
        fn r767000_kept_before_balance_vg_ii_radiant_gains_armor_without_a_snapshot() {
            crate::under_kept(ID, script_before_balance_vg_ii(), kept_radiant_gains_armor_without_one);
        }

        fn kept_radiant_gains_armor_without_one() {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [card_spec(ID, true), HIT_JOB],
                    "library": crate::filler(3),
                    "mana": 10,
                    "health": 30,
                },
                "p2": { "library": crate::filler(3) },
            }));
            s.state_mut().players[P1].hero.health = 20;
            s.play(ID, json!({ "zone": 1 }));
            let daemon = s.unit_at(P1, 1);
            // Killed before any end of turn: no snapshot, so the Death sets nothing.
            s.play(HIT_JOB, pick::targets(pick::instance(&daemon)));
            s.expect_health(P1, 20);
            assert_eq!(s.state().players[P1].hero.armor, 5);
        }
    }

    mod r8686001_shows_what_it_remembers {
        use super::*;
        #[test]
        fn r8686001_it_shows_its_last_snapshot_and_the_dash_before_one() {
            let mut s = scenario(json!({
                "p1": { "field": [{ "def": super::super::ID, "lane": 1 }], "hand": [super::super::ID], "library": crate::filler(3), "mana": 10, "health": 25 },
                "p2": idle(),
            }));
            let placed = s.unit_at(P1, 1).id;
            let shown = |health: i32, display: &str| vec![("that snapshot".to_string(), health, Some(display.to_string()))];
            assert_eq!(crate::preview_seen(&s, P1, &placed), shown(0, "—"));
            s.play(super::super::ID, json!({ "zone": 2 }));
            let played = s.unit_at(P1, 2).id;
            assert_eq!(crate::preview_seen(&s, P1, &played), shown(25, "25"));
            s.end_turn();
            // Since #8566 only the Cry snapshots: the one placed without it still shows the dash.
            assert_eq!(crate::preview_seen(&s, P2, &placed), shown(0, "—"));
        }
    }
}
