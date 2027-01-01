//! Invariants I2 (R44, R386, R636, #874), I6 hidden information (SPEC §10.8, R177, R227, R312, R466), I8 (#1192,
//! #1574), I14 (#3062) and I21's Spell sweep (#4508). SURFACE §4.1, §8.

use jackioh_engine::testkit::seams::{
    AttackAllowance, GameStep, RunSpan, RunStream, push_stream, start_run_record,
};
use jackioh_engine::testkit::*;

const VANILLA: &str = "core-008";
const SPECIESIST: &str = "core-002";
const HIT_JOB: &str = "core-016";
const MY_PAWN: &str = "core-096";
const SHEEPISH: &str = "core-041";
const RUSH_TOKEN: &str = "core-t-rush";
const APPROPRIATIONS: &str = "classicplus-040";

use super::{craft_fused, fixture, in_hand, scenario};

fn event(literal: Value) -> GameEvent {
    json_as(literal)
}

fn backrow_at(g: &Scenario, player: PlayerId, lane: usize, what: &str) -> CardInstance {
    match g.state().players[player].backrow.get(lane - 1).and_then(|card| card.as_ref()) {
        Some(card) => card.clone(),
        None => panic!("setup: {what}"),
    }
}

fn no_violations() -> Vec<String> {
    Vec::new()
}

/// R5646000: the run record the engine keeps for `events`, its k-th unforced declaration (R53) judged with
/// `allowed[k]`.
fn record_allowances(state: &GameState, events: &[GameEvent], allowed: &[i32]) {
    let declared: Vec<(usize, &str)> = events
        .iter()
        .enumerate()
        .filter_map(|(at, event)| match event {
            GameEvent::AttackDeclared { attacker_id, forced: false, instead_of, .. } => {
                Some((at, instead_of.as_deref().unwrap_or(attacker_id.as_str())))
            }
            _ => None,
        })
        .collect();
    assert_eq!(declared.len(), allowed.len(), "setup: one allowance a declaration");
    let allowances: Vec<AttackAllowance> = declared
        .iter()
        .zip(allowed)
        .map(|(&(at, declarer), &n)| AttackAllowance::new(declarer, at, n))
        .collect();
    start_run_record();
    push_stream(RunStream::new(&state.seed, events).with_allowances(&allowances));
}

mod i2_a_windfury_granted_inside_one_action_s_events {
    use super::*;

    #[test]
    fn r636_r44_two_declarations_after_a_mid_action_windfury_grant_are_one_legal_windfury_turn() {
        let mut g = scenario(json!({
            "p1": { "field": [{ "def": VANILLA, "lane": 1 }] },
            "p2": { "field": [{ "def": VANILLA, "lane": 1 }] },
        }));
        let unit = g.unit_at(PlayerId::P1, 1);
        let prey = g.unit_at(PlayerId::P2, 1);
        find_instance_mut(g.state_mut(), &unit.id).expect("the unit").granted_keywords =
            vec![json_as::<Keyword>(json!({ "kind": "Windfury" }))];

        let mut monitor = create_invariant_monitor(g.state());
        let events = vec![
            event(
                json!({ "type": "keywordGranted", "instanceId": unit.id, "keyword": { "kind": "Windfury" } }),
            ),
            event(
                json!({ "type": "attackDeclared", "attackerId": unit.id, "targetId": prey.id, "forced": false }),
            ),
            event(
                json!({ "type": "attackDeclared", "attackerId": unit.id, "targetId": prey.id, "forced": false }),
            ),
        ];
        assert_eq!(monitor.after(&events, g.state()), no_violations());
    }

    #[test]
    fn r636_two_declarations_with_no_windfury_anywhere_are_still_an_extra_attack() {
        let g = scenario(json!({
            "p1": { "field": [{ "def": VANILLA, "lane": 1 }] },
            "p2": { "field": [{ "def": VANILLA, "lane": 1 }] },
        }));
        let unit = g.unit_at(PlayerId::P1, 1);
        let prey = g.unit_at(PlayerId::P2, 1);

        let mut monitor = create_invariant_monitor(g.state());
        let events = vec![
            event(
                json!({ "type": "attackDeclared", "attackerId": unit.id, "targetId": prey.id, "forced": false }),
            ),
            event(
                json!({ "type": "attackDeclared", "attackerId": unit.id, "targetId": prey.id, "forced": false }),
            ),
        ];
        let found = monitor.after(&events, g.state());
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("I2 extra attack"), "{}", found[0]);
    }

    /// p1's unit with `gained` in its Buff record (R386), a fresh monitor, then one Buff event and two declarations.
    fn buffed_twice_declared(gained: &[&str], change: Value) -> Vec<String> {
        let mut g = scenario(json!({
            "p1": { "field": [{ "def": VANILLA, "lane": 1 }] },
            "p2": { "field": [{ "def": VANILLA, "lane": 1 }] },
        }));
        let unit = g.unit_at(PlayerId::P1, 1);
        let prey = g.unit_at(PlayerId::P2, 1);
        let add_keywords: Vec<Value> = gained.iter().map(|kind| json!({ "kind": kind })).collect();
        find_instance_mut(g.state_mut(), &unit.id).expect("the unit").tuning =
            Some(json_as(json!({ "addKeywords": add_keywords })));

        let mut monitor = create_invariant_monitor(g.state());
        let events = vec![
            event(json!({ "type": "upgraded", "instanceId": unit.id, "defId": VANILLA, "change": change })),
            event(
                json!({ "type": "attackDeclared", "attackerId": unit.id, "targetId": prey.id, "forced": false }),
            ),
            event(
                json!({ "type": "attackDeclared", "attackerId": unit.id, "targetId": prey.id, "forced": false }),
            ),
        ];
        monitor.after(&events, g.state())
    }

    /// #874: My Pawn canceled an attack (R44), CN Peptides then Buffed the attacker with Windfury and it attacked
    /// again, all in one action: a Windfury gained after one attack allows one more (R636).
    #[test]
    fn r636_r386_two_declarations_after_a_mid_action_buff_into_windfury_are_one_legal_windfury_turn() {
        let change = json!({ "kind": "keyword", "keyword": { "kind": "Windfury" }, "added": true });
        assert_eq!(buffed_twice_declared(&["Windfury"], change), no_violations());
    }

    /// R1160: a multiplied Buff reports the keywords beyond the first as `also`.
    #[test]
    fn r636_r1160_a_multiplied_buff_that_adds_windfury_among_its_also_keywords_counts_too() {
        let change = json!({
            "kind": "keyword",
            "keyword": { "kind": "Ranged" },
            "added": true,
            "also": [{ "kind": "Windfury" }],
        });
        assert_eq!(buffed_twice_declared(&["Ranged", "Windfury"], change), no_violations());
    }

    #[test]
    fn r636_r386_a_buff_into_another_keyword_leaves_the_second_declaration_an_extra_attack() {
        let change = json!({ "kind": "keyword", "keyword": { "kind": "Ranged" }, "added": true });
        let found = buffed_twice_declared(&["Ranged"], change);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("I2 extra attack"), "{}", found[0]);
    }
}

/// I2: a unit gone by the action's end that attacked twice under an aura's Windfury, which no event reports (R636, R3556008; fuzz seeds 1596, 2217).
mod i2_a_unit_gone_under_a_windfury_aura {
    use super::*;

    const DOME: &str = "stinkyscapeplus-063";

    fn two_attacks_then_gone(dome: bool) -> Vec<String> {
        let mut p1 = json!({ "field": [{ "def": VANILLA, "lane": 1 }] });
        if dome {
            p1["backrow"] = json!([{ "def": DOME, "lane": 1 }]);
        }
        let mut g = scenario(json!({ "p1": p1 }));
        let mut unit = g.unit_at(PlayerId::P1, 1);
        let mut monitor = create_invariant_monitor(g.state());
        jackioh_engine::zones::cease_to_exist(g.state_mut(), &mut unit);
        let declared = || {
            event(
                json!({ "type": "attackDeclared", "attackerId": unit.id, "targetId": "hero-p2", "forced": false }),
            )
        };
        let destroyed = event(json!({
            "type": "destroyed", "instanceId": unit.id, "defId": VANILLA, "owner": "p1", "controller": "p1",
            "attack": 1, "maxHealth": 1,
        }));
        let events = [declared(), declared(), destroyed];
        record_allowances(g.state(), &events, if dome { &[2, 2] } else { &[1, 1] });
        monitor.after(&events, g.state())
    }

    #[test]
    fn r636_r3556008_a_unit_gone_by_the_end_that_attacked_twice_under_a_windfury_aura_is_one_windfury_turn() {
        assert_eq!(two_attacks_then_gone(true), no_violations());
    }

    #[test]
    fn r636_a_unit_gone_by_the_end_that_attacked_twice_with_no_windfury_aura_is_still_an_extra_attack() {
        let found = two_attacks_then_gone(false);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("I2 extra attack"), "{}", found[0]);
    }
}

/// I2: a Unit stolen later in the action that attacked twice under its side's Windfury aura (R5297001; handicapped fuzz seed 15402).
mod i2_r5297001_a_unit_stolen_later_under_a_windfury_aura {
    use super::*;

    const DOME: &str = "stinkyscapeplus-063";

    /// Two attacks at p2's hero, then stolen by p2: it ends on p2's side, where p1's Dome gives it nothing (R4665002).
    fn two_attacks_then_stolen(dome: bool) -> Vec<String> {
        let mut setup = json!({ "p2": { "field": [{ "def": VANILLA, "lane": 1 }] } });
        if dome {
            setup["p1"] = json!({ "backrow": [{ "def": DOME, "lane": 1 }] });
        }
        let mut g = scenario(setup);
        let unit = g.unit_at(PlayerId::P2, 1);
        let turn = g.state().turn;
        find_instance_mut(g.state_mut(), &unit.id).expect("the stolen Vanilla").summoned_turn = Some(turn);
        let mut monitor = create_invariant_monitor(g.state());
        let declared = || {
            event(
                json!({ "type": "attackDeclared", "attackerId": unit.id, "targetId": "hero-p2", "forced": false }),
            )
        };
        let stolen = event(json!({
            "type": "controlChanged", "instanceId": unit.id, "controller": "p2", "row": "units", "lane": 1,
            "how": "steal",
        }));
        let events = [declared(), declared(), stolen];
        record_allowances(g.state(), &events, if dome { &[2, 2] } else { &[1, 1] });
        monitor.after(&events, g.state())
    }

    #[test]
    fn r5297001_a_unit_stolen_later_that_attacked_twice_under_a_windfury_aura_is_one_windfury_turn() {
        assert_eq!(two_attacks_then_stolen(true), no_violations());
    }

    #[test]
    fn r5297001_a_unit_stolen_later_that_attacked_twice_with_no_windfury_aura_is_still_an_extra_attack() {
        let found = two_attacks_then_stolen(false);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("I2 extra attack"), "{}", found[0]);
    }
}

/// I2: an animated card back in its backrow that attacked twice under an aura's Windfury, read off the record (R636, R383, R5646000; fuzz seed 1013, #4079).
mod i2_an_animated_card_back_in_its_backrow_under_a_windfury_aura {
    use super::*;

    const WARAXE: &str = "meditative-066";
    const DOME: &str = "stinkyscapeplus-063";

    fn animated_twice_then_home(dome: bool) -> Vec<String> {
        let mut backrow = vec![json!({ "def": WARAXE, "lane": 1 })];
        if dome {
            backrow.push(json!({ "def": DOME, "lane": 2 }));
        }
        let mut g = scenario(json!({
            "active": "p2",
            "p1": { "backrow": backrow },
            "p2": { "field": [{ "def": VANILLA, "lane": 1 }] },
        }));
        let waraxe = backrow_at(&g, PlayerId::P1, 1, "the Waraxe");
        let prey = g.unit_at(PlayerId::P2, 1);
        let mut monitor = create_invariant_monitor(g.state());
        let turn = g.state().turn;
        find_instance_mut(g.state_mut(), &waraxe.id).expect("the Waraxe").summoned_turn = Some(turn);
        let moved = |kind: &str| {
            event(json!({
                "type": kind, "player": "p1", "instanceId": waraxe.id, "defId": WARAXE,
                "backrowLane": 1, "unitLane": 1,
            }))
        };
        let declared = || {
            event(
                json!({ "type": "attackDeclared", "attackerId": waraxe.id, "targetId": prey.id, "forced": false }),
            )
        };
        let events = [moved("animated"), declared(), declared(), moved("deanimated")];
        record_allowances(g.state(), &events, if dome { &[2, 2] } else { &[1, 1] });
        monitor.after(&events, g.state())
    }

    #[test]
    fn r636_r383_an_animated_card_back_in_its_backrow_that_attacked_twice_under_a_windfury_aura_is_one_windfury_turn()
     {
        assert_eq!(animated_twice_then_home(true), no_violations());
    }

    #[test]
    fn r636_an_animated_card_back_in_its_backrow_that_attacked_twice_with_no_windfury_aura_is_still_an_extra_attack()
     {
        let found = animated_twice_then_home(false);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("I2 extra attack"), "{}", found[0]);
    }
}

/// I2: a Corvette summoned, killing twice and gone inside one action drew its keywords (`drawn_keywords`), so each kill may ready it (R3543003, R781004; fuzz seed 1778).
mod i2_r3543003_a_drone_corvette_gone_by_the_end {
    use super::*;

    const CORVETTE: &str = "stinkyscape-t-drone-corvette";

    fn three_attacks_then_gone(kills: bool) -> Vec<String> {
        let mut g = scenario(json!({
            "p2": { "field": [
                { "def": VANILLA, "lane": 1 }, { "def": VANILLA, "lane": 2 }, { "def": VANILLA, "lane": 3 },
            ] },
        }));
        let mut preys: Vec<CardInstance> = (1..=3).map(|lane| g.unit_at(PlayerId::P2, lane)).collect();
        let mut monitor = create_invariant_monitor(g.state());
        let mut events = vec![event(json!({
            "type": "summoned", "player": "p1", "instanceId": "corvette", "defId": CORVETTE,
            "row": "units", "lane": 1,
        }))];
        let declared = |prey: &CardInstance| {
            event(
                json!({ "type": "attackDeclared", "attackerId": "corvette", "targetId": prey.id, "forced": false }),
            )
        };
        for prey in preys.iter_mut().take(2) {
            events.push(declared(prey));
            if kills {
                jackioh_engine::zones::cease_to_exist(g.state_mut(), prey);
                events.push(event(json!({
                    "type": "destroyed", "instanceId": prey.id, "defId": VANILLA, "owner": "p2",
                    "controller": "p2", "attack": 1, "maxHealth": 1, "killerId": "corvette",
                })));
            }
        }
        events.push(declared(&preys[2]));
        events.push(event(json!({
            "type": "destroyed", "instanceId": "corvette", "defId": CORVETTE, "owner": "p1", "controller": "p1",
            "attack": 1, "maxHealth": 1,
        })));
        record_allowances(g.state(), &events, &[2, 2, 2]);
        monitor.after(&events, g.state())
    }

    #[test]
    fn r3543003_a_drone_corvette_summoned_and_gone_inside_one_action_that_kills_twice_may_attack_a_third_time()
     {
        assert_eq!(three_attacks_then_gone(true), no_violations());
    }

    #[test]
    fn r3543003_a_drone_corvette_gone_by_the_end_that_killed_nothing_may_not_attack_a_third_time() {
        let found = three_attacks_then_gone(false);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("I2 extra attack"), "{}", found[0]);
    }
}

/// R10232006, R767000: Core #89's "attack again", which only its kept scripts still have.
fn under_the_eater_that_attacks_again<T>(run: impl FnOnce() -> T) -> T {
    const EATER: &str = "core-089";
    jackioh_cards::register_all();
    let (_, _, kept) = jackioh_cards::KEPT_SCRIPTS
        .iter()
        .rev()
        .find(|(id, _, _)| *id == EATER)
        .expect("Corpse Eater's script before #10232 is kept");
    let shipped: &'static jackioh_engine::ShippedCatalog =
        Box::leak(Box::new(jackioh_engine::ShippedCatalog::new(
            "kept",
            jackioh_cards::CATALOG.clone(),
            indexmap::IndexMap::from([(EATER.to_string(), kept())]),
        )));
    jackioh_engine::with_shipped(Some(shipped), run)
}

/// I2 and R3139004: an attack that killed nothing readies an attacker whose own `afterAttack` answers it (Core #89), so its next is no extra one (fuzz seed 11162).
mod i2_r3139004_a_second_attack_after_an_attack_on_a_unit_inside_one_action {
    use super::*;

    const CORPSE_EATER: &str = "core-089";

    fn two_attacks_on_a_unit(attacker: &str) -> Vec<String> {
        let g = scenario(json!({
            "p1": { "field": [{ "def": attacker, "lane": 1 }] },
            "p2": { "field": [{ "def": VANILLA, "lane": 1 }] },
        }));
        let unit = g.unit_at(PlayerId::P1, 1);
        let prey = g.unit_at(PlayerId::P2, 1);
        let mut monitor = create_invariant_monitor(g.state());
        let declared = || {
            event(
                json!({ "type": "attackDeclared", "attackerId": unit.id, "targetId": prey.id, "forced": false }),
            )
        };
        monitor.after(&[declared(), declared()], g.state())
    }

    #[test]
    fn r3139004_a_corpse_eater_that_attacks_a_unit_twice_inside_one_action_is_readied_by_the_first() {
        under_the_eater_that_attacks_again(|| {
            assert_eq!(two_attacks_on_a_unit(CORPSE_EATER), no_violations());
        });
    }

    #[test]
    fn r3139004_a_unit_with_no_after_attack_text_that_attacks_a_unit_twice_inside_one_action_is_an_extra_attack()
     {
        let found = two_attacks_on_a_unit(VANILLA);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("I2 extra attack"), "{}", found[0]);
    }
}

/// I2: a Prime's joiner declares a forced attack first, the Prime's own combat follows with no declaration, so its Frenzy's attack back answers the kill (R1203, R3543003; fuzz seed 867).
mod i2_r1203_a_prime_s_kill_behind_its_joiners {
    use super::*;

    const PRIME: &str = "meditative-091-1";
    const FENDER: &str = "core-001";
    const STOCKPILE: &str = "core-005";

    /// p1's Prime (Frenzy when `frenzy`) kills p2's Vanilla behind its joiner, then attacks each of `then`, each step under one monitor.
    fn kill_behind_a_joiner(
        frenzy: bool,
        then: &[&str],
    ) -> (Scenario, InvariantMonitor, String, Vec<String>) {
        let mut g = scenario(json!({
            "p1": { "hand": [FENDER, STOCKPILE], "library": [], "field": [{ "def": PRIME, "lane": 1 }] },
            "p2": { "hand": [STOCKPILE], "field": [{ "def": VANILLA, "lane": 1 }] },
        }));
        let prime = g.unit_at(PlayerId::P1, 1).id;
        let prey = g.unit_at(PlayerId::P2, 1).id;
        if frenzy {
            find_instance_mut(g.state_mut(), &prime).expect("the Prime").granted_keywords =
                vec![json_as::<Keyword>(json!({ "kind": "Frenzy" }))];
        }
        let mut monitor = create_invariant_monitor(g.state());
        let mut found = Vec::new();
        for target in std::iter::once(prey.as_str()).chain(then.iter().copied()) {
            let attack = ActionBody::Attack { attacker_id: prime.clone(), target_id: target.to_string() };
            // `before` reads the Frenzy the Prime begins each attack with (R3543003).
            found.extend(
                monitor
                    .before(g.state(), PlayerId::P1, &attack)
                    .into_iter()
                    .filter(|found| !found.starts_with("I3 ")),
            );
            g.attack(prime.as_str(), if target == "hero-p2" { "hero" } else { target });
            found.extend(monitor.after(g.last_events(), g.state()));
        }
        g.expect_in_zone(prey.as_str(), "graveyard");
        (g, monitor, prime, found)
    }

    #[test]
    fn r1203_r3543003_a_frenzied_prime_that_kills_behind_its_joiner_may_attack_twice_more() {
        let (.., found) = kill_behind_a_joiner(true, &["hero-p2", "hero-p2"]);
        assert_eq!(found, no_violations());
    }

    #[test]
    fn r1203_a_prime_with_no_frenzy_that_kills_behind_its_joiner_still_has_windfury_s_two_alone() {
        let (g, mut monitor, prime, found) = kill_behind_a_joiner(false, &["hero-p2"]);
        assert_eq!(found, no_violations());
        let third = event(
            json!({ "type": "attackDeclared", "attackerId": prime, "targetId": "hero-p2", "forced": false }),
        );
        let found = monitor.after(&[third], g.state());
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("I2 extra attack"), "{}", found[0]);
    }
}

/// I2 (R3543003, R9659000): a kill by an attack whose Trap window made Units fight first (Duos fuzz seed 221).
mod i2_a_kill_behind_the_fight_a_trap_makes {
    use super::*;

    const SWARM_SHIELD: &str = "infiniteassault-087";
    const BLACK_HANDS: &str = "vainglorious-195";
    const KILLER: &str = "stand-in (1) 8/20";

    /// p1's Unit (Frenzy when `frenzy`) kills p2's Vanilla, whose Swarm Shield's Workers its Black Hands
    /// makes fight; then it attacks a Worker.
    fn found_attacking_twice(frenzy: bool) -> Vec<String> {
        let mut g = scenario(json!({
            "p1": { "hand": [VANILLA], "field": [{ "def": KILLER, "lane": 1 }], "backrow": [BLACK_HANDS] },
            "p2": { "hand": [VANILLA], "field": [{ "def": VANILLA, "lane": 2 }], "backrow": [SWARM_SHIELD] },
        }));
        let killer = g.unit_at(PlayerId::P1, 1).id;
        let prey = g.unit_at(PlayerId::P2, 2).id;
        if frenzy {
            find_instance_mut(g.state_mut(), &killer).expect("the Unit").granted_keywords =
                vec![json_as::<Keyword>(json!({ "kind": "Frenzy" }))];
        }
        let mut monitor = create_invariant_monitor(g.state());
        let attack = ActionBody::Attack { attacker_id: killer.clone(), target_id: prey.clone() };
        let mut found: Vec<String> = monitor
            .before(g.state(), PlayerId::P1, &attack)
            .into_iter()
            .filter(|found| !found.starts_with("I3 "))
            .collect();
        g.attack(killer.as_str(), prey.as_str());
        found.extend(monitor.after(g.last_events(), g.state()));
        let fought = |event: &GameEvent| matches!(event, GameEvent::AttackDeclared { forced: true, .. });
        assert!(g.last_events().iter().any(fought), "PREMISE: Black Hands made two Workers fight");
        g.expect_in_zone(prey.as_str(), "graveyard");
        assert_eq!(found, no_violations());
        let again = event(
            json!({ "type": "attackDeclared", "attackerId": killer, "targetId": "hero-p2", "forced": false }),
        );
        monitor.after(&[again], g.state())
    }

    #[test]
    fn r3543003_a_frenzied_unit_s_kill_after_that_fight_gives_an_attack_back() {
        assert_eq!(found_attacking_twice(true), no_violations());
    }

    #[test]
    fn r3543003_with_no_frenzy_the_second_attack_is_extra() {
        let found = found_attacking_twice(false);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("I2 extra attack"), "{}", found[0]);
    }
}

/// I18 (R3100000, R9663030): a Unit's return after its attack from the hand is no part of that attack.
mod i18_an_attacker_resummoned_from_the_hand {
    use super::*;

    const VAMOS_MACHINE: &str = "vaingloriousplus-006";
    const SCORNBOI: &str = "stinkyscape-115";
    const KILLER: &str = "traininggrounds-008";
    const WALL: &str = "stand-in (1) 0/30";

    #[test]
    fn r9663030_what_its_aura_exiles_as_it_returns_is_not_forecast() {
        let mut g = scenario(json!({
            "p1": { "hand": [WALL, VANILLA], "field": [{ "def": KILLER, "lane": 1 }], "mana": 10 },
            "p2": { "hand": [VANILLA], "field": [{ "def": SCORNBOI, "lane": 1 }], "backrow": [VAMOS_MACHINE] },
        }));
        let scornboi = g.unit_at(PlayerId::P2, 1).id;
        g.attack(KILLER, scornboi.as_str());
        g.play(WALL, json!({ "zone": 2 }));
        g.end_turn();
        let wall = g.unit_at(PlayerId::P1, 2).id;
        let mut monitor = create_invariant_monitor(g.state());
        let attack = ActionBody::Attack { attacker_id: scornboi.clone(), target_id: wall.clone() };
        let _ = monitor.before(g.state(), PlayerId::P2, &attack);
        g.act(attack, PlayerId::P2, "attack from the hand");
        g.expect_in_zone(scornboi.as_str(), "field");
        g.expect_in_zone(wall.as_str(), "exile");
        assert_eq!(monitor.after(g.last_events(), g.state()), no_violations());
    }

    const SUPPRESSIVE_AURA: &str = "core-046";
    const FRAIL: &str = "stand-in (1) 3/1";
    const BRUTE: &str = "stand-in (1) 14/14";
    const PREY: &str = "stand-in (1) 0/1";

    /// p2's Frail, sent back to the hand by Vamos Machine, attacks `target` from there; p1 played `cards` first.
    fn frail_attacks(cards: &[&str], target: &str) -> (Scenario, String, usize, Vec<String>) {
        let mut hand = cards.to_vec();
        hand.push(VANILLA);
        let mut g = scenario(json!({
            "p1": {
                "hand": hand,
                "field": [{ "def": BRUTE, "lane": 1 }, { "def": PREY, "lane": 2 }],
                "mana": 10,
            },
            "p2": { "hand": [VANILLA], "field": [{ "def": FRAIL, "lane": 1 }], "backrow": [VAMOS_MACHINE] },
        }));
        let frail = g.unit_at(PlayerId::P2, 1).id;
        g.attack(BRUTE, frail.as_str());
        for card in cards {
            g.play(*card, json!({}));
        }
        g.end_turn();
        g.expect_in_zone(frail.as_str(), "hand");
        let target_id = match target {
            PREY => g.unit_at(PlayerId::P1, 2).id,
            hero => hero.to_string(),
        };
        let mut monitor = create_invariant_monitor(g.state());
        let attack = ActionBody::Attack { attacker_id: frail.clone(), target_id };
        let _ = monitor.before(g.state(), PlayerId::P2, &attack);
        g.act(attack, PlayerId::P2, "attack from the hand");
        let found = monitor.after(g.last_events(), g.state());
        (g, frail, monitor.forecast_judged(), found)
    }

    /// Fuzz seed 25549: Suppressive Aura takes the last Health of the Unit that comes back.
    #[test]
    fn r9663030_a_unit_its_return_to_the_field_kills_is_not_forecast() {
        let (mut g, frail, _, found) = frail_attacks(&[SUPPRESSIVE_AURA], "hero-p1");
        g.expect_in_zone(frail.as_str(), "graveyard");
        assert_eq!(found, no_violations());
    }

    /// What the combat itself destroys, before the return, is still held to the forecast.
    #[test]
    fn r9663030_i18_still_judges_an_attack_from_the_hand_whose_unit_survives() {
        for target in ["hero-p1", PREY] {
            let (mut g, frail, judged, found) = frail_attacks(&[], target);
            g.expect_in_zone(frail.as_str(), "field");
            assert_eq!(found, no_violations(), "{target}");
            assert_eq!(judged, 1, "{target}");
            let killed = |event: &GameEvent| matches!(event, GameEvent::Destroyed { .. });
            assert_eq!(g.last_events().iter().any(killed), target == PREY, "PREMISE: {target}");
        }
    }
}

/// I16, R78 (fuzz seed 2965): what Tension Bow lends a Unit attacking from its hand.
mod i16_a_rider_on_an_attack_from_the_hand {
    use super::*;

    const VAMOS_MACHINE: &str = "vaingloriousplus-006";
    const TENSION_BOW: &str = "vainglorious-028";
    const KILLER: &str = "stand-in (1) 14/14";

    #[test]
    fn r9663030_it_goes_with_the_attack_if_the_unit_stays_in_the_hand() {
        for full in [false, true] {
            let lanes = if full { 2..=5 } else { 2..=2 };
            let field: Vec<Value> = lanes.map(|lane| json!({ "def": VANILLA, "lane": lane })).collect();
            let mut g = scenario(json!({
                "p1": { "hand": [VANILLA], "field": [{ "def": KILLER, "lane": 1 }] },
                "p2": {
                    "hand": [VANILLA, VANILLA],
                    "field": field,
                    "backrow": [VAMOS_MACHINE, { "def": TENSION_BOW, "radiant": true }],
                    "mana": 10,
                },
            }));
            let id = g.unit_at(PlayerId::P2, 2).id;
            g.attack(KILLER, id.as_str());
            g.end_turn();
            if full {
                for lane in [1, 2] {
                    let extra = g
                        .state()
                        .players
                        .p2
                        .hand
                        .iter()
                        .find(|card| card.id != id && card.def_id == VANILLA)
                        .expect("one")
                        .id
                        .clone();
                    g.play(extra.as_str(), json!({ "zone": lane }));
                }
            }
            let mut monitor = create_invariant_monitor(g.state());
            let attack = ActionBody::Attack { attacker_id: id.clone(), target_id: "hero-p1".to_string() };
            let _ = monitor.before(g.state(), PlayerId::P2, &attack);
            g.act(attack, PlayerId::P2, "attack from the hand");
            assert_eq!(monitor.after(g.last_events(), g.state()), no_violations());
            g.expect_in_zone(id.as_str(), if full { "hand" } else { "field" });
            assert_eq!(g.card(id.as_str()).turn_buff.is_none(), full, "Trample lasts the turn on the field");
        }
    }

    #[test]
    fn r9663030_an_attack_from_the_hand_called_off_leaves_nothing_on_the_unit() {
        for trap in ["infiniteassault-029", "infiniteassault-148", "core-096"] {
            let mut g = scenario(json!({
                "p1": {
                    "hand": [VANILLA],
                    "field": [{ "def": KILLER, "lane": 1 }],
                    "backrow": [{ "def": trap, "lane": 2 }],
                },
                "p2": {
                    "hand": [VANILLA],
                    "field": [{ "def": VANILLA, "lane": 2 }],
                    "backrow": [VAMOS_MACHINE, { "def": TENSION_BOW, "radiant": true }],
                },
            }));
            let id = g.unit_at(PlayerId::P2, 2).id;
            g.attack(KILLER, id.as_str());
            g.end_turn();
            g.state_mut().players.p1.hero.health = 1;
            let mut monitor = create_invariant_monitor(g.state());
            let attack = ActionBody::Attack { attacker_id: id.clone(), target_id: "hero-p1".to_string() };
            let _ = monitor.before(g.state(), PlayerId::P2, &attack);
            g.act(attack, PlayerId::P2, "attack from the hand");
            assert_eq!(monitor.after(g.last_events(), g.state()), no_violations(), "{trap}");
            let called_off = |event: &GameEvent| matches!(event, GameEvent::AttackCancelled { .. });
            assert!(g.last_events().iter().any(called_off), "PREMISE: {trap}");
        }
    }
}

/// I21, R9663010 (fuzz seeds 2894 and 3065): VG+ #22.3 Vigor, Immune to Spells, gains what a Spell would deal its friend.
mod i21_vigor_gains_from_a_spell_s_hit {
    use super::*;

    const VIGOR: &str = "vaingloriousplus-022-3";
    const BOLT: &str = "traininggrounds-011";

    #[test]
    fn r9663010_the_gain_is_its_own_ability_s_not_the_spell_s() {
        let mut g = scenario(json!({
            "p1": { "hand": [BOLT, VANILLA], "mana": 10 },
            "p2": { "hand": [VANILLA], "field": [{ "def": VIGOR, "lane": 1 }, { "def": VANILLA, "lane": 2 }] },
        }));
        let vigor = g.unit_at(PlayerId::P2, 1).id;
        let ward = g.unit_at(PlayerId::P2, 2).id;
        find_instance_mut(g.state_mut(), &vigor).expect("Vigor").granted_keywords =
            vec![json_as::<Keyword>(json!({ "kind": "Immune to Spells" }))];
        let mut monitor = create_invariant_monitor(g.state());
        start_run_record();
        g.play(BOLT, json!({ "targets": [{ "pick": "instance", "instanceId": ward }] }));
        assert_eq!(monitor.after(g.last_events(), g.state()), no_violations());
        assert!(g.card(vigor.as_str()).buffs.attack > 0, "PREMISE: it gained");
    }
}

/// I2: a unit entering inside one action already holding Windfury (autopilot, R1183002; #1216).
mod i2_a_windfury_unit_that_enters_inside_one_action {
    use super::*;

    const RHINO: &str = "meditative-002";

    fn entered_and_declared_twice(unit: &CardInstance) -> Vec<GameEvent> {
        let declared = json!({ "type": "attackDeclared", "attackerId": unit.id, "targetId": "hero-p2", "forced": false });
        vec![
            event(json!({
                "type": "cardPlayed", "player": "p1", "instanceId": unit.id, "defId": unit.def_id, "costPaid": 0,
            })),
            event(json!({
                "type": "summoned", "player": "p1", "instanceId": unit.id, "defId": unit.def_id,
                "row": "units", "lane": 1,
            })),
            event(declared.clone()),
            event(declared),
        ]
    }

    fn hand_card(gained: Option<&str>) -> (Scenario, CardInstance) {
        let mut g = scenario(json!({ "p1": { "hand": [VANILLA] } }));
        let card = g.state().players.p1.hand[0].clone();
        if let Some(kind) = gained {
            find_instance_mut(g.state_mut(), &card.id).expect("the hand card").tuning =
                Some(json_as(json!({ "addKeywords": [{ "kind": kind }] })));
        }
        (g, card)
    }

    #[test]
    fn r636_r1183002_a_windfury_card_from_the_hand_that_enters_and_declares_twice_in_one_action_is_one_legal_windfury_turn()
     {
        let (mut g, card) = hand_card(Some("Windfury"));
        let mut monitor = create_invariant_monitor(g.state());
        assert_eq!(monitor.before(g.state(), PlayerId::P1, &ActionBody::EndTurn), no_violations());
        g.state_mut().players.p1.hand.clear();
        let events = entered_and_declared_twice(&card);
        record_allowances(g.state(), &events, &[2, 2]);
        assert_eq!(monitor.after(&events, g.state()), no_violations());
    }

    #[test]
    fn r636_a_windfury_unit_made_inside_the_action_is_read_where_the_action_left_it() {
        let mut g = scenario(json!({ "p1": { "field": [{ "def": RHINO, "lane": 1 }] } }));
        let rhino = g.unit_at(PlayerId::P1, 1);
        let turn = g.state().turn;
        find_instance_mut(g.state_mut(), &rhino.id).expect("the Rhino").summoned_turn = Some(turn);
        let mut monitor = create_invariant_monitor(g.state());
        let events = entered_and_declared_twice(&rhino);
        assert_eq!(monitor.after(&events, g.state()), no_violations());
    }

    #[test]
    fn r636_a_unit_with_no_windfury_that_enters_and_declares_twice_in_one_action_is_still_an_extra_attack() {
        let (g, card) = hand_card(None);
        let mut monitor = create_invariant_monitor(g.state());
        assert_eq!(monitor.before(g.state(), PlayerId::P1, &ActionBody::EndTurn), no_violations());
        let events = entered_and_declared_twice(&card);
        record_allowances(g.state(), &events, &[1, 1]);
        let found = monitor.after(&events, g.state());
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("I2 extra attack"), "{}", found[0]);
    }
}

mod r5646000_i2_reads_each_declaration_s_recorded_allowance {
    use super::*;

    const DOME: &str = "stinkyscapeplus-063";

    fn has_windfury(g: &Scenario, unit: &CardInstance) -> bool {
        keywords_of(g.state(), unit).iter().any(|keyword| keyword.kind() == KeywordKind::Windfury)
    }

    fn declared(unit: &CardInstance) -> GameEvent {
        event(
            json!({ "type": "attackDeclared", "attackerId": unit.id, "targetId": "hero-p2", "forced": false }),
        )
    }

    fn destroyed(unit: &CardInstance) -> GameEvent {
        event(json!({
            "type": "destroyed", "instanceId": unit.id, "defId": VANILLA, "owner": "p1", "controller": "p1",
            "attack": 1, "maxHealth": 1,
        }))
    }

    /// R5297001's aura guess passed it: a Windfury aura stood, though not its side's (R4665002).
    #[test]
    fn r5646000_a_unit_with_no_windfury_gone_by_the_end_under_only_the_other_side_s_windfury_aura_made_an_extra_attack()
     {
        let mut g = scenario(json!({
            "p1": { "field": [{ "def": VANILLA, "lane": 1 }] },
            "p2": { "field": [{ "def": VANILLA, "lane": 1 }], "backrow": [{ "def": DOME, "lane": 1 }] },
        }));
        let mut unit = g.unit_at(PlayerId::P1, 1);
        let theirs = g.unit_at(PlayerId::P2, 1);
        assert!(has_windfury(&g, &theirs), "setup: p2's Dome gives p2's Vanilla Windfury");
        assert!(!has_windfury(&g, &unit), "setup: p2's Dome gives p1's Vanilla nothing");
        let mut monitor = create_invariant_monitor(g.state());
        jackioh_engine::zones::cease_to_exist(g.state_mut(), &mut unit);
        let events = [declared(&unit), declared(&unit), destroyed(&unit)];
        record_allowances(g.state(), &events, &[1, 1]);
        let found = monitor.after(&events, g.state());
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("I2 extra attack"), "{}", found[0]);
    }

    /// p1's Vanilla declares, gains `keyword`, declares again and is gone, judged with `allowed`.
    fn granted_between(keyword: &str, allowed: &[i32]) -> Vec<String> {
        let mut g = scenario(json!({ "p1": { "field": [{ "def": VANILLA, "lane": 1 }] } }));
        let mut unit = g.unit_at(PlayerId::P1, 1);
        let mut monitor = create_invariant_monitor(g.state());
        jackioh_engine::zones::cease_to_exist(g.state_mut(), &mut unit);
        let granted =
            event(json!({ "type": "keywordGranted", "instanceId": unit.id, "keyword": { "kind": keyword } }));
        let events = [declared(&unit), granted, declared(&unit), destroyed(&unit)];
        record_allowances(g.state(), &events, allowed);
        monitor.after(&events, g.state())
    }

    #[test]
    fn r5646000_a_unit_granted_windfury_between_its_two_declarations_in_one_action_is_clean_read_off_the_record()
     {
        assert_eq!(granted_between("Windfury", &[1, 2]), no_violations());
    }

    #[test]
    fn r5646000_a_unit_granted_another_keyword_between_its_two_declarations_made_an_extra_attack() {
        let found = granted_between("Taunt", &[1, 1]);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("I2 extra attack"), "{}", found[0]);
    }
}

mod i6_hidden_information_in_what_each_seat_is_sent {
    use super::*;

    struct Board {
        g: Scenario,
        unit: CardInstance,
        secret: CardInstance,
        trap: CardInstance,
    }

    fn board() -> Board {
        let g = scenario(json!({
            "p1": { "field": [{ "def": VANILLA, "lane": 1 }] },
            "p2": { "hand": [SPECIESIST], "library": [HIT_JOB], "backrow": [{ "def": MY_PAWN, "lane": 1 }] },
        }));
        let unit = g.unit_at(PlayerId::P1, 1);
        let secret = match g.state().players.p2.hand.first() {
            Some(card) => card.clone(),
            None => panic!("setup: p2 should hold a card in hand"),
        };
        let trap = backrow_at(&g, PlayerId::P2, 1, "p2 should hold a face-down trap in lane 1");
        Board { g, unit, secret, trap }
    }

    fn violations(g: &Scenario, seat: PlayerId, events: &[GameEvent]) -> Vec<String> {
        let mut view = view_for(g.state(), seat);
        view.events.extend(events.iter().cloned());
        hidden_information_violations(g.state(), seat, &view, &legal_actions(g.state(), seat))
    }

    fn drawn(player: &str, instance_id: &str, def_id: &str) -> GameEvent {
        event(json!({ "type": "drawn", "player": player, "instanceId": instance_id, "defId": def_id }))
    }

    fn quoted(text: &str) -> String {
        format!("\"{text}\"")
    }

    #[test]
    fn i6_is_clean_on_a_board_with_a_hidden_hand_library_and_face_down_trap_from_both_seats() {
        let Board { g, .. } = board();
        assert_eq!(violations(&g, PlayerId::P1, &[]), no_violations());
        assert_eq!(violations(&g, PlayerId::P2, &[]), no_violations());
        assert_eq!(create_invariant_monitor(g.state()).hidden(g.state()), no_violations());
    }

    #[test]
    fn r97_i6_fires_on_an_event_naming_a_hidden_hand_card_by_id_and_definition() {
        let Board { g, secret, .. } = board();
        let found = violations(&g, PlayerId::P1, &[drawn("p2", &secret.id, &secret.def_id)]);
        assert!(found.iter().all(|message| message.starts_with("I6")), "{found:?}");
        assert!(found.iter().any(|message| message.contains(&quoted(&secret.id))), "{found:?}");
        assert!(found.iter().any(|message| message.contains(&quoted(&secret.def_id))), "{found:?}");
    }

    #[test]
    fn r97_i6_fires_on_a_hidden_card_s_definition_left_beside_the_sentinel() {
        let Board { g, secret, .. } = board();
        let found = violations(&g, PlayerId::P1, &[drawn("p2", HIDDEN_ID, &secret.def_id)]);
        assert!(found.iter().any(|message| message.contains(&quoted(&secret.def_id))), "{found:?}");
        assert!(!found.iter().any(|message| message.contains(&quoted(&secret.id))), "{found:?}");
    }

    #[test]
    fn r97_i6_fires_on_a_hidden_definition_beside_an_id_that_vouches_for_nothing_made_up_a_hero_s_or_another_card_s()
     {
        let Board { g, unit, secret, trap } = board();
        for instance_id in ["c900", "hero-p2", unit.id.as_str()] {
            for def_id in [secret.def_id.as_str(), trap.def_id.as_str()] {
                let found = violations(&g, PlayerId::P1, &[drawn("p2", instance_id, def_id)]);
                assert!(
                    found.iter().any(|message| message.contains(&quoted(def_id))),
                    "{instance_id} {def_id}: {found:?}"
                );
            }
        }
    }

    #[test]
    fn r227_i6_judges_a_former_id_by_the_card_it_became_a_face_down_trap_s_old_id_is_hidden_like_the_trap() {
        let Board { mut g, trap, .. } = board();
        g.state_mut().applied = vec![AppliedAction {
            nonce: "i6-former".into(),
            events: vec![event(json!({
                "type": "controlChanged", "instanceId": trap.id, "controller": "p2", "row": "backrow", "lane": 1,
                "formerId": "c-former",
            }))],
            causes: Vec::new(),
        }];
        assert_eq!(violations(&g, PlayerId::P1, &[]), no_violations());
        let by_id = violations(&g, PlayerId::P1, &[drawn("p2", "c-former", HIDDEN_ID)]);
        assert!(by_id.iter().any(|message| message.contains(&quoted("c-former"))), "{by_id:?}");
        let with_def = violations(&g, PlayerId::P1, &[drawn("p2", "c-former", &trap.def_id)]);
        assert!(with_def.iter().any(|message| message.contains(&quoted(&trap.def_id))), "{with_def:?}");
    }

    #[test]
    fn r419_r227_i6_lets_a_card_rollback_recreated_carry_its_old_id_once_it_reads_though_it_was_transformed_away_unseen()
     {
        let Board { mut g, unit, trap, .. } = board();
        g.state_mut().applied = vec![AppliedAction {
            nonce: "i6-rollback".into(),
            events: vec![
                event(json!({
                    "type": "transformed", "instanceId": "c-old", "fromDefId": trap.def_id, "toDefId": VANILLA,
                    "newInstanceId": unit.id, "hiddenFrom": ["p1"],
                })),
                event(json!({
                    "type": "controlChanged", "instanceId": unit.id, "controller": "p1", "row": "units", "lane": 1,
                    "formerId": "c-old",
                })),
            ],
            causes: Vec::new(),
        }];
        let sent =
            serde_json::to_string(&view_for(g.state(), PlayerId::P1).events).expect("events serialize");
        assert!(sent.contains("c-old"), "{sent}");
        assert_eq!(violations(&g, PlayerId::P1, &[]), no_violations());
    }

    #[test]
    fn r311_r312_i6_reads_the_seat_s_own_library_only_as_it_was_shown_going_in() {
        let mut g = scenario(json!({ "p1": { "library": [SHEEPISH] } }));
        assert!(!g.state().players.p1.library.is_empty(), "setup: p1 should hold a library card");
        let shown = drawn("p1", HIDDEN_ID, SHEEPISH);
        assert_eq!(violations(&g, PlayerId::P1, std::slice::from_ref(&shown)), no_violations());

        g.state_mut().players.p1.library[0].known_as = None;
        assert_eq!(violations(&g, PlayerId::P1, &[]), no_violations());
        let found = violations(&g, PlayerId::P1, &[shown]);
        assert!(found.iter().any(|message| message.contains(&quoted(SHEEPISH))), "{found:?}");
        let mut listed = view_for(g.state(), PlayerId::P1);
        listed.you.own_library = Some(LibraryView {
            cards: vec![LibraryEntryView {
                def_id: SHEEPISH.into(),
                radiant: false,
                count: 1,
                created: None,
            }],
            unknown: 0,
        });
        let found = hidden_information_violations(
            g.state(),
            PlayerId::P1,
            &listed,
            &legal_actions(g.state(), PlayerId::P1),
        );
        assert!(found.iter().any(|message| message.contains(&quoted(SHEEPISH))), "{found:?}");
    }

    #[test]
    fn r177_i6_lets_a_face_down_trap_through_legal_actions_as_a_bare_target_and_fires_on_a_hidden_hand_card()
    {
        let Board { g, unit, secret, trap } = board();
        let view = view_for(g.state(), PlayerId::P1);
        let offer = |target_id: &str| -> Vec<ActionBody> {
            vec![ActionBody::Attack { attacker_id: unit.id.clone(), target_id: target_id.to_string() }]
        };
        assert_eq!(
            hidden_information_violations(g.state(), PlayerId::P1, &view, &offer(&trap.id)),
            no_violations()
        );
        let found = hidden_information_violations(g.state(), PlayerId::P1, &view, &offer(&secret.id));
        assert!(found.iter().any(|message| message.contains("in legalActions")), "{found:?}");
    }

    /// R3777001: p1's view names p2's face-down trap in `hiddenTargets` while #36's play may target it; beside a listing without that play it names a hidden card.
    #[test]
    fn r3777001_i6_lets_the_view_name_a_face_down_target_only_as_legal_actions_offers_it() {
        let g = scenario(json!({
            "p1": { "hand": ["core-036"] },
            "p2": { "backrow": [{ "def": MY_PAWN, "lane": 1 }] },
        }));
        let trap = backrow_at(&g, PlayerId::P2, 1, "p2 should hold a face-down trap in lane 1");
        let view = view_for(g.state(), PlayerId::P1);
        assert!(
            view.hidden_targets.iter().flatten().any(|hidden| hidden.instance_id == trap.id),
            "the view names the trap's zone"
        );
        assert_eq!(violations(&g, PlayerId::P1, &[]), no_violations());
        let found = hidden_information_violations(g.state(), PlayerId::P1, &view, &[]);
        assert!(
            found
                .iter()
                .any(|message| message.contains("in the view") && message.contains(&quoted(&trap.id))),
            "{found:?}"
        );
    }

    fn offer_trap(g: &mut Scenario, trap_id: &str) -> PendingChoice {
        let prompt: PendingChoice = json_as(json!({
            "id": "i6-prompt",
            "playerId": "p1",
            "kind": "target",
            "prompt": "Choose a target",
            "options": [{
                "key": format!("instance:{trap_id}"),
                "label": "a trap",
                "selection": { "pick": "instance", "instanceId": trap_id },
            }],
            "min": 1,
            "max": 1,
            "resume": { "defId": "", "hook": "resume", "step": "none", "radiant": false, "data": {} },
        }));
        g.state_mut().pending = Some(prompt.clone());
        prompt
    }

    #[test]
    fn r177_i6_lets_p1_s_own_prompt_offer_a_face_down_trap_by_its_bare_id_and_still_fires_on_any_other_mention()
     {
        let Board { mut g, trap, .. } = board();
        offer_trap(&mut g, &trap.id);
        assert_eq!(violations(&g, PlayerId::P1, &[]), no_violations());
        let found = violations(&g, PlayerId::P1, &[drawn("p2", &trap.id, &trap.def_id)]);
        assert!(found.iter().any(|message| message.contains(&quoted(&trap.id))), "{found:?}");
        assert!(found.iter().any(|message| message.contains(&quoted(&trap.def_id))), "{found:?}");
    }

    #[test]
    fn r177_i6_fires_on_a_prompt_option_that_carries_a_face_down_trap_s_definition() {
        let Board { mut g, trap, .. } = board();
        offer_trap(&mut g, &trap.id);
        let mut leaky = view_for(g.state(), PlayerId::P1);
        match leaky.pending.as_mut() {
            Some(PendingView::ForYou(pending)) => {
                for option in pending.options.iter_mut() {
                    option.def_id = Some(trap.def_id.clone());
                    option.label = "a trap".into();
                }
            }
            _ => panic!("setup: p1 should hold the prompt"),
        }
        let found = hidden_information_violations(
            g.state(),
            PlayerId::P1,
            &leaky,
            &legal_actions(g.state(), PlayerId::P1),
        );
        assert!(found.iter().any(|message| message.contains(&quoted(&trap.def_id))), "{found:?}");
    }

    /// p1's own craft prompt offering one recipe (R880); the option key names its definition (§10.8).
    fn offer_craft(g: &mut Scenario, recipe: &CraftRecipe) {
        let prompt: PendingChoice = json_as(json!({
            "id": "i6-craft-prompt",
            "playerId": "p1",
            "kind": "craft",
            "prompt": "Choose a recipe",
            "options": [{
                "key": option_key(&Selection::Craft { recipe: recipe.clone() }),
                "label": recipe.name(),
                "selection": { "pick": "craft", "recipe": recipe },
            }],
            "min": 1,
            "max": 1,
            "resume": { "defId": "", "hook": "resume", "step": "none", "radiant": false, "data": {} },
        }));
        g.state_mut().pending = Some(prompt);
    }

    #[test]
    fn r880_i6_lets_p1_s_own_craft_prompt_name_the_definition_of_p2_s_hidden_hand_card() {
        // Fuzz seed 1708: p2's hand holds a card crafted from the recipe p1's prompt offers, so the option key and the hidden card share one `craft:` definition.
        let Board { mut g, secret, .. } = board();
        let recipe: CraftRecipe = json_as(json!({
            "cost": 1, "type": "Unit", "adjective": "Pure", "noun": "Closure",
            "attack": 2, "health": 3, "keywords": [], "echo": 0, "hats": [],
        }));
        let def = jackioh_engine::subsystems::craft::craft_id(&recipe);
        assert!(def.starts_with("craft:"), "{def}");
        g.state_mut().players.p2.hand[0].def_id = def.clone();
        offer_craft(&mut g, &recipe);
        assert_eq!(violations(&g, PlayerId::P1, &[]), no_violations());
        let found = violations(&g, PlayerId::P1, &[drawn("p2", &secret.id, &secret.def_id)]);
        assert!(found.iter().any(|message| message.contains(&quoted(&secret.id))), "{found:?}");
    }

    #[test]
    fn r97_i6_fires_on_an_event_naming_a_face_down_trap_dormant_under_a_backrow_top() {
        let g = scenario(json!({
            "p2": {
                "backrow": [
                    { "def": SHEEPISH, "lane": 1 },
                    { "def": MY_PAWN, "lane": 1, "stack": true },
                ],
            },
        }));
        let dormant = match g
            .state()
            .players
            .p2
            .backrow_piles
            .as_ref()
            .and_then(|piles| piles.first())
            .and_then(|pile| pile.first())
        {
            Some(card) => card.clone(),
            None => panic!("setup: p2 should hold a dormant trap under lane 1's top"),
        };
        assert_eq!(violations(&g, PlayerId::P1, &[]), no_violations());
        let found = violations(&g, PlayerId::P1, &[drawn("p2", &dormant.id, &dormant.def_id)]);
        assert!(found.iter().any(|message| message.contains(&quoted(&dormant.id))), "{found:?}");
        assert!(found.iter().any(|message| message.contains(&quoted(&dormant.def_id))), "{found:?}");
    }

    #[test]
    fn r466_i6_lets_a_stolen_event_name_a_card_its_viewer_could_read_where_it_was_taken() {
        let Board { mut g, secret, .. } = board();
        g.state_mut().applied = vec![AppliedAction {
            nonce: "i6-stolen".into(),
            events: vec![event(json!({
                "type": "stolen", "instanceId": secret.id, "defId": secret.def_id, "from": "p1", "to": "p2",
                "zone": "hand", "readableFrom": ["p1"],
            }))],
            causes: Vec::new(),
        }];
        let sent =
            serde_json::to_string(&view_for(g.state(), PlayerId::P1).events).expect("events serialize");
        assert!(sent.contains(&secret.id), "{sent}");
        assert_eq!(violations(&g, PlayerId::P1, &[]), no_violations());
    }

    /// p2 sets My Pawn and holds a card; p1 plays Glitch, once per seed until it draws `outcome` (R676).
    fn glitched(outcome: GlitchOutcome) -> Scenario {
        for n in 0..300 {
            let mut g = scenario(json!({
                "seed": format!("i6-glitch-{outcome}-{n}"),
                "active": "p2",
                "turn": 8,
                "p1": { "hand": [GLITCH_DEF_ID], "mana": 0 },
                "p2": { "hand": [MY_PAWN, HIT_JOB], "library": [HIT_JOB], "mana": 5 },
                "glitchBoards": [[], []],
            }));
            g.play(MY_PAWN, json!({}));
            g.end_turn();
            g.play(GLITCH_DEF_ID, json!({}));
            let drew = g
                .last_events()
                .iter()
                .any(|e| matches!(e, GameEvent::Glitched { outcome: got, .. } if *got == outcome));
            if drew {
                return g;
            }
        }
        panic!("no seed draws {outcome}");
    }

    fn ids_naming(g: &Scenario, def_id: &str) -> Vec<String> {
        g.state()
            .applied
            .iter()
            .flat_map(|entry| entry.events.iter())
            .filter_map(|event| {
                let value = serde_json::to_value(event).expect("events serialize");
                match (
                    value.get("instanceId").and_then(Value::as_str),
                    value.get("defId").and_then(Value::as_str),
                ) {
                    (Some(instance_id), Some(named)) if named == def_id => Some(instance_id.to_string()),
                    _ => None,
                }
            })
            .collect()
    }

    fn unredacted(g: &Scenario) -> PlayerView {
        let mut view = view_for(g.state(), PlayerId::P1);
        view.events = g.state().applied.iter().flat_map(|entry| entry.events.iter().cloned()).collect();
        view
    }

    #[test]
    fn r678_r764_i6_fires_on_a_face_down_trap_a_boards_glitch_took_named_openly_in_the_events_before_it() {
        let g = glitched(GlitchOutcome::Boards);
        let found = hidden_information_violations(
            g.state(),
            PlayerId::P1,
            &unredacted(&g),
            &legal_actions(g.state(), PlayerId::P1),
        );
        let ids = ids_naming(&g, MY_PAWN);
        assert!(
            found.iter().any(
                |message| message.starts_with("I6") && ids.iter().any(|id| message.contains(&quoted(id)))
            ),
            "{found:?}"
        );
        // The engine's own view is clean (R764), as is the monitor.
        assert_eq!(
            hidden_information_violations(
                g.state(),
                PlayerId::P1,
                &view_for(g.state(), PlayerId::P1),
                &legal_actions(g.state(), PlayerId::P1)
            ),
            no_violations()
        );
        assert_eq!(create_invariant_monitor(g.state()).hidden(g.state()), no_violations());
    }

    /// R9131026 (fuzz seed 6611): a boards Glitch took S+ #59 Mass Driver, face-up on the field, and its delayed
    /// effect names it a turn later. The same card last seen in p2's hand, or never seen acting, stays hidden.
    #[test]
    fn r9131026_i6_reads_a_face_up_field_card_a_boards_glitch_took_when_its_delayed_effect_names_it() {
        const MASS_DRIVER: &str = "stinkyscapeplus-059";
        let named = |acted: bool, returned: bool| -> Vec<String> {
            let mut g = scenario(json!({ "p2": { "backrow": [{ "def": MASS_DRIVER, "lane": 2 }] } }));
            let mut gone = backrow_at(&g, PlayerId::P2, 2, "p2 should control a Mass Driver");
            cease_to_exist(g.state_mut(), &mut gone);
            let (id, def_id) = (gone.id.clone(), gone.def_id.clone());
            let mut before = Vec::new();
            if acted {
                before.push(event(
                    json!({ "type": "activated", "player": "p2", "instanceId": id, "defId": def_id, "ability": "drive" }),
                ));
            }
            if returned {
                before.push(event(
                    json!({ "type": "addedToHand", "player": "p2", "instanceId": id, "defId": def_id }),
                ));
            }
            before.push(event(json!({ "type": "glitched", "player": "p2", "outcome": "boards" })));
            let after = vec![event(json!({
                "type": "hookResolving", "sourceId": id, "defId": def_id, "controller": "p2", "hook": "delayed",
            }))];
            g.state_mut().applied = [before, after]
                .into_iter()
                .enumerate()
                .map(|(n, events)| AppliedAction {
                    nonce: format!("i6-driver-{n}"),
                    events,
                    causes: Vec::new(),
                })
                .collect();
            violations(&g, PlayerId::P1, &[])
        };
        assert_eq!(named(true, false), no_violations());
        for (acted, returned) in [(true, true), (false, false)] {
            let found = named(acted, returned);
            assert!(
                found.iter().any(|message| message.starts_with("I6 hidden card in the view")),
                "{found:?}"
            );
        }
    }

    #[test]
    fn r676_r764_i6_fires_on_a_card_the_other_seat_drew_in_a_game_a_glitch_s_reset_took_named_openly_after_it()
     {
        let g = glitched(GlitchOutcome::Reset);
        let found = hidden_information_violations(
            g.state(),
            PlayerId::P1,
            &unredacted(&g),
            &legal_actions(g.state(), PlayerId::P1),
        );
        let ids = ids_naming(&g, HIT_JOB);
        assert!(
            found.iter().any(
                |message| message.starts_with("I6") && ids.iter().any(|id| message.contains(&quoted(id)))
            ),
            "{found:?}"
        );
        assert_eq!(
            hidden_information_violations(
                g.state(),
                PlayerId::P1,
                &view_for(g.state(), PlayerId::P1),
                &legal_actions(g.state(), PlayerId::P1)
            ),
            no_violations()
        );
        assert_eq!(create_invariant_monitor(g.state()).hidden(g.state()), no_violations());
    }

    #[test]
    fn r11_i6_lets_a_token_that_ceased_to_exist_be_named_openly_as_it_was_public_when_it_went() {
        let mut g = scenario(json!({ "p2": { "hand": [RUSH_TOKEN, RUSH_TOKEN] } }));
        let gone = match g.state().players.p2.hand.first() {
            Some(card) => card.clone(),
            None => panic!("setup: p2 should hold the tokens"),
        };
        g.state_mut().applied = vec![AppliedAction {
            nonce: "i6-token".into(),
            events: vec![event(json!({
                "type": "drawn", "player": "p2", "instanceId": gone.id, "defId": gone.def_id, "turnDraw": 1,
            }))],
            causes: Vec::new(),
        }];
        cease_to_exist(g.state_mut(), &mut gone.clone());
        let mut view = view_for(g.state(), PlayerId::P1);
        view.events = g.state().applied.iter().flat_map(|entry| entry.events.iter().cloned()).collect();
        let sent = serde_json::to_string(&view.events).expect("events serialize");
        assert!(sent.contains(&gone.id), "{sent}");
        assert_eq!(
            hidden_information_violations(
                g.state(),
                PlayerId::P1,
                &view,
                &legal_actions(g.state(), PlayerId::P1)
            ),
            no_violations()
        );
    }

    #[test]
    fn r316_i6_lets_a_card_a_full_library_refused_before_it_existed_be_named_openly_when_it_copies_nothing() {
        // Fuzz seed 5967: Classic+ #40's random Books are never created (R80) and copy no card, so both seats read them (R316); a Book is no token, so R11 does not cover them.
        let library: Vec<&str> = (0..LIBRARY_CAP).map(|_| VANILLA).collect();
        let mut g = scenario(json!({ "p1": { "hand": [APPROPRIATIONS], "library": library } }));
        g.play(APPROPRIATIONS, json!({ "x": 3, "modes": ["Education"] }));
        let refused: Vec<String> = g
            .last_events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::LibraryOverflow {
                    instance_id,
                    outcome: LibraryOverflowOutcome::NotCreated,
                    copy_of: None,
                    ..
                } => Some(instance_id.clone()),
                _ => None,
            })
            .collect();
        // 2X − 3 Books at X = 3 (R3996201; 2X − 2 through v0.6.5b, R3135002; 2X − 1 through v0.5.11r).
        assert_eq!(refused.len(), 3);
        for seat in [PlayerId::P1, PlayerId::P2] {
            let sent = serde_json::to_string(&view_for(g.state(), seat).events).expect("events serialize");
            for id in &refused {
                assert!(sent.contains(id.as_str()), "{seat}: {sent}");
            }
        }
        assert_eq!(create_invariant_monitor(g.state()).hidden(g.state()), no_violations());
    }
}

mod r1062_fiery_waraxe_reanimated {
    use super::*;

    #[test]
    fn r1062_i1_and_i4_stay_clean_as_fiery_waraxe_animates_again_and_attacks_the_hero() {
        let mut g = scenario(json!({
            "p1": { "hand": ["meditative-066", "core-005"] },
            "p2": { "hand": ["core-005"] },
        }));
        let mut monitor = create_invariant_monitor(g.state());
        g.play("meditative-066", json!({ "zone": 1 }));
        assert_eq!(monitor.after(g.last_events(), g.state()), no_violations());
        g.end_turn();
        assert_eq!(monitor.after(g.last_events(), g.state()), no_violations());
        g.end_turn();
        assert_eq!(monitor.after(g.last_events(), g.state()), no_violations());
        let waraxe = g.unit(PlayerId::P1, 1).expect("the waraxe").id.clone();
        let attack = ActionBody::Attack { attacker_id: waraxe.clone(), target_id: "hero-p2".to_string() };
        assert_eq!(monitor.before(g.state(), PlayerId::P1, &attack), no_violations());
        g.attack(&waraxe, "hero");
        assert_eq!(monitor.after(g.last_events(), g.state()), no_violations());
    }

    /// The animation entered nothing (R1062), so I4 reads the keyword as the animation had it, off the later event.
    #[test]
    fn r1062_i4_reads_animated_on_your_turn_as_the_animation_had_it_though_a_nerf_later_in_the_action_takes_it()
     {
        let nerfed = |announced: bool| {
            let mut g = scenario(json!({
                "p1": { "hand": ["meditative-066", "core-005"] },
                "p2": { "hand": ["core-005"] },
            }));
            let mut monitor = create_invariant_monitor(g.state());
            g.play("meditative-066", json!({ "zone": 1 }));
            assert_eq!(monitor.after(g.last_events(), g.state()), no_violations());
            g.end_turn();
            assert_eq!(monitor.after(g.last_events(), g.state()), no_violations());
            g.end_turn();
            let waraxe = g.unit(PlayerId::P1, 1).expect("the waraxe animated").clone();
            find_instance_mut(g.state_mut(), &waraxe.id)
                .expect("the waraxe")
                .tuning
                .get_or_insert_default()
                .remove_keywords = Some(vec![KeywordKind::AnimatedOnYourTurn]);
            let mut events = g.last_events().to_vec();
            if announced {
                events.push(event(json!({
                    "type": "degraded", "instanceId": waraxe.id, "defId": waraxe.def_id,
                    "change": { "kind": "keyword", "keyword": { "kind": "Animated on your turn" }, "added": false },
                })));
            }
            monitor.after(&events, g.state())
        };
        assert_eq!(nerfed(true), no_violations());
        assert!(
            nerfed(false).iter().any(|found| found.starts_with("I4 entry mismatch")),
            "an animation the state alone shows without the keyword is still an entry"
        );
    }

    /// #1216: a face-down Field Trap fused with Fiery Waraxe fires on its controller's turn and animates face-up for the first time: an entry (R383), unlike R1062's start-of-turn animation.
    #[test]
    fn r1062_r383_a_card_that_fires_as_a_trap_on_its_controllers_turn_enters_as_it_animates() {
        let mut g = scenario(json!({ "p1": { "backrow": [{ "def": "meditative-066", "lane": 1 }] } }));
        let card = backrow_at(&g, PlayerId::P1, 1, "p1 should hold the card in backrow zone 1");
        let set_on = g.state().turn;
        find_instance_mut(g.state_mut(), &card.id).expect("the card").summoned_turn = Some(set_on);
        let mut monitor = create_invariant_monitor(g.state());
        let set = event(json!({
            "type": "summoned", "player": "p1", "instanceId": card.id, "defId": card.def_id,
            "row": "backrow", "lane": 1,
        }));
        assert_eq!(monitor.after(&[set], g.state()), no_violations());

        let now = set_on + 2;
        g.state_mut().turn = now;
        find_instance_mut(g.state_mut(), &card.id).expect("the card").summoned_turn = Some(now);
        let events = vec![
            event(json!({ "type": "turnStarted", "player": "p1", "turn": now })),
            event(json!({
                "type": "trapFired", "instanceId": card.id, "defId": card.def_id, "controller": "p1",
                "row": "backrow", "lane": 1,
            })),
            event(json!({
                "type": "animated", "player": "p1", "instanceId": card.id, "defId": card.def_id,
                "backrowLane": 1, "unitLane": 1,
            })),
        ];
        assert_eq!(monitor.after(&events, g.state()), no_violations());
    }

    /// Fuzz seed 25974: a set Trap fused with Bonesaw fires on a Unit its controller's Brittle tick crumbles, and that
    /// turn start's own stage then animates it: on its side since before the turn, it enters nothing.
    #[test]
    fn r1062_a_trap_fired_in_the_brittle_tick_then_animated_at_the_turn_s_start_enters_nothing() {
        let mut g = scenario(json!({
            "p1": { "hand": [VANILLA], "library": [VANILLA, VANILLA], "mana": 10 },
            "p2": { "library": [VANILLA, VANILLA] },
        }));
        let set_on = g.state().turn;
        let unit = g.state().players.p1.hand[0].id.clone();
        let trap = craft_fused(&mut g, PlayerId::P1, &["felinorsvshumans-133", "vainglorious-023"]);
        let mut monitor = create_invariant_monitor(g.state());
        let mut step = |g: &mut Scenario, action: ActionBody, player: PlayerId| {
            assert_eq!(monitor.before(g.state(), player, &action), no_violations());
            g.act(action, player, "a turn start that fires the trap");
            assert_eq!(monitor.after(g.last_events(), g.state()), no_violations());
        };
        for id in [&unit, &trap.id] {
            let play = legal_actions(g.state(), PlayerId::P1)
                .into_iter()
                .find(|action| matches!(action, ActionBody::Play { instance_id, .. } if instance_id == id))
                .expect("it can be played");
            step(&mut g, play, PlayerId::P1);
        }
        find_instance_mut(g.state_mut(), &unit).expect("the Unit").brittle =
            Some(BrittleCounter { count: 1, since: set_on, printed: None });
        let trap = g.state().players.p1.backrow.iter().flatten().next().expect("the set trap").id.clone();
        step(&mut g, ActionBody::EndTurn, PlayerId::P1);
        step(&mut g, ActionBody::EndTurn, PlayerId::P2);

        let at = |wanted: &dyn Fn(&GameEvent) -> bool| g.last_events().iter().position(wanted);
        let fired =
            at(&|event| matches!(event, GameEvent::TrapFired { instance_id, .. } if *instance_id == trap));
        let animated =
            at(&|event| matches!(event, GameEvent::Animated { instance_id, .. } if *instance_id == trap));
        assert!(fired.is_some() && fired < animated, "it fires, then animates: {:?}", g.last_events());
        assert_eq!(g.card(&trap).summoned_turn, Some(set_on));
    }
}

/// R1126: Pareto Optimality's attack animates The Cane on the other player's turn, an entry (R383), unlike a start-of-turn animation (R1062).
mod r1126_the_canes_pareto_animation {
    use super::*;

    const PARETO: &str = "meditative-071";
    const BAD: &str = "core-t-felinor";

    #[test]
    fn r1126_r1062_the_cane_animating_on_the_other_players_turn_enters_and_i4_stays_clean() {
        let mut g = scenario(json!({
            // p1's (0) Spell keeps its turn from auto-ending (R82) once the Cane, which may not switch to Defense (R2179000), is all it has.
            "p1": { "mana": 10, "hand": [PARETO, "core-010"], "library": [VANILLA, VANILLA, VANILLA] },
            "p2": { "mana": 10, "hand": [VANILLA, BAD], "field": ["core-007"], "library": [VANILLA, VANILLA] },
        }));
        let mut monitor = create_invariant_monitor(g.state());
        g.play(PARETO, json!({}));
        assert_eq!(monitor.after(g.last_events(), g.state()), no_violations());
        let cane = g
            .card(PARETO)
            .memory
            .get("cane")
            .and_then(|found| found.as_str().map(str::to_string))
            .expect("Pareto remembers its Cane");
        g.end_turn();
        assert_eq!(monitor.after(g.last_events(), g.state()), no_violations());
        g.play(BAD, json!({}));
        assert!(
            g.last_events().iter().any(|event| matches!(
                event,
                GameEvent::Animated { instance_id, .. } if *instance_id == cane
            )),
            "the Cane animated for Pareto's attack"
        );
        assert_eq!(g.card(&cane).summoned_turn, Some(g.state().turn));
        assert_eq!(monitor.after(g.last_events(), g.state()), no_violations());
        // At p1's next start of turn it animates on its own side: no entry (R1062).
        g.end_turn();
        assert_eq!(monitor.after(g.last_events(), g.state()), no_violations());
    }
}

/// R97, R419, R11: Core #85's trap fuses a played Unit onto p2's Rush Token; Rollback puts it back a token, which
/// dies attacking and ceases to exist in the open. I6 judges a card in no pile by what it left as, so the events naming it read to both seats (R97).
mod r97_r419_a_fused_token_rolled_back_to_itself_dies_in_the_open {
    use super::*;

    const ROLLBACK: &str = "classicplus-035";
    const FUSING_TRAP: &str = "core-085";
    const MENACE: &str = "core-019";

    #[test]
    fn r97_r419_i6_stays_clean_as_a_rolled_back_token_ceases_to_exist() {
        let mut g = scenario(json!({
            "p1": { "mana": 10, "hand": [VANILLA], "field": [MENACE], "library": [VANILLA, VANILLA, VANILLA] },
            "p2": {
                "mana": 10,
                "hand": [ROLLBACK],
                "field": [RUSH_TOKEN],
                "backrow": [{ "def": FUSING_TRAP, "lane": 1 }],
                "library": [VANILLA, VANILLA, VANILLA],
            },
        }));
        let mut monitor = create_invariant_monitor(g.state());
        let token = g.unit(PlayerId::P2, 1).expect("p2's Rush Token").id;
        // Turn 11 begins with the token as a token in the snapshot (R419); the monitor reads both turn ends (I9).
        g.end_turn();
        assert_eq!(monitor.after(g.last_events(), g.state()), no_violations());
        g.end_turn();
        assert_eq!(monitor.after(g.last_events(), g.state()), no_violations());
        g.play(VANILLA, json!({ "zone": 2 }));
        assert_eq!(monitor.after(g.last_events(), g.state()), no_violations());
        assert!(g.card(&token).def_id.starts_with("t-"), "the token wears the fused definition");
        g.end_turn();
        assert_eq!(monitor.after(g.last_events(), g.state()), no_violations());
        g.play(ROLLBACK, json!({ "modes": ["1"] }));
        assert_eq!(monitor.after(g.last_events(), g.state()), no_violations());
        assert_eq!(g.card(&token).def_id, RUSH_TOKEN);
        g.attack(token.as_str(), MENACE);
        assert!(find_instance(g.state(), &token).is_none(), "the token ceased to exist");
        assert_eq!(monitor.after(g.last_events(), g.state()), no_violations());
        assert_eq!(monitor.hidden(g.state()), no_violations());
    }
}

mod i8_an_attack_or_a_switch_reduce_accepts_that_the_list_leaves_out {
    use super::*;

    fn board() -> (Scenario, CardInstance, CardInstance) {
        let g = scenario(json!({
            "p1": { "field": [{ "def": VANILLA, "lane": 1 }] },
            "p2": { "field": [{ "def": VANILLA, "lane": 1 }] },
        }));
        let unit = g.unit_at(PlayerId::P1, 1);
        let prey = g.unit_at(PlayerId::P2, 1);
        (g, unit, prey)
    }

    fn without(g: &Scenario, left_out: &ActionBody) -> Vec<ActionBody> {
        let legal = legal_actions(g.state(), PlayerId::P1);
        assert!(legal.contains(left_out), "the list should hold {left_out:?}");
        legal.into_iter().filter(|body| body != left_out).collect()
    }

    #[test]
    fn i8_is_clean_when_the_list_holds_every_attack_and_switch() {
        let (g, _, _) = board();
        let legal = legal_actions(g.state(), PlayerId::P1);
        assert_eq!(unlisted_accepted(g.state(), PlayerId::P1, &legal), no_violations());
        assert_eq!(create_invariant_monitor(g.state()).unlisted(g.state(), reduce), no_violations());
    }

    #[test]
    fn i8_fires_on_a_switch_reduce_accepts_that_the_list_leaves_out() {
        let (g, unit, _) = board();
        let left_out = ActionBody::SwitchPosition { instance_id: unit.id.clone() };
        let found = unlisted_accepted(g.state(), PlayerId::P1, &without(&g, &left_out));
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].starts_with("I8 unlisted switch accepted"), "{}", found[0]);
        assert!(found[0].contains(&unit.id), "{}", found[0]);
        assert!(found[0].contains(VANILLA), "{}", found[0]);
        assert!(found[0].contains("§4.1"), "{}", found[0]);
    }

    #[test]
    fn i8_fires_on_an_attack_reduce_accepts_that_the_list_leaves_out() {
        let (g, unit, prey) = board();
        let left_out = ActionBody::Attack { attacker_id: unit.id.clone(), target_id: prey.id.clone() };
        let found = unlisted_accepted(g.state(), PlayerId::P1, &without(&g, &left_out));
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].starts_with("I8 unlisted attack accepted"), "{}", found[0]);
        assert!(found[0].contains(&unit.id), "{}", found[0]);
        assert!(found[0].contains(&prey.id), "{}", found[0]);
        assert!(found[0].contains(VANILLA), "{}", found[0]);
        assert!(found[0].contains("§4.2"), "{}", found[0]);
    }
}

/// I8 (#2978): a `play` `reduce` accepts that the list leaves out, at card level and zone level.
mod i8_a_play_reduce_accepts_that_the_list_leaves_out {
    use super::*;

    // Comet Crash: Field Spell with Crater, Locks its zone.
    const CRATER: &str = "stinkyscape-155";
    const CARRIER: &str = "classicplus-033"; // Ivory Tower: a Unit may stack onto its zone
    const FLYING: &str = "classicplus-051"; // Jlockeed's J15 Fighter: Flying
    const TRIBUTE: &str = "core-066"; // The Rock: Tribute 1
    const FIENDER: &str = "core-092"; // Felinor Fiender: Stack

    fn board() -> Scenario {
        scenario(json!({
            "p1": { "hand": [VANILLA], "mana": 5, "library": [VANILLA, VANILLA] },
            "p2": {},
        }))
    }

    fn vanilla(g: &Scenario) -> CardInstance {
        g.state().players[PlayerId::P1]
            .hand
            .iter()
            .find(|card| card.def_id == VANILLA)
            .cloned()
            .expect("p1 should hold the Vanilla")
    }

    fn without_matching(g: &Scenario, pred: impl Fn(&ActionBody) -> bool) -> Vec<ActionBody> {
        let full = legal_actions(g.state(), PlayerId::P1);
        let kept: Vec<ActionBody> = full.iter().filter(|body| !pred(body)).cloned().collect();
        assert!(kept.len() < full.len(), "the list should hold a matching action to leave out");
        kept
    }

    fn assert_unlisted_play(found: &[String], id: &str) {
        assert!(!found.is_empty(), "an unlisted play should be reported");
        for message in found {
            assert!(message.starts_with("I8 unlisted play accepted"), "{message}");
            assert!(message.contains(id), "{message}");
            assert!(message.contains(VANILLA), "{message}");
            assert!(message.contains("§10.2"), "{message}");
        }
    }

    #[test]
    fn i8_fires_when_every_listed_play_of_a_1_cost_unit_into_one_lane_is_left_out() {
        let g = board();
        let card = vanilla(&g);
        let mut lanes: Vec<i32> = g
            .plays_of(&card)
            .iter()
            .filter_map(|body| match body {
                ActionBody::Play { zone: Some(at), .. } if at.row == Row::Units => Some(at.lane),
                _ => None,
            })
            .collect();
        lanes.sort_unstable();
        let lane = *lanes.first().expect("the list should hold a unit lane for the Vanilla");
        let left_out = ZoneChoice { row: Row::Units, lane, player: None, place: None };
        let legal = without_matching(&g, |body| {
            is_play_of(body, &card.id)
                && matches!(body, ActionBody::Play { zone: Some(at), .. } if *at == left_out)
        });
        let found = unlisted_accepted(g.state(), PlayerId::P1, &legal);
        assert_unlisted_play(&found, &card.id);
    }

    #[test]
    fn i8_fires_when_every_play_of_a_card_is_left_out() {
        let g = board();
        let card = vanilla(&g);
        let legal = without_matching(&g, |body| is_play_of(body, &card.id));
        let found = unlisted_accepted(g.state(), PlayerId::P1, &legal);
        assert_unlisted_play(&found, &card.id);
    }

    #[test]
    fn i8_is_clean_on_a_board_with_locked_zones_a_stack_pile_a_flying_unit_a_tribute_card_and_a_carrier() {
        let mut g = scenario(json!({
            "p1": {
                "hand": [CRATER, FLYING, TRIBUTE, VANILLA, FIENDER],
                "backrow": [{ "def": CARRIER, "lane": 1 }],
                "mana": 10,
                "library": [VANILLA, VANILLA],
            },
            "p2": {},
        }));
        // Crater Locks the zone its card enters (R1850006), which the setup's placement does not run: play it from the hand.
        let crater = g.card(CRATER).clone();
        let into_lane_2 = ZoneChoice { row: Row::Backrow, lane: 2, player: None, place: None };
        let play = g
            .plays_of(&crater)
            .into_iter()
            .find(|body| matches!(body, ActionBody::Play { zone: Some(at), .. } if *at == into_lane_2))
            .expect("a play of Comet Crash into backrow lane 2 is listed");
        g.act(play, PlayerId::P1, "play Comet Crash into backrow lane 2");
        let mut answers = 0;
        while g.state().pending.is_some() && answers < 5 {
            let pending = g.state().pending.clone().expect("a prompt is open");
            assert_eq!(pending.player_id, PlayerId::P1, "the prompt is p1's");
            let key = pending.options.first().expect("the prompt offers an option").key.clone();
            g.answer(json!(key));
            answers += 1;
        }
        assert!(g.state().pending.is_none(), "the play should resolve");
        assert!(
            is_locked(g.state(), ZoneSlot { player: PlayerId::P1, row: Row::Backrow, lane: 2 }),
            "Comet Crash Locks its zone as it enters"
        );
        g.play(VANILLA, json!({ "zone": 1 }));
        g.play(FIENDER, json!({ "zone": 1 }));
        let legal = legal_actions(g.state(), PlayerId::P1);
        assert_eq!(unlisted_accepted(g.state(), PlayerId::P1, &legal), no_violations());
        assert_eq!(create_invariant_monitor(g.state()).unlisted(g.state(), reduce), no_violations());
    }
}

mod i8_an_activation_reduce_accepts_that_the_list_leaves_out {
    use super::*;

    const PING: &str = "classicplus-076-1"; // Brother Ping: Activate (once a turn), deal 1 to any target
    const SCARAB: &str = "core-007"; // Jewelosco Scarab: Cry: Discover, a prompt of one pick
    const DIVIDEND: &str = "core-024"; // Efficiency Dividend: a Spell of three modes

    fn board() -> (Scenario, CardInstance) {
        let g = scenario(json!({
            "p1": { "hand": [VANILLA], "field": [PING], "library": [VANILLA, VANILLA] },
            "p2": { "hand": [VANILLA], "field": [VANILLA], "library": [VANILLA, VANILLA] },
        }));
        let ping = g.card(PING).clone();
        (g, ping)
    }

    fn at_enemy_hero(ping: &CardInstance) -> ActionBody {
        ActionBody::Activate {
            instance_id: ping.id.clone(),
            ability: Some("ping".to_string()),
            targets: Some(vec![Selection::Hero { player: PlayerId::P2 }]),
            modes: None,
            tributes: None,
        }
    }

    #[test]
    fn i8_is_clean_before_and_after_an_ability_s_one_use_and_on_the_other_turn() {
        let (mut g, ping) = board();
        let legal = legal_actions(g.state(), PlayerId::P1);
        assert!(legal.contains(&at_enemy_hero(&ping)), "the list should hold the ping");
        assert_eq!(unlisted_accepted(g.state(), PlayerId::P1, &legal), no_violations());

        g.act(at_enemy_hero(&ping), PlayerId::P1, "activate Ping");
        let legal = legal_actions(g.state(), PlayerId::P1);
        assert!(!legal.contains(&at_enemy_hero(&ping)), "a once-a-turn ability is spent");
        assert_eq!(unlisted_accepted(g.state(), PlayerId::P1, &legal), no_violations());

        g.end_turn();
        assert_eq!(create_invariant_monitor(g.state()).unlisted(g.state(), reduce), no_violations());
    }

    #[test]
    fn i8_fires_on_an_activation_and_its_alias_reduce_accepts_that_the_list_leaves_out() {
        let (g, ping) = board();
        let left_out = at_enemy_hero(&ping);
        let legal: Vec<ActionBody> =
            legal_actions(g.state(), PlayerId::P1).into_iter().filter(|body| *body != left_out).collect();
        let found = unlisted_accepted(g.state(), PlayerId::P1, &legal);
        assert_eq!(found.len(), 2, "{found:?}");
        for message in &found {
            assert!(message.starts_with("I8 unlisted activation accepted"), "{message}");
            assert!(message.contains(&ping.id), "{message}");
            assert!(message.contains(PING), "{message}");
            assert!(message.contains("§10.2"), "{message}");
        }
        assert!(found.iter().any(|message| message.contains("\"type\":\"activate\"")), "{found:?}");
        assert!(found.iter().any(|message| message.contains("\"type\":\"activatePower\"")), "{found:?}");
    }

    #[test]
    fn every_malformed_variant_of_an_open_prompt_s_answer_is_refused() {
        let mut g = scenario(json!({
            "seed": "core-007-offer",
            "p1": { "hand": [SCARAB], "mana": 4, "library": [VANILLA] },
            "p2": { "field": [VANILLA] },
        }));
        g.play(SCARAB, json!({}));
        let answer = legal_actions(g.state(), PlayerId::P1)
            .into_iter()
            .find(|body| matches!(body, ActionBody::Answer { .. }))
            .expect("the Cry's prompt should list an answer");

        let malformed = malformed_answers(g.state(), &answer);
        assert_eq!(
            malformed.iter().map(|(name, _, _)| *name).collect::<Vec<_>>(),
            [
                STALE_CHOICE_ANSWER,
                OTHER_SEAT_ANSWER,
                DROPPED_PICK_ANSWER,
                DOUBLED_PICK_ANSWER,
                UNOFFERED_PICK_ANSWER
            ]
        );
        for (name, seat, body) in malformed {
            let result = reduce(g.state(), &Action::new(body, seat, "malformed".to_string()));
            assert!(result.error.is_some(), "{name} was accepted");
        }
        assert!(malformed_answers(g.state(), &ActionBody::EndTurn).is_empty());
    }

    #[test]
    fn every_malformed_variant_of_a_listed_play_and_activation_is_refused() {
        let g = scenario(json!({
            "p1": { "hand": [DIVIDEND], "mana": 3, "field": [PING], "library": [VANILLA, VANILLA] },
            "p2": { "field": [VANILLA], "library": [VANILLA, VANILLA] },
        }));
        let ping = g.card(PING).clone();
        let legal = legal_actions(g.state(), PlayerId::P1);
        let play = legal
            .iter()
            .find(|body| matches!(body, ActionBody::Play { x: Some(_), .. }))
            .expect("the list should hold a play of the X spell")
            .clone();
        assert!(legal.contains(&at_enemy_hero(&ping)), "the list should hold the ping");

        let names = |malformed: &[(&'static str, PlayerId, ActionBody)]| {
            malformed.iter().map(|(name, _, _)| *name).collect::<Vec<_>>()
        };
        let forged_plays = malformed_actions(g.state(), PlayerId::P1, &play);
        assert_eq!(
            names(&forged_plays),
            [
                UNOFFERED_TARGET_ACTION,
                UNOFFERED_MODE_ACTION,
                UNOFFERED_ZONE_ACTION,
                NEGATIVE_X_ACTION,
                UNOFFERED_TRIBUTE_ACTION,
                UNOFFERED_PLAGUE_ACTION,
                UNOFFERED_REVEAL_ACTION
            ]
        );
        let forged_activations = malformed_actions(g.state(), PlayerId::P1, &at_enemy_hero(&ping));
        assert_eq!(
            names(&forged_activations),
            [
                UNOFFERED_ABILITY_ACTION,
                UNOFFERED_TARGET_ACTION,
                UNOFFERED_MODE_ACTION,
                UNOFFERED_TRIBUTE_ACTION,
                UNOFFERED_POWER_TARGET_ACTION
            ]
        );

        for (name, seat, body) in forged_plays.into_iter().chain(forged_activations) {
            assert_eq!(seat, PlayerId::P1, "{name}");
            let result = reduce(g.state(), &Action::new(body, seat, "malformed".to_string()));
            assert!(result.error.is_some(), "{name} was accepted");
            assert!(result.events.is_empty(), "{name} emitted {:?}", result.events);
            assert!(result.state == *g.state(), "{name} moved the state");
        }
        assert!(malformed_actions(g.state(), PlayerId::P1, &ActionBody::EndTurn).is_empty());
    }
}

/// The `unoffered-row` probe (R3543000, R10014000, §3.2, §10.5): a play forged into the row its card
/// may not stand in is refused, and no forge names a row the card may lawfully stand in.
mod unoffered_row_forge_is_refused_and_skips_the_lawful {
    use super::*;

    const FLYING: &str = "classicplus-051"; // Jlockeed's J15 Fighter: Flying, so Flexible
    const GOO_PUDDLE: &str = "vainglorious-151-1"; // Goo Puddle: a Field Spell printing Flexible (R10014000)
    const MANA_WELL: &str = "core-006"; // Mana Well: a Field Spell without Flexible

    fn hand(board: Value) -> Scenario {
        let mut p1 = json!({ "hand": [VANILLA, FLYING, GOO_PUDDLE, MANA_WELL], "mana": 10 });
        for (key, value) in board.as_object().expect("a board object") {
            p1[key] = value.clone();
        }
        scenario(json!({ "p1": p1, "p2": {} }))
    }

    fn board() -> Scenario {
        hand(json!({ "library": [VANILLA, VANILLA] }))
    }

    fn named_play(g: &Scenario, def_id: &str, row: Row) -> ActionBody {
        g.plays_of(g.card(def_id))
            .into_iter()
            .find(|body| matches!(body, ActionBody::Play { zone: Some(at), .. } if at.row == row))
            .unwrap_or_else(|| panic!("the list should hold a play of {def_id} into the {row} row"))
    }

    fn forged_names(state: &GameState, seat: PlayerId, body: &ActionBody) -> Vec<&'static str> {
        malformed_actions(state, seat, body).iter().map(|(name, _, _)| *name).collect()
    }

    fn assert_refused(state: &GameState, name: &str, seat: PlayerId, body: ActionBody) {
        let result = reduce(state, &Action::new(body, seat, "malformed".to_string()));
        assert!(result.error.is_some(), "{name} was accepted");
        assert!(result.events.is_empty(), "{name} emitted {:?}", result.events);
        assert!(result.state == *state, "{name} moved the state");
    }

    #[test]
    fn a_plain_unit_names_the_backrow_and_a_plain_field_spell_the_unit_row_and_both_are_refused() {
        let g = board();
        let state = g.state();
        for (def_id, row, other) in
            [(VANILLA, Row::Units, Row::Backrow), (MANA_WELL, Row::Backrow, Row::Units)]
        {
            let play = named_play(&g, def_id, row);
            let forged = malformed_actions(state, PlayerId::P1, &play);
            let row_forge = forged
                .iter()
                .find(|(name, _, _)| *name == UNOFFERED_ROW_ACTION)
                .unwrap_or_else(|| panic!("a play of {def_id} should forge {UNOFFERED_ROW_ACTION}"));
            match &row_forge.2 {
                ActionBody::Play { zone: Some(at), .. } => {
                    assert_eq!(at.row, other, "{def_id} forges the {other} row");
                    assert_eq!(at.lane, 1, "{def_id} forges the first open lane");
                    assert_eq!(at.player, None, "{def_id} forges its own side");
                }
                body => panic!("{UNOFFERED_ROW_ACTION} of {def_id} names a zone: {body:?}"),
            }
            for (name, seat, body) in forged {
                assert_eq!(seat, PlayerId::P1, "{name}");
                assert_refused(state, name, seat, body);
            }
        }
    }

    #[test]
    fn a_listed_unit_play_forges_every_variant_in_order() {
        let g = board();
        let play = named_play(&g, VANILLA, Row::Units);
        assert_eq!(
            forged_names(g.state(), PlayerId::P1, &play),
            [
                UNOFFERED_TARGET_ACTION,
                UNOFFERED_MODE_ACTION,
                UNOFFERED_ZONE_ACTION,
                UNOFFERED_ROW_ACTION,
                UNOFFERED_TRIBUTE_ACTION,
                UNOFFERED_PLAGUE_ACTION,
                UNOFFERED_REVEAL_ACTION
            ]
        );
    }

    #[test]
    fn a_flexible_unit_a_flexible_field_spell_equip_and_a_full_other_row_forge_no_row() {
        let g = board();
        // A Flexible Unit may stand in the backrow and a Flexible Field Spell may lie on a unit
        // zone, so neither forges the crossing (R3543000, R10014000).
        for (def_id, row) in [(FLYING, Row::Units), (GOO_PUDDLE, Row::Backrow)] {
            let play = named_play(&g, def_id, row);
            assert!(
                !forged_names(g.state(), PlayerId::P1, &play).contains(&UNOFFERED_ROW_ACTION),
                "{def_id} forges no {UNOFFERED_ROW_ACTION}"
            );
        }
        // The zone follows the host, so an Equip play forges no row (R1086).
        let mut equipped =
            PlayAction::from_body(&named_play(&g, VANILLA, Row::Units)).expect("a listed play");
        equipped.equip = Some(true);
        let equipped = equipped.into_body();
        assert!(
            !forged_names(g.state(), PlayerId::P1, &equipped).contains(&UNOFFERED_ROW_ACTION),
            "an Equip play forges no {UNOFFERED_ROW_ACTION}"
        );
        // A refused-for-occupancy probe would prove nothing about the row: the backrow is full
        // of Field Spells (a Unit def in setup would stand in the unit row instead).
        let full = hand(json!({
            "backrow": [
                { "def": MANA_WELL, "lane": 1 }, { "def": MANA_WELL, "lane": 2 },
                { "def": MANA_WELL, "lane": 3 }, { "def": MANA_WELL, "lane": 4 },
                { "def": MANA_WELL, "lane": 5 },
            ],
            "library": [VANILLA, VANILLA],
        }));
        let play = named_play(&full, VANILLA, Row::Units);
        assert!(
            !forged_names(full.state(), PlayerId::P1, &play).contains(&UNOFFERED_ROW_ACTION),
            "a full backrow forges no {UNOFFERED_ROW_ACTION}"
        );
    }

    #[test]
    fn a_unit_listed_outside_its_lawful_row_forges_no_row() {
        // R7770002: a backrow stack base takes any Unit its controller plays, so the plain Unit
        // lists a backrow play onto the Goo Puddle there; forging back into the unit row would
        // name a lawful zone the gate accepts, so no row is forged.
        let g = hand(json!({
            "backrow": [{ "def": GOO_PUDDLE, "lane": 1 }],
            "library": [VANILLA, VANILLA],
        }));
        let play = named_play(&g, VANILLA, Row::Backrow);
        assert!(
            !forged_names(g.state(), PlayerId::P1, &play).contains(&UNOFFERED_ROW_ACTION),
            "a backrow-listed plain Unit forges no {UNOFFERED_ROW_ACTION}"
        );
    }

    #[test]
    fn a_face_down_flexible_unit_still_forges_the_unit_row_and_is_refused() {
        let g = board();
        // A set is a Trap (backrow only), so the Flexible carve-out never skips it (R3806000).
        let mut set = PlayAction::from_body(&named_play(&g, FLYING, Row::Backrow)).expect("a listed play");
        set.face_down = Some(RevealAt::Cloaked);
        let backrow = set.into_body();
        let forged = malformed_actions(g.state(), PlayerId::P1, &backrow);
        let row_forge = forged
            .iter()
            .find(|(name, _, _)| *name == UNOFFERED_ROW_ACTION)
            .expect("a face-down set should forge the unit row");
        match &row_forge.2 {
            ActionBody::Play { zone: Some(at), .. } => assert_eq!(at.row, Row::Units),
            body => panic!("{UNOFFERED_ROW_ACTION} names a zone: {body:?}"),
        }
        for (name, seat, body) in forged {
            assert_refused(g.state(), name, seat, body);
        }
    }
}

/// I14 (#3062): every action `legal_actions` lists, `reduce` accepts: a forged listing and a planted reducer stand in for the bug.
mod i14_a_listed_action_reduce_refuses {
    use std::cell::Cell;

    use super::*;

    fn board() -> Scenario {
        scenario(json!({
            "p1": { "field": [{ "def": VANILLA, "lane": 1 }] },
            "p2": { "field": [{ "def": VANILLA, "lane": 1 }] },
        }))
    }

    fn refuses_everything(state: &GameState, _: &Action) -> ReduceResult {
        ReduceResult { state: state.clone(), events: Vec::new(), error: Some("planted refusal".to_string()) }
    }

    #[test]
    fn i14_is_clean_when_reduce_accepts_every_listed_action() {
        let g = board();
        assert_eq!(
            listed_refused(g.state(), PlayerId::P1, &legal_actions(g.state(), PlayerId::P1), reduce),
            no_violations()
        );
        assert_eq!(create_invariant_monitor(g.state()).listed(g.state(), reduce), no_violations());
    }

    #[test]
    fn i14_fires_once_on_a_listed_action_reduce_refuses() {
        let g = board();
        let mut legal = legal_actions(g.state(), PlayerId::P1);
        legal.push(ActionBody::SwitchPosition { instance_id: "i14-no-such-unit".to_string() });
        let found = listed_refused(g.state(), PlayerId::P1, &legal, reduce);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].starts_with("I14 listed action refused"), "{}", found[0]);
        assert!(found[0].contains("i14-no-such-unit"), "{}", found[0]);
        assert!(found[0].contains("switchPosition"), "{}", found[0]);
        assert!(found[0].contains(&format!("seed {}", g.state().seed)), "{}", found[0]);
        assert!(found[0].contains("§10.2"), "{}", found[0]);
    }

    #[test]
    fn i14_reports_a_reducer_that_panics_as_a_finding_not_a_panic() {
        let g = board();
        let found = listed_refused(
            g.state(),
            PlayerId::P1,
            &[ActionBody::EndTurn],
            |_: &GameState, _: &Action| -> ReduceResult { panic!("planted panic") },
        );
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].starts_with("I14 listed action panicked"), "{}", found[0]);
        assert!(found[0].contains("planted panic"), "{}", found[0]);
        assert!(found[0].contains("endTurn"), "{}", found[0]);
    }

    #[test]
    fn i14_sends_at_most_the_cap_spread_over_a_longer_list() {
        let g = board();
        let legal: Vec<ActionBody> = (0..I14_ACTION_CAP * 3 + 1)
            .map(|n| ActionBody::SwitchPosition { instance_id: format!("i14-unit-{n}") })
            .collect();
        let sent = Cell::new(0usize);
        let found = listed_refused(g.state(), PlayerId::P1, &legal, |state: &GameState, action: &Action| {
            sent.set(sent.get() + 1);
            reduce(state, action)
        });
        assert_eq!(sent.get(), I14_ACTION_CAP);
        assert_eq!(found.len(), I14_ACTION_CAP, "{found:?}");
        let distinct: IndexSet<&String> = found.iter().collect();
        assert_eq!(distinct.len(), I14_ACTION_CAP, "each finding names its own action");
        let last = legal
            .iter()
            .rposition(|body| {
                let sent = serde_json::to_string(body).expect("an action is JSON");
                found.iter().any(|finding| finding.contains(&sent))
            })
            .expect("a finding names a listed action");
        assert!(
            last >= legal.len() / 2,
            "the sample reaches the back half of the list, not only its first {I14_ACTION_CAP}: last index {last}"
        );
    }

    #[test]
    fn i14_sends_the_listing_of_each_seat_as_that_seat() {
        let g = board();
        let found = create_invariant_monitor(g.state()).listed(g.state(), refuses_everything);
        assert!(
            found.iter().any(|finding| finding.starts_with("I14 listed action refused: p1 sent")),
            "{found:?}"
        );
        assert!(
            found.iter().any(|finding| finding.starts_with("I14 listed action refused: p2 sent")),
            "{found:?}"
        );
    }

    #[test]
    fn i14_branch_reports_unit_token_in_graveyard_on_accepted_branch_action() {
        let g = board();
        let found = listed_refused(g.state(), PlayerId::P1, &[ActionBody::EndTurn], |state, action| {
            let mut result = reduce(state, action);
            let token = new_instance(
                &mut result.state,
                RUSH_TOKEN,
                action.player_id,
                Zone::Graveyard { player: action.player_id },
            );
            result.state.players[action.player_id].graveyard.push(token);
            result
        });
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].starts_with("I14 branch: after "), "{}", found[0]);
        assert!(found[0].contains("(listed, not played)"), "{}", found[0]);
        assert!(found[0].contains("I11 unit token in pile:"), "{}", found[0]);
        assert!(found[0].contains("p1"), "{}", found[0]);
        assert!(found[0].contains(&format!("turn {}", g.state().turn)), "{}", found[0]);
        assert!(found[0].contains(&format!("seed {}", g.state().seed)), "{}", found[0]);
    }

    #[test]
    fn i14_branch_reports_orphaned_work_on_accepted_branch_action() {
        let g = board();
        let found = listed_refused(g.state(), PlayerId::P1, &[ActionBody::EndTurn], |state, action| {
            let mut result = reduce(state, action);
            result.state.work.push(WorkItem {
                id: "w-planted".to_string(),
                seq: 0,
                owner: action.player_id,
                resume: Resume {
                    def_id: "core-051".to_string(),
                    hook: "resume".to_string(),
                    step: "orphaned".to_string(),
                    radiant: false,
                    instance_id: None,
                    data: indexmap::IndexMap::new(),
                },
            });
            result
        });
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].starts_with("I14 branch: after "), "{}", found[0]);
        assert!(found[0].contains("(listed, not played)"), "{}", found[0]);
        assert!(found[0].contains("I7 orphaned work:"), "{}", found[0]);
        assert!(found[0].contains("p1"), "{}", found[0]);
        assert!(found[0].contains(&format!("turn {}", g.state().turn)), "{}", found[0]);
        assert!(found[0].contains(&format!("seed {}", g.state().seed)), "{}", found[0]);
    }
}

/// R127, R436: a Cry run out of a graveyard runs with no card (`self` null), so a Call to Chaos's `chaosRolled` names
/// an empty `instanceId`: no card, so I6 reads nothing hidden (fuzz seed 7232). Core #95 fused into Mr Vanilla stands in for every edition.
mod r127_r436_a_call_to_chaos_cry_run_out_of_a_graveyard {
    use super::*;

    const REWIND: &str = "classic-054";
    const CALL_TO_CHAOS: &str = "core-095";

    #[test]
    fn r127_r436_i6_reads_the_empty_id_of_a_chaos_roll_with_no_card_as_no_card() {
        let mut g = scenario(json!({
            "p1": { "mana": 10, "hand": [REWIND], "library": [VANILLA, VANILLA, VANILLA] },
            "p2": { "hand": [SPECIESIST], "library": [VANILLA, VANILLA, VANILLA] },
        }));
        let fused = craft_fused(&mut g, PlayerId::P1, &[VANILLA, CALL_TO_CHAOS]);
        let state = g.state_mut();
        state.players.p1.hand.retain(|card| card.id != fused.id);
        let mut buried = fused.clone();
        buried.zone = Zone::Graveyard { player: PlayerId::P1 };
        state.players.p1.graveyard.push(buried);
        g.play(REWIND, json!({ "targets": [{ "pick": "instance", "instanceId": fused.id }] }));
        assert!(
            g.last_events().iter().any(|event| matches!(
                event,
                GameEvent::ChaosRolled { instance_id, def_id, .. }
                    if instance_id.is_empty() && *def_id == fused.def_id
            )),
            "the Cry rolled with no card: {:?}",
            g.last_events()
        );
        assert_eq!(create_invariant_monitor(g.state()).hidden(g.state()), no_violations());
    }
}

/// R1122, R2285002: Traitorous Blood re-aims an attack at a Unit beside the attacker, so a Classic Golem transforms the re-aimed Unit; a Golem
/// that kills what took its place killed its defender (R42) and may attack again: I4 reads it as readied (#1645, R424).
mod r1122_r2285002_a_redirected_classic_golem_that_kills_its_new_defender {
    use super::*;

    const GOLEM: &str = "classicplus-073-1";
    const TRAITOROUS_BLOOD: &str = "meditative-064";
    const MENACE: &str = "core-019";

    fn board(seed: &str) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": {
                "field": [{ "def": GOLEM, "lane": 2 }, { "def": VANILLA, "lane": 3 }],
                "library": [VANILLA, VANILLA],
            },
            "p2": {
                "field": [{ "def": MENACE, "lane": 2 }],
                "backrow": [{ "def": TRAITOROUS_BLOOD, "faceDown": true }],
                "library": [VANILLA, VANILLA],
            },
        }))
    }

    fn killed_and_survived(g: &Scenario, golem: &str, ally: &str) -> Option<String> {
        let made = g.last_events().iter().find_map(|event| match event {
            GameEvent::Transformed { instance_id, new_instance_id, .. } if *instance_id == ally => {
                Some(new_instance_id.clone())
            }
            _ => None,
        })?;
        let killed = g.last_events().iter().any(|event| {
            matches!(event, GameEvent::Destroyed { instance_id, killer_id: Some(killer), .. }
                if *instance_id == made && *killer == golem)
        });
        let alive = g.unit(PlayerId::P1, 2).is_some_and(|unit| unit.id == golem);
        (killed && alive).then_some(made)
    }

    #[test]
    fn r1122_r2285002_i4_reads_a_golem_that_killed_the_unit_its_redirected_attack_was_transformed_into_as_readied()
     {
        let seed = seed_where("redirected-golem", |seed| {
            let mut g = board(seed);
            let golem = g.unit(PlayerId::P1, 2).expect("p1's Golem").id;
            let ally = g.unit(PlayerId::P1, 3).expect("p1's Vanilla").id;
            let menace = g.unit(PlayerId::P2, 2).expect("p2's Menace").id;
            g.attack(golem.as_str(), menace.as_str());
            killed_and_survived(&g, &golem, &ally).is_some()
        });
        let mut g = board(&seed);
        let golem = g.unit(PlayerId::P1, 2).expect("p1's Golem").id;
        let ally = g.unit(PlayerId::P1, 3).expect("p1's Vanilla").id;
        let menace = g.unit(PlayerId::P2, 2).expect("p2's Menace").id;
        let mut monitor = create_invariant_monitor(g.state());
        g.attack(golem.as_str(), menace.as_str());
        assert!(
            g.last_events().iter().any(|event| matches!(
                event,
                GameEvent::Redirected { what: RedirectWhat::Attack, from_id, to_id, .. }
                    if *from_id == menace && *to_id == ally
            )),
            "the trap re-aimed the attack at the Golem's neighbor: {:?}",
            g.last_events()
        );
        assert!(killed_and_survived(&g, &golem, &ally).is_some());
        assert!(!g.card(golem.as_str()).exertion.attacked, "R2285002: it may attack again");
        assert_eq!(monitor.after(g.last_events(), g.state()), no_violations());
    }
}

mod r1200_i8_an_activation_left_with_no_pick_while_a_mayor_acts {
    use super::*;

    const FUSION_LAB: &str = "classicplus-031"; // Fusion Lab: Activate, choose a card in your hand
    const MAYOR: &str = "meditative-086"; // Mayor Medinamogger: all targets are chosen at random

    /// Fuzz seed 2870's board: p1's Fusion Lab with nothing in hand while p2's Mayor acts.
    fn board() -> (Scenario, CardInstance) {
        let g = scenario(json!({
            "p1": { "hand": [], "backrow": [FUSION_LAB], "library": [VANILLA, VANILLA] },
            "p2": { "hand": [VANILLA], "field": [MAYOR], "library": [VANILLA, VANILLA] },
        }));
        let lab = g.card(FUSION_LAB).clone();
        (g, lab)
    }

    fn fuse(lab: &CardInstance) -> ActionBody {
        ActionBody::Activate {
            instance_id: lab.id.clone(),
            ability: Some("fuse".to_string()),
            targets: None,
            modes: None,
            tributes: None,
        }
    }

    #[test]
    fn r1200_i8_is_clean_on_an_activation_the_list_spells_with_no_targets() {
        let (g, lab) = board();
        let legal = legal_actions(g.state(), PlayerId::P1);
        assert!(legal.contains(&fuse(&lab)), "{legal:?}");
        assert_eq!(unlisted_accepted(g.state(), PlayerId::P1, &legal), no_violations());
    }

    #[test]
    fn r1200_i8_still_fires_on_that_activation_and_its_alias_when_the_list_leaves_it_out() {
        let (g, lab) = board();
        let legal: Vec<ActionBody> =
            legal_actions(g.state(), PlayerId::P1).into_iter().filter(|body| *body != fuse(&lab)).collect();
        let found = unlisted_accepted(g.state(), PlayerId::P1, &legal);
        assert_eq!(found.len(), 2, "{found:?}");
        for message in &found {
            assert!(message.starts_with("I8 unlisted activation accepted"), "{message}");
            assert!(message.contains(&lab.id), "{message}");
        }
    }
}

/// R1829000: a card a Stack pile uncovers entered the field that turn though no event says so (R212). The monitor reads the
/// uncovering off the piles and takes `summonedTurn`'s word only where an uncovering inside the one action was possible:
/// a fusion's kept card keeps its turn (R77, R1086), and a card in a zone a play was announced into may have been covered and uncovered inside it.
mod r1829000_a_card_uncovered_beneath_a_stack {
    use super::*;

    const FIENDER: &str = "core-092"; // Felinor Fiender: Stack

    fn covered_on_an_earlier_turn() -> (Scenario, InvariantMonitor, CardInstance, CardInstance, i32) {
        let mut g = scenario(json!({
            "p1": { "hand": [VANILLA, FIENDER, HIT_JOB], "library": [VANILLA, VANILLA] },
            "p2": { "hand": [VANILLA], "library": [VANILLA, VANILLA] },
        }));
        let mut monitor = create_invariant_monitor(g.state());
        let played_on = g.state().turn;
        g.play(VANILLA, json!({ "zone": 1 }));
        assert_eq!(monitor.after(g.last_events(), g.state()), no_violations());
        let vanilla = g.unit_at(PlayerId::P1, 1);
        g.play(FIENDER, json!({ "zone": 1 }));
        assert_eq!(monitor.after(g.last_events(), g.state()), no_violations());
        let fiender = g.unit_at(PlayerId::P1, 1);
        assert_eq!(fiender.def_id, FIENDER);
        for _ in 0..2 {
            g.end_turn();
            assert_eq!(monitor.after(g.last_events(), g.state()), no_violations());
        }
        (g, monitor, vanilla, fiender, played_on)
    }

    fn entry_mismatches(found: &[String]) -> Vec<&String> {
        found.iter().filter(|message| message.starts_with("I4 entry mismatch")).collect()
    }

    #[test]
    fn r1829000_i4_stays_clean_as_a_unit_uncovered_on_a_later_turn_enters_again() {
        let (mut g, mut monitor, vanilla, fiender, _) = covered_on_an_earlier_turn();

        g.play(HIT_JOB, json!({ "targets": [{ "pick": "instance", "instanceId": fiender.id }] }));

        assert_eq!(g.unit_at(PlayerId::P1, 1).id, vanilla.id);
        assert_eq!(monitor.after(g.last_events(), g.state()), no_violations());
    }

    #[test]
    fn r1829000_i4_fires_on_an_uncovered_unit_left_with_the_turn_it_was_played() {
        let (mut g, mut monitor, vanilla, fiender, played_on) = covered_on_an_earlier_turn();
        g.play(HIT_JOB, json!({ "targets": [{ "pick": "instance", "instanceId": fiender.id }] }));
        find_instance_mut(g.state_mut(), &vanilla.id).expect("the Vanilla").summoned_turn = Some(played_on);

        let found = monitor.after(g.last_events(), g.state());

        let mismatches = entry_mismatches(&found);
        assert_eq!(mismatches.len(), 1, "{found:?}");
        assert!(mismatches[0].contains(&vanilla.id), "{found:?}");
    }

    /// R1086: an Equip card whose play paused atop its host fuses into it later; the host keeps its arrival turn.
    #[test]
    fn r1829000_r1086_i4_stays_clean_as_the_card_a_fusion_keeps_acts_again_with_its_own_turn() {
        let (mut g, mut monitor, vanilla, fiender, played_on) = covered_on_an_earlier_turn();
        let mut gone = fiender.clone();
        jackioh_engine::zones::cease_to_exist(g.state_mut(), &mut gone);
        find_instance_mut(g.state_mut(), &vanilla.id).expect("the Vanilla").summoned_turn = Some(played_on);
        let fused = event(json!({
            "type": "fused", "instanceIds": [fiender.id, vanilla.id], "resultInstanceId": vanilla.id,
            "defId": vanilla.def_id,
        }));

        assert_eq!(monitor.after(&[fused], g.state()), no_violations());
    }

    #[test]
    fn r1829000_i4_takes_the_turn_of_a_unit_a_play_may_have_covered_and_uncovered_inside_one_action() {
        let (mut g, monitor, _, fiender, _) = covered_on_an_earlier_turn();
        let now = g.state().turn;
        find_instance_mut(g.state_mut(), &fiender.id).expect("the Fiender").summoned_turn = Some(now);
        let announced = |lane: i32| {
            event(json!({
                "type": "cardAnnounced", "player": "p1", "instanceId": "a-stack-card", "defId": FIENDER,
                "cardType": "Unit", "costPaid": 2, "targets": [], "row": "units", "lane": lane,
            }))
        };

        assert_eq!(monitor.clone().after(&[announced(1)], g.state()), no_violations());
        for events in [vec![], vec![announced(2)]] {
            let found = monitor.clone().after(&events, g.state());
            let mismatches = entry_mismatches(&found);
            assert_eq!(mismatches.len(), 1, "{found:?}");
            assert!(mismatches[0].contains(&fiender.id), "{found:?}");
        }
    }

    /// R9663035: the card above raises a Smoke, whose crumbling inside the same action uncovers it again.
    #[test]
    fn r9663035_i4_takes_the_turn_of_a_card_a_raised_smoke_covered_and_uncovered_inside_one_action() {
        let (mut g, monitor, _, fiender, _) = covered_on_an_earlier_turn();
        let now = g.state().turn;
        find_instance_mut(g.state_mut(), &fiender.id).expect("the Fiender").summoned_turn = Some(now);
        let activated = |ability: &str| {
            event(json!({
                "type": "activated", "player": "p1", "instanceId": fiender.id, "defId": FIENDER,
                "ability": ability,
            }))
        };

        let raised = activated(jackioh_engine::effects::RAISE_FROM_PILE_ABILITY);
        assert_eq!(monitor.clone().after(&[raised], g.state()), no_violations());
        let found = monitor.clone().after(&[activated("another")], g.state());
        assert_eq!(entry_mismatches(&found).len(), 1, "{found:?}");
    }

    /// R9663035 (fuzz seeds 44776 and 37979): a Smoke goes to the bottom of its pile, and what then lies on top leaves
    /// inside the same action.
    #[test]
    fn r9663035_i4_takes_the_turn_of_a_smoke_moved_down_and_uncovered_inside_one_action() {
        let (mut g, monitor, _, fiender, _) = covered_on_an_earlier_turn();
        let now = g.state().turn;
        find_instance_mut(g.state_mut(), &fiender.id).expect("the Fiender").summoned_turn = Some(now);
        let activated = |ability: &str| {
            event(json!({
                "type": "activated", "player": "p1", "instanceId": fiender.id, "defId": FIENDER,
                "ability": ability,
            }))
        };

        let moved = activated(jackioh_engine::effects::PILE_MOVE_ABILITY);
        assert_eq!(monitor.clone().after(&[moved], g.state()), no_violations());
        let found = monitor.clone().after(&[activated("another")], g.state());
        assert_eq!(entry_mismatches(&found).len(), 1, "{found:?}");
    }

    /// R14: a play announced into the zone beside the unit's, the rings then turned, may have covered and uncovered it too.
    #[test]
    fn r14_r1829000_i4_follows_a_covering_play_s_zone_around_the_ring() {
        use jackioh_engine::wire::RotationDirection;
        let (mut g, monitor, _, fiender, _) = covered_on_an_earlier_turn();
        let now = g.state().turn;
        find_instance_mut(g.state_mut(), &fiender.id).expect("the Fiender").summoned_turn = Some(now);
        let (from, direction) = [RotationDirection::Left, RotationDirection::Right]
            .into_iter()
            .flat_map(|direction| (2..=5).map(move |lane| (lane, direction)))
            .find(|(lane, direction)| {
                let to = jackioh_engine::zones::ring_neighbor(
                    jackioh_engine::zones::ZoneSlot {
                        player: PlayerId::P1,
                        row: jackioh_engine::wire::Row::Units,
                        lane: *lane,
                    },
                    *direction,
                    PlayerId::P1,
                );
                (to.player, to.lane) == (PlayerId::P1, 1)
            })
            .expect("a zone one step from lane 1");
        let played = event(json!({
            "type": "cardPlayed", "player": "p1", "instanceId": "silas", "defId": "core-052", "costPaid": 6,
        }));
        let announced = event(json!({
            "type": "cardAnnounced", "player": "p1", "instanceId": "silas", "defId": "core-052",
            "cardType": "Unit", "costPaid": 6, "targets": [], "row": "units", "lane": from,
        }));
        let rotated = event(json!({ "type": "rotated", "direction": direction }));

        assert_eq!(
            monitor.clone().after(&[announced.clone(), played.clone(), rotated], g.state()),
            no_violations()
        );
        let found = monitor.clone().after(&[announced, played], g.state());
        assert_eq!(entry_mismatches(&found).len(), 1, "{found:?}");
    }

    /// R3554001: the hole's pull at a turn's start moves a pile one lane with no event. A card summoned in the action,
    /// uncovered on a later turn of it and pulled on, takes that turn though in no zone an event named (fuzz seed 6708); a card no event named does not.
    #[test]
    fn r3554001_r1829000_i4_takes_the_turn_of_a_unit_the_action_summoned_though_a_pull_moved_its_pile() {
        let (mut g, monitor, _, fiender, _) = covered_on_an_earlier_turn();
        let summoned_on = g.state().turn;
        g.end_turn();
        let uncovered_on = g.state().turn;
        assert!(uncovered_on > summoned_on);
        find_instance_mut(g.state_mut(), &fiender.id).expect("the Fiender").summoned_turn =
            Some(uncovered_on);
        let summoned = event(json!({
            "type": "summoned", "player": "p1", "instanceId": fiender.id, "defId": FIENDER,
            "row": "units", "lane": 2,
        }));
        let turn = g.last_events().to_vec();

        let events: Vec<GameEvent> = std::iter::once(summoned).chain(turn.iter().cloned()).collect();
        let found = monitor.clone().after(&events, g.state());
        assert!(entry_mismatches(&found).is_empty(), "{found:?}");

        let found = monitor.clone().after(&turn, g.state());
        let mismatches = entry_mismatches(&found);
        assert_eq!(mismatches.len(), 1, "{found:?}");
        assert!(mismatches[0].contains(&fiender.id), "{found:?}");
    }

    /// R3554001: a card a play covered and uncovered, then the pull at the turn's start moved on, is named by the zone it
    /// stood in before (fuzz seed 6316); a play into another zone tells nothing of it.
    #[test]
    fn r3554001_r1829000_i4_takes_the_turn_of_a_unit_uncovered_before_the_pull_moved_it() {
        let (mut g, monitor, _, fiender, _) = covered_on_an_earlier_turn();
        let uncovered_on = g.state().turn;
        g.end_turn();
        let turn = g.last_events().to_vec();
        let units = &mut g.state_mut().players[PlayerId::P1].units;
        units.swap(0, 1);
        for card in units[1].iter_mut().flatten() {
            card.zone = Zone::Field { player: PlayerId::P1, row: jackioh_engine::wire::Row::Units, lane: 2 };
        }
        find_instance_mut(g.state_mut(), &fiender.id).expect("the Fiender").summoned_turn =
            Some(uncovered_on);
        let covering = |lane: i32| {
            let announced = event(json!({
                "type": "cardAnnounced", "player": "p1", "instanceId": "a-stack-card", "defId": FIENDER,
                "cardType": "Unit", "costPaid": 2, "targets": [], "row": "units", "lane": lane,
            }));
            std::iter::once(announced).chain(turn.iter().cloned()).collect::<Vec<GameEvent>>()
        };

        let found = monitor.clone().after(&covering(1), g.state());
        assert!(entry_mismatches(&found).is_empty(), "{found:?}");

        let found = monitor.clone().after(&covering(3), g.state());
        let mismatches = entry_mismatches(&found);
        assert_eq!(mismatches.len(), 1, "{found:?}");
        assert!(mismatches[0].contains(&fiender.id), "{found:?}");
    }
    /// R3554001 (fuzz seed 6316): a play into the zone the unit stood in may have uncovered it, though the hole's
    /// silent pull then moved its pile a lane on.
    #[test]
    fn r3554001_r1829000_i4_takes_the_turn_of_a_unit_a_play_uncovered_though_a_pull_moved_its_pile() {
        let (mut g, monitor, _, fiender, _) = covered_on_an_earlier_turn();
        let now = g.state().turn;
        let mut pile = std::mem::take(&mut g.state_mut().players[PlayerId::P1].units[0]);
        for card in pile.iter_mut().flatten() {
            card.zone = Zone::Field { player: PlayerId::P1, row: Row::Units, lane: 2 };
        }
        g.state_mut().players[PlayerId::P1].units[1] = pile;
        find_instance_mut(g.state_mut(), &fiender.id).expect("the Fiender").summoned_turn = Some(now);
        let announced = |lane: i32| {
            event(json!({
                "type": "cardAnnounced", "player": "p1", "instanceId": "a-stack-card", "defId": FIENDER,
                "cardType": "Unit", "costPaid": 2, "targets": [], "row": "units", "lane": lane,
            }))
        };

        assert_eq!(monitor.clone().after(&[announced(1)], g.state()), no_violations());
        for events in [vec![], vec![announced(3)]] {
            let found = monitor.clone().after(&events, g.state());
            let mismatches = entry_mismatches(&found);
            assert_eq!(mismatches.len(), 1, "{found:?}");
            assert!(mismatches[0].contains(&fiender.id), "{found:?}");
        }
    }
}

/// R1869002, B5 E35: Stinkyscape #94 attacks again after each Unit its attack destroys (`mayAttackAgain`), so I2
/// counts a kill credit beside its one attack, and I1 and I4 read the sickness the kill lifted as readied. Only an
/// attacker whose text answers its attacks (`afterAttack`) earns one.
mod r1869002_i2_a_kill_credit {
    use super::*;

    const TMACK_TRAV: &str = "stinkyscape-094";
    const WASP: &str = "stinkyscape-091";
    const MR_TOKEN: &str = "core-015";

    fn attack(attacker: &str, target: &str) -> ActionBody {
        ActionBody::Attack { attacker_id: attacker.to_string(), target_id: target.to_string() }
    }

    #[test]
    fn r1869002_a_tmack_trav_played_this_turn_kills_and_attacks_a_unit_again_with_no_violation() {
        let mut g = scenario(json!({
            "p1": { "hand": [TMACK_TRAV, VANILLA] },
            "p2": { "field": [{ "def": VANILLA, "lane": 1 }, { "def": VANILLA, "lane": 2 }], "hand": [VANILLA] },
        }));
        let prey = g.unit_at(PlayerId::P2, 1).id;
        let next = g.unit_at(PlayerId::P2, 2).id;
        // The setup's cards enter as the shadow begins (p2's, so no sickness is read on p1's turn).
        let turn = g.state().turn;
        for id in [&prey, &next] {
            find_instance_mut(g.state_mut(), id).expect("p2's Vanilla").summoned_turn = Some(turn);
        }
        let mut monitor = create_invariant_monitor(g.state());
        monitor.enter(&prey);
        monitor.enter(&next);
        g.play(TMACK_TRAV, json!({ "zone": 1 }));
        assert_eq!(monitor.after(g.last_events(), g.state()), no_violations());
        let tmack = g.unit_at(PlayerId::P1, 1).id;

        let first = attack(&tmack, &prey);
        assert_eq!(monitor.before(g.state(), PlayerId::P1, &first), no_violations());
        g.attack(tmack.as_str(), prey.as_str());
        assert_eq!(monitor.after(g.last_events(), g.state()), no_violations());
        // R2521002: the kill keeps its summoning sickness, so Rush lets it attack again a Unit only.
        assert_eq!(g.card(tmack.as_str()).summoned_turn, Some(turn));

        let second = attack(&tmack, &next);
        assert_eq!(monitor.before(g.state(), PlayerId::P1, &second), no_violations());
        g.attack(tmack.as_str(), next.as_str());
        assert_eq!(monitor.after(g.last_events(), g.state()), no_violations());

        assert_eq!(monitor.before(g.state(), PlayerId::P1, &ActionBody::EndTurn), no_violations());
        g.end_turn();
        assert_eq!(monitor.after(g.last_events(), g.state()), no_violations());
    }

    /// R3139004: Core #89 is readied by an attack on a Unit it survives, so its repeats are no extra attack to I2.
    #[test]
    fn r3139004_a_corpse_eater_attacks_the_units_it_survives_again_with_no_violation() {
        under_the_eater_that_attacks_again(eater_attacks_three_times);
    }

    fn eater_attacks_three_times() {
        const EATER: &str = "core-089";
        const FENDER: &str = "core-001"; // Big D-fender: hits back for nothing and survives the 2 attack
        let mut g = scenario(json!({
            "p1": { "field": [{ "def": EATER, "lane": 1 }], "hand": [VANILLA] },
            "p2": { "field": [{ "def": FENDER, "lane": 1 }, { "def": FENDER, "lane": 2 }], "hand": [VANILLA] },
        }));
        let eater = g.unit_at(PlayerId::P1, 1).id;
        let first = g.unit_at(PlayerId::P2, 1).id;
        let second = g.unit_at(PlayerId::P2, 2).id;
        let turn = g.state().turn;
        for id in [&eater, &first, &second] {
            find_instance_mut(g.state_mut(), id).expect("a Fender or the Eater").summoned_turn = Some(turn);
        }
        let mut monitor = create_invariant_monitor(g.state());
        monitor.enter(&eater);
        monitor.enter(&first);
        monitor.enter(&second);

        for target in [&first, &second, &first] {
            let declared = attack(&eater, target);
            assert_eq!(monitor.before(g.state(), PlayerId::P1, &declared), no_violations());
            g.attack(eater.as_str(), target.as_str());
            assert_eq!(monitor.after(g.last_events(), g.state()), no_violations(), "attack on {target}");
        }
        assert!(!g.card(eater.as_str()).exertion.attacked);
    }

    #[test]
    fn r9659000_r1869002_r636_a_windfury_tmack_travs_kills_give_it_one_more_attack_each() {
        let mut g = scenario(json!({
            "p1": { "field": [{ "def": TMACK_TRAV, "lane": 1 }] },
            "p2": { "field": [{ "def": VANILLA, "lane": 1 }, { "def": VANILLA, "lane": 2 }] },
        }));
        let tmack = g.unit_at(PlayerId::P1, 1);
        let first = g.unit_at(PlayerId::P2, 1);
        let second = g.unit_at(PlayerId::P2, 2);
        find_instance_mut(g.state_mut(), &tmack.id).expect("Tmack Trav").granted_keywords =
            vec![json_as::<Keyword>(json!({ "kind": "Windfury" }))];
        let mut monitor = create_invariant_monitor(g.state());
        // Read between actions, as the fuzz does, for Windfury (R636).
        monitor.before(g.state(), PlayerId::P1, &ActionBody::EndTurn);
        let declared = |target: &str| {
            event(
                json!({ "type": "attackDeclared", "attackerId": tmack.id, "targetId": target, "forced": false }),
            )
        };
        let killed = |prey: &CardInstance| {
            event(json!({
                "type": "destroyed", "instanceId": prey.id, "defId": prey.def_id, "owner": "p2",
                "controller": "p2", "attack": 4, "maxHealth": 4, "killerId": tmack.id,
            }))
        };
        let events = vec![
            declared("hero-p2"),
            declared(&first.id),
            killed(&first),
            declared(&second.id),
            killed(&second),
            declared("hero-p2"),
        ];
        assert_eq!(monitor.after(&events, g.state()), no_violations());
        let found = monitor.after(&[declared("hero-p2")], g.state());
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].contains("I2 extra attack: ") && found[0].contains("attack number 5"),
            "{}",
            found[0]
        );
    }

    /// R3543003, #3800 (fuzz seeds 8022, 7429): a Frenzy kill is answered by the Frenzy its attacker began the action with, though
    /// the state left shows none (keywords reset, R78). One more attack is no extra one; a third, with no second kill, is.
    #[test]
    fn r3543003_a_frenzy_kill_inside_the_action_frees_the_attacker_though_it_leaves_without_frenzy() {
        let mut g = scenario(json!({
            "p1": { "field": [{ "def": VANILLA, "lane": 1 }] },
            "p2": { "field": [{ "def": VANILLA, "lane": 1 }] },
        }));
        let attacker = g.unit_at(PlayerId::P1, 1);
        let prey = g.unit_at(PlayerId::P2, 1);
        find_instance_mut(g.state_mut(), &attacker.id).expect("the Vanilla").granted_keywords =
            vec![json_as::<Keyword>(json!({ "kind": "Frenzy" }))];
        let mut monitor = create_invariant_monitor(g.state());
        monitor.before(g.state(), PlayerId::P1, &ActionBody::EndTurn);
        find_instance_mut(g.state_mut(), &attacker.id).expect("the Vanilla").granted_keywords.clear();
        let declared = |target: &str| {
            event(
                json!({ "type": "attackDeclared", "attackerId": attacker.id, "targetId": target, "forced": false }),
            )
        };
        let killed = event(json!({
            "type": "destroyed", "instanceId": prey.id, "defId": prey.def_id, "owner": "p2",
            "controller": "p2", "attack": 1, "maxHealth": 1, "killerId": attacker.id,
        }));
        let events = vec![declared(&prey.id), killed, declared("hero-p2")];
        assert_eq!(monitor.after(&events, g.state()), no_violations());
        let found = monitor.after(&[declared("hero-p2")], g.state());
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].contains("I2 extra attack: ") && found[0].contains("attack number 3"),
            "{}",
            found[0]
        );
    }

    /// R3543003 (#5865, fuzz seed 14666): a traceless token's kill is answered by Frenzy printed on either
    /// face (Classic Golem's); Swarm Golem, printing none, made an extra attack.
    #[test]
    fn r3543003_a_traceless_token_s_kill_is_answered_by_printed_frenzy_and_by_nothing_else() {
        const CLASSIC_GOLEM: &str = "classicplus-073-1";
        const SWARM_GOLEM: &str = "stinkyscapeplus-142-2";
        for (token, frees) in [(CLASSIC_GOLEM, true), (SWARM_GOLEM, false)] {
            let g = scenario(json!({ "p1": { "field": [{ "def": VANILLA, "lane": 1 }] } }));
            let prey = g.unit_at(PlayerId::P1, 1);
            let mut monitor = create_invariant_monitor(g.state());
            let gone = "c-gone";
            let declared = |target: &str| {
                event(
                    json!({ "type": "attackDeclared", "attackerId": gone, "targetId": target, "forced": false }),
                )
            };
            let summoned = event(json!({
                "type": "summoned", "player": "p2", "instanceId": gone, "defId": token, "row": "units", "lane": 4,
            }));
            let killed = event(json!({
                "type": "destroyed", "instanceId": prey.id, "defId": prey.def_id, "owner": "p1",
                "controller": "p1", "attack": 1, "maxHealth": 1, "killerId": gone,
            }));
            let events = [summoned, declared(&prey.id), killed, declared("hero-p1")];
            let found = monitor.after(&events, g.state());
            if frees {
                assert_eq!(found, no_violations(), "{token}");
            } else {
                assert_eq!(found.len(), 1, "{token}: {found:?}");
                assert!(
                    found[0].contains("I2 extra attack: ") && found[0].contains(gone),
                    "{token}: {}",
                    found[0]
                );
            }
        }
    }

    #[test]
    fn r636_a_windfury_a_fuse_brings_allows_two_attacks_in_the_action_that_fused_it() {
        let mut g = scenario(json!({ "p1": { "field": [{ "def": VANILLA, "lane": 1 }] } }));
        let unit = g.unit_at(PlayerId::P1, 1).id;
        let mut monitor = create_invariant_monitor(g.state());
        find_instance_mut(g.state_mut(), &unit).expect("the Vanilla").granted_keywords =
            vec![json_as::<Keyword>(json!({ "kind": "Windfury" }))];
        let declared = || {
            event(
                json!({ "type": "attackDeclared", "attackerId": unit, "targetId": "hero-p2", "forced": false }),
            )
        };
        let fused = event(json!({
            "type": "fused", "instanceIds": ["c-gone", unit], "resultInstanceId": unit, "defId": VANILLA,
        }));
        assert_eq!(monitor.after(&[fused, declared(), declared()], g.state()), no_violations());
    }

    /// R636: a fusion drawing its keywords as it fuses (M #65's Aura) and gone by the action's end took them with its memory.
    #[test]
    fn r636_a_keyword_drawing_fusion_gone_by_the_action_s_end_may_have_attacked_twice() {
        const KEYMASTER_KEENUS: &str = "meditative-065";
        let mut g = scenario(json!({ "p1": { "field": [{ "def": VANILLA, "lane": 1 }] } }));
        let mut monitor = create_invariant_monitor(g.state());
        let fused = craft_fused(&mut g, PlayerId::P1, &[KEYMASTER_KEENUS, VANILLA]);
        let declared = || {
            event(
                json!({ "type": "attackDeclared", "attackerId": fused.id, "targetId": "hero-p2", "forced": false }),
            )
        };
        let fuse = event(json!({
            "type": "fused", "instanceIds": ["c-gone", fused.id], "resultInstanceId": fused.id, "defId": fused.def_id,
        }));
        let events = [fuse, declared(), declared()];
        record_allowances(g.state(), &events, &[2, 2]);
        assert_eq!(monitor.after(&events, g.state()), no_violations());
    }

    /// R636: a token drawing its keywords on arrival that ceased to exist later in the action took them with it.
    #[test]
    fn r636_a_keyword_drawing_token_gone_by_the_action_s_end_may_have_attacked_twice() {
        const DRONE_CORVETTE: &str = "stinkyscape-t-drone-corvette";
        let g = scenario(json!({ "p1": { "field": [{ "def": VANILLA, "lane": 1 }] } }));
        let mut monitor = create_invariant_monitor(g.state());
        let gone = "c-gone";
        let declared = || {
            event(
                json!({ "type": "attackDeclared", "attackerId": gone, "targetId": "hero-p1", "forced": false }),
            )
        };
        let summoned = event(json!({
            "type": "summoned", "player": "p2", "instanceId": gone, "defId": DRONE_CORVETTE, "row": "units", "lane": 4,
        }));
        let events = [summoned, declared(), declared()];
        record_allowances(g.state(), &events, &[2, 2]);
        assert_eq!(monitor.after(&events, g.state()), no_violations());
    }

    /// R636, R781004, R78: a token drawing its keywords on arrival and summoned again in the action, through Reborn, holds the later draw; two
    /// attacks before it died are legal, while its new stint, whose draw holds no Windfury, still declares one (fuzz seed 7089).
    #[test]
    fn r636_a_keyword_drawing_token_reborn_inside_the_action_may_have_attacked_twice_before_it_died() {
        const DRONE_CORVETTE: &str = "stinkyscape-t-drone-corvette";
        let mut g = scenario(json!({ "p1": { "field": [{ "def": DRONE_CORVETTE, "lane": 1 }] } }));
        let corvette = g.unit_at(PlayerId::P1, 1).id;
        let turn = g.state().turn;
        let card = find_instance_mut(g.state_mut(), &corvette).expect("the Corvette");
        card.summoned_turn = Some(turn);
        let reborn = find_instance(g.state(), &corvette).expect("the Corvette");
        assert!(
            !keywords_of(g.state(), reborn).iter().any(|k| k.kind() == KeywordKind::Windfury),
            "setup: the reborn Corvette's draw holds no Windfury"
        );
        let mut monitor = create_invariant_monitor(g.state());
        let declared = || {
            event(
                json!({ "type": "attackDeclared", "attackerId": corvette, "targetId": "hero-p2", "forced": false }),
            )
        };
        let summoned = |via: Option<&str>| {
            let mut body = json!({
                "type": "summoned", "player": "p1", "instanceId": corvette, "defId": DRONE_CORVETTE, "row": "units", "lane": 1,
            });
            if let Some(via) = via {
                body["via"] = json!(via);
            }
            event(body)
        };
        let destroyed = event(json!({
            "type": "destroyed", "instanceId": corvette, "defId": DRONE_CORVETTE, "owner": "p1", "controller": "p1",
            "attack": 8, "maxHealth": 8,
        }));
        let events = [summoned(None), declared(), declared(), destroyed, summoned(Some("Reborn"))];
        record_allowances(g.state(), &events, &[2, 2]);
        assert_eq!(monitor.after(&events, g.state()), no_violations());
        let found = monitor.after(&[declared(), declared()], g.state());
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].contains("I2 extra attack: ") && found[0].contains("attack number 2"),
            "{}",
            found[0]
        );
    }

    /// R636: the Corvette's two attacks, death and Reborn's return in one autopilot action (fuzz seed 7089): `p1` holds `def` in lane 1 as the returned body, judged with `allowed`.
    fn reborn_after_two_attacks(def: &str, allowed: i32) -> Vec<String> {
        let mut g = scenario(json!({ "p1": { "field": [{ "def": def, "lane": 1 }] } }));
        let back = g.unit_at(PlayerId::P1, 1).id;
        let turn = g.state().turn;
        find_instance_mut(g.state_mut(), &back).expect("the returned body").summoned_turn = Some(turn);
        let mut monitor = create_invariant_monitor(g.state());
        let summoned = |via: Option<&str>| {
            event(json!({
                "type": "summoned", "player": "p1", "instanceId": back, "defId": def, "row": "units", "lane": 1,
                "via": via,
            }))
        };
        let declared = || {
            event(
                json!({ "type": "attackDeclared", "attackerId": back, "targetId": "hero-p2", "forced": false }),
            )
        };
        let events = [summoned(None), declared(), declared(), summoned(Some("Reborn"))];
        record_allowances(g.state(), &events, &[allowed, allowed]);
        monitor.after(&events, g.state())
    }

    #[test]
    fn r636_a_keyword_drawing_token_back_by_reborn_inside_the_action_may_have_attacked_twice() {
        const DRONE_CORVETTE: &str = "stinkyscape-t-drone-corvette";
        assert_eq!(reborn_after_two_attacks(DRONE_CORVETTE, 2), no_violations());
    }

    /// R636, R171: a unit drawing no keywords gains nothing from coming back: its first stint's second attack is still extra.
    #[test]
    fn r636_a_unit_with_no_drawn_keywords_back_by_reborn_inside_the_action_still_attacked_twice_too_many() {
        let found = reborn_after_two_attacks(VANILLA, 1);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("I2 extra attack"), "{}", found[0]);
    }

    /// R12, R636: a steal keeps a card with its drawn keywords.
    #[test]
    fn r636_r12_a_keyword_drawing_token_stolen_inside_the_action_keeps_what_it_drew() {
        const DRONE_CORVETTE: &str = "stinkyscape-t-drone-corvette";
        let g = scenario(json!({ "p1": { "field": [{ "def": VANILLA, "lane": 1 }] } }));
        let mut monitor = create_invariant_monitor(g.state());
        let gone = "c-gone";
        let declared = |target: &str| {
            event(
                json!({ "type": "attackDeclared", "attackerId": gone, "targetId": target, "forced": false }),
            )
        };
        let summoned = event(json!({
            "type": "summoned", "player": "p1", "instanceId": gone, "defId": DRONE_CORVETTE, "row": "units", "lane": 3,
        }));
        let stolen = event(json!({
            "type": "controlChanged", "instanceId": gone, "controller": "p2", "row": "units", "lane": 2, "how": "steal",
        }));
        let events = [
            summoned,
            declared("hero-p2"),
            declared("hero-p2"),
            stolen,
            declared("hero-p1"),
            declared("hero-p1"),
        ];
        record_allowances(g.state(), &events, &[2, 2, 2, 2]);
        assert_eq!(monitor.after(&events, g.state()), no_violations());
    }

    #[test]
    fn r1869002_a_unit_whose_text_answers_no_attack_earns_no_kill_credit() {
        let g = scenario(json!({
            "p1": { "field": [{ "def": VANILLA, "lane": 1 }] },
            "p2": { "field": [{ "def": VANILLA, "lane": 1 }] },
        }));
        let unit = g.unit_at(PlayerId::P1, 1);
        let prey = g.unit_at(PlayerId::P2, 1);
        let mut monitor = create_invariant_monitor(g.state());
        let declared =
            json!({ "type": "attackDeclared", "attackerId": unit.id, "targetId": prey.id, "forced": false });
        let events = vec![
            event(declared.clone()),
            event(json!({
                "type": "destroyed", "instanceId": prey.id, "defId": prey.def_id, "owner": "p2",
                "controller": "p2", "attack": 4, "maxHealth": 4, "killerId": unit.id,
            })),
            event(declared),
        ];
        let found = monitor.after(&events, g.state());
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("I2 extra attack"), "{}", found[0]);
    }

    #[test]
    fn r1869002_a_kill_an_ambush_s_prompt_delayed_still_credits_the_attack_it_paused() {
        // A question in the combat pauses it and the kill lands in the answer's action: the attack still open is the one resolving, so the kill frees Tmack Trav.
        let g = scenario(json!({
            "p1": { "field": [{ "def": TMACK_TRAV, "lane": 1 }] },
            "p2": { "field": [{ "def": VANILLA, "lane": 1 }] },
        }));
        let tmack = g.unit_at(PlayerId::P1, 1);
        let prey = g.unit_at(PlayerId::P2, 1);
        let mut monitor = create_invariant_monitor(g.state());
        monitor.before(g.state(), PlayerId::P1, &ActionBody::EndTurn);
        let mut paused = g.state().clone();
        paused.pending = Some(json_as(json!({
            "id": "q1", "playerId": "p1", "kind": "discover", "prompt": "Discover", "options": [],
            "min": 1, "max": 1,
            "resume": { "defId": "stinkyscape-022", "hook": "trap", "step": "discover", "radiant": false, "data": {} },
        })));
        let declared = event(
            json!({ "type": "attackDeclared", "attackerId": tmack.id, "targetId": prey.id, "forced": false }),
        );
        assert_eq!(monitor.after(&[declared], &paused), no_violations());
        let killed = event(json!({
            "type": "destroyed", "instanceId": prey.id, "defId": prey.def_id, "owner": "p2",
            "controller": "p2", "attack": 4, "maxHealth": 4, "killerId": tmack.id,
        }));
        assert_eq!(monitor.after(&[killed], g.state()), no_violations());
        let again = json!({ "type": "attackDeclared", "attackerId": tmack.id, "targetId": "hero-p2", "forced": false });
        assert_eq!(monitor.after(&[event(again)], g.state()), no_violations());
    }

    /// A kill whose victim's Death steals the attacker (Core #86) gives it a new stint before `afterAttack` frees it: the lifted sickness is the credit's.
    #[test]
    fn r1869002_r12_a_kill_credit_unsettled_across_a_steal_reads_as_readied() {
        let mut g = scenario(json!({
            "p1": { "field": [{ "def": TMACK_TRAV, "lane": 1 }] },
            "p2": { "field": [{ "def": VANILLA, "lane": 1 }] },
        }));
        let tmack = g.unit_at(PlayerId::P1, 1);
        let prey = g.unit_at(PlayerId::P2, 1);
        let mut monitor = create_invariant_monitor(g.state());
        monitor.before(g.state(), PlayerId::P1, &ActionBody::EndTurn);
        find_instance_mut(g.state_mut(), &tmack.id).expect("Tmack Trav").summoned_turn = None;
        let mut paused = g.state().clone();
        paused.pending = Some(json_as(json!({
            "id": "q1", "playerId": "p1", "kind": "mode", "prompt": "Choose", "options": [],
            "min": 1, "max": 1,
            "resume": { "defId": "core-086", "hook": "death", "step": "steal", "radiant": false, "data": {} },
        })));
        let events = [
            event(
                json!({ "type": "attackDeclared", "attackerId": tmack.id, "targetId": prey.id, "forced": false }),
            ),
            event(json!({
                "type": "destroyed", "instanceId": prey.id, "defId": prey.def_id, "owner": "p2",
                "controller": "p2", "attack": 4, "maxHealth": 4, "killerId": tmack.id,
            })),
            event(json!({
                "type": "controlChanged", "instanceId": tmack.id, "controller": "p1", "row": "units", "lane": 1,
                "how": "steal",
            })),
        ];
        let found = monitor.after(&events, &paused);
        assert!(!found.iter().any(|message| message.starts_with("I4 entry mismatch")), "{found:?}");
    }

    #[test]
    fn r1869002_a_kill_that_left_its_attack_spent_readied_nothing_and_its_credit_is_taken_back() {
        let mut g = scenario(json!({
            "p1": { "field": [{ "def": WASP, "lane": 1 }], "hand": [VANILLA] },
            "p2": { "field": [{ "def": MR_TOKEN, "lane": 1 }], "hand": [VANILLA] },
        }));
        let wasp = g.unit_at(PlayerId::P1, 1).id;
        let prey = g.unit_at(PlayerId::P2, 1).id;
        let mut monitor = create_invariant_monitor(g.state());
        g.attack(wasp.as_str(), prey.as_str());
        assert_eq!(monitor.after(g.last_events(), g.state()), no_violations());
        assert!(g.card(wasp.as_str()).exertion.attacked);

        let again =
            json!({ "type": "attackDeclared", "attackerId": wasp, "targetId": "hero-p2", "forced": false });
        let found = monitor.after(&[event(again)], g.state());
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("I2 extra attack"), "{}", found[0]);
    }
}

/// R678: a Glitch's boards outcome places cards with no `summoned`, so the `glitched` event is every card's entry.
mod r678_a_glitch_s_boards_are_entered {
    use super::*;

    #[test]
    fn r678_i3_reads_the_cards_a_glitch_s_boards_placed_as_entered() {
        let mut g = scenario(json!({ "p1": { "hand": [VANILLA] }, "p2": { "hand": [VANILLA] } }));
        let monitor = create_invariant_monitor(g.state());
        let turn = g.state().turn;
        let placed = {
            let state = g.state_mut();
            let mut card =
                new_instance(&mut *state, VANILLA, PlayerId::P1, Zone::Resolving { player: PlayerId::P1 });
            let slot = jackioh_engine::zones::ZoneSlot {
                player: PlayerId::P1,
                row: jackioh_engine::wire::Row::Units,
                lane: 1,
            };
            assert!(jackioh_engine::zones::place_on_field(state, &mut card, slot, Default::default()));
            find_instance_mut(state, &card.id).expect("the placed card").summoned_turn = Some(turn);
            card.id
        };
        let glitched = event(json!({ "type": "glitched", "player": "p2", "outcome": "boards" }));
        let silent = |found: &[String]| {
            found
                .iter()
                .filter(|message| message.starts_with("I3 silent arrival") && message.contains(&placed))
                .count()
        };

        let mut boards = monitor.clone();
        let mut found = boards.after(&[glitched], g.state());
        found.extend(boards.before(g.state(), PlayerId::P1, &ActionBody::EndTurn));
        assert_eq!(silent(&found), 0, "{found:?}");

        let mut none = monitor.clone();
        let mut found = none.after(&[], g.state());
        found.extend(none.before(g.state(), PlayerId::P1, &ActionBody::EndTurn));
        assert_eq!(silent(&found), 1, "{found:?}");
    }
}

/// R1279000, I10 (#2568): a prompt held for the opponent never opens while its holder is not active. The monitor reads one that does as a violation, and the three deferring cards and a controller's own off-turn prompt as clean.
mod r1279000_opponent_held_prompt_off_turn {
    use super::*;

    const PICKLE: &str = "classic-008";
    const INCOME_TAX: &str = "classic-009";
    const IN_TOO_DEEP: &str = "classic-090";
    const PALANTIR: &str = "classic-004";
    const FIXTURE_ASKER: &str = "i10-asks-the-opponent";

    const CURSE: &str = "classic-001";
    const STOCKPILE: &str = "core-005";
    const BOOK_OF_KNOWLEDGE: &str = "classic-024";
    const TIMMY: &str = "core-011";
    const FELINORS: &str = "core-012";
    const MENACE: &str = "core-019";
    const SEVEN: &str = "core-025";

    /// Spells needing no board: §2.5 never ends a turn on its own.
    const SPARE_HAND: [&str; 3] = [CURSE, STOCKPILE, TIMMY];
    const SPARE_LIBRARY: [&str; 4] = [VANILLA, VANILLA, VANILLA, VANILLA];
    const CASTER_DECK: [&str; 4] = ["core-019", "core-025", "core-012", "core-020"];
    const HOLDER_HAND: [&str; 3] = ["core-008", "core-011", "core-015"];
    const HOLDER_DECK: [&str; 4] = ["core-006", "core-035", "core-048", "core-039"];

    struct Watched {
        g: Scenario,
        monitor: InvariantMonitor,
        found: Vec<String>,
        /// Steps leaving a prompt open for the inactive player: the asking card's controller's, since an opponent-held one is a violation.
        off_turn_prompts: usize,
    }

    impl Watched {
        fn new(g: Scenario) -> Watched {
            let monitor = create_invariant_monitor(g.state());
            Watched { g, monitor, found: Vec::new(), off_turn_prompts: 0 }
        }

        fn act(&mut self, step: impl FnOnce(&mut Scenario)) {
            step(&mut self.g);
            self.found.extend(self.monitor.after(self.g.last_events(), self.g.state()));
            let state = self.g.state();
            if state.pending.as_ref().is_some_and(|pending| pending.player_id != state.active) {
                self.off_turn_prompts += 1;
            }
        }

        fn answer_all(&mut self) {
            while let Some(pending) = self.g.state().pending.clone() {
                let picks: Vec<Selection> = pending
                    .options
                    .iter()
                    .take(pending.min.max(1) as usize)
                    .map(|option| option.selection.clone())
                    .collect();
                self.act(|g| {
                    g.answer(json!(picks));
                });
            }
        }

        fn holder(&self) -> Option<PlayerId> {
            self.g.state().pending.as_ref().map(|pending| pending.player_id)
        }

        fn is_clean(&self) -> bool {
            self.found.is_empty()
        }
    }

    fn pickle_board(caster: PlayerId) -> Scenario {
        let holder = opponent_of(caster);
        let mut setup = json!({ "active": caster });
        setup[caster.as_str()] = json!({ "hand": [PICKLE, STOCKPILE], "library": CASTER_DECK });
        setup[holder.as_str()] = json!({ "hand": HOLDER_HAND, "library": HOLDER_DECK });
        scenario(setup)
    }

    /// p1's Palantir steals what p2 plays, a (1) Spell, and casts it as p1 (R831001, R7203003): p2 is active and holds what its Cry asks.
    fn palantir_board(p1: Value, p2: Value) -> Scenario {
        let mut p1 = p1;
        p1["backrow"] = json!([{ "def": PALANTIR, "faceUp": true }]);
        scenario(json!({ "active": "p2", "p1": p1, "p2": p2 }))
    }

    fn tax_board(drawer: PlayerId, radiant: bool) -> Scenario {
        let watcher = opponent_of(drawer);
        let mut setup = json!({ "active": drawer });
        setup[drawer.as_str()] = json!({ "hand": [STOCKPILE, MENACE], "library": [FELINORS, SEVEN, TIMMY] });
        setup[watcher.as_str()] = json!({
            "hand": [VANILLA],
            "backrow": [{ "def": INCOME_TAX, "faceUp": false, "radiant": radiant }],
            "library": [VANILLA, VANILLA],
        });
        scenario(setup)
    }

    fn deep_board(active: PlayerId, progress: i32) -> Scenario {
        let mut g = scenario(json!({
            "active": active,
            "p1": {
                "hand": SPARE_HAND,
                "library": SPARE_LIBRARY,
                "backrow": [IN_TOO_DEEP],
                "field": [{ "def": VANILLA, "lane": 1 }],
            },
            "p2": {
                "hand": [VANILLA, TIMMY, MENACE],
                "library": SPARE_LIBRARY,
                "field": [{ "def": TIMMY, "lane": 1 }],
            },
        }));
        let line =
            json!({ "active": ["5"], "progress": { "5": progress }, "done": [], "auras": [], "waiting": [] });
        let id = g.card(IN_TOO_DEEP).id.clone();
        find_instance_mut(g.state_mut(), &id)
            .expect("In Too Deep in the state")
            .memory
            .insert(subsystems::QUEST_MEMORY_KEY.to_string(), line);
        g
    }

    #[test]
    fn r1279000_r5710000_i10_a_fixture_card_asking_the_opponent_at_once_on_its_controller_s_turn_fails() {
        let mut g = scenario(json!({
            "p1": { "hand": [] },
            "p2": { "hand": [] },
        }));
        fixture(
            &mut g,
            FIXTURE_ASKER,
            CardType::Spell,
            Script {
                cry: Some(hook(|_ctx| {
                    vec![effects::choose_mode(json_as(json!({
                        "options": ["ok"],
                        "step": "answered",
                        "prompt": "i10: the opponent's question",
                        "by": "enemy",
                    })))]
                })),
                resume: [("answered", hook(|_ctx| vec![]))].into_iter().collect(),
                ..Script::default()
            },
            None,
        );
        let card = in_hand(&mut g, FIXTURE_ASKER, PlayerId::P1);
        let mut monitor = create_invariant_monitor(g.state());
        // Played: drawn at once (R5710000).
        let play = legal_actions(g.state(), PlayerId::P1)
            .into_iter()
            .find(|action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == card.id))
            .expect("the fixture's play");
        let drawn = reduce(g.state(), &Action::new(play, PlayerId::P1, "drawn"));
        assert_eq!(drawn.error, None);
        assert!(drawn.state.pending.is_none());
        assert_eq!(monitor.clone().after(&drawn.events, &drawn.state), Vec::<String>::new());
        holding_off_turn(|| {
            g.play(&card.id, json!({}));
        });

        let pending = must(g.state().pending.clone(), "the question");
        assert_eq!(g.state().active, PlayerId::P1);
        assert_eq!(pending.player_id, PlayerId::P2);
        let found = monitor.after(g.last_events(), g.state());
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].starts_with("I10 prompt off turn:"), "{}", found[0]);
        assert!(found[0].contains(&card.id), "names the card: {}", found[0]);
        assert!(found[0].contains(FIXTURE_ASKER), "names its definition: {}", found[0]);
        assert!(found[0].contains(&format!("on turn {}", g.state().turn)), "names the turn: {}", found[0]);
        assert!(found[0].contains("(§10.6, R1279000, R5710000)"), "cites the ruling: {}", found[0]);
    }

    fn assert_one_i10(w: &Watched, def_id: &str) {
        assert_eq!(w.found.len(), 1, "{:?}", w.found);
        assert!(w.found[0].starts_with("I10 prompt off turn:"), "{}", w.found[0]);
        assert!(w.found[0].contains(def_id), "{}", w.found[0]);
    }

    /// The monitor finds what the three cards did through v0.3.16, held open: their kept scripts ask at once.
    #[test]
    fn r1279000_i10_finds_the_three_cards_as_they_asked_at_once_through_v0_3_16() {
        jackioh_cards::register_all();
        let shipped = jackioh_cards::shipped_catalog("v0.4.0").expect("v0.4.0 is carried");
        jackioh_engine::with_shipped(Some(shipped), || {
            holding_off_turn(|| {
                let mut w = Watched::new(pickle_board(PlayerId::P1));
                w.act(|g| {
                    g.play(PICKLE, json!({}));
                });
                assert_eq!(w.holder(), Some(PlayerId::P2));
                assert_one_i10(&w, PICKLE);

                let mut w = Watched::new(palantir_board(
                    json!({ "hand": [VANILLA, MENACE], "library": [FELINORS, SEVEN, TIMMY] }),
                    json!({
                        "hand": [STOCKPILE, VANILLA],
                        "backrow": [{ "def": INCOME_TAX, "faceUp": false }],
                        "library": [VANILLA, VANILLA],
                    }),
                ));
                w.act(|g| {
                    g.play(STOCKPILE, json!({}));
                });
                assert_eq!(w.holder(), Some(PlayerId::P1));
                assert_one_i10(&w, INCOME_TAX);

                let mut w = Watched::new(deep_board(PlayerId::P1, 18));
                w.act(|g| {
                    g.play(CURSE, json!({}));
                });
                assert!(w.is_clean(), "the reward choice is p1's own: {:?}", w.found);
                w.act(|g| {
                    g.answer(json!("G"));
                });
                assert_eq!(w.holder(), Some(PlayerId::P2));
                assert_one_i10(&w, IN_TOO_DEEP);
            })
        });
    }

    #[test]
    fn r1279000_r5710000_i10_a_reward_the_asking_card_s_controller_earns_on_the_opponent_s_turn_is_drawn_and_passes()
     {
        // p1's reward choice opens on p2's turn and is drawn inside the attack (R5710000).
        let mut w = Watched::new(deep_board(PlayerId::P2, 17));
        let timmy = w.g.unit_at(PlayerId::P2, 1);
        let vanilla = w.g.unit_at(PlayerId::P1, 1);
        w.act(|g| {
            g.attack(&timmy, &vanilla);
        });
        assert_eq!(w.g.state().active, PlayerId::P2);
        assert_ne!(w.holder(), Some(PlayerId::P1), "p1 is asked nothing on p2's turn");
        assert!(
            w.g.last_events()
                .iter()
                .any(|event| matches!(event, GameEvent::PromptAnswered { player: PlayerId::P1, .. })),
            "the reward was drawn for p1: {:?}",
            w.g.last_events()
        );
        assert_eq!(w.off_turn_prompts, 0);
        w.answer_all();
        assert!(w.is_clean(), "{:?}", w.found);
    }

    #[test]
    fn r1279000_i10_pickle_passes_cast_on_either_players_turn() {
        for caster in [PlayerId::P1, PlayerId::P2] {
            let mut w = Watched::new(pickle_board(caster));
            w.act(|g| {
                g.play(PICKLE, json!({}));
            });
            assert_eq!(w.holder(), None, "{caster}'s Pickle asks nothing while the opponent is not active");
            w.act(|g| {
                g.end_turn();
            });
            assert_eq!(w.holder(), Some(opponent_of(caster)));
            w.answer_all();
            assert!(w.is_clean(), "{caster}: {:?}", w.found);
        }

        // Stolen and cast by p1's Palantir on p2's turn, it asks p2 at once. Pickle is a (1) Spell, the Cost Palantir answers (R7203003).
        let mut w = Watched::new(palantir_board(
            json!({ "hand": [STOCKPILE], "library": CASTER_DECK }),
            json!({ "hand": [PICKLE, { "def": STOCKPILE, "costMod": 1 }], "library": HOLDER_DECK }),
        ));
        w.act(|g| {
            g.play(PICKLE, json!({}));
        });
        assert_eq!(w.holder(), Some(PlayerId::P2));
        w.answer_all();
        assert!(w.is_clean(), "{:?}", w.found);
    }

    #[test]
    fn r1279000_i10_income_tax_passes_fired_on_either_players_turn() {
        for drawer in [PlayerId::P1, PlayerId::P2] {
            let mut w = Watched::new(tax_board(drawer, false));
            w.act(|g| {
                g.play(STOCKPILE, json!({}));
            });
            assert_eq!(w.holder(), Some(drawer));
            w.answer_all();
            assert!(w.is_clean(), "{drawer}: {:?}", w.found);
        }

        // p1's Palantir has p1 draw on p2's turn: the keep waits for p1's turn. Book of Knowledge is a (1) Spell (R7203003).
        let mut w = Watched::new(palantir_board(
            json!({ "hand": [VANILLA, MENACE], "library": [FELINORS, SEVEN, TIMMY] }),
            json!({
                "hand": [BOOK_OF_KNOWLEDGE, VANILLA],
                "backrow": [{ "def": INCOME_TAX, "faceUp": false, "radiant": true }],
                "library": [VANILLA, VANILLA],
            }),
        ));
        assert_eq!(w.g.state().active, PlayerId::P2);
        w.act(|g| {
            g.play(BOOK_OF_KNOWLEDGE, json!({}));
        });
        assert_eq!(w.holder(), None, "the keep waits while p1 is not active");
        w.act(|g| {
            g.end_turn();
        });
        assert_eq!(w.holder(), Some(PlayerId::P1));
        w.answer_all();
        assert!(w.is_clean(), "{:?}", w.found);
    }

    #[test]
    fn r1279000_i10_in_too_deep_passes_with_its_quest_completed_on_either_players_turn() {
        let mut w = Watched::new(deep_board(PlayerId::P1, 18));
        w.act(|g| {
            g.play(CURSE, json!({}));
        });
        assert_eq!(w.holder(), Some(PlayerId::P1), "the reward choice is p1's own");
        w.act(|g| {
            g.answer(json!("G"));
        });
        assert_eq!(w.holder(), None, "the discard waits while p2 is not active");
        w.act(|g| {
            g.end_turn();
        });
        assert_eq!(w.holder(), Some(PlayerId::P2));
        w.answer_all();
        assert!(w.is_clean(), "{:?}", w.found);
    }
}

mod i16_every_card_s_record_agrees_with_the_pile_that_holds_it {
    use super::*;

    const KPOP: &str = "core-050"; // K-Pop Fanatic: Cry: Allure an enemy permanent, a steal at its next turn's start
    const TOWER: &str = "classicplus-033"; // Ivory Tower: a carrier
    const TICKETED: &str = "stinkyscape-009"; // Ticketed: stacks itself on a permanent anywhere (R4665000)

    fn i16(g: &Scenario) -> Vec<String> {
        create_invariant_monitor(g.state())
            .after(&[], g.state())
            .into_iter()
            .filter(|finding| finding.starts_with("I16"))
            .collect()
    }

    /// What I16 must not flag: a stolen unit, a backrow pile, a carried unit, a Ticketed stacked on an enemy Unit (R4665000), a buffed hand card.
    fn board() -> (Scenario, CardInstance) {
        let mut g = scenario(json!({
            "p1": {
                "hand": [KPOP, TICKETED, VANILLA],
                "backrow": [
                    { "def": TOWER, "lane": 2 },
                    { "def": SHEEPISH, "lane": 3, "faceUp": false },
                    { "def": SHEEPISH, "lane": 3, "stack": true },
                ],
                "library": [VANILLA, VANILLA, VANILLA],
                "mana": 10,
            },
            "p2": {
                "hand": [VANILLA],
                "field": [{ "def": VANILLA, "lane": 1 }, { "def": VANILLA, "lane": 2 }],
                "library": [VANILLA, VANILLA, VANILLA],
            },
        }));
        let stolen = g.unit_at(PlayerId::P2, 1);
        let held = g.unit_at(PlayerId::P2, 2);
        g.play(TICKETED, json!({ "targets": pick::instance(&held) }));
        g.play(KPOP, json!({ "targets": pick::instance(&stolen) }));
        g.end_turn();
        g.end_turn();
        assert_eq!(g.state().active, PlayerId::P1);
        assert_eq!((g.card(&stolen).controller, g.card(&stolen).owner), (PlayerId::P1, PlayerId::P2));
        let stacked = ZoneSlot { player: PlayerId::P2, row: Row::Units, lane: 2 };
        assert_eq!(beneath_at(g.state(), stacked).len(), 1);
        assert_eq!(g.card(TICKETED).controller, PlayerId::P2);
        let pile = ZoneSlot { player: PlayerId::P1, row: Row::Backrow, lane: 3 };
        assert_eq!(beneath_at(g.state(), pile).len(), 1);
        let tower = ZoneSlot { player: PlayerId::P1, row: Row::Backrow, lane: 2 };
        let mut rider =
            new_instance(g.state_mut(), VANILLA, PlayerId::P1, Zone::Hand { player: PlayerId::P1 });
        assert!(place_on_field(g.state_mut(), &mut rider, tower, PlaceOnFieldOptions::default()));
        assert!(carried_at(g.state(), tower).is_some());
        let in_hand = g.card(VANILLA).id.clone();
        let buffed = g.card_mut(&in_hand);
        buffed.buffs = AttackHealth { attack: 2, health: 1 };
        buffed.cost_mod = -1;
        (g, stolen)
    }

    #[test]
    fn i16_is_clean_with_a_stolen_unit_backrow_and_ticketed_piles_a_carried_unit_and_a_buffed_hand_card() {
        assert_eq!(i16(&board().0), no_violations());
    }

    #[test]
    fn i16_sees_the_stolen_unit_s_controller_drift_back_to_its_owner() {
        let (mut g, stolen) = board();
        g.card_mut(&stolen).controller = PlayerId::P2;
        let found = i16(&g);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains(&stolen.id) && found[0].contains("controller drift"), "{}", found[0]);
    }

    /// A play paused by its Tribute's Death prompt, its card still in hand with the X and the dearer price it was
    /// played for (R226, R65; fuzz seed 8047).
    fn paused_play() -> (Scenario, CardInstance) {
        const PLAYED: &str = "i16-tribute-x-embiggen";
        const ASKING: &str = "i16-asking-death";
        let mut g = scenario(json!({
            "p1": { "hand": [VANILLA], "library": [VANILLA], "mana": 4 },
            "p2": { "hand": [VANILLA] },
        }));
        let played = Script { static_flags: json_as(json!({ "tributeX": true })), ..Script::default() };
        fixture(&mut g, PLAYED, CardType::Unit, played, None);
        g.state_mut().transient_defs.get_mut(PLAYED).expect("the fixture").cost =
            CardCost::Embiggen { base: 1, embiggen: 2 };
        let ask = |step: &str| {
            jackioh_engine::effects::choose_mode(json_as(
                json!({ "options": ["one", "two"], "step": step, "prompt": "a question" }),
            ))
        };
        let asking = Script {
            death: Some(hook(move |_ctx| vec![ask("ok")])),
            resume: IndexMap::from([("ok", hook(|_ctx| vec![]))]),
            ..Script::default()
        };
        fixture(&mut g, ASKING, CardType::Unit, asking, None);
        let played = in_hand(&mut g, PLAYED, PlayerId::P1);
        let hand = Zone::Hand { player: PlayerId::P1 };
        let mut fodder = new_instance(g.state_mut(), ASKING, PlayerId::P1, hand);
        let lane_1 = ZoneSlot { player: PlayerId::P1, row: Row::Units, lane: 1 };
        assert!(place_on_field(g.state_mut(), &mut fodder, lane_1, PlaceOnFieldOptions::default()));
        g.play(&played.id, json!({ "zone": 2, "x": 1, "embiggen": true, "tributes": [fodder.id] }));
        assert!(g.state().pending.is_some(), "setup: the Death asks");
        (g, played)
    }

    fn parked_run(g: &mut Scenario) -> &mut Value {
        let item = g.state_mut().work.iter_mut().find(|item| item.resume.hook == "play");
        item.and_then(|item| item.resume.data.get_mut("__play")).expect("setup: the parked play")
    }

    #[test]
    fn r226_i16_stays_clean_while_a_tribute_s_death_asks_and_the_played_card_waits_in_hand() {
        let (mut g, played) = paused_play();
        let card = g.card(&played.id);
        assert_eq!(card.zone, Zone::Hand { player: PlayerId::P1 });
        assert_eq!((card.x, card.embiggened), (Some(1), Some(true)));
        assert_eq!(create_invariant_monitor(g.state()).after(&[], g.state()), no_violations());

        // A face-down play's choice, stamped at the same step (R783004).
        g.card_mut(&played.id).set_as = Some(json_as(json!({ "reveal": "endOfNextTurn", "setTurn": 1 })));
        assert_eq!(i16(&g), no_violations());
    }

    #[test]
    fn r226_i16_still_fires_on_a_play_choice_no_waiting_play_explains() {
        let one = |g: &Scenario, id: &str, what: &str| {
            let found = i16(g);
            assert_eq!(found.len(), 1, "{what}: {found:?}");
            assert!(found[0].contains(id) && found[0].contains("embiggened"), "{what}: {found:?}");
        };

        let (mut g, played) = paused_play();
        g.state_mut().work.retain(|item| item.resume.hook != "play");
        one(&g, &played.id, "no play waits");

        for flag in ["announced", "lost", "cast"] {
            let (mut g, played) = paused_play();
            parked_run(&mut g)[flag] = json!(true);
            one(&g, &played.id, flag);
        }

        let (mut g, _) = paused_play();
        let other = g.card(VANILLA).id.clone();
        g.card_mut(&other).embiggened = Some(true);
        one(&g, &other, "another card in hand");

        let (mut g, played) = paused_play();
        let graveyard = Zone::Graveyard { player: PlayerId::P1 };
        let side = &mut g.state_mut().players[PlayerId::P1];
        let at = side.hand.iter().position(|card| card.id == played.id).expect("in hand");
        let mut card = side.hand.remove(at);
        card.zone = graveyard;
        side.graveyard.push(card);
        one(&g, &played.id, "played from hand, in the graveyard");
        // R454: a play from the graveyard waits there.
        parked_run(&mut g)["source"] = json!("graveyard");
        assert_eq!(i16(&g), no_violations());
    }
}

// I19 (§6.1 Dormant, R1839000; #4454): the real board sweeps exile Dormant cards lawfully (R3539002, R3554002); the monitor's `BOARD_SWEEPS` names each by running id.
mod i19_the_board_sweeps_of_s_plus_78_to_81 {
    use super::*;

    const SLASH: &str = "stinkyscapeplus-078";
    const GLIMPSE: &str = "stinkyscapeplus-079";
    const VOYAGE: &str = "stinkyscapeplus-080";
    const DOOMSAYER: &str = "stinkyscapeplus-081";
    const ECHO: &str = "classic-057";
    const STAND_IN: &str = "stand-in (1) 4/4 R12/12";

    fn dormant(lane: i32) -> Value {
        json!({ "def": STAND_IN, "lane": lane, "slumber": { "turns": 2 } })
    }

    fn library() -> Value {
        json!([VANILLA, VANILLA, VANILLA, VANILLA, VANILLA, VANILLA])
    }

    /// The step `act` takes through the monitor: no I19, and the Dormant stand-in ends in its exile pile.
    fn swept(mut s: Scenario, side: PlayerId, lane: i32, act: impl FnOnce(&mut Scenario)) {
        for player in [PlayerId::P1, PlayerId::P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        let id = s.unit_at(side, lane).id;
        let before = s.state().clone();
        let mut monitor = create_invariant_monitor(&before);
        monitor.before(&before, before.active, &ActionBody::EndTurn);
        act(&mut s);
        let found: Vec<String> = monitor
            .after(s.last_events(), s.state())
            .into_iter()
            .filter(|finding| finding.starts_with("I19"))
            .collect();
        assert_eq!(found, no_violations());
        assert!(
            s.state().players[side].exile.iter().any(|card| card.id == id),
            "the Dormant stand-in is exiled"
        );
    }

    #[test]
    fn i19_the_board_sweeps_of_s_plus_78_to_81_exile_dormant_cards_lawfully() {
        let voyage = scenario(json!({
            "p1": { "hand": [VOYAGE], "mana": 10, "field": [dormant(1)], "library": library() },
            "p2": { "library": library() },
        }));
        swept(voyage, PlayerId::P1, 1, |s| {
            s.play(VOYAGE, json!({}));
        });
        let glimpse = scenario(json!({
            "p1": { "hand": [GLIMPSE], "mana": 5, "library": library() },
            "p2": { "field": [dormant(1)], "library": library() },
        }));
        swept(glimpse, PlayerId::P2, 1, |s| {
            s.play(GLIMPSE, json!({}));
        });
        let mut slash = scenario(json!({
            "p1": { "hand": [SLASH], "mana": 5, "library": library() },
            "p2": { "field": [dormant(3)], "library": library() },
        }));
        slash.play(SLASH, json!({}));
        swept(slash, PlayerId::P2, 3, |s| {
            s.answer(json!("3"));
        });
        let doomsayer = scenario(json!({
            "active": "p2",
            "p1": { "field": [{ "def": DOOMSAYER, "lane": 1 }, dormant(2)], "library": library() },
            "p2": { "library": library() },
        }));
        swept(doomsayer, PlayerId::P1, 2, |s| {
            s.end_turn();
        });
        // C #57 Echo running No Turning Back (R399, R546).
        let mut echo = scenario(json!({
            "p1": { "hand": [ECHO], "mana": 5, "field": [dormant(1)], "library": library() },
            "p2": { "library": library() },
        }));
        echo.state_mut().last_spell =
            Some(jackioh_engine::state::PlayRecord { def_id: VOYAGE.to_string(), radiant: false });
        swept(echo, PlayerId::P1, 1, |s| {
            s.play(ECHO, json!({}));
        });
    }
}

// I21 (#4508): every shipped Spell and Spell token, on each Spell face, passes a Unit Immune to Spells by (§6.1, R4453000): no I21, and no change to the stand-in's view in a Spell-only step.
mod i21_every_spell_passes_a_unit_immune_to_spells_by {
    use super::*;
    use jackioh_engine::faces::card_type_of_face;
    use jackioh_engine::layers::{UnitView, unit_view};
    use jackioh_engine::wire::{CardType, SwapWhat};

    const IMMUNE: &str = "stand-in (1) 4/4 Immune to Spells";
    const PLAIN: &str = "stand-in (1) 4/4";
    const ANSWER_CAP: usize = 8;
    const IMMUNE_LANE: i32 = 2;

    fn spell_faces() -> Vec<(String, bool)> {
        let mut ids: Vec<&String> =
            jackioh_cards::CATALOG.iter().filter(|(_, def)| set_ships(def.set)).map(|(id, _)| id).collect();
        ids.sort();
        ids.into_iter()
            .flat_map(|id| {
                let def = &jackioh_cards::CATALOG[id];
                [(false, &def.base), (true, &def.radiant)]
                    .into_iter()
                    .filter(|(_, face)| face.type_.unwrap_or(def.type_) == CardType::Spell)
                    .map(|(radiant, _)| (id.clone(), radiant))
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    /// Spells played only at a lowered price: FvH #16.1 costs (9999) until FvH #3 sets it to (2) (§8.14, FV2 #16);
    /// VG #187 and #219 cost more than ten crystals until the game has gone on for some turns.
    const LOWERED_PRICES: &[(&str, i32)] =
        &[("felinorsvshumans-016-1", 2), ("vainglorious-187", 10), ("vainglorious-219", 10)];

    /// Spells played only with another card in the hand to aim at: S++ #25 Jelly Bean Crumb makes a (1) Cost or less
    /// one Radiant and is not playable with none (R5685001), so a plain (1) stand-in is held beside it.
    const WITH_A_HAND_CARD: &[&str] = &["stinkyscapeplusplus-025"];

    /// p1's main phase with `spell` in hand at full mana (at its `LOWERED_PRICES` price if any, beside a plain stand-in
    /// if it is `WITH_A_HAND_CARD`); each side has a 1/4 in lane 1, the immune stand-in in lane 2, a 9/4 in lane 3
    /// (p2's first two Radiant) and plain stand-ins to draw.
    fn board(spell: &str, radiant: bool) -> Scenario {
        let library = json!([PLAIN, PLAIN, PLAIN, PLAIN, PLAIN, PLAIN]);
        let mut held = json!({ "def": spell, "radiant": radiant });
        if let Some((_, price)) = LOWERED_PRICES.iter().find(|(id, _)| *id == spell) {
            held["costOverride"] = json!(price);
        }
        let mut hand = vec![held];
        if WITH_A_HAND_CARD.contains(&spell) {
            hand.push(json!(PLAIN));
        }
        let mut s = scenario(json!({
            "p1": {
                "hand": hand,
                "mana": 10,
                "field": [
                    { "def": "stand-in (1) 1/4", "lane": 1 },
                    { "def": IMMUNE, "lane": IMMUNE_LANE },
                    { "def": "stand-in (1) 9/4", "lane": 3 },
                ],
                "library": library,
            },
            "p2": {
                "field": [
                    { "def": "stand-in (1) 1/4", "lane": 1, "radiant": true },
                    { "def": IMMUNE, "lane": IMMUNE_LANE, "radiant": true },
                    { "def": "stand-in (1) 9/4", "lane": 3 },
                ],
                "library": library,
            },
        }));
        for player in [PlayerId::P1, PlayerId::P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    /// R5700060, R5700061: FvH #100's lasting GIGA is its holder's player modifier, read through the layers by
    /// every Unit they control, an immune one too, as a field aura is; only its growth stops at the immunity.
    /// So under it the keyword is no Spell reaching the stand-in, and the rest of its view is held.
    fn held(state: &GameState, id: &str) -> Option<(PlayerId, Zone, UnitView)> {
        let card = find_instance(state, id)?;
        let lasting_giga = state.players[card.controller]
            .mods
            .iter()
            .any(|held| held.kind == jackioh_engine::state::ModifierKind::GigaUnitsAndFieldSpells);
        matches!(card.zone, Zone::Field { .. }).then(|| {
            let mut view = unit_view(state, card);
            if lasting_giga {
                view.keywords.retain(|keyword| keyword.kind() != KeywordKind::Giga);
            }
            (card.controller, card.zone.clone(), view)
        })
    }

    fn is_spell(state: &GameState, def_id: &str, source_id: &str) -> bool {
        let radiant = find_instance(state, source_id).is_some_and(|card| card.radiant);
        jackioh_engine::catalog::find_def(Some(state), def_id).is_some()
            && card_type_of_face(state, def_id, radiant) == CardType::Spell
    }

    /// Whether an immune stand-in's view may change with no event naming it: a run that is no Spell's, an attack
    /// (R4508002), a board move (R4508001), the AI's turn, a turn edge, the Radiant world (R4508003), or a field aura.
    fn hold_skipped(
        state: &GameState,
        events: &[GameEvent],
        scripts: &IndexMap<String, CardScripts>,
    ) -> bool {
        let others = events.iter().any(|event| match event {
            GameEvent::HookResolving { source_id, def_id, .. } => !is_spell(state, def_id, source_id),
            GameEvent::TrapFired { .. }
            | GameEvent::AttackDeclared { .. }
            | GameEvent::Swapped { what: SwapWhat::Board }
            | GameEvent::Rotated { .. }
            | GameEvent::RolledBack { .. }
            | GameEvent::AutopilotEngaged { .. }
            | GameEvent::TurnStarted { .. }
            | GameEvent::TurnEnded { .. } => true,
            _ => false,
        });
        let aura = [PlayerId::P1, PlayerId::P2].into_iter().any(|player| {
            let side = &state.players[player];
            side.units
                .iter()
                .flatten()
                .flatten()
                .chain(side.backrow.iter().flatten())
                .filter(|card| !card.def_id.starts_with("stand-in"))
                .any(|card| {
                    scripts
                        .get(&card.def_id)
                        .is_none_or(|script| script.base.aura.is_some() || script.radiant.aura.is_some())
                })
        });
        others || aura || state.radiant_world == Some(true)
    }

    #[test]
    fn i21_every_spell_and_spell_token_on_both_faces_passes_the_immune_stand_ins_by() {
        jackioh_cards::register_all();
        let scripts = jackioh_cards::scripts_of();
        let faces = spell_faces();
        assert!(faces.len() > 300, "the sweep reads the catalog's Spells: {}", faces.len());
        let mut failures: Vec<String> = Vec::new();
        for (spell, radiant) in &faces {
            let face = if *radiant { "Radiant" } else { "base" };
            let s = board(spell, *radiant);
            let base = s.state().clone();
            let card = base.players[PlayerId::P1].hand[0].id.clone();
            let immune: Vec<String> = [PlayerId::P1, PlayerId::P2]
                .into_iter()
                .map(|player| s.unit_at(player, IMMUNE_LANE).id)
                .collect();
            let plays: Vec<ActionBody> = legal_actions(&base, PlayerId::P1)
                .into_iter()
                .filter(
                    |action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == card),
                )
                .collect();
            // R7767000, R8144000: VG #155 to #159's Trace is never played as itself, so its board lists no play.
            if jackioh_engine::trace::never_played_def(spell) {
                if !plays.is_empty() {
                    failures.push(format!(
                        "{spell} ({face}): never played as itself, yet a play of it is listed"
                    ));
                }
                continue;
            }
            if plays.is_empty() {
                failures.push(format!("{spell} ({face}): no play of it is listed on the sweep's board"));
                continue;
            }
            let spread: Vec<&ActionBody> = if plays.len() <= I14_ACTION_CAP {
                plays.iter().collect()
            } else {
                (0..I14_ACTION_CAP).map(|k| &plays[k * plays.len() / I14_ACTION_CAP]).collect()
            };
            for play in spread {
                let mut state = base.clone();
                let mut monitor = create_invariant_monitor(&state);
                let mut body = play.clone();
                let mut player = PlayerId::P1;
                for n in 0..=ANSWER_CAP {
                    let kept: Vec<_> = immune.iter().map(|id| held(&state, id)).collect();
                    monitor.before(&state, player, &body);
                    let result = reduce(&state, &Action::new(body.clone(), player, format!("i21-sweep-{n}")));
                    if result.error.is_some() {
                        break;
                    }
                    let sent = serde_json::to_string(&body).unwrap_or_default();
                    failures.extend(
                        monitor
                            .after(&result.events, &result.state)
                            .into_iter()
                            .filter(|finding| finding.starts_with("I21"))
                            .map(|finding| format!("{spell} ({face}), {sent}: {finding}")),
                    );
                    if !hold_skipped(&result.state, &result.events, &scripts) {
                        for (id, kept) in immune.iter().zip(&kept) {
                            let (Some(kept), Some(now)) = (kept, held(&result.state, id)) else {
                                continue;
                            };
                            if *kept != now {
                                failures.push(format!(
                                    "{spell} ({face}), {sent}: the immune stand-in {id} went from {kept:?} to {now:?} \
                                     with only Spells running (§6.1, R4453000)"
                                ));
                            }
                        }
                    }
                    state = result.state;
                    let Some(pending) = state.pending.as_ref().filter(|_| state.result.is_none()) else {
                        break;
                    };
                    player = pending.player_id;
                    let Some(next) = legal_actions(&state, player)
                        .into_iter()
                        .find(|action| !matches!(action, ActionBody::Concede))
                    else {
                        break;
                    };
                    body = next;
                }
            }
        }
        assert_eq!(failures, no_violations());
    }
}

// R4508004 (#4508): a lane the board loses takes a Unit Immune to Spells with all it holds: S+ #78's slash and #77's Black Hole.
mod r4508004_a_lane_the_board_loses_takes_an_immune_unit_with_it {
    use super::*;

    const HOLE: &str = "stinkyscapeplus-077";
    const SLASH: &str = "stinkyscapeplus-078";
    const GLIMPSE: &str = "stinkyscapeplus-079";
    const IMMUNE: &str = "stand-in (1) 4/4 Immune to Spells";

    fn board(spell: &str, radiant: bool, lane: i32) -> (Scenario, String) {
        let library = json!([VANILLA, VANILLA, VANILLA, VANILLA, VANILLA, VANILLA]);
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": spell, "radiant": radiant }], "mana": 10, "library": library },
            "p2": { "field": [{ "def": IMMUNE, "lane": lane }], "library": library },
        }));
        for player in [PlayerId::P1, PlayerId::P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        let id = s.unit_at(PlayerId::P2, lane).id;
        (s, id)
    }

    fn i21_of(s: &mut Scenario, act: impl FnOnce(&mut Scenario)) -> Vec<String> {
        let before = s.state().clone();
        let mut monitor = create_invariant_monitor(&before);
        monitor.before(&before, before.active, &ActionBody::EndTurn);
        act(s);
        monitor
            .after(s.last_events(), s.state())
            .into_iter()
            .filter(|finding| finding.starts_with("I21"))
            .collect()
    }

    fn exiled(s: &Scenario, id: &str) -> bool {
        s.state().players[PlayerId::P2].exile.iter().any(|card| card.id == id)
    }

    #[test]
    fn r4508004_the_slash_and_the_black_hole_take_an_immune_unit_with_their_lane_and_i21_allows_it() {
        // The slash's base face: the caster's lane pick, 3 (R3554002, R5482003).
        let (mut s, id) = board(SLASH, false, 3);
        assert_eq!(
            i21_of(&mut s, |s| {
                s.play(SLASH, json!({}));
            }),
            no_violations()
        );
        assert_eq!(
            i21_of(&mut s, |s| {
                s.answer(json!("3"));
            }),
            no_violations()
        );
        assert!(exiled(&s, &id), "the base face's slash takes lane 3");
        let (mut s, id) = board(SLASH, true, 2);
        assert_eq!(
            i21_of(&mut s, |s| {
                s.play(SLASH, json!({}));
            }),
            no_violations()
        );
        assert_eq!(
            i21_of(&mut s, |s| {
                s.answer(json!("2"));
            }),
            no_violations()
        );
        assert!(exiled(&s, &id), "the Radiant face's slash takes lane 2");
        // The Black Hole swallows what stands in its lane (R3554000).
        let (mut s, id) = board(HOLE, false, 3);
        assert_eq!(
            i21_of(&mut s, |s| {
                s.play(HOLE, json!({}));
            }),
            no_violations()
        );
        assert!(exiled(&s, &id), "the hole swallows lane 3");
        let (s, id) = board(SLASH, false, 3);
        let state = s.state().clone();
        let mut monitor = create_invariant_monitor(&state);
        monitor.before(&state, PlayerId::P1, &ActionBody::EndTurn);
        let events = [
            event(json!({
                "type": "hookResolving",
                "sourceId": "r4508004-source",
                "defId": GLIMPSE,
                "controller": "p1",
                "hook": "cry",
            })),
            event(json!({ "type": "exiled", "instanceId": id, "defId": IMMUNE, "owner": "p2" })),
        ];
        // The run record the engine would keep, read off its marker (R5432000).
        push_stream(RunStream::from_markers(&state.seed, &events));
        let found: Vec<String> =
            monitor.after(&events, &state).into_iter().filter(|finding| finding.starts_with("I21")).collect();
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains(&id) && found[0].contains(GLIMPSE), "{}", found[0]);
    }
}

// R4577008 (#4577): the Black Hole's pull at a turn's end takes an immune Unit as the hole's, not as the last Spell run's (S #33's Float, fuzz seed 1).
mod r4577008_the_black_hole_s_turn_end_pull_is_no_spell_s_reach {
    use super::*;

    const HOLE: &str = "stinkyscapeplus-077";
    const DRONE_CORE_VII: &str = "stinkyscape-033";
    const IMMUNE: &str = "stand-in (1) 4/4 Immune to Spells";

    /// p1's main phase with the Black Hole played (lane 3, pulling at each turn's end, R4440050), Drone Core VII in hand and p1's immune stand-in in `lane`.
    fn board(lane: i32) -> (Scenario, String) {
        let library = json!([VANILLA, VANILLA, VANILLA, VANILLA, VANILLA, VANILLA]);
        let mut s = scenario(json!({
            "p1": {
                "hand": [HOLE, DRONE_CORE_VII],
                "field": [{ "def": IMMUNE, "lane": lane }],
                "mana": 10,
                "library": library,
            },
            "p2": { "library": library },
        }));
        for player in [PlayerId::P1, PlayerId::P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        let id = s.unit_at(PlayerId::P1, lane).id;
        s.play(HOLE, json!({}));
        (s, id)
    }

    /// The I21 findings of `events` through a fresh monitor, with the run record the engine would keep (R5432000).
    fn i21_of(state: &GameState, events: &[GameEvent], inner: &[RunSpan]) -> Vec<String> {
        let mut monitor = create_invariant_monitor(state);
        monitor.before(state, state.active, &ActionBody::EndTurn);
        push_stream(RunStream::from_markers(&state.seed, events).with_spans(inner));
        monitor.after(events, state).into_iter().filter(|finding| finding.starts_with("I21")).collect()
    }

    #[test]
    fn r4577008_the_pull_swallows_an_immune_unit_after_a_spell_s_float_and_i21_allows_it() {
        let (mut s, id) = board(2);
        let before = s.state().clone();
        let mut monitor = create_invariant_monitor(&before);
        monitor.before(&before, before.active, &ActionBody::EndTurn);
        s.end_turn();
        let found: Vec<String> = monitor
            .after(s.last_events(), s.state())
            .into_iter()
            .filter(|finding| finding.starts_with("I21"))
            .collect();
        assert_eq!(found, no_violations());
        let floated = s.last_events().iter().any(
            |event| matches!(event, GameEvent::HookResolving { def_id, .. } if def_id == DRONE_CORE_VII),
        );
        assert!(floated, "Drone Core VII's Float ran at the turn's end");
        assert!(
            s.state().players[PlayerId::P1].exile.iter().any(|card| card.id == id),
            "the hole's pull swallows lane 2"
        );
    }

    #[test]
    fn r4577008_a_spell_s_exile_of_an_immune_unit_the_pull_cannot_reach_is_still_a_reach() {
        // One lane from the hole on the side whose turn ended the pull swallows it; two away it only steps, and at the end of
        // p1's turn p2's Unit is not pulled, so a Spell's exile of either is a reach. A standing trigger at the turn's end
        // (Float) opens no run I21 reads, R62's tail following with no marker (R4599007).
        for (lane, side, owner, reach) in
            [(2, "p1", PlayerId::P1, false), (1, "p1", PlayerId::P1, true), (2, "p2", PlayerId::P2, true)]
        {
            let library = json!([VANILLA, VANILLA, VANILLA, VANILLA, VANILLA, VANILLA]);
            let mut setup = json!({
                "p1": { "hand": [HOLE], "mana": 10, "library": library },
                "p2": { "library": library },
            });
            setup[side]["field"] = json!([{ "def": IMMUNE, "lane": lane }]);
            let mut s = scenario(setup);
            let id = s.unit_at(owner, lane).id;
            s.play(HOLE, json!({}));
            let state = s.state().clone();
            let events = [
                event(json!({ "type": "turnEnded", "player": "p1", "turn": state.turn, "unspentMana": 6 })),
                event(json!({
                    "type": "hookResolving",
                    "sourceId": "r4577008-source",
                    "defId": DRONE_CORE_VII,
                    "controller": "p1",
                    "hook": "cry",
                })),
                event(json!({ "type": "exiled", "instanceId": id, "defId": IMMUNE, "owner": side })),
            ];
            let pull = [RunSpan::game(2..3, GameStep::Turn)];
            let found = i21_of(&state, &events, if reach { &[] } else { &pull });
            assert_eq!(found.len(), usize::from(reach), "lane {lane}, {side}: {found:?}");
            if reach {
                assert!(found[0].contains(DRONE_CORE_VII), "{}", found[0]);
            }
        }
    }
}

// I23 (#4609, R4609000): every shipped card whose script calls a verb that rewrites a card's text (`TEXT_REWRITERS`),
// on both faces, played at a board of Immutable stand-ins (R4353000), each play aimed at each stand-in it may and each
// Activate run once resolved: no I23, and each stand-in's text is as it was.
mod r4609000_every_text_rewriting_card_leaves_an_immutable_card_as_it_is {
    use super::*;
    use jackioh_engine::subsystems::unit_text::UNIT_TEXT_KEY;

    const KEYWORD: &str = "stand-in (1) 4/4 Immutable";
    const INDESTRUCTIBLE: &str = "stand-in (1) 4/4 Indestructible";
    const PLAIN: &str = "stand-in (1) 4/4";
    const ANSWER_CAP: usize = 8;

    /// Faces of `TEXT_REWRITERS` the sweep's board lists no play of, each with why: none since S #86's Tribute
    /// became X (R7203032), which three Units pay.
    const UNPLAYED: &[(&str, bool, &str)] = &[];

    fn faces() -> Vec<(String, bool)> {
        jackioh_cards::TEXT_REWRITERS
            .iter()
            .filter(|id| set_ships(jackioh_cards::CATALOG[**id].set))
            .flat_map(|id| [(id.to_string(), false), (id.to_string(), true)])
            .collect()
    }

    /// p1's main phase with `card` in hand at full mana. Each side has the keyword's stand-in in lane 1, the Indestructible
    /// one in lane 2, a plain one in lane 3, an Indestructible one in hand and at the bottom of each library.
    fn board(card: &str, radiant: bool) -> Scenario {
        let library = json!([PLAIN, PLAIN, PLAIN, PLAIN, PLAIN, INDESTRUCTIBLE]);
        let field = json!([
            { "def": KEYWORD, "lane": 1 },
            { "def": INDESTRUCTIBLE, "lane": 2 },
            { "def": PLAIN, "lane": 3 },
        ]);
        let mut s = scenario(json!({
            "p1": {
                "hand": [{ "def": card, "radiant": radiant }, INDESTRUCTIBLE],
                "mana": 10,
                "field": field,
                "library": library,
            },
            "p2": { "hand": [INDESTRUCTIBLE], "mana": 10, "field": field, "library": library },
        }));
        for player in [PlayerId::P1, PlayerId::P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    fn stand_ins(state: &GameState) -> Vec<String> {
        [PlayerId::P1, PlayerId::P2]
            .into_iter()
            .flat_map(|player| {
                let side = &state.players[player];
                side.units
                    .iter()
                    .flatten()
                    .flatten()
                    .chain(&side.hand)
                    .chain(&side.library)
                    .filter(|card| card.def_id == KEYWORD || card.def_id == INDESTRUCTIBLE)
                    .map(|card| card.id.clone())
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    type Text = (ZoneName, String, bool, Option<Tuning>, Option<i32>, Option<AttackHealth>, Option<Value>);

    fn text_of(state: &GameState, id: &str) -> Option<Text> {
        let card = find_instance(state, id)?;
        Some((
            card.zone.z(),
            card.def_id.clone(),
            card.vanilla,
            card.tuning.clone(),
            card.hidden_nerfs,
            card.stats_override,
            card.memory.get(UNIT_TEXT_KEY).cloned(),
        ))
    }

    fn answer(state: &GameState, player: PlayerId, aim: Option<&str>) -> Option<ActionBody> {
        let answers: Vec<ActionBody> = legal_actions(state, player)
            .into_iter()
            .filter(|action| !matches!(action, ActionBody::Concede))
            .collect();
        aim.and_then(|id| {
            let quoted = format!("\"{id}\"");
            answers
                .iter()
                .find(|action| serde_json::to_string(action).is_ok_and(|json| json.contains(&quoted)))
                .cloned()
        })
        .or_else(|| answers.into_iter().next())
    }

    /// One run from `state`: `body` sent as p1's, each prompt answered (toward `aim`), each step judged by I23 and the hold of every stand-in's text.
    fn run(
        state: &GameState,
        body: ActionBody,
        aim: Option<&str>,
        label: &str,
        failures: &mut Vec<String>,
    ) -> Option<GameState> {
        let ids = stand_ins(state);
        let mut state = state.clone();
        let mut monitor = create_invariant_monitor(&state);
        let mut body = body;
        let mut player = PlayerId::P1;
        for n in 0..=ANSWER_CAP {
            let kept: Vec<Option<Text>> = ids.iter().map(|id| text_of(&state, id)).collect();
            monitor.before(&state, player, &body);
            let result = reduce(&state, &Action::new(body.clone(), player, format!("i23-sweep-{n}")));
            if result.error.is_some() {
                return None;
            }
            let sent = serde_json::to_string(&body).unwrap_or_default();
            failures.extend(
                monitor
                    .after(&result.events, &result.state)
                    .into_iter()
                    .filter(|finding| finding.starts_with("I23"))
                    .map(|finding| format!("{label}, {sent}: {finding}")),
            );
            // R4609002: a restore and a Glitch re-deal what they reach.
            let restored = result
                .events
                .iter()
                .any(|event| matches!(event, GameEvent::RolledBack { .. } | GameEvent::Glitched { .. }));
            for (id, kept) in ids.iter().zip(&kept) {
                let (Some(kept), Some(now)) = (kept, text_of(&result.state, id)) else {
                    continue;
                };
                // R4609003: a keyword kept for good is a grant, which rides the tuning.
                let granted = result.events.iter().any(
                    |event| matches!(event, GameEvent::KeywordGranted { instance_id, .. } if instance_id == id),
                );
                let same = kept.0 != now.0
                    || (kept.1 == now.1
                        && kept.2 == now.2
                        && (granted || kept.3 == now.3)
                        && kept.4 == now.4
                        && kept.5 == now.5
                        && kept.6 == now.6);
                if !restored && !same {
                    failures.push(format!(
                        "{label}, {sent}: the Immutable stand-in {id} went from {kept:?} to {now:?} (§6.1, R23, \
                         R4353000)"
                    ));
                }
            }
            state = result.state;
            let Some(pending) = state.pending.as_ref().filter(|_| state.result.is_none()) else {
                return Some(state);
            };
            player = pending.player_id;
            body = answer(&state, player, aim)?;
        }
        None
    }

    #[test]
    fn r4609000_every_text_rewriting_card_on_both_faces_leaves_the_immutable_stand_ins_as_they_are() {
        jackioh_cards::register_all();
        let faces = faces();
        assert!(faces.len() > 100, "the sweep reads the cards that rewrite text: {}", faces.len());
        let mut failures: Vec<String> = Vec::new();
        let mut unplayed: Vec<(String, bool)> = Vec::new();
        for (id, radiant) in &faces {
            let label = format!("{id} ({})", if *radiant { "Radiant" } else { "base" });
            let base = board(id, *radiant).state().clone();
            let card = base.players[PlayerId::P1].hand[0].id.clone();
            let plays: Vec<ActionBody> = legal_actions(&base, PlayerId::P1)
                .into_iter()
                .filter(
                    |action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == card),
                )
                .collect();
            if plays.is_empty() {
                unplayed.push((id.clone(), *radiant));
                continue;
            }
            // Per stand-in, the first play aimed at it, then the listing spread as I14 spreads it.
            let mut runs: Vec<(ActionBody, Option<String>)> = Vec::new();
            for stand_in in stand_ins(&base) {
                let quoted = format!("\"{stand_in}\"");
                let play = plays
                    .iter()
                    .find(|play| serde_json::to_string(play).is_ok_and(|json| json.contains(&quoted)))
                    .unwrap_or(&plays[0]);
                runs.push((play.clone(), Some(stand_in)));
            }
            let spread = plays.len().min(I14_ACTION_CAP);
            runs.extend((0..spread).map(|k| (plays[k * plays.len() / spread].clone(), None)));
            let mut seen: IndexSet<String> = IndexSet::new();
            runs.retain(|run| seen.insert(serde_json::to_string(run).unwrap_or_default()));
            for (play, aim) in runs {
                let Some(played) = run(&base, play, aim.as_deref(), &label, &mut failures) else {
                    continue;
                };
                if played.result.is_some() {
                    continue;
                }
                for activate in legal_actions(&played, PlayerId::P1).into_iter().filter(
                    |action| matches!(action, ActionBody::Activate { instance_id, .. } if *instance_id == card),
                ) {
                    run(&played, activate, aim.as_deref(), &label, &mut failures);
                }
            }
        }
        assert_eq!(failures, no_violations());
        let listed: Vec<(String, bool)> =
            UNPLAYED.iter().map(|(id, radiant, _)| (id.to_string(), *radiant)).collect();
        assert_eq!(unplayed, listed, "the faces the sweep's board lists no play of");
    }
}

// R4601000 (#4601): S #115 Scornboi's standing exile at the state check takes an immune Unit as the board's, not as the Spell's run (fuzz `--duos` seed 3).
mod r4601000_a_standing_exile_aura_s_exile_is_no_spell_s_reach {
    use super::*;

    const SCORNBOI: &str = "stinkyscape-115";
    const CALL_TO_CHAOS: &str = "stinkyscape-150";
    const IMMUNE: &str = "stand-in (1) 4/4 Immune to Spells";

    /// The I21 findings of a Call to Chaos run exiling p1's immune stand-in; `by_the_board` when the record holds the exile as the state check's (R5432000).
    fn i21_of(before: &GameState, after: &GameState, id: &str, by_the_board: bool) -> Vec<String> {
        let mut monitor = create_invariant_monitor(before);
        monitor.before(before, PlayerId::P2, &ActionBody::EndTurn);
        let events = [
            event(json!({
                "type": "hookResolving",
                "sourceId": "r4601000-source",
                "defId": CALL_TO_CHAOS,
                "controller": "p2",
                "hook": "cry",
            })),
            event(json!({ "type": "exiled", "instanceId": id, "defId": IMMUNE, "owner": "p1" })),
        ];
        let board = [RunSpan::game(1..2, GameStep::StateCheck)];
        push_stream(RunStream::from_markers(&after.seed, &events).with_spans(if by_the_board {
            &board
        } else {
            &[]
        }));
        monitor.after(&events, after).into_iter().filter(|finding| finding.starts_with("I21")).collect()
    }

    #[test]
    fn r4601000_scornboi_s_exile_in_a_spell_s_run_is_the_board_s_and_i21_allows_it() {
        let library = json!([VANILLA, VANILLA, VANILLA, VANILLA, VANILLA, VANILLA]);
        let before = scenario(json!({
            "active": "p2",
            "p1": { "field": [IMMUNE], "library": library },
            "p2": { "library": library },
        }));
        let id = before.unit_at(PlayerId::P1, 1).id;
        let with_scornboi = scenario(json!({
            "active": "p2",
            "p1": { "library": library },
            "p2": { "field": [SCORNBOI], "library": library },
        }));
        assert!(
            find_instance(with_scornboi.state(), &id)
                .is_none_or(|card| !matches!(card.zone, Zone::Field { .. })),
            "the stand-in's id names nothing on the field after the step"
        );
        assert_eq!(i21_of(before.state(), with_scornboi.state(), &id, true), no_violations());
        let without = scenario(json!({
            "active": "p2",
            "p1": { "library": library },
            "p2": { "library": library },
        }));
        let found = i21_of(before.state(), without.state(), &id, false);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains(CALL_TO_CHAOS), "{}", found[0]);
    }
}

// R4599004 (#4599): an exile aura arriving in a Spell's run exiles at its state check as the board's, though its card is gone by the step's end (daily fuzz seed 1920: S #150, S #115, IA #235.1).
mod r4599004_an_exile_aura_arriving_in_the_step_is_the_board_s {
    use super::*;

    const SCORNBOI: &str = "stinkyscape-115";
    const CALL_TO_CHAOS: &str = "stinkyscape-150";
    const IMMUNE: &str = "stand-in (1) 4/4 Immune to Spells";

    fn i21_of(arrives: bool) -> Vec<String> {
        let library = json!([VANILLA, VANILLA, VANILLA, VANILLA, VANILLA, VANILLA]);
        let before = scenario(json!({
            "active": "p2",
            "p1": { "field": [IMMUNE], "library": library },
            "p2": { "library": library },
        }));
        let id = before.unit_at(PlayerId::P1, 1).id;
        let after = scenario(json!({
            "active": "p2",
            "p1": { "library": library },
            "p2": { "library": library },
        }));
        let mut monitor = create_invariant_monitor(before.state());
        monitor.before(before.state(), PlayerId::P2, &ActionBody::EndTurn);
        let mut events = vec![event(json!({
            "type": "hookResolving",
            "sourceId": "r4599004-source",
            "defId": CALL_TO_CHAOS,
            "controller": "p2",
            "hook": "cry",
        }))];
        if arrives {
            events.push(event(json!({
                "type": "summoned",
                "player": "p2",
                "instanceId": "r4599004-scornboi",
                "defId": SCORNBOI,
                "row": "units",
                "lane": 2,
            })));
        }
        events.push(event(json!({ "type": "exiled", "instanceId": id, "defId": IMMUNE, "owner": "p1" })));
        let check = [RunSpan::game(2..3, GameStep::StateCheck)];
        push_stream(RunStream::from_markers(&after.state().seed, &events).with_spans(if arrives {
            &check
        } else {
            &[]
        }));
        monitor
            .after(&events, after.state())
            .into_iter()
            .filter(|finding| finding.starts_with("I21"))
            .collect()
    }

    #[test]
    fn r4599004_scornboi_arriving_and_gone_in_a_spell_s_run_exiles_as_the_board_and_i21_allows_it() {
        assert_eq!(i21_of(true), no_violations());
        let found = i21_of(false);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains(CALL_TO_CHAOS), "{}", found[0]);
    }
}

// R5262000, R3546002 (I16): FvH #100 grants GIGA to a graveyard card, the size it takes as it next enters the field. R78's reset takes every grant held on the field as it leaves, so a GIGA a graveyard card holds was granted there and I16 keeps it (#5222); any other keyword there is field state left behind. An exiled graveyard card keeps it, R215 resetting only a card reaching a pile from a hand or library (fuzz gate seed 82).
mod r5262000_i16_a_giga_granted_in_a_graveyard {
    use super::*;

    fn found_in(pile: &str, granted: &[&str]) -> Vec<String> {
        let mut p2 = json!({});
        p2[pile] = json!([VANILLA]);
        let mut g = scenario(json!({ "p2": p2 }));
        let id = g.pile(PlayerId::P2, pile)[0].id.clone();
        find_instance_mut(g.state_mut(), &id).expect("the graveyard card").granted_keywords =
            granted.iter().map(|kind| json_as::<Keyword>(json!({ "kind": kind }))).collect();
        let mut monitor = create_invariant_monitor(g.state());
        monitor.after(&[], g.state())
    }

    #[test]
    fn r5262000_i16_keeps_a_giga_granted_in_a_graveyard_and_carried_on_to_an_exile_pile() {
        for pile in ["graveyard", "exile"] {
            assert_eq!(found_in(pile, &["GIGA"]), no_violations(), "{pile}");
        }
    }

    #[test]
    fn r5262000_i16_still_finds_any_other_keyword_on_a_graveyard_or_exiled_card() {
        for pile in ["graveyard", "exile"] {
            for granted in [&["Taunt"][..], &["GIGA", "Taunt"][..]] {
                let found = found_in(pile, granted);
                assert_eq!(found.len(), 1, "{pile} {granted:?}: {found:?}");
                assert!(found[0].contains("I16 field state off the field"), "{}", found[0]);
            }
        }
    }
}
