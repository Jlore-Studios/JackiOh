//! SPEC §8.12 S+ #17 Smoothie (R1420; R3558003, R3566001, R4440006).
//! E8's `fuseRandomInto` with `unfusedOnly`, `asText`: added to a hand, two random Fruit Spells are
//! drawn and their text minted as a definition of its own (R1850000's record), so it stays a Smoothie,
//! no fusion. Played, each Fruit's effect runs in turn, each asking its own targets (R77). The pool
//! excludes both Smoothies (R3566001) and this card (R387); a filled one is not refilled, and its record
//! resets on landing (R215). Radiant Fruits go in Radiant (R469). `script_v0_6_11d` fused them (R767000).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-017";

const FRUITS: i32 = 2;

/// R3566001: the Fruit Spells a Smoothie is filled from.
pub(crate) fn fruit_pool() -> Value {
    json!({
        "tags": ["Fruit"],
        "type": "Spell",
        "excludeDefId": [ID, super::c018_large_smoothie::ID],
    })
}

/// `count` random Fruits: their text it gains (R4440006), or, `as_text` false, fused (R3558003).
fn filled(count: i32, radiant: bool, as_text: bool) -> Script {
    Script {
        enters_hand: Some(hook(move |_ctx| {
            let mut args = json!({
                "into": { "target": { "of": "self" } },
                "query": fruit_pool(),
                "count": count,
                "unfusedOnly": true,
                "radiant": radiant,
            });
            if as_text {
                args["asText"] = json!(true);
            }
            vec![fuse_random_into(json_as(args))]
        })),
        ..Script::default()
    }
}

pub(crate) fn smoothie(count: i32, radiant: bool) -> Script {
    filled(count, radiant, true)
}

/// R767000: through v0.6.11d, `count` Fruits fused into the card (R3558003).
pub(crate) fn smoothie_v0_6_11d(count: i32, radiant: bool) -> Script {
    filled(count, radiant, false)
}

pub fn script() -> CardScripts {
    CardScripts {
        base: smoothie(FRUITS, false),
        radiant: smoothie(FRUITS, true),
    }
}

/// R767000: through v0.6.11d; `KEPT_SCRIPTS` folds those replays.
pub fn script_v0_6_11d() -> CardScripts {
    CardScripts {
        base: smoothie_v0_6_11d(FRUITS, false),
        radiant: smoothie_v0_6_11d(FRUITS, true),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use jackioh_engine::subsystems::fuse::fused_ingredients;
    use jackioh_engine::subsystems::unit_text::unit_text_of;
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::{filler, scenario};

    const P1: PlayerId = PlayerId::P1;
    const FILLER: &str = "core-005";

    /// Fruits that add cards to a hand and ask for no target.
    const ADDING_FRUITS: &[&str] = &[
        "classicplus-058",
        "classicplus-065",
        "classicplus-066",
        "meditative-055",
    ];

    pub(crate) fn handed(seed: &str, id: &str, radiant: bool) -> (Scenario, CardInstance) {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [FILLER], "library": [{ "def": id, "radiant": radiant }, FILLER, FILLER] },
            "p2": { "hand": [FILLER], "library": filler(4) },
        }));
        s.start_turn();
        let card = s
            .hand(P1)
            .into_iter()
            .find(|card| card.def_id != FILLER)
            .expect("it was drawn");
        (s, card)
    }

    /// R4440006: the Fruits whose text `card` gained, in order; it is still `own`.
    pub(crate) fn fruits_in(s: &Scenario, card: &CardInstance, own: &str) -> Vec<String> {
        assert_eq!(card.def_id, own, "it stays itself");
        assert!(fused_ingredients(s.state(), &card.def_id).is_none(), "it is no fusion");
        let gained = unit_text_of(card).expect("a filled Smoothie runs its Fruits' text");
        fused_ingredients(s.state(), &gained.def_id).expect("the Fruits' fusion, minted alone")
    }

    pub(crate) fn gained_text(s: &Scenario, card: &CardInstance) -> String {
        let gained = unit_text_of(card).expect("a filled Smoothie");
        let def = def_of(Some(s.state()), &gained.def_id).clone();
        if gained.radiant {
            def.radiant.text
        } else {
            def.base.text
        }
    }

    pub(crate) fn assert_fruits(s: &Scenario, fruits: &[String], count: usize) {
        assert_eq!(fruits.len(), count, "{fruits:?}");
        for fruit in fruits {
            let def = def_of(Some(s.state()), fruit);
            assert!(def.tags.contains(&Tag::Fruit), "{fruit}");
            assert_eq!(def.type_, CardType::Spell, "{fruit}");
            assert!(set_ships(def.set), "{fruit}");
            assert!(
                ![super::ID, crate::scripts::stinkyscape_plus::c018_large_smoothie::ID].contains(&fruit.as_str()),
                "{fruit}: never a Smoothie"
            );
        }
    }

    #[test]
    fn r3566001_r4440006_added_to_a_hand_it_stays_itself_gains_two_fruits_text_and_keeps_its_price() {
        for n in 0..8 {
            let (s, card) = handed(&format!("r3566001-smoothie-{n}"), ID, false);
            let fruits = fruits_in(&s, &card, ID);
            assert_fruits(&s, &fruits, 2);
            let text = gained_text(&s, &card);
            for fruit in &fruits {
                assert!(text.contains(&crate::card_def(fruit).base.text), "{n}: {fruit}");
            }
            assert_eq!(def_of(Some(s.state()), &card.def_id).name, "Smoothie");
            assert_eq!(effective_cost(s.state(), &card, Default::default()), 3);
        }
    }

    #[test]
    fn r3566001_r4440006_radiant_it_gains_its_fruits_radiant_text() {
        for n in 0..4 {
            let (s, card) = handed(&format!("r3566001-smoothie-radiant-{n}"), ID, true);
            assert!(card.radiant);
            let fruits = fruits_in(&s, &card, ID);
            assert_fruits(&s, &fruits, 2);
            let text = gained_text(&s, &card);
            for fruit in &fruits {
                assert!(text.contains(&crate::card_def(fruit).radiant.text), "{fruit}");
            }
        }
    }

    /// R4440006: its owner's view shows the Fruits' text (`copies`); the opponent's names nothing.
    #[test]
    fn r4440006_its_owner_sees_the_fruits_text_and_the_opponent_sees_none_of_it() {
        let (s, card) = handed("r4440006-view", ID, false);
        let gained = unit_text_of(&card).expect("filled");
        let mine = serde_json::to_value(s.view(P1)).unwrap_or_default();
        let shown = mine["you"]["hand"]
            .as_array()
            .and_then(|hand| hand.iter().find(|entry| entry["instanceId"] == card.id.as_str()).cloned())
            .expect("in its owner's hand");
        assert_eq!(shown["defId"], ID);
        assert_eq!(shown["copies"]["defId"], gained.def_id.as_str());
        let theirs = serde_json::to_value(s.view(PlayerId::P2)).unwrap_or_default();
        assert!(!theirs.to_string().contains(&gained.def_id), "the opponent reads no Fruit");
    }

    /// R4440006: played, it does its Fruits' effects, plays no Fruit and lands as itself, record reset (R215).
    #[test]
    fn r4440006_played_it_does_its_fruits_effects_plays_no_fruit_and_lands_as_a_smoothie() {
        let found = (0..200).find_map(|n| {
            let (s, card) = handed(&format!("r4440006-play-{n}"), ID, false);
            let fruits = fruits_in(&s, &card, ID);
            fruits
                .iter()
                .all(|fruit| ADDING_FRUITS.contains(&fruit.as_str()))
                .then_some((s, card, fruits))
        });
        let (mut s, card, fruits) = found.expect("a seed whose Fruits both add cards");
        s.state_mut().players.p1.mana.current = MAX_MANA;
        let before = s.hand(P1).len();
        s.play(card.id.as_str(), json!({}));
        let played: Vec<String> = s
            .events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::CardPlayed { def_id, .. } => Some(def_id.clone()),
                _ => None,
            })
            .collect();
        for fruit in &fruits {
            assert!(!played.contains(fruit), "{fruit} is not played");
        }
        assert!(played.contains(&ID.to_string()));
        assert!(s.hand(P1).len() > before, "{fruits:?} added cards to the hand");
        let landed = s
            .pile(P1, "graveyard")
            .into_iter()
            .find(|entry| entry.id == card.id)
            .expect("it lands in its owner's graveyard");
        assert_eq!(landed.def_id, ID);
        assert!(unit_text_of(&landed).is_none(), "R215 resets its record");
    }

    #[test]
    fn r767000_the_script_kept_for_v0_6_11d_fuses_its_fruits_into_it() {
        crate::under_kept(ID, super::script_v0_6_11d(), || {
            let (s, card) = handed("r767000-smoothie-kept", ID, false);
            assert_ne!(card.def_id, ID, "a fusion");
            let ingredients = fused_ingredients(s.state(), &card.def_id).expect("a filled Smoothie");
            assert!(ingredients.contains(&ID.to_string()), "{ingredients:?}");
            assert_eq!(ingredients.len(), 3, "{ingredients:?}");
            assert!(unit_text_of(&card).is_none());
        });
    }
}
