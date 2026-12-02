//! S #94 Tmack Trav (SPEC §8.10 row 94; R346, R2521002, R3551004, R767000). Not Tnack Trav, S #20 (ST9).
//! Rush, Pierce (hits ignore Armor, R346) and Frenzy (R3551004, B5 E35) are catalog keywords: a kill grants
//! a fresh exertion (no cap, forced attacks count), §4.2's restrictions still applying; a hero hit, a
//! surviving target and a kill while defending give nothing. It keeps summoning sickness (`keepSick`,
//! R2521002): on its summon turn the extra attack may hit a Unit only (§6.1). `script_v0_5_13g`
//! (`after_attack`) and `script_v0_5_11` (the kill lifted sickness) are kept for replays (R767000).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-094";

/// A hero target is `hero-<player>` in the combat's facts.
const HERO_TARGET: &str = "hero-";

/// `keep_sick`: R2521002.
fn tmack(keep_sick: bool) -> Script {
    Script {
        after_attack: Some(hook(move |ctx| {
            let Some(combat) = after_attack_of(ctx) else {
                return Vec::new();
            };
            let killed = combat.survived
                && !combat.target_id.starts_with(HERO_TARGET)
                && combat.destroyed_ids.contains(&combat.target_id);
            if !killed {
                return Vec::new();
            }
            // R2521002: it may attack again, still summoning sick if it entered this turn; v0.5.11's lifted it
            // (`liftSick`, R2657004).
            let mut args = json!({ "target": { "of": "self" } });
            if keep_sick {
                args["keepSick"] = json!(true);
            } else {
                args["liftSick"] = json!(true);
            }
            vec![may_attack_again(json_as(args))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    let base = Script::default();
    // No script at all: the Radiant face's Pierce and both faces' Rush and Frenzy are catalog data.
    CardScripts {
        radiant: base.clone(),
        base,
    }
}

/// R767000: through v0.5.13g the kill ran `tmack`'s `after_attack`; kept for those replays.
pub fn script_v0_5_13g() -> CardScripts {
    let base = tmack(true);
    CardScripts {
        radiant: base.clone(),
        base,
    }
}

/// R767000: through v0.5.11 the kill lifted summoning sickness; kept for those replays.
pub fn script_v0_5_11() -> CardScripts {
    let base = tmack(false);
    CardScripts {
        radiant: base.clone(),
        base,
    }
}

// S #94 Tmack Trav — SPEC §8.10 row 94, BUILD M12 row S 94.
#[cfg(test)]
mod frenzy_r3551004 {
    use super::*;

    #[test]
    fn r3551004_frenzy_on_both_faces() {
        crate::register_all();
        let def = crate::card_def(ID);
        assert_eq!(
            crate::js(&def.base.keywords),
            json!([{ "kind": "Rush" }, { "kind": "Frenzy" }]),
        );
        assert_eq!(def.base.text, "Rush, Frenzy");
        assert_eq!(
            crate::js(&def.radiant.keywords),
            json!([{ "kind": "Rush" }, { "kind": "Pierce" }, { "kind": "Frenzy" }]),
        );
        assert_eq!(def.radiant.text, "Rush, Frenzy, Pierce");
        // No script at all: Frenzy is the catalog's keyword now.
        for face in [&script().base, &script().radiant] {
            assert!(face.activations.is_empty());
        }
    }

    #[test]
    fn r3551004_kept_script_still_attacks_again() {
        use jackioh_engine::testkit::PlayerId::{P1, P2};
        use jackioh_engine::testkit::*;
        // Big D-fender dies to Tmack's 8 and strikes back for nothing; Stockpile keeps a turn from ending.
        const GRUNT: &str = "core-001";
        const FILLER: &str = "core-005";
        crate::under_kept(ID, script_v0_5_13g(), || {
            let mut s = crate::scenario(json!({
                "p1": { "hand": [FILLER], "field": [ID], "library": crate::filler(4) },
                "p2": { "hand": [FILLER], "field": [GRUNT, GRUNT], "library": crate::filler(4) },
            }));
            let tmack = s.unit_at(P1, 1);
            s.attack(&tmack, s.unit_at(P2, 1));
            assert!(s.unit(P2, 1).is_none(), "the first Big D-fender died");
            // The kept `after_attack` re-exerts it (B5 E35): it may attack again.
            s.attack(&tmack, s.unit_at(P2, 2));
            assert!(s.unit(P2, 2).is_none(), "the second Big D-fender died");
        });
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use super::{ID, script_v0_5_11};

    const FILLER: &str = "core-005"; // Stockpile: keeps a turn from ending
    const VANILLA: &str = "core-008"; // Mr. Vanilla
    const GRUNT: &str = "core-001"; // Big D-fender: dies to Tmack's 7, strikes back for nothing
    const MOTHS: &str = "core-009"; // Moths to the Flame: at its controller's start of turn every enemy Unit attacks it.

    fn fauci() -> Value {
        json!({ "def": "core-091", "radiant": true })
    }

    fn board(radiant: bool, p2_field: Value) -> Scenario {
        crate::scenario(json!({
            "p1": { "hand": [FILLER], "field": [{ "def": ID, "radiant": radiant }], "library": crate::filler(4) },
            "p2": { "hand": [FILLER], "field": p2_field, "library": crate::filler(4) },
        }))
    }

    /// p1 holds Tmack Trav (`radiant` its face) to play this turn; p2 has two Big D-fenders, in lanes 1 and 2.
    fn in_hand(radiant: bool) -> Scenario {
        crate::scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "library": crate::filler(4) },
            "p2": { "hand": [FILLER], "field": [GRUNT, GRUNT], "library": crate::filler(4) },
        }))
    }

    fn offers(s: &Scenario, attacker: &CardInstance, target: &str) -> bool {
        legal_actions(s.state(), P1).iter().any(|action| {
            matches!(
                action,
                ActionBody::Attack { attacker_id, target_id, .. }
                    if *attacker_id == attacker.id && target_id == target
            )
        })
    }

    /// R2521002: played this turn, its kill frees it to attack a Unit again, never the hero.
    fn r2521002_summon_turn(radiant: bool) {
        let mut s = in_hand(radiant);
        s.play(ID, json!({ "zone": 1 }));
        let tmack = s.unit_at(P1, 1);
        s.attack(&tmack, s.unit_at(P2, 1));
        assert!(s.unit(P2, 1).is_none(), "the Vanilla died");
        assert!(!s.card(&tmack.id).exertion.attacked, "a fresh exertion");
        assert_eq!(s.card(&tmack.id).summoned_turn, Some(s.state().turn), "still summoning sick");
        // The hero is neither offered nor allowed...
        assert!(!offers(&s, &tmack, "hero-p2"));
        s.expect_refused_with(|s| s.attack(&tmack, "hero"), "Rush cannot hit the hero");
        // ...an enemy Unit is.
        let next = s.unit_at(P2, 2);
        assert!(offers(&s, &tmack, &next.id));
        s.attack(&tmack, &next);
        assert!(s.unit(P2, 2).is_none(), "the second Vanilla died");
        s.expect_health(P2, HERO_HEALTH);
        s.expect_refused(|s| s.attack(&tmack, "hero"));
    }

    mod base {
        use super::*;

        #[test]
        fn r1869002_a_kill_frees_it_to_attack_again() {
            let mut s = board(false, json!([VANILLA]));
            let tmack = s.unit_at(P1, 1);
            s.attack(&tmack, s.unit_at(P2, 1));
            assert!(s.unit(P2, 1).is_none(), "the Vanilla died");
            s.attack(&tmack, "hero");
            s.expect_health(P2, HERO_HEALTH - 7);
            s.expect_refused(|s| s.attack(&tmack, "hero"));
        }

        #[test]
        fn is_7_7_with_rush() {
            let mut s = board(false, json!([]));
            let tmack = s.unit_at(P1, 1);
            s.expect_stats(&tmack, json!({ "attack": 7, "health": 7 }));
        }

        #[test]
        fn has_rush() {
            let mut s = in_hand(false);
            s.play(ID, json!({ "zone": 1 }));
            let tmack = s.unit_at(P1, 1);
            assert!(has_keyword(&s.stats(&tmack).keywords, KeywordKind::Rush));
            // Rush: a Unit, not the hero, the turn it arrives (§6.1).
            s.expect_refused(|s| s.attack(&tmack, "hero"));
            s.attack(&tmack, s.unit_at(P2, 1));
            assert!(s.unit(P2, 1).is_none(), "the Vanilla died");
        }

        #[test]
        fn r2521002_a_kill_on_its_summon_turn_frees_it_to_attack_a_unit_and_never_the_hero() {
            r2521002_summon_turn(false);
        }

        #[test]
        fn r2521002_on_a_later_turn_its_extra_attack_may_hit_the_hero() {
            let mut s = in_hand(false);
            s.play(ID, json!({ "zone": 1 }));
            let tmack = s.unit_at(P1, 1);
            s.attack(&tmack, s.unit_at(P2, 1));
            s.end_turn();
            s.end_turn();
            assert_eq!(s.state().active, P1);
            s.attack(&tmack, s.unit_at(P2, 2));
            assert!(s.unit(P2, 2).is_none(), "the second Big D-fender died");
            assert!(offers(&s, &tmack, "hero-p2"));
            s.attack(&tmack, "hero");
            s.expect_health(P2, HERO_HEALTH - 7);
        }

        /// R767000: kept for the replays of v0.5.11 and before, whose kill lifted the sickness.
        #[test]
        fn r767000_a_game_on_v0_5_11_lets_its_summon_turn_kill_free_it_to_hit_the_hero() {
            crate::under_kept(ID, script_v0_5_11(), || {
                let mut s = in_hand(false);
                s.play(ID, json!({ "zone": 1 }));
                let tmack = s.unit_at(P1, 1);
                s.attack(&tmack, s.unit_at(P2, 1));
                assert!(offers(&s, &tmack, "hero-p2"));
                s.attack(&tmack, "hero");
                s.expect_health(P2, HERO_HEALTH - 7);
            });
        }

        #[test]
        fn r1869002_a_survivor_ends_its_attacks() {
            let mut s = board(false, json!([fauci()]));
            let tmack = s.unit_at(P1, 1);
            let fauci = s.unit_at(P2, 1);
            s.attack(&tmack, &fauci);
            s.expect_stats(&fauci, json!({ "health": 5 }));
            s.expect_refused(|s| s.attack(&tmack, "hero"));
        }

        #[test]
        fn r1869002_a_kill_while_defending_banks_nothing() {
            let mut s = crate::scenario(json!({
                "active": "p2",
                "p1": { "hand": [FILLER], "field": [ID], "library": crate::filler(4) },
                "p2": { "hand": [FILLER], "field": [VANILLA, fauci()], "library": crate::filler(4) },
            }));
            let tmack = s.unit_at(P1, 1);
            s.attack(s.unit_at(P2, 1), &tmack);
            assert!(s.unit(P2, 1).is_none(), "its strike back killed the Vanilla");
            s.end_turn();
            s.attack(&tmack, s.unit_at(P2, 2));
            s.expect_refused(|s| s.attack(&tmack, "hero"));
        }

        #[test]
        fn r1869002_a_forced_kill_frees_it_too() {
            let mut s = board(false, json!([{ "def": MOTHS, "damage": 10 }]));
            let tmack = s.unit_at(P1, 1);
            s.attack(&tmack, "hero");
            assert!(s.card(&tmack.id).exertion.attacked);
            s.end_turn();
            assert!(s.events().iter().any(|event| matches!(
                event,
                GameEvent::AttackDeclared { attacker_id, forced: true, .. } if *attacker_id == tmack.id
            )));
            assert!(s.unit(P2, 1).is_none(), "the Moths died");
            assert!(!s.card(&tmack.id).exertion.attacked, "a fresh exertion");
        }

        #[test]
        fn two_kills_three_attacks() {
            let mut s = board(false, json!([GRUNT, GRUNT]));
            let tmack = s.unit_at(P1, 1);
            s.attack(&tmack, s.unit_at(P2, 1));
            s.attack(&tmack, s.unit_at(P2, 2));
            s.attack(&tmack, "hero");
            s.expect_health(P2, HERO_HEALTH - 7);
            s.expect_stats(&tmack, json!({ "health": 7 }));
            s.expect_refused(|s| s.attack(&tmack, "hero"));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn is_14_14_with_pierce() {
            let mut s = board(true, json!([VANILLA]));
            let tmack = s.unit_at(P1, 1);
            s.expect_stats(&tmack, json!({ "attack": 14, "health": 14 }));
            let keywords = s.stats(&tmack).keywords;
            assert!(has_keyword(&keywords, KeywordKind::Rush) && has_keyword(&keywords, KeywordKind::Pierce));
            s.attack(&tmack, s.unit_at(P2, 1));
            s.attack(&tmack, "hero");
            s.expect_health(P2, HERO_HEALTH - 14);
        }

        #[test]
        fn r2521002_a_kill_on_its_summon_turn_frees_it_to_attack_a_unit_and_never_the_hero() {
            r2521002_summon_turn(true);
        }
    }
}
