//! SPEC §8.16 VG #124 Songbird (R5865100, R5865314, R7758000, R7782004, R8688001, R9131009, R9652001, R9455000;
//! §6.3, R70, R1863000, R767000).
//! Disciple of #54 Viola (`disciple_cry`). Cry: a Choose one of the two Notes, added to hand at its own cost (Radiant:
//! Radiant), and a play watch (`watch_first_plays`) on Viola: the next Viola its controller plays notes that Note first
//! among her last three (`track_play` onto her, R5865314).

use indexmap::IndexMap;
use jackioh_engine::effects::{TrackPlayArgs, track_play};
use jackioh_engine::prelude::*;

use crate::disciples::disciple_cry;

pub const ID: &str = "vainglorious-124";

const VIOLA: &str = "vainglorious-054";
pub(crate) const HARMONY_NOTE: &str = "vainglorious-054-1";
pub(crate) const DISCORD_NOTE: &str = "vainglorious-054-2";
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

pub(crate) fn choose_note() -> Effect {
    choose_mode(ChooseModeArgs {
        options: vec![HARMONY.to_string(), DISCORD.to_string()],
        step: NOTE_STEP.to_string(),
        labels: Some(IndexMap::from([
            (HARMONY.to_string(), "Harmony Note".to_string()),
            (DISCORD.to_string(), "Discord Note".to_string()),
        ])),
        ..ChooseModeArgs::default()
    })
}

/// The Note chosen, added to hand or (`casts`, before #9131) cast, and the watch on the next Viola.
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

/// Also `before_9652`'s, with its own Cry.
pub(crate) fn face(radiant: bool, casts: bool, cry: Hook) -> Script {
    Script {
        cry: Some(cry),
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
    let of = |radiant| face(radiant, false, disciple_cry(VIOLA, radiant, |_, _| vec![choose_note()]));
    CardScripts {
        base: of(false),
        radiant: of(true),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::effects::tracked_plays_of;

    use crate::testing::*;

    use super::{DISCORD, DISCORD_NOTE, HARMONY_NOTE, ID, VIOLA};

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }], "mana": 10, "library": filler(4) },
            "p2": { "library": filler(4) },
        }))
    }

    fn takes_a_note_and_the_next_viola_starts_with_it(radiant: bool) {
        let mut s = board(radiant);
        s.play(ID, json!({}));
        let viola = s.hand(P1).into_iter().find(|card| card.def_id == VIOLA).expect("Viola added");
        assert_eq!(viola.radiant, radiant);
        s.answer(pick::mode(DISCORD));
        let held: Vec<CardInstance> = s.hand(P1).into_iter().filter(|card| card.def_id == DISCORD_NOTE).collect();
        assert_eq!(held.len(), 1, "the Discord Note was added to hand");
        assert_eq!(held[0].radiant, radiant);
        let cost = jackioh_engine::mana::effective_cost(s.state(), &held[0], Default::default());
        assert_eq!(CardCost::Fixed(cost), crate::card_def(DISCORD_NOTE).cost, "at its own cost");
        // Viola costs 4; 10 mana covers both plays. Her mode prompt takes her first option.
        s.play(&viola.id, json!({ "modes": ["melodiousTune"] }));
        let played = s.unit_at(P1, 2).id.clone();
        let notes: Vec<(String, bool)> =
            tracked_plays_of(s.card(&played)).into_iter().map(|play| (play.def_id, play.radiant)).collect();
        assert_eq!(notes, vec![(DISCORD_NOTE.to_string(), radiant)], "she starts with the Note");
    }

    /// R8688001: the chooser's options name the two Notes, Radiant on the Radiant face.
    fn the_choice_draws_the_notes(radiant: bool) {
        let mut s = board(radiant);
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
            takes_a_note_and_the_next_viola_starts_with_it(false);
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
            takes_a_note_and_the_next_viola_starts_with_it(true);
        }
    }

    #[test]
    fn r9455000_the_note_reaches_a_viola_with_a_card_fused_in() {
        for fused in [false, true] {
            let mut s = board(false);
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
