//! SPEC §8.12 S+ #141 Stinky 1x Engineer (R1420, R3535000, R3553003, R1).
//! "Other random permanents" is both fields minus itself, drawn with `ctx.rng` per pick, different cards (R60,
//! R129); Radiant `destroy`s one per pick in one state check (R59). Hand and library are never in scope.

use jackioh_engine::effects::{cards_in_scope_aimed, degrade, destroy};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-141";

fn nerf_others() -> Script {
    Script {
        cry: Some(hook(|ctx| {
            vec![degrade(json_as(json!({
                "scope": { "side": "any", "zones": ["field"], "excludeSelf": true },
                "random": param(&*ctx, "nerf"),
            })))]
        })),
        ..Script::default()
    }
}

fn destroy_others() -> Script {
    Script {
        cry: Some(hook(|ctx| {
            let scope: BoardScope =
                json_as(json!({ "side": "any", "rows": ["units", "backrow"], "excludeSelf": true }));
            let mut left = cards_in_scope_aimed(&*ctx, &scope, TargetAim::Harm);
            let mut picked = Vec::new();
            for _ in 0..param(&*ctx, "nerf") {
                if left.is_empty() {
                    break;
                }
                let at = ctx.rng.int(left.len() as i32) as usize;
                picked.push(left.remove(at));
            }
            picked
                .iter()
                .map(|unit| destroy(json_as(json!({ "target": { "of": "instance", "instanceId": unit.id } }))))
                .collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: nerf_others(),
        radiant: destroy_others(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const SHELL: &str = "core-073"; // Anti-oneshot Armor: a Field Spell for the backrow

    /// The engineer waits in p1's hand; `p1_field`/`p1_backrow`/`p2_field`/`p2_backrow` stand already.
    fn engineer_board(radiant: bool, seed: &str, p1_field: Value, p1_backrow: Value, p2_field: Value, p2_backrow: Value) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": {
                "hand": [{ "def": ID, "radiant": radiant }, FILLER],
                "field": p1_field,
                "backrow": p1_backrow,
                "library": [FILLER],
            },
            "p2": { "field": p2_field, "backrow": p2_backrow, "hand": [FILLER], "library": [FILLER] },
        }))
    }

    fn degraded_ids(s: &Scenario) -> Vec<String> {
        collect_events!(s.events(), GameEvent::Degraded { instance_id, .. } => instance_id.clone())
    }

    fn destroyed_ids(s: &Scenario) -> Vec<String> {
        collect_events!(s.events(), GameEvent::Destroyed { instance_id, .. } => instance_id.clone())
    }

    fn wide(radiant: bool, seed: &str) -> Scenario {
        engineer_board(
            radiant,
            seed,
            json!([{ "def": VANILLA, "lane": 1 }]),
            json!([SHELL]),
            json!([{ "def": VANILLA, "lane": 1 }, { "def": VANILLA, "lane": 2 }]),
            json!([SHELL]),
        )
    }

    /// Exactly three other permanents: p1's unit, p2's unit and p2's backrow card.
    fn narrow(radiant: bool, seed: &str) -> Scenario {
        engineer_board(
            radiant,
            seed,
            json!([{ "def": VANILLA, "lane": 1 }]),
            json!([]),
            json!([{ "def": VANILLA, "lane": 1 }]),
            json!([SHELL]),
        )
    }

    fn others(s: &Scenario) -> Vec<String> {
        let mut ids: Vec<String> = Vec::new();
        for player in [P1, P2] {
            for lane in 1..=5 {
                if let Some(card) = s.unit(player, lane)
                    && card.def_id != ID
                {
                    ids.push(card.id);
                }
            }
            for lane in 1..=2 {
                if let Some(card) = s.backrow(player, lane) {
                    ids.push(card.id);
                }
            }
        }
        ids
    }

    mod base {
        use super::*;

        #[test]
        fn r3553003_other_random_permanents_is_both_fields_minus_self() {
            let mut s = narrow(false, "s141-scope");
            let others = others(&s);
            assert_eq!(others.len(), 3);
            let hand_and_library: Vec<String> = s
                .hand(P1)
                .into_iter()
                .chain(s.pile(P1, "library"))
                .chain(s.hand(P2))
                .chain(s.pile(P2, "library"))
                .map(|card| card.id)
                .collect();

            s.play(ID, json!({ "zone": 2 }));

            // All three others, no more: the hand and the library are never in scope.
            let mut degraded = degraded_ids(&s);
            degraded.sort();
            let mut want = others.clone();
            want.sort();
            assert_eq!(degraded, want);
            for id in &hand_and_library {
                assert!(!degraded.contains(id), "{id} is no permanent");
            }
            s.expect_in_zone(ID, "field");
        }

        #[test]
        fn base_nerfs_3_leaving_self_standing() {
            for n in 0..10 {
                let seed = format!("s141-base-{n}");
                let mut s = wide(false, &seed);
                let me = s.card(ID).id.clone();
                let others = others(&s);
                assert_eq!(others.len(), 5);

                s.play(ID, json!({ "zone": 2 }));

                let degraded = degraded_ids(&s);
                assert_eq!(degraded.len(), 3, "{seed}");
                assert!(!degraded.contains(&me), "{seed}: never itself");
                let distinct: IndexSet<&String> = degraded.iter().collect();
                assert_eq!(distinct.len(), 3, "{seed}: three different permanents");
                s.expect_in_zone(ID, "field");
            }
        }

        #[test]
        fn fewer_than_3_nerfs_them_all() {
            let mut s = engineer_board(
                false,
                "s141-few",
                json!([{ "def": VANILLA, "lane": 1 }]),
                json!([]),
                json!([{ "def": VANILLA, "lane": 1 }]),
                json!([]),
            );
            s.play(ID, json!({ "zone": 2 }));
            assert_eq!(degraded_ids(&s).len(), 2);
            s.expect_in_zone(ID, "field");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r3553003_radiant_destroys_exactly_the_other_permanents_of_both_sides() {
            crate::register_all();
            let mut s = narrow(true, "s141-radiant-scope");
            let me = s.card(ID).id.clone();
            let others = others(&s);
            assert_eq!(others.len(), 3);
            let in_hand: Vec<String> = s
                .hand(P1)
                .into_iter()
                .chain(s.hand(P2))
                .map(|card| card.id)
                .filter(|id| *id != me)
                .collect();
            let in_library: Vec<String> =
                s.pile(P1, "library").into_iter().chain(s.pile(P2, "library")).map(|card| card.id).collect();

            s.play(ID, json!({ "zone": 2 }));

            // p1's unit, p2's unit and p2's backrow card, no more: the hand and the library are never in
            // scope.
            let mut destroyed = destroyed_ids(&s);
            destroyed.sort();
            let mut want = others.clone();
            want.sort();
            assert_eq!(destroyed, want);
            assert!(!destroyed.contains(&me), "never itself");
            for id in &in_hand {
                assert!(!destroyed.contains(id), "{id} is no permanent");
                s.expect_in_zone(id, "hand");
            }
            for id in &in_library {
                assert!(!destroyed.contains(id), "{id} is no permanent");
                s.expect_in_zone(id, "library");
            }
            s.expect_in_zone(ID, "field");
        }

        #[test]
        fn radiant_destroys_3_and_self_survives() {
            for n in 0..10 {
                let seed = format!("s141-radiant-{n}");
                let mut s = wide(true, &seed);
                let me = s.card(ID).id.clone();

                s.play(ID, json!({ "zone": 2 }));

                let destroyed = destroyed_ids(&s);
                assert_eq!(destroyed.len(), 3, "{seed}");
                assert!(!destroyed.contains(&me), "{seed}");
                let distinct: IndexSet<&String> = destroyed.iter().collect();
                assert_eq!(distinct.len(), 3, "{seed}: three different permanents");
                s.expect_in_zone(ID, "field");
                s.expect_stats(ID, json!({ "attack": 4, "health": 6, "maxHealth": 6 }));
            }
        }
    }
}
