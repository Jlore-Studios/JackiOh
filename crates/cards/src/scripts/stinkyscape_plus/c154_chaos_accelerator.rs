//! SPEC §8.12 S+ #154 Chaos Accelerator (R1420, R3535000, R3552000, R382).
//! Its death fuses a copy into the Dormant Starship (R1852000); `when_launched` (R1852003) runs only as part
//! of that Starship, after its fused Cries. R3552000: casts one card from every shipped Call to Chaos, the cards
//! of `query::call_to_chaos_editions` (R380, R1420, R3869001), never this card (R387), via `castRandom` (the Radiant face's Radiant; every
//! choice random, so nothing prompts); it is a link of the Call to Chaos chain (R28).

use jackioh_engine::effects::{CastRandomArgs, CastRandomCount, cast_random};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-154";

const CASTS: i32 = 1;

fn accelerator(radiant: bool) -> Script {
    Script {
        triggers: vec![when_launched("chaos-accelerator", move |_ctx, _event| {
            vec![cast_random(CastRandomArgs {
                query: crate::query::call_to_chaos_editions().into(),
                count: Some(CastRandomCount::Fixed(CASTS)),
                radiant: Some(radiant),
                target_enemies: None,
                afterward: None,
            })]
        })],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: accelerator(false),
        radiant: accelerator(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    fn casts(events: &[GameEvent]) -> Vec<(String, String)> {
        collect_events!(events, GameEvent::CardPlayed { instance_id, def_id, .. } => (instance_id.clone(), def_id.clone()))
    }

    fn launched(seed: &str, radiant: bool) -> (Scenario, Vec<(String, String)>) {
        let (mut s, ship) = built_starship(
            seed,
            json!([{ "def": ID, "lane": 1, "radiant": radiant }]),
            json!({}),
            json!({}),
        );
        let from = s.events().len();
        launch_starship(&mut s, &ship);
        let made = casts(&s.events()[from..]);
        (s, made)
    }

    fn pool() -> Vec<String> {
        crate::register_all();
        crate::query::query(&crate::query::call_to_chaos_editions())
            .into_iter()
            .map(|def| def.id.clone())
            .collect()
    }

    /// The launch's first cast is p1's, the Starship's controller, on both faces.
    #[test]
    fn r3552000_the_launch_casts_its_card_as_p1() {
        crate::register_all();
        for radiant in [false, true] {
            for i in 0..3 {
                let (mut s, ship) = built_starship(
                    &format!("r3552000-player-{radiant}-{i}"),
                    json!([{ "def": ID, "lane": 1, "radiant": radiant }]),
                    json!({}),
                    json!({}),
                );
                let from = s.events().len();
                launch_starship(&mut s, &ship);
                let players = collect_events!(
                    &s.events()[from..],
                    GameEvent::CardPlayed { player, .. } => *player
                );
                assert_eq!(players.first(), Some(&P1), "radiant {radiant}, seed {i}");
            }
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r3552000_launch_casts_a_random_call_to_chaos() {
            let pool = pool();
            assert!(!pool.is_empty());
            for i in 0..5 {
                let (s, made) = launched(&format!("r3552000-base-{i}"), false);
                let (picked, def) = made.first().expect("the launch cast a card");
                assert!(pool.contains(def), "{def} is no Call to Chaos");
                assert!(!s.card(picked.as_str()).radiant, "the base face casts it as it is");
                assert!(s.state().pending.is_none() || s.state().result.is_some());
            }
        }

        #[test]
        fn r3552000_the_cast_happens_only_at_the_launch() {
            let (mut s, ship) = built_starship(
                "r3552000-field",
                json!([{ "def": ID, "lane": 1 }]),
                json!({}),
                json!({}),
            );
            let from = s.events().len();
            s.end_turn();
            s.end_turn();
            assert!(casts(&s.events()[from..]).is_empty(), "nothing is cast before the launch");
            assert!(s.state().active == P1 && !ship.is_empty());
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r3552000_radiant_launch_casts_it_radiant() {
            let pool = pool();
            for i in 0..5 {
                let (s, made) = launched(&format!("r3552000-radiant-{i}"), true);
                let (picked, def) = made.first().expect("the launch cast a card");
                assert!(pool.contains(def), "{def} is no Call to Chaos");
                assert!(s.card(picked.as_str()).radiant, "the Radiant face casts it Radiant");
            }
        }
    }
}
