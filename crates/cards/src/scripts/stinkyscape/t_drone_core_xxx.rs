//! S T-drone-core-xxx Drone Core XXX (SPEC §7 row T-drone-core-xxx; §3.2, R1, R1842000, R8566018).
//! Also R8190008, R8566019, R9455000.
//! Rule-made (R8566018): a card adding a Drone Core adds this in its place once in
//! `DRONE_CORE_XXX_ODDS_DENOMINATOR` (`draw::add_to_hand`, off a side stream, R8190000), and the Map to the
//! Ancient Fleet adds it. It summons `battleships` Radiant Drone Battleships, each S #36's three layer tokens
//! as one pile (`summon_pile`, R1842000) into a free unit zone, Shield on top; with no free zone left the
//! rest are summoned nowhere.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-t-drone-core-xxx";

const MELTDOWN: &str = "stinkyscape-t-meltdown-layer";
const PROPAGATION: &str = "stinkyscape-t-propagation-layer";
const SHIELD: &str = "stinkyscape-t-shield-layer";

fn face() -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            (0..param(&*ctx, "battleships").max(0))
                .map(|_| {
                    summon_pile(json_as(json!({
                        "defIds": [MELTDOWN, PROPAGATION, SHIELD],
                        "radiant": true,
                    })))
                })
                .collect()
        })),
        ..Script::default()
    }
}

/// The Radiant face's 10 is its declared `battleships`.
pub fn script() -> CardScripts {
    CardScripts {
        base: face(),
        radiant: face(),
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, MELTDOWN, PROPAGATION, SHIELD};
    use crate::testing::*;

    fn cast(radiant: bool, field: Value) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "field": field, "library": filler(4) },
            "p2": idle(),
        }));
        s.play(ID, json!({}));
        s
    }

    fn piles(s: &Scenario) -> Vec<Vec<(String, bool)>> {
        (1..=UNIT_ZONES)
            .filter_map(|lane| {
                pile_at(
                    s.state(),
                    ZoneSlot {
                        player: P1,
                        row: Row::Units,
                        lane,
                    },
                )
                .cloned()
                .map(|pile| {
                    pile.into_iter()
                        .map(|card| (card.def_id, card.radiant))
                        .collect::<Vec<_>>()
                })
            })
            .filter(|pile| !pile.is_empty())
            .collect()
    }

    fn battleship() -> Vec<(String, bool)> {
        [SHIELD, PROPAGATION, MELTDOWN]
            .iter()
            .map(|layer| (layer.to_string(), true))
            .collect()
    }

    #[test]
    fn r8566018_it_summons_a_radiant_drone_battleship_in_each_free_zone() {
        let s = cast(false, json!([]));
        let wanted = crate::card_def(ID).params.unwrap_or_default()[0].base.min(UNIT_ZONES);
        assert_eq!(piles(&s), vec![battleship(); wanted as usize]);
    }

    #[test]
    fn r8566018_with_no_free_zone_left_the_rest_are_summoned_nowhere() {
        let s = cast(false, json!([VANILLA, VANILLA]));
        assert_eq!(piles(&s).iter().filter(|pile| **pile == battleship()).count() as i32, UNIT_ZONES - 2);
    }

    #[test]
    fn r8566018_radiant_it_summons_ten_as_room_allows() {
        assert_eq!(crate::card_def(ID).params.unwrap_or_default()[0].radiant, 10);
        let s = cast(true, json!([]));
        assert_eq!(piles(&s), vec![battleship(); UNIT_ZONES as usize]);
    }

    fn added(seed: &str) -> (Vec<String>, String, u32) {
        let mut s = scenario(json!({ "seed": seed, "p1": { "hand": [FILLER] }, "p2": { "hand": [FILLER] } }));
        run_as(
            &mut s,
            jackioh_engine::effects::add_to_hand(json_as(json!({ "defId": DRONE_CORE_II }))),
            P1,
        );
        let hand = s.hand(P1);
        let last = hand.last().map(|card| card.id.clone()).unwrap_or_default();
        (hand.into_iter().map(|card| card.def_id).collect(), last, s.state().rng_cursor)
    }

    const DRONE_CORE_II: &str = "stinkyscape-028";

    #[test]
    fn r8566018_a_drone_core_added_to_a_hand_is_rarely_a_drone_core_xxx_in_its_place() {
        let (held, id, cursor) = added("r8566018-key");
        assert_eq!(held.last().map(String::as_str), Some(DRONE_CORE_II), "a miss adds it as it is");
        let key = format!("{id}:{cursor}");
        let seed = (0..20 * DRONE_CORE_XXX_ODDS_DENOMINATOR)
            .map(|n| format!("r8566018-xxx-{n}"))
            .find(|seed| {
                jackioh_engine::rng::rare_side_roll(seed, DRONE_CORE_XXX_STREAM, &key, DRONE_CORE_XXX_ODDS_DENOMINATOR)
            })
            .expect("some seed hits");
        let (held, _, _) = added(&seed);
        assert_eq!(held.last().map(String::as_str), Some(ID), "replaced on a hit");
        assert!(!held.iter().any(|card| card == DRONE_CORE_II), "in its place, not beside it");
    }

    #[test]
    fn r9455000_a_fused_drone_core_xxx_is_not_rolled_again() {
        // `def`, returned to p1's hand on a roll that hits.
        let returned = |fuse: bool, def: &str| {
            let mut s = scenario(json!({ "p1": { "hand": [def] }, "p2": { "hand": [FILLER] } }));
            let mut card = if fuse { s.fuse_in(def, FILLER) } else { s.card(def).clone() };
            let before = card.def_id.clone();
            let state = s.state_mut();
            state.players[P1].hand.clear();
            card.zone = Zone::Gone { player: P1 };
            let key = format!("{}:{}", card.id, state.rng_cursor);
            state.seed = (0..20 * DRONE_CORE_XXX_ODDS_DENOMINATOR)
                .map(|n| format!("r9455000-xxx-{n}"))
                .find(|seed| {
                    jackioh_engine::rng::rare_side_roll(
                        seed,
                        DRONE_CORE_XXX_STREAM,
                        &key,
                        DRONE_CORE_XXX_ODDS_DENOMINATOR,
                    )
                })
                .expect("some seed hits");
            let mut events = Vec::new();
            let mut rng = Rng::new(&state.seed, state.rng_cursor);
            jackioh_engine::draw::add_to_hand(&mut EngineSink::new(state, &mut events, &mut rng), &mut card);
            (before, card.def_id)
        };
        assert_eq!(returned(false, DRONE_CORE_II).1, ID, "PREMISE: the roll hits");
        let (before, after) = returned(true, ID);
        assert_ne!(before, ID, "PREMISE: fused");
        assert_eq!(after, before, "the card fused in stays");
    }

    #[test]
    fn r8566018_it_is_rule_made_and_in_no_pool() {
        assert!(jackioh_engine::RULE_MADE_DEF_IDS.contains(&ID));
        assert_eq!(DRONE_CORE_XXX_DEF_ID, ID);
    }
}
