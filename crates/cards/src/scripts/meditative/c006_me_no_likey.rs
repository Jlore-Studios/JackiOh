//! M #6 Me no Likey (SPEC §8.8 row 6, §3.2, §4.2, R13, R15, R65, R81, R171, R386, R396, R749, R803, R1423, R2618000, R5347005).
//! R1423's `give_control`: the target (a Unit its controller controls, top of its pile) moves to the
//! opponent's side, placed per R15, as an entry (R171), emitting `controlChanged`. Its cost is read
//! before the move with `cost_now` (R65; an X Unit its X, R396). The mana is `gain_mana`, temporary,
//! may exceed 4. "If you do": with no free zone on their side the Unit stays and nothing is gained
//! (R803). A given Unit that dies goes to the opponent's graveyard, as theirs (R2618000). Numbers are
//! declared and read through `param` (R386): `multiple` (the base face prints none, R749) and the base
//! face's `bonus` (R5347005).
//! `script_kept_5347` (R767000): before issue #5347 the base face gained the cost alone.

use jackioh_engine::effects::{ForEachCardArgs, for_each_card, gain_mana, give_control, instance_of};
use jackioh_engine::prelude::*;

pub const ID: &str = "meditative-006";

fn targets() -> Vec<TargetDecl> {
    vec![TargetDecl::target(1, 1, json!({ "side": "ally", "of": ["unit"] }))]
}

/// R5347005: the base face's `bonus`, read when `bonus`.
fn me_no_likey(bonus: bool) -> CardScripts {
    let base = Script {
        targets: targets(),
        cry: Some(hook(move |ctx| {
            let Some(unit) = instance_of(ctx, &TargetSpec::Chosen { index: None }) else {
                return vec![];
            };
            // The gift's price, read before it moves (R803, R65, R396), plus the base face's bonus.
            let extra = if bonus && !ctx.radiant { param(&*ctx, "bonus") } else { 0 };
            let gain = cost_now(&*ctx.state, &unit) * param(&*ctx, "multiple") + extra;
            let id = unit.id.clone();
            let moved = id.clone();
            vec![
                give_control(json_as(json!({ "instanceId": id }))),
                for_each_card(ForEachCardArgs {
                    // "If you do": only a Unit that now stands on the opponent's side pays out.
                    cards: Arc::new(move |now: &mut EffectContext<'_>| {
                        let enemy = opponent_of(now.controller);
                        let changed_sides = active_units_of(&*now.state, enemy)
                            .iter()
                            .any(|card| card.id == moved);
                        if gain > 0 && changed_sides {
                            vec![moved.clone()]
                        } else {
                            vec![]
                        }
                    }),
                    each: Arc::new(move |_instance_id: &str| {
                        gain_mana(json_as(json!({ "amount": gain })))
                    }),
                }),
            ]
        })),
        ..Script::default()
    };

    // The same script; the faces differ in declared numbers.
    let radiant = base.clone();

    CardScripts { base, radiant }
}

pub fn script() -> CardScripts {
    me_no_likey(true)
}

/// R767000: before issue #5347 the base face gained the cost alone; kept for those replays.
pub fn script_kept_5347() -> CardScripts {
    me_no_likey(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::testkit::*;

    use crate::scenario;

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;

    const LIKELY: &str = "meditative-006";
    const MENACE: &str = "core-019"; // Midrange Menace
    const FODDER: &str = "core-015"; // Me and Mr Token
    const BILLY: &str = "classicplus-069"; // Buff Billy
    const FILLER: &str = "core-005"; // Stockpile

    use crate::js;

    use crate::matches_object;

    mod meditative_006 {
        use super::*;

        #[test]
        fn r803_gives_your_unit_to_their_lane_and_gains_its_cost() {
            let mut s = scenario(json!({
                "p1": { "hand": [LIKELY, FILLER], "mana": 9, "field": [MENACE] },
                "p2": { "hand": [FILLER], "field": [FODDER] },
            }));
            let menace = s.card(MENACE).id.clone();

            s.play(LIKELY, json!({ "targets": pick::card(&s, MENACE) }));

            let moved = s.card(&menace).clone();
            assert_eq!(moved.controller, P2);
            assert_eq!(moved.owner, P1);
            assert!(matches_object(&js(&moved.zone), &json!({ "row": "units" })));
            s.expect_mana(P1, 13);
        }

        /// R5347005: the base face's bonus is the declared `bonus`, read through `param`, added once.
        #[test]
        fn r5347005_the_bonus_is_declared_and_added_once() {
            let mut s = scenario(json!({
                "p1": { "hand": [LIKELY, FILLER], "mana": 5, "field": [MENACE] },
                "p2": { "hand": [FILLER], "field": [FODDER] },
            }));
            step_param(s.card_mut(LIKELY), "bonus", 2);
            s.play(LIKELY, json!({ "targets": pick::card(&s, MENACE) }));
            s.expect_mana(P1, 11);
        }

        /// R5347005: both faces print Tradable.
        #[test]
        fn r5347005_both_faces_are_tradable() {
            for face in [crate::card_def(LIKELY).base, crate::card_def(LIKELY).radiant] {
                assert!(face.keywords.contains(&Keyword::Tradable), "{}", face.text);
            }
        }

        #[test]
        fn r767000_the_kept_script_gains_the_cost_alone() {
            crate::under_kept(LIKELY, super::super::script_kept_5347(), || {
                let mut s = scenario(json!({
                    "p1": { "hand": [LIKELY, FILLER], "mana": 9, "field": [MENACE] },
                    "p2": { "hand": [FILLER], "field": [FODDER] },
                }));
                s.play(LIKELY, json!({ "targets": pick::card(&s, MENACE) }));
                s.expect_mana(P1, 12);
            });
        }

        #[test]
        fn r803_with_their_row_full_it_stays_and_gains_nothing() {
            let mut s = scenario(json!({
                "p1": { "hand": [LIKELY, FILLER], "mana": 9, "field": [MENACE] },
                "p2": { "hand": [FILLER], "field": [FODDER, FODDER, FODDER, FODDER, FODDER] },
            }));
            let menace = s.card(MENACE).id.clone();

            s.play(LIKELY, json!({ "targets": pick::card(&s, MENACE) }));

            assert_eq!(s.card(&menace).controller, P1);
            s.expect_mana(P1, 9);
        }

        #[test]
        fn r803_an_x_unit_gives_its_x() {
            let mut s = scenario(json!({
                "p1": { "hand": [BILLY, LIKELY, FILLER], "mana": 9 },
                "p2": { "hand": [FILLER] },
            }));
            s.play(BILLY, json!({ "x": 3 }));
            let billy = s.card(BILLY).id.clone();

            s.play(LIKELY, json!({ "targets": pick::card(&s, BILLY) }));

            assert_eq!(s.card(&billy).controller, P2);
            s.expect_mana(P1, 10);
        }

        #[test]
        fn r803_r2618000_dying_it_goes_to_their_graveyard_as_theirs() {
            let mut s = scenario(json!({
                "p1": { "hand": [LIKELY, FILLER], "mana": 9, "field": [MENACE, FODDER] },
                "p2": { "hand": [FILLER] },
            }));
            let gift = s.card(FODDER).id.clone();
            let targets = pick::card(&s, FODDER);
            s.play(LIKELY, json!({ "targets": targets }));
            assert_eq!(s.card(&gift).controller, P2);

            let menace = s.card(MENACE).id.clone();
            s.attack(&menace, &gift);

            let dead = s.card(&gift).clone();
            assert_eq!(dead.zone.z(), ZoneName::Graveyard);
            assert_eq!(dead.owner, P2);
            let theirs: Vec<String> = s.pile(P2, "graveyard").iter().map(|card| card.id.clone()).collect();
            assert!(theirs.contains(&gift));
            assert!(!s.pile(P1, "graveyard").iter().any(|card| card.id == gift));
        }

        #[test]
        fn an_enemy_unit_is_no_legal_target() {
            let mut s = scenario(json!({
                "p1": { "hand": [LIKELY, FILLER], "mana": 9, "field": [MENACE] },
                "p2": { "hand": [FILLER], "field": [FODDER] },
            }));
            let enemy = s.card(FODDER).id.clone();

            s.expect_refused(|s| {
                s.play(LIKELY, json!({ "targets": [{ "pick": "instance", "instanceId": enemy }] }))
            });
        }

        #[test]
        fn radiant_gains_twice_the_cost() {
            let mut s = scenario(json!({
                "p1": { "hand": [{ "def": LIKELY, "radiant": true }, FILLER], "mana": 9, "field": [MENACE] },
                "p2": { "hand": [FILLER], "field": [FODDER] },
            }));
            let menace = s.card(MENACE).id.clone();

            s.play(LIKELY, json!({ "targets": pick::card(&s, MENACE) }));

            assert_eq!(s.card(&menace).controller, P2);
            s.expect_mana(P1, 15);
        }

        #[test]
        fn r386_radiant_multiple_reads_through_param() {
            let mut s = scenario(json!({
                "p1": { "hand": [{ "def": LIKELY, "radiant": true }, FILLER], "mana": 5, "field": [MENACE] },
                "p2": { "hand": [FILLER] },
            }));
            step_param(s.card_mut(LIKELY), "multiple", 1);

            s.play(LIKELY, json!({ "targets": pick::card(&s, MENACE) }));

            s.expect_mana(P1, 14);
        }

        #[test]
        fn r13_only_the_top_of_a_pile_is_a_legal_target() {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [LIKELY, FILLER],
                    "mana": 9,
                    "field": [FODDER, { "def": MENACE, "stack": true }],
                },
                "p2": { "hand": [FILLER] },
            }));
            let dormant = s.card(FODDER).id.clone();

            s.expect_refused(|s| {
                s.play(LIKELY, json!({ "targets": [{ "pick": "instance", "instanceId": dormant }] }))
            });
            s.play(LIKELY, json!({ "targets": pick::card(&s, MENACE) }));
            assert_eq!(s.card(MENACE).controller, P2);
        }

        #[test]
        fn r15_it_lands_in_its_own_lane_when_that_is_free() {
            let mut s = scenario(json!({
                "p1": { "hand": [LIKELY, FILLER], "mana": 9, "field": [FODDER, { "def": MENACE, "lane": 3 }] },
                "p2": { "hand": [FILLER] },
            }));
            let menace = s.card(MENACE).id.clone();

            s.play(LIKELY, json!({ "targets": pick::card(&s, MENACE) }));

            assert_eq!(s.unit(P2, 3).map(|unit| unit.id), Some(menace));
        }

        #[test]
        fn r15_else_their_first_free_unit_zone() {
            let mut s = scenario(json!({
                "p1": { "hand": [LIKELY, FILLER], "mana": 9, "field": [MENACE] },
                "p2": { "hand": [FILLER], "field": [FODDER, FODDER] },
            }));
            let menace = s.card(MENACE).id.clone();

            s.play(LIKELY, json!({ "targets": pick::card(&s, MENACE) }));

            // Lane 1 is taken on their side, so the leftmost free one, lane 3.
            assert_eq!(s.unit(P2, 3).map(|unit| unit.id), Some(menace));
        }

        #[test]
        fn r171_it_is_summoning_sick_for_them() {
            let mut s = scenario(json!({
                "p1": { "hand": [LIKELY, FILLER], "mana": 9, "field": [MENACE] },
                "p2": { "hand": [FILLER], "library": [FILLER, FILLER] },
            }));
            let menace = s.card(MENACE).id.clone();

            s.play(LIKELY, json!({ "targets": pick::card(&s, MENACE) }));

            let gift = s.card(&menace).clone();
            assert_eq!(gift.summoned_turn, Some(s.state().turn));
            assert!(is_sick(s.state(), &gift), "an entry: summoning sick for its new controller");
        }

        #[test]
        fn control_changed_is_reported_publicly() {
            let mut s = scenario(json!({
                "p1": { "hand": [LIKELY, FILLER], "mana": 9, "field": [MENACE] },
                "p2": { "hand": [FILLER] },
            }));
            let menace = s.card(MENACE).id.clone();

            s.play(LIKELY, json!({ "targets": pick::card(&s, MENACE) }));

            let changed: Vec<Value> = s
                .last_events()
                .iter()
                .filter(|event| matches!(event, GameEvent::ControlChanged { .. }))
                .map(js)
                .collect();
            assert_eq!(changed.len(), 1);
            assert!(matches_object(
                &changed[0],
                &json!({ "type": "controlChanged", "instanceId": menace, "controller": "p2", "row": "units", "lane": 1 })
            ));
        }
    }
}
