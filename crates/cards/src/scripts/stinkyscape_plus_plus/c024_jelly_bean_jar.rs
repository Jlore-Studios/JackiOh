//! SPEC §8.15 S++ #24 Jelly Bean Jar (R62, R380, R656, R387).
//! Casts a Jelly Bean each turn.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-024";

const JELLY_BEAN: &str = "Jelly Bean";

fn jar(radiant: bool) -> Script {
    Script {
        start_of_turn: Some(hook(move |_ctx| {
            vec![cast_random(json_as(json!({
                "query": { "tags": [JELLY_BEAN] },
                "radiant": radiant,
                "targetEnemies": true,
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: jar(false),
        radiant: jar(true),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::{filler, scenario};

    const UNIT: &str = "stand-in (1) 2/2";
    const FILLER: &str = "core-005";
    const SEEDS: usize = 8;

    fn table(seed: &str, radiant: bool, played: bool) -> Scenario {
        let (hand, backrow) = if played {
            (
                json!([{ "def": ID, "radiant": radiant }, FILLER, FILLER]),
                json!([]),
            )
        } else {
            (
                json!([FILLER, FILLER]),
                json!([{ "def": ID, "radiant": radiant, "faceUp": true }]),
            )
        };
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": hand, "backrow": backrow, "field": [UNIT], "library": filler(6) },
            "p2": { "hand": [FILLER, FILLER], "field": [UNIT], "library": filler(6) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    /// The Jelly Beans p1 cast in the last step: (instance id, def id).
    fn beans_cast(s: &Scenario) -> Vec<(String, String)> {
        s.last_events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::CardPlayed {
                    player,
                    instance_id,
                    def_id,
                    ..
                } if *player == P1 && crate::card_def(def_id).tags.contains(&Tag::JellyBean) => {
                    Some((instance_id.clone(), def_id.clone()))
                }
                _ => None,
            })
            .collect()
    }

    fn one_bean_at_your_turn_start(s: &mut Scenario) -> (String, String) {
        crate::next_turn_of(s, P1);
        let cast = beans_cast(s);
        assert_eq!(cast.len(), 1, "one Jelly Bean: {cast:?}");
        cast[0].clone()
    }

    fn enemy_radiant(s: &Scenario) -> Vec<String> {
        let mut cards: Vec<CardInstance> = s.hand(P2);
        cards.extend(s.pile(P2, "library"));
        cards.extend((1..=UNIT_ZONES).filter_map(|lane| s.unit(P2, lane)));
        cards.extend((1..=BACKROW_ZONES).filter_map(|lane| s.backrow(P2, lane)));
        cards
            .into_iter()
            .filter(|card| card.radiant)
            .map(|card| card.def_id)
            .collect()
    }

    fn cast_radiant(s: &Scenario, instance_id: &str) -> bool {
        must(find_instance(s.state(), instance_id), "the cast Jelly Bean").radiant
    }

    mod base {
        use super::*;

        #[test]
        fn r62_at_the_start_of_your_turn_it_casts_a_random_jelly_bean() {
            for n in 0..SEEDS {
                let mut s = table(&format!("spp-024-{n}"), false, false);
                let (_, def_id) = one_bean_at_your_turn_start(&mut s);
                assert!(
                    crate::card_def(&def_id).tags.contains(&Tag::JellyBean),
                    "seed {n}: {def_id}"
                );
            }
        }

        #[test]
        fn r380_never_a_token_jelly_bean_nor_one_of_a_held_set() {
            for n in 0..SEEDS {
                let mut s = table(&format!("spp-024-pool-{n}"), false, false);
                let (_, def_id) = one_bean_at_your_turn_start(&mut s);
                let def = crate::card_def(&def_id);
                assert!(!def.token, "seed {n}: {def_id} is no token");
                // R380: the shipped sets' Jelly Beans, S++ #25 Jelly Bean Crumb among them since the set ships
                // (R5677000).
                assert!(jackioh_engine::set_ships(def.set), "seed {n}: {def_id}");
            }
        }

        #[test]
        fn r656_its_targets_are_helpful_so_no_enemy_card_is_made_radiant() {
            for n in 0..SEEDS {
                let mut s = table(&format!("spp-024-help-{n}"), false, false);
                one_bean_at_your_turn_start(&mut s);
                let made = enemy_radiant(&s);
                assert!(made.is_empty(), "seed {n}: {made:?}");
            }
        }

        #[test]
        fn r62_it_casts_nothing_at_the_start_of_the_opponents_turn() {
            let mut s = table("spp-024-theirs", false, false);
            s.end_turn();
            assert_eq!(s.state().active, P2);
            assert!(beans_cast(&s).is_empty());
        }

        #[test]
        fn r62_played_it_casts_nothing_until_the_start_of_your_next_turn() {
            let mut s = table("spp-024-played", false, true);
            s.play(ID, json!({}));
            assert!(beans_cast(&s).is_empty(), "nothing as it is played");
            s.end_turn();
            assert!(beans_cast(&s).is_empty(), "nothing at the opponent's turn start");
            s.end_turn();
            assert_eq!(beans_cast(&s).len(), 1, "one at the start of your turn");
        }

        #[test]
        fn the_base_face_casts_a_jelly_bean_that_is_not_radiant() {
            for n in 0..SEEDS {
                let mut s = table(&format!("spp-024-plain-{n}"), false, false);
                let (instance_id, def_id) = one_bean_at_your_turn_start(&mut s);
                assert!(!cast_radiant(&s, &instance_id), "seed {n}: {def_id}");
            }
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn it_casts_a_radiant_jelly_bean() {
            for n in 0..SEEDS {
                let mut s = table(&format!("spp-024-radiant-{n}"), true, false);
                let (instance_id, def_id) = one_bean_at_your_turn_start(&mut s);
                assert!(
                    crate::card_def(&def_id).tags.contains(&Tag::JellyBean),
                    "seed {n}: {def_id}"
                );
                assert!(cast_radiant(&s, &instance_id), "seed {n}: {def_id} is Radiant");
            }
        }

        #[test]
        fn r656_its_targets_are_helpful_too() {
            for n in 0..SEEDS {
                let mut s = table(&format!("spp-024-radiant-help-{n}"), true, false);
                one_bean_at_your_turn_start(&mut s);
                let made = enemy_radiant(&s);
                assert!(made.is_empty(), "seed {n}: {made:?}");
            }
        }
    }
}
