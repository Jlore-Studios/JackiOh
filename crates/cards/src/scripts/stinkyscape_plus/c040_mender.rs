//! SPEC §8.12 S+ #40 Mender (R3556002, R5510000; R62, R1420, R3828000, R767000).
//! No Flexible (R3828000): it keeps to its backrow as any Field Spell does. At the end of its
//! controller's turn (R62) it heals their Units in its lane or a lane beside it (R3556002) to full
//! (`heal` with `toFull`); Radiant then grants each Divine Shield (as S+ #13's).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-040";

const REACH: i32 = 1;

fn adjacent(ctx: &EffectContext<'_>, self_: &CardInstance) -> Vec<String> {
    let lanes = lanes_of(self_);
    active_units_of(ctx.state, ctx.controller)
        .into_iter()
        .filter(|unit| {
            lanes_of(unit)
                .iter()
                .any(|lane| lanes.iter().any(|mine| (lane - mine).abs() <= REACH))
        })
        .map(|unit| unit.id.clone())
        .collect()
}

fn mender(radiant: bool) -> Script {
    Script {
        end_of_turn: Some(hook(move |ctx| {
            let Some(self_) = ctx.self_.clone() else {
                return vec![];
            };
            let mut effects = Vec::new();
            for id in adjacent(ctx, &self_) {
                effects.push(heal(json_as(
                    json!({ "target": { "of": "instance", "instanceId": id }, "toFull": true }),
                )));
                if radiant {
                    effects.push(grant_keyword(json_as(json!({
                        "target": { "of": "instance", "instanceId": id },
                        "keyword": { "kind": "Divine Shield" },
                    }))));
                }
            }
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: mender(false),
        radiant: mender(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const BODY: &str = "stand-in (1) 4/4 R12/12";

    fn mended(radiant: bool, seed: &str) -> Scenario {
        mended_at(radiant, seed, 2)
    }

    fn mended_at(radiant: bool, seed: &str, zone: i32) -> Scenario {
        let mut s = weapon_board(
            seed,
            json!({
                "mana": 10,
                "hand": [{ "def": ID, "radiant": radiant }],
                "field": [BODY, BODY, BODY, BODY],
                "library": filler(6),
            }),
            json!({
                "field": [BODY],
                "library": filler(6),
            }),
        );
        s.play(ID, json!({ "zone": zone }));
        s
    }

    fn wound_all(s: &mut Scenario) {
        for player in [P1, P2] {
            for lane in 1..=4 {
                if let Some(unit) = s.unit(player, lane) {
                    let id = unit.id.clone();
                    run_as(
                        s,
                        jackioh_engine::effects::damage(json_as(json!({
                            "to": { "of": "instance", "instanceId": id },
                            "amount": 2,
                        }))),
                        P1,
                    );
                }
            }
        }
    }

    fn damaged(s: &Scenario, player: PlayerId, lane: i32) -> i32 {
        let id = s.unit(player, lane).expect("a Unit there").id;
        let view = s.stats(id.as_str());
        view.max_health - view.health
    }

    fn shielded(s: &Scenario, id: &str) -> bool {
        s.stats(id).keywords.iter().any(|keyword| keyword.kind() == KeywordKind::DivineShield)
    }

    /// R5510000: both faces print the reach R3556002 gives, never a bare "adjacent Units" (§3.1's same-row neighbors).
    #[test]
    fn r5510000_both_faces_name_its_lane_and_the_lanes_beside_it() {
        let def = crate::card_def(ID);
        for (face, text) in [("base", def.base.text), ("radiant", def.radiant.text)] {
            assert!(
                text.starts_with("End of turn: Heal your Units in this lane and adjacent lanes to full"),
                "{face}: {text}"
            );
            assert!(!text.contains("adjacent Units"), "{face}: {text}");
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r3556002_end_of_turn_heals_its_controllers_units_in_its_lane_and_beside_it() {
            let mut s = mended(false, "s40-heal");
            wound_all(&mut s);
            // Lane 2's Mender: its controller's lanes 1-3 heal, lane 4 and the enemy across do not.
            s.end_turn();
            for lane in 1..=3 {
                assert_eq!(damaged(&s, P1, lane), 0, "p1's lane {lane} healed to full");
            }
            assert_eq!(damaged(&s, P1, 4), 2, "p1's lane 4 is no adjacent Unit");
            assert_eq!(damaged(&s, P2, 1), 2, "the enemy across is no adjacent Unit");
        }

        #[test]
        fn r3556002_reaches_one_lane_either_side_of_its_own_wherever_it_stands() {
            let mut s = mended_at(false, "s40-lane-4", 4);
            wound_all(&mut s);
            // Lane 4's Mender reaches lanes 3 to 5: lanes 1 and 2 are two and three lanes off.
            s.end_turn();
            assert_eq!(damaged(&s, P1, 3), 0, "p1's lane 3 healed to full");
            assert_eq!(damaged(&s, P1, 4), 0, "p1's lane 4 healed to full");
            for lane in 1..=2 {
                assert_eq!(damaged(&s, P1, lane), 2, "p1's lane {lane} is no adjacent Unit");
            }
        }

        #[test]
        fn r3556002_not_on_the_opponents_end_of_turn() {
            let mut s = mended(false, "s40-turns");
            next_turn_of(&mut s, P2);
            wound_all(&mut s);
            s.end_turn();
            assert_eq!(damaged(&s, P1, 1), 2, "the opponent's end of turn heals nothing");
            assert_eq!(damaged(&s, P1, 2), 2, "the opponent's end of turn heals nothing");
        }

        #[test]
        fn base_shields_no_one() {
            crate::register_all();
            let mut s = mended(false, "s40-no-shield");
            wound_all(&mut s);
            s.end_turn();
            for player in [P1, P2] {
                for lane in 1..=5 {
                    if let Some(unit) = s.unit(player, lane) {
                        assert!(
                            !shielded(&s, unit.id.as_str()),
                            "{player}'s lane {lane} has no Divine Shield"
                        );
                    }
                }
            }
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r3556002_radiant_also_gives_them_divine_shield() {
            let mut s = mended(true, "s40-radiant");
            wound_all(&mut s);
            s.end_turn();
            for lane in 1..=3 {
                assert_eq!(damaged(&s, P1, lane), 0, "p1's lane {lane} healed to full");
                let id = s.unit(P1, lane).expect("a Unit there").id;
                assert!(shielded(&s, id.as_str()), "p1's lane {lane} has Divine Shield");
            }
            let far = s.unit(P1, 4).expect("a Unit there").id;
            assert!(!shielded(&s, far.as_str()), "p1's lane 4 has no Divine Shield");
        }

        #[test]
        fn r3556002_radiant_spares_the_enemy_unit_in_a_lane_it_reaches() {
            crate::register_all();
            let mut s = mended(true, "s40-radiant-enemy");
            wound_all(&mut s);
            // Lane 2's Mender reaches lanes 1 to 3; p2's Unit in lane 1 is the opponent's, so it is neither
            // healed nor shielded.
            s.end_turn();
            let enemy = s.unit(P2, 1).expect("p2's Unit").id;
            assert_eq!(damaged(&s, P2, 1), 2, "the enemy neighbour is not healed");
            assert!(!shielded(&s, enemy.as_str()), "the enemy neighbour has no Divine Shield");
        }
    }
}
