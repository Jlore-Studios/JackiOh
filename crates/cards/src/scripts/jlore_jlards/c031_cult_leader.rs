//! SPEC §8.20 JJ #31 Cult Leader.
//! `take_from_pile` (R10372001). The price is only looked at: what is left after paying for this is what counts.

use jackioh_engine::prelude::*;

pub const ID: &str = "jlorejlards-031";

pub fn script() -> CardScripts {
    let base = Script {
        cry: Some(hook(|_ctx| {
            vec![choose_pile(ChoosePileArgs {
                step: "take".to_string(),
                kinds: Some(vec![PileKind::Draft]),
                affordable: Some(true),
                prompt: Some("Choose a draft pile to take from".to_string()),
                data: None,
            })]
        })),
        resume: IndexMap::from([(
            "take",
            hook(|ctx| {
                vec![take_from_pile(TakeFromPileArgs {
                    pile: None,
                    copies: param(&*ctx, "copies"),
                    steal_the_rest: Some(true),
                })]
            }),
        )]),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const CHEAP: &str = "stand-in (2) 1/1";
    const DEAR: &str = "stand-in (4) 1/1";
    const COST: i32 = 5;

    /// The mode with this in hand and `left` mana once it is paid for, a pile of `copies` CHEAP and one of DEAR.
    fn game(radiant: bool, left: i32, copies: i32, enemy: Value) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }], "mana": COST + left },
            "p2": enemy,
        }));
        s.jlards();
        // The dealt draft piles are out of the way, so the offer is these two.
        for pile in &mut s.state_mut().jlards.as_mut().expect("the mode").piles {
            pile.left = 0;
        }
        s.stock(CHEAP, copies).stock(DEAR, 3);
        s
    }

    fn left_of(s: &Scenario, pile: &str) -> i32 {
        jackioh_engine::jlards::shop::pile_by_id(s.state(), pile).expect("a pile").left
    }

    fn held(s: &Scenario, def_id: &str) -> usize {
        s.hand("p1").iter().filter(|card| card.def_id == def_id).count()
    }

    #[test]
    fn base_takes_a_copy_it_has_the_mana_for_and_pays_nothing() {
        let mut s = game(false, 3, 3, json!({}));
        s.play(ID, json!({ "zone": 1 }));
        assert_eq!(s.prompt_modes(), [CHEAP], "the (4) pile is out of reach");
        s.answer(pick::mode(CHEAP));
        assert_eq!((held(&s, CHEAP), left_of(&s, CHEAP)), (1, 2));
        s.expect_mana("p1", 3);
        assert_eq!(jackioh_engine::jlards::buys_of(s.state(), PlayerId::P1), 1);
    }

    #[test]
    fn radiant_takes_two_copies() {
        let mut s = game(true, 4, 3, json!({}));
        s.play(ID, json!({ "zone": 1 }));
        assert_eq!(s.prompt_modes().len(), 2);
        s.answer(pick::mode(DEAR));
        assert_eq!((held(&s, DEAR), left_of(&s, DEAR)), (2, 1));
    }

    #[test]
    fn the_last_copy_brings_the_enemys_with_it() {
        for radiant in [false, true] {
            let enemy = json!({ "hand": [CHEAP, DEAR], "library": [CHEAP], "graveyard": [CHEAP] });
            let mut s = game(radiant, 2, 1, enemy);
            s.play(ID, json!({ "zone": 1 })).answer(pick::mode(CHEAP));
            assert_eq!((held(&s, CHEAP), left_of(&s, CHEAP)), (4, 0));
            let enemys = jackioh_engine::jlards::owned_cards_of(s.state(), PlayerId::P2);
            assert_eq!(enemys.iter().map(|card| card.def_id.as_str()).collect::<Vec<_>>(), [DEAR]);
        }
    }

    #[test]
    fn a_pile_that_is_not_emptied_leaves_the_enemys_copies() {
        let mut s = game(false, 2, 2, json!({ "hand": [CHEAP] }));
        s.play(ID, json!({ "zone": 1 })).answer(pick::mode(CHEAP));
        assert_eq!((held(&s, CHEAP), s.hand("p2").len()), (1, 1));
    }

    #[test]
    fn with_no_pile_in_reach_it_asks_nothing() {
        let mut s = game(false, 1, 2, json!({}));
        s.play(ID, json!({ "zone": 1 }));
        assert!(s.state().pending.is_none());
    }
}
