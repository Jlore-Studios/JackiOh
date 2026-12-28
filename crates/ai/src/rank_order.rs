//! R9686011: while a ranked Field Spell remembers the seat's last played rank (VG #212, #213), the seat plays
//! the highest-ranked card of its planned turn first, so the lower-ranked ones after it become Radiant.

use jackioh_engine::faces::card_type_of;
use jackioh_engine::ranks::{rank_of, rank_sources};
use jackioh_engine::{ActionBody, CardType, GameState, PlayerId};

use crate::evaluate::Prices;
use crate::simulate::{LineStatus, create_node_counter, line_status, simulate};

/// Whether a standing source's memory judges `seat`'s plays.
fn remembers(state: &GameState, seat: PlayerId) -> bool {
    rank_sources(state).iter().any(|source| {
        source.text.memory.is_some() && (source.text.memory_for_both || source.card.controller == seat)
    })
}

/// What a play is ordered by: its card's rank in hand, a Unit ahead of another card of the same rank, since a
/// Unit is remembered BOOSTED (R9686003). `None` for any other action and for an unranked card.
fn play_rank(state: &GameState, seat: PlayerId, action: &ActionBody) -> Option<(i32, bool)> {
    let ActionBody::Play { instance_id, .. } = action else {
        return None;
    };
    let card = state.players[seat]
        .hand
        .iter()
        .find(|card| card.id == *instance_id)?;
    Some((rank_of(state, card)?, card_type_of(state, card) == CardType::Unit))
}

/// `line` with its highest-ranked play moved to the front: `None` when the memory is off, `line` opens with no
/// play or already with its highest, or the moved line has a step `world` refuses or ends the game.
pub(crate) fn highest_ranked_first(
    world: &GameState,
    seat: PlayerId,
    line: &[ActionBody],
    prices: &Prices,
) -> Option<Vec<ActionBody>> {
    if !remembers(world, seat) {
        return None;
    }
    let opening = play_rank(world, seat, line.first()?)?;
    let (index, highest) = line
        .iter()
        .enumerate()
        .filter_map(|(index, action)| Some((index, play_rank(world, seat, action)?)))
        .reduce(|best, next| if next.1 > best.1 { next } else { best })?;
    if highest <= opening {
        return None;
    }
    let mut moved = line.to_vec();
    let play = moved.remove(index);
    moved.insert(0, play);
    let counter = create_node_counter(moved.len(), None);
    let mut state = world.clone();
    for action in moved.iter().take(index + 1) {
        if line_status(&state, seat, world.turn) != LineStatus::Open {
            return None;
        }
        state = simulate(&state, seat, action, &counter, prices)?.ok()?;
    }
    (line_status(&state, seat, world.turn) != LineStatus::Over).then_some(moved)
}

#[cfg(test)]
mod tests {
    use jackioh_engine::Rng;
    use jackioh_engine::testkit::{Scenario, json, scenario};

    use super::*;
    use crate::config::AI_BUDGET;
    use crate::decide::decide;
    use crate::types::AiOptions;

    const AI: PlayerId = PlayerId::P1;
    const BOOSTING_SESSION: &str = "vainglorious-212";
    /// Another ranked Field Spell, with no memory.
    const UNIT_MASTERY: &str = "vainglorious-210";
    const UNIT: &str = "stand-in (1) 2/2";
    const FIELD_SPELL: &str = "stand-in (1) Field Spell";

    /// The AI beside `backrow` with the mana to play every card of `hand`, each at its rank.
    fn ranked_hand(backrow: &str, hand: &[(&str, i32)]) -> Scenario {
        jackioh_cards::register_all();
        let defs: Vec<&str> = hand.iter().map(|(def, _)| *def).collect();
        let mut s = scenario(json!({
            "seed": "r9686011",
            "turn": 5,
            "p1": { "backrow": [{ "def": backrow, "faceUp": true }], "hand": defs, "mana": 10 },
            "p2": {},
        }));
        let ids: Vec<String> = s.hand(AI).into_iter().map(|card| card.id).collect();
        for (id, (_, rank)) in ids.iter().zip(hand) {
            s.card_mut(id).rank = Some(*rank);
        }
        s
    }

    /// The hand index of the card `decide` plays.
    fn first_played(s: &Scenario) -> usize {
        let mut options = AiOptions {
            rng: Rng::new("r9686011", 0),
            budget: AI_BUDGET,
            should_stop: None,
            wrap_up: None,
        };
        let decision = decide(s.state(), AI, &mut options).expect("the AI is to act");
        let ActionBody::Play { instance_id, .. } = &decision.action else {
            panic!("the AI plays a card, not {:?}", decision.action);
        };
        s.hand(AI)
            .iter()
            .position(|card| card.id == *instance_id)
            .expect("a card of its hand")
    }

    #[test]
    fn r9686011_with_boosting_session_up_the_highest_ranked_card_is_played_first() {
        for ranks in [[3, 8], [8, 3], [6, 7], [2, 9]] {
            let s = ranked_hand(BOOSTING_SESSION, &[(UNIT, ranks[0]), (UNIT, ranks[1])]);
            let highest = usize::from(ranks[1] > ranks[0]);
            assert_eq!(first_played(&s), highest, "ranks {ranks:?}");
        }
    }

    #[test]
    fn r9686011_at_equal_ranks_a_unit_goes_before_another_card() {
        let s = ranked_hand(BOOSTING_SESSION, &[(FIELD_SPELL, 5), (UNIT, 5)]);
        assert_eq!(play_order(&s, &[0, 1]), Some(1));
        let s = ranked_hand(BOOSTING_SESSION, &[(UNIT, 5), (FIELD_SPELL, 5)]);
        assert_eq!(play_order(&s, &[0, 1]), None, "the Unit already leads");
    }

    #[test]
    fn r9686011_with_no_memory_up_the_plan_keeps_its_order() {
        let s = ranked_hand(UNIT_MASTERY, &[(UNIT, 3), (UNIT, 8)]);
        assert_eq!(play_order(&s, &[0, 1]), None);
        let s = ranked_hand(BOOSTING_SESSION, &[(UNIT, 3), (UNIT, 8)]);
        assert_eq!(play_order(&s, &[0, 1]), Some(1));
    }

    #[test]
    fn r9686011_a_reordered_plan_the_engine_refuses_is_left_alone() {
        let mut s = ranked_hand(BOOSTING_SESSION, &[(UNIT, 3), (UNIT, 8)]);
        s.state_mut().players[AI].mana.current = 0;
        assert_eq!(play_order(&s, &[0, 1]), None);
    }

    /// The hand index the plan "play `order`, one a lane" opens with once reordered.
    fn play_order(s: &Scenario, order: &[usize]) -> Option<usize> {
        let ids: Vec<String> = s.hand(AI).into_iter().map(|card| card.id).collect();
        let plan: Vec<ActionBody> = order
            .iter()
            .enumerate()
            .map(|(lane, index)| {
                let spell = s.card(&ids[*index]).def_id == FIELD_SPELL;
                let zone = json!({ "row": if spell { "backrow" } else { "units" }, "lane": lane + 2 });
                serde_json::from_value(json!({ "type": "play", "instanceId": ids[*index], "zone": zone }))
                    .expect("a play")
            })
            .collect();
        let moved = highest_ranked_first(s.state(), AI, &plan, Prices::NONE)?;
        assert_eq!(moved.len(), plan.len());
        let ActionBody::Play { instance_id, .. } = &moved[0] else {
            return None;
        };
        ids.iter().position(|id| id == instance_id)
    }
}
