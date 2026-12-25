//! SPEC §8.13 IA #113 Rerun (R8853000, R4577000, R7239000).
//! The last `COUNT` Spells of the controller's `played_this_game` log (R4589000), never a Rerun
//! (R4589002), oldest first, each cast new on the face it was played with (`cast_new`, R57, R8973000) with
//! every choice random (R452); a random cast inside a cast is capped by `RANDOM_CAST_CHAIN_CAP`.

use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-113";

const COUNT: i32 = 3;
/// R767000: before the catalog declared it (R7239000).
const RADIANT_COUNT: i32 = 4;

fn rerun(count: i32) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let view: &EffectContext = ctx;
            let mut spells: Vec<_> = played_this_game(&*view.state, view.controller)
                .into_iter()
                .filter(|record| record.type_ == CardType::Spell && record.def_id != ID)
                .collect();
            let count = usize::try_from(param_or(view, "spells", count)).unwrap_or(0);
            if spells.len() > count {
                spells.drain(..spells.len() - count);
            }
            spells
                .into_iter()
                .map(|record| {
                    let copied = CopiedCard::of_play(&record);
                    cast_new(CastNewArgs {
                        def: CastNewDef::Copy(Arc::new(move |_| {
                            Some(copied.clone())
                        })),
                        radiant: None,
                        how: CastHow {
                            random: Some(true),
                            ..CastHow::default()
                        },
                    })
                })
                .collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: rerun(COUNT),
        radiant: rerun(RADIANT_COUNT),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use jackioh_engine::recursion_log::played_this_game;
    use crate::testing::*;

    const FILLER: &str = "stand-in (0) Spell";
    const BOLT: &str = "stand-in (0) Spell";

    /// Of four Bolts the base face casts the last three again; of seven, the Radiant the last six.
    fn rerun(radiant: bool) -> Scenario {
        let cast = if radiant { 7 } else { 4 };
        let mut hand = vec![json!(BOLT); cast];
        hand.push(json!(card_spec(ID, radiant)));
        let mut s = scenario(json!({
            "p1": {
                "hand": hand,
                "library": ["infiniteassault-097", FILLER, FILLER, FILLER],
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "library": crate::filler(3) },
        }));
        for _ in 0..cast {
            s.play(BOLT, json!({}));
        }
        s.play(ID, json!({}));
        s
    }

    fn bolts(s: &Scenario) -> usize {
        played_this_game(s.state(), P1)
            .iter()
            .filter(|record| record.def_id == BOLT)
            .count()
    }

    mod base {
        use super::*;

        #[test]
        fn an_earlier_rerun_is_never_cast_again() {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [BOLT, { "def": ID }, { "def": ID }],
                    "library": ["infiniteassault-097", FILLER, FILLER, FILLER],
                    "mana": 10,
                },
                "p2": { "hand": [FILLER], "library": crate::filler(3) },
            }));
            s.play(BOLT, json!({}));
            s.play(ID, json!({}));
            s.play(ID, json!({}));
            assert_eq!(bolts(&s), 4);
            let reruns = played_this_game(s.state(), P1).iter().filter(|record| record.def_id == ID).count();
            assert_eq!(reruns, 2);
        }


        #[test]
        fn r4589002_casts_the_last_spells_not_itself() {
            let s = rerun(false);
            // Four Bolts played, three cast again; Rerun itself is never among them.
            assert_eq!(bolts(&s), 7);
            assert_eq!(played_this_game(s.state(), P1).len(), 8);
        }

        #[test]
        fn a_cast_with_no_spells_does_nothing() {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [{ "def": ID }],
                    "library": ["infiniteassault-097", FILLER, FILLER],
                    "mana": 10,
                },
                "p2": { "hand": [FILLER], "library": crate::filler(3) },
            }));
            s.play(ID, json!({}));
            assert_eq!(played_this_game(s.state(), P1).len(), 1, "only Rerun itself");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4589002_radiant_casts_the_last_six() {
            let s = rerun(true);
            assert_eq!(bolts(&s), 7 + 6);
            assert_eq!(played_this_game(s.state(), P1).len(), 14);
        }
    }

    #[test]
    fn r7239000_a_buffed_rerun_casts_the_last_four() {
        let mut s = scenario(json!({
            "p1": {
                "hand": [BOLT, BOLT, BOLT, BOLT, { "def": ID }],
                "library": ["infiniteassault-097", FILLER, FILLER, FILLER],
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "library": crate::filler(3) },
        }));
        step_param(s.card_mut(ID), "spells", 1);
        for _ in 0..4 {
            s.play(BOLT, json!({}));
        }
        s.play(ID, json!({}));
        assert_eq!(bolts(&s), 8);
    }

    /// The recast aims at random: at a hero it deals 7, and its caster heals 5.
    #[test]
    fn r8973000_the_recast_keeps_the_numbers_and_asks_no_x() {
        crate::register_all();
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [crate::JOLT, card_spec(ID, radiant)],
                    "library": ["infiniteassault-097", FILLER, FILLER],
                    "mana": 10,
                },
                "p2": { "hand": [FILLER], "library": crate::filler(3) },
            }));
            let jolt = crate::numbered_jolt(&mut s, crate::JOLT);
            s.play(&jolt, pick::targets(pick::hero(P2)));
            s.play(ID, json!({}));
            let recast = s
                .pile(P1, "graveyard")
                .into_iter()
                .find(|card| card.def_id == crate::JOLT && card.id != jolt)
                .expect("the recast");
            crate::expect_numbers(&recast, None);
            let hits = s.events().iter().filter(|event| {
                let event = js(event);
                event["sourceId"] == json!(recast.id) && event["amount"] == json!(7)
            });
            assert!(hits.count() >= 1, "it dealt 7");
        }
    }
}
