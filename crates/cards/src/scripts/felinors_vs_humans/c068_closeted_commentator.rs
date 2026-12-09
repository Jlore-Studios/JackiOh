//! FvH #68 Closeted Commentator (SPEC §8.14 row 68; R3536001, R177, R3536000, R3536003, R923, R963).
//! "Evolves when" (R3536001). Base: its own trigger on `transformed`, any card of either side in any zone
//! while it stands (a hidden zone's transform shows only that it happened, R177), as IA #112's. Radiant: an
//! always-true `evolves_when`, so it evolves at the first settled state check after it enters. Once
//! (R3536000), multiplier as ever (R3536003). Evolve: `grant_tag` Felinor on itself (R923) and
//! `allure_enemy_units`, each enemy stolen at its controller's next turn start, or destroyed with no room (R963).

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-068";

fn unevolved(ctx: &EffectContext<'_>) -> bool {
    ctx.live_self().is_some_and(|me| me.evolved != Some(true))
}

fn come_out() -> Hook {
    hook(|_ctx| {
        vec![
            grant_tag(GrantTagArgs {
                target: Some(TargetSpec::SelfCard),
                instance_id: None,
                tag: Tag::Felinor,
            }),
            allure_enemy_units(),
        ]
    })
}

pub fn script() -> CardScripts {
    let base = Script {
        triggers: vec![
            TriggerDef::new("closeted-commentator", &[GameEventType::Transformed], |ctx, _event| {
                if !unevolved(ctx) {
                    return vec![];
                }
                vec![evolve(json_as(json!({ "target": { "of": "self" } })))]
            })
            .with_when(|ctx, _event| unevolved(ctx)),
        ],
        evolve: Some(come_out()),
        ..Script::default()
    };
    let radiant = Script {
        evolves_when: Some(read_hook(|_args| true)),
        evolve: Some(come_out()),
        ..Script::default()
    };
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const POLYMORPH: &str = "meditative-024";
    const SPELL: &str = "stand-in (0) Spell";
    const OTHER: &str = "stand-in (1) 3/3";

    fn evolved(s: &Scenario) -> bool {
        s.card(ID).evolved == Some(true)
    }

    fn is_felinor(s: &Scenario) -> bool {
        tags_of(s.state(), s.card(ID)).contains(&Tag::Felinor)
    }

    fn enemy_units(s: &Scenario) -> usize {
        active_units_of(s.state(), P2).len()
    }

    mod base {
        use super::*;

        fn watching() -> Scenario {
            scenario(json!({
                "p1": { "field": [ID, OTHER], "hand": [POLYMORPH, SPELL, FILLER] },
                "p2": { "field": [OTHER], "hand": [FILLER] },
            }))
        }

        #[test]
        fn an_enemy_units_transform_evolves_it_into_a_felinor_that_allures_every_enemy_unit() {
            let mut s = watching();
            let theirs = s.unit_at(P2, 1).id;
            assert!(!is_felinor(&s));
            s.play(POLYMORPH, pick::targets(pick::id(&theirs)));
            assert!(evolved(&s));
            assert!(is_felinor(&s));
            assert_eq!(enemy_units(&s), 1, "the Allure lands on its controller's next turn");
            s.end_turn().end_turn();
            assert_eq!(enemy_units(&s), 0, "stolen at the start of p1's next turn");
            assert_eq!(active_units_of(s.state(), P1).len(), 3);
        }

        #[test]
        fn a_transform_on_its_own_side_counts_too() {
            let mut s = watching();
            let mine = s.unit_at(P1, 2).id;
            s.play(POLYMORPH, pick::targets(pick::id(&mine)));
            assert!(evolved(&s));
            assert!(is_felinor(&s));
        }

        #[test]
        fn r3536000_a_second_transform_evolves_it_no_more() {
            let mut s = scenario(json!({
                "p1": { "field": [ID, OTHER], "hand": [POLYMORPH, POLYMORPH, FILLER], "mana": 10 },
                "p2": { "field": [OTHER, OTHER], "hand": [FILLER] },
            }));
            let (first, second) = (s.unit_at(P2, 1).id, s.unit_at(P2, 2).id);
            let polymorphs: Vec<CardInstance> = s
                .hand(P1)
                .into_iter()
                .filter(|card| card.def_id == POLYMORPH)
                .collect();
            s.play(&polymorphs[0], pick::targets(pick::id(&first)));
            assert!(evolved(&s));
            s.play(&polymorphs[1], pick::targets(pick::id(&second)));
            assert_eq!(s.count(GameEventType::Evolved), 1, "it evolves once");
        }

        #[test]
        fn no_transform_no_evolve() {
            let mut s = watching();
            s.play(SPELL, json!({}));
            assert!(!evolved(&s));
            assert!(!is_felinor(&s));
            s.end_turn().end_turn();
            assert_eq!(enemy_units(&s), 1);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn played_it_evolves_at_once_into_a_felinor_that_allures_every_enemy_unit() {
            let mut s = scenario(json!({
                "p1": { "hand": [{ "def": ID, "radiant": true }, FILLER] },
                "p2": { "field": [OTHER, OTHER], "hand": [FILLER] },
            }));
            s.play(ID, json!({}));
            assert!(evolved(&s));
            assert!(is_felinor(&s));
            assert_eq!(enemy_units(&s), 2);
            s.end_turn().end_turn();
            assert_eq!(enemy_units(&s), 0);
            assert_eq!(active_units_of(s.state(), P1).len(), 3);
        }

        #[test]
        fn r3536000_it_evolves_once_however_many_state_checks_follow() {
            let mut s = scenario(json!({
                "p1": { "hand": [{ "def": ID, "radiant": true }, SPELL, FILLER], "library": filler(4) },
                "p2": { "field": [OTHER], "hand": [FILLER], "library": filler(4) },
            }));
            s.play(ID, json!({}));
            s.play(SPELL, json!({}));
            s.end_turn().end_turn();
            assert_eq!(s.count(GameEventType::Evolved), 1, "it evolves once");
        }

        #[test]
        fn summoned_it_evolves_at_the_next_state_check() {
            let mut s = scenario(json!({
                "p1": { "hand": [SPELL, FILLER] },
                "p2": { "field": [OTHER], "hand": [FILLER] },
            }));
            run_as(
                &mut s,
                summon(json_as(json!({ "defId": ID, "radiant": true }))),
                P1,
            );
            s.expect_in_zone(ID, "field");
            s.play(SPELL, json!({}));
            assert!(evolved(&s));
            assert!(is_felinor(&s));
            s.end_turn().end_turn();
            assert_eq!(enemy_units(&s), 0, "the Allure stole the enemy Unit");
        }
    }
}
