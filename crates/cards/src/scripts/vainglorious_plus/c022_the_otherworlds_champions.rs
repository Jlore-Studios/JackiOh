//! SPEC §8.19 VG+ #22 The Otherworld's Champions (R9663000, R4, R7781002). Its three champions made in hand in its
//! text's order, a full hand burning the rest; the Radiant face makes each Radiant. `cheapens_in_hand` is the three's
//! "When your turn ends, this costs less" in hand, VG #215.5 Permafrost's. (4) since #9981 (R9981000).

use jackioh_engine::prelude::*;

pub const ID: &str = "vaingloriousplus-022";

const CHAMPIONS: [&str; 3] = [
    "vaingloriousplus-022-1", // Worldspine Wurm
    "vaingloriousplus-022-3", // Vigor
    "vaingloriousplus-022-4", // It That Betrays
];

/// R7781002: at the end of each of its holder's turns, the card in hand costs its declared `step` less, for good.
pub(crate) fn cheapens_in_hand(id: &'static str) -> TriggerDef {
    TriggerDef::new(id, &[GameEventType::TurnEnded], |ctx, event| match event {
        GameEvent::TurnEnded { player, .. } if *player == ctx.controller => {
            vec![set_cost_mod(json_as(json!({
                "target": { "of": "self" },
                "amount": -param(&*ctx, "step"),
                "inHandOnly": true,
            })))]
        }
        _ => vec![],
    })
}

fn champions(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |_ctx| {
            CHAMPIONS
                .into_iter()
                .map(|def_id| add_to_hand(json_as(json!({ "defId": def_id, "radiant": radiant }))))
                .collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: champions(false),
        radiant: champions(true),
    }
}

/// R7781002: the three champions' shared proof, each file's tests calling it with its own id.
#[cfg(test)]
pub(crate) mod proof {
    use crate::testing::*;

    pub(crate) fn costs_less_each_of_its_holders_turns(id: &str, printed: i32) {
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": { "hand": [card_spec(id, radiant), FILLER], "library": filler(6) },
                "p2": { "hand": [FILLER], "library": filler(6) },
            }));
            let price = |s: &Scenario| {
                let card = s.hand(P1).into_iter().find(|card| card.def_id == id).expect("in hand");
                cost_now(s.state(), &card)
            };
            assert_eq!(price(&s), printed);
            s.end_turn();
            assert_eq!(price(&s), printed - 1);
            s.end_turn();
            assert_eq!(price(&s), printed - 1, "the opponent's turn end moves nothing");
            s.end_turn();
            assert_eq!(price(&s), printed - 2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{CHAMPIONS, ID};
    use crate::testing::*;

    fn cast(radiant: bool, held: usize) -> Scenario {
        let mut hand = vec![card_spec(ID, radiant)];
        hand.extend(filler(held).as_array().cloned().unwrap_or_default());
        let mut s = scenario(json!({
            "p1": { "hand": hand, "library": filler(4), "mana": 10 },
            "p2": idle(),
        }));
        s.play(ID, json!({}));
        s
    }

    fn adds_the_three(radiant: bool) {
        let s = cast(radiant, 1);
        let hand = s.hand(P1);
        assert_eq!(def_ids(&hand[1..]), CHAMPIONS);
        assert!(hand[1..].iter().all(|card| card.radiant == radiant));
    }

    #[test]
    fn base_it_adds_the_three_champions() {
        adds_the_three(false);
    }

    #[test]
    fn radiant_it_adds_the_three_champions_radiant() {
        adds_the_three(true);
    }

    #[test]
    fn r4_a_full_hand_burns_the_rest() {
        let s = cast(false, HAND_CAP as usize - 1);
        let hand = s.hand(P1);
        assert_eq!(hand.len(), HAND_CAP as usize);
        assert_eq!(hand.last().map(|card| card.def_id.as_str()), Some(CHAMPIONS[0]));
    }
}
