//! SPEC §8.11 TG #2 Personal Trainer (R1420, R2194000).
//! Another friendly Human as target (granted tag counts, R923; Help aim, R656; §10.4 layer 4 buff).
//! A Cry (R1): a play picks in hand (R81, R90), a Cry triggered on the field asks again, and neither offers
//! the Trainer itself (R2196000); with no other Human the Cry fizzles (R90). R767000 keeps the older script.
//! R386: its stats read through `param`, so an upgrade or a degrade moves them.

use jackioh_engine::effects::buff;
use jackioh_engine::prelude::*;

pub const ID: &str = "traininggrounds-002";

fn targets() -> Vec<TargetDecl> {
    vec![TargetDecl {
        aim: Some(TargetAim::Help),
        ..TargetDecl::target(1, 1, json!({ "side": "ally", "of": ["unit"], "tags": ["Human"], "excludeSelf": true }))
    }]
}

pub fn script() -> CardScripts {
    let base = Script {
        targets: targets(),
        cry: Some(hook(|ctx| {
            let amount = param(&*ctx, "buff");
            vec![buff(json_as(json!({ "target": { "of": "chosen" }, "attack": amount, "health": amount })))]
        })),
        ..Script::default()
    };
    // Same script on both faces; `param` reads the declared `buff`.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    const TRAINER: &str = super::ID;
    const HUMAN: &str = "traininggrounds-001"; // Spikey Steven: Human
    const BEAST: &str = "core-012"; // Duplicating Felinors: Felinor: no Human
    const REWIND: &str = "classic-054"; // Rewind: triggers a Cry on the field

    /// p1 holds the Trainer, a Human in lane 1 and a Felinor in lane 2; p2 a Human in lane 1.
    fn trainer(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": { "hand": [card_spec(TRAINER, radiant), FILLER], "field": [HUMAN, BEAST] },
            "p2": { "hand": [FILLER], "field": [HUMAN] },
        }))
    }

    fn offered(s: &Scenario) -> Vec<String> {
        pick::instance_ids(&s.play_targets(TRAINER))
            .into_iter()
            .collect::<IndexSet<String>>()
            .into_iter()
            .collect()
    }

    fn buffed_count(s: &Scenario) -> usize {
        s.last_events()
            .iter()
            .filter(|event| matches!(event, GameEvent::Buffed { .. }))
            .count()
    }

    mod base {
        use super::*;

        #[test]
        fn s10_4_the_chosen_friendly_human_gets_2_2_permanently() {
            let mut s = trainer(false);
            let human = s.unit_at(P1, 1);
            let targets = pick::unit_at(&s, P1, 1);
            s.play(TRAINER, json!({ "targets": targets, "zone": 3 }));
            assert_eq!(buffed_count(&s), 1);
            s.expect_stats(&human, json!({ "attack": 7, "health": 4, "maxHealth": 4 }));
            s.end_turn().end_turn();
            s.expect_stats(&human, json!({ "attack": 7, "health": 4 }));
        }

        #[test]
        fn r81_an_enemy_human_and_a_friendly_non_human_are_no_legal_picks() {
            let mut s = trainer(false);
            let enemy = s.unit_at(P2, 1);
            let beast = s.unit_at(P1, 2);
            let offered = offered(&s);
            assert_eq!(offered, vec![s.unit_at(P1, 1).id]);
            assert!(!offered.contains(&enemy.id) && !offered.contains(&beast.id));
            let at_enemy = pick::unit_at(&s, P2, 1);
            s.expect_refused(|s| s.play(TRAINER, json!({ "targets": at_enemy })));
            let at_beast = pick::unit_at(&s, P1, 2);
            s.expect_refused(|s| s.play(TRAINER, json!({ "targets": at_beast })));
        }

        #[test]
        fn r90_with_no_other_human_it_is_played_the_cry_fizzles_and_it_enters_3_2() {
            let mut s = scenario(json!({
                "p1": { "hand": [TRAINER, FILLER], "field": [BEAST] },
                "p2": { "hand": [FILLER], "field": [HUMAN] },
            }));
            s.play(TRAINER, json!({}));
            s.expect_in_zone(TRAINER, "field");
            s.expect_stats(TRAINER, json!({ "attack": 3, "health": 2 }));
            assert_eq!(buffed_count(&s), 0);
            let beast = s.unit_at(P1, 1);
            s.expect_stats(&beast, json!({ "attack": 3, "health": 4 }));
        }

        #[test]
        fn r923_a_unit_given_the_human_tag_is_a_legal_pick() {
            let mut s = trainer(false);
            let beast = s.unit_at(P1, 2);
            s.card_mut(&beast).granted_tags = Some(vec![Tag::Human]);
            assert!(offered(&s).contains(&beast.id));
            let targets = pick::unit_at(&s, P1, 2);
            s.play(TRAINER, json!({ "targets": targets }));
            s.expect_stats(&beast, json!({ "attack": 5, "health": 6 }));
        }

        #[test]
        fn r386_an_upgrade_gives_3_3_a_degrade_1_1() {
            for (step, gain) in [(1, 3), (-1, 1)] {
                let mut s = trainer(false);
                step_param(s.card_mut(TRAINER), "buff", step);
                let human = s.unit_at(P1, 1);
                let targets = pick::unit_at(&s, P1, 1);
                s.play(TRAINER, json!({ "targets": targets }));
                s.expect_stats(&human, json!({ "attack": 5 + gain, "health": 2 + gain }));
            }
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn s10_4_a_6_4_that_gives_the_chosen_friendly_human_4_4() {
            let mut s = trainer(true);
            let human = s.unit_at(P1, 1);
            let targets = pick::unit_at(&s, P1, 1);
            s.play(TRAINER, json!({ "targets": targets }));
            s.expect_stats(TRAINER, json!({ "attack": 6, "health": 4 }));
            s.expect_stats(&human, json!({ "attack": 9, "health": 6, "maxHealth": 6 }));
        }

        #[test]
        fn r2196000_the_radiant_face_cannot_pick_itself() {
            let mut s = scenario(json!({
                "p1": { "hand": [card_spec(TRAINER, true), FILLER], "field": [BEAST] },
                "p2": { "hand": [FILLER] },
            }));
            let me = s.card(TRAINER).id.clone();
            assert!(!offered(&s).contains(&me));
            let at_itself = pick::card(&s, TRAINER);
            s.expect_refused(|s| s.play(TRAINER, json!({ "targets": at_itself })));
            // Played with no pick, it is the only Human of yours and the Cry fizzles: it stays 6/4.
            s.play(TRAINER, json!({}));
            s.expect_stats(TRAINER, json!({ "attack": 6, "health": 4, "maxHealth": 4 }));
            assert_eq!(buffed_count(&s), 0);
        }
    }

    /// p1's Trainer already on the field in lane 3 beside `others`, Rewind in hand; p2 a Human.
    fn on_the_field(radiant: bool, others: Value) -> Scenario {
        let mut field = vec![json!({ "def": TRAINER, "radiant": radiant, "lane": 3 })];
        field.extend(others.as_array().cloned().unwrap_or_default());
        crate::scenario(json!({
            "p1": { "field": field, "hand": [REWIND, FILLER] },
            "p2": { "field": [HUMAN], "hand": [FILLER] },
        }))
    }

    fn rewind_the_trainer(s: &mut Scenario) {
        let me = s.card(TRAINER).id.clone();
        s.play(REWIND, json!({ "targets": pick::id(&me) }));
    }

    /// The instance ids the open prompt offers, sorted.
    fn prompted(s: &Scenario) -> Vec<String> {
        let pending = js(&s.state().pending);
        let mut ids: Vec<String> = pending["options"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|option| option["selection"]["instanceId"].as_str().map(str::to_string))
            .collect();
        ids.sort();
        ids
    }

    fn sorted(mut ids: Vec<String>) -> Vec<String> {
        ids.sort();
        ids
    }

    #[test]
    fn r2196000_a_cry_triggered_on_the_field_offers_your_other_humans_and_never_the_trainer() {
        for (radiant, gain) in [(false, 2), (true, 4)] {
            let others = json!([{ "def": HUMAN, "lane": 1 }, { "def": HUMAN, "lane": 2 }]);
            let mut s = on_the_field(radiant, others);
            let (first, second) = (s.unit_at(P1, 1), s.unit_at(P1, 2));
            let mine = s.stats(TRAINER).attack;
            rewind_the_trainer(&mut s);
            assert_eq!(prompted(&s), sorted(vec![first.id.clone(), second.id.clone()]));
            let before = s.stats(&second).attack;
            s.answer(json!(second.id));
            assert_eq!(s.stats(&second).attack, before + gain, "radiant {radiant}");
            assert_eq!(s.stats(&first).attack, before, "the other is left alone");
            assert_eq!(s.stats(TRAINER).attack, mine);
        }
    }

    #[test]
    fn r2196000_a_triggered_cry_with_no_other_human_does_nothing() {
        for radiant in [false, true] {
            let mut s = on_the_field(radiant, json!([{ "def": BEAST, "lane": 1 }]));
            let mine = s.stats(TRAINER);
            rewind_the_trainer(&mut s);
            assert!(s.state().pending.is_none(), "radiant {radiant}");
            assert!(!s.events().iter().any(|event| matches!(event, GameEvent::Buffed { .. })));
            let after = s.stats(TRAINER);
            assert_eq!((after.attack, after.max_health), (mine.attack, mine.max_health));
        }
    }

    #[test]
    fn r2196000_r767000_the_script_kept_from_before_9070_offers_the_trainer_too() {
        crate::under_kept(TRAINER, crate::history::personal_trainer_before_9070(), || {
            for radiant in [false, true] {
                let mut s = on_the_field(radiant, json!([{ "def": HUMAN, "lane": 1 }]));
                let (me, other) = (s.card(TRAINER).id.clone(), s.unit_at(P1, 1).id);
                rewind_the_trainer(&mut s);
                assert_eq!(prompted(&s), sorted(vec![me, other]), "radiant {radiant}");
            }
        });
    }
}
