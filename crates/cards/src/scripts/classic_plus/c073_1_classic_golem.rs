//! C+ #73.1 Classic Golem (SPEC §8.7 row 73.1, B7, R2285002, R424, R2285000, R2285001, R2657004, R767000,
//! R5700050). R2285002: "when this attacks" is its `when_attacks` hook, before any damage of each attack on a
//! Unit, declared or forced (R53, R2285000). The attacked Unit is transformed in place (§6.3) into a random
//! non-token Classic or Classic+ Unit (R380; no rng draw when none can land or the Unit is Immutable, R23,
//! R129), no Cry (R1), type kept (R35), on its base face; the Radiant face's Lucky 1 keeps the lower Attack +
//! Health (R5700050). Before #5700 the base Golem's was Radiant. The attack goes on against the new Unit.

use jackioh_engine::effects::{may_attack_again, transform_random};
use jackioh_engine::prelude::*;

pub const ID: &str = "classicplus-073-1";

/// A random non-token Unit of the Classic and Classic+ sets (R380).
fn classic_units() -> Value {
    json!({ "type": "Unit", "set": ["Classic", "Classic+"] })
}

const HERO_TARGET: &str = "hero-";

fn when_it_attacks(radiant: bool, lucky: bool) -> Hook {
    hook(move |ctx| {
        let Some(attack) = when_attacks_of(ctx) else {
            return Vec::new();
        };
        if attack.target_id.starts_with(HERO_TARGET) {
            return Vec::new();
        }
        let args = json!({ "instanceId": attack.target_id, "query": classic_units(), "radiant": radiant,
            "luckyLowerStats": lucky });
        vec![transform_random(json_as(args))]
    })
}

/// "If it dies, this may attack again" (through v0.5.13g; Frenzy since): `lift_sick` is v0.5.9f's refresh
/// (R2657004); `attack_again` is `None` on the new face, `Some` on the kept scripts.
fn after_it_attacks(lift_sick: bool) -> Hook {
    hook(move |ctx| {
        let Some(combat) = after_attack_of(ctx) else {
            return Vec::new();
        };
        if combat.target_id.starts_with(HERO_TARGET) || !combat.destroyed_ids.contains(&combat.target_id) {
            return Vec::new();
        }
        let mut args = json!({ "target": { "of": "self" } });
        if lift_sick {
            args["liftSick"] = json!(true);
        }
        vec![may_attack_again(json_as(args))]
    })
}

fn scripts(attack_again: Option<bool>, now: bool) -> CardScripts {
    let base = Script {
        when_attacks: Some(when_it_attacks(!now, now)),
        after_attack: attack_again.map(after_it_attacks),
        ..Script::default()
    };
    let radiant = Script {
        when_attacks: Some(when_it_attacks(false, now)),
        after_attack: attack_again.map(after_it_attacks),
        ..Script::default()
    };
    CardScripts { base, radiant }
}

pub fn script() -> CardScripts {
    scripts(None, true)
}

pub fn script_before_5700() -> CardScripts {
    scripts(None, false)
}

/// R767000: through v0.5.13g killing a Unit ran `after_it_attacks` (B5 E35; R2285001: only for a surviving
/// Golem whose victim is among those destroyed, R42), keeping the summoning sickness (R2657004); `KEPT_SCRIPTS` folds those replays.
pub fn script_v0_5_13g() -> CardScripts {
    scripts(Some(false), false)
}

/// R767000: through v0.5.9f its second attack lifted the summoning sickness (before R2657004); `KEPT_SCRIPTS` folds those replays.
pub fn script_v0_5_9f() -> CardScripts {
    scripts(Some(true), false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::testkit::*;

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;

    const GOLEM: &str = "classicplus-073-1";
    const VANILLA: &str = "stand-in (1) 4/4 R12/12";

    use crate::js;

    fn golem(defender: Option<Value>, radiant_face: bool, seed: &str) -> Scenario {
        let field: Vec<Value> = defender.into_iter().collect();
        scenario(json!({
            "seed": seed,
            "p1": { "hand": [VANILLA], "field": [{ "def": GOLEM, "radiant": radiant_face }], "library": [VANILLA] },
            "p2": { "hand": [VANILLA], "field": field, "library": [VANILLA] }
        }))
    }

    struct Transformed {
        instance_id: String,
        from_def_id: String,
        to_def_id: String,
        new_instance_id: String,
    }

    fn transformed(s: &Scenario) -> Vec<Transformed> {
        s.events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::Transformed { instance_id, from_def_id, to_def_id, new_instance_id, .. } => {
                    Some(Transformed {
                        instance_id: instance_id.clone(),
                        from_def_id: from_def_id.clone(),
                        to_def_id: to_def_id.clone(),
                        new_instance_id: new_instance_id.clone(),
                    })
                }
                _ => None,
            })
            .collect()
    }

    fn attack_with(s: &mut Scenario) {
        match s.unit(P2, 1) {
            Some(target) => s.attack(GOLEM, &target.id),
            None => s.attack(GOLEM, "hero"),
        };
    }

    fn types_of(s: &Scenario) -> Vec<&'static str> {
        s.events().iter().map(|event| event.event_type().as_str()).collect()
    }

    fn keyword_kinds(keywords: &[Keyword]) -> Vec<Value> {
        keywords.iter().map(|keyword| js(keyword)["kind"].clone()).collect()
    }

    /// The first seed whose Golem (`radiant_face` its face), attacking a Vanilla, survives the combat
    /// and destroys the new Unit (R42) or fights it and leaves it on the field.
    fn seed_where_the_golem_survives_and(kills: bool, radiant_face: bool) -> String {
        seed_where("golem", |seed| {
            let mut s = golem(Some(json!(VANILLA)), radiant_face, seed);
            let it = s.card(GOLEM).id.clone();
            attack_with(&mut s);
            let Some(made) = transformed(&s).first().map(|event| event.new_instance_id.clone()) else {
                return false;
            };
            let killed = s.events().iter().any(|event| {
                matches!(event, GameEvent::Destroyed { instance_id, killer_id: Some(killer), .. }
                    if *instance_id == made && *killer == it)
            });
            let fought = s.events().iter().any(|event| {
                matches!(event, GameEvent::Damage { target_id, .. } if *target_id == made)
            });
            let stands = s.unit(P2, 1).is_some_and(|unit| unit.id == made);
            let alive = s.unit(P1, 1).is_some_and(|unit| unit.id == it);
            alive && if kills { killed } else { fought && stands && !killed }
        })
    }

    fn may_attack(s: &Scenario, id: &str) -> bool {
        legal_actions(s.state(), P1)
            .iter()
            .map(js)
            .any(|action| action["type"] == json!("attack") && action["attackerId"] == json!(id))
    }

    #[test]
    fn is_a_4_unit_token_printed_legendary_8_8_rush_first_strike_trample_radiant_16_16_with_lucky_1_since_issue_5700() {
        crate::register_all();
        let def = crate::card_def(ID);
        assert!(def.token);
        assert_eq!(js(&def.printed_rarity), json!("Legendary"));
        assert_eq!(js(&def.cost), json!(4));
        assert_eq!([def.base.attack, def.base.health], [Some(8), Some(8)]);
        assert_eq!(keyword_kinds(&def.base.keywords), vec![json!("Rush"), json!("First Strike"), json!("Trample"), json!("Frenzy")]);
        assert_eq!([def.radiant.attack, def.radiant.health], [Some(16), Some(16)]);
        let mut radiant_kinds = keyword_kinds(&def.base.keywords);
        radiant_kinds.push(json!("Lucky"));
        assert_eq!(keyword_kinds(&def.radiant.keywords), radiant_kinds);
        assert_eq!(js(&def.radiant.keywords[4]), json!({ "kind": "Lucky", "n": 1 }));
        let CardScripts { base, radiant } = script();
        assert!(base.when_attacks.is_some() && base.after_attack.is_none());
        assert!(radiant.when_attacks.is_some() && radiant.after_attack.is_none());
        let kept = script_v0_5_13g();
        assert!(kept.base.after_attack.is_some() && kept.radiant.after_attack.is_some());
        assert!(!Arc::ptr_eq(base.when_attacks.as_ref().unwrap(), radiant.when_attacks.as_ref().unwrap()));
    }

    /// What the Golem (`radiant_face`) makes of the Vanilla it attacks with the roll at `cursor`.
    fn made_at(radiant_face: bool, cursor: u32) -> String {
        let mut s = golem(Some(json!(VANILLA)), radiant_face, "golem-lucky");
        s.state_mut().rng_cursor = cursor;
        attack_with(&mut s);
        transformed(&s).first().map(|event| event.to_def_id.clone()).unwrap_or_default()
    }

    fn total(def_id: &str) -> i32 {
        let face = &crate::card_def(def_id).base;
        face.attack.unwrap_or(0) + face.health.unwrap_or(0)
    }

    #[test]
    fn r5700050_r1440_the_radiant_golem_s_lucky_1_rolls_a_second_unit_and_keeps_the_lower_attack_and_health() {
        crate::register_all();
        let (mut swapped, mut kept_first) = (0, 0);
        for cursor in 0..40 {
            let first = made_at(false, cursor);
            let made = made_at(true, cursor);
            assert!(total(&made) <= total(&first), "{cursor}: {made} over {first}");
            if made == first {
                kept_first += 1;
            } else {
                assert!(total(&made) < total(&first), "{cursor}: a tie keeps the first");
                swapped += 1;
            }
        }
        assert!(swapped > 0 && kept_first > 0, "{swapped} {kept_first}");
    }

    #[test]
    fn r767000_r5700050_the_script_kept_from_before_issue_5700_gives_the_base_golem_s_unit_its_radiant_face() {
        crate::under_kept(GOLEM, script_before_5700(), || {
            let standing: Vec<bool> = (0..12)
                .filter_map(|seed| {
                    let mut s = golem(Some(json!(VANILLA)), false, &format!("golem-kept-{seed}"));
                    attack_with(&mut s);
                    let made = transformed(&s)[0].new_instance_id.clone();
                    s.unit(P2, 1).filter(|unit| unit.id == made).map(|unit| unit.radiant)
                })
                .collect();
            assert!(!standing.is_empty() && standing.iter().all(|radiant| *radiant), "{standing:?}");
        });
    }

    #[test]
    fn r3551004_frenzy_on_both_faces() {
        crate::register_all();
        let def = crate::card_def(ID);
        for face in [&def.base, &def.radiant] {
            assert!(keyword_kinds(&face.keywords).contains(&json!("Frenzy")));
            assert!(!face.text.contains("If it dies"));
            assert!(face.text.contains("Frenzy"));
        }
    }

    #[test]
    fn r3551004_kept_script_still_attacks_again() {
        crate::under_kept(GOLEM, script_v0_5_13g(), || {
            let seed = seed_where_the_golem_survives_and(true, false);
            let mut s = golem(Some(json!(VANILLA)), false, &seed);
            attack_with(&mut s);
            let it = s.card(GOLEM).id.clone();
            assert!(may_attack(&s, &it));
        });
    }

    mod base {
        use super::*;

        #[test]
        fn r2285002_r380_r35_r5700050_attacking_a_unit_transforms_that_unit_before_any_damage_into_a_random_classic_or_classic_unit() {
            crate::register_all();
            for seed in 0..12 {
                let name = format!("golem-{seed}");
                let mut s = golem(Some(json!(VANILLA)), false, &name);
                let defender = s.unit(P2, 1).map(|unit| unit.id).unwrap_or_default();
                let it = s.card(GOLEM).id.clone();
                attack_with(&mut s);
                let events = transformed(&s);
                let event = events.first().expect("the attacked Unit is transformed");
                assert_eq!((event.instance_id.as_str(), event.from_def_id.as_str()), (defender.as_str(), VANILLA));
                assert!(events.iter().all(|event| event.instance_id != it), "{seed}: the Golem stays itself");
                let made = crate::card_def(&event.to_def_id);
                assert_eq!(made.type_, CardType::Unit);
                assert!(!made.token);
                assert!(js(&made.set) == json!("Classic") || js(&made.set) == json!("Classic+"), "{seed}");
                let order = types_of(&s);
                let at = order.iter().position(|kind| *kind == "transformed");
                let hit = order.iter().position(|kind| *kind == "damage" || *kind == "divineShieldLost");
                assert!(hit.is_none_or(|hit| at.is_some_and(|at| at < hit)), "{seed}: {order:?}");
                // The new Unit is p2's, on its base face since issue #5700, while it stands.
                if let Some(unit) = s.unit(P2, 1).filter(|unit| unit.id == event.new_instance_id) {
                    assert!(!unit.radiant, "{seed}");
                }
            }
        }

        #[test]
        fn r2285002_the_attack_goes_on_against_the_new_unit_which_the_golem_hits() {
            crate::register_all();
            let seed = seed_where_the_golem_survives_and(false, false);
            let mut s = golem(Some(json!(VANILLA)), false, &seed);
            attack_with(&mut s);
            let made = transformed(&s)[0].new_instance_id.clone();
            assert!(s.events().iter().any(|event| matches!(
                event,
                GameEvent::Damage { target_id, .. } if *target_id == made
            )));
        }

        #[test]
        fn r1_the_new_unit_fires_no_cry_it_is_transformed_never_summoned_or_played() {
            crate::register_all();
            let mut s = golem(Some(json!(VANILLA)), false, "golem-cry");
            attack_with(&mut s);
            let made = transformed(&s).first().expect("a transform").new_instance_id.clone();
            // #5663: from its transform until it first leaves the field (a Reborn brings it back as a summon,
            // R380's pool probe moving which Unit it is), no event names the new Unit arriving.
            let events: Vec<Value> = s.events().iter().map(js).collect();
            let from = events.iter().position(|event| event["type"] == "transformed").expect("a transform");
            let arrivals: Vec<&Value> = events[from..]
                .iter()
                .take_while(|event| {
                    !(matches!(event["type"].as_str(), Some("destroyed" | "enteredGraveyard" | "exiled" | "bounced"))
                        && event["instanceId"] == made.as_str())
                })
                .filter(|event| match event["type"].as_str() {
                    Some("summoned" | "cardPlayed") => event["instanceId"] == made.as_str(),
                    Some("hookResolving") => event["sourceId"] == made.as_str() && event["hook"] == "cry",
                    _ => false,
                })
                .collect();
            assert!(arrivals.is_empty(), "{arrivals:?}");
        }

        #[test]
        fn r2285001_r42_destroying_the_new_unit_lets_the_surviving_golem_attack_again() {
            crate::register_all();
            let seed = seed_where_the_golem_survives_and(true, false);
            let mut s = golem(Some(json!(VANILLA)), false, &seed);
            attack_with(&mut s);
            let it = s.card(GOLEM).id.clone();
            assert_eq!(js(&s.card(GOLEM).exertion), json!({ "attacked": false, "switched": false }));
            assert!(may_attack(&s, &it));
            s.attack(GOLEM, "hero");
            assert_eq!(types_of(&s).iter().filter(|kind| **kind == "attackDeclared").count(), 2);
        }

        #[test]
        fn r2657004_played_this_turn_its_second_attack_after_a_kill_may_hit_a_unit_never_the_hero() {
            crate::register_all();
            let played = |seed: &str| {
                let mut s = scenario(json!({
                    "seed": seed,
                    "p1": { "hand": [GOLEM, VANILLA], "library": [VANILLA], "mana": 4 },
                    "p2": { "hand": [VANILLA], "field": [VANILLA, VANILLA], "library": [VANILLA] }
                }));
                s.play(GOLEM, json!({ "zone": 1 }));
                attack_with(&mut s);
                s
            };
            let seed = seed_where("golem-played", |seed| {
                let s = played(seed);
                s.unit(P1, 1).is_some_and(|unit| unit.def_id == GOLEM)
                    && s.unit(P2, 1).is_none()
                    && s.unit(P2, 2).is_some()
            });
            let mut s = played(&seed);
            let it = s.card(GOLEM).id.clone();
            assert_eq!(s.card(GOLEM).summoned_turn, Some(s.state().turn), "still summoning sick");
            let second = s.unit(P2, 2).expect("the other Vanilla").id;
            let offered = |s: &Scenario, target: &str| {
                legal_actions(s.state(), P1).iter().map(js).any(|action| {
                    action["type"] == json!("attack")
                        && action["attackerId"] == json!(it)
                        && action["targetId"] == json!(target)
                })
            };
            assert!(offered(&s, &second), "Rush lets it attack a Unit");
            assert!(!offered(&s, "hero-p2"), "never the hero on the turn it is played");
            s.expect_refused(|s| s.attack(GOLEM, "hero"));
        }

        #[test]
        fn r2285001_a_new_unit_that_survives_leaves_the_golem_spent() {
            crate::register_all();
            let seed = seed_where_the_golem_survives_and(false, false);
            let mut s = golem(Some(json!(VANILLA)), false, &seed);
            attack_with(&mut s);
            let it = s.card(GOLEM).id.clone();
            assert!(!may_attack(&s, &it));
        }

        #[test]
        fn r1869002_the_fuzz_monitor_agrees_the_golem_s_second_attack_is_a_fresh_exertion() {
            crate::register_all();
            let seed = seed_where_the_golem_survives_and(true, false);
            let mut s = golem(Some(json!(VANILLA)), false, &seed);
            let mut monitor = create_invariant_monitor(s.state());
            let from = s.events().len();
            attack_with(&mut s);
            assert_eq!(monitor.after(&s.events()[from..], s.state()), Vec::<String>::new());
            let it = s.card(GOLEM).id.clone();
            let action: ActionBody = json_as(json!({ "type": "attack", "attackerId": it, "targetId": "hero-p2" }));
            let again = monitor.before(s.state(), P1, &action);
            // I3 names the cards the scenario placed without an entry event; nothing else may be found.
            let others: Vec<String> = again.into_iter().filter(|finding| !finding.starts_with("I3")).collect();
            assert_eq!(others, Vec::<String>::new());
        }

        #[test]
        fn r2285002_attacking_the_hero_transforms_nothing() {
            crate::register_all();
            let mut s = golem(None, false, "golem-hero");
            attack_with(&mut s);
            s.expect_health(P2, 22);
            assert!(transformed(&s).is_empty());
            assert_eq!(s.unit(P1, 1).map(|unit| unit.def_id), Some(GOLEM.to_string()));
        }

        #[test]
        fn r53_r2285000_a_forced_attack_is_an_attack_too_the_unit_it_is_forced_to_attack_is_transformed() {
            crate::register_all();
            // Core #9 Moths to the Flame (1/14): "Start of turn: Every enemy Unit attacks this."
            let mut s = scenario(json!({
                "p1": { "hand": [VANILLA], "field": [GOLEM], "library": [VANILLA] },
                "p2": { "hand": [VANILLA], "field": ["core-009"], "library": [VANILLA] }
            }));
            s.end_turn();
            assert!(s.events().iter().any(|event| matches!(event, GameEvent::AttackDeclared { forced: true, .. })));
            let events = transformed(&s);
            assert_eq!(events.first().map(|event| event.from_def_id.as_str()), Some("core-009"));
            assert_eq!(s.unit(P1, 1).map(|unit| unit.def_id), Some(GOLEM.to_string()));
        }

        #[test]
        fn r23_r129_an_immutable_target_is_not_transformed_and_takes_no_draw() {
            crate::register_all();
            let mut s = golem(Some(json!(VANILLA)), false, "golem-immutable");
            let defender = s.unit(P2, 1).map(|unit| unit.id).unwrap_or_default();
            find_instance_mut(s.state_mut(), &defender)
                .expect("the Vanilla is on the field")
                .granted_keywords
                .push(json_as(json!({ "kind": "Immutable" })));
            let cursor = s.state().rng_cursor;
            attack_with(&mut s);
            assert!(transformed(&s).is_empty());
            assert_eq!(s.state().rng_cursor, cursor);
            // The Golem's First Strike kills the 4/4 it attacked, so it may attack again.
            s.expect_in_zone(defender.as_str(), "graveyard");
            let it = s.card(GOLEM).id.clone();
            assert!(may_attack(&s, &it));
        }

        #[test]
        fn r129_a_fixed_seed_makes_the_same_unit_the_draw_is_one_rng_pick() {
            crate::register_all();
            let mut one = golem(Some(json!(VANILLA)), false, "golem-fixed");
            attack_with(&mut one);
            let mut two = golem(Some(json!(VANILLA)), false, "golem-fixed");
            attack_with(&mut two);
            assert_eq!(
                transformed(&one).first().map(|event| event.to_def_id.clone()),
                transformed(&two).first().map(|event| event.to_def_id.clone())
            );
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r2285002_the_radiant_golem_transforms_the_unit_it_attacks_into_a_base_face_classic_or_classic_unit() {
            crate::register_all();
            for seed in 0..12 {
                let name = format!("golem-radiant-{seed}");
                let mut s = golem(Some(json!(VANILLA)), true, &name);
                attack_with(&mut s);
                let events = transformed(&s);
                let event = events.first().expect("the attacked Unit is transformed");
                let made = crate::card_def(&event.to_def_id);
                assert!(js(&made.set) == json!("Classic") || js(&made.set) == json!("Classic+"), "{seed}");
                if let Some(unit) = s.unit(P2, 1).filter(|unit| unit.id == event.new_instance_id) {
                    assert!(!unit.radiant, "{seed}");
                }
            }
        }

        #[test]
        fn r2285001_destroying_the_new_unit_lets_it_attack_again() {
            crate::register_all();
            let seed = seed_where_the_golem_survives_and(true, true);
            let mut s = golem(Some(json!(VANILLA)), true, &seed);
            let kinds = keyword_kinds(&s.stats(GOLEM).keywords);
            assert!(kinds.contains(&json!("First Strike")) && !kinds.contains(&json!("Divine Shield")));
            attack_with(&mut s);
            let it = s.card(GOLEM).id.clone();
            assert!(may_attack(&s, &it));
        }

        #[test]
        fn r2285002_attacking_the_hero_transforms_nothing() {
            crate::register_all();
            let mut s = golem(None, true, "golem-radiant-hero");
            attack_with(&mut s);
            s.expect_health(P2, 14);
            assert!(transformed(&s).is_empty());
        }
    }
}
