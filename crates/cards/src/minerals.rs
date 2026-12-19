//! The Minerals' Disenchant (S+ #44 to #50, R7867001): "Disenchant: Cast this on a random Unit in your deck",
//! a graveyard trigger on the card's own `disenchanted` (R7760020) that runs its face's effects on one Unit
//! card of its controller's deck (`on_random_deck_unit`).

use jackioh_engine::prelude::*;

/// A Mineral's effects, aimed at `target` (`{ "of": "chosen" }` from its hand, `{ "of": "instance", … }` in
/// the deck), and whether it runs in the deck (where a part that means nothing on a deck card is left out).
pub(crate) type MineralEffects = Arc<dyn Fn(&EffectContext<'_>, Value, bool) -> Vec<Effect> + Send + Sync>;

/// The target a Mineral's effects take as cast from its hand.
pub(crate) fn chosen() -> Value {
    json!({ "of": "chosen" })
}

/// R7867001: when this card is Disenchanted, its effects on a random Unit card of its controller's deck.
pub(crate) fn disenchant_cast(key: &'static str, effects: MineralEffects) -> TriggerDef {
    TriggerDef::new(key, &[GameEventType::Disenchanted], move |ctx, event| {
        let own = disenchanted_card(event)
            .is_some_and(|(_, id)| ctx.self_.as_ref().is_some_and(|card| card.id == id));
        if !own {
            return Vec::new();
        }
        let effects = effects.clone();
        vec![on_random_deck_unit(Arc::new(
            move |ctx: &mut EffectContext<'_>, id: &str| {
                effects(ctx, json!({ "of": "instance", "instanceId": id }), true)
            },
        ))]
    })
}

/// The Minerals' Disenchant tests' board (R7867001).
#[cfg(test)]
pub(crate) mod testing {
    use crate::testing::*;

    /// The deck's one Unit card: a 1-mana 4/4 with no text.
    pub(crate) const DECK_UNIT: &str = "stand-in (1) 4/4";

    /// p1 Disenchants `mineral` (Radiant on `radiant`) from its hand, `deck` its library.
    pub(crate) fn disenchanted(mineral: &str, radiant: bool, deck: Value) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "hand": [card_spec(mineral, radiant), FILLER], "library": deck },
            "p2": { "hand": [FILLER], "library": filler(4) },
        }));
        s.disenchant(mineral);
        s.expect_in_zone(mineral, "graveyard");
        s
    }

    /// A deck of Stockpiles around one `DECK_UNIT`.
    pub(crate) fn one_unit_deck() -> Value {
        json!([FILLER, DECK_UNIT, FILLER])
    }

    /// The deck's `DECK_UNIT`, as it stands; R440: no event of the Disenchant names it.
    pub(crate) fn the_deck_unit(s: &Scenario) -> CardInstance {
        let unit = must(
            s.pile(P1, "library")
                .into_iter()
                .find(|card| card.def_id == DECK_UNIT),
            "the deck's Unit",
        );
        let named: Vec<Value> = s
            .last_events()
            .iter()
            .map(js)
            .filter(|event| event["instanceId"] == json!(unit.id))
            .collect();
        assert!(named.is_empty(), "R440: a deck card changes silently: {named:?}");
        unit
    }

    /// R7867001: with no Unit in the deck, the Disenchant changes no card there and reports nothing but itself.
    pub(crate) fn no_unit_changes_nothing(mineral: &str, radiant: bool) {
        let mut s = disenchanted(mineral, radiant, filler(3));
        for card in nonempty(s.pile(P1, "library"), "the deck") {
            assert_eq!(
                (card.buffs.attack, card.buffs.health),
                (0, 0),
                "radiant {radiant}"
            );
            assert!(
                card.granted_keywords.is_empty(),
                "radiant {radiant}: {:?}",
                card.granted_keywords
            );
        }
        s.expect_events(json!(["disenchanted"]));
    }

    /// The kinds of the keywords `card` was given, in order.
    pub(crate) fn granted_kinds(card: &CardInstance) -> Vec<KeywordKind> {
        card.granted_keywords.iter().map(Keyword::kind).collect()
    }
}
