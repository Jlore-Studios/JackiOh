//! SPEC §8.12 S+ #75.1 J-lease S-Space EX-plorer Pack (R1420, R3535000).
//! "Cast on draw" (§6.2, R58): cards from both sets' collectibles (the text names them, R380; no tokens,
//! no repeat until the pool runs out, R3563000), each made Radiant before the hand (R74); the hand cap
//! burns the rest (§2.4). The Radiant face sets `costOverride` 0, which no Buff or Nerf moves
//! (`tests/cross/params.rs`) and which lands only on a card that reached the hand (R4). A spell token, it
//! goes to the graveyard after resolving (§7).

use jackioh_engine::effects::add_random_from_catalog;
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-075-1";

const FREE: i32 = 0;

fn pack(free: bool) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            cast_on_draw: Some(true),
            ..StaticFlags::default()
        }),
        cry: Some(hook(move |ctx| {
            let mut args = json!({
                "query": { "set": [SetName::Stinkyscape, SetName::StinkyscapePlus] },
                "count": param(&*ctx, "draw"),
                "radiant": true,
            });
            if free {
                args["costOverride"] = json!(param_or(&*ctx, "setCost", FREE));
            }
            vec![add_random_from_catalog(json_as(args))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: pack(false),
        radiant: pack(true),
    }
}

// S+ #75.1 J-lease S-Space EX-plorer Pack — SPEC §8.12 row 75.1 (R58, R70, R380, R1420).
#[cfg(test)]
mod tests {
    use crate::testing::*;

    const PACK: &str = "stinkyscapeplus-075-1";
    const FILLER: &str = "core-011"; // Tempo Timmy: deck filler

    fn generated(s: &Scenario) -> Vec<GameEvent> {
        s.last_events()
            .iter()
            .filter(|event| match event {
                GameEvent::AddedToHand { def_id, .. } | GameEvent::Burned { def_id, .. } => {
                    def_id != FILLER && def_id != MENACE
                }
                _ => false,
            })
            .cloned()
            .collect()
    }

    fn of_type(events: Vec<GameEvent>, kind: GameEventType) -> Vec<GameEvent> {
        events.into_iter().filter(|event| event.event_type() == kind).collect()
    }

    fn instance_id_of(event: &GameEvent) -> String {
        js(event)["instanceId"].as_str().unwrap_or_default().to_string()
    }

    fn def_id_of(event: &GameEvent) -> String {
        js(event)["defId"].as_str().unwrap_or_default().to_string()
    }

    fn menaces(n: usize) -> Vec<Value> {
        (0..n).map(|_| json!(MENACE)).collect()
    }

    /// "your hand": the five go to the caster's hand on both faces, and the opponent's is left as it was.
    #[test]
    fn its_five_cards_reach_p1_s_hand_and_none_p2_s() {
        crate::register_all();
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": { "hand": [card_spec(PACK, radiant), MENACE] },
                "p2": { "hand": [MENACE] },
            }));
            let theirs: Vec<String> = s.hand(P2).into_iter().map(|card| card.id).collect();
            s.play(PACK, json!({}));
            let added = of_type(generated(&s), GameEventType::AddedToHand);
            assert_eq!(added.len(), 5, "radiant {radiant}");
            let mine: Vec<String> = s.hand(P1).into_iter().map(|card| card.id).collect();
            for event in &added {
                assert!(
                    matches!(event, GameEvent::AddedToHand { player: P1, .. }),
                    "radiant {radiant}: {event:?}"
                );
                assert!(mine.contains(&instance_id_of(event)), "radiant {radiant}: {event:?}");
            }
            let now: Vec<String> = s.hand(P2).into_iter().map(|card| card.id).collect();
            assert_eq!(now, theirs, "radiant {radiant}: p2's hand is untouched");
        }
    }

    mod base {
        use super::*;

        #[test]
        fn drawn_it_casts_itself_and_adds_5_radiant_cards() {
            let mut s = scenario(json!({
                "p1": { "hand": [STOCKPILE, MENACE], "library": [PACK, FILLER, FILLER] },
                "p2": { "hand": [MENACE] },
            }));
            s.play(STOCKPILE, json!({}));
            s.expect_in_zone(PACK, "graveyard");
            let added = of_type(generated(&s), GameEventType::AddedToHand);
            assert_eq!(added.len(), 5);
            for event in &added {
                let card = s.card(instance_id_of(event).as_str()).clone();
                let printed = def_of(Some(s.state()), &card.def_id);
                assert!([SetName::Stinkyscape, SetName::StinkyscapePlus].contains(&printed.set));
                assert!(!printed.token);
                assert!(card.radiant);
                assert!(card.cost_override.is_none());
            }
        }

        #[test]
        fn over_many_seeds_the_cards_are_of_both_sets_never_a_token() {
            let mut sets: IndexSet<String> = IndexSet::new();
            for i in 0..20 {
                let mut s = scenario(json!({
                    "seed": format!("pack-{i}"),
                    "p1": { "hand": [PACK, MENACE] },
                    "p2": { "hand": [MENACE] },
                }));
                s.play(PACK, json!({}));
                for event in generated(&s) {
                    let printed = def_of(Some(s.state()), &def_id_of(&event));
                    sets.insert(printed.set.as_str().to_string());
                    assert!(!printed.token);
                }
            }
            let mut sorted: Vec<String> = sets.into_iter().collect();
            sorted.sort();
            assert_eq!(sorted, vec!["Stinkyscape", "Stinkyscape+"]);
        }

        #[test]
        fn a_full_hand_burns_the_rest() {
            let mut hand = vec![json!(PACK)];
            hand.extend(menaces(7));
            let mut s = scenario(json!({ "p1": { "hand": hand }, "p2": { "hand": [MENACE] } }));
            s.play(PACK, json!({}));
            let events = generated(&s);
            assert_eq!(of_type(events.clone(), GameEventType::AddedToHand).len(), 3);
            assert_eq!(of_type(events, GameEventType::Burned).len(), 2);
            assert_eq!(s.hand(P1).len(), 10);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn the_five_cost_0() {
            let mut s = scenario(json!({
                "p1": { "hand": [card_spec(PACK, true), MENACE] },
                "p2": { "hand": [MENACE] },
            }));
            s.play(PACK, json!({}));
            let added = of_type(generated(&s), GameEventType::AddedToHand);
            assert_eq!(added.len(), 5);
            assert!(added.iter().all(|event| {
                let card = s.card(instance_id_of(event).as_str());
                card.radiant && card.cost_override == Some(0)
            }));
        }
    }
}
