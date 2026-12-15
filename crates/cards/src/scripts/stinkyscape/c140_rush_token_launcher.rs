//! Stinkyscape #140 Rush Token Launcher (SPEC §8.10 row 140, R53, R77, R102, R430, R4285001, R767000).
//! Fuses into a Unit (R1086) which takes the Activate (R1751000) and is a piece only if it was one
//! (R1852001); played alone, its death fuses a copy into its owner's Dormant Starship (R1852000).
//! R1862003: the Activate's target is a declared enemy Unit, never a hero (R81), once a turn (R384). With
//! an enemy Taunt Unit only those may be chosen (§4.2 step 3 for the choice): Taunt read through the
//! layers, so an Indestructible one has none (R347), and one no attack may name (Can't be attacked,
//! Evasive, a carrier's Unit) binds nobody (B5 E35, R3551003). Then §7's Rush Token is summoned into the
//! leftmost open unit zone, else the leftmost empty Locked one (R64, R688), and forced to attack that Unit
//! (R53), which strikes back, as Core #60's tokens do; one the token may not attack (§4.2 step 2) takes
//! none. The Activate is offered while such a zone exists, a Locked one included (R1862003), and under
//! FvH #100's lasting GIGA only while the token's four zones fit (R5966000; `script_kept_5966` before it).
//! The token's forced attack is its attack for the turn, so it declares none after it (R7167000).

use jackioh_engine::effects::{forced_attacks, summon};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-140";

const RUSH_TOKEN: &str = "core-t-rush";

const TAUNT_FIRST: &str = "rushLauncherTauntFirst";

/// Whether `unit`'s Taunt binds the choice: it has Taunt (R347) and an attack may name it (R3551003).
fn taunts(state: &GameState, unit: &CardInstance) -> bool {
    unit_has(state, unit, KeywordKind::Taunt)
        && !cannot_be_attacked(state, unit)
        && !unit_has(state, unit, KeywordKind::Evasive)
        && !is_carried(state, unit)
}

fn taunt_first(state: &GameState, candidate: &CardInstance) -> bool {
    taunts(state, candidate)
        || !active_units_of(state, candidate.controller)
            .into_iter()
            .any(|unit| taunts(state, unit))
}

/// R430, R64, R688: the token has a zone to enter (`first_entry_zone`).
fn has_entry_zone(state: &GameState, player: PlayerId) -> bool {
    first_entry_zone(state, player, Row::Units).is_some()
}

fn has_open_zone(state: &GameState, player: PlayerId) -> bool {
    !open_zones(state, player, Row::Units).is_empty()
}

fn launch(radiant: bool, has_room: fn(&GameState, PlayerId) -> bool) -> ActivationDecl {
    ActivationDecl {
        id: "rushToken".into(),
        label: "Summon a Rush Token that attacks an enemy Unit".into(),
        uses: ActivationUses::Count(1),
        cost: None,
        targets: vec![TargetDecl::target(
            1,
            1,
            json!({ "side": "enemy", "of": ["unit"], "check": TAUNT_FIRST }),
        )],
        modes: vec![],
        can_activate: Some(condition_hook(move |c| {
            // R430, R64, R688: room for the token; and an enemy Unit to attack, else not activated.
            has_room(c.state, c.controller) && !active_units_of(c.state, opponent_of(c.controller)).is_empty()
        })),
        has: None,
        run: hook(move |ctx| {
            // A declaration with no legal pick is passed (R81): no Unit chosen, no token.
            if ctx.targets.is_empty() {
                return Vec::new();
            }
            vec![
                summon(json_as(json!({ "defId": RUSH_TOKEN, "radiant": radiant }))),
                forced_attacks(json_as(json!({
                    "attackers": { "side": "self", "defId": RUSH_TOKEN, "summonedThisScript": true },
                    "target": { "spec": { "of": "chosen" } },
                }))),
            ]
        }),
    }
}

fn launcher(radiant: bool, has_room: fn(&GameState, PlayerId) -> bool) -> Script {
    Script {
        activations: vec![launch(radiant, has_room)],
        target_checks: IndexMap::from([(
            TAUNT_FIRST,
            target_check(|args| {
                args.candidate
                    .is_some_and(|candidate| taunt_first(args.state, candidate))
            }),
        )]),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: launcher(false, |state, player| summon_lands_for(state, player, RUSH_TOKEN, false)),
        radiant: launcher(true, |state, player| summon_lands_for(state, player, RUSH_TOKEN, true)),
    }
}

/// R767000: before #5966, one entry zone was room even for a GIGA token (R5966000); `KEPT_SCRIPTS`.
pub fn script_kept_5966() -> CardScripts {
    CardScripts {
        base: launcher(false, has_entry_zone),
        radiant: launcher(true, has_entry_zone),
    }
}

/// R767000: v0.5.11r and before offered the Activate only with an open (unlocked) zone; `KEPT_SCRIPTS`.
pub fn script_v0_5_11o() -> CardScripts {
    CardScripts {
        base: launcher(false, has_open_zone),
        radiant: launcher(true, has_open_zone),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::subsystems::activate::activate_actions_for;
    use crate::testing::*;
    use super::RUSH_TOKEN;

    const MENACE: &str = "core-019";

    const TOKEN_ATTACK: i32 = 3;
    const RADIANT_TOKEN_ATTACK: i32 = 6;
    const VANILLA_ATTACK: i32 = 4;

    fn at(target: &str) -> Value {
        json!({ "ability": "rushToken", "targets": pick::id(target) })
    }

    fn launcher_on(radiant: bool, p2: Value) -> Scenario {
        weapon_board(
            "s140",
            json!({ "field": [{ "def": ID, "radiant": radiant }] }),
            p2,
        )
    }

    fn summoned(events: &[GameEvent]) -> Vec<(String, i32)> {
        events
            .iter()
            .filter_map(|event| match event {
                GameEvent::Summoned {
                    instance_id,
                    def_id,
                    lane,
                    ..
                } if def_id == RUSH_TOKEN => Some((instance_id.clone(), *lane)),
                _ => None,
            })
            .collect()
    }

    fn activations(s: &Scenario) -> usize {
        activate_actions_for(s.state(), P1, s.card(ID)).len()
    }

    /// R7167000: the token's forced attack on a Unit striking back 0 is its attack for the turn, so its Rush
    /// lets it declare none at the other Unit.
    fn token_spent_by_its_forced_attack(radiant: bool) {
        let mut s = launcher_on(radiant, json!({ "field": [R5966000_TOUGH, R5966000_TOUGH] }));
        let target = s.unit_at(P2, 1).id;
        let other = s.unit_at(P2, 2).id;
        s.activate(ID, at(&target));
        let tokens = summoned(s.last_events());
        let [(token, _)] = tokens.as_slice() else {
            panic!("one Rush Token: {tokens:?}");
        };
        assert_eq!(hits(s.last_events())[0], (target.clone(), s.stats(token.as_str()).attack));
        s.expect_in_zone(token.as_str(), "field");
        assert!(s.card(token.as_str()).exertion.attacked, "its forced attack spent it (R7167000)");
        let unit = s.card(token.as_str()).clone();
        let at_other = AttackTarget::Unit {
            instance: s.card(other.as_str()).clone(),
        };
        assert!(!can_attack(s.state(), &unit, &at_other));
        assert_eq!(
            why_cannot_attack(s.state(), &unit, &at_other).map_err(|error| error.message),
            Err("that unit has already acted this turn".to_string())
        );
        s.expect_refused_with(
            |s| s.attack(token.as_str(), other.as_str()),
            "that unit has already acted this turn",
        );
    }

    mod base {
        use super::*;

        #[test]
        fn r1862003_the_token_attacks_the_chosen_unit_and_takes_its_strike_back() {
            let mut s = launcher_on(false, json!({ "field": [VANILLA, VANILLA] }));
            let target = s.unit_at(P2, 2).id;
            s.activate(ID, at(&target));
            let tokens = summoned(s.last_events());
            let [(token, lane)] = tokens.as_slice() else {
                panic!("one Rush Token: {tokens:?}");
            };
            assert_eq!(*lane, 2);
            assert_eq!(
                hits(s.last_events()),
                vec![(target.clone(), TOKEN_ATTACK), (token.clone(), VANILLA_ATTACK)]
            );
            s.expect_stats(target.as_str(), json!({ "health": 4 - TOKEN_ATTACK }));
            s.expect_in_zone(token.as_str(), "gone");
            s.expect_health(P2, HERO_HEALTH);
        }

        #[test]
        fn r1862003_a_taunt_unit_is_the_only_choice_while_the_enemy_has_one() {
            let mut s = launcher_on(false, json!({ "field": [VANILLA, MENACE] }));
            let vanilla = s.unit_at(P2, 1).id;
            let menace = s.unit_at(P2, 2).id;
            assert_eq!(activations(&s), 1);
            s.expect_refused(|s| s.activate(ID, at(&vanilla)));
            s.activate(ID, at(&menace));
            assert_eq!(hits(s.last_events())[0], (menace, TOKEN_ATTACK));
        }

        #[test]
        fn r1862003_r347_an_indestructible_taunt_unit_binds_nobody() {
            let mut s = launcher_on(false, json!({ "field": [VANILLA, MENACE] }));
            let vanilla = s.unit_at(P2, 1).id;
            let menace = s.unit_at(P2, 2).id;
            s.card_mut(menace.as_str())
                .granted_keywords
                .push(Keyword::Indestructible);
            assert_eq!(activations(&s), 2);
            s.activate(ID, at(&vanilla));
            assert_eq!(hits(s.last_events())[0], (vanilla, TOKEN_ATTACK));
        }

        #[test]
        fn r3551003_an_evasive_taunt_does_not_bind_taunt_units_first() {
            let mut s = launcher_on(false, json!({ "field": [VANILLA, MENACE] }));
            let vanilla = s.unit_at(P2, 1).id;
            let menace = s.unit_at(P2, 2).id;
            s.card_mut(menace.as_str()).granted_keywords.push(Keyword::Evasive);
            // The Evasive Taunt binds nobody (R3551003): the plain Vanilla may be chosen.
            assert_eq!(activations(&s), 2);
            s.activate(ID, at(&vanilla));
            assert_eq!(hits(s.last_events())[0], (vanilla, TOKEN_ATTACK));
        }

        #[test]
        fn r1862003_no_hero_may_be_chosen() {
            let at_hero = json!({ "ability": "rushToken", "targets": [{ "pick": "hero", "player": "p2" }] });
            let mut s = launcher_on(false, json!({ "field": [VANILLA] }));
            assert_eq!(activations(&s), 1);
            s.expect_refused(|s| s.activate(ID, at_hero.clone()));
            let mut s = launcher_on(false, json!({}));
            assert_eq!(activations(&s), 0);
            s.expect_refused(|s| s.activate(ID, at_hero.clone()));
            s.expect_refused(|s| s.activate(ID, json!({ "ability": "rushToken", "targets": [] })));
        }

        #[test]
        fn r1862003_with_every_unit_zone_holding_a_unit_it_is_not_activated() {
            // The launcher and four Units fill the row, the last zone Locked too: a Locked zone with a
            // Unit in it is no room (R688 allows a summon into an empty one only).
            let mut s = weapon_board(
                "s140-full",
                json!({ "field": [ID, VANILLA, VANILLA, VANILLA, VANILLA] }),
                json!({ "field": [VANILLA] }),
            );
            s.state_mut().players.p1.locks.units[(UNIT_ZONES - 1) as usize] = true;
            let target = s.unit_at(P2, 1).id;
            assert_eq!(activations(&s), 0);
            s.expect_refused(|s| s.activate(ID, at(&target)));
            assert!(summoned(s.events()).is_empty());
        }

        #[test]
        fn r1862003_r688_a_full_row_but_one_locked_zone_still_offers_it_and_the_token_enters_the_lock() {
            // Four Units in lanes 1 to 4, lane 5 Locked and empty: no unit zone is open, one is free.
            let mut s = weapon_board(
                "s140-locked",
                json!({ "field": [ID, VANILLA, VANILLA, VANILLA] }),
                json!({ "field": [VANILLA] }),
            );
            s.state_mut().players.p1.locks.units[(UNIT_ZONES - 1) as usize] = true;
            assert!(open_zones(s.state(), P1, Row::Units).is_empty());
            let target = s.unit_at(P2, 1).id;
            assert_eq!(activations(&s), 1);
            s.activate(ID, at(&target));
            let tokens = summoned(s.last_events());
            let [(token, lane)] = tokens.as_slice() else {
                panic!("one Rush Token: {tokens:?}");
            };
            assert_eq!(*lane, UNIT_ZONES);
            // R53: it attacked there and took the strike back, as in an open zone.
            assert_eq!(
                hits(s.last_events()),
                vec![(target.clone(), TOKEN_ATTACK), (token.clone(), VANILLA_ATTACK)]
            );
            s.expect_stats(target.as_str(), json!({ "health": 4 - TOKEN_ATTACK }));
            s.expect_in_zone(token.as_str(), "gone");
            assert_eq!(activations(&s), 0);
        }

        #[test]
        fn r1862003_r64_an_open_zone_comes_before_a_locked_one() {
            let mut s = launcher_on(false, json!({ "field": [VANILLA] }));
            s.state_mut().players.p1.locks.units[1] = true;
            let target = s.unit_at(P2, 1).id;
            assert_eq!(activations(&s), 1);
            s.activate(ID, at(&target));
            let tokens = summoned(s.last_events());
            let [(_, lane)] = tokens.as_slice() else {
                panic!("one Rush Token: {tokens:?}");
            };
            assert_eq!(*lane, 3);
        }

        #[test]
        fn r7167000_r1862003_the_rush_token_cannot_declare_an_attack_after_its_forced_one() {
            token_spent_by_its_forced_attack(false);
        }

        #[test]
        fn r1086_an_equipped_host_takes_the_activate() {
            let mut s = weapon_board(
                "s140-equip",
                json!({ "hand": [ID], "field": [VANILLA] }),
                json!({ "field": [VANILLA] }),
            );
            let host = s.unit_at(P1, 1).id;
            let target = s.unit_at(P2, 1).id;
            crate::give_equip(&mut s, ID);
            s.play(ID, json!({ "zone": 1, "equip": true }));
            s.activate(host.as_str(), at(&target));
            assert_eq!(summoned(s.last_events()).len(), 1);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r1862003_the_token_is_a_radiant_rush_token_which_cleaves() {
            let mut s = launcher_on(true, json!({ "field": [VANILLA, VANILLA, VANILLA] }));
            let lanes = [1, 2, 3].map(|lane| s.unit_at(P2, lane).id);
            s.activate(ID, at(&lanes[1]));
            let tokens = summoned(s.last_events());
            let [(token, _)] = tokens.as_slice() else {
                panic!("one Rush Token: {tokens:?}");
            };
            assert!(s.card(token.as_str()).radiant);
            s.expect_stats(token.as_str(), json!({ "attack": RADIANT_TOKEN_ATTACK }));
            let struck: Vec<String> = hits(s.last_events()).into_iter().map(|(id, _)| id).collect();
            for lane in &lanes {
                assert!(struck.contains(lane), "{lane} is hit: {struck:?}");
            }
        }

        #[test]
        fn r7167000_r1862003_the_radiant_rush_token_cannot_declare_an_attack_after_its_forced_one() {
            token_spent_by_its_forced_attack(true);
        }

        #[test]
        fn its_health_is_doubled() {
            let s = launcher_on(true, json!({}));
            let view = s.stats(ID);
            assert_eq!((view.attack, view.health), (0, 4));
        }
    }

    /// Strikes back for 0, so the token outlives its attack.
    const R5966000_TOUGH: &str = "stand-in (1) 0/30";

    /// The launcher and `bodies` more Units in lanes 1 to `bodies + 1`, the lasting GIGA held (R5700060).
    fn crowded(radiant: bool, bodies: usize) -> Scenario {
        let mut field = vec![json!({ "def": ID, "radiant": radiant })];
        field.extend((0..bodies).map(|_| json!(VANILLA)));
        let mut s = weapon_board("s140-r5966000", json!({ "field": field }), json!({ "field": [R5966000_TOUGH] }));
        crate::hold_lasting_giga(&mut s, P1);
        s
    }

    #[test]
    fn r5966000_under_the_lasting_giga_with_no_fit_it_is_not_offered_and_with_one_its_unit_lands_giga() {
        for radiant in [false, true] {
            let mut s = crowded(radiant, 3);
            let target = s.unit_at(P2, 1).id;
            assert_eq!(activations(&s), 0, "radiant {radiant}");
            s.expect_refused(|s| s.activate(ID, at(&target)));
            assert_eq!(s.count("summoned"), 0, "radiant {radiant}");

            let mut s = crowded(radiant, 2);
            let target = s.unit_at(P2, 1).id;
            assert_eq!(activations(&s), 1, "radiant {radiant}");
            s.activate(ID, at(&target));
            let tokens = summoned(s.last_events());
            let [(token, lane)] = tokens.as_slice() else {
                panic!("radiant {radiant}: one Rush Token: {tokens:?}");
            };
            assert_eq!(*lane, 4, "radiant {radiant}");
            assert_eq!(s.card(token.as_str()).giga, Some(true), "radiant {radiant}");
        }
    }

    #[test]
    fn r5966000_r767000_the_script_kept_before_5966_offers_it_with_one_open_zone() {
        crate::under_kept(ID, script_kept_5966(), || {
            for radiant in [false, true] {
                let s = crowded(radiant, 3);
                assert_eq!(activations(&s), 1, "radiant {radiant}");
            }
        });
    }
}
