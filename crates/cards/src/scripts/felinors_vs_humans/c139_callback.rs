//! SPEC §8.14 FvH #139 Plagiarized: Callback (R2195003, R4577000, R4589000, R4589002, R129, R5235001,
//! R5237013, R7087000, R1175000).
//! A copy of IA #105 as of the set's founding (FV4), not a re-export; no change. The Death takes the newest
//! entry of the controller's `played_this_game` log (R4589000) that is a Spell (a Field Spell is none, R4589002)
//! and adds it on the face it was played with, twice on Radiant. No such entry: nothing (R129).
//! Since #8566 it costs (1), Embiggened (+1), and its Cry gives an Embiggened play Reborn for good;
//! `script_before_balance_vg_ii` keeps the Death alone (R767000).
//! R8973000: with the numbers printed on it.
//! R9023000: the Spell its Death would copy shows in hand and on the field.

use jackioh_engine::effects::{GainKeywordForGoodArgs, add_to_hand, gain_keyword_for_good};
use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-139";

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

fn callback(copies: i32, embiggens: bool) -> Script {
    Script {
        cry: embiggens.then(|| {
            hook(|ctx| {
                if !ctx.embiggened {
                    return vec![];
                }
                vec![gain_keyword_for_good(GainKeywordForGoodArgs {
                    keyword: Keyword::Reborn,
                    instance_id: None,
                })]
            })
        }),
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
        base: callback(COPIES, true),
        radiant: callback(RADIANT_COPIES, true),
    }
}

/// R767000: through #8566 it had no Embiggened text.
pub fn script_before_balance_vg_ii() -> CardScripts {
    CardScripts {
        base: callback(COPIES, false),
        radiant: callback(RADIANT_COPIES, false),
    }
}

// FvH #139 — SPEC §8.14 row 139; IA #105's tests (SPEC §8.13 row 105, R4589002), on this card.
#[cfg(test)]
mod tests {
    use super::{ID, script_before_balance_vg_ii};
    use crate::testing::*;

    const SPELL: &str = "stand-in (0) Spell";
    const FILLER: &str = "stand-in (0) Spell";

    /// p1 casts a Spell and plays Callback, then p2 kills it (a Hit Job of p1's own would be the last Spell,
    /// R4589002), with IA #97 in the library to keep the log.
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

    /// R7087000: a Spell, then Callback arrives, is played and is killed.
    fn arriving_after_the_spell(library: Value) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "hand": [SPELL, STOCKPILE], "library": library, "mana": 10 },
            "p2": { "hand": [HIT_JOB], "library": crate::filler(3), "mana": 10 },
        }));
        s.play(SPELL, json!({}));
        let arrived = jackioh_engine::state::new_instance(
            s.state_mut(),
            ID,
            P1,
            jackioh_engine::Zone::Hand { player: P1 },
        );
        s.state_mut().players[P1].hand.push(arrived.clone());
        s.play(&arrived, json!({ "zone": 1 }));
        s.end_turn();
        let callback = s.unit_at(P1, 1);
        s.play(HIT_JOB, pick::targets(pick::instance(&callback)));
        s.expect_in_zone(&arrived, "graveyard");
        s
    }

    #[test]
    fn r7087000_arriving_mid_game_it_adds_a_spell_played_before_it_arrived() {
        const MAKER: &str = "felinorsvshumans-100";
        let s = arriving_after_the_spell(json!([MAKER, FILLER, FILLER]));
        assert_eq!(spells_back(&s), 1);
    }

    #[test]
    fn r7087000_with_no_maker_it_adds_nothing_played_before_it_arrived() {
        let s = arriving_after_the_spell(json!([FILLER, FILLER, FILLER]));
        assert_eq!(spells_back(&s), 0, "R129: the log opened after the Spell");
    }

    fn played(radiant: bool, embiggen: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "library": crate::filler(3), "mana": 10 },
            "p2": { "hand": [FILLER], "library": crate::filler(3) },
        }));
        let callback = s.card(ID).id.clone();
        s.play(callback.as_str(), json!({ "zone": 1, "embiggen": embiggen }));
        s
    }

    #[test]
    fn embiggened_it_gains_reborn_on_either_face() {
        for radiant in [false, true] {
            let s = played(radiant, true);
            let callback = s.unit_at(P1, 1);
            assert!(keywords_of(s.state(), &callback).contains(&Keyword::Reborn), "radiant {radiant}");
            let s = played(radiant, false);
            let callback = s.unit_at(P1, 1);
            assert!(!keywords_of(s.state(), &callback).contains(&Keyword::Reborn), "radiant {radiant}");
        }
    }

    #[test]
    fn r767000_kept_before_balance_vg_ii_embiggened_it_gains_nothing() {
        crate::under_kept(ID, script_before_balance_vg_ii(), || {
            let s = played(false, true);
            let callback = s.unit_at(P1, 1);
            assert!(!keywords_of(s.state(), &callback).contains(&Keyword::Reborn));
        });
    }

    mod base {
        use super::*;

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
