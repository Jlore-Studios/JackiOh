//! SPEC §8.12 S+ #38 Arc (R8853001, R1420; R3554006, R3559001, R81, R384, R430, R386, R1857003, R5382015, R3543000,
//! R767000, R482, R5691005). Activate `damage` uses a turn (R384, R1857003). Target: a Unit on either side
//! and row, never Arc, not offered with none (R81, R430, R3559001). Chain lightning (R3554006): `damage2` to
//! the chosen Unit, then random jumps to an unhit adjacent Unit (next lane or backrow behind) until none is
//! left, so the connected row is hit once each whatever the draws; draws come from the game's Rng, and the
//! chain may reach Arc. Numbers are the declared ones (R386), read through `param`.

use jackioh_engine::effects::chain_lightning;
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-038";

/// "Activate 2": 2 uses on the base face, a label and no param (R384, R482, R1857003).
const USES: i32 = 2;
/// "Activate 5": 5 uses on the Radiant face.
const RADIANT_USES: i32 = 5;

fn arc(uses: i32) -> Script {
    let activation = ActivationDecl {
        id: "arc".into(),
        label: "Deal damage to a Unit, chaining to adjacent Units".into(),
        uses: ActivationUses::Count(uses),
        cost: None,
        // "a Unit": either side, never Arc itself (R3559001), never a hero.
        targets: vec![TargetDecl::target(
            1,
            1,
            json!({ "side": "any", "of": ["unit"], "excludeSelf": true }),
        )],
        modes: vec![],
        // R430: nothing to name, nothing to offer.
        can_activate: Some(condition_hook(|c| {
            PLAYER_IDS
                .iter()
                .any(|&player| active_units_of(c.state, player).iter().any(|unit| unit.id != c.self_.id))
        })),
        has: None,
        run: hook(|ctx| {
            // A declaration with no legal pick is passed (R81): no Unit chosen, nothing struck.
            if ctx.targets.is_empty() {
                return Vec::new();
            }
            vec![chain_lightning(json_as(
                json!({ "to": { "of": "chosen" }, "amount": param(&*ctx, "damage2") }),
            ))]
        }),
    };
    Script {
        activations: vec![activation],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: arc(USES),
        radiant: arc(RADIANT_USES),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::subsystems::activate::activate_actions_for;
    use crate::testing::*;

    const TOUGH: &str = "stand-in (1) 0/40";
    const FLYING: &str = "stand-in (1) 0/40 Flying";

    /// R5691005.
    const DAMAGE: i32 = 1;
    const RADIANT_DAMAGE: i32 = 2;
    const RADIANT_HEALTH: i32 = 4;
    const SEEDS: usize = 20;

    fn at(target: &str) -> Value {
        json!({ "ability": "arc", "targets": pick::id(target) })
    }

    fn board(radiant: bool, seed: &str, lane: i32, p1: Value, p2: Value) -> Scenario {
        let mut field = vec![json!({ "def": ID, "radiant": radiant, "lane": lane })];
        field.extend(p1.as_array().cloned().unwrap_or_default());
        weapon_board(seed, json!({ "field": field }), json!({ "field": p2 }))
    }

    fn offers(s: &Scenario) -> usize {
        activate_actions_for(s.state(), P1, s.card(ID)).len()
    }

    fn damage(s: &Scenario, id: &str) -> i32 {
        s.card(id).damage
    }

    #[test]
    fn r3554006_the_chain_stays_on_the_hit_side() {
        crate::register_all();
        for radiant in [false, true] {
            let amount = if radiant { RADIANT_DAMAGE } else { DAMAGE };
            for seed in 0..SEEDS {
                for hit_side in [P1, P2] {
                    // Arc stands in lane 5, cut off from p1's Toughs in lanes 1 to 3 by the empty lane 4.
                    let mut s = board(
                        radiant,
                        &format!("s038-side-{radiant}-{hit_side}-{seed}"),
                        5,
                        json!([
                            { "def": TOUGH, "lane": 1 },
                            { "def": TOUGH, "lane": 2 },
                            { "def": TOUGH, "lane": 3 },
                        ]),
                        json!([TOUGH, TOUGH, TOUGH]),
                    );
                    let other_side = if hit_side == P1 { P2 } else { P1 };
                    let hit: Vec<String> = (1..=3).map(|lane| s.unit_at(hit_side, lane).id).collect();
                    let spared: Vec<String> = (1..=3).map(|lane| s.unit_at(other_side, lane).id).collect();
                    s.activate(ID, at(&hit[1]));
                    for id in &hit {
                        assert_eq!(damage(&s, id), amount, "radiant {radiant}, {hit_side}'s row is hit");
                    }
                    for id in &spared {
                        assert_eq!(
                            damage(&s, id),
                            0,
                            "radiant {radiant}: the chain never jumps to {other_side}"
                        );
                    }
                    assert_eq!(damage(&s, ID), 0, "radiant {radiant}: Arc stands apart");
                }
            }
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r3554006_the_chain_hits_the_whole_row_once_each() {
            for seed in 0..SEEDS {
                let mut s = board(
                    false,
                    &format!("s038-row-{seed}"),
                    1,
                    json!([]),
                    json!([
                        { "def": TOUGH, "lane": 1 },
                        { "def": TOUGH, "lane": 2 },
                        { "def": TOUGH, "lane": 3 },
                        { "def": TOUGH, "lane": 5 },
                    ]),
                );
                let lanes: Vec<String> = [1, 2, 3, 5].map(|lane| s.unit_at(P2, lane).id).to_vec();
                s.activate(ID, at(&lanes[1]));
                for id in &lanes[..3] {
                    assert_eq!(damage(&s, id), DAMAGE, "lanes 1 to 3 are hit once each");
                }
                assert_eq!(damage(&s, &lanes[3]), 0, "lane 5 is cut off by the empty lane 4");
            }
        }

        #[test]
        fn r3554006_the_chain_jumps_to_the_backrow_behind() {
            let mut s = weapon_board(
                "s038-backrow",
                json!({ "field": [{ "def": ID, "lane": 1 }] }),
                json!({ "field": [
                    { "def": TOUGH, "lane": 1 },
                    { "def": FLYING, "row": "backrow", "lane": 1 },
                    { "def": FLYING, "row": "backrow", "lane": 4 },
                ] }),
            );
            let (front, back, far) = (s.unit_at(P2, 1).id, s.backrow(P2, 1).expect("the backrow Unit").id, s.backrow(P2, 4).expect("the far one").id);
            s.activate(ID, at(&front));
            assert_eq!(damage(&s, &front), DAMAGE);
            assert_eq!(damage(&s, &back), DAMAGE, "the backrow behind is the next jump");
            assert_eq!(damage(&s, &far), 0, "a backrow Unit in a lane with no neighbour in reach is not");
        }

        #[test]
        fn r3559001_it_never_targets_itself_nor_is_offered_alone() {
            let s = board(false, "s038-alone", 1, json!([]), json!([]));
            assert_eq!(offers(&s), 0, "no Unit but Arc itself: nothing to name");
            let s = board(false, "s038-one", 1, json!([]), json!([TOUGH]));
            assert_eq!(offers(&s), 1, "one enemy Unit, one offer");
            let own = s.card(ID).id.clone();
            let named: Vec<Selection> = activate_actions_for(s.state(), P1, s.card(ID))
                .into_iter()
                .flat_map(|action| action.targets.unwrap_or_default())
                .collect();
            assert!(!named.contains(&Selection::Instance { instance_id: own }));
        }

        #[test]
        fn r3559001_arc_cannot_be_its_own_target() {
            let mut s = board(false, "s038-self", 1, json!([]), json!([TOUGH]));
            let own = s.card(ID).id.clone();
            s.expect_refused(|s| s.activate(ID, at(own.as_str())));
            assert_eq!(damage(&s, own.as_str()), 0);
        }

        #[test]
        fn r3559001_it_may_name_a_unit_of_its_own_side_and_no_hero() {
            let mut s = board(false, "s038-ally", 1, json!([{ "def": TOUGH, "lane": 3 }]), json!([TOUGH]));
            let ally = s.unit_at(P1, 3).id;
            s.expect_refused(|s| {
                s.activate(ID, json!({ "ability": "arc", "targets": [{ "pick": "hero", "player": "p2" }] }))
            });
            s.activate(ID, at(&ally));
            assert_eq!(damage(&s, &ally), DAMAGE, "an ally takes it");
            assert_eq!(damage(&s, ID), 0, "lane 3 is not beside lane 1");
        }

        #[test]
        fn r3554006_the_chain_may_reach_arc_itself() {
            let mut s = board(false, "s038-reach", 1, json!([{ "def": TOUGH, "lane": 2 }]), json!([]));
            let ally = s.unit_at(P1, 2).id;
            s.activate(ID, at(&ally));
            assert_eq!(damage(&s, &ally), DAMAGE);
            assert_eq!(damage(&s, ID), DAMAGE, "Arc stands beside it, so the chain jumps onto Arc");
        }

        #[test]
        fn r384_it_activates_twice_a_turn_and_no_third_time() {
            let mut s = board(false, "s038-twice", 1, json!([]), json!([TOUGH]));
            let enemy = s.unit_at(P2, 1).id;
            s.activate(ID, at(&enemy));
            assert_eq!(offers(&s), 1, "one use left");
            s.activate(ID, at(&enemy));
            assert_eq!(offers(&s), 0);
            s.expect_refused(|s| s.activate(ID, at(&enemy)));
            assert_eq!(damage(&s, &enemy), 2 * DAMAGE);
            next_turn_of(&mut s, P1);
            assert_eq!(offers(&s), 1, "the uses come back");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r384_it_activates_five_times_a_turn_and_no_sixth() {
            let mut s = board(true, "s038-five", 1, json!([]), json!([TOUGH]));
            let enemy = s.unit_at(P2, 1).id;
            for done in 1..=RADIANT_USES {
                assert_eq!(offers(&s), 1, "use {done} is offered");
                s.activate(ID, at(&enemy));
            }
            assert_eq!(offers(&s), 0);
            s.expect_refused(|s| s.activate(ID, at(&enemy)));
            assert_eq!(damage(&s, &enemy), RADIANT_USES * RADIANT_DAMAGE);
        }

        #[test]
        fn r3554006_it_chains_as_the_base_face_does() {
            let mut s = board(
                true,
                "s038-radiant-row",
                1,
                json!([]),
                json!([TOUGH, TOUGH, TOUGH]),
            );
            let lanes: Vec<String> = (1..=3).map(|lane| s.unit_at(P2, lane).id).collect();
            s.activate(ID, at(&lanes[0]));
            for id in &lanes {
                assert_eq!(damage(&s, id), RADIANT_DAMAGE);
            }
        }

        #[test]
        fn its_health_is_doubled() {
            let s = board(true, "s038-health", 1, json!([]), json!([]));
            let view = s.stats(ID);
            assert_eq!((view.attack, view.health), (0, RADIANT_HEALTH));
        }
    }
}
