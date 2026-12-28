//! SPEC §8.12 S+ #158 Quick Chaos (§6.2, R1420, R3535000, R3557005, R4783025, R635).
//! Cast on draw (`StaticFlags.cast_on_draw`): `cast_random` draws one collectible Spell of the shipped sets
//! (tokens out, R380, R382, R1420), never this card (R387), and casts it free (R70), every choice random
//! (R3557005); the Radiant face casts it Radiant. R4783025: the base face then discards `discards` random cards
//! of its own hand (R682) once the Spell resolved (`tunedOn`, R1431). `script_v0_6_13h` discards nothing and
//! declares no numbers (R767000).

use jackioh_engine::effects::{CastRandomArgs, CastRandomCount, CastRandomQuery, cast_random};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-158";

const CASTS: i32 = 1;

fn quick_chaos(radiant: bool, discards: bool) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            cast_on_draw: Some(true),
            ..StaticFlags::default()
        }),
        cry: Some(hook(move |ctx| {
            let mut effects = vec![cast_random(CastRandomArgs {
                query: CastRandomQuery::Fixed(json_as(json!({ "type": [CardType::Spell] }))),
                count: Some(CastRandomCount::Fixed(CASTS)),
                radiant: Some(radiant),
                target_enemies: None,
                afterward: None,
            })];
            if discards {
                // R4783025, R682: random cards of the caster's own hand, after the Spell's cast.
                effects.push(discard_random(json_as(json!({ "count": param(&*ctx, "discards") }))));
            }
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: quick_chaos(false, true),
        radiant: quick_chaos(true, false),
    }
}

/// R767000: replays through v0.6.13h, where the base face discarded nothing.
pub fn script_v0_6_13h() -> CardScripts {
    CardScripts {
        base: quick_chaos(false, false),
        radiant: quick_chaos(true, false),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::{ID, script_v0_6_13h};

    const SEEDS: usize = 12;

    fn drawn(seed: &str, radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [FILLER, FILLER, FILLER], "library": [card_spec(ID, radiant), FILLER, FILLER], "field": ["core-019"] },
            "p2": { "hand": [FILLER], "field": ["core-019"], "library": filler(4) },
        }));
        s.start_turn();
        s
    }

    fn casts(s: &Scenario) -> Vec<String> {
        s.events()
            .iter()
            .filter(|event| event.event_type().as_str() == "cardPlayed")
            .map(crate::js)
            .filter_map(|event| event["defId"].as_str().map(str::to_string))
            .collect()
    }

    fn discards(s: &Scenario) -> Vec<String> {
        s.events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::Discarded {
                    instance_id,
                    owner: PlayerId::P1,
                    ..
                } => Some(instance_id.clone()),
                _ => None,
            })
            .collect()
    }

    /// The hand less what the turn's draw added after `ID` resolved: its Spell may leave none to discard.
    fn held_as_it_resolved(s: &Scenario) -> Vec<String> {
        let events: Vec<Value> = s.events().iter().map(crate::js).collect();
        let resolved = |event: &Value| event["type"] == "cardResolved" && event["defId"] == ID;
        let after = events.iter().rposition(resolved).map_or(&[][..], |at| &events[at..]);
        let drawn = |id: &str| after.iter().any(|event| event["type"] == "addedToHand" && event["instanceId"] == id);
        s.hand(P1).iter().map(|card| card.id.clone()).filter(|id| !drawn(id)).collect()
    }

    /// The draw of `seed` on today's script and on the one kept for v0.6.13h: each run's discards, and the kept
    /// run's hand.
    fn both_runs(seed: &str, radiant: bool) -> (Vec<String>, Vec<String>, Option<Vec<String>>) {
        let (kept, held) = crate::under_kept(ID, script_v0_6_13h(), || {
            let s = drawn(seed, radiant);
            let held = held_as_it_resolved(&s);
            let going = s.state().active == P1 && !held.is_empty();
            (discards(&s), going.then_some(held))
        });
        (discards(&drawn(seed, radiant)), kept, held)
    }

    #[test]
    fn r3557005_a_random_spell_is_cast_and_no_prompt_opens() {
        crate::register_all();
        for n in 0..10 {
            let mut s = drawn(&format!("r3557005-{n}"), false);
            s.expect_in_zone(ID, "graveyard");
            assert!(s.state().pending.is_none(), "{n}: nothing paused");
            let cast = casts(&s);
            assert!(cast.iter().any(|id| id == ID), "{n}: it was cast on draw");
            let others: Vec<&String> = cast.iter().filter(|id| id.as_str() != ID).collect();
            // The one random Spell is the first cast; a Spell that casts others leaves cards played behind it.
            assert!(!others.is_empty(), "{n}: one random Spell");
            let def = catalog::def_of(None, others[0]);
            assert_eq!(def.type_, CardType::Spell);
            assert!(!def.token);
            assert_ne!(def.id, ID);
        }
    }

    /// R4783025: against the kept script, the base face discards one card more, from the hand that Spell left.
    #[test]
    fn r4783025_the_base_face_discards_a_random_card_of_its_hand_once_its_spell_has_resolved() {
        crate::register_all();
        let mut watched = 0;
        for n in 0..SEEDS {
            let (now, kept, held) = both_runs(&format!("r4783025-{n}"), false);
            let Some(held) = held else {
                continue;
            };
            watched += 1;
            assert_eq!(now.len(), kept.len() + 1, "{n}: one discard more: {now:?} against {kept:?}");
            assert_eq!(now[..kept.len()], kept[..], "{n}: the Spell's own discards come first");
            assert!(held.contains(&now[kept.len()]), "{n}: {} is no card of {held:?}", now[kept.len()]);
        }
        assert!(watched * 2 >= SEEDS, "PREMISE: most draws leave the turn going with a hand: {watched}");
    }

    #[test]
    fn r4783025_the_discard_is_its_declared_number() {
        let s = scenario(json!({ "p1": { "hand": [ID, FILLER] } }));
        let held = s.card(ID).clone();
        let discards = param_value(s.state(), Some(&held), "discards", ParamValueOptions::default());
        assert_eq!(discards, 1);
    }

    mod radiant {
        use super::*;

        #[test]
        fn the_radiant_face_casts_a_radiant_spell() {
            crate::register_all();
            let s = drawn("r3557005-radiant", true);
            assert_no_prompt(&s);
            let cast: Vec<CardInstance> = s
                .events()
                .iter()
                .filter(|event| event.event_type().as_str() == "cardPlayed")
                .map(crate::js)
                .filter_map(|event| event["instanceId"].as_str().and_then(|id| find_instance(s.state(), id).cloned()))
                .collect();
            assert!(cast.iter().any(|card| card.def_id != ID), "a random Spell was cast");
            assert!(cast.iter().all(|card| card.radiant), "every card cast is Radiant: {cast:?}");
        }

        #[test]
        fn r4783025_the_radiant_face_discards_nothing_of_its_own() {
            crate::register_all();
            for n in 0..SEEDS {
                let (now, kept, _) = both_runs(&format!("r4783025-radiant-{n}"), true);
                assert_eq!(now, kept, "{n}: only the Spell's discards");
            }
        }
    }

    /// R767000: the kept script under its v0.6.13h definition, which declared no numbers.
    mod kept_v0_6_13h {
        use super::*;

        #[test]
        fn r767000_r3557005_its_base_face_cast_a_random_spell_and_discarded_nothing_of_its_own() {
            crate::under_kept_as(
                ID,
                script_v0_6_13h(),
                |def| def.params = None,
                || {
                    for n in 0..3 {
                        let mut s = drawn(&format!("r767000-158-{n}"), false);
                        s.expect_in_zone(ID, "graveyard");
                        assert!(s.state().pending.is_none(), "{n}: nothing paused");
                        assert!(casts(&s).iter().any(|id| id != ID), "{n}: a random Spell was cast");
                    }
                },
            );
        }
    }
}
