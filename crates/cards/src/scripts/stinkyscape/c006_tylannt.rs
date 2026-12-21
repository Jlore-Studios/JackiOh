//! Stinkyscape #6 Tylannt (SPEC §8.10 row 6, R1).
//! Tradable is a catalog keyword the engine plays (R1838000). `complete_quests` (R1854001) completes what is
//! open on each Quest-tagged card its controller has acting on the field, in lane order, staged or not, each
//! reward given at the next state check; the opponent's Quests and untagged cards are passed by. Embarking is
//! VG #122's (R7781006): a random Quest summoned and its Cry run (R1873003), whatever Quests its controller is
//! already on. Since issue #8566 (R8566000) the base face's Cry is a Choose One declared with the play (R81):
//! embark on a quest, or complete the current stage on all your Quests; a Cry run with no option declared
//! rolls one, as R7784010's casts do. The Radiant face embarks, then completes them all, the new Quest's open
//! stage included. Kept for replays (R767000): `script_before_balance_vg_ii` (on no Quest the base face
//! embarked, then completed; the Radiant face summoned S #7 The Greatest Heist, R1873000, R7867000) and
//! `script_before_balance_v`.

use jackioh_engine::effects::chosen_options;
use jackioh_engine::prelude::*;

use crate::scripts::vainglorious::c122_questing_adventurer::embark;

pub const ID: &str = "stinkyscape-006";

/// S #7 The Greatest Heist.
const HEIST: &str = "stinkyscape-007";

/// R8566000: the base face's two options, as the play declares them.
pub const EMBARK: &str = "Embark on a quest";
pub const COMPLETE: &str = "Complete your Quests";
const OPTIONS: [&str; 2] = [EMBARK, COMPLETE];

/// R411, R1873000: the summoned Heist's Cry, if it is still there.
fn heist_cry() -> Effect {
    for_each_card(ForEachCardArgs {
        cards: Arc::new(|ctx: &mut EffectContext<'_>| {
            summoned_so_far(ctx)
                .into_iter()
                .filter(|id| find_instance(&*ctx.state, id).is_some_and(|card| card.def_id == HEIST))
                .collect()
        }),
        each: Arc::new(|instance_id: &str| trigger_cry(json_as(json!({ "instanceId": instance_id })))),
    })
}

/// R8566000: the base face, a Choose One.
fn choose_one() -> Script {
    Script {
        modes: vec![ModeDecl {
            kind: PromptKind::Mode,
            options: OPTIONS.iter().map(|option| option.to_string()).collect(),
        }],
        cry: Some(hook(|ctx| {
            let chosen = chosen_options(ctx)
                .into_iter()
                .next()
                .filter(|name| OPTIONS.contains(&name.as_str()));
            let option = chosen.unwrap_or_else(|| OPTIONS[ctx.sink.rng.int(OPTIONS.len() as i32) as usize].to_string());
            if option == EMBARK {
                embark(false)
            } else {
                vec![complete_quests()]
            }
        })),
        ..Script::default()
    }
}

/// R8566000: the Radiant face embarks, then completes every stage.
fn embark_then_complete() -> Script {
    Script {
        cry: Some(hook(|_ctx| {
            let mut effects = embark(false);
            effects.push(complete_quests());
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: choose_one(),
        radiant: embark_then_complete(),
    }
}

fn radiant_before_balance_vg_ii() -> Script {
    Script {
        cry: Some(hook(|_ctx| vec![summon(json_as(json!({ "defId": HEIST }))), heist_cry(), complete_quests()])),
        ..Script::default()
    }
}

/// R767000: Stinkyscape++ Balance Changes V to issue #8566: on no Quest the base face embarked, then completed;
/// the Radiant face summoned the Heist (R1873000, R7867000).
pub fn script_before_balance_vg_ii() -> CardScripts {
    CardScripts {
        base: Script {
            cry: Some(hook(|ctx| {
                let mut effects = if on_a_quest(&*ctx.state, ctx.controller) { Vec::new() } else { embark(false) };
                effects.push(complete_quests());
                effects
            })),
            ..Script::default()
        },
        radiant: radiant_before_balance_vg_ii(),
    }
}

/// R767000: before Stinkyscape++ Balance Changes V, the base face embarked on nothing.
pub fn script_before_balance_v() -> CardScripts {
    CardScripts {
        base: Script {
            cry: Some(hook(|_ctx| vec![complete_quests()])),
            ..Script::default()
        },
        radiant: radiant_before_balance_vg_ii(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const VANILLA: &str = "core-008";
    const CALL_TO_ARMS: &str = "core-069";
    const IN_TOO_DEEP: &str = "classic-090"; // In Too Deep: its quest 1 opens as it enters
    const JOB_APPLICATION: &str = "stinkyscape-112"; // Job Application: a staged Quest
    const SEND: &str = "send-resume";
    const FIRST_QUEST: &str = "1";

    const MANA: i32 = 10;

    fn heists(radiant: bool, seed: &str) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [HEIST, card_spec(ID, radiant)], "library": filler(8), "mana": MANA },
            "p2": { "hand": [HEIST], "library": filler(8) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s.play(HEIST, json!({ "zone": 1 }));
        answer_first(&mut s);
        s.end_turn();
        s.state_mut().players.p2.mana.current = MANA;
        s.play(HEIST, json!({ "zone": 1 }));
        answer_first(&mut s);
        s.end_turn();
        s.state_mut().players.p1.mana.current = MANA;
        s
    }

    /// The first Mode of an open prompt; a played Heist opens none (R5382012).
    fn answer_first(s: &mut Scenario) {
        if s.state().pending.is_none() {
            return;
        }
        let modes = s.prompt_modes();
        assert_eq!(s.state().pending.as_ref().map(|p| p.options.len()), Some(modes.len()), "every option is a Mode");
        let first = modes[0].clone();
        s.answer(json!(first));
    }

    fn stage_of(s: &Scenario, player: PlayerId, lane: usize) -> Option<u32> {
        let heist = s.state().players[player].backrow[lane - 1].as_ref()?;
        subsystems::quest_memory_of(heist).and_then(|line| line.stage)
    }

    #[test]
    fn r1854001_its_cry_completes_the_current_stage_of_your_quests_never_the_opponents() {
        let mut s = heists(false, "tylannt");
        assert_eq!((stage_of(&s, P1, 1), stage_of(&s, P2, 1)), (Some(1), Some(1)));
        s.play(ID, json!({ "zone": 1, "modes": [COMPLETE] }));
        assert_eq!(stage_of(&s, P1, 1), Some(2));
        assert_eq!(stage_of(&s, P2, 1), Some(1));
        assert!(
            s.events()
                .iter()
                .any(|event| matches!(event, GameEvent::QuestCompleted { player: P1, .. }))
        );
    }

    /// Each turn ended by the test (R82); p2 holds a card to play.
    fn holding(seed: &str, hand: Value) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": hand, "library": filler(8), "mana": MANA },
            "p2": { "hand": [VANILLA], "library": filler(8) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    fn in_hand(s: &Scenario, def_id: &str) -> Vec<String> {
        s.hand(P1)
            .into_iter()
            .filter(|card| card.def_id == def_id)
            .map(|card| card.id)
            .collect()
    }

    fn backrow_id(s: &Scenario, def_id: &str) -> String {
        s.state()
            .players
            .p1
            .backrow
            .iter()
            .flatten()
            .find(|card| card.def_id == def_id)
            .unwrap_or_else(|| panic!("{def_id} in p1's backrow"))
            .id
            .clone()
    }

    fn completed(events: &[GameEvent], id: &str) -> Vec<String> {
        events
            .iter()
            .filter_map(|event| match event {
                GameEvent::QuestCompleted {
                    instance_id, quest, ..
                } if instance_id == id => Some(quest.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn r1838000_both_faces_are_tradable_in_hand_one_trade_a_turn() {
        for radiant in [false, true] {
            let mut s = holding(
                "tylannt-trade",
                json!([card_spec(ID, radiant), card_spec(ID, radiant)]),
            );
            let tylannts = in_hand(&s, ID);
            assert!(
                is_tradable(s.state(), s.card(tylannts[0].as_str())),
                "radiant {radiant}: Tradable"
            );
            let (hand, mana) = (s.hand(P1).len(), s.state().players.p1.mana.current);
            s.trade(tylannts[0].as_str());
            s.expect_events(json!(["traded", "shuffledIn", "drawn"]));
            assert_eq!(
                s.hand(P1).len(),
                hand,
                "one card went into the deck and one was drawn"
            );
            assert_eq!(s.state().players.p1.mana.current, mana, "at no mana");
            assert_eq!(trades_left(s.state(), P1), 0);
            s.expect_refused(|s| s.trade(tylannts[1].as_str()));
            assert!(s.hand(P1).iter().any(|card| card.id == tylannts[1]));
            s.end_turn().end_turn();
            s.trade(tylannts[1].as_str());
            s.expect_events(json!(["traded", "shuffledIn", "drawn"]));
        }
    }

    #[test]
    fn r1854001_in_too_deep_s_open_quest_is_completed_too() {
        let mut s = holding("tylannt-in-too-deep", json!([IN_TOO_DEEP, ID]));
        s.play(IN_TOO_DEEP, json!({}));
        let tree = backrow_id(&s, IN_TOO_DEEP);
        assert!(completed(s.events(), &tree).is_empty(), "nothing drawn yet");
        s.play(ID, json!({ "zone": 1, "modes": [COMPLETE] }));
        assert_eq!(completed(s.last_events(), &tree), vec![FIRST_QUEST.to_string()]);
        // Its base face asks for its reward, as any completion of it does (R404).
        let pending = s.state().pending.clone().expect("In Too Deep's reward prompt");
        assert_eq!((pending.kind, pending.player_id), (PromptKind::Reward, P1));
    }

    #[test]
    fn r1854001_a_line_hearing_back_is_untouched() {
        let mut s = holding("tylannt-hearing-back", json!([JOB_APPLICATION, VANILLA, ID]));
        s.play(JOB_APPLICATION, json!({}));
        let application = backrow_id(&s, JOB_APPLICATION);
        let resume = in_hand(&s, VANILLA)[0].clone();
        s.activate(
            application.as_str(),
            json!({ "ability": SEND, "targets": pick::id(&resume) }),
        );
        let waiting = subsystems::quest_memory_of(s.card(application.as_str())).expect("its line");
        assert!(waiting.hear_back.is_some(), "Stage 1's reward hears back");
        s.play(ID, json!({ "zone": 1, "modes": [COMPLETE] }));
        assert!(completed(s.last_events(), &application).is_empty());
        assert_eq!(
            subsystems::quest_memory_of(s.card(application.as_str())),
            Some(waiting),
            "the wait is untouched"
        );
    }

    #[test]
    fn r1_recruited_it_completes_nothing() {
        let mut s = scenario(json!({
            "seed": "tylannt-recruited",
            "p1": {
                "hand": [HEIST, card_spec(CALL_TO_ARMS, true)],
                "library": [ID, VANILLA],
                "mana": MANA,
            },
            "p2": { "hand": [VANILLA], "library": filler(8) },
        }));
        s.state_mut().players.p1.auto_end_turn = Some(false);
        s.play(HEIST, json!({ "zone": 1 }));
        answer_first(&mut s);
        s.play(CALL_TO_ARMS, json!({}));
        assert!(s.unit(P1, 1).is_some_and(|unit| unit.def_id == ID) || s.unit(P1, 2).is_some_and(|unit| unit.def_id == ID));
        assert_eq!(stage_of(&s, P1, 1), Some(1));
    }

    #[test]
    fn r1873000_kept_radiant_summons_the_greatest_heist_runs_its_cry_then_completes_its_first_stage_with_the_rest() {
        crate::under_kept(ID, script_before_balance_vg_ii(), kept_radiant_heist);
    }

    fn kept_radiant_heist() {
        let mut s = heists(true, "tylannt-radiant");
        let hand = s.state().players.p1.hand.len();
        s.play(ID, json!({ "zone": 1 }));
        // The Heist's Cry runs first (R411), adding two cards and asking nothing (R5382012); then the completion.
        assert_no_prompt(&s);
        assert!(s.state().players.p1.backrow[1].as_ref().is_some_and(|card| card.def_id == HEIST));
        assert_eq!(s.state().players.p1.hand.len(), hand - 1 + 2);
        assert_eq!(stage_of(&s, P1, 1), Some(2), "the Heist that stood there");
        assert_eq!(stage_of(&s, P1, 2), Some(2), "the Heist it summoned");
        assert_eq!(stage_of(&s, P2, 1), Some(1));
    }

    #[test]
    fn r1873000_kept_radiant_with_a_full_backrow_summons_nothing_and_completes_the_rest() {
        crate::under_kept(ID, script_before_balance_vg_ii(), kept_radiant_full);
    }

    fn kept_radiant_full() {
        let mut s = scenario(json!({
            "seed": "tylannt-full",
            "p1": {
                "hand": [HEIST, card_spec(ID, true)],
                "backrow": [MANA_WELL, MANA_WELL, MANA_WELL, MANA_WELL],
                "library": filler(8),
                "mana": MANA,
            },
            "p2": { "hand": [VANILLA], "library": filler(8) },
        }));
        s.state_mut().players.p1.auto_end_turn = Some(false);
        s.play(HEIST, json!({ "zone": 5 }));
        answer_first(&mut s);
        s.play(ID, json!({ "zone": 1 }));
        assert!(s.state().pending.is_none(), "no Heist summoned, no Discover");
        assert_eq!(stage_of(&s, P1, 5), Some(2));
        let heists = s
            .state()
            .players
            .p1
            .backrow
            .iter()
            .flatten()
            .filter(|card| card.def_id == HEIST)
            .count();
        assert_eq!(heists, 1);
    }

    /// p1's Quest-tagged cards on the field.
    fn quests(s: &Scenario) -> Vec<CardInstance> {
        subsystems::quests_of(s.state(), P1).into_iter().map(|id| s.card(id.as_str()).clone()).collect()
    }

    /// The Quests summoned since the scenario began, read off the summons: a Quest whose reward Tributes it
    /// (VG #121 Cull, R8144000) may have left by now.
    /// The Quests the last action summoned (the setup's Heists are earlier).
    fn embarked(s: &Scenario) -> Vec<CardInstance> {
        collect_events!(
            s.last_events(),
            GameEvent::Summoned { instance_id, .. } => instance_id.clone()
        )
        .into_iter()
        .map(|id| s.card(id.as_str()).clone())
        .filter(|card| tags_of(s.state(), card).contains(&Tag::Quest))
        .collect()
    }

    #[test]
    fn r8566000_the_base_face_offers_both_options() {
        let s = holding("tylannt-offers", json!([ID]));
        let offered: Vec<Vec<String>> = s
            .plays_of(ID)
            .iter()
            .filter_map(|action| match action {
                ActionBody::Play { modes, .. } => modes.clone(),
                _ => None,
            })
            .collect();
        for option in [EMBARK, COMPLETE] {
            assert!(offered.iter().any(|modes| modes == &vec![option.to_string()]), "{option} offered");
        }
    }

    #[test]
    fn r8566000_embark_summons_a_quest_even_while_on_one_and_completes_nothing() {
        let mut s = heists(false, "tylannt-embark-on-one");
        assert!(on_a_quest(s.state(), P1));
        s.play(ID, json!({ "zone": 1, "modes": [EMBARK] }));
        assert_eq!(embarked(&s).len(), 1, "one Quest embarked on");
        assert!(!embarked(&s)[0].radiant);
        assert_eq!(stage_of(&s, P1, 1), Some(1), "the Heist's stage is not completed");
    }

    #[test]
    fn r8566000_complete_embarks_on_nothing() {
        let mut s = holding("tylannt-complete", json!([ID]));
        s.play(ID, json!({ "zone": 1, "modes": [COMPLETE] }));
        assert!(embarked(&s).is_empty());
    }

    #[test]
    fn r8566000_radiant_embarks_then_completes_every_stage_the_new_quests_included() {
        for n in 0..6 {
            let mut s = heists(true, &format!("tylannt-radiant-{n}"));
            s.play(ID, json!({ "zone": 1 }));
            let quests = embarked(&s);
            assert_eq!(quests.len(), 1, "one Quest embarked on");
            let quest = &quests[0];
            assert!(!quest.radiant, "an embarked quest is not Radiant");
            assert!(!completed(s.events(), &quest.id).is_empty(), "{}: its open stage completed", quest.def_id);
            assert_eq!(stage_of(&s, P1, 1), Some(2), "the Heist that stood there");
        }
    }

    #[test]
    fn r7867000_kept_on_no_quest_the_base_face_embarks_on_one_then_completes_its_open_stage() {
        crate::under_kept(ID, script_before_balance_vg_ii(), || {
            let mut s = holding("tylannt-embark", json!([ID]));
            s.play(ID, json!({ "zone": 1 }));
            let quests = embarked(&s);
            assert_eq!(quests.len(), 1, "one Quest embarked on");
            assert!(!completed(s.events(), &quests[0].id).is_empty());
        });
    }

    #[test]
    fn r7867000_kept_on_a_quest_it_embarks_on_none() {
        crate::under_kept(ID, script_before_balance_vg_ii(), || {
            let mut s = heists(false, "tylannt-on-one");
            s.play(ID, json!({ "zone": 1 }));
            assert_eq!(quests(&s).len(), 1, "no second Quest");
            assert_eq!(stage_of(&s, P1, 1), Some(2));
        });
    }

    #[test]
    fn r767000_kept_before_balance_v_the_base_face_embarks_on_nothing() {
        crate::under_kept(ID, script_before_balance_v(), || {
            let mut s = holding("tylannt-kept", json!([ID]));
            s.play(ID, json!({ "zone": 1 }));
            assert!(quests(&s).is_empty());
        });
    }
}
