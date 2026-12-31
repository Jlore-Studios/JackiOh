//! SPEC §8.20 JJ #33 Harbinger.
//! A card on top of the library is drawn as this turn ends, into the next hand (§19.1).

use jackioh_engine::prelude::*;

pub const ID: &str = "jlorejlards-033";

pub fn script() -> CardScripts {
    let base = Script {
        cry: Some(hook(|ctx| {
            let cards = param(&*ctx, "cards");
            vec![choose_pick(json_as(json!({
                "step": "return",
                "from": [{ "zone": "graveyard" }],
                "min": cards,
                "max": cards,
                "prompt": "Choose cards in your graveyard to put on top of your deck",
            })))]
        })),
        resume: IndexMap::from([(
            "return",
            hook(|_ctx| vec![return_to_library_top(ReturnToLibraryTopArgs {})]),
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

    const GOLD: &str = "jlorejlards-003";
    const DIAMONDS: &str = "jlorejlards-004";
    const CARD: &str = "stand-in (1) 1/1";

    /// Its player's library, top first, once this is played and the picks are answered.
    fn library_after(radiant: bool, picks: &[&str]) -> Scenario {
        let mut s = scenario(json!({ "p1": {
            "hand": [{ "def": ID, "radiant": radiant }],
            "library": [CARD, CARD, CARD, CARD, CARD],
            "graveyard": [GOLD, CARD, DIAMONDS],
        } }));
        s.jlards().play(ID, json!({ "zone": 1 })).answer(json!(picks));
        s
    }

    fn top(s: &Scenario, count: usize) -> Vec<String> {
        s.pile("p1", "library").iter().take(count).map(|card| card.def_id.clone()).collect()
    }

    #[test]
    fn base_puts_a_card_on_top_and_it_is_in_the_next_hand() {
        let mut s = library_after(false, &[DIAMONDS]);
        assert_eq!(top(&s, 2), [DIAMONDS, CARD]);
        assert_eq!(s.pile("p1", "graveyard").len(), 2);
        s.end_turn();
        assert_eq!(s.state().players[PlayerId::P1].mana.current, 5, "drawn and cast");
    }

    #[test]
    fn radiant_puts_two_the_first_picked_on_top() {
        let s = library_after(true, &[GOLD, DIAMONDS]);
        assert_eq!(top(&s, 3), [GOLD, DIAMONDS, CARD]);
    }

    #[test]
    fn an_empty_graveyard_asks_nothing() {
        let mut s = scenario(json!({ "p1": { "hand": [ID] } }));
        s.jlards().play(ID, json!({ "zone": 1 }));
        assert!(s.state().pending.is_none());
    }
}
