//! SPEC §8.13 IA #105 Callback (R4577000).
//! The Death takes the newest Spell in the controller's `played_this_game` log (R4589000; a Field
//! Spell is none, R4589002) and adds it on the face it was played with; no entry, nothing (R129).
//! R8973000: with the numbers printed on it.
//! R9023000: the Spell its Death would copy shows in hand and on the field.

use jackioh_engine::effects::add_to_hand;
use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-105";

const COPIES: i32 = 1;
const RADIANT_COPIES: i32 = 2;

fn last_spell(state: &GameState, player: PlayerId) -> Option<FaceUpPlay> {
    played_this_game(state, player)
        .into_iter()
        .rev()
        .find(|record| record.type_ == CardType::Spell)
}

fn preview() -> PreviewHook {
    condition_hook(|ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        let last = last_spell(ctx.state, ctx.controller);
        let named = last.as_ref().map(|last| (last.def_id.as_str(), last.radiant));
        vec![card_preview(ctx.state, "the last Spell you played", named)]
    })
}

fn callback(copies: i32) -> Script {
    Script {
        death: Some(hook(move |ctx| {
            let copies = param_or(&*ctx, "copies", copies);
            let Some(last) = last_spell(ctx.state, ctx.controller) else {
                return vec![];
            };
            (0..copies)
                .map(|_| {
                    add_to_hand(json_as(json!({
                        "defId": last.def_id.clone(),
                        "radiant": last.radiant,
                        "copiedStamp": last.stamped,
                    })))
                })
                .collect()
        })),
        preview: Some(preview()),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: callback(COPIES),
        radiant: callback(RADIANT_COPIES),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const SPELL: &str = "stand-in (0) Spell";
    const FILLER: &str = "stand-in (0) Spell";

    /// p1 casts a Spell and plays Callback, then p2 kills it (IA #97 in the library keeps the log). p2
    /// kills: a Hit Job of p1's own would be the last Spell (R4589002).
    fn called_back(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "hand": [SPELL, card_spec(ID, radiant)],
                "library": ["infiniteassault-097", FILLER, FILLER],
                "mana": 10,
            },
            "p2": { "hand": [HIT_JOB], "library": crate::filler(3), "mana": 10 },
        }));
        s.play(SPELL, json!({}));
        s.play(ID, json!({ "zone": 1 }));
        s.end_turn();
        let callback = s.unit_at(P1, 1);
        s.play(HIT_JOB, pick::targets(pick::instance(&callback)));
        s
    }

    fn spells_back(s: &Scenario) -> usize {
        s.hand(P1).iter().filter(|card| card.def_id == SPELL).count()
    }

    mod base {
        use super::*;

        #[test]
        fn with_no_spell_played_its_death_adds_nothing() {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [{ "def": ID }],
                    "library": ["infiniteassault-097", FILLER, FILLER],
                    "mana": 10,
                },
                "p2": { "hand": [HIT_JOB], "library": crate::filler(3), "mana": 10 },
            }));
            s.play(ID, json!({ "zone": 1 }));
            s.end_turn();
            let callback = s.unit_at(P1, 1);
            s.play(HIT_JOB, pick::targets(pick::instance(&callback)));
            s.expect_in_zone(&callback, "graveyard");
            assert!(s.hand(P1).is_empty());
        }


        #[test]
        fn r4589002_adds_the_last_spell() {
            let s = called_back(false);
            assert_eq!(spells_back(&s), 1);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4589002_adds_two_copies_of_the_last_spell() {
            let s = called_back(true);
            assert_eq!(spells_back(&s), 2);
        }
    }

    #[test]
    fn r9023000_it_names_the_spell_its_death_then_copies() {
        let label = "the last Spell you played";
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": { "hand": [NETHER, card_spec(ID, radiant), VANILLA], "library": [VANILLA, VANILLA], "mana": 10 },
                "p2": { "hand": [HIT_JOB], "library": crate::filler(3), "mana": 10 },
            }));
            assert_eq!(braced_in_hand(&s, P1, ID), format!("{label} {{—}}"));
            s.play(NETHER, json!({}));
            let named = format!("{label} {{{}}}", card_def(NETHER).name);
            assert_eq!(braced_in_hand(&s, P1, ID), named);
            assert_eq!(braced(&s, P2, ID), "", "an opponent's hand card shows none");
            s.play(ID, json!({ "zone": 1 }));
            s.play(VANILLA, json!({ "zone": 2 }));
            s.end_turn();
            let callback = s.unit_at(P1, 1);
            for viewer in [P1, P2] {
                assert_eq!(braced(&s, viewer, &callback), named, "a Unit played since is no Spell");
            }
            s.play(HIT_JOB, pick::targets(pick::instance(&callback)));
            let copies = s.hand(P1).iter().filter(|card| card.def_id == NETHER).count();
            assert_eq!(copies, if radiant { 2 } else { 1 });
        }
    }

    #[test]
    fn r8973000_the_copies_keep_the_numbers_of_the_spell_played() {
        crate::register_all();
        for (radiant, copies) in [(false, 1), (true, 2)] {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [crate::JOLT, card_spec(ID, radiant)],
                    "library": ["infiniteassault-097", FILLER, FILLER],
                    "mana": 10,
                },
                "p2": { "hand": [HIT_JOB], "library": crate::filler(3), "mana": 10 },
            }));
            let jolt = crate::numbered_jolt(&mut s, crate::JOLT);
            s.play(&jolt, pick::targets(pick::hero(P2)));
            s.play(ID, json!({ "zone": 1 }));
            s.end_turn();
            let callback = s.unit_at(P1, 1);
            s.play(HIT_JOB, pick::targets(pick::instance(&callback)));
            let back: Vec<_> = s.hand(P1).into_iter().filter(|card| card.def_id == crate::JOLT).collect();
            assert_eq!(back.len(), copies);
            for copy in &back {
                crate::expect_numbers(copy, Some(4));
            }
        }
    }
}
