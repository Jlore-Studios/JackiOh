//! SPEC §8.12 S+ #128 Additive Reconstructor (§2.4, §5.1; R62, R65, R382, R1420, R3535000, R3563000,
//! R3565001, R1748003, R10343001, R767000). At its controller's turn start (R62), before their draw, one `addRandomFromCatalog`
//! from the Automa Units (`query::AUTOMA`, R3565001, R8851000) printed (0) or (1), cost read out of play (R65):
//! Dagger, Mace, Flare, Horizon and Crawler. No prompt: the match rng draws it. Radiant adds it Radiant. A full hand
//! burns it (§2.4).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-128";

const MIN_COST: i32 = 0;
const MAX_COST: i32 = 1;

fn automa_cards() -> CatalogQueryArgs {
    json_as(json!({
        "set": SetName::StinkyscapePlus,
        "defId": crate::query::AUTOMA,
        "costRange": { "min": MIN_COST, "max": MAX_COST },
    }))
}

fn reconstructor(radiant: bool) -> Script {
    Script {
        start_of_turn: Some(hook(move |_ctx| {
            vec![add_random_from_catalog(json_as(json!({
                "query": automa_cards(),
                "radiant": radiant,
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: reconstructor(false),
        radiant: reconstructor(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const POOL: [&str; 5] = [
        "stinkyscapeplus-110",
        "stinkyscapeplus-111",
        "stinkyscapeplus-115",
        "stinkyscapeplus-116",
        "stinkyscapeplus-120",
    ];

    fn reconstructing(radiant: bool, seed: &str) -> Scenario {
        weapon_board(
            seed,
            json!({
                "hand": [FILLER],
                "library": filler(6),
                "backrow": [card_spec(ID, radiant)],
            }),
            json!({ "hand": [FILLER], "library": filler(6) }),
        )
    }

    /// The Stinkyscape+ cards p1 gained in the last step (the turn's draw adds a Core filler).
    fn gained(s: &Scenario) -> Vec<CardInstance> {
        s.last_events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::AddedToHand { player: P1, instance_id, .. } => Some(s.card(instance_id).clone()),
                _ => None,
            })
            .filter(|card| crate::card_def(&card.def_id).set == SetName::StinkyscapePlus)
            .collect()
    }

    fn next_turn(s: &mut Scenario) {
        s.end_turn().end_turn();
    }

    fn check_automa(card: &CardInstance, radiant: bool) {
        let def = crate::card_def(&card.def_id);
        assert_eq!(def.set, SetName::StinkyscapePlus, "{}", card.def_id);
        assert!(crate::query::AUTOMA.contains(&def.id.as_str()), "{}", card.def_id);
        assert!(matches!(def.cost, CardCost::Fixed(0 | 1)), "{}", card.def_id);
        assert!(!def.is_token(), "{}", card.def_id);
        assert_eq!(card.zone.z(), ZoneName::Hand);
        assert_eq!(card.radiant, radiant, "{}", card.def_id);
    }

    #[test]
    fn r3565001_r8851000_the_pool_is_dagger_mace_flare_horizon_crawler() {
        let _registered = reconstructing(false, "s128-pool");
        let found: Vec<String> = jackioh_engine::testkit::with_pool_shift(0, || {
            crate::query::pool(ID, &automa_cards()).iter().map(|def| def.id.clone()).collect()
        });
        assert_eq!(found, POOL);
    }

    #[test]
    fn nothing_at_the_opponents_start_of_turn() {
        for radiant in [false, true] {
            let mut s = reconstructing(radiant, "s128-opponent");
            s.end_turn();
            assert!(gained(&s).is_empty(), "radiant {radiant}");
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r3565001_start_of_turn_adds_one_automa_card_costing_0_or_1() {
            let mut kinds: IndexSet<String> = IndexSet::new();
            for i in 0..40 {
                let mut s = reconstructing(false, &format!("s128-{i}"));
                next_turn(&mut s);
                assert!(s.state().pending.is_none(), "no prompt opens");
                let cards = gained(&s);
                assert_eq!(cards.len(), 1, "one card");
                check_automa(&cards[0], false);
                assert!(POOL.contains(&cards[0].def_id.as_str()), "{}", cards[0].def_id);
                kinds.insert(cards[0].def_id.clone());
                // Before the turn's draw (R62).
                let events = s.last_events();
                let added = events.iter().position(|e| matches!(e, GameEvent::AddedToHand { player: P1, .. }));
                let drawn = events.iter().rposition(|e| matches!(e, GameEvent::Drawn { .. }));
                assert!(added.expect("the add") < drawn.expect("the turn's draw"));
            }
            assert!(kinds.len() >= 3, "the cards vary: {kinds:?}");
        }

        #[test]
        fn s2_4_a_full_hand_burns_it() {
            let mut s = weapon_board(
                "s128-full",
                json!({
                    "hand": vec![FILLER; HAND_CAP as usize],
                    "library": filler(6),
                    "backrow": [ID],
                }),
                json!({ "hand": [FILLER], "library": filler(6) }),
            );
            next_turn(&mut s);
            assert_eq!(s.hand(P1).len(), HAND_CAP as usize);
            assert!(gained(&s).is_empty());
            assert!(s.last_events().iter().any(
                |event| matches!(event, GameEvent::Burned { def_id, .. } if POOL.contains(&def_id.as_str()))
            ));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r3565001_radiant_adds_a_radiant_one() {
            for i in 0..20 {
                let mut s = reconstructing(true, &format!("s128-r{i}"));
                next_turn(&mut s);
                let cards = gained(&s);
                assert_eq!(cards.len(), 1, "one card");
                check_automa(&cards[0], true);
                assert!(POOL.contains(&cards[0].def_id.as_str()), "{}", cards[0].def_id);
            }
        }
    }
}
