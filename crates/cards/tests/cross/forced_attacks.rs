//! Forced attacks and whose side their target is on, and when a run is over (SPEC §4.2, §6.3 Forced
//! attack, R53, R96, R173, R174). Found by the polish-4 edge-case hunt (https://github.com/Jlore-Studios/JackiOh/blob/ed35dcedf54153a081e84ed58e126bc6d7c44a4d/docs/polish/4-edge-cases.md,
//! lenses L1 and L5).
//!  - R173: a forced attack is made on an enemy. When #86 "Miss" Mrow dies to #9 Moths to the
//!    Flame's strike back and its Death steals Moths, the rest of the run is on Moths's new side and
//!    does not attack it; radiant #60 Bear Honeypot's tokens do not attack a played unit on their
//!    own side, #52 Silly Silas summoned for them by his script through v0.6.8d (R3837000; since issue
//!    #4353 he stays with his player, R4353025).
//!  - R174: a run stops once its target has left the field, even when Reborn puts it straight back;
//!    and (round 4, lens L2) an attacker the run named that died in an earlier combat of the run and
//!    is back through Reborn is passed over, like one that is gone (R96).
//!  - R1202, R1849005: when Moths forces #91 Windfast at it inside S #157 The Gauntlet, the stand-in
//!    summoned outside the Gauntlet makes no attack, and the base face bounces it all the same.
//!
//! Test paths: SURFACE §4.1, §8.

use jackioh_engine::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

const VANILLA: &str = "core-008";
const MOTHS: &str = "core-009";
const STOCKPILE: &str = "core-005";
const TIMMY: &str = "core-011";
const HIT_JOB: &str = "core-016";
const SILAS: &str = "core-052";
const HONEYPOT: &str = "core-060";
const RIGHT_HOUSE: &str = "core-003";
const MROW: &str = "core-086";
const BIG_FELINOR: &str = "core-043";
const SURGERY: &str = "core-063";
const FIENDER: &str = "core-092";
const LIBRARY: [&str; 6] = [VANILLA; 6];

use super::scenario;

/// R767000: `run` with #52 Silly Silas folding under his script kept for v0.6.8d, whose base face is
/// summoned for the opponent (R3837000); since issue #4353 the build's stays with its player (R4353025).
fn under_silas_v0_6_8b<T>(run: impl FnOnce() -> T) -> T {
    jackioh_cards::register_all();
    let (_, _, kept) = jackioh_cards::KEPT_SCRIPTS
        .iter()
        .find(|(id, version, _)| *id == SILAS && *version == "v0.6.8d")
        .expect("Silly Silas's v0.6.8d script is kept");
    let shipped: &'static jackioh_engine::ShippedCatalog =
        Box::leak(Box::new(jackioh_engine::ShippedCatalog::new(
            "kept",
            jackioh_cards::CATALOG.clone(),
            indexmap::IndexMap::from([(SILAS.to_string(), kept())]),
        )));
    jackioh_engine::with_shipped(Some(shipped), run)
}

#[derive(Clone, Debug, PartialEq)]
struct Declared {
    attacker_id: String,
    target_id: String,
    forced: bool,
}

fn declared(events: &[GameEvent]) -> Vec<Declared> {
    events
        .iter()
        .filter_map(|event| match event {
            GameEvent::AttackDeclared {
                attacker_id,
                target_id,
                forced,
                ..
            } => Some(Declared {
                attacker_id: attacker_id.clone(),
                target_id: target_id.clone(),
                forced: *forced,
            }),
            _ => None,
        })
        .collect()
}

mod r173_a_forced_attack_is_made_on_an_enemy {
    use super::*;

    #[test]
    fn r173_once_moths_to_the_flame_is_stolen_by_the_attackers_side_mid_run_the_rest_of_the_run_does_not_attack_it_8_9_86()
     {
        let mut g = scenario(json!({
            // Arbitrary seed: no pool or random roll decides this test (audited under #848).
            "seed": "hunt-cw-moths-mrow",
            "p1": { "hand": [VANILLA], "field": [{ "def": MOTHS, "lane": 3 }], "library": [TIMMY, TIMMY] },
            "p2": { "hand": [VANILLA], "field": [{ "def": MROW, "lane": 1 }, { "def": VANILLA, "lane": 2 }], "library": [TIMMY] },
        }));
        let moths = g.unit_at(P1, 3);
        let mrow = g.unit_at(P2, 1);
        let vanilla = g.unit_at(P2, 2);

        // Mrow goes first and dies to the strike back; its Death takes control of the unit that destroyed it
        // — Moths — for p2 (R361).
        g.start_turn();
        g.expect_in_zone(&mrow.id, "graveyard");
        assert_eq!(g.card(&moths.id).controller, P2);

        // Moths is p2's own unit now, so p2's Mr. Vanilla is passed over in silence (R96's way).
        let attackers: Vec<String> = declared(g.events())
            .into_iter()
            .map(|event| event.attacker_id)
            .collect();
        assert_eq!(attackers, vec![mrow.id.clone()]);
        assert_eq!(g.card(&vanilla.id).damage, 0);
        g.expect_stats(&moths.id, json!({ "health": 13 }));
    }

    #[test]
    fn r173_r3837000_radiant_bear_honeypots_tokens_do_not_attack_a_played_unit_that_lands_on_their_own_side_8_60_52()
     {
        under_silas_v0_6_8b(|| {
            let mut g = scenario(json!({
                "p1": { "hand": [SILAS, VANILLA], "mana": 10 },
                "p2": { "hand": [VANILLA], "backrow": [{ "def": HONEYPOT, "radiant": true, "lane": 3, "faceUp": false }] },
            }));

            // p1 plays Silas, who is summoned for p2 (R3837000) and rotates left along p2's row: p2's (§3.1).
            let silas = g.card(SILAS).clone();
            g.play(&silas.id, json!({ "zone": 5, "modes": ["left"] }));
            assert_eq!(g.card(&silas.id).controller, P2);
            assert!(matches!(
                g.card(&silas.id).zone,
                Zone::Field {
                    player: P2,
                    row: Row::Units,
                    ..
                }
            ));

            assert!(
                g.events()
                    .iter()
                    .any(|event| matches!(event, GameEvent::TrapFired { .. }))
            );
            let at_silas: Vec<Declared> = declared(g.events())
                .into_iter()
                .filter(|event| event.target_id == silas.id)
                .collect();
            assert_eq!(at_silas, Vec::<Declared>::new());
            g.expect_in_zone(&silas.id, "field");
            assert_eq!(g.card(&silas.id).damage, 0);
        });
    }
}

mod r174_a_forced_run_and_a_target_that_left_the_field {
    use super::*;

    #[test]
    fn r174_r53_r83_a_forced_run_stops_once_its_target_has_left_the_field_even_though_reborn_brings_it_back()
    {
        let mut g = scenario(json!({
            "seed": "hunt-cw-reborn-run",
            "active": "p2",
            "p1": { "backrow": [{ "def": HONEYPOT, "radiant": true, "faceUp": false, "lane": 3 }] },
            "p2": { "hand": [RIGHT_HOUSE, STOCKPILE], "library": [TIMMY, HIT_JOB] },
        }));

        g.play(RIGHT_HOUSE, json!({ "zone": 1 }));

        assert_eq!(
            declared(g.events()).iter().filter(|event| event.forced).count(),
            2
        );
        assert_eq!(
            g.events()
                .iter()
                .filter(|event| matches!(event, GameEvent::Destroyed { .. }))
                .count(),
            1
        );
        let defender = g.unit_at(P2, 1);
        assert_eq!(defender.def_id, RIGHT_HOUSE);
        g.expect_stats(&defender.id, json!({ "health": 1 }));
    }

    #[test]
    fn r174_r96_r83_a_felinor_fiender_that_dies_mid_run_to_moths_to_the_flame_and_comes_back_through_reborn_does_not_attack_in_that_run()
     {
        let setup = |seed: &str| {
            let g = scenario(json!({
                "seed": seed,
                "active": "p2",
                "turn": 10,
                "p1": { "field": [{ "def": MOTHS, "lane": 1 }], "hand": [STOCKPILE], "library": LIBRARY },
                "p2": {
                    "hand": [SURGERY, STOCKPILE],
                    // Big Felinor feeds the Fiender's layer 2 (§10.4) and dies to Moths' strike back; the
                    // Fiender's damage is then more than it has without it.
                    "field": [
                        { "def": BIG_FELINOR, "lane": 1, "damage": 9 },
                        { "def": FIENDER, "lane": 2, "damage": 12 },
                    ],
                    "library": LIBRARY,
                },
            }));
            let fiender = g.unit_at(P2, 2);
            (g, fiender)
        };
        let surgery_on = |g: &mut Scenario, fiender: &CardInstance| {
            g.play(
                SURGERY,
                json!({ "targets": [{ "pick": "instance", "instanceId": fiender.id }] }),
            );
            g.stats(&fiender.id)
                .keywords
                .iter()
                .map(Keyword::kind)
                .collect::<Vec<KeywordKind>>()
        };
        // Plastic Surgery's random keyword for the Fiender is rolled from §6.1's pool (R21), and every
        // keyword added to it moves the roll: search for a seed where it is Reborn.
        let seed = seed_where("surgery-reborn-fiender", |seed| {
            let (mut g, fiender) = setup(seed);
            surgery_on(&mut g, &fiender).contains(&KeywordKind::Reborn)
        });
        let (mut g, fiender) = setup(&seed);
        let kinds = surgery_on(&mut g, &fiender);
        assert!(kinds.contains(&KeywordKind::Reborn));

        // p1's start of turn: every p2 unit attacks Moths, in lane order (R53). Big Felinor dies in
        // its combat, the Fiender dies in the check after it and comes back at 1 health (§4.5 step 4).
        g.end_turn();
        let back = g.events().iter().position(
            |event| matches!(event, GameEvent::Summoned { instance_id, .. } if *instance_id == fiender.id),
        );
        let Some(back) = back else {
            panic!("the Fiender should come back through Reborn (a summoned event)");
        };

        // The body that came back is a new arrival (R83, R174): the run named the unit that died, so
        // the body is passed over like any attacker that is gone (R96), and stands at 1 health.
        let by_fiender: Vec<Declared> = declared(&g.events()[back..])
            .into_iter()
            .filter(|event| event.attacker_id == fiender.id)
            .collect();
        assert_eq!(by_fiender, Vec::<Declared>::new());
        g.expect_in_zone(&fiender.id, "field");
        assert_eq!(g.card(&fiender.id).reborn_spent, Some(true));
        g.expect_stats(&fiender.id, json!({ "health": 1 }));
    }
}

mod r1202_a_forced_substitute_keeps_to_the_attack_rules {
    use super::*;

    const GAUNTLET: &str = "stinkyscape-157"; // The Gauntlet: the middle three lanes fight only each other
    const WINDFAST: &str = "meditative-091"; // Windfast: a hand Unit makes each of its attacks

    #[test]
    fn r1202_r1849005_a_substitute_landing_outside_the_gauntlet_does_not_attack_moths_inside_it() {
        let mut g = scenario(json!({
            "seed": "r1202-gauntlet",
            "p1": {
                "mana": 10,
                "hand": [GAUNTLET, VANILLA, STOCKPILE],
                "field": [{ "def": WINDFAST, "lane": 2 }],
                "library": [TIMMY, TIMMY],
            },
            "p2": {
                "hand": [STOCKPILE],
                "field": [{ "def": MOTHS, "lane": 3 }],
                "library": [TIMMY, TIMMY],
            },
        }));
        // p1's one Unit in hand, so the stand-in's pick draws no random number (R129).
        let stand_in = g
            .hand(P1)
            .into_iter()
            .find(|card| card.def_id == VANILLA)
            .expect("Mr. Vanilla in p1's hand");
        let moths = g.unit_at(P2, 3);
        let windfast = g.unit_at(P1, 2);
        g.play(GAUNTLET, json!({ "zone": 1 }));
        // p2's start of turn: Moths forces Windfast, both inside the Gauntlet; the stand-in lands in the
        // leftmost open zone, lane 1, outside it, from which it may not attack Moths.
        g.end_turn();
        let events = g.last_events().to_vec();
        assert_eq!(declared(&events), Vec::new(), "no attack is declared");
        assert!(
            events.iter().any(|event| matches!(
                event,
                GameEvent::Summoned { instance_id, lane: 1, .. } if *instance_id == stand_in.id
            )),
            "the stand-in was summoned into lane 1"
        );
        assert!(
            events.iter().any(
                |event| matches!(event, GameEvent::Bounced { instance_id, .. } if *instance_id == stand_in.id)
            ),
            "the base face bounced it"
        );
        assert_eq!(g.card(&moths.id).damage, 0, "Moths was not struck");
        assert_eq!(
            g.card(&windfast.id).damage,
            0,
            "Windfast neither strikes nor is struck"
        );
        g.expect_in_zone(&stand_in.id, "hand");
    }
}
