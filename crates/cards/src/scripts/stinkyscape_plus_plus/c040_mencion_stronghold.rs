//! SPEC §8.15 S++ #40 Mencion Stronghold (R62, R5685002, R2476000, R8686001).
//! Aura: your Units have its stance, changed each start of your turn. R8686001: the stance it holds shows as a
//! check after its name in the list (R2476000).

use indexmap::IndexSet;
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-040";

const STANCE: &str = "stance";
const STEP: &str = "chooseStance";
const PROMPT: &str = "Choose a different stance";
const IMMUNE: &str = "Immune to Spells";
const ARMOR: &str = "Armor 10";
const INDESTRUCTIBLE: &str = "Indestructible";
const EVASIVE: &str = "Evasive";
const STANCES: [&str; 4] = [IMMUNE, ARMOR, INDESTRUCTIBLE, EVASIVE];
const STANCE_ARMOR: i32 = 10;

fn keyword_of(stance: &str, armor: i32) -> Keyword {
    match stance {
        ARMOR => Keyword::Armor { n: armor },
        INDESTRUCTIBLE => Keyword::Indestructible,
        EVASIVE => Keyword::Evasive,
        _ => Keyword::ImmuneToSpells,
    }
}

fn current(ctx: &EffectContext<'_>) -> String {
    recalled(ctx, STANCE)
        .and_then(|stance| stance.as_str().map(str::to_string))
        .unwrap_or_else(|| IMMUNE.to_string())
}

fn others(now: &str) -> Vec<&'static str> {
    STANCES.into_iter().filter(|stance| *stance != now).collect()
}

fn remember_stance(ctx: &EffectContext<'_>) -> Vec<Effect> {
    match chosen_options(ctx)
        .into_iter()
        .find(|picked| STANCES.contains(&picked.as_str()))
    {
        Some(stance) => vec![remember(json_as(json!({ "key": STANCE, "value": stance })))],
        None => vec![],
    }
}

fn stance_aura() -> AuraHook {
    aura_hook(|args: HookArgs<'_>| {
        let yours: IndexSet<String> = active_units_of(args.state, args.self_.controller)
            .iter()
            .map(|unit| unit.id.clone())
            .collect();
        let stance = args
            .self_
            .memory
            .get(STANCE)
            .and_then(Value::as_str)
            .unwrap_or(IMMUNE);
        let armor = param_or(&args, "armor", STANCE_ARMOR);
        vec![AuraEntry {
            applies: Box::new(move |unit: &CardInstance| yours.contains(&unit.id)),
            mod_: StatMod {
                keywords: Some(vec![keyword_of(stance, armor)]),
                ..StatMod::default()
            },
        }]
    })
}

/// R8686001: a check after the stance it holds, as C+ #34 marks its chosen line.
fn preview() -> PreviewHook {
    condition_hook(|ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        if ctx.zone != ConditionZone::Field {
            return vec![];
        }
        let stance = ctx.self_.memory.get(STANCE).and_then(Value::as_str).unwrap_or(IMMUNE);
        let label = match stance {
            ARMOR => format!("Armor {}", param_or(&ctx, "armor", STANCE_ARMOR)),
            other => other.to_string(),
        };
        vec![PreviewValue { label, value: 1, display: Some("✓".to_string()), ids: None }]
    })
}

fn stronghold(start_of_turn: Hook) -> Script {
    Script {
        preview: Some(preview()),
        aura: Some(stance_aura()),
        start_of_turn: Some(start_of_turn),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    let base = stronghold(hook(|ctx| {
        vec![remember_random(json_as(
            json!({ "key": STANCE, "options": others(&current(ctx)) }),
        ))]
    }));
    let radiant = Script {
        modes: vec![ModeDecl {
            kind: PromptKind::Mode,
            options: STANCES.iter().map(|stance| stance.to_string()).collect(),
        }],
        cry: Some(hook(|ctx| remember_stance(ctx))),
        resume: IndexMap::from([(STEP, hook(|ctx| remember_stance(ctx)))]),
        ..stronghold(hook(|ctx| {
            vec![choose_mode(json_as(json!({
                "options": others(&current(ctx)),
                "step": STEP,
                "prompt": PROMPT,
            })))]
        }))
    };
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    const UNIT: &str = "stand-in (1) 2/2";
    const IMMUNE: &str = "immune";
    const ARMOR: &str = "armor";
    const INDESTRUCTIBLE: &str = "indestructible";
    const EVASIVE: &str = "evasive";
    const STANCE_ARMOR: i32 = 10;
    const OTHERS: usize = 3;
    const SEEDS: usize = 24;

    fn stronghold(seed: &str, radiant: bool, played: bool) -> Scenario {
        let (hand, backrow) = if played {
            (json!([card_spec(ID, radiant)]), json!([]))
        } else {
            (
                json!([]),
                json!([{ "def": ID, "radiant": radiant, "faceUp": true }]),
            )
        };
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": hand, "backrow": backrow, "field": [UNIT], "library": filler(8) },
            "p2": { "field": [UNIT], "library": filler(8) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    fn played(seed: &str) -> Scenario {
        let mut s = stronghold(seed, false, true);
        s.play(ID, json!({}));
        s
    }

    /// The stances the Unit in `player`'s lane 1 holds, by keyword.
    fn stances(s: &Scenario, player: PlayerId) -> Vec<&'static str> {
        let keywords = s.stats(s.unit_at(player, 1)).keywords;
        let mut held = Vec::new();
        if has_keyword(&keywords, KeywordKind::ImmuneToSpells) {
            held.push(IMMUNE);
        }
        if has_keyword(&keywords, KeywordKind::Armor) {
            held.push(ARMOR);
        }
        if has_keyword(&keywords, KeywordKind::Indestructible) {
            held.push(INDESTRUCTIBLE);
        }
        if has_keyword(&keywords, KeywordKind::Evasive) {
            held.push(EVASIVE);
        }
        held
    }

    fn one_stance(s: &Scenario) -> &'static str {
        let held = stances(s, P1);
        assert_eq!(held.len(), 1, "your Units hold one stance: {held:?}");
        if held[0] == ARMOR {
            assert_eq!(armor_of(&s.stats(s.unit_at(P1, 1)).keywords), STANCE_ARMOR);
        }
        held[0]
    }

    fn naming(options: &[String], word: &str) -> String {
        must(
            options
                .iter()
                .find(|option| option.to_lowercase().contains(word))
                .cloned(),
            "an option naming the stance",
        )
    }

    /// Plays the Radiant face choosing `word`: a mode of the play, or the choice it opens.
    fn play_choosing(s: &mut Scenario, word: &str) {
        let chosen = s.plays_of(ID).into_iter().find(|play| {
            matches!(play, ActionBody::Play { modes: Some(modes), .. }
                if modes.iter().any(|mode| mode.to_lowercase().contains(word)))
        });
        match chosen {
            Some(play) => {
                s.act(play, P1, "play Mencion Stronghold choosing its stance");
            }
            None => {
                s.play(ID, json!({}));
                let option = naming(&s.prompt_modes(), word);
                s.answer(json!(option));
            }
        }
        assert_no_prompt(s);
    }

    fn turn_start_choice(s: &Scenario) -> Vec<String> {
        let asked = s.state().pending.as_ref().map(|pending| pending.player_id);
        assert_eq!(asked, Some(P1), "a stance choice opens for its controller");
        s.prompt_modes()
    }

    mod base {
        use super::*;

        #[test]
        fn r5685002_played_your_units_have_immune_to_spells() {
            let s = played("spp-040-play");
            assert_eq!(one_stance(&s), IMMUNE);
        }

        #[test]
        fn r5685002_enemy_units_never_have_its_stance() {
            let mut s = played("spp-040-theirs");
            assert!(stances(&s, P2).is_empty());
            crate::next_turn_of(&mut s, P1);
            assert!(stances(&s, P2).is_empty());
        }

        #[test]
        fn r62_at_the_start_of_your_turn_it_switches_to_a_random_different_stance() {
            for n in 0..SEEDS / 3 {
                let mut s = played(&format!("spp-040-switch-{n}"));
                crate::next_turn_of(&mut s, P1);
                assert_ne!(one_stance(&s), IMMUNE, "seed {n}");
            }
        }

        #[test]
        fn r5685002_each_other_stance_comes_up_over_the_seeds() {
            let mut seen: Vec<&str> = Vec::new();
            for n in 0..SEEDS {
                let mut s = played(&format!("spp-040-random-{n}"));
                crate::next_turn_of(&mut s, P1);
                let stance = one_stance(&s);
                if !seen.contains(&stance) {
                    seen.push(stance);
                }
            }
            seen.sort_unstable();
            assert_eq!(seen, [ARMOR, EVASIVE, INDESTRUCTIBLE]);
        }

        #[test]
        fn r5685002_each_switch_leaves_the_stance_it_held() {
            let mut s = played("spp-040-again");
            crate::next_turn_of(&mut s, P1);
            let first = one_stance(&s);
            crate::next_turn_of(&mut s, P1);
            assert_ne!(one_stance(&s), first);
        }

        #[test]
        fn r62_it_does_not_switch_at_the_start_of_the_opponents_turn() {
            let mut s = played("spp-040-their-turn");
            s.end_turn();
            assert_eq!(one_stance(&s), IMMUNE);
        }

        #[test]
        fn r62_the_base_face_asks_nothing_at_the_start_of_your_turn() {
            let mut s = played("spp-040-asks");
            crate::next_turn_of(&mut s, P1);
            assert_no_prompt(&s);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5685002_as_it_is_played_you_choose_its_stance() {
            let mut s = stronghold("spp-040-choose", true, true);
            play_choosing(&mut s, EVASIVE);
            assert_eq!(one_stance(&s), EVASIVE);
        }

        #[test]
        fn choosing_armor_gives_your_units_armor_10() {
            let mut s = stronghold("spp-040-armor", true, true);
            play_choosing(&mut s, ARMOR);
            assert_eq!(one_stance(&s), ARMOR);
        }

        #[test]
        fn r5685002_on_the_field_without_a_play_it_holds_immune_to_spells() {
            let s = stronghold("spp-040-unplayed", true, false);
            assert_eq!(one_stance(&s), IMMUNE);
        }

        #[test]
        fn r62_at_the_start_of_your_turn_you_choose_a_different_stance() {
            let mut s = stronghold("spp-040-turn", true, false);
            crate::next_turn_of(&mut s, P1);
            let options = turn_start_choice(&s);
            assert_eq!(options.len(), OTHERS, "{options:?}");
            let pick = naming(&options, INDESTRUCTIBLE);
            s.answer(json!(pick));
            assert_eq!(one_stance(&s), INDESTRUCTIBLE);
        }

        #[test]
        fn r5685002_the_turn_start_choice_never_offers_the_stance_it_holds() {
            let mut s = stronghold("spp-040-offer", true, true);
            play_choosing(&mut s, EVASIVE);
            crate::next_turn_of(&mut s, P1);
            let options = turn_start_choice(&s);
            let held = options
                .iter()
                .any(|option| option.to_lowercase().contains(EVASIVE));
            assert!(!held, "{options:?}");
            for word in [IMMUNE, ARMOR, INDESTRUCTIBLE] {
                naming(&options, word);
            }
        }

        #[test]
        fn r62_no_choice_opens_at_the_start_of_the_opponents_turn() {
            let mut s = stronghold("spp-040-their-turn", true, false);
            s.end_turn();
            assert_no_prompt(&s);
            assert_eq!(one_stance(&s), IMMUNE);
        }

        #[test]
        fn r5685002_enemy_units_never_have_the_chosen_stance() {
            let mut s = stronghold("spp-040-enemy", true, true);
            play_choosing(&mut s, INDESTRUCTIBLE);
            assert!(stances(&s, P2).is_empty());
        }
    }

    #[test]
    fn r5685002_a_dormant_unit_of_yours_holds_no_stance() {
        let s = scenario(json!({
            "seed": "spp-040-r5685002",
            "p1": {
                "backrow": [{ "def": ID, "faceUp": true }],
                "field": [UNIT, { "def": UNIT, "slumber": { "turns": 2 } }],
                "library": filler(8),
            },
            "p2": { "field": [UNIT], "library": filler(8) },
        }));
        assert_eq!(stances(&s, P1), [IMMUNE]);
        let dormant = s.unit_at(P1, 2);
        assert!(!has_keyword(
            &s.stats(&dormant).keywords,
            KeywordKind::ImmuneToSpells
        ));
        assert!(stances(&s, P2).is_empty());
    }

    mod r8686001_shows_what_it_remembers {
        use super::*;
        fn board(def: Value) -> Scenario {
            scenario(json!({
                "seed": "remembered",
                "p1": { "backrow": [def], "hand": [FILLER, FILLER], "library": crate::filler(4), "mana": 10 },
                "p2": idle(),
            }))
        }

        fn checked(stance: &str) -> Vec<(String, i32, Option<String>)> {
            vec![(stance.to_string(), 1, Some("✓".to_string()))]
        }

        #[test]
        fn r8686001_it_checks_the_stance_it_holds_immune_to_spells_before_any() {
            let mut s = board(json!({ "def": super::super::ID, "faceUp": true }));
            let id = s.card(super::super::ID).id.clone();
            assert_eq!(crate::preview_seen(&s, P1, &id), checked(super::super::IMMUNE));
            crate::remembering(&mut s, &id, super::super::STANCE, json!(super::super::EVASIVE));
            assert_eq!(crate::preview_seen(&s, P2, &id), checked(super::super::EVASIVE));
        }
    }
}
