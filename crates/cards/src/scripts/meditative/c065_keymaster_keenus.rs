//! M #65 Keymaster Keenus (SPEC §8.8 row 65, R1086, R781004, R4991000, R386, R1084, R1085).
//! Equip is printed (ME-EQUIP). §10.4's layers read with no rng, so the Aura's keywords are drawn at an
//! event and kept on the card: on arrival (played, summoned, Flickered, Reborn, Transformed) and when an
//! Equip play fuses it into a Unit, which draws its own. R21's combat keyword pool, none the card has, no
//! Taunt beside Indestructible; the list is kept until the card leaves the field (R78). The Aura gives
//! the first `keywords` of it (`aura_combat_keywords`): a higher number or the Radiant face draws only
//! the rest (`combat_keywords_follow`), a lower one takes the newest off (R3778000); it reads them back
//! as `conditionalKeywords` (R781004).

use jackioh_engine::effects::{
    DrawCombatKeywordsArgs, aura_combat_keywords, draw_combat_keywords, drawn_combat_keywords,
    top_up_combat_keywords,
};
use jackioh_engine::prelude::*;

pub const ID: &str = "meditative-065";

/// R781004, R4991000: the Aura draws on arrival: a `summoned` or the `transformed` that made it.
const ARRIVALS: &[GameEventType] = &[GameEventType::Summoned, GameEventType::Transformed];

fn draw_on_arrival(top_up: bool, on: &[GameEventType]) -> TriggerDef {
    TriggerDef::new("keenus-combat-keywords", on, move |ctx, event| {
        if !self_arrived_on_field(ctx, event) {
            return vec![];
        }
        vec![draw_for(param(&*ctx, "keywords"), top_up)]
    })
    .with_when(|ctx, event| self_arrived_on_field(ctx, event))
}

/// R3778000: `top_up` draws what the number asks beyond the list; the kept script's draw keeps any it
/// holds (R781004).
fn draw_for(count: i32, top_up: bool) -> Effect {
    let args = DrawCombatKeywordsArgs { count, key: None };
    if top_up {
        top_up_combat_keywords(args)
    } else {
        draw_combat_keywords(args)
    }
}

fn keenus(top_up: bool, on: &[GameEventType]) -> Script {
    Script {
        triggers: vec![draw_on_arrival(top_up, on)],
        // R3778000: a Buff, a number set or the Radiant face that raises its number draws the rest.
        combat_keywords_follow: top_up.then_some("keywords"),
        // An Equip play fuses this into a Unit, which carries the Aura and draws its own (R1086).
        fused_into: Some(hook(move |ctx| vec![draw_for(param(&*ctx, "keywords"), top_up)])),
        conditional_keywords: Some(if top_up {
            read_hook(|args| aura_combat_keywords(&args, "keywords", None))
        } else {
            read_hook(|args| drawn_combat_keywords(args.self_, None))
        }),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: keenus(true, ARRIVALS),
        radiant: keenus(true, ARRIVALS),
    }
}

/// R4991000: before this change a Keenus a Transform made drew nothing; `KEPT_SCRIPTS` folds those
/// replays under it (R767000, R4779000).
pub fn script_before_transform_draw() -> CardScripts {
    CardScripts {
        base: keenus(true, &[GameEventType::Summoned]),
        radiant: keenus(true, &[GameEventType::Summoned]),
    }
}

/// R767000: through v0.6.0c the Aura drew once on arrival and kept its keywords whatever its number did (R781004).
pub fn script_v0_6_0c() -> CardScripts {
    CardScripts {
        base: keenus(false, &[GameEventType::Summoned]),
        radiant: keenus(false, &[GameEventType::Summoned]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::filler;
    use crate::js;
    use jackioh_engine::testkit::*;

    use crate::scenario;

    const P1: PlayerId = PlayerId::P1;

    const KEENUS: &str = "meditative-065";
    /// R5691005: its declared `keywords`, 4 (Radiant 8) since issue #5691 (5 and 10 before).
    const BASE: usize = 4;
    const RADIANT: usize = 8;
    const VANILLA: &str = "core-008";
    const SILENCE: &str = "classicplus-009";
    const WEAPONS: &str = "core-014";
    /// Indestructible, so Immutable innately (R4353000): no Equip host.
    const THE_ROCK: &str = "core-066";
    const FILLER: &str = "core-005";
    const NEW_WRAPS: &str = "classicplus-010";
    use crate::BOOK_OF_BUFF;

    fn played(seed: &str, radiant: bool, p1: Value) -> Scenario {
        crate::register_all();
        let mut hand = vec![json!({ "def": KEENUS, "radiant": radiant }), json!(FILLER)];
        if let Some(extra) = p1.get("hand").and_then(Value::as_array) {
            hand.extend(extra.iter().cloned());
        }
        let mut p1 = p1;
        p1["hand"] = json!(hand);
        p1["library"] = filler(4);
        p1["mana"] = json!(10);
        let mut s = scenario(json!({
            "seed": seed,
            "p1": p1,
            "p2": { "hand": [FILLER], "library": filler(4) },
        }));
        s.play(KEENUS, json!({ "zone": 1 }));
        s
    }

    fn drawn(s: &Scenario, id: &str) -> Vec<KeywordKind> {
        drawn_combat_keywords(s.card(id), None)
            .iter()
            .map(Keyword::kind)
            .collect()
    }

    fn acting(s: &Scenario, id: &str) -> Vec<KeywordKind> {
        keywords_of(s.state(), s.card(id)).iter().map(Keyword::kind).collect()
    }

    fn pool_kinds() -> Vec<KeywordKind> {
        random_pool_keywords().iter().map(Keyword::kind).collect()
    }

    fn aura(s: &Scenario, id: &str) -> Vec<KeywordKind> {
        let acting = acting(s, id);
        drawn(s, id).into_iter().filter(|kind| acting.contains(kind)).collect()
    }

    fn with_book(seed: &str) -> (Scenario, String) {
        let s = played(seed, false, json!({ "hand": [BOOK_OF_BUFF] }));
        let id = s.card(KEENUS).id.clone();
        (s, id)
    }

    const CULTIVATION: &str = "stinkyscapeplus-104";
    /// Unit with no keywords which a Transform may touch: one costing (1) more costs (4), as Keenus does.
    const RENO: &str = "core-053";
    const TRANSMOGULATE: &str = "core-083";

    /// Tireless Cultivation cast on p1's Reno (`radiant` its face, kept by the new card); the id of the Unit left in its zone.
    fn cultivated(seed: &str, radiant: bool) -> (Scenario, String) {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": {
                "hand": [CULTIVATION, FILLER],
                "field": [{ "def": RENO, "radiant": radiant }],
                "library": filler(4),
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "library": filler(4) },
        }));
        let old = s.unit(P1, 1).expect("Reno").id;
        s.play(CULTIVATION, pick::targets(pick::id(&old)));
        let id = s.unit(P1, 1).expect("the new Unit").id;
        (s, id)
    }

    fn keenus_seed(radiant: bool) -> String {
        seed_where("keenus-4991", |seed| {
            let (s, id) = cultivated(seed, radiant);
            s.card(id.as_str()).def_id == KEENUS
        })
    }

    fn transmogulated(seed: &str) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [TRANSMOGULATE, FILLER], "library": filler(2), "mana": 10 },
            "p2": { "hand": [FILLER], "library": filler(4) },
        }));
        s.play(TRANSMOGULATE, json!({}));
        s
    }

    fn keenus_off_field(s: &Scenario) -> Vec<CardInstance> {
        s.hand(P1)
            .into_iter()
            .chain(s.pile(P1, "library"))
            .filter(|card| card.def_id == KEENUS)
            .collect()
    }

    mod m65_keymaster_keenus {
        use super::*;

        #[test]
        fn r1084_r781004_r5691005_prints_equip_and_the_aura_on_both_faces_with_4_and_8_declared() {
            crate::register_all();
            let def = crate::card_def(KEENUS);
            for face in [&def.base, &def.radiant] {
                assert_eq!(face.keywords, vec![Keyword::Equip], "it no longer prints every keyword");
                assert_eq!(
                    face.text,
                    "Equip\nHas {keywords|random combat keyword|random combat keywords}."
                );
            }
            assert_eq!(
                js(&def.params),
                json!([{ "key": "keywords", "base": 4, "radiant": 8, "better": "up", "step": 1, "min": 1 }])
            );
            assert_eq!((def.base.attack, def.base.health), (Some(1), Some(1)));
            assert_eq!((def.radiant.attack, def.radiant.health), (Some(2), Some(2)));
        }

        mod base {
            use super::*;

            #[test]
            fn r781004_played_it_has_4_different_combat_keywords_from_the_pool_and_never_equip_again() {
                let s = played("keenus-draw", false, json!({}));
                let id = s.card(KEENUS).id.clone();
                let drawn = drawn(&s, &id);
                assert_eq!(drawn.len(), BASE, "{drawn:?}");
                for kind in &drawn {
                    assert!(pool_kinds().contains(kind), "{kind:?} is a combat keyword");
                    assert_ne!(*kind, KeywordKind::Equip);
                }
                let mut unique = drawn.clone();
                unique.sort();
                unique.dedup();
                assert_eq!(unique.len(), BASE, "none repeats: {drawn:?}");
                let acting = acting(&s, &id);
                assert!(acting.contains(&KeywordKind::Equip));
                for kind in &drawn {
                    // R347: an Indestructible card has no Taunt, and the draw never wastes one on it.
                    assert!(acting.contains(kind), "the Aura gives it {kind:?}");
                }
                let view = serde_json::to_string(&s.view(P1)).expect("the view serializes");
                assert!(view.contains("Equip"));
            }

            #[test]
            fn r781004_the_draw_replays_under_the_same_seed() {
                let first = played("keenus-replay", false, json!({}));
                let second = played("keenus-replay", false, json!({}));
                let (a, b) = (first.card(KEENUS).id.clone(), second.card(KEENUS).id.clone());
                assert_eq!(drawn(&first, &a), drawn(&second, &b));
            }

            #[test]
            fn r781004_it_draws_none_it_already_has() {
                for n in 0..6 {
                    let s = played(&format!("keenus-held-{n}"), false, json!({ "backrow": [WEAPONS] }));
                    let id = s.card(KEENUS).id.clone();
                    let drawn = drawn(&s, &id);
                    assert_eq!(drawn.len(), BASE);
                    assert!(!drawn.contains(&KeywordKind::Rush), "the Field Spell already gives it Rush");
                    assert!(!drawn.contains(&KeywordKind::FirstStrike), "and First Strike");
                }
            }

            #[test]
            fn r4353000_r1615000_an_indestructible_unit_is_no_equip_host_and_the_draw_holds_no_indestructible() {
                crate::register_all();
                for n in 0..24 {
                    let mut s = scenario(json!({
                        "seed": format!("keenus-r347-{n}"),
                        "p1": { "mana": 10, "hand": [THE_ROCK, KEENUS, FILLER], "field": ["core-008"], "library": filler(4) },
                        "p2": { "hand": [FILLER], "library": filler(4) },
                    }));
                    let tribute = s.unit(P1, 1).expect("the Mr. Vanilla").id;
                    s.play(THE_ROCK, json!({ "zone": 1, "tributes": [tribute] }));
                    // Indestructible, the Rock is Immutable innately (R4353000): nothing is Equipped onto it.
                    s.expect_refused(|s| s.play(KEENUS, json!({ "zone": 1, "equip": true })));
                    s.play(KEENUS, json!({ "zone": 2 }));
                    assert_eq!(s.unit(P1, 1).map(|unit| unit.def_id), Some(THE_ROCK.to_string()));
                    let keenus = s.unit(P1, 2).expect("Keenus in a zone of its own");
                    let drawn = drawn(&s, &keenus.id);
                    // The pool holds no Indestructible (R1615000).
                    assert_eq!(drawn.len(), BASE, "{drawn:?}");
                    assert!(!drawn.contains(&KeywordKind::Indestructible), "{drawn:?}");
                }
            }

            #[test]
            fn r781004_a_vanilla_takes_the_auras_keywords_with_its_text() {
                let mut s = played("keenus-vanilla", false, json!({ "hand": [SILENCE] }));
                let id = s.card(KEENUS).id.clone();
                assert_eq!(drawn(&s, &id).len(), BASE);

                s.play(SILENCE, json!({ "targets": [{ "pick": "instance", "instanceId": id }] }));

                assert!(acting(&s, &id).is_empty(), "no Equip and no Aura: {:?}", acting(&s, &id));
            }

            #[test]
            fn r781004_r1086_equip_onto_your_unit_fuses_and_the_host_draws_its_own() {
                let mut s = scenario(json!({
                    "seed": "keenus-equip",
                    "p1": { "mana": 10, "hand": [VANILLA, KEENUS, FILLER], "library": filler(4) },
                    "p2": { "hand": [FILLER], "library": filler(4) },
                }));
                s.play(VANILLA, json!({}));
                s.play(KEENUS, json!({ "zone": 1, "equip": true }));

                // The host is kept and united with Keenus, whose keywords it drew for itself as it fused.
                let host = s.unit(P1, 1).expect("the fused host");
                let stats = s.stats(host.id.as_str());
                assert_eq!((stats.attack, stats.health), (5, 5));
                let acting = acting(&s, &host.id);
                assert!(acting.contains(&KeywordKind::Equip));
                assert_eq!(drawn(&s, &host.id).len(), BASE);
            }

            #[test]
            fn r3778000_a_buff_of_its_number_keeps_its_4_and_draws_a_5th() {
                let (seed, s, id) = crate::buff_number_once("keenus-3778", "keywords", with_book);
                let (before, first) = with_book(&seed);
                let four = drawn(&before, &first);
                assert_eq!(four.len(), BASE);

                let five = drawn(&s, &id);
                assert_eq!(five.len(), BASE + 1, "{five:?}");
                assert_eq!(five[..BASE], four[..], "it keeps the 4 it drew, in their order");
                assert!(!four.contains(&five[BASE]), "the 5th is none it had: {five:?}");
                assert_eq!(aura(&s, &id), five, "it acts with all 5");
            }

            #[test]
            fn r3778000_a_nerf_takes_off_only_its_newest_and_a_buff_back_returns_it() {
                let (mut s, id) = with_book("keenus-3778-nerf");
                let four = drawn(&s, &id);

                assert_eq!(crate::degrade_number(&mut s, &id, "keywords"), 3);
                assert_eq!(aura(&s, &id), four[..3], "only the newest, {:?}, comes off", four[3]);
                assert!(!acting(&s, &id).contains(&four[3]));
                assert_eq!(drawn(&s, &id), four, "the list stays whole");

                assert_eq!(crate::upgrade_number(&mut s, &id, "keywords"), 4);
                assert_eq!(aura(&s, &id), four, "the same one comes back");
                assert_eq!(drawn(&s, &id), four);
            }
        }

        mod radiant {
            use super::*;

            #[test]
            fn r781004_the_radiant_face_is_2_2_and_draws_8() {
                let s = played("keenus-radiant", true, json!({}));
                let id = s.card(KEENUS).id.clone();
                let stats = s.stats(id.as_str());
                assert_eq!((stats.attack, stats.health), (2, 2));
                let drawn = drawn(&s, &id);
                assert_eq!(drawn.len(), RADIANT, "{drawn:?}");
                let mut unique = drawn.clone();
                unique.sort();
                unique.dedup();
                assert_eq!(unique.len(), RADIANT);
            }

            #[test]
            fn r386_r781004_a_buff_steps_the_8_to_9() {
                let mut s = scenario(json!({
                    "seed": "keenus-buff",
                    "p1": { "hand": [{ "def": KEENUS, "radiant": true }, FILLER], "library": filler(4), "mana": 10 },
                    "p2": { "hand": [FILLER], "library": filler(4) },
                }));
                step_param(s.card_mut(KEENUS), "keywords", 1);
                s.play(KEENUS, json!({ "zone": 1 }));
                let id = s.card(KEENUS).id.clone();
                assert_eq!(drawn(&s, &id).len(), RADIANT + 1);
            }

            #[test]
            fn r3778000_made_radiant_on_the_field_it_tops_up_from_4_to_8_keeping_the_first_4() {
                let mut s = played(
                    "keenus-3778-radiant",
                    false,
                    json!({ "hand": [{ "def": NEW_WRAPS, "radiant": true }] }),
                );
                let id = s.card(KEENUS).id.clone();
                let four = drawn(&s, &id);
                assert_eq!(four.len(), BASE);

                s.play(NEW_WRAPS, json!({ "targets": [{ "pick": "instance", "instanceId": id }] }));

                assert!(s.card(id.as_str()).radiant);
                let eight = drawn(&s, &id);
                assert_eq!(eight.len(), RADIANT, "{eight:?}");
                assert_eq!(eight[..BASE], four[..], "it keeps the 4 it drew");
                let mut unique = eight.clone();
                unique.sort();
                unique.dedup();
                assert_eq!(unique.len(), RADIANT, "and draws 4 more it does not have");
                assert!(!eight[BASE..].contains(&KeywordKind::Reborn), "New Wraps gave it Reborn first");
                assert_eq!(aura(&s, &id), eight, "it acts with all 8");
            }
        }

        /// R4991000: a Transform's new card on the field arrives (R4816000), so the Aura draws its 4 from
        /// the match rng as a played Keenus does (R781004); the new instance holds none (R78).
        #[test]
        fn r4991000_a_transform_that_makes_keenus_on_the_field_draws_4_from_the_match_rng() {
            let seed = keenus_seed(false);
            let (s, id) = cultivated(&seed, false);

            let four = drawn(&s, &id);
            assert_eq!(four.len(), BASE, "{four:?}");
            let mut unique = four.clone();
            unique.sort();
            unique.dedup();
            assert_eq!(unique.len(), BASE, "none repeats: {four:?}");
            assert!(four.iter().all(|kind| pool_kinds().contains(kind)), "{four:?}");
            assert_eq!(aura(&s, &id), four, "it acts with all 4");
            // R1: a Transform is no summon.
            assert!(!s.events().iter().any(
                |event| matches!(event, GameEvent::Summoned { instance_id, .. } if *instance_id == id)
            ));

            let (again, again_id) = cultivated(&seed, false);
            assert_eq!(drawn(&again, &again_id), four, "the same seed draws the same");
        }

        #[test]
        fn r4991000_a_transform_that_makes_a_radiant_keenus_draws_8() {
            let seed = keenus_seed(true);
            let (s, id) = cultivated(&seed, true);

            assert!(s.card(id.as_str()).radiant);
            let eight = drawn(&s, &id);
            assert_eq!(eight.len(), RADIANT, "{eight:?}");
            let mut unique = eight.clone();
            unique.sort();
            unique.dedup();
            assert_eq!(unique.len(), RADIANT, "none repeats: {eight:?}");
            assert_eq!(aura(&s, &id), eight, "it acts with all 8");
        }

        /// R4991000: a Transform in a hand or a library makes no card on the field, so nothing arrives.
        #[test]
        fn r4991000_a_transform_in_a_hand_that_makes_keenus_draws_nothing() {
            let seed = seed_where("keenus-4991-hand", |seed| {
                transmogulated(seed).hand(P1).iter().any(|card| card.def_id == KEENUS)
            });
            let s = transmogulated(&seed);

            let made = keenus_off_field(&s);
            assert!(!made.is_empty());
            for keenus in &made {
                assert!(drawn_combat_keywords(keenus, None).is_empty(), "{:?}", keenus.zone);
            }
        }

        #[test]
        fn r767000_the_kept_script_draws_nothing_for_a_keenus_a_transform_makes() {
            let seed = keenus_seed(false);
            crate::under_kept(KEENUS, script_before_transform_draw(), || {
                let (s, id) = cultivated(&seed, false);
                assert_eq!(s.card(id.as_str()).def_id, KEENUS);
                assert!(drawn(&s, &id).is_empty(), "before this change a Transform's Keenus drew nothing");

                let s = played("keenus-kept-4991", false, json!({}));
                let id = s.card(KEENUS).id.clone();
                assert_eq!(drawn(&s, &id).len(), BASE, "and played it drew its 4");
            });
        }

        #[test]
        fn r767000_the_script_kept_for_v0_6_0c_keeps_its_draw_whatever_its_number() {
            crate::under_kept(KEENUS, script_v0_6_0c(), || {
                let (mut s, id) = with_book("keenus-kept");
                let four = drawn(&s, &id);
                assert_eq!(four.len(), BASE);
                assert_eq!(crate::degrade_number(&mut s, &id, "keywords"), 3);
                assert_eq!(aura(&s, &id), four, "it kept all it drew through v0.6.0c");

                let mut s = played(
                    "keenus-kept-radiant",
                    false,
                    json!({ "hand": [{ "def": NEW_WRAPS, "radiant": true }] }),
                );
                let id = s.card(KEENUS).id.clone();
                let four = drawn(&s, &id);
                s.play(NEW_WRAPS, json!({ "targets": [{ "pick": "instance", "instanceId": id }] }));
                assert!(s.card(id.as_str()).radiant);
                assert_eq!(drawn(&s, &id), four, "made Radiant, it drew none more");
            });
        }
    }
}
