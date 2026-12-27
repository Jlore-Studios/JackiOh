//! SPEC §8.16 VG #124 Songbird (R5865100, R5865314, R7758000, R7760010, R7760011, R7782004, R8688001, R9131009, R767000;
//! §6.3, R70, R1863000, R9455000).
//! Disciple of #54 Viola. Cry: while its controller has a Mighty Viola (`heroic_mighty`), the Notes added at
//! (0). Else Viola through `addWherever` (Radiant: Radiant), then a Choose one of the two Notes, added to hand at its
//! own cost (Radiant: Radiant; cast before #9131, `script_before_9131`), and a play watch (`watch_first_plays`) on Viola: the next Viola its controller plays notes that
//! Note first among her last three (`track_play` onto her, R5865314).

use indexmap::IndexMap;
use jackioh_engine::effects::{TrackPlayArgs, track_play};
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-124";

const VIOLA: &str = "vainglorious-054";
const HARMONY_NOTE: &str = "vainglorious-054-1";
const DISCORD_NOTE: &str = "vainglorious-054-2";
const NOTES: i32 = 1;
const RADIANT_NOTES: i32 = 2;
/// Viola's last three Notes (#54's Power Ballad).
const VIOLA_KEEPS: i32 = 3;

const HARMONY: &str = "harmony";
const DISCORD: &str = "discord";
const NOTE_STEP: &str = "note";
/// The watch's badge (R169).
const WATCH_LABEL: &str = "Your next Viola starts with this Note";
const VIOLA_STEP: &str = "nextViola";

fn note_of(option: &str) -> &'static str {
    if option == DISCORD { DISCORD_NOTE } else { HARMONY_NOTE }
}

fn cry(ctx: &mut EffectContext<'_>, radiant: bool) -> Vec<Effect> {
    if heroic_mighty(ctx.state, ctx.controller, VIOLA) {
        let count = param_or(&*ctx, "notes", if radiant { RADIANT_NOTES } else { NOTES });
        let cost = param_or(&*ctx, "setCost", 0);
        return [HARMONY_NOTE, DISCORD_NOTE]
            .into_iter()
            .flat_map(move |note| (0..count).map(move |i| (note, radiant && i == count - 1)))
            .map(|(note, radiant_note)| {
                add_to_hand(json_as(json!({ "defId": note, "radiant": radiant_note, "costOverride": cost })))
            })
            .collect();
    }
    vec![
        add_wherever(AddWhereverArgs { def_id: VIOLA.to_string(), radiant: radiant.then_some(true) }),
        choose_mode(ChooseModeArgs {
            options: vec![HARMONY.to_string(), DISCORD.to_string()],
            step: NOTE_STEP.to_string(),
            labels: Some(IndexMap::from([
                (HARMONY.to_string(), "Harmony Note".to_string()),
                (DISCORD.to_string(), "Discord Note".to_string()),
            ])),
            ..ChooseModeArgs::default()
        }),
    ]
}

/// The Note chosen, added to hand or (`casts`) cast, and the watch on the next Viola.
fn take_note(ctx: &mut EffectContext<'_>, radiant: bool, casts: bool) -> Vec<Effect> {
    let Some(option) = chosen_options(ctx).into_iter().next() else {
        return vec![];
    };
    let note = note_of(&option);
    vec![
        if casts {
            cast_new(CastNewArgs {
                def: CastNewDef::Def(CastDef { def_id: note.to_string(), radiant: Some(radiant) }),
                radiant: None,
                how: CastHow::default(),
            })
        } else {
            add_to_hand(json_as(json!({ "defId": note, "radiant": radiant })))
        },
        watch_first_plays(WatchFirstPlaysArgs {
            def_ids: vec![VIOLA.to_string()],
            step: VIOLA_STEP.to_string(),
            label: WATCH_LABEL.to_string(),
            hook: None,
            data: Some(IndexMap::from([
                ("note".to_string(), json!(note)),
                ("radiantNote".to_string(), json!(radiant)),
            ])),
        }),
    ]
}

/// R7782004: the Viola that answered notes the Note first.
fn remembered(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    let (Some(viola), Some(note)) = (
        ctx.data.get("instanceId").and_then(Value::as_str),
        ctx.data.get("note").and_then(Value::as_str),
    ) else {
        return vec![];
    };
    vec![track_play(TrackPlayArgs {
        def_id: note.to_string(),
        radiant: ctx.data.get("radiantNote").and_then(Value::as_bool) == Some(true),
        keep: VIOLA_KEEPS,
        instance_id: Some(viola.to_string()),
    })]
}

fn face(radiant: bool, casts: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| cry(ctx, radiant))),
        resume: IndexMap::from([
            (NOTE_STEP, hook(move |ctx| take_note(ctx, radiant, casts))),
            (VIOLA_STEP, hook(remembered)),
        ]),
        // R8688001: the Choose one draws the two Notes as cards.
        mode_cards: vec![ModeCard::new(HARMONY, HARMONY_NOTE), ModeCard::new(DISCORD, DISCORD_NOTE)],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false, false),
        radiant: face(true, false),
    }
}

pub fn script_before_9131() -> CardScripts {
    CardScripts {
        base: face(false, true),
        radiant: face(true, true),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::effects::tracked_plays_of;

    use crate::mark_mighty;
    use crate::testing::*;

    use super::{DISCORD, DISCORD_NOTE, HARMONY_NOTE, ID, VIOLA, script_before_9131};

    fn board(radiant: bool, hand: Vec<Value>) -> Scenario {
        let mut cards = vec![json!({ "def": ID, "radiant": radiant })];
        cards.extend(hand);
        scenario(json!({
            "p1": { "hand": cards, "mana": 10, "library": filler(4) },
            "p2": { "library": filler(4) },
        }))
    }

    /// `casts`: before #9131 the Note was cast; since, it is added to hand.
    fn takes_a_note_and_the_next_viola_starts_with_it(radiant: bool, casts: bool) {
        let mut s = board(radiant, vec![]);
        s.play(ID, json!({}));
        let viola = s.hand(P1).into_iter().find(|card| card.def_id == VIOLA).expect("Viola added");
        assert_eq!(viola.radiant, radiant);
        s.answer(pick::mode(DISCORD));
        let cast: Vec<GameEvent> = s
            .events_of("cardResolved")
            .into_iter()
            .filter(|event| js(event)["defId"] == DISCORD_NOTE)
            .collect();
        let held: Vec<CardInstance> = s.hand(P1).into_iter().filter(|card| card.def_id == DISCORD_NOTE).collect();
        if casts {
            assert_eq!((cast.len(), held.len()), (1, 0), "the Discord Note was cast");
            assert_eq!(js(&cast[0])["radiant"] == true, radiant);
        } else {
            assert_eq!((cast.len(), held.len()), (0, 1), "the Discord Note was added to hand");
            assert_eq!(held[0].radiant, radiant);
            let cost = jackioh_engine::mana::effective_cost(s.state(), &held[0], Default::default());
            assert_eq!(CardCost::Fixed(cost), crate::card_def(DISCORD_NOTE).cost, "at its own cost");
        }
        // Viola costs 4; 10 mana covers both plays. Her mode prompt takes her first option.
        s.play(&viola.id, json!({ "modes": ["melodiousTune"] }));
        let played = s.unit_at(P1, 2).id.clone();
        let notes: Vec<(String, bool)> =
            tracked_plays_of(s.card(&played)).into_iter().map(|play| (play.def_id, play.radiant)).collect();
        assert_eq!(notes, vec![(DISCORD_NOTE.to_string(), radiant)], "she starts with the Note");
    }

    fn mighty_adds_free_notes(radiant: bool, expected: Vec<(&str, bool)>) {
        let mut s = board(radiant, vec![json!({ "def": VIOLA })]);
        mark_mighty(&mut s, P1, VIOLA);
        s.play(ID, json!({}));
        assert!(s.state().pending.is_none(), "no Note to choose");
        let added: Vec<(String, bool)> = s
            .hand(P1)
            .into_iter()
            .filter(|card| card.def_id != VIOLA)
            .inspect(|card| assert_eq!(jackioh_engine::mana::effective_cost(s.state(), card, Default::default()), 0))
            .map(|card| (card.def_id, card.radiant))
            .collect();
        let expected: Vec<(String, bool)> = expected.into_iter().map(|(def, r)| (def.to_string(), r)).collect();
        assert_eq!(added, expected);
    }

    /// R8688001: the chooser's options name the two Notes, Radiant on the Radiant face.
    fn the_choice_draws_the_notes(radiant: bool) {
        let mut s = board(radiant, vec![]);
        s.play(ID, json!({}));
        let Some(PendingView::ForYou(prompt)) = s.view(P1).pending else {
            panic!("the Choose one is open for its player");
        };
        let shown: Vec<(Option<String>, Option<bool>)> =
            prompt.options.iter().map(|option| (option.def_id.clone(), option.radiant)).collect();
        let face = radiant.then_some(true);
        assert_eq!(
            shown,
            vec![(Some(HARMONY_NOTE.to_string()), face), (Some(DISCORD_NOTE.to_string()), face)]
        );
    }

    mod base {
        use super::*;

        #[test]
        fn r8688001_the_choice_draws_the_two_notes_as_cards() {
            the_choice_draws_the_notes(false);
        }

        #[test]
        fn r9131009_r7782004_adds_the_chosen_note_to_hand_and_the_next_viola_starts_with_it() {
            takes_a_note_and_the_next_viola_starts_with_it(false, false);
        }

        #[test]
        fn r767000_the_kept_script_casts_the_chosen_note() {
            crate::under_kept(ID, script_before_9131(), || {
                for radiant in [false, true] {
                    takes_a_note_and_the_next_viola_starts_with_it(radiant, true);
                }
            });
        }

        #[test]
        fn r7782004_mighty_adds_a_harmony_and_a_discord_note_at_0() {
            mighty_adds_free_notes(false, vec![(HARMONY_NOTE, false), (DISCORD_NOTE, false)]);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r8688001_the_choice_draws_the_two_notes_as_radiant_cards() {
            the_choice_draws_the_notes(true);
        }

        #[test]
        fn r9131009_r7782004_adds_the_radiant_note_to_hand_and_the_next_viola_starts_with_it() {
            takes_a_note_and_the_next_viola_starts_with_it(true, false);
        }

        #[test]
        fn r7782004_mighty_adds_four_notes_at_0() {
            mighty_adds_free_notes(
                true,
                vec![(HARMONY_NOTE, false), (HARMONY_NOTE, true), (DISCORD_NOTE, false), (DISCORD_NOTE, true)],
            );
        }
    }

    #[test]
    fn r9455000_the_note_reaches_a_viola_with_a_card_fused_in() {
        for fused in [false, true] {
            let mut s = board(false, vec![]);
            s.play(ID, json!({}));
            s.answer(pick::mode(DISCORD));
            let viola = s.card(VIOLA).id.clone();
            if fused {
                s.fuse_in(viola.as_str(), MENACE);
            }
            s.play(viola.as_str(), json!({ "modes": ["melodiousTune"] }));
            let notes: Vec<String> =
                tracked_plays_of(s.card(viola.as_str())).into_iter().map(|play| play.def_id).collect();
            assert_eq!(notes, [DISCORD_NOTE], "fused: {fused}");
        }
    }
}
