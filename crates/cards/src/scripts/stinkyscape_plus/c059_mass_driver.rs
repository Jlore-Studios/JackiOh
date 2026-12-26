//! SPEC §8.12 S+ #59 Mass Driver (R3556007; R62, R1181000, R1420, R1840002, R3549001, R3828000, R4992000,
//! R767000). No Flexible, no stats (R3828000). The Activate queues an unwatched `delay` (R1181000): at its
//! controller's Nth own turn start it delivers three of S+ #53's finds (R9280005), each a random S+ Mineral
//! at (0) or a Resource (R3549001), Radiant on the Radiant face.
//! It lands if the Driver is gone (R3556007); a full hand burns the rest (§2.4). Its badge leaves the
//! count to the view, which adds " in N turns" (R4992000).

use jackioh_engine::prelude::*;
use jackioh_engine::prompts::RESUME_HOOK;

pub const ID: &str = "stinkyscapeplus-059";

/// Before #9280: two Minerals and a Resource.
const MINERALS: i32 = 2;
const RESOURCES: i32 = 1;
/// R9280005: three finds (the declared `cards`), each a Mineral or a Resource by S+ #53's chance.
const FINDS: i32 = 3;
const MINERAL_COST: i32 = 0;
const DELIVER: &str = "deliver";
const DRIVE: &str = "drive";

fn delivered(radiant: bool) -> Script {
    let label = if radiant {
        "In {count|turn|turns}: add {cards|random Radiant Mineral or Radiant Resource|random Radiant Minerals or Radiant Resources}, the Minerals at ({setCost})"
    } else {
        "In {count|turn|turns}: add {cards|random Mineral or Resource|random Minerals or Resources}, the Minerals at ({setCost})"
    };
    let mut script = mass_driver(radiant, false);
    for drive in &mut script.activations {
        drive.label = label.to_string();
        drive.run = hook(|ctx| {
            let what = match param_or(&*ctx, "cards", FINDS) {
                1 => "1 Mineral or Resource".to_string(),
                n => format!("{n} Minerals or Resources"),
            };
            vec![drive_in(ctx, &what, param(&*ctx, "count"))]
        });
    }
    script.resume = IndexMap::from([(
        DELIVER,
        hook(move |ctx| (0..param_or(&*ctx, "cards", FINDS)).flat_map(|_| super::c053_laser_drill::find(ctx, radiant)).collect()),
    )]);
    script
}

fn drive_in(ctx: &EffectContext<'_>, what: &str, turns: i32) -> Effect {
    let name = def_of(Some(&*ctx.state), ID).name.clone();
    delay(json_as(json!({
        "at": { "phase": "start", "player": "self" },
        "turns": turns,
        "step": DELIVER,
        "hook": RESUME_HOOK,
        "label": format!("{name}: {what}"),
    })))
}

fn mass_driver(radiant: bool, count_in_label: bool) -> Script {
    // #7368: `{count|…}` reads the declared count; the client fills it as the card's text.
    let label = if radiant {
        "In {count|turn|turns}: add Radiant Minerals and a Radiant Resource"
    } else {
        "In {count|turn|turns}: add Minerals and a Resource"
    };
    Script {
        activations: vec![ActivationDecl {
            id: DRIVE.to_string(),
            label: label.to_string(),
            uses: ActivationUses::Count(1),
            cost: None,
            targets: vec![],
            modes: vec![],
            can_activate: None,
            has: None,
            run: hook(move |ctx| {
                let turns = param(&*ctx, "count");
                let what = if count_in_label {
                    // Kept for versions before #4992 (R4992000, R767000): the view adds " in N turns" too.
                    format!("two Minerals and a Resource in {turns} turns")
                } else {
                    // Its printed two stays a word: the label is in the state, so a replay hashes it (R767000).
                    match param_or(&*ctx, "minerals", MINERALS) {
                        MINERALS => "two Minerals and a Resource".to_string(),
                        1 => "1 Mineral and a Resource".to_string(),
                        n => format!("{n} Minerals and a Resource"),
                    }
                };
                vec![drive_in(ctx, &what, turns)]
            }),
        }],
        resume: IndexMap::from([(
            DELIVER,
            hook(move |ctx| {
                vec![
                    add_random_from_catalog(json_as(json!({
                        "query": crate::query::minerals(),
                        "count": param_or(&*ctx, "minerals", MINERALS),
                        "costOverride": param_or(&*ctx, "setCost", MINERAL_COST),
                        "radiant": radiant,
                    }))),
                    gain_resources(json_as(json!({ "count": RESOURCES, "radiant": radiant }))),
                ]
            }),
        )]),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: delivered(false),
        radiant: delivered(true),
    }
}

pub fn script_before_9280() -> CardScripts {
    CardScripts {
        base: mass_driver(false, false),
        radiant: mass_driver(true, false),
    }
}

/// R767000: before #4992 the badge held the count the view adds (the label is hashed state).
pub fn script_v0_6_14i() -> CardScripts {
    CardScripts {
        base: mass_driver(false, true),
        radiant: mass_driver(true, true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    fn driver(radiant: bool, seed: &str) -> Scenario {
        let mut s = weapon_board(
            seed,
            json!({
                "mana": 10,
                "hand": [card_spec(ID, radiant), FILLER],
                "library": filler(6),
            }),
            json!({
                "hand": [FILLER],
                "library": filler(6),
            }),
        );
        s.play(ID, json!({ "zone": 1 }));
        s.activate(ID, json!({ "ability": DRIVE }));
        s
    }

    fn delivered(s: &Scenario) -> Vec<CardInstance> {
        s.hand(P1)
            .into_iter()
            .filter(|card| {
                crate::card_def(&card.def_id).tags.contains(&Tag::Mineral)
                    || crate::resources_in_hand(s, P1).iter().any(|held| held.id == card.id)
            })
            .collect()
    }

    fn is_mineral(card: &CardInstance) -> bool {
        crate::card_def(&card.def_id).tags.contains(&Tag::Mineral)
    }

    fn badges(s: &Scenario, viewer: PlayerId) -> Vec<String> {
        let view = s.view(viewer);
        let seat = if viewer == P1 { view.you } else { view.opponent };
        seat.modifiers
            .into_iter()
            .map(|modifier| modifier.label)
            .filter(|label| label.starts_with("Mass Driver"))
            .collect()
    }

    fn assert_badge_counts_down_once(s: &mut Scenario) {
        for viewer in [P1, PlayerId::P2] {
            assert_eq!(
                badges(s, viewer),
                vec!["Mass Driver: 3 Minerals or Resources in 2 turns"],
                "{viewer:?} reads the countdown once"
            );
        }
        next_turn_of(s, P1);
        for viewer in [P1, PlayerId::P2] {
            let shown = badges(s, viewer);
            assert_eq!(
                shown,
                vec!["Mass Driver: 3 Minerals or Resources in 1 turn"],
                "{viewer:?} reads the next turn's countdown once"
            );
            assert!(shown.iter().all(|label| !label.contains("turns in")), "no doubled count");
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r3556007_r9280005_the_activate_delivers_three_minerals_or_resources_in_two_turns() {
            let (mut minerals, mut resources) = (0, 0);
            for seed in 0..12 {
                let mut s = driver(false, &format!("s59-deliver-{seed}"));
                next_turn_of(&mut s, P1);
                assert!(delivered(&s).is_empty(), "nothing at the first own start");
                next_turn_of(&mut s, P1);
                let cards = delivered(&s);
                assert_eq!(cards.len(), FINDS as usize);
                for card in &cards {
                    assert!(!card.radiant, "no Radiant face's Radiant card");
                    if is_mineral(card) {
                        assert_eq!(effective_cost(s.state(), card, Default::default()), 0, "at (0)");
                        minerals += 1;
                    } else {
                        resources += 1;
                    }
                }
            }
            assert!(minerals > 6 && resources > 6, "{minerals} Minerals, {resources} Resources");
        }

        #[test]
        fn r767000_the_script_kept_before_9280_delivers_two_free_minerals_and_a_resource() {
            crate::under_kept(ID, script_before_9280(), || {
                let mut s = driver(false, "s59-deliver");
                next_turn_of(&mut s, P1);
                next_turn_of(&mut s, P1);
                let cards = delivered(&s);
                let minerals: Vec<&CardInstance> = cards.iter().filter(|card| is_mineral(card)).collect();
                assert_eq!(minerals.len(), MINERALS as usize, "two Minerals");
                assert_eq!(cards.len() - minerals.len(), RESOURCES as usize, "and a Resource");
                for mineral in minerals {
                    assert_eq!(effective_cost(s.state(), mineral, Default::default()), 0, "at (0)");
                }
            });
        }

        #[test]
        fn r4992000_the_badge_states_the_countdown_once_and_counts_it_down() {
            let mut s = driver(false, "s59-badge");
            assert_badge_counts_down_once(&mut s);
        }

        #[test]
        fn r3556007_the_delivery_lands_after_the_driver_is_destroyed() {
            let mut s = driver(false, "s59-gone");
            let id = s.card(ID).id.clone();
            crate::run_as(
                &mut s,
                jackioh_engine::effects::destroy(json_as(json!({
                    "target": { "of": "instance", "instanceId": id },
                }))),
                P1,
            );
            next_turn_of(&mut s, P1);
            assert!(s.card(ID).zone.z() != ZoneName::Field, "the Driver is gone");
            assert!(delivered(&s).is_empty(), "nothing at the first own start");
            next_turn_of(&mut s, P1);
            assert_eq!(delivered(&s).len(), FINDS as usize, "still delivered");
        }

        #[test]
        fn the_activate_label_reads_the_declared_count() {
            crate::register_all();
            let def = crate::card_def(ID);
            let label = script().base.activations[0].label.clone();
            let printed = fill_text(&label, &def, FaceKind::Base, None);
            assert_eq!(printed, "In 2 turns: add 3 random Minerals or Resources, the Minerals at (0)");
            let nerfed = IndexMap::from([("count".to_string(), 3)]);
            let tuned = fill_text(&label, &def, FaceKind::Base, Some(&nerfed));
            assert_eq!(tuned, "In 3 turns: add 3 random Minerals or Resources, the Minerals at (0)");
        }

        #[test]
        fn r3828000_it_is_offered_no_unit_zone_and_keeps_to_its_backrow() {
            let mut s = weapon_board(
                "s59-backrow",
                json!({
                    "mana": 10,
                    "hand": [ID, FILLER],
                    "library": filler(6),
                }),
                json!({
                    "hand": [FILLER],
                    "library": filler(6),
                }),
            );
            s.expect_refused_with(
                |s| s.play(ID, json!({ "zone": 1, "row": "units" })),
                "goes in the backrow row",
            );
            s.play(ID, json!({ "zone": 1 }));
            let played = s.card(ID);
            assert!(
                matches!(played.zone, Zone::Field { row: Row::Backrow, lane: 1, .. }),
                "it lands in backrow lane 1: {:?}",
                played.zone
            );
            assert_eq!(
                jackioh_engine::faces::card_type_of(s.state(), played),
                CardType::FieldSpell,
                "a Field Spell there"
            );
            assert!(
                !jackioh_engine::layers::has_stat_line(s.state(), played),
                "with no stat line"
            );
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r3556007_radiant_all_radiant() {
            let mut s = driver(true, "s59-radiant");
            assert!(
                !jackioh_engine::layers::has_stat_line(s.state(), s.card(ID)),
                "no 0/12 since R3828000"
            );
            next_turn_of(&mut s, P1);
            next_turn_of(&mut s, P1);
            let cards = delivered(&s);
            assert_eq!(cards.len(), FINDS as usize);
            for card in &cards {
                assert!(card.radiant, "Radiant {}", card.def_id);
            }
            let minerals: Vec<&CardInstance> = cards.iter().filter(|card| is_mineral(card)).collect();
            for mineral in minerals {
                assert_eq!(effective_cost(s.state(), mineral, Default::default()), 0, "at (0)");
            }
        }

        #[test]
        fn r4992000_radiant_the_badge_states_the_countdown_once() {
            let mut s = driver(true, "s59-badge-radiant");
            assert_badge_counts_down_once(&mut s);
        }
    }

    mod v0_6_14i {
        use super::*;
        use crate::scripts::stinkyscape_plus::c059_mass_driver::{ID, script_v0_6_14i};

        /// R767000: a game on v0.6.14i, before the countdown's single statement, reads it twice.
        #[test]
        fn r767000_a_game_on_v0_6_14i_states_its_count_twice() {
            crate::under_kept(ID, script_v0_6_14i(), || {
                let s = driver(false, "s59-kept");
                assert_eq!(
                    badges(&s, P1),
                    vec!["Mass Driver: two Minerals and a Resource in 2 turns in 2 turns"]
                );
            });
        }
    }
}
