//! #65 Anguish Amulet (SPEC §8.3, §6.2, §10.6, §6.3, §10.1, §4.4, §8 Conventions, R18, R62, R78, R386,
//! R767000, R3139001, R5865030).
//! The Radiant face's restated clause replaces the base's single pick (§8 Conventions); Quickdraw (§6.2) is
//! the `quickdraw` static flag. A downside is a pick of the Start-of-turn Choose that is not "nothing"
//! (R3139001): a count in the card's memory (`remember`, key `DOWNSIDES`) rises per downside after its own
//! effect; at the `downsides`th the whole hand becomes Radiant (`make_hand_radiant`, §6.3) and the count
//! restarts. The Radiant face's two picks count one by one; the count lives on the instance (R78);
//! `script_v0_5_11o` keeps the Amulet without it. #65.1 is its token (§7).
//! §10.6, §10.1: each prompt is a `PendingChoice` re-entering a `resume` step, the prompt effect LAST in
//! every list: correct under `apply_resumable` (parks a tail) and `resolve::apply_effects` (does not;
//! `turn.rs` runs start-of-turn hooks with it). R18: "lose 3 health" is not damage: `lose_health` skips
//! §4.4. R62: start-of-turn triggers run before the draw, so "the bottom card" is the bottom before it.
//! R8686001 (R2476000): the downsides taken since the hand last became Radiant show after "from this".

use jackioh_engine::effects::{choose_mode, chosen_options, exile_bottom_of_library, lose_health, remember, summon};
use jackioh_engine::prelude::*;

pub const ID: &str = "core-065";

const SPIKEY_PILLOW: &str = "core-065-1";

// §8.3's option order: prompt options, not declared modes (R81), reaching the client via `state.pending.options`.
const EXILE_BOTTOM: &str = "exile bottom";
const SUMMON_PILLOW: &str = "summon Spikey Pillow";
const NOTHING: &str = "nothing";

/// Downsides taken since the hand last became Radiant.
const DOWNSIDES: &str = "downsides";

/// The declared `loss` (R386).
fn lose_option(ctx: &EffectContext<'_>) -> String {
    format!("lose {}", param(ctx, "loss"))
}

fn base_options(ctx: &EffectContext<'_>) -> Vec<String> {
    vec![EXILE_BOTTOM.to_string(), lose_option(ctx), SUMMON_PILLOW.to_string()]
}

fn radiant_options(ctx: &EffectContext<'_>) -> Vec<String> {
    vec![NOTHING.to_string(), EXILE_BOTTOM.to_string(), lose_option(ctx), SUMMON_PILLOW.to_string()]
}

/// A prompt title after the name the game's catalog gives the card (R5865030): Masochism Mask before #5865.
fn prompt(ctx: &EffectContext<'_>, ask: &str) -> String {
    format!("{}: {ask}", def_of(Some(&*ctx.state), ID).name)
}

/// `resume` steps (§10.6); the radiant face uses both.
const STEP_FIRST: &str = "firstPick";
const STEP_SECOND: &str = "secondPick";

/// "nothing" and an answer naming no option are both the empty list.
fn effects_for(ctx: &EffectContext<'_>, option: Option<&str>) -> Vec<Effect> {
    match option {
        Some(EXILE_BOTTOM) => vec![exile_bottom_of_library(json_as(json!({ "player": "self" })))],
        Some(SUMMON_PILLOW) => vec![summon(json_as(json!({ "defId": SPIKEY_PILLOW })))],
        Some(picked) if picked == lose_option(ctx) => {
            vec![lose_health(json_as(json!({ "player": "self", "amount": param(ctx, "loss") })))]
        }
        _ => vec![],
    }
}

/// One pick answered: its effect, then for a downside the count and, at the `downsides`th, the hand made Radiant.
fn after_pick(ctx: &EffectContext<'_>, option: Option<&str>, counting: bool) -> Vec<Effect> {
    let mut effects = effects_for(ctx, option);
    if !counting || effects.is_empty() {
        return effects;
    }
    let taken = recalled(ctx, DOWNSIDES).and_then(|stored| stored.as_i64()).map_or(0, |n| n as i32) + 1;
    if taken >= param(ctx, "downsides") {
        effects.push(subsystems::make_hand_radiant());
        effects.push(remember(json_as(json!({ "key": DOWNSIDES, "value": 0 }))));
    } else {
        effects.push(remember(json_as(json!({ "key": DOWNSIDES, "value": taken }))));
    }
    effects
}

/// §10.6 delivers a mode selection in `ctx.targets`.
fn pick_of(ctx: &EffectContext) -> Option<String> {
    chosen_options(ctx).into_iter().next()
}

/// R8686001, R2476000: on the field, the downsides taken since the hand last became Radiant, after "from
/// this" (R78 forgets them off the field). Each pick was public.
fn preview() -> PreviewHook {
    condition_hook(|ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        if ctx.zone != ConditionZone::Field {
            return vec![];
        }
        let taken = ctx.self_.memory.get(DOWNSIDES).and_then(Value::as_i64).unwrap_or(0) as i32;
        vec![count_preview("from this", taken)]
    })
}

fn base(counting: bool) -> Script {
    Script {
        preview: counting.then(preview),
        static_flags: Some(StaticFlags {
            quickdraw: Some(true),
            ..StaticFlags::default()
        }),
        start_of_turn: Some(hook(|ctx| {
            vec![choose_mode(json_as(json!({
                "options": base_options(ctx),
                "step": STEP_FIRST,
                "prompt": prompt(ctx, "choose one"),
            })))]
        })),
        resume: IndexMap::from([(
            STEP_FIRST,
            hook(move |ctx| {
                let picked = pick_of(ctx);
                after_pick(ctx, picked.as_deref(), counting)
            }),
        )]),
        ..Script::default()
    }
}

fn radiant(counting: bool) -> Script {
    Script {
        preview: counting.then(preview),
        static_flags: Some(StaticFlags {
            quickdraw: Some(true),
            ..StaticFlags::default()
        }),
        start_of_turn: Some(hook(|ctx| {
            vec![choose_mode(json_as(json!({
                "options": radiant_options(ctx),
                "step": STEP_FIRST,
                "prompt": prompt(ctx, "choose twice (1 of 2)"),
            })))]
        })),
        resume: IndexMap::from([
            // The same option may be picked again: the "picked twice" check in `prompts.rs` is per-prompt.
            (
                STEP_FIRST,
                hook(move |ctx| {
                    let picked = pick_of(ctx);
                    let mut effects = after_pick(ctx, picked.as_deref(), counting);
                    effects.push(choose_mode(json_as(json!({
                        "options": radiant_options(ctx),
                        "step": STEP_SECOND,
                        "prompt": prompt(ctx, "choose twice (2 of 2)"),
                    }))));
                    effects
                }),
            ),
            (
                STEP_SECOND,
                hook(move |ctx| {
                    let picked = pick_of(ctx);
                    after_pick(ctx, picked.as_deref(), counting)
                }),
            ),
        ]),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: base(true),
        radiant: radiant(true),
    }
}

/// R767000: v0.5.11r and before, no downsides count; `KEPT_SCRIPTS` folds those replays under it.
pub fn script_v0_5_11o() -> CardScripts {
    CardScripts {
        base: base(false),
        radiant: radiant(false),
    }
}

#[cfg(test)]
mod tests {
    use super::{script, script_v0_5_11o};
    use crate::testing::*;

    const MASK: &str = "core-065"; // Anguish Amulet: a Field Spell, Quickdraw
    const PILLOW: &str = "core-065-1"; // Spikey Pillow: #65.1, the token the third option summons
    const TIMMY: &str = "core-011";
    const POSTDOC: &str = "core-061"; // Prejudiced Postdoc: the bottom card of the library in the exile test

    // The prompt options as §8.3 words them (R81).
    const EXILE_BOTTOM: &str = "exile bottom";
    const LOSE_THREE: &str = "lose 3";
    const SUMMON_PILLOW: &str = "summon Spikey Pillow";
    const NOTHING: &str = "nothing";

    /// A library whose top is #19 and whose BOTTOM is #61 (`library[0]` is the top).
    const LIBRARY: [&str; 3] = [MENACE, TIMMY, POSTDOC];

    fn option_labels(s: &Scenario) -> Vec<String> {
        s.state()
            .pending
            .as_ref()
            .map(|pending| pending.options.iter().map(|option| option.label.clone()).collect())
            .unwrap_or_default()
    }

    fn radiance(s: &Scenario) -> Vec<bool> {
        s.hand(P1).iter().map(|card| card.radiant).collect()
    }

    /// p1's hand as the trigger saw it, without the turn's draw (R62).
    fn held_before_the_draw(s: &Scenario) -> Vec<bool> {
        let mut flags = radiance(s);
        flags.pop();
        flags
    }

    fn counted(s: &Scenario) -> i64 {
        s.card(MASK).memory.get("downsides").and_then(Value::as_i64).unwrap_or(0)
    }

    /// A Amulet with `taken` downsides counted, a bare hand and a deep library.
    fn counting(face_radiant: bool, taken: i64) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "hand": [MENACE, TIMMY],
                "backrow": [{ "def": MASK, "radiant": face_radiant }],
                "library": crate::filler(30),
                "armor": 5,
            },
            "p2": { "hand": [MENACE], "field": [MENACE] },
        }));
        s.card_mut(MASK).memory.insert("downsides".to_string(), json!(taken));
        s
    }

    fn mask_scenario(face_radiant: bool) -> Scenario {
        scenario(json!({
            "p1": { "backrow": [{ "def": MASK, "radiant": face_radiant }], "library": LIBRARY, "armor": 5 },
            "p2": { "hand": [MENACE], "field": [MENACE] },
        }))
    }

    #[test]
    fn r386_an_upgrade_offers_lose_2_and_a_degrade_lose_4_and_the_answer_loses_that() {
        for (upgrade, loss) in [(true, 2), (false, 4)] {
            let mut s = mask_scenario(false);
            let moved = if upgrade {
                crate::upgrade_number(&mut s, MASK, "loss")
            } else {
                crate::degrade_number(&mut s, MASK, "loss")
            };
            assert_eq!(moved, loss);
            s.start_turn();
            let lose = format!("lose {loss}");
            assert_eq!(option_labels(&s), [EXILE_BOTTOM.to_string(), lose.clone(), SUMMON_PILLOW.to_string()]);
            s.answer(json!(lose));
            s.expect_health(P1, 30 - loss);
        }
    }

    mod anguish_amulet {
        use super::*;

        #[test]
        fn s6_2_quickdraw_both_faces_carry_the_flag_that_starts_the_card_in_the_opening_hand() {
            // Placement is `setup.rs`'s test; this card owes the flag, on both faces.
            crate::register_all();
            let faces = script();
            assert_eq!(faces.base.static_flags.and_then(|flags| flags.quickdraw), Some(true));
            assert_eq!(faces.radiant.static_flags.and_then(|flags| flags.quickdraw), Some(true));
        }

        #[test]
        fn s10_6_the_start_of_your_turn_opens_a_mode_prompt_with_the_three_options() {
            let mut s = mask_scenario(false);
            s.start_turn();

            let pending = s.state().pending.clone();
            assert!(pending.is_some());
            assert_eq!(pending.as_ref().map(|p| p.kind), Some(PromptKind::Mode));
            assert_eq!(pending.as_ref().map(|p| p.player_id), Some(P1));
            assert_eq!(pending.as_ref().map(|p| p.min), Some(1));
            assert_eq!(pending.as_ref().map(|p| p.max), Some(1));
            assert_eq!(option_labels(&s), [EXILE_BOTTOM, LOSE_THREE, SUMMON_PILLOW]);
            s.expect_events(json!(["turnStarted", "promptOpened"]));
        }

        /// The titles of the prompts one start of turn opens, answering "nothing" or "exile bottom" between them.
        fn titles(radiant: bool) -> Vec<String> {
            let mut s = mask_scenario(radiant);
            s.start_turn();
            let mut titles = vec![];
            while let Some(pending) = s.state().pending.clone() {
                titles.push(pending.prompt);
                s.answer(json!(if radiant { NOTHING } else { EXILE_BOTTOM }));
            }
            titles
        }

        #[test]
        fn r5865030_each_prompt_names_the_card_as_its_game_s_catalog_does_masochism_mask_before() {
            crate::register_all();
            assert_eq!(titles(false), ["Anguish Amulet: choose one"]);
            assert_eq!(titles(true), ["Anguish Amulet: choose twice (1 of 2)", "Anguish Amulet: choose twice (2 of 2)"]);
            let shipped = crate::shipped_catalog("v0.8.0").expect("v0.8.0 is carried");
            jackioh_engine::with_shipped(Some(shipped), || {
                assert_eq!(titles(false), ["Masochism Mask: choose one"]);
                assert_eq!(
                    titles(true),
                    ["Masochism Mask: choose twice (1 of 2)", "Masochism Mask: choose twice (2 of 2)"]
                );
            });
        }

        #[test]
        fn s6_2_it_does_not_ask_on_the_opponent_s_turn() {
            let mut s = scenario(json!({
                "active": "p2",
                "p1": { "backrow": [MASK], "library": LIBRARY },
                "p2": { "library": LIBRARY, "field": [MENACE] },
            }));
            s.start_turn();

            assert!(s.state().pending.is_none());
        }

        #[test]
        fn r18_losing_3_health_is_not_damage_so_armor_does_not_reduce_it() {
            let mut s = mask_scenario(false);
            s.start_turn().answer(json!(LOSE_THREE));

            s.expect_health(P1, 27);
            assert_eq!(s.state().players.p1.hero.armor, 5);
            s.expect_events(json!(["promptAnswered", "healthLost"]));
            assert!(!s.events().iter().any(|event| event.event_type().as_str() == "damaged"));
        }

        #[test]
        fn exiles_the_bottom_card_of_your_library() {
            let mut s = mask_scenario(false);
            s.start_turn().answer(json!(EXILE_BOTTOM));

            s.expect_in_zone(POSTDOC, "exile");
            s.expect_in_zone(MENACE, "hand");
            assert!(!s.pile(P1, "library").iter().any(|card| card.def_id == POSTDOC));
        }

        #[test]
        fn summons_a_spikey_pillow() {
            let mut s = mask_scenario(false);
            s.start_turn().answer(json!(SUMMON_PILLOW));

            let pillow = s.unit_at(P1, 1);
            assert_eq!(pillow.def_id, PILLOW);
            s.expect_stats(&pillow, json!({ "attack": 0, "maxHealth": 2 }));
        }

        #[test]
        fn s10_6_radiant_asks_twice_with_nothing_among_the_four_options() {
            let mut s = mask_scenario(true);
            s.start_turn();

            assert_eq!(option_labels(&s), [NOTHING, EXILE_BOTTOM, LOSE_THREE, SUMMON_PILLOW]);

            s.answer(json!(NOTHING));

            assert!(s.state().pending.is_some());
            assert_eq!(option_labels(&s), [NOTHING, EXILE_BOTTOM, LOSE_THREE, SUMMON_PILLOW]);

            s.answer(json!(NOTHING));

            assert!(s.state().pending.is_none());
            s.expect_health(P1, 30);
            assert!(s.unit(P1, 1).is_none());
            s.expect_in_zone(POSTDOC, "library");
        }

        #[test]
        fn s10_6_radiant_may_pick_the_same_option_twice_two_spikey_pillows() {
            let mut s = mask_scenario(true);
            s.start_turn().answer(json!(SUMMON_PILLOW)).answer(json!(SUMMON_PILLOW));

            assert!(s.state().pending.is_none());
            assert_eq!(s.unit_at(P1, 1).def_id, PILLOW);
            assert_eq!(s.unit_at(P1, 2).def_id, PILLOW);
        }

        #[test]
        fn s10_6_radiant_may_pick_the_same_option_twice_6_health() {
            let mut s = mask_scenario(true);
            s.start_turn().answer(json!(LOSE_THREE)).answer(json!(LOSE_THREE));

            s.expect_health(P1, 24);
            assert_eq!(s.state().players.p1.hero.armor, 5);
        }

        #[test]
        fn s10_6_radiant_resumes_the_chain_the_first_pick_resolves_before_the_second_prompt_opens() {
            let mut s = mask_scenario(true);
            s.start_turn().answer(json!(LOSE_THREE));

            s.expect_health(P1, 27);
            assert!(s.state().pending.is_some());

            s.answer(json!(SUMMON_PILLOW));

            s.expect_health(P1, 27);
            assert_eq!(s.unit_at(P1, 1).def_id, PILLOW);
            s.expect_events(json!(["promptOpened", "healthLost", "promptOpened", "summoned"]));
        }

        #[test]
        fn s10_6_radiant_s_two_picks_may_differ_in_the_other_order_too() {
            let mut s = mask_scenario(true);
            s.start_turn().answer(json!(EXILE_BOTTOM)).answer(json!(LOSE_THREE));

            s.expect_in_zone(POSTDOC, "exile");
            s.expect_health(P1, 27);
        }

        // R3139001.

        #[test]
        fn r3139001_the_fourth_downside_makes_the_whole_hand_radiant_and_the_count_restarts() {
            let mut s = counting(false, 0);
            for n in 1..=3 {
                s.start_turn().answer(json!(LOSE_THREE));
                assert_eq!(counted(&s), n, "after downside {n}");
                assert!(!radiance(&s).iter().any(|&radiant| radiant), "after downside {n}: no card is Radiant yet");
            }

            s.start_turn().answer(json!(LOSE_THREE));

            // The 4th: every hand card, the three drawn since included; count back to 0.
            // The turn's own draw comes after (R62), so it is plain.
            assert_eq!(radiance(&s).len(), 2 + 4);
            assert!(held_before_the_draw(&s).iter().all(|&radiant| radiant), "{:?}", radiance(&s));
            assert_eq!(radiance(&s).iter().filter(|&&radiant| !radiant).count(), 1);
            assert_eq!(counted(&s), 0);
            s.expect_health(P1, 30 - 4 * 3);
            for n in 1..=2 {
                s.start_turn().answer(json!(EXILE_BOTTOM));
                assert_eq!(counted(&s), n);
            }
            assert_eq!(radiance(&s).len(), 8);
            assert_eq!(radiance(&s).iter().filter(|&&radiant| !radiant).count(), 1 + 2, "the cards drawn since are plain");
            s.start_turn().answer(json!(EXILE_BOTTOM));
            assert_eq!(counted(&s), 3);
            s.start_turn().answer(json!(SUMMON_PILLOW));
            assert!(held_before_the_draw(&s).iter().all(|&radiant| radiant), "{:?}", radiance(&s));
            assert_eq!(counted(&s), 0);
        }

        #[test]
        fn r3139001_each_of_the_three_downsides_counts_one() {
            for pick in [EXILE_BOTTOM, LOSE_THREE, SUMMON_PILLOW] {
                let mut s = counting(false, 2);
                s.start_turn().answer(json!(pick));
                assert_eq!(counted(&s), 3, "{pick}");
                assert!(!radiance(&s).iter().any(|&radiant| radiant), "{pick}");
                s.start_turn().answer(json!(pick));
                assert_eq!(counted(&s), 0, "{pick}");
                assert!(held_before_the_draw(&s).iter().all(|&radiant| radiant), "{pick}");
            }
        }

        /// The downside's own effect resolves too, in the pick that makes the hand Radiant.
        #[test]
        fn r3139001_the_fourth_downside_still_does_what_it_says() {
            let mut s = counting(false, 3);
            s.start_turn().answer(json!(LOSE_THREE));
            s.expect_health(P1, 27);
            assert!(held_before_the_draw(&s).iter().all(|&radiant| radiant));
        }

        #[test]
        fn r3139001_the_radiant_face_s_nothing_counts_none() {
            let mut s = counting(true, 0);
            s.start_turn().answer(json!(NOTHING)).answer(json!(NOTHING));
            assert_eq!(counted(&s), 0);

            s.start_turn().answer(json!(NOTHING)).answer(json!(LOSE_THREE));
            assert_eq!(counted(&s), 1);
            s.start_turn().answer(json!(SUMMON_PILLOW)).answer(json!(NOTHING));
            assert_eq!(counted(&s), 2);
            assert!(!radiance(&s).iter().any(|&radiant| radiant));
        }

        #[test]
        fn r3139001_the_radiant_face_counts_each_of_its_two_picks_so_two_turns_make_the_hand_radiant() {
            let mut s = counting(true, 0);
            s.start_turn().answer(json!(LOSE_THREE)).answer(json!(EXILE_BOTTOM));
            assert_eq!(counted(&s), 2);
            assert!(!radiance(&s).iter().any(|&radiant| radiant));

            s.start_turn().answer(json!(SUMMON_PILLOW)).answer(json!(EXILE_BOTTOM));

            assert_eq!(counted(&s), 0);
            assert!(held_before_the_draw(&s).iter().all(|&radiant| radiant));
        }

        /// The count crosses the threshold mid-turn: the first pick is the 4th, the second starts a new count.
        #[test]
        fn r3139001_the_second_pick_of_a_turn_starts_the_next_count_when_the_first_was_the_4th() {
            let mut s = counting(true, 3);

            s.start_turn().answer(json!(LOSE_THREE));
            assert_eq!(counted(&s), 0);
            assert!(radiance(&s).iter().all(|&radiant| radiant));
            s.answer(json!(EXILE_BOTTOM));

            assert_eq!(counted(&s), 1);
        }

        #[test]
        fn r3139001_the_opponent_s_turn_counts_none() {
            let mut s = counting(false, 3);
            s.end_turn();
            assert_eq!(s.state().active, PlayerId::P2);
            s.start_turn();

            assert!(s.state().pending.is_none());
            assert_eq!(counted(&s), 3);
            assert!(!radiance(&s).iter().any(|&radiant| radiant));
        }

        /// A Degrade or Buff moves the declared 4: an Upgrade makes it the 3rd.
        #[test]
        fn r386_r3139001_the_downsides_are_a_declared_number_an_upgrade_makes_it_3() {
            let mut s = counting(false, 2);
            assert_eq!(crate::upgrade_number(&mut s, MASK, "downsides"), 3);

            s.start_turn().answer(json!(LOSE_THREE));

            assert_eq!(counted(&s), 0);
            assert!(held_before_the_draw(&s).iter().all(|&radiant| radiant));
        }

        /// R767000: through v0.5.11r the Amulet counted nothing.
        #[test]
        fn r767000_the_script_kept_for_v0_5_11o_counts_no_downsides() {
            crate::under_kept(MASK, script_v0_5_11o(), || {
                let mut s = counting(false, 5);
                s.start_turn().answer(json!(LOSE_THREE));
                assert!(!radiance(&s).iter().any(|&radiant| radiant));
                assert_eq!(counted(&s), 5, "the count it never wrote stays as it was");
            });
        }
    }

    /// R8686001 (R2476000): what the card remembers, shown in its text.
    mod r8686001_shows_what_it_remembers {
        use super::*;
        fn board(def: Value) -> Scenario {
            scenario(json!({
                "seed": "remembered",
                "p1": { "backrow": [def], "hand": [FILLER, FILLER], "library": crate::filler(4), "mana": 10 },
                "p2": idle(),
            }))
        }

        #[test]
        fn r8686001_it_shows_the_downsides_taken_since_the_hand_last_became_radiant() {
            let mut s = board(json!({ "def": super::super::ID, "faceUp": true }));
            let id = s.card(super::super::ID).id.clone();
            assert_eq!(crate::preview_seen(&s, P1, &id), vec![("from this".to_string(), 0, None)]);
            crate::remembering(&mut s, &id, super::super::DOWNSIDES, json!(2));
            assert_eq!(crate::preview_seen(&s, P2, &id), vec![("from this".to_string(), 2, None)]);
        }
    }
}
