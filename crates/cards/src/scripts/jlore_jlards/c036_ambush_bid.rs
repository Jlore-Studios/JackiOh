//! SPEC §8.20 JJ #36 Ambush Bid (R10372000).
//! The copy is a new card of the Trap's controller: no pile loses it.

use jackioh_engine::prelude::*;

pub const ID: &str = "jlorejlards-036";

/// A copy of what the enemy just bought with mana, Radiant if theirs is or if `radiant`.
fn copies_it(radiant: bool) -> Script {
    let trigger = TriggerDef::new("ambush-bid", &[GameEventType::Bought], move |ctx, event| {
        let Some(bought) = mana_purchase(ctx.state, event) else {
            return vec![];
        };
        vec![gain_card(GainCardArgs {
            def_id: bought.def_id.to_string(),
            radiant: Some(radiant || bought.radiant),
            ..GainCardArgs::default()
        })]
    })
    .with_when(|ctx, event| {
        mana_purchase(ctx.state, event).is_some_and(|bought| bought.player != ctx.controller)
    });
    Script { triggers: vec![trigger], ..Script::default() }
}

pub fn script() -> CardScripts {
    CardScripts { base: copies_it(false), radiant: copies_it(true) }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const WARE: &str = "stand-in (2) 1/1";

    /// The mode with this set for the first player and the second to play.
    fn set(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "backrow": [{ "def": ID, "radiant": radiant }] },
            "p2": { "mana": 9 },
            "active": "p2",
        }));
        s.jlards().stock(WARE, 5);
        s
    }

    /// The copies in its controller's graveyard, each with whether it is Radiant.
    fn copies(s: &Scenario) -> Vec<bool> {
        let graveyard = s.pile("p1", "graveyard");
        graveyard.iter().filter(|card| card.def_id == WARE).map(|card| card.radiant).collect()
    }

    #[test]
    fn base_copies_what_the_enemy_buys_as_it_was_bought() {
        for bought_radiant in [false, true] {
            let mut s = set(false);
            s.buy(WARE, bought_radiant);
            assert_eq!(copies(&s), [bought_radiant]);
            assert_eq!(
                jackioh_engine::jlards::shop::pile_by_id(s.state(), WARE).map(|pile| pile.left),
                Some(4)
            );
            s.expect_in_zone(ID, "graveyard");
        }
    }

    #[test]
    fn radiant_makes_the_copy_radiant() {
        let mut s = set(true);
        s.buy(WARE, false);
        assert_eq!(copies(&s), [true]);
    }

    #[test]
    fn r10372000_a_purchase_with_prophet_does_not_reveal_it() {
        let mut s = set(false);
        s.set_valor(PlayerId::P2, 0, 99);
        let prophet = s.state().jlards.as_ref().expect("the mode").piles.iter();
        let pile = prophet
            .filter(|pile| pile.kind == jackioh_engine::jlards::PileKind::Prophet)
            .map(|pile| pile.id.clone())
            .next()
            .expect("a Prophet pile");
        s.buy(&pile, false);
        assert!(s.backrow("p1", 1).is_some(), "still set");
    }

    #[test]
    fn its_controllers_own_purchase_does_not_reveal_it() {
        let mut s = scenario(json!({ "p1": { "backrow": [ID], "hand": [FILLER], "mana": 9 } }));
        s.jlards().stock(WARE, 5).buy(WARE, false);
        assert!(s.backrow("p1", 1).is_some());
        assert_eq!(copies(&s).len(), 1, "the one bought");
    }
}
