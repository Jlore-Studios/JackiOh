//! R7167000: a forced attack (SPEC §4.2's last paragraph, R53) that happens spends its attacker's exertion
//! as a declared attack does (§4.1, §4.2 step 4), and still happens whatever the unit has left.

use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::combat::{big_body, deft_duelist, plain, windfurier};
use crate::rules::fixtures::harness::{
    act, board, live, live_mut, past_the_mulligans, put_at, sink_for, slot,
};

const SPENT_REFUSAL: &str = "that unit has already acted this turn";

/// R3550001: "can attack N times per turn" with N = 3, a 3/30 so it outlives its trades.
const THRICE: &str = "fe-thrice";
const THRICE_ATTACKS: i32 = 3;

/// `harness::setup_catalog`'s cards (through `board`) plus `THRICE`, on this thread only.
fn register_thrice() {
    let mut defs: CardDefs = registered_catalog().clone();
    defs.insert(
        THRICE.to_string(),
        json_as(json!({
            "id": THRICE,
            "index": "71670",
            "name": "Thrice (forced exertion fixture)",
            "set": "Core",
            "type": "Unit",
            "tags": [],
            "rarity": "Common",
            "token": false,
            "cost": 1,
            "base": { "attack": 3, "health": 30, "keywords": [], "text": "Can attack three times per turn" },
            "radiant": { "attack": 6, "health": 60, "keywords": [], "text": "Can attack three times per turn" },
        })),
    );
    register_catalog(defs);
    let thrice = || Script {
        static_flags: Some(StaticFlags {
            attacks_per_turn: Some(THRICE_ATTACKS),
            ..StaticFlags::default()
        }),
        ..Script::default()
    };
    let mut scripts: IndexMap<String, CardScripts> = registered_scripts().clone();
    scripts.insert(
        THRICE.to_string(),
        CardScripts {
            base: thrice(),
            radiant: thrice(),
        },
    );
    register_scripts(scripts);
}

fn on_unit(instance: &CardInstance) -> AttackTarget {
    AttackTarget::Unit {
        instance: instance.clone(),
    }
}

/// `declare_attack` on a Unit, both read live: the refusal, if any.
fn declare(sink: &mut EngineSink<'_>, attacker_id: &str, target_id: &str) -> Option<String> {
    let attacker = live(sink.state, attacker_id);
    let target = on_unit(&live(sink.state, target_id));
    declare_attack(sink, &attacker, &target)
        .err()
        .map(|error| error.message)
}

/// `force_attack` on a Unit, both read live.
fn force(sink: &mut EngineSink<'_>, attacker_id: &str, target_id: &str) {
    let attacker = live(sink.state, attacker_id);
    let target = on_unit(&live(sink.state, target_id));
    force_attack(sink, &attacker, &target);
}

fn forced_declarations(events: &[GameEvent]) -> Vec<(String, String)> {
    collect_events!(
        events,
        GameEvent::AttackDeclared { attacker_id, target_id, forced: true, .. } => {
            (attacker_id.clone(), target_id.clone())
        },
    )
}

fn exertion(attacked: bool, switched: bool, attacks: Option<i32>) -> Exertion {
    Exertion {
        attacked,
        switched,
        attacks,
    }
}

fn can_switch(state: &GameState, id: &str) -> Option<String> {
    let unit = live(state, id);
    let to = position_after_switch(&unit);
    why_cannot_switch(state, &unit, to, true)
        .err()
        .map(|error| error.message)
}

mod r7167000_a_forced_attack_counts_as_its_attackers_attack {
    use super::*;

    #[test]
    fn r7167000_a_unit_that_already_attacked_still_makes_a_forced_attack_and_fights() {
        let mut state = board("r7167000-attacked");
        let attacker = put_at(&mut state, &big_body.id, slot(P1, Row::Units, 1)); // 5/10
        let first = put_at(&mut state, &plain.id, slot(P2, Row::Units, 1)); // 3/3
        let second = put_at(&mut state, &big_body.id, slot(P2, Row::Units, 2)); // 5/10

        let mut sink = sink_for(&mut state);
        assert_eq!(declare(&mut sink, &attacker.id, &first.id), None);
        assert_eq!(
            live(sink.state, &attacker.id).exertion,
            exertion(true, false, None)
        );
        assert_eq!(
            declare(&mut sink, &attacker.id, &second.id),
            Some(SPENT_REFUSAL.to_string())
        );

        // Spent, it is still made to attack, and the two fight as ever.
        force(&mut sink, &attacker.id, &second.id);
        assert_eq!(
            forced_declarations(sink.events),
            vec![(attacker.id.clone(), second.id.clone())]
        );
        assert_eq!(live(sink.state, &second.id).damage, 5);
        assert_eq!(live(sink.state, &attacker.id).damage, 3 + 5);
        // It stays spent: nothing counts past its one attack.
        assert_eq!(
            live(sink.state, &attacker.id).exertion,
            exertion(true, false, None)
        );
    }

    #[test]
    fn r7167000_a_summoning_sick_unit_without_rush_still_makes_a_forced_attack() {
        let mut state = board("r7167000-sick");
        let sick = put_at(&mut state, &plain.id, slot(P1, Row::Units, 1)); // 3/3
        let target = put_at(&mut state, &big_body.id, slot(P2, Row::Units, 1)); // 5/10
        let turn = state.turn;
        live_mut(&mut state, &sick.id).summoned_turn = Some(turn);
        assert_eq!(
            why_cannot_attack(
                &state,
                &live(&state, &sick.id),
                &on_unit(&live(&state, &target.id))
            )
            .err()
            .map(|error| error.message),
            Some("that unit is summoning sick".to_string())
        );

        let mut sink = sink_for(&mut state);
        force(&mut sink, &sick.id, &target.id);
        assert_eq!(
            forced_declarations(sink.events),
            vec![(sick.id.clone(), target.id.clone())]
        );
        assert_eq!(live(sink.state, &target.id).damage, 3);
        assert_ne!(
            live(sink.state, &sick.id).zone.z(),
            ZoneName::Field,
            "the strike back killed it"
        );
        assert_eq!(
            live(sink.state, &target.id).exertion,
            exertion(false, false, None)
        );
    }

    #[test]
    fn r7167000_a_summoning_sick_unit_that_survives_its_forced_attack_has_spent_its_exertion() {
        let mut state = board("r7167000-sick-survives");
        let sick = put_at(&mut state, &big_body.id, slot(P1, Row::Units, 1)); // 5/10
        let target = put_at(&mut state, &plain.id, slot(P2, Row::Units, 1)); // 3/3
        let turn = state.turn;
        live_mut(&mut state, &sick.id).summoned_turn = Some(turn);

        let mut sink = sink_for(&mut state);
        force(&mut sink, &sick.id, &target.id);
        assert_ne!(live(sink.state, &target.id).zone.z(), ZoneName::Field);
        assert_eq!(live(sink.state, &sick.id).exertion, exertion(true, false, None));
        assert!(!has_exertion(
            sink.state,
            &live(sink.state, &sick.id),
            ExertionKind::Attack
        ));
    }

    #[test]
    fn r7167000_r636_a_windfury_unit_has_one_declared_attack_left_after_a_forced_one() {
        let mut state = board("r7167000-windfury");
        let windy = put_at(&mut state, &windfurier.id, slot(P1, Row::Units, 1)); // 3/10 Windfury
        let targets: Vec<CardInstance> = (1..=4)
            .map(|lane| put_at(&mut state, &big_body.id, slot(P2, Row::Units, lane)))
            .collect();
        // It outlives four strikes back.
        live_mut(&mut state, &windy.id).buffs.health = 20;

        let mut sink = sink_for(&mut state);
        force(&mut sink, &windy.id, &targets[0].id);
        // The first of its two: the two-flag shape, as a first declared attack leaves it (R636).
        assert_eq!(live(sink.state, &windy.id).exertion, exertion(true, false, None));
        assert!(has_exertion(
            sink.state,
            &live(sink.state, &windy.id),
            ExertionKind::Attack
        ));
        assert_eq!(declare(&mut sink, &windy.id, &targets[1].id), None);
        assert_eq!(
            live(sink.state, &windy.id).exertion,
            exertion(true, false, Some(2))
        );
        assert_eq!(
            declare(&mut sink, &windy.id, &targets[2].id),
            Some(SPENT_REFUSAL.to_string())
        );

        // Both spent, a forced attack still happens and counts no third.
        force(&mut sink, &windy.id, &targets[3].id);
        assert_eq!(live(sink.state, &targets[3].id).damage, 3);
        assert_eq!(
            live(sink.state, &windy.id).exertion,
            exertion(true, false, Some(2))
        );
    }

    #[test]
    fn r7167000_r3550001_a_unit_with_n_attacks_has_n_minus_one_left() {
        let mut state = board("r7167000-thrice");
        register_thrice();
        let thrice = put_at(&mut state, THRICE, slot(P1, Row::Units, 1));
        let targets: Vec<CardInstance> = (1..=5)
            .map(|lane| put_at(&mut state, &big_body.id, slot(P2, Row::Units, lane)))
            .collect();
        assert_eq!(
            attacks_per_turn(&state, &live(&state, &thrice.id)),
            THRICE_ATTACKS
        );

        let mut sink = sink_for(&mut state);
        force(&mut sink, &thrice.id, &targets[0].id);
        assert_eq!(live(sink.state, &thrice.id).exertion, exertion(true, false, None));
        // N − 1 declared attacks left.
        for (made, target) in targets[1..THRICE_ATTACKS as usize].iter().enumerate() {
            assert_eq!(declare(&mut sink, &thrice.id, &target.id), None);
            assert_eq!(
                live(sink.state, &thrice.id).exertion.attacks,
                Some(made as i32 + 2)
            );
        }
        assert_eq!(
            declare(&mut sink, &thrice.id, &targets[3].id),
            Some(SPENT_REFUSAL.to_string())
        );
        force(&mut sink, &thrice.id, &targets[4].id);
        assert_eq!(live(sink.state, &targets[4].id).damage, 3);
        assert_eq!(
            live(sink.state, &thrice.id).exertion.attacks,
            Some(THRICE_ATTACKS),
            "nothing counts past the allowance"
        );
    }

    #[test]
    fn r7167000_a_forced_attack_step_2_stops_or_whose_target_is_gone_spends_nothing() {
        let mut state = board("r7167000-nothing");
        let barred = put_at(&mut state, &big_body.id, slot(P1, Row::Units, 1));
        let ally = put_at(&mut state, &big_body.id, slot(P1, Row::Units, 2));
        let first = put_at(&mut state, &big_body.id, slot(P1, Row::Units, 3));
        let second = put_at(&mut state, &big_body.id, slot(P1, Row::Units, 4));
        let evasive = put_at(&mut state, &plain.id, slot(P2, Row::Units, 1));
        live_mut(&mut state, &evasive.id)
            .granted_keywords
            .push(Keyword::Evasive);
        let frail = put_at(&mut state, &plain.id, slot(P2, Row::Units, 2)); // 3/3

        let mut sink = sink_for(&mut state);
        // §4.2 step 2: an Evasive Unit is attacked by nothing, forced or not (R3543002).
        force(&mut sink, &barred.id, &evasive.id);
        // R173: a forced attack is made on an enemy; an ally is passed over.
        force(&mut sink, &ally.id, &barred.id);
        // R96: the first kills the target, so the second never attacks.
        let attackers = [live(sink.state, &first.id), live(sink.state, &second.id)];
        let at_frail = on_unit(&live(sink.state, &frail.id));
        force_attacks_on(&mut sink, &attackers, &at_frail, None);

        assert_eq!(
            forced_declarations(sink.events),
            vec![(first.id.clone(), frail.id.clone())]
        );
        for unused in [&barred, &ally, &second] {
            assert_eq!(
                live(sink.state, &unused.id).exertion,
                exertion(false, false, None),
                "{} attacked nothing",
                unused.id
            );
        }
        assert_eq!(live(sink.state, &first.id).exertion, exertion(true, false, None));
    }

    #[test]
    fn r7167000_r49_a_forced_attacker_cannot_switch_unless_it_has_deft() {
        let mut state = board("r7167000-switch");
        let plain_unit = put_at(&mut state, &big_body.id, slot(P1, Row::Units, 1));
        let deft = put_at(&mut state, &deft_duelist.id, slot(P1, Row::Units, 2)); // 4/3 Charge, Deft
        let target = put_at(&mut state, &big_body.id, slot(P2, Row::Units, 1)); // 5/10
        live_mut(&mut state, &deft.id).buffs.health = 10;
        assert_eq!(can_switch(&state, &plain_unit.id), None);

        let mut sink = sink_for(&mut state);
        force(&mut sink, &plain_unit.id, &target.id);
        force(&mut sink, &deft.id, &target.id);
        assert_eq!(forced_declarations(sink.events).len(), 2);
        // §4.1: one exertion, an attack or a switch: the forced attack took it.
        assert_eq!(
            can_switch(sink.state, &plain_unit.id),
            Some(SPENT_REFUSAL.to_string())
        );
        // R49: Deft keeps its switch beside its attack.
        assert_eq!(can_switch(sink.state, &deft.id), None);
        assert!(!has_exertion(
            sink.state,
            &live(sink.state, &deft.id),
            ExertionKind::Attack
        ));
    }

    #[test]
    fn r7167000_a_forced_attack_on_the_opponents_turn_leaves_the_exertion_fresh_at_its_controllers_start() {
        let mut state = past_the_mulligans("r7167000-off-turn");
        let unit = put_at(&mut state, &big_body.id, slot(P1, Row::Units, 1));
        let target = put_at(&mut state, &plain.id, slot(P2, Row::Units, 1));
        let player = state.active;
        state = act(&state, json!({ "type": "endTurn", "playerId": player }));
        assert_eq!(state.active, P2);

        {
            let mut sink = sink_for(&mut state);
            force(&mut sink, &unit.id, &target.id);
            assert_eq!(
                forced_declarations(sink.events),
                vec![(unit.id.clone(), target.id.clone())]
            );
        }
        // It spends on the opponent's turn what it would on its controller's own.
        assert_eq!(live(&state, &unit.id).exertion, exertion(true, false, None));

        state = act(&state, json!({ "type": "endTurn", "playerId": "p2" }));
        assert_eq!(state.active, P1);
        let unit = live(&state, &unit.id);
        assert_eq!(unit.exertion, exertion(false, false, None));
        assert!(has_exertion(&state, &unit, ExertionKind::Attack));
    }
}
