//! M #97.7 The Great Wall (SPEC §8.8 row 97.7, §3.2, §6.3; R1, R23, R391, R688, R1136000, R1260, R4353001,
//! R5865215, R9762000, R9762002, R10308000, R10308003). Wide, the engine's (`giga.rs`), stands it in three
//! neighboring unit zones, played only where three are open once its Tribute is paid, or in its whole side once it is
//! GIGA, and keeps it out of Defense Position. One script serves both faces.

use jackioh_engine::prelude::*;

pub const ID: &str = "meditative-097-7";

/// §6.3 "Tribute 3": three of your Units, or one Sheep Token plus one more, worth 3 (§3.2).
const TRIBUTE_COST: i32 = 3;

fn the_great_wall() -> Script {
    Script {
        static_flags: Some(StaticFlags {
            tribute: Some(TRIBUTE_COST),
            ..StaticFlags::default()
        }),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    let base = the_great_wall();
    let radiant = the_great_wall();
    CardScripts { base, radiant }
}

/// R10308003, R767000: the Wall before Wide was a keyword, whose script stood it in three zones and which defended.
pub fn script_before_10308() -> CardScripts {
    let wide = || Script {
        static_flags: Some(StaticFlags {
            tribute: Some(TRIBUTE_COST),
            stands_wide: Some(true),
            ..StaticFlags::default()
        }),
        ..Script::default()
    };
    CardScripts {
        base: wide(),
        radiant: wide(),
    }
}

/// R9762002, R767000: the one-zone Wall before #9762, whose Cry Locks its side's five unit zones (R1260).
pub fn script_before_9762() -> CardScripts {
    let one_zone = || Script {
        static_flags: Some(StaticFlags {
            tribute: Some(TRIBUTE_COST),
            ..StaticFlags::default()
        }),
        cry: Some(hook(|_ctx| {
            (1..=UNIT_ZONES)
                .map(|lane| {
                    lock(json_as(
                        json!({ "zone": { "of": "lane", "row": "units", "lane": lane } }),
                    ))
                })
                .collect()
        })),
        ..Script::default()
    };
    CardScripts {
        base: one_zone(),
        radiant: one_zone(),
    }
}

// Every scenario keeps spare cards in each hand and library, so R82 does not end the turn.
#[cfg(test)]
mod tests {
    use super::{ID, TRIBUTE_COST, script, script_before_9762};
    use crate::testing::*;

    const FILLER: &str = "core-010"; // Rapid Replenish: a Spell
    const SPARE: &str = "core-005"; // Stockpile: library spare
    const TIMMY: &str = "stand-in (1) 3/3 Rush, First Strike R6/6 Charge, First Strike";
    const SOFTLOCK: &str = "classicplus-077"; // Anti-Softlock: Unlock every zone.
    const SCHOOL: &str = "meditative-097-3";
    const HEADQUARTERS: &str = "meditative-097-9";

    /// Mana to play everything a test casts in one turn.
    const MANA: i32 = 10;

    const LANES: [i32; 5] = [1, 2, 3, 4, 5];

    fn slot(player: PlayerId, lane: i32) -> ZoneSlot {
        ZoneSlot {
            player,
            row: Row::Units,
            lane,
        }
    }

    /// p1 holds the Wall and `hand`, with `field` on the board; spares keep R82 away.
    fn setup(radiant: bool, hand: &[&str], field: Value) -> Scenario {
        let mut cards = vec![json!({ "def": ID, "radiant": radiant })];
        cards.extend(hand.iter().map(|card| json!(card)));
        crate::scenario(json!({
            "p1": { "hand": cards, "field": field, "library": [SPARE, SPARE], "mana": MANA },
            "p2": { "hand": [FILLER], "library": [SPARE, SPARE] },
        }))
    }

    /// Three Vanillas in lanes 1 to 3.
    fn trio() -> Value {
        json!([VANILLA, VANILLA, VANILLA])
    }

    /// Three Vanillas in lanes 1 to 3 and a Timmy in lane 5.
    fn crowd() -> Value {
        json!([
            { "def": VANILLA, "lane": 1 },
            { "def": VANILLA, "lane": 2 },
            { "def": VANILLA, "lane": 3 },
            { "def": TIMMY, "lane": 5 },
        ])
    }

    /// The Units in lanes 1 to 3, the Tribute every test pays.
    fn tributes(s: &Scenario) -> Vec<String> {
        (1..=3)
            .map(|lane| s.unit(P1, lane).expect("a Unit to tribute").id)
            .collect()
    }

    /// Plays the Wall into lane 1 paying with the Units in lanes 1 to 3.
    fn play_wall(s: &mut Scenario) {
        let tributes = tributes(s);
        s.play(ID, json!({ "zone": 1, "tributes": tributes }));
    }

    fn lanes_offered(s: &Scenario) -> Vec<i32> {
        jackioh_engine::play_choices::legal_zones_for(s.state(), P1, s.card(ID), &tributes(s))
            .into_iter()
            .map(|zone| zone.lane)
            .collect()
    }

    fn wall_lanes(s: &Scenario) -> Vec<i32> {
        jackioh_engine::giga::lanes_of(s.card(ID))
    }

    fn locked_events(s: &Scenario) -> usize {
        s.last_events()
            .iter()
            .filter(|event| event.event_type() == GameEventType::Locked)
            .count()
    }

    fn summoned(s: &Scenario) -> Vec<CardInstance> {
        collect_events!(s.last_events(), GameEvent::Summoned { instance_id, .. } => s.card(instance_id.as_str()).clone())
    }

    #[test]
    fn is_a_2_cost_0_50_token_printed_epic_with_tribute_3_and_immutable_on_both_faces_armor_2_radiant() {
        crate::register_all();
        let def = crate::card_def(ID);
        assert_eq!(def.id, "meditative-097-7");
        assert_eq!(js(&def.cost), json!(2));
        assert!(def.token);
        assert_eq!(def.printed_rarity, Some(PrintedRarity::Epic));
        assert_eq!(
            [
                js(&def.base.attack),
                js(&def.base.health),
                js(&def.radiant.attack),
                js(&def.radiant.health)
            ],
            [json!(0), json!(50), json!(0), json!(100)]
        );
        assert_eq!(
            js(&def.base.keywords),
            json!([{ "kind": "Wide" }, { "kind": "Immutable" }, { "kind": "Can't attack" }])
        );
        assert_eq!(
            js(&def.radiant.keywords),
            json!([{ "kind": "Wide" }, { "kind": "Immutable" }, { "kind": "Armor", "n": 2 }, { "kind": "Can't attack" }])
        );
        assert_eq!(def.params, None);
        let scripts = script();
        for face in [&scripts.base, &scripts.radiant] {
            let flags = face.static_flags.as_ref().expect("its flags");
            assert_eq!((flags.tribute, flags.stands_wide), (Some(TRIBUTE_COST), None));
            assert!(face.cry.is_none());
        }
    }

    /// R9762002: on either face it fills lanes 1 to 3 and Locks nothing, so lane 4 takes a play.
    fn stands_in_three_zones_and_locks_nothing(radiant: bool) {
        let mut s = setup(radiant, &[VANILLA], crowd());
        assert_eq!(lanes_offered(&s), vec![1, 2], "lanes 3 to 5 hold the Timmy");
        play_wall(&mut s);
        assert_eq!(wall_lanes(&s), vec![1, 2, 3]);
        assert_eq!(locked_events(&s), 0);
        assert_eq!(crate::locked_zones(&s), Vec::<String>::new());
        s.expect_refused(|s| s.play(VANILLA, json!({ "zone": 2 })));
        s.play(VANILLA, json!({ "zone": 4 }));
        assert_eq!(s.unit_at(P1, 4).def_id, VANILLA);
    }

    /// R9762000: a GIGA Wall fills its side's ten zones, from lane 1 and only where its Tribute leaves all free.
    fn giga_it_fills_its_whole_side(radiant: bool) {
        let mut s = setup(radiant, &[VANILLA], crowd());
        crate::hold_lasting_giga(&mut s, P1);
        assert_eq!(lanes_offered(&s), Vec::<i32>::new(), "the Timmy stands in lane 5");

        let mut s = setup(radiant, &[VANILLA], trio());
        crate::hold_lasting_giga(&mut s, P1);
        assert_eq!(lanes_offered(&s), vec![1]);
        play_wall(&mut s);
        assert_eq!(wall_lanes(&s), LANES.to_vec());
        for row in [Row::Units, Row::Backrow] {
            for lane in LANES {
                let zone = ZoneSlot { player: P1, row, lane };
                assert!(!jackioh_engine::zones::is_empty(s.state(), zone), "{row} {lane}");
                let theirs = ZoneSlot { player: P2, row, lane };
                assert!(jackioh_engine::zones::is_empty(s.state(), theirs), "p2 {row} {lane}");
            }
        }
        s.expect_refused(|s| s.play(VANILLA, json!({})));
    }

    /// R10308003: on either face it stands in Attack Position for good, so nothing makes an enemy attack it first.
    fn never_in_defense_position(radiant: bool) {
        let mut s = setup(radiant, &[], trio());
        play_wall(&mut s);
        s.end_turn().end_turn();
        let wall = s.card(ID).clone();
        s.expect_refused_with(|s| s.switch_position(wall.id.as_str()), "cannot be in Defense Position");
        assert_eq!(s.card(ID).position, Some(Position::Atk));
        let keywords = s.stats(&wall).keywords;
        assert!(!keywords.contains(&Keyword::Taunt) && !keywords.contains(&Keyword::CantDefend), "{keywords:?}");
    }

    mod base {
        use super::*;

        #[test]
        fn s6_3_refuses_the_play_without_three_units_to_tribute() {
            let mut s = setup(false, &[], json!([VANILLA, VANILLA]));
            s.expect_refused_with(|s| s.play(ID, json!({})), "ribute");
            let pair: Vec<String> = (1..=2).map(|lane| s.unit(P1, lane).expect("a Unit").id).collect();
            s.expect_refused(|s| s.play(ID, json!({ "tributes": pair })));
        }

        #[test]
        fn r9762002_it_stands_in_three_unit_zones_and_locks_nothing() {
            stands_in_three_zones_and_locks_nothing(false);
        }

        #[test]
        fn r9762002_immutable_it_takes_no_giga_that_names_it() {
            const GIGA_IFY: &str = "stinkyscapeplus-023";
            let mut s = setup(false, &[GIGA_IFY], trio());
            let wall = s.card(ID).id.clone();
            s.play(GIGA_IFY, json!({ "targets": pick::id(&wall) }));
            assert!(!jackioh_engine::giga::enters_giga(s.state(), s.card(ID)));
            assert_eq!(lanes_offered(&s), vec![1, 2, 3]);
        }

        #[test]
        fn r9762000_giga_it_fills_its_whole_side() {
            super::giga_it_fills_its_whole_side(false);
        }

        #[test]
        fn r10308003_the_wall_is_never_in_defense_position() {
            never_in_defense_position(false);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r9762002_the_radiant_wall_stands_in_three_and_has_armor_2_at_0_100() {
            stands_in_three_zones_and_locks_nothing(true);
            let mut s = setup(true, &[], crowd());
            play_wall(&mut s);
            s.expect_stats(ID, json!({ "attack": 0, "maxHealth": 100 }));
            let wall = s.card(ID).clone();
            let keywords = js(&s.stats(&wall).keywords);
            assert!(
                keywords
                    .as_array()
                    .is_some_and(|list| list.contains(&json!({ "kind": "Armor", "n": 2 })))
            );
        }

        #[test]
        fn r9762000_giga_the_radiant_wall_fills_its_whole_side() {
            super::giga_it_fills_its_whole_side(true);
        }

        #[test]
        fn r10308003_the_radiant_wall_is_never_in_defense_position() {
            never_in_defense_position(true);
        }
    }

    /// R1260: the Wall a game before #9762 plays (R767000).
    mod before_9762 {
        use super::*;

        fn then<T>(run: impl FnOnce() -> T) -> T {
            crate::under_kept(ID, script_before_9762(), run)
        }

        #[test]
        fn r1260_its_cry_locks_every_unit_zone_not_locked_yet_and_evicts_nothing_on_both_faces() {
            for radiant in [false, true] {
                then(|| {
                    let mut s = setup(radiant, &[VANILLA], crowd());
                    lock_zone(s.state_mut(), slot(P1, 4));
                    let timmy = s.unit(P1, 5).expect("the Timmy").id;
                    play_wall(&mut s);
                    assert_eq!(wall_lanes(&s), vec![1]);
                    for lane in LANES {
                        assert!(is_locked(s.state(), slot(P1, lane)), "p1 lane {lane}");
                        assert!(!is_locked(s.state(), slot(P2, lane)), "p2 lane {lane}");
                    }
                    assert_eq!(locked_events(&s), 4);
                    assert_eq!(s.unit(P1, 5).map(|unit| unit.id), Some(timmy));
                    s.expect_refused_with(|s| s.play(VANILLA, json!({ "zone": 2 })), "not open");
                });
            }
        }

        #[test]
        fn r1136000_r1260_a_summon_and_a_fill_both_land_in_its_locked_zones() {
            then(|| {
                let mut s = setup(
                    false,
                    &[],
                    json!([
                        { "def": VANILLA, "lane": 1 },
                        { "def": VANILLA, "lane": 2 },
                        { "def": VANILLA, "lane": 3 },
                        { "def": HEADQUARTERS, "lane": 4 },
                        { "def": SCHOOL, "lane": 5 },
                    ]),
                );
                play_wall(&mut s);
                // The School's summon lands in the leftmost zone, all being Locked (R688) ...
                s.activate(SCHOOL, json!({}));
                let units = summoned(&s);
                assert_eq!(units.len(), 1);
                assert_eq!(s.unit(P1, 2).map(|unit| unit.id), Some(units[0].id.clone()));
                // ... and the Headquarters' fill takes the other, Locked too (R1136000).
                s.activate(HEADQUARTERS, json!({}));
                let filled = summoned(&s);
                assert_eq!(filled.len(), 1);
                assert_eq!(s.unit(P1, 3).map(|unit| unit.id), Some(filled[0].id.clone()));
                for lane in [2, 3] {
                    assert!(is_locked(s.state(), slot(P1, lane)), "p1 lane {lane} stays Locked");
                }
            });
        }

        #[test]
        fn r1260_r4353001_the_locks_outlast_the_wall_and_an_unlock_frees_them() {
            then(|| {
                let mut s = setup(false, &[HIT_JOB, SOFTLOCK], crowd());
                play_wall(&mut s);
                s.end_turn().end_turn();
                let wall = s.card(ID).id.clone();
                // Immutable bars no aim (R4353001): Hit Job may target the Wall and destroys it.
                s.play(
                    HIT_JOB,
                    json!({ "targets": [{ "pick": "instance", "instanceId": wall }] }),
                );
                assert!(s.unit(P1, 1).is_none_or(|unit| unit.def_id != ID));
                for lane in LANES {
                    assert!(is_locked(s.state(), slot(P1, lane)), "p1 lane {lane}");
                }
                s.play(SOFTLOCK, json!({}));
                for lane in LANES {
                    assert!(!is_locked(s.state(), slot(P1, lane)), "p1 lane {lane}");
                }
            });
        }
    }
}
