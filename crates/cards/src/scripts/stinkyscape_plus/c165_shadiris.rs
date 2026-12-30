//! SPEC §8.12 S+ #165 Shadiris (§2.4, §6.3 Cast, R70, R113, R129, R1420, R1748003, R1840002, R1, R5691005,
//! R767000, R5691008). Two `castNew` effects of S+ #68 Shadiris Visions, free and in order (R70), each opening its own
//! Discover over the Spells of the caster's library and resolving before the next (R113); a deck with no
//! Spell offers nothing (R129) and the Cry goes on. Until #10343
//! (`script_before_10343`) it then gained Resources `gainResources` rolls (R1840002), each rolled as gained, a full
//! hand burning it (§2.4).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-165";

const VISIONS: &str = "stinkyscapeplus-068";
const CASTS: i32 = 2;
/// Before issue #10343.
const RESOURCES: i32 = 2;
/// Before issue #5691 (R5691008).
const RESOURCES_BEFORE_5691: i32 = 3;

fn shadiris(radiant: bool, resources: Option<i32>) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let visions = CastNewArgs {
                def: CastNewDef::Def(CastDef {
                    def_id: VISIONS.to_string(),
                    radiant: Some(radiant),
                }),
                radiant: None,
                how: CastHow::default(),
            };
            // R3558008: one `castNew` per cast, never one cast of doubled strength: each asks its own targets.
            let mut effects = cast_new_times(visions, param_or(&*ctx, "casts", CASTS));
            if let Some(resources) = resources {
                effects.push(gain_resources(GainResourcesArgs {
                    count: param_or(&*ctx, "resources", resources),
                    radiant: radiant.then_some(true),
                    ..GainResourcesArgs::default()
                }));
            }
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: shadiris(false, None),
        radiant: shadiris(true, None),
    }
}

/// R767000: before #10343, with its Resources.
pub fn script_before_10343() -> CardScripts {
    CardScripts {
        base: shadiris(false, Some(RESOURCES)),
        radiant: shadiris(true, Some(RESOURCES)),
    }
}

/// R767000: before #5691.
pub fn script_before_5691() -> CardScripts {
    CardScripts {
        base: shadiris(false, Some(RESOURCES_BEFORE_5691)),
        radiant: shadiris(true, Some(RESOURCES_BEFORE_5691)),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    const SPELL_A: &str = "core-088"; // Twisting Nether: a Spell for Visions to find
    const SPELL_B: &str = "core-035"; // Lunar Eclipse: another
    const UNIT: &str = "stand-in (1) 1/1"; // a card that is no Spell
    const VISIONS: &str = "stinkyscapeplus-068"; // Shadiris Visions: the Spell the Cry casts

    fn board(radiant: bool, library: Value) -> Scenario {
        scenario(json!({
            "seed": "shadiris",
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "library": library, "mana": 10 },
            "p2": { "hand": [FILLER], "library": [FILLER, FILLER] },
        }))
    }

    fn offered(s: &Scenario) -> Vec<String> {
        must(s.state().pending.clone(), "an open prompt")
            .options
            .iter()
            .filter_map(|option| match &option.selection {
                Selection::Instance { instance_id } => Some(instance_id.clone()),
                _ => None,
            })
            .collect()
    }

    fn copies(s: &Scenario) -> Vec<CardInstance> {
        s.hand(P1)
            .into_iter()
            .filter(|card| card.def_id == SPELL_A || card.def_id == SPELL_B)
            .collect()
    }

    fn visions_casts(s: &Scenario) -> usize {
        s.events()
            .iter()
            .filter(|event| matches!(event, GameEvent::CardPlayed { def_id, .. } if def_id == VISIONS))
            .count()
    }

    #[test]
    fn casts_visions_twice_each_with_its_own_discover_and_gains_no_resource() {
        crate::register_all();
        let mut s = board(false, json!([SPELL_A, SPELL_B, UNIT, UNIT]));
        s.play(ID, json!({}));
        let first = offered(&s);
        assert_eq!(first.len(), 2, "both Spells of the deck are offered");
        s.answer(json!(first[0]));
        // Its copy is in the hand, and the second cast now asks for its own pick before anything else.
        assert_eq!(copies(&s).len(), 1);
        let second = offered(&s);
        assert_eq!(
            second.len(),
            2,
            "the pick stays in the deck, so the second Discover offers it again"
        );
        s.answer(json!(second[1]));
        assert_no_prompt(&s);
        assert_eq!(copies(&s).len(), 2, "two casts, two copies");
        assert_eq!(visions_casts(&s), 2);
        // The originals stay in the deck (R57).
        let library = s.pile(P1, "library");
        assert_eq!(library.iter().filter(|card| card.def_id == SPELL_A).count(), 1);
        assert_eq!(library.iter().filter(|card| card.def_id == SPELL_B).count(), 1);
        assert!(resources_in_hand(&s, P1).is_empty(), "none since issue #10343");
        assert!(copies(&s).iter().all(|card| !card.radiant && card.cost_mod == 0));
    }

    #[test]
    fn the_same_spell_may_be_picked_twice() {
        crate::register_all();
        let mut s = board(false, json!([SPELL_A, UNIT, UNIT]));
        s.play(ID, json!({}));
        let first = offered(&s);
        assert_eq!(first.len(), 1);
        s.answer(json!(first[0]));
        let second = offered(&s);
        assert_eq!(second, first, "the one Spell is offered again");
        s.answer(json!(second[0]));
        assert_eq!(copies(&s).iter().filter(|card| card.def_id == SPELL_A).count(), 2);
    }

    #[test]
    fn radiant_casts_radiant_visions_twice() {
        crate::register_all();
        let mut s = board(true, json!([SPELL_A, SPELL_B, UNIT]));
        s.play(ID, json!({}));
        let first = offered(&s);
        s.answer(json!(first[0]));
        let second = offered(&s);
        s.answer(json!(second[0]));
        assert_no_prompt(&s);
        // Radiant Visions: each copy is Radiant and costs (1) less.
        let made = copies(&s);
        assert_eq!(made.len(), 2);
        assert!(made.iter().all(|card| card.radiant && card.cost_mod == -1));
        assert!(resources_in_hand(&s, P1).is_empty());
    }

    #[test]
    fn r129_a_spell_less_deck_offers_nothing() {
        crate::register_all();
        for radiant in [false, true] {
            let mut s = board(radiant, json!([UNIT, UNIT, UNIT]));
            s.play(ID, json!({}));
            assert_no_prompt(&s);
            assert!(copies(&s).is_empty());
            assert!(resources_in_hand(&s, P1).is_empty());
        }
    }

    #[test]
    fn r767000_r5691008_the_script_kept_before_issue_10343_gains_two_resources_of_its_face_after_the_casts() {
        crate::register_all();
        for radiant in [false, true] {
            crate::under_kept(ID, super::script_before_10343(), || {
                let mut s = board(radiant, json!([SPELL_A, UNIT, UNIT]));
                s.play(ID, json!({}));
                for _ in 0..2 {
                    assert!(resources_in_hand(&s, P1).is_empty(), "the Resources wait for both casts");
                    let first = offered(&s)[0].clone();
                    s.answer(json!(first));
                }
                let resources = resources_in_hand(&s, P1);
                assert_eq!(resources.len(), 2);
                assert!(resources.iter().all(|card| card.radiant == radiant));
            });
        }
    }

    #[test]
    fn r5691008_the_script_kept_before_issue_5691_gains_three_resources() {
        crate::register_all();
        crate::under_kept_as(ID, super::script_before_5691(), crate::undeclared(&["casts", "resources"]), || {
            let mut s = board(false, json!([UNIT, UNIT, UNIT]));
            s.play(ID, json!({}));
            assert_eq!(resources_in_hand(&s, P1).len(), 3);
        });
    }
}
