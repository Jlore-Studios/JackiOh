//! R53: a forced attack is a combat like a declared one, so every damage keyword and rider its Units carry
//! applies to its hits: Lifesteal (§4.4 step 8), Poisonous (step 7), "damage also Burns N" and "Toxic N"
//! (R3540002) and "damage dealt also Burns" (R4783001), on the attacker's blow and on the strike back alike.
//! Each forced path is run: `force_attack` (a card's forced attack), `force_attacks_on` (Moths to the
//! Flame), `force_attacks_random` (Classic #78), the melee (R1848005) and `attack_down_lane` (VG #149 The
//! Kraken, VG #189 Blackclaw, R7770000) at both turns' ends.

use jackioh_engine::effects::{AttackDownLaneArgs, TargetSpec, attack_down_lane};
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::burn_toxic::*;
use crate::rules::fixtures::harness::{Bench, apply, id_at, live};

/// A (0) 3/20 with Lifesteal.
const LEECH: &str = "stand-in (0) 3/20 Lifesteal";
/// A (0) 1/20 with Poisonous.
const ADDER: &str = "stand-in (0) 1/20 Poisonous";
/// p1's hero before any heal, well under its maximum.
const HURT: i32 = 10;

/// Each way a Unit is made to attack.
#[derive(Clone, Copy, Debug)]
enum Forced {
    /// `force_attack`: a card's "this attacks that" (`forced_attack`, R5238012).
    One,
    /// `force_attacks_on`: "your Units attack it" (Moths to the Flame).
    On,
    /// `force_attacks_random` among enemy Units, the one there (Classic #78).
    Random,
    /// `attack_down_lane`, the effect The Kraken and Blackclaw run (R7770000).
    DownLane,
}

const EVERY_PATH: [Forced; 4] = [Forced::One, Forced::On, Forced::Random, Forced::DownLane];

/// p1's turn, `mine` in p1's lane 1 and `theirs` in p2's lane 1, p1's hero at `HURT`; no turn ends itself.
fn duel(seed: &str, mine: &str, theirs: &str) -> Scenario {
    register_burn_toxic_fixtures();
    let mut s = scenario(json!({
        "seed": seed,
        "active": "p1",
        "p1": { "field": [{ "def": mine, "lane": 1 }], "library": [PLAIN, PLAIN, PLAIN, PLAIN] },
        "p2": { "field": [{ "def": theirs, "lane": 1 }], "library": [PLAIN, PLAIN, PLAIN, PLAIN] },
    }));
    for player in [P1, P2] {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s.state_mut().players[P1].hero.health = HURT;
    s.state_mut().players[P2].hero.health = HURT;
    s
}

/// p1's lane-1 Unit made to attack p2's lane-1 Unit by `path`.
fn force(s: &mut Scenario, path: Forced) {
    let attacker = live(s.state(), id_at(s, P1, 1));
    let defender = live(s.state(), id_at(s, P2, 1));
    let target = AttackTarget::Unit {
        instance: defender.clone(),
    };
    let mut bench = Bench::new(s.state());
    let state = s.state_mut();
    match path {
        Forced::One => bench.run(state, |sink| force_attack(sink, &attacker, &target)),
        Forced::On => bench.run(state, |sink| {
            force_attacks_on(sink, std::slice::from_ref(&attacker), &target, None);
        }),
        Forced::Random => bench.run(state, |sink| {
            force_attacks_random(sink, &attacker, AttackAmong::EnemyUnits, 1, None);
        }),
        Forced::DownLane => apply(
            &mut bench,
            state,
            Some(&attacker),
            HookOptions {
                controller: Some(P1),
                ..Default::default()
            },
            vec![attack_down_lane(AttackDownLaneArgs {
                attacker: TargetSpec::SelfCard,
            })],
        ),
    }
}

fn hero_health(s: &Scenario, player: PlayerId) -> i32 {
    s.state().players[player].hero.health
}

fn gone(s: &Scenario, id: &str) -> bool {
    find_instance(s.state(), id).is_none_or(|card| card.zone.z() != ZoneName::Field)
}

#[test]
fn r53_a_forced_lifesteal_attacker_heals_its_hero_by_what_it_dealt() {
    for path in EVERY_PATH {
        let mut s = duel("r53-forced-lifesteal", LEECH, PLAIN);
        let plain = id_at(&s, P2, 1);
        force(&mut s, path);
        assert_eq!(s.card(&plain).damage, 3, "{path:?}: the hit landed");
        assert_eq!(hero_health(&s, P1), HURT + 3, "{path:?}: Lifesteal healed p1");
    }
}

#[test]
fn r53_a_forced_poisonous_attacker_destroys_the_unit_it_damages() {
    for path in EVERY_PATH {
        let mut s = duel("r53-forced-poisonous", ADDER, PLAIN);
        let plain = id_at(&s, P2, 1);
        force(&mut s, path);
        assert!(gone(&s, &plain), "{path:?}: Poisonous destroyed the 2/20");
    }
}

#[test]
fn r53_r3540002_a_forced_attackers_burn_and_toxic_riders_land_on_a_survivor() {
    for path in EVERY_PATH {
        let mut s = duel("r53-forced-burn", MACE, PLAIN);
        let plain = id_at(&s, P2, 1);
        force(&mut s, path);
        assert_eq!(
            query::burn_on(s.card(&plain)),
            BT_RIDER,
            "{path:?}: Damage also Burns"
        );

        let mut s = duel("r53-forced-toxic", VENOM, PLAIN);
        let plain = id_at(&s, P2, 1);
        force(&mut s, path);
        assert_eq!(
            query::toxic_on(s.card(&plain)),
            BT_RIDER,
            "{path:?}: Damage also applies Toxic"
        );
    }
}

#[test]
fn r53_r4783001_a_forced_attackers_damage_dealt_also_burns() {
    for path in EVERY_PATH {
        let mut s = duel("r53-forced-magma", MAGMA, PLAIN);
        let plain = id_at(&s, P2, 1);
        force(&mut s, path);
        assert_eq!(s.card(&plain).damage, 4, "{path:?}: the hit landed");
        assert_eq!(
            query::burn_on(s.card(&plain)),
            4,
            "{path:?}: Burn of what it dealt"
        );
    }
}

#[test]
fn r53_r3540003_a_forced_attackers_conversion_turns_its_hit_into_burn_or_toxic() {
    for path in EVERY_PATH {
        let mut s = duel("r53-forced-volcanic", VOLCANIC, PLAIN);
        let plain = id_at(&s, P2, 1);
        force(&mut s, path);
        assert_eq!(
            s.card(&plain).damage,
            0,
            "{path:?}: Damage dealt Burns deals nothing"
        );
        assert_eq!(
            query::burn_on(s.card(&plain)),
            4,
            "{path:?}: and Burns it instead"
        );

        let mut s = duel("r53-forced-noxious", NOXIOUS, PLAIN);
        let plain = id_at(&s, P2, 1);
        force(&mut s, path);
        assert_eq!(
            query::toxic_on(s.card(&plain)),
            4,
            "{path:?}: Damage dealt is Toxic"
        );
    }
}

/// The target of a forced attack still strikes back (R53), with its own keywords and riders.
#[test]
fn r53_the_strike_back_on_a_forced_attacker_keeps_its_keywords_and_riders() {
    for path in EVERY_PATH {
        let mut s = duel("r53-strike-back-poisonous", PLAIN, ADDER);
        let plain = id_at(&s, P1, 1);
        force(&mut s, path);
        assert!(
            gone(&s, &plain),
            "{path:?}: the Poisonous defender destroyed its attacker"
        );

        let mut s = duel("r53-strike-back-lifesteal", PLAIN, LEECH);
        force(&mut s, path);
        assert_eq!(
            hero_health(&s, P2),
            HURT + 3,
            "{path:?}: the defender's Lifesteal healed p2"
        );

        let mut s = duel("r53-strike-back-burn", PLAIN, MAGMA);
        let plain = id_at(&s, P1, 1);
        force(&mut s, path);
        assert_eq!(
            query::burn_on(s.card(&plain)),
            4,
            "{path:?}: the defender's Damage dealt also Burns"
        );
    }
}

/// A forced attack on a hero: Lifesteal heals and the riders land on the hero, as a declared one's do.
#[test]
fn r53_a_forced_attack_on_the_hero_keeps_lifesteal_and_the_riders() {
    for (mine, check) in [
        (LEECH, "lifesteal"),
        (MAGMA, "burn dealt"),
        (MACE, "burn"),
        (VENOM, "toxic"),
    ] {
        for down_lane in [false, true] {
            register_burn_toxic_fixtures();
            let mut s = scenario(json!({
                "seed": "r53-forced-hero",
                "active": "p1",
                "p1": { "field": [{ "def": mine, "lane": 1 }], "library": [PLAIN, PLAIN, PLAIN, PLAIN] },
                "p2": { "library": [PLAIN, PLAIN, PLAIN, PLAIN] },
            }));
            s.state_mut().players[P1].hero.health = HURT;
            let attacker = live(s.state(), id_at(&s, P1, 1));
            let mut bench = Bench::new(s.state());
            if down_lane {
                apply(
                    &mut bench,
                    s.state_mut(),
                    Some(&attacker),
                    HookOptions {
                        controller: Some(P1),
                        ..Default::default()
                    },
                    vec![attack_down_lane(AttackDownLaneArgs {
                        attacker: TargetSpec::SelfCard,
                    })],
                );
            } else {
                bench.run(s.state_mut(), |sink| {
                    force_attack(sink, &attacker, &AttackTarget::Hero { player: P2 });
                });
            }
            let at = format!("{check}, down lane {down_lane}");
            match check {
                "lifesteal" => assert_eq!(hero_health(&s, P1), HURT + 3, "{at}"),
                "burn dealt" => assert_eq!(query::hero_burn_of(s.state(), P2), 4, "{at}"),
                "burn" => assert_eq!(query::hero_burn_of(s.state(), P2), BT_RIDER, "{at}"),
                _ => assert_eq!(query::hero_toxic_of(s.state(), P2), BT_RIDER, "{at}"),
            }
        }
    }
}

/// R1848005's melee is forced attacks too: a Poisonous fighter destroys what it hits, and Lifesteal heals.
#[test]
fn r53_r1848005_the_melees_forced_attacks_keep_lifesteal_and_poisonous() {
    let mut s = duel("r53-melee", LEECH, ADDER);
    let (leech, adder) = (id_at(&s, P1, 1), id_at(&s, P2, 1));
    let mut bench = Bench::new(s.state());
    bench.run(s.state_mut(), |sink| run_melee(sink, 1));
    // One attack between the two, either way round: the Poisonous one's blow or strike back destroys the
    // Lifesteal one, whose own blow heals p1 by 3.
    assert!(gone(&s, &leech), "Poisonous destroyed the Lifesteal fighter");
    assert_eq!(hero_health(&s, P1), HURT + 3, "and its Lifesteal healed p1");
    assert_eq!(s.card(&adder).damage, 3);
}
