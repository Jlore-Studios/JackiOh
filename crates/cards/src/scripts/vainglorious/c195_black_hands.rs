//! SPEC §8.16 VG #195 Black Hands (R5865100, R7772004, R9686002, R767000).
//! A Field Trap: `pit_first_two_summoned` (E31). As the opponent's second Unit of a turn arrives, summoned by
//! an effect or its play resolving, it reveals, and the second attacks the first, a forced attack; it stays
//! face-up and pits the first two again each later turn. The Radiant face gives both Fragile first.
//! `script_before_9686` counts plays alone.

use jackioh_engine::prelude::*;

use crate::live_counts::{of_goal, on_field};

pub const ID: &str = "vainglorious-195";

/// The Units its text waits for.
const UNITS: i32 = 2;

fn hands(keywords: Vec<Keyword>) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            counts_summons: Some(true),
            ..StaticFlags::default()
        }),
        triggers: vec![pit_first_two_summoned(keywords)],
        preview: Some(on_field(|ctx| {
            let summoned = units_summoned_this_turn(ctx.state, ctx.controller.opponent()).len() as i32;
            [of_goal("in a turn", summoned, UNITS)]
        })),
        ..Script::default()
    }
}

fn hands_before_9686(keywords: Vec<Keyword>) -> Script {
    Script {
        triggers: vec![pit_first_two_units(keywords)],
        preview: Some(on_field(|ctx| {
            let plays = units_played_this_turn(ctx.state, ctx.controller.opponent()).len() as i32;
            [of_goal("in a turn", plays, UNITS)]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: hands(Vec::new()),
        radiant: hands(vec![Keyword::Fragile]),
    }
}

pub fn script_before_9686() -> CardScripts {
    CardScripts {
        base: hands_before_9686(Vec::new()),
        radiant: hands_before_9686(vec![Keyword::Fragile]),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const WALL: &str = "stand-in (1) 2/20";
    const BRUTE: &str = "stand-in (1) 5/20";

    /// p1 has Black Hands set face-down; p2's turn, with two Units and a third to play.
    fn board(radiant: bool) -> Scenario {
        let mut s = crate::scenario(json!({
            "seed": "black-hands",
            "p1": {
                "backrow": [card_spec(ID, radiant)],
                "hand": [FILLER],
                "library": crate::filler(6),
            },
            "p2": { "hand": [WALL, BRUTE, WALL, FILLER], "library": crate::filler(6), "mana": 10 },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s.end_turn();
        s
    }

    fn damage_on(s: &Scenario, lane: i32) -> i32 {
        s.unit_at(P2, lane).damage
    }

    #[test]
    fn base_the_second_unit_played_reveals_it_and_the_two_fight() {
        let mut s = board(false);
        s.play(WALL, json!({ "zone": 1 }));
        assert_eq!(damage_on(&s, 1), 0);
        s.play(BRUTE, json!({ "zone": 2 }));
        assert_eq!(damage_on(&s, 1), 5);
        assert_eq!(damage_on(&s, 2), 2);
        let hands = s.card(ID).clone();
        assert_eq!(hands.face_up, Some(true));
        s.play(WALL, json!({ "zone": 3 }));
        assert_eq!(damage_on(&s, 3), 0, "a third Unit is not pitted");
    }

    /// Halcyon Fold, free by this turn: four Units summoned, none of them played.
    const FOLD: &str = "vainglorious-187";
    const LATE: i32 = 40;
    /// PB #3 Mirror Shard: summons a copy of an enemy Unit in the zone across from it.
    const MIRROR_SHARD: &str = "puzzlebox-003";

    /// The pits p2's Units were sent into: attacker and defender by lane.
    fn pits_after_a_fold(radiant: bool) -> Vec<(i32, i32)> {
        let mut s = crate::scenario(json!({
            "seed": "black-hands-fold",
            "turn": LATE,
            "active": "p2",
            "p1": { "backrow": [card_spec(ID, radiant)], "hand": [FILLER], "library": crate::filler(6) },
            "p2": { "hand": [FOLD, FILLER], "library": crate::filler(6), "mana": 10 },
        }));
        s.play(FOLD, json!({}));
        s.events_of(GameEventType::AttackDeclared)
            .into_iter()
            .filter_map(|event| match event {
                GameEvent::AttackDeclared { attacker_id, target_id, .. } => {
                    let lane = |id: &str| s.events_of(GameEventType::Summoned).into_iter().find_map(|event| match event {
                        GameEvent::Summoned { instance_id, lane, .. } if instance_id == id => Some(lane),
                        _ => None,
                    });
                    Some((lane(&attacker_id)?, lane(&target_id)?))
                }
                _ => None,
            })
            .collect()
    }

    #[test]
    fn r9686002_two_units_an_effect_summons_fight_though_none_was_played() {
        for radiant in [false, true] {
            assert_eq!(pits_after_a_fold(radiant), [(2, 1)], "the first two alone, radiant {radiant}");
        }
        crate::under_kept(ID, super::script_before_9686(), || {
            assert_eq!(pits_after_a_fold(false), [], "R767000: only plays counted");
        });
    }

    #[test]
    fn r9686002_a_unit_played_after_a_summoned_one_is_the_second() {
        let mut s = crate::scenario(json!({
            "seed": "black-hands-copy",
            "active": "p2",
            "p1": { "field": [BRUTE], "backrow": [card_spec(ID, false)], "hand": [FILLER], "library": crate::filler(6) },
            "p2": { "hand": [MIRROR_SHARD, WALL, FILLER], "library": crate::filler(6), "mana": 10 },
        }));
        let brute = s.unit_at(P1, 1);
        s.play(MIRROR_SHARD, pick::targets(pick::instance(&brute)));
        s.play(WALL, json!({ "zone": 2 }));
        assert_eq!(damage_on(&s, 1), 2, "the summoned copy was the first");
        assert_eq!(damage_on(&s, 2), 5);
    }

    #[test]
    fn radiant_gives_both_fragile_first_so_the_blows_destroy_both() {
        let mut s = board(true);
        s.play(WALL, json!({ "zone": 1 }));
        s.play(BRUTE, json!({ "zone": 2 }));
        assert!(s.unit(P2, 1).is_none());
        assert!(s.unit(P2, 2).is_none());
    }
}
