//! M #6 Me no Likey (SPEC §8.8 row 6, BUILD M10 row M 6). (0) Spell, Epic.
//!   Base:    "Tradable / Give one of your Units to your opponent. If you do, gain mana equal to its cost
//!            + {bonus}." (1)
//!   Radiant: "Tradable / Give one of your Units to your opponent. If you do, gain mana equal to {multiple}
//!            times its cost." (2)
//!
//! R1423's `give_control`: the declared target — a Unit its controller controls, the top of its pile
//! (R13, R81) — moves to the opponent's side, placed per R15, as an entry (R171: summoning sick, fresh
//! exertion), emitting `controlChanged`. Its cost is read before the move: `cost_now` (R65, as it stands
//! on the field; an X Unit costs its X, R396; a token its printed cost). The mana is `gain_mana`,
//! temporary mana that may exceed 4.
//!
//! "If you do": with no free zone on the opponent's side the Unit stays and nothing is gained (R803).
//! The owner doesn't change on the field (§3.2), but a given Unit that dies goes to the opponent's
//! graveyard, the side it died on, as theirs (R2618000). The numbers are declared and read through
//! `param` (R386): `multiple`, which the base face prints none of (R749), and since issue #5347 the base
//! face's `bonus` (R5347005), added once to the cost it gains, which the Radiant face prints none of. Both
//! faces print Tradable since then, a catalog keyword. Before it the base face gained the cost alone, which
//! `script_kept_5347` keeps for those replays (R767000).

use jackioh_engine::effects::{ForEachCardArgs, for_each_card, gain_mana, give_control, instance_of};
use jackioh_engine::prelude::*;

pub const ID: &str = "meditative-006";

/// "Give one of your Units to your opponent."
fn targets() -> Vec<TargetDecl> {
    vec![TargetDecl::target(1, 1, json!({ "side": "ally", "of": ["unit"] }))]
}

/// R5347005: the base face's `bonus`, read when `bonus` (since issue #5347).
fn me_no_likey(bonus: bool) -> CardScripts {
    let base = Script {
        targets: targets(),
        cry: Some(hook(move |ctx| {
            let Some(unit) = instance_of(ctx, &TargetSpec::Chosen { index: None }) else {
                return vec![];
            };
            // The gift's price, read before it moves (R803, R65, R396), and the base face's bonus
            // (R5347005), which the Radiant face prints none of.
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

    // The same script: the Radiant face differs in its declared `multiple` (2) and prints no `bonus`.
    let radiant = base.clone();

    CardScripts { base, radiant }
}

pub fn script() -> CardScripts {
    me_no_likey(true)
}

/// R767000: before issue #5347 the base face gained the Unit's cost alone; `KEPT_SCRIPTS` folds those
/// replays under it.
pub fn script_kept_5347() -> CardScripts {
    me_no_likey(false)
}

// M #6 Me no Likey — SPEC §8.8 row 6, BUILD M10 row M 6: it gives one of your Units to their lane and
// gains its cost on the field; an enemy Unit is no legal target; radiant gains twice the cost.
#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::testkit::*;

    use crate::scenario;

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;

    const LIKELY: &str = "meditative-006";
    const MENACE: &str = "core-019"; // Midrange Menace: Taunt
    const FODDER: &str = "core-015"; // Me and Mr Token
    const BILLY: &str = "classicplus-069"; // Buff Billy
    const FILLER: &str = "core-005"; // Stockpile: a Spell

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
            // (0) played from 9, plus the Menace's 3 and the bonus 1 (R5347005).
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
            // 5, plus the Menace's 3 and the bonus 3.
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
            // 9 − 3 for Billy, nothing for the (0), plus its X of 3 and the bonus 1 (R5347005).
            s.expect_mana(P1, 10);
        }

        #[test]
        fn r803_r2618000_dying_it_goes_to_their_graveyard_as_theirs() {
            let mut s = scenario(json!({
                "p1": { "hand": [LIKELY, FILLER], "mana": 9, "field": [MENACE, FODDER] },
                // No Taunt on their side: the gift is the Menace's to attack (§4.2 step 3).
                "p2": { "hand": [FILLER] },
            }));
            let gift = s.card(FODDER).id.clone();
            let targets = pick::card(&s, FODDER);
            s.play(LIKELY, json!({ "targets": targets }));
            assert_eq!(s.card(&gift).controller, P2);

            // The 9-attack Menace trades into the gift: it dies on their side.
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
            // Twice the Menace's 3.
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

            // Three times the Menace's 3, under the mana ceiling.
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
            // The top of the pile is the gift.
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
