//! M #97.4 Mega Church (SPEC §8.8 row 97.4, §6.3, §10.5; R13, R15, R33, R65, R81, R90, R101, R171,
//! R282, R360, R384, R396, R1282, R4205000).
//! WIDE-TRIBUTE, a static flag the legal Tribute sets read: besides your own Units, every permanent
//! acting on either side (unit tops, backrow cards, face-down ones, cost public R33; never a dormant
//! card, R13) of cost 1 or less (R65; an X card its X, R396) may pay, each worth 1. The set is minimal
//! (R101), travels in the play (R81), and the payment is §10.5 step 2's Sacrifice; hand cards never
//! pay and the Church stays with its player (R360). R101 lists every minimal set (R90), up to 15,504
//! with twenty permanents, so the builder measures the legal actions and the AI's budget on a full
//! board. Activate (R384) steals one declared enemy permanent (§6.3; the same lane if free, else the
//! first free zone, R15, else destroyed, R4205000; R171), the Radiant face making it Radiant (R282).

use jackioh_engine::effects::steal;
use jackioh_engine::prelude::*;

pub const ID: &str = "meditative-097-4";

const TRIBUTE_COST: i32 = 5;

const TRIBUTE_CHEAP: i32 = 1;

const USES: i32 = 1;

fn church(radiant: bool) -> Script {
    let activation = ActivationDecl {
        id: "church-steal".to_string(),
        label: "Steal an enemy permanent".to_string(),
        uses: ActivationUses::Count(USES),
        cost: None,
        targets: vec![TargetDecl::target(
            1,
            1,
            json!({
                "side": "enemy",
                "of": ["unit", "backrow"]
            }),
        )],
        modes: vec![],
        can_activate: None,
        has: None,
        // R282, R4205000: the Radiant face's "Make it Radiant" lands only on a card the steal took.
        run: hook(move |_ctx| vec![steal(json_as(json!({ "target": { "of": "chosen" }, "radiant": radiant })))]),
    };

    Script {
        static_flags: Some(StaticFlags {
            tribute: Some(TRIBUTE_COST),
            tribute_cheap: Some(TRIBUTE_CHEAP),
            ..StaticFlags::default()
        }),
        activations: vec![activation],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: church(false),
        radiant: church(true),
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, script};
    use crate::js;
    use jackioh_engine::testkit::*;

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;

    const FILLER: &str = "core-010"; // Rapid Replenish: a Spell
    const SPARE: &str = "core-005"; // Stockpile: library spare
    const CHEAP_UNIT: &str = "core-008"; // Mr. Vanilla
    const DEAR_UNIT: &str = "stand-in (4) 7/7 Armor 7 R14/14 Armor 7, Reborn";
    const CHEAP_SPELL: &str = "core-041"; // Sheepish: a Trap
    const VANILLA: &str = "core-008";
    const SHEEP: &str = "core-t-sheep"; // Sheep Token: Worth 2 Tributes
    const LAR: &str = "classicplus-076"; // Brother Lar: Death: summon a Brother Ping
    const PING: &str = "classicplus-076-1";
    const TWO_COST: &str = "core-056"; // Jilliax

    #[test]
    fn is_a_3_cost_unit_token_printed_rare() {
        crate::register_all();
        let def = crate::card_def(ID);
        assert_eq!(def.id, "meditative-097-4");
        assert_eq!(js(&def.cost), json!(3));
        assert!(def.token);
        assert_eq!(def.printed_rarity, Some(PrintedRarity::Rare));
        assert_eq!(
            [
                js(&def.base.attack),
                js(&def.base.health),
                js(&def.radiant.attack),
                js(&def.radiant.health)
            ],
            [json!(0), json!(5), json!(0), json!(10)]
        );
        assert_eq!(js(&def.base.keywords), json!([{ "kind": "Can't attack" }]));
        assert_eq!(
            js(&def.radiant.keywords),
            json!([{ "kind": "Can't attack" }, { "kind": "Divine Shield" }])
        );
        let s = script();
        assert_eq!(s.base.static_flags.as_ref().and_then(|f| f.tribute), Some(5));
        assert_eq!(
            s.base.static_flags.as_ref().and_then(|f| f.tribute_cheap),
            Some(1)
        );
    }

    mod base {
        use super::*;

        #[test]
        fn r1282_pays_mixed_5_card_payment_to_each_owner_s_graveyard_and_church_stays_its_player_s() {
            let mut s = crate::scenario(json!({
                "p1": {
                    "field": [
                        { "def": CHEAP_UNIT, "lane": 1 },
                        { "def": CHEAP_UNIT, "lane": 2 },
                        { "def": CHEAP_UNIT, "lane": 3 },
                    ],
                    "hand": [ID, FILLER],
                    "library": [SPARE, SPARE],
                    "mana": 10
                },
                "p2": {
                    "field": [
                        { "def": CHEAP_UNIT, "lane": 1 },
                    ],
                    "backrow": [
                        { "def": CHEAP_SPELL, "lane": 1 },
                    ],
                    "hand": [FILLER],
                    "library": [SPARE, SPARE],
                },
            }));

            let p1_u1 = s.unit(P1, 1).unwrap().id.clone();
            let p1_u2 = s.unit(P1, 2).unwrap().id.clone();
            let p1_u3 = s.unit(P1, 3).unwrap().id.clone();
            let p2_u1 = s.unit(P2, 1).unwrap().id.clone();
            let p2_b1 = s.backrow(P2, 1).unwrap().id.clone();

            let tributes = vec![
                p1_u1.clone(),
                p1_u2.clone(),
                p1_u3.clone(),
                p2_u1.clone(),
                p2_b1.clone(),
            ];

            s.play(ID, json!({ "zone": 1, "tributes": tributes }));

            assert_eq!(s.unit(P1, 1).unwrap().def_id, ID);
            assert_eq!(s.unit(P1, 1).unwrap().controller, P1);

            let p1_gy: Vec<String> = s
                .state()
                .players
                .p1
                .graveyard
                .iter()
                .map(|c| c.id.clone())
                .collect();
            assert!(p1_gy.contains(&p1_u1));
            assert!(p1_gy.contains(&p1_u2));
            assert!(p1_gy.contains(&p1_u3));

            let p2_gy: Vec<String> = s
                .state()
                .players
                .p2
                .graveyard
                .iter()
                .map(|c| c.id.clone())
                .collect();
            assert!(p2_gy.contains(&p2_u1));
            assert!(p2_gy.contains(&p2_b1));
        }

        #[test]
        fn r1282_dear_or_dormant_card_is_neither_offered_nor_accepted() {
            let mut s = crate::scenario(json!({
                "p1": {
                    "field": [
                        { "def": CHEAP_UNIT, "lane": 1 },
                        { "def": CHEAP_UNIT, "lane": 2 },
                        { "def": CHEAP_UNIT, "lane": 3 },
                        { "def": CHEAP_UNIT, "lane": 4 },
                    ],
                    "hand": [ID, FILLER],
                    "library": [SPARE, SPARE],
                    "mana": 10
                },
                "p2": {
                    "field": [
                        { "def": DEAR_UNIT, "lane": 1 }, // cost 4 > 1!
                    ],
                    "hand": [FILLER],
                    "library": [SPARE, SPARE],
                },
            }));

            let p2_dear = s.unit(P2, 1).unwrap().id.clone();
            let p1_u1 = s.unit(P1, 1).unwrap().id.clone();
            let p1_u2 = s.unit(P1, 2).unwrap().id.clone();
            let p1_u3 = s.unit(P1, 3).unwrap().id.clone();
            let p1_u4 = s.unit(P1, 4).unwrap().id.clone();

            s.expect_refused(|s| {
                s.play(
                    ID,
                    json!({ "lane": 5, "tributes": [p1_u1, p1_u2, p1_u3, p1_u4, p2_dear] }),
                )
            });
        }

        #[test]
        fn r1282_activate_steals_once_a_turn() {
            let mut s = crate::scenario(json!({
                "p1": {
                    "field": [{ "def": ID, "lane": 1 }],
                    "hand": [FILLER],
                    "library": [SPARE, SPARE],
                },
                "p2": {
                    "field": [{ "def": VANILLA, "lane": 2 }],
                    "hand": [FILLER],
                    "library": [SPARE, SPARE],
                },
            }));

            let enemy_unit = s.unit(P2, 2).unwrap().id.clone();

            s.activate(
                ID,
                json!({ "targets": [{ "pick": "instance", "instanceId": enemy_unit }] }),
            );

            let stolen = s.unit(P1, 2).expect("unit stole into lane 2");
            assert_eq!(stolen.id, enemy_unit);
            assert_eq!(stolen.controller, P1);

            s.expect_refused(|s| {
                s.activate(
                    ID,
                    json!({ "targets": [{ "pick": "instance", "instanceId": enemy_unit }] }),
                )
            });
        }
        fn offered_sets(s: &Scenario) -> Vec<Vec<String>> {
            s.plays_of(ID)
                .into_iter()
                .filter_map(|action| match action {
                    ActionBody::Play { tributes: Some(set), .. } => Some(set),
                    _ => None,
                })
                .collect()
        }

        fn four_and(p2: Value) -> Scenario {
            crate::register_all();
            let mut p2 = p2;
            p2["hand"] = json!([FILLER]);
            p2["library"] = json!([SPARE, SPARE]);
            crate::scenario(json!({
                "p1": {
                    "field": [CHEAP_UNIT, CHEAP_UNIT, CHEAP_UNIT, CHEAP_UNIT],
                    "hand": [ID, FILLER],
                    "library": [SPARE, SPARE],
                    "mana": 10
                },
                "p2": p2,
            }))
        }

        fn own_four(s: &Scenario) -> Vec<String> {
            (1..=4).map(|lane| s.unit(P1, lane).unwrap().id).collect()
        }

        #[test]
        fn r1282_a_face_down_permanent_pays() {
            let mut s = four_and(json!({ "backrow": [{ "def": CHEAP_SPELL, "faceUp": false }] }));
            let trap = s.backrow(P2, 1).unwrap().id;
            let mut tributes = own_four(&s);
            tributes.push(trap.clone());
            s.play(ID, json!({ "zone": 5, "tributes": tributes }));
            s.expect_in_zone(&trap, "graveyard");
            assert_eq!(s.unit(P1, 5).unwrap().def_id, ID);
        }

        #[test]
        fn r1282_a_sheep_is_worth_2() {
            let mut s = crate::scenario(json!({
                "p1": {
                    "field": [SHEEP, CHEAP_UNIT, CHEAP_UNIT, CHEAP_UNIT, CHEAP_UNIT],
                    "hand": [ID, FILLER],
                    "library": [SPARE, SPARE],
                    "mana": 10
                },
                "p2": { "hand": [FILLER], "library": [SPARE, SPARE] },
            }));
            let sheep = s.unit(P1, 1).unwrap().id;
            for set in offered_sets(&s) {
                assert_eq!(set.len(), if set.contains(&sheep) { 4 } else { 5 }, "{set:?}");
            }
            let tributes: Vec<String> = (1..=4).map(|lane| s.unit(P1, lane).unwrap().id).collect();
            s.play(ID, json!({ "zone": 1, "tributes": tributes }));
            s.expect_in_zone(&sheep, "gone");
            assert_eq!(s.unit(P1, 5).unwrap().def_id, CHEAP_UNIT, "one Unit kept");
        }

        #[test]
        fn r1282_each_payment_is_a_sacrifice_its_death_runs() {
            // The enemy Brother Lar (1): Death summons a Brother Ping.
            let mut s = four_and(json!({ "field": [LAR, DEAR_UNIT] }));
            let lar = s.unit(P2, 1).unwrap().id;
            let mut tributes = own_four(&s);
            tributes.push(lar.clone());
            s.play(ID, json!({ "zone": 5, "tributes": tributes }));
            s.expect_in_zone(&lar, "graveyard");
            assert!(
                (1..=5).any(|lane| s.unit(P2, lane).is_some_and(|unit| unit.def_id == PING)),
                "the sacrificed Brother Lar's Death ran"
            );
        }

        #[test]
        fn r1282_a_dormant_card_never_pays() {
            let s = four_and(json!({
                "field": [CHEAP_UNIT, { "def": DEAR_UNIT, "stack": true }],
                "backrow": [CHEAP_SPELL],
            }));
            let dormant = s.state().players[P2].units[0]
                .iter()
                .flatten()
                .find(|card| card.def_id == CHEAP_UNIT)
                .map(|card| card.id.clone())
                .expect("the dormant (1) Unit under the pile");
            let sets = offered_sets(&s);
            assert!(!sets.is_empty());
            assert!(
                sets.iter().all(|set| !set.contains(&dormant)),
                "never the dormant card"
            );
        }

        #[test]
        fn r1282_a_hand_card_never_pays() {
            let s = crate::scenario(json!({
                "p1": {
                    "field": [CHEAP_UNIT, CHEAP_UNIT, CHEAP_UNIT, CHEAP_UNIT],
                    "hand": [ID, CHEAP_UNIT, FILLER],
                    "library": [SPARE, SPARE],
                    "mana": 10
                },
                "p2": { "field": [CHEAP_UNIT], "hand": [CHEAP_UNIT, FILLER], "library": [SPARE, SPARE] },
            }));
            let hand: Vec<String> = s
                .hand(P1)
                .into_iter()
                .chain(s.hand(P2))
                .filter(|card| card.def_id == CHEAP_UNIT)
                .map(|card| card.id)
                .collect();
            let sets = offered_sets(&s);
            assert!(!sets.is_empty());
            assert!(sets.iter().all(|set| set.iter().all(|id| !hand.contains(id))));
        }

        #[test]
        fn r1282_legal_actions_on_a_full_board_offers_every_minimal_set() {
            // Twenty (1) permanents: C(20, 5) = 15,504 sets, less C(15, 5) = 3,003 that free none of
            // p1's full unit zones: 12,501, every one listed. The AI's cut to its budget is proved in
            // crates/ai/tests/ai/search.rs.
            crate::register_all();
            let row = |def: &str| json!(vec![def; 5]);
            let s = crate::scenario(json!({
                "p1": {
                    "field": row(CHEAP_UNIT),
                    "backrow": row(CHEAP_SPELL),
                    "hand": [ID],
                    "library": [SPARE, SPARE],
                    "mana": 10
                },
                "p2": {
                    "field": row(CHEAP_UNIT),
                    "backrow": row(CHEAP_SPELL),
                    "hand": [FILLER],
                    "library": [SPARE, SPARE]
                },
            }));
            let sets = offered_sets(&s);
            let mut distinct: Vec<Vec<String>> = sets
                .into_iter()
                .map(|mut set| {
                    set.sort();
                    set
                })
                .collect();
            distinct.sort();
            distinct.dedup();
            assert_eq!(distinct.len(), 15_504 - 3_003);
            assert!(distinct.iter().all(|set| set.len() == 5));
        }

        #[test]
        fn r15_r4205000_with_no_free_zone_the_stolen_permanent_is_destroyed() {
            let mut s = crate::scenario(json!({
                "p1": {
                    "field": [ID, VANILLA, VANILLA, VANILLA, VANILLA],
                    "hand": [FILLER],
                    "library": [SPARE, SPARE],
                },
                "p2": {
                    "field": [{ "def": VANILLA, "lane": 2 }],
                    "hand": [FILLER],
                    "library": [SPARE, SPARE],
                },
            }));
            let enemy = s.unit(P2, 2).unwrap().id;
            s.activate(
                ID,
                json!({ "targets": [{ "pick": "instance", "instanceId": enemy }] }),
            );
            // No zone of p1's is free: it is destroyed where it stands, into p2's graveyard (R15, R4205000).
            assert_eq!(s.unit(P2, 2), None);
            s.expect_in_zone(enemy.as_str(), "graveyard");
            assert!(s.pile(P2, "graveyard").iter().any(|card| card.id == enemy));
        }

        #[test]
        fn r1282_cheap_reads_through_param() {
            let mut s = four_and(json!({ "field": [TWO_COST] }));
            let two = s.unit(P2, 1).unwrap().id;
            assert!(offered_sets(&s).iter().all(|set| !set.contains(&two)));
            assert_eq!(crate::upgrade_number(&mut s, ID, "cheap"), 2);
            assert!(offered_sets(&s).iter().any(|set| set.contains(&two)));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r1282_radiant_face_has_divine_shield_and_makes_stolen_card_radiant() {
            let mut s = crate::scenario(json!({
                "p1": {
                    "field": [{ "def": ID, "radiant": true, "lane": 1 }],
                    "hand": [FILLER],
                    "library": [SPARE, SPARE],
                },
                "p2": {
                    "field": [{ "def": VANILLA, "lane": 2 }],
                    "hand": [FILLER],
                    "library": [SPARE, SPARE],
                },
            }));

            let church = s.card(ID).clone();
            assert!(
                s.stats(&church)
                    .keywords
                    .iter()
                    .any(|k| k.kind() == KeywordKind::DivineShield),
                "Radiant church has Divine Shield"
            );

            let enemy_unit = s.unit(P2, 2).unwrap().id.clone();
            assert!(!s.unit(P2, 2).unwrap().radiant, "initially not radiant");

            s.activate(
                ID,
                json!({ "targets": [{ "pick": "instance", "instanceId": enemy_unit }] }),
            );

            let stolen = s.unit(P1, 2).expect("unit stole into lane 2");
            assert_eq!(stolen.id, enemy_unit);
            assert_eq!(stolen.controller, P1);
            assert!(stolen.radiant, "stolen card became Radiant");
        }

        #[test]
        fn r4205000_radiant_with_no_room_destroys_the_permanent_and_makes_nothing_radiant() {
            let mut s = crate::scenario(json!({
                "p1": {
                    "field": [{ "def": ID, "radiant": true, "lane": 1 }, VANILLA, VANILLA, VANILLA, VANILLA],
                    "hand": [FILLER],
                    "library": [SPARE, SPARE],
                },
                "p2": {
                    "field": [{ "def": VANILLA, "lane": 2 }],
                    "hand": [FILLER],
                    "library": [SPARE, SPARE],
                },
            }));
            let enemy = s.unit(P2, 2).unwrap().id;

            s.activate(
                ID,
                json!({ "targets": [{ "pick": "instance", "instanceId": enemy }] }),
            );

            assert_eq!(s.unit(P2, 2), None);
            s.expect_in_zone(enemy.as_str(), "graveyard");
            assert!(!s.card(enemy.as_str()).radiant, "it was not taken, so it is made nothing");
            assert!(!s.events().iter().any(
                |event| matches!(event, GameEvent::RadiantSet { instance_id, .. } if *instance_id == enemy)
            ));
        }
    }
}
