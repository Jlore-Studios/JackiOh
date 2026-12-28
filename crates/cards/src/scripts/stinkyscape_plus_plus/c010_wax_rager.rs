//! SPEC §8.15 S++ #10 Wax Rager (R64, R2197004, R5686000, R2206000).
//! Death summons another, chain-marked as Trigor.

use jackioh_engine::prelude::*;

use crate::live_counts::{on_field, once, remembers_this_turn};

pub const ID: &str = "stinkyscapeplusplus-010";

/// The memory key a Wax Rager's Death sets on the one it summons, holding the turn.
const CHAIN_MARK: &str = "waxRagerChain";

fn chained(state: &GameState, this: &CardInstance) -> bool {
    this.memory.get(CHAIN_MARK).and_then(Value::as_i64) == Some(i64::from(state.turn))
}

/// R8855000: spent on a Wax Rager a Death made this turn, whose own Death makes none.
fn chain(radiant: bool) -> PreviewHook {
    let label = if radiant { "Summon a Radiant Wax Rager" } else { "Summon a Wax Rager" };
    on_field(move |ctx| [once(label, remembers_this_turn(ctx, CHAIN_MARK))])
}

fn wax_rager(radiant: bool) -> Script {
    Script {
        death: Some(hook(move |ctx| {
            let Some(this) = ctx.self_.clone() else {
                return vec![];
            };
            if chained(ctx.state, &this) {
                return vec![];
            }
            let turn = ctx.state.turn;
            vec![summon(json_as(json!({
                "defId": ID,
                "player": "self",
                "radiant": radiant,
                "memory": { CHAIN_MARK: turn },
            })))]
        })),
        preview: Some(chain(radiant)),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: wax_rager(false),
        radiant: wax_rager(true),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    const HIT_JOB: &str = "core-016";
    const FLOOD: &str = "core-017";
    const COLLATERAL: &str = "core-034";
    const SUPPRESSIVE: &str = "core-046";

    fn board(radiant: bool, hand: Value) -> Scenario {
        let mut s = scenario(json!({
            "seed": "wax-rager",
            "p1": {
                "field": [card_spec(ID, radiant)],
                "hand": hand,
                "library": filler(4),
                "mana": 10,
            },
            "p2": idle(),
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    fn ragers(s: &Scenario) -> Vec<CardInstance> {
        units_on_field_of(s.state(), P1)
            .into_iter()
            .filter(|unit| unit.def_id == ID)
            .cloned()
            .collect()
    }

    fn summoned_ragers(s: &Scenario) -> usize {
        s.last_events()
            .iter()
            .filter(|event| matches!(event, GameEvent::Summoned { def_id, .. } if def_id == ID))
            .count()
    }

    fn hit(s: &mut Scenario, id: &str) {
        s.play(HIT_JOB, pick::targets(pick::id(id)));
    }

    #[test]
    fn its_faces_are_5_1_and_10_2() {
        for (radiant, attack, health) in [(false, 5, 1), (true, 10, 2)] {
            let mut s = board(radiant, json!([FILLER]));
            let rager = s.unit_at(P1, 1).id;
            s.expect_stats(rager.as_str(), json!({ "attack": attack, "health": health }));
        }
    }

    mod base {
        use super::*;

        #[test]
        fn destroyed_it_summons_a_fresh_base_wax_rager() {
            let mut s = board(false, json!([HIT_JOB, FILLER]));
            let dying = s.unit_at(P1, 1).id;
            hit(&mut s, &dying);
            s.expect_in_zone(dying.as_str(), "graveyard");
            let next = ragers(&s);
            assert_eq!(next.len(), 1, "one Wax Rager follows");
            assert_ne!(next[0].id, dying, "a fresh card, not the dead one back");
            assert!(!next[0].radiant, "the base face summons a base one");
            s.expect_stats(next[0].id.as_str(), json!({ "attack": 5, "health": 1 }));
        }

        #[test]
        fn bounced_it_has_no_death_and_summons_nothing() {
            let mut s = board(false, json!([FLOOD, FILLER]));
            let rager = s.unit_at(P1, 1).id;
            s.play(FLOOD, json!({}));
            s.expect_in_zone(rager.as_str(), "hand");
            assert!(ragers(&s).is_empty());
            assert_eq!(summoned_ragers(&s), 0);
        }

        #[test]
        fn exiled_it_has_no_death_and_summons_nothing() {
            let mut s = board(false, json!([COLLATERAL, FILLER]));
            let rager = s.unit_at(P1, 1).id;
            s.play(COLLATERAL, pick::targets(pick::id(&rager)));
            s.expect_in_zone(rager.as_str(), "exile");
            assert!(ragers(&s).is_empty());
            assert_eq!(summoned_ragers(&s), 0);
        }

        #[test]
        fn a_wax_rager_its_death_made_on_an_earlier_turn_still_summons_one() {
            let mut s = board(false, json!([HIT_JOB, HIT_JOB, FILLER]));
            let dying = s.unit_at(P1, 1).id;
            hit(&mut s, &dying);
            let made = must(ragers(&s).into_iter().next(), "the Wax Rager its Death summoned").id;
            next_turn_of(&mut s, P1);
            hit(&mut s, &made);
            s.expect_in_zone(made.as_str(), "graveyard");
            let next = ragers(&s);
            assert_eq!(next.len(), 1, "a later turn's death is no endless chain");
            assert_ne!(next[0].id, made);
        }

        #[test]
        fn r2197004_under_its_own_aura_that_kills_each_new_one_the_chain_ends_without_the_loop_cap() {
            let mut s = board(false, json!([SUPPRESSIVE, FILLER]));
            s.play(SUPPRESSIVE, json!({ "zone": 1 }));
            assert!(summoned_ragers(&s) >= 1, "the first Death still summons");
            assert_eq!(s.count("loopCapped"), 0, "the card's own guard ends the chain");
            assert!(ragers(&s).is_empty(), "each new one dies as it lands");
            assert!(s.state().result.is_none());
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn destroyed_it_summons_a_radiant_wax_rager() {
            let mut s = board(true, json!([HIT_JOB, FILLER]));
            let dying = s.unit_at(P1, 1).id;
            hit(&mut s, &dying);
            let next = ragers(&s);
            assert_eq!(next.len(), 1);
            assert_ne!(next[0].id, dying);
            assert!(next[0].radiant, "the Radiant face summons a Radiant one");
            s.expect_stats(next[0].id.as_str(), json!({ "attack": 10, "health": 2 }));
        }

        #[test]
        fn r2197004_an_enemy_aura_that_kills_each_new_one_ends_the_chain_without_the_loop_cap() {
            let mut s = scenario(json!({
                "seed": "wax-rager-aura",
                "active": "p2",
                "turn": 10,
                "p1": { "field": [card_spec(ID, true)], "hand": [FILLER], "library": filler(4) },
                "p2": {
                    "hand": [card_spec(SUPPRESSIVE, true), FILLER],
                    "library": filler(4),
                    "mana": 10,
                },
            }));
            s.play(SUPPRESSIVE, json!({ "zone": 1 }));
            assert!(summoned_ragers(&s) >= 1, "the first Death still summons");
            assert_eq!(s.count("loopCapped"), 0, "the card's own guard ends the chain");
            assert!(ragers(&s).is_empty(), "each new one dies as it lands");
            assert!(s.state().result.is_none());
        }
    }

    #[test]
    fn r5686000_the_new_one_takes_the_leftmost_open_zone_and_a_same_turn_death_ends_the_chain() {
        let mut s = scenario(json!({
            "seed": "wax-rager-r5686000",
            "p1": {
                "field": [{ "def": ID, "lane": 3 }, { "def": "stand-in (1) 1/1", "lane": 2 }],
                "hand": [HIT_JOB, HIT_JOB, FILLER],
                "library": filler(4),
                "mana": 10,
            },
            "p2": idle(),
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        let dying = s.unit_at(P1, 3).id;
        hit(&mut s, &dying);
        let made = s.unit_at(P1, 1);
        assert_eq!(made.def_id, ID, "the leftmost open zone, not the one it died in");
        assert!(s.unit(P1, 3).is_none());
        hit(&mut s, &made.id);
        s.expect_in_zone(made.id.as_str(), "graveyard");
        assert!(ragers(&s).is_empty(), "made this turn, its death summons nothing");
        let def = crate::card_def(ID);
        for (face, summoned) in [(&def.base, "a Wax Rager"), (&def.radiant, "a Radiant Wax Rager")] {
            let condition = "unless a Wax Rager's Death summoned this one this turn.";
            assert_eq!(face.text, format!("Death: Summon {summoned}, {condition}"), "the card says so");
        }
    }
}
