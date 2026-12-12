//! SPEC §8.12 S+ #156 Horizon Breaker (R1420, R3535000, R3552001, R767000, R5691005, R1352).
//! Its death fuses a copy into the Dormant Starship (R1852000); `when_launched` (R1852003) runs only as part
//! of that Starship, after its fused Cries. R3552001: casts one card from every shipped Terminus card, tokens
//! included (R380, R382, R1420), never this card (R387), via `castRandom` (every choice random, nothing
//! prompts); a pick that is no Spell resolves as its own type.

use jackioh_engine::effects::{CastRandomArgs, CastRandomCount, cast_random};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-156";

const CASTS: i32 = 1;

fn breaker(radiant: bool) -> Script {
    Script {
        triggers: vec![when_launched("horizon-breaker", move |_ctx, _event| {
            vec![cast_random(CastRandomArgs {
                query: crate::query::terminus_cards().into(),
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
        base: breaker(false),
        radiant: breaker(true),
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
        crate::query::query(&crate::query::terminus_cards())
            .into_iter()
            .map(|def| def.id.clone())
            .collect()
    }

    /// The launch's first cast is p1's, the Starship's controller, on both faces.
    #[test]
    fn r3552001_the_launch_casts_its_card_as_p1() {
        crate::register_all();
        for radiant in [false, true] {
            for i in 0..3 {
                let (mut s, ship) = built_starship(
                    &format!("r3552001-player-{radiant}-{i}"),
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
        fn r3552001_launch_casts_a_random_terminus_card() {
            let pool = pool();
            for id in ["core-100", "stinkyscape-004-1", "stinkyscape-004-4"] {
                assert!(pool.iter().any(|def| def == id), "{id} is missing from {pool:?}");
            }
            for i in 0..8 {
                let (s, made) = launched(&format!("r3552001-base-{i}"), false);
                let (picked, def) = made.first().expect("the launch cast a card");
                assert!(pool.contains(def), "{def} is no Terminus card");
                // R3569000: a cast Tears of the Kwzki Tree turns every card Radiant at the next check,
                // itself included, so only a game it did not make Radiant shows the face it was cast with.
                if s.state().radiant_world != Some(true) {
                    assert!(!s.card(picked.as_str()).radiant, "{def}");
                }
            }
        }

        #[test]
        fn r3552001_every_kind_of_pick_resolves_with_no_prompt_left_open() {
            let pool = pool();
            let mut seen: Vec<CardType> = Vec::new();
            for i in 0..60 {
                let (s, made) = launched(&format!("r3552001-kinds-{i}"), false);
                let Some((_, def)) = made.first() else { continue };
                assert!(pool.contains(def));
                let kind = catalog::def_of(None, def).type_;
                assert!(s.state().pending.is_none() || s.state().result.is_some(), "{def} left a prompt open");
                if !seen.contains(&kind) {
                    seen.push(kind);
                }
            }
            assert!(seen.len() > 1, "only {seen:?} came up");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r3552001_radiant_launch_casts_it_radiant() {
            let pool = pool();
            for i in 0..8 {
                let (s, made) = launched(&format!("r3552001-radiant-{i}"), true);
                let (picked, def) = made.first().expect("the launch cast a card");
                assert!(pool.contains(def), "{def} is no Terminus card");
                assert!(s.card(picked.as_str()).radiant);
            }
        }
    }
}
