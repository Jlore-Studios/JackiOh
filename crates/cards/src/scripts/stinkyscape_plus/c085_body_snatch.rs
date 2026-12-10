//! SPEC §8.12 S+ #85 Body Snatch (R1420, R3535000).
//! A declared target: any Unit on either side (R81). `transform` rewrites it in place into S+ #76.1 Ayy, the
//! base token, no Cry (R691); an Immutable Unit, Indestructible included (R4353000), may be targeted and is
//! left as is (R4353001, R23). A Transform keeps the replaced card's position, so the base face then switches
//! the new Ayy to Defense Position (`switch_position_of`, no exertion spent, R20); the Radiant face leaves it
//! (R3557003: both faces make the base Ayy).

use std::sync::Arc;

use jackioh_engine::effects::{switch_position_of, transform};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-085";

const AYY: &str = "stinkyscapeplus-076-1";

fn snatch(defense: bool) -> Script {
    Script {
        targets: vec![TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit"] }))],
        cry: Some(hook(move |ctx| {
            let mut effects = vec![transform(json_as(json!({ "target": { "of": "chosen" }, "defId": AYY })))];
            let old = match ctx.targets.first() {
                Some(Selection::Instance { instance_id }) => find_instance(&*ctx.state, instance_id).cloned(),
                _ => None,
            };
            if let (true, Some(old)) = (defense, old) {
                let slot = slot_of(&*ctx.state, &old);
                effects.push(for_each_card(ForEachCardArgs {
                    cards: Arc::new(move |now: &mut EffectContext<'_>| {
                        slot.and_then(|slot| card_at(&*now.state, slot).cloned())
                            .filter(|card| card.def_id == AYY && card.id != old.id)
                            .map(|card| vec![card.id])
                            .unwrap_or_default()
                    }),
                    each: Arc::new(|instance_id: &str| {
                        switch_position_of(json_as(json!({
                            "target": { "of": "instance", "instanceId": instance_id },
                            "to": "DEF",
                        })))
                    }),
                }));
            }
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: snatch(true),
        radiant: snatch(false),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::{AYY, ID};

    const BODY: &str = "core-019";

    fn board(radiant: bool, target: Value) -> Scenario {
        scenario(json!({
            "seed": "body-snatch",
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "library": filler(3), "mana": 10 },
            "p2": { "hand": [FILLER], "field": [target], "library": filler(4) },
        }))
    }

    #[test]
    fn r3557003_base_turns_the_unit_into_an_ayy_in_defense_position() {
        crate::register_all();
        let mut s = board(false, json!({ "def": BODY, "lane": 1 }));
        let old = s.unit_at(P2, 1).id;
        s.play(ID, pick::targets(pick::id(&old)));
        let ayy = s.unit(P2, 1).expect("an Ayy stands there");
        assert_eq!(ayy.def_id, AYY);
        assert_ne!(ayy.id, old.clone());
        assert_eq!(ayy.position, Some(Position::Def));
        assert!(!ayy.radiant);
    }

    #[test]
    fn r3557003_radiant_keeps_the_position_the_unit_had() {
        crate::register_all();
        let mut s = board(true, json!({ "def": BODY, "lane": 1 }));
        let old = s.unit_at(P2, 1).id;
        let before = s.card(&old).position;
        s.play(ID, pick::targets(pick::id(&old)));
        let ayy = s.unit(P2, 1).expect("an Ayy stands there");
        assert_eq!(ayy.def_id, AYY);
        assert_eq!(ayy.position, before);
    }

    #[test]
    fn r81_an_own_unit_is_a_target_and_becomes_an_ayy() {
        crate::register_all();
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "seed": "body-snatch-own",
                "p1": {
                    "hand": [{ "def": ID, "radiant": radiant }, FILLER],
                    "field": [{ "def": BODY, "lane": 1 }],
                    "library": filler(3),
                    "mana": 10,
                },
                "p2": { "hand": [FILLER], "library": filler(4) },
            }));
            let own = s.unit_at(P1, 1).id;
            let before = s.card(&own).position;
            assert!(pick::instance_ids(&s.play_targets(ID)).contains(&own), "radiant {radiant}");
            s.play(ID, pick::targets(pick::id(&own)));
            let ayy = s.unit(P1, 1).expect("an Ayy stands there");
            assert_eq!((ayy.def_id.as_str(), ayy.controller), (AYY, P1), "radiant {radiant}");
            let position = if radiant { before } else { Some(Position::Def) };
            assert_eq!(ayy.position, position, "radiant {radiant}");
        }
    }

    #[test]
    fn r3557003_a_radiant_target_makes_a_base_ayy() {
        crate::register_all();
        for radiant in [false, true] {
            // A stand-in, since Midrange Menace's Radiant face is Immutable and a Transform leaves it be.
            let mut s = board(radiant, json!({ "def": VANILLA, "lane": 1, "radiant": true }));
            let old = s.unit_at(P2, 1).id;
            assert!(s.card(&old).radiant, "the premise: a Radiant target");
            s.play(ID, pick::targets(pick::id(&old)));
            let ayy = s.unit(P2, 1).expect("an Ayy stands there");
            assert_eq!(ayy.def_id, AYY, "radiant {radiant}");
            assert!(!ayy.radiant, "radiant {radiant}: the base Ayy");
        }
    }

    #[test]
    fn r4353001_an_immutable_unit_may_be_its_target_and_the_transform_leaves_it_as_it_is() {
        crate::register_all();
        let mut s = board(false, json!({ "def": ROCK, "lane": 1, "radiant": true }));
        let rock = s.card(ROCK).clone();
        s.play(ID, pick::targets(pick::id(&rock.id)));
        assert_eq!(s.unit(P2, 1).map(|unit| unit.id), Some(rock.id));
        assert!(!s.events().iter().any(|event| event.event_type() == GameEventType::Transformed));
    }

    #[test]
    fn r4353000_an_indestructible_unit_is_immutable_innately_and_the_transform_leaves_it_as_it_is() {
        crate::register_all();
        // The base Rock prints Indestructible alone.
        let mut s = board(false, json!({ "def": ROCK, "lane": 1 }));
        let rock = s.card(ROCK).clone();
        s.play(ID, pick::targets(pick::id(&rock.id)));
        assert_eq!(s.unit(P2, 1).map(|unit| (unit.id, unit.def_id)), Some((rock.id, ROCK.to_string())));
        assert!(!s.events().iter().any(|event| event.event_type() == GameEventType::Transformed));
    }
}
